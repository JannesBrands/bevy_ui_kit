use super::common::{
    activate, hit_data, pointer, scrim_for, sheet_state, spawn_ui_frame, test_app_with_step,
};
use super::{advance_until_hidden, background_alpha, dismiss_log, display_of, observe_dismissed};
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Vec2;
use bevy::ui::Display;
use bevy_ui_material::components::containment::{
    BOTTOM_SHEET_BARRIER_ALPHA, DIALOG_BARRIER_ALPHA, Md3BottomSheet, Md3Dialog, Md3DialogState,
    Md3SheetDetent, Md3SideSheet, SHEET_DISMISS_DISTANCE_DP, dismiss,
};
use bevy_ui_material::core::events::DismissReason;
use bevy_ui_material::foundation::UiMotionConfig;
use bevy_ui_material::{DurationToken, Md3Theme, MotionTokens};
use std::time::Duration;

#[test]
fn containment_scrims_fade_and_reduced_motion_snaps_them() {
    // M3 modal surfaces fade their scrim on exit. The crate drives the fade
    // through `AnimatedVisibilityState`, which the already-registered
    // `step_animated_primitives_system` advances and collapses to
    // `Display::None` when it settles
    // (`bevy_ui_foundation/src/motion.rs:519-611`). Reduced Motion snaps
    // the foundation spring to its target (foundation-owned behavior,
    // unchanged here); Md3's own token durations scale to 5% via
    // `MotionTokens::effective_secs`.
    let mut app = test_app_with_step(Duration::from_millis(16));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Animation").spawn(parent, theme)
    });
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Sheet")
            .spawn(parent, theme)
    });
    let dialog_scrim = scrim_for(&mut app, dialog);
    let sheet_scrim = scrim_for(&mut app, sheet);

    // Let the dialog's 150 ms entry fade settle first (dismissing or
    // sampling at entry value 0 would see a transparent scrim); sheets
    // spawn their scrim settled.
    for _ in 0..14 {
        app.update();
    }

    // At rest (post-entry) the scrim is fully opaque.
    let mut samples = Vec::new();
    for _ in 0..12 {
        app.update();
        samples.push((
            background_alpha(&app, dialog_scrim),
            background_alpha(&app, sheet_scrim),
        ));
    }
    // Both scrims settle on the M3 default nominal (scrim at 32 %,
    // `dialog.dart:1733-1739`; `bottom_sheet.dart:1371-1376`) re-solved
    // over the scheme surface for Bevy's linear blending.
    let scheme = app
        .world()
        .get_resource::<Md3Theme>()
        .expect("theme")
        .color_scheme();
    let settled_dialog = bevy_ui_material::foundations::state_layer::srgb_matched_alpha(
        scheme.color(bevy_ui_material::SemanticToken::Scrim),
        scheme.surface,
        DIALOG_BARRIER_ALPHA,
    );
    let settled_sheet = bevy_ui_material::foundations::state_layer::srgb_matched_alpha(
        scheme.color(bevy_ui_material::SemanticToken::Scrim),
        scheme.surface,
        BOTTOM_SHEET_BARRIER_ALPHA,
    );
    assert!(
        samples.iter().all(|(dialog_alpha, sheet_alpha)| {
            (*dialog_alpha - settled_dialog).abs() < f32::EPSILON
                && (*sheet_alpha - settled_sheet).abs() < f32::EPSILON
        }),
        "an idle scrim does not animate"
    );
    assert!(
        app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open
    );
    assert_eq!(display_of(&app, dialog), Display::Flex);
    assert_eq!(sheet_state(&app, sheet).detent, Md3SheetDetent::Collapsed);

    // Dismiss the dialog through the scrim: surface and barrier fade out
    // together (150 ms) before either node collapses.
    let dismissals = observe_dismissed(&mut app, dialog);
    activate(&mut app, dialog_scrim);
    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::OutsideClick]);
    assert_eq!(
        display_of(&app, dialog),
        Display::Flex,
        "the dialog surface animates out before hiding"
    );
    // Surface and scrim share the 150 ms exit clock, so sample the scrim
    // fade during the dismissal instead of after the surface is gone.
    let mut saw_fade = false;
    for _ in 0..40 {
        app.update();
        let alpha = background_alpha(&app, dialog_scrim);
        if alpha > 0.0 && alpha < settled_dialog - f32::EPSILON {
            saw_fade = true;
        }
        if display_of(&app, dialog) == Display::None
            && display_of(&app, dialog_scrim) == Display::None
        {
            break;
        }
    }
    assert!(saw_fade, "the dialog scrim fades out");
    assert_eq!(display_of(&app, dialog), Display::None);
    assert_eq!(display_of(&app, dialog_scrim), Display::None);

    // Reduced Motion: the theme flag reaches `UiMotionConfig` and the next
    // dismissal collapses the scrim in the same frame.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    app.update();
    assert!(
        app.world().resource::<UiMotionConfig>().reduced_motion,
        "theme.reduced_motion reaches the primitives motion config"
    );
    assert_eq!(
        MotionTokens::effective_secs(DurationToken::Medium2, true),
        DurationToken::Medium2.as_secs_f32() * 0.05
    );
    assert_eq!(
        MotionTokens::effective_secs(DurationToken::Medium2, false),
        DurationToken::Medium2.as_secs_f32()
    );

    let reduced = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Now").spawn(parent, theme)
    });
    let reduced_scrim = scrim_for(&mut app, reduced);
    app.update();
    activate(&mut app, reduced_scrim);
    let mut frames = 0;
    while display_of(&app, reduced_scrim) != Display::None && frames < 3 {
        app.update();
        frames += 1;
    }
    assert!(
        frames <= 2,
        "Reduced Motion removes the scrim without a multi-frame fade"
    );
    app.update();
    assert!((background_alpha(&app, reduced_scrim) - 0.0).abs() < f32::EPSILON);

    // `dismiss` is also the public helper for host code and now closes the
    // surface through the same event path (`surfaces.rs:1135-1145`).
    let extra = observe_dismissed(&mut app, sheet);
    {
        let mut commands = app.world_mut().commands();
        dismiss(&mut commands, sheet, DismissReason::Back);
    }
    app.update();
    assert_eq!(dismiss_log(&extra), vec![DismissReason::Back]);
    assert_eq!(sheet_state(&app, sheet).detent, Md3SheetDetent::Hidden);
    // Reduced Motion is still enabled in this app, so the exit snaps; the
    // advance loop keeps the assertion valid for either clock.
    assert!(advance_until_hidden(&mut app, sheet, 40));
    assert!(advance_until_hidden(&mut app, sheet_scrim, 40));
    assert_eq!(display_of(&app, sheet), Display::None);
    assert_eq!(display_of(&app, sheet_scrim), Display::None);
}

/// A drag that starts on a button inside the sheet (not the surface or the
/// drag handle) still drives the sheet gesture: the drag offsets the
/// surface mid-gesture and the release settles past the dismiss threshold.
#[test]
fn sheet_drag_started_on_child_button_finishes_on_release() {
    let mut app = test_app_with_step(Duration::from_millis(16));
    let theme = Md3Theme::default();

    // Bottom sheet: a real button child, dragged downwards past the
    // dismiss distance.
    let bottom = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .title("Sheet button")
            .spawn(parent, theme)
    });
    let bottom_button = {
        let mut commands = app.world_mut().commands();
        bevy_ui_material::Md3CommonButton::new("Drag me").spawn(&mut commands, bottom, &theme)
    };
    app.world_mut().flush();
    let bottom_dismissals = observe_dismissed(&mut app, bottom);

    app.world_mut().trigger(PointerDragStart {
        entity: bottom_button,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Acceptance segment past the 18dp slop (see helpers::swipe_sheet).
    app.world_mut().trigger(PointerDrag {
        entity: bottom_button,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 19.0),
        delta: Vec2::new(0.0, 19.0),
    });
    app.world_mut().trigger(PointerDrag {
        entity: bottom_button,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, SHEET_DISMISS_DISTANCE_DP + 10.0),
        delta: Vec2::new(0.0, SHEET_DISMISS_DISTANCE_DP + 10.0),
    });
    app.update();
    assert_eq!(
        sheet_state(&app, bottom).drag_offset,
        SHEET_DISMISS_DISTANCE_DP + 10.0,
        "the button-started drag offsets the bottom sheet"
    );
    app.world_mut().trigger(PointerDragEnd {
        entity: bottom_button,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, SHEET_DISMISS_DISTANCE_DP + 10.0),
    });
    app.update();
    assert_eq!(
        sheet_state(&app, bottom).detent,
        Md3SheetDetent::Hidden,
        "releasing past the threshold dismisses the bottom sheet"
    );
    assert!(advance_until_hidden(&mut app, bottom, 40));
    assert_eq!(dismiss_log(&bottom_dismissals), vec![DismissReason::Swipe]);

    // Side sheet: the same child-button drag, outwards toward the docked
    // (leading/left) edge.
    let side = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .title("Side button")
            .spawn(parent, theme)
    });
    let side_button = {
        let mut commands = app.world_mut().commands();
        bevy_ui_material::Md3CommonButton::new("Drag me").spawn(&mut commands, side, &theme)
    };
    app.world_mut().flush();
    let side_dismissals = observe_dismissed(&mut app, side);
    let outward = -(SHEET_DISMISS_DISTANCE_DP + 20.0);

    app.world_mut().trigger(PointerDragStart {
        entity: side_button,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Acceptance segment past the 18dp slop (see helpers::swipe_sheet).
    app.world_mut().trigger(PointerDrag {
        entity: side_button,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-19.0, 0.0),
        delta: Vec2::new(-19.0, 0.0),
    });
    app.world_mut().trigger(PointerDrag {
        entity: side_button,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(outward, 0.0),
        delta: Vec2::new(outward, 0.0),
    });
    app.update();
    app.world_mut().trigger(PointerDragEnd {
        entity: side_button,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(outward, 0.0),
    });
    app.update();
    assert_eq!(
        sheet_state(&app, side).detent,
        Md3SheetDetent::Hidden,
        "releasing past the threshold dismisses the side sheet"
    );
    assert!(advance_until_hidden(&mut app, side, 40));
    assert_eq!(dismiss_log(&side_dismissals), vec![DismissReason::Swipe]);
}

#[test]
fn bottom_sheet_drag_with_ui_scale() {
    let mut app = test_app_with_step(Duration::from_millis(16));
    app.world_mut().insert_resource(bevy::ui::UiScale(2.0));
    let bottom = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Sheet").spawn(parent, theme)
    });

    let window_dy = (SHEET_DISMISS_DISTANCE_DP + 10.0) * 2.0;
    app.world_mut().trigger(PointerDragStart {
        entity: bottom,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Acceptance segment past the 18dp slop (see helpers::swipe_sheet).
    app.world_mut().trigger(PointerDrag {
        entity: bottom,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 38.0),
        delta: Vec2::new(0.0, 38.0),
    });
    app.world_mut().trigger(PointerDrag {
        entity: bottom,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, window_dy),
        delta: Vec2::new(0.0, window_dy),
    });
    app.update();
    assert_eq!(
        sheet_state(&app, bottom).drag_offset,
        SHEET_DISMISS_DISTANCE_DP + 10.0,
        "the sheet offsets by the dp drag, not the window drag"
    );
}

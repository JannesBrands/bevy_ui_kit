use super::common::{
    current_theme, hit_data, pointer, scrim_for, sheet_state, spawn_ui_frame, test_app_with_step,
};

use super::{
    advance_until_hidden, background_alpha, dismiss_log, display_of, observe_dismissed,
    settle_frames, translation_percent, ui_opacity,
};

use std::time::Duration;

use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};

use bevy::picking::pointer::PointerButton;
use bevy::prelude::{Node, Vec2};
use bevy::ui::{Display, Val};

use bevy_ui_material::components::containment::sheets_carousel::{
    SHEET_ENTER_SECS, SHEET_EXIT_SECS, SHEET_FLING_VELOCITY_DP_S,
};

use bevy_ui_material::components::containment::sheets_carousel::open_sheet;
use bevy_ui_material::components::containment::{
    Md3BottomSheet, Md3SheetDetent, Md3SheetState, Md3SideSheet, Md3SwipeToDismiss,
    SHEET_DISMISS_DISTANCE_DP, dismiss_sheet, show_modal_bottom_sheet,
};

use bevy_ui_material::core::events::DismissReason;

#[test]
fn sheet_pointer_drag_never_pulls_the_surface_further_open() {
    // Flutter's `BottomSheet` and `Drawer` only travel toward their docked edge
    // while open; inward movement never lifts the surface past its resting
    // position and a bottom sheet release settles back open instead of
    // stepping detents (`bottom_sheet.dart` `_handleDragUpdate` clamps the
    // extent, `drawer.dart` clamps the animation value to 0..1). The crate
    // records inward travel separately (`Md3SheetDragTracker::inward_dp`) for
    // the side-sheet detent extension and clamps the live translation at the
    // docked edge (`sheets_carousel.rs` `apply_sheet_drag_event`).
    let mut app = test_app_with_step(Duration::from_millis(100));

    let bottom = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Clamp").spawn(parent, theme)
    });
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
        distance: Vec2::new(0.0, -19.0),
        delta: Vec2::new(0.0, -19.0),
    });
    // Upward travel is inward for a bottom sheet and must not raise it.
    app.world_mut().trigger(PointerDrag {
        entity: bottom,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, -160.0),
        delta: Vec2::new(0.0, -160.0),
    });
    app.update();
    assert_eq!(
        app.world().get::<Node>(bottom).expect("sheet node").bottom,
        Val::ZERO,
        "the collapsed bottom sheet stays docked instead of opening further"
    );
    assert_eq!(sheet_state(&app, bottom).drag_offset, 0.0);

    // Outward travel still moves the surface with the pointer.
    app.world_mut().trigger(PointerDrag {
        entity: bottom,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, -120.0),
        delta: Vec2::new(0.0, 40.0),
    });
    app.update();
    assert_eq!(
        app.world().get::<Node>(bottom).expect("sheet node").bottom,
        Val::Px(-40.0)
    );
    // Dragging back inward returns to the docked edge and stops there.
    app.world_mut().trigger(PointerDrag {
        entity: bottom,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, -320.0),
        delta: Vec2::new(0.0, -200.0),
    });
    app.update();
    assert_eq!(
        app.world().get::<Node>(bottom).expect("sheet node").bottom,
        Val::ZERO,
        "inward travel never lifts the sheet above its open resting state"
    );
    app.world_mut().trigger(PointerDragEnd {
        entity: bottom,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, -320.0),
    });
    app.update();
    assert_eq!(
        sheet_state(&app, bottom).detent,
        Md3SheetDetent::Collapsed,
        "Flutter's BottomSheet never expands upward; the release settles back open"
    );

    // A leading side sheet is dismissed by dragging left; dragging right is
    // inward and must be clamped at the leading edge.
    let leading = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .width(150.0)
            .title("Leading")
            .spawn(parent, theme)
    });
    app.world_mut().trigger(PointerDragStart {
        entity: leading,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Acceptance segment past the 18dp slop (see helpers::swipe_sheet).
    app.world_mut().trigger(PointerDrag {
        entity: leading,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(19.0, 0.0),
        delta: Vec2::new(19.0, 0.0),
    });
    app.world_mut().trigger(PointerDrag {
        entity: leading,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(200.0, 0.0),
        delta: Vec2::new(200.0, 0.0),
    });
    app.update();
    assert_eq!(
        app.world().get::<Node>(leading).expect("sheet node").left,
        Val::ZERO,
        "a leading side sheet does not slide inward past its resting edge"
    );
    app.world_mut().trigger(PointerDrag {
        entity: leading,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(140.0, 0.0),
        delta: Vec2::new(-60.0, 0.0),
    });
    app.update();
    assert_eq!(
        app.world().get::<Node>(leading).expect("sheet node").left,
        Val::Px(-60.0),
        "outward travel still follows the pointer"
    );

    // A trailing side sheet mirrors the clamp: outward is positive x, inward
    // (negative x) stops at the trailing edge.
    let trailing = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .width(150.0)
            .trailing()
            .title("Trailing")
            .spawn(parent, theme)
    });
    app.world_mut().trigger(PointerDragStart {
        entity: trailing,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Acceptance segment past the 18dp slop (see helpers::swipe_sheet).
    app.world_mut().trigger(PointerDrag {
        entity: trailing,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-19.0, 0.0),
        delta: Vec2::new(-19.0, 0.0),
    });
    app.world_mut().trigger(PointerDrag {
        entity: trailing,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-200.0, 0.0),
        delta: Vec2::new(-200.0, 0.0),
    });
    app.update();
    assert_eq!(
        app.world().get::<Node>(trailing).expect("sheet node").right,
        Val::ZERO
    );
    app.world_mut().trigger(PointerDrag {
        entity: trailing,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-140.0, 0.0),
        delta: Vec2::new(60.0, 0.0),
    });
    app.update();
    assert_eq!(
        app.world().get::<Node>(trailing).expect("sheet node").right,
        Val::Px(-60.0)
    );
}

#[test]
fn sheet_drag_back_to_the_edge_cancels_the_dismissal() {
    // Flutter clamps the sheet extent while dragging in both directions, so a
    // drag that returns to the docked edge cannot dismiss on release even if
    // it was past the threshold earlier in the gesture. `drag_offset` tracks
    // the live translation instead of accumulating only outward travel.
    let mut app = test_app_with_step(Duration::from_millis(100));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .title("Back and forth")
            .spawn(parent, theme)
    });
    let dismissals = observe_dismissed(&mut app, sheet);

    app.world_mut().trigger(PointerDragStart {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Acceptance segment past the 18dp slop (see helpers::swipe_sheet).
    app.world_mut().trigger(PointerDrag {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 19.0),
        delta: Vec2::new(0.0, 19.0),
    });
    app.world_mut().trigger(PointerDrag {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, SHEET_DISMISS_DISTANCE_DP + 30.0),
        delta: Vec2::new(0.0, SHEET_DISMISS_DISTANCE_DP + 30.0),
    });
    app.update();
    assert_eq!(
        sheet_state(&app, sheet).drag_offset,
        SHEET_DISMISS_DISTANCE_DP + 30.0
    );

    app.world_mut().trigger(PointerDrag {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::ZERO,
        delta: Vec2::new(0.0, -(SHEET_DISMISS_DISTANCE_DP + 30.0)),
    });
    app.update();
    assert_eq!(
        sheet_state(&app, sheet).drag_offset,
        0.0,
        "dragging back to the docked edge clears the tracked offset"
    );

    // A tiny outward nudge keeps the detent decision out of the expand path;
    // the earlier 150 dp outward travel must not dismiss on release.
    app.world_mut().trigger(PointerDrag {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 5.0),
        delta: Vec2::new(0.0, 5.0),
    });
    app.update();
    app.world_mut().trigger(PointerDragEnd {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 5.0),
    });
    app.update();
    assert_eq!(sheet_state(&app, sheet).detent, Md3SheetDetent::Collapsed);
    assert!(dismiss_log(&dismissals).is_empty());
}

#[test]
fn sheet_drag_translates_the_surface_and_dismiss_threshold_follows_height() {
    // M1.1/M1.3: the surface follows the pointer frame by frame, and once the
    // height is measured the dismiss distance is `max(48 dp, 50 % height)`
    // instead of a fixed 120 dp (`bottom_sheet.dart` `_kCloseProgressThreshold`).
    let mut app = test_app_with_step(Duration::from_millis(50));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Live").spawn(parent, theme)
    });

    app.world_mut().trigger(PointerDragStart {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Acceptance segment past the 18dp slop (see helpers::swipe_sheet).
    app.world_mut().trigger(PointerDrag {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 19.0),
        delta: Vec2::new(0.0, 19.0),
    });
    app.world_mut().trigger(PointerDrag {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 40.0),
        delta: Vec2::new(0.0, 40.0),
    });
    app.update();
    assert_eq!(
        app.world().get::<Node>(sheet).expect("sheet node").bottom,
        Val::Px(-40.0),
        "outward drag moves the sheet down"
    );

    // Inward travel moves the sheet up and reduces the tracked offset: the
    // state stores the live translation, not the largest outward distance.
    app.world_mut().trigger(PointerDrag {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 20.0),
        delta: Vec2::new(0.0, -20.0),
    });
    app.update();
    assert_eq!(sheet_state(&app, sheet).drag_offset, 20.0);
    assert_eq!(
        app.world().get::<Node>(sheet).expect("sheet node").bottom,
        Val::Px(-20.0),
        "inward travel reduces the live outward translation"
    );

    app.world_mut().trigger(PointerDragEnd {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 20.0),
    });
    app.update();
    assert_eq!(
        app.world().get::<Node>(sheet).expect("sheet node").bottom,
        Val::ZERO,
        "the docked edge is restored on release"
    );
    assert_eq!(sheet_state(&app, sheet).detent, Md3SheetDetent::Collapsed);

    // Proportional threshold on a measured 200 dp sheet: 100 dp dismisses,
    // 99 dp does not. Flutter's close threshold is exactly half the sheet
    // height (no extra pixel floor).
    let gesture = *app
        .world()
        .get::<Md3SwipeToDismiss>(sheet)
        .expect("sheet swipe config");
    assert!(gesture.should_dismiss_for_height(100.0, 0.0, 200.0));
    assert!(!gesture.should_dismiss_for_height(99.0, 0.0, 200.0));
    assert!(!gesture.should_dismiss_for_height(39.0, 0.0, 80.0));
    assert!(gesture.should_dismiss_for_height(40.0, 0.0, 80.0));

    let mut state = sheet_state(&app, sheet);
    state.sheet_height_dp = 200.0;
    state.apply_drag(100.0);
    assert_eq!(
        state.settle_with_detents(&gesture, 0.0, 100.0),
        Some(DismissReason::Swipe)
    );
}

#[test]
fn sheet_entry_exit_and_reopen_slide_with_timed_progress() {
    // Flutter `ModalBottomSheetRoute` drives position, opacity, and barrier
    // from one controller value: enter 250 ms `legacyDecelerate`, exit
    // 200 ms flipped (`bottom_sheet.dart:27-29`). The surface is translated
    // by its own height times `(1 - value)` and the barrier fades from the
    // same animation, so mid-transition both the fractional offset and the
    // opacities must sit strictly between their endpoints.
    assert_eq!(SHEET_ENTER_SECS, 0.250);
    assert_eq!(SHEET_EXIT_SECS, 0.200);
    assert_eq!(SHEET_FLING_VELOCITY_DP_S, 700.0);
    let mut app = test_app_with_step(Duration::from_millis(16));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Schedule")
            .spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, sheet);

    // An initially-present sheet starts settled: docked, opaque, and its
    // scrim already in sync (no spawn fade-in).
    assert_eq!(translation_percent(&app, sheet), Vec2::ZERO);
    assert_eq!(ui_opacity(&app, sheet), 1.0);
    assert_eq!(ui_opacity(&app, scrim), 1.0);
    assert_eq!(
        app.world().get::<Node>(sheet).expect("node").bottom,
        Val::ZERO
    );

    let settled_scrim_alpha = background_alpha(&app, scrim);
    // Exit: midway the sheet has slid partway out (still opaque, only
    // the barrier fades).
    {
        let mut commands = app.world_mut().commands();
        dismiss_sheet(&mut commands, sheet, DismissReason::Action);
    }
    app.update();
    settle_frames(&mut app, 3);
    let exit_offset = translation_percent(&app, sheet);
    assert!(
        exit_offset.y > 0.0 && exit_offset.y < 100.0,
        "mid-exit slide offset is between docked and hidden, got {}%",
        exit_offset.y
    );
    // Flutter never fades the sheet surface: it slides out at full
    // opacity and only the barrier fades.
    assert_eq!(
        ui_opacity(&app, sheet),
        1.0,
        "the sheet surface stays opaque through the exit slide"
    );
    // The barrier fades through its background alpha (never the
    // overlay's UiOpacity, which would wash the sheet out with it).
    let exit_scrim_alpha = background_alpha(&app, scrim);
    assert!(
        exit_scrim_alpha > 0.0 && exit_scrim_alpha < settled_scrim_alpha,
        "the barrier fades on the same clock, got {exit_scrim_alpha} of {settled_scrim_alpha}"
    );
    assert_eq!(
        ui_opacity(&app, scrim),
        1.0,
        "the scrim node opacity itself never fades"
    );
    assert_eq!(display_of(&app, sheet), Display::Flex);
    assert!(advance_until_hidden(&mut app, sheet, 40));
    let hidden_offset = translation_percent(&app, sheet);
    assert!(
        (hidden_offset.y - 100.0).abs() < 0.01,
        "a settled exit ends translated by the full sheet height, got {}%",
        hidden_offset.y
    );
    assert_eq!(ui_opacity(&app, sheet), 0.0);

    // Reopen restarts from the hidden position (Flutter `forward(from: 0)`).
    {
        let mut commands = app.world_mut().commands();
        open_sheet(&mut commands, sheet);
    }
    app.update();
    assert_eq!(display_of(&app, sheet), Display::Flex);
    let reopen_start = translation_percent(&app, sheet).y;
    assert!(
        reopen_start <= 100.0 && reopen_start > 0.0,
        "reopen restarts at the hidden position, got {reopen_start}%"
    );
    settle_frames(&mut app, 4);
    let reopen_mid = translation_percent(&app, sheet).y;
    assert!(
        reopen_mid > 0.0 && reopen_mid < reopen_start,
        "entry slides monotonically inwards: {reopen_start}% -> {reopen_mid}%"
    );
    assert!(
        reopen_mid < 65.0,
        "legacyDecelerate front-loads entry (majority travelled by ~80 ms), got {reopen_mid}%"
    );
    settle_frames(&mut app, 20);
    assert_eq!(
        translation_percent(&app, sheet),
        Vec2::ZERO,
        "entry ends docked at zero offset"
    );
    assert_eq!(ui_opacity(&app, sheet), 1.0);
    assert_eq!(ui_opacity(&app, scrim), 1.0);

    // Side sheets slide horizontally by their own width, leading out left.
    let side = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .modal()
            .width(150.0)
            .title("Page")
            .spawn(parent, theme)
    });
    assert_eq!(translation_percent(&app, side), Vec2::ZERO);
    {
        let mut commands = app.world_mut().commands();
        dismiss_sheet(&mut commands, side, DismissReason::Escape);
    }
    app.update();
    settle_frames(&mut app, 3);
    let side_mid = translation_percent(&app, side);
    assert!(
        side_mid.x < 0.0 && side_mid.x > -100.0,
        "mid-exit leading side sheet slides left partway, got {}%",
        side_mid.x
    );
    assert!(advance_until_hidden(&mut app, side, 40));
    let side_hidden = translation_percent(&app, side);
    assert!(
        (side_hidden.x + 100.0).abs() < 0.01,
        "a settled side exit ends translated by the full width, got {}%",
        side_hidden.x
    );
}

#[test]
fn sheet_drag_release_settles_without_teleport_and_flings() {
    // Flutter's `_handleDragEnd`: past 700 dp/s the sheet flings, otherwise
    // it settles by position — and the controller animates the remaining
    // distance instead of resetting, so a release must never teleport the
    // surface to its detent. Detent expand/collapse tweens the height too.
    let mut app = test_app_with_step(Duration::from_millis(10));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Drag").spawn(parent, theme)
    });
    app.world_mut()
        .get_mut::<Md3SheetState>(sheet)
        .expect("sheet state")
        .sheet_height_dp = 200.0;

    // Slow outward drag: 6 x 5 dp at 10 ms steps estimates 500 dp/s, below
    // both the 700 dp/s fling threshold and the 1000 dp/s dismiss velocity.
    app.world_mut().trigger(PointerDragStart {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Acceptance segment past the 18dp slop (see helpers::swipe_sheet).
    app.world_mut().trigger(PointerDrag {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 19.0),
        delta: Vec2::new(0.0, 19.0),
    });
    for _ in 0..6 {
        app.world_mut().trigger(PointerDrag {
            entity: sheet,
            pointer: pointer(),
            button: PointerButton::Primary,
            distance: Vec2::new(0.0, 30.0),
            delta: Vec2::new(0.0, 5.0),
        });
        app.update();
    }
    assert_eq!(
        app.world().get::<Node>(sheet).expect("sheet node").bottom,
        Val::Px(-30.0),
        "the surface follows the pointer 1:1 while dragging"
    );
    assert_eq!(sheet_state(&app, sheet).drag_offset, 30.0);

    app.world_mut().trigger(PointerDragEnd {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 30.0),
    });
    app.update();
    let state = sheet_state(&app, sheet);
    assert_eq!(state.detent, Md3SheetDetent::Collapsed);
    assert_eq!(state.drag_offset, 0.0);
    assert_eq!(
        app.world().get::<Node>(sheet).expect("sheet node").bottom,
        Val::ZERO,
        "the pixel drag channel hands over to the timed slide on release"
    );
    // 30 dp of a 200 dp sheet = 15%: the settle starts there (no teleport
    // to zero) and closes in on the detent over the next frames.
    let release_offset = translation_percent(&app, sheet).y;
    assert!(
        release_offset > 0.0 && release_offset <= 15.0,
        "settle starts at the release fraction, got {release_offset}%"
    );
    settle_frames(&mut app, 2);
    let settling = translation_percent(&app, sheet).y;
    assert!(
        settling > 0.0 && settling < release_offset,
        "settle animates monotonically to the detent: {release_offset}% -> {settling}%"
    );
    settle_frames(&mut app, 10);
    assert!(
        translation_percent(&app, sheet).y.abs() < 0.01,
        "settle ends docked at zero offset"
    );

    // An inward fling never expands a Flutter BottomSheet; the surface
    // settles back at its open content extent.
    app.world_mut().trigger(PointerDragStart {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Acceptance segment past the 18dp slop (see helpers::swipe_sheet).
    app.world_mut().trigger(PointerDrag {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, -19.0),
        delta: Vec2::new(0.0, -19.0),
    });
    for _ in 0..4 {
        app.world_mut().trigger(PointerDrag {
            entity: sheet,
            pointer: pointer(),
            button: PointerButton::Primary,
            distance: Vec2::new(0.0, -80.0),
            delta: Vec2::new(0.0, -20.0),
        });
        app.update();
    }
    app.world_mut().trigger(PointerDragEnd {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, -80.0),
    });
    app.update();
    assert_eq!(sheet_state(&app, sheet).detent, Md3SheetDetent::Collapsed);
    assert_eq!(
        app.world().get::<Node>(sheet).expect("sheet node").height,
        Val::Auto,
        "upward drag leaves the content-sized surface height unchanged"
    );
    settle_frames(&mut app, 40);
    assert!(
        translation_percent(&app, sheet).y.abs() < 0.01,
        "the upward gesture settles docked at zero offset"
    );

    // A fast outward fling (30 dp in one 10 ms event = 3000 dp/s) dismisses
    // even though the distance alone is below the threshold.
    app.world_mut().trigger(PointerDragStart {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Acceptance segment past the 18dp slop (see helpers::swipe_sheet).
    app.world_mut().trigger(PointerDrag {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 19.0),
        delta: Vec2::new(0.0, 19.0),
    });
    app.world_mut().trigger(PointerDrag {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 30.0),
        delta: Vec2::new(0.0, 30.0),
    });
    app.update();
    app.world_mut().trigger(PointerDragEnd {
        entity: sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 30.0),
    });
    app.update();
    assert_eq!(sheet_state(&app, sheet).detent, Md3SheetDetent::Hidden);
    assert!(advance_until_hidden(&mut app, sheet, 60));
}

#[test]
fn bottom_sheet_animation_style_overrides_durations_and_curves() {
    use bevy_ui_foundation::{AnimatedOpacityState, AnimatedTransformState, EasingCurve};
    use bevy_ui_material::components::containment::sheets_carousel::Md3SheetAnimationStyle;

    let mut app = test_app_with_step(Duration::from_millis(100));
    let style = Md3SheetAnimationStyle::default()
        .duration_secs(0.4)
        .reverse_duration_secs(0.8)
        .curve(EasingCurve::EaseIn)
        .reverse_curve(EasingCurve::Linear);
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Styled")
            .animation_style(style)
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world()
            .get::<Md3SheetAnimationStyle>(sheet)
            .copied()
            .expect("animation style component"),
        style
    );

    // Exit uses the reverse duration and reverse curve override.
    {
        let mut commands = app.world_mut().commands();
        dismiss_sheet(&mut commands, sheet, DismissReason::Action);
    }
    app.update();
    let exit_curve = app
        .world()
        .get::<AnimatedTransformState>(sheet)
        .expect("transform state")
        .offset_y_timed
        .as_ref()
        .expect("exit timed curve");
    assert_eq!(exit_curve.curve, EasingCurve::Linear);
    assert!((exit_curve.duration_secs - 0.8).abs() < 1e-4);
    // The surface carries no opacity curve: Flutter slides it out opaque.
    assert!(
        app.world()
            .get::<AnimatedOpacityState>(sheet)
            .expect("opacity state")
            .timed
            .is_none(),
        "the exit runs on the slide only, with no surface fade"
    );

    // The 800 ms override keeps the sheet visible well past the stock
    // 200 ms exit; its linear slide is strictly between the endpoints.
    settle_frames(&mut app, 2);
    assert_eq!(display_of(&app, sheet), Display::Flex);
    let mid_exit = translation_percent(&app, sheet).y;
    assert!(
        mid_exit > 0.0 && mid_exit < 100.0,
        "800 ms linear exit is mid-flight after 200 ms, got {mid_exit}%"
    );
    assert!(advance_until_hidden(&mut app, sheet, 16));

    // Reopen uses the forward duration and forward curve override.
    {
        let mut commands = app.world_mut().commands();
        open_sheet(&mut commands, sheet);
    }
    app.update();
    let enter_curve = app
        .world()
        .get::<AnimatedTransformState>(sheet)
        .expect("transform state")
        .offset_y_timed
        .as_ref()
        .expect("enter timed curve");
    assert_eq!(enter_curve.curve, EasingCurve::EaseIn);
    assert!((enter_curve.duration_secs - 0.4).abs() < 1e-4);
    assert!(
        app.world()
            .get::<AnimatedOpacityState>(sheet)
            .expect("opacity state")
            .timed
            .is_none(),
        "the entry runs on the slide only, with no surface fade"
    );

    settle_frames(&mut app, 1);
    let mid_enter = translation_percent(&app, sheet).y;
    assert!(
        mid_enter > 0.0 && mid_enter < 100.0,
        "400 ms entry is mid-flight after 100 ms, got {mid_enter}%"
    );
    settle_frames(&mut app, 8);
    assert_eq!(translation_percent(&app, sheet), Vec2::ZERO);
    assert!((ui_opacity(&app, sheet) - 1.0).abs() < 1e-4);
}

#[test]
fn bottom_sheet_no_animation_snaps_dismiss_and_reopen_end_states() {
    use bevy_ui_material::components::containment::sheets_carousel::Md3SheetAnimationStyle;

    let mut app = test_app_with_step(Duration::from_millis(100));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Instant")
            .no_animation()
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world()
            .get::<Md3SheetAnimationStyle>(sheet)
            .copied()
            .expect("animation style component"),
        Md3SheetAnimationStyle::NO_ANIMATION
    );
    let scrim = scrim_for(&mut app, sheet);

    // Dismissal snaps to the hidden endpoint in the same dismissal frame.
    {
        let mut commands = app.world_mut().commands();
        dismiss_sheet(&mut commands, sheet, DismissReason::Action);
    }
    app.update();
    assert_eq!(display_of(&app, sheet), Display::None);
    assert_eq!(ui_opacity(&app, sheet), 0.0);
    assert_eq!(display_of(&app, scrim), Display::None);
    app.update();
    assert_eq!(translation_percent(&app, sheet).y, 100.0);

    // Reopen snaps to the docked, opaque endpoint immediately.
    {
        let mut commands = app.world_mut().commands();
        open_sheet(&mut commands, sheet);
    }
    app.update();
    assert_eq!(display_of(&app, sheet), Display::Flex);
    assert_eq!(translation_percent(&app, sheet), Vec2::ZERO);
    assert_eq!(display_of(&app, scrim), Display::Flex);
    app.update();
    assert_eq!(ui_opacity(&app, sheet), 1.0);
    assert_eq!(ui_opacity(&app, scrim), 1.0);
}

#[test]
fn modal_route_spawn_plays_the_entry_slide() {
    // Parity #346: Flutter's `showModalBottomSheet` route slides the
    // sheet in over its 250 ms controller (`bottom_sheet.dart:29,695`);
    // a route spawn must therefore start fully out and settle docked,
    // opaque throughout (only the barrier fades, #309). A declarative
    // spawn stays settled (covered above).
    let mut app = test_app_with_step(Duration::from_millis(16));
    let parent = app.world_mut().spawn(Node::default()).id();
    let theme = current_theme(&app);
    let sheet = {
        let mut commands = app.world_mut().commands();
        show_modal_bottom_sheet(
            &mut commands,
            parent,
            &theme,
            Md3BottomSheet::new().title("Route"),
            |_| {},
        )
    };
    app.update();
    let start = translation_percent(&app, sheet);
    assert!(
        start.y > 90.0,
        "route entry starts (nearly) fully out, got {}%",
        start.y
    );
    assert_eq!(ui_opacity(&app, sheet), 1.0, "the surface never fades in");
    // The barrier fades in on the route clock (`PopupRoute.barrierCurve`
    // = ease over the 250 ms enter): mid-entry its opacity is strictly
    // between the ends while the surface is already opaque.
    let scrim = scrim_for(&mut app, sheet);
    settle_frames(&mut app, 3);
    let scrim_mid = background_alpha(&app, scrim);
    assert!(
        scrim_mid > 0.05 && scrim_mid < 0.25,
        "barrier is mid-fade during entry, got alpha {scrim_mid}"
    );
    settle_frames(&mut app, 20);
    assert_eq!(
        translation_percent(&app, sheet),
        Vec2::ZERO,
        "entry ends docked after 250 ms"
    );
    assert_eq!(ui_opacity(&app, sheet), 1.0);
    let scrim_settled = background_alpha(&app, scrim);
    assert!(
        scrim_settled > scrim_mid && scrim_settled > 0.35,
        "barrier ends fully faded in, got alpha {scrim_settled}"
    );
}

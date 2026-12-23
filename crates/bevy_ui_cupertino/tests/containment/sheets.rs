//! Sheets tests, split from `containment`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::FocusedInput;
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::backend::HitData;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerPress};
use bevy::picking::pointer::PointerButton;
use bevy::ui::{BackgroundColor, Node, UiTransform, Val};
use bevy::ui_widgets::{Button, ModalDialogBarrier, RequestClose};

use bevy_ui_cupertino::components::containment::{
    CupertinoSheet, CupertinoSheetCoverKind, CupertinoSheetCoveredDim, CupertinoSheetDismissReason,
    CupertinoSheetDismissed, CupertinoSheetDragHandle, CupertinoSheetRoot, CupertinoSheetScrim,
    CupertinoSheetStack, CupertinoSheetState, CupertinoSheetText, CupertinoSheetTextRole,
    SHEET_CORNER_RADIUS_DP, SHEET_COVERED_DIM_COLOR_DARK, SHEET_COVERED_DIM_COLOR_LIGHT,
    SHEET_COVERED_DIM_OPACITY, SHEET_COVERED_MID_UP_OFFSET, SHEET_COVERED_SCALE,
    SHEET_COVERING_RESTING_OFFSET, SHEET_DISMISS_THRESHOLD, SHEET_DROPPED_DRAG_DURATION_MS,
    SHEET_MIN_FLING_VELOCITY, SHEET_ROUTE_DURATION_MS, SHEET_STRETCH_BACK_DURATION_MS,
    SHEET_STRETCHED_TOP_GAP_RATIO, SHEET_TOP_GAP_RATIO, fast_ease_in_to_slow_ease_out,
    sheet_covering_resting_offset_percent,
};
use bevy_ui_cupertino::foundation::EasingCurve;

use super::common::{
    children_of, containment_test_app, descendants_with, find_component, find_descendant_with, tick,
};
use super::{pointer, spawn_in_root};

/// Collects every event of type `$event` triggered on `$target`.
macro_rules! collect_events {
    ($app:ident, $target:expr, $event:ty) => {{
        let sink: Arc<Mutex<Vec<$event>>> = Arc::new(Mutex::new(Vec::new()));
        let handle = Arc::clone(&sink);
        $app.world_mut()
            .entity_mut($target)
            .observe(move |event: On<$event>| {
                handle.lock().unwrap().push((*event).clone());
            });
        sink
    }};
}

/// Triggers a primary-button pointer drag on `entity`.
fn drag_pointer(app: &mut App, entity: Entity, delta: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::ZERO,
        delta,
    });
}

/// Triggers a primary-button press on `entity` (a barrier press becomes
/// a `RequestClose` through the modal-dialog plugin).
fn press_pointer(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        count: 1,
    });
    app.update();
}

/// Triggers the end of a primary-button pointer drag on `entity`.
fn end_pointer_drag(app: &mut App, entity: Entity, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance,
    });
}

// ---------------------------------------------------------------------------
// Sheets
// ---------------------------------------------------------------------------

#[test]
fn sheet_geometry_and_scrim() {
    let mut app = containment_test_app();
    let body = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new()
            .title("Sheet")
            .row("Row")
            .show_drag_handle(true)
            .spawn(commands, parent, theme)
    });

    let node = app.world().get::<Node>(body).unwrap();
    assert_eq!(
        node.height,
        Val::Percent((1.0 - SHEET_TOP_GAP_RATIO) * 100.0)
    );
    assert_eq!(
        app.world()
            .get::<Node>(body)
            .unwrap()
            .border_radius
            .top_left
            .x,
        Val::Px(SHEET_CORNER_RADIUS_DP)
    );
    let state = app.world().get::<CupertinoSheetState>(body).unwrap();
    assert!(state.presented);
    assert!((state.top_gap_ratio - SHEET_TOP_GAP_RATIO).abs() < f32::EPSILON);
    assert!(state.enable_drag);
    assert!(app.world().get::<CupertinoSheetRoot>(body).is_some());
    assert!(find_descendant_with::<CupertinoSheetDragHandle>(&app, body).is_some());

    let scrim = find_component::<CupertinoSheetScrim>(&mut app);
    assert_eq!(
        app.world().get::<CupertinoSheetScrim>(scrim).unwrap().sheet,
        body
    );
    let overlay = app.world().get::<ChildOf>(scrim).unwrap().parent();
    let order = children_of(&app, overlay);
    assert!(
        order.iter().position(|entity| *entity == scrim).unwrap()
            < order.iter().position(|entity| *entity == body).unwrap()
    );

    let texts = descendants_with::<CupertinoSheetText>(&app, body);
    assert_eq!(texts.len(), 2);
    assert!(texts.iter().any(|entity| {
        app.world().get::<CupertinoSheetText>(*entity).unwrap().role
            == CupertinoSheetTextRole::Title
    }));
}

#[test]
fn sheet_drag_past_threshold_dismisses() {
    let mut state = CupertinoSheetState::new(true);
    assert_eq!(state.progress(), 1.0);
    state.drag_update(0.6);
    assert!(state.dragging);
    assert!((state.progress() - 0.4).abs() < 1e-6);
    assert!(!state.drag_end(0.0));
    assert!(!state.presented);
    assert_eq!(state.detent.to, 0.0);
    assert_eq!(
        state.detent.duration_secs,
        SHEET_DROPPED_DRAG_DURATION_MS as f32 / 1000.0
    );
    let _ = state.advance(1.0, false);
    assert!(state.progress() <= 1e-4);
}

#[test]
fn sheet_slow_drag_snaps_back() {
    let mut state = CupertinoSheetState::new(true);
    state.drag_update(0.2);
    let remaining = 1.0 - state.drag_offset;
    assert!(state.drag_end(0.0));
    assert!(state.presented);
    assert_eq!(state.detent.to, 1.0);
    let _ = state.advance(1.0, false);
    assert_eq!(state.progress(), 1.0);
    assert!(remaining > SHEET_DISMISS_THRESHOLD);
}

#[test]
fn sheet_fling_dismisses() {
    let mut state = CupertinoSheetState::new(true);
    state.drag_update(0.05);
    assert!(!state.drag_end(SHEET_MIN_FLING_VELOCITY + 0.5));
    assert!(!state.presented);

    let mut upward = CupertinoSheetState::new(true);
    upward.drag_update(0.05);
    assert!(upward.drag_end(-SHEET_MIN_FLING_VELOCITY - 0.5));

    let mut locked = CupertinoSheetState::new(true);
    locked.enable_drag = false;
    locked.drag_update(0.5);
    assert_eq!(locked.drag_offset, 0.0);
}

#[test]
fn sheet_scrim_dismiss_emits() {
    // Migrated to the settled-event contract: the dismiss starts the
    // exit (no event, non-pickable, no tab group) and
    // `CupertinoSheetDismissed` fires only once the 500 ms route
    // settles at zero.
    let mut app = containment_test_app();
    let body = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new()
            .inline_preview(true)
            .barrier_dismissible(true)
            .spawn(commands, parent, theme)
    });
    let scrim = find_component::<CupertinoSheetScrim>(&mut app);
    let events = collect_events!(app, body, CupertinoSheetDismissed);

    // The scrim is a `ModalDialogBarrier`: a press becomes a gated
    // `RequestClose` from the modal-dialog plugin (no `Button` path).
    assert!(app.world().get::<ModalDialogBarrier>(scrim).is_some());
    assert!(app.world().get::<Button>(scrim).is_none());
    press_pointer(&mut app, scrim);

    assert!(
        !app.world()
            .get::<CupertinoSheetState>(body)
            .unwrap()
            .presented
    );
    assert!(
        events.lock().unwrap().is_empty(),
        "no dismissed event while the exit is still animating"
    );
    app.update();
    assert_eq!(
        app.world().get::<Pickable>(body),
        Some(&Pickable::IGNORE),
        "body is non-pickable during the exit"
    );
    assert_eq!(
        app.world().get::<Pickable>(scrim),
        Some(&Pickable::IGNORE),
        "scrim is non-pickable during the exit"
    );
    assert!(
        app.world().get::<TabGroup>(body).is_none(),
        "modal tab group is dropped during the exit"
    );

    for _ in 0..4 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }
    let events = events.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].entity, body);
    assert_eq!(events[0].reason, CupertinoSheetDismissReason::Scrim);
}

#[test]
fn sheet_escape_dismisses() {
    // Flutter sheet routes are non-dismissible by default
    // (`barrierDismissible: false`, `cupertino/sheet.dart:776-779`):
    // Escape on a default sheet is gated and does nothing.
    let mut app = containment_test_app();
    let body = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    let events = collect_events!(app, body, CupertinoSheetDismissed);

    let escape = |app: &mut App, focused: Entity| {
        app.world_mut().trigger(FocusedInput::new(
            focused,
            KeyboardInput {
                key_code: KeyCode::Escape,
                logical_key: Key::Escape,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            },
            Entity::PLACEHOLDER,
        ));
        app.update();
    };
    escape(&mut app, body);
    assert!(
        app.world()
            .get::<CupertinoSheetState>(body)
            .unwrap()
            .presented,
        "default (non-dismissible) sheet ignores Escape"
    );
    assert!(events.lock().unwrap().is_empty());

    // The explicit opt-in dismisses on Escape (settled-event
    // contract: no event until the exit settles).
    let mut app = containment_test_app();
    let body = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new()
            .inline_preview(true)
            .barrier_dismissible(true)
            .spawn(commands, parent, theme)
    });
    let events = collect_events!(app, body, CupertinoSheetDismissed);
    escape(&mut app, body);

    assert!(
        !app.world()
            .get::<CupertinoSheetState>(body)
            .unwrap()
            .presented
    );
    assert!(
        events.lock().unwrap().is_empty(),
        "no dismissed event while the exit is still animating"
    );
    for _ in 0..4 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }
    let events = events.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].reason, CupertinoSheetDismissReason::Escape);
}

#[test]
fn sheet_request_close_dismisses() {
    // `barrier_dismissible` gates `RequestClose` exactly like Escape:
    // a default sheet ignores it, the opt-in dismisses.
    let mut app = containment_test_app();
    let body = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    let events = collect_events!(app, body, CupertinoSheetDismissed);
    app.world_mut().trigger(RequestClose { source: body });
    app.update();
    assert!(
        app.world()
            .get::<CupertinoSheetState>(body)
            .unwrap()
            .presented,
        "default (non-dismissible) sheet ignores RequestClose"
    );
    assert!(events.lock().unwrap().is_empty());

    let mut app = containment_test_app();
    let body = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new()
            .inline_preview(true)
            .barrier_dismissible(true)
            .spawn(commands, parent, theme)
    });
    let events = collect_events!(app, body, CupertinoSheetDismissed);

    app.world_mut().trigger(RequestClose { source: body });
    app.update();

    assert!(
        !app.world()
            .get::<CupertinoSheetState>(body)
            .unwrap()
            .presented
    );
    assert!(
        events.lock().unwrap().is_empty(),
        "no dismissed event while the exit is still animating"
    );
    for _ in 0..4 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }
    assert_eq!(
        events.lock().unwrap()[0].reason,
        CupertinoSheetDismissReason::Escape
    );
}

#[test]
fn sheet_entry_animates_over_the_500ms_route() {
    let mut app = containment_test_app();
    let body = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new()
            .title("Sheet")
            .spawn(commands, parent, theme)
    });
    let state = app.world().get::<CupertinoSheetState>(body).unwrap();
    assert!(state.presented);
    assert_eq!(
        state.detent.duration_secs,
        SHEET_ROUTE_DURATION_MS as f32 / 1000.0
    );
    assert_eq!(state.progress(), 0.0, "spawned sheets animate in");
    assert_eq!(
        app.world().get::<UiTransform>(body).unwrap().translation.y,
        Val::Percent(100.0)
    );

    // 125 ms in: fastEaseInToSlowEaseOut(0.25) ~= 0.665 presented.
    tick(&mut app, std::time::Duration::from_millis(125));
    let progress = app
        .world()
        .get::<CupertinoSheetState>(body)
        .unwrap()
        .progress();
    assert!((0.55..0.80).contains(&progress), "progress {progress}");
    assert!((progress - fast_ease_in_to_slow_ease_out(0.25)).abs() < 0.02);

    // 250 ms in the sheet is most of the way presented but the 500 ms route
    // is far from done (its curve reaches ~0.94 by halfway).
    tick(&mut app, std::time::Duration::from_millis(125));
    let state = app.world().get::<CupertinoSheetState>(body).unwrap();
    assert!((0.90..0.99).contains(&state.progress()));
    assert!(state.is_animating());
    let translation = app.world().get::<UiTransform>(body).unwrap().translation.y;
    assert_eq!(translation, Val::Percent((1.0 - state.progress()) * 100.0));

    // Past 300 ms it is still animating; it completes at 500 ms.
    tick(&mut app, std::time::Duration::from_millis(50));
    assert!(
        app.world()
            .get::<CupertinoSheetState>(body)
            .unwrap()
            .is_animating()
    );
    tick(&mut app, std::time::Duration::from_millis(125));
    tick(&mut app, std::time::Duration::from_millis(125));
    let state = app.world().get::<CupertinoSheetState>(body).unwrap();
    assert_eq!(state.progress(), 1.0);
    assert!(!state.is_animating());
    assert_eq!(
        app.world().get::<UiTransform>(body).unwrap().translation.y,
        Val::Percent(0.0)
    );
}

#[test]
fn sheet_inline_preview_spawns_settled() {
    let mut app = containment_test_app();
    let body = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new()
            .top_gap_ratio(0.0)
            .show_drag_handle(true)
            .title("Sheet")
            .inline_preview(true)
            .spawn(commands, parent, theme)
    });
    let state = app.world().get::<CupertinoSheetState>(body).unwrap();
    assert!(state.presented);
    assert_eq!(state.progress(), 1.0, "inline sheets spawn settled");
    assert!(!state.is_animating());
    assert_eq!(state.top_gap_ratio, 0.0);
    assert_eq!(
        app.world().get::<UiTransform>(body).unwrap().translation.y,
        Val::Percent(0.0)
    );
    assert!(
        CupertinoSheet::new()
            .inline_preview(true)
            .is_inline_preview()
    );
    assert!(!CupertinoSheet::new().is_inline_preview());
}

#[test]
fn sheet_route_present_and_dismiss_run_500ms() {
    let mut state = CupertinoSheetState::new(true);
    state.dismiss();
    assert_eq!(state.detent.duration_secs, 0.5);
    let _ = state.advance(0.25, false);
    // Reverse travel under the flipped curve: mostly gone by halfway.
    assert!(state.progress() < 0.15, "progress {}", state.progress());
    let _ = state.advance(0.25, false);
    assert_eq!(state.progress(), 0.0);

    state.present();
    assert_eq!(state.detent.duration_secs, 0.5);
    let _ = state.advance(0.25, false);
    assert!(state.progress() > 0.9, "progress {}", state.progress());
}

#[test]
fn sheet_pointer_drag_updates_transform_mid_drag() {
    let mut app = containment_test_app();
    let body = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    // Let the entry route finish.
    for _ in 0..4 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(body)
            .unwrap()
            .progress(),
        1.0
    );
    let events = collect_events!(app, body, CupertinoSheetDismissed);

    // Headless drags normalize against the 600 dp fallback height: 300 dp is
    // half the sheet, and the body transform follows immediately.
    drag_pointer(&mut app, body, Vec2::new(0.0, 300.0));
    app.update();
    let state = app.world().get::<CupertinoSheetState>(body).unwrap();
    assert!(state.dragging);
    assert!((state.progress() - 0.5).abs() < 1e-6);
    assert_eq!(
        app.world().get::<UiTransform>(body).unwrap().translation.y,
        Val::Percent(50.0)
    );

    // Releasing past the dismiss threshold dismisses by drag
    // (settled-event contract: the 300 ms settle runs first).
    end_pointer_drag(&mut app, body, Vec2::new(0.0, 300.0));
    app.update();
    assert!(
        !app.world()
            .get::<CupertinoSheetState>(body)
            .unwrap()
            .presented
    );
    assert!(
        events.lock().unwrap().is_empty(),
        "no dismissed event while the drag settle is animating"
    );
    for _ in 0..3 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }
    let events = events.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].reason, CupertinoSheetDismissReason::Drag);
}

#[test]
fn sheet_barrier_is_transparent_and_non_dismissible_by_default() {
    let mut app = containment_test_app();
    let body = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    let scrim = find_component::<CupertinoSheetScrim>(&mut app);
    let state = app.world().get::<CupertinoSheetState>(body).unwrap();
    assert!(!state.barrier_dismissible);
    assert_eq!(state.barrier_color, Color::NONE);
    assert_eq!(
        app.world().get::<BackgroundColor>(scrim).unwrap().0,
        Color::NONE
    );
    let events = collect_events!(app, body, CupertinoSheetDismissed);

    assert!(app.world().get::<ModalDialogBarrier>(scrim).is_some());
    assert!(app.world().get::<Button>(scrim).is_none());
    press_pointer(&mut app, scrim);

    assert!(
        app.world()
            .get::<CupertinoSheetState>(body)
            .unwrap()
            .presented
    );
    assert!(events.lock().unwrap().is_empty());
}

#[test]
fn sheet_upward_drag_stretches_then_springs_back() {
    let mut state = CupertinoSheetState::new(true);
    state.drag_update(-0.004);
    assert!((state.stretch - 0.5).abs() < 1e-6);
    assert!((state.effective_top_gap_ratio() - 0.076).abs() < 1e-6);
    assert_eq!(state.progress(), 1.0, "stretch does not dismiss");

    assert!(state.drag_end(0.0));
    assert!(state.presented);
    assert_eq!(
        state.stretch_detent.duration_secs,
        SHEET_STRETCH_BACK_DURATION_MS as f32 / 1000.0
    );
    assert_eq!(SHEET_STRETCHED_TOP_GAP_RATIO, 0.072);
    let _ = state.advance(0.09, false);
    assert!(
        state.stretch > 0.05 && state.stretch < 0.5,
        "stretch {}",
        state.stretch
    );
    let _ = state.advance(1.0, false);
    assert_eq!(state.stretch, 0.0);
    assert_eq!(state.effective_top_gap_ratio(), SHEET_TOP_GAP_RATIO);
}

#[test]
fn sheet_stretch_then_downward_drag_past_threshold_dismisses() {
    // Regression: an upward stretch followed by a downward drag past
    // the dismiss threshold must dismiss. Before the fix the downward
    // delta left `stretch > 0` untouched and `drag_end` always took
    // the stretch-back branch, ignoring threshold and velocity.
    let mut state = CupertinoSheetState::new(true);
    state.drag_update(-0.004);
    assert!((state.stretch - 0.5).abs() < 1e-6, "stretched upward");

    // Pull down far past the threshold: the stretch (0.004 of height)
    // unwinds first, the rest (0.596) becomes dismiss drag.
    state.drag_update(0.6);
    assert_eq!(state.stretch, 0.0, "downward drag unwinds the stretch");
    assert!(
        state.drag_offset > 1.0 - SHEET_DISMISS_THRESHOLD,
        "dismiss drag accumulated past the threshold: {}",
        state.drag_offset
    );
    assert!(!state.drag_end(0.0), "release past threshold dismisses");
    assert!(!state.presented);

    // A small downward drag that only unwinds part of the stretch
    // still springs back presented.
    let mut gentle = CupertinoSheetState::new(true);
    gentle.drag_update(-0.004);
    gentle.drag_update(0.002);
    assert!(gentle.stretch > 0.0, "partial unwind keeps some stretch");
    assert_eq!(gentle.drag_offset, 0.0);
    assert!(gentle.drag_end(0.0), "pure stretch release stays presented");
}

#[test]
fn covered_sheet_state_scales_and_dims() {
    let mut state = CupertinoSheetState::new(true);
    assert_eq!(state.covered_scale(), 1.0);
    assert_eq!(state.covered_dim_opacity(), 0.0);
    assert!(!state.covered_progress_manual);
    state.set_covered_progress(1.0);
    assert!(state.covered_progress_manual);
    assert!((state.covered_scale() - SHEET_COVERED_SCALE).abs() < 1e-6);
    assert!((state.covered_dim_opacity() - SHEET_COVERED_DIM_OPACITY).abs() < 1e-6);
    assert!((state.covered_offset_percent() - 7.0).abs() < 1e-6);
    state.clear_covered_progress_override();
    assert!(!state.covered_progress_manual);
}

#[test]
fn covered_offsets_and_dim_colour_follow_source_and_brightness() {
    // Manual host-driven coverage is Flutter's delegated covered-page
    // transition: +0.07 down, dim black (light) / 0xFFc8c8c8 (dark).
    let mut page = CupertinoSheetState::new(true);
    page.set_covered_progress(1.0);
    assert_eq!(page.covered_kind, CupertinoSheetCoverKind::CoveredPage);
    assert!((page.covered_offset_percent() - 7.0).abs() < 1e-6);
    assert_eq!(page.covered_dim_color(false), SHEET_COVERED_DIM_COLOR_LIGHT);
    assert_eq!(page.covered_dim_color(true), SHEET_COVERED_DIM_COLOR_DARK);

    // Stack auto-link coverage is sheet-on-sheet: −0.005 up.
    let mut stacked = CupertinoSheetState::new(true);
    stacked.set_covered_progress(0.5);
    stacked.covered_kind = CupertinoSheetCoverKind::SheetOnSheet;
    let shaped = EasingCurve::LinearToEaseOut.ease(0.5);
    assert!(
        (SHEET_COVERED_MID_UP_OFFSET * 100.0)
            .mul_add(-shaped, stacked.covered_offset_percent())
            .abs()
            < 1e-6
    );
    assert_eq!(
        stacked.covered_dim_color(true),
        SHEET_COVERED_DIM_COLOR_LIGHT
    );

    // The covering sheet rests at −0.02 while it covers another.
    assert!(
        SHEET_COVERING_RESTING_OFFSET
            .mul_add(-100.0, sheet_covering_resting_offset_percent(1.0, true))
            .abs()
            < 1e-6
    );
    assert_eq!(sheet_covering_resting_offset_percent(1.0, false), 0.0);
    assert_eq!(sheet_covering_resting_offset_percent(0.0, true), 0.0);
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "single cohesive end-to-end scenario; splitting would thread fixtures through helpers"
)]
fn stacked_sheets_auto_cover_and_uncover() {
    let mut app = containment_test_app();
    let below = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    // A single sheet is the top of its stack and is never covered.
    assert_eq!(
        app.world().resource::<CupertinoSheetStack>().sheets,
        [below]
    );
    for _ in 0..4 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }
    let state = app.world().get::<CupertinoSheetState>(below).unwrap();
    assert_eq!(state.progress(), 1.0);
    assert_eq!(state.covered_progress, 0.0);

    let above = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    assert_eq!(
        app.world().resource::<CupertinoSheetStack>().sheets,
        [below, above]
    );
    assert_eq!(
        app.world().resource::<CupertinoSheetStack>().top(),
        Some(above)
    );

    // Mid-entry the lower sheet mirrors the covering sheet's progress.
    tick(&mut app, std::time::Duration::from_millis(125));
    let above_progress = app
        .world()
        .get::<CupertinoSheetState>(above)
        .unwrap()
        .progress();
    assert!(
        (0.55..0.80).contains(&above_progress),
        "progress {above_progress}"
    );
    let below_state = app.world().get::<CupertinoSheetState>(below).unwrap();
    assert!((below_state.covered_progress - above_progress).abs() < 1e-6);
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(above)
            .unwrap()
            .covered_progress,
        0.0
    );

    for _ in 0..3 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }
    let below_state = app.world().get::<CupertinoSheetState>(below).unwrap();
    assert_eq!(below_state.progress(), 1.0);
    assert_eq!(below_state.covered_progress, 1.0);
    assert!((below_state.covered_scale() - SHEET_COVERED_SCALE).abs() < 1e-6);
    assert_eq!(
        app.world().get::<UiTransform>(below).unwrap().scale,
        Vec2::splat(SHEET_COVERED_SCALE)
    );
    // Sheet-on-sheet coverage (Flutter's secondary transition,
    // `cupertino/sheet.dart:395-423`): no dim overlay painting, the
    // body keeps its constant 12 dp top radius, and the scale pivots
    // at the top-centre — Bevy scales about the centre, so the step
    // shifts the translation by the covered offset (-0.5 %) plus the
    // top-pivot compensation `(scale - 1) * 50` %.
    let below_dim = descendants_with::<CupertinoSheetCoveredDim>(&app, below)
        .into_iter()
        .next()
        .expect("covered dim overlay");
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(below_dim)
            .unwrap()
            .0
            .alpha(),
        0.0,
        "sheet-on-sheet coverage paints no dim"
    );
    assert_eq!(
        app.world()
            .get::<Node>(below)
            .unwrap()
            .border_radius
            .top_left
            .x,
        Val::Px(SHEET_CORNER_RADIUS_DP)
    );
    let below_translation = app.world().get::<UiTransform>(below).unwrap().translation.y;
    let expected_below_y = Val::Percent(
        (SHEET_COVERED_SCALE - 1.0).mul_add(50.0, SHEET_COVERED_MID_UP_OFFSET * 100.0),
    );
    assert_eq!(below_translation, expected_below_y);
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(above)
            .unwrap()
            .covered_progress,
        0.0
    );

    // Dismissing the top sheet uncovers the lower one in reverse; while
    // the dismissal is still animating the sheet stays on the stack.
    app.world_mut()
        .get_mut::<CupertinoSheetState>(above)
        .unwrap()
        .dismiss();
    tick(&mut app, std::time::Duration::from_millis(250));
    let above_progress = app
        .world()
        .get::<CupertinoSheetState>(above)
        .unwrap()
        .progress();
    assert!(above_progress < 0.15, "progress {above_progress}");
    let below_state = app.world().get::<CupertinoSheetState>(below).unwrap();
    assert!((below_state.covered_progress - above_progress).abs() < 1e-6);
    assert_eq!(
        app.world().resource::<CupertinoSheetStack>().sheets,
        [below, above]
    );
    tick(&mut app, std::time::Duration::from_millis(250));
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(above)
            .unwrap()
            .progress(),
        0.0
    );
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(below)
            .unwrap()
            .covered_progress,
        0.0
    );
    assert_eq!(
        app.world().resource::<CupertinoSheetStack>().sheets,
        [below]
    );

    // Re-presenting the dismissed sheet pushes it back on top.
    app.world_mut()
        .get_mut::<CupertinoSheetState>(above)
        .unwrap()
        .present();
    for _ in 0..4 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }
    assert_eq!(
        app.world().resource::<CupertinoSheetStack>().sheets,
        [below, above]
    );
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(below)
            .unwrap()
            .covered_progress,
        1.0
    );
}

#[test]
fn sheet_covered_dim_overlay_alpha_follows_covered_progress() {
    let mut app = containment_test_app();
    let body = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    let dim = descendants_with::<CupertinoSheetCoveredDim>(&app, body)
        .into_iter()
        .next()
        .expect("each sheet paints a covered-dim overlay");
    assert_eq!(
        app.world()
            .get::<CupertinoSheetCoveredDim>(dim)
            .unwrap()
            .sheet,
        body
    );
    let dim_alpha =
        |app: &App, dim: Entity| app.world().get::<BackgroundColor>(dim).unwrap().0.alpha();
    assert_eq!(
        dim_alpha(&app, dim),
        0.0,
        "an uncovered sheet's dim overlay is fully transparent"
    );

    // Half covered: the painted alpha follows the shaped
    // `linearToEaseOut` progress, not the raw 0.5
    // (`cupertino/sheet.dart:484`).
    app.world_mut()
        .get_mut::<CupertinoSheetState>(body)
        .unwrap()
        .set_covered_progress(0.5);
    tick(&mut app, std::time::Duration::from_millis(16));
    let shaped_half = EasingCurve::LinearToEaseOut.ease(0.5);
    assert!(
        SHEET_COVERED_DIM_OPACITY
            .mul_add(shaped_half, -dim_alpha(&app, dim))
            .abs()
            < 1e-6,
        "half-covered dim alpha: {} (shaped {})",
        dim_alpha(&app, dim),
        shaped_half
    );

    // Fully covered: full dim opacity, and the body takes the sheet's
    // top corner radius so its clip keeps the dim inside the corners.
    app.world_mut()
        .get_mut::<CupertinoSheetState>(body)
        .unwrap()
        .set_covered_progress(1.0);
    tick(&mut app, std::time::Duration::from_millis(16));
    assert!(
        (dim_alpha(&app, dim) - SHEET_COVERED_DIM_OPACITY).abs() < 1e-6,
        "fully covered dim alpha: {}",
        dim_alpha(&app, dim)
    );
    // The animated radius lives on the body node now (full coverage
    // here), where the body's clip shapes the dim overlay.
    assert_eq!(
        app.world()
            .get::<Node>(body)
            .unwrap()
            .border_radius
            .top_left
            .x,
        Val::Px(SHEET_CORNER_RADIUS_DP)
    );

    // Clearing the manual override returns coverage to the auto-link; a
    // lone sheet is the stack top, so the dim goes transparent again.
    app.world_mut()
        .get_mut::<CupertinoSheetState>(body)
        .unwrap()
        .clear_covered_progress_override();
    tick(&mut app, std::time::Duration::from_millis(16));
    assert_eq!(dim_alpha(&app, dim), 0.0);
}

#[test]
fn manual_covered_progress_overrides_auto_link() {
    let mut app = containment_test_app();
    let below = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    for _ in 0..4 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }

    // Manual coverage wins over the auto-link's top-of-stack reset ...
    app.world_mut()
        .get_mut::<CupertinoSheetState>(below)
        .unwrap()
        .set_covered_progress(0.5);
    tick(&mut app, std::time::Duration::from_millis(16));
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(below)
            .unwrap()
            .covered_progress,
        0.5
    );

    // ... and over auto coverage from a sheet presented above it.
    let above = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    for _ in 0..4 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(below)
            .unwrap()
            .covered_progress,
        0.5
    );
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(above)
            .unwrap()
            .covered_progress,
        0.0
    );

    // Clearing the override hands coverage back to the auto-link.
    app.world_mut()
        .get_mut::<CupertinoSheetState>(below)
        .unwrap()
        .clear_covered_progress_override();
    tick(&mut app, std::time::Duration::from_millis(16));
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(below)
            .unwrap()
            .covered_progress,
        1.0
    );
}

#[test]
fn despawning_top_sheet_uncovers_below() {
    let mut app = containment_test_app();
    let below = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    for _ in 0..4 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }
    let above = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    for _ in 0..4 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(below)
            .unwrap()
            .covered_progress,
        1.0
    );

    let _ = app.world_mut().despawn(above);
    tick(&mut app, std::time::Duration::from_millis(16));
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(below)
            .unwrap()
            .covered_progress,
        0.0
    );
    assert_eq!(
        app.world().resource::<CupertinoSheetStack>().sheets,
        [below]
    );
    assert_eq!(
        app.world().resource::<CupertinoSheetStack>().top(),
        Some(below)
    );
}

#[test]
fn sheet_drag_with_ui_scale() {
    let mut app = containment_test_app();
    app.world_mut().insert_resource(bevy::ui::UiScale(2.0));
    let body = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    // Let the entry route finish.
    for _ in 0..4 {
        tick(&mut app, std::time::Duration::from_millis(125));
    }
    assert_eq!(
        app.world()
            .get::<CupertinoSheetState>(body)
            .unwrap()
            .progress(),
        1.0
    );

    // 600 window px is 300 dp: half of the 600 dp fallback height.
    drag_pointer(&mut app, body, Vec2::new(0.0, 600.0));
    app.update();
    let state = app.world().get::<CupertinoSheetState>(body).unwrap();
    assert!(state.dragging);
    assert!((state.progress() - 0.5).abs() < 1e-6);
    assert_eq!(
        app.world().get::<UiTransform>(body).unwrap().translation.y,
        Val::Percent(50.0)
    );
}

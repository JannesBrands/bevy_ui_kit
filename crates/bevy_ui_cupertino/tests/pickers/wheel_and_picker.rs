//! Wheel and picker tests, split from `pickers`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    deprecated,
    reason = "detached-wheel mirror tests pin the deprecated helpers' behaviour until the mirror moves in-crate"
)]

use super::common::shared::end_drag;
use super::common::shared::hit_data;
use super::helpers::wheel_column;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{Pointer, PointerClick};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, ComputedNode, Node, ScrollPosition, UiTransform, Val};
use bevy_a11y::AccessibilityNode;

use bevy_ui_cupertino::components::pickers::{
    CupertinoPicker, CupertinoPickerChanged, CupertinoPickerSelectedIndex, CupertinoWheelItemText,
    CupertinoWheelLayout, CupertinoWheelState, DEFAULT_ITEM_EXTENT, OVER_AND_UNDER_CENTER_OPACITY,
    SELECTION_OVERLAY_HORIZONTAL_MARGIN, SELECTION_OVERLAY_RADIUS,
};
use bevy_ui_cupertino::foundations::colors::{
    CupertinoBrightness, CupertinoColors, CupertinoUserInterfaceLevel,
};
use bevy_ui_cupertino::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use bevy_ui_cupertino::foundations::theme::{CupertinoBgColor, CupertinoThemeData};

use super::common::{children_of, pickers_test_app, theme, wheel};
use super::{drag, jump_wheel_to, pointer, press_key, settle, spawn_picker};

/// Ticks a wheel at 60 Hz until its motion phases finish.
fn settle_wheel(wheel: &mut CupertinoWheelState) {
    for _ in 0..10_000 {
        if !wheel.is_animating() {
            return;
        }
        let _ = wheel.tick(1.0 / 60.0);
    }
    panic!("wheel must settle");
}

/// Texts painted by the column's pool slots, in slot (top-to-bottom) order.
fn slot_texts(app: &App, column: Entity) -> Vec<String> {
    children_of(app, column)
        .into_iter()
        .map(|child| {
            app.world()
                .entity(child)
                .get::<Text>()
                .expect("pool slot text")
                .0
                .clone()
        })
        .collect()
}

/// Returns the selection overlay of a wheel root.
fn selection_overlay(app: &App, entity: Entity) -> Entity {
    app.world()
        .entity(entity)
        .get::<CupertinoWheelLayout>()
        .and_then(|layout| layout.overlay)
        .expect("selection overlay")
}

/// Triggers a line-unit mouse wheel notch.
///
/// Since WP-3 the foundation wheel system owns `MouseWheel`
/// messages (a line notch moves 53 px, Flutter's Linux embedder
/// `kScrollOffsetMultiplier`); the message has no entity target —
/// in these single-wheel tests the unmeasured-cursor candidate is
/// the spawned wheel. `entity` is kept for call-site symmetry.
fn scroll(app: &mut App, entity: Entity, lines: f32) {
    let _ = entity;
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y: lines,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Moved,
    });
}

/// Observes `CupertinoPickerChanged` on `entity`.
fn observe_picker_changes(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<(Entity, usize)>>> {
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<CupertinoPickerChanged>| {
            sink.lock()
                .expect("picker change log")
                .push((event.entity, event.index));
        });
    log
}

// ── Wheel geometry ───────────────────────────────────────────────────────

#[test]
fn wheel_metrics_match_the_ios_picker() {
    let wheel = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT);
    assert_eq!(wheel.item_extent(), 32.0);
    assert_eq!(wheel.visible_items(), 7);
    assert_eq!(wheel.drum_height(), 224.0);
    assert_eq!(wheel.selection_overlay_top(), 96.0);
    assert_eq!(wheel.item_center_y(0), 112.0);
    assert_eq!(wheel.column_offset_px(), 96.0);

    // A measured height (the 216 dp date picker) keeps the selected row centred.
    let measured = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT).with_height(216.0);
    assert_eq!(measured.drum_height(), 216.0);
    assert_eq!(measured.selection_overlay_top(), 92.0);
    assert_eq!(measured.item_center_y(0), 108.0);
}

#[test]
fn visible_items_are_normalized_to_an_odd_count() {
    assert_eq!(
        CupertinoWheelState::new(10, 32.0)
            .with_visible_items(6)
            .visible_items(),
        7
    );
    assert_eq!(
        CupertinoWheelState::new(10, 32.0)
            .with_visible_items(0)
            .visible_items(),
        1
    );
    assert_eq!(
        CupertinoWheelState::new(10, 32.0)
            .with_visible_items(200)
            .visible_items(),
        101
    );
    assert_eq!(
        CupertinoWheelState::new(10, 32.0)
            .with_visible_items(9)
            .visible_items(),
        9
    );
}

#[test]
fn item_extent_is_sanitized() {
    for extent in [0.0, -5.0, f32::NAN, f32::INFINITY] {
        assert_eq!(
            CupertinoWheelState::new(3, extent).item_extent(),
            DEFAULT_ITEM_EXTENT
        );
    }
    assert_eq!(CupertinoWheelState::new(3, 44.0).item_extent(), 44.0);
}

// ── Drag, snap, momentum, looping ────────────────────────────────────────

#[test]
fn drag_snaps_to_the_nearest_item() {
    let mut wheel = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT).with_initial_index(3);

    // Dragging down moves the wheel towards earlier items; 0.4 items springs back.
    assert_eq!(wheel.drag_by(0.4 * DEFAULT_ITEM_EXTENT), None);
    assert_eq!(wheel.offset(), 2.6);
    assert_eq!(wheel.end_drag(0.0), None);
    // A slow release springs to the item instead of teleporting there.
    assert_eq!(
        wheel.motion_phase(),
        bevy_ui_cupertino::components::pickers::CupertinoWheelMotionPhase::SpringSettle
    );
    assert_eq!(wheel.offset(), 2.6);
    settle_wheel(&mut wheel);
    assert_eq!(wheel.offset(), 3.0);
    assert_eq!(wheel.selected_index(), 3);

    // Dragging up past the halfway point selects the next item.
    assert_eq!(wheel.drag_by(-0.6 * DEFAULT_ITEM_EXTENT), Some(4));
    assert_eq!(wheel.end_drag(0.0), None);
    settle_wheel(&mut wheel);
    assert_eq!(wheel.selected_index(), 4);
    assert_eq!(wheel.offset(), 4.0);
}

#[test]
fn fling_momentum_lands_on_the_projected_item() {
    let mut wheel = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT).with_initial_index(2);
    assert_eq!(wheel.drag_by(-0.2 * DEFAULT_ITEM_EXTENT), None);
    assert_eq!(wheel.offset(), 2.2);

    // A fast upward fling hands 15 items/s to the momentum simulation.
    assert_eq!(wheel.end_drag(-480.0), None);
    assert!(wheel.velocity() > 0.0);

    let mut ticks: u32 = 0;
    while wheel.is_animating() && ticks < 10_000 {
        let _ = wheel.tick(1.0 / 60.0);
        ticks += 1;
    }
    assert!(ticks < 10_000, "momentum must settle");
    // WP-3/C33: the foundation FixedExtentSnap projects through the
    // iOS friction drag 0.135 (`final_x = start - v / ln(0.135)`,
    // `list_wheel_scroll_view.dart:517-529`): 70.4 px + ~240 px
    // lands past the last item and settles on item 9 (the old local
    // 8.0 decay landed on item 4).
    assert_eq!(wheel.selected_index(), 9);
    assert_eq!(wheel.offset(), 9.0);
}

#[test]
fn fling_friction_lands_exactly_on_the_settling_item() {
    // Flutter `FixedExtentScrollPhysics`
    // (`list_wheel_scroll_view.dart:509-571`): the iOS-drag projection
    // of this release lands *past* the last item (70.4 px + ~240 px
    // > 288 px), so scenarios 1–2 defer to the parent ballistics —
    // the adapter reports `Ballistic` while the bouncing momentum
    // coasts, then the snap settles exactly on item 9.
    use bevy_ui_cupertino::components::pickers::CupertinoWheelMotionPhase;

    let mut wheel = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT).with_initial_index(2);
    assert_eq!(wheel.drag_by(-0.2 * DEFAULT_ITEM_EXTENT), None);
    assert_eq!(wheel.end_drag(-480.0), None);
    assert_eq!(wheel.motion_phase(), CupertinoWheelMotionPhase::Ballistic);
    assert_eq!(wheel.offset(), 2.2, "release must not teleport");

    // Mid-flight the wheel is part-way to the edge and off-item.
    let _ = wheel.tick(0.1);
    assert_eq!(wheel.motion_phase(), CupertinoWheelMotionPhase::Ballistic);
    assert!(
        wheel.offset() > 2.2 && wheel.offset() < 9.0,
        "offset {}",
        wheel.offset()
    );

    settle_wheel(&mut wheel);
    assert!(!wheel.is_animating());
    assert_eq!(wheel.offset(), 9.0);
    assert_eq!(wheel.selected_index(), 9);
}

#[test]
fn slow_release_back_to_current_item_springs() {
    // Scenario 4: settling item == current item -> spring settle.
    use bevy_ui_cupertino::components::pickers::CupertinoWheelMotionPhase;

    let mut wheel = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT).with_initial_index(3);
    assert_eq!(wheel.drag_by(0.3 * DEFAULT_ITEM_EXTENT), None);
    assert_eq!(wheel.end_drag(-10.0), None);
    assert_eq!(
        wheel.motion_phase(),
        CupertinoWheelMotionPhase::SpringSettle
    );
    settle_wheel(&mut wheel);
    assert_eq!(wheel.offset(), 3.0);
}

#[test]
fn magnification_zoom_applies_to_the_centred_row_only() {
    // Flutter `_magnifyTransform` (`list_wheel_viewport.dart:1020-1026`):
    // with the magnifier on, the centred row scales by the configured
    // magnification (date/timer `2.35 / 2.1`); neighbours keep the
    // cylindrical foreshortening, and a plain picker (magnifier off,
    // zoom 1.0) is unscaled at the centre.
    let magnified = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT)
        .with_initial_index(3)
        .with_use_magnifier(true)
        .with_magnification(2.35 / 2.1);
    let centre = magnified.item_scale(3);
    assert!(
        (centre - 2.35 / 2.1).abs() < 1e-6,
        "centred row zoom {centre}"
    );
    assert!(magnified.item_scale(4) < centre, "neighbour not magnified");

    let plain = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT).with_initial_index(3);
    assert!((plain.item_scale(3) - 1.0).abs() < 1e-6);

    // Diameter ratio feeds the cylindrical term.
    let wide = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT)
        .with_initial_index(3)
        .with_diameter_ratio(100.0);
    let narrow = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT).with_initial_index(3);
    assert!(wide.item_scale(5) > narrow.item_scale(5));
}

#[test]
fn tap_to_item_scrolls_over_300ms_ease_in_out() {
    use bevy_ui_cupertino::components::pickers::{
        CupertinoWheelMotionPhase, WHEEL_TAP_TO_ITEM_DURATION_SECS,
    };

    assert!((WHEEL_TAP_TO_ITEM_DURATION_SECS - 0.3).abs() < f32::EPSILON);
    let mut wheel = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT);
    assert_eq!(wheel.animate_to_item(3), None);
    assert_eq!(wheel.motion_phase(), CupertinoWheelMotionPhase::TimedScroll);

    // Halfway through the 300 ms easeInOut the wheel sits halfway (1.5).
    let _ = wheel.tick(0.1);
    let _ = wheel.tick(0.05);
    assert!(
        (wheel.offset() - 1.5).abs() < 1e-3,
        "offset {}",
        wheel.offset()
    );
    assert!(wheel.is_animating());

    let _ = wheel.tick(0.1);
    let _ = wheel.tick(0.05);
    assert!(!wheel.is_animating());
    assert_eq!(wheel.offset(), 3.0);
    assert_eq!(wheel.selected_index(), 3);
}

#[test]
fn reduced_motion_snaps_every_wheel_phase_to_the_nearest_item() {
    // Ballistic phase.
    let mut flung = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT).with_initial_index(2);
    let _ = flung.drag_by(-0.6 * DEFAULT_ITEM_EXTENT);
    let _ = flung.end_drag(-480.0);
    assert!(flung.is_animating());
    let _ = flung.advance(1.0 / 60.0, true);
    assert!(!flung.is_animating());
    assert_eq!(flung.velocity(), 0.0);
    assert_eq!(flung.offset(), flung.offset().round());

    // Spring settle phase.
    let mut dragged = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT).with_initial_index(2);
    let _ = dragged.drag_by(-0.4 * DEFAULT_ITEM_EXTENT);
    let _ = dragged.end_drag(0.0);
    let _ = dragged.advance(1.0 / 60.0, true);
    assert_eq!(dragged.offset(), 2.0);
    assert_eq!(dragged.selected_index(), 2);

    // Tap-to-item timed phase.
    let mut tapped = CupertinoWheelState::new(10, DEFAULT_ITEM_EXTENT);
    tapped.animate_to_item(4);
    let _ = tapped.advance(0.0, true);
    assert_eq!(tapped.offset(), 4.0);
    assert_eq!(tapped.selected_index(), 4);
    assert!(!tapped.is_animating());
}

#[test]
fn looping_wraps_at_both_ends() {
    let mut wheel = CupertinoWheelState::new(5, DEFAULT_ITEM_EXTENT).with_looping(true);
    assert_eq!(wheel.item_count(), 5);

    // Dragging down from the first item wraps to the last one.
    assert_eq!(wheel.drag_by(DEFAULT_ITEM_EXTENT), Some(4));
    assert_eq!(wheel.selected_index(), 4);

    // Dragging up from the last item wraps back to the first.
    assert_eq!(wheel.drag_by(-DEFAULT_ITEM_EXTENT), Some(0));
    assert_eq!(wheel.selected_index(), 0);

    // A full lap keeps the offset inside the item range.
    assert_eq!(wheel.drag_by(-5.0 * DEFAULT_ITEM_EXTENT), None);
    assert!((0.0..5.0).contains(&wheel.offset()));
}

#[test]
fn bounded_wheel_stops_at_the_ends() {
    let mut wheel = CupertinoWheelState::new(5, DEFAULT_ITEM_EXTENT);
    assert_eq!(wheel.drag_by(DEFAULT_ITEM_EXTENT), None);
    assert_eq!(wheel.offset(), 0.0);

    assert!(wheel.jump_to(4).is_some());
    assert_eq!(wheel.drag_by(-DEFAULT_ITEM_EXTENT), None);
    assert_eq!(wheel.offset(), 4.0);
    assert_eq!(wheel.selected_index(), 4);
}

#[test]
fn initial_index_is_clamped_into_the_item_range() {
    let drum = CupertinoWheelState::new(3, DEFAULT_ITEM_EXTENT).with_initial_index(99);
    assert_eq!(drum.selected_index(), 2);
    assert_eq!(drum.offset(), 2.0);

    let mut app = pickers_test_app();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(["A", "B", "C"])
            .initial_index(99),
    );
    assert_eq!(wheel(&app, picker).selected_index(), 2);
}

#[test]
fn empty_and_disabled_wheels_ignore_input() {
    let mut empty = CupertinoWheelState::new(0, DEFAULT_ITEM_EXTENT);
    assert_eq!(empty.drag_by(32.0), None);
    assert_eq!(empty.scroll_by(32.0), None);
    assert_eq!(empty.end_drag(100.0), None);
    assert_eq!(empty.tick(0.1), (None, false));
    assert_eq!(empty.snap(), None);
    assert_eq!(empty.jump_to(3), None);
    assert_eq!(empty.item_opacity(0), 0.0);
    assert_eq!(empty.item_scale(0), 0.0);

    let mut disabled = CupertinoWheelState::new(5, DEFAULT_ITEM_EXTENT).with_initial_index(2);
    disabled.set_enabled(false);
    assert!(!disabled.is_enabled());
    assert_eq!(disabled.drag_by(32.0), None);
    assert_eq!(disabled.end_drag(100.0), None);
    assert_eq!(disabled.tick(0.1), (None, false));
    assert_eq!(disabled.selected_index(), 2);
    assert_eq!(disabled.offset(), 2.0);
}

#[test]
fn wheel_scroll_moves_by_notches_and_snaps() {
    let mut wheel = CupertinoWheelState::new(5, DEFAULT_ITEM_EXTENT);
    assert_eq!(wheel.scroll_by(-DEFAULT_ITEM_EXTENT), Some(1));
    assert_eq!(wheel.snap(), None);
    assert_eq!(wheel.selected_index(), 1);

    assert_eq!(wheel.scroll_by(DEFAULT_ITEM_EXTENT), Some(0));
    assert_eq!(wheel.selected_index(), 0);
}

// ── Spawned picker ──────────────────────────────────────────────────────

#[test]
fn picker_spawns_drum_items_and_selection_overlay() {
    let mut app = pickers_test_app();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(["Red", "Green", "Blue"])
            .initial_index(1),
    );

    let node = app.world().entity(picker).get::<Node>().unwrap();
    // CUP-03: the plain picker fills its parent by default
    // (`picker.dart:48-49`); 224 dp (7 × 32) stays the drum-height
    // fallback until layout measures the parent.
    assert_eq!(node.height, Val::Percent(100.0));
    assert_eq!(node.width, Val::Percent(100.0));

    let state = wheel(&app, picker);
    assert_eq!(state.item_count(), 3);
    assert_eq!(state.selected_index(), 1);
    assert_eq!(state.offset(), 1.0);

    let column = wheel_column(&app, picker);
    let rows: Vec<_> = children_of(&app, column)
        .into_iter()
        .filter(|child| {
            app.world()
                .entity(*child)
                .contains::<CupertinoWheelItemText>()
        })
        .collect();
    assert_eq!(rows.len(), 3);
    // WP-3: the pool column is an inset-0 container; rows carry
    // content-space tops (legal ScrollPosition 32 + screen top 96).
    assert_eq!(
        app.world().entity(column).get::<Node>().unwrap().top,
        Val::Px(0.0)
    );
    let centred_row = rows
        .iter()
        .find(|row| {
            app.world()
                .entity(**row)
                .get::<CupertinoWheelItemText>()
                .is_some_and(|item| item.logical_index == Some(1))
        })
        .expect("centred pool slot");
    assert_eq!(
        app.world().entity(*centred_row).get::<Node>().unwrap().top,
        Val::Px(32.0 + 96.0)
    );

    let overlay = selection_overlay(&app, picker);
    let overlay_node = app.world().entity(overlay).get::<Node>().unwrap();
    // Content-space top: legal offset (1 item = 32 px) + screen top 96.
    assert_eq!(overlay_node.top, Val::Px(32.0 + 96.0));
    assert_eq!(overlay_node.height, Val::Px(DEFAULT_ITEM_EXTENT));
    assert_eq!(
        overlay_node.left,
        Val::Px(SELECTION_OVERLAY_HORIZONTAL_MARGIN)
    );
    assert_eq!(
        overlay_node.right,
        Val::Px(SELECTION_OVERLAY_HORIZONTAL_MARGIN)
    );
    assert_eq!(
        overlay_node.border_radius.top_left.x,
        Val::Px(SELECTION_OVERLAY_RADIUS)
    );
    // The bar's fill is the tertiarySystemFill binding re-solved
    // against the scaffold backdrop (Flutter composites the
    // translucent fill in sRGB; Bevy blends in linear space).
    let background = app
        .world()
        .entity(overlay)
        .get::<BackgroundColor>()
        .unwrap()
        .0;
    let resolved = theme(&app).resolved_color(&CupertinoColors::TERTIARY_SYSTEM_FILL);
    assert_eq!(
        background,
        bevy_ui_foundation::color_blend::srgb_matched_color_two_backdrops(
            resolved,
            theme(&app).resolved_scaffold_background_color(),
            theme(&app).resolved_color(&CupertinoColors::LABEL),
            resolved.to_srgba().alpha,
        )
    );
}

#[test]
fn picker_selection_overlay_can_be_disabled() {
    let mut app = pickers_test_app();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(["A", "B"])
            .selection_overlay(false),
    );
    assert!(
        children_of(&app, picker)
            .into_iter()
            .all(|child| !app.world().entity(child).contains::<CupertinoBgColor>())
    );
}

#[test]
fn looping_picker_caps_its_pool_at_three_laps() {
    // Behaviour change (slot-pool virtualization): rows are no longer
    // three spawned copies. For a 3-item looping wheel the pool caps at
    // three laps, so the count coincides with the old triplication (9),
    // recycled modulo the item count around the selection.
    let mut app = pickers_test_app();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new().items(["A", "B", "C"]).looping(true),
    );
    assert!(wheel(&app, picker).looping());
    let column = wheel_column(&app, picker);
    assert_eq!(children_of(&app, column).len(), 9);
    assert_eq!(
        slot_texts(&app, column),
        vec!["C", "A", "B", "C", "A", "B", "C", "A", "B"]
    );
}

#[test]
fn wheel_pool_recycles_slot_labels_after_a_jump() {
    let mut app = pickers_test_app();
    let labels: Vec<String> = (0..20).map(|index| format!("Item {index}")).collect();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new().items(labels.iter().map(String::as_str)),
    );
    let column = wheel_column(&app, picker);

    // Only the pool is materialized (7 visible slots + 2 buffer on each
    // side), not one entity per label; the bounded window clamps to the
    // first 11 rows while the selection sits at the start.
    assert_eq!(children_of(&app, column).len(), 11);
    assert_eq!(slot_texts(&app, column), labels[0..11].to_vec());

    jump_wheel_to(&mut app, picker, 19);
    app.update();
    app.update();

    assert_eq!(wheel(&app, picker).selected_index(), 19);
    assert_eq!(slot_texts(&app, column), labels[9..20].to_vec());
    let centred = children_of(&app, column)
        .into_iter()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<CupertinoWheelItemText>()
                .is_some_and(|item| item.logical_index == Some(19))
        })
        .expect("centred pool slot");
    // The centred original hides behind its band copy, which
    // paints the recycled label at full opacity.
    assert_eq!(
        app.world()
            .entity(centred)
            .get::<CupertinoWheelItemText>()
            .unwrap()
            .opacity,
        0.0
    );
    let band_colour = super::helpers::band_copy_color(
        &mut app,
        picker,
        bevy_ui_cupertino::components::pickers::BandContainerKind::Band,
        "Item 19",
    )
    .expect("centred band copy");
    assert_eq!(band_colour.to_srgba().alpha, 1.0);
    assert_eq!(
        app.world()
            .entity(picker)
            .get::<AccessibilityNode>()
            .unwrap()
            .label(),
        Some("Item 19")
    );
}

#[test]
fn looping_wheel_pool_wraps_labels_modulo_item_count() {
    let mut app = pickers_test_app();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(["A", "B", "C", "D", "E"])
            .looping(true),
    );
    let column = wheel_column(&app, picker);
    // 11 slots (7 visible + buffer), labels wrapped modulo 5 around the
    // centred "A".
    assert_eq!(
        slot_texts(&app, column),
        vec!["A", "B", "C", "D", "E", "A", "B", "C", "D", "E", "A"]
    );

    jump_wheel_to(&mut app, picker, 4);
    app.update();
    app.update();

    assert_eq!(
        slot_texts(&app, column),
        vec!["E", "A", "B", "C", "D", "E", "A", "B", "C", "D", "E"]
    );
}

#[test]
fn empty_picker_spawns_no_rows() {
    let mut app = pickers_test_app();
    let picker = spawn_picker(&mut app, &CupertinoPicker::new());
    assert_eq!(wheel(&app, picker).item_count(), 0);
    let column = wheel_column(&app, picker);
    assert_eq!(children_of(&app, column), Vec::<Entity>::new());
    // The selection bar still exists, matching the empty iOS wheel.
    assert!(
        app.world()
            .entity(picker)
            .get::<CupertinoWheelLayout>()
            .is_some()
    );
}

#[test]
fn non_center_rows_are_dimmed() {
    use bevy_ui_cupertino::components::pickers::BandContainerKind;

    let mut app = pickers_test_app();
    let picker = spawn_picker(&mut app, &CupertinoPicker::new().items(["A", "B", "C"]));
    let column = wheel_column(&app, picker);
    let rows = children_of(&app, column);
    let opacity_of = |app: &App, row: Entity| {
        app.world()
            .entity(row)
            .get::<CupertinoWheelItemText>()
            .unwrap()
            .opacity
    };
    // A (centred) and B (one below) are inCenter at rest: their
    // originals hide (opacity 0) behind their copies — A's band copy
    // at full opacity, B's bottom-outside copy dimmed to the centre
    // opacity. C (two below) is outside: its original paints dimmed.
    assert_eq!(opacity_of(&app, rows[0]), 0.0);
    assert_eq!(opacity_of(&app, rows[1]), 0.0);
    assert_eq!(opacity_of(&app, rows[2]), OVER_AND_UNDER_CENTER_OPACITY);
    let centred = super::helpers::band_copy_color(&mut app, picker, BandContainerKind::Band, "A")
        .expect("centred band copy");
    assert_eq!(centred.to_srgba().alpha, 1.0);
    let dimmed =
        super::helpers::band_copy_color(&mut app, picker, BandContainerKind::BottomOutside, "B")
            .expect("below-centre outside copy");
    // Its alpha is the linear-space solve of the 0.447 sRGB blend
    // over the scaffold, so it sits above the nominal opacity but
    // below the centred copy's full opacity.
    let dimmed_alpha = dimmed.to_srgba().alpha;
    assert!(
        dimmed_alpha > OVER_AND_UNDER_CENTER_OPACITY && dimmed_alpha < 1.0,
        "outside copy dimmed toward centre opacity, got {dimmed_alpha}"
    );
}

#[test]
fn off_center_rows_shrink_under_the_cylindrical_projection() {
    let wheel = CupertinoWheelState::new(7, DEFAULT_ITEM_EXTENT).with_initial_index(3);
    assert_eq!(wheel.item_scale(3), 1.0);
    let neighbour = wheel.item_scale(4);
    assert!(
        neighbour < 1.0 && neighbour > 0.5,
        "neighbour scale {neighbour}"
    );
    assert!(wheel.item_scale(6) < neighbour, "farther rows shrink more");
}

#[test]
fn theme_change_repaints_the_selection_overlay() {
    let mut app = pickers_test_app();
    let picker = spawn_picker(&mut app, &CupertinoPicker::new().items(["A", "B"]));
    let overlay = selection_overlay(&app, picker);
    // The painted fill is the binding re-solved against the
    // scaffold backdrop of the active brightness.
    let solved = |brightness: CupertinoBrightness| {
        let mut theme = CupertinoThemeData::default();
        theme.brightness = Some(brightness);
        let resolved = CupertinoColors::TERTIARY_SYSTEM_FILL.resolve(
            brightness,
            false,
            CupertinoUserInterfaceLevel::Base,
        );
        bevy_ui_foundation::color_blend::srgb_matched_color_two_backdrops(
            resolved,
            theme.resolved_scaffold_background_color(),
            theme.resolved_color(&CupertinoColors::LABEL),
            resolved.to_srgba().alpha,
        )
    };
    let light = app
        .world()
        .entity(overlay)
        .get::<BackgroundColor>()
        .unwrap()
        .0;
    assert_eq!(light, solved(CupertinoBrightness::Light));

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    app.update();

    let dark = app
        .world()
        .entity(overlay)
        .get::<BackgroundColor>()
        .unwrap()
        .0;
    assert_eq!(dark, solved(CupertinoBrightness::Dark));
    assert_ne!(light, dark);
}

// ── Spawned interaction ─────────────────────────────────────────────────

#[test]
fn picker_drag_emits_the_changed_index_payload() {
    let mut app = pickers_test_app();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(["A", "B", "C", "D", "E"])
            .initial_index(1),
    );
    let log = observe_picker_changes(&mut app, picker);

    // Dragging up by one item extent advances the selection.
    drag(&mut app, picker, Vec2::new(0.0, -DEFAULT_ITEM_EXTENT));
    app.update();
    assert_eq!(*log.lock().expect("picker change log"), vec![(picker, 2)]);

    end_drag(&mut app, picker, Vec2::new(0.0, -DEFAULT_ITEM_EXTENT));
    app.update();

    drag(&mut app, picker, Vec2::new(0.0, -DEFAULT_ITEM_EXTENT));
    app.update();
    assert_eq!(
        *log.lock().expect("picker change log"),
        vec![(picker, 2), (picker, 3)]
    );
}

#[test]
fn picker_wheel_scroll_emits_the_changed_index_payload() {
    let mut app = pickers_test_app();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new().items(["A", "B", "C", "D"]),
    );
    let log = observe_picker_changes(&mut app, picker);

    // One line notch moves 53 px (foundation wheel, Flutter's
    // `kScrollOffsetMultiplier`): 53/32 = 1.66 items, settling on
    // item 2 (WP-3/C33: notches accumulate in `ScrollViewState`
    // and the snap settles, instead of teleporting one item).
    scroll(&mut app, picker, -1.0);
    app.update();
    app.update();
    app.update();
    assert_eq!(*log.lock().expect("picker change log"), vec![(picker, 2)]);
    assert_eq!(wheel(&app, picker).selected_index(), 2);
    settle(&mut app);
    assert_eq!(
        app.world()
            .entity(picker)
            .get::<ScrollPosition>()
            .expect("wheel scroll position")
            .0,
        Vec2::new(0.0, 2.0 * DEFAULT_ITEM_EXTENT)
    );
}

#[test]
fn disabled_picker_emits_no_events() {
    let mut app = pickers_test_app();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new().items(["A", "B", "C"]).enabled(false),
    );
    let log = observe_picker_changes(&mut app, picker);

    assert_eq!(
        *app.world().entity(picker).get::<Pickable>().unwrap(),
        Pickable::IGNORE
    );
    drag(&mut app, picker, Vec2::new(0.0, -DEFAULT_ITEM_EXTENT));
    end_drag(&mut app, picker, Vec2::new(0.0, -DEFAULT_ITEM_EXTENT));
    scroll(&mut app, picker, -1.0);
    app.update();

    assert!(log.lock().expect("picker change log").is_empty());
    assert_eq!(wheel(&app, picker).selected_index(), 0);
}

// ── Spawned keyboard ──────────────────────────────────────────────────────

#[test]
fn picker_keyboard_arrows_pages_home_end_move_selection_and_accessibility() {
    let mut app = pickers_test_app();
    let labels: Vec<String> = (0..20).map(|index| format!("Item {index}")).collect();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new().items(labels.iter().map(String::as_str)),
    );
    let log = observe_picker_changes(&mut app, picker);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(picker, FocusCause::Navigated);

    let selected = |app: &App| wheel(app, picker).selected_index();
    let a11y_value = |app: &App| {
        app.world()
            .entity(picker)
            .get::<AccessibilityNode>()
            .expect("wheel accessibility node")
            .numeric_value()
    };
    let press_and_settle = |app: &mut App, key_code: KeyCode| {
        press_key(app, picker, key_code);
        settle(app);
    };

    assert_eq!(selected(&app), 0);
    assert_eq!(a11y_value(&app), Some(0.0));

    // Arrows step by one row, mirrored into the numeric accessibility value.
    press_and_settle(&mut app, KeyCode::ArrowDown);
    assert_eq!(selected(&app), 1);
    assert_eq!(a11y_value(&app), Some(1.0));
    press_and_settle(&mut app, KeyCode::ArrowDown);
    assert_eq!(selected(&app), 2);
    press_and_settle(&mut app, KeyCode::ArrowUp);
    assert_eq!(selected(&app), 1);
    assert_eq!(a11y_value(&app), Some(1.0));

    // Page keys step by ten and clamp at the ends.
    press_and_settle(&mut app, KeyCode::PageDown);
    assert_eq!(selected(&app), 11);
    press_and_settle(&mut app, KeyCode::PageDown);
    assert_eq!(selected(&app), 19, "PageDown clamps at the last row");
    press_and_settle(&mut app, KeyCode::ArrowDown);
    assert_eq!(selected(&app), 19, "ArrowDown at the end stays put");
    press_and_settle(&mut app, KeyCode::PageUp);
    assert_eq!(selected(&app), 9);

    // Home/End jump to the first/last row.
    press_and_settle(&mut app, KeyCode::Home);
    assert_eq!(selected(&app), 0);
    assert_eq!(a11y_value(&app), Some(0.0));
    press_and_settle(&mut app, KeyCode::End);
    assert_eq!(selected(&app), 19);
    assert_eq!(a11y_value(&app), Some(19.0));
    press_and_settle(&mut app, KeyCode::Home);
    assert_eq!(selected(&app), 0);

    // The timed keyboard scrolls report every index they cross on the way
    // to their target (the momentum system reports selections as the
    // scroll crosses item midpoints), so the event stream is the walked
    // path, not just the landing indices: it starts at 1, visits the
    // clamped end 19, and the final Home lands back on 0.
    let events = log.lock().expect("picker change log").clone();
    let indices: Vec<usize> = events.into_iter().map(|(_, index)| index).collect();
    assert_eq!(indices.first(), Some(&1));
    assert!(
        indices.contains(&19),
        "scrolls reach the clamped end: {indices:?}"
    );
    assert_eq!(indices.last(), Some(&0));
}

// ── WP-3 foundation migration: constraints, paint origin, controller ─────

#[test]
fn measured_parent_height_recentres_the_drum() {
    // C25: the drum height follows the measured parent extent, not
    // `item_extent * visible_items` — a 300 physical px node at DPR 2
    // is a 150 dp drum centred at 75 dp (`picker.dart:48-49` fills the
    // parent constraints).
    let mut app = pickers_test_app();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(["A", "B", "C", "D"])
            .fill_parent(true),
    );
    app.world_mut().entity_mut(picker).insert(ComputedNode {
        size: Vec2::new(320.0, 300.0),
        content_size: Vec2::new(320.0, 300.0),
        inverse_scale_factor: 0.5,
        ..ComputedNode::default()
    });
    app.update();

    let state = wheel(&app, picker);
    assert_eq!(state.drum_height(), 150.0);
    assert_eq!(state.item_center_y(0), 75.0);
    assert_eq!(
        state.selection_overlay_top(),
        (150.0 - DEFAULT_ITEM_EXTENT) / 2.0
    );
}

#[test]
fn picker_parent_sizing_defaults_fill_explicit_sizes_win() {
    // CUP-03 (Flutter `picker.dart:48-49,353`): the plain picker
    // sizes itself to its parent by default; explicit builder
    // sizes still win, and the intrinsic drum size remains the
    // measured fallback (drum height 224 = 7 × 32).
    let mut app = pickers_test_app();
    let picker = spawn_picker(&mut app, &CupertinoPicker::new().items(["A", "B", "C"]));
    let node = app.world().entity(picker).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Percent(100.0));
    assert_eq!(node.height, Val::Percent(100.0));
    assert_eq!(wheel(&app, picker).drum_height(), 224.0);

    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(["A", "B", "C"])
            .width(200.0)
            .height(150.0),
    );
    let node = app.world().entity(picker).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(200.0));
    assert_eq!(node.height, Val::Px(150.0));
    assert_eq!(wheel(&app, picker).drum_height(), 150.0);
}

#[test]
fn off_axis_factor_shifts_the_paint_origin() {
    // C26: the projection origin sits at
    // `width * (0.5 - offAxisFraction)`
    // (`list_wheel_viewport.dart:1029-1047`) and `UiTransform` scales
    // about the row centre. A neighbour row scaled by ~0.99 moves
    // towards the origin: right for -0.45 (90 px right of the centre
    // of a 200 px column), left for +0.45, and not at all for 0.
    let neighbour_translation = |off_axis: f32| {
        let mut app = pickers_test_app();
        let picker = spawn_picker(
            &mut app,
            &CupertinoPicker::new()
                .items(["A", "B", "C", "D", "E", "F", "G"])
                .width(200.0)
                .initial_index(3)
                .off_axis_factor(off_axis),
        );
        let column = wheel_column(&app, picker);
        let neighbour = children_of(&app, column)
            .into_iter()
            .find(|child| {
                app.world()
                    .entity(*child)
                    .get::<CupertinoWheelItemText>()
                    .is_some_and(|item| item.logical_index == Some(4))
            })
            .expect("neighbour pool slot");
        match app
            .world()
            .entity(neighbour)
            .get::<UiTransform>()
            .expect("row transform")
            .translation
            .x
        {
            Val::Px(tx) => tx,
            other => panic!("expected pixel translation, got {other:?}"),
        }
    };

    let negative = neighbour_translation(-0.45);
    let positive = neighbour_translation(0.45);
    assert!(negative > 0.5, "origin right of the centre: {negative}");
    assert!((negative + positive).abs() < 1.0e-3, "mirrored: {positive}");
    assert!(neighbour_translation(0.0).abs() < 1.0e-6);
}

#[test]
fn tap_to_scroll_suppresses_selection_haptics() {
    // C33: crossings during a tap-to-item flight still report, but
    // never tick Selection haptics (Flutter suppresses the tick for
    // `_handleChildTap` scrolls, `picker.dart:289-322`).
    let mut app = pickers_test_app();
    let labels: Vec<String> = (0..10).map(|index| format!("Item {index}")).collect();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(labels.iter().map(String::as_str))
            .initial_index(6),
    );
    let changes = observe_picker_changes(&mut app, picker);
    let haptics: Arc<Mutex<Vec<CupertinoHapticKind>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&haptics);
    app.world_mut()
        .entity_mut(picker)
        .observe(move |event: On<CupertinoHapticRequested>| {
            sink.lock().expect("haptic log").push(event.kind);
        });

    // Headless tap at the drum top (y=0, no layout): target is
    // round(6 - 112/32) = 3, three crossings down.
    app.world_mut().trigger(PointerClick {
        entity: picker,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::from_millis(10),
        count: 1,
    });
    settle(&mut app);

    assert_eq!(wheel(&app, picker).selected_index(), 3);
    let events = changes.lock().expect("picker change log").clone();
    assert_eq!(events.last().copied(), Some((picker, 3)));
    assert!(
        haptics.lock().expect("haptic log").is_empty(),
        "tap flight must not buzz"
    );
}

#[test]
fn item_builder_rows_recycle_and_selected_index_component_follows() {
    // C28: rows come from a `VirtualItemBuildFn` delegate
    // (Flutter's `IndexedWidgetBuilder` flattened onto the slot
    // pool); jumping recycles built subtrees onto the new window,
    // and `CupertinoPickerSelectedIndex` mirrors the selection.
    let mut app = pickers_test_app();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new().item_builder(20, |index, commands, parent| {
            commands
                .spawn((
                    Text::new(format!("row-{index}")),
                    Node::default(),
                    ChildOf(parent),
                ))
                .id()
        }),
    );
    let column = wheel_column(&app, picker);
    let built_texts = |app: &App| {
        children_of(app, column)
            .iter()
            .flat_map(|slot| children_of(app, *slot))
            .filter_map(|child| app.world().entity(child).get::<Text>().map(|t| t.0.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        built_texts(&app),
        (0..11)
            .map(|index| format!("row-{index}"))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        app.world()
            .entity(picker)
            .get::<CupertinoPickerSelectedIndex>(),
        Some(&CupertinoPickerSelectedIndex { index: 0 })
    );

    jump_wheel_to(&mut app, picker, 19);
    app.update();
    app.update();

    assert_eq!(
        built_texts(&app),
        (9..20)
            .map(|index| format!("row-{index}"))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        app.world()
            .entity(picker)
            .get::<CupertinoPickerSelectedIndex>(),
        Some(&CupertinoPickerSelectedIndex { index: 19 })
    );
}

#[test]
fn picker_wheel_tap_with_ui_scale() {
    let mut app = pickers_test_app();
    app.world_mut().insert_resource(bevy::ui::UiScale(2.0));
    let labels: Vec<String> = (0..10).map(|index| format!("Item {index}")).collect();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(labels.iter().map(String::as_str))
            .initial_index(6),
    );
    let drum_height = wheel(&app, picker).drum_height();
    let local_y = wheel(&app, picker).item_center_y(7);
    // Stamp the drum as a UiScale(2.0) layout pass leaves it: the
    // 200 dp-wide, full-drum-height node centred at (100, drum/2) dp
    // lands at twice those values in physical pixels.
    app.world_mut().entity_mut(picker).insert((
        ComputedNode {
            size: Vec2::new(400.0, drum_height * 2.0),
            inverse_scale_factor: 0.5,
            ..ComputedNode::default()
        },
        bevy::ui::UiGlobalTransform::from_xy(200.0, drum_height),
    ));

    // Tap the painted centre of the row after the selected one: its
    // dp y offset from the drum top, doubled into window pixels.
    app.world_mut().trigger(PointerClick {
        entity: picker,
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 800,
                    height: 600,
                },
                position: Vec2::new(200.0, local_y * 2.0),
            },
        ),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::from_millis(10),
        count: 1,
    });
    settle(&mut app);
    assert_eq!(wheel(&app, picker).selected_index(), 7);
}

/// A release that ends a scroll drag must not also fire tap-to-item:
/// the drag won the gesture arena, so the click at the release point
/// (above the centre here, which would target a row further back)
/// is ignored and the wheel settles where the drag left it.
#[test]
fn picker_release_after_drag_does_not_tap_to_item() {
    let mut app = pickers_test_app();
    let labels: Vec<String> = (0..12).map(|index| format!("Item {index}")).collect();
    let picker = spawn_picker(
        &mut app,
        &CupertinoPicker::new()
            .items(labels.iter().map(String::as_str))
            .initial_index(5),
    );
    // Drag up two items (the wheel tracks the pointer immediately:
    // `DragStartBehavior.down`, no slop deduction).
    drag(&mut app, picker, Vec2::new(0.0, -64.0));
    app.update();
    assert_eq!(wheel(&app, picker).selected_index(), 7);

    // The release click lands at the pointer origin (above the
    // drum); a tap-to-item flight would pull the wheel back towards
    // the first rows. It must be ignored because the drag scrolled.
    app.world_mut().trigger(PointerClick {
        entity: picker,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::from_millis(10),
        count: 1,
    });
    settle(&mut app);
    assert_eq!(
        wheel(&app, picker).selected_index(),
        7,
        "a drag release must not tap-to-item"
    );
}

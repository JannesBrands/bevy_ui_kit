//! Slider gesture tests, split from `slider`: thumb-only press hit
//! testing, drag quantization, RTL pointer mirroring, the
//! Cupertino-owned fallback path, and the real-layout drag.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use bevy::app::App;
use bevy::math::Vec2;
use bevy::picking::events::{PointerDrag, PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::ui::{ComputedNode, Node, UiGlobalTransform, UiScale, Val};
use bevy::ui_widgets::{Slider, SliderValue};

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoSelectionPlugin, CupertinoSlider, CupertinoSliderChanged,
    CupertinoSliderState, SLIDER_HEIGHT_DP, SLIDER_PADDING_DP, SLIDER_THUMB_DIAMETER_DP,
};
use bevy_ui_cupertino::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use bevy_ui_cupertino::foundations::{CupertinoFoundationsPlugin, CupertinoThemeData};

use super::common::{
    assert_close, bevy_driven_app, computed_size, global_centre, node, px, selection_test_app,
    spawn_widget, test_app_with_ui, tick,
};
use super::slider::{
    bevy_drag_end, bevy_drag_start, bevy_drag_total, bevy_slider_value, fake_slider_layout,
    slider_inner, slider_part,
};
use super::{collect, collected, hit_data, pointer_at, press};
#[test]
fn slider_press_off_thumb_changes_nothing_and_thumb_drag_moves() {
    // Flutter reference: the drag recognizer is only added for hits
    // within thumb radius + padding of the thumb centre
    // (`hitTestSelf`, `slider.dart:551-554`), and starting the drag
    // anchors at the current value instead of jumping to the press
    // (`_startInteraction`, `slider.dart:536-543`).
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    let inner = slider_inner(&app, slider);
    fake_slider_layout(&mut app, slider);

    // Surface x = root x in the faked layout. At value 0 the thumb
    // centre is at 8 + 14 = 22, so the midpoint at 88 is far outside
    // the hit zone: no jump, no drag, no event.
    press(&mut app, inner, 88.0);
    {
        let state = app
            .world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state");
        assert_eq!(state.value, 0.0, "off-thumb press must not jump");
        assert!(!state.dragging, "off-thumb press must not start a drag");
    }
    assert_eq!(collected(&events), [] as [CupertinoSliderChanged; 0]);

    // A press on the thumb centre starts a potential drag but still
    // does not change the value on its own...
    press(&mut app, inner, 22.0);
    {
        let state = app
            .world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state");
        assert_eq!(state.value, 0.0, "thumb press alone does not jump");
        assert!(state.dragging);
    }
    assert_eq!(collected(&events), [] as [CupertinoSliderChanged; 0]);

    // ...only the drag movement does (66 px of the 132 px travel).
    bevy_drag_start(&mut app, inner);
    bevy_drag_total(&mut app, inner, 66.0);
    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert!((state.value - 50.0).abs() < f32::EPSILON);
    assert_eq!(
        collected(&events),
        vec![CupertinoSliderChanged {
            entity: slider,
            value: 50.0,
        }]
    );
}

#[test]
fn slider_drag_clamps_to_min_and_max() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    let inner = slider_inner(&app, slider);
    fake_slider_layout(&mut app, slider);

    // Press on the thumb (centre 22 at value 0), then drag: Bevy
    // drags scale the *total* distance from drag start.
    press(&mut app, inner, 22.0);
    bevy_drag_start(&mut app, inner);
    bevy_drag_total(&mut app, inner, 1_000.0);
    {
        let state = app
            .world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state");
        assert_eq!(state.value, 100.0);
    }

    bevy_drag_total(&mut app, inner, -1_000.0);
    {
        let state = app
            .world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state");
        assert_eq!(state.value, 0.0);
    }

    let events = collected(&events);
    assert_eq!(events.first().map(|event| event.value), Some(100.0));
    assert_eq!(events.last().map(|event| event.value), Some(0.0));
}

#[test]
fn slider_divisions_quantize_values() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .divisions(4)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    let inner = slider_inner(&app, slider);
    fake_slider_layout(&mut app, slider);

    // Press on the thumb (centre 22 at value 0), then drag 63 % of
    // the travel: raw 63 quantizes to the nearest 25 step (75).
    press(&mut app, inner, 22.0);
    bevy_drag_start(&mut app, inner);
    bevy_drag_total(&mut app, inner, 0.63 * 132.0);
    assert_eq!(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        75.0
    );

    // A slightly larger total (raw 69) stays inside the same division
    // (the 87.5 midpoint), so it emits nothing new: drags accumulate
    // in raw value units from the drag anchor.
    let before = collected(&events).len();
    bevy_drag_total(&mut app, inner, 0.69 * 132.0);
    assert_eq!(collected(&events).len(), before);

    // The next total (raw 88.5) crosses the 87.5 midpoint into 100.
    bevy_drag_total(&mut app, inner, 0.885 * 132.0);
    assert_eq!(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        100.0
    );
}

#[test]
fn discrete_slider_animates_to_dragged_value_over_500ms() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .divisions(4)
            .spawn(commands, parent, theme)
    });
    let thumb = slider_part(&app, slider, CupertinoControlPart::SliderThumb);
    let inner = slider_inner(&app, slider);
    fake_slider_layout(&mut app, slider);

    // Drag the thumb the full travel to the far end: the logical
    // value commits immediately...
    press(&mut app, inner, 22.0);
    bevy_drag_start(&mut app, inner);
    bevy_drag_total(&mut app, inner, 132.0);
    {
        let state = app
            .world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state");
        assert_eq!(state.value, 100.0);
        assert!(state.display_value() < 100.0, "display still animating");
    }

    // ...while the painted thumb follows 500 ms `fastOutSlowIn`:
    // fastOutSlowIn(0.5) ≈ 0.7756, so at 250 ms the display is ~77.56.
    tick(&mut app, Duration::from_millis(250));
    {
        let state = app
            .world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state");
        assert!(
            (state.display_value() - 77.556).abs() < 0.75,
            "display value at 250 ms: {}",
            state.display_value()
        );
    }
    assert!(
        (px(node(&app, thumb).left) - 0.77556f32.mul_add(132.0, 0.0)).abs() < 1.5,
        "thumb left at 250 ms: {}",
        px(node(&app, thumb).left)
    );

    tick(&mut app, Duration::from_millis(250));
    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert_eq!(state.display_value(), 100.0);
}

#[test]
fn bevy_drag_quantizes_cupertino_slider() {
    // Bevy-driven shape (see `bevy_driven_app`): input + focused-input
    // dispatch registered, so Bevy's focused-input observer handles
    // slider horizontal keys (runtime probe; registration order vs.
    // `CupertinoSelectionPlugin` does not matter — see
    // `slider_keyboard_delegation_is_order_independent`).
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .divisions(4)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    let inner = slider_inner(&app, slider);
    fake_slider_layout(&mut app, slider);

    // Press on the thumb first (centre 22 at value 0 — Flutter only
    // drags from the thumb zone). Bevy anchors the drag at the
    // `SliderValue` observed on drag start and scales the *total*
    // distance by `node - thumb` (132 dp on the inner track here);
    // 83.16 dp is 63 % of that travel, i.e. a raw value of 63.
    press(&mut app, inner, 22.0);
    bevy_drag_start(&mut app, inner);
    bevy_drag_total(&mut app, inner, 83.16);

    {
        let state = app
            .world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state");
        // Raw 63 quantizes to the 75 step immediately (logical value),
        // while the painted thumb animates towards it.
        assert_eq!(state.value, 75.0);
        assert!(state.dragging);
        assert!(state.display_value() < 75.0, "discrete display animating");
    }
    assert_eq!(bevy_slider_value(&app, slider), 75.0);
    assert_eq!(
        collected(&events),
        vec![CupertinoSliderChanged {
            entity: slider,
            value: 75.0,
        }]
    );

    // The final drag-end proposal lands on the same step: no second event,
    // and the dragging flag clears.
    bevy_drag_end(&mut app, inner, 83.16);
    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert!(!state.dragging);
    assert_eq!(collected(&events).len(), 1);
}

#[test]
fn slider_pointer_is_mirrored_in_rtl() {
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = bevy_ui_cupertino::foundations::CupertinoTextDirection::Rtl;
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    fake_slider_layout(&mut app, slider);
    // WP-9: `Slider` stays mounted in RTL; Bevy owns the drag in
    // native space and the value-change observer mirrors proposals.
    assert!(app.world().entity(inner).contains::<Slider>());

    // Flutter reference (`slider.dart:488-498,506-518,566-569`): in
    // RTL the thumb paints at the mirrored position (value 0 rests
    // at the right end, centre root x = 154) and the drag delta
    // mirrors, so a rightward drag decreases the value (already at
    // the minimum here) while a leftward drag raises it.
    let thumb = slider_part(&app, slider, CupertinoControlPart::SliderThumb);
    assert_eq!(node(&app, thumb).left, Val::Px(132.0), "RTL thumb at right");
    press(&mut app, inner, 154.0);
    bevy_drag_start(&mut app, inner);
    bevy_drag_total(&mut app, inner, 66.0);
    {
        let state = app
            .world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state");
        assert_eq!(state.value, 0.0);
        assert!(state.dragging);
    }
    assert_eq!(
        collected(&events),
        [] as [CupertinoSliderChanged; 0],
        "no jump on press, no movement past the minimum"
    );
    bevy_drag_total(&mut app, inner, -66.0);
    {
        let state = app
            .world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state");
        assert_eq!(state.value, 50.0);
    }
    assert_eq!(node(&app, thumb).left, Val::Px(66.0));
    bevy_drag_end(&mut app, inner, -66.0);
    assert!(
        !app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .dragging
    );
    let values: Vec<f32> = collected(&events).iter().map(|event| event.value).collect();
    assert_eq!(values, vec![50.0]);
}

#[test]
fn cupertino_pointer_fallback_without_bevy_components() {
    // Pure-state usage: with Bevy's slider components removed, the
    // Cupertino press/drag observers own the pointer (headless fallback,
    // no layout pass faked).
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    app.world_mut()
        .entity_mut(inner)
        .remove::<(Slider, SliderValue)>();

    // Without `ComputedNode`, the pointer x is already inner-local.
    // At value 0 the thumb centre is at inner x = 14, so a press at
    // 80 misses the thumb zone and starts nothing; a press at 14
    // anchors the drag at 0 (no jump), and the 66 px drag then moves
    // half the travel. Events are triggered without an intervening
    // frame: applying a value re-inserts `SliderValue`, but nothing
    // restores the host-removed `Slider` component.
    app.world_mut().trigger(PointerPress {
        entity: inner,
        pointer: pointer_at(80.0),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    assert!(
        !app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .dragging,
        "off-thumb press starts no fallback drag"
    );
    app.world_mut().trigger(PointerPress {
        entity: inner,
        pointer: pointer_at(14.0),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.world_mut().trigger(PointerDrag {
        entity: inner,
        pointer: pointer_at(80.0),
        button: PointerButton::Primary,
        distance: Vec2::new(66.0, 0.0),
        delta: Vec2::new(66.0, 0.0),
    });
    app.world_mut().trigger(PointerRelease {
        entity: inner,
        pointer: pointer_at(80.0),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();

    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert_eq!(state.value, 50.0);
    assert!(!state.dragging);
    let values: Vec<f32> = collected(&events).iter().map(|event| event.value).collect();
    assert_eq!(values, vec![50.0]);
}

#[test]
fn bevy_thumb_drag_anchors_at_current_value() {
    // Flutter anchors a drag at the current RAW value
    // (`_currentDragValue = _value`, `slider.dart:539` — and Flutter's
    // `_value` setter stores the value unquantized, `slider.dart:398`):
    // after a programmatic raw write of 63 (logical value quantized
    // to 75), grabbing the thumb and dragging 20 px accumulates from
    // raw 63 to ~78.2, still quantizing to 75 — no change event. (In
    // this crate's model the raw value is `drag_position`; `value` is
    // the quantized logical value.)
    // Bevy-driven shape (see `bevy_driven_app`): input + focused-input
    // dispatch registered, so Bevy's focused-input observer handles
    // slider horizontal keys (runtime probe; registration order vs.
    // `CupertinoSelectionPlugin` does not matter — see
    // `slider_keyboard_delegation_is_order_independent`).
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .divisions(4)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    fake_slider_layout(&mut app, slider);

    // Programmatic raw write: value quantizes to 75, the unquantized
    // drag position stays 63 until the next grab re-anchors it.
    app.world_mut()
        .get_mut::<CupertinoSliderState>(slider)
        .expect("slider state mut")
        .set_value(63.0);
    app.update();
    assert_eq!(bevy_slider_value(&app, slider), 75.0);

    // Thumb centre at value 75 is root x = 22 + 0.75 * 132 = 121.
    press(&mut app, inner, 121.0);
    assert_eq!(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        75.0,
        "the press itself does not move the value"
    );
    bevy_drag_start(&mut app, inner);
    bevy_drag_total(&mut app, inner, 20.0);
    assert_eq!(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        75.0
    );
    assert_eq!(collected(&events).len(), 0);

    bevy_drag_end(&mut app, inner, 20.0);
    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert_eq!(state.value, 75.0);
    assert!(!state.dragging);
    assert_eq!(collected(&events).len(), 0);
}

#[test]
fn slider_thumb_drag_at_its_real_layout_position() {
    // Real `UiPlugin` layout (no faked `ComputedNode`): a 272 px parent
    // lays the slider root out at 272 px, so the inner track resolves
    // to 272 - 2*8 = 256 px and the thumb hit zone is measured
    // against that real geometry.
    let mut app = test_app_with_ui();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let (slider, _parent) = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(272.0),
                height: Val::Px(SLIDER_HEIGHT_DP),
                ..Node::default()
            })
            .id();
        let slider =
            CupertinoSlider::new(0.0)
                .range(0.0, 100.0)
                .spawn(&mut commands, parent, &theme);
        (slider, parent)
    };
    app.world_mut().flush();
    for _ in 0..4 {
        app.update();
    }
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);

    let size = computed_size(&app, inner);
    assert_close(size.x, 256.0, 1.0, "inner track width at real layout");
    let centre = global_centre(&app, inner);
    let left = size.x.mul_add(-0.5, centre.x);

    // Press at 75% across the inner track: far from the thumb
    // (centre at left + 8 padding + 14 radius), so nothing happens.
    press(&mut app, inner, size.x.mul_add(0.75, left));
    {
        let state = app
            .world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state");
        assert_eq!(state.value, 0.0, "off-thumb press changes nothing");
        assert!(!state.dragging);
    }
    assert_eq!(collected(&events).len(), 0);

    // Press on the laid-out thumb centre and drag half the travel
    // (228 px): the value follows the drag, not the press position.
    press(
        &mut app,
        inner,
        SLIDER_THUMB_DIAMETER_DP.mul_add(0.5, left + SLIDER_PADDING_DP),
    );
    bevy_drag_start(&mut app, inner);
    bevy_drag_total(&mut app, inner, 114.0);
    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert_close(state.value, 50.0, 1.5, "value follows the laid-out drag");
    assert_close(
        bevy_slider_value(&app, slider),
        state.value,
        f32::EPSILON,
        "Bevy SliderValue synced to the laid-out drag",
    );
    assert_eq!(collected(&events).len(), 1, "one change event for the drag");
}

/// Spawns a 0..100 slider at 0 with haptics collected, ready for a
/// thumb press (centre root x = 22) and a Bevy drag.
fn haptic_slider_app() -> (
    App,
    bevy::ecs::entity::Entity,
    std::sync::Arc<std::sync::Mutex<Vec<CupertinoHapticRequested>>>,
) {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let haptics = collect::<CupertinoHapticRequested>(&mut app, slider);
    fake_slider_layout(&mut app, slider);
    (app, slider, haptics)
}

#[test]
fn bevy_fast_drag_to_edge_ticks_medium_haptic() {
    // Flutter reference (`slider.dart:31,259-267,520-531`): arriving
    // at an edge ticks Medium when the drag covered more than
    // 1.0 extents/s (`_kVelocityThreshold`), Selection otherwise;
    // mid-track changes never tick. The Bevy-owned path previously
    // hardcoded the slow classification (CUP-09); the velocity now
    // comes from the `PointerDrag` updates recorded on the tracker.
    let (mut app, slider, haptics) = haptic_slider_app();
    let inner = slider_inner(&app, slider);

    // Fast half-travel drag (0.5 extents in 100 ms = 5 extents/s):
    // mid-track, so no tick at all.
    press(&mut app, inner, 22.0);
    bevy_drag_start(&mut app, inner);
    tick(&mut app, Duration::from_millis(100));
    bevy_drag_total(&mut app, inner, 66.0);
    assert_eq!(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        50.0
    );
    assert!(
        collected(&haptics).is_empty(),
        "mid-track changes never tick, however fast"
    );

    // Fast arrival at the max edge (another full-extent update in
    // 100 ms): exactly one Medium tick.
    tick(&mut app, Duration::from_millis(100));
    bevy_drag_total(&mut app, inner, 132.0);
    assert_eq!(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        100.0
    );
    assert_eq!(
        collected(&haptics),
        [CupertinoHapticRequested::new(
            slider,
            CupertinoHapticKind::Medium
        )]
    );
}

#[test]
fn bevy_slow_drag_to_edge_ticks_selection_haptic() {
    // Boundary of Flutter's `_kVelocityThreshold` (`slider.dart:31`):
    // covering exactly 1.0 extents/s is *not* fast (strict `>` in
    // `slider.dart:529`), so the edge tick stays Selection.
    let (mut app, slider, haptics) = haptic_slider_app();
    let inner = slider_inner(&app, slider);

    press(&mut app, inner, 22.0);
    bevy_drag_start(&mut app, inner);
    tick(&mut app, Duration::from_secs(1));
    bevy_drag_total(&mut app, inner, 132.0);
    assert_eq!(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        100.0
    );
    assert_eq!(
        collected(&haptics),
        [CupertinoHapticRequested::new(
            slider,
            CupertinoHapticKind::Selection
        )]
    );
}

#[test]
fn fallback_fast_drag_to_edge_ticks_medium_haptic() {
    // Same Flutter velocity rule on the Cupertino-owned fallback
    // path (Bevy components removed): the full 132 dp travel in
    // 100 ms (10 extents/s) ticks Medium at the max edge.
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let haptics = collect::<CupertinoHapticRequested>(&mut app, slider);
    let inner = slider_inner(&app, slider);
    app.world_mut()
        .entity_mut(inner)
        .remove::<(Slider, SliderValue)>();

    app.world_mut().trigger(PointerPress {
        entity: inner,
        pointer: pointer_at(14.0),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    tick(&mut app, Duration::from_millis(100));
    app.world_mut().trigger(PointerDrag {
        entity: inner,
        pointer: pointer_at(146.0),
        button: PointerButton::Primary,
        distance: Vec2::new(132.0, 0.0),
        delta: Vec2::new(132.0, 0.0),
    });
    app.update();

    assert_eq!(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        100.0
    );
    assert_eq!(
        collected(&haptics),
        [CupertinoHapticRequested::new(
            slider,
            CupertinoHapticKind::Medium
        )]
    );
}

#[test]
fn slider_press_with_ui_scale() {
    let mut app = selection_test_app();
    app.world_mut().insert_resource(UiScale(2.0));
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    fake_slider_layout(&mut app, slider);
    // Restamp the inner track as a UiScale(2.0) layout pass leaves it:
    // physical size and centre times two, `inverse_scale_factor` halved.
    app.world_mut().entity_mut(inner).insert((
        ComputedNode {
            size: Vec2::new(160.0, SLIDER_HEIGHT_DP) * 2.0,
            inverse_scale_factor: 0.5,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(176.0, SLIDER_HEIGHT_DP),
    ));
    let thumb = slider_part(&app, slider, CupertinoControlPart::SliderThumb);
    app.world_mut().entity_mut(thumb).insert(ComputedNode {
        size: Vec2::splat(SLIDER_THUMB_DIAMETER_DP * 2.0),
        inverse_scale_factor: 0.5,
        ..ComputedNode::default()
    });

    // The thumb centre at value 0 is inner-local 14 dp; the inner
    // origin sits at 8 dp, so the window press lands at 44 window px.
    press(&mut app, inner, 44.0);
    {
        let state = app
            .world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state");
        assert!(state.dragging, "window press on the thumb must hit it");
        assert_eq!(state.value, 0.0);
    }

    // A 132 window px drag is 66 dp, half of the 132 dp travel.
    bevy_drag_start(&mut app, inner);
    bevy_drag_total(&mut app, inner, 132.0);
    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert!((state.value - 50.0).abs() < f32::EPSILON);
}

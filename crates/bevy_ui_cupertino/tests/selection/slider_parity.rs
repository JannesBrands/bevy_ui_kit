//! Slider tests ported from the pre-merge (WP-F) suite, adapted to the
//! thumb-hit-test semantics: press-on-track gating, drag quantization
//! and clamping, discrete-value animation, RTL mirroring, the pure-state
//! fallback path, and the parity-scenario drag geometry. Split out of
//! `slider.rs`/`slider_gestures.rs` to respect the 1000-line limit.

use std::time::Duration;

use bevy::math::Vec2;
use bevy::picking::events::{PointerDrag, PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;
use bevy::ui::Val;
use bevy::ui_widgets::{Slider, SliderValue};

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoSelectionPlugin, CupertinoSlider, CupertinoSliderChanged,
    CupertinoSliderState, SLIDER_HEIGHT_DP, SLIDER_THUMB_DIAMETER_DP,
};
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
fn slider_press_on_track_does_not_move_thumb() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    let inner = slider_inner(&app, slider);
    fake_slider_layout(&mut app, slider);

    // Surface x = 88 is the midpoint (the inner track is centred on the
    // root, so surface and root coordinates share the centre). Flutter's
    // CupertinoSlider only reacts to drags starting on the thumb: a tap
    // on the track must not move the thumb or emit a change.
    press(&mut app, inner, 88.0);
    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert!((state.value).abs() < f32::EPSILON, "tap leaves the value");
    assert!(
        collected(&events).is_empty(),
        "a tap on the track emits no change"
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

    // The press (on the thumb at value 0, surface x = 8 + 14) anchors
    // the drag at 0 without moving the thumb. Bevy drags scale the
    // *total* distance from drag start.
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

    // A press on the thumb does not snap: the value stays at the 0
    // anchor and nothing is emitted. (Off-thumb presses start no drag
    // at all — Flutter's thumb-only hit test.)
    press(&mut app, inner, 22.0);
    assert_eq!(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        0.0
    );
    assert!(collected(&events).is_empty(), "the press emits no change");
    bevy_drag_start(&mut app, inner);

    // Small drags accumulate in raw value units but stay inside the same
    // division, so they emit nothing new. Bevy reports the total distance
    // from drag start over the 132 dp thumb travel: 8 px moves ~6.1 raw
    // units and 16 px ~12.1, both below the 12.5 midpoint to the 25 step.
    // A total of 32 px moves ~24.2 raw units and crosses into 25.
    bevy_drag_total(&mut app, inner, 8.0);
    bevy_drag_total(&mut app, inner, 16.0);
    assert!(
        collected(&events).is_empty(),
        "sub-division drags emit nothing"
    );

    bevy_drag_total(&mut app, inner, 32.0);
    assert_eq!(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        25.0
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

    // A press on the thumb does not move it; dragging to the end
    // commits the logical value immediately...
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

    // Bevy anchors the drag at the `SliderValue` observed on drag start
    // and scales the *total* distance by `node - thumb` (132 dp on the
    // inner track here); 83.16 dp is 63 % of that travel, i.e. a raw
    // value of 63. The drag starts from a press on the thumb (surface
    // x = 22 at value 0): off-thumb drags are gated out entirely.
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

    // The press anchors the drag at 0 without moving the thumb; in RTL
    // the thumb at value 0 sits at the right end (surface x = 154), and
    // the drag delta is mirrored: +66 px rightwards would decrease
    // the value by half the range (clamped at the 0 minimum, no event),
    // while -66 px leftwards increases it by half the range.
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
    bevy_drag_total(&mut app, inner, -66.0);
    {
        let state = app
            .world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state");
        assert_eq!(state.value, 50.0);
    }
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
    // The press must not jump the thumb (Flutter: a tap on the track is
    // a no-op); only the following 66 px drag moves it, by 66/132 of
    // the range.
    // Events are triggered without an intervening frame: applying a
    // value re-inserts `SliderValue`, but nothing restores the
    // host-removed `Slider` component. The press lands on the thumb
    // (inner-local x = thumb radius 14 at value 0; root_x = 22 is the
    // thumb centre) so the fallback recognizer accepts the drag.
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
    assert_eq!(
        values,
        vec![50.0],
        "the press emits nothing; the drag emits once at 66/132 of the range"
    );
}

#[test]
fn cupertino_slider_drag_fraction_matches_scenario_geometry() {
    // The parity scenario geometry: a 578 px wide continuous slider at
    // 0.4 has a 534 px thumb travel (578 - 2*8 padding - 28 thumb), so
    // a 120 px rightward drag lands at 0.4 + 120/534. Exercised through
    // the Cupertino fallback path (Bevy components removed); the press
    // lands on the thumb (centre at root x = 8 + 14 + 0.4*534 = 235.6,
    // hit zone ±22) and anchors at the current value without snapping.
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.4)
            .width(578.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    app.world_mut()
        .entity_mut(inner)
        .remove::<(Slider, SliderValue)>();

    app.world_mut().trigger(PointerPress {
        entity: inner,
        pointer: pointer_at(231.6),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    assert_close(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        0.4,
        f32::EPSILON,
        "the press itself does not move the thumb",
    );
    let mut x = 231.6;
    for _ in 0..6 {
        x += 20.0;
        app.world_mut().trigger(PointerDrag {
            entity: inner,
            pointer: pointer_at(x),
            button: PointerButton::Primary,
            distance: Vec2::new(x - 231.6, 0.0),
            delta: Vec2::new(20.0, 0.0),
        });
    }
    app.world_mut().trigger(PointerRelease {
        entity: inner,
        pointer: pointer_at(351.6),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Flush the deferred `CupertinoSliderChanged` triggers queued by the
    // drag observers before reading the collected events.
    app.update();

    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert_close(
        state.value,
        0.4 + 120.0 / 534.0,
        1e-4,
        "120 px over the 534 px travel from the 0.4 anchor",
    );
    assert_eq!(collected(&events).len(), 6, "one change per drag step");
}

#[test]
fn bevy_drag_keeps_unquantized_anchor_without_press_snap() {
    // The drag tracker: the spawned value 63 quantizes to 75 while the
    // unquantized drag position stays 63. A press must not snap the
    // thumb to the pressed track position (Flutter: tap-on-track is a
    // no-op), and Bevy's drag anchors at the quantized 75 while
    // Cupertino accumulation starts from raw 63. A 20 px total drag
    // therefore stays at 75 (raw ~78.2), where pure Bevy anchoring
    // would propose ~90.2 and jump to 100.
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
        CupertinoSlider::new(63.0)
            .range(0.0, 100.0)
            .divisions(4)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    fake_slider_layout(&mut app, slider);

    // Press at the position that used to snap raw 63 to the 75 step:
    // the quantized value is already 75, and the press changes nothing.
    press(&mut app, inner, 105.16);
    assert_eq!(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        75.0
    );
    assert!(
        collected(&events).is_empty(),
        "a press on the track emits no change"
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
fn slider_press_on_track_does_not_move_but_drag_at_real_layout_does() {
    // Real `UiPlugin` layout (no faked `ComputedNode`): a 272 px parent
    // lays the slider root out at 272 px, so the inner track resolves
    // to 272 - 2*8 = 256 px and Bevy's drag geometry measures against
    // that real geometry (travel = 256 - 28 thumb = 228 px). Flutter
    // semantics: a press (tap) on the track must not move the thumb;
    // a drag accumulates its distance over the travel from the value
    // anchored at press time.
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

    // Press at 75% across the inner track: no snap, no change event.
    press(&mut app, inner, size.x.mul_add(0.75, left));
    assert_close(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value,
        0.0,
        f32::EPSILON,
        "a tap on the track does not move the thumb",
    );
    assert!(collected(&events).is_empty(), "a tap emits no change");

    // A press on the thumb (inner-local centre x = thumb radius at
    // value 0) starts the drag Flutter recognizes; a 45.6 px drag over
    // the 228 px travel moves the value by 20 %.
    press(&mut app, inner, SLIDER_THUMB_DIAMETER_DP.mul_add(0.5, left));
    bevy_drag_start(&mut app, inner);
    bevy_drag_total(&mut app, inner, 45.6);
    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert_close(state.value, 20.0, 0.5, "drag distance maps over the travel");
    assert_close(
        bevy_slider_value(&app, slider),
        state.value,
        f32::EPSILON,
        "Bevy SliderValue synced to the dragged value",
    );
    assert_eq!(collected(&events).len(), 1, "one change event for the drag");

    bevy_drag_end(&mut app, inner, 45.6);
    assert_eq!(
        collected(&events).len(),
        1,
        "the drag-end proposal at the same value emits nothing more"
    );
}

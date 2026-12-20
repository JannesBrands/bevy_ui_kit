//! WP-9 acceptance tests (bevy-ui-integration A-14): the Cupertino
//! slider keeps Bevy's `Slider` component mounted in both directions
//! (stable schema across theme flips) and mirrors values at the
//! observer boundary (`x → min + max − x` in RTL) instead of gating
//! the component off. Flutter references: the thumb paints at the
//! mirrored travel position in RTL (`cupertino/slider.dart:488-498`),
//! drag deltas mirror (`slider.dart:515-518`), and the material
//! slider mirrors the horizontal keyboard intents in RTL while
//! up/down always increase/decrease (`material/slider.dart:745-750`).

use bevy::input::keyboard::KeyCode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{Slider, SliderRange, SliderStep, SliderValue};

use bevy_ui_cupertino::components::selection::{
    CupertinoSelectionPlugin, CupertinoSlider, CupertinoSliderChanged, CupertinoSliderState,
};
use bevy_ui_cupertino::foundations::{CupertinoFoundationsPlugin, CupertinoThemeData};

use super::common::{bevy_driven_app, selection_test_app, spawn_widget};
use super::slider::{
    bevy_drag_end, bevy_drag_start, bevy_drag_total, bevy_slider_value, fake_slider_layout,
    slider_inner,
};
use super::{collect, collected, key, press};

fn set_rtl(app: &mut bevy::app::App, rtl: bool) {
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = if rtl {
        bevy_ui_cupertino::foundations::CupertinoTextDirection::Rtl
    } else {
        bevy_ui_cupertino::foundations::CupertinoTextDirection::Ltr
    };
}

fn logical_value(app: &bevy::app::App, slider: bevy::ecs::entity::Entity) -> f32 {
    app.world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state")
        .value
}

fn values(events: &std::sync::Arc<std::sync::Mutex<Vec<CupertinoSliderChanged>>>) -> Vec<f32> {
    collected(events).iter().map(|event| event.value).collect()
}

#[test]
fn slider_schema_is_stable_across_direction_flips() {
    // Stable-schema acceptance (WP-9): `Slider`/`SliderValue`/
    // `SliderRange`/`SliderStep` are present before and after every
    // theme-direction flip; only the native value's mirror image
    // changes, never the logical value.
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(30.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);

    let assert_schema = |app: &bevy::app::App, expected_native: f32| {
        let world = app.world().entity(inner);
        assert!(world.contains::<Slider>(), "Slider mounted");
        assert_eq!(
            world.get::<SliderValue>().expect("slider value").0,
            expected_native
        );
        let range = world.get::<SliderRange>().expect("slider range");
        assert_eq!((range.start(), range.end()), (0.0, 100.0));
        assert_eq!(world.get::<SliderStep>().expect("slider step").0, 10.0);
        assert_eq!(
            logical_value(app, slider),
            30.0,
            "logical value never moves"
        );
    };

    assert_schema(&app, 30.0);
    set_rtl(&mut app, true);
    app.update();
    app.update();
    assert_schema(&app, 70.0);
    set_rtl(&mut app, false);
    app.update();
    app.update();
    assert_schema(&app, 30.0);
    assert_eq!(
        collected(&events),
        [] as [CupertinoSliderChanged; 0],
        "direction flips emit no change events"
    );
}

#[test]
fn rtl_bevy_drag_mirrors_around_the_anchor() {
    // Drag symmetry (WP-9): in RTL a rightward Bevy drag decreases
    // the logical value and a leftward drag increases it, anchored at
    // the mirrored native value (`slider.dart:515-518`).
    let mut app = selection_test_app();
    set_rtl(&mut app, true);
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(30.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    fake_slider_layout(&mut app, slider);
    // Native copy is the mirror image: logical 30 <-> native 70.
    assert_eq!(bevy_slider_value(&app, slider), 70.0);

    // Thumb centre in RTL at value 30: root x = 22 + 0.7 * 132.
    press(&mut app, inner, 114.4);
    bevy_drag_start(&mut app, inner);
    // +33 px rightward of the 132 px travel: native 70 + 25 = 95,
    // mirrored logical 5.
    bevy_drag_total(&mut app, inner, 33.0);
    assert_eq!(logical_value(&app, slider), 5.0);
    assert!(
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .dragging
    );
    assert_eq!(bevy_slider_value(&app, slider), 95.0);
    assert_eq!(values(&events), vec![5.0]);

    // -33 px leftward from the same anchor: native 45, logical 55.
    bevy_drag_total(&mut app, inner, -33.0);
    assert_eq!(logical_value(&app, slider), 55.0);
    assert_eq!(bevy_slider_value(&app, slider), 45.0);
    assert_eq!(values(&events), vec![5.0, 55.0]);

    bevy_drag_end(&mut app, inner, -33.0);
    assert!(
        !app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .dragging
    );
    assert_eq!(
        values(&events),
        vec![5.0, 55.0],
        "final proposal repeats the value"
    );
}

#[test]
fn rtl_programmatic_sets_mirror_both_ways() {
    // Programmatic symmetry (WP-9): a logical write mirrors into
    // `SliderValue`, and a native `SliderValue` insert mirrors back
    // into the logical state — each exactly once, no feedback events
    // on the logical→native edge.
    let mut app = selection_test_app();
    set_rtl(&mut app, true);
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(10.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    assert_eq!(
        bevy_slider_value(&app, slider),
        90.0,
        "spawn mirrors 10 → 90"
    );

    app.world_mut()
        .get_mut::<CupertinoSliderState>(slider)
        .expect("slider state mut")
        .set_value(42.0);
    app.update();
    assert_eq!(logical_value(&app, slider), 42.0);
    assert_eq!(
        bevy_slider_value(&app, slider),
        58.0,
        "logical 42 mirrors to native 58"
    );
    assert_eq!(collected(&events), [] as [CupertinoSliderChanged; 0]);

    app.world_mut().entity_mut(inner).insert(SliderValue(80.0));
    app.update();
    app.update();
    assert_eq!(
        logical_value(&app, slider),
        20.0,
        "native 80 mirrors to logical 20"
    );
    assert_eq!(bevy_slider_value(&app, slider), 80.0);
    assert_eq!(values(&events), vec![20.0]);
}

#[test]
fn rtl_disabled_slider_is_frozen_until_reenabled() {
    // Disabled symmetry (WP-9): in RTL a disabled slider ignores
    // drag, horizontal keys (Bevy gates on `InteractionDisabled`),
    // vertical keys (Cupertino observer), and programmatic sync;
    // re-enabling applies the pending logical value mirrored.
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    set_rtl(&mut app, true);
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(30.0)
            .range(0.0, 100.0)
            .disabled()
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    fake_slider_layout(&mut app, slider);

    assert!(app.world().entity(inner).contains::<Slider>());
    assert!(app.world().entity(inner).contains::<InteractionDisabled>());
    assert!(app.world().entity(inner).get::<TabIndex>().is_none());
    assert_eq!(bevy_slider_value(&app, slider), 70.0);

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(inner, FocusCause::Navigated);
    key(&mut app, KeyCode::ArrowRight);
    key(&mut app, KeyCode::ArrowUp);
    press(&mut app, inner, 114.4);
    bevy_drag_start(&mut app, inner);
    bevy_drag_total(&mut app, inner, 33.0);
    assert_eq!(logical_value(&app, slider), 30.0);
    assert_eq!(values(&events), Vec::<f32>::new());

    // Direct logical write while disabled: state moves, native copy
    // stays frozen until re-enabled.
    app.world_mut()
        .get_mut::<CupertinoSliderState>(slider)
        .expect("slider state mut")
        .set_value(60.0);
    app.update();
    app.update();
    assert_eq!(logical_value(&app, slider), 60.0);
    assert_eq!(
        bevy_slider_value(&app, slider),
        70.0,
        "native copy frozen while disabled"
    );

    app.world_mut()
        .get_mut::<CupertinoSliderState>(slider)
        .expect("slider state mut")
        .disabled = false;
    app.update();
    app.update();
    assert!(!app.world().entity(inner).contains::<InteractionDisabled>());
    assert_eq!(
        app.world().entity(inner).get::<TabIndex>(),
        Some(&TabIndex(0)),
        "tab stop restored on re-enable"
    );
    assert_eq!(
        bevy_slider_value(&app, slider),
        40.0,
        "logical 60 mirrors to native 40"
    );
    assert_eq!(
        values(&events),
        Vec::<f32>::new(),
        "own-side sync emits nothing"
    );
}

#[test]
fn vertical_and_page_keys_step_logically_in_both_directions() {
    // Vertical/page ownership (WP-9): Bevy's slider key map has no
    // Up/Down/Page keys (verified in `bevy_ui_widgets` 0.20.1), so
    // Cupertino's focused-input observer owns them in logical units —
    // up/PageUp always increase, down/PageDown always decrease, a page
    // is ten steps — in LTR and RTL alike
    // (`material/slider.dart:745-750` for the up/down contract).
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(inner, FocusCause::Navigated);

    key(&mut app, KeyCode::ArrowUp);
    key(&mut app, KeyCode::ArrowDown);
    key(&mut app, KeyCode::PageDown);
    key(&mut app, KeyCode::PageUp);
    key(&mut app, KeyCode::ArrowUp);
    assert_eq!(values(&events), vec![60.0, 50.0, 0.0, 100.0]);
    assert_eq!(bevy_slider_value(&app, slider), 100.0);

    // RTL: the vertical keys are direction-independent, the native
    // copy stays mirrored, and root-placed focus still steps them
    // (the observer is registered on the root as well).
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    set_rtl(&mut app, true);
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(inner, FocusCause::Navigated);

    key(&mut app, KeyCode::ArrowUp);
    assert_eq!(
        logical_value(&app, slider),
        60.0,
        "ArrowUp increases in RTL too"
    );
    assert_eq!(
        bevy_slider_value(&app, slider),
        40.0,
        "native copy mirrored"
    );
    key(&mut app, KeyCode::PageDown);
    key(&mut app, KeyCode::ArrowDown);
    assert_eq!(values(&events), vec![60.0, 0.0]);

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(slider, FocusCause::Navigated);
    key(&mut app, KeyCode::ArrowUp);
    assert_eq!(
        values(&events),
        vec![60.0, 0.0, 10.0],
        "root focus steps vertical keys"
    );
}

#[test]
fn slider_keyboard_without_dispatch_does_not_step() {
    // WP-9 delegation model: keyboard handling is entirely
    // `FocusedInput`-based (Bevy owns horizontal keys, Cupertino owns
    // vertical/page keys), so without `InputDispatchPlugin` — which
    // the full `CupertinoPlugin` bundle registers when `InputPlugin`
    // is present (WP-1) — raw `KeyboardInput` messages never reach
    // the slider. This pins that contract; dispatch-driven hosts are
    // covered by `bevy_keyboard_steps_cupertino_slider` and friends.
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(inner, FocusCause::Navigated);

    key(&mut app, KeyCode::ArrowRight);
    key(&mut app, KeyCode::ArrowUp);
    key(&mut app, KeyCode::Home);

    assert_eq!(logical_value(&app, slider), 50.0);
    assert_eq!(bevy_slider_value(&app, slider), 50.0);
    assert_eq!(collected(&events), [] as [CupertinoSliderChanged; 0]);
    assert!(app.world().entity(inner).contains::<Slider>());
}

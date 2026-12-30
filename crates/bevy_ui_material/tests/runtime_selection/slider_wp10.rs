//! md-inputs WP-10 acceptance tests (`plans/md-inputs.md` WP-10,
//! T05/T30 + Re-Audit-#3 MAT-09/MAT-10): slider assistive-technology
//! semantics actions, pointer interaction modes, and secondary-track
//! repaint.

use super::common::{
    a11y_meta, assert_percent, children_of, current_theme, keyboard_input, pointer,
    release_pointer, root, slider_state, test_app, test_app_with_a11y,
};
use super::helpers::{drag_start, observe_ends, value_change};
use super::{descendants, press_pointer};

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::FocusedInput;
use bevy::math::Vec2;
use bevy::picking::events::PointerDrag;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, Val};
use bevy::ui_widgets::{Slider as UiSlider, TrackClick};

use bevy_ui_foundation::{SemanticsDecrement, SemanticsIncrement, SemanticsSetValue};
use bevy_ui_material::SliderValue;
use bevy_ui_material::components::selection::{
    Md3Slider, Md3SliderAllowedInteraction, Md3SliderChangeStart, Md3SliderGeneration,
};
use bevy_ui_material::core::a11y::Md3A11yRole;
use bevy_ui_material::core::events::Md3SliderChanged;
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_layer::{
    disabled_color, srgb_blended_color, srgb_matched_color_to,
};

/// Records `(value, range_end, committed)` tuples for slider events.
type SliderEventLog = Arc<Mutex<Vec<(f32, Option<f32>, bool)>>>;

/// Observes `Md3SliderChanged` and records value, range end, and commit flag.
fn observe_slider(app: &mut App, entity: Entity) -> SliderEventLog {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3SliderChanged>| {
            sink.lock()
                .expect("slider log")
                .push((event.value, event.range_end, event.committed));
        });
    events
}

/// Observes `Md3SliderChangeStart` and records value/range-end pairs.
fn observe_starts(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<(f32, Option<f32>)>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3SliderChangeStart>| {
            sink.lock()
                .expect("slider start log")
                .push((event.value, event.range_end));
        });
    events
}

/// Percent formatter in the shape of Flutter's
/// `semanticFormatterCallback` example (`slider.dart:540-544`).
fn percent(value: f32) -> String {
    format!("{value:.0}%")
}

/// Finds the range slider's upper thumb: the only descendant carrying
/// its own slider accessibility meta.
fn upper_thumb(app: &App, slider: Entity) -> Entity {
    descendants(app, slider)
        .into_iter()
        .find(|entity| {
            *entity != slider
                && app
                    .world()
                    .get::<bevy_ui_material::core::a11y::Md3A11yMeta>(*entity)
                    .is_some_and(|meta| meta.role == Md3A11yRole::Slider)
        })
        .expect("upper thumb")
}

/// Finds the primary thumb: the 20 dp (2023 Md) handle child.
fn primary_thumb(app: &App, slider: Entity) -> Entity {
    children_of(app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .expect("primary thumb")
}

/// The disabled thumb is generation-dependent in Flutter: the 2023
/// default pre-blends `onSurface@38%` over `surface`
/// (`Color.alphaBlend`, `slider.dart:2222`) and paints opaque over
/// the track, while the 2024 default stays the translucent tint
/// (alpha re-solved for Bevy's linear blend).
#[test]
fn disabled_thumb_paint_per_generation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();

    let spawn_disabled = |app: &mut App, generation: Md3SliderGeneration| {
        let mut commands = app.world_mut().commands();
        let slider = Md3Slider::new()
            .value(0.5)
            .generation(generation)
            .disabled()
            .spawn(&mut commands, parent, &theme);
        app.update();
        slider
    };
    let thumb_color = |app: &App, slider: Entity, wide: bool| {
        let thumb = children_of(app, slider)
            .into_iter()
            .find(|child| {
                app.world().get::<Node>(*child).is_some_and(|node| {
                    if wide {
                        node.width == Val::Px(20.0)
                    } else {
                        node.width == Val::Px(4.0) && node.height == Val::Px(44.0)
                    }
                })
            })
            .expect("thumb");
        app.world()
            .get::<BackgroundColor>(thumb)
            .expect("thumb background")
            .0
    };

    let disabled_2023 = spawn_disabled(&mut app, Md3SliderGeneration::M2023);
    let blended = srgb_blended_color(scheme.on_surface, scheme.surface, 0.38);
    assert_eq!(blended.alpha(), 1.0);
    assert_eq!(
        thumb_color(&app, disabled_2023, true),
        blended,
        "2023 disabled thumb is the opaque alphaBlend over surface"
    );

    // The active segment paints over the inactive track node, so its
    // tint solves against the painted inactive colour (12 % over
    // surface), landing on Flutter's (168,163,170) instead of the
    // double-composited (150,146,151); the inactive track itself
    // solves against the surface. (Children 0/1 are the inactive /
    // active track nodes, as in `slider_idle_writes`.)
    let track_children = children_of(&app, disabled_2023);
    let inactive_bg = app
        .world()
        .get::<BackgroundColor>(track_children[0])
        .expect("inactive background")
        .0;
    assert_eq!(
        inactive_bg,
        disabled_color(&scheme, 0.12),
        "disabled inactive track is the solved 12 % tint"
    );
    let active_bg = app
        .world()
        .get::<BackgroundColor>(track_children[1])
        .expect("active background")
        .0;
    let inactive_painted = srgb_blended_color(scheme.on_surface, scheme.surface, 0.12);
    assert_eq!(
        active_bg,
        srgb_matched_color_to(
            scheme.on_surface,
            inactive_painted,
            srgb_blended_color(scheme.on_surface, scheme.surface, 0.38),
            0.38,
        ),
        "disabled active track solves to the surface blend over the inactive backdrop"
    );

    let disabled_2024 = spawn_disabled(&mut app, Md3SliderGeneration::M2024);
    assert_eq!(
        thumb_color(&app, disabled_2024, false),
        disabled_color(&scheme, 0.38),
        "2024 disabled thumb is the solved translucent tint"
    );
}

/// T05: `SemanticsIncrement` steps by the shared keyboard step
/// (5 % continuous), brackets Start/Changed/End like the keyboard
/// path, mirrors into the native `SliderValue`, and refreshes the
/// formatted a11y `value_text` after the step.
#[test]
fn semantics_increment_steps_brackets_and_formats() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(40.0)
            .semantic_formatter(percent)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let starts = observe_starts(&mut app, slider);
    let ends = observe_ends(&mut app, slider);
    let changed = observe_slider(&mut app, slider);

    app.world_mut().trigger(SemanticsIncrement {
        entity: slider,
        value: None,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 45.0, "+5 % of 0..100");
    assert_eq!(
        app.world()
            .get::<SliderValue>(slider)
            .expect("native slider value")
            .0,
        45.0,
        "native mirror follows the semantics step"
    );
    assert_eq!(a11y_meta(&app, slider).numeric_value, Some(45.0));
    assert_eq!(
        a11y_meta(&app, slider).value_text,
        Some("45%".to_owned()),
        "formatted value text refreshes after the step"
    );
    assert_eq!(*starts.lock().expect("start log"), vec![(40.0, None)]);
    assert_eq!(
        *changed.lock().expect("changed log"),
        vec![(45.0, None, true)]
    );
    assert_eq!(*ends.lock().expect("end log"), vec![(45.0, None)]);

    app.world_mut().trigger(SemanticsDecrement {
        entity: slider,
        value: None,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 40.0);

    // SetValue jumps through the same path and clamps into the range.
    app.world_mut().trigger(SemanticsSetValue {
        entity: slider,
        numeric_value: Some(250.0),
        text_value: None,
    });
    app.update();
    assert_eq!(
        slider_state(&app, slider).value,
        100.0,
        "set-value clamps at max"
    );

    // Increment at the bound still brackets, but emits no Changed
    // (the keyboard path's established clamp behaviour).
    let changed_len = changed.lock().expect("changed log").len();
    app.world_mut().trigger(SemanticsIncrement {
        entity: slider,
        value: None,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 100.0);
    assert_eq!(
        changed.lock().expect("changed log").len(),
        changed_len,
        "no Changed when the clamped step does not move"
    );
    assert_eq!(
        starts.lock().expect("start log").len(),
        changed_len + 1,
        "Start still brackets the clamped step"
    );
    assert_eq!(ends.lock().expect("end log").len(), changed_len + 1);
}

/// T05: discrete semantics steps are `1/divisions`; non-numeric and
/// non-finite set-value payloads are dropped.
#[test]
fn semantics_discrete_step_and_set_value_guards() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .steps(Some(4))
            .value(0.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let changed = observe_slider(&mut app, slider);

    app.world_mut().trigger(SemanticsIncrement {
        entity: slider,
        value: None,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 25.0, "1/4 of the span");

    // Textual and non-finite payloads never move a numeric slider
    // (the foundation dispatch drops them; direct triggers are
    // guarded here as well).
    for payload in [
        SemanticsSetValue {
            entity: slider,
            numeric_value: None,
            text_value: Some("50".to_owned()),
        },
        SemanticsSetValue {
            entity: slider,
            numeric_value: Some(f64::INFINITY),
            text_value: None,
        },
    ] {
        app.world_mut().trigger(payload);
        app.update();
        assert_eq!(slider_state(&app, slider).value, 25.0);
    }
    assert_eq!(
        changed.lock().expect("changed log").len(),
        1,
        "dropped payloads emit no Changed"
    );

    app.world_mut().trigger(SemanticsSetValue {
        entity: slider,
        numeric_value: Some(-50.0),
        text_value: None,
    });
    app.update();
    assert_eq!(
        slider_state(&app, slider).value,
        0.0,
        "set-value clamps at min"
    );
}

/// T05: an event targeted at the range upper thumb moves only
/// `range_end` (Flutter wires per-thumb increase/decrease actions),
/// exactly once per event.
#[test]
fn semantics_upper_thumb_moves_range_end_only() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let upper = upper_thumb(&app, slider);
    let starts = observe_starts(&mut app, slider);
    let ends = observe_ends(&mut app, slider);
    let changed = observe_slider(&mut app, slider);

    app.world_mut().trigger(SemanticsIncrement {
        entity: upper,
        value: None,
    });
    app.update();
    let state = slider_state(&app, slider);
    assert_eq!(state.value, 20.0, "primary handle untouched");
    assert_eq!(state.range_end, 85.0, "one step, applied exactly once");
    assert_eq!(
        app.world()
            .get::<SliderValue>(slider)
            .expect("native slider value")
            .0,
        20.0,
        "native mirror tracks the primary handle"
    );
    assert_eq!(a11y_meta(&app, slider).numeric_value, Some(20.0));
    assert_eq!(a11y_meta(&app, upper).numeric_value, Some(85.0));
    assert_eq!(*starts.lock().expect("start log"), vec![(20.0, Some(80.0))]);
    assert_eq!(
        *changed.lock().expect("changed log"),
        vec![(20.0, Some(85.0), true)]
    );
    assert_eq!(*ends.lock().expect("end log"), vec![(20.0, Some(85.0))]);

    app.world_mut().trigger(SemanticsDecrement {
        entity: upper,
        value: None,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).range_end, 80.0);
}

/// T05: disabled sliders ignore semantics actions entirely (the
/// foundation also withholds the advertised actions on the node).
#[test]
fn semantics_disabled_slider_ignores_actions() {
    let mut app = test_app_with_a11y();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(40.0)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    let enabled = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(40.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let starts = observe_starts(&mut app, disabled);
    let ends = observe_ends(&mut app, disabled);

    app.world_mut().trigger(SemanticsIncrement {
        entity: disabled,
        value: None,
    });
    app.world_mut().trigger(SemanticsSetValue {
        entity: disabled,
        numeric_value: Some(90.0),
        text_value: None,
    });
    app.update();
    assert_eq!(slider_state(&app, disabled).value, 40.0);
    assert!(starts.lock().expect("start log").is_empty());
    assert!(ends.lock().expect("end log").is_empty());

    // The projected nodes advertise the ranged actions only while
    // enabled (foundation `advertise_actions`, SEM-03).
    let enabled_node = app
        .world()
        .get::<bevy_a11y::AccessibilityNode>(enabled)
        .expect("enabled slider node");
    for action in [
        accesskit::Action::Increment,
        accesskit::Action::Decrement,
        accesskit::Action::SetValue,
    ] {
        assert!(
            enabled_node.0.supports_action(action),
            "enabled slider advertises {action:?}"
        );
    }
    let disabled_node = app
        .world()
        .get::<bevy_a11y::AccessibilityNode>(disabled)
        .expect("disabled slider node");
    for action in [
        accesskit::Action::Increment,
        accesskit::Action::Decrement,
        accesskit::Action::SetValue,
    ] {
        assert!(
            !disabled_node.0.supports_action(action),
            "disabled slider withholds {action:?}"
        );
    }
}

/// T30: the builder mode maps onto the native `TrackClick` pipeline
/// (tap modes snap, slide modes drag relatively) and round-trips
/// through the state.
#[test]
fn allowed_interaction_maps_to_native_track_click() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    for (mode, expected) in [
        (Md3SliderAllowedInteraction::TapAndSlide, TrackClick::Snap),
        (Md3SliderAllowedInteraction::TapOnly, TrackClick::Snap),
        (Md3SliderAllowedInteraction::SlideOnly, TrackClick::Drag),
        (Md3SliderAllowedInteraction::SlideThumb, TrackClick::Drag),
    ] {
        let slider = {
            let mut commands = app.world_mut().commands();
            Md3Slider::new()
                .bounds(0.0, 100.0)
                .value(10.0)
                .allowed_interaction(mode)
                .spawn(&mut commands, parent, &theme)
        };
        app.update();
        assert_eq!(slider_state(&app, slider).allowed_interaction, mode);
        assert_eq!(
            app.world()
                .get::<UiSlider>(slider)
                .expect("native slider")
                .track_click,
            expected,
            "{mode:?} maps to {expected:?}"
        );
    }
    // Default builder keeps today's behaviour (tapAndSlide = Snap).
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(
        slider_state(&app, slider).allowed_interaction,
        Md3SliderAllowedInteraction::default()
    );
    assert_eq!(
        app.world()
            .get::<UiSlider>(slider)
            .expect("native slider")
            .track_click,
        TrackClick::Snap
    );
}

/// T30: `tapOnly` applies the tap snap but ignores every drag
/// continuation (including the drag-end final payload).
#[test]
fn tap_only_ignores_drag_continuation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .allowed_interaction(Md3SliderAllowedInteraction::TapOnly)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let starts = observe_starts(&mut app, slider);
    let ends = observe_ends(&mut app, slider);
    let changed = observe_slider(&mut app, slider);

    press_pointer(&mut app, slider);
    value_change(&mut app, slider, 60.0, false);
    assert_eq!(slider_state(&app, slider).value, 60.0, "tap snap applies");
    assert_eq!(*starts.lock().expect("start log"), vec![(20.0, None)]);

    drag_start(&mut app, slider);
    value_change(&mut app, slider, 80.0, false);
    assert_eq!(slider_state(&app, slider).value, 60.0, "drag step ignored");
    value_change(&mut app, slider, 80.0, true);
    assert_eq!(
        slider_state(&app, slider).value,
        60.0,
        "drag-end final ignored"
    );
    assert_eq!(
        app.world()
            .get::<SliderValue>(slider)
            .expect("native slider value")
            .0,
        60.0,
        "native mirror restored to the tapped value"
    );

    release_pointer(&mut app, slider);
    assert_eq!(*ends.lock().expect("end log"), vec![(60.0, None)]);
    assert_eq!(
        *changed.lock().expect("changed log"),
        vec![(60.0, None, false), (60.0, None, true)],
        "only the tap snap (plus its release commit) is reported"
    );
}

/// T30: `slideOnly` ignores the tap snap; drag payloads apply. The
/// gate is gesture-scoped: a bare programmatic payload after release
/// still applies.
#[test]
fn slide_only_ignores_tap_snap() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .allowed_interaction(Md3SliderAllowedInteraction::SlideOnly)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let ends = observe_ends(&mut app, slider);

    press_pointer(&mut app, slider);
    value_change(&mut app, slider, 60.0, false);
    assert_eq!(slider_state(&app, slider).value, 20.0, "tap snap ignored");
    assert_eq!(
        app.world()
            .get::<SliderValue>(slider)
            .expect("native slider value")
            .0,
        20.0
    );

    drag_start(&mut app, slider);
    value_change(&mut app, slider, 60.0, false);
    assert_eq!(
        slider_state(&app, slider).value,
        60.0,
        "drag payload applies"
    );

    release_pointer(&mut app, slider);
    assert_eq!(*ends.lock().expect("end log"), vec![(60.0, None)]);

    value_change(&mut app, slider, 30.0, true);
    assert_eq!(
        slider_state(&app, slider).value,
        30.0,
        "gesture-scoped gate: bare payloads apply again after release"
    );
}

/// T30: `slideThumb` ignores track gestures entirely (no Start, no
/// value movement) and accepts drags that started on the thumb.
#[test]
fn slide_thumb_only_starts_on_thumb() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .allowed_interaction(Md3SliderAllowedInteraction::SlideThumb)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let starts = observe_starts(&mut app, slider);
    let ends = observe_ends(&mut app, slider);

    // Track press + drag: the gesture never starts.
    press_pointer(&mut app, slider);
    drag_start(&mut app, slider);
    value_change(&mut app, slider, 60.0, false);
    assert_eq!(
        slider_state(&app, slider).value,
        20.0,
        "track slide ignored"
    );
    release_pointer(&mut app, slider);
    assert!(
        starts.lock().expect("start log").is_empty(),
        "no Start for a track gesture in slideThumb mode"
    );
    assert!(ends.lock().expect("end log").is_empty());

    // Thumb press + drag: starts and applies.
    let thumb = primary_thumb(&app, slider);
    press_pointer(&mut app, thumb);
    assert_eq!(
        *starts.lock().expect("start log"),
        vec![(20.0, None)],
        "thumb press starts the gesture"
    );
    drag_start(&mut app, thumb);
    value_change(&mut app, slider, 60.0, false);
    assert_eq!(slider_state(&app, slider).value, 60.0, "thumb drag applies");
    release_pointer(&mut app, slider);
    assert_eq!(*ends.lock().expect("end log"), vec![(60.0, None)]);
}

/// T30 (range): `tapOnly` also ignores the custom upper-thumb drag
/// path, which bypasses the native value pipeline.
#[test]
fn tap_only_ignores_upper_thumb_drag() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .allowed_interaction(Md3SliderAllowedInteraction::TapOnly)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let upper = upper_thumb(&app, slider);
    app.world_mut().trigger(PointerDrag {
        entity: upper,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(24.0, 0.0),
        delta: Vec2::new(24.0, 0.0),
    });
    app.update();
    assert_eq!(
        slider_state(&app, slider).range_end,
        80.0,
        "upper-thumb slide ignored in tapOnly mode"
    );
}

/// T30: interaction modes gate pointer gestures only — semantics
/// increment still steps a slide-only slider (Flutter's
/// `increaseAction` never consults `allowedInteraction`).
#[test]
fn semantics_actions_ignore_interaction_mode() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(40.0)
            .allowed_interaction(Md3SliderAllowedInteraction::SlideThumb)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.world_mut().trigger(SemanticsIncrement {
        entity: slider,
        value: None,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 45.0);
}

/// MAT-10: the secondary segment is primary at 54 % and repaints
/// with the primary value on the native, semantics, and keyboard
/// paths (it used to freeze at its spawn geometry).
#[test]
fn secondary_track_repaints_with_value() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .secondary_track_value(80.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    // Continuous spawn order: [inactive, active, secondary, overlay, thumb].
    let secondary = children_of(&app, slider)[2];
    let spawn_node = app.world().get::<Node>(secondary).expect("secondary node");
    // Logical 20..80 paints inset-mapped (12.5 % start, 75 % scale).
    assert_percent(spawn_node.left, 27.5);
    assert_percent(spawn_node.width, 45.0);
    let expected_color = current_theme(&app)
        .color_scheme()
        .color(SemanticToken::Primary)
        .with_alpha(0.54);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(secondary)
            .expect("secondary color")
            .0,
        expected_color,
        "secondary segment is primary at 54 % (slider.dart:2194)"
    );

    let assert_span = |app: &App, left: f32, width: f32| {
        let node = app.world().get::<Node>(secondary).expect("secondary node");
        assert_percent(node.left, left);
        assert_percent(node.width, width);
    };

    value_change(&mut app, slider, 50.0, false);
    assert_span(&app, 50.0, 22.5);

    app.world_mut().trigger(SemanticsIncrement {
        entity: slider,
        value: None,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 55.0);
    assert_span(&app, 53.75, 18.75);

    app.world_mut().trigger(FocusedInput::new(
        slider,
        keyboard_input(KeyCode::ArrowRight, Key::ArrowRight),
        Entity::PLACEHOLDER,
    ));
    app.update();
    assert_eq!(slider_state(&app, slider).value, 60.0);
    assert_span(&app, 57.5, 15.0);
}

/// Issue #368 inventory: the slider's own keyboard handler swaps
/// Left/Right in RTL (Flutter's slider does the same), and the
/// shared directional traversal must not steal the press to move
/// focus off the thumb. Value and focus assertions pin both.
#[test]
fn rtl_arrow_keys_adjust_value_and_keep_thumb_focus() {
    use bevy::input::{ButtonInput, keyboard::KeyCode as KeyCode2};
    use bevy::input_focus::InputFocus;

    let mut app = test_app();
    app.world_mut()
        .resource_mut::<bevy_ui_material::Md3Theme>()
        .direction = bevy_ui_material::foundations::theme::LayoutDirection::Rtl;
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(50.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(slider, bevy::input_focus::FocusCause::Navigated);
    app.update();

    // Own handler (FocusedInput dispatch shape) + the polling
    // traversal input (`ButtonInput`) on the same press.
    app.world_mut().trigger(FocusedInput::new(
        slider,
        keyboard_input(KeyCode::ArrowRight, Key::ArrowRight),
        Entity::PLACEHOLDER,
    ));
    if !app.world().contains_resource::<ButtonInput<KeyCode2>>() {
        app.world_mut()
            .insert_resource(ButtonInput::<KeyCode2>::default());
    }
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode2>>()
        .press(KeyCode2::ArrowRight);
    app.update();
    assert_eq!(
        slider_state(&app, slider).value,
        45.0,
        "RTL ArrowRight decreases the value (physical thumb motion)"
    );
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(slider),
        "focus stays on the slider thumb"
    );

    app.world_mut().trigger(FocusedInput::new(
        slider,
        keyboard_input(KeyCode::ArrowLeft, Key::ArrowLeft),
        Entity::PLACEHOLDER,
    ));
    app.update();
    assert_eq!(
        slider_state(&app, slider).value,
        50.0,
        "RTL ArrowLeft increases the value back"
    );
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(slider));
}

use super::common::shared::observe_checkbox;
use super::common::{
    a11y_meta, activate, background_token, border_token, checkbox_state, children_of,
    current_theme, interaction, pointer, radio_state, root, switch_state, test_app, tick,
};
use super::helpers::{assert_disc_color_close, disc_color, disc_width};

use super::{click_pointer, descendants, observe_toggled};

use std::assert_matches;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use std::time::Duration;

use bevy::picking::events::{PointerDrag, PointerDragEnd};
use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{Node, Vec2};

use bevy::ui::{Checked, InteractionDisabled, Val};

use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3CheckboxListTile, Md3CheckboxState, Md3Chip, Md3ChipKind, Md3RadioButton,
    Md3RadioButtonState, Md3RadioGroupState, Md3RadioListTile, Md3Switch, Md3SwitchListTile,
    Md3SwitchState,
};

use bevy_ui_material::core::a11y::Md3A11yToggled;

use bevy_ui_material::core::events::Md3CheckboxValue;

use bevy::color::Alpha as _;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::core::states::{Md3Disabled, Md3Selected};
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_layer::srgb_matched_color;

use bevy_ui_material::ValueChange;

#[test]
fn checkbox_activate_native_value_and_tristate_cycle() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    let tri = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::indeterminate().spawn(&mut commands, parent, &theme)
    };
    app.update();

    let values = observe_checkbox(&mut app, checkbox);
    let tri_values = observe_checkbox(&mut app, tri);

    // M3 checkbox: a normal checkbox toggles between unchecked and checked
    // (`src/components/selection/toggles.rs:278-297`).
    activate(&mut app, checkbox);
    assert_eq!(
        checkbox_state(&app, checkbox).value,
        Md3CheckboxValue::Checked
    );
    assert_matches!(app.world().entity(checkbox).get::<Checked>(), Some(_));
    assert_matches!(app.world().entity(checkbox).get::<Md3Selected>(), Some(_));
    assert_eq!(
        a11y_meta(&app, checkbox).toggled,
        Some(Md3A11yToggled::True)
    );
    assert!(interaction(&app, checkbox).selected);

    // The native `ValueChange<bool>` payload is authoritative for binary
    // checkboxes (like Switch): `false` unchecks a checked box.
    app.world_mut().trigger(ValueChange::<bool> {
        source: checkbox,
        value: false,
        is_final: true,
    });
    app.update();
    assert_eq!(
        checkbox_state(&app, checkbox).value,
        Md3CheckboxValue::Unchecked,
        "the second activation leaves Checked again"
    );
    assert_matches!(app.world().entity(checkbox).get::<Checked>(), None);
    assert_matches!(app.world().entity(checkbox).get::<Md3Selected>(), None);
    assert_eq!(
        a11y_meta(&app, checkbox).toggled,
        Some(Md3A11yToggled::False)
    );

    // Payload-driven: `false` on an already-unchecked box is a no-op —
    // no state change and no change event (the tri-state cycle above
    // this via `Activate` remains the only path that checks it).
    app.world_mut().trigger(ValueChange::<bool> {
        source: checkbox,
        value: false,
        is_final: true,
    });
    app.update();
    assert_eq!(
        checkbox_state(&app, checkbox).value,
        Md3CheckboxValue::Unchecked,
        "ValueChange(false) on an unchecked box leaves it unchecked"
    );
    assert_eq!(
        *values.lock().expect("checkbox log"),
        vec![Md3CheckboxValue::Checked, Md3CheckboxValue::Unchecked]
    );

    // An indeterminate checkbox cycles Indeterminate -> Unchecked -> Checked
    // -> Indeterminate (M3 `null -> false -> true -> null`,
    // `toggles.rs:272-297`).
    activate(&mut app, tri);
    assert_eq!(
        checkbox_state(&app, tri).value,
        Md3CheckboxValue::Unchecked,
        "the first activation of an indeterminate box unchecks it"
    );
    assert_matches!(app.world().entity(tri).get::<Checked>(), None);
    activate(&mut app, tri);
    assert_eq!(checkbox_state(&app, tri).value, Md3CheckboxValue::Checked);
    activate(&mut app, tri);
    assert_eq!(
        checkbox_state(&app, tri).value,
        Md3CheckboxValue::Indeterminate
    );
    assert_matches!(app.world().entity(tri).get::<Md3Selected>(), Some(_));
    assert_eq!(a11y_meta(&app, tri).toggled, Some(Md3A11yToggled::Mixed));
    assert_eq!(
        *tri_values.lock().expect("checkbox log"),
        vec![
            Md3CheckboxValue::Unchecked,
            Md3CheckboxValue::Checked,
            Md3CheckboxValue::Indeterminate
        ]
    );
}

/// Flutter toggle semantics never carry a `selected` flag: `Checkbox`
/// reports checked/mixed only (`checkbox.dart` › `Semantics(checked: …,
/// mixed: …)`), `Switch` reports toggled only (`switch.dart`), and a
/// standalone `Radio` always reports a checked bool (`raw_radio.dart`).
/// The parity comparison reads `a11y.selected` straight from `Md3A11yMeta`,
/// so the meta must stay unselected in every value state while `toggled`
/// tracks the value; the visual selected state lives on the interaction
/// state and the `Md3Selected` marker instead.
#[test]
fn toggle_a11y_meta_never_marks_selected() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let checked = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::checked().spawn(&mut commands, parent, &theme)
    };
    let indeterminate = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::indeterminate().spawn(&mut commands, parent, &theme)
    };
    let unchecked = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true).spawn(&mut commands, parent, &theme)
    };
    let group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(2)))
        .id();
    let radio_a = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .selected(true)
            .group(group)
            .spawn(&mut commands, parent, &theme)
    };
    let radio_b = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1)
            .group(group)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    for (entity, toggled, label) in [
        (checked, Md3A11yToggled::True, "checked checkbox"),
        (
            indeterminate,
            Md3A11yToggled::Mixed,
            "indeterminate checkbox",
        ),
        (unchecked, Md3A11yToggled::False, "unchecked checkbox"),
        (switch, Md3A11yToggled::True, "checked switch"),
    ] {
        let meta = a11y_meta(&app, entity);
        assert!(
            !meta.selected,
            "{label} must not report a11y selected (Flutter carries no such flag)"
        );
        assert_eq!(meta.toggled, Some(toggled), "{label} toggled state");
    }
    // The visual selected state is unaffected by the meta cleanup.
    assert!(interaction(&app, checked).selected);
    assert!(interaction(&app, switch).selected);

    // Toggling keeps the meta unselected while toggled follows the value.
    activate(&mut app, unchecked);
    assert!(!a11y_meta(&app, unchecked).selected);
    assert_eq!(
        a11y_meta(&app, unchecked).toggled,
        Some(Md3A11yToggled::True)
    );

    // Radios: the group sync is authoritative (the builder's initial
    // `selected` does not move the group index), so drive the selection
    // through activation and assert the synced meta for both options.
    activate(&mut app, radio_a);
    assert!(!a11y_meta(&app, radio_a).selected);
    assert_eq!(a11y_meta(&app, radio_a).toggled, Some(Md3A11yToggled::True));
    assert!(!a11y_meta(&app, radio_b).selected);
    assert_eq!(
        a11y_meta(&app, radio_b).toggled,
        Some(Md3A11yToggled::False)
    );

    // Selecting the other radio re-syncs the whole group the same way.
    activate(&mut app, radio_b);
    app.update();
    assert!(!a11y_meta(&app, radio_a).selected);
    assert_eq!(
        a11y_meta(&app, radio_a).toggled,
        Some(Md3A11yToggled::False)
    );
    assert!(!a11y_meta(&app, radio_b).selected);
    assert_eq!(a11y_meta(&app, radio_b).toggled, Some(Md3A11yToggled::True));
}

#[test]
fn checkbox_error_and_disabled_gates() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let error = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::checked()
            .error()
            .spawn(&mut commands, parent, &theme)
    };
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Error styling survives activation: the indicator keeps the `error` role
    // instead of switching to `primary` (`toggles.rs:98-131,628-669`).
    let indicator = children_of(&app, error)[0];
    assert_eq!(
        background_token(&app, indicator),
        Some(SemanticToken::Error)
    );
    assert_eq!(border_token(&app, indicator), Some(SemanticToken::Error));
    // The check strokes live on the mark plate (root children:
    // indicator, plate, disc) and take the onError token.
    let plate = children_of(&app, error)[1];
    let stroke = children_of(&app, plate)[0];
    assert_eq!(background_token(&app, stroke), Some(SemanticToken::OnError));

    activate(&mut app, error);
    assert!(checkbox_state(&app, error).error, "the error flag persists");
    assert_eq!(
        checkbox_state(&app, error).value,
        Md3CheckboxValue::Unchecked
    );
    assert_eq!(
        background_token(&app, indicator),
        None,
        "an unchecked error checkbox keeps a transparent fill and only an error outline"
    );
    assert_eq!(border_token(&app, indicator), Some(SemanticToken::Error));
    // The unchecked box clears the check: Flutter resolves the check
    // colour transparent while unselected
    // (`checkbox_defaults_m3.g.dart` checkColor), so the strokes
    // carry no colour or theme binding.
    assert_eq!(background_token(&app, stroke), None);
    assert_eq!(
        app.world()
            .get::<bevy::ui::BackgroundColor>(stroke)
            .expect("stroke background")
            .0,
        bevy::color::Color::NONE
    );
    assert!(interaction(&app, error).error);

    // Disabled gates every path: semantic `Activate`, native `ValueChange`,
    // and the pointer pipeline (`toggles.rs:601-609`,
    // `bevy_ui_widgets-0.20.1/src/checkbox.rs:67-85`).
    assert!(
        app.world()
            .entity(disabled)
            .get::<InteractionDisabled>()
            .is_some()
    );
    assert_matches!(app.world().entity(disabled).get::<Md3Disabled>(), Some(_));
    assert!(a11y_meta(&app, disabled).disabled);
    let values = observe_checkbox(&mut app, disabled);
    activate(&mut app, disabled);
    app.world_mut().trigger(ValueChange::<bool> {
        source: disabled,
        value: true,
        is_final: true,
    });
    app.update();
    click_pointer(&mut app, disabled);
    assert_eq!(
        checkbox_state(&app, disabled).value,
        Md3CheckboxValue::Unchecked
    );
    assert!(values.lock().expect("checkbox log").is_empty());
    assert_matches!(app.world().entity(disabled).get::<Checked>(), None);
}

// ---------------------------------------------------------------------------
// Switch
// ---------------------------------------------------------------------------

#[test]
fn switch_activate_and_native_value_paths() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false)
            .with_icons()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    // The painted track is the first child of the padded root box;
    // the outline sibling follows it (children: track, outline,
    // thumb, disc) and carries the border binding.
    let track = children_of(&app, switch)[0];
    let outline = children_of(&app, switch)[1];
    let toggles = observe_toggled(&mut app, switch);

    activate(&mut app, switch);
    assert!(switch_state(&app, switch).checked);
    assert!(switch_state(&app, switch).show_icons);
    assert_matches!(app.world().entity(switch).get::<Checked>(), Some(_));
    assert_matches!(app.world().entity(switch).get::<Md3Selected>(), Some(_));
    assert_eq!(a11y_meta(&app, switch).toggled, Some(Md3A11yToggled::True));
    // M3 switch on: primary track with no outline
    // (`toggles.rs:1313-1331,1471-1516`).
    assert_eq!(background_token(&app, track), Some(SemanticToken::Primary));
    assert_eq!(border_token(&app, outline), None);

    // Native `ValueChange<bool>` uses the payload, unlike the checkbox
    // (`toggles.rs:1574-1606`).
    app.world_mut().trigger(ValueChange::<bool> {
        source: switch,
        value: false,
        is_final: true,
    });
    app.update();
    assert!(!switch_state(&app, switch).checked);
    assert_matches!(app.world().entity(switch).get::<Checked>(), None);
    assert_eq!(
        background_token(&app, track),
        Some(SemanticToken::SurfaceContainerHighest)
    );
    assert_eq!(border_token(&app, outline), Some(SemanticToken::Outline));

    // Repeating the current value is not a change and emits nothing
    // (`toggles.rs:1589-1593`).
    app.world_mut().trigger(ValueChange::<bool> {
        source: switch,
        value: false,
        is_final: true,
    });
    app.update();
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true, false]);
}

/// Three-way bridge: an own write made before the `PostUpdate` sync turns a
/// stale native payload (still at the consensus) into a repaint-only no-op;
/// the same payload delivered again is a genuine native move and lands
/// exactly once. A programmatic own write follows into `Checked` silently.
#[test]
fn checkbox_three_way_own_write_and_stale_native_payload() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let values = observe_checkbox(&mut app, checkbox);

    // Own write lands before any frame sync: the consensus marker and the
    // `Checked` mirror still sit at the spawn projection `Some(false)`.
    let _ = app
        .world_mut()
        .get_mut::<Md3CheckboxState>(checkbox)
        .expect("checkbox state")
        .set_value(Md3CheckboxValue::Checked);
    // A stale payload at the consensus must not revert the own write.
    app.world_mut().trigger(ValueChange::<bool> {
        source: checkbox,
        value: false,
        is_final: true,
    });
    app.update();
    assert_eq!(
        checkbox_state(&app, checkbox).value,
        Md3CheckboxValue::Checked,
        "the stale native payload does not overwrite the own write"
    );
    assert_matches!(app.world().entity(checkbox).get::<Checked>(), Some(_));
    assert!(
        values.lock().expect("checkbox log").is_empty(),
        "a stale payload emits no `Md3CheckboxChanged`"
    );

    // Delivered again, the payload is a genuine native move (the consensus
    // adopted the own write) and lands exactly once.
    app.world_mut().trigger(ValueChange::<bool> {
        source: checkbox,
        value: false,
        is_final: true,
    });
    app.update();
    assert_eq!(
        checkbox_state(&app, checkbox).value,
        Md3CheckboxValue::Unchecked
    );
    assert_matches!(app.world().entity(checkbox).get::<Checked>(), None);
    assert_eq!(
        *values.lock().expect("checkbox log"),
        vec![Md3CheckboxValue::Unchecked],
        "the native move emits exactly one event"
    );

    // A programmatic own write follows into `Checked` silently.
    let _ = app
        .world_mut()
        .get_mut::<Md3CheckboxState>(checkbox)
        .expect("checkbox state")
        .set_value(Md3CheckboxValue::Checked);
    app.update();
    assert_matches!(app.world().entity(checkbox).get::<Checked>(), Some(_));
    assert_eq!(
        values.lock().expect("checkbox log").len(),
        1,
        "programmatic own writes stay event-free"
    );
}

/// Same three-way contract as the checkbox, on the switch's boolean value.
#[test]
fn switch_three_way_own_write_and_stale_native_payload() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let toggles = observe_toggled(&mut app, switch);

    let _ = app
        .world_mut()
        .get_mut::<Md3SwitchState>(switch)
        .expect("switch state")
        .set_checked(true);
    app.world_mut().trigger(ValueChange::<bool> {
        source: switch,
        value: false,
        is_final: true,
    });
    app.update();
    assert!(
        switch_state(&app, switch).checked,
        "the stale native payload does not overwrite the own write"
    );
    assert_matches!(app.world().entity(switch).get::<Checked>(), Some(_));
    assert!(
        toggles.lock().expect("toggle log").is_empty(),
        "a stale payload emits no `Md3Toggled`"
    );

    app.world_mut().trigger(ValueChange::<bool> {
        source: switch,
        value: false,
        is_final: true,
    });
    app.update();
    assert!(!switch_state(&app, switch).checked);
    assert_matches!(app.world().entity(switch).get::<Checked>(), None);
    assert_eq!(
        *toggles.lock().expect("toggle log"),
        vec![false],
        "the native move emits exactly one event"
    );

    let _ = app
        .world_mut()
        .get_mut::<Md3SwitchState>(switch)
        .expect("switch state")
        .set_checked(true);
    app.update();
    assert_matches!(app.world().entity(switch).get::<Checked>(), Some(_));
    assert_eq!(
        toggles.lock().expect("toggle log").len(),
        1,
        "programmatic own writes stay event-free"
    );
}

#[test]
#[allow(deprecated)]
fn switch_error_and_disabled_gates() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let error = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false)
            .error()
            .spawn(&mut commands, parent, &theme)
    };
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Error overrides the normal track, outline, and thumb roles
    // (`toggles.rs:1313-1326,1398-1402`). The painted track is the first
    // child of the padded root box; the thumb follows it.
    let error_track = children_of(&app, error)[0];
    let error_outline = children_of(&app, error)[1];
    assert_eq!(
        background_token(&app, error_track),
        Some(SemanticToken::Error)
    );
    assert_eq!(
        border_token(&app, error_outline),
        Some(SemanticToken::Error)
    );
    let thumb = children_of(&app, error)[2];
    assert_eq!(background_token(&app, thumb), Some(SemanticToken::Outline));

    activate(&mut app, error);
    assert!(switch_state(&app, error).checked);
    assert!(switch_state(&app, error).error, "the error flag persists");
    assert_eq!(
        background_token(&app, error_track),
        Some(SemanticToken::Error)
    );
    assert_eq!(
        border_token(&app, error_outline),
        Some(SemanticToken::Error)
    );
    assert_eq!(
        background_token(&app, thumb),
        Some(SemanticToken::OnPrimary)
    );

    assert!(
        app.world()
            .entity(disabled)
            .get::<InteractionDisabled>()
            .is_some()
    );
    assert_matches!(app.world().entity(disabled).get::<Md3Disabled>(), Some(_));
    let toggles = observe_toggled(&mut app, disabled);
    activate(&mut app, disabled);
    app.world_mut().trigger(ValueChange::<bool> {
        source: disabled,
        value: false,
        is_final: true,
    });
    app.update();
    click_pointer(&mut app, disabled);
    assert!(switch_state(&app, disabled).checked);
    assert!(toggles.lock().expect("toggle log").is_empty());
}

// ---------------------------------------------------------------------------
// Shared hover / press / drag state
// ---------------------------------------------------------------------------

#[test]
fn selection_hover_and_press_follow_the_state_layer_order() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Documents", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Archive", Md3ChipKind::Filter)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Hover: 0.08 state layer (`src/core/interaction.rs:50-68`); the backend
    // mirrors `PickingInteraction` into the core flags
    // (`sync.rs:126-164`).
    app.world_mut()
        .entity_mut(chip)
        .insert(PickingInteraction::Hovered);
    app.update();
    assert!(interaction(&app, chip).hovered);
    assert!(!interaction(&app, chip).pressed);
    assert!((interaction(&app, chip).state_layer_alpha() - 0.08).abs() < f32::EPSILON);

    // Pressed: 0.10 (pressed and focused share the same layer).
    app.world_mut()
        .entity_mut(chip)
        .insert(PickingInteraction::Pressed);
    app.update();
    assert!(interaction(&app, chip).pressed);
    assert!(interaction(&app, chip).hovered, "pressed implies hovered");
    assert!((interaction(&app, chip).state_layer_alpha() - 0.10).abs() < f32::EPSILON);

    // Dragged outranks pressed (0.16), but no crate system ever sets the flag;
    // it is only reachable by writing `Md3InteractionState` manually
    // (`Md3InteractionState::state_layer_alpha` in `core/interaction.rs`).
    app.world_mut()
        .get_mut::<Md3InteractionState>(chip)
        .expect("interaction state")
        .dragged = true;
    assert!((interaction(&app, chip).state_layer_alpha() - 0.16).abs() < f32::EPSILON);
    app.world_mut()
        .get_mut::<Md3InteractionState>(chip)
        .expect("interaction state")
        .dragged = false;

    // A disabled control suppresses hover and press entirely
    // (`sync.rs:144-149`); its layer stays at 0.0
    // (`src/core/interaction.rs:56-60`).
    app.world_mut()
        .entity_mut(disabled)
        .insert(PickingInteraction::Hovered);
    app.update();
    assert!(!interaction(&app, disabled).hovered);
    app.world_mut()
        .entity_mut(disabled)
        .insert(PickingInteraction::Pressed);
    app.update();
    assert!(!interaction(&app, disabled).pressed);
    assert_eq!(interaction(&app, disabled).state_layer_alpha(), 0.0);
}

#[test]
fn toggles_fade_the_hover_disc_over_50ms() {
    // Flutter's M3 toggleable overlay (`checkbox.dart` / `radio.dart` /
    // `switch.dart` > `overlayColor`): hovered unselected shows
    // `onSurface` at 8 %, hovered selected shows `primary` at 8 %,
    // fading in over 50 ms (`toggleable.dart` reactionHoverFade).
    // The disc is painted plain by the reaction system, sRGB-matched
    // over the scheme surface.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();

    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    let group = app
        .world_mut()
        .spawn((Md3RadioGroupState::new(2), Node::default()))
        .id();
    let radio = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0).spawn(&mut commands, group, &theme)
    };
    app.update();

    let settled_hover = srgb_matched_color(
        scheme.color(SemanticToken::OnSurface).with_alpha(0.08),
        scheme.surface,
        0.08,
    );
    // Disc children: checkbox (indicator, plate, disc), radio
    // (ring, disc), switch (track, outline, thumb, disc).
    for (entity, disc) in [
        (checkbox, children_of(&app, checkbox)[2]),
        (switch, children_of(&app, switch)[3]),
        (radio, children_of(&app, radio)[1]),
    ] {
        assert_eq!(
            disc_width(&app, disc),
            0.0,
            "unselected toggle disc is dismissed at rest"
        );
        app.world_mut()
            .entity_mut(entity)
            .insert(PickingInteraction::Hovered);
        app.update();
        assert!(interaction(&app, entity).hovered);
        assert_eq!(disc_width(&app, disc), 40.0, "hover disc at full radius");
        tick(&mut app, Duration::from_millis(25));
        let mid = disc_color(&app, disc);
        assert_ne!(mid, settled_hover, "hover fade midpoint is not settled yet");
        assert_ne!(mid, bevy::color::Color::NONE);
        tick(&mut app, Duration::from_millis(25));
        assert_disc_color_close(disc_color(&app, disc), settled_hover);

        app.world_mut()
            .entity_mut(entity)
            .insert(PickingInteraction::None);
        app.update();
        tick(&mut app, Duration::from_millis(50));
        assert_eq!(
            disc_width(&app, disc),
            0.0,
            "hover exit fades back out over 50 ms"
        );
    }

    // Activating flips the hover disc to `primary`.
    let settled_primary = srgb_matched_color(
        scheme.color(SemanticToken::Primary).with_alpha(0.08),
        scheme.surface,
        0.08,
    );
    activate(&mut app, checkbox);
    app.world_mut()
        .entity_mut(checkbox)
        .insert(PickingInteraction::Hovered);
    app.update();
    tick(&mut app, Duration::from_millis(60));
    assert_disc_color_close(
        disc_color(&app, children_of(&app, checkbox)[2]),
        settled_primary,
    );
    activate(&mut app, switch);
    app.world_mut()
        .entity_mut(switch)
        .insert(PickingInteraction::Hovered);
    app.update();
    tick(&mut app, Duration::from_millis(60));
    assert_disc_color_close(
        disc_color(&app, children_of(&app, switch)[3]),
        settled_primary,
    );
}

// ---------------------------------------------------------------------------
// Chips
// ---------------------------------------------------------------------------

#[test]
fn selection_list_tiles_toggle_from_the_row_and_keep_control_sides() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let checkbox_row = {
        let mut commands = app.world_mut().commands();
        Md3CheckboxListTile::new("Notifications")
            .subtitle("Push and email")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(
        app.world()
            .get::<Node>(checkbox_row)
            .expect("checkbox row")
            .min_height,
        Val::Px(72.0),
        "a two-line list tile is 72 dp tall"
    );
    let checkbox = descendants(&app, checkbox_row)
        .into_iter()
        .find(|entity| app.world().get::<Md3CheckboxState>(*entity).is_some())
        .expect("checkbox control");
    let checkbox_children = children_of(&app, checkbox_row);
    let trailing_slot = *checkbox_children.last().expect("trailing control slot");
    assert_eq!(
        children_of(&app, trailing_slot),
        vec![checkbox],
        "CheckboxListTile puts the control in the trailing slot"
    );
    assert_eq!(
        app.world()
            .get::<Node>(trailing_slot)
            .expect("slot node")
            .width,
        Val::Px(40.0),
        "ListTile reserves its 40 dp minLeadingWidth slot for a checkbox"
    );
    click_pointer(&mut app, checkbox_row);
    assert_eq!(
        checkbox_state(&app, checkbox).value,
        Md3CheckboxValue::Checked
    );

    let switch_row = {
        let mut commands = app.world_mut().commands();
        Md3SwitchListTile::new("Wi-Fi").spawn(&mut commands, parent, &theme)
    };
    app.update();
    let switch = descendants(&app, switch_row)
        .into_iter()
        .find(|entity| app.world().get::<Md3SwitchState>(*entity).is_some())
        .expect("switch control");
    click_pointer(&mut app, switch_row);
    assert!(switch_state(&app, switch).checked);

    // RadioListTiles form one group and lead their text by default.
    let group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(2)))
        .id();
    let first = {
        let mut commands = app.world_mut().commands();
        Md3RadioListTile::new("Standard", 0, group).spawn(&mut commands, parent, &theme)
    };
    let second = {
        let mut commands = app.world_mut().commands();
        Md3RadioListTile::new("Express", 1, group).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let first_radio = descendants(&app, first)
        .into_iter()
        .find(|entity| app.world().get::<Md3RadioButtonState>(*entity).is_some())
        .expect("radio control");
    let leading_slot = children_of(&app, first)[0];
    assert_eq!(
        children_of(&app, leading_slot),
        vec![first_radio],
        "RadioListTile puts the control in the leading slot"
    );
    assert_eq!(
        app.world()
            .get::<Node>(leading_slot)
            .expect("slot node")
            .width,
        Val::Px(40.0),
        "RadioListTile reserves its 40 dp minLeadingWidth slot"
    );
    click_pointer(&mut app, first);
    assert_eq!(radio_state(&app, group).selected_index, Some(0));
    click_pointer(&mut app, second);
    assert_eq!(radio_state(&app, group).selected_index, Some(1));
    assert_matches!(app.world().entity(first_radio).get::<Checked>(), None);
}

#[test]
fn switch_outline_width_overrides_the_track_border() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let default = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    let custom = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false)
            .outline_width(1.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // The outline paints on its own sibling over the track fill
    // (children: track, outline, thumb, disc); the fill node takes
    // no border width.
    let default_track = children_of(&app, default)[1];
    let custom_track = children_of(&app, custom)[1];
    assert_eq!(
        app.world()
            .get::<Node>(children_of(&app, default)[0])
            .expect("default fill")
            .border,
        bevy::ui::UiRect::ZERO,
        "the track fill node takes no border width"
    );
    assert_eq!(
        app.world()
            .get::<Node>(default_track)
            .expect("default track")
            .border,
        bevy::ui::UiRect::all(Val::Px(2.0)),
        "the M3 switch outline is 2 dp by default"
    );
    assert_eq!(
        app.world()
            .get::<Node>(custom_track)
            .expect("custom track")
            .border,
        bevy::ui::UiRect::all(Val::Px(1.0)),
        "Switch.trackOutlineWidth overrides the border width"
    );
}

use super::common::press_key_chord;

/// Keyboard Space on a focused checkbox toggles it exactly once per press
/// through the full plugin stack (`ButtonPlugin` + MD3 activation mirror):
/// one `Md3CheckboxChanged` per press, never a double-toggle.
#[test]
fn keyboard_space_toggles_checkbox_once_with_full_plugins() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let values = observe_checkbox(&mut app, checkbox);

    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocus>()
        .set(checkbox, bevy::input_focus::FocusCause::Navigated);
    app.init_resource::<bevy::input::ButtonInput<bevy::input::keyboard::KeyCode>>();

    press_key_chord(&mut app, bevy::input::keyboard::KeyCode::Space, false);
    assert_eq!(
        checkbox_state(&app, checkbox).value,
        Md3CheckboxValue::Checked,
        "one Space press checks the box exactly once"
    );
    assert_eq!(
        *values.lock().expect("checkbox log"),
        vec![Md3CheckboxValue::Checked],
        "exactly one change event per Space press"
    );
    assert_eq!(
        a11y_meta(&app, checkbox).toggled,
        Some(Md3A11yToggled::True)
    );

    press_key_chord(&mut app, bevy::input::keyboard::KeyCode::Space, false);
    assert_eq!(
        checkbox_state(&app, checkbox).value,
        Md3CheckboxValue::Unchecked,
        "a second Space press unchecks exactly once"
    );
    assert_eq!(
        *values.lock().expect("checkbox log"),
        vec![Md3CheckboxValue::Checked, Md3CheckboxValue::Unchecked]
    );
}

/// Disabled toggles are not tab stops — at spawn, and a runtime disable
/// removes the stop (and lands the disabled interaction gate).
#[test]
fn disabled_toggle_not_tab_reachable() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let disabled_checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    let disabled_switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    let enabled_checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    let enabled_switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let has_tab_stop = |app: &App, entity: Entity| {
        app.world()
            .get::<bevy::input_focus::tab_navigation::TabIndex>(entity)
            .is_some()
    };
    assert!(
        !has_tab_stop(&app, disabled_checkbox),
        "disabled checkbox spawn has no tab stop"
    );
    assert!(
        !has_tab_stop(&app, disabled_switch),
        "disabled switch spawn has no tab stop"
    );
    assert!(has_tab_stop(&app, enabled_checkbox));
    assert!(has_tab_stop(&app, enabled_switch));

    // Runtime disable removes the stop and installs the disabled gate.
    app.world_mut()
        .get_mut::<Md3CheckboxState>(enabled_checkbox)
        .expect("checkbox state")
        .disabled = true;
    app.world_mut()
        .get_mut::<Md3SwitchState>(enabled_switch)
        .expect("switch state")
        .disabled = true;
    app.update();
    assert!(
        !has_tab_stop(&app, enabled_checkbox),
        "a runtime-disabled checkbox leaves the tab ring"
    );
    assert!(
        !has_tab_stop(&app, enabled_switch),
        "a runtime-disabled switch leaves the tab ring"
    );
    assert!(
        app.world()
            .entity(enabled_checkbox)
            .get::<InteractionDisabled>()
            .is_some()
    );
    assert!(
        app.world()
            .entity(enabled_switch)
            .get::<InteractionDisabled>()
            .is_some()
    );
}

/// Writing `Md3SwitchState.checked` directly (no activation) repaints the
/// visuals and mirrors: native `Checked`, `Md3Selected`, a11y toggled
/// state, interaction flag, and the checked track color — and back.
#[test]
fn programmatic_switch_mutation_repaints_visuals() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    // The painted track is the first child of the padded root box.
    let track = children_of(&app, switch)[0];
    assert!(!switch_state(&app, switch).checked);
    assert_eq!(
        background_token(&app, track),
        Some(SemanticToken::SurfaceContainerHighest)
    );

    app.world_mut()
        .get_mut::<Md3SwitchState>(switch)
        .expect("switch state")
        .checked = true;
    app.update();

    assert!(switch_state(&app, switch).checked);
    assert_matches!(app.world().entity(switch).get::<Checked>(), Some(_));
    assert_matches!(app.world().entity(switch).get::<Md3Selected>(), Some(_));
    assert_eq!(a11y_meta(&app, switch).toggled, Some(Md3A11yToggled::True));
    assert!(interaction(&app, switch).selected);
    assert_eq!(
        background_token(&app, track),
        Some(SemanticToken::Primary),
        "the checked track repaints without an activation"
    );

    app.world_mut()
        .get_mut::<Md3SwitchState>(switch)
        .expect("switch state")
        .checked = false;
    app.update();
    assert_matches!(app.world().entity(switch).get::<Checked>(), None);
    assert_matches!(app.world().entity(switch).get::<Md3Selected>(), None);
    assert_eq!(a11y_meta(&app, switch).toggled, Some(Md3A11yToggled::False));
    assert!(!interaction(&app, switch).selected);
    assert_eq!(
        background_token(&app, track),
        Some(SemanticToken::SurfaceContainerHighest)
    );
}

/// Smoke: `md_checkbox` and `md_switch` spawn their root state with the
/// requested initial value.
#[test]
fn md_toggle_wrappers_spawn_root_state() {
    use bevy_ui_material::components::selection::{md_checkbox, md_switch};

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        md_checkbox(&mut commands, parent, &theme, Md3CheckboxValue::Checked)
    };
    let switch = {
        let mut commands = app.world_mut().commands();
        md_switch(&mut commands, parent, &theme, true)
    };
    app.update();

    assert_eq!(
        checkbox_state(&app, checkbox).value,
        Md3CheckboxValue::Checked,
        "md_checkbox carries the requested value"
    );
    assert!(
        switch_state(&app, switch).checked,
        "md_switch carries the requested checked flag"
    );
}

/// Regression (Bug 1): a switch disabled mid-drag must not commit on
/// release. The drag follows the thumb while enabled; flipping
/// `Md3SwitchState::disabled` before `PointerDragEnd` (the marker only
/// propagates in `PostUpdate`) must leave the value untouched and emit no
/// `Md3Toggled`.
#[test]
fn switch_drag_end_does_not_commit_when_disabled_mid_drag() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let toggled = observe_toggled(&mut app, switch);

    // Drag the full 20 dp travel: progress reaches 1.0 (would commit on).
    app.world_mut().trigger(PointerDrag {
        entity: switch,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(20.0, 0.0),
        delta: Vec2::new(20.0, 0.0),
    });
    app.update();
    assert!(
        !switch_state(&app, switch).checked,
        "the drag itself never commits before release"
    );

    // Disable mid-gesture, then release.
    app.world_mut()
        .get_mut::<Md3SwitchState>(switch)
        .expect("switch state")
        .disabled = true;
    app.world_mut().trigger(PointerDragEnd {
        entity: switch,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(20.0, 0.0),
    });
    app.update();

    assert!(
        !switch_state(&app, switch).checked,
        "a release after disabling mid-drag commits nothing"
    );
    assert!(
        toggled.lock().expect("toggle log").is_empty(),
        "no Md3Toggled fires for the refused commit"
    );
}

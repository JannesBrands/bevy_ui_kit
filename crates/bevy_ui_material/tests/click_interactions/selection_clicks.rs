use super::common::{activate, current_theme, root, test_app};

use super::{click_pointer, observe_selection, observe_toggled};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use std::sync::{Arc, Mutex};

use bevy::prelude::Node;

use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3CheckboxState, Md3Chip, Md3ChipKind, Md3ChipState, Md3RadioButton,
    Md3RadioGroupState, Md3Switch, Md3SwitchState,
};

use bevy_ui_material::core::events::{Md3CheckboxChanged, Md3CheckboxValue};

use bevy_ui_material::core::states::{Md3Disabled, Md3Selected};

/// Observes `Md3CheckboxChanged` and records the tri-state values.
fn observe_checkbox(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<Md3CheckboxValue>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3CheckboxChanged>| {
            sink.lock().expect("checkbox log").push(event.state);
        });
    events
}

#[test]
fn checkbox_tri_state_click_cycle() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let values = observe_checkbox(&mut app, checkbox);

    activate(&mut app, checkbox);
    assert_eq!(
        *values.lock().expect("checkbox log"),
        vec![Md3CheckboxValue::Checked]
    );
    assert!(
        app.world()
            .entity(checkbox)
            .get::<Md3CheckboxState>()
            .expect("checkbox state")
            .is_checked()
    );
    assert!(app.world().entity(checkbox).get::<Md3Selected>().is_some());

    activate(&mut app, checkbox);
    assert_eq!(
        values.lock().expect("checkbox log").last().copied(),
        Some(Md3CheckboxValue::Unchecked)
    );
    assert!(app.world().entity(checkbox).get::<Md3Selected>().is_none());

    activate(&mut app, checkbox);
    assert_eq!(
        values.lock().expect("checkbox log").last().copied(),
        Some(Md3CheckboxValue::Checked)
    );
}

#[test]
fn indeterminate_and_disabled_checkbox_activation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let indeterminate = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::indeterminate().spawn(&mut commands, parent, &theme)
    };
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let indeterminate_events = observe_checkbox(&mut app, indeterminate);
    activate(&mut app, indeterminate);
    assert_eq!(
        *indeterminate_events.lock().expect("checkbox log"),
        vec![Md3CheckboxValue::Unchecked]
    );
    assert_eq!(
        app.world()
            .entity(indeterminate)
            .get::<Md3CheckboxState>()
            .expect("checkbox state")
            .value,
        Md3CheckboxValue::Unchecked
    );

    // Both the semantic activation and the pointer path are gated.
    let disabled_events = observe_checkbox(&mut app, disabled);
    activate(&mut app, disabled);
    click_pointer(&mut app, disabled);
    assert!(disabled_events.lock().expect("checkbox log").is_empty());
    assert_eq!(
        app.world()
            .entity(disabled)
            .get::<Md3CheckboxState>()
            .expect("checkbox state")
            .value,
        Md3CheckboxValue::Unchecked
    );
    assert!(app.world().entity(disabled).get::<Md3Disabled>().is_some());
}

#[test]
fn radio_group_clicks_are_exclusive() {
    let mut app = test_app();
    let theme = current_theme(&app);
    let group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(3)))
        .id();

    let mut options = Vec::new();
    for index in 0..3 {
        let option = {
            let mut commands = app.world_mut().commands();
            Md3RadioButton::new(index)
                .label(format!("Option {index}"))
                .spawn(&mut commands, group, &theme)
        };
        options.push(option);
    }
    app.update();

    let selections = observe_selection(&mut app, group);

    activate(&mut app, options[1]);
    assert_eq!(
        app.world()
            .entity(group)
            .get::<Md3RadioGroupState>()
            .expect("radio group")
            .selected_index,
        Some(1)
    );

    activate(&mut app, options[2]);
    let state = app
        .world()
        .entity(group)
        .get::<Md3RadioGroupState>()
        .expect("radio group");
    assert_eq!(state.selected_index, Some(2));
    assert_eq!(
        (0..3).filter(|index| state.is_selected(*index)).count(),
        1,
        "exactly one option stays active"
    );
    assert!(!state.is_selected(0));
    assert_eq!(*selections.lock().expect("selection log"), vec![1, 2]);

    // Selecting the already active option is a no-op.
    activate(&mut app, options[2]);
    assert_eq!(selections.lock().expect("selection log").len(), 2);
}

#[test]
fn disabled_radio_group_and_option_ignore_clicks() {
    let mut app = test_app();
    let theme = current_theme(&app);

    let disabled_group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(2).with_disabled()))
        .id();
    let group_option = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1).spawn(&mut commands, disabled_group, &theme)
    };

    let enabled_group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(2)))
        .id();
    let disabled_option = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(1)
            .disabled()
            .spawn(&mut commands, enabled_group, &theme)
    };
    app.update();

    let group_selections = observe_selection(&mut app, disabled_group);
    activate(&mut app, group_option);
    assert_eq!(
        app.world()
            .entity(disabled_group)
            .get::<Md3RadioGroupState>()
            .expect("radio group")
            .selected_index,
        None
    );
    assert!(group_selections.lock().expect("selection log").is_empty());

    let option_selections = observe_selection(&mut app, enabled_group);
    click_pointer(&mut app, disabled_option);
    assert_eq!(
        app.world()
            .entity(enabled_group)
            .get::<Md3RadioGroupState>()
            .expect("radio group")
            .selected_index,
        None
    );
    assert!(option_selections.lock().expect("selection log").is_empty());
}

#[test]
fn switch_toggles_and_emits_value_changes() {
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
    let toggles = observe_toggled(&mut app, switch);

    click_pointer(&mut app, switch);
    assert!(
        app.world()
            .entity(switch)
            .get::<Md3SwitchState>()
            .expect("switch state")
            .checked
    );
    assert!(app.world().entity(switch).get::<Md3Selected>().is_some());
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true]);

    click_pointer(&mut app, switch);
    assert!(
        !app.world()
            .entity(switch)
            .get::<Md3SwitchState>()
            .expect("switch state")
            .checked
    );
    assert!(app.world().entity(switch).get::<Md3Selected>().is_none());
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true, false]);
}

#[test]
fn disabled_switch_ignores_clicks() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let toggles = observe_toggled(&mut app, switch);

    activate(&mut app, switch);
    click_pointer(&mut app, switch);

    assert!(app.world().entity(switch).get::<Md3Disabled>().is_some());
    assert!(
        app.world()
            .entity(switch)
            .get::<Md3SwitchState>()
            .expect("switch state")
            .checked
    );
    assert!(toggles.lock().expect("toggle log").is_empty());
}

#[test]
fn filter_chip_toggles_selection() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Documents", Md3ChipKind::Filter)
            .checkmark()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let toggles = observe_toggled(&mut app, chip);

    click_pointer(&mut app, chip);
    assert!(
        app.world()
            .entity(chip)
            .get::<Md3ChipState>()
            .expect("chip state")
            .selected
    );
    assert!(app.world().entity(chip).get::<Md3Selected>().is_some());
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true]);

    click_pointer(&mut app, chip);
    assert!(
        !app.world()
            .entity(chip)
            .get::<Md3ChipState>()
            .expect("chip state")
            .selected
    );
    assert!(app.world().entity(chip).get::<Md3Selected>().is_none());
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true, false]);
}

#[test]
fn input_chip_toggles_on_click_and_keeps_dismiss_affordance() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .selected(true)
            .trailing_remove()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let state = app
        .world()
        .entity(chip)
        .get::<Md3ChipState>()
        .expect("chip state");
    assert_eq!(state.kind, Md3ChipKind::Input);
    assert!(state.selected);
    assert!(state.trailing_remove);

    // WP-5/Z-11: input chips toggle on tap like filter chips (Flutter
    // `RawChip` reports `onSelected(!selected)`, `chip.dart:1128`; the
    // trailing remove affordance stays a separate `Md3ChipDeleted` path).
    let toggles = observe_toggled(&mut app, chip);
    click_pointer(&mut app, chip);
    assert!(
        !app.world()
            .entity(chip)
            .get::<Md3ChipState>()
            .expect("chip state")
            .selected
    );
    assert_eq!(*toggles.lock().expect("toggle log"), vec![false]);
}

#[test]
fn disabled_filter_chip_ignores_clicks() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Archive", Md3ChipKind::Filter)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let toggles = observe_toggled(&mut app, chip);

    click_pointer(&mut app, chip);
    assert!(app.world().entity(chip).get::<Md3Disabled>().is_some());
    assert!(
        !app.world()
            .entity(chip)
            .get::<Md3ChipState>()
            .expect("chip state")
            .selected
    );
    assert!(toggles.lock().expect("toggle log").is_empty());
}

//! md-inputs WP-1 acceptance tests (`plans/md-inputs.md` WP-1).

use super::common::{
    a11y_meta, checkbox_state, children_of, current_theme, interaction, root, test_app,
};

use bevy::app::App;
use bevy::prelude::Node;

use bevy_ui_material::ValueChange;
use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3RadioButton, Md3RadioGroupState, Md3Switch,
};
use bevy_ui_material::core::events::Md3CheckboxValue;

/// WP-1/C1: a tristate checkbox cycles on the native `ValueChange<bool>`
/// trigger (Flutter `toggleable.dart:242-255`, `null -> false -> true ->
/// null`); a stale redelivery at the consensus does not advance twice.
#[test]
fn tristate_checkbox_cycles_on_native_value_change() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let tri = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::indeterminate().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let send = |app: &mut App, value: bool| {
        app.world_mut().trigger(ValueChange::<bool> {
            source: tri,
            value,
            is_final: true,
        });
        app.update();
    };
    send(&mut app, true);
    assert_eq!(
        checkbox_state(&app, tri).value,
        Md3CheckboxValue::Unchecked,
        "null -> false on first native activation"
    );
    send(&mut app, true);
    assert_eq!(
        checkbox_state(&app, tri).value,
        Md3CheckboxValue::Checked,
        "false -> true on second native activation"
    );
    send(&mut app, false);
    assert_eq!(
        checkbox_state(&app, tri).value,
        Md3CheckboxValue::Indeterminate,
        "true -> null on third native activation"
    );
    send(&mut app, false);
    assert_eq!(
        checkbox_state(&app, tri).value,
        Md3CheckboxValue::Indeterminate,
        "stale payload at consensus must not double-advance"
    );
}

/// WP-1/R2: flipping `group.disabled` propagates to buttons (a11y,
/// interaction, tab stop) through the group sync.
#[test]
fn radio_group_disabled_propagates_to_buttons() {
    let mut app = test_app();
    let theme = current_theme(&app);
    let group = app
        .world_mut()
        .spawn((Node::default(), Md3RadioGroupState::new(2)))
        .id();
    let option = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .group(group)
            .spawn(&mut commands, group, &theme)
    };
    app.update();
    assert!(
        app.world()
            .entity(option)
            .get::<bevy::input_focus::tab_navigation::TabIndex>()
            .is_some(),
        "enabled option starts as the roving tab stop"
    );
    app.world_mut()
        .get_mut::<Md3RadioGroupState>(group)
        .expect("group state")
        .disabled = true;
    app.update();
    assert!(
        a11y_meta(&app, option).disabled,
        "a11y follows group disabled"
    );
    assert!(interaction(&app, option).disabled);
    assert!(
        app.world()
            .entity(option)
            .get::<bevy::input_focus::tab_navigation::TabIndex>()
            .is_none(),
        "disabled group removes the tab stop"
    );
}

/// WP-1/S4: a disabled+selected switch paints a transparent outline
/// (Flutter `switch.dart:2254-2259`, selected wins over disabled).
#[test]
fn disabled_selected_switch_outline_is_transparent() {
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
    let track = children_of(&app, switch)[0];
    let border = app
        .world()
        .entity(track)
        .get::<bevy::ui::BorderColor>()
        .expect("track border");
    assert_eq!(
        border.top,
        bevy::color::Color::NONE,
        "selected disabled switch outline is transparent"
    );
}

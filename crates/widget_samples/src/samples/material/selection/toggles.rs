//! Selection toggle samples (MD3-S01 through MD3-S07).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3CheckboxListTile, Md3CheckboxValue, Md3Chip, Md3ChipDeleted, Md3ChipKind,
    Md3ListTileControlAffinity, Md3RadioButton, Md3RadioDeselected, Md3RadioGroupState,
    Md3RadioListTile, Md3Switch, Md3SwitchListTile,
};
use bevy_ui_material::core::events::{
    Activate, Md3CheckboxChanged, Md3SelectionChanged, Md3Toggled,
};

use super::helpers;
use crate::runtime::SampleContext;

/// MD3-S01: checkbox states, error/disabled styling, and live tri-state
/// toggling through `Md3CheckboxChanged`.
pub(super) fn spawn_checkbox(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Checkbox",
        "Checked, unchecked, indeterminate, error, and disabled checkboxes with live click and keyboard toggling.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click a checkbox or press Tab then Space to toggle it.",
    );
    let theme = cx.md3_theme;

    let states = helpers::section(cx, page, "State matrix");
    let row = helpers::row(cx, states);
    for (label, checkbox) in [
        ("Checked", Md3Checkbox::checked()),
        ("Unchecked", Md3Checkbox::new()),
        ("Indeterminate", Md3Checkbox::indeterminate()),
        ("Error checked", Md3Checkbox::checked().error()),
        ("Error empty", Md3Checkbox::new().error()),
        ("Disabled checked", Md3Checkbox::checked().disabled()),
        ("Disabled unchecked", Md3Checkbox::new().disabled()),
    ] {
        let _ = checkbox.label(label).spawn(cx.commands, row, theme);
    }

    let interactive = helpers::section(cx, page, "Interactive");
    let row = helpers::row(cx, interactive);
    let remember = Md3Checkbox::checked()
        .label("Remember me")
        .spawn(cx.commands, row, theme);
    cx.commands.entity(remember).observe(
        move |event: On<Md3CheckboxChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Remember me: {:?}", event.state),
            );
        },
    );
    let select_all = Md3Checkbox::indeterminate()
        .tristate(true)
        .label("Select all (tri-state)")
        .spawn(cx.commands, row, theme);
    cx.commands.entity(select_all).observe(
        move |event: On<Md3CheckboxChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, format!("Select all: {:?}", event.state));
        },
    );
    helpers::caption(
        cx,
        interactive,
        "Use the tri-state box to cycle indeterminate, unchecked, and checked.",
    );
}

/// MD3-S02: checkbox list tiles with leading/trailing affinity, subtitle,
/// tristate, and disabled rows.
pub(super) fn spawn_checkbox_list_tile(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3CheckboxListTile",
        "Full-row checkbox list tiles with leading and trailing control affinity, subtitles, tristate cycling, and disabled rows.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click any row title or checkbox to toggle its value.",
    );
    let _ = cx.commands.add_observer(
        move |event: On<Md3CheckboxChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Checkbox tile value: {:?}", event.state),
            );
        },
    );
    let theme = cx.md3_theme;
    let section = helpers::section(cx, page, "List tiles");
    let list = helpers::column(cx, section);

    let _ = Md3CheckboxListTile::new("Leading checkbox")
        .subtitle("Control affinity: leading")
        .value(Md3CheckboxValue::Checked)
        .control_affinity(Md3ListTileControlAffinity::Leading)
        .secondary_icon("star")
        .spawn(cx.commands, list, theme);
    let _ = Md3CheckboxListTile::new("Trailing checkbox")
        .subtitle("Control affinity: trailing")
        .value(Md3CheckboxValue::Unchecked)
        .control_affinity(Md3ListTileControlAffinity::Trailing)
        .spawn(cx.commands, list, theme);
    let _ = Md3CheckboxListTile::new("Tristate checkbox")
        .subtitle("Cycles indeterminate, unchecked, and checked")
        .value(Md3CheckboxValue::Indeterminate)
        .tristate(true)
        .spawn(cx.commands, list, theme);
    let _ = Md3CheckboxListTile::new("Disabled checkbox")
        .subtitle("Row ignores pointer and keyboard interaction")
        .value(Md3CheckboxValue::Checked)
        .disabled()
        .spawn(cx.commands, list, theme);
    helpers::caption(
        cx,
        section,
        "The label, subtitle, and control share one interactive row.",
    );
}

/// MD3-S03: standalone radio buttons sharing group state, including a
/// toggleable group and a disabled group.
pub(super) fn spawn_radio_group(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3RadioButton + Group",
        "Radio options bound to a shared Md3RadioGroupState, with toggleable and disabled group variants.",
    );
    let status = helpers::status(
        cx,
        page,
        "Pick an option in a group to update the selection readout.",
    );
    let theme = cx.md3_theme;
    let section = helpers::section(cx, page, "Radio groups");
    let row = helpers::row(cx, section);

    let enabled_cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, enabled_cell, "Enabled group");
    let group = helpers::column(cx, enabled_cell);
    let mut group_state = Md3RadioGroupState::new(3);
    let _ = group_state.select(0);
    cx.commands.entity(group).insert(group_state);
    for (index, label) in ["Option A", "Option B", "Option C"].into_iter().enumerate() {
        let _ = Md3RadioButton::new(index)
            .group(group)
            .selected(index == 0)
            .label(label)
            .spawn(cx.commands, group, theme);
    }
    cx.commands.entity(group).observe(
        move |event: On<Md3SelectionChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Enabled group selected option index {}", event.index),
            );
        },
    );

    let toggle_cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, toggle_cell, "Toggleable group");
    let toggle_group = helpers::column(cx, toggle_cell);
    let mut toggle_state = Md3RadioGroupState::new(2).with_toggleable();
    let _ = toggle_state.select(1);
    cx.commands.entity(toggle_group).insert(toggle_state);
    for (index, label) in ["Daily", "Weekly"].into_iter().enumerate() {
        let _ = Md3RadioButton::new(index)
            .group(toggle_group)
            .toggleable(true)
            .selected(index == 1)
            .label(label)
            .spawn(cx.commands, toggle_group, theme);
    }
    cx.commands.entity(toggle_group).observe(
        move |event: On<Md3SelectionChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Schedule selected option index {}", event.index),
            );
        },
    );
    cx.commands.entity(toggle_group).observe(
        move |event: On<Md3RadioDeselected>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Schedule cleared option index {}", event.index),
            );
        },
    );

    let disabled_cell = helpers::cell(cx, row, 30.0);
    helpers::caption(cx, disabled_cell, "Disabled group");
    let disabled_group = helpers::column(cx, disabled_cell);
    let mut disabled_state = Md3RadioGroupState::new(2);
    let _ = disabled_state.select(0);
    cx.commands
        .entity(disabled_group)
        .insert(disabled_state.with_disabled());
    for (index, label) in ["Locked A", "Locked B"].into_iter().enumerate() {
        let _ = Md3RadioButton::new(index)
            .group(disabled_group)
            .selected(index == 0)
            .disabled()
            .label(label)
            .spawn(cx.commands, disabled_group, theme);
    }
}

/// MD3-S04: radio list tiles sharing one radio group, with leading/trailing
/// affinity and a disabled row.
pub(super) fn spawn_radio_list_tile(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3RadioListTile",
        "Full-row radio list tiles sharing one group, with leading and trailing control placement and a disabled option.",
    );
    let status = helpers::status(cx, page, "Click any radio row to move the group selection.");
    let theme = cx.md3_theme;
    let section = helpers::section(cx, page, "Radio list tiles");
    let group = helpers::column(cx, section);
    let mut state = Md3RadioGroupState::new(4);
    let _ = state.select(0);
    cx.commands.entity(group).insert(state);

    let _ = Md3RadioListTile::new("Leading radio", 0, group)
        .subtitle("Control affinity: leading")
        .selected(true)
        .control_affinity(Md3ListTileControlAffinity::Leading)
        .spawn(cx.commands, group, theme);
    let _ = Md3RadioListTile::new("Trailing radio", 1, group)
        .subtitle("Control affinity: trailing")
        .control_affinity(Md3ListTileControlAffinity::Trailing)
        .spawn(cx.commands, group, theme);
    let _ = Md3RadioListTile::new("Option C", 2, group)
        .subtitle("Platform default placement")
        .spawn(cx.commands, group, theme);
    let _ = Md3RadioListTile::new("Disabled radio", 3, group)
        .subtitle("Row ignores pointer and keyboard interaction")
        .disabled()
        .spawn(cx.commands, group, theme);
    cx.commands.entity(group).observe(
        move |event: On<Md3SelectionChanged>, mut texts: Query<&mut Text>| {
            let label = match event.index {
                0 => "Leading radio",
                1 => "Trailing radio",
                2 => "Option C",
                _ => "Disabled radio",
            };
            helpers::update_status(
                &mut texts,
                status,
                format!("Selected \"{label}\" (index {})", event.index),
            );
        },
    );
}

/// MD3-S05: on/off, icon, error, and disabled switches with click, keyboard,
/// and drag toggling.
pub(super) fn spawn_switch(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Switch",
        "On, off, icon-bearing, error, and disabled switches with immediate click, keyboard, and drag toggling.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click a switch or drag its thumb past the midpoint to toggle it.",
    );
    let theme = cx.md3_theme;
    let section = helpers::section(cx, page, "Switches");
    let row = helpers::row(cx, section);
    for (label, switch) in [
        ("Wi-Fi", Md3Switch::new(true)),
        ("Bluetooth", Md3Switch::new(false)),
        ("NFC on", Md3Switch::new(true).with_icons()),
        ("NFC off", Md3Switch::new(false).with_icons()),
        ("Error", Md3Switch::new(true).error()),
    ] {
        let entity = switch.label(label).spawn(cx.commands, row, theme);
        cx.commands.entity(entity).observe(
            move |event: On<Md3Toggled>, mut texts: Query<&mut Text>| {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("{label}: {}", if event.selected { "on" } else { "off" }),
                );
            },
        );
    }
    let _ = Md3Switch::new(true)
        .disabled()
        .label("Disabled on")
        .spawn(cx.commands, row, theme);
    let _ = Md3Switch::new(false)
        .disabled()
        .label("Disabled off")
        .spawn(cx.commands, row, theme);
    helpers::caption(
        cx,
        section,
        "Disabled switches keep their initial values and ignore input.",
    );
}

/// MD3-S06: switch list tiles with leading/trailing affinity, icons, and
/// disabled rows.
pub(super) fn spawn_switch_list_tile(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3SwitchListTile",
        "Settings-style switch list tiles with leading and trailing controls, thumb icons, subtitles, and disabled rows.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click any settings row or its switch to toggle it.",
    );
    let _ = cx
        .commands
        .add_observer(move |event: On<Md3Toggled>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Switch tile: {}", if event.selected { "on" } else { "off" }),
            );
        });
    let theme = cx.md3_theme;
    let section = helpers::section(cx, page, "Switch list tiles");
    let list = helpers::column(cx, section);

    let _ = Md3SwitchListTile::new("Leading switch")
        .subtitle("Control affinity: leading")
        .checked(true)
        .show_icons()
        .control_affinity(Md3ListTileControlAffinity::Leading)
        .spawn(cx.commands, list, theme);
    let _ = Md3SwitchListTile::new("Trailing switch")
        .subtitle("Control affinity: trailing")
        .checked(false)
        .control_affinity(Md3ListTileControlAffinity::Trailing)
        .spawn(cx.commands, list, theme);
    let _ = Md3SwitchListTile::new("Disabled switch on")
        .subtitle("Row ignores pointer and keyboard interaction")
        .checked(true)
        .disabled()
        .spawn(cx.commands, list, theme);
    let _ = Md3SwitchListTile::new("Disabled switch off")
        .subtitle("Row ignores pointer and keyboard interaction")
        .checked(false)
        .disabled()
        .spawn(cx.commands, list, theme);
}

/// MD3-S07: every chip kind plus selection, deletion, elevation, and disabled
/// states with live events.
pub(super) fn spawn_chip(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Chip",
        "Assist, filter, choice, input, suggestion, and plain chips with selection toggling, removal, elevation, and disabled states.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click a filter or choice chip to toggle it, or remove the input chip.",
    );
    let theme = cx.md3_theme;
    let kinds = helpers::section(cx, page, "Chip kinds");
    let row = helpers::row(cx, kinds);

    let assist = Md3Chip::new("Add", Md3ChipKind::Assist)
        .leading_icon("add")
        .spawn(cx.commands, row, theme);
    cx.commands
        .entity(assist)
        .observe(move |_: On<Activate>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, "Assist chip activated");
        });

    let filter = Md3Chip::new("Docs", Md3ChipKind::Filter)
        .selected(true)
        .checkmark()
        .spawn(cx.commands, row, theme);
    cx.commands.entity(filter).observe(
        move |event: On<Md3Toggled>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Filter \"Docs\": {}",
                    if event.selected {
                        "selected"
                    } else {
                        "unselected"
                    }
                ),
            );
        },
    );

    let choice = Md3Chip::new("Choice", Md3ChipKind::Choice).spawn(cx.commands, row, theme);
    cx.commands.entity(choice).observe(
        move |event: On<Md3Toggled>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Choice chip: {}",
                    if event.selected {
                        "selected"
                    } else {
                        "unselected"
                    }
                ),
            );
        },
    );

    let input = Md3Chip::new("Ada", Md3ChipKind::Input)
        .avatar()
        .trailing_remove()
        .spawn(cx.commands, row, theme);
    cx.commands.entity(input).observe(
        move |deleted: On<Md3ChipDeleted>, mut commands: Commands, mut texts: Query<&mut Text>| {
            commands.entity(deleted.entity).despawn();
            helpers::update_status(&mut texts, status, "Input chip \"Ada\" deleted");
        },
    );
    let _ = Md3Chip::new("Suggested", Md3ChipKind::Suggestion).spawn(cx.commands, row, theme);
    let _ = Md3Chip::new("Plain", Md3ChipKind::Plain).spawn(cx.commands, row, theme);

    let variants = helpers::section(cx, page, "Variants");
    let row = helpers::row(cx, variants);
    let _ = Md3Chip::new("Elevated", Md3ChipKind::Assist)
        .elevated()
        .leading_icon("star")
        .spawn(cx.commands, row, theme);
    let _ = Md3Chip::new("Person", Md3ChipKind::Input)
        .leading_icon("person")
        .spawn(cx.commands, row, theme);
    let _ = Md3Chip::new("Selected filter", Md3ChipKind::Filter)
        .selected(true)
        .checkmark()
        .spawn(cx.commands, row, theme);
    let _ = Md3Chip::new("Disabled", Md3ChipKind::Filter)
        .disabled()
        .spawn(cx.commands, row, theme);
}

//! `CUP-S01`: CupertinoCheckbox (`cupertino-cupertinocheckbox`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoCheckbox, CupertinoCheckboxChanged, CupertinoColors, CupertinoDynamicColor,
    CupertinoThemeData,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_node, spawn_row, spawn_text, spawn_text_weighted, status_pill,
    update_status,
};

/// Stores a checkbox's display name so its change handler can label status updates.
#[derive(Component)]
struct CheckboxName(&'static str);

/// Returns a short text label for a tri-state checkbox value.
fn value_label(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "checked (Some(true))",
        Some(false) => "unchecked (Some(false))",
        None => "indeterminate (None)",
    }
}

/// Builds one labelled checkbox row and wires change updates when it is interactive.
#[allow(
    clippy::too_many_arguments,
    reason = "the sample item helper mirrors the checkbox builder options"
)]
fn spawn_item(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    theme: &CupertinoThemeData,
    name: &'static str,
    label_color: CupertinoDynamicColor,
    checkbox: CupertinoCheckbox,
    tap_target: f32,
    interactive: bool,
    status: Entity,
) -> Entity {
    let item = spawn_node(
        cx,
        parent,
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        },
    );
    let entity = checkbox
        .tap_target_size(tap_target)
        .label(name)
        .spawn(cx.commands, item, theme);
    spawn_text(cx, item, name, 14.0, label_color);
    if interactive {
        cx.commands
            .entity(entity)
            .insert(CheckboxName(name))
            .observe(
                move |changed: On<CupertinoCheckboxChanged>,
                      names: Query<&CheckboxName>,
                      mut texts: Query<&mut Text>| {
                    let label = names.get(changed.entity).map_or("Checkbox", |name| name.0);
                    update_status(
                        &mut texts,
                        status,
                        format!("{label}: {}", value_label(changed.value)),
                    );
                },
            );
    }
    entity
}

/// Builds the sample page with tri-state, disabled, and custom-styled checkbox variants.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoCheckbox",
        "Tri-state iOS checkboxes with checked, indeterminate, disabled, custom-color, and tap-target variants.",
    );
    let theme = cx.cupertino_theme;
    let status = status_pill(
        cx,
        page,
        "Click a checkbox or press Space/Enter on a focused box to emit CupertinoCheckboxChanged.",
    );

    let states = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        states,
        "States and tri-state cycling",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    // Two balanced rows of three: a single wrapping row strands the
    // sixth item alone on its second line at sample widths.
    let row = spawn_row(cx, states, 18.0);
    for (name, checkbox, interactive) in [
        ("Checked", CupertinoCheckbox::checked(), true),
        ("Unchecked", CupertinoCheckbox::unchecked(), true),
        (
            "Tri-state",
            CupertinoCheckbox::unchecked().tristate(true),
            true,
        ),
    ] {
        let _ = spawn_item(
            cx,
            row,
            theme,
            name,
            CupertinoColors::LABEL,
            checkbox,
            44.0,
            interactive,
            status,
        );
    }
    let row = spawn_row(cx, states, 18.0);
    let _ = spawn_item(
        cx,
        row,
        theme,
        "Indeterminate",
        CupertinoColors::LABEL,
        CupertinoCheckbox::indeterminate(),
        44.0,
        true,
        status,
    );
    let _ = spawn_item(
        cx,
        row,
        theme,
        "Disabled checked",
        CupertinoColors::SECONDARY_LABEL,
        CupertinoCheckbox::checked().disabled(),
        44.0,
        false,
        status,
    );
    let _ = spawn_item(
        cx,
        row,
        theme,
        "Disabled unchecked",
        CupertinoColors::SECONDARY_LABEL,
        CupertinoCheckbox::unchecked().disabled(),
        44.0,
        false,
        status,
    );
    spawn_caption(
        cx,
        states,
        "Pointer activation and focused Space/Enter advance the tri-state value; tristate(true) cycles unchecked -> checked -> indeterminate. Disabled boxes ignore proposals and leave the tab order.",
    );

    let custom = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        custom,
        "Colors, radius, borders, and tap targets",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, custom, 18.0);
    let _ = spawn_item(
        cx,
        row,
        theme,
        "Purple fill (round)",
        CupertinoColors::LABEL,
        CupertinoCheckbox::checked()
            .active_color(CupertinoColors::SYSTEM_PURPLE)
            .shape_radius(7.0),
        44.0,
        true,
        status,
    );
    let _ = spawn_item(
        cx,
        row,
        theme,
        "Purple outline (round)",
        CupertinoColors::LABEL,
        CupertinoCheckbox::unchecked()
            .side_color(CupertinoColors::SYSTEM_PURPLE)
            .side_width(2.0)
            .shape_radius(7.0),
        44.0,
        true,
        status,
    );
    let _ = spawn_item(
        cx,
        row,
        theme,
        "Orange check",
        CupertinoColors::LABEL,
        CupertinoCheckbox::checked()
            .active_color(CupertinoColors::SYSTEM_ORANGE)
            .check_color(CupertinoColors::BLACK)
            .shape_radius(2.0),
        44.0,
        true,
        status,
    );
    let _ = spawn_item(
        cx,
        row,
        theme,
        "Compact 24 dp",
        CupertinoColors::LABEL,
        CupertinoCheckbox::unchecked(),
        24.0,
        true,
        status,
    );
    spawn_caption(
        cx,
        custom,
        "active_color, check_color, fill_color, side_color/side_width, and shape_radius restyle the 14 dp box; tap_target_size defaults to 44 dp on mobile and 14 dp on desktop.",
    );
}

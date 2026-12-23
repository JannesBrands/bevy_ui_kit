//! `CUP-S02`: CupertinoRadio + Group (`cupertino-cupertinoradio-group`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoDynamicColor, CupertinoRadio, CupertinoRadioChanged,
    CupertinoRadioGroupState,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_node, spawn_row, spawn_text, spawn_text_weighted, status_pill,
    update_status,
};

/// Stores a radio option's display label for its change status updates.
#[derive(Component)]
struct RadioLabel(&'static str);

/// Creates a column that owns shared radio group state for its options.
fn spawn_group_owner(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    selected: Option<u32>,
) -> Entity {
    let owner = spawn_node(
        cx,
        parent,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(4.0),
            ..default()
        },
    );
    cx.commands
        .entity(owner)
        .insert(CupertinoRadioGroupState::new().with_selected_value(selected));
    owner
}

/// Builds one labelled radio option in a group and wires its change status updates.
#[allow(
    clippy::too_many_arguments,
    reason = "the sample item helper mirrors the radio builder options"
)]
fn spawn_option(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    owner: Entity,
    status: Entity,
    radio: CupertinoRadio,
    label: &'static str,
    label_color: CupertinoDynamicColor,
) -> Entity {
    let row = spawn_node(
        cx,
        parent,
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        },
    );
    let entity = radio
        .group(owner)
        .label(label)
        .spawn(cx.commands, row, cx.cupertino_theme);
    spawn_text(cx, row, label, 14.0, label_color);
    cx.commands
        .entity(entity)
        .insert(RadioLabel(label))
        .observe(
            move |changed: On<CupertinoRadioChanged>,
                  labels: Query<&RadioLabel>,
                  mut texts: Query<&mut Text>| {
                let label = labels.get(changed.entity).map_or("Radio", |label| label.0);
                update_status(
                    &mut texts,
                    status,
                    format!("{label} selected (value {})", changed.value),
                );
            },
        );
    entity
}

/// Builds the sample page with grouped radio, checkmark, and custom-color variants.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoRadio + Group",
        "Radio options bound to shared CupertinoRadioGroupState owners, with dot, checkmark, disabled, and custom-color variants.",
    );
    let theme = cx.cupertino_theme;
    let status = status_pill(
        cx,
        page,
        "Pick an option in a group to emit CupertinoRadioChanged; arrow keys and Home/End rove the selection.",
    );

    let shipping_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        shipping_card,
        "Shipping method (single-selection group)",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let shipping = spawn_group_owner(cx, shipping_card, Some(0));
    let _ = spawn_option(
        cx,
        shipping,
        shipping,
        status,
        CupertinoRadio::new(0).selected(true),
        "Standard",
        CupertinoColors::LABEL,
    );
    let _ = spawn_option(
        cx,
        shipping,
        shipping,
        status,
        CupertinoRadio::new(1),
        "Express",
        CupertinoColors::LABEL,
    );
    let _ = spawn_option(
        cx,
        shipping,
        shipping,
        status,
        CupertinoRadio::new(2),
        "Pickup",
        CupertinoColors::LABEL,
    );
    let _ = spawn_option(
        cx,
        shipping,
        shipping,
        status,
        CupertinoRadio::new(3).disabled(),
        "Freight (disabled)",
        CupertinoColors::SECONDARY_LABEL,
    );
    spawn_caption(
        cx,
        shipping_card,
        "Radios share the group owned by their parent. The selected enabled member is the single TabIndex(0) stop; disabled radios have no tab stop, focus halo, or pointer activation.",
    );

    let variants = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        variants,
        "Checkmark style and custom colors",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, variants, 28.0);

    let checkmark_cell = spawn_node(
        cx,
        row,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(6.0),
            ..default()
        },
    );
    spawn_caption(
        cx,
        checkmark_cell,
        "macOS checkmark style (only the selected radio shows a glyph)",
    );
    // Seed the member value of the initially selected radio (20), not
    // its position: the group adopts the seed on the first sync.
    let checkmark_group = spawn_group_owner(cx, checkmark_cell, Some(20));
    let _ = spawn_option(
        cx,
        checkmark_group,
        checkmark_group,
        status,
        CupertinoRadio::new(10).use_checkmark_style(),
        "Small",
        CupertinoColors::LABEL,
    );
    let _ = spawn_option(
        cx,
        checkmark_group,
        checkmark_group,
        status,
        CupertinoRadio::new(20).selected(true).use_checkmark_style(),
        "Medium",
        CupertinoColors::LABEL,
    );
    let _ = spawn_option(
        cx,
        checkmark_group,
        checkmark_group,
        status,
        CupertinoRadio::new(30).use_checkmark_style(),
        "Large",
        CupertinoColors::LABEL,
    );

    let colors_cell = spawn_node(
        cx,
        row,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(6.0),
            ..default()
        },
    );
    spawn_caption(cx, colors_cell, "Custom active and fill colors");
    let colors_group = spawn_group_owner(cx, colors_cell, Some(0));
    let _ = spawn_option(
        cx,
        colors_group,
        colors_group,
        status,
        CupertinoRadio::new(0)
            .selected(true)
            .active_color(CupertinoColors::SYSTEM_GREEN)
            .fill_color(CupertinoColors::WHITE),
        "Basic",
        CupertinoColors::LABEL,
    );
    let _ = spawn_option(
        cx,
        colors_group,
        colors_group,
        status,
        CupertinoRadio::new(1).active_color(CupertinoColors::SYSTEM_ORANGE),
        "Pro",
        CupertinoColors::LABEL,
    );
    let _ = spawn_option(
        cx,
        colors_group,
        colors_group,
        status,
        CupertinoRadio::new(2)
            .active_color(CupertinoColors::SYSTEM_PURPLE)
            .use_checkmark_style(),
        "Team",
        CupertinoColors::LABEL,
    );

    spawn_caption(
        cx,
        variants,
        "Selecting a radio emits CupertinoRadioChanged { entity, value } on the newly selected radio. toggleable(true) lets re-activating the selected radio clear the group without emitting a value event.",
    );
}

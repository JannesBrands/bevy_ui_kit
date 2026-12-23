//! Button group, segmented button, split button, and toggle-button samples
//! (MD3-A06, MD3-A07, MD3-A08, MD3-A09).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::Md3IconId;
use bevy_ui_material::components::actions::buttons::CommonButton;
use bevy_ui_material::components::actions::{
    ButtonGroup, Md3ButtonGroup, Md3ButtonGroupState, Md3ButtonSize, Md3ButtonVariant,
    Md3CommonButton, Md3IconButton, Md3IconButtonVariant, Md3SegmentedButton,
    Md3SegmentedButtonState, Md3SplitButton, Md3ToggleButtons, SplitButton,
};
use bevy_ui_material::components::selection::Md3MenuItem;
use bevy_ui_material::core::events::{
    Activate, Md3MultiSelectionChanged, Md3SegmentSelectionChanged, Md3Toggled,
};

use super::helpers;
use crate::runtime::SampleContext;

/// Observes activation and toggle events on every item of a button group.
fn observe_button_group(cx: &mut SampleContext<'_, '_, '_>, group: Entity, status: Entity) {
    cx.commands.queue(move |world: &mut World| {
        let items = world
            .get::<ButtonGroup>(group)
            .map(|group| group.items.clone())
            .unwrap_or_default();
        for item in items {
            world.entity_mut(item).observe(
                move |_: On<Activate>,
                      mut texts: Query<&mut Text>,
                      buttons: Query<&CommonButton>| {
                    let label = buttons
                        .get(item)
                        .ok()
                        .and_then(|button| button.label.clone())
                        .unwrap_or_else(|| String::from("Icon button"));
                    helpers::update_status(&mut texts, status, format!("{label} activated"));
                },
            );
            world.entity_mut(item).observe(
                move |event: On<Md3Toggled>, mut texts: Query<&mut Text>| {
                    helpers::update_status(
                        &mut texts,
                        status,
                        format!(
                            "Group toggle: {}",
                            if event.selected {
                                "selected"
                            } else {
                                "unselected"
                            }
                        ),
                    );
                },
            );
        }
    });
}

/// MD3-A06: standard and connected button groups with common and icon buttons.
pub(super) fn spawn_button_group(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3ButtonGroup",
        "Standard and connected button groups combining common and icon buttons with shared size and corner radii.",
    );
    let status = helpers::status(cx, page, "Click a grouped button to see its event here.");

    let section = helpers::section(cx, page, "Standard group");
    let row = helpers::row(cx, section);
    let mut group = Md3ButtonGroup::new(Md3ButtonGroupState::Standard).size(Md3ButtonSize::Small);
    group = group.button(
        Md3CommonButton::new("Cut")
            .variant(Md3ButtonVariant::Outlined)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp()),
    );
    group = group.button(
        Md3CommonButton::new("Copy")
            .variant(Md3ButtonVariant::Tonal)
            .icon(Md3IconId::Check)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp()),
    );
    group = group.icon_button(
        Md3IconButton::new(Md3IconId::Star)
            .variant(Md3IconButtonVariant::Outlined)
            .size(Md3ButtonSize::Small)
            .painted_height_dp(Md3ButtonSize::Small.hit_target_dp())
            .painted_width_dp(48.0)
            .padding_dp(0.0)
            .label("Star")
            .tooltip("Star"),
    );
    let standard = group.spawn(cx.commands, row, cx.md3_theme);
    observe_button_group(cx, standard, status);

    let section = helpers::section(cx, page, "Connected group");
    let row = helpers::row(cx, section);
    let mut group = Md3ButtonGroup::new(Md3ButtonGroupState::Connected).size(Md3ButtonSize::Small);
    group = group.button(
        Md3CommonButton::new("Cut")
            .variant(Md3ButtonVariant::Filled)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp()),
    );
    group = group.button(
        Md3CommonButton::new("Copy")
            .variant(Md3ButtonVariant::Outlined)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp()),
    );
    group = group.button(
        Md3CommonButton::new("Paste")
            .variant(Md3ButtonVariant::Tonal)
            .icon(Md3IconId::Check)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp()),
    );
    let connected = group.spawn(cx.commands, row, cx.md3_theme);
    observe_button_group(cx, connected, status);

    let section = helpers::section(cx, page, "Disabled group and toggle");
    let row = helpers::row(cx, section);
    let mut toggle_group =
        Md3ButtonGroup::new(Md3ButtonGroupState::Standard).size(Md3ButtonSize::Small);
    toggle_group = toggle_group.button(
        Md3CommonButton::new("Toggle")
            .variant(Md3ButtonVariant::Filled)
            .toggle(false)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp()),
    );
    let toggle = toggle_group.spawn(cx.commands, row, cx.md3_theme);
    observe_button_group(cx, toggle, status);
    let mut disabled_group =
        Md3ButtonGroup::new(Md3ButtonGroupState::Connected).size(Md3ButtonSize::Small);
    disabled_group = disabled_group.button(
        Md3CommonButton::new("Disabled")
            .variant(Md3ButtonVariant::Outlined)
            .minimum_height_dp(Md3ButtonSize::Small.hit_target_dp()),
    );
    let _disabled = disabled_group
        .disabled(true)
        .spawn(cx.commands, row, cx.md3_theme);
}

/// MD3-A07: single-select, multi-select, custom selected-icon, and disabled
/// segmented buttons.
pub(super) fn spawn_segmented_button(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3SegmentedButton",
        "Single-select and multi-select segmented buttons with checkmarks, custom selected icons, and disabled state.",
    );
    let status = helpers::status(
        cx,
        page,
        "Pick a segment to see its selection indices and values here.",
    );

    let section = helpers::section(cx, page, "Single select");
    let row = helpers::row(cx, section);
    let single = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
        .segment("Day")
        .segment_value(1)
        .segment("Week")
        .segment_selected(true)
        .segment_value(2)
        .segment("Month")
        .segment_value(3)
        .spawn(cx.commands, row, cx.md3_theme);
    observe_segmented(cx, single, status, "Single select");

    let section = helpers::section(cx, page, "Multiple select");
    let row = helpers::row(cx, section);
    let multi = Md3SegmentedButton::new(Md3SegmentedButtonState::Multi)
        .segment("Bold")
        .segment_selected(true)
        .segment("Italic")
        .segment("Underline")
        .segment_selected(true)
        .spawn(cx.commands, row, cx.md3_theme);
    observe_segmented(cx, multi, status, "Multi select");

    let section = helpers::section(cx, page, "Selected icon and disabled");
    let row = helpers::row(cx, section);
    let custom = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
        .segment("Bold")
        .segment("Italic")
        .segment_selected(true)
        .segment("Underline")
        .selected_icon(Md3IconId::Star)
        .spawn(cx.commands, row, cx.md3_theme);
    observe_segmented(cx, custom, status, "Custom icon");
    let _disabled = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
        .segment("Day")
        .segment_selected(true)
        .segment("Week")
        .segment("Month")
        .disabled(true)
        .spawn(cx.commands, row, cx.md3_theme);
}

/// Observes selection changes on a segmented button and reports indices and values.
fn observe_segmented(
    cx: &mut SampleContext<'_, '_, '_>,
    root: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands.entity(root).observe(
        move |event: On<Md3SegmentSelectionChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "{label}: indices {:?}, values {:?}",
                    event.indices, event.values
                ),
            );
        },
    );
}

/// MD3-A08: split buttons in every emphasis, size tier, and disabled state.
pub(super) fn spawn_split_button(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3SplitButton",
        "A primary action beside a menu trigger that opens an anchored Material menu, in five emphases, three sizes, and disabled state.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click the primary action or the menu trigger to see its event.",
    );

    let section = helpers::section(cx, page, "Variants");
    let row = helpers::row(cx, section);
    for (index, (label, variant)) in [
        ("Filled", Md3ButtonVariant::Filled),
        ("Tonal", Md3ButtonVariant::Tonal),
        ("Outlined", Md3ButtonVariant::Outlined),
        ("Elevated", Md3ButtonVariant::Elevated),
        ("Text", Md3ButtonVariant::Text),
    ]
    .into_iter()
    .enumerate()
    {
        let split = Md3SplitButton::new(label)
            .variant(variant)
            .item(Md3MenuItem::new(format!("v{index}-edit"), "Edit"))
            .item(Md3MenuItem::new(format!("v{index}-share"), "Share"))
            .spawn(cx.commands, row, cx.md3_theme);
        observe_split(cx, split, status, label);
    }
    helpers::caption(
        cx,
        section,
        "Elevated and Text triggers dock with a flat container (surfaceContainerLow / secondaryContainer) so their hit area stays visible; the arrow floats beside the primary button.",
    );

    let section = helpers::section(cx, page, "Sizes");
    let row = helpers::row(cx, section);
    for (label, size) in [
        ("Small", Md3ButtonSize::Small),
        ("Medium", Md3ButtonSize::Medium),
        ("Large", Md3ButtonSize::Large),
    ] {
        let split = Md3SplitButton::new(label)
            .size(size)
            .minimum_height_dp(size.hit_target_dp())
            .item(Md3MenuItem::new(format!("{label}-edit"), "Edit"))
            .item(Md3MenuItem::new(format!("{label}-share"), "Share"))
            .spawn(cx.commands, row, cx.md3_theme);
        observe_split(cx, split, status, label);
    }

    let section = helpers::section(cx, page, "Disabled");
    let row = helpers::row(cx, section);
    let _disabled = Md3SplitButton::new("Disabled")
        .variant(Md3ButtonVariant::Outlined)
        .disabled(true)
        .item(Md3MenuItem::new("disabled-edit", "Edit"))
        .spawn(cx.commands, row, cx.md3_theme);
}

/// Observes the split button's menu toggle and its primary action.
fn observe_split(
    cx: &mut SampleContext<'_, '_, '_>,
    root: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands
        .entity(root)
        .observe(move |event: On<Md3Toggled>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "{label}: menu {}",
                    if event.selected { "opened" } else { "closed" }
                ),
            );
        });
    cx.commands.queue(move |world: &mut World| {
        if let Some(split) = world.get::<SplitButton>(root).cloned() {
            world.entity_mut(split.primary).observe(
                move |_: On<Activate>, mut texts: Query<&mut Text>| {
                    helpers::update_status(
                        &mut texts,
                        status,
                        format!("{label}: primary action activated"),
                    );
                },
            );
        }
    });
}

/// MD3-A09: toggle-button groups in multi-select, single-select, vertical, and
/// disabled configurations.
pub(super) fn spawn_toggle_buttons(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3ToggleButtons",
        "Row and column toggle-button groups with independent multi-select, single-select, reversed vertical, and disabled states.",
    );
    let status = helpers::status(
        cx,
        page,
        "Toggle a cell to see the group's selected indices here.",
    );

    let section = helpers::section(cx, page, "Multiple selection");
    let row = helpers::row(cx, section);
    let multi = Md3ToggleButtons::new()
        .item_icon(Md3IconId::Star, "Star")
        .item_icon(Md3IconId::Favorite, "Favourite")
        .item_icon(Md3IconId::Share, "Share")
        .constraints_min(128.0, 48.0)
        .selected(0, true)
        .selected(2, true)
        .spawn(cx.commands, row, cx.md3_theme);
    observe_toggle_group(cx, multi, status, "Multi select");

    let section = helpers::section(cx, page, "Single selection");
    let row = helpers::row(cx, section);
    let single = Md3ToggleButtons::new()
        .allow_multiple_selection(false)
        .item("Day")
        .item("Week")
        .item("Month")
        .constraints_min(96.0, 48.0)
        .selected(1, true)
        .spawn(cx.commands, row, cx.md3_theme);
    observe_toggle_group(cx, single, status, "Single select");

    let section = helpers::section(cx, page, "Vertical and disabled");
    let row = helpers::row(cx, section);
    let vertical = Md3ToggleButtons::new()
        .vertical(true)
        .vertical_direction_reversed(true)
        .item_icon(Md3IconId::Star, "Star")
        .item_icon(Md3IconId::Favorite, "Favourite")
        .selected(1, true)
        .spawn(cx.commands, row, cx.md3_theme);
    observe_toggle_group(cx, vertical, status, "Vertical");

    let disabled = Md3ToggleButtons::new()
        .item("Locked")
        .item_selected(true)
        .item("Disabled")
        .constraints_min(96.0, 48.0)
        .disabled(true)
        .spawn(cx.commands, row, cx.md3_theme);
    let _ = disabled;
}

/// Observes selection changes on a toggle-button group and reports the selected indices.
fn observe_toggle_group(
    cx: &mut SampleContext<'_, '_, '_>,
    root: Entity,
    status: Entity,
    label: &'static str,
) {
    cx.commands.entity(root).observe(
        move |event: On<Md3MultiSelectionChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("{label}: selected indices {:?}", event.indices),
            );
        },
    );
}

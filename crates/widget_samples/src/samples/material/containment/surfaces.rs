//! Card, divider, dialog, and simple dialog samples.

use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::ui::Overflow;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::actions::Md3ButtonVariant;
use bevy_ui_material::components::containment::{
    Md3Card, Md3CardVariant, Md3Dialog, Md3DialogAction, Md3DialogActionActivated, Md3DialogOpened,
    Md3Divider, Md3DividerInset, Md3DividerOrientation, Md3SimpleDialog, Md3SimpleDialogOption,
    Md3SimpleDialogSelected, open_dialog,
};
use bevy_ui_material::core::events::{Activate, Md3Dismissed};
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::core::layout::{Md3EdgeInsets, Md3SizeMode};
use bevy_ui_material::{Md3IconId, Md3Selected};

use super::helpers;
use crate::runtime::SampleContext;

/// MD3-X01: card variants, interactive selection, disabled state, and a
/// generic content slot.
pub(super) fn spawn_card(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Card",
        "Elevated, filled, and outlined cards with interactive selection, disabled state, and a custom content slot.",
    );
    let status = helpers::status(
        cx,
        page,
        "Click the interactive card to toggle its selected state.",
    );

    let variants = helpers::section(cx, page, "Variants");
    let row = helpers::row(cx, variants);
    let theme = cx.md3_theme;
    for (variant, title, supporting) in [
        (
            Md3CardVariant::Elevated,
            "Elevated card",
            "Raised surface with a level-1 shadow.",
        ),
        (
            Md3CardVariant::Filled,
            "Filled card",
            "Surface container highest without a shadow.",
        ),
        (
            Md3CardVariant::Outlined,
            "Outlined card",
            "Surface with an outline-variant border.",
        ),
    ] {
        cx.commands.entity(row).with_children(|spawner| {
            let _ = Md3Card::<()>::new()
                .variant(variant)
                .width(Md3SizeMode::Fixed(230.0))
                .title(title)
                .supporting_text(supporting)
                .spawn(spawner, theme);
        });
    }

    let states = helpers::section(cx, page, "States and slots");
    let row = helpers::row(cx, states);
    let mut interactive = Entity::PLACEHOLDER;
    cx.commands.entity(row).with_children(|spawner| {
        interactive = Md3Card::<()>::new()
            .interactive(true)
            .width(Md3SizeMode::Fixed(230.0))
            .title("Interactive card")
            .supporting_text("Click to toggle selected.")
            .spawn(spawner, theme);
    });
    cx.commands.entity(interactive).observe(
        move |activate: On<Activate>,
              mut commands: Commands,
              selected: Query<(), With<Md3Selected>>,
              mut interactions: Query<&mut Md3InteractionState>,
              mut texts: Query<&mut Text>| {
            let now_selected = selected.get(activate.entity).is_err();
            if now_selected {
                commands.entity(activate.entity).insert(Md3Selected);
            } else {
                commands.entity(activate.entity).remove::<Md3Selected>();
            }
            if let Ok(mut interaction) = interactions.get_mut(activate.entity) {
                interaction.selected = now_selected;
            }
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Interactive card {}",
                    if now_selected {
                        "selected"
                    } else {
                        "deselected"
                    }
                ),
            );
        },
    );

    let scheme = theme.color_scheme();
    cx.commands.entity(row).with_children(|spawner| {
        let _ = Md3Card::<()>::new()
            .variant(Md3CardVariant::Filled)
            .width(Md3SizeMode::Fixed(230.0))
            .padding(Md3EdgeInsets::all(16.0))
            .gap(8.0)
            .spawn_with_content(spawner, theme, move |content, _card| {
                content.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(48.0),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(scheme.secondary_container),
                ));
                content.spawn((
                    Text::new("Custom content slot"),
                    TextFont {
                        font_size: FontSize::Px(theme.scaled_sp(14.0)),
                        ..default()
                    },
                    TextColor(scheme.on_surface),
                ));
            });
    });
    cx.commands.entity(row).with_children(|spawner| {
        let _ = Md3Card::<()>::new()
            .width(Md3SizeMode::Fixed(230.0))
            .title("Disabled card")
            .supporting_text("Unavailable state.")
            .disabled(true)
            .spawn(spawner, theme);
    });
}

/// Divider variant shown in the interactive preview slot.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DividerPick {
    Full,
    Inset,
    Middle,
}

/// Spawns a small themed text label above a divider preview.
fn text_line(spawner: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme, text: &str) {
    spawner.spawn((
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(14.0)),
            ..default()
        },
        TextColor(theme.color_scheme().on_surface),
    ));
}

/// MD3-X02: horizontal and vertical dividers, inset variants, custom
/// thickness, and buttons that switch the active divider variant.
pub(super) fn spawn_divider(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Divider",
        "Full-width, inset, and middle dividers plus vertical, thick, and coloured dividers with interactive variant switching.",
    );
    let status = helpers::status(
        cx,
        page,
        "Switch the active divider variant to see the line change.",
    );

    let variants = helpers::section(cx, page, "Variants");
    let line = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ChildOf(variants),
        ))
        .id();
    let theme = cx.md3_theme;
    cx.commands.entity(line).with_children(|spawner| {
        text_line(spawner, theme, "Full-width divider");
        let _ = Md3Divider::new().spawn(spawner, theme);
        text_line(spawner, theme, "Inset divider");
        let _ = Md3Divider::new()
            .inset(Md3DividerInset::Inset)
            .spawn(spawner, theme);
        text_line(spawner, theme, "Middle divider");
        let _ = Md3Divider::new()
            .inset(Md3DividerInset::Middle)
            .spawn(spawner, theme);
        text_line(spawner, theme, "Thick primary divider");
        let _ = Md3Divider::new()
            .thickness(4.0)
            .space(24.0)
            .radius(2.0)
            .color(SemanticToken::Primary)
            .spawn(spawner, theme);
    });
    let vertical_row = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(48.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(16.0),
                ..default()
            },
            ChildOf(variants),
        ))
        .id();
    cx.commands.entity(vertical_row).with_children(|spawner| {
        text_line(spawner, theme, "Vertical divider");
        let _ = Md3Divider::new()
            .orientation(Md3DividerOrientation::Vertical)
            .space(40.0)
            .spawn(spawner, theme);
        text_line(spawner, theme, "Between items");
    });

    let interactive = helpers::section(cx, page, "Interactive preview");
    let stage = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(96.0),
                padding: UiRect::all(Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(8.0),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(cx.md3_theme.color_scheme().surface_container_highest),
            ChildOf(interactive),
        ))
        .id();
    helpers::caption(cx, stage, "Section A");
    let slot = |cx: &mut SampleContext<'_, '_, '_>, divider: Md3Divider, display: Display| {
        let entity = cx
            .commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    display,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    ..default()
                },
                ChildOf(stage),
            ))
            .id();
        let theme = cx.md3_theme;
        cx.commands.entity(entity).with_children(|spawner| {
            let _ = divider.spawn(spawner, theme);
        });
        entity
    };
    let full = slot(cx, Md3Divider::new(), Display::Flex);
    let inset = slot(
        cx,
        Md3Divider::new().inset(Md3DividerInset::Inset),
        Display::None,
    );
    let middle = slot(
        cx,
        Md3Divider::new().inset(Md3DividerInset::Middle),
        Display::None,
    );
    helpers::caption(cx, stage, "Section B");

    let buttons = helpers::row(cx, interactive);
    let slots = [
        (full, DividerPick::Full),
        (inset, DividerPick::Inset),
        (middle, DividerPick::Middle),
    ];
    for (label, pick) in [
        ("Full width", DividerPick::Full),
        ("Inset", DividerPick::Inset),
        ("Middle", DividerPick::Middle),
    ] {
        let button = helpers::action_button(cx, buttons, label);
        cx.commands.entity(button).observe(
            move |_: On<Activate>, mut nodes: Query<&mut Node>, mut texts: Query<&mut Text>| {
                for (slot, mode) in slots {
                    if let Ok(mut node) = nodes.get_mut(slot) {
                        node.display = if mode == pick {
                            Display::Flex
                        } else {
                            Display::None
                        };
                    }
                }
                helpers::update_status(&mut texts, status, format!("Divider variant: {label}"));
            },
        );
    }
}

/// MD3-X03: basic, icon-bearing, and full-screen dialogs with open buttons
/// and action/dismiss observers.
pub(super) fn spawn_dialog(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3Dialog",
        "Basic, icon-bearing, and full-screen dialog surfaces with actions, scrim dismissal, and live open and dismiss events.",
    );
    let status = helpers::status(
        cx,
        page,
        "Open a dialog, then activate an action or dismiss it.",
    );

    let controls = helpers::section(cx, page, "Dialog variants");
    let buttons = helpers::row(cx, controls);
    let stage = helpers::stage(cx, controls, 280.0);
    helpers::caption(cx, stage, "Closed dialog appears here — open it above.");
    let theme = cx.md3_theme;
    let previews = [
        (
            "Basic dialog",
            "A decision surface above a scrim.",
            None,
            false,
        ),
        (
            "Dialog with icon",
            "An icon introduces the subject.",
            Some(Md3IconId::Info),
            false,
        ),
        (
            "Full-screen dialog",
            "Fills the stage edge to edge.",
            None,
            true,
        ),
    ];
    for (title, supporting, icon, full_screen) in previews {
        let mut builder = if full_screen {
            Md3Dialog::new().full_screen()
        } else {
            Md3Dialog::new()
        }
        .open(false)
        .title(title)
        .supporting_text(supporting)
        .actions([
            Md3DialogAction::new("Cancel"),
            Md3DialogAction::new("Confirm").variant(Md3ButtonVariant::Filled),
        ]);
        if let Some(icon) = icon {
            builder = builder.icon(icon);
        }
        let mut dialog = Entity::PLACEHOLDER;
        cx.commands.entity(stage).with_children(|spawner| {
            dialog = builder.spawn(spawner, theme);
        });
        cx.commands.entity(dialog).observe(
            move |_: On<Md3DialogOpened>, mut texts: Query<&mut Text>| {
                helpers::update_status(&mut texts, status, format!("{title} opened"));
            },
        );
        cx.commands.entity(dialog).observe(
            move |event: On<Md3DialogActionActivated>, mut texts: Query<&mut Text>| {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("{title}: action \"{}\" activated", event.label),
                );
            },
        );
        cx.commands.entity(dialog).observe(
            move |event: On<Md3Dismissed>, mut texts: Query<&mut Text>| {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!(
                        "{title} dismissed via {}",
                        helpers::reason_label(event.reason)
                    ),
                );
            },
        );
        let open_label = match title {
            "Basic dialog" => "Open basic dialog",
            "Dialog with icon" => "Open icon dialog",
            _ => "Open full-screen dialog",
        };
        let button = helpers::action_button(cx, buttons, open_label);
        cx.commands.entity(button).observe(
            move |_: On<Activate>, mut commands: Commands, mut texts: Query<&mut Text>| {
                open_dialog(&mut commands, dialog);
                helpers::update_status(&mut texts, status, format!("Opening {title}"));
            },
        );
    }
}

/// MD3-X04: a simple dialog with selected, disabled, and non-closing options.
pub(super) fn spawn_simple_dialog(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Md3SimpleDialog",
        "A simple dialog with a title and selectable options, including selected, disabled, and stay-open choices.",
    );
    let status = helpers::status(cx, page, "Open the simple dialog and choose an option.");

    let controls = helpers::section(cx, page, "Simple dialog");
    let buttons = helpers::row(cx, controls);
    let stage = helpers::stage(cx, controls, 260.0);
    helpers::caption(cx, stage, "Closed dialog appears here — open it above.");
    let mut simple = Entity::PLACEHOLDER;
    let theme = cx.md3_theme;
    cx.commands.entity(stage).with_children(|spawner| {
        simple = Md3SimpleDialog::new()
            .open(false)
            .title("Select assignment")
            .options([
                Md3SimpleDialogOption::new("treasury", "Treasury department").selected(true),
                Md3SimpleDialogOption::new("state", "State department"),
                Md3SimpleDialogOption::new("archived", "Archived department").disabled(true),
                Md3SimpleDialogOption::new("preview", "Inspect only (stays open)")
                    .closes_dialog(false),
            ])
            .spawn(spawner, theme);
    });
    cx.commands.entity(simple).observe(
        move |_: On<Md3DialogOpened>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, "Simple dialog opened");
        },
    );
    cx.commands.entity(simple).observe(
        move |event: On<Md3SimpleDialogSelected>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Selected option \"{}\" (#{})",
                    event.option_id,
                    event.index + 1
                ),
            );
        },
    );
    cx.commands.entity(simple).observe(
        move |event: On<Md3Dismissed>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Simple dialog dismissed via {}",
                    helpers::reason_label(event.reason)
                ),
            );
        },
    );
    let open = helpers::action_button(cx, buttons, "Open simple dialog");
    cx.commands.entity(open).observe(
        move |_: On<Activate>, mut commands: Commands, mut texts: Query<&mut Text>| {
            open_dialog(&mut commands, simple);
            helpers::update_status(&mut texts, status, "Opening simple dialog");
        },
    );
}

//! Gallery section: containment.
//!
//! Covers the Material Design 3 containment components with every documented
//! variant: cards (elevated/filled/outlined, with media and actions, plus the
//! interactive and disabled states), dialogs (basic, with icon, full-screen),
//! bottom and side sheets (standard and modal), lists (one/two/three-line,
//! leading/trailing slots, selected/disabled state, segmented expressive
//! style), carousels (multi-browse, uncontained, hero, full-screen), and
//! dividers (full-width and inset).
//!
//! The Wave 6 containment widgets are covered as well: expansion tiles
//! (collapsed, initially expanded, with a leading slot and subtitle, disabled),
//! data tables (headings, a numeric column, a sort indicator and a selected
//! row) and steppers (vertical and horizontal, with the indexed, editing,
//! complete, error and disabled step states).

use bevy::ecs::observer::On;
use bevy::ui::ZIndex;

use bevy_ui_material::components::containment::sheets_carousel::{Md3SheetOpened, open_sheet};
use bevy_ui_material::components::containment::{
    BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP, BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP, Md3DialogOpened,
    Md3SheetDragHandle, open_dialog,
};
use bevy_ui_material::core::events::Md3Dismissed;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::core::layout::Md3SizeMode;
use bevy_ui_material::core::states::Md3Selected;
use bevy_ui_material::{Md3BottomSheet, Md3CardVariant, Md3Dialog, Md3SideSheet, TypeScaleToken};

use super::containment_extra::{
    spawn_card, spawn_carousels, spawn_data_table, spawn_dividers, spawn_end_row,
    spawn_expansion_tiles, spawn_lists, spawn_stage, spawn_steppers, spawn_themed_text,
};
use super::shared::spawn_heading;
use super::*;

/// Spawns the containment section with every documented containment preview.
pub(super) fn spawn_containment_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Containment", theme);
    let body = spawn_column(commands, section);

    spawn_cards(commands, body, theme);
    spawn_dialogs(commands, body, theme);
    spawn_bottom_sheets(commands, body, theme);
    spawn_side_sheets(commands, body, theme);
    spawn_lists(commands, body, theme);
    spawn_carousels(commands, body, theme);
    spawn_dividers(commands, body, theme);
    spawn_expansion_tiles(commands, body, theme);
    spawn_data_table(commands, body, theme);
    spawn_steppers(commands, body, theme);
}

// ---------------------------------------------------------------------------
// Cards
// ---------------------------------------------------------------------------

/// Spawns the card previews: three media variants plus an interactive and a
/// disabled card.
fn spawn_cards(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_heading(
        commands,
        body,
        theme,
        "Cards",
        16.0,
        None,
        SemanticToken::OnSurface,
        8.0,
    );

    let media_cards = [
        (
            Md3CardVariant::Elevated,
            SemanticToken::PrimaryContainer,
            SemanticToken::OnPrimaryContainer,
            "Elevated card",
            "A themed surface that inherits ThemeContext::Card.",
        ),
        (
            Md3CardVariant::Filled,
            SemanticToken::SecondaryContainer,
            SemanticToken::OnSecondaryContainer,
            "Filled card",
            "Surface container highest without a shadow.",
        ),
        (
            Md3CardVariant::Outlined,
            SemanticToken::TertiaryContainer,
            SemanticToken::OnTertiaryContainer,
            "Outlined card",
            "Transparent interior with an outline variant border.",
        ),
    ];
    for (variant, media, on_media, title, supporting) in media_cards {
        spawn_media_card(
            commands, body, theme, variant, media, on_media, title, supporting,
        );
    }

    // The builder default is content-sized (`Fit`, Flutter's `Card`
    // sizing); the gallery previews span the column width, so full width
    // is opted into explicitly here.
    let interactive_card = spawn_card(
        commands,
        body,
        theme,
        Md3Card::<()>::new()
            .width(Md3SizeMode::Percent(100.0))
            .title("Interactive card")
            .supporting_text("Ripple and hover feedback.")
            .interactive(true),
    );
    spawn_interactive_card_toggle(commands, interactive_card, theme);

    spawn_card(
        commands,
        body,
        theme,
        Md3Card::<()>::new()
            .width(Md3SizeMode::Percent(100.0))
            .title("Disabled card")
            .supporting_text("Unavailable state.")
            .disabled(true),
    );
}

/// Spawns one full-width media card: a coloured media block, title,
/// supporting text and actions.
fn spawn_media_card(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    variant: Md3CardVariant,
    media: SemanticToken,
    on_media: SemanticToken,
    title: &str,
    supporting: &str,
) {
    let card = spawn_card(
        commands,
        parent,
        theme,
        // Full-width preview in the column (see `spawn_cards`).
        Md3Card::<()>::new()
            .variant(variant)
            .width(Md3SizeMode::Percent(100.0)),
    );
    spawn_card_media(commands, card, theme, media, on_media);
    spawn_themed_text(
        commands,
        card,
        theme,
        title,
        TypeScaleToken::TitleMedium,
        SemanticToken::OnSurface,
    );
    spawn_themed_text(
        commands,
        card,
        theme,
        supporting,
        TypeScaleToken::BodyMedium,
        SemanticToken::OnSurfaceVariant,
    );
    spawn_card_actions(commands, card, theme);
}

/// Spawns the coloured media block at the top of a card, with a centred label.
fn spawn_card_media(
    commands: &mut Commands,
    card: Entity,
    theme: &Md3Theme,
    media: SemanticToken,
    on_media: SemanticToken,
) {
    let scheme = theme.color_scheme();
    let media = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(72.0),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(scheme.color(media)),
            ThemeBackgroundColor::new(media),
            ChildOf(card),
        ))
        .id();
    spawn_themed_text(
        commands,
        media,
        theme,
        "Media",
        TypeScaleToken::LabelLarge,
        on_media,
    );
}

/// Spawns the right-aligned text and filled action buttons at the bottom of a
/// card.
fn spawn_card_actions(commands: &mut Commands, card: Entity, theme: &Md3Theme) {
    let row = spawn_end_row(commands, card);
    // The Dart card actions carry `_containmentBaselineButtonStyle`
    // (`minimumSize: Size(64, 48)`, `containment.dart:233`), so they paint
    // at the full 48 dp height instead of the Baseline tier's 40 dp.
    let _ = Md3CommonButton::new("Action")
        .variant(Md3ButtonVariant::Text)
        .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
        .spawn(commands, row, theme);
    let _ = Md3CommonButton::new("Save")
        .variant(Md3ButtonVariant::Filled)
        .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
        .spawn(commands, row, theme);
}

/// Wires the interactive card's tap toggle, mirroring `_ContainmentCardState`
/// (`containment.dart:506-526`): activation flips the persistent M3 selected
/// state layer (primary at 8 % over the card container) on the card root.
///
/// The crate paints no selected layer for cards from [`Md3Selected`] alone, so
/// the gallery paints its own 8 % overlay node (first child, under the card
/// content) and toggles its display together with the marker and
/// [`Md3InteractionState::selected`].
fn spawn_interactive_card_toggle(commands: &mut Commands, card: Entity, theme: &Md3Theme) {
    let scheme = theme.color_scheme();
    let layer = commands
        .spawn((
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                top: Val::ZERO,
                right: Val::ZERO,
                bottom: Val::ZERO,
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(scheme.color(SemanticToken::Primary).with_alpha(0.08)),
            Pickable::IGNORE,
            ChildOf(card),
        ))
        .id();
    commands.entity(card).insert_child(0, layer);

    commands.entity(card).observe(
        move |activate: On<Activate>,
              mut commands: Commands,
              mut nodes: Query<&mut Node>,
              mut interactions: Query<&mut Md3InteractionState>,
              selected: Query<(), With<Md3Selected>>| {
            let entity = activate.entity;
            let now_selected = selected.get(entity).is_err();
            if now_selected {
                commands.entity(entity).insert(Md3Selected);
            } else {
                commands.entity(entity).remove::<Md3Selected>();
            }
            if let Ok(mut interaction) = interactions.get_mut(entity) {
                interaction.selected = now_selected;
            }
            if let Ok(mut node) = nodes.get_mut(layer) {
                node.display = if now_selected {
                    Display::Flex
                } else {
                    Display::None
                };
            }
        },
    );
}

// ---------------------------------------------------------------------------
// Dialogs
// ---------------------------------------------------------------------------

/// One dialog gallery preview (WP-9: previews now go through the
/// `Md3Dialog` builder's icon/actions/scrollable sections).
///
/// The preview list mirrors the Flutter gallery's three dialog stages
/// (`containment.dart:59-72`): basic, with icon, full-screen. A former
/// fourth "Dialog at text scale 2.0" stage existed only on the Bevy side;
/// its extra 240 dp stage shifted every dialog stage below it by one slot
/// (250 dp with the row gap) in the parity snapshots.
struct DialogPreview<'a> {
    title: &'a str,
    supporting: &'a str,
    icon: Option<Md3IconId>,
    full_screen: bool,
}

/// Spawns the dialog previews: basic, with icon and full-screen.
fn spawn_dialogs(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_heading(
        commands,
        body,
        theme,
        "Dialogs",
        16.0,
        None,
        SemanticToken::OnSurface,
        8.0,
    );
    for preview in [
        DialogPreview {
            title: "Basic dialog",
            supporting: "A decision surface above a scrim.",
            icon: None,
            full_screen: false,
        },
        DialogPreview {
            title: "Dialog with icon",
            supporting: "An icon introduces the subject.",
            icon: Some(Md3IconId::Info),
            full_screen: false,
        },
        DialogPreview {
            title: "Full-screen dialog",
            supporting: "Fills the viewport edge to edge.",
            icon: None,
            full_screen: true,
        },
    ] {
        spawn_dialog_preview(commands, body, theme, preview);
    }
}

/// Spawns one dialog inside a 240 dp stage, then wires its reopen fallback.
fn spawn_dialog_preview(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    preview: DialogPreview<'_>,
) {
    let DialogPreview {
        title,
        supporting,
        icon,
        full_screen,
    } = preview;
    let stage = spawn_stage(commands, parent, theme, 240.0);
    // Flutter keys the stage itself (`containment-dialog-<title>` on
    // `_ContainmentStage`), mirroring the sheet stage tags below.
    tag_sheet_parity_key(commands, stage, "containment-dialog", title);

    let dialog_theme = theme.clone();
    // The Dart dialog actions carry `_containmentSmallButtonStyle`
    // (`minimumSize: Size(48, 48)`, `containment.dart:244`); builder
    // actions dismiss the dialog on activation (their `Md3Dismissed`
    // swaps the stage to the Open fallback below).
    let action_height = Md3ButtonSize::Small.hit_target_dp();
    let actions = if full_screen {
        vec![
            bevy_ui_material::components::containment::Md3DialogAction::new("Close")
                .variant(Md3ButtonVariant::Text)
                .minimum_height_dp(action_height),
            bevy_ui_material::components::containment::Md3DialogAction::new("Save")
                .variant(Md3ButtonVariant::Filled)
                .minimum_height_dp(action_height),
        ]
    } else {
        vec![
            bevy_ui_material::components::containment::Md3DialogAction::new("Cancel")
                .variant(Md3ButtonVariant::Text)
                .minimum_height_dp(action_height),
            bevy_ui_material::components::containment::Md3DialogAction::new("Confirm")
                .variant(Md3ButtonVariant::Filled)
                .minimum_height_dp(action_height),
        ]
    };

    let mut dialog = Entity::PLACEHOLDER;
    commands.entity(stage).with_children(|child| {
        let mut builder = if full_screen {
            Md3Dialog::new().full_screen()
        } else {
            Md3Dialog::new()
        }
        .title(title)
        .supporting_text(supporting)
        .actions(actions);
        if let Some(icon) = icon {
            builder = builder.icon(icon);
        }
        dialog = builder.spawn(child, &dialog_theme);
    });

    spawn_dialog_open_button(commands, stage, theme, dialog, title);
}

/// Spawns the hidden "Open …" fallback that appears once a dialog is closed.
///
/// Mirrors `_ContainmentDialogStageState` (`containment.dart:635-644`): both
/// actions (and a scrim dismissal) swap the dialog for a centred `Open
/// <title>` button, and pressing it reopens the surface through
/// [`open_dialog`] — the dialog twin of [`spawn_sheet_open_button`].
fn spawn_dialog_open_button(
    commands: &mut Commands,
    stage: Entity,
    theme: &Md3Theme,
    dialog: Entity,
    title: &str,
) {
    let layer = commands
        .spawn((
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                top: Val::ZERO,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            // Stack above the modal scrim layer (`Md3ZLayer::ModalScrim` =
            // local `ZIndex(3)`, spawn in `surfaces.rs`): the layer is
            // revealed on `Md3Dismissed` while the scrim subtree still covers
            // the stage, and without the lift the blocking, hoverable scrim
            // intercepts every hover and press meant for the fallback button.
            ZIndex(4),
            ChildOf(stage),
        ))
        .id();
    // Dart's stage fallback buttons carry `_containmentBaselineButtonStyle`
    // (`minimumSize: Size(64, 48)`, `containment.dart:233`), so they paint
    // at 48 dp instead of the Baseline tier's 40 dp.
    let button = Md3CommonButton::new(format!("Open {title}"))
        .variant(Md3ButtonVariant::Text)
        .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
        .spawn(commands, layer, theme);
    commands.entity(button).observe(
        move |_: On<Activate>, mut commands: Commands, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(layer) {
                node.display = Display::None;
            }
            open_dialog(&mut commands, dialog);
        },
    );

    commands
        .entity(dialog)
        .observe(move |_: On<Md3Dismissed>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(layer) {
                node.display = Display::Flex;
            }
        });
    commands
        .entity(dialog)
        .observe(move |_: On<Md3DialogOpened>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(layer) {
                node.display = Display::None;
            }
        });
}

// ---------------------------------------------------------------------------
// Bottom and side sheets
// ---------------------------------------------------------------------------

/// Tags a stage sheet with the Flutter stage's `ValueKey`.
///
/// The key is `containment-bottom-sheet-<title>` or
/// `containment-side-sheet-<title>`, so the parity driver resolves
/// `{"key": ...}` scenario targets on the Bevy side exactly as on the Flutter
/// side. Gallery-spawned once per stage, so leaking the formatted key is
/// acceptable here.
pub(super) fn tag_sheet_parity_key(
    commands: &mut Commands,
    sheet: Entity,
    prefix: &str,
    title: &str,
) {
    let key: &'static str = Box::leak(format!("{prefix}-{title}").into_boxed_str());
    commands.entity(sheet).insert(ParityKey(key));
}

/// Spawns the standard and modal bottom-sheet previews.
fn spawn_bottom_sheets(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_heading(
        commands,
        body,
        theme,
        "Bottom sheets",
        16.0,
        None,
        SemanticToken::OnSurface,
        8.0,
    );
    spawn_bottom_sheet_preview(commands, body, theme, false, "Standard bottom sheet");
    spawn_bottom_sheet_preview(commands, body, theme, true, "Modal bottom sheet");
}

/// Spawns one bottom-sheet stage with drag-handle content, then its reopen
/// fallback.
fn spawn_bottom_sheet_preview(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    modal: bool,
    title: &str,
) {
    let stage = spawn_stage(commands, parent, theme, 200.0);
    let content =
        spawn_sheet_preview_content(commands, stage, theme, title, DragHandlePlacement::Centered);
    let mut sheet = Entity::PLACEHOLDER;
    commands.entity(stage).with_children(|child| {
        let builder = Md3BottomSheet::new().content(content);
        sheet = if modal {
            builder.modal().spawn(child, theme)
        } else {
            builder.standard().spawn(child, theme)
        };
    });
    tag_sheet_parity_key(commands, stage, "containment-bottom-sheet", title);
    spawn_sheet_open_button(commands, stage, theme, sheet, title);
}

/// Spawns the standard and modal side-sheet previews.
fn spawn_side_sheets(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_heading(
        commands,
        body,
        theme,
        "Side sheets",
        16.0,
        None,
        SemanticToken::OnSurface,
        8.0,
    );
    spawn_side_sheet_preview(commands, body, theme, false, false, "Standard side sheet");
    spawn_side_sheet_preview(commands, body, theme, true, true, "Modal side sheet");
}

/// Spawns one side-sheet stage with drag-handle content, then its reopen
/// fallback.
fn spawn_side_sheet_preview(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    modal: bool,
    trailing: bool,
    title: &str,
) {
    let stage = spawn_stage(commands, parent, theme, 200.0);
    let placement = if trailing {
        DragHandlePlacement::Start
    } else {
        DragHandlePlacement::End
    };
    let content = spawn_sheet_preview_content(commands, stage, theme, title, placement);
    let mut sheet = Entity::PLACEHOLDER;
    commands.entity(stage).with_children(|child| {
        let mut builder = Md3SideSheet::new().width(150.0).content(content);
        if trailing {
            builder = builder.trailing();
        }
        let builder = if modal {
            builder.modal()
        } else {
            builder.standard()
        };
        sheet = builder.spawn(child, theme);
    });
    tag_sheet_parity_key(commands, stage, "containment-side-sheet", title);
    spawn_sheet_open_button(commands, stage, theme, sheet, title);
}

/// Where a sheet preview's drag-handle pill sits in its content column,
/// mirroring the Flutter gallery's `_ContainmentDragHandle` alignment
/// (`containment.dart:991-996` centred for bottom sheets,
/// `containment.dart:1179-1188` interior edge for side sheets).
#[derive(Clone, Copy)]
enum DragHandlePlacement {
    Centered,
    Start,
    End,
}

/// Spawns a sheet preview's content column: the keyed 32x4 (or 4x32) drag
/// handle pill above the title text.
///
/// Mirrors the Flutter gallery's hand-built preview content
/// (`_ContainmentDragHandle`, `containment.dart:1230-1273`): the pill itself
/// carries the `containment-drag-handle-Dismiss <title>` parity key (the
/// padded slot around it stays unkeyed), the bottom-sheet slot keeps the
/// 4/12 dp vertical rhythm and the side-sheet slot the 8 dp horizontal
/// rhythm.
///
/// The widget builders' own 48 dp handle buttons
/// (`Md3BottomSheet::drag_handle`, WP-6) centre the pill in a full-height
/// strip instead, which would move both the pill and the title away from the
/// Flutter gallery geometry, so the previews build the pill here and pass the
/// column via the builders' `content` slot.
fn spawn_sheet_preview_content(
    commands: &mut Commands,
    stage: Entity,
    theme: &Md3Theme,
    title: &str,
    placement: DragHandlePlacement,
) -> Entity {
    let scheme = theme.color_scheme();
    let content = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(stage),
        ))
        .id();
    let vertical = !matches!(placement, DragHandlePlacement::Centered);
    let slot_node = match placement {
        DragHandlePlacement::Centered => Node {
            width: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            padding: UiRect::new(Val::ZERO, Val::ZERO, Val::Px(4.0), Val::Px(12.0)),
            ..default()
        },
        DragHandlePlacement::Start => Node {
            align_self: AlignSelf::FlexStart,
            padding: UiRect::new(Val::Px(8.0), Val::Px(8.0), Val::ZERO, Val::ZERO),
            ..default()
        },
        DragHandlePlacement::End => Node {
            align_self: AlignSelf::FlexEnd,
            padding: UiRect::new(Val::Px(8.0), Val::Px(8.0), Val::ZERO, Val::ZERO),
            ..default()
        },
    };
    let slot = commands.spawn((slot_node, ChildOf(content))).id();
    let pill = commands
        .spawn((
            Md3SheetDragHandle,
            Node {
                width: Val::Px(if vertical {
                    BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP
                } else {
                    BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP
                }),
                height: Val::Px(if vertical {
                    BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP
                } else {
                    BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP
                }),
                border_radius: BorderRadius::all(Val::Px(BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP / 2.0)),
                ..default()
            },
            BackgroundColor(scheme.color(SemanticToken::OnSurfaceVariant)),
            ThemeBackgroundColor::new(SemanticToken::OnSurfaceVariant),
            Pickable::IGNORE,
            ChildOf(slot),
        ))
        .id();
    tag_sheet_parity_key(
        commands,
        pill,
        "containment-drag-handle",
        &format!("Dismiss {title}"),
    );
    spawn_themed_text(
        commands,
        content,
        theme,
        title,
        TypeScaleToken::TitleMedium,
        SemanticToken::OnSurface,
    );
    content
}

/// Spawns the hidden "Open …" fallback that appears once a sheet is closed.
///
/// Mirrors `_ContainmentBottomSheetStageState` /
/// `_ContainmentSideSheetStageState` in the Flutter gallery's containment
/// section: both stages swap the sheet for a centred `TextButton` labelled
/// `Open <title>` after the close transition, and pressing it animates the
/// sheet back in (`_controller.forward(from: 0)`).
/// [`open_sheet`](open_sheet) is the Bevy equivalent of that forward-from-zero
/// restart.
fn spawn_sheet_open_button(
    commands: &mut Commands,
    stage: Entity,
    theme: &Md3Theme,
    sheet: Entity,
    title: &str,
) {
    let layer = commands
        .spawn((
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                top: Val::ZERO,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            // Stack above the modal scrim layer (`Md3ZLayer::ModalScrim` =
            // local `ZIndex(3)`, spawn in `sheets_carousel.rs`): the layer is
            // revealed on `Md3Dismissed` while the scrim subtree still covers
            // the stage, and without the lift the blocking, hoverable scrim
            // intercepts every hover and press meant for the fallback button.
            ZIndex(4),
            ChildOf(stage),
        ))
        .id();
    // Dart's stage fallback buttons carry `_containmentBaselineButtonStyle`
    // (`minimumSize: Size(64, 48)`, `containment.dart:233`), so they paint
    // at 48 dp instead of the Baseline tier's 40 dp.
    let button = Md3CommonButton::new(format!("Open {title}"))
        .variant(Md3ButtonVariant::Text)
        .minimum_height_dp(Md3ButtonSize::Baseline.hit_target_dp())
        .spawn(commands, layer, theme);
    commands.entity(button).observe(
        move |_: On<Activate>, mut commands: Commands, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(layer) {
                node.display = Display::None;
            }
            open_sheet(&mut commands, sheet);
        },
    );

    // The sheet's close transition reports `Md3Dismissed` on the surface; reveal
    // the fallback button from that point on. Any (programmatic) reopen hides it
    // again so it never floats above the live sheet.
    commands
        .entity(sheet)
        .observe(move |_: On<Md3Dismissed>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(layer) {
                node.display = Display::Flex;
            }
        });
    commands
        .entity(sheet)
        .observe(move |_: On<Md3SheetOpened>, mut nodes: Query<&mut Node>| {
            if let Ok(mut node) = nodes.get_mut(layer) {
                node.display = Display::None;
            }
        });
}

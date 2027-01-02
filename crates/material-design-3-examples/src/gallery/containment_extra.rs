//! Gallery section: containment (lists, carousels, dividers, expansion
//! tiles, data table, steppers, and shared helpers).

use bevy::ecs::observer::On;
use bevy::ui::Overflow;

use bevy_ui_material::components::containment::{
    Md3DataRow, Md3DataTable, Md3DividerInset, Md3ExpansionTile, Md3ListItemIndex, Md3ListItemKind,
    Md3ListItemLines, Md3ListItemStyle, Md3ListItemTextColorTransition, Md3ListState, Md3Step,
    Md3StepState, Md3StepTapped, Md3Stepper, Md3StepperAxis, Md3StepperState,
};
use bevy_ui_material::core::events::Md3SelectionChanged;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::core::layout::{Md3LayoutSpec, Md3SizeMode};
use bevy_ui_material::core::states::{Md3Disabled, Md3Selected};
use bevy_ui_material::{ThemeTypography, TypeScaleToken};

use super::containment::tag_sheet_parity_key;
use super::shared::spawn_heading;
use super::*;

// ---------------------------------------------------------------------------
// Lists
// ---------------------------------------------------------------------------

/// Spawns the list preview with one-, two- and three-line items, slots and
/// states.
pub(super) fn spawn_lists(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_heading(
        commands,
        body,
        theme,
        "Lists",
        16.0,
        None,
        SemanticToken::OnSurface,
        8.0,
    );

    // The items live in one plain column carrying `Md3ListState`, so the
    // gallery observer registered by `spawn_list_item` owns the single
    // selection exactly like `Md3List`'s generated items do (the `Md3List`
    // builder itself only generates uniform "Item N" rows, which cannot
    // reproduce this section's mixed headlines/slots/dividers). The column
    // keeps the body column's 10 dp gap, so the layout is unchanged.
    let list = spawn_column(commands, body);
    commands.entity(list).insert(Md3ListState::with_selected(3));

    spawn_list_item(
        commands,
        list,
        theme,
        Md3ListItem::<()>::new()
            .headline("One-line item")
            .leading("●")
            .trailing("›")
            .index(0),
    );
    spawn_divider(commands, list, theme, Md3Divider::new());

    spawn_list_item(
        commands,
        list,
        theme,
        Md3ListItem::<()>::new()
            .lines(Md3ListItemLines::TwoLine)
            .headline("Two-line item")
            .supporting_text("Supporting text")
            .leading("●")
            .trailing("›")
            .index(1),
    );
    spawn_divider(
        commands,
        list,
        theme,
        Md3Divider::new().inset(Md3DividerInset::Inset),
    );

    spawn_list_item(
        commands,
        list,
        theme,
        Md3ListItem::<()>::new()
            .lines(Md3ListItemLines::ThreeLine)
            .headline("Three-line item")
            .supporting_text("Supporting text on the third line")
            .leading("●")
            .index(2),
    );

    spawn_list_item(
        commands,
        list,
        theme,
        Md3ListItem::<()>::new()
            .lines(Md3ListItemLines::TwoLine)
            .headline("Selected item")
            .supporting_text("Selected state")
            .leading("●")
            .selected(true)
            .index(3),
    );

    spawn_list_item(
        commands,
        list,
        theme,
        Md3ListItem::<()>::new()
            .headline("Disabled item")
            .leading("●")
            .disabled(true)
            .index(4),
    );

    spawn_list_item(
        commands,
        list,
        theme,
        Md3ListItem::<()>::new()
            .style(Md3ListItemStyle::Expressive)
            .kind(Md3ListItemKind::Segmented)
            .lines(Md3ListItemLines::TwoLine)
            .headline("Segmented item")
            .supporting_text("Expressive, segmented")
            .leading("●")
            .index(5),
    );
}

// ---------------------------------------------------------------------------
// Carousels
// ---------------------------------------------------------------------------

/// Spawns one carousel per layout: multi-browse, uncontained, hero and
/// full-screen.
pub(super) fn spawn_carousels(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_heading(
        commands,
        body,
        theme,
        "Carousel",
        16.0,
        None,
        SemanticToken::OnSurface,
        8.0,
    );

    let layouts = [
        ("Multi-browse", Md3CarouselLayout::MultiBrowse),
        ("Uncontained", Md3CarouselLayout::Uncontained),
        ("Hero", Md3CarouselLayout::Hero),
        ("Full-screen", Md3CarouselLayout::FullScreen),
    ];
    for (label, layout) in layouts {
        spawn_themed_text(
            commands,
            body,
            theme,
            label,
            TypeScaleToken::LabelMedium,
            SemanticToken::OnSurfaceVariant,
        );
        // Flutter keys the 150 dp `SizedBox` stage around `CarouselView`
        // (`containment.dart:1536-1545`), not the carousel widget itself,
        // so the parity key sits on a plain full-width 150 dp wrapper and
        // the carousel root stays unkeyed inside it (the R1a pattern the
        // horizontal stepper stage already follows).
        let stage = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(150.0),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                ChildOf(body),
            ))
            .id();
        tag_sheet_parity_key(commands, stage, "containment-carousel", label);
        let _carousel = spawn_carousel(
            commands,
            stage,
            theme,
            Md3Carousel::new(layout).items(5).height(150.0),
        );
    }
}

// ---------------------------------------------------------------------------
// Dividers
// ---------------------------------------------------------------------------

/// Spawns the full-width and inset divider previews.
pub(super) fn spawn_dividers(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_heading(
        commands,
        body,
        theme,
        "Dividers",
        16.0,
        None,
        SemanticToken::OnSurface,
        8.0,
    );

    spawn_themed_text(
        commands,
        body,
        theme,
        "Full-width divider",
        TypeScaleToken::LabelMedium,
        SemanticToken::OnSurfaceVariant,
    );
    spawn_divider(commands, body, theme, Md3Divider::new());

    spawn_themed_text(
        commands,
        body,
        theme,
        "Inset divider",
        TypeScaleToken::LabelMedium,
        SemanticToken::OnSurfaceVariant,
    );
    spawn_divider(
        commands,
        body,
        theme,
        Md3Divider::new().inset(Md3DividerInset::Inset),
    );
}

// ---------------------------------------------------------------------------
// Expansion tiles
// ---------------------------------------------------------------------------

/// Expansion tiles in every documented variant.
///
/// Mirrors `ExpansionTile` defaults: 56 dp header, 200 ms `easeIn`
/// expand/collapse, `onSurface` title, `onSurfaceVariant` subtitle and
/// `onSurfaceVariant → primary` chevron. The children are `bodyMedium` rows with
/// an 8 dp gap and no extra padding.
pub(super) fn spawn_expansion_tiles(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_heading(
        commands,
        body,
        theme,
        "Expansion tiles",
        16.0,
        None,
        SemanticToken::OnSurface,
        8.0,
    );

    spawn_expansion_tile(
        commands,
        body,
        theme,
        Md3ExpansionTile::new("Collapsed tile")
            .child("Collapsed row one")
            .child("Collapsed row two"),
        "Collapsed tile",
    );

    spawn_expansion_tile(
        commands,
        body,
        theme,
        Md3ExpansionTile::new("Initially expanded")
            .subtitle("Open on first frame")
            .initially_expanded(true)
            .child("Expanded row one")
            .child("Expanded row two"),
        "Initially expanded",
    );

    spawn_expansion_tile(
        commands,
        body,
        theme,
        Md3ExpansionTile::new("Leading icon")
            .subtitle("Supporting text")
            .leading("●")
            .child("Leading row one"),
        "Leading icon",
    );

    spawn_expansion_tile(
        commands,
        body,
        theme,
        Md3ExpansionTile::new("Disabled tile")
            .subtitle("Unavailable state")
            .disabled(true)
            .child("Disabled row"),
        "Disabled tile",
    );
}

// ---------------------------------------------------------------------------
// Data table
// ---------------------------------------------------------------------------

/// A data table with a text column, two numeric columns, a sort indicator and a
/// selected row.
///
/// The table starts sorted by the first column in ascending order.
pub(super) fn spawn_data_table(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_heading(
        commands,
        body,
        theme,
        "Data table",
        16.0,
        None,
        SemanticToken::OnSurface,
        8.0,
    );

    let table = spawn_data_table_builder(
        commands,
        body,
        theme,
        Md3DataTable::new()
            .column("Dish")
            .numeric_column("Calories")
            .numeric_column("Fat (g)")
            .row(["Cupcake", "305", "5"])
            .row(["Eclair", "262", "16"])
            .row_spec(Md3DataRow::new(["Yoghurt", "159", "6"]).selected(true))
            .row(["Pudding", "237", "9"])
            .sort(0, true),
    );
    commands
        .entity(table)
        .insert(ParityKey("containment-data-table"));
}

// ---------------------------------------------------------------------------
// Steppers
// ---------------------------------------------------------------------------

/// Vertical and horizontal steppers covering every step state.
///
/// The vertical stepper shows all five states (`Indexed`, `Editing`,
/// `Complete`, `Error`, `Disabled`) with the editing step active. The
/// horizontal stepper shows `Indexed`, `Editing` (active) and `Complete`; the
/// narrower three-step header keeps the row inside the 420 dp breakpoint.
pub(super) fn spawn_steppers(commands: &mut Commands, body: Entity, theme: &Md3Theme) {
    spawn_heading(
        commands,
        body,
        theme,
        "Stepper",
        16.0,
        None,
        SemanticToken::OnSurface,
        8.0,
    );

    spawn_themed_text(
        commands,
        body,
        theme,
        "Vertical stepper",
        TypeScaleToken::LabelMedium,
        SemanticToken::OnSurfaceVariant,
    );
    // Flutter wraps the vertical `Stepper` in a keyed `KeyedSubtree`
    // (`containment.dart:2151-2153`) and keys the `Stepper` itself
    // `containment-stepper-body-vertical` (`:2126`), so the outer key
    // sits on a plain natural-height wrapper around the stepper.
    let vertical_stage = spawn_fixed_stage_auto(commands, body);
    let vertical = spawn_stepper(
        commands,
        vertical_stage,
        theme,
        Md3Stepper::new()
            // The Flutter gallery hides the controls through an empty
            // `controlsBuilder` (`containment.dart:2141-2142`), so the
            // Rust side hides its default row to keep the matched pair.
            .show_controls(false)
            .current_step(1)
            .step(
                Md3Step::new("Indexed")
                    .subtitle("Step number only")
                    .content("Indexed step content"),
            )
            .step(
                Md3Step::new("Editing")
                    .subtitle("Active step")
                    .content("Vertical step content")
                    .state(Md3StepState::Editing)
                    .active(true),
            )
            .step(
                Md3Step::new("Complete")
                    .content("Complete step content")
                    .state(Md3StepState::Complete),
            )
            .step(
                Md3Step::new("Error")
                    .content("Error step content")
                    .state(Md3StepState::Error)
                    // Flutter's gallery overrides the marker via
                    // `stepIconBuilder` and returns `Text('!')` for the
                    // error state (`containment.dart:2032, 2146-2147`), so
                    // the marker is the text `!`, not the crate's default
                    // `warning` icon glyph.
                    .marker_text("!"),
            )
            .step(
                Md3Step::new("Disabled")
                    .content("Disabled step content")
                    .state(Md3StepState::Disabled),
            ),
    );
    tag_sheet_parity_key(commands, vertical_stage, "containment-stepper", "vertical");
    tag_sheet_parity_key(commands, vertical, "containment-stepper-body", "vertical");

    spawn_themed_text(
        commands,
        body,
        theme,
        "Horizontal stepper",
        TypeScaleToken::LabelMedium,
        SemanticToken::OnSurfaceVariant,
    );
    // The crate lays the horizontal header out at its natural height (52 dp
    // marker + label, 68 dp content). Flutter's `Stepper` always reserves a
    // 72 dp icon row plus 24 dp padding above the content, so both galleries
    // pin the block to the same 188 dp stage to keep the section flow equal.
    // Flutter keys the `KeyedSubtree` inside that 188 dp `SizedBox`
    // (`containment.dart:2160-2169`), so the key sits on the stage, not on
    // the 140 dp stepper root.
    let stage = spawn_fixed_stage(commands, body, 188.0);
    let horizontal = spawn_stepper(
        commands,
        stage,
        theme,
        Md3Stepper::new()
            .show_controls(false)
            .axis(Md3StepperAxis::Horizontal)
            .current_step(1)
            .step(Md3Step::new("Indexed").content("Indexed step content"))
            .step(
                Md3Step::new("Editing")
                    .content("Horizontal step content")
                    .state(Md3StepState::Editing)
                    .active(true),
            )
            .step(
                Md3Step::new("Complete")
                    .content("Complete step content")
                    .state(Md3StepState::Complete),
            ),
    );
    tag_sheet_parity_key(commands, stage, "containment-stepper", "horizontal");
    // Flutter keys the `Stepper` itself `containment-stepper-body-horizontal`
    // (`containment.dart:2126`) and it fills the 188 dp `SizedBox` (the
    // horizontal content area is `Expanded`), where the crate root keeps
    // its natural 140 dp height; grow it to the stage height instead.
    tag_sheet_parity_key(
        commands,
        horizontal,
        "containment-stepper-body",
        "horizontal",
    );
    // The layout-spec sync owns the root `Node` height, so the 188 dp
    // stage height goes through the spec instead of a one-off `Node` edit
    // (which the sync overwrote back to the natural 140 dp).
    commands
        .entity(horizontal)
        .entry::<Md3LayoutSpec>()
        .and_modify(|mut spec| {
            spec.height = Md3SizeMode::Fixed(188.0);
        });
}

/// Spawns a full-width, natural-height column stage (the vertical
/// stepper's `KeyedSubtree` wrapper, which sizes to the stepper inside).
fn spawn_fixed_stage_auto(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Spawns a themed type-scale text child.
pub(super) fn spawn_themed_text(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    text: impl Into<String>,
    type_token: TypeScaleToken,
    color_token: SemanticToken,
) {
    let style = type_token.style();
    commands.spawn((
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(style.size_sp)),
            ..default()
        },
        TextColor(theme.color_scheme().color(color_token)),
        ThemeTextColor::new(color_token),
        ThemeTypography::new(type_token),
        ChildOf(parent),
    ));
}

/// Spawns a right-aligned, wrapping action row.
pub(super) fn spawn_end_row(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexEnd,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a fixed-size preview stage that clips absolutely positioned
/// surfaces such as modal scrims and docked sheets.
pub(super) fn spawn_stage(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    height: f32,
) -> Entity {
    let scheme = theme.color_scheme();
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(height),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(scheme.surface_container_highest),
            ThemeBackgroundColor::new(SemanticToken::SurfaceContainerHighest),
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a card builder into `parent`.
pub(super) fn spawn_card(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    card: Md3Card<()>,
) -> Entity {
    let mut entity = Entity::PLACEHOLDER;
    commands.entity(parent).with_children(|child| {
        entity = card.spawn(child, theme);
    });
    entity
}

/// Spawns a list item builder into `parent` and wires its selection observer.
///
/// Directly spawned items get no observer from the crate (only
/// `Md3List::spawn_generated_item` registers one), so the gallery registers
/// the same pattern here: the parent column owns [`Md3ListState`].
fn spawn_list_item(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    item: Md3ListItem<()>,
) -> Entity {
    let mut entity = Entity::PLACEHOLDER;
    commands.entity(parent).with_children(|child| {
        entity = item.spawn(child, theme);
    });
    commands
        .entity(entity)
        .observe(on_gallery_list_item_activated);
    entity
}

/// Gallery twin of the crate's list-item activation observer.
///
/// Mirrors `on_md3_list_item_activated` in `lists.rs`: moves the owning
/// column's [`Md3ListState`] selection to the activated item, mirrors
/// [`Md3Selected`] and [`Md3InteractionState::selected`] onto every indexed
/// sibling, repaints their texts, and emits [`Md3SelectionChanged`]. Disabled
/// items ignore activation, and re-selecting the current index is a no-op
/// (Flutter's `containment.dart:1297` guard).
fn on_gallery_list_item_activated(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    indices: Query<&Md3ListItemIndex>,
    children: Query<&Children>,
    disabled: Query<(), With<Md3Disabled>>,
    mut lists: Query<&mut Md3ListState>,
    mut interactions: Query<&mut Md3InteractionState>,
    mut texts: Query<(&mut TextColor, &mut ThemeTextColor)>,
    theme: Res<Md3Theme>,
    mut commands: Commands,
) {
    let item = activate.entity;
    if disabled.get(item).is_ok() {
        return;
    }
    let Ok(index) = indices.get(item).map(|index| index.0) else {
        return;
    };
    let Ok(parent) = parents.get(item) else {
        return;
    };
    let list = parent.parent();
    let Ok(mut state) = lists.get_mut(list) else {
        return;
    };
    if !state.select(index) {
        return;
    }

    let siblings: Vec<Entity> = children
        .get(list)
        .map_or_else(|_| Vec::new(), |children| children.iter().collect());
    for sibling in siblings {
        let Ok(sibling_index) = indices.get(sibling).map(|index| index.0) else {
            continue;
        };
        let selected = sibling_index == index;
        if let Ok(mut interaction) = interactions.get_mut(sibling) {
            interaction.selected = selected;
        }
        if selected {
            commands.entity(sibling).insert(Md3Selected);
        } else {
            commands.entity(sibling).remove::<Md3Selected>();
        }
        repaint_gallery_list_item(
            sibling,
            selected,
            &theme,
            &children,
            &mut texts,
            &mut commands,
        );
    }

    commands.trigger(Md3SelectionChanged {
        entity: list,
        index,
    });
}

/// Repaints one gallery list item's texts for a selection change.
///
/// The crate's role markers are private, so the roles are recovered from the
/// item's child structure instead: direct text children are the
/// leading/trailing slots, and the single content column's texts are the
/// headline (first) and supporting text (second).
///
/// Disabled items carry no [`ThemeTextColor`] mirror, so their tinted texts
/// are skipped, exactly like the crate repaint.
fn repaint_gallery_list_item(
    item: Entity,
    selected: bool,
    theme: &Md3Theme,
    children: &Query<&Children>,
    texts: &mut Query<(&mut TextColor, &mut ThemeTextColor)>,
    commands: &mut Commands,
) {
    let Ok(item_children) = children.get(item) else {
        return;
    };
    let item_children: Vec<Entity> = item_children.iter().collect();
    for child in item_children {
        // The Flutter demo's slot colour is `onSurfaceVariant` in both
        // states (`containment.dart` › `_ContainmentListEntry.slotColor`);
        // only the headline/supporting texts turn `primary` on selection,
        // and the tile background never changes.
        let slot_token = SemanticToken::OnSurfaceVariant;
        if repaint_gallery_list_text(child, slot_token, theme, texts, commands) {
            continue;
        }
        if let Ok(column_children) = children.get(child) {
            for (position, grandchild) in column_children.iter().enumerate() {
                let token = if selected {
                    SemanticToken::Primary
                } else if position == 0 {
                    SemanticToken::OnSurface
                } else {
                    SemanticToken::OnSurfaceVariant
                };
                repaint_gallery_list_text(grandchild, token, theme, texts, commands);
            }
        }
    }
}

/// Retargets one text node's theme token, planting the crate's 200 ms
/// selection colour transition when the painted colour differs. Returns
/// `false` when `entity` is not a theme-mirrored text (a container, or a
/// disabled item's tinted text).
fn repaint_gallery_list_text(
    entity: Entity,
    token: SemanticToken,
    theme: &Md3Theme,
    texts: &mut Query<(&mut TextColor, &mut ThemeTextColor)>,
    commands: &mut Commands,
) -> bool {
    let Ok((mut color, mut theme_color)) = texts.get_mut(entity) else {
        return false;
    };
    theme_color.0 = token;
    let target = theme.color_scheme().color(token);
    if color.0 != target {
        let current = color.0;
        commands
            .entity(entity)
            .insert(Md3ListItemTextColorTransition::new(current, target));
    } else {
        color.0 = target;
    }
    true
}

/// Spawns a divider builder into `parent`.
fn spawn_divider(commands: &mut Commands, parent: Entity, theme: &Md3Theme, divider: Md3Divider) {
    commands.entity(parent).with_children(|child| {
        let _ = divider.spawn(child, theme);
    });
}

/// Spawns a carousel builder into `parent`.
fn spawn_carousel(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    carousel: Md3Carousel,
) -> Entity {
    let mut entity = Entity::PLACEHOLDER;
    commands.entity(parent).with_children(|child| {
        entity = carousel.spawn(child, theme);
    });
    entity
}

/// Spawns an expansion-tile builder into `parent`.
///
/// Pins the gallery metrics the Flutter tile helper pins
/// (`containment.dart:1715,1749`): every header's target height is the
/// one-line 56 dp row even with a subtitle packed into the title column
/// (`minTileHeight: _headerHeight`), and body rows carry the 8 dp gap
/// the Dart helper puts between them (`SizedBox(height: 8)`).
fn spawn_expansion_tile(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    tile: Md3ExpansionTile,
    title: &str,
) {
    let tile = tile.min_tile_height(56.0).children_gap(8.0);
    let mut entity = Entity::PLACEHOLDER;
    commands.entity(parent).with_children(|child| {
        entity = tile.spawn(child, theme);
    });
    tag_sheet_parity_key(commands, entity, "containment-expansion", title);
}

/// Spawns a data-table builder into `parent`.
fn spawn_data_table_builder(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    table: Md3DataTable,
) -> Entity {
    let mut entity = Entity::PLACEHOLDER;
    commands.entity(parent).with_children(|child| {
        entity = table.spawn(child, theme);
    });
    entity
}

/// Spawns a stepper builder into `parent`.
fn spawn_stepper(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    stepper: Md3Stepper,
) -> Entity {
    let mut entity = Entity::PLACEHOLDER;
    commands.entity(parent).with_children(|child| {
        entity = stepper.spawn(child, theme);
    });
    // The stepper only reports a header tap; the app selects the step.
    commands.entity(entity).observe(
        |tapped: On<Md3StepTapped>, mut steppers: Query<&mut Md3StepperState>| {
            if let Ok(mut state) = steppers.get_mut(tapped.entity) {
                state.go_to(tapped.index);
            }
        },
    );
    entity
}

/// Spawns a full-width column of a fixed height.
///
/// Used for the horizontal-stepper stage; the contained stepper keeps its
/// natural height at the top of the stage.
fn spawn_fixed_stage(commands: &mut Commands, parent: Entity, height: f32) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(height),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

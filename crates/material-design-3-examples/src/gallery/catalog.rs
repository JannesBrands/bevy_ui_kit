//! Base primitives catalog (bevy_ui_foundation): first-wave cards.

use super::catalog_cards::{
    spawn_display_motion_card, spawn_input_overlays_card, spawn_layout_boxes_card,
    spawn_scroll_paging_card,
};
use super::*;

// ---------------------------------------------------------------------------
// Base primitives catalog (bevy_ui_foundation)
// ---------------------------------------------------------------------------

/// Spawns the base-primitives catalog section with all of its demo cards.
pub(super) fn spawn_primitives_catalog(
    commands: &mut Commands,
    root: Entity,
    theme: &Md3Theme,
    images: &DemoImages,
) -> Entity {
    let scheme = theme.color_scheme();

    let section = Column::new()
        .w_full()
        .gap(12.0)
        .padding(16.0)
        .rounded(16.0)
        .bg(scheme.surface_container_low)
        .border(1.0, scheme.outline_variant)
        // Flutter's `_PrimitivesCatalog` uses `CrossAxisAlignment.stretch`; the
        // cards wrap, while every text line starts at the card's leading edge.
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(commands, Some(root));
    commands.entity(section).insert(GalleryTopBand);

    let _title = UiText::new("Base Primitives Catalog")
        .size(theme.scaled_sp(20.0))
        .color(scheme.on_surface)
        .spawn_into(commands, Some(section));
    // Flutter's `_PrimitivesCatalog` heading is `fontSize: 20, w500`.
    commands.entity(_title).insert(GalleryTextWeight(500));

    let mut cards = Row::new().w_full().gap(16.0);
    cards.style_mut().flex_wrap = FlexWrap::Wrap;
    cards.style_mut().align_items = AlignItems::FlexStart;
    let cards = cards.spawn_into(commands, Some(section));
    // The measured width of this row drives the synced card column widths
    // in `sync_preview_width` (Flutter's `LayoutBuilder` equivalent).
    commands.entity(cards).insert(PrimitiveCardsRow);

    spawn_layout_card(commands, cards, theme);
    spawn_scroll_card(commands, cards, theme);
    spawn_motion_card(commands, cards, theme);
    spawn_layout_boxes_card(commands, cards, theme);
    spawn_display_motion_card(commands, cards, theme, images);
    spawn_scroll_paging_card(commands, cards, theme);
    spawn_input_overlays_card(commands, cards, theme);
    section
}

/// Spawns a titled primitive card with the shared fixed-column styling.
pub(super) fn spawn_primitive_card(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    title: &str,
) -> Entity {
    let scheme = theme.color_scheme();
    let mut card = Column::new()
        // Flutter's `_PrimitiveCard` has no implicit spacing: the caption
        // widgets carry their own 8/4 padding and every larger gap is an
        // explicit `SizedBox`. Its `CrossAxisAlignment.start` left-aligns all
        // card content.
        .padding(12.0)
        .rounded(12.0)
        .bg(scheme.surface_container)
        .border(1.0, scheme.outline_variant)
        .cross_axis_alignment(CrossAxisAlignment::Start);
    let style = card.style_mut();
    // Fixed column width, like Flutter's `SizedBox(width: cardWidth)` around
    // every `_PrimitiveCard`: `sync_preview_width` replaces the basis below
    // with the `_columnsFor(width, 320)` column width measured from the wrap
    // row, so a lone last-row card keeps its column width instead of growing
    // across the row (the old `flex_basis: 30%` + `flex_grow: 1.0` stretched
    // "Input & Overlays" to full row width). The 320 px basis is only the
    // first-frame value before that sync runs.
    style.width = Val::Auto;
    style.flex_grow = 0.0;
    style.flex_shrink = 0.0;
    style.flex_basis = Val::Px(PRIMITIVE_CARD_MIN_WIDTH_PX);
    // Flutter's `SizedBox(width: cardWidth)` is tight: the card is exactly
    // the column width even when a child's min-content is wider (the
    // OverflowBar "Wrap" row). An automatic minimum would let that
    // content inflate the card and defeat the bar's overflow switch.
    style.min_width = Val::Px(0.0);
    style.max_width = Val::Percent(100.0);
    let card = card.spawn_into(commands, Some(parent));
    commands.entity(card).insert(PrimitiveCard);

    let _title = UiText::new(title)
        .size(theme.scaled_sp(14.0))
        .color(scheme.on_surface)
        .spawn_into(commands, Some(card));
    // Flutter's `_PrimitiveCard` title is `fontSize: 14, w500`.
    commands.entity(_title).insert(GalleryTextWeight(500));
    spawn_vertical_gap(commands, card, 10.0);
    card
}

/// Spawns an explicit vertical gap node (Flutter's `SizedBox(height:)`).
pub(super) fn spawn_vertical_gap(commands: &mut Commands, parent: Entity, height: f32) -> Entity {
    commands
        .spawn((
            Node {
                height: Val::Px(height),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a caption label with Flutter's 8/4 top and bottom padding.
pub(super) fn spawn_primitive_caption(
    commands: &mut Commands,
    parent: Entity,
    scheme: &Md3ColorScheme,
    theme: &Md3Theme,
    text: &str,
) {
    // `_Caption` in main.dart is `Padding(top: 8, bottom: 4)`; the padding
    // belongs to the caption box, not the card, so the following swatch or
    // list starts 4 px below the text instead of 10 px.
    let holder = commands
        .spawn((
            Node {
                padding: UiRect {
                    top: Val::Px(8.0),
                    bottom: Val::Px(4.0),
                    ..default()
                },
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let _caption = UiText::new(text)
        .size(theme.scaled_sp(11.0))
        .color(scheme.on_surface_variant)
        .spawn_into(commands, Some(holder));
}

/// Spawns the layout and display card: row, column, stack, grid, clipping and opacity.
fn spawn_layout_card(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let scheme = theme.color_scheme();
    let card = spawn_primitive_card(commands, parent, theme, "Layout & Display");

    spawn_primitive_caption(commands, card, &scheme, theme, "Row");
    let row = Row::new().gap(8.0).spawn_into(commands, Some(card));
    for color in [scheme.primary, scheme.secondary, scheme.tertiary] {
        let _box = Container::new()
            .size_px(34.0, 34.0)
            .rounded(8.0)
            .bg(color)
            .spawn_into(commands, Some(row));
    }

    spawn_primitive_caption(commands, card, &scheme, theme, "Column");
    // Flutter stacks the two `Text` lines directly (no `SizedBox`), so their
    // 20/14 line boxes touch. The inner column must start-align its cross
    // axis (the card column stretches in Flutter): the primitives default
    // centers each line within the widest one, indenting the shorter first
    // line.
    let column = Column::new()
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(commands, Some(card));
    let _first = UiText::new("Column · erste Zeile")
        .size(theme.scaled_sp(11.0))
        .color(scheme.on_surface)
        .spawn_into(commands, Some(column));
    let _second = UiText::new("Column · zweite Zeile")
        .size(theme.scaled_sp(11.0))
        .color(scheme.on_surface_variant)
        .spawn_into(commands, Some(column));

    spawn_primitive_caption(commands, card, &scheme, theme, "Stack + Positioned badge");
    let stack = Stack::new()
        .size_px(220.0, 84.0)
        .rounded(10.0)
        .bg(scheme.surface_container_highest)
        .spawn_into(commands, Some(card));

    let layer = Container::new()
        .size_px(150.0, 48.0)
        .rounded(8.0)
        .bg(scheme.primary_container)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("Stack-Layer")
                .size(theme.scaled_sp(11.0))
                .color(scheme.on_primary_container),
        );
    let _layer = Positioned::new()
        .left(Val::Px(14.0))
        .top(Val::Px(18.0))
        .child(layer)
        .spawn_into(commands, Some(stack));

    // The 11 px label sits 1 px high in Bevy's text layout (baseline snap
    // at small sizes; Flutter centres it optically). A 2 px top margin
    // shifts the glyph down by 1 px once centering accounts for the margin
    // box, matching Flutter's centred `3`.
    let mut badge_label = UiText::new("3")
        .size(theme.scaled_sp(11.0))
        .color(scheme.on_error);
    badge_label.style_mut().margin.top = Val::Px(theme.scaled_sp(2.0));
    let badge = Container::new()
        .size_px(22.0, 22.0)
        .rounded(11.0)
        .bg(scheme.error)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(badge_label);
    let _badge = Positioned::new()
        .top(Val::Px(8.0))
        .right(Val::Px(8.0))
        .child(badge)
        .spawn_into(commands, Some(stack));

    spawn_primitive_caption(commands, card, &scheme, theme, "Grid(3)");
    let grid = Grid::new(3)
        .w_full()
        .gap(6.0)
        .spawn_into(commands, Some(card));
    let cell_colors = [
        scheme.primary_container,
        scheme.secondary_container,
        scheme.tertiary_container,
    ];
    for index in 0..6_usize {
        let number = index + 1;
        let cell = Container::new()
            .h_px(26.0)
            .rounded(6.0)
            .bg(cell_colors[index % cell_colors.len()])
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center)
            .child(
                UiText::new(format!("{number}"))
                    .size(theme.scaled_sp(11.0))
                    .color(scheme.on_surface),
            );
        let _cell = cell.spawn_into(commands, Some(grid));
    }

    // `_LayoutCard` separates the grid from the divider with `SizedBox(10)`.
    spawn_vertical_gap(commands, card, 10.0);
    let _divider =
        Divider::horizontal(1.0, scheme.outline_variant).spawn_into(commands, Some(card));

    spawn_primitive_caption(commands, card, &scheme, theme, "ClipRRect");
    let clip = ClipRRect::new(12.0)
        .backdrop_color(scheme.surface_container)
        .size_px(240.0, 44.0)
        .spawn_into(commands, Some(card));
    let mut strip = Row::new().gap(0.0);
    strip.style_mut().width = Val::Px(240.0);
    strip.style_mut().height = Val::Px(44.0);
    let strip = strip.spawn_into(commands, Some(clip));
    for color in [
        scheme.primary,
        scheme.secondary,
        scheme.tertiary,
        scheme.error,
    ] {
        let mut swatch = Container::new().bg(color);
        swatch.style_mut().width = Val::Px(60.0);
        swatch.style_mut().height = Val::Px(44.0);
        let _swatch = swatch.spawn_into(commands, Some(strip));
    }

    spawn_primitive_caption(commands, card, &scheme, theme, "Opacity");
    let opacity_row = Row::new()
        .gap(8.0)
        .align_items(AlignItems::Center)
        .spawn_into(commands, Some(card));
    let _solid = Container::new()
        .size_px(40.0, 22.0)
        .rounded(8.0)
        .bg(scheme.primary)
        .spawn_into(commands, Some(opacity_row));
    let _dimmed = Opacity::new(0.35)
        .child(
            Container::new()
                .size_px(40.0, 22.0)
                .rounded(8.0)
                .bg(scheme.primary),
        )
        .spawn_into(commands, Some(opacity_row));
    let _label = UiText::new("35 %")
        .size(theme.scaled_sp(11.0))
        .color(scheme.on_surface_variant)
        .spawn_into(commands, Some(opacity_row));
}

/// Spawns the scrolling card with a plain `ScrollView` and a virtualized list.
fn spawn_scroll_card(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let scheme = theme.color_scheme();
    let card = spawn_primitive_card(commands, parent, theme, "Scroll & Virtualisierung");

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "ScrollView · 12 Zeilen, Mausrad",
    );
    // Flutter wraps the list in a clipped `surfaceContainerLow` box with an
    // 8 px radius and shows no idle scrollbar; the rows themselves are
    // transparent and keep Flutter's 26 px `itemExtent`.
    let viewport = Container::new()
        .w_full()
        .bg(scheme.surface_container_low)
        .rounded(8.0)
        .spawn_into(commands, Some(card));
    let view = ScrollView::vertical()
        .w_full()
        .h_px(110.0)
        .show_scrollbar(false)
        .extents(Vec2::new(280.0, 110.0), Vec2::new(280.0, 12.0 * 26.0))
        .spawn_into(commands, Some(viewport));
    for index in 0..12_usize {
        let number = index + 1;
        let mut row = Container::new()
            .w_full()
            .h_px(26.0)
            .padding_xy(8.0, 4.0)
            .align_items(AlignItems::Center);
        // A flex item may shrink below its height; pin the fixed 26 px
        // `itemExtent` so the viewport reveals four full rows like Flutter.
        row.style_mut().min_height = Val::Px(26.0);
        row.style_mut().flex_shrink = 0.0;
        let row = row.spawn_into(commands, Some(view));
        let _label = UiText::new(format!("Scroll-Zeile {number}"))
            .size(theme.scaled_sp(11.0))
            .color(scheme.on_surface)
            .spawn_into(commands, Some(row));
    }

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "VirtualListView · 1.000 Einträge",
    );
    let (row_a, row_b, text_color) = (
        scheme.surface_container_high,
        scheme.surface_container,
        scheme.on_surface,
    );
    let text_size = theme.scaled_sp(11.0);
    let list_frame = Container::new()
        .w_full()
        .bg(scheme.surface_container_low)
        .rounded(8.0)
        .spawn_into(commands, Some(card));
    let list = VirtualListView::new(
        VIRTUAL_ITEM_COUNT,
        26.0,
        160.0,
        move |index, commands, parent| {
            let background = if index % 2 == 0 { row_a } else { row_b };
            let row = Container::new()
                .w_full()
                .h_px(26.0)
                .padding_xy(8.0, 4.0)
                .bg(background)
                .align_items(AlignItems::Center)
                .spawn_into(commands, Some(parent));
            let number = index + 1;
            let _label = UiText::new(format!("Eintrag {number:04}"))
                .size(text_size)
                .color(text_color)
                .spawn_into(commands, Some(row));
            row
        },
    )
    .w_full()
    .h_px(160.0);
    let list = list.spawn_into(commands, Some(list_frame));
    commands
        .entity(list)
        .insert((DemoVirtualList, ParityKey("gallery-virtual-list")));

    // `SizedBox(height: 8)` then the `primaryContainer` pill footer.
    spawn_vertical_gap(commands, card, 8.0);
    let mut pill = Container::new()
        .padding_xy(8.0, 4.0)
        .rounded(999.0)
        .bg(scheme.primary_container);
    pill.style_mut().align_self = AlignSelf::FlexStart;
    let pill = pill.spawn_into(commands, Some(card));
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(11.0)),
            ..default()
        },
        TextColor(scheme.on_primary_container),
        ReactiveText::<VirtualDemoStats>::new(|_stats| "1.000 Einträge virtualisiert".to_string()),
        ChildOf(pill),
    ));
}

/// Spawns the motion card demonstrating animated boxes, opacity and reactive text.
fn spawn_motion_card(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let scheme = theme.color_scheme();
    let card = spawn_primitive_card(commands, parent, theme, "Motion & Reactive");

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "AnimatedBox · Spring-Größe und -Farbe",
    );
    let stage = Row::new()
        .gap(12.0)
        .align_items(AlignItems::Center)
        .spawn_into(commands, Some(card));
    let animated = AnimatedBox::new_spring(SpringDescription::new(1.0, 300.0, 32.0))
        .size_px(56.0, 56.0)
        .rounded(14.0)
        .bg(scheme.primary)
        .spawn_into(commands, Some(stage));
    commands.entity(animated).insert(DemoAnimatedBox);
    commands.spawn((
        DemoMotionLabel,
        Text::new("collapse"),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(11.0)),
            ..default()
        },
        TextColor(scheme.on_surface_variant),
        ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
        ChildOf(stage),
    ));

    spawn_primitive_caption(commands, card, &scheme, theme, "AnimatedOpacity · Puls");
    let fade = AnimatedOpacity::new_spring(0.35, SpringDescription::new(1.0, 300.0, 32.0))
        .size_px(140.0, 48.0)
        .rounded(12.0)
        .bg(scheme.secondary_container)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("Fade")
                .size(theme.scaled_sp(11.0))
                .color(scheme.on_secondary_container),
        )
        .spawn_into(commands, Some(card));
    commands.entity(fade).insert(DemoAnimatedOpacity);

    // `SizedBox(height: 8)` before the reactive status line.
    spawn_vertical_gap(commands, card, 8.0);
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(11.0)),
            ..default()
        },
        TextColor(scheme.primary),
        ReactiveText::<MotionDemo>::new(|demo| {
            let pulses = demo.pulses;
            let elapsed = demo.elapsed_secs;
            format!("ReactiveText · {pulses} Pulse · {elapsed} s Laufzeit")
        }),
        ChildOf(card),
    ));

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "Reduced Motion lässt alle Federn sofort einrasten.",
    );
}

//! Base primitives catalog: Wave-6/7 cards.

use super::catalog::{spawn_primitive_caption, spawn_primitive_card};
use super::*;

// ---------------------------------------------------------------------------
// Wave-7 primitive cards (layout boxes, display/motion, paging, input/overlays)
// ---------------------------------------------------------------------------

/// Builds a small rounded demo tile with an optional centered 11 sp label.
fn demo_tile_element(
    theme: &Md3Theme,
    width: f32,
    height: f32,
    radius: f32,
    bg: Color,
    label: Option<(&str, Color)>,
) -> Container {
    let mut tile = Container::new()
        .w_px(width)
        .h_px(height)
        .rounded(radius)
        .bg(bg)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center);
    if let Some((text, color)) = label {
        tile = tile.child(UiText::new(text).size(theme.scaled_sp(11.0)).color(color));
    }
    tile
}

/// Spawns a small rounded demo tile with an optional centered 11 sp label.
fn spawn_demo_tile(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    width: f32,
    height: f32,
    radius: f32,
    bg: Color,
    label: Option<(&str, Color)>,
) -> Entity {
    demo_tile_element(theme, width, height, radius, bg, label).spawn_into(commands, Some(parent))
}

/// Spawns a fixed-width `OverflowBar` pill.
fn spawn_demo_pill(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    width: f32,
    bg: Color,
    fg: Color,
    label: &str,
) {
    let mut pill = Container::new()
        .w_px(width)
        .h_px(28.0)
        .rounded(999.0)
        .bg(bg)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center);
    // `update_overflow_bars_system` measures the authored child widths; keep
    // them from shrinking while the bar is still in its horizontal layout.
    pill.style_mut().flex_shrink = 0.0;
    pill.child(UiText::new(label).size(theme.scaled_sp(11.0)).color(fg))
        .spawn_into(commands, Some(parent));
}

/// Builds one `Table` cell with the same 26 px height and padding as Flutter.
fn demo_table_cell(theme: &Md3Theme, text: &str, bg: Color, fg: Color) -> Container {
    Container::new()
        .h_px(26.0)
        .padding_xy(6.0, 0.0)
        .bg(bg)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Start)
        .child(UiText::new(text).size(theme.scaled_sp(11.0)).color(fg))
}

/// Spawns one fixed-height scroll row (26 px, Flutter's `itemExtent`).
fn spawn_paging_row(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    scheme: &Md3ColorScheme,
    label: String,
    background: Option<Color>,
) {
    let mut row = Container::new()
        .w_full()
        .h_px(26.0)
        .padding_xy(8.0, 0.0)
        .align_items(AlignItems::Center);
    if let Some(bg) = background {
        row = row.bg(bg);
    }
    // A flex item may shrink below its height; pin the fixed 26 px
    // `itemExtent` so the viewport reveals whole rows like Flutter.
    row.style_mut().min_height = Val::Px(26.0);
    row.style_mut().flex_shrink = 0.0;
    let row = row.spawn_into(commands, Some(parent));
    UiText::new(label)
        .size(theme.scaled_sp(11.0))
        .color(scheme.on_surface)
        .spawn_into(commands, Some(row));
}

/// Spawns the layout-box card: constraints, fractional sizing, visibility, table and
/// `OverflowBar`.
pub(super) fn spawn_layout_boxes_card(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let scheme = theme.color_scheme();
    let card = spawn_primitive_card(commands, parent, theme, "Layout-Boxen & Table");

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "ConstrainedBox · tight 180 × 40",
    );
    ConstrainedBox::new(BoxConstraints::tight(180.0, 40.0))
        .child(
            Container::new()
                .w_full()
                .h_full()
                .rounded(8.0)
                .bg(scheme.primary_container)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(
                    UiText::new("tight 180 × 40")
                        .size(theme.scaled_sp(11.0))
                        .color(scheme.on_primary_container),
                ),
        )
        .spawn_into(commands, Some(card));

    spawn_primitive_caption(commands, card, &scheme, theme, "LimitedBox · max 200 × 40");
    LimitedBox::new(200.0, 40.0)
        .child(
            Container::new()
                .w_px(200.0)
                .h_px(40.0)
                .rounded(8.0)
                .bg(scheme.secondary_container)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(
                    UiText::new("max 200 × 40")
                        .size(theme.scaled_sp(11.0))
                        .color(scheme.on_secondary_container),
                ),
        )
        .spawn_into(commands, Some(card));

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "FractionallySizedBox · 60 % × 90 %",
    );
    let fraction_frame = Container::new()
        .w_px(220.0)
        .h_px(40.0)
        .rounded(8.0)
        .bg(scheme.surface_container_highest)
        .spawn_into(commands, Some(card));
    FractionallySizedBox::new()
        .width_factor(0.6)
        .height_factor(0.9)
        .alignment(Alignment::CenterLeft)
        .child(
            Container::new()
                .w_full()
                .h_full()
                .rounded(6.0)
                .bg(scheme.tertiary_container)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(
                    UiText::new("60 %")
                        .size(theme.scaled_sp(11.0))
                        .color(scheme.on_tertiary_container),
                ),
        )
        .spawn_into(commands, Some(fraction_frame));

    spawn_primitive_caption(commands, card, &scheme, theme, "IndexedStack · Index 1");
    let indexed = IndexedStack::new(1)
        .fit(StackFit::Loose)
        .w_px(220.0)
        .h_px(44.0)
        .spawn_into(commands, Some(card));
    for (label, bg, fg) in [
        (
            "Index 0",
            scheme.surface_container_highest,
            scheme.on_surface_variant,
        ),
        (
            "Index 1",
            scheme.primary_container,
            scheme.on_primary_container,
        ),
        (
            "Index 2",
            scheme.secondary_container,
            scheme.on_secondary_container,
        ),
    ] {
        spawn_demo_tile(
            commands,
            indexed,
            theme,
            220.0,
            44.0,
            0.0,
            bg,
            Some((label, fg)),
        );
    }

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "Visibility · sichtbar / erhalten / entfernt",
    );
    let visibility_row = Row::new()
        .gap(8.0)
        .align_items(AlignItems::Center)
        .spawn_into(commands, Some(card));
    Container::new()
        .size_px(34.0, 34.0)
        .rounded(8.0)
        .bg(scheme.primary)
        .spawn_into(commands, Some(visibility_row));
    // The second swatch keeps its layout slot at zero opacity; the third is
    // replaced by a zero-sized box and does not spawn its child at all.
    Visibility::new(false)
        .maintain_state(true)
        .maintain_animation(true)
        .maintain_size(true)
        .child(
            Container::new()
                .size_px(34.0, 34.0)
                .rounded(8.0)
                .bg(scheme.secondary),
        )
        .spawn_into(commands, Some(visibility_row));
    Visibility::new(false)
        .child(
            Container::new()
                .size_px(34.0, 34.0)
                .rounded(8.0)
                .bg(scheme.tertiary),
        )
        .spawn_into(commands, Some(visibility_row));
    UiText::new("2 erhalten · 3 entfernt")
        .size(theme.scaled_sp(11.0))
        .color(scheme.on_surface_variant)
        .spawn_into(commands, Some(visibility_row));

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "Offstage · Kind nicht im Layout",
    );
    let offstage_row = Row::new()
        .gap(8.0)
        .align_items(AlignItems::Center)
        .spawn_into(commands, Some(card));
    Offstage::new()
        .child(
            Container::new()
                .size_px(34.0, 34.0)
                .rounded(8.0)
                .bg(scheme.primary),
        )
        .spawn_into(commands, Some(offstage_row));
    UiText::new("offstage")
        .size(theme.scaled_sp(11.0))
        .color(scheme.on_surface_variant)
        .spawn_into(commands, Some(offstage_row));

    spawn_primitive_caption(commands, card, &scheme, theme, "Table · 3 Spalten");
    let mut table = Table::new()
        .w_full()
        .column_width(TableColumnWidth::Flex(2.0))
        .column_width(TableColumnWidth::Flex(1.0))
        .column_width(TableColumnWidth::Flex(1.0));
    let header_bg = scheme.surface_container_highest;
    for (row_index, cells) in [
        ["Kennzahl", "Ist", "Plan"],
        ["Ertrag", "12", "10"],
        ["Kosten", "4", "5"],
    ]
    .into_iter()
    .enumerate()
    {
        let mut row = TableRow::new();
        for text in cells {
            let (bg, fg) = if row_index == 0 {
                (header_bg, scheme.on_surface_variant)
            } else if row_index % 2 == 1 {
                (scheme.surface_container_high, scheme.on_surface)
            } else {
                (scheme.surface_container, scheme.on_surface)
            };
            row = row.child(demo_table_cell(theme, text, bg, fg));
        }
        table = table.row(row);
    }
    table.spawn_into(commands, Some(card));

    spawn_primitive_caption(commands, card, &scheme, theme, "OverflowBar · passt");
    let fit_bar = OverflowBar::new()
        .spacing(8.0)
        .overflow_spacing(4.0)
        .spawn_into(commands, Some(card));
    for label in ["OK", "Abbrechen", "Mehr"] {
        spawn_demo_pill(
            commands,
            fit_bar,
            theme,
            72.0,
            scheme.secondary_container,
            scheme.on_secondary_container,
            label,
        );
    }

    spawn_primitive_caption(commands, card, &scheme, theme, "OverflowBar · Umbruch");
    let overflow_bar = OverflowBar::new()
        .spacing(8.0)
        .overflow_spacing(4.0)
        .spawn_into(commands, Some(card));
    for label in ["Erste Aktion", "Zweite Aktion", "Dritte Aktion"] {
        spawn_demo_pill(
            commands,
            overflow_bar,
            theme,
            150.0,
            scheme.tertiary_container,
            scheme.on_tertiary_container,
            label,
        );
    }
}

/// Spawns the display and motion card: clipping, translation, text overflow, cross-fade,
/// animated transforms and a fading image.
pub(super) fn spawn_display_motion_card(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    images: &DemoImages,
) {
    let scheme = theme.color_scheme();
    let card = spawn_primitive_card(commands, parent, theme, "Display & Motion");

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "ClipRect · harter AABB-Clip",
    );
    let clip = ClipRect::new()
        .size_px(240.0, 44.0)
        .spawn_into(commands, Some(card));
    let mut strip = Row::new().gap(0.0).w_px(300.0).h_px(44.0);
    strip.style_mut().flex_shrink = 0.0;
    let strip = strip.spawn_into(commands, Some(clip));
    for color in [
        scheme.primary,
        scheme.secondary,
        scheme.tertiary,
        scheme.error,
    ] {
        Container::new()
            .w_px(75.0)
            .h_px(44.0)
            .bg(color)
            .spawn_into(commands, Some(strip));
    }

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "FractionalTranslation · 25 % / 10 %",
    );
    let translation_frame = Container::new()
        .w_px(200.0)
        .h_px(40.0)
        .rounded(8.0)
        .bg(scheme.surface_container_highest)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Start)
        .spawn_into(commands, Some(card));
    FractionalTranslation::new(Vec2::new(0.25, 0.1))
        .child(
            Container::new()
                .size_px(80.0, 32.0)
                .rounded(6.0)
                .bg(scheme.primary_container)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(
                    UiText::new("25 %")
                        .size(theme.scaled_sp(11.0))
                        .color(scheme.on_primary_container),
                ),
        )
        .spawn_into(commands, Some(translation_frame));

    spawn_primitive_caption(commands, card, &scheme, theme, "UiTextOverflow · Clip");
    let overflow_clip = ClipRect::new()
        .w_px(200.0)
        .h_px(20.0)
        .spawn_into(commands, Some(card));
    UiText::new("UiTextOverflow · ein langer Text ohne Zeilenumbruch wird beschnitten")
        .size(theme.scaled_sp(11.0))
        .no_wrap()
        .max_lines(1)
        .overflow(UiTextOverflow::Clip)
        .color(scheme.on_surface)
        .spawn_into(commands, Some(overflow_clip));

    spawn_primitive_caption(commands, card, &scheme, theme, "AnimatedCrossFade · first");
    AnimatedCrossFade::new(true, 0.4)
        .first(demo_tile_element(
            theme,
            200.0,
            44.0,
            8.0,
            scheme.primary_container,
            Some(("first", scheme.on_primary_container)),
        ))
        .second(demo_tile_element(
            theme,
            200.0,
            44.0,
            8.0,
            scheme.tertiary_container,
            Some(("second", scheme.on_tertiary_container)),
        ))
        .spawn_into(commands, Some(card));

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "AnimatedScale 1.15 · AnimatedRotation 0.25 · AnimatedSlide 0.15",
    );
    let transforms = Row::new()
        .gap(12.0)
        .align_items(AlignItems::FlexStart)
        .spawn_into(commands, Some(card));
    for (transform, label, bg) in [
        (0_u8, "scale 1.15", scheme.secondary_container),
        (1, "0.25 turns", scheme.tertiary_container),
        (2, "0.15 offset", scheme.primary_container),
    ] {
        let slot = Column::new()
            .gap(4.0)
            .align_items(AlignItems::Center)
            .spawn_into(commands, Some(transforms));
        let tile = demo_tile_element(theme, 44.0, 44.0, 8.0, bg, None);
        match transform {
            0 => {
                AnimatedScale::new_spring(1.15, SpringDescription::new(1.0, 300.0, 32.0))
                    .child(tile)
                    .spawn_into(commands, Some(slot));
            }
            1 => {
                AnimatedRotation::new_spring(0.25, SpringDescription::new(1.0, 300.0, 32.0))
                    .child(tile)
                    .spawn_into(commands, Some(slot));
            }
            _ => {
                AnimatedSlide::new_spring(
                    Vec2::new(0.15, 0.0),
                    SpringDescription::new(1.0, 300.0, 32.0),
                )
                .child(tile)
                .spawn_into(commands, Some(slot));
            }
        }
        UiText::new(label)
            .size(theme.scaled_sp(10.0))
            .color(scheme.on_surface_variant)
            .spawn_into(commands, Some(slot));
    }

    spawn_primitive_caption(commands, card, &scheme, theme, "FadeInImage · 700 ms");
    let fade_row = Row::new()
        .gap(8.0)
        .align_items(AlignItems::Center)
        .spawn_into(commands, Some(card));
    let fade = FadeInImage::new(images.dot.clone(), images.dot.clone())
        .size_px(64.0, 64.0)
        .spawn_into(commands, Some(fade_row));
    // The host owns asset loading; the texture is already available here, so
    // start the fade immediately. `UiMotionConfig::reduced_motion` snaps it.
    commands
        .entity(fade)
        .entry::<bevy_ui_foundation::FadeInImageState>()
        .and_modify(|mut state| state.reveal());
    UiText::new("Platzhalter → Zielbild")
        .size(theme.scaled_sp(11.0))
        .color(scheme.on_surface_variant)
        .spawn_into(commands, Some(fade_row));
}

/// Spawns the scroll and paging card: standard and pinned scrollbars, a virtualized list
/// and a `PageView`.
pub(super) fn spawn_scroll_paging_card(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let scheme = theme.color_scheme();
    let card = spawn_primitive_card(commands, parent, theme, "Scroll & Paging");

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "ScrollView · Standard-Scrollbar (Hover/Fade)",
    );
    let standard_frame = ClipRRect::new(8.0)
        .backdrop_color(scheme.surface_container)
        .w_full()
        .bg(scheme.surface_container_low)
        .spawn_into(commands, Some(card));
    let standard = ScrollView::vertical()
        .w_full()
        .h_px(90.0)
        // Flutter's `Scrollbar` default: the thumb starts hidden and only fades
        // in while scrolling or while the pointer is over the scrollbar strip.
        .show_scrollbar(true)
        .scrollbar_colors(
            md3_scrollbar_thumb_color(&scheme),
            md3_scrollbar_track_color(&scheme),
        )
        .scrollbar_hover_color(md3_scrollbar_hover_color(&scheme))
        .scrollbar_drag_color(md3_scrollbar_drag_color(&scheme))
        // WP-9 adoption (standard-bar site): explicit Material geometry
        // (8 dp / 12 dp / 48 dp / stadium) over the RawScrollbar default.
        .scrollbar_thickness(MD3_SCROLLBAR_THICKNESS_DP, MD3_SCROLLBAR_HOVER_THICKNESS_DP)
        .scrollbar_min_thumb_length(MD3_SCROLLBAR_MIN_THUMB_DP)
        .scrollbar_corner_radius(MD3_SCROLLBAR_CORNER_RADIUS_DP)
        .extents(Vec2::new(280.0, 90.0), Vec2::new(280.0, 8.0 * 26.0))
        .spawn_into(commands, Some(standard_frame));
    for index in 0..8_usize {
        spawn_paging_row(
            commands,
            standard,
            theme,
            &scheme,
            format!("Standard-Zeile {}", index + 1),
            None,
        );
    }

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "ScrollView · thumbVisibility + trackVisibility",
    );
    let pinned_frame = ClipRRect::new(8.0)
        .backdrop_color(scheme.surface_container)
        .w_full()
        .bg(scheme.surface_container_low)
        .spawn_into(commands, Some(card));
    let pinned = ScrollView::vertical()
        .w_full()
        .h_px(90.0)
        .thumb_visibility(true)
        .track_visibility(true)
        // With a visible track Flutter paints the hover color immediately
        // (onSurface @ 0.5 light / 0.65 dark) over the scheme track color.
        .scrollbar_colors(
            md3_scrollbar_thumb_color(&scheme),
            md3_scrollbar_track_color(&scheme),
        )
        .scrollbar_hover_color(md3_scrollbar_hover_color(&scheme))
        .scrollbar_drag_color(md3_scrollbar_drag_color(&scheme))
        // WP-9 adoption (pinned-bar site): explicit Material geometry
        // (8 dp / 12 dp / 48 dp / stadium) over the RawScrollbar default.
        .scrollbar_thickness(MD3_SCROLLBAR_THICKNESS_DP, MD3_SCROLLBAR_HOVER_THICKNESS_DP)
        .scrollbar_min_thumb_length(MD3_SCROLLBAR_MIN_THUMB_DP)
        .scrollbar_corner_radius(MD3_SCROLLBAR_CORNER_RADIUS_DP)
        .extents(Vec2::new(280.0, 90.0), Vec2::new(280.0, 8.0 * 26.0))
        .spawn_into(commands, Some(pinned_frame));
    for index in 0..8_usize {
        spawn_paging_row(
            commands,
            pinned,
            theme,
            &scheme,
            format!("Fixierte Zeile {}", index + 1),
            Some(if index % 2 == 0 {
                scheme.surface_container_high
            } else {
                scheme.surface_container
            }),
        );
    }

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "VirtualListView · 200 Einträge, Scrollbar sichtbar",
    );
    let virtual_frame = ClipRRect::new(8.0)
        .backdrop_color(scheme.surface_container)
        .w_full()
        .bg(scheme.surface_container_low)
        .spawn_into(commands, Some(card));
    let (row_a, row_b, text_color) = (
        scheme.surface_container_high,
        scheme.surface_container,
        scheme.on_surface,
    );
    let text_size = theme.scaled_sp(11.0);
    let paging_virtual = VirtualListView::new(200, 26.0, 110.0, move |index, commands, parent| {
        let background = if index % 2 == 0 { row_a } else { row_b };
        let row = Container::new()
            .w_full()
            .h_px(26.0)
            .padding_xy(8.0, 0.0)
            .bg(background)
            .align_items(AlignItems::Center)
            .spawn_into(commands, Some(parent));
        let _label = UiText::new(format!("Seitenzeile {:04}", index + 1))
            .size(text_size)
            .color(text_color)
            .spawn_into(commands, Some(row));
        row
    })
    .w_full()
    .h_px(110.0)
    .thumb_visibility(true)
    .scrollbar_colors(
        md3_scrollbar_thumb_color(&scheme),
        md3_scrollbar_track_color(&scheme),
    )
    .scrollbar_hover_color(md3_scrollbar_hover_color(&scheme))
    .scrollbar_drag_color(md3_scrollbar_drag_color(&scheme))
    // WP-9 adoption (virtual-list site): Material stadium radius
    // explicit; `VirtualListView` exposes no thickness/min-thumb
    // builders, so those stay at the RawScrollbar default (6 dp / 18 dp).
    .scrollbar_corner_radius(MD3_SCROLLBAR_CORNER_RADIUS_DP)
    .spawn_into(commands, Some(virtual_frame));
    commands
        .entity(paging_virtual)
        .insert(ParityKey("gallery-paging-virtual"));

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "PageView · 3 Seiten, Start Seite 1",
    );
    let page_frame = ClipRRect::new(8.0)
        .backdrop_color(scheme.surface_container)
        .w_px(220.0)
        .h_px(88.0)
        .bg(scheme.surface_container_low)
        .spawn_into(commands, Some(card));
    let pages = ScrollView::horizontal()
        .w_px(220.0)
        .h_px(88.0)
        .show_scrollbar(false)
        .extents(Vec2::new(220.0, 88.0), Vec2::new(660.0, 88.0))
        .page_view(1.0, 1.0)
        .spawn_into(commands, Some(page_frame));
    for (index, (bg, fg)) in [
        (scheme.primary_container, scheme.on_primary_container),
        (scheme.secondary_container, scheme.on_secondary_container),
        (scheme.tertiary_container, scheme.on_tertiary_container),
    ]
    .into_iter()
    .enumerate()
    {
        let mut page = Container::new()
            .w_px(220.0)
            .h_px(88.0)
            .bg(bg)
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center);
        page.style_mut().flex_shrink = 0.0;
        let page = page.spawn_into(commands, Some(pages));
        UiText::new(format!("Seite {}", index + 1))
            .size(theme.scaled_sp(11.0))
            .color(fg)
            .spawn_into(commands, Some(page));
    }
}

/// Spawns the input and overlay card: pointer regions, gestures, dismissible rows,
/// anchored menus, `PopScope` and reactive effects.
pub(super) fn spawn_input_overlays_card(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let scheme = theme.color_scheme();
    let card = spawn_primitive_card(commands, parent, theme, "Input & Overlays");

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "MouseRegion · Hover-Ziel, Cursor Pointer",
    );
    MouseRegion::new()
        .cursor(MouseCursor::click())
        .w_full()
        .h_px(36.0)
        .rounded(8.0)
        .bg(scheme.surface_container_highest)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("MouseRegion · Hover-Ziel")
                .size(theme.scaled_sp(11.0))
                .color(scheme.on_surface),
        )
        .spawn_into(commands, Some(card));

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "GestureDetector · Tap / DoubleTap / LongPress",
    );
    let gesture = GestureDetector::new()
        .w_full()
        .h_px(36.0)
        .rounded(8.0)
        .bg(scheme.primary_container)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("Tippen / doppelt / lang drücken")
                .size(theme.scaled_sp(11.0))
                .color(scheme.on_primary_container),
        )
        .spawn_into(commands, Some(card));
    commands
        .entity(gesture)
        .observe(|_: On<GestureActivated>, mut demo: ResMut<GestureDemo>| {
            demo.events = demo.events.saturating_add(1);
            demo.last = GestureKind::Tap;
        })
        .observe(
            |_: On<GestureDoubleTapped>, mut demo: ResMut<GestureDemo>| {
                demo.events = demo.events.saturating_add(1);
                demo.last = GestureKind::DoubleTap;
            },
        )
        .observe(|_: On<GestureLongPressed>, mut demo: ResMut<GestureDemo>| {
            demo.events = demo.events.saturating_add(1);
            demo.last = GestureKind::LongPress;
        });
    commands
        .entity(gesture)
        .insert(ParityKey("gallery-gesture"));
    // Flutter wraps the status line in `Padding(top: 4)`
    // (`main.dart:1823-1834`); without the top margin every row below the
    // gesture box (Dismissible, OverlayAnchor, PopScope, ReactiveEffect and
    // all following sections) sits 4 dp high, and the reveal scroll for
    // targets below the status line lands 4 dp short.
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(11.0)),
            ..default()
        },
        TextColor(scheme.on_surface_variant),
        Node {
            margin: UiRect {
                top: Val::Px(4.0),
                ..default()
            },
            ..default()
        },
        ReactiveText::<GestureDemo>::new(|demo| {
            let label = demo.last.label();
            let events = demo.events;
            format!("zuletzt: {label} · {events} Ereignisse")
        }),
        ChildOf(card),
    ));

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "Dismissible · nach links wischen",
    );
    let dismissible = Dismissible::new()
        .direction(DismissDirection::EndToStart)
        .rtl(theme.direction.is_rtl())
        .w_full()
        .h_px(40.0)
        .rounded(8.0)
        .bg(scheme.surface_container_high)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Start)
        .padding_xy(10.0, 0.0)
        .child(
            UiText::new("Dismissible · nach links wischen")
                .size(theme.scaled_sp(11.0))
                .color(scheme.on_surface),
        )
        .spawn_into(commands, Some(card));
    commands.entity(dismissible).observe(
        |_: On<DismissibleDismissed>, mut demo: ResMut<GestureDemo>| {
            demo.events = demo.events.saturating_add(1);
            demo.last = GestureKind::Dismiss;
        },
    );
    commands
        .entity(dismissible)
        .insert(ParityKey("gallery-dismissible"));

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "OverlayAnchorPlacement · Anker-Menü (below start)",
    );
    let anchor = GestureDetector::new()
        .w_full()
        .h_px(36.0)
        .rounded(8.0)
        .bg(scheme.secondary_container)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("Anker-Menü")
                .size(theme.scaled_sp(11.0))
                .color(scheme.on_secondary_container),
        )
        .spawn_into(commands, Some(card));
    // Flutter's demo uses a stock `MenuAnchor` with no `menuStyle` override,
    // so the panel follows the M3 defaults (`menu_defaults_m3.g.dart`):
    // `surfaceContainer` fill, 4 dp corner radius, no border side, 3 dp
    // elevation with the scheme shadow colour, and vertical-only 8 dp panel
    // padding (the item row owns the horizontal inset).
    let portal = OverlayPortalBuilder::new()
        .open(false)
        .anchor(anchor)
        .anchor_below()
        // `PopScope(canPop: false)`: Escape / scrim cannot close the portal.
        .can_pop(false)
        .padding_xy(0.0, 8.0)
        .rounded(4.0)
        .bg(scheme.surface_container)
        .box_shadow(ElevationLevel::Level2.box_shadow(scheme.color(SemanticToken::Shadow)))
        .child(
            // `MenuItemButton` (`_MenuButtonDefaultsM3`): 64x48 dp minimum
            // size, density-adjusted to 56x40 dp at compact density, 8 dp
            // horizontal padding, and `labelLarge` text (14 sp, medium,
            // 1.43 line height, 0.1 tracking) in `onSurface`.
            Container::new()
                .min_size_px(56.0, 40.0)
                .padding_xy(8.0, 0.0)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Start)
                .child(
                    UiText::new("Anchor · below start")
                        .size(theme.scaled_sp(14.0))
                        .weight(FontWeight::MEDIUM)
                        .line_height(1.43)
                        .letter_spacing(0.1)
                        .color(scheme.on_surface),
                ),
        )
        .spawn_into(commands, Some(card));
    commands.entity(anchor).observe(
        move |_: On<GestureActivated>, mut portals: Query<&mut OverlayPortal>| {
            if let Ok(mut portal) = portals.get_mut(portal) {
                portal.toggle();
            }
        },
    );
    commands.entity(anchor).insert(ParityKey("gallery-anchor"));

    spawn_primitive_caption(commands, card, &scheme, theme, "PopScope · Veto-Guard");
    let pop_box = Container::new()
        .w_full()
        .h_px(32.0)
        .rounded(8.0)
        .bg(scheme.surface_container_highest)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("PopScope · canPop: false")
                .size(theme.scaled_sp(11.0))
                .color(scheme.on_surface_variant),
        )
        .spawn_into(commands, Some(card));
    commands
        .entity(pop_box)
        .insert(PopScope::new().can_pop(false));

    spawn_primitive_caption(
        commands,
        card,
        &scheme,
        theme,
        "ReactiveEffect · Rebuild-Zähler",
    );
    let effect_bg = scheme.tertiary_container;
    let effect_fg = scheme.on_tertiary_container;
    let effect_size = theme.scaled_sp(11.0);
    commands.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(28.0),
            align_items: AlignItems::Center,
            ..default()
        },
        ReactiveEffect::<GestureDemo>::new(move |demo, commands, entity| {
            commands.entity(entity).despawn_children();
            let width = 120.0 + 16.0 * demo.events as f32;
            Container::new()
                .w_px(width)
                .h_px(28.0)
                .rounded(8.0)
                .bg(effect_bg)
                .align_items(AlignItems::Center)
                .justify_content(JustifyContent::Center)
                .child(
                    UiText::new(format!("ReactiveEffect · {}", demo.events))
                        .size(effect_size)
                        .color(effect_fg),
                )
                .spawn_into(commands, Some(entity));
        }),
        ChildOf(card),
    ));
}

//! `CUP-F04`: Icons & Icon Theme (`cupertino-icons-icon-theme`).

use bevy::prelude::*;
use bevy::text::{FontSize, FontWeight, LetterSpacing, TextFont};
use bevy::ui::Display;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoDynamicColor, CupertinoIcon, CupertinoIconColor,
    CupertinoIconGlyph, CupertinoIconSemanticLabel, CupertinoIconThemeData,
    CupertinoSearchTextField, CupertinoSlider, CupertinoSliderChanged, CupertinoTextChanged,
    CupertinoTextColor, CupertinoThemeData,
};
use bevy_ui_foundation::{AnyUiElement, IntoUiElement, ParentElement, ScrollAxis, ScrollView};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    ensure_icon_font, small_button, spawn_caption, spawn_card, spawn_row, spawn_text,
    spawn_text_weighted, wrap_text,
};

/// Marks the status text reporting the current icon size, colour, and opacity.
#[derive(Component)]
struct IconThemeStatus;

/// Marks each glyph entity restyled by the icon theme controls.
#[derive(Component)]
struct IconBrowserGlyph;

/// Stores an icon's display name and `Flutter` name for search matching.
#[derive(Component)]
struct IconCatalogTile {
    name: &'static str,
    flutter_name: &'static str,
}

/// Holds the icon size, colour choice, and opacity selected in the controls.
#[derive(Component, Clone, Copy)]
struct IconBrowserState {
    size: f32,
    color_index: usize,
    opacity: f32,
}

const ICON_COLORS: [(&str, CupertinoDynamicColor); 5] = [
    ("systemBlue", CupertinoColors::SYSTEM_BLUE),
    ("systemRed", CupertinoColors::SYSTEM_RED),
    ("systemGreen", CupertinoColors::SYSTEM_GREEN),
    ("systemPurple", CupertinoColors::SYSTEM_PURPLE),
    ("systemOrange", CupertinoColors::SYSTEM_ORANGE),
];

const ICON_SIZES: [f32; 3] = [20.0, 28.0, 36.0];

/// Builds the `CUP-F04` page with a searchable icon browser and theme controls.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "Icons & Icon Theme",
        "Search the curated CupertinoIcon set and adjust the icon theme size, color, and opacity.",
    );
    ensure_icon_font(cx);

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Searchable CupertinoIcon browser",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let search = CupertinoSearchTextField::new()
        .placeholder("Search icons by name (star, home, umbrella...)")
        .spawn(cx.commands, controls, cx.cupertino_theme);
    cx.commands.entity(search).observe(on_icon_search);

    let state = IconBrowserState {
        size: 28.0,
        color_index: 0,
        opacity: 1.0,
    };
    cx.commands.entity(controls).insert(state);

    let buttons = spawn_row(cx, controls, 8.0);
    let size_button = small_button(cx, buttons, "Cycle Size");
    cx.commands.entity(size_button).observe(on_cycle_size);
    let color_button = small_button(cx, buttons, "Cycle Color");
    cx.commands.entity(color_button).observe(on_cycle_color);
    let status = spawn_text(
        cx,
        controls,
        icon_status_text(&state),
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(status).insert(IconThemeStatus);
    wrap_text(cx, status);

    let opacity_row = spawn_row(cx, controls, 10.0);
    spawn_caption(cx, opacity_row, "Icon opacity");
    let opacity = CupertinoSlider::new(state.opacity)
        .range(0.3, 1.0)
        .divisions(7)
        .width(200.0)
        .label("Icon opacity")
        .spawn(cx.commands, opacity_row, cx.cupertino_theme);
    cx.commands
        .entity(opacity)
        .observe(on_opacity_slider_changed);

    spawn_caption(
        cx,
        controls,
        format!(
            "Curated typed set: {} icons from a {}-name Flutter catalog. Glyphs use CupertinoIconGlyph, CupertinoIconRegistry overrides, and semantic labels.",
            CupertinoIcon::ALL.len(),
            CupertinoIcon::CATALOG_LEN
        ),
    );

    let browser_card = spawn_card(cx, page);
    let grid_theme = cx.cupertino_theme.clone();
    let scroll = ScrollView::new(ScrollAxis::Vertical)
        .show_scrollbar(true)
        .child(AnyUiElement::from_fn(move |commands, parent| {
            let Some(parent) = parent else {
                return Entity::PLACEHOLDER;
            };
            spawn_icon_grid(commands, parent, &grid_theme)
        }))
        .spawn_into(cx.commands, Some(browser_card));
    cx.commands
        .entity(scroll)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Percent(100.0);
            // Whole tile rows only: 8 dp grid padding + 4 rows of 64 dp
            // tiles + 3 row gaps of 4 dp, so no row is sliced mid-tile.
            node.height = Val::Px(276.0);
        });
}

/// Spawns a labelled tile for every icon in the curated typed set.
fn spawn_icon_grid(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) -> Entity {
    let grid = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::FlexStart,
                column_gap: Val::Px(4.0),
                row_gap: Val::Px(4.0),
                padding: UiRect::all(Val::Px(4.0)),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    for &icon in CupertinoIcon::ALL {
        let tile = commands
            .spawn((
                Node {
                    width: Val::Px(92.0),
                    max_width: Val::Percent(100.0),
                    height: Val::Px(64.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    row_gap: Val::Px(2.0),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                IconCatalogTile {
                    name: icon.name(),
                    flutter_name: icon.flutter_name(),
                },
                ChildOf(grid),
            ))
            .id();
        commands.spawn((
            CupertinoIconGlyph(icon),
            Text::new(icon.glyph()),
            TextFont {
                font_size: FontSize::Px(theme.scaled_font_size(28.0)),
                ..default()
            },
            TextColor(theme.resolved_color(&CupertinoColors::SYSTEM_BLUE)),
            CupertinoIconColor(CupertinoColors::SYSTEM_BLUE),
            IconBrowserGlyph,
            CupertinoIconSemanticLabel(icon.flutter_name()),
            Node {
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(tile),
        ));
        commands.spawn((
            Text::new(icon.name()),
            TextFont {
                font_size: FontSize::Px(theme.scaled_font_size(10.0)),
                weight: FontWeight(400),
                ..default()
            },
            TextColor(theme.resolved_color(&CupertinoColors::SECONDARY_LABEL)),
            CupertinoTextColor(CupertinoColors::SECONDARY_LABEL),
            LetterSpacing::Px(theme.text_theme.text.letter_spacing),
            Node {
                width: Val::Percent(100.0),
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(tile),
        ));
    }
    grid
}

/// Formats the current size, colour name, and opacity for the status text.
fn icon_status_text(state: &IconBrowserState) -> String {
    let (color_name, _) = ICON_COLORS[state.color_index % ICON_COLORS.len()];
    format!(
        "CupertinoIconThemeData · size: {} dp · color: {} · opacity: {:.1} · CupertinoIconGlyph, semantic labels, and registry overrides active",
        state.size, color_name, state.opacity
    )
}

/// Applies the selected size, colour, and opacity to the theme and glyphs.
fn apply_icon_theme(
    state: &IconBrowserState,
    theme: &mut CupertinoThemeData,
    glyphs: &mut Query<
        (&mut TextFont, &mut CupertinoIconColor, &mut TextColor),
        With<IconBrowserGlyph>,
    >,
    status: &mut Query<&mut Text, With<IconThemeStatus>>,
) {
    let (_, color) = ICON_COLORS[state.color_index % ICON_COLORS.len()];
    theme.icon_theme = CupertinoIconThemeData::default()
        .with_size(state.size)
        .with_color(color)
        .with_opacity(state.opacity);
    let binding = color.scaled_alpha(state.opacity);
    for (mut font, mut icon_color, mut text_color) in glyphs.iter_mut() {
        font.font_size = FontSize::Px(theme.scaled_font_size(state.size));
        icon_color.0 = binding;
        text_color.0 = theme.resolved_color(&binding);
    }
    let status_text = icon_status_text(state);
    for mut text in status.iter_mut() {
        text.0 = status_text.clone();
    }
}

/// Advances the icon size to the next preset and reapplies the theme.
fn on_cycle_size(
    _: On<CupertinoActivated>,
    mut theme: ResMut<CupertinoThemeData>,
    mut states: Query<&mut IconBrowserState>,
    mut glyphs: Query<
        (&mut TextFont, &mut CupertinoIconColor, &mut TextColor),
        With<IconBrowserGlyph>,
    >,
    mut status: Query<&mut Text, With<IconThemeStatus>>,
) {
    for mut state in states.iter_mut() {
        let index = ICON_SIZES
            .iter()
            .position(|size| (*size - state.size).abs() < 0.5)
            .map_or(0, |index| (index + 1) % ICON_SIZES.len());
        state.size = ICON_SIZES[index];
        apply_icon_theme(&state, &mut theme, &mut glyphs, &mut status);
    }
}

/// Advances to the next icon colour and reapplies the theme.
fn on_cycle_color(
    _: On<CupertinoActivated>,
    mut theme: ResMut<CupertinoThemeData>,
    mut states: Query<&mut IconBrowserState>,
    mut glyphs: Query<
        (&mut TextFont, &mut CupertinoIconColor, &mut TextColor),
        With<IconBrowserGlyph>,
    >,
    mut status: Query<&mut Text, With<IconThemeStatus>>,
) {
    for mut state in states.iter_mut() {
        state.color_index = (state.color_index + 1) % ICON_COLORS.len();
        apply_icon_theme(&state, &mut theme, &mut glyphs, &mut status);
    }
}

/// Stores the slider opacity and reapplies the icon theme.
fn on_opacity_slider_changed(
    changed: On<CupertinoSliderChanged>,
    mut theme: ResMut<CupertinoThemeData>,
    mut states: Query<&mut IconBrowserState>,
    mut glyphs: Query<
        (&mut TextFont, &mut CupertinoIconColor, &mut TextColor),
        With<IconBrowserGlyph>,
    >,
    mut status: Query<&mut Text, With<IconThemeStatus>>,
) {
    for mut state in states.iter_mut() {
        state.opacity = changed.value;
        apply_icon_theme(&state, &mut theme, &mut glyphs, &mut status);
    }
}

/// Shows only tiles whose name or `Flutter` name contains the search text.
fn on_icon_search(
    changed: On<CupertinoTextChanged>,
    mut tiles: Query<(&IconCatalogTile, &mut Node)>,
) {
    let needle = changed.text.trim().to_lowercase();
    for (tile, mut node) in tiles.iter_mut() {
        let visible = needle.is_empty()
            || tile.name.to_lowercase().contains(&needle)
            || tile.flutter_name.to_lowercase().contains(&needle);
        node.display = if visible {
            Display::Flex
        } else {
            Display::None
        };
    }
}

//! Preview frame, content assembly, and section layout helpers.

use super::*;

// ---------------------------------------------------------------------------
// Preview frame and content rebuild
// ---------------------------------------------------------------------------

/// Spawns the vertical page scroller with Material scrollbar colours and
/// geometry.
pub(super) fn spawn_page_scroller(
    commands: &mut Commands,
    root: Entity,
    scheme: &Md3ColorScheme,
) -> Entity {
    let scroller = ScrollView::vertical()
        .w_full()
        .height(Val::Px(0.0))
        .flex_grow(1.0)
        // Flutter's `SingleChildScrollView` keeps its scrollbar hidden while
        // idle and reveals it on hover/scroll; demonstrate the same overlay
        // behaviour on the main page scroller. Colors are the Material
        // scheme-derived scrollbar palette (`_MaterialScrollbarState`).
        .show_scrollbar(true)
        .scrollbar_colors(
            md3_scrollbar_thumb_color(scheme),
            md3_scrollbar_track_color(scheme),
        )
        .scrollbar_hover_color(md3_scrollbar_hover_color(scheme))
        .scrollbar_drag_color(md3_scrollbar_drag_color(scheme))
        // WP-9 adoption (page scroller site): explicit Material geometry
        // (8 dp / 12 dp / 48 dp / stadium) over the RawScrollbar default.
        .scrollbar_thickness(MD3_SCROLLBAR_THICKNESS_DP, MD3_SCROLLBAR_HOVER_THICKNESS_DP)
        .scrollbar_min_thumb_length(MD3_SCROLLBAR_MIN_THUMB_DP)
        .scrollbar_corner_radius(MD3_SCROLLBAR_CORNER_RADIUS_DP)
        .align_items(AlignItems::Center)
        .spawn_into(commands, Some(root));
    commands.entity(scroller).insert(PageScroller);
    scroller
}

/// Spawns the preview frame column inside `scroller`, sized from the gallery
/// layout.
pub(super) fn spawn_preview_frame(
    commands: &mut Commands,
    scroller: Entity,
    layout: &GalleryLayout,
) -> Entity {
    commands
        .spawn((
            PreviewFrame,
            Node {
                width: Val::Percent(100.0),
                max_width: Val::Px(layout.preview_width_px()),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(16.0),
                padding: UiRect::all(Val::Px(4.0)),
                ..default()
            },
            ChildOf(scroller),
        ))
        .id()
}

/// Rebuilds the showcase whenever the generated colour scheme changes.
///
/// `bevy_ui_foundation` deliberately stays design-system agnostic, so its
/// nodes carry inline colours instead of theme tokens.
///
/// Rebuilding the preview keeps the primitives and the MD3 categories
/// visually consistent after a live polarity, contrast, seed, or variant
/// change without touching the control bar.
pub fn rebuild_preview_on_scheme_change(
    mut commands: Commands,
    theme: Res<Md3Theme>,
    family: Res<GalleryFamily>,
    images: Res<DemoImages>,
    preview: Query<Entity, With<PreviewFrame>>,
    mut last: Local<Option<SchemeKey>>,
) {
    let current = SchemeKey::from_theme(&theme, *family);
    if last.as_ref() == Some(&current) {
        return;
    }
    *last = Some(current);

    let Some(preview) = preview.iter().next() else {
        return;
    };
    commands.entity(preview).despawn_children();
    spawn_family_gallery_content(&mut commands, preview, &theme, &images, *family);
}

/// Spawns the family-specific gallery content (catalog plus the Material
/// or Cupertino sections) into `preview`.
pub fn spawn_family_gallery_content(
    commands: &mut Commands,
    preview: Entity,
    theme: &Md3Theme,
    images: &DemoImages,
    family: GalleryFamily,
) {
    let catalog = spawn_primitives_catalog(commands, preview, theme, images);
    // The base catalog is the only content of the `Base` family, so it stays
    // visible there even when a section filter is set.
    if section_filter().is_some() && family != GalleryFamily::Base {
        commands
            .entity(catalog)
            .entry::<Node>()
            .and_modify(|mut node| {
                node.display = Display::None;
            });
    }

    match family {
        GalleryFamily::Base => {}
        GalleryFamily::Material => {
            let grid = spawn_grid(commands, preview);
            spawn_actions_section(commands, grid, theme);
            spawn_communication_section(commands, grid, theme);
            spawn_containment_section(commands, grid, theme);
            spawn_navigation_section(commands, grid, theme);
            spawn_selection_section(commands, grid, theme);
            spawn_text_input_section(commands, grid, theme);
        }
        GalleryFamily::Cupertino => {
            let grid = spawn_grid(commands, preview);
            spawn_cupertino_sections(commands, grid, theme);
        }
    }
}

// ---------------------------------------------------------------------------
// Layout helpers
// ---------------------------------------------------------------------------

/// Spawns the wrapping row grid that holds the Material or Cupertino sections.
pub(super) fn spawn_grid(commands: &mut Commands, root: Entity) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::FlexStart,
                column_gap: Val::Px(16.0),
                row_gap: Val::Px(16.0),
                ..default()
            },
            ChildOf(root),
        ))
        .id()
}

/// Spawns one titled section card, hidden when a different section filter is
/// active.
pub(super) fn spawn_section(
    commands: &mut Commands,
    grid: Entity,
    title: &str,
    theme: &Md3Theme,
) -> Entity {
    let scheme = theme.color_scheme();
    let section = commands
        .spawn((
            Node {
                display: if section_filter().is_some_and(|f| f != title) {
                    Display::None
                } else {
                    Display::Flex
                },
                flex_grow: 1.0,
                // Flutter lays the MD3 categories out with `_columnsFor(width,
                // 440)` (`lib/main.dart` `_ComponentsGrid`): desktop 1280
                // yields two columns, tablet 720 and mobile 420 yield one. A
                // 440 px basis reproduces those breaks in the wrapping grid,
                // while the base-primitives catalog keeps its own 320 px
                // basis (three columns on desktop).
                flex_basis: Val::Px(440.0),
                min_width: Val::Px(280.0),
                max_width: Val::Percent(100.0),
                min_height: Val::Px(260.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                padding: UiRect::all(Val::Px(16.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(16.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container_low),
            ThemeBackgroundColor::new(SemanticToken::SurfaceContainerLow),
            BorderColor::all(scheme.outline_variant),
            ThemeBorderColor::new(SemanticToken::OutlineVariant),
            ChildOf(grid),
        ))
        .id();

    commands.spawn((
        Text::new(title),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(20.0)),
            ..default()
        },
        // Flutter's `_Section` title inherits the ambient bodyMedium
        // 20/14 line-height ratio (a 29 dp line box at 20 sp), where Bevy's
        // default text line is 24 dp. The -5 dp bottom margin absorbs the
        // taller line box so the first section child keeps its calibrated
        // position (title height + row gap unchanged in total).
        LineHeight::RelativeToFont(20.0 / 14.0),
        Node {
            margin: UiRect::new(Val::ZERO, Val::ZERO, Val::ZERO, Val::Px(-5.0)),
            ..default()
        },
        // Flutter's `_Section` title is `fontSize: 20, FontWeight.w500`.
        GalleryTextWeight(500),
        TextColor(scheme.on_surface),
        ThemeTextColor::new(SemanticToken::OnSurface),
        ChildOf(section),
    ));
    section
}

/// Spawns a full-width column with the gallery's 10 dp row gap.
pub(super) fn spawn_column(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a full-width wrapping row with 12 dp column and 8 dp row gaps.
pub(super) fn spawn_row(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

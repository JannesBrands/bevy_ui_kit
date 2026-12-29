//! Gallery section: navigation. Owned by one worker; add variants freely.

use bevy::ui::Overflow;

use bevy_ui_material::Md3BaseElevation;
use bevy_ui_material::components::navigation::destinations::Md3TabSpec;
use bevy_ui_material::components::navigation::{
    Md3AppBarTitleAlignment, Md3AppBarVariant, Md3BackButton, Md3CloseButton, Md3NavigationDrawer,
    Md3NavigationDrawerHeader, Md3NavigationDrawerVariant, Md3NavigationLabelBehavior,
    Md3NavigationRail, Md3NavigationRailMode, Md3TabAlignment, Md3TabsVariant,
    Md3ToolbarOrientation, Md3ToolbarStyle, Md3ToolbarVariant,
};
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};

use super::shared::spawn_caption_child;
use super::*;

/// Labels used by the scrollable tab strips.
const SCROLLABLE_TABS: [&str; 8] = [
    "Overview",
    "Tokens",
    "Widgets",
    "Type",
    "Color",
    "Elevation",
    "Motion",
    "Layout",
];

/// Spawns every navigation section: bars, rails, drawers, tabs and toolbars.
pub(super) fn spawn_navigation_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    spawn_navigation_bar(commands, grid, theme);
    spawn_navigation_rail(commands, grid, theme);
    spawn_navigation_drawer(commands, grid, theme);
    spawn_top_app_bar(commands, grid, theme);
    spawn_bottom_app_bar(commands, grid, theme);
    spawn_tabs(commands, grid, theme);
    spawn_toolbars(commands, grid, theme);
}

/// Three destinations used by the rail variants.
fn rail_destinations() -> Vec<Md3NavigationDestination> {
    vec![
        Md3NavigationDestination::new(0, "Fields", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Planning", Md3IconId::CalendarToday),
        Md3NavigationDestination::new(2, "Settings", Md3IconId::Settings),
    ]
}

/// Five destinations used by the navigation-bar and drawer variants.
fn five_destinations() -> Vec<Md3NavigationDestination> {
    vec![
        Md3NavigationDestination::new(0, "Fields", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Planning", Md3IconId::CalendarToday),
        Md3NavigationDestination::new(2, "Tasks", Md3IconId::Check),
        Md3NavigationDestination::new(3, "Reports", Md3IconId::Star),
        Md3NavigationDestination::new(4, "Settings", Md3IconId::Settings),
    ]
}

/// Bordered container that bounds rails and drawers to a fixed stage size.
fn spawn_stage(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    width_dp: f32,
    height_dp: f32,
) -> Entity {
    let scheme = theme.color_scheme();
    commands
        .spawn((
            Node {
                width: Val::Px(width_dp),
                height: Val::Px(height_dp),
                min_height: Val::Px(height_dp),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Stretch,
                overflow: Overflow::clip(),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(scheme.surface_container_high),
            ThemeBackgroundColor::new(SemanticToken::SurfaceContainerHigh),
            BorderColor::all(scheme.outline_variant),
            ThemeBorderColor::new(SemanticToken::OutlineVariant),
            ChildOf(parent),
        ))
        .id()
}

/// Spawns one standard icon button per entry of `icons` and returns them.
fn spawn_toolbar_items(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    icons: &[Md3IconId],
) -> Vec<Entity> {
    icons
        .iter()
        .map(|icon| {
            Md3IconButton::new(icon.clone())
                .label(icon.name())
                .spawn(commands, parent, theme)
        })
        .collect()
}

/// Builds a toolbar from pre-spawned `items` and an optional docked FAB.
fn spawn_toolbar(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    variant: Md3ToolbarVariant,
    style: Md3ToolbarStyle,
    orientation: Md3ToolbarOrientation,
    items: &[Entity],
    fab: Option<Entity>,
) {
    let mut toolbar = Md3Toolbar::new()
        .variant(variant)
        .style(style)
        .orientation(orientation);
    for item in items {
        toolbar = toolbar.item(*item);
    }
    if let Some(fab) = fab {
        toolbar = toolbar.fab(fab);
    }
    commands.entity(parent).with_children(|toolbar_parent| {
        let _toolbar = toolbar.spawn(toolbar_parent, theme);
    });
}

/// Navigation bar with three, five, badged, and icon-only destinations.
fn spawn_navigation_bar(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Navigation", theme);
    let body = spawn_column(commands, section);

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "3 destinations", 11.0);
        let _bar = Md3NavigationBar::new(vec![
            Md3NavigationDestination::new(0, "Fields", Md3IconId::Home),
            Md3NavigationDestination::new(1, "Planning", Md3IconId::CalendarToday),
            Md3NavigationDestination::new(2, "Settings", Md3IconId::Settings),
        ])
        .selected_index(1)
        .spawn(parent, theme);

        spawn_caption_child(parent, theme, "5 destinations", 11.0);
        let _bar = Md3NavigationBar::new(five_destinations())
            .selected_index(0)
            .spawn(parent, theme);

        spawn_caption_child(parent, theme, "Badge on destination", 11.0);
        let badged = vec![
            Md3NavigationDestination::new(0, "Fields", Md3IconId::Home).with_badge("3"),
            Md3NavigationDestination::new(1, "Planning", Md3IconId::CalendarToday),
            Md3NavigationDestination::new(2, "Tasks", Md3IconId::Check),
            Md3NavigationDestination::new(3, "Settings", Md3IconId::Settings),
        ];
        let _bar = Md3NavigationBar::new(badged)
            .selected_index(0)
            .spawn(parent, theme);

        spawn_caption_child(parent, theme, "Labels hidden", 11.0);
        let _bar = Md3NavigationBar::new(vec![
            Md3NavigationDestination::new(0, "Fields", Md3IconId::Home),
            Md3NavigationDestination::new(1, "Planning", Md3IconId::CalendarToday),
            Md3NavigationDestination::new(2, "Tasks", Md3IconId::Check),
            Md3NavigationDestination::new(3, "Settings", Md3IconId::Settings),
        ])
        .selected_index(2)
        .labels(false)
        .spawn(parent, theme);

        // Flutter's third `NavigationDestinationLabelBehavior` state: only the
        // selected destination keeps its label (`navigation_bar.dart`).
        spawn_caption_child(parent, theme, "Only selected labels", 11.0);
        let _bar = Md3NavigationBar::new(vec![
            Md3NavigationDestination::new(0, "Fields", Md3IconId::Home),
            Md3NavigationDestination::new(1, "Planning", Md3IconId::CalendarToday),
            Md3NavigationDestination::new(2, "Tasks", Md3IconId::Check),
            Md3NavigationDestination::new(3, "Settings", Md3IconId::Settings),
        ])
        .selected_index(2)
        .label_behavior(Md3NavigationLabelBehavior::OnlyShowSelected)
        .spawn(parent, theme);

        // `NavigationDestination(enabled: false)`: dimmed to 38 % and inert.
        spawn_caption_child(parent, theme, "Disabled destination", 11.0);
        let _bar = Md3NavigationBar::new(vec![
            Md3NavigationDestination::new(0, "Fields", Md3IconId::Home),
            Md3NavigationDestination::new(1, "Planning", Md3IconId::CalendarToday),
            Md3NavigationDestination::new(2, "Tasks", Md3IconId::Check).disabled(true),
            Md3NavigationDestination::new(3, "Settings", Md3IconId::Settings),
        ])
        .selected_index(0)
        .spawn(parent, theme);
    });
}

/// Navigation rail collapsed, expanded, with FAB, and as a modal expansion.
fn spawn_navigation_rail(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Navigation rail", theme);
    let body = spawn_column(commands, section);

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Collapsed – labels hidden", 11.0);
    });
    let stage = spawn_stage(commands, body, theme, 80.0, 280.0);
    commands.entity(stage).with_children(|parent| {
        let _rail = Md3NavigationRail::new(rail_destinations())
            .selected_index(0)
            .spawn(parent, theme);
    });

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Expanded – labels shown", 11.0);
    });
    let stage = spawn_stage(commands, body, theme, 256.0, 280.0);
    commands.entity(stage).with_children(|parent| {
        let _rail = Md3NavigationRail::new(rail_destinations())
            .selected_index(1)
            .expanded(true)
            .spawn(parent, theme);
    });

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "With FAB", 11.0);
    });
    let fab = Md3Fab::new(Md3IconId::Add).spawn(commands, body, theme);
    // M3 NavigationRail FABs rest at 0 dp elevation.
    commands.entity(fab).insert((
        ThemeElevation::new(ElevationLevel::Level0),
        Md3BaseElevation::new(ElevationLevel::Level0),
    ));
    let stage = spawn_stage(commands, body, theme, 80.0, 300.0);
    commands.entity(stage).with_children(|parent| {
        let _rail = Md3NavigationRail::new(rail_destinations())
            .selected_index(0)
            .fab(fab)
            .spawn(parent, theme);
    });

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Modal expanded (scrim)", 11.0);
    });
    let stage = spawn_stage(commands, body, theme, 256.0, 280.0);
    commands.entity(stage).with_children(|parent| {
        let _rail = Md3NavigationRail::new(rail_destinations())
            .selected_index(2)
            .expanded(true)
            .mode(Md3NavigationRailMode::Modal)
            .spawn(parent, theme);
    });
}

/// Navigation drawer in its standard and modal variants.
fn spawn_navigation_drawer(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Navigation drawer", theme);
    let body = spawn_column(commands, section);

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Standard", 11.0);
    });
    let stage = spawn_stage(commands, body, theme, 320.0, 360.0);
    commands.entity(stage).with_children(|parent| {
        let _drawer = Md3NavigationDrawer::new(five_destinations())
            .selected_index(1)
            .variant(Md3NavigationDrawerVariant::Standard)
            .spawn(parent, theme);
    });

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "With header", 11.0);
    });
    // Flutter's `DrawerHeader`: 161 dp plus an 8 dp bottom margin. The drawer
    // contributes 16 dp of vertical padding, so the header text sits 32 dp
    // below the drawer's top edge on both sides.
    let stage = spawn_stage(commands, body, theme, 320.0, 504.0);
    let mut header = None;
    commands.entity(stage).with_children(|parent| {
        header = Some(
            Md3NavigationDrawerHeader::new()
                .leading(Md3IconId::Home)
                .title("Field Planner")
                .subtitle("Feldplanung")
                .spawn(parent, theme),
        );
    });
    if let Some(header) = header {
        commands.entity(stage).with_children(|parent| {
            let _drawer = Md3NavigationDrawer::new(five_destinations())
                .selected_index(2)
                .variant(Md3NavigationDrawerVariant::Standard)
                .header(header)
                .spawn(parent, theme);
        });
    }

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Modal", 11.0);
    });
    let stage = spawn_stage(commands, body, theme, 320.0, 360.0);
    commands.entity(stage).with_children(|parent| {
        let _drawer = Md3NavigationDrawer::new(five_destinations())
            .selected_index(1)
            .variant(Md3NavigationDrawerVariant::Modal)
            .spawn(parent, theme);
    });
}

/// Top app bar variants: small, scrolled small, medium, large, and search.
fn spawn_top_app_bar(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Top app bar", theme);
    let body = spawn_column(commands, section);

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Small", 11.0);
    });
    let menu = Md3IconButton::new(Md3IconId::Menu)
        .tooltip("Menu")
        .label("Menu")
        .spawn(commands, body, theme);
    let more = Md3IconButton::new(Md3IconId::MoreVert)
        .tooltip("More")
        .label("More")
        .spawn(commands, body, theme);
    commands.entity(body).with_children(|parent| {
        // The Flutter gallery builds this bar at `toolbarHeight: 80`
        // so the title+subtitle column fits; the stock 56 dp height
        // cannot hold it.
        let _bar = Md3AppBar::new("Workspace")
            .subtitle("Navigation app bar")
            .toolbar_height_dp(80.0)
            .leading(menu)
            .trailing(more)
            .spawn(parent, theme);
    });

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Small – scrolled", 11.0);
    });
    let menu = Md3IconButton::new(Md3IconId::Menu)
        .tooltip("Menu")
        .label("Menu")
        .spawn(commands, body, theme);
    let more = Md3IconButton::new(Md3IconId::MoreVert)
        .tooltip("More")
        .label("More")
        .spawn(commands, body, theme);
    commands.entity(body).with_children(|parent| {
        let _bar = Md3AppBar::new("Workspace")
            .subtitle("Navigation app bar")
            .toolbar_height_dp(80.0)
            .scrolled(true)
            .leading(menu)
            .trailing(more)
            .spawn(parent, theme);
    });

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Medium", 11.0);
    });
    let more = Md3IconButton::new(Md3IconId::MoreVert)
        .tooltip("More")
        .label("More")
        .spawn(commands, body, theme);
    // The Flutter gallery stages this as a plain `AppBar` at 112 dp
    // with a centred `titleLarge`, clipped round at the bottom; the
    // kit bar defaults to the expanded sliver presentation, so opt
    // back to centred and clip the wrapper like the gallery does.
    commands.entity(body).with_children(|parent| {
        parent
            .spawn(Node {
                border_radius: BorderRadius::px(0.0, 0.0, 16.0, 16.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|bar_parent| {
                let _bar = Md3AppBar::new("Workspace")
                    .variant(Md3AppBarVariant::MediumFlexible)
                    .title_alignment(Md3AppBarTitleAlignment::Center)
                    .trailing(more)
                    .spawn(bar_parent, theme);
            });
    });

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Large", 11.0);
    });
    let more = Md3IconButton::new(Md3IconId::MoreVert)
        .tooltip("More")
        .label("More")
        .spawn(commands, body, theme);
    commands.entity(body).with_children(|parent| {
        parent
            .spawn(Node {
                border_radius: BorderRadius::px(0.0, 0.0, 28.0, 28.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|bar_parent| {
                let _bar = Md3AppBar::new("Workspace")
                    .variant(Md3AppBarVariant::LargeFlexible)
                    .title_alignment(Md3AppBarTitleAlignment::Center)
                    .trailing(more)
                    .spawn(bar_parent, theme);
            });
    });

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Center-aligned", 11.0);
    });
    let menu = Md3IconButton::new(Md3IconId::Menu)
        .tooltip("Menu")
        .label("Menu")
        .spawn(commands, body, theme);
    let more = Md3IconButton::new(Md3IconId::MoreVert)
        .tooltip("More")
        .label("More")
        .spawn(commands, body, theme);
    commands.entity(body).with_children(|parent| {
        let _bar = Md3AppBar::new("Workspace")
            .variant(Md3AppBarVariant::CenterAligned)
            .toolbar_height_dp(80.0)
            .leading(menu)
            .trailing(more)
            .spawn(parent, theme);
    });

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Search", 11.0);
        let _bar = Md3AppBar::new("Search")
            .variant(Md3AppBarVariant::SearchAppBar)
            .subtitle("Fields, orders, machines")
            .spawn(parent, theme);
    });

    // M3 flexible bars anchor their expanded title at the bottom and use the
    // variant's expanded type token (`headlineSmall`, 24 sp, plus the
    // `expandedTitlePadding`). This is the flexible variants' spawn
    // default; the alignment/token are passed explicitly here to mirror
    // the Flutter gallery's staging.
    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Medium – expanded title (bottom)", 11.0);
    });
    let more = Md3IconButton::new(Md3IconId::MoreVert)
        .tooltip("More")
        .label("More")
        .spawn(commands, body, theme);
    commands.entity(body).with_children(|parent| {
        parent
            .spawn(Node {
                border_radius: BorderRadius::px(0.0, 0.0, 16.0, 16.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|bar_parent| {
                let _bar = Md3AppBar::new("Workspace")
                    .variant(Md3AppBarVariant::MediumFlexible)
                    .title_alignment(Md3AppBarTitleAlignment::Bottom)
                    .title_style(Md3AppBarVariant::MediumFlexible.expanded_title_token())
                    .trailing(more)
                    .spawn(bar_parent, theme);
            });
    });

    // Flutter's `BackButton` / `CloseButton` are plain icon buttons with a
    // fixed glyph and the localized "Back"/"Close" tooltip.
    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Back and close buttons", 11.0);
    });
    let row = spawn_row(commands, body);
    let _back = Md3BackButton::new().spawn(commands, row, theme);
    let _close = Md3CloseButton::new().spawn(commands, row, theme);
}

/// Bottom app bar rendered through the docked expressive toolbar.
fn spawn_bottom_app_bar(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Bottom app bar", theme);
    let body = spawn_column(commands, section);

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Docked toolbar with actions", 11.0);
    });
    let items = spawn_toolbar_items(
        commands,
        body,
        theme,
        &[
            Md3IconId::Menu,
            Md3IconId::Search,
            Md3IconId::Edit,
            Md3IconId::Share,
        ],
    );
    spawn_toolbar(
        commands,
        body,
        theme,
        Md3ToolbarVariant::Docked,
        Md3ToolbarStyle::Standard,
        Md3ToolbarOrientation::Horizontal,
        &items,
        None,
    );

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "With docked FAB", 11.0);
    });
    // The FAB straddles the top edge of the bar, so the stage reserves room
    // above it instead of letting the toolbar clip the overhang.
    let stage = spawn_column(commands, body);
    commands.entity(stage).insert(Node {
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::FlexEnd,
        padding: UiRect::top(Val::Px(36.0)),
        ..default()
    });
    let fab = Md3Fab::new(Md3IconId::Edit)
        .tooltip("Edit")
        .spawn(commands, stage, theme);
    // M3 BottomAppBar docks the FAB at 0 dp resting elevation.
    commands.entity(fab).insert((
        ThemeElevation::new(ElevationLevel::Level0),
        Md3BaseElevation::new(ElevationLevel::Level0),
    ));
    let items = spawn_toolbar_items(
        commands,
        stage,
        theme,
        &[Md3IconId::Menu, Md3IconId::Search, Md3IconId::Share],
    );
    spawn_toolbar(
        commands,
        stage,
        theme,
        Md3ToolbarVariant::Docked,
        Md3ToolbarStyle::Standard,
        Md3ToolbarOrientation::Horizontal,
        &items,
        Some(fab),
    );
}

/// Builds the parity key of one tab strip.
///
/// The key mirrors the Flutter gallery's
/// `ValueKey('tabbar-$secondary-$scrollable-${labels.length}-$initialIndex-'
/// '$animationDuration')` (`navigation.dart`, `_tabs`). The duration segment
/// is Dart's `Duration.toString()` of the tuned duration: `Duration.zero`
/// under reduced motion, `null` otherwise.
///
/// Two strips share a key when every interpolated field matches (the icon
/// variants reuse the label variants' parameters), exactly as on the Flutter
/// side.
fn tab_bar_parity_key(
    theme: &Md3Theme,
    secondary: bool,
    scrollable: bool,
    tab_count: usize,
    initial_index: usize,
) -> &'static str {
    let duration = if theme.reduced_motion {
        "0:00:00.000000"
    } else {
        "null"
    };
    // `ParityKey` carries a `&'static str`; the section spawns once per
    // gallery build, so leaking the formatted key follows the existing
    // `tag_sheet_parity_key` precedent.
    Box::leak(
        format!("tabbar-{secondary}-{scrollable}-{tab_count}-{initial_index}-{duration}")
            .into_boxed_str(),
    )
}

/// One tab-strip caption above its strip.
///
/// Flutter's `_NavCaption` wraps the shared `_Caption` (8 dp above, 4 dp
/// below the text) plus a further 6 dp below, over a body column whose
/// children sit 10 dp apart in the crate: the caption text is 16 dp tall
/// (11 sp at the ambient `bodyMedium` 20/14 line-height ratio) with 8 dp
/// above it and 10 dp below.
///
/// The crate's default 1.2 line ratio would land the caption glyphs 3 dp low
/// in a 14 dp box, so the caption takes the ambient ratio and a -2 dp top
/// margin against the column's 10 dp row gap (8 dp above, 10 dp below, pitch
/// unchanged).
fn spawn_tab_caption(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme, text: &str) {
    let scheme = theme.color_scheme();
    parent.spawn((
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(11.0)),
            ..default()
        },
        LineHeight::RelativeToFont(20.0 / 14.0),
        TextColor(scheme.on_surface_variant),
        ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
        Node {
            margin: UiRect::new(Val::ZERO, Val::ZERO, Val::Px(-2.0), Val::ZERO),
            ..default()
        },
    ));
}

/// Primary and secondary tab strips, fixed and scrollable.
///
/// The strips mirror the Flutter gallery's `_tabs` construction
/// (`tools/md3_gallery_flutter/lib/sections/navigation.dart`): explicit
/// `Tab(height: 48)` (72 for icon-and-label), `indicatorWeight: 0` with a
/// custom indicator, `dividerHeight: 0`, and `TabAlignment.start` for the
/// scrollable strips instead of Flutter's `startOffset` default. Net strip
/// heights are therefore 48 dp (72 dp icon-and-label), not the `Md3Tabs`
/// defaults of 48/74 dp.
///
/// The gallery's explicit `indicatorPadding` bottoms (12 dp text, 8 dp
/// icon-and-label) are passed through `indicator_bottom_dp`, since the stock
/// framework default is `0` (md-nav WP-12, re-audit NAV-09).
fn spawn_tabs(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Tabs", theme);
    let body = spawn_column(commands, section);

    commands.entity(body).with_children(|parent| {
        spawn_tab_caption(parent, theme, "Primary – fixed");
        let tabs = Md3Tabs::new(["Overview", "Tokens", "Widgets"])
            .variant(Md3TabsVariant::Primary)
            .selected_index(1)
            .tab_height_dp(48.0)
            .indicator_bottom_dp(12.0)
            .indicator_weight_dp(0.0)
            .divider_height_dp(0.0)
            .spawn(parent, theme);
        parent
            .commands()
            .entity(tabs)
            .insert(ParityKey(tab_bar_parity_key(theme, false, false, 3, 1)));

        spawn_tab_caption(parent, theme, "Primary – scrollable");
        let tabs = Md3Tabs::new(SCROLLABLE_TABS)
            .variant(Md3TabsVariant::Primary)
            .scrollable(true)
            .selected_index(1)
            .tab_alignment(Md3TabAlignment::Start)
            .tab_height_dp(48.0)
            .indicator_bottom_dp(12.0)
            .indicator_weight_dp(0.0)
            .divider_height_dp(0.0)
            .spawn(parent, theme);
        parent
            .commands()
            .entity(tabs)
            .insert(ParityKey(tab_bar_parity_key(
                theme,
                false,
                true,
                SCROLLABLE_TABS.len(),
                1,
            )));

        spawn_tab_caption(parent, theme, "Secondary – fixed");
        let tabs = Md3Tabs::new(["Overview", "Tokens", "Widgets"])
            .variant(Md3TabsVariant::Secondary)
            .selected_index(2)
            .tab_height_dp(48.0)
            .indicator_bottom_dp(12.0)
            .indicator_weight_dp(0.0)
            .divider_height_dp(0.0)
            .spawn(parent, theme);
        parent
            .commands()
            .entity(tabs)
            .insert(ParityKey(tab_bar_parity_key(theme, true, false, 3, 2)));

        spawn_tab_caption(parent, theme, "Secondary – scrollable");
        let tabs = Md3Tabs::new(SCROLLABLE_TABS)
            .variant(Md3TabsVariant::Secondary)
            .scrollable(true)
            .selected_index(1)
            .tab_alignment(Md3TabAlignment::Start)
            .tab_height_dp(48.0)
            .indicator_bottom_dp(12.0)
            .indicator_weight_dp(0.0)
            .divider_height_dp(0.0)
            .spawn(parent, theme);
        parent
            .commands()
            .entity(tabs)
            .insert(ParityKey(tab_bar_parity_key(
                theme,
                true,
                true,
                SCROLLABLE_TABS.len(),
                1,
            )));

        spawn_tab_caption(parent, theme, "Primary – icons");
        let tabs = Md3Tabs::from_specs([
            Md3TabSpec::icon(Md3IconId::Home),
            Md3TabSpec::icon(Md3IconId::Star),
            Md3TabSpec::icon(Md3IconId::Settings),
        ])
        .variant(Md3TabsVariant::Primary)
        .selected_index(0)
        .tab_height_dp(48.0)
        .indicator_bottom_dp(12.0)
        .indicator_weight_dp(0.0)
        .divider_height_dp(0.0)
        .spawn(parent, theme);
        parent
            .commands()
            .entity(tabs)
            .insert(ParityKey(tab_bar_parity_key(theme, false, false, 3, 0)));

        spawn_tab_caption(parent, theme, "Primary – icon and label");
        let tabs = Md3Tabs::from_specs([
            Md3TabSpec::icon_label(Md3IconId::Home, "Overview"),
            Md3TabSpec::icon_label(Md3IconId::Star, "Tokens"),
            Md3TabSpec::icon_label(Md3IconId::Settings, "Widgets"),
        ])
        .variant(Md3TabsVariant::Primary)
        .selected_index(1)
        .tab_height_dp(72.0)
        .indicator_bottom_dp(8.0)
        .indicator_weight_dp(0.0)
        .divider_height_dp(0.0)
        .spawn(parent, theme);
        parent
            .commands()
            .entity(tabs)
            .insert(ParityKey(tab_bar_parity_key(theme, false, false, 3, 1)));

        spawn_tab_caption(parent, theme, "Secondary – icon and label");
        let tabs = Md3Tabs::from_specs([
            Md3TabSpec::icon_label(Md3IconId::Home, "Overview"),
            Md3TabSpec::icon_label(Md3IconId::Star, "Tokens"),
            Md3TabSpec::icon_label(Md3IconId::Settings, "Widgets"),
        ])
        .variant(Md3TabsVariant::Secondary)
        .selected_index(2)
        .tab_height_dp(72.0)
        .indicator_bottom_dp(8.0)
        .indicator_weight_dp(0.0)
        .divider_height_dp(0.0)
        .spawn(parent, theme);
        parent
            .commands()
            .entity(tabs)
            .insert(ParityKey(tab_bar_parity_key(theme, true, false, 3, 2)));
    });
}

/// Docked and floating expressive toolbars in both colour treatments.
fn spawn_toolbars(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Toolbars", theme);
    let body = spawn_column(commands, section);

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Docked – standard", 11.0);
    });
    let items = spawn_toolbar_items(
        commands,
        body,
        theme,
        &[
            Md3IconId::Menu,
            Md3IconId::Search,
            Md3IconId::Edit,
            Md3IconId::Share,
        ],
    );
    spawn_toolbar(
        commands,
        body,
        theme,
        Md3ToolbarVariant::Docked,
        Md3ToolbarStyle::Standard,
        Md3ToolbarOrientation::Horizontal,
        &items,
        None,
    );

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Docked – vibrant", 11.0);
    });
    let items = spawn_toolbar_items(
        commands,
        body,
        theme,
        &[
            Md3IconId::Menu,
            Md3IconId::Search,
            Md3IconId::Edit,
            Md3IconId::Share,
        ],
    );
    spawn_toolbar(
        commands,
        body,
        theme,
        Md3ToolbarVariant::Docked,
        Md3ToolbarStyle::Vibrant,
        Md3ToolbarOrientation::Horizontal,
        &items,
        None,
    );

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Floating – horizontal", 11.0);
    });
    let items = spawn_toolbar_items(
        commands,
        body,
        theme,
        &[Md3IconId::Menu, Md3IconId::Edit, Md3IconId::Share],
    );
    let row = spawn_row(commands, body);
    spawn_toolbar(
        commands,
        row,
        theme,
        Md3ToolbarVariant::Floating,
        Md3ToolbarStyle::Standard,
        Md3ToolbarOrientation::Horizontal,
        &items,
        None,
    );

    commands.entity(body).with_children(|parent| {
        spawn_caption_child(parent, theme, "Floating – vertical", 11.0);
    });
    let items = spawn_toolbar_items(
        commands,
        body,
        theme,
        &[Md3IconId::Menu, Md3IconId::Edit, Md3IconId::Share],
    );
    // Flutter's vertical floating toolbar items are 40x56 with an 8 dp pitch
    // gap (64 dp per item); the standard icon buttons are 48 dp tall, so
    // stretch this demo's items to 56 dp to match the 64 dp pitch.
    for item in &items {
        commands
            .entity(*item)
            .entry::<Node>()
            .and_modify(|mut node| node.height = Val::Px(56.0));
    }
    let row = spawn_row(commands, body);
    spawn_toolbar(
        commands,
        row,
        theme,
        Md3ToolbarVariant::Floating,
        Md3ToolbarStyle::Vibrant,
        Md3ToolbarOrientation::Vertical,
        &items,
        None,
    );
}

//! 1:1 parity port of the Flutter `material_ui` 1.12.0 navigation tests.
//!
//! The suite mirrors official Flutter widget tests for the top app bar, the
//! bottom app bar / toolbar, navigation bar, navigation rail, navigation
//! drawer, tabs, and the search surfaces. Every test cites the Flutter file
//! and behaviour it ports. All ported cases are active and match the Flutter
//! defaults.
//!
//! The harness mirrors `tests/components_navigation.rs`: `MinimalPlugins`
//! plus `Md3Plugin`, no renderer, window, or asset server.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(clippy::module_name_repetitions)]
// Test names are quoted verbatim from Flutter, including CamelCase widget
// names inside prose such as `TabBar` and `NavigationBar`.
#![allow(clippy::doc_markdown)]
#![allow(clippy::assert_is_empty, clippy::expect_used)]
#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::shared::selected_indicators;
use common::{
    children_of, component, destinations, indicator_of, navigation_items, node, scrims, settle,
    spawn_ui, tab_items, test_app, tick_n,
};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, BorderRadius, Display, Overflow, OverflowAxis, Val};
use bevy::ui_widgets::Activate;

use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarSearchField, Md3AppBarState, Md3AppBarVariant, Md3NavigationBar,
    Md3NavigationDrawer, Md3NavigationDrawerVariant, Md3NavigationRail, Md3NavigationState,
    Md3Tabs, Md3TabsState, Md3TabsVariant, Md3Toolbar, Md3ToolbarSpec,
};
use bevy_ui_material::components::text_inputs::Md3Search;
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
use bevy_ui_material::core::events::{DismissReason, Md3Dismissed, Md3SelectionChanged};
use bevy_ui_material::{
    ElevationLevel, Md3ScrollViewport, Md3Theme, SemanticToken, ThemeBackgroundColor,
    ThemeElevation, ThemeTextColor, ThemeTypography, TypeScaleToken,
};

/// Tolerance for every floating-point comparison.
const EPSILON: f32 = 1e-3;

/// Semantic events observed by the tests.
#[derive(Resource, Default)]
struct NavigationEvents {
    selections: Vec<(Entity, usize)>,
    dismissals: Vec<(Entity, DismissReason)>,
}

/// Registers observers that record selection and dismissal events.
fn track_navigation_events(app: &mut App) {
    app.init_resource::<NavigationEvents>();
    app.add_observer(
        |event: On<Md3SelectionChanged>, mut events: ResMut<NavigationEvents>| {
            events.selections.push((event.entity, event.index));
        },
    );
    app.add_observer(
        |event: On<Md3Dismissed>, mut events: ResMut<NavigationEvents>| {
            events.dismissals.push((event.entity, event.reason));
        },
    );
}

/// Returns the accessibility metadata on `entity`.
fn meta(app: &App, entity: Entity) -> Md3A11yMeta {
    app.world()
        .entity(entity)
        .get::<Md3A11yMeta>()
        .expect("a11y metadata")
        .clone()
}

/// Returns the theme text token of the node whose text equals `label`.
fn text_token(app: &mut App, label: &str) -> SemanticToken {
    let world = app.world_mut();
    let mut query = world.query::<(&Text, &ThemeTypography, &ThemeTextColor)>();
    let mut iter = query.iter(world);
    iter.find_map(|(text, _, token)| (text.0.as_str() == label).then_some(token.0))
        .expect("label text node")
}

/// Returns the typography token of the node whose text equals `label`.
fn text_typography(app: &mut App, label: &str) -> TypeScaleToken {
    let world = app.world_mut();
    let mut query = world.query::<(&Text, &ThemeTypography)>();
    let mut iter = query.iter(world);
    iter.find_map(|(text, typography)| (text.0.as_str() == label).then_some(typography.0))
        .expect("label text node")
}

/// `AppBar` M3 defaults: 56 dp height (`kToolbarHeight`), `surface`
/// fill, 0 dp resting elevation, no drop shadow, `onSurface` title.
///
/// Ports `test/app_bar_test.dart` ("Material3 - AppBar uses the specified
/// elevation or defaults to 0") and `_AppBarDefaultsM3`.
#[test]
fn app_bar_small_matches_flutter_defaults() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Planning").spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(bar)
        .get::<Md3AppBarState>()
        .expect("app bar state");
    assert_eq!(state.variant, Md3AppBarVariant::Small);
    assert!(!state.scrolled);
    assert_eq!(state.fill_token(), SemanticToken::Surface);
    assert!((state.height_dp() - 56.0).abs() < EPSILON);
    assert_eq!(node(&app, bar).min_height, Val::Px(56.0));
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("elevation")
            .level,
        ElevationLevel::Level0
    );
    assert!(
        app.world()
            .entity(bar)
            .get::<bevy::ui::BoxShadow>()
            .is_none()
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<BackgroundColor>()
            .expect("background")
            .0,
        scheme.surface
    );
    assert_eq!(text_token(&mut app, "Planning"), SemanticToken::OnSurface);
}

/// Scrolled-under app bars switch the fill from `surface` to
/// `surfaceContainer` tinted at the 3 dp rung while keeping
/// `shadowColor: Colors.transparent`.
///
/// Ports `test/app_bar_test.dart` ("scrolledUnderElevation").
#[test]
fn app_bar_scrolled_under_uses_surface_container() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Planning").spawn(parent, theme)
    });
    app.update();

    app.world_mut()
        .entity_mut(bar)
        .insert(Md3AppBarState::new(Md3AppBarVariant::Small).with_scrolled(true));
    settle(&mut app);

    assert!(
        app.world()
            .entity(bar)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "the 3 dp tint snapshot replaces the token binding"
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<BackgroundColor>()
            .expect("scrolled background")
            .0,
        bevy_ui_material::foundations::elevation::apply_surface_tint(
            scheme.surface_container,
            Some(scheme.surface_tint()),
            3.0
        ),
        "surfaceContainer with the scheme tint composited at 3 dp"
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("scrolled elevation")
            .level,
        ElevationLevel::Level2,
        "M3 `scrolledUnderElevation` default is 3 dp (`app_bar.dart:950-955`)"
    );
}

/// Every M3 top app bar height matches Flutter's token database.
///
/// Ports `test/app_bar_test.dart` ("AppBar dimensions, with and without
/// bottom, primary") plus `_MediumScrollUnderFlexibleConfig` and
/// `_LargeScrollUnderFlexibleConfig`.
#[test]
fn app_bar_variant_heights_match_flutter() {
    assert!((Md3AppBarVariant::Small.height_dp() - 56.0).abs() < EPSILON);
    assert!((Md3AppBarVariant::MediumFlexible.height_dp() - 112.0).abs() < EPSILON);
    assert!((Md3AppBarVariant::LargeFlexible.height_dp() - 152.0).abs() < EPSILON);
    assert!((Md3AppBarVariant::SearchAppBar.height_dp() - 56.0).abs() < EPSILON);
    assert_eq!(Md3AppBarVariant::ALL.len(), 4);
    assert!(Md3AppBarVariant::MediumFlexible.is_flexible());
    assert!(Md3AppBarVariant::LargeFlexible.is_flexible());
    assert!(!Md3AppBarVariant::Small.is_flexible());
    assert!(Md3AppBarVariant::SearchAppBar.has_search_field());
}

/// Search app bars embed exactly one search placeholder tagged as a
/// `SearchBox` on `surfaceContainerHigh`, like Flutter's `SearchBar`.
///
/// Ports `test/search_anchor_test.dart` ("SearchBar defaults").
#[test]
fn app_bar_search_variant_embeds_search_field() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Search")
            .variant(Md3AppBarVariant::SearchAppBar)
            .spawn(parent, theme)
    });
    app.update();

    let fields = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3AppBarSearchField>>();
        query.iter(world).collect::<Vec<_>>()
    };
    assert_eq!(fields.len(), 1);
    let field_meta = meta(&app, fields[0]);
    assert_eq!(field_meta.role, Md3A11yRole::SearchBox);
    assert_eq!(field_meta.label.as_deref(), Some("Search"));
    // WP-9: the fill lives on the embedded search's bar container.
    let bar_container = children_of(&app, fields[0])[0];
    assert_eq!(
        app.world()
            .entity(bar_container)
            .get::<BackgroundColor>()
            .expect("search fill")
            .0,
        scheme.surface_container_high
    );
}

/// Navigation bar defaults: 80 dp height, `surfaceContainer` fill, one
/// 64x32 `secondaryContainer` stadium pill, and four rendered destinations.
///
/// Ports `test/navigation_bar_test.dart` ("Material3 - NavigationBar uses
/// proper defaults when no parameters are given").
#[test]
fn navigation_bar_defaults_match_flutter() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(4))
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(bar)
        .get::<Md3NavigationState>()
        .expect("navigation state");
    assert_eq!(state.selected_index, 1);
    assert_eq!(node(&app, bar).height, Val::Px(80.0));
    assert_eq!(node(&app, bar).min_height, Val::Px(80.0));
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<BackgroundColor>()
            .expect("bar fill")
            .0,
        scheme.surface_container
    );
    assert_eq!(children_of(&app, bar).len(), 4);

    let pills = selected_indicators(&mut app);
    assert_eq!(pills.len(), 1);
    let pill = node(&app, pills[0]);
    assert_eq!(pill.width, Val::Px(64.0));
    assert_eq!(pill.height, Val::Px(32.0));
    assert_eq!(pill.border_radius, BorderRadius::px(16.0, 16.0, 16.0, 16.0));
    assert_eq!(
        app.world()
            .entity(pills[0])
            .get::<BackgroundColor>()
            .expect("pill fill")
            .0,
        scheme.secondary_container
    );
}

/// Tapping a destination moves the selection and emits exactly one
/// `Md3SelectionChanged` from the bar.
///
/// Ports `test/navigation_bar_test.dart` ("Navigation bar updates destinations
/// when tapped") and "Navigation indicator moves to selected item".
#[test]
fn navigation_bar_selects_destination_and_emits_event() {
    let mut app = test_app();
    track_navigation_events(&mut app);
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    app.update();

    let items = navigation_items(&mut app);
    app.world_mut().trigger(Activate { entity: items[2].0 });
    settle(&mut app);

    let state = *app
        .world()
        .entity(bar)
        .get::<Md3NavigationState>()
        .expect("updated state");
    assert_eq!(state.selected_index, 2);
    assert_eq!(
        app.world().resource::<NavigationEvents>().selections,
        vec![(bar, 2)]
    );
}

/// Navigation-bar destinations expose a tab role with a selected state for
/// the active item only, and a tab-position description (md-nav WP-2, N-27).
///
/// Ports `test/navigation_bar_test.dart` ("Navigation bar semantics") and
/// Flutter's `tabBar`/`tab` semantics (`navigation_bar.dart:293-306`).
#[test]
fn navigation_bar_semantics_expose_selected_button() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    app.update();

    let items = navigation_items(&mut app);
    let first = meta(&app, items[0].0);
    assert_eq!(first.role, Md3A11yRole::Tab);
    assert!(first.selected);
    assert_eq!(first.label.as_deref(), Some("Destination 0"));
    assert_eq!(first.description.as_deref(), Some("Tab 1 of 3"));

    let second = meta(&app, items[1].0);
    assert_eq!(second.role, Md3A11yRole::Tab);
    assert!(!second.selected);
    assert_eq!(second.label.as_deref(), Some("Destination 1"));
    assert_eq!(second.description.as_deref(), Some("Tab 2 of 3"));
}

/// Navigation rail collapsed and extended widths match Flutter (80 dp and
/// 256 dp).
///
/// Ports `test/navigation_rail_test.dart` ("Renders at the correct default
/// width - [labelType]=none (default)") and "Extended rail final width can be
/// changed".
#[test]
fn navigation_rail_widths_match_flutter() {
    let mut app = test_app();
    let collapsed = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    assert_eq!(node(&app, collapsed).min_width, Val::Px(80.0));

    let expanded = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .expanded(true)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(node(&app, expanded).min_width, Val::Px(256.0));
    assert!((Md3NavigationRail::<()>::width_dp(false) - 80.0).abs() < EPSILON);
    assert!((Md3NavigationRail::<()>::width_dp(true) - 256.0).abs() < EPSILON);
}

/// A collapsed rail uses Flutter's 56x32 `secondaryContainer` stadium
/// indicator.
///
/// Ports `test/navigation_rail_test.dart` ("Renders only icons -
/// [labelType]=none (default)") and `_RailDestination`.
#[test]
fn navigation_rail_collapsed_indicator_is_56_by_32() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();

    let pills = selected_indicators(&mut app);
    assert_eq!(pills.len(), 1);
    let pill = node(&app, pills[0]);
    assert_eq!(pill.width, Val::Px(56.0));
    assert_eq!(pill.height, Val::Px(32.0));
    assert_eq!(pill.border_radius, BorderRadius::px(16.0, 16.0, 16.0, 16.0));
    assert_eq!(
        app.world()
            .entity(pills[0])
            .get::<BackgroundColor>()
            .expect("pill fill")
            .0,
        scheme.secondary_container
    );
}

/// An open standard drawer uses `surfaceContainerLow`, 56 dp rows, a
/// stadium-shaped `secondaryContainer` active row, and exposes its
/// destinations as flex children.
///
/// Ports `test/navigation_drawer_test.dart` ("NavigationDrawer uses proper
/// defaults when no parameters are given").
#[test]
fn navigation_drawer_defaults_match_flutter() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3)).spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(drawer)
        .get::<Md3NavigationState>()
        .expect("drawer state");
    assert!(state.drawer_open);
    let drawer_node = node(&app, drawer);
    assert_eq!(drawer_node.display, Display::Flex);
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<BackgroundColor>()
            .expect("drawer fill")
            .0,
        scheme.surface_container_low
    );

    let items = navigation_items(&mut app);
    assert_eq!(items.len(), 3);
    let active = node(&app, items[0].0);
    assert_eq!(active.min_height, Val::Px(56.0));
    assert_eq!(
        active.border_radius,
        BorderRadius::px(28.0, 28.0, 28.0, 28.0)
    );
    assert_eq!(
        app.world()
            .entity(indicator_of(&app, items[0].0).expect("active pill"))
            .get::<BackgroundColor>()
            .expect("active row")
            .0,
        scheme.secondary_container
    );
}

/// Activating a modal drawer scrim hides the drawer and emits
/// `Md3Dismissed` with `OutsideClick`.
///
/// Ports `test/navigation_drawer_test.dart` ("NavigationDrawer can update
/// background color") and `test/drawer_test.dart` (barrier dismissal).
#[test]
fn navigation_drawer_modal_scrim_dismisses() {
    let mut app = test_app();
    track_navigation_events(&mut app);
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .spawn(parent, theme)
    });
    app.update();

    let scrims = scrims(&mut app);
    assert_eq!(scrims.len(), 1);
    app.world_mut().trigger(Activate { entity: scrims[0] });
    tick_n(&mut app, Duration::from_millis(100), 6);

    assert!(
        !app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("dismissed state")
            .drawer_open
    );
    assert_eq!(node(&app, drawer).display, Display::None);
    assert_eq!(
        app.world().resource::<NavigationEvents>().dismissals,
        vec![(drawer, DismissReason::OutsideClick)]
    );
}

/// Primary tabs use a 3 dp `primary` indicator and the `primary` colour for
/// the selected label, with `onSurfaceVariant` for unselected labels.
///
/// Ports `test/tabs_test.dart` ("TabBar default tab indicator (primary)" and
/// "TabBar default selected/unselected label style (primary)").
#[test]
fn tabs_primary_indicator_matches_flutter() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(tabs)
        .get::<Md3TabsState>()
        .expect("tabs state");
    assert_eq!(state.variant, Md3TabsVariant::Primary);
    assert!(!state.scrollable);
    assert_eq!(state.selected_index, 0);

    let pills = selected_indicators(&mut app);
    assert_eq!(pills.len(), 1);
    // Painted 3 dp bar; node is the pill half (see `tab_custom::spawn_tab`).
    assert_eq!(node(&app, pills[0]).height, Val::Px(6.0));
    assert_eq!(
        app.world()
            .entity(pills[0])
            .get::<BackgroundColor>()
            .expect("indicator fill")
            .0,
        scheme.primary
    );
    assert_eq!(text_token(&mut app, "Overview"), SemanticToken::Primary);
    assert_eq!(
        text_token(&mut app, "Projects"),
        SemanticToken::OnSurfaceVariant
    );
}

/// Secondary tabs use a 2 dp `primary` indicator while the selected label
/// stays on `onSurface`.
///
/// Ports `test/tabs_test.dart` ("TabBar default tab indicator (secondary)" and
/// "TabBar default selected/unselected label style (secondary)").
#[test]
fn tabs_secondary_indicator_matches_flutter() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["All", "Active", "Archive"])
            .variant(Md3TabsVariant::Secondary)
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();

    let pills = selected_indicators(&mut app);
    assert_eq!(pills.len(), 1);
    assert_eq!(node(&app, pills[0]).height, Val::Px(2.0));
    assert_eq!(
        app.world()
            .entity(pills[0])
            .get::<BackgroundColor>()
            .expect("indicator fill")
            .0,
        scheme.primary
    );
    assert_eq!(text_token(&mut app, "Active"), SemanticToken::OnSurface);
}

/// Scrollable tabs expose horizontal overflow through `Md3ScrollViewport`.
///
/// Ports `test/tabs_test.dart` ("Scrollable TabBar tap selects tab").
#[test]
fn tabs_scrollable_exposes_viewport() {
    let mut app = test_app();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["All", "Active", "Archive"])
            .variant(Md3TabsVariant::Secondary)
            .scrollable(true)
            .spawn(parent, theme)
    });
    app.update();

    assert_eq!(
        node(&app, tabs).overflow,
        Overflow {
            x: OverflowAxis::Scroll,
            y: OverflowAxis::Clip,
        }
    );
    assert!(
        app.world()
            .entity(tabs)
            .get::<Md3ScrollViewport>()
            .is_some()
    );
    let state = *app
        .world()
        .entity(tabs)
        .get::<Md3TabsState>()
        .expect("tabs state");
    assert!(state.scrollable);
    assert_eq!(state.variant, Md3TabsVariant::Secondary);
}

/// Tapping a tab moves the selection and emits one `Md3SelectionChanged`.
///
/// Ports `test/tabs_test.dart` ("TabBar tap selects tab").
#[test]
fn tabs_selects_tab() {
    let mut app = test_app();
    track_navigation_events(&mut app);
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"]).spawn(parent, theme)
    });
    app.update();

    let items = tab_items(&mut app);
    app.world_mut().trigger(Activate { entity: items[2].0 });
    settle(&mut app);

    assert_eq!(
        app.world()
            .entity(tabs)
            .get::<Md3TabsState>()
            .expect("updated tabs state")
            .selected_index,
        2
    );
    assert_eq!(
        app.world().resource::<NavigationEvents>().selections,
        vec![(tabs, 2)]
    );
}

/// Flutter applies `scrolledUnderElevation: 3.0` as *tonal* elevation: the
/// scheme surface tint composites over the fill at 3 dp while
/// `shadowColor` stays transparent, so the crate binds
/// [`ElevationLevel::Level2`] with a transparent shadow.
///
/// Ports `test/app_bar_test.dart` ("scrolledUnderElevation").
#[test]
fn app_bar_scrolled_under_elevation_matches_flutter() {
    let mut app = test_app();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Planning").spawn(parent, theme)
    });
    app.update();
    app.world_mut()
        .entity_mut(bar)
        .insert(Md3AppBarState::new(Md3AppBarVariant::Small).with_scrolled(true));
    settle(&mut app);

    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("scrolled elevation")
            .level,
        ElevationLevel::Level2
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<bevy_ui_material::foundations::elevation::ThemeShadowColor>()
            .map(|shadow| shadow.0),
        Some(bevy::color::Color::NONE),
        "the default shadow stays transparent (no drop shadow)"
    );
}

/// Flutter's M3 `BottomAppBar` is 80 dp with 3 dp elevation, which the docked
/// toolbar mirrors.
///
/// Ports `test/bottom_app_bar_test.dart` ("Material3 - BottomAppBar adds
/// bottom padding to height") and `_BottomAppBarDefaultsM3`.
#[test]
fn bottom_app_bar_height_and_elevation_match_flutter() {
    let mut app = test_app();
    let toolbar = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new().spawn(parent, theme)
    });
    app.update();

    let spec = *app
        .world()
        .entity(toolbar)
        .get::<Md3ToolbarSpec>()
        .expect("toolbar spec");
    let height = spec.height_dp();
    assert!(
        (height - 80.0).abs() < EPSILON,
        "Flutter BottomAppBar is 80 dp, got {height}"
    );
    // WP-3 (N-08): docked BottomAppBar is tonal-only (shadow transparent).
    assert_eq!(spec.elevation(), ElevationLevel::Level0);
}

/// Flutter's M3 navigation bar is tonal-only: it paints the surface-container
/// fill and sets the shadow colour to transparent, so no elevation or drop
/// shadow is attached.
///
/// Ports `test/navigation_bar_test.dart` ("Material3 - NavigationBar uses
/// proper defaults when no parameters are given").
#[test]
fn navigation_bar_is_tonal_only() {
    let mut app = test_app();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    app.update();

    assert!(app.world().entity(bar).get::<ThemeElevation>().is_none());
    assert!(
        app.world()
            .entity(bar)
            .get::<bevy::ui::BoxShadow>()
            .is_none()
    );
}

/// Closing a modal drawer hides Flutter's modal barrier: the scrim becomes
/// non-displaying and unpickable.
///
/// Ports `test/drawer_test.dart` ("Drawer barrier is dismissible by default").
#[test]
fn navigation_scrim_is_hidden_after_dismissal() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .spawn(parent, theme)
    });
    app.update();

    let scrims = scrims(&mut app);
    assert_eq!(scrims.len(), 1);
    app.world_mut().trigger(Activate { entity: scrims[0] });
    tick_n(&mut app, Duration::from_millis(100), 6);

    assert_eq!(node(&app, scrims[0]).display, Display::None);
}

/// Flutter's extended navigation rail hides the selection indicator.
///
/// Ports `test/navigation_rail_test.dart` ("Extended rail animates the width
/// and labels appear").
#[test]
fn navigation_rail_extended_hides_indicator() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .expanded(true)
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();

    assert!(selected_indicators(&mut app).is_empty());
}

/// Flutter uses `labelMedium` (12 sp) for rail labels in the extended state.
///
/// Ports `test/navigation_rail_test.dart` ("Renders icons and labels -
/// [labelType]=all").
#[test]
fn navigation_rail_expanded_label_typography_matches_flutter() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .expanded(true)
            .spawn(parent, theme)
    });
    app.update();

    assert_eq!(
        text_typography(&mut app, "Destination 0"),
        TypeScaleToken::LabelMedium
    );
}

/// Flutter's `Drawer` defaults to the Material spec width of 304 dp.
///
/// Ports `test/drawer_test.dart` ("Drawer width defaults to Material spec").
#[test]
fn navigation_drawer_width_matches_flutter() {
    let mut app = test_app();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3)).spawn(parent, theme)
    });
    app.update();

    assert_eq!(node(&app, drawer).width, Val::Px(304.0));
}

/// Flutter paints the selected drawer label in `onSecondaryContainer`.
///
/// Ports `test/navigation_drawer_test.dart` ("NavigationDrawer uses proper
/// defaults when no parameters are given").
#[test]
fn navigation_drawer_selected_label_color_matches_flutter() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3)).spawn(parent, theme)
    });
    app.update();

    assert_eq!(
        text_token(&mut app, "Destination 0"),
        SemanticToken::OnSecondaryContainer
    );
}

/// The gallery's primary tab indicator is a centred 24 dp bar with 3 dp top
/// corners.
///
/// Ports `test/tabs_test.dart` ("Material 3 primary tab indicator has a
/// minimum width of 24dp") and mirrors the Flutter gallery's
/// `_PrimaryTabIndicatorPainter`.
#[test]
fn tabs_primary_indicator_geometry_matches_flutter() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"]).spawn(parent, theme)
    });
    app.update();

    let pills = selected_indicators(&mut app);
    assert_eq!(pills.len(), 1);
    let pill = node(&app, pills[0]);
    assert_eq!(pill.width, Val::Px(24.0));
    assert_eq!(pill.border_radius, BorderRadius::px(3.0, 3.0, 3.0, 3.0));
}

/// After selecting a secondary tab, Flutter keeps the label on `onSurface`.
///
/// Ports `test/tabs_test.dart` ("TabBar tap selects tab" and "TabBar default
/// selected/unselected label style (secondary)").
#[test]
fn tabs_secondary_label_color_after_selection_matches_flutter() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"])
            .variant(Md3TabsVariant::Secondary)
            .spawn(parent, theme)
    });
    app.update();

    let items = tab_items(&mut app);
    app.world_mut().trigger(Activate { entity: items[2].0 });
    settle(&mut app);

    assert_eq!(text_token(&mut app, "C"), SemanticToken::OnSurface);
}

/// Flutter's M3 `SearchBar` is 56 dp high, stadium-shaped, elevated 6 dp and
/// filled with `surfaceContainerHigh`; the crate's `Md3Search` matches those
/// defaults.
///
/// Ports `test/search_anchor_test.dart` ("SearchBar defaults").
#[test]
fn search_bar_matches_flutter_defaults() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let root = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new().placeholder("Search").spawn(parent, theme)
    });
    app.update();

    let search_meta = meta(&app, root);
    assert_eq!(search_meta.role, Md3A11yRole::SearchBox);
    assert_eq!(search_meta.label.as_deref(), Some("Search"));
    let bars = children_of(&app, root);
    assert_eq!(bars.len(), 1);
    // WP-9 (N-33): elevation sits on the bar container.
    assert_eq!(
        component::<ThemeElevation>(&app, bars[0]).level,
        ElevationLevel::Level3
    );
    let bar = node(&app, bars[0]);
    assert_eq!(bar.min_height, Val::Px(56.0));
    assert_eq!(bar.border_radius, BorderRadius::px(28.0, 28.0, 28.0, 28.0));
    assert_eq!(
        app.world()
            .entity(bars[0])
            .get::<BackgroundColor>()
            .expect("bar fill")
            .0,
        scheme.surface_container_high
    );
}

/// Flutter's `SearchView` paints `surfaceContainerHigh`.
///
/// Ports `test/search_anchor_test.dart` ("The search view defaults").
#[test]
fn search_view_background_matches_flutter() {
    let mut app = test_app();
    let root = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .placeholder("Search")
            .expanded(true)
            .spawn(parent, theme)
    });
    app.update();

    let parts = children_of(&app, root);
    assert!(parts.len() >= 2);
    // WP-29-1/F-47/F-48: the barrier mounts at the viewport/route root
    // outside the search root; the panel is the direct second child.
    let panel = parts[1];
    assert_eq!(
        app.world()
            .entity(panel)
            .get::<ThemeBackgroundColor>()
            .expect("search panel token")
            .0,
        SemanticToken::SurfaceContainerHigh
    );
}

/// Flutter's M3 `SearchBar` is at least 56 dp high; the search placeholder
/// embedded in the search app bar matches that height.
///
/// Ports `test/search_anchor_test.dart` ("SearchBar defaults").
#[test]
fn search_field_height_matches_flutter() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Search")
            .variant(Md3AppBarVariant::SearchAppBar)
            .spawn(parent, theme)
    });
    app.update();

    let field = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3AppBarSearchField>>();
        query.iter(world).next().expect("search field")
    };
    // WP-9: the Md3Search root is auto-height; its bar container is the
    // 56 dp field (the variant's stacked height is 128 dp overall).
    let bar_container = children_of(&app, field)[0];
    assert_eq!(node(&app, bar_container).min_height, Val::Px(56.0));
}

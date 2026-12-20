//! md-nav WP-26-6 acceptance tests (re-audit-8 NAV-01/02/04/13):
//! continuous rail `groupAlignment`, app-bar
//! elevation/shadow/tint resolution, the app-bar `flexibleSpace`
//! slot (static and collapse-link driven), and the search-bar
//! direct setters. Flutter refs inline
//! (`navigation_rail.dart:566`, `app_bar.dart:203-207,948-955,1195`,
//! `search_anchor.dart:1422-1429,1866-1867`).

use super::common::{children_of, destinations, settle, spawn_ui, test_app};
use super::subtree;

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::prelude::Node;
use bevy::ui::{
    BackgroundColor, BorderColor, JustifyContent, Overflow, PositionType, ScrollPosition, Val,
};

use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3AppBarState, Md3AppBarToolbarRow, Md3AppBarVariant, Md3NavigationRail,
    Md3NavigationRailGroup, Md3SliverLinkOptions,
};
use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3SearchBarContainer, Md3SearchBarOverlayColor, Md3SearchStyle,
};
use bevy_ui_material::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use bevy_ui_material::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeColorAlpha};
use bevy_ui_material::{Md3AppBarThemeData, Md3SearchBarThemeData, SemanticToken};

fn node(app: &bevy::app::App, entity: Entity) -> Node {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .clone()
}

fn group_wrapper(app: &bevy::app::App, rail: Entity) -> Entity {
    subtree(app, rail)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3NavigationRailGroup>()
                .is_some()
        })
        .expect("rail group wrapper")
}

fn group_spacers(app: &bevy::app::App, rail: Entity) -> (f32, f32) {
    let wrapper = group_wrapper(app, rail);
    let kids = children_of(app, wrapper);
    assert_eq!(kids.len(), 3, "top spacer, inner group, bottom spacer");
    (node(app, kids[0]).flex_grow, node(app, kids[2]).flex_grow)
}

fn spawn_scroll(app: &mut bevy::app::App) -> Entity {
    app.world_mut()
        .spawn((Node::default(), ScrollPosition(Vec2::ZERO)))
        .id()
}

fn set_offset(app: &mut bevy::app::App, scroll: Entity, y: f32) {
    app.world_mut()
        .entity_mut(scroll)
        .get_mut::<ScrollPosition>()
        .expect("scroll position")
        .0 = Vec2::new(0.0, y);
}

fn set_scrolled(app: &mut bevy::app::App, bar: Entity, variant: Md3AppBarVariant, scrolled: bool) {
    app.world_mut()
        .entity_mut(bar)
        .insert(Md3AppBarState::new(variant).with_scrolled(scrolled));
}

fn bar_container(app: &bevy::app::App, owner: Entity) -> Entity {
    subtree(app, owner)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3SearchBarContainer>()
                .is_some()
        })
        .expect("search bar container")
}

#[test]
fn wp26_group_alignment_quarter_is_continuous_and_exact() {
    // NAV-01: `Alignment(0, 0.25)` puts the group at 62.5 % of the
    // free height. The spacer pair `(a + 1) : (1 - a)` is exact for
    // `a = 0.25` (1.25 / 0.75 are binary-exact), and the root never
    // buckets to `FlexEnd` the way `0.5` used to.
    let mut app = test_app();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .group_alignment(0.25)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        node(&app, rail).justify_content,
        JustifyContent::FlexStart,
        "root distribution stays fixed; only the group moves"
    );
    assert_eq!(group_spacers(&app, rail), (1.25, 0.75));
    let wrapper = group_wrapper(&app, rail);
    assert_eq!(node(&app, wrapper).flex_grow, 1.0, "Flutter Flexible");

    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .group_alignment(0.5)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(group_spacers(&app, rail), (1.5, 0.5));
    assert_eq!(
        node(&app, rail).justify_content,
        JustifyContent::FlexStart,
        "0.5 no longer buckets to FlexEnd"
    );
}

#[test]
fn wp26_group_alignment_leaves_fixed_slots_outside_the_group() {
    // NAV-01: the leading (FAB) slot at the top and a
    // `trailingAtBottom` widget stay fixed outside the aligned
    // group (Flutter `navigation_rail.dart:562-569`); only the
    // destination group rides the spacer pair.
    let mut app = test_app();
    let fab = app.world_mut().spawn(Node::default()).id();
    let trailing = app.world_mut().spawn(Node::default()).id();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .fab(fab)
            .trailing(trailing)
            .trailing_at_bottom(true)
            .group_alignment(1.0)
            .spawn(parent, theme)
    });
    app.update();
    let kids = children_of(&app, rail);
    assert_eq!(kids.len(), 3, "fab, group wrapper, trailing");
    assert_eq!(kids[0], fab, "leading stays fixed at the top");
    assert_eq!(kids[2], trailing, "trailingAtBottom stays pinned below");
    assert_eq!(
        kids[1],
        group_wrapper(&app, rail),
        "the wrapper sits between the fixed slots"
    );
    assert_eq!(group_spacers(&app, rail), (2.0, 0.0));
    // The in-group trailing (default) instead rides inside the
    // inner group, after the destinations.
    let trailing_in = app.world_mut().spawn(Node::default()).id();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .trailing(trailing_in)
            .group_alignment(1.0)
            .spawn(parent, theme)
    });
    app.update();
    let wrapper = group_wrapper(&app, rail);
    let inner = children_of(&app, wrapper)[1];
    assert_eq!(children_of(&app, inner).last(), Some(&trailing_in));
}

#[test]
fn wp26_app_bar_elevation_shadow_tint_toggle_with_state() {
    // NAV-02: resting `elevation: 4` / scrolled-under `6` (Flutter
    // free doubles) bind through `ThemeElevation::at_dp`, the
    // shadow colour through `ThemeShadowColor`, and the tint
    // composites over the fill (`surface` resting,
    // `surfaceContainer` scrolled under).
    let shadow = Color::srgb_u8(0x10, 0x20, 0x30);
    let tint = Color::srgb_u8(0x90, 0x40, 0x20);
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("T")
            .elevation_dp(4.0)
            .scrolled_under_elevation_dp(6.0)
            .shadow_color(shadow)
            .surface_tint_color(tint)
            .spawn(parent, theme)
    });
    app.update();
    let elevation = app
        .world()
        .entity(bar)
        .get::<ThemeElevation>()
        .expect("resting elevation binding");
    assert_eq!(elevation.dp(), 4.0);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeShadowColor>()
            .map(|c| c.0),
        Some(shadow)
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<BackgroundColor>()
            .map(|c| c.0),
        Some(apply_surface_tint(
            scheme.color(SemanticToken::Surface),
            Some(tint),
            4.0
        ))
    );
    assert!(
        app.world()
            .entity(bar)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "tinted fill paints as a snapshot, no token binding"
    );
    assert!(
        app.world()
            .entity(bar)
            .get::<bevy::ui::BoxShadow>()
            .is_some_and(|shadow_box| !shadow_box.0.is_empty()),
        "4 dp elevation paints a shadow layer"
    );

    set_scrolled(&mut app, bar, Md3AppBarVariant::Small, true);
    app.update();
    let elevation = app
        .world()
        .entity(bar)
        .get::<ThemeElevation>()
        .expect("scrolled elevation binding");
    assert_eq!(elevation.dp(), 6.0);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<BackgroundColor>()
            .map(|c| c.0),
        Some(apply_surface_tint(
            scheme.color(SemanticToken::SurfaceContainer),
            Some(tint),
            6.0
        ))
    );

    set_scrolled(&mut app, bar, Md3AppBarVariant::Small, false);
    app.update();
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("resting again")
            .dp(),
        4.0
    );
}

#[test]
fn wp26_app_bar_theme_elevation_and_tonal_default() {
    // NAV-02 theme path: `Md3AppBarThemeData` fields resolve under
    // the widget; the continuous `*_dp` wins over the level field.
    // A bar with nothing resolved keeps the tonal default exactly
    // (level 0, token fill, no shadow colour component).
    let shadow = Color::srgb_u8(0x30, 0x20, 0x10);
    let mut app = test_app();
    let themed = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Themed")
            .theme_data(Md3AppBarThemeData {
                elevation: Some(ElevationLevel::Level5),
                elevation_dp: Some(2.0),
                shadow_color: Some(shadow),
                ..Md3AppBarThemeData::default()
            })
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        app.world()
            .entity(themed)
            .get::<ThemeElevation>()
            .expect("theme elevation")
            .dp(),
        2.0,
        "continuous theme dp wins over the level field"
    );
    assert_eq!(
        app.world()
            .entity(themed)
            .get::<ThemeShadowColor>()
            .map(|c| c.0),
        Some(shadow)
    );
    // No scrolled-under slot resolved: the flip keeps the resting
    // elevation (crate fallback, documented on the setter).
    set_scrolled(&mut app, themed, Md3AppBarVariant::Small, true);
    app.update();
    assert_eq!(
        app.world()
            .entity(themed)
            .get::<ThemeElevation>()
            .expect("scrolled keeps resting")
            .dp(),
        2.0
    );

    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Plain").spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        app.world()
            .entity(plain)
            .get::<ThemeElevation>()
            .expect("tonal default binding")
            .level,
        ElevationLevel::Level0
    );
    assert!(
        app.world()
            .entity(plain)
            .get::<ThemeShadowColor>()
            .is_none()
    );
    assert_eq!(
        app.world()
            .entity(plain)
            .get::<ThemeBackgroundColor>()
            .map(|c| c.0),
        Some(SemanticToken::Surface)
    );
}

#[test]
fn wp26_app_bar_flexible_space_sits_behind_the_toolbar_row() {
    // NAV-04: `AppBar.flexibleSpace` is the root's first child
    // behind the toolbar row (Flutter `Stack`, `app_bar.dart:1195`),
    // stamped absolute/clipped/non-picking over the full bar.
    let mut app = test_app();
    let flexible = app.world_mut().spawn(Node::default()).id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Flex")
            .variant(Md3AppBarVariant::MediumFlexible)
            .flexible_space(flexible)
            .spawn(parent, theme)
    });
    app.update();
    app.update();
    let kids = children_of(&app, bar);
    assert_eq!(kids[0], flexible, "flexible space paints first (behind)");
    assert!(
        app.world()
            .entity(kids[1])
            .get::<Md3AppBarToolbarRow>()
            .is_some(),
        "toolbar row follows the flexible space"
    );
    let flex_node = node(&app, flexible);
    assert_eq!(flex_node.position_type, PositionType::Absolute);
    assert_eq!(flex_node.left, Val::Px(0.0));
    assert_eq!(flex_node.right, Val::Px(0.0));
    assert_eq!(flex_node.top, Val::Px(0.0));
    assert_eq!(flex_node.bottom, Val::Px(0.0));
    assert_eq!(flex_node.overflow, Overflow::clip());
    assert!(
        app.world()
            .entity(flexible)
            .get::<bevy::picking::Pickable>()
            .is_some(),
        "flexible space does not steal toolbar hits"
    );
}

#[test]
fn wp26_app_bar_flexible_space_follows_the_collapse_link() {
    // NAV-04 + collapse link: the builder slot feeds the sliver
    // adapter even without `Md3SliverLinkOptions::flexible_space`;
    // its alpha swaps at the 0.5 threshold and the resolved
    // elevation/tint follow the scrolled flip the link derives.
    let tint = Color::srgb_u8(0x20, 0x60, 0x90);
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let scroll = spawn_scroll(&mut app);
    let flexible = app.world_mut().spawn(Node::default()).id();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Flex")
            .variant(Md3AppBarVariant::MediumFlexible)
            .flexible_space(flexible)
            .elevation_dp(2.0)
            .scrolled_under_elevation_dp(5.0)
            .surface_tint_color(tint)
            .sliver_link(scroll, Md3SliverLinkOptions::default().pinned(true))
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(children_of(&app, bar)[0], flexible);
    assert_eq!(
        app.world()
            .entity(flexible)
            .get::<ThemeColorAlpha>()
            .expect("flexible alpha")
            .0,
        1.0
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("resting elevation")
            .dp(),
        2.0
    );

    set_offset(&mut app, scroll, 56.0);
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .entity(flexible)
            .get::<ThemeColorAlpha>()
            .expect("flexible alpha collapsed")
            .0,
        0.0,
        "collapsed past 0.5: flexible faded out"
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("scrolled-under elevation from the link")
            .dp(),
        5.0
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<BackgroundColor>()
            .map(|c| c.0),
        Some(apply_surface_tint(
            scheme.color(SemanticToken::SurfaceContainer),
            Some(tint),
            5.0
        )),
        "tinted scrolled-under fill follows the link"
    );

    set_offset(&mut app, scroll, 0.0);
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .entity(flexible)
            .get::<ThemeColorAlpha>()
            .expect("flexible alpha expanded")
            .0,
        1.0
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("resting again")
            .dp(),
        2.0
    );
}

#[test]
fn wp26_search_bar_direct_setters_paint_on_the_container() {
    // NAV-13: elevation (2 dp continuous), shadow, tint, overlay,
    // side and horizontal padding resolve widget-side onto the bar
    // container (Flutter `search_anchor.dart:1422-1429`).
    let shadow = Color::srgb_u8(0x11, 0x22, 0x33);
    let tint = Color::srgb_u8(0x44, 0x55, 0x66);
    let overlay = Color::srgb_u8(0x77, 0x18, 0x29);
    let side = Color::srgb_u8(0x2A, 0x2B, 0x2C);
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .style(Md3SearchStyle::Divided)
            .elevation_dp(2.0)
            .shadow_color(shadow)
            .surface_tint_color(tint)
            .overlay_color(overlay)
            .side_color(side)
            .padding_x_dp(4.0)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let bar = bar_container(&app, search);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("bar elevation")
            .dp(),
        2.0
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeShadowColor>()
            .map(|c| c.0),
        Some(shadow)
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3SearchBarOverlayColor>()
            .map(|c| c.0),
        Some(overlay)
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<BackgroundColor>()
            .map(|c| c.0),
        Some(apply_surface_tint(
            scheme.color(SemanticToken::Surface),
            Some(tint),
            2.0
        )),
        "divided fill is surface, tinted at 2 dp"
    );
    assert!(
        app.world()
            .entity(bar)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "tinted bar fill paints as a snapshot"
    );
    assert_eq!(
        app.world().entity(bar).get::<BorderColor>().map(|c| c.top),
        Some(side),
        "side colour paints directly"
    );
    let bar_node = node(&app, bar);
    assert_eq!(bar_node.padding.left, Val::Px(4.0));
    assert_eq!(bar_node.padding.right, Val::Px(4.0));
    assert_eq!(bar_node.padding.top, Val::Px(8.0), "vertical stays 8 dp");
}

#[test]
fn wp26_search_bar_theme_fields_resolve_under_the_widget() {
    // NAV-13 theme path: `Md3SearchBarThemeData` shadow/padding/
    // elevation fields fill the unset widget slots; the M3 default
    // elevation stays level 3 (6 dp) with nothing resolved.
    let shadow = Color::srgb_u8(0x21, 0x32, 0x43);
    let mut app = test_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .theme_data(Md3SearchBarThemeData {
                elevation: Some(ElevationLevel::Level1),
                shadow_color: Some(shadow),
                padding_x_dp: Some(12.0),
                ..Md3SearchBarThemeData::default()
            })
            .spawn(parent, theme)
    });
    settle(&mut app);
    let bar = bar_container(&app, search);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("theme elevation")
            .level,
        ElevationLevel::Level1
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeShadowColor>()
            .map(|c| c.0),
        Some(shadow)
    );
    assert_eq!(node(&app, bar).padding.left, Val::Px(12.0));

    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new().spawn(parent, theme)
    });
    settle(&mut app);
    let bar = bar_container(&app, plain);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("M3 default elevation")
            .level,
        ElevationLevel::Level3,
        "Flutter M3 search-bar default elevation 6.0"
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ThemeElevation>()
            .expect("M3 default elevation dp")
            .dp(),
        6.0
    );
    assert!(app.world().entity(bar).get::<ThemeShadowColor>().is_none());
    assert_eq!(node(&app, bar).padding.left, Val::Px(20.0));
}

//! Safe-area consumption (WP-1 / N-01): the viewport insets fold into
//! bar heights and paddings, and at zero insets nothing moves.
//!
//! Flutter references: `AppBar.primary` wraps the bar in
//! `SafeArea(bottom: false)` (`material/app_bar.dart:1189-1190`),
//! `NavigationBar` wraps its fixed-height box in a `SafeArea`
//! (`material/navigation_bar.dart:291-292`), `NavigationRail` keeps
//! the start side clear (`material/navigation_rail.dart:556-558`),
//! `BottomAppBar` wraps its content in a `SafeArea`
//! (`material/bottom_app_bar.dart:230`), `DrawerHeader` builds
//! `height: statusBarHeight + 161` and adds the same to its top
//! padding (`material/drawer_header.dart:84-90`), a dismissed
//! drawer's edge detector widens by the start padding
//! (`material/drawer.dart:653-661`), and modal sheets take a
//! `useSafeArea` flag (`material/bottom_sheet.dart:1164-1166`).

use super::common::{node as node_component, spawn_ui, test_app};
use super::destinations;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, Node, Val};

use bevy_ui_material::adaptive::{
    AdaptiveNavigationDestinations, AdaptiveNavigationPatternState, AdaptiveNavigationScaffold,
    Md3NavigationPattern,
};
use bevy_ui_material::components::navigation::Md3NavigationDrawerEdgeStrip;
use bevy_ui_material::foundations::breakpoints::{
    Md3AutoPaneViewportContext, Md3ViewportContext, SafeAreaInsets,
};
use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};
use bevy_ui_material::{
    Md3AppBar, Md3BottomSheet, Md3NavigationBar, Md3NavigationDrawer, Md3NavigationDrawerHeader,
    Md3NavigationRail, Md3Toolbar,
};

/// Builds a headless app and runs one priming frame, so the first
/// viewport sync has already mirrored the (zero) foundation insets
/// and a direct host write on `Md3ViewportContext` afterwards is the
/// preserved-override path the plugin guarantees (`lib.rs` viewport
/// sync: only writes on an actual change).
fn primed_app() -> App {
    let mut app = test_app();
    app.update();
    app
}

/// Writes the safe-area insets the way a host that knows its platform
/// would: directly on the viewport context after the core sync.
fn set_safe_area(app: &mut App, top: f32, right: f32, bottom: f32, left: f32) {
    app.world_mut()
        .resource_mut::<Md3ViewportContext>()
        .safe_area = SafeAreaInsets::new(top, right, bottom, left);
}

fn px(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        other => panic!("expected a pixel length, got {other:?}"),
    }
}

#[test]
fn safe_area_insets_grow_bars_and_pad_content() {
    let mut app = primed_app();
    // Notch 24 dp on top, gesture bar 16 dp at the bottom, 12 dp on
    // the (LTR) start side — the WP-1 acceptance values.
    set_safe_area(&mut app, 24.0, 0.0, 16.0, 12.0);

    let app_bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title").spawn(parent, theme)
    });
    let nav_bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3)).spawn(parent, theme)
    });
    let header = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawerHeader::new()
            .title("Header")
            .spawn(parent, theme)
    });
    let toolbar = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new().spawn(parent, theme)
    });
    let sheet_safe = spawn_ui(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .use_safe_area(true)
            .spawn(parent, theme)
    });
    let sheet_plain = spawn_ui(&mut app, |parent, theme| {
        Md3BottomSheet::new().spawn(parent, theme)
    });
    app.update();

    // The host override survived the plugin's viewport sync.
    assert_eq!(
        app.world().resource::<Md3ViewportContext>().safe_area,
        SafeAreaInsets::new(24.0, 0.0, 16.0, 12.0),
        "host-written insets survive frames without a foundation change"
    );

    // AppBar (primary, WP-5 column root): total = 56 toolbar + 24 top
    // inset; the inset becomes root top padding over the row.
    let node = node_component(&app, app_bar);
    assert_eq!(px(node.height), 80.0, "56 dp total + 24 dp top inset");
    assert_eq!(px(node.min_height), 80.0, "56 dp spec + 24 dp top inset");
    assert_eq!(px(node.padding.top), 24.0, "root base 0 + 24 dp top inset");
    assert_eq!(px(node.padding.bottom), 0.0);
    assert_eq!(px(node.padding.left), 0.0);

    // NavigationBar: style height 80 + bottom 16, row keeps 80 dp.
    let node = node_component(&app, nav_bar);
    assert_eq!(px(node.height), 96.0, "80 dp style height + 16 dp bottom");
    assert_eq!(px(node.padding.bottom), 16.0);
    assert_eq!(px(node.padding.top), 0.0);

    // Rail: start padding grows inside the 80 dp width. The rail root
    // carries no inline base padding (Flutter's column has only the
    // 8 dp top spacer, `navigation_rail.dart:561`), so the start inset
    // lands on a zero base.
    let node = node_component(&app, rail);
    assert_eq!(px(node.min_width), 80.0, "rail min width is not extended");
    assert_eq!(px(node.padding.left), 12.0, "0 dp base + 12 dp start");
    assert_eq!(px(node.padding.right), 0.0);

    // DrawerHeader: 161 + status-bar 24, top padding 16 + 24
    // (`material/drawer_header.dart:84-90`).
    let node = node_component(&app, header);
    assert_eq!(px(node.height), 185.0, "161 dp + 24 dp status bar");
    assert_eq!(px(node.padding.top), 40.0, "16 dp base + 24 dp top");
    assert_eq!(px(node.padding.left), 16.0, "WP-8 standalone header inset");

    // Docked toolbar: 80 + bottom 16; bottom padding 12 + 16.
    let node = node_component(&app, toolbar);
    assert_eq!(px(node.height), 96.0, "80 dp docked height + 16 dp bottom");
    assert_eq!(px(node.padding.bottom), 28.0, "12 dp base + 16 dp bottom");
    assert_eq!(px(node.padding.top), 12.0);

    // Sheet with use_safe_area: bottom padding only, content-sized
    // height untouched. Without it: unchanged.
    let node = node_component(&app, sheet_safe);
    assert_eq!(
        px(node.padding.bottom),
        16.0,
        "0 dp base (the sheet surface is unpadded) + 16 dp bottom"
    );
    assert_eq!(node.height, Val::Auto);
    let node = node_component(&app, sheet_plain);
    assert_eq!(px(node.padding.bottom), 0.0, "no use_safe_area, no inset");
}

#[test]
fn zero_insets_leave_the_spawn_geometry_unchanged() {
    let mut app = primed_app();

    let app_bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title").spawn(parent, theme)
    });
    let nav_bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3)).spawn(parent, theme)
    });
    let header = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawerHeader::new()
            .title("Header")
            .spawn(parent, theme)
    });
    let toolbar = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new().spawn(parent, theme)
    });
    app.update();
    app.update();

    let node = node_component(&app, app_bar);
    assert_eq!(
        px(node.height),
        56.0,
        "WP-5 framework default toolbar height (kToolbarHeight)"
    );
    assert_eq!(px(node.min_height), 56.0);
    assert_eq!(
        px(node.padding.top),
        0.0,
        "root column carries no inset itself"
    );

    let node = node_component(&app, nav_bar);
    assert_eq!(px(node.height), 80.0);
    assert_eq!(px(node.padding.bottom), 0.0);

    let node = node_component(&app, rail);
    assert_eq!(
        px(node.padding.left),
        0.0,
        "rail root has no inline base padding"
    );
    assert_eq!(px(node.padding.top), 8.0, "Flutter's 8 dp top spacer");
    assert_eq!(px(node.min_width), 80.0);

    let node = node_component(&app, header);
    assert_eq!(px(node.height), 161.0);
    assert_eq!(px(node.padding.top), 16.0);

    let node = node_component(&app, toolbar);
    assert_eq!(px(node.height), 80.0);
    assert_eq!(px(node.padding.bottom), 12.0);
}

#[test]
fn safe_area_sync_is_idempotent_across_inset_changes() {
    let mut app = primed_app();
    set_safe_area(&mut app, 0.0, 0.0, 16.0, 0.0);
    let nav_bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    assert_eq!(px(node_component(&app, nav_bar).height), 96.0);

    // A second frame at the same insets must not accrete padding:
    // the sync always re-derives from the captured spawn geometry.
    app.update();
    let node = node_component(&app, nav_bar);
    assert_eq!(px(node.height), 96.0);
    assert_eq!(px(node.padding.bottom), 16.0);

    set_safe_area(&mut app, 0.0, 0.0, 30.0, 0.0);
    app.update();
    assert_eq!(px(node_component(&app, nav_bar).height), 110.0);

    set_safe_area(&mut app, 0.0, 0.0, 0.0, 0.0);
    app.update();
    let node = node_component(&app, nav_bar);
    assert_eq!(px(node.height), 80.0, "insets removed, base restored");
    assert_eq!(px(node.padding.bottom), 0.0);
}

#[test]
fn navigation_bar_height_follows_the_style_height_not_a_hardcoded_80() {
    let mut app = primed_app();
    set_safe_area(&mut app, 0.0, 0.0, 16.0, 0.0);
    let nav_bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .height_dp(88.0)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        px(node_component(&app, nav_bar).height),
        104.0,
        "88 dp style height + 16 dp bottom inset"
    );
}

#[test]
fn builder_inset_overrides_win_and_opt_outs_disable() {
    let mut app = primed_app();
    set_safe_area(&mut app, 24.0, 0.0, 16.0, 12.0);

    let pinned_bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title")
            .top_inset_dp(8.0)
            .spawn(parent, theme)
    });
    let non_primary = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title").primary(false).spawn(parent, theme)
    });
    let pinned_nav = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .bottom_inset_dp(10.0)
            .spawn(parent, theme)
    });
    let opted_out = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .maintain_bottom(false)
            .spawn(parent, theme)
    });
    let pinned_header = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawerHeader::new()
            .title("Header")
            .top_inset_dp(4.0)
            .spawn(parent, theme)
    });
    let pinned_sheet = spawn_ui(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .bottom_inset_dp(6.0)
            .spawn(parent, theme)
    });
    app.update();

    let node = node_component(&app, pinned_bar);
    assert_eq!(
        px(node.height),
        64.0,
        "56 dp + pinned 8 dp, not viewport 24"
    );
    assert_eq!(px(node.padding.top), 8.0, "root base 0 + pinned 8 dp");

    let node = node_component(&app, non_primary);
    assert_eq!(px(node.height), 56.0, "primary(false) ignores the viewport");
    assert_eq!(px(node.padding.top), 0.0);

    let node = node_component(&app, pinned_nav);
    assert_eq!(
        px(node.height),
        90.0,
        "80 dp + pinned 10 dp, not viewport 16"
    );
    assert_eq!(px(node.padding.bottom), 10.0);

    let node = node_component(&app, opted_out);
    assert_eq!(px(node.height), 80.0, "maintain_bottom(false) opts out");
    assert_eq!(px(node.padding.bottom), 0.0);

    let node = node_component(&app, pinned_header);
    assert_eq!(px(node.height), 165.0, "161 dp + pinned 4 dp");
    assert_eq!(px(node.padding.top), 20.0, "16 dp base + pinned 4 dp");

    let node = node_component(&app, pinned_sheet);
    assert_eq!(
        px(node.padding.bottom),
        6.0,
        "0 dp base (the sheet surface is unpadded) + pinned 6 dp"
    );
}

#[test]
fn drawer_edge_strip_widens_by_the_start_inset() {
    let mut app = primed_app();
    set_safe_area(&mut app, 0.0, 0.0, 0.0, 12.0);
    let _drawer = spawn_closed_drawer(&mut app);
    app.update();

    let strip = edge_strip(&mut app);
    let node = node_component(&app, strip);
    // Flutter: edge detector width = 20 dp + start padding
    // (`material/drawer.dart:653-661`).
    assert_eq!(px(node.width), 32.0, "20 dp edge width + 12 dp start inset");
    assert_eq!(node.left, Val::Px(0.0), "anchored at the edge, not shifted");
    assert_eq!(node.right, Val::Auto);
}

#[test]
fn drawer_edge_strip_widens_by_the_right_inset_in_rtl() {
    let mut app = primed_app();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    // Start side is the right edge in RTL: only the right inset
    // counts, the (larger) left inset is the end side here.
    set_safe_area(&mut app, 0.0, 12.0, 0.0, 99.0);
    let _drawer = spawn_closed_drawer(&mut app);
    app.update();
    app.update();

    let strip = edge_strip(&mut app);
    let node = node_component(&app, strip);
    assert_eq!(px(node.width), 32.0, "20 dp edge width + 12 dp right inset");
    assert_eq!(node.right, Val::Px(0.0));
    assert_eq!(node.left, Val::Auto);
}

#[test]
fn navigation_bar_inside_an_adaptive_pane_keeps_the_window_bottom_inset() {
    // WP-25-1/ADAPT-23 end to end: the adaptive sync spawns the
    // `NavigationBar` as a child of the scaffold entity; the pane
    // sync derives a zero-inset classification context on that
    // entity (500 dp pane in a 1600 dp window), and the bar's
    // safe-area policy must fold the window bottom inset 34 — not
    // the pane's zeros. A foundation `SafeAreaNode` descendant of
    // the same pane folds it too: both consumers agree, like
    // Flutter's `MediaQuery.paddingOf` (`widgets/safe_area.dart:115`,
    // `material/navigation_bar.dart:291-292`).
    let mut app = primed_app();
    app.world_mut()
        .resource_mut::<bevy_ui_foundation::SafeAreaInsets>()
        .set(0.0, 0.0, 34.0, 0.0);

    let mut inner_safe_area = Entity::PLACEHOLDER;
    let scaffold = {
        let mut commands = app.world_mut().commands();
        let scaffold = commands
            .spawn((
                AdaptiveNavigationScaffold::new(3),
                AdaptiveNavigationDestinations::new(destinations(3)),
                Node {
                    width: Val::Px(500.0),
                    height: Val::Px(800.0),
                    ..Node::default()
                },
                ComputedNode {
                    size: Vec2::new(500.0, 800.0),
                    ..ComputedNode::default()
                },
            ))
            .id();
        commands.entity(scaffold).with_children(|parent| {
            inner_safe_area = parent
                .spawn((bevy_ui_foundation::SafeAreaNode::new(), Node::default()))
                .id();
        });
        scaffold
    };
    app.world_mut().flush();
    app.update();
    app.update();
    app.update();

    assert!(
        app.world()
            .get::<Md3AutoPaneViewportContext>(scaffold)
            .is_some(),
        "the derived pane context is marked transparent for insets"
    );
    let pattern_state = app
        .world()
        .get::<AdaptiveNavigationPatternState>(scaffold)
        .expect("adaptive pattern state");
    assert_eq!(pattern_state.pattern(), Some(Md3NavigationPattern::Bar));
    let bar = pattern_state.child().expect("spawned navigation bar");

    let node = node_component(&app, bar);
    assert_eq!(px(node.height), 114.0, "80 dp bar + 34 dp window bottom");
    assert_eq!(px(node.padding.bottom), 34.0);

    // The foundation descendant in the same pane reads the same
    // window inset through the media query (unchanged consumer).
    let node = node_component(&app, inner_safe_area);
    assert_eq!(px(node.padding.bottom), 34.0);
}

#[test]
fn navigation_bar_maintain_bottom_view_padding_survives_the_keyboard() {
    // WP-25-1/ADAPT-11: keyboard up (viewInsets.bottom 300 over a
    // 34 dp viewPadding) collapses the derived padding bottom to
    // 0, but `NavigationBar.maintainBottomViewPadding(true)` keeps
    // the bar at the full basis
    // (`material/navigation_bar.dart:121,266-292`,
    // `widgets/safe_area.dart:117-119`); the default bar collapses.
    let mut app = primed_app();
    {
        let mut viewport = app.world_mut().resource_mut::<Md3ViewportContext>();
        viewport.view_padding = SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0);
        viewport.view_insets = SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0);
        viewport.safe_area = SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0);
    }
    let flagged = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .maintain_bottom_view_padding(true)
            .spawn(parent, theme)
    });
    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    app.update();

    let node = node_component(&app, flagged);
    assert_eq!(px(node.height), 114.0, "80 dp bar + 34 dp viewPadding");
    assert_eq!(px(node.padding.bottom), 34.0);

    let node = node_component(&app, plain);
    assert_eq!(px(node.height), 80.0, "default bar collapses with padding");
    assert_eq!(px(node.padding.bottom), 0.0);
}

/// Spawns a closed standard drawer and returns its root (the edge
/// strip is its sibling, located via [`edge_strip`]).
fn spawn_closed_drawer(app: &mut App) -> Entity {
    spawn_ui(app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .open(false)
            .spawn(parent, theme)
    })
}

/// Returns the (single) drawer edge-drag strip entity.
fn edge_strip(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Md3NavigationDrawerEdgeStrip)>();
    let strips: Vec<Entity> = query.iter(world).map(|(entity, _)| entity).collect();
    assert_eq!(strips.len(), 1, "one edge strip per drawer");
    strips[0]
}

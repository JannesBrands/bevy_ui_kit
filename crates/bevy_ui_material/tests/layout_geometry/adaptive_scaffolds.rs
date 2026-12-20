use super::common::{assert_close, node, spawn_tree_with_theme, test_app, tick, tick_n};

use super::TOLERANCE;
use bevy::ecs::entity::Entity;

use bevy::prelude::Node;
use bevy::ui::{PositionType, Val};

use bevy_ui_material::adaptive::{
    AdaptiveNavigationScaffold, FeedScaffold, ListDetailScaffold, Md3NavigationPattern,
    Md3PaneLayout, SupportingPaneScaffold, navigation_pattern,
};

use bevy_ui_material::components::containment::{
    Md3ResolvedSide, Md3SideSheet, Md3SideSheetPlacement, SIDE_SHEET_MODAL_RADIUS_DP,
};

use bevy_ui_material::components::navigation::{
    Md3NavigationDestination, Md3NavigationDrawer, Md3NavigationDrawerEdgeStrip,
    Md3NavigationDrawerPlacement, Md3ScaffoldFooterAlignment, Md3ScaffoldFooterDecoration,
};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::foundations::breakpoints::{
    Breakpoint, Md3ViewportContext, Md3ViewportContextComponent,
};
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::theme::ThemeBackgroundColor;
use bevy_ui_material::{
    LayoutDirection, Md3FabAnimator, Md3FabLocation, Md3Scaffold, Md3ScaffoldNoFabSlot,
    Md3ScaffoldState, Md3Theme, ThemeShape,
};

/// Spawns a scaffold whose slots are plain measured boxes (app bar
/// `app_bar_height`, bottom bar `bottom_height`, FAB `fab_size`) and
/// returns the root plus its runtime state after the spawn flush.
fn spawn_box_scaffold(
    app: &mut bevy::app::App,
    scaffold: Md3Scaffold,
    app_bar_height: f32,
    bottom_height: f32,
    fab_size: f32,
) -> (Entity, Md3ScaffoldState) {
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut root = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|parent| {
            root = scaffold.spawn(
                parent,
                &theme,
                |slot| {
                    slot.spawn(Node {
                        height: Val::Px(app_bar_height),
                        ..Node::default()
                    });
                },
                |slot| {
                    slot.spawn(Node {
                        flex_grow: 1.0,
                        ..Node::default()
                    });
                },
                |slot| {
                    slot.spawn(Node {
                        height: Val::Px(bottom_height),
                        ..Node::default()
                    });
                },
                Some(
                    |slot: &mut bevy::ecs::hierarchy::ChildSpawnerCommands<'_>| {
                        slot.spawn(Node {
                            width: Val::Px(fab_size),
                            height: Val::Px(fab_size),
                            ..Node::default()
                        });
                    },
                ),
            );
        });
    }
    app.world_mut().flush();
    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    (root, state)
}

#[test]
fn breakpoints_and_adaptive_navigation_switch_at_the_material_boundaries() {
    let cases = [
        (0.0, Breakpoint::Compact, 1),
        (599.9, Breakpoint::Compact, 1),
        (600.0, Breakpoint::Medium, 2),
        (839.9, Breakpoint::Medium, 2),
        (840.0, Breakpoint::Expanded, 2),
        (1199.9, Breakpoint::Expanded, 2),
        (1200.0, Breakpoint::Large, 3),
        (1599.9, Breakpoint::Large, 3),
        (1600.0, Breakpoint::ExtraLarge, 3),
    ];

    for (width, breakpoint, panes) in cases {
        assert_eq!(Breakpoint::from_width(width), breakpoint, "width {width}");
        assert_eq!(breakpoint.recommended_panes(), panes);
        assert!(breakpoint.min_width_dp() <= width);

        let context = Md3ViewportContext::new(width, 900.0);
        assert_eq!(context.width_breakpoint(), breakpoint);

        let layout = AdaptiveNavigationScaffold::new(4).resolve(&context);
        assert_eq!(layout.breakpoint, breakpoint);
        assert_eq!(layout.pane_count, panes);
        assert_eq!(layout.destinations, 4);
        assert_eq!(navigation_pattern(&context), layout.pattern);

        match breakpoint {
            Breakpoint::Compact => {
                assert_eq!(layout.pattern, Md3NavigationPattern::Bar);
                assert!(layout.labels_visible);
                assert!(!layout.pattern.is_rail());
                assert_eq!(layout.navigation_extent_dp, 80.0);
            }
            Breakpoint::Medium => {
                assert_eq!(layout.pattern, Md3NavigationPattern::CollapsedRail);
                assert!(!layout.labels_visible);
                assert!(layout.pattern.is_rail());
                assert!(!layout.pattern.is_expanded_rail());
                assert_eq!(layout.navigation_extent_dp, 80.0);
            }
            Breakpoint::Expanded | Breakpoint::Large | Breakpoint::ExtraLarge => {
                assert_eq!(layout.pattern, Md3NavigationPattern::ExpandedRail);
                assert!(layout.labels_visible);
                assert!(layout.pattern.is_rail());
                assert!(layout.pattern.is_expanded_rail());
                assert_eq!(layout.navigation_extent_dp, 256.0);
            }
            _ => panic!("unexpected breakpoint"),
        }
    }
}

#[test]
fn feed_and_pane_scaffolds_resize_with_the_window_class() {
    let contexts = [
        (Md3ViewportContext::new(400.0, 800.0), 1),
        (Md3ViewportContext::new(700.0, 800.0), 2),
        (Md3ViewportContext::new(1000.0, 800.0), 2),
        (Md3ViewportContext::new(1300.0, 800.0), 3),
        (Md3ViewportContext::new(1700.0, 800.0), 3),
    ];

    let feed = FeedScaffold::new();
    for (context, expected_columns) in contexts.clone() {
        let layout = feed.resolve(&context);
        assert_eq!(layout.columns, expected_columns);
        assert_close(
            layout.column_width_dp,
            context.width_dp / expected_columns as f32,
            TOLERANCE,
            "layout value",
        );
    }

    let constrained = FeedScaffold::with_min_column_width(400.0);
    assert_eq!(constrained.resolve(&contexts[0].0).columns, 1);
    assert_eq!(constrained.resolve(&contexts[1].0).columns, 1);
    assert_eq!(constrained.resolve(&contexts[2].0).columns, 2);
    assert_eq!(constrained.resolve(&contexts[3].0).columns, 3);
    assert_eq!(constrained.resolve(&contexts[4].0).columns, 3);

    let compact = ListDetailScaffold::new().resolve(&contexts[0].0);
    assert_eq!(compact.panes, Md3PaneLayout::SINGLE);
    assert!(compact.list_visible);
    assert!(!compact.detail_visible);
    assert!(!compact.show_back);

    let compact_detail = ListDetailScaffold::with_detail(true).resolve(&contexts[0].0);
    assert_eq!(compact_detail.panes, Md3PaneLayout::SINGLE);
    assert!(!compact_detail.list_visible);
    assert!(compact_detail.detail_visible);
    assert!(compact_detail.show_back);

    for (context, _) in &contexts[1..] {
        let layout = ListDetailScaffold::with_detail(true).resolve(context);
        assert_eq!(layout.panes, Md3PaneLayout::TWO);
        assert_eq!(layout.panes.count(), 2);
        assert!(layout.list_visible);
        assert!(layout.detail_visible);
        assert!(!layout.show_back);
    }

    let closed = SupportingPaneScaffold::new().resolve(&contexts[0].0);
    assert_eq!(closed.panes, Md3PaneLayout::SINGLE);
    assert!(!closed.supporting_visible);
    assert!(!closed.supporting_as_sheet);

    let compact_open = SupportingPaneScaffold::with_supporting_open(true).resolve(&contexts[0].0);
    assert_eq!(compact_open.panes, Md3PaneLayout::SINGLE);
    assert!(!compact_open.supporting_visible);
    assert!(compact_open.supporting_as_sheet);

    for (context, _) in &contexts[1..] {
        let layout = SupportingPaneScaffold::with_supporting_open(true).resolve(context);
        assert_eq!(layout.panes, Md3PaneLayout::TWO);
        assert!(layout.main_visible);
        assert!(layout.supporting_visible);
        assert!(!layout.supporting_as_sheet);
    }
}

/// WP-19-1/ADAPT-01 plugin wiring: `Md3Plugin` registers the
/// post-layout pane sync, so a measured 500 dp pane publishes a
/// compact `Md3ViewportContextComponent` inside a 1600 dp window,
/// and a window-only resize leaves that pane classification
/// untouched (Flutter classifies from the pane's own constraints,
/// `material/about.dart:1383-1391`).
#[test]
fn measured_pane_context_is_published_by_the_core_plugin() {
    use bevy::ui::ComputedNode;

    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3ViewportContext>()
        .update_from_size(1600.0, 900.0);
    let pane = app
        .world_mut()
        .spawn((
            ListDetailScaffold::new(),
            ComputedNode {
                size: bevy::math::Vec2::new(500.0, 800.0),
                ..ComputedNode::default()
            },
        ))
        .id();

    app.update();
    let derived = app
        .world()
        .get::<Md3ViewportContextComponent>(pane)
        .map(|context| context.0.clone())
        .expect("core plugin publishes the measured pane context");
    assert_eq!(derived.width_dp, 500.0);
    assert_eq!(derived.width_breakpoint(), Breakpoint::Compact);
    assert_eq!(
        ListDetailScaffold::new().resolve(&derived).panes,
        Md3PaneLayout::SINGLE
    );

    app.world_mut()
        .resource_mut::<Md3ViewportContext>()
        .update_from_size(700.0, 900.0);
    app.update();
    let derived = app
        .world()
        .get::<Md3ViewportContextComponent>(pane)
        .map(|context| context.0.clone())
        .expect("pane context survives the window resize");
    assert_eq!(derived.width_dp, 500.0);
    assert_eq!(derived.width_breakpoint(), Breakpoint::Compact);
}

#[test]
fn rtl_side_sheets_mirror_their_physical_edge_and_corner_shape() {
    assert_eq!(
        Md3SideSheetPlacement::Leading.resolve(LayoutDirection::Ltr),
        Md3ResolvedSide::Left
    );
    assert_eq!(
        Md3SideSheetPlacement::Trailing.resolve(LayoutDirection::Ltr),
        Md3ResolvedSide::Right
    );
    assert_eq!(
        Md3SideSheetPlacement::Leading.resolve(LayoutDirection::Rtl),
        Md3ResolvedSide::Right
    );
    assert_eq!(
        Md3SideSheetPlacement::Trailing.resolve(LayoutDirection::Rtl),
        Md3ResolvedSide::Left
    );

    let mut app = test_app();
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.direction = LayoutDirection::Rtl;
        assert!(theme.direction.is_rtl());
    }

    let mut ltr_sheet = Entity::PLACEHOLDER;
    let mut rtl_sheet = Entity::PLACEHOLDER;
    spawn_tree_with_theme(&mut app, |parent, theme| {
        ltr_sheet = Md3SideSheet::new().trailing().modal().spawn(parent, theme);
        rtl_sheet = Md3SideSheet::new()
            .trailing()
            .rtl(true)
            .modal()
            .spawn(parent, theme);
    });

    // No explicit `.rtl(..)` call: the sheet now defaults its direction
    // from the (RTL) theme, so a trailing sheet docks on the physical
    // left exactly like the explicitly-rtl one below.
    let ltr_node = node(&app, ltr_sheet);
    assert_eq!(ltr_node.left, Val::Px(0.0));
    assert_eq!(ltr_node.right, Val::Auto);
    assert_eq!(ltr_node.width, Val::Px(304.0));
    let ltr_radii = app
        .world()
        .get::<ThemeShape>(ltr_sheet)
        .expect("LTR sheet shape")
        .0
        .radii();
    assert_eq!(
        ltr_radii,
        [
            0.0,
            SIDE_SHEET_MODAL_RADIUS_DP,
            SIDE_SHEET_MODAL_RADIUS_DP,
            0.0
        ]
    );

    let rtl_node = node(&app, rtl_sheet);
    assert_eq!(rtl_node.left, Val::Px(0.0));
    assert_eq!(rtl_node.right, Val::Auto);
    assert_eq!(rtl_node.width, Val::Px(304.0));
    let rtl_radii = app
        .world()
        .get::<ThemeShape>(rtl_sheet)
        .expect("RTL sheet shape")
        .0
        .radii();
    assert_eq!(
        rtl_radii,
        [
            0.0,
            SIDE_SHEET_MODAL_RADIUS_DP,
            SIDE_SHEET_MODAL_RADIUS_DP,
            0.0
        ]
    );
}

/// An explicit `.rtl(..)` on the sheet wins over the theme direction: under
/// an RTL theme a trailing sheet pinned LTR docks on the physical right,
/// and under an LTR theme a sheet pinned RTL docks on the physical left.
#[test]
fn side_sheet_explicit_direction_wins_over_theme_rtl() {
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;

    let mut pinned_ltr = Entity::PLACEHOLDER;
    let mut pinned_rtl = Entity::PLACEHOLDER;
    spawn_tree_with_theme(&mut app, |parent, theme| {
        pinned_ltr = Md3SideSheet::new()
            .trailing()
            .rtl(false)
            .modal()
            .spawn(parent, theme);
        pinned_rtl = Md3SideSheet::new()
            .trailing()
            .rtl(true)
            .modal()
            .spawn(parent, theme);
    });

    // Theme is RTL, but the explicit LTR pin keeps the trailing sheet on
    // the physical right (and rounds its right corners).
    let sheet_node = node(&app, pinned_ltr);
    assert_eq!(
        sheet_node.right,
        Val::Px(0.0),
        "explicit LTR docks trailing right"
    );
    assert_eq!(sheet_node.left, Val::Auto);
    let radii = app
        .world()
        .get::<ThemeShape>(pinned_ltr)
        .expect("pinned LTR sheet shape")
        .0
        .radii();
    assert_eq!(
        radii,
        [
            SIDE_SHEET_MODAL_RADIUS_DP,
            0.0,
            0.0,
            SIDE_SHEET_MODAL_RADIUS_DP
        ]
    );

    // The explicitly-RTL pin agrees with the RTL theme: physical left.
    let sheet_node = node(&app, pinned_rtl);
    assert_eq!(sheet_node.left, Val::Px(0.0));
    assert_eq!(sheet_node.right, Val::Auto);

    // Flip the theme to LTR: the explicit pins do not move, while a sheet
    // without a pin follows the theme back to the physical right.
    let mut defaulted = Entity::PLACEHOLDER;
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Ltr;
    spawn_tree_with_theme(&mut app, |parent, theme| {
        defaulted = Md3SideSheet::new().trailing().modal().spawn(parent, theme);
    });
    app.update();
    // The already-spawned pinned sheets keep the geometry they spawned
    // with; only the new defaulted sheet reflects the LTR theme.
    assert_eq!(node(&app, pinned_rtl).left, Val::Px(0.0));
    let sheet_node = node(&app, defaulted);
    assert_eq!(
        sheet_node.right,
        Val::Px(0.0),
        "an unpinned trailing sheet follows the LTR theme to the right"
    );
    assert_eq!(sheet_node.left, Val::Auto);
}

/// Flutter's `_ScaffoldLayout` stacks app bar, body, and bottom widgets
/// over the full scaffold height (`scaffold.dart:1038-1112`): the app bar
/// spans the top, the body grows between them, `contentBottom` is raised
/// by the greater of the bottom-widgets height and the safe-area bottom
/// (`scaffold.dart:1085-1088`), and an `endFloat` FAB floats
/// `kFloatingActionButtonMargin` (16 dp,
/// `floating_action_button_location.dart:25,559-570`) above that edge.
#[test]
fn scaffold_slots_sum_to_the_window_and_fab_clears_the_bottom_bar() {
    let mut app = test_app();
    // Safe-area bottom of 24 dp (foundation resource is the single source
    // the viewport sync mirrors into `Md3ViewportContext.safe_area`).
    app.world_mut()
        .resource_mut::<bevy_ui_foundation::SafeAreaInsets>()
        .set(0.0, 0.0, 24.0, 0.0);

    let (root, _) = spawn_box_scaffold(
        &mut app,
        Md3Scaffold::new().fab_location(Md3FabLocation::EndFloat),
        64.0,
        80.0,
        56.0,
    );
    app.update();
    app.update();

    // Fresh state after the geometry sync measured the slot boxes.
    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    assert_eq!(state.app_bar_height_dp, 64.0);
    assert_eq!(state.bottom_height_dp, 80.0);
    let viewport = app.world().resource::<Md3ViewportContext>().clone();
    let geometry = state.geometry(&viewport);
    assert_eq!(geometry.content_top_dp, 64.0);
    assert_eq!(geometry.content_bottom_inset_dp, 80.0);
    assert_eq!(geometry.fab_float_bottom_inset_dp, 96.0);

    // The body slot owns the leftover column height.
    let body = node(&app, state.body_entity);
    assert_eq!(body.flex_grow, 1.0);
    assert_eq!(body.min_height, Val::Px(0.0));
    // AppBar+Body+BottomBar: the slots are the root's in-flow children.
    let root_node = node(&app, root);
    assert_eq!(root_node.flex_direction, bevy::ui::FlexDirection::Column);
    assert_eq!(root_node.width, Val::Percent(100.0));
    assert_eq!(root_node.height, Val::Percent(100.0));

    // Snackbar host sits exactly on contentBottom: above the 80 dp bottom
    // bar (which already covers the 24 dp safe area).
    let host = node(&app, state.snackbar_host_entity);
    assert_eq!(host.position_type, PositionType::Absolute);
    assert_eq!(host.bottom, Val::Px(80.0));

    // EndFloat FAB: 16 dp from the right edge, 80 + 16 dp from the bottom.
    let fab_wrapper = state.fab_entity.expect("fab wrapper");
    let fab = node(&app, fab_wrapper);
    assert_eq!(fab.right, Val::Px(16.0));
    assert_eq!(fab.bottom, Val::Px(96.0));
}

/// Without a bottom bar the snackbar host still clears the safe-area
/// bottom: Flutter positions the fixed snack bar on `contentBottom`,
/// which is `max(minInsets.bottom, bottomWidgetsHeight)`
/// (`scaffold.dart:1085-1088,1235-1239`).
#[test]
fn scaffold_snackbar_host_clears_the_safe_area_without_a_bottom_bar() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<bevy_ui_foundation::SafeAreaInsets>()
        .set(0.0, 0.0, 24.0, 0.0);

    let theme = app.world().resource::<Md3Theme>().clone();
    let mut root = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|parent| {
            root = Md3Scaffold::new().spawn(
                parent,
                &theme,
                |_| {},
                |_| {},
                |_| {},
                None::<Md3ScaffoldNoFabSlot>,
            );
        });
    }
    app.world_mut().flush();
    app.update();
    app.update();

    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    assert_eq!(state.bottom_height_dp, 0.0);
    assert_eq!(node(&app, state.snackbar_host_entity).bottom, Val::Px(24.0));
    assert!(state.fab_entity.is_none());
}

/// `extendBody` lets the body run underneath the bottom widgets and
/// `extendBodyBehindAppBar` underneath the app bar
/// (`scaffold.dart:1040,1093-1099`): both slots become absolute, and the
/// body slot is then the first in-flow child, starting at the top edge.
#[test]
fn scaffold_extend_flags_let_the_body_run_underneath_the_bars() {
    let mut app = test_app();
    let (root, _) = spawn_box_scaffold(
        &mut app,
        Md3Scaffold::new()
            .extend_body(true)
            .extend_body_behind_app_bar(true),
        64.0,
        80.0,
        56.0,
    );
    app.update();
    app.update();

    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    let app_slot = node(&app, state.app_bar_entity);
    assert_eq!(app_slot.position_type, PositionType::Absolute);
    assert_eq!(app_slot.top, Val::Px(0.0));

    let bottom_slot = node(&app, state.bottom_bar_entity);
    assert_eq!(bottom_slot.position_type, PositionType::Absolute);
    assert_eq!(bottom_slot.bottom, Val::Px(0.0));

    // The footer stacks above the bottom bar by its measured height.
    let footer_slot = node(&app, state.footer_entity);
    assert_eq!(footer_slot.position_type, PositionType::Absolute);
    assert_eq!(footer_slot.bottom, Val::Px(80.0));

    // No residual inset: the body reaches the bottom edge.
    assert_eq!(node(&app, root).padding.bottom, Val::Px(0.0));
}

/// A host-set keyboard inset (`viewInsets.bottom`, 300 dp) shrinks the
/// body only when `resizeToAvoidBottomInset` is set — Flutter's default
/// (`scaffold.dart:2776-2778,3217-3219`): the residual inset below the
/// 80 dp bottom bar lands on the root's bottom padding, moving the whole
/// column up by 220 dp.
#[test]
fn scaffold_keyboard_inset_shrinks_the_body_only_when_resizing() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3ViewportContext>()
        .view_insets =
        bevy_ui_material::foundations::breakpoints::SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0);

    let (root, _) = spawn_box_scaffold(&mut app, Md3Scaffold::new(), 64.0, 80.0, 56.0);
    app.update();
    app.update();
    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    assert_eq!(node(&app, root).padding.bottom, Val::Px(220.0));
    assert_eq!(
        node(&app, state.snackbar_host_entity).bottom,
        Val::Px(300.0)
    );

    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3ViewportContext>()
        .view_insets =
        bevy_ui_material::foundations::breakpoints::SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0);
    let (root, _) = spawn_box_scaffold(
        &mut app,
        Md3Scaffold::new().resize_to_avoid_bottom_inset(false),
        64.0,
        80.0,
        56.0,
    );
    app.update();
    app.update();
    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    assert_eq!(node(&app, root).padding.bottom, Val::Px(0.0));
    assert_eq!(node(&app, state.snackbar_host_entity).bottom, Val::Px(80.0));
}

/// A top FAB location straddles the app-bar/body boundary: with a 64 dp
/// app bar and a 56 dp FAB the wrapper top is `64 - 56 / 2 = 36` dp
/// (`FabTopOffsetY`, `floating_action_button_location.dart:544-551`).
#[test]
fn scaffold_top_fab_straddles_the_app_bar_edge() {
    let mut app = test_app();
    let (_, state) = spawn_box_scaffold(
        &mut app,
        Md3Scaffold::new().fab_location(Md3FabLocation::EndTop),
        64.0,
        80.0,
        56.0,
    );
    app.update();
    app.update();

    let fab = node(&app, state.fab_entity.expect("fab wrapper"));
    assert_eq!(fab.top, Val::Px(36.0));
    assert_eq!(fab.bottom, Val::Auto);
    assert_eq!(fab.right, Val::Px(16.0));
}

/// A docked FAB centres on the top of the bottom bar: with an 80 dp
/// bottom bar and a 56 dp FAB the wrapper bottom is `80 - 56 / 2 = 52`
/// dp (`FabDockedOffsetY`, `floating_action_button_location.dart:590-629`).
#[test]
fn scaffold_docked_fab_centres_on_the_bottom_bar_top() {
    let mut app = test_app();
    let (_, state) = spawn_box_scaffold(
        &mut app,
        Md3Scaffold::new().fab_location(Md3FabLocation::CenterDocked),
        64.0,
        80.0,
        56.0,
    );
    app.update();
    app.update();

    let fab = node(&app, state.fab_entity.expect("fab wrapper"));
    assert_eq!(fab.bottom, Val::Px(52.0));
    assert_eq!(fab.top, Val::Auto);
    assert_eq!(fab.left, Val::Px(0.0));
    assert_eq!(fab.right, Val::Px(0.0));
}

/// Without a bottom bar a docked FAB resolves to the bottom view
/// padding: the safe margin branch `bottomMinInset == 0 ⇒
/// bottomViewPadding` (`FabDockedOffsetY`,
/// `floating_action_button_location.dart:605-608`) puts its bottom
/// edge 24 dp above the scaffold bottom under a 24 dp safe area.
#[test]
fn scaffold_docked_fab_without_bottom_bar_sits_on_the_safe_area() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<bevy_ui_foundation::SafeAreaInsets>()
        .set(0.0, 0.0, 24.0, 0.0);
    let (_, state) = spawn_box_scaffold(
        &mut app,
        Md3Scaffold::new().fab_location(Md3FabLocation::CenterDocked),
        64.0,
        0.0,
        56.0,
    );
    app.update();
    app.update();

    let fab = node(&app, state.fab_entity.expect("fab wrapper"));
    assert_eq!(fab.bottom, Val::Px(24.0));
}

/// Directional docked locations mirror under RTL like the float
/// family (`FabStartOffsetX`/`FabEndOffsetX`,
/// `floating_action_button_location.dart:664-696`): `EndDocked` docks
/// to the physical left under an RTL theme.
#[test]
fn scaffold_end_docked_fab_mirrors_under_rtl() {
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    let (_, state) = spawn_box_scaffold(
        &mut app,
        Md3Scaffold::new().fab_location(Md3FabLocation::EndDocked),
        64.0,
        80.0,
        56.0,
    );
    app.update();
    app.update();

    let fab = node(&app, state.fab_entity.expect("fab wrapper"));
    assert_eq!(fab.left, Val::Px(16.0));
    assert_eq!(fab.right, Val::Auto);
    assert_eq!(fab.bottom, Val::Px(52.0));
}

/// A contained FAB centres inside the bottom-widgets band: an 80 dp
/// bar with a 56 dp FAB leaves `(80 - 56) / 2 = 12` dp of air below
/// (`FabContainedOffsetY`, `floating_action_button_location.dart:638-661`).
/// The pure geometry resolver publishes the same insets at the
/// standard diameter.
#[test]
fn scaffold_contained_fab_centres_inside_the_bottom_bar_band() {
    let mut app = test_app();
    let (root, state) = spawn_box_scaffold(
        &mut app,
        Md3Scaffold::new().fab_location(Md3FabLocation::EndContained),
        64.0,
        80.0,
        56.0,
    );
    app.update();
    app.update();

    let fab = node(&app, state.fab_entity.expect("fab wrapper"));
    assert_eq!(fab.bottom, Val::Px(12.0));
    assert_eq!(fab.right, Val::Px(16.0));

    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    let viewport = app.world().resource::<Md3ViewportContext>().clone();
    let geometry = state.geometry(&viewport);
    assert_eq!(geometry.fab_docked_bottom_inset_dp, 52.0);
    assert_eq!(geometry.fab_contained_bottom_inset_dp, 12.0);
}

/// Changing `fab_location` at runtime runs the scaling animator: the
/// wrapper node resolves to the new location immediately while the
/// `UiTransform` holds the begin offset and the scale eases out over
/// the first 200 ms segue, then jumps and eases back over the second
/// (`FloatingActionButtonAnimator.scaling`,
/// `floating_action_button_location.dart:957-980`, move controller
/// `kFloatingActionButtonSegue * 2`, `scaffold.dart:2793`).
#[test]
fn scaffold_fab_location_change_runs_the_scaling_animator() {
    use std::time::Duration;

    let mut app = test_app();
    let (root, state) = spawn_box_scaffold(
        &mut app,
        Md3Scaffold::new().fab_location(Md3FabLocation::EndFloat),
        64.0,
        80.0,
        56.0,
    );
    app.update();
    app.update();
    let fab_entity = state.fab_entity.expect("fab wrapper");

    // Static spawn: identity transform, no timed curve running.
    let transform = app
        .world()
        .get::<bevy::ui::UiTransform>(fab_entity)
        .expect("fab wrapper transform");
    assert_eq!(transform.scale, bevy::math::Vec2::ONE);
    assert_eq!(transform.translation.x, Val::Percent(0.0));

    app.world_mut()
        .get_mut::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .fab_location = Md3FabLocation::CenterFloat;
    app.update();

    // The node already resolves to the centered float location…
    let fab = node(&app, fab_entity);
    assert_eq!(fab.left, Val::Px(0.0));
    assert_eq!(fab.right, Val::Px(0.0));
    assert_eq!(fab.bottom, Val::Px(96.0));
    // …while the transform still holds the begin offset (a nonzero
    // percentage translation) and a scale-out curve towards 0.
    let anim_state = app
        .world()
        .get::<bevy_ui_foundation::AnimatedTransformState>(fab_entity)
        .expect("fab animator state");
    assert_eq!(anim_state.scale_x_timed.expect("scale-out seeded").to, 0.0);
    let transform = app
        .world()
        .get::<bevy::ui::UiTransform>(fab_entity)
        .expect("fab wrapper transform");
    assert!(
        !matches!(transform.translation.x, Val::Percent(p) if p == 0.0),
        "begin offset held in the transform, got {:?}",
        transform.translation.x
    );

    // Both segue legs (200 ms each) plus settle frames: the scale is
    // back at 1 and the offset identity at the new location.
    tick_n(&mut app, Duration::from_millis(250), 4);
    app.update();
    let anim_state = app
        .world()
        .get::<bevy_ui_foundation::AnimatedTransformState>(fab_entity)
        .expect("fab animator state");
    assert_eq!(anim_state.scale_x_timed.expect("scale-in seeded").to, 1.0);
    assert!(anim_state.scale_x_timed.expect("scale-in curve").completed);
    let transform = app
        .world()
        .get::<bevy::ui::UiTransform>(fab_entity)
        .expect("fab wrapper transform");
    assert_eq!(transform.scale, bevy::math::Vec2::ONE);
    assert_eq!(transform.translation.x, Val::Percent(0.0));
    assert_eq!(transform.translation.y, Val::Percent(0.0));

    // A zero-dt frame afterwards leaves the settled transform alone.
    tick(&mut app, Duration::ZERO);
    let transform = app
        .world()
        .get::<bevy::ui::UiTransform>(fab_entity)
        .expect("fab wrapper transform");
    assert_eq!(transform.scale, bevy::math::Vec2::ONE);
}

/// With the no-animation animator a runtime location change jumps
/// straight to the new location with an identity transform
/// (`FloatingActionButtonAnimator.noAnimation`,
/// `floating_action_button_location.dart:1009-1026`).
#[test]
fn scaffold_fab_location_change_with_no_animation_jumps_straight_over() {
    let mut app = test_app();
    let (root, state) = spawn_box_scaffold(
        &mut app,
        Md3Scaffold::new()
            .fab_location(Md3FabLocation::EndFloat)
            .fab_animator(Md3FabAnimator::NoAnimation),
        64.0,
        80.0,
        56.0,
    );
    app.update();
    app.update();
    let fab_entity = state.fab_entity.expect("fab wrapper");

    app.world_mut()
        .get_mut::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .fab_location = Md3FabLocation::CenterDocked;
    app.update();

    let fab = node(&app, fab_entity);
    assert_eq!(fab.left, Val::Px(0.0));
    assert_eq!(fab.right, Val::Px(0.0));
    assert_eq!(fab.bottom, Val::Px(52.0));
    let anim_state = app
        .world()
        .get::<bevy_ui_foundation::AnimatedTransformState>(fab_entity)
        .expect("fab animator state");
    assert!(anim_state.scale_x_timed.is_none());
    let transform = app
        .world()
        .get::<bevy::ui::UiTransform>(fab_entity)
        .expect("fab wrapper transform");
    assert_eq!(transform.scale, bevy::math::Vec2::ONE);
    assert_eq!(transform.translation.x, Val::Percent(0.0));
}

/// Spawns a WP-9 scaffold whose new slots are plain measured boxes
/// (banner 52 dp, bottom sheet 48 dp, end-drawer box 304x200) under a
/// 64 dp app bar and an 80 dp bottom bar.
fn spawn_wp9_box_scaffold(
    app: &mut bevy::app::App,
    scaffold: Md3Scaffold,
) -> (Entity, Md3ScaffoldState) {
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut root = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|parent| {
            root = scaffold.spawn_with_slots(
                parent,
                &theme,
                |slot| {
                    slot.spawn(Node {
                        height: Val::Px(64.0),
                        ..Node::default()
                    });
                },
                |slot| {
                    slot.spawn(Node {
                        flex_grow: 1.0,
                        ..Node::default()
                    });
                },
                |slot| {
                    slot.spawn(Node {
                        height: Val::Px(80.0),
                        ..Node::default()
                    });
                },
                None::<Md3ScaffoldNoFabSlot>,
                Some(
                    |slot: &mut bevy::ecs::hierarchy::ChildSpawnerCommands<'_>| {
                        slot.spawn(Node {
                            width: Val::Px(304.0),
                            height: Val::Px(200.0),
                            ..Node::default()
                        });
                    },
                ),
                Some(
                    |slot: &mut bevy::ecs::hierarchy::ChildSpawnerCommands<'_>| {
                        slot.spawn(Node {
                            width: Val::Px(200.0),
                            height: Val::Px(48.0),
                            ..Node::default()
                        });
                    },
                ),
                Some(
                    |slot: &mut bevy::ecs::hierarchy::ChildSpawnerCommands<'_>| {
                        slot.spawn(Node {
                            height: Val::Px(52.0),
                            ..Node::default()
                        });
                    },
                ),
            );
        });
    }
    app.world_mut().flush();
    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    (root, state)
}

/// WP-9 (M12/FE-Scaffold): the end-drawer, bottom-sheet, and banner
/// slots spawn as hosts under the scaffold root with Flutter's
/// positioning — banner at the app-bar bottom pushing `contentTop`
/// (`scaffold.dart:1071-1079`), sheet anchored on `contentBottom`
/// (`scaffold.dart:1143-1153`), end drawer as a full-size topmost
/// overlay (`scaffold.dart:1284-1287`).
#[test]
fn scaffold_wp9_slots_spawn_with_flutter_positioning() {
    let mut app = test_app();
    let (root, _) = spawn_wp9_box_scaffold(&mut app, Md3Scaffold::new());
    app.update();
    app.update();

    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    assert_eq!(state.banner_height_dp, 52.0);
    assert_eq!(state.bottom_sheet_height_dp, 48.0);

    // Banner host: absolute strip pinned under the 64 dp app bar.
    let banner = node(&app, state.banner_entity);
    assert_eq!(banner.position_type, PositionType::Absolute);
    assert_eq!(banner.top, Val::Px(64.0));
    assert_eq!(banner.left, Val::Px(0.0));
    assert_eq!(banner.right, Val::Px(0.0));
    // The body slot carries the banner height as top padding.
    assert_eq!(node(&app, state.body_entity).padding.top, Val::Px(52.0));

    // Bottom-sheet host: bottom edge on contentBottom (80 dp bottom bar).
    let sheet = node(&app, state.bottom_sheet_entity);
    assert_eq!(sheet.position_type, PositionType::Absolute);
    assert_eq!(sheet.bottom, Val::Px(80.0));
    assert_eq!(sheet.left, Val::Px(0.0));
    assert_eq!(sheet.right, Val::Px(0.0));

    // End-drawer host: full-size absolute overlay with its content.
    let end_drawer = node(&app, state.end_drawer_host_entity);
    assert_eq!(end_drawer.position_type, PositionType::Absolute);
    assert_eq!(end_drawer.top, Val::Px(0.0));
    assert_eq!(end_drawer.bottom, Val::Px(0.0));
    let end_children = app
        .world()
        .get::<bevy::ecs::hierarchy::Children>(state.end_drawer_host_entity)
        .expect("end drawer host children");
    assert_eq!(end_children.len(), 1);

    // Geometry: banner grows contentTop (64 + 52), sheet anchors on
    // the unchanged contentBottom, float FAB straddles the sheet top.
    let viewport = app.world().resource::<Md3ViewportContext>().clone();
    let geometry = state.geometry(&viewport);
    assert_eq!(geometry.content_top_dp, 116.0);
    assert_eq!(geometry.material_banner_height_dp, 52.0);
    assert_eq!(geometry.bottom_sheet_height_dp, 48.0);
    assert_eq!(geometry.content_bottom_inset_dp, 80.0);
    assert_eq!(geometry.bottom_sheet_bottom_inset_dp, 80.0);
    assert_eq!(geometry.fab_float_bottom_inset_dp, 100.0);
}

/// WP-9: without slot content the hosts measure zero and the geometry
/// is the legacy slot-free geometry (existing scaffold tests keep
/// their values); the body slot gains no top padding.
#[test]
fn scaffold_wp9_empty_slots_keep_the_legacy_geometry() {
    let mut app = test_app();
    let (root, _) = spawn_box_scaffold(&mut app, Md3Scaffold::new(), 64.0, 80.0, 56.0);
    app.update();
    app.update();

    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    assert_eq!(state.banner_height_dp, 0.0);
    assert_eq!(state.bottom_sheet_height_dp, 0.0);
    assert_eq!(node(&app, state.body_entity).padding.top, Val::Px(0.0));
    let viewport = app.world().resource::<Md3ViewportContext>().clone();
    let geometry = state.geometry(&viewport);
    assert_eq!(geometry.content_top_dp, 64.0);
    assert_eq!(geometry.content_bottom_inset_dp, 80.0);
    assert_eq!(geometry.bottom_sheet_bottom_inset_dp, 80.0);
}

/// WP-9: extending the body behind the banner (Flutter's non-zero
/// banner-elevation case, `scaffold.dart:3107-3113`) removes the
/// banner from `contentTop` and from the body slot's top padding.
#[test]
fn scaffold_wp9_extend_behind_banner_keeps_body_padding_zero() {
    let mut app = test_app();
    let (root, _) = spawn_wp9_box_scaffold(
        &mut app,
        Md3Scaffold::new().extend_body_behind_material_banner(true),
    );
    app.update();
    app.update();

    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    assert_eq!(state.banner_height_dp, 52.0);
    assert_eq!(node(&app, state.body_entity).padding.top, Val::Px(0.0));
    let viewport = app.world().resource::<Md3ViewportContext>().clone();
    assert_eq!(state.geometry(&viewport).content_top_dp, 64.0);
}

/// Re-audit F08: the scaffold root paints the theme surface by
/// default (`scaffoldBackgroundColor`, `theme_data.dart:453`) and an
/// explicit `background_color` wins without a theme token.
#[test]
fn scaffold_wp9_root_background_defaults_to_surface_and_honours_override() {
    let mut app = test_app();
    let (root, _) = spawn_box_scaffold(&mut app, Md3Scaffold::new(), 64.0, 80.0, 56.0);
    app.update();
    let surface = app.world().resource::<Md3Theme>().color_scheme().surface;
    assert_eq!(
        app.world()
            .get::<bevy::ui::BackgroundColor>(root)
            .map(|bg| bg.0),
        Some(surface)
    );
    assert_eq!(
        app.world()
            .get::<ThemeBackgroundColor>(root)
            .map(|token| token.0),
        Some(SemanticToken::Surface)
    );

    let explicit = bevy::color::Color::srgb(0.1, 0.2, 0.3);
    let mut app = test_app();
    let (root, _) = spawn_box_scaffold(
        &mut app,
        Md3Scaffold::new().background_color(explicit),
        64.0,
        80.0,
        56.0,
    );
    app.update();
    assert_eq!(
        app.world()
            .get::<bevy::ui::BackgroundColor>(root)
            .map(|bg| bg.0),
        Some(explicit)
    );
    assert!(app.world().get::<ThemeBackgroundColor>(root).is_none());
}

/// WP-9: footer alignment/decoration reach the footer slot —
/// `persistentFooterAlignment` (`scaffold.dart:1693`, default
/// centerEnd) and the 1 dp `outlineVariant` top border of the default
/// decoration (`scaffold.dart:3131-3133`, `divider.dart:166-174`).
#[test]
fn scaffold_wp9_footer_alignment_and_decoration() {
    let mut app = test_app();
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut root = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|parent| {
            root = Md3Scaffold::new()
                .persistent_footer_alignment(Md3ScaffoldFooterAlignment::Center)
                .persistent_footer_decoration(Md3ScaffoldFooterDecoration::DefaultBorder)
                .spawn(
                    parent,
                    &theme,
                    |_| {},
                    |_| {},
                    |_| {},
                    None::<Md3ScaffoldNoFabSlot>,
                );
        });
    }
    app.world_mut().flush();
    app.update();

    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    assert_eq!(
        state.persistent_footer_alignment,
        Md3ScaffoldFooterAlignment::Center
    );
    let footer = node(&app, state.footer_entity);
    assert_eq!(footer.border.top, Val::Px(1.0));
    assert_eq!(footer.justify_content, bevy::ui::JustifyContent::Center);
    let bar = app
        .world()
        .get::<bevy_ui_foundation::OverflowBarNode>(state.footer_entity)
        .expect("footer overflow bar");
    assert_eq!(
        bar.alignment,
        Some(bevy_ui_foundation::layout::MainAxisAlignment::Center)
    );
    let expected_border = theme.color_scheme().outline_variant;
    assert_eq!(
        app.world()
            .get::<bevy::ui::BorderColor>(state.footer_entity)
            .copied(),
        Some(bevy::ui::BorderColor::all(expected_border))
    );
}

/// WP-9: `drawerEdgeDragWidth` retunes the base width of edge-drag
/// strips spawned under the scaffold's drawer hosts (Flutter passes
/// the scaffold value into each `DrawerController`,
/// `scaffold.dart:2947,2974`); `0.0` keeps the drawer default path.
#[test]
fn scaffold_wp9_edge_drag_width_retunes_strips_under_drawer_hosts() {
    let mut app = test_app();
    let theme = app.world().resource::<Md3Theme>().clone();
    let destination = Md3NavigationDestination::new(0, "Inbox", Md3IconId::Home);
    let drawer_theme = theme.clone();
    let mut root = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|parent| {
            root = Md3Scaffold::new()
                .drawer_edge_drag_width_dp(Some(32.0))
                .spawn_with_slots(
                    parent,
                    &theme,
                    |_| {},
                    |_| {},
                    |_| {},
                    None::<Md3ScaffoldNoFabSlot>,
                    Some(
                        move |slot: &mut bevy::ecs::hierarchy::ChildSpawnerCommands<'_>| {
                            Md3NavigationDrawer::new(vec![destination])
                                .open(false)
                                .placement(Md3NavigationDrawerPlacement::End)
                                .spawn(slot, &drawer_theme);
                        },
                    ),
                    None::<fn(&mut bevy::ecs::hierarchy::ChildSpawnerCommands<'_>)>,
                    None::<fn(&mut bevy::ecs::hierarchy::ChildSpawnerCommands<'_>)>,
                );
        });
    }
    app.world_mut().flush();
    app.update();
    app.update();
    app.update();

    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    assert_eq!(state.drawer_edge_drag_width_dp, Some(32.0));

    let mut query = app
        .world_mut()
        .query::<(Entity, &Md3NavigationDrawerEdgeStrip, &Node)>();
    let strips: Vec<_> = query
        .iter(app.world())
        .map(|(entity, strip, node)| (entity, strip.owner, node.width))
        .collect();
    assert_eq!(strips.len(), 1, "exactly one closed-drawer strip");
    assert_eq!(strips[0].2, Val::Px(32.0));
}

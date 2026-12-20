//! WP-27-3/ADAPT-21 runtime canonical scaffold integration tests:
//! plugin-registered pane hosts, display toggling across relayouts,
//! feed grid retemplating, and `PopScope` back handling
//! (`material/about.dart:1351-1392,1456-1469`).

use super::common::{node, test_app};

use bevy::prelude::Node;
use bevy_ui_material::adaptive::{
    FeedScaffold, ListDetailScaffold, Md3CanonicalLayoutMode, Md3CanonicalScaffoldState,
    Md3DetailArguments, Md3PaneRole, request_canonical_detail_pop,
};
use bevy_ui_material::foundations::breakpoints::Md3ViewportContext;

/// WP-27-3/ADAPT-21 plugin wiring: `Md3Plugin` registers the
/// canonical runtime sync, so a list/detail scaffold spawns pane
/// hosts, toggles their display across the ladder, and preserves
/// the host entities (Flutter `_MasterDetailFlow`,
/// `material/about.dart:1351-1392`).
#[test]
fn canonical_runtime_hosts_toggle_with_the_plugin() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3ViewportContext>()
        .update_from_size(400.0, 800.0);
    let scaffold = app
        .world_mut()
        .spawn((ListDetailScaffold::new(), Node::default()))
        .id();
    app.update();
    let state = app
        .world()
        .get::<Md3CanonicalScaffoldState>(scaffold)
        .expect("canonical state after the first sync");
    let list = state.pane(Md3PaneRole::Primary).expect("list host");
    let detail = state.pane(Md3PaneRole::Secondary).expect("detail host");
    assert_eq!(state.mode(), Md3CanonicalLayoutMode::Nested);
    assert_eq!(node(&app, list).display, bevy::ui::Display::Flex);
    assert_eq!(node(&app, detail).display, bevy::ui::Display::None);

    app.world_mut()
        .entity_mut(scaffold)
        .get_mut::<ListDetailScaffold>()
        .expect("scaffold")
        .select_detail();
    app.world_mut()
        .entity_mut(scaffold)
        .insert(Md3DetailArguments::new(42_u32));
    app.update();
    assert_eq!(node(&app, list).display, bevy::ui::Display::None);
    assert_eq!(node(&app, detail).display, bevy::ui::Display::Flex);
    assert!(
        app.world()
            .get::<bevy_ui_foundation::PopScope>(detail)
            .is_some(),
        "nested detail route carries the PopScope back guard"
    );

    app.world_mut()
        .resource_mut::<Md3ViewportContext>()
        .update_from_size(1000.0, 800.0);
    app.update();
    let state = app
        .world()
        .get::<Md3CanonicalScaffoldState>(scaffold)
        .expect("state survives the relayout");
    assert_eq!(state.pane(Md3PaneRole::Primary), Some(list));
    assert_eq!(state.pane(Md3PaneRole::Secondary), Some(detail));
    assert_eq!(state.mode(), Md3CanonicalLayoutMode::Lateral);
    assert_eq!(node(&app, list).display, bevy::ui::Display::Flex);
    assert_eq!(node(&app, detail).display, bevy::ui::Display::Flex);
    assert_eq!(
        state
            .cached_detail_arguments()
            .and_then(|args| args.downcast_ref::<u32>()),
        Some(&42),
        "detail arguments survive nested -> lateral"
    );
}

/// WP-27-3/ADAPT-21: back pops the nested detail through the
/// foundation `PopScope` guard and the plugin-registered observer
/// (`about.dart:1456-1469`), restoring the list pane.
#[test]
fn canonical_detail_back_pops_through_pop_scope() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3ViewportContext>()
        .update_from_size(400.0, 800.0);
    let scaffold = app
        .world_mut()
        .spawn((ListDetailScaffold::with_detail(true), Node::default()))
        .id();
    app.update();
    let state = app
        .world()
        .get::<Md3CanonicalScaffoldState>(scaffold)
        .expect("canonical state");
    let list = state.pane(Md3PaneRole::Primary).expect("list host");
    let detail = state.pane(Md3PaneRole::Secondary).expect("detail host");
    assert_eq!(node(&app, detail).display, bevy::ui::Display::Flex);

    {
        let mut commands = app.world_mut().commands();
        request_canonical_detail_pop(&mut commands, detail);
    }
    app.world_mut().flush();
    app.update();

    let scaffold_state = app
        .world()
        .get::<ListDetailScaffold>(scaffold)
        .expect("scaffold");
    assert!(!scaffold_state.detail_selected, "back popped the detail");
    let state = app
        .world()
        .get::<Md3CanonicalScaffoldState>(scaffold)
        .expect("state after pop");
    assert_eq!(state.focused_pane(), Md3PaneRole::Primary);
    assert_eq!(node(&app, list).display, bevy::ui::Display::Flex);
    assert_eq!(node(&app, detail).display, bevy::ui::Display::None);
}

/// WP-27-3/ADAPT-21: the feed runtime spawns one grid host and
/// retemplates its columns on the same entity across relayouts.
#[test]
fn canonical_feed_grid_host_retemplates_with_the_plugin() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3ViewportContext>()
        .update_from_size(400.0, 800.0);
    let scaffold = app
        .world_mut()
        .spawn((FeedScaffold::new(), Node::default()))
        .id();
    app.update();
    let state = app
        .world()
        .get::<Md3CanonicalScaffoldState>(scaffold)
        .expect("canonical state");
    let grid = state.pane(Md3PaneRole::Primary).expect("feed host");
    assert_eq!(state.feed_columns(), 1);
    assert_eq!(node(&app, grid).display, bevy::ui::Display::Grid);

    app.world_mut()
        .resource_mut::<Md3ViewportContext>()
        .update_from_size(1700.0, 800.0);
    app.update();
    app.update();
    let state = app
        .world()
        .get::<Md3CanonicalScaffoldState>(scaffold)
        .expect("state survives the relayout");
    assert_eq!(state.pane(Md3PaneRole::Primary), Some(grid));
    assert_eq!(state.feed_columns(), 3);
}

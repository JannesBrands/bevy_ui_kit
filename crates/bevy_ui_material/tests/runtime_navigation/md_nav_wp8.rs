//! md-nav WP-8 acceptance tests: drawer entries scroll structure,
//! header child exclusivity, standalone/in-drawer header insets, and
//! the user-accounts header alias. Flutter refs inline.

use super::common::{activate, spawn_ui, test_app};
use super::{navigation_items, subtree, text_entity};

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::{Node, Text};
use bevy::ui::Val;

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::{
    Md3DrawerEntry, Md3NavigationDestination, Md3NavigationDrawer, Md3NavigationDrawerHeader,
    Md3NavigationState, Md3UserAccountsDrawerHeader,
};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::layout::Md3ScrollViewport;
use bevy_ui_material::foundations::theme::ThemeBackgroundColor;

fn node(app: &bevy::app::App, entity: Entity) -> Node {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .clone()
}

fn dest(id: u32, label: &str) -> Md3NavigationDestination {
    Md3NavigationDestination::new(id, label, Md3IconId::Home)
}

#[test]
fn wp8_entries_drawer_scrolls_with_dividers_and_custom_entities() {
    let mut app = test_app();
    let custom = app.world_mut().spawn(Node::default()).id();
    let mut entries = vec![Md3DrawerEntry::Divider, Md3DrawerEntry::Custom(custom)];
    for i in 0..18 {
        entries.push(Md3DrawerEntry::Destination(dest(
            u32::try_from(i).expect("fits"),
            &format!("Entry {i}"),
        )));
    }
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(vec![])
            .entries(entries)
            .spawn(parent, theme)
    });
    app.update();

    // Scroll wrapper exists inside the drawer (200+ dp of entries on a
    // 304 dp panel would overflow without it).
    let viewport = subtree(&app, drawer)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3ScrollViewport>()
                .is_some()
        })
        .expect("entries scroll viewport");
    let wrapper_node = node(&app, viewport);
    assert_eq!(wrapper_node.flex_grow, 1.0);
    assert_eq!(wrapper_node.min_height, Val::Px(0.0));

    // Divider: 1 dp outlineVariant node with 8 dp vertical margins.
    let divider = subtree(&app, drawer)
        .into_iter()
        .find(|entity| {
            let node = app.world().entity(*entity).get::<Node>();
            node.is_some_and(|node| node.height == Val::Px(1.0))
                && app
                    .world()
                    .entity(*entity)
                    .get::<ThemeBackgroundColor>()
                    .is_some_and(|token| token.0 == SemanticToken::OutlineVariant)
        })
        .expect("divider node");
    let divider_node = node(&app, divider);
    assert_eq!(divider_node.margin.top, Val::Px(8.0));
    assert_eq!(divider_node.margin.bottom, Val::Px(8.0));

    // Custom entity mounted inside the scroll wrapper.
    assert!(subtree(&app, viewport).contains(&custom));
    let custom_parent = app
        .world()
        .entity(custom)
        .get::<ChildOf>()
        .expect("custom parent")
        .parent();
    assert_eq!(custom_parent, viewport);

    // Destination entries select by destination ordinal.
    let items = navigation_items(&mut app);
    assert_eq!(items.len(), 18);
    activate(&mut app, items[2].0);
    let state = app
        .world()
        .entity(drawer)
        .get::<Md3NavigationState>()
        .expect("drawer state");
    assert_eq!(state.selected_index, 2);
}

#[test]
fn wp8_header_child_replaces_auto_text_block() {
    let mut app = test_app();
    let child = app.world_mut().spawn(Node::default()).id();
    let header = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawerHeader::new()
            .title("Should not render")
            .subtitle("Hidden supporting line")
            .child(child)
            .spawn(parent, theme)
    });
    app.update();
    assert!(subtree(&app, header).contains(&child), "child is mounted");
    // Neither auto text renders.
    let texts: Vec<String> = {
        let world = app.world_mut();
        let mut query = world.query::<&Text>();
        query.iter(world).map(|text| text.0.clone()).collect()
    };
    assert!(!texts.iter().any(|text| text == "Should not render"));
    assert!(!texts.iter().any(|text| text == "Hidden supporting line"));
}

#[test]
fn wp8_header_in_drawer_effective_inset_stays_16dp() {
    let mut app = test_app();
    // Standalone header entity (16 dp), then attached to a drawer.
    let theme = bevy_ui_material::Md3Theme::default();
    let mut header = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands.spawn(Node::default()).with_children(|parent| {
            header = Md3NavigationDrawerHeader::new()
                .title("Workspace")
                .spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    assert_eq!(node(&app, header).padding.left, Val::Px(16.0));

    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(vec![dest(0, "Home")])
            .header(header)
            .spawn(parent, theme)
    });
    app.update();
    let root_padding = node(&app, drawer).padding.left;
    let header_padding = node(&app, header).padding.left;
    assert_eq!(root_padding, Val::Px(12.0), "drawer tile padding");
    assert_eq!(
        header_padding,
        Val::Px(4.0),
        "WP-8 reduction by tile padding"
    );
    assert_eq!(
        header_padding,
        Val::Px(16.0 - 12.0),
        "effective inset 12 + 4 = 16 dp"
    );
    let _ = text_entity(&mut app, "Workspace");
}

#[test]
fn wp8_user_accounts_header_alias_matches_generic_header() {
    let mut app = test_app();
    let picture = app.world_mut().spawn(Node::default()).id();
    let header = spawn_ui(&mut app, |parent, theme| {
        Md3UserAccountsDrawerHeader::new()
            .account_name("Ada Lovelace")
            .account_email("ada@example.com")
            .picture(picture)
            .details(true)
            .spawn(parent, theme)
    });
    app.update();
    assert!(
        app.world()
            .entity(header)
            .get::<bevy_ui_material::components::navigation::Md3NavigationDrawerHeaderMarker>()
            .is_some()
    );
    let _ = text_entity(&mut app, "Ada Lovelace");
    let _ = text_entity(&mut app, "ada@example.com");
    assert!(subtree(&app, header).contains(&picture), "picture mounted");
    // Details button present (48 dp, WP-2).
    let details = subtree(&app, header)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<bevy_ui_material::core::a11y::Md3A11yMeta>()
                .is_some_and(|meta| meta.label.as_deref() == Some("Account details"))
        })
        .expect("details button");
    assert_eq!(node(&app, details).width, Val::Px(48.0));
}

#[test]
fn wp8_tile_padding_builder_maps_to_root_padding() {
    let mut app = test_app();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(vec![dest(0, "Home")])
            .tile_padding_dp(20.0)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(node(&app, drawer).padding.left, Val::Px(20.0));
    assert_eq!(node(&app, drawer).padding.right, Val::Px(20.0));
}

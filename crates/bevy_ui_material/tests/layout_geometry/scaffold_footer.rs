//! Persistent-footer slot visibility: an unpopulated footer host
//! contributes no height to the scaffold bottom (`contentBottom`).

use super::common::{node, test_app};

use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::ui::{Display, Val};

use bevy_ui_material::{Md3Scaffold, Md3ScaffoldNoFabSlot, Md3ScaffoldState, Md3Theme};

/// Spawns a scaffold whose bottom-bar slot is a plain 80 dp box and
/// returns the root plus its runtime state after the spawn flush.
fn spawn_bottom_bar_scaffold(app: &mut bevy::app::App) -> (Entity, Md3ScaffoldState) {
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut root = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        commands.entity(parent).with_children(|parent| {
            root = Md3Scaffold::new().spawn(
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

/// An unpopulated persistent-footer host contributes no height:
/// Flutter only adds the slot for non-null `persistentFooterButtons`
/// (`scaffold.dart:3317`), so the permanent host must start hidden
/// (its 8 dp padding alone would reserve 16 dp of `contentBottom`
/// and lift the snackbar host). Populating it restores the slot.
#[test]
fn scaffold_empty_footer_host_measures_zero_until_populated() {
    let mut app = test_app();
    let (root, state) = spawn_bottom_bar_scaffold(&mut app);

    assert_eq!(
        node(&app, state.footer_entity).display,
        Display::None,
        "empty footer host starts hidden at spawn"
    );

    app.update();
    app.update();
    let state = app
        .world()
        .get::<Md3ScaffoldState>(root)
        .expect("scaffold state")
        .clone();
    assert_eq!(
        node(&app, state.footer_entity).display,
        Display::None,
        "empty footer host stays hidden after sync"
    );
    assert_eq!(
        state.bottom_height_dp, 80.0,
        "bottom height is the bottom bar alone while the footer is empty"
    );
    assert_eq!(
        node(&app, state.snackbar_host_entity).bottom,
        Val::Px(80.0),
        "snackbar host anchors on the bottom bar, not on footer padding"
    );

    // Populate the footer: the sync displays the slot again and its
    // height joins the bottom height.
    {
        let mut commands = app.world_mut().commands();
        commands
            .entity(state.footer_entity)
            .with_children(|parent| {
                parent.spawn(Node {
                    height: Val::Px(20.0),
                    ..Node::default()
                });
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
    assert_eq!(
        node(&app, state.footer_entity).display,
        Display::Flex,
        "populated footer host is displayed again"
    );
    assert!(
        state.bottom_height_dp > 80.0,
        "populated footer contributes height, got {}",
        state.bottom_height_dp
    );
}

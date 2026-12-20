use super::common::{activate, current_theme, spawn_parent, test_app};
use super::{EventCounter, assert_painted_height_with_tap_target_footprint};

use bevy::prelude::Val;

/// Returns the layout `Display` of `entity`'s own node (re-audit B03:
/// collapsed labels and hidden menu members use `Display::None`).
fn display_of(app: &bevy::app::App, entity: bevy::ecs::entity::Entity) -> bevy::ui::Display {
    app.world()
        .entity(entity)
        .get::<bevy::prelude::Node>()
        .expect("node")
        .display
}

use bevy_ui_material::components::actions::{
    ExtendedFab, Fab, FabMenu, Md3ExtendedFab, Md3ExtendedFabSize, Md3Fab, Md3FabColor, Md3FabMenu,
    Md3FabMenuState, Md3FabSize, md_fab,
};

use bevy_ui_material::core::assets::Md3IconId;

use bevy_ui_material::foundations::theme::ThemeBackgroundColor;

#[test]
fn fabs_cover_sizes_and_colour_roles() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let mut entities = Vec::new();
    for (size, color) in [
        (Md3FabSize::Small, Md3FabColor::Primary),
        (Md3FabSize::Standard, Md3FabColor::Primary),
        (Md3FabSize::Medium, Md3FabColor::Secondary),
        (Md3FabSize::Large, Md3FabColor::Tertiary),
    ] {
        let entity = {
            let mut commands = app.world_mut().commands();
            Md3Fab::new(Md3IconId::Edit).size(size).color(color).spawn(
                &mut commands,
                parent,
                &theme,
            )
        };
        entities.push((entity, size, color));
    }
    let lowered = {
        let mut commands = app.world_mut().commands();
        md_fab(&mut commands, parent, &theme, Md3IconId::Add)
    };
    app.update();

    for (entity, size, color) in entities {
        let spec = app.world().entity(entity).get::<Fab>().unwrap();
        assert_eq!(spec.size, size);
        assert_eq!(spec.color, color);
        // The small FAB paints at its 40 dp diameter with the 48 dp layout
        // footprint reserved as margin (`floating_action_button.dart`:
        // mini FABs are 40 dp painted, 48 dp layout); larger tiers are
        // already at or above the target.
        assert_painted_height_with_tap_target_footprint(&app, entity, size.diameter_dp());

        let node = super::common::node(&app, entity);
        assert_eq!(node.width, Val::Px(size.diameter_dp()));
        assert_eq!(node.height, Val::Px(size.diameter_dp()));

        let background = app
            .world()
            .entity(super::common::painted_of(&app, entity))
            .get::<ThemeBackgroundColor>()
            .expect("FAB container");
        assert_eq!(background.0, color.container_token());
    }

    assert!(app.world().entity(lowered).get::<Fab>().is_some());
    let lowered_spec = app.world().entity(lowered).get::<Fab>().unwrap();
    assert!(!lowered_spec.lowered);
}

#[test]
fn extended_fab_collapses_and_expands() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let extended = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create")
            .size(Md3ExtendedFabSize::Medium)
            .collapsible(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = app.world().entity(extended).get::<ExtendedFab>().unwrap();
    assert!(spec.expanded);
    assert_eq!(spec.size, Md3ExtendedFabSize::Medium);
    let label = spec.label_entity;
    assert!(
        app.world()
            .entity(label)
            .get::<bevy::prelude::Text>()
            .is_some()
    );

    let toggled = EventCounter::new();
    toggled.observe_toggled(&mut app, extended);

    activate(&mut app, extended);
    let spec = app.world().entity(extended).get::<ExtendedFab>().unwrap();
    assert!(!spec.expanded);
    assert_eq!(display_of(&app, label), bevy::ui::Display::None);
    // The collapsed width describes the painted surface (md-buttons WP-2);
    // the outer footprint root keeps its tap-target minima.
    let node = super::common::node(&app, extended);
    assert_eq!(node.width, Val::Px(Md3ExtendedFabSize::Medium.height_dp()));

    activate(&mut app, extended);
    let spec = app.world().entity(extended).get::<ExtendedFab>().unwrap();
    assert!(spec.expanded);
    assert_eq!(display_of(&app, label), bevy::ui::Display::Flex);
    assert_eq!(toggled.get(), 2);
}

#[test]
fn fab_menu_opens_closes_and_dispatches_actions() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let menu = {
        let mut commands = app.world_mut().commands();
        Md3FabMenu::new()
            .action(Md3IconId::Edit, "Edit")
            .action(Md3IconId::Delete, "Delete")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = app.world().entity(menu).get::<FabMenu>().unwrap();
    assert_eq!(spec.actions.len(), 2);
    let close = spec.close.expect("close button");
    let trigger = spec.trigger;
    let action = spec.actions[0];
    let state = app.world().entity(menu).get::<Md3FabMenuState>().unwrap();
    assert!(!state.open);
    assert_eq!(display_of(&app, action), bevy::ui::Display::None);
    assert_eq!(display_of(&app, close), bevy::ui::Display::None);

    let toggled = EventCounter::new();
    toggled.observe_toggled(&mut app, menu);

    activate(&mut app, trigger);
    assert!(
        app.world()
            .entity(menu)
            .get::<Md3FabMenuState>()
            .unwrap()
            .open
    );
    assert_eq!(display_of(&app, action), bevy::ui::Display::Flex);
    assert_eq!(display_of(&app, trigger), bevy::ui::Display::None);
    assert_eq!(toggled.get(), 1);

    activate(&mut app, close);
    assert!(
        !app.world()
            .entity(menu)
            .get::<Md3FabMenuState>()
            .unwrap()
            .open
    );
    assert_eq!(display_of(&app, close), bevy::ui::Display::None);
    assert_eq!(toggled.get(), 2);

    activate(&mut app, trigger);
    activate(&mut app, action);
    assert!(
        !app.world()
            .entity(menu)
            .get::<Md3FabMenuState>()
            .unwrap()
            .open
    );
    assert_eq!(toggled.get(), 4);
}

#[test]
fn disabled_fab_menu_stays_closed() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let menu = {
        let mut commands = app.world_mut().commands();
        Md3FabMenu::new()
            .action(Md3IconId::Edit, "Edit")
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let trigger = app.world().entity(menu).get::<FabMenu>().unwrap().trigger;

    let toggled = EventCounter::new();
    toggled.observe_toggled(&mut app, menu);
    activate(&mut app, trigger);

    assert!(
        !app.world()
            .entity(menu)
            .get::<Md3FabMenuState>()
            .unwrap()
            .open
    );
    assert_eq!(toggled.get(), 0);
}

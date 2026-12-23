//! md-nav WP-2 acceptance tests: badge pill/format, Tab roles and index
//! descriptions, tooltip descriptions, modal trap + Escape gating, and the
//! 48 dp drawer-header details button. Flutter references are cited inline.

use super::common::{install_test_font, spawn_ui, test_app, test_app_with_ui};
use super::{items_of, subtree};

use bevy::ecs::entity::Entity;
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::prelude::{Children, Node, Rect, Text, With};
use bevy::text::TextLayoutInfo;
use bevy::ui::{ComputedNode, PositionType, UiGlobalTransform, Val};
use bevy::ui_widgets::{Dialog, ModalDialog};

use bevy_ui_material::components::navigation::{
    Md3NavigationBadge, Md3NavigationBar, Md3NavigationDestination, Md3NavigationDrawer,
    Md3NavigationDrawerHeader, Md3NavigationDrawerVariant, Md3NavigationRail,
    Md3NavigationRailMode, Md3NavigationState, Md3Tabs, format_badge_text,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3KeyboardDismissed};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::theme::ThemeBackgroundColor;

fn dest(id: u32, label: &str, badge: &str) -> Md3NavigationDestination {
    Md3NavigationDestination::new(id, label, Md3IconId::Home).with_badge(badge)
}

fn badge_nodes(app: &mut bevy::app::App) -> Vec<(Entity, String, Node)> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<(Entity, &Children, &Node), With<Md3NavigationBadge>>();
    query
        .iter(world)
        .map(|(pill, children, node)| {
            let text = world.get::<Text>(children[0]).expect("badge label");
            (pill, text.0.clone(), node.clone())
        })
        .collect()
}

fn meta(app: &bevy::app::App, entity: Entity) -> Md3A11yMeta {
    app.world()
        .entity(entity)
        .get::<Md3A11yMeta>()
        .expect("a11y meta")
        .clone()
}

#[test]
fn wp2_badge_format_follows_flutter_counter_rule() {
    // Flutter `Badge`: 0 hidden, 1-99 number, >99 "99+" (N-35).
    assert_eq!(format_badge_text("0"), None);
    assert_eq!(format_badge_text(""), None);
    assert_eq!(format_badge_text("7").as_deref(), Some("7"));
    assert_eq!(format_badge_text("99").as_deref(), Some("99"));
    assert_eq!(format_badge_text("150").as_deref(), Some("99+"));
    assert_eq!(format_badge_text("1000").as_deref(), Some("99+"));
    // Non-numeric text capped at 4 characters.
    assert_eq!(format_badge_text("alerts!").as_deref(), Some("aler"));
    // `with_badge` normalises at construction; direct field writes are
    // normalised again at spawn via `badge_text`.
    assert_eq!(dest(0, "A", "0").badge, None);
    assert_eq!(dest(0, "A", "150").badge.as_deref(), Some("99+"));
}

#[test]
fn wp2_bar_badge_is_absolute_error_pill_and_zero_is_hidden() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(vec![
            dest(0, "Zero", "0"),
            dest(1, "Seven", "7"),
            dest(2, "Many", "150"),
        ])
        .spawn(parent, theme)
    });
    app.update();
    let badges = badge_nodes(&mut app);
    assert_eq!(badges.len(), 2, "zero badge is hidden, others render");
    let overflow = badges
        .iter()
        .find(|(_, text, _)| text == "99+")
        .expect("99+ badge");
    let entity = overflow.0;
    let node = &overflow.2;
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.top, Val::Px(0.0));
    assert_eq!(node.right, Val::Px(0.0));
    assert_eq!(node.height, Val::Px(16.0));
    assert_eq!(node.min_width, Val::Px(16.0));
    let token = app
        .world()
        .entity(entity)
        .get::<ThemeBackgroundColor>()
        .expect("badge error token")
        .0;
    assert_eq!(token, SemanticToken::Error);
    assert!(
        badges.iter().any(|(_, text, _)| text == "7"),
        "single digit renders verbatim"
    );
}

#[test]
fn wp2_drawer_badge_is_inline_pill_at_row_end() {
    let mut app = test_app();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(vec![dest(0, "Inbox", "3")]).spawn(parent, theme)
    });
    app.update();
    let badges = badge_nodes(&mut app);
    assert_eq!(badges.len(), 1);
    let (entity, text, node) = badges[0].clone();
    assert_eq!(text, "3");
    assert_ne!(
        node.position_type,
        PositionType::Absolute,
        "inline, not overlay"
    );
    assert_eq!(node.margin.left, Val::Auto, "pushed to the row end");
    assert_eq!(node.height, Val::Px(16.0));
    // The badge lives inside the drawer item subtree.
    assert!(subtree(&app, drawer).contains(&entity));
}

#[test]
fn wp2_bar_and_tabs_use_tab_roles_with_index_descriptions() {
    let mut app = test_app();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(vec![
            Md3NavigationDestination::new(0, "Home", Md3IconId::Home),
            Md3NavigationDestination::new(1, "Search", Md3IconId::Search).tooltip("Find things"),
            Md3NavigationDestination::new(2, "Settings", Md3IconId::Settings),
        ])
        .spawn(parent, theme)
    });
    app.update();
    // Flutter `NavigationBar` semantics: tabBar container (`navigation_bar.dart:293`).
    assert_eq!(meta(&app, bar).role, Md3A11yRole::TabList);
    let items = items_of(&app, bar);
    assert_eq!(items.len(), 3);
    let first = meta(&app, items[0].0);
    assert_eq!(first.role, Md3A11yRole::Tab);
    assert_eq!(first.description.as_deref(), Some("Tab 1 of 3"));
    // Tooltip wins as the description (F-12).
    let second = meta(&app, items[1].0);
    assert_eq!(second.role, Md3A11yRole::Tab);
    assert_eq!(second.description.as_deref(), Some("Find things"));
    assert_eq!(second.label.as_deref(), Some("Search"));

    // Rail items keep button semantics (WP-2 step 3).
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(vec![
            Md3NavigationDestination::new(0, "Home", Md3IconId::Home),
            Md3NavigationDestination::new(1, "Search", Md3IconId::Search),
            Md3NavigationDestination::new(2, "Settings", Md3IconId::Settings),
        ])
        .spawn(parent, theme)
    });
    app.update();
    let rail_items = items_of(&app, rail);
    assert_eq!(meta(&app, rail_items[0].0).role, Md3A11yRole::Button);

    // Tabs: content child carries Tab role + index description, label keeps
    // the merged Flutter name (div5-n2 semantics preserved).
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Details"]).spawn(parent, theme)
    });
    app.update();
    assert_eq!(meta(&app, tabs).role, Md3A11yRole::TabList);
    let tab_items = super::tab_items(&mut app);
    let content = super::children_of(&app, tab_items[0].0)[0];
    let tab_meta = meta(&app, content);
    assert_eq!(tab_meta.role, Md3A11yRole::Tab);
    assert_eq!(tab_meta.description.as_deref(), Some("Tab 1 of 2"));
    assert_eq!(tab_meta.label.as_deref(), Some("Overview Tab 1 of 2"));
}

#[test]
fn wp2_modal_rail_root_carries_focus_trap() {
    let mut app = test_app();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(super::destinations(3))
            .mode(Md3NavigationRailMode::Modal)
            .expanded(true)
            .spawn(parent, theme)
    });
    app.update();
    let entity = app.world().entity(rail);
    assert!(entity.get::<Dialog>().is_some(), "Dialog trap component");
    assert!(entity.get::<ModalDialog>().is_some(), "ModalDialog trap");
    let group = entity.get::<TabGroup>().expect("modal TabGroup");
    assert!(group.modal, "TabGroup is modal");
}

#[test]
fn wp2_escape_only_closes_modal_dismissible_surfaces() {
    // Modal, non-dismissible drawer: Escape changes nothing.
    let mut app = test_app();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(super::destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .barrier_dismissible(false)
            .spawn(parent, theme)
    });
    app.update();
    let item = items_of(&app, drawer)[0].0;
    app.world_mut()
        .trigger(Md3KeyboardDismissed { entity: item });
    app.update();
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open,
        "non-dismissible modal drawer ignores Escape"
    );

    // Standard drawer: Escape never closes.
    let mut app = test_app();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(super::destinations(3))
            .variant(Md3NavigationDrawerVariant::Standard)
            .open(true)
            .spawn(parent, theme)
    });
    app.update();
    let item = items_of(&app, drawer)[0].0;
    app.world_mut()
        .trigger(Md3KeyboardDismissed { entity: item });
    app.update();
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("state")
            .drawer_open,
        "standard drawer ignores Escape"
    );

    // Modal dismissible drawer: Escape closes.
    let mut app = test_app();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(super::destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .spawn(parent, theme)
    });
    app.update();
    let item = items_of(&app, drawer)[0].0;
    app.world_mut()
        .trigger(Md3KeyboardDismissed { entity: item });
    app.update();
    assert!(
        !app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("state")
            .drawer_open,
        "modal dismissible drawer closes on Escape"
    );

    // Non-modal expanded rail: Escape is inert; modal rail collapses.
    let mut app = test_app();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(super::destinations(3))
            .expanded(true)
            .spawn(parent, theme)
    });
    app.update();
    let item = items_of(&app, rail)[0].0;
    app.world_mut()
        .trigger(Md3KeyboardDismissed { entity: item });
    app.update();
    assert!(
        app.world()
            .entity(rail)
            .get::<Md3NavigationState>()
            .expect("state")
            .rail_expanded,
        "non-modal rail ignores Escape"
    );

    let mut app = test_app();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(super::destinations(3))
            .mode(Md3NavigationRailMode::Modal)
            .expanded(true)
            .spawn(parent, theme)
    });
    app.update();
    let item = items_of(&app, rail)[0].0;
    app.world_mut()
        .trigger(Md3KeyboardDismissed { entity: item });
    app.update();
    assert!(
        !app.world()
            .entity(rail)
            .get::<Md3NavigationState>()
            .expect("state")
            .rail_expanded,
        "modal rail collapses on Escape"
    );
}

#[test]
fn wp2_drawer_header_details_button_is_48dp() {
    let mut app = test_app();
    let header = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawerHeader::new()
            .title("Workspace")
            .details(true)
            .spawn(parent, theme)
    });
    app.update();
    let button = subtree(&app, header)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3A11yMeta>()
                .is_some_and(|meta| meta.label.as_deref() == Some("Account details"))
        })
        .expect("details button");
    let node = app
        .world()
        .entity(button)
        .get::<Node>()
        .expect("button node");
    assert_eq!(node.width, Val::Px(48.0));
    assert_eq!(node.height, Val::Px(48.0));
}

/// The label sits in the middle of the badge pill, like the centred
/// `Container` of Flutter's `Badge` (`badge.dart:200-207`).
#[test]
fn badge_label_is_centred_in_its_pill() {
    let mut app = test_app_with_ui();
    install_test_font(&mut app);
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(vec![
            dest(0, "A", "7"),
            dest(1, "B", "12"),
            dest(2, "C", "150"),
        ])
        .spawn(parent, theme)
    });
    for _ in 0..4 {
        app.update();
    }
    let badges = badge_nodes(&mut app);
    assert_eq!(badges.len(), 3);
    for (pill, text, _) in badges {
        let label = subtree(&app, pill)
            .into_iter()
            .find(|entity| app.world().get::<Text>(*entity).is_some())
            .expect("badge label");
        let rect = |entity: Entity| {
            let node = app.world().get::<ComputedNode>(entity).expect("layout");
            let transform = app
                .world()
                .get::<UiGlobalTransform>(entity)
                .expect("layout");
            Rect::from_center_size(transform.translation, node.size())
        };
        let pill_rect = rect(pill);
        let content = app.world().get::<ComputedNode>(label).expect("layout");
        let layout = app.world().get::<TextLayoutInfo>(label).expect("text");
        let top_left = rect(label).min + content.content_inset().min_inset;
        let label_rect = Rect::from_corners(top_left, top_left + layout.size);
        assert!(
            pill_rect.width() >= label_rect.width() + 8.0,
            "{text}: {pill_rect:?}"
        );
        assert!(
            pill_rect.center().distance(label_rect.center()) <= 1.0,
            "{text}: pill {pill_rect:?}, label {label_rect:?}"
        );
    }
}

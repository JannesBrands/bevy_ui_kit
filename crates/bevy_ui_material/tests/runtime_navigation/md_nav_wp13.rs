//! md-nav WP-13 acceptance tests (NAV-F4): arbitrary host-built content
//! entities per bar/rail/drawer destination. Flutter destinations carry
//! a `Widget` icon (`material/navigation_bar.dart:389-419`,
//! `navigation_rail.dart:1131-1172`, `navigation_drawer.dart:219-256`);
//! [`Md3NavigationDestination::custom`] is the entity-slot analogue:
//! the host entity replaces the icon glyph and the visible label inside
//! the destination's content slot, while the pill, badge, state layer,
//! and the item-root accessibility label are unchanged.

use super::common::{activate, spawn_ui, test_app_with_keyboard, tick};
use super::{indicator_of, items_of, label_node, observe_selection, subtree};

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::picking::Pickable;
use bevy::prelude::{Node, Text};
use bevy::ui::Val;

use bevy_ui_material::components::navigation::{
    Md3DrawerEntry, Md3NavigationBadge, Md3NavigationBar, Md3NavigationDestination,
    Md3NavigationDrawer, Md3NavigationIcon, Md3NavigationIndicator, Md3NavigationLabelBehavior,
    Md3NavigationRail, Md3NavigationRailIndicator, Md3NavigationState,
};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::states::Md3Selected;

/// Spawns a host custom-content entity of `width`×`height` dp, marked
/// pick-through like the crate's own icon nodes so presses reach the
/// destination button.
fn custom_entity(app: &mut bevy::app::App, width: f32, height: f32) -> Entity {
    app.world_mut()
        .spawn((
            Node {
                width: Val::Px(width),
                height: Val::Px(height),
                ..Default::default()
            },
            Pickable::IGNORE,
        ))
        .id()
}

fn destination(id: u32, label: &str) -> Md3NavigationDestination {
    Md3NavigationDestination::new(id, label, Md3IconId::Home)
}

/// Ancestors of `entity`, nearest parent first.
fn ancestors(app: &bevy::app::App, entity: Entity) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut current = app.world().get::<ChildOf>(entity).map(ChildOf::parent);
    while let Some(parent) = current {
        out.push(parent);
        current = app.world().get::<ChildOf>(parent).map(ChildOf::parent);
    }
    out
}

fn is_descendant_of(app: &bevy::app::App, entity: Entity, ancestor: Entity) -> bool {
    ancestors(app, entity).contains(&ancestor)
}

fn subtree_has_icon(app: &bevy::app::App, root: Entity) -> bool {
    subtree(app, root).iter().any(|entity| {
        app.world()
            .entity(*entity)
            .get::<Md3NavigationIcon>()
            .is_some()
    })
}

fn subtree_has_text(app: &bevy::app::App, root: Entity, text: &str) -> bool {
    subtree(app, root).iter().any(|entity| {
        app.world()
            .entity(*entity)
            .get::<Text>()
            .is_some_and(|value| value.0 == text)
    })
}

fn finish_selection_animation(app: &mut bevy::app::App) {
    // Past the 500 ms bar/drawer and 200 ms rail selection controllers.
    for _ in 0..6 {
        tick(app, Duration::from_millis(100));
    }
}

#[test]
fn wp13_custom_setter_defaults_and_accessors() {
    let mut app = test_app_with_keyboard();
    let custom = custom_entity(&mut app, 36.0, 36.0);

    let plain = destination(0, "Home");
    assert_eq!(plain.custom_widget, None);
    assert!(!plain.has_custom());
    assert_eq!(plain.custom_entity(), None);

    let custom_dest = destination(1, "Library").custom(custom);
    assert_eq!(custom_dest.custom_widget, Some(custom));
    assert!(custom_dest.has_custom());
    assert_eq!(custom_dest.custom_entity(), Some(custom));
    // The data-model contract stays `Clone + PartialEq` (Entity is
    // `Copy + Eq`), and the constructor path is unchanged.
    assert_eq!(custom_dest, custom_dest.clone());
    assert_ne!(plain, custom_dest);
}

#[test]
fn wp13_bar_custom_destination_replaces_icon_and_label_and_selects() {
    let mut app = test_app_with_keyboard();
    let custom = custom_entity(&mut app, 36.0, 36.0);
    let destinations = vec![
        destination(0, "Home"),
        destination(1, "Library").custom(custom),
        destination(2, "Settings"),
    ];
    // Flutter: the destinations' `icon` widgets are painted over the
    // indicator (`navigation_bar.dart:471-497`); the label stays a
    // separate string (`:432-438` semantics/`label`).
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations)
            .selected_index(1)
            .label_behavior(Md3NavigationLabelBehavior::OnlyShowSelected)
            .spawn(parent, theme)
    });
    app.update();
    finish_selection_animation(&mut app);

    let items = items_of(&app, bar);
    assert_eq!(items.len(), 3);
    let item = items[1].0;

    // The host entity lives inside the selected destination's pill,
    // with its own layout untouched.
    assert!(is_descendant_of(&app, custom, item));
    let pill = indicator_of(&app, item).expect("bar pill of custom item");
    assert!(is_descendant_of(&app, custom, pill));
    let custom_node = app
        .world()
        .entity(custom)
        .get::<Node>()
        .expect("custom node")
        .clone();
    assert_eq!(custom_node.width, Val::Px(36.0));
    assert_eq!(custom_node.height, Val::Px(36.0));

    // Neither the icon glyph nor a visible label node is spawned for
    // the custom destination; the ordinary siblings keep both.
    assert!(!subtree_has_icon(&app, item));
    assert!(label_node(&app, item).is_none());
    assert!(!subtree_has_text(&app, item, "Library"));
    assert!(subtree_has_icon(&app, items[0].0));
    assert!(label_node(&app, items[0].0).is_some());

    // Selection, pill, and a11y stay on the item root: the accessible
    // name still comes from the destination data.
    assert_eq!(
        app.world()
            .entity(item)
            .get::<Md3NavigationDestination>()
            .and_then(|dest| dest.custom_widget),
        Some(custom)
    );
    assert_eq!(
        app.world()
            .entity(item)
            .get::<Md3A11yMeta>()
            .and_then(|meta| meta.label.as_deref()),
        Some("Library")
    );
    assert!(app.world().entity(item).get::<Md3Selected>().is_some());
    assert!(app.world().entity(pill).get::<Md3Selected>().is_some());
    assert!(
        app.world()
            .entity(pill)
            .get::<Md3NavigationIndicator>()
            .expect("pill indicator")
            .selected
    );

    // Activating a sibling moves selection and the pill; the custom
    // destination has no label node for the `onlyShowSelected` fade to
    // touch, and the runtime syncs must not panic over that.
    let selections = observe_selection(&mut app, bar);
    activate(&mut app, items[0].0);
    finish_selection_animation(&mut app);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("bar state")
            .selected_index,
        0
    );
    assert_eq!(*selections.lock().expect("selection log"), vec![0]);
    assert!(app.world().entity(item).get::<Md3Selected>().is_none());
    assert!(
        !app.world()
            .entity(pill)
            .get::<Md3NavigationIndicator>()
            .expect("pill indicator")
            .selected
    );
    // Custom content is always visible, independent of label behaviour.
    assert_eq!(
        app.world()
            .entity(custom)
            .get::<Node>()
            .expect("custom node")
            .display,
        bevy::ui::Display::Flex
    );

    // Reactivating the custom destination selects it again.
    activate(&mut app, item);
    finish_selection_animation(&mut app);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("bar state")
            .selected_index,
        1
    );
    assert_eq!(*selections.lock().expect("selection log"), vec![0, 1]);
    assert!(app.world().entity(item).get::<Md3Selected>().is_some());
}

#[test]
fn wp13_rail_custom_destination_collapsed_inside_pill() {
    let mut app = test_app_with_keyboard();
    let custom = custom_entity(&mut app, 24.0, 24.0);
    let destinations = vec![
        destination(0, "Home"),
        destination(1, "Library").custom(custom),
        destination(2, "Settings"),
    ];
    // Flutter paints the rail indicator behind the destination's icon
    // widget (`navigation_rail.dart:1059-1097`); the custom entity
    // takes that icon slot.
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations)
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();
    finish_selection_animation(&mut app);

    let items = items_of(&app, rail);
    assert_eq!(items.len(), 3);
    let item = items[1].0;
    assert!(is_descendant_of(&app, custom, item));
    let pill = indicator_of(&app, item).expect("collapsed rail pill");
    assert!(is_descendant_of(&app, custom, pill));
    assert!(!subtree_has_icon(&app, item));
    assert!(label_node(&app, item).is_none());
    assert!(subtree_has_icon(&app, items[0].0));

    activate(&mut app, items[2].0);
    finish_selection_animation(&mut app);
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Md3NavigationState>()
            .expect("rail state")
            .selected_index,
        2
    );
    assert!(app.world().entity(item).get::<Md3Selected>().is_none());

    activate(&mut app, item);
    finish_selection_animation(&mut app);
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Md3NavigationState>()
            .expect("rail state")
            .selected_index,
        1
    );
    assert!(app.world().entity(item).get::<Md3Selected>().is_some());
}

#[test]
fn wp13_rail_custom_destination_expanded_and_without_indicator() {
    // Expanded rail (pill around the icon slot, `Md3NavigationRailIndicator`).
    let mut app = test_app_with_keyboard();
    let custom = custom_entity(&mut app, 24.0, 24.0);
    let destinations = vec![
        destination(0, "Home"),
        destination(1, "Library").custom(custom),
        destination(2, "Settings"),
    ];
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations)
            .expanded(true)
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();
    finish_selection_animation(&mut app);

    let items = items_of(&app, rail);
    let item = items[1].0;
    assert!(is_descendant_of(&app, custom, item));
    assert!(!subtree_has_icon(&app, item));
    assert!(label_node(&app, item).is_none());
    // The expanded pill is the item's only child: no label beside it.
    let pill = subtree(&app, item).iter().copied().find(|entity| {
        app.world()
            .entity(*entity)
            .get::<Md3NavigationRailIndicator>()
            .is_some()
    });
    let pill = pill.expect("expanded rail pill");
    assert!(is_descendant_of(&app, custom, pill));
    assert!(
        app.world()
            .entity(pill)
            .get::<Md3NavigationRailIndicator>()
            .expect("expanded indicator")
            .selected
    );

    activate(&mut app, items[0].0);
    finish_selection_animation(&mut app);
    assert_eq!(
        app.world()
            .entity(rail)
            .get::<Md3NavigationState>()
            .expect("rail state")
            .selected_index,
        0
    );

    // Without an indicator the custom entity sits in a centred wrapper
    // directly under the item (the badge-overlay container).
    let mut app = test_app_with_keyboard();
    let custom = custom_entity(&mut app, 24.0, 24.0);
    let destinations = vec![
        destination(0, "Home"),
        destination(1, "Library").custom(custom),
        destination(2, "Settings"),
    ];
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations)
            .use_indicator(false)
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();
    finish_selection_animation(&mut app);
    let items = items_of(&app, rail);
    let item = items[1].0;
    assert!(is_descendant_of(&app, custom, item));
    assert!(!subtree_has_icon(&app, item));
    assert!(label_node(&app, item).is_none());
    let wrapper = app
        .world()
        .get::<ChildOf>(custom)
        .map(ChildOf::parent)
        .expect("custom wrapper");
    assert_ne!(wrapper, item, "no-indicator custom sits in a wrapper");
    assert!(is_descendant_of(&app, wrapper, item));
    let wrapper_node = app
        .world()
        .entity(wrapper)
        .get::<Node>()
        .expect("wrapper node")
        .clone();
    assert_eq!(wrapper_node.align_items, bevy::ui::AlignItems::Center);
    assert_eq!(
        wrapper_node.justify_content,
        bevy::ui::JustifyContent::Center
    );
}

#[test]
fn wp13_drawer_plain_custom_destination_replaces_icon_slot() {
    let mut app = test_app_with_keyboard();
    let custom = custom_entity(&mut app, 24.0, 24.0);
    let destinations = vec![
        destination(0, "Home"),
        destination(1, "Library").custom(custom).with_badge("3"),
        destination(2, "Settings"),
    ];
    // Flutter's drawer destination paints its `icon` widget and
    // `label` widget in a row (`navigation_drawer.dart:284-320`); the
    // custom entity takes the icon slot and the badge keeps its
    // trailing placement.
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations)
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();
    finish_selection_animation(&mut app);

    let items = items_of(&app, drawer);
    assert_eq!(items.len(), 3);
    let item = items[1].0;
    // Direct child of the drawer item: the row's icon slot.
    assert_eq!(
        app.world().get::<ChildOf>(custom).map(ChildOf::parent),
        Some(item)
    );
    assert!(!subtree_has_icon(&app, item));
    // The badge ("3") is a text node too, so the generic label-node
    // helper would find it; assert on the label *text* instead.
    assert!(!subtree_has_text(&app, item, "Library"));
    assert!(
        subtree_has_text(&app, item, "3"),
        "badge text still renders"
    );
    assert!(label_node(&app, items[0].0).is_some());

    let badge = subtree(&app, item).iter().copied().find(|entity| {
        app.world()
            .entity(*entity)
            .get::<Md3NavigationBadge>()
            .is_some()
    });
    assert!(badge.is_some(), "drawer badge still renders for custom");
    assert!(app.world().entity(item).get::<Md3Selected>().is_some());
    assert!(
        app.world()
            .entity(indicator_of(&app, item).expect("drawer indicator pill"))
            .get::<Md3NavigationIndicator>()
            .expect("drawer indicator")
            .selected
    );

    activate(&mut app, items[2].0);
    finish_selection_animation(&mut app);
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .selected_index,
        2
    );
    assert!(app.world().entity(item).get::<Md3Selected>().is_none());
}

#[test]
fn wp13_drawer_entry_custom_destination_uses_same_slot() {
    let mut app = test_app_with_keyboard();
    let custom = custom_entity(&mut app, 24.0, 24.0);
    let entries = vec![
        Md3DrawerEntry::Destination(destination(0, "Home")),
        Md3DrawerEntry::Destination(destination(1, "Library").custom(custom)),
        Md3DrawerEntry::Divider,
        Md3DrawerEntry::Destination(destination(2, "Settings")),
    ];
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(vec![])
            .entries(entries)
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();
    finish_selection_animation(&mut app);

    let items = items_of(&app, drawer);
    assert_eq!(items.len(), 3);
    let item = items[1].0;
    assert_eq!(
        app.world().get::<ChildOf>(custom).map(ChildOf::parent),
        Some(item),
        "entries-mode custom destination places the entity like the plain path"
    );
    assert!(!subtree_has_icon(&app, item));
    assert!(label_node(&app, item).is_none());

    activate(&mut app, items[2].0);
    finish_selection_animation(&mut app);
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .selected_index,
        2
    );
}

#[test]
fn wp13_disabled_custom_destination_does_not_activate() {
    let mut app = test_app_with_keyboard();
    let custom = custom_entity(&mut app, 36.0, 36.0);
    let destinations = vec![
        destination(0, "Home"),
        destination(1, "Library").custom(custom).disabled(true),
        destination(2, "Settings"),
    ];
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations)
            .selected_index(0)
            .spawn(parent, theme)
    });
    app.update();
    finish_selection_animation(&mut app);

    let items = items_of(&app, bar);
    let item = items[1].0;
    assert!(is_descendant_of(&app, custom, item));
    assert!(!subtree_has_icon(&app, item));
    assert!(label_node(&app, item).is_none());

    // Disabled destinations ignore activation (Flutter
    // `NavigationDestination.enabled`, `navigation_bar.dart:440-444`),
    // custom content included.
    activate(&mut app, item);
    finish_selection_animation(&mut app);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("bar state")
            .selected_index,
        0,
        "disabled custom destination must not select"
    );
}

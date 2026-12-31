//! Regression tests for idle-frame rewrites of navigation indicator pills
//! (issue #52): a resting bar, rail, or drawer must not mark the pill
//! `Node` or `BackgroundColor` changed on frames where nothing moved.

use super::common::{activate, children_of, spawn_ui, test_app_with_keyboard, tick};
use super::{destinations, items_of};

use bevy::app::{App, Last};
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, Val};
use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationDrawer, Md3NavigationIndicator, Md3NavigationRail,
    Md3NavigationRailIndicator, Md3NavigationState,
};
use bevy_ui_material::foundations::theme::Md3Theme;
use std::time::Duration;

/// Entities whose `Node` / `BackgroundColor` changed during the last frame.
#[derive(Resource, Default)]
struct ChangedPillLog {
    nodes: Vec<Entity>,
    backgrounds: Vec<Entity>,
}

fn record_changed(
    nodes: Query<Entity, Changed<Node>>,
    backgrounds: Query<Entity, Changed<BackgroundColor>>,
    mut log: ResMut<ChangedPillLog>,
) {
    log.nodes = nodes.iter().collect();
    log.backgrounds = backgrounds.iter().collect();
}

fn install_probe(app: &mut App) {
    app.init_resource::<ChangedPillLog>();
    app.add_systems(Last, record_changed);
}

/// Counts probe hits restricted to `pills` from the most recent frame.
fn changed_pill_counts(app: &App, pills: &[Entity]) -> (usize, usize) {
    let log = app.world().resource::<ChangedPillLog>();
    let nodes = pills.iter().filter(|pill| log.nodes.contains(pill)).count();
    let backgrounds = pills
        .iter()
        .filter(|pill| log.backgrounds.contains(pill))
        .count();
    (nodes, backgrounds)
}

/// Returns the indicator pill owned by `item` (drawer pills sit behind a
/// clip wrapper, hence the grandchild search).
fn pill_of(app: &App, item: Entity) -> Entity {
    let world = app.world();
    if world.get::<Md3NavigationIndicator>(item).is_some()
        || world.get::<Md3NavigationRailIndicator>(item).is_some()
    {
        return item;
    }
    for child in children_of(app, item) {
        if world.get::<Md3NavigationIndicator>(child).is_some()
            || world.get::<Md3NavigationRailIndicator>(child).is_some()
        {
            return child;
        }
        if let Some(grandchild) = children_of(app, child).into_iter().find(|grandchild| {
            world.get::<Md3NavigationIndicator>(*grandchild).is_some()
                || world
                    .get::<Md3NavigationRailIndicator>(*grandchild)
                    .is_some()
        }) {
            return grandchild;
        }
    }
    panic!("indicator pill for item");
}

fn pills_of(app: &App, owner: Entity) -> Vec<Entity> {
    items_of(app, owner)
        .into_iter()
        .map(|(item, _)| pill_of(app, item))
        .collect()
}

fn background_of(app: &App, pill: Entity) -> Color {
    app.world()
        .get::<BackgroundColor>(pill)
        .expect("pill background")
        .0
}

fn width_px(app: &App, pill: Entity) -> f32 {
    match app.world().get::<Node>(pill).expect("pill node").width {
        Val::Px(width) => width,
        other => panic!("pill width should be px, got {other:?}"),
    }
}

/// Runs long enough for every destination, expansion, and drawer settle.
fn settle_all(app: &mut App) {
    for _ in 0..12 {
        tick(app, Duration::from_millis(100));
    }
}

fn assert_idle(app: &App, pills: &[Entity], context: &str) {
    let (nodes, backgrounds) = changed_pill_counts(app, pills);
    assert_eq!(
        (nodes, backgrounds),
        (0, 0),
        "{context}: resting pills must not be rewritten \
         (Changed<Node>={nodes}, Changed<BackgroundColor>={backgrounds})"
    );
}

#[test]
fn resting_bar_rail_and_drawer_pills_are_not_rewritten_on_idle_frames() {
    let mut app = test_app_with_keyboard();
    install_probe(&mut app);
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    let mut bar_dests = destinations(4);
    bar_dests[2] = bar_dests[2].clone().disabled(true);
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(bar_dests)
            .selected_index(1)
            .spawn(parent, theme)
    });
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3)).spawn(parent, theme)
    });
    let extended_rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .expanded(true)
            .selected_index(1)
            .spawn(parent, theme)
    });
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3)).spawn(parent, theme)
    });

    settle_all(&mut app);

    let bar_pills = pills_of(&app, bar);
    let rail_pills = pills_of(&app, rail);
    let extended_pills = pills_of(&app, extended_rail);
    let drawer_pills = pills_of(&app, drawer);
    assert_eq!(bar_pills.len(), 4, "bar pills");
    assert_eq!(rail_pills.len(), 3, "collapsed rail pills");
    assert_eq!(extended_pills.len(), 3, "extended rail pills");
    assert_eq!(drawer_pills.len(), 3, "drawer pills");

    // Settled values the idle frames must preserve untouched.
    assert_eq!(
        background_of(&app, bar_pills[1]),
        scheme.secondary_container
    );
    assert_eq!(width_px(&app, bar_pills[1]), 64.0);
    assert_eq!(background_of(&app, bar_pills[0]), Color::NONE);
    assert_eq!(
        background_of(&app, bar_pills[2]),
        Color::NONE,
        "disabled bar pill"
    );
    assert_eq!(
        background_of(&app, rail_pills[0]),
        scheme.secondary_container
    );
    assert_eq!(width_px(&app, rail_pills[0]), 56.0);
    assert_eq!(
        background_of(&app, extended_pills[1]),
        scheme.secondary_container
    );
    assert_eq!(width_px(&app, extended_pills[1]), 56.0);
    assert_eq!(
        background_of(&app, drawer_pills[0]),
        scheme.secondary_container
    );

    let mut all_pills = bar_pills.clone();
    all_pills.extend(rail_pills.iter().copied());
    all_pills.extend(extended_pills.iter().copied());
    all_pills.extend(drawer_pills.iter().copied());

    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(16));
        assert_idle(&app, &all_pills, "idle frame after settling");
    }
    // Values survive the idle frames unchanged.
    assert_eq!(
        background_of(&app, bar_pills[1]),
        scheme.secondary_container
    );
    assert_eq!(width_px(&app, bar_pills[1]), 64.0);
}

#[test]
fn bar_pill_repaints_arrive_for_selection_animation_and_theme_changes() {
    let mut app = test_app_with_keyboard();
    install_probe(&mut app);
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    settle_all(&mut app);
    let pills = pills_of(&app, bar);
    tick(&mut app, Duration::from_millis(16));
    assert_idle(&app, &pills, "settled bar before selection");

    // Selection: one 100 ms step must already paint the in-flight pill
    // (narrower than the resting 64 dp) in that same frame.
    let items = items_of(&app, bar);
    activate(&mut app, items[2].0);
    tick(&mut app, Duration::from_millis(100));
    let incoming_width = width_px(&app, pills[2]);
    assert!(
        incoming_width > 0.0 && incoming_width < 64.0,
        "incoming pill is mid-scale after one step, got {incoming_width}"
    );
    let (nodes, backgrounds) = changed_pill_counts(&app, &pills);
    assert!(
        nodes >= 1 && backgrounds >= 1,
        "animation progress must rewrite pills in the frame it advances \
         (Changed<Node>={nodes}, Changed<BackgroundColor>={backgrounds})"
    );

    settle_all(&mut app);
    assert_eq!(background_of(&app, pills[2]), scheme.secondary_container);
    assert_eq!(width_px(&app, pills[2]), 64.0);
    assert_eq!(background_of(&app, pills[0]), Color::NONE);

    // Theme: an override of the indicator role repaints the settled pill
    // in the same frame, and only that pill's background.
    let custom = Color::srgb(0.05, 0.35, 0.65);
    assert_ne!(custom, scheme.secondary_container);
    let theme = app
        .world()
        .resource::<Md3Theme>()
        .clone()
        .with_color_override(SemanticToken::SecondaryContainer, custom);
    app.insert_resource(theme);
    app.update();
    assert_eq!(
        background_of(&app, pills[2]),
        custom,
        "theme change reaches the settled pill in the same frame"
    );
    assert_eq!(background_of(&app, pills[0]), Color::NONE);
    let (nodes, backgrounds) = changed_pill_counts(&app, &pills);
    assert_eq!(
        backgrounds, 1,
        "only the selected pill background changes on a theme override \
         (Changed<Node>={nodes})"
    );

    tick(&mut app, Duration::from_millis(16));
    assert_idle(&app, &pills, "idle frame after theme change");
    assert_eq!(background_of(&app, pills[2]), custom);
}

#[test]
fn rail_expansion_and_drawer_selection_still_repaint_then_rest() {
    let mut app = test_app_with_keyboard();
    install_probe(&mut app);
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    let mut rail_dests = destinations(3);
    rail_dests[1] = rail_dests[1].clone().disabled(true);
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(rail_dests).spawn(parent, theme)
    });
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3)).spawn(parent, theme)
    });
    settle_all(&mut app);

    let rail_pills = pills_of(&app, rail);
    let drawer_pills = pills_of(&app, drawer);
    tick(&mut app, Duration::from_millis(16));
    assert_idle(&app, &rail_pills, "settled collapsed rail");
    assert_idle(&app, &drawer_pills, "settled drawer");

    // Activating the disabled rail destination changes nothing.
    let rail_items = items_of(&app, rail);
    activate(&mut app, rail_items[1].0);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        app.world()
            .get::<Md3NavigationState>(rail)
            .expect("rail state")
            .selected_index,
        0,
        "disabled destination cannot be selected"
    );
    assert_eq!(background_of(&app, rail_pills[1]), Color::NONE);

    // Runtime expansion: pills keep their settled paint and then rest.
    app.world_mut()
        .get_mut::<Md3NavigationState>(rail)
        .expect("rail state")
        .set_rail_expanded(true);
    for _ in 0..4 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        background_of(&app, rail_pills[0]),
        scheme.secondary_container,
        "expanded rail keeps the selected pill paint"
    );
    tick(&mut app, Duration::from_millis(16));
    assert_idle(&app, &rail_pills, "idle frame after rail expansion");

    // Drawer selection moves the active pill background, then rests.
    let drawer_items = items_of(&app, drawer);
    activate(&mut app, drawer_items[2].0);
    settle_all(&mut app);
    assert_eq!(
        background_of(&app, drawer_pills[2]),
        scheme.secondary_container
    );
    assert_eq!(background_of(&app, drawer_pills[0]), Color::NONE);
    tick(&mut app, Duration::from_millis(16));
    assert_idle(&app, &drawer_pills, "idle frame after drawer selection");
}

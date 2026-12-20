use super::common::{
    activate, current_theme, destinations, navigation_items, root, spawn_ui, tab_items, test_app,
};

use super::observe_selection;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use std::sync::{Arc, Mutex};

use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationIndicator, Md3NavigationState, Md3Tabs, Md3TabsState,
};
use bevy_ui_material::components::selection::{Md3Slider, Md3SliderState};

use bevy_ui_material::core::events::Md3SliderChanged;

/// Records `(value, range_end, committed)` tuples for slider events.
type SliderEventLog = Arc<Mutex<Vec<(f32, Option<f32>, bool)>>>;

/// Observes `Md3SliderChanged` and records value, range end, and commit flag.
fn observe_slider(app: &mut App, entity: Entity) -> SliderEventLog {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3SliderChanged>| {
            sink.lock()
                .expect("slider log")
                .push((event.value, event.range_end, event.committed));
        });
    events
}

/// Returns the number of indicators currently flagged as selected.
fn selected_indicator_count(app: &mut App) -> usize {
    let world = app.world_mut();
    let mut query = world.query::<&Md3NavigationIndicator>();
    query
        .iter(world)
        .filter(|indicator| indicator.selected)
        .count()
}

#[test]
fn navigation_bar_clicks_switch_destinations() {
    let mut app = test_app();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(4))
            .selected_index(1)
            .spawn(parent, theme)
    });
    app.update();

    assert_eq!(selected_indicator_count(&mut app), 1);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("navigation state")
            .selected_index,
        1
    );

    let selections = observe_selection(&mut app, bar);
    let items = navigation_items(&mut app);
    assert_eq!(items.len(), 4);

    activate(&mut app, items[2].0);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("navigation state")
            .selected_index,
        2
    );

    activate(&mut app, items[3].0);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("navigation state")
            .selected_index,
        3
    );
    assert_eq!(*selections.lock().expect("selection log"), vec![2, 3]);

    // Re-activating the active destination does not re-emit.
    activate(&mut app, items[3].0);
    assert_eq!(selections.lock().expect("selection log").len(), 2);
}

#[test]
fn tabs_click_switch_and_skip_the_active_tab() {
    let mut app = test_app();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
    });
    app.update();

    assert_eq!(selected_indicator_count(&mut app), 1);
    assert_eq!(
        app.world()
            .entity(tabs)
            .get::<Md3TabsState>()
            .expect("tabs state")
            .selected_index,
        0
    );

    let selections = observe_selection(&mut app, tabs);
    let items = tab_items(&mut app);
    assert_eq!(items.len(), 3);

    activate(&mut app, items[1].0);
    activate(&mut app, items[2].0);
    let state = *app
        .world()
        .entity(tabs)
        .get::<Md3TabsState>()
        .expect("tabs state");
    assert_eq!(state.selected_index, 2);
    assert_eq!(*selections.lock().expect("selection log"), vec![1, 2]);

    // Clicking the already active tab is a no-op.
    activate(&mut app, items[2].0);
    assert_eq!(selections.lock().expect("selection log").len(), 2);
}

#[test]
fn slider_clamps_snaps_and_emits_value_changes() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .steps(Some(5))
            .value(0.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let events = observe_slider(&mut app, slider);

    let first = {
        let mut state = app
            .world_mut()
            .get_mut::<Md3SliderState>(slider)
            .expect("slider state");
        assert_eq!(state.stops().len(), 6);
        assert_eq!(state.set_value(37.0), 40.0);
        (*state).changed_event(slider, false)
    };
    app.world_mut().trigger(first);

    let second = {
        let mut state = app
            .world_mut()
            .get_mut::<Md3SliderState>(slider)
            .expect("slider state");
        assert_eq!(state.set_value(140.0), 100.0);
        (*state).changed_event(slider, true)
    };
    app.world_mut().trigger(second);

    let third = {
        let mut state = app
            .world_mut()
            .get_mut::<Md3SliderState>(slider)
            .expect("slider state");
        assert_eq!(state.set_value(-25.0), 0.0);
        (*state).changed_event(slider, true)
    };
    app.world_mut().trigger(third);
    app.update();

    assert_eq!(
        *events.lock().expect("slider log"),
        vec![(40.0, None, false), (100.0, None, true), (0.0, None, true),]
    );
    assert_eq!(
        app.world()
            .entity(slider)
            .get::<Md3SliderState>()
            .expect("slider state")
            .value,
        0.0
    );
}

use super::common::{observe_activate, press_key_chord, spawn_ui, test_app_with_keyboard};

use super::{
    destinations, finish_drawer_settle, focus, items_of, navigation_items, observe_dismissed,
    observe_selection,
};

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::app::App;

use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::keyboard::KeyCode;

use bevy::input_focus::InputFocus;

use bevy::prelude::Node;

use bevy::ui::{Display, Val};

use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationDrawer, Md3NavigationDrawerVariant, Md3NavigationState,
};

use bevy_ui_material::core::a11y::{
    Md3FocusRing, Md3FocusTraversal, Md3KeyboardActivated, Md3KeyboardDismissed,
};

use bevy_ui_material::core::events::DismissReason;

use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};

/// Observes and counts `Md3KeyboardActivated` events on one entity.
fn observe_keyboard_activated(app: &mut App, entity: Entity) -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&count);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |_: On<Md3KeyboardActivated>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    count
}

/// Observes and counts `Md3KeyboardDismissed` events on one entity.
fn observe_keyboard_dismissed(app: &mut App, entity: Entity) -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&count);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |_: On<Md3KeyboardDismissed>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    count
}

#[test]
fn keyboard_traversal_moves_focus_with_tab_shift_tab_arrows_and_rtl() {
    let mut app = test_app_with_keyboard();
    let a = app.world_mut().spawn(Md3FocusRing::new()).id();
    let b = app.world_mut().spawn(Md3FocusRing::new()).id();
    let c = app.world_mut().spawn(Md3FocusRing::new()).id();
    app.insert_resource(Md3FocusTraversal::with_order(vec![a, b, c]));
    app.update();

    // `Md3FocusTraversal::step` wraps in both directions and starts at the
    // first/last entry when nothing is focused (`src/core/a11y.rs:828-853`).
    assert_eq!(app.world().resource::<InputFocus>().get(), None);
    press_key_chord(&mut app, KeyCode::Tab, false);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(a));
    press_key_chord(&mut app, KeyCode::Tab, false);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(b));
    press_key_chord(&mut app, KeyCode::Tab, false);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(c));
    press_key_chord(&mut app, KeyCode::Tab, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(a),
        "Tab wraps from the last to the first entry"
    );

    // Shift+Tab resolves to `FocusPrevious` (`src/core/a11y.rs:727-734`) and
    // wraps backwards.
    press_key_chord(&mut app, KeyCode::Tab, true);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(c));
    press_key_chord(&mut app, KeyCode::Tab, true);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(b));

    // Arrow keys move within the group with the same order
    // (`src/core/a11y.rs:735-750`, `:903-916`).
    press_key_chord(&mut app, KeyCode::ArrowDown, false);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(c));
    press_key_chord(&mut app, KeyCode::ArrowDown, false);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(a));
    press_key_chord(&mut app, KeyCode::ArrowRight, false);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(b));
    press_key_chord(&mut app, KeyCode::ArrowLeft, false);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(a));
    press_key_chord(&mut app, KeyCode::ArrowUp, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(c),
        "ArrowUp moves backwards and wraps"
    );

    // Group navigation can be disabled independently of Tab traversal
    // (`src/core/a11y.rs:904-915`, `:856-864`).
    app.world_mut()
        .resource_mut::<Md3FocusTraversal>()
        .set_group_navigation(false);
    press_key_chord(&mut app, KeyCode::ArrowRight, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(c),
        "arrows are ignored when group navigation is off"
    );
    press_key_chord(&mut app, KeyCode::Tab, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(a),
        "Tab still traverses"
    );

    // Horizontal arrows follow the writing direction: in RTL `ArrowRight`
    // moves backwards and `ArrowLeft` forwards (`src/core/a11y.rs:720-750`).
    app.world_mut()
        .resource_mut::<Md3FocusTraversal>()
        .set_group_navigation(true);
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    app.update();
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(a));
    press_key_chord(&mut app, KeyCode::ArrowRight, false);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(c));
    press_key_chord(&mut app, KeyCode::ArrowLeft, false);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(a));

    // The focus ring mirrors `InputFocus` and paints the M3 outline
    // (3 dp stroke, 2 dp offset; `src/core/a11y.rs:48-52`, `:635-698`).
    app.update();
    let ring = *app
        .world()
        .entity(a)
        .get::<Md3FocusRing>()
        .expect("focus ring");
    assert!(ring.visible);
    assert_eq!(ring.width_dp, 3.0);
    assert_eq!(ring.offset_dp, 2.0);
    let outline = *app
        .world()
        .entity(a)
        .get::<bevy::ui::Outline>()
        .expect("painted outline");
    assert_eq!(outline.width, Val::Px(3.0));
    assert_eq!(outline.offset, Val::Px(2.0));
}

#[test]
fn keyboard_traversal_activates_navigation_and_escape_dismisses_overlays() {
    let mut app = test_app_with_keyboard();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    let items = navigation_items(&mut app);
    let item = items[2].0;
    app.insert_resource(Md3FocusTraversal::with_order(vec![item]));
    focus(&mut app, item);
    app.update();

    let keyboard_activations = observe_keyboard_activated(&mut app, item);
    let keyboard_dismissals = observe_keyboard_dismissed(&mut app, item);
    let activations = observe_activate(&mut app, item);
    let selections = observe_selection(&mut app, bar);

    // `Enter`/`Space` trigger `Md3KeyboardActivated` on the focused entity
    // and mirror it into the native `Activate` contract
    // (`src/core/a11y.rs`). The navigation selection observer therefore runs
    // exactly like it does for a pointer click.
    press_key_chord(&mut app, KeyCode::Enter, false);
    assert_eq!(keyboard_activations.load(Ordering::SeqCst), 1);
    assert_eq!(activations.load(Ordering::SeqCst), 1);
    assert_eq!(*selections.lock().expect("selection log"), vec![2]);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Md3NavigationState>()
            .expect("navigation state")
            .selected_index,
        2
    );

    press_key_chord(&mut app, KeyCode::Space, false);
    assert_eq!(keyboard_activations.load(Ordering::SeqCst), 2);
    assert_eq!(activations.load(Ordering::SeqCst), 2);

    // `Escape` emits `Md3KeyboardDismissed` (`src/core/a11y.rs`) and the
    // owning drawer consumes it as `DismissReason::Escape`.
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .spawn(parent, theme)
    });
    app.update();
    // Md-nav WP-3 (NAV-06): items nest below the scroll wrapper;
    // `items_of` searches the subtree below the drawer.
    let drawer_item = items_of(&app, drawer)[0].0;
    focus(&mut app, drawer_item);
    app.update();
    let drawer_dismissals = observe_keyboard_dismissed(&mut app, drawer_item);
    let dismissals = observe_dismissed(&mut app, drawer);
    press_key_chord(&mut app, KeyCode::Escape, false);
    assert_eq!(drawer_dismissals.load(Ordering::SeqCst), 1);
    assert!(
        !app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open,
        "Escape closes the drawer"
    );
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::Escape]
    );
    // The surface sync system keeps the panel mounted while the close
    // settle runs, then hides it at progress zero.
    app.update();
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("closing drawer node")
            .display,
        Display::Flex,
        "the dismissed drawer stays mounted during its close settle"
    );
    finish_drawer_settle(&mut app);
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("dismissed drawer node")
            .display,
        Display::None
    );

    // `Escape` on a bar destination is inert: there is no overlay to close and
    // no dismissal event.
    focus(&mut app, item);
    app.update();
    press_key_chord(&mut app, KeyCode::Escape, false);
    assert_eq!(
        keyboard_dismissals.load(Ordering::SeqCst),
        1,
        "the traversal still emits the semantic dismissal on a bar item"
    );
    assert_eq!(
        dismissals.lock().expect("dismiss log").len(),
        1,
        "the closed drawer does not emit a second dismissal"
    );

    // With no focus, the traversal emits nothing (`src/core/a11y.rs:917-925`).
    app.world_mut().resource_mut::<InputFocus>().clear();
    let before = keyboard_activations.load(Ordering::SeqCst);
    press_key_chord(&mut app, KeyCode::Enter, false);
    assert_eq!(keyboard_activations.load(Ordering::SeqCst), before);
}

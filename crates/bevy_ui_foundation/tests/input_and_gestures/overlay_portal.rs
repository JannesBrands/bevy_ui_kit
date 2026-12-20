//! Overlay portal tests, split from `input_and_gestures`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use bevy::color::{Alpha as _, Color};
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Vec2;
use bevy::picking::pointer::PointerButton;
use bevy::ui::{
    BackgroundColor, BorderRadius, BoxShadow, Display, Node, PositionType, ShadowStyle,
    UiGlobalTransform, Val,
};
use bevy::ui_widgets::popover::{Popover, PopoverPlugin};
use bevy_ui_foundation::OverlayPortal;
use bevy_ui_foundation::input::{
    DISMISS_INTENT, FormGroupState, OverlayAnchorPlacement, OverlayOpenPosition,
    OverlayPortalController, PopInvoked, PopScope, request_pop, request_pop_with_result,
};
use bevy_ui_foundation::prelude::*;
use std::sync::Arc;
use std::sync::Mutex;

use super::common::{gesture_test_app, test_app};
use super::{bump, click_event, count, counter, set_computed_size};

#[test]
fn overlay_portal_dismisses_on_escape() {
    let mut app = test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let portal = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    assert_eq!(
        app.world().entity(portal).get::<Node>().unwrap().display,
        Display::Flex
    );

    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    app.update();

    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    );
    assert_eq!(
        app.world().entity(portal).get::<Node>().unwrap().display,
        Display::None
    );
}

#[test]
fn overlay_portal_can_opt_out_of_escape_dismissal() {
    let mut app = test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let portal = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new()
            .dismiss_on_escape(false)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    app.update();

    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    );
    assert_eq!(
        app.world().entity(portal).get::<Node>().unwrap().display,
        Display::Flex
    );
}

#[test]
fn escape_handled_or_shortcut_consumed_does_not_dismiss_portal() {
    // WP-10/FOK-03 double-handling guard: an `Escape` a focused
    // `FocusKeyHandler` handled (or a consuming shortcut already
    // owned) this frame must not also dismiss the portal through
    // `handle_overlay_escape_system` — one key, one owner. Only when
    // neither predecessor takes the key does dismissal happen (the
    // plain path is covered by `overlay_portal_dismisses_on_escape`).
    let mut app = test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let portal = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    let shortcut_hits = counter();
    let shortcut_counter = Arc::clone(&shortcut_hits);
    let handler_result = Arc::new(Mutex::new(KeyEventResult::Handled));
    let result_sink = Arc::clone(&handler_result);
    let (root, leaf) = {
        let mut commands = app.world_mut().commands();
        let root = Shortcuts::with_defaults()
            .action(DISMISS_INTENT, move |_, _| bump(&shortcut_counter))
            .spawn_into(&mut commands, None);
        let leaf = commands.spawn(ChildOf(root)).id();
        commands
            .entity(leaf)
            .insert(FocusKeyHandler::new(move |_, event| {
                if event.key_code == KeyCode::Escape {
                    *result_sink.lock().unwrap()
                } else {
                    KeyEventResult::Ignored
                }
            }));
        app.world_mut().flush();
        (root, leaf)
    };
    let _ = root;
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(leaf, FocusCause::Navigated);

    let press_escape = |app: &mut bevy::app::App| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(KeyCode::Escape);
        keyboard.clear_just_pressed(KeyCode::Escape);
    };

    // Handler owns the key: neither the shortcut nor the portal sees it.
    press_escape(&mut app);
    assert_eq!(count(&shortcut_hits), 0, "Handled stops shortcut dispatch");
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .unwrap()
            .open,
        "Handled Escape does not dismiss the portal"
    );

    // Handler ignores, the dismiss shortcut consumes the key: the
    // portal dismissal must not double-handle it.
    *handler_result.lock().unwrap() = KeyEventResult::Ignored;
    press_escape(&mut app);
    assert_eq!(count(&shortcut_hits), 1, "the consuming shortcut ran");
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .unwrap()
            .open,
        "shortcut-consumed Escape does not also dismiss the portal"
    );
}

#[test]
fn positioned_overlay_portal_follows_its_anchor() {
    let mut app = gesture_test_app();

    let (parent, anchor, portal) = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn((Node::default(), UiGlobalTransform::from_xy(400.0, 300.0)))
            .id();
        let anchor = commands
            .spawn((Node::default(), UiGlobalTransform::from_xy(100.0, 100.0)))
            .id();
        let portal = OverlayPortalBuilder::new()
            .anchor(anchor)
            .anchor_placement(OverlayAnchorPlacement::below_start())
            .spawn_into(&mut commands, Some(parent));
        app.world_mut().flush();
        (parent, anchor, portal)
    };

    set_computed_size(&mut app, parent, Vec2::new(800.0, 600.0));
    set_computed_size(&mut app, anchor, Vec2::new(40.0, 20.0));
    set_computed_size(&mut app, portal, Vec2::new(60.0, 30.0));

    app.update();

    let node = app.world().entity(portal).get::<Node>().unwrap();
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.left, Val::Px(80.0));
    assert_eq!(node.top, Val::Px(110.0));

    // The portal's parent is not its anchor, so no Bevy Popover is spawned:
    // foundation positioning owns this shape (see the module docs in
    // `input/portal.rs`).
    assert!(
        app.world().entity(portal).get::<Popover>().is_none(),
        "parented-away anchored portals keep foundation positioning"
    );

    // Without an explicit placement, authored offsets stay untouched.
    let unplaced = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new()
            .anchor(anchor)
            .spawn_into(&mut commands, Some(parent));
        app.world_mut().flush();
        set_computed_size(&mut app, entity, Vec2::new(60.0, 30.0));
        entity
    };
    app.update();
    let node = app.world().entity(unplaced).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Auto);
    assert_eq!(node.top, Val::Auto);
}

#[test]
fn foundation_plugin_registration_is_idempotent_with_popover() {
    let mut app = test_app();
    assert!(app.is_plugin_added::<PopoverPlugin>());
    app.add_plugins(UiFoundationPlugin);
    assert!(app.is_plugin_added::<PopoverPlugin>());
}

#[test]
fn overlay_portal_builder_carries_menu_panel_style_and_shadow() {
    // Flutter's stock `MenuAnchor` panel (`_MenuDefaultsM3`): vertical-only
    // 8 dp padding, 4 dp corner radius, no border, `surfaceContainer` fill,
    // and a 3 dp elevation shadow. The generic portal builder owns the
    // shadow slot; the menu tokens are authored through the shared
    // `Styled` surface.
    let mut app = test_app();

    let (anchor, portal) = {
        let mut commands = app.world_mut().commands();
        let anchor = commands.spawn(Node::default()).id();
        let shadow = BoxShadow(vec![ShadowStyle {
            color: Color::BLACK.with_alpha(0.24),
            x_offset: Val::Px(0.0),
            y_offset: Val::Px(1.5),
            spread_radius: Val::Px(10.0),
            blur_radius: Val::Px(4.0),
        }]);
        let portal = OverlayPortalBuilder::new()
            .open(false)
            .anchor(anchor)
            .anchor_below()
            .padding_xy(0.0, 8.0)
            .rounded(4.0)
            .bg(Color::srgb(0.9, 0.9, 0.85))
            .box_shadow(shadow)
            .child(
                // `MenuItemButton` row at compact density: 56x40 dp minimum,
                // 8 dp horizontal padding.
                Container::new()
                    .min_size_px(56.0, 40.0)
                    .padding_xy(8.0, 0.0)
                    .child(UiText::new("Anchor · below start")),
            )
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        (anchor, portal)
    };

    let entity = app.world().entity(portal);
    let node = entity.get::<Node>().unwrap();
    assert_eq!(node.display, Display::None);
    assert_eq!(node.padding.left, Val::Px(0.0));
    assert_eq!(node.padding.right, Val::Px(0.0));
    assert_eq!(node.padding.top, Val::Px(8.0));
    assert_eq!(node.padding.bottom, Val::Px(8.0));
    assert_eq!(node.border_radius, BorderRadius::all(Val::Px(4.0)));
    assert_eq!(node.border.left, Val::Px(0.0));
    assert_eq!(
        entity.get::<BackgroundColor>().unwrap().0,
        Color::srgb(0.9, 0.9, 0.85)
    );

    let shadow = entity.get::<BoxShadow>().unwrap();
    assert_eq!(shadow.0.len(), 1);
    assert_eq!(shadow.0[0].y_offset, Val::Px(1.5));
    assert_eq!(shadow.0[0].spread_radius, Val::Px(10.0));
    assert_eq!(shadow.0[0].blur_radius, Val::Px(4.0));

    let portal_state = entity.get::<OverlayPortal>().unwrap();
    assert_eq!(portal_state.anchor, Some(anchor));
    assert_eq!(
        portal_state.anchor_placement,
        Some(OverlayAnchorPlacement::below_start())
    );
    assert!(!portal_state.open);

    let item = entity
        .get::<bevy::ecs::hierarchy::Children>()
        .unwrap()
        .iter()
        .next()
        .copied()
        .unwrap();
    let item_node = app.world().entity(item).get::<Node>().unwrap();
    assert_eq!(item_node.min_width, Val::Px(56.0));
    assert_eq!(item_node.min_height, Val::Px(40.0));
    assert_eq!(item_node.padding.left, Val::Px(8.0));
    assert_eq!(item_node.padding.right, Val::Px(8.0));
    assert_eq!(item_node.padding.top, Val::Px(0.0));

    // Without `.box_shadow(...)` the spawned portal carries no shadow.
    let plain = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert!(app.world().entity(plain).get::<BoxShadow>().is_none());
}

#[test]
fn overlay_portal_shows_at_an_explicit_position() {
    let mut app = gesture_test_app();

    let (parent, portal) = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn((Node::default(), UiGlobalTransform::from_xy(400.0, 300.0)))
            .id();
        let portal = OverlayPortalBuilder::new()
            .open(false)
            .spawn_into(&mut commands, Some(parent));
        app.world_mut().flush();
        (parent, portal)
    };
    set_computed_size(&mut app, parent, Vec2::new(800.0, 600.0));
    set_computed_size(&mut app, portal, Vec2::new(60.0, 30.0));
    app.update();

    // MenuController.open(position: ...) overrides anchor placement.
    {
        let mut query = app
            .world_mut()
            .query::<(&mut OverlayPortal, &mut OverlayOpenPosition)>();
        let (mut portal_state, mut position) = query.get_mut(app.world_mut(), portal).unwrap();
        OverlayPortalController::new(&mut portal_state, &mut position)
            .show_at(Vec2::new(123.0, 45.0));
    }
    app.update();
    let node = app.world().entity(portal).get::<Node>().unwrap();
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.left, Val::Px(123.0));
    assert_eq!(node.top, Val::Px(45.0));

    // hide() clears the explicit position.
    {
        let mut query = app
            .world_mut()
            .query::<(&mut OverlayPortal, &mut OverlayOpenPosition)>();
        let (mut portal_state, mut position) = query.get_mut(app.world_mut(), portal).unwrap();
        let mut controller = OverlayPortalController::new(&mut portal_state, &mut position);
        controller.hide();
        assert!(!controller.is_showing());
    }
    assert_eq!(
        app.world()
            .entity(portal)
            .get::<OverlayOpenPosition>()
            .unwrap()
            .0,
        None
    );
}

// ── PopScope / modal veto ──────────────────────────────────────────────────

#[test]
fn pop_scope_vetoes_escape_and_scrim_until_can_pop() {
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let portal = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new()
            .can_pop(false)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let vetoed = counter();
    {
        let counter = Arc::clone(&vetoed);
        app.world_mut()
            .entity_mut(portal)
            .observe(move |_: On<PopInvoked>| bump(&counter));
    }

    // Escape is vetoed.
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    app.update();
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    );
    assert_eq!(count(&vetoed), 1);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::Escape);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear_just_pressed(KeyCode::Escape);

    // The scrim is vetoed too.
    app.world_mut()
        .trigger(click_event(portal, PointerButton::Primary, 1));
    app.update();
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    );
    assert_eq!(count(&vetoed), 2);

    // Once canPop allows it, both paths close the portal.
    app.world_mut()
        .entity_mut(portal)
        .get_mut::<PopScope>()
        .unwrap()
        .can_pop = true;

    let popped = counter();
    {
        let counter = Arc::clone(&popped);
        app.world_mut()
            .entity_mut(portal)
            .observe(move |event: On<PopInvoked>| {
                if event.did_pop {
                    bump(&counter);
                }
            });
    }

    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    app.update();
    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    );
    assert_eq!(count(&popped), 1);

    // Programmatic pop requests route through the same guard.
    app.world_mut()
        .entity_mut(portal)
        .get_mut::<OverlayPortal>()
        .unwrap()
        .open = true;
    {
        let mut commands = app.world_mut().commands();
        request_pop(&mut commands, portal);
    }
    app.world_mut().flush();
    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    );
}

#[test]
fn form_pop_scope_and_result_flow_through_pop_invoked() {
    let mut app = gesture_test_app();

    let portal = {
        let mut commands = app.world_mut().commands();
        let entity = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .entity_mut(portal)
        .insert(FormGroupState::new(Vec::new()).with_can_pop(false));

    let observed = Arc::new(Mutex::new(Vec::<(bool, Option<String>)>::new()));
    {
        let observed = Arc::clone(&observed);
        app.world_mut()
            .entity_mut(portal)
            .observe(move |event: On<PopInvoked>| {
                let result = event
                    .result
                    .as_ref()
                    .and_then(|result| result.downcast_ref::<String>())
                    .cloned();
                observed.lock().unwrap().push((event.did_pop, result));
            });
    }

    {
        let mut commands = app.world_mut().commands();
        request_pop_with_result(&mut commands, portal, "unsaved".to_string());
    }
    app.world_mut().flush();
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .unwrap()
            .open,
        "the form can veto the pop as a unit"
    );
    assert_eq!(
        *observed.lock().unwrap(),
        vec![(false, Some("unsaved".to_string()))]
    );

    app.world_mut()
        .entity_mut(portal)
        .get_mut::<FormGroupState>()
        .unwrap()
        .pop_scope
        .can_pop = true;
    {
        let mut commands = app.world_mut().commands();
        request_pop_with_result(&mut commands, portal, "done".to_string());
    }
    app.world_mut().flush();
    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .unwrap()
            .open
    );
    assert_eq!(
        *observed.lock().unwrap(),
        vec![
            (false, Some("unsaved".to_string())),
            (true, Some("done".to_string()))
        ]
    );
}

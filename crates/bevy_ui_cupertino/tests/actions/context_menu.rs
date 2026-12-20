//! Context menu tests, split from `actions`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use std::time::Duration;

use accesskit::Role;
use bevy::app::App;
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input::{ButtonInput, ButtonState};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::{Children, Val, Vec2};
use bevy::text::{FontWeight, TextFont};
use bevy::ui::{
    BackgroundColor, BorderRadius, BoxShadow, Display, InteractionDisabled, Node, PositionType,
    UiTransform,
};
use bevy_a11y::AccessibilityNode;

use bevy_ui_cupertino::components::actions::{
    CUPERTINO_CONTEXT_MENU_ACTION_HEIGHT_DP, CUPERTINO_CONTEXT_MENU_ANIMATION_OPENS_AT,
    CUPERTINO_CONTEXT_MENU_BARRIER_RGB, CUPERTINO_CONTEXT_MENU_POPUP_SECS,
    CUPERTINO_CONTEXT_MENU_PRESSED_COLOR, CUPERTINO_CONTEXT_MENU_PREVIEW_SECS,
    CUPERTINO_CONTEXT_MENU_SCRIM_OPACITY, CUPERTINO_CONTEXT_MENU_TOTAL_SECS,
    CUPERTINO_CONTEXT_MENU_WIDTH_DP, CupertinoActionsPlugin, CupertinoContextMenu,
    CupertinoContextMenuAction, CupertinoContextMenuPhase, CupertinoContextMenuPreviewSurface,
    CupertinoContextMenuSheetScrollView, CupertinoContextMenuState, CupertinoContextMenuTrigger,
};
use bevy_ui_cupertino::foundation::{
    GestureActivated, GestureLongPressed, GestureSecondaryTapped, GestureTapDown, GestureTapUp,
    OverlayPortal, SafeAreaInsets, ScrollViewState,
};
use bevy_ui_cupertino::foundations::CupertinoFoundationsPlugin;
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;
use bevy_ui_cupertino::foundations::theme::{CupertinoTextColor, CupertinoThemeData};

use super::common::{actions_test_app, bevy_driven_app, menu_state, node, root, text_child, tick};
use super::{observe_activations, open_menu_fully, spawn_menu};

/// Finds the spawned action row with `label`.
fn find_action(app: &mut App, label: &str) -> Entity {
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoContextMenuAction)>();
    let world = app.world();
    query
        .iter(world)
        .find(|(_, action)| action.label == label)
        .map(|(entity, _)| entity)
        .expect("action row")
}

/// Presses `key` for exactly one frame and clears the edge afterwards.
///
/// `MinimalPlugins` has no `InputPlugin`, so the test owns the frame lifecycle
/// of [`ButtonInput`].
fn press_key(app: &mut App, key: KeyCode) {
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(key);
    }
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "single cohesive end-to-end scenario; splitting would thread fixtures through helpers"
)]
fn context_menu_anchor_accessibility_carries_preview_label_and_disabled_state() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let labelled = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")]).preview("File"),
    );
    let unlabelled_disabled = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")]).disabled(true),
    );
    app.update();

    let anchor_node = app
        .world()
        .get::<AccessibilityNode>(labelled)
        .expect("context menu anchor carries an accessibility node");
    assert_eq!(anchor_node.role(), Role::Button);
    assert_eq!(
        anchor_node.label(),
        Some("File"),
        "the preview text is the anchor's accessible name"
    );
    assert!(!anchor_node.is_disabled());

    let disabled_node = app
        .world()
        .get::<AccessibilityNode>(unlabelled_disabled)
        .expect("disabled anchor carries an accessibility node");
    assert_eq!(disabled_node.role(), Role::Button);
    assert_eq!(
        disabled_node.label(),
        Some("Context menu"),
        "without a preview the anchor falls back to a generic name"
    );
    assert!(disabled_node.is_disabled());
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "single cohesive end-to-end scenario; splitting would thread fixtures through helpers"
)]
fn context_menu_opens_on_long_press_action_click_emits_and_stays_open() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([
            CupertinoContextMenuAction::new("Open").default_action(),
            CupertinoContextMenuAction::new("Delete")
                .destructive()
                .trailing_icon(CupertinoIcon::Delete),
        ])
        .preview("File"),
    );
    app.update();

    let portal = app
        .world()
        .get::<CupertinoContextMenuState>(menu)
        .expect("context menu state")
        .portal;
    assert!(
        !app.world()
            .get::<OverlayPortal>(portal)
            .expect("overlay portal")
            .open,
        "the action sheet starts hidden"
    );
    assert_eq!(node(&app, portal).display, Display::None);
    let portal_spec = app
        .world()
        .get::<OverlayPortal>(portal)
        .expect("overlay portal");
    assert!(portal_spec.dismiss_on_scrim, "the scrim closes the menu");
    assert!(portal_spec.dismiss_on_escape, "Escape closes the menu");

    // A long press opens the sheet.
    app.world_mut().trigger(GestureLongPressed { entity: menu });
    app.update();
    assert!(
        app.world()
            .get::<OverlayPortal>(portal)
            .expect("overlay portal")
            .open
    );
    assert_eq!(node(&app, portal).display, Display::Flex);

    // Geometry: 250 dp sheet with 13 dp corners and 43 dp rows.
    let sheet = app
        .world()
        .get::<Children>(portal)
        .expect("sheet child")
        .iter()
        .copied()
        .next()
        .expect("sheet entity");
    let sheet_node = node(&app, sheet);
    assert_eq!(sheet_node.width, Val::Px(CUPERTINO_CONTEXT_MENU_WIDTH_DP));
    assert_eq!(sheet_node.border_radius, BorderRadius::all(Val::Px(13.0)));

    let default_action = find_action(&mut app, "Open");
    let destructive_action = find_action(&mut app, "Delete");
    assert_eq!(
        node(&app, default_action).min_height,
        Val::Px(CUPERTINO_CONTEXT_MENU_ACTION_HEIGHT_DP)
    );
    assert_eq!(
        node(&app, default_action).border.top,
        Val::Px(0.0),
        "the first row has no separator"
    );
    assert_eq!(
        node(&app, destructive_action).border.top,
        Val::Px(0.4),
        "later rows draw a hairline separator"
    );

    // Styling flags reach the row and its label.
    let default_spec = app
        .world()
        .get::<CupertinoContextMenuAction>(default_action)
        .expect("default action");
    assert!(default_spec.is_default_action);
    assert!(!default_spec.is_destructive_action);
    let destructive_spec = app
        .world()
        .get::<CupertinoContextMenuAction>(destructive_action)
        .expect("destructive action");
    assert!(destructive_spec.is_destructive_action);
    assert_eq!(destructive_spec.trailing_icon, Some(CupertinoIcon::Delete));

    let default_label = text_child(&app, default_action);
    assert_eq!(
        app.world()
            .get::<TextFont>(default_label)
            .expect("default label font")
            .weight,
        FontWeight(600),
        "the default action is semibold"
    );
    assert_eq!(
        app.world()
            .get::<CupertinoTextColor>(default_label)
            .expect("default label colour")
            .0,
        CupertinoColors::LABEL
    );
    let destructive_label = text_child(&app, destructive_action);
    assert_eq!(
        app.world()
            .get::<CupertinoTextColor>(destructive_label)
            .expect("destructive label colour")
            .0,
        CupertinoColors::DESTRUCTIVE_RED
    );

    // Selecting the destructive action emits for that action but does NOT
    // dismiss the menu: Flutter's CupertinoContextMenuAction tap is only
    // `onTap: widget.onPressed` (context_menu_action.dart:111) — dismissal
    // is via barrier tap / swipe / Escape.
    let activations = observe_activations(&mut app);
    app.world_mut().trigger(GestureActivated {
        entity: destructive_action,
    });
    app.update();
    assert_eq!(
        *activations.lock().expect("activation log"),
        vec![destructive_action]
    );
    {
        let state = app
            .world()
            .get::<CupertinoContextMenuState>(menu)
            .expect("context menu state");
        assert!(!state.closing, "action tap does not start a close");
        assert!(state.is_mounted(), "menu stays mounted after the action");
    }
    assert!(
        app.world()
            .get::<OverlayPortal>(portal)
            .expect("overlay portal")
            .open,
        "portal stays open after the action"
    );

    // Draining time does not close it either: the menu stays presented
    // until a barrier tap, swipe or Escape dismisses it.
    for _ in 0..12 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert!(
        app.world()
            .get::<OverlayPortal>(portal)
            .expect("overlay portal")
            .open,
        "portal still open after draining time post-activation"
    );
    assert_eq!(
        app.world()
            .get::<CupertinoContextMenuState>(menu)
            .expect("context menu state")
            .phase(),
        CupertinoContextMenuPhase::Open
    );
}

#[test]
fn context_menu_opens_via_enter_on_the_anchor() {
    // Bevy-driven shape: input + focused-input dispatch registered, so a
    // real Enter press on the focused anchor flows ButtonPlugin
    // (`Activate`) -> gesture detector (`GestureActivated`) -> the menu
    // opens exactly like on a long press.
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoActionsPlugin);
    });
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")]).preview("File"),
    );
    app.update();
    let portal = menu_state(&app, menu).portal;
    assert!(
        !app.world()
            .get::<OverlayPortal>(portal)
            .expect("overlay portal")
            .open,
        "the menu starts closed"
    );

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(menu, FocusCause::Navigated);
    app.world_mut()
        .write_message(KeyboardInput {
            key_code: KeyCode::Enter,
            logical_key: Key::Enter,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        })
        .expect("InputPlugin registers keyboard messages");
    app.update();
    app.update();

    assert!(
        app.world()
            .get::<OverlayPortal>(portal)
            .expect("overlay portal")
            .open,
        "Enter on the focused anchor opens the menu"
    );
    assert_ne!(
        menu_state(&app, menu).phase(),
        CupertinoContextMenuPhase::Closed,
        "the open timeline started"
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "single cohesive trigger/escape scenario; splitting would thread fixtures through helpers"
)]
fn secondary_click_opens_and_escape_closes_without_activation() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")])
            .trigger(CupertinoContextMenuTrigger::Both),
    );
    app.update();

    let portal = app
        .world()
        .get::<CupertinoContextMenuState>(menu)
        .expect("context menu state")
        .portal;
    let activations = observe_activations(&mut app);

    // Secondary click opens an explicit `Both` opt-in trigger (the
    // default is long-press only, see the default-trigger check below).
    app.world_mut()
        .trigger(GestureSecondaryTapped { entity: menu });
    app.update();
    assert!(
        app.world()
            .get::<OverlayPortal>(portal)
            .expect("overlay portal")
            .open
    );

    // Escape dismisses the modal without emitting an activation. The
    // dismissal animates in reverse first: the portal is still mounted
    // (re-shown by the transition system) while the timeline runs back.
    press_key(&mut app, KeyCode::Escape);
    assert!(activations.lock().expect("activation log").is_empty());
    {
        let state = app
            .world()
            .get::<CupertinoContextMenuState>(menu)
            .expect("context menu state");
        assert!(state.closing, "escape converted to animated close");
    }
    for _ in 0..12 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert!(
        !app.world()
            .get::<OverlayPortal>(portal)
            .expect("overlay portal")
            .open
    );
    assert_eq!(node(&app, portal).display, Display::None);

    // A long-press-only menu ignores secondary clicks but opens on a hold.
    let long_press_only = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Hold")])
            .trigger(CupertinoContextMenuTrigger::LongPress),
    );
    app.update();
    let long_press_portal = app
        .world()
        .get::<CupertinoContextMenuState>(long_press_only)
        .expect("long-press menu state")
        .portal;
    app.world_mut().trigger(GestureSecondaryTapped {
        entity: long_press_only,
    });
    app.update();
    assert!(
        !app.world()
            .get::<OverlayPortal>(long_press_portal)
            .expect("overlay portal")
            .open,
        "the trigger filter rejects a secondary click"
    );
    app.world_mut().trigger(GestureLongPressed {
        entity: long_press_only,
    });
    app.update();
    assert!(
        app.world()
            .get::<OverlayPortal>(long_press_portal)
            .expect("overlay portal")
            .open
    );

    // The default trigger is long-press only, like Flutter (which has
    // no secondary-click trigger at all): a default menu ignores a
    // secondary click and needs the explicit `Both` opt-in above.
    assert_eq!(
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Default")]).trigger,
        CupertinoContextMenuTrigger::LongPress
    );
    assert_eq!(
        CupertinoContextMenuTrigger::default(),
        CupertinoContextMenuTrigger::LongPress
    );
    let default_menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Default")]),
    );
    app.update();
    let default_portal = app
        .world()
        .get::<CupertinoContextMenuState>(default_menu)
        .expect("default menu state")
        .portal;
    app.world_mut().trigger(GestureSecondaryTapped {
        entity: default_menu,
    });
    app.update();
    assert!(
        !app.world()
            .get::<OverlayPortal>(default_portal)
            .expect("overlay portal")
            .open,
        "a secondary click does not open the default long-press menu"
    );

    // A disabled menu ignores both gestures.
    let disabled = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Ignored")]).disabled(true),
    );
    app.update();
    let disabled_portal = app
        .world()
        .get::<CupertinoContextMenuState>(disabled)
        .expect("disabled menu state")
        .portal;
    app.world_mut()
        .trigger(GestureLongPressed { entity: disabled });
    app.world_mut()
        .trigger(GestureSecondaryTapped { entity: disabled });
    app.update();
    assert!(
        !app.world()
            .get::<OverlayPortal>(disabled_portal)
            .expect("overlay portal")
            .open
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "single cohesive staged-timeline scenario with the preview clips painted along it"
)]
fn context_menu_stages_preview_then_popup() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Action")]).preview("File"),
    );
    app.update();
    let state_of = |app: &App| {
        *app.world()
            .get::<CupertinoContextMenuState>(menu)
            .expect("context menu state")
    };

    app.world_mut().trigger(GestureLongPressed { entity: menu });
    app.update();
    assert_eq!(state_of(&app).phase(), CupertinoContextMenuPhase::Preview);

    // Flutter's decoy rect tween (`cupertino/context_menu.dart:689-711`)
    // pauses for the first 1/6 of the 800 ms preview (≈133 ms), then
    // grows with easeOutSine. At 100 ms the child has not moved yet,
    // the radius is still zero and the end shadow is at 100/800 of its
    // final strength (`Interval(0, animationOpensAt)`, `:713-720`).
    tick(&mut app, Duration::from_millis(100));
    {
        let state = state_of(&app);
        assert_eq!(state.phase(), CupertinoContextMenuPhase::Preview);
        assert_eq!(state.child_scale(), 1.0, "begin pause holds the rest rect");
        assert_eq!(state.preview_radius_dp(), 0.0, "radius waits for the popup");
        assert!((state.preview_shadow_factor() - 0.125).abs() < 1e-4);
        let preview = state.preview.expect("preview element");
        assert_eq!(
            node(&app, preview).border_radius.top_left.x,
            Val::Px(0.0),
            "preview surface starts square"
        );
        let shadow = app
            .world()
            .get::<BoxShadow>(preview)
            .expect("preview shadow");
        assert!(
            f32::mul_add(64.0 / 255.0, -0.125, shadow.0[0].color.alpha()).abs() < 1e-5,
            "shadow alpha at 100 ms: {}",
            shadow.0[0].color.alpha()
        );
        assert!(
            matches!(shadow.0[0].blur_radius, Val::Px(blur) if 10.0f32.mul_add(-0.125, blur).abs() < 1e-4),
            "shadow blur at 100 ms: {:?}",
            shadow.0[0].blur_radius
        );
    }

    // 200 ms into the preview: local progress (0.25 - 1/6) / (5/6) = 0.1,
    // easeOutSine(0.1) ≈ 0.1508, so the child scale is
    // ≈ 1 + 0.15 * 0.1508 ≈ 1.0226.
    tick(&mut app, Duration::from_millis(100));
    {
        let state = state_of(&app);
        assert_eq!(state.phase(), CupertinoContextMenuPhase::Preview);
        let scale = state.child_scale();
        assert!(
            (scale - 1.0226).abs() < 0.002,
            "preview child scale at 200 ms: {scale}"
        );
        assert!(scale > 1.0 && scale < 1.15);
        assert_eq!(state.sheet_opacity(), 0.0, "sheet hidden during preview");
        // The preview scale lives on the preview element only (Flutter
        // scales the child, never the anchor surface around it).
        let preview = state.preview.expect("preview element");
        let transform = app
            .world()
            .get::<UiTransform>(preview)
            .expect("preview transform");
        assert!(
            (transform.scale.x - scale).abs() < 1e-4,
            "painted preview scale: {}",
            transform.scale.x
        );
        let anchor_transform = app
            .world()
            .get::<UiTransform>(menu)
            .expect("anchor transform");
        assert_eq!(
            anchor_transform.scale,
            Vec2::ONE,
            "anchor surface must not be scaled"
        );
    }

    // 335 ms into the preview (the popup duration, still preview):
    // local progress (335/800 - 1/6) / (5/6) ≈ 0.3025, easeOutSine ≈
    // 0.4646, scale ≈ 1.0697; the shadow is at 335/800 of full strength
    // and the radius is still zero.
    tick(&mut app, Duration::from_millis(135));
    {
        let state = state_of(&app);
        assert_eq!(state.phase(), CupertinoContextMenuPhase::Preview);
        assert!(
            (state.child_scale() - 1.0697).abs() < 0.002,
            "preview child scale at 335 ms: {}",
            state.child_scale()
        );
        assert!((state.preview_shadow_factor() - 335.0 / 800.0).abs() < 1e-4);
        assert_eq!(state.preview_radius_dp(), 0.0);
    }

    // Finish the preview (800 ms total): the popup phase begins exactly at
    // animationOpensAt ≈ 0.705 of the combined timeline. (Ticks stay under
    // Bevy's 250 ms virtual-delta clamp.)
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::from_millis(65));
    {
        let state = state_of(&app);
        assert_eq!(state.phase(), CupertinoContextMenuPhase::Menu);
        assert!(
            (state.overall_progress() - CUPERTINO_CONTEXT_MENU_ANIMATION_OPENS_AT).abs() < 0.01
        );
        assert_eq!(state.child_scale(), 1.15);
    }

    // Halfway through the 335 ms popup: sheet opacity ~0.5 and the sheet
    // scale overshoots past 1 via easeOutBack(0.5) ≈ 1.0676.
    tick(&mut app, Duration::from_millis(168));
    {
        let state = state_of(&app);
        let popup = state.popup_progress();
        assert!((popup - 0.5).abs() < 0.03, "popup progress: {popup}");
        let sheet_scale = state.sheet_scale();
        assert!(
            (sheet_scale - 1.0676).abs() < 0.03,
            "sheet scale at popup midpoint: {sheet_scale}"
        );
        assert!((state.sheet_opacity() - popup).abs() < 1e-6);
        // The preview radius grows with the popup phase
        // (`12 * animation.value`): ~6 dp halfway through.
        assert!(
            (state.preview_radius_dp() - 6.0).abs() < 0.4,
            "preview radius at popup midpoint: {}",
            state.preview_radius_dp()
        );
        let transform = app
            .world()
            .get::<UiTransform>(state.sheet)
            .expect("sheet transform");
        assert!((transform.scale.x - sheet_scale).abs() < 1e-3);
    }

    // Fully open after the remaining popup time.
    tick(&mut app, Duration::from_millis(200));
    {
        let state = state_of(&app);
        assert_eq!(state.phase(), CupertinoContextMenuPhase::Open);
        assert!(state.is_fully_open());
        assert!((state.timeline - CUPERTINO_CONTEXT_MENU_TOTAL_SECS).abs() < 1e-4);
        assert!(
            (state.preview_radius_dp() - 12.0).abs() < 1e-4,
            "radius complete at full open: {}",
            state.preview_radius_dp()
        );
        assert_eq!(state.preview_shadow_factor(), 1.0);
    }

    // Reduced-motion advance on the pure state machine snaps both ways.
    let mut pure = state_of(&app);
    pure.timeline = 0.0;
    pure.closing = false;
    pure.begin_open();
    assert!(pure.advance(0.001, true));
    assert_eq!(pure.timeline, CUPERTINO_CONTEXT_MENU_TOTAL_SECS);
    pure.begin_close();
    assert!(pure.advance(0.001, true));
    assert_eq!(pure.timeline, 0.0);
    assert_eq!(pure.phase(), CupertinoContextMenuPhase::Closed);
}

#[test]
fn context_menu_barrier_covers_the_viewport() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Action")]).preview("File"),
    );
    app.update();
    let portal = menu_state(&app, menu).portal;

    // The barrier portal is rooted at the window, not parented under the
    // anchor's parent box: no `ChildOf`, and an absolute 100% x 100% node
    // at the origin covers the whole viewport.
    assert!(
        app.world().get::<ChildOf>(portal).is_none(),
        "portal must not live under the anchor's parent box"
    );
    let node = node(&app, portal);
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.width, Val::Percent(100.0));
    assert_eq!(node.height, Val::Percent(100.0));
    assert_eq!(node.left, Val::Px(0.0));
    assert_eq!(node.top, Val::Px(0.0));

    // Fully open, the barrier fill is `#04040F` at the scrim alpha
    // (Flutter `_kModalBarrierColor` 0x6604040F; blur stays deferred).
    open_menu_fully(&mut app, menu);
    let background = app
        .world()
        .get::<BackgroundColor>(portal)
        .expect("portal background");
    let (r, g, b) = CUPERTINO_CONTEXT_MENU_BARRIER_RGB;
    let expected = Color::srgba(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        CUPERTINO_CONTEXT_MENU_SCRIM_OPACITY,
    );
    let actual = background.0.to_srgba();
    let want = expected.to_srgba();
    assert!(
        (actual.red - want.red).abs() < 1e-6
            && (actual.green - want.green).abs() < 1e-6
            && (actual.blue - want.blue).abs() < 1e-6
            && (actual.alpha - want.alpha).abs() < 1e-6,
        "barrier colour at full open: {actual:?} vs {want:?}"
    );
}

#[test]
fn action_click_ignores_disabled_rows() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([
            CupertinoContextMenuAction::new("Active"),
            CupertinoContextMenuAction::new("Inactive").disabled(true),
        ]),
    );
    app.update();
    let portal = app
        .world()
        .get::<CupertinoContextMenuState>(menu)
        .expect("context menu state")
        .portal;
    app.world_mut().trigger(GestureLongPressed { entity: menu });
    app.update();

    let activations = observe_activations(&mut app);
    let disabled_action = find_action(&mut app, "Inactive");
    assert!(
        app.world()
            .get::<InteractionDisabled>(disabled_action)
            .is_some()
    );
    app.world_mut().trigger(GestureActivated {
        entity: disabled_action,
    });
    app.update();

    assert!(
        activations.lock().expect("activation log").is_empty(),
        "disabled actions emit nothing"
    );
    assert!(
        app.world()
            .get::<OverlayPortal>(portal)
            .expect("overlay portal")
            .open,
        "a disabled action keeps the menu open"
    );
}

#[test]
fn default_action_colour_wins_over_destructive() {
    // Flutter checks `isDefaultAction` before `isDestructiveAction`
    // (`cupertino/context_menu_action.dart:88-98`).
    let both = CupertinoContextMenuAction::new("Both")
        .default_action()
        .destructive();
    assert_eq!(both.text_color(), CupertinoColors::LABEL);
    assert_eq!(both.font_weight(), 600);
    let destructive_only = CupertinoContextMenuAction::new("Del").destructive();
    assert_eq!(
        destructive_only.text_color(),
        CupertinoColors::DESTRUCTIVE_RED
    );
}

#[test]
fn open_scale_clamps_to_safe_area_range() {
    // Child hugging the top edge: top factor 2*30/80 = 0.75 clamps to
    // the 1.02 floor; a centred child with room everywhere reaches
    // the 1.15 ceiling (`_getScaleFactor`, context_menu.dart:436-448).
    let cramped = CupertinoContextMenuState::open_scale_for(
        Vec2::new(60.0, 30.0),
        Vec2::new(100.0, 80.0),
        Vec2::new(400.0, 800.0),
        SafeAreaInsets::default(),
    );
    assert!((cramped - 1.02).abs() < 1e-6, "cramped scale {cramped}");
    let roomy = CupertinoContextMenuState::open_scale_for(
        Vec2::new(200.0, 400.0),
        Vec2::new(100.0, 80.0),
        Vec2::new(400.0, 800.0),
        SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0),
    );
    assert!((roomy - 1.15).abs() < 1e-6, "roomy scale {roomy}");
    // Degenerate geometry keeps the unclamped default.
    assert_eq!(
        CupertinoContextMenuState::open_scale_for(
            Vec2::ZERO,
            Vec2::ZERO,
            Vec2::ZERO,
            SafeAreaInsets::default()
        ),
        1.15
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "single cohesive preview-surface/pressed-row scenario across closed and open states"
)]
fn preview_surface_scrollable_sheet_and_pressed_row_paint() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")]).preview("File"),
    );
    app.update();
    let state = menu_state(&app, menu);
    let surface = state.preview.expect("preview surface entity");
    let world = app.world();
    assert!(
        world
            .get::<CupertinoContextMenuPreviewSurface>(surface)
            .is_some(),
        "preview is a surface node"
    );
    // At rest the preview surface is square and shadowless: the radius
    // tweens in over the popup phase and the end shadow over the
    // preview phase (Flutter's decoy decoration, not frame-0 values).
    assert_eq!(
        world
            .get::<Node>(surface)
            .expect("surface node")
            .border_radius
            .top_left
            .x,
        Val::Px(0.0),
        "preview clip starts square"
    );
    let shadow = world.get::<BoxShadow>(surface).expect("end box shadow");
    assert_eq!(shadow.0.len(), 1);
    assert_eq!(shadow.0[0].color.alpha(), 0.0);
    assert_eq!(shadow.0[0].blur_radius, Val::Px(0.0));
    assert_eq!(shadow.0[0].spread_radius, Val::Px(0.0));

    // Fully open, the surface carries the end radius-12 clip and the
    // full end shadow (`0x40000000`, blur 10, spread 0.5).
    open_menu_fully(&mut app, menu);
    let world = app.world();
    assert!(
        matches!(
            world
                .get::<Node>(surface)
                .expect("surface node")
                .border_radius
                .top_left
                .x,
            Val::Px(radius) if (radius - 12.0).abs() < 1e-4
        ),
        "radius-12 preview clip at full open: {:?}",
        world
            .get::<Node>(surface)
            .expect("surface node")
            .border_radius
            .top_left
            .x
    );
    let shadow = world.get::<BoxShadow>(surface).expect("end box shadow");
    assert_eq!(shadow.0.len(), 1);
    assert_eq!(shadow.0[0].color.alpha(), 64.0 / 255.0);
    assert_eq!(shadow.0[0].blur_radius, Val::Px(10.0));
    assert_eq!(shadow.0[0].spread_radius, Val::Px(0.5));

    // The sheet rows scroll inside a foundation ScrollView.
    let mut query = app
        .world_mut()
        .query_filtered::<Entity, bevy::ecs::query::With<CupertinoContextMenuSheetScrollView>>();
    let scroller = query.iter(app.world()).next().expect("sheet scroll view");
    assert!(app.world().get::<ScrollViewState>(scroller).is_some());

    // Pressed row paints Flutter's pressed colour, release restores.
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let row = find_action(&mut app, "Copy");
    app.world_mut().trigger(GestureTapDown {
        entity: row,
        position: Vec2::ZERO,
    });
    app.update();
    {
        // Channel-wise comparison: the pressed colour round-trips
        // through dynamic-colour resolution, which can land an alpha
        // ulp below 1.0.
        let actual = app
            .world()
            .get::<BackgroundColor>(row)
            .expect("row background")
            .0
            .to_srgba();
        let expected = theme
            .resolved_color(&CUPERTINO_CONTEXT_MENU_PRESSED_COLOR)
            .to_srgba();
        assert!(
            (actual.red - expected.red).abs() < 1e-5
                && (actual.green - expected.green).abs() < 1e-5
                && (actual.blue - expected.blue).abs() < 1e-5
                && (actual.alpha - expected.alpha).abs() < 1e-5,
            "pressed row colour: {actual:?} vs {expected:?}"
        );
    }
    app.world_mut().trigger(GestureTapUp {
        entity: row,
        position: Vec2::ZERO,
    });
    app.update();
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(row)
            .expect("row background")
            .0,
        Color::NONE
    );
}

#[test]
fn close_from_open_reverses_only_the_popup_segment() {
    // CUP-02: Flutter's route pop reverses the 335 ms popup
    // transition (`cupertino/context_menu.dart:816`) with the
    // `easeInBack` reverse curve (`:786-799,995-1003`); the 800 ms
    // decoy preview was already reset when the route pushed
    // (`:495-505`), so it is not retraced. A preview-segment close
    // (early release, before any route) still retraces the preview.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Copy")]).preview("File"),
    );
    app.update();
    let mut state = menu_state(&app, menu);

    // Fully open: closing reverses only the popup segment.
    state.timeline = CUPERTINO_CONTEXT_MENU_TOTAL_SECS;
    state.closing = false;
    state.open_scale = 1.15;
    state.begin_close();
    assert!(state.is_mounted());
    // Halfway through the 335 ms reverse: popup progress ~0.5, the
    // sheet fades linearly, its scale follows `easeInBack` (which
    // undershoots below zero at the midpoint, as the Flutter reverse
    // curve `_curveReverse` does), and the preview shrinks/radius/
    // shadow concurrently instead of holding then retracing.
    assert!(state.advance(CUPERTINO_CONTEXT_MENU_POPUP_SECS / 2.0, false));
    assert_eq!(state.phase(), CupertinoContextMenuPhase::Closing);
    assert!((state.popup_progress() - 0.5).abs() < 0.01);
    assert!((state.sheet_opacity() - 0.5).abs() < 0.01);
    assert!(
        state.sheet_scale() < 0.0,
        "easeInBack midpoint undershoot: {}",
        state.sheet_scale()
    );
    assert!(
        state.child_scale() < 1.0 && state.child_scale() > 0.9,
        "preview shrinks past home mid-reverse: {}",
        state.child_scale()
    );
    assert!((state.preview_radius_dp() - 6.0).abs() < 0.2);
    assert!((state.preview_shadow_factor() - 0.5).abs() < 0.01);
    // The full 335 ms reverse closes the menu (not 335 + 800 ms).
    assert!(state.advance(CUPERTINO_CONTEXT_MENU_POPUP_SECS / 2.0, false));
    assert_eq!(state.timeline, 0.0);
    assert!(!state.closing);
    assert_eq!(state.phase(), CupertinoContextMenuPhase::Closed);
    assert_eq!(state.child_scale(), 1.0);

    // A mid-popup interruption reverses proportionally: half the
    // popup segment remains 167.5 ms of reverse, not a full retrace.
    let mut state = menu_state(&app, menu);
    state.timeline = CUPERTINO_CONTEXT_MENU_PREVIEW_SECS + CUPERTINO_CONTEXT_MENU_POPUP_SECS / 2.0;
    state.closing = false;
    state.begin_close();
    assert!(state.advance(CUPERTINO_CONTEXT_MENU_POPUP_SECS / 2.0 - 0.01, false));
    assert!(
        state.is_mounted(),
        "mid-popup reverse still running at 157.5 ms"
    );
    assert!(state.advance(0.02, false));
    assert_eq!(state.phase(), CupertinoContextMenuPhase::Closed);

    // Early-release preview close retraces the preview segment.
    let mut state = menu_state(&app, menu);
    state.timeline = 0.4;
    state.closing = false;
    state.open_scale = 1.15;
    state.begin_close();
    assert!(state.advance(0.2, false));
    assert_eq!(state.phase(), CupertinoContextMenuPhase::Closing);
    assert!(
        (state.timeline - 0.2).abs() < 1e-5,
        "preview retraces proportionally: {}",
        state.timeline
    );
    assert!(state.child_scale() > 1.0, "preview still grown mid-retrace");
    assert!(state.advance(0.2, false));
    assert_eq!(state.phase(), CupertinoContextMenuPhase::Closed);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "at least one action")]
fn empty_actions_assert_like_flutter() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let _menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new(std::iter::empty::<CupertinoContextMenuAction>()),
    );
}

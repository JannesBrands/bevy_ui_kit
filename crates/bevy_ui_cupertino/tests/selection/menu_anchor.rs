//! Menu anchor tests, split from `selection`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::asset::Assets;
use bevy::camera::NormalizedRenderTarget;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::math::Rect;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::{Text, TextColor};
use bevy::text::{Font, FontSize, FontWeight, LetterSpacing, TextFont, TextLayoutInfo};
use bevy::ui::{
    ComputedNode, Display, Node, OverflowAxis, PositionType, UiGlobalTransform, UiTransform, Val,
};
use bevy_a11y::AccessibilityNode;
use std::time::Duration;

use bevy_ui_cupertino::CupertinoFontRegistry;
use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoMenuAnchor, CupertinoMenuAnchorState, CupertinoMenuCheckGlyph,
    CupertinoMenuOwner, CupertinoMenuSelected, CupertinoSelectionPlugin,
    MENU_ITEM_LETTER_SPACING_DP, MENU_ITEM_TEXT_COLOR,
};
use bevy_ui_cupertino::foundation::{
    MediaQueryData, OverlayAnchorPlacement, OverlayFlipToFit, OverlayHost, OverlayMenuPlacement,
    OverlayPortal, ScrollViewState, TextScaler,
};
use bevy_ui_cupertino::foundations::colors::CupertinoDynamicColor;
use bevy_ui_cupertino::foundations::theme::{
    CupertinoTextColor, CupertinoTextStyle, CupertinoTextThemeData, CupertinoThemeData,
};

use super::common::{
    descendants_with, node, selection_test_app, spawn_widget, test_app_with_ui, tick,
};
use super::{activate, collect, collected};

// ── CupertinoMenuAnchor ─────────────────────────────────────────────

/// Builds a three-item menu.
fn menu() -> CupertinoMenuAnchor {
    CupertinoMenuAnchor::new("Actions")
        .item("Copy")
        .item("Paste")
        .item("Delete")
}

/// Finds the entity carrying `part` for the menu rooted at `menu`.
///
/// The trigger sits under the menu root while the scrim, panel, and
/// items live under the overlay-host sibling (with the items inside
/// the panel's scroll content), so a direct-child walk no longer
/// reaches them; the shared owner marker does.
fn menu_part(app: &mut App, menu: Entity, part: CupertinoControlPart) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &CupertinoControlPart, &CupertinoMenuOwner)>();
    let world = &*world;
    query
        .iter(world)
        .find_map(|(entity, candidate, owner)| {
            (owner.0 == menu && *candidate == part).then_some(entity)
        })
        .expect("menu part")
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "single cohesive end-to-end scenario; splitting would thread fixtures through helpers"
)]
fn menu_anchor_opens_and_selects_items() {
    let mut app = selection_test_app();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu().spawn(commands, parent, theme)
    });
    let trigger = menu_part(&mut app, menu, CupertinoControlPart::MenuTrigger);
    let portal = menu_part(&mut app, menu, CupertinoControlPart::MenuPortal);
    let panel = menu_part(&mut app, menu, CupertinoControlPart::MenuPanel);
    let item = menu_part(&mut app, menu, CupertinoControlPart::MenuItem(1));
    let events = collect::<CupertinoMenuSelected>(&mut app, item);

    // Closed initially.
    assert_eq!(node(&app, portal).display, Display::None);

    activate(&mut app, trigger);
    {
        let state = app
            .world()
            .entity(menu)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state");
        assert!(state.open);
    }
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open
    );
    assert_eq!(node(&app, portal).display, Display::Flex);

    // Mid-open the panel is springing: scale is already on its way up.
    tick(&mut app, Duration::from_millis(100));
    {
        let transform = app
            .world()
            .entity(panel)
            .get::<UiTransform>()
            .expect("panel transform");
        assert!(
            transform.scale.x > 0.3 && transform.scale.x < 1.4,
            "panel scale mid-open: {}",
            transform.scale.x
        );
    }

    activate(&mut app, item);
    assert_eq!(
        collected(&events),
        vec![CupertinoMenuSelected {
            entity: item,
            index: 1,
        }]
    );
    {
        let state = app
            .world()
            .entity(menu)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state");
        assert!(!state.open);
        assert!(state.closing, "reverse spring is closing");
        assert_eq!(state.selected_index, Some(1));
    }
    // Still mounted while the reverse spring runs.
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open,
        "portal stays mounted during the close animation"
    );

    // Once the 409 ms reverse spring settles, the portal hides.
    for _ in 0..24 {
        tick(&mut app, Duration::from_millis(50));
    }
    {
        let state = app
            .world()
            .entity(menu)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state");
        assert!(state.is_close_settled());
        assert_eq!(state.progress.value, 0.0);
    }
    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open
    );
    assert_eq!(node(&app, portal).display, Display::None);

    // The checkmark moved to the selected item.
    let world = app.world_mut();
    let mut checks: Vec<_> = world
        .query::<(&CupertinoMenuCheckGlyph, &Text)>()
        .iter(world)
        .map(|(check, text)| (check.0, text.0.as_str()))
        .collect();
    checks.sort_unstable();
    assert_eq!(checks, [(0, ""), (1, "\u{2713}"), (2, "")]);
}

#[test]
fn menu_anchor_spring_snaps_under_reduced_motion() {
    let mut state = CupertinoMenuAnchorState::new(3, None);
    assert!(state.set_open(true));
    assert_eq!(state.progress.target, 1.0);
    assert_eq!(state.progress.stiffness, 347.6161);
    assert!(state.advance(0.001, true));
    assert_eq!(state.progress.value, 1.0);

    assert!(state.set_open(false));
    assert_eq!(state.progress.stiffness, 236.0006);
    assert!(state.closing);
    assert!(state.advance(0.001, true));
    assert_eq!(state.progress.value, 0.0);
    assert!(state.is_close_settled());
}

#[test]
fn menu_anchor_disabled_emits_nothing() {
    let mut app = selection_test_app();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu().disabled().spawn(commands, parent, theme)
    });
    let trigger = menu_part(&mut app, menu, CupertinoControlPart::MenuTrigger);
    let item = menu_part(&mut app, menu, CupertinoControlPart::MenuItem(0));
    let events = collect::<CupertinoMenuSelected>(&mut app, item);

    activate(&mut app, trigger);
    activate(&mut app, item);

    let state = app
        .world()
        .entity(menu)
        .get::<CupertinoMenuAnchorState>()
        .expect("menu state");
    assert!(!state.open);
    assert_eq!(collected(&events), [] as [CupertinoMenuSelected; 0]);
}

#[test]
fn menu_escape_keeps_the_reverse_animation_instead_of_snapping() {
    let mut app = selection_test_app();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu().spawn(commands, parent, theme)
    });
    let trigger = menu_part(&mut app, menu, CupertinoControlPart::MenuTrigger);
    let portal = menu_part(&mut app, menu, CupertinoControlPart::MenuPortal);
    activate(&mut app, trigger);

    // Let the opening spring travel part-way (frozen clock: exactly the
    // ticks below, nothing from real time).
    tick(&mut app, Duration::from_millis(100));
    let progress_before = app
        .world()
        .entity(menu)
        .get::<CupertinoMenuAnchorState>()
        .expect("menu state")
        .progress
        .value;
    assert!(
        progress_before > 0.0 && progress_before < 1.0,
        "mid-open progress: {progress_before}"
    );

    let mut keyboard = bevy::input::ButtonInput::<KeyCode>::default();
    keyboard.press(KeyCode::Escape);
    app.world_mut().insert_resource(keyboard);
    // Two updates: the foundation portal handler hides the portal and
    // the menu step/sync translate that into the reverse close
    // (context-menu pattern, no Cupertino-owned Escape system).
    app.update();
    app.update();

    // Escape flips the target but does not snap: at a frozen zero delta
    // the spring value is exactly where it was, mid-range, closing.
    let state = app
        .world()
        .entity(menu)
        .get::<CupertinoMenuAnchorState>()
        .expect("menu state");
    assert!(!state.open);
    assert!(state.closing, "escape started the reverse spring");
    assert_eq!(
        state.progress.value, progress_before,
        "no snap on escape: progress is preserved for the reverse run"
    );
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open,
        "portal stays mounted while the reverse spring runs"
    );

    // Intermediate reverse values exist. With the exact analytic spring
    // the opening velocity (≈ +6.2/s at the escape point) first carries
    // the progress slightly further up (≈ 0.670 at 50 ms, where the
    // former semi-implicit Euler already read below the escape value),
    // but the reverse spring's velocity is already negative by then and
    // the progress falls below the escape value within another 50 ms —
    // without ever snapping.
    tick(&mut app, Duration::from_millis(50));
    let (midway, midway_velocity) = {
        let progress = app
            .world()
            .entity(menu)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state")
            .progress;
        (progress.value, progress.velocity)
    };
    assert!(
        midway > 0.0 && midway < 1.0,
        "mid-reverse progress {midway} (was {progress_before})"
    );
    assert!(
        midway_velocity < 0.0,
        "reverse velocity at 50 ms: {midway_velocity}"
    );
    tick(&mut app, Duration::from_millis(50));
    let later = app
        .world()
        .entity(menu)
        .get::<CupertinoMenuAnchorState>()
        .expect("menu state")
        .progress
        .value;
    assert!(
        later > 0.0 && later < progress_before,
        "progress at 100 ms of reverse: {later} (was {progress_before})"
    );

    // ...and it settles exactly on 0 before the portal hides.
    for _ in 0..24 {
        tick(&mut app, Duration::from_millis(50));
    }
    let state = app
        .world()
        .entity(menu)
        .get::<CupertinoMenuAnchorState>()
        .expect("menu state");
    assert!(state.is_close_settled());
    assert_eq!(state.progress.value, 0.0);
    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open
    );
}

#[test]
fn menu_anchor_closes_on_escape() {
    let mut app = selection_test_app();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu().spawn(commands, parent, theme)
    });
    let trigger = menu_part(&mut app, menu, CupertinoControlPart::MenuTrigger);
    let portal = menu_part(&mut app, menu, CupertinoControlPart::MenuPortal);
    activate(&mut app, trigger);
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open
    );
    // Frozen clock: let the opening spring actually leave 0 before the
    // escape, so there is a reverse animation to run (at progress 0 an
    // escape is already settled and `closing` stays false).
    tick(&mut app, Duration::from_millis(100));

    let mut keyboard = bevy::input::ButtonInput::<KeyCode>::default();
    keyboard.press(KeyCode::Escape);
    app.world_mut().insert_resource(keyboard);
    app.update();
    app.update();

    // Escape starts the animated close: logically closed, still mounted.
    {
        let state = app
            .world()
            .entity(menu)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state");
        assert!(!state.open);
        assert!(state.closing);
    }
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open,
        "portal stays mounted during the escape close"
    );

    for _ in 0..24 {
        tick(&mut app, Duration::from_millis(50));
    }
    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open
    );
    let state = app
        .world()
        .entity(menu)
        .get::<CupertinoMenuAnchorState>()
        .expect("menu state");
    assert!(!state.open);
    assert!(state.is_close_settled());
}

#[test]
fn menu_anchor_trigger_binds_text_style_items_keep_fixed_dynamic_type() {
    // Flutter evidence (cupertino/menu_anchor.dart): item labels resolve
    // from the fixed `_DynamicTypeStyle.body` table at 17 pt with -0.43
    // tracking and regular weight (`:161,1949-1965`), coloured by the
    // fixed `_kDefaultTextColor` (`:1898-1901`) — never from the theme.
    // The trigger child is user-supplied; a bare text trigger inherits
    // the ambient `DefaultTextStyle`, which `CupertinoApp` installs from
    // `textTheme.textStyle` (`app.dart:597`), so the Bevy trigger binds
    // `theme.text_theme.text` at spawn (size/weight/tracking/colour).
    let mut app = selection_test_app();
    let distinctive_color = CupertinoDynamicColor::new(Color::srgb_u8(0x12, 0x34, 0x56));
    let theme = CupertinoThemeData::default().with_text_theme(
        CupertinoTextThemeData::default().with_text(
            CupertinoTextStyle::new(23.0, CupertinoTextStyle::WEIGHT_BOLD, 1.7)
                .with_color(distinctive_color),
        ),
    );
    app.world_mut().insert_resource(theme.clone());
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu().spawn(commands, parent, theme)
    });
    let trigger = menu_part(&mut app, menu, CupertinoControlPart::MenuTrigger);
    let item = menu_part(&mut app, menu, CupertinoControlPart::MenuItem(1));
    // The trigger is a row container (label text + chevron icon
    // children) since the B10 fix; the label child carries the bound
    // text style. The expectation is unchanged: the trigger label
    // binds every field of the distinctive `text` style.
    let trigger_label = {
        let children = app
            .world()
            .entity(trigger)
            .get::<Children>()
            .expect("trigger row children");
        children
            .iter()
            .find_map(|child| {
                let text = app.world().entity(*child).get::<Text>()?;
                (text.0 == "Actions").then_some(*child)
            })
            .expect("trigger label text child")
    };

    // Trigger label: every field comes from the distinctive bound `text` style.
    let trigger_font = app
        .world()
        .entity(trigger_label)
        .get::<TextFont>()
        .expect("trigger font");
    assert_eq!(trigger_font.font_size, FontSize::Px(23.0));
    assert_eq!(trigger_font.weight, FontWeight(700));
    assert_eq!(
        app.world().entity(trigger_label).get::<LetterSpacing>(),
        Some(&LetterSpacing::Px(1.7))
    );
    assert_eq!(
        app.world()
            .entity(trigger_label)
            .get::<TextColor>()
            .expect("trigger colour")
            .0,
        theme.resolved_color(&distinctive_color)
    );
    assert_eq!(
        app.world()
            .entity(trigger_label)
            .get::<CupertinoTextColor>()
            .map(|binding| binding.0),
        Some(distinctive_color)
    );

    // Item: the fixed `_DynamicTypeStyle.body` constants, untouched by the
    // distinctive theme (no 23 pt / bold / 1.7 tracking / custom colour).
    let item_font = app
        .world()
        .entity(item)
        .get::<TextFont>()
        .expect("item font");
    assert_eq!(item_font.font_size, FontSize::Px(17.0));
    assert_eq!(item_font.weight, FontWeight::NORMAL);
    assert_eq!(
        app.world().entity(item).get::<LetterSpacing>(),
        Some(&LetterSpacing::Px(MENU_ITEM_LETTER_SPACING_DP))
    );
    assert_eq!(MENU_ITEM_LETTER_SPACING_DP, -0.43);
    assert_eq!(
        app.world()
            .entity(item)
            .get::<TextColor>()
            .expect("item colour")
            .0,
        theme.resolved_color(&MENU_ITEM_TEXT_COLOR)
    );
    assert_eq!(
        app.world()
            .entity(item)
            .get::<CupertinoTextColor>()
            .map(|binding| binding.0),
        Some(MENU_ITEM_TEXT_COLOR)
    );
}

// ── Plugin ──────────────────────────────────────────────────────────

#[test]
fn selection_plugin_is_idempotent() {
    let mut app = selection_test_app();
    app.add_plugins(CupertinoSelectionPlugin);
    app.update();

    // The keyboard message is registered once and stays available.
    assert!(
        app.world()
            .contains_resource::<bevy::ecs::message::Messages<KeyboardInput>>()
    );
    assert!(app.world().contains_resource::<InputFocus>());
}

#[test]
fn menu_item_label_change_lands_despite_the_sync_gate() {
    let mut app = selection_test_app();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu().spawn(commands, parent, theme)
    });
    // Two idle passes settle the gate (cache filled, nothing dirty).
    app.update();
    app.update();
    let item = menu_part(&mut app, menu, CupertinoControlPart::MenuItem(1));
    let label_of = |app: &App| {
        app.world()
            .get::<AccessibilityNode>(item)
            .expect("menu item accessibility node")
            .label()
            .map(str::to_owned)
    };
    assert_eq!(label_of(&app).as_deref(), Some("Paste"));

    // A label-only change (no index/state change) must still land: the
    // gate recollects + repaints on `Changed<Text>` of any item.
    app.world_mut().get_mut::<Text>(item).expect("item text").0 = "Duplicate".to_owned();
    app.update();
    assert_eq!(label_of(&app).as_deref(), Some("Duplicate"));
}

// ── WP-19-3: overlay host/scrim, consumption, width, scroll ─────────

/// Triggers a primary pointer click whose hit/original target is
/// `entity`, letting it bubble to ancestors like the picking backend.
fn click_on(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position: bevy::math::Vec2::ZERO,
            },
        ),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: Duration::from_millis(10),
        count: 1,
    });
    app.world_mut().flush();
    app.update();
}

#[test]
fn menu_portal_is_fullscreen_scrim_under_overlay_host_panel_carries_menu_placement() {
    let mut app = selection_test_app();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu().spawn(commands, parent, theme)
    });
    let state = app
        .world()
        .entity(menu)
        .get::<CupertinoMenuAnchorState>()
        .expect("menu state")
        .clone();
    let host = state.host.expect("overlay host recorded in state");
    let portal = state.portal.expect("scrim portal recorded in state");
    let panel = state.panel.expect("panel recorded in state");
    let trigger = menu_part(&mut app, menu, CupertinoControlPart::MenuTrigger);

    // Host → inset-0 scrim → panel hierarchy under the menu's parent,
    // never under the auto-sized menu root.
    assert!(app.world().get::<OverlayHost>(host).is_some());
    assert_eq!(
        app.world()
            .get::<ChildOf>(portal)
            .expect("portal parent")
            .parent(),
        host
    );
    assert_eq!(
        app.world()
            .get::<ChildOf>(panel)
            .expect("panel parent")
            .parent(),
        portal
    );
    let scrim_node = node(&app, portal);
    assert_eq!(scrim_node.position_type, PositionType::Absolute);
    assert_eq!(scrim_node.left, Val::Px(0.0));
    assert_eq!(scrim_node.top, Val::Px(0.0));
    assert_eq!(scrim_node.right, Val::Px(0.0));
    assert_eq!(scrim_node.bottom, Val::Px(0.0));
    assert_eq!(scrim_node.display, Display::None);

    // The panel is the anchored portal: Flutter's menu delegate by
    // default (8 dp overlay padding + 8 dp attachment gap), anchored
    // to the trigger; no generic flip marker.
    assert_eq!(
        app.world()
            .get::<OverlayMenuPlacement>(panel)
            .expect("menu placement"),
        &OverlayMenuPlacement::new(8.0, 8.0)
    );
    assert!(app.world().get::<OverlayFlipToFit>(panel).is_none());
    // WP-25-7/F-11: the panel composes on the native menu widgets —
    // `MenuPopup` (with its required modal `TabGroup`/`MenuFocusState`
    // lifecycle) drives focus acquisition and navigation; rows carry
    // only `UiMenuItem` (asserted in the inline composition test).
    assert!(
        app.world()
            .get::<bevy::ui_widgets::MenuPopup>(panel)
            .is_some(),
        "panel carries native MenuPopup"
    );
    assert_eq!(
        app.world().get::<bevy::ui_widgets::MenuFocusState>(panel),
        Some(&bevy::ui_widgets::MenuFocusState::Closed),
        "a closed menu's native focus lifecycle stays Closed"
    );
    let panel_portal = app
        .world()
        .entity(panel)
        .get::<OverlayPortal>()
        .expect("panel portal");
    assert_eq!(panel_portal.anchor, Some(trigger));
    assert_eq!(panel_portal.anchor_placement, None);
    assert!(!panel_portal.dismiss_on_escape);
}

#[test]
fn menu_explicit_placement_uses_flip_to_fit_instead_of_menu_delegate() {
    let mut app = selection_test_app();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu()
            .placement(OverlayAnchorPlacement::below_start())
            .spawn(commands, parent, theme)
    });
    let panel = menu_part(&mut app, menu, CupertinoControlPart::MenuPanel);
    assert_eq!(
        app.world().get::<OverlayFlipToFit>(panel),
        Some(&OverlayFlipToFit::new(8.0))
    );
    assert!(app.world().get::<OverlayMenuPlacement>(panel).is_none());
    assert_eq!(
        app.world()
            .entity(panel)
            .get::<OverlayPortal>()
            .expect("panel portal")
            .anchor_placement,
        Some(OverlayAnchorPlacement::below_start())
    );
}

#[test]
fn menu_outside_tap_on_scrim_closes_panel_click_does_not() {
    let mut app = selection_test_app();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu().spawn(commands, parent, theme)
    });
    let trigger = menu_part(&mut app, menu, CupertinoControlPart::MenuTrigger);
    let portal = menu_part(&mut app, menu, CupertinoControlPart::MenuPortal);
    let panel = menu_part(&mut app, menu, CupertinoControlPart::MenuPanel);
    activate(&mut app, trigger);
    assert!(
        app.world()
            .entity(menu)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state")
            .open
    );
    // Let the opening spring travel so the close below runs the
    // reverse animation instead of settling instantly at zero.
    tick(&mut app, Duration::from_millis(100));

    // A click on the panel bubbles to the scrim observer but keeps the
    // panel as its original target: the menu stays open.
    click_on(&mut app, panel);
    assert!(
        app.world()
            .entity(menu)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state")
            .open
    );

    // A click landing on the full-screen scrim itself dismisses.
    click_on(&mut app, portal);
    let state = app
        .world()
        .entity(menu)
        .get::<CupertinoMenuAnchorState>()
        .expect("menu state");
    assert!(!state.open, "outside tap closed the menu");
    assert!(state.closing, "reverse spring is closing");
}

#[test]
fn menu_consume_outside_taps_gates_propagation() {
    // Default (`consumeOutsideTaps: false`, `menu_anchor.dart:384-393`):
    // the dismissing tap still reaches the widgets underneath (host).
    let mut app = selection_test_app();
    let plain_menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu().spawn(commands, parent, theme)
    });
    let trigger = menu_part(&mut app, plain_menu, CupertinoControlPart::MenuTrigger);
    let portal = menu_part(&mut app, plain_menu, CupertinoControlPart::MenuPortal);
    let host = app
        .world()
        .entity(plain_menu)
        .get::<CupertinoMenuAnchorState>()
        .expect("menu state")
        .host
        .expect("host");
    let reached_host = collect::<PointerClick>(&mut app, host);
    activate(&mut app, trigger);
    click_on(&mut app, portal);
    assert_eq!(
        collected(&reached_host).len(),
        1,
        "tap propagates by default"
    );
    assert!(
        !app.world()
            .entity(plain_menu)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state")
            .open
    );

    // Consumed: the tap closes the menu and stops at the scrim.
    let mut app = selection_test_app();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu()
            .consume_outside_taps(true)
            .spawn(commands, parent, theme)
    });
    let trigger = menu_part(&mut app, menu, CupertinoControlPart::MenuTrigger);
    let portal = menu_part(&mut app, menu, CupertinoControlPart::MenuPortal);
    let host = app
        .world()
        .entity(menu)
        .get::<CupertinoMenuAnchorState>()
        .expect("menu state")
        .host
        .expect("host");
    let reached_host = collect::<PointerClick>(&mut app, host);
    activate(&mut app, trigger);
    click_on(&mut app, portal);
    assert!(
        collected(&reached_host).is_empty(),
        "consumed outside tap must not reach widgets underneath"
    );
    assert!(
        !app.world()
            .entity(menu)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state")
            .open
    );
}

#[test]
fn menu_width_resolves_from_screen_and_text_scale_and_authored_wins() {
    let mut app = selection_test_app();
    let width_menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu().spawn(commands, parent, theme)
    });
    let panel = menu_part(&mut app, width_menu, CupertinoControlPart::MenuPanel);
    let width_of = |app: &App| node(app, panel).width;
    // No window/media inputs headless: spawn-time phone/regular width.
    assert_eq!(width_of(&app), Val::Px(250.0));

    // Tablet-width viewport at regular scale: iPadOS 262
    // (`menu_anchor.dart:116-144`).
    app.world_mut().insert_resource(MediaQueryData::new(
        bevy::math::Vec2::new(1024.0, 800.0),
        1.0,
    ));
    app.update();
    assert_eq!(width_of(&app), Val::Px(262.0));

    // Large text (normalized 17 >= 11) on a tablet width: 343.
    let mut media = MediaQueryData::new(bevy::math::Vec2::new(1024.0, 800.0), 1.0);
    media.text_scaler = TextScaler::linear(2.0);
    app.world_mut().insert_resource(media);
    app.update();
    assert_eq!(width_of(&app), Val::Px(343.0));

    // Large text on a phone width: 370.
    let mut media = MediaQueryData::new(bevy::math::Vec2::new(390.0, 844.0), 1.0);
    media.text_scaler = TextScaler::linear(2.0);
    app.world_mut().insert_resource(media);
    app.update();
    assert_eq!(width_of(&app), Val::Px(370.0));

    // An authored width is never re-resolved.
    let mut app = selection_test_app();
    let authored_menu = spawn_widget(&mut app, |commands, parent, theme| {
        menu().width(300.0).spawn(commands, parent, theme)
    });
    let panel = menu_part(&mut app, authored_menu, CupertinoControlPart::MenuPanel);
    app.world_mut().insert_resource(MediaQueryData::new(
        bevy::math::Vec2::new(1024.0, 800.0),
        1.0,
    ));
    app.update();
    app.update();
    assert_eq!(node(&app, panel).width, Val::Px(300.0));
}

#[test]
fn menu_panel_positions_below_trigger_with_attachment_gap_in_real_layout() {
    // Flutter `_MenuLayoutDelegate` + `_resolvePosition`
    // (`menu_anchor.dart:940-976,1225-1369`): a top-left anchor in a
    // 400x800 overlay prefers below/start with the 8 dp attachment
    // gap, clamped to the 8 dp padded viewport edge.
    let mut app = test_app_with_ui();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn(Node {
            width: Val::Px(400.0),
            height: Val::Px(800.0),
            ..Node::default()
        })
        .id();
    let menu = menu().spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    let trigger = menu_part(&mut app, menu, CupertinoControlPart::MenuTrigger);
    let panel = menu_part(&mut app, menu, CupertinoControlPart::MenuPanel);
    activate(&mut app, trigger);
    for _ in 0..4 {
        app.update();
    }
    let panel_node = node(&app, panel);
    assert_eq!(panel_node.position_type, PositionType::Absolute);
    // Trigger height 44 + attachment gap 8, relative to the scrim.
    assert_eq!(panel_node.top, Val::Px(52.0));
    // Desired x=0 overhangs the padded edge; the flip would overhang
    // the right edge too, so the panel pins to the padded start.
    assert_eq!(panel_node.left, Val::Px(8.0));
}

#[test]
fn menu_long_content_scrolls_inside_viewport_capped_panel() {
    // 30 items x 44 dp = 1320 dp of content in an 800-tall overlay:
    // the panel caps at overlay height minus 2x8 dp padding and the
    // item content lives in a foundation ScrollView (Flutter's
    // `SingleChildScrollView`, `menu_anchor.dart:1062-1113`) instead
    // of clipping.
    let mut app = test_app_with_ui();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn(Node {
            width: Val::Px(400.0),
            height: Val::Px(800.0),
            ..Node::default()
        })
        .id();
    let mut long_menu = CupertinoMenuAnchor::new("Actions");
    for index in 0..30 {
        long_menu = long_menu.item(format!("Item {index}"));
    }
    let menu = long_menu.spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    let trigger = menu_part(&mut app, menu, CupertinoControlPart::MenuTrigger);
    let panel = menu_part(&mut app, menu, CupertinoControlPart::MenuPanel);
    activate(&mut app, trigger);
    for _ in 0..4 {
        app.update();
    }

    assert_eq!(node(&app, panel).max_height, Val::Px(784.0));
    let scrollers = descendants_with::<ScrollViewState>(&app, panel);
    assert_eq!(
        scrollers.len(),
        1,
        "exactly one scroll view inside the panel"
    );
    let scroll_root = scrollers[0];
    assert_eq!(
        node(&app, scroll_root).overflow.y,
        OverflowAxis::Scroll,
        "scroll root scrolls vertically instead of clipping"
    );
    let scroll_state = app
        .world()
        .entity(scroll_root)
        .get::<ScrollViewState>()
        .expect("scroll state");
    assert!(
        scroll_state.content_extent.y > scroll_state.viewport_extent.y,
        "measured content {} exceeds viewport {}",
        scroll_state.content_extent.y,
        scroll_state.viewport_extent.y
    );
    assert!(scroll_state.viewport_extent.y > 0.0);
}

/// Rows of an open menu in the real layout: the label is centred vertically
/// (`menu_anchor.dart:2185-2188`), and the checkmark of the selected row
/// sits next to it in the label colour.
#[test]
fn menu_rows_centre_their_label_next_to_the_checkmark() {
    let mut app = test_app_with_ui();
    let font = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .add(Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec(),
        ));
    app.insert_resource(CupertinoFontRegistry::new().with_system_fonts(font.clone(), font));
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn(Node {
            width: Val::Px(400.0),
            height: Val::Px(800.0),
            ..Node::default()
        })
        .id();
    let menu = menu()
        .item("A label with two lines of text")
        .selected(1)
        .spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    let trigger = menu_part(&mut app, menu, CupertinoControlPart::MenuTrigger);
    activate(&mut app, trigger);
    for _ in 0..20 {
        tick(&mut app, Duration::from_millis(100));
    }

    let text_rect = |entity: Entity| {
        let node = app.world().get::<ComputedNode>(entity).expect("layout");
        let centre = app
            .world()
            .get::<UiGlobalTransform>(entity)
            .expect("layout");
        let min = centre.translation + node.content_box().min;
        let size = app
            .world()
            .get::<TextLayoutInfo>(entity)
            .expect("text")
            .size;
        Rect::from_corners(min, min + size)
    };
    let mut rows = app
        .world()
        .try_query::<(Entity, &CupertinoControlPart)>()
        .expect("parts");
    let mut checks = app
        .world()
        .try_query::<(Entity, &CupertinoMenuCheckGlyph)>()
        .expect("checkmarks");
    for (row, part) in rows.iter(app.world()) {
        let CupertinoControlPart::MenuItem(index) = *part else {
            continue;
        };
        let centre = app
            .world()
            .get::<UiGlobalTransform>(row)
            .expect("layout")
            .translation;
        let height = app
            .world()
            .get::<ComputedNode>(row)
            .expect("layout")
            .size()
            .y;
        let label = text_rect(row);
        let expected = if index == 3 { 66.0 } else { 44.0 };
        assert!(
            (height - expected).abs() <= 1.0,
            "row {index} is {height} high"
        );
        assert!(
            (label.center().y - centre.y).abs() <= 1.0,
            "row {index}: label {label:?}, row centre {centre}"
        );
        if index == 1 {
            let check = checks
                .iter(app.world())
                .find_map(|(entity, check)| (check.0 == index).then_some(entity))
                .expect("checkmark");
            let glyph = text_rect(check);
            assert!(
                glyph.width() > 0.0 && glyph.intersect(label).is_empty(),
                "check {glyph:?}, label {label:?}"
            );
            assert_eq!(
                app.world().get::<TextColor>(check),
                app.world().get::<TextColor>(row)
            );
        }
    }
}

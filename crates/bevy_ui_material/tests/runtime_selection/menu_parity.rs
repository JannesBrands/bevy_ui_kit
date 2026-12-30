//! Menu-system parity tests (md-surfaces WP-5): kind-based width clamp and
//! durations, standard border removal, 16 dp dividers, submenu panels,
//! directional chevrons, portal clamping, and `PopupMenuButton`.

use super::common::shared::{seed_rect, submenu_panel};
use super::common::{
    activate, children_of, current_theme, hit_data, observe_dismissed, pointer, press_pointer,
    root, test_app, tick,
};
use super::descendants;

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::picking::events::PointerOver;
use bevy::prelude::{Node, Vec2};
use bevy::ui::{UiRect, Val};

use bevy::input_focus::{FocusCause, InputFocus, tab_navigation::TabIndex};
use bevy::ui_widgets::MenuFocusState;

use bevy_ui_foundation::{AnchorAlign, OverlayPortal};
use bevy_ui_material::MenuItem as UiMenuItem;
use bevy_ui_material::components::selection::sliders_menus::menu_scaled_padding_dp;
use bevy_ui_material::components::selection::{
    MENU_DIVIDER_HEIGHT_DP, Md3DropdownMenu, Md3DropdownMenuState, Md3Menu, Md3MenuAnchor,
    Md3MenuItem, Md3MenuKind, Md3MenuState, Md3MenuStyle, Md3PopupMenuButton,
};
use bevy_ui_material::core::assets::{Md3ButtonIcon, Md3IconId};
use bevy_ui_material::core::events::{Activate, DismissReason};
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};
use bevy_ui_material::foundations::visual_density::Md3VisualDensity;

fn height_dp(app: &bevy::app::App, entity: Entity) -> f32 {
    match app.world().get::<Node>(entity).expect("node").height {
        Val::Px(height) => height,
        other => panic!("expected px height, got {other:?}"),
    }
}

#[test]
fn popup_kind_clamps_width_standard_borderless_and_opens_faster() {
    // F33/F36/F34: only PopupMenu kind clamps 112–280 dp and opens in
    // 300 ms; Standard style paints no border (Vibrant keeps its outline).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let mut commands = app.world_mut().commands();
    let popup = Md3Menu::new()
        .kind(Md3MenuKind::PopupMenu)
        .items([
            Md3MenuItem::new("a", "Alpha"),
            Md3MenuItem::new("b", "Beta"),
        ])
        .spawn(&mut commands, parent, &theme);
    let anchor = Md3Menu::new()
        .items([
            Md3MenuItem::new("a", "Alpha"),
            Md3MenuItem::new("b", "Beta"),
        ])
        .spawn(&mut commands, parent, &theme);
    let vibrant = Md3Menu::new()
        .style(Md3MenuStyle::Vibrant)
        .item(Md3MenuItem::new("a", "Alpha"))
        .spawn(&mut commands, parent, &theme);
    app.world_mut().flush();

    let popup_node = app.world().get::<Node>(popup).expect("popup node");
    assert_eq!(popup_node.min_width, Val::Px(112.0));
    assert_eq!(popup_node.max_width, Val::Px(280.0));
    assert_eq!(popup_node.border, UiRect::all(Val::Px(0.0)));
    let anchor_node = app.world().get::<Node>(anchor).expect("anchor node");
    assert_eq!(anchor_node.min_width, Val::Auto);
    assert_eq!(anchor_node.max_width, Val::Auto);
    assert_eq!(
        app.world()
            .get::<Node>(vibrant)
            .expect("vibrant node")
            .border,
        UiRect::all(Val::Px(1.0))
    );

    for menu in [popup, anchor] {
        app.world_mut()
            .get_mut::<Md3MenuState>(menu)
            .expect("menu state")
            .open();
    }
    app.update();
    tick(&mut app, Duration::from_millis(150));
    assert!(
        height_dp(&app, popup) > height_dp(&app, anchor) * 1.3,
        "300 ms popup is further open than the 500 ms anchor menu at 150 ms: {} vs {}",
        height_dp(&app, popup),
        height_dp(&app, anchor)
    );
}

#[test]
fn menu_divider_is_a_16dp_box_with_centered_hairline() {
    // F35: built-in dividers occupy a 16 dp box (`popup_menu.dart:44,115`).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .items([
                Md3MenuItem::new("a", "Alpha").divider_after(),
                Md3MenuItem::new("b", "Beta"),
            ])
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let divider_box = children_of(&app, menu)
        .into_iter()
        .find(|child| {
            app.world().get::<UiMenuItem>(*child).is_none()
                && matches!(
                    app.world().get::<Node>(*child).map(|node| node.height),
                    Some(Val::Px(height)) if (height - MENU_DIVIDER_HEIGHT_DP).abs() < 1e-3
                )
        })
        .expect("16 dp divider box");
    let hairline = children_of(&app, divider_box)[0];
    assert_eq!(
        app.world().get::<Node>(hairline).expect("hairline").height,
        Val::Px(1.0)
    );
}

/// Spawns an opened menu with one submenu entry; returns (menu, row).
fn spawn_submenu_menu(app: &mut bevy::app::App, rtl: bool) -> (Entity, Entity) {
    if rtl {
        app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    }
    let parent = root(app);
    let theme = current_theme(app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(
                Md3MenuItem::new("share", "Share")
                    .submenu_items([Md3MenuItem::new("link", "Copy link")]),
            )
            .item(Md3MenuItem::new("open", "Open"))
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let row = children_of(app, menu)
        .into_iter()
        .find(|child| app.world().get::<UiMenuItem>(*child).is_some())
        .expect("first row");
    (menu, row)
}

#[test]
fn submenu_hover_opens_panel_beside_row() {
    // F37: hovering a submenu entry spawns its panel as a nested menu.
    let mut app = test_app();
    let (menu, row) = spawn_submenu_menu(&mut app, false);
    app.world_mut().trigger(PointerOver {
        entity: row,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();

    let panel = submenu_panel(&mut app, menu).expect("submenu panel spawned on hover");
    let panel_state = app.world().get::<Md3MenuState>(panel).expect("panel state");
    assert!(panel_state.is_open());
    assert_eq!(panel_state.items.len(), 1);
    assert_eq!(panel_state.items[0].label, "Copy link");
    let parent_state = app.world().get::<Md3MenuState>(menu).expect("parent state");
    assert_eq!(parent_state.submenu_depth(), 1);
    assert_eq!(parent_state.active_submenu(), Some(0));
}

#[test]
fn submenu_panel_positions_right_in_ltr_and_left_in_rtl() {
    // F37: the panel hangs beside the row (right in LTR, mirrored in RTL).
    for rtl in [false, true] {
        let mut app = test_app();
        let (menu, row) = spawn_submenu_menu(&mut app, rtl);
        app.world_mut().trigger(PointerOver {
            entity: row,
            pointer: pointer(),
            hit: hit_data(),
        });
        app.update();
        let panel = submenu_panel(&mut app, menu).expect("submenu panel");
        // Host viewport [0,1000]x[0,800]; menu/row at (500,200)/(500,144),
        // menu and row span x 360..640; panel 200 wide.
        let host = app
            .world()
            .get::<bevy::ecs::hierarchy::ChildOf>(menu)
            .expect("menu host")
            .parent();
        seed_rect(
            &mut app,
            host,
            Vec2::new(500.0, 400.0),
            Vec2::new(1000.0, 800.0),
        );
        seed_rect(
            &mut app,
            menu,
            Vec2::new(500.0, 200.0),
            Vec2::new(280.0, 160.0),
        );
        seed_rect(
            &mut app,
            row,
            Vec2::new(500.0, 144.0),
            Vec2::new(280.0, 48.0),
        );
        seed_rect(&mut app, panel, Vec2::new(0.0, 0.0), Vec2::new(200.0, 48.0));
        app.update();

        let node = app.world().get::<Node>(panel).expect("panel node");
        // WP-28-1/F-18: the submenu panel is an OverlayPortal anchored to
        // the row (row spans x 360..640, top 120) and shifted up by the
        // menu's 8 dp top padding so its first entry aligns with the row
        // (`menu_anchor.dart:2118-2125,4231`).
        let expected_left = if rtl { 160.0 } else { 640.0 };
        assert_eq!(node.left, Val::Px(expected_left), "rtl={rtl}");
        assert_eq!(node.top, Val::Px(112.0), "rtl={rtl}");
    }
}

#[test]
fn submenu_chevron_mirrors_in_rtl() {
    // F37: the submenu affordance is directional (arrow_right mirrored).
    for (rtl, expected) in [
        (false, Md3IconId::ChevronRight),
        (true, Md3IconId::ChevronLeft),
    ] {
        let mut app = test_app();
        if rtl {
            app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
        }
        let parent = root(&mut app);
        let theme = current_theme(&app);
        let menu = {
            let mut commands = app.world_mut().commands();
            Md3Menu::new()
                .item(Md3MenuItem::new("share", "Share").submenu())
                .opened()
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let row = children_of(&app, menu)[0];
        let chevron = children_of(&app, row)
            .into_iter()
            .filter_map(|child| app.world().get::<Md3ButtonIcon>(child))
            .map(|icon| icon.icon.clone())
            .find(|icon| matches!(icon, Md3IconId::ChevronRight | Md3IconId::ChevronLeft));
        assert_eq!(chevron, Some(expected), "rtl={rtl}");
    }
}

#[test]
fn entity_anchored_portal_clamps_panel_at_right_edge() {
    // F32: an entity-anchored menu near the right edge is shifted back
    // inside the parent rect by the foundation portal (8 dp margin).
    let mut app = test_app();
    let parent = root(&mut app);
    let anchor = {
        let mut commands = app.world_mut().commands();
        commands.spawn(Node::default()).id()
    };
    app.world_mut().flush();
    // Reparent anchor under root with a seeded rect at the right edge.
    app.world_mut()
        .entity_mut(anchor)
        .insert(bevy::ecs::hierarchy::ChildOf(parent));
    seed_rect(
        &mut app,
        parent,
        Vec2::new(400.0, 300.0),
        Vec2::new(800.0, 600.0),
    );
    seed_rect(
        &mut app,
        anchor,
        Vec2::new(750.0, 100.0),
        Vec2::new(100.0, 40.0),
    );

    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(Md3MenuItem::new("a", "Alpha"))
            .dropdown(anchor)
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    seed_rect(&mut app, menu, Vec2::new(0.0, 0.0), Vec2::new(280.0, 200.0));
    app.update();
    app.update();

    let node = app.world().get::<Node>(menu).expect("menu node");
    // Anchor left edge at global 700; panel 280 wide clamped to 800-8-280.
    assert_eq!(node.left, Val::Px(512.0));
    assert_eq!(node.top, Val::Px(120.0));
}

#[test]
fn popup_menu_button_toggles_popup_kind_menu() {
    // M03: the composite spawns a popup-kind menu toggled by its button.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (button, menu) = {
        let mut commands = app.world_mut().commands();
        Md3PopupMenuButton::new()
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let node = app.world().get::<Node>(menu).expect("menu node");
    assert_eq!(node.max_width, Val::Px(280.0), "popup kind clamp");
    assert!(
        !app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open()
    );

    app.world_mut().trigger(Activate { entity: button });
    app.update();
    assert!(
        app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open(),
        "button activation opens the popup menu"
    );

    app.world_mut().trigger(Activate { entity: button });
    app.update();
    assert!(
        !app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open(),
        "second activation closes it"
    );
}

#[test]
fn menu_anchor_state_defaults_and_builder_match_flutter() {
    // WP-11/M16: Flutter `MenuAnchor` defaults (`menu_anchor.dart:260,264,297`):
    // crossAxisUnconstrained=true, anchorTapClosesMenu=false,
    // alignmentOffset=Offset.zero.
    let new = Md3MenuState::new();
    assert!(new.cross_axis_unconstrained);
    assert!(!new.anchor_tap_closes_menu);
    assert_eq!(new.alignment_offset, Vec2::ZERO);
    // `Default` must reproduce `new()` (a derived default would flip
    // `cross_axis_unconstrained` to false).
    assert_eq!(Md3MenuState::default(), new);
    assert!(Md3Menu::default().state().cross_axis_unconstrained);

    let built = Md3Menu::new()
        .cross_axis_unconstrained(false)
        .anchor_tap_closes_menu(true)
        .alignment_offset(Vec2::new(6.0, 3.0))
        .state();
    assert!(!built.cross_axis_unconstrained);
    assert!(built.anchor_tap_closes_menu);
    assert_eq!(built.alignment_offset, Vec2::new(6.0, 3.0));

    // Directional offset: dx mirrors under RTL
    // (`menu_anchor.dart:3446-3456`), on top of the physical `offset`.
    let mut state = Md3MenuState::new();
    state.alignment_offset = Vec2::new(10.0, 4.0);
    state.offset = Vec2::new(2.0, 1.0);
    assert_eq!(
        state.effective_alignment_offset(LayoutDirection::Ltr),
        Vec2::new(10.0, 4.0)
    );
    assert_eq!(
        state.effective_alignment_offset(LayoutDirection::Rtl),
        Vec2::new(-10.0, 4.0)
    );
    assert_eq!(
        state.effective_offset(LayoutDirection::Ltr),
        Vec2::new(12.0, 5.0)
    );
    assert_eq!(
        state.effective_offset(LayoutDirection::Rtl),
        Vec2::new(-8.0, 5.0)
    );

    // Compatibility wrapper (density 0): Flutter `_scaledPadding`
    // geometries 12 / 8 / 8 (`menu_anchor.dart:4211-4220`).
    assert_eq!(menu_scaled_padding_dp(12.0, 0.8), 12.0);
    assert_eq!(menu_scaled_padding_dp(12.0, 1.5), 10.0);
    assert_eq!(menu_scaled_padding_dp(12.0, 3.0), 8.0);
}

#[test]
fn menu_row_padding_uses_density_and_text_scale_like_flutter() {
    // WP-11/M14: at spawn the row padding resolves through the
    // foundation `_scaledPadding` formula with the theme density
    // (`menu_anchor.dart:4196-4225`): compact density (-2/-2) floors
    // the 12 dp base at `_kMenuViewPadding` 8 dp, scale 1.5 lerps
    // 12 -> 8 yielding 10 dp.
    let mut app = test_app();
    let parent = root(&mut app);

    let spawn_row_padding = |app: &mut bevy::app::App, theme: &Md3Theme| {
        let menu = {
            let mut commands = app.world_mut().commands();
            Md3Menu::new()
                .item(Md3MenuItem::new("a", "Alpha"))
                .spawn(&mut commands, parent, theme)
        };
        app.world_mut().flush();
        let row = children_of(app, menu)
            .into_iter()
            .find(|child| app.world().get::<UiMenuItem>(*child).is_some())
            .expect("menu row");
        let node = app.world().get::<Node>(row).expect("row node");
        (node.padding.left, node.padding.right)
    };

    let cases: [(Md3VisualDensity, f32, f32); 4] = [
        (Md3VisualDensity::STANDARD, 1.0, 12.0),
        (Md3VisualDensity::STANDARD, 0.8, 12.0),
        (Md3VisualDensity::STANDARD, 1.5, 10.0),
        (Md3VisualDensity::COMPACT, 1.0, 8.0),
    ];
    for (density, scale, expected) in cases {
        let mut theme = Md3Theme::default();
        theme.visual_density = density;
        theme.set_text_scale(scale);
        let (left, right) = spawn_row_padding(&mut app, &theme);
        assert_eq!(left, Val::Px(expected), "density {density:?} scale {scale}");
        assert_eq!(
            right,
            Val::Px(expected),
            "density {density:?} scale {scale}"
        );
    }
}

#[test]
fn constrained_menu_panel_caps_width_at_anchor() {
    // WP-11/M16: `crossAxisUnconstrained=false` caps the panel Node at
    // the anchor width (tight); the default unconstrained panel keeps
    // only the anchor-width floor and no maximum (`menu_anchor.dart:264`).
    let mut app = test_app();
    let parent = root(&mut app);
    let anchor = {
        let mut commands = app.world_mut().commands();
        commands.spawn(Node::default()).id()
    };
    app.world_mut().flush();
    app.world_mut()
        .entity_mut(anchor)
        .insert(bevy::ecs::hierarchy::ChildOf(parent));
    seed_rect(
        &mut app,
        parent,
        Vec2::new(400.0, 300.0),
        Vec2::new(800.0, 600.0),
    );
    seed_rect(
        &mut app,
        anchor,
        Vec2::new(750.0, 100.0),
        Vec2::new(180.0, 40.0),
    );

    let theme = current_theme(&app);
    let constrained = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(Md3MenuItem::new("a", "Alpha"))
            .dropdown(anchor)
            .cross_axis_unconstrained(false)
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    let unconstrained = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(Md3MenuItem::new("a", "Alpha"))
            .dropdown(anchor)
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    seed_rect(
        &mut app,
        constrained,
        Vec2::new(0.0, 0.0),
        Vec2::new(280.0, 200.0),
    );
    seed_rect(
        &mut app,
        unconstrained,
        Vec2::new(0.0, 0.0),
        Vec2::new(280.0, 200.0),
    );
    app.update();
    app.update();

    let constrained_node = app.world().get::<Node>(constrained).expect("node");
    assert_eq!(constrained_node.max_width, Val::Px(180.0));
    assert_eq!(constrained_node.min_width, Val::Px(180.0));
    let unconstrained_node = app.world().get::<Node>(unconstrained).expect("node");
    assert_eq!(unconstrained_node.max_width, Val::Auto);
    assert_eq!(unconstrained_node.min_width, Val::Px(180.0));
}

#[test]
fn menu_portal_offset_mirrors_in_rtl() {
    // WP-11/M16 + re-audit F11 (entity path): the portal placement
    // follows the directional start edge and negation of
    // `alignmentOffset.dx` under RTL (`menu_anchor.dart:3446-3456`),
    // at spawn and on runtime state changes.
    for rtl in [false, true] {
        let mut app = test_app();
        if rtl {
            app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
        }
        let parent = root(&mut app);
        let anchor = {
            let mut commands = app.world_mut().commands();
            commands.spawn(Node::default()).id()
        };
        app.world_mut().flush();
        app.world_mut()
            .entity_mut(anchor)
            .insert(bevy::ecs::hierarchy::ChildOf(parent));
        let theme = current_theme(&app);
        let expected = |dx: f32| {
            (
                if rtl {
                    AnchorAlign::End
                } else {
                    AnchorAlign::Start
                },
                Vec2::new(if rtl { -dx } else { dx }, 5.0),
            )
        };
        let menu = {
            let mut commands = app.world_mut().commands();
            Md3Menu::new()
                .item(Md3MenuItem::new("a", "Alpha"))
                .dropdown(anchor)
                .alignment_offset(Vec2::new(10.0, 5.0))
                .opened()
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();

        let placement_of = |app: &bevy::app::App| {
            app.world()
                .get::<OverlayPortal>(menu)
                .expect("portal")
                .anchor_placement
                .expect("placement")
        };
        let (align, offset) = expected(10.0);
        let placement = placement_of(&app);
        assert_eq!(placement.align, align, "rtl={rtl}");
        assert_eq!(placement.offset, offset, "rtl={rtl}");

        app.world_mut()
            .get_mut::<Md3MenuState>(menu)
            .expect("menu state")
            .alignment_offset = Vec2::new(20.0, 5.0);
        app.update();
        let placement = placement_of(&app);
        assert_eq!(placement.offset, expected(20.0).1, "rtl={rtl} runtime");
    }
}

/// Spawns a trigger + dropdown-anchored menu for the anchor-tap matrix.
fn spawn_anchor_tap_menu(
    app: &mut bevy::app::App,
    parent: Entity,
    closes: bool,
    open: bool,
) -> (Entity, Entity) {
    let theme = current_theme(app);
    let trigger = {
        let mut commands = app.world_mut().commands();
        commands.spawn(Node::default()).id()
    };
    app.world_mut().flush();
    app.world_mut()
        .entity_mut(trigger)
        .insert(bevy::ecs::hierarchy::ChildOf(parent));
    let mut builder = Md3Menu::new()
        .item(Md3MenuItem::new("a", "Alpha"))
        .dropdown(trigger)
        .anchor_tap_closes_menu(closes);
    if open {
        builder = builder.opened();
    }
    let menu = {
        let mut commands = app.world_mut().commands();
        builder.spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    (trigger, menu)
}

#[test]
fn anchor_tap_closes_menu_only_when_enabled() {
    // WP-11/M16: `anchorTapClosesMenu` (default false,
    // `menu_anchor.dart:260,330-355`): an anchor tap closes an open
    // menu only when enabled and never opens a closed one. Toggling
    // stays with the trigger's own activation handler.
    let mut app = test_app();
    let parent = root(&mut app);
    let cases = [
        (true, true, false),
        (true, false, false),
        (false, true, true),
        (false, false, false),
    ];
    for (closes, initially_open, expected_open) in cases {
        let (trigger, menu) = spawn_anchor_tap_menu(&mut app, parent, closes, initially_open);
        app.world_mut().trigger(Activate { entity: trigger });
        app.update();
        assert_eq!(
            app.world()
                .get::<Md3MenuState>(menu)
                .expect("menu state")
                .is_open(),
            expected_open,
            "closes={closes} initially_open={initially_open}"
        );
    }

    // Runtime flips are honoured: the observer reads the flag at
    // activation time.
    let (trigger, menu) = spawn_anchor_tap_menu(&mut app, parent, false, true);
    app.world_mut()
        .get_mut::<Md3MenuState>(menu)
        .expect("menu state")
        .anchor_tap_closes_menu = true;
    app.world_mut().trigger(Activate { entity: trigger });
    app.update();
    assert!(
        !app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open(),
        "runtime-enabled anchor tap closes"
    );
}

/// Moves keyboard focus to `entity` (the `InputFocus` half of a click
/// or Tab press in a full app).
fn set_focus(app: &mut bevy::app::App, entity: Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
}

/// Spawns a focusable entity outside every menu under `parent`.
fn outside_entity(app: &mut bevy::app::App, parent: Entity) -> Entity {
    let entity = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((
                TabIndex(0),
                Node::default(),
                bevy::ecs::hierarchy::ChildOf(parent),
            ))
            .id()
    };
    app.world_mut().flush();
    entity
}

#[test]
fn popup_menu_opening_acquires_focus_and_focus_loss_closes_outside_click() {
    // WP-A01/A01: opening a PopupMenu mirrors `Md3MenuState.open` into
    // native `MenuFocusState::Opening(First)`; `menu_acquire_focus`
    // focuses the first enabled row and settles on `Open`, and the
    // native focus-loss close then dismisses with `OutsideClick`
    // (Flutter `TapRegion.onTapOutside` → `close()`,
    // `menu_anchor.dart:3867`) — previously the state stayed `Closed`
    // forever and an outside tap never closed the menu.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .kind(Md3MenuKind::PopupMenu)
            .items([
                Md3MenuItem::new("a", "Alpha").disabled(),
                Md3MenuItem::new("b", "Beta"),
                Md3MenuItem::new("c", "Gamma"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    assert_eq!(
        app.world().get::<MenuFocusState>(menu),
        Some(&MenuFocusState::Closed),
        "a closed popup starts in the native Closed state"
    );
    let rows: Vec<Entity> = children_of(&app, menu)
        .into_iter()
        .filter(|child| app.world().get::<UiMenuItem>(*child).is_some())
        .collect();
    let dismissals = observe_dismissed(&mut app, menu);

    app.world_mut()
        .get_mut::<Md3MenuState>(menu)
        .expect("menu state")
        .open();
    app.update();
    assert_eq!(
        app.world().get::<MenuFocusState>(menu),
        Some(&MenuFocusState::Open),
        "native acquire settles Opening -> Open within the opening frame"
    );
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(rows[1]),
        "focus lands on the first enabled row (the disabled row is skipped)"
    );
    assert!(
        app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open()
    );
    assert!(
        dismissals.lock().expect("dismiss log").is_empty(),
        "opening emits no dismissal"
    );

    // Focus loss (an outside click/tab in a full app) closes through
    // the native path exactly once.
    let outside = outside_entity(&mut app, parent);
    set_focus(&mut app, outside);
    app.update();
    app.update();
    assert!(
        !app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open(),
        "focus loss closes the popup"
    );
    assert_eq!(
        app.world().get::<MenuFocusState>(menu),
        Some(&MenuFocusState::Closed)
    );
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::OutsideClick],
        "the focus-loss close reports OutsideClick exactly once"
    );
}

#[test]
fn entity_anchored_menu_anchor_menu_acquires_focus_on_open() {
    // WP-A01: the default MenuAnchor kind behaves like PopupMenu when
    // it is an actual popup (entity/cursor anchored): a spawn-opened
    // panel acquires focus on its first row in the first frame.
    // (`Parent`-anchored inline previews stay `Closed` so gallery
    // stand-ins never steal focus.)
    let mut app = test_app();
    let parent = root(&mut app);
    let trigger = outside_entity(&mut app, parent);
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
            ])
            .anchor(Md3MenuAnchor::Entity(trigger))
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let row = children_of(&app, menu)
        .into_iter()
        .find(|child| app.world().get::<UiMenuItem>(*child).is_some())
        .expect("first row");

    app.update();
    assert_eq!(
        app.world().get::<MenuFocusState>(menu),
        Some(&MenuFocusState::Open)
    );
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(row));
    assert!(
        app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open(),
        "the spawn-opened panel stays open with focus inside"
    );
}

#[test]
fn dropdown_menu_keeps_field_focus_and_focus_loss_closes_outside_click() {
    // WP-A01: a DropdownMenu keeps keyboard focus in its text field
    // while open (Flutter `DropdownMenu` holds the field `FocusNode`
    // under the `MenuAnchor` panel, `dropdown_menu.dart:1288,1416`),
    // so it must not enter native `Opening`/`Open` phasing — the
    // native focus-loss close (focus must be inside the popup) would
    // shut it immediately. Instead the crate watches focus loss from
    // the anchor subtree and closes with `OutsideClick`.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Select")
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let (field, menu) = {
        let state = app
            .world()
            .get::<Md3DropdownMenuState>(dropdown)
            .expect("dropdown state");
        (state.field, state.menu)
    };
    let caret = descendants(&app, dropdown)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<bevy::prelude::Text>(*entity)
                .is_some_and(|text| text.0 == "\u{E5C5}")
        })
        .expect("dropdown caret");
    let dismissals = observe_dismissed(&mut app, menu);

    set_focus(&mut app, field);
    activate(&mut app, caret);
    app.update();
    assert!(
        app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open(),
        "the dropdown panel opens over the focused field"
    );
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(field),
        "focus stays in the text field while the panel is open"
    );
    assert_eq!(
        app.world().get::<MenuFocusState>(menu),
        Some(&MenuFocusState::Closed),
        "dropdown kind never enters the native focus-acquiring states"
    );

    // Focus leaving the anchor subtree (Tab/click elsewhere) closes.
    let outside = outside_entity(&mut app, parent);
    set_focus(&mut app, outside);
    app.update();
    app.update();
    assert!(
        !app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open(),
        "focus loss from the field closes the dropdown panel"
    );
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::OutsideClick]
    );
}

#[test]
fn dropdown_menu_outside_pointer_press_closes_but_anchor_press_does_not() {
    // WP-A01/Flutter `TapRegion.onTapOutside` (`menu_anchor.dart:3867`):
    // a pointer press on the field/anchor is inside the menu scope and
    // keeps an open dropdown open; a press anywhere else closes it
    // with `OutsideClick` without consuming the press.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Select")
            .items([Md3MenuItem::new("a", "Alpha")])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let (field, menu) = {
        let state = app
            .world()
            .get::<Md3DropdownMenuState>(dropdown)
            .expect("dropdown state");
        (state.field, state.menu)
    };
    let caret = descendants(&app, dropdown)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<bevy::prelude::Text>(*entity)
                .is_some_and(|text| text.0 == "\u{E5C5}")
        })
        .expect("dropdown caret");
    let dismissals = observe_dismissed(&mut app, menu);

    activate(&mut app, caret);
    assert!(
        app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open()
    );

    press_pointer(&mut app, field);
    assert!(
        app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open(),
        "a press on the anchor field is inside the menu scope"
    );

    let outside = outside_entity(&mut app, parent);
    press_pointer(&mut app, outside);
    assert!(
        !app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open(),
        "an outside press closes the dropdown panel"
    );
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::OutsideClick]
    );
}

#[test]
fn popup_rows_paint_hover_and_pressed_state_layers() {
    use bevy::color::Alpha as _;
    // Flutter popup rows are plain InkWells: hovering paints the
    // theme hover colour (`onSurface` 4 %), pressing paints the
    // highlight/splash stack. The kit rows carried no fill at all.
    let mut app = test_app();
    app.world_mut()
        .init_resource::<bevy::asset::Assets<bevy_ui_material::Md3RippleMaterial>>();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (_button, menu) = {
        let mut commands = app.world_mut().commands();
        Md3PopupMenuButton::new()
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    app.world_mut()
        .get_mut::<Md3MenuState>(menu)
        .expect("menu state")
        .open();
    app.update();
    let rows: Vec<_> = children_of(&app, menu)
        .into_iter()
        .filter(|child| app.world().get::<UiMenuItem>(*child).is_some())
        .collect();
    assert_eq!(rows.len(), 2, "two rows spawned");
    let row = rows[0];
    // Rows paint hover/pressed through the ripple runtime's stacked
    // channels (plain InkWell ink for popup rows), not a flat fill:
    // the row background stays transparent and the material's state
    // alpha carries the layer.
    let material_of = |app: &bevy::app::App, entity: Entity| {
        use bevy::asset::Assets;
        use bevy::ui_render::prelude::MaterialNode;
        use bevy_ui_material::Md3RippleMaterial;
        let handle = app
            .world()
            .get::<MaterialNode<Md3RippleMaterial>>(entity)
            .expect("row ripple material")
            .0
            .id();
        app.world()
            .resource::<Assets<Md3RippleMaterial>>()
            .get(handle)
            .expect("fed material")
            .clone()
    };
    let idle = material_of(&app, rows[1]).state_alpha;
    assert!(
        idle.abs() < 1.0e-6,
        "idle row paints no state layer ({idle})"
    );
    assert!(
        app.world()
            .get::<bevy::prelude::BackgroundColor>(row)
            .expect("row background")
            .0
            .alpha()
            < 1.0e-6,
        "row carries no flat fill"
    );

    app.world_mut()
        .get_mut::<Md3InteractionState>(row)
        .expect("row interaction")
        .hovered = true;
    tick(&mut app, Duration::from_millis(60));
    let hovered = material_of(&app, row).state_alpha;
    // The opening-focused first row stacks its 12% focus layer under
    // the 4% hover layer (composed 0.155), above the idle row.
    assert!(
        hovered > idle && hovered < 0.25,
        "hovered row paints hover over its focus layer ({hovered} over idle {idle})"
    );

    app.world_mut()
        .get_mut::<Md3InteractionState>(row)
        .expect("row interaction")
        .pressed = true;
    app.world_mut().entity_mut(row).insert(bevy::ui::Pressed);
    app.world_mut()
        .entity_mut(row)
        .insert(bevy::picking::hover::PickingInteraction::Pressed);
    app.world_mut().flush();
    tick(&mut app, Duration::from_millis(250));
    let pressed_material = material_of(&app, row);
    assert!(
        pressed_material.state_alpha > hovered,
        "pressed layer ({}) is stronger than hover ({hovered})",
        pressed_material.state_alpha
    );
    assert!(
        pressed_material.ripple_alpha_progress > 0.0,
        "pressed row runs its splash"
    );
}

#[test]
fn dropdown_menu_panel_opens_and_closes_instantly() {
    // Flutter `DropdownMenu` builds its `MenuAnchor` without
    // `animated: true` (`dropdown_menu.dart:1316`, `menu_anchor.dart:286`):
    // the panel is fully settled in the first frame after opening, and
    // gone in the first frame after closing — no 500 ms height run.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([
                Md3MenuItem::new("Apple", "Apple"),
                Md3MenuItem::new("Banana", "Banana"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let menu = app
        .world()
        .get::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .menu;
    let caret = descendants(&app, dropdown)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<bevy::prelude::Text>(*entity)
                .is_some_and(|text| text.0 == "\u{E5C5}")
        })
        .expect("dropdown caret");

    activate(&mut app, caret);
    app.update();
    app.update();
    assert!(
        app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open()
    );
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").height,
        Val::Auto,
        "panel settles in the first frame (no opening animation run)"
    );

    app.world_mut()
        .get_mut::<Md3MenuState>(menu)
        .expect("menu state")
        .close();
    app.update();
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").height,
        Val::Auto,
        "panel closes in the first frame"
    );
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").display,
        bevy::ui::Display::None,
        "closed panel unmounts immediately"
    );
}

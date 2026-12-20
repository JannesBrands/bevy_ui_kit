//! Menu keyboard/escape/outside-tap behaviour (md-surfaces WP-21-3):
//! M1 directional-arrow submenu entry/exit, M2 Escape closing the
//! whole panel chain with anchor focus restore, and M3 outside taps
//! on non-focusable surfaces closing popup-kind menus.
//!
//! Flutter references: `material/menu_anchor.dart` directional
//! traversal (`:2421-2465`), `DismissIntent` → root close
//! (`widgets/raw_menu_anchor.dart:1127`), and `TapRegion.onTapOutside`
//! (`menu_anchor.dart:3864-3869`, `popup_menu.dart:1004-1007`).

use super::common::{
    children_of, current_theme, hit_data, keyboard_input, observe_dismissed,
    observe_menu_cancelled, pointer, root, test_app,
};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::picking::events::{PointerOver, PointerPress};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;
use bevy::ui_widgets::MenuEvent;

use bevy_ui_material::MenuItem as UiMenuItem;
use bevy_ui_material::components::selection::{
    Md3Menu, Md3MenuAnchor, Md3MenuItem, Md3MenuKind, Md3MenuState, Md3SubmenuPanel,
};
use bevy_ui_material::core::a11y::Md3KeyboardDismissed;
use bevy_ui_material::core::events::DismissReason;
use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};

/// Spawns an entity-anchored root menu with a plain entry and a
/// submenu entry whose first child is disabled; returns
/// `(anchor, menu, plain_row, submenu_row)`.
fn spawn_chain_menu(app: &mut App) -> (Entity, Entity, Entity, Entity) {
    let parent = root(app);
    let anchor = app.world_mut().spawn(Node::default()).id();
    let theme = current_theme(app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .anchor(Md3MenuAnchor::Entity(anchor))
            .item(Md3MenuItem::new("open", "Open"))
            .item(Md3MenuItem::new("share", "Share").submenu_items([
                Md3MenuItem::new("disabled-child", "Disabled").disabled(),
                Md3MenuItem::new("copy", "Copy link"),
                Md3MenuItem::new("send", "Send"),
            ]))
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let rows: Vec<Entity> = children_of(app, menu)
        .into_iter()
        .filter(|child| app.world().get::<UiMenuItem>(*child).is_some())
        .collect();
    (anchor, menu, rows[0], rows[1])
}

/// Finds the submenu panel spawned for `menu`, if any.
fn submenu_panel(app: &mut App, menu: Entity) -> Option<Entity> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<(Entity, &Md3SubmenuPanel), With<Md3SubmenuPanel>>();
    query
        .iter(world)
        .find(|(_, panel)| panel.parent_menu == menu)
        .map(|(entity, _)| entity)
}

/// Rows of `menu` in spawn order (menu items only, no dividers here).
fn menu_rows(app: &App, menu: Entity) -> Vec<Entity> {
    children_of(app, menu)
        .into_iter()
        .filter(|child| app.world().get::<UiMenuItem>(*child).is_some())
        .collect()
}

fn set_focus(app: &mut App, entity: Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
}

fn focused(app: &App) -> Option<Entity> {
    app.world().resource::<InputFocus>().get()
}

/// Fires one focused-input arrow press on `entity`, the channel the
/// native `MenuPlugin` key handler and the Md3 row observer share.
fn focused_arrow(app: &mut App, entity: Entity, key: KeyCode) {
    let logical = match key {
        KeyCode::ArrowRight => Key::ArrowRight,
        KeyCode::ArrowLeft => Key::ArrowLeft,
        _ => Key::Character("".into()),
    };
    app.world_mut().trigger(FocusedInput::new(
        entity,
        keyboard_input(key, logical),
        Entity::PLACEHOLDER,
    ));
}

fn press_on(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
}

#[test]
fn arrow_right_enters_submenu_and_focuses_first_enabled_item() {
    // M1: `TraversalDirection.right` on a submenu entry (LTR) opens
    // the panel and focuses its first item (`menu_anchor.dart:2453-2465`).
    let mut app = test_app();
    let (_anchor, menu, _plain_row, submenu_row) = spawn_chain_menu(&mut app);
    set_focus(&mut app, submenu_row);

    focused_arrow(&mut app, submenu_row, KeyCode::ArrowRight);
    app.update();
    app.update();

    let panel = submenu_panel(&mut app, menu).expect("submenu panel opened by ArrowRight");
    let child_rows = menu_rows(&app, panel);
    assert_eq!(
        focused(&app),
        Some(child_rows[1]),
        "focus lands on the first *enabled* submenu item (Copy link)"
    );
}

#[test]
fn arrow_left_exits_submenu_and_refocuses_parent_row() {
    // M1: `TraversalDirection.left` inside a submenu (LTR) closes the
    // panel and refocuses the parent submenu button
    // (`menu_anchor.dart:2421-2448`).
    let mut app = test_app();
    let (_anchor, menu, _plain_row, submenu_row) = spawn_chain_menu(&mut app);
    set_focus(&mut app, submenu_row);
    focused_arrow(&mut app, submenu_row, KeyCode::ArrowRight);
    app.update();
    app.update();
    let panel = submenu_panel(&mut app, menu).expect("submenu panel");
    let child_row = menu_rows(&app, panel)[1];
    assert_eq!(focused(&app), Some(child_row));

    focused_arrow(&mut app, child_row, KeyCode::ArrowLeft);
    app.update();

    assert!(
        submenu_panel(&mut app, menu).is_none(),
        "ArrowLeft despawns the submenu panel"
    );
    assert_eq!(
        focused(&app),
        Some(submenu_row),
        "focus returns to the parent submenu row"
    );
    assert!(
        app.world().get::<Md3MenuState>(menu).expect("menu").open,
        "the root menu stays open after leaving the submenu"
    );
}

#[test]
fn rtl_mirrors_submenu_entry_and_exit_arrows() {
    // M1 under RTL: panels hang on the left, so ArrowLeft enters and
    // ArrowRight exits (`menu_anchor.dart:2421-2425,2453-2457`).
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    let (_anchor, menu, _plain_row, submenu_row) = spawn_chain_menu(&mut app);
    set_focus(&mut app, submenu_row);

    focused_arrow(&mut app, submenu_row, KeyCode::ArrowRight);
    app.update();
    assert!(
        submenu_panel(&mut app, menu).is_none(),
        "RTL ArrowRight does not enter the submenu"
    );

    focused_arrow(&mut app, submenu_row, KeyCode::ArrowLeft);
    app.update();
    app.update();
    let panel = submenu_panel(&mut app, menu).expect("RTL ArrowLeft enters the submenu");
    let child_row = menu_rows(&app, panel)[1];
    assert_eq!(focused(&app), Some(child_row));

    focused_arrow(&mut app, child_row, KeyCode::ArrowRight);
    app.update();
    assert!(
        submenu_panel(&mut app, menu).is_none(),
        "RTL ArrowRight exits"
    );
    assert_eq!(focused(&app), Some(submenu_row));
}

#[test]
fn arrow_keys_without_submenu_do_not_open_panels() {
    // M1 root guards: a plain entry ignores ArrowRight, and the
    // exit arrow in the root menu is a no-op (Flutter root tests,
    // `menu_anchor_test.dart` directional traversal).
    let mut app = test_app();
    let (_anchor, menu, plain_row, _submenu_row) = spawn_chain_menu(&mut app);
    set_focus(&mut app, plain_row);

    focused_arrow(&mut app, plain_row, KeyCode::ArrowRight);
    focused_arrow(&mut app, plain_row, KeyCode::ArrowLeft);
    app.update();

    assert!(submenu_panel(&mut app, menu).is_none());
    assert!(app.world().get::<Md3MenuState>(menu).expect("menu").open);
}

#[test]
fn hover_opening_submenu_keeps_focus_on_parent_row() {
    // M1 boundary: hover (and activation) opens keep keyboard focus
    // on the submenu button, as in Flutter's SubmenuButton tests —
    // only the directional-arrow entry moves focus into the panel.
    let mut app = test_app();
    let (_anchor, menu, _plain_row, submenu_row) = spawn_chain_menu(&mut app);
    set_focus(&mut app, submenu_row);

    app.world_mut().trigger(PointerOver {
        entity: submenu_row,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    app.update();

    assert!(
        submenu_panel(&mut app, menu).is_some(),
        "hover opens the panel"
    );
    assert_eq!(
        focused(&app),
        Some(submenu_row),
        "hover does not steal keyboard focus into the panel"
    );
}

#[test]
fn escape_closes_whole_chain_and_restores_anchor_focus() {
    // M2: Escape inside a submenu closes every panel in the chain
    // and returns focus to the root anchor button (Flutter
    // `DismissMenuAction` → root `handleCloseRequest`,
    // `raw_menu_anchor.dart:1127`; anchor focus restore,
    // `menu_anchor.dart:737-743`).
    let mut app = test_app();
    let (anchor, menu, _plain_row, submenu_row) = spawn_chain_menu(&mut app);
    app.world_mut().trigger(PointerOver {
        entity: submenu_row,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    app.world_mut().flush();
    let panel = submenu_panel(&mut app, menu).expect("hover-opened panel");
    let child_row = menu_rows(&app, panel)[2];
    set_focus(&mut app, child_row);

    let root_dismissals = observe_dismissed(&mut app, menu);
    let panel_dismissals = observe_dismissed(&mut app, panel);
    let root_cancelled = observe_menu_cancelled(&mut app, menu);

    app.world_mut()
        .trigger(Md3KeyboardDismissed { entity: child_row });
    app.update();
    app.update();

    assert!(
        !app.world().get::<Md3MenuState>(menu).expect("menu").open,
        "Escape closes the root menu, not only the deepest panel"
    );
    assert!(
        app.world().get::<Md3MenuState>(panel).is_none(),
        "the closed chain's submenu panel is despawned by the sync"
    );
    assert_eq!(
        *root_dismissals.lock().expect("dismiss log"),
        vec![DismissReason::Escape]
    );
    assert_eq!(
        *panel_dismissals.lock().expect("dismiss log"),
        vec![DismissReason::Escape]
    );
    assert_eq!(
        *root_cancelled.lock().expect("cancel log"),
        vec![menu],
        "exactly one cancellation per surface"
    );
    assert_eq!(
        focused(&app),
        Some(anchor),
        "focus returns to the root anchor, never dangling in a closed panel"
    );
}

#[test]
fn escape_on_root_row_restores_anchor_focus() {
    // M2 single-panel case: Escape on a root row closes the menu
    // and refocuses the anchor button.
    let mut app = test_app();
    let (anchor, menu, plain_row, _submenu_row) = spawn_chain_menu(&mut app);
    set_focus(&mut app, plain_row);
    let dismissals = observe_dismissed(&mut app, menu);

    app.world_mut()
        .trigger(Md3KeyboardDismissed { entity: plain_row });
    app.update();

    assert!(!app.world().get::<Md3MenuState>(menu).expect("menu").open);
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::Escape]
    );
    assert_eq!(focused(&app), Some(anchor));
}

#[test]
fn native_focus_root_restores_anchor_after_close_all() {
    // M2 on the `bevy_ui_widgets` channel: the native Escape-on-popup
    // sequence sends CloseAll then FocusRoot; the pair must close the
    // menu and land focus on the anchor (`MenuAction::FocusRoot`).
    let mut app = test_app();
    let (anchor, menu, _plain_row, _submenu_row) = spawn_chain_menu(&mut app);

    app.world_mut().trigger(MenuEvent {
        source: menu,
        action: bevy::ui_widgets::MenuAction::CloseAll,
    });
    app.world_mut().trigger(MenuEvent {
        source: menu,
        action: bevy::ui_widgets::MenuAction::FocusRoot,
    });
    app.update();

    assert!(!app.world().get::<Md3MenuState>(menu).expect("menu").open);
    assert_eq!(focused(&app), Some(anchor));
}

#[test]
fn outside_press_on_non_focusable_surface_closes_popup_menu() {
    // M3: a press that hits no focusable widget moves no focus, so
    // the native focus-loss close never fires — the press-driven
    // close (`TapRegion.onTapOutside`, `popup_menu.dart:1004-1007`)
    // must still dismiss the popup exactly once.
    let mut app = test_app();
    let parent = root(&mut app);
    let anchor = app.world_mut().spawn(Node::default()).id();
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .dropdown(anchor)
            .kind(Md3MenuKind::PopupMenu)
            .item(Md3MenuItem::new("first", "First"))
            .item(Md3MenuItem::new("second", "Second"))
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(app.world().get::<Md3MenuState>(menu).expect("menu").open);
    let dismissals = observe_dismissed(&mut app, menu);
    let cancelled = observe_menu_cancelled(&mut app, menu);
    let outside = app.world_mut().spawn(Node::default()).id();

    press_on(&mut app, outside);
    app.update();
    app.update();

    assert!(
        !app.world().get::<Md3MenuState>(menu).expect("menu").open,
        "outside press on a non-focusable surface closes the popup"
    );
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::OutsideClick],
        "dismissed exactly once (no native double-close)"
    );
    assert_eq!(*cancelled.lock().expect("cancel log"), vec![menu]);
}

#[test]
fn presses_inside_panel_and_on_anchor_do_not_close_popup() {
    // M3 scope: the panel subtree and the anchor subtree are the
    // inside of Flutter's menu TapRegion (`menu_anchor.dart:3864`).
    let mut app = test_app();
    let parent = root(&mut app);
    let anchor = app.world_mut().spawn(Node::default()).id();
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .dropdown(anchor)
            .kind(Md3MenuKind::PopupMenu)
            .item(Md3MenuItem::new("first", "First"))
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let dismissals = observe_dismissed(&mut app, menu);

    press_on(&mut app, menu);
    app.update();
    press_on(&mut app, anchor);
    app.update();

    assert!(
        app.world().get::<Md3MenuState>(menu).expect("menu").open,
        "inside/anchor presses keep the popup open"
    );
    assert!(dismissals.lock().expect("dismiss log").is_empty());
}

#[test]
fn outside_press_closes_chain_but_not_inline_parent_preview() {
    // M3 chain + exemption: an outside press dismisses the root menu
    // and its submenu panel together, while an in-flow Parent
    // preview (no popup semantics) survives unrelated presses.
    let mut app = test_app();
    let (anchor, menu, _plain_row, submenu_row) = spawn_chain_menu(&mut app);
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let preview = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(Md3MenuItem::new("preview", "Preview"))
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().trigger(PointerOver {
        entity: submenu_row,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    app.world_mut().flush();
    let panel = submenu_panel(&mut app, menu).expect("hover-opened panel");

    let outside = app.world_mut().spawn(Node::default()).id();
    press_on(&mut app, outside);
    app.update();
    app.update();

    assert!(
        !app.world().get::<Md3MenuState>(menu).expect("menu").open,
        "outside press closes the root menu"
    );
    assert!(
        app.world().get::<Md3MenuState>(panel).is_none(),
        "and its submenu panel is gone with the chain"
    );
    assert!(
        app.world()
            .get::<Md3MenuState>(preview)
            .expect("preview")
            .open,
        "inline Parent previews are not popups and stay open"
    );
    let _ = anchor;
}

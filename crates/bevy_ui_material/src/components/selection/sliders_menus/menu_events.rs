//! Menu dismissal/event observers (extracted from `menu.rs` for the
//! 1,000-line file limit, WP-20-1 loc-check split).

use super::menu_state::{Md3MenuAnchor, Md3MenuItem, Md3MenuItemIndex, Md3MenuState};
use super::menu_submenu::{
    Md3SubmenuPanel, close_submenu_panels, dismiss_parent_menu, open_submenu_panel,
};
use crate::core::a11y::Md3KeyboardDismissed;
use crate::core::events::{DismissReason, Md3Dismissed, Md3MenuCancelled, Md3SelectionChanged};
use crate::foundations::theme::Md3Theme;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::NavAction;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::ui_widgets::{MenuAction, MenuEvent, MenuFocusState};

/// Walks the submenu-marker chain from `entity` up to the root menu
/// (WP-21-3/M2): a top-level menu is its own root.
fn chain_root(mut entity: Entity, panels: &Query<(Entity, &Md3SubmenuPanel)>) -> Entity {
    while let Ok((_, panel)) = panels.get(entity) {
        entity = panel.parent_menu;
    }
    entity
}

/// Restores keyboard focus to a closed chain's anchor.
///
/// Entity anchors regain focus, menus without one (inline `Parent`
/// previews, cursor menus) clear it so focus never dangles inside a closed
/// panel (WP-21-3/M2, Flutter `_focusButton` on the anchor's
/// `childFocusNode`, `menu_anchor.dart:737-743`).
fn restore_anchor_focus(anchor: Option<Md3MenuAnchor>, focus: &mut Option<ResMut<InputFocus>>) {
    let Some(focus) = focus.as_deref_mut() else {
        return;
    };
    match anchor {
        Some(Md3MenuAnchor::Entity(entity)) if entity != Entity::PLACEHOLDER => {
            focus.set(entity, FocusCause::Navigated);
        }
        _ => {
            focus.clear();
        }
    }
}

/// Applies Bevy's bubbling menu action to the Material menu state.
///
/// `MenuPlugin` emits [`MenuEvent`] from focused rows and the popup itself
/// (`bevy_ui_widgets-0.20.1/src/menu.rs:223-360`). Before this observer the
/// `MenuPlugin` and the crate were fully decoupled: the menu never closed,
/// its `Node::display` stayed at the spawn snapshot, and `Md3Dismissed` was
/// never emitted.
///
/// Selecting a row records its index and dismisses the surface with
/// [`DismissReason::Action`]; a focus-loss close uses
/// [`DismissReason::OutsideClick`].
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "observer wiring for menu/submenu dismissal paths"
)]
pub(super) fn on_menu_event(
    event: On<MenuEvent>,
    menu_entity: Entity,
    mut menus: Query<&mut Md3MenuState>,
    rows: Query<&Md3MenuItemIndex>,
    panels: Query<(Entity, &Md3SubmenuPanel)>,
    parents: Query<&ChildOf>,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let Ok(mut state) = menus.get_mut(menu_entity) else {
        return;
    };
    match event.action {
        MenuAction::Toggle if state.is_open() => {
            state.close();
            commands.trigger(Md3Dismissed {
                entity: menu_entity,
                reason: DismissReason::Programmatic,
            });
            commands.trigger(Md3MenuCancelled {
                entity: menu_entity,
            });
        }
        MenuAction::Open(_) | MenuAction::Toggle => state.open(),
        MenuAction::CloseAll => {
            if !state.is_open() {
                return;
            }
            // `MenuEvent` rewrites its `#[event_target]` field while it bubbles,
            // so the row that originated the action is only available through
            // the original target (`menu.rs:84-97`, `On::original_event_target`).
            let origin = event.original_event_target();
            // WP-28-1/F-18: native `menu_on_lose_focus` closes a menu when
            // focus leaves its `ChildOf` subtree. A portaled submenu panel
            // is a sibling under the host, so focus moving onto a submenu
            // row looks like a loss to the parent menu even though the
            // chain still owns focus; ignore that spurious close.
            if rows.get(origin).is_err()
                && focus
                    .as_deref()
                    .and_then(InputFocus::get)
                    .is_some_and(|target| {
                        super::menu_focus::entity_inside_submenu_chain(
                            target,
                            menu_entity,
                            &panels,
                            &parents,
                        )
                    })
            {
                return;
            }
            // Activating a submenu entry opens its panel instead of
            // selecting/dismissing (Flutter `SubmenuButton`).
            if let Ok(index) = rows.get(origin)
                && state
                    .items
                    .get(index.0)
                    .is_some_and(Md3MenuItem::has_children)
                && let Some(theme) = theme.as_deref()
            {
                let index = index.0;
                let host = parents
                    .get(menu_entity)
                    .map_or(menu_entity, ChildOf::parent);
                let _ = open_submenu_panel(
                    &mut commands,
                    theme,
                    menu_entity,
                    origin,
                    host,
                    index,
                    &mut state,
                    &panels,
                );
                return;
            }
            state.close();
            if let Ok(index) = rows.get(origin) {
                let mut core = super::menu_state::Md3DropdownStateCore::from_parts(
                    state.open,
                    state.selected_index,
                    state.disabled,
                );
                core.select(index.0, state.items.len());
                core.clamp_selection(state.items.len());
                state.selected_index = core.selected_index;
                commands.trigger(Md3SelectionChanged {
                    entity: menu_entity,
                    index: index.0,
                });
                commands.trigger(Md3Dismissed {
                    entity: menu_entity,
                    reason: DismissReason::Action,
                });
                dismiss_parent_menu(
                    menu_entity,
                    DismissReason::Action,
                    &panels,
                    &mut menus,
                    &mut commands,
                );
                // WP-21-3/M2: the native Enter/click sequence sends
                // `FocusRoot` *before* this `CloseAll`, so focus is
                // restored to the chain root's anchor here, once the
                // selection has closed the surface.
                let root = chain_root(menu_entity, &panels);
                let anchor = menus.get(root).ok().map(|root_state| root_state.anchor);
                restore_anchor_focus(anchor, &mut focus);
            } else {
                commands.trigger(Md3Dismissed {
                    entity: menu_entity,
                    reason: DismissReason::OutsideClick,
                });
                commands.trigger(Md3MenuCancelled {
                    entity: menu_entity,
                });
                dismiss_parent_menu(
                    menu_entity,
                    DismissReason::OutsideClick,
                    &panels,
                    &mut menus,
                    &mut commands,
                );
            }
        }
        MenuAction::FocusRoot => {
            // WP-21-3/M2: `MenuPlugin` pairs `FocusRoot` with a close.
            // The Escape-on-popup sequence sends `CloseAll` first, so
            // by the time this runs the chain is closed and focus
            // returns to the root anchor. The Enter/click sequence
            // sends `FocusRoot` first (still open) and the selection
            // branch above restores after its close instead — acting
            // here while open would let native focus-loss close the
            // menu as an outside click before the selection lands.
            let root = chain_root(menu_entity, &panels);
            match menus.get(root) {
                Ok(root_state) if !root_state.is_open() => {
                    let anchor = root_state.anchor;
                    restore_anchor_focus(Some(anchor), &mut focus);
                }
                Ok(_) => {}
                Err(_) => restore_anchor_focus(None, &mut focus),
            }
        }
    }
}

/// Closes the whole open menu chain when `Escape` reaches it or one
/// of its rows, and restores focus to the root anchor (WP-21-3/M2).
///
/// Bevy's `MenuPlugin` has no dismiss intent for items; Flutter's
/// `MenuAnchor` maps `Escape` to `DismissIntent`, whose action asks the
/// *root* anchor to close (`raw_menu_anchor.dart:1127`), closing every
/// nested panel and returning focus to the anchor button
/// (`menu_anchor.dart:737-743`).
///
/// The handler therefore walks up from the focused row to the deepest open
/// panel, closes that panel and every ancestor panel in the
/// [`Md3SubmenuPanel`] chain (deepest first, one [`DismissReason::Escape`]
/// dismissal plus cancellation per surface), then restores `InputFocus` to
/// the root menu's entity anchor so focus never dangles inside a closed
/// panel.
pub(super) fn on_menu_dismissed(
    dismissed: On<Md3KeyboardDismissed>,
    parents: Query<&ChildOf>,
    panels: Query<(Entity, &Md3SubmenuPanel)>,
    mut menus: Query<&mut Md3MenuState>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let mut current = dismissed.entity;
    let deepest = loop {
        if let Ok(state) = menus.get(current) {
            break state.is_open().then_some(current);
        }
        let Ok(parent) = parents.get(current) else {
            break None;
        };
        current = parent.parent();
    };
    let Some(deepest) = deepest else {
        return;
    };
    let mut chain = vec![deepest];
    let mut cursor = deepest;
    while let Ok((_, panel)) = panels.get(cursor) {
        let parent = panel.parent_menu;
        if menus.get(parent).is_ok() {
            chain.push(parent);
        }
        cursor = parent;
    }
    let root = chain.last().copied();
    for entity in chain {
        if let Ok(mut state) = menus.get_mut(entity)
            && state.is_open()
        {
            state.close();
            commands.trigger(Md3Dismissed {
                entity,
                reason: DismissReason::Escape,
            });
            commands.trigger(Md3MenuCancelled { entity });
        }
    }
    let anchor = root.and_then(|root| menus.get(root).ok().map(|state| state.anchor));
    restore_anchor_focus(anchor, &mut focus);
}

/// Enters/leaves a submenu panel with the directional arrows
/// (WP-21-3/M1, Flutter `menu_anchor.dart:2421-2465`).
///
/// Attached to every menu row at spawn and fed by Bevy's focused-input
/// dispatch (`FocusedInput<KeyboardInput>`), the same channel the native
/// `MenuPlugin` key handler reads.
///
/// In a vertical menu the reading-direction arrow toward the submenu side
/// (`ArrowRight` in LTR, `ArrowLeft` in RTL — the panel hangs on that side)
/// opens the focused entry's panel and hands it to native focus acquisition
/// (`MenuFocusState::Opening(First)`, so the first enabled item gains
/// focus); the opposite arrow inside a submenu panel closes the panel and
/// returns focus to the parent row.
///
/// Hover/activate opens keep their focus behaviour (focus stays on the
/// parent row, per Flutter's `SubmenuButton` tests) because only this
/// keyboard path requests `Opening`. Root-menu rows and plain entries
/// ignore both arrows, exactly like Flutter's root-level guards.
#[allow(
    clippy::too_many_arguments,
    reason = "observer wiring; each query mirrors one menu facet"
)]
pub(super) fn on_menu_row_focused_key(
    mut input: On<FocusedInput<KeyboardInput>>,
    rows: Query<(Entity, &Md3MenuItemIndex, &ChildOf)>,
    panels: Query<(Entity, &Md3SubmenuPanel)>,
    parents: Query<&ChildOf>,
    mut menus: Query<&mut Md3MenuState>,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    if input.input.state != ButtonState::Pressed || input.input.repeat {
        return;
    }
    let row_entity = input.focused_entity;
    let Ok((_, index, child_of)) = rows.get(row_entity) else {
        return;
    };
    let index = index.0;
    let menu_entity = child_of.parent();
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    let enter_key = if rtl {
        KeyCode::ArrowLeft
    } else {
        KeyCode::ArrowRight
    };
    let exit_key = if rtl {
        KeyCode::ArrowRight
    } else {
        KeyCode::ArrowLeft
    };
    if input.input.key_code == enter_key {
        let can_enter = menus.get(menu_entity).is_ok_and(|state| {
            !state.disabled
                && state.items.get(index).is_some_and(|item| {
                    !item.disabled
                        && item.has_children()
                        && item.children.iter().any(|child| !child.disabled)
                })
        });
        let Some(theme) = theme.as_deref() else {
            return;
        };
        if !can_enter {
            return;
        }
        input.propagate(false);
        if let Some((panel_entity, _)) = panels
            .iter()
            .find(|(_, panel)| panel.parent_menu == menu_entity && panel.item_index == index)
        {
            commands
                .entity(panel_entity)
                .insert(MenuFocusState::Opening(NavAction::First));
            return;
        }
        let Ok(mut state) = menus.get_mut(menu_entity) else {
            return;
        };
        let host = parents
            .get(menu_entity)
            .map_or(menu_entity, ChildOf::parent);
        if let Some(panel_entity) = open_submenu_panel(
            &mut commands,
            theme,
            menu_entity,
            row_entity,
            host,
            index,
            &mut state,
            &panels,
        ) {
            commands
                .entity(panel_entity)
                .insert(MenuFocusState::Opening(NavAction::First));
        }
    } else if input.input.key_code == exit_key {
        let Ok((_, panel)) = panels.get(menu_entity) else {
            return;
        };
        let parent_menu = panel.parent_menu;
        let parent_index = panel.item_index;
        input.propagate(false);
        if let Ok(mut parent_state) = menus.get_mut(parent_menu)
            && parent_state.active_submenu() == Some(parent_index)
        {
            let _ = parent_state.pop_submenu();
        }
        close_submenu_panels(&mut commands, parent_menu, &panels);
        let parent_row = rows
            .iter()
            .find(|(_, row_index, row_parent)| {
                row_index.0 == parent_index && row_parent.parent() == parent_menu
            })
            .map(|(entity, _, _)| entity);
        if let (Some(focus), Some(row)) = (focus.as_deref_mut(), parent_row) {
            focus.set(row, FocusCause::Navigated);
        }
    }
}

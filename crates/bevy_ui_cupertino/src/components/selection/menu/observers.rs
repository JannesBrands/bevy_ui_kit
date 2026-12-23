//! Menu observers: item press tracking, swipe-enter haptics,
//! type-ahead, the native `MenuEvent` bridge, trigger toggle, scrim
//! dismissal, and item activation.
//!
//! Arrow/Home/End navigation, Enter/Space and pointer-click
//! activation, Escape and the focus-loss close are owned by Bevy's
//! `MenuPlugin` (WP-25-7/F-11, the Md3 composition pattern): rows
//! carry only `UiMenuItem`, the panel carries `MenuPopup`, and the
//! plugin's popup-hop key handler moves focus inside the modal
//! popup `TabGroup`.
//!
//! This module keeps only the Cupertino-local parts —
//! paint-adjacent press/swipe tracking, type-ahead, the
//! trigger/scrim toggles, and the `On<MenuEvent>` bridge that
//! applies native selection/close actions to the anchor state and
//! emits [`CupertinoMenuSelected`] exactly once per selection.

use super::super::shared::CupertinoControlPart;
use super::state::{
    CupertinoMenuAnchorState, CupertinoMenuCheckGlyph, CupertinoMenuOwner, CupertinoMenuSelected,
    MENU_TYPE_AHEAD_TIMEOUT_SECS,
};
use super::sync::{collect_menu_items, mount_menu_portal};
use super::type_ahead::{menu_type_ahead_target, menu_typed_text};
use crate::foundation::OverlayPortal;
use crate::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input::ButtonInput;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseButton;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::picking::events::{PointerClick, PointerMove, PointerPress};
use bevy::picking::pointer::{PointerButton, PointerMap, PointerPressState};
use bevy::prelude::Text;
use bevy::ui::{InteractionDisabled, Node};
use bevy::ui_widgets::{Activate, MenuAction, MenuEvent};

/// Tracks the roving active item when a menu item is pressed, so pointer
/// focus and the tab stop stay on the same item.
pub(super) fn on_menu_item_press(
    press: On<PointerPress>,
    owners: Query<&CupertinoMenuOwner>,
    parts: Query<&CupertinoControlPart>,
    mut menus: Query<&mut CupertinoMenuAnchorState>,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    let Ok(owner) = owners.get(press.entity) else {
        return;
    };
    let Ok(part) = parts.get(press.entity) else {
        return;
    };
    let CupertinoControlPart::MenuItem(index) = *part else {
        return;
    };
    if let Ok(mut state) = menus.get_mut(owner.0)
        && state.open
        && !state.disabled
    {
        state.active_index = Some(index);
    }
}

/// Swipe-enter over a held pointer: crossing onto a new item ticks
/// `Selection` haptics exactly once and makes that item active.
///
/// Flutter's `_handleSwipeEnter` (`cupertino/menu_anchor.dart:2504-2521`)
/// fires `HapticFeedback.selectionClick` when a `_SwipeTarget` is
/// entered while the pointer is down (`:2593-2596`; the target's
/// contract is "entered or left while down", `:2614-2633`), skipping
/// disabled items; the iOS/Android platform gate there stays with the
/// host's haptic observer here (see `foundations/haptics.rs`). This is
/// the deliberate Bevy approximation: a [`PointerMove`] over an item
/// counts as the enter, but only while the primary button is held —
/// plain hover never ticks and never moves the active item. The
/// roving `TabIndex`/focus writes stay with the existing sync systems,
/// which follow `active_index`.
///
/// Bevy has no single press-state resource for picking, so the held
/// gate accepts any of its press surfaces, each optional (absent
/// means not pressed, never a panic headless): the picking-native
/// [`PointerPressState`] (mouse, touch, and custom pointers, updated
/// by `PointerInput::receive`), the winit `MouseButton` input
/// resource, and a host-maintained `ButtonInput<PointerButton>`.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for owner/items/menu state plus the three optional press-state surfaces"
)]
pub(super) fn on_menu_item_swipe_enter(
    moved: On<PointerMove>,
    owners: Query<&CupertinoMenuOwner>,
    parts: Query<&CupertinoControlPart>,
    mut menus: Query<&mut CupertinoMenuAnchorState>,
    pointers: Option<Res<ButtonInput<PointerButton>>>,
    mouse_buttons: Option<Res<ButtonInput<MouseButton>>>,
    pointer_map: Option<Res<PointerMap>>,
    press_states: Query<&PointerPressState>,
    mut commands: Commands,
) {
    let Ok(owner) = owners.get(moved.entity) else {
        return;
    };
    let Ok(part) = parts.get(moved.entity) else {
        return;
    };
    let CupertinoControlPart::MenuItem(index) = *part else {
        return;
    };
    let owner = owner.0;
    let primary_pressed = pointers
        .as_deref()
        .is_some_and(|buttons| buttons.pressed(PointerButton::Primary))
        || mouse_buttons
            .as_deref()
            .is_some_and(|buttons| buttons.pressed(MouseButton::Left))
        || pointer_map
            .as_deref()
            .and_then(|map| map.get_entity(moved.pointer.id))
            .and_then(|pointer| press_states.get(pointer).ok())
            .is_some_and(PointerPressState::is_primary_pressed);
    if !primary_pressed {
        return;
    }
    {
        let Ok(mut state) = menus.get_mut(owner) else {
            return;
        };
        // One tick per enter: re-entering (or lingering on) the item
        // that is already active is a no-op, as are closed/disabled
        // menus.
        if !state.open || state.disabled || state.active_index == Some(index) {
            return;
        }
        state.active_index = Some(index);
    }
    commands.trigger(CupertinoHapticRequested::new(
        owner,
        CupertinoHapticKind::Selection,
    ));
}

/// Type-ahead on a focused menu item (kept local, WP-25-7/F-11).
///
/// Character keys accumulate the lower-cased prefix in
/// [`CupertinoMenuAnchorState::type_ahead_buffer`] (reset after
/// [`MENU_TYPE_AHEAD_TIMEOUT_SECS`] idle) and focus/active jump to
/// the next enabled item whose label starts with it, wrapping.
///
/// Arrow/`Home`/`End` keys, Enter/Space activation and `Escape` are
/// deliberately not handled here — Bevy's `MenuPlugin` owns them at
/// the popup hop (the event bubbles from the focused row to the
/// `MenuPopup` panel, whose modal `TabGroup` the native handler
/// navigates), and the panel's `On<MenuEvent>` bridge applies the
/// resulting close/focus actions. Tab stops are likewise no longer
/// written here: while mounted every enabled row carries
/// `TabIndex(0)` (the sync owns that), which is what makes the
/// native navigation gather them at all.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive focused-input observer: resolution queries for owner/items/focus plus the type-ahead pass"
)]
pub(super) fn on_menu_item_focused_input(
    mut input: On<FocusedInput<KeyboardInput>>,
    owners: Query<&CupertinoMenuOwner>,
    parts: Query<&CupertinoControlPart>,
    items: Query<(Entity, &CupertinoControlPart, &CupertinoMenuOwner)>,
    item_texts: Query<(
        Entity,
        &CupertinoControlPart,
        &CupertinoMenuOwner,
        &Text,
        Has<InteractionDisabled>,
    )>,
    mut menus: Query<&mut CupertinoMenuAnchorState>,
    mut focus: Option<ResMut<InputFocus>>,
    keys: Option<Res<ButtonInput<Key>>>,
) {
    let entity = input.focused_entity;
    let Ok(owner) = owners.get(entity) else {
        return;
    };
    let owner = owner.0;
    let Ok(part) = parts.get(entity) else {
        return;
    };
    let CupertinoControlPart::MenuItem(current_index) = *part else {
        return;
    };
    let event = &input.event().input;
    if event.state != ButtonState::Pressed || event.repeat {
        return;
    }
    let collected = collect_menu_items(owner, &items);
    if collected.is_empty() {
        return;
    }

    // Type-ahead: character keys (no Ctrl/Cmd/Alt shortcut chord),
    // buffered lower-cased until the idle timeout.
    if let Some(keys) = keys.as_deref()
        && (keys.pressed(Key::Control) || keys.pressed(Key::Super) || keys.pressed(Key::Alt))
    {
        return;
    }
    let Some(typed) = menu_typed_text(event) else {
        return;
    };
    let Ok(mut state) = menus.get_mut(owner) else {
        return;
    };
    if state.disabled || !state.open {
        return;
    }
    // Covers hosts whose step system has not run since the timeout.
    if !state.type_ahead_buffer.is_empty() && state.type_ahead_secs >= MENU_TYPE_AHEAD_TIMEOUT_SECS
    {
        state.clear_type_ahead();
    }
    let cleaned = if state.type_ahead_buffer.is_empty() {
        typed.trim_start().to_owned()
    } else {
        typed
    };
    if cleaned.is_empty() {
        return;
    }
    state.type_ahead_buffer.push_str(&cleaned.to_lowercase());
    state.type_ahead_secs = 0.0;
    let buffer = state.type_ahead_buffer.clone();

    // Enabled candidates only: interaction-disabled items and items
    // without a label can never be a type-ahead target.
    let mut candidates: Vec<(usize, Entity, String)> = Vec::new();
    for (index, item_entity) in &collected {
        let Ok((_, _, _, text, disabled)) = item_texts.get(*item_entity) else {
            continue;
        };
        if disabled || text.0.trim().is_empty() {
            continue;
        }
        candidates.push((*index, *item_entity, text.0.clone()));
    }
    if candidates.is_empty() {
        return;
    }
    let labels: Vec<String> = candidates
        .iter()
        .map(|(_, _, label)| label.clone())
        .collect();
    let current_position = candidates
        .iter()
        .position(|(index, _, _)| *index == current_index);
    let Some(target_position) = menu_type_ahead_target(&labels, current_position, &buffer) else {
        return;
    };
    let (target_index, target_entity, _) = candidates[target_position].clone();
    state.active_index = Some(target_index);
    input.propagate(false);
    if let Some(focus) = focus.as_deref_mut() {
        focus.set(target_entity, FocusCause::Navigated);
    }
}

/// Opens or closes the menu when the trigger activates.
pub(super) fn on_menu_trigger_activate(
    activate: On<Activate>,
    owners: Query<&CupertinoMenuOwner>,
    mut menus: Query<&mut CupertinoMenuAnchorState>,
    mut portals: Query<(&mut OverlayPortal, &mut Node)>,
) {
    let entity = activate.entity;
    let Ok(owner) = owners.get(entity) else {
        return;
    };
    let Ok(mut state) = menus.get_mut(owner.0) else {
        return;
    };
    if state.disabled {
        return;
    }
    let _ = state.toggle();
    // Opening seeds the active mirror with the selected item; the
    // anchor sync's `MenuFocusState::Opening(First)` mirror then
    // hands real focus to the first enabled row (Flutter's
    // `setFirstFocus`, `menu_anchor.dart:668`) and the focus-change
    // mirror repoints `active_index` at it. Closing clears the
    // active item for the next open.
    state.active_index = if state.open {
        state.selected_index
    } else {
        None
    };
    mount_menu_portal(&state, &mut portals);
}

/// Closes the menu when its scrim (the inset-0 portal node itself) is
/// clicked outside the panel.
///
/// The scrim covers the whole overlay host, so a click anywhere except
/// on the panel lands on it directly (the panel's clicks bubble up but
/// keep the panel as their original target and never dismiss). When
/// the builder set `consume_outside_taps` (Flutter's
/// `consumeOutsideTaps`, default `false`,
/// `cupertino/menu_anchor.dart:384-393`), the dismissing tap stops
/// propagating to the widgets underneath; otherwise it continues into
/// their gesture handling after closing the menu.
pub(super) fn on_menu_scrim_click(
    mut click: On<PointerClick>,
    owners: Query<&CupertinoMenuOwner>,
    mut menus: Query<&mut CupertinoMenuAnchorState>,
    mut portals: Query<(&mut OverlayPortal, &mut Node)>,
) {
    // Clicks on the panel or items bubble up but must not dismiss the menu.
    if click.original_event_target() != click.entity {
        return;
    }
    let Ok(owner) = owners.get(click.entity) else {
        return;
    };
    let Ok(mut state) = menus.get_mut(owner.0) else {
        return;
    };
    if !state.open {
        return;
    }
    let consume = state.consume_outside_taps;
    let _ = state.set_open(false);
    state.active_index = None;
    mount_menu_portal(&state, &mut portals);
    if consume {
        click.propagate(false);
    }
}

/// Applies one item selection to the anchor state: records the index,
/// runs the animated close, repaints the checkmarks, and emits
/// [`CupertinoMenuSelected`] exactly once.
///
/// Shared by the per-item `Activate` observer (host/semantic activation
/// and the native Enter/Space/click sequence, which triggers `Activate`
/// first) and the `On<MenuEvent>` bridge's `CloseAll` row path (which only
/// runs when the menu is still open, so the second of the pair is a
/// no-op — see [`on_menu_event`]).
#[allow(
    clippy::too_many_arguments,
    reason = "observer wiring shared by two entry points; each query mirrors one menu facet"
)]
fn select_and_close_menu_item(
    state: &mut CupertinoMenuAnchorState,
    owner: Entity,
    entity: Entity,
    index: usize,
    portals: &mut Query<(&mut OverlayPortal, &mut Node)>,
    checks: &mut Query<(&CupertinoMenuCheckGlyph, &CupertinoMenuOwner, &mut Text)>,
    commands: &mut Commands,
) {
    state.selected_index = Some(index);
    let _ = state.set_open(false);
    state.active_index = None;
    mount_menu_portal(state, portals);
    for (glyph, glyph_owner, mut text) in checks.iter_mut() {
        if glyph_owner.0 != owner {
            continue;
        }
        text.0 = if glyph.0 == index {
            "\u{2713}".to_owned()
        } else {
            String::new()
        };
    }
    commands.trigger(CupertinoMenuSelected { entity, index });
}

/// Selects a menu item, closes the menu, and updates the checkmarks.
pub(super) fn on_menu_item_activate(
    activate: On<Activate>,
    owners: Query<&CupertinoMenuOwner>,
    parts: Query<&CupertinoControlPart>,
    mut menus: Query<&mut CupertinoMenuAnchorState>,
    mut portals: Query<(&mut OverlayPortal, &mut Node)>,
    mut checks: Query<(&CupertinoMenuCheckGlyph, &CupertinoMenuOwner, &mut Text)>,
    mut commands: Commands,
) {
    let entity = activate.entity;
    let Ok(owner) = owners.get(entity) else {
        return;
    };
    let Ok(part) = parts.get(entity) else {
        return;
    };
    let CupertinoControlPart::MenuItem(index) = *part else {
        return;
    };
    let Ok(mut state) = menus.get_mut(owner.0) else {
        return;
    };
    if state.disabled || !state.open {
        return;
    }
    select_and_close_menu_item(
        &mut state,
        owner.0,
        entity,
        index,
        &mut portals,
        &mut checks,
        &mut commands,
    );
}

/// Applies Bevy's bubbling [`MenuEvent`] actions to the Cupertino
/// anchor state (WP-25-7/F-11, the Md3 `on_menu_event` pattern,
/// `menu_events.rs` in `bevy_ui_material`).
///
/// Attached to the panel at spawn with the root/trigger captured, because
/// `MenuEvent` rewrites its `#[event_target]` field while it bubbles — the
/// row that originated an action is only available through
/// `original_event_target()`.
///
/// The native sequences this consumes:
///
/// * Enter/Space on a row and pointer-click on a row send
///   `Activate{row}`, then `FocusRoot{row}`, then `CloseAll{row}`.
///   The first closes and selects through [`on_menu_item_activate`],
///   so `FocusRoot` (state already closed) restores focus to the
///   trigger and `CloseAll` is a no-op — exactly one
///   [`CupertinoMenuSelected`] per selection. The `CloseAll` row
///   path therefore only selects when the menu is still open (a
///   `MenuEvent` sent without a preceding `Activate`).
/// * Escape on the popup and the native focus-loss close send
///   `CloseAll{panel}` (then `FocusRoot{panel}` for Escape): a
///   selection-free close through the same animated reverse spring.
/// * `Toggle`/`Open` open or close without a selection, mirroring
///   the native menu-button contract for hosts that trigger them
///   directly on the panel.
#[allow(
    clippy::too_many_arguments,
    reason = "observer wiring for menu row/popup dismissal paths, mirroring the Md3 bridge"
)]
pub(super) fn on_menu_event(
    event: On<MenuEvent>,
    root: Entity,
    trigger: Entity,
    parts: Query<&CupertinoControlPart>,
    owners: Query<&CupertinoMenuOwner>,
    mut menus: Query<&mut CupertinoMenuAnchorState>,
    mut portals: Query<(&mut OverlayPortal, &mut Node)>,
    mut checks: Query<(&CupertinoMenuCheckGlyph, &CupertinoMenuOwner, &mut Text)>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    let Ok(mut state) = menus.get_mut(root) else {
        return;
    };
    match event.action {
        MenuAction::Toggle if state.open => {
            let _ = state.set_open(false);
            state.active_index = None;
            mount_menu_portal(&state, &mut portals);
        }
        MenuAction::Open(_) | MenuAction::Toggle => {
            if state.disabled {
                return;
            }
            let _ = state.set_open(true);
            state.active_index = state.selected_index;
            mount_menu_portal(&state, &mut portals);
        }
        MenuAction::CloseAll => {
            if !state.open || state.disabled {
                return;
            }
            let origin = event.original_event_target();
            let row = owners
                .get(origin)
                .ok()
                .filter(|row_owner| row_owner.0 == root)
                .and_then(|_| parts.get(origin).ok())
                .and_then(|part| match *part {
                    CupertinoControlPart::MenuItem(index) => Some(index),
                    _ => None,
                });
            if let Some(index) = row {
                select_and_close_menu_item(
                    &mut state,
                    root,
                    origin,
                    index,
                    &mut portals,
                    &mut checks,
                    &mut commands,
                );
            } else {
                let _ = state.set_open(false);
                state.active_index = None;
                mount_menu_portal(&state, &mut portals);
            }
        }
        MenuAction::FocusRoot => {
            // The Enter/click sequence sends `FocusRoot` before
            // `CloseAll` but after `Activate` has already closed the
            // menu, and the Escape sequence sends it after
            // `CloseAll`; both land here with the state closed. While
            // still open it must not move focus (the selection close
            // that follows restores it, exactly once).
            if !state.open
                && let Some(focus) = focus.as_deref_mut()
            {
                focus.set(trigger, FocusCause::Navigated);
            }
        }
    }
}

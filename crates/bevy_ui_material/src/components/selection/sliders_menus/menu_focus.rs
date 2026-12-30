//! Native menu focus lifecycle for Material Design 3 menus (WP-A01).
//!
//! Split out of `menu.rs` for the LOC limit: this module mirrors
//! `Md3MenuState::open` into the native `MenuFocusState` lifecycle of
//! `bevy_ui_widgets` so `MenuPlugin` owns the focus-loss close
//! (Flutter `TapRegion.onTapOutside` → `close()`,
//! `menu_anchor.dart:3867`).
//!
//! It also carries the press-driven outside close the native
//! focus-loss path cannot express (WP-21-3/M3).

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::menu_state::{Md3MenuAnchor, Md3MenuKind, Md3MenuState, Md3MenuTransition};
use super::menu_submenu::Md3SubmenuPanel;
use crate::core::events::{DismissReason, Md3Dismissed, Md3MenuCancelled};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::input_focus::tab_navigation::NavAction;
use bevy::picking::events::PointerPress;
use bevy::ui_widgets::MenuFocusState;
use bevy_ui_foundation::{MAX_ANCESTOR_WALK, self_and_ancestors};

/// Returns `true` when `target` is `root` or one of its descendants.
fn entity_inside_subtree(target: Entity, root: Entity, parents: &Query<&ChildOf>) -> bool {
    target == root
        || parents
            .iter_ancestors(target)
            .any(|ancestor| ancestor == root)
}

/// Returns `true` when `target` lives inside a submenu panel of `menu_entity`.
///
/// The panel's parent-menu chain must lead back to `menu_entity`
/// (WP-28-1/F-18: submenu panels are sibling overlay portals under the host,
/// no longer `ChildOf` the parent menu, so the subtree walk alone cannot see
/// them).
pub(super) fn entity_inside_submenu_chain(
    target: Entity,
    menu_entity: Entity,
    panels: &Query<(Entity, &Md3SubmenuPanel)>,
    parents: &Query<&ChildOf>,
) -> bool {
    for entity in self_and_ancestors(target, parents) {
        if let Ok((_, panel)) = panels.get(entity) {
            let mut owner = Some(panel.parent_menu);
            for _ in 0..MAX_ANCESTOR_WALK {
                let Some(menu) = owner else {
                    break;
                };
                if menu == menu_entity {
                    return true;
                }
                owner = panels
                    .get(menu)
                    .ok()
                    .map(|(_, parent_panel)| parent_panel.parent_menu);
            }
        }
    }
    false
}

/// Returns `true` when `target` belongs to the menu's "inside" region.
///
/// That is the menu surface itself or, for entity-anchored menus, the
/// anchor's subtree (the dropdown text field, caret, or trigger button).
/// Open submenu panels of the menu are part of its scope as well.
///
/// This matches Flutter's menu `TapRegion` (`menu_anchor.dart:3864-3869`):
/// taps on the anchor do not count as outside taps.
fn entity_inside_menu_scope(
    target: Entity,
    menu_entity: Entity,
    anchor: Md3MenuAnchor,
    panels: &Query<(Entity, &Md3SubmenuPanel)>,
    parents: &Query<&ChildOf>,
) -> bool {
    if entity_inside_subtree(target, menu_entity, parents)
        || entity_inside_submenu_chain(target, menu_entity, panels, parents)
    {
        return true;
    }
    match anchor {
        Md3MenuAnchor::Entity(anchor_entity) => {
            entity_inside_subtree(target, anchor_entity, parents)
        }
        Md3MenuAnchor::Parent | Md3MenuAnchor::Cursor(_) => false,
    }
}

/// Closes an open popup menu on a pointer press outside its panel
/// and anchor (WP-A01, WP-21-3/M3, Flutter `TapRegion.onTapOutside` →
/// `close()`, `menu_anchor.dart:3867`).
///
/// Registered once by `Md3SelectionPlugin`; only the original-target hop
/// acts (the press bubbles through ancestors afterwards).
///
/// The native `menu_on_lose_focus` close cannot cover every kind. For
/// [`Md3MenuKind::Dropdown`] that system keeps a menu open only while focus
/// is *inside the popup subtree*, but a dropdown's focus legitimately stays
/// in its text field (`dropdown_menu.dart` keeps the field's `FocusNode`
/// while the `MenuAnchor` panel is open), so the native close would fire
/// immediately on open. For popup kinds the native close is focus-loss
/// based, so a press that lands on a non-focusable surface (nothing moves
/// focus) used to leave the panel open (WP-21-3/M3,
/// `popup_menu.dart:1004-1007`).
///
/// This observer is the press-driven equivalent for every kind and runs
/// first: the closed state makes any later native `CloseAll` a no-op, so no
/// dismissal is reported twice. The press itself is not consumed (Flutter's
/// `consumeOutsideTap` defaults to `false`), so the outside widget still
/// receives it.
///
/// Inline `Parent`-anchored previews keep their exemption: they are in-flow
/// stand-ins, not overlay popups, and an unrelated press elsewhere must not
/// dismiss them. Submenu panels are `Parent`-anchored too but carry
/// [`Md3SubmenuPanel`] and behave as popups here.
pub(crate) fn on_menu_pointer_press_outside(
    press: On<PointerPress>,
    parents: Query<&ChildOf>,
    submenu_panels: Query<(Entity, &Md3SubmenuPanel)>,
    mut menus: Query<(Entity, &mut Md3MenuState, &Md3MenuTransition)>,
    mut commands: Commands,
) {
    let target = press.original_event_target();
    if press.entity != target {
        return;
    }
    for (entity, mut state, _transition) in &mut menus {
        if !state.is_open() {
            continue;
        }
        if state.anchor == Md3MenuAnchor::Parent && submenu_panels.get(entity).is_err() {
            continue;
        }
        if entity_inside_menu_scope(target, entity, state.anchor, &submenu_panels, &parents) {
            continue;
        }
        state.close();
        commands.trigger(Md3Dismissed {
            entity,
            reason: DismissReason::OutsideClick,
        });
        commands.trigger(Md3MenuCancelled { entity });
    }
}

/// Mirrors one menu's open state into its native focus lifecycle
/// (WP-A01) and runs the dropdown-kind focus watch.
///
/// Popup kinds acquire focus: `Opening(First)` hands the first enabled row
/// to native `menu_acquire_focus`, which focuses it and settles on `Open`;
/// once open, native `menu_on_lose_focus` closes the menu (`CloseAll` →
/// `OutsideClick` dismissal in the crate's `on_menu_event`) whenever focus
/// leaves the panel subtree.
///
/// Inline `Parent`-anchored previews keep `Closed` (they are in-flow
/// stand-ins, not overlay popups, and must not steal focus at spawn). A menu
/// with no enabled row never enters `Opening` (native acquire would warn
/// every frame). The portal scrim stays disabled (`dismiss_on_scrim: false`),
/// so outside taps still reach their target.
///
/// The Dropdown kind deliberately stays `Closed`: its focus remains in the
/// anchor text field, outside the popup subtree, so the native focus-loss
/// close would fire immediately on open. Its outside-click close is the
/// focus watch here plus [`on_menu_pointer_press_outside`] (which also
/// covers a press outside before focus ever entered the anchor subtree).
///
/// The watch arms once focus is inside the menu/anchor scope and closes
/// with `OutsideClick` when focus leaves it again (moved to another widget,
/// or cleared by an outside press in a full app); a dropdown opened with no
/// focus inside (programmatic/headless activation) stays open meanwhile.
pub(super) fn mirror_menu_focus_state(
    entity: Entity,
    state: &mut Md3MenuState,
    transition: &mut Md3MenuTransition,
    menu_focus: Option<&mut MenuFocusState>,
    focused: Option<Entity>,
    panels: &Query<(Entity, &Md3SubmenuPanel)>,
    parents: &Query<&ChildOf>,
    commands: &mut Commands,
) {
    if matches!(
        transition.kind,
        Md3MenuKind::Dropdown | Md3MenuKind::DropdownMenu
    ) && state.is_open()
    {
        let inside = focused.is_some_and(|target| {
            entity_inside_menu_scope(target, entity, state.anchor, panels, parents)
        });
        if inside {
            transition.focus_was_inside = true;
        } else if transition.focus_was_inside {
            transition.focus_was_inside = false;
            state.close();
            commands.trigger(Md3Dismissed {
                entity,
                reason: DismissReason::OutsideClick,
            });
            commands.trigger(Md3MenuCancelled { entity });
        }
    }
    if let Some(menu_focus) = menu_focus {
        if !state.is_open() {
            transition.focus_was_inside = false;
            if *menu_focus != MenuFocusState::Closed {
                *menu_focus = MenuFocusState::Closed;
            }
        } else if *menu_focus == MenuFocusState::Closed {
            // WP-28-1/F-18: focus inside a portaled submenu panel keeps
            // this menu open without native menu focus-loss closing it;
            // the closed state makes `menu_on_lose_focus` skip the
            // parent menu while the chain owns focus.
            let focus_in_submenu = focused
                .is_some_and(|target| entity_inside_submenu_chain(target, entity, panels, parents));
            let focus_in_self =
                focused.is_some_and(|target| entity_inside_subtree(target, entity, parents));
            if !focus_in_submenu {
                if focus_in_self {
                    // Focus already rests inside this menu (for example the
                    // parent row after its submenu closed): settle Open without
                    // re-acquiring the first item.
                    *menu_focus = MenuFocusState::Open;
                } else if (transition.kind == Md3MenuKind::PopupMenu
                    || (transition.kind == Md3MenuKind::MenuAnchor
                        && state.anchor != Md3MenuAnchor::Parent))
                    && state.items.iter().any(|item| !item.disabled)
                {
                    *menu_focus = MenuFocusState::Opening(NavAction::First);
                }
            }
        }
    } else if !state.is_open() {
        transition.focus_was_inside = false;
    }
}

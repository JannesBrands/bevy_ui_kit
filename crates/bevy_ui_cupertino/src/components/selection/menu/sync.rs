//! Menu sync systems: portal mounting, item collection/tab-stop
//! helpers, the native focus-state mirror, anchor/accessibility
//! sync, and the spring step.

use super::super::shared::CupertinoControlPart;
use super::state::{CupertinoMenuAnchorState, CupertinoMenuOwner, cupertino_menu_width_dp};
use crate::components::shared::{TextScaleInputs, reduced_motion};
use crate::foundation::{MediaQueryData, OverlayPortal, UiMotionConfig, UiOpacity};
use crate::foundations::theme::{CupertinoFocusHalo, CupertinoThemeData};
use accesskit::Role;
use bevy::camera::visibility::InheritedVisibility;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Added, Changed, Has, Or, With};
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::input_focus::{
    InputFocus,
    tab_navigation::{NavAction, TabIndex},
};
use bevy::math::Vec2;
use bevy::prelude::Text;
use bevy::time::Time;
use bevy::ui::{ComputedNode, Display, Node, UiTransform, Val};
use bevy::ui_widgets::MenuFocusState;
use bevy::window::{PrimaryWindow, Window};
use bevy_ui_foundation::SemanticsProperties;
use std::collections::HashMap;

/// Mounts or hides the scrim portal and the panel portal from the anchor's
/// spring state: both mounted while opening/open and throughout the
/// reverse close spring. Writes only on divergence, so callers may run
/// it every frame.
pub(super) fn mount_menu_portal(
    state: &CupertinoMenuAnchorState,
    portals: &mut Query<(&mut OverlayPortal, &mut Node)>,
) {
    let mounted = state.open || state.closing;
    let display = if mounted {
        Display::Flex
    } else {
        Display::None
    };
    for entity in [state.portal, state.panel].into_iter().flatten() {
        if let Ok((mut portal, mut node)) = portals.get_mut(entity)
            && (portal.open != mounted || node.display != display)
        {
            portal.open = mounted;
            node.display = display;
        }
    }
}

/// Collects `(index, entity)` menu items of `owner`, sorted by index.
pub(super) fn collect_menu_items(
    owner: Entity,
    items: &Query<(Entity, &CupertinoControlPart, &CupertinoMenuOwner)>,
) -> Vec<(usize, Entity)> {
    let mut collected: Vec<(usize, Entity)> = items
        .iter()
        .filter_map(|(entity, part, item_owner)| {
            if item_owner.0 != owner {
                return None;
            }
            let CupertinoControlPart::MenuItem(index) = *part else {
                return None;
            };
            Some((index, entity))
        })
        .collect();
    collected.sort_by_key(|(index, _)| *index);
    collected
}

/// Writes the menu items' tab stops into `commands` and fills a
/// missing/stale `active_index` (WP-25-7/F-11).
///
/// Native `MenuPlugin` navigation gathers only `TabIndex >= 0` rows
/// inside the panel's modal `TabGroup`, so while the menu is mounted
/// (open or closing) *every* enabled row carries `TabIndex(0)` — the
/// Md3 row pattern — instead of the former roving stop (which left
/// the native gather with a single row to wrap onto). When fully
/// closed or disabled, no row is a tab stop. `tabs` holds each item's
/// current `TabIndex` (parallel to `items`) so commands are only
/// issued on divergence.
///
/// `active_index` is the Cupertino-local mirror of the focused row
/// (paint/swipe/type-ahead read it; native focus itself lives in
/// `InputFocus`). It is only filled here when missing or pointing at
/// a gone row — the sync's focus-change mirror and the local
/// pointer/type-ahead observers own every later move, so a swipe
/// onto a row focus never visited is never reverted.
pub(super) fn apply_menu_tab_stops(
    state: &mut CupertinoMenuAnchorState,
    items: &[(usize, Entity)],
    tabs: &[Option<TabIndex>],
    commands: &mut Commands,
) {
    let mounted = state.open || state.closing;
    if state.disabled || !mounted {
        for ((_, entity), tab) in items.iter().zip(tabs) {
            if tab.is_some() {
                commands.entity(*entity).remove::<TabIndex>();
            }
        }
        return;
    }
    let active_missing = state
        .active_index
        .is_none_or(|active| !items.iter().any(|(index, _)| *index == active));
    if active_missing {
        let fallback = state
            .selected_index
            .filter(|selected| items.iter().any(|(index, _)| index == selected))
            .or_else(|| items.first().map(|(index, _)| *index));
        state.active_index = fallback;
    }
    for ((_, entity), tab) in items.iter().zip(tabs) {
        if *tab != Some(TabIndex(0)) {
            commands.entity(*entity).insert(TabIndex(0));
        }
    }
}

/// Mirrors the anchor state into the native focus lifecycle and the
/// focused row into `active_index` (WP-25-7/F-11, the Md3
/// `mirror_menu_focus_state` pattern):
///
/// * While open, `Opening(First)` hands the first enabled row to
///   native focus acquisition in the same frame's `PostUpdate`
///   (Flutter's `setFirstFocus`, `menu_anchor.dart:668`); a menu with
///   no enabled row never enters `Opening` (native acquire would
///   warn every frame). Once closed (including the reverse-spring
///   run) the state settles back to `Closed`, so the native
///   focus-loss close only fires for a genuinely open menu whose
///   focus left the panel. The `Opening` entry is visibility-gated:
///   native acquisition skips rows whose `InheritedVisibility` is
///   `false`, and in a headless host without `VisibilityPlugin`
///   propagation every row keeps that `false` default (the Md3 test
///   harness documents the same requirement). Entering `Opening`
///   there would make the chained focus-loss close kill the menu in
///   its first frame, so wait until a row is gatherable (absent
///   component counts as visible, like the native gather). Full apps
///   propagate every frame and open on schedule; minimal hosts
///   degrade to the pre-native behaviour (open/select/type-ahead
///   work, arrows have no gatherable rows).
/// * *Changes* of the focused entity repoint `active_index` (native
///   arrows/type-ahead move `InputFocus` without touching this
///   state). Tracking the last-seen focus per menu keeps a swipe
///   onto a row focus never visited from being reverted: only an
///   actual focus change repoints the active row.
#[allow(
    clippy::too_many_arguments,
    reason = "the sync's cohesive focus-mirror surface: panel focus query, item cache/queries, and the last-seen focus tracker"
)]
fn mirror_native_menu_focus(
    state: &mut CupertinoMenuAnchorState,
    root: Entity,
    panel_focus: &mut Query<&mut MenuFocusState>,
    item_cache: &HashMap<Entity, Vec<(usize, Entity)>>,
    items_q: &Query<(Entity, &CupertinoControlPart, &CupertinoMenuOwner)>,
    item_visibility: &Query<&InheritedVisibility>,
    focused: Option<Entity>,
    last_focus: &mut HashMap<Entity, Option<Entity>>,
) {
    if let Some(panel) = state.panel
        && let Ok(mut menu_focus) = panel_focus.get_mut(panel)
    {
        if state.open
            && !state.disabled
            && state.item_count > 0
            && *menu_focus == MenuFocusState::Closed
        {
            let gatherable = item_cache.get(&root).map_or_else(
                || {
                    collect_menu_items(root, items_q)
                        .iter()
                        .any(|(_, entity)| item_visibility.get(*entity).map_or(true, |v| v.get()))
                },
                |cached| {
                    cached
                        .iter()
                        .any(|(_, entity)| item_visibility.get(*entity).map_or(true, |v| v.get()))
                },
            );
            if gatherable {
                *menu_focus = MenuFocusState::Opening(NavAction::First);
            }
        } else if !state.open && *menu_focus != MenuFocusState::Closed {
            *menu_focus = MenuFocusState::Closed;
        }
    }

    let seen = last_focus.entry(root).or_insert(None);
    if *seen != focused {
        *seen = focused;
        if state.open
            && !state.disabled
            && let Some(focused_entity) = focused
            && let Some(cached) = item_cache.get(&root)
            && let Some((index, _)) = cached.iter().find(|(_, entity)| *entity == focused_entity)
        {
            state.active_index = Some(*index);
        }
    }
}

/// Syncs the trigger's focus surface (tab stop + halo follow runtime
/// `disabled` flips) and its expanded accessibility state from the
/// anchor state. Writes land only on divergence.
#[allow(
    clippy::too_many_arguments,
    reason = "the sync's trigger-surface queries plus the command queue"
)]
fn sync_menu_trigger_surface(
    state: &CupertinoMenuAnchorState,
    children: &Children,
    parts: &Query<&CupertinoControlPart>,
    trigger_tabs: &Query<(Option<&TabIndex>, Has<CupertinoFocusHalo>)>,
    a11y_q: &mut Query<Option<&mut SemanticsProperties>>,
    commands: &mut Commands,
) {
    let trigger = children.iter().copied().find(|child| {
        parts
            .get(*child)
            .is_ok_and(|part| matches!(part, CupertinoControlPart::MenuTrigger))
    });
    let Some(trigger) = trigger else {
        return;
    };
    if let Ok((tab, has_halo)) = trigger_tabs.get(trigger) {
        if state.disabled {
            if tab.is_some() {
                commands.entity(trigger).remove::<TabIndex>();
            }
            if has_halo {
                commands.entity(trigger).remove::<CupertinoFocusHalo>();
            }
        } else {
            if tab != Some(&TabIndex(0)) {
                commands.entity(trigger).insert(TabIndex(0));
            }
            if !has_halo {
                commands.entity(trigger).insert(CupertinoFocusHalo);
            }
        }
    }
    if let Ok(Some(mut node)) = a11y_q.get_mut(trigger)
        && node.expanded != Some(state.open)
    {
        node.expanded = Some(state.open);
    }
}

/// Escape handling has two converging paths (WP-25-7/F-11): the
/// native `MenuPlugin` popup-hop Escape (a `FocusedInput` on the
/// focused row bubbles to the `MenuPopup` panel and closes through
/// the `On<MenuEvent>` bridge), and the context-menu pattern — the
/// scrim portal is spawned with `dismiss_on_escape: true`, so the
/// foundation portal handler hides it on Escape for hosts without
/// focused-input dispatch. [`step_cupertino_menu_anchor_system`]
/// (and the portal mirroring here) translate the hide into the
/// animated reverse close; the bridge close is idempotent against
/// it. There is no separate Cupertino Escape system.
///
/// Mirrors a portal's open state back into its menu anchor state and keeps
/// the menu's accessibility/focus surface in sync:
///
/// * the trigger's expanded state follows `open`, and its tab stop + halo
///   follow runtime `disabled` flips;
/// * every item's selected state and label follow `selected_index` / the
///   item `Text` (role `MenuItem` re-asserted against the native
///   required node), and every mounted enabled item carries
///   `TabIndex(0)` for the native modal-group gather;
/// * the open state is mirrored into the panel's native
///   `MenuFocusState` (`Closed` → `Opening(First)` while open, back
///   to `Closed` once closed), so `MenuPlugin` acquires focus on
///   open — Flutter's `setFirstFocus` (`menu_anchor.dart:668`) — and
///   owns the focus-loss close;
/// * `active_index` follows *changes* of the focused row (tracked
///   per menu): native arrow/type-ahead focus moves land on the
///   paint/swipe mirror, while a swipe onto a row focus never
///   visited is not reverted.
///
/// Item collection is change-gated: the global per-owner scan
/// ([`collect_menu_items`]) only re-runs when some menu item changed
/// (label `Text`, index/owner part, tab stop, added, or removed — a
/// label change therefore still lands), and the per-menu item
/// section only repaints when the menu state changed, the items
/// changed, or the menu was never seen. Collected lists and the
/// last-seen focus live in [`Local`] caches keyed by menu root
/// (pruned on despawn).
pub(in crate::components::selection) fn sync_cupertino_menu_anchor_system(
    mut menus: Query<(Entity, &mut CupertinoMenuAnchorState, &Children)>,
    mut portals: Query<(&mut OverlayPortal, &mut Node)>,
    parts: Query<&CupertinoControlPart>,
    items_q: Query<(Entity, &CupertinoControlPart, &CupertinoMenuOwner)>,
    item_tabs: Query<(
        &CupertinoControlPart,
        &CupertinoMenuOwner,
        Option<&TabIndex>,
        Has<CupertinoFocusHalo>,
    )>,
    mut a11y_q: Query<Option<&mut SemanticsProperties>>,
    trigger_tabs: Query<(Option<&TabIndex>, Has<CupertinoFocusHalo>)>,
    changed_items: Query<
        (),
        (
            With<CupertinoMenuOwner>,
            Or<(
                Changed<Text>,
                Changed<CupertinoControlPart>,
                Changed<CupertinoMenuOwner>,
                Changed<TabIndex>,
                Added<CupertinoMenuOwner>,
                Added<CupertinoControlPart>,
            )>,
        ),
    >,
    item_labels: Query<&Text>,
    mut removed_items: RemovedComponents<CupertinoControlPart>,
    mut item_cache: Local<HashMap<Entity, Vec<(usize, Entity)>>>,
    mut panel_focus: Query<&mut MenuFocusState>,
    item_visibility: Query<&InheritedVisibility>,
    focus: Option<Res<InputFocus>>,
    mut last_focus: Local<HashMap<Entity, Option<Entity>>>,
    mut commands: Commands,
) {
    let items_dirty = removed_items.read().count() > 0 || changed_items.iter().next().is_some();
    let mut seen_roots: Vec<Entity> = Vec::new();

    for (root, mut state, children) in &mut menus {
        let state_changed = state.is_changed();
        seen_roots.push(root);
        // Portal mirroring.
        if let Some(portal_entity) = state.portal
            && let Ok((mut portal, mut node)) = portals.get_mut(portal_entity)
        {
            if portal.open && !state.open && !state.closing {
                // Shown externally (host flipped the portal directly).
                let _ = state.set_open(true);
            } else if !portal.open && (state.open || state.closing) {
                // Hidden externally: run the animated reverse close
                // instead of snapping (a spring already at rest settles
                // immediately inside `set_open`).
                let _ = state.set_open(false);
                state.active_index = None;
            }
            let mounted = state.open || state.closing;
            if portal.open != mounted {
                portal.open = mounted;
                node.display = if mounted {
                    Display::Flex
                } else {
                    Display::None
                };
            }
        }
        // Keep the panel portal in step with the scrim (both mount
        // together); conditional writes inside make this cheap.
        mount_menu_portal(&state, &mut portals);

        // WP-25-7/F-11 native focus mirrors (panel `MenuFocusState`
        // lifecycle + `active_index` following focus changes).
        mirror_native_menu_focus(
            &mut state,
            root,
            &mut panel_focus,
            &item_cache,
            &items_q,
            &item_visibility,
            focus.as_deref().and_then(InputFocus::get),
            &mut last_focus,
        );

        // Trigger focus surface + expanded state.
        sync_menu_trigger_surface(
            &state,
            children,
            &parts,
            &trigger_tabs,
            &mut a11y_q,
            &mut commands,
        );

        // Items: sync selected state/label and apply the tab stops —
        // gated on a menu-state change, an item change, or first
        // sight of this menu (the collected list is cached).
        let needs_items = state_changed || items_dirty || !item_cache.contains_key(&root);
        if needs_items {
            let collected = if items_dirty || !item_cache.contains_key(&root) {
                let collected = collect_menu_items(root, &items_q);
                item_cache.insert(root, collected.clone());
                collected
            } else {
                item_cache[&root].clone()
            };
            let mut tabs = Vec::with_capacity(collected.len());
            for (index, entity) in &collected {
                // CUP-21: menu items carry no focus halo (Flutter
                // paints none); tab stops are handled by the tab-stop
                // apply below. Strip any legacy marker a pre-existing
                // item may still carry.
                let (tab, has_halo) = match item_tabs.get(*entity) {
                    Ok((_, _, tab, has_halo)) => (tab.copied(), has_halo),
                    Err(_) => (None, false),
                };
                tabs.push(tab);
                if has_halo {
                    commands.entity(*entity).remove::<CupertinoFocusHalo>();
                }
                if let Ok(Some(mut node)) = a11y_q.get_mut(*entity) {
                    if node.role != Role::MenuItem {
                        node.role = Role::MenuItem;
                    }
                    let label = item_labels.get(*entity).ok().map(|text| text.0.as_str());
                    if node.label.as_deref() != label {
                        node.label = label.map(str::to_owned);
                    }
                    let selected = state.selected_index == Some(*index);
                    if node.selected != Some(selected) {
                        node.selected = Some(selected);
                    }
                }
            }
            apply_menu_tab_stops(&mut state, &collected, &tabs, &mut commands);
        }
    }
    item_cache.retain(|root, _| seen_roots.contains(root));
    last_focus.retain(|root, _| seen_roots.contains(root));
}

/// Advances menu-anchor open/close springs, painting the panel scale and
/// opacity and hiding the portal once a close spring settles.
pub(in crate::components::selection) fn step_cupertino_menu_anchor_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    mut menus: Query<&mut CupertinoMenuAnchorState>,
    mut portals: Query<(&mut OverlayPortal, &mut Node)>,
    mut transforms: Query<Option<&mut UiTransform>>,
    mut opacities: Query<Option<&mut UiOpacity>>,
    mut commands: Commands,
) {
    let Some(time) = time else {
        return;
    };
    let dt = time.delta_secs();
    let rm = reduced_motion(theme.as_deref(), motion.as_deref());
    for mut state in &mut menus {
        // Foundation Escape/scrim hid the portal underneath us
        // (`dismiss_on_escape: true`, the context-menu pattern):
        // translate the hide into the animated reverse close and
        // re-show the portal until the spring settles.
        if state.open
            && !state.closing
            && let Some(portal_entity) = state.portal
            && portals
                .get(portal_entity)
                .is_ok_and(|(portal, _)| !portal.open)
        {
            let _ = state.set_open(false);
            state.active_index = None;
            if let Ok((mut portal, mut node)) = portals.get_mut(portal_entity) {
                portal.open = true;
                node.display = Display::Flex;
            }
        }
        // Type-ahead prefixes expire here even while the menu spring is
        // settled: the buffer must not outlive its idle timeout.
        state.expire_type_ahead(dt);
        let was_active = state.open || state.closing;
        let changed = state.advance(dt, rm);
        if !changed && !was_active {
            continue;
        }
        let progress = state.progress.value;
        let scale = progress.clamp(0.001, f32::MAX);
        if let Some(panel) = state.panel {
            match transforms.get_mut(panel) {
                Ok(Some(mut transform)) => {
                    transform.scale = Vec2::splat(scale);
                }
                Ok(None) | Err(_) => {
                    commands
                        .entity(panel)
                        .try_insert(UiTransform::from_scale(Vec2::splat(scale)));
                }
            }
            let panel_opacity = progress.clamp(0.0, 1.0);
            match opacities.get_mut(panel) {
                Ok(Some(mut opacity)) => {
                    opacity.0 = panel_opacity;
                }
                Ok(None) => {
                    commands.entity(panel).try_insert(UiOpacity(panel_opacity));
                }
                Err(_) => {}
            }
        }
        if state.is_close_settled() {
            mount_menu_portal(&state, &mut portals);
        }
    }
}

/// Resolves each menu panel's runtime size from its viewport inputs:
///
/// * width — the authored builder width when set, otherwise Flutter's
///   `_CupertinoMenuWidth.fromScreenWidth` (`cupertino/menu_anchor.dart:
///   116-144`) over the media-query/window screen width and the
///   effective text scale (`TextScaleInputs::factor`, so subtree
///   scalers and media edits land the same frame they change);
/// * max height — the overlay height (the host's laid-out size, then
///   media, then window) minus twice the overlay padding, so the
///   panel's inner `ScrollView` caps long menus inside the viewport
///   instead of clipping them (`cupertino/menu_anchor.dart:1062-1113`).
///
/// Writes land only on divergence, so unknown inputs (headless apps
/// without a window or media resource) leave the spawn-time size
/// untouched.
#[allow(
    clippy::too_many_arguments,
    reason = "the TextScaleInputs bundle plus the optional media/window inputs and the menu/panel/host queries are the cohesive size-resolution surface"
)]
pub(in crate::components::selection) fn sync_cupertino_menu_size_system(
    theme: Option<Res<CupertinoThemeData>>,
    media: Option<Res<MediaQueryData>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut scale_inputs: TextScaleInputs<'_, '_>,
    menus: Query<(Entity, &CupertinoMenuAnchorState)>,
    mut panels: Query<&mut Node>,
    hosts: Query<&ComputedNode>,
) {
    let theme_changed = theme.as_ref().is_some_and(DetectChanges::is_changed);
    // Settles this frame's media-vs-theme factor decision (and drains
    // removals) before any `factor` read below.
    let _ = scale_inputs.dirty(
        theme_changed,
        theme
            .as_deref()
            .map(CupertinoThemeData::effective_text_scale),
    );
    let Some(theme) = theme.as_deref() else {
        return;
    };
    let media_size = media.as_deref().map_or(Vec2::ZERO, |media| media.size);
    let window_size = windows.iter().next().map_or(Vec2::ZERO, |window| {
        Vec2::new(window.width(), window.height())
    });
    let screen_width = positive_or(media_size.x, window_size.x);
    let media_height = positive_or(media_size.y, window_size.y);
    for (root, state) in &menus {
        let Some(panel) = state.panel else {
            continue;
        };
        let Ok(mut node) = panels.get_mut(panel) else {
            continue;
        };
        let resolved_width = state.authored_width_dp.unwrap_or_else(|| {
            cupertino_menu_width_dp(screen_width, scale_inputs.factor(root, theme))
        });
        let desired_width = Val::Px(resolved_width);
        if node.width != desired_width {
            node.width = desired_width;
        }
        let host_height = state
            .host
            .and_then(|host| hosts.get(host).ok())
            .and_then(|computed| {
                let scale = computed.inverse_scale_factor;
                let scale = if scale.is_finite() && scale > 0.0 {
                    scale
                } else {
                    1.0
                };
                let height = computed.size().y * scale;
                (height.is_finite() && height > 0.0).then_some(height)
            });
        if let Some(viewport_height) = host_height
            .or_else(|| (media_height.is_finite() && media_height > 0.0).then_some(media_height))
        {
            let desired_max_height = Val::Px(
                2.0f32
                    .mul_add(-state.overlay_padding_dp, viewport_height)
                    .max(0.0),
            );
            if node.max_height != desired_max_height {
                node.max_height = desired_max_height;
            }
        }
    }
}

/// Returns `primary` when it is a finite positive extent, else
/// `fallback` (the next-best viewport source).
fn positive_or(primary: f32, fallback: f32) -> f32 {
    if primary.is_finite() && primary > 0.0 {
        primary
    } else {
        fallback
    }
}

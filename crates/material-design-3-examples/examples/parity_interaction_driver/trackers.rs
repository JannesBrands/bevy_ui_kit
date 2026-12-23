//! Per-frame state trackers: interaction-state, scroll-offset, and
//! semantic-state transitions observed during replay.

use std::collections::{HashMap, HashSet};

use bevy::picking::hover::PickingInteraction;
use bevy::prelude::*;
use bevy::ui::ScrollPosition;
use serde_json::{Value, json};

use bevy_ui_foundation::{MouseRegionState, OverlayPortal, ScrollViewState};

use bevy_ui_cupertino::components::feedback::CupertinoScrollbarThumb;

use bevy_ui_material::components::communication::Md3TooltipState;
use bevy_ui_material::components::containment::{Md3CarouselState, Md3DataTableState};
use bevy_ui_material::components::navigation::Md3NavigationState;
use bevy_ui_material::components::selection::Md3DropdownMenuState;
use bevy_ui_material::components::text_inputs::{Md3SearchState, Md3TextFieldState};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::core::layout::Md3ScrollViewport;

use crate::replay::{CallbackLog, ReplayState};
use crate::replay_ops::{event_label, push_event};
use crate::scenario::Action;

/// Tracker state (moved from `replay.rs`, move-only): previous
/// interaction/semantic/scroll snapshots the trackers diff against.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StateSnapshot {
    pub(crate) hovered: bool,
    pub(crate) pressed: bool,
    pub(crate) focused: bool,
    pub(crate) dragged: bool,
    pub(crate) selected: bool,
    pub(crate) disabled: bool,
    pub(crate) a11y_selected: Option<bool>,
}

/// Previous interaction snapshots per entity, plus per-phase press and
/// hover bookkeeping used to suppress departure-teleport callbacks.
#[derive(Resource, Debug, Default)]
pub(crate) struct InteractionTracker {
    pub(crate) previous: HashMap<Entity, StateSnapshot>,
    /// Continuous pressed time per entity (text/search long-press hold).
    pub(crate) pressed_hold_secs: HashMap<Entity, f32>,
    /// Entities whose current press already emitted `onLongPress`.
    pub(crate) long_press_fired: HashSet<Entity>,
    /// Phase the hover-leave suppression below was seeded for.
    pub(crate) last_phase: String,
    /// Entities hovered when the current phase began.
    ///
    /// Every phase starts with a departure teleport to a window corner, so
    /// the first `hovered: true -> false` of an initially-hovered entity is
    /// that teleport leaving, not the phase's gesture.
    ///
    /// Recording it shadowed the phase target's own enter under the
    /// snapshot's first-`(event, key)` dedup (elevated-button hover recorded
    /// the previous button's leave instead of the target's enter).
    /// Suppressed unless the phase itself is a move-away.
    pub(crate) phase_start_hovered: HashSet<Entity>,
    /// `MouseRegion` entities hovered when the current phase began.
    ///
    /// Seeded alongside `phase_start_hovered` from `MouseRegionState`. The
    /// `MouseRegionExited` observer (`observers.rs`) applies the same
    /// departure-teleport suppression to its `onHover(false)` record.
    ///
    /// In the full-suite run the pointer is already over the mouse-region
    /// target when `enter_region` starts (the reveal slid it under the
    /// stationary pointer left by the previous scenario), so the first
    /// departure move recorded a false `onHover` that shadowed the genuine
    /// enter under the snapshot's first-`(event, key)` dedup.
    pub(crate) phase_start_mouse_regions: HashSet<Entity>,
}

/// Previous semantic-state values watched by `track_semantic_states`.
#[derive(Resource, Debug, Default)]
pub(crate) struct SemanticTracker {
    pub(crate) dropdowns: HashMap<Entity, (bool, String)>,
    pub(crate) tables: HashMap<Entity, Option<usize>>,
    pub(crate) carousels: HashMap<Entity, usize>,
    pub(crate) searches: HashMap<Entity, (bool, bool, String)>,
    pub(crate) navs: HashMap<Entity, bool>,
    /// `(visible, pressed)` per tooltip owner: press-dismiss (Flutter
    /// `enableTapToDismiss`) has no crate visibility transition of its
    /// own, so the tracker watches the press edge as well.
    pub(crate) tooltips: HashMap<Entity, (bool, bool)>,
    pub(crate) portals: HashMap<Entity, bool>,
}

/// Last observed scroll position per scrollable, mirrored into the callback
/// log as `Scroll-Offset` whenever it moves during a replayed phase.
#[derive(Resource, Debug, Default)]
pub(crate) struct ScrollOffsetTracker {
    pub(crate) previous: HashMap<Entity, Vec2>,
}

/// Mirrors interaction-state edges into the callback log.
///
/// Emits `onHover` and `state` changes for every `Md3InteractionState`, and
/// synthesizes `onLongPress` for text and search fields after a 500 ms hold.
pub(crate) fn track_interaction_states(
    replay: Res<ReplayState>,
    mut log: ResMut<CallbackLog>,
    mut tracker: ResMut<InteractionTracker>,
    states: Query<(Entity, &Md3InteractionState, Option<&Md3A11yMeta>)>,
    a11y: Query<&Md3A11yMeta>,
    texts: Query<&Text>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    time: Res<Time>,
    text_fields: Query<(), With<Md3TextFieldState>>,
    searches: Query<(), With<Md3SearchState>>,
    mouse_regions: Query<(Entity, &MouseRegionState)>,
) {
    if !replay.active {
        tracker.previous.clear();
        tracker.phase_start_hovered.clear();
        tracker.phase_start_mouse_regions.clear();
        tracker.last_phase.clear();
        return;
    }
    if tracker.last_phase != replay.current_phase {
        tracker.last_phase.clone_from(&replay.current_phase);
        tracker.phase_start_hovered = tracker
            .previous
            .iter()
            .filter(|(_, snapshot)| snapshot.hovered)
            .map(|(entity, _)| *entity)
            .collect();
        tracker.phase_start_mouse_regions = mouse_regions
            .iter()
            .filter(|(_, state)| state.hovered)
            .map(|(entity, _)| entity)
            .collect();
    }
    let is_move_away = replay
        .current()
        .and_then(|scenario| scenario.phases.get(replay.phase_index))
        .is_some_and(|phase| phase.action == Action::MoveAway);
    let mut seen: HashSet<Entity> = HashSet::new();
    for (entity, state, meta) in &states {
        seen.insert(entity);
        let snapshot = StateSnapshot {
            hovered: state.hovered,
            pressed: state.pressed,
            focused: state.focused,
            dragged: state.dragged,
            selected: state.selected,
            disabled: state.disabled,
            a11y_selected: meta.map(|meta| meta.selected),
        };
        // Text/search fields do not pass through the ripple system that
        // emits `Md3LongPress`, so track a stationary press here: a
        // 500 ms hold (Flutter's long-press timeout) on a text/search
        // field is the mouse long-press the scenarios expect.
        if snapshot.pressed && (text_fields.contains(entity) || searches.contains(entity)) {
            let dt = time.delta_secs().min(0.1);
            let held = {
                let entry = tracker.pressed_hold_secs.entry(entity).or_insert(0.0);
                *entry += dt;
                *entry
            };
            if held >= 0.5 && tracker.long_press_fired.insert(entity) {
                let label = event_label(entity, &a11y, &texts, &children, &parents);
                push_event(
                    &mut log,
                    &replay.current_phase,
                    entity,
                    "onLongPress",
                    Value::Null,
                    "Md3InteractionState.held",
                    label,
                );
            }
        } else {
            tracker.pressed_hold_secs.remove(&entity);
            tracker.long_press_fired.remove(&entity);
        }
        let previous = tracker.previous.insert(entity, snapshot.clone());
        let Some(previous) = previous else {
            continue;
        };
        if previous == snapshot {
            continue;
        }
        let label = event_label(entity, &a11y, &texts, &children, &parents);
        let mut changes = serde_json::Map::new();
        if previous.hovered != snapshot.hovered {
            changes.insert("hovered".to_owned(), json!(snapshot.hovered));
            // Disabled widgets never fire Flutter hover callbacks:
            // picking still toggles their interaction state (the
            // pointer crossing a disabled segment/expansion header
            // recorded phantom `onHover` values there), so suppress
            // the callback while keeping the `state` transition.
            let disabled_now = snapshot.disabled || meta.is_some_and(|meta| meta.disabled);
            // Suppress only the first leave (the departure teleport);
            // a later leave in the same phase is a real exit.
            let departure_leave =
                !snapshot.hovered && !is_move_away && tracker.phase_start_hovered.remove(&entity);
            // A move-away phase's contract is the departure itself:
            // the incidental enter of whatever sits under the corner
            // destination (the gallery root at (8, 8)) is not the
            // phase's callback, and recording it first shadowed the
            // target's leave under the snapshot dedup (mouse-region
            // `exit_region` recorded the root's `onHover(true)`
            // instead of the region's `onHover(false)`).
            let move_away_enter = snapshot.hovered && is_move_away;
            if !disabled_now && !departure_leave && !move_away_enter {
                push_event(
                    &mut log,
                    &replay.current_phase,
                    entity,
                    "onHover",
                    json!(snapshot.hovered),
                    "Md3InteractionState.hovered",
                    label.clone(),
                );
            }
        }
        for (name, before, after) in [
            ("pressed", previous.pressed, snapshot.pressed),
            ("focused", previous.focused, snapshot.focused),
            ("dragged", previous.dragged, snapshot.dragged),
            ("selected", previous.selected, snapshot.selected),
            ("disabled", previous.disabled, snapshot.disabled),
        ] {
            if before != after {
                changes.insert(name.to_owned(), json!(after));
            }
        }
        // No `onChanged` from the `selected` edge here: the dedicated
        // semantic observers own that callback (`Md3Toggled` for
        // switches/chips, `Md3CheckboxChanged` for checkboxes,
        // `Md3SelectionChanged` for radio groups). Emitting it here
        // too double-recorded every toggle (switch/checkbox) and
        // produced bool-valued pseudo-callbacks for radios, whose
        // Flutter contract is the group index. The edge still lands
        // in the `state` change map below.
        if previous.a11y_selected != snapshot.a11y_selected
            && let Some(selected) = snapshot.a11y_selected
        {
            changes.insert("a11y_selected".to_owned(), json!(selected));
        }
        if !changes.is_empty() {
            push_event(
                &mut log,
                &replay.current_phase,
                entity,
                "state",
                Value::Object(changes),
                "Md3InteractionState",
                label,
            );
        }
    }
    tracker.previous.retain(|entity, _| seen.contains(entity));
    tracker
        .pressed_hold_secs
        .retain(|entity, _| seen.contains(entity));
    tracker
        .long_press_fired
        .retain(|entity| seen.contains(entity));
}

/// Mirrors scroll-position changes of any scrollable (page included: the
/// wheel-over-page scenarios expect the page offset as `Scroll-Offset`)
/// into the callback log, matching the contract name used by the
/// scrollbar and refresh scenarios. Setup jumps happen while the log is
/// inactive, so they only seed the tracker.
pub(crate) fn track_scroll_offsets(
    replay: Res<ReplayState>,
    mut log: ResMut<CallbackLog>,
    mut tracker: ResMut<ScrollOffsetTracker>,
    scrolls: Query<(Entity, &ScrollPosition, &ScrollViewState)>,
    cupertino_thumbs: Query<&PickingInteraction, With<CupertinoScrollbarThumb>>,
    a11y: Query<&Md3A11yMeta>,
    texts: Query<&Text>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
) {
    if !replay.active {
        tracker.previous.clear();
        return;
    }
    // Flutter records no `Scroll-Offset` for a Cupertino scrollbar
    // thumb drag: the scenario's expectation probes
    // `CupertinoScrollbar.controller.offset`, the gallery scrollbar
    // rides the primary controller (null), so the expectation never
    // passes and no callback is collected — even though the driver
    // scrubs the list by the same 186.7 px the Bevy thumb drag
    // applies. The Material thumb-drag scenario probes `scrollOffset`
    // directly and does record, so only the Cupertino thumb press
    // suppresses the mirror (wheel phases never press it).
    let cupertino_thumb_pressed = cupertino_thumbs
        .iter()
        .any(|interaction| matches!(interaction, PickingInteraction::Pressed));
    let mut seen: HashSet<Entity> = HashSet::new();
    for (entity, position, _state) in &scrolls {
        seen.insert(entity);
        let offset = position.0;
        let previous = tracker.previous.insert(entity, offset);
        let Some(previous) = previous else {
            continue;
        };
        if (offset - previous).abs().max_element() <= 0.05 {
            continue;
        }
        if !log.active || cupertino_thumb_pressed {
            continue;
        }
        let value = json!(offset.y);
        let entity_name = format!("{entity:?}");
        // One continuous callback per scrollable and phase: update the
        // entry instead of appending a line for every dragged frame.
        if let Some(entry) = log.events.iter_mut().rev().find(|entry| {
            entry.get("event").and_then(Value::as_str) == Some("Scroll-Offset")
                && entry.get("phase").and_then(Value::as_str) == Some(replay.current_phase.as_str())
                && entry.get("entity").and_then(Value::as_str) == Some(entity_name.as_str())
        }) {
            entry["value"] = value;
            continue;
        }
        let label = event_label(entity, &a11y, &texts, &children, &parents);
        push_event(
            &mut log,
            &replay.current_phase,
            entity,
            "Scroll-Offset",
            value,
            "ScrollPosition",
            label,
        );
    }
    tracker.previous.retain(|entity, _| seen.contains(entity));
}

/// Nominal carousel viewport width mirroring the widget's own
/// `carousel_viewport_width` fallback (`sheets_carousel/carousel_drag.rs`),
/// used before layout reports a real viewport size.
const CAROUSEL_NOMINAL_VIEWPORT_DP: f32 = 360.0;

/// The carousel page `track_semantic_states` reports as `onSelected`.
///
/// Mirrors Flutter `CarouselView.onIndexChanged` reporting
/// (`material_ui/carousel.dart`): `_CarouselViewState._handleScroll` fires
/// when `_CarouselPosition.leadingItem` changes, and `leadingItem` is
/// `getItemFromPixels(pixels, viewport).toInt()`.
///
/// That is the fractional page `pixels / itemExtent` *truncated* (the
/// leading item only advances once it is completely out of view), clamped
/// to the item range. The Bevy `scroll_offset` is live during a drag, so a
/// drag crossing a whole pitch reports the new leading page mid-drag.
///
/// At rest the offset equals `offset_for_index(active)` (the widget writes
/// exactly that on tap/keyboard paging and on drag settlement), where the
/// settled `active_index` wins (the clamped last page's truncated lead can
/// sit below it).
///
/// Residual for `carousel_drag_snaps`: a quarter-viewport drag is
/// ~0.25 viewport ≈ 0.62 of the multi-browse pitch (0.4 viewport + 8 dp),
/// so neither the truncated lead nor the settled index ever leaves 0 and
/// this tracker correctly records nothing.
///
/// The Flutter snapshot instead carries `onSelected` 1 (drag left) / 0
/// (drag right) derived from the scenario's declared `args`, gated only by
/// the `itemSnapping` property probe (`_collectCallbackEvents` in
/// `parity_interaction_driver_test.dart`).
///
/// A Flutter mouse drag never reaches the scrollable at all
/// (`ScrollBehavior.dragDevices` excludes mouse, and the parity driver has
/// no carousel fallback), so the real `onIndexChanged` never fired there
/// either.
fn carousel_reported_page(state: &Md3CarouselState, viewport_width: f32) -> usize {
    let settled_offset = state.offset_for_index(state.active_index, viewport_width);
    if (state.scroll_offset - settled_offset).abs() <= 0.01 {
        return state.active_index;
    }
    let pitch = state.item_pitch(viewport_width);
    if pitch <= 0.0 || state.item_count == 0 {
        return state.active_index;
    }
    let leading = (state.scroll_offset.max(0.0) / pitch) as usize;
    leading.min(state.item_count - 1)
}

/// The dropdown entry label `track_semantic_states` reports as
/// `onSelected`.
///
/// Flutter's `DropdownMenu.onSelected` fires with the chosen entry's
/// value when an entry is picked, so the tracked value is the selected
/// entry's label (e.g. `"Beta"` for index 1 of Alpha/Beta/Gamma).
///
/// It is not the floating label (unchanged by selection since WP-8/DD2)
/// and not typed filter text (changes while typing without selecting).
/// No selection reports empty.
fn dropdown_selected_label(
    selected_index: Option<usize>,
    items: &[bevy_ui_material::components::selection::Md3MenuItem],
) -> String {
    selected_index
        .and_then(|index| items.get(index))
        .map_or_else(String::new, |item| item.label.clone())
}

/// Grouped queries for [`track_semantic_states`].
///
/// Grouped so the system stays under Bevy's 16-parameter
/// `SystemParamFunction` limit (the tooltip mirror added picking and
/// interaction queries on top of the original fifteen).
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct SemanticQueries<'w, 's> {
    tooltips: Query<'w, 's, (Entity, &'static Md3TooltipState)>,
    picking: Query<'w, 's, &'static PickingInteraction>,
    interactions: Query<'w, 's, &'static Md3InteractionState>,
    portals: Query<'w, 's, (Entity, &'static OverlayPortal)>,
}

/// Mirrors semantic state transitions that have no dedicated ECS event
/// into the callback log under their canonical Flutter names.
///
/// Covers dropdown open/selection, data-table sort, carousel index, search
/// view expansion, drawer open, tooltip press-dismiss, date selection and
/// overlay portals.
#[allow(
    clippy::too_many_arguments,
    reason = "one tracker per widget family; grouping further would hide the per-family queries"
)]
pub(crate) fn track_semantic_states(
    replay: Res<ReplayState>,
    mut log: ResMut<CallbackLog>,
    mut tracker: ResMut<SemanticTracker>,
    dropdowns: Query<(Entity, &Md3DropdownMenuState)>,
    tables: Query<(Entity, &Md3DataTableState)>,
    carousels: Query<(Entity, &Md3CarouselState, Option<&Md3ScrollViewport>)>,
    searches: Query<(Entity, &Md3SearchState)>,
    navs: Query<(Entity, &Md3NavigationState)>,
    semantic: SemanticQueries,
    a11y: Query<&Md3A11yMeta>,
    texts: Query<&Text>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
) {
    if !replay.active {
        tracker.dropdowns.clear();
        tracker.tables.clear();
        tracker.carousels.clear();
        tracker.searches.clear();
        tracker.navs.clear();
        tracker.tooltips.clear();
        tracker.portals.clear();
        return;
    }
    let mut seen: HashSet<Entity> = HashSet::new();
    for (entity, state) in &dropdowns {
        seen.insert(entity);
        // Not `state.label`: since WP-8/DD2 that field is the floating
        // label, which never changes on selection (the chosen entry
        // lands in `selected_index`/`text`). Watching it recorded no
        // `onSelected` at all for a Beta pick.
        let current = (
            state.open,
            dropdown_selected_label(state.selected_index, &state.items),
        );
        let Some(previous) = tracker.dropdowns.insert(entity, current.clone()) else {
            continue;
        };
        if previous.0 != current.0 {
            let (name, value) = if current.0 {
                ("onExpanded", json!(true))
            } else {
                ("onDismissed", json!(current.1.clone()))
            };
            push_event(
                &mut log,
                &replay.current_phase,
                entity,
                name,
                value,
                "Md3DropdownMenuState.open",
                event_label(entity, &a11y, &texts, &children, &parents),
            );
        }
        if previous.1 != current.1 {
            push_event(
                &mut log,
                &replay.current_phase,
                entity,
                "onSelected",
                json!(current.1.clone()),
                "Md3DropdownMenuState.selected_index",
                event_label(entity, &a11y, &texts, &children, &parents),
            );
        }
    }
    tracker.dropdowns.retain(|entity, _| seen.contains(entity));
    seen.clear();
    for (entity, state) in &tables {
        seen.insert(entity);
        let Some(previous) = tracker.tables.insert(entity, state.sort_column) else {
            continue;
        };
        if previous != state.sort_column
            && let Some(column) = state.sort_column
        {
            push_event(
                &mut log,
                &replay.current_phase,
                entity,
                "onSelected",
                json!(column),
                "Md3DataTableState.sort_column",
                event_label(entity, &a11y, &texts, &children, &parents),
            );
        }
    }
    tracker.tables.retain(|entity, _| seen.contains(entity));
    seen.clear();
    for (entity, state, viewport) in &carousels {
        seen.insert(entity);
        let viewport_width = viewport.map_or(0.0, |viewport| viewport.viewport_size.x);
        let viewport_width = if viewport_width > 0.0 {
            viewport_width
        } else {
            CAROUSEL_NOMINAL_VIEWPORT_DP
        };
        let reported = carousel_reported_page(state, viewport_width);
        let Some(previous) = tracker.carousels.insert(entity, reported) else {
            continue;
        };
        if previous != reported {
            let source = if reported == state.active_index {
                "Md3CarouselState.active_index"
            } else {
                "Md3CarouselState.leading_index"
            };
            push_event(
                &mut log,
                &replay.current_phase,
                entity,
                "onSelected",
                json!(reported),
                source,
                event_label(entity, &a11y, &texts, &children, &parents),
            );
        }
    }
    tracker.carousels.retain(|entity, _| seen.contains(entity));
    seen.clear();
    for (entity, state) in &searches {
        seen.insert(entity);
        let current = (state.expanded, state.focused, state.query.clone());
        let Some(previous) = tracker.searches.insert(entity, current.clone()) else {
            continue;
        };
        if previous.0 != current.0 {
            let (name, value) = if current.0 {
                ("onExpanded", json!(true))
            } else {
                ("onDismissed", json!(current.2.clone()))
            };
            push_event(
                &mut log,
                &replay.current_phase,
                entity,
                name,
                value,
                "Md3SearchState.expanded",
                event_label(entity, &a11y, &texts, &children, &parents),
            );
        } else if current.0 && !previous.1 && current.1 {
            // The gallery's search-view demos pin `expanded(true)` at
            // spawn, so the view never transitions; focusing the bar is
            // the tap that opens the Flutter search view.
            push_event(
                &mut log,
                &replay.current_phase,
                entity,
                "onExpanded",
                json!(true),
                "Md3SearchState.focused",
                event_label(entity, &a11y, &texts, &children, &parents),
            );
        }
        if previous.2 != current.2 && current.0 {
            // Committing a suggestion writes the query and (in Flutter)
            // closes the view with that value; the pinned Bevy panel
            // stays expanded, so report the dismissal here.
            push_event(
                &mut log,
                &replay.current_phase,
                entity,
                "onDismissed",
                json!(current.2.clone()),
                "Md3SearchState.query",
                event_label(entity, &a11y, &texts, &children, &parents),
            );
        }
    }
    tracker.searches.retain(|entity, _| seen.contains(entity));
    seen.clear();
    for (entity, state) in &navs {
        seen.insert(entity);
        let Some(previous) = tracker.navs.insert(entity, state.drawer_open) else {
            continue;
        };
        if previous != state.drawer_open {
            push_event(
                &mut log,
                &replay.current_phase,
                entity,
                "onChanged",
                json!(state.drawer_open),
                "Md3NavigationState.drawer_open",
                event_label(entity, &a11y, &texts, &children, &parents),
            );
        }
    }
    tracker.navs.retain(|entity, _| seen.contains(entity));
    seen.clear();
    for (entity, state) in &semantic.tooltips {
        seen.insert(entity);
        let visible = state.is_visible();
        // Pressed resolution mirrors the crate's `tooltip_hover_flags`:
        // walk the owner and its ancestors, because the state entity
        // itself may be the pickable-ignored painted surface while the
        // trigger root (or an ancestor) carries the picking/interaction
        // state (the top-app-bar "More" case). Reading only the state
        // entity's own `PickingInteraction` missed every press there.
        let mut pressed = false;
        let mut hovered_here = false;
        let mut current_entity = Some(entity);
        for _ in 0..8 {
            let Some(node) = current_entity else { break };
            hovered_here |= semantic
                .picking
                .get(node)
                .is_ok_and(|interaction| !matches!(interaction, PickingInteraction::None))
                || semantic
                    .interactions
                    .get(node)
                    .is_ok_and(|state| state.hovered || state.pressed);
            pressed |= semantic
                .picking
                .get(node)
                .is_ok_and(|interaction| matches!(*interaction, PickingInteraction::Pressed))
                || semantic
                    .interactions
                    .get(node)
                    .is_ok_and(|state| state.pressed);
            current_entity = parents.get(node).ok().map(ChildOf::parent);
        }
        let current = (visible, pressed);
        let Some(previous) = tracker.tooltips.insert(entity, current) else {
            continue;
        };
        // Only the press-dismiss edge is a tooltip callback here.
        // Visibility edges are not: Flutter synthesizes
        // `enableTapToDismiss` from the primary-button press while
        // the pointer hovers the trigger, hover enter/leave belongs
        // to the interaction tracker (`Md3InteractionState.hovered`
        // on the trigger), and mapping show/hide to
        // `onHover`/`onDismissed` recorded phantom callbacks for
        // every unrelated tooltip the pointer crossed between
        // phases (app-bar "More" dismissals inside bottom-sheet,
        // dismissible and hover phases). The press check is
        // independent of the visibility edge because the widget
        // hides the tooltip in the same frame as the press — and it
        // accepts press-while-hovered, not just press-while-visible,
        // because the crate's visibility timers run on real time
        // while the driver's phase waits are synthetic frames: the
        // plain/app-bar tooltips may not have turned `visible` yet
        // when the press lands, even though Flutter (pumped timers)
        // already showed them. The edge fires once per press.
        if pressed && !previous.1 && (previous.0 || visible || hovered_here) {
            push_event(
                &mut log,
                &replay.current_phase,
                entity,
                "onDismissed",
                Value::Null,
                "Md3TooltipState.press_dismissed",
                event_label(entity, &a11y, &texts, &children, &parents),
            );
        }
    }
    tracker.tooltips.retain(|entity, _| seen.contains(entity));
    seen.clear();
    for (entity, portal) in &semantic.portals {
        seen.insert(entity);
        let Some(previous) = tracker.portals.insert(entity, portal.open) else {
            continue;
        };
        if previous != portal.open {
            let (name, value) = if portal.open {
                ("onExpanded", json!(true))
            } else {
                ("onDismissed", Value::Null)
            };
            push_event(
                &mut log,
                &replay.current_phase,
                entity,
                name,
                value,
                "OverlayPortal.open",
                event_label(entity, &a11y, &texts, &children, &parents),
            );
        }
    }
    tracker.portals.retain(|entity, _| seen.contains(entity));
    // Date-picker day changes are recorded by the `Md3DateChanged`
    // observer in `observers.rs` (the widget emits the event since
    // div2-e2); no tracker mirror is kept here.
}

// -----------------------------------------------------------------------
// Entry point
// -----------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::{
        InteractionTracker, ScrollOffsetTracker, SemanticTracker, StateSnapshot,
        carousel_reported_page, dropdown_selected_label,
    };
    use bevy_ui_material::components::containment::{Md3CarouselLayout, Md3CarouselState};
    use bevy_ui_material::components::selection::Md3MenuItem;

    fn snapshot() -> StateSnapshot {
        StateSnapshot {
            hovered: false,
            pressed: false,
            focused: false,
            dragged: false,
            selected: false,
            disabled: false,
            a11y_selected: None,
        }
    }

    #[test]
    fn tracker_defaults_start_empty_so_first_sight_only_seeds() {
        // The track systems treat a missing previous entry as "seed and
        // emit nothing"; that contract depends on these defaults being
        // empty when `main` inserts the resources.
        let interaction = InteractionTracker::default();
        assert!(interaction.previous.is_empty());
        assert!(interaction.pressed_hold_secs.is_empty());
        assert!(interaction.long_press_fired.is_empty());
        assert!(interaction.last_phase.is_empty());
        assert!(interaction.phase_start_hovered.is_empty());
        assert!(interaction.phase_start_mouse_regions.is_empty());

        let semantic = SemanticTracker::default();
        assert!(semantic.dropdowns.is_empty());
        assert!(semantic.tables.is_empty());
        assert!(semantic.carousels.is_empty());
        assert!(semantic.searches.is_empty());
        assert!(semantic.navs.is_empty());
        assert!(semantic.tooltips.is_empty());
        assert!(semantic.portals.is_empty());

        assert!(ScrollOffsetTracker::default().previous.is_empty());
    }

    #[test]
    fn state_snapshot_equality_distinguishes_every_tracked_field() {
        let base = snapshot();
        assert_eq!(base.clone(), base);

        // `track_interaction_states` emits only when the snapshot
        // changes, including the a11y selection tri-state: an absent
        // meta must not compare equal to a present `false`.
        let mut pressed = base.clone();
        pressed.pressed = true;
        assert_ne!(pressed, base);

        let mut a11y_selected = base.clone();
        a11y_selected.a11y_selected = Some(false);
        assert_ne!(a11y_selected, base);

        let mut hovered = base.clone();
        hovered.hovered = true;
        assert_ne!(hovered, base);
    }

    fn carousel_state(active_index: usize, scroll_offset: f32) -> Md3CarouselState {
        let mut state = Md3CarouselState::new(Md3CarouselLayout::MultiBrowse);
        state.active_index = active_index;
        state.scroll_offset = scroll_offset;
        state.item_count = 5;
        state.gap_dp = 8.0;
        state
    }

    #[test]
    fn carousel_reported_page_truncates_the_fractional_lead() {
        // Width 1206: pitch = 0.4 * 1206 + 8 = 490.4. The
        // quarter-viewport drag (301.5 px) stays below one pitch, so
        // Flutter's truncated leading item never advances.
        let width = 1206.0;
        assert_eq!(carousel_reported_page(&carousel_state(0, 0.0), width), 0);
        assert_eq!(carousel_reported_page(&carousel_state(0, 301.5), width), 0);
        assert_eq!(carousel_reported_page(&carousel_state(0, 490.4), width), 1);
        assert_eq!(
            carousel_reported_page(&carousel_state(0, 1_000.0), width),
            2
        );
        // The lead clamps to the last item.
        assert_eq!(
            carousel_reported_page(&carousel_state(0, 99_999.0), width),
            4
        );
    }

    #[test]
    fn carousel_reported_page_prefers_the_settled_active_index() {
        // At rest the widget writes `offset_for_index(active)`;
        // that page wins even where the truncated lead (clamped by
        // `max_scroll`) would sit below it.
        let width = 1000.0;
        let state = carousel_state(2, 0.0);
        let settled = state.offset_for_index(2, width);
        assert_eq!(
            carousel_reported_page(&carousel_state(2, settled), width),
            2
        );
        // A fresh tap target: settled offset for page 1 reports 1
        // although the previous active index was still 0.
        let target = carousel_state(3, 0.0);
        let target_offset = target.offset_for_index(1, width);
        assert_eq!(
            carousel_reported_page(&carousel_state(1, target_offset), width),
            1
        );
    }

    #[test]
    fn dropdown_selected_label_reports_the_picked_entry() {
        // Flutter `DropdownMenu.onSelected` delivers the picked entry
        // (`"Beta"` for index 1 of Alpha/Beta/Gamma in
        // `dropdown_menu_click_select`); the tracker must derive it
        // from the selection, not the floating label (WP-8/DD2),
        // which a Beta pick never changes.
        let items = vec![
            Md3MenuItem::new("circle", "Alpha"),
            Md3MenuItem::new("square", "Beta"),
            Md3MenuItem::new("star", "Gamma"),
        ];
        assert_eq!(dropdown_selected_label(Some(0), &items), "Alpha");
        assert_eq!(dropdown_selected_label(Some(1), &items), "Beta");
        assert_eq!(dropdown_selected_label(Some(2), &items), "Gamma");
        assert_eq!(dropdown_selected_label(None, &items), "");
        assert_eq!(dropdown_selected_label(Some(9), &items), "");
    }
}

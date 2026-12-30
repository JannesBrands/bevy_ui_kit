//! Native-dispatch keyboard observers (WP-22-5/F-03,
//! WP-23-3/FOK-02+FOK-03).
//!
//! Flutter has one keyboard entry: the key event bubbles from the
//! primary focus up the focus chain (`Focus.onKeyEvent`,
//! `focus_manager.dart:2366-2374`); at each focus node, that node's
//! handler runs and — for a `Shortcuts` node — its bindings resolve
//! through `Actions` before the walk continues upward
//! (`shortcuts.dart:1128-1134`, `actions.dart:995,1040`); traversal
//! (`nextFocus`/`previousFocus` intents) and dismissal fire last.
//! Bevy's mirror of that single entry is `InputDispatchPlugin`: it
//! reads `KeyboardInput` in `PreUpdate` and triggers
//! `FocusedInput<KeyboardInput>` at the focused entity, bubbling
//! through `ChildOf` ancestors to the primary window (upstream's tab
//! observer lives at that window step as an entity observer). This
//! module hangs the foundation keyboard paths on that same bubble
//! instead of polling `KeyboardInput` in `Update` after native
//! widgets already acted:
//!
//! * [`on_focused_key_step`] runs at *every* bubble step:
//!   the step entity's [`super::FocusKeyHandler`] decides first, then
//!   that entity's shortcut step of the shared interleaved walk
//!   (`super::shortcuts_dispatch`, state carried in
//!   `ShortcutWalkInProgress` between steps) resolves any intent a
//!   descendant binding established — override-first per entity —
//!   or establishes its own. A `Handled`/`SkipRemainingHandlers`
//!   handler result, or a consuming shortcut invoke, records the key
//!   in [`super::FocusKeyFrameState`] and stops the bubble with
//!   `propagate(false)` — later handlers, shortcuts, traversal, and
//!   escape dismissal never see the key, exactly as in Flutter. A
//!   native widget that consumes the key at its own step (Button
//!   Enter/Space, a text editor's edits — both `propagate(false)`
//!   upstream) likewise pre-empts every later foundation step.
//!   Interleaving per node is the WP-23-3/FOK-03 fix: a leaf
//!   `ShortcutMap` consumption now beats an ancestor
//!   `FocusKeyHandler`, where the pre-fix window-only shortcut pass
//!   let every ancestor handler run first.
//! * The traversal terminal step (WP-23-3/FOK-02) also lives in
//!   the per-step observer: when `Tab` reaches the topmost chain
//!   entity unresolved and the scope's sequential
//!   `edge_behavior` is not `closedLoop`, foundation traversal owns
//!   the press — it computes the target from the string scope
//!   (`Leave` clears `InputFocus`, `Stop` stays, `ParentScope`
//!   lands after the scope), publishes it, records the key in the
//!   frame state, and stops the bubble *before* the window step.
//!   That last point matters: upstream's tab observer is an
//!   entity observer on the window and runs after every global
//!   observer at the window step (`bevy_ecs` trigger order:
//!   globals, then entity-scoped), so a same-step global observer
//!   cannot pre-empt it — stopping the bubble at the terminal
//!   chain step can, because the window step never happens. With
//!   `closedLoop` (Flutter's default) the press is left to the
//!   native observer, whose wrap is the policy — *only* when the
//!   native engine actually gathers from the focused entity
//!   (WP-25-3/FOK-18: a `closedLoop` focus outside every `TabGroup`
//!   is stepped by the scope here instead, so upstream's
//!   `NoTabGroupForCurrentFocus` recovery cannot jump it into a
//!   foreign group). Without a resolvable scope binding for the
//!   focused entity the step seeds from the scope's own
//!   `focused_id` instead of the target entity (WP-27-2/FOK-02-rest);
//!   with neither, a registered non-`closedLoop` scope still owns
//!   the press (traversal-consumed, focus stays) so Bevy cannot
//!   wrap it uncontrolled either.
//! * [`on_focused_window_dispatch`] runs at the window step and
//!   resolves overlay escape last: an in-flight walk that reached
//!   the window unconsumed has already resolved handlers and
//!   shortcuts per step, so late global handlers, escape (plus the
//!   terminal-step fallback below), and nothing else remain. A
//!   dispatch that started *at* the window (no primary focus, bubble
//!   steps are just the window) ignores the focus tree, shortcut
//!   fallback, and late handlers — only early global handlers run
//!   with the remembered scope surface (or window fallback) origin
//!   (WP-29-1/FOK-14); the terminal `Tab` fallback below still obeys
//!   the scope edge policy. A key a handler stopped is skipped via
//!   [`FocusKeyFrameState`] (the handler may sit on the window step
//!   itself, where same-step observers all run). A `Tab` reaching the
//!   window unresolved — window-direct dispatch, or a chain terminal
//!   step that could not seed from the target entity — runs the same
//!   terminal step from the scope's `focused_id` here
//!   (WP-27-2/FOK-02-rest): upstream's entity-scoped tab observer
//!   still runs after this global one at the same step, so the owned
//!   result is stashed in [`WindowTabCorrection`] and re-asserted
//!   folded into [`super::mirror_input_focus_system`] (`Update`,
//!   before it reads either side) and by
//!   [`apply_window_tab_correction_system`] (`PostUpdate`, after the
//!   `FocusGained` flush), making the net frame result the scope's
//!   edge policy instead of Bevy's wrap.
//!
//! Both observers are gated on the
//! [`super::NativeInputDispatchActive`] probe (latched like the tab
//! probe): while dispatch is absent they are inert and the
//! `Update` polling systems (`handle_key_dispatch_system` merged
//! walk, then traversal, then escape) remain the fallback engine.
//! While dispatch is present those polling systems stand down
//! (draining their readers and folding only), so each key is
//! handled exactly once — through the bubble — and the outcomes
//! recorded in `FocusKeyFrameState` during `PreUpdate` are what
//! the design crates' `Update` keyboard systems consult in the
//! same frame (no per-widget ad-hoc guards for the shared path).
//!
//! Registered by `register_interaction_primitives` alongside the
//! polling systems (which stay registered as the gated fallback).

use super::focus::{FocusScopeState, TraversalEdgeBehavior};
use super::focus_keys::{
    EarlyKeyEventHandlers, FocusKeyFrameState, FocusKeyHandler, KeyDispatchSuspended,
    LateKeyEventHandlers, focused_key_target_resolved, unfocused_dispatch_origin,
};
use super::focus_navigation::{NativeInputDispatchActive, TabGroupGatherable};
use super::focus_surface::FocusEntityMap;
use super::forms::FormGroupState;
use super::overlay_anchor::OverlayHost;
use super::portal::{OverlayPortal, PopScope, PortalOpenOrder, dismiss_escape_press};
use super::shortcuts::{
    ActionDispatcher, ActionListener, Actions, FocusId, Modifiers, ShortcutMap,
};
use super::shortcuts_dispatch::{
    FocusedInputModifiers, ShortcutWalkInProgress, ShortcutWalkState, dispatch_shortcut_chain,
};
use crate::core::self_and_ancestors;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut, SystemParam};
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::TabNavigation;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::window::PrimaryWindow;
use std::collections::HashSet;

/// The window-step chain/portal queries as one parameter, keeping
/// the window observer within Bevy's parameter limit.
#[derive(SystemParam)]
pub(super) struct WindowKeyAccess<'w, 's> {
    /// `FocusKeyHandler`s per entity (window-step handlers).
    handlers: Query<'w, 's, &'static FocusKeyHandler>,
    /// Chord/action surfaces.
    surfaces: Query<
        'w,
        's,
        (
            Entity,
            &'static ShortcutMap,
            Option<&'static Actions>,
            Option<&'static ActionDispatcher>,
            Option<&'static ActionListener>,
            Option<&'static FocusId>,
        ),
    >,
    /// Plain `Actions` per entity (ancestor resolution).
    actions: Query<'w, 's, &'static Actions>,
    /// `ActionListener`s per entity.
    listeners: Query<'w, 's, &'static ActionListener>,
    /// `ChildOf` links for the chain walks.
    parents: Query<'w, 's, &'static ChildOf>,
    /// `FocusId`-carrying entities for target resolution.
    focus_entities: Query<'w, 's, (Entity, &'static FocusId)>,
    /// Escape-dismissal portals.
    portals: Query<'w, 's, (Entity, &'static mut OverlayPortal)>,
    /// `PopScope` vetoes.
    scopes: Query<'w, 's, &'static PopScope>,
    /// Form-group vetoes.
    forms: Query<'w, 's, &'static FormGroupState>,
    /// Overlay hosts (entry-order ranking for the no-focus fallback).
    hosts: Query<'w, 's, &'static OverlayHost>,
    /// Per-entity gatherable gate for the window terminal step
    /// (WP-27-2/FOK-02-rest), bundled here to stay within the
    /// observer parameter budget.
    gatherable: TabGroupGatherable<'w, 's>,
    /// Upstream navigation for the descendant-focus step (#351),
    /// bundled for the same budget reason.
    tab_navigation: TabNavigation<'w, 's>,
}

/// The per-bubble-step queries of the interleaved walk (handlers
/// plus the shortcut surfaces they resolve against).
#[derive(SystemParam)]
pub(super) struct KeyStepAccess<'w, 's> {
    /// `FocusKeyHandler`s per entity.
    handlers: Query<'w, 's, &'static FocusKeyHandler>,
    /// Chord/action surfaces.
    surfaces: Query<
        'w,
        's,
        (
            Entity,
            &'static ShortcutMap,
            Option<&'static Actions>,
            Option<&'static ActionDispatcher>,
            Option<&'static ActionListener>,
            Option<&'static FocusId>,
        ),
    >,
    /// Plain `Actions` per entity (ancestor resolution).
    actions: Query<'w, 's, &'static Actions>,
    /// `ActionListener`s per entity.
    listeners: Query<'w, 's, &'static ActionListener>,
    /// `ChildOf` links (terminal-step and bound-ID resolution).
    parents: Query<'w, 's, &'static ChildOf>,
    /// `FocusId`-carrying entities (bound-ID resolution).
    focus_entities: Query<'w, 's, (Entity, &'static FocusId)>,
    /// Upstream navigation for the descendant-focus step (#351).
    tab_navigation: TabNavigation<'w, 's>,
}

/// Resolves the scope ID bound to `entity` or its nearest bound
/// ancestor (`FocusEntityMap` first, then a carried `FocusId`),
/// walking at most [`crate::core::MAX_ANCESTOR_WALK`] links. Used by the
/// traversal terminal step to find the scope entry the focused
/// entity belongs to.
fn bound_scope_id(
    entity: Entity,
    map: Option<&FocusEntityMap>,
    parents: &Query<&ChildOf>,
    focus_entities: &Query<(Entity, &FocusId)>,
) -> Option<String> {
    self_and_ancestors(entity, parents).find_map(|cursor| {
        map.and_then(|map| map.focus_id_of(cursor))
            .map(ToOwned::to_owned)
            .or_else(|| {
                focus_entities
                    .get(cursor)
                    .ok()
                    .map(|(_, focus_id)| focus_id.0.clone())
            })
    })
}

/// Resolves the entity bound to scope ID `id` (`FocusEntityMap`
/// first, then a carried `FocusId`).
fn entity_of_id(
    id: &str,
    map: Option<&FocusEntityMap>,
    focus_entities: &Query<(Entity, &FocusId)>,
) -> Option<Entity> {
    map.and_then(|map| map.entity_of(id)).or_else(|| {
        focus_entities
            .iter()
            .find(|(_, focus_id)| focus_id.0 == id)
            .map(|(entity, _)| entity)
    })
}

/// The ID a terminal traversal step seeds from (WP-27-2/FOK-02-rest):
/// the target entity's bound scope ID when it resolves to a
/// registered entry, else the scope's own `focused_id` when that is
/// registered — the fallback for focused entities with no scope
/// binding (native-only stops, window-direct dispatch).
fn terminal_seed_id(scope: &FocusScopeState, bound: Option<String>) -> Option<String> {
    bound.filter(|id| scope.is_registered(id)).or_else(|| {
        scope
            .focused_id()
            .filter(|id| scope.is_registered(id))
            .map(str::to_owned)
    })
}

/// The entity the per-entity gatherable gate (WP-25-3/FOK-18) is
/// evaluated for: the original target when it carried a binding,
/// else the seed's bound entity (the scope focus a window-direct
/// dispatch would step from), falling back to the original target.
fn terminal_gate_entity(
    original: Entity,
    bound: Option<&str>,
    seed_entity: Option<Entity>,
) -> Option<Entity> {
    if bound.is_some() {
        Some(original)
    } else {
        seed_entity.or(Some(original))
    }
}

/// Outcome of one scope terminal step ([`run_scope_terminal_step`]).
enum ScopeTerminalStep {
    /// The scope stepped; carries the new focused ID (`None` for the
    /// `leaveFlutterView` clear).
    Stepped(Option<String>),
    /// The scope owns the press but cannot step (no seed entry under
    /// a non-`closedLoop` policy): focus stays where it is.
    ConsumedWithoutStep,
    /// No scope authority over this press (nothing registered):
    /// leave the key to the native/polling engines.
    NotOwned,
}

/// Runs the scope's sequential traversal step for the terminal
/// `Tab`, seeding from `seed` when present (WP-27-2/FOK-02-rest).
/// Without a seed: an empty scope owns nothing; under
/// `closedLoop` the step runs from the scope's current (unset)
/// focus — entry at the first/last traversable, like Flutter's
/// `findFirstFocus`/`findLastFocus` — and under any other edge
/// policy the press is consumed without moving, so upstream's
/// uncontrolled wrap never fires for it.
fn run_scope_terminal_step(
    scope: &mut FocusScopeState,
    seed: Option<&str>,
    backward: bool,
) -> ScopeTerminalStep {
    let step = |scope: &mut FocusScopeState| {
        if backward {
            scope.focus_prev()
        } else {
            scope.focus_next()
        }
        .map(str::to_owned)
    };
    if let Some(seed) = seed {
        if scope.focused_id() != Some(seed) {
            let _ = scope.focus(seed);
        }
        scope.focus_visible = true;
        return ScopeTerminalStep::Stepped(step(scope));
    }
    if scope.order.is_empty() {
        return ScopeTerminalStep::NotOwned;
    }
    scope.focus_visible = true;
    if scope.edge_behavior == TraversalEdgeBehavior::ClosedLoop {
        ScopeTerminalStep::Stepped(step(scope))
    } else {
        ScopeTerminalStep::ConsumedWithoutStep
    }
}

/// Publishes a stepped terminal target to `InputFocus` and returns
/// the entity `InputFocus` should hold afterwards (the correction
/// desired state at the window step): the stepped entity, the
/// pre-existing focus when the stepped ID has no bound entity, or
/// `None` for the `leaveFlutterView` clear.
fn publish_terminal_target(
    target: Option<&str>,
    map: Option<&FocusEntityMap>,
    focus_entities: &Query<(Entity, &FocusId)>,
    mut input_focus: Option<&mut InputFocus>,
) -> Option<Entity> {
    if let Some(id) = target {
        let entity = entity_of_id(id, map, focus_entities);
        let desired = entity.or_else(|| input_focus.as_deref().and_then(InputFocus::get));
        if let (Some(entity), Some(focus)) = (entity, input_focus.as_deref_mut())
            && focus.get() != Some(entity)
        {
            focus.set(entity, FocusCause::Navigated);
        }
        desired
    } else {
        if let Some(focus) = input_focus {
            focus.clear();
        }
        None
    }
}

/// Runs one bubble step of the interleaved handler/shortcut walk
/// (WP-23-3/FOK-03), plus the traversal terminal step (FOK-02).
///
/// At the original target step the modifier/logical-key folds
/// update (presses *and* releases, before any decision), the
/// walk state resets, and the key's frame-state record is cleared
/// (stale decisions from earlier presses never leak into this
/// one). While [`KeyDispatchSuspended`] is set no handler or
/// shortcut runs and the key is marked stopped at the original
/// step (the bubble itself is *not* stopped here — the
/// window-step observer consults the mark and stands down).
/// Otherwise the step entity's handler decides first
/// (`Handled`/`SkipRemainingHandlers` marks the key stopped,
/// clears the walk, and calls `propagate(false)` — Flutter's
/// chain stop, `focus_manager.dart:2378-2391`); then the shared
/// shortcut walk steps this entity. A consuming invoke marks the
/// key shortcut-consumed and stops the bubble; a disabled
/// handler stops the shortcut walk but leaves the bubble running
/// (ancestor handlers and escape dismissal still see the key, as
/// before). At the topmost chain entity — no `ChildOf` parent, or
/// a `PrimaryWindow` parent — an unresolved `Tab` under a
/// non-`closedLoop` sequential edge policy is owned by scope
/// traversal here: the target is computed and published, the key
/// is marked traversal-consumed, and the bubble stops before the
/// window step (see the module docs). The window step itself
/// runs no shortcut/terminal step (chain steps only); handlers
/// on the window entity still run, as before.
#[allow(
    clippy::too_many_arguments,
    reason = "observer wiring; each parameter mirrors one dispatch facet (probe, folds, walk state, scope/focus for the terminal step, chain queries)"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive bubble step: early handlers, press/release handler delivery, shortcut walk, and traversal terminal step"
)]
pub(super) fn on_focused_key_step(
    mut event: On<FocusedInput<KeyboardInput>>,
    probe: Option<Res<NativeInputDispatchActive>>,
    windows: Query<Entity, With<PrimaryWindow>>,
    suspended: Option<Res<KeyDispatchSuspended>>,
    mut frame: Option<ResMut<FocusKeyFrameState>>,
    mut tracked: Option<ResMut<FocusedInputModifiers>>,
    mut walk: Option<ResMut<ShortcutWalkInProgress>>,
    mut scope: Option<ResMut<FocusScopeState>>,
    mut input_focus: Option<ResMut<InputFocus>>,
    map: Option<Res<FocusEntityMap>>,
    gatherable: TabGroupGatherable,
    early: Option<Res<EarlyKeyEventHandlers>>,
    access: KeyStepAccess,
    mut commands: Commands,
) {
    if !probe.is_some_and(|probe| probe.0) {
        return;
    }
    let input = event.input.clone();
    let focused = event.focused_entity;
    let is_original = focused == event.original_event_target();
    let pressed = input.state == ButtonState::Pressed;
    // Window-targeted events are owned by `on_focused_window_dispatch`:
    // both are global observers on the same event, and `ObserverMap`
    // iterates in entity-hash order, so their relative order is not
    // guaranteed. This pass must not clear the key record or run the
    // window handler behind the window observer's back.
    if windows.contains(focused) {
        return;
    }
    if is_original && let Some(tracked) = tracked.as_deref_mut() {
        tracked.observe(&input);
    }
    if is_original && pressed {
        if let Some(frame) = frame.as_deref_mut() {
            frame.clear_key(input.key_code);
        }
        if let Some(walk) = walk.as_deref_mut() {
            walk.state = Some(ShortcutWalkState::new());
        }
    }
    if suspended.is_some_and(|suspended| suspended.0) {
        if is_original && pressed {
            if let Some(frame) = frame.as_deref_mut() {
                frame.mark_stopped(input.key_code);
            }
            if let Some(walk) = walk.as_deref_mut() {
                walk.state = None;
            }
        }
        return;
    }
    // 0. Global early handlers run once at the original target, before
    // the focus tree, for every button state (WP-29-1/FOK-14;
    // Flutter `focus_manager.dart:2337-2366`). A stop suppresses the
    // whole chain, including late handlers and traversal.
    if is_original && let Some(early) = early.as_deref() {
        let result = early.invoke(focused, &input);
        if result.stops_propagation() {
            if pressed {
                if let Some(frame) = frame.as_deref_mut() {
                    frame.mark_stopped(input.key_code);
                }
                if let Some(walk) = walk.as_deref_mut() {
                    walk.state = None;
                }
            }
            event.propagate(false);
            return;
        }
    }
    if !pressed {
        // Releases reach FocusKeyHandler at every bubble step but never
        // start shortcuts, traversal, or a fresh frame record.
        if let Ok(handler) = access.handlers.get(focused)
            && handler.invoke(focused, &input).stops_propagation()
        {
            event.propagate(false);
        }
        return;
    }
    // 1. This entity's FocusKeyHandler (chain steps; the window step
    // runs it in `on_focused_window_dispatch`).
    if let Ok(handler) = access.handlers.get(focused)
        && handler.invoke(focused, &input).stops_propagation()
    {
        if let Some(frame) = frame.as_deref_mut() {
            frame.mark_stopped(input.key_code);
        }
        if let Some(walk) = walk.as_deref_mut() {
            walk.state = None;
        }
        event.propagate(false);
        return;
    }
    // 2. This entity's shortcut step of the interleaved walk.
    // (The pressed set is cloned out of the fold resource so the
    // step can borrow the access queries and commands freely; the
    // set is tiny — held keys — and steps are per-press.)
    let (modifiers, pressed_snapshot) = tracked.as_deref().map_or_else(
        || (Modifiers::NONE, HashSet::new()),
        |tracked| (tracked.modifiers, tracked.pressed_logical_keys.clone()),
    );
    let walk_consumed = if let Some(walk) = walk.as_deref_mut()
        && let Some(state) = walk.state.as_mut()
    {
        state.step(
            focused,
            &input,
            modifiers,
            &pressed_snapshot,
            scope.as_deref(),
            &access.surfaces,
            &access.actions,
            &access.listeners,
            &mut commands,
        );
        state.is_consumed()
    } else {
        false
    };
    if walk_consumed {
        if let Some(frame) = frame.as_deref_mut() {
            frame.mark_shortcut_consumed(input.key_code);
        }
        if let Some(walk) = walk.as_deref_mut() {
            walk.state = None;
        }
        event.propagate(false);
        return;
    }
    // A disabled handler (`FoundDisabled`) stops the shortcut
    // walk (state stays stopped, later steps no-op) but not the
    // bubble: ancestor handlers and escape dismissal still run.
    // 3. Traversal terminal step at the topmost chain entity.
    if input.key_code == KeyCode::Tab && !input.repeat {
        run_traversal_terminal_step(
            &mut event,
            &input,
            focused,
            modifiers,
            &windows,
            &access,
            scope.as_deref_mut(),
            input_focus.as_deref_mut(),
            map.as_deref(),
            &gatherable,
            frame.as_deref_mut(),
            walk.as_deref_mut(),
        );
    }
}

/// The traversal terminal step of [`on_focused_key_step`]
/// (WP-23-3/FOK-02): owns an unresolved `Tab` at the topmost
/// chain entity when the scope's sequential edge policy is not
/// `closedLoop`, publishing the scope-computed target (or the
/// `Leave` clear) to `InputFocus`, marking the key
/// traversal-consumed, and stopping the bubble before the window
/// step so upstream's always-wrapping tab observer never fires
/// for this press. A `closedLoop` press is left to the native
/// observer only when it gathers from the focused entity
/// (WP-25-3/FOK-18): an ungrouped `closedLoop` focus is stepped
/// by the scope here (wrap included) instead of being jumped
/// into a foreign group by upstream's recovery. Without a
/// resolvable scope binding for the target entity the step seeds
/// from the scope's `focused_id` (WP-27-2/FOK-02-rest); with no
/// seed at all a registered non-`closedLoop` scope consumes the
/// press without moving focus.
#[allow(
    clippy::too_many_arguments,
    reason = "terminal-step wiring; each parameter mirrors one dispatch facet (event, scope, focus publication, frame/walk bookkeeping)"
)]
fn run_traversal_terminal_step(
    event: &mut On<FocusedInput<KeyboardInput>>,
    input: &KeyboardInput,
    focused: Entity,
    modifiers: Modifiers,
    windows: &Query<Entity, With<PrimaryWindow>>,
    access: &KeyStepAccess,
    scope: Option<&mut FocusScopeState>,
    mut input_focus: Option<&mut InputFocus>,
    map: Option<&FocusEntityMap>,
    gatherable: &TabGroupGatherable,
    frame: Option<&mut FocusKeyFrameState>,
    walk: Option<&mut ShortcutWalkInProgress>,
) {
    // Topmost chain entity: parentless, or parented by the window
    // (the next bubble step would be the window itself).
    let is_terminal = access
        .parents
        .get(focused)
        .map_or(true, |parent| windows.contains(parent.parent()));
    if !is_terminal {
        return;
    }
    let original = event.original_event_target();
    let backward = modifiers.contains(Modifiers::SHIFT);
    // The scope owns the press when it is registered and can seed a
    // step; without a scope (or with an empty one) a descendant focus
    // is stepped from its ancestor tab stop below (#351).
    let outcome = match scope {
        Some(scope) => {
            let bound_id = bound_scope_id(original, map, &access.parents, &access.focus_entities);
            // WP-27-2/FOK-02-rest: without a resolvable binding the step
            // seeds from the scope's `focused_id` (or owns the press
            // seedless) instead of returning and letting Bevy wrap.
            let seed_id = terminal_seed_id(scope, bound_id.clone());
            let seed_entity = seed_id
                .as_deref()
                .and_then(|id| entity_of_id(id, map, &access.focus_entities));
            let gate_entity = terminal_gate_entity(original, bound_id.as_deref(), seed_entity);
            if scope.edge_behavior == TraversalEdgeBehavior::ClosedLoop
                && gatherable.is_gatherable_for(gate_entity)
            {
                // Flutter's default: Bevy's native observer wraps, which
                // is exactly the policy — leave the press to it. An
                // ungrouped `closedLoop` focus falls through to the scope
                // step below instead (WP-25-3/FOK-18): upstream's gather
                // cannot step from it and would only recover by jumping
                // into a foreign group.
                return;
            }
            run_scope_terminal_step(scope, seed_id.as_deref(), backward)
        }
        None => ScopeTerminalStep::NotOwned,
    };
    match outcome {
        ScopeTerminalStep::NotOwned => {
            // No scope authority: a focus resting on a descendant of
            // a tab stop (a text field's native editor) steps from
            // that ancestor stop here (#351) — upstream cannot step
            // from the descendant, and on a parentless UI root its
            // window observer never even sees the press.
            let owned = input_focus.as_deref_mut().map_or_else(
                || gatherable.ancestor_tab_stop(original).is_some(),
                |focus| {
                    gatherable
                        .step_tab_from_descendant_focus(
                            &access.tab_navigation,
                            focus,
                            original,
                            !backward,
                        )
                        .is_some()
                },
            );
            if !owned {
                return;
            }
        }
        ScopeTerminalStep::ConsumedWithoutStep => {}
        ScopeTerminalStep::Stepped(target) => {
            // Publish the scope result to InputFocus (the mirror would
            // follow next Update; publishing now keeps this frame's
            // readers — and the no-double-step guarantee — consistent).
            let _ = publish_terminal_target(
                target.as_deref(),
                map,
                &access.focus_entities,
                input_focus,
            );
        }
    }
    if let Some(frame) = frame {
        frame.mark_traversal_consumed(input.key_code);
    }
    if let Some(walk) = walk {
        walk.state = None;
    }
    event.propagate(false);
}

/// The owned result of a window-step terminal `Tab`
/// (WP-27-2/FOK-02-rest), pending re-assertion.
///
/// Upstream's entity-scoped tab observer runs after this module's
/// global window observer at the same step and would otherwise
/// overwrite the scope result with its always-wrap (or
/// recovery-jump) step. The correction folds into
/// [`super::mirror_input_focus_system`] (`Update`, before it reads
/// either side) and into the `PostUpdate` correction system
/// (after upstream's `FocusGained` flush, whose
/// scope-syncing observer follows Bevy's step), so the net frame
/// result is the scope's edge policy.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct WindowTabCorrection {
    /// Correction phase: `0` = nothing pending, `1` = awaiting the
    /// `Update` re-assertion, `2` = awaiting the `PostUpdate`
    /// re-assertion (after upstream's `FocusGained` flush, whose
    /// observer re-syncs the scope from Bevy's wrong step — final
    /// for the `leaveFlutterView` clear, which records no gaining
    /// change of its own to overwrite it).
    phase: u8,
    /// The `InputFocus` target the terminal step published
    /// (`None` = cleared, the `leaveFlutterView` result).
    target: Option<Entity>,
    /// The scope's focused ID after the terminal step.
    scope_focused: Option<String>,
}

/// Re-asserts a pending [`WindowTabCorrection`] (WP-27-2/FOK-02-rest):
/// upstream's window tab observer runs after the global window
/// observer that owned the press, so by `Update` `InputFocus` (and,
/// via `FocusGained`, the scope) may hold Bevy's wrap instead of the
/// scope's edge-policy result. The two passes restore both sides:
/// the `Update` pass runs folded into
/// [`super::mirror_input_focus_system`] before it reads either
/// side (a separate `Update` system perturbs the executor's
/// deferred-apply grouping enough to break unrelated deferred
/// writes, WP-27-2), and the `PostUpdate` pass
/// ([`apply_window_tab_correction_system`]) runs after the
/// `FocusGained` flush — so the owned result is the frame's final
/// state. Without a native tab engine registered the restores are
/// no-op re-assertions of the already-published target.
pub(super) fn apply_window_tab_correction(
    pending: Option<&mut WindowTabCorrection>,
    input_focus: Option<&mut InputFocus>,
    scope: Option<&mut FocusScopeState>,
) {
    let Some(pending) = pending else {
        return;
    };
    if pending.phase == 0 {
        return;
    }
    let finishing = pending.phase >= 2;
    pending.phase = if finishing { 0 } else { 2 };
    let target = pending.target;
    let scope_focused = pending.scope_focused.clone();
    if finishing {
        pending.target = None;
        pending.scope_focused = None;
    }
    if let Some(scope) = scope
        && scope.focused != scope_focused
    {
        scope.focused.clone_from(&scope_focused);
    }
    if let Some(focus) = input_focus {
        match target {
            Some(entity) => {
                if focus.get() != Some(entity) {
                    focus.set(entity, FocusCause::Navigated);
                }
            }
            None => focus.clear(),
        }
    }
}

/// The `PostUpdate` correction pass (WP-27-2/FOK-02-rest): runs
/// [`apply_window_tab_correction`] after upstream's
/// `FocusGained` flush (`InputFocusSystems::FocusChangeEvents`),
/// whose scope-syncing observer follows Bevy's same-step wrap.
/// The `Update` pass is folded into
/// [`super::mirror_input_focus_system`] instead of a separate
/// system (see [`apply_window_tab_correction`]).
pub(super) fn apply_window_tab_correction_system(
    mut pending: Option<ResMut<WindowTabCorrection>>,
    mut input_focus: Option<ResMut<InputFocus>>,
    mut scope: Option<ResMut<FocusScopeState>>,
) {
    apply_window_tab_correction(
        pending.as_deref_mut(),
        input_focus.as_deref_mut(),
        scope.as_deref_mut(),
    );
}

/// The window-step traversal terminal step (WP-27-2/FOK-02-rest):
/// owns a `Tab` the chain terminal step could not (window-direct
/// dispatch has no chain steps; an unbound target seeds from the
/// scope's `focused_id` instead without reaching this point — see
/// [`run_traversal_terminal_step`]). The `closedLoop`-gatherable
/// case is left to upstream's observer exactly as at the chain
/// step. Returns `true` when the press was owned (the caller then
/// returns without resolving escape for it).
#[allow(
    clippy::too_many_arguments,
    reason = "terminal-step wiring; each parameter mirrors one dispatch facet (event, scope, focus publication, frame/walk bookkeeping, pending correction)"
)]
fn run_window_traversal_terminal_step(
    event: &mut On<FocusedInput<KeyboardInput>>,
    input: &KeyboardInput,
    modifiers: Modifiers,
    scope: Option<&mut FocusScopeState>,
    input_focus: Option<&mut InputFocus>,
    map: Option<&FocusEntityMap>,
    parents: &Query<&ChildOf>,
    focus_entities: &Query<(Entity, &FocusId)>,
    gatherable: &TabGroupGatherable,
    nav: &TabNavigation,
    frame: Option<&mut FocusKeyFrameState>,
    walk: Option<&mut ShortcutWalkInProgress>,
    pending: Option<&mut WindowTabCorrection>,
) -> bool {
    let Some(scope) = scope else {
        return false;
    };
    let original = event.original_event_target();
    let bound_id = bound_scope_id(original, map, parents, focus_entities);
    let seed_id = terminal_seed_id(scope, bound_id.clone());
    let seed_entity = seed_id
        .as_deref()
        .and_then(|id| entity_of_id(id, map, focus_entities));
    let gate_entity = terminal_gate_entity(original, bound_id.as_deref(), seed_entity);
    if scope.edge_behavior == TraversalEdgeBehavior::ClosedLoop
        && gatherable.is_gatherable_for(gate_entity)
    {
        return false;
    }
    let mut desired_focus = input_focus;
    let outcome = run_scope_terminal_step(
        scope,
        seed_id.as_deref(),
        modifiers.contains(Modifiers::SHIFT),
    );
    let scope_focused = scope.focused.clone();
    let target = match outcome {
        ScopeTerminalStep::NotOwned => {
            // Same descendant-focus fallback as the chain step
            // (#351): step from the ancestor tab stop and let the
            // correction below re-assert it over upstream's same-step
            // observer (which cannot step from a descendant).
            match desired_focus.as_deref_mut() {
                Some(focus) => match gatherable.step_tab_from_descendant_focus(
                    nav,
                    focus,
                    original,
                    !modifiers.contains(Modifiers::SHIFT),
                ) {
                    Some(target) => Some(target),
                    None => return false,
                },
                None => return false,
            }
        }
        ScopeTerminalStep::ConsumedWithoutStep => desired_focus.and_then(|focus| focus.get()),
        ScopeTerminalStep::Stepped(stepped) => {
            publish_terminal_target(stepped.as_deref(), map, focus_entities, desired_focus)
        }
    };
    if let Some(frame) = frame {
        frame.mark_traversal_consumed(input.key_code);
    }
    if let Some(walk) = walk {
        walk.state = None;
    }
    if let Some(pending) = pending {
        pending.phase = 1;
        pending.target = target;
        pending.scope_focused = scope_focused;
    }
    event.propagate(false);
    true
}

/// The window-targeted shortcut fallback of
/// [`on_focused_window_dispatch`]: resolves the full shortcut chain
/// for `target` and, on a consuming invoke, records the key and
/// stops the bubble. Returns `true` when consumed.
#[allow(
    clippy::too_many_arguments,
    reason = "window fallback wiring; each parameter mirrors one dispatch facet (event, target, folds, scope, chain queries, frame state, commands)"
)]
fn run_window_shortcut_fallback(
    event: &mut On<FocusedInput<KeyboardInput>>,
    input: &KeyboardInput,
    target: Entity,
    tracked: Option<&FocusedInputModifiers>,
    scope: Option<&FocusScopeState>,
    access: &WindowKeyAccess,
    frame: Option<&mut FocusKeyFrameState>,
    commands: &mut Commands,
) -> bool {
    let (modifiers, pressed) = tracked.map_or_else(
        || (Modifiers::NONE, HashSet::new()),
        |tracked| (tracked.modifiers, tracked.pressed_logical_keys.clone()),
    );
    let (_stopped, _invoked, consumed) = dispatch_shortcut_chain(
        target,
        input,
        modifiers,
        &pressed,
        scope,
        &access.surfaces,
        &access.actions,
        &access.listeners,
        &access.parents,
        commands,
    );
    if consumed {
        if let Some(frame) = frame {
            frame.mark_shortcut_consumed(input.key_code);
        }
        event.propagate(false);
    }
    consumed
}

/// Resolves overlay escape at the window step (WP-22-5/F-03 as
/// amended by WP-23-3/FOK-03).
///
/// Only the `PrimaryWindow` bubble step resolves: native widgets
/// and focus handlers on the path already had their chance to
/// consume the key (a consumed key never reaches the window),
/// and a key a handler stopped is additionally skipped via
/// [`FocusKeyFrameState`] (the handler may sit on the window
/// step itself, where same-step observers all run). When the
/// interleaved walk is still in flight it reached the window
/// unconsumed — handlers and shortcuts already resolved per
/// step — so only the traversal fallback and escape remain; when
/// no walk ever started (the dispatch targeted the window
/// directly, no focused entity), the full shortcut chain resolves
/// here first (the pre-FOK-03 window behavior), and a consuming
/// invoke suppresses escape. An unowned `Tab` then runs the
/// window terminal step (WP-27-2/FOK-02-rest, see
/// [`run_window_traversal_terminal_step`]). An unowned `Escape`
/// dismisses through the portal module's
/// shared `dismiss_escape_press` core (focus chain deepest-first,
/// else the single topmost portal with its `PopScope` veto) and
/// propagates `false` when a candidate was offered the press.
#[allow(
    clippy::too_many_arguments,
    reason = "observer wiring; each parameter mirrors one dispatch facet (probe, window seat, frame state, target resolution, chain/portal queries)"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive window-step dispatch: reset, window handler, shortcut fallback, traversal terminal step, and escape dismissal"
)]
pub(super) fn on_focused_window_dispatch(
    mut event: On<FocusedInput<KeyboardInput>>,
    probe: Option<Res<NativeInputDispatchActive>>,
    windows: Query<Entity, With<PrimaryWindow>>,
    mut tracked: Option<ResMut<FocusedInputModifiers>>,
    suspended: Option<Res<KeyDispatchSuspended>>,
    mut frame: Option<ResMut<FocusKeyFrameState>>,
    mut walk: Option<ResMut<ShortcutWalkInProgress>>,
    mut scope: Option<ResMut<FocusScopeState>>,
    mut input_focus: Option<ResMut<InputFocus>>,
    map: Option<Res<FocusEntityMap>>,
    early: Option<Res<EarlyKeyEventHandlers>>,
    late: Option<Res<LateKeyEventHandlers>>,
    mut access: WindowKeyAccess,
    mut open_order: Option<ResMut<PortalOpenOrder>>,
    mut tab_correction: Option<ResMut<WindowTabCorrection>>,
    mut commands: Commands,
) {
    if !probe.is_some_and(|probe| probe.0) {
        return;
    }
    let input = event.input.clone();
    let is_window_target = windows.contains(event.focused_entity);
    let is_original = event.focused_entity == event.original_event_target();
    if !is_window_target {
        return;
    }
    let pressed = input.state == ButtonState::Pressed;
    // The window observer owns modifier tracking and per-key reset for
    // window-targeted presses; `on_focused_key_step` stands down for
    // them because observer order between the two is hash-defined.
    if is_original && let Some(tracked) = tracked.as_deref_mut() {
        tracked.observe(&input);
    }
    if is_original
        && pressed
        && let Some(frame) = frame.as_deref_mut()
    {
        frame.clear_key(input.key_code);
    }
    if suspended.is_some_and(|suspended| suspended.0) {
        if is_original && pressed {
            if let Some(frame) = frame.as_deref_mut() {
                frame.mark_stopped(input.key_code);
            }
            if let Some(walk) = walk.as_deref_mut() {
                walk.state = None;
            }
        }
        return;
    }
    // A primary focus exists only when `InputFocus` names a non-window
    // entity (WP-29-1/FOK-14). Without one the focus tree, shortcut
    // chain, and late handlers are ignored like Flutter's
    // no-primary-focus case; only early handlers run, fed with the
    // remembered scope surface or root/window fallback origin.
    let target = focused_key_target_resolved(input_focus.as_deref())
        .filter(|entity| !windows.contains(*entity));
    if is_original {
        let origin = target.unwrap_or_else(|| {
            unfocused_dispatch_origin(
                scope.as_deref(),
                map.as_deref(),
                &access.focus_entities,
                event.focused_entity,
            )
        });
        if let Some(early) = early.as_deref() {
            let result = early.invoke(origin, &input);
            if result.stops_propagation() {
                if pressed {
                    if let Some(frame) = frame.as_deref_mut() {
                        frame.mark_stopped(input.key_code);
                    }
                    if let Some(walk) = walk.as_deref_mut() {
                        walk.state = None;
                    }
                }
                event.propagate(false);
                return;
            }
        }
    }
    if !pressed {
        // Window-directed releases only ran the early handlers above;
        // bubbled chain releases run the window step handler and late
        // handlers without starting shortcuts, traversal, or escape.
        if !is_original {
            if let Ok(handler) = access.handlers.get(event.focused_entity)
                && handler
                    .invoke(event.focused_entity, &input)
                    .stops_propagation()
            {
                event.propagate(false);
                return;
            }
            if !frame
                .as_deref()
                .is_some_and(|frame| frame.stops(input.key_code))
                && let Some(target) = target
                && let Some(late) = late.as_deref()
                && late.invoke(target, &input).stops_propagation()
            {
                event.propagate(false);
            }
        }
        return;
    }
    // 1. The window entity's own FocusKeyHandler (chain steps run in
    // `on_focused_key_step`); ignored entirely without a primary focus.
    if target.is_some()
        && let Ok(handler) = access.handlers.get(event.focused_entity)
        && handler
            .invoke(event.focused_entity, &input)
            .stops_propagation()
    {
        if let Some(frame) = frame.as_deref_mut() {
            frame.mark_stopped(input.key_code);
        }
        if let Some(walk) = walk.as_deref_mut() {
            walk.state = None;
        }
        event.propagate(false);
        return;
    }
    if frame
        .as_deref()
        .is_some_and(|frame| frame.stops(input.key_code))
    {
        if let Some(walk) = walk.as_deref_mut() {
            walk.state = None;
        }
        return;
    }
    let walk_in_flight = walk.as_deref().is_some_and(|walk| walk.state.is_some());
    if let Some(walk) = walk.as_deref_mut() {
        walk.state = None;
    }

    if let Some(target) = target {
        // Shortcuts first (Flutter's `ShortcutManager`/`Actions` walk):
        // only when no bubble walk ran — an in-flight walk already
        // resolved them per step. No scope-remembered target is seeded
        // here: without a primary focus the window fallback is ignored.
        if !walk_in_flight
            && run_window_shortcut_fallback(
                &mut event,
                &input,
                target,
                tracked.as_deref(),
                scope.as_deref(),
                &access,
                frame.as_deref_mut(),
                &mut commands,
            )
        {
            return;
        }
        // Late global handlers run once the focus tree and its shortcuts
        // left the event unhandled (Flutter `focus_manager.dart:2395-2415`).
        if let Some(late) = late.as_deref() {
            let result = late.invoke(target, &input);
            if result.stops_propagation() {
                if let Some(frame) = frame.as_deref_mut() {
                    frame.mark_stopped(input.key_code);
                }
                if let Some(walk) = walk.as_deref_mut() {
                    walk.state = None;
                }
                event.propagate(false);
                return;
            }
        }
    }

    // Then the traversal terminal fallback for an unowned `Tab`
    // (WP-27-2/FOK-02-rest): window-direct dispatch had no chain
    // step to own it, and a chain step that could not seed from
    // its target already returned above — here the scope's
    // `focused_id` seeds instead, so Bevy's window wrap cannot
    // fire uncontrolled. The owned result is stashed for the
    // `Update` correction (upstream's same-step entity observer
    // still runs after this global one).
    if input.key_code == KeyCode::Tab && !input.repeat {
        let modifiers = tracked
            .as_deref()
            .map_or(Modifiers::NONE, |tracked| tracked.modifiers);
        if run_window_traversal_terminal_step(
            &mut event,
            &input,
            modifiers,
            scope.as_deref_mut(),
            input_focus.as_deref_mut(),
            map.as_deref(),
            &access.parents,
            &access.focus_entities,
            &access.gatherable,
            &access.tab_navigation,
            frame.as_deref_mut(),
            walk.as_deref_mut(),
            tab_correction.as_deref_mut(),
        ) {
            return;
        }
    }

    // Then overlay escape dismissal for an unowned `Escape`.
    if input.key_code == KeyCode::Escape {
        // Learn open transitions before ranking, mirroring the
        // polling pass (the shared stamp resource keeps both
        // paths' ranks consistent).
        if let Some(order) = open_order.as_deref_mut() {
            order.observe(
                access
                    .portals
                    .iter()
                    .map(|(entity, portal)| (entity, portal.open)),
            );
        }
        if dismiss_escape_press(
            target,
            &mut access.portals,
            &access.scopes,
            &access.forms,
            &access.parents,
            &access.hosts,
            open_order.as_deref(),
            &mut commands,
        ) {
            event.propagate(false);
        }
    }
}

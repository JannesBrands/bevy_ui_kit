//! Shortcut dispatch resolution along the focused entity's chain
//! (Flutter's `ShortcutManager` / `Actions.invoke` walk,
//! `shortcuts.dart` + `actions.dart`).
//!
//! WP-23-3/FOK-03+FOK-06 routing contract — one interleaved walk
//! per key event, leaf-to-root over the focused entity's `ChildOf`
//! chain, both engines (polling fallback and the WP-22-5
//! `FocusedInput` bubble) sharing the step function
//! [`ShortcutWalkState::step`]:
//!
//! 1. At *each* chain entity, the entity's
//!    [`super::FocusKeyHandler`] runs first; `Handled` /
//!    `SkipRemainingHandlers` stops the whole walk (recorded in
//!    [`super::FocusKeyFrameState`], so shortcuts, traversal, and
//!    escape dismissal never see the key). Only then does the
//!    entity's shortcut step run.
//!
//!    Because the steps interleave per node — Flutter's `Shortcuts`
//!    focus node sits *in* the leaf-to-root `onKeyEvent` chain
//!    (`shortcuts.dart:1128-1141`) — a leaf `ShortcutMap` consumption
//!    beats an ancestor `FocusKeyHandler`, and an ancestor `Handled`
//!    beats a root shortcut.
//!
//!    (Pre-WP-23-3 every handler in the chain ran before any shortcut
//!    resolution, so an ancestor handler always won.)
//! 2. The first surface with a matching activator establishes the
//!    intent.
//!
//!    At *every* subsequent entity — and at the binding entity
//!    itself — the established intent resolves override-first: the
//!    entity's [`super::ActionDispatcher`] override wins over its
//!    [`super::Actions`].
//!
//!    The binding entity receives itself as the handler target; an
//!    ancestor's override answering a descendant-established intent
//!    receives the binding entity as target and triggers
//!    `ActionInvoked` on the ancestor owner — WP-23-3/FOK-06, closing
//!    the unreachable-ancestor-override gap.
//!
//!    `NotFound` continues the walk (a later entity's own binding
//!    then replaces the intent, as before), `FoundDisabled` and
//!    consuming `Invoked` stop it, `InvokedNotConsumed` lets the chain
//!    continue upward.
//! 3. There is **no global fallback** (WP-10 removed it): without a
//!    focused entity nothing dispatches, mirroring Flutter's
//!    no-primary-focus ignore (`focus_manager.dart:2331-2334`) — a
//!    root-most `Shortcuts` surface only answers while focus is
//!    inside its subtree.
//!
//! Surfaces with a [`super::FocusId`] only participate while that ID
//! is the focused entry of [`super::FocusScopeState`].
//!
//! Matching [`super::ActionListener`] callbacks run on the owning
//! entity of the invoked handler and on the shortcut surface when
//! those differ, after the handler ran; [`super::ActionInvoked`] is
//! triggered on the owner by the invoke itself.
//!
//! Activator matching (WP-23-3/FOK-05) runs over the full pressed
//! [`KeyboardInput`] — physical key code, logical key, produced text,
//! held modifiers, and the folded pressed logical-key set decide
//! together (see `super::shortcut_activators`).
//!
//! Modifiers are the held state at each event in the message stream
//! (Flutter's `HardwareKeyboard`, `shortcuts.dart:576-580`), folded
//! across frames and combined with the [`ButtonInput<KeyCode>`]
//! snapshot when present.
//!
//! A message-only or headless host without a maintained snapshot
//! still matches Ctrl/Super chords (see `super::focus_keys`).
//!
//! WP-22-5/F-03: while native `FocusedInput` dispatch is live
//! ([`super::NativeInputDispatchActive`] + a primary window), the
//! bubble observer in `super::focus_dispatch` runs this same
//! interleaved walk during `PreUpdate` dispatch.
//!
//! The walk takes one step per bubble step (state carried in
//! [`ShortcutWalkInProgress`]) after native widgets on the path had
//! their chance to consume the key, and calls `propagate(false)` when
//! a consuming invoke owns the key.
//!
//! The polling systems below then only drain/fold and stand down.
//!
//! The merged polling walk ([`handle_key_dispatch_system`]) is the
//! no-dispatch twin: one system running handlers and shortcuts
//! interleaved per event.
//!
//! The legacy separate systems (`handle_focus_keys_system` /
//! [`handle_shortcuts_system`]) stay registered as drain-only
//! stand-downs behind it (and remain the engine when used standalone
//! without the interaction primitives).

use super::focus::FocusScopeState;
use super::focus_keys::{
    EarlyKeyEventHandlers, FocusKeyFrameState, FocusKeyHandler, InterleavedKeyDispatchRegistered,
    KeyDispatchSuspended, LateKeyEventHandlers, collect_key_events_with_state,
    collect_pressed_key_events_with_state, focused_key_target_resolved,
    observe_pressed_logical_key, unfocused_dispatch_origin,
};
use super::focus_navigation::{NativeInputDispatchActive, native_dispatch_owns};
use super::focus_surface::FocusEntityMap;
use super::shortcuts::{
    ActionDispatcher, ActionListener, Actions, FocusId, InvokeOutcome, Modifiers, ShortcutMap,
};
use crate::core::{MAX_ANCESTOR_WALK, ancestor_chain};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::MessageReader;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, SystemParam};
use bevy::input::ButtonInput;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::window::PrimaryWindow;
use std::collections::HashSet;

/// Held-modifier + pressed-logical-key folds for the `FocusedInput`
/// shortcut observer (WP-22-5/F-03, WP-23-3/FOK-05).
///
/// The polling dispatcher folds the modifier and logical-key
/// streams into system-`Local`s; observers have no `Local`, so the
/// dispatch path keeps the same folds in this resource.
///
/// It is initialized by `register_interaction_primitives` and updated
/// at the original target of every dispatched press/release, exactly
/// like the polling collector.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct FocusedInputModifiers {
    /// Held modifier fold (Alt/Control/Shift/Super bits).
    pub modifiers: Modifiers,
    /// Pressed logical keys at the current stream position
    /// (Flutter's `HardwareKeyboard.logicalKeysPressed`).
    pub pressed_logical_keys: HashSet<Key>,
}

impl FocusedInputModifiers {
    /// Folds one dispatched message into both folds.
    pub(super) fn observe(&mut self, message: &KeyboardInput) {
        self.modifiers = self.modifiers.observe_keyboard_input(message);
        observe_pressed_logical_key(&mut self.pressed_logical_keys, message);
    }
}

/// Steppable state of one event's fused handler/shortcut walk
/// (WP-23-3/FOK-03).
///
/// The polling walk drives it in a loop over the ancestor chain;
/// the `FocusedInput` bubble drives it one bubble step at a time
/// via [`ShortcutWalkInProgress`].
///
/// The first matching activator establishes `current_intent`; every
/// later entity resolves that intent override-first (see the module
/// docs).
#[derive(Debug, Default)]
pub(super) struct ShortcutWalkState {
    current_intent: Option<String>,
    binding_entity: Option<Entity>,
    stopped: bool,
    consumed: bool,
    invoked_owners: Vec<Entity>,
    notified_listeners: Vec<Entity>,
}

/// Resolves `intent` at one entity override-first (WP-23-3/FOK-06):
/// the entity's [`ActionDispatcher`] override wins over its
/// [`Actions`]; the handler receives `target` (the binding entity)
/// and `ActionInvoked` targets `owner` (the resolving entity).
fn resolve_intent(
    dispatcher: Option<&ActionDispatcher>,
    actions: Option<&Actions>,
    intent: &str,
    target: Entity,
    owner: Entity,
    commands: &mut Commands,
) -> InvokeOutcome {
    let mut outcome = dispatcher.map_or(InvokeOutcome::NotFound, |dispatcher| {
        dispatcher.invoke_for(intent, target, owner, &mut *commands)
    });
    if outcome == InvokeOutcome::NotFound
        && let Some(actions) = actions
    {
        outcome = actions.invoke_for(intent, target, owner, &mut *commands);
    }
    outcome
}

impl ShortcutWalkState {
    /// A fresh walk with no established intent.
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Whether the walk ended (consuming invoke, disabled handler,
    /// or a handler stop recorded by the caller).
    #[must_use]
    pub(super) const fn is_stopped(&self) -> bool {
        self.stopped
    }

    /// Whether a consuming invoke owns the key.
    #[must_use]
    pub(super) const fn is_consumed(&self) -> bool {
        self.consumed
    }

    /// One entity's shortcut step of the fused walk (see the
    /// module docs for the override-first resolution rule).
    #[allow(
        clippy::too_many_arguments,
        reason = "one cohesive chain step over the shortcut surfaces; each query mirrors one dispatch facet"
    )]
    pub(super) fn step(
        &mut self,
        entity: Entity,
        event: &KeyboardInput,
        modifiers: Modifiers,
        pressed_logical_keys: &HashSet<Key>,
        scope: Option<&FocusScopeState>,
        surfaces: &Query<(
            Entity,
            &ShortcutMap,
            Option<&Actions>,
            Option<&ActionDispatcher>,
            Option<&ActionListener>,
            Option<&FocusId>,
        )>,
        actions_query: &Query<&Actions>,
        listeners_query: &Query<&ActionListener>,
        commands: &mut Commands,
    ) {
        if self.stopped {
            return;
        }
        let focus_gate_passes = |focus_id: Option<&FocusId>| {
            focus_id.is_none_or(|focus_id| {
                scope.and_then(FocusScopeState::focused_id) == Some(focus_id.0.as_str())
            })
        };
        // Reference destructure instead of cloning per ancestor:
        // `invoke_for`/`invoke` take `&self` and only queue work
        // through the deferred `Commands`, so holding the query
        // references across the invoke is borrow-safe. The intent
        // string below is still cloned because it must outlive
        // this entity's iteration.
        let surface_actions = actions_query.get(entity).ok();
        let (surface_dispatcher, binding_intent) = match surfaces.get(entity) {
            Ok((_, shortcuts, _, dispatcher, _, focus_id)) => (
                dispatcher,
                if focus_gate_passes(focus_id) {
                    shortcuts
                        .matching_intent_for_event(event, modifiers, pressed_logical_keys)
                        .map(str::to_owned)
                } else {
                    None
                },
            ),
            Err(_) => (None, None),
        };
        // Established-intent resolution at this entity (never the
        // binding entity — that one resolves in the binding step
        // below): override first, then this entity's Actions
        // (WP-23-3/FOK-06).
        let mut outcome = if let (Some(intent), Some(binding)) =
            (&self.current_intent, self.binding_entity)
            && entity != binding
        {
            resolve_intent(
                surface_dispatcher,
                surface_actions,
                intent,
                binding,
                entity,
                &mut *commands,
            )
        } else {
            InvokeOutcome::NotFound
        };
        // This entity's own binding: dispatcher override first, then
        // its Actions. Reaching here with an established intent
        // means the resolution above missed, so this binding
        // replaces the intent as the walk continues.
        if outcome == InvokeOutcome::NotFound
            && let Some(intent) = &binding_intent
        {
            self.current_intent = Some(intent.clone());
            self.binding_entity = Some(entity);
            outcome = resolve_intent(
                surface_dispatcher,
                surface_actions,
                intent,
                entity,
                entity,
                &mut *commands,
            );
        }
        let Some(intent) = self.current_intent.clone() else {
            return;
        };
        match outcome {
            InvokeOutcome::Invoked | InvokeOutcome::InvokedNotConsumed => {
                if !self.invoked_owners.contains(&entity) {
                    self.invoked_owners.push(entity);
                }
                if !self.notified_listeners.contains(&entity)
                    && let Ok(listeners) = listeners_query.get(entity)
                {
                    let _ = listeners.invoke(&intent, entity, &mut *commands);
                    self.notified_listeners.push(entity);
                }
                if let Some(binding) = self.binding_entity
                    && binding != entity
                    && !self.notified_listeners.contains(&binding)
                    && let Ok(listeners) = listeners_query.get(binding)
                {
                    let _ = listeners.invoke(&intent, binding, &mut *commands);
                    self.notified_listeners.push(binding);
                }
                if outcome == InvokeOutcome::Invoked {
                    self.stopped = true;
                    self.consumed = true;
                }
            }
            InvokeOutcome::FoundDisabled => self.stopped = true,
            InvokeOutcome::NotFound => {}
        }
    }

    /// Consumes the walk into `(stopped, invoked_owners, consumed)`.
    #[must_use]
    pub(super) fn finish(self) -> (bool, Vec<Entity>, bool) {
        (self.stopped, self.invoked_owners, self.consumed)
    }
}

/// The in-flight bubble walk for the `FocusedInput` path
/// (WP-23-3/FOK-03).
///
/// `FocusedInput` dispatch is synchronous per event — the bubble
/// observers run leaf-to-root inside one trigger — so the walk
/// state can live in a resource between bubble steps.
///
/// It is reset at the original target step, stepped once per bubble
/// step, and cleared when consumed (the bubble then stops) or
/// exhausted at the window step.
///
/// Reentrant dispatch from inside a handler is not supported
/// (handlers receive no `Commands` on that path; action handlers
/// queue deferred commands only).
#[derive(Resource, Debug, Default)]
pub(super) struct ShortcutWalkInProgress {
    /// The walk being stepped, if a dispatch is in flight.
    pub(super) state: Option<ShortcutWalkState>,
}

/// The chain-walk queries as one parameter (keeps the polling
/// dispatch systems inside Bevy's 16-parameter limit).
#[derive(SystemParam)]
pub struct ShortcutChainAccess<'w, 's> {
    /// `FocusKeyHandler`s per entity (merged walk only).
    pub(super) handlers: Query<'w, 's, &'static FocusKeyHandler>,
    /// Chord/action surfaces.
    pub(super) surfaces: Query<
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
    pub(super) actions: Query<'w, 's, &'static Actions>,
    /// `ActionListener`s per entity.
    pub(super) listeners: Query<'w, 's, &'static ActionListener>,
    /// `ChildOf` links for the chain walks.
    pub(super) parents: Query<'w, 's, &'static ChildOf>,
    /// `FocusId`-carrying entities for target resolution.
    pub(super) focus_entities: Query<'w, 's, (Entity, &'static FocusId)>,
}

/// One shortcut chain walk for a single key event: from `start`
/// leaf-to-root over `ChildOf` links, establishing the first
/// matching intent and resolving it through dispatcher overrides
/// and ancestor [`Actions`] (see the module docs; handlers are
/// *not* run by this shortcut-only walk — the interleaved
/// drivers run those per entity).
///
/// Returns `(stopped, invoked_owners, consumed)`: `stopped` when
/// the walk ended on a consuming invoke or a disabled handler,
/// `consumed` only for a consuming invoke (the outcome the
/// overlay escape system defers to).
///
/// Shared by the legacy polling dispatcher and the WP-22-5
/// `FocusedInput` window fallback so both paths resolve chords
/// identically when no bubble steps exist (dispatch targeted
/// straight at the window).
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive chain walk over the shortcut surfaces; each query mirrors one dispatch facet"
)]
pub(super) fn dispatch_shortcut_chain(
    start: Entity,
    event: &KeyboardInput,
    modifiers: Modifiers,
    pressed_logical_keys: &HashSet<Key>,
    scope: Option<&FocusScopeState>,
    surfaces: &Query<(
        Entity,
        &ShortcutMap,
        Option<&Actions>,
        Option<&ActionDispatcher>,
        Option<&ActionListener>,
        Option<&FocusId>,
    )>,
    actions_query: &Query<&Actions>,
    listeners_query: &Query<&ActionListener>,
    parents: &Query<&ChildOf>,
    commands: &mut Commands,
) -> (bool, Vec<Entity>, bool) {
    let chain = ancestor_chain(parents, start, MAX_ANCESTOR_WALK);
    let mut walk = ShortcutWalkState::new();
    for entity in chain {
        if walk.is_stopped() {
            break;
        }
        walk.step(
            entity,
            event,
            modifiers,
            pressed_logical_keys,
            scope,
            surfaces,
            actions_query,
            listeners_query,
            commands,
        );
    }
    walk.finish()
}

/// Merged polling key dispatch (WP-23-3/FOK-03): one interleaved
/// walk per pressed event — at each chain entity the
/// [`FocusKeyHandler`] runs before that entity's shortcut step
/// (see the module docs).
///
/// Registered by `register_interaction_primitives` ahead of the
/// legacy separate systems, which then stand down behind the
/// [`InterleavedKeyDispatchRegistered`] flag; standalone hosts
/// that register only the legacy systems keep the old behavior.
///
/// While native `FocusedInput` dispatch owns the keys (probe on
/// plus a primary window) this system only folds/drains, exactly
/// like the systems it replaces.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: each Option preserves the optional-input contract of the sibling dispatch systems"
)]
#[allow(
    clippy::implicit_hasher,
    reason = "the Local pressed-key set is system-private scratch state, not a caller-facing hasher-generic API"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive polling pass over early/late handlers, press/release chain handlers, and interleaved shortcuts"
)]
pub fn handle_key_dispatch_system(
    keyboard: Option<Res<ButtonInput<KeyCode>>>,
    scope: Option<Res<FocusScopeState>>,
    input_focus: Option<Res<InputFocus>>,
    map: Option<Res<FocusEntityMap>>,
    suspended: Option<Res<KeyDispatchSuspended>>,
    dispatch_probe: Option<Res<NativeInputDispatchActive>>,
    mut frame: Option<ResMut<FocusKeyFrameState>>,
    mut messages: Option<MessageReader<KeyboardInput>>,
    mut tracked_modifiers: Local<Modifiers>,
    mut tracked_pressed: Local<HashSet<Key>>,
    access: ShortcutChainAccess,
    primary_windows: Query<Entity, With<PrimaryWindow>>,
    mut commands: Commands,
    early: Option<Res<EarlyKeyEventHandlers>>,
    late: Option<Res<LateKeyEventHandlers>>,
) {
    // Folding presses and releases into the tracked state happens
    // before every early return below, so the held state (and its
    // releases) stays current even while dispatch is gated off.
    let events = collect_key_events_with_state(
        &mut messages,
        keyboard.as_deref(),
        &mut tracked_modifiers,
        &mut tracked_pressed,
    );
    if events.is_empty() {
        return;
    }
    if native_dispatch_owns(dispatch_probe.as_deref(), !primary_windows.is_empty()) {
        return;
    }
    if events
        .iter()
        .any(|(event, _, _)| event.state == bevy::input::ButtonState::Pressed)
        && let Some(frame) = frame.as_deref_mut()
    {
        frame.clear();
    }
    if suspended.is_some_and(|s| s.0) {
        if let Some(frame) = frame.as_deref_mut() {
            for (event, _, _) in &events {
                if event.state == bevy::input::ButtonState::Pressed {
                    frame.mark_stopped(event.key_code);
                }
            }
        }
        return;
    }
    let target = focused_key_target_resolved(input_focus.as_deref())
        .filter(|entity| !primary_windows.iter().any(|window| window == *entity));
    let fallback_origin = primary_windows.iter().next().unwrap_or(Entity::PLACEHOLDER);
    let chain = target.map(|target| ancestor_chain(&access.parents, target, MAX_ANCESTOR_WALK));
    for (event, modifiers, pressed) in &events {
        let is_press = event.state == bevy::input::ButtonState::Pressed;
        let origin = target.unwrap_or_else(|| {
            unfocused_dispatch_origin(
                scope.as_deref(),
                map.as_deref(),
                &access.focus_entities,
                fallback_origin,
            )
        });
        if let Some(early) = early.as_deref() {
            let result = early.invoke(origin, event);
            if result.stops_propagation() {
                if is_press && let Some(frame) = frame.as_deref_mut() {
                    frame.mark_stopped(event.key_code);
                }
                continue;
            }
        }
        let Some(target) = target else {
            // No primary focus: only early global handlers run.
            continue;
        };
        let Some(chain) = chain.as_deref() else {
            continue;
        };
        let mut walk = is_press.then(ShortcutWalkState::new);
        let mut stopped = false;
        for &entity in chain {
            if walk.as_ref().is_some_and(ShortcutWalkState::is_stopped) {
                break;
            }
            if let Ok(handler) = access.handlers.get(entity)
                && handler.invoke(entity, event).stops_propagation()
            {
                if is_press && let Some(frame) = frame.as_deref_mut() {
                    frame.mark_stopped(event.key_code);
                }
                stopped = true;
                break;
            }
            if let Some(walk) = walk.as_mut() {
                walk.step(
                    entity,
                    event,
                    *modifiers,
                    pressed,
                    scope.as_deref(),
                    &access.surfaces,
                    &access.actions,
                    &access.listeners,
                    &mut commands,
                );
                if walk.is_consumed() {
                    if is_press && let Some(frame) = frame.as_deref_mut() {
                        frame.mark_shortcut_consumed(event.key_code);
                    }
                    stopped = true;
                }
            }
        }
        if !stopped && let Some(late) = late.as_deref() {
            let result = late.invoke(target, event);
            if result.stops_propagation()
                && is_press
                && let Some(frame) = frame.as_deref_mut()
            {
                frame.mark_stopped(event.key_code);
            }
        }
    }
}

/// Dispatches pressed shortcut chords to actions and listeners along
/// the focused entity's `ChildOf` chain (see the module docs).
///
/// Requires a focused entity (see `super::focus_keys`); without one —
/// or while [`KeyDispatchSuspended`] is set — it does nothing beyond
/// folding the frame's key messages into the tracked modifier state.
///
/// WP-22-5/F-03 dispatch gate: while the
/// [`NativeInputDispatchActive`] probe is on *and* a primary window
/// exists, the `FocusedInput` window observer already ran the
/// interleaved walk during `PreUpdate` dispatch and recorded
/// consuming outcomes in [`FocusKeyFrameState`]; this polling pass
/// only drains/folds (above) and returns.
///
/// WP-23-3/FOK-03: while the merged polling walk is registered (the
/// interaction primitives), this legacy system likewise only
/// drains/folds.
///
/// Standalone use without the primitives remains the shortcut-only
/// engine (its handler pre-pass is then `handle_focus_keys_system`
/// running ahead of it, the pre-interleave order).
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: each Option preserves the optional-input contract of the sibling dispatch systems"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive dispatch resolution: collect events, walk the focused chain with per-entity outcome handling"
)]
#[allow(
    clippy::implicit_hasher,
    reason = "the Local pressed-key set is system-private scratch state, not a caller-facing hasher-generic API"
)]
pub fn handle_shortcuts_system(
    keyboard: Option<Res<ButtonInput<KeyCode>>>,
    scope: Option<Res<FocusScopeState>>,
    input_focus: Option<Res<InputFocus>>,
    _map: Option<Res<FocusEntityMap>>,
    suspended: Option<Res<KeyDispatchSuspended>>,
    dispatch_probe: Option<Res<NativeInputDispatchActive>>,
    interleaved: Option<Res<InterleavedKeyDispatchRegistered>>,
    mut frame: Option<ResMut<FocusKeyFrameState>>,
    mut messages: Option<MessageReader<KeyboardInput>>,
    mut tracked_modifiers: Local<Modifiers>,
    mut tracked_pressed: Local<HashSet<Key>>,
    access: ShortcutChainAccess,
    primary_windows: Query<Entity, With<PrimaryWindow>>,
    mut commands: Commands,
) {
    // Folding presses and releases into `tracked_modifiers` happens
    // before every early return below, so the held-modifier state (and
    // its releases) stays current even while dispatch is gated off.
    let events = collect_pressed_key_events_with_state(
        &mut messages,
        keyboard.as_deref(),
        &mut tracked_modifiers,
        &mut tracked_pressed,
    );
    if events.is_empty() {
        return;
    }
    if native_dispatch_owns(dispatch_probe.as_deref(), !primary_windows.is_empty()) {
        return;
    }
    if interleaved.is_some_and(|flag| flag.0) {
        return;
    }
    if suspended.is_some_and(|s| s.0) {
        if let Some(frame) = frame.as_deref_mut() {
            for (event, _, _) in &events {
                frame.mark_stopped(event.key_code);
            }
        }
        return;
    }
    let Some(target) = focused_key_target_resolved(input_focus.as_deref())
        .filter(|entity| !primary_windows.iter().any(|window| window == *entity))
    else {
        // No primary focus: keys are ignored, never broadcast to
        // unfocused surfaces (WP-10/FOK-03 — the former single-hit
        // global fallback is gone).
        return;
    };

    for (event, modifiers, pressed) in &events {
        if frame.as_deref().is_some_and(|f| f.stops(event.key_code)) {
            continue;
        }
        let (_stopped, _invoked, consumed) = dispatch_shortcut_chain(
            target,
            event,
            *modifiers,
            pressed,
            scope.as_deref(),
            &access.surfaces,
            &access.actions,
            &access.listeners,
            &access.parents,
            &mut commands,
        );
        if consumed && let Some(frame) = frame.as_deref_mut() {
            frame.mark_shortcut_consumed(event.key_code);
        }
    }
}

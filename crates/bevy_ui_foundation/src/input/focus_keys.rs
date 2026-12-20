//! Focused key-event routing: Flutter's `onKeyEvent` chain
//! (`focus_manager.dart:73-111,136,2331-2392`) on Bevy entities.
//!
//! * [`FocusKeyHandler`] is the per-entity `Focus.onKeyEvent` equivalent:
//!   a closure receiving the owning entity and the [`KeyboardInput`],
//!   returning a [`KeyEventResult`].
//! * [`handle_focus_keys_system`] is the dispatcher pre-pass: it drains
//!   `KeyboardInput` messages (and, headlessly, synthesizes events for
//!   bare `ButtonInput` press edges with no message this frame), resolves
//!   the focused entity — [`InputFocus`] first, then the
//!   [`super::FocusEntityMap`] entity of the scope's focused ID as the
//!   headless fallback (WP-10) — and walks the `ChildOf` chain
//!   leaf-to-root invoking handlers. The first handler returning
//!   `Handled` or `SkipRemainingHandlers` stops the walk; `Ignored`
//!   propagates to the parent. No focused entity means no handler runs
//!   and nothing is marked — keys are simply not routed (Flutter ignores
//!   key events without a primary focus, `focus_manager.dart:2331-2334`).
//!   Global [`EarlyKeyEventHandlers`] still run with the remembered
//!   scope surface (or root fallback) as their origin; the focus tree,
//!   shortcuts, and [`LateKeyEventHandlers`] stay ignored (WP-29-1/FOK-14).
//! * Results land in the crate-internal [`FocusKeyFrameState`], which
//!   the shortcut dispatcher ([`super::handle_shortcuts_system`]) and
//!   the overlay escape system ([`super::handle_overlay_escape_system`])
//!   consult in the same frame (the dispatcher is registered before
//!   both): a key a handler handled or skipped never also fires a
//!   shortcut or an overlay dismissal — no double handling.
//! * WP-22-5/F-03 + WP-23-3/FOK-03: while native `FocusedInput`
//!   dispatch is live ([`super::NativeInputDispatchActive`] + a
//!   primary window), the bubble chain itself drives the
//!   interleaved walk — the `On<FocusedInput<KeyboardInput>>`
//!   observer in `super::focus_dispatch` invokes each step's
//!   handler, then that entity's shortcut step, and calls
//!   `propagate(false)` on the first `Handled`/
//!   `SkipRemainingHandlers` or consuming shortcut (Flutter's
//!   chain walk, `focus_manager.dart:2378-2391`), so later nodes
//!   never see a handled key, and native widgets that consume a
//!   key at the focused entity (Button Enter/Space, text edits)
//!   pre-empt the foundation chain exactly as in Flutter. The
//!   polling systems then stand down (draining only); without
//!   dispatch the merged polling walk
//!   (`super::handle_key_dispatch_system`) is the fallback engine
//!   and this standalone handler pass stands down behind it.
//! * [`KeyDispatchSuspended`] is the simplified suspend switch
//!   (FEH-04): while set, handlers and shortcut dispatch are bypassed
//!   and every pressed key is marked stopped for this frame, leaving
//!   the key to platform/text consumers.

use super::focus::FocusScopeState;
use super::focus_navigation::{NativeInputDispatchActive, native_dispatch_owns};
use super::focus_surface::FocusEntityMap;
use super::shortcuts::{FocusId, Modifiers};
use crate::core::{MAX_ANCESTOR_WALK, ancestor_chain};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::MessageReader;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::input::ButtonInput;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKey};
use bevy::input_focus::InputFocus;
use bevy::window::PrimaryWindow;
use std::collections::HashSet;
use std::sync::Arc;

/// Outcome of a [`FocusKeyHandler`] (and of combined handler results),
/// mirroring Flutter's `KeyEventResult` (`focus_manager.dart:73-88`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum KeyEventResult {
    /// The key was handled; propagation stops and shortcut/escape
    /// dispatch for this key is suppressed this frame.
    Handled,
    /// The key was not handled; propagation continues to the parent
    /// handler (and, at the end of the chain, to shortcut dispatch).
    #[default]
    Ignored,
    /// The key was not handled, but propagation stops; shortcut/escape
    /// dispatch for this key is likewise suppressed (the key is left
    /// to platform/text consumers instead).
    SkipRemainingHandlers,
}

impl KeyEventResult {
    /// Returns `true` when this result stops propagation to parent
    /// handlers (`Handled` or `SkipRemainingHandlers`).
    #[must_use]
    pub const fn stops_propagation(self) -> bool {
        matches!(self, Self::Handled | Self::SkipRemainingHandlers)
    }

    /// Returns `true` when the key counts as handled.
    #[must_use]
    pub const fn is_handled(self) -> bool {
        matches!(self, Self::Handled)
    }
}

/// Combines handler results like Flutter's `combineKeyEventResults`.
///
/// Any `Handled` wins immediately (`focus_manager.dart:98-111`);
/// otherwise any `SkipRemainingHandlers` yields that result;
/// otherwise `Ignored`.
#[must_use]
pub fn combine_key_event_results(
    results: impl IntoIterator<Item = KeyEventResult>,
) -> KeyEventResult {
    let mut has_skip = false;
    for result in results {
        match result {
            KeyEventResult::Handled => return KeyEventResult::Handled,
            KeyEventResult::SkipRemainingHandlers => has_skip = true,
            KeyEventResult::Ignored => {}
        }
    }
    if has_skip {
        KeyEventResult::SkipRemainingHandlers
    } else {
        KeyEventResult::Ignored
    }
}

/// Type-erased `Focus.onKeyEvent` callback: receives the entity that
/// owns the [`FocusKeyHandler`] and the key event (Flutter:
/// `FocusOnKeyEventCallback`, `focus_manager.dart:136`).
pub type FocusKeyHandlerFn = dyn Fn(Entity, &KeyboardInput) -> KeyEventResult + Send + Sync;

/// Per-entity key-event handler (Flutter's `Focus.onKeyEvent` /
/// `FocusScope.onKeyEvent`).
///
/// Attach one to a focused entity (typically a [`super::FocusSurface`]
/// or a text-field entity): [`handle_focus_keys_system`] invokes it
/// when a key press reaches that entity's place in the focused
/// `ChildOf` chain. Returning [`KeyEventResult::Handled`] stops
/// propagation and suppresses shortcut/escape dispatch for the key;
/// [`KeyEventResult::Ignored`] lets the parent handler (and then
/// shortcut dispatch) see it.
#[derive(Component, Clone)]
pub struct FocusKeyHandler {
    /// The handler closure.
    pub handler: Arc<FocusKeyHandlerFn>,
}

impl std::fmt::Debug for FocusKeyHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FocusKeyHandler").finish_non_exhaustive()
    }
}

impl FocusKeyHandler {
    /// Creates a handler from `handler`.
    #[must_use]
    pub fn new(
        handler: impl Fn(Entity, &KeyboardInput) -> KeyEventResult + Send + Sync + 'static,
    ) -> Self {
        Self {
            handler: Arc::new(handler),
        }
    }

    /// Invokes the handler for `entity` and `event`, returning its
    /// [`KeyEventResult`].
    #[must_use]
    pub fn invoke(&self, entity: Entity, event: &KeyboardInput) -> KeyEventResult {
        (self.handler)(entity, event)
    }
}

/// Type-erased global early/late key handler (Flutter's
/// `OnKeyEventCallback`, `focus_manager.dart:138`; the owning origin
/// entity is supplied in place of Flutter's implicit focus node).
pub type GlobalKeyEventHandlerFn = dyn Fn(Entity, &KeyboardInput) -> KeyEventResult + Send + Sync;

/// Global early key-event handlers (Flutter's
/// `FocusManager.addEarlyKeyEventHandler`, `focus_manager.dart:1818-1894,
/// 2339-2366`, WP-29-1/FOK-14).
///
/// Every registered handler runs before any focus-tree
/// [`FocusKeyHandler`], for every key event state (press and release).
/// Any `Handled` or `SkipRemainingHandlers` result stops propagation and
/// suppresses the focus-tree walk, shortcuts, late handlers, and
/// traversal for that event. Handlers added while callbacks run are not
/// invoked until the next event because invocation iterates a snapshot
/// of the shared handler list.
#[derive(Resource, Clone, Default)]
pub struct EarlyKeyEventHandlers {
    handlers: Vec<Arc<GlobalKeyEventHandlerFn>>,
}

impl std::fmt::Debug for EarlyKeyEventHandlers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EarlyKeyEventHandlers")
            .field("handlers", &self.handlers.len())
            .finish_non_exhaustive()
    }
}

impl EarlyKeyEventHandlers {
    /// Creates an empty early-handler set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one early handler (Flutter's `addEarlyKeyEventHandler`).
    pub fn add(
        &mut self,
        handler: impl Fn(Entity, &KeyboardInput) -> KeyEventResult + Send + Sync + 'static,
    ) {
        self.handlers.push(Arc::new(handler));
    }

    /// Returns `true` when no handler is registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.handlers.is_empty()
    }

    /// Number of registered handlers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.handlers.len()
    }

    /// Removes every registered handler.
    pub fn clear(&mut self) {
        self.handlers.clear();
    }

    /// Invokes a snapshot of every registered handler for `origin` and
    /// `event` and combines the results like Flutter's
    /// `combineKeyEventResults`.
    #[must_use]
    pub fn invoke(&self, origin: Entity, event: &KeyboardInput) -> KeyEventResult {
        let snapshot: Vec<Arc<GlobalKeyEventHandlerFn>> = self.handlers.clone();
        let mut combined = KeyEventResult::Ignored;
        for handler in snapshot {
            combined = combine_key_event_results([combined, handler(origin, event)]);
        }
        combined
    }
}

/// Global late key-event handlers (Flutter's
/// `FocusManager.addLateKeyEventHandler`, `focus_manager.dart:1857-1905,
/// 2395-2415`, WP-29-1/FOK-14).
///
/// Every registered late handler runs after the focused chain and its
/// shortcuts had a chance to handle the event, only when nothing handled
/// or stopped it. Any `Handled` or `SkipRemainingHandlers` result stops
/// propagation (suppressing traversal and escape dismissal). While no
/// primary focus exists the focus tree and late handlers are skipped,
/// mirroring Flutter's no-primary-focus ignore.
#[derive(Resource, Clone, Default)]
pub struct LateKeyEventHandlers {
    handlers: Vec<Arc<GlobalKeyEventHandlerFn>>,
}

impl std::fmt::Debug for LateKeyEventHandlers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LateKeyEventHandlers")
            .field("handlers", &self.handlers.len())
            .finish_non_exhaustive()
    }
}

impl LateKeyEventHandlers {
    /// Creates an empty late-handler set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one late handler (Flutter's `addLateKeyEventHandler`).
    pub fn add(
        &mut self,
        handler: impl Fn(Entity, &KeyboardInput) -> KeyEventResult + Send + Sync + 'static,
    ) {
        self.handlers.push(Arc::new(handler));
    }

    /// Returns `true` when no handler is registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.handlers.is_empty()
    }

    /// Number of registered handlers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.handlers.len()
    }

    /// Removes every registered handler.
    pub fn clear(&mut self) {
        self.handlers.clear();
    }

    /// Invokes a snapshot of every registered handler for `origin` and
    /// `event` and combines the results like Flutter's
    /// `combineKeyEventResults`.
    #[must_use]
    pub fn invoke(&self, origin: Entity, event: &KeyboardInput) -> KeyEventResult {
        let snapshot: Vec<Arc<GlobalKeyEventHandlerFn>> = self.handlers.clone();
        let mut combined = KeyEventResult::Ignored;
        for handler in snapshot {
            combined = combine_key_event_results([combined, handler(origin, event)]);
        }
        combined
    }
}

/// Short alias for [`EarlyKeyEventHandlers`].
pub type EarlyKeyHandlers = EarlyKeyEventHandlers;
/// Short alias for [`LateKeyEventHandlers`].
pub type LateKeyHandlers = LateKeyEventHandlers;

/// Simplified key-dispatch suspension (FEH-04).
///
/// While `true`, the [`FocusKeyHandler`] chain and shortcut dispatch
/// are bypassed and every pressed key is marked stopped for the
/// frame (see the module docs). Hosts toggle it around modal captures
/// (e.g. while a text field owns the keyboard) instead of Flutter's
/// token ceremony.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct KeyDispatchSuspended(pub bool);

/// Per-frame key-dispatch outcomes for the WP-10 dispatch chain.
///
/// Shared by the focused-key pre-pass, the shortcut dispatcher, and
/// the overlay escape system. Hosts normally never touch it directly
/// (registration initializes it); the type is public because the
/// three pub dispatch systems name it in their signatures.
///
/// Cleared at the start of every [`handle_focus_keys_system`] run
/// (polling fallback) and per key at each dispatched press (the
/// WP-22-5/F-03 `FocusedInput` observer path, which populates it
/// during `PreUpdate` dispatch so `Update` readers — the design
/// crates' keyboard systems — see this frame's decisions);
/// populated from handler results (`stopped_keys`: handled or
/// skipped) and from consuming shortcut invokes
/// (`shortcut_consumed_keys`). Registered (and refreshed) by
/// [`super::AppInteractionUiExt::register_interaction_primitives`];
/// used standalone, it simply stays empty.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
#[allow(
    clippy::struct_field_names,
    reason = "all three fields are per-key outcome sets; the shared `keys` postfix is the set's meaning"
)]
pub struct FocusKeyFrameState {
    stopped_keys: HashSet<KeyCode>,
    shortcut_consumed_keys: HashSet<KeyCode>,
    traversal_keys: HashSet<KeyCode>,
}

impl FocusKeyFrameState {
    /// Clears all sets; called at the start of the pre-pass.
    pub(crate) fn clear(&mut self) {
        self.stopped_keys.clear();
        self.shortcut_consumed_keys.clear();
        self.traversal_keys.clear();
    }

    /// Marks `key` stopped (a handler handled or skipped it).
    ///
    /// Public since WP-22-9/F-08: the design crates' keyboard systems
    /// record a traversal key they handled (an arrow move, a block, or
    /// a host-disabled arrow group) in the same shared state the
    /// foundation dispatch chain writes, so the foundation directional
    /// pass registered after them stands down instead of stepping the
    /// same press twice — the mirror image of [`Self::stops`].
    pub fn mark_stopped(&mut self, key: KeyCode) {
        self.stopped_keys.insert(key);
    }

    /// Marks `key` consumed by a shortcut invoke this frame.
    pub(crate) fn mark_shortcut_consumed(&mut self, key: KeyCode) {
        self.shortcut_consumed_keys.insert(key);
    }

    /// Marks `key` consumed by the focus-traversal step this frame
    /// (WP-23-3/FOK-02/FOK-03).
    ///
    /// The dispatch-path terminal Tab step records its step here so
    /// the polling traversal (which runs later in `Update`) does
    /// not step the same press a second time, and so hosts can
    /// tell a traversal-owned `Tab` from a handler-stopped one.
    pub(crate) fn mark_traversal_consumed(&mut self, key: KeyCode) {
        self.traversal_keys.insert(key);
    }

    /// Drops any record for `key` (WP-22-5/F-03).
    ///
    /// The `FocusedInput` dispatch path is event-driven rather
    /// than frame-batched: each dispatched press resets its own
    /// key's record before the handler/shortcut observers decide
    /// it, so a stale `Handled` from an earlier frame (or an
    /// earlier press in the same batch) can never suppress a
    /// later press whose handler now ignores the key. The polling
    /// fallback instead clears both sets wholesale at the start
    /// of its run ([`Self::clear`]).
    pub(crate) fn clear_key(&mut self, key: KeyCode) {
        self.stopped_keys.remove(&key);
        self.shortcut_consumed_keys.remove(&key);
        self.traversal_keys.remove(&key);
    }

    /// Returns `true` when a handler stopped `key` this frame.
    ///
    /// Public since WP-22-5/F-03: the design crates' keyboard
    /// systems consult the shared frame state (e.g. Md3 traversal
    /// and text editing, Cupertino tab/text) instead of re-deriving
    /// per-widget handled-key guards.
    #[must_use]
    pub fn stops(&self, key: KeyCode) -> bool {
        self.stopped_keys.contains(&key)
    }

    /// Returns `true` when a consuming shortcut took `key` this frame.
    #[must_use]
    pub fn shortcut_consumed(&self, key: KeyCode) -> bool {
        self.shortcut_consumed_keys.contains(&key)
    }

    /// Returns `true` when the traversal step took `key` this frame
    /// (WP-23-3/FOK-02/FOK-03).
    #[must_use]
    pub fn traversal_consumed(&self, key: KeyCode) -> bool {
        self.traversal_keys.contains(&key)
    }
}

/// Marks the interleaved key-dispatch registration as present
/// (WP-23-3/FOK-03).
///
/// `register_interaction_primitives` initializes this and registers
/// the merged handler+shortcut walk
/// (`super::handle_key_dispatch_system`) ahead of the legacy
/// separate polling systems; while it is set, those legacy systems
/// drain their message readers and stand down so hosts that
/// registered them standalone (or design-crate systems ordered
/// `.after(...)` them) keep working with exactly one engine
/// running. Standalone registration without the interaction
/// primitives leaves the resource absent and the legacy systems
/// remain the engine.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct InterleavedKeyDispatchRegistered(pub bool);

/// Folds one message's logical-key press/release into a pressed
/// logical-key set (the `LogicalKeySet` counterpart of
/// [`Modifiers::observe_keyboard_input`], WP-23-3/FOK-05).
pub(super) fn observe_pressed_logical_key(pressed: &mut HashSet<Key>, message: &KeyboardInput) {
    if message.state == ButtonState::Pressed {
        pressed.insert(message.logical_key.clone());
    } else {
        pressed.remove(&message.logical_key);
    }
}

/// The unsided logical modifier keys represented by a folded
/// [`Modifiers`] snapshot (the pressed-set seed for hosts whose
/// only modifier truth this frame is the `ButtonInput` snapshot).
fn logical_modifier_keys(modifiers: Modifiers) -> HashSet<Key> {
    let mut keys = HashSet::new();
    if modifiers.contains(Modifiers::CONTROL) {
        keys.insert(Key::Control);
    }
    if modifiers.contains(Modifiers::ALT) {
        keys.insert(Key::Alt);
    }
    if modifiers.contains(Modifiers::SHIFT) {
        keys.insert(Key::Shift);
    }
    if modifiers.contains(Modifiers::SUPER) {
        keys.insert(Key::Super);
    }
    keys
}

/// Walks `start` leaf-to-root over `ChildOf` links (cycle-guarded),
/// returning the chain — the focused entity first, the root last.
pub(super) fn focus_key_chain(start: Entity, parents: &Query<&ChildOf>) -> Vec<Entity> {
    ancestor_chain(parents, start, MAX_ANCESTOR_WALK)
}

/// Invokes [`FocusKeyHandler`]s along `start`'s chain leaf-to-root for
/// `event`, returning the combined stopping result: the first
/// non-`Ignored` result wins (Flutter stops the ancestor walk at the
/// first handler that handles or skips, `focus_manager.dart:2378-2391`).
pub(super) fn dispatch_focus_key_chain(
    start: Entity,
    event: &KeyboardInput,
    parents: &Query<&ChildOf>,
    handlers: &Query<&FocusKeyHandler>,
) -> KeyEventResult {
    for entity in focus_key_chain(start, parents) {
        if let Ok(handler) = handlers.get(entity) {
            let result = handler.invoke(entity, event);
            if result.stops_propagation() {
                return result;
            }
        }
    }
    KeyEventResult::Ignored
}

/// Builds the synthetic pressed event used for headless
/// `ButtonInput`-only presses (no `KeyboardInput` message this frame).
/// Windowed apps always produce a real message first, so synthesis
/// only fills the headless gap; `window` is a placeholder because no
/// window entity is involved in routing.
#[must_use]
pub(super) const fn synthesized_keyboard_input(key_code: KeyCode) -> KeyboardInput {
    KeyboardInput {
        key_code,
        logical_key: Key::Unidentified(NativeKey::Unidentified),
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    }
}

/// Collects this frame's key events in both button states: real
/// `KeyboardInput` messages first (press and release, in drain order),
/// plus synthesized press events for `ButtonInput` press edges whose key
/// produced no message this frame (headless hosts).
pub(super) fn collect_key_events(
    messages: &mut Option<MessageReader<KeyboardInput>>,
    keyboard: Option<&ButtonInput<KeyCode>>,
) -> Vec<KeyboardInput> {
    let mut events: Vec<KeyboardInput> = Vec::new();
    if let Some(reader) = messages.as_mut() {
        events.extend(reader.read().cloned());
    }
    if let Some(keyboard) = keyboard {
        for key_code in keyboard.get_just_pressed() {
            if !events
                .iter()
                .any(|event| event.key_code == *key_code && event.state == ButtonState::Pressed)
            {
                events.push(synthesized_keyboard_input(*key_code));
            }
        }
    }
    events
}

/// Collects this frame's pressed key events: real `KeyboardInput`
/// messages first, plus synthesized events for `ButtonInput` press
/// edges whose key produced no message this frame (headless hosts).
/// Shared by the dispatcher pre-pass and the shortcut dispatcher so
/// both see the same event set (each system owns its message reader).
pub(super) fn collect_pressed_key_events(
    messages: &mut Option<MessageReader<KeyboardInput>>,
    keyboard: Option<&ButtonInput<KeyCode>>,
) -> Vec<KeyboardInput> {
    collect_key_events(messages, keyboard)
        .into_iter()
        .filter(|event| event.state == ButtonState::Pressed)
        .collect()
}

/// Collects this frame's pressed key events together with the modifier
/// state held at each event (FOK-05).
///
/// The modifier source is Flutter's `HardwareKeyboard` model
/// (`shortcuts.dart:576-580`, `accepts(event, state)` reads the held
/// logical keys from the event stream itself), not a
/// `ButtonInput<KeyCode>` snapshot alone:
///
/// * Every `KeyboardInput` message — presses *and* releases — is folded
///   into `tracked` via [`Modifiers::observe_keyboard_input`] in drain
///   order, so a modifier pressed in an earlier frame stays held here
///   until its release message is read. Each pressed event carries the
///   folded state at its own position in the batch (a press followed by
///   a release in the same frame still matches its chord).
/// * The snapshot, when the resource exists, seeds the fold (union with
///   the tracked state): a host whose [`ButtonInput`] is maintained by
///   the input plugin and a message-only host whose resource is absent
///   or never fed both resolve to the same per-event state.
/// * With no messages this frame, the snapshot alone is authoritative
///   (and replaces `tracked`): bare `ButtonInput` press edges synthesize
///   events as in [`collect_pressed_key_events`], and a modifier
///   released through the resource does not resurrect from stale tracked
///   state.
///
/// `tracked` is updated on every call, including calls whose caller then
/// gates dispatch off (no focus, suspended, native tab engine): the fold
/// must never miss a release.
pub(super) fn collect_pressed_key_events_with_modifiers(
    messages: &mut Option<MessageReader<KeyboardInput>>,
    keyboard: Option<&ButtonInput<KeyCode>>,
    tracked: &mut Modifiers,
) -> Vec<(KeyboardInput, Modifiers)> {
    // The pressed-set fold is maintained in a scratch set here: this
    // collector's callers (traversal) do not consume it, and the
    // modifier fold — its actual output — is unaffected. Callers
    // that match logical-set activators use
    // [`collect_pressed_key_events_with_state`] with a persistent set.
    let mut scratch = HashSet::new();
    collect_pressed_key_events_with_state(messages, keyboard, tracked, &mut scratch)
        .into_iter()
        .map(|(event, modifiers, _)| (event, modifiers))
        .collect()
}

/// Like [`collect_pressed_key_events_with_modifiers`], additionally
/// folding the pressed *logical-key* set (WP-23-3/FOK-05:
/// Flutter's `HardwareKeyboard.logicalKeysPressed`, the set
/// `LogicalKeySet::accepts` compares against,
/// `shortcuts.dart:334-352`). Each key event carries the set at its own
/// position in the batch, including its own key for presses and
/// excluding it for releases; the snapshot seeds the set with its
/// modifier keys, mirroring the modifier union. Both pressed and
/// released messages are returned so [`FocusKeyHandler`] sees every
/// button state (WP-29-1/FOK-14); shortcut/traversal/form callers filter
/// to `ButtonState::Pressed`. `tracked_pressed` is updated on every call.
pub(super) fn collect_key_events_with_state(
    messages: &mut Option<MessageReader<KeyboardInput>>,
    keyboard: Option<&ButtonInput<KeyCode>>,
    tracked: &mut Modifiers,
    tracked_pressed: &mut HashSet<Key>,
) -> Vec<(KeyboardInput, Modifiers, HashSet<Key>)> {
    let snapshot = keyboard.map(Modifiers::from_keyboard);
    let mut drained: Vec<KeyboardInput> = Vec::new();
    if let Some(reader) = messages.as_mut() {
        drained.extend(reader.read().cloned());
    }
    if drained.is_empty() {
        let modifiers = snapshot.unwrap_or(*tracked);
        *tracked = modifiers;
        let pressed = snapshot.map_or_else(|| tracked_pressed.clone(), logical_modifier_keys);
        tracked_pressed.clone_from(&pressed);
        let Some(keyboard) = keyboard else {
            return Vec::new();
        };
        return keyboard
            .get_just_pressed()
            .map(|key_code| {
                (
                    synthesized_keyboard_input(*key_code),
                    modifiers,
                    pressed.clone(),
                )
            })
            .collect();
    }
    let mut current = *tracked | snapshot.unwrap_or(Modifiers::NONE);
    let mut current_pressed = tracked_pressed.clone();
    if let Some(snapshot_modifiers) = snapshot {
        current_pressed.extend(logical_modifier_keys(snapshot_modifiers));
    }
    let mut events: Vec<(KeyboardInput, Modifiers, HashSet<Key>)> = Vec::new();
    for message in &drained {
        current = current.observe_keyboard_input(message);
        observe_pressed_logical_key(&mut current_pressed, message);
        events.push((message.clone(), current, current_pressed.clone()));
    }
    if let Some(keyboard) = keyboard {
        // Press edges with no message this frame (resource-only presses
        // mixed into a message batch): their modifier state is the fold
        // unioned with the snapshot that produced the edge.
        let synthetic_modifiers = current | snapshot.unwrap_or(Modifiers::NONE);
        let mut synthetic_pressed = current_pressed.clone();
        synthetic_pressed.extend(logical_modifier_keys(snapshot.unwrap_or(Modifiers::NONE)));
        for key_code in keyboard.get_just_pressed() {
            if !events.iter().any(|(event, _, _)| {
                event.key_code == *key_code && event.state == ButtonState::Pressed
            }) {
                events.push((
                    synthesized_keyboard_input(*key_code),
                    synthetic_modifiers,
                    synthetic_pressed.clone(),
                ));
            }
        }
        *tracked = synthetic_modifiers;
        *tracked_pressed = synthetic_pressed;
    } else {
        *tracked = current;
        *tracked_pressed = current_pressed;
    }
    events
}

/// Press-filtered view of [`collect_key_events_with_state`] for callers
/// that only consume press edges (shortcuts, traversal, form drain).
pub(super) fn collect_pressed_key_events_with_state(
    messages: &mut Option<MessageReader<KeyboardInput>>,
    keyboard: Option<&ButtonInput<KeyCode>>,
    tracked: &mut Modifiers,
    tracked_pressed: &mut HashSet<Key>,
) -> Vec<(KeyboardInput, Modifiers, HashSet<Key>)> {
    collect_key_events_with_state(messages, keyboard, tracked, tracked_pressed)
        .into_iter()
        .filter(|(event, _, _)| event.state == ButtonState::Pressed)
        .collect()
}

/// Focused key-event pre-pass (WP-10/FOK-03).
///
/// Drains pressed key events, walks each one's focused `ChildOf`
/// chain through [`FocusKeyHandler`]s, and records stopping results
/// in [`FocusKeyFrameState`] for the shortcut dispatcher and the
/// overlay escape system that run after it (registered chained, in
/// that order, by
/// [`super::AppInteractionUiExt::register_interaction_primitives`]).
///
/// Without a focused entity (no [`InputFocus`] target and no
/// scope-mapped entity) handlers never run and nothing is marked:
/// the key is ignored, matching Flutter's no-primary-focus case
/// (`focus_manager.dart:2331-2334`). While [`KeyDispatchSuspended`]
/// is set, no handler runs and every pressed key is marked stopped.
///
/// WP-22-5/F-03 dispatch gate: while the
/// [`super::NativeInputDispatchActive`] probe is on *and* a primary
/// window exists, native `FocusedInput` dispatch owns the keys —
/// the `On<FocusedInput<KeyboardInput>>` observer
/// (`super::focus_dispatch::on_focused_key_step`, registered by
/// `register_interaction_primitives`) already walked the bubble
/// chain in `PreUpdate` and recorded the outcomes in
/// [`FocusKeyFrameState`], so this polling pass only drains its
/// message reader (keeping its cursor current) and returns without
/// clearing or re-invoking handlers. In every other shape this
/// system is the fallback dispatcher, unchanged.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: each Option preserves the optional-input contract of the sibling dispatch systems"
)]
pub fn handle_focus_keys_system(
    mut messages: Option<MessageReader<KeyboardInput>>,
    keyboard: Option<Res<ButtonInput<KeyCode>>>,
    input_focus: Option<Res<InputFocus>>,
    scope: Option<Res<FocusScopeState>>,
    map: Option<Res<FocusEntityMap>>,
    suspended: Option<Res<KeyDispatchSuspended>>,
    dispatch_probe: Option<Res<NativeInputDispatchActive>>,
    interleaved: Option<Res<InterleavedKeyDispatchRegistered>>,
    mut frame: Option<ResMut<FocusKeyFrameState>>,
    parents: Query<&ChildOf>,
    handlers: Query<&FocusKeyHandler>,
    focus_entities: Query<(Entity, &FocusId)>,
    primary_windows: Query<Entity, bevy::ecs::query::With<PrimaryWindow>>,
    early: Option<Res<EarlyKeyEventHandlers>>,
    late: Option<Res<LateKeyEventHandlers>>,
) {
    let events = collect_key_events(&mut messages, keyboard.as_deref());
    if native_dispatch_owns(dispatch_probe.as_deref(), !primary_windows.is_empty()) {
        return;
    }
    // WP-23-3/FOK-03: the merged interleaved walk
    // (`super::handle_key_dispatch_system`, registered by the
    // interaction primitives ahead of this system) is the polling
    // engine; this legacy pass then only drains its reader (above)
    // and must not clear the frame state or re-invoke handlers.
    if interleaved.is_some_and(|flag| flag.0) {
        return;
    }
    if let Some(frame) = frame.as_deref_mut() {
        frame.clear();
    }
    if events.is_empty() {
        return;
    }
    if suspended.is_some_and(|s| s.0) {
        if let Some(frame) = frame.as_deref_mut() {
            for event in &events {
                if event.state == ButtonState::Pressed {
                    frame.mark_stopped(event.key_code);
                }
            }
        }
        return;
    }
    let target = focused_key_target_resolved(input_focus.as_deref())
        .filter(|entity| !primary_windows.iter().any(|window| window == *entity));
    let fallback_origin = primary_windows.iter().next().unwrap_or(Entity::PLACEHOLDER);
    for event in &events {
        let origin = target.unwrap_or_else(|| {
            unfocused_dispatch_origin(
                scope.as_deref(),
                map.as_deref(),
                &focus_entities,
                fallback_origin,
            )
        });
        if let Some(early) = early.as_deref() {
            let result = early.invoke(origin, event);
            if result.stops_propagation() {
                if event.state == ButtonState::Pressed
                    && let Some(frame) = frame.as_deref_mut()
                {
                    frame.mark_stopped(event.key_code);
                }
                continue;
            }
        }
        let Some(target) = target else {
            // No primary focus: only early global handlers run; the focus
            // tree, shortcuts, and late handlers ignore the event.
            continue;
        };
        let result = dispatch_focus_key_chain(target, event, &parents, &handlers);
        if result.stops_propagation() {
            if event.state == ButtonState::Pressed
                && let Some(frame) = frame.as_deref_mut()
            {
                frame.mark_stopped(event.key_code);
            }
            continue;
        }
        if let Some(late) = late.as_deref() {
            let result = late.invoke(target, event);
            if result.stops_propagation()
                && event.state == ButtonState::Pressed
                && let Some(frame) = frame.as_deref_mut()
            {
                frame.mark_stopped(event.key_code);
            }
        }
    }
}

/// Primary-focus target used by the dispatch systems: only Bevy's
/// [`InputFocus`] entity counts (WP-29-1/FOK-14); a remembered
/// [`FocusScopeState`] ID without a primary focus is not promoted into a
/// focus-tree dispatch target, mirroring Flutter's no-primary-focus
/// ignore (`focus_manager.dart:2331-2334`).
pub(super) fn focused_key_target_resolved(input_focus: Option<&InputFocus>) -> Option<Entity> {
    input_focus.and_then(InputFocus::get)
}

/// Dispatch origin for global early handlers while no primary focus
/// exists: the remembered scope-focused surface through
/// [`FocusEntityMap`]/[`FocusId`], else `fallback` (the root surface /
/// window). Only early handlers are fed this origin; the focus tree and
/// shortcuts stay ignored without a primary focus (WP-29-1/FOK-14).
pub(super) fn unfocused_dispatch_origin(
    scope: Option<&FocusScopeState>,
    map: Option<&FocusEntityMap>,
    focus_entities: &Query<(Entity, &FocusId)>,
    fallback: Entity,
) -> Entity {
    let Some(focused_id) = scope.and_then(FocusScopeState::focused_id) else {
        return fallback;
    };
    map.and_then(|map| map.entity_of(focused_id))
        .or_else(|| {
            focus_entities
                .iter()
                .find(|(_, focus_id)| focus_id.0 == focused_id)
                .map(|(entity, _)| entity)
        })
        .unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::{
        FocusKeyHandler, KeyDispatchSuspended, KeyEventResult, combine_key_event_results,
        handle_focus_keys_system,
    };
    use crate::input::FocusId;
    use bevy::MinimalPlugins;
    use bevy::app::App;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::input::ButtonInput;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::input_focus::{FocusCause, InputFocus};
    use std::sync::{Arc, Mutex};

    fn counter() -> Arc<Mutex<Vec<Entity>>> {
        Arc::new(Mutex::new(Vec::new()))
    }

    fn key_message(key_code: KeyCode) -> KeyboardInput {
        KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    /// Builds an app whose focused chain is root -> child -> leaf, with
    /// recording handlers on root and child returning the given results
    /// for `KeyCode::KeyS`; the leaf holds `InputFocus`.
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn chain_app(
        child_result: KeyEventResult,
    ) -> (App, Arc<Mutex<Vec<Entity>>>, Arc<Mutex<Vec<Entity>>>) {
        let child_calls = counter();
        let root_calls = counter();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_message::<KeyboardInput>();
        app.init_resource::<InputFocus>();
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.add_systems(bevy::app::Update, handle_focus_keys_system);
        let root_counter = Arc::clone(&root_calls);
        let child_counter = Arc::clone(&child_calls);
        let root = app
            .world_mut()
            .spawn(FocusKeyHandler::new(move |entity, _| {
                root_counter.lock().unwrap().push(entity);
                KeyEventResult::Handled
            }))
            .id();
        let child = app
            .world_mut()
            .spawn((
                ChildOf(root),
                FocusKeyHandler::new(move |entity, _| {
                    child_counter.lock().unwrap().push(entity);
                    child_result
                }),
            ))
            .id();
        let leaf = app.world_mut().spawn(ChildOf(child)).id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(leaf, FocusCause::Navigated);
        (app, child_calls, root_calls)
    }

    #[test]
    fn combine_results_handled_wins_then_skip_then_ignored() {
        // Flutter `combineKeyEventResults` (focus_manager.dart:98-111).
        use KeyEventResult::{Handled, Ignored, SkipRemainingHandlers};
        assert_eq!(
            combine_key_event_results([Ignored, Handled, SkipRemainingHandlers]),
            Handled
        );
        assert_eq!(
            combine_key_event_results([Ignored, SkipRemainingHandlers]),
            SkipRemainingHandlers
        );
        assert_eq!(combine_key_event_results([Ignored, Ignored]), Ignored);
        assert_eq!(combine_key_event_results([]), Ignored);
        assert!(Handled.stops_propagation() && Handled.is_handled());
        assert!(SkipRemainingHandlers.stops_propagation() && !SkipRemainingHandlers.is_handled());
        assert!(!Ignored.stops_propagation());
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "test assertions on recorded handler calls"
    )]
    fn handled_at_focused_child_stops_parent_handler() {
        let (mut app, child_calls, root_calls) = chain_app(KeyEventResult::Handled);
        app.world_mut().write_message(key_message(KeyCode::KeyS));
        app.update();
        assert_eq!(child_calls.lock().unwrap().len(), 1);
        assert_eq!(
            root_calls.lock().unwrap().len(),
            0,
            "Handled stops the walk before the parent"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "test assertions on recorded handler calls"
    )]
    fn ignored_propagates_to_parent_handler() {
        let (mut app, child_calls, root_calls) = chain_app(KeyEventResult::Ignored);
        app.world_mut().write_message(key_message(KeyCode::KeyS));
        app.update();
        assert_eq!(child_calls.lock().unwrap().len(), 1);
        assert_eq!(
            root_calls.lock().unwrap().len(),
            1,
            "Ignored continues leaf-to-root"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "test assertions on recorded handler calls"
    )]
    fn skip_remaining_handlers_stops_parent_handler() {
        let (mut app, child_calls, root_calls) = chain_app(KeyEventResult::SkipRemainingHandlers);
        app.world_mut().write_message(key_message(KeyCode::KeyS));
        app.update();
        assert_eq!(child_calls.lock().unwrap().len(), 1);
        assert_eq!(root_calls.lock().unwrap().len(), 0);
    }

    #[test]
    fn no_focus_no_handler_runs() {
        #[allow(clippy::unwrap_used, reason = "test assertions on spawned ECS state")]
        {
            let (mut app, child_calls, root_calls) = chain_app(KeyEventResult::Ignored);
            app.world_mut().resource_mut::<InputFocus>().clear();
            app.world_mut().write_message(key_message(KeyCode::KeyS));
            app.update();
            assert_eq!(child_calls.lock().unwrap().len(), 0);
            assert_eq!(root_calls.lock().unwrap().len(), 0);
        }
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "test assertions on recorded handler calls"
    )]
    fn suspended_dispatch_invokes_no_handler() {
        let (mut app, child_calls, root_calls) = chain_app(KeyEventResult::Ignored);
        app.insert_resource(KeyDispatchSuspended(true));
        app.world_mut().write_message(key_message(KeyCode::KeyS));
        app.update();
        assert_eq!(child_calls.lock().unwrap().len(), 0);
        assert_eq!(root_calls.lock().unwrap().len(), 0);
    }

    #[test]
    fn scope_focused_id_without_input_focus_is_ignored_by_focus_tree() {
        #[allow(
            clippy::unwrap_used,
            clippy::expect_used,
            reason = "test assertions on spawned ECS state"
        )]
        {
            let calls = counter();
            let counter_clone = Arc::clone(&calls);
            let mut app = App::new();
            app.add_plugins(MinimalPlugins);
            app.add_message::<KeyboardInput>();
            app.init_resource::<InputFocus>();
            app.insert_resource(ButtonInput::<KeyCode>::default());
            app.insert_resource(crate::input::FocusScopeState::new());
            app.add_systems(bevy::app::Update, handle_focus_keys_system);
            let surface = app.world_mut().spawn(FocusId::new("editor")).id();
            {
                let mut commands = app.world_mut().commands();
                commands
                    .entity(surface)
                    .insert(FocusKeyHandler::new(move |entity, _| {
                        counter_clone.lock().unwrap().push(entity);
                        KeyEventResult::Handled
                    }));
            }
            app.world_mut().flush();
            {
                let mut scope = app
                    .world_mut()
                    .resource_mut::<crate::input::FocusScopeState>();
                scope.register("editor");
                assert!(scope.focus("editor"));
            }
            app.world_mut().write_message(key_message(KeyCode::KeyS));
            app.update();
            assert!(
                calls.lock().unwrap().is_empty(),
                "without a primary InputFocus the remembered scope focus is ignored"
            );
            let _ = surface;
        }
    }
}

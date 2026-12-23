//! Keyboard shortcuts, actions, and dispatch.

use super::shortcut_activators::ShortcutActivator;
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::system::Commands;
use bevy::input::ButtonInput;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

pub use super::shortcuts_dispatch::handle_shortcuts_system;

/// Per-intent predicate evaluated with the same entity the action handler
/// receives (Flutter's `Action.isEnabled(intent, context)` /
/// `Action.consumesKey(intent)` hooks, reduced to the entity).
pub type ActionPredicate = dyn Fn(Entity) -> bool + Send + Sync;

/// Result of invoking an action for an intent.
///
/// Mirrors Flutter's dispatch outcomes (`actions.dart`): a missing
/// action, a found-but-disabled action (which stops the ancestor
/// walk), a handler that ran and consumed the key, or a handler that
/// ran without consuming it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum InvokeOutcome {
    /// No action is registered for the intent; dispatch continues.
    #[default]
    NotFound,
    /// An action is registered but disabled (map-wide, per-intent
    /// predicate, or dispatcher); dispatch stops here instead of
    /// falling through to ancestors.
    FoundDisabled,
    /// The handler ran and consumes the key; dispatch stops.
    Invoked,
    /// The handler ran but its `consumes_key` predicate returned
    /// `false`; the listener/shortcut chain continues upward.
    InvokedNotConsumed,
}

impl InvokeOutcome {
    /// Returns `true` when a handler actually ran.
    #[must_use]
    pub const fn invoked(self) -> bool {
        matches!(self, Self::Invoked | Self::InvokedNotConsumed)
    }

    /// Returns `true` when dispatch must stop (`Invoked` or found-but-disabled).
    #[must_use]
    pub const fn stops_dispatch(self) -> bool {
        matches!(self, Self::Invoked | Self::FoundDisabled)
    }
}

/// Platform profile for text-editing shortcuts (found-text-input WP-2).
///
/// Flutter binds editing chords per platform
/// (`default_text_editing_shortcuts.dart`): Windows/Linux use `Ctrl` as
/// the command modifier and `Ctrl` for word motion, macOS uses `Cmd`
/// (`Super`) for command and `Option` for word motion (with
/// `Ctrl+A/E/F/B/N/P` as Emacs-style movement).
///
/// Design-system text fields read this resource (defaulting to
/// [`Self::for_target_os`]) so hosts and tests can inject a profile
/// explicitly.
#[derive(bevy::ecs::resource::Resource, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextEditShortcutProfile {
    /// Windows/Linux profile: command = Ctrl, word = Ctrl, line = Alt.
    WindowsLinux,
    /// macOS profile: command = Cmd (Super), word = Alt, line = Cmd.
    MacOs,
}

impl Default for TextEditShortcutProfile {
    fn default() -> Self {
        Self::for_target_os()
    }
}

impl TextEditShortcutProfile {
    /// Returns the profile for the compile target OS.
    #[must_use]
    pub const fn for_target_os() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(not(target_os = "macos"))]
        {
            Self::WindowsLinux
        }
    }

    /// Returns `true` for the macOS profile.
    #[must_use]
    pub const fn is_mac_os(self) -> bool {
        matches!(self, Self::MacOs)
    }

    /// Resolves the command modifier from the physical Ctrl/Super state:
    /// Ctrl on Windows/Linux, Super (Cmd) on macOS.
    #[must_use]
    pub const fn command_is_active(self, control: bool, super_key: bool) -> bool {
        match self {
            Self::WindowsLinux => control,
            Self::MacOs => super_key,
        }
    }

    /// Resolves the word-motion modifier: Ctrl on Windows/Linux, Alt on macOS.
    #[must_use]
    pub const fn word_is_active(self, control: bool, _super_key: bool, alt: bool) -> bool {
        match self {
            Self::WindowsLinux => control,
            Self::MacOs => alt,
        }
    }

    /// Resolves the line-boundary modifier: Alt on Windows/Linux, Cmd on macOS.
    #[must_use]
    pub const fn line_is_active(self, _control: bool, super_key: bool, alt: bool) -> bool {
        match self {
            Self::WindowsLinux => alt,
            Self::MacOs => super_key,
        }
    }
}

/// Emitted whenever an action handler runs.
///
/// Targets the entity that owns the invoked [`Actions`] /
/// [`ActionOverrides`] entry — from [`Actions::invoke`],
/// [`ActionDispatcher::invoke`], and shortcut dispatch, including
/// ancestor hits (the owning ancestor, not the matching surface).
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct ActionInvoked {
    /// The entity whose action map owned the invoked handler.
    pub entity: Entity,
    /// The intent that was invoked.
    pub intent: String,
}

/// Type-erased action invoked for a shortcut intent.
///
/// Handlers receive the entity that owns the shortcut surface and [`Commands`],
/// so an action can mutate the world like Flutter's `Action.invoke`.
pub type ActionHandler = dyn Fn(Entity, &mut Commands) + Send + Sync;

/// Keyboard modifier flags sampled from a [`ButtonInput<KeyCode>`].
///
/// A tiny bitflags newtype so modifier state is a single comparable value
/// instead of a cluster of booleans: chords and text-editing shortcuts can
/// compare whole modifier sets with `==` (exact-match semantics) or probe
/// individual flags with [`Self::contains`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Modifiers(u8);

impl Modifiers {
    const SHIFT_BIT: u8 = 1 << 0;
    const CONTROL_BIT: u8 = 1 << 1;
    const ALT_BIT: u8 = 1 << 2;
    const SUPER_BIT: u8 = 1 << 3;

    /// No modifiers held.
    pub const NONE: Self = Self(0);
    /// Shift held (either side).
    pub const SHIFT: Self = Self(Self::SHIFT_BIT);
    /// Control held (either side).
    pub const CONTROL: Self = Self(Self::CONTROL_BIT);
    /// Alt held (either side).
    pub const ALT: Self = Self(Self::ALT_BIT);
    /// Platform Super / Meta held (either side).
    pub const SUPER: Self = Self(Self::SUPER_BIT);

    /// Creates modifiers from raw bits (unknown bits are preserved so
    /// equality stays exact).
    #[must_use]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    /// Returns the raw flag bits.
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Returns `true` when no modifier flag is set.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` when every flag in `other` is set on `self`.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Adds Shift to the set.
    #[must_use]
    pub const fn with_shift(self) -> Self {
        Self(self.0 | Self::SHIFT_BIT)
    }

    /// Adds Control to the set.
    #[must_use]
    pub const fn with_control(self) -> Self {
        Self(self.0 | Self::CONTROL_BIT)
    }

    /// Adds Alt to the set.
    #[must_use]
    pub const fn with_alt(self) -> Self {
        Self(self.0 | Self::ALT_BIT)
    }

    /// Adds the platform Super / Meta key to the set.
    #[must_use]
    pub const fn with_super(self) -> Self {
        Self(self.0 | Self::SUPER_BIT)
    }

    /// Samples the modifiers currently held on `keyboard` (either the left
    /// or the right variant of each modifier counts).
    #[must_use]
    pub fn from_keyboard(keyboard: &ButtonInput<KeyCode>) -> Self {
        let mut modifiers = Self::NONE;
        if modifier_pressed(keyboard, KeyCode::ShiftLeft, KeyCode::ShiftRight) {
            modifiers = modifiers.with_shift();
        }
        if modifier_pressed(keyboard, KeyCode::ControlLeft, KeyCode::ControlRight) {
            modifiers = modifiers.with_control();
        }
        if modifier_pressed(keyboard, KeyCode::AltLeft, KeyCode::AltRight) {
            modifiers = modifiers.with_alt();
        }
        if modifier_pressed(keyboard, KeyCode::SuperLeft, KeyCode::SuperRight) {
            modifiers = modifiers.with_super();
        }
        modifiers
    }

    /// Samples the modifiers currently held on a logical-key
    /// `ButtonInput<Key>` (the pattern `bevy_ui_widgets`' text input
    /// uses, and the source the Cupertino headless keyboard dispatch
    /// snapshots when the host provides one).
    #[must_use]
    pub fn from_logical_keys(keys: &ButtonInput<Key>) -> Self {
        let mut modifiers = Self::NONE;
        if keys.pressed(Key::Shift) {
            modifiers = modifiers.with_shift();
        }
        if keys.pressed(Key::Control) {
            modifiers = modifiers.with_control();
        }
        if keys.pressed(Key::Alt) {
            modifiers = modifiers.with_alt();
        }
        if keys.pressed(Key::Super) {
            modifiers = modifiers.with_super();
        }
        modifiers
    }

    /// Folds one [`KeyboardInput`] message's modifier activity into
    /// this snapshot.
    ///
    /// This is what makes editing shortcuts work on hosts that
    /// deliver input only as messages (headless tests,
    /// `MinimalPlugins`): a modifier pressed in an earlier frame
    /// stays held here until its release message is read. The
    /// layout-aware logical key wins; the physical left/right key
    /// codes are the fallback, mirroring `bevy_ui_widgets`.
    #[must_use]
    pub fn observe_keyboard_input(self, message: &KeyboardInput) -> Self {
        let pressed = message.state == ButtonState::Pressed;
        let bit = match &message.logical_key {
            Key::Shift => Some(Self::SHIFT_BIT),
            Key::Control => Some(Self::CONTROL_BIT),
            Key::Alt => Some(Self::ALT_BIT),
            Key::Super => Some(Self::SUPER_BIT),
            _ => match message.key_code {
                KeyCode::ShiftLeft | KeyCode::ShiftRight => Some(Self::SHIFT_BIT),
                KeyCode::ControlLeft | KeyCode::ControlRight => Some(Self::CONTROL_BIT),
                KeyCode::AltLeft | KeyCode::AltRight => Some(Self::ALT_BIT),
                KeyCode::SuperLeft | KeyCode::SuperRight => Some(Self::SUPER_BIT),
                _ => None,
            },
        };
        match bit {
            Some(bit) if pressed => Self(self.0 | bit),
            Some(bit) => Self(self.0 & !bit),
            None => self,
        }
    }

    /// Removes Shift from the set.
    #[must_use]
    pub const fn without_shift(self) -> Self {
        Self(self.0 & !Self::SHIFT_BIT)
    }

    /// Removes Control from the set.
    #[must_use]
    pub const fn without_control(self) -> Self {
        Self(self.0 & !Self::CONTROL_BIT)
    }

    /// Removes Alt from the set.
    #[must_use]
    pub const fn without_alt(self) -> Self {
        Self(self.0 & !Self::ALT_BIT)
    }

    /// Removes the platform Super / Meta key from the set.
    #[must_use]
    pub const fn without_super(self) -> Self {
        Self(self.0 & !Self::SUPER_BIT)
    }
}

impl std::ops::BitOr for Modifiers {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for Modifiers {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// A key plus modifier chord, the Rust subset of Flutter's
/// `ShortcutActivator`.
///
/// [`Self::matches`] fires on the key's press edge (`just_pressed`) and requires
/// the exact modifier state, so `Ctrl+S` does not also match a plain `S`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyChord {
    /// The key that must be pressed.
    pub key: KeyCode,
    /// The exact modifier set that must be held.
    pub modifiers: Modifiers,
    /// Whether OS key-repeat presses of `key` also match.
    ///
    /// Defaults to `false` (matching this crate's press-edge-only
    /// behavior): a held key fires once. Set to `true` to also fire on
    /// repeats, which [`handle_shortcuts_system`] detects from
    /// `KeyboardInput` messages (Flutter's `includeRepeats`, opt-in here
    /// instead of Flutter's `true` default so existing bindings keep
    /// their single-fire behavior).
    pub include_repeats: bool,
}

impl KeyChord {
    /// Creates a chord for `key` with no modifiers.
    #[must_use]
    pub const fn new(key: KeyCode) -> Self {
        Self {
            key,
            modifiers: Modifiers::NONE,
            include_repeats: false,
        }
    }

    /// Sets whether OS key-repeat presses also match (see
    /// [`Self::include_repeats`]).
    #[must_use]
    pub const fn include_repeats(mut self, include: bool) -> Self {
        self.include_repeats = include;
        self
    }

    /// Requires Shift.
    #[must_use]
    pub const fn shift(mut self) -> Self {
        self.modifiers = self.modifiers.with_shift();
        self
    }

    /// Requires Control.
    #[must_use]
    pub const fn control(mut self) -> Self {
        self.modifiers = self.modifiers.with_control();
        self
    }

    /// Requires Alt.
    #[must_use]
    pub const fn alt(mut self) -> Self {
        self.modifiers = self.modifiers.with_alt();
        self
    }

    /// Requires the platform Super / Meta key.
    #[must_use]
    pub const fn super_key(mut self) -> Self {
        self.modifiers = self.modifiers.with_super();
        self
    }

    /// Returns `true` when the chord's key was just pressed with exactly the
    /// chord's modifiers held.
    #[must_use]
    pub fn matches(self, keyboard: &ButtonInput<KeyCode>) -> bool {
        keyboard.just_pressed(self.key) && self.modifiers_match(keyboard)
    }

    /// Returns `true` when the keyboard's modifier state equals the chord's.
    #[must_use]
    pub fn modifiers_match(self, keyboard: &ButtonInput<KeyCode>) -> bool {
        self.modifiers == Modifiers::from_keyboard(keyboard)
    }

    /// Repeat-aware match used by [`handle_shortcuts_system`]: `is_repeat`
    /// reports that this frame's press of [`Self::key`] came from an OS
    /// key-repeat `KeyboardInput` (in which case Bevy's `ButtonInput`
    /// also reports a fresh press edge, which must not re-fire a
    /// non-repeat chord).
    #[must_use]
    pub fn matches_with_repeats(self, keyboard: &ButtonInput<KeyCode>, is_repeat: bool) -> bool {
        if !self.modifiers_match(keyboard) {
            return false;
        }
        if self.include_repeats {
            keyboard.just_pressed(self.key) || is_repeat
        } else {
            keyboard.just_pressed(self.key) && !is_repeat
        }
    }
}

/// Returns `true` when either the left or right variant of a modifier is held.
fn modifier_pressed(keyboard: &ButtonInput<KeyCode>, left: KeyCode, right: KeyCode) -> bool {
    keyboard.pressed(left) || keyboard.pressed(right)
}

/// Map from key chords to intent IDs, attached to a shortcut surface
/// (Flutter's `Shortcuts` widget).
///
/// Bindings are [`ShortcutActivator`]s (WP-23-3/FOK-05): physical
/// [`KeyChord`]s convert in via `From`, and logical-key /
/// produced-character / logical-set activators bind through
/// [`Self::bind_activator`] (or the builder's `bind_logical` /
/// `bind_character` forms).
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct ShortcutMap {
    /// Activator / intent-ID pairs in declaration order.
    pub bindings: Vec<(ShortcutActivator, String)>,
}

impl ShortcutMap {
    /// Creates an empty shortcut map.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or replaces the intent bound to `chord` (any activator
    /// form: [`KeyChord`], [`super::LogicalKeyChord`],
    /// [`super::CharacterChord`], [`super::LogicalKeySetChord`], or
    /// a [`ShortcutActivator`] directly).
    pub fn bind(
        &mut self,
        chord: impl Into<ShortcutActivator>,
        intent: impl Into<String>,
    ) -> &mut Self {
        self.bind_activator(chord.into(), intent)
    }

    /// Adds or replaces the intent bound to `activator`.
    pub fn bind_activator(
        &mut self,
        activator: ShortcutActivator,
        intent: impl Into<String>,
    ) -> &mut Self {
        let intent = intent.into();
        if let Some((_, existing)) = self
            .bindings
            .iter_mut()
            .find(|(candidate, _)| *candidate == activator)
        {
            *existing = intent;
        } else {
            self.bindings.push((activator, intent));
        }
        self
    }

    /// Returns the intent of the first binding whose chord matches the
    /// keyboard's current press edge.
    #[deprecated(
        note = "superseded by message-routed shortcut dispatch (pressed `KeyboardInput` events); retained for snapshot-based hosts"
    )]
    #[must_use]
    pub fn matching_intent(&self, keyboard: &ButtonInput<KeyCode>) -> Option<&str> {
        self.bindings
            .iter()
            .find(|(activator, _)| activator.matches_snapshot(keyboard))
            .map(|(_, intent)| intent.as_str())
    }

    /// Matches one pressed key event against the bindings.
    ///
    /// Message-routed dispatch variant (WP-10/FOK-03, WP-23-3/FOK-05).
    /// Physical chords match `key_code`; logical chords match
    /// `logical_key`; character chords match the produced text; logical
    /// sets match the folded pressed logical-key set. Non-repeat events
    /// fire regardless of `include_repeats`; repeat events fire only for
    /// activators that accept repeats.
    #[must_use]
    pub(crate) fn matching_intent_for_event(
        &self,
        event: &KeyboardInput,
        modifiers: Modifiers,
        pressed_logical_keys: &HashSet<Key>,
    ) -> Option<&str> {
        self.bindings
            .iter()
            .find(|(activator, _)| {
                activator.matches_event_with_pressed(event, modifiers, Some(pressed_logical_keys))
            })
            .map(|(_, intent)| intent.as_str())
    }
}

/// Intent-to-action map attached to a shortcut surface (Flutter's `Actions`
/// widget).
#[derive(Component, Clone)]
#[allow(
    clippy::struct_field_names,
    reason = "`Actions::actions` mirrors Flutter's `Actions` widget field name"
)]
pub struct Actions {
    /// Intent ID to action handler.
    pub actions: HashMap<String, Arc<ActionHandler>>,
    /// Gates focus, shortcuts, and actions together
    /// (`FocusableActionDetector.enabled`). A disabled map makes every
    /// registered intent report [`InvokeOutcome::FoundDisabled`].
    pub enabled: bool,
    /// Per-intent enabled predicates (Flutter's `Action.isEnabled`);
    /// intents without an entry are enabled.
    enabled_predicates: HashMap<String, Arc<ActionPredicate>>,
    /// Per-intent consumes-key predicates (Flutter's
    /// `Action.consumesKey`); intents without an entry consume the key.
    consumes_key_predicates: HashMap<String, Arc<ActionPredicate>>,
}

impl Default for Actions {
    fn default() -> Self {
        Self {
            actions: HashMap::new(),
            enabled: true,
            enabled_predicates: HashMap::new(),
            consumes_key_predicates: HashMap::new(),
        }
    }
}

impl fmt::Debug for Actions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Actions")
            .field("intent_count", &self.actions.len())
            .field("enabled", &self.enabled)
            .field("enabled_predicates", &self.enabled_predicates.len())
            .field(
                "consumes_key_predicates",
                &self.consumes_key_predicates.len(),
            )
            .finish()
    }
}

impl Actions {
    /// Creates an enabled, empty action map.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets whether the action map is enabled.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Registers `handler` for `intent`, replacing an existing handler.
    #[must_use]
    pub fn action(
        mut self,
        intent: impl Into<String>,
        handler: impl Fn(Entity, &mut Commands) + Send + Sync + 'static,
    ) -> Self {
        self.add_action(intent, handler);
        self
    }

    /// Registers `handler` for `intent` in place, with the default
    /// predicates (enabled, consumes the key). Re-registering an intent
    /// resets its predicates.
    pub fn add_action(
        &mut self,
        intent: impl Into<String>,
        handler: impl Fn(Entity, &mut Commands) + Send + Sync + 'static,
    ) {
        let intent = intent.into();
        self.enabled_predicates.remove(&intent);
        self.consumes_key_predicates.remove(&intent);
        self.actions.insert(intent, Arc::new(handler));
    }

    /// Registers `handler` for `intent` with per-intent outcome predicates.
    ///
    /// - `enabled` gate-checks the handler: a disabled handler reports
    ///   [`InvokeOutcome::FoundDisabled`] and stops dispatch.
    /// - `consumes_key` decides whether a successful invoke stops the chain
    ///   ([`InvokeOutcome::Invoked`]) or lets it continue
    ///   ([`InvokeOutcome::InvokedNotConsumed`], Flutter's
    ///   `KeyEventResult.skipRemainingHandlers`).
    ///
    /// Both predicates receive the same entity the handler receives.
    pub fn add_action_outcome(
        &mut self,
        intent: impl Into<String>,
        handler: impl Fn(Entity, &mut Commands) + Send + Sync + 'static,
        enabled: impl Fn(Entity) -> bool + Send + Sync + 'static,
        consumes_key: impl Fn(Entity) -> bool + Send + Sync + 'static,
    ) {
        let intent = intent.into();
        self.enabled_predicates
            .insert(intent.clone(), Arc::new(enabled));
        self.consumes_key_predicates
            .insert(intent.clone(), Arc::new(consumes_key));
        self.actions.insert(intent, Arc::new(handler));
    }

    /// Builder form of [`Self::add_action_outcome`].
    #[must_use]
    pub fn action_outcome(
        mut self,
        intent: impl Into<String>,
        handler: impl Fn(Entity, &mut Commands) + Send + Sync + 'static,
        enabled: impl Fn(Entity) -> bool + Send + Sync + 'static,
        consumes_key: impl Fn(Entity) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.add_action_outcome(intent, handler, enabled, consumes_key);
        self
    }

    /// Returns `true` when an action for `intent` exists and is enabled
    /// for `entity`: the map is enabled and the per-intent predicate (if
    /// any) accepts.
    #[must_use]
    pub fn is_enabled(&self, intent: &str, entity: Entity) -> bool {
        self.enabled
            && self.actions.contains_key(intent)
            && self
                .enabled_predicates
                .get(intent)
                .is_none_or(|predicate| predicate(entity))
    }

    /// Returns `true` when the action for `intent` consumes the key
    /// (default), or `false` when no action exists or its
    /// `consumes_key` predicate rejects.
    #[must_use]
    pub fn consumes_key(&self, intent: &str, entity: Entity) -> bool {
        self.actions.contains_key(intent)
            && self
                .consumes_key_predicates
                .get(intent)
                .is_none_or(|predicate| predicate(entity))
    }

    /// Invokes the action registered for `intent` on `entity`.
    ///
    /// On a successful invoke the handler runs and an [`ActionInvoked`]
    /// event is triggered on `entity` (the owning entity for direct
    /// calls); [`InvokeOutcome::InvokedNotConsumed`] reports a handler
    /// whose `consumes_key` predicate returned `false`.
    pub fn invoke(&self, intent: &str, entity: Entity, commands: &mut Commands) -> InvokeOutcome {
        self.invoke_for(intent, entity, entity, commands)
    }

    /// Dispatch-internal invoke: the handler receives `target` (the
    /// surface/focused entity, as before), while the [`ActionInvoked`]
    /// event targets `owner` (the entity whose map holds the handler,
    /// which is an ancestor for ancestor hits).
    pub(crate) fn invoke_for(
        &self,
        intent: &str,
        target: Entity,
        owner: Entity,
        commands: &mut Commands,
    ) -> InvokeOutcome {
        if !self.enabled {
            return if self.actions.contains_key(intent) {
                InvokeOutcome::FoundDisabled
            } else {
                InvokeOutcome::NotFound
            };
        }
        let Some(handler) = self.actions.get(intent) else {
            return InvokeOutcome::NotFound;
        };
        if self
            .enabled_predicates
            .get(intent)
            .is_some_and(|predicate| !predicate(target))
        {
            return InvokeOutcome::FoundDisabled;
        }
        handler(target, commands);
        commands.trigger(ActionInvoked {
            entity: owner,
            intent: intent.to_owned(),
        });
        if self.consumes_key(intent, target) {
            InvokeOutcome::Invoked
        } else {
            InvokeOutcome::InvokedNotConsumed
        }
    }
}

/// Per-subtree override of intent handlers (Flutter's `ActionDispatcher`).
///
/// A dispatcher takes precedence over the [`Actions`] on the same entity and
/// lets a subtree intercept or replace an action without mutating the map that
/// declares it.
///
/// Despite the name this type is an override map, not Flutter's
/// invocation-policy dispatcher — only the lookup order it participates in
/// (override, then local actions, then ancestors) matches Flutter. The name
/// `ActionDispatcher` is deprecated in favor of the [`ActionOverrides`] alias
/// and retained for compatibility.
#[derive(Component, Clone, Default)]
pub struct ActionDispatcher {
    /// Intent ID to overriding handler.
    pub overrides: HashMap<String, Arc<ActionHandler>>,
}

impl fmt::Debug for ActionDispatcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActionDispatcher")
            .field("override_count", &self.overrides.len())
            .finish()
    }
}

impl ActionDispatcher {
    /// Creates an empty dispatcher.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an override for `intent`.
    #[must_use]
    pub fn override_action(
        mut self,
        intent: impl Into<String>,
        handler: impl Fn(Entity, &mut Commands) + Send + Sync + 'static,
    ) -> Self {
        self.overrides.insert(intent.into(), Arc::new(handler));
        self
    }

    /// Invokes an override for `intent`, returning
    /// [`InvokeOutcome::Invoked`] when one ran (overrides always consume
    /// the key) after triggering [`ActionInvoked`] on `entity`.
    pub fn invoke(&self, intent: &str, entity: Entity, commands: &mut Commands) -> InvokeOutcome {
        self.invoke_for(intent, entity, entity, commands)
    }

    /// Dispatch-internal invoke mirroring [`Actions::invoke_for`]
    /// (WP-23-3/FOK-06): the handler receives `target` (the binding
    /// entity for an intent a descendant established), while the
    /// [`ActionInvoked`] event targets `owner` (the entity whose
    /// override map holds the handler — an ancestor for ancestor
    /// overrides answering a descendant-established intent).
    pub(crate) fn invoke_for(
        &self,
        intent: &str,
        target: Entity,
        owner: Entity,
        commands: &mut Commands,
    ) -> InvokeOutcome {
        let Some(handler) = self.overrides.get(intent) else {
            return InvokeOutcome::NotFound;
        };
        handler(target, commands);
        commands.trigger(ActionInvoked {
            entity: owner,
            intent: intent.to_owned(),
        });
        InvokeOutcome::Invoked
    }
}

/// Preferred name for [`ActionDispatcher`]: an override map consulted
/// before the owning entity's [`Actions`] (the old name is deprecated;
/// see the struct docs).
pub type ActionOverrides = ActionDispatcher;

/// Listens for invoked intents on an entity (Flutter's `ActionListener`).
#[derive(Component, Clone, Default)]
pub struct ActionListener {
    /// Intent ID to listener callback pairs.
    pub listeners: Vec<(String, Arc<ActionHandler>)>,
}

impl fmt::Debug for ActionListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActionListener")
            .field(
                "intents",
                &self
                    .listeners
                    .iter()
                    .map(|(intent, _)| intent.as_str())
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl ActionListener {
    /// Creates an empty listener set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a listener for `intent`.
    #[must_use]
    pub fn listen(
        mut self,
        intent: impl Into<String>,
        listener: impl Fn(Entity, &mut Commands) + Send + Sync + 'static,
    ) -> Self {
        self.listeners.push((intent.into(), Arc::new(listener)));
        self
    }

    /// Invokes every listener registered for `intent`, returning how many ran.
    pub fn invoke(&self, intent: &str, entity: Entity, commands: &mut Commands) -> usize {
        let mut invoked = 0;
        for (candidate, listener) in &self.listeners {
            if candidate == intent {
                listener(entity, commands);
                invoked += 1;
            }
        }
        invoked
    }
}

/// Stable focus ID carried by an entity so shortcut dispatch can follow
/// [`crate::input::FocusScopeState`].
#[derive(Component, Debug, Clone, PartialEq, Eq, Hash)]
pub struct FocusId(pub String);

impl FocusId {
    /// Creates a focus ID.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

/// Fluent shortcut/action surface, modeled on Flutter's `Shortcuts` +
/// `Actions` + `ActionListener` widgets.
///
/// The spawned entity carries [`ShortcutMap`], [`Actions`], and
/// [`ActionListener`]. Add an [`ActionOverrides`] override with
/// [`Self::override_action`] and gate dispatch to a focused entity with
/// [`Self::focus_id`]. [`handle_shortcuts_system`] resolves matching chords.
pub struct Shortcuts {
    /// Layout and visual style of the surface node.
    style: UiStyle,
    /// Children spawned inside the surface.
    children: Vec<AnyUiElement>,
    /// Chord-to-intent bindings.
    shortcut_map: ShortcutMap,
    /// Intent-to-action map.
    actions: Actions,
    /// Optional per-subtree dispatcher override.
    dispatcher: Option<ActionDispatcher>,
    /// Intent listeners.
    listeners: ActionListener,
    /// Optional focus ID used to gate dispatch.
    focus_id: Option<FocusId>,
}

/// Intent ID bound to `Escape` by [`Shortcuts::with_defaults`].
pub const DISMISS_INTENT: &str = "dismiss";
/// Intent ID bound to `PageUp` by [`Shortcuts::with_defaults`].
pub const PAGE_UP_INTENT: &str = "page_up";
/// Intent ID bound to `PageDown` by [`Shortcuts::with_defaults`].
pub const PAGE_DOWN_INTENT: &str = "page_down";

impl Shortcuts {
    /// Creates an enabled shortcut surface with no bindings.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle::default(),
            children: Vec::new(),
            shortcut_map: ShortcutMap::new(),
            actions: Actions::default(),
            dispatcher: None,
            listeners: ActionListener::default(),
            focus_id: None,
        }
    }

    /// Creates a surface with the opt-in default bindings (Flutter's
    /// platform shortcut table, reduced): `Escape` →
    /// [`DISMISS_INTENT`], `PageUp` → [`PAGE_UP_INTENT`], `PageDown` →
    /// [`PAGE_DOWN_INTENT`]. No actions are registered; handlers are
    /// added with [`Self::action`].
    ///
    /// Purely opt-in: [`Self::new`] surfaces and the plugin never bind
    /// these chords implicitly (Bevy buttons already cover
    /// Enter/Space activation). Note the registered overlay Escape
    /// handling runs independently — a dismiss intent handler here
    /// should own its own dismissal policy.
    #[must_use]
    pub fn with_defaults() -> Self {
        Self::new()
            .bind(KeyChord::new(KeyCode::Escape), DISMISS_INTENT)
            .bind(KeyChord::new(KeyCode::PageUp), PAGE_UP_INTENT)
            .bind(KeyChord::new(KeyCode::PageDown), PAGE_DOWN_INTENT)
    }

    /// Binds `chord` to `intent` (physical [`KeyChord`] or any
    /// activator form; see [`ShortcutMap::bind`]).
    #[must_use]
    pub fn bind(mut self, chord: impl Into<ShortcutActivator>, intent: impl Into<String>) -> Self {
        self.shortcut_map.bind(chord, intent);
        self
    }

    /// Binds `activator` to `intent` (WP-23-3/FOK-05).
    #[must_use]
    pub fn bind_activator(
        mut self,
        activator: ShortcutActivator,
        intent: impl Into<String>,
    ) -> Self {
        self.shortcut_map.bind_activator(activator, intent);
        self
    }

    /// Binds a logical-key chord to `intent` (Flutter's
    /// `SingleActivator`, WP-23-3/FOK-05).
    #[must_use]
    pub fn bind_logical(
        mut self,
        chord: super::LogicalKeyChord,
        intent: impl Into<String>,
    ) -> Self {
        self.shortcut_map.bind(chord, intent);
        self
    }

    /// Binds a produced-character chord to `intent` (Flutter's
    /// `CharacterActivator`, WP-23-3/FOK-05).
    #[must_use]
    pub fn bind_character(
        mut self,
        chord: super::CharacterChord,
        intent: impl Into<String>,
    ) -> Self {
        self.shortcut_map.bind(chord, intent);
        self
    }

    /// Registers an action for `intent`.
    #[must_use]
    pub fn action(
        mut self,
        intent: impl Into<String>,
        handler: impl Fn(Entity, &mut Commands) + Send + Sync + 'static,
    ) -> Self {
        self.actions.add_action(intent, handler);
        self
    }

    /// Registers an action for `intent` with per-intent outcome
    /// predicates (see [`Actions::add_action_outcome`]).
    #[must_use]
    pub fn action_outcome(
        mut self,
        intent: impl Into<String>,
        handler: impl Fn(Entity, &mut Commands) + Send + Sync + 'static,
        enabled: impl Fn(Entity) -> bool + Send + Sync + 'static,
        consumes_key: impl Fn(Entity) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.actions
            .add_action_outcome(intent, handler, enabled, consumes_key);
        self
    }

    /// Registers a dispatcher override for `intent`.
    #[must_use]
    pub fn override_action(
        mut self,
        intent: impl Into<String>,
        handler: impl Fn(Entity, &mut Commands) + Send + Sync + 'static,
    ) -> Self {
        let dispatcher = self.dispatcher.get_or_insert_with(ActionDispatcher::new);
        dispatcher
            .overrides
            .insert(intent.into(), Arc::new(handler));
        self
    }

    /// Adds a listener for `intent`.
    #[must_use]
    pub fn listen(
        mut self,
        intent: impl Into<String>,
        listener: impl Fn(Entity, &mut Commands) + Send + Sync + 'static,
    ) -> Self {
        self.listeners
            .listeners
            .push((intent.into(), Arc::new(listener)));
        self
    }

    /// Sets whether the action map is enabled.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.actions.enabled = enabled;
        self
    }

    /// Gates dispatch on a [`crate::input::FocusScopeState`] focus ID.
    #[must_use]
    pub fn focus_id(mut self, id: impl Into<String>) -> Self {
        self.focus_id = Some(FocusId::new(id));
        self
    }
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Shortcuts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shortcuts")
            .field("style", &self.style)
            .field("bindings", &self.shortcut_map)
            .field("actions", &self.actions)
            .field("dispatcher", &self.dispatcher)
            .field("listeners", &self.listeners)
            .field("focus_id", &self.focus_id)
            .finish_non_exhaustive()
    }
}

impl Styled for Shortcuts {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Shortcuts {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Shortcuts {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            children,
            shortcut_map,
            actions,
            dispatcher,
            listeners,
            focus_id,
        } = self;
        let root = style.spawn_node_entity(commands, parent);
        commands
            .entity(root)
            .insert((shortcut_map, actions, listeners));
        if let Some(dispatcher) = dispatcher {
            commands.entity(root).insert(dispatcher);
        }
        if let Some(focus_id) = focus_id {
            commands.entity(root).insert(focus_id);
        }
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

// `handle_shortcuts_system` lives in `super::shortcuts_dispatch` and is
// re-exported at the top of this module.

#[cfg(test)]
mod profile_tests {
    use super::TextEditShortcutProfile;

    #[test]
    fn profile_modifier_matrix() {
        // Windows/Linux: command = Ctrl only (Super does nothing),
        // word = Ctrl, line = Alt.
        let win = TextEditShortcutProfile::WindowsLinux;
        assert!(win.command_is_active(true, false));
        assert!(
            !win.command_is_active(false, true),
            "Meta+A is a no-op on Windows/Linux"
        );
        assert!(win.word_is_active(true, false, false));
        assert!(!win.word_is_active(false, true, true));
        assert!(win.line_is_active(false, false, true));

        // macOS: command = Cmd only, word = Alt, line = Cmd.
        let mac = TextEditShortcutProfile::MacOs;
        assert!(mac.command_is_active(false, true));
        assert!(
            !mac.command_is_active(true, false),
            "plain Ctrl is not command on macOS"
        );
        assert!(mac.word_is_active(false, false, true));
        assert!(!mac.word_is_active(true, true, false));
        assert!(mac.line_is_active(false, true, false));
    }

    #[test]
    fn default_matches_target_os() {
        assert_eq!(
            TextEditShortcutProfile::default(),
            TextEditShortcutProfile::for_target_os()
        );
    }

    #[test]
    fn modifiers_observe_logical_and_physical_streams() {
        // WP-A03/A03: the one modifier snapshot shared by the Md3
        // (`ButtonInput<KeyCode>`) and Cupertino (`ButtonInput<Key>`
        // plus message-stream tracking) headless keyboard dispatches.
        // Flutter's shortcut dispatch reads held modifiers per key
        // event (`default_text_editing_shortcuts.dart`).
        use super::Modifiers;
        use bevy::ecs::entity::Entity;
        use bevy::input::ButtonInput;
        use bevy::input::ButtonState;
        use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};

        fn message(key_code: KeyCode, logical_key: Key, state: ButtonState) -> KeyboardInput {
            KeyboardInput {
                key_code,
                logical_key,
                state,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            }
        }

        // Logical source: a held Ctrl snapshots from `ButtonInput<Key>`.
        let mut keys = ButtonInput::<Key>::default();
        keys.press(Key::Control);
        keys.press(Key::Shift);
        assert_eq!(
            Modifiers::from_logical_keys(&keys),
            Modifiers::CONTROL | Modifiers::SHIFT,
            "logical-key snapshot matches the Cupertino from_keys source"
        );

        // Message-stream source: press via logical key, release via
        // the physical fallback, and vice versa — message-only hosts
        // (headless tests, `MinimalPlugins`) track modifiers this way.
        let mut modifiers = Modifiers::NONE;
        modifiers = modifiers.observe_keyboard_input(&message(
            KeyCode::ControlLeft,
            Key::Control,
            ButtonState::Pressed,
        ));
        assert!(modifiers.contains(Modifiers::CONTROL));
        modifiers = modifiers.observe_keyboard_input(&message(
            KeyCode::ShiftRight,
            Key::Shift,
            ButtonState::Pressed,
        ));
        assert_eq!(modifiers, Modifiers::CONTROL | Modifiers::SHIFT);
        modifiers = modifiers.observe_keyboard_input(&message(
            KeyCode::ControlLeft,
            Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            ButtonState::Released,
        ));
        assert_eq!(modifiers, Modifiers::SHIFT, "physical release clears Ctrl");
        modifiers = modifiers.observe_keyboard_input(&message(
            KeyCode::KeyA,
            Key::Character("a".into()),
            ButtonState::Pressed,
        ));
        assert_eq!(
            modifiers,
            Modifiers::SHIFT,
            "plain characters change nothing"
        );

        // Symmetric removals clear exactly their own bit.
        assert_eq!(
            Modifiers::NONE.with_control().without_control(),
            Modifiers::NONE
        );
        assert_eq!(
            Modifiers::NONE.with_shift().without_shift(),
            Modifiers::NONE
        );
        assert_eq!(Modifiers::NONE.with_alt().without_alt(), Modifiers::NONE);
        assert_eq!(
            Modifiers::NONE.with_super().without_super(),
            Modifiers::NONE
        );
    }
}

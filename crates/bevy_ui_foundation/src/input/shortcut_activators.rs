//! Shortcut activators beyond the physical [`KeyChord`]
//! (WP-23-3/FOK-05).
//!
//! Flutter has three activator families (`shortcuts.dart`):
//! `SingleActivator` (a *logical* key plus exact modifier flags),
//! `CharacterActivator` (the produced character plus exact
//! Alt/Control/Meta, Shift unchecked because the character encodes
//! it), and `LogicalKeySet` (an exact set of logical keys).
//!
//! Bevy's `KeyboardInput` carries both views of a press — the physical
//! `KeyCode` (`KeyS` is the same cap on every layout) and the
//! layout-resolved `logical_key` (`Key::Character("s")` is whatever
//! cap the active layout labels *s*) plus the produced `text`.
//!
//! So the physical chord stays available as
//! [`ShortcutActivator::Key`], and the two Flutter families map onto
//! [`LogicalKeyChord`] and [`CharacterChord`] over the logical key /
//! text.
//!
//! On QWERTZ, for example, Ctrl+Z (undo) is the physical `KeyY` cap
//! producing logical `"z"`: a `LogicalKeyChord::new("z")` with Control
//! fires there, a physical `KeyChord` for `KeyZ` does not — exactly
//! Flutter's `SingleActivator(LogicalKeyboardKey.keyZ, control: true)`
//! (`shortcuts.dart:433-581`).
//!
//! Repeat handling follows Flutter for the new types
//! (`includeRepeats` defaults to `true`, opt out per binding); the
//! legacy physical [`KeyChord`] keeps its documented `false`
//! default so existing bindings keep single-fire behavior (the
//! inverted-default parity item is FOK-15, not this work package).

use super::shortcuts::{KeyChord, Modifiers};
use bevy::input::ButtonInput;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use std::collections::HashSet;

/// One `Shortcuts` binding trigger: a Flutter `ShortcutActivator`
/// reduced to Bevy's input views (see the module docs).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ShortcutActivator {
    /// Physical-position chord ([`KeyChord`]): matches the cap, not
    /// the layout label. The pre-FOK-05 binding shape.
    Key(KeyChord),
    /// Logical-key chord (Flutter's `SingleActivator`): matches
    /// `KeyboardInput::logical_key` with exact modifiers.
    Logical(LogicalKeyChord),
    /// Produced-character chord (Flutter's `CharacterActivator`):
    /// matches the event text with exact Alt/Control/Meta, Shift
    /// unchecked.
    Character(CharacterChord),
    /// Exact logical-key set (Flutter's `LogicalKeySet`): fires
    /// when the pressed logical-key set equals the required set
    /// and the event's own key is a member.
    LogicalSet(LogicalKeySetChord),
}

impl From<KeyChord> for ShortcutActivator {
    fn from(chord: KeyChord) -> Self {
        Self::Key(chord)
    }
}

impl From<LogicalKeyChord> for ShortcutActivator {
    fn from(chord: LogicalKeyChord) -> Self {
        Self::Logical(chord)
    }
}

impl From<CharacterChord> for ShortcutActivator {
    fn from(chord: CharacterChord) -> Self {
        Self::Character(chord)
    }
}

impl From<LogicalKeySetChord> for ShortcutActivator {
    fn from(chord: LogicalKeySetChord) -> Self {
        Self::LogicalSet(chord)
    }
}

impl ShortcutActivator {
    /// Creates a logical-key activator (Flutter's `SingleActivator`
    /// trigger) with no modifiers required.
    #[must_use]
    pub const fn logical(key: Key) -> Self {
        Self::Logical(LogicalKeyChord::new(key))
    }

    /// Creates a produced-character activator (Flutter's
    /// `CharacterActivator`) with no Alt/Control/Meta required.
    #[must_use]
    pub fn character(character: impl Into<String>) -> Self {
        Self::Character(CharacterChord::new(character))
    }

    /// Creates an exact logical-key-set activator (Flutter's
    /// `LogicalKeySet`) over `keys`.
    #[must_use]
    pub fn logical_set(keys: impl IntoIterator<Item = Key>) -> Self {
        Self::LogicalSet(LogicalKeySetChord::new(keys))
    }

    /// Whether OS key-repeat presses of the trigger also match.
    #[must_use]
    pub const fn include_repeats(&self) -> bool {
        match self {
            Self::Key(chord) => chord.include_repeats,
            Self::Logical(chord) => chord.include_repeats,
            Self::Character(chord) => chord.include_repeats,
            // Flutter's `LogicalKeySet::accepts` accepts key-down
            // and key-repeat events unconditionally
            // (`shortcuts.dart:334-352`).
            Self::LogicalSet(_) => true,
        }
    }

    /// Snapshot match against a physical [`ButtonInput<KeyCode>`]
    /// (the deprecated `ShortcutMap::matching_intent` path): only
    /// the physical [`Self::Key`] variant can match — a snapshot
    /// carries no logical key or produced text.
    #[must_use]
    pub fn matches_snapshot(&self, keyboard: &ButtonInput<KeyCode>) -> bool {
        match self {
            Self::Key(chord) => chord.matches(keyboard),
            Self::Logical(_) | Self::Character(_) | Self::LogicalSet(_) => false,
        }
    }

    /// Event match for hosts driving dispatch from a single
    /// [`KeyboardInput`] plus its held-modifier fold: the logical
    /// set variant reconstructs the pressed set from the modifier
    /// fold plus the event's own key (the dispatch systems pass
    /// the real folded set internally).
    #[must_use]
    pub fn matches_keyboard_input(&self, event: &KeyboardInput, modifiers: Modifiers) -> bool {
        self.matches_event_with_pressed(event, modifiers, None)
    }

    /// Full dispatch match: `pressed` is the folded logical-key
    /// set held at `event` (including the event's own key).
    #[must_use]
    pub(super) fn matches_event_with_pressed(
        &self,
        event: &KeyboardInput,
        modifiers: Modifiers,
        pressed: Option<&HashSet<Key>>,
    ) -> bool {
        match self {
            Self::Key(chord) => {
                chord.key == event.key_code
                    && chord.modifiers == modifiers
                    && (!event.repeat || chord.include_repeats)
            }
            Self::Logical(chord) => chord.matches_event(event, modifiers),
            Self::Character(chord) => chord.matches_event(event, modifiers),
            Self::LogicalSet(chord) => chord.matches_event(event, modifiers, pressed),
        }
    }
}

/// Logical-key chord: Flutter's `SingleActivator`
/// (`shortcuts.dart:433-581`) over Bevy's
/// [`KeyboardInput::logical_key`].
///
/// The trigger is a Bevy [`Key`] — `Key::Character("s".into())` for
/// layout characters (case-sensitive: `"s"` and `"S"` are different
/// logical keys, the latter normally produced with Shift held and
/// therefore also requiring the Shift modifier bit) or a named key
/// such as [`Key::Escape`]/[`Key::F5`].
///
/// Modifier matching is exact (all four flags), like Flutter's per-flag
/// booleans.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogicalKeyChord {
    /// The logical key that must be pressed.
    pub key: Key,
    /// The exact modifier set that must be held.
    pub modifiers: Modifiers,
    /// Whether OS key-repeat presses also match (Flutter default
    /// `true`).
    pub include_repeats: bool,
}

impl LogicalKeyChord {
    /// Creates a chord for `key` with no modifiers; repeats match
    /// (Flutter's `includeRepeats` default).
    #[must_use]
    pub const fn new(key: Key) -> Self {
        Self {
            key,
            modifiers: Modifiers::NONE,
            include_repeats: true,
        }
    }

    /// Sets whether OS key-repeat presses also match.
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

    /// Returns `true` when `event` pressed exactly this logical key
    /// with exactly these modifiers held.
    #[must_use]
    pub fn matches_event(&self, event: &KeyboardInput, modifiers: Modifiers) -> bool {
        event.logical_key == self.key
            && modifiers == self.modifiers
            && (!event.repeat || self.include_repeats)
    }
}

/// Produced-character chord: Flutter's `CharacterActivator`
/// (`shortcuts.dart:682-800`) over Bevy's event text.
///
/// Matches when the produced text equals [`Self::character`]
/// (case-sensitive) and the Alt/Control/Meta held state equals the
/// declared flags exactly; Shift is *not* checked, because the
/// character already encodes it (`"?"` is Shift+`/` on US layouts).
///
/// When the event carries no text (control combinations often produce
/// none), the logical [`Key::Character`] is the fallback — it is the same
/// produced character on Bevy's side.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the four bools are Flutter CharacterActivator's exact flag API (alt/control/meta/includeRepeats, shortcuts.dart:682-800)"
)]
pub struct CharacterChord {
    /// The exact produced character string to match.
    pub character: String,
    /// Whether Control must be held (exact).
    pub control: bool,
    /// Whether Alt must be held (exact).
    pub alt: bool,
    /// Whether the platform Super / Meta key must be held (exact;
    /// Flutter's `meta`).
    pub meta: bool,
    /// Whether OS key-repeat presses also match (Flutter default
    /// `true`).
    pub include_repeats: bool,
}

impl CharacterChord {
    /// Creates a chord for `character` with no Alt/Control/Meta
    /// required; repeats match (Flutter's default).
    #[must_use]
    pub fn new(character: impl Into<String>) -> Self {
        Self {
            character: character.into(),
            control: false,
            alt: false,
            meta: false,
            include_repeats: true,
        }
    }

    /// Requires Control to be held (and Alt/Meta released).
    #[must_use]
    pub const fn control(mut self) -> Self {
        self.control = true;
        self
    }

    /// Requires Alt to be held (and Control/Meta released).
    #[must_use]
    pub const fn alt(mut self) -> Self {
        self.alt = true;
        self
    }

    /// Requires the platform Super / Meta key.
    #[must_use]
    pub const fn meta(mut self) -> Self {
        self.meta = true;
        self
    }

    /// Alias for [`Self::meta`] using this crate's modifier naming.
    #[must_use]
    pub const fn super_key(self) -> Self {
        self.meta()
    }

    /// Sets whether OS key-repeat presses also match.
    #[must_use]
    pub const fn include_repeats(mut self, include: bool) -> Self {
        self.include_repeats = include;
        self
    }

    /// Returns `true` when `event` produced exactly this character
    /// with the declared Alt/Control/Meta state (Shift unchecked).
    #[must_use]
    pub fn matches_event(&self, event: &KeyboardInput, modifiers: Modifiers) -> bool {
        if event.repeat && !self.include_repeats {
            return false;
        }
        if modifiers.contains(Modifiers::CONTROL) != self.control
            || modifiers.contains(Modifiers::ALT) != self.alt
            || modifiers.contains(Modifiers::SUPER) != self.meta
        {
            return false;
        }
        event.text.as_deref().map_or_else(
            || match &event.logical_key {
                Key::Character(character) => character.as_str() == self.character,
                _ => false,
            },
            |text| text == self.character,
        )
    }
}

/// Exact logical-key set: Flutter's `LogicalKeySet`
/// (`shortcuts.dart:288-375`) over Bevy logical keys.
///
/// Fires when the event's logical key is one of the required keys
/// *and* the full pressed logical-key set equals the required set
/// (both de-duplicated; Bevy modifiers are unsided [`Key`]s, so
/// Flutter's left/right synonym collapse is already applied by the
/// input layer). Repeat events also fire, as in Flutter.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogicalKeySetChord {
    /// The exact pressed-set contents required for the match.
    pub keys: Vec<Key>,
}

impl LogicalKeySetChord {
    /// Creates a set chord over `keys` (de-duplication happens at
    /// match time; declaration order is kept for display/debug).
    #[must_use]
    pub fn new(keys: impl IntoIterator<Item = Key>) -> Self {
        Self {
            keys: keys.into_iter().collect(),
        }
    }

    /// The required keys as a set (the comparison form).
    #[must_use]
    pub fn required_set(&self) -> HashSet<Key> {
        self.keys.iter().cloned().collect()
    }

    /// Returns `true` when `event`'s key is required and the
    /// pressed set at the event equals the required set. With no
    /// folded `pressed` set supplied, the set is reconstructed
    /// from the modifier fold plus the event's own key (see
    /// [`ShortcutActivator::matches_keyboard_input`]).
    #[must_use]
    pub fn matches_event(
        &self,
        event: &KeyboardInput,
        modifiers: Modifiers,
        pressed: Option<&HashSet<Key>>,
    ) -> bool {
        let required = self.required_set();
        if required.is_empty() || !required.contains(&event.logical_key) {
            return false;
        }
        pressed.map_or_else(
            || {
                let mut reconstructed: HashSet<Key> = HashSet::new();
                reconstructed.insert(event.logical_key.clone());
                if modifiers.contains(Modifiers::CONTROL) {
                    reconstructed.insert(Key::Control);
                }
                if modifiers.contains(Modifiers::ALT) {
                    reconstructed.insert(Key::Alt);
                }
                if modifiers.contains(Modifiers::SHIFT) {
                    reconstructed.insert(Key::Shift);
                }
                if modifiers.contains(Modifiers::SUPER) {
                    reconstructed.insert(Key::Super);
                }
                reconstructed == required
            },
            |pressed| pressed == &required,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{CharacterChord, LogicalKeyChord, LogicalKeySetChord, ShortcutActivator};
    use crate::input::shortcuts::{KeyChord, Modifiers};
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::prelude::Entity;
    use std::collections::HashSet;

    fn event(
        key_code: KeyCode,
        logical_key: Key,
        text: Option<&str>,
        repeat: bool,
    ) -> KeyboardInput {
        KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: text.map(Into::into),
            repeat,
            window: Entity::PLACEHOLDER,
        }
    }

    #[test]
    fn logical_chord_matches_the_cap_label_not_the_physical_position() {
        // Flutter `SingleActivator(LogicalKeyboardKey.keyZ, control: true)`
        // on a QWERTZ layout: the physical US-Y cap produces "z".
        let undo = LogicalKeyChord::new(Key::Character("z".into())).control();
        let qwertz_event = event(KeyCode::KeyY, Key::Character("z".into()), Some("z"), false);
        assert!(
            undo.matches_event(&qwertz_event, Modifiers::CONTROL),
            "logical z with Ctrl fires on the physical Y cap"
        );
        // The physical chord for the US-Z cap does not fire there,
        // and the logical chord does not fire on a US-layout Z press
        // whose label is something else.
        let physical = KeyChord::new(KeyCode::KeyZ).control();
        assert_ne!(physical.key, qwertz_event.key_code);
        let other_label = event(KeyCode::KeyY, Key::Character("y".into()), Some("y"), false);
        assert!(!undo.matches_event(&other_label, Modifiers::CONTROL));
        // Exact modifiers: plain z and Ctrl+Shift+z both miss.
        assert!(!undo.matches_event(&qwertz_event, Modifiers::NONE));
        assert!(!undo.matches_event(&qwertz_event, Modifiers::CONTROL | Modifiers::SHIFT));
        // Repeats: logical chords follow Flutter's includeRepeats=true
        // default; opt-out restores single-fire.
        assert!(undo.include_repeats);
        let repeat_event = event(KeyCode::KeyY, Key::Character("z".into()), Some("z"), true);
        assert!(undo.matches_event(&repeat_event, Modifiers::CONTROL));
        assert!(
            !undo
                .include_repeats(false)
                .matches_event(&repeat_event, Modifiers::CONTROL)
        );
    }

    #[test]
    fn character_chord_matches_produced_text_and_ignores_shift() {
        // Flutter: CharacterActivator('?', ...) fires for the produced
        // '?' however the layout makes it (US: Shift+/), and its
        // alt/control/meta flags are exact while shift is encoded in
        // the character itself (`shortcuts.dart:682-800`).
        let question = CharacterChord::new("?");
        let us_event = event(KeyCode::Slash, Key::Character("?".into()), Some("?"), false);
        assert!(
            question.matches_event(&us_event, Modifiers::SHIFT),
            "shift-produced '?' matches without declaring shift"
        );
        assert!(!question.matches_event(&us_event, Modifiers::CONTROL));
        // Case-sensitive: '?' is not '/'.
        let slash = event(KeyCode::Slash, Key::Character("/".into()), Some("/"), false);
        assert!(!question.matches_event(&slash, Modifiers::SHIFT));
        // Control combinations often carry no text: the logical
        // character is the fallback.
        let ctrl_s = CharacterChord::new("s").control();
        let ctrl_event = event(KeyCode::KeyS, Key::Character("s".into()), None, false);
        assert!(ctrl_s.matches_event(&ctrl_event, Modifiers::CONTROL));
        assert!(!ctrl_s.matches_event(&ctrl_event, Modifiers::NONE));
        // Text wins over the logical character when both are present
        // (dead-key composition produces two characters in text).
        let dead = event(KeyCode::KeyS, Key::Character("s".into()), Some("ß"), false);
        assert!(CharacterChord::new("ß").matches_event(&dead, Modifiers::NONE));
        assert!(!CharacterChord::new("s").matches_event(&dead, Modifiers::NONE));
    }

    #[test]
    fn logical_set_requires_the_exact_pressed_set() {
        // Flutter `LogicalKeySet(control, keyS)`: exact set equality
        // over the pressed logical keys (`shortcuts.dart:334-352`).
        let chord = LogicalKeySetChord::new([Key::Control, Key::Character("s".into())]);
        let press = event(KeyCode::KeyS, Key::Character("s".into()), None, false);
        let exact: HashSet<Key> = [Key::Control, Key::Character("s".into())]
            .into_iter()
            .collect();
        assert!(chord.matches_event(&press, Modifiers::CONTROL, Some(&exact)));
        // An extra held key breaks exactness.
        let mut extra = exact.clone();
        extra.insert(Key::Shift);
        assert!(!chord.matches_event(&press, Modifiers::CONTROL | Modifiers::SHIFT, Some(&extra)));
        // Either member completes the set: pressing Control while
        // "s" is already held fires too (Flutter's triggers are the
        // whole required set, `shortcuts.dart:334-352`), but an
        // event whose key is outside the set never fires.
        let ctrl_completes = event(KeyCode::ControlLeft, Key::Control, None, false);
        assert!(chord.matches_event(&ctrl_completes, Modifiers::CONTROL, Some(&exact)));
        let outsider = event(KeyCode::KeyT, Key::Character("t".into()), None, false);
        assert!(!chord.matches_event(&outsider, Modifiers::CONTROL, Some(&exact)));
        // Reconstruction fallback: modifiers + trigger.
        assert!(chord.matches_event(&press, Modifiers::CONTROL, None));
        assert!(!chord.matches_event(&press, Modifiers::NONE, None));
        // Enum dispatch agrees, and snapshot matching never fires
        // logical activators (no logical key in a physical snapshot).
        let activator = ShortcutActivator::LogicalSet(chord);
        assert!(activator.matches_keyboard_input(&press, Modifiers::CONTROL));
        let mut keyboard = bevy::input::ButtonInput::<KeyCode>::default();
        keyboard.press(KeyCode::ControlLeft);
        keyboard.press(KeyCode::KeyS);
        assert!(!activator.matches_snapshot(&keyboard));
        assert!(
            ShortcutActivator::from(KeyChord::new(KeyCode::KeyS).control())
                .matches_snapshot(&keyboard)
        );
    }
}

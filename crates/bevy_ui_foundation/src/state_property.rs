//! Interactive widget state flags and composed state constraints.
//!
//! Backend-neutral, zero-dependency counterpart of Flutter's `WidgetState`
//! and `WidgetStatesConstraint` (`widgets/widget_state.dart:49-131,
//! 168-225`).
//!
//! Eight independent state flags form a compact [`WidgetStates`] bit set,
//! and [`WidgetStatesConstraint`] predicates combine single states with
//! logical and/or/not plus the unconditional
//! [`WidgetStatesConstraint::ANY`] (`WidgetState.any`,
//! `widget_state.dart:225`).
//!
//! Evaluating a constraint against a state set reads the one-byte flag set
//! by value and never allocates (no `HashSet<WidgetState>` per resolution as
//! in Dart).
//!
//! Design-system crates build their per-state property resolvers on top of
//! these predicates, e.g. `bevy_ui_material`'s `Md3StateResolver`
//! (`from_map` / `resolveWith` / field-slot sugar).

use core::ops::{BitAnd, BitOr, Not};

/// One interactive widget state, mirroring Flutter's `WidgetState`
/// (`widget_state.dart:168-218`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WidgetState {
    /// A pointer hovers the widget.
    Hovered,
    /// The widget owns keyboard focus.
    Focused,
    /// A pointer or key currently presses the widget.
    Pressed,
    /// The widget is being dragged (sliders, sheets, carousels).
    Dragged,
    /// The widget is in its active, checked, or toggled state.
    Selected,
    /// Content has scrolled underneath the widget's surface.
    ScrolledUnder,
    /// The widget ignores interaction and renders reduced.
    Disabled,
    /// The widget shows validation error styling.
    Error,
}

impl WidgetState {
    /// All eight states in Flutter declaration order (`hovered, focused,
    /// pressed, dragged, selected, scrolledUnder, disabled, error`).
    pub const ALL: [Self; 8] = [
        Self::Hovered,
        Self::Focused,
        Self::Pressed,
        Self::Dragged,
        Self::Selected,
        Self::ScrolledUnder,
        Self::Disabled,
        Self::Error,
    ];

    /// Returns the one-bit flag set containing only this state.
    #[must_use]
    pub const fn flag(self) -> WidgetStates {
        WidgetStates::from_state(self)
    }

    /// Returns the bit index of this state inside [`WidgetStates`].
    const fn bit(self) -> u8 {
        match self {
            Self::Hovered => 0,
            Self::Focused => 1,
            Self::Pressed => 2,
            Self::Dragged => 3,
            Self::Selected => 4,
            Self::ScrolledUnder => 5,
            Self::Disabled => 6,
            Self::Error => 7,
        }
    }
}

/// A set of active [`WidgetState`] flags stored in one byte.
///
/// Mirrors Flutter's `Set<WidgetState>`, but as a `Copy` bit set so
/// constraints and state properties resolve without allocation and fit
/// inside ECS components/resources by value.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetStates(u8);

impl WidgetStates {
    /// The empty state set (every flag cleared).
    pub const EMPTY: Self = Self(0);

    /// The set with all eight state flags active.
    pub const ALL: Self = Self(0xFF);

    /// Returns the empty state set.
    #[must_use]
    pub const fn empty() -> Self {
        Self::EMPTY
    }

    /// Returns the single-state set containing `state`.
    #[must_use]
    pub const fn from_state(state: WidgetState) -> Self {
        Self(1 << state.bit())
    }

    /// Sets `state` in this set.
    pub const fn insert(&mut self, state: WidgetState) {
        self.0 |= 1 << state.bit();
    }

    /// Returns this set with `state` inserted.
    #[must_use]
    pub const fn with(self, state: WidgetState) -> Self {
        Self(self.0 | (1 << state.bit()))
    }

    /// Returns this set with `state` removed.
    #[must_use]
    pub const fn without(self, state: WidgetState) -> Self {
        Self(self.0 & !(1 << state.bit()))
    }

    /// Returns `true` when `state` is active in this set.
    #[must_use]
    pub const fn contains(self, state: WidgetState) -> bool {
        self.0 & (1 << state.bit()) != 0
    }

    /// Returns `true` when no state is active.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns the number of active states (`0..=8`).
    #[must_use]
    pub const fn count(self) -> u32 {
        self.0.count_ones()
    }

    /// Returns the union of both state sets (logical OR per flag).
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns the intersection of both state sets (logical AND per flag).
    #[must_use]
    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// Returns the complement inside the eight widget states.
    #[must_use]
    pub const fn complement(self) -> Self {
        Self(!self.0)
    }

    /// Returns `true` when `constraint` is satisfied by this state set.
    #[must_use]
    pub fn satisfies(self, constraint: &WidgetStatesConstraint) -> bool {
        constraint.is_satisfied_by(self)
    }
}

impl From<WidgetState> for WidgetStates {
    fn from(state: WidgetState) -> Self {
        Self::from_state(state)
    }
}

impl FromIterator<WidgetState> for WidgetStates {
    fn from_iter<I: IntoIterator<Item = WidgetState>>(iter: I) -> Self {
        let mut states = Self::EMPTY;
        for state in iter {
            states.insert(state);
        }
        states
    }
}

impl BitOr for WidgetStates {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

impl BitAnd for WidgetStates {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        self.intersection(rhs)
    }
}

impl Not for WidgetStates {
    type Output = Self;

    fn not(self) -> Self::Output {
        self.complement()
    }
}

/// A predicate over a set of active widget states, mirroring Flutter's
/// `WidgetStatesConstraint` (`widget_state.dart:49-131`).
///
/// Build a single-state predicate with [`Self::state`] (or `From<WidgetState>`),
/// the unconditional predicate with [`Self::any`] / [`Self::ANY`]
/// (`WidgetState.any`), and compose them with [`Self::and`] /
/// [`Self::or`] / [`Self::negated`] or the `&`, `|`, and `!` operators
/// (for example `WidgetState::Pressed & !WidgetState::Disabled`).
///
/// [`Self::is_satisfied_by`] evaluates the tree against a [`WidgetStates`]
/// flag set without allocating.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WidgetStatesConstraint {
    /// Matches every state set (`WidgetState.any`, `widget_state.dart:225`).
    Any,
    /// Matches when the single state is active in the set.
    State(WidgetState),
    /// Matches when both operands are satisfied (`&`).
    And(Box<Self>, Box<Self>),
    /// Matches when either operand is satisfied (`|`).
    Or(Box<Self>, Box<Self>),
    /// Matches when the operand is not satisfied (`!` / Flutter's `~`).
    Not(Box<Self>),
}

impl WidgetStatesConstraint {
    /// The unconditional predicate matching every state set
    /// (`WidgetState.any`, `widget_state.dart:225`).
    pub const ANY: Self = Self::Any;

    /// Returns the unconditional predicate matching every state set.
    #[must_use]
    pub const fn any() -> Self {
        Self::Any
    }

    /// Returns a predicate matching while `state` is active.
    #[must_use]
    pub const fn state(state: WidgetState) -> Self {
        Self::State(state)
    }

    /// Returns the logical AND of both predicates.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        Self::And(Box::new(self), Box::new(other))
    }

    /// Returns the logical OR of both predicates.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        Self::Or(Box::new(self), Box::new(other))
    }

    /// Returns the logical negation of this predicate.
    ///
    /// Double negation is folded (`!!a == a`) so composed predicates keep
    /// a canonical shape. The `!` operator delegates here.
    #[must_use]
    pub fn negated(self) -> Self {
        match self {
            Self::Not(inner) => *inner,
            other => Self::Not(Box::new(other)),
        }
    }

    /// Evaluates the predicate against an active-state set.
    ///
    /// Pure value recursion over the flag byte: no allocation, no hashing,
    /// and short-circuit evaluation for `And`/`Or`.
    #[must_use]
    pub fn is_satisfied_by(&self, states: WidgetStates) -> bool {
        match self {
            Self::Any => true,
            Self::State(state) => states.contains(*state),
            Self::And(first, second) => {
                first.is_satisfied_by(states) && second.is_satisfied_by(states)
            }
            Self::Or(first, second) => {
                first.is_satisfied_by(states) || second.is_satisfied_by(states)
            }
            Self::Not(inner) => !inner.is_satisfied_by(states),
        }
    }
}

impl From<WidgetState> for WidgetStatesConstraint {
    fn from(state: WidgetState) -> Self {
        Self::State(state)
    }
}

impl BitAnd for WidgetStatesConstraint {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        self.and(rhs)
    }
}

impl BitOr for WidgetStatesConstraint {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.or(rhs)
    }
}

impl Not for WidgetStatesConstraint {
    type Output = Self;

    fn not(self) -> Self::Output {
        self.negated()
    }
}

impl BitAnd<WidgetState> for WidgetStatesConstraint {
    type Output = Self;

    fn bitand(self, rhs: WidgetState) -> Self::Output {
        self.and(Self::State(rhs))
    }
}

impl BitOr<WidgetState> for WidgetStatesConstraint {
    type Output = Self;

    fn bitor(self, rhs: WidgetState) -> Self::Output {
        self.or(Self::State(rhs))
    }
}

impl BitAnd<Self> for WidgetState {
    type Output = WidgetStatesConstraint;

    fn bitand(self, rhs: Self) -> Self::Output {
        WidgetStatesConstraint::State(self).and(WidgetStatesConstraint::State(rhs))
    }
}

impl BitOr<Self> for WidgetState {
    type Output = WidgetStatesConstraint;

    fn bitor(self, rhs: Self) -> Self::Output {
        WidgetStatesConstraint::State(self).or(WidgetStatesConstraint::State(rhs))
    }
}

impl BitAnd<WidgetStatesConstraint> for WidgetState {
    type Output = WidgetStatesConstraint;

    fn bitand(self, rhs: WidgetStatesConstraint) -> Self::Output {
        WidgetStatesConstraint::State(self).and(rhs)
    }
}

impl BitOr<WidgetStatesConstraint> for WidgetState {
    type Output = WidgetStatesConstraint;

    fn bitor(self, rhs: WidgetStatesConstraint) -> Self::Output {
        WidgetStatesConstraint::State(self).or(rhs)
    }
}

impl Not for WidgetState {
    type Output = WidgetStatesConstraint;

    fn not(self) -> Self::Output {
        WidgetStatesConstraint::State(self).negated()
    }
}

#[cfg(test)]
mod tests {
    use super::{WidgetState, WidgetStates, WidgetStatesConstraint};

    #[test]
    fn all_eight_states_map_to_distinct_flags() {
        let mut seen = WidgetStates::EMPTY;
        for state in WidgetState::ALL {
            let flag = state.flag();
            assert_eq!(flag.count(), 1, "{state:?} must be one bit");
            assert!(flag.contains(state));
            assert!((seen & flag).is_empty(), "{state:?} reused an existing bit");
            seen.insert(state);
        }
        assert_eq!(seen.count(), 8);
        assert_eq!(seen, WidgetStates::ALL);
        assert_eq!(seen.complement(), WidgetStates::EMPTY);
        assert_eq!(!WidgetStates::EMPTY, WidgetStates::ALL);
    }

    #[test]
    fn states_set_supports_builder_ops_and_iteration() {
        let states = WidgetStates::from_iter([WidgetState::Hovered, WidgetState::Focused]);
        assert!(states.contains(WidgetState::Hovered));
        assert!(states.contains(WidgetState::Focused));
        assert!(!states.contains(WidgetState::Pressed));
        assert_eq!(states.count(), 2);
        assert_eq!(
            states.with(WidgetState::Pressed),
            WidgetStates::from_state(WidgetState::Hovered)
                | WidgetStates::from_state(WidgetState::Focused)
                | WidgetStates::from_state(WidgetState::Pressed)
        );
        assert_eq!(
            states.without(WidgetState::Hovered),
            WidgetStates::from_state(WidgetState::Focused)
        );
        assert_eq!(
            (WidgetStates::ALL & states).count(),
            2,
            "intersection keeps only active flags"
        );
        assert_eq!(
            ((!states) & states).count(),
            0,
            "complement is disjoint from the original"
        );
        assert!(
            WidgetStates::from_state(WidgetState::ScrolledUnder)
                .contains(WidgetState::ScrolledUnder)
        );
    }

    #[test]
    fn composed_constraints_match_flutter_boolean_semantics() {
        // Flutter `WidgetStatesConstraint` (`widget_state.dart:49-55,89-131`):
        // `&` is logical and, `|` logical or, `~`/`!` logical not, and
        // `WidgetState.any` matches every set (`widget_state.dart:225`).
        let pressed_only = WidgetStates::from_state(WidgetState::Pressed);
        let pressed_disabled = pressed_only.with(WidgetState::Disabled);
        let hovered = WidgetStates::from_state(WidgetState::Hovered);
        let empty = WidgetStates::EMPTY;

        let pressed_not_disabled = WidgetState::Pressed & !WidgetState::Disabled;
        assert!(pressed_not_disabled.is_satisfied_by(pressed_only));
        assert!(!pressed_not_disabled.is_satisfied_by(pressed_disabled));
        assert!(!pressed_not_disabled.is_satisfied_by(empty));

        let hovered_or_focused = WidgetState::Hovered | WidgetState::Focused;
        assert!(hovered_or_focused.is_satisfied_by(hovered));
        assert!(hovered_or_focused.is_satisfied_by(WidgetStates::from_state(WidgetState::Focused)));
        assert!(!hovered_or_focused.is_satisfied_by(pressed_only));

        let not_hovered = !WidgetStatesConstraint::state(WidgetState::Hovered);
        assert!(not_hovered.is_satisfied_by(pressed_only));
        assert!(!not_hovered.is_satisfied_by(hovered));
        assert_eq!(
            !not_hovered,
            WidgetStatesConstraint::state(WidgetState::Hovered)
        );

        // De Morgan: `!(pressed | disabled) == !pressed & !disabled`
        // (compared by semantics; the tree keeps its canonical shape).
        let lhs = !(WidgetState::Pressed | WidgetState::Disabled);
        let rhs = !WidgetStatesConstraint::from(WidgetState::Pressed)
            & !WidgetStatesConstraint::from(WidgetState::Disabled);
        for states in [
            empty,
            pressed_only,
            pressed_disabled,
            hovered.with(WidgetState::Disabled),
        ] {
            assert_eq!(
                lhs.is_satisfied_by(states),
                rhs.is_satisfied_by(states),
                "De Morgan mismatch for {states:?}"
            );
            assert!(
                WidgetStatesConstraint::ANY.is_satisfied_by(states)
                    && WidgetStatesConstraint::any().is_satisfied_by(states)
                    && states.satisfies(&WidgetStatesConstraint::ANY),
                "any matches every set"
            );
        }

        // `scrolled_under` composes like every other flag.
        let scrolled_under = WidgetState::ScrolledUnder;
        let under_and_not_disabled = scrolled_under & !WidgetState::Disabled;
        assert!(under_and_not_disabled.is_satisfied_by(scrolled_under.flag()));
        assert!(!under_and_not_disabled.is_satisfied_by(
            WidgetStates::from_state(WidgetState::ScrolledUnder).with(WidgetState::Disabled)
        ));
    }
}

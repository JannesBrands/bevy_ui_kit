//! Constraint, map, and closure based per-state value resolver (MAT-06).
//!
//! Counterpart of Flutter's `WidgetStateProperty<T>`
//! (`widgets/widget_state.dart:231-233, 821-858`):
//!
//! * [`Md3StateResolver::Fields`] wraps the field-slot
//!   [`Md3StateProperty`] builder sugar in its fixed priority order.
//! * [`Md3StateResolver::from_map`] resolves through ordered
//!   [`WidgetStatesConstraint`] rules (`WidgetStateProperty.fromMap`,
//!   first satisfied rule wins; finish with
//!   [`WidgetStatesConstraint::any`]).
//! * [`Md3StateResolver::resolve_with`] stores an arbitrary closure
//!   (`WidgetStateProperty.resolveWith`) in an `Arc` so the resolver is
//!   `Send + Sync` and ECS-storable; resolving performs no allocation in
//!   the resolver itself and reads the interaction flags by value.
//!
//! The resolver is generic over the value (`SemanticToken`, `Color`,
//! `f32`, [`MouseCursor`](bevy_ui_foundation::MouseCursor), …), so arbitrary
//! `Color` values and portable `MouseCursor` values resolve through the same
//! path as the Material semantic-token slots.

use std::fmt;
use std::sync::Arc;

use bevy_ui_foundation::WidgetStatesConstraint;

use crate::core::interaction::Md3InteractionState;

use super::state_property::Md3StateProperty;

/// Per-state value resolver with field, ordered-rule, and closure variants.
///
/// Cloning is cheap (`Md3StateProperty` is `Copy` when `T: Copy`,
/// `Vec`/`Arc` otherwise). `T: Send + Sync + 'static` makes the whole
/// resolver usable inside ECS components and resources.
#[derive(Clone)]
pub enum Md3StateResolver<T> {
    /// Existing field-slot property builder sugar
    /// ([`Md3StateProperty::resolve`] order: `disabled > error > selected >
    /// pressed > dragged > hovered > focused > scrolled_under > default`).
    Fields(Md3StateProperty<T>),
    /// Ordered constraint rules (`WidgetStateProperty.fromMap`): the first
    /// rule whose [`WidgetStatesConstraint`] is satisfied wins; an empty
    /// list resolves to `None`, and [`WidgetStatesConstraint::any`] as the
    /// last rule supplies the fallback.
    Rules(Vec<(WidgetStatesConstraint, T)>),
    /// Arbitrary closure (`WidgetStateProperty.resolveWith`), stored behind
    /// an `Arc` so the resolver stays cloneable and usable as ECS component
    /// or resource state. Resolution allocates nothing.
    ResolveWith(Arc<dyn Fn(Md3InteractionState) -> Option<T> + Send + Sync>),
}

impl<T> Md3StateResolver<T> {
    /// Wraps a field-slot property as a resolver.
    #[must_use]
    pub const fn fields(property: Md3StateProperty<T>) -> Self {
        Self::Fields(property)
    }

    /// Creates a resolver from ordered constraint rules
    /// (`WidgetStateProperty.fromMap`): the first satisfied rule wins.
    ///
    /// Provide [`WidgetStatesConstraint::any`] as the final key to cover
    /// every state set; without it an unmatched state resolves to `None`.
    #[must_use]
    pub fn from_map<I>(rules: I) -> Self
    where
        I: IntoIterator<Item = (WidgetStatesConstraint, T)>,
    {
        Self::Rules(rules.into_iter().collect())
    }

    /// Creates a constant resolver resolving to `value` in every state
    /// (`WidgetStatePropertyAll`).
    #[must_use]
    pub const fn all(value: T) -> Self {
        Self::Fields(Md3StateProperty::constant(value))
    }

    /// Creates a closure resolver (`WidgetStateProperty.resolveWith`).
    ///
    /// The callback receives the full [`Md3InteractionState`] by value
    /// (a compact `Copy` flag struct, no state-set allocation) and returns
    /// `None` to defer to a lower layer. The closure must be `Send + Sync`
    /// so the resolver fits ECS components and resources.
    #[must_use]
    pub fn resolve_with<F>(resolve: F) -> Self
    where
        F: Fn(Md3InteractionState) -> Option<T> + Send + Sync + 'static,
    {
        Self::ResolveWith(Arc::new(resolve))
    }

    /// Returns `true` when this resolver uses a closure callback.
    #[must_use]
    pub const fn is_resolve_with(&self) -> bool {
        matches!(self, Self::ResolveWith(_))
    }
}

impl<T: Clone> Md3StateResolver<T> {
    /// Resolves the value for `state`, allocating nothing in the resolver
    /// itself: `Copy` values such as `Color`, `SemanticToken`, `f32`, and
    /// `MouseCursor` are copied.
    #[must_use]
    pub fn resolve(&self, state: Md3InteractionState) -> Option<T> {
        match self {
            Self::Fields(property) => property.resolve(state).cloned(),
            Self::Rules(rules) => {
                let states = state.widget_states();
                rules
                    .iter()
                    .find(|(constraint, _)| constraint.is_satisfied_by(states))
                    .map(|(_, value)| value.clone())
            }
            Self::ResolveWith(resolve) => resolve(state),
        }
    }
}

impl<T: fmt::Debug> fmt::Debug for Md3StateResolver<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fields(property) => f.debug_tuple("Fields").field(property).finish(),
            Self::Rules(rules) => f.debug_tuple("Rules").field(rules).finish(),
            Self::ResolveWith(_) => f.write_str("ResolveWith(..)"),
        }
    }
}

impl<T: PartialEq> PartialEq for Md3StateResolver<T> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Fields(a), Self::Fields(b)) => a == b,
            (Self::Rules(a), Self::Rules(b)) => a == b,
            (Self::ResolveWith(a), Self::ResolveWith(b)) => Arc::ptr_eq(a, b),
            (Self::Fields(_) | Self::Rules(_) | Self::ResolveWith(_), _) => false,
        }
    }
}

impl<T: Eq> Eq for Md3StateResolver<T> {}

impl<T> From<Md3StateProperty<T>> for Md3StateResolver<T> {
    fn from(property: Md3StateProperty<T>) -> Self {
        Self::Fields(property)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use bevy::color::Color;
    use bevy::window::SystemCursorIcon;
    use bevy_ui_foundation::{MouseCursor, WidgetState, WidgetStatesConstraint};

    use super::Md3StateResolver;
    use crate::core::interaction::{Md3InteractionState, Md3MouseCursor};
    use crate::foundations::state_property::Md3StateProperty;

    fn with_flags(flags: &[(WidgetState, bool)]) -> Md3InteractionState {
        let mut state = Md3InteractionState::new();
        for (flag, value) in flags {
            match flag {
                WidgetState::Hovered => state.hovered = *value,
                WidgetState::Focused => state.focused = *value,
                WidgetState::Pressed => state.pressed = *value,
                WidgetState::Dragged => state.dragged = *value,
                WidgetState::Selected => state.selected = *value,
                WidgetState::ScrolledUnder => state.scrolled_under = *value,
                WidgetState::Disabled => state.disabled = *value,
                WidgetState::Error => state.error = *value,
            }
        }
        state
    }

    #[test]
    fn from_map_resolves_first_satisfied_constraint_in_custom_order() {
        let red = Color::srgb(0.9, 0.1, 0.1);
        let green = Color::srgb(0.1, 0.9, 0.1);
        let blue = Color::srgb(0.1, 0.1, 0.9);
        let property = Md3StateResolver::from_map([
            (WidgetState::Pressed & !WidgetState::Disabled, red),
            (WidgetState::Pressed.into(), green),
            (WidgetStatesConstraint::any(), blue),
        ]);

        let pressed = with_flags(&[(WidgetState::Pressed, true)]);
        let disabled_pressed =
            with_flags(&[(WidgetState::Pressed, true), (WidgetState::Disabled, true)]);
        let resting = Md3InteractionState::new();

        assert_eq!(
            property.resolve(pressed),
            Some(red),
            "pressed & ~disabled is the first satisfied rule"
        );
        assert_eq!(
            property.resolve(disabled_pressed),
            Some(green),
            "disabled fails the first rule, the pressed rule matches next"
        );
        assert_eq!(
            property.resolve(resting),
            Some(blue),
            "any catches every unmatched state (widget_state.dart:225)"
        );

        // Order is the author's: putting `any` first shadows later rules.
        let any_first = Md3StateResolver::from_map([
            (WidgetStatesConstraint::ANY, blue),
            (WidgetState::Pressed.into(), red),
        ]);
        assert_eq!(
            any_first.resolve(pressed),
            Some(blue),
            "first match wins, custom order is not priority-sorted"
        );

        // No matching rule (and no `any`) defers with `None`.
        let unmatched = Md3StateResolver::<Color>::from_map([(
            WidgetState::Hovered | WidgetState::Focused,
            red,
        )]);
        assert_eq!(unmatched.resolve(pressed), None);
        assert_eq!(
            Md3StateResolver::<Color>::from_map([]).resolve(resting),
            None
        );
    }

    #[test]
    fn field_property_rules_are_sugar_over_constraints() {
        let property = Md3StateProperty::constant(Color::srgb(0.2, 0.2, 0.2))
            .with_focused(Color::srgb(0.3, 0.3, 0.3))
            .with_hovered(Color::srgb(0.4, 0.4, 0.4))
            .with_dragged(Color::srgb(0.5, 0.5, 0.5))
            .with_pressed(Color::srgb(0.6, 0.6, 0.6))
            .with_selected(Color::srgb(0.7, 0.7, 0.7))
            .with_error(Color::srgb(0.8, 0.8, 0.8))
            .with_scrolled_under(Color::srgb(0.9, 0.9, 0.9))
            .with_disabled(Color::srgb(1.0, 1.0, 1.0));
        let resolver = Md3StateResolver::from(property);
        let rules_resolver = Md3StateResolver::from_map(property.to_rules());

        for bits in 0_u32..256 {
            let state = with_flags(&[
                (WidgetState::Hovered, bits & 0b0000_0001 != 0),
                (WidgetState::Focused, bits & 0b0000_0010 != 0),
                (WidgetState::Pressed, bits & 0b0000_0100 != 0),
                (WidgetState::Dragged, bits & 0b0000_1000 != 0),
                (WidgetState::Selected, bits & 0b0001_0000 != 0),
                (WidgetState::ScrolledUnder, bits & 0b0010_0000 != 0),
                (WidgetState::Disabled, bits & 0b0100_0000 != 0),
                (WidgetState::Error, bits & 0b1000_0000 != 0),
            ]);
            let expected = property.resolve(state).copied();
            assert_eq!(
                resolver.resolve(state),
                expected,
                "fields resolver differs for {bits:08b}"
            );
            assert_eq!(
                rules_resolver.resolve(state),
                expected,
                "to_rules sugar differs for {bits:08b}"
            );
            assert_eq!(
                state
                    .widget_states()
                    .satisfies(&WidgetStatesConstraint::state(WidgetState::ScrolledUnder)),
                state.scrolled_under,
                "widget_states flag mapping disagrees for {bits:08b}"
            );
        }
    }

    #[test]
    fn resolve_with_closure_is_ecs_ready_and_clone_shares_the_callback() {
        fn assert_send_sync<T: Send + Sync + 'static>() {}
        assert_send_sync::<Md3StateResolver<Color>>();

        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let resolver = Md3StateResolver::resolve_with(move |state| {
            counter.fetch_add(1, Ordering::Relaxed);
            if state.pressed && !state.disabled && state.scrolled_under {
                Some(Color::srgb(1.0, 0.5, 0.25))
            } else {
                None
            }
        });
        assert!(resolver.is_resolve_with());

        let matching = with_flags(&[
            (WidgetState::Pressed, true),
            (WidgetState::ScrolledUnder, true),
        ]);
        let disabled_matching = with_flags(&[
            (WidgetState::Pressed, true),
            (WidgetState::ScrolledUnder, true),
            (WidgetState::Disabled, true),
        ]);
        assert_eq!(
            resolver.resolve(matching),
            Some(Color::srgb(1.0, 0.5, 0.25))
        );
        assert_eq!(resolver.resolve(disabled_matching), None);
        assert_eq!(calls.load(Ordering::Relaxed), 2);

        // Clones share the same `Arc` callback; an independently created
        // closure is a distinct resolver value.
        let clone = resolver.clone();
        assert_eq!(resolver, clone);
        assert_eq!(clone.resolve(matching), Some(Color::srgb(1.0, 0.5, 0.25)));
        assert_eq!(calls.load(Ordering::Relaxed), 3);
        let other = Md3StateResolver::<Color>::resolve_with(|_| None);
        assert_ne!(resolver, other);
        assert_eq!(
            Md3StateResolver::all(Color::WHITE).resolve(matching),
            Some(Color::WHITE)
        );
    }

    #[test]
    fn arbitrary_color_and_mouse_cursor_values_resolve_per_state() {
        // Arbitrary literal `Color` state properties (Flutter
        // `WidgetStateColor` / `WidgetStateProperty<Color?>`).
        let literal = Color::srgba(0.125, 0.25, 0.5, 0.75);
        let color_property = Md3StateProperty::constant(Color::BLACK)
            .with_hovered(literal)
            .with_disabled(Color::srgb(0.5, 0.5, 0.5));
        let hovered = with_flags(&[(WidgetState::Hovered, true)]);
        let disabled = with_flags(&[(WidgetState::Disabled, true)]);
        assert_eq!(color_property.resolve(hovered), Some(&literal));
        assert_eq!(
            color_property.resolve(disabled),
            Some(&Color::srgb(0.5, 0.5, 0.5))
        );

        // `Md3MouseCursor` models Flutter's `WidgetStateMouseCursor`
        // (`widget_state.dart:375-386`): pointer while enabled, basic arrow
        // while disabled (`WidgetStateMouseCursor.clickable`).
        let clickable = Md3MouseCursor::clickable();
        let resting = Md3InteractionState::new();
        assert_eq!(
            clickable.resolve(resting),
            Some(MouseCursor::System(SystemCursorIcon::Pointer))
        );
        assert_eq!(
            clickable.resolve(disabled),
            Some(MouseCursor::System(SystemCursorIcon::Default))
        );

        let forbidden = MouseCursor::System(SystemCursorIcon::NotAllowed);
        let custom = Md3MouseCursor::new(Md3StateResolver::from_map([
            (WidgetState::Disabled & WidgetState::Hovered, forbidden),
            (WidgetStatesConstraint::any(), MouseCursor::click()),
        ]));
        let disabled_hovered =
            with_flags(&[(WidgetState::Disabled, true), (WidgetState::Hovered, true)]);
        assert_eq!(custom.resolve(disabled_hovered), Some(forbidden));
        assert_eq!(custom.resolve(resting), Some(MouseCursor::click()));
        assert_eq!(
            Md3MouseCursor::textable().resolve(disabled),
            Some(MouseCursor::System(SystemCursorIcon::Default))
        );
        assert_eq!(
            Md3MouseCursor::textable().resolve(resting),
            Some(MouseCursor::System(SystemCursorIcon::Text))
        );
    }
}

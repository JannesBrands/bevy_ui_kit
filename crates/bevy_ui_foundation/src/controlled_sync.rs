//! Shared core of the controlled-native widget bridges.
//!
//! Design-system bridges (sliders, checkboxes, radios, tab bars, …) keep
//! their own widget state next to a native `bevy_ui_widgets` component.
//! The two copies must agree without feeding back on themselves.
//!
//! The established pattern: each side may propose a new value. The design
//! system writes its own state, and the host writes the native component.
//! A sync step then copies the winning proposal exactly once to the
//! other side.
//!
//! [`ControlledSync`] is the shared "last agreed value" marker and
//! [`reconcile`] the shared three-way decision. Bridges add their
//! observers, painting, and events around it.
//!
//! # Caller responsibilities
//!
//! - **Presence gate.** The caller owns whether the native path is active:
//!   when the native component is present, pass `Some(&native_value)`; when
//!   it is absent (legacy/pure-state usage), pass `None`, and [`reconcile`]
//!   falls back to the own value without needing a native side.
//! - **Do not register Bevy's `*_self_update` systems** for bridged widgets.
//!   They would overwrite the native proposal from the widget's own state
//!   before the bridge's write-back runs, discarding the host's edit. The
//!   bridge's observer/write-back is the only writer.
//! - **Spawn convention.** Initialize the bridge's own state from the native
//!   value and construct the marker with [`ControlledSync::adopted`] at
//!   spawn (or call [`ControlledSync::adopt`] with it), so the marker starts
//!   at the agreed value. With no marker yet, the first native value counts
//!   as a native change (first adoption) — after the spawn convention that
//!   only fires on a genuine external set.
//! - **Both sides moved in one polling interval.** The native side leads
//!   (see [`reconcile`]). When both sides moved to the *same* value the
//!   outcome is [`ControlledOutcome::Unchanged`] with the consensus
//!   advanced, so callers emit change events only on the `Native`/`Own`
//!   outcomes without comparing values themselves.
//!
//!   This is a deliberate simplification (WP-17/REA-01): proposal
//!   counters that could break the tie by frequency were removed. No
//!   production bridge ever recorded proposals, and the counter
//!   comparison always fell back to native anyway.
//!
//!   In `ECS` the observer order plus the 1-frame polling interval
//!   already make "native leads on conflict" deterministic.

use bevy::ecs::component::Component;

/// Marker of a controlled-native bridge: the last value both sides agreed on.
#[derive(Component, Debug, Clone, PartialEq, Eq, Default)]
pub struct ControlledSync<V> {
    /// Last agreed value; `None` until the first agreement.
    last: Option<V>,
}

impl<V> ControlledSync<V> {
    /// Creates a marker with no agreed value yet.
    #[must_use]
    pub const fn new() -> Self {
        Self { last: None }
    }

    /// Creates a marker already adopted with `value` as the agreed value.
    ///
    /// This is the spawn-time constructor form of [`Self::adopt`]: bridge
    /// spawn helpers build their marker through it so adoption cannot be
    /// forgotten (WP-17/REA-01).
    #[must_use]
    pub const fn adopted(value: V) -> Self {
        Self { last: Some(value) }
    }

    /// Returns the last agreed value, if any.
    #[must_use]
    pub const fn last_agreed(&self) -> Option<&V> {
        self.last.as_ref()
    }

    /// Records `value` as the agreed value (for example at spawn, from the
    /// native value the widget was built with).
    pub fn adopt(&mut self, value: V) {
        self.last = Some(value);
    }

    /// Forgets the agreed value; the next [`reconcile`] starts fresh.
    pub fn reset(&mut self) {
        self.last = None;
    }
}

/// Outcome of one [`reconcile`] step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlledOutcome<V> {
    /// The native value moved since the last agreement and leads; write it
    /// into the own state.
    Native(V),
    /// The own value moved since the last agreement and leads; write it into
    /// the native component.
    Own(V),
    /// No new agreement needed: both sides equal the consensus, both sides
    /// moved to the same value (consensus advanced to it), or the native
    /// side is absent and the own value is the consensus.
    Unchanged(V),
}

impl<V> ControlledOutcome<V> {
    /// Returns the winning value.
    #[must_use]
    pub const fn value(&self) -> &V {
        match self {
            Self::Native(value) | Self::Own(value) | Self::Unchanged(value) => value,
        }
    }

    /// Whether the native side led this step.
    #[must_use]
    pub const fn is_native(&self) -> bool {
        matches!(self, Self::Native(_))
    }

    /// Whether the own side led this step.
    #[must_use]
    pub const fn is_own(&self) -> bool {
        matches!(self, Self::Own(_))
    }

    /// Whether no side led this step.
    #[must_use]
    pub const fn is_unchanged(&self) -> bool {
        matches!(self, Self::Unchanged(_))
    }
}

/// Reconciles the native and own values of one bridged widget against the
/// last agreed value in `sync`, advancing the marker to the winner.
///
/// Decision, in order:
///
/// 1. Both sides moved since the agreement (and disagree with it): the
///    native side leads, [`ControlledOutcome::Native`], marker := native.
///    The native component is the widget truth while the bridge (and
///    its plugin presence) is active.
///
///    If both sides instead moved to the *same* value, they agree by
///    construction. The outcome is
///    [`ControlledOutcome::Unchanged`] with marker := that value, so
///    callers need not compare values before deciding to emit an event.
///
///    This follows WP-17/REA-01. Flutter has no tie-break either: the
///    last writer in its observer order wins, and equal writes are
///    indistinguishable.
/// 2. Only the native side moved (present and differing from the last
///    agreement, which includes no agreement yet — first adoption): the
///    native side leads, [`ControlledOutcome::Native`], marker := native.
/// 3. Only the own side moved: the own side leads,
///    [`ControlledOutcome::Own`], marker := own. This branch also covers
///    `native == None`, so the legacy fallback records the own value as the
///    consensus without a native side.
/// 4. Otherwise both sides equal the consensus:
///    [`ControlledOutcome::Unchanged`], marker unchanged.
#[must_use]
pub fn reconcile<V: Clone + PartialEq>(
    native: Option<&V>,
    own: &V,
    sync: &mut ControlledSync<V>,
) -> ControlledOutcome<V> {
    let last = sync.last_agreed().cloned();
    let native_moved = native.is_some_and(|value| last.as_ref() != Some(value));
    let own_moved = last.as_ref() != Some(own);

    if native_moved && own_moved && native == Some(own) {
        // Both sides moved to the same value: agreement without a leader.
        sync.adopt(own.clone());
        return ControlledOutcome::Unchanged(own.clone());
    }
    // Both-moved (disagreeing) and native-only both fall through to the
    // native-leads policy; `native_moved` implies a native value is present.
    if native_moved && let Some(native_value) = native {
        sync.adopt(native_value.clone());
        return ControlledOutcome::Native(native_value.clone());
    }
    if own_moved {
        sync.adopt(own.clone());
        return ControlledOutcome::Own(own.clone());
    }
    ControlledOutcome::Unchanged(own.clone())
}

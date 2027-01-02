//! Backend-neutral interaction state, touch gesture tracking, and IME state.

#![allow(
    deprecated,
    reason = "this module defines the deprecated Md3ImeState host shim itself (found-text-input WP-5/T17)"
)]

use bevy::ecs::observer::On;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query};
use bevy::picking::events::{PointerMove, PointerPress};
use bevy::prelude::{Component, Entity, EntityEvent, Vec2};
use bevy::window::SystemCursorIcon;
use bevy_ui_foundation::{
    MouseCursor, PointerSpace, WidgetState, WidgetStates, WidgetStatesConstraint,
};

use crate::foundations::state_layer::{
    DISABLED_CONTAINER_OPACITY, DISABLED_CONTENT_OPACITY, StateLayerTokens,
};
use crate::foundations::state_property::Md3StateProperty;
use crate::foundations::state_resolver::Md3StateResolver;

/// A drag along the control's own axis holds the pressed reaction.
///
/// Flutter's drag recognizer then takes the reaction over from the tap it
/// rejects (`material/switch.dart`, `_handleDragStart`), so the pressed
/// look outlives the tap slop.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Md3ReactionHeldByDrag;

/// Generic clickable-cursor marker for custom hosts and non-widget
/// surfaces.
///
/// Attach it to any entity that should follow Flutter's adaptive
/// clickable cursor contract (`WidgetStateMouseCursor.adaptiveClickable`,
/// `widget_state.dart:430-440`): `SystemMouseCursors.click` on the web
/// while enabled, `SystemMouseCursors.basic` on non-web platforms and
/// while disabled. The `bevy_ui` backend's cursor resolution honours it
/// alongside the built-in widget markers; they remain authoritative for
/// the widget entities that already carry them, so hosts should attach
/// this to custom clickable surfaces instead of inventing new markers.
/// Use an explicit [`Md3MouseCursor`] when a concrete platform cursor is
/// required on every platform.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3PointerCursor;

/// Per-widget interactive cursor override.
///
/// Mirrors Flutter's `WidgetStateMouseCursor` /
/// `WidgetStateProperty<MouseCursor?>` (`widget_state.dart:375-386`;
/// e.g. `ButtonStyle.mouseCursor`, `CheckboxThemeData.mouseCursor`).
///
/// Attach it to a widget root to resolve the cursor per
/// [`Md3InteractionState`] (field slots, ordered constraint rules, or a
/// `resolve_with` closure). The `bevy_ui` backend evaluates it before its
/// marker-derived cursor (pointer/text/scrollbar) and publishes the chosen
/// [`SystemCursorIcon`] through the canonical cursor owner: an
/// [`EntityCursor`](bevy::picking::cursor::EntityCursor) stamp while Bevy's
/// `CursorIconPlugin` is active, otherwise the window's
/// [`CursorIcon`](bevy::window::CursorIcon).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3MouseCursor {
    resolver: Md3StateResolver<MouseCursor>,
}

impl Md3MouseCursor {
    /// Wraps a field property or resolver as a cursor component.
    #[must_use]
    pub fn new(resolver: impl Into<Md3StateResolver<MouseCursor>>) -> Self {
        Self {
            resolver: resolver.into(),
        }
    }

    /// Creates a field-slot cursor property component
    /// (`Md3StateProperty<MouseCursor>` builder API).
    #[must_use]
    pub const fn from_property(property: Md3StateProperty<MouseCursor>) -> Self {
        Self {
            resolver: Md3StateResolver::Fields(property),
        }
    }

    /// Clickable default (`WidgetStateMouseCursor.clickable`,
    /// `widget_state.dart:413-421`): the pointer hand while enabled and the
    /// platform default arrow while disabled.
    #[must_use]
    pub fn clickable() -> Self {
        Self::new(Md3StateResolver::from_map([
            (
                WidgetStatesConstraint::from(WidgetState::Disabled),
                MouseCursor::System(SystemCursorIcon::Default),
            ),
            (WidgetStatesConstraint::any(), MouseCursor::click()),
        ]))
    }

    /// Platform-adaptive clickable default
    /// (`WidgetStateMouseCursor.adaptiveClickable`,
    /// `widget_state.dart:430-440`): the pointer hand on the web while
    /// enabled, and the platform default arrow on non-web platforms or
    /// while disabled. This is the M3 default of common buttons, icon
    /// buttons, and FABs.
    #[must_use]
    pub fn adaptive_clickable() -> Self {
        let enabled = if cfg!(target_arch = "wasm32") {
            MouseCursor::click()
        } else {
            MouseCursor::System(SystemCursorIcon::Default)
        };
        Self::new(Md3StateResolver::from_map([
            (
                WidgetStatesConstraint::from(WidgetState::Disabled),
                MouseCursor::System(SystemCursorIcon::Default),
            ),
            (WidgetStatesConstraint::any(), enabled),
        ]))
    }

    /// Text default (`WidgetStateMouseCursor.textable`,
    /// `widget_state.dart:436-449`): the I-beam while enabled and the
    /// platform default arrow while disabled.
    #[must_use]
    pub fn textable() -> Self {
        Self::new(Md3StateResolver::from_map([
            (
                WidgetStatesConstraint::from(WidgetState::Disabled),
                MouseCursor::System(SystemCursorIcon::Default),
            ),
            (
                WidgetStatesConstraint::any(),
                MouseCursor::System(SystemCursorIcon::Text),
            ),
        ]))
    }

    /// Resolves the cursor request for `state`.
    ///
    /// `None` defers to the backend's marker-derived cursor;
    /// [`MouseCursor::Defer`] defers to the parent cursor scope.
    #[must_use]
    pub fn resolve(&self, state: Md3InteractionState) -> Option<MouseCursor> {
        self.resolver.resolve(state)
    }

    /// Borrows the underlying state resolver.
    #[must_use]
    pub const fn resolver(&self) -> &Md3StateResolver<MouseCursor> {
        &self.resolver
    }
}

impl From<Md3StateProperty<MouseCursor>> for Md3MouseCursor {
    fn from(property: Md3StateProperty<MouseCursor>) -> Self {
        Self::from_property(property)
    }
}

impl From<Md3StateResolver<MouseCursor>> for Md3MouseCursor {
    fn from(resolver: Md3StateResolver<MouseCursor>) -> Self {
        Self::new(resolver)
    }
}

/// Marker for Flutter's `WidgetState.scrolledUnder`
/// (`widget_state.dart:201-205`): the surface's content has scrolled
/// underneath it, as for an app bar over a sliver list.
///
/// Consumers that own such a surface (app bars, sliver headers, sheets)
/// insert this marker while scrolled under and remove it when the
/// content returns to the top. [`sync_md3_scrolled_under_system`] mirrors
/// the marker's presence into [`Md3InteractionState::scrolled_under`], so
/// [`Md3StateProperty::with_scrolled_under`] slots and
/// [`Md3StateResolver`] constraints (`WidgetState::ScrolledUnder`) resolve
/// it like every other widget state. The marker remains the authoritative
/// surface signal (the flag is the aggregated resolver view, not a second
/// source of truth).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3ScrolledUnder;

/// Mirrors the [`Md3ScrolledUnder`] marker into
/// [`Md3InteractionState::scrolled_under`].
///
/// Runs in the `Update` core chain: every entity carrying an
/// [`Md3InteractionState`] copies the marker's presence into the flag
/// (adding the marker also creates a default state when the entity has
/// none), writing only when the flag differs so idle frames stay
/// change-detection clean. A marker removed from the entity clears the
/// flag on the next pass, matching the surface consumer contract.
pub fn sync_md3_scrolled_under_system(
    mut commands: Commands,
    mut states: Query<(&mut Md3InteractionState, Option<&Md3ScrolledUnder>)>,
    markers: Query<Entity, (With<Md3ScrolledUnder>, Without<Md3InteractionState>)>,
) {
    for (mut state, marker) in &mut states {
        let scrolled_under = marker.is_some();
        if state.scrolled_under != scrolled_under {
            state.scrolled_under = scrolled_under;
        }
    }
    for entity in &markers {
        commands
            .entity(entity)
            .entry::<Md3InteractionState>()
            .or_default()
            .and_modify(|mut state| {
                if !state.scrolled_under {
                    state.scrolled_under = true;
                }
            });
    }
}

/// Framework-agnostic interaction flags for a single MD3 widget.
///
/// Backend adapters (`bevy_ui`, host apps) update these flags;
/// core systems resolve state-layer opacity, ripples, focus rings, and error
/// styling from them. All flags may be set at once, but
/// [`Self::state_layer_alpha`] applies Material's fixed priority order.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity state; flags mirror independent Flutter properties"
)]
pub struct Md3InteractionState {
    /// The widget blocks activation and renders with reduced opacity.
    pub disabled: bool,
    /// A pointer hovers the widget.
    pub hovered: bool,
    /// The widget owns keyboard focus.
    pub focused: bool,
    /// A pointer or key currently presses the widget.
    pub pressed: bool,
    /// The widget is being dragged (sliders, sheets, carousels).
    pub dragged: bool,
    /// The widget is in its active, checked, or toggled state.
    pub selected: bool,
    /// The widget is showing validation error styling.
    pub error: bool,
    /// Content has scrolled underneath the surface (`WidgetState.scrolledUnder`),
    /// mirrored from the [`Md3ScrolledUnder`] marker by
    /// [`sync_md3_scrolled_under_system`].
    pub scrolled_under: bool,
}

impl Md3InteractionState {
    /// Creates a state with every flag cleared.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            disabled: false,
            hovered: false,
            focused: false,
            pressed: false,
            dragged: false,
            selected: false,
            error: false,
            scrolled_under: false,
        }
    }

    /// Returns the active flags as a design-system-agnostic
    /// [`WidgetStates`] set, the input
    /// [`WidgetStatesConstraint::is_satisfied_by`] evaluates.
    #[must_use]
    pub const fn widget_states(&self) -> WidgetStates {
        let mut states = WidgetStates::EMPTY;
        if self.hovered {
            states = states.with(WidgetState::Hovered);
        }
        if self.focused {
            states = states.with(WidgetState::Focused);
        }
        if self.pressed {
            states = states.with(WidgetState::Pressed);
        }
        if self.dragged {
            states = states.with(WidgetState::Dragged);
        }
        if self.selected {
            states = states.with(WidgetState::Selected);
        }
        if self.scrolled_under {
            states = states.with(WidgetState::ScrolledUnder);
        }
        if self.disabled {
            states = states.with(WidgetState::Disabled);
        }
        if self.error {
            states = states.with(WidgetState::Error);
        }
        states
    }

    /// Returns `true` when the widget accepts activation input.
    #[must_use]
    pub const fn is_interactive(&self) -> bool {
        !self.disabled
    }

    /// Returns the opacity of the interactive state layer in `0.0..=0.16`.
    ///
    /// Material Design 3 allows a single state layer at a time. Priority:
    /// `Disabled (0.0)` > `Dragged (0.16)` > `Pressed (0.10)` >
    /// `Hovered (0.08)` > `Focused (0.10)` > `Enabled (0.0)`, following
    /// Flutter's pressed → hovered → focused overlay resolution
    /// (`elevated_button.dart:548-560`). Delegates to the single source in
    /// [`StateLayerTokens::resolve`](crate::foundations::state_layer::StateLayerTokens::resolve).
    #[must_use]
    pub const fn state_layer_alpha(&self) -> f32 {
        StateLayerTokens::opacity_for(self)
    }

    /// Returns the foreground/content opacity for the current state.
    ///
    /// Disabled content renders at 38 % opacity; enabled content is opaque.
    #[must_use]
    pub const fn content_alpha(&self) -> f32 {
        if self.disabled {
            DISABLED_CONTENT_OPACITY
        } else {
            1.0
        }
    }

    /// Returns the container opacity for the current state.
    ///
    /// Disabled containers render at 12 % opacity; enabled containers are
    /// opaque.
    #[must_use]
    pub const fn container_alpha(&self) -> f32 {
        if self.disabled {
            DISABLED_CONTAINER_OPACITY
        } else {
            1.0
        }
    }

    /// Clears transient pointer and keyboard flags while keeping `disabled`,
    /// `selected`, and `error`.
    #[deprecated(
        since = "0.1.0",
        note = "no internal callers (repo-wide grep over src/tests/examples); \
                clear the transient flags directly or build a fresh Md3InteractionState"
    )]
    pub const fn clear_transient(&mut self) {
        self.hovered = false;
        self.focused = false;
        self.pressed = false;
        self.dragged = false;
    }
}

/// Tracks a single-pointer touch gesture on an MD3 widget.
///
/// Values are in logical pixels (`dp`). The state is intentionally
/// backend-neutral; `bevy_ui` picking and pointer events feed the
/// same fields.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct Md3TouchGestureState {
    /// `true` while a touch or pointer contact is down on the widget.
    pub active: bool,
    /// Contact position where the gesture started.
    pub origin: Vec2,
    /// Most recent contact position.
    pub position: Vec2,
    /// Seconds elapsed since [`Self::begin`] was called.
    pub press_duration_secs: f32,
    /// `true` once the long-press threshold was reached.
    pub long_press: bool,
    /// `true` once the contact moved farther than [`Self::TAP_SLOP_DP`].
    pub dragging: bool,
}

impl Md3TouchGestureState {
    /// Seconds of contact required to trigger a long press.
    pub const LONG_PRESS_SECS: f32 = 0.5;

    /// Maximum contact movement, in logical pixels, still treated as a tap
    /// (Flutter's `kTouchSlop`, `gestures/constants.dart:65`).
    pub const TAP_SLOP_DP: f32 = 18.0;

    /// Starts a new gesture at `position`, resetting all previous progress.
    pub const fn begin(&mut self, position: Vec2) {
        *self = Self {
            active: true,
            origin: position,
            position,
            press_duration_secs: 0.0,
            long_press: false,
            dragging: false,
        };
    }

    /// Advances the gesture with the latest `position` and frame `delta_secs`.
    ///
    /// Does nothing when no gesture is active. Negative or non-finite time
    /// deltas are treated as zero.
    pub fn update(&mut self, position: Vec2, delta_secs: f32) {
        if !self.active {
            return;
        }
        self.position = position;
        if delta_secs.is_finite() {
            self.press_duration_secs += delta_secs.max(0.0);
        }
        if self.origin.distance(self.position) > Self::TAP_SLOP_DP {
            self.dragging = true;
        }
        if self.press_duration_secs >= Self::LONG_PRESS_SECS {
            self.long_press = true;
        }
    }

    /// Resets the gesture to its inactive default state.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Returns displacement from the gesture origin.
    #[must_use]
    pub fn drag_offset(&self) -> Vec2 {
        self.position - self.origin
    }

    /// Returns `true` when the gesture is a press without drag or long press.
    #[must_use]
    pub const fn is_tap(&self) -> bool {
        self.active && !self.dragging && !self.long_press
    }
}

/// Says that a pressable surface listens to [`Md3LongPress`], like an
/// `InkWell` with `onLongPress`.
///
/// Such a surface shows a finger press only after Flutter's `kPressTimeout`,
/// because the long press competes with the tap. An observer alone cannot
/// be detected, so add this next to it.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Md3LongPressable;

/// Emitted once when a held pointer crosses the Material long-press threshold.
///
/// The threshold comes from [`Md3TouchThresholds`](crate::core::a11y::Md3TouchThresholds)
/// and defaults to [`Md3TouchGestureState::LONG_PRESS_SECS`] (`500 ms`), the
/// same value Flutter uses for `GestureDetector.onLongPress` and the tooltip
/// long-press recognizer (`flutter/gestures/constants.dart` ›
/// `kLongPressTimeout`). A gesture that leaves the tap slop before the
/// threshold is treated as a drag and does not emit.
///
/// The event is fired from the effects runtime system that advances
/// [`Md3TouchGestureState`] on every pressed action surface, so consumers can
/// mirror Flutter's `onLongPress` (for example opening a tooltip or a context
/// menu) without polling input themselves.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3LongPress {
    /// The action surface that was held.
    pub entity: Entity,
}

/// Records the contact origin when a pointer press starts on an action surface.
///
/// The duration is advanced per frame by the effects runtime; this observer
/// only seeds [`Md3TouchGestureState::begin`] with the real contact position,
/// converted from window pixels to dp, so the tap slop and drag
/// classification work in dp.
pub(crate) fn track_md3_pointer_press(
    press: On<PointerPress>,
    mut gestures: Query<&mut Md3TouchGestureState>,
    space: PointerSpace,
) {
    let Ok(mut gesture) = gestures.get_mut(press.entity) else {
        return;
    };
    gesture.begin(space.to_dp(press.pointer.position));
}

/// Feeds pointer movement into the gesture so the tap slop can be evaluated.
///
/// Time is not advanced here; the per-frame runtime owns
/// [`Md3TouchGestureState::press_duration_secs`], which keeps the animation
/// deterministic and tied to `Time` deltas only.
pub(crate) fn track_md3_pointer_move(
    movement: On<PointerMove>,
    mut gestures: Query<&mut Md3TouchGestureState>,
    space: PointerSpace,
) {
    let Ok(mut gesture) = gestures.get_mut(movement.entity) else {
        return;
    };
    gesture.update(space.to_dp(movement.pointer.position), 0.0);
}

/// Composition state reported by the platform input-method editor.
///
/// Hosts forward platform IME updates into this component; text fields read
/// it to render the preedit string and commit text.
///
/// Deprecated host shim (found-text-input WP-5/T17): Bevy's `Ime`
/// messages are now the one headless drain — Md3 fields consume them
/// directly (foundation `Ime` helpers), and with `TextInputPlugin`
/// installed the native editor owns composition. This component
/// remains only for hosts that maintain their own platform IME model
/// and forward it here; `bridge_ime_state_system` translates it into
/// the same apply paths. Removal is planned for 0.2.0.
#[deprecated(
    since = "0.1.0",
    note = "host IME shim; forward Bevy Ime messages instead (found-text-input WP-5/T17), removal planned for 0.2.0"
)]
#[allow(
    deprecated,
    reason = "the deprecated shim's own definition and derives (found-text-input WP-5/T17)"
)]
#[derive(Component, Debug, Default, Clone, PartialEq, Eq)]
pub struct Md3ImeState {
    /// Text currently being composed and not yet committed.
    pub preedit: String,
    /// Cursor range inside [`Self::preedit`] as byte offsets.
    pub cursor_range: Option<(usize, usize)>,
    /// Most recent committed text.
    pub last_commit: String,
    /// `true` while the platform IME session is enabled.
    pub active: bool,
}

#[allow(
    deprecated,
    reason = "the deprecated Md3ImeState shim's own implementation (found-text-input WP-5/T17)"
)]
impl Md3ImeState {
    /// Replaces the preedit string and marks the IME session active.
    ///
    /// `cursor_range` is validated against the new preedit: offsets past
    /// the end clamp to the last char boundary, offsets inside a multi-byte
    /// character snap down to its leading boundary, and an inverted range
    /// is normalised (`start <= end`). Ranges remain byte offsets, matching
    /// the platform IME contract.
    #[deprecated(
        since = "0.1.0",
        note = "host IME shim; forward Bevy Ime messages instead (found-text-input WP-5/T17), removal planned for 0.2.0"
    )]
    pub fn set_preedit(&mut self, text: impl Into<String>, cursor_range: Option<(usize, usize)>) {
        self.preedit = text.into();
        self.cursor_range = cursor_range.map(|(start, end)| {
            let start = clamp_to_char_boundary(&self.preedit, start);
            let end = clamp_to_char_boundary(&self.preedit, end).max(start);
            (start, end)
        });
        self.active = true;
    }

    /// Commits `text`, clears the preedit, and stores the committed text.
    #[deprecated(
        since = "0.1.0",
        note = "host IME shim; forward Bevy Ime messages instead (found-text-input WP-5/T17), removal planned for 0.2.0"
    )]
    pub fn commit(&mut self, text: impl Into<String>) {
        self.last_commit = text.into();
        self.clear_preedit();
        self.active = false;
    }

    /// Clears the preedit and cursor range without touching the IME session.
    pub fn clear_preedit(&mut self) {
        self.preedit.clear();
        self.cursor_range = None;
    }

    /// Takes the most recent committed text, leaving an empty string behind.
    #[must_use]
    pub fn take_commit(&mut self) -> String {
        std::mem::take(&mut self.last_commit)
    }

    /// Returns `true` while a preedit string or IME session exists.
    #[must_use]
    pub const fn is_composing(&self) -> bool {
        self.active || !self.preedit.is_empty()
    }
}

/// Clamps a byte offset to the nearest char boundary at or below it (`len`
/// for offsets past the end).
fn clamp_to_char_boundary(text: &str, offset: usize) -> usize {
    let mut clamped = offset.min(text.len());
    while clamped > 0 && !text.is_char_boundary(clamped) {
        clamped -= 1;
    }
    clamped
}

#[cfg(test)]
mod tests {
    use super::{Md3InteractionState, Md3ScrolledUnder};

    #[test]
    fn scrolled_under_flag_maps_to_widget_state_and_keeps_zero_layer_alpha() {
        // Flutter `WidgetState.scrolledUnder` (`widget_state.dart:201-205`)
        // has no M3 state-layer opacity of its own: the flag drives state
        // properties/resolvers, while the state-layer priority stays at 0.0.
        assert_eq!(format!("{Md3ScrolledUnder:?}"), "Md3ScrolledUnder");
        let state = Md3InteractionState {
            scrolled_under: true,
            ..Md3InteractionState::default()
        };
        assert!(
            state
                .widget_states()
                .contains(bevy_ui_foundation::WidgetState::ScrolledUnder)
        );
        assert_eq!(state.state_layer_alpha(), 0.0);
        assert_eq!(
            crate::foundations::state_layer::StateLayerTokens::opacity_for(&state),
            0.0
        );
        assert_eq!(Md3InteractionState::default().state_layer_alpha(), 0.0);
    }

    #[test]
    fn state_layer_alpha_hovered_beats_focused_like_the_token_resolver() {
        // Regression: `state_layer_alpha` used to check `focused` before
        // `hovered`, resolving hovered+focused to the 0.10 focus layer.
        // Its own docs, `StateLayerTokens::opacity_for`, and Flutter's
        // pressed → hovered → focused order all give the 0.08 hover
        // layer; the method now delegates to the token resolver.
        let hovered_focused = Md3InteractionState {
            hovered: true,
            focused: true,
            ..Md3InteractionState::default()
        };
        assert_eq!(hovered_focused.state_layer_alpha(), 0.08);
        assert_eq!(
            hovered_focused.state_layer_alpha(),
            crate::foundations::state_layer::StateLayerTokens::opacity_for(&hovered_focused)
        );
        let dragged = Md3InteractionState {
            dragged: true,
            pressed: true,
            ..Md3InteractionState::default()
        };
        assert_eq!(dragged.state_layer_alpha(), 0.16);
        let disabled = Md3InteractionState {
            disabled: true,
            dragged: true,
            ..Md3InteractionState::default()
        };
        assert_eq!(disabled.state_layer_alpha(), 0.0);
    }

    #[test]
    #[allow(
        deprecated,
        reason = "characterizes the deprecated clear_transient contract until removal"
    )]
    fn clear_transient_clears_only_transient_flags() {
        let mut state = Md3InteractionState {
            disabled: true,
            hovered: true,
            focused: true,
            pressed: true,
            dragged: true,
            selected: true,
            error: true,
            ..Md3InteractionState::new()
        };
        state.clear_transient();
        assert!(!state.hovered && !state.focused && !state.pressed && !state.dragged);
        assert!(state.disabled && state.selected && state.error);
    }
}

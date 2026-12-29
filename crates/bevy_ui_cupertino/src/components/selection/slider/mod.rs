//! Cupertino slider built on Bevy's `Slider` widget.
//!
//! Hierarchy (padding-outer / track-inner): the spawn root carries
//! [`CupertinoSliderState`] and the 8 dp horizontal padding; its single
//! inner track entity ([`CupertinoSliderInner`]) is sized to the root's
//! content box — exactly the travel rectangle Cupertino measured before
//! (`width - 2 * padding`) — and carries Bevy's `Slider` / `SliderValue` /
//! `SliderRange` / `SliderStep` components plus the thumb.
//!
//! Bevy measures drag travel as `node width - thumb width`, so with the
//! inner node the geometry matches Cupertino's `thumb_travel()` exactly and
//! the Bevy press/drag observers own the pointer in every laid-out (or
//! layout-faked) app.
//!
//! The Cupertino pointer observers on the same entities (in `inner.rs`) are
//! a fallback for pure-state usage only (the host removed Bevy components);
//! with `Slider` present they record the thumb hit and write back Bevy's
//! proposals.
//!
//! RTL: `Slider` stays mounted in both directions — its presence never
//! depends on the theme, so queries see a stable schema across a
//! direction flip.
//!
//! Bevy's widget is left-to-right, so the logical Cupertino value
//! (`CupertinoSliderState`, change events) and the native `SliderValue` are
//! kept as mirror images in RTL via the involution in [`rtl::mirror_value`]
//! (`x → min + max − x`). The involution is applied only at the two
//! boundaries: native→logical in the `ValueChange<f32>` observer and
//! logical→native when a value is written into `SliderValue` (spawn, the
//! programmatic sync, and the Cupertino apply path).
//!
//! Drags and `ArrowLeft`/`ArrowRight` therefore map correctly in both
//! directions with no direction-specific input code, and a direction flip
//! re-mirrors `SliderValue` on the next sync pass (one frame lag, like a
//! direction change generally; the logical value never moves).
//!
//! Keyboard: `InputDispatchPlugin`'s focused-input dispatch (registered
//! by the full `CupertinoPlugin` bundle when `InputPlugin` is present,
//! or by the host) delivers `FocusedInput<KeyboardInput>` to the inner
//! track entity.
//!
//! Bevy's slider observer owns `ArrowLeft`/`ArrowRight`/`Home`/`End` in
//! native value space — in RTL the mirror makes the arrows correct and
//! `Home`/`End` land on the visual track ends (logical max/min).
//!
//! Cupertino's own entity observer owns only the keys Bevy's key map does
//! not know: `ArrowUp`/`ArrowDown` and `PageUp`/`PageDown` (ten steps),
//! always in logical units regardless of direction (Flutter's material
//! slider maps up/down to increase/decrease unconditionally,
//! `material/slider.dart:745-750`).
//!
//! Without dispatch no `FocusedInput` fires and the keyboard does nothing;
//! tests that trigger `FocusedInput` directly exercise the same observers.
//!
//! Remaining deltas:
//!
//! (1) the 8 dp root padding strips are inert to presses while Bevy owns
//! the pointer — a press must land on the inner track entity for Bevy's
//! drag (Flutter's thumb hit zone extends into the padding only at the
//! extremes, and the pure-state fallback covers that strip when Bevy
//! components were removed);
//!
//! (2) Bevy anchors drags at the quantized `SliderValue` seen on drag
//! start, so a thin tracker in [`CupertinoSliderSyncTracker`] re-anchors
//! its proposals at the unquantized press position (in mirrored space in
//! RTL) to preserve Cupertino's accumulating discrete-drag semantics;
//!
//! (3) the selection `width_sync` system still passes the root's children
//! to [`paint_slider`]; that call paints nothing because the root's only
//! child is the inner track entity itself, not a visual part —
//! `paint_slider` paints the track, active track, and thumb from the
//! *inner* entity's children — so the slider sync system compensates by
//! repainting the inner children on width change.

mod inner;
mod paint;
mod rtl;

use inner::apply_cupertino_slider_value;
pub(super) use inner::paint_slider;
use rtl::mirror_value;

use super::shared::{
    CupertinoControlPart, PartVisuals, fast_out_slow_in, reduced_motion_scoped, step_context,
    text_direction_scoped,
};
use crate::foundation::UiMotionConfig;
use crate::foundation::motion::{EasingCurve, ReducedMotionStyle, TimedCurve};
use crate::foundations::colors::CupertinoThemeScope;
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::theme::{CupertinoFocusHalo, CupertinoThemeData};
use crate::u32_to_f32;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Has, With};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::EntityEvent;
use bevy::time::Time;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{Slider, SliderRange, SliderStep, SliderValue};
use bevy_ui_foundation::{ControlledOutcome, ControlledSync, TickerGate, reconcile};
use std::ops::DerefMut;

// ── Slider geometry ────────────────────────────────────────────────────

/// Diameter of the slider thumb in logical pixels
/// (`2 * CupertinoThumbPainter.radius`).
pub const SLIDER_THUMB_DIAMETER_DP: f32 = 28.0;

/// Height of the slider track in logical pixels.
pub const SLIDER_TRACK_HEIGHT_DP: f32 = 2.0;

/// Horizontal padding between the slider bounds and the track ends
/// (`_kPadding`). Carried by the root's `padding` layout; the inner track
/// entity occupies the remaining content box.
pub const SLIDER_PADDING_DP: f32 = 8.0;

/// Default width of a [`CupertinoSlider`] in logical pixels
/// (`_kSliderWidth`).
///
/// The slider fills its parent by default, like Flutter's slider under tight
/// constraints; this is the fallback used before layout resolves a width and
/// in headless harnesses without a UI layout pass.
pub const SLIDER_DEFAULT_WIDTH_DP: f32 = 176.0;

/// Default height of a [`CupertinoSlider`] in logical pixels
/// (`_kSliderHeight`).
pub const SLIDER_HEIGHT_DP: f32 = 2.0 * SLIDER_THUMB_DIAMETER_DP.mul_add(0.5, SLIDER_PADDING_DP);

/// Default keyboard adjustment unit for a continuous slider
/// (`_kAdjustmentUnit`).
pub const SLIDER_KEYBOARD_ADJUSTMENT_UNIT: f32 = 0.1;

/// Duration of the discrete slider value transition
/// (`_kDiscreteTransitionDuration`, 500 ms, `Curves.fastOutSlowIn`).
pub const SLIDER_DISCRETE_ANIMATION_SECS: f32 = 0.5;

/// Drag-velocity threshold for the fast-drag edge tick, in slider
/// extents per second (`_kVelocityThreshold`).
///
/// A drag covering more than this fraction of the travel per second
/// ticks Medium instead of Selection when it arrives at an edge
/// (`slider.dart:31,259-267,520-531`).
pub const SLIDER_VELOCITY_THRESHOLD_EXTENTS_PER_SEC: f32 = 1.0;

/// Emitted while a [`CupertinoSlider`] value changes.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoSliderChanged {
    /// The slider entity (the spawn root).
    pub entity: Entity,
    /// The new value, clamped to `[min, max]` and quantized by `divisions`.
    pub value: f32,
}

/// Emitted when a [`CupertinoSlider`] drag interaction starts on the
/// thumb (Flutter's `onChangeStart`, `slider.dart:82,538-546`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoSliderChangeStarted {
    /// The slider entity (the spawn root).
    pub entity: Entity,
    /// The value at drag start.
    pub value: f32,
}

/// Emitted when a [`CupertinoSlider`] drag interaction ends (Flutter's
/// `onChangeEnd`, `slider.dart:83,239-267`): on release, drag end, the
/// final Bevy value change, or cancel — exactly once per started drag.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoSliderChangeEnded {
    /// The slider entity (the spawn root).
    pub entity: Entity,
    /// The value at drag end.
    pub value: f32,
}

/// Drag/paint tracker of the slider sync, kept beside the foundation
/// `ControlledSync<f32>` consensus marker (inserted by
/// [`CupertinoSlider::spawn`], the same spawn that opts the entity into
/// the sync; entities carrying only a hand-built
/// [`CupertinoSliderState`] stay purely Cupertino-driven).
///
/// Bevy anchors a drag at the (quantized) `SliderValue` observed on
/// `PointerDragStart` and scales the total drag distance, while
/// Cupertino semantics accumulate from the unquantized press position.
/// `drag_anchor_raw`/`drag_anchor_value` capture both anchors at drag
/// start so the `ValueChange` observer can rebase each Bevy proposal
/// onto the unquantized anchor before applying it, preserving
/// discrete-drag accumulation across the snap boundary.
///
/// The tracker also records the latest drag velocity from `PointerDrag`
/// updates (CUP-09) so the write-back can tick Medium on a fast edge
/// arrival instead of always Selection.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent drag-tracking flags mirroring the press/drag/change lifecycle"
)]
pub(super) struct CupertinoSliderSyncTracker {
    /// The width the visuals were last painted at (repaint compensation for
    /// the selection width-sync system, which passes root children).
    painted_width: f32,
    /// The `disabled` flag the visuals were last painted with, so a
    /// runtime flip repaints the active track's half-alpha dim
    /// without depending on a theme change.
    painted_disabled: bool,
    /// Whether a Bevy-owned drag is being tracked/re-based.
    drag_tracking: bool,
    /// Whether the last pointer press landed in the thumb hit zone
    /// (Flutter's `hitTestSelf`: within thumb radius + padding of the
    /// thumb centre). Recorded by the press observer in the Bevy-owned
    /// path and consumed at drag start.
    press_on_thumb: bool,
    /// Whether the tracked Bevy drag originated on the thumb. Drags
    /// that started on the bare track are gated out of the
    /// `ValueChange` write-back, matching Flutter where the drag
    /// recognizer is only added for hits on the thumb zone.
    drag_on_thumb: bool,
    /// Unquantized [`CupertinoSliderState::drag_position`] at drag start.
    drag_anchor_raw: f32,
    /// Quantized `SliderValue` at drag start (Bevy's proposal anchor).
    drag_anchor_value: f32,
    /// Whether a `CupertinoSliderChangeStarted` has fired for the
    /// current drag and its `Ended` counterpart is still owed. Guards
    /// the press/drag-start/release/final-change paths so each drag
    /// emits exactly one start/end pair.
    change_active: bool,
    /// Elapsed time (s) of the previous drag update (or of the drag
    /// start that seeded it); `None` outside a drag. Mirrors Flutter's
    /// `_lastUpdateTimestamp` (`slider.dart:505,520-531,536-549`),
    /// seeded by the press/drag-start observers, advanced by every
    /// `PointerDrag`, and cleared when the drag ends.
    last_drag_update_secs: Option<f32>,
    /// Whether the most recent `PointerDrag` update exceeded
    /// [`SLIDER_VELOCITY_THRESHOLD_EXTENTS_PER_SEC`] (Flutter's
    /// `isFastDrag`). Recorded by the drag observer in both ownership
    /// paths and consumed by the `ValueChange` write-back (and the
    /// fallback apply path) to pick the edge tick: Medium for a fast
    /// drag, Selection otherwise (`slider.dart:259-267`).
    drag_fast: bool,
    /// Theme direction the native `SliderValue` was last mirrored for.
    /// A flip forces a re-mirror of `SliderValue` on the next sync
    /// pass: the logical value and the `ControlledSync` consensus are
    /// direction-free, so only the native copy changes sides.
    last_rtl: bool,
}

impl CupertinoSliderSyncTracker {
    /// Whether the width or disabled flag diverged from the last paint.
    fn needs_repaint(&self, state: &CupertinoSliderState) -> bool {
        self.painted_width.total_cmp(&state.width) != std::cmp::Ordering::Equal
            || self.painted_disabled != state.disabled
    }

    /// Records the width/disabled pair just painted.
    const fn note_painted(&mut self, state: &CupertinoSliderState) {
        self.painted_width = state.width;
        self.painted_disabled = state.disabled;
    }
}

/// Identity of the inner track entity: points back at the spawn root that
/// carries [`CupertinoSliderState`]. The inner entity carries Bevy's
/// `Slider` components (mounted permanently, in both directions) and
/// the track/thumb visuals.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct CupertinoSliderInner {
    /// The spawn-root entity carrying the Cupertino state.
    root: Entity,
}

// ── CupertinoSlider ───────────────────────────────────────────────────

/// Runtime state of a [`CupertinoSlider`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "disabled, dragging, theme-derived colour, and muted-accrual flags mirror independent runtime facets"
)]
pub struct CupertinoSliderState {
    /// Current value in `[min, max]`.
    pub value: f32,
    /// Lower bound.
    pub min: f32,
    /// Upper bound.
    pub max: f32,
    /// Number of discrete intervals, or `None` for a continuous slider.
    pub divisions: Option<u32>,
    /// Whether the slider ignores input.
    pub disabled: bool,
    /// Whether a pointer drag is in progress.
    pub dragging: bool,
    /// Colour of the filled (already-selected) portion of the track
    /// (Flutter's `activeColor`; defaults to the theme primary colour
    /// at spawn, [`CupertinoColors::ACTIVE_BLUE`] in a bare state).
    pub active_color: CupertinoDynamicColor,
    /// Whether [`Self::active_color`] was derived from the theme
    /// primary colour at spawn (no explicit `activeColor`): the sync
    /// re-derives it on runtime `primary_color` changes so the active
    /// track follows the theme. Hand-built states keep `false`.
    pub(super) active_color_from_theme: bool,
    /// Colour of the thumb (Flutter's `thumbColor`, default white).
    pub thumb_color: CupertinoDynamicColor,
    /// Unquantized position of the current drag, in value units.
    pub drag_position: f32,
    /// Laid-out control width in logical pixels (the root width; the inner
    /// track rect is this minus `2 * SLIDER_PADDING_DP`).
    ///
    /// Starts at [`SLIDER_DEFAULT_WIDTH_DP`] (or the authored
    /// [`CupertinoSlider::width`]) and follows the root's resolved layout width
    /// once the UI has been laid out.
    pub width: f32,
    /// Timed display-value animation for discrete sliders (500 ms
    /// `fastOutSlowIn` in value units). The curve field is unused — the
    /// shaping is applied by [`Self::display_value`] — the curve is only a
    /// timer; continuous sliders keep it settled and paint [`Self::value`]
    /// directly.
    pub value_animation: TimedCurve,
    /// Whether a muted `TickerMode` gate accrued display time that has
    /// not been painted yet (WP-29-1/ANIM-15): the resume step repaints
    /// to the wall-clock value.
    pub(super) muted_accrual_pending: bool,
    /// Theme scaffold colour the translucent track fills are solved
    /// against at paint time (the assumed backdrop behind the
    /// slider); refreshed on theme changes.
    pub(super) scaffold_color: CupertinoDynamicColor,
    /// The scaffold colour resolved in the current appearance
    /// quadrant, for solving the thumb shadows/border (plain
    /// `Color` paint with no dynamic binding).
    pub(super) resolved_scaffold: bevy::color::Color,
}

impl CupertinoSliderState {
    /// Creates a continuous slider over `0.0..=1.0`.
    #[must_use]
    pub fn new(value: f32) -> Self {
        Self {
            value,
            min: 0.0,
            max: 1.0,
            divisions: None,
            disabled: false,
            dragging: false,
            active_color: CupertinoColors::ACTIVE_BLUE,
            active_color_from_theme: false,
            thumb_color: CupertinoColors::WHITE,
            drag_position: value,
            width: SLIDER_DEFAULT_WIDTH_DP,
            value_animation: TimedCurve::new(
                value,
                value,
                SLIDER_DISCRETE_ANIMATION_SECS,
                EasingCurve::Linear,
            ),
            muted_accrual_pending: false,
            scaffold_color: CupertinoColors::SYSTEM_BACKGROUND,
            resolved_scaffold: bevy::color::Color::WHITE,
        }
    }

    /// Length of the track in logical pixels (the inner track rect width).
    #[must_use]
    pub fn track_length(&self) -> f32 {
        2.0f32.mul_add(-SLIDER_PADDING_DP, self.width).max(0.0)
    }

    /// Horizontal travel of the thumb centre, in logical pixels.
    ///
    /// The thumb centre runs from one thumb radius inside the track start to
    /// one radius inside the track end, so the thumb never overhangs the
    /// control. This mirrors `_thumbCenter` in Flutter's slider. With the
    /// inner track entity this equals Bevy's `node width - thumb width`.
    #[must_use]
    pub fn thumb_travel(&self) -> f32 {
        (self.track_length() - SLIDER_THUMB_DIAMETER_DP).max(0.0)
    }

    /// Value span.
    #[must_use]
    pub fn range(&self) -> f32 {
        self.max - self.min
    }

    /// Ordered finite bounds `(lo, hi)`, or `None` when either bound is
    /// non-finite (in which case `f32::clamp` would panic on `NaN` bounds).
    const fn finite_bounds(&self) -> Option<(f32, f32)> {
        if self.min.is_finite() && self.max.is_finite() {
            Some((self.min.min(self.max), self.min.max(self.max)))
        } else {
            None
        }
    }

    /// Normalized position of [`Self::value`] in `0.0..=1.0`.
    #[must_use]
    pub fn normalized_value(&self) -> f32 {
        let range = self.range();
        if !range.is_finite() || range <= 0.0 || !self.value.is_finite() {
            0.0
        } else {
            ((self.value - self.min) / range).clamp(0.0, 1.0)
        }
    }

    /// Clamps and (with `divisions`) quantizes `value`.
    #[must_use]
    pub fn quantize(&self, value: f32) -> f32 {
        let Some((lo, hi)) = self.finite_bounds() else {
            return 0.0;
        };
        if !value.is_finite() {
            return lo;
        }
        let clamped = value.clamp(lo, hi);
        let Some(divisions) = self.divisions else {
            return clamped;
        };
        let range = self.range();
        if divisions == 0 || !range.is_finite() || range <= 0.0 {
            return clamped;
        }
        let step = range / u32_to_f32(divisions);
        if !step.is_finite() || step <= 0.0 {
            return clamped;
        }
        let quantized = ((clamped - self.min) / step)
            .round()
            .mul_add(step, self.min);
        if quantized.is_finite() {
            quantized.clamp(lo, hi)
        } else {
            clamped
        }
    }

    /// Sets the unquantized drag position, updates the quantized value, and
    /// returns the value.
    ///
    /// Keeping the unquantized position means a slow drag across several
    /// divisions accumulates instead of being pulled back to the snapped value
    /// after every pointer delta.
    pub fn set_value(&mut self, value: f32) -> f32 {
        self.drag_position = match self.finite_bounds() {
            Some((lo, hi)) if value.is_finite() => value.clamp(lo, hi),
            Some((lo, _hi)) => lo,
            None => 0.0,
        };
        self.value = self.quantize(self.drag_position);
        // Direct sets (continuous drags) pin the display animation.
        self.value_animation.from = self.value;
        self.value_animation.to = self.value;
        self.value_animation.elapsed_secs = 0.0;
        self.value_animation.completed = true;
        self.value
    }

    /// Sets the value like [`Self::set_value`], but for a discrete slider
    /// the painted thumb animates to the new quantized value over 500 ms
    /// with `Curves.fastOutSlowIn` (Flutter's `animateTo` on the position
    /// controller when `divisions != null`). The logical [`Self::value`]
    /// updates immediately, exactly like Flutter's render-object value.
    pub fn set_value_animated(&mut self, value: f32) -> f32 {
        let current_display = self.display_value();
        self.set_value(value);
        self.value_animation.from = current_display;
        self.value_animation.to = self.value;
        self.value_animation.elapsed_secs = 0.0;
        self.value_animation.completed =
            current_display.total_cmp(&self.value) == std::cmp::Ordering::Equal;
        self.value
    }

    /// Value currently painted: the animated display value while a discrete
    /// transition runs, otherwise the logical [`Self::value`].
    #[must_use]
    pub fn display_value(&self) -> f32 {
        if self.value_animation.is_complete()
            || self
                .value_animation
                .from
                .total_cmp(&self.value_animation.to)
                == std::cmp::Ordering::Equal
        {
            self.value_animation.to
        } else {
            let eased = fast_out_slow_in(self.value_animation.progress());
            (self.value_animation.to - self.value_animation.from)
                .mul_add(eased, self.value_animation.from)
        }
    }

    /// Normalized [`Self::display_value`] in `0.0..=1.0`.
    #[must_use]
    pub fn normalized_display_value(&self) -> f32 {
        let range = self.range();
        let display_value = self.display_value();
        if !range.is_finite() || range <= 0.0 || !display_value.is_finite() {
            0.0
        } else {
            ((display_value - self.min) / range).clamp(0.0, 1.0)
        }
    }

    /// Advances the discrete display animation and reports whether the
    /// painted value changed.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        let before = self.display_value();
        let _ = self.value_animation.step(dt_secs, reduced_motion);
        let resume_paint = std::mem::take(&mut self.muted_accrual_pending);
        self.display_value().total_cmp(&before) != std::cmp::Ordering::Equal || resume_paint
    }

    /// Accrues muted discrete-display time without painting while the
    /// slider sits under a disabled `TickerMode` gate (WP-27-3/C-L16,
    /// WP-29-1/ANIM-15); the resume step jumps to the wall-clock value
    /// in one frame.
    pub fn advance_muted(&mut self, dt_secs: f32, reduced_motion: bool) {
        if !self.value_animation.is_complete() {
            self.muted_accrual_pending = true;
        }
        self.value_animation
            .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Snap);
    }

    /// Maps a fraction of the track to a quantized value.
    #[must_use]
    pub fn value_at_fraction(&self, fraction: f32) -> f32 {
        self.quantize(fraction.clamp(0.0, 1.0).mul_add(self.range(), self.min))
    }

    /// Maps an x position inside the control (root coordinates, padding
    /// included) to a track fraction.
    ///
    /// Positions are measured against the thumb-centre travel, matching where
    /// the thumb is painted.
    #[must_use]
    pub fn fraction_at_x(&self, x: f32) -> f32 {
        let travel = self.thumb_travel();
        if travel <= 0.0 {
            return 0.0;
        }
        (SLIDER_THUMB_DIAMETER_DP.mul_add(-0.5, x - SLIDER_PADDING_DP) / travel).clamp(0.0, 1.0)
    }

    /// Visual (painted) fraction of [`Self::normalized_value`]: mirrored
    /// in right-to-left locales (`visualPosition = 1 - value` in Flutter's
    /// `_thumbCenter` / `paint`, `slider.dart:488-498,566-569`).
    #[must_use]
    pub fn visual_fraction(&self, rtl: bool) -> f32 {
        let fraction = self.normalized_value();
        if rtl { 1.0 - fraction } else { fraction }
    }

    /// X of the thumb centre in root coordinates (padding included):
    /// one padding + one thumb radius inside the track start, plus the
    /// visual fraction of the thumb travel (Flutter's `_trackLeft +
    /// CupertinoThumbPainter.radius` lerp, `slider.dart:486-498`).
    /// In RTL the visual fraction is mirrored, so the thumb paints —
    /// and is hit-tested — from the right.
    #[must_use]
    pub fn thumb_center_x(&self, rtl: bool) -> f32 {
        self.visual_fraction(rtl).mul_add(
            self.thumb_travel(),
            SLIDER_THUMB_DIAMETER_DP.mul_add(0.5, SLIDER_PADDING_DP),
        )
    }

    /// Whether a press at root-coordinate `x` hits the thumb-drag zone:
    /// within one thumb radius plus the 8 dp padding of the thumb
    /// centre, strict (`slider.dart:551-554`: `(position.dx -
    /// _thumbCenter).abs() < radius + _kPadding`). Presses elsewhere
    /// on the track start no drag and never jump the value.
    #[must_use]
    pub fn hit_test_thumb(&self, x: f32, rtl: bool) -> bool {
        (x - self.thumb_center_x(rtl)).abs()
            < SLIDER_THUMB_DIAMETER_DP.mul_add(0.5, SLIDER_PADDING_DP)
    }

    /// Keyboard step: one division, or 10 % of the range.
    #[must_use]
    pub fn keyboard_step(&self) -> f32 {
        self.divisions
            .filter(|divisions| *divisions > 0)
            .map_or_else(
                || self.range() * SLIDER_KEYBOARD_ADJUSTMENT_UNIT,
                |divisions| self.range() / u32_to_f32(divisions),
            )
    }

    /// Semantics action step in value units: Flutter's
    /// `_semanticActionUnit` (`slider.dart:622`) — `1/divisions` of the
    /// range for a discrete slider, else the 0.1 adjustment unit. This
    /// is the same step the keyboard adjustment uses.
    #[must_use]
    pub fn semantic_step(&self) -> f32 {
        self.keyboard_step()
    }

    /// Semantics percent label of the current value
    /// (`'${(value * 100).round()}%'`, `slider.dart:614`), computed from
    /// the normalized position so arbitrary ranges announce a percent.
    #[must_use]
    pub fn semantic_percent_label(&self) -> String {
        let percent = crate::f32_to_i64((self.normalized_value() * 100.0).round());
        format!("{percent}%")
    }

    /// Builds the semantic change event.
    #[must_use]
    pub const fn changed_event(&self, entity: Entity) -> CupertinoSliderChanged {
        CupertinoSliderChanged {
            entity,
            value: self.value,
        }
    }
}

impl Default for CupertinoSliderState {
    fn default() -> Self {
        Self::new(0.0)
    }
}

/// Builder for a [`CupertinoSlider`].
#[derive(Debug, Clone, PartialEq)]
pub struct CupertinoSlider {
    value: f32,
    min: f32,
    max: f32,
    divisions: Option<u32>,
    disabled: bool,
    width: Option<f32>,
    label: Option<String>,
    active_color: Option<CupertinoDynamicColor>,
    thumb_color: CupertinoDynamicColor,
}

impl CupertinoSlider {
    /// Creates a continuous slider over `0.0..=1.0`.
    #[must_use]
    pub const fn new(value: f32) -> Self {
        Self {
            value,
            min: 0.0,
            max: 1.0,
            divisions: None,
            disabled: false,
            width: None,
            label: None,
            active_color: None,
            thumb_color: CupertinoColors::WHITE,
        }
    }

    /// Sets the value range.
    #[must_use]
    pub const fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// Restricts the slider to `divisions` discrete intervals.
    #[must_use]
    pub const fn divisions(mut self, divisions: u32) -> Self {
        self.divisions = Some(divisions);
        self
    }

    /// Disables the slider.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Sets a fixed control width in logical pixels.
    ///
    /// Without it the slider fills its parent, like Flutter's slider under
    /// tight constraints.
    #[must_use]
    pub const fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Overrides the colour of the filled (already-selected) portion
    /// of the track (Flutter's `activeColor`).
    ///
    /// Without it the active track follows the theme primary colour
    /// (`widget.activeColor ?? CupertinoTheme.of(context).primaryColor`,
    /// `slider.dart:282-284`), which is `ACTIVE_BLUE` in the default
    /// theme.
    #[must_use]
    pub const fn active_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.active_color = Some(color);
        self
    }

    /// Overrides the thumb colour (Flutter's `thumbColor`, default
    /// white, `slider.dart:88,218-221`).
    #[must_use]
    pub const fn thumb_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.thumb_color = color;
        self
    }

    /// Sets the accessibility label announced by assistive technology.
    ///
    /// Written onto the inner track entity's `AccessibilityNode` (the
    /// one Bevy's `Slider` widget requires, role `Slider`) at spawn;
    /// without it the node carries no label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Spawns the slider as a child of `parent`.
    ///
    /// Returns the root entity, which carries [`CupertinoSliderState`]; the
    /// inner track entity (its only child, built in `inner.rs`) carries
    /// Bevy's slider components and is the focus/pointer target for Bevy's
    /// observers.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        inner::spawn_slider(self, commands, parent, theme)
    }
}

impl Default for CupertinoSlider {
    fn default() -> Self {
        Self::new(0.0)
    }
}

/// Syncs the inner entity's semantics properties with the slider state.
///
/// Covers the numeric value and range, the percent value string, the numeric
/// step (Flutter's `describeSemanticsConfiguration`, `slider.dart:608-622`),
/// the text direction, and the disabled flag in both directions (WP-5/A-07).
/// The foundation sync publishes the node and derives the
/// Increment/Decrement/SetValue actions from the ranged role plus the
/// disabled state.
///
/// Writes only on divergence so an idle slider stays change-detection free.
pub(super) fn sync_slider_accessibility(
    mut properties: impl DerefMut<Target = bevy_ui_foundation::SemanticsProperties>,
    state: &CupertinoSliderState,
    rtl: bool,
) {
    use accesskit::TextDirection as AkTextDirection;
    let (lo_bound, hi_bound) = state.finite_bounds().unwrap_or((0.0, 0.0));
    let lo = f64::from(lo_bound);
    let hi = f64::from(hi_bound);
    let clamped_value = if state.value.is_finite() {
        state.value.clamp(lo_bound, hi_bound)
    } else {
        lo_bound
    };
    let value = f64::from(clamped_value);
    if properties.numeric_value != Some(value) {
        properties.numeric_value = Some(value);
    }
    if properties.numeric_min != Some(lo) {
        properties.numeric_min = Some(lo);
    }
    if properties.numeric_max != Some(hi) {
        properties.numeric_max = Some(hi);
    }
    let step = f64::from(state.semantic_step());
    if step.is_finite() && step > 0.0 {
        if properties.numeric_value_step != Some(step) {
            properties.numeric_value_step = Some(step);
        }
    } else if properties.numeric_value_step.is_some() {
        properties.numeric_value_step = None;
    }
    // Format only on a percent change: this sync runs every frame,
    // so compare the rounded percent against the cached label by
    // parsing it back (allocation-free) instead of formatting a
    // fresh `String` per slider per frame just for the comparison.
    let percent = crate::f32_to_i64((state.normalized_value() * 100.0).round());
    let cached_percent = properties
        .value
        .as_deref()
        .and_then(|value| value.strip_suffix('%'))
        .and_then(|digits| digits.parse::<i64>().ok());
    if cached_percent != Some(percent) {
        properties.value = Some(format!("{percent}%"));
    }
    let direction = if rtl {
        AkTextDirection::RightToLeft
    } else {
        AkTextDirection::LeftToRight
    };
    if properties.text_direction != Some(direction) {
        properties.text_direction = Some(direction);
    }
    if properties.is_disabled() != state.disabled {
        properties.disabled = Some(state.disabled);
    }
}

/// Syncs the inner entity's disabled surface: `InteractionDisabled`
/// and the `TabIndex(0)` stop follow runtime `disabled` flips. Only
/// transitions issue commands. Delegates to the shared toggleable
/// step context (inner-entity variant: the state lives on the root,
/// the focus surface on the inner track entity; no disabled dim,
/// like Flutter's slider). The halo arm stays off (and strips any
/// legacy marker): Flutter's slider paints no focus halo (CUP-21).
fn sync_slider_disabled_surface(
    inner: Entity,
    disabled: bool,
    has_disabled: bool,
    tab_index: Option<&TabIndex>,
    has_halo: bool,
    commands: &mut Commands,
) {
    let _ = super::shared::sync_toggleable_surface(
        commands,
        inner,
        disabled,
        has_disabled,
        None,
        false,
        tab_index,
        has_halo,
        false,
    );
}

/// Reconciles [`CupertinoSliderState`] (root) with Bevy's slider components
/// (inner entity).
///
/// `ControlledSync<f32>` is the last agreed value: whichever side moved
/// away from it is copied to the other side and the marker advances, so
/// a change is applied exactly once and never feeds back.
///
/// This covers the paths the observers cannot see — a host mutating
/// `CupertinoSliderState` directly (`set_value` on a `Mut` query item)
/// flows into `SliderValue`, and a host inserting `SliderValue` directly
/// flows into the Cupertino state (quantized, painted, emitted).
///
/// If both sides moved in the same frame to different values, Bevy's
/// `SliderValue` wins (it is the widget truth when the plugin is active).
///
/// Range and step fields edited on the Cupertino state are likewise
/// rewritten into `SliderRange`/`SliderStep` on the inner entity.
///
/// Width changes adopted by the selection width-sync system (which passes root
/// children to [`paint_slider`], painting nothing there because the root's
/// child is the inner entity, not a visual part) are repainted here
/// against the inner children.
///
/// The consensus is kept in *logical* space: a native `SliderValue`
/// is mirrored into logical space before reconciling (see
/// [`rtl::mirror_value`]), and an own-side win is mirrored back into
/// `SliderValue`.
///
/// A theme-direction flip is not a value change: the tracker records the
/// direction the native copy was last mirrored for, and a flip rewrites
/// `SliderValue` to the new mirror image on this pass (skipping the
/// reconcile for one frame) without touching the logical state or the
/// consensus.
///
/// This system also owns the inner entity's disabled surface:
/// `InteractionDisabled`, the `TabIndex(0)` stop, and the focus halo
/// follow runtime `disabled` flips (moved here from the deleted
/// direction-gate system, whose only remaining job was this sync).
///
/// Disabled sliders are frozen in both directions (matching the input
/// handlers): pending divergence applies once re-enabled, Bevy side
/// first.
///
/// Entities without a `SliderValue` (host removed it) keep the Cupertino
/// state authoritative and are left alone (the reconcile is skipped
/// entirely, so no marker advance and no `SliderValue` is resurrected).
///
/// While Bevy's `Slider` component is absent (a host-removed `Slider`,
/// pure-state usage), the native side is passed as `None`: the Cupertino
/// state leads.
#[allow(
    clippy::too_many_arguments,
    reason = "sync needs root state plus inner component queries"
)]
#[allow(
    clippy::too_many_lines,
    reason = "cohesive sync of value reconciliation, primary/scaffold refresh, disabled surface and accessibility"
)]
pub(super) fn sync_cupertino_slider_bevy_system(
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut sliders: Query<(
        Entity,
        &mut CupertinoSliderState,
        &mut ControlledSync<f32>,
        &mut CupertinoSliderSyncTracker,
        &Children,
    )>,
    inners: Query<
        (
            &Children,
            Option<&SliderValue>,
            Option<&SliderRange>,
            Option<&SliderStep>,
            Has<Slider>,
            Has<InteractionDisabled>,
            Option<&TabIndex>,
            Has<CupertinoFocusHalo>,
        ),
        With<CupertinoSliderInner>,
    >,
    mut parts: Query<PartVisuals<'_>>,
    thumb_parts: Query<&CupertinoControlPart>,
    mut inner_a11y: Query<&mut bevy_ui_foundation::SemanticsProperties, With<CupertinoSliderInner>>,
    mut commands: Commands,
) {
    let theme_changed = theme.as_ref().is_some_and(DetectChanges::is_changed);
    for (entity, mut state, mut sync, mut tracker, root_children) in &mut sliders {
        // WP-26-5/CUP-F02: direction resolves per slider through
        // the nearest scope governing it.
        let rtl = text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl();
        let Some((
            inner,
            (
                inner_children,
                slider_value,
                slider_range,
                slider_step,
                has_slider,
                has_disabled,
                tab_index,
                has_halo,
            ),
        )) = root_children
            .iter()
            .copied()
            .find_map(|child| inners.get(child).ok().map(|info| (child, info)))
        else {
            continue;
        };
        // Primary-colour refresh: a spawn-derived active colour
        // follows runtime `primary_color` changes (the copied
        // `CupertinoBgColor` binding alone would keep the old value).
        if theme_changed
            && state.active_color_from_theme
            && let Some(theme) = theme.as_deref()
            && state.active_color != theme.primary_color
        {
            state.active_color = theme.primary_color;
            paint_slider(inner_children, &state, rtl, &mut parts);
        }
        // Scaffold refresh: the solved track/thumb/shadow paints
        // derive from the scaffold colour, so a theme scaffold
        // change re-solves them (brightness flips re-resolve through
        // the bindings without this pass).
        let scaffold_changed = theme_changed
            && theme.as_deref().is_some_and(|theme| {
                state.scaffold_color != theme.scaffold_background_color
                    || state.resolved_scaffold != theme.resolved_scaffold_background_color()
            });
        if scaffold_changed && let Some(theme) = theme.as_deref() {
            state.scaffold_color = theme.scaffold_background_color;
            state.resolved_scaffold = theme.resolved_scaffold_background_color();
            paint_slider(inner_children, &state, rtl, &mut parts);
        }
        let repaint_needed = tracker.needs_repaint(&state);
        if repaint_needed {
            paint_slider(inner_children, &state, rtl, &mut parts);
            tracker.note_painted(&state);
        }
        let shadow_stale = scaffold_changed || repaint_needed;
        if shadow_stale
            && let Some(thumb) = inner_children.iter().copied().find(|child| {
                thumb_parts
                    .get(*child)
                    .is_ok_and(|part| *part == CupertinoControlPart::SliderThumb)
            })
        {
            let (shadow, border) = paint::slider_thumb_shadow_paint(&state);
            commands.entity(thumb).insert((shadow, border));
        }
        // Accessibility (value/percent/actions/disabled) follows the
        // state even while disabled freezes the value reconciliation.
        if let Ok(node) = inner_a11y.get_mut(inner) {
            sync_slider_accessibility(node, &state, rtl);
        }
        sync_slider_disabled_surface(
            inner,
            state.disabled,
            has_disabled,
            tab_index,
            has_halo,
            &mut commands,
        );
        // Direction flip: re-mirror the native copy under the new
        // direction and skip the reconcile for this pass (the queried
        // `SliderValue` is still in the old mirror space). The logical
        // value and consensus are untouched, so nothing emits.
        if tracker.last_rtl != rtl {
            tracker.last_rtl = rtl;
            if slider_value.is_some() {
                let native = mirror_value(state.value, state.min, state.max, rtl);
                commands.entity(inner).insert(SliderValue(native));
            }
            continue;
        }
        if state.disabled {
            continue;
        }
        if slider_range.is_some_and(|range| {
            range.start().total_cmp(&state.min) != std::cmp::Ordering::Equal
                || range.end().total_cmp(&state.max) != std::cmp::Ordering::Equal
        }) {
            commands
                .entity(inner)
                .insert(SliderRange::new(state.min, state.max));
        }
        let desired_step = state.keyboard_step();
        if slider_step
            .is_some_and(|step| step.0.total_cmp(&desired_step) != std::cmp::Ordering::Equal)
        {
            commands.entity(inner).insert(SliderStep(desired_step));
        }
        let Some(slider_value) = slider_value else {
            continue;
        };
        // Presence gate: after a host removed `Slider` (pure-state
        // usage) Bevy's input observers cannot act, so the native side
        // is absent for this pass and the Cupertino state leads. With
        // `Slider` present the native side is the `SliderValue`
        // mirrored into logical space. (`SliderValue` absent was
        // handled above by skipping.)
        let previous_own = state.value;
        let native_value = mirror_value(slider_value.0, state.min, state.max, rtl);
        let native = has_slider.then_some(&native_value);
        match reconcile(native, &previous_own, &mut sync) {
            // Bevy leads to a different value: apply it through the
            // Cupertino semantics (quantize, paint, emit only on a real
            // quantized change — handled inside the apply helper), then
            // re-adopt the quantized state as the consensus so a second
            // pass does not re-apply the corrected value and lose the
            // unquantized drag anchor.
            ControlledOutcome::Native(value)
                if value.total_cmp(&previous_own) != std::cmp::Ordering::Equal =>
            {
                let _ = apply_cupertino_slider_value(
                    entity,
                    inner,
                    value,
                    &mut state,
                    Some(inner_children),
                    rtl,
                    &mut parts,
                    &mut commands,
                    false,
                );
                sync.adopt(state.value);
            }
            // The own side leads (including the pure-state
            // `native == None` pass): mirror the own value into
            // `SliderValue`. No apply here — the value is already in the
            // state (the observer/pointer path that produced it already
            // painted and emitted exactly once). Both sides moving to
            // the same value reports `Unchanged` since WP-17/REA-01 and
            // needs no mirror: the native copy already holds that value.
            ControlledOutcome::Native(_) | ControlledOutcome::Own(_) => {
                let native = mirror_value(state.value, state.min, state.max, rtl);
                commands.entity(inner).insert(SliderValue(native));
            }
            ControlledOutcome::Unchanged(_) => {}
        }
    }
}

/// Advances discrete slider display-value animations, repainting the inner
/// visuals of every slider whose animation changed.
pub(super) fn step_cupertino_slider_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut sliders: Query<(Entity, &mut CupertinoSliderState, &Children)>,
    inners: Query<&Children, With<CupertinoSliderInner>>,
    mut parts: Query<PartVisuals<'_>>,
    ticker_gate: TickerGate,
) {
    let Some((dt, _global_reduced_motion)) =
        step_context(time.as_deref(), theme.as_deref(), motion.as_deref())
    else {
        return;
    };
    for (entity, mut state, root_children) in &mut sliders {
        // WP-26-5/CUP-F02: scoped reduced motion + direction.
        let reduced_motion = reduced_motion_scoped(
            entity,
            theme.as_deref(),
            motion.as_deref(),
            &scopes,
            &parents,
        );
        // `TickerMode` gate (WP-27-3/C-L16, WP-29-1/ANIM-15): accrue the
        // discrete display clock muted, write nothing until re-enabled.
        if !ticker_gate.allows(entity) {
            state.advance_muted(dt, reduced_motion);
            continue;
        }
        if state.advance(dt, reduced_motion)
            && let Some(inner_children) = root_children
                .iter()
                .copied()
                .find_map(|child| inners.get(child).ok())
        {
            paint_slider(
                inner_children,
                &state,
                text_direction_scoped(entity, theme.as_deref(), &scopes, &parents).is_rtl(),
                &mut parts,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CupertinoSliderState, sync_slider_accessibility};
    use bevy_ui_foundation::SemanticsProperties;

    #[test]
    fn discrete_quantize_at_max_stays_within_bounds() {
        let mut state = CupertinoSliderState::new(0.8);
        state.min = 0.1;
        state.max = 0.8;
        state.divisions = Some(7);
        let quantized = state.quantize(0.8);
        assert!(quantized.is_finite());
        assert!(quantized >= state.min && quantized <= state.max);
        assert!(quantized <= 0.8);
    }

    #[test]
    fn discrete_quantize_with_tiny_range_is_finite_and_in_bounds() {
        let mut state = CupertinoSliderState::new(0.0);
        state.min = 0.0;
        state.max = 1e-35;
        state.divisions = Some(u32::MAX);
        let quantized = state.quantize(state.max);
        assert!(quantized.is_finite());
        assert!(quantized >= state.min && quantized <= state.max);
    }

    #[test]
    fn nan_bounds_do_not_panic_and_stay_finite() {
        let mut state = CupertinoSliderState::new(0.0);
        state.min = f32::NAN;
        state.max = f32::NAN;
        state.value = f32::NAN;
        state.divisions = Some(7);

        let quantized = state.quantize(0.5);
        assert!(quantized.is_finite());
        assert_eq!(quantized, 0.0);

        let returned = state.set_value(0.5);
        assert!(returned.is_finite());
        assert!(state.value.is_finite());
        assert!(state.drag_position.is_finite());

        assert!(state.normalized_value().is_finite());
        assert_eq!(state.normalized_value(), 0.0);
        assert!(state.normalized_display_value().is_finite());
        assert_eq!(state.normalized_display_value(), 0.0);

        let mut properties = SemanticsProperties::default();
        sync_slider_accessibility(&mut properties, &state, false);
        assert!(properties.numeric_value.is_some_and(f64::is_finite));
        assert!(properties.numeric_min.is_some_and(f64::is_finite));
        assert!(properties.numeric_max.is_some_and(f64::is_finite));
    }

    #[test]
    fn cupertino_slider_survives_nan_bounds_and_value() {
        let mut state = CupertinoSliderState::new(0.5);
        state.min = f32::NAN;
        state.max = f32::NAN;
        state.value = f32::NAN;
        assert!(state.normalized_value().is_finite());
        assert_eq!(state.normalized_value(), 0.0);
        let quantized = state.quantize(0.5);
        assert!(quantized.is_finite());
        let returned = state.set_value(0.5);
        assert!(returned.is_finite());
        assert!(state.value.is_finite());
        assert!(state.drag_position.is_finite());
    }
}

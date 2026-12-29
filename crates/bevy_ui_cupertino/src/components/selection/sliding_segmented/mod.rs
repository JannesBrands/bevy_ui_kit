//! Cupertino sliding segmented control with a sliding thumb.
//!
//! [`CupertinoSlidingSegmentedControl`] is the builder; the runtime state
//! lives in [`CupertinoSlidingSegmentedControlState`]. This file owns the
//! geometry helpers and the thumb/content spring simulations, the
//! `observers` submodule handles pointer and keyboard input, and `paint`
//! draws the thumb, separators, and segment content.

use super::segmented_shared::{
    CupertinoSegmentLabels, CupertinoSegmentedChanged, apply_segment_focus_or_disabled,
    approximate_label_intrinsic_width, blended_against_backdrop_dynamic, collect_segment_items,
    exact_against_backdrop_dynamic, index_of_segment_value, segment_changed_event,
    segment_semantics_properties, segment_tab_stop_index, segment_values_and_selected,
    selected_segment_value, solved_against_backdrop_dynamic,
};
use super::shared::CupertinoControlPart;
use crate::foundation::KeyboardScrollExempt;
use crate::foundation::UiOpacity;
use crate::foundation::motion::{SpringScalar, TimedCurve};
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::theme::{CupertinoBgColor, CupertinoTextColor, CupertinoThemeData};
use crate::usize_to_f32;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{BackgroundColor, Text, TextColor, Visibility};
use bevy::text::{FontSize, Justify, LetterSpacing, LineHeight, TextFont, TextLayout};
use bevy::ui::{
    AlignItems, BorderRadius, BoxShadow, Checked, FlexDirection, InteractionDisabled,
    JustifyContent, Node, Outline, Overflow, PositionType, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::{RadioButton as UiRadioButton, RadioGroup as UiRadioGroup};
use bevy_ui_foundation::flutter_box_shadow;

mod observers;
mod paint;

pub(super) use observers::step_cupertino_sliding_segment_system;
use observers::{
    on_sliding_segment_activate, on_sliding_segment_cancel, on_sliding_segment_drag,
    on_sliding_segment_drag_end, on_sliding_segment_focused_input,
    on_sliding_segment_group_value_change, on_sliding_segment_press, on_sliding_segment_release,
};
pub(super) use paint::{SlidingSegmentContentVisuals, paint_sliding_segments};
pub use paint::{
    SlidingSegmentMeasureProbe, SlidingSegmentPulse, SlidingSegmentThumbSpring,
    sliding_segment_momentary_pulse,
};
use paint::{settled_opacity_tween, sliding_segment_spring};

/// Corner radius of a [`CupertinoSlidingSegmentedControl`] track
/// (`_kCornerRadius`).
pub const SLIDING_SEGMENTED_RADIUS_DP: f32 = 9.0;

/// Corner radius of the sliding thumb (`_kThumbRadius`).
pub const SLIDING_SEGMENTED_THUMB_RADIUS_DP: f32 = 7.0;

/// Horizontal inset of the sliding thumb (`_kThumbInsets`).
pub const SLIDING_SEGMENTED_THUMB_INSET_DP: f32 = 1.0;

/// Horizontal padding between the sliding track and its segments
/// (`_kHorizontalItemPadding`).
pub const SLIDING_SEGMENTED_PADDING_DP: f32 = 3.0;

/// Minimum height of a [`CupertinoSlidingSegmentedControl`]:
/// 28 dp content plus 2 dp vertical padding on each side
/// (`_kMinSegmentedControlHeight` + `_kHorizontalItemPadding` vertical).
pub const SLIDING_SEGMENTED_MIN_HEIGHT_DP: f32 = 32.0;

/// Vertical padding of the sliding control (`_kHorizontalItemPadding`).
pub const SLIDING_SEGMENTED_VERTICAL_PADDING_DP: f32 = 2.0;

/// Separator colour (`_kSeparatorColor`, `0x4D8E8E93`).
pub const SLIDING_SEGMENTED_SEPARATOR_COLOR: Color = Color::srgba_u8(0x8E, 0x8E, 0x93, 0x4D);

/// Separator width in logical pixels (`_kSeparatorWidth`, 1 dp).
pub const SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP: f32 = 1.0;

/// Vertical inset of each separator (`_kSeparatorInset`, 5 dp).
pub const SLIDING_SEGMENTED_SEPARATOR_INSET_DP: f32 = 5.0;

/// Minimum horizontal padding inside a segment (`_kSegmentMinPadding`).
pub const SLIDING_SEGMENTED_MIN_PADDING_DP: f32 = 10.0;

/// Squared Y-distance threshold for aborting a pressed-segment
/// selection (`_kTouchYDistanceThreshold` = 50^2).
pub const SLIDING_SEGMENTED_TOUCH_Y_DISTANCE_THRESHOLD: f32 = 50.0 * 50.0;

/// Disabled segment content colour (`_kDisabledContentColor`):
/// `(122, 122, 122)` at alpha 115.
pub const SLIDING_SEGMENTED_DISABLED_CONTENT_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::new(Color::srgba_u8(122, 122, 122, 115));

/// Default thumb colour (`_kThumbColor`): white light, `0xFF636366` dark.
pub const SLIDING_SEGMENTED_DEFAULT_THUMB_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(
        Color::srgba_u8(255, 255, 255, 255),
        Color::srgba_u8(0x63, 0x63, 0x66, 255),
    );

/// Duration of Flutter's sliding-thumb spring controller
/// (`_kSpringAnimationDuration`, 412 ms). The thumb itself is driven by the
/// spring below, which settles in roughly this time.
pub const SLIDING_SEGMENTED_ANIMATION_SECS: f32 = 0.412;

/// Stiffness of the sliding-segment thumb spring (`503.551`, mass 1).
pub const SLIDING_SEGMENTED_SPRING_STIFFNESS: f32 = 503.551;

/// Damping of the sliding-segment thumb spring (`44.8799`, mass 1; exactly
/// critically damped against the stiffness above).
pub const SLIDING_SEGMENTED_SPRING_DAMPING: f32 = 44.8799;

/// Scale the sliding thumb shrinks to while pressed (`_kMinThumbScale`).
pub const SLIDING_SEGMENTED_PRESSED_SCALE: f32 = 0.95;

/// Default width in logical pixels for a [`CupertinoSlidingSegmentedControl`].
///
/// Used as the initial state width before layout resolves and in headless harnesses
/// without a UI layout pass. The spawned node width is `Auto` unless
/// [`CupertinoSlidingSegmentedControl::width`] is set.
pub const SLIDING_SEGMENTED_DEFAULT_WIDTH_DP: f32 = 176.0;

/// Font size of a sliding segment label (`_kFontSize`, 13 dp).
pub const SLIDING_SEGMENTED_FONT_DP: f32 = 13.0;

/// Font weight of an unhighlighted sliding segment (`_kFontWeight`, w500).
pub const SLIDING_SEGMENTED_FONT_WEIGHT: u16 = 500;

/// Font weight of the highlighted sliding segment (w600).
pub const SLIDING_SEGMENTED_HIGHLIGHTED_FONT_WEIGHT: u16 = 600;

/// Minimum opacity of a pressed unhighlighted segment's content
/// (`_kContentPressedMinOpacity`, 0.2 — `sliding_segmented_control.dart:70-74`).
pub const SLIDING_SEGMENTED_CONTENT_PRESSED_MIN_OPACITY: f32 = 0.2;

/// Duration of the pressed-content opacity fade and the highlight
/// press-scale controller (`_kOpacityAnimationDuration`, 470 ms —
/// `sliding_segmented_control.dart:98`).
pub const SLIDING_SEGMENTED_OPACITY_ANIMATION_SECS: f32 = 0.470;

/// Duration of the highlight weight animation (200 ms).
///
/// Flutter's `AnimatedDefaultTextStyle` lerps the segment weight
/// between w500 and w600 over `_kHighlightAnimationDuration` with
/// `Curves.ease` (`sliding_segmented_control.dart:100,205-214`).
pub const SLIDING_SEGMENTED_WEIGHT_ANIMATION_SECS: f32 = 0.200;

/// Peak content scale of a momentary press
/// (`_kMaxThumbScaleForMomentary`, 1.05 —
/// `sliding_segmented_control.dart:55-57`).
pub const SLIDING_SEGMENTED_MOMENTARY_MAX_SCALE: f32 = 1.05;
/// Runtime state of a [`CupertinoSlidingSegmentedControl`].
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "state flags mirror Flutter's independent sliding-segmented properties and drag lifecycle"
)]
pub struct CupertinoSlidingSegmentedControlState {
    /// Application values in visual order.
    pub values: Vec<u32>,
    /// Index of the selected value, or `None` for no selection
    /// (Flutter's null `groupValue`: no thumb paints).
    pub selected_index: Option<usize>,
    /// Whether the control ignores input.
    pub disabled: bool,
    /// Values of individually disabled segments (Flutter's
    /// `disabledChildren`): not selectable by gesture, still
    /// selectable programmatically, painted with the disabled
    /// content colour.
    pub disabled_children: Vec<u32>,
    /// Momentary mode (Flutter's `isMomentary`): activations emit
    /// events without a persistent selection and no thumb paints.
    pub is_momentary: bool,
    /// Proportional segment widths from content (Flutter's
    /// `proportionalWidth`); equal widths when false.
    pub proportional_width: bool,
    /// Content widths per segment including the 2 × 10 dp minimum
    /// padding: spawn-time scaled approximation (13 dp × text scale at
    /// ~0.55 advance per char) refined from measured label text
    /// layouts and updated when the effective text scale changes
    /// (CUP-16/17).
    pub label_widths: Vec<f32>,
    /// Whether the control's horizontal width is tight (authored via
    /// [`CupertinoSlidingSegmentedControl::width`] or derived from the
    /// resolved layout width exceeding the intrinsic content width)
    /// rather than shrink-wrapping under loose constraints (CUP-16/17).
    pub width_is_tight: bool,
    /// Whether the laid-out width resolved *narrower* than the
    /// intrinsic total (a loose parent clamped the control): widths
    /// then scale down to the available share like Flutter's clamp
    /// under loose constraints, instead of overflowing the parent.
    pub width_is_clamped: bool,
    /// Parent content width the clamped widths scale to (the
    /// parent's content-box width minus track padding and
    /// separators), recorded by the width sync while clamped so
    /// the share derives from the parent constraint — a stable
    /// fixed point — instead of the adopted root width, whose
    /// layout rounding would spiral the widths down frame by frame.
    /// `0.0` while not clamped.
    pub clamped_available_width: f32,
    /// Whether [`Self::width`] was authored through
    /// [`CupertinoSlidingSegmentedControl::width`] (kept tight even if
    /// the laid-out width is below the intrinsic sum; CUP-16/17).
    pub width_is_authored: bool,
    /// Thumb colour (Flutter's `thumbColor`).
    pub thumb_color: CupertinoDynamicColor,
    /// Track background colour (Flutter's `backgroundColor`), or
    /// `None` for no background paint.
    pub background_color: Option<CupertinoDynamicColor>,
    /// Whether the current drag started on the highlighted segment
    /// (Flutter's `_startedOnSelectedSegment`); `None` when idle.
    /// Only then does a drag move the highlight.
    pub started_on_selected: Option<bool>,
    /// Whether the current drag started on a disabled segment
    /// (Flutter's `_startedOnDisabledSegment`): drags are ignored.
    pub started_on_disabled: bool,
    /// Segment currently pressed (pointer down on it), for the
    /// non-thumb-drag tap path and momentary feedback.
    pub pressed_index: Option<usize>,
    /// Laid-out control width in logical pixels.
    ///
    /// Starts at [`SLIDING_SEGMENTED_DEFAULT_WIDTH_DP`] (or the authored
    /// [`CupertinoSlidingSegmentedControl::width`]) and follows the root's
    /// resolved layout width once the UI has been laid out.
    pub width: f32,
    /// Spring simulation driving the thumb rect (left + width).
    pub thumb_spring: SlidingSegmentThumbSpring,
    /// Spring driving the thumb press scale (`1.0` rest, `0.95` pressed),
    /// using the same Flutter spring parameters.
    pub thumb_scale: SpringScalar,
    /// Whether a pointer drag is in flight (any press held).
    pub dragging: bool,
    /// Segment index under the pointer while dragging (visual order
    /// already RTL-mirrored by the observers).
    pub drag_index: usize,
    /// Whether the pointer is currently held on the control (press scale).
    pub pressed: bool,
    /// Authored minimum control height in logical pixels (the thumb and
    /// separator geometry derives its insets from the resolved height;
    /// default 32 dp). The root node grows past this floor with taller
    /// scaled labels (CUP-19).
    pub height: f32,
    /// Laid-out root height adopted from `ComputedNode` (`0.0` until
    /// layout resolves; the paint uses [`Self::control_height`]).
    pub laid_out_height: f32,
    /// Enabled segment content colour: the inherited ambient text
    /// colour (theme `text` style colour at spawn, refreshed by the
    /// step system), mirroring Flutter's `null` enabled colour that
    /// resolves through the `DefaultTextStyle`
    /// (`sliding_segmented_control.dart:212`).
    pub content_color: CupertinoDynamicColor,
    /// Per-segment pressed-content opacity tweens (parallel to
    /// `values`): `1.0` at rest, easing to
    /// [`SLIDING_SEGMENTED_CONTENT_PRESSED_MIN_OPACITY`] over
    /// [`SLIDING_SEGMENTED_OPACITY_ANIMATION_SECS`] while the segment
    /// is pressed-but-unhighlighted (Flutter's `AnimatedOpacity`).
    pub content_opacities: Vec<TimedCurve>,
    /// Per-segment content press-scale springs (parallel to
    /// `values`), using the thumb spring parameters: `0.95` while
    /// the highlighted segment is thumb-dragged or `1.0` at rest
    /// (Flutter's per-segment `ScaleTransition`; momentary presses
    /// step the pulse sequence in [`Self::content_pulses`] and mirror
    /// its current scale into this spring's `value`).
    pub content_scales: Vec<SpringScalar>,
    /// Per-segment momentary press pulses (parallel to `values`),
    /// mirroring Flutter's `TweenSequence` pressure pulse
    /// (`sliding_segmented_control.dart:157-178`).
    pub content_pulses: Vec<SlidingSegmentPulse>,
    /// Per-segment highlight weight tweens (parallel to `values`):
    /// w500 at rest, w600 while highlighted, easing between the two
    /// over [`SLIDING_SEGMENTED_WEIGHT_ANIMATION_SECS`] (Flutter's
    /// `AnimatedDefaultTextStyle` weight lerp,
    /// `sliding_segmented_control.dart:205-214`). Settled tweens
    /// write nothing at rest, so the step stays idle.
    pub content_weights: Vec<TimedCurve>,
    /// Per-separator opacity tweens (one per boundary): `1.0` at
    /// rest, easing to `0.0` over the full
    /// [`SLIDING_SEGMENTED_ANIMATION_SECS`] duration while either
    /// neighbour is highlighted (Flutter's separator controller
    /// explicit-duration `animateTo`, which does not scale
    /// `Curves.ease` durations by remaining fraction; CUP-62).
    pub separator_opacities: Vec<TimedCurve>,
    /// Theme scaffold colour the translucent track/separator/disabled
    /// colours are solved against at paint time; refreshed by the
    /// step system on scaffold changes.
    pub(super) scaffold_color: CupertinoDynamicColor,
    /// Momentary-mode dedup token (re-audit C-03, F-16/WP-26-10).
    ///
    /// Set when the release/finish observer emits a momentary tap, so a
    /// click `ValueChange<Entity>` proposal paired with that same press
    /// (delivered after the release by a synthetic dispatcher) is swallowed
    /// instead of firing a second `CupertinoSegmentedChanged`.
    ///
    /// Its lifetime is bound to the press cycle (the WP-23-6 switch-arena
    /// pattern): cleared by `PointerDragEnd` (an outside release commits
    /// there and no click follows), by cancel, by the next press, when
    /// consumed by the paired proposal, and by an idle step pass with no
    /// press open. It is never cleared by a held release alone in a way that
    /// could eat a later keyboard/semantic activation: the `Activate`
    /// observer does not consult it at all, and a `RadioButton` emits no
    /// automatic `Activate`, so every `Activate` reaching the control is
    /// genuine.
    pub momentary_press_emitted: bool,
}

impl CupertinoSlidingSegmentedControlState {
    /// Per-segment content widths in logical pixels: equal shares of
    /// the inner width (minus separators) by default, or the label
    /// widths scaled to fill the inner width when proportional
    /// (Flutter `_getChildWidths`, `sliding_segmented_control.dart:1248-1291`).
    #[must_use]
    pub fn segment_widths(&self) -> Vec<f32> {
        let count = self.values.len().max(1);
        (0..count)
            .map(|index| self.segment_width_at(index))
            .collect()
    }

    /// Inner width available to segments at the control's laid-out width
    /// (control width minus track padding and separators), computed on
    /// the fly — the paint and hit-test paths call the per-index
    /// accessors below per segment (and per separator), so none of them
    /// may allocate the full widths vector the way
    /// [`Self::segment_widths`] does.
    fn segment_available_width(&self) -> f32 {
        let count = self.values.len().max(1);
        let separators = usize_to_f32(count - 1) * SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP;
        (2.0f32.mul_add(-SLIDING_SEGMENTED_PADDING_DP, self.width) - separators).max(0.0)
    }

    /// Resolved control height for thumb/separator geometry: the adopted
    /// laid-out height when available, never below the authored floor
    /// (CUP-19).
    #[must_use]
    pub fn control_height(&self) -> f32 {
        if self.laid_out_height.is_finite() && self.laid_out_height > 0.0 {
            self.laid_out_height.max(self.height)
        } else {
            self.height
        }
    }

    /// Widest intrinsic segment width (label width + 2 × min padding),
    /// used by the equal-width mode's intrinsic basis (`_getMaxChildWidth`,
    /// `sliding_segmented_control.dart:1233-1245`).
    fn widest_intrinsic_width(&self) -> f32 {
        self.label_widths.iter().copied().fold(0.0_f32, f32::max)
    }

    /// Width of one segment in logical pixels (equal mode: the intrinsic
    /// share; proportional mode: the first segment's clamped width).
    #[must_use]
    pub fn segment_width(&self) -> f32 {
        self.segment_width_at(0)
    }

    /// Width of segment `index`, computed on the fly without
    /// allocating the widths vector.
    ///
    /// Mirrors Flutter's `_getChildWidths`/`_getMaxChildWidth`
    /// (`sliding_segmented_control.dart:1233-1291`):
    ///
    /// * equal mode: the available share when the width is tight, else
    ///   the widest intrinsic width uncapped — under loose constraints
    ///   the laid-out width is the *result* of the intrinsic widths,
    ///   never an incoming max-width constraint, so capping at the
    ///   adopted-width share shrinks every segment onto its own
    ///   laid-out width frame after frame;
    /// * proportional mode: each intrinsic width scaled by
    ///   `clamp(totalWidth, allowedMinWidth, allowedMaxWidth) / totalWidth`
    ///   when tight (both bounds equal the available width), and the
    ///   intrinsic widths unscaled when loose, for the same reason.
    #[must_use]
    pub fn segment_width_at(&self, index: usize) -> f32 {
        let count = self.values.len().max(1);
        if index >= count {
            return 0.0;
        }
        let available = self.segment_available_width();
        if self.proportional_width && self.label_widths.len() == self.values.len() {
            let total: f32 = self.label_widths.iter().sum();
            if total > 0.0 {
                if !self.width_is_tight && !self.width_is_clamped {
                    return self.label_widths[index];
                }
                // Tight or clamped: both allowed bounds are the
                // available width, so the intrinsic total scales to
                // fit it exactly (the parent-derived available width
                // while clamped, the adopted width while tight).
                let effective_available =
                    if self.width_is_clamped && self.clamped_available_width > 0.0 {
                        self.clamped_available_width
                    } else {
                        available
                    };
                return self.label_widths[index] * (effective_available / total);
            }
        }
        if self.width_is_tight || self.width_is_clamped {
            let effective_available = if self.width_is_clamped && self.clamped_available_width > 0.0
            {
                self.clamped_available_width
            } else {
                available
            };
            return effective_available / usize_to_f32(count);
        }
        let widest = self.widest_intrinsic_width();
        if widest > 0.0 {
            widest
        } else {
            available / usize_to_f32(count)
        }
    }

    /// Visual left edge of segment `index`'s content box (LTR order).
    #[must_use]
    pub fn segment_left(&self, index: usize) -> f32 {
        let mut before = 0.0f32;
        for candidate in 0..index {
            before += self.segment_width_at(candidate);
        }
        usize_to_f32(index).mul_add(
            SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP,
            before + SLIDING_SEGMENTED_PADDING_DP,
        )
    }

    /// Thumb left position for an index (LTR).
    #[must_use]
    pub fn thumb_target_for(&self, index: usize) -> f32 {
        self.segment_left(index) - SLIDING_SEGMENTED_THUMB_INSET_DP
    }

    /// Thumb left position for an index, mirrored in RTL (Flutter
    /// reverses the children and mirrors `highlightedIndex`,
    /// `sliding_segmented_control.dart:925-962`).
    #[must_use]
    pub fn thumb_target_for_rtl(&self, index: usize, rtl: bool) -> f32 {
        let left = self.thumb_target_for(index);
        if rtl {
            self.width - left - self.thumb_width_for(index)
        } else {
            left
        }
    }

    /// Thumb width for segment `index`: its width plus the insets.
    #[must_use]
    pub fn thumb_width_for(&self, index: usize) -> f32 {
        self.segment_width_at(index)
            .mul_add(1.0, 2.0 * SLIDING_SEGMENTED_THUMB_INSET_DP)
            .max(0.0)
    }

    /// Thumb width of the highlighted segment (first when none).
    #[must_use]
    pub fn thumb_width(&self) -> f32 {
        self.highlighted_index().map_or_else(
            || {
                self.segment_width_at(0)
                    .mul_add(1.0, 2.0 * SLIDING_SEGMENTED_THUMB_INSET_DP)
            },
            |index| self.thumb_width_for(index),
        )
    }

    /// Whether a thumb drag is in flight (Flutter's `isThumbDragging`):
    /// the drag started on the highlighted segment and not on a
    /// disabled one. Only then does dragging move the highlight.
    #[must_use]
    pub const fn is_thumb_dragging(&self) -> bool {
        matches!(self.started_on_selected, Some(true)) && !self.started_on_disabled
    }

    /// Index under an x position inside the control (LTR visual order).
    #[must_use]
    pub fn index_at_x(&self, x: f32) -> usize {
        self.index_at_visual_x(x, false)
    }

    /// Index under an x position, mirroring the visual index in RTL
    /// (`segmentForXPosition`, `sliding_segmented_control.dart:657-673`).
    #[must_use]
    pub fn index_at_x_rtl(&self, x: f32, rtl: bool) -> usize {
        self.index_at_visual_x(x, rtl)
    }

    /// Resolves an x position to the logical segment index under it, walking
    /// the segments in visual order so RTL positions hit the mirrored slots.
    fn index_at_visual_x(&self, x: f32, rtl: bool) -> usize {
        let count = self.values.len();
        if count == 0 {
            return 0;
        }
        let mut start = SLIDING_SEGMENTED_PADDING_DP;
        for visual_slot in 0..count {
            let logical = if rtl {
                count - 1 - visual_slot
            } else {
                visual_slot
            };
            let width = self.segment_width_at(logical);
            if x < start + width {
                return logical;
            }
            start += width + SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP;
        }
        if rtl { 0 } else { count - 1 }
    }

    /// Returns `true` when `value` may not be selected by gesture.
    #[must_use]
    pub fn is_segment_disabled(&self, value: u32) -> bool {
        self.disabled || self.disabled_children.contains(&value)
    }

    /// Selected application value.
    #[must_use]
    pub fn selected_value(&self) -> Option<u32> {
        selected_segment_value(&self.values, self.selected_index)
    }

    /// Selects by index and reports whether the index changed.
    pub fn select_index(&mut self, index: usize) -> bool {
        if index >= self.values.len() || self.selected_index == Some(index) {
            return false;
        }
        self.selected_index = Some(index);
        // Retarget the spring from the current rect/velocity (no jump).
        // The spring is geometry-only (LTR lefts); RTL mirroring is a
        // spawn-time layout property of the segment row, and the thumb
        // paint mirrors by `rtl` at paint time.
        self.retarget_thumb();
        true
    }

    /// Clears the selection (null `groupValue`) and reports whether
    /// it changed; the thumb collapses to zero width.
    pub fn clear_selection(&mut self) -> bool {
        if self.selected_index.is_none() {
            return false;
        }
        self.selected_index = None;
        self.retarget_thumb();
        true
    }

    /// Retargets the thumb spring at the highlighted rect (after a
    /// width/selection change), keeping the current rect and resetting
    /// the velocity to zero (Flutter restarts its spring simulation with
    /// `animateWith`, CUP-61). With no highlight (or in momentary mode)
    /// the thumb collapses to zero width.
    pub fn retarget_thumb(&mut self) {
        if self.is_momentary {
            let left = self.thumb_spring.left_value();
            self.thumb_spring.set_target(left, 0.0);
            return;
        }
        if let Some(index) = self.highlighted_index() {
            let target = self.thumb_target_for(index);
            let width = self.thumb_width_for(index);
            self.thumb_spring.set_target(target, width);
        } else {
            let left = self.thumb_spring.left_value();
            self.thumb_spring.set_target(left, 0.0);
        }
    }

    /// Segment index currently emphasised: the drag highlight while
    /// thumb-dragging, otherwise the committed selection (`None`
    /// paints no thumb and no emphasis).
    #[must_use]
    pub const fn highlighted_index(&self) -> Option<usize> {
        if self.is_thumb_dragging() {
            Some(self.drag_index)
        } else {
            self.selected_index
        }
    }

    /// Current pressed-content opacity of segment `index` (`1.0` when
    /// the index has no tween, e.g. a hand-built state).
    #[must_use]
    pub fn content_opacity_at(&self, index: usize) -> f32 {
        self.content_opacities
            .get(index)
            .map_or(1.0, TimedCurve::value)
    }

    /// Current content press-scale of segment `index` (`1.0` when the
    /// index has no spring).
    #[must_use]
    pub fn content_scale_at(&self, index: usize) -> f32 {
        self.content_scales
            .get(index)
            .map_or(1.0, |spring| spring.value)
    }

    /// Highlight-weight target of segment `index`: w600 while the
    /// segment is highlighted (and not momentary), w500 otherwise
    /// (Flutter's `shouldHighlightContent`,
    /// `sliding_segmented_control.dart:128,208-210`).
    fn content_weight_target(&self, index: usize) -> f32 {
        if self.highlighted_index() == Some(index) && !self.is_momentary {
            f32::from(SLIDING_SEGMENTED_HIGHLIGHTED_FONT_WEIGHT)
        } else {
            f32::from(SLIDING_SEGMENTED_FONT_WEIGHT)
        }
    }

    /// Current highlight weight of segment `index` as a `FontWeight`
    /// value (rounded from the tween; the instantaneous target when
    /// the index has no tween, e.g. a hand-built state).
    #[must_use]
    pub fn content_weight_at(&self, index: usize) -> u16 {
        let value = self
            .content_weights
            .get(index)
            .map_or_else(|| self.content_weight_target(index), TimedCurve::value);
        let rounded = value.round();
        if rounded.is_finite() && rounded > 0.0 {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "rounded and clamped into the 1..=1000 FontWeight range below"
            )]
            let weight = rounded.min(1000.0) as u16;
            weight.max(1)
        } else {
            SLIDING_SEGMENTED_FONT_WEIGHT
        }
    }

    /// Current fade opacity of separator `index` (the boundary after
    /// segment `index`; `1.0` when the index has no tween).
    #[must_use]
    pub fn separator_opacity_at(&self, index: usize) -> f32 {
        self.separator_opacities
            .get(index)
            .map_or(1.0, TimedCurve::value)
    }

    /// Opacity target of segment `index` (Flutter's
    /// `shouldFadeoutContent`: pressed, unhighlighted, enabled,
    /// non-momentary — `sliding_segmented_control.dart:126`).
    fn content_fade_target(&self, index: usize) -> f32 {
        let enabled = self
            .values
            .get(index)
            .is_some_and(|value| !self.is_segment_disabled(*value));
        if self.pressed_index == Some(index)
            && self.highlighted_index() != Some(index)
            && enabled
            && !self.is_momentary
        {
            SLIDING_SEGMENTED_CONTENT_PRESSED_MIN_OPACITY
        } else {
            1.0
        }
    }

    /// Whether segment `index` scales its content (Flutter's
    /// `shouldScaleContent`: pressed and enabled, either highlighted
    /// while thumb-dragging or any momentary press —
    /// `sliding_segmented_control.dart:127`).
    fn should_scale_content(&self, index: usize) -> bool {
        let enabled = self
            .values
            .get(index)
            .is_some_and(|value| !self.is_segment_disabled(*value));
        let thumb_dragging = self.highlighted_index() == Some(index) && self.is_thumb_dragging();
        self.pressed_index == Some(index) && enabled && (thumb_dragging || self.is_momentary)
    }

    /// Opacity target of separator `index`: faded while either
    /// neighbouring segment is highlighted
    /// (`sliding_segmented_control.dart:239,868`).
    fn separator_fade_target(&self, index: usize) -> f32 {
        let highlighted = self.highlighted_index();
        if highlighted == Some(index) || highlighted == Some(index + 1) {
            0.0
        } else {
            1.0
        }
    }

    /// Advances the thumb spring, press-scale spring, per-segment
    /// content scale springs, and the content/separator opacity
    /// tweens, returning whether anything changed (so the step system
    /// repaints only while animating).
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        let thumb_changed = self.thumb_spring.step(dt_secs, reduced_motion);
        let scale_changed = self.thumb_scale.step(dt_secs, reduced_motion);
        let mut changed = thumb_changed || scale_changed;
        // Targets are computed inline per index (no per-call `Vec`
        // allocation, settled or not): each helper reads immutable
        // state first, then the matching spring/tween is borrowed
        // mutably — the two borrows never overlap.
        for index in 0..self.content_scales.len() {
            let should_scale = self.should_scale_content(index);
            if self.is_momentary {
                changed |=
                    self.advance_momentary_scale(index, should_scale, dt_secs, reduced_motion);
            } else {
                let target = if should_scale {
                    SLIDING_SEGMENTED_PRESSED_SCALE
                } else {
                    1.0
                };
                let spring = &mut self.content_scales[index];
                if (spring.target - target).abs() > f32::EPSILON {
                    spring.set_target_from_rest(target);
                }
                changed |= spring.step(dt_secs, reduced_motion);
            }
        }
        for index in 0..self.content_opacities.len() {
            let target = self.content_fade_target(index);
            let tween = &mut self.content_opacities[index];
            if !tween.targets_same(target) {
                // Implicit-widget semantics: a full-duration restart
                // from the current opacity (Flutter `AnimatedOpacity`).
                tween.set_target(target);
            }
            changed |= tween.step(dt_secs, reduced_motion);
        }
        for index in 0..self.separator_opacities.len() {
            let target = self.separator_fade_target(index);
            let tween = &mut self.separator_opacities[index];
            if !tween.targets_same(target) {
                // Controller semantics: Flutter's explicit-duration
                // `animateTo` ignores the remaining fraction and always
                // runs the full 412 ms duration (CUP-62).
                tween.set_target(target);
            }
            changed |= tween.step(dt_secs, reduced_motion);
        }
        // Highlight weight (Flutter's `AnimatedDefaultTextStyle`
        // lerp): implicit-widget semantics — a full-duration restart
        // from the current weight on highlight change.
        for index in 0..self.content_weights.len() {
            let target = self.content_weight_target(index);
            let tween = &mut self.content_weights[index];
            if !tween.targets_same(target) {
                tween.set_target(target);
            }
            changed |= tween.step(dt_secs, reduced_motion);
        }
        changed
    }

    /// Advances one momentary segment's `TweenSequence` press pulse or
    /// its return-to-rest scale spring (`shouldScaleContent` false).
    fn advance_momentary_scale(
        &mut self,
        index: usize,
        should_scale: bool,
        dt_secs: f32,
        reduced_motion: bool,
    ) -> bool {
        let previous = self
            .content_scales
            .get(index)
            .map_or(1.0, |spring| spring.value);
        if should_scale {
            let Some(pulse) = self.content_pulses.get_mut(index) else {
                return false;
            };
            if !pulse.active {
                pulse.restart(previous);
            }
            let _ = pulse.progress.step(dt_secs, reduced_motion);
            let value = sliding_segment_momentary_pulse(pulse.start_scale, pulse.progress.value);
            if let Some(spring) = self.content_scales.get_mut(index) {
                spring.value = value;
                spring.target = value;
                spring.velocity = 0.0;
            }
            return (value - previous).abs() > f32::EPSILON;
        }
        if let Some(pulse) = self.content_pulses.get_mut(index)
            && pulse.active
        {
            pulse.active = false;
            let mut spring = sliding_segment_spring(previous);
            spring.set_target_from_rest(1.0);
            if let Some(slot) = self.content_scales.get_mut(index) {
                *slot = spring;
            }
            return self
                .content_scales
                .get_mut(index)
                .is_some_and(|slot| slot.step(dt_secs, reduced_motion));
        }
        let Some(spring) = self.content_scales.get_mut(index) else {
            return false;
        };
        if (spring.target - 1.0).abs() > f32::EPSILON {
            spring.set_target_from_rest(1.0);
        }
        spring.step(dt_secs, reduced_motion)
    }

    /// Selects by value and reports whether the index changed.
    pub fn select_value(&mut self, value: u32) -> bool {
        let Some(index) = index_of_segment_value(&self.values, value) else {
            return false;
        };
        self.select_index(index)
    }

    /// Builds the semantic change event for the current selection.
    #[must_use]
    pub fn changed_event(&self, entity: Entity) -> Option<CupertinoSegmentedChanged> {
        segment_changed_event(entity, &self.values, self.selected_index)
    }
}

// `paint_sliding_segments` lives in `paint.rs` (WP-10 split).

/// Builder for the modern pill-style sliding segmented control.
#[derive(Debug, Clone, PartialEq)]
pub struct CupertinoSlidingSegmentedControl {
    items: Vec<(u32, String)>,
    group_value: Option<u32>,
    disabled: bool,
    disabled_children: Vec<u32>,
    is_momentary: bool,
    proportional_width: bool,
    thumb_color: CupertinoDynamicColor,
    background_color: Option<CupertinoDynamicColor>,
    width: Option<f32>,
    height: f32,
}

impl CupertinoSlidingSegmentedControl {
    /// Creates a control from `(value, label)` items with an optional initial
    /// selection.
    #[must_use]
    pub fn new<I, S>(items: I, group_value: Option<u32>) -> Self
    where
        I: IntoIterator<Item = (u32, S)>,
        S: Into<String>,
    {
        Self {
            items: collect_segment_items(items),
            group_value,
            disabled: false,
            disabled_children: Vec::new(),
            is_momentary: false,
            proportional_width: false,
            thumb_color: SLIDING_SEGMENTED_DEFAULT_THUMB_COLOR,
            background_color: Some(CupertinoColors::TERTIARY_SYSTEM_FILL),
            width: None,
            height: SLIDING_SEGMENTED_MIN_HEIGHT_DP,
        }
    }

    /// Disables the control.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Disables one segment value (Flutter's `disabledChildren`):
    /// gesture selection skips it, programmatic selection still works.
    #[must_use]
    pub fn disabled_child(mut self, value: u32) -> Self {
        self.disabled_children.push(value);
        self
    }

    /// Sets momentary mode (Flutter's `isMomentary`): activations
    /// emit events without a persistent selection or thumb.
    #[must_use]
    pub const fn is_momentary(mut self, momentary: bool) -> Self {
        self.is_momentary = momentary;
        self
    }

    /// Sets proportional widths (Flutter's `proportionalWidth`):
    /// segment widths follow label lengths instead of equal shares.
    #[must_use]
    pub const fn proportional_width(mut self, proportional: bool) -> Self {
        self.proportional_width = proportional;
        self
    }

    /// Overrides the thumb colour (Flutter's `thumbColor`; default
    /// white light / `0xFF636366` dark).
    #[must_use]
    pub const fn thumb_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.thumb_color = color;
        self
    }

    /// Overrides the track background colour (Flutter's
    /// `backgroundColor`); `None` paints no background.
    #[must_use]
    pub const fn background_color(mut self, color: Option<CupertinoDynamicColor>) -> Self {
        self.background_color = color;
        self
    }

    /// Sets a fixed control width in logical pixels.
    ///
    /// Without it the control shrink-wraps to its intrinsic segment
    /// widths (`flex_grow: 0` with the intrinsic basis), like Flutter's
    /// sliding segmented control under loose constraints. An authored
    /// width is a tight constraint and distributes the available width
    /// across the segments.
    #[must_use]
    pub const fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets the minimum control height in logical pixels.
    ///
    /// The control grows past this floor with taller (scaled) labels,
    /// mirroring Flutter's `_getMaxChildHeight` floor (CUP-19).
    #[must_use]
    pub const fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Spawns the control as a child of `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        debug_assert!(
            self.items.len() >= 2,
            "a sliding segmented control needs at least two children"
        );
        let (values, selected_index) = segment_values_and_selected(&self.items, self.group_value);
        let rtl = theme.direction.is_rtl();
        let width = self.width.unwrap_or(SLIDING_SEGMENTED_DEFAULT_WIDTH_DP);
        // Approximate label intrinsics (Bevy measures no text at spawn):
        // the 13 dp font scaled by the theme text scale at ~0.55
        // advance per char plus the 10 dp minimum padding on both sides
        // (`_kSegmentMinPadding`; CUP-16/17 TextScale basis).
        let spawn_font_size = theme.scaled_font_size(SLIDING_SEGMENTED_FONT_DP);
        let label_widths: Vec<f32> = self
            .items
            .iter()
            .map(|(_, label)| {
                2.0f32.mul_add(
                    SLIDING_SEGMENTED_MIN_PADDING_DP,
                    approximate_label_intrinsic_width(label, spawn_font_size),
                )
            })
            .collect();
        let segment_count = values.len();
        // Enabled content colour: the ambient text colour the theme
        // installs (Flutter's inherited `DefaultTextStyle` colour).
        let content_color = theme
            .text_theme
            .text
            .color
            .unwrap_or(CupertinoColors::LABEL);
        let separator_opacities: Vec<TimedCurve> = (0..segment_count.saturating_sub(1))
            .map(|index| {
                let adjacent = selected_index == Some(index) || selected_index == Some(index + 1);
                settled_opacity_tween(
                    if adjacent { 0.0 } else { 1.0 },
                    SLIDING_SEGMENTED_ANIMATION_SECS,
                )
            })
            .collect();
        let mut state = CupertinoSlidingSegmentedControlState {
            values,
            selected_index,
            disabled: self.disabled,
            disabled_children: self.disabled_children.clone(),
            is_momentary: self.is_momentary,
            proportional_width: self.proportional_width,
            label_widths,
            width_is_tight: self.width.is_some(),
            width_is_clamped: false,
            clamped_available_width: 0.0,
            width_is_authored: self.width.is_some(),
            thumb_color: self.thumb_color,
            background_color: self.background_color,
            started_on_selected: None,
            started_on_disabled: false,
            pressed_index: None,
            width,
            thumb_spring: SlidingSegmentThumbSpring::new(0.0, 0.0),
            thumb_scale: SpringScalar::new(1.0).with_params(
                SLIDING_SEGMENTED_SPRING_STIFFNESS,
                SLIDING_SEGMENTED_SPRING_DAMPING,
            ),
            dragging: false,
            drag_index: selected_index.unwrap_or(0),
            pressed: false,
            height: self.height,
            laid_out_height: 0.0,
            content_color,
            content_opacities: vec![
                settled_opacity_tween(
                    1.0,
                    SLIDING_SEGMENTED_OPACITY_ANIMATION_SECS
                );
                segment_count
            ],
            content_scales: (0..segment_count)
                .map(|_| sliding_segment_spring(1.0))
                .collect(),
            content_pulses: vec![SlidingSegmentPulse::settled(); segment_count],
            content_weights: (0..segment_count)
                .map(|index| {
                    settled_opacity_tween(
                        if selected_index == Some(index) && !self.is_momentary {
                            f32::from(SLIDING_SEGMENTED_HIGHLIGHTED_FONT_WEIGHT)
                        } else {
                            f32::from(SLIDING_SEGMENTED_FONT_WEIGHT)
                        },
                        SLIDING_SEGMENTED_WEIGHT_ANIMATION_SECS,
                    )
                })
                .collect(),
            separator_opacities,
            scaffold_color: theme.scaffold_background_color,
            momentary_press_emitted: false,
        };
        // Settle the spring on the initial thumb rect (LTR geometry;
        // the paint mirrors it in RTL).
        match selected_index {
            Some(index) if !self.is_momentary => {
                let target = state.thumb_target_for(index);
                let thumb_w = state.thumb_width_for(index);
                state.thumb_spring = SlidingSegmentThumbSpring::new(target, thumb_w);
            }
            _ => {
                let target = state.thumb_target_for(0);
                state.thumb_spring = SlidingSegmentThumbSpring::new(target, 0.0);
            }
        }
        let enabled_flags: Vec<bool> = state
            .values
            .iter()
            .map(|value| !state.is_segment_disabled(*value))
            .collect();
        let tab_stop = segment_tab_stop_index(enabled_flags.as_slice(), state.selected_index);
        let thumb_visible = state.highlighted_index().is_some() && !state.is_momentary;
        let thumb_left = state.highlighted_index().map_or(
            SLIDING_SEGMENTED_PADDING_DP - SLIDING_SEGMENTED_THUMB_INSET_DP,
            |index| state.thumb_target_for_rtl(index, rtl),
        );
        let thumb_width = if thumb_visible {
            state.thumb_width()
        } else {
            0.0
        };
        let spawn_segment_widths = state.segment_widths();
        let control_height = state.control_height();
        // Spawn-time separator lefts and label colours (the step/paint
        // systems recompute both from state every repaint).
        let separator_lefts: Vec<f32> = (1..state.values.len())
            .map(|index| {
                let boundary = state.segment_left(index) - SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP;
                if rtl {
                    state.width - boundary - SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP
                } else {
                    boundary
                }
            })
            .collect();
        let highlighted_now = state.highlighted_index();
        // Enabled segments inherit the theme content colour at every
        // highlight state (WP-10/C22); only the disabled colour and
        // the w600 highlight weight differ. The paint/step systems
        // recompute this from state on every repaint.
        // Spawn separator paint, solved against the opaque track
        // composite over the scaffold (the paint system maintains
        // the same solve through the fade).
        let track_backdrop_spawn = blended_against_backdrop_dynamic(
            &theme.scaffold_background_color,
            &self
                .background_color
                .unwrap_or(theme.scaffold_background_color),
            1.0,
        );
        // Disabled label colours solve against what is really
        // behind each segment: the thumb for the highlighted
        // segment, the track composite otherwise (the paint system
        // maintains the same per-segment solve).
        let segment_text_colors: Vec<CupertinoDynamicColor> = state
            .values
            .iter()
            .enumerate()
            .map(|(index, value)| {
                if state.is_segment_disabled(*value) {
                    let backdrop = if highlighted_now == Some(index) && !state.is_momentary {
                        &state.thumb_color
                    } else {
                        &track_backdrop_spawn
                    };
                    exact_against_backdrop_dynamic(
                        backdrop,
                        &SLIDING_SEGMENTED_DISABLED_CONTENT_COLOR,
                        1.0,
                    )
                } else {
                    state.content_color
                }
            })
            .collect();

        let root = commands
            .spawn((
                state,
                // F-16/WP-26-10 consolidation: the sliding control is
                // a Bevy `RadioGroup` (one exclusivity/roving owner
                // for the `RadioButton` segments), exactly like the
                // classic segmented control in the same crate
                // (`segmented.rs`) and the radio group owner. Bevy's
                // `RadioGroupPlugin` proposals (clicks, focused
                // `Space`/`Enter`, group-focused arrows/`Home`/`End`)
                // land in `on_sliding_segment_group_value_change`;
                // the Cupertino root drag observers below keep owning
                // Flutter's recognizer-team drag commit on release.
                UiRadioGroup,
                // WP-7 follow-up: segment arrow keys stay with the
                // control while focus is on a segment (foundation
                // keyboard scrolling skips exempt subtrees).
                KeyboardScrollExempt,
                CupertinoSegmentLabels::from_items(&self.items),
                Node {
                    // Auto width (intrinsic) unless authored fixed; the
                    // segments carry their computed intrinsic/basis
                    // widths with `flex_grow: 0` (CUP-16).
                    width: self.width.map_or(Val::Auto, Val::Px),
                    // Flutter floors the height at the min height and
                    // lets taller scaled labels grow the control
                    // (`_getMaxChildHeight`, CUP-19).
                    height: Val::Auto,
                    min_height: Val::Px(self.height),
                    flex_direction: if rtl {
                        FlexDirection::RowReverse
                    } else {
                        FlexDirection::Row
                    },
                    align_items: AlignItems::Stretch,
                    // Flutter pads the track by 3 dp horizontally and
                    // 2 dp vertically before splitting into segments.
                    padding: UiRect {
                        left: Val::Px(SLIDING_SEGMENTED_PADDING_DP),
                        right: Val::Px(SLIDING_SEGMENTED_PADDING_DP),
                        top: Val::Px(SLIDING_SEGMENTED_VERTICAL_PADDING_DP),
                        bottom: Val::Px(SLIDING_SEGMENTED_VERTICAL_PADDING_DP),
                    },
                    border_radius: BorderRadius::all(Val::Px(SLIDING_SEGMENTED_RADIUS_DP)),
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();
        if let Some(background) = self.background_color {
            // The default track fill is translucent
            // (`tertiarySystemFill`, alpha 30/255 light): solve its
            // alpha against the scaffold so Bevy's linear blend
            // lands on Flutter's sRGB blend over the page.
            let solved_background = if background == CupertinoColors::TERTIARY_SYSTEM_FILL {
                exact_against_backdrop_dynamic(&theme.scaffold_background_color, &background, 1.0)
            } else {
                solved_against_backdrop_dynamic(&theme.scaffold_background_color, &background, 1.0)
            };
            commands.entity(root).insert((
                BackgroundColor(theme.resolved_color(&solved_background)),
                CupertinoBgColor(solved_background),
            ));
        }
        if self.disabled {
            // Disabled labels paint explicitly; root only gates input.
            commands.entity(root).insert(InteractionDisabled);
        }

        // Thumb clip node (the switch pattern): the thumb subtree
        // lives under a track-sized clip node so its shadow never
        // falls outside the rounded track.
        let thumb_clip = commands
            .spawn((
                CupertinoControlPart::SlidingThumbClip,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    border_radius: BorderRadius::all(Val::Px(SLIDING_SEGMENTED_RADIUS_DP)),
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(root),
            ))
            .id();

        commands.spawn((
            CupertinoControlPart::SlidingThumb,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(thumb_left),
                // WP-10/C23: the thumb rect is the segment content box
                // inflated horizontally by `_kThumbInsets` only, so at
                // H=32 it sits at top 2 with height H−4=28 (not
                // top 1 / height 30 — the vertical track padding was
                // being counted twice).
                top: Val::Px(SLIDING_SEGMENTED_VERTICAL_PADDING_DP),
                width: Val::Px(thumb_width),
                height: Val::Px(
                    2.0f32
                        .mul_add(-SLIDING_SEGMENTED_VERTICAL_PADDING_DP, control_height)
                        .max(0.0),
                ),
                border_radius: BorderRadius::all(Val::Px(SLIDING_SEGMENTED_THUMB_RADIUS_DP)),
                ..Node::default()
            },
            BackgroundColor(theme.resolved_color(&self.thumb_color)),
            CupertinoBgColor(self.thumb_color),
            UiTransform::IDENTITY,
            // WP-10/C23: Flutter's two thumb shadows
            // (`sliding_segmented_control.dart:1482-1485`) plus the
            // 0.5-dp inflated `0x0A000000` rim painted under the fill
            // (`:1493-1496`, approximated as the node's `Outline`).
            Outline::new(Val::Px(0.5), Val::Px(0.5), Color::srgba_u8(0, 0, 0, 10)),
            BoxShadow(vec![
                flutter_box_shadow(
                    Color::srgba_u8(0, 0, 0, 0x1F),
                    Vec2::new(0.0, 3.0),
                    8.0,
                    0.0,
                ),
                flutter_box_shadow(
                    Color::srgba_u8(0, 0, 0, 0x0A),
                    Vec2::new(0.0, 3.0),
                    1.0,
                    0.0,
                ),
            ]),
            Pickable::IGNORE,
            ChildOf(thumb_clip),
        ));

        for (index, (value, label)) in self.items.iter().enumerate() {
            // Separator between the previous segment and this one
            // (painted/faded by `paint_sliding_segments`).
            if index > 0 {
                let sep_left = separator_lefts[index - 1];
                // Spawn fade state: a separator adjacent to the
                // highlighted segment starts faded out (the paint
                // maintains the 412 ms fade from here).
                let adjacent_highlighted =
                    highlighted_now == Some(index - 1) || highlighted_now == Some(index);
                let separator_alpha = if adjacent_highlighted {
                    0.0
                } else {
                    SLIDING_SEGMENTED_SEPARATOR_COLOR.to_srgba().alpha
                };
                let separator_color = exact_against_backdrop_dynamic(
                    &track_backdrop_spawn,
                    &CupertinoDynamicColor::new(SLIDING_SEGMENTED_SEPARATOR_COLOR)
                        .with_alpha(separator_alpha),
                    1.0,
                );
                commands.spawn((
                    CupertinoControlPart::SlidingSeparator,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(sep_left),
                        // WP-10/C23: track padding (2) + separator
                        // inset (5) = top 7, height H−14=18 at H=32.
                        top: Val::Px(
                            SLIDING_SEGMENTED_VERTICAL_PADDING_DP
                                + SLIDING_SEGMENTED_SEPARATOR_INSET_DP,
                        ),
                        width: Val::Px(SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP),
                        height: Val::Px(
                            2.0f32
                                .mul_add(
                                    -(SLIDING_SEGMENTED_VERTICAL_PADDING_DP
                                        + SLIDING_SEGMENTED_SEPARATOR_INSET_DP),
                                    control_height,
                                )
                                .max(0.0),
                        ),
                        border_radius: BorderRadius::all(Val::Px(
                            SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP * 0.5,
                        )),
                        ..Node::default()
                    },
                    BackgroundColor(theme.resolved_color(&separator_color)),
                    CupertinoBgColor(separator_color),
                    Pickable::IGNORE,
                    ChildOf(root),
                ));
            }
            let selected = selected_index == Some(index);
            let text_color = segment_text_colors[index];
            let segment = commands
                .spawn((
                    CupertinoControlPart::SlidingSegment(*value),
                    Text::new(label.clone()),
                    TextFont {
                        // The ambient text font (Flutter merges the
                        // segment style onto the ambient
                        // `DefaultTextStyle`, whose family the
                        // `CupertinoApp` installs from the theme text
                        // style); size/weight below override it.
                        font: theme.text_theme.text.font_source(),
                        font_size: FontSize::Px(SLIDING_SEGMENTED_FONT_DP),
                        style: theme.text_theme.text.font_style.unwrap_or_default(),
                        font_features: theme
                            .text_theme
                            .text
                            .font_features
                            .clone()
                            .unwrap_or_default(),
                        font_variations: theme.text_theme.text.resolved_font_variations(),
                        // Highlight weight (w600) only while a
                        // non-momentary segment is highlighted
                        // (`shouldHighlightContent`,
                        // `sliding_segmented_control.dart:128,208-210`);
                        // the paint/step sync keeps it current after
                        // spawn (WP-10/C22, re-audit C-29).
                        weight: bevy::text::FontWeight(if selected && !self.is_momentary {
                            SLIDING_SEGMENTED_HIGHLIGHTED_FONT_WEIGHT
                        } else {
                            SLIDING_SEGMENTED_FONT_WEIGHT
                        }),
                        ..TextFont::default()
                    },
                    // Flutter merges size/weight onto the ambient
                    // `DefaultTextStyle`
                    // (`cupertino/sliding_segmented_control.dart:205-214,229-232`);
                    // `CupertinoApp` installs `textTheme.textStyle`
                    // there (`cupertino/app.dart:597`), so the bound
                    // tracking is the theme `text` style's (-0.41,
                    // `cupertino/text_theme.dart:23`). Bevy has no
                    // ambient text style, so the theme style is read
                    // directly.
                    LetterSpacing::Px(theme.text_theme.text.letter_spacing),
                    TextLayout::justify(Justify::Center),
                    // A line box as tall as the content box centres the
                    // label vertically; text content ignores the
                    // parent's `align_items`.
                    LineHeight::Px(
                        2.0f32
                            .mul_add(-SLIDING_SEGMENTED_VERTICAL_PADDING_DP, self.height)
                            .max(0.0),
                    ),
                    TextColor(theme.resolved_color(&text_color)),
                    CupertinoTextColor(text_color),
                    // Pressed-content fade target (paint writes the
                    // animated opacity here while pressed).
                    UiOpacity(1.0),
                    UiRadioButton,
                    PickingInteraction::default(),
                    Pickable::default(),
                    // No focus halo: Flutter paints none on sliding
                    // segments (re-audit C-47).
                    segment_semantics_properties(
                        label,
                        selected,
                        self.disabled || self.disabled_children.contains(value),
                    ),
                    Node {
                        // CUP-16: intrinsic/equal/proportional basis with
                        // `flex_grow: 0`; the width sync writes the
                        // clamped Flutter widths back as the basis.
                        flex_grow: 0.0,
                        // Shrink allowance for the clamped-loose case:
                        // a parent narrower than the intrinsic total
                        // clamps the root, and the segments shrink to
                        // the share instead of overflowing (Flutter's
                        // loose clamp at `maxWidth / childCount`).
                        flex_shrink: 1.0,
                        min_width: Val::Px(0.0),
                        flex_basis: Val::Px(spawn_segment_widths[index]),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        padding: UiRect::horizontal(Val::Px(SLIDING_SEGMENTED_MIN_PADDING_DP)),
                        ..Node::default()
                    },
                    ChildOf(root),
                ))
                .id();
            // Bevy `Checked` projection of the spawn selection (the
            // step system keeps it in sync with programmatic writes).
            // Momentary mode has no persistent selection (Flutter's
            // null highlighted index), so it never carries `Checked`.
            if selected && !self.is_momentary {
                commands.entity(segment).insert(Checked);
            }
            // Roving tab stop + halo only when enabled (runtime flips
            // are synced by the step system).
            apply_segment_focus_or_disabled(
                commands,
                segment,
                !self.disabled && !self.disabled_children.contains(value),
                tab_stop == Some(index),
            );
            // The press/drag/release/cancel/drag-end observers also
            // live on every segment, not only on the root below:
            // segments carry `RadioButton`, and Bevy's
            // `RadioGroupPlugin` observers call `propagate(false)`
            // on `PointerPress`/`PointerRelease`/`PointerDragEnd`
            // for radio entities, so a press or release landing on
            // a segment never bubbles to the root observers.
            // Observers registered on the segment itself still run
            // (propagation only stops travel to the next entity),
            // and their handlers resolve the root through the
            // parent; the root copies make a second run harmless
            // (drag is recomputed from the absolute pointer
            // position, and a committed release clears `dragging`
            // so a bubbled re-run cannot re-emit).
            // Hidden w600 measurement probe (see
            // `SlidingSegmentMeasureProbe`): never painted, not
            // pickable, no accessibility node.
            commands.spawn((
                SlidingSegmentMeasureProbe(*value),
                Text::new(label.clone()),
                TextFont {
                    font: theme.text_theme.text.font_source(),
                    font_size: FontSize::Px(SLIDING_SEGMENTED_FONT_DP),
                    weight: bevy::text::FontWeight(SLIDING_SEGMENTED_HIGHLIGHTED_FONT_WEIGHT),
                    style: theme.text_theme.text.font_style.unwrap_or_default(),
                    font_features: theme
                        .text_theme
                        .text
                        .font_features
                        .clone()
                        .unwrap_or_default(),
                    font_variations: theme.text_theme.text.resolved_font_variations(),
                    ..TextFont::default()
                },
                LetterSpacing::Px(theme.text_theme.text.letter_spacing),
                Visibility::Hidden,
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    ..Node::default()
                },
                ChildOf(root),
            ));
            commands
                .entity(segment)
                .observe(on_sliding_segment_activate)
                .observe(on_sliding_segment_drag)
                .observe(on_sliding_segment_press)
                .observe(on_sliding_segment_release)
                .observe(on_sliding_segment_drag_end)
                .observe(on_sliding_segment_cancel)
                .observe(on_sliding_segment_focused_input);
        }

        // Corner occluders cut everything bleeding past the 9dp
        // rounded track corners (notably the thumb shadow at the
        // end segments) along the arc, like Flutter's
        // `Clip.antiAlias` on the track container
        // (`sliding_segmented_control.dart:978-988`); the backdrop is
        // the scaffold colour the track normally sits on.
        bevy_ui_foundation::spawn_shape_clip_occluders(
            commands,
            root,
            [SLIDING_SEGMENTED_RADIUS_DP; 4],
            theme.resolved_scaffold_background_color(),
        );

        // Bevy `RadioGroup` proposals (clicks, focused `Space`/`Enter`,
        // group-focused arrows/`Home`/`End`) land here and are applied
        // by the single sliding selection routine; the root drag
        // observers above stay the Flutter recognizer-team path.
        commands
            .entity(root)
            .observe(on_sliding_segment_group_value_change);
        commands
            .entity(root)
            .observe(on_sliding_segment_drag)
            .observe(on_sliding_segment_press)
            .observe(on_sliding_segment_release)
            .observe(on_sliding_segment_drag_end)
            .observe(on_sliding_segment_cancel);
        root
    }
}

impl Default for CupertinoSlidingSegmentedControl {
    fn default() -> Self {
        Self::new(Vec::<(u32, String)>::new(), None)
    }
}

// The per-children accessibility rewrite lives in
// `segmented_shared::sync_segment_accessibility_children` (identical
// for both controls; it follows the committed selection, not the
// drag highlight).

#[cfg(test)]
mod tests {
    use super::{
        CupertinoColors, CupertinoSlidingSegmentedControlState,
        SLIDING_SEGMENTED_DEFAULT_THUMB_COLOR, SLIDING_SEGMENTED_MIN_HEIGHT_DP,
        SlidingSegmentThumbSpring, sliding_segment_spring,
    };

    /// Hand-built proportional state: logical segment 0 is narrow
    /// (20 dp) and logical segment 1 is wide (80 dp), so at width 107
    /// the widths are exactly the label widths (padding 3 dp on each
    /// side plus one 1 dp separator). LTR slots are `[3, 23)` and
    /// `[24, 104)`; RTL mirrors them to logical 1 on `[3, 83)` and
    /// logical 0 on `[84, 104)`.
    fn proportional_state() -> CupertinoSlidingSegmentedControlState {
        CupertinoSlidingSegmentedControlState {
            values: vec![10, 20],
            selected_index: Some(0),
            disabled: false,
            disabled_children: Vec::new(),
            is_momentary: false,
            proportional_width: true,
            label_widths: vec![20.0, 80.0],
            width_is_tight: true,
            width_is_clamped: false,
            clamped_available_width: 0.0,
            width_is_authored: true,
            thumb_color: SLIDING_SEGMENTED_DEFAULT_THUMB_COLOR,
            background_color: Some(CupertinoColors::TERTIARY_SYSTEM_FILL),
            started_on_selected: None,
            started_on_disabled: false,
            pressed_index: None,
            width: 107.0,
            thumb_spring: SlidingSegmentThumbSpring::new(0.0, 0.0),
            thumb_scale: sliding_segment_spring(1.0),
            dragging: false,
            drag_index: 0,
            pressed: false,
            height: SLIDING_SEGMENTED_MIN_HEIGHT_DP,
            laid_out_height: 0.0,
            content_color: CupertinoColors::LABEL,
            content_opacities: Vec::new(),
            content_scales: Vec::new(),
            content_pulses: Vec::new(),
            content_weights: Vec::new(),
            separator_opacities: Vec::new(),
            scaffold_color: CupertinoColors::SYSTEM_BACKGROUND,
            momentary_press_emitted: false,
        }
    }

    #[test]
    fn rtl_proportional_hit_testing_uses_visual_slot_widths() {
        let state = proportional_state();
        // RTL: the wide logical segment 1 fills the whole leftmost
        // visual slot `[3, 83)`, including past the narrow slot's
        // 20 dp boundary the old LTR-order walk used.
        for x in [3.0, 50.0, 82.0] {
            assert_eq!(
                state.index_at_x_rtl(x, true),
                1,
                "RTL x={x} should hit wide logical segment 1"
            );
        }
        // RTL: the narrow logical segment 0 fills the rightmost slot.
        for x in [84.0, 90.0, 103.0] {
            assert_eq!(
                state.index_at_x_rtl(x, true),
                0,
                "RTL x={x} should hit narrow logical segment 0"
            );
        }
        // Past the rightmost segment: the rightmost visual slot's
        // logical index in each direction.
        assert_eq!(state.index_at_x_rtl(1_000.0, true), 0);
        assert_eq!(state.index_at_x_rtl(1_000.0, false), 1);
        // LTR is unchanged: narrow segment 0 on the left, wide
        // segment 1 on the right.
        for x in [3.0, 10.0, 22.0] {
            assert_eq!(
                state.index_at_x_rtl(x, false),
                0,
                "LTR x={x} should hit narrow logical segment 0"
            );
        }
        for x in [24.0, 50.0, 103.0] {
            assert_eq!(
                state.index_at_x_rtl(x, false),
                1,
                "LTR x={x} should hit wide logical segment 1"
            );
        }
    }
}

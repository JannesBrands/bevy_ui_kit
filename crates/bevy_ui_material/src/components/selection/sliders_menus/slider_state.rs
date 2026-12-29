//! Slider state, sizing, and value-indicator types.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

pub(super) use super::slider_state_ext::normalize;
use crate::core::events::Md3SliderChanged;
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::shape::ShapeSpec;
use crate::foundations::state_layer::disabled_color;
use crate::foundations::state_property::{Md3StateProperty, resolve_state_property};
use crate::u32_to_f32;
use bevy::color::{Alpha, Color};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::prelude::EntityEvent;
use bevy::ui::Val;

/// Default length of a slider without an explicit length, in logical pixels.
///
/// Flutter's unbounded-width preference is the 144 dp minimum track
/// (`_minPreferredTrackWidth`, `slider.dart:1216`) plus the widest slider
/// part, the 48 dp overlay (`_maxSliderPartWidth`, `slider.dart:1700-1725`)
/// — 192 dp in total.
///
/// The spawn root still takes `Percent(100)` of a bounded parent; this length
/// is only the minimum fallback and the nominal length for unmeasured
/// conversions (range separation, the 2024 track gap). (T28)
pub const SLIDER_DEFAULT_LENGTH_DP: f32 = 192.0;

/// Minimum separation of the two range-slider handles, in logical pixels
/// along the track, for the 2023/M2 generation.
///
/// Flutter M2 defaults `minThumbSeparation => 8` (`range_slider.dart:2152`).
/// The 2024/M3 generation separates by 0 dp (`range_slider.dart:2233`) and
/// discrete sliders always separate by 0 (`_minThumbSeparationValue`,
/// `range_slider.dart:1007-1008`); see
/// [`Md3SliderGeneration::min_thumb_separation_dp`].
pub(super) const SLIDER_RANGE_MIN_SEPARATION_DP: f32 = 8.0;

/// Converts the minimum handle separation into value units for a track of
/// `track_width_dp` logical pixels over `span` value units.
///
/// This is the single separation rule shared by both range setters, the drag
/// observers (which pass the measured track width) and the frame sync (which
/// re-asserts the separation against the measured width after any
/// programmatic write).
///
/// Discrete sliders separate by `0.0`, otherwise `separation_dp` (the theme
/// override when set, else the generation separation — WP-27-1/MAT-31-Rest)
/// is scaled by `span / track_width_dp` (Flutter divides by `_trackRect.width`,
/// `range_slider.dart:1007-1008`). A non-positive span or width yields `0.0`
/// (no separation enforced).
#[must_use]
pub(super) const fn range_min_separation(
    span: f32,
    track_width_dp: f32,
    separation_dp: f32,
    discrete: bool,
) -> f32 {
    let separation_dp = if discrete { 0.0 } else { separation_dp };
    if span > 0.0 && track_width_dp > 0.0 {
        span * (separation_dp / track_width_dp)
    } else {
        0.0
    }
}

/// Touch target height or width of a slider in logical pixels.
pub const SLIDER_TOUCH_TARGET_DP: f32 = 48.0;

/// Height of the value indicator bubble in logical pixels.
///
/// `_RoundedRectSliderValueIndicatorPathPainter._preferredHeight = 32`
/// (`slider_parts.dart:1330`).
pub(super) const SLIDER_VALUE_BUBBLE_HEIGHT_DP: f32 = 32.0;

/// Horizontal padding inside the value indicator bubble.
///
/// `_labelPadding = 10` (`slider_parts.dart:1329`).
pub(super) const SLIDER_VALUE_BUBBLE_PADDING_DP: f32 = 10.0;

/// Bottom inset of the bubble from the slider root.
///
/// Flutter centres the bubble 26 dp above the thumb centre; with a 48 dp root
/// and a 24 dp thumb centre that is 2 dp above the root's top edge.
pub(super) const SLIDER_VALUE_BUBBLE_BOTTOM_DP: f32 = SLIDER_TOUCH_TARGET_DP + 2.0;

/// Duration of the value indicator pop-in/pop-out.
///
/// `_valueIndicatorController = AnimationController(duration: 100 ms)`
/// (`slider.dart:1503-1510`).
pub(super) const SLIDER_VALUE_BUBBLE_SECS: f32 = 0.1;

/// Duration of the slider overlay (hover/press/drag halo) reaction.
///
/// The overlay controller runs over `kRadialReactionDuration` (100 ms,
/// `slider.dart:688`) with `Curves.fastOutSlowIn` (`slider.dart:1204`).
pub(super) const SLIDER_OVERLAY_SECS: f32 = 0.1;

/// Duration of the slider enable/disable cross-fade.
///
/// `enableAnimationDuration = 75 ms` (`slider.dart:628`) with
/// `Curves.easeInOut` (`slider.dart:1210`).
pub(super) const SLIDER_ENABLE_SECS: f32 = 0.075;

/// Base duration of the discrete tap-to-position animation.
///
/// Flutter animates the discrete position controller over
/// `_positionAnimationDuration = 75 ms` scaled by `1 / distance`
/// (`slider.dart:1212,1278-1285`), so a full-track tap takes 75 ms and a
/// half-track tap takes 150 ms, always on `Curves.easeInOut`.
pub(super) const SLIDER_TAP_BASE_SECS: f32 = 0.075;

// Flutter `Curves.fastOutSlowIn` / `Curves.easeInOut` are sampled via the
// canonical foundation `EasingCurve::FastOutSlowIn` / `EaseInOut` in
// `slider_systems` (points: `crate::foundations::motion::FAST_OUT_SLOW_IN`).

/// Diameter of the slider overlay halo in logical pixels.
///
/// Flutter's default overlay shape is the 48 dp touch-target circle
/// (`slider_parts.dart` overlay preferred size).
pub(super) const SLIDER_OVERLAY_DP: f32 = 48.0;

/// Track inset at both ends of a slider without explicit padding, in
/// logical pixels: half the overlay diameter.
///
/// `BaseSliderTrackShape.getPreferredRect` (`slider_parts.dart:222-259`)
/// insets the track rect by `max(overlayWidth, thumbWidth) / 2` on each
/// side when the theme padding is unset; with the default 48 dp overlay
/// and a Ø20 dp thumb that is 24 dp. An explicit builder/theme padding
/// replaces the inset (Flutter then spans the padded inner box).
pub(super) const SLIDER_TRACK_INSET_DP: f32 = SLIDER_OVERLAY_DP / 2.0;

/// Extra height of the active track segment over the inactive track in
/// the 2023 generation (`additionalActiveTrackHeight = 2`,
/// `slider_parts.dart:443`, `range_slider_parts.dart:615`): the active
/// segment paints 2 dp taller (1 dp each side) at the same centre. The
/// 2024 gapped track paints both segments at the track height.
pub(super) const SLIDER_ADDITIONAL_ACTIVE_TRACK_HEIGHT_DP: f32 = 2.0;

/// Resting thumb-shadow elevation of the 2023 round thumb
/// (`RoundSliderThumbShape(elevation: 1.0)`, `slider_parts.dart:693`).
pub(super) const SLIDER_THUMB_ELEVATION_DP: f32 = 1.0;

/// Pressed thumb-shadow elevation of the 2023 round thumb
/// (`RoundSliderThumbShape(pressedElevation: 6.0)`, evaluated by the
/// overlay/activation animation, which hover and press both drive).
pub(super) const SLIDER_THUMB_PRESSED_ELEVATION_DP: f32 = 6.0;

/// Layout family of a Material Design 3 slider.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SliderKind {
    /// A single handle that moves from the minimum to the maximum.
    #[default]
    Standard,
    /// A single handle whose zero point is the track centre.
    Centered,
    /// Two handles that select a lower and an upper bound.
    Range,
}

impl Md3SliderKind {
    /// Returns `true` for [`Self::Range`].
    #[must_use]
    pub const fn is_range(self) -> bool {
        matches!(self, Self::Range)
    }
}

/// Axis of a Material Design 3 slider.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SliderOrientation {
    /// Track runs from left to right.
    #[default]
    Horizontal,
    /// Track runs from bottom to top.
    Vertical,
}

/// Size step of a Material Design 3 slider.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SliderSize {
    /// Extra small.
    Xs,
    /// Small.
    Sm,
    /// Medium (default).
    #[default]
    Md,
    /// Large.
    Lg,
    /// Extra large.
    Xl,
}

impl Md3SliderSize {
    /// Returns the track thickness in logical pixels.
    ///
    /// The `Md` default is 4 dp (Flutter `year2023` track height,
    /// `slider.dart:2182`); other steps remain crate size overrides.
    #[must_use]
    pub const fn track_thickness_dp(self) -> f32 {
        match self {
            Self::Xs => 2.0,
            Self::Sm | Self::Md => 4.0,
            Self::Lg => 8.0,
            Self::Xl => 10.0,
        }
    }

    /// Returns the handle diameter in logical pixels.
    #[must_use]
    pub const fn handle_diameter_dp(self) -> f32 {
        match self {
            Self::Xs => 12.0,
            Self::Sm => 16.0,
            Self::Md => 20.0,
            Self::Lg => 24.0,
            Self::Xl => 28.0,
        }
    }
}

/// Visual generation of a slider (WP-6/SL1).
///
/// Flutter's M3 slider ships in two generations (`slider.dart:834-837`
/// `year2023` default): 2023 has a 4 dp track and a round Ø20 thumb;
/// 2024 has a 16 dp track, a 4×44 handle bar with a 6 dp track gap and
/// stop dots at uncovered track ends. Vertical/centered kinds remain
/// documented Bevy extensions in both generations.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SliderGeneration {
    /// 2023 generation (default): 4 dp track, round thumb.
    #[default]
    M2023,
    /// 2024 generation: 16 dp track, 4×44 handle, gap + stop dot.
    M2024,
}

impl Md3SliderGeneration {
    /// Returns `true` for the 2024 generation.
    #[must_use]
    pub const fn is_2024(self) -> bool {
        matches!(self, Self::M2024)
    }

    /// Track thickness for `size` in this generation.
    #[must_use]
    pub const fn track_thickness_dp(self, size: Md3SliderSize) -> f32 {
        match self {
            Self::M2023 => size.track_thickness_dp(),
            Self::M2024 => 16.0,
        }
    }

    /// Handle `(along-track, cross-track)` size for `size`.
    #[must_use]
    pub const fn handle_size_dp(self, size: Md3SliderSize) -> (f32, f32) {
        match self {
            Self::M2023 => {
                let diameter = size.handle_diameter_dp();
                (diameter, diameter)
            }
            Self::M2024 => (4.0, 44.0),
        }
    }

    /// Handle size while pressed or focused (T15): the 2024 handle
    /// narrows from 4 dp to 2 dp along the track (`thumbSize` resolves
    /// `Size(2.0, 44.0)` for the focused and pressed states,
    /// `slider.dart:2352-2368`); hovered and resting keep 4 dp. The
    /// 2023 round thumb has no pressed variant.
    #[must_use]
    pub const fn handle_size_dp_for_interaction(
        self,
        size: Md3SliderSize,
        pressed_or_focused: bool,
    ) -> (f32, f32) {
        match self {
            Self::M2023 => self.handle_size_dp(size),
            Self::M2024 => {
                if pressed_or_focused {
                    (2.0, 44.0)
                } else {
                    (4.0, 44.0)
                }
            }
        }
    }

    /// Minimum range-thumb separation in logical pixels (MAT-03):
    /// 8 dp for 2023/M2 (`range_slider.dart:2152`), 0 dp for 2024/M3
    /// (`range_slider.dart:2233`). Discrete sliders ignore this and
    /// separate by 0 (`range_slider.dart:1007-1008`).
    #[must_use]
    pub const fn min_thumb_separation_dp(self) -> f32 {
        match self {
            Self::M2023 => SLIDER_RANGE_MIN_SEPARATION_DP,
            Self::M2024 => 0.0,
        }
    }

    /// Enabled inactive-track colour token (T15): `surfaceContainerHighest`
    /// for 2023 (`slider.dart:2191`), `secondaryContainer` for 2024
    /// (`slider.dart:2281`).
    #[must_use]
    pub const fn inactive_track_token(self) -> SemanticToken {
        match self {
            Self::M2023 => SemanticToken::SurfaceContainerHighest,
            Self::M2024 => SemanticToken::SecondaryContainer,
        }
    }

    /// Enabled value-indicator bubble fill token: `primary` for 2023,
    /// `inverseSurface` for 2024 (WP-6/SL4 defaults in `slider/mod.rs`).
    #[must_use]
    pub const fn value_indicator_token(self) -> SemanticToken {
        match self {
            Self::M2023 => SemanticToken::Primary,
            Self::M2024 => SemanticToken::InverseSurface,
        }
    }

    /// Minimum value-indicator bubble width in logical pixels.
    #[must_use]
    pub const fn bubble_min_width_dp(self) -> f32 {
        match self {
            Self::M2023 => 20.0,
            Self::M2024 => 36.0,
        }
    }
}

/// Policy that decides when a slider's value indicator is visible.
///
/// Mirrors Flutter's `ShowValueIndicator` enum (`slider.dart`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ShowValueIndicator {
    /// Only while dragging a discrete slider.
    #[default]
    OnlyForDiscrete,
    /// Only while dragging a continuous slider.
    OnlyForContinuous,
    /// While dragging any slider.
    OnDrag,
    /// Always, even at rest.
    AlwaysVisible,
    /// Never shown (WP-6/SL4, Flutter `ShowValueIndicator.never`).
    Never,
}

/// Allowed pointer interactions of a slider (md-inputs WP-10/T30,
/// Flutter `SliderInteraction`, `slider.dart:46-73`).
///
/// The mode gates pointer gestures only: keyboard adjustment and
/// assistive-technology increment/decrement/set-value stay available in every
/// mode, exactly as Flutter (`increaseAction`/`decreaseAction` never consult
/// `allowedInteraction`, `slider.dart:1994-2018`).
///
/// Pointer gating happens in the MD3 observers over the native `SliderValue`
/// pipeline (the native `TrackClick` mapping is [`Self::track_click`]); the
/// value-change observer is the mirror's only writer, so a mode-forbidden
/// payload never lands in the native mirror at all (the painted thumb never
/// moves either).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SliderAllowedInteraction {
    /// Tap the track to jump and slide anywhere to drag (default).
    #[default]
    TapAndSlide,
    /// Tap the track to jump; sliding is ignored.
    TapOnly,
    /// Slide anywhere to drag; tapping the track does not jump.
    SlideOnly,
    /// Only sliding the thumb itself interacts; track taps/slides are
    /// ignored.
    SlideThumb,
}

impl Md3SliderAllowedInteraction {
    /// Returns `true` when a track tap may snap the value.
    #[must_use]
    pub const fn allows_tap_snap(self) -> bool {
        matches!(self, Self::TapAndSlide | Self::TapOnly)
    }

    /// Returns `true` when sliding may move the value.
    #[must_use]
    pub const fn allows_slide(self) -> bool {
        matches!(self, Self::TapAndSlide | Self::SlideOnly | Self::SlideThumb)
    }

    /// Returns `true` when a gesture must start on a thumb
    /// (Flutter's `_isPointerOnOverlay` gate,
    /// `slider.dart:1589-1593,1676-1678`).
    #[must_use]
    pub const fn requires_thumb(self) -> bool {
        matches!(self, Self::SlideThumb)
    }

    /// Returns `true` when a pointer gesture starting at `on_thumb`
    /// may begin an interaction (fire `onChangeStart` and accept drag
    /// payloads) — Flutter's `_startInteraction` mode switch
    /// (`slider.dart:1585-1600`).
    #[must_use]
    pub const fn starts_gesture(self, on_thumb: bool) -> bool {
        !self.requires_thumb() || on_thumb
    }

    /// Maps the mode onto the native `bevy_ui_widgets` track-click behaviour.
    ///
    /// Modes that never snap on a track press use the relative-drag `Drag`
    /// pipeline (the native drag payload is the drag-start value plus the
    /// pointer delta, mirroring Flutter's
    /// `_currentDragValue += primaryDelta / trackWidth` for
    /// `slideOnly`/`slideThumb`, `slider.dart:1655-1657`); tap modes keep the
    /// current `Snap` press payload.
    #[must_use]
    pub const fn track_click(self) -> bevy::ui_widgets::TrackClick {
        if self.allows_tap_snap() {
            bevy::ui_widgets::TrackClick::Snap
        } else {
            bevy::ui_widgets::TrackClick::Drag
        }
    }
}

impl Md3ShowValueIndicator {
    /// Returns `true` when the indicator should be visible.
    ///
    /// `discrete` reports whether the slider has divisions and `dragging`
    /// whether a pointer currently owns the slider.
    #[must_use]
    pub const fn shows(self, discrete: bool, dragging: bool) -> bool {
        match self {
            Self::OnlyForDiscrete => discrete && dragging,
            Self::OnlyForContinuous => !discrete && dragging,
            Self::OnDrag => dragging,
            Self::AlwaysVisible => true,
            Self::Never => false,
        }
    }
}

/// Runtime state of a Material Design 3 slider.
#[derive(Component, Debug, Clone)]
pub struct Md3SliderState {
    /// Layout family.
    pub kind: Md3SliderKind,
    /// Track axis.
    pub orientation: Md3SliderOrientation,
    /// Size step.
    pub size: Md3SliderSize,
    /// Inclusive lower bound.
    pub min: f32,
    /// Inclusive upper bound.
    pub max: f32,
    /// Current value of the active handle.
    pub value: f32,
    /// Upper value for [`Md3SliderKind::Range`].
    pub range_end: f32,
    /// Number of discrete steps, or `None` for a continuous slider.
    pub steps: Option<u32>,
    /// Whether an inset icon is reserved at the leading edge.
    pub inset_icon: bool,
    /// Whether the current value is rendered as a label.
    pub value_label: bool,
    /// When the value indicator is shown.
    pub show_value_indicator: Md3ShowValueIndicator,
    /// Caller-supplied label text shown in the value indicator.
    pub label_text: Option<String>,
    /// Whether the slider ignores user input.
    pub disabled: bool,
    /// Visual generation (WP-6/SL1).
    pub generation: Md3SliderGeneration,
    /// Secondary track value (WP-6/SL5, Flutter `secondaryTrackValue`):
    /// a third track segment spans from the primary value to this value.
    pub secondary_track_value: Option<f32>,
    /// Semantic value formatter (WP-7/SL5, Flutter
    /// `semanticFormatterCallback`): formats the a11y value text.
    pub semantic_formatter: Option<fn(f32) -> String>,
    /// Range start label (WP-7/RS1, Flutter `RangeLabels` start).
    pub label_start: Option<String>,
    /// Range end label (WP-7/RS1, Flutter `RangeLabels` end).
    pub label_end: Option<String>,
    /// Allowed pointer interactions (WP-10/T30, Flutter
    /// `allowedInteraction`); defaults to tap-and-slide.
    pub allowed_interaction: Md3SliderAllowedInteraction,
    /// Themed track height override in dp (WP-27-1,
    /// `SliderThemeData.trackHeight`); stamped from the effective
    /// slider theme at spawn, wins over the generation thickness.
    pub track_height_dp: Option<f32>,
    /// Themed thumb size override as `[along-track, cross-track]` in
    /// dp (WP-27-1, `SliderThemeData.thumbSize`).
    pub thumb_size_dp: Option<[f32; 2]>,
    /// Minimum range-thumb separation override in dp
    /// (WP-27-1/MAT-31-Rest; Flutter `minThumbSeparation`): `None`
    /// keeps the generation separation (8 dp for 2023, 0 for 2024);
    /// discrete sliders always separate by 0.
    pub min_thumb_separation_dp: Option<f32>,
    /// Themed track gap override in dp (WP-30-2,
    /// `SliderThemeData.trackGap`): `None` keeps the generation
    /// default (0 dp for 2023, 6 dp for 2024).
    pub track_gap_dp: Option<f32>,
    /// Thumb corner geometry (WP-27-1/MAT-31-Rest; Flutter
    /// `thumbShape`): `None` keeps the generation pill radius.
    pub thumb_shape: Option<ShapeSpec>,
    /// Track corner geometry (WP-27-1/MAT-31-Rest; Flutter
    /// `trackShape`): `None` keeps the half-thickness pill radius.
    pub track_shape: Option<ShapeSpec>,
    /// Overlay-halo corner geometry (WP-27-1/MAT-31-Rest; Flutter
    /// `overlayShape`): `None` keeps the circular halo.
    pub overlay_shape: Option<ShapeSpec>,
    /// Tick-mark corner geometry (WP-27-1/MAT-31-Rest; Flutter
    /// `tickMarkShape`): `None` keeps the circular tick dots.
    pub tick_mark_shape: Option<ShapeSpec>,
    /// Value-indicator bubble corner geometry
    /// (WP-27-1/MAT-31-Rest; Flutter `valueIndicatorShape`):
    /// `None` keeps the half-height pill bubble.
    pub value_indicator_shape: Option<ShapeSpec>,
}

// Manual equality: the fn-pointer formatter compares by address
// instead of tripping the derived-impl lint.
impl PartialEq for Md3SliderState {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.orientation == other.orientation
            && self.size == other.size
            && self.min == other.min
            && self.max == other.max
            && self.value == other.value
            && self.range_end == other.range_end
            && self.steps == other.steps
            && self.inset_icon == other.inset_icon
            && self.value_label == other.value_label
            && self.show_value_indicator == other.show_value_indicator
            && self.label_text == other.label_text
            && self.disabled == other.disabled
            && self.generation == other.generation
            && self.secondary_track_value == other.secondary_track_value
            && self.semantic_formatter.map(|f| f as usize)
                == other.semantic_formatter.map(|f| f as usize)
            && self.label_start == other.label_start
            && self.label_end == other.label_end
            && self.allowed_interaction == other.allowed_interaction
            && self.track_height_dp == other.track_height_dp
            && self.thumb_size_dp == other.thumb_size_dp
            && self.min_thumb_separation_dp == other.min_thumb_separation_dp
            && self.track_gap_dp == other.track_gap_dp
            && self.thumb_shape == other.thumb_shape
            && self.track_shape == other.track_shape
            && self.overlay_shape == other.overlay_shape
            && self.tick_mark_shape == other.tick_mark_shape
            && self.value_indicator_shape == other.value_indicator_shape
    }
}

impl Default for Md3SliderState {
    fn default() -> Self {
        Self::new()
    }
}

impl Md3SliderState {
    /// Creates a standard continuous slider over `0.0..=1.0`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            kind: Md3SliderKind::Standard,
            orientation: Md3SliderOrientation::Horizontal,
            size: Md3SliderSize::Md,
            min: 0.0,
            max: 1.0,
            value: 0.0,
            range_end: 1.0,
            steps: None,
            inset_icon: false,
            value_label: false,
            show_value_indicator: Md3ShowValueIndicator::OnlyForDiscrete,
            label_text: None,
            disabled: false,
            generation: Md3SliderGeneration::M2023,
            secondary_track_value: None,
            semantic_formatter: None,
            label_start: None,
            label_end: None,
            allowed_interaction: Md3SliderAllowedInteraction::TapAndSlide,
            track_height_dp: None,
            thumb_size_dp: None,
            min_thumb_separation_dp: None,
            track_gap_dp: None,
            thumb_shape: None,
            track_shape: None,
            overlay_shape: None,
            tick_mark_shape: None,
            value_indicator_shape: None,
        }
    }

    /// Creates a centered slider over `-1.0..=1.0`.
    #[must_use]
    pub fn centered() -> Self {
        Self {
            kind: Md3SliderKind::Centered,
            min: -1.0,
            max: 1.0,
            value: 0.0,
            range_end: 1.0,
            ..Self::new()
        }
    }

    /// Creates a range slider over `0.0..=1.0`.
    #[must_use]
    pub fn range() -> Self {
        Self {
            kind: Md3SliderKind::Range,
            value: 0.0,
            range_end: 1.0,
            ..Self::new()
        }
    }

    /// Sets the inclusive bounds.
    ///
    /// Non-finite bounds are ignored. If the lower bound exceeds the upper
    /// bound, the two are swapped.
    pub const fn set_bounds(&mut self, min: f32, max: f32) {
        let Some((min, max)) = ordered_finite_bounds(min, max) else {
            return;
        };
        let old_max = self.max;
        self.min = min;
        self.max = max;
        self.value = snap_and_clamp(self.value, min, max, self.steps);
        let raw_end = if self.range_end.to_bits() == old_max.to_bits() {
            max
        } else {
            self.range_end
        };
        self.range_end = snap_and_clamp(raw_end, min, max, self.steps);
        self.enforce_range_separation(SLIDER_DEFAULT_LENGTH_DP);
    }

    /// Returns `true` for a discrete slider (`steps > 0`).
    const fn is_discrete(&self) -> bool {
        match self.steps {
            Some(steps) => steps > 0,
            None => false,
        }
    }

    /// Returns the minimum handle separation in value units for a
    /// track of `track_width_dp` (MAT-03, see `range_min_separation`).
    #[must_use]
    pub(super) const fn range_separation(&self, track_width_dp: f32) -> f32 {
        // WP-27-1/MAT-31-Rest: a valid theme/builder override wins
        // over the generation separation; invalid values repair to
        // the generation default.
        let separation_dp = match self.min_thumb_separation_dp {
            Some(dp) if dp.is_finite() && dp >= 0.0 => dp,
            _ => self.generation.min_thumb_separation_dp(),
        };
        range_min_separation(
            self.max - self.min,
            track_width_dp,
            separation_dp,
            self.is_discrete(),
        )
    }

    /// Re-asserts the symmetric range separation for `track_width_dp`
    /// (MAT-03).
    ///
    /// The lower handle is clamped to at most `range_end - separation` first,
    /// then the upper handle to at least `value + separation`; both are
    /// floored/capped at the bounds, so an out-of-separation pair settles with
    /// the upper handle keeping its position where the bounds allow.
    ///
    /// A non-positive width falls back to [`SLIDER_DEFAULT_LENGTH_DP`]. Shared
    /// by [`Self::set_bounds`] and the frame sync, whose measured width can
    /// differ from the setters' nominal default length.
    pub(super) const fn enforce_range_separation(&mut self, track_width_dp: f32) {
        if !self.kind.is_range() {
            return;
        }
        let width = if track_width_dp > 0.0 {
            track_width_dp
        } else {
            SLIDER_DEFAULT_LENGTH_DP
        };
        let separation = self.range_separation(width);
        let max_lower = (self.range_end - separation).clamp(self.min, self.max.max(self.min));
        if self.value > max_lower {
            self.value = max_lower;
        }
        let min_end = (self.value + separation).clamp(self.min, self.max.max(self.min));
        if self.range_end < min_end {
            self.range_end = min_end;
        }
    }

    /// Sets the value, clamps it to the bounds, and snaps it to discrete steps.
    ///
    /// For a range slider the lower handle additionally stays at most
    /// `range_end - separation` (MAT-03 symmetry with
    /// [`Self::set_range_end`]: Flutter clamps the start drag at
    /// `end - _minThumbSeparationValue`, `range_slider.dart:1417-1420`),
    /// with the separation converted against
    /// [`SLIDER_DEFAULT_LENGTH_DP`].
    ///
    /// The frame sync re-asserts the separation against the measured track
    /// width.
    #[must_use]
    pub const fn set_value(&mut self, value: f32) -> f32 {
        let upper = if self.kind.is_range() {
            self.range_end - self.range_separation(SLIDER_DEFAULT_LENGTH_DP)
        } else {
            self.max
        };
        let snapped = snap_and_clamp(value, self.min, self.max, self.steps);
        self.value = snapped.clamp(self.min, upper.max(self.min));
        self.value
    }

    /// Sets the upper value of a range slider.
    ///
    /// The result is snapped and clamped to at least `value + separation`
    /// (MAT-03: the generation's separation in dp, converted from track
    /// pixels against [`SLIDER_DEFAULT_LENGTH_DP`]); the bound itself clamps
    /// at `max`.
    ///
    /// The generation separation is 8 dp for 2023/M2, 0 dp for 2024/M3 and
    /// 0 dp when discrete. Flutter clamps the end drag at
    /// `start + _minThumbSeparationValue` (`range_slider.dart:1421-1426`).
    #[must_use]
    pub const fn set_range_end(&mut self, value: f32) -> f32 {
        self.set_range_end_with_track_width(value, SLIDER_DEFAULT_LENGTH_DP)
    }

    /// Sets the upper value of a range slider against a measured track width
    /// (the drag path).
    ///
    /// The separation is `range_min_separation` for `track_width_dp`, falling
    /// back to [`SLIDER_DEFAULT_LENGTH_DP`] for a non-positive width, so a
    /// narrow track enforces the full generation separation instead of the
    /// nominal-length fraction. The frame sync re-asserts the same rule after
    /// writes.
    #[must_use]
    pub const fn set_range_end_with_track_width(&mut self, value: f32, track_width_dp: f32) -> f32 {
        let snapped = snap_and_clamp(value, self.min, self.max, self.steps);
        let width = if track_width_dp > 0.0 {
            track_width_dp
        } else {
            SLIDER_DEFAULT_LENGTH_DP
        };
        let separation = self.range_separation(width);
        let lower = (self.value + separation).clamp(self.min, self.max.max(self.min));
        self.range_end = snapped.clamp(lower, self.max.max(lower));
        self.range_end
    }

    /// Returns the normalised active value in `0.0..=1.0`.
    #[must_use]
    pub const fn normalized_value(&self) -> f32 {
        normalize(self.value, self.min, self.max)
    }

    /// Returns the normalised upper range value in `0.0..=1.0`.
    #[must_use]
    pub const fn normalized_range_end(&self) -> f32 {
        normalize(self.range_end, self.min, self.max)
    }

    /// Returns the discrete stop positions, or an empty vector for continuous
    /// sliders.
    #[must_use]
    pub fn stops(&self) -> Vec<f32> {
        let Some(steps) = self.steps else {
            return Vec::new();
        };
        if steps == 0 || self.max <= self.min {
            return Vec::new();
        }
        let span = self.max - self.min;
        (0..=steps)
            .map(|index| self.min + span * u32_to_f32(index) / u32_to_f32(steps))
            .collect()
    }

    /// Returns the effective track thickness for this state (WP-6/SL1;
    /// a valid themed `trackHeight` override from WP-27-1 wins, an
    /// invalid one repairs to the generation thickness).
    #[must_use]
    pub const fn track_thickness_dp(&self) -> f32 {
        match self.track_height_dp {
            Some(height) if height.is_finite() && height > 0.0 => height,
            _ => self.generation.track_thickness_dp(self.size),
        }
    }

    /// Returns the active track segment thickness: the track thickness
    /// plus `SLIDER_ADDITIONAL_ACTIVE_TRACK_HEIGHT_DP` in the 2023
    /// generation, plain track thickness in 2024 (see the constant).
    #[must_use]
    pub const fn active_track_thickness_dp(&self) -> f32 {
        let base = self.track_thickness_dp();
        match self.generation {
            Md3SliderGeneration::M2023 => base + SLIDER_ADDITIONAL_ACTIVE_TRACK_HEIGHT_DP,
            Md3SliderGeneration::M2024 => base,
        }
    }

    /// Returns the thumb-shadow elevation at overlay/activation
    /// `progress` (`0.0..=1.0`): the 2023 round thumb tweens
    /// `SLIDER_THUMB_ELEVATION_DP → SLIDER_THUMB_PRESSED_ELEVATION_DP`
    /// (`RoundSliderThumbShape`, `slider_parts.dart:760-762`); the 2024
    /// handle casts no shadow.
    #[must_use]
    pub const fn thumb_elevation_dp(&self, progress: f32) -> f32 {
        match self.generation {
            Md3SliderGeneration::M2023 => {
                let t = if progress.is_finite() {
                    progress.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (SLIDER_THUMB_PRESSED_ELEVATION_DP - SLIDER_THUMB_ELEVATION_DP)
                    .mul_add(t, SLIDER_THUMB_ELEVATION_DP)
            }
            Md3SliderGeneration::M2024 => 0.0,
        }
    }

    /// Returns the themed thumb-size override when both axes are
    /// valid, else `fallback` (WP-27-1 `thumbSize`).
    const fn thumb_size_or(&self, fallback: (f32, f32)) -> (f32, f32) {
        match self.thumb_size_dp {
            Some([along, cross])
                if along.is_finite() && along > 0.0 && cross.is_finite() && cross > 0.0 =>
            {
                (along, cross)
            }
            _ => fallback,
        }
    }

    /// Returns the effective `(along-track, cross-track)` handle size.
    #[must_use]
    pub const fn handle_size_dp(&self) -> (f32, f32) {
        self.thumb_size_or(self.generation.handle_size_dp(self.size))
    }

    /// Returns the handle size for the pressed/focused interaction
    /// state (T15): the 2024 handle narrows to 2 dp along the track
    /// while pressed or focused, 2023 is unchanged. A themed
    /// `thumbSize` override (WP-27-1) wins in every state.
    #[must_use]
    pub const fn handle_size_dp_for_interaction(&self, pressed_or_focused: bool) -> (f32, f32) {
        self.thumb_size_or(
            self.generation
                .handle_size_dp_for_interaction(self.size, pressed_or_focused),
        )
    }

    /// Returns the paint-snapped value (WP-6/SL5 core): discrete paints
    /// snap to the nearest stop while the stored value stays raw.
    #[must_use]
    pub const fn snapped_value(&self) -> f32 {
        snap_and_clamp(self.value, self.min, self.max, self.steps)
    }

    /// Returns one adjustment step in value units, shared by the keyboard path
    /// and the assistive-technology semantics actions (WP-10/T05).
    ///
    /// Discrete sliders step by `1/divisions` of the span, otherwise by 5 % of
    /// the span: Flutter's `_semanticActionUnit` (`slider.dart:1980`:
    /// `divisions != null ? 1.0 / divisions : _adjustmentUnit`) with the
    /// non-iOS/macOS `_adjustmentUnit` of `0.05` (`slider.dart:1492-1505`, the
    /// same 5 % the keyboard contract uses).
    ///
    /// A degenerate span steps by `0.0`.
    #[must_use]
    pub const fn semantic_step(&self) -> f32 {
        let span = self.max - self.min;
        if span <= 0.0 {
            return 0.0;
        }
        match self.steps {
            Some(divisions) if divisions > 0 => span / u32_to_f32(divisions),
            _ => span * 0.05,
        }
    }

    /// Returns the keyboard-adjusted value for `key`, or `None` when
    /// the key is not a slider adjustment key (WP-7/SL3).
    ///
    /// Arrows step by `1/divisions` on discrete sliders or 5 % of the
    /// range continuously (`slider.dart:1492-1505`); Up/Right increase,
    /// Down/Left decrease, and RTL mirrors the horizontal keys. Home/End
    /// jump to the bounds (documented Bevy extension). The result is
    /// clamped but not snapped — callers apply `set_value` snapping.
    #[must_use]
    pub fn keyboard_adjust(
        &self,
        current: f32,
        key: bevy::input::keyboard::KeyCode,
        rtl: bool,
    ) -> Option<f32> {
        use bevy::input::keyboard::KeyCode;
        let span = self.max - self.min;
        if span <= 0.0 || !current.is_finite() {
            return None;
        }
        let step = self.semantic_step();
        let next = match key {
            KeyCode::ArrowUp => current + step,
            KeyCode::ArrowDown => current - step,
            KeyCode::ArrowRight => {
                if rtl {
                    current - step
                } else {
                    current + step
                }
            }
            KeyCode::ArrowLeft => {
                if rtl {
                    current + step
                } else {
                    current - step
                }
            }
            KeyCode::Home => self.min,
            KeyCode::End => self.max,
            _ => return None,
        };
        Some(next.clamp(self.min, self.max))
    }

    /// Builds the semantic slider event.
    #[must_use]
    pub const fn changed_event(&self, entity: Entity, committed: bool) -> Md3SliderChanged {
        Md3SliderChanged {
            entity,
            value: self.value,
            range_end: if self.kind.is_range() {
                Some(self.range_end)
            } else {
                None
            },
            committed,
        }
    }
}

/// Orders a pair of bounds into `(low, high)`, swapping an inverted
/// pair (the repair [`Md3SliderState::set_bounds`] documents for
/// directly-assigned fields). Returns `None` when either bound is
/// non-finite, so callers can fall back to their degenerate-range
/// result instead of panicking `f32::clamp` (MD3-05/MD3-06 shared
/// bounds repair, used by `set_bounds`, [`snap_and_clamp`] and
/// `semantic_neighbor_texts`).
pub(super) const fn ordered_finite_bounds(min: f32, max: f32) -> Option<(f32, f32)> {
    if !min.is_finite() || !max.is_finite() {
        None
    } else if min <= max {
        Some((min, max))
    } else {
        Some((max, min))
    }
}

/// Clamps and optionally snaps a value into a numeric range.
const fn snap_and_clamp(value: f32, min: f32, max: f32, steps: Option<u32>) -> f32 {
    // A non-finite lower bound would panic `clamp`; repair it to `0.0`
    // (matching `normalize`'s degenerate-range result).
    if !min.is_finite() {
        return 0.0;
    }
    if !value.is_finite() {
        return min;
    }
    // `min` is finite here, so `None` means a non-finite maximum:
    // keep the previous behaviour for that case (`NaN` collapses to
    // `min` through `max.max(min)`, `+∞` leaves the value bounded
    // only below, `-∞` collapses to `min`) without ever handing
    // `clamp` an inverted or NaN range. An inverted finite pair goes
    // through the shared ordered-bounds repair.
    let Some((low, high)) = ordered_finite_bounds(min, max) else {
        return value.clamp(min, max.max(min));
    };
    let value = value.clamp(low, high);
    let Some(steps) = steps else {
        return value;
    };
    if steps == 0 || high <= low {
        return value;
    }
    let step = (high - low) / u32_to_f32(steps);
    let snapped = ((value - low) / step).round().mul_add(step, low);
    // An extreme span can overflow `step` to infinity and the snapped
    // value to NaN, which would panic the final clamp; the already
    // clamped value is the safe result then.
    if snapped.is_finite() {
        snapped.clamp(low, high)
    } else {
        value
    }
}

/// Converts a normalised slider position into a percentage layout value.
///
/// The conversion rounds away floating-point noise: `0.6 * 100.0` is
/// `60.000004` in `f32`, which would make an otherwise exact handle position
/// differ from the expected `60 %`. Slider positions only need sub-pixel
/// precision, so four decimal places of a percent are plenty.
pub(super) fn slider_percent(position: f32) -> Val {
    Val::Percent((position * 100.0 * 10_000.0).round() / 10_000.0)
}

/// Returns the filled track's `(start, span)` in normalised coordinates.
///
/// Range sliders fill between both handles, centered sliders fill from the
/// zero point to the handle (`slider.dart` `_SliderPainter` centers the active
/// track), and standard sliders fill from the track origin.
pub(super) fn slider_active_span(state: &Md3SliderState) -> (f32, f32) {
    slider_active_span_for(state, state.normalized_value())
}

/// Returns the filled track's `(start, span)` for a displayed primary
/// fraction that may lag the logical value while a discrete tap-to-position
/// animation is in flight.
pub(super) fn slider_active_span_for(state: &Md3SliderState, fraction: f32) -> (f32, f32) {
    match state.kind {
        Md3SliderKind::Range => (fraction, (state.normalized_range_end() - fraction).max(0.0)),
        Md3SliderKind::Centered => {
            let center = normalize(0.0, state.min, state.max);
            (fraction.min(center), (fraction - center).abs())
        }
        Md3SliderKind::Standard => (0.0, fraction),
    }
}

/// Returns the secondary track segment's logical `(start, span)` for a
/// primary-handle `fraction`, or `None` when no segment paints (T14).
///
/// Flutter paints the secondary segment only while the secondary value sits
/// past the thumb in the direction of increasing value (`showSecondaryTrack`,
/// `slider_parts.dart:372-393`): logically `secondary > value`, checked
/// before any RTL mirroring, since under RTL both positions mirror and the
/// condition is unchanged.
///
/// The segment spans from the thumb to the secondary value.
pub(super) fn slider_secondary_span(state: &Md3SliderState, fraction: f32) -> Option<(f32, f32)> {
    let secondary = normalize(state.secondary_track_value?, state.min, state.max);
    (secondary > fraction).then_some((fraction, secondary - fraction))
}

/// Live slider colour properties (WP-24-5 spawn wiring, WP-26-2/MAT-31 live
/// repaint).
///
/// Carries the full effective
/// `widget > builder theme > Md3Theme.slider_theme` [`Md3StateProperty`] per
/// colour role (like the switch style properties on the toggles), instead of
/// tokens stamped against the spawn interaction.
///
/// The advance loop resolves them against the living [`Md3InteractionState`]
/// every frame ([`Self::enabled_paints`] / [`Self::disabled_paints`]), so
/// hovered/pressed/focused/dragged variants reach the paint; token bindings on
/// the painted children keep scheme repaint ownership between interaction
/// changes.
///
/// `None` per role keeps the M3 generation defaults.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Md3SliderStyleProperties {
    /// Effective active track property.
    pub(super) active_track: Option<Md3StateProperty<SemanticToken>>,
    /// Effective inactive track property.
    pub(super) inactive_track: Option<Md3StateProperty<SemanticToken>>,
    /// Effective secondary active track property.
    pub(super) secondary_track: Option<Md3StateProperty<SemanticToken>>,
    /// Effective disabled active track property.
    pub(super) disabled_active_track: Option<Md3StateProperty<SemanticToken>>,
    /// Effective disabled inactive track property.
    pub(super) disabled_inactive_track: Option<Md3StateProperty<SemanticToken>>,
    /// Effective thumb property.
    pub(super) thumb: Option<Md3StateProperty<SemanticToken>>,
    /// Effective disabled thumb property.
    pub(super) disabled_thumb: Option<Md3StateProperty<SemanticToken>>,
    /// Effective disabled secondary track property (WP-27-1).
    pub(super) disabled_secondary_track: Option<Md3StateProperty<SemanticToken>>,
    /// Effective overlay halo property (WP-27-1).
    pub(super) overlay: Option<Md3StateProperty<SemanticToken>>,
    /// Effective value-indicator bubble fill property.
    pub(super) value_indicator: Option<Md3StateProperty<SemanticToken>>,
}

/// Enabled slider paint tokens resolved against one interaction state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3SliderEnabledPaints {
    /// Active track token.
    pub(super) active_track: SemanticToken,
    /// Inactive track token.
    pub(super) inactive_track: SemanticToken,
    /// Secondary active track token (painted at [`SLIDER_SECONDARY_ALPHA`]).
    pub(super) secondary_track: SemanticToken,
    /// Thumb token.
    pub(super) thumb: SemanticToken,
    /// Value-indicator bubble token.
    pub(super) value_indicator: SemanticToken,
}

/// Disabled slider paint tokens; `None` keeps the M3 disabled default
/// for that role (`onSurface` at the disabled content/container alpha).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Md3SliderDisabledPaints {
    /// Disabled active track token, if a disabled property resolves one.
    pub(super) active_track: Option<SemanticToken>,
    /// Disabled inactive track token, if a disabled property resolves one.
    pub(super) inactive_track: Option<SemanticToken>,
    /// Disabled thumb token, if a disabled property resolves one.
    pub(super) thumb: Option<SemanticToken>,
    /// Disabled secondary track token, if the WP-27-1 disabled
    /// secondary property resolves one.
    pub(super) secondary_track: Option<SemanticToken>,
}

impl Md3SliderStyleProperties {
    /// Returns `true` when any colour role carries a custom property,
    /// so the advance loop must re-resolve paints each frame (with no
    /// properties the generation defaults are interaction-invariant).
    #[must_use]
    pub(super) const fn has_any_property(&self) -> bool {
        self.active_track.is_some()
            || self.inactive_track.is_some()
            || self.secondary_track.is_some()
            || self.disabled_active_track.is_some()
            || self.disabled_inactive_track.is_some()
            || self.thumb.is_some()
            || self.disabled_thumb.is_some()
            || self.disabled_secondary_track.is_some()
            || self.overlay.is_some()
            || self.value_indicator.is_some()
    }

    /// Resolves the overlay halo token against `interaction`
    /// (WP-27-1 `overlayColor`); `None` keeps the generation primary.
    #[must_use]
    pub(super) fn overlay_token(&self, interaction: Md3InteractionState) -> Option<SemanticToken> {
        resolve_state_property(self.overlay.as_ref(), None, interaction).copied()
    }

    /// Resolves the enabled paints against `interaction` (callers pass
    /// the enabled interaction: the live flags with `disabled` cleared),
    /// falling back to the generation defaults per role.
    #[must_use]
    pub(super) fn enabled_paints(
        &self,
        interaction: Md3InteractionState,
        generation: Md3SliderGeneration,
    ) -> Md3SliderEnabledPaints {
        let resolve = |property: &Option<Md3StateProperty<SemanticToken>>| {
            resolve_state_property(property.as_ref(), None, interaction).copied()
        };
        Md3SliderEnabledPaints {
            active_track: resolve(&self.active_track).unwrap_or(SemanticToken::Primary),
            inactive_track: resolve(&self.inactive_track)
                .unwrap_or_else(|| generation.inactive_track_token()),
            secondary_track: resolve(&self.secondary_track).unwrap_or(SemanticToken::Primary),
            thumb: resolve(&self.thumb).unwrap_or(SemanticToken::Primary),
            value_indicator: resolve(&self.value_indicator)
                .unwrap_or_else(|| generation.value_indicator_token()),
        }
    }

    /// Resolves the disabled paints against a disabled-only interaction
    /// (the spawn seed of WP-24-5): only the matching disabled/default
    /// slots of the dedicated disabled properties count, exactly like
    /// Flutter's separate `disabled*Color` fields.
    #[must_use]
    pub(super) fn disabled_paints(&self) -> Md3SliderDisabledPaints {
        let disabled_only = Md3InteractionState {
            disabled: true,
            ..Md3InteractionState::new()
        };
        let resolve = |property: &Option<Md3StateProperty<SemanticToken>>| {
            resolve_state_property(property.as_ref(), None, disabled_only).copied()
        };
        Md3SliderDisabledPaints {
            active_track: resolve(&self.disabled_active_track),
            inactive_track: resolve(&self.disabled_inactive_track),
            thumb: resolve(&self.disabled_thumb),
            secondary_track: resolve(&self.disabled_secondary_track),
        }
    }
}

/// Resolves the secondary track colour (T14): enabled it is `primary`
/// at 54 % in both generations (`secondaryActiveTrackColor`,
/// `slider.dart:2194,2284`); disabled it is `onSurface` at 12 % for
/// 2023 (`slider.dart:2197`) and at 38 % for 2024
/// (`slider.dart:2290`).
pub(super) fn slider_secondary_track_color(
    scheme: &Md3ColorScheme,
    generation: Md3SliderGeneration,
    disabled: bool,
) -> Color {
    if disabled {
        let alpha = match generation {
            Md3SliderGeneration::M2023 => 0.12,
            Md3SliderGeneration::M2024 => 0.38,
        };
        disabled_color(scheme, alpha)
    } else {
        scheme
            .color(SemanticToken::Primary)
            .with_alpha(SLIDER_SECONDARY_ALPHA)
    }
}

/// Emitted when a pointer starts interacting with a slider.
///
/// Mirrors `Slider.onChangeStart`, which Flutter fires once before the first
/// intermediate value (`slider.dart`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct Md3SliderChangeStart {
    /// The slider that received the pointer.
    pub entity: Entity,
    /// Value of the primary handle at the start of the interaction.
    pub value: f32,
    /// Upper value of a range slider, if any.
    pub range_end: Option<f32>,
}

/// Emitted when a slider interaction ends (WP-7/SL5).
///
/// Mirrors `Slider.onChangeEnd`, which Flutter fires after the final
/// change; the pointer path pairs it with [`Md3SliderChangeStart`] on
/// release/cancel, and the keyboard path brackets each adjustment with
/// the same Start/End pair.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct Md3SliderChangeEnd {
    /// The slider that received the interaction.
    pub entity: Entity,
    /// Value of the primary handle at the end of the interaction.
    pub value: f32,
    /// Upper value of a range slider, if any.
    pub range_end: Option<f32>,
}

/// Private marker for the filled (active) track segment of an MD3 slider.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderActiveTrack;

/// Private marker for the unfilled (inactive) track segment of an MD3 slider.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderInactiveTrack;

/// Private marker for the second (trailing) inactive track segment of a
/// gapped range slider, which paints past the upper thumb (`MAT-01`).
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderTrailingTrack;

/// Private marker for the end thumb's overlay halo of a range slider
/// (Flutter paints one disc per thumb, `range_slider.dart:1897-1929`).
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderEndOverlay;

/// State-layer halo painted around the primary slider thumb.
///
/// Flutter paints the overlay circle (`slider.dart` `_SliderOverlayShape`)
/// at the current state-layer alpha while the slider is hovered, pressed, or
/// dragged; the 100 ms reaction controller (`slider.dart:688`) fades it in
/// and out on `Curves.fastOutSlowIn` (`slider.dart:1204`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SliderOverlay {
    /// Owning slider entity.
    pub slider: Entity,
}

/// Invisible native-mapping measure for a slider's track inset.
///
/// `bevy_ui_widgets` derives its tap/drag track size from the first
/// [`SliderThumb`](bevy::ui_widgets::SliderThumb) descendant's measured
/// size (track = root size − thumb size, press adjusted by half the
/// thumb). Flutter maps both against the track rect inset by the
/// overlay radius at each end (`slider_parts.dart` `getPreferredRect`),
/// which is exactly the mapping a thumb-sized measure of
/// `2 * inset` produces; the visual handle stays its own size. The node
/// is `Pickable::IGNORE` and paints nothing.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderMeasureThumb;

/// Discrete tap-to-position animation of an MD3 slider.
///
/// Flutter animates the discrete position controller towards a tapped value
/// over `75 ms / distance` on `Curves.easeInOut` (`slider.dart:1278-1285`)
/// while the logical value (and the `onChanged` payload) already carries the
/// tapped stop.
///
/// `displayed_fraction` is the normalised position the thumb and track paint
/// from; it catches up to the logical value when the run settles.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Md3SliderTapAnimation {
    /// Normalised fraction currently painted.
    pub(super) displayed_fraction: f32,
    /// Fraction at the last retarget.
    pub(super) from_fraction: f32,
    /// Fraction the animation is heading towards.
    pub(super) to_fraction: f32,
    /// Seconds elapsed since the last retarget.
    pub(super) elapsed: f32,
    /// Choreographed duration in seconds for this run.
    pub(super) duration_secs: f32,
    /// Whether the animation is still in flight.
    pub(super) active: bool,
}

/// Enable/disable cross-fade of an MD3 slider.
///
/// Flutter cross-fades the track and thumb colours over 75 ms on
/// `Curves.easeInOut` (`slider.dart:628,1210`). `progress` is `1.0` for the
/// enabled colours and `0.0` for the disabled colours.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Md3SliderEnableTransition {
    /// Eased position, `1.0` enabled and `0.0` disabled.
    pub(super) progress: f32,
    /// Position at the last retarget.
    pub(super) from: f32,
    /// Position the transition is heading towards.
    pub(super) target: f32,
    /// Seconds elapsed since the last retarget.
    pub(super) elapsed: f32,
    /// Whether the transition is still in flight.
    pub(super) active: bool,
}

/// Reaction state of the slider overlay halo, kept on the slider root.
#[derive(Component, Debug, Clone, Copy)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "reaction progress flags mirror independent Flutter overlay-controller states"
)]
pub(crate) struct Md3SliderOverlayState {
    /// Eased reaction progress in `0.0..=1.0`.
    pub(super) progress: f32,
    /// Progress at the last retarget.
    pub(super) from: f32,
    /// Progress the reaction is heading towards (`1.0` while the halo shows).
    pub(super) target: f32,
    /// Seconds elapsed since the last retarget.
    pub(super) elapsed: f32,
    /// Whether the reaction is still in flight.
    pub(super) active: bool,
    /// Post-release latch mirroring Flutter's `_endInteraction` +
    /// `_updateForHover`/`_updateForFocus` (`slider.dart:1521-1533,1696-1710`):
    /// ending an interaction (or losing focus) reverses the overlay
    /// even if the slider stays hovered or focused, and only a fresh
    /// hover entry, focus gain, or new press forwards it again.
    /// `true` while that suppression holds.
    pub(super) overlay_suppressed: bool,
    /// Whether the previous frame was pressed/dragged, for the
    /// release-edge detection above.
    pub(super) was_engaged: bool,
    /// Whether the previous frame was focused, for the focus edges.
    pub(super) was_focused: bool,
    /// Whether the previous frame was hovered, for the hover-entry edge.
    pub(super) was_hovered: bool,
    /// Whether a thumb handle held the pointer last frame (per the
    /// picking `HoverMap`): the handles stay blocking-pickable for
    /// their press observers, so the root's own `PickingInteraction`
    /// never reports hover while the pointer rests on a thumb. The
    /// advance loop mirrors that hover onto the root's
    /// `Md3InteractionState::hovered` (and clears it back to the
    /// root's own picking state when the thumb loses the pointer),
    /// instead of making the handles non-blocking — non-blocking
    /// handles would also hover the root in the `HoverMap`, and
    /// `bevy_picking` would then deliver a second, direct
    /// press/drag event instance to the root that the native
    /// slider reads as a track click.
    pub(super) thumb_hovered: bool,
    /// Whether the pointer rested inside the start thumb's 48 dp
    /// overlay rect last frame (Flutter `hoveringStartThumb`,
    /// `range_slider.dart:1399-1419,1822-1826`).
    pub(super) hovering_start: bool,
    /// Whether the pointer rested inside the end thumb's 48 dp
    /// overlay rect last frame (Flutter `hoveringEndThumb`).
    pub(super) hovering_end: bool,
    /// Whether the end thumb was keyboard-focused last frame, for
    /// the end focus-disc repaint edge (the root's own
    /// `Md3InteractionState::focused` only tracks the start thumb).
    pub(super) was_upper_focused: bool,
    /// Whether the root (start thumb) was keyboard-focused last
    /// frame, for the start focus-disc repaint edge on blur/tab.
    pub(super) was_focused_start: bool,
    /// The thumb the last pointer selection picked (Flutter
    /// `_lastThumbSelection`, `range_slider.dart:1147,1592,1650`):
    /// `Some(true)` is the end thumb, `Some(false)` the start thumb,
    /// `None` while nothing was ever selected or the overlap pause
    /// cleared it. It survives release (Flutter never clears it in
    /// `_endInteraction`, `:1689-1704`) and drives which thumb paints
    /// as pressed (disc + pressed elevation, `:1859-1860,2020,2109`).
    pub(super) last_upper: Option<bool>,
}

/// Set while a pointer drag (not a plain tap) owns the slider.
///
/// The native widget emits the same intermediate `ValueChange` payloads for
/// a track tap and for the first step of a drag; Flutter only runs the
/// discrete position animation for the tap, so the tap animation consults
/// this marker to stay out of drags.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderPointerDragging;

/// Set at pointer release when the native drag-end final payload that
/// picking still owes the slider must be suppressed.
///
/// Picking delivers `PointerRelease` before `PointerDragEnd`
/// (`bevy_picking` events dispatch), and the release observer tears the
/// gesture gate and the upper-thumb ownership marker down. The native
/// slider's drag-end handler then emits its final `ValueChange` — from
/// the pre-gesture offset — after those markers are gone, so the
/// value-change observer would apply it: in `tapOnly` the value jumped
/// to the dragged-to position on release, and after an upper-thumb
/// range drag the lower value jumped. Flutter's `_endInteraction`
/// (`slider.dart:1621-1635`, `range_slider.dart:1431-1446`) only fires
/// `onChangeEnd`, never a new change. The release observer therefore
/// carries the suppression decision (computed from the gate snapshot
/// before teardown) across the release in this marker; the value-change
/// observer consumes it on the first final payload. Non-final payloads
/// pass through, and press/cancel/drag-start clear a stale marker when
/// a synthetic sequence never delivers the final payload.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderSuppressFinalPayload;

/// Set while a pointer gesture owns the slider and has fired
/// [`Md3SliderChangeStart`] but not yet [`Md3SliderChangeEnd`].
///
/// Flutter guards `_startInteraction`/`_endInteraction` with an `_active`
/// flag so each gesture brackets exactly once (`slider.dart:1580-1635`);
/// this marker is the ECS equivalent: press/drag-start set it (firing
/// Start only when absent), release/cancel clear it (firing End only when
/// present and the slider is not disabled).
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderGestureActive;

/// Set while the upper thumb of a range slider owns the pointer interaction.
///
/// Picking delivers press/drag events to every hovered entity, so a drag that
/// starts on the upper thumb also reaches the slider root, where the native
/// single-value slider would drive the *lower* handle to the pointer position
/// (the start thumb jumping to the drag point).
///
/// While this marker is present the native payload path is suppressed and
/// only the upper-thumb drag observer moves `range_end`; the lower value stays
/// put, mirroring Flutter's `RangeSlider` thumb selection (`range_slider.dart`
/// `_startInteraction` picks one thumb and drags only that one).
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderUpperThumbActive;

/// Pointer-gesture record for the interaction-mode gate (WP-10/T30), present
/// from a pointer press (or a press-less drag start) until release/cancel.
///
/// It remembers whether the gesture landed on a thumb. The press value needs
/// no separate record: suppressed payloads never mutate [`Md3SliderState`],
/// so the value the value-change observer re-asserts into the native mirror is
/// always the current state value; the painted thumb is gated before any
/// repaint.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderPointerGate {
    /// Whether the press/drag start landed on a primary or upper thumb.
    pub(super) on_thumb: bool,
    /// Range thumb chosen by the thumb selector for this gesture
    /// (MAT-02): `Some(true)` routes payloads to the upper handle,
    /// `Some(false)` to the lower one, `None` while undecided (the
    /// overlap pause at zero displacement, or a non-range slider).
    pub(super) range_upper: Option<bool>,
}

/// Drag-start anchor recorded for the RTL pointer conversion (MAT-01),
/// present from `PointerDragStart` until release/cancel.
///
/// It pairs the logical Material value at drag start with the native
/// `SliderValue` the native drag offsets its payloads from. The two can differ
/// after a snapped RTL track tap (the tap snaps the logical value into the
/// mirror without snapping the drag's native offset base), which is exactly
/// why both are recorded.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderDragAnchor {
    /// Logical state value at drag start.
    pub(super) logical: f32,
    /// Native `SliderValue` at drag start (the drag offset base).
    pub(super) native: f32,
}

/// Set by the thumb-registered press observers while a gesture that landed on
/// a thumb owns the slider (WP-10/T30).
///
/// `PointerPress` propagates with `PointerTraversal`, which rewrites the event
/// entity to each ancestor: by the time the root press observer runs, the
/// thumb origin is no longer visible in the event, so the thumb observers
/// (registered on the thumb entities themselves, like the upper-thumb
/// activation) record it here.
///
/// The value-change gate ORs this marker with the gate record.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderThumbPress;

/// Private marker for the primary (lower) handle of an MD3 slider.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderPrimaryThumb;

/// Private marker for the upper handle of a range slider.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderUpperThumb;

/// One discrete tick dot of an MD3 slider.
///
/// The normalised position lets the value-change path re-tint the dot when the
/// active span moves across it (`slider_defaults_m3.g.dart:35-38`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3SliderTick {
    /// Normalised position in `0.0..=1.0`.
    pub(super) position: f32,
}

/// Returns `true` when `position` lies inside the active track span.
pub(super) fn slider_tick_is_active(position: f32, start: f32, span: f32) -> bool {
    const EPSILON: f32 = 0.0001;
    position + EPSILON >= start && position <= start + span + EPSILON
}

/// Private marker for the secondary track segment (WP-6/SL5).
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderSecondaryTrack;

/// Private marker for the 2024 stop dot at the track maximum: it
/// paints with the active track role, so the live/fade repaint paths
/// find it by marker instead of by child position (WP-26-2).
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderStopDot;

/// Private marker for the 2024 range slider's leading stop dot at the
/// logical track minimum (`range_slider_parts.dart:1146-1153`); the
/// node also carries [`Md3SliderStopDot`] so the colour sync paints it
/// with the active track role.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderLeadingStopDot;

/// Private marker for the inset-icon dot at the track minimum (WP-6/SL2).
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3SliderInsetIcon;

/// Returns the theme text scale clamped to `max` (WP-13 helper pulled
/// forward into WP-6 for the indicator font, `slider.dart:971-978`
/// clamps the indicator scale to 1.3).
#[must_use]
pub(super) const fn clamped_text_scale(
    theme: &crate::foundations::theme::Md3Theme,
    max: f32,
) -> f32 {
    let cap = if max < 0.0 { 0.0 } else { max };
    theme.effective_text_scale().min(cap)
}

/// Opacity of the secondary active track segment (WP-10/MAT-10).
///
/// Flutter resolves `secondaryActiveTrackColor` to the primary role
/// at 54 % (`slider_theme.dart:342`, alpha `0x8a`; M3 defaults
/// `primary.withOpacity(0.54)`, `slider.dart:2194`).
pub(super) const SLIDER_SECONDARY_ALPHA: f32 = 0.54;

/// Opacity of a 2023 slider tick mark.
///
/// Flutter paints both 2023 tick roles at 38 % (`slider.dart:2206-2215`).
const SLIDER_TICK_ALPHA: f32 = 0.38;

/// Returns the active/inactive background colour for one tick (T15).
///
/// 2023 (`slider.dart:2206-2215`): `activeTickMarkColor` is
/// `onPrimary` at 38 % and `inactiveTickMarkColor` is
/// `onSurfaceVariant` at 38 %; both disabled variants dim to
/// `onSurface` at 38 %.
///
/// 2024 (`slider.dart:2296-2305`): both tick roles paint at 100 % —
/// `onPrimary` inside the active span, `onSecondaryContainer`
/// outside it — and the disabled variants are `onInverseSurface`
/// (active) and plain `onSurface` (inactive).
pub(super) fn slider_tick_color(
    scheme: &Md3ColorScheme,
    generation: Md3SliderGeneration,
    position: f32,
    start: f32,
    span: f32,
    disabled: bool,
) -> Color {
    let active = slider_tick_is_active(position, start, span);
    if generation.is_2024() {
        return if disabled {
            if active {
                scheme.color(SemanticToken::InverseOnSurface)
            } else {
                scheme.color(SemanticToken::OnSurface)
            }
        } else if active {
            scheme.color(SemanticToken::OnPrimary)
        } else {
            scheme.color(SemanticToken::OnSecondaryContainer)
        };
    }
    if disabled {
        return disabled_color(scheme, SLIDER_TICK_ALPHA);
    }
    if active {
        scheme
            .color(SemanticToken::OnPrimary)
            .with_alpha(SLIDER_TICK_ALPHA)
    } else {
        scheme
            .color(SemanticToken::OnSurfaceVariant)
            .with_alpha(SLIDER_TICK_ALPHA)
    }
}

/// Value indicator bubble of a slider.
///
/// Flutter shows the label in an `OverlayPortal` bubble above the thumb while a
/// discrete slider is dragged (`ShowValueIndicator.onlyForDiscrete`,
/// `slider.dart:886,1091-1106`) and animates it over 100 ms.
#[derive(Component, Debug, Clone, Copy)]
pub struct Md3SliderValueBubble {
    /// Owning slider entity.
    pub(super) slider: Entity,
    /// Whether the bubble is requested to be shown.
    pub(super) visible: bool,
    /// Eased `0.0..=1.0` pop-in progress; the bubble node scales by it.
    pub(super) progress: f32,
    /// Progress at the last show/hide retarget.
    pub(super) from_progress: f32,
    /// Progress the pop animation is heading towards.
    pub(super) target_progress: f32,
    /// Seconds elapsed since the last retarget.
    pub(super) elapsed: f32,
    /// Post-release hold countdown (WP-6/SL4): while set, the bubble
    /// stays visible for up to 500 ms after the drag ends.
    pub(super) hold_remaining: Option<f32>,
    /// Whether this bubble belongs to the range end thumb (Flutter
    /// paints both value indicators, one per thumb,
    /// `range_slider.dart:1979-2092,2322-2325`).
    pub(super) upper: bool,
}

/// Text child of a slider value indicator bubble.
#[derive(Component, Debug, Clone, Copy)]
pub struct Md3SliderValueBubbleText;

/// Formats the label shown in the value indicator.
///
/// Flutter prints the caller-supplied `label`; the crate derives it from the
/// current numeric value so hosts do not have to mirror every change.
pub(super) fn slider_value_text(value: f32) -> String {
    if value.fract().abs() <= f32::EPSILON {
        format!("{value:.0}")
    } else {
        let mut text = format!("{value:.2}");
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
        text
    }
}

/// Mirrors a logical value fraction into its painted position under
/// RTL (md-inputs WP-13/X3): the thumb percentage, track anchor, and
/// value-bubble centre all read `(1 - fraction)` so larger values
/// sit toward the leading (right) edge. Vertical sliders pass
/// `rtl == false` (no horizontal mirroring).
#[must_use]
pub(super) const fn display_fraction(fraction: f32, rtl: bool) -> f32 {
    if rtl { 1.0 - fraction } else { fraction }
}

/// Mirrors an active-track span start into its painted anchor:
/// under RTL the segment's left edge sits at `1 - (start + span)`.
#[must_use]
pub(super) const fn display_span_start(start: f32, span: f32, rtl: bool) -> f32 {
    if rtl { 1.0 - (start + span) } else { start }
}

/// One handle of a range slider (Flutter `Thumb`,
/// `range_slider.dart:610-647`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Md3RangeThumb {
    /// The lower (`start`) handle.
    Start,
    /// The upper (`end`) handle.
    End,
}

/// Port of Flutter's `_defaultRangeThumbSelector`
/// (`range_slider.dart:610-647`), in normalised (`0.0..=1.0`) track
/// fractions.
///
/// The touch radius is half of `max(thumb_width_dp, 48 dp)`
/// (`_minTouchTargetWidth`, `:426,618`). When both thumbs are inside it, the
/// drag displacement `dx_dp` chooses (negative towards the start under LTR,
/// mirrored under RTL) and a zero displacement selects nothing (the overlap
/// pause).
///
/// In every other case the thumb before the handles' midpoint wins
/// (`tap * 2 < start + end`, ties go to the end thumb).
#[must_use]
pub(super) const fn default_range_thumb_selector(
    rtl: bool,
    start: f32,
    end: f32,
    tap: f32,
    thumb_width_dp: f32,
    track_width_dp: f32,
    dx_dp: f32,
) -> Option<Md3RangeThumb> {
    let wider = if thumb_width_dp > SLIDER_TOUCH_TARGET_DP {
        thumb_width_dp
    } else {
        SLIDER_TOUCH_TARGET_DP
    };
    let touch_radius = wider / 2.0;
    let in_start = (tap - start).abs() * track_width_dp < touch_radius;
    let in_end = (tap - end).abs() * track_width_dp < touch_radius;
    if in_start && in_end {
        let towards_start = if rtl { dx_dp > 0.0 } else { dx_dp < 0.0 };
        let towards_end = if rtl { dx_dp < 0.0 } else { dx_dp > 0.0 };
        if towards_start {
            Some(Md3RangeThumb::Start)
        } else if towards_end {
            Some(Md3RangeThumb::End)
        } else {
            None
        }
    } else if tap * 2.0 < start + end {
        Some(Md3RangeThumb::Start)
    } else {
        Some(Md3RangeThumb::End)
    }
}

/// Converts a native `bevy_ui_widgets` slider payload into the logical
/// (Material) value for pointer gestures (MAT-01).
///
/// The native pipeline reports *visual* positions: a track tap snap is the
/// absolute visual fraction (`slider.dart:1560-1570` mirrors it with
/// `_getValueFromVisualPosition`), while a drag payload is the drag-start
/// offset plus the physical pointer delta, whose logical direction Flutter
/// negates under RTL (`slider.dart:1651-1655`).
///
/// Mirroring the absolute drag payload would jump the thumb whenever the
/// drag-start offset is not the track centre, so drag payloads mirror the
/// delta around the recorded [`Md3SliderDragAnchor`] instead.
///
/// The anchor's logical half is the pointer's logical position at drag start
/// (the snapped tap value for the selected thumb, or the paused tap), which
/// differs from the native offset base whenever the routed thumb is not the
/// lower one; in that case even LTR drags must apply the delta around the
/// anchor rather than the raw payload.
///
/// When the anchor pair agrees (the ordinary lower/single-thumb drag) and
/// under LTR the raw payload already is the logical value and passes through
/// bit-identical.
///
/// Payloads without a recorded pointer gesture (programmatic sets,
/// host-driven `ValueChange`s, the zero-stepped native keyboard path) are
/// already logical and pass through raw; vertical payloads (`rtl == false`
/// with an agreeing anchor) do as well.
#[must_use]
pub(super) const fn logical_pointer_value(
    rtl: bool,
    dragging: bool,
    gesture: bool,
    anchor: Option<Md3SliderDragAnchor>,
    fallback_logical: f32,
    fallback_native: f32,
    payload: f32,
    min: f32,
    max: f32,
) -> f32 {
    if dragging {
        let (logical, native) = match anchor {
            Some(anchor) => (anchor.logical, anchor.native),
            None => (fallback_logical, fallback_native),
        };
        if rtl {
            logical - (payload - native)
        } else if logical.to_bits() != native.to_bits() {
            logical + (payload - native)
        } else {
            payload
        }
    } else if rtl && gesture {
        min + max - payload
    } else {
        payload
    }
}

#[cfg(test)]
mod tests {
    use super::super::slider_state_ext::tick_layout;
    use super::{
        Md3RangeThumb, Md3ShowValueIndicator, Md3SliderAllowedInteraction, Md3SliderDragAnchor,
        Md3SliderGeneration, Md3SliderState, Md3SliderStyleProperties, SLIDER_DEFAULT_LENGTH_DP,
        default_range_thumb_selector, logical_pointer_value, normalize, ordered_finite_bounds,
        slider_secondary_span, slider_secondary_track_color, slider_tick_color, snap_and_clamp,
    };
    use crate::core::interaction::Md3InteractionState;
    use crate::foundations::color::{Md3ColorScheme, SemanticToken};
    use crate::foundations::state_layer::disabled_color;
    use crate::foundations::state_property::Md3StateProperty;
    use bevy::color::Alpha;

    #[test]
    fn tick_layout_radius_and_density() {
        // 2023 track 4: tick radius 1 (dot Ø2); 100 divisions over
        // the 192 dp default track space 1.92 dp apart < 3 * 2 = 6,
        // so ticks hide.
        assert_eq!(tick_layout(192.0, 100, 4.0), (1.0, false));
        assert_eq!(tick_layout(192.0, 4, 4.0), (1.0, true));
        // 2024 track 16: radius 4 (dot Ø8).
        assert_eq!(tick_layout(192.0, 4, 16.0).0, 4.0);
        assert_eq!(tick_layout(192.0, 0, 4.0), (1.0, false));
    }

    #[test]
    fn slider_normalize_and_snap_handle_nan() {
        assert_eq!(normalize(f32::NAN, 0.0, 1.0), 0.0);
        assert_eq!(normalize(0.5, f32::NAN, 1.0), 0.0);
        assert_eq!(normalize(0.5, 0.0, f32::NAN), 0.0);
        assert_eq!(snap_and_clamp(0.5, f32::NAN, 1.0, None), 0.0);
        assert_eq!(snap_and_clamp(f32::NAN, 0.0, 1.0, None), 0.0);
        assert_eq!(snap_and_clamp(0.5, 0.0, f32::NAN, None), 0.0);
        assert_eq!(snap_and_clamp(0.5, 0.0, f32::NAN, Some(4)), 0.0);
    }

    #[test]
    fn slider_ordered_finite_bounds_swaps_inverted_and_rejects_non_finite() {
        // MD3-05/MD3-06 shared bounds repair: finite pairs order
        // ascending (inverted pairs swap), any non-finite bound is
        // `None` so callers keep their degenerate-range fallback.
        assert_eq!(ordered_finite_bounds(0.0, 10.0), Some((0.0, 10.0)));
        assert_eq!(ordered_finite_bounds(10.0, 0.0), Some((0.0, 10.0)));
        assert_eq!(ordered_finite_bounds(5.0, 5.0), Some((5.0, 5.0)));
        assert_eq!(ordered_finite_bounds(f32::NAN, 1.0), None);
        assert_eq!(ordered_finite_bounds(0.0, f32::NAN), None);
        assert_eq!(ordered_finite_bounds(0.0, f32::INFINITY), None);
        assert_eq!(ordered_finite_bounds(f32::NEG_INFINITY, 1.0), None);
        // `snap_and_clamp` clamps/snaps inside the swapped range
        // instead of collapsing to `min` or panicking `clamp`.
        assert_eq!(snap_and_clamp(5.0, 10.0, 0.0, None), 5.0);
        assert_eq!(snap_and_clamp(15.0, 10.0, 0.0, None), 10.0);
        assert_eq!(snap_and_clamp(-5.0, 10.0, 0.0, None), 0.0);
        assert_eq!(snap_and_clamp(4.0, 10.0, 0.0, Some(2)), 5.0);
        // An extreme span whose step overflows to infinity keeps the
        // clamped value instead of panicking on a NaN snap.
        assert_eq!(snap_and_clamp(0.0, f32::MIN, f32::MAX, Some(2)), 0.0);
    }

    #[test]
    fn default_length_is_flutter_unbounded_preference() {
        // Flutter unbounded width: 144 dp minimum track plus the
        // 48 dp overlay part (`slider.dart:1216,1700`).
        assert!((SLIDER_DEFAULT_LENGTH_DP - 192.0).abs() < f32::EPSILON);
        assert!((SLIDER_DEFAULT_LENGTH_DP - (144.0 + 48.0)).abs() < f32::EPSILON);
    }

    #[test]
    fn secondary_span_only_when_secondary_past_value() {
        let mut state = Md3SliderState::new();
        state.set_bounds(0.0, 100.0);
        assert_eq!(slider_secondary_span(&state, 0.2), None, "no secondary set");
        state.secondary_track_value = Some(50.0);
        assert_eq!(slider_secondary_span(&state, 0.2), Some((0.2, 0.3)));
        assert_eq!(
            slider_secondary_span(&state, 0.5),
            None,
            "secondary == value paints nothing"
        );
        assert_eq!(
            slider_secondary_span(&state, 0.8),
            None,
            "secondary behind the value paints nothing"
        );
    }

    #[test]
    fn secondary_track_color_per_generation() {
        let scheme = Md3ColorScheme::default_light();
        for generation in [Md3SliderGeneration::M2023, Md3SliderGeneration::M2024] {
            assert_eq!(
                slider_secondary_track_color(&scheme, generation, false),
                scheme.color(SemanticToken::Primary).with_alpha(0.54),
                "enabled secondary is primary at 54 % in both generations"
            );
        }
        assert_eq!(
            slider_secondary_track_color(&scheme, Md3SliderGeneration::M2023, true),
            disabled_color(&scheme, 0.12)
        );
        assert_eq!(
            slider_secondary_track_color(&scheme, Md3SliderGeneration::M2024, true),
            disabled_color(&scheme, 0.38)
        );
    }

    #[test]
    fn tick_colors_per_generation() {
        let scheme = Md3ColorScheme::default_light();
        // 2023: both roles at 38 %, disabled onSurface at 38 %.
        assert_eq!(
            slider_tick_color(&scheme, Md3SliderGeneration::M2023, 0.1, 0.0, 0.5, false),
            scheme.color(SemanticToken::OnPrimary).with_alpha(0.38)
        );
        assert_eq!(
            slider_tick_color(&scheme, Md3SliderGeneration::M2023, 0.9, 0.0, 0.5, false),
            scheme
                .color(SemanticToken::OnSurfaceVariant)
                .with_alpha(0.38)
        );
        assert_eq!(
            slider_tick_color(&scheme, Md3SliderGeneration::M2023, 0.1, 0.0, 0.5, true),
            disabled_color(&scheme, 0.38)
        );
        // 2024: both roles at 100 % (onPrimary / onSecondaryContainer);
        // disabled active is onInverseSurface, inactive plain onSurface.
        assert_eq!(
            slider_tick_color(&scheme, Md3SliderGeneration::M2024, 0.1, 0.0, 0.5, false),
            scheme.color(SemanticToken::OnPrimary)
        );
        assert_eq!(
            slider_tick_color(&scheme, Md3SliderGeneration::M2024, 0.9, 0.0, 0.5, false),
            scheme.color(SemanticToken::OnSecondaryContainer)
        );
        assert_eq!(
            slider_tick_color(&scheme, Md3SliderGeneration::M2024, 0.1, 0.0, 0.5, true),
            scheme.color(SemanticToken::InverseOnSurface)
        );
        assert_eq!(
            slider_tick_color(&scheme, Md3SliderGeneration::M2024, 0.9, 0.0, 0.5, true),
            scheme.color(SemanticToken::OnSurface)
        );
    }

    #[test]
    fn snapped_paint_value_keeps_raw_state() {
        let mut state = Md3SliderState::new();
        state.set_bounds(0.0, 100.0);
        state.steps = Some(4);
        state.value = 30.0;
        assert_eq!(state.snapped_value(), 25.0);
        assert_eq!(state.value, 30.0, "stored state stays unsnapped");
    }

    #[test]
    fn keyboard_adjust_steps_and_rtl() {
        use bevy::input::keyboard::KeyCode;
        let mut state = Md3SliderState::new();
        state.set_bounds(0.0, 100.0);
        // Continuous: 5 % of range on all four arrows.
        assert_eq!(
            state.keyboard_adjust(40.0, KeyCode::ArrowRight, false),
            Some(45.0)
        );
        assert_eq!(
            state.keyboard_adjust(40.0, KeyCode::ArrowUp, false),
            Some(45.0)
        );
        assert_eq!(
            state.keyboard_adjust(40.0, KeyCode::ArrowDown, false),
            Some(35.0)
        );
        // RTL mirrors the horizontal keys only.
        assert_eq!(
            state.keyboard_adjust(40.0, KeyCode::ArrowRight, true),
            Some(35.0)
        );
        assert_eq!(
            state.keyboard_adjust(40.0, KeyCode::ArrowLeft, true),
            Some(45.0)
        );
        assert_eq!(
            state.keyboard_adjust(40.0, KeyCode::ArrowUp, true),
            Some(45.0),
            "Up is unaffected by RTL"
        );
        // Discrete: 1/divisions.
        state.steps = Some(4);
        assert_eq!(
            state.keyboard_adjust(0.0, KeyCode::ArrowRight, false),
            Some(25.0)
        );
        // Home/End jump to bounds (documented extension); clamp at ends.
        assert_eq!(state.keyboard_adjust(40.0, KeyCode::Home, false), Some(0.0));
        assert_eq!(
            state.keyboard_adjust(40.0, KeyCode::End, false),
            Some(100.0)
        );
        assert_eq!(
            state.keyboard_adjust(100.0, KeyCode::ArrowRight, false),
            Some(100.0),
            "clamped at max"
        );
        assert_eq!(state.keyboard_adjust(0.0, KeyCode::KeyA, false), None);
    }

    #[test]
    fn semantic_step_matches_flutter_action_unit() {
        // WP-10/T05: continuous sliders step by 5 % of the span
        // (`_adjustmentUnit`, slider.dart:1492-1505); discrete sliders
        // by 1/divisions (`_semanticActionUnit`, slider.dart:1980).
        let mut state = Md3SliderState::new();
        state.set_bounds(0.0, 100.0);
        assert_eq!(state.semantic_step(), 5.0);
        state.steps = Some(4);
        assert_eq!(state.semantic_step(), 25.0);
        state.steps = Some(0);
        assert_eq!(state.semantic_step(), 5.0, "zero divisions stay continuous");
        state.set_bounds(50.0, 50.0);
        assert_eq!(state.semantic_step(), 0.0, "degenerate span steps by 0");
    }

    #[test]
    fn allowed_interaction_mode_table() {
        // WP-10/T30: Flutter `SliderInteraction` defaults to
        // tapAndSlide (slider.dart:848) and only slideThumb demands a
        // thumb start (slider.dart:1589-1593).
        use bevy::ui_widgets::TrackClick;
        let tap_and_slide = Md3SliderAllowedInteraction::TapAndSlide;
        assert_eq!(
            Md3SliderAllowedInteraction::default(),
            tap_and_slide,
            "default is tapAndSlide"
        );
        assert!(tap_and_slide.allows_tap_snap() && tap_and_slide.allows_slide());
        assert!(Md3SliderAllowedInteraction::TapOnly.allows_tap_snap());
        assert!(!Md3SliderAllowedInteraction::TapOnly.allows_slide());
        assert!(!Md3SliderAllowedInteraction::SlideOnly.allows_tap_snap());
        assert!(Md3SliderAllowedInteraction::SlideOnly.allows_slide());
        assert!(!Md3SliderAllowedInteraction::SlideThumb.allows_tap_snap());
        assert!(Md3SliderAllowedInteraction::SlideThumb.allows_slide());
        assert!(Md3SliderAllowedInteraction::SlideThumb.requires_thumb());
        assert!(!Md3SliderAllowedInteraction::TapAndSlide.requires_thumb());
        assert!(!Md3SliderAllowedInteraction::SlideThumb.starts_gesture(false));
        assert!(Md3SliderAllowedInteraction::SlideThumb.starts_gesture(true));
        assert!(Md3SliderAllowedInteraction::SlideOnly.starts_gesture(false));
        assert_eq!(tap_and_slide.track_click(), TrackClick::Snap);
        assert_eq!(
            Md3SliderAllowedInteraction::TapOnly.track_click(),
            TrackClick::Snap
        );
        assert_eq!(
            Md3SliderAllowedInteraction::SlideOnly.track_click(),
            TrackClick::Drag
        );
        assert_eq!(
            Md3SliderAllowedInteraction::SlideThumb.track_click(),
            TrackClick::Drag
        );
    }

    #[test]
    fn generation_geometry_and_never_indicator() {
        let mut state = Md3SliderState::new();
        assert_eq!(state.track_thickness_dp(), 4.0, "2023 Md track is 4 dp");
        assert_eq!(state.handle_size_dp(), (20.0, 20.0));
        state.generation = Md3SliderGeneration::M2024;
        assert_eq!(state.track_thickness_dp(), 16.0);
        assert_eq!(state.handle_size_dp(), (4.0, 44.0));
        // T15: pressed/focused narrows the 2024 handle to 2 dp; the
        // 2023 thumb is interaction-independent.
        assert_eq!(state.handle_size_dp_for_interaction(true), (2.0, 44.0));
        assert_eq!(state.handle_size_dp_for_interaction(false), (4.0, 44.0));
        state.generation = Md3SliderGeneration::M2023;
        assert_eq!(state.handle_size_dp_for_interaction(true), (20.0, 20.0));
        // T15: enabled inactive-track tokens per generation.
        assert_eq!(
            Md3SliderGeneration::M2023.inactive_track_token(),
            SemanticToken::SurfaceContainerHighest
        );
        assert_eq!(
            Md3SliderGeneration::M2024.inactive_track_token(),
            SemanticToken::SecondaryContainer
        );
        assert!(!Md3ShowValueIndicator::Never.shows(true, true));
        assert!(Md3ShowValueIndicator::OnDrag.shows(false, true));
    }

    #[test]
    fn range_separation_generations_discrete_and_symmetric() {
        // MAT-03 Flutter values: M2 separation 8 dp
        // (`range_slider.dart:2152`), M3-2024 0 dp (`:2233`), discrete
        // always 0 (`:1007-1008`); both setters clamp symmetrically
        // (start at `end - separation`, `:1417-1420`; end at
        // `start + separation`, `:1421-1426`).
        assert_eq!(Md3SliderGeneration::M2023.min_thumb_separation_dp(), 8.0);
        assert_eq!(Md3SliderGeneration::M2024.min_thumb_separation_dp(), 0.0);

        let mut state = Md3SliderState::range();
        state.set_bounds(0.0, 100.0);
        let _ = state.set_value(20.0);
        let _ = state.set_range_end(80.0);
        // 2023 continuous over the 192 dp default track:
        // separation = 100 * 8 / 192 = 4.1667 value units.
        let clamped_low = state.set_value(95.0);
        assert!(
            (clamped_low - (80.0 - 100.0 * 8.0 / 192.0)).abs() < 1e-3,
            "lower handle clamps at end - separation, got {clamped_low}"
        );
        let clamped_high = state.set_range_end(50.0);
        assert!(
            (clamped_high - 80.0).abs() < 1e-3,
            "upper handle clamps at value + separation, got {clamped_high}"
        );

        // 2024: equal handles are reachable from both setters.
        let mut state = Md3SliderState::range();
        state.set_bounds(0.0, 100.0);
        state.generation = Md3SliderGeneration::M2024;
        let _ = state.set_value(80.0);
        assert_eq!(state.set_range_end(80.0), 80.0, "2024 allows equality");
        assert_eq!(state.set_value(80.0), 80.0, "2024 allows equality");

        // Discrete (2023): separation is 0 regardless of generation.
        let mut state = Md3SliderState::range();
        state.set_bounds(0.0, 100.0);
        state.steps = Some(10);
        let _ = state.set_value(80.0);
        assert_eq!(state.set_range_end(80.0), 80.0, "discrete allows equality");
        assert_eq!(state.set_value(80.0), 80.0, "discrete allows equality");
    }

    #[test]
    fn range_thumb_selector_matches_flutter() {
        // MAT-02, `_defaultRangeThumbSelector` (`range_slider.dart:610-647`):
        // track 200 dp, thumb 20 dp -> touch radius max(20, 48)/2 = 24 dp.
        let select = |rtl: bool, start: f32, end: f32, tap: f32, dx: f32| {
            default_range_thumb_selector(rtl, start, end, tap, 20.0, 200.0, dx)
        };
        // Outside both touch targets: midpoint rule, tie goes to end.
        assert_eq!(
            select(false, 0.2, 0.8, 0.48, 0.0),
            Some(Md3RangeThumb::Start)
        );
        assert_eq!(select(false, 0.2, 0.8, 0.52, 0.0), Some(Md3RangeThumb::End));
        assert_eq!(select(false, 0.2, 0.8, 0.5, 0.0), Some(Md3RangeThumb::End));
        // Only the start thumb within touch radius: still closest.
        assert_eq!(
            select(false, 0.2, 0.8, 0.25, 3.0),
            Some(Md3RangeThumb::Start)
        );
        assert_eq!(
            select(false, 0.2, 0.8, 0.75, -3.0),
            Some(Md3RangeThumb::End)
        );
        // Overlap: both within 24 dp of tap 0.45 (10 dp each way).
        assert_eq!(
            select(false, 0.4, 0.5, 0.45, 0.0),
            None,
            "zero displacement pauses selection"
        );
        assert_eq!(
            select(false, 0.4, 0.5, 0.45, -1.0),
            Some(Md3RangeThumb::Start)
        );
        assert_eq!(select(false, 0.4, 0.5, 0.45, 1.0), Some(Md3RangeThumb::End));
        // RTL mirrors the displacement direction.
        assert_eq!(
            select(true, 0.4, 0.5, 0.45, 1.0),
            Some(Md3RangeThumb::Start)
        );
        assert_eq!(select(true, 0.4, 0.5, 0.45, -1.0), Some(Md3RangeThumb::End));
        assert_eq!(select(true, 0.4, 0.5, 0.45, 0.0), None);
    }

    #[test]
    fn logical_pointer_value_mirrors_snap_and_drag() {
        // MAT-01 Flutter references: visual->logical mirror for taps
        // (`slider.dart:1560-1570`), negated drag delta under RTL
        // (`slider.dart:1651-1655`).
        let anchor = |logical: f32, native: f32| Some(Md3SliderDragAnchor { logical, native });
        // LTR and vertical (rtl == false) pass payloads through.
        assert_eq!(
            logical_pointer_value(
                false,
                true,
                true,
                anchor(20.0, 20.0),
                20.0,
                20.0,
                30.0,
                0.0,
                100.0
            ),
            30.0
        );
        // RTL tap snap: absolute visual mirror (left edge is max).
        assert_eq!(
            logical_pointer_value(true, false, true, None, 20.0, 20.0, 10.0, 0.0, 100.0),
            90.0
        );
        assert_eq!(
            logical_pointer_value(true, false, true, None, 20.0, 20.0, 90.0, 0.0, 100.0),
            10.0
        );
        // LTR drag routed to the upper thumb (anchor logical 70 at
        // the tap, native base still the lower mirror 20): the delta
        // applies around the anchor, not the raw payload.
        assert_eq!(
            logical_pointer_value(
                false,
                true,
                true,
                anchor(70.0, 20.0),
                0.0,
                0.0,
                32.5,
                0.0,
                100.0
            ),
            82.5
        );
        // RTL drag from a thumb (anchor logical == native): a payload
        // 12.5 past the anchor (physical right) decreases the value.
        assert_eq!(
            logical_pointer_value(
                true,
                true,
                true,
                anchor(20.0, 20.0),
                0.0,
                0.0,
                32.5,
                0.0,
                100.0
            ),
            7.5
        );
        // RTL drag after a snapped tap (anchor logical 90, native base
        // still the raw visual 10): physical right still decreases.
        assert_eq!(
            logical_pointer_value(
                true,
                true,
                true,
                anchor(90.0, 10.0),
                0.0,
                0.0,
                22.5,
                0.0,
                100.0
            ),
            77.5
        );
        // No recorded gesture: programmatic payloads stay logical.
        assert_eq!(
            logical_pointer_value(true, false, false, None, 20.0, 20.0, 30.0, 0.0, 100.0),
            30.0
        );
        // Dragging without an anchor falls back to the pre-drag pair.
        assert_eq!(
            logical_pointer_value(true, true, true, None, 20.0, 20.0, 32.5, 0.0, 100.0),
            7.5
        );
    }

    #[test]
    fn live_enabled_paints_resolve_hover_pressed_focused_dragged() {
        // WP-26-2/MAT-31: per-state variants of the stored properties
        // resolve against the living interaction (Flutter
        // `WidgetStateProperty.resolveWith` in each
        // `SliderThemeData` colour resolver), with resolver order
        // pressed > dragged > hovered > focused > default.
        let style = Md3SliderStyleProperties {
            active_track: Some(
                Md3StateProperty::constant(SemanticToken::Primary)
                    .with_hovered(SemanticToken::Tertiary)
                    .with_pressed(SemanticToken::Error)
                    .with_focused(SemanticToken::Secondary)
                    .with_dragged(SemanticToken::Surface),
            ),
            ..Md3SliderStyleProperties::default()
        };
        assert!(style.has_any_property());
        let paints = |interaction: Md3InteractionState| {
            style.enabled_paints(interaction, Md3SliderGeneration::M2023)
        };
        let resting = paints(Md3InteractionState::new());
        assert_eq!(resting.active_track, SemanticToken::Primary);
        // Generation defaults fill the unset roles.
        assert_eq!(
            resting.inactive_track,
            SemanticToken::SurfaceContainerHighest
        );
        assert_eq!(resting.thumb, SemanticToken::Primary);
        assert_eq!(resting.value_indicator, SemanticToken::Primary);
        let hovered = paints(Md3InteractionState {
            hovered: true,
            focused: true,
            ..Md3InteractionState::new()
        });
        assert_eq!(hovered.active_track, SemanticToken::Tertiary);
        let pressed = paints(Md3InteractionState {
            pressed: true,
            hovered: true,
            ..Md3InteractionState::new()
        });
        assert_eq!(pressed.active_track, SemanticToken::Error);
        let focused = paints(Md3InteractionState {
            focused: true,
            ..Md3InteractionState::new()
        });
        assert_eq!(focused.active_track, SemanticToken::Secondary);
        let dragged = paints(Md3InteractionState {
            dragged: true,
            hovered: true,
            ..Md3InteractionState::new()
        });
        assert_eq!(dragged.active_track, SemanticToken::Surface);
        // 2024 defaults: secondaryContainer inactive, inverseSurface bubble.
        let gen24 = Md3SliderStyleProperties::default()
            .enabled_paints(Md3InteractionState::new(), Md3SliderGeneration::M2024);
        assert_eq!(gen24.inactive_track, SemanticToken::SecondaryContainer);
        assert_eq!(gen24.value_indicator, SemanticToken::InverseSurface);
        assert!(!Md3SliderStyleProperties::default().has_any_property());
    }

    #[test]
    fn disabled_paints_read_only_the_disabled_properties() {
        // Flutter keeps `disabledActiveTrackColor` & friends separate
        // from the enabled fields: a constant enabled property must
        // not become the disabled paint.
        let style = Md3SliderStyleProperties {
            active_track: Some(Md3StateProperty::constant(SemanticToken::Error)),
            disabled_active_track: Some(Md3StateProperty::constant(SemanticToken::Tertiary)),
            ..Md3SliderStyleProperties::default()
        };
        let disabled = style.disabled_paints();
        assert_eq!(disabled.active_track, Some(SemanticToken::Tertiary));
        assert_eq!(disabled.inactive_track, None);
        assert_eq!(disabled.thumb, None);
    }
}

#[cfg(test)]
mod property_tests {
    use super::{normalize, ordered_finite_bounds, snap_and_clamp};
    use crate::components::test_strategies::{any_f32, finite_f32};
    use proptest::prelude::*;

    fn non_finite_f32() -> impl Strategy<Value = f32> {
        prop_oneof![Just(f32::NAN), Just(f32::INFINITY), Just(f32::NEG_INFINITY),]
    }

    fn any_steps() -> impl Strategy<Value = Option<u32>> {
        prop_oneof![
            Just(None),
            Just(Some(0)),
            Just(Some(1)),
            Just(Some(u32::MAX)),
            any::<u32>().prop_map(Some),
        ]
    }

    proptest! {
        #[test]
        fn normalize_is_finite_and_bounded(
            value in any_f32(),
            min in any_f32(),
            max in any_f32(),
        ) {
            let normalized = normalize(value, min, max);
            prop_assert!(
                normalized.is_finite(),
                "normalize({value}, {min}, {max}) = {normalized}"
            );
            prop_assert!((0.0..=1.0).contains(&normalized));
        }

        #[test]
        fn normalize_maps_ordered_finite_bounds_to_unit_endpoints(
            min in finite_f32(),
            max in finite_f32(),
        ) {
            let (low, high) = if min <= max { (min, max) } else { (max, min) };
            if low < high {
                prop_assert_eq!(normalize(low, low, high).to_bits(), 0.0_f32.to_bits());
                prop_assert_eq!(normalize(high, low, high).to_bits(), 1.0_f32.to_bits());
            } else {
                prop_assert_eq!(normalize(low, low, high).to_bits(), 0.0_f32.to_bits());
            }
        }

        #[test]
        fn ordered_finite_bounds_orders_finite_pairs_and_rejects_non_finite(
            min in any_f32(),
            max in any_f32(),
        ) {
            match ordered_finite_bounds(min, max) {
                Some((low, high)) => {
                    prop_assert!(min.is_finite() && max.is_finite());
                    prop_assert!(low <= high);
                    prop_assert!(
                        (low.to_bits() == min.to_bits() && high.to_bits() == max.to_bits())
                            || (low.to_bits() == max.to_bits()
                                && high.to_bits() == min.to_bits())
                    );
                }
                None => {
                    prop_assert!(!min.is_finite() || !max.is_finite());
                }
            }
        }

        #[test]
        fn snap_and_clamp_always_returns_a_finite_value(
            value in any_f32(),
            min in any_f32(),
            max in any_f32(),
            steps in any_steps(),
        ) {
            let result = snap_and_clamp(value, min, max, steps);
            prop_assert!(
                result.is_finite(),
                "snap_and_clamp({value}, {min}, {max}, {steps:?}) = {result}"
            );
        }

        #[test]
        fn snap_and_clamp_stays_within_ordered_finite_bounds(
            value in any_f32(),
            min in finite_f32(),
            max in finite_f32(),
            steps in any_steps(),
        ) {
            let result = snap_and_clamp(value, min, max, steps);
            let (low, high) = if min <= max { (min, max) } else { (max, min) };
            prop_assert!(
                result.is_finite() && result >= low && result <= high,
                "result={result} bounds=[{low}, {high}]"
            );
        }

        #[test]
        fn snap_and_clamp_matches_clamp_without_steps_for_finite_values(
            value in finite_f32(),
            min in finite_f32(),
            max in finite_f32(),
        ) {
            let result = snap_and_clamp(value, min, max, None);
            let (low, high) = if min <= max { (min, max) } else { (max, min) };
            prop_assert_eq!(result.to_bits(), value.clamp(low, high).to_bits());
        }

        #[test]
        fn snap_and_clamp_with_zero_steps_equals_continuous(
            value in any_f32(),
            min in any_f32(),
            max in any_f32(),
        ) {
            let continuous = snap_and_clamp(value, min, max, None);
            let zero_steps = snap_and_clamp(value, min, max, Some(0));
            prop_assert_eq!(zero_steps.to_bits(), continuous.to_bits());
        }

        #[test]
        fn snap_and_clamp_collapses_equal_finite_bounds(
            value in any_f32(),
            bound in finite_f32(),
            steps in any_steps(),
        ) {
            let result = snap_and_clamp(value, bound, bound, steps);
            prop_assert!(result.is_finite());
            let same = result.to_bits() == bound.to_bits()
                || (result.to_bits().trailing_zeros() >= 31
                    && bound.to_bits().trailing_zeros() >= 31);
            prop_assert!(
                same,
                "result={result} bits={:#x}, bound={bound} bits={:#x}",
                result.to_bits(),
                bound.to_bits()
            );
        }

        #[test]
        fn snap_and_clamp_non_finite_value_returns_min(
            value in non_finite_f32(),
            min in finite_f32(),
            max in any_f32(),
            steps in any_steps(),
        ) {
            let result = snap_and_clamp(value, min, max, steps);
            prop_assert_eq!(result.to_bits(), min.to_bits());
        }

        #[test]
        fn snap_and_clamp_non_finite_min_returns_zero(
            value in any_f32(),
            min in non_finite_f32(),
            max in any_f32(),
            steps in any_steps(),
        ) {
            let result = snap_and_clamp(value, min, max, steps);
            prop_assert_eq!(result.to_bits(), 0.0_f32.to_bits());
        }

        #[test]
        fn snap_and_clamp_non_finite_max_is_finite_and_above_min(
            value in finite_f32(),
            min in finite_f32(),
            max in non_finite_f32(),
            steps in any_steps(),
        ) {
            let result = snap_and_clamp(value, min, max, steps);
            prop_assert!(result.is_finite());
            prop_assert!(result >= min);
        }
    }
}

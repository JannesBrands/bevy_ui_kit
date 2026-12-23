//! Status indicators: badges, progress, and loading.

use crate::{f32_to_u8, f32_to_usize};
use std::f32::consts::TAU;

use bevy::color::Color;
use bevy::ecs::component::Component;

use crate::foundations::color::{Md3ColorScheme, SemanticToken};

use super::constants::{
    CIRCULAR_INDETERMINATE_DURATION_SECS, CIRCULAR_INDETERMINATE_ROTATION_SECS,
    CIRCULAR_PROGRESS_SIZE_2024_DP, CIRCULAR_PROGRESS_SIZE_DP, CIRCULAR_PROGRESS_STROKE_DP,
    CIRCULAR_TRACK_PADDING_2024_DP, DEFAULT_TRACK_GAP_DP, DEFAULT_TRACK_HEIGHT_DP,
    FOUR_COLOR_TOKENS, INDETERMINATE_DURATION_SECS, LINEAR_TRACK_RADIUS_2024_DP,
    TRACK_GAP_RAMP_THRESHOLD, WAVE_DURATION_SECS, WAVE_INDETERMINATE_FILL_DURATION_SECS,
};
use super::progress_nodes::fast_out_slow_in;
use bevy_ui_foundation::numeric::{finite_or, fraction_or, non_negative_or, positive_or};

/// Layout family of a progress indicator.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ProgressShape {
    /// Horizontal bar with an inline fill.
    #[default]
    Linear,
    /// Ring with an arc sweep.
    Circular,
}

/// Completion mode of a progress indicator.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub enum Md3ProgressKind {
    /// The progress is known; the value is clamped to `0.0..=1.0`.
    Determinate(f32),
    /// The duration is unknown and the indicator animates continuously.
    #[default]
    Indeterminate,
}

impl Md3ProgressKind {
    /// Returns the determinate value, or `None` while indeterminate.
    #[must_use]
    pub const fn value(self) -> Option<f32> {
        match self {
            Self::Determinate(value) => Some(value),
            Self::Indeterminate => None,
        }
    }

    /// Returns `true` for [`Self::Indeterminate`].
    #[must_use]
    pub const fn is_indeterminate(self) -> bool {
        matches!(self, Self::Indeterminate)
    }
}

/// Alignment of the circular stroke within its ring box.
///
/// Mirrors Flutter's `strokeAlign` constants
/// (`progress_indicator.dart:1024-1038`):
///
/// * `strokeAlignInside = -1.0`: the stroke is drawn fully inside the ring
///   path.
/// * `strokeAlignCenter = 0.0`: the stroke is centred on the ring path.
/// * `strokeAlignOutside = 1.0`: the stroke is drawn fully outside the ring
///   path.
///
/// The 2023 style defaults to [`Self::Center`]; the post-2023 style defaults
/// to [`Self::Inside`] (`progress_indicator.dart:1549,1596`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ProgressStrokeAlign {
    /// Stroke drawn fully inside the ring path (Flutter `-1.0`).
    Inside,
    /// Stroke centred on the ring path (Flutter `0.0`).
    #[default]
    Center,
    /// Stroke drawn fully outside the ring path (Flutter `1.0`).
    Outside,
}

impl Md3ProgressStrokeAlign {
    /// Returns Flutter's numeric alignment factor (`-1.0`, `0.0` or `1.0`).
    #[must_use]
    pub const fn factor(self) -> f32 {
        match self {
            Self::Inside => -1.0,
            Self::Center => 0.0,
            Self::Outside => 1.0,
        }
    }

    /// Snaps a Flutter `strokeAlign` factor onto the nearest enum variant.
    ///
    /// Values below `-0.5` are [`Self::Inside`], above `0.5` are
    /// [`Self::Outside`], everything between is [`Self::Center`]. Non-finite
    /// factors snap to [`Self::Center`].
    #[must_use]
    pub const fn from_factor(factor: f32) -> Self {
        if !factor.is_finite() {
            Self::Center
        } else if factor <= -0.5 {
            Self::Inside
        } else if factor >= 0.5 {
            Self::Outside
        } else {
            Self::Center
        }
    }
}

/// The trailing stop dot of a progress indicator.
///
/// The stop indicator marks the end of the track so the component remains
/// understandable without relying on colour alone (WCAG non-text contrast).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3ProgressEndStop {
    /// Position along the track in `0.0..=1.0`; always the trailing edge.
    pub offset_fraction: f32,
    /// Diameter of the stop dot in device-independent pixels.
    pub diameter_dp: f32,
}

/// Animated state of a linear or circular progress indicator.
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-mirroring state fields (wavy/year2023/end_stop/four_color); hosts read and write them directly"
)]
pub struct Md3ProgressState {
    /// Layout family.
    pub shape: Md3ProgressShape,
    /// Completion mode and value.
    pub kind: Md3ProgressKind,
    /// Track thickness in device-independent pixels.
    pub track_height_dp: f32,
    /// Selects Flutter's pre-2024 progress style (`year2023`).
    ///
    /// The 2023 style is the Flutter default (`progress_indicator.dart:595`):
    /// no stop dot and no track gap. Selecting the post-2023 style derives
    /// both (see [`Self::set_year2023`]); an explicit stop opt-in through
    /// `Md3ProgressIndicator::with_end_stop` always wins.
    pub year2023: bool,
    /// Requested track gap in device-independent pixels.
    ///
    /// Only honoured outside the 2023 style; the effective gap is
    /// [`Self::effective_track_gap_dp`]. The stored default is Flutter's
    /// 2024 default of 4 dp.
    pub track_gap_dp: f32,
    /// Circular stroke width in device-independent pixels (Flutter's
    /// `strokeWidth`, default 4 dp).
    pub stroke_width_dp: f32,
    /// Explicit circular diameter in device-independent pixels (Flutter's
    /// `constraints` minimum), or `None` for the year-aware default
    /// (36 dp under the 2023 style, 40 dp post-2023).
    pub size_dp: Option<f32>,
    /// Explicit circular track padding in device-independent pixels
    /// (Flutter's `padding`/`circularTrackPadding`), or `None` for the
    /// year-aware default (0 dp under the 2023 style, 4 dp post-2023).
    ///
    /// Only the uniform padding Flutter defaults to (`EdgeInsets.all`) is
    /// modelled; asymmetric per-edge padding is not.
    pub circular_track_padding_dp: Option<f32>,
    /// Explicit circular stroke alignment, or `None` for the year-aware
    /// default ([`Md3ProgressStrokeAlign::Center`] under the 2023 style,
    /// [`Md3ProgressStrokeAlign::Inside`] post-2023).
    pub stroke_align: Option<Md3ProgressStrokeAlign>,
    /// Enables the Expressive wavy track.
    pub wavy: bool,
    /// Shows the accessible stop indicator at the end of the track.
    ///
    /// Defaults to `false` under the 2023 style; the post-2023 style and the
    /// builder's `with_end_stop` enable it.
    pub end_stop: bool,
    /// Normalized animation phase in `0.0..1.0`.
    pub phase: f32,
    /// Normalized indeterminate circular cycle in `0.0..1.0`.
    ///
    /// The cycle is `1333 ms` long; the head sweep runs over the first half,
    /// the tail sweep over the second half (`progress_indicator.dart:1060-1066`).
    pub circular_phase: f32,
    /// Normalized clockwise rotation of the indeterminate circular arc.
    ///
    /// Advances over `2222 ms` so the arc keeps turning while it grows and
    /// shrinks (`_rotationTween`, `progress_indicator.dart:1067`).
    pub circular_rotation: f32,
    /// Normalized wavy-track phase in `0.0..1.0`.
    pub wave_phase: f32,
    /// Cycles the active colour through [`FOUR_COLOR_TOKENS`] while the
    /// circular indicator is indeterminate.
    pub four_color: bool,
    /// Explicit active-indicator colour, overriding the semantic role.
    pub color_override: Option<Color>,
    /// Explicit track colour, overriding the semantic role.
    pub track_color_override: Option<Color>,
    /// Explicit stop-dot colour, overriding the semantic role.
    pub stop_color_override: Option<Color>,
    /// Theme active-indicator role stamped at spawn from the effective
    /// progress theme (WP-24-5).
    ///
    /// Wins over the four-colour cycle and the primary default, loses to
    /// [`Self::color_override`].
    pub theme_color_token: Option<SemanticToken>,
    /// Theme track role stamped at spawn (WP-24-5); loses to
    /// [`Self::track_color_override`].
    pub theme_track_token: Option<SemanticToken>,
    /// Theme stop-dot role stamped at spawn (WP-24-5); loses to
    /// [`Self::stop_color_override`].
    pub theme_stop_token: Option<SemanticToken>,
    /// Explicit accessible label, overriding the role-derived name.
    pub semantics_label: Option<String>,
    /// Explicit accessible value string, overriding the numeric range.
    pub semantics_value: Option<String>,
    /// Explicit linear track corner radius in device-independent pixels.
    pub track_radius_dp: Option<f32>,
    /// Explicit stop-dot radius in device-independent pixels.
    pub stop_radius_dp: Option<f32>,
}

impl Default for Md3ProgressState {
    fn default() -> Self {
        Self::new(Md3ProgressShape::Linear, Md3ProgressKind::Indeterminate)
    }
}

impl Md3ProgressState {
    /// Creates a progress state with the default track height and no stop dot.
    ///
    /// The stop dot is off because the default style is the 2023 style
    /// (`year2023: true`, `progress_indicator.dart:595,1130`); selecting the
    /// post-2023 style derives it.
    #[must_use]
    pub const fn new(shape: Md3ProgressShape, kind: Md3ProgressKind) -> Self {
        Self {
            shape,
            kind,
            track_height_dp: DEFAULT_TRACK_HEIGHT_DP,
            year2023: true,
            track_gap_dp: DEFAULT_TRACK_GAP_DP,
            stroke_width_dp: CIRCULAR_PROGRESS_STROKE_DP,
            size_dp: None,
            circular_track_padding_dp: None,
            stroke_align: None,
            wavy: false,
            end_stop: false,
            phase: 0.0,
            circular_phase: 0.0,
            circular_rotation: 0.0,
            wave_phase: 0.0,
            four_color: false,
            color_override: None,
            track_color_override: None,
            stop_color_override: None,
            theme_color_token: None,
            theme_track_token: None,
            theme_stop_token: None,
            semantics_label: None,
            semantics_value: None,
            track_radius_dp: None,
            stop_radius_dp: None,
        }
    }

    /// Returns the clamped determinate value, or `None` while indeterminate.
    #[must_use]
    pub const fn value(&self) -> Option<f32> {
        match self.kind {
            Md3ProgressKind::Determinate(value) => Some(fraction_or(value, 0.0)),
            Md3ProgressKind::Indeterminate => None,
        }
    }

    /// Returns `true` while the indicator has no known completion value.
    #[must_use]
    pub const fn is_indeterminate(&self) -> bool {
        self.kind.is_indeterminate()
    }

    /// Returns `true` when the Expressive wavy track is enabled.
    #[must_use]
    pub const fn is_wavy(&self) -> bool {
        self.wavy
    }

    /// Returns `true` when the four-colour cycle applies to this indicator.
    ///
    /// The cycle is honoured only for a circular, indeterminate, flat
    /// indicator; every other combination silently keeps the primary role.
    #[must_use]
    pub const fn four_color_active(&self) -> bool {
        self.four_color
            && !self.wavy
            && matches!(self.shape, Md3ProgressShape::Circular)
            && matches!(self.kind, Md3ProgressKind::Indeterminate)
    }

    /// Returns the active colour-cycle step in `0..4`, when the cycle applies.
    ///
    /// The spinner walks one step per quarter of the `1.8 s` indeterminate
    /// cycle, so the four colours change every `450 ms`.
    #[must_use]
    pub fn four_color_index(&self) -> Option<usize> {
        self.four_color_active()
            .then(|| f32_to_usize(self.phase.clamp(0.0, 1.0) * 4.0).min(3))
    }

    /// Returns the active-indicator token, honouring the four-colour cycle.
    ///
    /// WP-24-5: a stamped theme token wins over the cycle (Flutter's
    /// theme `color` is a constant value colour, not a cycling one);
    /// an explicit [`Self::color_override`] still wins over both at
    /// paint time ([`Self::indicator_paint_color`]).
    #[must_use]
    pub fn indicator_paint_token(&self) -> SemanticToken {
        if self.color_override.is_none()
            && let Some(token) = self.theme_color_token
        {
            return token;
        }
        self.four_color_index()
            .map_or(SemanticToken::Primary, |index| FOUR_COLOR_TOKENS[index])
    }

    /// Resolves the painted active-indicator colour.
    ///
    /// An explicit [`Self::color_override`] wins over the four-colour cycle and
    /// the primary role.
    #[must_use]
    pub fn indicator_paint_color(&self, scheme: &Md3ColorScheme) -> Color {
        self.color_override
            .unwrap_or_else(|| scheme.color(self.indicator_paint_token()))
    }

    /// Resolves the painted track colour.
    #[must_use]
    pub fn track_paint_color(&self, scheme: &Md3ColorScheme) -> Color {
        self.track_color_override
            .unwrap_or_else(|| scheme.color(self.track_paint_token()))
    }

    /// Returns the track token a theme binding should carry: the stamped
    /// theme track role, else the secondary-container default.
    #[must_use]
    pub fn track_paint_token(&self) -> SemanticToken {
        self.theme_track_token.unwrap_or_else(Self::track_token)
    }

    /// Resolves the painted stop-dot colour.
    #[must_use]
    pub fn stop_paint_color(&self, scheme: &Md3ColorScheme) -> Color {
        self.stop_color_override.unwrap_or_else(|| {
            self.theme_stop_token.map_or_else(
                || Self::indicator_color(scheme),
                |token| scheme.color(token),
            )
        })
    }

    /// Returns the stop-dot token a theme binding should carry: the
    /// stamped theme stop role, else `primary` like
    /// [`Self::stop_paint_color`] (`progress_indicator.dart:1632`).
    #[must_use]
    pub fn stop_paint_token(&self) -> SemanticToken {
        self.theme_stop_token.unwrap_or(SemanticToken::Primary)
    }

    /// Enables or disables the four-colour cycle.
    pub const fn set_four_color(&mut self, four_color: bool) {
        self.four_color = four_color;
    }

    /// Returns the completion percentage rounded to a whole number.
    ///
    /// Flutter formats the determinate semantics value with the percentage
    /// rounded (`value * 100` passed through `round()`,
    /// `progress_indicator.dart:146-160`), so a value of `0.125` reports
    /// `13`, not the truncated `12`.
    #[must_use]
    pub const fn percent(&self) -> Option<u8> {
        match self.kind {
            Md3ProgressKind::Determinate(value) => {
                Some(f32_to_u8(fraction_or(value, 0.0).mul_add(100.0, 0.5)))
            }
            Md3ProgressKind::Indeterminate => None,
        }
    }

    /// Returns the normalized fill fraction.
    ///
    /// Determinate indicators return their value; indeterminate indicators
    /// return the animated phase.
    #[must_use]
    pub const fn fill_fraction(&self) -> f32 {
        match self.kind {
            Md3ProgressKind::Determinate(value) => fraction_or(value, 0.0),
            Md3ProgressKind::Indeterminate => self.phase,
        }
    }

    /// Returns the circular sweep angle in radians.
    ///
    /// Determinate indicators return their value scaled to a full turn; the
    /// spawned ring paints that fraction with `Md3ProgressArcTick` steps
    /// rather than quantising it to border quarters. Indeterminate indicators
    /// use a three-quarter arc.
    #[must_use]
    pub const fn circular_sweep_radians(&self) -> f32 {
        match self.kind {
            Md3ProgressKind::Determinate(value) => fraction_or(value, 0.0) * TAU,
            Md3ProgressKind::Indeterminate => 0.75 * TAU,
        }
    }

    /// Returns the `(start, sweep)` of the indeterminate circular arc.
    ///
    /// Both angles are radians clockwise from the top of the ring, matching the
    /// `Md3ProgressArcTick` layout. The mapping ports Flutter's
    /// `_CircularProgressIndicatorPainter`:
    ///
    /// * `head` grows with `Interval(0.0..0.5, fastOutSlowIn)`,
    /// * `tail` catches up with `Interval(0.5..1.0, fastOutSlowIn)`,
    /// * `offset` advances linearly over the same `1333 ms` cycle,
    /// * `rotation` advances independently over `2222 ms`,
    /// * `arcSweep = max((head - tail) * 3/2 π, 0)`.
    ///
    /// Determinate states fall back to the fixed `0..value` arc.
    #[must_use]
    pub fn circular_indeterminate_arc(&self) -> (f32, f32) {
        if self.value().is_some() {
            return (0.0, self.circular_sweep_radians());
        }
        let p = self.circular_phase.clamp(0.0, 1.0);
        let head = fast_out_slow_in((p * 2.0).min(1.0));
        let tail = if p <= 0.5 {
            0.0
        } else {
            fast_out_slow_in((p - 0.5) * 2.0)
        };
        let rotation = self.circular_rotation.rem_euclid(1.0);
        let offset = p;
        let start = offset.mul_add(
            std::f32::consts::FRAC_PI_2,
            rotation.mul_add(TAU, tail * 1.5 * std::f32::consts::PI),
        );
        let sweep = f32::mul_add(
            tail * 1.5,
            -std::f32::consts::PI,
            head * 1.5 * std::f32::consts::PI,
        )
        .max(0.001);
        (start.rem_euclid(TAU), sweep)
    }

    /// Returns the wavy-track amplitude in device-independent pixels.
    ///
    /// The amplitude is zero for a flat track.
    #[must_use]
    pub const fn wave_amplitude_dp(&self) -> f32 {
        if self.wavy {
            self.track_height_dp * 0.5
        } else {
            0.0
        }
    }

    /// Returns the wave phase the wavy track actually paints, in `0.0..1.0`.
    ///
    /// Determinate indicators always paint the static reference wave at phase
    /// zero, whatever `wave_phase` holds: Flutter only runs its controller
    /// for indeterminate tracks and resets it to zero otherwise
    /// (`communication.dart:582,598-600,622`).
    ///
    /// Indeterminate indicators paint their wrapped [`Self::wave_phase`],
    /// which [`Self::advance`] cycles over [`WAVE_DURATION_SECS`] and Reduced
    /// Motion pins at zero.
    #[must_use]
    pub const fn effective_wave_phase(&self) -> f32 {
        match self.kind {
            Md3ProgressKind::Determinate(_) => 0.0,
            Md3ProgressKind::Indeterminate => {
                let phase = finite_or(self.wave_phase, 0.0);
                phase - phase.floor()
            }
        }
    }

    /// Returns the fill fraction the wavy track paints, if it is clipped.
    ///
    /// Determinate indicators clip at their value. Indeterminate indicators
    /// clip at the sweeping fill
    /// `(wave_phase * WAVE_DURATION_SECS / WAVE_INDETERMINATE_FILL_DURATION_SECS) % 1.0`:
    /// with the `1800 ms` wave cycle that is a linear `0.0..1.0` sawtooth
    /// every `1400 ms`, exactly the Flutter gallery mapping
    /// `(controller * 1800 / 1400) % 1.0` (`communication.dart:619-620`).
    /// Under Reduced Motion an indeterminate track is unclipped (`None`, every
    /// dot active), matching the gallery's `fill == null` reference frame
    /// (`communication.dart:619-622,694`).
    #[must_use]
    pub const fn wave_fill_fraction(&self, reduced_motion: bool) -> Option<f32> {
        match self.kind {
            Md3ProgressKind::Determinate(value) => Some(fraction_or(value, 0.0)),
            Md3ProgressKind::Indeterminate if !reduced_motion => {
                let cycles = self.effective_wave_phase()
                    * (WAVE_DURATION_SECS / WAVE_INDETERMINATE_FILL_DURATION_SECS);
                Some(cycles - cycles.floor())
            }
            Md3ProgressKind::Indeterminate => None,
        }
    }

    /// Returns the accessible stop indicator when enabled.
    ///
    /// The M3 stop dot is `4 dp` across and shrinks with a thinner track
    /// (`stopIndicatorRadius = 2`, clamped to half the track height).
    #[must_use]
    pub const fn end_stop(&self) -> Option<Md3ProgressEndStop> {
        if self.end_stop {
            let diameter = match self.stop_radius_dp {
                Some(radius) => radius * 2.0,
                None if self.track_height_dp < 4.0 => self.track_height_dp.max(2.0),
                None => 4.0,
            };
            Some(Md3ProgressEndStop {
                offset_fraction: 1.0,
                diameter_dp: diameter,
            })
        } else {
            None
        }
    }

    /// Sets a determinate value, clamped to `0.0..=1.0`.
    pub const fn set_value(&mut self, value: f32) {
        self.kind = Md3ProgressKind::Determinate(fraction_or(value, 0.0));
    }

    /// Switches the indicator to indeterminate mode.
    pub const fn set_indeterminate(&mut self) {
        self.kind = Md3ProgressKind::Indeterminate;
    }

    /// Enables or disables the wavy track.
    pub const fn set_wavy(&mut self, wavy: bool) {
        self.wavy = wavy;
    }

    /// Shows or hides the accessible stop indicator.
    pub const fn set_end_stop(&mut self, visible: bool) {
        self.end_stop = visible;
    }

    /// Selects the 2023 style (`year2023`) or the post-2023 style.
    ///
    /// The post-2023 style derives the stop dot (`end_stop = true`) and the
    /// 4 dp track gap; the 2023 style derives neither. A stop dot requested
    /// explicitly after this call (builder `with_end_stop` / [`Self::set_end_stop`])
    /// still wins inside the 2023 style.
    pub const fn set_year2023(&mut self, year2023: bool) {
        self.year2023 = year2023;
        self.end_stop = !year2023;
    }

    /// Returns `true` under Flutter's pre-2024 (2023) progress style.
    #[must_use]
    pub const fn is_year2023(&self) -> bool {
        self.year2023
    }

    /// Returns the track gap actually painted, in device-independent pixels.
    ///
    /// The gap exists only in the post-2023 style: Flutter resolves it to
    /// `null` under `year2023` regardless of any widget value
    /// (`progress_indicator.dart:619-621,1156-1158`). A stored gap of `0`
    /// hides it explicitly.
    #[must_use]
    pub const fn effective_track_gap_dp(&self) -> f32 {
        if self.year2023 {
            0.0
        } else {
            non_negative_or(self.track_gap_dp, DEFAULT_TRACK_GAP_DP)
        }
    }

    /// Sets the requested track gap, repairing invalid values to the default.
    pub const fn set_track_gap(&mut self, gap_dp: f32) {
        self.track_gap_dp = non_negative_or(gap_dp, DEFAULT_TRACK_GAP_DP);
    }

    /// Returns the circular stroke width actually painted, in `dp`.
    #[must_use]
    pub const fn effective_stroke_width_dp(&self) -> f32 {
        positive_or(self.stroke_width_dp, CIRCULAR_PROGRESS_STROKE_DP)
    }

    /// Sets the circular stroke width, repairing non-positive values.
    pub const fn set_stroke_width(&mut self, stroke_width_dp: f32) {
        self.stroke_width_dp = positive_or(stroke_width_dp, CIRCULAR_PROGRESS_STROKE_DP);
    }

    /// Returns the default circular diameter of the selected style, in `dp`:
    /// 36 dp under the 2023 style (`progress_indicator.dart:1552`), 40 dp
    /// post-2023 (`progress_indicator.dart:1599-1602`).
    #[must_use]
    pub const fn default_size_dp(&self) -> f32 {
        if self.year2023 {
            CIRCULAR_PROGRESS_SIZE_DP
        } else {
            CIRCULAR_PROGRESS_SIZE_2024_DP
        }
    }

    /// Returns the circular diameter actually painted, in `dp`.
    ///
    /// An explicit [`Self::size_dp`] wins; without one the year-aware
    /// default applies (see [`Self::default_size_dp`]).
    #[must_use]
    pub const fn effective_size_dp(&self) -> f32 {
        match self.size_dp {
            Some(size_dp) => positive_or(size_dp, self.default_size_dp()),
            None => self.default_size_dp(),
        }
    }

    /// Sets the circular diameter, repairing non-positive values to the
    /// year-aware default.
    pub const fn set_size(&mut self, size_dp: f32) {
        self.size_dp = Some(positive_or(size_dp, self.default_size_dp()));
    }

    /// Returns the default circular track padding of the selected style, in
    /// `dp`: 0 dp under the 2023 style, 4 dp post-2023
    /// (`circularTrackPadding`, `progress_indicator.dart:1608`).
    #[must_use]
    pub const fn default_circular_track_padding_dp(&self) -> f32 {
        if self.year2023 {
            0.0
        } else {
            CIRCULAR_TRACK_PADDING_2024_DP
        }
    }

    /// Returns the circular track padding actually painted, in `dp`.
    ///
    /// An explicit [`Self::circular_track_padding_dp`] wins (including an
    /// explicit `0`, which suppresses the post-2023 padding); without one
    /// the year-aware default applies.
    #[must_use]
    pub const fn effective_circular_track_padding_dp(&self) -> f32 {
        match self.circular_track_padding_dp {
            Some(padding_dp) if padding_dp.is_finite() && padding_dp >= 0.0 => padding_dp,
            Some(_) | None => self.default_circular_track_padding_dp(),
        }
    }

    /// Sets the circular track padding; negative or non-finite values
    /// repair to the year-aware default.
    pub const fn set_circular_track_padding(&mut self, padding_dp: f32) {
        self.circular_track_padding_dp = Some(non_negative_or(
            padding_dp,
            self.default_circular_track_padding_dp(),
        ));
    }

    /// Returns the circular stroke alignment actually painted.
    ///
    /// An explicit [`Self::stroke_align`] wins, otherwise the year-aware
    /// default applies (2023: [`Md3ProgressStrokeAlign::Center`], post-2023:
    /// [`Md3ProgressStrokeAlign::Inside`]; `progress_indicator.dart:1549,1596`).
    #[must_use]
    pub const fn effective_stroke_align(&self) -> Md3ProgressStrokeAlign {
        match self.stroke_align {
            Some(align) => align,
            None if self.year2023 => Md3ProgressStrokeAlign::Center,
            None => Md3ProgressStrokeAlign::Inside,
        }
    }

    /// Sets the circular stroke alignment.
    pub const fn set_stroke_align(&mut self, align: Md3ProgressStrokeAlign) {
        self.stroke_align = Some(align);
    }

    /// Returns the centreline radius of the painted circular arc, in `dp`.
    ///
    /// Flutter insets the arc rect by
    /// `strokeOffset = strokeWidth / 2 * -strokeAlign`
    /// (`progress_indicator.dart:719-721`), so the centreline radius is
    /// `size / 2 + strokeWidth / 2 * alignFactor`:
    ///
    /// * inside alignment paints at `(size - stroke) / 2`,
    /// * centre alignment paints at `size / 2`,
    /// * outside alignment paints at `(size + stroke) / 2`.
    ///
    /// The padding box does not enter: Flutter pads *around* the 40 dp
    /// constraints box (`progress_indicator.dart:1183-1185`).
    #[must_use]
    pub const fn effective_centreline_radius_dp(&self) -> f32 {
        let radius = (self.effective_stroke_width_dp() * 0.5).mul_add(
            self.effective_stroke_align().factor(),
            self.effective_size_dp() * 0.5,
        );
        if radius > 0.0 { radius } else { 0.0 }
    }

    /// Returns the linear track corner radius actually painted, in `dp`.
    ///
    /// An explicit [`Self::track_radius_dp`] wins; without one the 2023
    /// style paints square corners (`0`, Flutter's `null` border radius,
    /// `progress_indicator.dart:1555-1569`) and the post-2023 style rounds
    /// by 2 dp (`borderRadius` token, `progress_indicator.dart:1627`).
    #[must_use]
    pub const fn effective_track_radius_dp(&self) -> f32 {
        match self.track_radius_dp {
            Some(radius) if radius.is_finite() && radius >= 0.0 => radius,
            _ if self.year2023 => 0.0,
            _ => LINEAR_TRACK_RADIUS_2024_DP,
        }
    }

    /// Returns the effective linear track gap at `value`, in `dp`.
    ///
    /// Flutter scales the gap linearly from `0` to the full gap over the
    /// first 1 % of the value (`getEffectiveTrackGapFraction`,
    /// `progress_indicator.dart:256-260` with
    /// `_kTrackGapRampDownThreshold = 0.01`, `:30`), so the gap never pops
    /// in abruptly. The returned value is the ramp applied to
    /// [`Self::effective_track_gap_dp`].
    #[must_use]
    pub const fn effective_track_gap_dp_at(&self, value: f32) -> f32 {
        let gap = self.effective_track_gap_dp();
        let clamped = fraction_or(value, 0.0).min(TRACK_GAP_RAMP_THRESHOLD);
        gap * clamped / TRACK_GAP_RAMP_THRESHOLD
    }

    /// Returns the effective linear track gap at `value` as a fraction of
    /// a track `track_width_dp` wide (`trackGapFraction` in
    /// `progress_indicator.dart:262`).
    ///
    /// A non-positive or non-finite width yields `0.0` (the un-gapped layout).
    #[must_use]
    pub const fn effective_track_gap_fraction(&self, value: f32, track_width_dp: f32) -> f32 {
        if !track_width_dp.is_finite() || track_width_dp <= 0.0 {
            return 0.0;
        }
        self.effective_track_gap_dp_at(value) / track_width_dp
    }

    /// Returns the fraction at which the determinate linear track starts
    /// painting.
    ///
    /// This is the value plus the ramped effective gap, mirroring
    /// `trackStartFraction` (`progress_indicator.dart:267-269`). The fill
    /// itself always spans `0..value`.
    #[must_use]
    pub const fn linear_track_start_fraction(&self, value: f32, track_width_dp: f32) -> f32 {
        let value = fraction_or(value, 0.0);
        value + self.effective_track_gap_fraction(value, track_width_dp)
    }

    /// Returns the determinate circular fraction the painted arc covers.
    ///
    /// The post-2023 track gap shortens the arc at its end: the visible
    /// fraction drops by the gap angle (`gap / centreline radius`, mirroring
    /// Flutter's `trackGap / arcRadius` in `progress_indicator.dart:732-741`)
    /// so the stop dot — which stays at the value angle — floats one gap past
    /// the arc end.
    ///
    /// Indeterminate states return `None`.
    #[must_use]
    pub const fn circular_visible_fraction(&self) -> Option<f32> {
        match self.kind {
            Md3ProgressKind::Determinate(value) => {
                let value = fraction_or(value, 0.0);
                let gap = self.effective_track_gap_dp();
                if gap <= 0.0 {
                    return Some(value);
                }
                let radius = self.effective_centreline_radius_dp();
                if radius <= 0.0 {
                    return Some(value);
                }
                let gap_fraction = gap / radius / TAU;
                let visible = value - gap_fraction;
                Some(if visible > 0.0 { visible } else { 0.0 })
            }
            Md3ProgressKind::Indeterminate => None,
        }
    }

    /// Returns `true` when a determinate circular ring paints its inactive
    /// track.
    ///
    /// Flutter's post-2023 defaults paint the determinate track in
    /// `secondaryContainer` and no track at all while indeterminate
    /// (`circularTrackColor`, `progress_indicator.dart:1590`); the 2023
    /// defaults paint no track.
    ///
    /// An explicit track-colour override (Flutter's `backgroundColor`) or a
    /// theme track role (`circularTrackColor`) paints the determinate track
    /// in either style.
    #[must_use]
    pub const fn circular_track_active(&self) -> bool {
        self.value().is_some()
            && (!self.year2023
                || self.track_color_override.is_some()
                || self.theme_track_token.is_some())
    }

    /// Sets the track height.
    ///
    /// Flutter only asserts a positive `minHeight`; there is no upper bound
    /// (`progress_indicator.dart:433-438`), so heights above the former
    /// 24 dp ceiling are kept and only non-positive or non-finite values are
    /// repaired to the default.
    pub const fn set_track_height(&mut self, height_dp: f32) {
        self.track_height_dp = positive_or(height_dp, DEFAULT_TRACK_HEIGHT_DP);
    }

    /// Advances the animation by `delta_secs`.
    ///
    /// Reduced Motion freezes the indeterminate phase at a representative
    /// quarter cycle, stops the wavy-track animation, and pins the circular
    /// animation to its static reference arc.
    ///
    /// Determinate indicators always mirror their value in [`Self::phase`]
    /// and hold `wave_phase` at zero: only indeterminate tracks travel, so a
    /// determinate wavy track stands still at its value no matter how much
    /// time passes.
    pub const fn advance(&mut self, delta_secs: f32, reduced_motion: bool) {
        if reduced_motion {
            self.phase = match self.kind {
                Md3ProgressKind::Determinate(value) => fraction_or(value, 0.0),
                Md3ProgressKind::Indeterminate => 0.25,
            };
            self.circular_phase = 0.0;
            self.circular_rotation = 0.0;
            self.wave_phase = 0.0;
            return;
        }
        if !delta_secs.is_finite() || delta_secs <= 0.0 {
            return;
        }
        match self.kind {
            Md3ProgressKind::Determinate(value) => {
                self.phase = fraction_or(value, 0.0);
                self.wave_phase = 0.0;
            }
            Md3ProgressKind::Indeterminate => {
                let next = self.phase + delta_secs / INDETERMINATE_DURATION_SECS;
                self.phase = next - next.floor();
                let next_wave = self.wave_phase + delta_secs / WAVE_DURATION_SECS;
                self.wave_phase = next_wave - next_wave.floor();
                if matches!(self.shape, Md3ProgressShape::Circular) {
                    let next =
                        self.circular_phase + delta_secs / CIRCULAR_INDETERMINATE_DURATION_SECS;
                    self.circular_phase = next - next.floor();
                    let next =
                        self.circular_rotation + delta_secs / CIRCULAR_INDETERMINATE_ROTATION_SECS;
                    self.circular_rotation = next - next.floor();
                }
            }
        }
    }

    /// Resolves the track background role.
    ///
    /// Flutter paints the inactive linear and determinate circular track in
    /// `secondaryContainer`; the helper matches the spawned surface.
    #[must_use]
    pub const fn track_color(scheme: &Md3ColorScheme) -> Color {
        scheme.secondary_container
    }

    /// Resolves the active indicator role.
    #[must_use]
    pub const fn indicator_color(scheme: &Md3ColorScheme) -> Color {
        scheme.primary
    }

    /// Returns the track background token.
    ///
    /// This is [`SemanticToken::SecondaryContainer`], matching Flutter's
    /// inactive track and the `Md3ProgressIndicator` spawn.
    #[must_use]
    pub const fn track_token() -> SemanticToken {
        SemanticToken::SecondaryContainer
    }

    /// Returns the active indicator token.
    #[must_use]
    pub const fn indicator_token() -> SemanticToken {
        SemanticToken::Primary
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stroke_align_from_factor_snaps_non_finite_to_center() {
        for factor in [f32::NAN, f32::NEG_INFINITY, f32::INFINITY] {
            assert_eq!(
                Md3ProgressStrokeAlign::from_factor(factor),
                Md3ProgressStrokeAlign::Center,
                "factor {factor} should snap to Center"
            );
        }
        assert_eq!(
            Md3ProgressStrokeAlign::from_factor(-1.0),
            Md3ProgressStrokeAlign::Inside
        );
        assert_eq!(
            Md3ProgressStrokeAlign::from_factor(-0.5),
            Md3ProgressStrokeAlign::Inside
        );
        assert_eq!(
            Md3ProgressStrokeAlign::from_factor(0.0),
            Md3ProgressStrokeAlign::Center
        );
        assert_eq!(
            Md3ProgressStrokeAlign::from_factor(0.5),
            Md3ProgressStrokeAlign::Outside
        );
        assert_eq!(
            Md3ProgressStrokeAlign::from_factor(1.0),
            Md3ProgressStrokeAlign::Outside
        );
    }
}

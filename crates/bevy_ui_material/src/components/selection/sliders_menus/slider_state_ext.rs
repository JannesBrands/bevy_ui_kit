//! Generation tick/stop, track-gap and slider semantics helpers
//! (md-inputs WP-30-2), split from `slider_state.rs` for the LOC limit.

use super::slider_state::{Md3SliderGeneration, Md3SliderState, ordered_finite_bounds};
use crate::core::a11y::Md3A11yMeta;
use crate::{f32_to_i32, u32_to_f32};

impl Md3SliderGeneration {
    /// Default track gap in logical pixels: 2023's rounded-rect track
    /// has no gap, while 2024's `GappedSliderTrackShape` uses 6 dp
    /// (`_SliderDefaultsM3.trackGap`, `slider.dart:2373`).
    #[must_use]
    pub const fn default_track_gap_dp(self) -> f32 {
        match self {
            Self::M2023 => 0.0,
            Self::M2024 => 6.0,
        }
    }

    /// Default tick-mark radius in logical pixels: 2023 uses one
    /// quarter of the track height (4 dp track -> 1 dp radius), while
    /// 2024 pins `RoundSliderTickMarkShape(tickMarkRadius: 2)`
    /// (`slider.dart:2351`).
    #[must_use]
    pub const fn default_tick_radius_dp(self, track_dp: f32) -> f32 {
        match self {
            Self::M2023 => track_dp / 4.0,
            Self::M2024 => 2.0,
        }
    }
}

impl Md3SliderState {
    /// Returns the effective track gap in logical pixels (WP-30-2;
    /// a valid themed `trackGap` override wins, an invalid one repairs
    /// to the generation default).
    #[must_use]
    pub const fn track_gap_dp(&self) -> f32 {
        match self.track_gap_dp {
            Some(gap) if gap.is_finite() && gap >= 0.0 => gap,
            _ => self.generation.default_track_gap_dp(),
        }
    }

    /// Returns the effective tick-mark radius in logical pixels
    /// (WP-30-2): 2024's themed `RoundSliderTickMarkShape` pins 2 dp
    /// instead of tracking a quarter of the 16 dp track.
    #[must_use]
    pub const fn tick_radius_dp(&self) -> f32 {
        self.generation
            .default_tick_radius_dp(self.track_thickness_dp())
    }

    /// Formats one slider value for accessibility: the host
    /// `semanticFormatterCallback` when installed, otherwise
    /// Flutter's normalised percent (`"${(value * 100).round()}%"`,
    /// `slider.dart:1970-1975`).
    #[must_use]
    pub fn semantic_value_text(&self, value: f32) -> String {
        if let Some(formatter) = self.semantic_formatter {
            return formatter(value);
        }
        let percent = f32_to_i32((normalize(value, self.min, self.max) * 100.0).round());
        format!("{percent}%")
    }

    /// Formats the values one semantic increment and decrement action
    /// would land on: `clamp(value ± semantic_step())` formatted with
    /// [`Self::semantic_value_text`] (Flutter
    /// `SliderSemantics.increasedValue` / `decreasedValue`,
    /// `slider.dart:1976-1985`).
    #[must_use]
    pub fn semantic_neighbor_texts(&self, value: f32) -> (String, String) {
        let step = self.semantic_step();
        // `f32::clamp` panics on NaN bounds; report the value itself
        // as both neighbours instead (as for a non-finite value).
        // Finite bounds go through the shared ordered-bounds repair
        // (MD3-05/MD3-06), so a directly-assigned inverted pair swaps
        // instead of inverting the clamp range.
        let Some((low, high)) = ordered_finite_bounds(self.min, self.max) else {
            let text = self.semantic_value_text(value);
            return (text.clone(), text);
        };
        if !value.is_finite() {
            let text = self.semantic_value_text(value);
            return (text.clone(), text);
        }
        let increased = (value + step).clamp(low, high);
        let decreased = (value - step).clamp(low, high);
        (
            self.semantic_value_text(increased),
            self.semantic_value_text(decreased),
        )
    }

    /// Writes a handle's current value and its increment/decrement
    /// announcements into `meta` (Flutter
    /// `SliderSemantics`, `slider.dart:1963-1985`).
    pub fn write_semantic_value(&self, meta: &mut Md3A11yMeta, value: f32) {
        let (increased, decreased) = self.semantic_neighbor_texts(value);
        meta.numeric_value = Some(f64::from(value));
        meta.value_text = Some(self.semantic_value_text(value));
        meta.increased_value = Some(increased);
        meta.decreased_value = Some(decreased);
    }
}

/// Resolves tick dot `(radius, visible)` for a measured track width
/// (WP-6/SL2): radius is `track / 4` (`slider.dart:1817` tick radius),
/// and ticks hide when spacing drops below three tick widths
/// (density suppression, `slider.dart:2302-2305`).
#[cfg(test)]
#[must_use]
pub(super) fn tick_layout(width_dp: f32, divisions: u32, track_dp: f32) -> (f32, bool) {
    tick_layout_with_radius(width_dp, divisions, track_dp / 4.0)
}

/// Generation-aware tick layout (WP-30-2): resolves the generation's
/// tick-mark radius (2024 pins 2 dp) and the same spacing-density
/// suppression as [`tick_layout`].
#[must_use]
pub(super) fn tick_layout_for_generation(
    width_dp: f32,
    divisions: u32,
    track_dp: f32,
    generation: Md3SliderGeneration,
) -> (f32, bool) {
    tick_layout_with_radius(
        width_dp,
        divisions,
        generation.default_tick_radius_dp(track_dp),
    )
}

/// Normalises `value` into `0.0..=1.0`.
pub(super) const fn normalize(value: f32, min: f32, max: f32) -> f32 {
    // NaN comparisons are all false, so a NaN input would slip past
    // `max <= min` and poison the ratio; degenerate/non-finite inputs
    // normalise to `0.0`.
    if !value.is_finite() || !min.is_finite() || !max.is_finite() || max <= min {
        return 0.0;
    }
    let span = max - min;
    // A finite range whose endpoints are far apart can overflow `span`
    // to infinity (`f32::MIN..=f32::MAX`); `(value - min) / span` then
    // yields `inf / inf = NaN` at the upper bound. Scale both terms by
    // half for that case so the ratio stays finite and the endpoints
    // still map to `0.0`/`1.0`.
    let ratio = if span.is_finite() {
        (value - min) / span
    } else {
        min.mul_add(-0.5, value * 0.5) / min.mul_add(-0.5, max * 0.5)
    };
    if ratio.is_nan() {
        0.0
    } else {
        ratio.clamp(0.0, 1.0)
    }
}

/// Shared tick radius/density helper.
fn tick_layout_with_radius(width_dp: f32, divisions: u32, radius: f32) -> (f32, bool) {
    if divisions == 0 || width_dp <= 0.0 || !width_dp.is_finite() {
        return (radius, false);
    }
    let spacing = width_dp / u32_to_f32(divisions);
    let tick_width = radius * 2.0;
    (radius, spacing >= tick_width * 3.0)
}

#[cfg(test)]
mod tests {
    use super::super::slider_state::Md3SliderState;

    #[test]
    fn slider_semantic_neighbor_texts_survive_invalid_bounds() {
        let mut state = Md3SliderState::new();
        state.value = 0.5;
        // Inverted finite bounds swap through the shared repair; the
        // degenerate (negative) span steps by 0, so both neighbours
        // describe the clamped value itself.
        state.min = 10.0;
        state.max = 0.0;
        let (inc, dec) = state.semantic_neighbor_texts(5.0);
        assert!(!inc.is_empty() && !dec.is_empty());
        assert_eq!(inc, dec);

        state.min = f32::NAN;
        state.max = f32::NAN;
        let (inc, dec) = state.semantic_neighbor_texts(0.5);
        assert!(!inc.is_empty() && !dec.is_empty());

        // Ordered bounds keep the Flutter ±5 % neighbours.
        state.min = 0.0;
        state.max = 100.0;
        let (inc, dec) = state.semantic_neighbor_texts(50.0);
        assert_eq!(inc, "55%");
        assert_eq!(dec, "45%");
    }
}

//! Shared numeric helpers for all three crates.
//!
//! Cubic-bezier easing, sanitizers, interpolation, motion primitives, text
//! indexing, and the int<->float cast helpers live here so the foundation,
//! Cupertino, and Material Design 3 crates never copy a solver, a clamp
//! helper, or a cast `as` behind a reasoned `#[allow]` again.

use bevy::color::Color;
use bevy::ui::{UiTransform, Val, Val2};

/// Evaluates a CSS-style cubic-bezier easing at `t`, solving `x(u) = t` first.
///
/// Control points are `(x1, y1)` and `(x2, y2)` with implicit endpoints
/// `(0, 0)` and `(1, 1)`. Newton-Raphson runs first with a bisection
/// fallback for flat derivatives. Non-finite `t` maps to `0.0`; finite `t`
/// is clamped to `0.0..=1.0`, so both endpoints are exact.
#[must_use]
pub fn cubic_bezier_ease(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if !t.is_finite() {
        return 0.0;
    }
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }

    let cx = 3.0 * x1;
    let bx = 3.0f32.mul_add(x2 - x1, -cx);
    let ax = 1.0 - cx - bx;
    let cy = 3.0 * y1;
    let by = 3.0f32.mul_add(y2 - y1, -cy);
    let ay = 1.0 - cy - by;

    let position_x = |u: f32| ax.mul_add(u, bx).mul_add(u, cx) * u;
    let position_y = |u: f32| ay.mul_add(u, by).mul_add(u, cy) * u;
    let velocity_x = |u: f32| 2.0f32.mul_add(bx, 3.0 * ax * u).mul_add(u, cx);

    // Newton-Raphson converges quickly for well-behaved curves.
    let mut u = t;
    for _ in 0..8 {
        let x = position_x(u) - t;
        if x.abs() < 1e-6 {
            return position_y(u);
        }
        let dx = velocity_x(u);
        if dx.abs() < 1e-6 {
            break;
        }
        u = (u - x / dx).clamp(0.0, 1.0);
    }

    // Bisection fallback for flat derivatives (for example `easeIn` at `u = 1`).
    let mut low = 0.0_f32;
    let mut high = 1.0_f32;
    let mut u = t;
    for _ in 0..32 {
        let x = position_x(u);
        if (x - t).abs() < 1e-6 {
            break;
        }
        if x < t {
            low = u;
        } else {
            high = u;
        }
        u = f32::midpoint(low, high);
    }
    position_y(u)
}

/// Evaluates one axis of a cubic bezier with endpoints `0.0` and `1.0`.
const fn bezier_axis(parameter: f32, control_a: f32, control_b: f32) -> f32 {
    let inverse = 1.0 - parameter;
    let term_a = 3.0 * inverse * inverse * parameter * control_a;
    let coefficient_b = 3.0 * inverse * parameter * parameter;
    (parameter * parameter).mul_add(parameter, coefficient_b.mul_add(control_b, term_a))
}

/// `const` variant of [`cubic_bezier_ease`] using bisection only.
///
/// Bisection keeps the solver usable in `const fn` contexts (for example the
/// Material ripple curves). `NaN` maps to `0.0`; values outside `0.0..=1.0`
/// clamp, so both endpoints are exact.
#[must_use]
pub const fn cubic_bezier_ease_const(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if t <= 0.0 || t.is_nan() {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let mut low = 0.0_f32;
    let mut high = 1.0_f32;
    let mut parameter = t;
    let mut iteration = 0;
    while iteration < 32 {
        parameter = f32::midpoint(low, high);
        let x = bezier_axis(parameter, x1, x2);
        if x < t {
            low = parameter;
        } else {
            high = parameter;
        }
        iteration += 1;
    }
    bezier_axis(parameter, y1, y2)
}

/// Returns `value` when finite, otherwise `fallback`.
#[must_use]
pub const fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

/// Clamps `value` into `min..=max` when finite, otherwise returns `fallback`.
#[must_use]
pub const fn clamp_or(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

/// Returns `value.max(0.0)` when finite, otherwise `fallback`.
#[must_use]
pub const fn non_negative_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        fallback
    }
}

/// Returns `value` when finite and strictly positive, otherwise `fallback`.
#[must_use]
pub const fn positive_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

/// Returns `value` clamped to `0.0..=1.0` when finite, otherwise `fallback`.
#[must_use]
pub const fn fraction_or(value: f32, fallback: f32) -> f32 {
    clamp_or(value, 0.0, 1.0, fallback)
}

/// Linear interpolation between `a` and `b` at `t` (unclamped).
#[must_use]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    (b - a).mul_add(t, a)
}

/// Linearly interpolates two colors in `sRGB` space (Flutter `Color.lerp`).
///
/// `t` is clamped to `0.0..=1.0`; non-finite `t` maps to `0.0`.
#[must_use]
pub fn lerp_srgba(from: Color, to: Color, t: f32) -> Color {
    let from = from.to_srgba();
    let to = to.to_srgba();
    let t = fraction_or(t, 0.0);
    Color::srgba(
        (to.red - from.red).mul_add(t, from.red),
        (to.green - from.green).mul_add(t, from.green),
        (to.blue - from.blue).mul_add(t, from.blue),
        (to.alpha - from.alpha).mul_add(t, from.alpha),
    )
}

/// Moves `current` towards `target` by at most `max_delta`.
///
/// Reaches `target` exactly when it is within `max_delta`; a non-finite
/// delta (for example a `NaN` target) snaps straight to `target`.
#[must_use]
pub fn move_towards(current: f32, target: f32, max_delta: f32) -> f32 {
    let delta = target - current;
    if delta.abs() <= max_delta {
        target
    } else if delta.is_finite() {
        delta.signum().mul_add(max_delta, current)
    } else {
        target
    }
}

/// Remaps `t` onto the sub-interval `start..=end`, clamped to `0.0..=1.0`.
///
/// A degenerate interval (`end <= start`) acts as a step at `end`.
/// An indeterminate ratio (a `NaN` input, or an infinite span such as
/// `-inf..=inf` at a finite `t`, where `inf / inf` is `NaN`) maps to
/// `0.0`, so the result is always finite and inside `0.0..=1.0`;
/// well-defined infinities (for example `t = inf` over a finite span)
/// still clamp to the nearer endpoint.
#[must_use]
pub fn interval_progress(t: f32, start: f32, end: f32) -> f32 {
    if end <= start {
        return if t >= end { 1.0 } else { 0.0 };
    }
    let progress = (t - start) / (end - start);
    if progress.is_nan() {
        0.0
    } else {
        progress.clamp(0.0, 1.0)
    }
}

/// Builds a percentage [`UiTransform`] from fractional offsets `x` and `y`.
///
/// Percentages resolve against the node's own size, so `(1.0, 0.0)` shifts
/// the node by exactly one width to the right.
#[must_use]
pub fn percent_translation(x: f32, y: f32) -> UiTransform {
    UiTransform::from_translation(Val2::new(Val::Percent(x * 100.0), Val::Percent(y * 100.0)))
}

/// Converts a Unicode scalar index into a byte offset in `text`.
///
/// This is a scalar-value helper, not a grapheme-cluster helper: index
/// `1` in `"e\u{301}x"` is the byte offset of the combining mark, even
/// though the mark belongs to the first grapheme cluster. For
/// grapheme-cluster indices, use the helpers in [`crate::text`] (for
/// example [`crate::text::truncate_graphemes`]) instead. Indices past
/// the end map to `text.len()`.
///
/// Naming trap (pinned semantics, name kept for compatibility): the
/// two helpers at this spot split by *different* units despite
/// similar names — this function counts Unicode scalar values
/// (`char`s), while [`truncate_chars`] counts extended grapheme
/// clusters.
///
/// Pair them deliberately: `char_to_byte_index(text, n)` for the byte
/// offset of scalar `n`, `truncate_chars(text, n)` for the prefix of
/// `n` clusters.
#[must_use]
pub fn char_to_byte_index(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte_index, _)| byte_index)
}

/// Truncates `text` to at most `max` extended grapheme clusters.
///
/// The historical name and signature are retained for compatibility, but
/// the unit is now the UAX #29 extended grapheme cluster (via
/// [`crate::text::truncate_graphemes`]), not the Unicode scalar value: a
/// combining sequence and a ZWJ emoji sequence such as the family emoji
/// each count as one cluster and are never split. No ellipsis is added.
///
/// Naming trap (pinned semantics, name kept for compatibility):
/// despite `chars` in the name, `max` counts grapheme clusters, NOT
/// [`char`]s/scalars — the opposite unit split from
/// [`char_to_byte_index`] directly above, which *is* scalar-based.
/// For a scalar-count prefix use
/// `&text[..char_to_byte_index(text, max)]` instead.
#[must_use]
pub fn truncate_chars(text: &str, max: usize) -> &str {
    crate::text::truncate_graphemes(text, max)
}

/// Converts a count or index into an `f32` layout quantity.
///
/// Counts beyond `f32`'s exact-integer range lose precision, which is
/// unavoidable — and harmless — in pixel geometry: extents are products of
/// the count with a per-item extent, and no representable layout has
/// anywhere near 2^24 rows.
#[allow(
    clippy::cast_precision_loss,
    reason = "widget counts and indices are far below f32's exact-integer range"
)]
#[must_use]
pub const fn usize_to_f32(value: usize) -> f32 {
    value as f32
}

/// Converts a `u32` duration or count into an `f32` quantity.
///
/// The millisecond durations and small counts fed here are far below
/// `f32`'s exact-integer range, so the conversion is exact in practice.
#[allow(
    clippy::cast_precision_loss,
    reason = "durations and counts are far below f32's exact-integer range"
)]
#[must_use]
pub const fn u32_to_f32(value: u32) -> f32 {
    value as f32
}

/// Converts a hue in whole degrees into an `f32` quantity.
///
/// Hue degrees are within `+-360`, far below `f32`'s exact-integer range.
#[allow(
    clippy::cast_precision_loss,
    reason = "hue degrees are far below f32's exact-integer range"
)]
#[must_use]
pub const fn i32_to_f32(value: i32) -> f32 {
    value as f32
}

/// Converts a clamped fractional index into a `usize`.
///
/// Rust's float-to-int `as` cast saturates, and callers clamp the value to
/// a non-negative range first, so truncation and sign loss cannot occur
/// beyond that documented clamp.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "callers clamp to a finite non-negative range; float-to-int casts saturate"
)]
#[must_use]
pub const fn f32_to_usize(value: f32) -> usize {
    value as usize
}

/// Converts a clamped duration in milliseconds into `u32`.
///
/// Rust's float-to-int `as` cast saturates, and callers guard finite
/// non-negative inputs, so truncation beyond the documented range cannot
/// occur.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "callers guard finite non-negative durations; float-to-int casts saturate"
)]
#[must_use]
pub const fn f32_to_u32(value: f32) -> u32 {
    value as u32
}

/// Converts a clamped fraction scaled to `0..=100` into a `u8`.
///
/// Rust's float-to-int `as` cast saturates, and callers clamp the fraction
/// to `0..=1` before scaling, so the result lies in `0..=100`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "callers clamp the fraction to 0..=1 before scaling by 100; casts saturate"
)]
#[must_use]
pub const fn f32_to_u8(value: f32) -> u8 {
    value as u8
}

/// Converts a rounded dial fraction into an `i32`.
///
/// Dial fractions are scaled to `0..=12` or `0..=60` before rounding, far
/// inside the `i32` range, so no truncation beyond the fractional part
/// can occur; Rust's float-to-int `as` cast saturates regardless.
#[allow(
    clippy::cast_possible_truncation,
    reason = "dial fractions round to 0..=60, far inside i32's range; float-to-int casts saturate"
)]
#[must_use]
pub const fn f32_to_i32(value: f32) -> i32 {
    value as i32
}

/// Converts a rounded wheel offset into an `i64`.
///
/// Rust's float-to-int `as` cast saturates, and wheel offsets are item
/// counts far inside the `i64` range, so no truncation can occur.
#[allow(
    clippy::cast_possible_truncation,
    reason = "wheel offsets are item counts far inside i64's range; float-to-int casts saturate"
)]
#[must_use]
pub const fn f32_to_i64(value: f32) -> i64 {
    value as i64
}

/// Converts a normalised weekday into a `u8`.
///
/// Callers wrap the weekday into `0..=6` before converting, so the
/// narrowing conversion cannot truncate.
#[allow(
    clippy::cast_possible_truncation,
    reason = "weekday is normalised to 0..=6 before conversion"
)]
#[must_use]
pub const fn i64_to_u8(value: i64) -> u8 {
    value.cast_unsigned() as u8
}

/// Converts a `rem_euclid`-bounded clock value into a `u8`.
///
/// Callers apply `rem_euclid(12)` or `rem_euclid(60)` first, so the value
/// lies in `0..12` or `0..60` and the narrowing conversion cannot truncate.
#[allow(
    clippy::cast_possible_truncation,
    reason = "rem_euclid bounds the value to 0..60 before conversion"
)]
#[must_use]
pub const fn i32_to_u8(value: i32) -> u8 {
    value.cast_unsigned() as u8
}

/// Converts a hue-table length or step into an `isize`.
///
/// Table lengths and colour counts are far below `isize::MAX` in every
/// representable scheme, so `cast_signed` cannot wrap in practice.
#[must_use]
pub const fn usize_to_isize(value: usize) -> isize {
    value.cast_signed()
}

/// Converts a non-negative hue index into a `usize`.
///
/// Callers add the table length until the index is non-negative before
/// converting, so `cast_unsigned` cannot lose sign information in practice.
#[must_use]
pub const fn isize_to_usize(value: isize) -> usize {
    value.cast_unsigned()
}

/// Exact solution of the damped-spring equation at `time_secs`.
///
/// This is the shared core behind both the scroll ballistic spring
/// (`ScrollSpringSimulation`) and the frame-stepped `SpringScalar`: a
/// frame-rate-independent port of Flutter's `_SpringSolution` dispatch
/// (`physics/spring_simulation.dart:284-396`).
///
/// It covers the overdamped, underdamped, and critically damped cases as
/// selected by the sign of `damping * damping - 4 * mass * stiffness`.
///
/// `distance` is the initial displacement from the rest position
/// (`start - end`) and `velocity` the initial velocity; the returned pair
/// is `(displacement_from_rest, velocity)` at `time_secs`, in the same
/// units. The caller adds the displacement to the rest position to get the
/// position.
///
/// Non-finite `time_secs` evaluates at `0.0` and negative times clamp to
/// `0.0`, so the pair at `t = 0` is always `(distance, velocity)`.
///
/// Hardening: a non-finite damping, a non-finite or negative stiffness, or
/// a non-finite/non-positive mass returns the initial pair unchanged
/// instead of propagating `NaN`s through `exp`/`sin_cos`; callers that
/// cannot tolerate a frozen spring (the `SpringScalar` stepper) check
/// those parameters before calling and snap instead.
#[must_use]
pub fn spring_solution(
    mass: f32,
    stiffness: f32,
    damping: f32,
    distance: f32,
    velocity: f32,
    time_secs: f32,
) -> (f32, f32) {
    let elapsed_secs = if time_secs.is_finite() {
        time_secs.max(0.0)
    } else {
        0.0
    };
    if !mass.is_finite()
        || mass <= 0.0
        || !damping.is_finite()
        || !stiffness.is_finite()
        || stiffness < 0.0
    {
        return (distance, velocity);
    }
    if elapsed_secs == 0.0 {
        return (distance, velocity);
    }
    let discriminant = f32::mul_add(4.0 * mass, -stiffness, damping * damping);
    if discriminant > 0.0 {
        // _OverdampedSolution (`spring_simulation.dart:329-359`).
        let sqrt_discriminant = discriminant.sqrt();
        let root_one = (-damping - sqrt_discriminant) / (2.0 * mass);
        let root_two = (-damping + sqrt_discriminant) / (2.0 * mass);
        let second_coeff = f32::mul_add(root_one, -distance, velocity) / (root_two - root_one);
        let first_coeff = distance - second_coeff;
        let exp_one = (root_one * elapsed_secs).exp();
        let exp_two = (root_two * elapsed_secs).exp();
        (
            second_coeff.mul_add(exp_two, first_coeff * exp_one),
            (second_coeff * root_two).mul_add(exp_two, first_coeff * root_one * exp_one),
        )
    } else if discriminant < 0.0 {
        // _UnderdampedSolution (`spring_simulation.dart:361-396`).
        let angular_freq = (-discriminant).sqrt() / (2.0 * mass);
        let decay_rate = -damping / (2.0 * mass);
        let first_coeff = distance;
        let second_coeff = f32::mul_add(decay_rate, -distance, velocity) / angular_freq;
        let exp_decay = (decay_rate * elapsed_secs).exp();
        let (sin_wt, cos_wt) = (angular_freq * elapsed_secs).sin_cos();
        let displacement = exp_decay * second_coeff.mul_add(sin_wt, first_coeff * cos_wt);
        (
            displacement,
            f32::mul_add(
                decay_rate,
                displacement,
                exp_decay
                    * (first_coeff * angular_freq)
                        .mul_add(-sin_wt, second_coeff * angular_freq * cos_wt),
            ),
        )
    } else {
        // _CriticalSolution (`spring_simulation.dart:302-327`).
        let decay_rate = -damping / (2.0 * mass);
        let second_coeff = f32::mul_add(decay_rate, -distance, velocity);
        let exp_decay = (decay_rate * elapsed_secs).exp();
        let displacement = second_coeff.mul_add(elapsed_secs, distance) * exp_decay;
        (
            displacement,
            second_coeff.mul_add(exp_decay, decay_rate * displacement),
        )
    }
}

/// Exponentially smoothed velocity estimate fed one sample at a time.
///
/// [`VelocitySmoother::record`] folds each sample in with the fixed
/// `0.6`/`0.4` blend the Cupertino drag sites used inline
/// (`v = sample * 0.6 + v * 0.4`, written with [`f32::mul_add`]), so a
/// single twitchy frame cannot dominate the estimate while a sustained
/// drag converges in a few samples.
///
/// The smoother is deliberately pure: it neither clamps nor
/// time-normalizes its input. Callers compute the sample (typically
/// `delta / dt` after their own finite/positive-`dt` guards) and clamp it
/// to their velocity cap before recording, exactly as the picker site
/// clamped its sample to `WHEEL_MAX_VELOCITY_PX_PER_SEC` inline.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct VelocitySmoother {
    /// Current smoothed velocity, in whatever units the caller feeds
    /// as samples (typically logical pixels per second).
    pub value: f32,
}

impl VelocitySmoother {
    /// Creates a smoother resting at `0.0`.
    #[must_use]
    pub const fn new() -> Self {
        Self { value: 0.0 }
    }

    /// Creates a smoother seeded with `initial` as its current value.
    #[must_use]
    pub const fn with_value(initial: f32) -> Self {
        Self { value: initial }
    }

    /// Folds one velocity `sample` into the estimate and returns the
    /// new smoothed value: `sample.mul_add(0.6, value * 0.4)`.
    ///
    /// No clamping or finiteness guard is applied here; callers clamp
    /// (and guard) the sample before recording, or use
    /// [`VelocitySmoother::record_clamped`] for the common
    /// clamp-then-record shape.
    pub fn record(&mut self, sample: f32) -> f32 {
        self.value = sample.mul_add(0.6, self.value * 0.4);
        self.value
    }

    /// Clamps `sample` to `±clamp` (when `clamp` is `Some`) and then
    /// records it via [`VelocitySmoother::record`], returning the new
    /// smoothed value. A `None` clamp records the sample as-is.
    pub fn record_clamped(&mut self, sample: f32, clamp: Option<f32>) -> f32 {
        let sample = clamp.map_or(sample, |cap| sample.clamp(-cap, cap));
        self.record(sample)
    }

    /// Returns the current smoothed velocity without resetting it.
    #[must_use]
    pub const fn velocity(&self) -> f32 {
        self.value
    }

    /// Returns the current smoothed velocity and resets the estimate
    /// to `0.0` (the release-time read every drag site performs).
    pub const fn take(&mut self) -> f32 {
        let velocity = self.value;
        self.value = 0.0;
        velocity
    }

    /// Alias for [`VelocitySmoother::take`] under the name the drag
    /// sites historically used (`take_velocity`).
    pub const fn take_velocity(&mut self) -> f32 {
        self.take()
    }

    /// Resets the estimate to `0.0` without reading it.
    pub const fn reset(&mut self) {
        self.value = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use bevy::color::Color;
    use bevy::ui::Val;

    use super::{
        VelocitySmoother, char_to_byte_index, clamp_or, cubic_bezier_ease, cubic_bezier_ease_const,
        f32_to_i32, f32_to_i64, f32_to_u8, f32_to_u32, f32_to_usize, finite_or, fraction_or,
        i32_to_f32, i32_to_u8, i64_to_u8, interval_progress, isize_to_usize, lerp, lerp_srgba,
        move_towards, non_negative_or, percent_translation, positive_or, spring_solution,
        truncate_chars, u32_to_f32, usize_to_f32, usize_to_isize,
    };

    #[test]
    fn bezier_endpoints_are_exact_and_midpoint_matches_flutter() {
        // Flutter's `Curves.fastOutSlowIn` = Cubic(0.4, 0.0, 0.2, 1.0).
        assert_eq!(cubic_bezier_ease(0.4, 0.0, 0.2, 1.0, 0.0), 0.0);
        assert_eq!(cubic_bezier_ease(0.4, 0.0, 0.2, 1.0, 1.0), 1.0);
        assert_eq!(cubic_bezier_ease(0.4, 0.0, 0.2, 1.0, -1.0), 0.0);
        assert_eq!(cubic_bezier_ease(0.4, 0.0, 0.2, 1.0, 2.0), 1.0);
        assert_eq!(cubic_bezier_ease(0.4, 0.0, 0.2, 1.0, f32::NAN), 0.0);
        let half = cubic_bezier_ease(0.4, 0.0, 0.2, 1.0, 0.5);
        assert!((half - 0.7756).abs() < 1.0e-3, "{half}");
        assert!(cubic_bezier_ease(0.4, 0.0, 0.2, 1.0, 0.25) < half);
        assert!(cubic_bezier_ease(0.4, 0.0, 0.2, 1.0, 0.75) > half);
    }

    #[test]
    fn bezier_const_matches_endpoints_and_midpoint() {
        assert_eq!(cubic_bezier_ease_const(0.25, 0.1, 0.25, 1.0, 0.0), 0.0);
        assert_eq!(cubic_bezier_ease_const(0.25, 0.1, 0.25, 1.0, 1.0), 1.0);
        assert_eq!(cubic_bezier_ease_const(0.25, 0.1, 0.25, 1.0, f32::NAN), 0.0);
        let half_const = cubic_bezier_ease_const(0.4, 0.0, 0.2, 1.0, 0.5);
        let half = cubic_bezier_ease(0.4, 0.0, 0.2, 1.0, 0.5);
        assert!((half_const - half).abs() < 1.0e-3, "{half_const} vs {half}");
    }

    #[test]
    fn sanitize_helpers_pin_fallbacks() {
        assert_eq!(finite_or(2.5, 9.0), 2.5);
        assert_eq!(finite_or(f32::NAN, 9.0), 9.0);
        assert_eq!(finite_or(f32::INFINITY, 9.0), 9.0);
        assert_eq!(clamp_or(-4.0, 0.0, 1.0, 7.0), 0.0);
        assert_eq!(clamp_or(4.0, 0.0, 1.0, 7.0), 1.0);
        assert_eq!(clamp_or(0.5, 0.0, 1.0, 7.0), 0.5);
        assert_eq!(clamp_or(f32::NAN, 0.0, 1.0, 7.0), 7.0);
        assert_eq!(non_negative_or(-3.0, 7.0), 0.0);
        assert_eq!(non_negative_or(3.0, 7.0), 3.0);
        assert_eq!(non_negative_or(f32::NAN, 7.0), 7.0);
        assert_eq!(positive_or(3.0, 7.0), 3.0);
        assert_eq!(positive_or(0.0, 7.0), 7.0);
        assert_eq!(positive_or(-3.0, 7.0), 7.0);
        assert_eq!(positive_or(f32::INFINITY, 7.0), 7.0);
        assert_eq!(fraction_or(2.0, 7.0), 1.0);
        assert_eq!(fraction_or(-2.0, 7.0), 0.0);
        assert_eq!(fraction_or(f32::NAN, 7.0), 7.0);
    }

    #[test]
    fn lerp_endpoints_and_midpoint() {
        assert_eq!(lerp(2.0, 10.0, 0.0), 2.0);
        assert_eq!(lerp(2.0, 10.0, 1.0), 10.0);
        assert_eq!(lerp(2.0, 10.0, 0.5), 6.0);
    }

    #[test]
    fn lerp_srgba_midpoint_and_clamping() {
        let mid = lerp_srgba(Color::BLACK, Color::WHITE, 0.5).to_srgba();
        assert!((mid.red - 0.5).abs() < 1.0e-6, "{mid:?}");
        assert!((mid.green - 0.5).abs() < 1.0e-6, "{mid:?}");
        assert!((mid.blue - 0.5).abs() < 1.0e-6, "{mid:?}");
        assert_eq!(mid.alpha, 1.0);
        assert_eq!(
            lerp_srgba(Color::BLACK, Color::WHITE, -1.0).to_srgba(),
            Color::BLACK.to_srgba()
        );
        assert_eq!(
            lerp_srgba(Color::BLACK, Color::WHITE, 2.0).to_srgba(),
            Color::WHITE.to_srgba()
        );
        assert_eq!(
            lerp_srgba(Color::BLACK, Color::WHITE, f32::NAN).to_srgba(),
            Color::BLACK.to_srgba()
        );
    }

    #[test]
    fn move_towards_edges() {
        // Within reach: snap exactly to the target.
        assert_eq!(move_towards(0.0, 1.0, 2.0), 1.0);
        assert_eq!(move_towards(0.0, 1.0, 1.0), 1.0);
        // Beyond reach, both directions: move by exactly max_delta.
        assert_eq!(move_towards(0.0, 1.0, 0.25), 0.25);
        assert_eq!(move_towards(1.0, 0.0, 0.25), 0.75);
        // Already at the target, and a zero step.
        assert_eq!(move_towards(1.0, 1.0, 0.5), 1.0);
        assert_eq!(move_towards(0.0, 1.0, 0.0), 0.0);
        // Non-finite delta snaps to the target.
        assert!(move_towards(0.0, f32::NAN, 0.5).is_nan());
    }

    #[test]
    fn interval_progress_edges() {
        assert_eq!(interval_progress(0.0, 0.25, 0.75), 0.0);
        assert_eq!(interval_progress(0.5, 0.25, 0.75), 0.5);
        assert_eq!(interval_progress(1.0, 0.25, 0.75), 1.0);
        assert_eq!(interval_progress(0.499, 0.5, 0.5), 0.0);
        assert_eq!(interval_progress(0.5, 0.5, 0.5), 1.0);
        assert_eq!(interval_progress(0.75, 0.5, 0.25), 1.0);
    }

    #[test]
    fn interval_progress_never_returns_nan() {
        assert!(!interval_progress(f32::NAN, 0.0, 1.0).is_nan());
        assert!(!interval_progress(0.5, f32::NAN, 1.0).is_nan());
        assert!(!interval_progress(0.5, 0.0, f32::NAN).is_nan());
        assert!(!interval_progress(0.0, f32::NEG_INFINITY, f32::INFINITY).is_nan());
        assert_eq!(interval_progress(f32::NAN, 0.0, 1.0), 0.0);
        // Well-defined infinities still clamp to the nearer endpoint.
        assert_eq!(interval_progress(f32::INFINITY, 0.0, 1.0), 1.0);
        assert_eq!(interval_progress(f32::NEG_INFINITY, 0.0, 1.0), 0.0);
        assert_eq!(interval_progress(0.5, 0.0, f32::INFINITY), 0.0);
    }

    #[test]
    fn percent_translation_scales_to_percents() {
        let transform = percent_translation(0.5, -1.0);
        assert_eq!(transform.translation.x, Val::Percent(50.0));
        assert_eq!(transform.translation.y, Val::Percent(-100.0));
    }

    #[test]
    fn casts_round_trip_small_values() {
        assert_eq!(usize_to_f32(7), 7.0);
        assert_eq!(u32_to_f32(7), 7.0);
        assert_eq!(i32_to_f32(-7), -7.0);
        assert_eq!(f32_to_usize(7.9), 7);
        assert_eq!(f32_to_u32(7.9), 7);
        assert_eq!(f32_to_u8(7.9), 7);
        assert_eq!(f32_to_i32(-7.9), -7);
        assert_eq!(f32_to_i64(-7.9), -7);
        assert_eq!(i64_to_u8(7), 7);
        assert_eq!(i32_to_u8(7), 7);
        assert_eq!(usize_to_isize(7), 7);
        assert_eq!(isize_to_usize(7), 7);
    }

    #[test]
    fn casts_wrap_like_as_for_out_of_range_values() {
        // The documented in-range callers never hit these, but the
        // wrapping behaviour of the former `as` casts is preserved.
        assert_eq!(i64_to_u8(-1), 255);
        assert_eq!(i64_to_u8(256), 0);
        assert_eq!(i32_to_u8(-1), 255);
        assert_eq!(i32_to_u8(257), 1);
        assert_eq!(usize_to_isize(usize::MAX), -1);
        assert_eq!(isize_to_usize(-1), usize::MAX);
    }

    #[test]
    fn text_helpers_handle_unicode_and_overflow() {
        // "aé🚀": 'a' is 1 byte, 'é' is 2 bytes, the rocket is 4 bytes.
        let text = "aé🚀";
        assert_eq!(char_to_byte_index(text, 0), 0);
        assert_eq!(char_to_byte_index(text, 1), 1);
        assert_eq!(char_to_byte_index(text, 2), 3);
        assert_eq!(char_to_byte_index(text, 99), text.len());
        assert_eq!(truncate_chars(text, 0), "");
        assert_eq!(truncate_chars(text, 2), "aé");
        assert_eq!(truncate_chars(text, 99), text);

        // Grapheme semantics: "e" + combining acute is one cluster but
        // two scalar values, so truncating to one cluster keeps both
        // scalars while the scalar index helper still points between
        // them.
        let combining = "e\u{301}x";
        assert_eq!(truncate_chars(combining, 1), "e\u{301}");
        assert_eq!(truncate_chars(combining, 2), combining);
        assert_eq!(char_to_byte_index(combining, 1), 1);
        assert_eq!(char_to_byte_index(combining, 2), 3);

        // ZWJ family emoji is one grapheme cluster made of many scalars.
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
        assert_eq!(truncate_chars(family, 1), family);
        assert_eq!(char_to_byte_index(family, 1), 4);
        let family_and_x = format!("{family}x");
        assert_eq!(truncate_chars(&family_and_x, 1), family);
        assert_eq!(truncate_chars(&family_and_x, 2), family_and_x.as_str());
    }

    #[test]
    fn spring_solution_matches_flutter_damping_classes() {
        // Flutter's `_SpringSolution` (`physics/spring_simulation.dart:284-396`):
        // at t = 0 every class returns the initial pair exactly.
        for (mass, stiffness, damping) in [
            (0.5, 100.0, 15.556_349),
            (1.0, 100.0, 6.0),
            (1.0, 100.0, 20.0),
        ] {
            assert_eq!(
                spring_solution(mass, stiffness, damping, 50.0, -30.0, 0.0),
                (50.0, -30.0)
            );
            assert_eq!(
                spring_solution(mass, stiffness, damping, 50.0, -30.0, -1.0),
                (50.0, -30.0)
            );
            assert_eq!(
                spring_solution(mass, stiffness, damping, 50.0, -30.0, f32::NAN),
                (50.0, -30.0)
            );
        }

        // Overdamped (Flutter scroll default m=0.5, k=100, c≈15.5563), from
        // 50 px past the rest position at rest: displacement 30.437 at
        // 100 ms and velocity -116.21 px/s at 200 ms (the values the scroll
        // spring simulation test pins against Flutter's analytic solution).
        let (disp, _) = spring_solution(0.5, 100.0, 15.556_349, 50.0, 0.0, 0.1);
        assert!((disp - 30.437).abs() < 0.05, "{disp}");
        let (_, vel) = spring_solution(0.5, 100.0, 15.556_349, 50.0, 0.0, 0.2);
        assert!((vel + 116.21).abs() < 0.5, "{vel}");

        // Critically damped (m=1, k=100, c=20): r=-10, c2=100, so at 0.1 s
        // the displacement is (10 + 100*0.1) * e^-1 ≈ 7.358.
        let (disp, vel) = spring_solution(1.0, 100.0, 20.0, 10.0, 0.0, 0.1);
        assert!((disp - 7.357_6).abs() < 1e-3, "{disp}");
        assert!((vel + 36.788).abs() < 1e-2, "{vel}");

        // Underdamped (m=1, k=100, ratio 0.3 -> c=6): the displacement
        // crosses zero and oscillates to the opposite side.
        let crossed = (0..=300)
            .any(|i| spring_solution(1.0, 100.0, 6.0, 10.0, 0.0, usize_to_f32(i) * 0.01).0 < -0.5);
        assert!(crossed, "underdamped solution must overshoot past rest");

        // Invalid parameters freeze at the initial pair (hardening).
        assert_eq!(spring_solution(0.0, 100.0, 20.0, 5.0, 7.0, 1.0), (5.0, 7.0));
        assert_eq!(spring_solution(1.0, -1.0, 20.0, 5.0, 7.0, 1.0), (5.0, 7.0));
        assert_eq!(
            spring_solution(1.0, 100.0, f32::NAN, 5.0, 7.0, 1.0),
            (5.0, 7.0)
        );
    }

    #[test]
    fn velocity_smoother_blends_clamps_and_takes() {
        // `0.6`/`0.4` are inexact in binary floating point, so the
        // blended values are checked with a tolerance.
        fn close(actual: f32, expected: f32) {
            assert!((actual - expected).abs() < 1.0e-3, "{actual} vs {expected}");
        }

        let mut smoother = VelocitySmoother::new();
        assert_eq!(smoother.velocity(), 0.0);
        // Pure EMA: 100 * 0.6 + 0 * 0.4, then one more 100 sample.
        close(smoother.record(100.0), 60.0);
        close(smoother.record(100.0), 84.0);
        close(smoother.velocity(), 84.0);
        close(smoother.value, 84.0);

        // record_clamped applies the optional symmetric pre-clamp.
        let mut clamped = VelocitySmoother::with_value(0.0);
        close(clamped.record_clamped(1_000.0, Some(100.0)), 60.0);
        close(clamped.record_clamped(-1_000.0, None), -576.0);

        // take reads and resets; the alias agrees.
        close(clamped.take(), -576.0);
        assert_eq!(clamped.velocity(), 0.0);
        close(clamped.record(50.0), 30.0);
        close(clamped.take_velocity(), 30.0);
        assert_eq!(clamped.value, 0.0);
        clamped.record(10.0);
        clamped.reset();
        assert_eq!(clamped.velocity(), 0.0);
    }
}

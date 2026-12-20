//! Cubic-bezier easing curves used by scrollbar fades.

use crate::numeric::cubic_bezier_ease;

/// Flutter's `Curves.fastOutSlowIn`: cubic-bezier(`0.4`, `0.0`, `0.2`, `1.0`).
///
/// `fastOutSlowIn(0.5) ≈ 0.7756`. Used for the scrollbar fade
/// (`widgets/scrollbar.dart:1485`); the dismissible resize curve uses
/// `Curves.ease` = cubic-bezier(`0.25`, `0.1`, `0.25`, `1.0`) instead (see
/// `dismissible_resize_height_factor` in `input`).
#[must_use]
pub fn fast_out_slow_in(t: f32) -> f32 {
    cubic_bezier_ease(0.4, 0.0, 0.2, 1.0, t)
}

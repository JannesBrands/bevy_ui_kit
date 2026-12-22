//! Press hit-test geometry for the button: pointer positions are
//! window-logical pixels, node sizes and transforms are physical.

use bevy::math::Vec2;
use bevy::ui::{ComputedNode, UiGlobalTransform, UiScale};

/// Whether `point` lies inside the node's rect inflated by `slop`
/// dp (Flutter's `paintBounds.inflate(tapMoveSlop)`,
/// `button.dart:392-416`). Corner rounding is ignored at slop
/// distance.
///
/// The picking backend converts with the window factor only, so the
/// physical point is `point * window factor` with window factor
/// `1 / (inverse_scale_factor * UiScale)`. Slop is a dp length and
/// scales like the node size: in physical pixels it is
/// `slop / inverse_scale_factor`. Zero slop delegates to
/// `contains_point` (rounded corners, like the backend).
pub(super) fn point_inside_inflated(
    node: &ComputedNode,
    transform: &UiGlobalTransform,
    point: Vec2,
    slop: f32,
    ui_scale: Option<&UiScale>,
) -> bool {
    let inverse = positive_factor(node.inverse_scale_factor);
    let ui = positive_factor(ui_scale.map_or(1.0, |scale| scale.0));
    let window_factor = positive_factor(inverse * ui).recip();
    if slop <= 0.0 {
        return node.contains_point(*transform, point * window_factor);
    }
    let local = point * window_factor - transform.translation;
    let slop_physical = slop / inverse;
    local.x.abs() <= node.size().x.mul_add(0.5, slop_physical)
        && local.y.abs() <= node.size().y.mul_add(0.5, slop_physical)
}

/// A finite positive scale factor, else unit (degenerate stamped or
/// resource values must not poison the hit test).
fn positive_factor(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        1.0
    }
}

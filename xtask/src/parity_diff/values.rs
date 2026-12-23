//! Field-value comparisons for the parity diff: JSON conversion of
//! nodes/rects/callbacks and tolerance-aware equality for rects,
//! values, colors, and radii.

use super::{COLOR_ALPHA_TOL, COLOR_CHANNEL_TOL, Node, RADIUS_TOL, Rect};
use serde_json::Value;

/// Serializes a node to JSON (null if it cannot be serialized).
pub(super) fn node_to_value(node: &Node) -> Value {
    serde_json::to_value(node).unwrap_or(Value::Null)
}

/// Serializes an optional rect to JSON (null when absent).
pub(super) fn rect_to_value(rect: Option<&Rect>) -> Value {
    rect.map_or(Value::Null, |rect| {
        serde_json::to_value(rect).unwrap_or(Value::Null)
    })
}

/// Serializes a callback to JSON (null if it cannot be serialized).
pub(super) fn callback_to_value(callback: &super::Callback) -> Value {
    serde_json::to_value(callback).unwrap_or(Value::Null)
}

/// Converts an optional string to a JSON value (null when absent).
pub(super) fn opt_string_value(value: Option<&String>) -> Value {
    value.map_or(Value::Null, |text| Value::String(text.clone()))
}

/// Converts an optional bool to a JSON value (null when absent).
#[allow(
    clippy::option_if_let_else,
    reason = "`Option::map_or` is not const-stable, so the match form is required here"
)]
pub(super) const fn opt_bool_value(value: Option<bool>) -> Value {
    match value {
        Some(flag) => Value::Bool(flag),
        None => Value::Null,
    }
}

/// Compares two optional rects component-wise within `eps`; both absent
/// is equal, one absent is not.
pub(super) fn rects_equal(left: Option<&Rect>, right: Option<&Rect>, eps: f64) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left_rect), Some(right_rect)) => {
            let left_parts = [left_rect.x, left_rect.y, left_rect.w, left_rect.h];
            let right_parts = [right_rect.x, right_rect.y, right_rect.w, right_rect.h];
            left_parts
                .iter()
                .zip(right_parts.iter())
                .all(|(a, b)| (a - b).abs() <= eps)
        }
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// Deep JSON equality with an absolute tolerance for numbers anywhere
/// inside arrays/objects; strings and bools must match exactly.
pub(super) fn values_equal(left: &Value, right: &Value, tol: f64) -> bool {
    match (left, right) {
        (Value::Number(left_num), Value::Number(right_num)) => {
            match (left_num.as_f64(), right_num.as_f64()) {
                (Some(left_f), Some(right_f)) => (left_f - right_f).abs() <= tol,
                _ => left_num == right_num,
            }
        }
        (Value::String(left_text), Value::String(right_text)) => left_text == right_text,
        (Value::Bool(left_flag), Value::Bool(right_flag)) => left_flag == right_flag,
        (Value::Null, Value::Null) => true,
        (Value::Array(left_items), Value::Array(right_items)) => {
            left_items.len() == right_items.len()
                && left_items
                    .iter()
                    .zip(right_items.iter())
                    .all(|(left_item, right_item)| values_equal(left_item, right_item, tol))
        }
        (Value::Object(left_map), Value::Object(right_map)) => {
            left_map.len() == right_map.len()
                && left_map.iter().all(|(key, left_item)| {
                    right_map
                        .get(key)
                        .is_some_and(|right_item| values_equal(left_item, right_item, tol))
                })
        }
        _ => false,
    }
}

/// Compares two `#RRGGBBAA` colors channel-wise within the color
/// tolerances; unparsable colors fall back to exact string equality.
pub(super) fn colors_equal(left: &str, right: &str) -> bool {
    match (parse_color(left), parse_color(right)) {
        (Some(left_rgba), Some(right_rgba)) => {
            (0..3).all(|i| {
                (i32::from(left_rgba[i]) - i32::from(right_rgba[i])).abs() <= COLOR_CHANNEL_TOL
            }) && (i32::from(left_rgba[3]) - i32::from(right_rgba[3])).abs() <= COLOR_ALPHA_TOL
        }
        _ => left == right,
    }
}

/// Parses `#RRGGBBAA`; anything else is unparsable (string equality).
fn parse_color(value: &str) -> Option<[u8; 4]> {
    let hex = value.strip_prefix('#').filter(|hex| hex.len() == 8)?;
    let mut channels = [0u8; 4];
    for (index, channel) in channels.iter_mut().enumerate() {
        let pair = hex.get(index * 2..index * 2 + 2)?;
        *channel = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(channels)
}

/// Compares optional radii within `RADIUS_TOL`; a one-sided value counts
/// as equal because tier-2 fields compare only when both sides have one.
pub(super) fn radii_equal(left: Option<&Value>, right: Option<&Value>) -> bool {
    let left_value = left.filter(|value| !matches!(value, Value::Null));
    let right_value = right.filter(|value| !matches!(value, Value::Null));
    match (left_value, right_value) {
        // Tier-2 fields compare only when both sides extracted a value.
        (Some(_), None) | (None, _) => true,
        (Some(left_item), Some(right_item)) => {
            match (radius_components(left_item), radius_components(right_item)) {
                (Some(left_parts), Some(right_parts)) => left_parts
                    .iter()
                    .zip(right_parts.iter())
                    .all(|(left_part, right_part)| (left_part - right_part).abs() <= RADIUS_TOL),
                _ => values_equal(left_item, right_item, RADIUS_TOL),
            }
        }
    }
}

/// A bare number broadcasts to a uniform 4-array.
fn radius_components(value: &Value) -> Option<[f64; 4]> {
    match value {
        Value::Number(number) => number.as_f64().map(|part| [part, part, part, part]),
        Value::Array(items) if items.len() == 4 => {
            let mut parts = [0.0f64; 4];
            for (index, item) in items.iter().enumerate() {
                parts[index] = item.as_f64()?;
            }
            Some(parts)
        }
        _ => None,
    }
}

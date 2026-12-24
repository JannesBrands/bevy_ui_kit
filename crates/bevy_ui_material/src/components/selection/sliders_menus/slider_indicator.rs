//! Value-indicator bubble geometry (md-inputs WP-6/SL4).
//!
//! Split out of `slider_state.rs` for the line limit: generation-aware
//! bubble width estimation, screen-edge clamping of the bubble
//! centre, and the 500 ms release hold (`slider.dart:1057-1065,1457`).

use super::slider_state::Md3SliderGeneration;
use crate::usize_to_f32;
use bevy::ui::{ComputedNode, Val};

/// Post-release hold before the bubble hides, in seconds
/// (`slider.dart` indicator hold, 500 ms).
pub(super) const SLIDER_BUBBLE_HOLD_SECS: f32 = 0.5;

/// Estimates the bubble width for `text` at `font_size_dp`.
///
/// Flutter measures the real label; the crate estimates with an
/// average advance scaled by the clamped font size, plus the 10 dp
/// inner padding on both sides, floored by the generation minimum
/// (20 dp for 2023, 36 dp for 2024).
#[must_use]
pub(super) fn bubble_width(text: &str, generation: Md3SliderGeneration, font_size_dp: f32) -> f32 {
    let advance = 8.0 * (font_size_dp / 14.0).max(0.1);
    let estimated = usize_to_f32(text.chars().count()).mul_add(advance, 20.0);
    estimated.max(generation.bubble_min_width_dp())
}

/// Clamps a bubble centre fraction so the bubble stays on screen with
/// an 8 dp edge inset (`slider.dart:1610-1615`).
///
/// Returns the clamped centre as a fraction of `root_width_dp`.
/// Degenerate widths return the input fraction clamped to `0.0..=1.0`.
#[must_use]
pub(super) fn clamped_bubble_center_fraction(
    fraction: f32,
    root_width_dp: f32,
    bubble_width_dp: f32,
) -> f32 {
    if root_width_dp <= 0.0 || !root_width_dp.is_finite() {
        return fraction.clamp(0.0, 1.0);
    }
    let half = bubble_width_dp / 2.0;
    let min_center = 8.0 + half;
    let max_center = (root_width_dp - 8.0 - half).max(min_center);
    let center_px = (fraction.clamp(0.0, 1.0) * root_width_dp).clamp(min_center, max_center);
    center_px / root_width_dp
}

/// Resolves a track width in dp from a root node width value.
///
/// Non-pixel values fall back to `fallback_dp`: percentages/auto only get a
/// rendered length from the layout pass (see [`measured_track_length_dp`]).
#[must_use]
pub(super) fn root_width_dp(width: Val, fallback_dp: f32) -> f32 {
    match width {
        Val::Px(px) if px > 0.0 => px,
        _ => fallback_dp,
    }
}

/// Resolves the rendered track length in dp along the slider axis.
///
/// Flutter maps drags and the minimum thumb separation against the
/// *rendered* track rect: `range_slider.dart:1007-1008` divides the
/// separation by `_trackRect.width`, and `range_slider.dart:1310-1314`
/// maps the global pointer position through `_trackRect`.
///
/// The laid-out [`ComputedNode`] size therefore wins whenever layout
/// produced one, converted from physical pixels through its inverse
/// scale factor, like the sheet-drag measurement (`sheet_drag.rs`).
///
/// The default spawn sizes the root `Percent(100)` of its parent
/// (`slider.rs`), whose `Node` width carries no length at all. Reading
/// `Node::width` there silently fell back to the nominal default length
/// (192 dp, T28) and decoupled the drag sensitivity from the painted
/// track.
///
/// Without a measured size (headless apps without `UiPlugin`, or before
/// the first layout pass) an explicit pixel length on the node is the
/// next best truth. The caller's default-length fallback applies only
/// when neither exists, for a genuinely unmeasured node.
#[must_use]
pub(super) fn measured_track_length_dp(
    computed: Option<&ComputedNode>,
    requested: Val,
    vertical: bool,
    fallback_dp: f32,
) -> f32 {
    if let Some(computed) = computed {
        let physical = if vertical {
            computed.size().y
        } else {
            computed.size().x
        };
        let measured = physical * computed.inverse_scale_factor();
        if measured.is_finite() && measured > 0.0 {
            return measured;
        }
    }
    root_width_dp(requested, fallback_dp)
}

#[cfg(test)]
mod tests {
    use super::{
        Md3SliderGeneration, bubble_width, clamped_bubble_center_fraction, measured_track_length_dp,
    };
    use bevy::math::Vec2;
    use bevy::ui::{ComputedNode, Val};

    #[test]
    fn bubble_width_is_generation_aware() {
        // 2023 minimum is 20 dp, 2024 minimum is 36 dp.
        assert!(
            (bubble_width("1", Md3SliderGeneration::M2023, 14.0) - 28.0).abs() < 0.01,
            "single char: 20 padding + 8 advance"
        );
        assert!(
            bubble_width("1", Md3SliderGeneration::M2024, 14.0) >= 36.0,
            "2024 floor applies"
        );
        assert!(
            bubble_width("100", Md3SliderGeneration::M2023, 14.0)
                > bubble_width("1", Md3SliderGeneration::M2023, 14.0)
        );
    }

    /// A laid-out node wins over the requested length: the default
    /// `Percent(100)` spawn renders at its parent's width (480 dp
    /// here), and Flutter drags/separation read the rendered track
    /// rect (`range_slider.dart:1007-1008,1310-1314`), not the
    /// nominal fallback. Physical pixels convert through the inverse
    /// scale factor (960 physical at 2x DPR is 480 dp).
    #[test]
    fn measured_track_length_prefers_computed_node_size() {
        let computed = ComputedNode {
            size: Vec2::new(960.0, 96.0),
            inverse_scale_factor: 0.5,
            ..ComputedNode::default()
        };
        assert_eq!(
            measured_track_length_dp(Some(&computed), Val::Percent(100.0), false, 240.0),
            480.0,
            "percent root measures at the rendered width"
        );
        assert_eq!(
            measured_track_length_dp(Some(&computed), Val::Percent(100.0), true, 240.0),
            48.0,
            "vertical sliders measure along the height axis"
        );
        assert_eq!(
            measured_track_length_dp(Some(&computed), Val::Px(240.0), false, 240.0),
            480.0,
            "the rendered size also wins over an explicit pixel length \
             when a parent constraint shrinks the track"
        );
    }

    /// Before layout (or headless without `UiPlugin`) the computed
    /// size is zero and the explicit pixel length is the measurement;
    /// only a genuinely unmeasured node reaches the passed fallback.
    #[test]
    fn measured_track_length_falls_back_through_pixels_to_nominal() {
        let unmeasured = ComputedNode::default();
        assert_eq!(
            measured_track_length_dp(Some(&unmeasured), Val::Px(80.0), false, 240.0),
            80.0,
            "explicit pixel length survives a zero computed size"
        );
        assert_eq!(
            measured_track_length_dp(Some(&unmeasured), Val::Percent(100.0), false, 240.0),
            240.0,
            "percent root without layout falls back to the nominal length"
        );
        assert_eq!(
            measured_track_length_dp(None, Val::Auto, true, 240.0),
            240.0,
            "no computed node at all falls back the same way"
        );
    }

    #[test]
    fn center_clamps_at_screen_edges() {
        // 240 dp root, 36 dp bubble: centre must stay within [26, 214].
        let at_start = clamped_bubble_center_fraction(0.0, 240.0, 36.0);
        assert!(at_start.mul_add(240.0, -26.0).abs() < 0.01);
        let at_end = clamped_bubble_center_fraction(1.0, 240.0, 36.0);
        assert!(at_end.mul_add(240.0, -214.0).abs() < 0.01);
        let mid = clamped_bubble_center_fraction(0.5, 240.0, 36.0);
        assert!((mid - 0.5).abs() < f32::EPSILON);
        assert_eq!(
            clamped_bubble_center_fraction(0.25, 0.0, 36.0),
            0.25,
            "degenerate width passes through"
        );
    }
}

//! Horizontal direction, RTL mirroring, logical edges, and effective text/motion metrics.

use crate::core::layout::{Md3Align, Md3EdgeInsets};
use crate::foundations::motion::{DurationToken, MotionTokens};
use crate::foundations::theme::{LayoutDirection, Md3Theme};

/// Resolves the horizontal direction configured on `theme`.
#[must_use]
pub const fn resolve_horizontal_direction(theme: &Md3Theme) -> LayoutDirection {
    theme.direction
}

/// Swaps the left and right insets for right-to-left layouts.
///
/// Top and bottom are never mirrored, so safe-area and notch insets stay
/// physical while logical start/end padding follows the text direction.
#[must_use]
pub const fn mirror_edge_insets(
    insets: Md3EdgeInsets,
    direction: LayoutDirection,
) -> Md3EdgeInsets {
    if direction.is_rtl() {
        Md3EdgeInsets::new(insets.top, insets.left, insets.bottom, insets.right)
    } else {
        insets
    }
}

/// Mirrors a logical main-axis alignment for the given direction.
///
/// [`Md3Align::Start`] and [`Md3Align::End`] swap in right-to-left layouts;
/// centred, stretched, and space-between children are direction-agnostic.
#[must_use]
pub const fn mirror_alignment(align: Md3Align, direction: LayoutDirection) -> Md3Align {
    if !direction.is_rtl() {
        return align;
    }
    match align {
        Md3Align::Start => Md3Align::End,
        Md3Align::End => Md3Align::Start,
        other => other,
    }
}

/// A leading or trailing slot in logical order.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3LogicalEdge {
    /// Leading edge: left in left-to-right, right in right-to-left.
    #[default]
    Start,
    /// Trailing edge: right in left-to-right, left in right-to-left.
    End,
}

/// A physical horizontal edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3PhysicalEdge {
    /// Physical left edge.
    Left,
    /// Physical right edge.
    Right,
}

/// Resolves a logical start/end slot onto a physical edge.
#[must_use]
pub const fn resolve_logical_edge(
    edge: Md3LogicalEdge,
    direction: LayoutDirection,
) -> Md3PhysicalEdge {
    match (edge, direction) {
        (Md3LogicalEdge::Start, LayoutDirection::Ltr)
        | (Md3LogicalEdge::End, LayoutDirection::Rtl) => Md3PhysicalEdge::Left,
        (Md3LogicalEdge::Start, LayoutDirection::Rtl)
        | (Md3LogicalEdge::End, LayoutDirection::Ltr) => Md3PhysicalEdge::Right,
    }
}

/// Returns the effective font size in logical pixels for a scale-independent
/// size expressed in `sp`.
///
/// The theme's global text scale is unbounded (Flutter's platform
/// scaler, `text_scaler.dart:62-75`), so a `200 %` system setting
/// doubles every size; fixed-size surfaces clamp per subtree
/// instead of the theme imposing a global ceiling.
#[must_use]
pub const fn effective_font_size_px(size_sp: f32, theme: &Md3Theme) -> f32 {
    theme.scaled_sp(size_sp)
}

/// Returns the effective line height in logical pixels for `size_sp`.
///
/// `line_height_ratio` is the font's line height as a multiple of its size
/// (for example `1.5`); the ratio is applied after the theme text scale so the
/// baseline grid stays proportional.
#[must_use]
pub const fn effective_line_height_px(
    size_sp: f32,
    line_height_ratio: f32,
    theme: &Md3Theme,
) -> f32 {
    let size = effective_font_size_px(size_sp, theme);
    if line_height_ratio.is_finite() {
        size * line_height_ratio
    } else {
        size
    }
}

/// Resolves a motion token under the theme's Reduced Motion preference.
///
/// With Reduced Motion enabled every choreographed duration collapses to
/// zero (`MediaQuery.disableAnimations` stops tickers entirely).
#[must_use]
pub const fn effective_motion_duration_secs(token: DurationToken, theme: &Md3Theme) -> f32 {
    MotionTokens::effective_secs(token, theme.reduced_motion)
}

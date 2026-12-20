//! Legal-range helpers for [`ScrollViewState`]: the effective
//! `min..=max` offset range (Flutter `minScrollExtent..=maxScrollExtent`,
//! `widgets/scroll_metrics.dart:88-98`; found-scroll-sliver WP-9/SCROLL-05),
//! the `bevy_ui::ScrollPosition` paint clamp, and the one-shot anchor
//! placement. Split out of `state.rs`/`state_motion.rs` so the extent
//! vocabulary lives in one place (WP-9).

use super::physics::{ScrollAxis, ScrollPhysics};
use super::state::ScrollViewState;
use super::state::sanitize_offset_component;
use bevy::math::Vec2;

impl ScrollViewState {
    /// Smallest legal offset per axis (`ScrollMetrics.minScrollExtent`):
    /// the sanitized [`Self::min_extent`] clamped so it never exceeds
    /// [`Self::finite_max_offset`] (the `min ≤ max` invariant Flutter
    /// asserts in `ScrollMetrics.extentInside`,
    /// `widgets/scroll_metrics.dart:139-150`), applied when a host sets
    /// a positive minimum on a fits-content view. The default is
    /// [`Vec2::ZERO`] on both axes — the historical range — so every
    /// clamp stays identical until a host opts into a nonzero minimum.
    #[must_use]
    pub fn finite_min_offset(&self) -> Vec2 {
        let raw = sanitize_min_extent(self.min_extent);
        let max = self.finite_max_offset();
        Vec2::new(raw.x.min(max.x), raw.y.min(max.y))
    }

    /// Largest legal offset per axis (`ScrollMetrics.maxScrollExtent`),
    /// usable for clamping (S-06): componentwise, `+∞` survives as an
    /// unbounded legal maximum (infinite content scrolls forever on
    /// that axis), while `NaN` (e.g. `∞ - ∞`) and `-∞` collapse that
    /// component to zero without touching the other axis.
    #[must_use]
    pub fn finite_max_offset(&self) -> Vec2 {
        let raw = self.content_extent - self.viewport_extent;
        Vec2::new(
            sanitize_max_offset_component(raw.x),
            sanitize_max_offset_component(raw.y),
        )
    }

    /// Jumps to the start (`forward == false`) or end (`true`) of
    /// the legal offset range along this view's
    /// [`ScrollAxis`](super::physics::ScrollAxis) (Flutter
    /// `ScrollPosition.jumpTo(minScrollExtent/maxScrollExtent)`
    /// behind `EditableText`'s `ScrollToDocumentBoundaryIntent`,
    /// `editable_text.dart:5651-5658`): the other axis keeps its
    /// offset, and an infinite legal maximum keeps the current
    /// component (a boundary that does not exist cannot be jumped
    /// to). Returns the new offset.
    pub fn scroll_to_document_boundary(&mut self, forward: bool) -> Vec2 {
        let boundary = if forward {
            self.finite_max_offset()
        } else {
            self.finite_min_offset()
        };
        let finite_component = |target: f32, current: f32| {
            if target.is_finite() { target } else { current }
        };
        let mut target = self.offset;
        match self.axis {
            ScrollAxis::Horizontal => target.x = finite_component(boundary.x, target.x),
            ScrollAxis::Vertical => target.y = finite_component(boundary.y, target.y),
            ScrollAxis::Both => {
                target.x = finite_component(boundary.x, target.x);
                target.y = finite_component(boundary.y, target.y);
            }
        }
        self.jump_to(target)
    }

    /// Jumps one viewport page along this view's
    /// [`ScrollAxis`](super::physics::ScrollAxis) (Flutter
    /// `ScrollIntent` with `ScrollIncrementType.page`,
    /// `editable_text.dart:5660-5687`): the destination is the
    /// current offset plus or minus the viewport extent on the
    /// scroll axis, clamped into the legal range. A non-finite or
    /// non-positive viewport extent reads as a zero page (the jump
    /// then only re-clamps). Returns the new offset.
    pub fn scroll_by_page(&mut self, forward: bool) -> Vec2 {
        let min = self.finite_min_offset();
        let max = self.finite_max_offset();
        let page_component = |viewport: f32| {
            if viewport.is_finite() && viewport > 0.0 {
                viewport
            } else {
                0.0
            }
        };
        let step = |current: f32, viewport: f32, lo: f32, hi: f32| {
            let delta = page_component(viewport);
            let delta = if forward { delta } else { -delta };
            (current + delta).clamp(lo, hi)
        };
        let mut target = self.offset;
        match self.axis {
            ScrollAxis::Horizontal => {
                target.x = step(target.x, self.viewport_extent.x, min.x, max.x);
            }
            ScrollAxis::Vertical => {
                target.y = step(target.y, self.viewport_extent.y, min.y, max.y);
            }
            ScrollAxis::Both => {
                target.x = step(target.x, self.viewport_extent.x, min.x, max.x);
                target.y = step(target.y, self.viewport_extent.y, min.y, max.y);
            }
        }
        self.jump_to(target)
    }

    /// Desired painted spacer-window start for a pixels-space
    /// `offset`: the offset plus [`Self::paint_window_shift`] on
    /// each axis (the identity for every non-centered view).
    pub(super) fn painted_window_offset(&self, offset: Vec2) -> Vec2 {
        Vec2::new(
            sanitize_offset_component(offset.x) + self.paint_window_shift.x,
            sanitize_offset_component(offset.y) + self.paint_window_shift.y,
        )
    }

    /// Per-axis maximum painted window start: the centered override
    /// when present, otherwise the legal pixels maximum.
    pub(super) fn painted_window_max(&self) -> Vec2 {
        self.paint_window_max
            .unwrap_or_else(|| self.finite_max_offset())
    }

    /// Clamps a window-space coordinate into the paintable range
    /// (`0.0..=max` per measured axis; unmeasured axes keep the
    /// sanitized value, matching [`Self::paint_clamped_offset`]).
    pub(super) fn clamped_painted_window(&self, window: Vec2) -> Vec2 {
        let max = self.painted_window_max();
        Vec2::new(
            clamp_paint_axis(
                sanitize_offset_component(window.x),
                self.axis_measured(true),
                max.x,
            ),
            clamp_paint_axis(
                sanitize_offset_component(window.y),
                self.axis_measured(false),
                max.y,
            ),
        )
    }

    /// Clamps `offset` into the range Bevy can paint through
    /// [`bevy::ui::ScrollPosition`](bevy::ui::ScrollPosition)
    /// (`0.0..=max` per measured axis; unmeasured axes keep the
    /// sanitized value, exactly like [`Self::clamped_offset`]). The
    /// legal-but-negative share of an offset (a nonzero
    /// [`Self::finite_min_offset`], or bouncing overscroll) is *not*
    /// representable in `ScrollPosition` — Bevy clamps it — so the
    /// sync pass paints `offset - paint_clamped_offset(offset)`
    /// through the content wrapper's transform instead (WP-9).
    ///
    /// Centered sliver views keep Flutter pixels on the state while
    /// Bevy's scroll position addresses the spacer window start:
    /// `Self::painted_window_offset` applies the centered shift and
    /// this clamps the resulting window start into the paintable
    /// range (SCROLL-31/WP-28-1).
    #[must_use]
    pub fn paint_clamped_offset(&self, offset: Vec2) -> Vec2 {
        self.clamped_painted_window(self.painted_window_offset(offset))
    }

    /// The share of the current offset the sync pass paints through
    /// the content wrapper instead of `ScrollPosition`
    /// (`painted_window - paint_clamped_offset(offset)`): nonzero
    /// for a legal negative offset, the centered blank band, bouncing
    /// overscroll past either edge, or a short centered forward
    /// sequence; zero in the paintable range and on unmeasured axes.
    #[must_use]
    pub fn past_paint_excess(&self) -> Vec2 {
        let escaped = Vec2::new(
            sanitize_offset_component(self.offset.x),
            sanitize_offset_component(self.offset.y),
        );
        self.painted_window_offset(escaped) - self.paint_clamped_offset(escaped)
    }

    /// Whether the sync pass is currently painting part of the
    /// offset through the wrapper (bouncing overscroll, or a legal
    /// offset below the `ScrollPosition` range): adoption of native
    /// `ScrollPosition` writes must stand down then, because the
    /// painted `ScrollPosition` is a clamped projection of the
    /// state offset and re-adopting it would erase the wrapper share.
    /// A clamping view sitting *past* its legal range (an unsettled
    /// `jump_to`) does not count — native writes still adopt there,
    /// as before WP-9.
    #[must_use]
    pub fn paints_past_edge(&self) -> bool {
        if self.past_paint_excess() == Vec2::ZERO {
            return false;
        }
        self.physics == ScrollPhysics::Bouncing || !self.out_of_range()
    }

    /// The sanitized [`Self::anchor`] fraction in `0.0..=1.0`
    /// (non-finite anchors read as `0.0`, the start edge).
    #[must_use]
    pub const fn anchor_fraction(&self) -> f32 {
        sanitize_anchor(self.anchor)
    }

    /// The offset the anchor placement targets, per axis:
    /// `min + anchor * (max - min)` on axes the view scrolls along
    /// (Flutter's centered-viewport reading of an anchor fraction,
    /// simplified to a position inside the legal range — this crate
    /// has no center-sliver concept to place the zero line against,
    /// see [`ScrollViewState::anchor`]). Axes with an infinite legal
    /// maximum keep the current offset component (a fraction of an
    /// unbounded range is undefined).
    #[must_use]
    pub fn anchor_offset(&self) -> Vec2 {
        let min = self.finite_min_offset();
        let max = self.finite_max_offset();
        let anchor = self.anchor_fraction();
        let axis_offset = |min_c: f32, max_c: f32, current: f32| {
            if min_c.is_finite() && max_c.is_finite() {
                anchor.mul_add(max_c - min_c, min_c)
            } else {
                current
            }
        };
        Vec2::new(
            if self.axis.allows_horizontal() {
                axis_offset(min.x, max.x, self.offset.x)
            } else {
                self.offset.x
            },
            if self.axis.allows_vertical() {
                axis_offset(min.y, max.y, self.offset.y)
            } else {
                self.offset.y
            },
        )
    }

    /// Applies the pending anchor placement once both extents of a
    /// scroll axis are measured (spawn with pinned extents, or the
    /// first `set_extents`/`measure_from_computed` pass — WP-9 step
    /// 3). One-shot: the pending flag clears on the first measured
    /// pass, when a movement method (`jump_to`, `animate_to`,
    /// `scroll_by`, `apply_user_offset` — the restoration lookup
    /// rides `jump_to`) takes over, or when an activity is already
    /// running. Axes that are not measured yet stay pending.
    pub(super) fn apply_anchor_if_pending(&mut self) {
        if !self.anchor_pending {
            return;
        }
        if self.scroll_velocity != Vec2::ZERO || self.animation.is_some() {
            self.anchor_pending = false;
            return;
        }
        let horizontal = self.axis.allows_horizontal() && self.axis_measured(true);
        let vertical = self.axis.allows_vertical() && self.axis_measured(false);
        if !horizontal && !vertical {
            return;
        }
        let target = self.anchor_offset();
        if horizontal {
            self.offset.x = target.x;
        }
        if vertical {
            self.offset.y = target.y;
        }
        self.anchor_pending = false;
    }
}

/// Sanitizes a host-supplied minimum extent per component: finite
/// values pass through (negative minima are the WP-9/center-viewport
/// case), non-finite components collapse to `0` without touching the
/// other axis — an infinite minimum has no legal reading, unlike an
/// infinite maximum (unbounded content).
pub(super) const fn sanitize_min_extent(min_extent: Vec2) -> Vec2 {
    Vec2::new(
        sanitize_min_component(min_extent.x),
        sanitize_min_component(min_extent.y),
    )
}

const fn sanitize_min_component(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// Sanitizes an anchor fraction: finite values clamp into
/// `0.0..=1.0`, non-finite values read as `0.0` (the start edge —
/// today's behaviour).
pub(super) const fn sanitize_anchor(anchor: f32) -> f32 {
    if anchor.is_finite() {
        anchor.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// One max-offset component for clamping: `NaN` and `-∞` become `0`,
/// `+∞` stays unbounded, finite values clamp at zero (S-06).
fn sanitize_max_offset_component(value: f32) -> f32 {
    if value.is_nan() || value == f32::NEG_INFINITY {
        0.0
    } else {
        value.max(0.0)
    }
}

/// Clamps one sanitized offset component into the paintable
/// `0.0..=max` range when its axis is measured; unmeasured axes keep
/// the sanitized value (the `ScrollPosition` paint clamp of WP-9,
/// mirroring `clamped_offset`'s measured-axis gating).
const fn clamp_paint_axis(value: f32, measured: bool, max: f32) -> f32 {
    if measured {
        value.clamp(0.0, max)
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::Vec2;

    use super::sanitize_anchor;
    use super::sanitize_min_extent;
    use crate::scroll::ScrollViewState;

    #[test]
    fn sanitize_min_extent_keeps_finite_negatives_and_collapses_non_finite() {
        assert_eq!(
            sanitize_min_extent(Vec2::new(-200.0, 50.0)),
            Vec2::new(-200.0, 50.0)
        );
        assert_eq!(
            sanitize_min_extent(Vec2::new(f32::NAN, f32::INFINITY)),
            Vec2::ZERO
        );
        assert_eq!(
            sanitize_min_extent(Vec2::new(f32::NEG_INFINITY, -0.5)),
            Vec2::new(0.0, -0.5)
        );
    }

    #[test]
    fn sanitize_anchor_clamps_into_the_unit_interval() {
        assert_eq!(sanitize_anchor(0.5), 0.5);
        assert_eq!(sanitize_anchor(-1.0), 0.0);
        assert_eq!(sanitize_anchor(2.0), 1.0);
        assert_eq!(sanitize_anchor(f32::NAN), 0.0);
        assert_eq!(sanitize_anchor(f32::INFINITY), 0.0);
    }

    #[test]
    fn finite_min_offset_never_exceeds_finite_max() {
        // Flutter asserts minScrollExtent <= maxScrollExtent
        // (`widgets/scroll_metrics.dart:139-150`): a positive minimum
        // on a fits-content view collapses onto the maximum.
        let mut state = ScrollViewState {
            viewport_extent: Vec2::new(400.0, 400.0),
            content_extent: Vec2::new(400.0, 400.0),
            min_extent: Vec2::new(100.0, -200.0),
            ..ScrollViewState::default()
        };
        assert_eq!(state.finite_max_offset(), Vec2::ZERO);
        assert_eq!(state.finite_min_offset(), Vec2::new(0.0, -200.0));
        state.content_extent = Vec2::new(1_000.0, 1_000.0);
        assert_eq!(state.finite_min_offset(), Vec2::new(100.0, -200.0));
    }

    #[test]
    fn anchor_offset_is_the_fractional_position_in_the_legal_range() {
        // Viewport 400, content 1200 -> max 800, min -200: the range
        // is 1000 wide, so anchor 0.5 lands at 300 (centered).
        let state = ScrollViewState {
            viewport_extent: Vec2::new(400.0, 400.0),
            content_extent: Vec2::new(400.0, 1_200.0),
            min_extent: Vec2::new(0.0, -200.0),
            anchor: 0.5,
            ..ScrollViewState::default()
        };
        assert_eq!(state.anchor_offset().y, 300.0);
        // The cross axis (horizontal on a vertical view) is untouched.
        assert_eq!(state.anchor_offset().x, 0.0);
    }

    #[test]
    fn document_boundary_and_page_jumps_follow_the_scroll_axis() {
        // WP-27-1/TXT-04: macOS Home/End/Page scroll the field
        // viewport (`editable_text.dart:5651-5687`), not the caret.
        use crate::scroll::ScrollAxis;
        let mut state = ScrollViewState {
            axis: ScrollAxis::Horizontal,
            offset: Vec2::new(150.0, 9.0),
            viewport_extent: Vec2::new(200.0, 50.0),
            content_extent: Vec2::new(1_000.0, 500.0),
            ..ScrollViewState::default()
        };
        assert_eq!(state.scroll_by_page(true), Vec2::new(350.0, 9.0));
        assert_eq!(state.scroll_by_page(false), Vec2::new(150.0, 9.0));
        assert_eq!(
            state.scroll_to_document_boundary(true),
            Vec2::new(800.0, 9.0),
            "end lands on content - viewport (the legal maximum)"
        );
        assert_eq!(
            state.scroll_to_document_boundary(false),
            Vec2::new(0.0, 9.0),
            "home lands on the legal minimum"
        );
        // Page past the end clamps instead of overshooting.
        state.offset = Vec2::new(750.0, 0.0);
        assert_eq!(state.scroll_by_page(true).x, 800.0);
        // Content that fits the viewport never scrolls.
        state.content_extent = Vec2::new(100.0, 500.0);
        state.offset = Vec2::ZERO;
        assert_eq!(state.scroll_by_page(true), Vec2::ZERO);
        assert_eq!(state.scroll_to_document_boundary(true), Vec2::ZERO);
    }
}

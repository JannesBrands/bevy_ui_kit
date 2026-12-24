//! Incoming constraint-interval reconstruction (WP-2, finding C03).
//!
//! Flutter render objects receive a `BoxConstraints` interval while laying
//! out (`rendering/flex.dart` › `idealMainSize`, bounded only when the
//! maximum is finite; `rendering/stack.dart` › `_computeSize`;
//! `rendering/shifted_box.dart` › `RenderFractionallySizedOverflowBox`).
//!
//! Bevy/Taffy exposes no such probe, so the runtime systems used to
//! approximate an incoming maximum by the previous frame's parent
//! `ComputedNode` content size.
//!
//! That is wrong through a shrink-wrapping ancestor: the parent's *size* is
//! its content size, which is smaller than the *maximum* its own incoming
//! constraints granted the child.
//!
//! [`incoming_interval`] reconstructs the interval deterministically from
//! the ancestors' [`Node`] styles instead (root to leaf):
//!
//! - the walk starts from a loose, unbounded interval (`0..∞`);
//! - a pixel extent is tight — cut by the node's `min_*`/`max_*` bounds
//!   and capped by the received maximum (`enforce` against the incoming
//!   bound; the received minimum never raises an explicit extent,
//!   because a definite ancestor box is loose for its children in Taffy);
//! - a percentage extent scales the received interval and is cut by the
//!   node's own bounds;
//! - a definite extent hands its (deflated) size interval to its
//!   children, while an `auto` pass-through ancestor hands a loose
//!   interval: the received maximum cut by its `max_*`, floored only by
//!   its own `min_*` bound;
//! - pixel padding/border deflate the interval (percentage padding only
//!   resolves against a finite received maximum);
//! - the ancestor's own margins deflate the space its *border box*
//!   receives before its extent/bounds are priced (WP-25-8/F-10, the
//!   pure-fold counterpart of the measured overlay's deflation):
//!   - pixel margins keep their sign (negative margins grow the space,
//!     like Flutter's `BoxConstraints.deflate`);
//!   - percentage margins resolve against the received maximum on the
//!     width axis.
//!
//!     Bevy resolves margin percentages against the parent width on both
//!     axes, and a single-axis fold cannot price that base on the height
//!     axis.
//!
//!     So a percentage height margin (or any percentage margin against an
//!     unknown maximum, or a viewport/font margin) makes the interval
//!     unknown and the caller falls back to the measured parent;
//!   - `auto` margins price as `0.0`, matching the measured helpers in
//!     `runtime_common`;
//! - an ancestor's `box_sizing` prices its authored extent and
//!   `min_*`/`max_*` bounds in their own reference frame
//!   (WP-25-8/F-10):
//!   - a `ContentBox` extent/bound names the *content* size, so it is
//!     converted to the border-box reference (`+` padding/border) before
//!     the fold and the usual deflate hands the content size to the
//!     children;
//!   - a `BorderBox` extent/bound already names the border box and folds
//!     unchanged.
//!
//!   Percentage extents scale the received (pre-margin) parent content
//!   interval in both frames, exactly like Taffy resolves them;
//! - a scrolling ancestor, a grid ancestor, or the main axis of a marked
//!   flex container
//!   ([`FlexContainerNode`](super::runtime_flex::FlexContainerNode))
//!   breaks the axis in the pure reconstruction: the child interval is
//!   unbounded there because the flex / grid allocation (or the
//!   scrollable content extent) cannot be derived from styles alone.
//!
//!   The measured allocation overlay in `runtime_common::parent_probe`
//!   (WP-21-1/C-02) completes exactly those broken flex/grid axes from
//!   this frame's `ComputedNode` sizes: a tight flex share or grid track
//!   as a tight interval, a loose flex share as a maximum.
//!
//!   A scrolling axis stays unbounded, exactly like Flutter's infinite
//!   scroll constraints;
//! - viewport and font units (WP-28-1/C-L13) resolve against the probe
//!   context: `Vw`/`Vh`/`VMin`/`VMax` scale the logical viewport size and
//!   `Em`/`Rem` multiply the ancestor's layout `EmSize`/`RemSize`
//!   (snapshotted from its `ComputedNode`), for extents, bounds,
//!   padding/border, and margins alike.
//!
//!   A zero/absent viewport or font base stays unresolved;
//! - an aggregating `auto` axis (a block's height) and extents the pure
//!   function cannot resolve (a percentage chain that never meets a
//!   finite ancestor, or a viewport/font unit without a pricing base)
//!   yield an *unknown* interval;
//! - an `auto` cross axis (and any `auto` axis of an unmarked pass-through
//!   box such as a `Container`/`Padding` node, which is not a Flutter flex
//!   container) propagates the received interval through, deflated —
//!   exactly the shrinking-ancestor case.
//!
//! An unknown or unbounded maximum is not an error: every consumer falls
//! back to the pre-existing measured-parent path (parent `ComputedNode`
//! content on a definite chain, see `runtime_common`), so reconstruction
//! only changes behaviour where it knows better.
//!
//! The documented fallback cases — flex/grid allocation axes,
//! viewport-relative extents without a pricing base, percentage chains
//! that never meet a finite ancestor, and percentage padding/margins
//! against an unknown maximum — are precisely the inputs that can lag a
//! resize by one layout frame.
//!
//! Writes produced from reconstructed or fallback intervals still land in
//! the next Taffy layout pass (`PostLayout`, WP-13); see the `layout`
//! module's "One-pass runtime timing (LAYOUT-05)" section for the affected
//! widget list and the explicit-extent guidance for first-frame-critical
//! layouts.

use super::runtime_common::RuntimeAxis;
use super::runtime_flex::FlexChildKind;
use bevy::math::Vec2;
use bevy::ui::{
    BoxSizing, Display, FlexDirection, Overflow, OverflowAxis, PositionType, UiRect, Val,
};

/// One axis of a constraint interval: the bounds a parent imposes on a
/// child along that axis.
///
/// `None` means "not reconstructed" (the maximum is unbounded or the value
/// is unknown); consumers must fall back to the measured-parent path
/// instead of treating `None` as a size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct AxisInterval {
    /// Lower bound in logical pixels (`None` = unknown).
    pub(super) min: Option<f32>,
    /// Upper bound in logical pixels (`None` = unbounded/unknown).
    pub(super) max: Option<f32>,
}

impl AxisInterval {
    /// Fully unknown interval: no bound was reconstructed.
    pub(super) const UNKNOWN: Self = Self {
        min: None,
        max: None,
    };

    /// Loose unbounded interval used where an axis breaks (scroll, grid,
    /// flex main axis): the minimum is known to be `0`, the maximum is
    /// deliberately not reconstructed.
    pub(super) const UNBOUNDED: Self = Self {
        min: Some(0.0),
        max: None,
    };

    /// Whether a finite maximum was reconstructed.
    #[must_use]
    pub(super) const fn has_finite_max(self) -> bool {
        matches!(self.max, Some(max) if max.is_finite())
    }
}

/// Style snapshot of one ancestor for the interval walk. Only the fields
/// the reconstruction depends on are copied out of [`Node`].
#[derive(Debug, Clone, Copy)]
pub(super) struct AncestorInfo {
    pub(super) width: Val,
    pub(super) height: Val,
    pub(super) min_width: Val,
    pub(super) min_height: Val,
    pub(super) max_width: Val,
    pub(super) max_height: Val,
    pub(super) padding: UiRect,
    pub(super) border: UiRect,
    /// Which box the authored extent/bounds name (WP-25-8/F-10):
    /// `BorderBox` (the Bevy default) prices them as border-box
    /// sizes; `ContentBox` prices them as content sizes, converted by
    /// `+` padding/border before the fold. Copied from
    /// [`Node::box_sizing`](bevy::ui::Node) by the snapshot.
    pub(super) box_sizing: BoxSizing,
    /// Own margins. The pure reconstruction deflates the space the
    /// border box receives by them (WP-25-8/F-10; consumers still
    /// subtract the *target's* own margins, which are not part of the
    /// ancestor chain), and the measured-allocation overlay deflates
    /// intermediate ancestors by theirs (WP-21-1/C-02).
    pub(super) margin: UiRect,
    /// The ancestor's `EmSize` in logical pixels, copied from its
    /// [`ComputedNode`](bevy::ui::ComputedNode) (Bevy's default `20.0`
    /// when the snapshot carries no layout node). Prices `Val::Em`
    /// extents, bounds, padding/border, and margins against the same
    /// base Taffy resolves them with (WP-28-1/C-L13).
    pub(super) em_size: f32,
    /// The ancestor's `RemSize` in logical pixels, copied from its
    /// [`ComputedNode`](bevy::ui::ComputedNode) (Bevy's default `20.0`
    /// when absent). Prices `Val::Rem` lengths (WP-28-1/C-L13).
    pub(super) rem_size: f32,
    pub(super) display: Display,
    /// Own positioning, for the grid-allocation overlay: only a
    /// relatively positioned grid item receives a track allocation.
    pub(super) position_type: PositionType,
    pub(super) flex_direction: FlexDirection,
    pub(super) overflow: Overflow,
    /// Whether the ancestor carries a `FlexContainerNode` marker (spawned
    /// by the `Row`/`Column`/`Flex` widgets). Marked flex containers break
    /// their main axis (allocation unknown); unmarked `Display::Flex`
    /// nodes (`Container`, `Padding`, proxy inner nodes) are pass-through
    /// boxes whose received interval propagates to their children.
    pub(super) is_flex_container: bool,
    /// Whether the ancestor is an `Expanded`/`Flexible` wrapper root
    /// (its [`FlexChildKind`] fit), read by the measured-allocation
    /// overlay in `runtime_common` (WP-21-1/C-02). The pure
    /// reconstruction ignores it: the wrapper's flex-container parent
    /// already breaks the main axis above it.
    pub(super) flex_child_kind: Option<FlexChildKind>,
    /// Whether the ancestor is a known pass-through proxy node
    /// ([`PassThroughNode`](super::runtime_common::PassThroughNode)):
    /// the synthetic inner node of a `ConstrainedBox`/escape box (with
    /// its outer root), which carries the default `Row` flex direction
    /// but no flex semantics of its own.
    ///
    /// The measured flex-allocation overlay skips these when qualifying
    /// the real flex container above a flex-child wrapper
    /// (WP-24-2/C-L01); the pure interval reconstruction ignores the flag
    /// (an unmarked pass-through box already propagates its interval).
    pub(super) is_pass_through: bool,
}

impl Default for AncestorInfo {
    fn default() -> Self {
        Self {
            width: Val::Auto,
            height: Val::Auto,
            min_width: Val::Auto,
            min_height: Val::Auto,
            max_width: Val::Auto,
            max_height: Val::Auto,
            padding: UiRect::ZERO,
            border: UiRect::ZERO,
            box_sizing: BoxSizing::DEFAULT,
            margin: UiRect::ZERO,
            em_size: 20.0,
            rem_size: 20.0,
            display: Display::Flex,
            position_type: PositionType::Relative,
            flex_direction: FlexDirection::Row,
            overflow: Overflow::DEFAULT,
            is_flex_container: false,
            flex_child_kind: None,
            is_pass_through: false,
        }
    }
}

impl AncestorInfo {
    /// The extent [`Val`] of this ancestor on `axis`.
    #[must_use]
    pub(super) const fn extent(self, axis: RuntimeAxis) -> Val {
        match axis {
            RuntimeAxis::Width => self.width,
            RuntimeAxis::Height => self.height,
        }
    }

    /// The minimum-extent [`Val`] of this ancestor on `axis`.
    #[must_use]
    pub(super) const fn min_bound_val(self, axis: RuntimeAxis) -> Val {
        match axis {
            RuntimeAxis::Width => self.min_width,
            RuntimeAxis::Height => self.min_height,
        }
    }

    /// The maximum-extent [`Val`] of this ancestor on `axis`.
    #[must_use]
    pub(super) const fn max_bound_val(self, axis: RuntimeAxis) -> Val {
        match axis {
            RuntimeAxis::Width => self.max_width,
            RuntimeAxis::Height => self.max_height,
        }
    }

    /// The overflow mode of this ancestor on `axis`.
    #[must_use]
    pub(super) const fn overflow(self, axis: RuntimeAxis) -> OverflowAxis {
        match axis {
            RuntimeAxis::Width => self.overflow.x,
            RuntimeAxis::Height => self.overflow.y,
        }
    }

    /// Padding plus border edge values (padding start/end, border
    /// start/end) on `axis`.
    const fn padding_border_edges(self, axis: RuntimeAxis) -> [Val; 4] {
        match axis {
            RuntimeAxis::Width => [
                self.padding.left,
                self.padding.right,
                self.border.left,
                self.border.right,
            ],
            RuntimeAxis::Height => [
                self.padding.top,
                self.padding.bottom,
                self.border.top,
                self.border.bottom,
            ],
        }
    }

    /// Margin edge values (start/end) on `axis`.
    const fn margin_edges(self, axis: RuntimeAxis) -> [Val; 2] {
        match axis {
            RuntimeAxis::Width => [self.margin.left, self.margin.right],
            RuntimeAxis::Height => [self.margin.top, self.margin.bottom],
        }
    }

    /// Whether `axis` is this ancestor's flex main axis (only meaningful
    /// for a marked flex container): its children's size along that axis
    /// is an allocation this reconstruction does not guess.
    const fn is_main_axis(self, axis: RuntimeAxis) -> bool {
        self.is_flex_container
            && matches!(
                (axis, self.flex_direction),
                (
                    RuntimeAxis::Width,
                    FlexDirection::Row | FlexDirection::RowReverse
                ) | (
                    RuntimeAxis::Height,
                    FlexDirection::Column | FlexDirection::ColumnReverse
                )
            )
    }

    /// Whether this ancestor's size along `axis` aggregates (sums) its
    /// children when its extent there is `auto`, so a computed extent
    /// there is derived from the subtree being sized.
    ///
    /// This is the rule the definite-chain walk in `runtime_common` has
    /// always used; the interval reconstruction applies it to `auto` block
    /// heights (marked flex containers break on their main axis separately,
    /// and unmarked pass-through boxes propagate their received interval).
    pub(super) fn aggregates_along(self, axis: RuntimeAxis) -> bool {
        if self.display != Display::Flex {
            return matches!(self.display, Display::Block) && axis == RuntimeAxis::Height;
        }
        matches!(
            (axis, self.flex_direction),
            (
                RuntimeAxis::Width,
                FlexDirection::Row | FlexDirection::RowReverse
            ) | (
                RuntimeAxis::Height,
                FlexDirection::Column | FlexDirection::ColumnReverse
            )
        )
    }
}

/// Clamps a finite point into `[low, high]` (either bound may be infinite).
fn clamp_point(value: f32, low: f32, high: f32) -> f32 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

/// Largest of two optional minima (`None` loses).
const fn max_option_min(a: Option<f32>, b: Option<f32>) -> Option<f32> {
    match (a, b) {
        (Some(x), Some(y)) => Some(if x >= y { x } else { y }),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

/// Smallest of two optional maxima (`None` = unbounded loses).
const fn min_option_max(a: Option<f32>, b: Option<f32>) -> Option<f32> {
    match (a, b) {
        (Some(x), Some(y)) => Some(if x <= y { x } else { y }),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

/// Normalizes an interval Flutter-style: a maximum below the minimum
/// rises to the minimum (the `normalize` rule in `rendering/box.dart`).
const fn normalize_interval(interval: AxisInterval) -> AxisInterval {
    match (interval.min, interval.max) {
        (Some(min), Some(max)) if min > max => AxisInterval {
            min: Some(min),
            max: Some(min),
        },
        _ => interval,
    }
}

/// Cuts `base` by optional pixel min/max bounds.
const fn apply_bounds(
    base: AxisInterval,
    min_bound: Option<f32>,
    max_bound: Option<f32>,
) -> AxisInterval {
    normalize_interval(AxisInterval {
        min: max_option_min(base.min, min_bound),
        max: min_option_max(base.max, max_bound),
    })
}

/// Resolves a viewport- or font-relative length to logical pixels
/// (WP-28-1/C-L13).
///
/// `Vw`/`Vh`/`VMin`/`VMax` scale the logical viewport (`Val::resolve`,
/// `bevy_ui` `geometry.rs`: viewport width/height or their min/max, in
/// percent); `Em`/`Rem` multiply the ancestor's logical em/rem size.
///
/// Returns `None` when the corresponding base is unknown (a zero/non-finite
/// viewport or font size), so callers keep the documented measured-parent
/// fallback instead of pricing against an absent window.
fn resolve_viewport_or_font(
    value: Val,
    em_size: f32,
    rem_size: f32,
    viewport: Vec2,
) -> Option<f32> {
    let viewport_valid =
        viewport.x.is_finite() && viewport.y.is_finite() && viewport.x > 0.0 && viewport.y > 0.0;
    match value {
        Val::Vw(percent) if percent.is_finite() && viewport_valid => {
            Some(percent / 100.0 * viewport.x)
        }
        Val::Vh(percent) if percent.is_finite() && viewport_valid => {
            Some(percent / 100.0 * viewport.y)
        }
        Val::VMin(percent) if percent.is_finite() && viewport_valid => {
            Some(percent / 100.0 * viewport.x.min(viewport.y))
        }
        Val::VMax(percent) if percent.is_finite() && viewport_valid => {
            Some(percent / 100.0 * viewport.x.max(viewport.y))
        }
        Val::Em(value) if value.is_finite() && em_size.is_finite() && em_size > 0.0 => {
            Some(value * em_size)
        }
        Val::Rem(value) if value.is_finite() && rem_size.is_finite() && rem_size > 0.0 => {
            Some(value * rem_size)
        }
        _ => None,
    }
}

/// Resolves one `min_*`/`max_*` style bound to logical pixels against the
/// received interval.
///
/// Pixel bounds resolve directly; percentage bounds resolve against the
/// received maximum (the parent content upper bound) and stay unresolved
/// while that maximum is unknown; viewport/font bounds resolve through the
/// passed window/font context (WP-28-1/C-L13).
fn resolve_bound(
    info: &AncestorInfo,
    value: Val,
    received: AxisInterval,
    viewport: Vec2,
) -> Option<f32> {
    match value {
        Val::Px(px) if px.is_finite() => Some(px.max(0.0)),
        Val::Percent(percent) if percent.is_finite() && percent >= 0.0 => {
            received.max.map(|max| percent / 100.0 * max)
        }
        other => resolve_viewport_or_font(other, info.em_size, info.rem_size, viewport)
            .map(|px| px.max(0.0)),
    }
}

/// Resolves one padding/border edge to logical pixels against the
/// received interval (percentage edges resolve against its maximum;
/// viewport/font edges resolve through the passed context, WP-28-1/C-L13).
fn resolve_edge(
    info: &AncestorInfo,
    value: Val,
    received: AxisInterval,
    viewport: Vec2,
) -> Option<f32> {
    match value {
        Val::Px(px) if px.is_finite() => Some(px.max(0.0)),
        Val::Percent(percent) if percent.is_finite() && percent >= 0.0 => {
            received.max.map(|max| percent / 100.0 * max)
        }
        // `Auto` padding/border resolves to zero in Taffy layout.
        Val::Auto => Some(0.0),
        other => resolve_viewport_or_font(other, info.em_size, info.rem_size, viewport)
            .map(|px| px.max(0.0)),
    }
}

/// Total padding plus border thickness of `info` on `axis`, or `None`
/// when an edge cannot be resolved (a percentage edge against an
/// unknown maximum, or a viewport/font unit without a pricing base).
fn padding_border_total(
    info: &AncestorInfo,
    axis: RuntimeAxis,
    received: AxisInterval,
    viewport: Vec2,
) -> Option<f32> {
    let mut total = 0.0_f32;
    for edge in info.padding_border_edges(axis) {
        total += resolve_edge(info, edge, received, viewport)?;
    }
    Some(total)
}

/// Resolves one margin edge to logical pixels for the pure fold
/// (WP-25-8/F-10).
///
/// Pixel margins keep their sign: negative margins legitimately grow the
/// space the border box may occupy, exactly as Flutter's
/// `BoxConstraints.deflate` subtracts a (here negative) inset sum
/// (`rendering/box.dart:200-212`).
///
/// Percentage margins resolve against the received maximum, but only on
/// the width axis. Bevy/Taffy resolves margin percentages against the
/// parent *width* on both axes (see `margin_value_px` in
/// `runtime_common`), and this single-axis fold has no width base while
/// folding the height axis, so a percentage height margin stays
/// unresolved.
///
/// `None` makes the whole interval unknown and the caller falls back to the
/// measured parent, like percentage padding against an unknown maximum.
///
/// `Auto` margins price as `0.0`, matching the measured helpers;
/// viewport/font margins resolve through the pricing context
/// (WP-28-1/C-L13).
fn resolve_margin_edge(
    info: &AncestorInfo,
    value: Val,
    axis: RuntimeAxis,
    received: AxisInterval,
    viewport: Vec2,
) -> Option<f32> {
    match value {
        Val::Px(px) if px.is_finite() => Some(px),
        Val::Percent(percent) if percent.is_finite() && axis == RuntimeAxis::Width => {
            received.max.map(|max| percent / 100.0 * max)
        }
        // `Auto` margins contribute `0.0` in the measured helpers.
        Val::Auto => Some(0.0),
        other => resolve_viewport_or_font(other, info.em_size, info.rem_size, viewport),
    }
}

/// Total margin of `info` on `axis`, or `None` when an edge cannot be
/// resolved (see [`resolve_margin_edge`]).
fn margin_total(
    info: &AncestorInfo,
    axis: RuntimeAxis,
    received: AxisInterval,
    viewport: Vec2,
) -> Option<f32> {
    let mut total = 0.0_f32;
    for edge in info.margin_edges(axis) {
        total += resolve_margin_edge(info, edge, axis, received, viewport)?;
    }
    Some(total)
}

/// Resolves one margin/padding/border edge to logical pixels for the
/// measured-allocation overlay.
///
/// Pixel edges resolve directly, percentage edges against
/// `percent_base_width` (Bevy resolves margin percentages against the
/// parent width on both axes), and everything else (auto padding/border is
/// zero in Taffy, viewport/font units) contributes `0.0`.
///
/// The overlay is a measured approximation, so an unpriceable edge deflates
/// by nothing rather than discarding the allocation. Negative pixel margins
/// are kept: they legitimately grow the space a child may occupy.
fn measured_edge_px(value: Val, percent_base_width: f32) -> f32 {
    match value {
        Val::Px(px) if px.is_finite() => px,
        Val::Percent(percent) if percent.is_finite() => {
            percent / 100.0 * percent_base_width.max(0.0)
        }
        _ => 0.0,
    }
}

/// Total space `info` consumes between an allocation measured at or
/// above it and the allocation's target below it on `axis`.
///
/// That is margins, padding, and border: the deflation the
/// measured-allocation overlay in `runtime_common` applies for every
/// intermediate ancestor (WP-21-1/C-02).
#[must_use]
pub(super) fn measured_deflation_px(
    info: &AncestorInfo,
    axis: RuntimeAxis,
    percent_base_width: f32,
) -> f32 {
    let mut total = 0.0_f32;
    for edge in info.padding_border_edges(axis) {
        total += measured_edge_px(edge, percent_base_width);
    }
    let (start, end) = match axis {
        RuntimeAxis::Width => (info.margin.left, info.margin.right),
        RuntimeAxis::Height => (info.margin.top, info.margin.bottom),
    };
    total += measured_edge_px(start, percent_base_width);
    total += measured_edge_px(end, percent_base_width);
    total
}

/// Deflates `base` by a resolved edge total. An unresolvable total (for example a
/// percentage edge against an unknown maximum) makes the whole interval unknown,
/// per the plan's conservative rule.
fn deflate_by(base: AxisInterval, total: Option<f32>) -> AxisInterval {
    let Some(total) = total else {
        return AxisInterval::UNKNOWN;
    };
    let min = base.min.map(|value| (value - total).max(0.0));
    let floor = min.unwrap_or(0.0);
    normalize_interval(AxisInterval {
        min,
        max: base.max.map(|value| (value - total).max(floor)),
    })
}

/// How one ancestor transforms the interval it received into the
/// interval its children receive.
enum OwnInterval {
    /// The ancestor's own size interval (definite extent), already cut
    /// by its min/max bounds (a pixel extent also capped by the
    /// received maximum).
    Interval(AxisInterval),
    /// The ancestor's extent is `auto` on a pass-through axis: children
    /// receive a loose interval — the received maximum cut by the
    /// ancestor's `max_*`, floored by its own `min_*` bound (the
    /// shrinking-ancestor propagation).
    PropagateReceived,
    /// The ancestor's size cannot be reconstructed on this axis.
    Unknown,
}

/// Resolves the ancestor's own *border-box* size interval from its
/// extent and bounds (WP-25-8/F-10).
///
/// `parent_content` is the interval the parent handed this box before its
/// margins were priced (percentage extents scale it, like Taffy);
/// `border_space` is that interval deflated by the box's margins (the
/// pixel extent is capped by it, and an `auto` extent propagates it).
///
/// `min_bound`/`max_bound` are already converted into the border-box
/// reference frame, and `sizing_adjustment` is the padding/border total a
/// `ContentBox` authored extent must gain to name the same border box
/// (`0.0` for `BorderBox`).
///
/// The caller deflates the result by padding/border again, so a
/// `ContentBox` box hands its authored content size to its children.
#[allow(
    clippy::too_many_arguments,
    reason = "the fold threads the received interval pair, converted bounds, and viewport context explicitly"
)]
fn own_interval(
    info: &AncestorInfo,
    parent_content: AxisInterval,
    border_space: AxisInterval,
    axis: RuntimeAxis,
    min_bound: Option<f32>,
    max_bound: Option<f32>,
    sizing_adjustment: f32,
    viewport: Vec2,
) -> OwnInterval {
    match info.extent(axis) {
        Val::Px(px) if px.is_finite() => {
            // Tight at the pixel extent, cut by min/max, then capped by
            // the space the border box actually received (`enforce`
            // against the incoming bound minus margins). The received
            // *minimum* deliberately does not raise the point: a tight
            // received interval here describes a definite ancestor box
            // (loose for its children in Taffy), not a tight
            // prescription for this box, and raising to it would shrink
            // a smaller explicit extent up to the ancestor's size.
            let point = clamp_point(
                px.max(0.0) + sizing_adjustment,
                min_bound.unwrap_or(0.0),
                max_bound.unwrap_or(f32::INFINITY),
            );
            let point = border_space
                .max
                .map_or(point, |received_max| point.min(received_max));
            OwnInterval::Interval(AxisInterval {
                min: Some(point),
                max: Some(point),
            })
        }
        Val::Vw(_) | Val::Vh(_) | Val::VMin(_) | Val::VMax(_) | Val::Em(_) | Val::Rem(_) => {
            // Viewport/font-relative extents resolve to an absolute
            // logical length against the probe context (WP-28-1/C-L13):
            // tight at that point, clamped by the ancestor's own
            // min/max bounds and capped by the received border space,
            // exactly like the pixel branch above.
            let Some(resolved) =
                resolve_viewport_or_font(info.extent(axis), info.em_size, info.rem_size, viewport)
            else {
                return OwnInterval::Unknown;
            };
            if !resolved.is_finite() {
                return OwnInterval::Unknown;
            }
            let point = clamp_point(
                resolved.max(0.0) + sizing_adjustment,
                min_bound.unwrap_or(0.0),
                max_bound.unwrap_or(f32::INFINITY),
            );
            let point = border_space
                .max
                .map_or(point, |received_max| point.min(received_max));
            OwnInterval::Interval(AxisInterval {
                min: Some(point),
                max: Some(point),
            })
        }
        Val::Percent(percent) if percent.is_finite() && percent >= 0.0 => {
            // A percentage extent scales the parent content interval;
            // without a finite received maximum (a percentage chain up
            // to the root) the viewport size is unknown to this pure
            // function. Margins do not shrink the percentage base
            // (they sit outside the border box), so the pre-margin
            // interval scales here.
            let Some(received_max) = parent_content.max else {
                return OwnInterval::Unknown;
            };
            let factor = percent / 100.0;
            let scaled = AxisInterval {
                min: parent_content
                    .min
                    .map(|min| min.mul_add(factor, sizing_adjustment)),
                max: Some(received_max.mul_add(factor, sizing_adjustment)),
            };
            // No endpoint enforcement into the received interval: the
            // scaled interval already derives from it, and clamping its
            // endpoints into a tight received interval would undo the
            // percentage (a 50% box inside a tight 800px ancestor is
            // 400px, not 800px). The node's own min/max bounds cut it.
            OwnInterval::Interval(apply_bounds(scaled, min_bound, max_bound))
        }
        Val::Auto => {
            if info.display == Display::Block && info.aggregates_along(axis) {
                // A block's height is the sum of its children: no
                // reconstructed maximum for a child on that axis.
                OwnInterval::Unknown
            } else {
                OwnInterval::PropagateReceived
            }
        }
        // Non-finite pixel extents and negative percentages cannot be
        // resolved to logical pixels here; the caller falls back to the
        // measured-parent path for them.
        _ => OwnInterval::Unknown,
    }
}

/// Reconstructs the interval `axis` receives from the ancestor chain
/// `chain` (root first, direct parent last) — see the module docs for
/// the transformation rules and the deliberate breaks. An empty chain
/// (a root target) yields the loose unbounded interval.
#[must_use]
pub(super) fn incoming_interval(
    chain: &[AncestorInfo],
    axis: RuntimeAxis,
    viewport: Vec2,
) -> AxisInterval {
    let mut received = AxisInterval::UNBOUNDED;
    for info in chain {
        if info.display == Display::None {
            return AxisInterval::UNKNOWN;
        }
        if info.overflow(axis) == OverflowAxis::Scroll
            || info.display == Display::Grid
            || info.is_main_axis(axis)
        {
            // The axis breaks here: scroll content, grid tracks, and
            // flex allocations are not reconstructed (Flutter hands
            // flex children an allocation, not the container maximum).
            // The known minimum (`0`) still propagates; consumers fall
            // back to the measured parent when the maximum is `None`.
            return AxisInterval::UNBOUNDED;
        }
        // Price this ancestor before its extent (WP-25-8/F-10): an
        // unresolvable padding/border or margin total makes the whole
        // interval unknown, exactly like the previous deflate step did
        // for padding/border alone (the caller falls back to the
        // measured parent).
        let Some(pb_total) = padding_border_total(info, axis, received, viewport) else {
            return AxisInterval::UNKNOWN;
        };
        let Some(margin_total) = margin_total(info, axis, received, viewport) else {
            return AxisInterval::UNKNOWN;
        };
        let border_space = deflate_by(received, Some(margin_total));
        // `ContentBox` authored sizes name the content box; convert
        // them into the border-box frame the fold works in by adding
        // padding/border (Taffy's `box_sizing_adjustment`).
        let sizing_adjustment = if info.box_sizing == BoxSizing::ContentBox {
            pb_total
        } else {
            0.0
        };
        let min_bound = resolve_bound(info, info.min_bound_val(axis), received, viewport)
            .map(|bound| bound + sizing_adjustment);
        let max_bound = resolve_bound(info, info.max_bound_val(axis), received, viewport)
            .map(|bound| bound + sizing_adjustment);
        let base = match own_interval(
            info,
            received,
            border_space,
            axis,
            min_bound,
            max_bound,
            sizing_adjustment,
            viewport,
        ) {
            OwnInterval::Interval(interval) => interval,
            // An `auto` pass-through ancestor hands its children a loose
            // interval: the border-box space it received (its margins
            // already priced out, cut by its own `max_*`), floored only
            // by its own `min_*` bound. The received minimum is
            // deliberately not propagated — it described a definite
            // ancestor box above this one (loose for its children in
            // Taffy), not a minimum for this box's children; carrying a
            // tight received minimum through would turn the maximum
            // into a tight size one level down.
            OwnInterval::PropagateReceived => AxisInterval {
                min: Some(min_bound.unwrap_or(0.0)),
                max: min_option_max(border_space.max, max_bound),
            },
            OwnInterval::Unknown => return AxisInterval::UNKNOWN,
        };
        received = deflate_by(base, Some(pb_total));
    }
    received
}

#[cfg(test)]
mod tests {
    use super::{AncestorInfo, AxisInterval, incoming_interval};
    use crate::layout::runtime_common::RuntimeAxis;
    use bevy::math::Vec2;
    use bevy::ui::{BoxSizing, Display, FlexDirection, Overflow, OverflowAxis, UiRect, Val};

    const VIEWPORT: Vec2 = Vec2::new(800.0, 600.0);

    fn at(chain: &[AncestorInfo], axis: RuntimeAxis) -> AxisInterval {
        incoming_interval(chain, axis, VIEWPORT)
    }

    fn info() -> AncestorInfo {
        AncestorInfo::default()
    }

    fn px_node(width: f32, height: f32) -> AncestorInfo {
        AncestorInfo {
            width: Val::Px(width),
            height: Val::Px(height),
            ..info()
        }
    }

    fn unbounded() -> AxisInterval {
        AxisInterval {
            min: Some(0.0),
            max: None,
        }
    }

    fn tight(value: f32) -> AxisInterval {
        AxisInterval {
            min: Some(value),
            max: Some(value),
        }
    }

    fn interval(min: Option<f32>, max: Option<f32>) -> AxisInterval {
        AxisInterval { min, max }
    }

    #[test]
    fn empty_chain_is_loose_unbounded() {
        // Start of the walk: `0..∞` (`box.dart` loose constraints).
        assert_eq!(at(&[], RuntimeAxis::Width), unbounded());
    }

    #[test]
    fn pixel_extent_is_tight_and_percent_scales_it() {
        // Flutter `flex.dart:1290`: a finite maximum bounds the fill;
        // a `Percent(50)` ancestor (`shifted_box.dart:1182`) halves it.
        let root = px_node(800.0, 600.0);
        assert_eq!(at(&[root], RuntimeAxis::Width), tight(800.0));
        let half = AncestorInfo {
            width: Val::Percent(50.0),
            ..info()
        };
        assert_eq!(at(&[root, half], RuntimeAxis::Width), tight(400.0));
        let quarter = AncestorInfo {
            width: Val::Percent(50.0),
            ..info()
        };
        assert_eq!(at(&[root, half, quarter], RuntimeAxis::Width), tight(200.0));
    }

    #[test]
    fn percent_chain_to_the_root_is_unknown() {
        // A percentage chain that never meets a finite ancestor resolves
        // against the window, which this pure function cannot see; the
        // caller falls back to the measured parent (definite chain).
        let root = AncestorInfo {
            width: Val::Percent(100.0),
            ..info()
        };
        assert_eq!(at(&[root], RuntimeAxis::Width), AxisInterval::UNKNOWN);
    }

    #[test]
    fn auto_cross_axis_propagates_the_received_interval() {
        // The shrinking-ancestor case (`flex.dart:1290`): a marked
        // column with a definite width, then an auto-width column
        // (cross axis), then the target — the width maximum survives
        // both auto ancestors instead of collapsing to their content.
        let root = AncestorInfo {
            flex_direction: FlexDirection::Column,
            is_flex_container: true,
            ..px_node(800.0, 600.0)
        };
        let auto_column = AncestorInfo {
            flex_direction: FlexDirection::Column,
            is_flex_container: true,
            ..info()
        };
        // The definite 800 maximum propagates loose through the auto
        // cross ancestor (its own `min_*` bound is the only floor).
        assert_eq!(
            at(&[root, auto_column], RuntimeAxis::Width),
            interval(Some(0.0), Some(800.0))
        );
        // The same chain on the marked column main axis (height) breaks
        // at the root: flex allocation is not reconstructed.
        assert_eq!(at(&[root, auto_column], RuntimeAxis::Height), unbounded());
    }

    #[test]
    fn unmarked_pass_through_auto_propagates_received() {
        // An auto `Container`-style pass-through box (no flex marker)
        // forwards its parent's interval deflated, so a fractional or
        // fill target inside it sees the definite maximum above it.
        let root = AncestorInfo {
            flex_direction: FlexDirection::Column,
            is_flex_container: true,
            ..px_node(800.0, 600.0)
        };
        let card = info(); // auto/auto, Row direction, unmarked
        assert_eq!(
            at(&[root, card], RuntimeAxis::Width),
            interval(Some(0.0), Some(800.0))
        );
    }

    #[test]
    fn min_and_max_bounds_cut_the_extent() {
        // `enforce` (`box.dart` › `BoxConstraints.enforce`): a tight
        // 1000 under a 600 maximum clamps to 600; a tight 100 raised by
        // a 150 minimum becomes 150.
        let capped = AncestorInfo {
            max_width: Val::Px(600.0),
            ..px_node(1000.0, 100.0)
        };
        assert_eq!(at(&[capped], RuntimeAxis::Width), tight(600.0));
        let floored = AncestorInfo {
            min_width: Val::Px(150.0),
            ..px_node(100.0, 100.0)
        };
        assert_eq!(at(&[floored], RuntimeAxis::Width), tight(150.0));
    }

    #[test]
    fn received_interval_enforces_a_larger_tight_extent() {
        // A 800px box inside a 400px parent enforces to 400
        // (`rendering/proxy_box.dart`: the child is laid out with the
        // additional constraints enforced into the incoming ones).
        let root = px_node(400.0, 400.0);
        let big = px_node(800.0, 800.0);
        assert_eq!(at(&[root, big], RuntimeAxis::Width), tight(400.0));
    }

    #[test]
    fn bounds_on_an_auto_cross_ancestor_shape_the_interval() {
        let root = px_node(800.0, 600.0);
        // `minWidth: 25%` of the received 800 on an auto-width column
        // (cross axis) raises the minimum the child receives.
        let floored = AncestorInfo {
            flex_direction: FlexDirection::Column,
            is_flex_container: true,
            min_width: Val::Percent(25.0),
            ..info()
        };
        assert_eq!(
            at(&[root, floored], RuntimeAxis::Width),
            interval(Some(200.0), Some(800.0))
        );
        // `maxWidth: 300` caps the propagated maximum.
        let capped = AncestorInfo {
            flex_direction: FlexDirection::Column,
            is_flex_container: true,
            max_width: Val::Px(300.0),
            ..info()
        };
        assert_eq!(
            at(&[root, capped], RuntimeAxis::Width),
            interval(Some(0.0), Some(300.0))
        );
    }

    #[test]
    fn pixel_padding_and_border_deflate_the_interval() {
        let padded = AncestorInfo {
            padding: UiRect::px(10.0, 10.0, 0.0, 0.0),
            border: UiRect::px(5.0, 5.0, 0.0, 0.0),
            ..px_node(800.0, 600.0)
        };
        assert_eq!(at(&[padded], RuntimeAxis::Width), tight(770.0));
        // A loose interval deflates without dropping below its minimum.
        let root = px_node(800.0, 600.0);
        let capped = AncestorInfo {
            flex_direction: FlexDirection::Column,
            is_flex_container: true,
            max_width: Val::Px(600.0),
            padding: UiRect::px(10.0, 10.0, 0.0, 0.0),
            ..info()
        };
        assert_eq!(
            at(&[root, capped], RuntimeAxis::Width),
            interval(Some(0.0), Some(580.0))
        );
    }

    #[test]
    fn percent_padding_resolves_against_a_finite_received_maximum() {
        // 10% padding on each side of an 800px box inside a 1000px root:
        // the percentage base is the finite received maximum (1000).
        let root = px_node(1000.0, 600.0);
        let padded = AncestorInfo {
            padding: UiRect {
                left: Val::Percent(10.0),
                right: Val::Percent(10.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
            },
            ..px_node(800.0, 600.0)
        };
        assert_eq!(at(&[root, padded], RuntimeAxis::Width), tight(600.0));
    }

    #[test]
    fn percent_padding_against_an_unknown_maximum_is_unknown() {
        // At the root the received maximum is the window size, which
        // the pure function cannot see: the interval stays unknown and
        // the caller falls back to the measured parent.
        let padded = AncestorInfo {
            padding: UiRect {
                left: Val::Percent(10.0),
                right: Val::Percent(10.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
            },
            ..px_node(800.0, 600.0)
        };
        assert_eq!(at(&[padded], RuntimeAxis::Width), AxisInterval::UNKNOWN);
    }

    #[test]
    fn scroll_grid_and_display_none_break_the_axis() {
        // Inside a scrolling ancestor the axis is unbounded
        // (`flex.dart` › `canFlex` false for infinite maxima).
        let scrolling = AncestorInfo {
            overflow: Overflow {
                x: OverflowAxis::Scroll,
                y: OverflowAxis::Visible,
            },
            ..px_node(800.0, 600.0)
        };
        assert_eq!(at(&[scrolling], RuntimeAxis::Width), unbounded());
        // Grid track allocation is likewise not reconstructed.
        let grid = AncestorInfo {
            display: Display::Grid,
            ..px_node(800.0, 600.0)
        };
        assert_eq!(at(&[grid], RuntimeAxis::Width), unbounded());
        assert_eq!(at(&[grid], RuntimeAxis::Height), unbounded());
        // A `Display::None` ancestor removes the subtree from layout.
        let hidden = AncestorInfo {
            display: Display::None,
            ..px_node(800.0, 600.0)
        };
        assert_eq!(at(&[hidden], RuntimeAxis::Width), AxisInterval::UNKNOWN);
    }

    #[test]
    fn aggregating_block_auto_height_is_unknown() {
        // A block sums its children vertically: a child's height maximum
        // cannot be reconstructed from an auto block height.
        let block = AncestorInfo {
            display: Display::Block,
            ..info()
        };
        assert_eq!(at(&[block], RuntimeAxis::Height), AxisInterval::UNKNOWN);
        // The block width axis propagates the received maximum loose.
        let root = px_node(800.0, 600.0);
        assert_eq!(
            at(&[root, block], RuntimeAxis::Width),
            interval(Some(0.0), Some(800.0))
        );
    }

    #[test]
    fn viewport_relative_extents_are_priced_against_the_probe_viewport() {
        // WP-28-1/C-L13: `Vw`/`Vh` resolve against the logical viewport
        // (`Val::resolve` in `bevy_ui` geometry) instead of leaving the
        // interval unknown: 50vw/50vh of 800x600 is a tight 400x300.
        let viewport = AncestorInfo {
            width: Val::Vw(50.0),
            height: Val::Vh(50.0),
            ..info()
        };
        assert_eq!(at(&[viewport], RuntimeAxis::Width), tight(400.0));
        assert_eq!(at(&[viewport], RuntimeAxis::Height), tight(300.0));

        // Without a known viewport (zero target, headless without a
        // window) the fold falls back to the measured-parent path.
        assert_eq!(
            incoming_interval(&[viewport], RuntimeAxis::Width, Vec2::ZERO),
            AxisInterval::UNKNOWN
        );
        assert_eq!(
            incoming_interval(&[viewport], RuntimeAxis::Height, Vec2::ZERO),
            AxisInterval::UNKNOWN
        );
    }

    #[test]
    fn viewport_min_max_and_font_units_price_like_bevy_layout() {
        // VMin/VMax scale the shorter/longer viewport dimension (600/800
        // here): 50vmin = 300, 25vmax = 200. Em/Rem multiply the
        // ancestor's own logical EmSize/RemSize (8 and 12 here): 10em =
        // 80, 5rem = 60.
        let min_max = AncestorInfo {
            width: Val::VMin(50.0),
            height: Val::VMax(25.0),
            ..info()
        };
        assert_eq!(at(&[min_max], RuntimeAxis::Width), tight(300.0));
        assert_eq!(at(&[min_max], RuntimeAxis::Height), tight(200.0));

        let font = AncestorInfo {
            width: Val::Em(10.0),
            height: Val::Rem(5.0),
            em_size: 8.0,
            rem_size: 12.0,
            ..info()
        };
        assert_eq!(at(&[font], RuntimeAxis::Width), tight(80.0));
        assert_eq!(at(&[font], RuntimeAxis::Height), tight(60.0));

        // A zero font base keeps the axis unresolved rather than
        // pricing every font length to zero.
        let no_font = AncestorInfo {
            width: Val::Em(10.0),
            em_size: 0.0,
            ..info()
        };
        assert_eq!(at(&[no_font], RuntimeAxis::Width), AxisInterval::UNKNOWN);
    }

    #[test]
    fn viewport_and_font_bounds_padding_and_margins_cut_the_interval() {
        // Bounds in viewport/font units resolve through the context:
        // maxWidth 25vw = 200 caps a 1000px child, minWidth 10em (8px
        // em) jumps a 50px child to 80px.
        let capped = AncestorInfo {
            max_width: Val::Vw(25.0),
            ..px_node(1000.0, 100.0)
        };
        assert_eq!(at(&[capped], RuntimeAxis::Width), tight(200.0));
        let floored = AncestorInfo {
            min_width: Val::Em(10.0),
            em_size: 8.0,
            ..px_node(50.0, 100.0)
        };
        assert_eq!(at(&[floored], RuntimeAxis::Width), tight(80.0));

        // 10vw padding/border on each side of an 800px box: 80 + 80
        // deflates the content interval to 640. A 0.5rem margin (12px
        // rem: 6px) on each side deflates the border space by 12px.
        let padded = AncestorInfo {
            padding: UiRect {
                left: Val::Vw(10.0),
                right: Val::Vw(10.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
            },
            ..px_node(800.0, 600.0)
        };
        assert_eq!(at(&[padded], RuntimeAxis::Width), tight(640.0));

        let root = px_node(800.0, 600.0);
        let margined = AncestorInfo {
            margin: UiRect {
                left: Val::Rem(0.5),
                right: Val::Rem(0.5),
                top: Val::Em(1.0),
                bottom: Val::Em(1.0),
            },
            rem_size: 12.0,
            em_size: 8.0,
            ..info()
        };
        assert_eq!(
            at(&[root, margined], RuntimeAxis::Width),
            interval(Some(0.0), Some(788.0))
        );
        assert_eq!(
            at(&[root, margined], RuntimeAxis::Height),
            interval(Some(0.0), Some(584.0))
        );

        // A viewport/font extent over a definite parent is capped by the
        // parent's maximum like a pixel extent.
        let root = px_node(100.0, 100.0);
        let viewport_child = AncestorInfo {
            width: Val::Vw(50.0),
            ..info()
        };
        assert_eq!(
            at(&[root, viewport_child], RuntimeAxis::Width),
            tight(100.0)
        );
    }

    #[test]
    fn percent_minimum_raises_a_scaled_extent() {
        // `Percent(50)` of 800 is 400, raised by a 500px minimum to a
        // tight 500 (`tighten`/`enforce` interaction in `box.dart`).
        let root = px_node(800.0, 600.0);
        let half = AncestorInfo {
            width: Val::Percent(50.0),
            min_width: Val::Px(500.0),
            ..info()
        };
        assert_eq!(at(&[root, half], RuntimeAxis::Width), tight(500.0));
    }

    #[test]
    fn content_box_pixel_extent_hands_content_size_to_children() {
        // WP-25-8/F-10: a `ContentBox` 800px width names the content
        // box, so children receive a tight 800 (Taffy adds
        // padding/border to reach the 830 border box, the fold
        // deflates it back off) — where the same node as `BorderBox`
        // hands them 770.
        let padded = |box_sizing| AncestorInfo {
            padding: UiRect::px(10.0, 10.0, 10.0, 10.0),
            border: UiRect::px(5.0, 5.0, 5.0, 5.0),
            box_sizing,
            ..px_node(800.0, 600.0)
        };
        assert_eq!(
            at(&[padded(BoxSizing::ContentBox)], RuntimeAxis::Width),
            tight(800.0)
        );
        assert_eq!(
            at(&[padded(BoxSizing::ContentBox)], RuntimeAxis::Height),
            tight(600.0)
        );
        assert_eq!(
            at(&[padded(BoxSizing::BorderBox)], RuntimeAxis::Width),
            tight(770.0)
        );
    }

    #[test]
    fn content_box_percent_and_bounds_price_in_the_content_frame() {
        // WP-25-8/F-10: `Percent(50)` of an 800 content box is a 400
        // content size under `ContentBox` (370 under `BorderBox`
        // after the 30px padding/border deflate), and authored
        // bounds convert the same way: a content-box `max_width: 300`
        // caps the propagated content maximum at 300, a content-box
        // `min_width: 150` floors it at 150.
        let root = px_node(800.0, 600.0);
        let half = |box_sizing| AncestorInfo {
            width: Val::Percent(50.0),
            padding: UiRect::px(10.0, 10.0, 0.0, 0.0),
            border: UiRect::px(5.0, 5.0, 0.0, 0.0),
            box_sizing,
            ..info()
        };
        assert_eq!(
            at(&[root, half(BoxSizing::ContentBox)], RuntimeAxis::Width),
            tight(400.0)
        );
        assert_eq!(
            at(&[root, half(BoxSizing::BorderBox)], RuntimeAxis::Width),
            tight(370.0)
        );
        let capped = AncestorInfo {
            max_width: Val::Px(300.0),
            padding: UiRect::px(10.0, 10.0, 0.0, 0.0),
            box_sizing: BoxSizing::ContentBox,
            ..info()
        };
        assert_eq!(
            at(&[root, capped], RuntimeAxis::Width),
            interval(Some(0.0), Some(300.0))
        );
        let floored = AncestorInfo {
            min_width: Val::Px(150.0),
            padding: UiRect::px(10.0, 10.0, 0.0, 0.0),
            box_sizing: BoxSizing::ContentBox,
            ..info()
        };
        assert_eq!(
            at(&[root, floored], RuntimeAxis::Width),
            interval(Some(150.0), Some(780.0))
        );
    }

    #[test]
    fn margins_price_the_border_space_in_the_pure_fold() {
        // WP-25-8/F-10: an intermediate ancestor's margins shrink the
        // interval its children receive — an `auto` ancestor
        // propagates 800 − 40, and an over-wide pixel ancestor is
        // capped at the margin-deflated space (the measured overlay
        // priced this already; the pure fold now agrees). The root's
        // own margins price nothing: they sit outside its border box
        // in the (unbounded) space above it.
        let root = px_node(800.0, 600.0);
        let auto_margined = AncestorInfo {
            margin: UiRect::px(30.0, 10.0, 0.0, 0.0),
            ..info()
        };
        assert_eq!(
            at(&[root, auto_margined], RuntimeAxis::Width),
            interval(Some(0.0), Some(760.0))
        );
        let wide_margined = AncestorInfo {
            margin: UiRect::px(30.0, 10.0, 0.0, 0.0),
            ..px_node(1000.0, 600.0)
        };
        assert_eq!(at(&[root, wide_margined], RuntimeAxis::Width), tight(760.0));
        let margined_root = AncestorInfo {
            margin: UiRect::px(30.0, 10.0, 0.0, 0.0),
            ..px_node(800.0, 600.0)
        };
        assert_eq!(at(&[margined_root], RuntimeAxis::Width), tight(800.0));
    }

    #[test]
    fn margins_and_content_box_compose_at_the_cap() {
        // WP-25-8/F-10: root content 1000, intermediate margins total
        // 20 and a `ContentBox` 1000px extent with 30px
        // padding/border: the border space is 980, the authored
        // border point 1030 caps there, and the children receive
        // 980 − 30 = 950 content.
        let root = px_node(1000.0, 600.0);
        let node = AncestorInfo {
            margin: UiRect::px(10.0, 10.0, 0.0, 0.0),
            padding: UiRect::px(10.0, 10.0, 0.0, 0.0),
            border: UiRect::px(5.0, 5.0, 0.0, 0.0),
            box_sizing: BoxSizing::ContentBox,
            ..px_node(1000.0, 600.0)
        };
        assert_eq!(at(&[root, node], RuntimeAxis::Width), tight(950.0));
    }

    #[test]
    fn signed_percent_and_auto_margins_price_like_the_measured_helpers() {
        // WP-25-8/F-10: negative pixel margins grow the space
        // (Flutter `deflate` with a negative inset sum), a percentage
        // width margin resolves against the received 800 maximum
        // (10% = 80 on the left only), and `auto` margins price as
        // zero like `margin_value_px`.
        let root = px_node(800.0, 600.0);
        let negative = AncestorInfo {
            margin: UiRect {
                left: Val::Px(-20.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
            },
            ..info()
        };
        assert_eq!(
            at(&[root, negative], RuntimeAxis::Width),
            interval(Some(0.0), Some(820.0))
        );
        let percent = AncestorInfo {
            margin: UiRect {
                left: Val::Percent(10.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
            },
            ..info()
        };
        assert_eq!(
            at(&[root, percent], RuntimeAxis::Width),
            interval(Some(0.0), Some(720.0))
        );
        let auto = AncestorInfo {
            margin: UiRect {
                left: Val::Auto,
                right: Val::Auto,
                top: Val::Auto,
                bottom: Val::Auto,
            },
            ..info()
        };
        assert_eq!(
            at(&[root, auto], RuntimeAxis::Width),
            interval(Some(0.0), Some(800.0))
        );
    }

    #[test]
    fn percent_margins_without_a_width_base_are_unknown() {
        // WP-25-8/F-10: Bevy resolves margin percentages against the
        // parent *width* on both axes; the single-axis fold has no
        // width base while folding height, and at the root the width
        // maximum is the unseen window size — both stay unknown and
        // the caller falls back to the measured parent.
        let root = px_node(800.0, 600.0);
        let height_percent = AncestorInfo {
            margin: UiRect {
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Percent(10.0),
                bottom: Val::Px(0.0),
            },
            ..info()
        };
        assert_eq!(
            at(&[root, height_percent], RuntimeAxis::Height),
            AxisInterval::UNKNOWN
        );
        let root_percent = AncestorInfo {
            margin: UiRect {
                left: Val::Percent(10.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
            },
            ..px_node(800.0, 600.0)
        };
        assert_eq!(
            at(&[root_percent], RuntimeAxis::Width),
            AxisInterval::UNKNOWN
        );
    }
}

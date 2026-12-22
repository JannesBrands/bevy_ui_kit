//! `ensureVisible`: scroll a descendant into view (Flutter
//! `ScrollPosition.ensureVisible`, `widgets/scroll_position.dart:816-882`;
//! found-scroll-sliver WP-7/F-06, WP-6/SCROLL-10+11, scroll-side only).
//!
//! Hosts (and the a11y bridge below) insert an [`EnsureVisible`]
//! request component on the descendant that should become visible;
//! [`ensure_visible_system`] resolves its geometry against **every**
//! scroll-root ancestor, innermost first, and animates each root
//! there (Flutter `Scrollable.ensureVisible` walks the same chain,
//! `widgets/scrollable.dart:491-533`). The legacy constructors keep
//! the historical `100 ms` `EaseInOut` timing; [`EnsureVisible::flutter_default`]
//! carries Flutter's own defaults (`0` duration, `Curves.ease`,
//! explicit alignment `0.0`). Requests snap instantly under reduced
//! motion via the normal animation advance. The request component
//! is removed once applied (kept only while geometry is not yet
//! measurable).
//!
//! Geometry is computed in content (logical-pixel) space: the
//! physical global-translation delta between target and root is
//! scaled by the root node's inverse scale factor before it meets
//! logical offsets and sizes (SCROLL-11; at DPR `2` an unscaled
//! delta would overshoot by the device pixel ratio). For ancestor
//! roots beyond the innermost, the rect propagated outward is the
//! intersection of the revealed rect with each inner viewport
//! (Flutter's `targetRenderObject` intersection,
//! `widgets/scroll_position.dart:832-837`), expressed in the next
//! root's content space via that root's placement inside it — so
//! all roots can animate simultaneously to their final offsets
//! instead of chasing painted positions frame by frame.
//!
//! The a11y dispatch (`ActionRequest::ScrollIntoView` →
//! [`SemanticsScrollIntoView`] events) lives in `crate::a11y`; the
//! bridge here is scroll-side: a global observer (registered by
//! `UiFoundationPlugin`, see [`semantics_scroll_into_view_observer`])
//! translates the event — hint included — into an [`EnsureVisible`]
//! request on the target when it lives inside a scroll root. The
//! plan's `ActionRequest::ScrollTo` mapping step has no carrier: the
//! pinned AccessKit `0.24` (workspace `Cargo.toml`; `0.24.1` in the
//! lockfile) has no `ScrollTo` action variant — its `Action` enum
//! offers `ScrollIntoView` (mapped via the bridge above),
//! `ScrollToPoint`, `SetScrollOffset`, and
//! `ScrollDown`/`ScrollUp`/`ScrollLeft`/`ScrollRight`, which are
//! mapped in `crate::a11y` onto `ScrollTo` jump/animate requests
//! against the target's nearest scroll root. Verified against the
//! vendored `accesskit` 0.24.1 source (0.25.2 has the same variant
//! set).

use super::config::AxisDirection;
use super::constants::MAX_HIERARCHY_DEPTH;
use super::constants::SCROLL_PROGRAMMATIC_PAGE_DURATION_SECS;
use super::physics::ScrollAxis;
use super::state::ScrollViewState;
use crate::a11y::SemanticsScrollIntoView;
use crate::motion::EasingCurve;
use accesskit::Action;
use accesskit::Node as AccessKitNode;
use accesskit::Role;
use accesskit::ScrollHint;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::change_detection::Ref;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::ComputedNode;
use bevy::ui::UiGlobalTransform;

/// How an [`EnsureVisible`] request becomes a target offset.
///
/// Flutter's `ScrollPositionAlignmentPolicy`
/// (`widgets/scroll_position.dart:778-870`), plus this crate's
/// historical per-axis minimal scroll as [`Self::Minimal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum EnsureVisibleAlignmentPolicy {
    /// Scroll only as much as needed to reveal the rect: the
    /// offset stays put while the rect is inside the viewport and
    /// moves just enough to expose the hidden edge otherwise.
    /// This is the crate's historical `None`-alignment behaviour
    /// (and what a missing AccessKit hint requested before WP-6).
    #[default]
    Minimal,
    /// Place the rect at the alignment fraction
    /// (`0.0` = start edge, `0.5` = centered, `1.0` = end edge),
    /// exactly like Flutter's `explicit` policy. An axis whose
    /// alignment is `None` scrolls minimally on that axis, which
    /// keeps mixed hint requests (one hinted axis, one free)
    /// behaving as before.
    Explicit,
    /// Flutter's `keepVisibleAtStart`: scroll back only when the
    /// rect starts before the viewport; never scroll forward for
    /// a rect that is ahead. On a reversed axis ([`AxisDirection::Up`]/
    /// [`AxisDirection::Left`]) the policy flips to
    /// [`Self::KeepVisibleAtEnd`], mirroring
    /// `_applyAxisDirectionToAlignmentPolicy`
    /// (`widgets/scroll_position.dart:789-800`).
    KeepVisibleAtStart,
    /// Flutter's `keepVisibleAtEnd`: scroll forward only when the
    /// rect ends past the viewport; never scroll back for a rect
    /// that is behind. Flips to [`Self::KeepVisibleAtStart`] on a
    /// reversed axis (see [`Self::KeepVisibleAtStart`]).
    KeepVisibleAtEnd,
}

impl EnsureVisibleAlignmentPolicy {
    /// The reversed-axis flip of `_maybeFlipAlignment`
    /// (`widgets/scroll_position.dart:778-787`): the keep-visible
    /// policies swap start/end, explicit and minimal stay put.
    #[must_use]
    const fn flipped_for_reversed_axis(self, reversed: bool) -> Self {
        if !reversed {
            return self;
        }
        match self {
            Self::KeepVisibleAtStart => Self::KeepVisibleAtEnd,
            Self::KeepVisibleAtEnd => Self::KeepVisibleAtStart,
            Self::Minimal | Self::Explicit => self,
        }
    }
}

/// The sub-rect of the target to reveal, as size fractions.
///
/// Flutter's optional `targetRenderObject` intersection
/// (`widgets/scroll_position.dart:831-837`), reduced to fractions
/// because a Bevy node has no separate descendant rect to
/// intersect with.
///
/// `origin` is measured from the start (leading) edge in pixels
/// space — the top/left for ordinary views — and `size` is the
/// fraction of the target spanned from there; both components are
/// sanitized into `0.0..=1.0` (non-finite resolves to `0.0`, an
/// origin past the end clamps the size to `0.0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnsureVisibleTargetRect {
    /// Fraction of the target size where the revealed rect starts,
    /// per axis (`(0.0, 0.0)` = the target's leading corner).
    pub origin: Vec2,
    /// Fraction of the target size the revealed rect spans, per
    /// axis (`(1.0, 1.0)` = the whole target).
    pub size: Vec2,
}

impl EnsureVisibleTargetRect {
    /// Builds a sanitized target rect from raw fractions.
    #[must_use]
    pub const fn new(origin: Vec2, size: Vec2) -> Self {
        let origin = Vec2::new(
            sanitize_target_fraction(origin.x),
            sanitize_target_fraction(origin.y),
        );
        Self {
            origin,
            size: Vec2::new(
                sanitize_target_size(size.x, origin.x),
                sanitize_target_size(size.y, origin.y),
            ),
        }
    }
}

/// One target-rect fraction: non-finite collapses to `0.0`, the
/// rest clamps into `0.0..=1.0`.
const fn sanitize_target_fraction(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// One target-rect size fraction, clamped so `origin + size` stays
/// inside the target.
const fn sanitize_target_size(value: f32, origin: f32) -> f32 {
    let size = sanitize_target_fraction(value);
    let max = 1.0 - origin;
    if size < max { size } else { max }
}

/// Request to scroll the descendant carrying this component into view
/// (Flutter `ensureVisible` alignment policies).
///
/// Per axis, `Some(alignment)` places the target rect at that
/// alignment fraction of the viewport (`0.0` = start edge, `0.5` =
/// centered, `1.0` = end edge, clamped into `0.0..=1.0`; non-finite
/// resolves to `0.0`), while `None` scrolls minimally — the offset
/// only moves when the rect is outside the viewport on that axis.
/// [`Self::alignment_policy`] refines that reading (minimal on
/// every axis, explicit placement, or Flutter's keep-visible
/// policies); [`Self::duration_secs`]/[`Self::curve`] time the
/// move like Flutter's `ensureVisible` parameters, and
/// [`Self::target_rect`] narrows the revealed rect to a fraction
/// of the target.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct EnsureVisible {
    /// Alignment fraction along X (`None` = minimal scroll).
    pub alignment_x: Option<f32>,
    /// Alignment fraction along Y (`None` = minimal scroll).
    pub alignment_y: Option<f32>,
    /// How the alignments become target offsets (WP-6/SCROLL-10).
    pub alignment_policy: EnsureVisibleAlignmentPolicy,
    /// Animation length in seconds (`0.0` or negative jumps
    /// instantly, like Flutter's `Duration.zero` ⇒ `jumpTo`).
    pub duration_secs: f32,
    /// Animation curve for timed moves.
    pub curve: EasingCurve,
    /// Optional sub-rect of the target to reveal, as size
    /// fractions (S-15); `None` reveals the whole target.
    pub target_rect: Option<EnsureVisibleTargetRect>,
}

impl EnsureVisible {
    /// The timing every legacy constructor has always used
    /// (WP-6 keeps it so existing requests do not silently
    /// change speed): `100 ms` `EaseInOut`
    /// ([`SCROLL_PROGRAMMATIC_PAGE_DURATION_SECS`]).
    const LEGACY_DURATION_SECS: f32 = SCROLL_PROGRAMMATIC_PAGE_DURATION_SECS;
    const LEGACY_CURVE: EasingCurve = EasingCurve::EaseInOut;

    /// Requests alignment placement on both axes.
    #[must_use]
    pub const fn new(alignment_x: f32, alignment_y: f32) -> Self {
        Self {
            alignment_x: Some(alignment_x),
            alignment_y: Some(alignment_y),
            alignment_policy: EnsureVisibleAlignmentPolicy::Explicit,
            duration_secs: Self::LEGACY_DURATION_SECS,
            curve: Self::LEGACY_CURVE,
            target_rect: None,
        }
    }

    /// Requests centered placement on both axes.
    #[must_use]
    pub const fn centered() -> Self {
        Self::new(0.5, 0.5)
    }

    /// Requests a minimal scroll on both axes (reveal only).
    #[must_use]
    pub const fn minimal() -> Self {
        Self {
            alignment_x: None,
            alignment_y: None,
            alignment_policy: EnsureVisibleAlignmentPolicy::Minimal,
            duration_secs: Self::LEGACY_DURATION_SECS,
            curve: Self::LEGACY_CURVE,
            target_rect: None,
        }
    }

    /// Requests Flutter's `ensureVisible` defaults: explicit
    /// alignment `0.0` on both axes, zero duration (an instant
    /// jump, `widgets/scroll_position.dart:876-879`), and
    /// `Curves.ease` (`widgets/scroll_position.dart:816-821`).
    /// Intended for system-driven reveals (focus traversal, a11y
    /// `ScrollIntoView`) that must land in the same frame instead
    /// of animating — the legacy constructors deliberately keep
    /// their `100 ms` timing so existing hosts see no change.
    #[must_use]
    pub const fn flutter_default() -> Self {
        Self {
            alignment_x: Some(0.0),
            alignment_y: Some(0.0),
            alignment_policy: EnsureVisibleAlignmentPolicy::Explicit,
            duration_secs: 0.0,
            curve: EasingCurve::Ease,
            target_rect: None,
        }
    }

    /// Requests Flutter's `keepVisibleAtStart` policy (scroll
    /// back only; see [`EnsureVisibleAlignmentPolicy::KeepVisibleAtStart`])
    /// with the legacy timing.
    #[must_use]
    pub const fn keep_visible_at_start() -> Self {
        Self {
            alignment_policy: EnsureVisibleAlignmentPolicy::KeepVisibleAtStart,
            ..Self::minimal()
        }
    }

    /// Requests Flutter's `keepVisibleAtEnd` policy (scroll
    /// forward only; see [`EnsureVisibleAlignmentPolicy::KeepVisibleAtEnd`])
    /// with the legacy timing.
    #[must_use]
    pub const fn keep_visible_at_end() -> Self {
        Self {
            alignment_policy: EnsureVisibleAlignmentPolicy::KeepVisibleAtEnd,
            ..Self::minimal()
        }
    }

    /// Translates an AccessKit [`ScrollHint`] (the a11y
    /// `ScrollIntoView` payload): corners align both axes, edges
    /// align only the hinted axis (minimal scroll on the other), and
    /// a missing hint scrolls minimally on both.
    #[must_use]
    pub const fn from_hint(hint: Option<ScrollHint>) -> Self {
        let (alignment_x, alignment_y) = match hint {
            Some(ScrollHint::TopLeft) => (Some(0.0), Some(0.0)),
            Some(ScrollHint::BottomRight) => (Some(1.0), Some(1.0)),
            Some(ScrollHint::TopEdge) => (None, Some(0.0)),
            Some(ScrollHint::BottomEdge) => (None, Some(1.0)),
            Some(ScrollHint::LeftEdge) => (Some(0.0), None),
            Some(ScrollHint::RightEdge) => (Some(1.0), None),
            None => (None, None),
        };
        Self {
            alignment_x,
            alignment_y,
            alignment_policy: if alignment_x.is_none() && alignment_y.is_none() {
                EnsureVisibleAlignmentPolicy::Minimal
            } else {
                EnsureVisibleAlignmentPolicy::Explicit
            },
            duration_secs: Self::LEGACY_DURATION_SECS,
            curve: Self::LEGACY_CURVE,
            target_rect: None,
        }
    }

    /// Sets the [`EnsureVisibleAlignmentPolicy`] (builder).
    #[must_use]
    pub const fn alignment_policy(
        mut self,
        alignment_policy: EnsureVisibleAlignmentPolicy,
    ) -> Self {
        self.alignment_policy = alignment_policy;
        self
    }

    /// Sets the animation length in seconds (builder). Negative
    /// and non-finite values sanitize to `0.0` — an instant jump,
    /// like Flutter's `ensureVisible(duration: Duration.zero)`.
    #[must_use]
    pub const fn duration_secs(mut self, duration_secs: f32) -> Self {
        self.duration_secs = if duration_secs.is_finite() && duration_secs > 0.0 {
            duration_secs
        } else {
            0.0
        };
        self
    }

    /// Sets the animation curve (builder).
    #[must_use]
    pub const fn curve(mut self, curve: EasingCurve) -> Self {
        self.curve = curve;
        self
    }

    /// Sets the target sub-rect fractions (builder, S-15): only
    /// this fraction of the target — `origin` from its leading
    /// corner, spanning `size` of its extent — is revealed, like
    /// Flutter's `targetRenderObject` intersection.
    #[must_use]
    pub const fn target_rect(mut self, origin: Vec2, size: Vec2) -> Self {
        self.target_rect = Some(EnsureVisibleTargetRect::new(origin, size));
        self
    }
}

/// The a11y bridge, registered once by `UiFoundationPlugin` as a
/// global observer.
///
/// A [`SemanticsScrollIntoView`] event whose target lives inside a
/// scroll root becomes an [`EnsureVisible`] request on the target,
/// hint included. Targets outside every scroll root are ignored.
pub fn semantics_scroll_into_view_observer(
    event: On<SemanticsScrollIntoView>,
    mut commands: Commands,
    parents: Query<&ChildOf>,
    roots: Query<&ScrollViewState>,
) {
    let target = event.entity;
    let mut current = target;
    for _ in 0..MAX_HIERARCHY_DEPTH {
        if roots.contains(current) {
            commands
                .entity(target)
                .insert(EnsureVisible::from_hint(event.hint));
            return;
        }
        match parents.get(current) {
            Ok(child_of) => current = child_of.parent(),
            Err(_) => return,
        }
    }
}

/// Fresh `ScrollView`-role accessibility node for a scroll root
/// (WP-7/F-06): [`sync_scroll_accessibility_system`] keeps its
/// scroll position/extents mirroring the owning state.
pub(super) fn scroll_accessibility_node() -> AccessibilityNode {
    let mut node = AccessKitNode::default();
    node.set_role(Role::ScrollView);
    AccessibilityNode(node)
}

/// Mirrors each scroll root's offset/extents into its
/// [`AccessibilityNode`] scroll properties.
///
/// These are AccessKit's `scroll_x/y/min/max` — the carriers behind
/// Flutter's `scrollPosition`/`scrollExtentMin/Max` semantics
/// (`widgets/scroll_position.dart:757-775`). Only axes the view
/// scrolls along are published; writes happen only on change. The
/// node also advertises the scroll actions the a11y dispatch honours
/// on a root (`SetScrollOffset`/`ScrollToPoint` always, the
/// directional pair per allowed axis) so assistive technology can
/// actually send them here; advertised once, guarded by
/// `supports_action`.
pub fn sync_scroll_accessibility_system(
    mut views: Query<(Ref<ScrollViewState>, &mut AccessibilityNode)>,
) {
    for (state, mut accessibility) in &mut views {
        // The state and the node itself are the only inputs.
        if !state.is_changed() && !accessibility.is_changed() {
            continue;
        }
        // Project onto a copy: a mutable borrow would mark the node as
        // changed even when it already matches.
        let mut projected = accessibility.0.clone();
        let node = &mut projected;
        for action in [Action::SetScrollOffset, Action::ScrollToPoint] {
            if !node.supports_action(action) {
                node.add_action(action);
            }
        }
        if state.axis.allows_vertical() {
            for action in [Action::ScrollDown, Action::ScrollUp] {
                if !node.supports_action(action) {
                    node.add_action(action);
                }
            }
        }
        if state.axis.allows_horizontal() {
            for action in [Action::ScrollRight, Action::ScrollLeft] {
                if !node.supports_action(action) {
                    node.add_action(action);
                }
            }
        }
        let min_offset = state.finite_min_offset();
        let max_offset = state.finite_max_offset();
        if state.axis.allows_horizontal() {
            set_scroll_property(
                node.scroll_x(),
                state.offset.x,
                |value, node| {
                    node.set_scroll_x(value);
                },
                node,
            );
            set_scroll_property(
                node.scroll_x_min(),
                min_offset.x,
                |value, node| {
                    node.set_scroll_x_min(value);
                },
                node,
            );
            set_scroll_property(
                node.scroll_x_max(),
                max_offset.x,
                |value, node| {
                    node.set_scroll_x_max(value);
                },
                node,
            );
        }
        if state.axis.allows_vertical() {
            set_scroll_property(
                node.scroll_y(),
                state.offset.y,
                |value, node| {
                    node.set_scroll_y(value);
                },
                node,
            );
            set_scroll_property(
                node.scroll_y_min(),
                min_offset.y,
                |value, node| {
                    node.set_scroll_y_min(value);
                },
                node,
            );
            set_scroll_property(
                node.scroll_y_max(),
                max_offset.y,
                |value, node| {
                    node.set_scroll_y_max(value);
                },
                node,
            );
        }
        accessibility
            .reborrow()
            .map_unchanged(|accessibility| &mut accessibility.0)
            .set_if_neq(projected);
    }
}

/// Writes one AccessKit scroll property when the published value
/// differs (getter returns `Option<f64>`; unset counts as differing).
fn set_scroll_property(
    current: Option<f64>,
    value: f32,
    write: impl FnOnce(f64, &mut AccessKitNode),
    node: &mut AccessKitNode,
) {
    let value = f64::from(value);
    if current != Some(value) {
        write(value, node);
    }
}

/// Sanitized inverse scale factor of a laid-out node: logical
/// pixels per physical pixel, falling back to `1.0` for a
/// degenerate (non-finite or non-positive) layout result.
fn inverse_scale_or_one(node: &ComputedNode) -> f32 {
    let inverse_scale = node.inverse_scale_factor;
    if inverse_scale.is_finite() && inverse_scale > 0.0 {
        inverse_scale
    } else {
        1.0
    }
}

/// Logical size of a laid-out node (physical size scaled by the
/// node's inverse scale factor, like the virtual-list measurement).
fn logical_size(node: &ComputedNode) -> Vec2 {
    node.size() * inverse_scale_or_one(node)
}

/// Converts a physical-pixel delta between two node centres into
/// logical pixels (SCROLL-11: at DPR `2` the inverse scale is
/// `0.5`, so a `900` physical-px centre distance is a `450`
/// logical-px one — adding the raw delta to logical offsets
/// overshot every reveal by the device pixel ratio).
fn logical_delta(delta: Vec2, inverse_scale: f32) -> Vec2 {
    delta * inverse_scale
}

/// Explicit alignment placement for one axis: the rect start
/// minus `alignment * (viewport - rect_size)`, mirroring
/// `getOffsetToReveal`'s `leadingScrollOffset -
/// extentDifference * alignment` (`rendering/viewport.dart:1229`).
/// The fraction clamps into `0.0..=1.0`; non-finite resolves to
/// `0.0`.
fn explicit_alignment_offset(
    rect_start_content: f32,
    rect_size: f32,
    viewport: f32,
    alignment: f32,
) -> f32 {
    let alignment = if alignment.is_finite() {
        alignment.clamp(0.0, 1.0)
    } else {
        0.0
    };
    f32::mul_add(alignment, -(viewport - rect_size), rect_start_content)
}

/// Minimal scroll for one axis: keep the current offset while the
/// rect fits inside the viewport window, otherwise move just
/// enough to expose the hidden edge.
fn minimal_alignment_offset(
    rect_start_content: f32,
    rect_size: f32,
    viewport: f32,
    current_offset: f32,
) -> f32 {
    if rect_start_content < current_offset {
        rect_start_content
    } else if rect_start_content + rect_size > current_offset + viewport {
        rect_start_content + rect_size - viewport
    } else {
        current_offset
    }
}

/// Desired scroll offset for one axis from the target rect's
/// content-space start under an [`EnsureVisibleAlignmentPolicy`]
/// (Flutter `ensureVisible`, `widgets/scroll_position.dart:839-870`):
/// explicit placement for `Some(alignment)` (minimal fallback on
/// a `None` axis, preserving mixed hints), minimal scroll for
/// [`EnsureVisibleAlignmentPolicy::Minimal`], and the keep-visible
/// one-directional rules — `keepVisibleAtStart` never scrolls
/// forward past the current offset, `keepVisibleAtEnd` never
/// scrolls back — flipped on reversed axes.
fn alignment_offset(
    rect_start_content: f32,
    rect_size: f32,
    viewport: f32,
    alignment: Option<f32>,
    policy: EnsureVisibleAlignmentPolicy,
    current_offset: f32,
    reversed_axis: bool,
) -> f32 {
    match policy.flipped_for_reversed_axis(reversed_axis) {
        EnsureVisibleAlignmentPolicy::Minimal => {
            minimal_alignment_offset(rect_start_content, rect_size, viewport, current_offset)
        }
        EnsureVisibleAlignmentPolicy::Explicit => alignment.map_or_else(
            || minimal_alignment_offset(rect_start_content, rect_size, viewport, current_offset),
            |alignment| {
                explicit_alignment_offset(rect_start_content, rect_size, viewport, alignment)
            },
        ),
        EnsureVisibleAlignmentPolicy::KeepVisibleAtStart => {
            let aligned = explicit_alignment_offset(rect_start_content, rect_size, viewport, 0.0);
            if aligned > current_offset {
                current_offset
            } else {
                aligned
            }
        }
        EnsureVisibleAlignmentPolicy::KeepVisibleAtEnd => {
            let aligned = explicit_alignment_offset(rect_start_content, rect_size, viewport, 1.0);
            if aligned < current_offset {
                current_offset
            } else {
                aligned
            }
        }
    }
}

/// Intersects a rect (given by its start relative to a viewport's
/// leading edge and its size) with that viewport, returning the
/// clipped start and size — the per-root step of the ancestor
/// chain (Flutter's `targetRenderObject` intersection,
/// `widgets/scroll_position.dart:832-837`).
fn intersect_with_viewport(rel_start: f32, rect_size: f32, viewport: f32) -> (f32, f32) {
    let start = rel_start.max(0.0).min(viewport.max(0.0));
    let end = (rel_start + rect_size).min(viewport).max(start);
    (start, (end - start).max(0.0))
}

/// Immutable geometry snapshot of one scroll-root ancestor for the
/// chain walk: everything the content-space propagation needs,
/// copied out before any root is driven so animating an inner
/// root cannot corrupt an outer root's numbers.
#[derive(Clone, Copy)]
struct RootSnapshot {
    /// The root entity (looked up again to apply its offset).
    entity: Entity,
    /// Logical viewport size (`ComputedNode` size × inverse scale).
    size: Vec2,
    /// Physical `UiGlobalTransform` centre.
    translation: Vec2,
    /// Sanitized inverse scale factor (physical → logical).
    inverse_scale: f32,
    /// Current pixels-space offset.
    offset: Vec2,
    /// Axes this root scrolls along.
    axis: ScrollAxis,
    /// Whether the painted `ScrollPosition` mirrors the offset.
    mirrored: bool,
    /// Whether the view's direction is [`AxisDirection::Left`].
    reversed_horizontal: bool,
    /// Whether the view's direction is [`AxisDirection::Up`].
    reversed_vertical: bool,
}

impl RootSnapshot {
    /// Whether both scroll axes are measurable: a positive size
    /// on every axis the root scrolls along. A zero cross-axis
    /// size (a horizontal view with no laid-out height yet) does
    /// not defer the request — the root never moves on that axis
    /// (S-15).
    fn measurable(self) -> bool {
        (!self.axis.allows_horizontal() || self.size.x > 0.0)
            && (!self.axis.allows_vertical() || self.size.y > 0.0)
    }

    /// Content-space (pixels) start of a child rect inside this
    /// root, from the child's physical centre and logical size.
    ///
    /// Geometry is centre-based: both translations are node
    /// centres, so the start is
    /// `offset + viewport/2 + delta − child_size/2` per axis,
    /// where `delta` is the centre distance converted to logical
    /// pixels (SCROLL-11) and, on a paint-mirrored reversed axis,
    /// sign-flipped into pixels space (SCROLL-04/WP-3: global
    /// translations are physical down/right positive, but offsets
    /// live in Flutter pixels space, so moving up the content
    /// increases an `Up` view's pixels). The alignment fraction
    /// stays measured from the start (leading) edge in pixels
    /// terms either way.
    fn rect_start_in_root(self, child_centre: Vec2, child_size: Vec2) -> Vec2 {
        let delta_global = logical_delta(child_centre - self.translation, self.inverse_scale);
        let delta_pixels = Vec2::new(
            if self.mirrored && self.axis.allows_horizontal() {
                -delta_global.x
            } else {
                delta_global.x
            },
            if self.mirrored && self.axis.allows_vertical() {
                -delta_global.y
            } else {
                delta_global.y
            },
        );
        self.offset + self.size * 0.5 + delta_pixels - child_size * 0.5
    }
}

/// Snapshots every root in `chain` (innermost first) before any
/// of them is driven: a `0`-duration inner jump changes painted
/// translations immediately, and the outer roots' numbers must
/// describe post-inner-scroll content positions, not this frame's
/// paint. Returns `None` while any root is unmeasurable (missing
/// transform, or a zero size on a scrolled axis before first
/// layout), deferring the whole request to a later frame.
fn snapshot_roots(
    chain: &[Entity],
    roots: &Query<(
        &mut ScrollViewState,
        &ComputedNode,
        Option<&UiGlobalTransform>,
    )>,
) -> Option<Vec<RootSnapshot>> {
    let mut snapshots = Vec::with_capacity(chain.len());
    for root in chain {
        let (state, node, transform) = roots.get(*root).ok()?;
        let transform = transform?;
        let snapshot = RootSnapshot {
            entity: *root,
            size: logical_size(node),
            translation: transform.translation,
            inverse_scale: inverse_scale_or_one(node),
            offset: state.offset,
            axis: state.axis,
            mirrored: state.paint_mirrored(),
            // Per-axis aware for two-dimensional roots (issue #46);
            // every other view keeps the single-direction reading.
            reversed_horizontal: match state.both_directions {
                Some((horizontal, _)) => horizontal.is_reversed(),
                None => state.axis_direction == AxisDirection::Left,
            },
            reversed_vertical: match state.both_directions {
                Some((_, vertical)) => vertical.is_reversed(),
                None => state.axis_direction == AxisDirection::Up,
            },
        };
        if !snapshot.measurable() {
            return None;
        }
        snapshots.push(snapshot);
    }
    Some(snapshots)
}

/// Drives one snapshotted ancestor chain innermost-first and
/// reports whether every root was applied. `effective_start`/
/// `effective_size` are the revealed rect in the innermost
/// root's content space; each root's landed rect — intersected
/// with its viewport on scrolled axes — is re-expressed in the
/// next root's content space through the inner root's placement
/// inside it, so outer roots land on the rect the inner scroll
/// will actually show (`targetRenderObject` intersection,
/// `widgets/scroll_position.dart:832-837`).
fn drive_root_chain(
    request: &EnsureVisible,
    snapshots: &[RootSnapshot],
    mut effective_start: Vec2,
    mut effective_size: Vec2,
    roots: &mut Query<(
        &mut ScrollViewState,
        &ComputedNode,
        Option<&UiGlobalTransform>,
    )>,
) -> bool {
    let mut pending_rel: Option<Vec2> = None;
    for (index, snapshot) in snapshots.iter().enumerate() {
        if index > 0 {
            let previous = snapshots[index - 1];
            let Some(rel) = pending_rel else {
                return false;
            };
            effective_start =
                snapshot.rect_start_in_root(previous.translation, previous.size) + rel;
        }
        let desired = Vec2::new(
            alignment_offset(
                effective_start.x,
                effective_size.x,
                snapshot.size.x,
                request.alignment_x,
                request.alignment_policy,
                snapshot.offset.x,
                snapshot.reversed_horizontal,
            ),
            alignment_offset(
                effective_start.y,
                effective_size.y,
                snapshot.size.y,
                request.alignment_y,
                request.alignment_policy,
                snapshot.offset.y,
                snapshot.reversed_vertical,
            ),
        );
        let mut target = snapshot.offset;
        if snapshot.axis.allows_horizontal() {
            target.x = desired.x;
        }
        if snapshot.axis.allows_vertical() {
            target.y = desired.y;
        }
        let Ok((mut state, _, _)) = roots.get_mut(snapshot.entity) else {
            return false;
        };
        let target = state.clamped_offset(target);
        if target != state.offset {
            state.animate_to(target, request.duration_secs, request.curve);
        }
        // Where the revealed rect sits relative to this root's
        // viewport once it lands, clipped on scrolled axes;
        // cross axes pass through unclipped.
        let rel = effective_start - target;
        let (clipped_start_x, clipped_size_x) = if snapshot.axis.allows_horizontal() {
            intersect_with_viewport(rel.x, effective_size.x, snapshot.size.x)
        } else {
            (rel.x, effective_size.x)
        };
        let (clipped_start_y, clipped_size_y) = if snapshot.axis.allows_vertical() {
            intersect_with_viewport(rel.y, effective_size.y, snapshot.size.y)
        } else {
            (rel.y, effective_size.y)
        };
        pending_rel = Some(Vec2::new(clipped_start_x, clipped_start_y));
        effective_size = Vec2::new(clipped_size_x, clipped_size_y);
    }
    true
}

/// Applies queued [`EnsureVisible`] requests (see the module docs).
///
/// Every scroll-root ancestor is driven, innermost first
/// (SCROLL-10): the target rect is resolved in the innermost
/// root's content space, each root animates to its alignment
/// target on its own axes, and the revealed rect — intersected
/// with that root's viewport — is re-expressed in the next root's
/// content space through the inner root's placement inside it, so
/// outer roots land on the rect the inner scroll will actually
/// show instead of the pre-animation painted position. Requests
/// whose geometry is not measurable yet (target or any root
/// without a transform, or a zero size on a scrolled axis before
/// first layout) stay queued for a later frame; requests with no
/// scroll-root ancestor are dropped.
pub fn ensure_visible_system(
    mut commands: Commands,
    requests: Query<(
        Entity,
        &EnsureVisible,
        &ComputedNode,
        Option<&UiGlobalTransform>,
    )>,
    parents: Query<&ChildOf>,
    mut roots: Query<(
        &mut ScrollViewState,
        &ComputedNode,
        Option<&UiGlobalTransform>,
    )>,
) {
    for (entity, request, target_node, target_transform) in &requests {
        // The whole scroll-root ancestor chain, innermost first
        // (the target itself included: a request on a root aligns
        // the root's own rect, then still propagates outward).
        let mut chain: Vec<Entity> = Vec::new();
        let mut current = entity;
        for _ in 0..MAX_HIERARCHY_DEPTH {
            if roots.get_mut(current).is_ok() && !chain.contains(&current) {
                chain.push(current);
            }
            match parents.get(current) {
                Ok(child_of) => current = child_of.parent(),
                Err(_) => break,
            }
        }
        if chain.is_empty() {
            commands.entity(entity).remove::<EnsureVisible>();
            continue;
        }
        let Some(target_transform) = target_transform else {
            continue;
        };

        let Some(snapshots) = snapshot_roots(&chain, &roots) else {
            continue;
        };

        // The revealed rect (optionally a sanitized sub-rect of
        // the target, S-15) in the innermost root's content space.
        let target_size = logical_size(target_node);
        let (rect_offset, effective_size) =
            request
                .target_rect
                .map_or((Vec2::ZERO, target_size), |rect| {
                    let rect = EnsureVisibleTargetRect::new(rect.origin, rect.size);
                    (rect.origin * target_size, rect.size * target_size)
                });
        let effective_start = snapshots[0]
            .rect_start_in_root(target_transform.translation, target_size)
            + rect_offset;

        if drive_root_chain(
            request,
            &snapshots,
            effective_start,
            effective_size,
            &mut roots,
        ) {
            commands.entity(entity).remove::<EnsureVisible>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EnsureVisible, EnsureVisibleAlignmentPolicy, EnsureVisibleTargetRect, alignment_offset,
        intersect_with_viewport, logical_delta,
    };
    use crate::motion::EasingCurve;
    use bevy::math::Vec2;

    /// Rect at content `500`, size `50`, viewport `200` — the
    /// geometry the integration tests lay out for real.
    const RECT_START: f32 = 500.0;
    const RECT_SIZE: f32 = 50.0;
    const VIEWPORT: f32 = 200.0;

    fn offset(current: f32, policy: EnsureVisibleAlignmentPolicy, reversed: bool) -> f32 {
        alignment_offset(
            RECT_START,
            RECT_SIZE,
            VIEWPORT,
            Some(0.5),
            policy,
            current,
            reversed,
        )
    }

    #[test]
    fn explicit_and_minimal_policies_match_flutters_formulas() {
        // Explicit alignment 0.5 of the 200px viewport for a 50px
        // rect at 500: 500 - 0.5 * (200 - 50) = 425
        // (`getOffsetToReveal`), from any current offset.
        assert_eq!(
            offset(0.0, EnsureVisibleAlignmentPolicy::Explicit, false),
            425.0
        );
        assert_eq!(
            offset(600.0, EnsureVisibleAlignmentPolicy::Explicit, false),
            425.0
        );
        // Minimal: rect ahead of the window [0, 200] exposes its
        // end edge at 350; already inside the window [450, 650]
        // (rect 500..550) it does not move.
        assert_eq!(
            offset(0.0, EnsureVisibleAlignmentPolicy::Minimal, false),
            350.0
        );
        assert_eq!(
            offset(450.0, EnsureVisibleAlignmentPolicy::Minimal, false),
            450.0
        );
        // A None alignment under Explicit falls back to minimal,
        // keeping mixed AccessKit hints behaving as before.
        assert_eq!(
            alignment_offset(
                RECT_START,
                RECT_SIZE,
                VIEWPORT,
                None,
                EnsureVisibleAlignmentPolicy::Explicit,
                0.0,
                false,
            ),
            350.0
        );
    }

    #[test]
    fn keep_visible_policies_only_scroll_their_direction() {
        // keepVisibleAtStart (`scroll_position.dart:857-869`):
        // the alignment-0 target is 500 — ahead of offset 0 it
        // never scrolls forward; behind offset 600 it scrolls
        // back to the rect start.
        assert_eq!(
            offset(0.0, EnsureVisibleAlignmentPolicy::KeepVisibleAtStart, false),
            0.0
        );
        assert_eq!(
            offset(
                600.0,
                EnsureVisibleAlignmentPolicy::KeepVisibleAtStart,
                false
            ),
            500.0
        );
        // keepVisibleAtEnd (`:844-856`): the alignment-1 target
        // is 350 — ahead of offset 0 it scrolls to show the end
        // edge; behind offset 600 it never scrolls back.
        assert_eq!(
            offset(0.0, EnsureVisibleAlignmentPolicy::KeepVisibleAtEnd, false),
            350.0
        );
        assert_eq!(
            offset(600.0, EnsureVisibleAlignmentPolicy::KeepVisibleAtEnd, false),
            600.0
        );
    }

    #[test]
    fn keep_visible_policies_flip_on_reversed_axes() {
        // `_applyAxisDirectionToAlignmentPolicy`
        // (`scroll_position.dart:789-800`): on Up/Left the
        // keep-visible policies swap, explicit/minimal do not.
        assert_eq!(
            offset(0.0, EnsureVisibleAlignmentPolicy::KeepVisibleAtStart, true),
            350.0
        );
        assert_eq!(
            offset(600.0, EnsureVisibleAlignmentPolicy::KeepVisibleAtEnd, true),
            500.0
        );
        assert_eq!(
            offset(0.0, EnsureVisibleAlignmentPolicy::Explicit, true),
            425.0
        );
    }

    #[test]
    fn physical_deltas_scale_to_logical_pixels() {
        // SCROLL-11 at DPR 2 (inverse scale 0.5): a 900
        // physical-px centre distance is 450 logical px.
        assert_eq!(
            logical_delta(Vec2::new(900.0, -200.0), 0.5),
            Vec2::new(450.0, -100.0)
        );
        // DPR 1 is the identity, so the fix changes nothing there.
        assert_eq!(
            logical_delta(Vec2::new(900.0, -200.0), 1.0),
            Vec2::new(900.0, -200.0)
        );
    }

    #[test]
    fn viewport_intersection_clips_the_revealed_rect() {
        assert_eq!(intersect_with_viewport(10.0, 50.0, 200.0), (10.0, 50.0));
        assert_eq!(intersect_with_viewport(-20.0, 50.0, 200.0), (0.0, 30.0));
        assert_eq!(intersect_with_viewport(180.0, 50.0, 200.0), (180.0, 20.0));
        // Fully outside collapses to a zero-size rect at the edge.
        assert_eq!(intersect_with_viewport(300.0, 50.0, 200.0), (200.0, 0.0));
        assert_eq!(intersect_with_viewport(-80.0, 50.0, 200.0), (0.0, 0.0));
    }

    #[test]
    fn legacy_constructors_keep_their_timing() {
        // WP-6: existing constructors must not silently change
        // speed — 100 ms EaseInOut, explicit (or minimal for a
        // bare hint), no target rect.
        let placed = EnsureVisible::new(0.0, 1.0);
        assert_eq!(placed.duration_secs, 0.1);
        assert_eq!(placed.curve, EasingCurve::EaseInOut);
        assert_eq!(
            placed.alignment_policy,
            EnsureVisibleAlignmentPolicy::Explicit
        );
        assert_eq!(placed.target_rect, None);
        assert_eq!(EnsureVisible::centered().duration_secs, 0.1);
        let bare = EnsureVisible::from_hint(None);
        assert_eq!(bare.duration_secs, 0.1);
        assert_eq!(bare.alignment_policy, EnsureVisibleAlignmentPolicy::Minimal);
    }

    #[test]
    fn flutter_default_carries_flutters_defaults() {
        // `scroll_position.dart:816-821`: alignment 0.0, zero
        // duration, Curves.ease, explicit policy.
        let request = EnsureVisible::flutter_default();
        assert_eq!(request.alignment_x, Some(0.0));
        assert_eq!(request.alignment_y, Some(0.0));
        assert_eq!(
            request.alignment_policy,
            EnsureVisibleAlignmentPolicy::Explicit
        );
        assert_eq!(request.duration_secs, 0.0);
        assert_eq!(request.curve, EasingCurve::Ease);
    }

    #[test]
    fn builders_sanitize_duration_and_target_rect() {
        let request = EnsureVisible::new(0.0, 0.0)
            .duration_secs(-1.0)
            .curve(EasingCurve::Linear)
            .alignment_policy(EnsureVisibleAlignmentPolicy::KeepVisibleAtEnd);
        assert_eq!(request.duration_secs, 0.0);
        assert_eq!(request.curve, EasingCurve::Linear);
        assert_eq!(
            request.alignment_policy,
            EnsureVisibleAlignmentPolicy::KeepVisibleAtEnd
        );
        assert_eq!(
            EnsureVisible::new(0.0, 0.0)
                .duration_secs(0.25)
                .duration_secs,
            0.25
        );

        // Origin clamps into the target (non-finite → 0), size
        // clamps so origin + size stays inside.
        let rect = EnsureVisibleTargetRect::new(Vec2::new(0.5, f32::NAN), Vec2::new(2.0, 0.5));
        assert_eq!(rect.origin, Vec2::new(0.5, 0.0));
        assert_eq!(rect.size, Vec2::new(0.5, 0.5));
        let request = EnsureVisible::new(0.0, 0.0).target_rect(Vec2::new(0.25, 0.0), Vec2::ONE);
        assert_eq!(
            request.target_rect,
            Some(EnsureVisibleTargetRect {
                origin: Vec2::new(0.25, 0.0),
                size: Vec2::new(0.75, 1.0),
            })
        );
    }
}

//! Flutter-style layout primitives built on top of [`crate::core`].
//!
//! Provides the composable containers [`Row`], [`Column`], [`Flex`], [`Stack`],
//! [`IndexedStack`], [`Positioned`], [`Wrap`], [`OverflowBar`], [`Grid`],
//! [`Table`], [`Container`], [`Padding`], [`Center`], [`Align`], [`SizedBox`],
//! [`ConstrainedBox`], [`LimitedBox`], [`FractionallySizedBox`], [`OverflowBox`],
//! [`UnconstrainedBox`], [`SizedOverflowBox`],
//! [`Offstage`], [`Visibility`], [`ExcludeSemantics`], [`Expanded`],
//! [`Flexible`], [`Spacer`], [`ConstraintsTransformBox`],
//! [`AspectRatio`], [`FittedBox`], [`IntrinsicWidth`], [`IntrinsicHeight`],
//! [`Baseline`], [`IgnoreBaseline`], [`Flow`],
//! [`CustomMultiChildLayout`] (delegate-driven multi-child layouts,
//! WP-27-2/C-L21), [`SafeArea`], [`DisplayFeatureSubScreen`]
//! (foldable sub-screen placement, see the `display_feature` module),
//! and the transparent ambient direction
//! scope [`Directionality`] (spawn-time context plus the live
//! [`sync_layout_direction_system`] driven by
//! [`UiDirectionality`](crate::display::UiDirectionality), see its type docs),
//! plus the per-window view roots [`View`]/[`ViewCollection`]/
//! [`ViewAnchor`] (see the `view` module).
//!
//! Flutter's `ListBody` (`widgets/basic.dart:4608`) is
//! deliberately not a widget here (WP-15/F08, WP-27-2/C-L21): its
//! algorithm — children sequentially along one axis at their
//! natural main-axis size, forced to the container's cross-axis
//! extent, the container expanding on the main axis to contain
//! them — is exactly a [`Column`] (vertical, `AxisDirection.down`)
//! or [`Row`] (horizontal) with **no** [`Expanded`]/[`Flexible`]
//! children and shrink-wrapped main axis
//! ([`MainAxisSize::Min`] under a definite parent; under an
//! unbounded scrolling axis `Max` shrink-wraps to the same
//! content extent), the reverse flex directions for the reversed
//! directions (`down`/`right` reversed), and
//! [`CrossAxisAlignment::Stretch`] for the forced cross dimension
//! under a definite cross parent. Inside a scrolling ancestor the
//! unbounded main axis shrink-wraps to the same content extent
//! `ListBody` reports, so the `SingleChildScrollView` + `ListBody`
//! pairing ports as a scroll view around a flex-free `Column`.
//!
//! The only divergence is allocation: flex/`Expanded` is the
//! `Column`'s extra capability, never needed by `ListBody` —
//! hosts that must not grow children simply omit them.
//!
//! Defaults follow the local Flutter sources in
//! `packages/flutter/lib/src/widgets/`: [`Align`] defaults to
//! [`Alignment::Center`], [`Row`]/[`Column`] use
//! [`CrossAxisAlignment::Center`] and [`Stack`] absolutely positions
//! non-[`Positioned`] children.
//!
//! Both flex containers translate
//! `MainAxisSize::Max` into `100%` on the main axis, but a [`Column`] defaults to
//! an `auto` height because Bevy's percentages resolve against the parent's
//! final height: inside an auto-sized parent (a scrolling page, a card, a `Wrap`
//! run) Flutter's `MainAxisSize.max` shrink-wraps, which `auto` reproduces.
//!
//! All containers implement [`crate::Styled`], [`crate::ParentElement`], and
//! [`crate::IntoUiElement`].
//! Leaf primitives ([`Spacer`]) implement [`crate::Styled`] and
//! [`crate::IntoUiElement`] only.
//!
//! [`UiFoundationPlugin`](crate::UiFoundationPlugin) registers
//! [`sync_safe_area_system`] in `Update` and the runtime sizing
//! systems — [`update_overflow_bars_system`],
//! [`update_layout_builders_system`], [`update_orientation_builders_system`],
//! [`update_device_orientation_builders_system`], [`sync_flex_runtime_system`],
//! [`sync_stack_runtime_system`], [`sync_grid_runtime_system`],
//! [`sync_table_runtime_system`], [`sync_table_decorations_system`],
//! [`sync_wrap_runtime_system`],
//! [`sync_sizing_boxes_system`], [`sync_escape_boxes_system`],
//! [`sync_fitted_boxes_system`], [`sync_intrinsic_system`],
//! [`sync_baseline_system`], [`sync_flow_system`],
//! [`sync_custom_multi_child_layout_system`], [`sync_layout_direction_system`],
//! [`sync_custom_alignment_system`], and
//! [`release_container_fill_system`] — in `PostUpdate` /
//! `UiSystems::PostLayout` (WP-13/A-18).
//!
//! Hosts that register systems
//! by hand should use the same schedules: manual `Update`
//! registration still works (the systems are delta-gated, so a double
//! registration beside the plugin is a benign no-op second run), but
//! it measures the previous frame's layout instead of this frame's.
//!
//! [`LayoutBuilder`] generalises the `OverflowBar`/gallery post-layout
//! measurement pattern: a builder closure re-runs when the resolved
//! incoming constraints change under its [`RebuildFilter`] (its rebuilt
//! children lay out in the next pass — see the `layout_builder`
//! module); the reusing constructor keeps child entities (and their
//! focus/scroll/text state) across rebuilds, and [`OrientationBuilder`]
//! / [`DeviceOrientationBuilder`] rebuild only on an orientation flip.
//!
//! In `PostLayout` the runtime systems read this frame's fresh
//! [`ComputedNode`](bevy::ui::ComputedNode) sizes, so
//! `MainAxisSize.max` column fills, flex-child tightening, stack
//! measuring, and the WP-6 proxy/shifted-box sizing settle in the
//! first layout pass after their `PostLayout` write — the one-pass
//! write lag Taffy imposes (there is no solver hook to write back
//! mid-layout, unlike Flutter's `performLayout`,
//! `rendering/flex.dart:1308`).
//!
//! Their incoming maxima/minima are reconstructed from the ancestor
//! styles as constraint *intervals* (WP-2/C03, `runtime_interval`):
//! fills inside shrink-wrapping ancestors see the definite maximum (and
//! minima, for [`LayoutBuilder`]) above those ancestors instead of the
//! ancestors' content sizes.
//!
//! Where reconstruction cannot know better —
//! flex/grid allocation on a breaking axis, viewport-relative extents,
//! a percentage chain to the root — the systems fall back to the
//! measured parent content on a definite chain.
//!
//! # One-pass runtime timing (LAYOUT-05)
//!
//! Taffy owns one layout pass per frame and runs it before
//! `UiSystems::PostLayout`. Every runtime pass therefore reads this
//! frame's [`ComputedNode`](bevy::ui::ComputedNode) and writes [`Node`]
//! styles for the *next* layout pass; there is no solver hook to feed a
//! measured extent back mid-layout the way Flutter's `performLayout`
//! does.
//!
//! This applies to every runtime-owned widget in the table below —
//! flex (`Row`/`Column`/`Flex`) fills and child tightening, `Stack`,
//! `Wrap`, `Grid`, `Table` track/decorations, `OverflowBar`, sizing and
//! escape boxes, `FittedBox`, `IntrinsicWidth`/`IntrinsicHeight`,
//! `Baseline`/`IgnoreBaseline`, `Flow`, `CustomMultiChildLayout`, the
//! `LayoutBuilder`/`OrientationBuilder`/`DeviceOrientationBuilder`
//! rebuilds, and design-crate runtime syncs layered on top (for example
//! list-item baseline refinement, carousel windows, and scroll extents).
//!
//! Constraint reconstruction (`runtime_interval`/`runtime_common`)
//! removes the guesswork where ancestor styles determine the interval,
//! but four cases still fall back to measured parent content or lag a
//! resize by one layout frame:
//!
//! - flex and grid allocation axes (the measured allocation overlay
//!   reads this frame's `ComputedNode`, one pass behind a resize);
//! - viewport-relative (`Vw`/`Vh`/`VMin`/`VMax`) and font-relative
//!   (`Em`/`Rem`) extents when no base is available yet;
//! - percentage chains that never meet a finite ancestor;
//! - percentage padding/margins against an unknown maximum.
//!
//! **First-frame-critical layouts** should spawn explicit pixel (or
//! definite percentage) extents on the runtime-owned axes, or pre-size
//! the containing parent, so the first layout pass already carries the
//! final bounds.
//!
//! Otherwise derived geometry (fills, child bounds,
//! baseline offsets, window extents) settles after one additional layout
//! pass; headless hosts and tests should advance at least two passes
//! before asserting it. Explicit host extents always win over runtime
//! fills and are never overwritten by this lag.
//!
//! # `Node` field ownership (WP-13/A-18)
//!
//! Exactly one writer owns each `Node` field per widget kind; the
//! phases are ordered so a later phase never has to undo an earlier
//! phase's write within the same layout pass:
//!
//! | Phase | Writer | Fields owned |
//! |---|---|---|
//! | Spawn / spec (pre-layout) | `UiStyle` builders; design-crate spec applies (Md3 `apply_bevy_ui_layout_system`, before `UiSystems::Layout`) | `display`, `flex_direction`/`flex_wrap`, `justify_content`, `align_items`/`align_self`, gaps, `padding` basis, `overflow`, position/insets, and explicit (`Px`/`Percent`/viewport) `width`/`height`/`min_*`/`max_*` extents |
//! | `Update` (pre-layout) | scroll syncs (`ScrollPosition`), safe-area fold (`padding` on `SafeAreaNode` entities only), media-query sync, display-feature resolve/apply (`padding` and the reduced-inset `MediaQueryDataComponent` on `DisplayFeatureSubScreenNode` entities only; source size and absolute feature bounds preserved, ADAPT-05), motion steps (except fractional) | `ScrollPosition`; derived safe-area `padding`; sub-screen wrapper `padding` + child media query; animated properties of the motion primitives themselves |
//! | `PostLayout` (post-layout) | [`sync_flex_runtime_system`] (`FlexContainerNode`/`FlexChildKind`) | container main-axis `width`/`height` fill (`Auto`/`100%` spawn values and the recorded `FlexFillNode` pixel fill only, so a settled fill follows resizes), direct-child `flex_shrink` pin, tight/loose flex-child main-axis extent and `max_*`, loose wrapper `flex_basis`/`flex_grow`, plus baseline-row child `margin.top` stamps (recorded in [`FlexBaselineNode`], base-adopting/release-on-disqualify) and [`IgnoreBaselineNode`] item `align_self` pin to `FlexStart` (WP-27-1/C-L20) |
//! | `PostLayout` | [`sync_stack_runtime_system`] (`StackNode`) | stack `width`/`height` on `auto` axes (and the recorded `StackFillNode` pixel fill); passthrough child `width`/`height` fill; `IndexedStack` selection state (`Visibility`, opacity, `Pickable`, a11y-hidden flag, [`FocusExcluded`]) flipped to `StackNode::index` on transitions only |
//! | `PostLayout` | [`sync_sizing_boxes_system`] (`LimitedBoxNode`, `FractionalSizedBoxNode`, `AlignNode`, `ConstrainedBoxNode`, `SizedBoxNode`, `AspectRatioNode`) | `max_width`/`max_height` caps, fractional inner `width`/`height` (unclamped pixel extent on definite axes) plus the recorded outer cap and tight child `min_*`/`max_*`, factored `Align` outer `width`/`height` plus its child `flex_shrink` pin, expand-axis pixel fill/release and fractional (`Custom`) child absolute insets, enforced `min_*`/`max_*` interval on constrained outer/inner/children, enforced tight `min_*`/`max_*` on sized boxes and their children, owned `AspectRatio` extents (Taffy ratio dropped while priced, restored with the recorded pixel extents released to `auto` when doubly unbounded) plus tight child `min_*`/`max_*` |
//! | `PostLayout` | [`sync_escape_boxes_system`] (`OverflowBoxNode`, `SizedOverflowBoxNode`, `UnconstrainedBoxNode`, `ConstraintsTransformBoxNode`, after the sizing pass) | escaped inner node `min_*`/`max_*` pixel interval (authored-or-inherited, incoming, axis-freed/retained, or closure-transformed per widget), `SizedOverflowBox` outer extent rewritten to `constrain(requested)`, and the recorded outer pixel clamp/release for `DeferToChild`/`UnconstrainedBox`/`ConstraintsTransformBox` outer extents (only outside the priced interval) |
//! | `PostLayout` | [`sync_grid_runtime_system`] (`GridNode`) | `grid_template_columns`, `grid_template_rows`, direct-child `height` tighten under a set `main_axis_extent`/explicit ratio (WP-11/C20) |
//! | `PostLayout` | [`sync_table_runtime_system`] (`TableNode`, after the grid pass) | priced pixel `grid_template_columns` for intrinsic/combinator columns only (native flex/percent/pixel tracks retained for plain analytic columns; WP-21-3/C-07, WP-22-6/F-06), direct-child `min_width`/`max_width` stamps on [`TableCellNode`]-marked cells (tight pair for stretch cells, `max_width` cap only for explicitly aligned cells; authored `width` and alignments never written; WP-21-3/C-08, WP-22-6/F-06), plus the paired hidden unbounded max-content (`NoWrap`) and min-content (`WordBoundary`, `min_content` grid) proxy clones the intrinsic pricing measures with runtime layout markers mirrored (WP-28-2/C-L06, F-42) |
//! | `PostLayout` | [`sync_wrap_runtime_system`] (`WrapNode`) | `min_*`/`max_*` bound stamps priced from the reconstructed incoming interval, re-derived every frame and recorded in the marker's `applied_*` fields; `width`/`height` extents are never written, and an explicitly sized axis releases its stamps (WP-11/C30, WP-22-4/F-07) |
//! | `PostLayout` | [`sync_fitted_boxes_system`] (`FittedBoxNode`, after [`sync_sizing_boxes_system`]) | fitted outer `width`/`height` (recorded pixel fill only, both axes `auto` at spawn) plus the outer `align_items`/`justify_content` from the marker, and the child root's `UiTransform` scale/translation (WP-14/F04) |
//! | `PostLayout` | [`sync_intrinsic_system`] (`IntrinsicNode`, after [`sync_fitted_boxes_system`]) | intrinsic outer `width`/`height` (recorded pixel fill only, host-sized axes untouched) and the inner probe's tight `min_*`/`max_*` stamps on the intrinsic axis (plus a stepped/host-sized secondary axis) (WP-27-1/C-L20) |
//! | `PostLayout` | [`sync_baseline_system`] (`BaselineNode`, after [`sync_intrinsic_system`]) | the `Baseline` child's `margin.top` stamp (recorded; host base margin adopted and preserved) |
//! | `PostLayout` | [`sync_flow_system`] (`FlowNode`, after [`sync_baseline_system`]) | flow outer `width`/`height` (recorded pixel fill only, host-sized axes untouched); each child root's delegate `min_*`/`max_*` bounds, origin-pinned `left`/`top` insets, `UiTransform` paint (origin-pivot compensated), local `UiOpacity`, and paint `Visibility` (WP-27-2/C-L21) |
//! | `PostLayout` | [`sync_custom_multi_child_layout_system`] (`CustomMultiChildLayoutNode`, after [`sync_flow_system`]) | custom-layout outer `width`/`height` (recorded pixel fill only, host-sized axes untouched); each child root's delegate `min_*`/`max_*` bounds and `left`/`top` position stamps (child entities preserved, never rebuilt) (WP-27-2/C-L21) |
//! | `PostLayout` | [`update_overflow_bars_system`] (`OverflowBarNode`) | `flex_direction`, `align_items`, `align_self`, `justify_content`, gaps, the overflow `width` fill (`100%`, restored on the return flip), the fallback-path `min_width` pin, child `flex_shrink` pin |
//! | `PostLayout` | [`update_layout_builders_system`], [`update_orientation_builders_system`], [`update_device_orientation_builders_system`], [`release_container_fill_system`] | builder-owned child subtrees (legacy despawn/rebuild; reusing `LayoutBuilder` callbacks keep entities alive); container `width`/`height` release from the spawn-time `100%` fill back to `auto` |
//!
//! Explicit extents always win over runtime fills: the runtime
//! systems only rewrite the spawn values they own (`auto`, `100%`, or
//! a pixel value they wrote themselves), never a host-chosen
//! `Px`/`Percent`.
//!
//! Design-crate spec applies must not write the
//! runtime-owned fields of an entity carrying a runtime marker —
//! the Md3 backend enforces this with a field guard in
//! `apply_bevy_ui_layout_system` (WP-13 step 3; after the Md3
//! spec-to-spawn-preset migration it holds by construction).

use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ui::{
    AlignItems, FlexDirection, InlineDirection, JustifyContent, Node, PositionType, Val,
};

use crate::core::UiStyle;

use crate::numeric::{non_negative_or, usize_to_f32};

/// Converts an aspect ratio into a valid Bevy constraint.
///
/// Non-finite and non-positive ratios disable the constraint.
#[must_use]
const fn sanitize_ratio(ratio: f32) -> Option<f32> {
    if ratio.is_finite() && ratio > 0.0 {
        Some(ratio)
    } else {
        None
    }
}

/// Sanitizes an extent for [`BoxConstraints`], mapping invalid values to `0.0`
/// and positive infinity to [`f32::INFINITY`].
#[must_use]
const fn sanitize_extent(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else if value > 0.0 {
        f32::INFINITY
    } else {
        0.0
    }
}

/// Returns `(min, max)` following Flutter's `BoxConstraints.normalize()`.
///
/// The minimum is clamped to `>= 0.0` and the maximum is raised to at
/// least the minimum (`rendering/box.dart` › `normalize`), so `100.0/90.0`
/// becomes tight `100.0/100.0` instead of lowering the minimum.
#[must_use]
const fn ordered_extents(min: f32, max: f32) -> (f32, f32) {
    let min = sanitize_extent(min);
    let max = sanitize_extent(max);
    if min > max { (min, min) } else { (min, max) }
}

/// Converts a minimum extent into a [`Val`].
///
/// An infinite minimum means "fill the parent", which Bevy expresses as `100%`.
#[must_use]
const fn min_extent_val(value: f32) -> Val {
    if value.is_finite() {
        Val::Px(value.max(0.0))
    } else if value > 0.0 {
        Val::Percent(100.0)
    } else {
        Val::Px(0.0)
    }
}

/// Converts a maximum extent into a [`Val`]; infinite maxima are unbounded.
#[must_use]
const fn max_extent_val(value: f32) -> Val {
    if value.is_finite() {
        Val::Px(value.max(0.0))
    } else {
        Val::Auto
    }
}

/// Creates the shared style for Flutter's [`Flex`] family.
///
/// Flutter's `Flex` defaults to `mainAxisSize: MainAxisSize.max` and
/// `crossAxisAlignment: CrossAxisAlignment.center`. `MainAxisSize.max` only
/// fills the parent when the incoming main-axis constraint is *bounded*; under
/// an unbounded axis (a scrolling page, a `Wrap` run, an auto-height card) it
/// shrink-wraps to its children's extent
/// (`rendering/flex.dart` › `idealMainSize = switch (mainAxisSize) { max when
/// maxMainSize.isFinite => maxMainSize, _ => accumulatedSize }`).
///
/// Bevy cannot probe the incoming constraints when a widget is built, and a
/// percentage resolves against the parent's *final* extent in Taffy - inside an
/// auto-sized parent a `100%` main axis therefore grows to the parent's content
/// height and pushes every following sibling out of the parent (the Wave-8
/// `+8 px` control-bar overflow and the invisible lower half of the primitives
/// catalog). Columns therefore keep an `auto` spawn height (the unbounded
/// fallback) and record `MainAxisSize::Max` in their runtime marker instead:
/// `sync_flex_runtime_system` raises the height to a *definite* parent's
/// content height in pixels, and leaves `auto` parents shrink-wrapping.
/// Call [`Column::main_axis_size`] with [`MainAxisSize::Min`] to opt out, or
/// [`Styled::h_full`] for the static percentage when the parent is known to
/// be definite.
///
/// A row is different: the viewport always bounds the horizontal axis, so the
/// `100%` width is Flutter's `MainAxisSize.max` in every realistic context and
/// keeps a row spanning its parent instead of collapsing onto its children.
/// That `100%` is runtime-owned (WP-4/C04, recorded in
/// `FlexContainerNode::runtime_owns_main_extent`): under a known-unbounded
/// horizontal axis (a scrolling ancestor, or a flex parent's main axis) the
/// runtime system releases it back to `auto` so the row shrink-wraps, and
/// under a definite ancestor it rewrites it to the interval maximum in
/// pixels — the same policy a [`Column`] gets from its `auto` spawn height.
#[must_use]
fn flex_style(direction: FlexDirection) -> UiStyle {
    let (width, height) = match direction {
        FlexDirection::Row | FlexDirection::RowReverse => (Val::Percent(100.0), Val::Auto),
        FlexDirection::Column | FlexDirection::ColumnReverse => (Val::Auto, Val::Auto),
    };
    UiStyle {
        flex_direction: direction,
        align_items: AlignItems::Center,
        width,
        height,
        ..UiStyle::default()
    }
}

/// Forces `auto` axes of a just-spawned child root to `100%` of its parent.
///
/// This mirrors the tight child constraints Flutter hands to single-child
/// render objects (for example `RenderConstrainedBox` in
/// `rendering/proxy_box.dart` › `performLayout`, or the fractional child in
/// `FractionallySizedBox`'s spawn below).
///
/// Only the requested axes and only axes still set to [`Val::Auto`] on a
/// relatively positioned root are rewritten: an explicit child size always
/// wins, and absolute roots keep the insets/sizing their widget chose. No
/// entity is inserted, so the hierarchy stays exactly as spawned.
fn force_auto_fill_after_spawn(
    commands: &mut Commands,
    entity: Entity,
    fill_width: bool,
    fill_height: bool,
) {
    if !fill_width && !fill_height {
        return;
    }
    commands
        .entity(entity)
        .entry::<Node>()
        .and_modify(move |mut node| {
            if node.position_type != PositionType::Relative {
                return;
            }
            if fill_width && node.width == Val::Auto {
                node.width = Val::Percent(100.0);
            }
            if fill_height && node.height == Val::Auto {
                node.height = Val::Percent(100.0);
            }
        });
}

/// Maps a fraction of the parent extent to a percentage [`Val`].
#[must_use]
fn fraction_val(factor: f32) -> Val {
    if factor.is_finite() {
        Val::Percent(factor.max(0.0) * 100.0)
    } else {
        Val::Px(0.0)
    }
}

/// Resolves right-to-left text on a flex style by setting the node's
/// inline direction.
///
/// This matches Flutter's `Flex` resolution of `textDirection`
/// (`rendering/flex.dart` › `_flipMainAxis` / `_flipCrossAxis`).
///
/// Taffy resolves `FlexStart`/`FlexEnd` against `direction`: a horizontal
/// main axis packs from the right in RTL (exactly the geometry the old
/// `RowReverse` swap produced), and a vertical main axis flips its
/// horizontal cross axis — while `Center`/`Stretch`/`SpaceBetween`
/// distributions stay put. [`TextDirection::Ltr`] leaves the style
/// untouched, so an explicit [`Styled::direction`](crate::Styled::direction)
/// still wins. [`VerticalDirection::Up`] has no `Node` equivalent and
/// keeps its flex-reverse resolution below.
fn apply_flex_text_direction(style: &mut UiStyle, text_direction: TextDirection) {
    if text_direction == TextDirection::Rtl {
        style.direction = InlineDirection::Rtl;
    }
}

/// Mirrors a flex style for [`VerticalDirection::Up`], matching Flutter's
/// `Flex.verticalDirection` resolution (`rendering/flex.dart` ›
/// `_flipMainAxis`/`_flipCrossAxis`).
///
/// A vertical main axis reverses its child order (`Column` becomes
/// `ColumnReverse` and back), while a horizontal main axis flips its
/// cross-axis alignment instead. [`VerticalDirection::Down`] leaves the
/// style untouched.
fn apply_flex_vertical_direction(style: &mut UiStyle, vertical_direction: VerticalDirection) {
    if vertical_direction == VerticalDirection::Down {
        return;
    }
    match style.flex_direction {
        FlexDirection::Column => style.flex_direction = FlexDirection::ColumnReverse,
        FlexDirection::ColumnReverse => style.flex_direction = FlexDirection::Column,
        FlexDirection::Row | FlexDirection::RowReverse => {
            style.align_items = mirror_align_items(style.align_items);
        }
    }
}

/// Swaps flex-relative start/end alignment, leaving other values untouched.
const fn mirror_align_items(items: AlignItems) -> AlignItems {
    match items {
        AlignItems::FlexStart => AlignItems::FlexEnd,
        AlignItems::FlexEnd => AlignItems::FlexStart,
        other => other,
    }
}

/// Cross-axis alignment for a [`Stack`]/[`IndexedStack`] child.
///
/// Flutter's `Alignment` is physical, so stacks use Taffy's writing-mode
/// relative `Start`/`End` keywords instead of the flex-relative
/// `FlexStart`/`FlexEnd`, which would flip with a reversed flex direction or
/// `wrap-reverse` that Flutter's `Stack` does not have.
const fn stack_align_items(alignment: Alignment) -> AlignItems {
    // Derived from the continuous factors so a `Custom` alignment snaps
    // to its nearest discrete edge exactly like `Alignment::align_items`.
    let y = alignment.factors().y;
    if y < -0.5 {
        AlignItems::Start
    } else if y > 0.5 {
        AlignItems::End
    } else {
        AlignItems::Center
    }
}

/// Taffy alignment keywords for a resolved stack alignment.
///
/// A continuous [`Alignment::Custom`] maps to `Start`/`Start`: its exact
/// offsets are written by `sync_custom_alignment_system`
/// (`runtime_alignment`), so the keywords must not add a snapped second
/// placement (WP-29-1/C-L22). Every discrete alignment keeps its physical
/// keyword mapping.
pub(super) const fn stack_alignment_styles(alignment: Alignment) -> (JustifyContent, AlignItems) {
    match alignment {
        Alignment::Custom { .. } => (JustifyContent::Start, AlignItems::Start),
        _ => (alignment.justify_content(), stack_align_items(alignment)),
    }
}

/// Emits the shared [`Styled`] and [`IntoUiElement`] impls for a childless leaf widget.
macro_rules! impl_leaf_widget {
    ($ty:ty) => {
        impl Styled for $ty {
            fn style_mut(&mut self) -> &mut UiStyle {
                &mut self.style
            }
        }

        impl IntoUiElement for $ty {
            fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
                self.style.spawn_node_entity(commands, parent)
            }
        }
    };
}

mod align;
mod baseline;
mod box_constraints;
mod constraints;
mod custom_multi_child_layout;
mod directionality;
mod display_feature;
mod escape;
mod fitted;
mod flex;
mod flow;
mod intrinsic;
mod layout_builder;
mod menu_padding;
mod multi_child;
mod orientation_builder;
mod overflow_bar;
mod padding_delta;
mod runtime_alignment;
mod runtime_common;
mod runtime_direction;
mod runtime_escape;
mod runtime_flex;
mod runtime_grid;
mod runtime_interval;
mod runtime_sizing;
mod runtime_stack;
mod runtime_table;
mod runtime_table_proxy;
mod runtime_wrap;
mod safe_area;
mod stack;
mod table;
mod table_decoration;
mod tap_target;
mod view;
mod visibility;
mod wrap;

pub use align::{
    Align, Alignment, AlignmentDirectional, Center, Container, ContainerFill, Padding,
    release_container_fill_system,
};
pub use baseline::{
    Baseline, BaselineNode, FlexBaselineNode, IgnoreBaseline, IgnoreBaselineNode,
    sync_baseline_system, text_layout_first_baseline_px,
};
pub use box_constraints::BoxConstraints;
pub use constraints::{AspectRatio, ConstrainedBox, FractionallySizedBox, LimitedBox, SizedBox};
pub use custom_multi_child_layout::{
    CustomMultiChildLayout, CustomMultiChildLayoutDelegate, CustomMultiChildLayoutNode,
    MultiChildGetSizeFn, MultiChildLayoutContext, MultiChildPerformLayoutFn,
    MultiChildShouldRelayoutFn, sync_custom_multi_child_layout_system,
};
pub use directionality::Directionality;
pub use display_feature::{
    DisplayCornerRadii, DisplayFeature, DisplayFeatureState, DisplayFeatureSubScreen,
    DisplayFeatureSubScreenNode, DisplayFeatureType, DisplayRect,
    apply_display_feature_sub_screens_system, avoid_bounds, cap_anchor_point, closest_sub_screen,
    distance_from_point_to_rect, resolve_display_feature_sub_screens_system, sub_screens_in_bounds,
};
pub use escape::{
    ConstraintsTransformBox, OverflowBox, OverflowBoxFit, SizedOverflowBox, UnconstrainedBox,
};
pub use fitted::{FittedBox, FittedBoxFit, FittedBoxNode, sync_fitted_boxes_system};
pub use flex::{
    Column, CrossAxisAlignment, Expanded, Flex, FlexFit, Flexible, MainAxisAlignment, MainAxisSize,
    OverflowBarAlignment, Row, Spacer, StackFit, TextBaseline, TextDirection, VerticalDirection,
};
pub use flow::{
    Flow, FlowChildPaint, FlowDelegate, FlowGetConstraintsForChildFn, FlowGetSizeFn, FlowNode,
    FlowPaintChildrenFn, FlowPaintingContext, FlowShouldRelayoutFn, FlowShouldRepaintFn,
    sync_flow_system,
};
pub use intrinsic::{
    IntrinsicAxis, IntrinsicHeight, IntrinsicNode, IntrinsicWidth, sync_intrinsic_system,
};
pub use layout_builder::{
    LayoutBuilder, LayoutBuilderCallback, LayoutBuilderContext, LayoutBuilderFn, LayoutBuilderNode,
    LayoutBuilderReuseFn, RebuildFilter, RebuildFilterFn, constraints_from_node,
    orientation_from_constraints, update_layout_builders_system,
};
pub use menu_padding::{MENU_VIEW_PADDING_DP, scaled_menu_padding_dp, scaled_padding_dp};
pub use orientation_builder::{
    DeviceOrientationBuilder, DeviceOrientationBuilderCallback, DeviceOrientationBuilderContext,
    DeviceOrientationBuilderFn, DeviceOrientationBuilderNode, DeviceOrientationBuilderReuseFn,
    OrientationBuilder, OrientationBuilderCallback, OrientationBuilderContext,
    OrientationBuilderFn, OrientationBuilderNode, OrientationBuilderReuseFn,
    update_device_orientation_builders_system, update_orientation_builders_system,
};
pub use overflow_bar::{OverflowBar, OverflowBarNode, update_overflow_bars_system};
pub use padding_delta::{
    PaddingDeltaLayer, PaddingDeltaSource, cleanup_padding_delta_layers, split_padding_addition,
    sync_padding_delta_layer,
};
pub use runtime_alignment::{CustomAlignmentNode, StackOffsetNode, sync_custom_alignment_system};
pub use runtime_common::{PassThroughNode, ProbeContext};
pub use runtime_direction::{
    FlexDirectionNode, OverflowBarDirectionNode, PaddingDirectionNode, PositionedDirectionNode,
    StackAlignmentNode, TableDirectionNode, WrapDirectionNode, sync_layout_direction_system,
};
pub use runtime_escape::{
    BoxConstraintsTransformFn, ConstraintsTransformBoxNode, OverflowBoxNode, SizedOverflowBoxNode,
    UnconstrainedBoxNode, sync_escape_boxes_system,
};
pub use runtime_flex::{FlexChildKind, FlexContainerNode, FlexFillNode, sync_flex_runtime_system};
pub use runtime_grid::{
    GridNode, grid_columns_for_extent, grid_tile_height, sync_grid_runtime_system,
};
pub use runtime_sizing::{
    AlignNode, AspectRatioNode, ConstrainedBoxNode, FractionalSizedBoxNode, LimitedBoxNode,
    SizedBoxAxisExtent, SizedBoxNode, sync_sizing_boxes_system,
};
pub use runtime_stack::{StackChildNode, StackFillNode, StackNode, sync_stack_runtime_system};
pub use runtime_table::{
    TableCellNode, TableNode, compute_table_column_widths, sync_table_runtime_system,
};
pub use runtime_wrap::{WrapNode, sync_wrap_runtime_system};
pub use safe_area::{
    SafeArea, SafeAreaBase, SafeAreaInsets, SafeAreaMinimum, SafeAreaNode, UiRect, ViewInsets,
    ViewPaddingInsets, sync_safe_area_system,
};
pub use stack::{IndexedStack, Positioned, PositionedNode, Stack};
pub use table::{Table, TableCell, TableCellVerticalAlignment, TableColumnWidth, TableRow};
pub use table_decoration::{
    TableBorder, TableBorderSide, TableOverlayNode, TableRowDecoration,
    sync_table_decorations_system,
};
pub use tap_target::{footprint_inset, tap_target_inner_node, tap_target_outer_node};
pub use view::{
    View, ViewAnchor, ViewAnchorNode, ViewCollection, ViewContext, ViewNode, maybe_view_of,
    nearest_window_entity, sync_view_wrappers_system, view_context_of, view_for_spawn_parent,
    view_of, window_for_spawn_parent,
};
pub use visibility::{
    BlockSemantics, ExcludeSemantics, FocusExcluded, Offstage, TickerGate, TickerMode,
    TickerModeNode, Visibility,
};
pub use wrap::{Axis, Grid, Wrap, WrapCrossAlignment};

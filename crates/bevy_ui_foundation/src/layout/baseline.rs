//! Baseline positioning: `Baseline` and `IgnoreBaseline`
//! (WP-27-1/C-L20, split from `intrinsic`).
//!
//! Flutter's `Baseline` (`widgets/basic.dart:3928`;
//! `rendering/shifted_box.dart:1530`) shifts its child down so the
//! child's baseline (or the bottom of the child, if it has none)
//! is `baseline` logical pixels below the top of the box, then
//! sizes the box to contain the shifted child. `IgnoreBaseline`
//! (`widgets/basic.dart:3958`; `rendering/proxy_box.dart:841-853`)
//! reports no baseline distance, so a baseline-aligned flex parent
//! top-aligns it.
//!
//! Bevy/Taffy cannot shift a child mid-layout and Bevy's measure
//! functions report no text baselines to the flex solver, so this
//! module follows the established foundation specialization
//! (post-layout margin stamps, WP-13/A-18):
//!
//! - [`sync_baseline_system`] stamps the `Baseline` child's
//!   `margin.top` with `baseline - childBaselineDistance`
//!   (recorded ownership: a host margin is adopted as the base
//!   and restored on release; a non-pixel margin is left alone).
//!   The alphabetic baseline distance is extracted from the first
//!   shaped text line in the child's subtree
//!   ([`bevy::text::TextLayoutInfo`] glyph origins — the WP-13
//!   spike outcome: the parley glyph origin is the baseline
//!   point, recovered exactly from
//!   `position - rect/2 - atlas offset`); without shaped text the
//!   distance falls back to the child's height, exactly like
//!   Flutter's `?? childSize.height`
//!   (`rendering/shifted_box.dart:1578`). The ideographic kind
//!   maps to the same alphabetic extraction (the documented Bevy
//!   boundary, mirroring the flex `TextBaseline::Ideographic`
//!   note in `flex.rs`).
//! - The flex baseline pass (`runtime_flex`) stamps participating
//!   items' margin-top so all text baselines share the deepest
//!   baseline distance (Flutter's `RenderFlex` baseline
//!   alignment), pins them to the cross start (Taffy's height
//!   pseudo-baseline would otherwise cancel the stamp), and
//!   excludes [`IgnoreBaseline`] items from the shared baseline.
//!
//! Both baseline passes are runtime writes in `PostLayout`: the stamped
//! margins and the derived box sizes take effect in the next Taffy layout
//! pass, so a text shape/resize trails by one layout pass (the documented
//! LAYOUT-05 one-pass lag). Hosts that need a baseline-correct first frame
//! should spawn explicit extents and pre-shaped text rather than relying
//! on the measured baseline distance in frame zero; see the `layout`
//! module's "One-pass runtime timing (LAYOUT-05)" section.
//!
//! See the `intrinsic` module for the companion intrinsic-sizing
//! widgets.

use super::flex::TextBaseline;
use super::intrinsic::px_near;
use super::runtime_common::{PassThroughNode, RuntimeAxis, logical_size};
use super::runtime_flex::FlexChildKind;
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::{Commands, Query};
use bevy::text::TextLayoutInfo;
use bevy::ui::{
    AlignItems, ComputedNode, JustifyContent, Node, Overflow, PositionType, UiGlobalTransform, Val,
};
use std::collections::VecDeque;
use std::ops::DerefMut;

/// The vertical offset [`Baseline`] applies to its child: the
/// child's baseline lands `baseline` pixels below the box top, so
/// the child shifts by `baseline − childBaselineDistance`
/// (`rendering/shifted_box.dart:1580`: `top = baseline −
/// childBaseline`, negative when the requested baseline sits above
/// the child's own). Non-finite inputs read as `0.0`.
#[must_use]
pub(super) const fn baseline_top_offset(baseline: f32, child_baseline_distance: f32) -> f32 {
    let baseline = if baseline.is_finite() && baseline > 0.0 {
        baseline
    } else {
        0.0
    };
    let distance = if child_baseline_distance.is_finite() && child_baseline_distance > 0.0 {
        child_baseline_distance
    } else {
        0.0
    };
    baseline - distance
}

/// The height of a [`Baseline`] box: the shifted child's bottom
/// (`rendering/shifted_box.dart:1581`: `constrain(Size(childWidth,
/// top + childHeight))` — before the incoming clamp the runtime
/// applies), clamped at `0.0` for a child shifted fully above the
/// box.
#[cfg(test)]
#[must_use]
pub(super) const fn baseline_box_height(top: f32, child_height: f32) -> f32 {
    let child_height = if child_height.is_finite() && child_height > 0.0 {
        child_height
    } else {
        0.0
    };
    let height = top + child_height;
    if height.is_finite() && height > 0.0 {
        height
    } else {
        0.0
    }
}

/// Live [`Baseline`] state of a [`Baseline`] root.
///
/// Spawned by [`Baseline`] and consumed by
/// [`sync_baseline_system`]. `baseline`/`baseline_type` are public
/// so hosts can retune an existing box (the next pass re-stamps the
/// child margin); the margin records are crate bookkeeping (the
/// adopted host base margin-top and the total margin-top last
/// written) — hosts must not edit them. Adding fields here is a
/// breaking change for external struct literals.
#[derive(Debug, Clone, Copy, PartialEq, Component)]
#[allow(
    clippy::struct_field_names,
    reason = "the fields mirror Flutter's Baseline.baseline/baselineType names"
)]
pub struct BaselineNode {
    /// Distance in logical pixels from the box top to where the
    /// child's baseline lands (Flutter's `baseline`).
    pub baseline: f32,
    /// Which baseline the child contributes (Flutter's
    /// `baselineType`; both kinds read the alphabetic extraction —
    /// see the module docs).
    pub baseline_type: TextBaseline,
    /// Host margin-top adopted as the stamp base, if stamped.
    pub base_margin_top: Option<f32>,
    /// Total margin-top last written on the child, if stamped.
    pub applied_margin_top: Option<f32>,
}

/// Runtime margin-top stamp record of the flex baseline pass.
///
/// Written by the baseline pass in `sync_flex_runtime_system` on a
/// direct flex child: the adopted host base margin-top and the
/// total last written. Inserted and maintained by that system;
/// hosts should not insert it by hand. Adding fields here is a
/// breaking change for external struct literals.
#[derive(Debug, Clone, Copy, PartialEq, Component, Default)]
pub struct FlexBaselineNode {
    /// Host margin-top adopted as the stamp base, if stamped.
    pub base_margin_top: Option<f32>,
    /// Total margin-top last written on the child, if stamped.
    pub applied_margin_top: Option<f32>,
}

/// Marks an [`IgnoreBaseline`] root.
///
/// A baseline-aligned flex parent ignores this subtree's baseline
/// (Flutter's `RenderIgnoreBaseline`, whose
/// `computeDistanceToActualBaseline` returns null,
/// `rendering/proxy_box.dart:847-853`).
///
/// Spawned by [`IgnoreBaseline`] on its root; consumed by the flex
/// baseline pass in `sync_flex_runtime_system`, which pins the item
/// to `align_self: FlexStart` inside a baseline-aligned row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component)]
pub struct IgnoreBaselineNode;

/// The pixel value of a margin-top [`Val`] the stamp passes can
/// own: an explicit pixel margin, or `Auto` (which resolves to
/// `0.0`). Percentages and viewport units are not stamped (their
/// resolved pixels depend on the parent, which the stamp cannot
/// re-derive on a host retune).
const fn margin_top_px(value: Val) -> Option<f32> {
    match value {
        Val::Px(px) if px.is_finite() => Some(px),
        Val::Auto => Some(0.0),
        _ => None,
    }
}

/// Writes `base + extra` as the margin-top pixel stamp, adopting
/// the current margin as the base on first use (and re-adopting it
/// when the host changed the margin since the last stamp — the
/// host's new absolute margin becomes the base, the extra offset
/// still applies). Returns whether the [`Val`] changed. A
/// non-finite `extra` reads as `0.0`; a non-pixel current margin
/// is never written.
pub(super) fn apply_margin_top_stamp(
    mut top: impl DerefMut<Target = Val>,
    base: &mut Option<f32>,
    applied: &mut Option<f32>,
    extra: f32,
) -> bool {
    let Some(current) = margin_top_px(*top) else {
        return false;
    };
    // The host rewrote the margin since our last stamp: adopt the
    // new absolute value as the base and forget the old stamp.
    if let Some(recorded) = *applied
        && !px_near(current, recorded)
    {
        *base = Some(current);
        *applied = None;
    }
    let base_value = base.get_or_insert(current);
    let extra = if extra.is_finite() { extra } else { 0.0 };
    let desired = *base_value + extra;
    if !desired.is_finite() {
        return false;
    }
    if px_near(current, desired) {
        // Already there (settled, or the host's own value): record
        // the actual pixel value so later comparisons stay exact.
        *applied = Some(current);
        return false;
    }
    *top = Val::Px(desired);
    *applied = Some(desired);
    true
}

/// Releases a margin-top stamp written by [`apply_margin_top_stamp`]
/// back to the adopted base margin. A host-changed margin (no
/// longer holding the stamp) is left alone; only the record is
/// dropped. Returns whether the [`Val`] changed.
pub(super) fn release_margin_top_stamp(
    mut top: impl DerefMut<Target = Val>,
    base: Option<f32>,
    applied: &mut Option<f32>,
) -> bool {
    let Some(recorded) = *applied else {
        return false;
    };
    *applied = None;
    let (Some(current), Some(base_value)) = (margin_top_px(*top), base) else {
        return false;
    };
    if !px_near(current, recorded) || px_near(current, base_value) {
        return false;
    }
    *top = Val::Px(base_value);
    true
}

/// Alphabetic baseline of the first shaped line of `layout` in physical
/// layout pixels, measured from the layout's top-left (INT-02/SURF-04
/// shared metrics helper).
///
/// Every glyph on a line shares the parley baseline origin
/// (`position - rect/2 - atlas offset`), so this recovers the exact
/// baseline from [`bevy::text::PositionedGlyph`] without a font-metrics
/// dependency. Returns `None` before the text has shaped.
#[must_use]
pub fn text_layout_first_baseline_px(layout: &TextLayoutInfo) -> Option<f32> {
    first_line_baseline(layout)
}

fn first_line_baseline(layout: &TextLayoutInfo) -> Option<f32> {
    let mut earliest: Option<&bevy::text::PositionedGlyph> = None;
    for glyph in &layout.glyphs {
        if earliest.is_none_or(|best| glyph.line_index < best.line_index) {
            earliest = Some(glyph);
        }
    }
    let glyph = earliest?;
    let size = glyph.atlas_info.rect.size();
    let baseline = f32::mul_add(size.y, -0.5, glyph.position.y) - glyph.atlas_info.offset.y;
    baseline.is_finite().then_some(baseline)
}

/// The distance from `root`'s border-box top to the baseline of
/// the first shaped text line in its subtree, in logical pixels
/// (pre-order: `root` itself first, then descendants in child
/// order — the proxy-forwarding approximation in the module
/// docs). `None` when the subtree holds no shaped text yet, or the
/// transforms/measurements needed to place it are missing
/// (headless hosts without a layout pass).
///
/// The offset is read from global transforms, so rotated or
/// scaled subtrees (a `UiTransform` between `root` and the text)
/// report the unrotated distance; scale differences between the
/// text node and `root` are honoured through each node's inverse
/// scale factor.
pub(super) fn subtree_baseline_distance(
    root: Entity,
    children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    transforms: &Query<&UiGlobalTransform>,
    layouts: &Query<&TextLayoutInfo>,
) -> Option<f32> {
    let root_top = transforms.get(root).ok()?.to_scale_angle_translation().2.y
        * computed
            .get(root)
            .map_or(1.0, ComputedNode::inverse_scale_factor);
    // Pre-order walk with a hard visit cap (corrupt hierarchies).
    let mut queue = VecDeque::from([root]);
    let mut visited = 0_usize;
    while let Some(entity) = queue.pop_front() {
        visited += 1;
        if visited > 512 {
            return None;
        }
        if let Ok(layout) = layouts.get(entity)
            && let Some(baseline_physical) = first_line_baseline(layout)
        {
            let own_computed = computed.get(entity).ok()?;
            let scale = own_computed.inverse_scale_factor();
            let text_top = transforms
                .get(entity)
                .ok()?
                .to_scale_angle_translation()
                .2
                .y
                * scale;
            let padding_top =
                (own_computed.padding.min_inset.y + own_computed.border.min_inset.y) * scale;
            let distance = f32::mul_add(
                baseline_physical,
                scale,
                (text_top - root_top).max(0.0) + padding_top.max(0.0),
            );
            return distance.is_finite().then_some(distance);
        }
        if let Ok(kids) = children.get(entity) {
            queue.extend(kids.iter().copied());
        }
    }
    None
}

/// Whether `entity` (a flex item) carries an [`IgnoreBaseline`]
/// marker at its root, looking through the transparent wrappers a
/// baseline would forward through: [`FlexChildKind`] wrappers
/// (`Expanded`/`Flexible` — Flutter parent-data widgets with no
/// render box of their own) and [`PassThroughNode`] proxy pairs.
/// Any other box in between reads as a real boundary (documented).
pub(super) fn subtree_ignores_baseline(
    entity: Entity,
    ignored: &Query<&IgnoreBaselineNode>,
    wrappers: &Query<&FlexChildKind>,
    pass_throughs: &Query<&PassThroughNode>,
    children: &Query<&Children>,
) -> bool {
    let mut cursor = entity;
    for _ in 0..8 {
        if ignored.get(cursor).is_ok() {
            return true;
        }
        let transparent = wrappers.get(cursor).is_ok() || pass_throughs.get(cursor).is_ok();
        if !transparent {
            return false;
        }
        let Some(kids) = children.get(cursor).ok() else {
            return false;
        };
        let Some(first) = kids.iter().next().copied() else {
            return false;
        };
        cursor = first;
    }
    false
}

/// Positions its child according to the child's baseline
/// (Flutter's `Baseline`, `widgets/basic.dart:3928-3953`;
/// `RenderBaseline`, `rendering/shifted_box.dart:1530-1610`).
///
/// The child shifts down by `baseline − childBaselineDistance`
/// (a negative shift lets the child overflow the top, exactly
/// like Flutter), so the child's baseline — or its bottom, when
/// it has no shaped text — sits `baseline` logical pixels below
/// the box top; the box sizes to contain the shifted child
/// (height `top + childHeight`, clamped into the incoming
/// constraints by the parent's own layout).
///
/// Implementation ([`sync_baseline_system`]): the shift is a
/// recorded `margin.top` stamp on the child root, re-derived every
/// `PostLayout` pass from the child's measured baseline distance
/// (first shaped text line in the subtree; see the module docs
/// for the extraction and the ideographic boundary). A host
/// margin on the child becomes the stamp base and is preserved;
/// a percentage margin is left alone (the stamp cannot re-derive
/// it) and the child then stays unshifted. An absolutely
/// positioned child keeps its insets and is not shifted.
///
/// The box is a single-child widget like Flutter's: only the
/// first child root is shifted.
pub struct Baseline {
    style: UiStyle,
    distance: f32,
    kind: TextBaseline,
    children: Vec<AnyUiElement>,
}

impl Baseline {
    /// Creates a baseline box placing the child's `baseline_type`
    /// baseline `baseline` logical pixels below the box top
    /// (Flutter's required `baseline`/`baselineType` pair).
    #[must_use]
    pub fn new(baseline: f32, baseline_type: TextBaseline) -> Self {
        debug_assert!(
            baseline >= 0.0,
            "Baseline.baseline must not be negative (it is a distance from the box top)"
        );
        Self {
            style: UiStyle {
                align_items: AlignItems::FlexStart,
                justify_content: JustifyContent::FlexStart,
                overflow: Overflow::visible(),
                ..UiStyle::default()
            },
            distance: if baseline.is_finite() && baseline > 0.0 {
                baseline
            } else {
                0.0
            },
            kind: baseline_type,
            children: Vec::new(),
        }
    }

    /// Sets the distance in logical pixels from the box top to
    /// the child's baseline, mirroring `Baseline.baseline`
    /// (non-finite and negative values read as `0.0`; negative
    /// values assert in debug builds).
    #[must_use]
    pub const fn baseline(mut self, baseline: f32) -> Self {
        debug_assert!(
            baseline >= 0.0,
            "Baseline.baseline must not be negative (it is a distance from the box top)"
        );
        self.distance = if baseline.is_finite() && baseline > 0.0 {
            baseline
        } else {
            0.0
        };
        self
    }

    /// Sets which baseline the child contributes, mirroring
    /// `Baseline.baselineType` (both kinds currently read the
    /// alphabetic extraction — the documented Bevy boundary in
    /// the module docs).
    #[must_use]
    pub const fn baseline_type(mut self, baseline_type: TextBaseline) -> Self {
        self.kind = baseline_type;
        self
    }
}

impl Styled for Baseline {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Baseline {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Baseline {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            style,
            distance,
            kind,
            children,
        } = self;
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert((
            BaselineNode {
                baseline: distance,
                baseline_type: kind,
                base_margin_top: None,
                applied_margin_top: None,
            },
            PassThroughNode,
        ));
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Causes the parent to ignore the child for baseline alignment
/// purposes (Flutter's `IgnoreBaseline`, `widgets/basic.dart:
/// 3958-3972`; `RenderIgnoreBaseline`,
/// `rendering/proxy_box.dart:841-853`).
///
/// The box itself is a transparent single-child proxy (it
/// shrink-wraps its child and forwards layout unchanged); its
/// effect is the [`IgnoreBaselineNode`] marker the flex baseline
/// pass reads: inside a baseline-aligned `Row`/`Flex` the item is
/// excluded from the shared baseline and aligned to the cross
/// start (`dy = 0` in Flutter). Outside a baseline-aligned flex
/// container the marker is inert.
pub struct IgnoreBaseline {
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl IgnoreBaseline {
    /// Creates an ignore-baseline box with start alignment.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle {
                align_items: AlignItems::FlexStart,
                justify_content: JustifyContent::FlexStart,
                overflow: Overflow::visible(),
                ..UiStyle::default()
            },
            children: Vec::new(),
        }
    }
}

impl Default for IgnoreBaseline {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for IgnoreBaseline {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for IgnoreBaseline {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for IgnoreBaseline {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self { style, children } = self;
        let root = style.spawn_node_entity(commands, parent);
        commands
            .entity(root)
            .insert((IgnoreBaselineNode, PassThroughNode));
        for child in children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Applies the margin-top shift of every [`BaselineNode`] box:
///
/// the child's baseline (or its bottom, without shaped text) is
/// placed `baseline` pixels below the box top by stamping the
/// child root's `margin.top` (`rendering/shifted_box.dart:1580`).
/// Runs in `UiSystems::PostLayout` after
/// [`sync_intrinsic_system`](super::sync_intrinsic_system)
/// (registered by
/// [`UiFoundationPlugin`](crate::UiFoundationPlugin)); the stamp
/// lands in the next layout pass.
pub fn sync_baseline_system(
    mut baselines: Query<(Entity, &mut BaselineNode, Option<&Children>)>,
    children: Query<&Children>,
    computed: Query<&ComputedNode>,
    transforms: Query<&UiGlobalTransform>,
    layouts: Query<&TextLayoutInfo>,
    mut nodes: Query<&mut Node>,
) {
    for (_entity, mut marker, kids) in baselines.iter_mut() {
        let Some(child) = kids.and_then(|kids| kids.iter().next().copied()) else {
            continue;
        };
        let Ok(child_computed) = computed.get(child) else {
            continue;
        };
        // Absolutely positioned children keep their insets.
        if nodes
            .get(child)
            .is_ok_and(|node| node.position_type != PositionType::Relative)
        {
            continue;
        }
        let child_height = logical_size(child_computed, RuntimeAxis::Height);
        let distance =
            subtree_baseline_distance(child, &children, &computed, &transforms, &layouts)
                .unwrap_or(child_height);
        let BaselineNode {
            baseline,
            base_margin_top,
            applied_margin_top,
            ..
        } = &mut *marker;
        let top = baseline_top_offset(*baseline, distance);
        if let Ok(node) = nodes.get_mut(child) {
            apply_margin_top_stamp(
                node.map_unchanged(|node| &mut node.margin.top),
                base_margin_top,
                applied_margin_top,
                top,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        apply_margin_top_stamp, baseline_box_height, baseline_top_offset, release_margin_top_stamp,
    };
    use bevy::ui::{UiRect, Val};

    fn close(actual: f32, expected: f32) -> bool {
        (actual - expected).abs() <= 1e-4
    }

    #[test]
    fn baseline_offsets_match_render_baseline() {
        // `baseline_test.dart` › `Baseline - position test`: a
        // 100x100 child whose baseline sits 75 below its top,
        // placed at baseline 175, shifts down 100 and the box is
        // 200 tall.
        let top = baseline_top_offset(175.0, 75.0);
        assert!(close(top, 100.0));
        assert!(close(baseline_box_height(top, 100.0), 200.0));

        // No-baseline fallback (`?? childSize.height`): a 50-tall
        // child at baseline 80 shifts down 30, box height 80.
        let fallback_top = baseline_top_offset(80.0, 50.0);
        assert!(close(fallback_top, 30.0));
        assert!(close(baseline_box_height(fallback_top, 50.0), 80.0));

        // A requested baseline above the child's own shifts the
        // child up (negative top); the box height follows.
        let negative = baseline_top_offset(10.0, 75.0);
        assert!(close(negative, -65.0));
        assert!(close(baseline_box_height(negative, 100.0), 35.0));

        // `rendering/baseline_test.dart` control numbers: the
        // 128pt child's baseline at 96, the 32pt child's at 24 —
        // a flex baseline row aligns the second at 96 - 24 = 72.
        assert!(close(baseline_top_offset(96.0, 24.0), 72.0));
        assert!(close(baseline_top_offset(96.0, 96.0), 0.0));
    }

    #[test]
    fn margin_stamp_adopts_base_records_and_releases() {
        let mut rect = UiRect::all(Val::Px(4.0));
        let mut base = None;
        let mut applied = None;

        // First stamp adopts the host 4px margin as the base.
        assert!(apply_margin_top_stamp(
            &mut rect.top,
            &mut base,
            &mut applied,
            30.0
        ));
        assert_eq!(rect.top, Val::Px(34.0));
        assert_eq!(base, Some(4.0));
        assert_eq!(applied, Some(34.0));

        // Settled: no rewrite.
        assert!(!apply_margin_top_stamp(
            &mut rect.top,
            &mut base,
            &mut applied,
            30.0
        ));

        // A new extra re-stamps from the same base.
        assert!(apply_margin_top_stamp(
            &mut rect.top,
            &mut base,
            &mut applied,
            10.0
        ));
        assert_eq!(rect.top, Val::Px(14.0));

        // Release restores the host base.
        assert!(release_margin_top_stamp(&mut rect.top, base, &mut applied));
        assert_eq!(rect.top, Val::Px(4.0));
        assert_eq!(applied, None);

        // Host retune since the stamp: adopted as the new base.
        assert!(apply_margin_top_stamp(
            &mut rect.top,
            &mut base,
            &mut applied,
            30.0
        ));
        rect.top = Val::Px(9.0);
        assert!(apply_margin_top_stamp(
            &mut rect.top,
            &mut base,
            &mut applied,
            30.0
        ));
        assert_eq!(base, Some(9.0));
        assert_eq!(rect.top, Val::Px(39.0));

        // Percentage margins are never stamped.
        let mut percent = Val::Percent(10.0);
        let mut pct_base = None;
        let mut pct_applied = None;
        assert!(!apply_margin_top_stamp(
            &mut percent,
            &mut pct_base,
            &mut pct_applied,
            30.0
        ));
        assert_eq!(percent, Val::Percent(10.0));

        // Auto margins read as a 0 base.
        let mut auto = Val::Auto;
        let mut auto_base = None;
        let mut auto_applied = None;
        assert!(apply_margin_top_stamp(
            &mut auto,
            &mut auto_base,
            &mut auto_applied,
            12.0
        ));
        assert_eq!(auto, Val::Px(12.0));
        assert_eq!(auto_base, Some(0.0));
    }
}

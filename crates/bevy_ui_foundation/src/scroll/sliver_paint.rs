//! Sliver paint helpers: paint order, reversed-axis placement
//! mirroring, and persistent-header container placement through
//! padding.
//!
//! The paint order follows Flutter's `SliverPaintOrder`
//! (`rendering/viewport.dart:161-178,1416-1431`; found-scroll-sliver
//! WP-26-8/SCROLL-31/32/33).
//!
//! Bevy paints later siblings above earlier ones at equal local
//! `ZIndex`, so the section containers carry explicit descending
//! (or ascending, for `lastIsTop`) `ZIndex` values stamped from
//! [`SliverPaintOrder::z_index_for`].
//!
//! A reversed axis ([`super::config::AxisDirection::Up`]/
//! [`super::config::AxisDirection::Left`]) mirrors every main-axis
//! placement inside the total spacer extent: section containers at
//! the container level and items inside their container. This is the
//! absolute-positioning equivalent of Flutter painting a reversed
//! viewport from the end edge.
//!
//! Persistent headers paint from their layout paint position
//! rather than their spacer slot.
//!
//! The placement helper descends through [`SliverSection::Padding`]
//! layers with the same constraint adjustment
//! `RenderSliverEdgeInsetsPadding` applies (`sliver_padding.dart`
//! inner-constraints math).
//!
//! A padded header (including a floating one) resolves against its
//! inner scroll offset, and its padding is accounted for in the
//! container offset.
//!
//! Reverse-*growth* headers (before a center sliver) use the
//! mirrored Flutter paint formula: the effective growth axis is
//! flipped (`applyGrowthDirectionToAxisDirection`), whose absolute
//! paint offset is `viewport - effectiveLayoutOffset - child`.
//!
//! The pinned header sticks to that leading edge
//! (`rendering/viewport.dart:1268,1845,1896`,
//! `rendering/sliver_persistent_header.dart:421-447`; SCROLL-33/
//! WP-28-1).

use super::physics::ScrollAxis;
use super::sliver::GrowthDirection;
use super::sliver::Sliver;
use super::sliver::SliverConstraints;
use super::sliver::SliverSectionLayout;
use super::sliver::SliverViewportLayout;
use super::sliver::sane_extent;
use super::sliver_persistent_header::FloatingHeaderState;
use super::sliver_persistent_header::PersistentHeaderLayout;
use super::sliver_persistent_header::SliverPersistentHeader;
use super::sliver_persistent_header_options::FloatingHeaderSnapConfiguration;
use super::sliver_persistent_header_options::OverScrollHeaderStretchConfiguration;
use super::sliver_persistent_header_options::SliverHeaderShouldRebuildFn;
use super::sliver_sync::SliverSectionPosition;
use super::sliver_sync::SliverViewportState;
use super::sliver_view::SliverSection;
use bevy::ecs::entity::Entity;

/// Order sections paint in (Flutter `SliverPaintOrder`,
/// `rendering/viewport.dart:161-178`).
///
/// The first sliver paints on top by default, so a
/// pinned/floating header (usually the first section) stays
/// visible over the sections scrolling underneath it
/// (`widgets/scroll_view.dart:125,398-399`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum SliverPaintOrder {
    /// Earlier sections paint above later ones (Flutter default).
    #[default]
    FirstIsTop,
    /// Later sections paint above earlier ones.
    LastIsTop,
}

impl SliverPaintOrder {
    /// Local `ZIndex` for the section at `index` in a sequence of
    /// `count` sections.
    ///
    /// The values are strictly descending for [`Self::FirstIsTop`]
    /// (section 0 highest) and strictly ascending for
    /// [`Self::LastIsTop`] (last section highest). They start at `1`
    /// so the default `ZIndex(0)` of unstyled siblings never ties a
    /// stamped container.
    #[must_use]
    pub fn z_index_for(self, index: usize, count: usize) -> i32 {
        let rank = match self {
            Self::FirstIsTop => count.saturating_sub(index),
            Self::LastIsTop => index.saturating_add(1),
        };
        i32::try_from(rank).unwrap_or(i32::MAX)
    }
}

/// Mirrors a main-axis placement inside the total spacer extent
/// (reversed-axis paint, SCROLL-31).
///
/// A placement at `main_offset_px` with `main_extent_px` lands at
/// `total - (offset + extent)`, so the first section sits at the end
/// edge and later sections grow back toward the start.
#[must_use]
pub(super) const fn mirrored_main_offset(
    main_offset_px: f32,
    main_extent_px: f32,
    total_extent_px: f32,
) -> f32 {
    total_extent_px - (main_offset_px + main_extent_px)
}

/// A persistent header found under zero or more padding layers,
/// with the summed main-axis leading padding in front of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct NestedHeader {
    /// The header's protocol parameters.
    pub header: SliverPersistentHeader,
    /// Summed sanitised leading main-axis padding (growth-forward
    /// terms) of the enclosing padding sections.
    pub leading_px: f32,
}

/// Finds the persistent header inside `section`, descending
/// through padding layers (`None` for every non-header section).
#[must_use]
pub(super) fn nested_header(section: &SliverSection) -> Option<NestedHeader> {
    match section {
        SliverSection::Padding {
            leading_px, inner, ..
        } => nested_header(inner).map(|found| NestedHeader {
            header: found.header,
            leading_px: sane_extent(*leading_px) + found.leading_px,
        }),
        _ => section
            .persistent_header_params()
            .map(|header| NestedHeader {
                header,
                leading_px: 0.0,
            }),
    }
}

/// Finds the persistent header's stretch configuration inside
/// `section`, descending through padding layers.
#[must_use]
pub(super) fn nested_header_stretch_configuration(
    section: &SliverSection,
) -> Option<&OverScrollHeaderStretchConfiguration> {
    match section {
        SliverSection::Padding { inner, .. } => nested_header_stretch_configuration(inner),
        SliverSection::PersistentHeader {
            stretch_configuration,
            ..
        } => stretch_configuration.as_ref(),
        _ => None,
    }
}

/// Finds the persistent header's snap configuration inside `section`,
/// descending through padding layers.
#[must_use]
pub(super) fn nested_header_snap_configuration(
    section: &SliverSection,
) -> Option<FloatingHeaderSnapConfiguration> {
    match section {
        SliverSection::Padding { inner, .. } => nested_header_snap_configuration(inner),
        SliverSection::PersistentHeader {
            snap_configuration, ..
        } => *snap_configuration,
        _ => None,
    }
}

/// Finds the persistent header's `shouldRebuild` predicate inside
/// `section`, descending through padding layers.
#[must_use]
pub(super) fn nested_header_should_rebuild(
    section: &SliverSection,
) -> Option<&std::sync::Arc<SliverHeaderShouldRebuildFn>> {
    match section {
        SliverSection::Padding { inner, .. } => nested_header_should_rebuild(inner),
        SliverSection::PersistentHeader { should_rebuild, .. } => should_rebuild.as_ref(),
        _ => None,
    }
}

/// Descended padding parameters of a (possibly nested) padding
/// section: the innermost constraints plus the summed painted
/// leading/trailing padding portions and padding extents.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PaddingDescent {
    /// Constraints handed to the innermost (header) sliver.
    pub constraints: SliverConstraints,
    /// Summed painted leading padding portion in the paint window
    /// (growth-forward `before` side; used by forward placement).
    pub before_paint_px: f32,
    /// Summed painted trailing padding portion in the paint window
    /// (growth-forward `after` side).
    ///
    /// Used by reverse-growth placement, whose physical offset inside
    /// a padding sliver is Flutter's
    /// `paintOffset(before + scrollExtent, mainAxisPadding +
    /// scrollExtent)`, `sliver_padding.dart:191-206`.
    pub after_paint_px: f32,
    /// Summed sanitised leading (growth-forward `before`) padding.
    pub leading_px: f32,
    /// Summed sanitised trailing (growth-forward `after`) padding.
    pub trailing_px: f32,
}

impl PaddingDescent {
    /// Whether the section is wrapped in any main-axis padding.
    #[must_use]
    pub(super) const fn has_padding(self) -> bool {
        self.leading_px != 0.0 || self.trailing_px != 0.0
    }
}

/// Descends `constraints` through the padding layers of `section`
/// exactly like `RenderSliverEdgeInsetsPadding.performLayout`
/// (`rendering/sliver_padding.dart:108-230`).
///
/// Each layer shifts the scroll offset by its leading padding,
/// adjusts the cache origin/overlap, and subtracts the painted
/// leading portion from the remaining extents.
#[must_use]
pub(super) fn descend_padding(
    constraints: &SliverConstraints,
    section: &SliverSection,
) -> PaddingDescent {
    match section {
        SliverSection::Padding {
            leading_px,
            trailing_px,
            cross_leading_px,
            cross_trailing_px,
            inner,
        } => {
            let before = sane_extent(*leading_px);
            let after = sane_extent(*trailing_px);
            let cross_padding = sane_extent(*cross_leading_px) + sane_extent(*cross_trailing_px);
            let mut overlap = constraints.overlap;
            if overlap > 0.0 {
                let overlap_before_paint = constraints.calculate_paint_offset(0.0, before);
                overlap = (constraints.overlap - overlap_before_paint).max(0.0);
            }
            let before_paint = constraints.calculate_paint_offset(0.0, before);
            let inner_cross = (constraints.cross_axis_extent - cross_padding).max(0.0);
            let inner_scroll_extent = inner.scroll_extent(inner_cross);
            let after_paint = constraints.calculate_paint_offset(
                before + inner_scroll_extent,
                before + after + inner_scroll_extent,
            );
            let mut inner_constraints = *constraints;
            inner_constraints.scroll_offset = (constraints.scroll_offset - before).max(0.0);
            inner_constraints.cache_origin = (constraints.cache_origin + before).min(0.0);
            inner_constraints.overlap = overlap;
            inner_constraints.remaining_paint_extent =
                constraints.remaining_paint_extent - before_paint;
            inner_constraints.remaining_cache_extent = constraints.remaining_cache_extent
                - constraints.calculate_cache_offset(0.0, before);
            inner_constraints.cross_axis_extent = inner_cross;
            inner_constraints.preceding_scroll_extent =
                before + constraints.preceding_scroll_extent;
            let deeper = descend_padding(&inner_constraints, inner);
            PaddingDescent {
                constraints: deeper.constraints,
                before_paint_px: before_paint + deeper.before_paint_px,
                after_paint_px: after_paint + deeper.after_paint_px,
                leading_px: before + deeper.leading_px,
                trailing_px: after + deeper.trailing_px,
            }
        }
        SliverSection::Box { .. }
        | SliverSection::FixedExtentList { .. }
        | SliverSection::List { .. }
        | SliverSection::MeasuredList { .. }
        | SliverSection::Grid { .. }
        | SliverSection::PersistentHeader { .. } => PaddingDescent {
            constraints: *constraints,
            before_paint_px: 0.0,
            after_paint_px: 0.0,
            leading_px: 0.0,
            trailing_px: 0.0,
        },
    }
}

/// Resolves a (possibly padded) persistent header against its
/// history state (`effective = actual` before the first layout,
/// the stateless fallback). `None` for non-header sections.
#[must_use]
pub(super) fn nested_header_layout(
    section: &SliverSection,
    section_layout: &SliverSectionLayout,
    header_state: &FloatingHeaderState,
) -> Option<PersistentHeaderLayout> {
    let nested = nested_header(section)?;
    let descent = descend_padding(&section_layout.constraints, section);
    let mut constraints = descent.constraints;
    constraints.overlap = constraints.overlap.min(header_state.viewport_overlap_px());
    let effective = header_state.effective_for_layout(constraints.scroll_offset);
    Some(nested.header.layout_resolved(&constraints, effective))
}

/// Container paint placement for a (possibly padded) persistent
/// header section.
///
/// Returns `(spacer_offset_px, container_main_extent_px)` such that
/// the header child paints at its layout paint position in viewport
/// space (pinned at the leading edge, floating-revealed on reverse
/// scroll, or scrolled off).
///
/// The spacer keeps reserving the full padded scroll extent.
///
/// Forward growth adds the painted leading padding and subtracts the
/// summed leading padding (the child sits at container-local leading
/// padding).
///
/// Reverse growth mirrors the Flutter physical paint offset
/// (`applyGrowthDirectionToAxisDirection` flips the axis), so the
/// child viewport position is
/// `viewport_main - effectiveLayoutOffset - geometry.paintExtent +
/// trailing_paint + header_paintExtent - child_position -
/// child_extent`.
///
/// The header is placed in the container at local trailing padding
/// (the visually leading pad in reverse growth). Top-level headers
/// shrink their container to the resolved child extent; padded
/// headers keep the laid-out scroll extent.
///
/// Returns `None` for non-header sections; `header_state == None`
/// resolves statelessly (`effective = actual`, the spawn-time
/// placement).
#[must_use]
pub(super) fn header_container_placement(
    section: &SliverSection,
    section_layout: &SliverSectionLayout,
    global_offset_px: f32,
    header_state: Option<&FloatingHeaderState>,
) -> Option<(f32, f32)> {
    let nested = nested_header(section)?;
    let descent = descend_padding(&section_layout.constraints, section);
    let mut constraints = descent.constraints;
    let overlap = header_state.map_or(0.0, |state| state.viewport_overlap_px());
    constraints.overlap = constraints.overlap.min(overlap);
    let effective = header_state.map_or(constraints.scroll_offset, |state| {
        state.effective_for_layout(constraints.scroll_offset)
    });
    let resolved = nested.header.layout_resolved(&constraints, effective);
    let main_extent_px = if descent.has_padding() {
        section_layout.geometry.scroll_extent
    } else {
        resolved.child_extent_px
    };
    let spacer_offset_px = match section_layout.constraints.growth_direction {
        GrowthDirection::Forward => {
            section_layout.layout_offset_px
                + descent.before_paint_px
                + resolved.child_main_axis_position_px
                + global_offset_px
                - descent.leading_px
        }
        GrowthDirection::Reverse => {
            let viewport_main = sane_extent(section_layout.constraints.viewport_main_axis_extent);
            let child_viewport_px = viewport_main
                - section_layout.layout_offset_px
                - section_layout.geometry.paint_extent
                + descent.after_paint_px
                + resolved.geometry.paint_extent
                - resolved.child_main_axis_position_px
                - resolved.child_extent_px;
            child_viewport_px + global_offset_px - descent.trailing_px
        }
    };
    Some((spacer_offset_px, main_extent_px))
}

/// Section-container placements for one laid-out sequence.
///
/// Standard sections sit at their preceding scroll extent.
///
/// Persistent headers instead paint from their layout paint
/// position: the container's spacer offset is
/// `layout_offset + global_offset + child_position`, so the child
/// paints exactly at `layout_offset + child_position` in viewport
/// space (pinned at the leading edge, floating-revealed on reverse
/// scroll, or scrolled off).
///
/// The spacer keeps reserving the full `scroll_extent` for following
/// sections. On a reversed axis the final placement mirrors inside
/// the total extent.
#[must_use]
pub(super) fn collect_section_writes(
    state: &SliverViewportState,
    sections: &[SliverSection],
    layout: &SliverViewportLayout,
    axis: ScrollAxis,
    global_offset_px: f32,
) -> Vec<(Entity, SliverSectionPosition)> {
    let mut writes = Vec::with_capacity(layout.sections.len());
    for (index, section_layout) in layout.sections.iter().enumerate() {
        let Some(runtime) = state.sections.get(index) else {
            continue;
        };
        let Some(container) = runtime.container else {
            continue;
        };
        let cross_leading = sections
            .get(index)
            .map_or(0.0, SliverSection::cross_leading_px);
        let default_placement = (
            section_layout.spacer_offset_px,
            section_layout.geometry.scroll_extent,
        );
        // Headers paint from their layout position in both growth
        // directions (through padding layers too, WP-26-8/SCROLL-33,
        // WP-28-1/SCROLL-33): reverse-growth headers stick to their
        // flipped effective-axis leading edge.
        let (raw_offset_px, main_extent_px) = sections
            .get(index)
            .and_then(|section| {
                header_container_placement(
                    section,
                    section_layout,
                    global_offset_px,
                    Some(&runtime.header_state),
                )
            })
            .unwrap_or(default_placement);
        let main_offset_px = if state.axis_direction.is_reversed() {
            mirrored_main_offset(raw_offset_px, main_extent_px, layout.total_scroll_extent)
        } else {
            raw_offset_px
        };
        writes.push((
            container,
            SliverSectionPosition {
                main_offset_px,
                cross_offset_px: cross_leading,
                main_extent_px,
                cross_extent_px: section_layout.constraints.cross_axis_extent,
                axis,
            },
        ));
    }
    writes
}

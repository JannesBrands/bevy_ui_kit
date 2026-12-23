//! Post-layout text baseline refinement for Material list items
//! (SURF-04; Flutter `ListTile` title/supporting baseline placement,
//! `material/list_tile.dart:1622-1656`).
//!
//! At spawn the title/supporting rows use `list_item_baseline_dp`'s
//! `0.75 × line_height` token approximation.
//!
//! Once Bevy has shaped the text, this pass reads the real alphabetic
//! baseline from [`bevy::text::TextLayoutInfo`] through the shared
//! foundation [`text_layout_first_baseline_px`] helper and the measured
//! logical text extents.
//!
//! It then re-runs [`Md3ListItemSpec::text_offsets_dp`] with those
//! measurements and writes the content column's `margin.top`, `row_gap`
//! and compact bottom reserve.
//!
//! Applied offsets are recorded on [`Md3ListItemBaselineRefinement`]
//! so settled frames perform no writes and host-independent layout
//! feedback cannot jitter; headless views without shaped text keep
//! the spawn approximation unchanged.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Query;
use bevy::text::TextLayoutInfo;
use bevy::ui::{ComputedNode, Node, Val};

use super::spec::{Md3ListItemSpec, Md3ListItemTextOffsets};
use crate::components::containment::LIST_ITEM_MIN_VERTICAL_PADDING_DP;
use bevy_ui_foundation::layout::text_layout_first_baseline_px;

/// Marker and write-back record attached to a list item's content
/// column when both headline and supporting text exist.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the module is private to the lists module; pub(crate) documents crate-internal reachability while the parent re-exports the system"
)]
pub(crate) struct Md3ListItemBaselineRefinement {
    /// Description used to re-resolve Flutter's baseline targets.
    pub(super) spec: Md3ListItemSpec,
    /// Whether the dense tier is active.
    pub(super) dense: bool,
    /// Shaped headline text entity.
    pub(super) headline: Entity,
    /// Shaped supporting text entity.
    pub(super) supporting: Entity,
    /// Last offsets written from measured baselines (`None` until the
    /// first shaped layout pass).
    pub(super) applied: Option<Md3ListItemTextOffsets>,
}

/// Measured logical text extent and first-line baseline from a shaped
/// text node.
fn measured_text_metrics(
    entity: Entity,
    layouts: &Query<&TextLayoutInfo>,
    computed: &Query<&ComputedNode>,
) -> Option<(f32, f32)> {
    let layout = layouts.get(entity).ok()?;
    let baseline_physical = text_layout_first_baseline_px(layout)?;
    let computed = computed.get(entity).ok()?;
    let scale = computed.inverse_scale_factor;
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let height = computed.size().y * scale;
    let baseline = baseline_physical * scale;
    if height.is_finite() && height > 0.0 && baseline.is_finite() && baseline > 0.0 {
        Some((height, baseline))
    } else {
        None
    }
}

/// Refines title/supporting row offsets from measured text baselines.
///
/// Registered by [`Md3ContainmentPlugin`](super::super::Md3ContainmentPlugin)
/// in `UiSystems::PostLayout`, after Bevy's text layout has produced
/// `TextLayoutInfo` and `ComputedNode` extents. Equality-gated against
/// the recorded applied offsets.
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by Md3ContainmentPlugin through the lists module's pub(crate) re-export"
)]
pub(crate) fn sync_md3_list_item_text_baselines_system(
    mut items: Query<(&mut Md3ListItemBaselineRefinement, &mut Node)>,
    layouts: Query<&TextLayoutInfo>,
    computed: Query<&ComputedNode>,
) {
    for (mut refinement, mut node) in &mut items {
        let Some((title_height, title_baseline)) =
            measured_text_metrics(refinement.headline, &layouts, &computed)
        else {
            continue;
        };
        let Some((subtitle_height, subtitle_baseline)) =
            measured_text_metrics(refinement.supporting, &layouts, &computed)
        else {
            continue;
        };
        let desired = refinement.spec.text_offsets_dp(
            refinement.dense,
            title_height,
            subtitle_height,
            title_baseline,
            subtitle_baseline,
        );
        if refinement.applied == Some(desired) {
            continue;
        }
        let title_top = Val::Px(desired.title_top_dp);
        let gap = Val::Px(desired.subtitle_gap_dp);
        let bottom = if desired.compact {
            Val::Px(LIST_ITEM_MIN_VERTICAL_PADDING_DP)
        } else {
            Val::ZERO
        };
        if node.margin.top != title_top {
            node.margin.top = title_top;
        }
        if node.row_gap != gap {
            node.row_gap = gap;
        }
        if node.margin.bottom != bottom {
            node.margin.bottom = bottom;
        }
        refinement.applied = Some(desired);
    }
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::suboptimal_flops,
    reason = "integration-style component assertion test; expects document test failures"
)]
mod tests {
    use super::{Md3ListItemBaselineRefinement, sync_md3_list_item_text_baselines_system};
    use crate::components::containment::lists::spec::{Md3ListItemLines, Md3ListItemSpec};
    use bevy::app::App;
    use bevy::asset::AssetId;
    use bevy::ecs::entity::Entity;
    use bevy::math::{Rect, Vec2};
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};
    use bevy::ui::{ComputedNode, Node, Val};

    fn shaped_text(app: &mut App, height: f32, baseline: f32) -> Entity {
        // One glyph whose parley origin recovers `baseline` from
        // `position - rect/2 - atlas offset`.
        let glyph_height = 10.0;
        let layout = TextLayoutInfo {
            scale_factor: 1.0,
            glyphs: vec![PositionedGlyph {
                position: Vec2::new(5.0, baseline + glyph_height * 0.5),
                atlas_info: GlyphAtlasInfo {
                    texture: AssetId::default(),
                    rect: Rect::new(0.0, 0.0, 10.0, glyph_height),
                    offset: Vec2::ZERO,
                    is_alpha_mask: false,
                },
                section_index: 0,
                line_index: 0,
            }],
            size: Vec2::new(40.0, height),
            ..TextLayoutInfo::default()
        };
        let computed = ComputedNode {
            size: Vec2::new(40.0, height),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        };
        app.world_mut().spawn((layout, computed)).id()
    }

    #[test]
    fn refinement_uses_measured_baselines_and_records_applied_offsets() {
        let mut app = App::new();
        app.add_systems(bevy::app::Update, sync_md3_list_item_text_baselines_system);
        let headline = shaped_text(&mut app, 20.0, 14.0);
        let supporting = shaped_text(&mut app, 16.0, 11.0);
        let spec = Md3ListItemSpec::baseline(Md3ListItemLines::TwoLine);
        let column = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3ListItemBaselineRefinement {
                    spec,
                    dense: false,
                    headline,
                    supporting,
                    applied: None,
                },
            ))
            .id();
        app.update();
        let desired = spec.text_offsets_dp(false, 20.0, 16.0, 14.0, 11.0);
        let node = app.world().get::<Node>(column).expect("column node");
        assert_eq!(node.margin.top, Val::Px(desired.title_top_dp));
        assert_eq!(node.row_gap, Val::Px(desired.subtitle_gap_dp));
        let refinement = app
            .world()
            .get::<Md3ListItemBaselineRefinement>(column)
            .expect("refinement record");
        assert_eq!(refinement.applied, Some(desired));

        // A changed shaped metric re-derives the offsets and updates
        // the recorded applied value.
        let new_headline = shaped_text(&mut app, 24.0, 17.0);
        app.world_mut()
            .get_mut::<Md3ListItemBaselineRefinement>(column)
            .expect("record")
            .headline = new_headline;
        app.update();
        let desired2 = spec.text_offsets_dp(false, 24.0, 16.0, 17.0, 11.0);
        let node = app.world().get::<Node>(column).expect("column node");
        assert_eq!(node.margin.top, Val::Px(desired2.title_top_dp));
        assert_eq!(node.row_gap, Val::Px(desired2.subtitle_gap_dp));
        assert_eq!(
            app.world()
                .get::<Md3ListItemBaselineRefinement>(column)
                .expect("record")
                .applied,
            Some(desired2)
        );
    }
}

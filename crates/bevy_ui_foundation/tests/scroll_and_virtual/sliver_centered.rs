//! WP-25-10 centered sliver layout + measured-list dead reckoning
//! tests (found-scroll-sliver SCROLL-01b).
//!
//! Flutter reference values: `RenderViewport._attemptLayout`
//! (`rendering/viewport.dart:1783-1880` — center offset, reverse
//! and forward remaining paint/cache extents, negated reverse
//! corrections), `RenderViewport` anchor/center docs
//! (`:1657-1691`), and `RenderSliverList` dead reckoning with
//! `estimateMaxScrollOffset` (`rendering/sliver_list.dart:21-27,
//! 51,148-191,299-310`). All geometries below are hand-computed
//! from those formulas (viewport 400, cache 100 unless noted).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::excessive_precision,
    clippy::suboptimal_flops,
    clippy::doc_markdown,
    clippy::field_reassign_with_default,
    clippy::items_after_statements,
    clippy::explicit_iter_loop,
    clippy::too_many_lines,
    clippy::redundant_clone,
    clippy::assert_is_empty
)]

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;

use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::Node;
use bevy::ui::ScrollPosition;
use bevy::ui::Val;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    AxisDirection, GrowthDirection, ScrollDirection, ScrollTo, ScrollViewState, Sliver,
    SliverConstraints, SliverGeometry, SliverMeasuredList, SliverSection, SliverSections,
    SliverToBoxAdapter, SliverViewportState, centered_pixels_offset, layout_sliver_sequence,
    layout_sliver_sequence_centered, sane_sliver_anchor, standard_box_geometry,
    window_start_for_centered_pixels,
};

use super::common::{scroll_test_app, test_app_with_ui, tick};

fn box_slivers(extents: &[f32]) -> Vec<Box<dyn Sliver>> {
    extents
        .iter()
        .map(|extent| Box::new(SliverToBoxAdapter::new(*extent)) as Box<dyn Sliver>)
        .collect()
}

fn centered(
    slivers: &[Box<dyn Sliver>],
    center: usize,
    anchor: f32,
    pixels: f32,
) -> bevy_ui_foundation::scroll::SliverViewportLayout {
    let drefs: Vec<&dyn Sliver> = slivers.iter().map(Box::as_ref).collect();
    layout_sliver_sequence_centered(
        &drefs,
        center,
        anchor,
        AxisDirection::Down,
        ScrollDirection::Forward,
        pixels,
        400.0,
        400.0,
        100.0,
    )
}

#[test]
fn centered_layout_matches_flutter_attempt_layout_at_zero_pixels() {
    // [A100, B200(center), C300, D400], viewport 400, cache 100,
    // anchor 0.5, pixels 0: centerOffset = 200, reverse/forward
    // remaining paint 200/200, remaining cache 300/300
    // (`viewport.dart:1806-1832`).
    let slivers = box_slivers(&[100.0, 200.0, 300.0, 400.0]);
    let layout = centered(&slivers, 1, 0.5, 0.0);
    assert_eq!(layout.corrected_scroll_offset, 0.0);
    assert_eq!(layout.total_scroll_extent, 1000.0);
    assert_eq!(layout.min_scroll_extent_px, -100.0);
    assert_eq!(layout.max_scroll_extent_px, 900.0);
    assert_eq!(layout.shrink_wrap_extent, 1000.0);

    let growth: Vec<GrowthDirection> = layout
        .sections
        .iter()
        .map(|section| section.constraints.growth_direction)
        .collect();
    assert_eq!(
        growth,
        vec![
            GrowthDirection::Reverse,
            GrowthDirection::Forward,
            GrowthDirection::Forward,
            GrowthDirection::Forward,
        ]
    );
    let spacers: Vec<f32> = layout
        .sections
        .iter()
        .map(|section| section.spacer_offset_px)
        .collect();
    assert_eq!(spacers, vec![0.0, 100.0, 300.0, 600.0]);
    let paints: Vec<f32> = layout
        .sections
        .iter()
        .map(|section| section.geometry.paint_extent)
        .collect();
    assert_eq!(paints, vec![100.0, 200.0, 0.0, 0.0]);

    // The reverse section A: reverse pass starts at scroll offset
    // max(400, 200) - 400 = 0 with cache origin
    // clamp(400 - 200, -100, 0) = 0, and the user direction flips.
    let a = &layout.sections[0];
    assert_eq!(a.constraints.scroll_offset, 0.0);
    assert_eq!(a.constraints.preceding_scroll_extent, 0.0);
    assert_eq!(a.constraints.remaining_paint_extent, 200.0);
    assert_eq!(a.constraints.remaining_cache_extent, 300.0);
    assert_eq!(a.constraints.cache_origin, 0.0);
    assert_eq!(
        a.constraints.user_scroll_direction,
        ScrollDirection::Reverse
    );
    assert_eq!(a.geometry.cache_extent, 100.0);
    assert_eq!(a.layout_offset_px, 200.0);

    // The center B: forward pass, preceding 0, same windows.
    let b = &layout.sections[1];
    assert_eq!(b.constraints.scroll_offset, 0.0);
    assert_eq!(b.constraints.preceding_scroll_extent, 0.0);
    assert_eq!(b.constraints.remaining_paint_extent, 200.0);
    assert_eq!(b.constraints.remaining_cache_extent, 300.0);
    assert_eq!(
        b.constraints.user_scroll_direction,
        ScrollDirection::Forward
    );
    assert_eq!(b.layout_offset_px, 200.0);

    // C starts past the paint window but inside the cache window.
    let c = &layout.sections[2];
    assert_eq!(c.constraints.preceding_scroll_extent, 200.0);
    assert_eq!(c.constraints.remaining_paint_extent, 0.0);
    assert_eq!(c.geometry.cache_extent, 100.0);
    assert_eq!(c.layout_offset_px, 400.0);

    for section in &layout.sections {
        assert!(section.geometry.is_valid(), "valid: {:?}", section.geometry);
    }
}

#[test]
fn centered_layout_pixels_shift_in_both_directions() {
    let slivers = box_slivers(&[100.0, 200.0, 300.0, 400.0]);

    // Pixels 50: centerOffset 150 — A still fully painted, C gets
    // the forward remainder (250 - 200 = 50).
    let layout = centered(&slivers, 1, 0.5, 50.0);
    let paints: Vec<f32> = layout
        .sections
        .iter()
        .map(|section| section.geometry.paint_extent)
        .collect();
    assert_eq!(paints, vec![100.0, 200.0, 50.0, 0.0]);
    assert_eq!(layout.corrected_scroll_offset, 50.0);
    assert_eq!(layout.sections[0].layout_offset_px, 250.0);
    assert_eq!(layout.sections[1].layout_offset_px, 150.0);
    assert_eq!(layout.sections[2].layout_offset_px, 350.0);

    // Pixels -50 (into the reverse content): centerOffset 250 —
    // B is clipped to the forward remainder (150).
    let layout = centered(&slivers, 1, 0.5, -50.0);
    let paints: Vec<f32> = layout
        .sections
        .iter()
        .map(|section| section.geometry.paint_extent)
        .collect();
    assert_eq!(paints, vec![100.0, 150.0, 0.0, 0.0]);
    assert_eq!(layout.corrected_scroll_offset, -50.0);

    // Pixels -250: centerOffset 450 (past the viewport) — the
    // reverse pass starts at scroll offset 450 - 400 = 50 into A
    // (`viewport.dart:1841`), and nothing forward paints.
    let layout = centered(&slivers, 1, 0.5, -250.0);
    let a = &layout.sections[0];
    assert_eq!(a.constraints.scroll_offset, 50.0);
    assert_eq!(a.geometry.paint_extent, 50.0);
    assert_eq!(layout.sections[1].geometry.paint_extent, 0.0);
    assert_eq!(layout.sections[1].layout_offset_px, 450.0);
}

#[test]
fn centered_anchor_one_on_last_sliver_grows_from_the_end_edge() {
    // Center = last section, anchor 1.0, pixels 0: centerOffset =
    // 400, the reverse pass (C, B, A) fills the viewport from the
    // trailing edge upward and the center itself paints nothing.
    let slivers = box_slivers(&[100.0, 200.0, 300.0, 400.0]);
    let layout = centered(&slivers, 3, 1.0, 0.0);
    let paints: Vec<f32> = layout
        .sections
        .iter()
        .map(|section| section.geometry.paint_extent)
        .collect();
    assert_eq!(paints, vec![0.0, 100.0, 300.0, 0.0]);
    assert_eq!(layout.min_scroll_extent_px, -600.0);
    assert_eq!(layout.max_scroll_extent_px, 400.0);
    let growth: Vec<GrowthDirection> = layout
        .sections
        .iter()
        .map(|section| section.constraints.growth_direction)
        .collect();
    assert_eq!(
        growth,
        vec![
            GrowthDirection::Reverse,
            GrowthDirection::Reverse,
            GrowthDirection::Reverse,
            GrowthDirection::Forward,
        ]
    );
    // Preceding extents count outward from the center in the
    // reverse pass (C 0, B 300, A 500), while spacer offsets keep
    // original order.
    let precedings: Vec<f32> = layout
        .sections
        .iter()
        .map(|section| section.constraints.preceding_scroll_extent)
        .collect();
    assert_eq!(precedings, vec![500.0, 300.0, 0.0, 0.0]);
    let spacers: Vec<f32> = layout
        .sections
        .iter()
        .map(|section| section.spacer_offset_px)
        .collect();
    assert_eq!(spacers, vec![0.0, 100.0, 300.0, 600.0]);
}

#[test]
fn centered_without_reverse_content_matches_the_forward_sequence() {
    // Center 0 + anchor 0 degenerates to the forward sequence:
    // identical sections to `layout_sliver_sequence` at offset 250
    // over [100, 500, 200] (the WP-24-12 reference geometry).
    let slivers = box_slivers(&[100.0, 500.0, 200.0]);
    let centered_layout = centered(&slivers, 0, 0.0, 250.0);
    let drefs: Vec<&dyn Sliver> = slivers.iter().map(Box::as_ref).collect();
    let forward = layout_sliver_sequence(
        &drefs,
        AxisDirection::Down,
        ScrollDirection::Forward,
        250.0,
        400.0,
        400.0,
        100.0,
    );
    assert_eq!(centered_layout.sections, forward.sections);
    assert_eq!(
        centered_layout.total_scroll_extent,
        forward.total_scroll_extent
    );
    assert_eq!(centered_layout.corrected_scroll_offset, 250.0);
    assert_eq!(centered_layout.min_scroll_extent_px, 0.0);
    assert_eq!(centered_layout.max_scroll_extent_px, 800.0);
}

/// A box sliver that reports a one-shot correction the first time
/// it lays out in reverse growth.
struct CorrectOnceReverseBox {
    extent_px: f32,
    fired: Arc<AtomicBool>,
}

impl Sliver for CorrectOnceReverseBox {
    fn scroll_extent(&self, _cross_axis_extent: f32) -> f32 {
        self.extent_px
    }

    fn layout(&self, constraints: &SliverConstraints) -> SliverGeometry {
        let mut geometry = standard_box_geometry(constraints, self.extent_px);
        if constraints.growth_direction == GrowthDirection::Reverse
            && !self.fired.swap(true, Ordering::SeqCst)
        {
            geometry.scroll_offset_correction = Some(20.0);
        }
        geometry
    }
}

#[test]
fn centered_reverse_correction_negates_into_pixels() {
    // Flutter: a reverse-pass correction returns `-result` from
    // `_attemptLayout` (`viewport.dart:1852-1854`), so a +20
    // reverse correction moves pixels 0 -> -20 before the
    // successful pass.
    let slivers: Vec<Box<dyn Sliver>> = vec![
        Box::new(CorrectOnceReverseBox {
            extent_px: 100.0,
            fired: Arc::new(AtomicBool::new(false)),
        }),
        Box::new(SliverToBoxAdapter::new(200.0)),
    ];
    let layout = centered(&slivers, 1, 0.5, 0.0);
    assert_eq!(layout.corrected_scroll_offset, -20.0);
    assert_eq!(layout.sections.len(), 2);
    assert_eq!(
        layout.sections[0].constraints.growth_direction,
        GrowthDirection::Reverse
    );
    assert_eq!(layout.min_scroll_extent_px, -100.0);
    assert_eq!(layout.max_scroll_extent_px, 200.0);
}

#[test]
fn centered_pixels_translation_round_trips() {
    // window_start = reverse_total + pixels - anchor * viewport
    // (`viewport.dart:1803-1808` rearranged).
    assert_eq!(centered_pixels_offset(100.0, 300.0, 0.5, 400.0), 0.0);
    assert_eq!(
        window_start_for_centered_pixels(0.0, 300.0, 0.5, 400.0),
        100.0
    );
    assert_eq!(centered_pixels_offset(0.0, 0.0, 0.0, 400.0), 0.0);
    for (window, reverse, anchor) in [(250.0, 300.0, 0.25), (0.0, 600.0, 1.0), (37.5, 12.5, 0.75)] {
        let pixels = centered_pixels_offset(window, reverse, anchor, 400.0);
        assert_eq!(
            window_start_for_centered_pixels(pixels, reverse, anchor, 400.0),
            window
        );
    }
    assert_eq!(sane_sliver_anchor(2.0), 1.0);
    assert_eq!(sane_sliver_anchor(-1.0), 0.0);
    assert_eq!(sane_sliver_anchor(f32::NAN), 0.0);
}

#[test]
fn measured_list_prefix_window_and_anchor_dead_reckoning() {
    // Estimate 50, measured {0: 80, 2: 20}: effective extents
    // [80, 50, 20, 50, 50], prefix [0, 80, 130, 150, 200, 250].
    let list = SliverMeasuredList::new(5, 50.0)
        .with_measured_extent(0, 80.0)
        .with_measured_extent(2, 20.0);
    assert_eq!(list.effective_extents(), vec![80.0, 50.0, 20.0, 50.0, 50.0]);
    assert_eq!(
        list.prefix_extents(),
        vec![0.0, 80.0, 130.0, 150.0, 200.0, 250.0]
    );
    assert_eq!(list.scroll_extent(400.0), 250.0);
    assert_eq!(list.estimated_scroll_extent(), 250.0);
    assert_eq!(list.window_range(90.0, 160.0), 1..4);
    assert_eq!(list.window_range(0.0, 0.0), 0..0);

    // Cache-window anchor at local 90 is item 1 (trailing edge
    // 130); dead-reckoned at the estimate its prefix was 50, now
    // measured 80 — the +30 correction keeps item 1 stationary.
    assert_eq!(list.cache_anchor_index(90.0), Some(1));
    assert_eq!(list.dead_reckoning_correction(1, 50.0), 30.0);
    assert_eq!(list.dead_reckoning_correction(1, 80.0), 0.0);
    // A window past the end anchors on the last item.
    assert_eq!(list.cache_anchor_index(999.0), Some(4));

    // Unmeasured list: pure estimates, zero correction.
    let plain = SliverMeasuredList::new(4, 25.0);
    assert_eq!(plain.estimated_scroll_extent(), 100.0);
    assert_eq!(plain.dead_reckoning_correction(2, 50.0), 0.0);

    // Empty list.
    let empty = SliverMeasuredList::new(0, 50.0);
    assert_eq!(empty.scroll_extent(400.0), 0.0);
    assert_eq!(empty.window_range(0.0, 100.0), 0..0);
    assert_eq!(empty.cache_anchor_index(0.0), None);
    assert_eq!(empty.dead_reckoning_correction(0, 0.0), 0.0);
}

fn text_box(commands: &mut bevy::ecs::system::Commands, parent: Entity) -> Entity {
    UiText::new("box").spawn_into(commands, Some(parent))
}

fn state_of(app: &bevy::app::App, entity: Entity) -> ScrollViewState {
    app.world()
        .entity(entity)
        .get::<ScrollViewState>()
        .unwrap()
        .clone()
}

fn viewport_state_of(app: &bevy::app::App, entity: Entity) -> SliverViewportState {
    app.world()
        .entity(entity)
        .get::<SliverViewportState>()
        .unwrap()
        .clone()
}

fn container_top(app: &bevy::app::App, entity: Entity, section: usize) -> Val {
    let container = viewport_state_of(app, entity).sections[section]
        .container
        .expect("section container");
    app.world().entity(container).get::<Node>().unwrap().top
}

#[test]
fn centered_custom_scroll_view_places_reverse_sections_in_the_spacer() {
    // [A300, B200(center), C300], viewport 400, anchor 0.5.
    // Flutter legal pixels range: min(0, -300 + 200) = -100 ..
    // max(0, 500 - 200) = 300 (`rendering/viewport.dart:1757-1762`).
    // The builder offset is Flutter pixels; pixels 0 maps to
    // spacer window start 300 - 0.5 * 400 = 100 (SCROLL-31).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .anchor(0.5)
            .center_sliver(1)
            .offset_px(0.0)
            .sliver(SliverSection::to_box(300.0, text_box))
            .sliver(SliverSection::to_box(200.0, text_box))
            .sliver(SliverSection::to_box(300.0, text_box))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);

    let viewport = viewport_state_of(&app, root);
    assert_eq!(viewport.center_index, Some(1));
    assert_eq!(viewport.anchor, 0.5);
    let state = state_of(&app, root);
    assert_eq!(state.offset.y, 0.0, "builder offset is Flutter pixels");
    assert_eq!(state.min_extent.y, -100.0);
    assert_eq!(state.content_extent.y, 700.0);
    assert_eq!(state.finite_max_offset().y, 300.0);
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollPosition>()
            .unwrap()
            .0
            .y,
        100.0,
        "painted ScrollPosition is the spacer window start"
    );

    let layout = &viewport.last_layout;
    assert_eq!(layout.min_scroll_extent_px, -300.0);
    assert_eq!(layout.max_scroll_extent_px, 500.0);
    assert_eq!(layout.total_scroll_extent, 800.0);
    let paints: Vec<f32> = layout
        .sections
        .iter()
        .map(|section| section.geometry.paint_extent)
        .collect();
    assert_eq!(paints, vec![200.0, 200.0, 0.0]);
    assert_eq!(
        layout.sections[0].constraints.growth_direction,
        GrowthDirection::Reverse
    );

    // Spacer placement follows original order regardless of
    // growth: A at 0, the center B at 300, C at 500.
    assert_eq!(container_top(&app, root, 0), Val::Px(0.0));
    assert_eq!(container_top(&app, root, 1), Val::Px(300.0));
    assert_eq!(container_top(&app, root, 2), Val::Px(500.0));

    // Jump to Flutter pixels -100 (window start 0): the whole
    // reverse section paints, the center clips to 100.
    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, -100.0)));
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(state_of(&app, root).offset.y, -100.0);
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollPosition>()
            .unwrap()
            .0
            .y,
        0.0
    );
    let layout = &viewport_state_of(&app, root).last_layout;
    let paints: Vec<f32> = layout
        .sections
        .iter()
        .map(|section| section.geometry.paint_extent)
        .collect();
    assert_eq!(paints, vec![300.0, 100.0, 0.0]);
    assert_eq!(layout.corrected_scroll_offset, -100.0);
}

/// Factory for measured-list tests: spawns a node whose height is
/// read from the shared cell at spawn time (the test changes it
/// between phases; already-materialized items keep their size).
fn measured_factory(
    height_cell: Arc<Mutex<f32>>,
) -> impl Fn(usize, &mut bevy::ecs::system::Commands, Entity) -> Entity + Send + Sync + 'static {
    move |_index, commands, parent| {
        let height = *height_cell.lock().unwrap();
        let entity = commands
            .spawn(Node {
                height: Val::Px(height),
                width: Val::Px(120.0),
                ..Default::default()
            })
            .id();
        commands.entity(parent).add_child(entity);
        entity
    }
}

fn settle(app: &mut bevy::app::App, frames: usize) {
    for _ in 0..frames {
        tick(app, 0.01);
    }
}

#[test]
fn measured_list_harvests_laid_out_extents_into_the_total() {
    // 20 items estimated at 50, actually laid out at 80: after
    // harvest the total dead-reckons to 6 * 80 + 14 * 50 = 1180
    // (only the spawn window's items were measurable first), and
    // placements use the measured prefix.
    let mut app = test_app_with_ui();
    let height = Arc::new(Mutex::new(80.0));
    let root = {
        let mut commands = app.world_mut().commands();
        // Fixed root size so the measured viewport stays 200
        // (an auto-sized root would grow with the spacer).
        let mut view = CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 200.0))
            .cache_extent_px(100.0)
            .sliver(SliverSection::measured_list(
                20,
                50.0,
                measured_factory(Arc::clone(&height)),
            ));
        view.style_mut().width = Val::Px(400.0);
        view.style_mut().height = Val::Px(200.0);
        view.spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 8);

    let state = state_of(&app, root);
    assert_eq!(state.content_extent.y, 1180.0);

    let viewport = viewport_state_of(&app, root);
    let runtime = &viewport.sections[0];
    assert_eq!(runtime.measured_item_extents_px.len(), 6);
    assert!(
        runtime
            .measured_item_extents_px
            .values()
            .all(|extent| *extent == 80.0)
    );

    // Window under the effective extents: items 0..4 (item 3 ends
    // at 320, past the cache end 300; item 4 starts there).
    let mut indices: Vec<usize> = runtime.materialized.keys().copied().collect();
    indices.sort_unstable();
    assert_eq!(indices, vec![0, 1, 2, 3]);

    let item3 = runtime.materialized[&3];
    let position = app
        .world()
        .entity(item3)
        .get::<bevy_ui_foundation::scroll::SliverItemPosition>()
        .copied()
        .unwrap();
    assert_eq!(position.main_offset_px, 240.0);
    assert_eq!(position.main_extent_px, 80.0);
    assert!(position.measure_main_axis);
    // The factory size survived the position pass (not forced to
    // the estimate).
    assert_eq!(
        app.world().entity(item3).get::<Node>().unwrap().height,
        Val::Px(80.0)
    );
}

#[test]
fn measured_list_cache_anchor_correction_keeps_the_anchor_stationary() {
    // Phase 1 (height 20): settle at 0, then jump to 300 and
    // settle — the cache anchor becomes item 12 (smallest
    // materialized) at prefix 240. Phase 2 (height 40): jump back
    // to 200 so items 7..11 materialize at 40; their measurement
    // moves item 12's prefix 240 -> 340, and the dead-reckoning
    // correction shifts the offset 200 -> 300 so item 12 keeps
    // viewport position 40 (Flutter's leading-child correction,
    // `sliver_list.dart:158`).
    let mut app = test_app_with_ui();
    let height = Arc::new(Mutex::new(20.0));
    let root = {
        let mut commands = app.world_mut().commands();
        let mut view = CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 200.0))
            .cache_extent_px(50.0)
            .sliver(SliverSection::measured_list(
                40,
                50.0,
                measured_factory(Arc::clone(&height)),
            ));
        view.style_mut().width = Val::Px(400.0);
        view.style_mut().height = Val::Px(200.0);
        view.spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 10);
    assert_eq!(state_of(&app, root).content_extent.y, 1610.0);

    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 300.0)));
    settle(&mut app, 10);
    assert_eq!(state_of(&app, root).offset.y, 300.0);
    let viewport = viewport_state_of(&app, root);
    assert_eq!(viewport.sections[0].measure_anchor_index, Some(12));
    assert_eq!(viewport.sections[0].measure_anchor_prefix_px, 240.0);

    *height.lock().unwrap() = 40.0;
    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 200.0)));
    settle(&mut app, 8);

    // The correction landed exactly once: offset 300, item 12
    // (still its phase-1 entity, measured 20) at prefix 340.
    assert_eq!(state_of(&app, root).offset.y, 300.0);
    let viewport = viewport_state_of(&app, root);
    let runtime = &viewport.sections[0];
    assert_eq!(runtime.measured_item_extents_px[&7], 40.0);
    assert_eq!(runtime.measured_item_extents_px[&12], 20.0);
    let item12 = runtime.materialized[&12];
    let position = app
        .world()
        .entity(item12)
        .get::<bevy_ui_foundation::scroll::SliverItemPosition>()
        .copied()
        .unwrap();
    assert_eq!(position.main_offset_px, 340.0);
    // Viewport position unchanged across the correction.
    assert_eq!(
        position.main_offset_px - state_of(&app, root).offset.y,
        40.0
    );
    // Total: 7*20 (0..7) + 5*40 (7..12) + 16*20 (12..28 measured)
    // + 12*50 (28..40 estimated) = 1260.
    assert_eq!(state_of(&app, root).content_extent.y, 1260.0);
}

#[test]
fn measured_list_shrink_drops_cache_entries_and_grow_remeasures() {
    // Issue #60: the measured-extent cache must drop entries at or
    // beyond the current item count when the list shrinks (so the
    // per-refresh cost tracks the live list, not every item ever
    // scrolled through), keep entries for surviving items, measure
    // regrown items anew, and re-measure items resized in place.
    let mut app = test_app_with_ui();
    let height = Arc::new(Mutex::new(80.0));
    let root = {
        let mut commands = app.world_mut().commands();
        let mut view = CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 200.0))
            .cache_extent_px(100.0)
            .sliver(SliverSection::measured_list(
                20,
                50.0,
                measured_factory(Arc::clone(&height)),
            ));
        view.style_mut().width = Val::Px(400.0);
        view.style_mut().height = Val::Px(200.0);
        view.spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 8);
    // Same settled state as
    // `measured_list_harvests_laid_out_extents_into_the_total`:
    // the spawn window harvested items 0..6 at 80.
    assert_eq!(
        viewport_state_of(&app, root).sections[0]
            .measured_item_extents_px
            .len(),
        6
    );

    // Shrink 20 -> 2 items: entries >= 2 must be dropped, the
    // survivors keep their measured extents, and the scroll
    // offset (anchor item 0 at prefix 0) does not move.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<SliverSections>()
        .unwrap()
        .sections = vec![SliverSection::measured_list(
        2,
        50.0,
        measured_factory(Arc::clone(&height)),
    )];
    settle(&mut app, 8);
    let viewport = viewport_state_of(&app, root);
    let runtime = &viewport.sections[0];
    assert_eq!(runtime.measured_item_extents_px.len(), 2);
    assert_eq!(runtime.measured_item_extents_px[&0], 80.0);
    assert_eq!(runtime.measured_item_extents_px[&1], 80.0);
    // Total extent 2*80 = 160 is below the 200px viewport, so the
    // max pixels offset is 0 and the content extent is the viewport.
    assert_eq!(state_of(&app, root).content_extent.y, 200.0);
    assert_eq!(state_of(&app, root).offset.y, 0.0);

    // Grow back 2 -> 20 with a new factory height: survivors keep
    // their phase-1 measurements (still materialized at 80), while
    // regrown items measure anew at 30 instead of resurrecting the
    // dropped 80s. Settled total: 2*80 + 5*30 (items 2..7 inside
    // the 300px cache window) + 13*50 estimated = 960.
    *height.lock().unwrap() = 30.0;
    app.world_mut()
        .entity_mut(root)
        .get_mut::<SliverSections>()
        .unwrap()
        .sections = vec![SliverSection::measured_list(
        20,
        50.0,
        measured_factory(Arc::clone(&height)),
    )];
    settle(&mut app, 12);
    let viewport = viewport_state_of(&app, root);
    let runtime = &viewport.sections[0];
    assert!(
        runtime
            .measured_item_extents_px
            .keys()
            .all(|index| *index < 20)
    );
    assert_eq!(runtime.measured_item_extents_px[&0], 80.0);
    assert_eq!(runtime.measured_item_extents_px[&1], 80.0);
    assert_eq!(runtime.measured_item_extents_px[&2], 30.0);
    assert_eq!(state_of(&app, root).content_extent.y, 960.0);

    // An item resized in place is re-measured on the next harvest.
    let item0 = runtime.materialized[&0];
    app.world_mut()
        .entity_mut(item0)
        .get_mut::<Node>()
        .unwrap()
        .height = Val::Px(60.0);
    settle(&mut app, 6);
    let viewport = viewport_state_of(&app, root);
    assert_eq!(viewport.sections[0].measured_item_extents_px[&0], 60.0);
}

#[test]
fn measured_list_keeps_its_offsets_while_idle() {
    let mut app = test_app_with_ui();
    let height = Arc::new(Mutex::new(80.0));
    let root = {
        let mut commands = app.world_mut().commands();
        let mut view = CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 200.0))
            .cache_extent_px(100.0)
            .sliver(SliverSection::measured_list(
                20,
                50.0,
                measured_factory(Arc::clone(&height)),
            ));
        view.style_mut().width = Val::Px(400.0);
        view.style_mut().height = Val::Px(200.0);
        view.spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 8);
    let extents = |app: &bevy::app::App| {
        viewport_state_of(app, root).sections[0]
            .effective_item_extents_px
            .clone()
            .unwrap()
    };
    let before = extents(&app);
    settle(&mut app, 3);
    assert!(Arc::ptr_eq(&before, &extents(&app)), "rebuilt while idle");

    // Another measured size updates the offsets.
    let item = viewport_state_of(&app, root).sections[0].materialized[&0];
    app.world_mut().get_mut::<Node>(item).unwrap().height = Val::Px(100.0);
    settle(&mut app, 3);
    assert_eq!(extents(&app).start_px(1), 100.0);
}

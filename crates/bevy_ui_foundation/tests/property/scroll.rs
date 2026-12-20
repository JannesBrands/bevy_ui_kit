//! Property tests for pure scroll logic: offset clamping, page snapping,
//! fixed-extent virtualization bounds, and two-dimensional grid layout.

use bevy::math::Vec2;
use bevy_ui_foundation::scroll::{
    PageSnap, ScrollAxis, ScrollPhysics, ScrollViewState, TwoDimensionalGridDelegate,
    TwoDimensionalLayoutQuery, TwoDimensionalViewportDelegate, VirtualListState,
};
use proptest::prelude::*;
use std::collections::HashSet;

fn any_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::NAN),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(f32::MIN_POSITIVE),
        Just(f32::from_bits(1)),
        Just(f32::from_bits(0x007f_ffff)),
        Just(-f32::from_bits(1)),
        Just(f32::MIN),
        Just(f32::MAX),
        -1.0e12_f32..1.0e12_f32,
        -1.0_f32..1.0_f32,
    ]
}

fn finite_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(f32::MIN_POSITIVE),
        Just(f32::from_bits(1)),
        Just(f32::from_bits(0x007f_ffff)),
        Just(-f32::from_bits(1)),
        Just(f32::MIN),
        Just(f32::MAX),
        -1.0e12_f32..1.0e12_f32,
        -1.0_f32..1.0_f32,
    ]
}

fn nonfinite_f32() -> impl Strategy<Value = f32> {
    prop::sample::select(vec![f32::NAN, f32::INFINITY, f32::NEG_INFINITY])
}

fn any_vec2() -> impl Strategy<Value = Vec2> {
    (any_f32(), any_f32()).prop_map(|(x, y)| Vec2::new(x, y))
}

fn finite_vec2() -> impl Strategy<Value = Vec2> {
    (finite_f32(), finite_f32()).prop_map(|(x, y)| Vec2::new(x, y))
}

fn any_axis() -> impl Strategy<Value = ScrollAxis> {
    prop::sample::select(vec![
        ScrollAxis::Vertical,
        ScrollAxis::Horizontal,
        ScrollAxis::Both,
    ])
}

fn any_physics() -> impl Strategy<Value = ScrollPhysics> {
    prop::sample::select(vec![
        ScrollPhysics::Clamping,
        ScrollPhysics::Bouncing,
        ScrollPhysics::NeverScrollable,
    ])
}

fn any_count() -> impl Strategy<Value = usize> {
    prop_oneof![
        Just(0usize),
        Just(1usize),
        Just(usize::MAX),
        0usize..=10_000usize,
    ]
}

fn extreme_count() -> impl Strategy<Value = usize> {
    prop_oneof![Just(0usize), Just(1usize), Just(usize::MAX),]
}

fn grid_count() -> impl Strategy<Value = usize> {
    prop_oneof![Just(0usize), Just(1usize), 0usize..=24usize,]
}

fn offset_is_bounded_sane(value: f32, max_scroll: f32) -> bool {
    if value.is_nan() || value < 0.0 {
        return false;
    }
    if max_scroll.is_nan()
        || max_scroll < 0.0
        || (max_scroll.is_infinite() && max_scroll.is_sign_negative())
    {
        let magnitude = value.to_bits() & 0x7fff_ffff;
        return magnitude == 0;
    }
    if max_scroll.is_finite() {
        return value.is_finite() && value <= max_scroll;
    }
    true
}

proptest! {
    #[test]
    fn scroll_state_clamp_is_finite_ordered_and_idempotent(
        axis in any_axis(),
        viewport in any_vec2(),
        content in any_vec2(),
        min_extent in any_vec2(),
        offset in any_vec2(),
    ) {
        let mut state = ScrollViewState::default();
        state.axis = axis;
        state.min_extent = min_extent;
        state.set_extents(viewport, content);

        let min = state.finite_min_offset();
        let max = state.finite_max_offset();
        prop_assert!(min.x <= max.x, "min={min:?} max={max:?}");
        prop_assert!(min.y <= max.y, "min={min:?} max={max:?}");

        let measured_x =
            state.measured_extents.viewport_x && state.measured_extents.content_x;
        let measured_y =
            state.measured_extents.viewport_y && state.measured_extents.content_y;
        let sanitized_x = if offset.x.is_finite() { offset.x } else { 0.0 };
        let sanitized_y = if offset.y.is_finite() { offset.y } else { 0.0 };

        let once = state.clamped_offset(offset);
        prop_assert!(once.x.is_finite() && once.y.is_finite(), "once={once:?}");
        if measured_x {
            prop_assert!(once.x >= min.x && once.x <= max.x, "once={once:?} min={min:?} max={max:?}");
        } else {
            prop_assert_eq!(once.x.to_bits(), sanitized_x.to_bits());
        }
        if measured_y {
            prop_assert!(once.y >= min.y && once.y <= max.y, "once={once:?} min={min:?} max={max:?}");
        } else {
            prop_assert_eq!(once.y.to_bits(), sanitized_y.to_bits());
        }

        let twice = state.clamped_offset(once);
        prop_assert_eq!(
            once.to_array().map(f32::to_bits),
            twice.to_array().map(f32::to_bits)
        );

        state.offset = offset;
        state.clamp_offset();
        prop_assert_eq!(
            state.offset.to_array().map(f32::to_bits),
            once.to_array().map(f32::to_bits)
        );
        state.clamp_offset();
        prop_assert_eq!(
            state.offset.to_array().map(f32::to_bits),
            once.to_array().map(f32::to_bits)
        );
    }

    #[test]
    fn selection_edge_scroll_is_total_and_clamped_when_allowed(
        axis in any_axis(),
        physics in any_physics(),
        allow in any::<bool>(),
        viewport in any_vec2(),
        content in any_vec2(),
        min_extent in any_vec2(),
        offset in finite_vec2(),
        delta in any_vec2(),
    ) {
        let mut state = ScrollViewState::default();
        state.axis = axis;
        state.physics = physics;
        state.allow_selection_edge_scrolling = allow;
        state.min_extent = min_extent;
        state.set_extents(viewport, content);
        state.offset = offset;

        let before = state.offset.to_array().map(f32::to_bits);
        let should_accept = state.should_accept_user_offset();
        let delta_finite = delta.x.is_finite() && delta.y.is_finite();
        let result = state.apply_selection_edge_scroll(delta);

        if !allow || !delta_finite || !should_accept {
            prop_assert!(result.is_zero(), "result={result:?}");
            prop_assert_eq!(state.offset.to_array().map(f32::to_bits), before);
        }
        if allow && delta_finite && should_accept && physics == ScrollPhysics::Clamping {
            let min = state.finite_min_offset();
            let max = state.finite_max_offset();
            let measured_x =
                state.measured_extents.viewport_x && state.measured_extents.content_x;
            let measured_y =
                state.measured_extents.viewport_y && state.measured_extents.content_y;
            prop_assert!(!state.offset.x.is_nan() && !state.offset.y.is_nan());
            if max.x.is_finite() {
                prop_assert!(state.offset.x.is_finite());
            }
            if max.y.is_finite() {
                prop_assert!(state.offset.y.is_finite());
            }
            if measured_x {
                prop_assert!(state.offset.x >= min.x && state.offset.x <= max.x);
            }
            if measured_y {
                prop_assert!(state.offset.y >= min.y && state.offset.y <= max.y);
            }
        }
    }

    #[test]
    fn page_snap_offset_helpers_are_total_and_bounded(
        page_extent in any_f32(),
        viewport_main in any_f32(),
        offset in any_f32(),
        page in any_f32(),
        max_scroll in any_f32(),
        velocity in any_f32(),
    ) {
        let snap = PageSnap::new(page_extent);

        let extent = snap.resolved_page_extent(viewport_main);
        prop_assert!(extent.is_finite() && extent >= 0.0, "extent={extent}");
        let initial = snap.initial_page_offset(viewport_main);
        prop_assert!(initial.is_finite() && initial >= 0.0, "initial={initial}");

        let page_value = snap.page_for_offset(offset, viewport_main);
        prop_assert!(!page_value.is_nan() && page_value >= 0.0, "page={page_value}");

        let offset_for = snap.offset_for_page(page, viewport_main, max_scroll);
        prop_assert!(
            offset_is_bounded_sane(offset_for, max_scroll),
            "offset_for={offset_for} max_scroll={max_scroll}"
        );
        let nearest = snap.nearest_page_offset(offset, viewport_main, max_scroll);
        prop_assert!(
            offset_is_bounded_sane(nearest, max_scroll),
            "nearest={nearest} max_scroll={max_scroll}"
        );
        let next = snap.next_page_offset(offset, viewport_main, max_scroll);
        prop_assert!(
            offset_is_bounded_sane(next, max_scroll),
            "next={next} max_scroll={max_scroll}"
        );
        let previous = snap.previous_page_offset(offset, viewport_main, max_scroll);
        prop_assert!(
            offset_is_bounded_sane(previous, max_scroll),
            "previous={previous} max_scroll={max_scroll}"
        );
        let target = snap.ballistic_target_offset(offset, viewport_main, max_scroll, velocity);
        prop_assert!(
            offset_is_bounded_sane(target, max_scroll),
            "target={target} max_scroll={max_scroll}"
        );

        let defers = snap.defers_to_parent_ballistics(offset, max_scroll, velocity);
        if defers {
            prop_assert!(offset.is_finite() && velocity.is_finite());
        }
        let disabled = snap.with_enabled(false);
        prop_assert!(!disabled.defers_to_parent_ballistics(offset, max_scroll, velocity));
    }

    #[test]
    fn page_snap_builder_ignores_invalid_viewport_fraction(fraction in any_f32()) {
        let snap = PageSnap::from_viewport().with_viewport_fraction(fraction);
        let expected = if fraction.is_finite() && fraction > 0.0 {
            fraction
        } else {
            1.0
        };
        prop_assert_eq!(snap.viewport_fraction.to_bits(), expected.to_bits());
    }

    #[test]
    fn page_snap_step_preserves_offset_without_range_or_when_disabled(
        page_extent in any_f32(),
        enabled in any::<bool>(),
        dt in any_f32(),
        offset in any_f32(),
        viewport in any_f32(),
        max_scroll in any_f32(),
        velocity in any_f32(),
        reduced_motion in any::<bool>(),
    ) {
        let mut snap = PageSnap::new(page_extent).with_enabled(enabled);
        let extent = snap.resolved_page_extent(viewport);
        let no_range = max_scroll.is_nan() || max_scroll <= 0.0;
        let out = snap.step_with_velocity(
            dt,
            offset,
            viewport,
            max_scroll,
            velocity,
            reduced_motion,
        );
        if !enabled || extent.is_nan() || extent <= 0.0 || no_range {
            let same_offset = if offset.is_nan() {
                out.is_nan()
            } else {
                out.to_bits() == offset.to_bits()
            };
            prop_assert!(same_offset, "out={out} offset={offset}");
        }
    }

    #[test]
    fn page_snap_step_is_finite_for_bounded_metrics(
        page_extent in prop_oneof![Just(0.0_f32), 0.0_f32..=500.0_f32],
        viewport in 1.0_f32..=2_000.0_f32,
        max_scroll in 0.0_f32..=5_000.0_f32,
        offset in -1_000.0_f32..=6_000.0_f32,
        velocity in -100_000.0_f32..=100_000.0_f32,
        dt in 0.0_f32..=0.25_f32,
        reduced_motion in any::<bool>(),
        initial_page in prop::option::of(-20.0_f32..=20.0_f32),
    ) {
        let mut snap = PageSnap::new(page_extent);
        if let Some(page) = initial_page {
            snap = snap.with_initial_page(page);
        }
        let out = snap.step_with_velocity(
            dt,
            offset,
            viewport,
            max_scroll,
            velocity,
            reduced_motion,
        );
        prop_assert!(out.is_finite(), "out={out}");
        if let Some(target) = snap.snapping_target() {
            prop_assert!(target.is_finite(), "target={target}");
            prop_assert!(target >= 0.0 && target <= max_scroll, "target={target} max_scroll={max_scroll}");
        }
    }

    #[test]
    fn virtual_list_offset_clamp_is_finite_bounded_and_idempotent(
        total_count in any_count(),
        item_extent_px in any_f32(),
        viewport_extent_px in any_f32(),
        scroll_offset_px in any_f32(),
        allow_overscroll in any::<bool>(),
    ) {
        let mut state = VirtualListState::new(total_count, 1.0, 0.0);
        state.item_extent_px = item_extent_px;
        state.viewport_extent_px = viewport_extent_px;
        state.scroll_offset_px = scroll_offset_px;
        state.allow_overscroll = allow_overscroll;

        let max_scroll = state.max_scroll();
        prop_assert!(!max_scroll.is_nan());
        prop_assert!(max_scroll >= 0.0);

        state.set_total_count(total_count);
        let after = state.scroll_offset_px;
        prop_assert!(after.is_finite(), "after={after}");
        if allow_overscroll {
            if scroll_offset_px.is_finite() {
                prop_assert_eq!(after.to_bits(), scroll_offset_px.to_bits());
            } else {
                prop_assert_eq!(after.to_bits(), 0.0_f32.to_bits());
            }
        } else {
            prop_assert!(after >= 0.0 && after <= max_scroll);
        }

        state.set_total_count(total_count);
        prop_assert_eq!(state.scroll_offset_px.to_bits(), after.to_bits());
    }

    #[test]
    fn virtual_list_inverted_extents_clamp_to_zero(
        total_count in 0usize..=1_000usize,
        item_extent_px in 1.0_f32..=1_000.0_f32,
        viewport_extra_px in 0.0_f32..=1_000.0_f32,
        scroll_offset_px in any_f32(),
    ) {
        let mut state = VirtualListState::new(total_count, item_extent_px, 0.0);
        let content = state.max_scroll();
        state.viewport_extent_px = content + viewport_extra_px;
        state.scroll_offset_px = scroll_offset_px;
        state.set_total_count(total_count);
        let magnitude = state.scroll_offset_px.to_bits() & 0x7fff_ffff;
        prop_assert_eq!(magnitude, 0);
    }

    #[test]
    fn two_dimensional_grid_layout_plans_valid_finite_geometry(
        columns in grid_count(),
        rows in grid_count(),
        cell_x in any_f32(),
        cell_y in any_f32(),
        spacing_x in any_f32(),
        spacing_y in any_f32(),
        viewport_x in any_f32(),
        viewport_y in any_f32(),
        scroll_x in any_f32(),
        scroll_y in any_f32(),
        cache_x in any_f32(),
        cache_y in any_f32(),
    ) {
        let delegate = TwoDimensionalGridDelegate::new(columns, rows, Vec2::new(cell_x, cell_y))
            .with_spacing(Vec2::new(spacing_x, spacing_y));
        let query = TwoDimensionalLayoutQuery {
            viewport_extent_px: Vec2::new(viewport_x, viewport_y),
            scroll_offset_px: Vec2::new(scroll_x, scroll_y),
            cache_extent_px: Vec2::new(cache_x, cache_y),
        };
        let layout = delegate.layout(&query);

        let content = layout.content_extent_px;
        prop_assert!(!content.x.is_nan() && !content.y.is_nan());
        prop_assert!(content.x >= 0.0 && content.y >= 0.0);

        let degenerate = columns == 0
            || rows == 0
            || !cell_x.is_finite()
            || cell_x <= 0.0
            || !cell_y.is_finite()
            || cell_y <= 0.0;
        let nonfinite_query = !scroll_x.is_finite()
            || !scroll_y.is_finite()
            || !viewport_x.is_finite()
            || !viewport_y.is_finite();
        if degenerate || nonfinite_query {
            prop_assert!(
                layout.children.is_empty(),
                "columns={columns} rows={rows} cell=({cell_x},{cell_y}) query={query:?}"
            );
        }

        prop_assert!(layout.children.len() <= columns.saturating_mul(rows));
        let mut seen = HashSet::new();
        for child in &layout.children {
            prop_assert!(child.vicinity.x_index < columns);
            prop_assert!(child.vicinity.y_index < rows);
            prop_assert!(
                seen.insert(child.vicinity),
                "duplicate vicinity {:?}",
                child.vicinity
            );
            prop_assert!(child.size_px.x.is_finite() && child.size_px.y.is_finite());
            prop_assert!(child.size_px.x > 0.0 && child.size_px.y > 0.0);
            prop_assert!(
                child.layout_offset_px.x.is_finite() && child.layout_offset_px.y.is_finite(),
                "child={child:?}"
            );
        }
    }

    #[test]
    fn two_dimensional_grid_layout_is_empty_for_nonfinite_queries_with_extreme_counts(
        columns in extreme_count(),
        rows in extreme_count(),
        cell_x in any_f32(),
        cell_y in any_f32(),
        nonfinite_axis in any::<bool>(),
        bad_x in nonfinite_f32(),
        bad_y in nonfinite_f32(),
    ) {
        let cell = Vec2::new(cell_x, cell_y);
        let delegate = TwoDimensionalGridDelegate::new(columns, rows, cell);
        let extent = delegate.content_extent_px();
        prop_assert!(!extent.x.is_nan() && !extent.y.is_nan());
        prop_assert!(extent.x >= 0.0 && extent.y >= 0.0);

        let query = if nonfinite_axis {
            TwoDimensionalLayoutQuery {
                viewport_extent_px: Vec2::new(bad_x, bad_y),
                scroll_offset_px: Vec2::ZERO,
                cache_extent_px: Vec2::new(100.0, 100.0),
            }
        } else {
            TwoDimensionalLayoutQuery {
                viewport_extent_px: Vec2::new(500.0, 500.0),
                scroll_offset_px: Vec2::new(bad_x, bad_y),
                cache_extent_px: Vec2::new(100.0, 100.0),
            }
        };
        let layout = delegate.layout(&query);
        prop_assert!(layout.children.is_empty());
        let content = layout.content_extent_px;
        prop_assert!(!content.x.is_nan() && !content.y.is_nan());
    }
}

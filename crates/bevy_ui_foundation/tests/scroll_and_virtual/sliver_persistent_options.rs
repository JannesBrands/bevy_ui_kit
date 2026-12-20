//! SCROLL-02 tests: persistent-header stretch, snap,
//! show-on-screen configuration and factory rebuild lifecycle
//! (Flutter `rendering/sliver_persistent_header.dart:25-112,255-260,
//! 487-505,626-691,700-761`).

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
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::Val;
use bevy_ui_foundation::motion::EasingCurve;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    DEFAULT_SNAP_DURATION_SECS, DEFAULT_STRETCH_TRIGGER_OFFSET_PX, FloatingHeaderSnapConfiguration,
    FloatingHeaderState, OverScrollHeaderStretchConfiguration, PersistentHeaderMode,
    PersistentHeaderShowOnScreenConfiguration, ScrollDirection, ScrollPhysics, ScrollTo,
    ScrollViewState, SliverConstraints, SliverHeaderBuildInputs, SliverHeaderOptions,
    SliverPersistentHeader, SliverSection, SliverViewportState, advance_stretch_trigger,
};

use super::common::{scroll_test_app, tick};
use super::{hover, send_wheel};

fn text_item(index: usize, commands: &mut bevy::ecs::system::Commands, parent: Entity) -> Entity {
    UiText::new(format!("Item {index}")).spawn_into(commands, Some(parent))
}

fn header_item(
    shrink_offset: f32,
    overlaps_content: bool,
    commands: &mut bevy::ecs::system::Commands,
    parent: Entity,
) -> Entity {
    UiText::new(format!("hdr {shrink_offset} {overlaps_content}"))
        .spawn_into(commands, Some(parent))
}

fn viewport_state_of(app: &bevy::app::App, entity: Entity) -> SliverViewportState {
    app.world()
        .entity(entity)
        .get::<SliverViewportState>()
        .unwrap()
        .clone()
}

fn constraints_with_overlap(scroll_offset: f32, overlap: f32) -> SliverConstraints {
    let mut constraints = SliverConstraints::default();
    constraints.scroll_offset = scroll_offset;
    constraints.overlap = overlap;
    constraints.remaining_paint_extent = 400.0;
    constraints.cross_axis_extent = 600.0;
    constraints.viewport_main_axis_extent = 400.0;
    constraints
}

#[test]
fn stretch_layout_expands_child_and_max_paint_extent_only_at_leading_edge() {
    // Flutter layoutChild: stretchOffset = overlap.abs() when
    // scrollOffset == 0; updateGeometry adds overlap.abs() to
    // maxPaintExtent and pins childMainAxisPosition to zero while
    // stretched (sliver_persistent_header.dart:244-253,369-380,
    // 436-447).
    let plain = SliverPersistentHeader::pinned(50.0, 100.0);
    let stretched = SliverPersistentHeader::pinned(50.0, 100.0).with_stretch(true);
    assert_eq!(stretched.mode(), PersistentHeaderMode::Pinned);

    let overlap = constraints_with_overlap(0.0, -30.0);
    let without = plain.layout_header(&overlap);
    assert_eq!(without.stretch_offset_px, 0.0);
    assert_eq!(without.child_extent_px, 100.0);
    assert_eq!(without.geometry.max_paint_extent, 100.0);
    assert_eq!(without.geometry.paint_origin, -30.0);

    let with = stretched.layout_header(&overlap);
    assert_eq!(with.stretch_offset_px, 30.0);
    assert_eq!(with.child_extent_px, 130.0);
    assert_eq!(with.geometry.max_paint_extent, 130.0);
    assert_eq!(with.geometry.paint_extent, 130.0);
    assert_eq!(with.geometry.paint_origin, -30.0);
    assert!(with.geometry.is_valid());

    // Scrolling header at scrollOffset 0 stretches and pins child
    // position to zero; away from the leading edge the child stops
    // growing while the geometry stretch remains.
    let scrolling = SliverPersistentHeader::new(50.0, 100.0).with_stretch(true);
    let at_edge = scrolling.layout_header(&constraints_with_overlap(0.0, -25.0));
    assert_eq!(at_edge.child_extent_px, 125.0);
    assert_eq!(at_edge.geometry.max_paint_extent, 125.0);
    assert_eq!(at_edge.child_main_axis_position_px, 0.0);
    let scrolled = scrolling.layout_header(&constraints_with_overlap(60.0, -25.0));
    assert_eq!(scrolled.child_extent_px, 50.0, "base child shrink only");
    assert_eq!(scrolled.geometry.max_paint_extent, 125.0);
    assert_eq!(scrolled.stretch_offset_px, 25.0);

    // Floating and floating-pinned modes carry the same stretch.
    let floating = SliverPersistentHeader::floating(50.0, 100.0).with_stretch(true);
    let floating_layout = floating.layout_resolved(&overlap, 0.0);
    assert_eq!(floating_layout.child_extent_px, 130.0);
    assert_eq!(floating_layout.geometry.max_paint_extent, 130.0);
    let floating_pinned = SliverPersistentHeader::floating_pinned(50.0, 100.0).with_stretch(true);
    let pinned_layout = floating_pinned.layout_resolved(&overlap, 0.0);
    assert_eq!(pinned_layout.child_extent_px, 130.0);
    assert_eq!(pinned_layout.geometry.max_paint_extent, 130.0);
}

#[test]
fn stretch_trigger_crosses_threshold_once_per_upward_crossing() {
    // Defaults mirror OverScrollHeaderStretchConfiguration
    // (stretchTriggerOffset 100, no callback).
    let bare = OverScrollHeaderStretchConfiguration::new();
    assert_eq!(
        bare.sanitized_trigger_offset(),
        DEFAULT_STRETCH_TRIGGER_OFFSET_PX
    );
    assert!(!bare.crosses_trigger(0.0, 200.0));

    let fires = Arc::new(AtomicUsize::new(0));
    let fires_for_callback = Arc::clone(&fires);
    let config = OverScrollHeaderStretchConfiguration::with_trigger_offset(100.0)
        .with_on_stretch_trigger(move || {
            fires_for_callback.fetch_add(1, Ordering::SeqCst);
        });
    let mut previous = 0.0;
    for current in [40.0, 80.0, 120.0, 140.0, 160.0] {
        previous = advance_stretch_trigger(&config, previous, current);
    }
    assert_eq!(fires.load(Ordering::SeqCst), 1, "fires once at crossing");
    // Retreat below the threshold and cross again: fires again.
    previous = advance_stretch_trigger(&config, previous, 60.0);
    let _ = advance_stretch_trigger(&config, previous, 105.0);
    assert_eq!(fires.load(Ordering::SeqCst), 2);

    // Non-finite and negative offsets sanitise to default / zero.
    assert_eq!(
        OverScrollHeaderStretchConfiguration::with_trigger_offset(f32::NAN)
            .sanitized_trigger_offset(),
        DEFAULT_STRETCH_TRIGGER_OFFSET_PX
    );
    assert_eq!(
        OverScrollHeaderStretchConfiguration::with_trigger_offset(-5.0).sanitized_trigger_offset(),
        0.0
    );
}

#[test]
fn snap_animation_honours_direction_curve_duration_and_hold() {
    // Defaults: Curves.ease over 300 ms
    // (FloatingHeaderSnapConfiguration, sliver_persistent_header.dart:
    // 487-498).
    let default_snap = FloatingHeaderSnapConfiguration::new();
    assert_eq!(default_snap.duration_secs, DEFAULT_SNAP_DURATION_SECS);
    assert_eq!(default_snap.curve, EasingCurve::Ease);
    assert_eq!(
        FloatingHeaderSnapConfiguration::new()
            .with_duration_secs(f32::NAN)
            .sanitized_duration_secs(),
        DEFAULT_SNAP_DURATION_SECS
    );

    let snap = FloatingHeaderSnapConfiguration::new()
        .with_duration_secs(0.3)
        .with_curve(EasingCurve::Linear);
    let mut state = FloatingHeaderState::new();
    // First active frame seeds the history at the actual offset.
    let effective = state.advance_scroll_frame(
        60.0,
        ScrollDirection::Reverse,
        100.0,
        true,
        0.016,
        Some(snap),
    );
    assert_eq!(effective, 60.0);
    assert!(!state.snap_active());

    // Scroll stops in the reverse (hide) direction: snap toward
    // maxExtent.
    let effective =
        state.advance_scroll_frame(60.0, ScrollDirection::Idle, 100.0, false, 0.0, Some(snap));
    assert!(state.snap_active());
    assert_eq!(state.snap_target_px(), Some(100.0));
    assert_eq!(effective, 60.0);

    // Halfway through the linear tween: 40px of the 40px distance.
    let effective =
        state.advance_scroll_frame(60.0, ScrollDirection::Idle, 100.0, false, 0.15, Some(snap));
    assert!(
        (effective - 80.0).abs() < 1e-4,
        "halfway linear, got {effective}"
    );
    let effective =
        state.advance_scroll_frame(60.0, ScrollDirection::Idle, 100.0, false, 0.15, Some(snap));
    assert_eq!(effective, 100.0);
    assert!(!state.snap_active());
    assert!(state.snap_holding());

    // The completed snap holds its target while the actual offset
    // is unchanged.
    let held =
        state.advance_scroll_frame(60.0, ScrollDirection::Idle, 100.0, false, 0.5, Some(snap));
    assert_eq!(held, 100.0);

    // Scrolling resumes: snap stops and the effective offset returns
    // to the history value at the actual offset.
    let resumed = state.advance_scroll_frame(
        60.0,
        ScrollDirection::Reverse,
        100.0,
        true,
        0.016,
        Some(snap),
    );
    assert_eq!(resumed, 60.0);
    assert!(!state.snap_holding());
    // Let the scroll-stop transition run without a snap config so the
    // header's history settles before a manual forward snap.
    let stopped = state.advance_scroll_frame(60.0, ScrollDirection::Idle, 100.0, false, 0.5, None);
    assert_eq!(stopped, 60.0);

    // Forward direction snaps back to 0 (reveal).
    state.stop_snap();
    state.update_effective_scroll_offset(60.0, ScrollDirection::Idle, 100.0);
    assert!(state.maybe_start_snap(snap, ScrollDirection::Forward, 100.0));
    assert_eq!(state.snap_target_px(), Some(0.0));
    let midway =
        state.advance_scroll_frame(60.0, ScrollDirection::Idle, 100.0, false, 0.15, Some(snap));
    assert!((midway - 30.0).abs() < 1e-4, "halfway to 0, got {midway}");
    let settled =
        state.advance_scroll_frame(60.0, ScrollDirection::Idle, 100.0, false, 0.15, Some(snap));
    assert_eq!(settled, 0.0);

    // Zero duration snaps immediately into the hold state.
    let instant = FloatingHeaderSnapConfiguration::new().with_duration_secs(0.0);
    let mut instant_state = FloatingHeaderState::new();
    instant_state.update_effective_scroll_offset(40.0, ScrollDirection::Idle, 100.0);
    let value = instant_state.advance_scroll_frame(
        40.0,
        ScrollDirection::Idle,
        100.0,
        false,
        0.016,
        Some(instant),
    );
    assert_eq!(value, 40.0, "no was_scrolling transition, no snap");
    instant_state.update_scroll_start_direction(ScrollDirection::Reverse);
    assert!(instant_state.maybe_start_snap(instant, ScrollDirection::Reverse, 100.0));
    assert_eq!(instant_state.effective_scroll_offset_px(), 100.0);
    assert!(instant_state.snap_holding());

    // Without snap configuration the stop transition does nothing.
    let mut plain = FloatingHeaderState::new();
    plain.advance_scroll_frame(60.0, ScrollDirection::Reverse, 100.0, true, 0.016, None);
    let stopped = plain.advance_scroll_frame(60.0, ScrollDirection::Idle, 100.0, false, 0.5, None);
    assert_eq!(stopped, 60.0);
    assert!(!plain.snap_active());
    assert!(!plain.snap_holding());
}

#[test]
fn show_on_screen_configuration_clamps_expansion_and_animates() {
    let unbounded = PersistentHeaderShowOnScreenConfiguration::new();
    assert_eq!(unbounded.resolve_expand_extent(50.0, 80.0, 100.0), 80.0);
    assert_eq!(
        unbounded.target_scroll_offset(50.0, 80.0, 100.0),
        Some(20.0)
    );
    assert_eq!(
        unbounded.target_scroll_offset(50.0, 30.0, 100.0),
        None,
        "contracting is not allowed"
    );

    // Bounds: min 60, max 90; requested 30 clamps to 60, requested
    // 200 clamps to 90; max never exceeds maxExtent and never
    // contracts below the current child extent.
    let bounded = PersistentHeaderShowOnScreenConfiguration::with_bounds(60.0, 90.0);
    assert_eq!(bounded.resolve_expand_extent(50.0, 30.0, 100.0), 60.0);
    assert_eq!(bounded.resolve_expand_extent(50.0, 200.0, 100.0), 90.0);
    assert_eq!(bounded.resolve_expand_extent(50.0, 200.0, 80.0), 80.0);
    let inverted = PersistentHeaderShowOnScreenConfiguration::with_bounds(90.0, 60.0);
    assert_eq!(inverted, bounded, "inverted bounds normalise");

    // Flutter's target effective scroll offset is maxExtent -
    // targetExtent (sliver_persistent_header.dart:754); the header
    // expands by lowering its effective offset.
    let mut state = FloatingHeaderState::new();
    state.update_effective_scroll_offset(30.0, ScrollDirection::Idle, 100.0);
    state.start_show_on_screen_expansion(20.0, 0.3, EasingCurve::Linear);
    assert!(state.snap_active());
    let before = state.effective_scroll_offset_px();
    assert_eq!(before, 30.0);
    let mid = state.advance_scroll_frame(30.0, ScrollDirection::Idle, 100.0, false, 0.15, None);
    assert!((mid - 25.0).abs() < 1e-4, "halfway expansion, got {mid}");
    let done = state.advance_scroll_frame(30.0, ScrollDirection::Idle, 100.0, false, 0.15, None);
    assert_eq!(done, 20.0);
    assert!(state.snap_holding());
}

#[test]
fn stretch_runtime_consumes_bouncing_leading_overscroll_and_fires_trigger() {
    let mut app = scroll_test_app();
    let fires = Arc::new(AtomicUsize::new(0));
    let fires_for_callback = Arc::clone(&fires);
    let options = SliverHeaderOptions::new().with_stretch(
        OverScrollHeaderStretchConfiguration::with_trigger_offset(20.0).with_on_stretch_trigger(
            move || {
                fires_for_callback.fetch_add(1, Ordering::SeqCst);
            },
        ),
    );
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .physics(ScrollPhysics::Bouncing)
            .sliver(SliverSection::persistent_header_with_options(
                50.0,
                100.0,
                true,
                false,
                options,
                header_item,
            ))
            .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(fires.load(Ordering::SeqCst), 0);

    // Park the bouncing scroll 30px above the leading edge.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, -30.0);
    app.update();

    let state = viewport_state_of(&app, root);
    assert_eq!(state.sections[0].header_state.viewport_overlap_px(), -30.0);
    assert_eq!(fires.load(Ordering::SeqCst), 1, "crossed 20px trigger");
    // Container extent reflects the stretched child: 100 + 30.
    let container = state.sections[0].container.expect("header container");
    let node = app
        .world()
        .entity(container)
        .get::<bevy::ui::Node>()
        .unwrap();
    assert_eq!(node.height, Val::Px(130.0));

    // Deepening overscroll past the threshold does not re-fire.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, -45.0);
    app.update();
    assert_eq!(fires.load(Ordering::SeqCst), 1);
    let state = viewport_state_of(&app, root);
    assert_eq!(state.sections[0].header_state.viewport_overlap_px(), -45.0);
}

#[test]
fn header_factory_rebuilds_on_changed_inputs_and_should_rebuild_gate() {
    // Default (no predicate): rebuild when shrinkOffset changes,
    // never on unchanged frames.
    let builds = Arc::new(AtomicUsize::new(0));
    let builds_for_factory = Arc::clone(&builds);
    let options = SliverHeaderOptions::new();
    let root = {
        let mut app = scroll_test_app();
        let root = {
            let mut commands = app.world_mut().commands();
            CustomScrollView::new()
                .viewport_extent(Vec2::new(400.0, 400.0))
                .sliver(SliverSection::persistent_header_with_options(
                    50.0,
                    100.0,
                    true,
                    false,
                    options.clone(),
                    move |shrink, overlaps, commands, parent| {
                        builds_for_factory.fetch_add(1, Ordering::SeqCst);
                        header_item(shrink, overlaps, commands, parent)
                    },
                ))
                .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
                .spawn_into(&mut commands, None)
        };
        app.world_mut().flush();
        tick(&mut app, 0.01);
        tick(&mut app, 0.01);
        assert_eq!(builds.load(Ordering::SeqCst), 1);
        app.world_mut()
            .write_message(ScrollTo::jump(root, Vec2::new(0.0, 30.0)));
        tick(&mut app, 0.01);
        tick(&mut app, 0.01);
        assert_eq!(builds.load(Ordering::SeqCst), 2, "shrunk 30 -> rebuilt");
        tick(&mut app, 0.01);
        assert_eq!(builds.load(Ordering::SeqCst), 2, "steady frame no rebuild");
        let state = viewport_state_of(&app, root);
        assert_eq!(
            state.sections[0].header_build_inputs,
            Some(SliverHeaderBuildInputs {
                shrink_offset_px: 30.0,
                overlaps_content: false,
            })
        );
        root
    };
    let _ = root;

    // Predicate false blocks the changed-input rebuild; a true
    // predicate rebuilds even on an unchanged input pair.
    let gated_builds = Arc::new(AtomicUsize::new(0));
    let gated_for_factory = Arc::clone(&gated_builds);
    let dirty = Arc::new(AtomicBool::new(false));
    let dirty_for_predicate = Arc::clone(&dirty);
    let gated_options = SliverHeaderOptions::new()
        .with_should_rebuild(move |_previous, _next| dirty_for_predicate.load(Ordering::SeqCst));
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::persistent_header_with_options(
                50.0,
                100.0,
                true,
                false,
                gated_options,
                move |shrink, overlaps, commands, parent| {
                    gated_for_factory.fetch_add(1, Ordering::SeqCst);
                    header_item(shrink, overlaps, commands, parent)
                },
            ))
            .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(gated_builds.load(Ordering::SeqCst), 1);

    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 30.0)));
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(
        gated_builds.load(Ordering::SeqCst),
        1,
        "predicate returned false"
    );

    dirty.store(true, Ordering::SeqCst);
    tick(&mut app, 0.01);
    assert_eq!(
        gated_builds.load(Ordering::SeqCst),
        2,
        "dirty predicate rebuilds with unchanged inputs"
    );
    dirty.store(false, Ordering::SeqCst);
    tick(&mut app, 0.01);
    assert_eq!(gated_builds.load(Ordering::SeqCst), 2);
}

#[test]
fn floating_header_snap_configuration_animates_on_scroll_stop() {
    // ECS wiring: a floating header with snap enabled animates its
    // effective offset back toward 0 after a reverse wheel scroll
    // stops (tap/hold/no fling: wheel scroll is a direct offset
    // update, notifications end when the wheel stops).
    let mut app = scroll_test_app();
    let snap = FloatingHeaderSnapConfiguration::new()
        .with_duration_secs(0.3)
        .with_curve(EasingCurve::Linear);
    let options = SliverHeaderOptions::new().with_snap(snap);
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::persistent_header_with_options(
                50.0,
                100.0,
                false,
                true,
                options,
                header_item,
            ))
            .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    tick(&mut app, 0.01);
    tick(&mut app, 0.01);
    assert_eq!(
        viewport_state_of(&app, root).sections[0]
            .header_state
            .effective_scroll_offset_px(),
        0.0
    );

    hover(&mut app, root);
    send_wheel(&mut app, 1.0);
    tick(&mut app, 0.01);
    let after_wheel = viewport_state_of(&app, root);
    let effective = after_wheel.sections[0]
        .header_state
        .effective_scroll_offset_px();
    assert_eq!(effective, 0.0, "one reverse notch reveals? wheel up");

    send_wheel(&mut app, -1.0);
    tick(&mut app, 0.01);
    let scrolled = viewport_state_of(&app, root);
    let effective = scrolled.sections[0]
        .header_state
        .effective_scroll_offset_px();
    assert_eq!(effective, 53.0, "one notch down hides 53px");

    // Stop the wheel: scroll activity ends and the snap starts toward
    // maxExtent; a small tick advances partially, later ticks settle.
    tick(&mut app, 0.01);
    tick(&mut app, 0.10);
    let snapping = viewport_state_of(&app, root);
    let target = snapping.sections[0].header_state.snap_target_px();
    assert_eq!(target, Some(100.0));
    let mid = snapping.sections[0]
        .header_state
        .effective_scroll_offset_px();
    assert!(
        (53.0..100.0).contains(&mid),
        "snap advancing toward max, got {mid}"
    );
    tick(&mut app, 0.30);
    let settled = viewport_state_of(&app, root);
    assert_eq!(
        settled.sections[0]
            .header_state
            .effective_scroll_offset_px(),
        100.0
    );
    assert!(!settled.sections[0].header_state.snap_active());
}

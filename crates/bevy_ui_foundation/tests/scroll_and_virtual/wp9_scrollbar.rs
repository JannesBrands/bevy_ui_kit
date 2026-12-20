//! WP-9 scrollbar refinement tests (found-scroll-sliver WP-9:
//! S-19 raw defaults/corner radius, S-20 padding/side/`Both` bars and
//! overscroll shrink, S-21 owned track-tap/thumb-drag semantics).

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

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::{Node, Val};
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    ScrollAxis, ScrollConfig, ScrollPhysics, ScrollPlatform, ScrollbarSide, ScrollbarVisibility,
    ScrollbarVisibilityMode,
};

use super::common::{scroll_test_app, tick};
use super::{command_drag_end, command_drag_start, command_trigger_drag, scrollbar_nodes};

fn visibility_of(app: &App, track: Entity) -> ScrollbarVisibility {
    *app.world()
        .entity(track)
        .get::<ScrollbarVisibility>()
        .expect("track visibility")
}

fn node_of(app: &App, entity: Entity) -> Node {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .clone()
}

fn offset_y(app: &App, root: Entity) -> f32 {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
        .y
}

#[test]
fn raw_bar_defaults_are_raw_not_material() {
    // S-19: `new_raw` is the Flutter `RawScrollbar` primitive contract
    // (6dp thick, 18dp min thumb, square corners,
    // `widgets/scrollbar.dart:41-43,623-630`); `new` keeps the Material
    // values (8dp/48dp/stadium) for compatibility.
    let raw = ScrollbarVisibility::new_raw(ScrollAxis::Vertical, ScrollbarVisibilityMode::Auto);
    assert_eq!(raw.base_thickness_px, 6.0);
    assert_eq!(raw.thickness, 6.0);
    assert_eq!(raw.min_thumb_length_px, 18.0);
    assert_eq!(raw.resolved_corner_radius_px(), 0.0);

    let material = ScrollbarVisibility::new(ScrollAxis::Vertical, ScrollbarVisibilityMode::Auto);
    assert_eq!(material.base_thickness_px, 8.0);
    assert_eq!(material.min_thumb_length_px, 48.0);
    assert_eq!(material.resolved_corner_radius_px(), 4.0);
}

#[test]
fn spawned_scrollview_bar_defaults_to_raw() {
    // S-19: the foundation's own `ScrollView` bar spawns from the raw
    // spec default now (design-system layers pass Material values).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, _) = scrollbar_nodes(&mut app, root);
    let visibility = visibility_of(&app, track);
    assert_eq!(visibility.base_thickness_px, 6.0);
    assert_eq!(visibility.min_thumb_length_px, 18.0);
    assert_eq!(visibility.resolved_corner_radius_px(), 0.0);
}

#[test]
fn padding_shortens_and_insets_track() {
    // S-20: padding eats into the track length at both ends and the
    // start padding insets the track (Flutter `Scrollbar.padding`,
    // `widgets/scrollbar.dart:400-420`).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .show_scrollbar(true)
            .scrollbar_padding(20.0, 30.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let (track, _) = scrollbar_nodes(&mut app, root);
    let node = node_of(&app, track);
    assert_eq!(node.height, Val::Px(150.0), "200 - 20 - 30 padded length");
    assert_eq!(node.top, Val::Px(20.0), "start padding insets the track");
    assert_eq!(visibility_of(&app, track).track_length_px(200.0), 150.0);
}

#[test]
fn side_start_pins_track_to_leading_edge() {
    // S-20: `side: Start` pins the vertical track to the left edge
    // instead of the default trailing (right) edge.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .show_scrollbar(true)
            .scrollbar_side(ScrollbarSide::Start)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, _) = scrollbar_nodes(&mut app, root);
    let node = node_of(&app, track);
    assert_eq!(node.left, Val::Px(0.0), "start side pins left");
    assert_eq!(node.right, Val::Auto, "no trailing pin anymore");
    assert_eq!(visibility_of(&app, track).side, ScrollbarSide::Start);
}

#[test]
fn corner_radius_builder_reaches_track_and_thumb() {
    // S-19: an explicit radius overrides the raw square default and is
    // painted onto the thumb node by the sync pass.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .thumb_visibility(true)
            .scrollbar_corner_radius(3.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, thumb) = scrollbar_nodes(&mut app, root);
    assert_eq!(visibility_of(&app, track).corner_radius_px, 3.0);
    app.update();
    let thumb_node = node_of(&app, thumb);
    assert_eq!(
        thumb_node.border_radius,
        bevy::ui::BorderRadius::all(Val::Px(3.0))
    );
}

#[test]
fn both_axis_view_spawns_vertical_and_horizontal_bars() {
    // S-20/S-29: `Both` gets exactly two bars, one per axis, instead
    // of a single vertical bar ignoring the horizontal overflow.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::new(ScrollAxis::Both)
            .extents(Vec2::new(400.0, 200.0), Vec2::new(1_000.0, 1_000.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let mut axes = Vec::new();
    {
        let mut tracks = app
            .world_mut()
            .query_filtered::<(Entity, &ChildOf, &ScrollbarVisibility), With<bevy_ui_foundation::ScrollViewScrollbarTrack>>();
        for (track, child_of, visibility) in tracks.iter(app.world()) {
            if child_of.parent() == root {
                let _ = track;
                axes.push(visibility.axis);
            }
        }
    }
    assert_eq!(axes.len(), 2, "exactly two bars for a Both view");
    assert!(axes.contains(&ScrollAxis::Vertical));
    assert!(axes.contains(&ScrollAxis::Horizontal));
}

#[test]
fn overscroll_shrinks_thumb_fraction() {
    // S-20 overscroll shrink: past either edge the inside extent
    // shrinks by the excess, so the thumb fraction drops from
    // 200/1000 = 0.2 to 150/1000 = 0.15 at 50px of overscroll.
    let mut state = ScrollViewState::default();
    state.physics = ScrollPhysics::Bouncing;
    state.set_extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0));

    let (fraction, normalized) = state.thumb_fraction_and_offset_for(ScrollAxis::Vertical);
    assert!((fraction - 0.2).abs() < 1e-4);
    assert_eq!(normalized, 0.0);

    state.offset.y = -50.0;
    let (fraction, normalized) = state.thumb_fraction_and_offset_for(ScrollAxis::Vertical);
    assert!(
        (fraction - 0.15).abs() < 1e-4,
        "start-edge overscroll shrinks the thumb, got {fraction}"
    );
    assert_eq!(normalized, 0.0);

    state.offset.y = 850.0;
    let (fraction, normalized) = state.thumb_fraction_and_offset_for(ScrollAxis::Vertical);
    assert!(
        (fraction - 0.15).abs() < 1e-4,
        "end-edge overscroll shrinks the thumb, got {fraction}"
    );
    assert_eq!(normalized, 1.0);
}

#[test]
fn track_tap_pages_eighty_percent_animated() {
    // S-21: a tap past the thumb pages 80% of the viewport over 100ms
    // easeInOut — animated, not the native instant full-page jump
    // (Flutter `moveTo`, `widgets/scrollbar.dart:1922-1959`).
    use bevy_ui_foundation::Styled;
    let mut app = super::common::test_app_with_ui();
    let root = {
        let mut view = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .thumb_visibility(true);
        view.style_mut().width = Val::Px(300.0);
        view.style_mut().height = Val::Px(200.0);
        let mut commands = app.world_mut().commands();
        let entity = view.spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    app.update();
    let (track, _) = scrollbar_nodes(&mut app, root);

    // Press near the bottom of the track (below the thumb at the top).
    let pointer = Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(295.0, 190.0),
        },
    );
    app.world_mut().commands().trigger(PointerPress {
        entity: track,
        pointer,
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        count: 1,
    });
    app.world_mut().flush();

    let animating = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .is_animating();
    assert!(
        animating,
        "track tap starts a 100ms animation, not an instant jump"
    );

    tick(&mut app, 0.05);
    let midway = offset_y(&app, root);
    assert!(
        midway > 1.0 && midway < 159.0,
        "half-way through the tap page (≈80px eased), got {midway}"
    );
    tick(&mut app, 0.06);
    assert!(
        (offset_y(&app, root) - 160.0).abs() < 1e-3,
        "80% of the 200px viewport = 160px, got {}",
        offset_y(&app, root)
    );
}

#[test]
fn thumb_drag_moves_by_ratio_and_seeds_release_fling() {
    // S-21: the foundation's thumb drag drives the owner through
    // `apply_user_offset` at the content/track ratio and seeds a
    // ballistic fling on release through the drag gates (the native
    // widget wrote `ScrollPosition` directly and stopped momentum).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_200.0))
            .thumb_visibility(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (_track, thumb) = scrollbar_nodes(&mut app, root);

    command_drag_start(&mut app, thumb);
    // Ratio 1200/200 = 6: a 10px thumb drag moves the offset 60px.
    command_trigger_drag(&mut app, thumb, Vec2::new(0.0, 10.0), Vec2::new(0.0, 10.0));
    assert!(
        (offset_y(&app, root) - 60.0).abs() < 1e-3,
        "first drag step, got {}",
        offset_y(&app, root)
    );
    tick(&mut app, 0.01);
    command_trigger_drag(&mut app, thumb, Vec2::new(0.0, 20.0), Vec2::new(0.0, 10.0));
    assert!(
        (offset_y(&app, root) - 120.0).abs() < 1e-3,
        "second drag step, got {}",
        offset_y(&app, root)
    );
    tick(&mut app, 0.01);
    command_trigger_drag(&mut app, thumb, Vec2::new(0.0, 30.0), Vec2::new(0.0, 10.0));
    assert!(
        (offset_y(&app, root) - 180.0).abs() < 1e-3,
        "third drag step, got {}",
        offset_y(&app, root)
    );

    command_drag_end(&mut app, thumb, Vec2::new(0.0, 30.0));
    let velocity = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .scroll_velocity
        .y;
    assert!(
        velocity > 1000.0,
        "release seeds a real fling velocity, got {velocity}"
    );

    tick(&mut app, 0.1);
    assert!(
        offset_y(&app, root) > 180.0,
        "the seeded coast keeps moving after release, got {}",
        offset_y(&app, root)
    );
}

#[test]
fn platform_desktop_classification_matches_flutter_thumb_rules() {
    // WP-8/SCROLL-14: Fuchsia/Linux/macOS/Windows clamp the thumb
    // drag and release at velocity zero; iOS/Android keep the
    // mobile rubber-band + fling path (`widgets/scrollbar.dart:1755-1768,1895-1898`).
    assert!(ScrollPlatform::Fuchsia.is_desktop());
    assert!(ScrollPlatform::Linux.is_desktop());
    assert!(ScrollPlatform::MacOs.is_desktop());
    assert!(ScrollPlatform::Windows.is_desktop());
    assert!(!ScrollPlatform::Ios.is_desktop());
    assert!(!ScrollPlatform::Android.is_desktop());
}

#[test]
fn overscroll_min_shrinks_thumb_below_regular_minimum() {
    // WP-8/SCROLL-15, Flutter `_setThumbExtent`
    // (`widgets/scrollbar.dart:422-459`) at traversable 400,
    // minThumbLength 36, minOverscrollLength 8, content 10000,
    // viewport 400:
    // - interior/at-edge: visible 16px clamps up to the 36px minimum
    // - 10% overscroll: the interpolated minimum is 18px
    // - 20% overscroll: the minimum reaches 0, the visible 12.8px wins
    // - 90% overscroll: the 8px minOverscrollLength floor wins
    let mut state = ScrollViewState::default();
    state.physics = ScrollPhysics::Bouncing;
    state.set_extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 10_000.0));

    let with_min = |state: &ScrollViewState| {
        state.thumb_fraction_and_offset_for_with_min(ScrollAxis::Vertical, 36.0, Some(8.0), 400.0)
    };

    state.offset.y = 400.0;
    let (fraction, _) = with_min(&state);
    assert!(
        (fraction - 0.09).abs() < 1e-4,
        "interior minimum, got {fraction}"
    );

    state.offset.y = -40.0;
    let (fraction, _) = with_min(&state);
    assert!(
        (fraction - 0.045).abs() < 1e-4,
        "10% overscroll interpolates the minimum to 18px, got {fraction}"
    );

    state.offset.y = -80.0;
    let (fraction, _) = with_min(&state);
    assert!(
        (fraction - 0.032).abs() < 1e-4,
        "20% overscroll reaches the visible extent, got {fraction}"
    );

    state.offset.y = -360.0;
    let (fraction, _) = with_min(&state);
    assert!(
        (fraction - 0.02).abs() < 1e-4,
        "deep overscroll floors at minOverscrollLength, got {fraction}"
    );

    // Recovery: back in range, the full regular minimum applies again.
    state.offset.y = 400.0;
    let (fraction, _) = with_min(&state);
    assert!(
        (fraction - 0.09).abs() < 1e-4,
        "recovery restores minThumbLength, got {fraction}"
    );
}

#[test]
fn legacy_thumb_fraction_keeps_five_percent_floor() {
    // The legacy wrapper keeps its historical clamp:
    // 400/10000 = 0.04 visible clamps to the 0.05 floor, interior
    // and at a minimum-clamped edge alike (WP-8 wrapper parity).
    let mut state = ScrollViewState::default();
    state.set_extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 10_000.0));
    state.offset.y = 400.0;
    let (fraction, _) = state.thumb_fraction_and_offset_for(ScrollAxis::Vertical);
    assert!((fraction - 0.05).abs() < 1e-4, "got {fraction}");
}

#[test]
fn min_overscroll_and_margins_resolve_sanitized() {
    // WP-8/SCROLL-15 + FEHL-06 resolution rules on the visibility
    // state (raw defaults: min thumb 18).
    let vis = ScrollbarVisibility::new_raw(ScrollAxis::Vertical, ScrollbarVisibilityMode::Auto)
        .with_min_overscroll_length(Some(8.0))
        .with_main_axis_margin(3.0)
        .with_cross_axis_margin(3.0);
    assert_eq!(vis.resolved_min_overscroll_length_px(), 8.0);
    assert_eq!(vis.resolved_main_axis_margin_px(), 3.0);
    assert_eq!(vis.resolved_cross_axis_margin_px(), 3.0);
    // Traversable = padded track (400) - 2 * main margin (3).
    assert_eq!(vis.traversable_track_length_px(400.0), 394.0);

    // Negative/invalid overscroll minimum resolves to the regular
    // minimum (Flutter's `minOverscrollLength ?? minThumbLength`),
    // and an oversized one clamps down to it.
    let invalid = vis.with_min_overscroll_length(Some(-1.0));
    assert_eq!(invalid.resolved_min_overscroll_length_px(), 18.0);
    let oversized = vis.with_min_overscroll_length(Some(100.0));
    assert_eq!(oversized.resolved_min_overscroll_length_px(), 18.0);
    let nan_margin = vis.with_main_axis_margin(f32::NAN);
    assert_eq!(nan_margin.resolved_main_axis_margin_px(), 0.0);
}

#[test]
fn spawned_margins_offset_painted_thumb_and_track() {
    // WP-8/FEHL-06 paint: main margin 10 insets the thumb travel
    // (traversable 180 of the 200 track; thumb 36px → 18% tall,
    // starting at 10px → 5%), cross margin 4 insets the strip
    // from the right edge. The track keeps its full padded length.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .thumb_visibility(true)
            .scrollbar_min_overscroll_length(Some(8.0))
            .scrollbar_main_axis_margin(10.0)
            .scrollbar_cross_axis_margin(4.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, thumb) = scrollbar_nodes(&mut app, root);
    let visibility = visibility_of(&app, track);
    assert_eq!(visibility.min_overscroll_length_px, Some(8.0));
    assert_eq!(visibility.main_axis_margin_px, 10.0);
    assert_eq!(visibility.cross_axis_margin_px, 4.0);

    app.update();
    let track_node = node_of(&app, track);
    assert_eq!(
        track_node.right,
        Val::Px(4.0),
        "cross margin insets the strip"
    );
    assert_eq!(
        track_node.height,
        Val::Px(200.0),
        "track length stays the padded viewport extent"
    );
    let thumb_node = node_of(&app, thumb);
    let height_pct = match thumb_node.height {
        Val::Percent(pct) => pct,
        _ => f32::NAN,
    };
    let top_pct = match thumb_node.top {
        Val::Percent(pct) => pct,
        _ => f32::NAN,
    };
    assert!(
        (height_pct - 18.0).abs() < 1e-3,
        "36px thumb over the 200px track, got {height_pct}"
    );
    assert!(
        (top_pct - 5.0).abs() < 1e-3,
        "10px main margin over the 200px track, got {top_pct}"
    );
}

#[test]
fn desktop_thumb_drag_clamps_and_releases_without_fling() {
    // WP-8/SCROLL-14 + S-06: on a desktop platform (macOS preset)
    // the thumb target clamps into 0..=max before
    // `apply_user_offset` — dragging up at offset 0 stays at 0
    // instead of rubber-banding — and the release seeds no fling
    // (Flutter velocity zero), so nothing coasts afterwards.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_200.0))
            .thumb_visibility(true)
            .scroll_config(ScrollConfig::platform(ScrollPlatform::MacOs))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (_track, thumb) = scrollbar_nodes(&mut app, root);

    command_drag_start(&mut app, thumb);
    command_trigger_drag(
        &mut app,
        thumb,
        Vec2::new(0.0, -30.0),
        Vec2::new(0.0, -30.0),
    );
    assert_eq!(offset_y(&app, root), 0.0, "desktop drag never overscrolls");
    tick(&mut app, 0.01);
    command_trigger_drag(&mut app, thumb, Vec2::new(0.0, 30.0), Vec2::new(0.0, 60.0));
    assert!(
        (offset_y(&app, root) - 180.0).abs() < 1e-3,
        "in-range drag still moves at ratio 6, got {}",
        offset_y(&app, root)
    );
    tick(&mut app, 0.01);
    command_drag_end(&mut app, thumb, Vec2::new(0.0, 30.0));
    let velocity = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .scroll_velocity
        .y;
    assert_eq!(velocity, 0.0, "desktop thumb release seeds no fling");
    tick(&mut app, 0.1);
    assert!(
        (offset_y(&app, root) - 180.0).abs() < 1e-3,
        "no coast after a desktop release, got {}",
        offset_y(&app, root)
    );
}

#[test]
fn ios_thumb_drag_rubber_bands_and_flings() {
    // WP-8/SCROLL-14 mobile path: iOS keeps rubber-banding past
    // the edge under bouncing physics and seeds the release fling.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_200.0))
            .thumb_visibility(true)
            .scroll_config(ScrollConfig::platform(ScrollPlatform::Ios))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (_track, thumb) = scrollbar_nodes(&mut app, root);

    command_drag_start(&mut app, thumb);
    command_trigger_drag(
        &mut app,
        thumb,
        Vec2::new(0.0, -10.0),
        Vec2::new(0.0, -10.0),
    );
    tick(&mut app, 0.01);
    command_trigger_drag(
        &mut app,
        thumb,
        Vec2::new(0.0, -20.0),
        Vec2::new(0.0, -10.0),
    );
    tick(&mut app, 0.01);
    command_trigger_drag(
        &mut app,
        thumb,
        Vec2::new(0.0, -30.0),
        Vec2::new(0.0, -10.0),
    );
    assert!(
        offset_y(&app, root) < -1.0,
        "iOS thumb drag rubber-bands past the start edge, got {}",
        offset_y(&app, root)
    );

    command_drag_end(&mut app, thumb, Vec2::new(0.0, -30.0));
    let velocity = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .scroll_velocity
        .y;
    assert!(
        velocity < -100.0,
        "iOS thumb release seeds a fling, got {velocity}"
    );
}

#[test]
fn thumb_drag_ratio_uses_painted_thumb_and_current_metrics() {
    // WP-8/S-04 (`getTrackToScroll`,
    // `widgets/scrollbar.dart:674-679`): viewport 400 over content
    // 10000 paints a 36px min-clamped thumb (not the 16px visible
    // fraction), so the ratio is 9600 / (400 - 36) ≈ 26.374 — a
    // 10px drag moves 263.74px, not the frozen content/track
    // 250px. Growing the content mid-drag re-derives the ratio:
    // 19600 / 364 ≈ 53.846, so 20px of travel targets 1076.92px.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 400.0), Vec2::new(300.0, 10_000.0))
            .thumb_visibility(true)
            .scrollbar_min_thumb_length(36.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (_track, thumb) = scrollbar_nodes(&mut app, root);

    command_drag_start(&mut app, thumb);
    command_trigger_drag(&mut app, thumb, Vec2::new(0.0, 10.0), Vec2::new(0.0, 10.0));
    assert!(
        (offset_y(&app, root) - 263.736_3).abs() < 0.01,
        "painted-thumb ratio, got {}",
        offset_y(&app, root)
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .content_extent
        .y = 20_000.0;
    command_trigger_drag(&mut app, thumb, Vec2::new(0.0, 20.0), Vec2::new(0.0, 10.0));
    assert!(
        (offset_y(&app, root) - 1_076.923_1).abs() < 0.01,
        "ratio re-derived from current metrics, got {}",
        offset_y(&app, root)
    );
    command_drag_end(&mut app, thumb, Vec2::new(0.0, 20.0));
}

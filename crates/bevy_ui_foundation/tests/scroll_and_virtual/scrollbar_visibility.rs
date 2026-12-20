//! Scrollbar visibility tests, split from `scroll_and_virtual`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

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
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::{BackgroundColor, ComputedNode, Node, Val};
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{ScrollbarVisibility, fast_out_slow_in};

use super::common::{scroll_test_app, tick};
use super::{hover, hover_at, scrollbar_nodes, send_wheel, unhover, visibility};

/// Hovers the middle of the scroll *content*, away from strip and thumb.
fn hover_over_content(app: &mut App, entity: Entity) {
    hover_at(app, entity, Vec2::new(0.0, 0.0));
}

fn track_alpha(app: &App, track: Entity) -> f32 {
    app.world()
        .entity(track)
        .get::<BackgroundColor>()
        .expect("track background")
        .0
        .alpha()
}

fn thumb_alpha(app: &App, thumb: Entity) -> f32 {
    app.world()
        .entity(thumb)
        .get::<BackgroundColor>()
        .expect("thumb background")
        .0
        .alpha()
}

// ---------------------------------------------------------------------------
// Flutter `RawScrollbar` / `Scrollbar` visibility contract
// ---------------------------------------------------------------------------

#[test]
fn scrollbar_is_hidden_at_rest_by_default() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    // Immediately after spawn, and after idling, nothing is painted.
    let (track, thumb) = scrollbar_nodes(&mut app, root);
    assert_eq!(visibility(&app, track).opacity, 0.0);
    assert_eq!(thumb_alpha(&app, thumb), 0.0);
    assert_eq!(track_alpha(&app, track), 0.0);

    tick(&mut app, 0.25);
    tick(&mut app, 0.25);

    assert_eq!(visibility(&app, track).opacity, 0.0);
    assert_eq!(thumb_alpha(&app, thumb), 0.0);
    assert_eq!(
        track_alpha(&app, track),
        0.0,
        "the track is hidden by default too (trackVisibility defaults to false)"
    );
}

#[test]
fn scrollbar_fades_in_on_hover_and_resets_after_leave() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, thumb) = scrollbar_nodes(&mut app, root);

    hover(&mut app, root);
    tick(&mut app, 0.15);
    let halfway = visibility(&app, track);
    assert!(
        halfway.opacity > 0.0 && halfway.opacity < 1.0,
        "the fade-in runs over 300 ms, got {}",
        halfway.opacity
    );
    assert!(thumb_alpha(&app, thumb) > 0.0);

    tick(&mut app, 0.15);
    assert_eq!(visibility(&app, track).opacity, 1.0);
    // Fully faded in *and* fully hover-lerped (200 ms < 300 ms): the painted
    // thumb is the resolved hover color. The primitive default has no hover
    // darkening (`RawScrollbar` paints `0x66BCBCBC` in every state), so the
    // alpha stays at the idle `0.4` — previously this asserted `1.0` from the
    // old primitive default that bumped the hover alpha to full.
    assert!(
        (thumb_alpha(&app, thumb) - 0.4).abs() < 1e-3,
        "hovered thumb paints at the default RawScrollbar alpha 0.4, got {}",
        thumb_alpha(&app, thumb)
    );

    // Hovering the strip does *not* thicken the thumb here: Flutter's
    // `_thickness` only resolves to the hover value while hovered **with a
    // visible track** (`material_ui/scrollbar.dart:326-338`), and this view
    // has no track. Leaving hover keeps the resting thickness either way
    // (the raw 6 dp default since WP-9/S-19).
    assert!(
        (visibility(&app, track).thickness - 6.0).abs() < 1e-3,
        "no track, so hover keeps the resting thickness, got {}",
        visibility(&app, track).thickness
    );
    unhover(&mut app, root);
    tick(&mut app, 0.05);
    let shrinking = visibility(&app, track);
    assert!(
        (shrinking.thickness - 6.0).abs() < 1e-3,
        "thickness snaps back on unhover, got {}",
        shrinking.thickness
    );
    tick(&mut app, 0.15);
    assert!((visibility(&app, track).thickness - 6.0).abs() < 1e-3);
}

#[test]
fn hover_over_content_centre_does_not_reveal_scrollbar() {
    // Flutter `_MaterialScrollbarState.handleHover` only forwards the fade
    // when the pointer is over the painted scrollbar
    // (`isPointerOverScrollbar(..., forHover: true)`); hovering the scroll
    // content in the middle of the viewport must not reveal, thicken, or
    // hover-color the bar. (Previously any viewport hover did all three.)
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, thumb) = scrollbar_nodes(&mut app, root);

    hover_over_content(&mut app, root);
    tick(&mut app, 0.3);

    let state = visibility(&app, track);
    assert!(!state.hovered, "content hover is not scrollbar hover");
    assert_eq!(state.opacity, 0.0, "content hover must not reveal the bar");
    assert_eq!(thumb_alpha(&app, thumb), 0.0);
    assert!(
        (state.thickness - 6.0).abs() < 1e-3,
        "content hover must not thicken the bar, got {}",
        state.thickness
    );
}

#[test]
fn hover_thickness_grows_instantly_only_with_visible_track() {
    // Flutter `_thickness` (`material_ui/scrollbar.dart:326-338`): 12 dp only
    // while hovered *and* the track is visible; the switch is instant (no
    // animation) and the track node follows the same thickness.
    let mut app = scroll_test_app();
    let idle = Color::srgba(0.125, 0.25, 0.375, 0.5);
    let hover_color = Color::srgba(0.5, 0.625, 0.75, 0.75);
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .track_visibility(true)
            // This test pins the Material thickness machine (8 -> 12 dp
            // with a visible track) explicitly; the built-in default is
            // the raw 6 dp since WP-9/S-19.
            .scrollbar_thickness(8.0, 12.0)
            .scrollbar_colors(idle, Color::srgba(0.0, 0.0, 0.0, 0.03))
            .scrollbar_hover_color(hover_color)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, thumb) = scrollbar_nodes(&mut app, root);

    // With a visible track Flutter paints the hover endpoint immediately,
    // hovered or not (`_thumbColor` track branch) — already true at spawn.
    let spawned = visibility(&app, track);
    assert!(!spawned.hovered);
    assert_eq!(
        spawned.painted_thumb_color(),
        hover_color,
        "track-visible thumb paints the hover endpoint even unhovered"
    );
    assert!(
        (thumb_alpha(&app, thumb) - hover_color.alpha()).abs() < 1e-3,
        "spawned thumb alpha is the hover endpoint alpha at pinned opacity"
    );
    assert!((spawned.thickness - 8.0).abs() < 1e-3);

    hover(&mut app, root);
    tick(&mut app, 0.016);
    assert!(
        (visibility(&app, track).thickness - 12.0).abs() < 1e-3,
        "strip hover with a track thickens instantly to 12 dp, got {}",
        visibility(&app, track).thickness
    );
    assert_eq!(
        app.world().entity(track).get::<Node>().unwrap().width,
        Val::Px(12.0),
        "the track node follows the hover thickness"
    );

    hover_over_content(&mut app, root);
    tick(&mut app, 0.016);
    let left = visibility(&app, track);
    assert!(!left.hovered);
    assert!(
        (left.thickness - 8.0).abs() < 1e-3,
        "leaving the strip thins back instantly, got {}",
        left.thickness
    );
    assert_eq!(
        app.world().entity(track).get::<Node>().unwrap().width,
        Val::Px(8.0)
    );
    assert_eq!(
        left.painted_thumb_color(),
        hover_color,
        "the track branch keeps painting the hover endpoint unhovered"
    );
}

#[test]
fn scrollbar_discovery_strip_reveals_only_while_transparent() {
    // While fully transparent, Flutter's `hitTestInteractive` expands the
    // track rect to include the `_kMinInteractiveSize` circle around the
    // thumb centre (`expandToInclude`), widening the full-length strip to
    // `thickness / 2 + 24` px from the edge (`widgets/scrollbar.dart:753-765`).
    // Viewport 300x200 of 800 px content: the thumb is 50 px long at the top,
    // its centre sits at (296, 25). The probe point (276, 25) is 24 px from
    // the right edge — inside the widened 28 px strip, outside the 8 px track
    // strip (x >= 292).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, _thumb) = scrollbar_nodes(&mut app, root);

    hover_at(&mut app, root, Vec2::new(0.42, -0.375));
    tick(&mut app, 0.15);
    let discovering = visibility(&app, track);
    assert!(
        discovering.hovered,
        "the discovery region counts as scrollbar hover while transparent"
    );
    assert!(
        discovering.opacity > 0.0 && discovering.opacity < 1.0,
        "discovery starts the 300 ms fade-in, got {}",
        discovering.opacity
    );

    // Once the fade has started the bar is no longer transparent, so the
    // widened discovery strip stops counting: the same probe point is now
    // outside the track strip, hover drops, and the 600 ms fade-out timer runs.
    tick(&mut app, 0.15);
    let revealed = visibility(&app, track);
    assert_eq!(revealed.opacity, 1.0, "the fade-in still completes");
    assert!(
        !revealed.hovered,
        "outside the strip, the discovery region no longer counts once visible"
    );
    tick(&mut app, 0.3);
    assert_eq!(
        visibility(&app, track).opacity,
        1.0,
        "still inside the 600 ms idle hold"
    );
    tick(&mut app, 0.3);
    assert_eq!(
        visibility(&app, track).opacity,
        0.0,
        "the fade-out completes while the probe stays outside the strip"
    );

    // Transparent again, the same point discovers the bar again.
    tick(&mut app, 0.15);
    assert!(
        visibility(&app, track).opacity > 0.0,
        "discovery works again once fully faded out"
    );
}

#[test]
fn scrollbar_discovery_region_is_the_widened_track_rect() {
    // Flutter's `expandToInclude(trackRect, thumbCircle)` is a bounding
    // rect: because the track spans the full main axis, the widened
    // discovery strip (`thickness / 2 + 24` px from the edge) applies at
    // ANY main-axis position — a probe far from the thumb centre along the
    // track still discovers the bar while transparent. Viewport 300x200,
    // content 800 px: thumb 50 px at the top (centre y=25). Probe
    // (276, 175) is 150 px below the thumb centre but 24 px from the edge.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, _thumb) = scrollbar_nodes(&mut app, root);
    hover_at(&mut app, root, Vec2::new(0.42, 0.375));
    tick(&mut app, 0.05);
    assert!(
        visibility(&app, track).hovered,
        "the widened discovery strip covers the full track length"
    );

    // Beyond the widened strip (30 px from the edge > 4 + 24) nothing
    // discovers the bar.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, _thumb) = scrollbar_nodes(&mut app, root);
    hover_at(&mut app, root, Vec2::new(0.4, -0.375));
    tick(&mut app, 0.15);
    let vis = visibility(&app, track);
    assert!(!vis.hovered, "outside the widened strip there is no hover");
    assert_eq!(vis.opacity, 0.0, "the bar stays transparent");
}

#[test]
fn scrollbar_fades_in_on_scroll_and_out_after_600ms_idle() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, thumb) = scrollbar_nodes(&mut app, root);

    // A scroll movement reveals the bar immediately (fade-in over 300 ms).
    send_wheel(&mut app, -1.0);
    tick(&mut app, 0.15);
    assert!(visibility(&app, track).opacity > 0.0);
    tick(&mut app, 0.15);
    assert_eq!(visibility(&app, track).opacity, 1.0);
    assert!(thumb_alpha(&app, thumb) > 0.0);

    // 600 ms idle hold, then the 300 ms fade-out.
    tick(&mut app, 0.15);
    tick(&mut app, 0.14);
    assert_eq!(
        visibility(&app, track).opacity,
        1.0,
        "idle hold keeps the thumb fully visible"
    );
    // The idle counter starts when the last scroll frame ends, so the hold
    // needs one more step to reach 600 ms.
    tick(&mut app, 0.15);
    assert_eq!(
        visibility(&app, track).opacity,
        1.0,
        "idle hold keeps the thumb fully visible up to 600 ms"
    );

    tick(&mut app, 0.05);
    let fading = visibility(&app, track);
    assert!(
        fading.opacity > 0.0 && fading.opacity < 1.0,
        "fade-out should be in flight, got {}",
        fading.opacity
    );

    tick(&mut app, 0.3);
    assert_eq!(visibility(&app, track).opacity, 0.0);
    assert_eq!(thumb_alpha(&app, thumb), 0.0);
}

#[test]
fn thumb_visibility_pins_the_thumb_and_track_visibility_paints_the_track() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .show_scrollbar(true)
            .thumb_visibility(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, thumb) = scrollbar_nodes(&mut app, root);

    assert_eq!(visibility(&app, track).opacity, 1.0);
    assert!(thumb_alpha(&app, thumb) > 0.0);
    assert_eq!(
        track_alpha(&app, track),
        0.0,
        "thumbVisibility alone must not paint the track"
    );

    tick(&mut app, 1.0);
    assert_eq!(
        visibility(&app, track).opacity,
        1.0,
        "thumbVisibility disables the fade-out"
    );

    let tracked = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .track_visibility(true)
            // The primitive track default is now transparent (the
            // `ScrollbarPainter` default), so pin an opaque track color to
            // observe the track painting this test is about.
            .scrollbar_colors(
                Color::srgba(1.0, 0.0, 0.0, 1.0),
                Color::srgba(0.0, 0.0, 1.0, 1.0),
            )
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (tracked_track, tracked_thumb) = scrollbar_nodes(&mut app, tracked);
    assert!(track_alpha(&app, tracked_track) > 0.0);
    assert!(thumb_alpha(&app, tracked_thumb) > 0.0);
}

#[test]
fn reduced_motion_snaps_scrollbar_fade_on_strip_hover() {
    let mut app = scroll_test_app();
    app.insert_resource(UiMotionConfig::new(true));
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, thumb) = scrollbar_nodes(&mut app, root);

    hover(&mut app, root);
    tick(&mut app, 0.016);
    let state = visibility(&app, track);
    assert_eq!(state.opacity, 1.0, "reduced motion skips the fade");
    // No visible track in this view, so strip hover keeps the resting
    // thickness (raw 6 dp since WP-9/S-19; previously asserted 12 dp from
    // the old viewport-hover rule).
    assert!((state.thickness - 6.0).abs() < 1e-3);
    assert!(thumb_alpha(&app, thumb) > 0.0);

    unhover(&mut app, root);
    tick(&mut app, 0.016);
    let state = visibility(&app, track);
    assert!(
        (state.opacity - 1.0).abs() < 1e-3,
        "the 600 ms idle hold still applies before fading out"
    );
    assert!((state.thickness - 6.0).abs() < 1e-3);

    tick(&mut app, 0.7);
    tick(&mut app, 0.3);
    assert_eq!(visibility(&app, track).opacity, 0.0);
}

#[test]
fn scrollbar_hides_when_content_fits_the_viewport() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 400.0), Vec2::new(300.0, 400.0))
            .thumb_visibility(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, _thumb) = scrollbar_nodes(&mut app, root);

    tick(&mut app, 0.3);
    assert_eq!(
        visibility(&app, track).opacity,
        0.0,
        "nothing scrolls, so Flutter paints no scrollbar"
    );
}

#[test]
fn main_page_scrollbar_measures_content_and_reveals_on_hover_and_scroll() {
    let mut app = scroll_test_app();
    // Mirrors the gallery page scroller: no pinned extents, the viewport and
    // content height arrive from `ComputedNode` after layout.
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    app.world_mut().entity_mut(root).insert(ComputedNode {
        size: Vec2::new(400.0, 300.0),
        content_size: Vec2::new(400.0, 3_000.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    app.update();
    app.update();

    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.viewport_extent, Vec2::new(400.0, 300.0));
    assert_eq!(state.content_extent, Vec2::new(400.0, 3_000.0));
    assert!(
        state.max_offset().y > 0.5,
        "the main page must report a scroll range so the bar can appear"
    );

    let (track, thumb) = scrollbar_nodes(&mut app, root);

    // Hover over the scrollbar strip (the `hover` fixture sits 1 % from the
    // right edge, inside the 8 px strip of the measured 400 px viewport)
    // fades the main bar in — like Flutter, content hover does not.
    hover(&mut app, root);
    tick(&mut app, 0.15);
    let halfway = visibility(&app, track);
    assert!(
        halfway.opacity > 0.0 && halfway.opacity < 1.0,
        "hover must fade the main scrollbar in, got {}",
        halfway.opacity
    );
    tick(&mut app, 0.15);
    assert_eq!(visibility(&app, track).opacity, 1.0);
    assert!(thumb_alpha(&app, thumb) > 0.0);

    // Leaving the strip starts the 600 ms idle hold, then the fade-out.
    unhover(&mut app, root);
    tick(&mut app, 0.15);
    tick(&mut app, 0.15);
    tick(&mut app, 0.15);
    tick(&mut app, 0.1);
    assert_eq!(
        visibility(&app, track).opacity,
        1.0,
        "the thumb stays visible during the idle hold"
    );
    tick(&mut app, 0.1);
    let fading = visibility(&app, track);
    assert!(
        fading.opacity > 0.0 && fading.opacity < 1.0,
        "the main scrollbar must fade out after idle, got {}",
        fading.opacity
    );
    tick(&mut app, 0.3);
    assert_eq!(visibility(&app, track).opacity, 0.0);

    // Scrolling reveals it again even without hover.
    send_wheel(&mut app, -1.0);
    tick(&mut app, 0.15);
    assert!(
        visibility(&app, track).opacity > 0.0,
        "a scroll movement must reveal the main scrollbar"
    );
}

#[test]
fn scrollbar_fade_mid_value_is_fast_out_slow_in() {
    assert_eq!(fast_out_slow_in(0.0), 0.0);
    assert_eq!(fast_out_slow_in(1.0), 1.0);
    assert!(
        (fast_out_slow_in(0.5) - 0.775_6).abs() < 0.002,
        "fastOutSlowIn(0.5) = {}",
        fast_out_slow_in(0.5)
    );

    // The controller value advances linearly over 300 ms; the painted
    // opacity is the controller run through Curves.fastOutSlowIn.
    let mut vis = ScrollbarVisibility::new(ScrollAxis::Vertical, ScrollbarVisibilityMode::Auto);
    vis.advance(0.15, true, false, true, false);
    assert!(
        (vis.opacity - 0.5).abs() < 1e-3,
        "linear controller {}",
        vis.opacity
    );
    assert!(
        (vis.eased_opacity() - 0.775_6).abs() < 0.002,
        "painted mid-fade {}",
        vis.eased_opacity()
    );
    vis.advance(0.15, true, false, true, false);
    assert_eq!(vis.opacity, 1.0);
    assert_eq!(vis.eased_opacity(), 1.0);

    // Fade-out retraces the same curve: Flutter's CurvedAnimation has no
    // reverseCurve here, so mid-fade-out paints fastOutSlowIn(0.5) again.
    for _ in 0..4 {
        vis.advance(0.15, false, false, true, false);
    }
    assert!((vis.opacity - 0.5).abs() < 1e-3, "{}", vis.opacity);
    assert!(
        (vis.eased_opacity() - 0.775_6).abs() < 0.002,
        "retraced mid-fade-out {}",
        vis.eased_opacity()
    );
}

//! Collapse-link tests (md-nav WP-11, NAV-05/08a/F2): pinned
//! absolute fractions, floating delta reveal, snap settling, and
//! bounded stretch, driven through simulated offset sequences and
//! one ECS pass. Flutter refs inline: `SliverAppBar`
//! (`material/app_bar.dart:1567-1613`) flag defaults and asserts,
//! `FloatingHeaderSnapConfiguration` 300 ms/`Curves.ease`
//! (`rendering/sliver_persistent_header.dart:491-492`).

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

use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::ScrollPosition;
use bevy_ui_foundation::scroll::{CollapseFraction, CollapseLink};

use super::common::{scroll_test_app, tick};

fn close(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() < 1e-4
}

#[test]
fn collapse_link_pinned_fraction_follows_absolute_offset() {
    // 112 -> 64 dp (M3 medium expanded/collapsed heights,
    // `app_bar.dart:2580-2615`): range 48, so offset 24 is half-way.
    let mut link = CollapseLink::new(Entity::PLACEHOLDER, 112.0, 64.0).pinned(true);
    assert!(close(link.step(0.016, 0.0, 0.0, false), 0.0));
    assert!(close(link.step(0.016, 24.0, 0.0, false), 0.5));
    assert!(close(link.height_dp(), 88.0));
    assert!(close(link.step(0.016, 48.0, 0.0, false), 1.0));
    assert!(close(link.step(0.016, 500.0, 0.0, false), 1.0));
    assert!(close(link.step(0.016, 12.0, 0.0, false), 0.25));
}

#[test]
fn collapse_link_floating_fraction_follows_deltas() {
    // Floating reveal is delta-based: scrolling back up expands the
    // header in place even far from the top (`app_bar.dart:1902-1911`).
    let mut link = CollapseLink::new(Entity::PLACEHOLDER, 112.0, 64.0).floating(true);
    assert!(close(link.step(0.016, 0.0, 0.0, false), 0.0));
    assert!(close(link.step(0.016, 24.0, 0.0, false), 0.5));
    assert!(close(link.step(0.016, 48.0, 0.0, false), 1.0));
    // Back up by 24: halfway revealed again, wherever we are.
    assert!(close(link.step(0.016, 24.0, 0.0, false), 0.5));
    assert!(close(link.step(0.016, 0.0, 0.0, false), 0.0));
    // WP-21-2 (NAV-03): an unpinned jump down scrolls the header
    // fully off — fraction rises past 1.0 to `expanded / range`
    // while the height floors at 0, and scrolling back up reveals
    // it through the collapsed height again.
    let off = link.step(0.016, 400.0, 0.0, false);
    assert!(close(off, 112.0 / 48.0), "got {off}");
    assert!(close(link.height_dp(), 0.0));
    let back = link.step(0.016, 376.0, 0.0, false);
    assert!(close(back, 88.0 / 48.0), "got {back}");
    assert!(close(link.height_dp(), 24.0));
}

#[test]
fn collapse_link_snap_settles_down_after_downward_travel() {
    // Snap: 300 ms `Curves.ease` tween (`sliver_persistent_header.dart:491-492`).
    // Pinned+floating snaps to the collapsed height (WP-21-2).
    let mut link = CollapseLink::new(Entity::PLACEHOLDER, 112.0, 64.0)
        .pinned(true)
        .floating(true)
        .snap(true);
    let _ = link.step(0.016, 0.0, 0.0, false);
    assert!(close(link.step(0.016, 24.0, 0.0, false), 0.5));
    // Resting frames tween towards fully collapsed (last delta > 0).
    let mut fraction = 0.5;
    for _ in 0..30 {
        fraction = link.step(0.016, 24.0, 0.0, false);
    }
    assert!(close(fraction, 1.0), "snap settled down, got {fraction}");
    assert!(close(link.height_dp(), 64.0));
}

#[test]
fn collapse_link_snap_settles_up_after_upward_travel() {
    let mut link = CollapseLink::new(Entity::PLACEHOLDER, 112.0, 64.0)
        .pinned(true)
        .floating(true)
        .snap(true);
    let _ = link.step(0.016, 0.0, 0.0, false);
    assert!(close(link.step(0.016, 48.0, 0.0, false), 1.0));
    assert!(close(link.step(0.016, 24.0, 0.0, false), 0.5));
    let mut fraction = 0.5;
    for _ in 0..30 {
        fraction = link.step(0.016, 24.0, 0.0, false);
    }
    assert!(close(fraction, 0.0), "snap settled up, got {fraction}");
    assert!(close(link.height_dp(), 112.0));
}

#[test]
fn collapse_link_snap_waits_for_rest_and_reduced_motion_jumps() {
    let mut link = CollapseLink::new(Entity::PLACEHOLDER, 112.0, 64.0)
        .pinned(true)
        .floating(true)
        .snap(true);
    let _ = link.step(0.016, 0.0, 0.0, false);
    assert!(close(link.step(0.016, 24.0, 0.0, false), 0.5));
    // A coasting velocity (beyond the 20 px/s tolerance) still owns
    // the fraction: no snap while the scroll is alive.
    assert!(close(link.step(0.1, 24.0, 500.0, false), 0.5));
    // Reduced motion lands on the snap target immediately.
    assert!(close(link.step(0.0, 24.0, 0.0, true), 1.0));
}

#[test]
fn collapse_link_snap_without_floating_stays_absolute() {
    // Flutter asserts snap only for floating bars
    // (`app_bar.dart:1609`); the link ignores snap in absolute mode.
    let mut link = CollapseLink::new(Entity::PLACEHOLDER, 112.0, 64.0)
        .pinned(true)
        .snap(true);
    let _ = link.step(0.016, 0.0, 0.0, false);
    assert!(close(link.step(0.016, 24.0, 0.0, false), 0.5));
    for _ in 0..30 {
        let _ = link.step(0.016, 24.0, 0.0, false);
    }
    assert!(close(link.fraction(), 0.5));
}

#[test]
fn collapse_link_stretch_extrapolates_height_and_clamps() {
    // Stretch floor: -100/48 (default `stretchTriggerOffset` 100,
    // `app_bar.dart:1597`); height extrapolates past expanded.
    let mut link = CollapseLink::new(Entity::PLACEHOLDER, 112.0, 64.0)
        .pinned(true)
        .stretch(true);
    let _ = link.step(0.016, 0.0, 0.0, false);
    assert!(close(link.step(0.016, -24.0, 0.0, false), -0.5));
    assert!(close(link.height_dp(), 136.0), "112 + 24 overscroll");
    let floored = link.step(0.016, -500.0, 0.0, false);
    assert!(close(floored, -100.0 / 48.0), "got {floored}");

    // Without stretch, negative offsets clamp at the expanded height.
    let mut plain = CollapseLink::new(Entity::PLACEHOLDER, 112.0, 64.0).pinned(true);
    let _ = plain.step(0.016, 0.0, 0.0, false);
    assert!(close(plain.step(0.016, -24.0, 0.0, false), 0.0));
    assert!(close(plain.height_dp(), 112.0));
}

#[test]
fn collapse_link_unpinned_snap_hides_fully_after_downward_travel() {
    // WP-21-2 (NAV-03): floating+snap without `pinned` snaps to
    // fully hidden (height 0), not to the collapsed height — the
    // pinned+floating cases above settle at the collapsed height.
    let mut link = CollapseLink::new(Entity::PLACEHOLDER, 112.0, 64.0)
        .floating(true)
        .snap(true);
    let _ = link.step(0.016, 0.0, 0.0, false);
    assert!(close(link.step(0.016, 24.0, 0.0, false), 0.5));
    let mut fraction = 0.5;
    for _ in 0..30 {
        fraction = link.step(0.016, 24.0, 0.0, false);
    }
    assert!(
        close(fraction, 112.0 / 48.0),
        "snap hid fully, got {fraction}"
    );
    assert!(close(link.height_dp(), 0.0));
    assert!(close(link.max_fraction(), 112.0 / 48.0));
}

#[test]
fn collapse_link_toolbar_and_bottom_opacity_follow_flutter_formulas() {
    // Medium totals incl. a 48 dp bottom strip: expanded 160,
    // collapsed 112, toolbar 64 (`app_bar.dart:1371-1372,1416`).
    // `extraToolbarHeight` is `112 - 48 - 64 = 0` throughout.
    let mut link = CollapseLink::new(Entity::PLACEHOLDER, 160.0, 112.0)
        .toolbar_height_dp(64.0)
        .bottom_height_dp(48.0);
    let _ = link.step(0.016, 0.0, 0.0, false);
    assert!(close(link.toolbar_opacity(), 1.0));
    assert!(close(link.bottom_opacity(), 1.0));

    // Collapsed (shrink 48): visible main 112 — toolbar and bottom
    // still fully opaque.
    let _ = link.step(0.016, 48.0, 0.0, false);
    assert!(close(link.height_dp(), 112.0));
    assert!(close(link.toolbar_opacity(), 1.0));
    assert!(close(link.bottom_opacity(), 1.0));

    // Toolbar scrolled off (shrink 112): visible main = bottom 48,
    // toolbar opacity 0, bottom still fully opaque.
    let _ = link.step(0.016, 112.0, 0.0, false);
    assert!(close(link.height_dp(), 48.0));
    assert!(close(link.toolbar_opacity(), 0.0));
    assert!(close(link.bottom_opacity(), 1.0));

    // Halfway through the bottom strip (shrink 136): visible main
    // 24 — bottom opacity 24/48 = 0.5, toolbar stays 0.
    let _ = link.step(0.016, 136.0, 0.0, false);
    assert!(close(link.toolbar_opacity(), 0.0));
    assert!(close(link.bottom_opacity(), 0.5));

    // Fully scrolled off (shrink 160): both opacities 0.
    let _ = link.step(0.016, 160.0, 0.0, false);
    assert!(close(link.height_dp(), 0.0));
    assert!(close(link.toolbar_opacity(), 0.0));
    assert!(close(link.bottom_opacity(), 0.0));
}

#[test]
fn collapse_link_pinned_stays_opaque_and_pinned_floating_bottom_fades_toolbar() {
    // Pinned: shrink clamps at the collapse range and both
    // opacities stay 1.0 (`app_bar.dart:1371-1372,1416`).
    let mut pinned = CollapseLink::new(Entity::PLACEHOLDER, 160.0, 112.0)
        .pinned(true)
        .toolbar_height_dp(64.0)
        .bottom_height_dp(48.0);
    let _ = pinned.step(0.016, 0.0, 0.0, false);
    assert!(close(pinned.step(0.016, 500.0, 0.0, false), 1.0));
    assert!(close(pinned.height_dp(), 112.0));
    assert!(close(pinned.toolbar_opacity(), 1.0));
    assert!(close(pinned.bottom_opacity(), 1.0));

    // Pinned+floating+bottom with `extraToolbarHeight == 0` is
    // Flutter's opacity-fade case (`app_bar.dart:1369-1372`): the
    // toolbar portion scrolls to 0 above the bottom strip, whose
    // opacity stays pinned at 1.0.
    let mut fading = CollapseLink::new(Entity::PLACEHOLDER, 160.0, 112.0)
        .pinned(true)
        .floating(true)
        .toolbar_height_dp(64.0)
        .bottom_height_dp(48.0);
    assert!(fading.is_pinned_with_opacity_fade());
    let _ = fading.step(0.016, 0.0, 0.0, false);
    let _ = fading.step(0.016, 500.0, 0.0, false);
    assert!(
        close(fading.height_dp(), 48.0),
        "only the bottom strip remains"
    );
    assert!(close(fading.toolbar_opacity(), 0.0));
    assert!(close(fading.bottom_opacity(), 1.0));
}

#[test]
fn collapse_link_zero_range_scrolls_off_over_expanded_height() {
    // Expanded == collapsed (56 dp small sliver,
    // `collapsedHeight == toolbarHeight`): the fraction tracks the
    // scroll-off phase over the full expanded height (WP-21-2).
    let mut link = CollapseLink::new(Entity::PLACEHOLDER, 56.0, 56.0);
    assert!(
        close(link.toolbar_dp, 56.0),
        "toolbar defaults to collapsed"
    );
    assert!(close(link.step(0.016, 0.0, 0.0, false), 0.0));
    assert!(close(link.height_dp(), 56.0));
    assert!(close(link.step(0.016, 28.0, 0.0, false), 0.5));
    assert!(close(link.height_dp(), 28.0));
    assert!(close(link.toolbar_opacity(), 0.5));
    assert!(close(link.step(0.016, 500.0, 0.0, false), 1.0));
    assert!(close(link.height_dp(), 0.0));
    assert!(close(link.toolbar_opacity(), 0.0));
}

#[test]
#[should_panic(expected = "collapsed_dp must not exceed expanded_dp")]
fn collapse_link_rejects_collapsed_above_expanded() {
    // Generic analogue of Flutter's collapsed-height asserts
    // (`app_bar.dart:1612-1613`).
    let _ = CollapseLink::new(Entity::PLACEHOLDER, 64.0, 112.0);
}

#[test]
fn collapse_link_system_writes_fraction_from_scroll_position() {
    let mut app = scroll_test_app();
    let scroll = app.world_mut().spawn(ScrollPosition(Vec2::ZERO)).id();
    let header = app
        .world_mut()
        .spawn(CollapseLink::new(scroll, 112.0, 64.0).pinned(true))
        .id();

    app.world_mut()
        .get_mut::<ScrollPosition>(scroll)
        .expect("scroll position")
        .0 = Vec2::new(0.0, 24.0);
    tick(&mut app, 0.016);
    let fraction = app
        .world()
        .entity(header)
        .get::<CollapseFraction>()
        .expect("fraction written by the link system");
    assert!(close(fraction.0, 0.5), "got {}", fraction.0);

    app.world_mut()
        .get_mut::<ScrollPosition>(scroll)
        .expect("scroll position")
        .0 = Vec2::new(0.0, 96.0);
    tick(&mut app, 0.016);
    let fraction = app
        .world()
        .entity(header)
        .get::<CollapseFraction>()
        .expect("fraction written by the link system");
    assert!(close(fraction.0, 1.0), "got {}", fraction.0);
}

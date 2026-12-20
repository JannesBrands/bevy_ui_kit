//! Post-layout proxy/shifted-box sizing tests (WP-6: L05-runtime, L06,
//! L07, L21).
//!
//! Flutter references are the `rendering/proxy_box.dart` /
//! `rendering/shifted_box.dart` / `rendering/box.dart` sources noted per
//! test. The sizing system runs in `UiSystems::PostLayout` (WP-13)
//! against this frame's fresh `ComputedNode` sizes, so every assertion
//! below updates the app until the runtime write and the following
//! layout pass have settled.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::panic
)]

use bevy::ecs::entity::Entity;
use bevy::ui::{AlignItems, Node, Val};
use bevy_ui_foundation::AnimatedFractionallySizedBoxState;
use bevy_ui_foundation::layout::{
    AlignNode, AspectRatioNode, BoxConstraints, ConstrainedBoxNode, FractionalSizedBoxNode,
    LimitedBoxNode, SizedBoxAxisExtent, SizedBoxNode,
};
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, children_of, computed_size, node, spawn_root, test_app, test_app_with_ui,
};

fn only_child(app: &bevy::app::App, parent: Entity) -> Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

#[test]
fn fractional_outer_shrinks_to_factor_of_definite_parent() {
    let mut app = test_app_with_ui();

    // `RenderFractionallySizedOverflowBox.performLayout`
    // (`rendering/shifted_box.dart`): the child gets a tight
    // `factor * max` extent and the box sizes to the child
    // (`constraints.constrain(child.size)`), so a 0.5 box in a loose
    // 800x600 parent is 400x300 — outer and inner alike — not 800x600.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            // Cross-start so the parent does not stretch the box: the
            // shrink must come from the fractional sizing alone.
            .align_items(AlignItems::FlexStart)
            .child(
                FractionallySizedBox::uniform(0.5).child(Container::new()),
            ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let child = only_child(&app, inner);

    let marker = app
        .world()
        .entity(outer)
        .get::<FractionalSizedBoxNode>()
        .expect("fractional outer marker");
    assert_eq!(marker.width_factor, Some(0.5));
    assert_eq!(marker.height_factor, Some(0.5));

    app.update();
    app.update();
    app.update();

    let outer_size = computed_size(&app, outer);
    assert_close(outer_size.x, 400.0, 1.0, "fractional outer width");
    assert_close(outer_size.y, 300.0, 1.0, "fractional outer height");
    let inner_size = computed_size(&app, inner);
    assert_close(inner_size.x, 400.0, 1.0, "fractional inner width");
    assert_close(inner_size.y, 300.0, 1.0, "fractional inner height");
    let child_size = computed_size(&app, child);
    assert_close(child_size.x, 400.0, 1.0, "fractional child width");
    assert_close(child_size.y, 300.0, 1.0, "fractional child height");
}

#[test]
fn fractional_indefinite_parent_wraps_child() {
    let mut app = test_app_with_ui();

    // With no definite ancestor the incoming maximum is unbounded: the
    // inner percentage of the `auto` outer resolves to the child's own
    // size and the box shrink-wraps it, like Flutter's
    // `constraints.constrain(child.size)` under infinite maxima.
    let outer = spawn_root(
        &mut app,
        FractionallySizedBox::uniform(0.5).child(Container::new().size_px(120.0, 80.0)),
    );
    let inner = only_child(&app, outer);

    app.update();
    app.update();

    let outer_size = computed_size(&app, outer);
    assert_close(
        outer_size.x,
        120.0,
        1.0,
        "indefinite fractional outer width",
    );
    assert_close(
        outer_size.y,
        80.0,
        1.0,
        "indefinite fractional outer height",
    );
    let inner_size = computed_size(&app, inner);
    assert_close(
        inner_size.x,
        120.0,
        1.0,
        "indefinite fractional inner width",
    );
    assert_close(
        inner_size.y,
        80.0,
        1.0,
        "indefinite fractional inner height",
    );
}

#[test]
fn align_factors_shrink_wrap_the_outer_box() {
    // Spawn shape: a factored axis starts `auto` with a marker; the
    // default (no factors) keeps the full-size spawn untouched.
    let mut spawn_app = test_app();
    let factored = spawn_root(
        &mut spawn_app,
        Align::new(Alignment::Center)
            .width_factor(0.5)
            .child(Container::new().size_px(100.0, 80.0)),
    );
    let factored_node = node(&spawn_app, factored);
    assert_eq!(factored_node.width, Val::Auto);
    assert_eq!(factored_node.height, Val::Percent(100.0));
    let marker = spawn_app
        .world()
        .entity(factored)
        .get::<AlignNode>()
        .expect("align factor marker");
    assert_eq!(marker.width_factor, Some(0.5));
    assert_eq!(marker.height_factor, None);
    // WP-7/C15: the unfactored height axis is a runtime-owned expand
    // axis; the alignment is recorded for fractional positioning.
    assert!(!marker.expand_width);
    assert!(marker.expand_height);
    assert_eq!(marker.alignment, Alignment::Center);

    // WP-7/C15: every Align root carries the marker now — unfactored
    // axes record `expand` (the runtime pass fills a definite parent
    // in pixels and releases a scrolling axis back to `auto`).
    let plain = spawn_root(&mut spawn_app, Align::new(Alignment::Center));
    let plain_node = node(&spawn_app, plain);
    assert_eq!(plain_node.width, Val::Percent(100.0));
    assert_eq!(plain_node.height, Val::Percent(100.0));
    let plain_marker = spawn_app
        .world()
        .entity(plain)
        .get::<AlignNode>()
        .expect("every Align root carries the runtime marker (WP-7/C15)");
    assert_eq!(plain_marker.width_factor, None);
    assert_eq!(plain_marker.height_factor, None);
    assert!(plain_marker.expand_width);
    assert!(plain_marker.expand_height);
    assert_eq!(plain_marker.alignment, Alignment::Center);

    // Layout: `RenderAlign` shrink-wraps to `child * factor`
    // (`rendering/shifted_box.dart` › `performLayout`), so a 0.5-factored
    // align around a 100x80 child settles at 50x40 inside a loose parent.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(400.0, 400.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Align::new(Alignment::TopCenter)
                    .width_factor(0.5)
                    .height_factor(0.5)
                    .child(Container::new().size_px(100.0, 80.0)),
            ),
    );
    let align = only_child(&app, root);

    app.update();
    app.update();
    app.update();

    let size = computed_size(&app, align);
    assert_close(size.x, 50.0, 1.0, "align factored width");
    assert_close(size.y, 40.0, 1.0, "align factored height");
    match node(&app, align).width {
        Val::Px(width) => assert_close(width, 50.0, 1.0, "align factored width style"),
        other => panic!("expected runtime Px width, got {other:?}"),
    }

    // Center factors behave the same way.
    let center_root = spawn_root(
        &mut app,
        Container::new()
            .size_px(400.0, 400.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Center::new()
                    .width_factor(2.0)
                    .child(Container::new().size_px(60.0, 20.0)),
            ),
    );
    let center = only_child(&app, center_root);
    app.update();
    app.update();
    app.update();
    let center_size = computed_size(&app, center);
    assert_close(center_size.x, 120.0, 1.0, "center factored width");
}

#[test]
fn limited_box_cap_applies_only_on_indefinite_axes() {
    let mut app = test_app_with_ui();

    // `_limitConstraints` (`rendering/proxy_box.dart:398`): a bounded
    // axis passes the incoming maximum through, so in a definite 300px
    // parent a `LimitedBox(maxWidth: 100)` around a 300px child is
    // 300 wide — the cap is neutralised at runtime.
    let parented = spawn_root(
        &mut app,
        Container::new()
            .size_px(300.0, 100.0)
            .align_items(AlignItems::FlexStart)
            .child(LimitedBox::new(100.0, 100.0).child(Container::new().size_px(300.0, 20.0))),
    );
    let bounded = only_child(&app, parented);
    let marker = app
        .world()
        .entity(bounded)
        .get::<LimitedBoxNode>()
        .expect("limited box marker");
    assert_eq!(marker.max_width, Some(100.0));
    assert_eq!(marker.max_height, Some(100.0));

    // Without a definite parent (here: no parent at all) the axis is
    // unbounded and the cap stays in force.
    let free = spawn_root(
        &mut app,
        LimitedBox::new(100.0, 50.0).child(Container::new().size_px(300.0, 20.0)),
    );

    app.update();
    app.update();
    app.update();

    assert_close(
        computed_size(&app, bounded).x,
        300.0,
        1.0,
        "limited box width in a bounded parent",
    );
    assert_eq!(node(&app, bounded).max_width, Val::Auto);
    assert_close(
        computed_size(&app, free).x,
        100.0,
        1.0,
        "limited box width without a parent bound",
    );
    assert_eq!(node(&app, free).max_width, Val::Px(100.0));
}

#[test]
fn constrained_box_tight_clamps_into_definite_parent() {
    let mut app = test_app_with_ui();

    // `RenderConstrainedBox` lays its child out with
    // `_additional.enforce(constraints)` (`rendering/box.dart:222`):
    // a tight 200 in a 100-wide parent enforces to 100, so the child
    // computes at the parent's width instead of overflowing it.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(100.0, 80.0)
            .child(ConstrainedBox::new(BoxConstraints::tight(200.0, 40.0)).child(Container::new())),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let child = only_child(&app, inner);

    let marker = app
        .world()
        .entity(inner)
        .get::<ConstrainedBoxNode>()
        .expect("constrained inner marker");
    assert_eq!(marker.min_width, Some(200.0));
    assert_eq!(marker.max_width, Some(200.0));
    assert_eq!(marker.min_height, Some(40.0));
    assert_eq!(marker.max_height, Some(40.0));

    app.update();
    app.update();
    app.update();

    let child_size = computed_size(&app, child);
    assert_close(child_size.x, 100.0, 1.0, "clamped constrained child width");
    assert_close(child_size.y, 40.0, 1.0, "constrained child height");
    let inner_node = node(&app, inner);
    assert_eq!(inner_node.min_width, Val::Px(100.0));
    assert_eq!(inner_node.max_width, Val::Px(100.0));
    assert_eq!(inner_node.min_height, Val::Px(40.0));
    assert_eq!(inner_node.max_height, Val::Px(40.0));
    let outer_node = node(&app, outer);
    assert_eq!(outer_node.max_width, Val::Px(100.0));
}

#[test]
fn animated_fractional_box_follows_factor_in_definite_parent() {
    let mut app = test_app_with_ui();

    // The motion step system keeps writing the inner percentage factors
    // (the motion-suite regression tests cover that against a layoutless
    // app); in a definite parent the WP-6 sizing pass then supersedes
    // the percentage with the pixel extent. Both steps run in
    // `UiSystems::PostLayout` immediately before layout settles
    // (WP-13), so outer and inner both settle at the Flutter size.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(AnimatedFractionallySizedBox::uniform(0.5, 0.2).child(Container::new())),
    );
    let outer = only_child(&app, root);
    let inner = app
        .world()
        .entity(outer)
        .get::<AnimatedFractionallySizedBoxState>()
        .expect("animated fractional state")
        .inner;

    app.update();
    app.update();
    app.update();

    let outer_size = computed_size(&app, outer);
    assert_close(outer_size.x, 400.0, 1.0, "animated fractional outer width");
    assert_close(outer_size.y, 300.0, 1.0, "animated fractional outer height");
    let inner_size = computed_size(&app, inner);
    assert_close(inner_size.x, 400.0, 1.0, "animated fractional inner width");
    assert_close(inner_size.y, 300.0, 1.0, "animated fractional inner height");
}

#[test]
fn constrained_box_loose_bounds_enforce_into_the_parent() {
    let mut app = test_app_with_ui();

    // `enforce` clamps *every* bound into the incoming interval
    // (`rendering/box.dart:222-229`, `rendering/proxy_box.dart:307-313`):
    // `ConstrainedBox(0..1000, minHeight: 50)` in a 400x600 parent caps
    // the child at 400 wide and raises it to at least 50 tall, even
    // though the child carries explicit sizes (tight child constraints).
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(400.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(
                ConstrainedBox::new(BoxConstraints::new(0.0, 1000.0, 50.0, f32::INFINITY))
                    .child(Container::new().size_px(800.0, 10.0)),
            ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let child = only_child(&app, inner);

    app.update();
    app.update();
    app.update();
    app.update();

    let child_size = computed_size(&app, child);
    assert_close(
        child_size.x,
        400.0,
        1.0,
        "loose-capped constrained child width",
    );
    assert_close(
        child_size.y,
        50.0,
        1.0,
        "min-height enforced constrained child height",
    );
    let inner_node = node(&app, inner);
    assert_eq!(inner_node.max_width, Val::Px(400.0));
    assert_eq!(inner_node.min_height, Val::Px(50.0));
    let outer_node = node(&app, outer);
    assert_eq!(outer_node.max_width, Val::Px(400.0));
    assert_eq!(outer_node.min_height, Val::Px(50.0));
}

#[test]
fn constrained_box_min_width_enforces_down_in_tight_parent() {
    let mut app = test_app_with_ui();

    // `ConstrainedBox(minWidth: 200)` inside a tight 100 parent: every
    // bound clamps into the incoming interval, so the child computes
    // at 100, not 200 (`enforce`, `rendering/box.dart:222-229`).
    let root = spawn_root(
        &mut app,
        Container::new().size_px(100.0, 80.0).child(
            ConstrainedBox::new(BoxConstraints::new(
                200.0,
                f32::INFINITY,
                0.0,
                f32::INFINITY,
            ))
            .child(Container::new()),
        ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let child = only_child(&app, inner);

    app.update();
    app.update();
    app.update();
    app.update();

    assert_close(
        computed_size(&app, child).x,
        100.0,
        1.0,
        "min-width enforced down to the tight parent",
    );
    assert_eq!(node(&app, inner).min_width, Val::Px(100.0));
    assert_eq!(node(&app, inner).max_width, Val::Px(100.0));
}

#[test]
fn sized_box_clamps_to_parent_and_tightens_explicit_child() {
    let mut app = test_app_with_ui();

    // `SizedBox` is `tightFor` enforced into the incoming constraints
    // (`widgets/basic.dart:2822-2824`, `rendering/proxy_box.dart:310`):
    // an 800-wide box in a 400 parent is 400, and a 200-wide child
    // inside `SizedBox(100)`-style tight constraints loses.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(400.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(SizedBox::from_size(800.0, 100.0).child(Container::new().size_px(200.0, 20.0))),
    );
    let sized = only_child(&app, root);
    let child = only_child(&app, sized);
    let marker = app
        .world()
        .entity(sized)
        .get::<SizedBoxNode>()
        .expect("sized box marker");
    assert_eq!(marker.width, Some(SizedBoxAxisExtent::Px(800.0)));
    assert_eq!(marker.height, Some(SizedBoxAxisExtent::Px(100.0)));

    app.update();
    app.update();
    app.update();
    app.update();

    let sized_size = computed_size(&app, sized);
    assert_close(
        sized_size.x,
        400.0,
        1.0,
        "sized box clamped to the parent width",
    );
    assert_close(sized_size.y, 100.0, 1.0, "sized box height");
    let child_size = computed_size(&app, child);
    assert_close(
        child_size.x,
        400.0,
        1.0,
        "explicit child tightened to the sized width",
    );
    assert_close(
        child_size.y,
        100.0,
        1.0,
        "explicit child tightened to the sized height",
    );

    // Without a definite parent the authored pixel extent still
    // tightens the child (derived from the box's measured size).
    let free = spawn_root(
        &mut app,
        SizedBox::from_size(100.0, 100.0).child(Container::new().size_px(200.0, 20.0)),
    );
    let free_child = only_child(&app, free);
    app.update();
    app.update();
    app.update();
    app.update();
    let free_child_size = computed_size(&app, free_child);
    assert_close(free_child_size.x, 100.0, 1.0, "free sized child width");
    assert_close(free_child_size.y, 100.0, 1.0, "free sized child height");
}

#[test]
fn aspect_ratio_picks_largest_width_and_tightens_child() {
    let mut app = test_app_with_ui();

    // `_applyAspectRatio` (`rendering/proxy_box.dart:522-579`): loose
    // 800x600 at ratio 2.0 starts at the maximum width, giving
    // 800x400 — and the child is laid out tight at that size
    // (`rendering/proxy_box.dart` › `performLayout`), so an explicit
    // 10x20 child size loses.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(AspectRatio::new(2.0).child(Container::new().size_px(10.0, 20.0))),
    );
    let aspect = only_child(&app, root);
    let child = only_child(&app, aspect);
    let marker = app
        .world()
        .entity(aspect)
        .get::<AspectRatioNode>()
        .expect("aspect ratio marker");
    assert_eq!(marker.ratio, 2.0);
    assert!(marker.owns_extents);

    app.update();
    app.update();
    app.update();
    app.update();

    let aspect_size = computed_size(&app, aspect);
    assert_close(aspect_size.x, 800.0, 1.0, "aspect ratio width");
    assert_close(aspect_size.y, 400.0, 1.0, "aspect ratio height");
    let child_size = computed_size(&app, child);
    assert_close(child_size.x, 800.0, 1.0, "tight aspect child width");
    assert_close(child_size.y, 400.0, 1.0, "tight aspect child height");
    assert_eq!(
        node(&app, aspect).aspect_ratio,
        None,
        "runtime-owned extents drop the Taffy ratio"
    );

    // Tight incoming constraints return the smallest size
    // (`proxy_box.dart:537-539`): inside `SizedBox(800x600)` the ratio
    // box is the full 800x600.
    let tight_root = spawn_root(
        &mut app,
        SizedBox::from_size(800.0, 600.0)
            .child(AspectRatio::new(2.0).child(Container::new().size_px(10.0, 10.0))),
    );
    let tight_aspect = only_child(&app, tight_root);
    let tight_child = only_child(&app, tight_aspect);
    app.update();
    app.update();
    app.update();
    app.update();
    app.update();
    let tight_size = computed_size(&app, tight_aspect);
    assert_close(tight_size.x, 800.0, 1.0, "tight aspect ratio width");
    assert_close(tight_size.y, 600.0, 1.0, "tight aspect ratio height");
    let tight_child_size = computed_size(&app, tight_child);
    assert_close(tight_child_size.x, 800.0, 1.0, "tight aspect child width");
    assert_close(tight_child_size.y, 600.0, 1.0, "tight aspect child height");
}

#[test]
#[should_panic(expected = "unbounded constraints on both axes")]
fn aspect_ratio_doubly_unbounded_asserts_like_flutter() {
    // Flutter throws for doubly-unbounded constraints
    // (`rendering/proxy_box.dart:525-534`); the runtime pass asserts in
    // debug and keeps the Taffy fallback in release.
    let mut app = test_app_with_ui();
    let _root = spawn_root(
        &mut app,
        Container::new().child(AspectRatio::new(2.0).child(Container::new().size_px(10.0, 10.0))),
    );
    app.update();
    app.update();
}

#[test]
fn aspect_ratio_restores_native_ratio_when_interval_becomes_unbounded() {
    let mut app = test_app_with_ui();

    // Born into a definite 800x600 interval (Flutter `_applyAspectRatio`,
    // `rendering/proxy_box.dart:522-579`): loose at ratio 2.0 prices
    // 800x400, the pass drops the native ratio and records its pixels.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(AspectRatio::new(2.0).child(Container::new().size_px(10.0, 20.0))),
    );
    let aspect = only_child(&app, root);

    app.update();
    app.update();
    app.update();
    app.update();

    assert_eq!(
        node(&app, aspect).aspect_ratio,
        None,
        "priced extents drop the Taffy ratio"
    );
    match node(&app, aspect).width {
        Val::Px(width) => assert_close(width, 800.0, 1.0, "priced aspect width style"),
        other => panic!("expected runtime Px width, got {other:?}"),
    }
    match node(&app, aspect).height {
        Val::Px(height) => assert_close(height, 400.0, 1.0, "priced aspect height style"),
        other => panic!("expected runtime Px height, got {other:?}"),
    }
    let marker = app
        .world()
        .entity(aspect)
        .get::<AspectRatioNode>()
        .expect("aspect ratio marker");
    assert!(marker.has_been_priced);
    assert!(
        marker
            .applied_width
            .is_some_and(|width| (width - 800.0).abs() <= 1.0)
    );
    assert!(
        marker
            .applied_height
            .is_some_and(|height| (height - 400.0).abs() <= 1.0)
    );

    // The parent goes doubly unbounded (as when the box is moved into
    // a shrink-wrapping or scrolling ancestor): Flutter throws there
    // (`rendering/proxy_box.dart:525-534`), the runtime pass instead
    // restores the native ratio it dropped and releases its recorded
    // pixel extents back to `auto` — the owner path is only defended
    // while the interval is definite.
    {
        let mut parent_node = app.world_mut().get_mut::<Node>(root).expect("parent node");
        parent_node.width = Val::Auto;
        parent_node.height = Val::Auto;
    }
    app.update();
    app.update();
    app.update();
    app.update();

    let restored = node(&app, aspect);
    assert_eq!(
        restored.aspect_ratio,
        Some(2.0),
        "native ratio restored from the marker"
    );
    assert_eq!(restored.width, Val::Auto, "runtime width fill released");
    assert_eq!(restored.height, Val::Auto, "runtime height fill released");
    let marker = app
        .world()
        .entity(aspect)
        .get::<AspectRatioNode>()
        .expect("aspect ratio marker");
    assert_eq!(marker.applied_width, None);
    assert_eq!(marker.applied_height, None);
    assert!(marker.has_been_priced);

    // Bounded again: the owned path re-prices and drops the ratio.
    {
        let mut parent_node = app.world_mut().get_mut::<Node>(root).expect("parent node");
        parent_node.width = Val::Px(800.0);
        parent_node.height = Val::Px(600.0);
    }
    app.update();
    app.update();
    app.update();
    app.update();

    let repriced = node(&app, aspect);
    assert_eq!(
        repriced.aspect_ratio, None,
        "ratio dropped again once priced"
    );
    match repriced.width {
        Val::Px(width) => assert_close(width, 800.0, 1.0, "re-priced aspect width style"),
        other => panic!("expected runtime Px width, got {other:?}"),
    }
    match repriced.height {
        Val::Px(height) => assert_close(height, 400.0, 1.0, "re-priced aspect height style"),
        other => panic!("expected runtime Px height, got {other:?}"),
    }
}

#[test]
fn aspect_ratio_never_priced_keeps_a_host_extent() {
    let mut app = test_app_with_ui();

    // Without a parent the probe cannot price the box (the
    // `probe.is_none()` exemption), so no runtime fill is ever
    // recorded: a host extent written after spawn must survive the
    // unbounded fallback untouched.
    let aspect = spawn_root(
        &mut app,
        AspectRatio::new(2.0).child(Container::new().size_px(10.0, 10.0)),
    );
    {
        let mut aspect_node = app
            .world_mut()
            .get_mut::<Node>(aspect)
            .expect("aspect node");
        aspect_node.width = Val::Px(200.0);
    }

    app.update();
    app.update();
    app.update();

    let aspect_node = node(&app, aspect);
    assert_eq!(aspect_node.width, Val::Px(200.0), "host width kept");
    assert_eq!(aspect_node.aspect_ratio, Some(2.0));
    let marker = app
        .world()
        .entity(aspect)
        .get::<AspectRatioNode>()
        .expect("aspect ratio marker");
    assert!(marker.owns_extents);
    assert!(!marker.has_been_priced);
    assert_eq!(marker.applied_width, None);
    assert_eq!(marker.applied_height, None);
}

#[test]
fn aspect_ratio_with_explicit_axis_keeps_extent_when_unbounded() {
    let mut app = test_app_with_ui();

    // An explicit axis at spawn makes the box non-owned: Taffy keeps
    // the ratio, the runtime never records a fill, and going
    // doubly-unbounded must not release the host extent.
    let mut ratio_widget = AspectRatio::new(2.0);
    ratio_widget.style_mut().width = Val::Px(300.0);
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(ratio_widget.child(Container::new().size_px(10.0, 10.0))),
    );
    let aspect = only_child(&app, root);
    let marker = app
        .world()
        .entity(aspect)
        .get::<AspectRatioNode>()
        .expect("aspect ratio marker");
    assert!(!marker.owns_extents, "explicit width is not runtime-owned");

    app.update();
    app.update();
    app.update();

    assert_eq!(node(&app, aspect).width, Val::Px(300.0));
    assert_eq!(node(&app, aspect).aspect_ratio, Some(2.0));

    {
        let mut parent_node = app.world_mut().get_mut::<Node>(root).expect("parent node");
        parent_node.width = Val::Auto;
        parent_node.height = Val::Auto;
    }
    app.update();
    app.update();
    app.update();

    assert_eq!(
        node(&app, aspect).width,
        Val::Px(300.0),
        "explicit width survives the unbounded fallback"
    );
    assert_eq!(node(&app, aspect).aspect_ratio, Some(2.0));
    let marker = app
        .world()
        .entity(aspect)
        .get::<AspectRatioNode>()
        .expect("aspect ratio marker");
    assert!(!marker.has_been_priced);
    assert_eq!(marker.applied_width, None);
    assert_eq!(marker.applied_height, None);
}

#[test]
fn fractional_above_one_overflows_capped_outer() {
    let mut app = test_app_with_ui();

    // Flutter gives the child tight `max * factor`
    // (`rendering/shifted_box.dart:1182-1196`) and only constrains the
    // outer box (`size = constraints.constrain(child.size)`): factor
    // 1.5 of an 800 parent sizes the inner node (and the tightened
    // child) to 1200 while the outer box stays at 800.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(
                FractionallySizedBox::new()
                    .width_factor(1.5)
                    .height_factor(0.5)
                    .child(Container::new().size_px(10.0, 10.0)),
            ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let child = only_child(&app, inner);

    app.update();
    app.update();
    app.update();
    app.update();

    let outer_size = computed_size(&app, outer);
    assert_close(outer_size.x, 800.0, 1.0, "fractional outer capped width");
    assert_close(outer_size.y, 300.0, 1.0, "fractional outer height");
    let inner_size = computed_size(&app, inner);
    assert_close(
        inner_size.x,
        1200.0,
        1.0,
        "fractional inner overflowing width",
    );
    assert_close(inner_size.y, 300.0, 1.0, "fractional inner height");
    let child_size = computed_size(&app, child);
    assert_close(
        child_size.x,
        1200.0,
        1.0,
        "fractional tightened child width",
    );
    assert_close(
        child_size.y,
        300.0,
        1.0,
        "fractional tightened child height",
    );
    let outer_node = node(&app, outer);
    assert_eq!(outer_node.max_width, Val::Px(800.0));
    assert_eq!(outer_node.overflow, bevy::ui::Overflow::visible());
}

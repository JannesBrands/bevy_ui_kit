//! `FittedBox` layout fitting tests (WP-14/F04).
//!
//! Flutter references are the `widgets/fitted_box_test.dart`
//! expectations and the `RenderFittedBox` layout/paint rules in
//! `rendering/proxy_box.dart` plus `applyBoxFit` in
//! `painting/box_fit.dart`, noted per test. The fitted pass runs
//! in `UiSystems::PostLayout`, so every app assertion updates
//! until the runtime writes and the following layout pass have
//! settled; the child root's `ComputedNode` stays at its natural
//! (unscaled) size throughout, like Flutter's child layout.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::panic
)]

use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::{Overflow, UiTransform, Val};
use bevy_ui_foundation::layout::FittedBoxNode;
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, assert_point_close, children_of, computed_size, global_centre, node, px,
    spawn_root, test_app, test_app_with_ui,
};

fn only_child(app: &bevy::app::App, parent: Entity) -> Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

/// The fitted child root's visual top-left relative to the outer
/// box's top-left, from the real layout pass: the global centre
/// minus half the *scaled* size, re-based on the outer centre.
/// This is the point Flutter's paint transform places the child
/// at (`rendering/proxy_box.dart:2980-2982`).
fn visual_topleft(app: &bevy::app::App, outer: Entity, kind: Entity) -> Vec2 {
    let transform = app
        .world()
        .entity(kind)
        .get::<UiTransform>()
        .expect("fitted child transform");
    let kind_size = computed_size(app, kind);
    let scaled = Vec2::new(
        kind_size.x * transform.scale.x,
        kind_size.y * transform.scale.y,
    );
    global_centre(app, kind) - global_centre(app, outer) + computed_size(app, outer) * 0.5
        - scaled * 0.5
}

fn kind_transform(app: &bevy::app::App, kind: Entity) -> UiTransform {
    *app.world()
        .entity(kind)
        .get::<UiTransform>()
        .expect("fitted child transform")
}

fn settle(app: &mut bevy::app::App) {
    for _ in 0..5 {
        app.update();
    }
}

#[test]
fn contain_in_tight_parent_scales_child() {
    let mut app = test_app_with_ui();

    // `fitted_box_test.dart` › `Can contain child`:
    // `SizedBox.square(200)` (tight) around a 100x50 child gives
    // a 200x200 `RenderFittedBox` whose child paints at scale 2
    // into a 200x100 destination. Scaled up to 800x600 around a
    // 100x100 child: tight constraints return the smallest size
    // (`proxy_box.dart:2929`), the contain scale is
    // min(800/100, 600/100) = 6, and the 600x600 destination is
    // centred, so the visual top-left is (100, 0). The child's
    // layout size stays 100x100 — only its transform scales.
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(800.0, 600.0).child(
            FittedBox::new()
                .fit(FittedBoxFit::Contain)
                .child(Container::new().size_px(100.0, 100.0)),
        ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let kind = only_child(&app, inner);
    settle(&mut app);

    let outer_size = computed_size(&app, outer);
    assert_close(outer_size.x, 800.0, 1.0, "tight contain outer width");
    assert_close(outer_size.y, 600.0, 1.0, "tight contain outer height");
    let kind_size = computed_size(&app, kind);
    assert_close(kind_size.x, 100.0, 1.0, "child layout width stays unscaled");
    assert_close(
        kind_size.y,
        100.0,
        1.0,
        "child layout height stays unscaled",
    );
    assert_eq!(kind_transform(&app, kind).scale, Vec2::new(6.0, 6.0));
    assert_point_close(
        visual_topleft(&app, outer, kind),
        Vec2::new(100.0, 0.0),
        1.5,
        "contain destination is centred in the box",
    );
}

#[test]
fn contain_in_loose_parent_keeps_natural_size() {
    let mut app = test_app_with_ui();

    // Loose incoming constraints (`proxy_box.dart:2929`): the
    // preserve-aspect size of a 100x100 child inside loose
    // 800x600 is the child itself, so the scale is 1 — a
    // `FittedBox` only enlarges its child under tight (or
    // explicitly sized) constraints, like Flutter.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                FittedBox::new()
                    .fit(FittedBoxFit::Contain)
                    .child(Container::new().size_px(100.0, 100.0)),
            ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let kind = only_child(&app, inner);
    settle(&mut app);

    let outer_size = computed_size(&app, outer);
    assert_close(outer_size.x, 100.0, 1.0, "loose contain outer width");
    assert_close(outer_size.y, 100.0, 1.0, "loose contain outer height");
    assert_eq!(kind_transform(&app, kind).scale, Vec2::ONE);
    assert_point_close(
        visual_topleft(&app, outer, kind),
        Vec2::ZERO,
        1.5,
        "loose contain child fills its own box",
    );
}

#[test]
fn cover_crops_from_the_aligned_corner() {
    // `fitted_box_test.dart` › `Child can cover`: scale 4 for a
    // 100x50 child in a tight square 200. Here a 400x100 child in
    // a tight 100x100 box at scale 1: `cover` shows the centred
    // (or corner-anchored) 100-wide slice, so the whole child's
    // visual top-left sits at -(400-100)/2 = -150 for `Center`
    // and at -300 for `BottomRight` (`applyBoxFit` cover source
    // inscribe, `painting/box_fit.dart:172-181`).
    for (alignment, expected) in [
        (Alignment::Center, Vec2::new(-150.0, 0.0)),
        (Alignment::TopLeft, Vec2::ZERO),
        (Alignment::BottomRight, Vec2::new(-300.0, 0.0)),
    ] {
        let mut app = test_app_with_ui();
        let root = spawn_root(
            &mut app,
            SizedBox::from_size(100.0, 100.0).child(
                FittedBox::new()
                    .fit(FittedBoxFit::Cover)
                    .alignment(alignment)
                    .child(Container::new().size_px(400.0, 100.0)),
            ),
        );
        let outer = only_child(&app, root);
        let inner = only_child(&app, outer);
        let kind = only_child(&app, inner);
        settle(&mut app);

        assert_eq!(
            kind_transform(&app, kind).scale,
            Vec2::ONE,
            "cover scale for {alignment:?}"
        );
        assert_point_close(
            visual_topleft(&app, outer, kind),
            expected,
            1.5,
            &format!("cover visual top-left for {alignment:?}"),
        );
    }
}

#[test]
fn scale_down_matches_flutters_child_size_rule() {
    // `fitted_box_test.dart` › `BoxFit.scaleDown matches size of
    // child`: `SizedBox(width: 200)` (tight width, loose height)
    // around a 100x50 child gives a 200x50 box at scale 1 with
    // the child centred at x=50; a 400x200 child gives 200x100
    // at scale 0.5 (`proxy_box.dart:2918-2922` loosen+constrain).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::new().width(Val::Px(200.0)).child(
            FittedBox::new()
                .fit(FittedBoxFit::ScaleDown)
                .child(Container::new().size_px(100.0, 50.0)),
        ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let kind = only_child(&app, inner);
    settle(&mut app);

    let outer_size = computed_size(&app, outer);
    assert_close(
        outer_size.x,
        200.0,
        1.0,
        "scaleDown tight-width outer width",
    );
    assert_close(outer_size.y, 50.0, 1.0, "scaleDown does not upscale height");
    assert_eq!(kind_transform(&app, kind).scale, Vec2::ONE);
    assert_point_close(
        visual_topleft(&app, outer, kind),
        Vec2::new(50.0, 0.0),
        1.5,
        "small scaleDown child is centred in the tight width",
    );

    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::new().width(Val::Px(200.0)).child(
            FittedBox::new()
                .fit(FittedBoxFit::ScaleDown)
                .child(Container::new().size_px(400.0, 200.0)),
        ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let kind = only_child(&app, inner);
    settle(&mut app);

    let outer_size = computed_size(&app, outer);
    assert_close(outer_size.x, 200.0, 1.0, "scaleDown oversized outer width");
    assert_close(outer_size.y, 100.0, 1.0, "scaleDown oversized outer height");
    assert_eq!(kind_transform(&app, kind).scale, Vec2::new(0.5, 0.5));
    assert_point_close(
        visual_topleft(&app, outer, kind),
        Vec2::ZERO,
        1.5,
        "scaled-down child fills the box",
    );
}

#[test]
fn contain_tight_width_only_sizes_by_aspect() {
    // `fitted_box_test.dart` › `Can size according to aspect
    // ratio`: `SizedBox(width: 200)` around a 100x50 child gives
    // a 200x100 box (the tight minimum width raises the preserved
    // size along the child aspect).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::new().width(Val::Px(200.0)).child(
            FittedBox::new()
                .fit(FittedBoxFit::Contain)
                .child(Container::new().size_px(100.0, 50.0)),
        ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let kind = only_child(&app, inner);
    settle(&mut app);

    let outer_size = computed_size(&app, outer);
    assert_close(outer_size.x, 200.0, 1.0, "tight-width contain outer width");
    assert_close(outer_size.y, 100.0, 1.0, "tight-width contain outer height");
    assert_eq!(kind_transform(&app, kind).scale, Vec2::new(2.0, 2.0));
}

#[test]
fn fill_distorts_and_fit_height_shows_the_cropped_whole_child() {
    // Tight 200x200, child 100x50.
    // `fill`: per-axis scale (2, 4), visual top-left (0, 0)
    // (`painting/box_fit.dart:156-158`).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(200.0, 200.0).child(
            FittedBox::new()
                .fit(FittedBoxFit::Fill)
                .child(Container::new().size_px(100.0, 50.0)),
        ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let kind = only_child(&app, inner);
    settle(&mut app);
    assert_eq!(kind_transform(&app, kind).scale, Vec2::new(2.0, 4.0));
    assert_point_close(
        visual_topleft(&app, outer, kind),
        Vec2::ZERO,
        1.5,
        "fill child covers the box exactly",
    );

    // `fitHeight` (`painting/box_fit.dart:195-210`): the source
    // crops to 50x50, destination is the box, uniform scale 4;
    // the whole scaled child (400x200) centres on the box, so
    // its visual top-left is (-100, 0).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(200.0, 200.0).child(
            FittedBox::new()
                .fit(FittedBoxFit::FitHeight)
                .child(Container::new().size_px(100.0, 50.0)),
        ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let kind = only_child(&app, inner);
    settle(&mut app);
    assert_eq!(kind_transform(&app, kind).scale, Vec2::new(4.0, 4.0));
    assert_point_close(
        visual_topleft(&app, outer, kind),
        Vec2::new(-100.0, 0.0),
        1.5,
        "fitHeight whole child overflows symmetrically",
    );
}

#[test]
fn custom_alignment_positions_fractionally() {
    let mut app = test_app_with_ui();

    // `Alignment(0.2, 0.6)` (`painting/alignment.dart:421-425`):
    // the contain destination is 100x100 (scale 2 on the 50x50
    // child) inside tight 200x100, so the visual top-left is
    // ((200-100) * 1.2 / 2, 0) = (60, 0) — continuous, not
    // snapped to a discrete corner.
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(200.0, 100.0).child(
            FittedBox::new()
                .fit(FittedBoxFit::Contain)
                .alignment(Alignment::custom(0.2, 0.6))
                .child(Container::new().size_px(50.0, 50.0)),
        ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let kind = only_child(&app, inner);
    settle(&mut app);

    assert_eq!(kind_transform(&app, kind).scale, Vec2::new(2.0, 2.0));
    assert_point_close(
        visual_topleft(&app, outer, kind),
        Vec2::new(60.0, 0.0),
        1.5,
        "custom alignment inscribe offset",
    );
}

#[test]
fn indefinite_parent_keeps_natural_size_and_scale_one() {
    let mut app = test_app_with_ui();

    // No definite ancestor: the incoming interval is unbounded,
    // the preserve-aspect size is the child itself, and every fit
    // scales by 1 (`proxy_box.dart:2929` with infinite maxima).
    let root = spawn_root(
        &mut app,
        Container::new().child(
            FittedBox::new()
                .fit(FittedBoxFit::Cover)
                .child(Container::new().size_px(120.0, 80.0)),
        ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let kind = only_child(&app, inner);
    settle(&mut app);

    let outer_size = computed_size(&app, outer);
    assert_close(outer_size.x, 120.0, 1.0, "indefinite outer width");
    assert_close(outer_size.y, 80.0, 1.0, "indefinite outer height");
    assert_eq!(kind_transform(&app, kind).scale, Vec2::ONE);
    assert_close(
        px(kind_transform(&app, kind).translation.x),
        0.0,
        1.0,
        "indefinite child translation x",
    );
}

#[test]
fn explicit_outer_size_is_measured_not_overwritten() {
    let mut app = test_app_with_ui();

    // An explicitly sized `FittedBox` (either axis) keeps its
    // size; the child is contained into the measured box:
    // 100x50 into 200x200 is scale 2 with a (0, 50) top-left.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                FittedBox::new()
                    .fit(FittedBoxFit::Contain)
                    .size_px(200.0, 200.0)
                    .child(Container::new().size_px(100.0, 50.0)),
            ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let kind = only_child(&app, inner);
    settle(&mut app);

    let outer_size = computed_size(&app, outer);
    assert_close(outer_size.x, 200.0, 1.0, "explicit outer width stands");
    assert_close(outer_size.y, 200.0, 1.0, "explicit outer height stands");
    assert_eq!(kind_transform(&app, kind).scale, Vec2::new(2.0, 2.0));
    assert_point_close(
        visual_topleft(&app, outer, kind),
        Vec2::new(0.0, 50.0),
        1.5,
        "contained child is centred in the explicit box",
    );
    let marker = app
        .world()
        .entity(outer)
        .get::<FittedBoxNode>()
        .expect("fitted marker");
    assert!(!marker.owns_extents, "explicit size is not runtime-owned");
}

#[test]
fn empty_and_zero_children_take_the_smallest_size() {
    // `fitted_box_test.dart` › `FittedBox without child does not
    // throw` (tight 200x200 -> smallest 200x200) and the
    // zero-size-child regression (`SizedBox.shrink()` inside a
    // tight square must not throw or produce NaN scales).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(200.0, 200.0).child(FittedBox::new()),
    );
    let outer = only_child(&app, root);
    settle(&mut app);
    let outer_size = computed_size(&app, outer);
    assert_close(outer_size.x, 200.0, 1.0, "childless fitted width");
    assert_close(outer_size.y, 200.0, 1.0, "childless fitted height");

    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(200.0, 200.0).child(
            FittedBox::new()
                .fit(FittedBoxFit::ScaleDown)
                .child(SizedBox::new().shrink()),
        ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let kind = only_child(&app, inner);
    settle(&mut app);
    let outer_size = computed_size(&app, outer);
    assert_close(outer_size.x, 200.0, 1.0, "zero-child fitted width");
    assert_eq!(
        kind_transform(&app, kind).scale,
        Vec2::ONE,
        "zero child keeps a finite scale"
    );
}

#[test]
fn marker_retune_refits_on_the_next_pass() {
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(200.0, 200.0).child(
            FittedBox::new()
                .fit(FittedBoxFit::Contain)
                .child(Container::new().size_px(100.0, 50.0)),
        ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let kind = only_child(&app, inner);
    settle(&mut app);
    assert_eq!(kind_transform(&app, kind).scale, Vec2::new(2.0, 2.0));

    // `RenderFittedBox.fit` is a live property
    // (`rendering/proxy_box.dart:2828-2843`): retuning the marker
    // re-fits without a respawn.
    app.world_mut()
        .entity_mut(outer)
        .get_mut::<FittedBoxNode>()
        .expect("fitted marker")
        .fit = FittedBoxFit::Fill;
    settle(&mut app);
    assert_eq!(kind_transform(&app, kind).scale, Vec2::new(2.0, 4.0));
}

#[test]
fn clip_builder_controls_outer_overflow() {
    // Flutter defaults `clipBehavior: Clip.none`
    // (`widgets/basic.dart:2128`): the fitted child may paint
    // past the box. `clip(true)` maps to `Clip.hardEdge`.
    let mut app = test_app();
    let clipped = spawn_root(&mut app, FittedBox::new().clip(true));
    assert_eq!(node(&app, clipped).overflow, Overflow::clip());

    let unclipped = spawn_root(&mut app, FittedBox::new());
    assert_eq!(node(&app, unclipped).overflow, Overflow::visible());
}

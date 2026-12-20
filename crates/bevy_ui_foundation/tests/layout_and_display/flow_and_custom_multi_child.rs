//! `Flow` and `CustomMultiChildLayout` layout tests (WP-27-2/C-L21).
//!
//! Flutter references: `test/widgets/flow_test.dart`
//! (`TestFlowDelegate`: loose child constraints, `paintChild` with
//! `Matrix4.translationValues(0, dy, 0)` at `dy` starting at the
//! start offset and advancing by 75% of each child height;
//! `OpacityFlowDelegate(0.2)`; `_TranslateFlowDelegate(Offset(0, 50))`
//! inside a 100x100 flow), `test/widgets/custom_multi_child_layout_test.dart`
//! (`TestMultiChildLayoutDelegate`: `getSize` 200x300, children
//! 150x100 / 100x200 laid out loose; `PreferredSizeDelegate`
//! 300x200 -> 350x250 on delegate swap), and the `FollowTheLeader`
//! example from `rendering/custom_layout.dart:81-99` (leader loose
//! at the origin, follower tight at the leader's size in the
//! bottom-right corner). The delegate passes run in
//! `UiSystems::PostLayout`, so every app assertion updates until
//! the stamps and the following layout passes have settled.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::panic
)]

use bevy::app::App;
use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::{Node, Overflow, UiTransform, Val};
use bevy_ui_foundation::display::EffectiveOpacity;
use bevy_ui_foundation::layout::{CustomMultiChildLayoutNode, FlowNode, MultiChildLayoutContext};
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, assert_point_close, children_of, computed_size, global_centre, node, px,
    spawn_root, test_app_with_ui,
};

fn only_child(app: &App, parent: Entity) -> Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

fn settle(app: &mut App) {
    for _ in 0..6 {
        app.update();
    }
}

/// The painted child root's visual top-left relative to the
/// parent's top-left, from the real layout pass: the global centre
/// rebased on the parent, minus half the *painted* (scaled) size
/// — the point a Flutter `paintChild` matrix places the child at.
fn visual_topleft(app: &App, parent: Entity, child: Entity) -> Vec2 {
    let transform = app.world().entity(child).get::<UiTransform>();
    let scale = transform.map_or(Vec2::ONE, |value| value.scale);
    let painted = computed_size(app, child) * scale;
    global_centre(app, child) - global_centre(app, parent) + computed_size(app, parent) * 0.5
        - painted * 0.5
}

fn child_transform(app: &App, child: Entity) -> UiTransform {
    *app.world()
        .entity(child)
        .get::<UiTransform>()
        .expect("flow-painted child transform")
}

fn flow_cascade_delegate(start_offset: f32) -> FlowDelegate {
    // `flow_test.dart` › `TestFlowDelegate`: loose child
    // constraints; dy starts at the start offset and advances by
    // 75% of each child's height.
    FlowDelegate::new(move |context| {
        let mut dy = start_offset;
        for index in 0..context.child_count() {
            context.paint_child(index, FlowChildPaint::new(Vec2::new(0.0, dy)));
            dy = 0.75_f32.mul_add(context.get_child_size(index).expect("in range").y, dy);
        }
    })
    .constraints_for_child(|_index, constraints| constraints.loosen())
}

#[test]
fn flow_paints_children_at_the_cascade_translations() {
    // `flow_test.dart` › `Flow control test` geometry: 100x100
    // children painted at dy = 0, 75, 150, ... (start offset 0),
    // so a tap at (20, 90) lands on child 1 (75..175); with a
    // start offset of 50 the same point lands on child 0
    // (50..150). Layout stays at the zero offset throughout.
    for (start_offset, expected_ys) in [(0.0, [0.0, 75.0, 150.0]), (50.0, [50.0, 125.0, 200.0])] {
        let mut app = test_app_with_ui();
        let root = spawn_root(
            &mut app,
            SizedBox::from_size(800.0, 600.0).child(
                Flow::new(flow_cascade_delegate(start_offset)).children([
                    Container::new().size_px(100.0, 100.0),
                    Container::new().size_px(100.0, 100.0),
                    Container::new().size_px(100.0, 100.0),
                ]),
            ),
        );
        let flow = only_child(&app, root);
        let kids = children_of(&app, flow);
        assert_eq!(kids.len(), 3);
        settle(&mut app);

        // Tight 800x600 incoming: the default biggest `getSize`
        // constrained into it sizes the flow.
        assert_close(computed_size(&app, flow).x, 800.0, 1.0, "flow width");
        assert_close(computed_size(&app, flow).y, 600.0, 1.0, "flow height");
        for (index, kid) in kids.iter().enumerate() {
            // Flutter layout offset is always zero; the paint
            // matrix carries the cascade.
            let kid_node = node(&app, *kid);
            assert_eq!(kid_node.left, Val::Px(0.0), "child {index} layout left");
            assert_eq!(kid_node.top, Val::Px(0.0), "child {index} layout top");
            assert_point_close(
                visual_topleft(&app, flow, *kid),
                Vec2::new(0.0, expected_ys[index]),
                1.5,
                &format!("child {index} painted top-left"),
            );
            let transform = child_transform(&app, *kid);
            assert_eq!(transform.translation.y, Val::Px(expected_ys[index]));
            assert_eq!(transform.translation.x, Val::Px(0.0));
            assert_eq!(transform.scale, Vec2::ONE);
            // The loose stamp: minima 0, maxima at the flow size.
            assert_close(px(kid_node.min_width), 0.0, 0.01, "loose min width");
            assert_close(px(kid_node.max_width), 800.0, 1.0, "loose max width");
        }
    }
}

#[test]
fn flow_opacity_delegate_dims_every_painted_child() {
    // `flow_test.dart` › `Flow opacity layer`:
    // `OpacityFlowDelegate(0.2)` pushes an opacity layer with
    // alpha 0.2*255 = 51 over every child.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(800.0, 600.0).child(
            Flow::new(FlowDelegate::new(|context| {
                for index in 0..context.child_count() {
                    context.paint_child(index, FlowChildPaint::default().opacity(0.2));
                }
            }))
            .children([
                Container::new().size_px(100.0, 100.0),
                Container::new().size_px(100.0, 100.0),
            ]),
        ),
    );
    let flow = only_child(&app, root);
    let kids = children_of(&app, flow);
    settle(&mut app);

    for kid in kids {
        let world = app.world();
        let local = world.entity(kid).get::<UiOpacity>().expect("local opacity");
        assert!(
            (local.0 - 0.2).abs() <= 0.01,
            "local opacity 0.2, got {}",
            local.0
        );
        let effective = world
            .entity(kid)
            .get::<EffectiveOpacity>()
            .expect("effective opacity propagated");
        assert!(
            (effective.0 - 0.2).abs() <= 0.01,
            "effective opacity 0.2 (alpha 51), got {}",
            effective.0
        );
    }
}

#[test]
fn flow_transform_scale_is_about_the_top_left_origin() {
    // A `_TranslateFlowDelegate`-style paint with scale: paint
    // translation (10, 20) and scale 2 for a 100x50 child. Flutter's
    // matrix acts about the origin, so the painted top-left lands
    // at (10, 20); Bevy's centre pivot is compensated to (60, 45)
    // on the `UiTransform` (centre (50, 25) -> scaled (100, 50)).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(800.0, 600.0).child(
            Flow::new(
                FlowDelegate::new(|context| {
                    context.paint_child(
                        0,
                        FlowChildPaint::new(Vec2::new(10.0, 20.0)).scale(Vec2::new(2.0, 2.0)),
                    );
                })
                // Loosened child constraints keep the child's
                // natural 100x50 layout size under the tight flow
                // (the `TestFlowDelegate` shape); the default
                // incoming constraints would stretch it to 800x600.
                .constraints_for_child(|_index, constraints| constraints.loosen()),
            )
            .child(Container::new().size_px(100.0, 50.0)),
        ),
    );
    let flow = only_child(&app, root);
    let kid = only_child(&app, flow);
    settle(&mut app);

    let transform = child_transform(&app, kid);
    assert_eq!(transform.scale, Vec2::new(2.0, 2.0));
    assert_eq!(transform.translation.x, Val::Px(60.0));
    assert_eq!(transform.translation.y, Val::Px(45.0));
    // The child's layout size is untouched by the paint transform
    // (Flutter lays children out once, paints them transformed).
    assert_close(
        computed_size(&app, kid).x,
        100.0,
        1.0,
        "layout width unscaled",
    );
    assert_close(
        computed_size(&app, kid).y,
        50.0,
        1.0,
        "layout height unscaled",
    );
    assert_point_close(
        visual_topleft(&app, flow, kid),
        Vec2::new(10.0, 20.0),
        1.5,
        "painted top-left at the origin-pivot translation",
    );
}

#[test]
fn flow_child_the_delegate_never_paints_stays_hidden_at_the_origin() {
    // Flutter: a child `paintChildren` never calls `paintChild`
    // for gets no transform and does not paint (or hit-test).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(800.0, 600.0).child(
            Flow::new(
                FlowDelegate::new(|context| {
                    context.paint_child(0, FlowChildPaint::new(Vec2::new(30.0, 40.0)));
                })
                .constraints_for_child(|_index, constraints| constraints.loosen()),
            )
            .children([
                Container::new().size_px(100.0, 100.0),
                Container::new().size_px(100.0, 100.0),
            ]),
        ),
    );
    let flow = only_child(&app, root);
    let kids = children_of(&app, flow);
    settle(&mut app);

    let painted = kids[0];
    let skipped = kids[1];
    assert_ne!(
        app.world().entity(painted).get::<Visibility>().copied(),
        Some(Visibility::Hidden),
        "painted child is not hidden"
    );
    assert_eq!(
        app.world().entity(skipped).get::<Visibility>().copied(),
        Some(Visibility::Hidden),
        "never-painted child is hidden"
    );
    let skipped_opacity = app
        .world()
        .entity(skipped)
        .get::<UiOpacity>()
        .expect("skipped child opacity");
    assert_eq!(skipped_opacity.0, 0.0);
    assert_eq!(child_transform(&app, skipped), UiTransform::IDENTITY);
    // Both children are still laid out (their sizes price the
    // context on the next pass), at the zero layout offset.
    assert_close(
        computed_size(&app, skipped).x,
        100.0,
        1.0,
        "skipped child still laid out",
    );
}

#[test]
fn flow_get_size_is_constrained_and_clip_defaults_to_hard_edge() {
    // `rendering/flow.dart:269`: an oversized delegate size clamps
    // into the interval; `flow_test.dart` › clipBehavior: the
    // default is `Clip.hardEdge`.
    for (delegate_width, expected_width, clip, expected_overflow) in [
        (200.0, 200.0, true, Overflow::clip()),
        (1000.0, 800.0, true, Overflow::clip()),
        (200.0, 200.0, false, Overflow::visible()),
    ] {
        let mut app = test_app_with_ui();
        let delegate =
            FlowDelegate::default().get_size(move |_constraints| Vec2::new(delegate_width, 300.0));
        let mut flow_widget = Flow::new(delegate).clip(clip);
        flow_widget = flow_widget.child(Container::new().size_px(100.0, 100.0));
        let root = spawn_root(
            &mut app,
            Container::new()
                .size_px(800.0, 600.0)
                .align_items(bevy::ui::AlignItems::FlexStart)
                .child(flow_widget),
        );
        let flow = only_child(&app, root);
        settle(&mut app);

        assert_close(
            computed_size(&app, flow).x,
            expected_width,
            1.0,
            "flow width from getSize constrained into 800",
        );
        assert_close(computed_size(&app, flow).y, 300.0, 1.0, "flow height");
        assert_eq!(node(&app, flow).overflow, expected_overflow);
        let marker = app
            .world()
            .entity(flow)
            .get::<FlowNode>()
            .expect("flow marker");
        assert_close(
            marker.applied_width.expect("recorded fill"),
            expected_width,
            1.0,
            "recorded runtime fill",
        );
    }
}

#[test]
fn flow_marker_delegate_swap_repaints_without_respawn() {
    // Flutter's delegate setter (`rendering/flow.dart:208-228`):
    // swapping the delegate repaints with `shouldRepaint`; the
    // Bevy marker swap re-prices on the next pass and the child
    // entity is the same one.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(800.0, 600.0).child(Flow::new(flow_cascade_delegate(0.0)).children([
            Container::new().size_px(100.0, 100.0),
            Container::new().size_px(100.0, 100.0),
        ])),
    );
    let flow = only_child(&app, root);
    let kids_before = children_of(&app, flow);
    settle(&mut app);
    assert_point_close(
        visual_topleft(&app, flow, kids_before[1]),
        Vec2::new(0.0, 75.0),
        1.5,
        "cascade before the swap",
    );

    app.world_mut()
        .entity_mut(flow)
        .get_mut::<FlowNode>()
        .expect("flow marker")
        .delegate = FlowDelegate::new(|context| {
        for index in 0..context.child_count() {
            context.paint_child(
                index,
                FlowChildPaint::new(Vec2::new(0.0, if index == 0 { 0.0 } else { 50.0 })),
            );
        }
    });
    settle(&mut app);

    assert_eq!(
        children_of(&app, flow),
        kids_before,
        "child entities preserved"
    );
    assert_point_close(
        visual_topleft(&app, flow, kids_before[1]),
        Vec2::new(0.0, 50.0),
        1.5,
        "cascade after the delegate swap",
    );
}

/// The `FollowTheLeader` delegate from
/// `rendering/custom_layout.dart:81-99` over a 200x300 layout.
fn follow_the_leader_delegate() -> CustomMultiChildLayoutDelegate {
    CustomMultiChildLayoutDelegate::new(|context: &mut MultiChildLayoutContext| {
        let size = context.size();
        let mut leader = Vec2::ZERO;
        if context.has_child(0) {
            leader = context.layout_child(0, BoxConstraints::loose(size.x, size.y));
            context.position_child(0, Vec2::ZERO);
        }
        if context.has_child(1) {
            context.layout_child(1, BoxConstraints::tight(leader.x, leader.y));
            context.position_child(1, size - leader);
        }
    })
    .get_size(|_constraints| Vec2::new(200.0, 300.0))
}

#[test]
fn custom_multi_child_layout_follows_the_leader() {
    // `custom_multi_child_layout_test.dart` › control test numbers
    // (getSize 200x300; loose children measure 150x100 / 100x200)
    // through the FollowTheLeader example: the follower is forced
    // tight to the leader's 150x100 and sits at (50, 200).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                CustomMultiChildLayout::new(follow_the_leader_delegate()).children([
                    Container::new().size_px(150.0, 100.0),
                    Container::new().size_px(100.0, 200.0),
                ]),
            ),
    );
    let layout = only_child(&app, root);
    let kids_before = children_of(&app, layout);
    settle(&mut app);

    assert_close(computed_size(&app, layout).x, 200.0, 1.0, "getSize width");
    assert_close(computed_size(&app, layout).y, 300.0, 1.0, "getSize height");

    let leader = kids_before[0];
    let follower = kids_before[1];
    assert_close(computed_size(&app, leader).x, 150.0, 1.0, "leader width");
    assert_close(computed_size(&app, leader).y, 100.0, 1.0, "leader height");
    assert_point_close(
        visual_topleft(&app, layout, leader),
        Vec2::ZERO,
        1.5,
        "leader at the origin",
    );

    // layoutChild tight(leaderSize): the follower's measured
    // 100x200 is forced to 150x100 by the stamp.
    assert_close(
        computed_size(&app, follower).x,
        150.0,
        1.0,
        "follower tight width",
    );
    assert_close(
        computed_size(&app, follower).y,
        100.0,
        1.0,
        "follower tight height",
    );
    assert_point_close(
        visual_topleft(&app, layout, follower),
        Vec2::new(50.0, 200.0),
        1.5,
        "follower at size - leaderSize",
    );
    let follower_node = node(&app, follower);
    assert_close(
        px(follower_node.min_width),
        150.0,
        1.0,
        "tight min width stamp",
    );
    assert_close(
        px(follower_node.max_width),
        150.0,
        1.0,
        "tight max width stamp",
    );
    assert_close(
        px(follower_node.min_height),
        100.0,
        1.0,
        "tight min height stamp",
    );
    assert_close(
        px(follower_node.max_height),
        100.0,
        1.0,
        "tight max height stamp",
    );
    assert_eq!(
        follower_node.left,
        Val::Px(50.0),
        "positionChild left stamp"
    );
    assert_eq!(follower_node.top, Val::Px(200.0), "positionChild top stamp");

    // Unlike `LayoutBuilder`, the pass never rebuilds children:
    // the same entities remain the layout's children.
    settle(&mut app);
    assert_eq!(
        children_of(&app, layout),
        kids_before,
        "child entities preserved"
    );
}

#[test]
fn custom_multi_child_layout_child_constraints_clamp_sizes() {
    // `layoutChild` size constraints: tight width 80 with loose
    // height forces the 150x100 child to 80 wide; a capped loose
    // interval caps the second child to 90x90.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                CustomMultiChildLayout::new(follow_the_leader_delegate().perform_layout(
                    |context| {
                        let size = context.size();
                        context.layout_child(0, BoxConstraints::tight_for(Some(80.0), None));
                        context.position_child(0, Vec2::new(10.0, 20.0));
                        context.layout_child(1, BoxConstraints::new(0.0, 90.0, 0.0, 90.0));
                        context.position_child(1, Vec2::new(size.x - 90.0, size.y - 90.0));
                    },
                ))
                .children([
                    Container::new().size_px(150.0, 100.0),
                    Container::new().size_px(100.0, 200.0),
                ]),
            ),
    );
    let layout = only_child(&app, root);
    let kids = children_of(&app, layout);
    settle(&mut app);

    assert_close(computed_size(&app, layout).x, 200.0, 1.0, "layout width");
    assert_close(computed_size(&app, layout).y, 300.0, 1.0, "layout height");
    assert_close(
        computed_size(&app, kids[0]).x,
        80.0,
        1.0,
        "tight-forced width",
    );
    assert_close(
        computed_size(&app, kids[0]).y,
        100.0,
        1.0,
        "loose height kept",
    );
    assert_point_close(
        visual_topleft(&app, layout, kids[0]),
        Vec2::new(10.0, 20.0),
        1.5,
        "first child offset",
    );
    assert_close(computed_size(&app, kids[1]).x, 90.0, 1.0, "capped width");
    assert_close(computed_size(&app, kids[1]).y, 90.0, 1.0, "capped height");
    assert_point_close(
        visual_topleft(&app, layout, kids[1]),
        Vec2::new(110.0, 210.0),
        1.5,
        "second child offset",
    );
    let first_node = node(&app, kids[0]);
    assert_eq!(first_node.min_height, Val::Px(0.0), "loose height minimum");
    assert_eq!(
        first_node.max_height,
        Val::Auto,
        "loose height maximum unbounded"
    );
}

#[test]
fn custom_multi_child_layout_delegate_swap_reprices_the_size() {
    // `custom_multi_child_layout_test.dart` › `Loose constraints`:
    // `PreferredSizeDelegate` 300x200, then 350x250 after the
    // delegate is replaced (the marker swap is the Bevy setter).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                CustomMultiChildLayout::new(
                    follow_the_leader_delegate().get_size(|_constraints| Vec2::new(300.0, 200.0)),
                )
                .children([
                    Container::new().size_px(150.0, 100.0),
                    Container::new().size_px(100.0, 200.0),
                ]),
            ),
    );
    let layout = only_child(&app, root);
    settle(&mut app);
    assert_close(
        computed_size(&app, layout).x,
        300.0,
        1.0,
        "preferred width 300",
    );
    assert_close(
        computed_size(&app, layout).y,
        200.0,
        1.0,
        "preferred height 200",
    );

    let kids_before = children_of(&app, layout);
    app.world_mut()
        .entity_mut(layout)
        .get_mut::<CustomMultiChildLayoutNode>()
        .expect("custom layout marker")
        .delegate = follow_the_leader_delegate().get_size(|_constraints| Vec2::new(350.0, 250.0));
    settle(&mut app);

    assert_close(
        computed_size(&app, layout).x,
        350.0,
        1.0,
        "preferred width 350",
    );
    assert_close(
        computed_size(&app, layout).y,
        250.0,
        1.0,
        "preferred height 250",
    );
    assert_eq!(
        children_of(&app, layout),
        kids_before,
        "child entities preserved"
    );
    // The follower follows the new size: (350-150, 250-100).
    assert_point_close(
        visual_topleft(&app, layout, kids_before[1]),
        Vec2::new(200.0, 150.0),
        1.5,
        "follower repositioned by the new delegate size",
    );
}

#[test]
fn list_body_is_a_flex_free_column_with_stretch() {
    // The documented `ListBody` equivalence (WP-27-2/C-L21,
    // `layout/mod.rs` module docs): `RenderListBody` lays children
    // sequentially at natural main-axis size and forces the cross
    // dimension; a flex-free `Column` with stretch reproduces it —
    // heights 40 then 30 stack at y 0/40, widths stretch to the
    // definite 300 cross extent, nothing grows.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                Column::new()
                    .main_axis_size(MainAxisSize::Min)
                    .w_px(300.0)
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .child(Container::new().h_px(40.0))
                    .child(Container::new().h_px(30.0)),
            ),
    );
    let column = only_child(&app, root);
    let kids = children_of(&app, column);
    settle(&mut app);

    assert_close(
        computed_size(&app, column).x,
        300.0,
        1.0,
        "column cross extent",
    );
    assert_close(
        computed_size(&app, column).y,
        70.0,
        1.0,
        "column main extent is the sum",
    );
    for (kid, expected_w, expected_h, expected_top) in
        [(kids[0], 300.0, 40.0, 0.0), (kids[1], 300.0, 30.0, 40.0)]
    {
        assert_close(
            computed_size(&app, kid).x,
            expected_w,
            1.0,
            "stretched width",
        );
        assert_close(
            computed_size(&app, kid).y,
            expected_h,
            1.0,
            "natural height",
        );
        assert_point_close(
            visual_topleft(&app, column, kid),
            Vec2::new(0.0, expected_top),
            1.5,
            "sequential main-axis position",
        );
    }
}

#[test]
fn flow_and_custom_layouts_default_delegates_keep_children_at_the_origin() {
    // The no-closure fallbacks: a default-delegate flow paints
    // every child at the origin (identity), a default-delegate
    // custom layout lays every child loose at the origin; neither
    // crashes on the empty child list.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                Flow::new_default()
                    .size_px(200.0, 100.0)
                    .child(Container::new().size_px(50.0, 50.0)),
            )
            .child(
                CustomMultiChildLayout::new_default()
                    .size_px(200.0, 100.0)
                    .child(Container::new().size_px(50.0, 50.0)),
            )
            .child(Flow::new_default()),
    );
    let kids = children_of(&app, root);
    settle(&mut app);

    let flow_kid = only_child(&app, kids[0]);
    assert_point_close(
        visual_topleft(&app, kids[0], flow_kid),
        Vec2::ZERO,
        1.5,
        "default flow child at the origin",
    );
    assert_eq!(child_transform(&app, flow_kid), UiTransform::IDENTITY);
    let custom_kid = only_child(&app, kids[1]);
    assert_point_close(
        visual_topleft(&app, kids[1], custom_kid),
        Vec2::ZERO,
        1.5,
        "default custom child at the origin",
    );
    // The empty flow inside the 800x600 loose parent takes the
    // biggest size the interval allows (the default `getSize`).
    let empty_size = computed_size(&app, kids[2]);
    assert!(empty_size.x.is_finite() && empty_size.y.is_finite());
}

#[test]
fn flow_delegate_skips_unchanged_passes_and_honours_dirty_requests() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let size_calls = Arc::new(AtomicUsize::new(0));
    let constraint_calls = Arc::new(AtomicUsize::new(0));
    let paint_calls = Arc::new(AtomicUsize::new(0));
    let size_counter = Arc::clone(&size_calls);
    let constraint_counter = Arc::clone(&constraint_calls);
    let paint_counter = Arc::clone(&paint_calls);

    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(800.0, 600.0).child(
            Flow::new(
                FlowDelegate::new(move |context| {
                    paint_counter.fetch_add(1, Ordering::Relaxed);
                    for index in 0..context.child_count() {
                        context.paint_child(index, FlowChildPaint::default());
                    }
                })
                .get_size(move |constraints| {
                    size_counter.fetch_add(1, Ordering::Relaxed);
                    constraints.biggest()
                })
                .constraints_for_child(move |_index, constraints| {
                    constraint_counter.fetch_add(1, Ordering::Relaxed);
                    constraints.loosen()
                }),
            )
            .child(Container::new().size_px(100.0, 100.0)),
        ),
    );
    let flow = only_child(&app, root);
    settle(&mut app);
    let settled_sizes = size_calls.load(Ordering::Relaxed);
    let settled_constraints = constraint_calls.load(Ordering::Relaxed);
    let settled_paints = paint_calls.load(Ordering::Relaxed);
    assert!(settled_sizes >= 1);
    assert!(settled_constraints >= 1);
    assert!(settled_paints >= 1);

    // A settled, unchanged flow does not call the delegate closures at all.
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(size_calls.load(Ordering::Relaxed), settled_sizes);
    assert_eq!(
        constraint_calls.load(Ordering::Relaxed),
        settled_constraints
    );
    assert_eq!(paint_calls.load(Ordering::Relaxed), settled_paints);

    // Repaint-only request: `paintChildren` reruns without sizing/layout.
    app.world_mut()
        .entity_mut(flow)
        .get_mut::<FlowNode>()
        .expect("flow marker")
        .request_repaint();
    app.update();
    assert_eq!(size_calls.load(Ordering::Relaxed), settled_sizes);
    assert_eq!(
        constraint_calls.load(Ordering::Relaxed),
        settled_constraints
    );
    assert_eq!(paint_calls.load(Ordering::Relaxed), settled_paints + 1);

    // Relayout request: all three closures rerun (layout repaints).
    app.world_mut()
        .entity_mut(flow)
        .get_mut::<FlowNode>()
        .expect("flow marker")
        .request_relayout();
    app.update();
    assert_eq!(size_calls.load(Ordering::Relaxed), settled_sizes + 1);
    assert_eq!(
        constraint_calls.load(Ordering::Relaxed),
        settled_constraints + 1
    );
    assert_eq!(paint_calls.load(Ordering::Relaxed), settled_paints + 2);
}

#[test]
fn flow_delegate_swap_follows_should_relayout_and_should_repaint() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let size_calls = Arc::new(AtomicUsize::new(0));
    let paint_calls = Arc::new(AtomicUsize::new(0));
    let paint_counter = Arc::clone(&paint_calls);

    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(800.0, 600.0).child(
            Flow::new(FlowDelegate::new(move |context| {
                paint_counter.fetch_add(1, Ordering::Relaxed);
                for index in 0..context.child_count() {
                    context.paint_child(index, FlowChildPaint::default());
                }
            }))
            .children([
                Container::new().size_px(100.0, 100.0),
                Container::new().size_px(100.0, 100.0),
            ]),
        ),
    );
    let flow = only_child(&app, root);
    let kids = children_of(&app, flow);
    settle(&mut app);
    let baseline_sizes = size_calls.load(Ordering::Relaxed);
    let baseline_paints = paint_calls.load(Ordering::Relaxed);

    // A swap whose predicates decline both actions neither relayouts nor
    // repaints, keeping the previous placements and closures untouched.
    let quiet_size = Arc::clone(&size_calls);
    app.world_mut()
        .entity_mut(flow)
        .get_mut::<FlowNode>()
        .expect("flow marker")
        .delegate = FlowDelegate::new(|context| {
        for index in 0..context.child_count() {
            context.paint_child(index, FlowChildPaint::new(Vec2::new(50.0, 50.0)));
        }
    })
    .get_size(move |constraints| {
        quiet_size.fetch_add(1, Ordering::Relaxed);
        constraints.biggest()
    })
    .should_relayout(|_, _| false)
    .should_repaint(|_, _| false);
    settle(&mut app);
    assert_eq!(size_calls.load(Ordering::Relaxed), baseline_sizes);
    assert_eq!(paint_calls.load(Ordering::Relaxed), baseline_paints);
    assert_point_close(
        visual_topleft(&app, flow, kids[1]),
        Vec2::ZERO,
        1.5,
        "suppressed delegate swap keeps the previous placement",
    );

    // Repaint-only swap: the new paint closure runs, sizing does not.
    app.world_mut()
        .entity_mut(flow)
        .get_mut::<FlowNode>()
        .expect("flow marker")
        .delegate = FlowDelegate::new(|context| {
        for index in 0..context.child_count() {
            context.paint_child(index, FlowChildPaint::new(Vec2::new(0.0, 50.0)));
        }
    })
    .should_relayout(|_, _| false)
    .should_repaint(|_, _| true);
    settle(&mut app);
    assert_eq!(size_calls.load(Ordering::Relaxed), baseline_sizes);
    assert_point_close(
        visual_topleft(&app, flow, kids[1]),
        Vec2::new(0.0, 50.0),
        1.5,
        "repaint-only swap applies the new paint closure",
    );

    // Relayout swap: sizing and constraints rerun.
    let forced_size = Arc::clone(&size_calls);
    app.world_mut()
        .entity_mut(flow)
        .get_mut::<FlowNode>()
        .expect("flow marker")
        .delegate = FlowDelegate::new(|context| {
        for index in 0..context.child_count() {
            context.paint_child(index, FlowChildPaint::new(Vec2::new(0.0, 25.0)));
        }
    })
    .get_size(move |constraints| {
        forced_size.fetch_add(1, Ordering::Relaxed);
        constraints.biggest()
    })
    .should_relayout(|_, _| true);
    settle(&mut app);
    assert!(size_calls.load(Ordering::Relaxed) > baseline_sizes);
    assert_point_close(
        visual_topleft(&app, flow, kids[1]),
        Vec2::new(0.0, 25.0),
        1.5,
        "relayout swap applies the new paint closure",
    );
}

#[test]
fn custom_layout_skips_unchanged_passes_and_honours_relayout_requests() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let size_calls = Arc::new(AtomicUsize::new(0));
    let perform_calls = Arc::new(AtomicUsize::new(0));
    let size_counter = Arc::clone(&size_calls);
    let perform_counter = Arc::clone(&perform_calls);

    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(bevy::ui::AlignItems::FlexStart)
            .child(
                CustomMultiChildLayout::new(
                    follow_the_leader_delegate()
                        .get_size(move |_constraints| {
                            size_counter.fetch_add(1, Ordering::Relaxed);
                            Vec2::new(200.0, 300.0)
                        })
                        .perform_layout(move |context: &mut MultiChildLayoutContext| {
                            perform_counter.fetch_add(1, Ordering::Relaxed);
                            let size = context.size();
                            let mut leader = Vec2::ZERO;
                            if context.has_child(0) {
                                leader =
                                    context.layout_child(0, BoxConstraints::loose(size.x, size.y));
                                context.position_child(0, Vec2::ZERO);
                            }
                            if context.has_child(1) {
                                context.layout_child(1, BoxConstraints::tight(leader.x, leader.y));
                                context.position_child(1, size - leader);
                            }
                        }),
                )
                .children([
                    Container::new().size_px(150.0, 100.0),
                    Container::new().size_px(100.0, 200.0),
                ]),
            ),
    );
    let layout = only_child(&app, root);
    let kids = children_of(&app, layout);
    settle(&mut app);
    let settled_sizes = size_calls.load(Ordering::Relaxed);
    let settled_performs = perform_calls.load(Ordering::Relaxed);
    assert!(settled_sizes >= 1);
    assert!(settled_performs >= 1);

    // Stable inputs skip both delegate closures.
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(size_calls.load(Ordering::Relaxed), settled_sizes);
    assert_eq!(perform_calls.load(Ordering::Relaxed), settled_performs);

    // Cached outputs still re-stamp a tampered child root without rerunning.
    app.world_mut()
        .entity_mut(kids[1])
        .get_mut::<Node>()
        .expect("child node")
        .left = Val::Px(1.0);
    app.update();
    assert_close(
        px(node(&app, kids[1]).left),
        50.0,
        1.0,
        "cached position offset restored",
    );
    assert_eq!(perform_calls.load(Ordering::Relaxed), settled_performs);

    // Explicit relayout request reruns getSize and performLayout.
    app.world_mut()
        .entity_mut(layout)
        .get_mut::<CustomMultiChildLayoutNode>()
        .expect("custom layout marker")
        .request_relayout();
    app.update();
    assert_eq!(size_calls.load(Ordering::Relaxed), settled_sizes + 1);
    assert_eq!(perform_calls.load(Ordering::Relaxed), settled_performs + 1);

    // A delegate swap whose shouldRelayout declines does not rerun.
    let swapped_size = Arc::clone(&size_calls);
    let swapped_perform = Arc::clone(&perform_calls);
    app.world_mut()
        .entity_mut(layout)
        .get_mut::<CustomMultiChildLayoutNode>()
        .expect("custom layout marker")
        .delegate = follow_the_leader_delegate()
        .get_size(move |_constraints| {
            swapped_size.fetch_add(1, Ordering::Relaxed);
            Vec2::new(200.0, 300.0)
        })
        .perform_layout(move |context: &mut MultiChildLayoutContext| {
            swapped_perform.fetch_add(1, Ordering::Relaxed);
            let size = context.size();
            let mut leader = Vec2::ZERO;
            if context.has_child(0) {
                leader = context.layout_child(0, BoxConstraints::loose(size.x, size.y));
                context.position_child(0, Vec2::ZERO);
            }
            if context.has_child(1) {
                context.layout_child(1, BoxConstraints::tight(leader.x, leader.y));
                context.position_child(1, size - leader);
            }
        })
        .should_relayout(|_, _| false);
    settle(&mut app);
    assert_eq!(perform_calls.load(Ordering::Relaxed), settled_performs + 1);
    assert_eq!(size_calls.load(Ordering::Relaxed), settled_sizes + 1);

    // A child measurement change is a layout input and reruns the delegate.
    app.world_mut()
        .entity_mut(kids[0])
        .get_mut::<Node>()
        .expect("child node")
        .width = Val::Px(180.0);
    app.update();
    app.update();
    assert!(perform_calls.load(Ordering::Relaxed) > settled_performs + 1);
}

//! Shared-code audit regression tests for the foundation-layout
//! handoff (see `foundation_layout.md` › Shared-Fix-Handoff):
//! appended `Stack`/`IndexedStack` children, appended
//! `Flow`/`CustomMultiChildLayout` children, intrinsic pricing under
//! a flex ancestor with a pixel minimum, and the escape-hatch
//! explicit-child boundary.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

use std::time::Duration;

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::asset::AssetApp as _;
use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::{AlignItems, PositionType, UiTransform, Val};
use bevy_ui_foundation::UiFoundationPlugin;
use bevy_ui_foundation::layout::StackChildNode;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::test_support::{
    assert_close, children_of, computed_size, global_centre, node, spawn_root,
};

fn test_app_with_ui() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        bevy::input::InputPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        UiFoundationPlugin,
    ));
    app.init_asset::<bevy::image::Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update();
    app
}

fn settle(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// Spawns `element` as a direct child of an already-spawned `parent`
/// (the `spawn_into(Some(parent))` append shape the samples used).
fn spawn_into_parent(app: &mut App, parent: Entity, element: impl IntoUiElement) -> Entity {
    let entity = {
        let mut commands = app.world_mut().commands();
        element.spawn_into(&mut commands, Some(parent))
    };
    app.world_mut().flush();
    entity
}

fn only_child(app: &App, parent: Entity) -> Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

/// Painted/layout top-left of `child` relative to `parent`'s top-left.
fn relative_topleft(app: &App, parent: Entity, child: Entity) -> Vec2 {
    let scale = app
        .world()
        .entity(child)
        .get::<UiTransform>()
        .map_or(Vec2::ONE, |value| value.scale);
    let painted = computed_size(app, child) * scale;
    global_centre(app, child) - global_centre(app, parent) + computed_size(app, parent) * 0.5
        - painted * 0.5
}

fn assert_point_close(actual: Vec2, expected: Vec2, tolerance: f32, what: &str) {
    assert_close(actual.x, expected.x, tolerance, &format!("{what} (x)"));
    assert_close(actual.y, expected.y, tolerance, &format!("{what} (y)"));
}

/// Handoff 1 (plain stack): a child appended with
/// `spawn_into(Some(stack))` after the stack spawned must be
/// absolutized like a builder child (`Stack` docs: "Every direct
/// child is laid out absolutely"); under `StackFit::Expand` it fills
/// the stack. An appended `Positioned` child keeps its insets and
/// size (it is already absolute at spawn).
#[test]
fn appended_stack_child_is_absolutized_and_fills_expand_stack() {
    let mut app = test_app_with_ui();
    let stack = spawn_root(
        &mut app,
        Stack::new().fit(StackFit::Expand).size_px(220.0, 120.0),
    );
    settle(&mut app, 3);

    let appended = spawn_into_parent(&mut app, stack, Container::new());
    let positioned = spawn_into_parent(
        &mut app,
        stack,
        Positioned::new()
            .left(Val::Px(14.0))
            .top(Val::Px(14.0))
            .child(Container::new().size_px(30.0, 20.0)),
    );
    settle(&mut app, 8);

    assert_eq!(
        node(&app, appended).position_type,
        PositionType::Absolute,
        "appended stack child must be absolute"
    );
    assert_point_close(
        computed_size(&app, appended),
        Vec2::new(220.0, 120.0),
        2.0,
        "appended expand child fills the stack",
    );
    let marker = app
        .world()
        .entity(appended)
        .get::<StackChildNode>()
        .expect("appended child must be adopted with a StackChildNode");
    assert!(!marker.positioned, "plain appended child is not positioned");
    assert!(marker.selected, "plain stack children are always selected");

    assert_eq!(
        node(&app, positioned).position_type,
        PositionType::Absolute,
        "appended Positioned child stays absolute"
    );
    assert_eq!(node(&app, positioned).left, Val::Px(14.0));
    assert_eq!(node(&app, positioned).top, Val::Px(14.0));
    assert_point_close(
        computed_size(&app, positioned),
        Vec2::new(30.0, 20.0),
        2.0,
        "appended Positioned child keeps its own size (no expand fill)",
    );
}

/// Handoff 1 (indexed stack): appended pages must be absolutized
/// and the indexed selection (hide components on the non-selected
/// page) must be applied by the runtime pass.
#[test]
fn appended_indexed_stack_pages_are_absolutized_and_selected() {
    let mut app = test_app_with_ui();
    let stack = spawn_root(
        &mut app,
        IndexedStack::new(0)
            .fit(StackFit::Expand)
            .size_px(220.0, 96.0),
    );
    settle(&mut app, 3);

    let page0 = spawn_into_parent(&mut app, stack, Container::new());
    let page1 = spawn_into_parent(&mut app, stack, Container::new());
    settle(&mut app, 8);

    for (label, page) in [("page 0", page0), ("page 1", page1)] {
        assert_eq!(
            node(&app, page).position_type,
            PositionType::Absolute,
            "appended indexed-stack {label} must be absolute"
        );
        assert_point_close(
            computed_size(&app, page),
            Vec2::new(220.0, 96.0),
            2.0,
            &format!("appended indexed-stack {label} fills the stack"),
        );
    }
    assert_eq!(
        app.world()
            .entity(page0)
            .get::<StackChildNode>()
            .map(|marker| marker.selected),
        Some(true),
        "page 0 is the selected page"
    );
    assert_eq!(
        app.world()
            .entity(page1)
            .get::<StackChildNode>()
            .map(|marker| marker.selected),
        Some(false),
        "page 1 is not selected"
    );
    assert_eq!(
        app.world().entity(page1).get::<Visibility>(),
        Some(&Visibility::Hidden),
        "non-selected appended page must be hidden by the runtime pass"
    );
}

/// Handoff 2: an `IntrinsicWidth` inside a flex `Column` panel whose
/// own `min_height` is 196 must shrink-wrap to its child height
/// (36 + 8 padding = 44); the flex parent's `min_*` is the parent's
/// own floor, not a minimum propagated to the intrinsic child.
#[test]
fn intrinsic_width_shrink_wraps_inside_min_height_column_panel() {
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Column::new()
                    .w_px(320.0)
                    .min_size_px(0.0, 196.0)
                    .padding(12.0)
                    .cross_axis_alignment(CrossAxisAlignment::Start)
                    .child(
                        IntrinsicWidth::new()
                            .step_width(16.0)
                            .padding(4.0)
                            .child(Container::new().size_px(120.0, 36.0)),
                    ),
            ),
    );
    let panel = only_child(&app, root);
    let outer = only_child(&app, panel);
    settle(&mut app, 8);

    let size = computed_size(&app, outer);
    // 120px child snapped up to a 16px step is 128px wide (+8px padding).
    assert_close(size.x, 136.0, 6.0, "stepped intrinsic width + padding");
    assert_close(
        size.y,
        44.0,
        6.0,
        "intrinsic height must shrink-wrap to child height + padding, \
         not the panel's 196px min_height",
    );
}

/// Handoff 4 (Flow): children appended after spawn must be laid out
/// at the flow origin (absolute) so only the delegate's paint
/// transform places them; relative flex slots must not add on top.
#[test]
fn appended_flow_children_are_absolutized_at_the_origin() {
    let mut app = test_app_with_ui();
    let delegate = FlowDelegate::new(|context| {
        if context.child_count() > 0 {
            context.paint_child(0, FlowChildPaint::new(Vec2::new(10.0, 20.0)));
        }
        if context.child_count() > 1 {
            context.paint_child(1, FlowChildPaint::new(Vec2::new(40.0, 50.0)));
        }
    })
    .constraints_for_child(|_index, constraints| constraints.loosen());
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(300.0, 200.0).child(Flow::new(delegate)),
    );
    let flow = only_child(&app, root);
    settle(&mut app, 3);

    let first = spawn_into_parent(&mut app, flow, Container::new().size_px(50.0, 30.0));
    let second = spawn_into_parent(&mut app, flow, Container::new().size_px(50.0, 30.0));
    settle(&mut app, 8);

    for (label, kid, expected) in [
        ("first", first, Vec2::new(10.0, 20.0)),
        ("second", second, Vec2::new(40.0, 50.0)),
    ] {
        assert_eq!(
            node(&app, kid).position_type,
            PositionType::Absolute,
            "appended flow {label} child must be absolute"
        );
        assert_eq!(node(&app, kid).left, Val::Px(0.0), "{label} layout left");
        assert_eq!(node(&app, kid).top, Val::Px(0.0), "{label} layout top");
        assert_point_close(
            relative_topleft(&app, flow, kid),
            expected,
            2.0,
            &format!("appended flow {label} child painted top-left (delegate paint only)"),
        );
    }
}

/// Handoff 4 (CustomMultiChildLayout): children appended after
/// spawn must receive the delegate's `positionChild` offsets as
/// absolute insets; relative flex slots must not add on top.
#[test]
fn appended_custom_multi_child_children_are_absolutized_at_delegate_offsets() {
    let mut app = test_app_with_ui();
    let delegate = CustomMultiChildLayoutDelegate::new(|context| {
        let size = context.size();
        for index in 0..context.child_count() {
            context.layout_child(index, BoxConstraints::loose(size.x, size.y));
        }
        if context.child_count() > 0 {
            context.position_child(0, Vec2::new(10.0, 10.0));
        }
        if context.child_count() > 1 {
            context.position_child(1, Vec2::new(80.0, 40.0));
        }
    })
    .get_size(|_constraints| Vec2::new(300.0, 200.0));
    let root = spawn_root(
        &mut app,
        SizedBox::from_size(300.0, 200.0).child(CustomMultiChildLayout::new(delegate)),
    );
    let layout = only_child(&app, root);
    settle(&mut app, 3);

    let first = spawn_into_parent(&mut app, layout, Container::new().size_px(50.0, 30.0));
    let second = spawn_into_parent(&mut app, layout, Container::new().size_px(50.0, 30.0));
    settle(&mut app, 8);

    for (label, kid, expected) in [
        ("first", first, Vec2::new(10.0, 10.0)),
        ("second", second, Vec2::new(80.0, 40.0)),
    ] {
        assert_eq!(
            node(&app, kid).position_type,
            PositionType::Absolute,
            "appended CMCL {label} child must be absolute"
        );
        assert_eq!(
            node(&app, kid).left,
            Val::Px(expected.x),
            "{label} delegate left inset"
        );
        assert_eq!(
            node(&app, kid).top,
            Val::Px(expected.y),
            "{label} delegate top inset"
        );
        assert_point_close(
            relative_topleft(&app, layout, kid),
            expected,
            2.0,
            &format!("appended CMCL {label} child top-left (delegate offset only)"),
        );
    }
}

/// Handoff 3 (design note, pinned): an explicitly 250px-wide child
/// of an `UnconstrainedBox` with `constrained_axis=Horizontal`
/// inside a 190px frame keeps its pixels. Flutter would clamp the
/// child to the retained interval, but the foundation documents the
/// opposite boundary deliberately (`runtime_escape` module docs:
/// "An explicit pixel child keeps its pixels against a smaller
/// inner maximum"; the child root is pinned with `flex_shrink: 0`
/// at spawn) and the existing suite pins it
/// (`escape_hatches.rs` ›
/// `unconstrained_box_constrained_axis_bounds_the_inner_and_caps_the_outer`:
/// "the explicit child keeps its pixels and overflows"). This test
/// pins the documented behaviour at the audit's 250px/190px shape:
/// the retained bound is priced onto the inner node and the outer
/// box is capped, while the explicit child overflows visibly.
/// Changing this needs a design decision, not a silent clamp.
#[test]
fn unconstrained_box_explicit_child_keeps_pixels_on_retained_axis() {
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(190.0, 120.0)
            .align_items(AlignItems::FlexStart)
            .child(
                UnconstrainedBox::new()
                    .constrained_axis(Some(Axis::Horizontal))
                    .child(Container::new().size_px(250.0, 40.0)),
            ),
    );
    let outer = only_child(&app, root);
    let inner = only_child(&app, outer);
    let child = only_child(&app, inner);
    settle(&mut app, 8);

    assert_eq!(
        node(&app, inner).max_width,
        Val::Px(190.0),
        "retained horizontal axis prices the inner bound at the frame width"
    );
    assert!(
        computed_size(&app, outer).x <= 191.0,
        "outer box reports at most the frame width, got {:?}",
        computed_size(&app, outer)
    );
    assert_close(
        computed_size(&app, child).x,
        250.0,
        1.0,
        "explicit 250px child keeps its pixels against the retained \
         190px inner maximum (documented escape-hatch boundary)",
    );
}

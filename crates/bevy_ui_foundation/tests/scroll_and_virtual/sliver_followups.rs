//! WP-26-8 sliver follow-up tests (found-scroll-sliver
//! SCROLL-31/32/33).
//!
//! Flutter reference values: `SliverPaintOrder.firstIsTop`
//! (`rendering/viewport.dart:161-178,1416-1431`,
//! `widgets/scroll_view.dart:125,398-399`), reversed-axis paint
//! from the end edge (`widgets/scroll_view.dart:439-441` via
//! `AxisDirection.up`/`.left`), the centered legal pixels range
//! and blank band (`rendering/viewport.dart:1766-1769,1803-1808`),
//! shrink-wrapping (`widgets/scroll_view.dart:490-495`), and
//! padding-adjusted inner constraints for nested slivers
//! (`rendering/sliver_padding.dart:108-230`).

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

use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::Node;
use bevy::ui::ScrollPosition;
use bevy::ui::UiTransform;
use bevy::ui::Val;
use bevy::ui::ZIndex;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    AxisDirection, ScrollNotification, ScrollTo, ScrollViewState, SliverItemPosition,
    SliverPaintOrder, SliverSection, SliverViewportState, centered_window_range,
};

use super::common::{scroll_test_app, test_app_with_ui, tick};
use super::{hover, send_wheel};

fn text_item(index: usize, commands: &mut bevy::ecs::system::Commands, parent: Entity) -> Entity {
    UiText::new(format!("Item {index}")).spawn_into(commands, Some(parent))
}

fn box_item(commands: &mut bevy::ecs::system::Commands, parent: Entity) -> Entity {
    UiText::new("box").spawn_into(commands, Some(parent))
}

fn header_item(
    _shrink_offset: f32,
    _overlaps_content: bool,
    commands: &mut bevy::ecs::system::Commands,
    parent: Entity,
) -> Entity {
    UiText::new("hdr").spawn_into(commands, Some(parent))
}

fn viewport_state_of(app: &bevy::app::App, entity: Entity) -> SliverViewportState {
    app.world()
        .entity(entity)
        .get::<SliverViewportState>()
        .unwrap()
        .clone()
}

fn state_of(app: &bevy::app::App, entity: Entity) -> ScrollViewState {
    app.world()
        .entity(entity)
        .get::<ScrollViewState>()
        .unwrap()
        .clone()
}

fn container_top(app: &bevy::app::App, entity: Entity, section: usize) -> Val {
    let container = viewport_state_of(app, entity).sections[section]
        .container
        .expect("section container");
    app.world().entity(container).get::<Node>().unwrap().top
}

fn container_z_index(app: &bevy::app::App, entity: Entity, section: usize) -> i32 {
    let container = viewport_state_of(app, entity).sections[section]
        .container
        .expect("section container");
    app.world()
        .entity(container)
        .get::<ZIndex>()
        .map_or(0, |z_index| z_index.0)
}

fn item_positions(app: &mut bevy::app::App, section: usize) -> Vec<SliverItemPosition> {
    let mut query = app.world_mut().query::<&SliverItemPosition>();
    let mut positions: Vec<SliverItemPosition> = query
        .iter(app.world())
        .copied()
        .filter(|position| position.section_index == section)
        .collect();
    positions.sort_by_key(|position| position.item_index);
    positions
}

fn settle(app: &mut bevy::app::App, frames: usize) {
    for _ in 0..frames {
        tick(app, 0.01);
    }
}

#[test]
fn paint_order_default_first_is_top_puts_pinned_header_above_following_sections() {
    // SCROLL-32: Flutter's default `firstIsTop` paints the first
    // sliver on top. With three sections the stamped local
    // ZIndex ramp descends 3, 2, 1, so the pinned header (section
    // 0) paints over the list scrolling underneath it even after
    // a jump into the overlap region.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::pinned_header(50.0, 100.0, header_item))
            .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
            .sliver(SliverSection::to_box(200.0, box_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 3);

    assert_eq!(
        viewport_state_of(&app, root).paint_order,
        SliverPaintOrder::FirstIsTop,
        "Flutter default paint order"
    );
    assert_eq!(container_z_index(&app, root, 0), 3);
    assert_eq!(container_z_index(&app, root, 1), 2);
    assert_eq!(container_z_index(&app, root, 2), 1);

    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 300.0)));
    settle(&mut app, 3);

    // The header sticks to the top (container compensates the
    // scroll offset) and its container still stacks above the
    // following list, whose items paint through the overlap.
    assert_eq!(container_top(&app, root, 0), Val::Px(300.0));
    assert!(
        container_z_index(&app, root, 0) > container_z_index(&app, root, 1),
        "pinned header paints above the following section"
    );
    assert_eq!(container_z_index(&app, root, 2), 1);
}

#[test]
fn paint_order_last_is_top_reverses_the_stack() {
    // SCROLL-32: `lastIsTop` stamps the ascending ramp 1, 2, 3.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .paint_order(SliverPaintOrder::LastIsTop)
            .sliver(SliverSection::pinned_header(50.0, 100.0, header_item))
            .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
            .sliver(SliverSection::to_box(200.0, box_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 3);

    assert_eq!(container_z_index(&app, root, 0), 1);
    assert_eq!(container_z_index(&app, root, 1), 2);
    assert_eq!(container_z_index(&app, root, 2), 3);

    // The pure ramp matches Flutter's two orders exactly.
    assert_eq!(SliverPaintOrder::default(), SliverPaintOrder::FirstIsTop);
    assert_eq!(SliverPaintOrder::FirstIsTop.z_index_for(0, 3), 3);
    assert_eq!(SliverPaintOrder::FirstIsTop.z_index_for(2, 3), 1);
    assert_eq!(SliverPaintOrder::LastIsTop.z_index_for(0, 3), 1);
    assert_eq!(SliverPaintOrder::LastIsTop.z_index_for(2, 3), 3);
}

#[test]
fn reversed_axis_paints_the_first_section_at_the_end_edge() {
    // SCROLL-31(b): `AxisDirection::Up` paints from the end edge.
    // Total 100 + 500 + 200 = 800 in a 400 viewport (max 400):
    // section slots mirror to A 700, B 200, C 0; items mirror
    // inside B (item 0 at local 450, item 9 at 0); the painted
    // ScrollPosition mirrors as max - offset.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .axis_direction(AxisDirection::Up)
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::to_box(100.0, box_item))
            .sliver(SliverSection::fixed_extent_list(50.0, 10, text_item))
            .sliver(SliverSection::to_box(200.0, box_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 3);

    assert_eq!(state_of(&app, root).offset.y, 0.0);
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollPosition>()
            .unwrap()
            .0
            .y,
        400.0,
        "mirrored paint position at offset zero shows the spacer end"
    );
    assert_eq!(
        container_top(&app, root, 0),
        Val::Px(700.0),
        "first box at end edge"
    );
    assert_eq!(container_top(&app, root, 1), Val::Px(200.0));
    assert_eq!(container_top(&app, root, 2), Val::Px(0.0));

    let items = item_positions(&mut app, 1);
    assert_eq!(items.len(), 10);
    assert_eq!(
        items[0].main_offset_px, 450.0,
        "first item toward the end edge"
    );
    assert_eq!(
        items[9].main_offset_px, 0.0,
        "last item toward the start edge"
    );

    // Scrolling 200px into the sequence mirrors the paint
    // position the other way; placements stay put.
    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 200.0)));
    settle(&mut app, 3);
    assert_eq!(state_of(&app, root).offset.y, 200.0);
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollPosition>()
            .unwrap()
            .0
            .y,
        200.0
    );
    assert_eq!(container_top(&app, root, 0), Val::Px(700.0));

    // A host ScrollPosition write adopts through the mirror:
    // painted 100 reads back as pixels offset 400 - 100 = 300.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollPosition>()
        .unwrap()
        .0 = Vec2::new(0.0, 100.0);
    settle(&mut app, 3);
    assert_eq!(state_of(&app, root).offset.y, 300.0);
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollPosition>()
            .unwrap()
            .0
            .y,
        100.0,
        "stable across frames, no mirror oscillation"
    );
}

#[test]
fn centered_blank_band_paints_before_a_short_reverse_section() {
    // SCROLL-31: [A100 reverse, B200 center, C600], viewport 400,
    // anchor 0.5. Flutter legal pixels range is min(0, -100 + 200)
    // = 0 .. max(0, 800 - 200) = 600; pixels 0 maps to spacer window
    // start 100 - 200 = -100: a 100px blank band precedes A. The
    // negative window paints through the wrapper while the state
    // offset stays Flutter pixels 0 (not the window start).
    assert_eq!(
        centered_window_range(100.0, 600.0, 0.5, 400.0),
        (-100.0, 300.0)
    );
    assert_eq!(
        centered_window_range(300.0, 500.0, 0.5, 400.0),
        (0.0, 400.0)
    );
    assert_eq!(
        centered_window_range(600.0, 100.0, 0.5, 400.0),
        (0.0, 400.0)
    );

    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .anchor(0.5)
            .center_sliver(1)
            .offset_px(-100.0)
            .sliver(SliverSection::to_box(100.0, box_item))
            .sliver(SliverSection::to_box(200.0, box_item))
            .sliver(SliverSection::to_box(600.0, box_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 4);

    let state = state_of(&app, root);
    assert_eq!(
        state.offset.y, 0.0,
        "state offset is Flutter pixels; -100 clamps to min 0"
    );
    assert_eq!(
        state.min_extent.y, 0.0,
        "Flutter legal minimum is min(0, -reverse + anchor * viewport)"
    );
    assert_eq!(state.content_extent.y, 1_000.0);
    assert_eq!(state.finite_max_offset().y, 600.0);
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollPosition>()
            .unwrap()
            .0
            .y,
        0.0,
        "paint position clamped; the wrapper carries the blank"
    );
    let viewport = viewport_state_of(&app, root);
    assert_eq!(
        viewport.last_layout.corrected_scroll_offset, 0.0,
        "Flutter pixels zero"
    );
    let paints: Vec<f32> = viewport
        .last_layout
        .sections
        .iter()
        .map(|section| section.geometry.paint_extent)
        .collect();
    assert_eq!(paints, vec![100.0, 200.0, 0.0]);
    assert_eq!(container_top(&app, root, 0), Val::Px(0.0));
    assert_eq!(container_top(&app, root, 1), Val::Px(100.0));

    // The blank band is the spacer wrapper's +100px translation:
    // A paints at viewport 100..200 (after the band), B 200..400.
    let spacer = viewport.content_entity.expect("spacer");
    let transform = app
        .world()
        .entity(spacer)
        .get::<UiTransform>()
        .expect("wrapper paint transform");
    assert_eq!(transform.translation.y, Val::Px(100.0));

    // Scrolling forward 100px (Flutter pixels 100, window 0)
    // consumes the band exactly; metrics stay in pixels terms.
    let _ = app
        .world_mut()
        .resource_mut::<bevy::ecs::message::Messages<ScrollNotification>>()
        .drain()
        .collect::<Vec<_>>();
    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 100.0)));
    settle(&mut app, 2);
    assert_eq!(state_of(&app, root).offset.y, 100.0);
    assert_eq!(
        viewport_state_of(&app, root)
            .last_layout
            .corrected_scroll_offset,
        100.0
    );
    let transform = app
        .world()
        .entity(spacer)
        .get::<UiTransform>()
        .expect("wrapper paint transform");
    assert_eq!(transform.translation.y, Val::Px(0.0));
    let notifications: Vec<ScrollNotification> = app
        .world_mut()
        .resource_mut::<bevy::ecs::message::Messages<ScrollNotification>>()
        .drain()
        .collect();
    let updated = notifications
        .iter()
        .find_map(|notification| match notification {
            ScrollNotification::Updated { .. } => Some(*notification),
            _ => None,
        })
        .expect("jump emits Updated");
    assert_eq!(updated.metrics().pixels.y, 100.0);
    assert_eq!(updated.metrics().min_extent.y, 0.0);
    assert_eq!(updated.metrics().max_extent.y, 600.0);

    // The legal pixels minimum clamps spawning below it to 0
    // (window start -100 blank band), stable across frames.
    let mut clamped_app = scroll_test_app();
    let clamped_root = {
        let mut commands = clamped_app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .anchor(0.5)
            .center_sliver(1)
            .offset_px(-500.0)
            .sliver(SliverSection::to_box(100.0, box_item))
            .sliver(SliverSection::to_box(200.0, box_item))
            .sliver(SliverSection::to_box(600.0, box_item))
            .spawn_into(&mut commands, None)
    };
    clamped_app.world_mut().flush();
    settle(&mut clamped_app, 4);
    assert_eq!(state_of(&clamped_app, clamped_root).offset.y, 0.0);
    assert_eq!(
        viewport_state_of(&clamped_app, clamped_root)
            .last_layout
            .corrected_scroll_offset,
        0.0
    );
}

#[test]
fn shrink_wrap_builder_sizes_the_root_to_the_content() {
    // SCROLL-31(c): with `shrink_wrap(true)` the root main size
    // is Auto (overriding the styled 400px) and resolves to the
    // laid-out content extent (100 + 500 = 600), so the scroll
    // range collapses to zero like a ShrinkWrappingViewport.
    let mut app = test_app_with_ui();
    let root = {
        let mut commands = app.world_mut().commands();
        let mut view = CustomScrollView::new()
            .shrink_wrap(true)
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::to_box(100.0, box_item))
            .sliver(SliverSection::fixed_extent_list(50.0, 10, text_item));
        view.style_mut().width = Val::Px(400.0);
        view.style_mut().height = Val::Px(400.0);
        view.spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 6);

    assert!(viewport_state_of(&app, root).shrink_wrap);
    assert_eq!(
        app.world().entity(root).get::<Node>().unwrap().height,
        Val::Px(600.0),
        "shrink-wrapping root main size fed from layout.shrink_wrap_extent"
    );
    let computed = app
        .world()
        .entity(root)
        .get::<bevy::ui::ComputedNode>()
        .unwrap();
    assert_eq!(
        computed.size().y,
        600.0,
        "root sizes to the laid-out content"
    );
    let layout = viewport_state_of(&app, root).last_layout;
    assert_eq!(layout.shrink_wrap_extent, 600.0);
    assert_eq!(layout.total_scroll_extent, 600.0);
    assert_eq!(state_of(&app, root).finite_max_offset().y, 0.0);
}

#[test]
#[should_panic(expected = "shrink_wrap")]
fn shrink_wrap_with_center_sliver_is_rejected_like_flutter() {
    // SCROLL-31/WP-28-1: Flutter asserts `!(shrinkWrap && center !=
    // null)` (`widgets/scroll_view.dart:137`); the debug assertion
    // mirrors that exclusion.
    let mut app = scroll_test_app();
    let mut commands = app.world_mut().commands();
    CustomScrollView::new()
        .shrink_wrap(true)
        .center_sliver(0)
        .sliver(SliverSection::to_box(100.0, box_item))
        .spawn_into(&mut commands, None);
}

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

#[test]
fn measured_list_inside_padding_harvests_and_offsets_by_the_leading_pad() {
    // SCROLL-33(a): a measured list wrapped in Padding(30)
    // harvests like a top-level one — 6 items measured at 80 in
    // the spawn window, the total dead-reckons to
    // 30 + 6*80 + 14*50 = 1210, and item placements include the
    // leading pad (item 3 at 30 + 240 = 270).
    let mut app = test_app_with_ui();
    let height = Arc::new(Mutex::new(80.0));
    let root = {
        let mut commands = app.world_mut().commands();
        let mut view = CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 200.0))
            .cache_extent_px(100.0)
            .sliver(SliverSection::padding(
                30.0,
                0.0,
                0.0,
                0.0,
                SliverSection::measured_list(20, 50.0, measured_factory(Arc::clone(&height))),
            ));
        view.style_mut().width = Val::Px(400.0);
        view.style_mut().height = Val::Px(200.0);
        view.spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 8);

    assert_eq!(state_of(&app, root).content_extent.y, 1210.0);
    let viewport = viewport_state_of(&app, root);
    let runtime = &viewport.sections[0];
    assert_eq!(runtime.measured_item_extents_px.len(), 6);
    assert!(
        runtime
            .measured_item_extents_px
            .values()
            .all(|extent| *extent == 80.0)
    );
    let item3 = runtime.materialized[&3];
    let position = app
        .world()
        .entity(item3)
        .get::<SliverItemPosition>()
        .copied()
        .unwrap();
    assert_eq!(
        position.main_offset_px, 270.0,
        "leading pad + measured prefix"
    );
    assert_eq!(position.main_extent_px, 80.0);
    assert!(position.measure_main_axis);
}

#[test]
fn floating_header_inside_padding_reveals_on_reverse_wheel_scroll() {
    // SCROLL-33(b): Padding(20) around a floating header. Three
    // wheel notches down hide it against its inner offset
    // (159 - 20 = 139); one notch back reveals 53px with the
    // container shifted so the child paints flush at the top.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .sliver(SliverSection::padding(
                20.0,
                0.0,
                0.0,
                0.0,
                SliverSection::floating_header(50.0, 100.0, header_item),
            ))
            .sliver(SliverSection::fixed_extent_list(50.0, 20, text_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 3);
    assert_eq!(item_positions(&mut app, 0)[0].main_extent_px, 100.0);
    assert_eq!(
        item_positions(&mut app, 0)[0].main_offset_px,
        20.0,
        "leading pad"
    );

    hover(&mut app, root);
    for _ in 0..3 {
        send_wheel(&mut app, -1.0);
        tick(&mut app, 0.01);
    }
    assert_eq!(state_of(&app, root).offset.y, 159.0, "3 notches of 53px");
    let hidden = viewport_state_of(&app, root);
    assert_eq!(
        hidden.sections[0].header_state.effective_scroll_offset_px(),
        139.0,
        "inner actual offset (global minus leading pad)"
    );
    assert_eq!(hidden.last_layout.sections[0].geometry.paint_extent, 0.0);
    assert_eq!(container_top(&app, root, 0), Val::Px(50.0));

    send_wheel(&mut app, 1.0);
    tick(&mut app, 0.01);
    assert_eq!(state_of(&app, root).offset.y, 106.0);
    let revealed = viewport_state_of(&app, root);
    assert_eq!(
        revealed.sections[0]
            .header_state
            .effective_scroll_offset_px(),
        47.0,
        "pulled to maxExtent then trails the reverse delta"
    );
    assert_eq!(revealed.last_layout.sections[0].geometry.paint_extent, 53.0);
    let items = item_positions(&mut app, 0);
    assert_eq!(
        items[0].main_extent_px, 53.0,
        "child extent at inner shrink 47"
    );
    assert_eq!(
        items[0].main_offset_px, 20.0,
        "child keeps its padded local slot"
    );
    // Container at 86: child at spacer 106 paints flush at the
    // viewport top (106 - offset 106).
    assert_eq!(container_top(&app, root, 0), Val::Px(86.0));
}

#[test]
fn reverse_growth_pinned_header_pins_to_the_leading_edge() {
    // SCROLL-33/WP-28-1, Flutter reference `viewport_test.dart`
    // "up, reverse growth": viewport 400, anchor 0.0, center =
    // last sliver, slivers [trailing 500, pinned header 50/50,
    // preceding 300, center 100]. Sections before the center grow
    // in reverse: reverse total 850, Flutter pixels range
    // min(0, -850 + 0) = -850 .. max(0, 100 - 400) = 0.
    // At pixels -850 (window start 0) the header's spacer slot is
    // 500..550, but Flutter's reverse-growth paint offset pins the
    // shrunk header at the flipped axis leading edge: viewport
    // 350..400 -> container spacer offset 350
    // (`rendering/viewport.dart:1268,1845,1896`,
    // `rendering/sliver_persistent_header.dart:421-447`).
    // LastIsTop puts the header (index 1) above trailing (index 0)
    // for the pinned overlap; the ZIndex ramp itself is unchanged.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .center_sliver(3)
            .paint_order(SliverPaintOrder::LastIsTop)
            .offset_px(-850.0)
            .sliver(SliverSection::to_box(500.0, box_item))
            .sliver(SliverSection::pinned_header(50.0, 50.0, header_item))
            .sliver(SliverSection::to_box(300.0, box_item))
            .sliver(SliverSection::to_box(100.0, box_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 3);

    let state = state_of(&app, root);
    assert_eq!(state.offset.y, -850.0, "Flutter pixels minimum");
    assert_eq!(state.min_extent.y, -850.0);
    assert_eq!(state.finite_max_offset().y, 0.0);
    let viewport = viewport_state_of(&app, root);
    assert_eq!(
        viewport.last_layout.sections[1]
            .constraints
            .growth_direction,
        bevy_ui_foundation::scroll::GrowthDirection::Reverse
    );
    assert_eq!(
        container_top(&app, root, 1),
        Val::Px(350.0),
        "reverse-growth pinned header paints at the leading edge"
    );
    assert_eq!(
        container_top(&app, root, 0),
        Val::Px(0.0),
        "trailing section stays in its spacer slot"
    );
    assert_eq!(item_positions(&mut app, 1)[0].main_extent_px, 50.0);
    assert!(
        container_z_index(&app, root, 1) > container_z_index(&app, root, 0),
        "LastIsTop paints the pinned header above the overlapping trailing section"
    );

    // Scrolling back to pixels -500 (window start 350) un-pins the
    // header into its spacer slot: slot 500..550 minus window 350
    // paints at viewport 150..200 -> container spacer offset 500.
    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, -500.0)));
    settle(&mut app, 3);
    assert_eq!(state_of(&app, root).offset.y, -500.0);
    let layout = viewport_state_of(&app, root).last_layout;
    assert_eq!(layout.corrected_scroll_offset, -500.0);
    assert_eq!(
        container_top(&app, root, 1),
        Val::Px(500.0),
        "un-pinned reverse header sits in its spacer slot"
    );
    assert_eq!(item_positions(&mut app, 1)[0].main_extent_px, 50.0);
}

#[test]
fn centered_metrics_notifications_and_restoration_use_flutter_pixels() {
    // SCROLL-31/WP-28-1: [A300, B200 center, C300], viewport 400,
    // anchor 0.5 -> legal pixels -100..=300, shift = 300 - 200 =
    // 100 (window = pixels + 100), paint maximum = 800 - 400 = 400.
    // Metrics/notifications/restoration report Flutter pixels, not
    // the shifted spacer window (`rendering/viewport.dart:1757-1762,
    // 1803-1808`).
    let mut app = scroll_test_app();
    let spawn = |app: &mut bevy::app::App| {
        let mut commands = app.world_mut().commands();
        let entity = CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .anchor(0.5)
            .center_sliver(1)
            .offset_px(0.0)
            .restoration_id("centered")
            .sliver(SliverSection::to_box(300.0, box_item))
            .sliver(SliverSection::to_box(200.0, box_item))
            .sliver(SliverSection::to_box(300.0, box_item))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let root = spawn(&mut app);
    settle(&mut app, 3);
    let _ = app
        .world_mut()
        .resource_mut::<bevy::ecs::message::Messages<ScrollNotification>>()
        .drain()
        .collect::<Vec<_>>();

    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 200.0)));
    settle(&mut app, 2);
    let state = state_of(&app, root);
    assert_eq!(state.offset.y, 200.0, "offset is Flutter pixels");
    assert_eq!(state.min_extent.y, -100.0);
    assert_eq!(state.finite_max_offset().y, 300.0);
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollPosition>()
            .unwrap()
            .0
            .y,
        300.0,
        "painted window start = pixels 200 + shift 100"
    );
    assert_eq!(
        viewport_state_of(&app, root)
            .last_layout
            .corrected_scroll_offset,
        200.0
    );
    let notifications: Vec<ScrollNotification> = app
        .world_mut()
        .resource_mut::<bevy::ecs::message::Messages<ScrollNotification>>()
        .drain()
        .collect();
    let updated_offset = notifications
        .iter()
        .find_map(|notification| match notification {
            ScrollNotification::Updated { offset, .. } => Some(*offset),
            _ => None,
        })
        .expect("jump emits Updated");
    let updated_metrics = notifications
        .iter()
        .find_map(|notification| match notification {
            ScrollNotification::Updated { metrics, .. } => Some(*metrics),
            _ => None,
        })
        .expect("jump emits Updated");
    assert_eq!(updated_metrics.pixels.y, 200.0);
    assert_eq!(updated_metrics.min_extent.y, -100.0);
    assert_eq!(updated_metrics.max_extent.y, 300.0);
    assert_eq!(updated_metrics.viewport.y, 400.0);
    assert_eq!(updated_offset.y, 200.0);

    // Jump to the legal pixels minimum -100 (window 0).
    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, -100.0)));
    settle(&mut app, 2);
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

    // Restoration saves and restores the pixels offset, not the
    // shifted window coordinate (saved 200, window 300).
    app.world_mut()
        .write_message(ScrollTo::jump(root, Vec2::new(0.0, 200.0)));
    settle(&mut app, 4);
    assert_eq!(
        app.world()
            .resource::<bevy_ui_foundation::scroll::ScrollRestorationStore>()
            .saved_offset("centered"),
        Some(Vec2::new(0.0, 200.0)),
        "restoration stores Flutter pixels"
    );
    assert!(app.world_mut().despawn(root));
    let restored = spawn(&mut app);
    settle(&mut app, 3);
    let restored_state = state_of(&app, restored);
    assert_eq!(restored_state.offset.y, 200.0);
    assert_eq!(
        app.world()
            .entity(restored)
            .get::<ScrollPosition>()
            .unwrap()
            .0
            .y,
        300.0,
        "restored pixels map back to the shifted spacer window"
    );
    assert_eq!(
        viewport_state_of(&app, restored)
            .last_layout
            .corrected_scroll_offset,
        200.0
    );
}

#[test]
fn reverse_growth_floating_header_flips_user_scroll_direction() {
    // SCROLL-35/WP-29-1, Flutter `applyGrowthDirectionToScrollDirection`
    // (`rendering/sliver.dart:180-188`, applied in
    // `rendering/viewport.dart:825,849`): sections before the center
    // see the flipped user scroll direction. Viewport 400, anchor 0,
    // center = last sliver, slivers [500, floating header 50/100,
    // 300, center 100]: reverse total 900, pixels range -900..=0,
    // window = pixels + 900. At pixels -900 the header's reverse-pass
    // actual offset is (500 + 100) - (0 + 400) = 200 (off-screen,
    // effective 200, paint 0).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        CustomScrollView::new()
            .viewport_extent(Vec2::new(400.0, 400.0))
            .center_sliver(3)
            .offset_px(-900.0)
            .sliver(SliverSection::to_box(500.0, box_item))
            .sliver(SliverSection::floating_header(50.0, 100.0, header_item))
            .sliver(SliverSection::to_box(300.0, box_item))
            .sliver(SliverSection::to_box(100.0, box_item))
            .spawn_into(&mut commands, None)
    };
    app.world_mut().flush();
    settle(&mut app, 3);

    let state = state_of(&app, root);
    assert_eq!(state.offset.y, -900.0, "Flutter pixels minimum");
    assert_eq!(state.min_extent.y, -900.0);
    assert_eq!(state.finite_max_offset().y, 0.0);
    let hidden = viewport_state_of(&app, root);
    assert_eq!(
        hidden.last_layout.sections[1].constraints.growth_direction,
        bevy_ui_foundation::scroll::GrowthDirection::Reverse
    );
    assert_eq!(
        hidden.sections[1].header_state.effective_scroll_offset_px(),
        200.0,
        "off-screen header tracks its actual reverse-pass offset"
    );
    assert_eq!(hidden.last_layout.sections[1].geometry.paint_extent, 0.0);
    assert_eq!(item_positions(&mut app, 1)[0].main_extent_px, 50.0);

    // Moving the global pixels forward (wheel down, global direction
    // Reverse) lowers the reverse sliver's actual offset to 147. The
    // flipped direction is Forward, so the header reveals: pulled back
    // to maxExtent (100) and trailing by the 53 px delta -> effective
    // 47, paint 53 (Flutter `sliver_persistent_header.dart:651-691`).
    hover(&mut app, root);
    send_wheel(&mut app, -1.0);
    settle(&mut app, 1);
    assert_eq!(state_of(&app, root).offset.y, -847.0);
    let revealed = viewport_state_of(&app, root);
    assert_eq!(
        revealed.sections[1]
            .header_state
            .last_actual_scroll_offset_px(),
        Some(147.0)
    );
    assert_eq!(
        revealed.sections[1]
            .header_state
            .effective_scroll_offset_px(),
        47.0
    );
    assert_eq!(revealed.last_layout.sections[1].geometry.paint_extent, 53.0);
    assert_eq!(revealed.last_layout.sections[1].geometry.layout_extent, 0.0);
    assert_eq!(item_positions(&mut app, 1)[0].main_extent_px, 53.0);

    // Wheel back (global direction Forward flips to Reverse): the
    // header hides again, effective returns to maxExtent 100, paint 0.
    send_wheel(&mut app, 1.0);
    settle(&mut app, 1);
    assert_eq!(state_of(&app, root).offset.y, -900.0);
    let hidden_again = viewport_state_of(&app, root);
    assert_eq!(
        hidden_again.sections[1]
            .header_state
            .effective_scroll_offset_px(),
        100.0
    );
    assert_eq!(
        hidden_again.last_layout.sections[1].geometry.paint_extent,
        0.0
    );
    assert_eq!(item_positions(&mut app, 1)[0].main_extent_px, 50.0);
}

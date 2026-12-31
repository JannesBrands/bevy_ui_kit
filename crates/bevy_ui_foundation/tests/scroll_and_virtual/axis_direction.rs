//! WP-3 tests (found-scroll-sliver SCROLL-04): `AxisDirection`
//! derivation/mirroring, reversed wrapper paint, input-sign
//! unification (wheel/drag/keyboard), thumb mirroring, and
//! ensure-visible alignment in reversed (pixels) space.
//!
//! Flutter references: `ScrollView.getDirection`
//! (`widgets/scroll_view.dart:439-440`), reversed viewport growth
//! (`painting/basic_types.dart:209-277`: `up` = first item at the
//! bottom), `ScrollAction.getDirectionalIncrement`
//! (`widgets/scrollable_helpers.dart:452-456`), scrollbar painter
//! mirroring (`widgets/scrollbar.dart:704`), and
//! `getOffsetToReveal`'s pixels-space alignment formula
//! (`rendering/viewport.dart:1219-1241`).
//!
//! Spike outcome (WP-3 step 1, headless `test_app_with_ui`):
//! a `ColumnReverse`/`RowReverse` wrapper under Bevy's
//! `ScrollPosition` paints the first child anchored at the
//! bottom/right edge exactly at `ScrollPosition = max` and the
//! last child at the top/left at `0`, with no other layout
//! surprises — so the pure reverse flex suffices for paint
//! direction and the sync pass mirrors the painted
//! `ScrollPosition` (`max - pixels`) instead of teleporting the
//! state offset to `max` at spawn. Offsets therefore stay in
//! Flutter pixels space (`0` = first item side) everywhere.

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
    clippy::assert_is_empty,
    clippy::panic
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::input_focus::InputFocus;
use bevy::math::Vec2;
use bevy::ui::{FlexDirection, Node, PositionType, ScrollPosition, UiGlobalTransform, Val};
use bevy_ui_foundation::Styled;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    AxisDirection, EnsureVisible, ScrollAxis, ScrollBehaviorResource, ScrollConfig,
    ScrollContentWrapper, ScrollViewState,
};

use super::common::{scroll_test_app, test_app_with_ui, tick};
use super::{scrollbar_nodes, send_wheel, trigger_drag, trigger_drag_end, trigger_drag_start};

fn state_of(app: &App, root: Entity) -> ScrollViewState {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .clone()
}

fn scroll_position_of(app: &App, root: Entity) -> Vec2 {
    app.world().entity(root).get::<ScrollPosition>().unwrap().0
}

fn wrapper_of(app: &mut App, root: Entity) -> Entity {
    let mut wrappers = app
        .world_mut()
        .query_filtered::<(Entity, &ChildOf), With<ScrollContentWrapper>>();
    wrappers
        .iter(app.world())
        .find_map(|(entity, child_of)| (child_of.parent() == root).then_some(entity))
        .expect("scroll view should have a content wrapper")
}

fn wrapper_flex(app: &App, wrapper: Entity) -> FlexDirection {
    app.world()
        .entity(wrapper)
        .get::<Node>()
        .unwrap()
        .flex_direction
}

/// Spawns `n` fixed children under `wrapper`: 100px tall for a
/// vertical stack (`main_size` along the view's main axis).
fn spawn_fixed_children(app: &mut App, wrapper: Entity, n: usize) -> Vec<Entity> {
    let mut kids = Vec::new();
    for _ in 0..n {
        let kid = app
            .world_mut()
            .spawn((
                Node {
                    width: Val::Px(100.0),
                    height: Val::Px(100.0),
                    flex_shrink: 0.0,
                    ..Default::default()
                },
                ChildOf(wrapper),
            ))
            .id();
        kids.push(kid);
    }
    kids
}

fn rel_centres(app: &App, root: Entity, kids: &[Entity]) -> Vec<Vec2> {
    let root_centre = app
        .world()
        .entity(root)
        .get::<UiGlobalTransform>()
        .unwrap()
        .to_scale_angle_translation()
        .2;
    kids.iter()
        .map(|kid| {
            app.world()
                .entity(*kid)
                .get::<UiGlobalTransform>()
                .unwrap()
                .to_scale_angle_translation()
                .2
                - root_centre
        })
        .collect()
}

#[test]
fn direction_mirrors_on_state_and_paints_mirrored_scroll_position() {
    // Pinned extents: viewport 200, content 1000 => max offset 800.
    // A reversed view sits at pixels 0 (first-item side) while the
    // painted ScrollPosition mirrors to max (800).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .scroll_config(ScrollConfig::default().with_reverse(true))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.016);
    let state = state_of(&app, root);
    assert_eq!(state.axis_direction, AxisDirection::Up);
    assert_eq!(state.offset, Vec2::ZERO, "pixels stay at the start edge");
    assert_eq!(
        scroll_position_of(&app, root),
        Vec2::new(0.0, 800.0),
        "painted ScrollPosition mirrors to max - 0"
    );
    let wrapper = wrapper_of(&mut app, root);
    assert_eq!(wrapper_flex(&app, wrapper), FlexDirection::ColumnReverse);

    // Reversed wheel behaviour (F-03 preserved): one notch that
    // normally steps back 53px steps forward on the reversed view,
    // and the painted position mirrors accordingly (800 - 153).
    send_wheel(&mut app, 1.0);
    app.update();
    let state = state_of(&app, root);
    assert!(
        (state.offset.y - 53.0).abs() < 1e-3,
        "offset {} != 53",
        state.offset.y
    );
    assert_eq!(
        scroll_position_of(&app, root),
        Vec2::new(0.0, 800.0 - 53.0),
        "painted position mirrors the new pixels offset"
    );
}

#[test]
fn builder_reverse_and_explicit_direction_resolve() {
    // Builder `reverse(true)` on a horizontal view derives Left and
    // mirrors the painted x position.
    let mut app = scroll_test_app();
    let root_h = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal()
            .extents(Vec2::new(200.0, 400.0), Vec2::new(1_000.0, 400.0))
            .reverse(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.016);
    assert_eq!(state_of(&app, root_h).axis_direction, AxisDirection::Left);
    assert_eq!(scroll_position_of(&app, root_h), Vec2::new(800.0, 0.0));
    let wrapper_h = wrapper_of(&mut app, root_h);
    assert_eq!(wrapper_flex(&app, wrapper_h), FlexDirection::RowReverse);

    // Explicit Left via the builder on a vertical view mismatches
    // the axis and is ignored (derivation wins: Down, no mirror).
    let mut app = scroll_test_app();
    let root_v = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .axis_direction(AxisDirection::Left)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.016);
    assert_eq!(state_of(&app, root_v).axis_direction, AxisDirection::Down);
    assert_eq!(scroll_position_of(&app, root_v), Vec2::ZERO);

    // Explicit Up on a vertical view mirrors even without `reverse`.
    let mut app = scroll_test_app();
    let root_up = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .axis_direction(AxisDirection::Up)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.016);
    assert_eq!(state_of(&app, root_up).axis_direction, AxisDirection::Up);
    assert_eq!(scroll_position_of(&app, root_up), Vec2::new(0.0, 800.0));
}

#[test]
fn both_axis_view_flips_signs_only() {
    // WP-3: `Both` gets the semantic direction (Up from reverse)
    // but no layout flip and no paint mirroring.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::new(ScrollAxis::Both)
            .extents(Vec2::new(300.0, 200.0), Vec2::new(1_000.0, 1_000.0))
            .offset(Vec2::new(100.0, 100.0))
            .reverse(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.016);
    let state = state_of(&app, root);
    assert_eq!(state.axis_direction, AxisDirection::Up);
    assert_eq!(
        scroll_position_of(&app, root),
        Vec2::new(100.0, 100.0),
        "Both views never mirror the painted position"
    );
    let wrapper = wrapper_of(&mut app, root);
    assert_eq!(
        wrapper_flex(&app, wrapper),
        FlexDirection::Column,
        "Both keeps the base wrapper direction"
    );
}

#[test]
fn reversed_vertical_paints_first_child_at_bottom() {
    // Real layout spike assertions (see module docs): at pixels 0
    // the first child anchors at the bottom half of the 200px
    // viewport (centre +50 rel root centre) and the second at the
    // top half; at pixels max the last child sits at the top.
    let mut app = test_app_with_ui();
    let root = {
        let mut view = ScrollView::vertical().reverse(true);
        view.style_mut().width = Val::Px(400.0);
        view.style_mut().height = Val::Px(200.0);
        let mut commands = app.world_mut().commands();
        let entity = view.spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let wrapper = wrapper_of(&mut app, root);
    app.world_mut()
        .entity_mut(wrapper)
        .get_mut::<Node>()
        .unwrap()
        .height = Val::Px(1_000.0);
    let kids = spawn_fixed_children(&mut app, wrapper, 10);
    for _ in 0..4 {
        app.update();
    }
    let centres = rel_centres(&app, root, &kids);
    assert!(
        (centres[0].y - 50.0).abs() < 1.0,
        "first child anchors at the bottom, rel centre {}",
        centres[0].y
    );
    assert!(
        (centres[1].y + 50.0).abs() < 1.0,
        "second child fills the top half, rel centre {}",
        centres[1].y
    );
    assert!(
        centres[9].y < -200.0,
        "last child starts offscreen above, rel centre {}",
        centres[9].y
    );
    assert_eq!(
        scroll_position_of(&app, root),
        Vec2::new(0.0, 800.0),
        "pixels 0 paints at ScrollPosition max (1000 content - 200 viewport)"
    );

    // Pixels max: painted position 0, last child at the top.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, 800.0);
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(scroll_position_of(&app, root), Vec2::ZERO);
    let centres = rel_centres(&app, root, &kids);
    assert!(
        (centres[9].y + 50.0).abs() < 1.0,
        "last child anchors at the top at pixels max, rel centre {}",
        centres[9].y
    );
    assert!(
        (centres[0].y - 850.0).abs() < 1.0,
        "first child is far below at pixels max, rel centre {}",
        centres[0].y
    );
}

#[test]
fn reversed_horizontal_paints_first_child_at_right() {
    let mut app = test_app_with_ui();
    let root = {
        let mut view = ScrollView::horizontal().reverse(true);
        view.style_mut().width = Val::Px(200.0);
        view.style_mut().height = Val::Px(400.0);
        let mut commands = app.world_mut().commands();
        let entity = view.spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let wrapper = wrapper_of(&mut app, root);
    app.world_mut()
        .entity_mut(wrapper)
        .get_mut::<Node>()
        .unwrap()
        .width = Val::Px(1_000.0);
    let kids = spawn_fixed_children(&mut app, wrapper, 10);
    for _ in 0..4 {
        app.update();
    }
    let centres = rel_centres(&app, root, &kids);
    assert!(
        (centres[0].x - 50.0).abs() < 1.0,
        "first child anchors at the right edge, rel centre {}",
        centres[0].x
    );
    assert!(
        (centres[9].x + 850.0).abs() < 1.0,
        "last child starts offscreen left, rel centre {}",
        centres[9].x
    );
}

#[test]
fn keyboard_intents_follow_axis_direction() {
    // Re-audit S-09 (sign part): on an Up view ArrowDown/PageDown
    // decrease the pixels offset; Home/End stay pixels 0/max.
    let mut app = scroll_test_app();
    app.world_mut()
        .insert_resource(ButtonInput::<KeyCode>::default());
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .offset(Vec2::new(0.0, 200.0))
            .reverse(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .insert_resource(InputFocus::from_entity(root));

    let press = |app: &mut App, key: KeyCode| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear_just_pressed(key);
        tick(app, 0.06);
        tick(app, 0.06);
    };
    let offset_y = |app: &App| state_of(app, root).offset.y;

    press(&mut app, KeyCode::ArrowDown);
    assert!(
        (offset_y(&app) - 150.0).abs() < 1e-3,
        "ArrowDown on Up: 200-50, got {}",
        offset_y(&app)
    );
    press(&mut app, KeyCode::ArrowUp);
    assert!((offset_y(&app) - 200.0).abs() < 1e-3, "ArrowUp on Up: +50");
    press(&mut app, KeyCode::PageDown);
    assert!(
        (offset_y(&app) - 40.0).abs() < 1e-3,
        "PageDown on Up: -160 (80% of 200)"
    );
    press(&mut app, KeyCode::Home);
    assert!(offset_y(&app).abs() < 1e-3, "Home goes to pixels 0");
    press(&mut app, KeyCode::End);
    assert!(
        (offset_y(&app) - 800.0).abs() < 1e-3,
        "End goes to pixels max"
    );
}

#[test]
fn reversed_drag_and_fling_seed_forward() {
    // A steady downward drag on an Up view moves pixels forward,
    // and the release velocity seeds positive (the pre-WP-3
    // finalize path negated unconditionally and flung backwards).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0))
            .offset(Vec2::new(0.0, 1_000.0))
            .reverse(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let offset_y = |app: &App| state_of(app, root).offset.y;

    trigger_drag_start(&mut app, root);
    tick(&mut app, 0.01);
    trigger_drag(&mut app, root, Vec2::new(0.0, 10.0), Vec2::new(0.0, 10.0));
    app.update();
    assert!(
        (offset_y(&app) - 1_010.0).abs() < 1e-3,
        "downward drag on Up applies the full 10 px on the first sample (uncontested, #380), got {}",
        offset_y(&app)
    );
    for step in 2..=9u32 {
        tick(&mut app, 0.01);
        trigger_drag(
            &mut app,
            root,
            Vec2::new(0.0, 10.0 * step as f32),
            Vec2::new(0.0, 10.0),
        );
        app.update();
    }
    assert!(
        (offset_y(&app) - 1_090.0).abs() < 1e-3,
        "90px downward drag applies 90px forward, got {}",
        offset_y(&app)
    );
    trigger_drag_end(&mut app, root, Vec2::new(0.0, 90.0));
    app.update();
    let velocity = state_of(&app, root).scroll_velocity.y;
    assert!(
        (velocity - 1_000.0).abs() < 25.0,
        "release seeds ~+1000 px/s on Up, got {velocity}"
    );
}

#[test]
fn thumb_paint_mirrors_on_reversed_views() {
    // Flutter scrollbar painter: `_isReversed ? 1 - fractionPast :
    // fractionPast` (`widgets/scrollbar.dart:704`). Content 1000,
    // viewport 200 => thumb size 20%: at pixels 0 the mirrored
    // thumb sits at the track end (top 80%), at max at the start.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .show_scrollbar(true)
            .reverse(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (_, thumb) = scrollbar_nodes(&mut app, root);
    let thumb_top = |app: &App| match app.world().entity(thumb).get::<Node>().unwrap().top {
        Val::Percent(p) => p,
        other => panic!("thumb top should be percent, got {other:?}"),
    };

    tick(&mut app, 0.016);
    let top = thumb_top(&app);
    assert!(
        (top - 80.0).abs() < 1e-3,
        "pixels 0 paints thumb at track end, top {top}%"
    );

    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = Vec2::new(0.0, 800.0);
    tick(&mut app, 0.016);
    let top = thumb_top(&app);
    assert!(
        top.abs() < 1e-3,
        "pixels max paints thumb at track start, top {top}%"
    );
}

#[test]
fn ensure_visible_alignment_in_reversed_pixels_space() {
    // Target at physical content top+500 (size 50, viewport 200).
    // In pixels space of an Up view that rect starts at
    // 1000 - 500 - 50 = 450, so alignment 0 (leading/start edge)
    // lands at offset 450 and alignment 1 at 300 — the same
    // formula as a Down view, fed with the mirrored delta.
    for (alignment, expected) in [(0.0_f32, 450.0_f32), (1.0, 300.0)] {
        let mut app = test_app_with_ui();
        let root = {
            let mut view =
                ScrollView::vertical().extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0));
            view.style_mut().width = Val::Px(300.0);
            view.style_mut().height = Val::Px(200.0);
            let mut commands = app.world_mut().commands();
            let entity = view.reverse(true).spawn_into(&mut commands, None);
            app.world_mut().flush();
            entity
        };
        app.update();
        app.update();
        let wrapper = wrapper_of(&mut app, root);
        // Match the laid-out content extent to the pinned extents
        // (1000): Bevy's layout clamps `ScrollPosition` against the
        // real content bottom, which must reach the pinned max for
        // the mirrored paint position (800 at pixels 0) to apply.
        app.world_mut()
            .entity_mut(wrapper)
            .get_mut::<Node>()
            .unwrap()
            .height = Val::Px(1_000.0);
        let target = app
            .world_mut()
            .commands()
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(500.0),
                    left: Val::Px(0.0),
                    width: Val::Px(300.0),
                    height: Val::Px(50.0),
                    ..Node::default()
                },
                ChildOf(wrapper),
            ))
            .id();
        app.world_mut().flush();
        app.update();
        app.update();

        app.world_mut()
            .entity_mut(target)
            .insert(EnsureVisible::new(0.0, alignment));
        tick(&mut app, 0.05);
        tick(&mut app, 0.05);
        tick(&mut app, 0.06);
        tick(&mut app, 0.06);
        let offset = state_of(&app, root).offset.y;
        assert!(
            (offset - expected).abs() < 1e-3,
            "alignment {alignment} lands at {expected}, got {offset}"
        );
    }
}

#[test]
fn inherited_reverse_flips_wrapper_and_builder_reverse_blocks_it() {
    // Resource inheritance (WP-2 path): a builder-silent root
    // inheriting reverse=true from the resource flips its wrapper
    // and mirrors paint on the first sync pass.
    let mut app = scroll_test_app();
    app.insert_resource(ScrollBehaviorResource::new(
        ScrollConfig::default().with_reverse(true),
    ));
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.016);
    assert_eq!(state_of(&app, root).axis_direction, AxisDirection::Up);
    let wrapper = wrapper_of(&mut app, root);
    assert_eq!(wrapper_flex(&app, wrapper), FlexDirection::ColumnReverse);
    assert_eq!(scroll_position_of(&app, root), Vec2::new(0.0, 800.0));

    // An explicit builder direction decision blocks inheritance.
    let mut app = scroll_test_app();
    app.insert_resource(ScrollBehaviorResource::new(
        ScrollConfig::default().with_reverse(true),
    ));
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .reverse(false)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.016);
    assert_eq!(state_of(&app, root).axis_direction, AxisDirection::Down);
    let wrapper = wrapper_of(&mut app, root);
    assert_eq!(wrapper_flex(&app, wrapper), FlexDirection::Column);
    assert_eq!(scroll_position_of(&app, root), Vec2::ZERO);
}

#[test]
fn live_reverse_toggle_flips_wrapper_and_paint() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    tick(&mut app, 0.016);
    let wrapper = wrapper_of(&mut app, root);
    assert_eq!(wrapper_flex(&app, wrapper), FlexDirection::Column);

    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollConfig>()
        .unwrap()
        .reverse = true;
    tick(&mut app, 0.016);
    assert_eq!(state_of(&app, root).axis_direction, AxisDirection::Up);
    assert_eq!(wrapper_flex(&app, wrapper), FlexDirection::ColumnReverse);
    assert_eq!(scroll_position_of(&app, root), Vec2::new(0.0, 800.0));

    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollConfig>()
        .unwrap()
        .reverse = false;
    tick(&mut app, 0.016);
    assert_eq!(state_of(&app, root).axis_direction, AxisDirection::Down);
    assert_eq!(wrapper_flex(&app, wrapper), FlexDirection::Column);
    assert_eq!(scroll_position_of(&app, root), Vec2::ZERO);
    assert_eq!(
        state_of(&app, root).offset,
        Vec2::ZERO,
        "pixels offset never teleported"
    );
}

#[test]
fn horizontal_wheel_on_left_view_flips_x() {
    // One Line notch in +x: Right steps +53, Left steps -53.
    let spawn = |app: &mut App, left: bool| {
        let mut commands = app.world_mut().commands();
        let mut view = ScrollView::horizontal()
            .extents(Vec2::new(200.0, 400.0), Vec2::new(1_000.0, 400.0))
            .offset(Vec2::new(100.0, 0.0));
        if left {
            view = view.axis_direction(AxisDirection::Left);
        }
        let entity = view.spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let send_x_wheel = |app: &mut App| {
        app.world_mut().write_message(MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 1.0,
            y: 0.0,
            window: Entity::PLACEHOLDER,
            phase: TouchPhase::Moved,
        });
        app.update();
    };

    let mut app = scroll_test_app();
    let right = spawn(&mut app, false);
    send_x_wheel(&mut app);
    assert!(
        (state_of(&app, right).offset.x - 153.0).abs() < 1e-3,
        "Right notch steps forward, got {}",
        state_of(&app, right).offset.x
    );

    let mut app = scroll_test_app();
    let left = spawn(&mut app, true);
    send_x_wheel(&mut app);
    assert!(
        (state_of(&app, left).offset.x - 47.0).abs() < 1e-3,
        "Left notch steps back, got {}",
        state_of(&app, left).offset.x
    );
}

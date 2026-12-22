//! `UiImage::fill()` sizing regression tests (issue #45).
//!
//! Flutter's `RenderImage` picks its layout size independently of the
//! fit (`rendering/image.dart` `_sizeForConstraints` folds the given
//! width/height into the constraints and otherwise keeps the image
//! aspect ratio at the intrinsic size); `BoxFit.fill` only stretches
//! the paint inside that box. Bevy's `NodeImageMode::Stretch` paints
//! the same way but contributes no intrinsic size, so a fill-fitted
//! image without an explicit size used to collapse to 0x0. These
//! tests assert the laid-out `ComputedNode` sizes for a 200x100
//! (non-square) asset across the sizing combinations.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::cast_precision_loss
)]

use bevy::app::App;
use bevy::asset::{AssetId, Assets, Handle};
use bevy::color::Alpha as _;
use bevy::ecs::entity::Entity;
use bevy::image::Image;
use bevy::math::Vec2;
use bevy::ui::widget::{ImageNode, NodeImageMode};
use bevy::ui::{AlignItems, ContentSize, FlexDirection, Node, Val};
use bevy_ui_foundation::FadeInImageState;
use bevy_ui_foundation::prelude::*;

use super::common::{computed_size, spawn_root, test_app_with_ui};

fn sized_image(width: u32, height: u32) -> Image {
    let mut image = Image {
        data: Some(vec![255; (width * height * 4) as usize]),
        ..Image::default()
    };
    image.texture_descriptor.size.width = width;
    image.texture_descriptor.size.height = height;
    image.texture_descriptor.size.depth_or_array_layers = 1;
    image
}

fn add_image(app: &mut App, width: u32, height: u32) -> Handle<Image> {
    app.world_mut()
        .resource_mut::<Assets<Image>>()
        .add(sized_image(width, height))
}

/// Runs frames until measure, layout, and asset propagation settle.
fn settle(app: &mut App) {
    app.update();
    app.update();
}

fn assert_size(app: &App, entity: Entity, expected: Vec2) {
    let size = computed_size(app, entity);
    assert!(
        (size.x - expected.x).abs() < 0.01 && (size.y - expected.y).abs() < 0.01,
        "expected laid-out size {expected}, got {size}"
    );
}

#[test]
fn fill_without_size_uses_natural_image_size() {
    let mut app = test_app_with_ui();
    let handle = add_image(&mut app, 200, 100);
    let entity = spawn_root(&mut app, UiImage::new(handle).fill());
    settle(&mut app);
    assert_size(&app, entity, Vec2::new(200.0, 100.0));
    // The paint mode stays Stretch: fill must keep distorting into an
    // explicit box instead of letterboxing like Contain (`Auto`).
    let image = app.world().entity(entity).get::<ImageNode>().unwrap();
    assert!(matches!(image.image_mode, NodeImageMode::Stretch));
}

#[test]
fn fill_with_only_width_keeps_aspect_ratio() {
    let mut app = test_app_with_ui();
    let handle = add_image(&mut app, 200, 100);
    let entity = spawn_root(&mut app, UiImage::new(handle).fill().w_px(100.0));
    settle(&mut app);
    assert_size(&app, entity, Vec2::new(100.0, 50.0));
}

#[test]
fn fill_with_only_height_keeps_aspect_ratio() {
    let mut app = test_app_with_ui();
    let handle = add_image(&mut app, 200, 100);
    let entity = spawn_root(&mut app, UiImage::new(handle).fill().h_px(50.0));
    settle(&mut app);
    assert_size(&app, entity, Vec2::new(100.0, 50.0));
}

#[test]
fn fill_with_both_dimensions_uses_exact_box() {
    let mut app = test_app_with_ui();
    let handle = add_image(&mut app, 200, 100);
    let entity = spawn_root(&mut app, UiImage::new(handle).fill().size_px(120.0, 90.0));
    settle(&mut app);
    assert_size(&app, entity, Vec2::new(120.0, 90.0));
}

#[test]
fn fill_stretches_with_flex_parent_cross_axis() {
    let mut app = test_app_with_ui();
    let handle = add_image(&mut app, 200, 100);
    let parent = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                width: Val::Px(300.0),
                height: Val::Px(400.0),
                ..Node::default()
            })
            .id();
        drop(commands);
        app.world_mut().flush();
        parent
    };
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = UiImage::new(handle)
            .fill()
            .spawn_into(&mut commands, Some(parent));
        drop(commands);
        app.world_mut().flush();
        entity
    };
    settle(&mut app);
    // Cross-axis stretch pins the width at 300; the main-axis height
    // then follows the aspect ratio (300 * 100/200), as Flutter's
    // `_sizeForConstraints` derives it under a tight width, instead
    // of collapsing to zero.
    assert_size(&app, entity, Vec2::new(300.0, 150.0));
}

#[test]
fn fill_image_loading_after_spawn_grows_to_natural_size() {
    let mut app = test_app_with_ui();
    let handle = app.world_mut().resource::<Assets<Image>>().reserve_handle();
    let entity = spawn_root(&mut app, UiImage::new(handle.clone()).fill());
    settle(&mut app);
    assert_size(&app, entity, Vec2::ZERO);

    let id: AssetId<Image> = handle.id();
    app.world_mut()
        .resource_mut::<Assets<Image>>()
        .insert(id, sized_image(200, 100))
        .unwrap();
    settle(&mut app);
    assert_size(&app, entity, Vec2::new(200.0, 100.0));
}

#[test]
fn fill_follows_swapped_image_handle() {
    let mut app = test_app_with_ui();
    let first = add_image(&mut app, 200, 100);
    let second = add_image(&mut app, 40, 20);
    let entity = spawn_root(&mut app, UiImage::new(first).fill());
    settle(&mut app);
    assert_size(&app, entity, Vec2::new(200.0, 100.0));

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<ImageNode>()
        .unwrap()
        .image = second;
    settle(&mut app);
    assert_size(&app, entity, Vec2::new(40.0, 20.0));
}

#[test]
fn contain_without_size_uses_natural_image_size() {
    let mut app = test_app_with_ui();
    let handle = add_image(&mut app, 200, 100);
    let entity = spawn_root(&mut app, UiImage::new(handle));
    settle(&mut app);
    assert_size(&app, entity, Vec2::new(200.0, 100.0));
    let image = app.world().entity(entity).get::<ImageNode>().unwrap();
    assert!(matches!(image.image_mode, NodeImageMode::Auto));
}

#[test]
fn fill_keeps_its_size_when_the_image_node_changes() {
    let mut app = test_app_with_ui();
    let first = add_image(&mut app, 200, 100);
    let same_size = add_image(&mut app, 200, 100);
    let entity = spawn_root(&mut app, UiImage::new(first).fill());
    settle(&mut app);
    assert_size(&app, entity, Vec2::new(200.0, 100.0));

    // Bevy clears the measure of a non-`Auto` image on every change of
    // the `ImageNode`, for example on each frame of a fade.
    for alpha in [0.75, 0.5, 0.25] {
        app.world_mut()
            .get_mut::<ImageNode>(entity)
            .unwrap()
            .color
            .set_alpha(alpha);
        app.update();
        assert_size(&app, entity, Vec2::new(200.0, 100.0));
    }

    app.world_mut().get_mut::<ImageNode>(entity).unwrap().image = same_size;
    settle(&mut app);
    assert_size(&app, entity, Vec2::new(200.0, 100.0));
}

#[test]
fn fill_does_not_remeasure_on_idle_frames() {
    let mut app = test_app_with_ui();
    let handle = add_image(&mut app, 200, 100);
    let entity = spawn_root(&mut app, UiImage::new(handle).fill());
    settle(&mut app);
    let changed = |app: &App| {
        app.world()
            .entity(entity)
            .get_change_ticks::<ContentSize>()
            .unwrap()
            .changed
    };
    let before = changed(&app);
    settle(&mut app);
    assert_eq!(changed(&app), before);
}

/// Spawns a `FadeInImage` with a 200x100 placeholder and returns the
/// root, the placeholder, and the target image.
fn spawn_fade(app: &mut App, configure: impl FnOnce(FadeInImage) -> FadeInImage) -> [Entity; 3] {
    let placeholder = add_image(app, 200, 100);
    let target = add_image(app, 400, 400);
    let root = spawn_root(app, configure(FadeInImage::new(placeholder, target)));
    settle(app);
    let state = app.world().get::<FadeInImageState>(root).unwrap();
    [root, state.placeholder_entity, state.image_entity]
}

#[test]
fn filling_fade_in_image_without_size_uses_the_placeholder_size() {
    let mut app = test_app_with_ui();
    for entity in spawn_fade(&mut app, |fade| fade.fit(UiImageFit::Fill)) {
        assert_size(&app, entity, Vec2::new(200.0, 100.0));
    }
}

#[test]
fn filling_fade_in_image_fills_an_explicit_size() {
    // Larger and smaller than the placeholder, neither with its aspect ratio.
    for size in [Vec2::new(300.0, 60.0), Vec2::new(60.0, 90.0)] {
        let mut app = test_app_with_ui();
        let entities = spawn_fade(&mut app, |fade| {
            fade.fit(UiImageFit::Fill).size_px(size.x, size.y)
        });
        for entity in entities {
            assert_size(&app, entity, size);
        }
    }
}

#[test]
fn containing_fade_in_image_without_size_uses_the_placeholder_size() {
    let mut app = test_app_with_ui();
    let [root, placeholder, _] = spawn_fade(&mut app, |fade| fade);
    for entity in [root, placeholder] {
        assert_size(&app, entity, Vec2::new(200.0, 100.0));
    }
}

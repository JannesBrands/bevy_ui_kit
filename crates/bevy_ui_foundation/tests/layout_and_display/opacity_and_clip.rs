//! Opacity and clip tests, split from `layout_and_display`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::asset::{AssetApp as _, AssetPlugin, Assets, Handle};
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::image::Image;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::shader::{Shader, ShaderRef};
use bevy::text::TextColor;
use bevy::ui::{
    Display, Node, Overflow, PositionType, Val, ZIndex, widget::ImageNode, widget::Text,
};
use bevy::ui_render::prelude::UiMaterial;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    EffectiveOpacity, UiIconMarker, register_clip_corner_shader, spawn_shape_clip_occluders,
};

use super::common::{children_of, node, test_app};

#[test]
fn hierarchical_opacity_propagates_without_double_attenuation_and_icons_resolve() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<UiIconRegistry>()
        .register_glyph("terrain", "\u{E564}");

    let (outer, inner_text, icon_entity, clip_entity) = {
        let mut commands = app.world_mut().commands();
        let outer = Opacity::new(0.5)
            .bg(Color::srgba(1.0, 0.0, 0.0, 1.0))
            .spawn_into(&mut commands, None);
        let inner = Opacity::new(0.5).spawn_into(&mut commands, Some(outer));
        let inner_text = UiText::new("Hello")
            .color(Color::srgba(1.0, 1.0, 1.0, 1.0))
            .spawn_into(&mut commands, Some(inner));
        let icon_entity = UiIcon::new("terrain").spawn_into(&mut commands, Some(outer));
        let clip_entity = ClipRRect::new(16.0).spawn_into(&mut commands, Some(outer));
        app.world_mut().flush();
        (outer, inner_text, icon_entity, clip_entity)
    };

    // Run multiple frames to prove opacity is NOT attenuated twice!
    app.update();
    app.update();
    app.update();

    let outer_eff = app
        .world()
        .entity(outer)
        .get::<EffectiveOpacity>()
        .unwrap()
        .0;
    assert!((outer_eff - 0.5).abs() < 1e-4);

    let text_color = app
        .world()
        .entity(inner_text)
        .get::<TextColor>()
        .unwrap()
        .0
        .to_srgba();
    assert!((text_color.alpha - 0.25).abs() < 1e-3);

    let icon_text = app.world().entity(icon_entity).get::<Text>().unwrap();
    assert_eq!(icon_text.0, "\u{E564}");
    assert!(app.world().entity(icon_entity).contains::<UiIconMarker>());

    let clip_node = app.world().entity(clip_entity).get::<Node>().unwrap();
    assert_eq!(clip_node.overflow, Overflow::clip());
    assert_eq!(clip_node.display, Display::Flex);
}

#[test]
fn clip_rrect_backdrop_spawns_corner_occluders() {
    // With a backdrop colour, ClipRRect spawns one cutout quad per corner
    // (painted above the clipped children by the sync system); without one
    // it keeps the plain rectangular scissor behaviour.
    let mut app = test_app();
    let plain = {
        let mut commands = app.world_mut().commands();
        let entity = ClipRRect::new(12.0).spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert!(
        children_of(&app, plain)
            .iter()
            .all(|entity| !app.world().entity(*entity).contains::<ClipCornerOccluder>()),
        "no backdrop colour -> no occluders"
    );

    let clip = {
        let mut commands = app.world_mut().commands();
        let entity = ClipRRect::new(12.0)
            .backdrop_color(Color::srgb(0.25, 0.5, 0.75))
            .size_px(240.0, 44.0)
            .spawn_into(&mut commands, Some(plain));
        app.world_mut().flush();
        entity
    };
    let occluders: Vec<Entity> = children_of(&app, clip)
        .into_iter()
        .filter(|entity| app.world().entity(*entity).contains::<ClipCornerOccluder>())
        .collect();
    assert_eq!(occluders.len(), 4, "one occluder per corner");
    let centres: Vec<Vec2> = occluders
        .iter()
        .map(|entity| {
            app.world()
                .entity(*entity)
                .get::<ClipCornerOccluder>()
                .expect("occluder data")
                .corner_center
        })
        .collect();
    assert_eq!(
        centres,
        [
            Vec2::new(12.0, 12.0),
            Vec2::new(0.0, 12.0),
            Vec2::ZERO,
            Vec2::new(12.0, 0.0),
        ],
        "arc centres are inset by the radius from each corner"
    );
    for entity in &occluders {
        let node = node(&app, *entity);
        assert_eq!(node.position_type, PositionType::Absolute);
        assert_eq!(node.width, Val::Px(12.0));
        assert_eq!(node.height, Val::Px(12.0));
        assert!(
            app.world()
                .entity(*entity)
                .get::<Pickable>()
                .is_some_and(|pickable| *pickable == Pickable::IGNORE),
            "occluders never intercept picking"
        );
        // Local ZIndex keeps the occluders above the clipped content in
        // Bevy's subtree-scoped stack walk even when the content child is
        // attached AFTER the ClipRRect was spawned (the gallery's
        // imperative usage); insertion order alone buried them.
        let z_index = app
            .world()
            .entity(*entity)
            .get::<ZIndex>()
            .expect("occluder carries a local ZIndex");
        assert!(z_index.0 > 0, "occluder ZIndex must outrank plain content");
    }
    // Content attached after the clip (gallery pattern) does not demote
    // the occluders: they keep their ZIndex and the late child has none.
    let late_content = {
        let mut commands = app.world_mut().commands();
        let entity = Container::new()
            .size_px(240.0, 44.0)
            .spawn_into(&mut commands, Some(clip));
        app.world_mut().flush();
        entity
    };
    let content_z = app
        .world()
        .entity(late_content)
        .get::<ZIndex>()
        .map_or(0, |z_index| z_index.0);
    let occluder_z = app
        .world()
        .entity(occluders[0])
        .get::<ZIndex>()
        .expect("occluder ZIndex")
        .0;
    assert!(
        content_z < occluder_z,
        "late-attached content (z={content_z}) must stay below the occluders (z={occluder_z})"
    );
    // The material sync runs headless without panicking (no renderer:
    // Assets<ClipCornerMaterial> may be absent, which is a graceful skip).
    app.update();
}

#[test]
fn shape_clip_occluders_follow_per_corner_radii_and_skip_zero_corners() {
    // `spawn_shape_clip_occluders` is the surface-level shape clip
    // (md-surfaces WP-27-1): radii are [top_left, top_right,
    // bottom_right, bottom_left]; zero corners need no quad because
    // the rectangular scissor already cuts them exactly.
    let mut app = test_app();
    let host = {
        let mut commands = app.world_mut().commands();
        let entity = Container::new()
            .size_px(240.0, 44.0)
            .spawn_into(&mut commands, None);
        spawn_shape_clip_occluders(
            &mut commands,
            entity,
            [12.0, 0.0, 8.0, f32::NAN],
            Color::srgb(0.25, 0.5, 0.75),
        );
        app.world_mut().flush();
        entity
    };
    let occluders: Vec<Entity> = children_of(&app, host)
        .into_iter()
        .filter(|entity| app.world().entity(*entity).contains::<ClipCornerOccluder>())
        .collect();
    assert_eq!(occluders.len(), 2, "only the nonzero corners get a quad");
    let mut seen: Vec<(f32, Vec2)> = occluders
        .iter()
        .map(|entity| {
            let occluder = app
                .world()
                .entity(*entity)
                .get::<ClipCornerOccluder>()
                .expect("occluder data");
            assert_eq!(occluder.color, Color::srgb(0.25, 0.5, 0.75).to_linear());
            (occluder.radius_px, occluder.corner_center)
        })
        .collect();
    seen.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("finite radius"));
    assert_eq!(
        seen,
        [(8.0, Vec2::ZERO), (12.0, Vec2::new(12.0, 12.0))],
        "bottom-right centre is the quad origin; top-left is inset by its radius"
    );
    for entity in &occluders {
        let node = node(&app, *entity);
        assert_eq!(node.position_type, PositionType::Absolute);
        assert_eq!(node.width, node.height);
    }
    app.update();
}

#[test]
fn hierarchical_opacity_dims_image_node_tint_without_accumulating() {
    let mut app = test_app();

    let (outer, image_entity) = {
        let mut commands = app.world_mut().commands();
        let outer = Opacity::new(0.5).spawn_into(&mut commands, None);
        let image = UiImage::new(Handle::<Image>::default())
            .size_px(64.0, 64.0)
            .spawn_into(&mut commands, Some(outer));
        app.world_mut().flush();
        (outer, image)
    };

    // Multiple frames prove the tint is `base_alpha * effective_opacity`, never
    // attenuated twice.
    app.update();
    app.update();
    app.update();

    assert!(
        app.world()
            .entity(image_entity)
            .get::<ImageNode>()
            .is_some(),
        "UiImage must spawn an ImageNode"
    );
    let tint = app
        .world()
        .entity(image_entity)
        .get::<ImageNode>()
        .unwrap()
        .color
        .to_srgba();
    assert!((tint.alpha - 0.5).abs() < 1e-3, "alpha {}", tint.alpha);
    assert!((tint.red - 1.0).abs() < 1e-3);
    assert!((tint.green - 1.0).abs() < 1e-3);
    assert!((tint.blue - 1.0).abs() < 1e-3);

    let outer_eff = app
        .world()
        .entity(outer)
        .get::<EffectiveOpacity>()
        .unwrap()
        .0;
    assert!((outer_eff - 0.5).abs() < 1e-4);
}

#[test]
fn plugin_registration_is_idempotent() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, UiFoundationPlugin, UiFoundationPlugin));
    app.update();
}

#[test]
fn clip_material_registers_when_render_plugin_added_after_foundation() {
    // Regression for the registration-order bug: `UiFoundationPlugin`
    // registered *before* the renderer (e.g. before `DefaultPlugins`)
    // must still get the clip-corner material + shader, via
    // `Plugin::finish` re-checking the final plugin set.
    //
    // The `RenderPlugin` here is backendless (`backends: None`), so
    // renderer creation is skipped entirely and no GPU adapter is
    // touched — plugin *presence* is exactly what `finish` checks,
    // and `UiMaterialPlugin`'s main-world registration
    // (`Assets<ClipCornerMaterial>`, shader asset) needs no device.
    // A full GPU-backed `RenderPlugin` would make this test depend on
    // CI hardware/drivers for no additional coverage of the
    // registration-order logic.
    fn backendless_render_plugin() -> bevy::render::RenderPlugin {
        use bevy::render::settings::{RenderCreation, WgpuSettings};
        bevy::render::RenderPlugin {
            render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                backends: None,
                ..WgpuSettings::default()
            })),
            synchronous_pipeline_compilation: false,
            debug_flags: bevy::render::RenderDebugFlags::default(),
        }
    }

    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(UiFoundationPlugin);
    // `ImagePlugin`/`MeshPlugin` (as in `DefaultPlugins`) supply the
    // plugin/resource state `RenderPlugin`'s sub-plugins expect at
    // finish time.
    app.add_plugins((
        AssetPlugin::default(),
        bevy::image::ImagePlugin::default(),
        bevy::mesh::MeshPlugin,
        backendless_render_plugin(),
    ));
    assert!(
        !app.is_plugin_added::<bevy::ui_render::prelude::UiMaterialPlugin<ClipCornerMaterial>>(),
        "build ran before RenderPlugin existed, so nothing may be registered yet"
    );

    app.finish();

    assert!(
        app.is_plugin_added::<bevy::ui_render::prelude::UiMaterialPlugin<ClipCornerMaterial>>(),
        "finish must register the clip-corner material plugin"
    );
    assert!(
        app.world()
            .contains_resource::<Assets<ClipCornerMaterial>>(),
        "the material asset storage must exist after finish"
    );
    let handle = match ClipCornerMaterial::fragment_shader() {
        ShaderRef::Handle(handle) => Some(handle),
        ShaderRef::Default | ShaderRef::Path(_) => None,
    }
    .expect("finish must have registered the clip-corner shader");
    assert!(
        app.world()
            .resource::<Assets<Shader>>()
            .get(&handle)
            .is_some(),
        "the registered shader handle must resolve in this app"
    );
}

#[test]
fn clip_corner_shader_registers_in_two_sequential_apps() {
    // Headless app with shader storage but no renderer: registration must
    // succeed, be idempotent per app, and leave the material's fragment
    // shader handle resolvable in *that* app's `Assets<Shader>` — a second
    // sequential app must not inherit a dangling handle from the first.
    fn app_with_shaders() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Shader>();
        app
    }
    fn fragment_handle() -> Handle<Shader> {
        let handle = match ClipCornerMaterial::fragment_shader() {
            ShaderRef::Handle(handle) => Some(handle),
            ShaderRef::Default | ShaderRef::Path(_) => None,
        };
        handle.expect("clip material must reference a shader handle")
    }

    let mut first = app_with_shaders();
    assert!(register_clip_corner_shader(&mut first));
    let handle = fragment_handle();
    assert!(
        first
            .world()
            .resource::<Assets<Shader>>()
            .get(&handle)
            .is_some(),
        "the registered handle resolves in the first app"
    );

    let mut second = app_with_shaders();
    assert!(register_clip_corner_shader(&mut second));
    assert!(
        second
            .world()
            .resource::<Assets<Shader>>()
            .get(&handle)
            .is_some(),
        "the shader handle must be valid in the second app's Assets<Shader>"
    );

    // Registering again in the same app must not add a duplicate asset.
    let count = second.world().resource::<Assets<Shader>>().len();
    assert!(register_clip_corner_shader(&mut second));
    assert_eq!(second.world().resource::<Assets<Shader>>().len(), count);
}

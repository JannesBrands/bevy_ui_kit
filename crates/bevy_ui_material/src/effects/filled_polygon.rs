//! Filled-polygon effect: one closed polygon in a solid fill.
//!
//! [`Md3FilledPolygonPaint`] carries the painted points (plus their
//! bounding radius) so headless tests can read them;
//! [`Md3FilledPolygonMaterial`] is the GPU form, registered by
//! [`Md3CorePlugin`](crate::Md3CorePlugin) only when a renderer is
//! present. The loading indicator is its first user.
//!
//! Every material system guards its asset access with
//! `Option<ResMut<Assets<Md3FilledPolygonMaterial>>>`, so headless apps
//! still run. Ancestor `UiOpacity` scales the material alpha through
//! `effective_opacity_of`, recomputed from the theme colour each frame
//! so a runtime theme change recolours the fill. Assets are written
//! only on a real change.

use std::sync::Mutex;

use bevy::app::App;
use bevy::asset::{Asset, Assets, Handle};
use bevy::color::LinearRgba;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Without;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::{Vec2, Vec4};
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};
use bevy::ui_render::prelude::{MaterialNode, UiMaterial};
use bevy_ui_foundation::display::{UiOpacity, effective_opacity_of};

use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3SchemeCache, Md3Theme, resolve_scheme};
use crate::foundations::theme_scope::ScopedThemeQueries;

/// Maximum number of painted polygon points.
pub const MD3_FILLED_POLYGON_MAX_POINTS: usize = 192;

/// WGSL source for the filled-polygon shader, embedded at compile time.
pub const MD3_FILLED_POLYGON_WGSL: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/shaders/md_filled_polygon.wgsl"
));

/// Per-app handle of the registered filled-polygon shader.
#[derive(Resource, Debug, Default, Clone)]
pub struct Md3FilledPolygonShaderHandle(pub Option<Handle<Shader>>);

/// Process-wide shader handle consumed by `UiMaterial::fragment_shader`.
static MD3_FILLED_POLYGON_SHADER: Mutex<Option<Handle<Shader>>> = Mutex::new(None);

/// Painted polygon values in a plain component, readable without a GPU.
///
/// Points are in `dp` relative to the node centre, in outline order.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3FilledPolygonPaint {
    /// Outline points in order (`dp`, relative to the centre).
    pub points: [Vec2; MD3_FILLED_POLYGON_MAX_POINTS],
    /// Radius in `dp` of the circle bounding all points.
    pub bound_radius_dp: f32,
    /// Node size in `dp`, used to scale `dp` units to pixels.
    pub node_size_dp: f32,
    /// Fill colour token; `None` resolves to the primary role.
    pub fill_token: Option<SemanticToken>,
}

impl Default for Md3FilledPolygonPaint {
    fn default() -> Self {
        Self {
            points: [Vec2::ZERO; MD3_FILLED_POLYGON_MAX_POINTS],
            bound_radius_dp: 0.0,
            node_size_dp: 48.0,
            fill_token: Some(SemanticToken::Primary),
        }
    }
}

/// Uniform block consumed by `assets/shaders/md_filled_polygon.wgsl`.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Md3FilledPolygonMaterial {
    /// Fill colour; alpha already carries the ancestor opacity factor.
    #[uniform(0)]
    pub colour: LinearRgba,
    /// `(bound_radius_dp, node_size_dp, point_count, 0)`.
    #[uniform(0)]
    pub params: Vec4,
    /// Point pairs `(x0, y0, x1, y1)` in `dp` relative to the centre.
    #[uniform(0)]
    pub points: [Vec4; 96],
    /// Explicit padding to a 16-byte multiple, matching the WGSL.
    #[uniform(0)]
    pub padding: Vec4,
}

impl Default for Md3FilledPolygonMaterial {
    fn default() -> Self {
        Self {
            colour: LinearRgba::NONE,
            params: Vec4::ZERO,
            points: [Vec4::ZERO; 96],
            padding: Vec4::ZERO,
        }
    }
}

impl Md3FilledPolygonMaterial {
    const fn from_paint(paint: &Md3FilledPolygonPaint, colour: LinearRgba) -> Self {
        let mut points = [Vec4::ZERO; 96];
        let mut i = 0;
        while i < 96 {
            let a = paint.points[i * 2];
            let b = paint.points[i * 2 + 1];
            points[i] = Vec4::new(a.x, a.y, b.x, b.y);
            i += 1;
        }
        Self {
            colour,
            params: Vec4::new(
                paint.bound_radius_dp,
                paint.node_size_dp,
                bevy_ui_foundation::numeric::usize_to_f32(MD3_FILLED_POLYGON_MAX_POINTS),
                0.0,
            ),
            points,
            padding: Vec4::ZERO,
        }
    }
}

impl UiMaterial for Md3FilledPolygonMaterial {
    fn fragment_shader() -> ShaderRef {
        MD3_FILLED_POLYGON_SHADER
            .lock()
            .ok()
            .and_then(|handle| handle.clone())
            .map_or(ShaderRef::Default, ShaderRef::Handle)
    }
}

/// Registers the embedded filled-polygon shader in `Assets<Shader>`.
///
/// Returns `false` when the app has no shader asset storage (headless).
#[must_use]
pub fn register_md3_filled_polygon_shader(app: &mut App) -> bool {
    let Some(mut shaders) = app.world_mut().get_resource_mut::<Assets<Shader>>() else {
        return false;
    };
    let handle = shaders.add(Shader::from_wgsl(
        MD3_FILLED_POLYGON_WGSL,
        "md_filled_polygon.wgsl",
    ));
    if let Ok(mut slot) = MD3_FILLED_POLYGON_SHADER.lock() {
        *slot = Some(handle.clone());
    }
    app.world_mut()
        .insert_resource(Md3FilledPolygonShaderHandle(Some(handle)));
    true
}

fn fill_colour(
    entity: Entity,
    paint: &Md3FilledPolygonPaint,
    theme: &Md3Theme,
    scheme_cache: Option<&mut Md3SchemeCache>,
    scoped_theme: &ScopedThemeQueries<'_, '_>,
    opacities: &Query<&UiOpacity>,
) -> LinearRgba {
    let effective = scoped_theme
        .effective_cow(entity, Some(theme))
        .unwrap_or(std::borrow::Cow::Borrowed(theme));
    let scheme = resolve_scheme(&effective, scheme_cache);
    let token = paint.fill_token.unwrap_or(SemanticToken::Primary);
    let mut colour = scheme.color(token).to_linear();
    colour.alpha *= effective_opacity_of(entity, &scoped_theme.parents, opacities);
    colour
}

/// Attaches a [`MaterialNode<Md3FilledPolygonMaterial>`] to every new
/// filled-polygon paint. No-op without theme or material storage.
#[allow(
    clippy::type_complexity,
    reason = "the query tuple pairs each paint with its entity, mirroring the circular-arc attach system"
)]
pub fn attach_md3_filled_polygon_materials_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    opacities: Query<&UiOpacity>,
    mut materials: Option<ResMut<'_, Assets<Md3FilledPolygonMaterial>>>,
    paints: Query<
        (Entity, &Md3FilledPolygonPaint),
        Without<MaterialNode<Md3FilledPolygonMaterial>>,
    >,
) {
    let Some(theme) = theme.as_deref() else {
        return;
    };
    let Some(materials) = materials.as_mut() else {
        return;
    };
    for (entity, paint) in &paints {
        let colour = fill_colour(
            entity,
            paint,
            theme,
            scheme_cache.as_deref_mut(),
            &scoped_theme,
            &opacities,
        );
        commands.entity(entity).insert(MaterialNode(
            materials.add(Md3FilledPolygonMaterial::from_paint(paint, colour)),
        ));
    }
}

/// Pushes every [`Md3FilledPolygonPaint`] to its material.
///
/// The colour is recomputed from the theme every frame, so a runtime
/// theme change recolours the fill. The asset is written only on a
/// real change.
pub fn update_md3_filled_polygon_materials_system(
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    opacities: Query<&UiOpacity>,
    mut materials: Option<ResMut<'_, Assets<Md3FilledPolygonMaterial>>>,
    paints: Query<(
        Entity,
        &Md3FilledPolygonPaint,
        Option<&MaterialNode<Md3FilledPolygonMaterial>>,
    )>,
) {
    let Some(theme) = theme.as_deref() else {
        return;
    };
    let Some(materials) = materials.as_mut() else {
        return;
    };
    for (entity, paint, node) in &paints {
        let Some(node) = node else {
            continue;
        };
        let colour = fill_colour(
            entity,
            paint,
            theme,
            scheme_cache.as_deref_mut(),
            &scoped_theme,
            &opacities,
        );
        let expected = Md3FilledPolygonMaterial::from_paint(paint, colour);
        if let Some(existing) = materials.get(node.id())
            && (existing.colour.red - expected.colour.red).abs() <= f32::EPSILON
            && (existing.colour.green - expected.colour.green).abs() <= f32::EPSILON
            && (existing.colour.blue - expected.colour.blue).abs() <= f32::EPSILON
            && (existing.colour.alpha - expected.colour.alpha).abs() <= f32::EPSILON
            && (existing.params - expected.params).abs().max_element() <= f32::EPSILON
            && existing.points == expected.points
        {
            continue;
        }
        let Some(mut material) = materials.get_mut(node.id()) else {
            continue;
        };
        *material = expected;
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MD3_FILLED_POLYGON_MAX_POINTS, Md3FilledPolygonMaterial, Md3FilledPolygonPaint,
        attach_md3_filled_polygon_materials_system, update_md3_filled_polygon_materials_system,
    };
    use bevy::app::Update;
    use bevy::asset::Assets;
    use bevy::ecs::schedule::IntoScheduleConfigs;
    use bevy::math::Vec2;
    use bevy::prelude::{App, ChildOf, MinimalPlugins};
    use bevy::ui_render::prelude::MaterialNode;
    use bevy_ui_foundation::UiOpacity;

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities/materials must exist; failure is a test failure"
    )]
    fn ancestor_opacity_scales_filled_polygon_and_points_reach_the_material() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<Assets<Md3FilledPolygonMaterial>>();
        app.insert_resource(crate::foundations::theme::Md3Theme::default());
        app.add_systems(
            Update,
            (
                attach_md3_filled_polygon_materials_system,
                update_md3_filled_polygon_materials_system,
            )
                .chain(),
        );
        let root = app.world_mut().spawn(UiOpacity(0.5)).id();
        let mut paint = Md3FilledPolygonPaint::default();
        paint.points[0] = Vec2::new(1.0, 2.0);
        paint.points[1] = Vec2::new(3.0, 4.0);
        paint.bound_radius_dp = 24.0;
        let owner = app.world_mut().spawn((paint, ChildOf(root))).id();
        app.update();
        app.update();
        let handle = app
            .world()
            .get::<MaterialNode<Md3FilledPolygonMaterial>>(owner)
            .expect("attached filled-polygon material")
            .0
            .id();
        let material = app
            .world()
            .resource::<Assets<Md3FilledPolygonMaterial>>()
            .get(handle)
            .expect("fed material");
        assert!(
            (material.colour.alpha - 0.5).abs() < 1e-6,
            "alpha follows the ancestor factor: {}",
            material.colour.alpha
        );
        assert_eq!(material.points[0].x, 1.0);
        assert_eq!(material.points[0].z, 3.0);
        assert_eq!(
            material.params.z,
            bevy_ui_foundation::numeric::usize_to_f32(MD3_FILLED_POLYGON_MAX_POINTS),
            "point count reaches the uniform"
        );
    }
}

//! Circular arc SDF effect: one stroked arc plus an optional arrowhead.
//!
//! [`Md3CircularArcPaint`] carries the painted values (start, sweep,
//! arrowhead radius, alpha) so headless tests can read them;
//! [`Md3CircularArcMaterial`] is the GPU form, registered by
//! [`Md3CorePlugin`](crate::Md3CorePlugin) only when a renderer is present.
//! Built for reuse by the circular progress indicator later; the refresh
//! indicator is its first user.
//!
//! Every material system guards its asset access with
//! `Option<ResMut<Assets<Md3CircularArcMaterial>>>`, so headless apps still
//! run. Ancestor `UiOpacity` scales the material alpha through
//! `effective_opacity_of`, recomputed from the theme colour each frame so
//! a runtime theme change recolours the arc.

use std::sync::Mutex;

use bevy::app::App;
use bevy::asset::{Asset, Assets, Handle};
use bevy::color::{LinearRgba, Srgba};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Without;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::Vec4;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};
use bevy::ui_render::prelude::{MaterialNode, UiMaterial};
use bevy_ui_foundation::display::{UiOpacity, effective_opacity_of};

use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3SchemeCache, Md3Theme, resolve_scheme};
use crate::foundations::theme_scope::ScopedThemeQueries;

/// WGSL source for the circular-arc shader, embedded at compile time.
pub const MD3_CIRCULAR_ARC_WGSL: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/shaders/md_circular_arc.wgsl"
));

/// Per-app handle of the registered circular-arc shader.
#[derive(Resource, Debug, Default, Clone)]
pub struct Md3CircularArcShaderHandle(pub Option<Handle<Shader>>);

/// Process-wide shader handle consumed by `UiMaterial::fragment_shader`.
static MD3_CIRCULAR_ARC_SHADER: Mutex<Option<Handle<Shader>>> = Mutex::new(None);

/// Stroke-cap style of a painted arc, mirroring Flutter's `StrokeCap`.
///
/// Square caps extend half a stroke past each endpoint with a flat edge,
/// butt caps end flush at the endpoints, round caps add a semicircle
/// (`progress_indicator.dart:754-763`). The WGSL dispatch value rides in
/// the material's padding block.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Md3ArcCapMode {
    /// Flat cap extended half a stroke past each end (Flutter's
    /// indeterminate 2023 default and the refresh indicator's cap).
    #[default]
    Square,
    /// Flush flat cap at each end (Flutter's determinate 2023 default).
    Butt,
    /// Semicircular cap (Flutter's post-2023 default).
    Round,
}

impl Md3ArcCapMode {
    /// WGSL dispatch value stored in `padding.z`.
    #[must_use]
    pub const fn as_f32(self) -> f32 {
        match self {
            Self::Square => 0.0,
            Self::Butt => 1.0,
            Self::Round => 2.0,
        }
    }
}

/// Painted arc values in plain components, readable without a GPU.
///
/// Angles are radians clockwise from `+x` in screen space (y down).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3CircularArcPaint {
    /// Arc start angle.
    pub start_radians: f32,
    /// Arc sweep in radians.
    pub sweep_radians: f32,
    /// Arrowhead radius in `dp` (`0` paints no arrowhead).
    pub arrowhead_radius_dp: f32,
    /// Arc/arrow opacity factor in `0..=1`.
    pub alpha: f32,
    /// Centreline radius in `dp`.
    pub radius_dp: f32,
    /// Stroke width in `dp`.
    pub stroke_dp: f32,
    /// Node size in `dp`, used to scale `dp` units to pixels.
    pub node_size_dp: f32,
    /// Optional opaque background the arc is mixed over.
    ///
    /// When set, the material colour is the background/arc mix in sRGB
    /// at the paint alpha, drawn at full alpha: Bevy blends in linear
    /// space while Flutter blends in sRGB, so mixing on the CPU over the
    /// known background reproduces Flutter's faded colour. When `None`,
    /// the arc colour is drawn with the paint alpha instead.
    pub background_token: Option<SemanticToken>,
    /// Stroke-cap style at both arc ends.
    pub cap_mode: Md3ArcCapMode,
    /// Semantic colour role painted when no override is set.
    pub token: SemanticToken,
    /// Explicit arc colour; wins over [`Self::token`] (its alpha scales
    /// the painted alpha).
    pub color_override: Option<bevy::color::Color>,
}

impl Default for Md3CircularArcPaint {
    fn default() -> Self {
        Self {
            start_radians: 0.0,
            sweep_radians: 0.0,
            arrowhead_radius_dp: 0.0,
            alpha: 1.0,
            radius_dp: 8.5,
            stroke_dp: 2.5,
            node_size_dp: 28.0,
            background_token: None,
            cap_mode: Md3ArcCapMode::Square,
            token: SemanticToken::Primary,
            color_override: None,
        }
    }
}

/// Uniform block consumed by `assets/shaders/md_circular_arc.wgsl`.
///
/// Four `vec4`s keep the block at 64 bytes (16-byte alignment, WebGL2-safe).
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Md3CircularArcMaterial {
    /// Arc colour; alpha already carries paint alpha and ancestor opacity.
    #[uniform(0)]
    pub colour: LinearRgba,
    /// `(start, sweep, radius_dp, stroke_dp)`.
    #[uniform(0)]
    pub start_sweep_radius_stroke: Vec4,
    /// `(arrowhead_radius_dp, node_size_dp, 0, 0)`.
    #[uniform(0)]
    pub arrow_size: Vec4,
    /// Explicit padding to 64 bytes, matching the WGSL.
    #[uniform(0)]
    pub padding: Vec4,
}

impl Default for Md3CircularArcMaterial {
    fn default() -> Self {
        Self {
            colour: LinearRgba::NONE,
            start_sweep_radius_stroke: Vec4::ZERO,
            arrow_size: Vec4::ZERO,
            padding: Vec4::ZERO,
        }
    }
}

impl Md3CircularArcMaterial {
    const fn from_paint(paint: &Md3CircularArcPaint, colour: LinearRgba) -> Self {
        Self {
            colour,
            start_sweep_radius_stroke: Vec4::new(
                paint.start_radians,
                paint.sweep_radians,
                paint.radius_dp,
                paint.stroke_dp,
            ),
            arrow_size: Vec4::new(paint.arrowhead_radius_dp, paint.node_size_dp, 0.0, 0.0),
            padding: Vec4::new(0.0, 0.0, paint.cap_mode.as_f32(), 0.0),
        }
    }
}

impl UiMaterial for Md3CircularArcMaterial {
    fn fragment_shader() -> ShaderRef {
        MD3_CIRCULAR_ARC_SHADER
            .lock()
            .ok()
            .and_then(|handle| handle.clone())
            .map_or(ShaderRef::Default, ShaderRef::Handle)
    }
}

/// Registers the embedded circular-arc shader in `Assets<Shader>`.
///
/// Returns `false` when the app has no shader asset storage (headless).
#[must_use]
pub fn register_md3_circular_arc_shader(app: &mut App) -> bool {
    let Some(mut shaders) = app.world_mut().get_resource_mut::<Assets<Shader>>() else {
        return false;
    };
    let handle = shaders.add(Shader::from_wgsl(
        MD3_CIRCULAR_ARC_WGSL,
        "md_circular_arc.wgsl",
    ));
    if let Ok(mut slot) = MD3_CIRCULAR_ARC_SHADER.lock() {
        *slot = Some(handle.clone());
    }
    app.world_mut()
        .insert_resource(Md3CircularArcShaderHandle(Some(handle)));
    true
}

fn arc_colour(
    entity: Entity,
    paint: &Md3CircularArcPaint,
    theme: &Md3Theme,
    scheme_cache: Option<&mut Md3SchemeCache>,
    scoped_theme: &ScopedThemeQueries<'_, '_>,
    opacities: &Query<&UiOpacity>,
) -> LinearRgba {
    let effective = scoped_theme
        .effective_cow(entity, Some(theme))
        .unwrap_or(std::borrow::Cow::Borrowed(theme));
    let scheme = resolve_scheme(&effective, scheme_cache);
    let ancestor = effective_opacity_of(entity, &scoped_theme.parents, opacities);
    let paint_alpha = paint.alpha.clamp(0.0, 1.0);
    // The painted base colour: an explicit override wins over the token
    // role (the refresh indicator paints the default primary).
    let base = paint
        .color_override
        .unwrap_or_else(|| scheme.color(paint.token));
    // With a background token, mix background and primary in sRGB at the
    // paint alpha on the CPU and draw opaque (times ancestor opacity):
    // the GPU blends in linear space, which would wash the faded arc out.
    paint.background_token.map_or_else(
        || {
            let mut colour = base.to_linear();
            colour.alpha *= paint_alpha * ancestor;
            colour
        },
        |token| {
            let foreground = base.to_srgba();
            let background = scheme.color(token).to_srgba();
            let weight = paint_alpha * foreground.alpha;
            let mixed = Srgba {
                red: background
                    .red
                    .mul_add(1.0 - weight, foreground.red * weight),
                green: background
                    .green
                    .mul_add(1.0 - weight, foreground.green * weight),
                blue: background
                    .blue
                    .mul_add(1.0 - weight, foreground.blue * weight),
                alpha: 1.0,
            };
            let mut colour = bevy::color::Color::from(mixed).to_linear();
            colour.alpha = ancestor;
            colour
        },
    )
}

/// Attaches a [`MaterialNode<Md3CircularArcMaterial>`] to every new arc paint.
///
/// A no-op without theme or material storage. The colour is the theme
/// primary role, scaled by paint alpha and ancestor opacity.
#[allow(
    clippy::type_complexity,
    reason = "the query tuple pairs each paint with its entity, mirroring the shape-morph attach system"
)]
pub fn attach_md3_circular_arc_materials_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    opacities: Query<&UiOpacity>,
    mut materials: Option<ResMut<'_, Assets<Md3CircularArcMaterial>>>,
    paints: Query<(Entity, &Md3CircularArcPaint), Without<MaterialNode<Md3CircularArcMaterial>>>,
) {
    let Some(theme) = theme.as_deref() else {
        return;
    };
    let Some(materials) = materials.as_mut() else {
        return;
    };
    for (entity, paint) in &paints {
        let colour = arc_colour(
            entity,
            paint,
            theme,
            scheme_cache.as_deref_mut(),
            &scoped_theme,
            &opacities,
        );
        commands.entity(entity).insert(MaterialNode(
            materials.add(Md3CircularArcMaterial::from_paint(paint, colour)),
        ));
    }
}

/// Pushes every [`Md3CircularArcPaint`] to its material.
///
/// The colour is recomputed from the theme primary every frame, so a
/// runtime theme change recolours the arc. The asset is written only on a
/// real change, so a settled arc causes no upload.
pub fn update_md3_circular_arc_materials_system(
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    opacities: Query<&UiOpacity>,
    mut materials: Option<ResMut<'_, Assets<Md3CircularArcMaterial>>>,
    paints: Query<(
        Entity,
        &Md3CircularArcPaint,
        Option<&MaterialNode<Md3CircularArcMaterial>>,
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
        let colour = arc_colour(
            entity,
            paint,
            theme,
            scheme_cache.as_deref_mut(),
            &scoped_theme,
            &opacities,
        );
        let expected = Md3CircularArcMaterial::from_paint(paint, colour);
        if let Some(existing) = materials.get(node.id())
            && (existing.colour.red - expected.colour.red).abs() <= f32::EPSILON
            && (existing.colour.green - expected.colour.green).abs() <= f32::EPSILON
            && (existing.colour.blue - expected.colour.blue).abs() <= f32::EPSILON
            && (existing.colour.alpha - expected.colour.alpha).abs() <= f32::EPSILON
            && (existing.start_sweep_radius_stroke - expected.start_sweep_radius_stroke)
                .abs()
                .max_element()
                <= f32::EPSILON
            && (existing.arrow_size - expected.arrow_size)
                .abs()
                .max_element()
                <= f32::EPSILON
            && (existing.padding - expected.padding).abs().max_element() <= f32::EPSILON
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
        Md3CircularArcMaterial, Md3CircularArcPaint, attach_md3_circular_arc_materials_system,
        update_md3_circular_arc_materials_system,
    };
    use bevy::app::Update;
    use bevy::asset::Assets;
    use bevy::ecs::schedule::IntoScheduleConfigs;
    use bevy::prelude::{App, ChildOf, MinimalPlugins};
    use bevy::ui_render::prelude::MaterialNode;
    use bevy_ui_foundation::UiOpacity;

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities/materials must exist; failure is a test failure"
    )]
    fn ancestor_opacity_and_theme_recolour_the_arc_material() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<Assets<Md3CircularArcMaterial>>();
        app.insert_resource(crate::foundations::theme::Md3Theme::default());
        app.add_systems(
            Update,
            (
                attach_md3_circular_arc_materials_system,
                update_md3_circular_arc_materials_system,
            )
                .chain(),
        );
        let root = app.world_mut().spawn(UiOpacity(0.5)).id();
        let paint = Md3CircularArcPaint {
            alpha: 0.5,
            ..Md3CircularArcPaint::default()
        };
        let owner = app.world_mut().spawn((paint, ChildOf(root))).id();
        app.update();
        app.update();
        let handle = app
            .world()
            .get::<MaterialNode<Md3CircularArcMaterial>>(owner)
            .expect("attached arc material")
            .0
            .id();
        let material = app
            .world()
            .resource::<Assets<Md3CircularArcMaterial>>()
            .get(handle)
            .expect("fed material");
        // 0.5 paint alpha x 0.5 ancestor opacity.
        assert!(
            (material.colour.alpha - 0.25).abs() < 1e-6,
            "alpha follows paint and ancestor: {}",
            material.colour.alpha
        );
        let scheme = app
            .world()
            .resource::<crate::foundations::theme::Md3Theme>()
            .color_scheme();
        let primary = scheme.primary.to_linear();
        assert!(
            (material.colour.red - primary.red).abs() < 1e-6,
            "arc uses the primary role"
        );

        // With a background token the colour is the sRGB mix of surface and
        // primary at the paint alpha, drawn at ancestor-opacity alpha only.
        app.world_mut()
            .entity_mut(owner)
            .insert(Md3CircularArcPaint {
                alpha: 0.5,
                background_token: Some(crate::foundations::color::SemanticToken::Surface),
                ..Md3CircularArcPaint::default()
            });
        app.update();
        let material = app
            .world()
            .resource::<Assets<Md3CircularArcMaterial>>()
            .get(handle)
            .expect("fed material");
        assert!(
            (material.colour.alpha - 0.5).abs() < 1e-6,
            "mixed colour alpha is the ancestor factor only: {}",
            material.colour.alpha
        );
        let fg = scheme.primary.to_srgba();
        let bg = scheme.surface.to_srgba();
        let mixed = bevy::color::Color::from(bevy::color::Srgba {
            red: bg.red.mul_add(0.5, fg.red * 0.5),
            green: bg.green.mul_add(0.5, fg.green * 0.5),
            blue: bg.blue.mul_add(0.5, fg.blue * 0.5),
            alpha: 1.0,
        })
        .to_linear();
        assert!(
            (material.colour.red - mixed.red).abs() < 1e-6
                && (material.colour.green - mixed.green).abs() < 1e-6
                && (material.colour.blue - mixed.blue).abs() < 1e-6,
            "arc colour is the sRGB surface/primary mix"
        );
    }
}

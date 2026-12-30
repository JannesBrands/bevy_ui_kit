//! Ripple shader registration and GPU material.

use super::state::{DEFAULT_CORNER_RADIUS_PX, PRESSED_STATE_ALPHA, SPARKLE_CONSTANT_SEED};
use bevy::app::App;
use bevy::asset::{Asset, Assets, Handle};
use bevy::color::LinearRgba;
use bevy::ecs::resource::Resource;
use bevy::math::{Vec2, Vec4};
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};
use bevy::ui_render::prelude::UiMaterial;
use std::sync::Mutex;

/// WGSL source for the ripple shader, embedded at compile time.
pub const MD3_RIPPLE_WGSL: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/shaders/md_ripple.wgsl"
));

/// Per-app handle of the registered ripple shader.
///
/// [`register_md3_ripple_shader`] stores the handle it added to the
/// current app's `Assets<Shader>` here so hosts/tests can introspect
/// which shader instance their app uses.
#[derive(Resource, Debug, Default, Clone)]
pub struct Md3RippleShaderHandle(pub Option<Handle<Shader>>);

/// Process-wide shader handle consumed by `UiMaterial::fragment_shader`.
///
/// Bevy's `UiMaterial` trait offers no per-world shader hook (the associated
/// function receives no `World`), so the handle necessarily lives in static
/// storage.
///
/// Unlike the previous `OnceLock`, registration *replaces* it: a second `App`
/// in the same process (the test-suite pattern) registers its own shader
/// instance and becomes the active handle instead of silently referencing the
/// first app's stale assets.
///
/// Concurrent live apps still share the most recently registered handle -- an
/// inherent limitation of the trait API, documented here rather than hidden.
static MD3_RIPPLE_SHADER: Mutex<Option<Handle<Shader>>> = Mutex::new(None);

/// Uniform block consumed by `assets/shaders/md_ripple.wgsl`.
///
/// Field order and types must match the shader struct exactly; the automatic
/// `encase`/`ShaderType` layout produces the documented 240-byte uniform
/// (see the byte-offset table in the WGSL header — `scale_factor` occupies
/// the former padding slot at offset `72`, `corner_radii_px` stays
/// 16-byte aligned at offset `80`, the per-side border colours follow
/// `backdrop_color` at offsets `112`-`160`, and the backdrop-rect
/// triple closes the block at offsets `192`-`240`).
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Md3RippleMaterial {
    /// Base surface colour of the widget.
    #[uniform(0)]
    pub base_color: LinearRgba,
    /// Colour of the MD3 state layer, usually an `On*` foreground role.
    #[uniform(0)]
    pub state_layer_color: LinearRgba,
    /// State-layer opacity: `0.0`, `0.08` hover, or `0.10` pressed.
    #[uniform(0)]
    pub state_alpha: f32,
    /// Splash centre in normalised node UV space (`0..=1`).
    ///
    /// For `InkRipple` it is the *justified* centre: the press point lerped
    /// toward the box centre by the eased radius progress, fed per frame from
    /// `Md3RippleState::justified_ripple_origin` (`ink_ripple.dart:240-244`).
    /// For `InkSparkle` it is the raw press point; the shader performs its own
    /// centre mix (`ink_sparkle.dart:141-149`).
    #[uniform(0)]
    pub ripple_origin: Vec2,
    /// Radius progress in `0..=1`, independent of alpha.
    ///
    /// For `InkRipple` it is the eased growth: the `1 s` unconfirmed crawl
    /// from `RIPPLE_INITIAL_RADIUS_FRACTION`, parked at `RIPPLE_HELD_PROGRESS`
    /// while held and through both fade-outs, then completing over the
    /// remaining `225 ms` fraction after a confirm. The shader inverts the
    /// park mapping to Flutter's exact `0.30 * target -> target + 5` pixel
    /// radius.
    ///
    /// For `InkSparkle` it is the sparkle `_radiusScale` (`0..=1` over the
    /// first 75 % of `617 ms`).
    #[uniform(0)]
    pub ripple_progress: f32,
    /// Alpha progress in `0..=1`, independent of radius: the Flutter-model
    /// fade-in × fade-out for `InkRipple`, or the sparkle wave-alpha tween
    /// sequence for `InkSparkle`.
    #[uniform(0)]
    pub ripple_alpha_progress: f32,
    /// Sparkle speckle alpha in `0..=1` (the `_sparkleAlpha` tween
    /// sequence); ignored by the `InkRipple` branch.
    #[uniform(0)]
    pub sparkle_alpha_progress: f32,
    /// Splash factory selector: `0.0` for `Md3SplashFactory::InkRipple`
    /// (and `Md3SplashFactory::NoSplash`, whose alpha progress is always
    /// `0.0`), `1.0` for `Md3SplashFactory::InkSparkle`.
    #[uniform(0)]
    pub splash_mode: f32,
    /// Splash opacity snapshot from the press edge
    /// ([`Md3RippleSplashAlpha`](super::state::Md3RippleSplashAlpha)).
    ///
    /// It is the resolved pressed overlay alpha (`0.10` for M3 surfaces) that
    /// both the wavefront disc and the sparkle disc multiply by, exactly like
    /// Flutter, where the ink fade tweens run on the resolved overlay colour's
    /// alpha (`ink_ripple.dart`, `ink_sparkle.dart`).
    ///
    /// It stays fixed through the fade-out instead of following the state
    /// layer back down.
    #[uniform(0)]
    pub splash_alpha: f32,
    /// `InkSparkle` turbulence seed
    /// ([`Md3RippleSparkleSeed`](super::state::Md3RippleSparkleSeed)):
    /// offsets the shader's triangle-noise field per press so identical
    /// presses do not speckle alike. Ignored by the `InkRipple` branch.
    #[uniform(0)]
    pub sparkle_seed: f32,
    /// Physical pixels per logical pixel of the paint node
    /// (`1 / ComputedNode::inverse_scale_factor` of the paint entity,
    /// sanitised by
    /// [`ripple_scale_factor`](super::state::ripple_scale_factor)).
    ///
    /// The shader's `size` is in physical pixels (the same space Flutter's
    /// canvas scales its logical geometry into), so this factor converts the
    /// one logical length the shader still evaluates itself: the final-radius
    /// overshoot `5.0 * scale_factor` (`ink_ripple.dart:158`), whose target
    /// radius is already physical via `length(size)`.
    ///
    /// Corner radii need no shader-side factor because the systems feed them
    /// pre-scaled (see
    /// [`physical_corner_radii`](super::state::physical_corner_radii)).
    #[uniform(0)]
    pub scale_factor: f32,
    /// Per-corner radii in physical pixels as `(tl, tr, br, bl)`: the
    /// logical radii stored on
    /// [`Md3RippleState`](super::state::Md3RippleState) multiplied by
    /// [`scale_factor`](Self::scale_factor) when the systems feed the
    /// material, so the mask matches the physical-pixel shader box at
    /// every window scale.
    #[uniform(0)]
    pub corner_radii_px: Vec4,
    /// Surface that is assumed behind translucent widgets. The shader needs
    /// it to blend like Flutter, see the shader header.
    #[uniform(0)]
    pub backdrop_color: LinearRgba,
    /// Border colours of the paint node itself, per side.
    ///
    /// Bevy paints the node's border *under* this material
    /// (`stack_z_offsets::BORDER` below `MATERIAL`), and Flutter paints
    /// button borders behind the ink too (`borderOnForeground: false`,
    /// `button_style_button.dart:609`), so pixels on the border ring
    /// blend over the border colour, not over [`Self::backdrop_color`].
    /// The shader assumes the border colour there when it converts the
    /// sRGB ink blend to a linear fragment; without it the wash and the
    /// sparkles on the ring come out darkened and blue-shifted.
    #[uniform(0)]
    pub border_color_left: LinearRgba,
    /// Top border colour (see [`Self::border_color_left`]).
    #[uniform(0)]
    pub border_color_top: LinearRgba,
    /// Right border colour (see [`Self::border_color_left`]).
    #[uniform(0)]
    pub border_color_right: LinearRgba,
    /// Bottom border colour (see [`Self::border_color_left`]).
    #[uniform(0)]
    pub border_color_bottom: LinearRgba,
    /// Colour of the splash disc itself: Flutter resolves it
    /// independently at the press edge (the pressed overlay colour,
    /// or `ThemeData.splashColor` for plain `InkWell` surfaces), so
    /// the disc must not inherit the live state layer's RGB (a
    /// hover-only wash would otherwise paint the disc in the hover
    /// ink). Alpha is carried by [`Self::splash_alpha`]; only the
    /// RGB is read.
    #[uniform(0)]
    pub splash_color: LinearRgba,
    /// Absolute sparkle press point in physical pixels from the paint
    /// node's top-left, captured at splash creation
    /// ([`Md3RipplePressPoint`](super::state::Md3RipplePressPoint)).
    /// Unlike the uv [`Self::ripple_origin`] it does not drift when the
    /// paint node resizes mid-splash (a closing chip drawer).
    #[uniform(0)]
    pub splash_origin_px: Vec2,
    /// Paint-node centre at splash creation, physical pixels from the
    /// top-left: the sparkle centre tween's end point
    /// (`ink_sparkle.dart:141-144`), likewise resize-immune.
    #[uniform(0)]
    pub splash_centre_px: Vec2,
    /// Coloured sibling rect behind the paint target, as
    /// `(min_x, min_y, max_x, max_y)` in physical pixels from the
    /// paint node's top-left (see `Md3RippleBackdropRect`). A
    /// zero-area rect disables the rect destination.
    #[uniform(0)]
    pub backdrop_rect: Vec4,
    /// Per-corner radii of [`Self::backdrop_rect`] in physical pixels
    /// as `(tl, tr, br, bl)`.
    #[uniform(0)]
    pub backdrop_rect_radii: Vec4,
    /// Background colour of the backdrop-rect source, linearised.
    /// Pixels inside the rect assume this destination instead of
    /// [`Self::backdrop_color`]; alpha `0.0` disables the rect.
    #[uniform(0)]
    pub backdrop_rect_color: LinearRgba,
}

impl Default for Md3RippleMaterial {
    fn default() -> Self {
        Self {
            base_color: LinearRgba::NONE,
            state_layer_color: LinearRgba::WHITE,
            state_alpha: 0.0,
            ripple_origin: Vec2::splat(0.5),
            ripple_progress: 1.0,
            ripple_alpha_progress: 0.0,
            sparkle_alpha_progress: 0.0,
            splash_mode: 0.0,
            splash_alpha: PRESSED_STATE_ALPHA,
            sparkle_seed: SPARKLE_CONSTANT_SEED,
            scale_factor: 1.0,
            corner_radii_px: Vec4::splat(DEFAULT_CORNER_RADIUS_PX),
            backdrop_color: LinearRgba::WHITE,
            border_color_left: LinearRgba::NONE,
            border_color_top: LinearRgba::NONE,
            border_color_right: LinearRgba::NONE,
            border_color_bottom: LinearRgba::NONE,
            splash_color: LinearRgba::WHITE,
            splash_origin_px: Vec2::ZERO,
            splash_centre_px: Vec2::ZERO,
            backdrop_rect: Vec4::ZERO,
            backdrop_rect_radii: Vec4::ZERO,
            backdrop_rect_color: LinearRgba::NONE,
        }
    }
}

impl UiMaterial for Md3RippleMaterial {
    fn fragment_shader() -> ShaderRef {
        MD3_RIPPLE_SHADER
            .lock()
            .ok()
            .and_then(|handle| handle.clone())
            .map_or(ShaderRef::Default, ShaderRef::Handle)
    }
}

/// Registers the embedded ripple shader in `Assets<Shader>` and remembers its handle.
///
/// Every call adds a fresh shader instance to the current app (so a second
/// `App` in the same process never inherits a stale handle from the first) and
/// records it in [`Md3RippleShaderHandle`]. Returns `true` once a shader
/// handle is available.
///
/// Returns `false` when the app has no shader asset storage, which is the case
/// for headless `MinimalPlugins` runs.
#[must_use]
pub fn register_md3_ripple_shader(app: &mut App) -> bool {
    let Some(mut shaders) = app.world_mut().get_resource_mut::<Assets<Shader>>() else {
        return false;
    };
    let handle = shaders.add(Shader::from_wgsl(MD3_RIPPLE_WGSL, "md_ripple.wgsl"));
    if let Ok(mut slot) = MD3_RIPPLE_SHADER.lock() {
        *slot = Some(handle.clone());
    }
    app.world_mut()
        .insert_resource(Md3RippleShaderHandle(Some(handle)));
    true
}

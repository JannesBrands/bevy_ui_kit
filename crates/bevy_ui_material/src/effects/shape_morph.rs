//! Material Expressive SDF shape-morph effect.
//!
//! [`Md3ShapeMorphState`] morphs a widget between two
//! [`MorphShapeId`] shapes over time
//! and optionally draws a wavy progress track around the outline.
//! [`Md3ShapeMorphMaterial`] is the optional GPU representation, registered by
//! [`Md3CorePlugin`](crate::Md3CorePlugin) only when a renderer is present.
//!
//! The shader supports thirteen SDF shape families: the original eight
//! (ids 0–7, preserved exactly) plus regular-polygon/diamond families
//! added later (triangle 8, diamond 9, and the reserved hexagon 10,
//! heptagon 11, octagon 12 families no `MorphShapeId` maps to yet).
//! [`morph_shape_shader_id`] maps the full 35-shape Material Expressive
//! vocabulary onto them. The mapping is still a lossy aliasing, not an
//! equivalence — the exact members of each family (and which shapes
//! render misleadingly, e.g. `Heart` as a clover or `Gem` as a pentagon)
//! are enumerated on [`morph_shape_shader_id`]; adding true per-shape
//! families for those remaining aliases (heart/semicircle/gem SDFs) is
//! WGSL work tracked as follow-up. The Rust-side ids are the contract
//! it must keep.
//!
//! The same state also drives the corner-radius morph of action surfaces:
//! `retarget_radii` records the from/to radii and the update system
//! interpolates `Node::border_radius` (and the ripple material's corner
//! radii) over [`RADIUS_MORPH_DURATION_SECS`] with `Curves.fastOutSlowIn`,
//! mirroring Flutter's `Material` shape animation. The SDF *material* is
//! deliberately not attached to entities that own an
//! [`Md3RippleState`](crate::effects::Md3RippleState): a node renders one
//! `UiMaterial` surface, and the morph shader's primary-colour SDF fill would
//! replace the button's own container/ripple rendering.
//!
//! Every material system guards its asset access with
//! `Option<ResMut<Assets<Md3ShapeMorphMaterial>>>`, so headless tests still
//! advance the state machine without a GPU.
//!
//! Interop note: the trailing [`Vec2`] padding mirrors the WGSL `_padding`
//! field and keeps the uniform struct at the required 64 bytes.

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
use bevy::time::Time;
use bevy::ui::{BorderRadius, Node};
use bevy::ui_render::prelude::{MaterialNode, UiMaterial};
use bevy_ui_foundation::display::{UiOpacity, effective_opacity_of};

use crate::foundations::motion::EasingToken;
use crate::foundations::shape::MorphShapeId;
use crate::foundations::theme::{Md3SchemeCache, Md3Theme, resolve_scheme};
use crate::foundations::theme_scope::ScopedThemeQueries;

/// Duration of a full shape morph in seconds.
pub const SHAPE_MORPH_DURATION_SECS: f32 = 0.45;
/// Duration of an action-surface corner-radius morph in seconds.
///
/// Flutter's `Material` widget animates shape (border radius) rebuilds over
/// `kThemeChangeDuration` (`200 ms`) with `Curves.fastOutSlowIn`
/// (`material/material.dart`), which is the foundations `Legacy` easing
/// token. The expressive `SpringPreset::DefaultSpatial` spring exists in
/// `foundations::motion`, but the `Material` authority for button/container
/// shapes is the 200 ms tween, so radii follow that instead.
pub const RADIUS_MORPH_DURATION_SECS: f32 = 0.2;
/// Default wave amplitude as a fraction of the shorter half extent.
pub const DEFAULT_WAVE_AMPLITUDE: f32 = 0.0;

/// WGSL source for the shape-morph shader, embedded at compile time.
pub const MD3_SHAPE_MORPH_WGSL: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/shaders/md_shape_morph.wgsl"
));

/// Per-app handle of the registered shape-morph shader.
///
/// [`register_md3_shape_morph_shader`] stores the handle it added to the
/// current app's `Assets<Shader>` here so hosts/tests can introspect
/// which shader instance their app uses.
#[derive(Resource, Debug, Default, Clone)]
pub struct Md3ShapeMorphShaderHandle(pub Option<Handle<Shader>>);

/// Process-wide shader handle consumed by `UiMaterial::fragment_shader`.
///
/// Same trait limitation (and same replace-on-register remedy) as the
/// ripple shader: see `MD3_RIPPLE_SHADER` in `effects::ripple::material`.
static MD3_SHAPE_MORPH_SHADER: Mutex<Option<Handle<Shader>>> = Mutex::new(None);

/// Uniform block consumed by `assets/shaders/md_shape_morph.wgsl`.
///
/// Field order and types must match the shader struct exactly; the automatic
/// `encase`/`ShaderType` layout produces the documented 64-byte uniform.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Md3ShapeMorphMaterial {
    /// Interior fill colour.
    #[uniform(0)]
    pub fill_color: LinearRgba,
    /// Optional wavy progress-track colour; alpha `0.0` hides the track.
    #[uniform(0)]
    pub track_color: LinearRgba,
    /// Source shape passed to [`morph_shape_shader_id`].
    #[uniform(0)]
    pub from_shape: u32,
    /// Target shape passed to [`morph_shape_shader_id`].
    #[uniform(0)]
    pub to_shape: u32,
    /// Morph factor in `0..=1`.
    #[uniform(0)]
    pub progress: f32,
    /// Shape rotation in radians.
    #[uniform(0)]
    pub rotation_rad: f32,
    /// Track wave amplitude as a fraction of the shorter half extent.
    #[uniform(0)]
    pub wave_amplitude: f32,
    /// Track wave phase in radians.
    #[uniform(0)]
    pub wave_phase: f32,
    /// Explicit padding so the uniform struct is 64 bytes, matching the WGSL.
    #[uniform(0)]
    pub padding: Vec2,
}

impl Default for Md3ShapeMorphMaterial {
    fn default() -> Self {
        Self {
            fill_color: LinearRgba::NONE,
            track_color: LinearRgba::NONE,
            from_shape: 0,
            to_shape: 0,
            progress: 1.0,
            rotation_rad: 0.0,
            wave_amplitude: DEFAULT_WAVE_AMPLITUDE,
            wave_phase: 0.0,
            padding: Vec2::ZERO,
        }
    }
}

impl UiMaterial for Md3ShapeMorphMaterial {
    fn fragment_shader() -> ShaderRef {
        MD3_SHAPE_MORPH_SHADER
            .lock()
            .ok()
            .and_then(|handle| handle.clone())
            .map_or(ShaderRef::Default, ShaderRef::Handle)
    }
}

/// Registers the embedded shape-morph shader in `Assets<Shader>`.
///
/// Every call adds a fresh shader instance to the current app (so a
/// second `App` in the same process never inherits a stale handle from
/// the first) and records it in [`Md3ShapeMorphShaderHandle`]. Returns
/// `true` once a shader handle is available and `false` when the app
/// has no shader asset storage, which is the case for headless
/// `MinimalPlugins` runs.
#[must_use]
pub fn register_md3_shape_morph_shader(app: &mut App) -> bool {
    let Some(mut shaders) = app.world_mut().get_resource_mut::<Assets<Shader>>() else {
        return false;
    };
    let handle = shaders.add(Shader::from_wgsl(
        MD3_SHAPE_MORPH_WGSL,
        "md_shape_morph.wgsl",
    ));
    if let Ok(mut slot) = MD3_SHAPE_MORPH_SHADER.lock() {
        *slot = Some(handle.clone());
    }
    app.world_mut()
        .insert_resource(Md3ShapeMorphShaderHandle(Some(handle)));
    true
}

/// Maps a Material Expressive shape onto the shader's SDF family id.
///
/// The shader implements thirteen families; ids 0–7 are the original
/// assignments and are preserved exactly, ids 8–12 were added without
/// disturbing them. The 35-shape vocabulary aliases onto them exactly
/// as follows (this table is the precise contract — aliased shapes
/// render as their family representative, not as themselves):
///
/// | id | WGSL family | Expressive shapes rendered with it |
/// |----|-------------|-------------------------------------|
/// | 0  | circle (`sd_circle`) | Circle, SemiCircle, PixelCircle |
/// | 1  | pill (`sd_pill`) | Oval, Pill |
/// | 2  | rounded square (`sd_rounded_square`) | Square, Slanted, Arch, Arrow, Bun |
/// | 3  | scallop, 6 lobes (`sd_scallop`) | ClamShell, Cookie4Sided, Cookie6Sided, Cookie7Sided, Cookie9Sided, Cookie12Sided, Flower |
/// | 4  | burst, 9 sharp lobes (`sd_burst`) | Sunny, VerySunny, Burst, Boom |
/// | 5  | clover, 4 lobes (`sd_clover`) | Ghostish, Clover4Leaf, Clover8Leaf, Puffy, PuffyDiamond, Heart |
/// | 6  | pentagon (`sd_ngon` 5) | Pentagon, Gem |
/// | 7  | soft burst, 12 soft lobes (`sd_soft_burst`) | Fan, SoftBurst, SoftBoom |
/// | 8  | triangle (`sd_ngon` 3, vertex up) | Triangle, PixelTriangle |
/// | 9  | diamond, rhombus (`sd_diamond`) | Diamond |
/// | 10 | hexagon (`sd_ngon` 6) | (reserved — no shape maps yet) |
/// | 11 | heptagon (`sd_ngon` 7) | (reserved — no shape maps yet) |
/// | 12 | octagon (`sd_ngon` 8) | (reserved — no shape maps yet) |
///
/// The triangle (`sd_ngon` with 3 sides, rotated vertex-up) and diamond
/// (rhombus edge-distance SDF) families replaced the old misleading
/// aliases where `Triangle` drew as a pentagon and `Diamond` as an
/// unrotated rounded square. Ids 10–12 exist because the plain regular
/// hexagon/heptagon/octagon SDFs are standard `sd_ngon` instances; the
/// 35-shape vocabulary has no plain-gon variants to map onto them (its
/// Cookie6/7/12Sided shapes are scalloped and stay on family 3).
///
/// Knowingly misleading aliases that remain (no closer family exists in
/// the shader yet): `Gem` (a shield/gemstone outline) draws as a
/// pentagon, `Heart` and `PuffyDiamond` draw as four-leaf clovers,
/// `SemiCircle` draws as a full circle, `PixelTriangle`/`PixelCircle`
/// draw as their smooth counterparts, and `Arch`/`Arrow`/`Bun`/`Fan`
/// draw as their nearest rounded families. These need dedicated WGSL
/// families (heart/semicircle/gem SDFs), not id-only fixes, so this
/// mapping is kept stable for persisted material ids except for the
/// 8/9 additions above.
#[allow(
    clippy::doc_markdown,
    reason = "the alias table names shapes in plain table cells; backticking every cell entry would make the table unreadable"
)]
#[must_use]
pub const fn morph_shape_shader_id(shape: MorphShapeId) -> u32 {
    match shape {
        MorphShapeId::Circle | MorphShapeId::SemiCircle | MorphShapeId::PixelCircle => 0,
        MorphShapeId::Oval | MorphShapeId::Pill => 1,
        MorphShapeId::Square
        | MorphShapeId::Slanted
        | MorphShapeId::Arch
        | MorphShapeId::Arrow
        | MorphShapeId::Bun => 2,
        MorphShapeId::ClamShell
        | MorphShapeId::Cookie4Sided
        | MorphShapeId::Cookie6Sided
        | MorphShapeId::Cookie7Sided
        | MorphShapeId::Cookie9Sided
        | MorphShapeId::Cookie12Sided
        | MorphShapeId::Flower => 3,
        MorphShapeId::Sunny
        | MorphShapeId::VerySunny
        | MorphShapeId::Burst
        | MorphShapeId::Boom => 4,
        MorphShapeId::Ghostish
        | MorphShapeId::Clover4Leaf
        | MorphShapeId::Clover8Leaf
        | MorphShapeId::Puffy
        | MorphShapeId::PuffyDiamond
        | MorphShapeId::Heart => 5,
        MorphShapeId::Pentagon | MorphShapeId::Gem => 6,
        MorphShapeId::Fan | MorphShapeId::SoftBurst | MorphShapeId::SoftBoom => 7,
        MorphShapeId::Triangle | MorphShapeId::PixelTriangle => 8,
        MorphShapeId::Diamond => 9,
        // Ids 10-12 (hexagon/heptagon/octagon) are reserved WGSL families
        // with no MorphShapeId mapping yet; see the doc table above.
    }
}

/// Animation state for a Material Expressive shape morph.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3ShapeMorphState {
    /// Shape the animation started from.
    pub from_shape: MorphShapeId,
    /// Shape the animation targets.
    pub to_shape: MorphShapeId,
    /// Morph factor in `0..=1`; `1.0` means fully morphed.
    pub progress: f32,
    /// Rotation applied to the shape in radians.
    pub rotation_rad: f32,
    /// Wavy track amplitude as a fraction of the shorter half extent.
    pub wave_amplitude: f32,
    /// Wavy track phase in radians.
    pub wave_phase: f32,
    /// Corner radii `[tl, tr, br, bl]` the radius morph started from.
    pub from_radii_px: [f32; 4],
    /// Corner radii `[tl, tr, br, bl]` the radius morph targets.
    pub to_radii_px: [f32; 4],
    /// Seconds elapsed in the current radius morph.
    pub radii_elapsed_secs: f32,
    /// Total radius-morph duration in seconds (`200 ms` for action shapes).
    pub radii_duration_secs: f32,
    /// `true` when a radius morph was requested via
    /// [`Self::retarget_radii`]; pure SDF morphs (indicators) leave it unset
    /// so the update system never touches their node radii.
    pub radii_active: bool,
}

impl Default for Md3ShapeMorphState {
    fn default() -> Self {
        Self {
            from_shape: MorphShapeId::Circle,
            to_shape: MorphShapeId::Circle,
            progress: 1.0,
            rotation_rad: 0.0,
            wave_amplitude: DEFAULT_WAVE_AMPLITUDE,
            wave_phase: 0.0,
            from_radii_px: [0.0; 4],
            to_radii_px: [0.0; 4],
            radii_elapsed_secs: 0.0,
            radii_duration_secs: SHAPE_MORPH_DURATION_SECS,
            radii_active: false,
        }
    }
}

impl Md3ShapeMorphState {
    /// Starts a morph from `from_shape` to `to_shape` at progress `0.0`.
    #[must_use]
    pub const fn new(from_shape: MorphShapeId, to_shape: MorphShapeId) -> Self {
        Self {
            from_shape,
            to_shape,
            progress: 0.0,
            rotation_rad: 0.0,
            wave_amplitude: DEFAULT_WAVE_AMPLITUDE,
            wave_phase: 0.0,
            from_radii_px: [0.0; 4],
            to_radii_px: [0.0; 4],
            radii_elapsed_secs: 0.0,
            radii_duration_secs: SHAPE_MORPH_DURATION_SECS,
            radii_active: false,
        }
    }

    /// Creates a resting state that is fully settled on `shape`.
    #[must_use]
    pub const fn resting(shape: MorphShapeId) -> Self {
        Self {
            from_shape: shape,
            to_shape: shape,
            progress: 1.0,
            rotation_rad: 0.0,
            wave_amplitude: DEFAULT_WAVE_AMPLITUDE,
            wave_phase: 0.0,
            from_radii_px: [0.0; 4],
            to_radii_px: [0.0; 4],
            radii_elapsed_secs: 0.0,
            radii_duration_secs: RADIUS_MORPH_DURATION_SECS,
            radii_active: false,
        }
    }

    /// Sets the rotation in radians.
    #[must_use]
    pub const fn with_rotation(mut self, rotation_rad: f32) -> Self {
        self.rotation_rad = rotation_rad;
        self
    }

    /// Enables the wavy progress track with the given amplitude and phase.
    #[must_use]
    pub const fn with_wave(mut self, amplitude: f32, phase: f32) -> Self {
        self.wave_amplitude = amplitude;
        self.wave_phase = phase;
        self
    }

    /// Returns `true` once the morph has fully settled on [`Self::to_shape`].
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.progress >= 1.0
    }

    /// Retargets the morph, keeping the visually closer endpoint as the new
    /// starting shape and restarting progress at `0.0`.
    ///
    /// When the current progress is already past the midpoint the previous
    /// target becomes the new source, which avoids a visible jump.
    pub const fn retarget(&mut self, shape: MorphShapeId) {
        if self.progress >= 0.5 {
            self.from_shape = self.to_shape;
        }
        self.to_shape = shape;
        self.progress = 0.0;
    }

    /// Starts a corner-radius morph from `from_radii` to `to_radii` over
    /// [`RADIUS_MORPH_DURATION_SECS`] (`200 ms`, `Curves.fastOutSlowIn`).
    ///
    /// Equal endpoints settle immediately without activating the morph. The
    /// SDF progress also restarts so the two clocks stay in step.
    pub const fn retarget_radii(&mut self, from_radii: [f32; 4], to_radii: [f32; 4]) {
        let from_radii = sanitize_radii(from_radii);
        let to_radii = sanitize_radii(to_radii);
        self.from_radii_px = from_radii;
        self.to_radii_px = to_radii;
        self.radii_duration_secs = RADIUS_MORPH_DURATION_SECS;
        self.progress = 0.0;
        if from_radii[0].to_bits() == to_radii[0].to_bits()
            && from_radii[1].to_bits() == to_radii[1].to_bits()
            && from_radii[2].to_bits() == to_radii[2].to_bits()
            && from_radii[3].to_bits() == to_radii[3].to_bits()
        {
            self.radii_active = false;
            self.radii_elapsed_secs = RADIUS_MORPH_DURATION_SECS;
        } else {
            self.radii_active = true;
            self.radii_elapsed_secs = 0.0;
        }
    }

    /// Returns the current interpolated corner radii `[tl, tr, br, bl]`.
    ///
    /// Inactive morphs report their target radii. Active morphs ease with
    /// `Curves.fastOutSlowIn` (the foundations `Legacy` token), matching
    /// Flutter's `Material` shape animation.
    #[must_use]
    pub fn eased_radii(&self) -> [f32; 4] {
        if !self.radii_active {
            return self.to_radii_px;
        }
        let t = if self.radii_duration_secs <= 0.0 {
            1.0
        } else {
            (self.radii_elapsed_secs / self.radii_duration_secs).clamp(0.0, 1.0)
        };
        let eased = EasingToken::Legacy.sample(t);
        let mut radii = [0.0; 4];
        let mut index = 0;
        while index < 4 {
            radii[index] = (self.to_radii_px[index] - self.from_radii_px[index])
                .mul_add(eased, self.from_radii_px[index]);
            index += 1;
        }
        radii
    }

    /// Returns `true` while a corner-radius morph is still running.
    #[must_use]
    pub const fn radii_is_active(&self) -> bool {
        self.radii_active && self.radii_elapsed_secs < self.radii_duration_secs
    }

    /// Advances the morph by `delta_secs`.
    ///
    /// Non-finite or non-positive deltas are ignored; SDF progress saturates
    /// at `1.0` and the radius clock saturates at its duration.
    pub const fn advance(&mut self, delta_secs: f32) {
        if !delta_secs.is_finite() || delta_secs <= 0.0 {
            return;
        }
        if self.progress < 1.0 {
            self.progress = (self.progress + delta_secs / SHAPE_MORPH_DURATION_SECS).min(1.0);
        }
        if self.radii_active {
            self.radii_elapsed_secs =
                (self.radii_elapsed_secs + delta_secs).min(self.radii_duration_secs);
        }
    }
}

/// Clamps corner radii to finite, non-negative values.
const fn sanitize_radii(radii: [f32; 4]) -> [f32; 4] {
    let mut sanitized = [0.0; 4];
    let mut index = 0;
    while index < 4 {
        let radius = radii[index];
        sanitized[index] = if radius.is_finite() {
            radius.max(0.0)
        } else {
            0.0
        };
        index += 1;
    }
    sanitized
}

/// Progress value written into the shape-morph shader uniform.
///
/// Pure SDF morphs (the expressive loading indicator, which leaves
/// `radii_active` unset) sample `EasingToken::Standard` over the raw
/// progress — the identical easing the indicator's fallback renderer
/// paints (`loading_shader_progress` in `components::communication`), so
/// the GPU and fallback paths cannot drift apart. Radius morphs
/// (action surfaces) keep the raw progress.
fn shader_progress(morph: &Md3ShapeMorphState) -> f32 {
    let raw = morph.progress.clamp(0.0, 1.0);
    if morph.radii_active {
        raw
    } else {
        EasingToken::Standard.sample(raw)
    }
}

/// Attaches a [`MaterialNode<Md3ShapeMorphMaterial>`] to every new shape morph.
///
/// A no-op without `Assets<Md3ShapeMorphMaterial>` storage. The fill uses the
/// theme's primary role and the optional track uses the tertiary role.
///
/// Entities with an [`Md3RippleState`](crate::effects::Md3RippleState) are
/// excluded on purpose: those are action surfaces (buttons, FABs, segments)
/// whose rendering belongs to the ripple material plus node border radius.
/// The morph *state* still drives their corner radii headlessly (see
/// [`Md3ShapeMorphState::retarget_radii`]); attaching the SDF material too
/// would let its primary-colour fill replace the button surface.
#[allow(
    clippy::type_complexity,
    reason = "the query tuple pairs each morph state with its entity and the two exclusion filters that define attach eligibility"
)]
pub fn attach_md3_shape_morph_materials_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    opacities: Query<&UiOpacity>,
    mut materials: Option<ResMut<'_, Assets<Md3ShapeMorphMaterial>>>,
    morphs: Query<
        (Entity, &Md3ShapeMorphState),
        (
            Without<MaterialNode<Md3ShapeMorphMaterial>>,
            Without<crate::effects::Md3RippleState>,
        ),
    >,
) {
    let Some(theme) = theme.as_deref() else {
        return;
    };
    let Some(materials) = materials.as_mut() else {
        return;
    };
    // Resolved lazily through the shared cache on the first attach (see
    // the ripple attach system): never built when nothing needs a node.
    // WP-26-11/MAT-02: per-entity effective theme (scope >
    // transitional > global) with a one-entry memo on the theme
    // value, mirroring the ripple attach system.
    let mut scheme_cell: Option<(Md3Theme, crate::foundations::color::Md3ColorScheme)> = None;
    for (entity, morph) in &morphs {
        let effective_theme = scoped_theme
            .effective_cow(entity, Some(theme))
            .unwrap_or(std::borrow::Cow::Borrowed(theme));
        let scheme = match &scheme_cell {
            Some((cached_theme, cached_scheme)) if *cached_theme == *effective_theme => {
                *cached_scheme
            }
            _ => {
                let scheme = resolve_scheme(&effective_theme, scheme_cache.as_deref_mut());
                scheme_cell = Some((effective_theme.clone().into_owned(), scheme));
                scheme
            }
        };
        // `MaterialNode` alpha contract (foundation `effective_opacity_of`):
        // the initial fill/track alphas already carry the ancestor factor;
        // the per-frame update recomputes from the theme colours.
        let opacity_factor = effective_opacity_of(entity, &scoped_theme.parents, &opacities);
        let mut track_color = scheme.tertiary.to_linear();
        track_color.alpha = if morph.wave_amplitude > 0.0 {
            0.45 * opacity_factor
        } else {
            0.0
        };
        let mut fill_color = scheme.primary.to_linear();
        fill_color.alpha *= opacity_factor;
        let material = Md3ShapeMorphMaterial {
            fill_color,
            track_color,
            from_shape: morph_shape_shader_id(morph.from_shape),
            to_shape: morph_shape_shader_id(morph.to_shape),
            progress: shader_progress(morph),
            rotation_rad: morph.rotation_rad,
            wave_amplitude: morph.wave_amplitude,
            wave_phase: morph.wave_phase,
            padding: Vec2::ZERO,
        };
        commands
            .entity(entity)
            .insert(MaterialNode(materials.add(material)));
    }
}

/// Advances every shape morph and pushes the state to its material.
///
/// The state machine runs even when no material storage exists, so headless
/// tests can assert progress and Reduced Motion. The colour scheme is cached
/// and only regenerated when the theme's scheme inputs change.
pub fn update_md3_shape_morph_materials_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    opacities: Query<&UiOpacity>,
    mut materials: Option<ResMut<'_, Assets<Md3ShapeMorphMaterial>>>,
    // The radius write goes through a separate node query so it can land
    // on the owner's `Md3RipplePaintTarget` (the painted inner surface
    // of an action root) instead of the morph entity itself.
    mut nodes: Query<&mut Node>,
    mut morphs: Query<(
        Entity,
        &mut Md3ShapeMorphState,
        Option<&MaterialNode<Md3ShapeMorphMaterial>>,
        Option<&crate::effects::ripple::Md3RipplePaintTarget>,
        Option<&mut crate::effects::Md3RippleState>,
    )>,
) {
    let delta = time.map_or(0.0, |time| time.delta_secs());

    for (entity, mut morph, node, paint_target, ripple) in &mut morphs {
        // WP-26-11/MAT-02+MAT-03: reduced motion and the material
        // scheme resolve against the effective theme (scope >
        // transitional > global) per entity.
        let effective_theme = scoped_theme.effective_cow(entity, theme.as_deref());
        let reduced_motion = effective_theme
            .as_ref()
            .is_some_and(|theme| theme.reduced_motion);
        // Reduced Motion plays the morph at 20x time (5% duration,
        // Flutter `Normal`) through the same advance path instead of
        // snapping progress/radii to their endpoints.
        if reduced_motion {
            morph.advance(delta * 20.0);
        } else {
            morph.advance(delta);
        }

        // Corner-radius morph for action surfaces: interpolate the node
        // border radius and the ripple material's corner radii together
        // (`200 ms`, `Curves.fastOutSlowIn`). Runs before the material-node
        // handling so surfaces without an SDF material still morph.
        if morph.radii_active {
            let radii = morph.eased_radii();
            // Action roots keep the morph state on the footprint root
            // while the painted radius lives on the inner surface, which
            // is also the ripple paint target.
            let radius_entity = paint_target.map_or(entity, |target| target.0);
            if let Ok(mut ui_node) = nodes.get_mut(radius_entity) {
                let expected = BorderRadius::px(radii[0], radii[1], radii[2], radii[3]);
                if ui_node.border_radius != expected {
                    ui_node.border_radius = expected;
                }
            }
            if let Some(mut ripple) = ripple {
                let expected = Vec4::new(radii[0], radii[1], radii[2], radii[3]);
                if ripple.corner_radii_px != expected {
                    ripple.corner_radii_px = expected;
                }
            }
        }

        let Some(node) = node else {
            continue;
        };
        let Some(theme) = effective_theme.as_deref() else {
            continue;
        };
        let Some(materials) = materials.as_mut() else {
            continue;
        };

        let scheme = resolve_scheme(theme, scheme_cache.as_deref_mut());
        // `MaterialNode` alpha contract: scale the fill/track alphas by the
        // ancestor opacity factor, recomputed from the theme colours every
        // frame so the stored material never compounds the factor.
        let opacity_factor = effective_opacity_of(entity, &scoped_theme.parents, &opacities);
        let mut track_color = scheme.tertiary.to_linear();
        track_color.alpha = if morph.wave_amplitude > 0.0 {
            0.45 * opacity_factor
        } else {
            0.0
        };

        let mut fill_color = scheme.primary.to_linear();
        fill_color.alpha *= opacity_factor;
        let from_shape = morph_shape_shader_id(morph.from_shape);
        let to_shape = morph_shape_shader_id(morph.to_shape);
        let progress = shader_progress(&morph);

        // Epsilon guard (mirrors the ripple runtime): `get_mut` marks the
        // asset changed unconditionally, forcing a GPU buffer upload every
        // frame even for settled morphs. Compare first, write only on a
        // real change.
        if let Some(existing) = materials.get(node.id())
            && existing.fill_color == fill_color
            && existing.track_color == track_color
            && existing.from_shape == from_shape
            && existing.to_shape == to_shape
            && (existing.progress - progress).abs() <= f32::EPSILON
            && (existing.rotation_rad - morph.rotation_rad).abs() <= f32::EPSILON
            && (existing.wave_amplitude - morph.wave_amplitude).abs() <= f32::EPSILON
            && (existing.wave_phase - morph.wave_phase).abs() <= f32::EPSILON
        {
            continue;
        }

        let Some(mut material) = materials.get_mut(node.id()) else {
            continue;
        };
        material.fill_color = fill_color;
        material.track_color = track_color;
        material.from_shape = from_shape;
        material.to_shape = to_shape;
        material.progress = progress;
        material.rotation_rad = morph.rotation_rad;
        material.wave_amplitude = morph.wave_amplitude;
        material.wave_phase = morph.wave_phase;
    }
}

#[cfg(test)]
mod tests {
    use super::{Md3ShapeMorphState, SHAPE_MORPH_DURATION_SECS, morph_shape_shader_id};
    use crate::foundations::shape::MorphShapeId;

    #[test]
    fn morph_advances_and_saturates() {
        let mut morph = Md3ShapeMorphState::new(MorphShapeId::Circle, MorphShapeId::Burst);
        assert_eq!(morph.progress, 0.0);
        morph.advance(SHAPE_MORPH_DURATION_SECS / 4.0);
        assert!((morph.progress - 0.25).abs() < 1.0e-6);
        morph.advance(SHAPE_MORPH_DURATION_SECS);
        assert_eq!(morph.progress, 1.0);
        assert!(morph.is_complete());
    }

    #[test]
    fn retarget_keeps_the_closer_endpoint() {
        let mut morph = Md3ShapeMorphState::new(MorphShapeId::Circle, MorphShapeId::Pill);
        morph.progress = 0.1;
        morph.retarget(MorphShapeId::Square);
        assert_eq!(morph.from_shape, MorphShapeId::Circle);
        assert_eq!(morph.to_shape, MorphShapeId::Square);

        morph.progress = 0.9;
        morph.retarget(MorphShapeId::Heart);
        assert_eq!(morph.from_shape, MorphShapeId::Square);
        assert_eq!(morph.to_shape, MorphShapeId::Heart);
        assert_eq!(morph.progress, 0.0);
    }

    #[test]
    fn radius_morph_eases_over_200ms_and_settles_on_target() {
        use super::RADIUS_MORPH_DURATION_SECS;
        let mut morph = Md3ShapeMorphState::resting(MorphShapeId::Pill);
        assert!(!morph.radii_active);
        assert_eq!(morph.eased_radii(), [0.0; 4]);

        // Resting -> selected round toggle: 28 dp stadium to 16 dp.
        morph.retarget_radii([28.0; 4], [16.0; 4]);
        assert!(morph.radii_is_active());
        assert_eq!(morph.eased_radii(), [28.0; 4]);

        morph.advance(RADIUS_MORPH_DURATION_SECS / 2.0);
        let mid = morph.eased_radii();
        assert!(
            mid.iter().all(|radius| *radius > 16.0 && *radius < 28.0),
            "{mid:?}"
        );
        // fastOutSlowIn front-loads the morph: past the linear midpoint.
        assert!(mid[0] < 22.0, "{mid:?}");

        morph.advance(RADIUS_MORPH_DURATION_SECS);
        assert!(!morph.radii_is_active());
        assert_eq!(morph.eased_radii(), [16.0; 4]);

        // Equal endpoints never activate a morph (press keeps its outline).
        morph.retarget_radii([16.0; 4], [16.0; 4]);
        assert!(!morph.radii_active);
        assert_eq!(morph.eased_radii(), [16.0; 4]);

        // Invalid deltas leave the radius clock untouched.
        morph.retarget_radii([16.0; 4], [28.0; 4]);
        morph.advance(f32::NAN);
        assert_eq!(morph.radii_elapsed_secs, 0.0);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities/materials must exist; failure is a test failure"
    )]
    fn ancestor_opacity_scales_shape_morph_material_alphas() {
        // Same `MaterialNode` alpha contract as the ripple material: under
        // a 0.5 `Opacity` ancestor (`rendering/proxy_box.dart:886`) the
        // fill and wave-track alphas halve, recomputed from the theme
        // colours each frame.
        use super::Md3ShapeMorphMaterial;
        use bevy::app::Update;
        use bevy::asset::Assets;
        use bevy::ecs::schedule::IntoScheduleConfigs;
        use bevy::prelude::{App, ChildOf, MinimalPlugins};
        use bevy::ui_render::prelude::MaterialNode;
        use bevy_ui_foundation::display::UiOpacity;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<Assets<Md3ShapeMorphMaterial>>();
        app.insert_resource(crate::foundations::theme::Md3Theme::default());
        app.add_systems(
            Update,
            (
                super::attach_md3_shape_morph_materials_system,
                super::update_md3_shape_morph_materials_system,
            )
                .chain(),
        );

        let root = app.world_mut().spawn(UiOpacity(0.5)).id();
        let mut morph = Md3ShapeMorphState::resting(MorphShapeId::Circle);
        morph.wave_amplitude = 0.1;
        let owner = app.world_mut().spawn((morph, ChildOf(root))).id();
        app.update();
        app.update();

        let handle = app
            .world()
            .get::<MaterialNode<Md3ShapeMorphMaterial>>(owner)
            .expect("attached shape-morph material")
            .0
            .id();
        let material = app
            .world()
            .resource::<Assets<Md3ShapeMorphMaterial>>()
            .get(handle)
            .expect("fed material");
        assert!(
            (material.fill_color.alpha - 0.5).abs() < 1e-6,
            "fill alpha follows the ancestor factor: {}",
            material.fill_color.alpha
        );
        assert!(
            (material.track_color.alpha - 0.225).abs() < 1e-6,
            "track alpha follows the ancestor factor: {}",
            material.track_color.alpha
        );
    }

    #[test]
    fn shape_ids_map_onto_the_shader_families() {
        assert_eq!(morph_shape_shader_id(MorphShapeId::Circle), 0);
        assert_eq!(morph_shape_shader_id(MorphShapeId::Pill), 1);
        assert_eq!(morph_shape_shader_id(MorphShapeId::Square), 2);
        assert_eq!(morph_shape_shader_id(MorphShapeId::Cookie6Sided), 3);
        assert_eq!(morph_shape_shader_id(MorphShapeId::Burst), 4);
        assert_eq!(morph_shape_shader_id(MorphShapeId::Clover4Leaf), 5);
        assert_eq!(morph_shape_shader_id(MorphShapeId::Pentagon), 6);
        assert_eq!(morph_shape_shader_id(MorphShapeId::SoftBurst), 7);
        assert_eq!(morph_shape_shader_id(MorphShapeId::Triangle), 8);
        assert_eq!(morph_shape_shader_id(MorphShapeId::PixelTriangle), 8);
        assert_eq!(morph_shape_shader_id(MorphShapeId::Diamond), 9);
        // Gem stays on the pentagon family (documented alias).
        assert_eq!(morph_shape_shader_id(MorphShapeId::Gem), 6);
        for shape in MorphShapeId::ALL {
            // 10-12 (hexagon/heptagon/octagon) are reserved WGSL families.
            assert!(morph_shape_shader_id(shape) <= 9);
        }
    }
}

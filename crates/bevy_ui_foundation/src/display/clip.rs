//! Clip shapes and the rounded-corner occluder material.

use super::non_negative;
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use crate::motion::helpers::{attach_local_opacity, spawn_children};
use crate::numeric::non_negative_or;
use bevy::app::App;
use bevy::asset::{Asset, Assets, Handle};
use bevy::color::{Color, LinearRgba};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Query, ResMut};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};
use bevy::ui::{BackgroundColor, BorderRadius, Node, Overflow, PositionType, Val, ZIndex};
use bevy::ui_render::prelude::{MaterialNode, UiMaterial};
use std::collections::HashSet;
use std::sync::Mutex;

/// Clip policy for [`ClipRRect`] and [`ClipOval`], mirroring Flutter's
/// `Clip` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum UiClipBehavior {
    /// Do not clip the children (`Clip.none`).
    None,
    /// Clip children to the node bounds (`Clip.hardEdge`/`Clip.antiAlias`).
    ///
    /// Bevy's UI scissor is axis-aligned, so a rounded node still clips its
    /// children to the rectangle; the node's own background keeps the radius.
    #[default]
    HardEdge,
}

/// Rounded-rectangle clip container mirroring Flutter's `ClipRRect`.
///
/// Bevy's UI scissor is axis-aligned, so children are cut at the
/// rectangular bounds, not along the rounded corners.
///
/// Setting a [`backdrop_color`](Self::backdrop_color) (the solid
/// colour behind this node) spawns corner-cutout occluder quads that
/// paint that colour outside the rounded corners. That reproduces
/// Flutter's corner cut for content that bleeds to the corners.
///
/// Without a backdrop colour the node keeps the rectangular scissor
/// behaviour (its own background still rounds).
pub struct ClipRRect {
    /// Corner radius in logical pixels.
    pub radius_px: f32,
    /// Clip policy (`ClipRRect.clipBehavior`, default hard edge).
    pub clip_behavior: UiClipBehavior,
    /// Solid colour behind this node, used by the corner occluders.
    backdrop_color: Option<Color>,
    /// Layout and visual style of the clip node.
    style: UiStyle,
    /// Queued children clipped by this node.
    children: Vec<AnyUiElement>,
}

impl ClipRRect {
    /// Creates a clip container with the given corner radius.
    #[must_use]
    pub fn new(radius_px: f32) -> Self {
        let radius = non_negative(radius_px);
        let style = UiStyle {
            border_radius: BorderRadius::all(Val::Px(radius)),
            overflow: Overflow::clip(),
            ..UiStyle::default()
        };
        Self {
            radius_px: radius,
            clip_behavior: UiClipBehavior::HardEdge,
            backdrop_color: None,
            style,
            children: Vec::new(),
        }
    }

    /// Sets the clip policy (`ClipRRect.clipBehavior`).
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: UiClipBehavior) -> Self {
        self.clip_behavior = clip_behavior;
        self
    }

    /// Sets the solid backdrop colour painted over the clipped corners.
    ///
    /// The colour must match whatever is behind this node (for example the
    /// parent card's background); the occluders are opaque quads, so a
    /// backdrop with alpha blends the corner cut over the content beneath
    /// the clip node. Hosts respawn or rebuild the clip on theme changes
    /// that change the backdrop, exactly like other baked colours.
    #[must_use]
    pub const fn backdrop_color(mut self, color: Color) -> Self {
        self.backdrop_color = Some(color);
        self
    }
}

impl Styled for ClipRRect {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for ClipRRect {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for ClipRRect {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            radius_px,
            clip_behavior,
            backdrop_color,
            mut style,
            children,
        } = self;
        let radius = non_negative(radius_px);
        if style.border_radius == BorderRadius::ZERO {
            style.border_radius = BorderRadius::all(Val::Px(radius));
        }
        style.overflow = match clip_behavior {
            UiClipBehavior::None => Overflow::DEFAULT,
            UiClipBehavior::HardEdge => Overflow::clip(),
        };
        let entity = style.spawn_node_entity(commands, parent);
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        if clip_behavior != UiClipBehavior::None
            && radius > 0.0
            && let Some(backdrop) = backdrop_color
        {
            spawn_shape_clip_occluders(commands, entity, [radius; 4], backdrop);
        }
        entity
    }
}

/// Oval clip container mirroring Flutter's `ClipOval`.
pub struct ClipOval {
    /// Clip policy (`ClipOval.clipBehavior`, default hard edge).
    pub clip_behavior: UiClipBehavior,
    /// Layout and visual style of the clip node.
    style: UiStyle,
    /// Queued children clipped by this node.
    children: Vec<AnyUiElement>,
}

impl Default for ClipOval {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipOval {
    /// Creates an oval clip container.
    #[must_use]
    pub fn new() -> Self {
        let style = UiStyle {
            border_radius: BorderRadius::MAX,
            overflow: Overflow::clip(),
            ..UiStyle::default()
        };
        Self {
            clip_behavior: UiClipBehavior::HardEdge,
            style,
            children: Vec::new(),
        }
    }

    /// Sets the clip policy (`ClipOval.clipBehavior`).
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: UiClipBehavior) -> Self {
        self.clip_behavior = clip_behavior;
        self
    }
}

impl Styled for ClipOval {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for ClipOval {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for ClipOval {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            clip_behavior,
            mut style,
            children,
        } = self;
        style.border_radius = BorderRadius::MAX;
        style.overflow = match clip_behavior {
            UiClipBehavior::None => Overflow::DEFAULT,
            UiClipBehavior::HardEdge => Overflow::clip(),
        };
        let entity = style.spawn_node_entity(commands, parent);
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}

/// Rectangular clip container mirroring Flutter's `ClipRect`.
pub struct ClipRect {
    /// Clip policy (`ClipRect.clipBehavior`, default hard edge).
    pub clip_behavior: UiClipBehavior,
    /// Layout and visual style of the clip node.
    style: UiStyle,
    /// Queued children clipped by this node.
    children: Vec<AnyUiElement>,
}

impl Default for ClipRect {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipRect {
    /// Creates a rectangular clip container.
    #[must_use]
    pub fn new() -> Self {
        Self {
            clip_behavior: UiClipBehavior::HardEdge,
            style: UiStyle {
                overflow: Overflow::clip(),
                ..UiStyle::default()
            },
            children: Vec::new(),
        }
    }

    /// Sets the clip policy (`ClipRect.clipBehavior`).
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: UiClipBehavior) -> Self {
        self.clip_behavior = clip_behavior;
        self
    }
}

impl Styled for ClipRect {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for ClipRect {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for ClipRect {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            clip_behavior,
            mut style,
            children,
        } = self;
        style.overflow = match clip_behavior {
            UiClipBehavior::None => Overflow::DEFAULT,
            UiClipBehavior::HardEdge => Overflow::clip(),
        };
        let entity = style.spawn_node_entity(commands, parent);
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}

/// Local stack index of the corner occluders: high enough to sit above
/// any clipped content within the [`ClipRRect`] subtree regardless of
/// spawn order, scoped to that subtree by Bevy's stack walk.
const CLIP_CORNER_OCCLUDER_Z_INDEX: i32 = 1000;

/// Corner-cutout occluder quad data for [`ClipRRect`]: one per corner,
/// painting the backdrop colour outside the rounded arc (see
/// [`sync_clip_corner_materials_system`]).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ClipCornerOccluder {
    /// Backdrop colour painted outside the arc (linear RGBA).
    pub color: LinearRgba,
    /// Corner radius in logical pixels.
    pub radius_px: f32,
    /// Arc centre in the occluder quad's local pixel coordinates.
    pub corner_center: Vec2,
}

/// Embedded corner-cutout shader source.
pub const CLIP_CORNER_WGSL: &str = include_str!("../clip_corner.wgsl");

/// Per-app handle of the registered corner-cutout shader.
///
/// [`register_clip_corner_shader`] stores the handle it added to the
/// current app's `Assets<Shader>` here.
///
/// A second registration in the same app then reuses the existing
/// asset instead of adding a duplicate. A different app (which has
/// no such resource yet) always gets its own fresh shader instance.
///
/// `pub(crate)` because the `display` module's re-export list is owned
/// by a separate change; widen it there when that list is next touched.
#[allow(
    clippy::redundant_pub_crate,
    reason = "the display module's re-export list is owned by a separate change; widen there when it is next touched"
)]
#[derive(Resource, Debug, Default, Clone)]
pub(crate) struct ClipCornerShaderHandle(pub Option<Handle<Shader>>);

/// Process-wide shader handle consumed by `UiMaterial::fragment_shader`.
///
/// Bevy's `UiMaterial` trait offers no per-world shader hook (the
/// associated function receives no `World`), so the handle necessarily
/// lives in static storage.
///
/// Unlike the previous `OnceLock`, registration *replaces* it. A
/// second `App` in the same process (the test-suite pattern) registers
/// its own shader instance and becomes the active handle instead of
/// silently referencing the first app's stale assets.
///
/// Concurrent live apps still share the most recently registered
/// handle — an inherent limitation of the trait API, documented here
/// rather than hidden.
static CLIP_CORNER_SHADER: Mutex<Option<Handle<Shader>>> = Mutex::new(None);

/// Uniform block consumed by the corner-cutout shader.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, PartialEq)]
pub struct ClipCornerMaterial {
    /// Backdrop colour painted outside the arc.
    #[uniform(0)]
    pub color: LinearRgba,
    /// Corner radius in logical pixels.
    #[uniform(0)]
    pub radius_px: f32,
    /// Arc centre in the occluder quad's local pixel coordinates.
    #[uniform(0)]
    pub corner_center: Vec2,
}

impl UiMaterial for ClipCornerMaterial {
    fn fragment_shader() -> ShaderRef {
        CLIP_CORNER_SHADER
            .lock()
            .ok()
            .and_then(|handle| handle.clone())
            .map_or(ShaderRef::Default, ShaderRef::Handle)
    }
}

/// Registers the embedded corner-cutout shader in this app's
/// `Assets<Shader>` and remembers its handle.
///
/// Every app gets its own shader instance.
///
/// The first registration in an app adds the asset to *that* app's
/// storage (so a second `App` in the same process never inherits a
/// stale handle from the first) and records it in the per-app
/// `ClipCornerShaderHandle` resource.
///
/// Repeat registrations in the same app reuse the recorded handle
/// while it still resolves in that app's storage instead of adding a
/// duplicate.
///
/// Returns `false` only when the app has no shader asset storage.
/// Headless `MinimalPlugins` runs without a renderer keep the
/// rectangular clip.
#[must_use]
pub fn register_clip_corner_shader(app: &mut App) -> bool {
    if let Some(handle) = app
        .world()
        .get_resource::<ClipCornerShaderHandle>()
        .and_then(|recorded| recorded.0.clone())
        && app
            .world()
            .get_resource::<Assets<Shader>>()
            .is_some_and(|shaders| shaders.get(&handle).is_some())
    {
        if let Ok(mut slot) = CLIP_CORNER_SHADER.lock() {
            *slot = Some(handle);
        }
        return true;
    }
    let handle = {
        let Some(mut shaders) = app.world_mut().get_resource_mut::<Assets<Shader>>() else {
            return false;
        };
        shaders.add(Shader::from_wgsl(CLIP_CORNER_WGSL, "clip_corner.wgsl"))
    };
    if let Ok(mut slot) = CLIP_CORNER_SHADER.lock() {
        *slot = Some(handle.clone());
    }
    app.world_mut()
        .insert_resource(ClipCornerShaderHandle(Some(handle)));
    true
}

/// Bit-exact material equality (NaN-safe, unlike derived `PartialEq` on the
/// float uniforms, which would never match and would re-add an asset every
/// frame for a NaN-carrying occluder).
const fn same_clip_material(a: &ClipCornerMaterial, b: &ClipCornerMaterial) -> bool {
    a.color.red.to_bits() == b.color.red.to_bits()
        && a.color.green.to_bits() == b.color.green.to_bits()
        && a.color.blue.to_bits() == b.color.blue.to_bits()
        && a.color.alpha.to_bits() == b.color.alpha.to_bits()
        && a.radius_px.to_bits() == b.radius_px.to_bits()
        && a.corner_center.x.to_bits() == b.corner_center.x.to_bits()
        && a.corner_center.y.to_bits() == b.corner_center.y.to_bits()
}

/// Bit-exact hash key of a material's uniforms: exactly the bits
/// [`same_clip_material`] compares, packed so a `HashSet` of desired
/// materials can replace the linear `Vec` scans in
/// [`sync_clip_corner_materials_system`].
const fn clip_material_key(material: &ClipCornerMaterial) -> [u32; 7] {
    [
        material.color.red.to_bits(),
        material.color.green.to_bits(),
        material.color.blue.to_bits(),
        material.color.alpha.to_bits(),
        material.radius_px.to_bits(),
        material.corner_center.x.to_bits(),
        material.corner_center.y.to_bits(),
    ]
}

/// Resolves the material handle for `desired`, reusing the cached handle for
/// identical uniforms when one exists, adopting an identical asset already
/// in the store otherwise, and adding a new asset only as a last resort.
fn resolve_clip_material(
    materials: &mut Assets<ClipCornerMaterial>,
    cache: &mut Vec<(ClipCornerMaterial, Handle<ClipCornerMaterial>)>,
    desired: ClipCornerMaterial,
) -> Handle<ClipCornerMaterial> {
    if let Some((_, handle)) = cache
        .iter()
        .find(|(material, _)| same_clip_material(material, &desired))
        && materials
            .get(handle)
            .is_some_and(|asset| same_clip_material(asset, &desired))
    {
        return handle.clone();
    }
    let existing_id = materials
        .iter()
        .find_map(|(id, asset)| same_clip_material(asset, &desired).then_some(id));
    let handle = existing_id
        .and_then(|id| materials.get_strong_handle(id))
        .unwrap_or_else(|| materials.add(desired.clone()));
    cache.retain(|(material, _)| !same_clip_material(material, &desired));
    cache.push((desired, handle.clone()));
    handle
}

/// Attaches [`ClipCornerMaterial`] nodes to [`ClipCornerOccluder`]
/// quads spawned by [`ClipRRect`].
///
/// Material assets are deduplicated by their exact uniforms.
///
/// Identical occluders (across corners and clips, and across frames)
/// share one asset instead of adding a new one per occluder change.
///
/// Cache entries for uniform combinations no longer desired by any
/// occluder are pruned so their strong handles drop and asset tracking
/// can free the asset.
///
/// Inert without `Assets<ClipCornerMaterial>` (the `UiMaterialPlugin`
/// registers it when a renderer is present).
#[allow(
    clippy::implicit_hasher,
    reason = "the used-material set is concrete per-system Local state, not a caller-facing hasher-generic API"
)]
pub fn sync_clip_corner_materials_system(
    mut commands: Commands,
    mut materials: Option<ResMut<Assets<ClipCornerMaterial>>>,
    mut cache: Local<Vec<(ClipCornerMaterial, Handle<ClipCornerMaterial>)>>,
    mut used: Local<HashSet<[u32; 7]>>,
    mut occluders: Query<(
        Entity,
        &ClipCornerOccluder,
        Option<&MaterialNode<ClipCornerMaterial>>,
    )>,
) {
    let Some(materials) = materials.as_deref_mut() else {
        cache.clear();
        used.clear();
        return;
    };
    used.clear();
    for (entity, occluder, node) in &mut occluders {
        let desired = ClipCornerMaterial {
            color: occluder.color,
            radius_px: occluder.radius_px,
            corner_center: occluder.corner_center,
        };
        used.insert(clip_material_key(&desired));
        let current = node.and_then(|node| materials.get(&node.0));
        if current.is_some_and(|asset| same_clip_material(asset, &desired)) {
            continue;
        }
        let handle = resolve_clip_material(materials, &mut cache, desired);
        if node.is_some_and(|node| node.0 == handle) {
            continue;
        }
        commands.entity(entity).insert(MaterialNode(handle));
    }
    cache.retain(|(material, _)| used.contains(&clip_material_key(material)));
}

/// Spawns the corner-cutout occluders that turn a rectangular
/// `Overflow::clip()` node into a shape clip along its rounded corners.
///
/// `radii` are the four corner radii in `[top_left, top_right,
/// bottom_right, bottom_left]` order (the `ShapeSpec`-family order).
///
/// Corners with a zero (or non-finite) radius get no quad — a
/// rectangular scissor already cuts them exactly.
///
/// Each quad covers one `radius x radius` corner square. The shader
/// paints the backdrop outside the arc and leaves the inside transparent, so
/// children bleeding into the corners are cut along the rounded edge.
///
/// The backdrop must match what paints behind the clipped node (a
/// dialog's scrim, a known parent fill, …). Hosts that cannot name it
/// keep the plain rectangular clip, exactly like
/// [`ClipRRect::backdrop_color`].
///
/// Callers keep the node's own `Overflow::clip()` so content is also
/// bounded by the rectangle.
///
/// A high local [`ZIndex`] keeps the occluders above the clipped
/// children even when hosts attach those children after this node was
/// spawned, and they never intercept picking.
pub fn spawn_shape_clip_occluders(
    commands: &mut Commands,
    clip_entity: Entity,
    radii: [f32; 4],
    backdrop: Color,
) {
    let backdrop = backdrop.to_linear();
    let [top_left, top_right, bottom_right, bottom_left] =
        radii.map(|radius| non_negative_or(radius, 0.0));
    let zero = Val::Px(0.0);
    // (radius, left, right, top, bottom, arc centre in quad-local pixels)
    let corners = [
        (
            top_left,
            zero,
            Val::Auto,
            zero,
            Val::Auto,
            Vec2::new(top_left, top_left),
        ),
        (
            top_right,
            Val::Auto,
            zero,
            zero,
            Val::Auto,
            Vec2::ZERO.with_y(top_right),
        ),
        (bottom_right, Val::Auto, zero, Val::Auto, zero, Vec2::ZERO),
        (
            bottom_left,
            zero,
            Val::Auto,
            Val::Auto,
            zero,
            Vec2::new(bottom_left, 0.0),
        ),
    ];
    for (radius, left, right, top, bottom, corner_center) in corners {
        if radius <= 0.0 {
            continue;
        }
        commands.spawn((
            ClipCornerOccluder {
                color: backdrop,
                radius_px: radius,
                corner_center,
            },
            Node {
                position_type: PositionType::Absolute,
                left,
                right,
                top,
                bottom,
                width: Val::Px(radius),
                height: Val::Px(radius),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            // Local ZIndex: Bevy sorts siblings by it within this subtree
            // (`ui_stack_system`), so the occluders paint above the clipped
            // children even when hosts attach those children AFTER the
            // ClipRRect itself was spawned (imperative `spawn_into` use) —
            // insertion order alone would bury them under the content.
            // A local `ZIndex` stays inside the clip node's contiguous
            // stack range, unlike `GlobalZIndex`.
            ZIndex(CLIP_CORNER_OCCLUDER_Z_INDEX),
            Pickable::IGNORE,
            ChildOf(clip_entity),
        ));
    }
}

#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "inline tests assert on the fixture entities they spawned"
)]
#[cfg(test)]
mod tests {
    use super::{ClipCornerMaterial, ClipCornerOccluder, sync_clip_corner_materials_system};
    use bevy::MinimalPlugins;
    use bevy::app::{App, Update};
    use bevy::asset::Assets;
    use bevy::color::LinearRgba;
    use bevy::ecs::entity::Entity;
    use bevy::math::Vec2;
    use bevy::ui::Node;
    use bevy::ui_render::prelude::MaterialNode;

    fn material_handle(
        app: &App,
        entity: Entity,
    ) -> Option<bevy::asset::Handle<ClipCornerMaterial>> {
        app.world()
            .get::<MaterialNode<ClipCornerMaterial>>(entity)
            .map(|node| node.0.clone())
    }

    fn asset_count(app: &App) -> usize {
        app.world().resource::<Assets<ClipCornerMaterial>>().len()
    }

    fn set_color(app: &mut App, entity: Entity, color: LinearRgba) {
        let mut entity_mut = app.world_mut().entity_mut(entity);
        let mut occluder = entity_mut
            .get_mut::<ClipCornerOccluder>()
            .expect("occluder");
        occluder.color = color;
    }

    #[test]
    fn identical_occluders_share_one_material_asset_across_changes() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(Assets::<ClipCornerMaterial>::default());
        app.add_systems(Update, sync_clip_corner_materials_system);

        let occluder = |color: LinearRgba| {
            (
                ClipCornerOccluder {
                    color,
                    radius_px: 12.0,
                    corner_center: Vec2::new(12.0, 12.0),
                },
                Node::default(),
            )
        };
        let first = app.world_mut().spawn(occluder(LinearRgba::RED)).id();
        let second = app.world_mut().spawn(occluder(LinearRgba::RED)).id();

        app.update();
        assert_eq!(asset_count(&app), 1, "identical occluders share one asset");
        assert_eq!(material_handle(&app, first), material_handle(&app, second));

        // A changed colour adds exactly one new asset; changing back reuses
        // the original instead of adding a third.
        set_color(&mut app, first, LinearRgba::BLUE);
        app.update();
        assert_eq!(asset_count(&app), 2);
        set_color(&mut app, first, LinearRgba::RED);
        app.update();
        assert_eq!(asset_count(&app), 2, "changing back must not add an asset");
        assert_eq!(material_handle(&app, first), material_handle(&app, second));
    }
}

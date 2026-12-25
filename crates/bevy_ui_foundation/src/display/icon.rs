//! `UiIcon`, `UiImage`, and the icon registry sync system.

use super::{dim_color, finite, non_negative};
use crate::core::{IntoUiElement, Styled, UiStyle};
use crate::motion::helpers::attach_local_opacity;
use bevy::asset::{Assets, Handle};
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::query::{Added, Changed, Or};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::ecs::world::DeferredWorld;
use bevy::image::Image;
use bevy::math::UVec2;
use bevy::picking::Pickable;
use bevy::text::{
    Font, FontSize, FontSource, FontVariationTag, FontVariations, LineHeight, TextColor, TextFont,
};
use bevy::ui::widget::{ImageMeasure, ImageNode, NodeImageMode, Text};
use bevy::ui::{ComputedUiRenderTargetInfo, ContentSize, Node, NodeMeasure, Val};
use std::collections::{HashMap, HashSet};

/// Glyph used by [`UiIconRegistry::resolve`] when a name is not registered.
pub const FALLBACK_GLYPH: &str = "\u{2022}";

/// Registry resource mapping semantic icon names to font glyphs and an optional
/// icon font face.
#[derive(Debug, Clone, Default, Resource)]
pub struct UiIconRegistry {
    /// Optional font face used for icon glyphs.
    pub font: Option<Handle<Font>>,
    /// Mapping from semantic icon name to a static glyph string.
    pub glyphs: HashMap<&'static str, &'static str>,
}

impl UiIconRegistry {
    /// Creates an empty registry without an icon font.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers (or replaces) the glyph for `name`.
    pub fn register_glyph(&mut self, name: &'static str, glyph: &'static str) {
        self.glyphs.insert(name, glyph);
    }

    /// Sets the font face used for all icons.
    pub fn set_font(&mut self, font: Handle<Font>) {
        self.font = Some(font);
    }

    /// Returns the configured icon font face, if any.
    #[must_use]
    pub const fn font(&self) -> Option<&Handle<Font>> {
        self.font.as_ref()
    }

    /// Resolves `name` to its registered glyph, falling back to [`FALLBACK_GLYPH`].
    #[must_use]
    pub fn resolve(&self, name: &str) -> &'static str {
        self.glyphs.get(name).copied().unwrap_or(FALLBACK_GLYPH)
    }
}

/// Component hook that centers the glyph of an icon in its square node.
///
/// Bevy's default line height of `1.2` is taller than the node, so the glyph
/// would sit too low (Flutter `Icon` uses a height of `1.0`). A line height
/// other than the default stays.
pub fn center_icon_glyph(mut world: DeferredWorld, context: HookContext) {
    if let Some(mut line_height) = world.get_mut::<LineHeight>(context.entity)
        && *line_height == LineHeight::default()
    {
        *line_height = LineHeight::RelativeToFont(1.0);
    }
}

/// Marker component linking an icon text entity back to its semantic name.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(on_insert = center_icon_glyph)]
pub struct UiIconMarker {
    /// Semantic icon name looked up in [`UiIconRegistry`].
    pub name: String,
}

/// Optional per-entity glyph that takes precedence over the registry lookup.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct UiIconGlyphOverride(
    /// Literal glyph rendered for the linked icon.
    pub String,
);

/// Icon primitive that renders a registered glyph through a text node.
#[derive(Debug, Clone)]
pub struct UiIcon {
    /// Semantic icon name looked up in [`UiIconRegistry`].
    pub name: String,
    /// Glyph size in logical pixels.
    pub size_px: f32,
    /// Glyph fill color.
    pub color: Color,
    /// Opacity multiplier (`IconThemeData.opacity`, default `1.0`).
    pub opacity: f32,
    /// Variable-font `FILL` axis (`Icon.fill`).
    pub fill: Option<f32>,
    /// Variable-font `wght` axis (`Icon.weight`).
    pub weight: Option<f32>,
    /// Variable-font `GRAD` axis (`Icon.grade`).
    pub grade: Option<f32>,
    /// Variable-font `opsz` axis (`Icon.opticalSize`).
    pub optical_size: Option<f32>,
    /// Optional literal glyph that bypasses the registry lookup.
    pub glyph_override: Option<String>,
    /// Optional explicit font face; the registry font wins when configured.
    pub font: Option<Handle<Font>>,
}

impl UiIcon {
    /// Creates an icon primitive with a 24 px size and white color.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            size_px: 24.0,
            color: Color::WHITE,
            opacity: 1.0,
            fill: None,
            weight: None,
            grade: None,
            optical_size: None,
            glyph_override: None,
            font: None,
        }
    }

    /// Sets the glyph size in logical pixels.
    #[must_use]
    pub const fn size(mut self, size_px: f32) -> Self {
        self.size_px = non_negative(size_px);
        self
    }

    /// Sets the glyph fill color.
    #[must_use]
    pub const fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Sets the opacity multiplier (`IconThemeData.opacity`, clamped into `0.0..=1.0`).
    #[must_use]
    pub const fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = UiStyle::sanitize_opacity(opacity);
        self
    }

    /// Sets the variable-font `FILL` axis (`Icon.fill`, typically `0.0..=1.0`).
    #[must_use]
    pub fn fill(mut self, fill: f32) -> Self {
        self.fill = finite(fill);
        self
    }

    /// Sets the variable-font `wght` axis (`Icon.weight`, typically `1..=1000`).
    #[must_use]
    pub fn weight(mut self, weight: f32) -> Self {
        self.weight = finite(weight);
        self
    }

    /// Sets the variable-font `GRAD` axis (`Icon.grade`).
    #[must_use]
    pub fn grade(mut self, grade: f32) -> Self {
        self.grade = finite(grade);
        self
    }

    /// Sets the variable-font `opsz` axis (`Icon.opticalSize`).
    #[must_use]
    pub fn optical_size(mut self, optical_size: f32) -> Self {
        self.optical_size = finite(optical_size);
        self
    }

    /// Uses a literal glyph instead of the registry lookup.
    #[must_use]
    pub fn glyph(mut self, glyph: impl Into<String>) -> Self {
        self.glyph_override = Some(glyph.into());
        self
    }

    /// Sets an explicit font face for this icon.
    #[must_use]
    pub fn font(mut self, font: Handle<Font>) -> Self {
        self.font = Some(font);
        self
    }
}

impl IntoUiElement for UiIcon {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            name,
            size_px,
            color,
            opacity,
            fill,
            weight,
            grade,
            optical_size,
            glyph_override,
            font,
        } = self;

        let glyph = glyph_override
            .clone()
            .unwrap_or_else(|| FALLBACK_GLYPH.to_owned());
        let mut variation_builder = FontVariations::builder();
        if let Some(fill) = fill {
            variation_builder = variation_builder.set(FontVariationTag::new(b"FILL"), fill);
        }
        if let Some(weight) = weight {
            variation_builder = variation_builder.set(FontVariationTag::WEIGHT, weight);
        }
        if let Some(grade) = grade {
            variation_builder = variation_builder.set(FontVariationTag::new(b"GRAD"), grade);
        }
        if let Some(optical_size) = optical_size {
            variation_builder = variation_builder.set(FontVariationTag::OPTICAL_SIZE, optical_size);
        }
        let mut entity = commands.spawn((
            Text::new(glyph),
            TextFont {
                font: font.map_or_default(FontSource::from),
                font_size: FontSize::Px(size_px),
                font_variations: variation_builder.build(),
                ..TextFont::default()
            },
            TextColor(dim_color(color, UiStyle::sanitize_opacity(opacity))),
            UiIconMarker { name },
            Node {
                width: Val::Px(size_px),
                height: Val::Px(size_px),
                ..Node::default()
            },
            Pickable::IGNORE,
        ));
        if let Some(parent_entity) = parent {
            entity.insert(ChildOf(parent_entity));
        }
        if let Some(custom) = glyph_override {
            entity.insert(UiIconGlyphOverride(custom));
        }
        entity.id()
    }
}

/// Logs an unknown icon name once per name (see [`sync_ui_icons_system`]).
fn warn_unknown_icon_once(name: &str) {
    bevy::log::warn!(
        "bevy_ui_foundation: unknown UiIcon name {name:?}; rendering the fallback glyph \
         (register it with UiIconRegistry::register_glyph or set a glyph override)"
    );
}

/// Hard bound for the warned-unknown-name set in
/// [`sync_ui_icons_system`].
///
/// Past this many distinct unknown names the set is cleared wholesale
/// (same deterministic policy as the date formatter cache) so a stream
/// of unique bogus names cannot grow it without limit; names may then
/// warn once more.
const WARNED_UNKNOWN_CAPACITY: usize = 256;

/// Applies one icon's resolution to its text/font components;
/// extracted so the registry-changed full pass and the changed-only
/// pass in [`sync_ui_icons_system`] share one implementation.
#[allow(
    clippy::too_many_arguments,
    reason = "one call site pair over the icon query tuple; a bundle struct would only obscure the query fields"
)]
fn apply_icon(
    marker_name: &str,
    text: &mut Text,
    text_font: &mut TextFont,
    glyph_override: Option<&UiIconGlyphOverride>,
    registry: &UiIconRegistry,
    font_source: Option<&FontSource>,
    warned_unknown: &mut HashSet<String>,
) {
    if let Some(custom) = glyph_override {
        if text.0 != custom.0 {
            text.0.clone_from(&custom.0);
        }
    } else if let Some(glyph) = registry.glyphs.get(marker_name) {
        if text.0 != *glyph {
            (*glyph).clone_into(&mut text.0);
        }
    } else {
        if !warned_unknown.contains(marker_name) {
            if warned_unknown.len() > WARNED_UNKNOWN_CAPACITY {
                warned_unknown.clear();
            }
            warned_unknown.insert(marker_name.to_owned());
            warn_unknown_icon_once(marker_name);
        }
        if text.0 != FALLBACK_GLYPH {
            FALLBACK_GLYPH.clone_into(&mut text.0);
        }
    }
    if let Some(source) = font_source
        && text_font.font != *source
    {
        text_font.font.clone_from(source);
    }
}

/// Synchronizes icon text nodes with the glyphs and font registered in
/// [`UiIconRegistry`].
///
/// Per-entity [`UiIconGlyphOverride`] values win over the registry lookup.
///
/// A name with neither an override nor a registry glyph renders
/// [`FALLBACK_GLYPH`] (as it did silently before) and is reported once per
/// unknown name for the lifetime of this system instance (the warned set
/// clears wholesale past 256 names; see `WARNED_UNKNOWN_CAPACITY`).
///
/// Gating: the system is idle unless something it depends on changed.
///
/// A [`UiIconRegistry`] mutation (glyph registered/replaced after spawn,
/// font changed) refreshes *all* icons; otherwise only icons whose
/// [`UiIconMarker`]/[`UiIconGlyphOverride`] was added or changed are
/// re-resolved.
///
/// External edits to an icon's rendered [`Text`] alone no longer get
/// overwritten while idle — edit the marker/override (or the registry)
/// to force a re-resolve.
#[allow(
    clippy::implicit_hasher,
    reason = "the warned-name set is concrete per-system Local state, not a caller-facing hasher-generic API"
)]
pub fn sync_ui_icons_system(
    registry: Res<UiIconRegistry>,
    mut warned_unknown: Local<HashSet<String>>,
    mut icons: Query<(
        Entity,
        &UiIconMarker,
        &mut Text,
        &mut TextFont,
        Option<&UiIconGlyphOverride>,
    )>,
    changed_icons: Query<
        Entity,
        Or<(
            Changed<UiIconMarker>,
            Added<UiIconMarker>,
            Changed<UiIconGlyphOverride>,
            Added<UiIconGlyphOverride>,
        )>,
    >,
) {
    let registry_changed = registry.is_changed();
    if !registry_changed && changed_icons.is_empty() {
        return;
    }
    let font_source = registry.font().map(FontSource::from);
    if registry_changed {
        for (_, marker, mut text, mut text_font, glyph_override) in &mut icons {
            apply_icon(
                &marker.name,
                &mut text,
                &mut text_font,
                glyph_override,
                &registry,
                font_source.as_ref(),
                &mut warned_unknown,
            );
        }
    } else {
        for entity in &changed_icons {
            if let Ok((_, marker, mut text, mut text_font, glyph_override)) = icons.get_mut(entity)
            {
                apply_icon(
                    &marker.name,
                    &mut text,
                    &mut text_font,
                    glyph_override,
                    &registry,
                    font_source.as_ref(),
                    &mut warned_unknown,
                );
            }
        }
    }
}

/// How an image is scaled into its node, mirroring the subset of Flutter's
/// `BoxFit` that Bevy UI can express natively.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum UiImageFit {
    /// Preserve the aspect ratio and fit inside the node (`BoxFit.contain`,
    /// Bevy's [`NodeImageMode::Auto`]).
    #[default]
    Contain,
    /// Stretch to the node bounds, ignoring the aspect ratio (`BoxFit.fill`).
    /// Layout still follows the image size like [`UiImageFit::Contain`]:
    /// see [`UiImage::fill`].
    Fill,
}

/// Image primitive wrapping [`ImageNode`] with a reusable [`UiStyle`].
#[derive(Debug, Clone)]
pub struct UiImage {
    /// Texture handle rendered by the node.
    pub image: Handle<Image>,
    /// How the texture is scaled into the node (`Image.fit`).
    pub fit: UiImageFit,
    /// Multiplied tint applied to every texel (`Image.color`).
    pub tint: Color,
    /// Opacity multiplier applied through the tint alpha (`Image.opacity`).
    pub opacity: f32,
    /// Mirrors the texture along its x-axis.
    pub flip_x: bool,
    /// Mirrors the texture along its y-axis.
    pub flip_y: bool,
    /// Layout and visual style applied to the underlying [`Node`].
    pub style: UiStyle,
}

impl UiImage {
    /// Creates a contain-fitted, fully opaque image primitive for `image`.
    #[must_use]
    pub fn new(image: Handle<Image>) -> Self {
        Self {
            image,
            fit: UiImageFit::Contain,
            tint: Color::WHITE,
            opacity: 1.0,
            flip_x: false,
            flip_y: false,
            style: UiStyle::default(),
        }
    }

    /// Sets the fit mode (`Image.fit`).
    #[must_use]
    pub const fn fit(mut self, fit: UiImageFit) -> Self {
        self.fit = fit;
        self
    }

    /// Stretches the texture to the node bounds (`BoxFit.fill`).
    ///
    /// Sizing follows Flutter's `Image`: with no explicit size the
    /// node takes the image's natural size, with only a width or only
    /// a height the other dimension follows the aspect ratio, and
    /// with both dimensions set the texture distorts into exactly
    /// that box.
    ///
    /// The natural-size measure comes from
    /// [`sync_fill_image_content_size_system`] (registered by
    /// [`UiFoundationPlugin`](crate::UiFoundationPlugin)); without
    /// it a missing dimension collapses to zero, because Bevy
    /// measures only [`NodeImageMode::Auto`].
    #[must_use]
    pub const fn fill(mut self) -> Self {
        self.fit = UiImageFit::Fill;
        self
    }

    /// Multiplies the texture by `tint` (`Image.color` with a mode blend).
    #[must_use]
    pub const fn tint(mut self, tint: Color) -> Self {
        self.tint = tint;
        self
    }

    /// Sets the image opacity multiplier (`Image.opacity`, clamped into `0.0..=1.0`).
    #[must_use]
    #[allow(
        clippy::same_name_method,
        reason = "inherent setter writes the image opacity field; Styled::opacity writes node style opacity instead"
    )]
    pub const fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = UiStyle::sanitize_opacity(opacity);
        self
    }

    /// Mirrors the texture along its x-axis.
    #[must_use]
    pub const fn flip_x(mut self, flip: bool) -> Self {
        self.flip_x = flip;
        self
    }

    /// Mirrors the texture along its y-axis.
    #[must_use]
    pub const fn flip_y(mut self, flip: bool) -> Self {
        self.flip_y = flip;
        self
    }
}

/// Marks a filling image and caches its last installed intrinsic
/// texture size.
///
/// Applies to a [`UiImage`] or the placeholder of a
/// [`FadeInImage`](crate::FadeInImage); the measure is installed by
/// [`sync_fill_image_content_size_system`].
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct UiImageFillMarker {
    /// Texture size behind the installed measure; zero while none is
    /// installed (the image asset has not loaded yet).
    pub(crate) texture_size: UVec2,
    /// Render-target scale factor behind the installed measure, kept
    /// as bits so the change check stays exact.
    pub(crate) scale_factor_bits: u32,
}

impl Styled for UiImage {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl IntoUiElement for UiImage {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            image,
            fit,
            tint,
            opacity,
            flip_x,
            flip_y,
            style,
        } = self;
        let entity = style.spawn_node_entity(commands, parent);
        let mut image_node = ImageNode::new(image);
        image_node.color = dim_color(tint, opacity);
        image_node.flip_x = flip_x;
        image_node.flip_y = flip_y;
        if fit == UiImageFit::Fill {
            image_node.image_mode = NodeImageMode::Stretch;
        }
        commands.entity(entity).insert(image_node);
        if fit == UiImageFit::Fill {
            commands.entity(entity).insert(UiImageFillMarker::default());
        }
        attach_local_opacity(commands, entity, &style);
        entity
    }
}

/// Installs the intrinsic image measure on fill-fitted [`UiImage`]
/// nodes (those carrying [`UiImageFillMarker`]).
///
/// Bevy measures a texture only for [`NodeImageMode::Auto`] and
/// clears the measure for every other mode, so a
/// [`NodeImageMode::Stretch`] node without an explicit size would
/// collapse to 0x0 even though Stretch is the paint `BoxFit.fill`
/// needs.
///
/// This system mirrors Bevy's `update_image_content_size_system`
/// for marked nodes: the loaded texture size (scaled by the render
/// target) becomes an [`ImageMeasure`], which keeps the aspect ratio
/// when only one dimension is set and yields the natural size when
/// neither is.
///
/// An asset that has not loaded yet installs no measure, and a
/// swapped handle replaces it. The measure is written only when
/// the size or scale factor changed or Bevy cleared it.
///
/// Register after `update_image_content_size_system` in
/// `UiSystems::Content` so the clear Bevy performs for non-`Auto`
/// modes on an image change cannot win the frame over the measure
/// installed here; [`UiFoundationPlugin`](crate::UiFoundationPlugin)
/// does so.
pub fn sync_fill_image_content_size_system(
    textures: Option<Res<Assets<Image>>>,
    mut query: Query<(
        &ImageNode,
        &mut ContentSize,
        &mut UiImageFillMarker,
        &ComputedUiRenderTargetInfo,
    )>,
) {
    for (image, mut content_size, mut marker, target) in &mut query {
        let texture_size = textures
            .as_deref()
            .and_then(|assets| assets.get(&image.image))
            .map(Image::size);
        match texture_size {
            Some(size) => {
                let scale_factor = target.scale_factor();
                // A change that is not our own is Bevy clearing the
                // measure, which it does on every `ImageNode` change.
                if content_size.is_changed()
                    || size != marker.texture_size
                    || scale_factor.to_bits() != marker.scale_factor_bits
                {
                    content_size.set(NodeMeasure::Image(ImageMeasure {
                        size: size.as_vec2() * scale_factor,
                        visual_box: image.visual_box,
                    }));
                    marker.texture_size = size;
                    marker.scale_factor_bits = scale_factor.to_bits();
                }
            }
            None => {
                if marker.texture_size != UVec2::ZERO {
                    content_size.clear();
                    marker.texture_size = UVec2::ZERO;
                    marker.scale_factor_bits = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FALLBACK_GLYPH, UiIcon, UiIconMarker, UiIconRegistry, sync_ui_icons_system};
    use crate::core::IntoUiElement as _;
    use bevy::MinimalPlugins;
    use bevy::app::{App, Update};
    use bevy::ecs::entity::Entity;
    use bevy::ecs::world::World;
    use bevy::text::LineHeight;
    use bevy::ui::widget::Text;

    fn text_of(app: &App, entity: Entity) -> String {
        app.world()
            .get::<Text>(entity)
            .map_or_else(String::new, |text| text.0.clone())
    }

    #[test]
    fn unknown_icons_keep_fallback_glyph_and_known_and_override_win() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<UiIconRegistry>();
        app.world_mut()
            .resource_mut::<UiIconRegistry>()
            .register_glyph("known", "K");
        app.add_systems(Update, sync_ui_icons_system);

        let (unknown, known, overridden) = {
            let mut commands = app.world_mut().commands();
            let unknown = UiIcon::new("definitely-not-registered").spawn_into(&mut commands, None);
            let known = UiIcon::new("known").spawn_into(&mut commands, None);
            let overridden = UiIcon::new("definitely-not-registered")
                .glyph("O")
                .spawn_into(&mut commands, None);
            app.world_mut().flush();
            (unknown, known, overridden)
        };

        // Two syncs: the unknown name warns only on the first, and the
        // fallback glyph (the spawn-time first frame) is kept throughout.
        app.update();
        app.update();
        assert_eq!(text_of(&app, unknown), FALLBACK_GLYPH);
        assert_eq!(text_of(&app, known), "K");
        assert_eq!(text_of(&app, overridden), "O");
    }

    #[test]
    fn glyph_registered_after_spawn_resolves_on_later_frame() {
        // The registry is mutated *after* the icon spawned and already
        // rendered the fallback glyph; the registry-changed gate (not a
        // marker change) must still refresh it.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<UiIconRegistry>();
        app.add_systems(Update, sync_ui_icons_system);

        let icon = {
            let mut commands = app.world_mut().commands();
            let icon = UiIcon::new("late").spawn_into(&mut commands, None);
            app.world_mut().flush();
            icon
        };

        app.update();
        assert_eq!(text_of(&app, icon), FALLBACK_GLYPH);

        app.world_mut()
            .resource_mut::<UiIconRegistry>()
            .register_glyph("late", "L");
        app.update();
        assert_eq!(text_of(&app, icon), "L");

        // And the gate stays quiet afterwards: replacing the glyph in
        // the registry re-resolves again, without any marker change.
        app.world_mut()
            .resource_mut::<UiIconRegistry>()
            .register_glyph("late", "Z");
        app.update();
        assert_eq!(text_of(&app, icon), "Z");
    }

    #[test]
    fn icons_get_a_line_as_high_as_the_glyph() {
        let mut world = World::new();
        let marker = || UiIconMarker {
            name: "home".to_owned(),
        };
        // The marker can come before the text, after it, or later.
        let before = world.spawn((marker(), Text::new("a"))).id();
        let after = world.spawn((Text::new("a"), marker())).id();
        let later = world.spawn(Text::new("a")).id();
        world.entity_mut(later).insert(marker());
        for icon in [before, after, later] {
            assert_eq!(
                world.get::<LineHeight>(icon),
                Some(&LineHeight::RelativeToFont(1.0))
            );
        }
        let own = world
            .spawn((Text::new("a"), LineHeight::Px(30.0), marker()))
            .id();
        assert_eq!(world.get::<LineHeight>(own), Some(&LineHeight::Px(30.0)));
    }
}

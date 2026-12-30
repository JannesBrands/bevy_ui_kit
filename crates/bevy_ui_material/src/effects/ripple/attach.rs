//! Attaching ripple materials to freshly spawned surfaces.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::material::Md3RippleMaterial;
use super::state::{
    Md3RippleBackdropRect, Md3RipplePaintTarget, Md3RippleSparkleSeed, Md3RippleSplashAlpha,
    Md3RippleState, Md3SplashFactory, PRESSED_STATE_ALPHA, SPARKLE_CONSTANT_SEED,
    physical_corner_radii, ripple_scale_factor,
};
use super::systems::splash_press_point_physical;
use crate::core::interaction::Md3InteractionState;
use crate::effects::state_layer::{Md3ResolvedStateTint, Md3StateLayerFade};
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{
    Md3SchemeCache, Md3Theme, ThemeContext, nearest_theme_context, resolve_scheme,
};
use crate::foundations::theme_scope::ScopedThemeQueries;
use bevy::asset::Assets;
use bevy::color::{Alpha as _, Color, LinearRgba};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::Vec4;
use bevy::ui::{BackgroundColor, BorderColor, ComputedNode, UiGlobalTransform};
use bevy::ui_render::prelude::MaterialNode;
use bevy_ui_foundation::display::{UiOpacity, effective_opacity_of};
use bevy_ui_foundation::numeric::{finite_or, fraction_or};

/// Clamps a stored splash snapshot for the shader uniform (public fields
/// can be written directly, bypassing the builders).
pub(crate) const fn sanitized_splash_alpha(alpha: f32) -> f32 {
    fraction_or(alpha, PRESSED_STATE_ALPHA)
}

/// Falls back to Flutter's constant test seed for stored non-finite seeds.
pub(crate) const fn sanitized_sparkle_seed(seed: f32) -> f32 {
    finite_or(seed, SPARKLE_CONSTANT_SEED)
}

/// Colour behind the ripple material of `entity`: the first opaque background
/// of the entity or its ancestors, else `surface`.
pub(crate) fn backdrop_of(
    entity: Entity,
    parents: &Query<&ChildOf>,
    background: impl Fn(Entity) -> Option<Color>,
    surface: Color,
) -> LinearRgba {
    std::iter::successors(Some(entity), |&cursor| {
        parents.get(cursor).ok().map(ChildOf::parent)
    })
    .filter_map(background)
    .find(|color| color.alpha() >= 1.0)
    .unwrap_or(surface)
    .to_linear()
}

/// Shader uniforms for a [`Md3RippleBackdropRect`] sibling surface:
/// its rect in the paint node's physical pixel space, its corner
/// radii, and its (linearised) background colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RippleBackdropRectUniforms {
    /// `(min_x, min_y, max_x, max_y)` from the paint node's top-left,
    /// in physical pixels (the shader's `size` space).
    pub rect: Vec4,
    /// Per-corner radii `(tl, tr, br, bl)` in physical pixels.
    pub radii: Vec4,
    /// Source background colour, linearised.
    pub color: LinearRgba,
}

/// Computes the backdrop-rect uniforms for `source` behind `paint`
/// from their laid-out transforms, or `None` when either node has no
/// usable layout yet (headless hosts, pre-layout spawn frames).
///
/// Rects are worked out in logical pixels (both nodes' global
/// centres and sizes, following the ripple-origin sync convention)
/// and scaled into the paint node's physical pixel space with the
/// same sanitised factor the shader's `scale_factor` uniform uses.
pub(crate) fn backdrop_rect_uniforms(
    paint_global: &UiGlobalTransform,
    paint_node: &ComputedNode,
    source_global: &UiGlobalTransform,
    source_node: &ComputedNode,
    source_color: Color,
) -> Option<RippleBackdropRectUniforms> {
    let logical_min = |global: &UiGlobalTransform, node: &ComputedNode| {
        let inverse = node.inverse_scale_factor;
        let inverse = if inverse.is_finite() && inverse > 0.0 {
            inverse
        } else {
            1.0
        };
        let size = node.size() * inverse;
        let centre = global.to_scale_angle_translation().2 * inverse;
        (centre - size * 0.5, size)
    };
    let (paint_min, _) = logical_min(paint_global, paint_node);
    let (source_min, source_size) = logical_min(source_global, source_node);
    if source_size.x <= 0.0 || source_size.y <= 0.0 {
        return None;
    }
    let scale = ripple_scale_factor(paint_node.inverse_scale_factor);
    let min = (source_min - paint_min) * scale;
    let max = min + source_size * scale;
    let source_inverse = source_node.inverse_scale_factor;
    let source_inverse = if source_inverse.is_finite() && source_inverse > 0.0 {
        source_inverse
    } else {
        1.0
    };
    let radii = source_node.border_radius;
    let corner = |corner: bevy::math::Vec2| corner.x * source_inverse * scale;
    Some(RippleBackdropRectUniforms {
        rect: Vec4::new(min.x, min.y, max.x, max.y),
        radii: Vec4::new(
            corner(radii.top_left),
            corner(radii.top_right),
            corner(radii.bottom_right),
            corner(radii.bottom_left),
        ),
        color: source_color.to_linear(),
    })
}

/// Resolves the backdrop-rect uniforms for `paint_entity` from its
/// [`Md3RippleBackdropRect`] component, if any.
pub(crate) fn resolve_backdrop_rect(
    component: Option<Md3RippleBackdropRect>,
    paint_entity: Entity,
    rects: &Query<(&UiGlobalTransform, &ComputedNode)>,
    source_color: impl Fn(Entity) -> Option<Color>,
) -> Option<(Entity, Color, RippleBackdropRectUniforms)> {
    let source = component?.source;
    let color = source_color(source)?;
    let (paint_global, paint_node) = rects.get(paint_entity).ok()?;
    let (source_global, source_node) = rects.get(source).ok()?;
    let uniforms =
        backdrop_rect_uniforms(paint_global, paint_node, source_global, source_node, color)?;
    Some((source, color, uniforms))
}

/// Per-side border colours of `border`, linearised and scaled by the
/// ancestor opacity factor, for the shader uniforms that make ring pixels
/// blend over the node's own border (painted under the material) instead
/// of over the surface behind the widget.
pub(crate) fn border_side_uniforms(
    border: Option<&BorderColor>,
    opacity_factor: f32,
) -> (LinearRgba, LinearRgba, LinearRgba, LinearRgba) {
    let side = |color: Color| {
        let mut linear = color.to_linear();
        linear.alpha *= opacity_factor;
        linear
    };
    let none = (
        LinearRgba::NONE,
        LinearRgba::NONE,
        LinearRgba::NONE,
        LinearRgba::NONE,
    );
    border.map_or(none, |border| {
        (
            side(border.left),
            side(border.top),
            side(border.right),
            side(border.bottom),
        )
    })
}

/// Attaches a [`MaterialNode<Md3RippleMaterial>`] to every new interactive surface.
///
/// A no-op without `Assets<Md3RippleMaterial>` storage, which keeps headless
/// tests safe. The base colour is resolved through the nearest
/// [`ThemeContext`]. The splash factory resolves component >
/// effective theme (scope > transitional > global) >
/// [`Md3SplashFactory::DEFAULT`] (WP-28-1/MAT-09). Owners carrying
/// a [`Md3RipplePaintTarget`] attach the node to the target instead.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive attach-and-feed pass over every new ripple surface, mirroring the update system"
)]
pub fn attach_md3_ripple_materials_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    contexts: Query<&ThemeContext>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    opacities: Query<&UiOpacity>,
    mut materials: Option<ResMut<'_, Assets<Md3RippleMaterial>>>,
    ripples: Query<(
        Entity,
        &Md3RippleState,
        Option<&Md3SplashFactory>,
        Option<&Md3RipplePaintTarget>,
        Option<&Md3RippleSplashAlpha>,
        Option<&Md3RippleSparkleSeed>,
        Option<&Md3StateLayerFade>,
        Option<&Md3InteractionState>,
    )>,
    material_nodes: Query<&MaterialNode<Md3RippleMaterial>>,
    computed_nodes: Query<&ComputedNode>,
    backgrounds: Query<&BackgroundColor>,
    borders: Query<&BorderColor>,
    rects: Query<(&UiGlobalTransform, &ComputedNode)>,
    backdrop_rects: Query<&Md3RippleBackdropRect>,
) {
    let Some(theme) = theme.as_deref() else {
        return;
    };
    let Some(materials) = materials.as_mut() else {
        return;
    };
    // The scheme is resolved lazily per effective theme (and through
    // the shared cache, so it is generated at most once per theme
    // change instead of once per frame/exentity). The one-entry
    // memo keeps the common single-theme case allocation-free while
    // scoped/transitional entities resolve their own theme
    // (WP-26-11/MAT-02).
    let mut scheme_cell: Option<(Md3Theme, crate::foundations::color::Md3ColorScheme)> = None;
    for (entity, ripple, factory, paint_target, splash_alpha, sparkle_seed, fade, interaction) in
        &ripples
    {
        // With a paint target the material node lives on the target, so
        // the owning entity never gains one: skip owners whose target
        // already carries the material instead of re-adding it per frame.
        let paint_entity = paint_target.map_or(entity, |target| target.0);
        if material_nodes.get(paint_entity).is_ok() {
            continue;
        }
        let effective_theme = scoped_theme
            .effective(entity, Some(theme))
            .unwrap_or_else(|| theme.clone());
        let theme_factory = effective_theme.effective_splash_factory();
        let scheme = match &scheme_cell {
            Some((cached_theme, cached_scheme)) if *cached_theme == effective_theme => {
                *cached_scheme
            }
            _ => {
                let scheme = resolve_scheme(&effective_theme, scheme_cache.as_deref_mut());
                scheme_cell = Some((effective_theme, scheme));
                scheme
            }
        };
        let factory = factory.copied().unwrap_or(theme_factory);
        let context = nearest_theme_context(entity, &contexts, &scoped_theme.parents);
        // `MaterialNode` alpha contract (foundation `effective_opacity_of`):
        // the initial uniforms are already scaled by the paint target's
        // ancestor opacity factor, and the per-frame update recomputes the
        // same scaling from the undimmed token/state values every frame.
        let opacity_factor = effective_opacity_of(paint_entity, &scoped_theme.parents, &opacities);
        let mut base_color = context.resolve(scheme, ripple.base_token).to_linear();
        base_color.alpha = ripple.base_alpha * opacity_factor;
        // Seed colour: a fade carrying per-state tints/tokens resolves
        // the tint of the state the entity spawns in (the update system
        // below re-resolves it every frame through the same helper).
        let resolved_tint = fade.and_then(|fade| {
            interaction.map(|state| fade.resolve_state_tint(state, ripple.state_layer_token))
        });
        let state_layer_color = match resolved_tint {
            Some(Md3ResolvedStateTint::Color(color)) => color.to_linear(),
            Some(Md3ResolvedStateTint::Token(token)) => context.resolve(scheme, token).to_linear(),
            None => context
                .resolve(scheme, ripple.state_layer_token)
                .to_linear(),
        };
        // HiDPI (Flutter `ink_ripple.dart:43-53,155-158` measures in
        // logical px): the shader box is physical px, so the logical
        // corner radii are scaled up by `1 / inverse_scale_factor` of the
        // paint entity and the same factor feeds the overshoot uniform.
        // A paint entity without a computed node yet (pre-layout spawn)
        // falls back to scale 1.0.
        let inverse_scale_factor = computed_nodes
            .get(paint_entity)
            .map_or(1.0, |computed| computed.inverse_scale_factor);
        let (border_left, border_top, border_right, border_bottom) =
            border_side_uniforms(borders.get(paint_entity).ok(), opacity_factor);
        let backdrop_rect = resolve_backdrop_rect(
            backdrop_rects.get(paint_entity).ok().copied(),
            paint_entity,
            &rects,
            |source| backgrounds.get(source).ok().map(|background| background.0),
        );
        let physical_size = computed_nodes
            .get(paint_entity)
            .map_or(bevy::math::Vec2::ZERO, ComputedNode::size);
        let (splash_origin_px, splash_centre_px) = splash_press_point_physical(
            ripple.press_point.as_ref(),
            ripple.splash_origin(factory),
            physical_size,
            ripple_scale_factor(inverse_scale_factor),
        );
        let material = Md3RippleMaterial {
            base_color,
            state_layer_color,
            state_alpha: ripple.state_alpha * opacity_factor,
            ripple_origin: ripple.splash_origin(factory),
            ripple_progress: ripple.ripple_progress,
            ripple_alpha_progress: ripple.alpha_progress(factory),
            sparkle_alpha_progress: ripple.sparkle_noise_alpha() * opacity_factor,
            splash_mode: factory.shader_mode(),
            splash_alpha: splash_alpha
                .map_or(PRESSED_STATE_ALPHA, |alpha| sanitized_splash_alpha(alpha.0))
                * opacity_factor,
            sparkle_seed: sparkle_seed
                .map_or(SPARKLE_CONSTANT_SEED, |seed| sanitized_sparkle_seed(seed.0)),
            scale_factor: ripple_scale_factor(inverse_scale_factor),
            corner_radii_px: physical_corner_radii(ripple.corner_radii_px, inverse_scale_factor),
            backdrop_color: backdrop_of(
                paint_entity,
                &scoped_theme.parents,
                |cursor| backgrounds.get(cursor).ok().map(|background| background.0),
                context.resolve(scheme, SemanticToken::Surface),
            ),
            border_color_left: border_left,
            border_color_top: border_top,
            border_color_right: border_right,
            border_color_bottom: border_bottom,
            // Initial frame only: the update system re-resolves the
            // pressed splash colour every frame.
            splash_color: state_layer_color,
            splash_origin_px,
            splash_centre_px,
            backdrop_rect: backdrop_rect.map_or(Vec4::ZERO, |u| u.2.rect),
            backdrop_rect_radii: backdrop_rect.map_or(Vec4::ZERO, |u| u.2.radii),
            backdrop_rect_color: backdrop_rect.map_or(LinearRgba::NONE, |u| u.2.color),
        };
        commands
            .entity(paint_entity)
            .insert(MaterialNode(materials.add(material)));
    }
}

//! Attaching ripple materials to freshly spawned surfaces.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::material::Md3RippleMaterial;
use super::state::{
    Md3RipplePaintTarget, Md3RippleSparkleSeed, Md3RippleSplashAlpha, Md3RippleState,
    Md3SplashFactory, PRESSED_STATE_ALPHA, SPARKLE_CONSTANT_SEED, physical_corner_radii,
    ripple_scale_factor,
};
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
use bevy::ui::{BackgroundColor, BorderColor, ComputedNode};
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
        };
        commands
            .entity(paint_entity)
            .insert(MaterialNode(materials.add(material)));
    }
}

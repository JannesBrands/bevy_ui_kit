//! Ripple observers and per-frame material/state systems.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::elevation::{HOVER_ELEVATION_TRANSITION_SECS, Md3ElevationTransition};
use super::material::Md3RippleMaterial;
use super::state::{
    DRAGGED_STATE_ALPHA, FOCUS_STATE_ALPHA, HOVER_STATE_ALPHA, Md3RipplePaintTarget,
    Md3RipplePhase, Md3RippleSparkleSeed, Md3RippleSplashAlpha, Md3RippleState, Md3SplashFactory,
    PRESSED_STATE_ALPHA, SPARKLE_CONSTANT_SEED, physical_corner_radii, ripple_scale_factor,
    sparkle_seed_for,
};
use crate::components::actions::buttons::Md3ActionPaintedSurface;
use crate::core::a11y::Md3TouchThresholds;
use crate::core::interaction::{Md3InteractionState, Md3LongPress, Md3TouchGestureState};
use crate::core::states::Md3Disabled;
use crate::effects::highlights::{
    Md3MaxSplashes, Md3SplashChild, Md3StackedHighlights, splash_child_state,
};
use crate::effects::state_layer::{
    Md3ActionPaletteTransition, Md3BaseElevation, Md3ResolvedStateTint, Md3StateLayerFade,
    PRESSED_STATE_FADE_SECS,
};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::motion::reduced_secs;
use crate::foundations::state_layer::{StateLayerAlphas, StateLayerTokens};
use crate::foundations::theme::{
    Md3SchemeCache, Md3Theme, ThemeContext, nearest_theme_context, resolve_scheme,
};
use crate::foundations::theme_scope::{
    ScopedThemeQueries, ThemeScope, effective_theme_for_entity_opt,
};
use crate::foundations::theme_transition::Md3TransitionalTheme;
use bevy::asset::Assets;
use bevy::color::{Alpha as _, Color, LinearRgba};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::lifecycle::{Add, Remove};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Has, Without};
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::platform::collections::HashSet;
use bevy::text::TextColor;
use bevy::time::Time;
use bevy::ui::{
    BackgroundColor, BorderColor, BoxShadow, ComputedNode, Node, PositionType, Pressed,
    UiGlobalTransform, Val,
};
use bevy::ui_render::prelude::MaterialNode;
use bevy_ui_foundation::display::{UiOpacity, effective_opacity_of};
use bevy_ui_foundation::numeric::{finite_or, fraction_or};

/// Returns the resting state-layer alpha for an interaction state.
///
/// Pressed and dragged flags are cleared before resolving: this runs when
/// the `Pressed` marker has just been removed, so only hover and focus
/// decide how much state layer remains. Priority and dispatch delegate to
/// the single source in [`StateLayerTokens::resolve`] (hovered beats
/// focused, `elevated_button.dart:548-560`); `hover_alpha` and
/// `focus_alpha` are the surface's own targets
/// ([`Md3StateLayerFade::hover_alpha`] / [`Md3StateLayerFade::focus_alpha`]):
/// `0.08`/`0.10` for M3 button/FAB state layers, `0.04`/`0.12` for plain
/// `InkWell` surfaces (Flutter's `ThemeData.hoverColor`/`focusColor`
/// fallbacks).
const fn resting_alpha(
    interaction: Option<&Md3InteractionState>,
    hover_alpha: f32,
    focus_alpha: f32,
) -> f32 {
    match interaction {
        Some(state) => StateLayerTokens::resolve(
            &Md3InteractionState {
                disabled: state.disabled,
                hovered: state.hovered,
                focused: state.focused,
                pressed: false,
                dragged: false,
                selected: state.selected,
                error: state.error,
                scrolled_under: state.scrolled_under,
            },
            StateLayerAlphas {
                dragged: 0.0,
                pressed: 0.0,
                hovered: hover_alpha,
                focused: focus_alpha,
            },
        ),
        None => 0.0,
    }
}

/// Clamps a stored splash snapshot for the shader uniform (public fields
/// can be written directly, bypassing the builders).
const fn sanitized_splash_alpha(alpha: f32) -> f32 {
    fraction_or(alpha, PRESSED_STATE_ALPHA)
}

/// Resolves the splash factory for one surface (WP-28-1/MAT-09,
/// Flutter `widget.splashFactory ?? Theme.splashFactory`,
/// `ink_well.dart:598,1115`): the entity's own
/// [`Md3SplashFactory`] component wins, then the *effective*
/// theme's [`Md3Theme::splash_factory`] field (the caller resolves
/// scope > transitional > global first), then the platform
/// [`Md3SplashFactory::DEFAULT`].
const fn resolve_splash_factory(
    entity_factory: Option<Md3SplashFactory>,
    effective_theme: Option<&Md3Theme>,
) -> Md3SplashFactory {
    match entity_factory {
        Some(factory) => factory,
        None => match effective_theme {
            Some(theme) => theme.effective_splash_factory(),
            None => Md3SplashFactory::DEFAULT,
        },
    }
}

/// Falls back to Flutter's constant test seed for stored non-finite seeds.
const fn sanitized_sparkle_seed(seed: f32) -> f32 {
    finite_or(seed, SPARKLE_CONSTANT_SEED)
}

/// Advances one [`Md3TouchGestureState`] latch and reports a fresh
/// long-press crossing.
///
/// This is the emission condition the ripple runtime has always used: while
/// pressed and enabled, the gesture accumulates `Time` deltas only (so
/// long-press timing is deterministic), a hold that leaves the tap slop is a
/// drag and never becomes a long press (Flutter cancels the long-press
/// recognizer once the contact moves past `kTouchSlop`), and the event is
/// one-shot per press via the previous `long_press` flag. Extracted so
/// non-rippled surfaces (text fields) share the exact latch instead of
/// re-deriving it; returns `true` only on the frame the threshold is crossed
/// while still stationary, so callers trigger [`Md3LongPress`] themselves.
pub(crate) fn advance_md3_touch_long_press(
    gesture: &mut Md3TouchGestureState,
    is_pressed: bool,
    is_disabled: bool,
    delta_secs: f32,
    long_press_secs: f32,
) -> bool {
    if is_pressed && !is_disabled {
        let position = gesture.position;
        if gesture.active {
            // `update` advances the tap slop and also latches its own
            // `LONG_PRESS_SECS`; re-derive the flag from the configured
            // threshold so a tuned `Md3TouchThresholds` stays authoritative,
            // and keep the previous flag as the one-shot event latch.
            let already_fired = gesture.long_press;
            gesture.update(position, delta_secs);
            gesture.long_press =
                !gesture.dragging && gesture.press_duration_secs >= long_press_secs;
            return !already_fired && !gesture.dragging && gesture.long_press;
        }
        gesture.begin(position);
    } else if gesture.active {
        gesture.reset();
    }
    false
}

/// Observer: adding [`Pressed`] starts a ripple and raises the state layer.
///
/// Disabled widgets are ignored through either [`Md3Disabled`] or
/// [`Md3InteractionState::disabled`]. When the entity owns an
/// [`Md3StateLayerFade`], the observer records the visual start opacity and the
/// per-frame system fades the state layer in over `200 ms`
/// (`ink_well.dart` › `getFadeDurationForType`). `state_alpha` is still set to
/// the target immediately so direct `Pressed` insertions keep their historical
/// observable value until the next frame runs the fade.
///
/// This is also the press edge that snapshots the splash strength: the
/// resolved pressed alpha (the fade's `pressed_alpha`, or the `0.10`
/// token without one — Flutter fades the resolved overlay colour itself)
/// is stored in [`Md3RippleSplashAlpha`] and a deterministic per-press
/// seed in [`Md3RippleSparkleSeed`], so neither follows the fade-out
/// target after release.
///
/// Overlapping presses (Flutter's `_splashes` set, `ink_well.dart:847`) on a
/// surface carrying [`Md3MaxSplashes`](crate::effects::Md3MaxSplashes) spawn
/// a splash-only child entity per extra press instead of restarting the
/// surface splash; stacked plain surfaces snapshot the splash strength
/// from `ThemeData.splashColor` instead of the pressed overlay alpha.
pub fn on_md3_ripple_pressed(
    pressed: On<Add<Pressed>>,
    theme: Option<Res<Md3Theme>>,
    transitional: Option<Res<Md3TransitionalTheme>>,
    scopes: Query<&ThemeScope>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
    mut press_counter: Local<u32>,
    children_of: Query<&Children>,
    splash_children: Query<&Md3SplashChild>,
    mut ripples: Query<
        (
            &mut Md3RippleState,
            Option<&Md3InteractionState>,
            Has<Md3Disabled>,
            Option<&mut Md3StateLayerFade>,
            Option<&Md3MaxSplashes>,
            Option<&Md3StackedHighlights>,
            Option<&Md3SplashFactory>,
        ),
        Without<Md3SplashChild>,
    >,
) {
    let Ok((mut state, interaction, disabled, fade, max_splashes, stacked, factory)) =
        ripples.get_mut(pressed.entity)
    else {
        return;
    };
    if disabled || interaction.is_some_and(|interaction| interaction.disabled) {
        return;
    }
    // WP-26-11/MAT-02+MAT-03: the press snapshots the *effective*
    // theme (nearest scope, then the transitional blend, then the
    // global resource), so a press landing mid-`AnimatedTheme`
    // captures the blended ink strength instead of snapping to the
    // target theme.
    let effective_theme = effective_theme_for_entity_opt(
        pressed.entity,
        &scopes,
        &parents,
        transitional.as_deref(),
        theme.as_deref(),
    );
    let origin = state.ripple_origin;
    let current = fade.as_ref().map_or(state.state_alpha, |fade| fade.alpha());
    // Splash strength snapshot: stacked plain surfaces read Flutter's
    // ThemeData.splashColor grey (theme_data.dart:502, ink_well.dart:1095);
    // every other surface keeps the resolved pressed overlay alpha.
    let pressed_target = Md3RippleSplashAlpha::new(match (stacked, effective_theme.as_ref()) {
        (Some(stacked), Some(theme)) if stacked.plain_ink_well => {
            theme.ink_colors().splash.to_srgba().alpha
        }
        _ => fade
            .as_ref()
            .map_or(PRESSED_STATE_ALPHA, |fade| fade.pressed_alpha),
    })
    .0;
    let fade_duration = if effective_theme
        .as_ref()
        .is_some_and(|theme| theme.reduced_motion)
    {
        reduced_secs(PRESSED_STATE_FADE_SECS)
    } else {
        PRESSED_STATE_FADE_SECS
    };

    // Overlapping press (Flutter's `_splashes` set, ink_well.dart:847):
    // while an earlier splash is still on screen, spawn a splash-only
    // child entity for this press instead of restarting the surface
    // splash, capped by Md3MaxSplashes. The surface's own splash keeps
    // its timeline; the child confirms together with it on release.
    let main_active = state.phase != Md3RipplePhase::Idle;
    let existing_children = children_of.get(pressed.entity).map_or(0, |children| {
        u32::try_from(
            children
                .iter()
                .filter(|child| splash_children.get(**child).is_ok())
                .count(),
        )
        .unwrap_or(u32::MAX)
    });
    if let Some(cap) = max_splashes
        && cap.cap() > 0
        && (main_active || existing_children > 0)
        && existing_children + u32::from(main_active) < cap.cap()
    {
        let counter = *press_counter;
        *press_counter = press_counter.wrapping_add(1);
        let child_state = splash_child_state(&state, origin);
        let seed = sparkle_seed_for(pressed.entity, counter);
        let factory = factory.copied().or_else(|| {
            effective_theme
                .as_ref()
                .and_then(|theme| theme.splash_factory)
        });
        commands.entity(pressed.entity).with_children(|parent| {
            let mut child = parent.spawn((
                Md3SplashChild,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..Node::default()
                },
                Pickable::IGNORE,
                child_state,
                Md3RippleSplashAlpha(pressed_target),
                Md3RippleSparkleSeed(seed),
            ));
            if let Some(factory) = factory {
                child.insert(factory);
            }
        });
        // The pressed highlight still fades through the single-layer fade
        // (stacked channels are driven per frame); only the splash moves
        // to the child.
        if let Some(mut fade) = fade {
            fade.retarget(current, pressed_target, true, fade_duration);
            state.state_alpha = pressed_target;
        }
        return;
    }

    state.press(origin);
    let counter = *press_counter;
    *press_counter = press_counter.wrapping_add(1);
    commands.entity(pressed.entity).insert((
        Md3RippleSplashAlpha(pressed_target),
        Md3RippleSparkleSeed(sparkle_seed_for(pressed.entity, counter)),
    ));
    if let Some(mut fade) = fade {
        fade.retarget(current, pressed_target, true, fade_duration);
        state.state_alpha = pressed_target;
    }
}

/// Observer: removing [`Pressed`] settles the state layer to hover, focus, or none.
///
/// With an [`Md3StateLayerFade`] the pressed highlight fades out over `200 ms`
/// (the fade duration of the *deactivating* pressed highlight in Flutter), so
/// releasing onto a hover or focus layer blends instead of jumping.
pub fn on_md3_ripple_released(
    released: On<Remove<Pressed>>,
    theme: Option<Res<Md3Theme>>,
    transitional: Option<Res<Md3TransitionalTheme>>,
    scopes: Query<&ThemeScope>,
    parents: Query<&ChildOf>,
    children_of: Query<&Children>,
    mut splash_children: Query<(&Md3SplashChild, &mut Md3RippleState)>,
    mut ripples: Query<
        (
            &mut Md3RippleState,
            Option<&Md3InteractionState>,
            Option<&mut Md3StateLayerFade>,
        ),
        Without<Md3SplashChild>,
    >,
) {
    // Overlapping splash children confirm together with the surface
    // splash (Flutter confirms every feature in `_splashes` on release).
    if let Ok(children) = children_of.get(released.entity) {
        for child in children {
            if let Ok((_, mut child_state)) = splash_children.get_mut(*child) {
                child_state.release();
            }
        }
    }
    let Ok((mut state, interaction, fade)) = ripples.get_mut(released.entity) else {
        return;
    };
    // WP-26-11/MAT-02+MAT-03: resting targets resolve against the
    // effective theme (scope > transitional > global), like the
    // founding syncs.
    let effective_theme = effective_theme_for_entity_opt(
        released.entity,
        &scopes,
        &parents,
        transitional.as_deref(),
        theme.as_deref(),
    );
    // Plain InkWell surfaces resolve their resting targets from the
    // theme's hover/focus ink colours; M3 surfaces keep their tokens
    // (see `Md3StateLayerFade::effective_hover_focus_alphas`).
    let (hover_alpha, focus_alpha) = fade
        .as_deref()
        .map_or((HOVER_STATE_ALPHA, FOCUS_STATE_ALPHA), |fade| {
            fade.effective_hover_focus_alphas(effective_theme.as_ref())
        });
    let alpha = resting_alpha(interaction, hover_alpha, focus_alpha);
    let current = fade.as_ref().map_or(state.state_alpha, |fade| fade.alpha());
    state.release();
    state.state_alpha = alpha;
    if let Some(mut fade) = fade {
        let reduced_motion = effective_theme
            .as_ref()
            .is_some_and(|theme| theme.reduced_motion);
        let duration = if reduced_motion {
            reduced_secs(PRESSED_STATE_FADE_SECS)
        } else {
            PRESSED_STATE_FADE_SECS
        };
        fade.retarget(current, alpha, false, duration);
        state.state_alpha = alpha;
    }
}

/// Colour behind the ripple material of `entity`: the first opaque background
/// of the entity or its ancestors, else `surface`.
fn backdrop_of(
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
fn border_side_uniforms(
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
        };
        commands
            .entity(paint_entity)
            .insert(MaterialNode(materials.add(material)));
    }
}

/// Advances every ripple and pushes the state to its material.
///
/// Beyond the radial ripple, this frame-step runtime owns the action-surface
/// interaction bridges that need `Time`:
///
/// * it advances [`Md3TouchGestureState`] while a pointer is held and raises
///   [`Md3LongPress`] once the [`Md3TouchThresholds::long_press_secs`]
///   threshold is crossed,
/// * it fades the state layer through [`Md3StateLayerFade`] (50 ms hover/focus,
///   200 ms pressed, `ink_well.dart` › `getFadeDurationForType`) — or, when the
///   surface carries [`Md3StackedHighlights`], through three independent
///   highlight controllers composed source-over into the same uniforms — and
/// * it raises [`ThemeElevation`] by one level while hovered using
///   [`Md3BaseElevation`] as the resting level, interpolating the shadow over
///   [`HOVER_ELEVATION_TRANSITION_SECS`] (`200 ms`, Flutter's
///   `Material.animationDuration`).
///
/// All three additions are inert without their components, so the historical
/// data-model behaviour is preserved. Reduced Motion collapses every new fade
/// and the ripple progress to the end state in the same frame.
///
/// The state machine runs even when no material storage exists, so headless
/// tests can assert progress and Reduced Motion. The colour scheme is cached
/// and only regenerated when the theme's scheme inputs change. Materials are
/// only mutably borrowed when at least one uniform field actually changed,
/// avoiding per-frame GPU buffer uploads on idle surfaces. Every material
/// alpha is scaled by the paint target's ancestor opacity
/// ([`effective_opacity_of`]) from the undimmed token/state values, once per
/// frame, so an `Opacity` ancestor fades the ripple surface exactly like
/// Flutter's whole-layer compositing (`proxy_box.dart:886`) without any
/// feedback accumulation on the stored material.
#[allow(
    clippy::type_complexity,
    clippy::too_many_arguments,
    reason = "the update step bridges ripple, gesture, fade, elevation, palette, and material state in one pass; each parameter is an injected system resource/query"
)]
#[allow(
    clippy::too_many_lines,
    reason = "cohesive widget visual synchronisation step"
)]
pub fn update_md3_ripple_materials_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    thresholds: Option<Res<Md3TouchThresholds>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    mut origin_synced: Local<HashSet<Entity>>,
    mut commands: Commands,
    contexts: Query<&ThemeContext>,
    // WP-26-11/MAT-02+MAT-03: the scoped/transitional bundle rides
    // in the former `parents` slot (its `parents` field keeps the
    // ancestor walks below working), so the whole loop resolves
    // scope > transitional > global per entity instead of snapping
    // to the installed target theme mid-blend.
    scoped_theme: ScopedThemeQueries<'_, '_>,
    opacities: Query<&UiOpacity>,
    mut materials: Option<ResMut<'_, Assets<Md3RippleMaterial>>>,
    mut ripples: Query<(
        Entity,
        &mut Md3RippleState,
        Option<&Md3InteractionState>,
        Has<Pressed>,
        Has<Md3Disabled>,
        Option<&Md3RipplePaintTarget>,
        Option<&Md3SplashFactory>,
        Option<&mut Md3StateLayerFade>,
        Option<&mut Md3StackedHighlights>,
        Option<&mut Md3TouchGestureState>,
        Option<&Md3ActionPaintedSurface>,
        Option<&Md3BaseElevation>,
        Option<&mut Md3ElevationTransition>,
        Option<&mut Md3ActionPaletteTransition>,
    )>,
    // One combined paint query (the system is at Bevy's parameter limit;
    // the ancestor-opacity query above takes the slot the separate channel
    // queries used to occupy): palette colours plus the elevation level
    // and shadow, which paint on the owner's painted surface (resolved
    // through `Md3ActionPaintedSurface`, or the owner itself).
    mut palette_paints: Query<(
        Option<&mut BackgroundColor>,
        Option<&mut BorderColor>,
        Option<&mut TextColor>,
        Option<&mut ThemeElevation>,
        Option<&mut BoxShadow>,
    )>,
    material_nodes: Query<&MaterialNode<Md3RippleMaterial>>,
    rects: Query<(&UiGlobalTransform, &ComputedNode)>,
    computed_nodes: Query<&ComputedNode>,
    // Separate query (the main ripple query tuple is at Bevy's item
    // limit, and the system itself at its parameter limit): the
    // press-edge splash snapshot and sparkle seed are read by entity
    // when feeding the material.
    splash_parts: Query<(Option<&Md3RippleSplashAlpha>, Option<&Md3RippleSparkleSeed>)>,
) {
    let delta = time.map_or(0.0, |time| time.delta_secs());
    let long_press_secs = thresholds
        .as_ref()
        .map_or(Md3TouchGestureState::LONG_PRESS_SECS, |thresholds| {
            thresholds.long_press_secs.max(0.0)
        });

    for (
        entity,
        mut ripple,
        interaction,
        has_pressed,
        disabled,
        paint_target,
        factory,
        fade,
        stacked,
        gesture,
        painted_surface,
        base_elevation,
        transition,
        palette,
    ) in &mut ripples
    {
        // Effective theme for this entity (WP-26-11/MAT-02+MAT-03):
        // nearest scope, then the transitional blend, then the
        // global resource — every paint below (state-layer ink,
        // elevation shadow, material base/state colours) follows it
        // instead of snapping to the target mid-blend.
        let effective_theme = scoped_theme.effective_cow(entity, theme.as_deref());
        let reduced_motion = effective_theme
            .as_ref()
            .is_some_and(|theme| theme.reduced_motion);
        // Pointer-acquired focus paints no focused highlight (Flutter's
        // touch highlight mode), matching the focus-ring suppression.
        let pointer_focus = scoped_theme
            .pointer_focus
            .as_deref()
            .is_some_and(|policy| policy.pointer_focus);
        let is_disabled = disabled || interaction.is_some_and(|state| state.disabled);
        let is_pressed = has_pressed || interaction.is_some_and(|state| state.pressed);
        let factory = resolve_splash_factory(factory.copied(), effective_theme.as_deref());
        // The material quad (and therefore the ripple-origin UV space)
        // lives on the paint target when this owner redirects it.
        let paint_entity = paint_target.map_or(entity, |target| target.0);
        // Elevation level/shadow paint on the painted inner surface when
        // the owner carries the redirect marker (action roots); every
        // other rippled surface keeps painting its own elevation. A chip
        // has no marker; its elevation lives on the paint target.
        let has_elevation = |entity| {
            palette_paints
                .get(entity)
                .is_ok_and(|(_, _, _, elevation, _)| elevation.is_some())
        };
        let elevation_entity = match (painted_surface, paint_target) {
            (Some(marker), _) => marker.painted,
            (None, Some(target)) if !has_elevation(entity) && has_elevation(target.0) => target.0,
            _ => entity,
        };

        // NoSplash paints no splash feature (`no_splash.dart:57-68`):
        // keep the splash idle at alpha 0 while every other part of this
        // step — state-layer fade below included — runs unchanged. The
        // guard snaps here so a press recorded by the observer never
        // grows a splash, even on a zero-delta frame.
        if factory.is_no_splash() && ripple.phase != Md3RipplePhase::Idle {
            ripple.snap_to_finished();
        }

        // Cancel a held (unconfirmed) ripple when the press leaves the widget
        // or travels past the tap slop: Flutter's tap recognizer loses the
        // arena (`onTapCancel` -> `InkRipple.cancelSplash`, `75 ms` fade-out).
        // The position is read directly because `gesture.update` below would
        // only latch `dragging` after this frame's advance.
        let gesture_dragging = gesture.as_deref().is_some_and(|gesture| {
            gesture.active
                && (gesture.dragging
                    || gesture.origin.distance(gesture.position)
                        > Md3TouchGestureState::TAP_SLOP_DP)
        });
        let moved_out =
            has_pressed && interaction.is_some_and(|state| !state.hovered && !state.disabled);
        if is_pressed
            && !is_disabled
            && (moved_out || gesture_dragging)
            && matches!(
                ripple.phase,
                Md3RipplePhase::Expanding | Md3RipplePhase::Held
            )
        {
            ripple.cancel();
        }

        // Flutter ripples expand from the pointer contact point, not the
        // centre. The `Pressed` observer cannot know the contact position
        // (it reused the default centre origin), so correct it here from
        // the gesture's begin position; keyboard-confirmed ripples
        // (`FadingOutConfirmed`) keep the centre. The correction is
        // sync-flag based (`origin_synced`): it applies on the first frame
        // the gesture and layout are available — however late the pointer
        // tracking seeds them — and never re-derives afterwards, instead
        // of the previous fixed 50 ms time window that silently missed
        // late-seeded gestures. Entries are dropped as soon as the ripple
        // leaves `Expanding`.
        if ripple.phase != Md3RipplePhase::Expanding {
            origin_synced.remove(&entity);
        } else if is_pressed
            && !is_disabled
            && !origin_synced.contains(&entity)
            && let Some(gesture) = gesture.as_ref()
            && gesture.active
            && let Ok((transform, computed)) = rects.get(paint_entity)
        {
            let scale = computed.inverse_scale_factor;
            let size = computed.size() * scale;
            if size.x > 0.0 && size.y > 0.0 {
                let center = transform.translation * scale;
                let top_left = center - size * 0.5;
                ripple.ripple_origin =
                    ((gesture.origin - top_left) / size).clamp(Vec2::ZERO, Vec2::ONE);
                origin_synced.insert(entity);
            }
        }

        // Reduced Motion runs the same state machine at 20x time
        // (5% duration, Flutter `Normal`) instead of snapping — the
        // `NoSplash` guard above still snaps, that is factory
        // semantics, not motion preference.
        if reduced_motion {
            ripple.advance_with_factory(delta * 20.0, factory);
        } else {
            ripple.advance_with_factory(delta, factory);
        }

        // Pointer hold -> `Md3TouchGestureState` -> `Md3LongPress`.
        //
        // The gesture accumulates `Time` deltas only, so long-press timing is
        // deterministic. A hold that leaves the 8 dp tap slop is a drag and
        // never becomes a long press (Flutter cancels the long-press recognizer
        // once the contact moves past `kTouchSlop`).
        if let Some(mut gesture) = gesture
            && advance_md3_touch_long_press(
                &mut gesture,
                is_pressed,
                is_disabled,
                delta,
                long_press_secs,
            )
        {
            commands.trigger(Md3LongPress { entity });
        }

        // Single-layer tint resolution (the stacked branch below wins
        // when present): the fade resolves the active state's tint —
        // per-state explicit tint > single tint > per-state token >
        // the ripple token — against the effective interaction state
        // (marker-derived disabled/pressed folded in, dragged carried
        // by the interaction state), so a hover wash and a pressed wash
        // can paint different roles on the same surface.
        let fade_color = if let Some(fade_ref) = fade.as_deref() {
            let mut effective = interaction.copied().unwrap_or_default();
            effective.disabled = is_disabled;
            effective.pressed = is_pressed;
            Some(
                match fade_ref.resolve_state_tint(&effective, ripple.state_layer_token) {
                    Md3ResolvedStateTint::Color(color) => color,
                    Md3ResolvedStateTint::Token(token) => {
                        effective_theme.as_deref().map_or(Color::BLACK, |theme| {
                            let scheme = resolve_scheme(theme, scheme_cache.as_deref_mut());
                            let context =
                                nearest_theme_context(entity, &contexts, &scoped_theme.parents);
                            context.resolve(scheme, token)
                        })
                    }
                },
            )
        } else {
            None
        };

        // Stacked highlights (plain InkWell surfaces): three independent
        // controllers composed source-over into the one (color, alpha)
        // pair the material consumes. This branch wins over the
        // single-scalar fade below, which stays attached by the builders
        // for back-compat but no longer drives `state_alpha` here.
        let mut stacked_color: Option<Color> = None;
        if let Some(mut stacked) = stacked {
            let hovered = interaction.is_some_and(|state| state.hovered);
            let focused = interaction.is_some_and(|state| state.focused) && !pointer_focus;
            let dragged = interaction.is_some_and(|state| state.dragged);
            stacked.advance(
                hovered,
                focused,
                is_pressed || dragged,
                is_disabled,
                delta,
                reduced_motion,
            );
            // Each M3 layer resolves its own colour inside the
            // composition (per-channel explicit tint > single surface
            // tint > per-channel token > the ripple token fallback,
            // resolved here through the cached scheme); plain surfaces
            // keep their theme ink colours and ignore those fields.
            // The composed alpha drives the state layer, while the
            // composed RGB also tints the splash disc. The two must
            // not be conflated when no channel is active (below).
            let (composed, composed_alpha) = if let Some(theme) = effective_theme.as_deref() {
                let scheme = resolve_scheme(theme, scheme_cache.as_deref_mut());
                let context = nearest_theme_context(entity, &contexts, &scoped_theme.parents);
                let fallback = context.resolve(scheme, ripple.state_layer_token);
                let resolver = |token| context.resolve(scheme, token);
                let composed = stacked.composed_with_resolver(Some(theme), fallback, resolver);
                let alpha = composed.to_srgba().alpha;
                if alpha <= f32::EPSILON {
                    // No channel is active, but a splash released
                    // moments ago still paints its disc for the
                    // rest of its timeline (a tap's pressed channel
                    // never leaves zero), and the shader reads the
                    // disc colour from this colour's RGB. A fully
                    // inactive stack composes to transparent black,
                    // which would paint the disc black; Flutter
                    // paints the pressed overlay colour instead
                    // (`_createSplash` resolves the overlay at the
                    // press, `ink_well.dart:1094-1096`).
                    (
                        stacked.layers_with_resolver(Some(theme), fallback, resolver)[2].0,
                        alpha,
                    )
                } else {
                    (composed, alpha)
                }
            } else {
                let composed = stacked.composed(None, Color::BLACK);
                let alpha = composed.to_srgba().alpha;
                (composed, alpha)
            };
            ripple.state_alpha = composed_alpha;
            stacked_color = Some(composed);
        } else if let Some(mut fade) = fade {
            // Per-surface hover target: M3 buttons/FAB fade to the `0.08`
            // state-layer token, plain `InkWell` surfaces (list tile,
            // expansion header, interactive card) to Flutter's
            // `ThemeData.hoverColor` fallback at `0.04`
            // (`Md3StateLayerFade::hover_alpha`).
            // Plain InkWell surfaces read the theme hover/focus ink
            // overrides; M3 surfaces keep their overlay tokens.
            let (hover_alpha, focus_alpha) =
                fade.effective_hover_focus_alphas(effective_theme.as_deref());
            let pressed_alpha = fade.pressed_alpha;
            let hover_duration_secs = fade.hover_duration_secs;
            // Single-source precedence (disabled > dragged > pressed >
            // hovered > focused) from `StateLayerTokens::resolve`; the
            // per-surface alphas above are only values, never ordering.
            // Dragged uses the pressed fade duration below, like Flutter's
            // pressed highlight. Marker-derived disabled/pressed state is
            // folded into the effective state so the `Md3Disabled` marker
            // and the `Pressed` component win over the mirrored flags.
            let is_dragged = interaction.is_some_and(|state| state.dragged);
            let target_alpha = if is_disabled || is_pressed || is_dragged || interaction.is_some() {
                let mut effective = interaction.copied().unwrap_or_default();
                effective.disabled = is_disabled;
                effective.pressed = is_pressed;
                effective.dragged = is_dragged;
                effective.focused = effective.focused && !pointer_focus;
                Some(StateLayerTokens::resolve(
                    &effective,
                    StateLayerAlphas {
                        dragged: DRAGGED_STATE_ALPHA,
                        pressed: pressed_alpha,
                        hovered: hover_alpha,
                        focused: focus_alpha,
                    },
                ))
            } else {
                None
            };

            if let Some(target_alpha) = target_alpha {
                let target_pressed = !is_disabled && (is_pressed || is_dragged);
                let previous_target = fade.target_alpha;
                let previous_pressed = fade.target_pressed;
                if (previous_target - target_alpha).abs() > f32::EPSILON {
                    let base_duration = if previous_pressed || target_pressed {
                        PRESSED_STATE_FADE_SECS
                    } else {
                        hover_duration_secs
                    };
                    let duration = if reduced_motion {
                        reduced_secs(base_duration)
                    } else {
                        base_duration
                    };
                    let current = fade.alpha();
                    fade.retarget(current, target_alpha, target_pressed, duration);
                } else if reduced_motion && fade.duration_secs > 0.0 {
                    // Reduced Motion also scales a fade that was already in
                    // flight when the preference flipped: retarget at 5%
                    // of its remaining duration (settles geometrically).
                    let scaled = reduced_secs(fade.duration_secs);
                    fade.retarget(previous_target, target_alpha, target_pressed, scaled);
                }

                let alpha = fade.advance(delta);
                if (ripple.state_alpha - alpha).abs() > f32::EPSILON {
                    ripple.state_alpha = alpha;
                }
            }
        } else if let Some(interaction) = interaction {
            // Instant path: same single-source resolver and M3 alphas as
            // the fade path above, so hovered+focused paints hover (0.08)
            // on both paths (Flutter `elevated_button.dart:548-560`).
            let mut effective = *interaction;
            effective.disabled = is_disabled;
            effective.pressed = is_pressed;
            effective.focused = effective.focused && !pointer_focus;
            let target_alpha = StateLayerTokens::resolve(&effective, StateLayerAlphas::M3);
            if (ripple.state_alpha - target_alpha).abs() > f32::EPSILON {
                ripple.state_alpha = target_alpha;
            }
        }

        // Hover/pressed elevation: ElevatedButton 1 -> 3 dp, FAB 6 -> 8 dp
        // (`elevated_button.dart` › `_ElevatedButtonDefaultsM3.elevation`,
        // `floating_action_button.dart` › `hoverElevation`). Resolution
        // delegates to [`Md3BaseElevation::target_for_state`] (disabled >
        // pressed > hovered > focused > resting): ordinary surfaces keep
        // their resting elevation while pressed, while a FAB rises to its
        // `highlightElevation` (`6 dp`, [`Md3BaseElevation::pressed`]) even
        // when an explicit `hoverElevation` is set. Flat (level 0) surfaces
        // never gain a shadow from the implicit hover raise.
        //
        // Flutter animates the elevation change over 200 ms
        // (`Material.animationDuration` = `kThemeChangeDuration` via
        // `AnimatedPhysicalModel`), so the raise/lower is interpolated in `dp`
        // space instead of snapping. Reduced Motion scales the tween to
        // 5% duration through the same transition.
        if let Some(base) = base_elevation {
            let mut effective = interaction.copied().unwrap_or_default();
            effective.disabled = is_disabled;
            effective.pressed = is_pressed;
            let desired = base.target_for_state(&effective);

            let transition_secs = if reduced_motion {
                reduced_secs(HOVER_ELEVATION_TRANSITION_SECS)
            } else {
                HOVER_ELEVATION_TRANSITION_SECS
            };
            // The level lives on the painted surface; the transition
            // itself stays on the root with the base binding.
            let paint_dp = if let Ok((_, _, _, Some(mut elevation), _)) =
                palette_paints.get_mut(elevation_entity)
            {
                let previous_level = *elevation;
                let mut paint_dp = None;
                if let Some(mut transition) = transition {
                    if previous_level != desired {
                        *elevation = desired;
                        let from_dp = if transition.is_active() {
                            transition.current_dp()
                        } else {
                            previous_level.dp()
                        };
                        transition.retarget(from_dp, desired.dp(), transition_secs);
                        paint_dp = Some(transition.advance(delta));
                    } else if transition.is_active() {
                        // A tween started before Reduce Motion flipped on
                        // finishes at 20x time instead of snapping.
                        let step = if reduced_motion { delta * 20.0 } else { delta };
                        paint_dp = Some(transition.advance(step));
                    }
                } else if previous_level != desired {
                    *elevation = desired;
                    // First hover of this surface: start a transition at the
                    // resting level and paint its first frame.
                    let mut started = Md3ElevationTransition::new(
                        previous_level.dp(),
                        desired.dp(),
                        transition_secs,
                    );
                    paint_dp = Some(started.advance(delta));
                    // The transition component itself stays on the root
                    // (with `Md3BaseElevation`); only the shadow paint
                    // below targets the painted surface.
                    commands.entity(entity).insert(started);
                }
                paint_dp
            } else {
                None
            };

            if let Some(dp) = paint_dp {
                // Paint the interpolated shadow in the same frame; the generic
                // elevation sync would otherwise observe the change a frame
                // later and snap to the target.
                if let Some(theme) = effective_theme.as_deref() {
                    let scheme = resolve_scheme(theme, scheme_cache.as_deref_mut());
                    let expected =
                        ElevationLevel::box_shadow_at_dp(dp, scheme.color(SemanticToken::Shadow));
                    if let Ok((_, _, _, _, Some(mut shadow))) =
                        palette_paints.get_mut(elevation_entity)
                        && *shadow != expected
                    {
                        *shadow = expected;
                    } else if palette_paints
                        .get(elevation_entity)
                        .is_ok_and(|(_, _, _, _, shadow)| shadow.is_none())
                    {
                        commands.entity(elevation_entity).insert(expected);
                    }
                }
            }
        }

        // Palette transition (`Material` rebuilds animate colour/elevation
        // over 200 ms, `Curves.fastOutSlowIn`): paint the lerped colours after
        // `sync_theme_colors_system` has written the target token colours for
        // this frame, and interpolate the elevation shadow in `dp` space the
        // same way. Runs even without a material node so headless surfaces
        // observe the blend. Reduced Motion plays it at 20x time (5%
        // duration) instead of snapping.
        if let Some(mut palette) = palette {
            if reduced_motion {
                palette.advance(delta * 20.0);
            } else {
                palette.advance(delta);
            }
            let container = palette.container_color();
            let content = palette.content_color();
            let border = palette.border_color();
            let elevation_dp = palette.elevation_dp();
            let tween_elevation =
                (palette.from_elevation_dp - palette.to_elevation_dp).abs() > f32::EPSILON;
            let settled = palette.is_settled();
            let container_targets: Vec<Entity> = if palette.container_entities.is_empty() {
                vec![entity]
            } else {
                palette.container_entities.clone()
            };
            let content_targets: Vec<Entity> = if palette.content_entities.is_empty() {
                vec![entity]
            } else {
                palette.content_entities.clone()
            };
            let border_targets: Vec<Entity> = if palette.border_entities.is_empty() {
                vec![entity]
            } else {
                palette.border_entities.clone()
            };

            for target in container_targets {
                if let Ok((Some(mut background), _, _, _, _)) = palette_paints.get_mut(target)
                    && background.0 != container
                {
                    background.0 = container;
                }
            }
            for target in content_targets {
                if let Ok((_, _, Some(mut text), _, _)) = palette_paints.get_mut(target)
                    && text.0 != content
                {
                    text.0 = content;
                }
            }
            for target in border_targets {
                if let Ok((_, Some(mut border_color), _, _, _)) = palette_paints.get_mut(target) {
                    let expected = BorderColor::all(border);
                    if *border_color != expected {
                        *border_color = expected;
                    }
                }
            }
            if tween_elevation && let Some(theme) = effective_theme.as_deref() {
                let scheme = resolve_scheme(theme, scheme_cache.as_deref_mut());
                let expected = ElevationLevel::box_shadow_at_dp(
                    elevation_dp,
                    scheme.color(SemanticToken::Shadow),
                );
                if let Ok((_, _, _, _, Some(mut shadow))) = palette_paints.get_mut(elevation_entity)
                    && *shadow != expected
                {
                    *shadow = expected;
                } else if elevation_dp > 0.0
                    && palette_paints
                        .get(elevation_entity)
                        .is_ok_and(|(_, _, _, _, shadow)| shadow.is_none())
                {
                    commands.entity(elevation_entity).insert(expected);
                }
            }
            if settled {
                commands
                    .entity(entity)
                    .remove::<Md3ActionPaletteTransition>();
            }
        }

        let Ok(node) = material_nodes.get(paint_entity) else {
            continue;
        };
        let node_id = node.id();
        let Some(theme) = effective_theme.as_deref() else {
            continue;
        };
        let Some(materials) = materials.as_mut() else {
            continue;
        };

        let scheme = resolve_scheme(theme, scheme_cache.as_deref_mut());
        let context = nearest_theme_context(entity, &contexts, &scoped_theme.parents);
        // `MaterialNode` alpha contract (foundation `effective_opacity_of`):
        // scale every alpha the shader consumes by the paint target's
        // ancestor opacity factor, recomputed here from the undimmed token
        // and state values — the stored material is never re-scaled, so the
        // factor cannot compound across frames. `ripple_alpha_progress`
        // stays unscaled: the splash disc already carries the factor via
        // `splash_alpha`, and scaling both would square it there.
        let opacity_factor = effective_opacity_of(paint_entity, &scoped_theme.parents, &opacities);
        let backdrop_color = backdrop_of(
            paint_entity,
            &scoped_theme.parents,
            |cursor| {
                let (background, ..) = palette_paints.get(cursor).ok()?;
                background.map(|background| background.0)
            },
            context.resolve(scheme, SemanticToken::Surface),
        );
        let paint_border = palette_paints
            .get(paint_entity)
            .ok()
            .and_then(|(_, border, ..)| border.copied());
        let (border_left, border_top, border_right, border_bottom) =
            border_side_uniforms(paint_border.as_ref(), opacity_factor);
        let mut base_color = context.resolve(scheme, ripple.base_token).to_linear();
        base_color.alpha = ripple.base_alpha * opacity_factor;
        let state_layer_color = if let Some(composed) = stacked_color {
            // The stacked composition already carries its alpha in
            // `state_alpha` below; the shader reads only the RGB here.
            let mut linear = composed.to_linear();
            linear.alpha = 1.0;
            linear
        } else if let Some(color) = fade_color {
            color.to_linear()
        } else {
            context
                .resolve(scheme, ripple.state_layer_token)
                .to_linear()
        };
        // Splash strength is the press-edge snapshot, deliberately not
        // the live state alpha: it must survive the whole fade-out at
        // the pressed value the press resolved to (Flutter fades the
        // resolved overlay colour itself).
        let (splash_alpha_part, sparkle_seed_part) =
            splash_parts.get(entity).unwrap_or((None, None));
        let splash_alpha = splash_alpha_part
            .map_or(PRESSED_STATE_ALPHA, |alpha| sanitized_splash_alpha(alpha.0))
            * opacity_factor;
        let sparkle_seed =
            sparkle_seed_part.map_or(SPARKLE_CONSTANT_SEED, |seed| sanitized_sparkle_seed(seed.0));
        let state_alpha = ripple.state_alpha * opacity_factor;
        let sparkle_alpha_progress = ripple.sparkle_noise_alpha() * opacity_factor;
        // HiDPI: the shader works in physical px while the stored radii
        // and Flutter's `+5` overshoot are logical (`ink_ripple.dart:43-53,155-158`).
        // Recompute both from the paint entity's current
        // `inverse_scale_factor` every frame, so moving the window
        // between monitors with different scales rescales the mask and
        // the final disc without any ripple-state change.
        let inverse_scale_factor = computed_nodes
            .get(paint_entity)
            .map_or(1.0, |computed| computed.inverse_scale_factor);
        let scale_factor = ripple_scale_factor(inverse_scale_factor);
        let physical_radii = physical_corner_radii(ripple.corner_radii_px, inverse_scale_factor);

        if let Some(existing) = materials.get(node_id)
            && existing.base_color == base_color
            && existing.state_layer_color == state_layer_color
            && (existing.state_alpha - state_alpha).abs() <= f32::EPSILON
            && existing.ripple_origin == ripple.splash_origin(factory)
            && (existing.ripple_progress - ripple.ripple_progress).abs() <= f32::EPSILON
            && (existing.ripple_alpha_progress - ripple.alpha_progress(factory)).abs()
                <= f32::EPSILON
            && (existing.sparkle_alpha_progress - sparkle_alpha_progress).abs() <= f32::EPSILON
            && existing.splash_mode.to_bits() == factory.shader_mode().to_bits()
            && (existing.splash_alpha - splash_alpha).abs() <= f32::EPSILON
            && existing.sparkle_seed.to_bits() == sparkle_seed.to_bits()
            && existing.scale_factor.to_bits() == scale_factor.to_bits()
            && existing.corner_radii_px == physical_radii
            && existing.backdrop_color == backdrop_color
            && existing.border_color_left == border_left
            && existing.border_color_top == border_top
            && existing.border_color_right == border_right
            && existing.border_color_bottom == border_bottom
        {
            continue;
        }

        let Some(mut material) = materials.get_mut(node_id) else {
            continue;
        };

        material.base_color = base_color;
        material.state_layer_color = state_layer_color;
        material.state_alpha = state_alpha;
        material.ripple_origin = ripple.splash_origin(factory);
        material.ripple_progress = ripple.ripple_progress;
        material.ripple_alpha_progress = ripple.alpha_progress(factory);
        material.sparkle_alpha_progress = sparkle_alpha_progress;
        material.splash_mode = factory.shader_mode();
        material.splash_alpha = splash_alpha;
        material.sparkle_seed = sparkle_seed;
        material.scale_factor = scale_factor;
        material.corner_radii_px = physical_radii;
        material.backdrop_color = backdrop_color;
        material.border_color_left = border_left;
        material.border_color_top = border_top;
        material.border_color_right = border_right;
        material.border_color_bottom = border_bottom;
    }
}

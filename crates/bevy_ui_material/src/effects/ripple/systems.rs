//! Ripple observers and per-frame material/state systems.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::attach::{
    backdrop_of, border_side_uniforms, resolve_backdrop_rect, sanitized_sparkle_seed,
    sanitized_splash_alpha,
};
use super::elevation::{HOVER_ELEVATION_TRANSITION_SECS, Md3ElevationTransition};
use super::idle::{RippleIdleFingerprint, RippleUpdateLocals, material_bits, ripple_idle_settled};
use super::material::Md3RippleMaterial;
use super::state::{
    DRAGGED_STATE_ALPHA, Md3RippleBackdropRect, Md3RipplePaintTarget, Md3RipplePhase,
    Md3RipplePressPoint, Md3RippleSparkleSeed, Md3RippleSplashAlpha, Md3RippleState,
    Md3SplashFactory, PRESSED_STATE_ALPHA, SPARKLE_CONSTANT_SEED, physical_corner_radii,
    ripple_scale_factor,
};
use crate::components::actions::buttons::Md3ActionPaintedSurface;
use crate::core::a11y::Md3TouchThresholds;
use crate::core::interaction::{Md3InteractionState, Md3LongPress, Md3TouchGestureState};
use crate::core::states::Md3Disabled;
use crate::effects::highlights::Md3StackedHighlights;
use crate::effects::state_layer::{
    Md3ActionPaletteTransition, Md3BaseElevation, Md3ResolvedStateTint, Md3StateLayerFade,
    PRESSED_STATE_FADE_SECS,
};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation, ThemeShadowColor};
use crate::foundations::motion::reduced_secs;
use crate::foundations::scheme_cache::{SchemeMemo, ThemeFingerprint};
use crate::foundations::state_layer::{StateLayerAlphas, StateLayerTokens};
use crate::foundations::theme::{
    Md3InkColors, Md3SchemeCache, Md3Theme, ThemeContext, nearest_theme_context,
};
use crate::foundations::theme_scope::ScopedThemeQueries;
use bevy::asset::Assets;
use bevy::color::LinearRgba;
use bevy::color::{Alpha as _, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::math::{Vec2, Vec4};
use bevy::text::TextColor;
use bevy::time::Time;
use bevy::ui::{BackgroundColor, BorderColor, BoxShadow, ComputedNode, Pressed, UiGlobalTransform};
use bevy::ui_render::prelude::MaterialNode;
use bevy_ui_foundation::display::{UiOpacity, effective_opacity_of};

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
pub(super) const fn resting_alpha(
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

/// Normalised ripple origin for a window-space contact point (logical
/// pixels) over a laid-out paint node, or `None` before layout (zero
/// size) or with a non-finite inverse scale factor. `UiGlobalTransform`
/// translations and `ComputedNode` sizes are physical pixels, so both
/// scale by the node's `inverse_scale_factor` into the logical space
/// the contact point lives in.
pub(crate) fn ripple_origin_from_contact(
    contact_dp: Vec2,
    transform: &UiGlobalTransform,
    computed: &ComputedNode,
) -> Option<Vec2> {
    let scale = computed.inverse_scale_factor;
    let size = computed.size() * scale;
    if size.x > 0.0 && size.y > 0.0 {
        let center = transform.translation * scale;
        let top_left = center - size * 0.5;
        Some(((contact_dp - top_left) / size).clamp(Vec2::ZERO, Vec2::ONE))
    } else {
        None
    }
}

/// Physical-pixel `(press point, creation centre)` for the sparkle
/// centre tween: the absolute [`Md3RipplePressPoint`] scaled by the
/// paint node's physical-per-logical factor, or — without one — the
/// uv origin over the current physical size (identical to the
/// pre-absolute behaviour for static paint nodes).
pub(crate) fn splash_press_point_physical(
    press_point: Option<&Md3RipplePressPoint>,
    origin_uv: Vec2,
    physical_size: Vec2,
    scale_factor: f32,
) -> (Vec2, Vec2) {
    press_point.map_or((origin_uv * physical_size, physical_size * 0.5), |point| {
        (point.position * scale_factor, point.centre * scale_factor)
    })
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
/// avoiding per-frame GPU buffer uploads on idle surfaces. A settled
/// ripple whose complete input fingerprint (see `ripple::idle`) is
/// unchanged since its last full paint resolves no scheme at all
/// (#250); the remaining scheme resolutions of an active frame read
/// through one per-pass memo, at most once per distinct theme.
/// Every material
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
    mut ripple_locals: Local<RippleUpdateLocals>,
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
        Option<&bevy::picking::hover::PickingInteraction>,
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
        Option<&ThemeShadowColor>,
    )>,
    material_nodes: Query<&MaterialNode<Md3RippleMaterial>>,
    rects: Query<(&UiGlobalTransform, &ComputedNode)>,
    computed_nodes: Query<&ComputedNode>,
    // Separate query (the main ripple query tuple is at Bevy's item
    // limit, and the system itself at its parameter limit): the
    // press-edge splash snapshot, sparkle seed, and backdrop-rect
    // sibling marker are read by entity when feeding the material.
    splash_parts: Query<(
        Option<&Md3RippleSplashAlpha>,
        Option<&Md3RippleSparkleSeed>,
        Option<&Md3RippleBackdropRect>,
    )>,
) {
    let delta = time.map_or(0.0, |time| time.delta_secs());
    let long_press_secs = thresholds
        .as_ref()
        .map_or(Md3TouchGestureState::LONG_PRESS_SECS, |thresholds| {
            thresholds.long_press_secs.max(0.0)
        });
    // One scheme resolution per distinct theme per pass (#250): the
    // branches below (fade token, stacked highlights, elevation and
    // palette shadows, material paint) all read through this memo
    // instead of resolving per ripple and branch.
    let mut scheme_memo = SchemeMemo::new();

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
        mut gesture,
        painted_surface,
        base_elevation,
        transition,
        palette,
        picking,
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
                .is_ok_and(|(_, _, _, elevation, _, _)| elevation.is_some())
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
        // "Moved out" reads the aggregated picking state, not the
        // mirrored hover flag: a touch press is never hovered, so the
        // flag alone would cancel every touch ripple on its first
        // frame. `PickingInteraction::Pressed`/`Hovered` means a
        // pointer is still over the surface; the aggregation clears
        // it to `None` once the press slides off. Without a picking
        // component (headless hand-driven presses) the hover flag
        // remains the proxy.
        let still_over = match picking {
            Some(
                bevy::picking::hover::PickingInteraction::Pressed
                | bevy::picking::hover::PickingInteraction::Hovered,
            ) => true,
            Some(_) => false,
            None => interaction.is_none_or(|state| state.hovered),
        };
        let moved_out =
            has_pressed && !still_over && interaction.is_none_or(|state| !state.disabled);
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
            ripple_locals.origin_synced.remove(&entity);
        } else if is_pressed
            && !is_disabled
            && !ripple_locals.origin_synced.contains(&entity)
            && let Some(gesture) = gesture.as_ref()
            && gesture.active
            && let Ok((transform, computed)) = rects.get(paint_entity)
            && let Some(origin) = ripple_origin_from_contact(gesture.origin, transform, computed)
        {
            ripple.ripple_origin = origin;
            let logical_size = computed.size() * computed.inverse_scale_factor;
            ripple.press_point = Some(Md3RipplePressPoint::new(
                origin * logical_size,
                logical_size * 0.5,
            ));
            ripple_locals.origin_synced.insert(entity);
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
        if let Some(gesture_ref) = gesture.as_deref_mut()
            && advance_md3_touch_long_press(
                gesture_ref,
                is_pressed,
                is_disabled,
                delta,
                long_press_secs,
            )
        {
            commands.trigger(Md3LongPress { entity });
        }

        // Idle skip (#250): a settled ripple whose complete input
        // fingerprint (theme source, interaction, fade/stacked/
        // gesture/elevation state, splash snapshot, paint target,
        // theme context, ancestor opacity and backdrop, paint-node
        // border and scale, material node and asset bits — see
        // `ripple::idle`) still equals the snapshot stored for its
        // last full paint resolves no scheme this frame. The
        // ancestors are re-sampled above every frame, so a changed
        // ancestor background, a reparent, a scope edit, an opacity
        // change or a hover/focus flip all take the full path.
        let mut idle_fingerprint = if ripple_idle_settled(
            &ripple,
            fade.as_deref(),
            stacked.as_deref(),
            gesture.as_deref(),
            transition.as_deref(),
            palette.is_some(),
        ) {
            let (splash_alpha_part, sparkle_seed_part, _) =
                splash_parts.get(entity).unwrap_or((None, None, None));
            let opacity_factor =
                effective_opacity_of(paint_entity, &scoped_theme.parents, &opacities);
            let mut backdrop = None;
            let mut cursor = Some(paint_entity);
            while let Some(node) = cursor {
                if let Ok((background, ..)) = palette_paints.get(node)
                    && let Some(background) = background
                    && background.0.alpha() >= 1.0
                {
                    backdrop = Some((node, background.0));
                    break;
                }
                cursor = scoped_theme.parents.get(node).ok().map(ChildOf::parent);
            }
            let material_node = material_nodes.get(paint_entity).ok().map(|node| node.id());
            let material_bits = material_node.and_then(|node_id| {
                materials
                    .as_deref()
                    .and_then(|assets| assets.get(node_id))
                    .map(material_bits)
            });
            let backdrop_rect_sample = resolve_backdrop_rect(
                splash_parts
                    .get(paint_entity)
                    .ok()
                    .and_then(|parts| parts.2.copied()),
                paint_entity,
                &rects,
                |source| {
                    palette_paints
                        .get(source)
                        .ok()
                        .and_then(|(background, ..)| background.map(|background| background.0))
                },
            )
            .map(|(source, color, uniforms)| (source, color, uniforms.rect, uniforms.radii));
            Some(RippleIdleFingerprint {
                ripple: *ripple,
                interaction: interaction.copied(),
                has_pressed,
                has_disabled_marker: disabled,
                paint_entity,
                paint_target: paint_target.map(|target| target.0),
                painted_surface: painted_surface.copied(),
                elevation_entity,
                resolved_factory: factory,
                fade: fade.as_deref().copied(),
                stacked: stacked.as_deref().copied(),
                gesture: gesture.as_deref().copied(),
                base_elevation: base_elevation.copied(),
                elevation_transition: transition.as_deref().copied(),
                elevation_level: palette_paints
                    .get(elevation_entity)
                    .ok()
                    .and_then(|(_, _, _, elevation, _, _)| elevation.copied()),
                palette_present: palette.is_some(),
                splash_alpha: splash_alpha_part.copied(),
                sparkle_seed: sparkle_seed_part.copied(),
                theme: ThemeFingerprint::sample(entity, &scoped_theme, theme.as_ref()),
                reduced_motion,
                pointer_focus,
                context: nearest_theme_context(entity, &contexts, &scoped_theme.parents),
                opacity_factor_bits: opacity_factor.to_bits(),
                backdrop,
                border: palette_paints
                    .get(paint_entity)
                    .ok()
                    .and_then(|(_, border, ..)| border.copied()),
                inverse_scale_bits: computed_nodes
                    .get(paint_entity)
                    .map_or(1.0, |computed| computed.inverse_scale_factor)
                    .to_bits(),
                material_node,
                material_bits,
                backdrop_rect: backdrop_rect_sample,
            })
        } else {
            None
        };
        if ripple_locals
            .idle_fingerprints
            .get(&entity)
            .is_some_and(|stored| Some(stored) == idle_fingerprint.as_ref())
        {
            continue;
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
                        effective_theme.as_ref().map_or(Color::BLACK, |theme| {
                            let scheme = scheme_memo.scheme(theme, scheme_cache.as_deref_mut());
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
        // Splash disc colour, resolved independently of the live state
        // layer (Flutter snapshots it at the press edge,
        // `ink_well.dart:1093-1096`): the stacked pressed layer below,
        // or the fade's pressed tint. `None` falls back to the state
        // layer colour at the material write.
        let mut splash_color: Option<Color> = None;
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
            let (composed, composed_alpha) = if let Some(theme_cow) = effective_theme.as_ref() {
                let theme: &Md3Theme = theme_cow;
                let scheme = scheme_memo.scheme(theme_cow, scheme_cache.as_deref_mut());
                let context = nearest_theme_context(entity, &contexts, &scoped_theme.parents);
                let fallback = context.resolve(scheme, ripple.state_layer_token);
                let resolver = |token| context.resolve(scheme, token);
                let composed = stacked.composed_with_resolver(Some(theme), fallback, resolver);
                splash_color =
                    Some(stacked.layers_with_resolver(Some(theme), fallback, resolver)[2].0);
                // An explicit disc colour (a FAB's `splashColor`) wins over
                // the pressed layer: Flutter resolves the disc colour at
                // the press edge independently of the pressed highlight.
                if let Some(tint) = stacked.splash_tint {
                    splash_color = Some(tint);
                } else if let Some(token) = stacked.splash_token {
                    splash_color = Some(resolver(token));
                } else if stacked.plain_ink_well || stacked.splash_from_theme_ink {
                    // Plain `InkWell` discs paint the theme splash grey
                    // (`0x66C8C8C8` light), not the pressed highlight grey
                    // (`0x66BCBCBC`): Flutter resolves the disc colour from
                    // `ThemeData.splashColor` independently of the
                    // highlight (`ink_well.dart:1093-1096`,
                    // `theme_data.dart:500-502`).
                    splash_color = Some(theme.ink_colors().splash);
                }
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
                splash_color = Some(stacked.layers(None, Color::BLACK)[2].0);
                if let Some(tint) = stacked.splash_tint {
                    splash_color = Some(tint);
                } else if stacked.plain_ink_well || stacked.splash_from_theme_ink {
                    splash_color = Some(Md3InkColors::LIGHT.splash);
                }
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
            // Splash disc colour: the fade's pressed tint, resolved
            // against a pressed-only state (not the live hover/focus
            // tint the fading splash outlives).
            {
                let mut pressed_state = interaction.copied().unwrap_or_default();
                pressed_state.pressed = true;
                pressed_state.hovered = false;
                pressed_state.focused = false;
                pressed_state.dragged = false;
                pressed_state.disabled = false;
                splash_color = Some(
                    match fade.resolve_state_tint(&pressed_state, ripple.state_layer_token) {
                        Md3ResolvedStateTint::Color(color) => color,
                        Md3ResolvedStateTint::Token(token) => {
                            effective_theme.as_ref().map_or(Color::BLACK, |theme| {
                                let scheme = scheme_memo.scheme(theme, scheme_cache.as_deref_mut());
                                let context =
                                    nearest_theme_context(entity, &contexts, &scoped_theme.parents);
                                context.resolve(scheme, token)
                            })
                        }
                    },
                );
                // A plain `InkWell` fade without an explicit pressed
                // tint/token paints the theme splash grey as its disc
                // colour, like the stacked branch above
                // (`ink_well.dart:1093-1096`).
                if fade.plain_ink_well
                    && fade.pressed_tint.is_none()
                    && fade.pressed_token.is_none()
                    && fade.tint.is_none()
                {
                    splash_color = Some(
                        effective_theme
                            .as_ref()
                            .map_or(Md3InkColors::LIGHT.splash, |theme| {
                                theme.ink_colors().splash
                            }),
                    );
                }
            }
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

            let base_transition_secs = base
                .transition_secs
                .unwrap_or(HOVER_ELEVATION_TRANSITION_SECS);
            let transition_secs = if reduced_motion {
                reduced_secs(base_transition_secs)
            } else {
                base_transition_secs
            };
            // The level lives on the painted surface; the transition
            // itself stays on the root with the base binding.
            let paint_dp = if let Ok((_, _, _, Some(mut elevation), _, _)) =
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

            // A transparent `ThemeShadowColor` override (Flutter's
            // per-widget `Material.shadowColor`, e.g. flat chips)
            // suppresses the shadow entirely, exactly like the generic
            // elevation sync; a non-transparent override colours it.
            let shadow_override = palette_paints
                .get(elevation_entity)
                .ok()
                .and_then(|(_, _, _, _, _, override_color)| override_color.copied());
            if let Some(dp) = paint_dp
                && !shadow_override.is_some_and(ThemeShadowColor::is_transparent)
                && let Some(theme_cow) = effective_theme.as_ref()
            {
                // Paint the interpolated shadow in the same frame; the generic
                // elevation sync would otherwise observe the change a frame
                // later and snap to the target.
                {
                    let scheme = scheme_memo.scheme(theme_cow, scheme_cache.as_deref_mut());
                    let shadow_color = shadow_override.map_or_else(
                        || scheme.color(SemanticToken::Shadow),
                        ThemeShadowColor::color,
                    );
                    let expected = ElevationLevel::box_shadow_at_dp(dp, shadow_color);
                    if let Ok((_, _, _, _, Some(mut shadow), _)) =
                        palette_paints.get_mut(elevation_entity)
                        && *shadow != expected
                    {
                        *shadow = expected;
                    } else if palette_paints
                        .get(elevation_entity)
                        .is_ok_and(|(_, _, _, _, shadow, _)| shadow.is_none())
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
                if let Ok((Some(mut background), _, _, _, _, _)) = palette_paints.get_mut(target)
                    && background.0 != container
                {
                    background.0 = container;
                }
            }
            for target in content_targets {
                if let Ok((_, _, Some(mut text), _, _, _)) = palette_paints.get_mut(target)
                    && text.0 != content
                {
                    text.0 = content;
                }
            }
            for target in border_targets {
                if let Ok((_, Some(mut border_color), _, _, _, _)) = palette_paints.get_mut(target)
                {
                    let expected = BorderColor::all(border);
                    if *border_color != expected {
                        *border_color = expected;
                    }
                }
            }
            let palette_shadow_override = palette_paints
                .get(elevation_entity)
                .ok()
                .and_then(|(_, _, _, _, _, override_color)| override_color.copied());
            if tween_elevation
                && !palette_shadow_override.is_some_and(ThemeShadowColor::is_transparent)
                && let Some(theme_cow) = effective_theme.as_ref()
            {
                let scheme = scheme_memo.scheme(theme_cow, scheme_cache.as_deref_mut());
                let shadow_color = palette_shadow_override.map_or_else(
                    || scheme.color(SemanticToken::Shadow),
                    ThemeShadowColor::color,
                );
                let expected = ElevationLevel::box_shadow_at_dp(elevation_dp, shadow_color);
                if let Ok((_, _, _, _, Some(mut shadow), _)) =
                    palette_paints.get_mut(elevation_entity)
                    && *shadow != expected
                {
                    *shadow = expected;
                } else if elevation_dp > 0.0
                    && palette_paints
                        .get(elevation_entity)
                        .is_ok_and(|(_, _, _, _, shadow, _)| shadow.is_none())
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
            if let Some(fingerprint) = &idle_fingerprint {
                ripple_locals
                    .idle_fingerprints
                    .insert(entity, fingerprint.clone());
            }
            continue;
        };
        let node_id = node.id();
        let Some(theme_cow) = effective_theme.as_ref() else {
            if let Some(fingerprint) = &idle_fingerprint {
                ripple_locals
                    .idle_fingerprints
                    .insert(entity, fingerprint.clone());
            }
            continue;
        };
        let Some(materials) = materials.as_mut() else {
            if let Some(fingerprint) = &idle_fingerprint {
                ripple_locals
                    .idle_fingerprints
                    .insert(entity, fingerprint.clone());
            }
            continue;
        };

        let scheme = scheme_memo.scheme(theme_cow, scheme_cache.as_deref_mut());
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
        let (backdrop_rect_uniform, backdrop_rect_radii, backdrop_rect_color) =
            resolve_backdrop_rect(
                splash_parts
                    .get(paint_entity)
                    .ok()
                    .and_then(|parts| parts.2.copied()),
                paint_entity,
                &rects,
                |source| {
                    palette_paints
                        .get(source)
                        .ok()
                        .and_then(|(background, ..)| background.map(|background| background.0))
                },
            )
            .map_or(
                (Vec4::ZERO, Vec4::ZERO, LinearRgba::NONE),
                |(_, _, uniforms)| (uniforms.rect, uniforms.radii, uniforms.color),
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
        // Splash disc colour (RGB only; alpha rides `splash_alpha`):
        // the pressed layer/tint resolved above, falling back to the
        // state layer colour on the instant path.
        let splash_color = splash_color.map_or(state_layer_color, |color| {
            let mut linear = color.to_linear();
            linear.alpha = 1.0;
            linear
        });
        // Splash strength is the press-edge snapshot, deliberately not
        // the live state alpha: it must survive the whole fade-out at
        // the pressed value the press resolved to (Flutter fades the
        // resolved overlay colour itself).
        let (splash_alpha_part, sparkle_seed_part, _) =
            splash_parts.get(entity).unwrap_or((None, None, None));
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
        let physical_size = computed_nodes
            .get(paint_entity)
            .map_or(Vec2::ZERO, ComputedNode::size);
        let (splash_origin_px, splash_centre_px) = splash_press_point_physical(
            ripple.press_point.as_ref(),
            ripple.splash_origin(factory),
            physical_size,
            scale_factor,
        );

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
            && existing.splash_color == splash_color
            && existing.splash_origin_px == splash_origin_px
            && existing.splash_centre_px == splash_centre_px
            && existing.backdrop_rect == backdrop_rect_uniform
            && existing.backdrop_rect_radii == backdrop_rect_radii
            && existing.backdrop_rect_color == backdrop_rect_color
        {
            if let Some(fingerprint) = &idle_fingerprint {
                ripple_locals
                    .idle_fingerprints
                    .insert(entity, fingerprint.clone());
            }
            continue;
        }

        let Some(mut material) = materials.get_mut(node_id) else {
            if let Some(fingerprint) = &idle_fingerprint {
                ripple_locals
                    .idle_fingerprints
                    .insert(entity, fingerprint.clone());
            }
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
        material.splash_color = splash_color;
        material.splash_origin_px = splash_origin_px;
        material.splash_centre_px = splash_centre_px;
        material.backdrop_rect = backdrop_rect_uniform;
        material.backdrop_rect_radii = backdrop_rect_radii;
        material.backdrop_rect_color = backdrop_rect_color;
        drop(material);

        // Record the just-written uniforms so the next idle frame
        // recognises the asset as already painted (#250).
        if let Some(fingerprint) = &mut idle_fingerprint {
            fingerprint.material_bits = materials.get(node_id).map(material_bits);
            ripple_locals
                .idle_fingerprints
                .insert(entity, fingerprint.clone());
        }
    }

    // Drop snapshots of despawned ripples so the map stays bounded
    // by the live ripple count.
    ripple_locals
        .idle_fingerprints
        .retain(|&entity, _| ripples.get(entity).is_ok());
}

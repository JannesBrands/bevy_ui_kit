//! Ripple press/release observers (split from `systems.rs` for the
//! line limit).

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::deadline::{Md3PressDeadline, PressCompetitors};
use super::state::{
    FOCUS_STATE_ALPHA, HOVER_STATE_ALPHA, Md3RipplePaintTarget, Md3RipplePhase,
    Md3RipplePressPoint, Md3RippleSparkleSeed, Md3RippleSplashAlpha, Md3RippleState,
    Md3SplashFactory, PRESSED_STATE_ALPHA, sparkle_seed_for,
};
use super::systems::{resting_alpha, ripple_origin_from_contact};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::effects::highlights::{
    Md3MaxSplashes, Md3SplashChild, Md3StackedHighlights, splash_child_state,
};
use crate::effects::state_layer::{Md3StateLayerFade, PRESSED_STATE_FADE_SECS};
use crate::foundations::motion::reduced_secs;
use crate::foundations::theme::Md3Theme;
use crate::foundations::theme_scope::{ThemeScope, effective_theme_for_entity_opt};
use crate::foundations::theme_transition::Md3TransitionalTheme;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::lifecycle::{Add, Remove};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Has, Without};
use bevy::ecs::system::{Commands, Local, ParamSet, Query, Res, SystemParam};
use bevy::picking::Pickable;
use bevy::picking::events::PointerPress;
use bevy::picking::pointer::PointerId;
use bevy::ui::{ComputedNode, Node, PositionType, Pressed, UiGlobalTransform, Val};
use bevy_ui_foundation::{PointerSpace, TapSlopTracker};

/// Observer: a pointer press stamps the contact point as the splash
/// origin of the pressed surface.
///
/// Flutter creates every splash at the tap position
/// (`ink_well.dart:1093-1115` › `_createSplash`); the [`Pressed`]
/// observer below cannot see the contact point, so it starts the
/// ripple at the centre. The per-frame origin sync in the update
/// system repairs that from
/// [`Md3TouchGestureState`](crate::core::interaction::Md3TouchGestureState)
/// tracking, but only
/// while the press is still expanding and only on surfaces that carry
/// the gesture component — a fast tap (down and up between two frames)
/// and surfaces without gesture tracking (a list tile) kept the centre
/// origin for the whole splash. This observer stamps the origin
/// directly from the [`PointerPress`] contact, converted against the
/// paint node's laid-out rect (the [`Md3RipplePaintTarget`] when the
/// surface redirects its paint), so the first rendered splash frame
/// already expands from the finger. Only the press that starts a
/// splash stamps: secondary/tertiary buttons never start one here, and
/// a press landing while an earlier press is still held (expanding or
/// held phase with elapsed time — a second finger) must not move the
/// running splash's origin. A just-started splash (elapsed `0`, the
/// press observer may already have run in this same dispatch) still
/// counts as this press, as does one landing after release (fading
/// phase). Keyboard activation has no pointer press and keeps the
/// centre origin, as Flutter's `Offset` centre for intent-activated
/// splashes does (`ink_well.dart:1199-1203`).
pub fn on_md3_ripple_pointer_press(
    press: On<PointerPress>,
    space: PointerSpace,
    mut ripples: Query<(
        &mut Md3RippleState,
        Option<&Md3RipplePaintTarget>,
        Has<Md3Disabled>,
        Option<&Md3InteractionState>,
    )>,
    rects: Query<(&UiGlobalTransform, &ComputedNode)>,
    competitors: PressCompetitors,
    mut deadlines: Query<&mut Md3PressDeadline>,
) {
    let Ok((mut state, paint_target, disabled, interaction)) = ripples.get_mut(press.entity) else {
        return;
    };
    if disabled || interaction.is_some_and(|interaction| interaction.disabled) {
        return;
    }
    if press.button != bevy::picking::pointer::PointerButton::Primary {
        return;
    }
    if matches!(
        state.phase,
        Md3RipplePhase::Expanding | Md3RipplePhase::Held
    ) && state.press_elapsed_secs > 0.0
    {
        return;
    }
    if let Ok(mut deadline) = deadlines.get_mut(press.entity) {
        let touch = matches!(press.pointer.id, PointerId::Touch(_));
        let armed = touch && competitors.any(press.entity);
        let long_press = competitors.long_press(press.entity, touch);
        if (deadline.armed, deadline.long_press, deadline.lost) != (armed, long_press, false) {
            (deadline.armed, deadline.long_press, deadline.lost) = (armed, long_press, false);
        }
    }
    let paint_entity = paint_target.map_or(press.entity, |target| target.0);
    let Ok((transform, computed)) = rects.get(paint_entity) else {
        return;
    };
    if let Some(origin) =
        ripple_origin_from_contact(space.to_dp(press.pointer.position), transform, computed)
    {
        state.ripple_origin = origin;
        // Absolute press point for the sparkle centre tween: logical
        // pixels from the paint node's top-left, immune to later
        // resizes of the paint node (a closing chip drawer).
        let logical_size = computed.size() * computed.inverse_scale_factor;
        state.press_point = Some(Md3RipplePressPoint::new(
            origin * logical_size,
            logical_size * 0.5,
        ));
    }
}

/// Press-edge splash strength (the `Md3RippleSplashAlpha` snapshot):
/// an explicit stacked splash-alpha override wins, then plain surfaces
/// read Flutter's `ThemeData.splashColor` alpha (`theme_data.dart:502`,
/// `ink_well.dart:1095`), and every other surface keeps the resolved
/// pressed overlay alpha of its fade.
fn pressed_splash_alpha(
    stacked: Option<&Md3StackedHighlights>,
    fade: Option<&Md3StateLayerFade>,
    theme: Option<&Md3Theme>,
) -> f32 {
    Md3RippleSplashAlpha::new(match (stacked, theme) {
        (Some(stacked), _) if stacked.splash_alpha.is_some() => {
            stacked.splash_alpha.unwrap_or(PRESSED_STATE_ALPHA)
        }
        (Some(stacked), Some(theme)) if stacked.plain_ink_well || stacked.splash_from_theme_ink => {
            theme.ink_colors().splash.to_srgba().alpha
        }
        (_, Some(theme)) if fade.is_some_and(|fade| fade.plain_ink_well) => {
            theme.ink_colors().splash.to_srgba().alpha
        }
        _ => fade.map_or(PRESSED_STATE_ALPHA, |fade| fade.pressed_alpha),
    })
    .0
}

/// Starts the splash and the pressed layer of one press.
#[derive(SystemParam)]
pub struct SplashStarter<'w, 's> {
    theme: Option<Res<'w, Md3Theme>>,
    transitional: Option<Res<'w, Md3TransitionalTheme>>,
    scopes: Query<'w, 's, &'static ThemeScope>,
    parents: Query<'w, 's, &'static ChildOf>,
    commands: Commands<'w, 's>,
    press_counter: Local<'s, u32>,
    children_of: Query<'w, 's, &'static Children>,
    splash_children: Query<'w, 's, &'static Md3SplashChild>,
    ripples: Query<
        'w,
        's,
        (
            &'static mut Md3RippleState,
            Option<&'static Md3InteractionState>,
            Has<Md3Disabled>,
            Option<&'static mut Md3StateLayerFade>,
            Option<&'static Md3MaxSplashes>,
            Option<&'static Md3StackedHighlights>,
            Option<&'static Md3SplashFactory>,
        ),
        Without<Md3SplashChild>,
    >,
}

impl SplashStarter<'_, '_> {
    pub(super) fn start(&mut self, entity: Entity) {
        let Self {
            theme,
            transitional,
            scopes,
            parents,
            commands,
            press_counter,
            children_of,
            splash_children,
            ripples,
        } = self;
        let press_counter: &mut u32 = press_counter;
        let Ok((mut state, interaction, disabled, fade, max_splashes, stacked, factory)) =
            ripples.get_mut(entity)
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
            entity,
            scopes,
            parents,
            transitional.as_deref(),
            theme.as_deref(),
        );
        let origin = state.ripple_origin;
        let current = fade.as_ref().map_or(state.state_alpha, |fade| fade.alpha());
        let pressed_target =
            pressed_splash_alpha(stacked, fade.as_deref(), effective_theme.as_ref());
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
        let existing_children = children_of.get(entity).map_or(0, |children| {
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
            let seed = sparkle_seed_for(entity, counter);
            let factory = factory.copied().or_else(|| {
                effective_theme
                    .as_ref()
                    .and_then(|theme| theme.splash_factory)
            });
            commands.entity(entity).with_children(|parent| {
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
        commands.entity(entity).insert((
            Md3RippleSplashAlpha(pressed_target),
            Md3RippleSparkleSeed(sparkle_seed_for(entity, counter)),
        ));
        if let Some(mut fade) = fade {
            fade.retarget(current, pressed_target, true, fade_duration);
            state.state_alpha = pressed_target;
        }
    }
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
    mut deadlines: Query<&mut Md3PressDeadline>,
    mut starter: SplashStarter,
) {
    // A contested press waits for its deadline (see `deadline`).
    if let Ok(mut deadline) = deadlines.get_mut(pressed.entity)
        && deadline.armed
    {
        deadline.armed = false;
        deadline.waiting = true;
        deadline.elapsed_secs = 0.0;
        return;
    }
    starter.start(pressed.entity);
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
    mut deadlines: Query<(&mut Md3PressDeadline, Option<&TapSlopTracker>)>,
    mut params: ParamSet<(
        SplashStarter,
        (
            Query<(&Md3SplashChild, &mut Md3RippleState)>,
            Query<
                (
                    &mut Md3RippleState,
                    Option<&Md3InteractionState>,
                    Option<&mut Md3StateLayerFade>,
                ),
                Without<Md3SplashChild>,
            >,
        ),
    )>,
) {
    if let Ok((mut deadline, slop)) = deadlines.get_mut(released.entity)
        && deadline.waiting
    {
        deadline.waiting = false;
        if slop.is_some_and(|slop| slop.exceeded) {
            return;
        }
        params.p0().start(released.entity);
    }
    let (mut splash_children, mut ripples) = params.p1();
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

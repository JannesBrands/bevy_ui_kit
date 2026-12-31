//! Shared keyboard-activation pressed highlight for ink surfaces.
//!
//! Flutter's `InkResponse.activateOnIntent` (`material/ink_well.dart:882-899`)
//! starts a confirmed splash at the surface centre, raises
//! `WidgetState.pressed` (which also re-resolves the surface's per-state
//! colours and elevation, `button_style_button.dart` › `statesController`),
//! and clears the pressed highlight after the 100 ms activation duration
//! (`ink_well.dart:863`). This observer applies that behaviour once for
//! every ripple surface instead of per widget: an entity carrying a
//! [`Md3RippleState`](crate::effects::ripple::Md3RippleState) gets the
//! centred splash, and one also carrying a [`Md3InteractionState`] gets
//! the pressed flag and the clearing timer. Toggleables (checkbox, switch, radio) carry no
//! ripple state: Flutter's `ToggleableStateMixin._handleTap`
//! (`widgets/toggleable.dart:242-256`) only toggles the value and never
//! starts the radial reaction or a pressed state (its `states` getter at
//! `toggleable.dart:302-310` excludes `WidgetState.pressed`), so they are
//! untouched here.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are reached through the a11y facade"
)]

use super::focus::Md3KeyboardActivated;
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::effects::highlights::Md3SplashChild;
use crate::effects::ripple::Md3RippleState;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Vec2;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::Component;
use bevy::time::Time;
use bevy::ui::Pressed;

/// How long a keyboard activation keeps the pressed highlight painted
/// (Flutter's `_activationDuration`, `ink_well.dart:863`).
pub(crate) const KEYBOARD_PRESS_SECS: f32 = 0.100;

/// Remaining keyboard-press highlight time for one ink surface.
///
/// Present only while the highlight runs: the tick system visits just
/// the entities carrying it, so resting surfaces cost nothing.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3KeyboardPress {
    /// Seconds left before the keyboard pressed highlight clears.
    pub(super) remaining_secs: f32,
}

/// Starts the centred splash and the 100 ms pressed highlight for a
/// keyboard activation on an ink surface.
///
/// Mirrors `activateOnIntent` (`ink_well.dart:882-899`): a second
/// activation cancels the previous timer (the insert replaces the
/// component) and restarts it, while the pressed flag simply stays
/// raised. Disabled surfaces and splash-only children are skipped.
pub(crate) fn on_md3_keyboard_activated_press(
    activated: On<Md3KeyboardActivated>,
    mut commands: Commands<'_, '_>,
    mut surfaces: Query<(
        &mut Md3RippleState,
        Option<&mut Md3InteractionState>,
        Has<Md3Disabled>,
        Has<Md3SplashChild>,
    )>,
) {
    let Ok((mut ripple, interaction, disabled, splash_child)) = surfaces.get_mut(activated.entity)
    else {
        return;
    };
    let interaction_disabled = interaction.as_deref().is_some_and(|state| state.disabled);
    if disabled || splash_child || interaction_disabled {
        return;
    }
    ripple.start_confirmed(Vec2::splat(0.5));
    let Some(mut interaction) = interaction else {
        return;
    };
    if !interaction.pressed {
        interaction.pressed = true;
    }
    commands.entity(activated.entity).insert(Md3KeyboardPress {
        remaining_secs: KEYBOARD_PRESS_SECS,
    });
}

/// Clears the keyboard pressed highlight when its activation duration
/// elapses, the surface is disabled, or a pointer press that started
/// meanwhile owns the pressed flag instead.
///
/// Runs only while a timer component is present. A pointer still down
/// at expiry (the `Pressed` marker or a pressed picking state) keeps
/// `pressed` raised: the pointer pipeline clears it on release. The
/// touch gesture is not consulted: the ripple runtime derives its
/// active flag from `pressed` itself, so it cannot distinguish the
/// keyboard press from a pointer one. Focus loss does not clear early, matching
/// Flutter: `handleFocusUpdate` (`ink_well.dart:1153-1162`) never
/// touches the pressed highlight, so it still clears at the deadline.
/// Despawn needs no handling: the timer and the flag die together.
pub(crate) fn tick_md3_keyboard_press_system(
    time: Option<Res<Time>>,
    mut commands: Commands<'_, '_>,
    mut presses: Query<(
        Entity,
        &mut Md3KeyboardPress,
        Option<&mut Md3InteractionState>,
        Has<Md3Disabled>,
        Has<Pressed>,
        Option<&PickingInteraction>,
    )>,
) {
    let delta = time.as_deref().map_or(0.0, Time::delta_secs);
    let step = if delta.is_finite() && delta > 0.0 {
        delta
    } else {
        0.0
    };
    for (entity, mut press, mut interaction, disabled_marker, pointer_marker, picking) in
        &mut presses
    {
        press.remaining_secs -= step;
        let disabled =
            disabled_marker || interaction.as_deref().is_some_and(|state| state.disabled);
        if !disabled && press.remaining_secs > 0.0 {
            continue;
        }
        let pointer_down = pointer_marker
            || picking.is_some_and(|picking| *picking == PickingInteraction::Pressed);
        if press.remaining_secs <= 0.0 && !disabled && pointer_down {
            commands.entity(entity).remove::<Md3KeyboardPress>();
            continue;
        }
        if let Some(interaction) = interaction.as_deref_mut()
            && interaction.pressed
        {
            interaction.pressed = false;
        }
        commands.entity(entity).remove::<Md3KeyboardPress>();
    }
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "test setup spawns a real ink surface and reads its components back"
)]
mod tests {
    use super::{
        KEYBOARD_PRESS_SECS, Md3KeyboardPress, on_md3_keyboard_activated_press,
        tick_md3_keyboard_press_system,
    };
    use crate::core::a11y::Md3KeyboardActivated;
    use crate::core::interaction::Md3InteractionState;
    use crate::effects::ripple::Md3RippleState;
    use crate::foundations::color::SemanticToken;
    use bevy::app::App;
    use bevy::prelude::Update;
    use bevy::time::{Time, TimeUpdateStrategy};
    use std::time::Duration;

    /// Builds an app with one ink surface (ripple + interaction) and the
    /// shared observer/tick registered exactly as `Md3A11yPlugin` does.
    fn surface_app() -> (App, bevy::ecs::entity::Entity) {
        let mut app = App::new();
        app.add_plugins(bevy::prelude::MinimalPlugins);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        app.add_observer(on_md3_keyboard_activated_press);
        app.add_systems(Update, tick_md3_keyboard_press_system);
        let entity = app
            .world_mut()
            .spawn((
                Md3RippleState::new(SemanticToken::Surface),
                Md3InteractionState::new(),
            ))
            .id();
        (app, entity)
    }

    fn tick_ms(app: &mut App, millis: u64) {
        app.world_mut()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                millis,
            )));
        app.update();
        app.world_mut()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    }

    fn pressed(app: &App, entity: bevy::ecs::entity::Entity) -> bool {
        app.world()
            .get::<Md3InteractionState>(entity)
            .expect("interaction state")
            .pressed
    }

    #[test]
    fn activation_raises_pressed_and_clears_at_the_deadline() {
        let (mut app, entity) = surface_app();
        app.world_mut().trigger(Md3KeyboardActivated { entity });
        app.update();
        assert!(pressed(&app, entity), "activation raises pressed");
        assert!(
            app.world().get::<Md3KeyboardPress>(entity).is_some(),
            "the timer is armed"
        );
        assert_eq!(
            app.world()
                .get::<Md3RippleState>(entity)
                .expect("ripple state")
                .ripple_origin,
            bevy::math::Vec2::splat(0.5),
            "the splash starts centred"
        );
        tick_ms(&mut app, 50);
        assert!(pressed(&app, entity), "still pressed halfway");
        tick_ms(&mut app, 60);
        assert!(!pressed(&app, entity), "clears after 100 ms");
        assert!(
            app.world().get::<Md3KeyboardPress>(entity).is_none(),
            "the timer is removed"
        );
    }

    #[test]
    fn activation_duration_matches_flutter() {
        assert_eq!(KEYBOARD_PRESS_SECS.to_bits(), 0.1f32.to_bits());
    }

    #[test]
    fn second_activation_restarts_the_timer() {
        let (mut app, entity) = surface_app();
        app.world_mut().trigger(Md3KeyboardActivated { entity });
        app.update();
        tick_ms(&mut app, 80);
        app.world_mut().trigger(Md3KeyboardActivated { entity });
        app.update();
        tick_ms(&mut app, 80);
        assert!(
            pressed(&app, entity),
            "80 ms after the second activation the highlight persists (Flutter cancels and re-arms the timer)"
        );
        tick_ms(&mut app, 30);
        assert!(
            !pressed(&app, entity),
            "clears 100 ms after the last activation"
        );
    }

    #[test]
    fn disabling_clears_the_highlight_without_waiting() {
        let (mut app, entity) = surface_app();
        app.world_mut().trigger(Md3KeyboardActivated { entity });
        app.update();
        assert!(pressed(&app, entity));
        app.world_mut()
            .get_mut::<Md3InteractionState>(entity)
            .expect("interaction state")
            .disabled = true;
        app.update();
        assert!(
            !pressed(&app, entity),
            "a disabled surface does not keep the pressed highlight"
        );
        assert!(app.world().get::<Md3KeyboardPress>(entity).is_none());
    }

    #[test]
    fn activation_on_a_disabled_surface_is_ignored() {
        let (mut app, entity) = surface_app();
        app.world_mut()
            .get_mut::<Md3InteractionState>(entity)
            .expect("interaction state")
            .disabled = true;
        app.world_mut().trigger(Md3KeyboardActivated { entity });
        app.update();
        assert!(!pressed(&app, entity));
        assert!(app.world().get::<Md3KeyboardPress>(entity).is_none());
    }

    #[test]
    fn pointer_press_meanwhile_owns_the_flag_past_the_deadline() {
        let (mut app, entity) = surface_app();
        app.world_mut().trigger(Md3KeyboardActivated { entity });
        app.update();
        // A pointer press lands meanwhile (the marker the ripple
        // runtime reads as the live press).
        app.world_mut().entity_mut(entity).insert(bevy::ui::Pressed);
        tick_ms(&mut app, 150);
        assert!(
            pressed(&app, entity),
            "the timer must not end a pointer press that started meanwhile"
        );
        assert!(
            app.world().get::<Md3KeyboardPress>(entity).is_none(),
            "the keyboard timer is spent even though the pointer owns the flag"
        );
        // The pointer pipeline clears the flag on release.
        app.world_mut()
            .entity_mut(entity)
            .remove::<bevy::ui::Pressed>();
        app.world_mut()
            .get_mut::<Md3InteractionState>(entity)
            .expect("interaction state")
            .pressed = false;
        assert!(!pressed(&app, entity));
    }

    #[test]
    fn settled_surface_is_not_marked_changed() {
        let (mut app, entity) = surface_app();
        app.world_mut().trigger(Md3KeyboardActivated { entity });
        app.update();
        tick_ms(&mut app, 150);
        assert!(!pressed(&app, entity));
        let ticks = |app: &App| {
            app.world()
                .entity(entity)
                .get_change_ticks::<Md3InteractionState>()
                .expect("interaction ticks")
                .changed
                .get()
        };
        let settled = ticks(&app);
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(ticks(&app), settled, "no idle writes at rest");
    }

    #[test]
    fn despawn_with_a_running_timer_leaves_other_surfaces_alone() {
        let (mut app, entity) = surface_app();
        let other = app
            .world_mut()
            .spawn((
                Md3RippleState::new(SemanticToken::Surface),
                Md3InteractionState::new(),
            ))
            .id();
        app.world_mut().trigger(Md3KeyboardActivated { entity });
        app.world_mut()
            .trigger(Md3KeyboardActivated { entity: other });
        app.update();
        assert!(pressed(&app, other));
        app.world_mut().despawn(entity);
        tick_ms(&mut app, 150);
        assert!(!pressed(&app, other), "the survivor still clears on time");
        let _ = app.world().resource::<Time>();
    }
}

//! Material Design 3 state-layer and radial-ripple effect.
//!
//! [`Md3RippleState`] is the headless-friendly, observer-driven data model:
//! inserting `Pressed` starts a ripple, removing it settles the state layer,
//! and a per-frame system advances the animation. [`Md3RippleMaterial`] is the
//! optional GPU representation and only exists when the host application has a
//! renderer.
//!
//! Every system that touches the material takes
//! `Option<ResMut<Assets<Md3RippleMaterial>>>`, so `MinimalPlugins` CI runs
//! never panic or require a GPU. The
//! [`UiMaterialPlugin`](bevy::ui_render::prelude::UiMaterialPlugin) itself is
//! registered by [`Md3CorePlugin`](crate::Md3CorePlugin) only when
//! [`RenderPlugin`](bevy::render::RenderPlugin) is present.
//!
//! `Pressed` is the component inserted by `bevy_ui_widgets` while a button is
//! held down. The shader renders the widget base colour, the state-layer tint,
//! an aspect-correct ripple, and an asymmetric four-corner rounded mask.
//!
//! Interop note: `corner_radii_px` is a `Vec4`, matching the `vec4<f32>`
//! field in the WGSL uniform. Using `[f32; 4]` would place the field at a
//! 4-byte alignment and silently mismatch the shader layout.
//!
//! The radii the material carries are physical pixels: the systems scale the
//! logical radii stored on [`Md3RippleState`] by the paint node's
//! `1 / inverse_scale_factor` (see [`physical_corner_radii`]), while the
//! shader scales Flutter's logical `+5` overshoot by the matching
//! `scale_factor` uniform ([`ripple_scale_factor`]).

mod attach;
mod deadline;
mod elevation;
mod idle;
mod material;
mod observers;
mod state;
mod systems;
mod wake;

pub use attach::attach_md3_ripple_materials_system;
pub use deadline::{
    Md3PressDeadline, advance_md3_press_deadlines_system, on_md3_press_lost_to_long_press,
};
pub use elevation::{
    HOVER_ELEVATION_EASING, HOVER_ELEVATION_TRANSITION_SECS, Md3ElevationTransition,
};
pub use idle::RippleUpdateLocals;
pub use material::{
    MD3_RIPPLE_WGSL, Md3RippleMaterial, Md3RippleShaderHandle, register_md3_ripple_shader,
};
pub use observers::{on_md3_ripple_pointer_press, on_md3_ripple_pressed, on_md3_ripple_released};
pub use state::{
    DEFAULT_CORNER_RADIUS_PX, DRAGGED_STATE_ALPHA, FOCUS_STATE_ALPHA, HOVER_STATE_ALPHA,
    Md3RippleBackdropRect, Md3RipplePaintTarget, Md3RipplePhase, Md3RipplePressPoint,
    Md3RippleSparkleSeed, Md3RippleSplashAlpha, Md3RippleState, Md3SplashFactory,
    PRESSED_STATE_ALPHA, RIPPLE_EASE_CURVE, RIPPLE_FADE_IN_SECS, RIPPLE_FADE_OUT_CANCEL_SECS,
    RIPPLE_FADE_OUT_CONFIRM_SECS, RIPPLE_FADE_OUT_INTERVAL_START, RIPPLE_FINAL_RADIUS_OVERSHOOT_PX,
    RIPPLE_HELD_PROGRESS, RIPPLE_INITIAL_RADIUS_FRACTION, RIPPLE_RADIUS_SECS,
    RIPPLE_UNCONFIRMED_RADIUS_SECS, SPARKLE_ALPHA_FADE_IN_END, SPARKLE_ALPHA_FADE_OUT_START,
    SPARKLE_ANIMATION_SECS, SPARKLE_CONSTANT_SEED, SPARKLE_FAST_OUT_SLOW_IN,
    SPARKLE_NOISE_ALPHA_FADE_IN_END, SPARKLE_NOISE_ALPHA_FADE_OUT_START,
    SPARKLE_RADIUS_RAMP_FRACTION, SPARKLE_TARGET_RADIUS_MULTIPLIER, physical_corner_radii,
    physical_final_radius_overshoot_px, ripple_scale_factor,
};
pub(crate) use systems::advance_md3_touch_long_press;
pub use systems::update_md3_ripple_materials_system;
pub use wake::{Md3RippleAsleep, Md3RippleMaterialSelfWrites, wake_md3_ripples_system};

#[cfg(test)]
mod tests {
    use super::{
        HOVER_ELEVATION_TRANSITION_SECS, Md3ElevationTransition, Md3RippleMaterial, Md3RippleState,
        PRESSED_STATE_ALPHA,
    };
    use crate::foundations::color::SemanticToken;
    use bevy::math::Vec2;

    #[test]
    fn press_release_and_advance_follow_the_data_model() {
        use super::{
            Md3RipplePhase, RIPPLE_FADE_IN_SECS, RIPPLE_FADE_OUT_CONFIRM_SECS,
            RIPPLE_HELD_PROGRESS, RIPPLE_UNCONFIRMED_RADIUS_SECS,
        };
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        assert_eq!(state.ripple_progress, 1.0);
        assert_eq!(state.phase, Md3RipplePhase::Idle);
        assert_eq!(state.ripple_alpha(), 0.0);

        state.press(Vec2::new(0.25, 0.75));
        assert_eq!(state.state_alpha.to_bits(), PRESSED_STATE_ALPHA.to_bits());
        assert_eq!(state.ripple_origin, Vec2::new(0.25, 0.75));
        assert_eq!(state.ripple_progress, 0.0);
        assert_eq!(state.phase, Md3RipplePhase::Expanding);

        // Half-way through the 75 ms fade-in the ripple is half visible.
        state.advance(RIPPLE_FADE_IN_SECS / 2.0);
        assert!(
            (state.fade_in_alpha() - 0.5).abs() < 1.0e-6,
            "{}",
            state.fade_in_alpha()
        );
        assert!(state.is_visible());

        // The unconfirmed radius eases out over the 1 s crawl
        // (`Curves.ease`, `ink_ripple.dart:19,152`), then the held ripple
        // persists instead of draining to completion.
        state.advance(RIPPLE_UNCONFIRMED_RADIUS_SECS);
        assert_eq!(state.phase, Md3RipplePhase::Held);
        assert_eq!(state.radius_progress(), 1.0);
        assert!((state.ripple_progress - RIPPLE_HELD_PROGRESS).abs() < 1.0e-6);
        assert_eq!(state.ripple_alpha(), 1.0);
        // Beyond the legacy 350 ms single-sweep budget: a held ripple
        // persists.
        state.advance(0.35);
        assert_eq!(state.phase, Md3RipplePhase::Held);
        assert!((state.ripple_progress - RIPPLE_HELD_PROGRESS).abs() < 1.0e-6);

        // Confirm: 375 ms fade-out, still visible half-way through. The
        // radius rests at the held park for the whole fade-out (Flutter's
        // tween ends at `target + 5`, `ink_ripple.dart:158`; only the
        // alpha drains) — the previous linear sweep to `1.0` read 0.75
        // here and painted a disc ~50 % past Flutter's final radius.
        state.release();
        assert_eq!(state.state_alpha, 0.0);
        assert_eq!(state.phase, Md3RipplePhase::FadingOutConfirmed);
        assert!(state.confirmed);
        state.advance(RIPPLE_FADE_OUT_CONFIRM_SECS / 2.0);
        assert!(state.ripple_alpha() > 0.0, "{}", state.ripple_alpha());
        assert!((state.ripple_progress - RIPPLE_HELD_PROGRESS).abs() < 1.0e-6);
        assert_eq!(state.justified_ripple_origin(), Vec2::splat(0.5));

        state.advance(RIPPLE_FADE_OUT_CONFIRM_SECS);
        assert_eq!(state.phase, Md3RipplePhase::Idle);
        assert_eq!(state.ripple_progress, 1.0);
        assert_eq!(state.ripple_alpha(), 0.0);
        assert!(!state.confirmed, "flags reset when the ripple settles");
    }

    #[test]
    fn cancelled_ripple_fades_out_over_75ms() {
        use super::{Md3RipplePhase, RIPPLE_FADE_OUT_CANCEL_SECS};
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::splat(0.5));
        state.advance(0.3);
        // 300 ms into the 1 s unconfirmed crawl the ripple is still
        // expanding (the fade-in completed long ago, so the cancel presets
        // the fade-out controller to 0, `ink_ripple.dart:213`).
        assert_eq!(state.phase, Md3RipplePhase::Expanding);

        state.cancel();
        assert_eq!(state.phase, Md3RipplePhase::FadingOutCancelled);
        assert!(state.cancelled);
        assert!(!state.confirmed);

        // The same `Interval(0.6, 1.0)` tween as the confirmed fade-out
        // (`ink_ripple.dart:193-195`) runs over the explicit 75 ms cancel
        // simulation (`ink_ripple.dart:216`): the alpha stays full for
        // the first 45 ms...
        state.advance(RIPPLE_FADE_OUT_CANCEL_SECS / 2.0);
        assert_eq!(state.ripple_alpha(), 1.0);
        // The radius does not sweep with the cancel fade: it stays on
        // the `1 s` crawl (`ease(0.3375)`, shader progress ≈0.35) where
        // the previous fade sweep read ≈0.66 toward `1.0`.
        assert!(
            state.ripple_progress < 0.4,
            "cancel radius at 37.5 ms: {}",
            state.ripple_progress
        );
        // ...and drains over the last 30 ms, reaching half at 60 ms.
        state.advance(0.0225);
        assert!(
            (state.ripple_alpha() - 0.5).abs() < 1.0e-3,
            "{}",
            state.ripple_alpha()
        );
        state.advance(RIPPLE_FADE_OUT_CANCEL_SECS);
        assert_eq!(state.phase, Md3RipplePhase::Idle);
        assert_eq!(state.ripple_progress, 1.0);
    }

    #[test]
    fn fade_in_completes_before_the_radius_growth() {
        use super::{Md3RipplePhase, Md3SplashFactory, RIPPLE_FADE_IN_SECS, RIPPLE_HELD_PROGRESS};
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::splat(0.5));

        // `75 ms` fade-in (`ink_ripple.dart:20`) completes while the
        // `1 s` unconfirmed `Curves.ease` radius crawl
        // (`ink_ripple.dart:19,152`) is still near its 30 % begin: alpha
        // and radius are separate clocks now, not fractions of one shader
        // progress. Flutter's eased tween fraction at 75 ms is
        // `ease(0.075) ≈ 0.06` (previously pinned against the wrong
        // 225 ms clock, which read ≈0.57 here).
        state.advance(RIPPLE_FADE_IN_SECS);
        assert_eq!(state.fade_in_alpha(), 1.0);
        assert_eq!(
            state.alpha_progress(Md3SplashFactory::InkRipple),
            1.0,
            "alpha uniform is already full at 75 ms"
        );
        let radius = state.radius_progress_for(Md3SplashFactory::InkRipple);
        assert!(
            (0.04..0.08).contains(&radius),
            "radius ease at 75 ms: {radius}"
        );
        // Shader progress maps the tween onto the park from its 30 %
        // begin: 0.5 * (0.3 + 0.7 * 0.06) ≈ 0.17.
        assert!(
            (0.16..0.18).contains(&state.ripple_progress),
            "shader progress at 75 ms: {}",
            state.ripple_progress
        );
        assert!(
            state.ripple_progress < RIPPLE_HELD_PROGRESS,
            "radius uniform {}",
            state.ripple_progress
        );
        assert_eq!(state.phase, Md3RipplePhase::Expanding);
    }

    #[test]
    fn unconfirmed_radius_crawls_over_one_second_from_thirty_percent() {
        use super::{Md3RipplePhase, RIPPLE_HELD_PROGRESS};
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::splat(0.5));

        // `ink_ripple.dart:157-158`: the radius tween begins at 30 % of
        // the target radius, so the first frame already sits at
        // 0.5 * (0.3 + 0.7 * ease(0.05)) ≈ 0.16 of the shader max radius
        // while the fade-in is still running.
        state.advance(0.05);
        let radius = state.radius_progress();
        assert!((0.02..0.045).contains(&radius), "ease at 50 ms: {radius}");
        assert!(
            (0.15..0.17).contains(&state.ripple_progress),
            "shader progress at 50 ms: {}",
            state.ripple_progress
        );

        // 100 ms: ease(0.1) ≈ 0.095 — the old 225 ms clock read 0.74 here,
        // which is why the Bevy ripple visibly outran Flutter's.
        state.advance(0.05);
        let radius = state.radius_progress();
        assert!((0.08..0.11).contains(&radius), "ease at 100 ms: {radius}");
        assert!(
            (0.17..0.20).contains(&state.ripple_progress),
            "shader progress at 100 ms: {}",
            state.ripple_progress
        );

        // 225 ms is not the park any more: ease(0.225) ≈ 0.35, still
        // expanding.
        state.advance(0.125);
        let radius = state.radius_progress();
        assert!((0.33..0.38).contains(&radius), "ease at 225 ms: {radius}");
        assert!(
            (0.26..0.29).contains(&state.ripple_progress),
            "shader progress at 225 ms: {}",
            state.ripple_progress
        );
        assert_eq!(state.phase, Md3RipplePhase::Expanding);

        // 500 ms: ease(0.5) ≈ 0.80, still expanding.
        state.advance(0.275);
        let radius = state.radius_progress();
        assert!((0.78..0.83).contains(&radius), "ease at 500 ms: {radius}");
        assert_eq!(state.phase, Md3RipplePhase::Expanding);

        // The crawl completes at 1 s (`_kUnconfirmedRippleDuration`) and
        // only then parks (0.51 s keeps the float sum safely past 1.0).
        state.advance(0.51);
        assert_eq!(state.radius_progress(), 1.0);
        assert_eq!(state.phase, Md3RipplePhase::Held);
        assert!((state.ripple_progress - RIPPLE_HELD_PROGRESS).abs() < 1.0e-6);
        state.advance(0.5);
        assert_eq!(state.phase, Md3RipplePhase::Held);
        assert!((state.ripple_progress - RIPPLE_HELD_PROGRESS).abs() < 1.0e-6);
    }

    #[test]
    fn confirmed_radius_completes_over_the_remaining_225ms_fraction() {
        use super::Md3RipplePhase;
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::splat(0.5));
        state.advance(0.1);
        let before = state.radius_progress();
        assert!(
            (0.08..0.11).contains(&before),
            "ease at press+100 ms: {before}"
        );

        // `confirm()` (`ink_ripple.dart:199-201`) swaps the controller
        // duration to 225 ms and forwards from the current value 0.1, so
        // the value completes after (1 - 0.1) * 225 ms = 202.5 ms at the
        // 1/225 ms-per-second rate (`animation_controller.dart:660-666`).
        state.release();
        state.advance(0.1);
        let mid = state.radius_progress();
        assert!(
            (0.82..0.87).contains(&mid),
            "ease 100 ms after confirm: {mid}"
        );
        assert_eq!(state.ripple_alpha(), 1.0, "fade-out interval not reached");

        state.advance(0.103);
        assert_eq!(
            state.radius_progress(),
            1.0,
            "radius completes 202.5 ms after the confirm"
        );
        assert_eq!(state.phase, Md3RipplePhase::FadingOutConfirmed);
        assert_eq!(state.ripple_alpha(), 1.0);
    }

    #[test]
    fn cancelled_mid_fade_in_snaps_to_the_preset_interval_alpha() {
        use super::{Md3RipplePhase, RIPPLE_FADE_OUT_CANCEL_SECS};
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::splat(0.5));
        state.advance(0.0375);
        assert!((state.fade_in_alpha() - 0.5).abs() < 1.0e-3);

        state.cancel();
        // `ink_ripple.dart:209-216`: `cancel()` stops the fade-in
        // controller and presets the fade-out controller to
        // 1 - 0.5 = 0.5, whose `Interval(0.6, 1.0)` value is still 0, so
        // the painted alpha snaps to full before draining.
        assert!(
            (state.fade_in_alpha() - 0.5).abs() < 1.0e-3,
            "fade-in frozen"
        );
        assert_eq!(state.ripple_alpha(), 1.0);

        // 30 ms into the explicit 75 ms simulation the controller reads
        // 0.5 + 0.5 * 0.4 = 0.7, i.e. a quarter through the interval.
        state.advance(0.03);
        let mid = state.ripple_alpha();
        assert!((mid - 0.75).abs() < 1.0e-3, "cancel alpha at 30 ms: {mid}");

        state.advance(RIPPLE_FADE_OUT_CANCEL_SECS);
        assert_eq!(state.phase, Md3RipplePhase::Idle);
        assert_eq!(state.ripple_alpha(), 0.0);
    }

    #[test]
    fn confirmed_fade_out_holds_for_the_interval_then_drains() {
        use super::{Md3RipplePhase, RIPPLE_FADE_OUT_CONFIRM_SECS, RIPPLE_RADIUS_SECS};
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::splat(0.5));
        state.advance(0.3);
        assert_eq!(state.phase, Md3RipplePhase::Expanding);

        state.release();
        // Flutter drives the 375 ms fade-out through
        // `Interval(225 / 375, 1.0)` (`ink_ripple.dart:26,193-195`), so the
        // alpha stays full for the first 225 ms after release...
        state.advance(RIPPLE_RADIUS_SECS - 0.025);
        assert_eq!(state.ripple_alpha(), 1.0);
        // ...then drains linearly over the remaining 150 ms.
        state.advance(0.1);
        let mid = state.ripple_alpha();
        assert!((mid - 0.5).abs() < 1.0e-3, "mid drain at 300 ms: {mid}");
        state.advance(RIPPLE_FADE_OUT_CONFIRM_SECS);
        assert_eq!(state.phase, Md3RipplePhase::Idle);
        assert_eq!(state.ripple_alpha(), 0.0);
    }

    #[test]
    fn centre_justification_follows_the_eased_radius_progress() {
        use super::Md3RipplePhase;
        // `ink_ripple.dart:240-244`: the splash centre is
        // `Offset.lerp(press, box_centre, Curves.ease(controller.value))`
        // — the same eased fraction that drives the radius tween — so a
        // still-held splash migrates from the press point to the box
        // centre over the `1 s` crawl instead of staying at the tap.
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::new(0.25, 0.25));
        assert_eq!(state.justified_ripple_origin(), Vec2::new(0.25, 0.25));

        state.advance(0.1);
        let at_100ms = state.justified_ripple_origin();
        assert!(
            (0.27..0.28).contains(&at_100ms.x) && (0.27..0.28).contains(&at_100ms.y),
            "justified centre at 100 ms: {at_100ms:?} (ease(0.1) ≈ 0.095)"
        );

        state.advance(0.3);
        let at_400ms = state.justified_ripple_origin();
        assert!(
            (0.415..0.43).contains(&at_400ms.x),
            "justified centre at 400 ms: {at_400ms:?} (ease(0.4) ≈ 0.68)"
        );

        state.advance(0.61);
        assert_eq!(state.phase, Md3RipplePhase::Held);
        assert_eq!(
            state.justified_ripple_origin(),
            Vec2::splat(0.5),
            "held splash centres on the box"
        );
        // The stored press point itself never moves.
        assert_eq!(state.ripple_origin, Vec2::new(0.25, 0.25));
    }

    #[test]
    fn confirmed_fade_out_radius_rests_at_the_park_for_every_hold() {
        use super::{Md3RipplePhase, RIPPLE_HELD_PROGRESS};
        // Flutter's radius tween ends at `target + 5`
        // (`ink_ripple.dart:158`) and `confirm()` only accelerates the
        // controller to the remaining `225 ms` fraction
        // (`ink_ripple.dart:199-201`): at `300 ms` after release every
        // hold duration sits on the final radius (shader park `0.5`)
        // with the alpha half drained. The previous fade sweep read
        // `0.83..0.97` here depending on the hold (+58 %..+71 % radius
        // on a `100x40` button), which is the press-duration-dependent
        // divergence users saw.
        for hold in [0.0, 0.05, 0.1, 0.3, 0.8, 1.5] {
            let mut state = Md3RippleState::new(SemanticToken::Primary);
            state.press(Vec2::new(0.25, 0.25));
            if hold > 0.0 {
                state.advance(hold);
            }
            state.release();
            state.advance(0.3);
            assert_eq!(state.phase, Md3RipplePhase::FadingOutConfirmed);
            assert!(
                (state.ripple_alpha() - 0.5).abs() < 1.0e-3,
                "hold {hold}: alpha at release+300 ms: {}",
                state.ripple_alpha()
            );
            assert!(
                (state.ripple_progress - RIPPLE_HELD_PROGRESS).abs() < 1.0e-6,
                "hold {hold}: radius rests at the park, got {}",
                state.ripple_progress
            );
            assert_eq!(
                state.justified_ripple_origin(),
                Vec2::splat(0.5),
                "hold {hold}: centre reached the box centre on the 225 ms clock"
            );
        }

        // Mid-completion sample: hold 100 ms, release, +100 ms — the
        // controller reads `0.1 + 100/225 ≈ 0.544`, `ease ≈ 0.84`, so
        // the shader progress is `0.5 * (0.3 + 0.7 * 0.84) ≈ 0.45` and
        // the centre has migrated ~84 % of the way to the box centre,
        // while the fade-out interval still holds the alpha at `1.0`.
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::new(0.25, 0.25));
        state.advance(0.1);
        state.release();
        state.advance(0.1);
        assert!(
            (0.43..0.46).contains(&state.ripple_progress),
            "shader progress at hold 100 ms + 100 ms: {}",
            state.ripple_progress
        );
        let centre = state.justified_ripple_origin();
        assert!(
            (0.45..0.47).contains(&centre.x),
            "justified centre at hold 100 ms + 100 ms: {centre:?}"
        );
        assert_eq!(state.ripple_alpha(), 1.0);
    }

    #[test]
    fn cancelled_fade_out_keeps_radius_on_the_unconfirmed_crawl() {
        // `cancel()` (`ink_ripple.dart:208-218`) never touches the radius
        // controller, so during the `75 ms` cancel fade the disc keeps
        // growing along the `1 s` crawl and the centre keeps migrating
        // — it does not sweep to full size. At hold `300 ms` + `30 ms`
        // the controller reads `0.33` (`ease ≈ 0.57`): shader progress
        // `0.5 * (0.3 + 0.7 * 0.57) ≈ 0.35` (the old sweep read ≈0.60)
        // and centre `x ≈ 0.39`; at `+60 ms` the alpha halves while the
        // radius is still only ≈0.37.
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::new(0.25, 0.25));
        state.advance(0.3);
        state.cancel();
        state.advance(0.03);
        assert_eq!(state.ripple_alpha(), 1.0, "cancel interval plateau");
        assert!(
            (0.33..0.37).contains(&state.ripple_progress),
            "cancel radius at +30 ms: {}",
            state.ripple_progress
        );
        let centre = state.justified_ripple_origin();
        assert!(
            (0.38..0.40).contains(&centre.x),
            "cancel centre at +30 ms: {centre:?}"
        );
        state.advance(0.03);
        assert!((state.ripple_alpha() - 0.5).abs() < 1.0e-3);
        assert!(
            (0.35..0.38).contains(&state.ripple_progress),
            "cancel radius at +60 ms: {}",
            state.ripple_progress
        );
    }

    #[test]
    fn confirmed_alpha_matches_flutters_hard_switch_at_every_hold() {
        // Flutter paints `_fadeIn` while the fade-in controller animates
        // and `_fadeOut` afterwards (`ink_ripple.dart:236`): a hard
        // switch at `75 ms` after the *press*, then the
        // `Interval(225/375, 1)` drain (`:26,193-195`). The Bevy product
        // `fade_in * fade_out` is numerically identical on this grid
        // because the fade-out factor stays `1.0` for the first
        // `225 ms` after release — pin the switch points so the product
        // composition cannot silently drift from the hard switch.
        let cases: [(f32, f32, f32); 10] = [
            (0.0, 0.05, 2.0 / 3.0),
            (0.0, 0.075, 1.0),
            (0.05, 0.0, 2.0 / 3.0),
            (0.05, 0.025, 1.0),
            (0.05, 0.225, 1.0),
            (0.05, 0.3, 0.5),
            (0.05, 0.35, 1.0 - 0.125 / 0.15),
            (0.1, 0.225, 1.0),
            (0.3, 0.36, 0.1),
            (0.8, 0.3, 0.5),
        ];
        for (hold, after_release, expected) in cases {
            let mut state = Md3RippleState::new(SemanticToken::Primary);
            state.press(Vec2::splat(0.5));
            if hold > 0.0 {
                state.advance(hold);
            }
            state.release();
            if after_release > 0.0 {
                state.advance(after_release);
            }
            let alpha = state.ripple_alpha();
            assert!(
                (alpha - expected).abs() < 2.0e-3,
                "hold {hold} + {after_release}: alpha {alpha}, expected {expected}"
            );
        }
    }

    #[test]
    fn sparkle_origin_stays_the_raw_press_point() {
        use super::Md3SplashFactory;
        // The sparkle shader mixes the centre itself
        // (`clamp(2 * radius_scale)`, `ink_sparkle.dart:141-149`), so the
        // CPU feeds it the raw press point at every point of the
        // `617 ms` timeline; justification is an `InkRipple`-only feed.
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::new(0.25, 0.25));
        state.advance_with_factory(0.3, Md3SplashFactory::InkSparkle);
        assert_eq!(
            state.splash_origin(Md3SplashFactory::InkSparkle),
            Vec2::new(0.25, 0.25)
        );
    }

    #[test]
    fn sparkle_tween_sequences_match_ink_sparkle() {
        use super::{
            Md3SplashFactory, SPARKLE_ALPHA_FADE_IN_END, SPARKLE_ANIMATION_SECS,
            SPARKLE_NOISE_ALPHA_FADE_IN_END, SPARKLE_RADIUS_RAMP_FRACTION,
        };
        let sparkle = Md3SplashFactory::InkSparkle;

        // Wave alpha (`ink_sparkle.dart:151-155`): fade-in done at 13 %,
        // while the speckle alpha (`:157-161`) is only at 13/14.4 = 0.9.
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::splat(0.5));
        state.advance_with_factory(SPARKLE_ANIMATION_SECS * SPARKLE_ALPHA_FADE_IN_END, sparkle);
        assert!(
            (state.alpha_progress(sparkle) - 1.0).abs() < 1.0e-3,
            "wave alpha at 13 %: {}",
            state.alpha_progress(sparkle)
        );
        let noise = state.sparkle_noise_alpha();
        assert!(
            (noise - SPARKLE_ALPHA_FADE_IN_END / SPARKLE_NOISE_ALPHA_FADE_IN_END).abs() < 1.0e-3,
            "speckle alpha at 13 %: {noise}"
        );

        // At 300 ms the sparkle wave alpha (≈0.86) is already draining
        // while the same press under InkRipple would sit fully visible,
        // and the speckle alpha (≈0.92) lags the wave alpha.
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::splat(0.5));
        state.advance_with_factory(0.3, sparkle);
        let wave = state.alpha_progress(sparkle);
        assert!(
            (0.84..0.88).contains(&wave),
            "sparkle wave at 300 ms: {wave}"
        );
        assert!(
            state.sparkle_noise_alpha() > wave,
            "speckle {} ahead of wave {wave}",
            state.sparkle_noise_alpha()
        );
        assert_eq!(
            state.alpha_progress(Md3SplashFactory::InkRipple),
            1.0,
            "the ripple model would still be fully visible at 300 ms"
        );

        // Radius (`ink_sparkle.dart:134-137`): fastOutSlowIn front-loads
        // the ramp (past 0.7 by its midpoint) and completes at 75 %.
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::splat(0.5));
        state.advance_with_factory(
            SPARKLE_ANIMATION_SECS * SPARKLE_RADIUS_RAMP_FRACTION / 2.0,
            sparkle,
        );
        let radius = state.radius_progress_for(sparkle);
        assert!(
            (0.7..0.85).contains(&radius),
            "sparkle radius at ramp midpoint: {radius}"
        );
        state.advance_with_factory(
            SPARKLE_ANIMATION_SECS * SPARKLE_RADIUS_RAMP_FRACTION / 2.0,
            sparkle,
        );
        assert_eq!(state.radius_progress_for(sparkle), 1.0);
        assert_eq!(state.ripple_progress, 1.0);
    }

    #[test]
    fn sparkle_runs_to_completion_despite_confirm_and_never_parks_held() {
        use super::{Md3RipplePhase, Md3SplashFactory, SPARKLE_ANIMATION_SECS};
        let sparkle = Md3SplashFactory::InkSparkle;
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::splat(0.5));
        state.advance_with_factory(0.1, sparkle);

        // Flutter's `InteractiveInkFeature.confirm` is a no-op for
        // InkSparkle (`ink_well.dart:59`): releasing must not restart or
        // freeze the 617 ms timeline, and there is no held park.
        state.release();
        assert_eq!(state.phase, Md3RipplePhase::FadingOutConfirmed);
        state.advance_with_factory(0.2, sparkle);
        // Still on the untouched timeline: at 300 ms the wave alpha is
        // the same ≈0.86 as without the confirm.
        let wave = state.alpha_progress(sparkle);
        assert!((0.84..0.88).contains(&wave), "wave at 300 ms: {wave}");

        state.advance_with_factory(SPARKLE_ANIMATION_SECS, sparkle);
        assert_eq!(state.phase, Md3RipplePhase::Idle);
        assert_eq!(state.ripple_progress, 1.0);
        assert_eq!(state.alpha_progress(sparkle), 0.0);
        assert_eq!(state.sparkle_noise_alpha(), 0.0);
    }

    #[test]
    fn splash_factory_default_and_shader_modes_match_flutter() {
        use super::{Md3RippleMaterial, Md3SplashFactory};
        use crate::Md3TargetPlatform;
        // `theme_data.dart:415-420`: InkSparkle is the M3 default on
        // Android (non-web) only; InkRipple everywhere else.
        let expected = if cfg!(all(target_os = "android", not(target_arch = "wasm32"))) {
            Md3SplashFactory::InkSparkle
        } else {
            Md3SplashFactory::InkRipple
        };
        assert_eq!(Md3SplashFactory::DEFAULT, expected);
        // The platform of the theme decides, not the one of the build.
        let theme = |platform| crate::Md3Theme {
            platform: Some(platform),
            ..crate::Md3Theme::default()
        };
        assert_eq!(
            theme(Md3TargetPlatform::Android).effective_splash_factory(),
            Md3SplashFactory::InkSparkle
        );
        assert_eq!(
            theme(Md3TargetPlatform::Linux).effective_splash_factory(),
            Md3SplashFactory::InkRipple
        );
        assert_eq!(Md3SplashFactory::default(), expected);
        assert_eq!(Md3SplashFactory::InkRipple.shader_mode(), 0.0);
        assert_eq!(Md3SplashFactory::InkSparkle.shader_mode(), 1.0);
        assert!(Md3SplashFactory::InkSparkle.is_sparkle());
        assert!(!Md3SplashFactory::InkRipple.is_sparkle());
        assert!(Md3SplashFactory::NoSplash.is_no_splash());
        assert!(!Md3SplashFactory::InkRipple.is_no_splash());
        assert!(!Md3SplashFactory::InkSparkle.is_no_splash());
        assert_eq!(
            Md3SplashFactory::NoSplash.shader_mode(),
            0.0,
            "NoSplash alpha progress is always 0, so the ripple branch paints nothing"
        );

        let material = Md3RippleMaterial::default();
        assert_eq!(material.ripple_alpha_progress, 0.0);
        assert_eq!(material.sparkle_alpha_progress, 0.0);
        assert_eq!(material.splash_mode, 0.0);
        assert_eq!(material.ripple_progress, 1.0);
    }

    #[test]
    fn advance_ignores_invalid_deltas() {
        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::splat(0.5));
        state.advance(f32::NAN);
        state.advance(-1.0);
        assert_eq!(state.ripple_progress, 0.0);
    }

    #[test]
    fn corner_radii_round_trip_through_the_vec4_uniform() {
        let state = Md3RippleState::new(SemanticToken::Primary)
            .with_corner_radii_array([1.0, 2.0, 3.0, 4.0]);
        assert_eq!(state.corner_radii_array(), [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn hidpi_helpers_scale_logical_radii_and_overshoot_to_physical_pixels() {
        use super::{
            Md3RippleMaterial, physical_corner_radii, physical_final_radius_overshoot_px,
            ripple_scale_factor,
        };
        use bevy::math::Vec4;

        // Flutter measures the target radius (half-diagonal) and the
        // tween end in logical px (`ink_ripple.dart:43-53,155-158`:
        // `0.30 * target -> target + 5.0`) and lets the canvas scale by
        // the device pixel ratio. The shader box is physical px, so at
        // scale 1.25 / 2.0 every logical length must arrive multiplied
        // by that factor — radii through `physical_corner_radii`, the
        // `+5` overshoot through the `scale_factor` uniform.
        let logical_radii = Vec4::new(12.0, 8.0, 4.0, 0.0);
        for (scale_factor, inverse_scale_factor) in [(1.0, 1.0), (1.25, 0.8), (2.0, 0.5)] {
            let resolved = ripple_scale_factor(inverse_scale_factor);
            assert!(
                (resolved - scale_factor).abs() < 1.0e-6,
                "scale {scale_factor}: resolved {resolved}"
            );
            let physical = physical_corner_radii(logical_radii, inverse_scale_factor);
            let expected = Vec4::new(
                12.0 * scale_factor,
                8.0 * scale_factor,
                4.0 * scale_factor,
                0.0,
            );
            assert!(
                (physical - expected).length() < 1.0e-5,
                "scale {scale_factor}: physical radii {physical:?}, expected {expected:?}"
            );
            // Round trip back to logical px (what Flutter paints).
            assert!(
                (physical * inverse_scale_factor - logical_radii).length() < 1.0e-5,
                "scale {scale_factor}: radii round trip"
            );
            let overshoot = physical_final_radius_overshoot_px(inverse_scale_factor);
            assert!(
                5.0f32.mul_add(-scale_factor, overshoot).abs() < 1.0e-6,
                "scale {scale_factor}: overshoot {overshoot} physical px"
            );
        }

        // Pre-layout / degenerate computed nodes fall back to logical px.
        for inverse_scale_factor in [0.0, -0.5, f32::NAN, f32::INFINITY] {
            assert_eq!(ripple_scale_factor(inverse_scale_factor), 1.0);
            assert_eq!(
                physical_corner_radii(logical_radii, inverse_scale_factor),
                logical_radii
            );
            assert_eq!(
                physical_final_radius_overshoot_px(inverse_scale_factor),
                5.0
            );
        }
        assert_eq!(Md3RippleMaterial::default().scale_factor, 1.0);
    }

    #[test]
    fn hover_elevation_transition_interpolates_then_settles() {
        let mut transition = Md3ElevationTransition::new(1.0, 3.0, HOVER_ELEVATION_TRANSITION_SECS);
        assert!((transition.current_dp() - 1.0).abs() < 1.0e-6);
        assert!(transition.is_active());

        let mid = transition.advance(HOVER_ELEVATION_TRANSITION_SECS / 2.0);
        assert!(mid > 1.0 && mid < 3.0, "{mid}");

        let done = transition.advance(HOVER_ELEVATION_TRANSITION_SECS);
        assert!((done - 3.0).abs() < 1.0e-6, "{done}");
        assert!(!transition.is_active());

        // Reduced Motion expresses itself as a zero-length transition.
        let instant = Md3ElevationTransition::new(1.0, 3.0, 0.0);
        assert!((instant.current_dp() - 3.0).abs() < 1.0e-6);

        // Re-entering while a raise is in flight continues from the current
        // position instead of snapping back to the resting level.
        let mut retargeted = Md3ElevationTransition::new(1.0, 3.0, HOVER_ELEVATION_TRANSITION_SECS);
        let current = retargeted.advance(HOVER_ELEVATION_TRANSITION_SECS / 2.0);
        retargeted.retarget(current, 1.0, HOVER_ELEVATION_TRANSITION_SECS);
        assert!((retargeted.current_dp() - current).abs() < 1.0e-6);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture query must succeed; failure is a test failure"
    )]
    fn paint_target_receives_the_material_instead_of_the_owner() {
        use super::{
            Md3RippleMaterial, Md3RipplePaintTarget, attach_md3_ripple_materials_system,
            update_md3_ripple_materials_system, wake_md3_ripples_system,
        };
        use bevy::app::Update;
        use bevy::asset::Assets;
        use bevy::prelude::*;
        use bevy::ui_render::prelude::MaterialNode;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<Assets<Md3RippleMaterial>>();
        app.init_resource::<super::Md3RippleMaterialSelfWrites>();
        app.insert_resource(crate::foundations::theme::Md3Theme::default());
        app.add_systems(
            Update,
            (
                attach_md3_ripple_materials_system,
                wake_md3_ripples_system,
                update_md3_ripple_materials_system,
            )
                .chain(),
        );

        let paint = app.world_mut().spawn(Node::default()).id();
        let owner = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface)
                    .with_corner_radii_array([19.0, 0.0, 0.0, 19.0]),
                Md3RipplePaintTarget(paint),
            ))
            .id();
        app.update();

        assert!(
            app.world()
                .get::<MaterialNode<Md3RippleMaterial>>(owner)
                .is_none(),
            "the touch-target owner must not paint the wash itself"
        );
        let handle = app
            .world()
            .get::<MaterialNode<Md3RippleMaterial>>(paint)
            .expect("paint target carries the material")
            .0
            .id();
        {
            let assets = app.world().resource::<Assets<Md3RippleMaterial>>();
            let material = assets.get(handle).expect("attached material");
            assert_eq!(material.corner_radii_px, Vec4::new(19.0, 0.0, 0.0, 19.0));
            assert_eq!(material.state_alpha, 0.0);
        }

        // A later frame feeds new uniforms through the same material
        // instead of attaching a second one to the paint target.
        {
            let mut ripple = app
                .world_mut()
                .get_mut::<Md3RippleState>(owner)
                .expect("owner ripple state");
            ripple.state_alpha = 0.08;
            ripple.corner_radii_px = Vec4::new(0.0, 19.0, 19.0, 0.0);
        }
        app.update();
        app.update();
        let handle_after = app
            .world()
            .get::<MaterialNode<Md3RippleMaterial>>(paint)
            .expect("paint target still carries the material")
            .0
            .id();
        assert_eq!(handle_after, handle, "no duplicate material per frame");
        let assets = app.world().resource::<Assets<Md3RippleMaterial>>();
        let material = assets.get(handle).expect("fed material");
        assert_eq!(material.corner_radii_px, Vec4::new(0.0, 19.0, 19.0, 0.0));
        assert!((material.state_alpha - 0.08).abs() < 1.0e-6);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn border_colours_feed_the_material_and_follow_border_color_changes() {
        // Bevy paints the node's border under the ripple material, so the
        // shader must assume the border colour (not the surface behind the
        // widget) on ring pixels — otherwise hover/press washes and the
        // sparkles on an outlined button's ring come out darkened and
        // blue-shifted. The attach and update systems therefore feed the
        // paint entity's per-side `BorderColor` into the material.
        use bevy::color::Color;
        use bevy::prelude::*;
        use bevy::ui::BorderColor;
        use bevy::ui_render::prelude::MaterialNode;

        let mut app = ripple_splash_app();
        let top = Color::srgb(0.48, 0.46, 0.50);
        let bottom = Color::srgb(0.20, 0.30, 0.60);
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                BorderColor {
                    left: top,
                    top,
                    right: top,
                    bottom,
                },
            ))
            .id();
        app.update();
        app.update();

        let mut material = splash_material(&app, entity);
        assert_eq!(material.border_color_top, top.to_linear());
        assert_eq!(material.border_color_left, top.to_linear());
        assert_eq!(material.border_color_right, top.to_linear());
        assert_eq!(
            material.border_color_bottom,
            bottom.to_linear(),
            "each side feeds its own uniform"
        );

        // A later border repaint (theme sync, palette transition) reaches
        // the already-attached material through the update system.
        app.world_mut()
            .get_mut::<BorderColor>(entity)
            .expect("border colour")
            .bottom = top;
        app.update();
        app.update();
        material = splash_material(&app, entity);
        assert_eq!(
            material.border_color_bottom,
            top.to_linear(),
            "border changes follow into the material"
        );
        assert!(
            app.world()
                .get::<MaterialNode<Md3RippleMaterial>>(entity)
                .is_some()
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn hidpi_attach_scales_logical_radii_and_sets_scale_factor_uniform() {
        use super::{Md3RippleMaterial, attach_md3_ripple_materials_system};
        use bevy::app::Update;
        use bevy::asset::Assets;
        use bevy::prelude::*;
        use bevy::ui::ComputedNode;
        use bevy::ui_render::prelude::MaterialNode;

        // Attach-only app: the values observed after one frame are the
        // ones the attach system itself fed (the update system would
        // overwrite them in the same frame otherwise).
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<Assets<Md3RippleMaterial>>();
        app.insert_resource(crate::foundations::theme::Md3Theme::default());
        app.add_systems(Update, attach_md3_ripple_materials_system);

        // Builders store logical radii (`ink_ripple.dart:43-53` target
        // radius is logical); the paint entities' computed nodes report
        // physical px at inverse 0.8 / 0.5, i.e. scales 1.25 and 2.0.
        let with_computed = |app: &mut App, inverse_scale_factor: f32| {
            app.world_mut()
                .spawn((
                    Node::default(),
                    ComputedNode {
                        inverse_scale_factor,
                        ..ComputedNode::default()
                    },
                    Md3RippleState::new(SemanticToken::OnSurface)
                        .with_corner_radii_array([12.0, 8.0, 4.0, 0.0]),
                ))
                .id()
        };
        let scale125 = with_computed(&mut app, 0.8);
        let scale2 = with_computed(&mut app, 0.5);
        app.update();

        let assets = app.world().resource::<Assets<Md3RippleMaterial>>();
        for (entity, scale_factor, expected_radii) in [
            (scale125, 1.25, Vec4::new(15.0, 10.0, 5.0, 0.0)),
            (scale2, 2.0, Vec4::new(24.0, 16.0, 8.0, 0.0)),
        ] {
            let handle = app
                .world()
                .get::<MaterialNode<Md3RippleMaterial>>(entity)
                .expect("attached ripple material")
                .0
                .id();
            let material = assets.get(handle).expect("attached material");
            assert!(
                (material.scale_factor - scale_factor).abs() < 1.0e-6,
                "scale {scale_factor}: uniform {}",
                material.scale_factor
            );
            assert_eq!(
                material.corner_radii_px, expected_radii,
                "scale {scale_factor}: physical corner radii"
            );
        }
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn hidpi_update_rescales_material_when_the_window_scale_changes() {
        use bevy::prelude::*;
        use bevy::ui::ComputedNode;

        // The per-frame update recomputes the physical radii and the
        // overshoot scale from the paint entity's current computed node,
        // so a window moving between monitors of different scales (or a
        // zoom change) rescales the mask and final disc with no
        // ripple-state change (Flutter's canvas DPR, `ink_ripple.dart:43-53,155-158`).
        let mut app = ripple_splash_app();
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                ComputedNode {
                    inverse_scale_factor: 1.0,
                    ..ComputedNode::default()
                },
                Md3RippleState::new(SemanticToken::OnSurface)
                    .with_corner_radii_array([12.0, 8.0, 4.0, 0.0]),
            ))
            .id();
        app.update();
        app.update();
        let material = splash_material(&app, entity);
        assert_eq!(material.scale_factor, 1.0);
        assert_eq!(material.corner_radii_px, Vec4::new(12.0, 8.0, 4.0, 0.0));

        app.world_mut()
            .get_mut::<ComputedNode>(entity)
            .expect("computed node")
            .inverse_scale_factor = 0.5;
        app.update();
        app.update();
        let material = splash_material(&app, entity);
        assert_eq!(material.scale_factor, 2.0);
        assert_eq!(material.corner_radii_px, Vec4::new(24.0, 16.0, 8.0, 0.0));

        // Zero radii: the radii comparison alone would miss a pure scale
        // change, but the `+5` overshoot uniform must still follow.
        app.world_mut()
            .get_mut::<Md3RippleState>(entity)
            .expect("ripple state")
            .corner_radii_px = Vec4::ZERO;
        app.update();
        app.update();
        let material = splash_material(&app, entity);
        assert_eq!(material.corner_radii_px, Vec4::ZERO);
        assert_eq!(material.scale_factor, 2.0);

        app.world_mut()
            .get_mut::<ComputedNode>(entity)
            .expect("computed node")
            .inverse_scale_factor = 0.8;
        app.update();
        app.update();
        let material = splash_material(&app, entity);
        assert_eq!(material.corner_radii_px, Vec4::ZERO);
        assert!(
            (material.scale_factor - 1.25).abs() < 1.0e-6,
            "overshoot scale follows the window scale alone: {}",
            material.scale_factor
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn ancestor_opacity_scales_ripple_material_alphas_without_compounding() {
        // Flutter's `RenderOpacity` (`rendering/proxy_box.dart:886`) fades
        // the whole subtree layer, ripple paint included: under a 0.5
        // ancestor the material's base/state alphas halve, and because the
        // update recomputes them from the undimmed token/state values each
        // frame they must stay halved — not quartered — on later frames.
        use bevy::prelude::*;
        use bevy_ui_foundation::display::UiOpacity;

        let mut app = ripple_splash_app();
        let root = app.world_mut().spawn(UiOpacity(0.5)).id();
        let mut state = Md3RippleState::new(SemanticToken::OnSurface);
        state.state_alpha = 0.08;
        let owner = app
            .world_mut()
            .spawn((Node::default(), state, ChildOf(root)))
            .id();
        app.update();
        app.update();

        let material = splash_material(&app, owner);
        assert!(
            (material.base_color.alpha - 0.5).abs() < 1e-6,
            "base alpha follows the ancestor factor: {}",
            material.base_color.alpha
        );
        assert!(
            (material.state_alpha - 0.04).abs() < 1e-6,
            "state alpha follows the ancestor factor: {}",
            material.state_alpha
        );

        app.update();
        let material = splash_material(&app, owner);
        assert!(
            (material.base_color.alpha - 0.5).abs() < 1e-6,
            "the factor must not compound across frames: {}",
            material.base_color.alpha
        );
        assert!((material.state_alpha - 0.04).abs() < 1e-6);

        app.world_mut()
            .get_mut::<UiOpacity>(root)
            .expect("ancestor opacity")
            .0 = 1.0;
        app.update();
        app.update();
        let material = splash_material(&app, owner);
        assert!(
            (material.base_color.alpha - 1.0).abs() < 1e-6,
            "full opacity restores the authored alphas: {}",
            material.base_color.alpha
        );
        assert!((material.state_alpha - 0.08).abs() < 1e-6);
    }

    fn ripple_splash_app() -> bevy::prelude::App {
        use bevy::asset::Assets;
        use bevy::ecs::schedule::IntoScheduleConfigs;
        use bevy::prelude::{App, MinimalPlugins, Update};
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<Assets<Md3RippleMaterial>>();
        app.init_resource::<super::Md3RippleMaterialSelfWrites>();
        app.insert_resource(crate::foundations::theme::Md3Theme::default());
        app.add_observer(super::on_md3_ripple_pressed)
            .add_observer(super::on_md3_ripple_released);
        app.add_systems(
            Update,
            (
                super::attach_md3_ripple_materials_system,
                super::wake_md3_ripples_system,
                super::update_md3_ripple_materials_system,
            )
                .chain(),
        );
        // Freeze the clock at zero and run one priming frame, mirroring
        // tests/common::test_app: the first frame's delta is always zero,
        // so a ManualDuration tick only lands from the second frame on.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        app.update();
        app
    }

    fn tick_ripple_app(app: &mut bevy::prelude::App, secs: f32) {
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;

        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            secs,
        )));
        app.update();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    }

    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture material must exist; failure is a test failure"
    )]
    fn splash_material(
        app: &bevy::prelude::App,
        entity: bevy::prelude::Entity,
    ) -> Md3RippleMaterial {
        use bevy::asset::Assets;
        use bevy::ui_render::prelude::MaterialNode;

        let handle = app
            .world()
            .get::<MaterialNode<Md3RippleMaterial>>(entity)
            .expect("attached ripple material")
            .0
            .id();
        app.world()
            .resource::<Assets<Md3RippleMaterial>>()
            .get(handle)
            .expect("fed material")
            .clone()
    }

    #[test]
    fn inactive_stack_tints_the_splash_disc_with_the_pressed_layer() {
        use crate::effects::Md3StackedHighlights;
        use bevy::prelude::*;

        // A tap pressed and released within one frame leaves every
        // stacked channel at zero while the splash timeline keeps
        // running. The shader reads the disc colour from the state
        // layer RGB, and a fully inactive stack composes to
        // transparent black — the disc must still take the pressed
        // layer colour (Flutter's `_createSplash` overlay), not black.
        let mut app = ripple_splash_app();
        let scheme = crate::foundations::theme::Md3Theme::default().color_scheme();
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState {
                    base_token: SemanticToken::Surface,
                    base_alpha: 0.0,
                    state_layer_token: SemanticToken::OnSurface,
                    ..Md3RippleState::new(SemanticToken::Surface)
                },
                Md3StackedHighlights::default()
                    .with_hover_token(SemanticToken::OnSurface)
                    .with_pressed_token(SemanticToken::Primary),
            ))
            .id();
        app.update();
        app.world_mut().entity_mut(entity).insert(bevy::ui::Pressed);
        app.update();
        app.world_mut()
            .entity_mut(entity)
            .remove::<bevy::ui::Pressed>();
        tick_ripple_app(&mut app, 0.1);
        let material = splash_material(&app, entity);
        assert!(
            material.state_alpha.abs() < 1.0e-6,
            "no channel is active after the tap, got {}",
            material.state_alpha
        );
        let expected = scheme.color(SemanticToken::Primary).to_linear();
        assert!(
            (material.splash_color.red - expected.red).abs() < 1.0e-6
                && (material.splash_color.green - expected.green).abs() < 1.0e-6
                && (material.splash_color.blue - expected.blue).abs() < 1.0e-6,
            "disc tint is the pressed layer, got {:?} want {:?}",
            material.splash_color,
            expected
        );
    }

    #[test]
    fn dragged_and_pressed_resolves_to_the_dragged_layer_in_both_paths() {
        use crate::core::interaction::Md3InteractionState;
        use crate::effects::state_layer::Md3StateLayerFade;
        use bevy::prelude::*;

        // Flutter WidgetState.dragged (widget_state.dart:187-191) is the
        // M3 0.16 layer and outranks pressed (0.10) in the token
        // precedence (foundations/state_layer.rs DRAGGED_OPACITY) — with
        // and without the fade component.
        let mut app = ripple_splash_app();
        let flags = Md3InteractionState {
            dragged: true,
            pressed: true,
            ..Md3InteractionState::default()
        };
        let faded = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                flags,
                Md3StateLayerFade::default(),
            ))
            .id();
        let instant = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                flags,
            ))
            .id();
        // Past the 200 ms pressed/dragged fade duration.
        tick_ripple_app(&mut app, 0.25);
        for entity in [faded, instant] {
            let alpha = app
                .world()
                .get::<Md3RippleState>(entity)
                .map_or(f32::NAN, |state| state.state_alpha);
            assert!(
                (alpha - 0.16).abs() < 1.0e-6,
                "dragged+pressed resolves to 0.16, got {alpha}"
            );
        }
    }

    #[test]
    fn plain_focus_and_custom_hover_duration_drive_the_fade() {
        use crate::core::interaction::Md3InteractionState;
        use crate::effects::state_layer::{
            INK_WELL_FOCUS_ALPHA, INK_WELL_HOVER_ALPHA, Md3StateLayerFade,
        };
        use bevy::prelude::*;

        // Plain InkWell focus is ThemeData.focusColor at 0.12
        // (theme_data.dart:467) vs the M3 focus token 0.10; a custom
        // hoverDuration (ink_well.dart, default 50 ms) governs the hover
        // fade instead of the token.
        let mut app = ripple_splash_app();
        let focused = Md3InteractionState {
            focused: true,
            ..Md3InteractionState::default()
        };
        let plain = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                focused,
                Md3StateLayerFade::default()
                    .with_hover_alpha(INK_WELL_HOVER_ALPHA)
                    .with_focus_alpha(INK_WELL_FOCUS_ALPHA),
            ))
            .id();
        let m3 = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                focused,
                Md3StateLayerFade::default(),
            ))
            .id();
        let custom_duration = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                Md3InteractionState {
                    hovered: true,
                    ..Md3InteractionState::default()
                },
                Md3StateLayerFade::default().with_hover_duration(0.2),
            ))
            .id();

        tick_ripple_app(&mut app, 0.1);
        let plain_alpha = app
            .world()
            .get::<Md3RippleState>(plain)
            .map_or(f32::NAN, |s| s.state_alpha);
        let m3_alpha = app
            .world()
            .get::<Md3RippleState>(m3)
            .map_or(f32::NAN, |s| s.state_alpha);
        let custom_alpha = app
            .world()
            .get::<Md3RippleState>(custom_duration)
            .map_or(f32::NAN, |s| s.state_alpha);
        assert!(
            (plain_alpha - 0.12).abs() < 1.0e-6,
            "plain focus {plain_alpha}"
        );
        assert!((m3_alpha - 0.10).abs() < 1.0e-6, "M3 focus {m3_alpha}");
        assert!(
            (custom_alpha - 0.04).abs() < 1.0e-6,
            "custom 200 ms hover duration is halfway at 100 ms: {custom_alpha}"
        );
        tick_ripple_app(&mut app, 0.1);
        let custom_alpha = app
            .world()
            .get::<Md3RippleState>(custom_duration)
            .map_or(f32::NAN, |s| s.state_alpha);
        assert!(
            (custom_alpha - 0.08).abs() < 1.0e-6,
            "custom hover duration settles at 200 ms: {custom_alpha}"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entity must carry the snapshot; failure is a test failure"
    )]
    fn splash_alpha_snapshot_stays_on_the_press_value_through_the_fade_out() {
        use super::state::{Md3RippleSparkleSeed, Md3RippleSplashAlpha, sparkle_seed_for};
        use crate::effects::state_layer::Md3StateLayerFade;
        use bevy::prelude::*;
        use bevy::ui::Pressed;

        // Flutter fades the resolved overlay colour itself (ink_ripple.dart
        // fade tweens on color.alpha; M3 pressed overlay 0.10,
        // elevated_button.dart:548-560): the splash strength is the press
        // snapshot, so a custom pressed_alpha of 0.06 weakens the splash
        // and keeps doing so while the state layer drains after release.
        let mut app = ripple_splash_app();
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                Md3StateLayerFade::default().with_pressed_alpha(0.06),
            ))
            .id();
        tick_ripple_app(&mut app, 0.016);

        app.world_mut().entity_mut(entity).insert(Pressed);
        tick_ripple_app(&mut app, 0.25);
        let snapshot = app
            .world()
            .get::<Md3RippleSplashAlpha>(entity)
            .expect("press edge writes the splash snapshot")
            .0;
        assert!((snapshot - 0.06).abs() < 1.0e-6, "snapshot {snapshot}");
        let seed_component = app
            .world()
            .get::<Md3RippleSparkleSeed>(entity)
            .expect("press edge writes the sparkle seed")
            .0;
        assert_eq!(
            seed_component.to_bits(),
            sparkle_seed_for(entity, 0).to_bits(),
            "first press in this app uses counter 0"
        );
        let material = splash_material(&app, entity);
        assert!(
            (material.splash_alpha - 0.06).abs() < 1.0e-6,
            "material splash_alpha {}",
            material.splash_alpha
        );
        assert_eq!(material.sparkle_seed.to_bits(), seed_component.to_bits());

        // Release: halfway through the 200 ms state-layer drain the
        // splash snapshot must still be the pressed value, not the
        // release target (0.0 here) — only the next press rewrites it.
        app.world_mut().entity_mut(entity).remove::<Pressed>();
        tick_ripple_app(&mut app, 0.1);
        let material = splash_material(&app, entity);
        assert!(
            (material.splash_alpha - 0.06).abs() < 1.0e-6,
            "splash_alpha survives the fade-out at the snapshot, got {}",
            material.splash_alpha
        );
        let snapshot = app
            .world()
            .get::<Md3RippleSplashAlpha>(entity)
            .map_or(f32::NAN, |a| a.0);
        assert!(
            (snapshot - 0.06).abs() < 1.0e-6,
            "component snapshot {snapshot}"
        );
    }

    #[test]
    fn plain_stack_disc_paints_theme_splash_grey_not_highlight_grey() {
        use crate::effects::Md3StackedHighlights;
        use crate::foundations::theme::Md3InkColors;
        use bevy::prelude::*;
        use bevy::ui::Pressed;

        // A plain InkWell resolves its disc colour from
        // ThemeData.splashColor (0x66C8C8C8 light) independently of the
        // pressed highlight grey (0x66BCBCBC light)
        // (`ink_well.dart:1093-1096`, `theme_data.dart:500-502`); painting
        // the highlight grey under the disc darkened settled chip and
        // list-tile splashes by the 12/255 RGB gap at the splash alpha.
        let mut app = ripple_splash_app();
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                BackgroundColor(Color::WHITE),
                Md3RippleState::new(SemanticToken::Surface),
                Md3StackedHighlights::plain(),
            ))
            .id();
        tick_ripple_app(&mut app, 0.016);
        app.world_mut().entity_mut(entity).insert(Pressed);
        tick_ripple_app(&mut app, 0.1);
        let material = splash_material(&app, entity);
        let splash = Md3InkColors::LIGHT.splash.to_linear();
        let highlight = Md3InkColors::LIGHT.highlight.to_linear();
        assert!(
            (material.splash_color.red - splash.red).abs() < 1.0e-6
                && (material.splash_color.green - splash.green).abs() < 1.0e-6
                && (material.splash_color.blue - splash.blue).abs() < 1.0e-6,
            "disc tint is the theme splash grey, got {:?} want {:?}",
            material.splash_color,
            splash
        );
        assert!(
            (material.splash_color.red - highlight.red).abs() > 1.0e-3,
            "disc tint is not the pressed highlight grey"
        );

        // Idle cost: once the splash timeline settles, further frames
        // repaint neither the painted components nor the material.
        app.world_mut().entity_mut(entity).remove::<Pressed>();
        tick_ripple_app(&mut app, 1.0);
        app.update();
        let settled_node_tick = app
            .world()
            .entity(entity)
            .get_change_ticks::<Node>()
            .map(|ticks| ticks.changed);
        let settled_bg_tick = app
            .world()
            .entity(entity)
            .get_change_ticks::<BackgroundColor>()
            .map(|ticks| ticks.changed);
        let settled_bits =
            crate::effects::ripple::idle::material_bits(&splash_material(&app, entity));
        app.update();
        app.update();
        assert_eq!(
            settled_node_tick,
            app.world()
                .entity(entity)
                .get_change_ticks::<Node>()
                .map(|ticks| ticks.changed),
            "settled Node stays quiet"
        );
        assert_eq!(
            settled_bg_tick,
            app.world()
                .entity(entity)
                .get_change_ticks::<BackgroundColor>()
                .map(|ticks| ticks.changed),
            "settled BackgroundColor stays quiet"
        );
        assert_eq!(
            settled_bits,
            crate::effects::ripple::idle::material_bits(&splash_material(&app, entity)),
            "settled material stays unpainted"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entity must exist; failure is a test failure"
    )]
    fn pointer_press_stamps_the_splash_origin_without_gesture_tracking() {
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::backend::HitData;
        use bevy::picking::events::{Pointer, PointerPress};
        use bevy::picking::pointer::{Location, PointerButton, PointerId};
        use bevy::prelude::*;
        use bevy::ui::{ComputedNode, UiGlobalTransform};

        // Flutter creates the splash at the tap position
        // (`ink_well.dart:1093-1115`). A surface without
        // Md3TouchGestureState tracking (a list tile) and a tap released
        // within one frame both missed the gesture origin sync and kept
        // the centre origin; the PointerPress stamp writes it directly.
        let mut app = ripple_splash_app();
        app.add_observer(super::on_md3_ripple_pointer_press);
        // Physical 200x100 at inverse scale 0.5 is logical 100x50; the
        // physical centre (200,200) is logical (100,100), so the logical
        // top-left is (50,75) and the contact (75,87.5) is at (0.25,0.25).
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::Surface),
                ComputedNode {
                    size: Vec2::new(200.0, 100.0),
                    inverse_scale_factor: 0.5,
                    ..ComputedNode::default()
                },
                UiGlobalTransform::from_translation(Vec2::new(200.0, 200.0)),
            ))
            .id();
        app.world_mut().trigger(PointerPress {
            entity,
            pointer: Pointer::new(
                PointerId::Mouse,
                Location {
                    target: NormalizedRenderTarget::None {
                        width: 1280,
                        height: 720,
                    },
                    position: Vec2::new(75.0, 87.5),
                },
            ),
            button: PointerButton::Primary,
            hit: HitData::new(entity, 0.0, None, None),
            count: 1,
        });
        let origin = app
            .world()
            .get::<Md3RippleState>(entity)
            .expect("ripple state")
            .ripple_origin;
        assert!(
            (origin - Vec2::new(0.25, 0.25)).length() < 1.0e-6,
            "press contact stamps the origin, got {origin}"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entity must exist; failure is a test failure"
    )]
    fn pointer_press_stamp_only_opens_a_splash() {
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::backend::HitData;
        use bevy::picking::events::{Pointer, PointerPress};
        use bevy::picking::pointer::{Location, PointerButton, PointerId};
        use bevy::prelude::*;
        use bevy::ui::{ComputedNode, UiGlobalTransform};

        // Only the press that starts a splash stamps its origin: a
        // secondary button never does, and a second finger landing
        // while the first press is still held (expanding phase) must
        // not move the running splash. A press after release (fading
        // phase) starts a new splash and stamps again.
        let mut app = ripple_splash_app();
        app.add_observer(super::on_md3_ripple_pointer_press);
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::Surface),
                ComputedNode {
                    size: Vec2::new(200.0, 100.0),
                    inverse_scale_factor: 0.5,
                    ..ComputedNode::default()
                },
                UiGlobalTransform::from_translation(Vec2::new(200.0, 200.0)),
            ))
            .id();
        let press_at = |app: &mut App, button: PointerButton, position: Vec2| {
            app.world_mut().trigger(PointerPress {
                entity,
                pointer: Pointer::new(
                    PointerId::Mouse,
                    Location {
                        target: NormalizedRenderTarget::None {
                            width: 1280,
                            height: 720,
                        },
                        position,
                    },
                ),
                button,
                hit: HitData::new(entity, 0.0, None, None),
                count: 1,
            });
        };
        let origin_of = |app: &App| {
            app.world()
                .get::<Md3RippleState>(entity)
                .expect("ripple state")
                .ripple_origin
        };
        press_at(&mut app, PointerButton::Secondary, Vec2::new(75.0, 87.5));
        assert_eq!(
            origin_of(&app),
            Vec2::splat(0.5),
            "secondary press does not stamp"
        );
        press_at(&mut app, PointerButton::Primary, Vec2::new(75.0, 87.5));
        assert!(
            (origin_of(&app) - Vec2::new(0.25, 0.25)).length() < 1.0e-6,
            "primary press stamps"
        );
        // A held (expanding, already-aged) splash keeps its origin
        // against a second press.
        {
            let mut state = app
                .world_mut()
                .get_mut::<Md3RippleState>(entity)
                .expect("ripple state");
            state.press(Vec2::new(0.25, 0.25));
            state.press_elapsed_secs = 0.016;
        }
        press_at(&mut app, PointerButton::Primary, Vec2::new(25.0, 81.25));
        assert!(
            (origin_of(&app) - Vec2::new(0.25, 0.25)).length() < 1.0e-6,
            "second finger does not move a held splash"
        );
        // After release the next press starts a new splash and stamps.
        app.world_mut()
            .get_mut::<Md3RippleState>(entity)
            .expect("ripple state")
            .release();
        press_at(&mut app, PointerButton::Primary, Vec2::new(25.0, 81.25));
        assert!(
            (origin_of(&app) - Vec2::new(0.0, 0.125)).length() < 1.0e-6,
            "press after release stamps the new splash, got {}",
            origin_of(&app)
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entity must exist; failure is a test failure"
    )]
    fn finished_mouse_press_then_same_frame_touch_tap_stamps_touch_origin() {
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::backend::HitData;
        use bevy::picking::events::{Pointer, PointerPress};
        use bevy::picking::pointer::{Location, PointerButton, PointerId};
        use bevy::prelude::*;
        use bevy::ui::{ComputedNode, Pressed, UiGlobalTransform};

        // Review sequence (chip deselect tap): a mouse press runs to
        // completion, then a touch goes down and up within one frame at
        // a different point. The new splash must open at the touch
        // point, not at the stale mouse origin. A second touch id
        // landing while the first is held must not move it either.
        let mut app = ripple_splash_app();
        app.add_observer(super::on_md3_ripple_pointer_press);
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::Surface),
                ComputedNode {
                    size: Vec2::new(200.0, 100.0),
                    inverse_scale_factor: 0.5,
                    ..ComputedNode::default()
                },
                UiGlobalTransform::from_translation(Vec2::new(200.0, 200.0)),
            ))
            .id();
        let press_at = |app: &mut App, id: PointerId, position: Vec2| {
            app.world_mut().trigger(PointerPress {
                entity,
                pointer: Pointer::new(
                    id,
                    Location {
                        target: NormalizedRenderTarget::None {
                            width: 1280,
                            height: 720,
                        },
                        position,
                    },
                ),
                button: PointerButton::Primary,
                hit: HitData::new(entity, 0.0, None, None),
                count: 1,
            });
        };
        let point_of = |app: &App| {
            app.world()
                .get::<Md3RippleState>(entity)
                .expect("ripple state")
                .press_point
                .expect("press point written")
                .position
        };
        // Mouse press at A runs to completion.
        press_at(&mut app, PointerId::Mouse, Vec2::new(75.0, 87.5));
        app.world_mut().entity_mut(entity).insert(Pressed);
        app.world_mut().flush();
        tick_ripple_app(&mut app, 0.1);
        app.world_mut().entity_mut(entity).remove::<Pressed>();
        app.world_mut().flush();
        tick_ripple_app(&mut app, 0.25);
        tick_ripple_app(&mut app, 0.25);
        assert_eq!(
            app.world()
                .get::<Md3RippleState>(entity)
                .expect("ripple state")
                .phase,
            super::Md3RipplePhase::Idle,
            "mouse splash finished"
        );
        // Touch tap at B: down and up within the same frame (no tick
        // between), exactly like the parity driver's touch steps. The
        // `Pressed` insertion lands before this observer runs (the
        // stock button observer dispatches first in a real app), so
        // the splash is already expanding at elapsed 0 when the stamp
        // sees it — the just-started exemption must let it stamp.
        app.world_mut().entity_mut(entity).insert(Pressed);
        app.world_mut().flush();
        press_at(&mut app, PointerId::Touch(1), Vec2::new(25.0, 81.25));
        app.world_mut().entity_mut(entity).remove::<Pressed>();
        app.world_mut().flush();
        assert!(
            (point_of(&app) - Vec2::new(0.0, 6.25)).length() < 1.0e-6,
            "touch tap stamps the touch point, got {}",
            point_of(&app)
        );
        assert!(
            (app.world()
                .get::<Md3RippleState>(entity)
                .expect("ripple state")
                .ripple_origin
                - Vec2::new(0.0, 0.125))
            .length()
                < 1.0e-6,
            "uv origin follows the touch point"
        );
        tick_ripple_app(&mut app, 0.25);
        tick_ripple_app(&mut app, 0.25);
        // Two touch ids: id 2 goes down at C and is held; id 1 landing
        // again must not move the running splash.
        app.world_mut().entity_mut(entity).insert(Pressed);
        app.world_mut().flush();
        press_at(&mut app, PointerId::Touch(2), Vec2::new(75.0, 87.5));
        tick_ripple_app(&mut app, 0.016);
        press_at(&mut app, PointerId::Touch(1), Vec2::new(25.0, 81.25));
        assert!(
            (point_of(&app) - Vec2::new(25.0, 12.5)).length() < 1.0e-6,
            "second touch id does not move the held splash, got {}",
            point_of(&app)
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entity must exist; failure is a test failure"
    )]
    fn press_point_belongs_to_one_splash_only() {
        use super::state::Md3RipplePressPoint;
        use bevy::prelude::*;

        // The absolute press point lives on the ripple state and is
        // reset by every splash start: a keyboard activation (or an
        // app-triggered `press`) after a pointer splash must not reuse
        // the old click point or its creation-time centre — it falls
        // back to the uv origin over the *current* size.
        let mut state = Md3RippleState::new(SemanticToken::Surface);
        state.press_point = Some(Md3RipplePressPoint::new(
            Vec2::new(10.0, 5.0),
            Vec2::new(50.0, 25.0),
        ));
        state.start_confirmed(Vec2::splat(0.5));
        assert_eq!(
            state.press_point, None,
            "keyboard activation clears the stale pointer press point"
        );
        state.press_point = Some(Md3RipplePressPoint::new(
            Vec2::new(10.0, 5.0),
            Vec2::new(50.0, 25.0),
        ));
        state.press(Vec2::new(0.1, 0.5));
        assert_eq!(
            state.press_point, None,
            "app-triggered press clears the stale pointer press point"
        );
        // After a resize the fallback centre follows the new size, not
        // the old creation centre.
        state.press_point = Some(Md3RipplePressPoint::new(
            Vec2::new(10.0, 5.0),
            Vec2::new(50.0, 25.0),
        ));
        state.snap_to_finished();
        assert_eq!(state.press_point, None, "finishing clears the point");
        state.start_confirmed(Vec2::splat(0.5));
        let (origin_px, centre_px) = super::systems::splash_press_point_physical(
            state.press_point.as_ref(),
            Vec2::splat(0.5),
            Vec2::new(400.0, 200.0),
            2.0,
        );
        assert_eq!(origin_px, Vec2::new(200.0, 100.0));
        assert_eq!(centre_px, Vec2::new(200.0, 100.0));
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture snapshot must exist; failure is a test failure"
    )]
    fn splash_alpha_override_wins_the_press_snapshot() {
        use super::state::Md3RippleSplashAlpha;
        use crate::effects::Md3StackedHighlights;
        use bevy::prelude::*;
        use bevy::ui::Pressed;

        // A rail destination's disc is primary at 12 %
        // (`navigation_rail.dart:968-975`): the stacked override carries
        // that alpha into the press-edge snapshot even though no pressed
        // layer runs at 0.12.
        let mut app = ripple_splash_app();
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::Surface),
                Md3StackedHighlights::default()
                    .with_splash_token(SemanticToken::Primary)
                    .with_splash_alpha(0.12),
            ))
            .id();
        app.world_mut().entity_mut(entity).insert(Pressed);
        app.update();
        let snapshot = app
            .world()
            .get::<Md3RippleSplashAlpha>(entity)
            .expect("press edge writes the splash snapshot")
            .0;
        assert!((snapshot - 0.12).abs() < 1.0e-6, "snapshot {snapshot}");
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entity must carry the material; failure is a test failure"
    )]
    fn no_splash_shows_the_highlight_but_no_splash_progress() {
        use super::{Md3RipplePhase, Md3SplashFactory};
        use crate::effects::state_layer::Md3StateLayerFade;
        use bevy::prelude::*;
        use bevy::ui::Pressed;

        // NoSplash.splashFactory paints no splash feature
        // (no_splash.dart:57-68) while the separate InkHighlight state
        // layer still fades in over its 200 ms pressed duration.
        let mut app = ripple_splash_app();
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                Md3SplashFactory::NoSplash,
                Md3StateLayerFade::default(),
            ))
            .id();
        tick_ripple_app(&mut app, 0.016);

        app.world_mut().entity_mut(entity).insert(Pressed);
        tick_ripple_app(&mut app, 0.25);
        let state = app
            .world()
            .get::<Md3RippleState>(entity)
            .expect("ripple state");
        assert_eq!(state.phase, Md3RipplePhase::Idle, "splash stays idle");
        assert_eq!(state.ripple_progress, 1.0);
        assert_eq!(state.alpha_progress(Md3SplashFactory::NoSplash), 0.0);
        assert!(
            (state.state_alpha - 0.10).abs() < 1.0e-6,
            "pressed highlight still shows at 0.10, got {}",
            state.state_alpha
        );
        let material = splash_material(&app, entity);
        assert_eq!(material.ripple_alpha_progress, 0.0);
        assert_eq!(material.splash_mode, 0.0);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entity must carry the material; failure is a test failure"
    )]
    fn sparkle_seeds_differ_per_entity_reproduce_and_pin_to_the_constant() {
        use super::SPARKLE_CONSTANT_SEED;
        use super::state::{Md3RippleSparkleSeed, sparkle_seed_for};
        use bevy::prelude::*;

        // Flutter seeds sparkles randomly in 0..1000 (ink_sparkle.dart:172)
        // with 1337.0 as the constant test seed; the runtime equivalent is
        // deterministic per (entity, press counter).
        assert_eq!(SPARKLE_CONSTANT_SEED.to_bits(), 1337.0f32.to_bits());
        let mut app = ripple_splash_app();
        let first = app.world_mut().spawn(Node::default()).id();
        let second = app.world_mut().spawn(Node::default()).id();
        let seed_first = sparkle_seed_for(first, 0);
        let seed_second = sparkle_seed_for(second, 0);
        assert_ne!(
            seed_first.to_bits(),
            seed_second.to_bits(),
            "different entities speckle differently"
        );
        assert_eq!(
            sparkle_seed_for(first, 0).to_bits(),
            seed_first.to_bits(),
            "same inputs reproduce"
        );
        assert_ne!(
            sparkle_seed_for(first, 1).to_bits(),
            seed_first.to_bits(),
            "repeated presses vary"
        );
        for seed in [seed_first, seed_second] {
            assert!(
                (0.0..1000.0).contains(&seed),
                "seed {seed} in Flutter's random range"
            );
        }

        // A host-pinned constant seed reaches the material unchanged.
        let pinned = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                Md3RippleSparkleSeed(SPARKLE_CONSTANT_SEED),
            ))
            .id();
        tick_ripple_app(&mut app, 0.016);
        let material = splash_material(&app, pinned);
        assert_eq!(
            material.sparkle_seed.to_bits(),
            SPARKLE_CONSTANT_SEED.to_bits()
        );
    }

    #[test]
    fn no_splash_state_machine_stays_finished() {
        use super::{Md3RipplePhase, Md3SplashFactory};

        let mut state = Md3RippleState::new(SemanticToken::Primary);
        state.press(Vec2::splat(0.5));
        assert_eq!(state.alpha_progress(Md3SplashFactory::NoSplash), 0.0);
        assert_eq!(state.radius_progress_for(Md3SplashFactory::NoSplash), 1.0);
        assert_eq!(
            state.splash_origin(Md3SplashFactory::NoSplash),
            Vec2::splat(0.5),
            "raw press point like the sparkle feed"
        );
        state.advance_with_factory(0.1, Md3SplashFactory::NoSplash);
        assert_eq!(state.phase, Md3RipplePhase::Idle);
        assert_eq!(state.ripple_progress, 1.0);
    }

    #[test]
    fn hover_elevation_uses_flutters_fast_out_slow_in_curve() {
        // `AnimatedPhysicalModel(curve: Curves.fastOutSlowIn)` front-loads the
        // transition more than a linear ramp but less than M3 Standard.
        let mut half = Md3ElevationTransition::new(1.0, 3.0, HOVER_ELEVATION_TRANSITION_SECS);
        let dp = half.advance(HOVER_ELEVATION_TRANSITION_SECS / 2.0);
        assert!((2.5..2.7).contains(&dp), "{dp}");

        let mut early = Md3ElevationTransition::new(1.0, 3.0, HOVER_ELEVATION_TRANSITION_SECS);
        let early_dp = early.advance(HOVER_ELEVATION_TRANSITION_SECS / 4.0);
        assert!(early_dp < dp, "{early_dp} < {dp}");
    }
}

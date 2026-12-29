//! Button scaffold-solve tests, split from `actions::button`.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use super::helpers::spawn_button;
use std::time::Duration;

use bevy::color::Alpha;
use bevy::prelude::Val;

use bevy_ui_cupertino::components::actions::{
    CUPERTINO_BUTTON_PRESS_FADE_SECS, CUPERTINO_BUTTON_PRESSED_OPACITY,
    CUPERTINO_BUTTON_RELEASE_FADE_SECS, CupertinoButton,
};
use bevy_ui_cupertino::foundation::{GestureActivated, UiOpacity};
use bevy_ui_cupertino::foundations::CupertinoBrightness;
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::{CupertinoBgColor, CupertinoThemeData};

use super::common::{
    actions_test_app, assert_close, button_state, node, root, text_child, theme, tick,
};
use super::{observe_activations, tap_down, tap_up};

/// Solved fills keep their foreground RGB verbatim, and the
/// label paragraph clamps to the height the button offers
/// (Flutter's constrained paragraph paints from its top), so
/// flex centring never shifts the overflowing line box up.
#[test]
fn solved_fills_keep_rgb_and_label_clamps_to_offered_height() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let plain = spawn_button(&mut app, parent, CupertinoButton::new("Plain"));
    let tinted = spawn_button(&mut app, parent, CupertinoButton::tinted("Tinted"));
    let disabled = spawn_button(
        &mut app,
        parent,
        CupertinoButton::filled("Off").disabled(true),
    );
    app.update();
    let theme = theme(&app);

    assert_eq!(
        node(&app, text_child(&app, plain)).max_height,
        Val::Percent(100.0),
        "label height clamps to the offered content height"
    );

    let tinted_bg = theme.resolved_color(
        &app.world()
            .get::<CupertinoBgColor>(tinted)
            .expect("tinted background")
            .0,
    );
    let primary = theme.resolved_primary_color();
    let (tinted_rgb, primary_rgb) = (tinted_bg.to_srgba(), primary.to_srgba());
    assert_close(
        tinted_rgb.red,
        primary_rgb.red,
        1e-5,
        "tinted keeps primary red",
    );
    assert_close(
        tinted_rgb.green,
        primary_rgb.green,
        1e-5,
        "tinted keeps primary green",
    );
    assert_close(
        tinted_rgb.blue,
        primary_rgb.blue,
        1e-5,
        "tinted keeps primary blue",
    );

    let disabled_bg = theme.resolved_color(
        &app.world()
            .get::<CupertinoBgColor>(disabled)
            .expect("disabled background")
            .0,
    );
    let tertiary = theme.resolved_color(&CupertinoColors::TERTIARY_SYSTEM_FILL);
    let (disabled_rgb, tertiary_rgb) = (disabled_bg.to_srgba(), tertiary.to_srgba());
    assert_close(
        disabled_rgb.red,
        tertiary_rgb.red,
        1e-5,
        "disabled fill keeps its red",
    );
    assert_close(
        disabled_rgb.green,
        tertiary_rgb.green,
        1e-5,
        "disabled fill keeps its green",
    );
    assert_close(
        disabled_rgb.blue,
        tertiary_rgb.blue,
        1e-5,
        "disabled fill keeps its blue",
    );
}

/// The tinted binding solves each appearance quadrant against
/// that quadrant's scaffold colour, so a light/dark switch
/// re-solves through ordinary binding resolution.
#[test]
fn tinted_background_solves_each_brightness_against_its_scaffold() {
    let light = CupertinoThemeData::default().with_brightness(CupertinoBrightness::Light);
    let dark = CupertinoThemeData::default().with_brightness(CupertinoBrightness::Dark);
    let binding = CupertinoButton::tinted("Save")
        .resolved_background(&light)
        .expect("tinted background");
    assert_close(
        light.resolved_color(&binding).alpha(),
        bevy_ui_foundation::srgb_matched_alpha(
            light.resolved_primary_color(),
            light.resolved_scaffold_background_color(),
            0.18,
        ),
        1e-5,
        "light tinted alpha solves at 0.18 over the light scaffold",
    );
    assert_close(
        dark.resolved_color(&binding).alpha(),
        bevy_ui_foundation::srgb_matched_alpha(
            dark.resolved_primary_color(),
            dark.resolved_scaffold_background_color(),
            0.26,
        ),
        1e-5,
        "dark tinted alpha solves at 0.26 over the dark scaffold",
    );
}

#[test]
fn press_fades_to_pressed_opacity_and_release_restores_it() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("Save"));
    app.update();

    let activations = observe_activations(&mut app);

    tap_down(&mut app, button);
    let pressed = button_state(&app, button);
    assert!(pressed.pressed, "press starts the held state");
    assert!(pressed.inside);
    assert_close(
        pressed.target_opacity(),
        CUPERTINO_BUTTON_PRESSED_OPACITY,
        1e-5,
        "press target",
    );
    assert_close(pressed.opacity, 1.0, 1e-5, "the fade has not advanced yet");

    // Half of the 120 ms press fade.
    tick(
        &mut app,
        Duration::from_secs_f32(CUPERTINO_BUTTON_PRESS_FADE_SECS / 2.0),
    );
    let halfway = button_state(&app, button).opacity;
    assert!(halfway < 1.0, "the press fade dims the surface");
    assert!(
        halfway > CUPERTINO_BUTTON_PRESSED_OPACITY,
        "the press fade is not finished"
    );

    // The second half reaches the 0.4 pressed opacity and mirrors it into the
    // opacity primitive.
    tick(
        &mut app,
        Duration::from_secs_f32(CUPERTINO_BUTTON_PRESS_FADE_SECS / 2.0),
    );
    assert_close(
        button_state(&app, button).opacity,
        CUPERTINO_BUTTON_PRESSED_OPACITY,
        1e-5,
        "pressed opacity",
    );
    // The UiOpacity mirror carries the scaffold-solved fade value
    // (state keeps Flutter's 0.4; see `solved_fade_opacity`).
    let fade_theme = theme(&app);
    assert_close(
        app.world().get::<UiOpacity>(button).expect("ui opacity").0,
        solved_alpha(
            &fade_theme,
            fade_theme.resolved_primary_color(),
            CUPERTINO_BUTTON_PRESSED_OPACITY,
        ),
        1e-5,
        "ui opacity mirror (scaffold-solved fade)",
    );

    // Releasing inside starts the 180 ms restore but emits nothing
    // itself (F-14): the tap observers only paint the fade; the
    // activation rides the foundation's `GestureActivated`.
    tap_up(&mut app, button);
    app.update();
    assert!(
        activations.lock().expect("activation log").is_empty(),
        "tap-up alone emits no activation (single `GestureActivated` path)"
    );
    let released = button_state(&app, button);
    assert!(!released.pressed);
    assert_close(released.target_opacity(), 1.0, 1e-5, "release target");

    tick(
        &mut app,
        Duration::from_secs_f32(CUPERTINO_BUTTON_RELEASE_FADE_SECS / 2.0),
    );
    let restoring = button_state(&app, button).opacity;
    assert!(restoring > CUPERTINO_BUTTON_PRESSED_OPACITY);
    assert!(restoring < 1.0);

    tick(
        &mut app,
        Duration::from_secs_f32(CUPERTINO_BUTTON_RELEASE_FADE_SECS / 2.0),
    );
    assert_close(
        button_state(&app, button).opacity,
        1.0,
        1e-5,
        "restored opacity",
    );

    // The click activation for this press-release raises
    // `GestureActivated` exactly once — the single emitter (F-14).
    app.world_mut().trigger(GestureActivated { entity: button });
    app.update();
    assert_eq!(
        *activations.lock().expect("activation log"),
        vec![button],
        "press-release emits exactly one activation via `GestureActivated`"
    );

    // A standalone keyboard/semantic activation (no preceding press)
    // emits again — no release-armed swallow flag can eat it (F-14).
    app.world_mut().trigger(GestureActivated { entity: button });
    app.update();
    assert_eq!(
        activations.lock().expect("activation log").len(),
        2,
        "keyboard/semantic activation emits exactly once more"
    );
}

/// The scaffold-solved alpha for `fg` at `nominal` under `theme`.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the sibling button test module in this test crate"
)]
pub(super) fn solved_alpha(
    theme: &CupertinoThemeData,
    fg: bevy::prelude::Color,
    nominal: f32,
) -> f32 {
    bevy_ui_foundation::srgb_matched_alpha(fg, theme.resolved_scaffold_background_color(), nominal)
}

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
    // A theme-derived tinted fill uses the exact colour+alpha
    // solve: primary (0,122,255) at 18% over the white scaffold
    // paints (0,178,255) at alpha 0.362, landing byte-exactly on
    // Flutter's (209,231,255) blend.
    assert_close(tinted_bg.alpha(), 0.362, 0.002, "exact tinted alpha");
    let tinted_rgb = tinted_bg.to_srgba();
    assert_close(tinted_rgb.red, 0.0, 0.004, "exact tinted red");
    assert_close(tinted_rgb.green, 178.0 / 255.0, 0.004, "exact tinted green");
    assert_close(tinted_rgb.blue, 1.0, 0.004, "exact tinted blue");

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
    // Exact solve: light primary (0,122,255) at 18% over the
    // white scaffold is alpha 0.362; dark primary (10,132,255)
    // at 26% over the black scaffold is alpha 0.055.
    assert_close(
        light.resolved_color(&binding).alpha(),
        0.362,
        0.002,
        "light tinted exact alpha at 0.18 over the light scaffold",
    );
    assert_close(
        dark.resolved_color(&binding).alpha(),
        0.055,
        0.002,
        "dark tinted exact alpha at 0.26 over the dark scaffold",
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

/// sRGB channel blend (Flutter's compositing), channels in 0..=1.
fn srgb_blend_rgb(fg: (f32, f32, f32), bg: (f32, f32, f32), alpha: f32) -> (f32, f32, f32) {
    (
        alpha.mul_add(fg.0 - bg.0, bg.0),
        alpha.mul_add(fg.1 - bg.1, bg.1),
        alpha.mul_add(fg.2 - bg.2, bg.2),
    )
}

#[allow(clippy::cast_possible_truncation, reason = "byte rounding helper")]
fn rgb_bytes(rgb: (f32, f32, f32)) -> [i32; 3] {
    [
        (rgb.0 * 255.0).round() as i32,
        (rgb.1 * 255.0).round() as i32,
        (rgb.2 * 255.0).round() as i32,
    ]
}

/// Bevy's linear-space blend of `fg` over opaque `bg`, in sRGB bytes.
#[allow(clippy::cast_possible_truncation, reason = "byte rounding helper")]
fn painted_over(fg: bevy::prelude::Color, bg: bevy::prelude::Color) -> [i32; 3] {
    let fg = fg.to_linear();
    let bg = bg.to_linear();
    let mix = |f: f32, b: f32| {
        let linear = fg.alpha.mul_add(f - b, b);
        let srgb = if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055f32.mul_add(linear.powf(1.0 / 2.4), -0.055)
        };
        (srgb.clamp(0.0, 1.0) * 255.0).round() as i32
    };
    [
        mix(fg.red, bg.red),
        mix(fg.green, bg.green),
        mix(fg.blue, bg.blue),
    ]
}

fn channels(color: bevy::prelude::Color) -> (f32, f32, f32) {
    let s = color.to_srgba();
    (s.red, s.green, s.blue)
}

/// Disabled foregrounds follow Flutter's tuple (maintainer
/// decision over the former readable-grey deviation): plain and
/// tinted paint tertiaryLabel alpha-solved against the fill they
/// stand on, filled keeps the contrasting colour. Painted bytes
/// match Flutter's sRGB composite within the solve fit.
#[test]
fn disabled_foregrounds_paint_flutters_composite() {
    for brightness in [CupertinoBrightness::Light, CupertinoBrightness::Dark] {
        let mode_theme = CupertinoThemeData::default().with_brightness(brightness);
        let scaffold = mode_theme.resolved_scaffold_background_color();
        let tertiary = mode_theme.resolved_color(&CupertinoColors::TERTIARY_LABEL);

        // Plain disabled: tertiaryLabel over the scaffold.
        let mut app = actions_test_app();
        app.world_mut().insert_resource(mode_theme);
        let parent = root(&mut app);
        let plain = spawn_button(
            &mut app,
            parent,
            CupertinoButton::new("Plain").disabled(true),
        );
        let tinted = spawn_button(
            &mut app,
            parent,
            CupertinoButton::tinted("Tinted").disabled(true),
        );
        let filled = spawn_button(
            &mut app,
            parent,
            CupertinoButton::filled("Filled").disabled(true),
        );
        app.update();
        let app_theme = theme(&app);

        let plain_fg = app_theme.resolved_color(
            &app.world()
                .get::<bevy_ui_cupertino::foundations::theme::CupertinoTextColor>(text_child(
                    &app, plain,
                ))
                .expect("plain foreground")
                .0,
        );
        let want_plain = rgb_bytes(srgb_blend_rgb(
            channels(tertiary),
            channels(scaffold),
            tertiary.alpha(),
        ));
        let got_plain = painted_over(plain_fg, scaffold);
        for (g, w) in got_plain.iter().zip(want_plain) {
            assert!(
                (g - w).abs() <= 1,
                "{brightness:?} plain disabled: painted {got_plain:?}, Flutter {want_plain:?}"
            );
        }

        // Tinted disabled: tertiaryLabel over the disabled fill
        // composited over the scaffold.
        let tinted_fg = app_theme.resolved_color(
            &app.world()
                .get::<bevy_ui_cupertino::foundations::theme::CupertinoTextColor>(text_child(
                    &app, tinted,
                ))
                .expect("tinted foreground")
                .0,
        );
        let fill_raw =
            app_theme.resolved_color(&CupertinoButton::tinted("T").disabled(true).disabled_color);
        let fill_painted = srgb_blend_rgb(channels(fill_raw), channels(scaffold), fill_raw.alpha());
        let want_tinted = rgb_bytes(srgb_blend_rgb(
            channels(tertiary),
            fill_painted,
            tertiary.alpha(),
        ));
        let backdrop = bevy::prelude::Color::srgb(fill_painted.0, fill_painted.1, fill_painted.2);
        let got_tinted = painted_over(tinted_fg, backdrop);
        for (g, w) in got_tinted.iter().zip(want_tinted) {
            assert!(
                (g - w).abs() <= 1,
                "{brightness:?} tinted disabled: painted {got_tinted:?}, Flutter {want_tinted:?}"
            );
        }

        // Filled disabled: the contrasting colour verbatim (opaque).
        assert_eq!(
            app.world()
                .get::<bevy_ui_cupertino::foundations::theme::CupertinoTextColor>(text_child(
                    &app, filled
                ),)
                .expect("filled foreground")
                .0,
            app_theme.primary_contrasting_color,
            "{brightness:?} filled disabled keeps the contrasting foreground"
        );
    }
}

/// An explicit translucent foreground wins over the tuple in
/// every state; only its alpha is solved against its backdrop.
#[test]
fn explicit_foreground_wins_and_solves_against_its_backdrop() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let explicit =
        CupertinoButton::new("Save").foreground(CupertinoColors::SYSTEM_RED.with_alpha(0.5));
    let button = spawn_button(&mut app, parent, explicit);
    app.update();
    let theme = theme(&app);
    let binding = app
        .world()
        .get::<bevy_ui_cupertino::foundations::theme::CupertinoTextColor>(text_child(&app, button))
        .expect("explicit foreground")
        .0;
    let resolved = theme.resolved_color(&binding);
    let red = theme.resolved_color(&CupertinoColors::SYSTEM_RED);
    let scaffold = theme.resolved_scaffold_background_color();
    // RGB verbatim (the explicit hue), alpha solved over scaffold.
    let (fr, fg_, fb) = channels(resolved);
    let (rr, rg, rb) = channels(red);
    assert_close(fr, rr, 1e-5, "explicit foreground red verbatim");
    assert_close(fg_, rg, 1e-5, "explicit foreground green verbatim");
    assert_close(fb, rb, 1e-5, "explicit foreground blue verbatim");
    let want = rgb_bytes(srgb_blend_rgb(channels(red), channels(scaffold), 0.5));
    let got = painted_over(resolved, scaffold);
    // Saturated red trades channels in the least-squares alpha
    // solve (measured residual 2/255); the nominal linear alpha
    // misses by over 30/255, which the second assert pins.
    let naive = painted_over(red.with_alpha(0.5), scaffold);
    for (g, w) in got.iter().zip(want) {
        assert!(
            (g - w).abs() <= 3,
            "explicit foreground painted {got:?}, Flutter {want:?}"
        );
    }
    assert!(
        naive
            .iter()
            .zip(want)
            .map(|(g, w)| (g - w).abs())
            .max()
            .unwrap_or(0)
            > 10,
        "nominal alpha unexpectedly matches Flutter: {naive:?} vs {want:?}"
    );
}

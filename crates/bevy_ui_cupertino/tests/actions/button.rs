//! Button tests, split from `actions`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use super::button_solve::solved_alpha;
use super::helpers::spawn_button;
use std::time::Duration;

use accesskit::Role;
use bevy::app::{App, Update};
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::prelude::{TextColor, Val};
use bevy::text::{FontSize, TextFont};
use bevy::ui::{BackgroundColor, BorderRadius, InteractionDisabled, Node};
use bevy_a11y::AccessibilityNode;

use bevy::math::Vec2;
use bevy::picking::pointer::PointerButton;

use bevy_ui_cupertino::components::actions::{
    CUPERTINO_BUTTON_BORDER_RADIUS_DP, CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP,
    CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP,
    CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP, CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP,
    CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP, CUPERTINO_BUTTON_MIN_SIZE_DP,
    CUPERTINO_BUTTON_PRESS_FADE_SECS, CUPERTINO_BUTTON_PRESSED_OPACITY,
    CUPERTINO_BUTTON_RELEASE_FADE_SECS, CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP,
    CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP,
    CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP, CupertinoButton, CupertinoButtonLongPress,
    CupertinoButtonSize, CupertinoButtonState,
};
use bevy_ui_cupertino::foundation::{
    EasingCurve, GestureActivated, GestureLongPressed, GestureTapCancelled, UiOpacity,
    propagate_opacity_system,
};
use bevy_ui_cupertino::foundations::CupertinoBrightness;
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::{
    CupertinoBgColor, CupertinoTargetPlatform, CupertinoTextColor, CupertinoThemeData,
};

use super::common::{
    actions_test_app, assert_close, button_state, node, root, text_child, theme, tick,
};
use super::{observe_activations, tap_down, tap_up};

#[test]
fn button_variants_spawn_with_expected_geometry_and_colors() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let plain = spawn_button(&mut app, parent, CupertinoButton::new("Plain"));
    let tinted = spawn_button(&mut app, parent, CupertinoButton::tinted("Tinted"));
    let filled = spawn_button(&mut app, parent, CupertinoButton::filled("Filled"));
    let disabled = spawn_button(
        &mut app,
        parent,
        CupertinoButton::filled("Disabled").disabled(true),
    );
    app.update();

    let theme = theme(&app);
    // Size derivation (CUP-03): every variant defaults to Large
    // (44 dp min, 12 dp radius) — Flutter's `sizeStyle` default on
    // plain/tinted/filled (`button.dart:76,113,144`) with
    // `kCupertinoButtonMinSize` / `kCupertinoButtonSizeBorderRadius`
    // (`constants.dart:62-88`); Medium is explicit opt-in only.
    for entity in [plain, tinted, filled, disabled] {
        let node = node(&app, entity);
        assert_eq!(node.min_width, Val::Px(CUPERTINO_BUTTON_MIN_SIZE_DP));
        assert_eq!(node.min_height, Val::Px(CUPERTINO_BUTTON_MIN_SIZE_DP));
        assert_eq!(
            node.border_radius,
            BorderRadius::all(Val::Px(CUPERTINO_BUTTON_BORDER_RADIUS_DP)),
            "size-derived corner radius"
        );
        assert_eq!(
            node.padding,
            app.world()
                .get::<CupertinoButton>(entity)
                .expect("button spec")
                .variant
                .default_padding()
        );
    }

    // Plain buttons have no container and use the primary foreground.
    assert!(app.world().get::<CupertinoBgColor>(plain).is_none());
    assert_eq!(
        app.world()
            .get::<CupertinoTextColor>(text_child(&app, plain))
            .expect("plain foreground")
            .0,
        theme.primary_color
    );
    // Tinted buttons paint the primary colour at Flutter's 18 %
    // alpha via the exact colour+alpha solve against the scaffold
    // (see the solved-fills test below).
    let tinted_bg = theme.resolved_color(
        &app.world()
            .get::<CupertinoBgColor>(tinted)
            .expect("tinted background")
            .0,
    );
    assert_close(
        tinted_bg.alpha(),
        bevy_ui_foundation::srgb_exact_color(
            theme.resolved_primary_color(),
            theme.resolved_scaffold_background_color(),
            0.18,
        )
        .alpha(),
        1e-5,
        "tinted background alpha (scaffold-solved)",
    );

    // Filled buttons paint the primary colour and the contrasting foreground.
    assert_eq!(
        app.world()
            .get::<CupertinoBgColor>(filled)
            .expect("filled background")
            .0,
        theme.primary_color
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(filled)
            .expect("resolved filled background")
            .0,
        theme.resolved_primary_color(),
        "the foundations sync resolves the semantic binding"
    );
    assert_eq!(
        app.world()
            .get::<CupertinoTextColor>(text_child(&app, filled))
            .expect("filled foreground")
            .0,
        theme.primary_contrasting_color
    );

    // Disabled contained buttons fall back to the muted fill (its
    // alpha scaffold-solved, RGB verbatim) and the audit label.
    assert!(app.world().get::<InteractionDisabled>(disabled).is_some());
    let tertiary = theme.resolved_color(&CupertinoColors::TERTIARY_SYSTEM_FILL);
    let disabled_bg = theme.resolved_color(
        &app.world()
            .get::<CupertinoBgColor>(disabled)
            .expect("disabled background")
            .0,
    );
    assert_close(
        disabled_bg.alpha(),
        solved_alpha(&theme, tertiary, tertiary.alpha()),
        1e-5,
        "disabled fill alpha (scaffold-solved)",
    );
    // Disabled filled buttons keep Flutter's contrasting
    // foreground in every state (`button.dart:494-499`): following
    // Flutter here, low contrast included, is the maintainer's
    // decision over the former readable-grey deviation.
    assert_eq!(
        app.world()
            .get::<CupertinoTextColor>(text_child(&app, disabled))
            .expect("disabled foreground")
            .0,
        theme.primary_contrasting_color
    );
}

#[test]
fn button_builder_overrides_geometry_and_colors() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let custom = spawn_button(
        &mut app,
        parent,
        CupertinoButton::tinted("Custom")
            .min_size(56.0)
            .border_radius(12.0)
            .pressed_opacity(Some(0.25))
            .background(CupertinoColors::SYSTEM_PINK)
            .foreground(CupertinoColors::WHITE),
    );
    app.update();

    let node = node(&app, custom);
    assert_eq!(node.min_width, Val::Px(56.0));
    assert_eq!(node.min_height, Val::Px(56.0));
    assert_eq!(node.border_radius, BorderRadius::all(Val::Px(12.0)));

    let spec = app
        .world()
        .get::<CupertinoButton>(custom)
        .expect("button spec");
    assert_close(
        spec.pressed_opacity.expect("pressed opacity set"),
        0.25,
        1e-5,
        "custom pressed opacity",
    );
    // Tinted style forces its alpha onto an explicit colour too
    // (0.18 light / 0.26 dark, `button.dart:469-483`), re-solved
    // against the scaffold with the explicit RGB verbatim.
    let custom_theme = theme(&app);
    let custom_bg = custom_theme.resolved_color(
        &app.world()
            .get::<CupertinoBgColor>(custom)
            .expect("explicit background")
            .0,
    );
    let pink = custom_theme.resolved_color(&CupertinoColors::SYSTEM_PINK);
    assert_close(
        custom_bg.alpha(),
        solved_alpha(&custom_theme, pink, 0.18),
        1e-5,
        "explicit tinted alpha (scaffold-solved)",
    );
    assert_eq!(
        app.world()
            .get::<CupertinoTextColor>(text_child(&app, custom))
            .expect("explicit foreground")
            .0,
        CupertinoColors::WHITE
    );
}

#[test]
fn resolved_button_colors_survive_the_opacity_propagation() {
    let mut app = actions_test_app();
    // The gallery registers the opacity propagation primitive; it must not
    // reset the Cupertino-resolved colours of an idle button.
    app.add_systems(Update, propagate_opacity_system);
    let parent = root(&mut app);
    let filled = spawn_button(&mut app, parent, CupertinoButton::filled("Filled"));
    let theme = theme(&app);

    for _ in 0..3 {
        app.update();
    }
    let label = text_child(&app, filled);

    assert_eq!(
        app.world()
            .get::<UiOpacity>(filled)
            .expect("rest opacity")
            .0,
        1.0,
        "an idle button carries its UiOpacity mirror at rest"
    );
    assert_eq!(
        app.world().get::<TextColor>(label).expect("label colour").0,
        theme.resolved_primary_contrasting_color(),
        "the label keeps the resolved foreground"
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(filled)
            .expect("resolved fill")
            .0,
        theme.resolved_primary_color(),
        "the fill keeps the resolved background"
    );
}

#[test]
fn theme_change_under_rest_opacity_repaints_instead_of_losing_to_the_seed() {
    // Regression for the capture race the old spawn-time workaround dodged
    // by never attaching `UiOpacity` at rest: with the theme plugin ordering
    // opacity propagation after the theme-colour sync (the
    // `OpacityPropagationSet` edge) and propagation recapturing authored
    // rewrites, a runtime theme change while `UiOpacity` is active must
    // repaint through the opacity factor instead of freezing the colour
    // present at first capture. Flutter reference: `RenderOpacity`
    // (`rendering/proxy_box.dart:886`) dims whatever the subtree paints
    // now, it does not snapshot the first paint.
    let mut app = actions_test_app();
    app.add_plugins(bevy_ui_cupertino::foundation::UiFoundationPlugin);
    let parent = root(&mut app);
    let filled = spawn_button(&mut app, parent, CupertinoButton::filled("Filled"));
    for _ in 0..3 {
        app.update();
    }
    let before = theme(&app);
    let seeded_fill = before.resolved_primary_color();
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(filled)
            .expect("resolved fill")
            .0,
        seeded_fill,
        "the fill starts at the seeded theme colour"
    );

    // A runtime light/dark switch is the change bound dynamic colours
    // actually re-resolve against (the binding stores the dynamic colour,
    // the theme resource supplies brightness/contrast at resolve time).
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    let after = theme(&app);
    assert_ne!(
        after.resolved_primary_color(),
        seeded_fill,
        "the theme change really moves the resolved fill"
    );
    for _ in 0..3 {
        app.update();
    }

    assert_eq!(
        app.world()
            .get::<BackgroundColor>(filled)
            .expect("repainted fill")
            .0,
        after.resolved_primary_color(),
        "the fill follows the new theme instead of the frozen seed"
    );
    assert_eq!(
        app.world()
            .get::<TextColor>(text_child(&app, filled))
            .expect("repainted label")
            .0,
        after.resolved_primary_contrasting_color(),
        "the label keeps its resolved contrasting colour through the repaint"
    );
    assert_eq!(
        app.world()
            .get::<UiOpacity>(filled)
            .expect("rest opacity")
            .0,
        1.0,
        "the rest opacity itself is untouched by the repaint"
    );
}

#[test]
fn gesture_activated_during_press_is_the_single_emitter() {
    // Real picking order (F-14): the click's `GestureActivated`
    // reaches the widget *before* the foundation's `GestureTapUp`
    // (backend order `PointerClick` -> `Activate` ->
    // `PointerRelease`). It is now the single emitter: it fires the
    // one `CupertinoActivated` for the press-release while the press
    // is still held, and the tap-up that follows only paints the
    // release fade — one click, exactly one activation, in this
    // delivery order as well as the release-first harness order.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("Early"));
    app.update();

    let activations = observe_activations(&mut app);

    tap_down(&mut app, button);
    app.world_mut().trigger(GestureActivated { entity: button });
    app.update();
    assert_eq!(
        *activations.lock().expect("activation log"),
        vec![button],
        "the held press's `GestureActivated` emits the single activation"
    );

    tap_up(&mut app, button);
    app.update();
    assert_eq!(
        activations.lock().expect("activation log").len(),
        1,
        "the following tap-up paints the fade only, no second emission"
    );

    // A standalone keyboard/semantic activation after the release
    // emits again: no swallow flag was armed by the release (F-14).
    app.world_mut().trigger(GestureActivated { entity: button });
    app.update();
    assert_eq!(
        activations.lock().expect("activation log").len(),
        2,
        "standalone activation after release emits exactly once more"
    );
}

#[test]
fn press_fade_uses_ease_in_out_cubic_emphasized() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("Curve"));
    app.update();

    tap_down(&mut app, button);
    let state = button_state(&app, button);
    assert_close(state.fade.duration_secs, 0.12, 1e-5, "120 ms press fade");
    assert_eq!(state.fade.curve, EasingCurve::EmphasizedCubic);

    // CUP-22: Flutter composes the inner leg under the controller's
    // outer `Curves.decelerate` (`button.dart:342-349`), so at 60 ms
    // (t = 0.5) the opacity interpolates by
    // decelerate(emphasized(0.5)): emphasized(0.5) ≈ 0.9506,
    // decelerate(0.9506) ≈ 0.9976, opacity ≈ 1.0 - 0.6 * 0.9976 ≈ 0.4015.
    tick(&mut app, Duration::from_millis(60));
    let opacity = button_state(&app, button).opacity;
    let expected_press_mid = (CUPERTINO_BUTTON_PRESSED_OPACITY - 1.0).mul_add(
        EasingCurve::Decelerate.ease(EasingCurve::EmphasizedCubic.ease(0.5)),
        1.0,
    );
    assert_close(
        opacity,
        expected_press_mid,
        1e-5,
        "decelerate-composed press mid",
    );
    assert!(
        (opacity - 0.4015).abs() < 0.01,
        "decelerate-composed midpoint opacity: {opacity}"
    );

    // CUP-22: releasing mid-press-fade does not replace the running
    // leg — the release target queues behind it (Flutter's `_animate`
    // early-return + `ticker.then` re-check, `button.dart:426-447`).
    tap_up(&mut app, button);
    let queued = button_state(&app, button);
    assert!(!queued.pressed, "release ends the held state");
    assert_close(
        queued.target_opacity(),
        CUPERTINO_BUTTON_PRESSED_OPACITY,
        1e-5,
        "the running press leg still owns the target",
    );
    assert_eq!(
        queued.pending_target_opacity(),
        Some(1.0),
        "the release target is queued behind the press fade"
    );

    // The press leg finishes first (120 ms total), then the queued
    // 180 ms `easeOutCubic` release leg starts from the pressed value.
    tick(&mut app, Duration::from_millis(60));
    let promoted = button_state(&app, button);
    assert_close(
        promoted.opacity,
        CUPERTINO_BUTTON_PRESSED_OPACITY,
        1e-5,
        "press fade completed before the release started",
    );
    assert_eq!(promoted.fade.curve, EasingCurve::EaseOutCubic);
    assert_close(
        promoted.fade.duration_secs,
        0.18,
        1e-5,
        "180 ms release fade",
    );
    assert_close(
        promoted.target_opacity(),
        1.0,
        1e-5,
        "queued release promoted",
    );
    assert_eq!(promoted.pending_target_opacity(), None);

    // Halfway through the release leg (t = 0.5): the controller
    // value is 1 - easeOutCubic(0.5) ≈ 0.1249, shaped by the outer
    // decelerate (≈ 0.234), so the opacity is
    // 1 - 0.6 * 0.234 ≈ 0.859 — the decelerate shapes the value,
    // not the leg progress.
    tick(&mut app, Duration::from_millis(90));
    let restored = button_state(&app, button).opacity;
    let expected_release_mid = (CUPERTINO_BUTTON_PRESSED_OPACITY - 1.0).mul_add(
        EasingCurve::Decelerate.ease(1.0 - EasingCurve::EaseOutCubic.ease(0.5)),
        1.0,
    );
    assert_close(
        restored,
        expected_release_mid,
        1e-5,
        "decelerate(value) release mid",
    );
    assert!(
        (restored - 0.859).abs() < 0.01,
        "decelerate(value) release midpoint opacity: {restored}"
    );
    tick(&mut app, Duration::from_millis(90));
    assert_close(button_state(&app, button).opacity, 1.0, 1e-5, "restored");

    // An unqueued release (press completed first) composes the same way.
    tap_down(&mut app, button);
    tick(&mut app, Duration::from_millis(120));
    assert_close(
        button_state(&app, button).opacity,
        CUPERTINO_BUTTON_PRESSED_OPACITY,
        1e-5,
        "fully pressed",
    );
    tap_up(&mut app, button);
    tick(&mut app, Duration::from_millis(90));
    let restored = button_state(&app, button).opacity;
    let expected_unqueued = (CUPERTINO_BUTTON_PRESSED_OPACITY - 1.0).mul_add(
        EasingCurve::Decelerate.ease(1.0 - EasingCurve::EaseOutCubic.ease(0.5)),
        1.0,
    );
    assert_close(
        restored,
        expected_unqueued,
        1e-5,
        "unqueued release decelerates the controller value",
    );
}

/// A quick tap (release before the press fade advances) finishes
/// the 120 ms press fade-out first, then runs the 180 ms release
/// leg: at 150 ms after the tap the label is still well faded,
/// matching Flutter's `_animate` early-return + completion re-check.
#[test]
fn quick_tap_finishes_press_fade_before_release_fade() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("Quick"));
    app.update();

    tap_down(&mut app, button);
    tap_up(&mut app, button);
    let queued = button_state(&app, button);
    assert_eq!(
        queued.pending_target_opacity(),
        Some(1.0),
        "the release target queues behind the press fade"
    );

    // 150 ms after the tap: press leg (120 ms) done, release leg
    // 30 ms in (t = 1/6): controller value 1 - easeOutCubic(1/6),
    // rendered through the outer decelerate.
    tick(&mut app, Duration::from_millis(150));
    let opacity = button_state(&app, button).opacity;
    let expected = (CUPERTINO_BUTTON_PRESSED_OPACITY - 1.0).mul_add(
        EasingCurve::Decelerate.ease(1.0 - EasingCurve::EaseOutCubic.ease(30.0 / 180.0)),
        1.0,
    );
    assert_close(opacity, expected, 1e-5, "quick-tap opacity at 150 ms");
    assert!(
        opacity < 0.75,
        "quick tap is still faded at 150 ms (was {opacity} with per-leg composition)"
    );
}

#[test]
fn reduced_motion_snaps_button_fades() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("RM"));
    app.update();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .reduced_motion = true;

    tap_down(&mut app, button);
    tick(&mut app, Duration::from_millis(1));
    assert_close(
        button_state(&app, button).opacity,
        CUPERTINO_BUTTON_PRESSED_OPACITY,
        1e-5,
        "reduced motion snaps the press fade",
    );

    tap_up(&mut app, button);
    tick(&mut app, Duration::from_millis(1));
    assert_close(
        button_state(&app, button).opacity,
        1.0,
        1e-5,
        "reduced motion snaps the release fade",
    );
}

#[test]
fn drag_away_cancels_press_without_activation() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("Drag away"));
    app.update();

    let activations = observe_activations(&mut app);

    tap_down(&mut app, button);
    tick(
        &mut app,
        Duration::from_secs_f32(CUPERTINO_BUTTON_PRESS_FADE_SECS),
    );
    assert_close(
        button_state(&app, button).opacity,
        CUPERTINO_BUTTON_PRESSED_OPACITY,
        1e-5,
        "pressed before dragging away",
    );

    // Leaving the button cancels the pending tap.
    app.world_mut()
        .trigger(GestureTapCancelled { entity: button });
    let cancelled = button_state(&app, button);
    assert!(!cancelled.pressed, "drag-away ends the press");
    assert_close(cancelled.target_opacity(), 1.0, 1e-5, "drag-away restores");

    tick(
        &mut app,
        Duration::from_secs_f32(CUPERTINO_BUTTON_RELEASE_FADE_SECS),
    );
    assert_close(
        button_state(&app, button).opacity,
        1.0,
        1e-5,
        "restored after drag",
    );

    // A late release is no longer an activation.
    tap_up(&mut app, button);
    app.update();
    assert!(
        activations.lock().expect("activation log").is_empty(),
        "a cancelled press never activates"
    );

    // Moving outside while held cancels through the pure state machine too.
    tap_down(&mut app, button);
    app.world_mut()
        .get_mut::<CupertinoButtonState>(button)
        .expect("button state")
        .set_inside(false, CUPERTINO_BUTTON_PRESSED_OPACITY);
    let dragged = button_state(&app, button);
    assert!(!dragged.pressed);
    assert!(!dragged.inside, "the state records the pointer left");
    tap_up(&mut app, button);
    app.update();
    assert!(
        activations.lock().expect("activation log").is_empty(),
        "an outside release never activates"
    );
}

#[test]
fn button_accessibility_node_carries_label_role_and_disabled_state() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let enabled = spawn_button(&mut app, parent, CupertinoButton::filled("Save"));
    let disabled = spawn_button(
        &mut app,
        parent,
        CupertinoButton::filled("Cancel").disabled(true),
    );
    app.update();

    let enabled_node = app
        .world()
        .get::<AccessibilityNode>(enabled)
        .expect("enabled button carries an accessibility node");
    assert_eq!(enabled_node.role(), Role::Button);
    assert_eq!(enabled_node.label(), Some("Save"));
    assert!(
        !enabled_node.is_disabled(),
        "an enabled button is not disabled in accessibility"
    );

    let disabled_node = app
        .world()
        .get::<AccessibilityNode>(disabled)
        .expect("disabled button carries an accessibility node");
    assert_eq!(disabled_node.role(), Role::Button);
    assert_eq!(disabled_node.label(), Some("Cancel"));
    assert!(
        disabled_node.is_disabled(),
        "a disabled button announces its disabled state"
    );

    // WP-15/SEM-03 via the foundation preset: enabled buttons
    // advertise Click/Focus; disabled buttons lose Click. (The
    // disabled ScrollIntoView guarantee applies to the preset node
    // itself — covered in the foundation tests; after spawn the
    // upstream `bevy_ui_widgets::Button` sync owns this node and
    // rewrites its actions.)
    assert!(enabled_node.supports_action(accesskit::Action::Click));
    assert!(enabled_node.supports_action(accesskit::Action::Focus));
    assert!(!disabled_node.supports_action(accesskit::Action::Click));
}

#[test]
fn button_spawn_with_nan_text_scale_keeps_the_action_size() {
    // Flutter `TextScaler.linear` asserts a finite, non-negative factor
    // (`painting/text_scaler.dart:127-130`); the port degrades a NaN
    // scale to 1.0 instead, so the 17 pt action style
    // (`cupertino/text_theme.dart` action) spawns at 17 pt, not 0 pt.
    // The resource field is assigned directly here to prove the
    // effective-read repair, not just the builder sanitisation.
    let mut app = actions_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = f32::NAN;
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("Scale"));
    app.update();

    let label = text_child(&app, button);
    let font = app
        .world()
        .get::<TextFont>(label)
        .expect("button label carries a TextFont");
    assert_eq!(font.font_size, FontSize::Px(17.0));
}

#[test]
fn button_sizes_derive_padding_radius_minimum_and_font() {
    // Flutter `kCupertinoButtonPadding` / `...SizeBorderRadius` /
    // `kCupertinoButtonMinSize` (`constants.dart:62-88`): small
    // 12x6/40/28 with the 15 pt actionSmall style, medium 15x10/40/32,
    // large 20x16/12/44 with the 17 pt action style.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let small = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("S").size(CupertinoButtonSize::Small),
    );
    let medium = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("M").size(CupertinoButtonSize::Medium),
    );
    let large = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("L").size(CupertinoButtonSize::Large),
    );
    let rect = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("R").minimum_size(Some((80.0, 30.0))),
    );
    app.update();

    let cases = [
        (
            small,
            CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP,
            CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP,
            bevy::ui::UiRect::axes(
                Val::Px(CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP),
                Val::Px(CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP),
            ),
            15.0,
        ),
        (
            medium,
            CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP,
            CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP,
            bevy::ui::UiRect::axes(
                Val::Px(CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP),
                Val::Px(CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP),
            ),
            17.0,
        ),
        (
            large,
            CUPERTINO_BUTTON_MIN_SIZE_DP,
            CUPERTINO_BUTTON_BORDER_RADIUS_DP,
            bevy::ui::UiRect::axes(
                Val::Px(CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP),
                Val::Px(CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP),
            ),
            17.0,
        ),
    ];
    for (entity, min_dp, radius_dp, padding, font_px) in cases {
        let node = node(&app, entity);
        assert_eq!(node.min_width, Val::Px(min_dp), "min width");
        assert_eq!(node.min_height, Val::Px(min_dp), "min height");
        assert_eq!(node.border_radius, BorderRadius::all(Val::Px(radius_dp)));
        assert_eq!(node.padding, padding);
        let font = app
            .world()
            .get::<TextFont>(text_child(&app, entity))
            .expect("label font");
        assert_eq!(font.font_size, FontSize::Px(font_px), "derived font size");
    }

    // An explicit non-square minimum wins over the size default.
    let rect_node = node(&app, rect);
    assert_eq!(rect_node.min_width, Val::Px(80.0));
    assert_eq!(rect_node.min_height, Val::Px(30.0));
}

#[test]
fn long_press_emits_once_per_hold_and_suppresses_activation() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("Hold").on_long_press(true),
    );
    app.update();
    let activations = observe_activations(&mut app);
    let long_presses = {
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = std::sync::Arc::clone(&seen);
        app.world_mut().entity_mut(button).observe(
            move |event: bevy::ecs::observer::On<CupertinoButtonLongPress>| {
                sink.lock().expect("sink").push(event.entity);
            },
        );
        seen
    };

    tap_down(&mut app, button);
    app.world_mut()
        .trigger(GestureLongPressed { entity: button });
    app.world_mut()
        .trigger(GestureLongPressed { entity: button });
    app.update();
    assert_eq!(
        long_presses.lock().expect("long press log").len(),
        1,
        "one long press per hold phase"
    );

    // The release after a fired long press does not also activate.
    tap_up(&mut app, button);
    app.update();
    assert!(
        activations.lock().expect("activation log").is_empty(),
        "long press suppresses tap activation"
    );

    // A fresh hold can long-press again.
    tap_down(&mut app, button);
    app.world_mut()
        .trigger(GestureLongPressed { entity: button });
    app.update();
    assert_eq!(long_presses.lock().expect("long press log").len(), 2);
}

#[test]
fn keyboard_activation_after_long_press_release_fires() {
    // Regression (F-14 token lifecycle): the long-press token
    // survives the release so the hold's own click activation can
    // still be recognised and consumed — but consuming it retires
    // the token, so the next keyboard/semantic activation fires.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("Hold").on_long_press(true),
    );
    app.update();
    let activations = observe_activations(&mut app);

    tap_down(&mut app, button);
    app.world_mut()
        .trigger(GestureLongPressed { entity: button });
    app.update();
    tap_up(&mut app, button);
    app.update();
    assert!(
        activations.lock().expect("activation log").is_empty(),
        "the long-press release itself does not activate"
    );

    // The follow-up click `GestureActivated` is swallowed by the
    // long-press token (and consumes it); a fresh keyboard
    // activation after it must fire.
    app.world_mut().trigger(GestureActivated { entity: button });
    app.world_mut().trigger(GestureActivated { entity: button });
    app.update();
    assert_eq!(
        *activations.lock().expect("activation log"),
        vec![button],
        "keyboard activation after a long-press release fires exactly once"
    );
}

#[test]
fn drag_end_after_long_press_release_retires_token_without_click() {
    // F-14 token binding: a long-press hold released without any
    // follow-up click activation (outside release) retires its
    // token at `PointerDragEnd` — the press entity always receives
    // it — so the next keyboard/semantic activation is not eaten.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("Hold").on_long_press(true),
    );
    app.update();
    let activations = observe_activations(&mut app);

    tap_down(&mut app, button);
    app.world_mut()
        .trigger(GestureLongPressed { entity: button });
    app.update();
    tap_up(&mut app, button);
    app.world_mut()
        .trigger(bevy::picking::events::PointerDragEnd {
            entity: button,
            pointer: super::common::pointer(),
            button: PointerButton::Primary,
            distance: Vec2::ZERO,
        });
    app.update();
    assert!(
        activations.lock().expect("activation log").is_empty(),
        "the long-press hold itself never activates"
    );
    assert!(
        !button_state(&app, button).long_press_emitted,
        "drag end retired the long-press token"
    );

    app.world_mut().trigger(GestureActivated { entity: button });
    app.update();
    assert_eq!(
        *activations.lock().expect("activation log"),
        vec![button],
        "keyboard activation after the drag-end-retired token fires"
    );
}

#[test]
fn runtime_primary_color_change_repaints_button_bindings() {
    // Regression: spawn copied the primary *value* into the button's
    // background/foreground bindings, so a runtime `primary_color`
    // change never reached the button (the theme sync only
    // re-resolves the copied value).
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let filled = spawn_button(&mut app, parent, CupertinoButton::filled("Filled"));
    let plain = spawn_button(&mut app, parent, CupertinoButton::new("Plain"));
    app.update();
    assert_eq!(
        app.world()
            .get::<CupertinoBgColor>(filled)
            .expect("filled background binding")
            .0,
        theme(&app).primary_color
    );

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .primary_color = CupertinoColors::SYSTEM_RED;
    app.update();

    let theme = theme(&app);
    assert_eq!(
        app.world()
            .get::<CupertinoBgColor>(filled)
            .expect("filled background binding")
            .0,
        CupertinoColors::SYSTEM_RED,
        "filled background follows the runtime primary colour"
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(filled)
            .expect("filled bg")
            .0,
        theme.resolved_color(&CupertinoColors::SYSTEM_RED)
    );
    assert_eq!(
        app.world()
            .get::<CupertinoTextColor>(text_child(&app, plain))
            .expect("plain foreground binding")
            .0,
        CupertinoColors::SYSTEM_RED,
        "plain foreground follows the runtime primary colour"
    );
}

#[test]
fn press_slop_keeps_hold_alive_and_represses_on_return() {
    // Flutter `tapMoveSlop` (70 dp mobile, `constants.dart:94`): the
    // press un-presses outside the inflated bounds but re-presses on
    // return while the pointer stays down.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("Slop").press_slop(CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP),
    );
    app.update();
    let activations = observe_activations(&mut app);

    tap_down(&mut app, button);
    app.world_mut()
        .get_mut::<CupertinoButtonState>(button)
        .expect("button state")
        .set_inside_with_slop(false, CUPERTINO_BUTTON_PRESSED_OPACITY, 70.0);
    let outside = button_state(&app, button);
    assert!(!outside.pressed, "outside the inflated bounds un-presses");
    assert!(outside.held, "the hold survives within the slop");
    assert!(!outside.inside);

    app.world_mut()
        .get_mut::<CupertinoButtonState>(button)
        .expect("button state")
        .set_inside_with_slop(true, CUPERTINO_BUTTON_PRESSED_OPACITY, 70.0);
    let back = button_state(&app, button);
    assert!(back.pressed, "returning inside re-presses");

    // Backend order for the surviving hold: the click's
    // `GestureActivated` lands while re-pressed, then tap-up paints
    // the release fade (F-14 single emitter).
    app.world_mut().trigger(GestureActivated { entity: button });
    tap_up(&mut app, button);
    app.update();
    assert_eq!(
        *activations.lock().expect("activation log"),
        vec![button],
        "release after re-press activates exactly once"
    );
}

#[test]
fn press_slop_default_resolves_from_the_theme_target_platform() {
    // Flutter's `tapMoveSlop()` reads the runtime platform
    // (`button.dart:301-308`): spawn resolves the default from the
    // theme's effective target platform, and an explicit builder
    // value wins on any platform.
    let mut app = actions_test_app();
    let parent = root(&mut app);

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .platform = Some(CupertinoTargetPlatform::Ios);
    let mobile = spawn_button(&mut app, parent, CupertinoButton::new("Slop"));
    app.update();
    assert_eq!(
        app.world()
            .get::<CupertinoButton>(mobile)
            .expect("button component")
            .press_slop,
        70.0,
        "iOS theme resolves the 70 dp mobile slop on this host"
    );

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .platform = Some(CupertinoTargetPlatform::Linux);
    let desktop = spawn_button(&mut app, parent, CupertinoButton::new("Slop"));
    app.update();
    assert_eq!(
        app.world()
            .get::<CupertinoButton>(desktop)
            .expect("button component")
            .press_slop,
        0.0,
        "desktop theme resolves exact bounds"
    );

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .platform = Some(CupertinoTargetPlatform::Ios);
    let explicit = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("Slop").press_slop(12.0),
    );
    app.update();
    assert_eq!(
        app.world()
            .get::<CupertinoButton>(explicit)
            .expect("button component")
            .press_slop,
        12.0,
        "explicit builder slop wins over the platform default"
    );
}

#[test]
fn disabled_button_emits_nothing() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("Disabled").disabled(true),
    );
    app.update();

    let activations = observe_activations(&mut app);

    tap_down(&mut app, button);
    let state = button_state(&app, button);
    assert!(!state.pressed, "disabled buttons ignore the press");
    assert_close(state.opacity, 1.0, 1e-5, "disabled buttons do not fade");

    tap_up(&mut app, button);
    app.world_mut().trigger(GestureActivated { entity: button });
    tick(&mut app, Duration::from_millis(200));

    assert!(
        activations.lock().expect("activation log").is_empty(),
        "disabled buttons emit zero events"
    );
    assert_close(button_state(&app, button).opacity, 1.0, 1e-5, "no fade");
}

#[test]
fn button_content_variants_replace_label_and_icon() {
    // WP-11/C11: `content(...)` is Flutter's `child: Widget` — text
    // content renders (and labels semantics), icon content renders
    // its glyph, and entity content reparents its subtree; the
    // legacy label/icon pair is untouched when content is absent.
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ui::widget::Text;
    use bevy_ui_cupertino::components::content::CupertinoWidgetContent;
    use bevy_ui_cupertino::foundations::icons::{CupertinoIcon, CupertinoIconGlyph};

    let mut app = actions_test_app();
    let parent = root(&mut app);

    let text_button = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("Fallback").content(CupertinoWidgetContent::text("Custom")),
    );
    let icon_button = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("IconLabel")
            .content(CupertinoWidgetContent::icon(CupertinoIcon::Settings)),
    );
    let named_icon_button = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("NamedIconLabel")
            .content(CupertinoWidgetContent::named_icon("umbrella_fill")),
    );
    let subtree = app.world_mut().spawn(Node::default()).id();
    let entity_button = spawn_button(
        &mut app,
        parent,
        CupertinoButton::new("EntityLabel").content(CupertinoWidgetContent::entity(subtree)),
    );
    app.update();

    let texts_of = |app: &App, root: Entity| -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![root];
        while let Some(entity) = stack.pop() {
            if let Some(text) = app.world().get::<Text>(entity) {
                out.push(text.0.clone());
            }
            if let Some(children) = app.world().get::<Children>(entity) {
                stack.extend(children.iter().copied());
            }
        }
        out
    };
    assert_eq!(texts_of(&app, text_button), vec!["Custom".to_owned()]);
    assert_eq!(
        app.world()
            .get::<CupertinoButton>(text_button)
            .expect("button component")
            .content,
        Some(CupertinoWidgetContent::text("Custom"))
    );
    assert_eq!(
        texts_of(&app, icon_button),
        vec![CupertinoIcon::Settings.glyph().to_owned()]
    );
    // WP-4/C-04: named content resolves through the generated catalog
    // (`umbrella_fill`, `U+F889` in Flutter `icons.dart`), beyond the
    // typed `CupertinoIcon` subset.
    assert_eq!(
        texts_of(&app, named_icon_button),
        vec!["\u{f889}".to_owned()]
    );
    let glyphs: Vec<_> = {
        let mut found = Vec::new();
        let mut stack = vec![icon_button];
        while let Some(entity) = stack.pop() {
            if app.world().get::<CupertinoIconGlyph>(entity).is_some() {
                found.push(entity);
            }
            if let Some(children) = app.world().get::<Children>(entity) {
                stack.extend(children.iter().copied());
            }
        }
        found
    };
    assert_eq!(glyphs.len(), 1);
    assert_eq!(
        app.world()
            .get::<ChildOf>(subtree)
            .expect("re-parented")
            .parent(),
        entity_button,
        "entity content is re-parented under the button root"
    );
    assert!(
        texts_of(&app, entity_button).is_empty(),
        "entity content replaces the label rendering"
    );
}

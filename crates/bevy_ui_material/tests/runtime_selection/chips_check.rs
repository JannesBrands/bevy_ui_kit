//! Chip checkmark stroke geometry, colour, avatar scrim, and idle-cost
//! tests (extracted from `chips.rs` for the per-file size limit).

use super::super::common::{
    activate, children_of, chip_state, current_theme, root, test_app, tick,
};
use super::{px_width, stroke_color, stroke_entities};

use std::time::Duration;

use bevy::app::App;
use bevy::prelude::{Entity, Node};
use bevy::ui::{BackgroundColor, Display, Val};

use bevy_ui_material::components::selection::{Md3Chip, Md3ChipKind};
use bevy_ui_material::foundations::color::SemanticToken;

/// Flutter draws the checkmark stroke by stroke over the 150 ms
/// forward interval tail (`chip.dart:2194-2205`): nothing before 45 ms
/// of the 195 ms run, the short leg complete and the long leg partial
/// at 100 ms, and an interruption into reverse fades the full path
/// through the transparent-to-paint tween (`chip.dart:2170-2182`).
#[test]
fn chip_checkmark_stroke_geometry_over_time_and_interruption() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Extras", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let (short, long) = stroke_entities(&app, chip);
    let full_short = 3.75_f32.hypot(3.75) + 2.0 * 20.0 / 24.0 / 2.0;
    let full_long = 6.75_f32.hypot(6.75) - 2.0 * 20.0 / 24.0 / 2.0;

    activate(&mut app, chip);
    tick(&mut app, Duration::from_millis(30));
    assert_eq!(
        px_width(&app, short),
        0.0,
        "no stroke before the interval tail"
    );
    assert_eq!(px_width(&app, long), 0.0);
    tick(&mut app, Duration::from_millis(70));
    assert!(
        (px_width(&app, short) - full_short).abs() < 0.01,
        "short leg complete at 100 ms, got {}",
        px_width(&app, short)
    );
    let mid_long = px_width(&app, long);
    assert!(
        mid_long < full_long,
        "long leg not yet full at 100 ms, got {mid_long} of {full_long}"
    );
    // The plate shifts left by the drawer deficit (Flutter offsets
    // the avatar box by `scaledWidth - fullWidth`, `chip.dart:2087`):
    // at 100 ms the drawer is ~93% open, so the deficit is ~1.4 dp.
    let paint = children_of(&app, chip)[0];
    let slot = children_of(&app, paint)[0];
    let plate = children_of(&app, slot)[0];
    let plate_left = match app.world().get::<Node>(plate).expect("plate").left {
        Val::Px(px) => px,
        other => panic!("plate left must be px, got {other:?}"),
    };
    assert!(
        (-2.0..-0.8).contains(&plate_left),
        "plate shifted left by the drawer deficit at 100 ms, got {plate_left}"
    );
    // Leg directions: short down-right at 45 deg, long up-right at -45 deg.
    let short_rot = app
        .world()
        .get::<bevy::ui::UiTransform>(short)
        .expect("short transform")
        .rotation
        .sin_cos();
    let long_rot = app
        .world()
        .get::<bevy::ui::UiTransform>(long)
        .expect("long transform")
        .rotation
        .sin_cos();
    // `Rot2::sin_cos` returns (sin, cos); at +/-45 deg both are ~0.707.
    assert!(
        (short_rot.0 - std::f32::consts::FRAC_PI_4.sin()).abs() < 0.05,
        "short leg angle sin {}",
        short_rot.0
    );
    assert!(
        (long_rot.0 + std::f32::consts::FRAC_PI_4.sin()).abs() < 0.05,
        "long leg angle sin {}",
        long_rot.0
    );

    // Interrupt into reverse from mid-draw: the reverse interval
    // (top 50 ms of the controller) evaluates to 0 here, so the fade
    // tween paints the transparent end of the tween.
    activate(&mut app, chip);
    tick(&mut app, Duration::from_millis(10));
    assert_eq!(
        stroke_color(&app, long),
        bevy::color::Color::NONE,
        "interrupted reverse below the reverse interval paints nothing"
    );
    // Interrupt back forward: drawing resumes from the current
    // controller value, partial again rather than restarted.
    activate(&mut app, chip);
    tick(&mut app, Duration::from_millis(10));
    assert!(
        px_width(&app, long) < full_long,
        "resumed forward draw is partial, got {}",
        px_width(&app, long)
    );
    tick(&mut app, Duration::from_millis(300));
    assert!(
        (px_width(&app, long) - full_long).abs() < 0.01,
        "settles full"
    );
    let scheme = current_theme(&app).color_scheme();
    assert_eq!(
        stroke_color(&app, long),
        scheme.color(SemanticToken::OnSecondaryContainer),
        "settled selected filter checkmark uses the framework paint colour"
    );
}

/// The checkmark paint colour follows widget colour over theme token
/// over the framework row (and the disabled tint while disabled), and
/// re-solves when the theme flips light/dark at runtime.
#[test]
fn chip_checkmark_custom_colour_dark_switch_and_disabled() {
    use bevy::color::Alpha as _;
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let custom = bevy::color::Color::srgb(0.9, 0.1, 0.2);
    let custom_chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Custom", Md3ChipKind::Filter)
            .selected(true)
            .checkmark_color(custom)
            .spawn(&mut commands, parent, &theme)
    };
    let plain_chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Plain", Md3ChipKind::Filter)
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    let disabled_chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Disabled", Md3ChipKind::Filter)
            .selected(true)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let (_, custom_long) = stroke_entities(&app, custom_chip);
    let (_, plain_long) = stroke_entities(&app, plain_chip);
    let (_, disabled_long) = stroke_entities(&app, disabled_chip);
    assert_eq!(
        stroke_color(&app, custom_long),
        custom,
        "widget colour wins"
    );
    let light = current_theme(&app).color_scheme();
    assert_eq!(
        stroke_color(&app, plain_long),
        light.color(SemanticToken::OnSecondaryContainer)
    );
    let disabled_alpha = stroke_color(&app, disabled_long).alpha();
    assert!(
        (0.3..0.7).contains(&disabled_alpha),
        "disabled checkmark paints the 38% content tint, alpha {disabled_alpha}"
    );
    assert!(
        px_width(&app, disabled_long) > 0.0,
        "disabled selected draws"
    );

    // Runtime light/dark switch recolours the framework chip but not
    // the widget-coloured one.
    app.world_mut()
        .resource_mut::<bevy_ui_material::Md3Theme>()
        .system_is_dark = true;
    for _ in 0..3 {
        app.update();
    }
    let dark = current_theme(&app).color_scheme();
    assert_eq!(
        stroke_color(&app, plain_long),
        dark.color(SemanticToken::OnSecondaryContainer),
        "dark switch recolours the checkmark"
    );
    assert_eq!(
        stroke_color(&app, custom_long),
        custom,
        "widget colour survives the theme switch"
    );
    // And it survives a deselect/select round trip.
    activate(&mut app, custom_chip);
    tick(&mut app, Duration::from_millis(300));
    activate(&mut app, custom_chip);
    tick(&mut app, Duration::from_millis(300));
    assert_eq!(stroke_color(&app, custom_long), custom);
}

/// Over an avatar the checkmark paints on top of the avatar with the
/// selection scrim (`chip.dart:2209-2228`): the avatar box stays fully
/// open, the scrim darkens it with the checkmark value, and the slot
/// node reserves no width.
#[test]
fn chip_avatar_checkmark_paints_over_avatar_with_scrim() {
    use bevy::color::Alpha as _;
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .avatar()
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, chip)[0];
    let paint_children = children_of(&app, paint);
    let slot = paint_children[0];
    let avatar = paint_children[1];
    let avatar_children = children_of(&app, avatar);
    let scrim = avatar_children[1];
    let settled_scrim_alpha = stroke_color(&app, scrim).alpha();
    let (_, long) = stroke_entities(&app, chip);

    assert_eq!(
        app.world().get::<Node>(avatar).expect("avatar").width,
        Val::Px(20.0),
        "avatar box stays open under the checkmark"
    );
    assert_eq!(
        app.world().get::<Node>(slot).expect("slot").display,
        Display::None,
        "the checkmark slot reserves no width over an avatar"
    );
    assert!(
        settled_scrim_alpha > 0.0,
        "selection scrim paints over the settled avatar, alpha {settled_scrim_alpha}"
    );
    assert!(px_width(&app, long) > 0.0, "check drawn over the avatar");

    activate(&mut app, chip);
    tick(&mut app, Duration::from_millis(25));
    assert_eq!(
        app.world().get::<Node>(avatar).expect("avatar").width,
        Val::Px(20.0),
        "avatar stays open while deselecting"
    );
    let fading_scrim_alpha = stroke_color(&app, scrim).alpha();
    assert!(
        fading_scrim_alpha < settled_scrim_alpha,
        "scrim fades back with the reverse value ({fading_scrim_alpha} of {settled_scrim_alpha})"
    );
    tick(&mut app, Duration::from_millis(300));
    assert_eq!(
        stroke_color(&app, scrim),
        bevy::color::Color::NONE,
        "settled deselected avatar carries no scrim"
    );
}

/// Settled chips must cause no per-frame writes: the slot, strokes and
/// scrim change ticks stay put over idle frames in both selection
/// states.
#[test]
fn chip_checkmark_strokes_idle_at_rest_do_not_change_ticks() {
    use bevy::ecs::change_detection::DetectChanges as _;
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let selected_chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("On", Md3ChipKind::Filter)
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    let unselected_chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Off", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let tick_of = |app: &App, entity: Entity, bg: bool| {
        let world_entity = app.world().entity(entity);
        if bg {
            world_entity
                .get_ref::<BackgroundColor>()
                .map_or(0, |c| c.last_changed().get())
        } else {
            world_entity
                .get_ref::<Node>()
                .map_or(0, |c| c.last_changed().get())
        }
    };
    let mut watched: Vec<(Entity, bool)> = Vec::new();
    for chip in [selected_chip, unselected_chip] {
        let paint = children_of(&app, chip)[0];
        let slot = children_of(&app, paint)[0];
        let (short, long) = stroke_entities(&app, chip);
        watched.push((slot, false));
        watched.push((short, true));
        watched.push((long, true));
        watched.push((short, false));
    }
    let before: Vec<u32> = watched
        .iter()
        .map(|(entity, bg)| tick_of(&app, *entity, *bg))
        .collect();
    for _ in 0..5 {
        app.update();
    }
    let after: Vec<u32> = watched
        .iter()
        .map(|(entity, bg)| tick_of(&app, *entity, *bg))
        .collect();
    assert_eq!(before, after, "settled chip strokes must not be rewritten");
}

/// Reduced motion shows the final checkmark state at once in both
/// directions.
#[test]
fn chip_checkmark_reduced_motion_snaps() {
    let mut app = test_app();
    let parent = root(&mut app);
    app.world_mut()
        .resource_mut::<bevy_ui_material::Md3Theme>()
        .reduced_motion = true;
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Extras", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let (_, long) = stroke_entities(&app, chip);
    activate(&mut app, chip);
    tick(&mut app, Duration::from_millis(10));
    assert!(
        px_width(&app, long) > 8.0,
        "reduced motion draws the full long leg at once, got {}",
        px_width(&app, long)
    );
    activate(&mut app, chip);
    tick(&mut app, Duration::from_millis(10));
    assert_eq!(
        stroke_color(&app, long),
        bevy::color::Color::NONE,
        "reduced motion clears the checkmark at once"
    );
}

/// WP-5/Z-11: a custom `select_duration_secs` shortens the select run
/// measurably (deterministic time advance like the reverse-run test
/// below); the framework default is 195 ms (`chip.dart:42`).
#[test]
fn chip_custom_select_duration_completes_sooner() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Filter", Md3ChipKind::Filter)
            .select_duration_secs(0.05)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(chip_state(&app, chip).select_duration_secs, 0.05);
    let (short, long) = stroke_entities(&app, chip);
    // Full leg widths at the 20 dp avatar box: short leg
    // hypot(3.75, 3.75) + half-stroke joint extension, long leg
    // hypot(6.75, 6.75) + extension (`chip.dart:2191-2193,2179`).
    let full_short = 3.75_f32.hypot(3.75) + 2.0 * 20.0 / 24.0 / 2.0;
    let full_long = 6.75_f32.hypot(6.75) - 2.0 * 20.0 / 24.0 / 2.0;

    activate(&mut app, chip);
    assert!(chip_state(&app, chip).selected);
    tick(&mut app, Duration::from_millis(30));
    let mid_long = px_width(&app, long);
    assert!(
        mid_long > 0.0 && mid_long < full_long,
        "mid-run inside the custom 50 ms controller, got long leg {mid_long} of {full_long}"
    );
    tick(&mut app, Duration::from_millis(30));
    assert!(
        (px_width(&app, short) - full_short).abs() < 0.01,
        "the custom run settles the short leg at 50 ms, well before the 195 ms default"
    );
    assert!(
        (px_width(&app, long) - full_long).abs() < 0.01,
        "the custom run settles the long leg at 50 ms"
    );
}

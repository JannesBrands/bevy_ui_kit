//! Switch tests, split from `selection`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use super::helpers::switch_state;
use accesskit::{Role, Toggled};
use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::events::PointerDragEnd;
use bevy::picking::pointer::PointerButton;
use bevy::ui::Val;
use bevy_a11y::AccessibilityNode;
use std::time::Duration;

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoSwitch, CupertinoSwitchChanged, CupertinoSwitchState,
    SWITCH_HEIGHT_DP, SWITCH_THUMB_DIAMETER_DP, SWITCH_THUMB_STRETCHED_DIAMETER_DP,
    SWITCH_TRACK_HEIGHT_DP, SWITCH_TRACK_WIDTH_DP, SWITCH_WIDTH_DP, switch_active_track_color,
    switch_thumb_geometry,
};
use bevy_ui_cupertino::foundation::motion::{AnimationStatus, EasingCurve};
use bevy_ui_cupertino::foundations::{
    CupertinoBgColor, CupertinoBrightness, CupertinoColors, CupertinoDynamicColor,
    CupertinoHapticKind, CupertinoHapticRequested, CupertinoThemeData,
};

use super::common::{node, px, selection_test_app, spawn_widget, theme, tick};
use super::{activate, child_with, collect, collected, drag, press, release};

// ── CupertinoSwitch ───────────────────────────────────────────────────

#[test]
fn switch_geometry_matches_ios_metrics() {
    assert_eq!(SWITCH_WIDTH_DP, 59.0);
    assert_eq!(SWITCH_HEIGHT_DP, 39.0);
    assert_eq!(SWITCH_TRACK_WIDTH_DP, 51.0);
    assert_eq!(SWITCH_TRACK_HEIGHT_DP, 31.0);
    // Flutter reference: `_kThumbRadius = 14.0` (28 dp diameter) and
    // `_kThumbExtensionFactor = 7.0` (35 dp stretched width) in
    // `cupertino/switch.dart`.
    assert_eq!(SWITCH_THUMB_DIAMETER_DP, 28.0);
    assert_eq!(SWITCH_THUMB_STRETCHED_DIAMETER_DP, 35.0);

    // Resting thumb: 1.5 dp inset ((31 - 28) / 2), 20 dp of travel.
    assert_eq!(switch_thumb_geometry(0.0, 0.0), (1.5, 28.0));
    assert_eq!(switch_thumb_geometry(0.5, 0.0), (11.5, 28.0));
    assert_eq!(switch_thumb_geometry(1.0, 0.0), (21.5, 28.0));

    // Stretched thumb: anchored on the resting edge, 7 dp longer.
    assert_eq!(switch_thumb_geometry(0.0, 1.0), (1.5, 35.0));
    assert_eq!(switch_thumb_geometry(1.0, 1.0), (14.5, 35.0));

    // Out-of-range inputs clamp.
    assert_eq!(
        switch_thumb_geometry(2.0, 2.0),
        switch_thumb_geometry(1.0, 1.0)
    );
}

#[test]
fn spawned_switch_lays_out_track_and_thumb() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });

    assert_eq!(node(&app, switch).width, Val::Px(SWITCH_WIDTH_DP));
    assert_eq!(node(&app, switch).height, Val::Px(SWITCH_HEIGHT_DP));

    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    assert_eq!(node(&app, track).width, Val::Px(SWITCH_TRACK_WIDTH_DP));
    assert_eq!(node(&app, track).height, Val::Px(SWITCH_TRACK_HEIGHT_DP));

    let thumb = child_with(&app, switch, CupertinoControlPart::SwitchThumb);
    assert_eq!(node(&app, thumb).width, Val::Px(SWITCH_THUMB_DIAMETER_DP));
    assert_eq!(node(&app, thumb).left, Val::Px(1.5));
    assert_eq!(node(&app, thumb).top, Val::Px(1.5));
}

#[test]
fn switch_tap_toggles_and_emits_payload() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    activate(&mut app, switch);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(state.value);
        // The tap starts the absolute 200 ms controller run towards
        // `1.0` (`widgets/toggleable.dart:194-211`); with the frozen
        // test clock the raw value has not advanced yet.
        assert_eq!(state.position.status(), AnimationStatus::Forward);
        assert_eq!(state.position.value(), 0.0);
    }
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );

    activate(&mut app, switch);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(!state.value);
        // Reversing from raw `0.0` completes immediately (proportional
        // share of the 200 ms run is zero), settling dismissed at `0`.
        assert_eq!(state.position.status(), AnimationStatus::Dismissed);
        assert_eq!(state.position_value(), 0.0);
    }
    assert_eq!(
        collected(&events).last(),
        Some(&CupertinoSwitchChanged {
            entity: switch,
            value: false,
        })
    );
}

#[test]
fn switch_tap_press_release_then_activate_toggles_once() {
    // A tap without drag movement commits nothing at release; the
    // semantic activation that follows (Bevy's `PointerClick` ->
    // `Activate`) performs the single toggle.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press(&mut app, switch, 8.0);
    release(&mut app, switch);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(
            !state.value,
            "release without drag movement commits nothing"
        );
        assert!(!state.pressed);
    }
    assert_eq!(collected(&events), [] as [CupertinoSwitchChanged; 0]);

    activate(&mut app, switch);
    let state = app
        .world()
        .entity(switch)
        .get::<CupertinoSwitchState>()
        .expect("switch state");
    assert!(state.value);
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive press-reaction-drag-release-settle scenario"
)]
fn switch_drag_toggles_and_stretches_thumb() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);
    let thumb = child_with(&app, switch, CupertinoControlPart::SwitchThumb);

    press(&mut app, switch, 8.0);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(state.pressed);
        // The 300 ms reaction has not advanced yet: the thumb is still at
        // its resting 28 dp width.
        assert_eq!(state.thumb_geometry().1, SWITCH_THUMB_DIAMETER_DP);
    }
    assert_eq!(node(&app, thumb).width, Val::Px(SWITCH_THUMB_DIAMETER_DP));

    // The tap recognizer's 100 ms deadline (`kPressTimeout`) gates
    // the reaction: at 90 ms the thumb is still at rest.
    tick(&mut app, Duration::from_millis(90));
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert_eq!(state.reaction_value(), 0.0, "reaction before the deadline");
        assert_eq!(state.thumb_geometry().1, SWITCH_THUMB_DIAMETER_DP);
    }
    // Past the deadline the 300 ms reaction runs: 150 ms after it
    // starts (250 ms after the press) it is halfway,
    // `Curves.fastOutSlowIn(0.5) ≈ 0.7756`, so the thumb has
    // stretched by ~5.43 of its 7 dp extension.
    tick(&mut app, Duration::from_millis(160));
    tick(&mut app, Duration::from_millis(150));
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(
            (state.reaction_value() - 0.7756).abs() < 0.01,
            "reaction 150 ms after the deadline: {}",
            state.reaction_value()
        );
        assert!(
            (state.thumb_geometry().1 - 7.0f32.mul_add(0.7756, 28.0)).abs() < 0.1,
            "thumb width 150 ms after the deadline: {}",
            state.thumb_geometry().1
        );
    }
    assert!(
        (px(node(&app, thumb).width) - 7.0f32.mul_add(0.7756, 28.0)).abs() < 0.15,
        "painted thumb width 150 ms after the deadline: {}",
        px(node(&app, thumb).width)
    );

    // 40 px of a 51 px track is ~0.78, past the 0.7 commit threshold
    // (`_kDragCommitThreshold`, `switch.dart:41`). Flutter reference:
    // nothing commits mid-drag — the value (and `onChanged`) only
    // change at drag end (`switch.dart:634-649`); the crossing only
    // flips the transient drag value and starts the 200 ms position
    // controller (`switch.dart:618-628`). The thumb does NOT track
    // the pointer 1:1 (CUP-05): with the frozen test clock the raw
    // controller is still at `0.0` right after the crossing.
    drag(&mut app, switch, 40.0);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(!state.value, "no commit while the drag is in flight");
        assert!(state.drag_value, "the transient drag value proposes on");
        assert_eq!(
            state.position.status(),
            AnimationStatus::Forward,
            "the crossing started the controller run towards on"
        );
        assert_eq!(
            state.position_value(),
            0.0,
            "the thumb has not followed the finger (no 1:1 tracking): {}",
            state.position_value()
        );
    }
    assert_eq!(
        collected(&events),
        [] as [CupertinoSwitchChanged; 0],
        "no event before release"
    );

    release(&mut app, switch);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(state.value, "release commits the drag value");
        assert_eq!(state.position.status(), AnimationStatus::Forward);
    }
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(!state.pressed);
    }
    // The reaction releases (flipped ease) and the position settles on.
    // (Two ticks: Bevy clamps one frame's virtual delta to 250 ms.)
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::from_millis(200));
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert_eq!(state.thumb_geometry().1, SWITCH_THUMB_DIAMETER_DP);
        assert_eq!(state.position.value(), 1.0);
    }
    assert_eq!(node(&app, thumb).width, Val::Px(SWITCH_THUMB_DIAMETER_DP));
}

/// Triggers a primary pointer drag end at the given travel, as Bevy's
/// picking backend dispatches it to the press entity on release.
fn drag_end(app: &mut App, entity: Entity, distance_x: f32) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: super::pointer_at(8.0 + distance_x),
        button: PointerButton::Primary,
        distance: Vec2::new(distance_x, 0.0),
    });
    app.update();
}

#[test]
fn switch_drag_end_without_release_commits_drag_value() {
    // Regression: Bevy targets `PointerRelease` at the entities
    // hovered in the previous frame, so a drag whose release lands
    // outside the switch bounds (44 dp of travel from the centre of
    // a 59 dp switch) never delivers the release to the switch. The
    // commit must ride `PointerDragEnd`, which targets the press
    // entity wherever the pointer ends — Flutter's `_handleDragEnd`
    // commits on release anywhere (`switch.dart:634-649`).
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press(&mut app, switch, 8.0);
    drag(&mut app, switch, 40.0);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(!state.value, "no commit while the drag is in flight");
        assert!(state.drag_value, "the transient drag value proposes on");
    }
    assert_eq!(collected(&events), [] as [CupertinoSwitchChanged; 0]);

    // No `release` trigger: the release happened outside the switch,
    // so only the drag end reaches it.
    drag_end(&mut app, switch, 40.0);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(state.value, "drag end commits the drag value");
        assert!(!state.pressed);
    }
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );
}

#[test]
fn switch_drag_end_after_release_does_not_double_commit() {
    // A release landing back inside the switch is followed by the
    // same drag's `PointerDragEnd` (Bevy dispatches both, release
    // first); the pair must still commit exactly once.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press(&mut app, switch, 8.0);
    drag(&mut app, switch, 40.0);
    release(&mut app, switch);
    drag_end(&mut app, switch, 40.0);

    let state = app
        .world()
        .entity(switch)
        .get::<CupertinoSwitchState>()
        .expect("switch state");
    assert!(state.value);
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }],
        "release + drag-end commit exactly once"
    );
}

#[test]
fn switch_drag_is_mirrored_in_rtl() {
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = bevy_ui_cupertino::foundations::CupertinoTextDirection::Rtl;
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    // A rightward drag is a leftward value change in RTL: no toggle.
    press(&mut app, switch, 8.0);
    drag(&mut app, switch, 40.0);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(!state.value);
    }
    assert_eq!(collected(&events), [] as [CupertinoSwitchChanged; 0]);
    release(&mut app, switch);

    // A leftward drag is rightward in reading direction: it proposes
    // "on" mid-drag but commits only at release.
    press(&mut app, switch, 8.0);
    drag(&mut app, switch, -40.0);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(!state.value, "no commit before release");
        assert!(state.drag_value);
    }
    assert_eq!(collected(&events), [] as [CupertinoSwitchChanged; 0]);
    release(&mut app, switch);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(state.value);
    }
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );
}

#[test]
fn switch_accessibility_node_mirrors_the_toggled_state() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    app.update();

    let toggled_of = |app: &App, switch: Entity| {
        let node = app
            .world()
            .entity(switch)
            .get::<AccessibilityNode>()
            .expect("switch accessibility node");
        assert_eq!(node.role(), Role::Switch);
        node.toggled()
    };

    assert_eq!(
        toggled_of(&app, switch),
        Some(Toggled::False),
        "an off switch announces toggled=false"
    );

    activate(&mut app, switch);
    assert_eq!(
        toggled_of(&app, switch),
        Some(Toggled::True),
        "activating the switch flips the announced toggled state"
    );

    activate(&mut app, switch);
    assert_eq!(toggled_of(&app, switch), Some(Toggled::False));
}

#[test]
fn switch_disabled_ignores_every_input() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false)
            .disabled()
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    activate(&mut app, switch);
    press(&mut app, switch, 8.0);
    drag(&mut app, switch, 40.0);
    release(&mut app, switch);

    let state = app
        .world()
        .entity(switch)
        .get::<CupertinoSwitchState>()
        .expect("switch state");
    assert!(!state.value);
    assert!(!state.pressed);
    assert_eq!(collected(&events), [] as [CupertinoSwitchChanged; 0]);
}

#[test]
fn switch_animation_eases_over_200ms() {
    // Flutter model: an absolute linear `AnimationController` over
    // 200 ms (`switch.dart:502`, `widgets/toggleable.dart:154-163`)
    // under a `CurvedAnimation` (`Curves.ease` forward,
    // `Curves.ease.flipped` in reverse, `switch.dart:504-506`). The
    // raw controller midpoint is `0.5`; the painted (curved) midpoint
    // differs per direction.
    let mut state = CupertinoSwitchState::new(false);
    assert!(state.toggle());
    assert_eq!(state.position.status(), AnimationStatus::Forward);
    assert_eq!(state.position.duration_secs, 0.2);

    // Forward: raw 0.5 at 100 ms, curved by `Curves.ease` =
    // Cubic(0.25, 0.1, 0.25, 1): ease(0.5) ≈ 0.8024.
    assert!(state.advance(0.1, false));
    assert!(
        (state.position.value() - 0.5).abs() < 1e-3,
        "raw controller midpoint: {}",
        state.position.value()
    );
    assert!(
        (state.position_value() - 0.8024).abs() < 1e-3,
        "forward curved midpoint: {}",
        state.position_value()
    );
    assert!(
        (state.position_value() - EasingCurve::Ease.ease(0.5)).abs() < 1e-6,
        "forward curve is Curves.ease"
    );

    assert!(state.advance(0.1, false));
    assert!((state.position_value() - 1.0).abs() < 1e-3);
    // Settle the strict controller completion edge, then reverse.
    let _ = state.advance(0.01, false);
    assert_eq!(state.position.status(), AnimationStatus::Completed);

    // Reverse: raw runs 1 → 0 linearly; at raw 0.5 the flipped curve
    // gives 1 − ease(1 − 0.5) = 1 − ease(0.5) ≈ 0.1976 — the absolute
    // controller reading, not an interpolation from the `1` endpoint
    // (`animation/animations.dart:429-465`).
    assert!(state.toggle());
    assert_eq!(state.position.status(), AnimationStatus::Reverse);
    assert!(state.advance(0.1, false));
    assert!(
        (state.position.value() - 0.5).abs() < 1e-3,
        "raw reverse midpoint: {}",
        state.position.value()
    );
    assert!(
        (state.position_value() - 0.1976).abs() < 1e-3,
        "reverse flipped midpoint: {}",
        state.position_value()
    );
    assert!(state.advance(0.1, false));
    assert_eq!(state.position_value(), 0.0);

    // Reduced motion snaps to the new target immediately.
    assert!(state.toggle());
    assert!(state.advance(0.0, true));
    assert_eq!(state.position_value(), 1.0);
}

#[test]
fn switch_track_color_lerps_by_position() {
    // At the `ease` midpoint (100 ms of 200 ms) the track is ~80% of
    // the way from the inactive to the active colour (per-channel
    // sRGB lerp by the eased position value, `switch.dart:1119`).
    let mut state = CupertinoSwitchState::new(false);
    let _ = state.toggle();
    let _ = state.advance(0.1, false);
    let t = state.position_value();
    assert!((t - 0.8024).abs() < 1e-3, "ease midpoint: {t}");
    let mid = bevy_ui_cupertino::components::selection::switch_track_color_at(
        state.position_value(),
        state.active_track_color,
        state.inactive_track_color,
    );
    let theme = CupertinoThemeData::default();
    let inactive = theme.resolved_color(&state.inactive_track_color).to_srgba();
    let active = theme.resolved_color(&state.active_track_color).to_srgba();
    let got = theme.resolved_color(&mid).to_srgba();
    assert!((got.red - f32::mul_add(active.red - inactive.red, t, inactive.red)).abs() < 0.01);
    assert!(
        (got.green - f32::mul_add(active.green - inactive.green, t, inactive.green)).abs() < 0.01
    );
    assert!(
        (got.alpha - f32::mul_add(active.alpha - inactive.alpha, t, inactive.alpha)).abs() < 0.01
    );
    // Neither endpoint: the colour really is mid-lerp (the active green's
    // red channel sits below the inactive track's, so the mid value lies
    // strictly between them in the other order).
    assert!(got.red < inactive.red && got.red > active.red);
}

#[test]
fn switch_track_follows_runtime_theme() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    assert_eq!(
        app.world()
            .entity(track)
            .get::<bevy::ui::BackgroundColor>()
            .expect("track background")
            .0,
        Color::srgba_u8(120, 120, 128, 40)
    );

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    app.update();
    assert_eq!(
        app.world()
            .entity(track)
            .get::<bevy::ui::BackgroundColor>()
            .expect("track background")
            .0,
        Color::srgba_u8(120, 120, 128, 81)
    );
}

#[test]
fn disabled_switch_toggle_keeps_its_value() {
    // `toggle()` is the programmatic activation path: a disabled switch
    // must not flip (parity with the checkbox toggle).
    let mut disabled = CupertinoSwitchState::new(false);
    disabled.disabled = true;
    assert!(!disabled.toggle());
    assert!(!disabled.value, "disabled switch keeps its value on toggle");

    let mut disabled_on = CupertinoSwitchState::new(true);
    disabled_on.disabled = true;
    assert!(!disabled_on.toggle());
    assert!(disabled_on.value);

    let mut enabled = CupertinoSwitchState::new(false);
    assert!(enabled.toggle(), "enabled switch still flips");
    assert!(enabled.value);
}

#[test]
fn switch_drag_back_below_commit_stays_on_after_release() {
    // Flutter reference (`switch.dart:41,47,609-649`): past the 0.7
    // commit threshold the drag value flips on; dragging back below
    // 0.7 but above the 0.2 reverse threshold keeps it on, and the
    // release commits `on` exactly once.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press(&mut app, switch, 8.0);
    // 40 px of 51 ≈ 0.78 ≥ 0.7: drag value on, still uncommitted.
    drag(&mut app, switch, 40.0);
    // Back 10 px to ≈ 0.59: below commit, above reverse (0.2).
    drag(&mut app, switch, -10.0);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(!state.value, "still uncommitted mid-drag");
        assert!(state.drag_value, "above the reverse threshold stays on");
    }
    assert_eq!(collected(&events), [] as [CupertinoSwitchChanged; 0]);

    release(&mut app, switch);
    let state = app
        .world()
        .entity(switch)
        .get::<CupertinoSwitchState>()
        .expect("switch state");
    assert!(state.value, "release commits the surviving drag value");
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );
}

#[test]
fn switch_drag_back_past_reverse_threshold_stays_off() {
    // Flutter reference (`switch.dart:611-616`): once the drag value
    // flipped, the reverse threshold (0.2 of the track width from
    // the drag start) applies; dragging back under it flips the
    // drag value back, so the release commits nothing.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press(&mut app, switch, 8.0);
    drag(&mut app, switch, 40.0);
    // Back to ≈ 0.1 of the track, under the 0.2 reverse threshold.
    drag(&mut app, switch, -35.0);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(!state.value);
        assert!(!state.drag_value, "past the reverse threshold flips back");
    }
    release(&mut app, switch);
    let state = app
        .world()
        .entity(switch)
        .get::<CupertinoSwitchState>()
        .expect("switch state");
    assert!(!state.value, "release commits nothing");
    assert_eq!(collected(&events), [] as [CupertinoSwitchChanged; 0]);
}

#[test]
fn spawned_rtl_switch_paints_thumb_mirrored() {
    // Flutter reference: `visualPosition = rtl ? 1 - position :
    // position` (`switch.dart:1105-1108`), so off rests right and
    // on rests left in RTL (track offset 4 + thumb geometry).
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = bevy_ui_cupertino::foundations::CupertinoTextDirection::Rtl;
    let off = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let thumb = child_with(&app, off, CupertinoControlPart::SwitchThumb);
    assert_eq!(
        node(&app, thumb).left,
        Val::Px(21.5),
        "off rests right in RTL"
    );

    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = bevy_ui_cupertino::foundations::CupertinoTextDirection::Rtl;
    let on = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true).spawn(commands, parent, theme)
    });
    let thumb = child_with(&app, on, CupertinoControlPart::SwitchThumb);
    assert_eq!(node(&app, thumb).left, Val::Px(1.5), "on rests left in RTL");

    // Pure state: the visual position mirrors around the animation.
    let mut state = CupertinoSwitchState::new(false);
    assert_eq!(state.visual_position(true), 1.0);
    assert_eq!(state.visual_position(false), 0.0);
    assert_eq!(state.thumb_geometry_rtl(true), (21.5, 28.0));
    let _ = state.toggle();
    let _ = state.advance(0.2, false);
    assert_eq!(state.visual_position(true), 0.0);
}

#[test]
fn switch_thumb_color_lerps_and_blends_over_surface() {
    // Flutter reference: the thumb colour lerps inactive→active by
    // the `_colorAnimation` value (`easeOut` forward, `easeIn`
    // reverse over the raw controller value, `switch.dart:828-832`)
    // and alpha-blends over the scaffold surface (`switch.dart:1144`).
    let mut state = CupertinoSwitchState::new(false);
    state.active_thumb_color = CupertinoColors::SYSTEM_RED;
    state.inactive_thumb_color = CupertinoColors::WHITE;
    // Settled off: the inactive colour, unblended (opaque).
    assert_eq!(state.thumb_color_value(), 0.0);
    assert_eq!(state.current_thumb_color(), CupertinoColors::WHITE);

    assert!(state.toggle());
    assert!(state.advance(0.1, false));
    // Raw controller progress 0.5 shaped by easeOut ≈ 0.6846 — note
    // this differs from the eased position (≈ 0.8024) on purpose.
    assert!(
        (state.thumb_color_value() - 0.6846).abs() < 1e-3,
        "colour factor at midpoint: {}",
        state.thumb_color_value()
    );
    let theme = CupertinoThemeData::default();
    let mid = theme
        .resolved_color(&state.current_thumb_color())
        .to_srgba();
    let red = CupertinoColors::SYSTEM_RED.color.to_srgba();
    // SYSTEM_RED's red channel is already 1.0, so the green channel
    // carries the visible lerp: strictly between white (1.0) and the
    // active red's green.
    assert!(
        mid.green < 1.0 && mid.green > red.green,
        "mid-lerp green channel between active and inactive: {mid:?}"
    );
    assert!(state.advance(0.1, false));
    assert_eq!(state.thumb_color_value(), 1.0);
    let settled = theme
        .resolved_color(&state.current_thumb_color())
        .to_srgba();
    assert!(
        (settled.red - red.red).abs() < 0.01
            && (settled.green - red.green).abs() < 0.01
            && (settled.blue - red.blue).abs() < 0.01,
        "settled thumb colour is the active colour: {settled:?}"
    );

    // A fully transparent thumb colour blends away to the surface.
    let clear = CupertinoDynamicColor::new(Color::srgba(1.0, 0.0, 0.0, 0.0));
    let surface = CupertinoDynamicColor::new(Color::srgba(0.0, 1.0, 0.0, 1.0));
    let blended =
        bevy_ui_cupertino::components::selection::switch_thumb_color_at(0.0, clear, clear, surface);
    assert_eq!(blended, surface);
}

#[test]
fn spawned_switch_thumb_uses_inactive_color_when_off() {
    // Flutter defaults the off thumb colour to the on colour
    // (`switch.dart:705-708`); an explicit inactive colour wins
    // while off and the painted binding follows the lerp endpoints.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false)
            .thumb_color(CupertinoColors::SYSTEM_RED)
            .inactive_thumb_color(CupertinoColors::SYSTEM_GREEN)
            .spawn(commands, parent, theme)
    });
    let thumb = child_with(&app, switch, CupertinoControlPart::SwitchThumb);
    let binding = app
        .world()
        .entity(thumb)
        .get::<CupertinoBgColor>()
        .expect("thumb binding");
    assert_eq!(binding.0, CupertinoColors::SYSTEM_GREEN);
    let state = app
        .world()
        .entity(switch)
        .get::<CupertinoSwitchState>()
        .expect("switch state");
    assert_eq!(state.active_thumb_color, CupertinoColors::SYSTEM_RED);
    assert_eq!(state.inactive_thumb_color, CupertinoColors::SYSTEM_GREEN);
}

// ── CUP-05: drag model (threshold crossings, no 1:1 tracking) ─────────

#[test]
fn switch_drag_below_threshold_neither_moves_thumb_nor_ticks() {
    // Flutter reference (`switch.dart:601-630`): below the 0.7 commit
    // threshold (`_kDragCommitThreshold`) nothing happens — no drag
    // value flip, no vibration, no thumb motion at all.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let haptics = collect::<CupertinoHapticRequested>(&mut app, switch);
    let thumb = child_with(&app, switch, CupertinoControlPart::SwitchThumb);

    press(&mut app, switch, 8.0);
    // 20 px of the 51 px track ≈ 0.39 < 0.7.
    drag(&mut app, switch, 20.0);
    let state = switch_state(&app, switch);
    assert!(!state.drag_value, "below the commit threshold stays off");
    assert_eq!(state.position_value(), 0.0);
    assert_eq!(state.position.status(), AnimationStatus::Dismissed);
    assert_eq!(collected(&haptics), [] as [CupertinoHapticRequested; 0]);

    // Even after time passes no run was ever started, and the thumb
    // never followed the pointer: resting left edge (track offset 4
    // + thumb inset 1.5).
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(switch_state(&app, switch).position_value(), 0.0);
    assert_eq!(node(&app, thumb).left, Val::Px(1.5));
}

#[test]
fn switch_drag_crossings_tick_light_once_per_crossing() {
    // Flutter reference (`switch.dart:609-628,658-669`): each
    // threshold crossing emits one Light vibration and drives the
    // absolute position controller; non-crossing drag updates are
    // silent. The release commit itself does not tick again
    // (`_handleDragEnd` calls `onChanged` directly,
    // `switch.dart:634-649`).
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let changed = collect::<CupertinoSwitchChanged>(&mut app, switch);
    let haptics = collect::<CupertinoHapticRequested>(&mut app, switch);
    let light = CupertinoHapticRequested::new(switch, CupertinoHapticKind::Light);

    press(&mut app, switch, 8.0);
    // 40 px ≈ 0.78 ≥ 0.7 (commit threshold): crossing → one Light
    // tick, controller starts forward, nothing commits yet.
    drag(&mut app, switch, 40.0);
    assert_eq!(collected(&haptics), vec![light]);
    let state = switch_state(&app, switch);
    assert!(!state.value && state.drag_value);
    assert_eq!(state.position_value(), 0.0, "no time passed yet");

    // Halfway through the 200 ms run the curved position is
    // ease(0.5) ≈ 0.8024 of the travel (raw controller at 0.5).
    tick(&mut app, Duration::from_millis(100));
    let state = switch_state(&app, switch);
    assert!(
        (state.position.value() - 0.5).abs() < 1e-3,
        "raw: {}",
        state.position.value()
    );
    assert!(
        (state.position_value() - 0.8024).abs() < 1e-3,
        "curved: {}",
        state.position_value()
    );

    // Further drags that keep the proposed value (still above the
    // 0.2 reverse threshold) do not tick again.
    drag(&mut app, switch, 5.0);
    drag(&mut app, switch, -30.0); // ≈ 0.29 of the track, above 0.2
    assert_eq!(collected(&haptics), vec![light]);
    assert!(switch_state(&app, switch).drag_value);

    // Back below the reverse threshold (≈ 0.098 < 0.2): second
    // crossing ticks once more and reverses the controller. The
    // sticky forward curve keeps the painted position continuous
    // at ease(0.5) ≈ 0.8024 (`animation/animations.dart:425-431`).
    drag(&mut app, switch, -10.0);
    assert_eq!(collected(&haptics), vec![light, light]);
    let state = switch_state(&app, switch);
    assert!(!state.drag_value);
    assert_eq!(state.position.status(), AnimationStatus::Reverse);
    assert!(
        (state.position_value() - 0.8024).abs() < 1e-3,
        "sticky curve keeps position continuous: {}",
        state.position_value()
    );

    // The proportional reverse (0.5 of travel = 100 ms) settles off;
    // the release commits nothing and ticks nothing.
    tick(&mut app, Duration::from_millis(100));
    release(&mut app, switch);
    let state = switch_state(&app, switch);
    assert!(!state.value && !state.pressed);
    assert_eq!(state.position_value(), 0.0);
    assert_eq!(collected(&changed), [] as [CupertinoSwitchChanged; 0]);
    assert_eq!(collected(&haptics), vec![light, light]);

    // A fresh drag across the commit threshold ticks a third time;
    // the release commit adds the change event but no extra tick.
    press(&mut app, switch, 8.0);
    drag(&mut app, switch, 40.0);
    release(&mut app, switch);
    let state = switch_state(&app, switch);
    assert!(state.value, "release commits the crossing's drag value");
    assert_eq!(
        collected(&changed),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );
    assert_eq!(collected(&haptics), vec![light, light, light]);
}

// ── CUP-06: applyTheme ────────────────────────────────────────────────

/// Asserts two dynamic colours agree per channel within `1e-6`
/// (the painted binding passes through the endpoint lerp
/// `inactive.lerp(active, 1.0)`, which differs from the endpoint
/// constant by a few float ulps).
fn assert_dynamic_close(actual: CupertinoDynamicColor, expected: CupertinoDynamicColor) {
    let quadrants = [
        ("color", actual.color, expected.color),
        ("dark_color", actual.dark_color, expected.dark_color),
        (
            "high_contrast_color",
            actual.high_contrast_color,
            expected.high_contrast_color,
        ),
        (
            "dark_high_contrast_color",
            actual.dark_high_contrast_color,
            expected.dark_high_contrast_color,
        ),
        (
            "elevated_color",
            actual.elevated_color,
            expected.elevated_color,
        ),
        (
            "dark_elevated_color",
            actual.dark_elevated_color,
            expected.dark_elevated_color,
        ),
        (
            "high_contrast_elevated_color",
            actual.high_contrast_elevated_color,
            expected.high_contrast_elevated_color,
        ),
        (
            "dark_high_contrast_elevated_color",
            actual.dark_high_contrast_elevated_color,
            expected.dark_high_contrast_elevated_color,
        ),
    ];
    for (name, actual, expected) in quadrants {
        let (actual, expected) = (actual.to_srgba(), expected.to_srgba());
        assert!(
            (actual.red - expected.red).abs() < 1e-6
                && (actual.green - expected.green).abs() < 1e-6
                && (actual.blue - expected.blue).abs() < 1e-6
                && (actual.alpha - expected.alpha).abs() < 1e-6,
            "{name}: {actual:?} vs {expected:?}"
        );
    }
}

/// Reads the track colour binding of a spawned switch.
fn track_binding(app: &App, switch: Entity) -> CupertinoDynamicColor {
    let track = child_with(app, switch, CupertinoControlPart::SwitchTrack);
    app.world()
        .entity(track)
        .get::<CupertinoBgColor>()
        .expect("track binding")
        .0
}

#[test]
fn switch_active_track_color_resolution_matrix() {
    // Flutter reference (`switch.dart:680-685`):
    // `activeTrackColor ?? ((applyTheme ?? theme.applyThemeToAll)
    // ? theme.primaryColor : null) ?? systemGreen`.
    let themed = CupertinoThemeData::default().with_apply_theme_to_all(true);
    let plain = CupertinoThemeData::default();
    let explicit = CupertinoColors::SYSTEM_RED;
    assert_eq!(
        switch_active_track_color(Some(explicit), Some(true), &plain),
        explicit,
        "explicit colour wins over applyTheme"
    );
    assert_eq!(
        switch_active_track_color(Some(explicit), None, &themed),
        explicit,
        "explicit colour wins over applyThemeToAll"
    );
    assert_eq!(
        switch_active_track_color(None, Some(true), &plain),
        plain.primary_color,
        "applyTheme=true selects the theme primary"
    );
    assert_eq!(
        switch_active_track_color(None, Some(false), &themed),
        CupertinoColors::SYSTEM_GREEN,
        "applyTheme=false keeps systemGreen even under applyThemeToAll"
    );
    assert_eq!(
        switch_active_track_color(None, None, &themed),
        themed.primary_color,
        "applyTheme=null follows applyThemeToAll=true"
    );
    assert_eq!(
        switch_active_track_color(None, None, &plain),
        CupertinoColors::SYSTEM_GREEN,
        "applyTheme=null with applyThemeToAll=false stays systemGreen"
    );
}

#[test]
fn switch_apply_theme_paints_primary_or_system_green() {
    // Default theme (`applyThemeToAll=false`): an untouched on
    // switch paints native systemGreen (CUP-06 regression guard).
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true).spawn(commands, parent, theme)
    });
    assert_dynamic_close(track_binding(&app, switch), CupertinoColors::SYSTEM_GREEN);
    assert_eq!(
        switch_state(&app, switch).active_track_color,
        CupertinoColors::SYSTEM_GREEN
    );

    // Builder opt-in paints the (custom) theme primary colour.
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .primary_color = CupertinoColors::SYSTEM_RED;
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true)
            .apply_theme(Some(true))
            .spawn(commands, parent, theme)
    });
    assert_dynamic_close(track_binding(&app, switch), CupertinoColors::SYSTEM_RED);

    // Theme-wide opt-in paints the primary colour with no builder flag.
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .apply_theme_to_all = true;
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true).spawn(commands, parent, theme)
    });
    let primary = theme(&app).primary_color;
    assert_dynamic_close(track_binding(&app, switch), primary);

    // An explicit active colour beats every theme setting.
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .apply_theme_to_all = true;
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true)
            .apply_theme(Some(true))
            .active_track_color(CupertinoColors::SYSTEM_RED)
            .spawn(commands, parent, theme)
    });
    assert_dynamic_close(track_binding(&app, switch), CupertinoColors::SYSTEM_RED);
}

#[test]
fn switch_apply_theme_refreshes_on_runtime_theme_changes() {
    // Flutter rebuilds read the ambient theme every build
    // (`switch.dart:678-685`); the step system re-resolves the
    // theme-derived active colour on runtime changes (CUP-06).
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true)
            .apply_theme(Some(true))
            .spawn(commands, parent, theme)
    });
    let blue = CupertinoThemeData::default().primary_color;
    assert_dynamic_close(track_binding(&app, switch), blue);

    // Primary colour flip repaints the on track.
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .primary_color = CupertinoColors::SYSTEM_RED;
    app.update();
    assert_dynamic_close(track_binding(&app, switch), CupertinoColors::SYSTEM_RED);
    assert_eq!(
        switch_state(&app, switch).active_track_color,
        CupertinoColors::SYSTEM_RED
    );

    // An explicit builder colour is never overwritten by the theme.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true)
            .apply_theme(Some(true))
            .active_track_color(CupertinoColors::SYSTEM_RED)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .primary_color = CupertinoColors::SYSTEM_GREEN;
    app.update();
    assert_dynamic_close(track_binding(&app, switch), CupertinoColors::SYSTEM_RED);

    // `applyTheme=null` follows runtime `applyThemeToAll` flips.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true).spawn(commands, parent, theme)
    });
    assert_dynamic_close(track_binding(&app, switch), CupertinoColors::SYSTEM_GREEN);
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .apply_theme_to_all = true;
    app.update();
    assert_dynamic_close(track_binding(&app, switch), blue);
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .apply_theme_to_all = false;
    app.update();
    assert_dynamic_close(track_binding(&app, switch), CupertinoColors::SYSTEM_GREEN);
}

#[test]
fn switch_drag_with_ui_scale() {
    let mut app = selection_test_app();
    app.world_mut().insert_resource(bevy::ui::UiScale(2.0));
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press(&mut app, switch, 8.0);
    // 40 window px is 20 dp of the 51 dp track (~0.39), below the 0.7
    // commit threshold, so the drag value stays off.
    drag(&mut app, switch, 40.0);
    {
        let state = app
            .world()
            .entity(switch)
            .get::<CupertinoSwitchState>()
            .expect("switch state");
        assert!(!state.value, "no commit while the drag is in flight");
        assert!(!state.drag_value, "20 dp stays below the commit threshold");
    }
    release(&mut app, switch);
    let state = app
        .world()
        .entity(switch)
        .get::<CupertinoSwitchState>()
        .expect("switch state");
    assert!(!state.value, "release commits nothing below threshold");
    assert_eq!(collected(&events), [] as [CupertinoSwitchChanged; 0]);
}

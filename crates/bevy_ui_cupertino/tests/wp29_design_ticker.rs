//! WP-29-1 ANIM-15 design-rest: Cupertino own steppers obey the
//! `TickerGate` muted-accrual contract (no writes while hidden, jump to
//! the wall-clock state on resume; pointer-driven drag stays live).
//!
//! Flutter references: `widgets/ticker_provider.dart:42-44,601-604` and
//! `scheduler/ticker.dart:62-64,104-105,134-136` (a muted ticker's time
//! still elapses, but callbacks do not fire until unmuted).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ui::Val;
use bevy::ui_widgets::Activate;
use bevy_ui_foundation::{TickerModeNode, UiOpacity};

use bevy_ui_cupertino::components::actions::{
    CUPERTINO_BUTTON_PRESSED_OPACITY, CupertinoButton, CupertinoButtonState,
};
use bevy_ui_cupertino::components::containment::{CupertinoSheet, CupertinoSheetState};
use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoSlider, CupertinoSliderState, CupertinoSwitch,
    CupertinoSwitchState,
};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use common::{
    actions_test_app, assert_close, button_state, containment_test_app, node, selection_test_app,
    spawn_widget, tick,
};

fn descendant_with_part(app: &bevy::app::App, root: Entity, part: CupertinoControlPart) -> Entity {
    common::descendants_with::<CupertinoControlPart>(app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoControlPart>(*entity)
                .is_some_and(|candidate| *candidate == part)
        })
        .expect("descendant carrying the requested part")
}

fn switch_state(app: &bevy::app::App, switch: Entity) -> CupertinoSwitchState {
    app.world()
        .get::<CupertinoSwitchState>(switch)
        .expect("switch state")
        .clone()
}

#[test]
fn cupertino_switch_accrues_muted_and_jumps_on_resume() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    app.update();
    let thumb = descendant_with_part(&app, switch, CupertinoControlPart::SwitchThumb);
    // Clip-local coordinates: the thumb sits under the track clip
    // node, so the resting inset is 1.5 (not the root-space 5.5).
    assert_eq!(node(&app, thumb).left, Val::Px(1.5));

    app.world_mut()
        .entity_mut(switch)
        .insert(TickerModeNode { enabled: false });
    app.world_mut().trigger(Activate { entity: switch });
    app.update();
    assert!(switch_state(&app, switch).value);
    for _ in 0..4 {
        tick(&mut app, Duration::from_millis(50));
    }
    assert_eq!(
        node(&app, thumb).left,
        Val::Px(1.5),
        "no thumb paint writes while the switch is muted"
    );
    assert_eq!(
        switch_state(&app, switch).position.value(),
        0.0,
        "the muted controller value stays frozen"
    );

    app.world_mut()
        .entity_mut(switch)
        .insert(TickerModeNode { enabled: true });
    tick(&mut app, Duration::ZERO);
    let resumed = switch_state(&app, switch);
    assert_eq!(
        node(&app, thumb).left,
        Val::Px(21.5),
        "the resume frame jumps to the wall-clock on position (pos {}, status {:?}, elapsed {:?}, value {})",
        resumed.position.value(),
        resumed.position.status(),
        resumed.position.last_elapsed_secs(),
        resumed.value,
    );
    assert_eq!(switch_state(&app, switch).position.value(), 1.0);
}

#[test]
fn cupertino_slider_accrues_muted_and_repaints_on_resume() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.0)
            .divisions(4)
            .spawn(commands, parent, theme)
    });
    app.update();
    let thumb = descendant_with_part(&app, slider, CupertinoControlPart::SliderThumb);
    let initial_left = node(&app, thumb).left;

    app.world_mut()
        .entity_mut(slider)
        .insert(TickerModeNode { enabled: false });
    {
        let mut state = app
            .world_mut()
            .get_mut::<CupertinoSliderState>(slider)
            .unwrap();
        assert_eq!(state.set_value_animated(1.0), 1.0);
    }
    for _ in 0..6 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        node(&app, thumb).left,
        initial_left,
        "no slider paint writes while muted"
    );
    assert_eq!(
        app.world()
            .get::<CupertinoSliderState>(slider)
            .unwrap()
            .value,
        1.0
    );

    app.world_mut()
        .entity_mut(slider)
        .insert(TickerModeNode { enabled: true });
    tick(&mut app, Duration::ZERO);
    assert_ne!(
        node(&app, thumb).left,
        initial_left,
        "the resume frame repaints the wall-clock display value"
    );
    assert_close(
        app.world()
            .get::<CupertinoSliderState>(slider)
            .unwrap()
            .display_value(),
        1.0,
        1e-4,
        "discrete slider display value",
    );
}

#[test]
fn cupertino_button_fade_accrues_muted_and_jumps_on_resume() {
    let mut app = actions_test_app();
    let button = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoButton::new("Go").spawn(commands, parent, theme)
    });
    app.update();
    assert_close(button_state(&app, button).opacity, 1.0, 1e-5, "idle");

    app.world_mut()
        .entity_mut(button)
        .insert(TickerModeNode { enabled: false });
    app.world_mut()
        .get_mut::<CupertinoButtonState>(button)
        .unwrap()
        .press(CUPERTINO_BUTTON_PRESSED_OPACITY);
    for _ in 0..2 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_close(
        button_state(&app, button).opacity,
        1.0,
        1e-5,
        "no fade write while muted",
    );
    assert_close(
        app.world().get::<UiOpacity>(button).unwrap().0,
        1.0,
        1e-5,
        "no opacity mirror write while muted",
    );

    app.world_mut()
        .entity_mut(button)
        .insert(TickerModeNode { enabled: true });
    tick(&mut app, Duration::ZERO);
    assert_close(
        button_state(&app, button).opacity,
        CUPERTINO_BUTTON_PRESSED_OPACITY,
        1e-5,
        "the resume frame lands on the wall-clock pressed opacity",
    );
    // The mirror carries the scaffold-solved fade value (the state
    // keeps Flutter's 0.4; see `solved_fade_opacity`).
    let theme = app
        .world()
        .resource::<bevy_ui_cupertino::CupertinoThemeData>()
        .clone();
    assert_close(
        app.world().get::<UiOpacity>(button).unwrap().0,
        bevy_ui_foundation::srgb_matched_alpha(
            theme.resolved_primary_color(),
            theme.resolved_scaffold_background_color(),
            CUPERTINO_BUTTON_PRESSED_OPACITY,
        ),
        1e-5,
        "the opacity mirror follows the resume jump (scaffold-solved)",
    );
}

#[test]
fn cupertino_sheet_accrues_muted_and_paints_on_resume_while_drag_stays_live() {
    let mut app = containment_test_app();
    let body = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSheet::new().spawn(commands, parent, theme)
    });
    app.update();
    assert_eq!(
        app.world()
            .get::<bevy::ui::UiTransform>(body)
            .unwrap()
            .translation
            .y,
        Val::Percent(100.0)
    );

    app.world_mut()
        .entity_mut(body)
        .insert(TickerModeNode { enabled: false });
    for _ in 0..5 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        app.world()
            .get::<bevy::ui::UiTransform>(body)
            .unwrap()
            .translation
            .y,
        Val::Percent(100.0),
        "no sheet transform writes while muted"
    );
    assert!(
        app.world()
            .get::<CupertinoSheetState>(body)
            .unwrap()
            .presented
    );

    app.world_mut()
        .entity_mut(body)
        .insert(TickerModeNode { enabled: true });
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        app.world()
            .get::<bevy::ui::UiTransform>(body)
            .unwrap()
            .translation
            .y,
        Val::Percent(0.0),
        "the resume frame jumps to the settled presentation"
    );

    // Pointer-driven drags stay live under a disabled gate.
    let mut app = containment_test_app();
    let body = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSheet::new()
            .inline_preview(true)
            .spawn(commands, parent, theme)
    });
    app.update();
    app.world_mut()
        .entity_mut(body)
        .insert(TickerModeNode { enabled: false });
    {
        let mut state = app
            .world_mut()
            .get_mut::<CupertinoSheetState>(body)
            .unwrap();
        state.dragging = true;
        state.drag_update(0.25);
    }
    tick(&mut app, Duration::from_millis(100));
    let translation = app
        .world()
        .get::<bevy::ui::UiTransform>(body)
        .unwrap()
        .translation
        .y;
    let Val::Percent(percent) = translation else {
        panic!("sheet translation must be a percentage, got {translation:?}");
    };
    assert_close(percent, 25.0, 1e-3, "drag progress paints while muted");
}

//! Painting of the time picker dial: the selected circle and the hand.

use super::common::{current_theme, root, test_app, tick};
use super::descendants;
use super::time_pickers::{dial_hand, minute_digits};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::Text;
use bevy::ui::UiTransform;
use bevy_ui_material::components::selection::pickers::Md3TimePickerField;
use bevy_ui_material::components::selection::{Md3TimePicker, Md3TimePickerState};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::assets::Md3ButtonIcon;
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::theme::ThemeTextColor;
use std::time::Duration;

/// The minute a dial marker stands for, read from its semantics label.
fn marker_minute(app: &App, digit: Entity) -> u8 {
    app.world()
        .get::<Md3A11yMeta>(digit)
        .and_then(|meta| meta.label.as_deref())
        .and_then(|label| label.split(' ').next())
        .and_then(|value| value.parse().ok())
        .expect("minute marker")
}

/// Texts below `digit`'s marker, its own label first.
fn marker_texts(app: &App, digit: Entity) -> Vec<String> {
    descendants(app, digit)
        .iter()
        .filter_map(|entity| app.world().get::<Text>(*entity).map(|text| text.0.clone()))
        .collect()
}

#[test]
fn time_picker_dial_keeps_every_label_and_repaints_the_circle_while_the_hand_moves() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .modal(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let _ = app
        .world_mut()
        .get_mut::<Md3TimePickerState>(picker)
        .expect("state")
        .set_field(Md3TimePickerField::Minute);
    // Sample the ring switch mid-tween and after it has landed.
    for (step, clones_at_rest) in [(100, false), (400, true)] {
        app.update();
        tick(&mut app, Duration::from_millis(step));
        app.update();
        let digits = minute_digits(&app, picker);
        let mut with_circle = 0;
        for digit in digits {
            let value = marker_minute(&app, digit);
            let texts = marker_texts(&app, digit);
            assert_eq!(texts[0], format!("{value:02}"), "own label stays");
            if texts.len() > 1 {
                with_circle += 1;
                assert!(
                    !clones_at_rest || !texts[1..].contains(&texts[0]),
                    "at rest only neighbours are repainted: {texts:?}"
                );
            }
        }
        assert!(with_circle <= 1, "one selected circle repaints labels");
        if !clones_at_rest {
            assert_eq!(with_circle, 1, "the moving circle repaints labels");
        }
    }
}

#[test]
fn time_picker_dial_digit_pick_snaps_the_hand() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .modal(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let _ = app
        .world_mut()
        .get_mut::<Md3TimePickerState>(picker)
        .expect("state")
        .set_field(Md3TimePickerField::Minute);
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(200));
    }
    let fifteen = minute_digits(&app, picker)
        .into_iter()
        .find(|digit| marker_minute(&app, *digit) == 15)
        .expect("minute 15");
    app.world_mut().trigger(Activate { entity: fifteen });
    app.world_mut().flush();
    let dial = app.world().get::<ChildOf>(fifteen).expect("dial").parent();
    let hand = dial_hand(&app, dial);
    let angle = app
        .world()
        .get::<UiTransform>(hand)
        .expect("hand transform")
        .rotation
        .as_radians();
    assert!(
        (angle - core::f32::consts::FRAC_PI_2).abs() < 0.01,
        "a tap puts the hand on the value without a tween, got {angle}"
    );
}

#[test]
fn time_picker_entry_mode_icon_is_on_surface() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .modal(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    // `_TimePickerDefaultsM3.entryModeIconColor` is `onSurface`.
    let glyph = descendants(&app, picker)
        .into_iter()
        .find(|entity| app.world().get::<Md3ButtonIcon>(*entity).is_some())
        .expect("entry mode glyph");
    assert_eq!(
        app.world()
            .get::<ThemeTextColor>(glyph)
            .expect("themed glyph")
            .0,
        SemanticToken::OnSurface
    );
}

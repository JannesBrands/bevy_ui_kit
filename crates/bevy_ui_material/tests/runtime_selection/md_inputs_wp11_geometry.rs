//! md-inputs WP-11 acceptance tests (`plans/md-inputs.md` WP-11, findings
//! T19/T21/T22): picker dialog text-scale growth, range dialog surfaces,
//! and the context-aware range predicate.
//!
//! Flutter references: `date_picker.dart:60,63` (text-scale clamps 3.0 /
//! 1.3), `:737-742` (single dialog size × clamped factor), `:1666-1667`
//! (range calendar = full `MediaQuery` size, zero inset), `:1740-1742`
//! plus `:50` (range input 328×270 portrait / 496×164 landscape),
//! `:1061-1065` (`SelectableDayForRangePredicate`), `:1055-1057` (hostel
//! gap rule); `time_picker.dart:2541-2543,2581` (height × scale clamped
//! at 1.1).

use super::common::{current_theme, root, test_app};
use super::labeled_descendant;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::ui::Val;

use bevy_ui_material::components::selection::{
    Md3DatePicker, Md3DatePickerMode, Md3DatePickerState, Md3PickerDialogOrientation, Md3TimePicker,
};
use bevy_ui_material::core::events::Md3Date;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::breakpoints::Md3ViewportContext;
use bevy_ui_material::foundations::theme::Md3Theme;

const fn px(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        _ => f32::NAN,
    }
}

/// Asserts the picker root node measures `width`×`height` logical pixels.
fn assert_root_size(app: &App, picker: Entity, width: f32, height: f32) {
    let node = app.world().get::<Node>(picker).expect("picker node");
    let actual_width = px(node.width);
    let actual_height = px(node.height);
    assert!(
        (actual_width - width).abs() < 1e-2,
        "root width {actual_width} != expected {width}"
    );
    assert!(
        (actual_height - height).abs() < 1e-2,
        "root height {actual_height} != expected {height}"
    );
}

/// Theme with the given text scale (spawn-time snapshot source).
fn scaled_theme(scale: f32) -> Md3Theme {
    let mut theme = Md3Theme::default();
    theme.set_text_scale(scale);
    theme
}

/// WP-11/T19: a single-date modal dialog grows with the text scale
/// (Flutter `date_picker.dart:737-742`), clamped at 3.0
/// (`date_picker.dart:60`). Portrait table width 360 (`:45`).
#[test]
fn single_modal_width_scales_with_text_scale_clamped_at_3() {
    // Scale 2.0 stays under the 3.0 cap: 360 * 2 = 720.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = scaled_theme(2.0);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 8, 31),
        ))
        .dialog_orientation(Md3PickerDialogOrientation::Portrait)
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let width = px(app.world().get::<Node>(picker).expect("node").width);
    assert!((width - 720.0).abs() < 1e-2, "360 * 2.0 = 720, got {width}");

    // Scale 9.0 is clamped to 3.0: 360 * 3 = 1080.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = scaled_theme(9.0);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 8, 31),
        ))
        .dialog_orientation(Md3PickerDialogOrientation::Portrait)
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let width = px(app.world().get::<Node>(picker).expect("node").width);
    assert!(
        (width - 1080.0).abs() < 1e-2,
        "360 * 3.0 clamp = 1080, got {width}"
    );
}

/// WP-11/T21: the range calendar dialog is the full viewport surface
/// with zero inset (Flutter `date_picker.dart:1666-1667`), not the
/// legacy fixed 720×560.
#[test]
fn range_calendar_fills_the_viewport() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    app.world_mut()
        .insert_resource(Md3ViewportContext::new(1100.0, 750.0));
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_range(
            Md3DatePickerMode::CalendarOnly,
            Md3Date::new(2026, 8, 10),
            Some(Md3Date::new(2026, 8, 20)),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_root_size(&app, picker, 1100.0, 750.0);
}

/// WP-11/T21: the range input dialog uses the fixed Flutter table —
/// 328×270 portrait, 496×164 landscape (`date_picker.dart:50,1740-1742`)
/// — and grows with the range-clamped (1.3) text scale (T19).
#[test]
fn range_input_uses_table_sizes_and_range_clamp() {
    // Portrait viewport, scale 1.0: exact table size.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    app.world_mut()
        .insert_resource(Md3ViewportContext::new(400.0, 900.0));
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_range(
            Md3DatePickerMode::InputOnly,
            Md3Date::new(2026, 8, 10),
            None,
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_root_size(&app, picker, 328.0, 270.0);

    // Landscape viewport, scale 1.0: landscape table size.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    app.world_mut()
        .insert_resource(Md3ViewportContext::new(1000.0, 600.0));
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_range(
            Md3DatePickerMode::InputOnly,
            Md3Date::new(2026, 8, 10),
            None,
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_root_size(&app, picker, 496.0, 164.0);

    // Portrait viewport with theme scale 2.0: the range clamp caps the
    // growth at 1.3 (`date_picker.dart:63`), so 328×270 × 1.3.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = scaled_theme(2.0);
    app.world_mut()
        .insert_resource(Md3ViewportContext::new(900.0, 1200.0));
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_range(
            Md3DatePickerMode::InputOnly,
            Md3Date::new(2026, 8, 10),
            None,
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_root_size(&app, picker, 328.0 * 1.3, 270.0 * 1.3);
}

/// WP-11/T19 (time): the landscape time dialog height scales with the
/// text scale clamped at 1.1 (`time_picker.dart:2541-2543,2581`); the
/// structural 524 dp width is untouched.
#[test]
fn time_landscape_height_scales_clamped_at_1_1() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = scaled_theme(2.0);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false)
            .landscape_dial()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_root_size(&app, picker, 524.0, 342.0 * 1.1);
}

/// Hostel gap rule as a plain `fn` predicate (WP-11/T22; Flutter docs
/// example, `date_picker.dart:1055-1057`): 2026-08-15 is blocked, so
/// from a 2026-08-10 start no end after the gap is selectable.
fn no_end_after_gap(day: Md3Date, start: Option<Md3Date>, _end: Option<Md3Date>) -> bool {
    let blocked = (2026, 8, 15);
    let is_aug_10_start =
        start.is_some_and(|start| (start.year, start.month, start.day) == (2026, 8, 10));
    !(is_aug_10_start && (day.year, day.month, day.day) > blocked)
}

/// WP-11/T22: the range predicate receives the pending start at spawn
/// repaint, so a day after the blocked night paints disabled while a
/// day before it stays enabled (Flutter `_isDaySelectable`,
/// `date_picker.dart:1590-1598`).
#[test]
fn range_predicate_disables_days_after_gap_at_spawn() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_range(
            Md3DatePickerMode::CalendarOnly,
            Md3Date::new(2026, 8, 10),
            None,
        ))
        .selectable_range(no_end_after_gap)
        .spawn(&mut commands, parent, &theme)
    };
    app.update();
    // 2026-08-14 is a Friday before the gap; 2026-08-16 is a Sunday
    // after the blocked 2026-08-15.
    let before_gap = labeled_descendant(&app, picker, "Friday, Aug 14, 2026");
    let after_gap = labeled_descendant(&app, picker, "Sunday, Aug 16, 2026");
    assert!(
        !app.world()
            .get::<Md3InteractionState>(before_gap)
            .expect("before-gap cell")
            .disabled,
        "day before the gap stays enabled"
    );
    assert!(
        app.world()
            .get::<Md3InteractionState>(after_gap)
            .expect("after-gap cell")
            .disabled,
        "day after the gap is disabled by the range predicate"
    );
}

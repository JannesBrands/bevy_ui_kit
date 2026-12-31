//! md-inputs WP-13 acceptance tests (`plans/md-inputs.md` WP-13).

use super::common::{children_of, current_theme, root, test_app};
use super::{descendants, labeled_descendant};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::prelude::Node;
use bevy::text::Justify;
use bevy::ui::{FlexDirection, Val};

use bevy_ui_material::components::selection::{
    Md3DatePicker, Md3DatePickerMode, Md3DatePickerState, Md3RadioButton, Md3RadioGroupState,
    Md3Slider, Md3Switch,
};
use bevy_ui_material::components::text_inputs::{
    Md3TextField, Md3TextFieldCaret, Md3TextFieldState,
};
use bevy_ui_material::core::events::Md3Date;
use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};

/// Builds an RTL theme and installs it as the live resource (the
/// frame systems read direction from the resource, spawns from the
/// parameter — tests pass the same value to both).
fn rtl_theme(app: &mut App) -> Md3Theme {
    let mut theme = Md3Theme::default();
    theme.set_direction(LayoutDirection::Rtl);
    app.world_mut().insert_resource(theme.clone());
    theme
}

/// WP-13/X3+X4 helpers on `Md3Theme`: direction sign and the
/// per-control text-scale clamp compose with the theme range.
#[test]
fn theme_direction_and_scale_helpers() {
    let mut theme = Md3Theme::default();
    assert_eq!(theme.direction_sign(), 1.0, "LTR sign");
    theme.set_direction(LayoutDirection::Rtl);
    assert_eq!(theme.direction_sign(), -1.0, "RTL sign");

    theme.set_text_scale(2.0);
    assert_eq!(theme.clamped_text_scale(1.3), 1.3, "date clamp 1.3");
    assert_eq!(theme.clamped_text_scale(1.1), 1.1, "time dialog clamp 1.1");
    assert_eq!(theme.clamped_text_scale(3.0), 2.0, "under the cap stays");
    assert_eq!(theme.clamped_text_scale(0.0), 2.0, "degenerate cap ignored");
    assert_eq!(theme.clamped_text_scale(f32::NAN), 2.0, "NaN cap ignored");
}

/// WP-13/X3 slider: under RTL the thumb paints at the mirrored
/// fraction (value 25 sits at 75% from the left).
#[test]
fn slider_thumb_mirrors_under_rtl() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = rtl_theme(&mut app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(25.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let kids = children_of(&app, slider);
    let thumb = app
        .world()
        .get::<Node>(*kids.last().expect("thumb child"))
        .expect("thumb node");
    // Logical 75 % paints inset-mapped: 12.5 + 0.75 * 75 = 68.75 %.
    assert_eq!(thumb.left, Val::Percent(68.75), "RTL thumb at mirrored 75%");

    // LTR control: same value paints at 25%.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(25.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let kids = children_of(&app, slider);
    let thumb = app
        .world()
        .get::<Node>(*kids.last().expect("thumb child"))
        .expect("thumb node");
    assert_eq!(thumb.left, Val::Percent(31.25), "LTR thumb at 25%");
}

/// WP-13/X3 switch: checked travel mirrors under RTL (margin.left
/// 8 dp instead of 28 dp for the 24 dp thumb).
#[test]
fn switch_thumb_travel_mirrors_under_rtl() {
    let thumb_margin_left = |app: &App, switch: Entity| -> f32 {
        descendants(app, switch)
            .into_iter()
            .find_map(|entity| {
                let node = app.world().get::<Node>(entity)?;
                (node.width == Val::Px(24.0) && node.height == Val::Px(24.0)).then_some(match node
                    .margin
                    .left
                {
                    Val::Px(px) => px,
                    _ => f32::NAN,
                })
            })
            .expect("thumb node")
    };

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let ltr = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true).spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(thumb_margin_left(&app, ltr), 28.0, "LTR checked margin");

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = rtl_theme(&mut app);
    let rtl = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true).spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(
        thumb_margin_left(&app, rtl),
        8.0,
        "RTL checked margin mirrors"
    );
}

/// WP-13/X3 radio: horizontal arrows step through reading order in
/// both directions (Flutter `RadioGroup` maps Right to next and
/// Left to previous unconditionally), so under RTL `ArrowRight`
/// still moves to the next option.
#[test]
fn radio_arrows_follow_reading_order_under_rtl() {
    let mut app = test_app();
    let theme = rtl_theme(&mut app);
    let mut group_state = Md3RadioGroupState::new(3);
    group_state.selected_index = Some(0);
    let group = app.world_mut().spawn((Node::default(), group_state)).id();
    let mut options = Vec::new();
    for index in 0..3 {
        let option = {
            let mut commands = app.world_mut().commands();
            Md3RadioButton::new(index)
                .selected(index == 0)
                .spawn(&mut commands, group, &theme)
        };
        options.push(option);
    }
    app.update();
    if app.world().contains_resource::<InputFocus>() {
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(options[0], FocusCause::Navigated);
    }
    let press_arrow = |app: &mut App, key_code: KeyCode, logical: Key, focused: Entity| {
        app.world_mut().trigger(FocusedInput::new(
            focused,
            super::common::keyboard_input(key_code, logical),
            Entity::PLACEHOLDER,
        ));
        app.update();
    };
    let selected = |app: &App| {
        app.world()
            .get::<Md3RadioGroupState>(group)
            .expect("group state")
            .selected_index
    };

    // RTL: reading order still runs 0 -> 1 -> 2, so Right = next and
    // Left = previous (wrapping), exactly as in LTR.
    press_arrow(&mut app, KeyCode::ArrowRight, Key::ArrowRight, options[0]);
    assert_eq!(
        selected(&app),
        Some(1),
        "RTL ArrowRight moves to the next option"
    );
    press_arrow(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft, options[1]);
    assert_eq!(
        selected(&app),
        Some(0),
        "RTL ArrowLeft moves to the previous option"
    );
    press_arrow(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft, options[0]);
    assert_eq!(selected(&app), Some(2), "RTL ArrowLeft wraps backward");
}

/// WP-13/X3 text field: RTL spawn mirrors the content row, right-
/// justifies the value text, and measures the caret from the right.
#[test]
fn text_field_rtl_spawn_and_caret() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = rtl_theme(&mut app);
    let field = {
        let mut commands = app.world_mut().commands();
        let mut spawned = None;
        commands.entity(parent).with_children(|child| {
            spawned = Some(
                Md3TextField::new("Label")
                    .value("abc")
                    .prefix("P:")
                    .suffix(":S")
                    .spawn(child, &theme),
            );
        });
        spawned.expect("field entity")
    };
    app.update();

    // Content row mirrors.
    let content_row = descendants(&app, field)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Node>(*entity)
                .is_some_and(|node| node.flex_direction == FlexDirection::RowReverse)
        })
        .expect("RowReverse content row");
    let _ = content_row;

    // Value text right-justified.
    let justified = descendants(&app, field).into_iter().any(|entity| {
        app.world()
            .get::<bevy::text::TextLayout>(entity)
            .is_some_and(|layout| layout.justify == Justify::Right)
    });
    assert!(justified, "value text justified right under RTL");

    // Caret anchors from the right edge once focused.
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .focused = true;
    app.update();
    let caret = descendants(&app, field)
        .into_iter()
        .find(|entity| app.world().get::<Md3TextFieldCaret>(*entity).is_some())
        .expect("caret");
    let node = app.world().get::<Node>(caret).expect("caret node");
    assert!(
        matches!(node.right, Val::Px(px) if px > 0.0),
        "caret measured from the right edge, got right={:?} left={:?}",
        node.right,
        node.left
    );
    assert_eq!(node.left, Val::Auto);
}

/// WP-13/X3 date grid: RTL mirrors the weekday/day columns and the
/// chevron glyphs.
#[test]
fn date_grid_mirrors_under_rtl() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = rtl_theme(&mut app);
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(Md3DatePickerState::new_single(
            Md3DatePickerMode::Docked,
            Md3Date::new(2026, 8, 31),
        ))
        .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Weekday row: content(1) -> calendar(0) -> weekday row(0) -> cells
    // -> texts. Logical en order is S M T W T F S; mirrored visual
    // order is S F T W T M S (second cell Friday, not Monday).
    let content = children_of(&app, picker)[1];
    let calendar = children_of(&app, content)[0];
    // Weekday row and day grid sit inside the clipped slide area.
    let slide_area = children_of(&app, calendar)[0];
    let weekday_row = children_of(&app, slide_area)[0];
    let weekday_text = |index: usize| {
        let cell = children_of(&app, weekday_row)[index];
        let label = children_of(&app, cell)[0];
        app.world()
            .get::<bevy::prelude::Text>(label)
            .expect("weekday text")
            .0
            .clone()
    };
    assert_eq!(weekday_text(0), "S", "RTL weekday columns reversed");
    assert_eq!(weekday_text(1), "F", "second visual column is Friday");

    // Previous-month chevron glyph mirrors to the right-pointing one.
    let previous = labeled_descendant(&app, picker, "Previous month");
    let glyph = descendants(&app, previous)
        .into_iter()
        .find_map(|entity| app.world().get::<bevy::prelude::Text>(entity))
        .expect("chevron glyph");
    assert_eq!(glyph.0, "\u{E5CC}", "RTL previous chevron points right");
}

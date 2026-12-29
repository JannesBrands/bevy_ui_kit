use super::common::{activate, children_of, current_theme, node, px, root, settle, test_app};
use super::{background, border};

use bevy::color::Color;
use bevy::prelude::TextColor;

use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3CheckboxState, Md3CheckboxValue, Md3Chip, Md3ChipKind, Md3RadioButton,
    Md3Switch, SELECTION_TOUCH_TARGET_DP,
};

use bevy_ui_material::core::states::{Md3Disabled, Md3Selected};
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_layer::disabled_color;

use bevy_ui_material::foundations::theme::ThemeBackgroundColor;

/// Ports `checkbox_test.dart` -> 'has semantic events'.
#[test]
fn checkbox_activation_toggles_value_and_selection() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let layout = node(&app, entity);
    assert!((px(layout.width) - SELECTION_TOUCH_TARGET_DP).abs() < 1e-3);
    assert!((px(layout.height) - SELECTION_TOUCH_TARGET_DP).abs() < 1e-3);
    assert_eq!(
        app.world()
            .entity(entity)
            .get::<Md3CheckboxState>()
            .expect("checkbox state")
            .value,
        Md3CheckboxValue::Unchecked
    );
    assert!(app.world().entity(entity).get::<Md3Selected>().is_none());

    activate(&mut app, entity);
    assert_eq!(
        app.world()
            .entity(entity)
            .get::<Md3CheckboxState>()
            .expect("checkbox state")
            .value,
        Md3CheckboxValue::Checked
    );
    assert!(app.world().entity(entity).get::<Md3Selected>().is_some());

    activate(&mut app, entity);
    assert_eq!(
        app.world()
            .entity(entity)
            .get::<Md3CheckboxState>()
            .expect("checkbox state")
            .value,
        Md3CheckboxValue::Unchecked
    );
    assert!(app.world().entity(entity).get::<Md3Selected>().is_none());
}

/// Ports `checkbox_test.dart` -> 'Checkbox semantics' (disabled branch).
#[test]
fn checkbox_disabled_ignores_activation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);
    assert!(app.world().entity(entity).get::<Md3Disabled>().is_some());

    activate(&mut app, entity);
    let state = *app
        .world()
        .entity(entity)
        .get::<Md3CheckboxState>()
        .expect("checkbox state");
    assert_eq!(state.value, Md3CheckboxValue::Unchecked);
    assert!(app.world().entity(entity).get::<Md3Selected>().is_none());
}

/// Ports `checkbox_test.dart` ->
/// '`Material3` - Checkbox has default error color when `isError` is set to true'.
#[test]
fn checkbox_error_fills_with_error() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::checked()
            .error()
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let indicator = children_of(&app, entity)
        .first()
        .copied()
        .expect("checkbox indicator");
    assert_eq!(background(&app, indicator), scheme.error);
    assert_eq!(border(&app, indicator), scheme.error);
    assert_eq!(
        app.world()
            .entity(indicator)
            .get::<ThemeBackgroundColor>()
            .expect("fill token")
            .0,
        SemanticToken::Error
    );
}

/// Ports `checkbox_test.dart` ->
/// '`Material3` - Checkbox has default error color when `isError` is set to true'
/// (check-mark branch).
#[test]
fn checkbox_error_check_mark_uses_on_error() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::checked()
            .error()
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    // The check is painted as stroke rectangles on the mark plate
    // (root children: indicator, plate, disc).
    let plate = children_of(&app, entity)
        .get(1)
        .copied()
        .expect("checkbox mark plate");
    let stroke = children_of(&app, plate)
        .first()
        .copied()
        .expect("check stroke");
    assert_eq!(background(&app, stroke), scheme.on_error);
    assert_eq!(
        app.world()
            .entity(stroke)
            .get::<ThemeBackgroundColor>()
            .expect("stroke token")
            .0,
        SemanticToken::OnError
    );
}

/// Ports `checkbox_test.dart` -> 'Checkbox tristate: true'.
#[test]
fn checkbox_tristate_cycles_through_null_false_true() {
    let mut state = Md3CheckboxState::new(Md3CheckboxValue::Indeterminate);
    assert_eq!(state.activate(), Md3CheckboxValue::Unchecked);
    assert_eq!(state.activate(), Md3CheckboxValue::Checked);
    assert_eq!(state.activate(), Md3CheckboxValue::Indeterminate);
}

/// Ports the M3 disabled resolvers for checkbox, switch, radio and chip.
///
/// Content uses `onSurface` at 38 %, containers and outlines use `onSurface` at
/// 12 % (`checkbox_defaults_m3.g.dart:20-54`,
/// `switch_defaults_m3.g.dart:18-79`, `radio_defaults_m3.g.dart:20-40`,
/// `chip_defaults_m3.g.dart:42-47`).
#[test]
fn disabled_selection_controls_use_m3_tokens() {
    let mut app = test_app();
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let disabled_content = disabled_color(&scheme, 0.38);
    let disabled_container = disabled_color(&scheme, 0.12);

    let unchecked_parent = root(&mut app);
    let checked_parent = root(&mut app);
    let (unchecked, checked) = {
        let mut commands = app.world_mut().commands();
        (
            Md3Checkbox::new()
                .disabled()
                .spawn(&mut commands, unchecked_parent, &theme),
            Md3Checkbox::checked()
                .disabled()
                .spawn(&mut commands, checked_parent, &theme),
        )
    };
    settle(&mut app);
    let unchecked_indicator = children_of(&app, unchecked)[0];
    assert_eq!(
        border(&app, unchecked_indicator),
        disabled_content,
        "an unchecked disabled checkbox keeps the 38 % outline"
    );
    assert_eq!(background(&app, unchecked_indicator), Color::NONE);
    let checked_indicator = children_of(&app, checked)[0];
    assert_eq!(
        background(&app, checked_indicator),
        disabled_content,
        "a checked disabled checkbox fills with `onSurface` 38 %"
    );
    assert_eq!(border(&app, checked_indicator), Color::NONE);
    let checked_plate = children_of(&app, checked)[1];
    let checked_stroke = children_of(&app, checked_plate)[0];
    assert_eq!(
        background(&app, checked_stroke),
        scheme.surface,
        "the disabled check mark uses `surface`"
    );

    let radio_parent = root(&mut app);
    let radio = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .selected(true)
            .disabled()
            .spawn(&mut commands, radio_parent, &theme)
    };
    settle(&mut app);
    let ring = children_of(&app, radio)[0];
    assert_eq!(border(&app, ring), disabled_content);
    let dot = children_of(&app, ring)[0];
    assert_eq!(background(&app, dot), disabled_content);

    let chip_parent = root(&mut app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Disabled", Md3ChipKind::Filter)
            .disabled()
            .spawn(&mut commands, chip_parent, &theme)
    };
    settle(&mut app);
    let paint = children_of(&app, chip)[0];
    assert_eq!(
        background(&app, paint),
        Color::NONE,
        "a disabled flat chip container is transparent (`filter_chip.dart` null)"
    );
    // The disabled outline rides the foreground border overlay, the
    // paint node's last child.
    let overlay = *children_of(&app, paint)
        .last()
        .expect("chip border overlay is the paint node's last child");
    assert_eq!(border(&app, overlay), disabled_container);
    let label = children_of(&app, paint)[1];
    assert_eq!(
        app.world().get::<TextColor>(label).expect("label colour").0,
        disabled_content,
        "disabled chip content uses `onSurface` 38 %"
    );

    let switch_parent = root(&mut app);
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true)
            .with_icons()
            .disabled()
            .spawn(&mut commands, switch_parent, &theme)
    };
    settle(&mut app);
    // The painted track is the first child of the padded root box; the thumb
    // follows it.
    let track = children_of(&app, switch)[0];
    assert_eq!(
        background(&app, track),
        disabled_container,
        "a selected disabled switch track uses `onSurface` 12 %"
    );
    // WP-1/S4: a selected switch paints a transparent outline even when
    // disabled (selected wins over disabled, `switch.dart:2254-2259`).
    // The outline rides its own sibling over the fill (children:
    // track, outline, thumb, disc).
    let outline = children_of(&app, switch)[1];
    assert_eq!(
        border(&app, outline),
        Color::NONE,
        "a selected disabled switch outline is transparent"
    );
    let thumb = children_of(&app, switch)[2];
    assert_eq!(
        background(&app, thumb),
        scheme.surface,
        "a selected disabled thumb stays opaque `surface`"
    );
    let icon = children_of(&app, thumb)[0];
    assert_eq!(
        app.world().get::<TextColor>(icon).expect("icon colour").0,
        disabled_content,
        "a selected disabled thumb icon uses `onSurface` 38 %"
    );
}

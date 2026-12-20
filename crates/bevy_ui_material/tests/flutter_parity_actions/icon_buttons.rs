use super::common::{
    activate, assert_px, background_token, current_theme, node, painted_of, spawn_parent, test_app,
    text_token,
};

use super::{count_toggled, total};

use bevy_ui_material::components::actions::{IconButton, Md3IconButton, Md3IconButtonVariant};

use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
use bevy_ui_material::core::assets::Md3IconId;

use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::core::states::{Md3Disabled, Md3Selected};

use bevy_ui_material::foundations::theme::ThemeBorderColor;

use bevy_ui_material::SemanticToken;

#[test]
/// Ports `test/icon_button_test.dart` › `IconButton defaults - M3`.
fn icon_button_defaults_match_m3() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = app
        .world()
        .entity(button)
        .get::<IconButton>()
        .expect("icon button");
    assert_eq!(spec.variant, Md3IconButtonVariant::Standard);
    assert_eq!(background_token(&app, button), None);
    assert_eq!(
        text_token(&app, button),
        Some(SemanticToken::OnSurfaceVariant)
    );
    let layout = node(&app, button);
    // The standard variant paints the 40 dp `minimumSize` surface (radius
    // 20) inside the 48 dp tap-target footprint (`icon_button.dart:1124-1129`,
    // `button_style_button.dart:595-613`).
    assert_px(layout.width, 40.0);
    assert_px(layout.min_width, 40.0);
    assert_px(layout.min_height, 40.0);
    let meta = app
        .world()
        .entity(button)
        .get::<Md3A11yMeta>()
        .expect("a11y meta");
    assert_eq!(meta.role, Md3A11yRole::Button);
    assert_eq!(meta.label.as_deref(), Some("favorite"));
}

#[test]
/// Ports `test/icon_button_test.dart` › `IconButton.fill defaults - M3`,
/// `IconButton.filledTonal defaults - M3` and `IconButton.outlined defaults - M3`.
fn icon_button_variants_use_expected_tokens() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let filled = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Add)
            .variant(Md3IconButtonVariant::Filled)
            .spawn(&mut commands, parent, &theme)
    };
    let tonal = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Edit)
            .variant(Md3IconButtonVariant::Tonal)
            .spawn(&mut commands, parent, &theme)
    };
    let outlined = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Search)
            .variant(Md3IconButtonVariant::Outlined)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(background_token(&app, filled), Some(SemanticToken::Primary));
    assert_eq!(text_token(&app, filled), Some(SemanticToken::OnPrimary));
    assert_eq!(
        background_token(&app, tonal),
        Some(SemanticToken::SecondaryContainer)
    );
    assert_eq!(
        text_token(&app, tonal),
        Some(SemanticToken::OnSecondaryContainer)
    );
    assert_eq!(background_token(&app, outlined), None);
    let border = app
        .world()
        .entity(painted_of(&app, outlined))
        .get::<ThemeBorderColor>()
        .expect("outline token");
    assert_eq!(border.0, SemanticToken::Outline);
    assert_px(node(&app, outlined).border.top, 1.0);
}

#[test]
/// Ports `test/icon_button_test.dart` › `Icon button is selectable when isSelected is not null`.
fn icon_button_toggle_updates_selected_state() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Check)
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let toggled = count_toggled(&mut app, button);
    activate(&mut app, button);
    assert_eq!(total(&toggled), 1);
    assert!(
        app.world()
            .entity(button)
            .get::<IconButton>()
            .expect("icon button")
            .is_selected()
    );
    assert!(app.world().entity(button).get::<Md3Selected>().is_some());
    let interaction = app
        .world()
        .entity(button)
        .get::<Md3InteractionState>()
        .expect("interaction");
    assert!(interaction.selected);

    activate(&mut app, button);
    assert_eq!(total(&toggled), 2);
    assert!(app.world().entity(button).get::<Md3Selected>().is_none());
}

#[test]
/// Ports `test/icon_button_test.dart` › `Toggleable IconButton.fill defaults - M3`
/// (selected foreground branch).
fn icon_button_selected_content_is_primary() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Check)
            .selected(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(text_token(&app, button), Some(SemanticToken::Primary));
}

#[test]
/// Ports `test/icon_button_test.dart` › `IconButton Semantics (disabled) - M2`
/// and `Disabled IconButton can't be traversed to when disabled`.
fn icon_button_disabled_ignores_activation() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Delete)
            .toggle(false)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let toggled = count_toggled(&mut app, button);
    activate(&mut app, button);
    assert_eq!(total(&toggled), 0);
    let spec = app
        .world()
        .entity(button)
        .get::<IconButton>()
        .expect("icon button");
    assert!(spec.disabled);
    assert!(!spec.is_selected());
    assert!(app.world().entity(button).get::<Md3Disabled>().is_some());
    let meta = app
        .world()
        .entity(button)
        .get::<Md3A11yMeta>()
        .expect("a11y meta");
    assert!(meta.disabled);
}

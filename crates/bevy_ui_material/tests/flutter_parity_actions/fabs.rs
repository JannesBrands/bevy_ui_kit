use super::common::{
    activate, assert_px, background_token, current_theme, node, painted_of, spawn_parent, test_app,
    text_token,
};

use super::{assert_radii, count_toggled, display_of, label_child, total};

use bevy_ui_material::components::actions::{
    ExtendedFab, Fab, FabMenu, Md3ExtendedFab, Md3Fab, Md3FabColor, Md3FabMenu, Md3FabMenuState,
    Md3FabSize,
};

use bevy_ui_material::core::a11y::Md3A11yMeta;

use bevy_ui_material::core::assets::Md3IconId;

use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};

use bevy_ui_material::{Md3RippleState, Md3StackedHighlights, SemanticToken};
#[test]
/// Ports `test/floating_action_button_test.dart` ›
/// `FloatingActionButton.large configures correct size` and the default elevation in
/// `Floating Action Button states elevation`.
fn fab_default_size_colors_and_elevation() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let regular = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Edit).spawn(&mut commands, parent, &theme)
    };
    let large = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .size(Md3FabSize::Large)
            .color(Md3FabColor::Secondary)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = app.world().entity(regular).get::<Fab>().expect("fab");
    assert_eq!(spec.size, Md3FabSize::Standard);
    assert_eq!(
        background_token(&app, regular),
        Some(SemanticToken::PrimaryContainer)
    );
    assert_eq!(
        text_token(&app, regular),
        Some(SemanticToken::OnPrimaryContainer)
    );
    let layout = node(&app, regular);
    assert_px(layout.width, 56.0);
    assert_px(layout.height, 56.0);
    let elevation = app
        .world()
        .entity(painted_of(&app, regular))
        .get::<ThemeElevation>()
        .expect("elevation");
    assert_eq!(elevation.level, ElevationLevel::Level3);
    assert!((elevation.dp() - 6.0).abs() < 1e-3);

    let large_layout = node(&app, large);
    assert_px(large_layout.width, 96.0);
    assert_px(large_layout.height, 96.0);
    assert_eq!(
        background_token(&app, large),
        Some(SemanticToken::SecondaryContainer)
    );
}

#[test]
/// Ports `test/floating_action_button_test.dart` › `FloatingActionButton.isExtended`
/// (default `RoundedRectangleBorder` radius 16).
fn fab_corner_radius_is_sixteen() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Edit).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let ripple = app
        .world()
        .entity(fab)
        .get::<Md3RippleState>()
        .expect("ripple state");
    assert_radii(ripple.corner_radii_array(), [16.0; 4]);
}

#[test]
/// Ports `test/floating_action_button_test.dart` ›
/// `FloatingActionButton.small configures correct size` (40 dp).
fn fab_small_size_is_forty() {
    assert!(
        Md3FabSize::ALL
            .iter()
            .any(|size| (size.diameter_dp() - 40.0).abs() < 1e-3),
        "Md3FabSize has no 40 dp tier"
    );
}

#[test]
/// Ports `test/floating_action_button_test.dart` › `FloatingActionButton.isExtended`
/// (56 dp height, 6 dp elevation, `primaryContainer`).
fn extended_fab_height_and_elevation() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create").spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = app
        .world()
        .entity(fab)
        .get::<ExtendedFab>()
        .expect("extended fab");
    assert!(spec.expanded);
    assert_px(node(&app, fab).height, 56.0);
    assert_eq!(
        background_token(&app, fab),
        Some(SemanticToken::PrimaryContainer)
    );
    let elevation = app
        .world()
        .entity(painted_of(&app, fab))
        .get::<ThemeElevation>()
        .expect("elevation");
    assert!((elevation.dp() - 6.0).abs() < 1e-3);
    let meta = app
        .world()
        .entity(fab)
        .get::<Md3A11yMeta>()
        .expect("a11y meta");
    assert_eq!(meta.label.as_deref(), Some("Create"));
}

#[test]
/// Ports `test/floating_action_button_test.dart` › `FloatingActionButton.isExtended`
/// (16 icon / 8 label / 20 trailing metrics).
fn extended_fab_leading_padding_is_sixteen() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create").spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_px(node(&app, fab).padding.left, 16.0);
    let label = label_child(&app, fab);
    assert_px(node(&app, label).margin.left, 0.0);
}

#[test]
/// Ports the FAB-menu interaction flow of `test/floating_action_button_test.dart`
/// › `Floating Action Button control test` (open, close, action visibility).
fn fab_menu_opens_and_closes() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3FabMenu::new()
            .action(Md3IconId::Edit, "Edit")
            .action(Md3IconId::Delete, "Delete")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = app.world().entity(menu).get::<FabMenu>().expect("fab menu");
    assert_eq!(spec.actions.len(), 2);
    let trigger = spec.trigger;
    let close = spec.close.expect("close button");
    let action = spec.actions[0];
    assert_eq!(display_of(&app, action), bevy::ui::Display::None);

    let toggled = count_toggled(&mut app, menu);
    activate(&mut app, trigger);
    assert!(
        app.world()
            .entity(menu)
            .get::<Md3FabMenuState>()
            .expect("menu state")
            .open
    );
    assert_eq!(display_of(&app, action), bevy::ui::Display::Flex);
    assert_eq!(display_of(&app, trigger), bevy::ui::Display::None);

    activate(&mut app, close);
    assert!(
        !app.world()
            .entity(menu)
            .get::<Md3FabMenuState>()
            .expect("menu state")
            .open
    );
    assert_eq!(total(&toggled), 2);
}

#[test]
/// Ports the FAB's `RawMaterialButton` `InkWell` wiring
/// (`floating_action_button.dart` build, `button.dart:400-403`): no
/// `highlightColor` is passed, so the pressed layer is the plain theme
/// highlight grey while the splash disc keeps the FAB `splashColor`
/// (`onPrimaryContainer` by default). At a hovered press Flutter
/// therefore paints hover `onPrimaryContainer` at 0.08 under the grey
/// highlight (0.4 fading in over 200 ms) under an `onPrimaryContainer`
/// disc — not an `onPrimaryContainer` pressed wash at 0.10.
fn fab_pressed_highlight_is_plain_grey_with_on_primary_container_disc() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let custom_disc = bevy::color::Color::srgb(0.1, 0.2, 0.3);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .splash_color(custom_disc)
            .spawn(&mut commands, parent, &theme)
    };
    let extended = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create").spawn(&mut commands, parent, &theme)
    };
    app.update();

    for entity in [fab, extended] {
        let stacked = app
            .world()
            .entity(entity)
            .get::<Md3StackedHighlights>()
            .expect("stacked highlights");
        assert!(
            stacked.pressed_plain_highlight,
            "FAB pressed layer must be the plain highlight grey"
        );
        assert_eq!(
            stacked.splash_token,
            Some(SemanticToken::OnPrimaryContainer),
            "FAB disc defaults to onPrimaryContainer"
        );
        let layers = stacked.layers(Some(&theme), bevy::color::Color::BLACK);
        let grey = layers[2].0.to_srgba();
        let bc = 188.0_f32 / 255.0;
        assert!(
            (grey.red - bc).abs() < 1e-6
                && (grey.green - bc).abs() < 1e-6
                && (grey.blue - bc).abs() < 1e-6
                && (layers[2].1 - 102.0_f32 / 255.0).abs() < 1e-6,
            "pressed layer resolves to the light highlight grey at 0x66/255: {grey:?} @{}",
            layers[2].1
        );
    }
    let stacked = app
        .world()
        .entity(fab)
        .get::<Md3StackedHighlights>()
        .expect("stacked highlights");
    assert_eq!(
        stacked.splash_tint,
        Some(custom_disc),
        "an explicit splashColor overrides the disc role"
    );
}

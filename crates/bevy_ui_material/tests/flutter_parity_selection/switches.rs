use super::border;
use super::common::{activate, children_of, current_theme, node, px, root, settle, test_app, tick};

use std::time::Duration;

use bevy::color::Color;

use bevy::prelude::{Text, TextColor};
use bevy::ui::PositionType;

use bevy_ui_material::components::selection::{Md3Switch, Md3SwitchState};

use bevy_ui_material::core::states::{Md3Disabled, Md3Selected};

/// Ports `switch_test.dart` -> 'Switch can toggle on tap'.
#[test]
fn switch_activation_toggles_value() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);
    assert!(
        !app.world()
            .entity(entity)
            .get::<Md3SwitchState>()
            .expect("switch state")
            .checked
    );

    activate(&mut app, entity);
    assert!(
        app.world()
            .entity(entity)
            .get::<Md3SwitchState>()
            .expect("switch state")
            .checked
    );
    assert!(app.world().entity(entity).get::<Md3Selected>().is_some());

    activate(&mut app, entity);
    assert!(
        !app.world()
            .entity(entity)
            .get::<Md3SwitchState>()
            .expect("switch state")
            .checked
    );
    assert!(app.world().entity(entity).get::<Md3Selected>().is_none());
}

/// Ports `switch_test.dart` ->
/// '`Material3` - Inactive Switch has default colors when disabled'.
#[test]
fn switch_disabled_keeps_value() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);
    assert!(app.world().entity(entity).get::<Md3Disabled>().is_some());

    activate(&mut app, entity);
    assert!(
        app.world()
            .entity(entity)
            .get::<Md3SwitchState>()
            .expect("switch state")
            .checked
    );
}

/// Ports `switch_test.dart` -> '`Material3` - Switch has default colors when
/// enabled' (track outline).
#[test]
fn switch_selected_track_outline_is_transparent() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true).spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    // The painted track is the first child of the padded root box; a checked
    // switch paints a transparent track outline.
    let track = children_of(&app, entity)
        .first()
        .copied()
        .expect("switch track");
    assert_eq!(border(&app, track), Color::NONE);
}

/// Ports `switch_test.dart` -> '`Material3` - Switch has default colors when
/// enabled' (thumb size).
#[test]
fn switch_inactive_thumb_is_sixteen_dp() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    // Children order: painted track, outline sibling, then thumb (the
    // thumb stays a direct root child so the transition system finds
    // it there).
    let thumb = children_of(&app, entity)
        .get(2)
        .copied()
        .expect("switch thumb");
    assert!((px(node(&app, thumb).width) - 16.0).abs() < 1e-3);
}

/// Ports `switch_test.dart` › `'Material3 - Switch thumb icon'` and
/// `switch_defaults_m3.g.dart:143-188`.
///
/// With `thumbIcon`, the M3 thumb keeps the 24 dp icon size in both positions
/// and draws `Icons.close` off / `Icons.check` on.
#[test]
fn switch_thumb_icons_render_close_and_check() {
    let mut app = test_app();
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let off_parent = root(&mut app);
    let off = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false)
            .with_icons()
            .spawn(&mut commands, off_parent, &theme)
    };
    let on_parent = root(&mut app);
    let on = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true)
            .with_icons()
            .spawn(&mut commands, on_parent, &theme)
    };
    settle(&mut app);

    let off_thumb = children_of(&app, off)[2];
    assert_eq!(px(node(&app, off_thumb).width), 24.0);
    let off_icon = children_of(&app, off_thumb)[0];
    assert_eq!(
        app.world().get::<Text>(off_icon).expect("icon glyph").0,
        "\u{E5CD}"
    );
    assert_eq!(
        app.world()
            .get::<TextColor>(off_icon)
            .expect("icon colour")
            .0,
        scheme.surface_container_highest,
        "the inactive icon uses `surfaceContainerHighest`"
    );

    let on_thumb = children_of(&app, on)[2];
    assert_eq!(px(node(&app, on_thumb).width), 24.0);
    let on_icon = children_of(&app, on_thumb)[0];
    assert_eq!(
        app.world().get::<Text>(on_icon).expect("icon glyph").0,
        "\u{E5CA}"
    );
    assert_eq!(
        app.world()
            .get::<TextColor>(on_icon)
            .expect("icon colour")
            .0,
        scheme.on_primary_container,
        "the active icon uses `onPrimaryContainer`"
    );

    // Toggling flips the glyph and colour following the animated
    // position (WP-26-2: Flutter picks the icon by
    // `currentValue < 0.5` in `_SwitchPainter.paint`), without
    // changing the 24 dp thumb. At progress 0 the inactive glyph
    // still shows; once the 300 ms run settles it flips to check.
    activate(&mut app, off);
    assert_eq!(
        app.world().get::<Text>(off_icon).expect("icon glyph").0,
        "\u{E5CD}",
        "the icon follows the animated position, not the target value"
    );
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::from_millis(200));
    app.update();
    app.update();
    assert_eq!(
        app.world().get::<Text>(off_icon).expect("icon glyph").0,
        "\u{E5CA}"
    );
    assert_eq!(
        app.world()
            .get::<TextColor>(off_icon)
            .expect("icon colour")
            .0,
        scheme.on_primary_container
    );
    assert_eq!(px(node(&app, off_thumb).width), 24.0);
}

/// Ports `switch.dart:582-595` (padded `_getSwitchSize`) and
/// `_computeTrackPaintOffset` (`switch.dart:1687-1693`).
///
/// WP-3/S1: the root is the 60 × 48 dp padded wrapper
/// (`MaterialTapTargetSize.padded`, `switch.dart:602-614`): the 52 dp
/// track centres with a 4 dp left offset, the 32 dp track centres
/// vertically at an 8 dp top offset.
#[test]
fn switch_root_is_the_padded_tap_box_with_centred_track() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    let root_node = node(&app, entity);
    assert!(
        (px(root_node.width) - 60.0).abs() < 1e-3,
        "padded wrapper width"
    );
    assert!(
        (px(root_node.height) - 48.0).abs() < 1e-3,
        "padded box height"
    );

    let children = children_of(&app, entity);
    let track_node = node(&app, children[0]);
    assert_eq!(track_node.position_type, PositionType::Absolute);
    assert!((px(track_node.width) - 52.0).abs() < 1e-3, "track width");
    assert!((px(track_node.height) - 32.0).abs() < 1e-3, "track height");
    assert!(
        (px(track_node.top) - 8.0).abs() < 1e-3,
        "centred track offset"
    );
    assert!(
        (px(track_node.left) - 4.0).abs() < 1e-3,
        "track centred with 4 dp left offset in the 60 dp wrapper"
    );

    // The thumb stays a direct root child (the transition system locates it
    // there) and keeps its resting geometry.
    let thumb_node = node(&app, children[2]);
    assert!(
        (px(thumb_node.width) - 16.0).abs() < 1e-3,
        "off thumb width"
    );
    assert!(
        (px(thumb_node.height) - 16.0).abs() < 1e-3,
        "off thumb height"
    );
}

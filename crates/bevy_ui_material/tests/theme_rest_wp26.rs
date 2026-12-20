//! WP-26-11/MAT-01-Rest builder wiring tests: the nine remaining
//! Flutter `*ThemeData` fields plus `scrollbarTheme` resolving at
//! spawn under their builders (widget > builder theme >
//! `Md3Theme` field > M3 default), against Flutter reference
//! values (`bottom_app_bar_theme.dart`, `drawer_theme.dart`,
//! `dropdown_menu_theme.dart`, `text_selection_theme.dart`).

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::{spawn_ui, spawn_widget, test_app};

use bevy::color::Color;
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, BorderRadius, Val};

use bevy_ui_material::components::selection::Md3MenuItem;
use bevy_ui_material::foundations::component_themes_rest::{
    Md3BottomAppBarThemeData, Md3DrawerThemeData, Md3DropdownMenuThemeData, Md3MenuStyleData,
    Md3TextSelectionThemeData,
};
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::foundations::shape::{ShapeSpec, ThemeShape};
use bevy_ui_material::{
    Md3DropdownMenu, Md3NavigationDrawer, Md3TextField, Md3Theme, Md3Toolbar, SemanticToken,
    ThemeBackgroundColor,
};

#[test]
fn bottom_app_bar_theme_drives_toolbars_height_fill_and_elevation() {
    // Flutter defaults: BottomAppBar height 80 dp
    // (`bottom_app_bar_theme.dart`); theme height 96 + `color` +
    // `elevation` win over the docked toolbar defaults.
    let mut app = test_app();
    let mut theme = Md3Theme::default();
    theme.bottom_app_bar_theme = Some(Md3BottomAppBarThemeData {
        color: Some(SemanticToken::Error),
        elevation: Some(ElevationLevel::Level3),
        height_dp: Some(96.0),
        ..Md3BottomAppBarThemeData::default()
    });
    app.insert_resource(theme.clone());

    let toolbar = spawn_ui(&mut app, |child, theme| {
        Md3Toolbar::new().spawn(child, theme)
    });
    let node = app.world().entity(toolbar).get::<Node>().expect("node");
    assert_eq!(node.height, Val::Px(96.0));
    assert_eq!(
        app.world()
            .entity(toolbar)
            .get::<BackgroundColor>()
            .expect("fill")
            .0,
        theme.color_scheme().color(SemanticToken::Error)
    );
    assert_eq!(
        app.world()
            .entity(toolbar)
            .get::<ThemeElevation>()
            .expect("elevation")
            .level,
        ElevationLevel::Level3
    );
}

#[test]
fn drawer_theme_drives_width_and_trailing_radius_below_navigation_drawer_theme() {
    // `DrawerThemeData.width` (Flutter default 304) and `shape`
    // trailing radius feed the navigation drawer when no explicit
    // widget width/shape was set.
    let mut app = test_app();
    let mut theme = Md3Theme::default();
    theme.drawer_theme = Some(Md3DrawerThemeData {
        width_dp: Some(256.0),
        shape: Some(ShapeSpec::symmetrical(20.0)),
        ..Md3DrawerThemeData::default()
    });
    app.insert_resource(theme);

    let drawer = spawn_ui(&mut app, |child, theme| {
        Md3NavigationDrawer::new(vec![]).spawn(child, theme)
    });
    let node = app.world().entity(drawer).get::<Node>().expect("node");
    assert_eq!(node.width, Val::Px(256.0));
    assert_eq!(
        node.border_radius,
        BorderRadius::px(0.0, 20.0, 20.0, 0.0),
        "start drawer rounds the trailing (right, LTR) corners"
    );
}

#[test]
fn dropdown_menu_style_paints_the_attached_panel() {
    // `DropdownMenuThemeData.menuStyle` projects onto the panel:
    // shape binds as `ThemeShape`, background token resolves the
    // transition surface colour.
    let mut app = test_app();
    let mut theme = Md3Theme::default();
    theme.dropdown_menu_theme = Some(Md3DropdownMenuThemeData {
        menu_style: Some(Md3MenuStyleData {
            background_color: Some(SemanticToken::ErrorContainer),
            shape: Some(ShapeSpec::symmetrical(18.0)),
            ..Md3MenuStyleData::default()
        }),
        ..Md3DropdownMenuThemeData::default()
    });
    app.insert_resource(theme);

    let dropdown = spawn_widget(&mut app, |commands, parent, theme| {
        Md3DropdownMenu::new("Fruit")
            .item(Md3MenuItem::new("apple", "Apple"))
            .spawn(commands, parent, theme)
    });
    let menu = app
        .world()
        .entity(dropdown)
        .get::<bevy_ui_material::Md3DropdownMenuState>()
        .expect("dropdown state")
        .menu;
    assert_eq!(
        app.world()
            .entity(menu)
            .get::<ThemeShape>()
            .expect("panel shape binding")
            .0,
        ShapeSpec::symmetrical(18.0)
    );
    assert_eq!(
        app.world()
            .entity(menu)
            .get::<ThemeBackgroundColor>()
            .expect("panel fill binding")
            .0,
        SemanticToken::ErrorContainer,
        "menuStyle background token resolves the panel fill"
    );
}

#[test]
fn text_selection_theme_paints_the_caret() {
    // `TextSelectionThemeData.cursorColor` is the caret fallback
    // under the widget `cursor_color` (Flutter resolution).
    let caret = Color::srgb_u8(0xB0, 0x00, 0x00);
    let mut app = test_app();
    let mut theme = Md3Theme::default();
    theme.text_selection_theme = Some(Md3TextSelectionThemeData {
        cursor_color: Some(caret),
        ..Md3TextSelectionThemeData::default()
    });
    app.insert_resource(theme);

    let field = spawn_ui(&mut app, |child, theme| {
        Md3TextField::new("Label").value("text").spawn(child, theme)
    });
    // The caret is the descendant carrying the themed caret colour
    // as a concrete `BackgroundColor` (selection pool blocks share
    // the selection colour, the caret the cursor colour).
    let world = app.world();
    let mut found = false;
    let mut stack = vec![field];
    while let Some(entity) = stack.pop() {
        if let Some(background) = world.get::<BackgroundColor>(entity)
            && background.0 == caret
        {
            found = true;
            break;
        }
        if let Some(children) = world.get::<bevy::ecs::hierarchy::Children>(entity) {
            stack.extend(children.iter());
        }
    }
    assert!(found, "themed caret colour paints a descendant node");
}

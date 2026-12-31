//! Component-theme resolution tests (WP-20-1/F03).
//!
//! Every builder listed by the re-audit (`AppBar`, Card, Dialog, Chip,
//! `TabBar`, `NavigationBar`, FAB, Menu) resolves its `*ThemeData` under
//! its explicit widget parameters and over the M3 defaults — Flutter's
//! `widget > theme > defaults` order (`theme_data.dart:576-579`, the
//! per-component `*_theme.dart` files). Each test spawns the same
//! widget three ways (no theme, theme only, widget + theme) and reads
//! the resolved tokens back off the spawned entities.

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
use common::{children_of, destinations, find_text, painted_of, spawn_ui, spawn_widget, test_app};

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::text::TextFont;
use bevy::ui::{BackgroundColor, UiRect, Val};

use bevy_ui_material::components::actions::{Fab, Md3Fab};
use bevy_ui_material::components::containment::Md3Divider;
use bevy_ui_material::components::navigation::Md3TabsState;
use bevy_ui_material::components::navigation::{
    Md3AppBarState, Md3AppBarVariant, Md3NavigationBar, Md3NavigationBarStyle, Md3Tabs,
    Md3TabsStyle,
};
use bevy_ui_material::components::selection::Md3ChipState;
use bevy_ui_material::components::selection::{Md3ChipKind, Md3MenuItem};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation, ThemeShadowColor};
use bevy_ui_material::foundations::shape::{ShapeSpec, ThemeShape};
use bevy_ui_material::foundations::state_property::Md3StateProperty;
use bevy_ui_material::foundations::state_property::{
    Md3CheckboxThemeData, Md3RadioThemeData, Md3SliderThemeData, Md3SwitchThemeData,
};
use bevy_ui_material::foundations::theme::{ThemeBackgroundColor, ThemeTextColor};
use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy_ui_material::{
    Md3AppBar, Md3AppBarThemeData, Md3Badge, Md3BadgeThemeData, Md3Card, Md3CardThemeData,
    Md3Checkbox, Md3Chip, Md3ChipThemeData, Md3Dialog, Md3DialogThemeData, Md3DividerThemeData,
    Md3FloatingActionButtonThemeData, Md3Menu, Md3MenuThemeData, Md3NavigationBarThemeData,
    Md3RadioButton, Md3Slider, Md3Switch, Md3TabBarThemeData, Md3Theme, SemanticToken,
};

/// Constant theme property for a token slot (Flutter `WidgetStatePropertyAll`).
const fn token_property(token: SemanticToken) -> Md3StateProperty<SemanticToken> {
    Md3StateProperty::constant(token)
}

/// Reads the `ThemeBackgroundColor` binding token of `entity`.
fn bg_token(app: &App, entity: Entity) -> SemanticToken {
    app.world()
        .entity(entity)
        .get::<ThemeBackgroundColor>()
        .expect("theme background binding")
        .0
}

/// Reads the `ThemeElevation` level of `entity`.
fn elevation(app: &App, entity: Entity) -> ElevationLevel {
    app.world()
        .entity(entity)
        .get::<ThemeElevation>()
        .expect("theme elevation")
        .level
}

/// Reads the top-left radius of the `ThemeShape` of `entity`.
fn shape_radius(app: &App, entity: Entity) -> f32 {
    app.world()
        .entity(entity)
        .get::<ThemeShape>()
        .expect("theme shape")
        .0
        .top_left
}

#[test]
fn card_theme_resolves_under_widget_parameters() {
    // Flutter `CardThemeData` (`card_theme.dart:247-265`): colour,
    // elevation, shape, margin and shadow colour all resolve
    // widget > theme > variant defaults.
    let theme_data = Md3CardThemeData {
        color: Some(token_property(SemanticToken::Tertiary)),
        elevation: Some(ElevationLevel::Level3),
        shape: Some(ShapeSpec::symmetrical(20.0)),
        margin: Some(bevy_ui_material::core::layout::Md3EdgeInsets::all(8.0)),
        shadow_color: Some(Color::srgb(1.0, 0.0, 0.0)),
        ..Md3CardThemeData::default()
    };

    let mut app = test_app();
    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3Card::<()>::new().spawn(parent, theme)
    });
    assert_eq!(bg_token(&app, plain), SemanticToken::SurfaceContainerLow);
    assert_eq!(elevation(&app, plain), ElevationLevel::Level1);
    assert_eq!(shape_radius(&app, plain), 12.0);

    let themed = spawn_ui(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .theme_data(theme_data.clone())
            .spawn(parent, theme)
    });
    assert_eq!(bg_token(&app, themed), SemanticToken::Tertiary);
    assert_eq!(elevation(&app, themed), ElevationLevel::Level3);
    assert_eq!(shape_radius(&app, themed), 20.0);
    assert_eq!(
        app.world()
            .entity(themed)
            .get::<ThemeShadowColor>()
            .expect("theme shadow")
            .0,
        Color::srgb(1.0, 0.0, 0.0)
    );
    let themed_node = app.world().entity(themed).get::<Node>().expect("card node");
    assert_eq!(themed_node.margin.left, Val::Px(8.0));

    let widget = spawn_ui(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .theme_data(theme_data)
            .color_token(SemanticToken::Error)
            .elevation(ElevationLevel::Level0)
            .shape(ShapeSpec::symmetrical(4.0))
            .spawn(parent, theme)
    });
    assert_eq!(bg_token(&app, widget), SemanticToken::Error);
    assert_eq!(elevation(&app, widget), ElevationLevel::Level0);
    assert_eq!(shape_radius(&app, widget), 4.0);
}

#[test]
fn dialog_theme_resolves_under_widget_parameters() {
    // Flutter `DialogThemeData` (`dialog_theme.dart:355-393`): surface
    // fill, elevation, shape, barrier colour and inset padding.
    let theme_data = Md3DialogThemeData {
        background_color: Some(token_property(SemanticToken::Tertiary)),
        elevation: Some(ElevationLevel::Level1),
        shape: Some(ShapeSpec::symmetrical(12.0)),
        barrier_color: Some(Color::srgb(0.0, 0.0, 1.0)),
        ..Md3DialogThemeData::default()
    };

    let mut app = test_app();
    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3Dialog::new().spawn(parent, theme)
    });
    assert_eq!(bg_token(&app, plain), SemanticToken::SurfaceContainerHigh);
    assert_eq!(elevation(&app, plain), ElevationLevel::Level3);
    assert_eq!(shape_radius(&app, plain), 28.0);

    let themed = spawn_ui(&mut app, |parent, theme| {
        Md3Dialog::new()
            .theme_data(theme_data.clone())
            .spawn(parent, theme)
    });
    assert_eq!(bg_token(&app, themed), SemanticToken::Tertiary);
    assert_eq!(elevation(&app, themed), ElevationLevel::Level1);
    assert_eq!(shape_radius(&app, themed), 12.0);

    let widget = spawn_ui(&mut app, |parent, theme| {
        Md3Dialog::new()
            .theme_data(theme_data)
            .background_token(SemanticToken::Error)
            .elevation(ElevationLevel::Level0)
            .shape(ShapeSpec::symmetrical(4.0))
            .spawn(parent, theme)
    });
    assert_eq!(bg_token(&app, widget), SemanticToken::Error);
    assert_eq!(elevation(&app, widget), ElevationLevel::Level0);
    assert_eq!(shape_radius(&app, widget), 4.0);
}

#[test]
fn app_bar_theme_resolves_and_survives_scrolled_state() {
    // Flutter `AppBarThemeData` (`app_bar_theme.dart:419-467`): an
    // explicit background wins over the scrolled-under fill in every
    // state (`app_bar.dart:934-951`).
    let theme_data = Md3AppBarThemeData {
        background_color: Some(token_property(SemanticToken::Tertiary)),
        foreground_color: Some(token_property(SemanticToken::Error)),
        title_text_style: Some(TypeScaleToken::BodyLarge),
        toolbar_height_dp: Some(72.0),
        ..Md3AppBarThemeData::default()
    };

    let mut app = test_app();
    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title").spawn(parent, theme)
    });
    assert_eq!(bg_token(&app, plain), SemanticToken::Surface);

    let themed = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title")
            .theme_data(theme_data.clone())
            .spawn(parent, theme)
    });
    assert_eq!(bg_token(&app, themed), SemanticToken::Tertiary);
    let themed_node = app.world().entity(themed).get::<Node>().expect("bar node");
    assert_eq!(themed_node.height, Val::Px(72.0));
    let title = find_text(&app, themed, "Title").expect("title text");
    assert_eq!(
        app.world()
            .entity(title)
            .get::<ThemeTextColor>()
            .expect("title colour")
            .0,
        SemanticToken::Error
    );
    assert_eq!(
        app.world()
            .entity(title)
            .get::<ThemeTypography>()
            .expect("title style")
            .0,
        TypeScaleToken::BodyLarge
    );

    // The scrolled-under observer must not overwrite the explicit fill:
    // the explicit background still wins, now carrying the 3 dp
    // scheme-tint overlay Flutter's Material paints over it
    // (`app_bar.dart:950-955,1235-1240`), so the token binding gives
    // way to the tinted snapshot.
    app.world_mut()
        .entity_mut(themed)
        .insert(Md3AppBarState::new(Md3AppBarVariant::Small).with_scrolled(true));
    app.world_mut().flush();
    app.update();
    assert!(
        app.world()
            .entity(themed)
            .get::<ThemeBackgroundColor>()
            .is_none(),
        "scrolled tint snapshot replaces the token binding"
    );
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let expected = bevy_ui_material::foundations::elevation::apply_surface_tint(
        scheme.color(SemanticToken::Tertiary),
        Some(scheme.surface_tint()),
        3.0,
    );
    let actual = app
        .world()
        .entity(themed)
        .get::<BackgroundColor>()
        .expect("scrolled fill")
        .0;
    let (a, e) = (actual.to_srgba(), expected.to_srgba());
    assert!(
        (a.red - e.red).abs() < 0.01
            && (a.green - e.green).abs() < 0.01
            && (a.blue - e.blue).abs() < 0.01,
        "explicit fill keeps winning, tinted at 3 dp: {actual:?} against {expected:?}"
    );
    assert_eq!(elevation(&app, themed), ElevationLevel::Level2);

    let widget = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title")
            .theme_data(theme_data)
            .background_token(SemanticToken::Primary)
            .title_style(TypeScaleToken::HeadlineSmall)
            .spawn(parent, theme)
    });
    assert_eq!(bg_token(&app, widget), SemanticToken::Primary);
    let widget_title = find_text(&app, widget, "Title").expect("title text");
    assert_eq!(
        app.world()
            .entity(widget_title)
            .get::<ThemeTypography>()
            .expect("title style")
            .0,
        TypeScaleToken::HeadlineSmall
    );
}

#[test]
fn fab_theme_resolves_into_spec_and_survives_sync() {
    // Flutter `FloatingActionButtonThemeData`
    // (`floating_action_button_theme.dart:71-112`): background and
    // foreground colours plus the elevation ladder.
    let theme_data = Md3FloatingActionButtonThemeData {
        background_color: Some(token_property(SemanticToken::TertiaryContainer)),
        foreground_color: Some(token_property(SemanticToken::Surface)),
        elevation: Some(ElevationLevel::Level1),
        shape: Some(ShapeSpec::symmetrical(8.0)),
        ..Md3FloatingActionButtonThemeData::default()
    };

    let mut app = test_app();
    let plain = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Fab::new(Md3IconId::Add).spawn(commands, parent, theme)
    });
    let plain_painted = painted_of(&app, plain);
    assert_eq!(
        bg_token(&app, plain_painted),
        SemanticToken::PrimaryContainer
    );

    let themed = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Fab::new(Md3IconId::Add)
            .theme_data(theme_data.clone())
            .spawn(commands, parent, theme)
    });
    // The `Changed<Fab>` sync repaints from the spec on the next frame;
    // the theme tokens stamped on the spec must survive it.
    app.update();
    let spec = app.world().entity(themed).get::<Fab>().expect("fab spec");
    assert_eq!(
        spec.background_token,
        Some(SemanticToken::TertiaryContainer)
    );
    assert_eq!(spec.elevation, Some(ElevationLevel::Level1));
    let themed_painted = painted_of(&app, themed);
    assert_eq!(
        bg_token(&app, themed_painted),
        SemanticToken::TertiaryContainer
    );
    let painted_node = app
        .world()
        .entity(themed_painted)
        .get::<Node>()
        .expect("painted node");
    assert_eq!(painted_node.border_radius.top_left.x, Val::Px(8.0));

    let widget = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Fab::new(Md3IconId::Add)
            .theme_data(theme_data)
            .background_color(Color::srgb(1.0, 0.0, 0.0))
            .elevation(ElevationLevel::Level0)
            .spawn(commands, parent, theme)
    });
    let widget_spec = app.world().entity(widget).get::<Fab>().expect("fab spec");
    assert_eq!(widget_spec.elevation, Some(ElevationLevel::Level0));
    let widget_painted = painted_of(&app, widget);
    assert_eq!(
        app.world()
            .entity(widget_painted)
            .get::<BackgroundColor>()
            .expect("paint")
            .0,
        Color::srgb(1.0, 0.0, 0.0)
    );
}

#[test]
fn chip_theme_resolves_and_survives_selection_repaint() {
    // Flutter `ChipThemeData` (`chip_theme.dart:288-457` simplified):
    // background, checkmark colour, elevation, shape and label style.
    let theme_data = Md3ChipThemeData {
        background_color: Some(token_property(SemanticToken::Tertiary)),
        checkmark_color: Some(token_property(SemanticToken::Error)),
        elevation: Some(ElevationLevel::Level3),
        shape: Some(ShapeSpec::symmetrical(4.0)),
        label_style: Some(TypeScaleToken::BodyLarge),
        ..Md3ChipThemeData::default()
    };

    let mut app = test_app();
    let plain = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Chip::new("Choice", Md3ChipKind::Filter)
            .selected(true)
            .spawn(commands, parent, theme)
    });
    let plain_paint = children_of(&app, plain)[0];
    assert_eq!(
        bg_token(&app, plain_paint),
        SemanticToken::SecondaryContainer
    );

    let themed = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Chip::new("Choice", Md3ChipKind::Filter)
            .selected(true)
            .theme_data(theme_data.clone())
            .spawn(commands, parent, theme)
    });
    let themed_paint = children_of(&app, themed)[0];
    assert_eq!(bg_token(&app, themed_paint), SemanticToken::Tertiary);
    assert_eq!(elevation(&app, themed_paint), ElevationLevel::Level3);
    let paint_node = app
        .world()
        .entity(themed_paint)
        .get::<Node>()
        .expect("paint node");
    assert_eq!(paint_node.border_radius.top_left.x, Val::Px(4.0));
    let label = find_text(&app, themed, "Choice").expect("chip label");
    assert_eq!(
        app.world()
            .entity(label)
            .get::<TextFont>()
            .expect("label font")
            .font_size,
        bevy::text::FontSize::Px(16.0)
    );
    // The checkmark strokes carry the theme's checkmark colour.
    let slot = children_of(&app, themed_paint)[0];
    let plate = children_of(&app, slot)[0];
    let long_stroke = children_of(&app, plate)[1];
    let error = app
        .world()
        .resource::<Md3Theme>()
        .color_scheme()
        .color(SemanticToken::Error);
    assert_eq!(
        app.world()
            .entity(long_stroke)
            .get::<BackgroundColor>()
            .expect("long stroke colour")
            .0,
        error
    );

    // A selection repaint resolves the same carried properties instead
    // of falling back to the framework row (transparent unselected).
    let mut state = app
        .world()
        .entity(themed)
        .get::<Md3ChipState>()
        .expect("chip state")
        .clone();
    state.selected = false;
    app.world_mut().entity_mut(themed).insert(state);
    app.update();
    assert_eq!(bg_token(&app, themed_paint), SemanticToken::Tertiary);

    let widget = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Chip::new("Choice", Md3ChipKind::Filter)
            .selected(true)
            .theme_data(theme_data)
            .background_color(token_property(SemanticToken::Primary))
            .elevation(ElevationLevel::Level0)
            .shape(ShapeSpec::symmetrical(2.0))
            .label_style(TypeScaleToken::HeadlineSmall)
            .spawn(commands, parent, theme)
    });
    let widget_paint = children_of(&app, widget)[0];
    assert_eq!(bg_token(&app, widget_paint), SemanticToken::Primary);
    assert_eq!(elevation(&app, widget_paint), ElevationLevel::Level0);
    let widget_label = find_text(&app, widget, "Choice").expect("chip label");
    assert_eq!(
        app.world()
            .entity(widget_label)
            .get::<TextFont>()
            .expect("label font")
            .font_size,
        bevy::text::FontSize::Px(24.0)
    );
}

#[test]
fn tab_bar_theme_resolves_into_style_component() {
    // Flutter `TabBarThemeData` (`tab_bar_theme.dart:369-412`):
    // label, unselected label and divider colours.
    let theme_data = Md3TabBarThemeData {
        label_color: Some(token_property(SemanticToken::Tertiary)),
        unselected_label_color: Some(token_property(SemanticToken::Error)),
        divider_color: Some(token_property(SemanticToken::Primary)),
        ..Md3TabBarThemeData::default()
    };

    let mut app = test_app();
    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["One", "Two"]).spawn(parent, theme)
    });
    let plain_style = app
        .world()
        .entity(plain)
        .get::<Md3TabsStyle>()
        .expect("tab style");
    assert_eq!(plain_style.label_color, None);

    let themed = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["One", "Two"])
            .theme_data(theme_data.clone())
            .spawn(parent, theme)
    });
    let themed_style = app
        .world()
        .entity(themed)
        .get::<Md3TabsStyle>()
        .expect("tab style");
    assert_eq!(themed_style.label_color, Some(SemanticToken::Tertiary));
    assert_eq!(
        themed_style.unselected_label_color,
        Some(SemanticToken::Error)
    );
    assert_eq!(themed_style.divider_color, Some(SemanticToken::Primary));

    let widget = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["One", "Two"])
            .theme_data(theme_data)
            .label_color(SemanticToken::Primary)
            .spawn(parent, theme)
    });
    let widget_style = app
        .world()
        .entity(widget)
        .get::<Md3TabsStyle>()
        .expect("tab style");
    assert_eq!(widget_style.label_color, Some(SemanticToken::Primary));
    // The tab state lands on the same root (sanity: builder fields survived `action()` conversion).
    assert!(app.world().entity(widget).get::<Md3TabsState>().is_some());
}

#[test]
fn navigation_bar_theme_resolves_into_style_component() {
    // Flutter `NavigationBarThemeData` (`navigation_bar_theme.dart:58-98`):
    // background, indicator colour, height and label text style.
    let theme_data = Md3NavigationBarThemeData {
        background_color: Some(token_property(SemanticToken::Tertiary)),
        indicator_color: Some(token_property(SemanticToken::Error)),
        height_dp: Some(96.0),
        label_text_style: Some(TypeScaleToken::BodyMedium),
        ..Md3NavigationBarThemeData::default()
    };

    let mut app = test_app();
    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    let plain_style = app
        .world()
        .entity(plain)
        .get::<Md3NavigationBarStyle>()
        .expect("navigation style");
    assert_eq!(plain_style.background, SemanticToken::SurfaceContainer);
    assert_eq!(plain_style.indicator, SemanticToken::SecondaryContainer);
    assert_eq!(plain_style.height_dp, 80.0);

    let themed = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .theme_data(theme_data.clone())
            .spawn(parent, theme)
    });
    let themed_style = app
        .world()
        .entity(themed)
        .get::<Md3NavigationBarStyle>()
        .expect("navigation style");
    assert_eq!(themed_style.background, SemanticToken::Tertiary);
    assert_eq!(themed_style.indicator, SemanticToken::Error);
    assert_eq!(themed_style.height_dp, 96.0);
    assert_eq!(themed_style.label_style, TypeScaleToken::BodyMedium);
    let themed_node = app.world().entity(themed).get::<Node>().expect("bar node");
    assert_eq!(themed_node.height, Val::Px(96.0));

    let widget = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .theme_data(theme_data)
            .background(SemanticToken::Surface)
            .height_dp(72.0)
            .spawn(parent, theme)
    });
    let widget_style = app
        .world()
        .entity(widget)
        .get::<Md3NavigationBarStyle>()
        .expect("navigation style");
    assert_eq!(widget_style.background, SemanticToken::Surface);
    assert_eq!(widget_style.height_dp, 72.0);
}

#[test]
fn menu_theme_resolves_under_widget_parameters() {
    // Flutter `PopupMenuThemeData` (`popup_menu_theme.dart:66-112`):
    // panel colour, elevation, shape and menu padding.
    let theme_data = Md3MenuThemeData {
        background_color: Some(token_property(SemanticToken::Tertiary)),
        elevation: Some(ElevationLevel::Level3),
        elevation_dp: None,
        shape: Some(ShapeSpec::symmetrical(20.0)),
        menu_padding: Some(UiRect::all(Val::Px(3.0))),
    };

    let mut app = test_app();
    let plain = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Menu::new()
            .item(Md3MenuItem::new("a", "A"))
            .spawn(commands, parent, theme)
    });
    assert_eq!(elevation(&app, plain), ElevationLevel::Level2);

    let themed = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Menu::new()
            .theme_data(theme_data.clone())
            .item(Md3MenuItem::new("a", "A"))
            .spawn(commands, parent, theme)
    });
    assert_eq!(bg_token(&app, themed), SemanticToken::Tertiary);
    assert_eq!(elevation(&app, themed), ElevationLevel::Level3);
    assert_eq!(shape_radius(&app, themed), 20.0);
    let themed_node = app
        .world()
        .entity(themed)
        .get::<Node>()
        .expect("panel node");
    assert_eq!(themed_node.padding.top, Val::Px(3.0));
    assert_eq!(themed_node.border_radius.top_left.x, Val::Px(20.0));

    let widget = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Menu::new()
            .theme_data(theme_data)
            .background_token(SemanticToken::Error)
            .elevation(ElevationLevel::Level0)
            .shape(ShapeSpec::symmetrical(4.0))
            .item(Md3MenuItem::new("a", "A"))
            .spawn(commands, parent, theme)
    });
    assert_eq!(bg_token(&app, widget), SemanticToken::Error);
    assert_eq!(elevation(&app, widget), ElevationLevel::Level0);
    assert_eq!(shape_radius(&app, widget), 4.0);
}

/// WP-21-1/D4 surface rest: `DividerThemeData` (`divider_theme.dart:53-74`)
/// resolves under the widget parameters — colour role, extent (`space`),
/// thickness, indents and radius — and explicit widget values win.
#[test]
fn divider_theme_resolves_under_widget_parameters() {
    let theme_data = Md3DividerThemeData {
        color: Some(SemanticToken::Primary),
        space_dp: Some(24.0),
        thickness_dp: Some(2.0),
        indent_dp: Some(8.0),
        end_indent_dp: Some(12.0),
        radius_dp: Some(3.0),
    };

    let mut app = test_app();
    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3Divider::new().spawn(parent, theme)
    });
    let plain_line = children_of(&app, plain)
        .into_iter()
        .next()
        .expect("plain hairline");
    assert_eq!(bg_token(&app, plain_line), SemanticToken::OutlineVariant);
    assert_eq!(
        app.world()
            .entity(plain)
            .get::<Node>()
            .expect("plain divider node")
            .height,
        Val::Px(16.0),
        "default extent is Flutter's 16 dp space"
    );

    let themed = spawn_ui(&mut app, |parent, theme| {
        Md3Divider::new()
            .theme_data(theme_data)
            .spawn(parent, theme)
    });
    let themed_line = children_of(&app, themed)
        .into_iter()
        .next()
        .expect("themed hairline");
    assert_eq!(bg_token(&app, themed_line), SemanticToken::Primary);
    let themed_node = app
        .world()
        .entity(themed)
        .get::<Node>()
        .expect("themed divider node");
    assert_eq!(themed_node.height, Val::Px(24.0), "theme space wins");
    assert_eq!(
        themed_node.margin.left,
        Val::Px(8.0),
        "theme indent is the leading margin"
    );
    assert_eq!(themed_node.margin.right, Val::Px(12.0));
    let themed_line_node = app
        .world()
        .entity(themed_line)
        .get::<Node>()
        .expect("themed line node");
    assert_eq!(
        themed_line_node.height,
        Val::Px(2.0),
        "theme thickness wins"
    );
    assert_eq!(themed_line_node.border_radius.top_left.x, Val::Px(3.0));

    let widget = spawn_ui(&mut app, |parent, theme| {
        Md3Divider::new()
            .theme_data(theme_data)
            .color(SemanticToken::Error)
            .space(10.0)
            .thickness(4.0)
            .indent(1.0)
            .radius(5.0)
            .spawn(parent, theme)
    });
    let widget_line = children_of(&app, widget)
        .into_iter()
        .next()
        .expect("widget hairline");
    assert_eq!(bg_token(&app, widget_line), SemanticToken::Error);
    let widget_node = app
        .world()
        .entity(widget)
        .get::<Node>()
        .expect("widget divider node");
    assert_eq!(widget_node.height, Val::Px(10.0), "widget space wins");
    assert_eq!(widget_node.margin.left, Val::Px(1.0));
    assert_eq!(
        widget_node.margin.right,
        Val::Px(12.0),
        "theme endIndent still applies where the widget is silent"
    );
    let widget_line_node = app
        .world()
        .entity(widget_line)
        .get::<Node>()
        .expect("widget line node");
    assert_eq!(widget_line_node.height, Val::Px(4.0));
    assert_eq!(widget_line_node.border_radius.top_left.x, Val::Px(5.0));
}

/// WP-24-5/MAT-01: the `Md3Theme` fields drive builders that carry no
/// `theme_data` clone at all (Flutter `Theme.of(context).cardTheme`),
/// a builder clone fills per field over the theme field, and widget
/// parameters still win over both.
#[test]
fn md_theme_fields_drive_spawns_without_builder_clones() {
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().card_theme = Some(Md3CardThemeData {
        color: Some(token_property(SemanticToken::Tertiary)),
        elevation: Some(ElevationLevel::Level3),
        shape: Some(ShapeSpec::symmetrical(20.0)),
        ..Md3CardThemeData::default()
    });
    app.world_mut().resource_mut::<Md3Theme>().badge_theme = Some(Md3BadgeThemeData {
        background_color: Some(SemanticToken::Tertiary),
        padding_dp: Some(9.0),
        ..Md3BadgeThemeData::default()
    });

    // No builder clone: the theme field alone resolves the card.
    let themed = spawn_ui(&mut app, |parent, theme| {
        Md3Card::<()>::new().spawn(parent, theme)
    });
    assert_eq!(bg_token(&app, themed), SemanticToken::Tertiary);
    assert_eq!(elevation(&app, themed), ElevationLevel::Level3);
    assert_eq!(shape_radius(&app, themed), 20.0);

    // Builder clone fills per field over the theme field: its
    // elevation wins, the theme shape still applies.
    let builder_themed = spawn_ui(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .theme_data(Md3CardThemeData {
                elevation: Some(ElevationLevel::Level5),
                ..Md3CardThemeData::default()
            })
            .spawn(parent, theme)
    });
    assert_eq!(elevation(&app, builder_themed), ElevationLevel::Level5);
    assert_eq!(shape_radius(&app, builder_themed), 20.0);
    assert_eq!(bg_token(&app, builder_themed), SemanticToken::Tertiary);

    // Widget parameter wins over builder theme and theme field.
    let widget = spawn_ui(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .theme_data(Md3CardThemeData {
                elevation: Some(ElevationLevel::Level5),
                ..Md3CardThemeData::default()
            })
            .elevation(ElevationLevel::Level0)
            .spawn(parent, theme)
    });
    assert_eq!(elevation(&app, widget), ElevationLevel::Level0);

    // The new badge theme type resolves the same way (WP-24-5).
    let badge = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Badge::large("3").spawn(commands, parent, theme)
    });
    assert_eq!(bg_token(&app, badge), SemanticToken::Tertiary);
    let badge_node = app.world().entity(badge).get::<Node>().expect("badge node");
    assert_eq!(badge_node.padding.left, Val::Px(9.0));
}

/// WP-24-5/MAT-01: the four formerly orphaned alt types
/// (Checkbox/Radio/Switch/Slider) read their `Md3Theme` fields at
/// spawn, under their widget state properties.
#[test]
fn alt_toggle_and_slider_themes_read_the_md_theme_field() {
    let mut app = test_app();
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.checkbox_theme = Some(Md3CheckboxThemeData {
            fill_color: Some(token_property(SemanticToken::Error)),
            ..Md3CheckboxThemeData::default()
        });
        theme.radio_theme = Some(Md3RadioThemeData {
            fill_color: Some(token_property(SemanticToken::Tertiary)),
            ..Md3RadioThemeData::default()
        });
        theme.switch_theme = Some(Md3SwitchThemeData {
            track_color: Some(token_property(SemanticToken::Error)),
            thumb_color: Some(token_property(SemanticToken::Tertiary)),
            ..Md3SwitchThemeData::default()
        });
        theme.slider_theme = Some(Md3SliderThemeData {
            active_track_color: Some(token_property(SemanticToken::Tertiary)),
            thumb_color: Some(token_property(SemanticToken::Error)),
            ..Md3SliderThemeData::default()
        });
    }
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    // Checkbox: the theme fill paints the indicator; a widget
    // `fill_color` property beats it per state.
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Checkbox::checked().spawn(commands, parent, theme)
    });
    let indicator = children_of(&app, checkbox)[0];
    assert_eq!(
        app.world()
            .entity(indicator)
            .get::<BackgroundColor>()
            .expect("indicator paint")
            .0,
        scheme.color(SemanticToken::Error),
        "checkbox fill comes from Md3Theme.checkbox_theme"
    );
    let widget_checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Checkbox::checked()
            .fill_color(token_property(SemanticToken::Primary))
            .spawn(commands, parent, theme)
    });
    let widget_indicator = children_of(&app, widget_checkbox)[0];
    assert_eq!(
        app.world()
            .entity(widget_indicator)
            .get::<BackgroundColor>()
            .expect("indicator paint")
            .0,
        scheme.color(SemanticToken::Primary),
        "widget fill_color beats the theme field"
    );

    // Radio: the theme fill paints the ring border.
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        Md3RadioButton::new(0).spawn(commands, parent, theme)
    });
    let ring = children_of(&app, radio)[0];
    assert_eq!(
        app.world()
            .entity(ring)
            .get::<bevy::ui::BorderColor>()
            .expect("ring border")
            .top,
        scheme.color(SemanticToken::Tertiary),
        "radio fill comes from Md3Theme.radio_theme"
    );
}

/// WP-24-5 (continued): switch and slider read their theme fields.
#[test]
fn alt_switch_and_slider_themes_read_the_md_theme_field() {
    let mut app = test_app();
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.switch_theme = Some(Md3SwitchThemeData {
            track_color: Some(token_property(SemanticToken::Error)),
            thumb_color: Some(token_property(SemanticToken::Tertiary)),
            ..Md3SwitchThemeData::default()
        });
        theme.slider_theme = Some(Md3SliderThemeData {
            active_track_color: Some(token_property(SemanticToken::Tertiary)),
            thumb_color: Some(token_property(SemanticToken::Error)),
            ..Md3SliderThemeData::default()
        });
    }
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    // Switch: theme track/thumb roles paint the track and thumb.
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Switch::new(false).spawn(commands, parent, theme)
    });
    let paints: Vec<Color> = children_of(&app, switch)
        .iter()
        .filter_map(|child| {
            app.world()
                .entity(*child)
                .get::<BackgroundColor>()
                .map(|paint| paint.0)
        })
        .collect();
    assert!(
        paints.contains(&scheme.color(SemanticToken::Error)),
        "switch track comes from Md3Theme.switch_theme, got {paints:?}"
    );
    assert!(
        paints.contains(&scheme.color(SemanticToken::Tertiary)),
        "switch thumb comes from Md3Theme.switch_theme, got {paints:?}"
    );

    // Slider: theme active/thumb roles bind on the painted children.
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Slider::new().value(0.5).spawn(commands, parent, theme)
    });
    let tokens: Vec<SemanticToken> = children_of(&app, slider)
        .iter()
        .filter_map(|child| {
            app.world()
                .entity(*child)
                .get::<ThemeBackgroundColor>()
                .map(|binding| binding.0)
        })
        .collect();
    assert!(
        tokens.contains(&SemanticToken::Tertiary),
        "slider active track comes from Md3Theme.slider_theme, got {tokens:?}"
    );
    assert!(
        tokens.contains(&SemanticToken::Error),
        "slider thumb comes from Md3Theme.slider_theme, got {tokens:?}"
    );
}

/// WP-24-5/MAT-01: `Md3Theme::lerp` folds the component-theme fields
/// (Flutter `ThemeData.lerp` per-theme counterparts): shapes and
/// concrete colours blend continuously, token slots flip at the
/// midpoint, endpoints stay verbatim.
#[test]
fn md_theme_lerp_blends_component_theme_fields() {
    let mut from = Md3Theme::default();
    from.card_theme = Some(Md3CardThemeData {
        elevation: Some(ElevationLevel::Level0),
        shape: Some(ShapeSpec::symmetrical(4.0)),
        ..Md3CardThemeData::default()
    });
    from.dialog_theme = Some(Md3DialogThemeData {
        barrier_color: Some(Color::srgb(0.0, 0.0, 0.0)),
        ..Md3DialogThemeData::default()
    });
    from.badge_theme = Some(Md3BadgeThemeData {
        background_color: Some(SemanticToken::Error),
        ..Md3BadgeThemeData::default()
    });
    let mut to = Md3Theme::default();
    to.card_theme = Some(Md3CardThemeData {
        elevation: Some(ElevationLevel::Level4),
        shape: Some(ShapeSpec::symmetrical(28.0)),
        ..Md3CardThemeData::default()
    });
    to.dialog_theme = Some(Md3DialogThemeData {
        barrier_color: Some(Color::srgb(1.0, 1.0, 1.0)),
        ..Md3DialogThemeData::default()
    });
    to.badge_theme = Some(Md3BadgeThemeData {
        background_color: Some(SemanticToken::Primary),
        ..Md3BadgeThemeData::default()
    });

    // Endpoints are verbatim, stored optionals included.
    assert_eq!(
        from.clone().lerp(to.clone(), 0.0).card_theme,
        from.card_theme
    );
    assert_eq!(from.clone().lerp(to.clone(), 1.0).card_theme, to.card_theme);

    let early = from.clone().lerp(to.clone(), 0.25);
    let early_card = early.card_theme.expect("early card theme");
    assert_eq!(
        early_card.shape,
        Some(ShapeSpec::symmetrical(10.0)),
        "shape blends 4 -> 28 dp linearly (BorderRadius.lerp)"
    );
    assert_eq!(
        early
            .badge_theme
            .expect("early badge theme")
            .background_color,
        Some(SemanticToken::Error),
        "token slots flip only at the midpoint"
    );

    let mid = from.lerp(to, 0.5);
    let mid_card = mid.card_theme.expect("mid card theme");
    // Elevation 0 -> 8 dp at t = 0.5 is 4 dp: nearest level Level2 (3 dp).
    assert_eq!(mid_card.elevation, Some(ElevationLevel::Level2));
    assert_eq!(mid_card.shape, Some(ShapeSpec::symmetrical(16.0)));
    assert_eq!(
        mid.dialog_theme.expect("mid dialog theme").barrier_color,
        Some(Color::srgb(0.5, 0.5, 0.5)),
        "concrete barrier colours blend channel-wise"
    );
    assert_eq!(
        mid.badge_theme.expect("mid badge theme").background_color,
        Some(SemanticToken::Primary),
        "token slots take the target at t = 0.5"
    );
}

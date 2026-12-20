//! WP-31 parity tests (THEME-01 action icons, THEME-03 picker themes):
//! `Md3ActionIconThemeData` resolution in the back/close/drawer/
//! end-drawer builders (Flutter `action_icons_theme.dart`), and the
//! extended `Md3DatePickerThemeData`/`Md3TimePickerThemeData` day/
//! today/range/header and dial/field/period slots wired into the
//! picker spawn/sync paths (Flutter `date_picker_theme.dart`,
//! `time_picker_theme.dart`).

#![allow(clippy::expect_used, clippy::panic)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::prelude::{Color, MinimalPlugins, Node, Val};
use bevy::text::TextColor;
use bevy::ui::{BackgroundColor, BorderColor};

use bevy_ui_material::components::actions::IconButton;
use bevy_ui_material::components::navigation::{
    Md3BackButton, Md3CloseButton, Md3DrawerButton, Md3EndDrawerButton,
};
use bevy_ui_material::components::selection::{
    Md3DatePicker, Md3DatePickerMode, Md3DatePickerState, Md3TimePicker,
};
use bevy_ui_material::core::assets::{Md3IconId, material_symbol_glyph};
use bevy_ui_material::core::events::Md3Date;
use bevy_ui_material::foundations::component_themes_more::{
    Md3DatePickerDayKind, Md3DatePickerThemeData, Md3TimePickerThemeData,
};
use bevy_ui_material::{
    LayoutDirection, Md3ActionIconKind, Md3ActionIconThemeData, Md3Plugin, Md3Theme, SemanticToken,
};

fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(Md3Plugin);
    app
}

fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        found.push(entity);
        if let Some(children) = app.world().get::<Children>(entity) {
            stack.extend(children.iter());
        }
    }
    found
}

fn backgrounds(app: &App, root: Entity) -> Vec<Color> {
    descendants(app, root)
        .iter()
        .filter_map(|entity| app.world().get::<BackgroundColor>(*entity))
        .map(|bg| bg.0)
        .collect()
}

fn text_colors(app: &App, root: Entity) -> Vec<Color> {
    descendants(app, root)
        .iter()
        .filter_map(|entity| app.world().get::<TextColor>(*entity))
        .map(|color| color.0)
        .collect()
}

// ---------- THEME-01: action icons ----------

#[test]
fn action_icon_defaults_and_rtl_mirror() {
    let theme = Md3Theme::default();
    assert_eq!(theme.action_icon_theme, None);
    assert_eq!(
        theme.action_icon(Md3ActionIconKind::Back),
        Md3IconId::ArrowBack
    );
    assert_eq!(
        theme.action_icon(Md3ActionIconKind::Close),
        Md3IconId::Close
    );
    assert_eq!(
        theme.action_icon(Md3ActionIconKind::Drawer),
        Md3IconId::Menu
    );
    assert_eq!(
        theme.action_icon(Md3ActionIconKind::EndDrawer),
        Md3IconId::Menu
    );
    assert_eq!(
        theme.action_icon_glyph(Md3ActionIconKind::Back),
        material_symbol_glyph(&Md3IconId::ArrowBack)
    );

    let rtl = Md3Theme::default().with_direction(LayoutDirection::Rtl);
    assert_eq!(
        rtl.action_icon(Md3ActionIconKind::Back),
        Md3IconId::ArrowForward,
        "the directional back arrow mirrors in RTL"
    );
    assert_eq!(
        rtl.action_icon(Md3ActionIconKind::Close),
        Md3IconId::Close,
        "non-directional glyphs are untouched"
    );
}

#[test]
fn action_icon_theme_fills_and_flips_in_lerp() {
    let widget = Md3ActionIconThemeData {
        back_icon: Some(Md3IconId::Star),
        ..Md3ActionIconThemeData::default()
    };
    let theme_layer = Md3ActionIconThemeData {
        back_icon: Some(Md3IconId::Home),
        close_icon: Some(Md3IconId::Check),
        ..Md3ActionIconThemeData::default()
    };
    let filled = widget.filled_from_opt(Some(&theme_layer));
    assert_eq!(filled.back_icon, Some(Md3IconId::Star), "widget slot wins");
    assert_eq!(
        filled.close_icon,
        Some(Md3IconId::Check),
        "theme fills gaps"
    );

    let from = Md3Theme::default().with_action_icon_theme(Some(
        Md3ActionIconThemeData::default().back_icon(Md3IconId::Star),
    ));
    let to = Md3Theme::default().with_action_icon_theme(Some(
        Md3ActionIconThemeData::default().back_icon(Md3IconId::Home),
    ));
    assert_eq!(
        from.clone()
            .lerp(to.clone(), 0.49)
            .action_icon(Md3ActionIconKind::Back),
        Md3IconId::Star,
        "icon ids flip at the midpoint, keeping the source below it"
    );
    assert_eq!(
        from.lerp(to, 0.5).action_icon(Md3ActionIconKind::Back),
        Md3IconId::Home
    );
}

#[test]
fn action_icon_theme_applies_in_button_builders_explicit_icon_wins() {
    let mut app = test_app();
    let parent = app.world_mut().spawn_empty().id();
    let theme = Md3Theme::default().with_action_icon_theme(Some(
        Md3ActionIconThemeData::default()
            .back_icon(Md3IconId::Star)
            .close_icon(Md3IconId::Check)
            .drawer_icon(Md3IconId::Home)
            .end_drawer_icon(Md3IconId::Settings),
    ));
    let spawned = {
        let mut commands = app.world_mut().commands();
        let back = Md3BackButton::new().spawn(&mut commands, parent, &theme);
        let back_explicit =
            Md3BackButton::new()
                .icon(Md3IconId::Search)
                .spawn(&mut commands, parent, &theme);
        let close = Md3CloseButton::new().spawn(&mut commands, parent, &theme);
        let drawer = Md3DrawerButton::new().spawn(&mut commands, parent, &theme);
        let end_drawer = Md3EndDrawerButton::new().spawn(&mut commands, parent, &theme);
        (back, back_explicit, close, drawer, end_drawer)
    };
    app.update();
    let icon_of = |entity: Entity| {
        app.world()
            .get::<IconButton>(entity)
            .expect("icon button spec")
            .icon
            .clone()
    };
    assert_eq!(icon_of(spawned.0), Md3IconId::Star, "themed back glyph");
    assert_eq!(
        icon_of(spawned.1),
        Md3IconId::Search,
        "an explicit icon() wins over the theme"
    );
    assert_eq!(icon_of(spawned.2), Md3IconId::Check, "themed close glyph");
    assert_eq!(icon_of(spawned.3), Md3IconId::Home, "themed drawer glyph");
    assert_eq!(
        icon_of(spawned.4),
        Md3IconId::Settings,
        "themed end-drawer glyph"
    );
}

// ---------- THEME-03: date picker theme ----------

#[test]
fn date_picker_theme_resolve_day_defaults_and_overrides() {
    let default = Md3DatePickerThemeData::default();
    assert_eq!(
        default.resolve_day(Md3DatePickerDayKind::Selected),
        (Some(SemanticToken::Primary), SemanticToken::OnPrimary)
    );
    assert_eq!(
        default.resolve_day(Md3DatePickerDayKind::Today),
        (None, SemanticToken::Primary)
    );
    assert_eq!(
        default.resolve_day(Md3DatePickerDayKind::Range),
        (None, SemanticToken::OnSecondaryContainer)
    );
    assert_eq!(
        default.resolve_day(Md3DatePickerDayKind::Disabled),
        (None, SemanticToken::OnSurfaceVariant)
    );
    assert_eq!(
        default.resolve_day(Md3DatePickerDayKind::Default),
        (None, SemanticToken::OnSurface)
    );
    assert_eq!(
        default.today_border(),
        (SemanticToken::Primary, 1.0),
        "the previous today outline is the default"
    );
    assert_eq!(
        default.range_background(),
        SemanticToken::SecondaryContainer
    );

    let themed = Md3DatePickerThemeData {
        selected_day_background_color: Some(SemanticToken::Error),
        today_border_color: Some(SemanticToken::Tertiary),
        today_border_width_dp: Some(2.5),
        range_selection_background_color: Some(SemanticToken::PrimaryContainer),
        ..Md3DatePickerThemeData::default()
    };
    assert_eq!(
        themed.resolve_day(Md3DatePickerDayKind::Selected).0,
        Some(SemanticToken::Error)
    );
    assert_eq!(themed.today_border(), (SemanticToken::Tertiary, 2.5));
    assert_eq!(themed.range_background(), SemanticToken::PrimaryContainer);

    // Builder-over-theme fill is per field.
    let filled = Md3DatePickerThemeData {
        today_border_width_dp: Some(3.0),
        ..Md3DatePickerThemeData::default()
    }
    .filled_from_opt(Some(&themed));
    assert_eq!(filled.today_border_width_dp, Some(3.0));
    assert_eq!(filled.today_border_color, Some(SemanticToken::Tertiary));
}

#[test]
fn date_picker_theme_paints_day_today_range_and_weekday() {
    let mut app = test_app();
    let parent = app.world_mut().spawn_empty().id();
    let mut theme = Md3Theme::default();
    theme.date_picker_theme = Some(Md3DatePickerThemeData {
        selected_day_background_color: Some(SemanticToken::Error),
        selected_day_foreground_color: Some(SemanticToken::OnError),
        today_border_color: Some(SemanticToken::Tertiary),
        today_border_width_dp: Some(2.0),
        range_selection_background_color: Some(SemanticToken::PrimaryContainer),
        weekday_foreground_color: Some(SemanticToken::ErrorContainer),
        ..Md3DatePickerThemeData::default()
    });
    let scheme = theme.color_scheme();
    let state = Md3DatePickerState::new_range(
        Md3DatePickerMode::Docked,
        Md3Date::new(2026, 1, 10),
        Some(Md3Date::new(2026, 1, 20)),
    )
    .with_today(Md3Date::new(2026, 1, 15));
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3DatePicker::new(state).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let bgs = backgrounds(&app, picker);
    assert!(
        bgs.contains(&scheme.color(SemanticToken::Error)),
        "selected day paints the themed fill, got {bgs:?}"
    );
    assert!(
        bgs.contains(&scheme.color(SemanticToken::PrimaryContainer)),
        "range band paints the themed role, got {bgs:?}"
    );
    let texts = text_colors(&app, picker);
    assert!(
        texts.contains(&scheme.color(SemanticToken::OnError)),
        "selected day label paints the themed foreground"
    );
    assert!(
        texts.contains(&scheme.color(SemanticToken::ErrorContainer)),
        "weekday labels paint the themed foreground"
    );
    // Today outline: themed role at the themed width.
    let today_found = descendants(&app, picker).iter().any(|entity| {
        let border = app.world().get::<BorderColor>(*entity);
        let node = app.world().get::<Node>(*entity);
        border.is_some_and(|border| border.top == scheme.color(SemanticToken::Tertiary))
            && node.is_some_and(|node| node.border.top == Val::Px(2.0))
    });
    assert!(today_found, "today cell carries the themed border");

    // Runtime sync path: moving the selection repaints from the same
    // themed slots (the stamped effective theme wins over defaults).
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3DatePickerState>(picker)
            .expect("picker state");
        assert!(
            state.select(Md3Date::new(2026, 1, 12)),
            "selecting a visible enabled day"
        );
    }
    app.update();
    let bgs = backgrounds(&app, picker);
    assert!(
        bgs.contains(&scheme.color(SemanticToken::Error)),
        "sync repaint keeps the themed selected fill on the new day, got {bgs:?}"
    );
}

// ---------- THEME-03: time picker theme ----------

#[test]
fn time_picker_theme_dial_defaults_and_fill() {
    let default = Md3TimePickerThemeData::default();
    assert_eq!(
        default.dial_digit_colors(true),
        (Some(SemanticToken::Primary), SemanticToken::OnPrimary)
    );
    assert_eq!(
        default.dial_digit_colors(false),
        (None, SemanticToken::OnSurface)
    );
    assert_eq!(
        default.selected_day_period_background(),
        SemanticToken::TertiaryContainer
    );

    let themed = Md3TimePickerThemeData {
        dial_hand_color: Some(SemanticToken::Tertiary),
        dial_text_color: Some(SemanticToken::Secondary),
        ..Md3TimePickerThemeData::default()
    };
    let filled = Md3TimePickerThemeData {
        dial_hand_color: Some(SemanticToken::Error),
        ..Md3TimePickerThemeData::default()
    }
    .filled_from_opt(Some(&themed));
    assert_eq!(filled.dial_hand_color, Some(SemanticToken::Error));
    assert_eq!(filled.dial_text_color, Some(SemanticToken::Secondary));
}

#[test]
fn time_picker_theme_paints_dial_hand_and_period() {
    let mut app = test_app();
    let parent = app.world_mut().spawn_empty().id();
    let mut theme = Md3Theme::default();
    theme.time_picker_theme = Some(Md3TimePickerThemeData {
        dial_background_color: Some(SemanticToken::PrimaryContainer),
        dial_hand_color: Some(SemanticToken::Tertiary),
        selected_dial_background_color: Some(SemanticToken::Error),
        selected_dial_text_color: Some(SemanticToken::OnError),
        dial_text_color: Some(SemanticToken::Secondary),
        day_period_background_color: Some(SemanticToken::InverseSurface),
        ..Md3TimePickerThemeData::default()
    });
    let scheme = theme.color_scheme();
    let picker = {
        let mut commands = app.world_mut().commands();
        Md3TimePicker::new(10, 30, false).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let bgs = backgrounds(&app, picker);
    for (token, what) in [
        (SemanticToken::Error, "active dial marker"),
        (SemanticToken::Tertiary, "dial hand / centre dot"),
        (SemanticToken::PrimaryContainer, "dial disc"),
        (SemanticToken::InverseSurface, "period badge"),
    ] {
        assert!(
            bgs.contains(&scheme.color(token)),
            "{what} paints the themed role, got {bgs:?}"
        );
    }
    let texts = text_colors(&app, picker);
    assert!(
        texts.contains(&scheme.color(SemanticToken::OnError)),
        "active dial label paints the themed foreground"
    );
    assert!(
        texts.contains(&scheme.color(SemanticToken::Secondary)),
        "inactive dial labels paint the themed foreground"
    );
}

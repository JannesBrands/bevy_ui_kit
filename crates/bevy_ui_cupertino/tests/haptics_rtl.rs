//! WP-10 acceptance tests: haptic emission sites and spawn-side RTL.
//!
//! Runs on `MinimalPlugins` plus the full [`CupertinoPlugin`] bundle.
//! Haptic events are counted through observers on the requesting entity;
//! RTL is asserted on the spawned `Node` flex directions/paddings only
//! (runtime direction switching is explicitly not promised).

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::prelude::MinimalPlugins;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::widget::Text;
use bevy::ui::{FlexDirection, Node, UiRect};
use bevy::ui_widgets::Activate;

use bevy_ui_cupertino::CupertinoPlugin;
use bevy_ui_cupertino::components::actions::{
    CupertinoButton, CupertinoContextMenu, CupertinoContextMenuAction,
};
use bevy_ui_cupertino::components::navigation::{
    CupertinoNavBarBackButton, CupertinoNavBarRow, CupertinoNavBarTitle, CupertinoNavigationBar,
    CupertinoTabBar, CupertinoTabItem,
};
use bevy_ui_cupertino::components::pickers::{
    CupertinoDateColumn, CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDateTime,
};
use bevy_ui_cupertino::components::selection::{CupertinoSegmentedControl, CupertinoSwitch};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoSearchTextField, CupertinoTextField, CupertinoTextFieldClearButton,
    CupertinoTextFieldPlaceholderText, CupertinoTextSelectionToolbar,
};
use bevy_ui_cupertino::foundation::GestureLongPressed;
use bevy_ui_cupertino::foundations::colors::CupertinoThemeScope;
use bevy_ui_cupertino::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use bevy_ui_cupertino::foundations::icon_theme::CupertinoIconThemeData;
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;
use bevy_ui_cupertino::foundations::localization::CupertinoLocalizations;
use bevy_ui_cupertino::foundations::theme::{CupertinoTextDirection, CupertinoThemeData};

/// Headless app with the full Cupertino bundle and a frozen clock.
fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.update();
    app
}

fn rtl_theme() -> CupertinoThemeData {
    CupertinoThemeData::default().with_direction(CupertinoTextDirection::Rtl)
}

fn flex_of(app: &App, entity: Entity) -> FlexDirection {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .flex_direction
}

fn first_child(app: &App, entity: Entity) -> Entity {
    *app.world()
        .entity(entity)
        .get::<Children>()
        .expect("children")
        .iter()
        .next()
        .expect("first child")
}

#[test]
fn switch_toggle_emits_one_light_haptic() {
    // Flutter `switch.dart:661`: `_handleChanged` ticks Light on every
    // committed toggle (and nowhere else in the switch).
    let mut app = test_app();
    let theme = CupertinoThemeData::default();
    let (parent, switch) = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let switch = CupertinoSwitch::new(false).spawn(&mut commands, parent, &theme);
        (parent, switch)
    };
    let _ = parent;
    app.world_mut().flush();
    let seen: Arc<Mutex<Vec<CupertinoHapticKind>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    app.world_mut()
        .entity_mut(switch)
        .observe(move |event: On<CupertinoHapticRequested>| {
            sink.lock().expect("haptic sink").push(event.kind);
        });
    app.world_mut().trigger(Activate { entity: switch });
    app.update();
    assert_eq!(
        *seen.lock().expect("haptic sink"),
        [CupertinoHapticKind::Light]
    );
}

#[test]
fn context_menu_heavy_haptic_is_opt_in() {
    // Flutter `context_menu.dart:126,398-399`: Heavy on open only behind
    // `enableHapticFeedback` (default off).
    let mut app = test_app();
    let theme = CupertinoThemeData::default();
    let spawn = |app: &mut App, opt_in: bool| {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Act")])
            .enable_haptic_feedback(opt_in)
            .spawn(&mut commands, parent, &theme)
    };
    let quiet = spawn(&mut app, false);
    let loud = spawn(&mut app, true);
    app.world_mut().flush();
    let seen: Arc<Mutex<Vec<(Entity, CupertinoHapticKind)>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    for menu in [quiet, loud] {
        let sink = Arc::clone(&sink);
        app.world_mut()
            .entity_mut(menu)
            .observe(move |event: On<CupertinoHapticRequested>| {
                sink.lock()
                    .expect("haptic sink")
                    .push((event.entity, event.kind));
            });
    }
    app.world_mut()
        .trigger(GestureLongPressed { entity: quiet });
    app.world_mut().trigger(GestureLongPressed { entity: loud });
    app.update();
    assert_eq!(
        *seen.lock().expect("haptic sink"),
        [(loud, CupertinoHapticKind::Heavy)],
        "only the opt-in menu ticks, and only Heavy"
    );
}

#[test]
fn rtl_spawn_reverses_navigation_tab_and_segmented_rows() {
    let mut app = test_app();
    let theme = rtl_theme();
    let (tab_bar, segmented) = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let _ = CupertinoNavigationBar::new("Title").spawn(&mut commands, parent, &theme);
        let tab_bar = CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "One"),
            CupertinoTabItem::new(CupertinoIcon::Home, "Two"),
        ])
        .spawn(&mut commands, parent, &theme);
        let segmented = CupertinoSegmentedControl::new([(1, "A"), (2, "B")], Some(1)).spawn(
            &mut commands,
            parent,
            &theme,
        );
        (tab_bar, segmented)
    };
    app.world_mut().flush();
    let mut row_query = app
        .world_mut()
        .query_filtered::<Entity, bevy::ecs::query::With<CupertinoNavBarRow>>();
    let bar_row = row_query.iter(app.world()).next().expect("nav bar row");
    assert_eq!(flex_of(&app, bar_row), FlexDirection::RowReverse);
    assert_eq!(flex_of(&app, tab_bar), FlexDirection::RowReverse);
    assert_eq!(flex_of(&app, segmented), FlexDirection::RowReverse);

    // Under RowReverse the first segment's separator sits on its
    // physical left edge.
    let first = first_child(&app, segmented);
    let border = app
        .world()
        .entity(first)
        .get::<Node>()
        .expect("node")
        .border;
    // Side strokes are centred outlines on every segment (symmetric
    // under RowReverse), so node borders stay zero and the outline
    // paints both edges.
    assert_eq!(border, UiRect::default());
    assert!(
        app.world()
            .entity(segmented)
            .get::<Children>()
            .expect("segmented children")
            .last()
            .and_then(|overlay| { app.world().entity(*overlay).get::<bevy::ui::BorderColor>() })
            .is_some()
    );
}

#[test]
fn rtl_nav_back_chevron_flips() {
    // WP-4/C-05: the back button always spawns the flippable
    // `CupertinoIcons.back` glyph (`nav_bar.dart:2336`); the icon sync
    // mirrors its rendered `Text` on a runtime direction change
    // without a respawn.
    let mut app = test_app();
    let theme = CupertinoThemeData::default();
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let _ = CupertinoNavigationBar::new("Title").spawn(&mut commands, parent, &theme);
    }
    app.world_mut().flush();
    let mut query = app
        .world_mut()
        .query_filtered::<Entity, bevy::ecs::query::With<CupertinoNavBarBackButton>>();
    let back = query.iter(app.world()).next().expect("back button");
    let glyph = first_child(&app, back);
    let text_of = |app: &App| {
        app.world()
            .entity(glyph)
            .get::<Text>()
            .expect("text")
            .0
            .clone()
    };
    app.update();
    assert_eq!(text_of(&app), CupertinoIcon::Back.glyph());

    // Runtime switch to RTL flips the glyph in place.
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = CupertinoTextDirection::Rtl;
    app.update();
    assert_eq!(text_of(&app), CupertinoIcon::Forward.glyph());

    // And back to LTR restores it.
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = CupertinoTextDirection::Ltr;
    app.update();
    assert_eq!(text_of(&app), CupertinoIcon::Back.glyph());
}

#[test]
fn theme_scope_direction_and_icon_theme_govern_nav_back_chevron() {
    // WP-24-7/CUP-F02: the icon sync resolves direction and icon
    // theme through the nearest `CupertinoThemeScope` (Flutter's
    // `CupertinoTheme` subtree carries its implied `IconTheme` and
    // direction to descendants, `cupertino/theme.dart:69-73,122-131`):
    // under an LTR global theme, an RTL scope flips the back chevron
    // and applies its FILL axis; flipping the scope back to LTR
    // restores the glyph without touching the global theme.
    use bevy::text::{FontVariationTag, FontVariations, TextFont};

    let mut app = test_app();
    let theme = CupertinoThemeData::default();
    let scope_parent = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((
                CupertinoThemeScope::new(
                    CupertinoThemeData::default()
                        .with_direction(CupertinoTextDirection::Rtl)
                        .with_icon_theme(CupertinoIconThemeData::default().with_fill(1.0)),
                ),
                Node::default(),
            ))
            .id()
    };
    {
        let mut commands = app.world_mut().commands();
        let _ = CupertinoNavigationBar::new("Title").spawn(&mut commands, scope_parent, &theme);
    }
    app.world_mut().flush();
    let mut query = app
        .world_mut()
        .query_filtered::<Entity, bevy::ecs::query::With<CupertinoNavBarBackButton>>();
    let back = query.iter(app.world()).next().expect("back button");
    let glyph = first_child(&app, back);
    let text_of = |app: &App| {
        app.world()
            .entity(glyph)
            .get::<Text>()
            .expect("text")
            .0
            .clone()
    };
    app.update();
    assert_eq!(
        text_of(&app),
        CupertinoIcon::Forward.glyph(),
        "scope RTL flips under an LTR global theme"
    );
    assert_eq!(
        app.world()
            .entity(glyph)
            .get::<TextFont>()
            .expect("glyph font")
            .font_variations
            .clone(),
        FontVariations::builder()
            .set(FontVariationTag::new(b"FILL"), 1.0)
            .build(),
        "scope icon_theme axes reach the glyph"
    );

    if let Some(mut scope) = app.world_mut().get_mut::<CupertinoThemeScope>(scope_parent) {
        scope.0.direction = CupertinoTextDirection::Ltr;
    }
    app.update();
    assert_eq!(
        text_of(&app),
        CupertinoIcon::Back.glyph(),
        "scope LTR restores the glyph under the unchanged global theme"
    );
}

#[test]
fn rtl_date_picker_and_text_field_rows_reverse() {
    let mut app = test_app();
    let theme = rtl_theme();
    let initial = CupertinoDateTime::new(2024, 6, 15, 12, 30, 0);
    let (date_picker, field) = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let date_picker = CupertinoDatePicker::new(CupertinoDatePickerMode::DateAndTime, initial)
            .spawn(&mut commands, parent, &theme);
        let field =
            CupertinoTextField::new()
                .placeholder("Name")
                .spawn(&mut commands, parent, &theme);
        (date_picker, field)
    };
    app.world_mut().flush();

    // DatePicker root row + column order mirror in RTL.
    assert_eq!(flex_of(&app, date_picker), FlexDirection::RowReverse);
    let columns = app
        .world()
        .get::<bevy_ui_cupertino::CupertinoDatePickerState>(date_picker)
        .expect("date state")
        .columns();
    assert!(columns.contains(&CupertinoDateColumn::Date));

    // TextField surface (root child 0) mirrors; value justification
    // already resolved against the same direction at spawn.
    let surface = first_child(&app, field);
    assert_eq!(flex_of(&app, surface), FlexDirection::RowReverse);
}

#[test]
fn ltr_spawns_keep_row_direction() {
    // LTR defaults stay byte-identical: plain Row everywhere.
    let mut app = test_app();
    let theme = CupertinoThemeData::default();
    let initial = CupertinoDateTime::new(2024, 6, 15, 12, 30, 0);
    let (date_picker, tab_bar, field) = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let date_picker = CupertinoDatePicker::new(CupertinoDatePickerMode::DateAndTime, initial)
            .spawn(&mut commands, parent, &theme);
        let tab_bar = CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "One"),
            CupertinoTabItem::new(CupertinoIcon::Home, "Two"),
        ])
        .spawn(&mut commands, parent, &theme);
        let field =
            CupertinoTextField::new()
                .placeholder("Name")
                .spawn(&mut commands, parent, &theme);
        (date_picker, tab_bar, field)
    };
    app.world_mut().flush();
    assert_eq!(flex_of(&app, date_picker), FlexDirection::Row);
    assert_eq!(flex_of(&app, tab_bar), FlexDirection::Row);
    assert_eq!(flex_of(&app, first_child(&app, field)), FlexDirection::Row);
}

fn font_size_of(app: &App, entity: Entity) -> f32 {
    match app
        .world()
        .entity(entity)
        .get::<bevy::text::TextFont>()
        .expect("font")
        .font_size
    {
        bevy::text::FontSize::Px(size) => size,
        other => panic!("expected px font size, got {other:?}"),
    }
}

fn set_theme_scale(app: &mut App, scale: f32) {
    let theme = CupertinoThemeData::default().with_text_scale(scale);
    app.insert_resource(theme);
    app.update();
}

#[test]
fn live_text_scaling_rescales_picker_segmented_and_button_fonts() {
    // WP-16 acceptance: text_scale 1.0 -> 1.5 -> 1.0 rescales fonts
    // in both directions without respawn, derived from the bound
    // base styles (21 picker / 17 segmented / 17 button action; the
    // classic segmented label follows the ambient text style since
    // WP-10, re-audit C-28).
    let mut app = test_app();
    let theme = CupertinoThemeData::default();
    let (date_slot, segment, button_label) = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let picker = CupertinoDatePicker::new(
            CupertinoDatePickerMode::Date,
            CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
        )
        .spawn(&mut commands, parent, &theme);
        let segmented = CupertinoSegmentedControl::new([(1, "A"), (2, "B")], Some(1)).spawn(
            &mut commands,
            parent,
            &theme,
        );
        let button = CupertinoButton::new("OK").spawn(&mut commands, parent, &theme);
        app.world_mut().flush();
        // Date slot: first pool row of the month column.
        let mut wheel_query = app
            .world_mut()
            .query_filtered::<Entity, bevy::ecs::query::With<bevy_ui_cupertino::CupertinoWheelTarget>>();
        let month_wheel = wheel_query
            .iter(app.world())
            .find(|entity| {
                app.world()
                    .entity(*entity)
                    .get::<bevy_ui_cupertino::CupertinoWheelTarget>()
                    .is_some_and(|target| {
                        target.kind
                            == bevy_ui_cupertino::components::pickers::CupertinoWheelKind::DateColumn(
                                CupertinoDateColumn::Month,
                            )
                    })
            })
            .expect("month wheel");
        let column = app
            .world()
            .entity(month_wheel)
            .get::<bevy_ui_cupertino::CupertinoWheelLayout>()
            .expect("month layout")
            .column;
        let slot = first_child(&app, column);
        // The classic label font lives on the segment's centred label child.
        let segment = first_child(&app, first_child(&app, segmented));
        let label = first_child(&app, button);
        let _ = picker;
        (slot, segment, label)
    };
    app.update();
    assert_eq!(font_size_of(&app, date_slot), 21.0);
    assert_eq!(font_size_of(&app, segment), 17.0);
    assert_eq!(font_size_of(&app, button_label), 17.0);

    set_theme_scale(&mut app, 1.5);
    // Date-picker rows are wrapped in `MediaQuery.withNoTextScaling`
    // in Flutter (`date_picker.dart:1761` date mode): they stay at
    // the authored 21 pt while segmented/button rows scale live
    // (re-audit C-05, WP-4).
    assert_eq!(font_size_of(&app, date_slot), 21.0);
    assert_eq!(font_size_of(&app, segment), 25.5);
    assert_eq!(font_size_of(&app, button_label), 25.5);

    set_theme_scale(&mut app, 1.0);
    assert_eq!(font_size_of(&app, date_slot), 21.0);
    assert_eq!(font_size_of(&app, segment), 17.0);
    assert_eq!(font_size_of(&app, button_label), 17.0);

    // Idle frames write nothing back (values stay byte-stable).
    app.update();
    assert_eq!(font_size_of(&app, date_slot), 21.0);
}

#[test]
fn nav_title_font_clamps_at_1235_percent() {
    // WP-16 + C44: nav content scales within 1.0..=1.235, at spawn
    // and live; a 2.0/3.0 theme scale still yields 17 * 1.235.
    let mut app = test_app();
    let theme = CupertinoThemeData::default().with_text_scale(2.0);
    app.insert_resource(theme.clone());
    let bar = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        CupertinoNavigationBar::new("Title").spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    app.update();
    let mut query = app
        .world_mut()
        .query_filtered::<Entity, bevy::ecs::query::With<CupertinoNavBarTitle>>();
    let title = query.iter(app.world()).next().expect("nav title");
    let _ = bar;
    let clamped = 17.0f32.mul_add(1.235, 0.0);
    assert!((font_size_of(&app, title) - clamped).abs() < 1e-4);

    set_theme_scale(&mut app, 3.0);
    assert!((font_size_of(&app, title) - clamped).abs() < 1e-4);
    set_theme_scale(&mut app, 0.5);
    assert_eq!(font_size_of(&app, title), 17.0, "clamp floor is 1.0");
}

#[test]
fn custom_localizations_drive_clear_search_tab_and_toolbar_labels() {
    // WP-13 acceptance: a custom resource changes the clear-button
    // a11y label, the search placeholder (visible + announced), the
    // tab semantics hint, and toolbar words — all through the widgets'
    // sync systems reading `Option<Res<CupertinoLocalizations>>`.
    let mut app = test_app();
    app.insert_resource(
        CupertinoLocalizations::default()
            .with_clear_button_label("Effacer")
            .with_search_placeholder("Rechercher")
            .with_tab_semantics_format("Onglet {index} sur {count}")
            .with_toolbar_cut_label("Couper"),
    );
    let theme = CupertinoThemeData::default();
    let (search, tab_bar) = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let search = CupertinoSearchTextField::new().spawn(&mut commands, parent, &theme);
        let tab_bar = CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "One"),
            CupertinoTabItem::new(CupertinoIcon::Home, "Two"),
        ])
        .spawn(&mut commands, parent, &theme);
        let anchor = bevy::math::Rect {
            min: bevy::math::Vec2::ZERO,
            max: bevy::math::Vec2::new(10.0, 10.0),
        };
        CupertinoTextSelectionToolbar::new(anchor).spawn(&mut commands, parent, &theme);
        (search, tab_bar)
    };
    app.update();
    app.update();

    // Clear button announces the localized label.
    let mut clear_query = app
        .world_mut()
        .query_filtered::<Entity, bevy::ecs::query::With<CupertinoTextFieldClearButton>>();
    let clear = clear_query
        .iter(app.world())
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<CupertinoTextFieldClearButton>()
                .is_some_and(|marker| marker.owner == search)
        })
        .expect("search clear button");
    let clear_label = app
        .world()
        .entity(clear)
        .get::<bevy_a11y::AccessibilityNode>()
        .and_then(|node| node.label().map(str::to_owned));
    assert_eq!(clear_label.as_deref(), Some("Effacer"));

    // Search placeholder text + announced label follow the resource.
    let mut placeholder_query = app
        .world_mut()
        .query::<(&CupertinoTextFieldPlaceholderText, &Text)>();
    let placeholder = placeholder_query
        .iter(app.world())
        .find(|(marker, _)| marker.owner == search)
        .map(|(_, text)| text.0.clone())
        .expect("search placeholder");
    assert_eq!(placeholder, "Rechercher");
    let announced = app
        .world()
        .entity(search)
        .get::<bevy_a11y::AccessibilityNode>()
        .and_then(|node| node.label().map(str::to_owned));
    assert_eq!(announced.as_deref(), Some("Rechercher"));

    // Tab semantics hints use the localized format (Flutter
    // `bottom_tab_bar.dart:223`, `tabSemanticsLabel`).
    let mut hints: Vec<String> = Vec::new();
    let mut tab_query = app.world_mut().query::<(
        &bevy_ui_cupertino::components::navigation::CupertinoTabItemMarker,
        &bevy_a11y::AccessibilityNode,
    )>();
    for (marker, node) in tab_query.iter(app.world()) {
        if marker.bar == tab_bar {
            hints.push(node.description().unwrap_or_default().to_owned());
        }
    }
    hints.sort();
    assert_eq!(hints, ["Onglet 1 sur 2", "Onglet 2 sur 2"]);

    // Toolbar words repaint from the resource in the step system.
    let mut texts: Vec<String> = Vec::new();
    let mut all_text = app.world_mut().query::<&Text>();
    for text in all_text.iter(app.world()) {
        texts.push(text.0.clone());
    }
    assert!(
        texts.iter().any(|text| text == "Couper"),
        "toolbar cut label localized: {texts:?}"
    );
}

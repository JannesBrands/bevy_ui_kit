//! WP-29-1 (CUP-F09 rest) acceptance tests: the remaining localization
//! consumers resolve through the nearest `CupertinoLocalizationScope`
//! over the global resource — tab-bar hints, search placeholder/clear
//! label, selection-toolbar words, expansion hints, and live
//! date-picker semantics — and revert when the scope is removed.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::{Rect, Vec2};
use bevy::ui::Node;
use bevy_a11y::AccessibilityNode;

use bevy_ui_cupertino::components::containment::{
    CupertinoExpansionTile, CupertinoExpansionTileParts,
};
use bevy_ui_cupertino::components::navigation::{
    CupertinoTabBar, CupertinoTabItem, CupertinoTabItemMarker,
};
use bevy_ui_cupertino::components::pickers::{
    CupertinoDateColumn, CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDateTime,
    CupertinoWheelKind, CupertinoWheelTarget,
};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoSearchTextField, CupertinoTextFieldClearButton, CupertinoTextFieldPlaceholderText,
    CupertinoTextSelectionActionKind, CupertinoTextSelectionToolbar,
};
use bevy_ui_cupertino::foundation::SemanticsProperties;
use bevy_ui_cupertino::foundations::CupertinoLocalizations;
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;
use bevy_ui_cupertino::foundations::localization_scope::CupertinoLocalizationScope;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;
use common::{
    containment_test_app, descendants_with, navigation_test_app, pickers_test_app, single,
    text_content, text_inputs_test_app, texts_under,
};

/// Spawns a widget under a fresh root carrying `localizations` as its
/// `CupertinoLocalizationScope`, returning `(scope_root, widget)`.
fn spawn_with_scope<T>(
    app: &mut App,
    localizations: CupertinoLocalizations,
    spawn: impl FnOnce(&mut Commands, Entity, &CupertinoThemeData) -> T,
) -> (Entity, T) {
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn((
            Node::default(),
            CupertinoLocalizationScope::new(localizations),
        ))
        .id();
    let child = spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    (parent, child)
}

/// Replaces the scope payload on `scope_root` (marking it changed).
fn set_scope(app: &mut App, scope_root: Entity, localizations: CupertinoLocalizations) {
    app.world_mut()
        .get_mut::<CupertinoLocalizationScope>(scope_root)
        .expect("scope root")
        .0 = localizations;
}

/// Removes the scope payload from `scope_root`.
fn remove_scope(app: &mut App, scope_root: Entity) {
    app.world_mut()
        .entity_mut(scope_root)
        .remove::<CupertinoLocalizationScope>();
}

fn tab_item(app: &mut App, index: usize) -> Entity {
    let mut query = app.world_mut().query::<(Entity, &CupertinoTabItemMarker)>();
    query
        .iter(app.world())
        .find_map(|(entity, marker)| (marker.index == index).then_some(entity))
        .expect("tab item")
}

#[test]
fn tab_bar_hints_follow_localization_scope_and_revert() {
    let mut app = navigation_test_app();
    let (scope, _bar) = spawn_with_scope(
        &mut app,
        CupertinoLocalizations::default().with_tab_semantics_format("Seite {index} / {count}"),
        |commands, parent, theme| {
            CupertinoTabBar::new([
                CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
                CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
            ])
            .spawn(commands, parent, theme)
        },
    );
    app.update();
    let item = tab_item(&mut app, 0);
    let description = |app: &App| {
        app.world()
            .get::<SemanticsProperties>(item)
            .and_then(|properties| properties.description.clone())
    };
    assert_eq!(description(&app).as_deref(), Some("Seite 1 / 2"));

    set_scope(
        &mut app,
        scope,
        CupertinoLocalizations::default().with_tab_semantics_format("Tab {index} von {count}"),
    );
    app.update();
    assert_eq!(description(&app).as_deref(), Some("Tab 1 von 2"));

    remove_scope(&mut app, scope);
    app.update();
    assert_eq!(description(&app).as_deref(), Some("Tab 1 of 2"));
}

#[test]
fn search_field_placeholder_clear_label_and_semantics_follow_scope() {
    let mut app = text_inputs_test_app();
    let (scope, search) = spawn_with_scope(
        &mut app,
        CupertinoLocalizations::default()
            .with_search_placeholder("Suchen")
            .with_clear_button_label("Leeren"),
        |commands, parent, theme| CupertinoSearchTextField::new().spawn(commands, parent, theme),
    );
    app.update();
    let placeholder = single::<CupertinoTextFieldPlaceholderText>(&mut app);
    let clear = single::<CupertinoTextFieldClearButton>(&mut app);
    let clear_label = |app: &App| {
        app.world()
            .get::<SemanticsProperties>(clear)
            .and_then(|properties| properties.label.clone())
    };
    let root_label = |app: &App| {
        app.world()
            .get::<SemanticsProperties>(search)
            .and_then(|properties| properties.label.clone())
    };
    assert_eq!(text_content(&app, placeholder).as_deref(), Some("Suchen"));
    assert_eq!(clear_label(&app).as_deref(), Some("Leeren"));
    assert_eq!(root_label(&app).as_deref(), Some("Suchen"));

    set_scope(
        &mut app,
        scope,
        CupertinoLocalizations::default()
            .with_search_placeholder("Finden")
            .with_clear_button_label("Klar"),
    );
    app.update();
    assert_eq!(text_content(&app, placeholder).as_deref(), Some("Finden"));
    assert_eq!(clear_label(&app).as_deref(), Some("Klar"));
    assert_eq!(root_label(&app).as_deref(), Some("Finden"));

    remove_scope(&mut app, scope);
    app.update();
    assert_eq!(text_content(&app, placeholder).as_deref(), Some("Search"));
    assert_eq!(clear_label(&app).as_deref(), Some("Clear"));
    assert_eq!(root_label(&app).as_deref(), Some("Search"));
}

#[test]
fn selection_toolbar_labels_follow_localization_scope_and_revert() {
    let mut app = text_inputs_test_app();
    let anchor = Rect::from_corners(Vec2::new(10.0, 20.0), Vec2::new(40.0, 50.0));
    let (scope, toolbar) = spawn_with_scope(
        &mut app,
        CupertinoLocalizations::default().with_toolbar_copy_label("Kopieren"),
        |commands, parent, theme| {
            CupertinoTextSelectionToolbar::new(anchor)
                .actions([CupertinoTextSelectionActionKind::Copy])
                .spawn(commands, parent, theme)
        },
    );
    app.update();
    assert_eq!(texts_under(&app, toolbar), vec!["Kopieren".to_owned()]);

    set_scope(
        &mut app,
        scope,
        CupertinoLocalizations::default().with_toolbar_copy_label("Kopieren2"),
    );
    app.update();
    assert_eq!(texts_under(&app, toolbar), vec!["Kopieren2".to_owned()]);

    remove_scope(&mut app, scope);
    app.update();
    assert_eq!(texts_under(&app, toolbar), vec!["Copy".to_owned()]);
}

#[test]
fn expansion_hint_follows_localization_scope_and_revert() {
    let mut app = containment_test_app();
    let (scope, tile) = spawn_with_scope(
        &mut app,
        CupertinoLocalizations::default().with_expansion_tile_hints(
            "tap-to-collapse",
            "tap-to-expand",
            "C",
            "D",
            "StateE",
            "StateF",
        ),
        |commands, parent, theme| {
            CupertinoExpansionTile::new("Closed")
                .child("Row")
                .spawn(commands, parent, theme)
        },
    );
    app.update();
    let header = app
        .world()
        .get::<CupertinoExpansionTileParts>(tile)
        .expect("tile parts")
        .header;
    let hint = |app: &App| {
        app.world()
            .get::<SemanticsProperties>(header)
            .and_then(|properties| properties.hint.clone())
    };
    assert_eq!(hint(&app).as_deref(), Some("StateE\n tap-to-expand"));

    set_scope(
        &mut app,
        scope,
        CupertinoLocalizations::default().with_expansion_tile_hints(
            "collapse-scoped",
            "expand-scoped",
            "C2",
            "D2",
            "StateG",
            "StateH",
        ),
    );
    app.update();
    assert_eq!(hint(&app).as_deref(), Some("StateG\n expand-scoped"));

    remove_scope(&mut app, scope);
    app.update();
    assert_eq!(
        hint(&app).as_deref(),
        Some("Collapsed\n double tap to expand")
    );
}

fn wheel_with_kind(app: &App, picker: Entity, kind: CupertinoWheelKind) -> Entity {
    descendants_with::<CupertinoWheelTarget>(app, picker)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoWheelTarget>(*entity)
                .is_some_and(|target| target.owner == picker && target.kind == kind)
        })
        .expect("picker wheel")
}

fn wheel_value(app: &App, wheel: Entity) -> Option<String> {
    app.world()
        .get::<AccessibilityNode>(wheel)
        .and_then(|node| node.value().map(str::to_owned))
}

#[test]
fn date_picker_semantics_follow_localization_scope_and_revert() {
    let mut app = pickers_test_app();
    let (scope, picker) = spawn_with_scope(
        &mut app,
        CupertinoLocalizations::default()
            .with_date_picker_hour_semantics_format("{hour} Uhr")
            .with_day_period_labels("vorm.", "nachm."),
        |commands, parent, theme| {
            CupertinoDatePicker::new(
                CupertinoDatePickerMode::Time,
                CupertinoDateTime::new(2024, 6, 15, 15, 5, 0),
            )
            .spawn(commands, parent, theme)
        },
    );
    app.update();
    app.update();
    let hour_wheel = wheel_with_kind(
        &app,
        picker,
        CupertinoWheelKind::DateColumn(CupertinoDateColumn::Hour),
    );
    let period_wheel = wheel_with_kind(
        &app,
        picker,
        CupertinoWheelKind::DateColumn(CupertinoDateColumn::DayPeriod),
    );
    assert_eq!(wheel_value(&app, hour_wheel).as_deref(), Some("3 Uhr"));
    assert_eq!(wheel_value(&app, period_wheel).as_deref(), Some("nachm."));

    set_scope(
        &mut app,
        scope,
        CupertinoLocalizations::default()
            .with_date_picker_hour_semantics_format("{hour} heures")
            .with_day_period_labels("AM2", "PM2"),
    );
    app.update();
    app.update();
    assert_eq!(wheel_value(&app, hour_wheel).as_deref(), Some("3 heures"));
    assert_eq!(wheel_value(&app, period_wheel).as_deref(), Some("PM2"));

    remove_scope(&mut app, scope);
    app.update();
    app.update();
    assert_eq!(wheel_value(&app, hour_wheel).as_deref(), Some("3 o'clock"));
    assert_eq!(wheel_value(&app, period_wheel).as_deref(), Some("PM"));
}

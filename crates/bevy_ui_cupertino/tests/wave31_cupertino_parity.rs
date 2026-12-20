//! Wave-31 Cupertino parity tests (dedicated file): CUP-03 measured
//! picker column widths, CUP-04 list-tile sizing/padding overrides,
//! CUP-05 tab-bar re-tap events, and CUPF-01 catalog icon specs.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKey};
use bevy::input_focus::FocusedInput;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::widget::Text;
use bevy::ui::{Node, UiRect, Val};
use bevy_ui_foundation::date::Locale;

use bevy_ui_cupertino::components::containment::{
    CupertinoListTile, CupertinoListTileLeading, CupertinoListTileRoot,
};
use bevy_ui_cupertino::components::navigation::{
    CupertinoTabBar, CupertinoTabChanged, CupertinoTabItem, CupertinoTabItemIcon,
    CupertinoTabItemMarker, CupertinoTabTapped,
};
use bevy_ui_cupertino::components::pickers::{
    CupertinoDateColumn, CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDatePickerState,
    CupertinoDateTime, CupertinoTimerColumn, CupertinoTimerPicker, CupertinoTimerPickerMode,
    CupertinoTimerPickerState, DATE_COLUMN_MONTH_WIDTH_DP, DATE_PICKER_COLUMN_PAD_DP,
    distribute_picker_column_widths, estimate_picker_text_width, widest_picker_text_width,
};
use bevy_ui_cupertino::foundations::icons::{CupertinoIcon, CupertinoIconGlyph, CupertinoIconSpec};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;
use common::{
    bevy_driven_app, children_of, containment_test_app, descendants, descendants_with,
    find_descendant_with, navigation_test_app, pickers_test_app, spawn_widget,
};

// ── CUP-03: measurement helpers ───────────────────────────────────────────

#[test]
fn picker_text_estimate_scales_and_rejects_invalid_sizes() {
    let at21 = estimate_picker_text_width("September", 21.0);
    let at42 = estimate_picker_text_width("September", 42.0);
    assert!(at21 > 0.0);
    assert!(
        (at42 - at21 - at21).abs() < 0.01,
        "large text doubles width"
    );
    assert_eq!(estimate_picker_text_width("September", 0.0), 0.0);
    assert_eq!(estimate_picker_text_width("September", -3.0), 0.0);
    assert_eq!(estimate_picker_text_width("September", f32::NAN), 0.0);
}

#[test]
fn widest_picker_text_width_prefers_longer_localized_labels() {
    let english = vec!["AM".to_owned(), "PM".to_owned()];
    let german = vec!["vormittags".to_owned(), "nachmittags".to_owned()];
    assert!(widest_picker_text_width(&german, 21.0) > widest_picker_text_width(&english, 21.0));
    assert_eq!(widest_picker_text_width(&[], 21.0), 0.0);
}

#[test]
fn distribute_splits_remaining_width_to_first_and_last_columns() {
    // Padded: [124, 74, 124] (sum 322); 400 available leaves 78,
    // split 39/39 between the ends (Flutter `_DatePickerLayoutDelegate`).
    let widths = distribute_picker_column_widths(&[100.0, 50.0, 100.0], 400.0, 12.0);
    assert_eq!(widths, vec![163.0, 74.0, 163.0]);
    // Exactly-fitting width distributes nothing.
    let snug = distribute_picker_column_widths(&[100.0, 50.0, 100.0], 322.0, 12.0);
    assert_eq!(snug, vec![124.0, 74.0, 124.0]);
    // Invalid available width returns the padded widths.
    let fallback = distribute_picker_column_widths(&[100.0, 50.0], 0.0, 12.0);
    assert_eq!(fallback, vec![124.0, 74.0]);
    // A starved width never yields a negative column.
    let starved = distribute_picker_column_widths(&[100.0, 50.0, 100.0], 10.0, 12.0);
    assert!(starved.iter().all(|width| *width >= 0.0));
}

#[test]
fn date_state_measures_localized_labels_and_text_scale() {
    let initial = CupertinoDateTime::new(2024, 6, 15, 13, 30, 0);
    let english = CupertinoDatePickerState::new(CupertinoDatePickerMode::Date, initial);
    let month_en = english.measured_column_content_width(CupertinoDateColumn::Month, 21.0);
    assert!(month_en > 0.0);
    // Doubling the font size (a large text scale at the style level)
    // doubles the measured content width.
    let month_big = english.measured_column_content_width(CupertinoDateColumn::Month, 42.0);
    assert!((month_big - month_en - month_en).abs() < 0.01);
    // Russian wide month names measure wider than English at the
    // same font size (Cyrillic advances).
    let russian = english.clone().with_locale(Locale::parse("ru-RU").unwrap());
    let month_ru = russian.measured_column_content_width(CupertinoDateColumn::Month, 21.0);
    assert!(
        month_ru > month_en,
        "ru month {month_ru} should exceed en month {month_en}"
    );
    // Long localized day-period labels widen the AM/PM column.
    let short_pm = english.measured_column_content_width(CupertinoDateColumn::DayPeriod, 21.0);
    let long_pm = english
        .clone()
        .with_day_period_labels("vormittags", "nachmittags")
        .measured_column_content_width(CupertinoDateColumn::DayPeriod, 21.0);
    assert!(long_pm > short_pm);
    // Invalid font size falls back to the fixed constant minus padding.
    let fallback = english.measured_column_content_width(CupertinoDateColumn::Month, 0.0);
    assert_eq!(
        fallback,
        DATE_COLUMN_MONTH_WIDTH_DP - DATE_PICKER_COLUMN_PAD_DP - DATE_PICKER_COLUMN_PAD_DP
    );
}

#[test]
fn timer_state_measures_unit_words() {
    let state = CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Hms, 3_661);
    let minute = state.measured_column_content_width(CupertinoTimerColumn::Minute, 22.3125);
    let long_units =
        state
            .clone()
            .with_timer_unit_labels("Stunde", "Stunden", "Minutenlang", "Sekundenlang");
    let minute_long =
        long_units.measured_column_content_width(CupertinoTimerColumn::Minute, 22.3125);
    assert!(minute_long > minute);
    let fallback = state.measured_column_content_width(CupertinoTimerColumn::Minute, 0.0);
    assert!(fallback > 0.0);
}

/// Percent widths of the wheel columns directly under `parent`, in order.
fn column_percents(app: &App, parent: Entity) -> Vec<f32> {
    children_of(app, parent)
        .iter()
        .filter_map(|child| match app.world().get::<Node>(*child) {
            Some(Node {
                width: Val::Percent(percent),
                ..
            }) => Some(*percent),
            _ => None,
        })
        .collect()
}

#[test]
fn date_picker_spawn_distributes_measured_widths_to_end_columns() {
    let mut app = pickers_test_app();
    let picker = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoDatePicker::new(
            CupertinoDatePickerMode::Date,
            CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
        )
        .width(400.0)
        .spawn(commands, parent, theme)
    });
    app.update();
    let shares = column_percents(&app, picker);
    assert_eq!(shares.len(), 3, "month/day/year wheels: {shares:?}");
    let total: f32 = shares.iter().sum();
    assert!((total - 100.0).abs() < 0.01, "shares sum to 100: {total}");
    // The middle (day) column keeps only its padded measured width;
    // the ends absorb the remaining explicit width.
    assert!(
        shares[0] > shares[1],
        "month share {} > day {}",
        shares[0],
        shares[1]
    );
    assert!(
        shares[2] > shares[1],
        "year share {} > day {}",
        shares[2],
        shares[1]
    );
}

#[test]
fn timer_picker_spawn_shares_follow_measured_unit_widths() {
    let mut app = pickers_test_app();
    let picker = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3_661)
            .width(342.0)
            .spawn(commands, parent, theme)
    });
    app.update();
    let content = children_of(&app, picker)[0];
    let shares = column_percents(&app, content);
    assert_eq!(shares.len(), 3, "hour/minute/second wheels: {shares:?}");
    let total: f32 = shares.iter().sum();
    assert!((total - 100.0).abs() < 0.01, "shares sum to 100: {total}");
    // "hours" is the widest unit word, so the hour column (also an
    // end column absorbing spare width) is the widest.
    assert!(
        shares[0] > shares[1],
        "hour {} > minute {}",
        shares[0],
        shares[1]
    );
}

// ── CUP-04: list-tile sizing overrides ────────────────────────────────────

#[test]
fn list_tile_sizing_overrides_resolve_and_keep_defaults() {
    let base = CupertinoListTile::new("Title");
    assert_eq!(base.resolved_leading_size(), 28.0);
    assert_eq!(base.resolved_leading_to_title(), 16.0);
    let notched = CupertinoListTile::notched("Title");
    assert_eq!(notched.resolved_leading_size(), 30.0);
    assert_eq!(notched.resolved_leading_to_title(), 12.0);

    let custom = CupertinoListTile::new("Title")
        .leading_size(40.0)
        .leading_to_title(8.0)
        .padding(UiRect::axes(Val::Px(3.0), Val::Px(4.0)));
    assert_eq!(custom.resolved_leading_size(), 40.0);
    assert_eq!(custom.resolved_leading_to_title(), 8.0);
    assert_eq!(
        custom.resolved_padding(),
        UiRect::new(Val::Px(3.0), Val::Px(3.0), Val::Px(4.0), Val::Px(4.0))
    );

    // Negative/non-finite overrides are ignored.
    let invalid = CupertinoListTile::new("Title")
        .leading_size(-5.0)
        .leading_to_title(f32::INFINITY);
    assert_eq!(invalid.resolved_leading_size(), 28.0);
    assert_eq!(invalid.resolved_leading_to_title(), 16.0);
}

#[test]
fn list_tile_spawn_uses_sizing_overrides() {
    let mut app = containment_test_app();
    let tile = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Title")
            .leading("L")
            .leading_size(40.0)
            .leading_to_title(8.0)
            .padding(UiRect::axes(Val::Px(3.0), Val::Px(4.0)))
            .spawn(commands, parent, theme)
    });
    app.update();

    let root = *app.world().get::<CupertinoListTileRoot>(tile).unwrap();
    assert_eq!(root.leading_size, 40.0);
    assert_eq!(root.leading_to_title, 8.0);
    assert_eq!(root.padding.left, Val::Px(3.0));
    assert_eq!(root.padding.top, Val::Px(4.0));

    let node = app.world().get::<Node>(tile).unwrap();
    assert_eq!(node.padding.left, Val::Px(3.0));
    assert_eq!(node.padding.right, Val::Px(3.0));
    assert_eq!(node.padding.top, Val::Px(4.0));
    assert_eq!(node.padding.bottom, Val::Px(4.0));

    let leading = find_descendant_with::<CupertinoListTileLeading>(&app, tile).unwrap();
    let leading_node = app.world().get::<Node>(leading).unwrap();
    assert_eq!(leading_node.width, Val::Px(40.0));
    assert_eq!(leading_node.height, Val::Px(40.0));

    // The leading-to-title spacer carries the overridden gap.
    let spacer_widths: Vec<f32> = descendants(&app, tile)
        .iter()
        .filter_map(|entity| app.world().get::<Node>(*entity))
        .filter_map(|node| match node.width {
            Val::Px(width) => Some(width),
            _ => None,
        })
        .collect();
    assert!(
        spacer_widths.contains(&8.0),
        "gap spacer in {spacer_widths:?}"
    );
}

#[test]
fn list_tile_trailing_catalog_icon_paints_named_glyph() {
    let mut app = containment_test_app();
    let tile = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoListTile::new("Title")
            .trailing_icon_name("umbrella_fill")
            .spawn(commands, parent, theme)
    });
    app.update();
    let texts: Vec<String> = descendants(&app, tile)
        .iter()
        .filter_map(|entity| app.world().get::<Text>(*entity))
        .map(|text| text.0.clone())
        .collect();
    assert!(
        texts.iter().any(|text| text == "\u{f889}"),
        "umbrella_fill glyph painted: {texts:?}"
    );
}

// ── CUP-05: tab-bar re-tap events ─────────────────────────────────────────

#[derive(Resource, Default)]
struct TabRec {
    tapped: Vec<(Entity, usize)>,
    changed: Vec<(Entity, usize)>,
}

fn track_tabs(app: &mut App) -> Arc<Mutex<TabRec>> {
    let rec = Arc::new(Mutex::new(TabRec::default()));
    let tapped_sink = Arc::clone(&rec);
    app.add_observer(move |event: On<CupertinoTabTapped>| {
        tapped_sink
            .lock()
            .unwrap()
            .tapped
            .push((event.entity, event.index));
    });
    let changed_sink = Arc::clone(&rec);
    app.add_observer(move |event: On<CupertinoTabChanged>| {
        changed_sink
            .lock()
            .unwrap()
            .changed
            .push((event.entity, event.index));
    });
    rec
}

fn click_tab(app: &mut App, item: Entity) {
    app.world_mut().trigger(PointerClick {
        entity: item,
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position: Vec2::ZERO,
            },
        ),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: Duration::from_millis(10),
        count: 1,
    });
    app.world_mut().flush();
    app.update();
}

fn tab_item(app: &mut App, index: usize) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &CupertinoTabItemMarker)>();
    query
        .iter(world)
        .find_map(|(entity, marker)| (marker.index == index).then_some(entity))
        .expect("tab item")
}

#[test]
fn tab_retap_emits_tapped_without_change() {
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(bevy_ui_cupertino::CupertinoFoundationsPlugin);
        app.add_plugins(bevy_ui_cupertino::CupertinoNavigationPlugin);
    });
    let rec = track_tabs(&mut app);
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();

    let second = tab_item(&mut app, 1);
    click_tab(&mut app, second);
    {
        let rec = rec.lock().unwrap();
        assert_eq!(rec.tapped, vec![(bar, 1)]);
        assert_eq!(rec.changed, vec![(bar, 1)]);
    }
    // Re-tapping the selected tab: tapped fires again, changed does not.
    click_tab(&mut app, second);
    {
        let rec = rec.lock().unwrap();
        assert_eq!(rec.tapped, vec![(bar, 1), (bar, 1)]);
        assert_eq!(rec.changed, vec![(bar, 1)]);
    }
    // Keyboard re-activation of the focused selected tab also taps.
    app.world_mut().trigger(FocusedInput::new(
        second,
        KeyboardInput {
            key_code: KeyCode::Enter,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        },
        Entity::PLACEHOLDER,
    ));
    app.world_mut().flush();
    app.update();
    {
        let rec = rec.lock().unwrap();
        assert_eq!(rec.tapped.len(), 3);
        assert_eq!(rec.changed.len(), 1);
    }
    // Switching back taps and changes.
    let first = tab_item(&mut app, 0);
    click_tab(&mut app, first);
    let rec = rec.lock().unwrap();
    assert_eq!(rec.tapped.len(), 4);
    assert_eq!(rec.changed, vec![(bar, 1), (bar, 0)]);
}

#[test]
fn disabled_tab_bar_emits_no_tapped() {
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(bevy_ui_cupertino::CupertinoFoundationsPlugin);
        app.add_plugins(bevy_ui_cupertino::CupertinoNavigationPlugin);
    });
    let rec = track_tabs(&mut app);
    let _bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ])
        .disabled()
        .spawn(commands, parent, theme)
    });
    app.update();
    let second = tab_item(&mut app, 1);
    click_tab(&mut app, second);
    let (tapped, changed_len) = {
        let rec = rec.lock().unwrap();
        (rec.tapped.clone(), rec.changed.len())
    };
    assert!(tapped.is_empty(), "disabled bar taps: {tapped:?}");
    assert_eq!(changed_len, 0);
}

// ── CUPF-01: catalog icon specs ───────────────────────────────────────────

#[test]
fn icon_spec_resolves_names_outside_typed_subset() {
    // Catalog-only name (outside the 81-variant enum).
    let umbrella = CupertinoIconSpec::from_name("umbrella_fill").unwrap();
    assert_eq!(umbrella, CupertinoIconSpec::Named("umbrella_fill"));
    assert_eq!(umbrella.glyph(), Some("\u{f889}"));
    assert_eq!(umbrella.typed_icon(), None);
    assert!(!umbrella.is_typed());
    assert_eq!(umbrella.name(), Some("umbrella_fill"));

    // Curated names in both vocabularies resolve to the typed variant.
    assert_eq!(
        CupertinoIconSpec::from_name("pencil"),
        Some(CupertinoIconSpec::Typed(CupertinoIcon::Edit))
    );
    assert_eq!(
        CupertinoIconSpec::from_name("edit"),
        Some(CupertinoIcon::Edit.into())
    );
    assert_eq!(
        CupertinoIconSpec::from(CupertinoIcon::Search).glyph(),
        Some(CupertinoIcon::Search.glyph())
    );

    // Unknown names fail validation but stay constructible for hosts
    // that resolve glyphs through their own registry.
    assert_eq!(CupertinoIconSpec::from_name("definitely_not_an_icon"), None);
    assert_eq!(
        CupertinoIconSpec::named("definitely_not_an_icon").glyph(),
        None
    );

    // The enum-side lookup agrees.
    assert_eq!(
        CupertinoIcon::from_catalog_name("umbrella_fill"),
        Some(CupertinoIconSpec::Named("umbrella_fill"))
    );
    assert_eq!(
        CupertinoIconSpec::from_catalog_name("umbrella_fill"),
        CupertinoIconSpec::from_name("umbrella_fill")
    );

    // Catalog index 0 is the first generated entry (`left_chevron`).
    let first = CupertinoIconSpec::from_catalog_index(0).unwrap();
    assert_eq!(first.glyph(), Some("\u{f3d2}"));
    assert_eq!(
        CupertinoIcon::glyph_for_index(CupertinoIcon::CATALOG_LEN),
        None
    );
    assert_eq!(
        CupertinoIconSpec::from_catalog_index(CupertinoIcon::CATALOG_LEN),
        None
    );
}

#[test]
fn tab_item_icon_spec_paints_catalog_glyph() {
    let mut app = navigation_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More")
                .icon_spec(CupertinoIconSpec::Named("umbrella_fill")),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();
    let icons = descendants_with::<CupertinoTabItemIcon>(&app, bar);
    assert_eq!(icons.len(), 2);
    let second_icon = *icons
        .iter()
        .find(|entity| {
            app.world()
                .get::<CupertinoTabItemIcon>(**entity)
                .is_some_and(|marker| marker.index == 1)
        })
        .expect("second tab icon");
    let marker = app
        .world()
        .get::<CupertinoTabItemIcon>(second_icon)
        .unwrap();
    assert_eq!(
        marker.icon_spec,
        Some(CupertinoIconSpec::Named("umbrella_fill"))
    );
    let text = app.world().get::<Text>(second_icon).unwrap();
    assert_eq!(text.0, "\u{f889}", "spec glyph painted over typed glyph");
    // The typed binding remains as the icon-font fallback.
    assert_eq!(
        app.world()
            .get::<CupertinoIconGlyph>(second_icon)
            .map(|g| g.0),
        Some(CupertinoIcon::Settings)
    );
}

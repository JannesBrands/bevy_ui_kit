//! Timer picker tests, split from `pickers`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy::ui::{AlignItems, JustifyContent, Node, ScrollPosition, Val};

use bevy::prelude::TextColor;
use bevy::text::{FontSize, FontWeight, LetterSpacing, TextFont};

use bevy_ui_cupertino::components::pickers::{
    CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDateTime, CupertinoPicker,
    CupertinoPickersPlugin, CupertinoTimerChanged, CupertinoTimerColumn, CupertinoTimerPicker,
    CupertinoTimerPickerMode, CupertinoTimerPickerState, CupertinoWheelFontStyle,
    CupertinoWheelItemText, CupertinoWheelKind, CupertinoWheelLayout, CupertinoWheelState,
    CupertinoWheelTarget, DEFAULT_ITEM_EXTENT, MAX_TIMER_DURATION_SECS,
};
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::{
    CupertinoTextColor, CupertinoTextStyle, CupertinoTextThemeData, CupertinoThemeData,
};

use super::common::{
    children_of, descendants, descendants_with, node, pickers_test_app, px, root, text_content,
    theme, wheel,
};
use super::{drag, settle, spawn_picker};

/// Spawns a timer picker and settles the command queue.
fn spawn_timer_picker(app: &mut App, picker: &CupertinoTimerPicker) -> Entity {
    let parent = root(app);
    let theme = theme(app);
    let entity = {
        let mut commands = app.world_mut().commands();
        picker.spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    entity
}

/// Returns the column wheel of a timer picker that renders `column`.
fn timer_column_wheel(app: &App, picker: Entity, column: CupertinoTimerColumn) -> Entity {
    // CUP-03: the wheels parent under the alignment content box,
    // not directly under the picker root.
    descendants_with::<CupertinoWheelTarget>(app, picker)
        .into_iter()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<CupertinoWheelTarget>()
                .is_some_and(|target| target.kind == CupertinoWheelKind::TimerColumn(column))
        })
        .expect("timer column wheel")
}

/// Observes `CupertinoTimerChanged` on `entity`.
fn observe_timer_changes(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<(Entity, u32)>>> {
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<CupertinoTimerChanged>| {
            sink.lock()
                .expect("timer change log")
                .push((event.entity, event.duration_secs));
        });
    log
}

// ── Timer picker ────────────────────────────────────────────────────────

#[test]
fn timer_picker_duration_math() {
    let mut timer = CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Hms, 3_661);
    assert_eq!((timer.hour(), timer.minute(), timer.second()), (1, 1, 1));
    assert_eq!(timer.duration_secs(), 3_661);

    // Minute and hour wheels rebuild the reported duration.
    assert_eq!(
        timer.set_column_index(CupertinoTimerColumn::Minute, 2),
        Some(3_721)
    );
    assert_eq!(
        timer.set_column_index(CupertinoTimerColumn::Hour, 2),
        Some(7_321)
    );
    assert_eq!(timer.duration_secs(), 7_321);

    // Durations above 23:59:59 are clamped.
    let clamped = CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Hms, 200_000);
    assert_eq!(clamped.duration_secs(), MAX_TIMER_DURATION_SECS);
    assert_eq!(clamped.hour(), 23);
    assert_eq!(clamped.minute(), 59);
    assert_eq!(clamped.second(), 59);

    // Modes report only their own fields.
    assert_eq!(
        CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Hm, 3_661).duration_secs(),
        3_660
    );
    assert_eq!(
        CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Ms, 3_661).duration_secs(),
        61
    );

    // Granularity changes the row count and the value of a row.
    let mut granular =
        CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Hms, 0).with_minute_interval(5);
    assert_eq!(granular.column_item_count(CupertinoTimerColumn::Minute), 12);
    assert_eq!(
        granular.column_labels(CupertinoTimerColumn::Minute)[3],
        "15"
    );
    assert_eq!(
        granular.set_column_index(CupertinoTimerColumn::Minute, 3),
        Some(900)
    );
}

#[test]
fn timer_picker_columns_follow_the_mode() {
    assert_eq!(
        CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Hm, 0).columns(),
        vec![CupertinoTimerColumn::Hour, CupertinoTimerColumn::Minute]
    );
    assert_eq!(
        CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Ms, 0).columns(),
        vec![CupertinoTimerColumn::Minute, CupertinoTimerColumn::Second]
    );
    assert_eq!(
        CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Hms, 0).columns(),
        vec![
            CupertinoTimerColumn::Hour,
            CupertinoTimerColumn::Minute,
            CupertinoTimerColumn::Second
        ]
    );
}

#[test]
fn timer_picker_spawns_columns_and_emits_duration() {
    let mut app = pickers_test_app();
    let picker = spawn_timer_picker(
        &mut app,
        &CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3_661),
    );
    assert!(
        app.world()
            .entity(picker)
            .get::<CupertinoTimerPickerState>()
            .is_some()
    );
    // CUP-03: one alignment content box under the root, three
    // column wheels inside it.
    let content = children_of(&app, picker);
    assert_eq!(content.len(), 1);
    assert_eq!(children_of(&app, content[0]).len(), 3);

    let log = observe_timer_changes(&mut app, picker);
    let minute_wheel = timer_column_wheel(&app, picker, CupertinoTimerColumn::Minute);
    drag(&mut app, minute_wheel, Vec2::new(0.0, -DEFAULT_ITEM_EXTENT));
    app.update();

    // 1:01:01 with the minute wheel advanced to 2 -> 1:02:01.
    assert_eq!(
        *log.lock().expect("timer change log"),
        vec![(picker, 3_721)]
    );
}

#[test]
fn timer_picker_aligns_intrinsic_box_inside_filling_root() {
    // CUP-03 (Flutter `date_picker.dart:2921-2948`): the root is
    // the `Align` — it fills the parent and positions the
    // intrinsic `SizedBox` (342 dp wide in hms mode, 216 dp tall)
    // by `alignment` (default center); the content box caps at
    // the parent via `max_width/max_height: Percent(100)`.
    use bevy_ui_cupertino::foundation::Alignment;

    let mut app = pickers_test_app();
    let picker = spawn_timer_picker(
        &mut app,
        &CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3_661),
    );
    let root_node = app.world().entity(picker).get::<Node>().unwrap();
    assert_eq!(root_node.width, Val::Percent(100.0));
    assert_eq!(root_node.height, Val::Percent(100.0));
    assert_eq!(root_node.justify_content, JustifyContent::Center);
    assert_eq!(root_node.align_items, AlignItems::Center);

    let content = children_of(&app, picker)[0];
    let content_node = app.world().entity(content).get::<Node>().unwrap();
    assert_eq!(content_node.width, Val::Px(342.0));
    assert_eq!(content_node.height, Val::Px(216.0));
    assert_eq!(content_node.max_width, Val::Percent(100.0));
    assert_eq!(content_node.max_height, Val::Percent(100.0));

    // Alignment builder: bottom-right pins the box to the end
    // edges; an explicit width sizes the content box (root still
    // fills, like Flutter's `Align`).
    let picker = spawn_timer_picker(
        &mut app,
        &CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3_661)
            .width(200.0)
            .alignment(Alignment::BottomRight),
    );
    let root_node = app.world().entity(picker).get::<Node>().unwrap();
    assert_eq!(root_node.width, Val::Percent(100.0));
    assert_eq!(root_node.justify_content, JustifyContent::End);
    assert_eq!(root_node.align_items, AlignItems::End);
    let content = children_of(&app, picker)[0];
    let content_node = app.world().entity(content).get::<Node>().unwrap();
    assert_eq!(content_node.width, Val::Px(200.0));
}

#[test]
fn timer_set_duration_secs_moves_all_column_wheels() {
    let mut app = pickers_test_app();
    // 1:01:01 initially.
    let picker = spawn_timer_picker(
        &mut app,
        &CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3_661),
    );
    let hour_wheel = timer_column_wheel(&app, picker, CupertinoTimerColumn::Hour);
    let minute_wheel = timer_column_wheel(&app, picker, CupertinoTimerColumn::Minute);
    let second_wheel = timer_column_wheel(&app, picker, CupertinoTimerColumn::Second);
    assert_eq!(wheel(&app, hour_wheel).offset(), 1.0);
    assert_eq!(wheel(&app, minute_wheel).offset(), 1.0);
    assert_eq!(wheel(&app, second_wheel).offset(), 1.0);

    // Programmatic duration change: 1:01:01 -> 2:11:43 (7903 s).
    app.world_mut()
        .entity_mut(picker)
        .get_mut::<CupertinoTimerPickerState>()
        .expect("timer state")
        .set_duration_secs(7_903);
    app.update();

    // The sync system starts timed scrolls towards the new indices; the
    // wheels have not teleported yet.
    assert!(wheel(&app, hour_wheel).is_animating());

    settle(&mut app);
    app.update();

    assert_eq!(
        app.world()
            .entity(picker)
            .get::<CupertinoTimerPickerState>()
            .expect("timer state")
            .duration_secs(),
        7_903
    );
    for (column, expected_index, expected_offset) in [
        (CupertinoTimerColumn::Hour, 2_usize, 2.0_f32),
        (CupertinoTimerColumn::Minute, 11_usize, 11.0_f32),
        (CupertinoTimerColumn::Second, 43_usize, 43.0_f32),
    ] {
        let wheel_entity = timer_column_wheel(&app, picker, column);
        let state = wheel(&app, wheel_entity);
        assert_eq!(
            state.selected_index(),
            expected_index,
            "{column:?} wheel settled on the new duration"
        );
        assert_eq!(
            state.offset(),
            expected_offset,
            "{column:?} wheel offset follows the new duration"
        );
        assert!(!state.is_animating(), "{column:?} wheel is settled");
        // WP-3 paint: the pool column is an inset-0 container and
        // the centred row's content-space top is
        // `legal ScrollPosition + selection_overlay_top()` (screen
        // top of the centred row), whatever the settled offset.
        let layout = *app
            .world()
            .entity(wheel_entity)
            .get::<CupertinoWheelLayout>()
            .expect("wheel layout");
        assert_eq!(node(&app, layout.column).top, Val::Px(0.0));
        let legal = app
            .world()
            .entity(wheel_entity)
            .get::<ScrollPosition>()
            .expect("wheel scroll position")
            .0
            .y;
        let centred = children_of(&app, layout.column)
            .into_iter()
            .find(|slot| {
                app.world()
                    .entity(*slot)
                    .get::<CupertinoWheelItemText>()
                    .is_some_and(|item| item.logical_index == Some(expected_index))
            })
            .expect("centred pool slot");
        let top = px(node(&app, centred).top);
        let expected_top = legal + state.selection_overlay_top();
        assert!(
            (top - expected_top).abs() < 1e-3,
            "{column:?} centred row top {top} vs legal+overlay {expected_top}"
        );
    }
}

#[test]
fn timer_hour_wheel_is_bounded() {
    let mut app = pickers_test_app();
    let picker = spawn_timer_picker(
        &mut app,
        &CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 0),
    );
    let hour_wheel = timer_column_wheel(&app, picker, CupertinoTimerColumn::Hour);
    assert!(!wheel(&app, hour_wheel).looping());
    let minute_wheel = timer_column_wheel(&app, picker, CupertinoTimerColumn::Minute);
    assert!(wheel(&app, minute_wheel).looping());
    let second_wheel = timer_column_wheel(&app, picker, CupertinoTimerColumn::Second);
    assert!(wheel(&app, second_wheel).looping());
}

#[test]
fn timer_semantics_labels_and_truncated_reporting() {
    // WP-12 C33/C35: semantics labels concatenate value + unit word;
    // the reported duration is the mode-truncated value.
    let state = CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Hms, 3661);
    let hours = state.column_semantics_labels(CupertinoTimerColumn::Hour);
    assert_eq!(hours[1], "1hour");
    assert_eq!(hours[2], "2hours");
    let minutes = state.column_semantics_labels(CupertinoTimerColumn::Minute);
    assert_eq!(minutes[5], "5min.");
    let seconds = state.column_semantics_labels(CupertinoTimerColumn::Second);
    assert_eq!(seconds[5], "5sec.");

    let hm = CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Hm, 3661);
    assert_eq!(
        hm.duration_secs(),
        3660,
        "hm reports the truncated duration"
    );
    let mut hm = CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Hm, 0);
    assert_eq!(hm.set_duration_secs(3661), Some(3660));
}

#[test]
fn timer_unit_words_snapshot_into_state_and_semantics() {
    // WP-28-1/CUP-F09: the state snapshot (`.localizations(...)` /
    // `with_timer_unit_labels`) feeds the column semantics labels,
    // and an explicit localization value overrides them per call.
    use bevy_ui_cupertino::foundations::localization::CupertinoLocalizations;

    let german =
        CupertinoLocalizations::default().with_timer_unit_labels("Std.", "Std.", "Min.", "Sek.");
    let state = CupertinoTimerPickerState::new(CupertinoTimerPickerMode::Hms, 3661)
        .with_localizations(&german);
    assert_eq!(
        state.column_semantics_labels(CupertinoTimerColumn::Hour)[1],
        "1Std."
    );
    assert_eq!(
        state.column_semantics_labels(CupertinoTimerColumn::Minute)[5],
        "5Min."
    );
    assert_eq!(
        state.column_semantics_labels(CupertinoTimerColumn::Second)[5],
        "5Sek."
    );
    assert_eq!(state.unit_word(CupertinoTimerColumn::Hour, 1), "Std.");

    let french = CupertinoLocalizations::default().with_timer_unit_labels("h", "h", "min", "s");
    let localized =
        state.column_semantics_labels_with_localizations(CupertinoTimerColumn::Second, &french);
    assert_eq!(localized[5], "5s");
    // The snapshot itself is untouched by the per-call override.
    assert_eq!(
        state.column_semantics_labels(CupertinoTimerColumn::Second)[5],
        "5Sek."
    );
}

#[test]
fn timer_spawn_paints_and_announces_localized_unit_words() {
    // CUP-F09 spawn path: a picker built with `.localizations(...)`
    // paints the snapshot unit word at spawn and stamps localized
    // semantics labels on the wheels — before any paint pass with
    // a global resource could rewrite them.
    use bevy::ui::widget::Text;
    use bevy_ui_cupertino::foundations::localization::CupertinoLocalizations;
    use bevy_ui_foundation::SemanticsProperties;

    let german =
        CupertinoLocalizations::default().with_timer_unit_labels("Std.", "Std.", "Min.", "Sek.");
    let mut app = pickers_test_app();
    let parent = root(&mut app);
    let theme = theme(&app);
    let picker =
        CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3661).localizations(&german);
    let entity = {
        let mut commands = app.world_mut().commands();
        picker.spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    // No `app.update()` yet: this is the pure spawn frame.
    let texts: Vec<String> = descendants(&app, entity)
        .iter()
        .filter_map(|child| app.world().get::<Text>(*child))
        .map(|text| text.0.clone())
        .collect();
    assert!(
        texts.iter().any(|text| text == "Std."),
        "spawn paints the localized hour word: {texts:?}"
    );
    assert!(texts.iter().any(|text| text == "Min."));
    let hour_wheel = timer_column_wheel(&app, entity, CupertinoTimerColumn::Hour);
    let value = app
        .world()
        .get::<SemanticsProperties>(hour_wheel)
        .and_then(|props| props.value.clone());
    assert_eq!(
        value.as_deref(),
        Some("1Std."),
        "spawn semantics carry the localized word"
    );
}

#[test]
fn timer_words_follow_resource_and_scope_at_runtime() {
    // CUP-F09 runtime half: the paint sync re-resolves the painted
    // unit word and the semantics value from the effective
    // localizations (global resource, then nearest scope) without
    // re-spawning.
    use bevy::ui::widget::Text;
    use bevy_ui_cupertino::foundations::localization::CupertinoLocalizations;
    use bevy_ui_cupertino::foundations::localization_scope::CupertinoLocalizationScope;
    use bevy_ui_foundation::SemanticsProperties;

    let mut app = pickers_test_app();
    let picker = spawn_timer_picker(
        &mut app,
        &CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3661),
    );
    let hour_wheel = timer_column_wheel(&app, picker, CupertinoTimerColumn::Hour);
    let semantics_value = |app: &App| {
        app.world()
            .get::<SemanticsProperties>(hour_wheel)
            .and_then(|props| props.value.clone())
    };
    assert_eq!(semantics_value(&app).as_deref(), Some("1hour"));

    // Global resource edit.
    app.world_mut()
        .resource_mut::<CupertinoLocalizations>()
        .timer_hour_label_singular = "Std.".to_owned();
    app.update();
    assert_eq!(
        semantics_value(&app).as_deref(),
        Some("1Std."),
        "the global resource localizes the semantics value live"
    );
    let texts: Vec<String> = descendants(&app, picker)
        .iter()
        .filter_map(|child| app.world().get::<Text>(*child))
        .map(|text| text.0.clone())
        .collect();
    assert!(
        texts.iter().any(|text| text == "Std."),
        "the painted unit word follows the resource: {texts:?}"
    );

    // A scope on the picker root wins over the global resource.
    app.world_mut()
        .entity_mut(picker)
        .insert(CupertinoLocalizationScope::new(
            CupertinoLocalizations::default().with_timer_unit_labels("h", "h", "min", "s"),
        ));
    app.update();
    assert_eq!(
        semantics_value(&app).as_deref(),
        Some("1h"),
        "the nearest scope wins over the global resource"
    );
}

/// Asserts every pool row under `root` binds `style` for all facets
/// (tag, unit column, base colour, size, weight, tracking, and the
/// centred row's painted colour); returns the centred-row count.
fn assert_rows_bind_style(
    app: &mut App,
    root: Entity,
    theme: &CupertinoThemeData,
    style: &CupertinoTextStyle,
    font_style: CupertinoWheelFontStyle,
    has_unit: bool,
) -> usize {
    let base = style.color.expect("distinctive style carries a colour");
    let rows = descendants_with::<CupertinoWheelItemText>(app, root);
    assert!(!rows.is_empty(), "pool slots spawned");
    let mut centre_rows = 0_usize;
    for row in &rows {
        let (row_font_style, row_has_unit, row_base, wheel_entity, label, is_centred) = {
            let item = app
                .world()
                .entity(*row)
                .get::<CupertinoWheelItemText>()
                .expect("row item text");
            let selected = app
                .world()
                .entity(item.wheel)
                .get::<CupertinoWheelState>()
                .expect("wheel state")
                .selected_index();
            (
                item.font_style,
                item.unit_column.is_some(),
                item.base,
                item.wheel,
                item.label.clone(),
                item.logical_index == Some(selected),
            )
        };
        assert_eq!(row_font_style, font_style);
        assert_eq!(row_has_unit, has_unit);
        assert_eq!(row_base, base, "row colour binds the expected style");
        let font = app
            .world()
            .entity(*row)
            .get::<TextFont>()
            .expect("row font");
        // Timer rows magnify the picker style by 34/32
        // (`date_picker.dart:2721-2727`, re-audit C-05); date rows
        // keep the raw style size.
        let expected_size = if font_style == CupertinoWheelFontStyle::TimerPicker {
            style.font_size * (34.0 / 32.0)
        } else {
            style.font_size
        };
        assert_eq!(font.font_size, FontSize::Px(expected_size));
        assert_eq!(font.weight, FontWeight(style.font_weight));
        assert_eq!(
            app.world().entity(*row).get::<LetterSpacing>().copied(),
            Some(LetterSpacing::Px(style.letter_spacing))
        );
        if is_centred {
            centre_rows += 1;
            // The centred original hides behind its band copy,
            // which paints the bound colour at full opacity.
            assert_eq!(
                super::helpers::band_copy_color(
                    app,
                    wheel_entity,
                    bevy_ui_cupertino::components::pickers::BandContainerKind::Band,
                    &label,
                ),
                Some(theme.resolved_color(&base)),
                "centred row paints the bound colour at full opacity"
            );
        }
    }
    centre_rows
}

#[test]
fn timer_columns_and_unit_label_read_the_picker_text_style() {
    // Flutter (`cupertino/date_picker.dart`): timer columns are plain
    // `CupertinoPicker`s whose rows take `pickerTextStyle` via
    // `_textStyleFrom` (:2722-2727, theme override :2944-2946), and the
    // unit label's explicit 17 pt/w600 style (:2483-2486) inherits the
    // picker colour/tracking from the surrounding `DefaultTextStyle`
    // (`_textStyleFrom` at :2924-2927). Only the date columns use
    // `dateTimePickerTextStyle` (:56-61,907). Hand both styles
    // distinctly different size/weight/colour/tracking so any
    // cross-binding fails: at the defaults the two styles coincide
    // apart from tracking (-0.6 vs +0.4, `text_theme.dart:101-123`),
    // which is why this binding was latent.
    let picker_color = CupertinoColors::SYSTEM_RED;
    let date_color = CupertinoColors::SYSTEM_GREEN;
    let mut app = pickers_test_app();
    let distinct = CupertinoThemeData::default().with_text_theme(
        CupertinoTextThemeData::default()
            .with_picker(CupertinoTextStyle::new(28.0, 700, -2.5).with_color(picker_color))
            .with_date_time_picker(CupertinoTextStyle::new(34.0, 300, 1.25).with_color(date_color)),
    );
    // The resource theme is the one the live font sync re-derives
    // from (WP-16), so install the same value the spawns read.
    app.insert_resource(distinct.clone());

    let timer = spawn_timer_picker(
        &mut app,
        &CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3_661),
    );
    let centre_rows = assert_rows_bind_style(
        &mut app,
        timer,
        &distinct,
        &distinct.text_theme.picker,
        CupertinoWheelFontStyle::TimerPicker,
        true,
    );
    assert_eq!(centre_rows, 3, "one centred row per timer column");

    // Unit labels: Flutter's explicit 17 pt/w600 wins over the picker
    // size/weight, but colour and tracking inherit the picker style.
    for word in ["hour", "min.", "sec."] {
        let unit = descendants(&app, timer)
            .into_iter()
            .find(|entity| text_content(&app, *entity).as_deref() == Some(word))
            .unwrap_or_else(|| panic!("timer unit label {word:?}"));
        let font = app
            .world()
            .entity(unit)
            .get::<TextFont>()
            .expect("unit label font");
        assert_eq!(font.font_size, FontSize::Px(17.0), "{word} keeps 17 pt");
        assert_eq!(font.weight, FontWeight(600), "{word} keeps w600");
        assert_eq!(
            app.world().entity(unit).get::<LetterSpacing>().copied(),
            Some(LetterSpacing::Px(-2.5)),
            "{word} tracking binds picker"
        );
        assert_eq!(
            app.world()
                .entity(unit)
                .get::<CupertinoTextColor>()
                .map(|c| c.0),
            Some(picker_color),
            "{word} colour binds picker"
        );
        assert_eq!(
            app.world().entity(unit).get::<TextColor>().map(|c| c.0),
            Some(distinct.resolved_color(&picker_color)),
            "{word} paints the picker colour"
        );
    }

    // Contrast: date columns stay on `dateTimePickerTextStyle` for
    // every facet.
    let date = {
        let parent = root(&mut app);
        let mut commands = app.world_mut().commands();
        CupertinoDatePicker::new(
            CupertinoDatePickerMode::Date,
            CupertinoDateTime::new(2024, 6, 15, 0, 0, 0),
        )
        .spawn(&mut commands, parent, &distinct)
    };
    app.update();
    assert_rows_bind_style(
        &mut app,
        date,
        &distinct,
        &distinct.text_theme.date_time_picker,
        CupertinoWheelFontStyle::DateTimePicker,
        false,
    );
}

#[test]
fn timer_rows_ignore_ambient_text_scale_at_spawn_and_on_theme_change() {
    // Re-audit C-05 (WP-4 mitgenommen): Flutter wraps the timer
    // build in `MediaQuery.withNoTextScaling` and magnifies the
    // picker style by 34/32 (`date_picker.dart:2941,2721-2727`):
    // at ambient scale 2.0 rows paint 21 * 34/32 = 22.3125 pt and
    // unit labels stay 17 pt — before and after a theme change.
    let mut app = pickers_test_app();
    app.insert_resource(CupertinoThemeData::default().with_text_scale(2.0));
    let timer = spawn_timer_picker(
        &mut app,
        &CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3_661),
    );
    let expected_row = 21.0 * (34.0 / 32.0);
    let assert_sizes = |app: &App| {
        for row in descendants_with::<CupertinoWheelItemText>(app, timer) {
            let font = app
                .world()
                .entity(row)
                .get::<TextFont>()
                .expect("timer row font");
            assert_eq!(font.font_size, FontSize::Px(expected_row), "timer row size");
        }
    };
    assert_sizes(&app);

    // A later theme-scale change re-derives fonts through the sync
    // system, which must keep the frozen sizes.
    app.insert_resource(CupertinoThemeData::default().with_text_scale(3.0));
    app.update();
    app.update();
    assert_sizes(&app);
}

// ── Plugin ─────────────────────────────────────────────────────────────

#[test]
fn pickers_plugin_is_idempotent() {
    let mut app = pickers_test_app();
    app.add_plugins(CupertinoPickersPlugin);
    app.update();

    let picker = spawn_picker(&mut app, &CupertinoPicker::new().items(["A", "B"]));
    assert!(app.world().entity(picker).contains::<CupertinoWheelState>());
}

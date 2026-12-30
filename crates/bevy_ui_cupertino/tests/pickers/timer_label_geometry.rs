//! Timer-picker unit-label geometry at real layout (issue #123):
//! every column's unit word (`hours`/`min.`/`sec.`) must sit
//! completely inside its wheel column and clear of the centred
//! number, in all three modes — including with longer localized
//! words and an ambient text scale of 1.3 (timer rows ignore the
//! ambient scale, Flutter `withNoTextScaling`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::asset::AssetApp as _;
use bevy::ecs::entity::Entity;
use bevy::input::InputPlugin;
use bevy::prelude::Text;
use bevy::text::{TextFont, TextPlugin};
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::{Node, UiGlobalTransform, UiPlugin, Val};

use bevy_ui_cupertino::CupertinoFoundationsPlugin;
use bevy_ui_cupertino::components::pickers::{
    CupertinoPickersPlugin, CupertinoTimerColumn, CupertinoTimerPicker, CupertinoTimerPickerMode,
    CupertinoWheelItemText, CupertinoWheelTarget,
};
use bevy_ui_cupertino::foundations::localization::CupertinoLocalizations;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{computed_size, descendants, descendants_with, global_centre};

/// App with real `UiPlugin`/`TextPlugin` layout (the pickers
/// harness runs without layout), frozen zero clock.
fn timer_ui_app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        InputPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        TextPlugin,
        UiPlugin,
        bevy_ui_foundation::UiFoundationPlugin,
        CupertinoFoundationsPlugin,
        CupertinoPickersPlugin,
    ));
    super::common::add_visibility_propagation(&mut app);
    app.init_asset::<bevy::image::Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(
        std::time::Duration::ZERO,
    ));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(std::time::Duration::from_secs(60));
    app.update();
    app
}

/// Spawns `picker` under a real 800x600 parent and settles layout
/// plus the paint sync (several frames: layout feeds the measured
/// column width back into the next paint pass).
fn spawn_timer_real(app: &mut App, picker: &CupertinoTimerPicker) -> (Entity, Entity) {
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let (parent, entity) = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                ..Node::default()
            })
            .id();
        let entity = picker.spawn(&mut commands, parent, &theme);
        (parent, entity)
    };
    app.world_mut().flush();
    for _ in 0..5 {
        app.update();
    }
    (parent, entity)
}

/// The labelled column wheel rendering `column`.
fn column_wheel(app: &App, picker: Entity, column: CupertinoTimerColumn) -> Entity {
    descendants_with::<CupertinoWheelTarget>(app, picker)
        .into_iter()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<CupertinoWheelTarget>()
                .is_some_and(|target| {
                    target.kind
                        == bevy_ui_cupertino::components::pickers::CupertinoWheelKind::TimerColumn(
                            column,
                        )
                })
        })
        .expect("timer column wheel")
}

/// Real glyph width of `text` at the row font: a shrink-wrapped
/// measure node under `parent`, laid out by the real layout pass.
fn measured_text_width(app: &mut App, parent: Entity, text: &str, font: TextFont) -> f32 {
    let measure = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((
                Text::new(text.to_owned()),
                font,
                Node::default(),
                bevy::ecs::hierarchy::ChildOf(parent),
            ))
            .id()
    };
    app.world_mut().flush();
    app.update();
    app.update();
    computed_size(app, measure).x
}

/// Asserts the unit word of `column` (selected row 0) is painted
/// completely inside the wheel column and clear of the centred
/// number, at real layout geometry.
fn assert_label_geometry(
    app: &mut App,
    parent: Entity,
    picker: Entity,
    column: CupertinoTimerColumn,
    expected_word: &str,
) {
    let wheel = column_wheel(app, picker, column);
    let column_width = computed_size(app, wheel).x;
    assert!(
        column_width > 10.0,
        "{column:?} column laid out at real width, got {column_width}"
    );

    let label = descendants(app, wheel)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Text>(*child)
                .is_some_and(|text| text.0 == expected_word)
        })
        .unwrap_or_else(|| panic!("{column:?} unit label {expected_word:?} painted"));
    let label_width = computed_size(app, label).x;
    assert!(
        label_width > 3.0,
        "{column:?} unit label {expected_word:?} measured glyph width, got {label_width}"
    );
    let left = match app.world().entity(label).get::<Node>().unwrap().left {
        Val::Percent(percent) => percent / 100.0 * column_width,
        Val::Px(px) => px,
        other => panic!("{column:?} unit label left resolves to px, got {other:?}"),
    };
    let right = left + label_width;
    assert!(
        right <= column_width + 1.0,
        "{column:?} unit label {expected_word:?} inside its column: \
         left {left:.1} + width {label_width:.1} = right {right:.1} \
         exceeds column width {column_width:.1}"
    );

    // No overlap with the centred number: the selected row's
    // painted glyphs end at its global centre plus half its
    // (magnifier-scaled) measured width.
    let row = descendants(app, wheel)
        .into_iter()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<CupertinoWheelItemText>()
                .is_some_and(|item| item.logical_index == Some(0))
        })
        .expect("centred pool row");
    let row_font = app
        .world()
        .entity(row)
        .get::<TextFont>()
        .expect("row font")
        .clone();
    let number = app.world().get::<Text>(row).expect("row text").0.clone();
    let number_width = measured_text_width(app, parent, &number, row_font);
    let row_scale = app
        .world()
        .entity(row)
        .get::<UiGlobalTransform>()
        .expect("row global transform")
        .to_scale_angle_translation()
        .0
        .x;
    let number_right = global_centre(app, row).x + number_width * row_scale / 2.0;
    let label_left_screen = global_centre(app, label).x - label_width / 2.0;
    assert!(
        label_left_screen >= number_right - 0.5,
        "{column:?} unit label {expected_word:?} clears the centred number: \
         label left (screen) {label_left_screen:.1} vs number right {number_right:.1}"
    );
}

#[test]
fn timer_unit_labels_inside_columns_all_modes() {
    // Flutter `date_picker.dart:2751-2764`: hms columns are equal
    // thirds of 342 (114 each); hm/ms equal halves of 320 (160
    // each). The centred number plus its unit word must fit.
    let modes: [(
        CupertinoTimerPickerMode,
        &[(CupertinoTimerColumn, &str)],
        f32,
    ); 3] = [
        (
            CupertinoTimerPickerMode::Hms,
            &[
                (CupertinoTimerColumn::Hour, "hours"),
                (CupertinoTimerColumn::Minute, "min."),
                (CupertinoTimerColumn::Second, "sec."),
            ],
            114.0,
        ),
        (
            CupertinoTimerPickerMode::Hm,
            &[
                (CupertinoTimerColumn::Hour, "hours"),
                (CupertinoTimerColumn::Minute, "min."),
            ],
            160.0,
        ),
        (
            CupertinoTimerPickerMode::Ms,
            &[
                (CupertinoTimerColumn::Minute, "min."),
                (CupertinoTimerColumn::Second, "sec."),
            ],
            160.0,
        ),
    ];
    for (mode, columns, expected_width) in modes {
        let mut app = timer_ui_app();
        let (parent, picker) = spawn_timer_real(&mut app, &CupertinoTimerPicker::new(mode, 0));
        for &(column, word) in columns {
            assert_label_geometry(&mut app, parent, picker, column, word);
        }
        for &(column, _) in columns {
            let wheel = column_wheel(&app, picker, column);
            let width = computed_size(&app, wheel).x;
            assert!(
                (width - expected_width).abs() <= 1.5,
                "{mode:?} {column:?} column width {width:.1} != Flutter equal share \
                 {expected_width:.1}"
            );
        }
    }
}

#[test]
fn timer_unit_labels_long_localized_at_text_scale() {
    // Longer localized words at ambient text scale 1.3: timer rows
    // keep scale 1.0 (`withNoTextScaling`), and the Flutter group
    // padding still keeps every word inside its column.
    let mut app = timer_ui_app();
    app.world_mut().insert_resource(
        CupertinoLocalizations::default()
            .with_timer_unit_labels("hour", "hours", "Minuten", "Sekunden"),
    );
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    app.world_mut().insert_resource(theme.with_text_scale(1.3));
    let german = CupertinoLocalizations::default()
        .with_timer_unit_labels("Stunde", "Stunden", "Minuten", "Sekunden");
    // hms: the hour column's fixed 30 dp start pad leaves room for
    // `hours` but not `Stunden` (Flutter clips there too), so the
    // long hour word runs in the wider hm column below.
    let (parent, picker) = spawn_timer_real(
        &mut app,
        &CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 0).localizations(&german),
    );
    for (column, word) in [
        (CupertinoTimerColumn::Hour, "hours"),
        (CupertinoTimerColumn::Minute, "Minuten"),
        (CupertinoTimerColumn::Second, "Sekunden"),
    ] {
        assert_label_geometry(&mut app, parent, picker, column, word);
    }

    app.world_mut()
        .resource_mut::<CupertinoLocalizations>()
        .timer_hour_label_plural = "Stunden".to_owned();
    let (parent, picker) = spawn_timer_real(
        &mut app,
        &CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hm, 0).localizations(&german),
    );
    for (column, word) in [
        (CupertinoTimerColumn::Hour, "Stunden"),
        (CupertinoTimerColumn::Minute, "Minuten"),
    ] {
        assert_label_geometry(&mut app, parent, picker, column, word);
    }
}

/// Flutter paints `5 hours`, not `05 hours`, and right-aligns the numbers
/// next to the unit label (issue #142).
#[test]
fn single_digit_numbers_have_no_leading_zero_and_end_at_the_same_edge() {
    let mut app = timer_ui_app();
    let (_, picker) = spawn_timer_real(
        &mut app,
        &CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 10 * 3_600 + 10 * 60 + 10),
    );
    for column in [
        CupertinoTimerColumn::Hour,
        CupertinoTimerColumn::Minute,
        CupertinoTimerColumn::Second,
    ] {
        let wheel = column_wheel(&app, picker, column);
        let rows = descendants(&app, wheel);
        let shift = |number: &str| {
            let row = rows
                .iter()
                .copied()
                .find(|row| {
                    app.world().get::<CupertinoWheelItemText>(*row).is_some()
                        && app
                            .world()
                            .get::<Text>(*row)
                            .is_some_and(|text| text.0 == number)
                })
                .unwrap_or_else(|| panic!("{column:?} paints {number}"));
            global_centre(&app, row).x - global_centre(&app, wheel).x
        };
        // The rows next to the selected one have the same scale, about 1.
        // End-aligned means the narrower `9` centres half the width
        // difference (two narrow `1`s vs one `9`) further right.
        let font_size = 21.0 * 34.0 / 32.0;
        let expected = 2.0_f32.mul_add(0.41, -0.62) * font_size / 2.0;
        let distance = shift("9") - shift("11");
        assert!(
            (distance - expected).abs() < 1.0,
            "{column:?}: 9 sits the end-alignment offset further right than 11, \
             got {distance}, expected {expected}"
        );
    }
}

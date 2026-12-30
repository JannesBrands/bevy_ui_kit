//! Audit regression tests for batch 31 (CUP-P01..P03, CUP-T01..T05):
//! wheel edge clipping, timer unit labels, the date time separator,
//! icon-glyph fonts, form-section footer wrapping, the selection
//! toolbar arrow, and the autofocus caret.
//!
//! Each test states one concrete expectation from the audit report;
//! shared-widget expectations are expected to stay red until the
//! shared fix lands (see the fix report's handoff section).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use bevy::app::App;
use bevy::asset::Handle;
use bevy::ecs::entity::Entity;
use bevy::math::{Rect, Vec2};
use bevy::prelude::TextColor;
use bevy::text::{Font, FontSource, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{Node, UiTransform, Val};

use bevy_ui_cupertino::components::containment::CupertinoFormSection;
use bevy_ui_cupertino::components::pickers::{
    CupertinoDatePicker, CupertinoDatePickerMode, CupertinoDateTime, CupertinoPicker,
    CupertinoTimerPicker, CupertinoTimerPickerMode, CupertinoWheelItemText, CupertinoWheelState,
    TIMER_PICKER_FONT_MAGNIFICATION, TIMER_PICKER_LABEL_PAD_DP, widest_picker_text_width,
};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoOverlayVisibilityMode, CupertinoSearchTextField, CupertinoTextField,
    CupertinoTextFieldState, CupertinoTextFormFieldRow, CupertinoTextSelectionActionKind,
    CupertinoTextSelectionFormFactor, CupertinoTextSelectionToolbar,
};
use bevy_ui_cupertino::{CupertinoIcon, CupertinoIconFontOverride, CupertinoIconGlyph};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;
use common::{
    containment_test_app, descendants, descendants_with, pickers_test_app, root,
    text_inputs_test_app, theme,
};

/// Collects `(wheel entity, marker, top_px, extent_px)` for every pool
/// row under `root_entity`.
fn wheel_rows(app: &App, root_entity: Entity) -> Vec<(Entity, CupertinoWheelItemText, f32, f32)> {
    descendants_with::<CupertinoWheelItemText>(app, root_entity)
        .into_iter()
        .map(|row| {
            let marker = app
                .world()
                .get::<CupertinoWheelItemText>(row)
                .expect("row marker")
                .clone();
            let node = app.world().get::<Node>(row).expect("row node");
            let Val::Px(top) = node.top else {
                panic!("pool rows carry px tops");
            };
            let Val::Px(extent) = node.height else {
                panic!("pool rows carry px heights");
            };
            (marker.wheel, marker, top, extent)
        })
        .collect()
}

/// Asserts no visible row is sliced by the drum edge or painted
/// outside the drum (audit P01-1/P02-1/P03-1).
fn assert_no_edge_sliced_rows(app: &App, picker_root: Entity, context: &str) {
    let rows = wheel_rows(app, picker_root);
    assert!(!rows.is_empty(), "{context}: wheel spawned pool rows");

    let mut wheels: Vec<Entity> = rows.iter().map(|(wheel, ..)| *wheel).collect();
    wheels.dedup();
    for wheel_entity in wheels {
        let state = app
            .world()
            .get::<CupertinoWheelState>(wheel_entity)
            .expect("wheel state");
        let drum = state.drum_height();
        let extent = state.item_extent();
        let selected = state.selected_index();
        let centre_top = drum / 2.0 - extent / 2.0;

        let centre_row_top = rows
            .iter()
            .filter(|(wheel, marker, ..)| {
                *wheel == wheel_entity && marker.logical_index == Some(selected)
            })
            .map(|(_, _, top, _)| *top)
            .min_by(|a, b| a.total_cmp(b))
            .expect("centred row present");
        // Screen-space top of a row relative to the drum viewport:
        // shift so the centred row sits at `centre_top`.
        let to_screen = |top: f32| top - centre_row_top + centre_top;

        for (wheel, marker, top, row_extent) in &rows {
            if *wheel != wheel_entity || marker.opacity <= 0.05 || marker.label.is_empty() {
                continue;
            }
            // Flutter paints rows out to the cylinder limb squashed by
            // the projection and clipped by the drum bounds: the
            // *transformed* span (node box scaled about its centre by
            // the stored paint scale) is what must stay inside the
            // drum, never the unscaled node box.
            let centre = to_screen(*top) + row_extent / 2.0;
            let half = row_extent * marker.scale / 2.0;
            let screen_top = centre - half;
            let screen_bottom = centre + half;
            let crosses_top = screen_top < -1.0 && screen_bottom > 1.0;
            let crosses_bottom = screen_top < drum - 1.0 && screen_bottom > drum + 1.0;
            let fully_outside = screen_bottom <= 1.0 || screen_top >= drum - 1.0;
            assert!(
                !crosses_top && !crosses_bottom && !fully_outside,
                "{context}: row {:?} (logical {:?}) transformed span {screen_top:.1}..{screen_bottom:.1} \
                 against drum height {drum:.1} at opacity {:.3} — a painted row must fit the drum \
                 after its cylindrical scale, never slice through the edge or paint outside it",
                marker.label,
                marker.logical_index,
                marker.opacity,
            );
        }
    }
}

#[test]
fn audit_p01_bounded_wheel_rows_not_sliced_at_drum_edge() {
    let mut app = pickers_test_app();
    let picker = CupertinoPicker::new()
        .items(["Item 1", "Item 2", "Item 3", "Item 4", "Item 5"])
        .item_extent(32.0)
        .visible_items(3)
        .initial_index(0)
        .width(210.0)
        .height(140.0);
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        picker.spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    assert_no_edge_sliced_rows(&app, entity, "P01 bounded");
}

#[test]
fn audit_p02_date_wheel_rows_not_sliced_at_drum_edge() {
    let mut app = pickers_test_app();
    let picker = CupertinoDatePicker::new(
        CupertinoDatePickerMode::Date,
        CupertinoDateTime::new(2026, 6, 15, 0, 0, 0),
    )
    .height(150.0)
    .show_day_of_week(true)
    .min_date(CupertinoDateTime::new(2020, 1, 1, 0, 0, 0))
    .max_date(CupertinoDateTime::new(2030, 12, 31, 23, 59, 0));
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        picker.spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    assert_no_edge_sliced_rows(&app, entity, "P02 date");
}

#[test]
fn audit_p03_timer_wheel_rows_not_sliced_at_drum_edge() {
    let mut app = pickers_test_app();
    let picker = CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hm, 3_660).height(120.0);
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        picker.spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    assert_no_edge_sliced_rows(&app, entity, "P03 timer Hm");
}

#[test]
fn audit_p02_time_separator_is_vertically_centred() {
    let mut app = pickers_test_app();
    let picker = CupertinoDatePicker::new(
        CupertinoDatePickerMode::Time,
        CupertinoDateTime::new(2026, 6, 15, 14, 30, 0),
    )
    .height(140.0)
    .use_24h_format(false)
    .minute_interval(5)
    .time_separator(true);
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        picker.spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let separator = descendants(&app, entity)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Text>(*child)
                .is_some_and(|text| text.0 == ":")
        })
        .expect("time separator text");
    let node = app.world().get::<Node>(separator).expect("separator node");
    // A text node's own glyphs paint at the top of its box;
    // `justify_content` on the text node itself cannot centre them.
    // Full height + self-justification therefore pins ':' to the top
    // edge instead of the selection row. The separator must instead
    // be auto-height so the row's cross-axis alignment centres it.
    assert_ne!(
        node.height,
        Val::Percent(100.0),
        "time separator must not be a full-height text box relying on \
         justify_content to centre its own glyph (audit P02-2)"
    );
}

#[test]
fn audit_p03_timer_unit_label_clear_of_centred_number() {
    let mut app = pickers_test_app();
    // Sample Hms configuration: default width 342 dp over 3 columns.
    let picker = CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 0).height(150.0);
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        picker.spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let font_size = theme.text_theme.picker.font_size * TIMER_PICKER_FONT_MAGNIFICATION;
    let number_width = widest_picker_text_width(&["00".to_owned()], font_size);
    let column_width = 342.0 / 3.0;
    // The number starts at or after the column's start edge, so the label
    // needs at least its width plus the pad. `pickers/timer_label_geometry.rs`
    // checks the clearance with a real layout.
    let required_left = number_width + TIMER_PICKER_LABEL_PAD_DP;

    let mut checked = 0_usize;
    for child in descendants(&app, entity) {
        let Some(text) = app.world().get::<Text>(child) else {
            continue;
        };
        if !matches!(text.0.as_str(), "hour" | "hours" | "min." | "sec.") {
            continue;
        }
        let node = app.world().get::<Node>(child).expect("unit label node");
        let Val::Percent(pct) = node.left else {
            panic!("unit labels carry a percent left");
        };
        let left_px = pct / 100.0 * column_width;
        assert!(
            left_px >= required_left,
            "unit label {:?} starts at {left_px:.1} dp; the two-digit number and \
             the label pad need {required_left:.1} dp (audit P03-2)",
            text.0,
        );
        checked += 1;
    }
    assert_eq!(checked, 3, "Hms spawns three unit labels");
}

#[test]
fn audit_t01_person_prefix_glyph_is_an_icon() {
    let mut app = text_inputs_test_app();
    let handle: Handle<Font> = Handle::default();
    app.insert_resource(CupertinoIconFontOverride(handle.clone()));
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new()
            .placeholder("Type something")
            .prefix(CupertinoIcon::Person.glyph())
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let glyph = CupertinoIcon::Person.glyph();
    let prefix = descendants(&app, entity)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Text>(*child)
                .is_some_and(|text| text.0 == glyph)
        })
        .expect("person prefix text");
    let marker = app.world().get::<CupertinoIconGlyph>(prefix);
    assert_eq!(
        marker.copied(),
        Some(CupertinoIconGlyph(CupertinoIcon::Person)),
        "a PUA person-glyph prefix must be spawned as a marked icon so the \
         icon-font assigner can resolve it (audit T01-1)"
    );
    let font = app.world().get::<TextFont>(prefix).expect("prefix font");
    assert_eq!(
        font.font,
        FontSource::Handle(handle),
        "the person prefix must paint in the Cupertino icon font, not the ambient font"
    );
}

/// Spawns `spawn` with no icon-font override, runs frames (the
/// Added-glyph pass with no override is a no-op), then inserts the
/// override — the sample/runtime ordering — and returns the app with
/// the override handle.
fn late_override_app(spawn: impl FnOnce(&mut App) -> Entity) -> (App, Entity, Handle<Font>) {
    let mut app = text_inputs_test_app();
    let entity = spawn(&mut app);
    app.update();
    app.update();
    app.update();
    let handle: Handle<Font> = Handle::default();
    app.insert_resource(CupertinoIconFontOverride(handle.clone()));
    app.update();
    app.update();
    (app, entity, handle)
}

fn assert_glyph_font(app: &App, root_entity: Entity, icon: CupertinoIcon, handle: &Handle<Font>) {
    let glyph_node = descendants_with::<CupertinoIconGlyph>(app, root_entity)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<CupertinoIconGlyph>(*child)
                .is_some_and(|marker| marker.0 == icon)
        })
        .unwrap_or_else(|| panic!("{icon:?} glyph entity present"));
    let font = app.world().get::<TextFont>(glyph_node).expect("glyph font");
    assert_eq!(
        font.font,
        FontSource::Handle(handle.clone()),
        "{icon:?} must receive the late-inserted icon font override"
    );
}

#[test]
fn audit_t01_clear_icon_font_applies_after_late_override() {
    let (app, entity, handle) = late_override_app(|app| {
        let parent = root(app);
        let theme = theme(app);
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new()
            .value("Search the web")
            .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing)
            .spawn(&mut commands, parent, &theme)
    });
    assert_glyph_font(&app, entity, CupertinoIcon::ClearThickCircled, &handle);
}

#[test]
fn audit_t02_search_icons_font_applies_after_late_override() {
    let (app, entity, handle) = late_override_app(|app| {
        let parent = root(app);
        let theme = theme(app);
        let mut commands = app.world_mut().commands();
        CupertinoSearchTextField::new()
            .placeholder("Search")
            .query("styled")
            .prefix_icon(CupertinoIcon::Search)
            .suffix_icon(CupertinoIcon::XmarkCircleFill)
            .spawn(&mut commands, parent, &theme)
    });
    assert_glyph_font(&app, entity, CupertinoIcon::Search, &handle);
    assert_glyph_font(&app, entity, CupertinoIcon::XmarkCircleFill, &handle);
}

#[test]
fn audit_t03_form_row_clear_icon_font_applies_after_late_override() {
    let (app, entity, handle) = late_override_app(|app| {
        let parent = root(app);
        let theme = theme(app);
        let mut commands = app.world_mut().commands();
        CupertinoFormSection::inset_grouped()
            .text_row(
                CupertinoTextFormFieldRow::new("Name")
                    .text_field(
                        CupertinoTextField::borderless()
                            .placeholder("Jane Doe")
                            .clear_button_mode(CupertinoOverlayVisibilityMode::WhileEditing),
                    )
                    .value("Jane"),
            )
            .spawn(&mut commands, parent, &theme)
    });
    assert_glyph_font(&app, entity, CupertinoIcon::ClearThickCircled, &handle);
}

#[test]
fn audit_t03_form_section_footer_text_can_wrap() {
    let mut app = containment_test_app();
    let footer = "Name uses Required, Email uses the email preset, and Password \
                  uses MinLength(8). Clear a field to see its inline error, \
                  then fix it to restore validity.";
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        CupertinoFormSection::inset_grouped()
            .header("Create account")
            .footer(footer)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let footer_node_entity = descendants(&app, entity)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Text>(*child)
                .is_some_and(|text| text.0.contains("restore validity"))
        })
        .expect("footer text");
    let node = app
        .world()
        .get::<Node>(footer_node_entity)
        .expect("footer node");
    assert!(
        node.width == Val::Percent(100.0) || node.flex_shrink > 0.0,
        "footer text needs a bounded width or shrink allowance to wrap \
         inside the section (flex_shrink={}, width={:?}) — audit T03-1",
        node.flex_shrink,
        node.width,
    );
    let _ = TextColor::default();
}

#[test]
fn audit_t04_toolbar_arrow_geometry_present() {
    let mut app = text_inputs_test_app();
    let parent = root(&mut app);
    let theme = theme(&app);
    let anchor = Rect::from_corners(Vec2::new(120.0, 136.0), Vec2::new(360.0, 154.0));
    let toolbar = {
        let mut commands = app.world_mut().commands();
        CupertinoTextSelectionToolbar::new(anchor)
            .actions(CupertinoTextSelectionActionKind::ALL)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    // The arrow is the 45-degree rotated square beside the bar:
    // side = 7dp * sqrt(2), tip proud of the bar by the 7dp arrow height.
    let arrow = descendants(&app, toolbar)
        .into_iter()
        .find(|child| {
            let (Some(node), Some(transform)) = (
                app.world().get::<Node>(*child),
                app.world().get::<UiTransform>(*child),
            ) else {
                return false;
            };
            let half_diagonal = std::f32::consts::FRAC_1_SQRT_2;
            (transform.rotation.sin - half_diagonal).abs() < 0.01
                && (transform.rotation.cos - half_diagonal).abs() < 0.01
                && node.width == Val::Px(7.0 * std::f32::consts::SQRT_2)
        })
        .expect("rotated toolbar arrow square (audit T04-2)");
    let node = app.world().get::<Node>(arrow).expect("arrow node");
    assert_eq!(node.position_type, bevy::ui::PositionType::Absolute);
}

#[test]
fn audit_t04_autofocus_caret_at_text_boundary() {
    let mut app = text_inputs_test_app();
    let parent = root(&mut app);
    let theme = theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new()
            .value("The quick brown fox jumps over the lazy dog.")
            .border_width(1.0)
            .selection_form_factor(CupertinoTextSelectionFormFactor::Mobile)
            .autofocus(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    app.update();

    let state = app
        .world()
        .get::<CupertinoTextFieldState>(entity)
        .expect("field state");
    assert!(
        state.cursor == 0 || state.cursor == state.grapheme_len(),
        "an untouched autofocused field must park the caret at a text \
         boundary, got cursor {} of {} graphemes (audit T04-3)",
        state.cursor,
        state.grapheme_len(),
    );
}

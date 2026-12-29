//! Found-text WP-29-1 acceptance tests: Cupertino multiline height
//! (TXT-27), real-line caret/handle geometry with empty lines (TXT-28),
//! and runtime single/multiline axis-offset reset (TXT-29).
//!
//! Flutter references: `editable_text.dart:1251-1325` (grow between
//! `minLines` and `maxLines`, overflow past the cap), `:4644-4690`
//! (caret rect from line metrics), `:5590-5623` (selection endpoints),
//! and the `validate()` first-error announcement order in
//! `widgets/form.dart:395-431`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, Display, Node, Val};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoTextField, CupertinoTextFieldCaret, CupertinoTextFieldScrollBinding,
    CupertinoTextFieldSelectionHandle, CupertinoTextFieldStack, CupertinoTextFieldState,
    CupertinoTextFieldValueText, CupertinoTextFormFieldLink, CupertinoTextFormFieldRow,
    CupertinoTextFormFieldRowState, CupertinoTextInputsPlugin, CupertinoValidatorId,
};
use bevy_ui_foundation::{
    AnnounceOverride, AutovalidateMode, MediaQueryData, ScrollAxis, ScrollViewState,
    TextLayoutMetrics,
};

use super::common::{test_app_with_ui, text_inputs_test_app};

const LONG_VALUE: &str = "alpha beta gamma delta epsilon zeta eta theta";

fn ui_app() -> App {
    let mut app = test_app_with_ui();
    app.add_plugins(CupertinoTextInputsPlugin);
    app
}

fn attach_roboto(app: &mut App, value_entity: Entity) {
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    let mut text_font = app
        .world()
        .get::<bevy::text::TextFont>(value_entity)
        .expect("value font")
        .clone();
    text_font.font = bevy::text::FontSource::Handle(font);
    app.world_mut().entity_mut(value_entity).insert(text_font);
}

fn find_marker<M: Component>(app: &mut App, owner: Entity) -> Entity {
    let mut query = app.world_mut().query::<(Entity, &M)>();
    let world = app.world();
    query
        .iter(world)
        .map(|(entity, _)| entity)
        .find(|entity| {
            world
                .entity(*entity)
                .get::<CupertinoTextFieldValueText>()
                .is_some_and(|marker| marker.owner == owner)
                || world
                    .entity(*entity)
                    .get::<CupertinoTextFieldStack>()
                    .is_some_and(|marker| marker.owner == owner)
                || world
                    .entity(*entity)
                    .get::<CupertinoTextFieldCaret>()
                    .is_some_and(|marker| marker.owner == owner)
                || world
                    .entity(*entity)
                    .get::<CupertinoTextFieldSelectionHandle>()
                    .is_some_and(|marker| marker.owner == owner)
        })
        .expect("marked entity")
}

fn value_entity(app: &mut App, owner: Entity) -> Entity {
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoTextFieldValueText)>();
    query
        .iter(app.world())
        .find(|(_, marker)| marker.owner == owner)
        .map(|(entity, _)| entity)
        .expect("value text entity")
}

fn spawn_field(
    app: &mut App,
    value: &str,
    max_lines: Option<usize>,
    min_lines: Option<usize>,
) -> Entity {
    let theme = app
        .world()
        .resource::<bevy_ui_cupertino::foundations::theme::CupertinoThemeData>()
        .clone();
    let field = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(200.0),
                ..Node::default()
            })
            .id();
        CupertinoTextField::new()
            .value(value)
            .max_lines(max_lines)
            .min_lines(min_lines)
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let value_entity = value_entity(app, field);
    attach_roboto(app, value_entity);
    for _ in 0..5 {
        app.update();
    }
    field
}

fn logical_size(app: &App, entity: Entity) -> Vec2 {
    let computed = app
        .world()
        .get::<ComputedNode>(entity)
        .expect("computed node");
    computed.size() * computed.inverse_scale_factor
}

fn metrics_of(app: &mut App, field: Entity) -> TextLayoutMetrics {
    let value = {
        let mut query = app
            .world_mut()
            .query_filtered::<Entity, bevy::ecs::query::With<CupertinoTextFieldValueText>>();
        let world = app.world();
        query
            .iter(world)
            .find(|entity| {
                world
                    .entity(*entity)
                    .get::<CupertinoTextFieldValueText>()
                    .is_some_and(|marker| marker.owner == field)
            })
            .expect("value entity")
    };
    let display = app
        .world()
        .get::<CupertinoTextFieldState>(field)
        .expect("field state")
        .display_text();
    let block = app
        .world()
        .get::<bevy::text::ComputedTextBlock>(value)
        .expect("shaped block");
    TextLayoutMetrics::from_computed_text_block(block, &display).expect("metrics")
}

fn focus(app: &mut App, field: Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);
    app.update();
    app.update();
}

fn stack_entity(app: &mut App, owner: Entity) -> Entity {
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoTextFieldStack)>();
    query
        .iter(app.world())
        .find(|(_, marker)| marker.owner == owner)
        .map(|(entity, _)| entity)
        .expect("stack")
}

fn scroll_view(app: &App, owner: Entity) -> Entity {
    app.world()
        .get::<CupertinoTextFieldScrollBinding>(owner)
        .expect("scroll binding")
        .scroll_view
}

fn line_height_of(app: &mut App, field: Entity) -> f32 {
    metrics_of(app, field).lines()[0].height
}

#[test]
fn multiline_height_grows_between_min_lines_and_max_lines() {
    // TXT-27 / Flutter `editable_text.dart:1251-1325`: regular
    // multiline fields grow with their content up to `maxLines` and
    // never below `minLines`. A 17 pt body at 1.2 line height = 20.4,
    // plus the 7 dp padding on both sides.
    let line_height = 17.0_f32 * 1.2;
    // Effective insets are the authored 14 less the 1dp border (at
    // this app's scale factor 1.0).
    let padding = 12.0_f32;
    let cases: [(&str, Option<usize>, Option<usize>, f32, bool); 4] = [
        ("one", None, None, 1.0, false),
        ("one\ntwo", None, None, 2.0, false),
        ("one\ntwo\nthree\nfour\nfive", Some(3), None, 3.0, true),
        ("one", Some(4), Some(2), 2.0, false),
    ];
    for (value, max_lines, min_lines, visible_lines, capped) in cases {
        let mut app = ui_app();
        let field = spawn_field(&mut app, value, max_lines, min_lines);
        let stack = stack_entity(&mut app, field);
        let scroll = scroll_view(&app, field);
        let expected = visible_lines.mul_add(line_height, padding);
        let stack_height = logical_size(&app, stack).y;
        let viewport_height = logical_size(&app, scroll).y;
        assert!(
            (stack_height - expected).abs() < 0.75,
            "stack height {stack_height} vs {expected} for {value:?} max {max_lines:?} min {min_lines:?}"
        );
        assert!(
            (viewport_height - expected).abs() < 0.75,
            "viewport height {viewport_height} vs {expected} for {value:?} max {max_lines:?} min {min_lines:?}"
        );
        let node = app.world().get::<Node>(scroll).expect("scroll node");
        if capped {
            assert!(
                node.max_height != Val::Auto,
                "max_lines caps the viewport at three rows"
            );
        }
    }
}

#[test]
fn empty_lines_keep_real_caret_and_handle_geometry() {
    // TXT-28 / Flutter `editable_text.dart:4644-4690,5590-5623`:
    // "a\n\nb" has three visual lines, so the caret/selection on line
    // index 2 sit two line heights down (not one compressed line).
    let mut app = ui_app();
    let field = spawn_field(&mut app, "a\n\nb", None, None);
    let line_height = line_height_of(&mut app, field);
    assert!(line_height > 10.0, "fixture has a real shaped line height");
    focus(&mut app, field);
    {
        let mut state = app
            .world_mut()
            .get_mut::<CupertinoTextFieldState>(field)
            .expect("field state");
        state.set_selection(1, 3);
    }
    for _ in 0..3 {
        app.update();
    }
    let padding = bevy_ui_cupertino::components::text_inputs::TEXT_FIELD_PADDING_DP;
    let metrics = metrics_of(&mut app, field);
    assert_eq!(
        metrics.line_count(),
        3,
        "\\\"a\\\\n\\\\nb\\\" has three lines"
    );
    let third_line = &metrics.lines()[2];
    let first_line = &metrics.lines()[0];
    assert!(
        third_line.top - first_line.top >= 1.5 * line_height,
        "the empty middle line occupies a full line (line 2 top {} vs line height {line_height})",
        third_line.top
    );

    let caret = find_marker::<CupertinoTextFieldCaret>(&mut app, field);
    let caret_node = app.world().get::<Node>(caret).expect("caret node");
    // Effective top inset (authored 7 - 1 border) plus the caret
    // centering offset ((line - (line + 2)) / 2 = -1).
    let expected_caret_top = padding - 1.0 - 1.0 + third_line.top;
    match caret_node.top {
        Val::Px(top) => assert!(
            (top - expected_caret_top).abs() < 0.5,
            "caret top {top} vs {expected_caret_top} (empty line counted)"
        ),
        other => panic!("caret top must be px, got {other:?}"),
    }

    let mut handles = app
        .world_mut()
        .query::<(&CupertinoTextFieldSelectionHandle, &Node)>();
    let mut start_top = None;
    let mut end_top = None;
    let mut handle_height = 0.0;
    for (handle, node) in handles.iter(app.world()) {
        if handle.owner != field {
            continue;
        }
        assert_eq!(node.display, Display::Flex);
        let Val::Px(top) = node.top else {
            panic!("handle top must be px");
        };
        match handle.side {
            bevy_ui_foundation::SelectionHandleSide::Start => start_top = Some(top),
            bevy_ui_foundation::SelectionHandleSide::End => end_top = Some(top),
            _ => {}
        }
        if let Val::Px(height) = node.height {
            handle_height = height;
        }
    }
    let start_top = start_top.expect("start handle positioned");
    let end_top = end_top.expect("end handle positioned");
    // Start endpoint is the bottom of line 0 (padding + first line
    // bottom); the left handle anchors at its box bottom (top =
    // endpoint - height).
    let expected_start_top = padding - 1.0 + first_line.top + first_line.height - handle_height;
    assert!(
        (start_top - expected_start_top).abs() < 0.5,
        "start handle top {start_top} vs {expected_start_top}"
    );
    // End endpoint is the bottom of line 2; the right handle anchors
    // one line height below its top (Flutter `boxes.bottom` endpoint).
    let expected_end_top = padding - 1.0 + third_line.top + third_line.height - third_line.height;
    assert!(
        (end_top - expected_end_top).abs() < 0.5,
        "end handle top {end_top} vs {expected_end_top} (empty line counted)"
    );
    // The two endpoints are two lines apart, one of them empty, so
    // the end handle sits well below the start handle (not compressed
    // into one line).
    assert!(
        end_top > start_top + handle_height,
        "empty line separates the selection endpoints (start {start_top}, end {end_top})"
    );
}

fn scroll_state(app: &App, field: Entity) -> (ScrollAxis, Vec2, Vec2, Vec2) {
    let scroll = scroll_view(app, field);
    let state = app
        .world()
        .get::<ScrollViewState>(scroll)
        .expect("scroll state");
    (
        state.axis,
        state.offset,
        state.viewport_extent,
        state.content_extent,
    )
}

#[test]
fn runtime_max_lines_flip_resets_the_cross_axis_offset_both_ways() {
    // TXT-29 / Flutter rebuilds the Scrollable/Viewport on a
    // single-line <-> multiline change (`editable_text.dart:1251-1304`):
    // no stale horizontal offset survives into multiline and no stale
    // vertical offset survives into single-line, and the wrapper
    // relaxes/reapplies its cap/overflow axis.
    let mut app = ui_app();
    let field = spawn_field(&mut app, &LONG_VALUE.repeat(2), Some(1), None);
    let value = value_entity(&mut app, field);
    focus(&mut app, field);
    let max_cursor = app
        .world()
        .get::<CupertinoTextFieldState>(field)
        .expect("field state")
        .grapheme_len();
    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(field)
        .expect("field state")
        .set_cursor(max_cursor);
    for _ in 0..3 {
        app.update();
    }
    let (axis, offset, _, _) = scroll_state(&app, field);
    assert_eq!(axis, ScrollAxis::Horizontal);
    assert!(offset.x > 0.0, "precondition: single-line scrolled x");

    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(field)
        .expect("field state")
        .max_lines = Some(3);
    for _ in 0..5 {
        app.update();
    }
    let scroll = scroll_view(&app, field);
    let (axis, offset, viewport, content) = scroll_state(&app, field);
    assert_eq!(axis, ScrollAxis::Vertical, "single -> multiline flips axis");
    assert_eq!(offset.x, 0.0, "stale horizontal offset resets");
    assert_eq!(
        app.world()
            .get::<bevy::ui::ScrollPosition>(scroll)
            .expect("scroll position")
            .0
            .x,
        0.0
    );
    assert_eq!(viewport.x, 0.0);
    assert_eq!(content.x, 0.0);
    let node = app.world().get::<Node>(scroll).expect("scroll node");
    assert!(node.max_height != Val::Auto, "multiline cap restored");
    assert_eq!(node.overflow, ScrollAxis::Vertical.overflow());
    assert_eq!(
        app.world()
            .get::<bevy::text::TextLayout>(value)
            .expect("value layout")
            .linebreak,
        bevy::text::LineBreak::WordBoundary
    );

    // Multiline -> single-line: the vertical viewport was scrolled by
    // the caret reveal; the flip resets y and restores horizontal shape.
    for _ in 0..3 {
        app.update();
    }
    let (_, offset, _, _) = scroll_state(&app, field);
    assert!(
        offset.y > 0.0,
        "precondition: multiline content overflowed and revealed vertically"
    );
    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(field)
        .expect("field state")
        .max_lines = Some(1);
    for _ in 0..5 {
        app.update();
    }
    let (axis, offset, viewport, content) = scroll_state(&app, field);
    assert_eq!(
        axis,
        ScrollAxis::Horizontal,
        "multiline -> single flips axis"
    );
    assert_eq!(offset.y, 0.0, "stale vertical offset resets");
    assert_eq!(viewport.y, 0.0);
    assert_eq!(content.y, 0.0);
    let node = app.world().get::<Node>(scroll).expect("scroll node");
    assert_eq!(node.max_height, Val::Auto, "single-line removes the cap");
    assert_eq!(node.overflow, ScrollAxis::Horizontal.overflow());
    assert_eq!(
        app.world()
            .get::<bevy::text::TextLayout>(value)
            .expect("value layout")
            .linebreak,
        bevy::text::LineBreak::NoWrap
    );
}

#[test]
fn form_row_first_error_is_the_first_row_in_form_order_across_all_rows() {
    // TXT-09 rest / Flutter `FormState._validate` walks the registered
    // fields in form order (`form.dart:395-431`): when a later row
    // newly errors while an earlier row is already invalid, the
    // announcement is still the earlier row's error, not the changed
    // row's.
    let mut app = text_inputs_test_app();
    app.insert_resource(MediaQueryData::default().with_supports_announce(true));
    let theme = app
        .world()
        .resource::<bevy_ui_cupertino::foundations::theme::CupertinoThemeData>()
        .clone();
    let spawn_row = |app: &mut App, label: &'static str| {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let row = CupertinoTextFormFieldRow::new(label)
            .validator(CupertinoValidatorId::Required)
            .autovalidate_mode(AutovalidateMode::Always)
            .spawn(&mut commands, parent, &theme);
        app.world_mut().flush();
        row
    };
    let first_row = spawn_row(&mut app, "First");
    for _ in 0..3 {
        app.update();
    }
    let first_field = find_form_field(&mut app, first_row);
    assert!(
        app.world().get::<AnnounceOverride>(first_field).is_some(),
        "first row announces its error"
    );

    let second_row = spawn_row(&mut app, "Second");
    for _ in 0..3 {
        app.update();
    }
    let second_field = find_form_field(&mut app, second_row);
    assert_eq!(
        app.world()
            .get::<CupertinoTextFormFieldRowState>(second_row)
            .expect("second state")
            .error
            .as_deref(),
        Some("Required")
    );
    assert!(
        app.world().get::<AnnounceOverride>(second_field).is_none(),
        "the later row's new error does not outrank the form's first error"
    );
    assert_eq!(
        app.world()
            .get::<AnnounceOverride>(first_field)
            .expect("first row keeps the announcement")
            .message,
        "Required"
    );
}

fn find_form_field(app: &mut App, row: Entity) -> Entity {
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoTextFormFieldLink)>();
    query
        .iter(app.world())
        .find(|(_, link)| link.row == row)
        .map(|(entity, _)| entity)
        .expect("row field")
}

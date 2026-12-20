//! Found-text WP-29-1 Material 3 acceptance tests: runtime
//! `max_lines` axis-flip scroll-offset reset (TXT-29) and the first
//! error announced in form/spawn order across all existing errors
//! (TXT-09 rest).
//!
//! Flutter references: `editable_text.dart:1251-1304` (single/multiline
//! rebuild resets the scrollable) and `widgets/form.dart:395-431`
//! (first error of the form field order, supportsAnnounce gate, iOS
//! one-second delay).

use super::common::{field_state, settle, spawn_ui, test_app, test_app_with_ui};
use super::{find_marked, focus};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input_focus::FocusCause;
use bevy::math::Vec2;
use bevy::text::{LineBreak, TextFont};
use bevy::ui::{Node, ScrollPosition, Val};
use bevy_ui_foundation::{
    AnnounceOverride, AutovalidateMode, MediaQueryData, ScrollAxis, ScrollViewState,
};
use bevy_ui_material::components::text_inputs::{
    Md3TextField, Md3TextFieldState, Md3TextFieldValueScrollView, Md3TextFieldValueText,
    Md3TextFormField,
};

const LONG_VALUE: &str = "alpha beta gamma delta epsilon zeta eta theta";

fn attach_font(app: &mut App, entity: Entity) {
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    let mut text_font = app
        .world()
        .get::<TextFont>(entity)
        .expect("font component")
        .clone();
    text_font.font = bevy::text::FontSource::Handle(font);
    app.world_mut().entity_mut(entity).insert(text_font);
}

fn shaped_field(app: &mut App, value: &str, max_lines: usize) -> Entity {
    let theme = app.world().resource::<bevy_ui_material::Md3Theme>().clone();
    let field = {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(200.0),
                ..Node::default()
            })
            .id();
        let mut spawned = Entity::PLACEHOLDER;
        commands.entity(parent).with_children(|child| {
            spawned = Md3TextField::new("Notes")
                .value(value)
                .max_lines(max_lines)
                .spawn(child, &theme);
        });
        spawned
    };
    app.world_mut().flush();
    app.world_mut()
        .entity_mut(field)
        .get_mut::<Node>()
        .expect("field node")
        .width = Val::Px(200.0);
    let value_entity = find_marked::<Md3TextFieldValueText>(app, field).expect("value text");
    attach_font(app, value_entity);
    for _ in 0..5 {
        app.update();
    }
    field
}

fn scroll_state(app: &App, field: Entity) -> (ScrollAxis, Vec2, Vec2, Vec2) {
    let scroll = find_marked::<Md3TextFieldValueScrollView>(app, field).expect("scroll view");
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

fn set_max_lines(app: &mut App, field: Entity, max_lines: usize) {
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .max_lines = max_lines;
}

#[test]
fn runtime_max_lines_flip_resets_the_cross_axis_offset_both_ways() {
    let mut app = test_app_with_ui();
    let field = shaped_field(&mut app, &LONG_VALUE.repeat(2), 1);
    let scroll = find_marked::<Md3TextFieldValueScrollView>(&app, field).expect("scroll view");
    assert_eq!(scroll_state(&app, field).0, ScrollAxis::Horizontal);
    focus(&mut app, field, FocusCause::Navigated);
    settle(&mut app);
    let value_len = field_state(&app, field).value.len();
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_cursor(value_len);
    settle(&mut app);
    settle(&mut app);
    let (axis, offset, _, _) = scroll_state(&app, field);
    assert_eq!(axis, ScrollAxis::Horizontal);
    assert!(offset.x > 0.0, "precondition: single-line scrolled x");

    set_max_lines(&mut app, field, 3);
    for _ in 0..5 {
        app.update();
    }
    let (axis, offset, viewport, content) = scroll_state(&app, field);
    assert_eq!(axis, ScrollAxis::Vertical, "single -> multiline flips axis");
    assert_eq!(offset.x, 0.0, "stale horizontal offset resets");
    assert_eq!(
        app.world()
            .get::<ScrollPosition>(scroll)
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
    let value_entity = find_marked::<Md3TextFieldValueText>(&app, field).expect("value text");
    assert_eq!(
        app.world()
            .get::<bevy::text::TextLayout>(value_entity)
            .expect("value layout")
            .linebreak,
        LineBreak::WordBoundary
    );
    for _ in 0..3 {
        app.update();
    }
    let (_, offset, _, _) = scroll_state(&app, field);
    assert!(
        offset.y > 0.0,
        "precondition: multiline content revealed vertically"
    );

    set_max_lines(&mut app, field, 1);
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
            .get::<bevy::text::TextLayout>(value_entity)
            .expect("value layout")
            .linebreak,
        LineBreak::NoWrap
    );
}

fn required_validator(value: &str) -> Option<String> {
    value.is_empty().then(|| "Required".to_owned())
}

#[test]
fn text_form_first_error_is_the_first_field_in_form_order_across_all_fields() {
    // TXT-09 rest: an earlier field that is already invalid keeps the
    // form's first-error announcement when a later field newly errors.
    let mut app = test_app();
    app.insert_resource(MediaQueryData::default().with_supports_announce(true));
    let first = spawn_ui(&mut app, |parent, theme| {
        Md3TextFormField::new("First")
            .validator(required_validator)
            .autovalidate(AutovalidateMode::Always)
            .spawn(parent, theme)
    });
    settle(&mut app);
    assert_eq!(field_state(&app, first).error_text, "Required");
    assert!(
        app.world().get::<AnnounceOverride>(first).is_some(),
        "first field announces its error"
    );

    let second = spawn_ui(&mut app, |parent, theme| {
        Md3TextFormField::new("Second")
            .validator(required_validator)
            .autovalidate(AutovalidateMode::Always)
            .spawn(parent, theme)
    });
    settle(&mut app);
    assert_eq!(field_state(&app, second).error_text, "Required");
    assert!(
        app.world().get::<AnnounceOverride>(second).is_none(),
        "a later field's new error does not outrank the first form error"
    );
    assert_eq!(
        app.world()
            .get::<AnnounceOverride>(first)
            .expect("first field keeps the announcement")
            .message,
        "Required"
    );
}

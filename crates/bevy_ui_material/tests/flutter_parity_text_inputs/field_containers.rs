use super::common::{
    children_of, component, find_text, settle, spawn_ui, test_app, text_field_container, tick,
    type_text,
};

use super::{EPSILON, focus};

use bevy::app::App;
use bevy::color::Color;
use std::time::Duration;

use bevy::ecs::entity::Entity;

use bevy::text::{FontSize, TextFont};

use bevy::ui::{
    BackgroundColor, BorderColor, BorderRadius, FlexDirection, JustifyContent, Node, UiRect, Val,
};
use bevy_ui_material::components::text_inputs::{
    Md3TextField, Md3TextFieldState, Md3TextFieldVariant,
};

use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};

use bevy_ui_material::{
    Md3Disabled, Md3InteractionState, Md3Theme, SemanticToken, ThemeBackgroundColor,
    ThemeBorderColor, ThemeTextColor,
};

/// Returns the pixel font size of a text entity.
fn font_px(app: &App, entity: Entity) -> f32 {
    match component::<TextFont>(app, entity).font_size {
        FontSize::Px(px) => px,
        _ => panic!("expected a pixel font size"),
    }
}

/// Returns the footer row that holds supporting text and counter.
/// B25-01: the footer is a sibling below the decorated container
/// under the field's column wrapper, not a direct child of the
/// field entity.
fn footer_row(app: &App, root: Entity) -> Entity {
    let wrapper = children_of(app, root)
        .into_iter()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<Node>()
                .is_some_and(|node| {
                    node.flex_direction == FlexDirection::Column
                        && node.width == Val::Percent(100.0)
                })
        })
        .expect("text field wrapper row");
    children_of(app, wrapper)
        .into_iter()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<Node>()
                .is_some_and(|node| {
                    node.flex_direction == FlexDirection::Row && node.width == Val::Percent(100.0)
                })
        })
        .expect("footer row")
}

/// Filled M3 text field: 56 dp container on `surfaceContainerHighest`, 4 dp
/// top radii, and a 1 dp bottom indicator in `onSurfaceVariant`.
///
/// Ports `test/text_field_test.dart` ("TextField has consistent size") and the
/// M3 filled defaults in `test/input_decorator_test.dart`.
#[test]
fn filled_text_field_container_matches_flutter_defaults() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email").spawn(parent, theme)
    });
    settle(&mut app);

    let node = component::<Node>(&app, field);
    assert_eq!(node.min_height, Val::Px(56.0));
    // B25-01: padding/border/radius/fill paint on the decorated
    // container child; the wrapper keeps the height constraint.
    let container = text_field_container(&app, field);
    let shell = component::<Node>(&app, container);
    // WP-4/T2: Flutter M3 filled padding table (12, 8, 12, 8) measured
    // from the outer edge; Bevy's padding box starts inside the
    // border, so the bottom gives back the focused 2 dp indicator.
    assert_eq!(
        shell.padding,
        UiRect::new(Val::Px(12.0), Val::Px(12.0), Val::Px(8.0), Val::Px(6.0))
    );
    assert_eq!(shell.border, UiRect::bottom(Val::Px(1.0)));
    assert_eq!(shell.border_radius, BorderRadius::px(4.0, 4.0, 0.0, 0.0));
    assert_eq!(
        component::<ThemeBackgroundColor>(&app, container).0,
        SemanticToken::SurfaceContainerHighest
    );
    assert_eq!(
        component::<BackgroundColor>(&app, container).0,
        scheme.surface_container_highest
    );
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.on_surface_variant)
    );
}

/// Outlined M3 text field: transparent container, 1 dp outline on all sides,
/// and 4 dp radii on all four corners.
///
/// Ports the `OutlineInputBorder` defaults in `lib/src/input_border.dart` and
/// the outlined group in `test/input_decorator_test.dart`.
#[test]
fn outlined_text_field_container_matches_flutter_defaults() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email")
            .variant(Md3TextFieldVariant::Outlined)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let node = component::<Node>(&app, field);
    assert_eq!(node.min_height, Val::Px(56.0));
    let container = text_field_container(&app, field);
    let shell = component::<Node>(&app, container);
    assert_eq!(
        shell.border,
        UiRect::new(Val::Px(1.0), Val::Px(1.0), Val::Px(1.0), Val::Px(1.0))
    );
    assert_eq!(shell.border_radius, BorderRadius::all(Val::Px(4.0)));
    assert_eq!(component::<BackgroundColor>(&app, container).0, Color::NONE);
    assert!(
        app.world()
            .entity(container)
            .get::<ThemeBackgroundColor>()
            .is_none()
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::Outline
    );
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.outline)
    );
}

/// Focusing doubles the border to 2 dp and switches it to `primary`; blurring
/// restores the 1 dp enabled border.
///
/// Ports `test/input_decorator_test.dart` ("label and input horizontal
/// positions are M3 compliant" focus group) and `_InputDecoratorDefaultsM3`.
#[test]
fn focus_switches_border_to_two_dp_primary() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let filled = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    let outlined = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .variant(Md3TextFieldVariant::Outlined)
            .spawn(parent, theme)
    });
    settle(&mut app);

    focus(&mut app, filled);
    tick(&mut app, Duration::from_millis(167));
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, filled)).border,
        UiRect::bottom(Val::Px(2.0))
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, filled).0,
        SemanticToken::Primary
    );
    assert_eq!(
        component::<BorderColor>(&app, filled),
        BorderColor::all(scheme.primary)
    );

    focus(&mut app, outlined);
    tick(&mut app, Duration::from_millis(167));
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, outlined)).border,
        UiRect::new(Val::Px(2.0), Val::Px(2.0), Val::Px(2.0), Val::Px(2.0))
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, outlined).0,
        SemanticToken::Primary
    );
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, filled)).border,
        UiRect::bottom(Val::Px(1.0)),
        "blur restores the filled indicator"
    );
}

/// An error wins over focus: 2 dp border in `error`, matching Flutter's
/// `focusedErrorBorder`, and the message renders in the error colour.
///
/// Ports `test/input_decorator_test.dart` ("Error and counter are correctly
/// styled") for the focused error state.
#[test]
fn focused_error_border_uses_two_dp_error() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email")
            .variant(Md3TextFieldVariant::Outlined)
            .error_text("Required")
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field);
    tick(&mut app, Duration::from_millis(167));

    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::new(Val::Px(2.0), Val::Px(2.0), Val::Px(2.0), Val::Px(2.0))
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::Error
    );
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.error)
    );
    let message = find_text(&app, field, "Required").expect("error message");
    assert_eq!(
        component::<ThemeTextColor>(&app, message).0,
        SemanticToken::Error
    );
    assert!((font_px(&app, message) - 12.0).abs() < EPSILON);
}

/// `errorText` trumps `helperText` while the character counter stays visible,
/// exactly as Flutter's "Error and counter are visible, helper is not visible".
///
/// Ports `test/text_field_test.dart` ("TextField errorText trumps helperText")
/// and `test/input_decorator_test.dart` (same-named error group).
#[test]
fn error_text_replaces_helper_and_keeps_counter() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email")
            .supporting_text("Helper")
            .error_text("Error")
            .max_chars(8)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert!(find_text(&app, field, "Error").is_some());
    assert!(find_text(&app, field, "Helper").is_none());
    assert!(find_text(&app, field, "0/8").is_some());
    let message = find_text(&app, field, "Error").expect("error message");
    assert_eq!(
        component::<ThemeTextColor>(&app, message).0,
        SemanticToken::Error
    );
}

/// Helper text is `bodySmall` (12 sp) in `onSurfaceVariant` and shares a row
/// with the right-aligned counter.
///
/// Ports `test/input_decorator_test.dart` ("Helper and counter are correctly
/// positioned" / "correctly styled") for the enabled filled field.
#[test]
fn helper_text_style_and_footer_position_match_flutter() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .supporting_text("Required")
            .max_chars(12)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let helper = find_text(&app, field, "Required").expect("helper text");
    assert!((font_px(&app, helper) - 12.0).abs() < EPSILON);
    assert_eq!(
        component::<ThemeTextColor>(&app, helper).0,
        SemanticToken::OnSurfaceVariant
    );
    let row = footer_row(&app, field);
    assert_eq!(
        component::<Node>(&app, row).justify_content,
        JustifyContent::SpaceBetween
    );
}

/// The counter is `current/max`, defaults to `0/max`, and sits at the end of
/// the footer when no helper text exists.
///
/// Ports `test/input_decorator_test.dart` ("InputDecorator counter text,
/// widget, and null").
#[test]
fn counter_text_format_and_alignment_match_flutter() {
    let empty = Md3TextField::new("Code").build();
    assert_eq!(empty.counter_text(), None);

    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code").max_chars(10).spawn(parent, theme)
    });
    settle(&mut app);

    let state = component::<Md3TextFieldState>(&app, field);
    assert_eq!(state.counter_text().as_deref(), Some("0/10"));
    let counter = find_text(&app, field, "0/10").expect("counter text");
    assert!((font_px(&app, counter) - 12.0).abs() < EPSILON);
    let row = footer_row(&app, field);
    // B25-05: the (empty) supporting node always spawns, so the row
    // distributes supporting/counter with `SpaceBetween` and the
    // counter stays the trailing (last) footer child at the end.
    assert_eq!(
        component::<Node>(&app, row).justify_content,
        JustifyContent::SpaceBetween
    );
    assert_eq!(children_of(&app, row).last(), Some(&counter));
}

/// The empty field shows the hint in `onSurfaceVariant`; once text exists the
/// hint disappears and the value uses `onSurface`.
///
/// Ports `test/text_field_test.dart` ("TextField with default hintStyle").
#[test]
fn placeholder_hint_style_matches_flutter() {
    let mut app = test_app();
    let empty = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email")
            .placeholder("you@example.com")
            .spawn(parent, theme)
    });
    settle(&mut app);

    let hint = find_text(&app, empty, "you@example.com").expect("hint text");
    assert!((font_px(&app, hint) - 16.0).abs() < EPSILON);
    assert_eq!(
        component::<ThemeTextColor>(&app, hint).0,
        SemanticToken::OnSurfaceVariant
    );

    let filled = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email")
            .value("a@b")
            .placeholder("you@example.com")
            .spawn(parent, theme)
    });
    settle(&mut app);
    assert!(find_text(&app, filled, "you@example.com").is_none());
    let value = find_text(&app, filled, "a@b").expect("value text");
    assert_eq!(
        component::<ThemeTextColor>(&app, value).0,
        SemanticToken::OnSurface
    );
}

/// Semantics expose a `textInput` role with the label as the accessible name
/// and the live value as `valueText`.
///
/// Ports the semantics assertions in `test/text_field_test.dart`
/// ("multiple text fields with prefix and suffix have correct semantics
/// order") and `test/text_field_focus_test.dart`.
#[test]
fn semantics_expose_label_and_live_value() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email").value("a@b").spawn(parent, theme)
    });
    settle(&mut app);

    let meta = component::<Md3A11yMeta>(&app, field);
    assert_eq!(meta.role, Md3A11yRole::TextInput);
    assert_eq!(meta.label.as_deref(), Some("Email"));
    assert_eq!(meta.value_text.as_deref(), Some("a@b"));
    assert!(!meta.disabled);

    {
        let mut entity = app.world_mut().entity_mut(field);
        let mut state = entity.get_mut::<Md3TextFieldState>().expect("field state");
        assert!(state.insert_char(field, 'c').is_some());
    }
    app.update();

    let meta = component::<Md3A11yMeta>(&app, field);
    assert_eq!(meta.value_text.as_deref(), Some("a@bc"));
}

/// A disabled field is marked disabled and refuses keyboard edits.
///
/// Ports the `enabled: false` group in `test/input_decorator_test.dart` and
/// `test/text_form_field_test.dart` ("Disabled field hides helper and counter").
#[test]
fn disabled_field_is_marked_and_ignores_typing() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Locked")
            .disabled(true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert!(app.world().entity(field).get::<Md3Disabled>().is_some());
    assert!(component::<Md3A11yMeta>(&app, field).disabled);
    assert!(component::<Md3InteractionState>(&app, field).disabled);

    focus(&mut app, field);
    type_text(&mut app, "a");
    assert_eq!(component::<Md3TextFieldState>(&app, field).value, "");
}

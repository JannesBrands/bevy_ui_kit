use super::common::{component, find_text, settle, spawn_ui, test_app, text_field_container};

use super::{EPSILON, focus};

use bevy::app::App;
use bevy::color::Alpha;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;

use bevy::ui::{BackgroundColor, BorderColor, FlexDirection, Node, UiRect, Val};

use bevy_ui_material::components::text_inputs::{Md3TextField, Md3TextFieldVariant};

use bevy_ui_material::foundations::state_layer::srgb_matched_alpha;
use bevy_ui_material::{Md3Theme, SemanticToken, ThemeBorderColor, ThemeTextColor};

/// The floating label turns `primary` while focused, as the M3 defaults resolve
/// `labelStyle` with the focused state.
///
/// Ports `test/input_decorator_test.dart` ("label text has correct color when
/// focused").
#[test]
fn floating_label_uses_primary_while_focused() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email").value("a@b").spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field);

    let label = find_text(&app, field, "Email").expect("label");
    assert_eq!(
        component::<ThemeTextColor>(&app, label).0,
        SemanticToken::Primary
    );
}

/// Prefix and suffix text render next to a non-empty value and are hidden for
/// an empty field.
///
/// Ports `test/text_field_test.dart` ("TextField prefix and suffix appear
/// correctly with label text") and `test/input_decorator_test.dart` ("Prefix
/// and suffix are not visible when decorator is empty").
#[test]
fn prefix_and_suffix_are_rendered_with_content() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Weight")
            .value("12")
            .prefix("kg")
            .suffix("cm")
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert!(find_text(&app, field, "kg").is_some(), "prefix text");
    assert!(find_text(&app, field, "cm").is_some(), "suffix text");
}

/// The counter keeps `onSurfaceVariant` even when the error text turns
/// `error`, matching Flutter's `counterStyle` resolution.
///
/// Ports `test/input_decorator_test.dart` ("Error and counter are correctly
/// styled").
#[test]
fn counter_keeps_on_surface_variant_in_error_state() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .error_text("Error")
            .max_chars(6)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let counter = find_text(&app, field, "0/6").expect("counter");
    assert_eq!(
        component::<ThemeTextColor>(&app, counter).0,
        SemanticToken::OnSurfaceVariant
    );
}

/// Disabled fields ditch the enabled fill and indicator colours; Flutter uses
/// `onSurface` at 4 % for the fill and 38 % for the active indicator.
///
/// Ports the disabled group in `test/input_decorator_test.dart`.
///
/// The disabled border deliberately has no [`ThemeBorderColor`] mirror: the
/// token path only carries opaque role colours, so the 38 % alpha would be
/// reset by `sync_theme_colors_system`. The test therefore checks the resolved
/// [`BorderColor`] instead of the old opaque token binding.
#[test]
fn disabled_field_uses_disabled_colors() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Locked")
            .disabled(true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    // B25-01: the fill paints on the decorated container child.
    let fill = component::<BackgroundColor>(&app, text_field_container(&app, field)).0;
    assert!(
        (fill.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.04)).abs()
            < EPSILON,
        "fill alpha"
    );
    assert_eq!(
        fill.to_srgba().red,
        scheme.on_surface.to_srgba().red,
        "disabled fill is onSurface at 4 %, not surfaceContainerHighest"
    );
    let border = component::<BorderColor>(&app, field).top;
    assert!(
        (border.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.38)).abs()
            < EPSILON,
        "disabled indicator is onSurface at 38 %"
    );
    assert_eq!(border.to_srgba().red, scheme.on_surface.to_srgba().red);
    assert!(
        app.world().get::<ThemeBorderColor>(field).is_none(),
        "the alpha tint must not be replaced by the opaque token mirror"
    );
}

/// An empty `errorText` still enables the error decoration in Flutter (it
/// reserves height without showing a message).
///
/// Ports `test/text_field_test.dart` ("errorText empty string").
#[test]
fn empty_error_text_still_enables_error_decoration() {
    let field = Md3TextField::new("Email").error_text("").build();
    assert!(field.is_error());
}

/// WP-1/T4: an empty error with `error_decoration` reserves the footer
/// row height at spawn (Flutter `input_decorator.dart:378-386`): the
/// `bodySmall` line box, `12 * 1.33 = 15.96` dp
/// (`typography.dart:2111`).
#[test]
fn empty_error_reserves_footer_row() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email")
            .error_text("")
            .spawn(parent, theme)
    });
    settle(&mut app);
    let mut found = false;
    let mut stack = vec![field];
    while let Some(entity) = stack.pop() {
        let world = app.world();
        if let Some(node) = world.entity(entity).get::<Node>()
            && let Val::Px(height) = node.min_height
            && (height - 15.96).abs() < EPSILON
        {
            found = true;
        }
        if let Some(children) = world.entity(entity).get::<Children>() {
            stack.extend(children.iter().copied());
        }
    }
    assert!(
        found,
        "empty error must reserve the 15.96 dp bodySmall footer row"
    );
}

/// Returns the first descendant carrying `T`.
fn find_component<T: Component>(app: &App, root: Entity) -> Option<Entity> {
    let world = app.world();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(children) = world.entity(entity).get::<Children>() {
            for child in children.iter().copied() {
                if world.entity(child).get::<T>().is_some() {
                    return Some(child);
                }
                stack.push(child);
            }
        }
    }
    None
}

/// The field lays out the floating label, value line, and footer at fixed
/// heights: an 18 dp label row, a 20 dp input line, and a 19.96 dp
/// helper/counter area (4 dp `subtextGap` + 15.96 dp `bodySmall` line).
///
/// The centres of the rows are those of Flutter's M3 filled field with
/// `contentPadding` 8, a `floatingLabelHeight` of `4 + 0.75 * 16`, and an
/// input line of 24 dp (`runtime_text_inputs/filled_layout.rs`).
#[test]
fn field_rows_match_the_flutter_floating_label_layout() {
    let mut app = test_app();
    let filled = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email")
            .value("ada@example.com")
            .supporting_text("We will never share it")
            .spawn(parent, theme)
    });
    let outlined = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email")
            .variant(Md3TextFieldVariant::Outlined)
            .value("ada@example.com")
            .spawn(parent, theme)
    });
    settle(&mut app);

    let label = find_component::<bevy_ui_material::components::text_inputs::Md3TextFieldLabelText>(
        &app, filled,
    )
    .expect("label row");
    match component::<Node>(&app, label).height {
        Val::Px(height) => assert!((height - 16.0).abs() < EPSILON),
        other => panic!("label height is {other:?}"),
    }
    let value = find_component::<bevy_ui_material::components::text_inputs::Md3TextFieldValueText>(
        &app, filled,
    )
    .expect("value row");
    // Found-text WP-7/T29: a single-line value sits inside its
    // horizontal scroll view, so walk up to the content row (the
    // first ancestor with the 24px value-row min-height).
    let mut value_row = app
        .world()
        .entity(value)
        .get::<bevy::ecs::hierarchy::ChildOf>()
        .expect("value row parent")
        .parent();
    for _ in 0..4 {
        if component::<Node>(&app, value_row).min_height == Val::Px(24.0) {
            break;
        }
        value_row = app
            .world()
            .entity(value_row)
            .get::<bevy::ecs::hierarchy::ChildOf>()
            .expect("value row ancestor")
            .parent();
    }
    match component::<Node>(&app, value_row).min_height {
        Val::Px(height) => assert!((height - 24.0).abs() < EPSILON),
        other => panic!("value min-height is {other:?}"),
    }
    assert_eq!(
        component::<Node>(&app, value_row).flex_direction,
        FlexDirection::Row
    );

    // WP-4/T2: Flutter M3 padding tables per variant (on the
    // decorated container children, B25-01).
    // Outlined: 20 dp + 12 dp, split evenly because Flutter centres the
    // text in the box (`input_decorator.dart:1156-1175`).
    // Vertical sides give back the focused 2 dp borders (Flutter
    // measures padding from the outer edge, border inside).
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, outlined)).padding,
        UiRect::new(Val::Px(12.0), Val::Px(12.0), Val::Px(14.0), Val::Px(14.0))
    );
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, filled)).padding,
        UiRect::new(Val::Px(12.0), Val::Px(12.0), Val::Px(8.0), Val::Px(6.0))
    );
}

//! md-inputs WP-4 acceptance tests (`plans/md-inputs.md` WP-4).

use super::common::{
    color_close, component, settle, spawn_ui, test_app, text_field_container, tick,
};

use super::find_marked;

use std::time::Duration;

use bevy::prelude::Node;
use bevy::text::TextColor;
use bevy::ui::{BorderColor, Display, UiRect, Val};

use bevy_ui_material::components::text_inputs::{
    Md3FloatingLabelBehavior, Md3InputBorder, Md3TextField, Md3TextFieldLabelText,
    Md3TextFieldMotion, Md3TextFieldPrefixText, Md3TextFieldSuffixText, Md3TextFieldVariant,
};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::foundations::theme::ThemeBorderColor;
use bevy_ui_material::{Md3Theme, SemanticToken, ThemeTextColor};

/// WP-4/T1: `filled` and border resolve independently of the variant.
#[test]
fn filled_and_border_overrides_resolve_independently() {
    let state = Md3TextField::new("Name")
        .filled(false)
        .border(Md3InputBorder::Outline)
        .build();
    assert!(!state.effective_filled());
    assert_eq!(state.effective_border(), Md3InputBorder::Outline);

    let state = Md3TextField::new("Name")
        .variant(Md3TextFieldVariant::Outlined)
        .filled(true)
        .build();
    assert!(
        state.effective_filled(),
        "explicit filled wins over variant"
    );
    assert_eq!(
        state.effective_border(),
        Md3InputBorder::Outline,
        "border still derives from the outlined variant"
    );
}

/// WP-4/T2+T6: dense/collapsed shell metrics and disabled tab stop.
#[test]
fn dense_collapsed_and_disabled_shell_metrics() {
    let mut app = test_app();
    let dense = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .is_dense(true)
            .spawn(parent, theme)
    });
    let collapsed = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .is_collapsed(true)
            .spawn(parent, theme)
    });
    let custom = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .content_padding(UiRect::new(
                Val::Px(3.0),
                Val::Px(4.0),
                Val::Px(5.0),
                Val::Px(6.0),
            ))
            .spawn(parent, theme)
    });
    let disabled = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .enabled(false)
            .spawn(parent, theme)
    });
    let no_border = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .border(Md3InputBorder::None)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert_eq!(
        component::<Node>(&app, dense).min_height,
        Val::Auto,
        "dense drops the 56 dp minimum height"
    );
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, collapsed)).padding,
        UiRect::ZERO,
        "collapsed zeroes the padding"
    );
    // Explicit content padding is measured from the container's outer
    // edge in Flutter; Bevy's padding box starts inside the border,
    // so the bottom gives back the focused 2 dp indicator width.
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, custom)).padding,
        UiRect::new(Val::Px(3.0), Val::Px(4.0), Val::Px(5.0), Val::Px(4.0)),
        "explicit content_padding wins over the table (bottom minus the focused border)"
    );
    assert!(
        app.world()
            .entity(disabled)
            .get::<bevy::input_focus::tab_navigation::TabIndex>()
            .is_none(),
        "disabled field has no tab stop"
    );
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, no_border)).border,
        UiRect::ZERO,
        "InputBorder.none paints no border side"
    );
}

/// WP-4/T3: floating behaviour matrix (Never stays inline even filled,
/// Auto floats with a value).
#[test]
fn floating_label_behavior_matrix() {
    let mut app = test_app();
    let never = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("Ada")
            .floating_label_behavior(Md3FloatingLabelBehavior::Never)
            .spawn(parent, theme)
    });
    let auto = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").value("Ada").spawn(parent, theme)
    });
    settle(&mut app);
    assert!(
        component::<Md3TextFieldMotion>(&app, never).label_progress() < 0.01,
        "Never keeps the label inline with a value"
    );
    assert!(
        component::<Md3TextFieldMotion>(&app, auto).label_progress() > 0.99,
        "Auto floats with a value"
    );
}

/// WP-4/T5: affixes spawn for empty values and follow focus visibility.
#[test]
fn affix_spawns_empty_and_shows_on_focus() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Weight")
            .prefix("kg")
            .spawn(parent, theme)
    });
    settle(&mut app);
    let prefix = find_marked::<Md3TextFieldPrefixText>(&app, field).expect("prefix affix");
    assert_eq!(
        component::<Node>(&app, prefix).display,
        Display::None,
        "blurred empty field hides the affix but keeps the entity"
    );
    // Focus through InputFocus: the visual sync owns `state.focused`.
    super::focus(&mut app, field, bevy::input_focus::FocusCause::Navigated);
    settle(&mut app);
    assert_eq!(
        component::<Node>(&app, prefix).display,
        Display::Flex,
        "focused empty field shows the affix"
    );
}

/// WP-4/T12: a11y lengths, counter, and placeholder label fallback.
#[test]
fn a11y_meta_carries_lengths_counter_and_placeholder() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("")
            .placeholder("Email address")
            .value("abc")
            .max_chars(8)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let meta = component::<Md3A11yMeta>(&app, field);
    assert_eq!(meta.label.as_deref(), Some("Email address"));
    assert_eq!(meta.current_length, Some(3));
    assert_eq!(meta.max_length, Some(8));
    // md-inputs WP-5/T32: the semantics counter is Flutter's localized
    // remaining text; the painted counter stays `3/8`.
    assert_eq!(meta.counter_text.as_deref(), Some("5 characters remaining"));
}

/// md-inputs WP-4/T29: a label-less filled shell floors at Flutter's
/// `kMinInteractiveDimension` (48 dp, `constants.dart:27`,
/// `input_decorator.dart:1117-1119`) instead of the labelled 56 dp;
/// dense/collapsed stay automatic and an outlined label-less shell
/// keeps 56 dp (its Flutter `contentHeight` already reaches 56 dp).
#[test]
fn shell_min_height_is_48_without_label_56_with_label() {
    let mut app = test_app();
    let labelless = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("").spawn(parent, theme)
    });
    let labelled = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    let dense_labelless = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("").is_dense(true).spawn(parent, theme)
    });
    let outlined_labelless = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("")
            .variant(Md3TextFieldVariant::Outlined)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert_eq!(
        component::<Node>(&app, labelless).min_height,
        Val::Px(48.0),
        "label-less fields drop to the 48 dp interactive minimum"
    );
    assert_eq!(
        component::<Node>(&app, labelled).min_height,
        Val::Px(56.0),
        "labelled fields keep the 56 dp floor"
    );
    assert_eq!(
        component::<Node>(&app, dense_labelless).min_height,
        Val::Auto,
        "dense stays automatic"
    );
    assert_eq!(
        component::<Node>(&app, outlined_labelless).min_height,
        Val::Px(56.0),
        "outlined content height already reaches 56 dp in Flutter \
         (input_decorator.dart:1105-1122), so the 48 dp minimum does not govern it"
    );
}

/// md-inputs WP-4/T17: `Auto` follows Flutter's withdraw rule
/// `!isEmpty || (isFocused && enabled)` (`input_decorator.dart:1964`),
/// so a disabled field holding a value floats its label.
#[test]
fn disabled_nonempty_label_floats() {
    let mut app = test_app();
    let filled = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("Ada")
            .enabled(false)
            .spawn(parent, theme)
    });
    let empty = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .enabled(false)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert!(
        component::<Md3TextFieldMotion>(&app, filled).label_progress() > 0.99,
        "disabled + non-empty floats the label"
    );
    assert!(
        component::<Md3TextFieldMotion>(&app, empty).label_progress() < 0.01,
        "disabled + empty keeps the label inline"
    );
}

/// md-inputs WP-4/T16: an unfocused error border is 1 dp (Flutter's
/// implicit `BorderSide` width, `input_decorator.dart:5974-6009`);
/// hover resolves the label and suffix icon to `onErrorContainer`
/// (`:6023-6060`) while the prefix icon stays `onSurfaceVariant`
/// (`:6015-6021`). Focusing an error field restores the 2 dp border
/// and the `error` label (focus wins over hover), without changing
/// the suffix hover colour.
#[test]
fn unfocused_error_border_is_1dp_and_hover_recolours_label_and_suffix() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email")
            .value("ada@example.com")
            .error_text("Required")
            .prefix("kg")
            .suffix("!")
            .spawn(parent, theme)
    });
    settle(&mut app);

    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    let prefix = find_marked::<Md3TextFieldPrefixText>(&app, field).expect("prefix affix");
    let suffix = find_marked::<Md3TextFieldSuffixText>(&app, field).expect("suffix affix");

    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::bottom(Val::Px(1.0)),
        "unfocused error indicator is 1 dp"
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::Error
    );
    assert_eq!(
        component::<ThemeTextColor>(&app, label).0,
        SemanticToken::Error
    );
    assert_eq!(
        component::<ThemeTextColor>(&app, suffix).0,
        SemanticToken::Error,
        "error suffix icon resolves to error"
    );
    assert_eq!(
        component::<ThemeTextColor>(&app, prefix).0,
        SemanticToken::OnSurfaceVariant,
        "prefix icon has no error branch"
    );

    // Hover the (unfocused) error field like a picking host would.
    app.world_mut()
        .entity_mut(field)
        .insert(bevy::picking::hover::PickingInteraction::Hovered);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);

    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::bottom(Val::Px(1.0)),
        "hovered unfocused error border stays 1 dp"
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::OnErrorContainer
    );
    assert_eq!(
        component::<ThemeTextColor>(&app, label).0,
        SemanticToken::OnErrorContainer,
        "hovered unfocused error label"
    );
    assert!(color_close(
        component::<TextColor>(&app, label).0,
        scheme.on_error_container
    ));
    assert_eq!(
        component::<ThemeTextColor>(&app, suffix).0,
        SemanticToken::OnErrorContainer,
        "hovered error suffix icon"
    );
    assert!(color_close(
        component::<TextColor>(&app, suffix).0,
        scheme.on_error_container
    ));
    assert_eq!(
        component::<ThemeTextColor>(&app, prefix).0,
        SemanticToken::OnSurfaceVariant,
        "prefix icon is unaffected by error hover"
    );
    assert!(color_close(
        component::<TextColor>(&app, prefix).0,
        scheme.on_surface_variant
    ));

    // Focus wins for border + label; the suffix hover colour remains.
    super::focus(&mut app, field, bevy::input_focus::FocusCause::Navigated);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::bottom(Val::Px(2.0)),
        "focused error indicator is 2 dp"
    );
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.error)
    );
    assert_eq!(
        component::<ThemeTextColor>(&app, label).0,
        SemanticToken::Error,
        "focused error label beats the hover colour"
    );
    assert_eq!(
        component::<ThemeTextColor>(&app, suffix).0,
        SemanticToken::OnErrorContainer,
        "suffix icon has no focused branch"
    );
}

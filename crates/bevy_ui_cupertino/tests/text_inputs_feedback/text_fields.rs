//! Text fields tests, split from `text_inputs_feedback`.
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

use std::time::Duration;

use accesskit::Role;
use bevy::app::App;
use bevy::asset::AssetId;
use bevy::camera::NormalizedRenderTarget;
use bevy::color::Alpha;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::{Rect, Rot2, Vec2};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerDrag, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::Node;
use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextColor, TextLayoutInfo};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, ComputedNode, Display, FlexDirection,
    UiGlobalTransform, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::Activate;
use bevy_a11y::AccessibilityNode;
use bevy_ui_cupertino::components::actions::{CupertinoButton, CupertinoButtonState};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoOverlayVisibilityMode, CupertinoSearchTextField, CupertinoTextField,
    CupertinoTextFieldCaret, CupertinoTextFieldClearButton, CupertinoTextFieldPlaceholderText,
    CupertinoTextFieldState, CupertinoTextFieldSurface, CupertinoTextFieldValueText,
    CupertinoTextFormFieldErrorText, CupertinoTextFormFieldLink, CupertinoTextFormFieldRow,
    CupertinoTextFormFieldRowState, CupertinoTextSelectionActionKind,
    CupertinoTextSelectionToolbar, CupertinoTextSelectionToolbarButton,
    CupertinoTextSelectionToolbarState, CupertinoValidatorId, SEARCH_FIELD_BORDER_RADIUS_DP,
    SEARCH_FIELD_PADDING_X_DP, SEARCH_FIELD_PADDING_Y_DP, TEXT_FIELD_BACKGROUND_COLOR,
    TEXT_FIELD_BORDER_COLOR, TEXT_FIELD_BORDER_RADIUS_DP, TEXT_FIELD_BORDER_WIDTH_DP,
    TEXT_FIELD_DISABLED_BACKGROUND_COLOR, TEXT_FIELD_MIN_HEIGHT_DP, TEXT_FIELD_PADDING_DP,
    TEXT_SELECTION_TOOLBAR_ANCHOR_GAP_DP, TEXT_SELECTION_TOOLBAR_ARROW_HEIGHT_DP,
    TEXT_SELECTION_TOOLBAR_BUTTON_HEIGHT_DP, TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_X_DP,
    TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_Y_DP, TEXT_SELECTION_TOOLBAR_TEXT_COLOR,
    ios_caret_opacity_at, solved_exact_on_backdrop, validate_text,
};
use bevy_ui_cupertino::foundation::{AutovalidateMode, UiOpacity};
use bevy_ui_cupertino::foundations::colors::{
    CupertinoBrightness, CupertinoColors, CupertinoUserInterfaceLevel,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{
    component_of, entities, node as node_of, single, spawn_widget, text_content,
    text_inputs_test_app, theme as current_theme, tick,
};
use super::{Captured, EPS, capture_events, keyboard, toolbar_button, type_text, write_key};

/// Clones the background colour of `entity`.
fn background_of(app: &App, entity: Entity) -> Color {
    component_of::<BackgroundColor>(app, entity).0
}

// ---------------------------------------------------------------------------
// Text inputs
// ---------------------------------------------------------------------------

#[test]
fn text_field_matches_cupertino_geometry() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .placeholder("Type something")
            .prefix("P")
            .suffix("S")
            .spawn(commands, parent, theme)
    });

    let surface = single::<CupertinoTextFieldSurface>(&mut app);
    let node = node_of(&app, surface);
    assert_eq!(
        node.border_radius,
        BorderRadius::all(Val::Px(TEXT_FIELD_BORDER_RADIUS_DP))
    );
    assert_eq!(node.min_height, Val::Px(TEXT_FIELD_MIN_HEIGHT_DP));
    assert_eq!(node.padding, UiRect::default());
    // Flutter `_kDefaultRoundedBorderSide` width is 0.0 (C57): no invented
    // 1.0 hairline on a freshly spawned field.
    assert_eq!(
        node.border,
        UiRect::all(Val::Px(TEXT_FIELD_BORDER_WIDTH_DP))
    );
    assert_eq!(TEXT_FIELD_BORDER_WIDTH_DP, 0.0);
    assert_eq!(node.flex_direction, FlexDirection::Row);
    assert_eq!(node.align_items, AlignItems::Center);

    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.placeholder, "Type something");
    assert_eq!(state.prefix, "P");
    assert_eq!(state.suffix, "S");
    assert!(!state.focused);
    assert!(!state.disabled);
    assert!(!state.read_only);

    let placeholder = single::<CupertinoTextFieldPlaceholderText>(&mut app);
    assert_eq!(
        text_content(&app, placeholder).expect("entity has Text"),
        "Type something"
    );
    assert_eq!(
        node_of(&app, placeholder).padding,
        UiRect::all(Val::Px(TEXT_FIELD_PADDING_DP))
    );

    let border = component_of::<BorderColor>(&app, surface);
    // The border colour is exact-solved against the field surface
    // (white in light): 0x33 black lands on 204 grey, not 231.
    assert_eq!(
        border.top,
        solved_exact_on_backdrop(&TEXT_FIELD_BORDER_COLOR, &TEXT_FIELD_BACKGROUND_COLOR).resolve(
            CupertinoBrightness::Light,
            false,
            CupertinoUserInterfaceLevel::Base
        )
    );
}

#[test]
fn clear_button_modes_follow_overlay_visibility() {
    use CupertinoOverlayVisibilityMode::{Always, Never, NotEditing, WhileEditing};

    assert!(!Never.is_visible(false));
    assert!(!Never.is_visible(true));
    assert!(!WhileEditing.is_visible(false));
    assert!(WhileEditing.is_visible(true));
    assert!(NotEditing.is_visible(false));
    assert!(!NotEditing.is_visible(true));
    assert!(Always.is_visible(false));
    assert!(Always.is_visible(true));
    assert_eq!(CupertinoOverlayVisibilityMode::ALL.len(), 4);
    assert_eq!(WhileEditing.name(), "while_editing");

    let mut app = text_inputs_test_app();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .clear_button_mode(Never)
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        entities::<CupertinoTextFieldClearButton>(&mut app),
        Vec::<Entity>::new()
    );

    let field = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .clear_button_mode(WhileEditing)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .entity_mut(field)
        .get_mut::<CupertinoTextFieldState>()
        .expect("field state")
        .set_value("hello");
    let button = single::<CupertinoTextFieldClearButton>(&mut app);
    app.update();
    assert_eq!(node_of(&app, button).display, Display::Flex);

    app.world_mut()
        .entity_mut(field)
        .get_mut::<CupertinoTextFieldState>()
        .expect("field state")
        .set_value("");
    app.update();
    assert_eq!(node_of(&app, button).display, Display::None);
}

#[test]
fn focus_leaves_the_border_unchanged_and_disabled_fields_reject_focus() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    let surface = single::<CupertinoTextFieldSurface>(&mut app);

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);
    app.update();
    // C57: Flutter never tints the default border on focus
    // (`text_field.dart:36-42` width 0.0 side, unchanged colour).
    let theme = current_theme(&app);
    assert_eq!(
        component_of::<BorderColor>(&app, surface).top,
        theme.resolved_color(&solved_exact_on_backdrop(
            &TEXT_FIELD_BORDER_COLOR,
            &TEXT_FIELD_BACKGROUND_COLOR
        ))
    );
    assert!(component_of::<CupertinoTextFieldState>(&app, root).focused);

    // A dark appearance re-resolves the resting hairline.
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    assert_eq!(
        component_of::<BorderColor>(&app, surface).top,
        solved_exact_on_backdrop(&TEXT_FIELD_BORDER_COLOR, &TEXT_FIELD_BACKGROUND_COLOR).resolve(
            CupertinoBrightness::Dark,
            false,
            CupertinoUserInterfaceLevel::Base
        )
    );

    // Disabled fields never report focus and keep the disabled background.
    let disabled = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .disabled(true)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(disabled, FocusCause::Navigated);
    app.update();
    assert!(!component_of::<CupertinoTextFieldState>(&app, disabled).focused);
    let disabled_surface = entities::<CupertinoTextFieldSurface>(&mut app)
        .into_iter()
        .find(|entity| component_of::<CupertinoTextFieldSurface>(&app, *entity).owner == disabled)
        .expect("disabled surface");
    assert_eq!(
        component_of::<BorderColor>(&app, disabled_surface).top,
        current_theme(&app).resolved_color(&solved_exact_on_backdrop(
            &TEXT_FIELD_BORDER_COLOR,
            &TEXT_FIELD_BACKGROUND_COLOR
        )),
        "disabled keeps the same (surface-solved) border colour; only the background changes"
    );
    assert_eq!(
        background_of(&app, disabled_surface),
        current_theme(&app).resolved_color(&TEXT_FIELD_DISABLED_BACKGROUND_COLOR)
    );
}

#[test]
fn keyboard_edits_and_submit_emit_semantic_events() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);

    type_text(&mut app, "aé");
    app.update();
    write_key(&mut app, keyboard(KeyCode::Backspace, Key::Backspace));
    app.update();
    write_key(&mut app, keyboard(KeyCode::Enter, Key::Enter));
    app.update();

    let captured = app.world().resource::<Captured>();
    assert_eq!(
        captured.changed,
        vec![
            (root, "a".to_owned()),
            (root, "aé".to_owned()),
            (root, "a".to_owned()),
        ]
    );
    assert_eq!(captured.submitted, vec![root]);
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.value, "a");
    assert_eq!(state.cursor, 1);
}

#[test]
fn read_only_and_disabled_fields_gate_editing() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let read_only = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .read_only(true)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(read_only, FocusCause::Navigated);
    type_text(&mut app, "x");
    app.update();
    write_key(&mut app, keyboard(KeyCode::Enter, Key::Enter));
    app.update();

    let captured = app.world().resource::<Captured>();
    assert!(captured.changed.is_empty(), "read-only fields never edit");
    assert_eq!(captured.submitted, vec![read_only]);

    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let disabled = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .disabled(true)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(disabled, FocusCause::Navigated);
    type_text(&mut app, "x");
    write_key(&mut app, keyboard(KeyCode::Enter, Key::Enter));
    app.update();

    let captured = app.world().resource::<Captured>();
    assert_eq!(captured.changed, Vec::<(Entity, String)>::new());
    assert_eq!(captured.submitted, Vec::<Entity>::new());
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, disabled).value,
        ""
    );
}

#[test]
fn surface_activation_focuses_the_field() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    let surface = single::<CupertinoTextFieldSurface>(&mut app);

    app.world_mut().trigger(Activate { entity: surface });
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(root));
    assert!(component_of::<CupertinoTextFieldState>(&app, root).focused);

    // A disabled field rejects the same activation.
    let mut app = text_inputs_test_app();
    let disabled = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .disabled(true)
            .spawn(commands, parent, theme)
    });
    let surface = single::<CupertinoTextFieldSurface>(&mut app);
    app.world_mut().trigger(Activate { entity: surface });
    assert_eq!(app.world().resource::<InputFocus>().get(), None);
    assert!(!component_of::<CupertinoTextFieldState>(&app, disabled).focused);
}

#[test]
fn clear_button_activation_clears_and_emits_changed() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let field = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .clear_button_mode(CupertinoOverlayVisibilityMode::Always)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .entity_mut(field)
        .get_mut::<CupertinoTextFieldState>()
        .expect("field state")
        .set_value("hello");
    app.update();

    let button = single::<CupertinoTextFieldClearButton>(&mut app);
    app.world_mut().trigger(Activate { entity: button });
    app.update();

    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, field).value,
        ""
    );
    assert_eq!(
        app.world().resource::<Captured>().changed,
        vec![(field, String::new())]
    );
}

#[test]
fn text_state_truncates_at_max_chars_and_masks_secure_values() {
    let entity = Entity::PLACEHOLDER;
    let mut state = CupertinoTextFieldState::with_value("ab");
    assert_eq!(state.cursor, 2);
    state.max_chars = Some(3);
    state.secure = true;

    assert!(state.insert_str(entity, "cdef").is_some());
    assert_eq!(state.value, "abc");
    assert!(state.insert_str(entity, "x").is_none());
    assert_eq!(state.char_len(), 3);
    assert_eq!(state.display_text(), "\u{2022}\u{2022}\u{2022}");
    assert!(state.backspace(entity).is_some());
    assert_eq!(state.value, "ab");
    assert_eq!(state.cursor, 2);
}

#[test]
fn search_field_matches_geometry_and_filters_live() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new().spawn(commands, parent, theme)
    });

    let node = node_of(&app, root);
    // C60: no fixed height — the row sizes to its content.
    assert_eq!(node.height, Val::Auto);
    assert_eq!(
        node.border_radius,
        BorderRadius::all(Val::Px(SEARCH_FIELD_BORDER_RADIUS_DP))
    );
    assert_eq!(node.padding, UiRect::default());
    let placeholder = single::<CupertinoTextFieldPlaceholderText>(&mut app);
    assert_eq!(
        node_of(&app, placeholder).padding,
        UiRect::axes(
            Val::Px(SEARCH_FIELD_PADDING_X_DP),
            Val::Px(SEARCH_FIELD_PADDING_Y_DP)
        )
    );

    app.update();
    let theme = current_theme(&app);
    // The tertiary fill is exact-solved against the scaffold at
    // spawn (see the WP-14 decoration-stability test).
    let solved_fill = CupertinoColors::TERTIARY_SYSTEM_FILL
        .solved_against_backdrop(&theme.scaffold_background_color, |fg, bg, _brightness| {
            bevy_ui_cupertino::foundation::srgb_exact_color(fg, bg, fg.alpha())
        });
    assert_eq!(
        background_of(&app, root),
        theme.resolved_color(&solved_fill)
    );

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);
    type_text(&mut app, "do");
    app.update();

    let captured = app.world().resource::<Captured>();
    assert_eq!(
        captured.changed.last().map(|(_, text)| text.as_str()),
        Some("do")
    );
    assert_eq!(
        component_of::<CupertinoTextFieldState>(&app, root).value,
        "do"
    );

    let search = CupertinoSearchTextField::new().query("do");
    assert_eq!(
        search.filter(["Documents", "Photos", "Downloads"]),
        vec!["Documents", "Downloads"]
    );
    assert_eq!(
        CupertinoSearchTextField::new().filter(["Documents", "Photos"]),
        vec!["Documents", "Photos"]
    );
}

#[test]
fn search_field_caret_exists_and_shows_when_focused() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new()
            .query("do")
            .spawn(commands, parent, theme)
    });
    let caret = single::<CupertinoTextFieldCaret>(&mut app);
    assert_eq!(
        component_of::<CupertinoTextFieldCaret>(&app, caret).owner,
        root,
        "the search field's caret is owned by the search root"
    );
    assert_eq!(component_of::<UiOpacity>(&app, caret).0, 0.0);
    assert_eq!(node_of(&app, caret).display, Display::None);

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        component_of::<UiOpacity>(&app, caret).0,
        1.0,
        "focusing the search field shows its caret"
    );
    assert_eq!(node_of(&app, caret).display, Display::Flex);
}

#[test]
fn form_row_validates_on_submit_and_paints_inline_error() {
    let mut app = text_inputs_test_app();
    let row = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextFormFieldRow::new("Nickname")
            .placeholder("Nickname")
            .validator(CupertinoValidatorId::Required)
            .autovalidate_mode(AutovalidateMode::OnUserInteraction)
            .spawn(commands, parent, theme)
    });
    let field = single::<CupertinoTextFormFieldLink>(&mut app);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Navigated);

    write_key(&mut app, keyboard(KeyCode::Enter, Key::Enter));
    app.update();
    // The submit observer requests validation; the sync system applies it.
    app.update();

    let row_state = component_of::<CupertinoTextFormFieldRowState>(&app, row);
    assert_eq!(row_state.error.as_deref(), Some("Required"));
    assert!(row_state.has_error());
    let error_text = single::<CupertinoTextFormFieldErrorText>(&mut app);
    assert_eq!(
        text_content(&app, error_text).expect("entity has Text"),
        "Required"
    );
    assert_eq!(node_of(&app, error_text).display, Display::Flex);

    type_text(&mut app, "Ada");
    app.update();
    let row_state = component_of::<CupertinoTextFormFieldRowState>(&app, row);
    assert_eq!(row_state.error, None);
    assert_eq!(node_of(&app, error_text).display, Display::None);

    // The free-function contract mirrors the static validator.
    assert_eq!(
        validate_text(CupertinoValidatorId::Required, "  "),
        Some("Required".to_owned())
    );
    assert_eq!(validate_text(CupertinoValidatorId::Email, "a@b.c"), None);
    assert!(validate_text(CupertinoValidatorId::Email, "nope").is_some());
    assert_eq!(
        validate_text(CupertinoValidatorId::MinLength(3), "ab"),
        Some("Must be at least 3 characters".to_owned())
    );

    // Lengths count grapheme clusters, not scalars: five "e + combining
    // acute" clusters are 5 (not 10) for the length validators.
    let five_clusters: String = "e\u{301}".repeat(5);
    assert_eq!(
        validate_text(CupertinoValidatorId::MaxLength(5), &five_clusters),
        None
    );
    assert_eq!(
        validate_text(CupertinoValidatorId::MinLength(6), &five_clusters),
        Some("Must be at least 6 characters".to_owned())
    );
}

#[test]
fn selection_toolbar_emits_group_local_action_events() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let anchor = Rect::from_corners(Vec2::new(100.0, 200.0), Vec2::new(180.0, 220.0));
    let toolbar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextSelectionToolbar::new(anchor).spawn(commands, parent, theme)
    });

    // The toolbar centres on the anchor point (Flutter's `centerOn`
    // delegate): x is the anchor rect's centre, not its left edge.
    assert_eq!(
        CupertinoTextSelectionToolbar::new(anchor).anchor_origin(),
        Vec2::new(
            140.0,
            200.0 - TEXT_SELECTION_TOOLBAR_BUTTON_HEIGHT_DP - TEXT_SELECTION_TOOLBAR_ANCHOR_GAP_DP
        )
    );
    assert_eq!(
        CupertinoTextSelectionToolbar::new(anchor)
            .prefer_above(false)
            .anchor_origin(),
        Vec2::new(140.0, 220.0 + TEXT_SELECTION_TOOLBAR_ANCHOR_GAP_DP)
    );

    let buttons = entities::<CupertinoTextSelectionToolbarButton>(&mut app);
    assert_eq!(buttons.len(), 4);

    // The painted shape is a `height - arrow` bar plus a rotated pointer
    // arrow, matching Flutter's rrect clipped out of the padded buttons.
    let mut parts = app.world_mut().query::<(&Node, &UiTransform, &ChildOf)>();
    let world = app.world();
    let mut has_bar = false;
    let mut has_arrow = false;
    for (node, transform, child_of) in parts.iter(world) {
        if child_of.0 != toolbar {
            continue;
        }
        if node.height
            == Val::Px(
                TEXT_SELECTION_TOOLBAR_BUTTON_HEIGHT_DP - TEXT_SELECTION_TOOLBAR_ARROW_HEIGHT_DP,
            )
        {
            has_bar = true;
        }
        if transform.rotation != Rot2::IDENTITY {
            has_arrow = true;
        }
    }
    assert!(has_bar, "toolbar paints a bar above the pointer arrow");
    assert!(has_arrow, "toolbar paints a rotated pointer arrow");

    let copy = toolbar_button(&mut app, CupertinoTextSelectionActionKind::Copy);
    app.world_mut().trigger(Activate { entity: copy });
    app.update();

    assert_eq!(
        app.world().resource::<Captured>().toolbar,
        vec![(toolbar, CupertinoTextSelectionActionKind::Copy)]
    );
}

#[test]
fn selection_toolbar_buttons_are_cupertino_buttons() {
    // Flutter builds each toolbar button's content inside a real
    // `CupertinoButton` (`cupertino/text_selection_toolbar_button.dart:127-136`):
    // transparent fill, transparent disabled colour, `_kToolbarButtonPadding`
    // (16 x 18), and `pressedOpacity: 1.0` (no press fade — the toolbar
    // paints the pressed background itself). Each Bevy button entity must
    // therefore carry the `CupertinoButton` widget + state pair.
    let mut app = text_inputs_test_app();
    let anchor = Rect::from_corners(Vec2::new(100.0, 200.0), Vec2::new(180.0, 220.0));
    let _toolbar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextSelectionToolbar::new(anchor).spawn(commands, parent, theme)
    });

    let mut query = app.world_mut().query::<(
        &CupertinoTextSelectionToolbarButton,
        &CupertinoButton,
        &CupertinoButtonState,
    )>();
    let found: Vec<(CupertinoTextSelectionActionKind, String, UiRect, bool)> = query
        .iter(app.world())
        .map(|(button, widget, state)| {
            assert_eq!(widget.disabled_color, CupertinoColors::TRANSPARENT);
            assert_eq!(widget.pressed_opacity, None, "pressedOpacity 1.0: no fade");
            assert_eq!(widget.minimum_size, Some((44.0, 44.0)));
            assert!(!state.pressed && state.opacity == 1.0);
            (
                button.action,
                widget.label.clone(),
                widget.padding,
                state.is_fading(),
            )
        })
        .collect();
    assert_eq!(found.len(), 4, "one CupertinoButton per toolbar action");
    for (action, label, padding, fading) in found {
        assert_eq!(label, action.label().to_owned());
        assert_eq!(
            padding,
            UiRect::axes(
                Val::Px(TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_X_DP),
                Val::Px(TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_Y_DP),
            ),
            "button padding mirrors _kToolbarButtonPadding for {action:?}"
        );
        assert!(!fading, "no CupertinoButton fade runs on toolbar buttons");
    }
}

#[test]
fn selection_toolbar_labels_spawn_with_resolved_text_color() {
    let mut app = text_inputs_test_app();
    let anchor = Rect::from_corners(Vec2::new(100.0, 200.0), Vec2::new(180.0, 220.0));
    let _toolbar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextSelectionToolbar::new(anchor)
            .actions([
                CupertinoTextSelectionActionKind::Cut,
                CupertinoTextSelectionActionKind::Copy,
                CupertinoTextSelectionActionKind::Paste,
            ])
            .spawn(commands, parent, theme)
    });

    // No `app.update()` has run since the spawn, so the theme-sync pass
    // cannot have painted these yet: the labels must already carry the
    // resolved colour from spawn. `Text` requires a default-white
    // `TextColor`; under the toolbar's `UiOpacity` root the opacity
    // propagation captures that white as the base colour, which used to
    // leave the labels white-on-white in the gallery capture.
    let expected = current_theme(&app).resolved_color(&TEXT_SELECTION_TOOLBAR_TEXT_COLOR);
    let mut labels = app.world_mut().query::<(&Text, &TextColor)>();
    let found: Vec<(String, Color)> = labels
        .iter(app.world())
        .map(|(text, color)| (text.0.clone(), color.0))
        .collect();
    assert_eq!(found.len(), 3, "one label per toolbar action: {found:?}");
    for (label, color) in found {
        assert_eq!(color, expected, "label {label:?} spawns resolved");
        assert_ne!(color, Color::WHITE, "label {label:?} must not stay white");
    }
}

#[test]
fn ios_caret_blink_keyframes_and_focus_reset() {
    // Exact iOS keyframes (1 s cycle).
    assert_eq!(ios_caret_opacity_at(0.0), 1.0);
    assert_eq!(ios_caret_opacity_at(0.25), 1.0);
    assert_eq!(ios_caret_opacity_at(0.5), 1.0);
    assert!((ios_caret_opacity_at(0.575) - 0.5).abs() < EPS);
    assert_eq!(ios_caret_opacity_at(0.65), 0.0);
    assert_eq!(ios_caret_opacity_at(0.75), 0.0);
    assert!((ios_caret_opacity_at(0.925) - 0.5).abs() < EPS);
    assert_eq!(ios_caret_opacity_at(1.0), 1.0);

    let mut state = CupertinoTextFieldState::with_value("hi");
    assert_eq!(state.caret_opacity(false), 0.0, "unfocused caret is hidden");
    state.set_focused(true);
    assert_eq!(state.caret_opacity(false), 1.0);
    assert!(state.advance_caret(0.65, false));
    assert_eq!(state.caret_opacity(false), 0.0);
    assert!(state.advance_caret(0.275, false));
    assert!((state.caret_opacity(false) - 0.5).abs() < EPS);
    // Reduced Motion holds the caret steady at any phase.
    assert_eq!(state.caret_opacity(true), 1.0);
    assert!(!state.advance_caret(0.5, true));
    assert_eq!(state.caret_phase_ms, 925);
    // Editing restarts the blink.
    let _ = state.insert_str(Entity::PLACEHOLDER, "!");
    assert_eq!(state.caret_phase_ms, 0);
    assert_eq!(state.caret_opacity(false), 1.0);
}

#[test]
fn caret_node_blinks_while_focused() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("hi")
            .spawn(commands, parent, theme)
    });
    let caret = single::<CupertinoTextFieldCaret>(&mut app);
    assert_eq!(component_of::<UiOpacity>(&app, caret).0, 0.0);
    assert_eq!(node_of(&app, caret).display, Display::None);

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(root, FocusCause::Navigated);
    tick(&mut app, Duration::ZERO);
    assert_eq!(component_of::<UiOpacity>(&app, caret).0, 1.0);
    assert_eq!(node_of(&app, caret).display, Display::Flex);

    // 650 ms into the cycle the caret has faded out.
    tick(&mut app, Duration::from_millis(650));
    assert_eq!(component_of::<UiOpacity>(&app, caret).0, 0.0);

    // 925 ms into the cycle it is halfway back.
    tick(&mut app, Duration::from_millis(275));
    assert!((component_of::<UiOpacity>(&app, caret).0 - 0.5).abs() < 1e-3);

    // Reduced Motion pins it visible.
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .reduced_motion = true;
    tick(&mut app, Duration::from_millis(10));
    assert_eq!(component_of::<UiOpacity>(&app, caret).0, 1.0);
}

#[test]
fn selection_toolbar_fades_over_125ms_without_scaling() {
    let mut app = text_inputs_test_app();
    let anchor = Rect::from_corners(Vec2::new(100.0, 200.0), Vec2::new(180.0, 220.0));
    let toolbar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextSelectionToolbar::new(anchor).spawn(commands, parent, theme)
    });
    let state = component_of::<CupertinoTextSelectionToolbarState>(&app, toolbar);
    assert_eq!(state.opacity(), 0.0);
    // C63: Flutter's entry is fade + AnimatedSize with no scale; the
    // invented 0.8 grow-in is gone.
    assert_eq!(state.scale(), 1.0);
    assert_eq!(component_of::<UiOpacity>(&app, toolbar).0, 0.0);

    // ~62 ms in: linear fade at ~50%, scale still exactly 1.0.
    tick(&mut app, Duration::from_millis(62));
    let opacity = component_of::<UiOpacity>(&app, toolbar).0;
    assert!((0.40..0.55).contains(&opacity), "opacity {opacity}");
    let transform = app.world().get::<UiTransform>(toolbar).unwrap();
    assert_eq!(transform.scale.x, 1.0, "no entry scale animation");

    tick(&mut app, Duration::from_millis(100));
    assert_eq!(component_of::<UiOpacity>(&app, toolbar).0, 1.0);
    let transform = app.world().get::<UiTransform>(toolbar).unwrap();
    assert_eq!(transform.scale.x, 1.0);
}

/// Synthetic one-line layout (11 glyphs of 10 dp in a 110x20 dp box) on
/// the value text, in the physical pixels of a window with the scale
/// factor `scale`.
fn insert_line_layout(app: &mut App, value: Entity, scale: f32) {
    let layout = TextLayoutInfo {
        scale_factor: scale,
        glyphs: (0..11_u16)
            .map(|index| PositionedGlyph {
                position: Vec2::new(10.0_f32.mul_add(f32::from(index), 5.0), 10.0) * scale,
                atlas_info: GlyphAtlasInfo {
                    texture: AssetId::default(),
                    rect: Rect::new(0.0, 0.0, 10.0, 20.0),
                    offset: Vec2::ZERO,
                    is_alpha_mask: false,
                },
                section_index: 0,
                line_index: 0,
            })
            .collect(),
        size: Vec2::new(110.0, 20.0) * scale,
        ..TextLayoutInfo::default()
    };
    let computed = ComputedNode {
        size: Vec2::new(110.0, 20.0) * scale,
        content_size: Vec2::new(110.0, 20.0) * scale,
        inverse_scale_factor: 1.0 / scale,
        ..ComputedNode::default()
    };
    app.world_mut().entity_mut(value).insert((
        layout,
        computed,
        UiGlobalTransform::from_translation(Vec2::new(55.0, 10.0) * scale),
    ));
}

#[test]
fn text_field_pointer_press_places_caret_and_drag_extends_selection() {
    // Integration version of the pointer-placement fixture: the harness
    // has no layout pass, so the value node gets a synthetic one-line
    // layout (11 glyphs of 10 px in a 110x20 box) and real `PointerPress` /
    // `PointerDrag` events are triggered on the surface.
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("hello world")
            .spawn(commands, parent, theme)
    });
    let surface = single::<CupertinoTextFieldSurface>(&mut app);
    let value = single::<CupertinoTextFieldValueText>(&mut app);

    insert_line_layout(&mut app, value, 1.0);

    let pointer_at = |position: Vec2| {
        Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position,
            },
        )
    };
    let hit = HitData::new(value, 0.0, None, None);

    // Press at x=65: six glyph centres (5..55) are left of it.
    app.world_mut().trigger(PointerPress {
        entity: surface,
        pointer: pointer_at(Vec2::new(65.0, 10.0)),
        button: PointerButton::Primary,
        hit: hit.clone(),
        count: 1,
    });
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert!(state.focused, "press focuses the field");
    assert_eq!(state.cursor, 6, "press places the caret under the pointer");

    // Drag to x=25: two centres left of it; selection spans from anchor 6.
    app.world_mut().trigger(PointerDrag {
        entity: surface,
        pointer: pointer_at(Vec2::new(25.0, 10.0)),
        button: PointerButton::Primary,
        distance: Vec2::new(-40.0, 0.0),
        delta: Vec2::new(-40.0, 0.0),
    });
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.selection_range(), Some((2, 6)));
    assert_eq!(state.selected_text(), "llo ");

    // Double press at x=95 selects the word there ("world").
    app.world_mut().trigger(PointerPress {
        entity: surface,
        pointer: pointer_at(Vec2::new(95.0, 10.0)),
        button: PointerButton::Primary,
        hit,
        count: 2,
    });
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.selection_range(), Some((6, 11)));
    assert_eq!(state.selected_text(), "world");
}

/// Pointer positions are logical window pixels, the text layout is
/// physical (issue #134).
#[test]
fn text_field_pointer_press_hits_the_pointed_character_on_hidpi() {
    for scale in [1.25, 2.0] {
        let mut app = text_inputs_test_app();
        let root = spawn_widget(&mut app, |commands, parent, theme| {
            CupertinoTextField::new()
                .value("hello world")
                .spawn(commands, parent, theme)
        });
        let surface = single::<CupertinoTextFieldSurface>(&mut app);
        let value = single::<CupertinoTextFieldValueText>(&mut app);
        insert_line_layout(&mut app, value, scale);

        let target = NormalizedRenderTarget::None {
            width: 1280,
            height: 720,
        };
        app.world_mut().trigger(PointerPress {
            entity: surface,
            pointer: Pointer::new(
                PointerId::Mouse,
                Location {
                    target,
                    position: Vec2::new(65.0, 10.0),
                },
            ),
            button: PointerButton::Primary,
            hit: HitData::new(value, 0.0, None, None),
            count: 1,
        });
        app.update();
        let state = component_of::<CupertinoTextFieldState>(&app, root);
        assert_eq!(state.cursor, 6, "scale factor {scale}");
    }
}

// ── Accessibility nodes ───────────────────────────────────────────────

/// Accessibility node carried by `entity`.
fn a11y_node(app: &App, entity: Entity) -> accesskit::Node {
    app.world()
        .get::<AccessibilityNode>(entity)
        .expect("accessibility node")
        .0
        .clone()
}

#[test]
fn text_field_root_carries_text_input_node_and_syncs_its_value() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .placeholder("Name")
            .value("Ada")
            .spawn(commands, parent, theme)
    });
    app.update();
    let node = a11y_node(&app, root);
    assert_eq!(node.role(), Role::TextInput);
    assert_eq!(
        node.label(),
        Some("Name"),
        "the placeholder is the fallback label"
    );
    assert_eq!(node.value(), Some("Ada"));

    // Programmatic value writes reach the node on the next sync pass.
    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(root)
        .expect("text field state")
        .set_value("Grace Hopper");
    app.update();
    assert_eq!(a11y_node(&app, root).value(), Some("Grace Hopper"));
}

#[test]
fn explicit_accessibility_label_wins_over_the_placeholder() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .placeholder("Name")
            .accessibility_label("Your name")
            .spawn(commands, parent, theme)
    });
    app.update();
    let node = a11y_node(&app, root);
    assert_eq!(node.label(), Some("Your name"));
    assert_eq!(node.placeholder(), Some("Name"));

    // Later placeholder edits must not overwrite the explicit label.
    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(root)
        .expect("text field state")
        .placeholder = "Full name".to_owned();
    app.update();
    let node = a11y_node(&app, root);
    assert_eq!(node.label(), Some("Your name"));
    assert_eq!(node.placeholder(), Some("Full name"));
}

#[test]
fn secure_field_value_text_is_masked_in_the_node() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .secure(true)
            .value("hunter2")
            .spawn(commands, parent, theme)
    });
    app.update();
    let node = a11y_node(&app, root);
    assert_eq!(node.value(), Some("\u{2022}".repeat(7).as_str()));
    assert!(
        !node.value().unwrap_or_default().contains("hunter2"),
        "the secret must never reach the accessibility node"
    );

    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(root)
        .expect("text field state")
        .set_value("abc");
    app.update();
    assert_eq!(
        a11y_node(&app, root).value(),
        Some("\u{2022}\u{2022}\u{2022}")
    );
}

#[test]
fn search_field_root_carries_search_input_node() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new()
            .query("wifi")
            .spawn(commands, parent, theme)
    });
    app.update();
    let node = a11y_node(&app, root);
    assert_eq!(node.role(), Role::SearchInput);
    assert_eq!(node.label(), Some("Search"));
    assert_eq!(node.value(), Some("wifi"));
}

#[test]
fn clear_button_carries_a_named_button_node() {
    let mut app = text_inputs_test_app();
    let _root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("x")
            .clear_button_mode(CupertinoOverlayVisibilityMode::Always)
            .spawn(commands, parent, theme)
    });
    app.update();
    let clear = single::<CupertinoTextFieldClearButton>(&mut app);
    let node = a11y_node(&app, clear);
    assert_eq!(node.role(), Role::Button);
    assert_eq!(node.label(), Some("Clear"));
}

#[test]
fn form_row_label_becomes_the_field_accessibility_label() {
    let mut app = text_inputs_test_app();
    let _row = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextFormFieldRow::new("Email")
            .placeholder("you@example.com")
            .spawn(commands, parent, theme)
    });
    app.update();
    let field = single::<CupertinoTextFormFieldLink>(&mut app);
    let node = a11y_node(&app, field);
    assert_eq!(node.role(), Role::TextInput);
    assert_eq!(node.label(), Some("Email"));
    assert_eq!(node.placeholder(), Some("you@example.com"));
}

/// Flutter's width-0 default side (`_kDefaultRoundedBorderSide`)
/// paints as a one-physical-pixel hairline: after the visual sync
/// the surface border resolves at the node's scale factor (1.0 dp
/// in this headless app), while an explicit width is kept.
#[test]
fn text_field_default_border_paints_hairline_after_sync() {
    let mut app = text_inputs_test_app();
    let _root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .placeholder("Name")
            .spawn(commands, parent, theme)
    });
    app.update();
    let surface = single::<CupertinoTextFieldSurface>(&mut app);
    assert_eq!(
        node_of(&app, surface).border,
        UiRect::all(Val::Px(1.0)),
        "authored width 0 paints the physical hairline"
    );
    let settled = app
        .world()
        .entity(surface)
        .get_change_ticks::<Node>()
        .unwrap()
        .changed;
    app.update();
    assert_eq!(
        settled,
        app.world()
            .entity(surface)
            .get_change_ticks::<Node>()
            .unwrap()
            .changed,
        "idle frames must not rewrite the border"
    );

    let mut app = text_inputs_test_app();
    let _root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .border_width(2.0)
            .spawn(commands, parent, theme)
    });
    app.update();
    let surface = single::<CupertinoTextFieldSurface>(&mut app);
    assert_eq!(
        node_of(&app, surface).border,
        UiRect::all(Val::Px(2.0)),
        "explicit border widths paint verbatim"
    );
}

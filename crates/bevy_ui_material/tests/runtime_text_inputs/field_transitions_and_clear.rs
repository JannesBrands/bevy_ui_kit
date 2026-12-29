use super::common::{
    children_of, color_close, component, field_state, find_text, press_logical_key, settle,
    spawn_ui, test_app, text_field_container, tick, type_text,
};

use super::{
    blur, click_pointer, descendants, find_marked, focus, observe_text_changed, press_clear_glyph,
    press_select_all, press_with_modifiers, release_clear_glyph, with_field_state,
};

use std::assert_matches;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, InputFocus};

use bevy::prelude::{Node, Visibility};

use bevy::text::{FontSize, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{BorderColor, BorderRadius, UiRect, Val};

use bevy_ui_material::components::text_inputs::{
    Md3NativeTextInput, Md3Search, Md3TextField, Md3TextFieldCaret, Md3TextFieldClearButton,
    Md3TextFieldVariant, Md3TextSelectionAction, Md3TextSelectionActionRequested,
    Md3TextSelectionToolbar, Md3TextSelectionToolbarButton,
};

use bevy_ui_material::core::a11y::Md3A11yMeta;

use bevy_ui_material::{
    ElevationLevel, Md3ButtonIcon, Md3IconId, Md3Theme, SemanticToken, ThemeBackgroundColor,
    ThemeBorderColor, ThemeElevation, ThemeTextColor,
};
/// An error message replaces the helper text, turns the border/label/message
/// `error`, keeps the counter `onSurfaceVariant`, and survives focus.
///
/// Sources: `sync_text_field_visuals_system`, the spawn-time error branch, and
/// M3's focused error border.
#[test]
fn error_text_renders_and_overrides_focus_styling() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email")
            .supporting_text("Helper")
            .error_text("Required")
            .max_chars(8)
            .spawn(parent, theme)
    });
    settle(&mut app);

    {
        let state = field_state(&app, field);
        assert!(state.is_error());
        assert!(!state.error_decoration);
        assert_eq!(state.error_text, "Required");
    }
    let message = find_text(&app, field, "Required").expect("error message");
    assert_eq!(
        component::<ThemeTextColor>(&app, message).0,
        SemanticToken::Error
    );
    assert!(
        find_text(&app, field, "Helper").is_none(),
        "the error message replaces the helper text"
    );
    let counter = find_text(&app, field, "0/8").expect("counter");
    assert_eq!(
        component::<ThemeTextColor>(&app, counter).0,
        SemanticToken::OnSurfaceVariant
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::Error
    );
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.error)
    );

    // Focus widens the border but the error colour still wins (after the
    // 167 ms border transition settles).
    focus(&mut app, field, FocusCause::Pressed);
    tick(&mut app, Duration::from_millis(167));
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::bottom(Val::Px(2.0))
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::Error
    );

    // Clearing the error swaps back to the helper text; focus now wins.
    with_field_state(&mut app, field, |state| {
        state.error_text.clear();
        state.error_decoration = false;
    });
    tick(&mut app, Duration::ZERO);
    assert!(!field_state(&app, field).is_error());
    let helper = find_text(&app, field, "Helper").expect("helper text");
    assert_eq!(
        component::<ThemeTextColor>(&app, helper).0,
        SemanticToken::OnSurfaceVariant
    );
    assert_matches!(find_text(&app, field, "Required"), None);
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::Primary
    );

    blur(&mut app);
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::OnSurfaceVariant
    );
}

/// `Shift+Arrow`/`Shift+Home`/`Shift+End` extend the selection, plain arrows
/// collapse it, `Control+Arrow` moves by word, and typing replaces the
/// selection.
///
/// Sources: Flutter's `DefaultTextEditingShortcuts`
/// (`default_text_editing_shortcuts.dart:190-260`):
/// `ExtendSelectionByCharacterIntent(collapseSelection: true)` for plain
/// arrows, `ExtendSelectionByCharacterIntent(collapseSelection: false)` for
/// `Shift+Arrow`, `ExtendSelectionToNextWordBoundaryIntent` for `Control+Arrow`,
/// and `ReplaceTextIntent` when typing over a selection.
#[test]
fn shift_arrow_word_shortcuts_extend_selection_and_typing_replaces_it() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Selection")
            .value("foo bar baz")
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, field, FocusCause::Pressed);

    press_logical_key(&mut app, KeyCode::End, Key::End);
    assert_eq!(field_state(&app, field).cursor, 11);

    press_with_modifiers(
        &mut app,
        KeyCode::ArrowLeft,
        Key::ArrowLeft,
        &[KeyCode::ShiftLeft],
    );
    let state = field_state(&app, field);
    assert_eq!(state.selection, Some((10, 11)));
    assert_eq!(
        state.cursor, 10,
        "the selection extent moves, not the cursor"
    );
    assert_eq!(state.selected_text(), Some("z"));

    press_with_modifiers(
        &mut app,
        KeyCode::ArrowLeft,
        Key::ArrowLeft,
        &[KeyCode::ShiftLeft],
    );
    assert_eq!(field_state(&app, field).selection, Some((9, 11)));

    // `Shift+Control+ArrowLeft` extends by word.
    press_with_modifiers(
        &mut app,
        KeyCode::ArrowLeft,
        Key::ArrowLeft,
        &[KeyCode::ShiftLeft, KeyCode::ControlLeft],
    );
    assert_eq!(field_state(&app, field).selected_text(), Some("baz"));
    press_with_modifiers(
        &mut app,
        KeyCode::ArrowLeft,
        Key::ArrowLeft,
        &[KeyCode::ShiftLeft, KeyCode::ControlLeft],
    );
    assert_eq!(field_state(&app, field).selected_text(), Some("bar baz"));

    // A plain arrow collapses the selection to its logical start.
    press_logical_key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    let state = field_state(&app, field);
    assert_eq!(state.selection, None);
    assert_eq!(state.cursor, 4);

    // `Control+ArrowRight` moves to the end of the next word.
    press_with_modifiers(
        &mut app,
        KeyCode::ArrowRight,
        Key::ArrowRight,
        &[KeyCode::ControlLeft],
    );
    assert_eq!(field_state(&app, field).cursor, 7);

    // `Shift+End` extends to the end of the document; typing replaces it.
    press_with_modifiers(&mut app, KeyCode::End, Key::End, &[KeyCode::ShiftLeft]);
    assert_eq!(field_state(&app, field).selection, Some((7, 11)));
    type_text(&mut app, "x");
    let state = field_state(&app, field);
    assert_eq!(state.value, "foo barx");
    assert_eq!(state.selection, None);
    assert_eq!(state.cursor, 8);

    // `Shift+Home` extends backwards to offset zero.
    press_with_modifiers(&mut app, KeyCode::Home, Key::Home, &[KeyCode::ShiftLeft]);
    assert_eq!(field_state(&app, field).selection, Some((0, 8)));

    // `Ctrl+A` selects everything and typing replaces the complete value.
    press_select_all(&mut app);
    assert_eq!(field_state(&app, field).selection, Some((0, 8)));
    type_text(&mut app, "y");
    assert_eq!(field_state(&app, field).value, "y");
}

/// The opt-in clear action only appears while the field is focused, editable,
/// and non-empty; activating it clears the value and keeps focus.
#[test]
fn clear_button_clears_the_field_without_dropping_focus() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Clear")
            .value("abc")
            .clear_button(true)
            .spawn(parent, theme)
    });
    let read_only = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Locked")
            .value("abc")
            .read_only(true)
            .clear_button(true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let button = find_marked::<Md3TextFieldClearButton>(&app, field).expect("clear button");
    assert_eq!(
        component::<Md3A11yMeta>(&app, button).label.as_deref(),
        Some("Clear")
    );
    assert_eq!(
        component::<Visibility>(&app, button),
        Visibility::Hidden,
        "a blurred field hides the trailing action"
    );

    focus(&mut app, field, FocusCause::Pressed);
    tick(&mut app, Duration::ZERO);
    assert_eq!(component::<Visibility>(&app, button), Visibility::Inherited);

    let changed = observe_text_changed(&mut app, field);
    click_pointer(&mut app, button);
    tick(&mut app, Duration::ZERO);
    let state = field_state(&app, field);
    assert_eq!(state.value, "");
    assert_eq!(state.cursor, 0);
    assert_eq!(*changed.lock().expect("text log"), vec![String::new()]);
    assert!(state.focused, "clearing keeps the field focused");
    assert_eq!(
        component::<Visibility>(&app, button),
        Visibility::Hidden,
        "an empty field hides the trailing action again"
    );

    // A read-only field never advertises a mutating action.
    focus(&mut app, read_only, FocusCause::Pressed);
    tick(&mut app, Duration::ZERO);
    let ro_button =
        find_marked::<Md3TextFieldClearButton>(&app, read_only).expect("read-only clear button");
    assert_eq!(component::<Visibility>(&app, ro_button), Visibility::Hidden);
}

/// A driver-style clear press must not lose the click to hiding the button.
///
/// Pressing the clear action moves [`InputFocus`] onto the (`TabIndex`)
/// button; the field must still count as focused while the press is held,
/// otherwise `sync_clear_actions_system` sets `Display::None` before the
/// release and picking never synthesizes a `PointerClick` for the button
/// (an earlier replay's `text_field_focus_and_clear` failure, where the
/// release landed on the field instead). After the click the value is empty
/// and focus is back on the native editor, not the hidden button.
#[test]
fn clear_button_survives_the_pointer_focus_steal_of_its_own_press() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .value("ABC-123")
            .clear_button(true)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let button = find_marked::<Md3TextFieldClearButton>(&app, field).expect("clear button");
    let glyph = find_text(&app, field, "\u{E5CD}").expect("clear glyph");
    let native = find_marked::<Md3NativeTextInput>(&app, field).expect("native editor");

    focus(&mut app, field, FocusCause::Pressed);
    assert_eq!(component::<Visibility>(&app, button), Visibility::Inherited);

    let changed = observe_text_changed(&mut app, field);
    press_clear_glyph(&mut app, glyph, button);
    // Mid-press, with focus sitting on the button itself, the field's
    // focused state and the action's visibility must survive until release.
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(button));
    assert!(
        field_state(&app, field).focused,
        "pressing clear keeps the field focused"
    );
    assert_eq!(
        component::<Visibility>(&app, button),
        Visibility::Inherited,
        "a pressed clear button must not hide before the release"
    );

    release_clear_glyph(&mut app, glyph);
    tick(&mut app, Duration::ZERO);
    let state = field_state(&app, field);
    assert_eq!(state.value, "");
    assert_eq!(*changed.lock().expect("text log"), vec![String::new()]);
    assert!(state.focused, "clearing keeps the field focused");
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(native),
        "focus returns to the native editor, not the hidden button"
    );
    assert_eq!(component::<Visibility>(&app, button), Visibility::Hidden);
}

/// The selection toolbar renders Flutter's 44 dp pill with one button per
/// action and reports the activated intent on the toolbar entity.
///
/// Sources: `text_selection_toolbar.dart:24, 765-800`
/// (`_kToolbarHeight = 44`, radius `_kToolbarHeight / 2`, `surface` fill,
/// elevation 1), `text_selection_toolbar_text_button.dart:31-63` (14.5 dp end
/// and 9.5 dp middle padding), and `text_selection.dart:173-290` (the
/// cut/copy/paste/select-all callbacks).
#[test]
fn selection_toolbar_spawns_actions_and_emits_requests() {
    let mut app = test_app();
    let toolbar = spawn_ui(&mut app, |parent, theme| {
        Md3TextSelectionToolbar::new()
            .actions([
                Md3TextSelectionAction::Cut,
                Md3TextSelectionAction::Copy,
                Md3TextSelectionAction::SelectAll,
            ])
            .spawn(parent, theme)
    });
    settle(&mut app);

    let node = component::<Node>(&app, toolbar);
    assert_eq!(node.height, Val::Px(44.0));
    assert_eq!(node.border_radius, BorderRadius::all(Val::Px(22.0)));
    assert_eq!(
        component::<ThemeElevation>(&app, toolbar).level,
        ElevationLevel::Level1
    );
    assert_eq!(
        component::<ThemeBackgroundColor>(&app, toolbar).0,
        SemanticToken::Surface
    );

    let buttons: Vec<Entity> = children_of(&app, toolbar);
    assert_eq!(buttons.len(), 3);
    let actions: Vec<Md3TextSelectionAction> = buttons
        .iter()
        .map(|button| component::<Md3TextSelectionToolbarButton>(&app, *button).action)
        .collect();
    assert_eq!(
        actions,
        [
            Md3TextSelectionAction::Cut,
            Md3TextSelectionAction::Copy,
            Md3TextSelectionAction::SelectAll
        ]
    );
    assert_matches!(find_text(&app, toolbar, "Copy"), Some(_));
    assert_matches!(find_text(&app, toolbar, "Select all"), Some(_));
    // First button uses the 14.5/9.5 end/middle padding pair.
    let first_margin = component::<Node>(&app, buttons[0]).margin;
    assert_eq!(first_margin.left, Val::Px(14.5));
    assert_eq!(first_margin.right, Val::Px(9.5));
    let last_margin = component::<Node>(&app, buttons[2]).margin;
    assert_eq!(last_margin.left, Val::Px(9.5));
    assert_eq!(last_margin.right, Val::Px(14.5));

    let requested = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&requested);
    app.world_mut().entity_mut(toolbar).observe(
        move |event: On<Md3TextSelectionActionRequested>| {
            sink.lock().expect("action log").push(event.action);
        },
    );
    click_pointer(&mut app, buttons[1]);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        *requested.lock().expect("action log"),
        vec![Md3TextSelectionAction::Copy]
    );
}

/// The caret blink phase is per field: gaining focus shows the caret
/// immediately even when the global clock sits in the blink-off half, and
/// the hidden half only arrives 500 ms after the focus gain.
///
/// Sources: `EditableText._startCursorBlink` resets the blink controller to
/// visible on focus (`editable_text.dart:4911`).
#[test]
fn caret_blink_phase_resets_on_focus_gain() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Caret").spawn(parent, theme)
    });
    settle(&mut app);
    let caret = find_marked::<Md3TextFieldCaret>(&app, field).expect("caret");

    // Advance the global clock into the blink-off half while blurred.
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    assert_eq!(
        app.world().entity(caret).get::<Visibility>(),
        Some(&Visibility::Hidden)
    );

    // Focus gain resets the phase: visible at once, at any global phase.
    focus(&mut app, field, FocusCause::Pressed);
    assert_eq!(
        app.world().entity(caret).get::<Visibility>(),
        Some(&Visibility::Inherited),
        "focus gain shows the caret immediately"
    );

    // 600 ms after the gain the per-field phase is in its hidden half.
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        app.world().entity(caret).get::<Visibility>(),
        Some(&Visibility::Hidden),
        "the blink-off half starts 500 ms after focus, not on the global clock"
    );
}

/// An outlined field lerps its border from the unfocused `outline` side to
/// the focused 2 dp `primary` side over 167 ms.
///
/// Sources: `_BorderContainer` border tween (`input_decorator.dart:222-251`)
/// over `_InputBorderTween.receive`/`BorderSide.lerp` (`input_border.dart:
/// 214-232`) and the M3 `outlineBorder` defaults (`input_decorator.dart:
/// 5989-6009`).
#[test]
fn outlined_border_lerps_from_outline_to_primary_over_167ms() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Place")
            .variant(Md3TextFieldVariant::Outlined)
            .spawn(parent, theme)
    });
    settle(&mut app);

    focus(&mut app, field, FocusCause::Pressed);
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::new(Val::Px(1.0), Val::Px(1.0), Val::Px(1.0), Val::Px(1.0)),
        "frozen focus frame keeps the unfocused 1 dp outline (top edge on the notch segments)"
    );
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.outline)
    );

    tick(&mut app, Duration::from_millis(83));
    let Val::Px(mid_width) = component::<Node>(&app, text_field_container(&app, field))
        .border
        .left
    else {
        panic!("expected a px border width");
    };
    assert!(
        (mid_width - 1.775).abs() < 0.02,
        "outline width halfway through, got {mid_width}"
    );
    let mid_color = component::<BorderColor>(&app, field).top;
    assert!(
        !color_close(mid_color, scheme.outline) && !color_close(mid_color, scheme.primary),
        "outline colour is intermediate halfway through, got {mid_color:?}"
    );

    tick(&mut app, Duration::from_millis(84));
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::new(Val::Px(2.0), Val::Px(2.0), Val::Px(2.0), Val::Px(2.0))
    );
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.primary)
    );
}

/// Blurring in the same frame the hover endpoint changes must not
/// freeze the border at `primary`: the endpoint tween (restarted by
/// the hover loss while focus is settled) used to hijack the whole
/// 167 ms reverse, while Flutter's single border controller lerps
/// from the painted side through the flipped curve.
///
/// Sources: `_BorderContainer` (`input_decorator.dart:222-251`) and
/// the M3 filled indicators (`input_decorator.dart:5966-6009`).
#[test]
fn blur_border_reverse_is_not_hijacked_by_hover_endpoint_tween() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    settle(&mut app);

    app.world_mut()
        .entity_mut(field)
        .insert(bevy::picking::hover::PickingInteraction::Hovered);
    focus(&mut app, field, FocusCause::Navigated);
    tick(&mut app, Duration::from_millis(167));
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.primary),
        "settled focused border"
    );

    // Pointer leaves (unfocused endpoint: hovered `onSurface` ->
    // resting `onSurfaceVariant`) in the same batch as the blur.
    app.world_mut()
        .entity_mut(field)
        .insert(bevy::picking::hover::PickingInteraction::None);
    blur(&mut app);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_millis(100));
    let mid = component::<BorderColor>(&app, field).top.to_srgba();
    let primary = scheme.primary.to_srgba();
    let resting = scheme.on_surface_variant.to_srgba();
    let dist = |a: f32, b: f32| (a - b).abs();
    let to_primary = dist(mid.red, primary.red) + dist(mid.blue, primary.blue);
    let to_resting = dist(mid.red, resting.red) + dist(mid.blue, resting.blue);
    assert!(
        to_resting < to_primary,
        "100 ms into the reverse the border sits near the resting colour, got {mid:?}"
    );

    tick(&mut app, Duration::from_millis(67));
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.on_surface_variant),
        "settled unfocused border"
    );
}

/// The icon does not follow the text scale, because its button does not.
#[test]
fn clear_button_shows_the_close_icon() {
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().text_scale = 2.0;
    let field = |app: &mut App, dense| {
        spawn_ui(app, |parent, theme| {
            let field = Md3TextField::new("Name").value("A").clear_button(true);
            field.is_dense(dense).spawn(parent, theme)
        })
    };
    let search = spawn_ui(&mut app, |parent, theme| {
        let search = Md3Search::new().query("docu").clear_button(true);
        search.spawn(parent, theme)
    });
    for (owner, size) in [
        (field(&mut app, false), 24.0),
        (field(&mut app, true), 18.0),
        (search, 24.0),
    ] {
        settle(&mut app);
        let icon = descendants(&app, owner)
            .into_iter()
            .find(|entity| {
                let icon = app.world().get::<Md3ButtonIcon>(*entity);
                icon.is_some_and(|icon| icon.icon == Md3IconId::Close)
            })
            .expect("clear icon");
        assert_eq!(
            component::<TextFont>(&app, icon).font_size,
            FontSize::Px(size)
        );
        assert_eq!(component::<Text>(&app, icon).0, "\u{E5CD}");
    }
}

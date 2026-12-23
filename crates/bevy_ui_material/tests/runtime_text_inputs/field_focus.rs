use super::common::{
    component, field_state, hit_data, interaction, pointer, press_key, settle, spawn_ui, test_app,
    text_field_container, tick,
};

use super::{EPSILON, blur, click_pointer, find_marked, focus};

use bevy::app::App;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::keyboard::KeyCode;

use bevy::input_focus::{FocusCause, FocusGained, InputFocus};
use bevy::picking::events::{PointerClick, PointerPress, PointerRelease};
use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{Node, Visibility};

use bevy::ui::{BorderColor, Outline, UiRect, Val};

use bevy::input_focus::tab_navigation::TabIndex;

use bevy_ui_material::components::text_inputs::{
    Md3InputBorder, Md3NativeTextInput, Md3TextField, Md3TextFieldCaret,
    Md3TextFieldPlaceholderText, Md3TextFieldState, Md3TextFieldValueText, Md3TextFieldVariant,
};

use bevy_ui_material::core::a11y::{Md3FocusRing, Md3FocusTraversal};

use bevy_ui_material::core::interaction::Md3LongPress;

use bevy_ui_material::{
    Md3InputBorderSpec, Md3InputDecorationThemeData, Md3Theme, SemanticToken, ThemeBorderColor,
};

/// Observes `FocusGained` and records the causes that reached the widget.
fn observe_focus_gained(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<FocusCause>>> {
    let causes = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&causes);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<FocusGained>| {
            sink.lock().expect("focus log").push(event.cause);
        });
    causes
}

/// Clicking a field focuses it through `ChildOf` resolution and paints the
/// Material focus indicator (3 dp ring, 2 dp offset, `secondary`).
///
/// Sources:
/// * `on_text_input_click` walks [`ChildOf`] and focuses the native
///   [`Md3NativeTextInput`] mirror with `FocusCause::Pressed`.
/// * `sync_text_field_visuals_system` maps native focus back to the owning
///   shell and mirrors it into `Md3InteractionState::focused`.
/// * `sync_focus_ring_system`/`sync_focus_ring_visual_system` paint a 3 dp
///   `Outline` offset by 2 dp in `secondary` (`src/core/a11y.rs`).
/// * `sync_text_field_visuals_system` doubles the border and switches it to
///   `Primary` while focused; both width and colour lerp over the 167 ms
///   focus transition (see the transition test), so this test advances the
///   clock by the full duration before asserting the settled 2 dp border.
#[test]
fn click_focuses_field_with_pressed_cause_and_suppresses_the_ring() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let filled = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    let outlined = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Place")
            .variant(Md3TextFieldVariant::Outlined)
            .spawn(parent, theme)
    });
    settle(&mut app);

    assert_eq!(app.world().resource::<InputFocus>().get(), None);
    assert!(!field_state(&app, filled).focused);
    assert!(!interaction(&app, filled).focused);

    // The click lands on the value text child, so this also proves the owner
    // resolution through `ChildOf` rather than a direct root click.
    let value_child = find_marked::<Md3TextFieldValueText>(&app, filled).expect("value text");
    assert_ne!(value_child, filled, "the value text is a separate child");
    let gained = observe_focus_gained(&mut app, value_child);
    click_pointer(&mut app, value_child);
    // Two extra frames: the ring becomes visible in the first and the
    // deferred `Outline` insert lands before the second.
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);

    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(value_child),
        "the click focuses the native text input, not the owner shell"
    );
    assert_eq!(
        *gained.lock().expect("focus log"),
        vec![FocusCause::Pressed],
        "pointer focus is reported with FocusCause::Pressed"
    );
    assert!(field_state(&app, filled).focused);
    assert!(interaction(&app, filled).focused);
    assert!(
        (interaction(&app, filled).state_layer_alpha() - 0.10).abs() < EPSILON,
        "focused resolves the 10 % state layer"
    );

    // Flutter's `FocusHighlightMode.traditional` only paints the indicator for
    // keyboard navigation. The click focuses the field but keeps the ring
    // hidden, so no 3 dp outline is painted yet.
    let ring = component::<Md3FocusRing>(&app, filled);
    assert!(
        !ring.is_visible(),
        "pointer focus never paints the focus ring"
    );
    assert!(
        app.world()
            .get::<Outline>(filled)
            .is_none_or(|outline| outline.width == Val::Px(0.0)),
        "the suppressed ring never paints a visible outline"
    );

    // The next keyboard traversal restores the 3 dp secondary outline.
    app.world_mut().resource_mut::<Md3FocusTraversal>().order = vec![filled];
    press_key(&mut app, KeyCode::Tab);
    let ring = component::<Md3FocusRing>(&app, filled);
    assert!(ring.is_visible());
    assert!((ring.width_dp - 3.0).abs() < EPSILON);
    assert!((ring.offset_dp - 2.0).abs() < EPSILON);
    let outline = component::<Outline>(&app, filled);
    assert_eq!(outline.width, Val::Px(3.0));
    assert_eq!(outline.offset, Val::Px(2.0));
    assert_eq!(outline.color, scheme.secondary);

    // Filled: bottom-only indicator, 2 dp, `primary` once the 167 ms
    // border transition settles.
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

    // Outlined: full 2 dp outline in `primary`.
    let outlined_native = find_marked::<Md3NativeTextInput>(&app, outlined).expect("native mirror");
    click_pointer(&mut app, outlined);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_millis(167));
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(outlined_native)
    );
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, outlined)).border,
        UiRect::new(Val::Px(2.0), Val::Px(2.0), Val::Px(2.0), Val::Px(2.0))
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, outlined).0,
        SemanticToken::Primary
    );
    assert!(
        !interaction(&app, filled).focused,
        "focus is exclusive: the first field loses the interaction flag"
    );
}

/// A mouse press held on the placeholder text child (not the native editor
/// mirror) keeps the field focused for the whole hold and emits
/// [`Md3LongPress`] once the 500 ms threshold crosses — the parity-gate
/// `text_field_mouse_long_press_focus` shape.
///
/// Sources: Flutter's `TextField` mouse long-press test ("Mouse long press
/// is just like a tap") focuses the field on pointer down; the crate's
/// [`Md3LongPress`] latch mirrors the ripple runtime's
/// `Md3TouchGestureState` condition (`kLongPressTimeout` = 500 ms,
/// `gestures/constants.dart:29`), and focus-within resolution in
/// `sync_text_field_visuals_system` counts any descendant focus (here the
/// placeholder child Bevy's press handling lands focus on) as the owner
/// being focused, instead of blurring the field mid-hold.
#[test]
fn mouse_long_press_on_placeholder_child_keeps_focus_and_emits_long_press() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .placeholder("Ada Lovelace")
            .spawn(parent, theme)
    });
    settle(&mut app);

    let placeholder =
        find_marked::<Md3TextFieldPlaceholderText>(&app, field).expect("placeholder text child");
    let long_presses = Arc::new(AtomicUsize::new(0));
    {
        let counter = Arc::clone(&long_presses);
        app.world_mut()
            .entity_mut(field)
            .observe(move |_: On<Md3LongPress>| {
                counter.fetch_add(1, Ordering::SeqCst);
            });
    }

    // Press lands on the placeholder child; simulate the picking backend by
    // reporting the child pressed and landing `InputFocus` on it (the
    // non-native descendant the press handler picks on an empty field).
    app.world_mut().trigger(PointerPress {
        entity: placeholder,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.world_mut()
        .entity_mut(placeholder)
        .insert(PickingInteraction::Pressed);
    focus(&mut app, placeholder, FocusCause::Pressed);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(placeholder),
        "focus sits on the placeholder child during the hold"
    );
    assert!(
        field_state(&app, field).focused,
        "descendant focus counts as owner-focused while pressed"
    );

    // Hold past the 500 ms long-press threshold (250 ms per tick is the
    // virtual-clock clamp): still focused, exactly one long-press event.
    tick(&mut app, Duration::from_millis(250));
    assert_eq!(
        long_presses.load(Ordering::SeqCst),
        0,
        "no long press before the threshold"
    );
    tick(&mut app, Duration::from_millis(250));
    assert_eq!(
        long_presses.load(Ordering::SeqCst),
        1,
        "long press emits at the threshold"
    );
    assert!(
        field_state(&app, field).focused,
        "owner stays focused during the hold"
    );
    assert!(interaction(&app, field).focused);

    // Release: the click lands in the same gesture, focus moves to the
    // native editor, and no second long press matures afterwards.
    app.world_mut()
        .entity_mut(placeholder)
        .insert(PickingInteraction::Hovered);
    app.world_mut().trigger(PointerClick {
        entity: placeholder,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    app.world_mut().trigger(PointerRelease {
        entity: placeholder,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    tick(&mut app, Duration::from_millis(250));
    assert_eq!(
        long_presses.load(Ordering::SeqCst),
        1,
        "no second long press after release"
    );
    assert!(field_state(&app, field).focused, "release keeps focus");
    assert!(interaction(&app, field).focused);
}

/// The caret is painted only while the input is focused, blinks on a one-second
/// period, and stays steadily visible under Reduced Motion.
#[test]
fn caret_blinks_with_focus_and_holds_still_under_reduced_motion() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Caret").spawn(parent, theme)
    });
    settle(&mut app);

    let caret = find_marked::<Md3TextFieldCaret>(&app, field).expect("caret node");
    assert_eq!(
        app.world().entity(caret).get::<Visibility>(),
        Some(&Visibility::Hidden),
        "the caret is hidden while the field is blurred"
    );

    focus(&mut app, field, FocusCause::Pressed);
    assert_eq!(
        app.world().entity(caret).get::<Visibility>(),
        Some(&Visibility::Inherited),
        "focus shows the caret"
    );

    // `Time<Virtual>` clamps a single delta to 250 ms, so accumulate the blink
    // period in 200 ms steps.
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(200));
    }
    assert_eq!(
        app.world().entity(caret).get::<Visibility>(),
        Some(&Visibility::Hidden),
        "the caret blinks off in the second half of the period"
    );
    for _ in 0..4 {
        tick(&mut app, Duration::from_millis(200));
    }
    assert_eq!(
        app.world().entity(caret).get::<Visibility>(),
        Some(&Visibility::Inherited),
        "the caret blinks back on"
    );

    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        app.world().entity(caret).get::<Visibility>(),
        Some(&Visibility::Inherited),
        "Reduced Motion keeps the caret steadily visible"
    );
}

/// Focus loss restores the 1 dp enabled border, hides the ring, and clears the
/// interaction state.
///
/// Sources: `sync_focus_ring_system` and the filled default border
/// `OnSurfaceVariant`/1 dp.
#[test]
fn focus_loss_restores_border_ring_and_interaction_state() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    settle(&mut app);

    click_pointer(&mut app, field);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert!(interaction(&app, field).focused);
    assert!(
        !component::<Md3FocusRing>(&app, field).is_visible(),
        "pointer focus never paints the ring"
    );
    app.world_mut().resource_mut::<Md3FocusTraversal>().order = vec![field];
    press_key(&mut app, KeyCode::Tab);
    assert!(
        component::<Md3FocusRing>(&app, field).is_visible(),
        "keyboard traversal paints the ring"
    );
    // Settle the 167 ms focus transition so the blur below reverses the
    // border from its fully focused 2 dp state.
    tick(&mut app, Duration::from_millis(167));

    blur(&mut app);
    tick(&mut app, Duration::from_millis(167));

    assert_eq!(app.world().resource::<InputFocus>().get(), None);
    assert!(!field_state(&app, field).focused);
    assert!(!interaction(&app, field).focused);
    assert!(!component::<Md3FocusRing>(&app, field).is_visible());
    assert_eq!(
        component::<Outline>(&app, field).width,
        Val::Px(0.0),
        "an invisible ring collapses the outline instead of removing it"
    );
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::bottom(Val::Px(1.0))
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::OnSurfaceVariant
    );
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.on_surface_variant)
    );
}

/// Asserts the keyboard focus ring paints nothing on `field`.
fn assert_no_visible_ring(app: &App, field: Entity) {
    let ring = component::<Md3FocusRing>(app, field);
    assert!(!ring.is_visible(), "no visible focus ring");
    assert!(
        app.world()
            .get::<Outline>(field)
            .is_none_or(|outline| outline.width == Val::Px(0.0)),
        "no visible ring outline is painted"
    );
}

/// Keyboard focus on an outlined field paints the 2 dp `primary` outline
/// border but no keyboard focus ring: the ring would cut through the
/// floated label sitting on the top border, and the border change already
/// signals focus (Flutter draws no ring on text fields).
#[test]
fn outlined_field_keyboard_focus_shows_border_without_ring() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Place")
            .variant(Md3TextFieldVariant::Outlined)
            .spawn(parent, theme)
    });
    settle(&mut app);

    app.world_mut().resource_mut::<Md3FocusTraversal>().order = vec![field];
    press_key(&mut app, KeyCode::Tab);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_millis(167));

    assert!(field_state(&app, field).focused, "Tab reaches the field");
    assert!(interaction(&app, field).focused);
    assert_no_visible_ring(&app, field);
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::new(Val::Px(2.0), Val::Px(2.0), Val::Px(2.0), Val::Px(2.0))
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::Primary
    );
}

/// Filled, borderless, and undecorated fields have no outline border that
/// changes on focus, so they keep the keyboard focus ring.
#[test]
fn filled_borderless_and_undecorated_fields_keep_keyboard_focus_ring() {
    let mut app = test_app();
    let filled = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    let borderless = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .border(Md3InputBorder::None)
            .spawn(parent, theme)
    });
    let undecorated = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Bare")
            .decoration_enabled(false)
            .spawn(parent, theme)
    });
    settle(&mut app);

    for field in [filled, borderless, undecorated] {
        app.world_mut().resource_mut::<Md3FocusTraversal>().order = vec![field];
        press_key(&mut app, KeyCode::Tab);
        tick(&mut app, Duration::ZERO);
        assert!(field_state(&app, field).focused, "Tab reaches the field");
        let ring = component::<Md3FocusRing>(&app, field);
        assert!(ring.is_visible(), "keyboard focus paints the ring");
        let outline = component::<Outline>(&app, field);
        assert_eq!(outline.width, Val::Px(3.0));
        assert_eq!(outline.offset, Val::Px(2.0));
    }
}

/// Disabling and re-enabling an outlined field must not bring the focus
/// ring back: the re-enabled field regains its tab stop, and keyboard
/// focus still shows only the 2 dp focus border.
#[test]
fn disable_then_enable_outlined_field_does_not_restore_ring() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Place")
            .variant(Md3TextFieldVariant::Outlined)
            .spawn(parent, theme)
    });
    settle(&mut app);

    app.world_mut().resource_mut::<Md3FocusTraversal>().order = vec![field];
    press_key(&mut app, KeyCode::Tab);
    tick(&mut app, Duration::from_millis(167));
    assert_no_visible_ring(&app, field);

    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .enabled = false;
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert!(
        app.world().get::<Md3FocusRing>(field).is_none(),
        "a disabled field parks its focus ring"
    );
    assert!(
        app.world().get::<TabIndex>(field).is_none(),
        "a disabled field leaves the tab order"
    );

    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .enabled = true;
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert!(
        app.world().get::<TabIndex>(field).is_some(),
        "re-enabling restores the tab stop"
    );

    press_key(&mut app, KeyCode::Tab);
    tick(&mut app, Duration::from_millis(167));
    assert!(
        field_state(&app, field).focused,
        "Tab reaches the field again"
    );
    assert_no_visible_ring(&app, field);
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::new(Val::Px(2.0), Val::Px(2.0), Val::Px(2.0), Val::Px(2.0))
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::Primary
    );
}

/// Switching the variant at runtime toggles the ring: a filled field
/// switched to outlined loses the ring to its 2 dp outline border, and
/// switching back restores the ring.
#[test]
fn runtime_variant_switch_toggles_ring_suppression() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").spawn(parent, theme)
    });
    settle(&mut app);

    app.world_mut().resource_mut::<Md3FocusTraversal>().order = vec![field];
    press_key(&mut app, KeyCode::Tab);
    tick(&mut app, Duration::from_millis(167));
    assert!(
        component::<Md3FocusRing>(&app, field).is_visible(),
        "filled field paints the ring"
    );

    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .variant = Md3TextFieldVariant::Outlined;
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_millis(167));
    assert_no_visible_ring(&app, field);
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::new(Val::Px(2.0), Val::Px(2.0), Val::Px(2.0), Val::Px(2.0))
    );

    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .variant = Md3TextFieldVariant::Filled;
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_millis(167));
    assert!(
        component::<Md3FocusRing>(&app, field).is_visible(),
        "switching back to filled restores the ring"
    );
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::bottom(Val::Px(2.0))
    );
}

/// Builds one themed outline border spec (kind, colour role, side width).
const fn outline_spec(color: SemanticToken, width_dp: f32) -> Md3InputBorderSpec {
    Md3InputBorderSpec::new()
        .with_kind(Md3InputBorder::Outline)
        .with_color(color)
        .with_width_dp(width_dp)
}

/// An outlined field whose themed focused border is identical to its
/// enabled border has no visible focus change of its own, so it keeps the
/// keyboard ring. A runtime theme change that makes the focused border
/// differ suppresses the ring again, and a width-0 focused border (which
/// paints nothing on focus) restores it.
#[test]
fn outlined_field_with_unchanging_themed_focus_border_keeps_ring() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .input_decoration_theme = Some(Md3InputDecorationThemeData {
        enabled_border: Some(outline_spec(SemanticToken::Outline, 1.0)),
        focused_border: Some(outline_spec(SemanticToken::Outline, 1.0)),
        ..Md3InputDecorationThemeData::default()
    });
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Place")
            .variant(Md3TextFieldVariant::Outlined)
            .spawn(parent, theme)
    });
    settle(&mut app);

    app.world_mut().resource_mut::<Md3FocusTraversal>().order = vec![field];
    press_key(&mut app, KeyCode::Tab);
    tick(&mut app, Duration::from_millis(167));
    assert!(
        component::<Md3FocusRing>(&app, field).is_visible(),
        "identical themed borders keep the ring"
    );
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::Outline
    );

    // Runtime theme change: the focused border now differs, so the field
    // signals focus itself and the ring stands down.
    if let Some(theme_data) = app
        .world_mut()
        .resource_mut::<Md3Theme>()
        .input_decoration_theme
        .as_mut()
    {
        theme_data.focused_border = Some(outline_spec(SemanticToken::Primary, 2.0));
    }
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_millis(167));
    assert_no_visible_ring(&app, field);
    assert_eq!(
        component::<ThemeBorderColor>(&app, field).0,
        SemanticToken::Primary
    );
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::new(Val::Px(2.0), Val::Px(2.0), Val::Px(2.0), Val::Px(2.0))
    );

    // A width-0 focused border paints nothing on focus: a keyboard user
    // would see no focus at all, so the ring returns.
    if let Some(theme_data) = app
        .world_mut()
        .resource_mut::<Md3Theme>()
        .input_decoration_theme
        .as_mut()
    {
        theme_data.focused_border = Some(outline_spec(SemanticToken::Primary, 0.0));
    }
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_millis(167));
    assert!(
        component::<Md3FocusRing>(&app, field).is_visible(),
        "width-0 focused border keeps the ring"
    );
}

/// Tab traversal still reaches an outlined field (and steps past it
/// correctly): the tab stop, focus flag, and interaction state are
/// unchanged by the missing ring.
#[test]
fn tab_traversal_reaches_outlined_field() {
    let mut app = test_app();
    let first = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("First").spawn(parent, theme)
    });
    let second = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Second")
            .variant(Md3TextFieldVariant::Outlined)
            .spawn(parent, theme)
    });
    settle(&mut app);

    app.world_mut().resource_mut::<Md3FocusTraversal>().order = vec![first, second];
    press_key(&mut app, KeyCode::Tab);
    tick(&mut app, Duration::ZERO);
    assert!(
        field_state(&app, first).focused,
        "first Tab reaches the first field"
    );
    assert!(!field_state(&app, second).focused);

    press_key(&mut app, KeyCode::Tab);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_millis(167));
    assert!(
        field_state(&app, second).focused,
        "second Tab reaches the outlined field"
    );
    assert!(interaction(&app, second).focused);
    assert!(
        app.world().get::<TabIndex>(second).is_some(),
        "the outlined field keeps its tab stop"
    );
    assert_no_visible_ring(&app, second);
}

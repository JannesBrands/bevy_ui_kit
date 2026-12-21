use super::common::{
    color_close, component, settle, spawn_ui, test_app, text_content, text_field_container, tick,
    type_text,
};

use super::{EPSILON, blur, click_pointer, find_marked, focus, with_field_state};

use bevy::app::App;
use bevy::color::Alpha;
use std::time::Duration;

use bevy::ecs::entity::Entity;

use bevy::input_focus::FocusCause;

use bevy::prelude::Node;

use bevy::text::{FontSize, TextColor, TextFont};

use bevy::ui::{BorderColor, UiRect, UiTransform, Val};

use bevy_ui_material::components::text_inputs::{
    Md3TextField, Md3TextFieldCounterText, Md3TextFieldLabelText, Md3TextFieldMotion,
    Md3TextFieldPlaceholderText, Md3TextFieldValueText,
};

use bevy_ui_material::{Md3Theme, SemanticToken, ThemeTextColor};

/// Returns the pixel font size of a text entity.
fn font_px(app: &App, entity: Entity) -> f32 {
    match component::<TextFont>(app, entity).font_size {
        FontSize::Px(px) => px,
        other => panic!("expected a pixel font size, got {other:?}"),
    }
}

/// Returns the vertical translation of a UI node in logical pixels.
fn translate_y(app: &App, entity: Entity) -> f32 {
    let transform = component::<UiTransform>(app, entity);
    match transform.translation.y {
        Val::Px(px) => px,
        other => panic!("expected a pixel translation, got {other:?}"),
    }
}

/// Focus animates the label over Flutter's 167 ms `fastOutSlowIn` transition
/// (flipped curve in reverse); the character counter has no pulse in Flutter
/// and keeps its resting colour while typing. Reduced Motion resolves the
/// transition immediately.
///
/// Sources: Flutter's `InputDecorator` animates the floating label over
/// `_kTransitionDuration = 167 ms` (`input_decorator.dart:40, 2021`) through
/// `Curves.fastOutSlowIn` with a flipped reverse curve; at 83 ms the eased
/// travel is already `fastOutSlowIn(0.5) ≈ 0.775`, not the `Standard` curve
/// midpoint. The runtime brief requires the end state without a frame delay
/// under Reduced Motion.
#[test]
fn label_and_counter_transitions_respect_duration_and_reduced_motion() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Motion")
            .placeholder("Value")
            .max_chars(3)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    let counter = find_marked::<Md3TextFieldCounterText>(&app, field).expect("counter");
    assert!(color_close(
        component::<TextColor>(&app, label).0,
        scheme.on_surface_variant
    ));
    assert!(color_close(
        component::<TextColor>(&app, counter).0,
        scheme.on_surface_variant
    ));
    assert_eq!(
        component::<Md3TextFieldMotion>(&app, field).focus_progress(),
        0.0
    );

    // Click focus with frozen time: the border starts its 167 ms transition
    // at the unfocused 1 dp `onSurfaceVariant` side (Flutter's
    // `_BorderContainer` lerp, `input_decorator.dart:222-251`), and the
    // label colour starts at the resting colour.
    click_pointer(&mut app, field);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::bottom(Val::Px(1.0))
    );
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.on_surface_variant)
    );
    assert!(color_close(
        component::<TextColor>(&app, label).0,
        scheme.on_surface_variant
    ));
    let progress = component::<Md3TextFieldMotion>(&app, field).focus_progress();
    assert!((progress - 0.0).abs() < EPSILON);

    // Half of the 167 ms controller travel (83 ms): the linear controller is
    // at ~0.497 while the eased `fastOutSlowIn` value is already ~0.775 of
    // the way to `primary` — an intermediate colour, not either endpoint.
    tick(&mut app, Duration::from_millis(83));
    let mid = component::<TextColor>(&app, label).0;
    assert!(
        !color_close(mid, scheme.on_surface_variant),
        "the label leaves its resting colour"
    );
    assert!(
        !color_close(mid, scheme.primary),
        "the label is not final halfway through"
    );
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!(
        (motion.focus_progress() - 83.0 / 167.0).abs() < 0.002,
        "linear controller at half travel, got {}",
        motion.focus_progress()
    );
    assert!(
        (motion.eased_focus_progress() - 0.775).abs() < 0.01,
        "fastOutSlowIn(0.5) ≈ 0.775 of the colour travel, got {}",
        motion.eased_focus_progress()
    );
    // The border side lerps on the same eased progress: width
    // `1.0 + fastOutSlowIn(0.5) ≈ 1.775`, colour strictly between the
    // unfocused `onSurfaceVariant` and focused `primary` endpoints.
    let mid_border = component::<Node>(&app, text_field_container(&app, field))
        .border
        .bottom;
    let Val::Px(mid_width) = mid_border else {
        panic!("expected a px border width, got {mid_border:?}");
    };
    assert!(
        (mid_width - 1.775).abs() < 0.02,
        "border width halfway through the transition, got {mid_width}"
    );
    let mid_border_color = component::<BorderColor>(&app, field).bottom;
    assert!(
        !color_close(mid_border_color, scheme.on_surface_variant)
            && !color_close(mid_border_color, scheme.primary),
        "border colour is intermediate halfway through, got {mid_border_color:?}"
    );

    // The full 167 ms reaches `primary` for the label and the 2 dp border.
    tick(&mut app, Duration::from_millis(84));
    assert_eq!(
        component::<Node>(&app, text_field_container(&app, field)).border,
        UiRect::bottom(Val::Px(2.0))
    );
    assert_eq!(
        component::<BorderColor>(&app, field),
        BorderColor::all(scheme.primary)
    );
    assert!(color_close(
        component::<TextColor>(&app, label).0,
        scheme.primary
    ));
    assert_eq!(
        component::<ThemeTextColor>(&app, label).0,
        SemanticToken::Primary
    );
    assert!((component::<Md3TextFieldMotion>(&app, field).focus_progress() - 1.0).abs() < EPSILON);

    // The counter has no pulse in Flutter: typing changes its text but the
    // colour stays at the resting `onSurfaceVariant` at every instant.
    type_text(&mut app, "a");
    assert_eq!(text_content(&app, counter).expect("text content"), "1/3");
    assert!(color_close(
        component::<TextColor>(&app, counter).0,
        scheme.on_surface_variant
    ));
    tick(&mut app, Duration::from_millis(75));
    assert!(color_close(
        component::<TextColor>(&app, counter).0,
        scheme.on_surface_variant
    ));
    tick(&mut app, Duration::from_millis(75));
    assert!(color_close(
        component::<TextColor>(&app, counter).0,
        scheme.on_surface_variant
    ));

    // Reduced Motion resolves both transitions in the end state immediately.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    blur(&mut app);
    assert!((component::<Md3TextFieldMotion>(&app, field).focus_progress() - 0.0).abs() < EPSILON);
    assert!(color_close(
        component::<TextColor>(&app, label).0,
        scheme.on_surface_variant
    ));

    click_pointer(&mut app, field);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert!((component::<Md3TextFieldMotion>(&app, field).focus_progress() - 1.0).abs() < EPSILON);
    assert!(color_close(
        component::<TextColor>(&app, label).0,
        scheme.primary
    ));
    assert_eq!(
        component::<ThemeTextColor>(&app, label).0,
        SemanticToken::Primary
    );

    type_text(&mut app, "b");
    assert_eq!(text_content(&app, counter).expect("text content"), "2/3");
    assert!(color_close(
        component::<TextColor>(&app, counter).0,
        scheme.on_surface_variant
    ));
}

/// The floating label scales `1.0 → 0.75` and travels from its inline position
/// to the floated one over the Material duration, while the hint fades in over
/// 20 ms. A filled field keeps the label floated after blurring.
///
/// Sources: `_RenderDecoration` label transform
/// (`input_decorator.dart:1595-1625`), `_kFinalLabelScale = 0.75`
/// (`input_decorator.dart:42`), `_kTransitionDuration = 167 ms` (`:40`), and
/// `_kHintFadeTransitionDuration = 20 ms` (`:63`).
#[test]
fn floating_label_scales_and_travels_and_hides_the_inline_hint() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Motion")
            .placeholder("Value")
            .spawn(parent, theme)
    });
    settle(&mut app);

    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    let value = find_marked::<Md3TextFieldValueText>(&app, field).expect("value");
    let hint = find_marked::<Md3TextFieldPlaceholderText>(&app, field).expect("hint");
    assert_eq!(
        text_content(&app, value).expect("text content"),
        "",
        "the editor only holds the value"
    );
    assert_eq!(text_content(&app, hint).expect("text content"), "Value");
    assert!((font_px(&app, label) - 16.0).abs() < EPSILON);
    assert!((translate_y(&app, label) - 22.0).abs() < EPSILON);
    assert!(
        component::<TextColor>(&app, hint).0.alpha() < EPSILON,
        "the inline label suppresses the hint"
    );
    assert_eq!(
        component::<Md3TextFieldMotion>(&app, field).label_float(),
        0.0
    );

    // Half of the 167 ms controller travel (83 ms): the linear controller is
    // at ~0.497, but the eased `fastOutSlowIn(0.5) ≈ 0.775` drives the scale
    // and travel — the font is already ~12.9 sp and only ~5 dp of the inline
    // offset remains.
    focus(&mut app, field, FocusCause::Pressed);
    tick(&mut app, Duration::from_millis(83));
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!((motion.label_float() - 83.0 / 167.0).abs() < 0.002);
    assert!(
        (motion.label_progress() - 0.775).abs() < 0.01,
        "eased label travel at half the controller, got {}",
        motion.label_progress()
    );
    assert!(
        (font_px(&app, label) - 12.9).abs() < 0.2,
        "label font follows the eased scale, got {}",
        font_px(&app, label)
    );
    assert!(
        (translate_y(&app, label) - 5.0).abs() < 0.3,
        "label offset follows the eased travel, got {}",
        translate_y(&app, label)
    );
    assert!(
        (component::<TextColor>(&app, hint).0.alpha() - 1.0).abs() < EPSILON,
        "the independent 20 ms hint fade already finished halfway through the label motion"
    );

    // The end state floats the label at 12 sp with no offset.
    tick(&mut app, Duration::from_millis(84));
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!((motion.label_float() - 1.0).abs() < EPSILON);
    assert!((font_px(&app, label) - 12.0).abs() < EPSILON);
    assert!(translate_y(&app, label).abs() < EPSILON);

    // A non-empty value keeps the label floated after blurring.
    with_field_state(&mut app, field, |state| {
        state.value = "Ada".to_owned();
        state.cursor = 3;
    });
    tick(&mut app, Duration::from_millis(75));
    blur(&mut app);
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!((motion.label_float() - 1.0).abs() < EPSILON);
    assert!((font_px(&app, label) - 12.0).abs() < EPSILON);

    // Reduced Motion resolves the return to the inline position at once.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    with_field_state(&mut app, field, |state| {
        let _ = state.clear(Entity::PLACEHOLDER);
    });
    tick(&mut app, Duration::ZERO);
    assert!(
        component::<Md3TextFieldMotion>(&app, field)
            .label_float()
            .abs()
            < EPSILON
    );
    assert!((font_px(&app, label) - 16.0).abs() < EPSILON);
    assert!((translate_y(&app, label) - 22.0).abs() < EPSILON);
}

/// Returns the pixel x translation of a UI node.
fn translate_x(app: &App, entity: Entity) -> f32 {
    let transform = component::<UiTransform>(app, entity);
    match transform.translation.x {
        Val::Px(px) => px,
        other => panic!("expected a pixel translation, got {other:?}"),
    }
}

/// The label reverse transition uses the flipped `fastOutSlowIn` curve:
/// halfway back (controller ≈ 0.5 travelling down) the eased travel is
/// `1 - fastOutSlowIn(0.5) ≈ 0.225`, not the forward midpoint 0.775.
///
/// Sources: `CurvedAnimation(reverseCurve: FlippedCurve(Curves.fastOutSlowIn))`
/// (`input_decorator.dart:222`).
#[test]
fn label_reverse_transition_uses_flipped_curve() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Motion").spawn(parent, theme)
    });
    settle(&mut app);
    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");

    focus(&mut app, field, FocusCause::Pressed);
    tick(&mut app, Duration::from_millis(83));
    tick(&mut app, Duration::from_millis(84));
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!((motion.label_progress() - 1.0).abs() < EPSILON);

    blur(&mut app);
    tick(&mut app, Duration::from_millis(83));
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!(
        (motion.label_float() - (1.0 - 83.0 / 167.0)).abs() < 0.002,
        "linear controller halfway back, got {}",
        motion.label_float()
    );
    assert!(
        (motion.label_progress() - 0.225).abs() < 0.02,
        "flipped-curve eased travel halfway back, got {}",
        motion.label_progress()
    );
    assert!(
        (font_px(&app, label) - 15.1).abs() < 0.3,
        "label scale follows the flipped curve, got {}",
        font_px(&app, label)
    );
}

/// A newly appearing error message shakes the floating label horizontally
/// over 167 ms and settles back to zero offset.
///
/// Sources: `_shakingLabelController` (167 ms) feeding a matrix transition
/// on the floating label (`input_decorator.dart:2029, 2380`).
#[test]
fn error_text_shakes_the_floating_label_for_167ms() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Email").value("ada").spawn(parent, theme)
    });
    settle(&mut app);
    let label = find_marked::<Md3TextFieldLabelText>(&app, field).expect("label");
    assert!(translate_x(&app, label).abs() < EPSILON);

    with_field_state(&mut app, field, |state| {
        state.error_text = "Required".to_owned();
    });
    tick(&mut app, Duration::ZERO);
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!(motion.is_shaking(), "the error appearance starts the shake");

    tick(&mut app, Duration::from_millis(83));
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!(motion.is_shaking());
    assert!(
        (motion.shake_progress() - 83.0 / 167.0).abs() < 0.002,
        "shake progress at half travel, got {}",
        motion.shake_progress()
    );
    assert!(
        motion.shake_offset_dp().abs() > 0.5,
        "nonzero shake offset mid-transition, got {}",
        motion.shake_offset_dp()
    );
    assert!(
        translate_x(&app, label).abs() > 0.5,
        "the label node carries the shake offset, got {}",
        translate_x(&app, label)
    );

    tick(&mut app, Duration::from_millis(84));
    let motion = component::<Md3TextFieldMotion>(&app, field);
    assert!(!motion.is_shaking(), "the shake finishes after 167 ms");
    assert!(motion.shake_offset_dp().abs() < EPSILON);
    assert!(translate_x(&app, label).abs() < EPSILON);
}

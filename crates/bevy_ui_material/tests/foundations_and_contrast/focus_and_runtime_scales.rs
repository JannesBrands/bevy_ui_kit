use super::common::{press_keys, test_app};
use super::set_theme;
use bevy::app::App;

use bevy::input::keyboard::KeyCode;
use bevy::input_focus::{FocusCause, InputFocus, InputFocusVisible};

use bevy::text::{FontSize, LetterSpacing, LineHeight, TextFont};

use bevy::ui::widget::Text;

use bevy_ui_material::core::a11y::{
    Md3FocusRing, Md3FocusRingPolicy, Md3FocusTraversal, Md3KeyboardAction,
    resolve_horizontal_direction, resolve_keyboard_action,
};
use bevy_ui_material::core::interaction::Md3InteractionState;

use bevy_ui_material::{LayoutDirection, Md3Theme, ThemeTypography, TypeScaleToken};

#[test]
fn keyboard_navigation_restores_focus_visibility_after_pointer_press() {
    let mut app = test_app();
    let control = app
        .world_mut()
        .spawn((Md3FocusRing::default(), Md3InteractionState::new()))
        .id();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(control, FocusCause::Navigated);
    app.update();
    assert!(
        app.world()
            .get::<Md3FocusRing>(control)
            .expect("ring")
            .is_visible()
    );

    // Pointer focus keeps `InputFocus` but suppresses the keyboard ring.
    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = true;
    app.world_mut().resource_mut::<InputFocusVisible>().0 = false;
    app.update();
    assert!(
        !app.world()
            .get::<Md3FocusRing>(control)
            .expect("ring")
            .is_visible()
    );

    // `Tab` switches Flutter back to `FocusHighlightMode.traditional`, even
    // when traversal wraps onto the same control.
    app.world_mut().resource_mut::<Md3FocusTraversal>().order = vec![control];
    press_keys(&mut app, &[KeyCode::Tab]);

    assert!(
        app.world()
            .get::<Md3FocusRing>(control)
            .expect("ring")
            .is_visible()
    );
    assert!(!app.world().resource::<Md3FocusRingPolicy>().pointer_focus);
    assert!(app.world().resource::<InputFocusVisible>().0);

    // Any key press restores keyboard highlight mode, not only traversal keys.
    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = true;
    app.world_mut().resource_mut::<InputFocusVisible>().0 = false;
    press_keys(&mut app, &[KeyCode::KeyA]);
    assert!(!app.world().resource::<Md3FocusRingPolicy>().pointer_focus);
    assert!(app.world().resource::<InputFocusVisible>().0);
}

#[test]
fn runtime_text_scale_rescales_bound_typography() {
    let mut app = test_app();
    let text = app
        .world_mut()
        .spawn((
            Text::new("Scaled"),
            TextFont::default(),
            LetterSpacing::default(),
            ThemeTypography::new(TypeScaleToken::BodyMedium),
        ))
        .id();
    app.update();

    let font_size = |app: &App| match app.world().get::<TextFont>(text).expect("font").font_size {
        FontSize::Px(px) => px,
        other => panic!("unexpected font size {other:?}"),
    };
    assert!((font_size(&app) - 14.0).abs() < 1.0e-4);
    // The sync writes the style ratio (20/14), not scaled pixels.
    assert_eq!(
        *app.world().get::<LineHeight>(text).expect("line height"),
        LineHeight::RelativeToFont(20.0 / 14.0)
    );
    assert_eq!(
        *app.world().get::<LetterSpacing>(text).expect("tracking"),
        LetterSpacing::Px(0.25)
    );

    set_theme(&mut app, |theme| theme.set_text_scale(2.0));
    app.update();

    assert!((font_size(&app) - 28.0).abs() < 1.0e-4);
    assert_eq!(
        *app.world().get::<LineHeight>(text).expect("line height"),
        LineHeight::RelativeToFont(20.0 / 14.0)
    );
    // Flutter scales only `fontSize` (`text_style.dart:1424`); tracking
    // stays at the unscaled `bodyMedium` value of `0.25`.
    assert_eq!(
        *app.world().get::<LetterSpacing>(text).expect("tracking"),
        LetterSpacing::Px(0.25)
    );
}

#[test]
fn runtime_rtl_switch_mirrors_keyboard_helpers() {
    let mut app = test_app();
    assert_eq!(
        resolve_keyboard_action(KeyCode::ArrowRight, false, false),
        Md3KeyboardAction::MoveNext
    );

    set_theme(&mut app, |theme| theme.direction = LayoutDirection::Rtl);
    let direction = resolve_horizontal_direction(app.world().resource::<Md3Theme>());
    assert_eq!(direction, LayoutDirection::Rtl);
    assert_eq!(
        resolve_keyboard_action(KeyCode::ArrowRight, false, direction.is_rtl()),
        Md3KeyboardAction::MovePrevious
    );
    assert_eq!(
        resolve_keyboard_action(KeyCode::ArrowLeft, false, direction.is_rtl()),
        Md3KeyboardAction::MoveNext
    );
}

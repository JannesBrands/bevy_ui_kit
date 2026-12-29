//! md-inputs WP-26-2 acceptance tests (MAT-31/MAT-16 live paints).

use super::common::{activate, background_token, children_of, current_theme, root, test_app, tick};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::Text;
use bevy::ui::BackgroundColor;
use bevy_ui_material::components::selection::{Md3Slider, Md3Switch};
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_property::{Md3SliderThemeData, Md3StateProperty};
use bevy_ui_material::foundations::theme::ThemeBackgroundColor;

fn set_pointer_flags(app: &mut App, entity: Entity, hovered: bool, pressed: bool) {
    let mut state = app
        .world_mut()
        .get_mut::<Md3InteractionState>(entity)
        .expect("interaction state");
    state.hovered = hovered;
    state.pressed = pressed;
}

fn set_focus(app: &mut App, entity: Option<Entity>) {
    if !app.world().contains_resource::<InputFocus>() {
        app.world_mut().insert_resource(InputFocus::default());
    }
    let mut focus = app.world_mut().resource_mut::<InputFocus>();
    match entity {
        Some(entity) => focus.set(entity, FocusCause::Navigated),
        None => focus.clear(),
    }
}

fn binding_token(app: &App, entity: Entity) -> Option<SemanticToken> {
    app.world()
        .get::<ThemeBackgroundColor>(entity)
        .map(|binding| binding.0)
}

fn background(app: &App, entity: Entity) -> bevy::color::Color {
    app.world()
        .get::<BackgroundColor>(entity)
        .expect("painted child")
        .0
}

/// MAT-31: slider widget/theme `StateProperty` variants resolve
/// against the living interaction (hovered/pressed/focused) and
/// reach both the token binding and the painted `BackgroundColor`,
/// instead of the spawn-stamped tokens. Resolver order mirrors
/// Flutter: pressed > hovered > focused > default here.
#[test]
fn slider_state_properties_paint_live_interaction() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .value(0.5)
            .active_track_color(
                Md3StateProperty::constant(SemanticToken::Primary)
                    .with_hovered(SemanticToken::Tertiary)
                    .with_pressed(SemanticToken::Error)
                    .with_focused(SemanticToken::Secondary),
            )
            .thumb_color(
                Md3StateProperty::constant(SemanticToken::Primary)
                    .with_hovered(SemanticToken::Error)
                    .with_focused(SemanticToken::Tertiary),
            )
            .spawn(&mut commands, parent, &theme)
    };
    // A theme-only slider: the thumb hover variant comes from the
    // builder `Md3SliderThemeData` clone under the widget defaults.
    let themed_slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .value(0.25)
            .theme_data(Md3SliderThemeData {
                thumb_color: Some(
                    Md3StateProperty::constant(SemanticToken::Primary)
                        .with_hovered(SemanticToken::Secondary),
                ),
                ..Md3SliderThemeData::default()
            })
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let children = children_of(&app, slider);
    assert_eq!(
        children.len(),
        5,
        "inactive, active, overlay, measure thumb, thumb"
    );
    let (active_track, thumb) = (children[1], children[4]);
    let themed_thumb = children_of(&app, themed_slider)[4];
    assert_eq!(
        binding_token(&app, active_track),
        Some(SemanticToken::Primary)
    );
    assert_eq!(
        background(&app, active_track),
        scheme.color(SemanticToken::Primary)
    );

    set_pointer_flags(&mut app, slider, true, false);
    set_pointer_flags(&mut app, themed_slider, true, false);
    app.update();
    app.update();
    assert_eq!(
        binding_token(&app, active_track),
        Some(SemanticToken::Tertiary),
        "hovered activeTrackColor reaches the binding"
    );
    assert_eq!(
        background(&app, active_track),
        scheme.color(SemanticToken::Tertiary),
        "hovered activeTrackColor reaches the paint"
    );
    assert_eq!(binding_token(&app, thumb), Some(SemanticToken::Error));
    assert_eq!(
        binding_token(&app, themed_thumb),
        Some(SemanticToken::Secondary),
        "theme-data hovered thumbColor resolves live"
    );

    set_pointer_flags(&mut app, slider, true, true);
    app.update();
    app.update();
    assert_eq!(
        binding_token(&app, active_track),
        Some(SemanticToken::Error),
        "pressed beats hovered"
    );

    set_pointer_flags(&mut app, slider, false, false);
    set_focus(&mut app, Some(slider));
    app.update();
    app.update();
    assert_eq!(
        binding_token(&app, active_track),
        Some(SemanticToken::Secondary),
        "focused activeTrackColor reaches the paint"
    );
    assert_eq!(binding_token(&app, thumb), Some(SemanticToken::Tertiary));

    set_focus(&mut app, None);
    set_pointer_flags(&mut app, themed_slider, false, false);
    app.update();
    app.update();
    assert_eq!(
        binding_token(&app, active_track),
        Some(SemanticToken::Primary),
        "resting keeps the default slot"
    );
    assert_eq!(binding_token(&app, thumb), Some(SemanticToken::Primary));
    assert_eq!(
        binding_token(&app, themed_thumb),
        Some(SemanticToken::Primary),
        "leaving hover repaints the resting thumb"
    );
}

/// MAT-16 (default paint): with no custom thumb property, the switch
/// thumb default follows the live interaction exactly like
/// `_SwitchDefaultsM3.thumbColor` (`switch_defaults_m3.g.dart`).
#[test]
fn switch_default_thumb_paint_follows_interaction() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let off = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    let on = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true).spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let off_thumb = children_of(&app, off)[2];
    let on_thumb = children_of(&app, on)[2];
    assert_eq!(
        background_token(&app, off_thumb),
        Some(SemanticToken::Outline)
    );
    assert_eq!(
        background_token(&app, on_thumb),
        Some(SemanticToken::OnPrimary)
    );

    set_pointer_flags(&mut app, off, true, false);
    set_pointer_flags(&mut app, on, true, false);
    app.update();
    app.update();
    assert_eq!(
        background_token(&app, off_thumb),
        Some(SemanticToken::OnSurfaceVariant),
        "hovered unselected thumb reacts onSurfaceVariant"
    );
    assert_eq!(
        background(&app, off_thumb),
        scheme.color(SemanticToken::OnSurfaceVariant)
    );
    assert_eq!(
        background_token(&app, on_thumb),
        Some(SemanticToken::PrimaryContainer),
        "hovered selected thumb reacts primaryContainer"
    );

    set_pointer_flags(&mut app, off, false, false);
    set_pointer_flags(&mut app, on, false, false);
    set_focus(&mut app, Some(off));
    app.update();
    app.update();
    assert_eq!(
        background_token(&app, off_thumb),
        Some(SemanticToken::OnSurfaceVariant),
        "focused unselected thumb reacts onSurfaceVariant"
    );
    assert_eq!(
        background_token(&app, on_thumb),
        Some(SemanticToken::OnPrimary),
        "unfocused selected thumb rests onPrimary"
    );

    set_focus(&mut app, None);
    app.update();
    app.update();
    assert_eq!(
        background_token(&app, off_thumb),
        Some(SemanticToken::Outline)
    );
    assert_eq!(
        background(&app, off_thumb),
        scheme.color(SemanticToken::Outline)
    );
}

/// MAT-16 (icon): the thumb icon follows the animated position
/// (`currentValue < 0.5` picks the inactive icon in Flutter's
/// `_SwitchPainter.paint`), flipping only once the 300 ms easeOutBack
/// run crosses the midpoint — not at the toggle instant.
#[test]
fn switch_thumb_icon_follows_animated_position() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false)
            .with_icons()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let thumb = children_of(&app, switch)[2];
    let icon = children_of(&app, thumb)[0];
    let glyph = |app: &App| app.world().get::<Text>(icon).expect("icon glyph").0.clone();
    assert_eq!(glyph(&app), "\u{E5CD}", "resting off shows the close glyph");

    activate(&mut app, switch);
    assert_eq!(
        glyph(&app),
        "\u{E5CD}",
        "at progress 0 the icon still shows the inactive glyph"
    );
    // 30 ms into the 300 ms run: easeOutBack(0.1) ~= 0.41 < 0.5.
    tick(&mut app, Duration::from_millis(30));
    assert_eq!(
        glyph(&app),
        "\u{E5CD}",
        "below the midpoint it stays inactive"
    );
    // 60 ms in: easeOutBack(0.2) ~= 0.71 >= 0.5.
    tick(&mut app, Duration::from_millis(30));
    assert_eq!(
        glyph(&app),
        "\u{E5CA}",
        "past the midpoint it flips to check"
    );
    // Settle: the active icon colour lands exactly. (Ticks stay
    // under the virtual-time 250 ms clamp.)
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(150));
    }
    app.update();
    assert_eq!(glyph(&app), "\u{E5CA}");
    assert_eq!(
        app.world()
            .get::<bevy::prelude::TextColor>(icon)
            .expect("icon colour")
            .0,
        scheme.on_primary_container
    );

    // Toggling back reverses from the settled progress.
    activate(&mut app, switch);
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(150));
    }
    app.update();
    assert_eq!(glyph(&app), "\u{E5CD}", "settled off shows close again");
}

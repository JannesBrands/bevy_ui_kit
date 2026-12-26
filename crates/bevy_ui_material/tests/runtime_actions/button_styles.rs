use super::common::{assert_close, current_theme, node, painted_of, root, test_app, tick};

use super::{hover, press_pointer, release_pointer, shadow_y};

use bevy::input_focus::{FocusCause, InputFocus};
use std::time::Duration;

use bevy::prelude::{Node, Val};

use bevy::ui::{BorderColor, BoxShadow};

use bevy_ui_material::components::actions::{
    Md3ButtonShape, Md3ButtonSize, Md3ButtonVariant, Md3CommonButton, Md3HoverElevation,
    Md3IconButtonWidth,
};

use bevy_ui_material::core::a11y::Md3FocusRingPolicy;

use bevy_ui_material::effects::HOVER_ELEVATION_TRANSITION_SECS;

use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::foundations::typography::TypeScaleToken;

#[test]
fn button_size_tokens_match_flutter_expressive_defaults() {
    // Sources: `material_ui` › `elevated_button_defaults_m3e.g.dart`
    // (padding, iconSize, iconLabelSpace, shape, textStyle) and
    // `elevated_button.dart` › `_ElevatedButtonDefaultsM3` for the baseline.
    //
    // Painted heights are the `minimumSize` height tokens
    // (`elevated_button_defaults_m3e.g.dart` › `minimumSize`: 32/40/56/96/136;
    // baseline `Size(64, 40)`): the 48 dp tap target pads *outside* the
    // painted surface (`button_style_button.dart` › `_InputPadding`), so
    // `hit_target_dp` floors the footprint, never the painted box. Round
    // common buttons are stadiums of half the painted height. The
    // `icon_button_corner_radius_dp` helper still returns half the
    // hit-target box (the standard variant's box and the gallery fixed-size
    // radius); filled/tonal/outlined icon buttons instead round against
    // their painted `minimumSize` height (see
    // `filled_icon_button_paints_its_minimum_size_inside_the_tap_target`).
    assert_eq!(Md3ButtonSize::Xs.height_dp(), 32.0);
    assert_eq!(Md3ButtonSize::Small.height_dp(), 40.0);
    assert_eq!(Md3ButtonSize::Baseline.height_dp(), 40.0);
    assert_eq!(Md3ButtonSize::Medium.height_dp(), 56.0);
    assert_eq!(Md3ButtonSize::Large.height_dp(), 96.0);
    assert_eq!(Md3ButtonSize::Xl.height_dp(), 136.0);
    for size in Md3ButtonSize::ALL {
        assert_eq!(
            Md3ButtonShape::Round.corner_radius_dp(size),
            size.height_dp() * 0.5,
            "{size:?} stadium radius follows the painted height"
        );
        assert_eq!(
            Md3ButtonShape::Round.icon_button_corner_radius_dp(size),
            size.hit_target_dp() * 0.5,
            "{size:?} icon-button radius follows the hit-target box"
        );
    }
    // Expressive icon-button `minimumSize` widths per width variant
    // (`icon_button_defaults_m3e.g.dart` › `minimumSize`, the same table in
    // the filled/tonal/outlined defaults); the standard width is square.
    for (size, narrow, standard, wide) in [
        (Md3ButtonSize::Xs, 28.0, 32.0, 40.0),
        (Md3ButtonSize::Small, 32.0, 40.0, 52.0),
        (Md3ButtonSize::Medium, 48.0, 56.0, 72.0),
        (Md3ButtonSize::Large, 64.0, 96.0, 128.0),
        (Md3ButtonSize::Xl, 104.0, 136.0, 184.0),
    ] {
        assert_eq!(
            Md3IconButtonWidth::Narrow.painted_width_dp(size),
            narrow,
            "{size:?} narrow painted width"
        );
        assert_eq!(
            Md3IconButtonWidth::Default.painted_width_dp(size),
            standard,
            "{size:?} standard painted width"
        );
        assert_eq!(
            Md3IconButtonWidth::Wide.painted_width_dp(size),
            wide,
            "{size:?} wide painted width"
        );
        assert_eq!(
            standard,
            size.height_dp(),
            "{size:?} standard-width icon button paints square"
        );
    }
    assert_eq!(Md3ButtonSize::Xs.horizontal_padding_dp(), 12.0);
    assert_eq!(Md3ButtonSize::Small.horizontal_padding_dp(), 16.0);
    assert_eq!(Md3ButtonSize::Baseline.horizontal_padding_dp(), 24.0);
    assert_eq!(Md3ButtonSize::Medium.horizontal_padding_dp(), 24.0);
    assert_eq!(Md3ButtonSize::Large.horizontal_padding_dp(), 48.0);
    assert_eq!(Md3ButtonSize::Xl.horizontal_padding_dp(), 64.0);

    assert_eq!(Md3ButtonSize::Xs.icon_size_dp(), 20.0);
    assert_eq!(Md3ButtonSize::Small.icon_size_dp(), 20.0);
    assert_eq!(Md3ButtonSize::Baseline.icon_size_dp(), 18.0);
    assert_eq!(Md3ButtonSize::Medium.icon_size_dp(), 24.0);
    assert_eq!(Md3ButtonSize::Large.icon_size_dp(), 32.0);
    assert_eq!(Md3ButtonSize::Xl.icon_size_dp(), 40.0);

    // Icon buttons use their own glyph scale, matching the expressive tokens.
    assert_eq!(Md3ButtonSize::Xs.icon_button_icon_size_dp(), 20.0);
    assert_eq!(Md3ButtonSize::Small.icon_button_icon_size_dp(), 24.0);
    assert_eq!(Md3ButtonSize::Medium.icon_button_icon_size_dp(), 24.0);

    assert_eq!(Md3ButtonSize::Xs.icon_label_gap_dp(), 4.0);
    assert_eq!(Md3ButtonSize::Medium.icon_label_gap_dp(), 8.0);
    assert_eq!(Md3ButtonSize::Large.icon_label_gap_dp(), 12.0);
    assert_eq!(Md3ButtonSize::Xl.icon_label_gap_dp(), 16.0);

    assert_eq!(Md3ButtonSize::Xs.label_token(), TypeScaleToken::LabelLarge);
    assert_eq!(
        Md3ButtonSize::Small.label_token(),
        TypeScaleToken::LabelLarge
    );
    assert_eq!(
        Md3ButtonSize::Medium.label_token(),
        TypeScaleToken::TitleMedium
    );
    assert_eq!(
        Md3ButtonSize::Large.label_token(),
        TypeScaleToken::HeadlineSmall
    );
    assert_eq!(
        Md3ButtonSize::Xl.label_token(),
        TypeScaleToken::HeadlineLarge
    );

    // Pressing never changes the outline: Flutter's `ButtonStyle.shape`
    // resolves independently of `WidgetState.pressed`
    // (`filled_button_defaults_m3.g.dart` returns a constant `StadiumBorder`).
    // Only the selected state morphs, and the Flutter M3 baseline does not.
    assert!(!Md3ButtonSize::Baseline.selection_morphs_shape());
    for size in [
        Md3ButtonSize::Xs,
        Md3ButtonSize::Small,
        Md3ButtonSize::Medium,
        Md3ButtonSize::Large,
        Md3ButtonSize::Xl,
    ] {
        assert!(size.selection_morphs_shape(), "{size:?}");
    }
}

#[test]
fn filled_and_tonal_buttons_raise_one_dp_on_hover() {
    // `filled_button.dart` › `_FilledButtonDefaultsM3.elevation` and
    // `_FilledTonalButtonDefaultsM3.elevation`: 0 dp at rest, 1 dp hovered,
    // 0 dp pressed. Outlined and text buttons stay flat.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let filled = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Filled")
            .variant(Md3ButtonVariant::Filled)
            .spawn(&mut commands, parent, &theme)
    };
    let tonal = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Tonal")
            .variant(Md3ButtonVariant::Tonal)
            .spawn(&mut commands, parent, &theme)
    };
    let outlined = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Outlined")
            .variant(Md3ButtonVariant::Outlined)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    for entity in [filled, tonal] {
        assert!(
            app.world().get::<Md3HoverElevation>(entity).is_some(),
            "filled/tonal buttons carry the explicit 0 -> 1 dp hover binding"
        );
        assert_eq!(
            *app.world()
                .get::<ThemeElevation>(painted_of(&app, entity))
                .expect("elevation"),
            ThemeElevation::new(ElevationLevel::Level0)
        );
        hover(&mut app, entity, true);
        assert_eq!(
            *app.world()
                .get::<ThemeElevation>(painted_of(&app, entity))
                .expect("elevation"),
            ThemeElevation::new(ElevationLevel::Level1),
            "hover raises the button to 1 dp"
        );
        tick(
            &mut app,
            Duration::from_secs_f32(HOVER_ELEVATION_TRANSITION_SECS),
        );
        // Flutter's 1 dp drawShadow spot sits at y≈1.30.
        assert_close(
            shadow_y(&app, entity),
            1.2986,
            1.0e-5,
            "hovered 1 dp shadow",
        );

        // Pressing returns to the resting 0 dp, like Flutter's pressed case.
        press_pointer(&mut app, entity);
        assert_eq!(
            *app.world()
                .get::<ThemeElevation>(painted_of(&app, entity))
                .expect("elevation"),
            ThemeElevation::new(ElevationLevel::Level0),
            "pressing a filled/tonal button drops back to 0 dp"
        );
        release_pointer(&mut app, entity);
        tick(
            &mut app,
            Duration::from_secs_f32(HOVER_ELEVATION_TRANSITION_SECS),
        );
        assert_close(
            shadow_y(&app, entity),
            1.2986,
            1.0e-5,
            "hover resumes after release",
        );

        hover(&mut app, entity, false);
        assert_eq!(
            *app.world()
                .get::<ThemeElevation>(painted_of(&app, entity))
                .expect("elevation"),
            ThemeElevation::new(ElevationLevel::Level0)
        );
        tick(
            &mut app,
            Duration::from_secs_f32(HOVER_ELEVATION_TRANSITION_SECS),
        );
        let shadow = app
            .world()
            .get::<BoxShadow>(painted_of(&app, entity))
            .expect("cleared shadow");
        assert!(shadow.0.is_empty(), "leaving removes the 1 dp shadow");
    }

    // Outlined buttons have no hover elevation binding and stay flat.
    assert!(app.world().get::<Md3HoverElevation>(outlined).is_none());
    hover(&mut app, outlined, true);
    assert_eq!(
        *app.world()
            .get::<ThemeElevation>(painted_of(&app, outlined))
            .expect("elevation"),
        ThemeElevation::new(ElevationLevel::Level0)
    );
    assert!(
        app.world()
            .get::<BoxShadow>(painted_of(&app, outlined))
            .is_none()
    );
}

#[test]
fn outlined_button_focus_border_switches_to_primary() {
    // `outlined_button.dart` › `_OutlinedButtonDefaultsM3.side` resolves
    // `WidgetState.focused` to a `primary` border and otherwise `outline`.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Focus")
            .variant(Md3ButtonVariant::Outlined)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let border = app
        .world()
        .get::<BorderColor>(painted_of(&app, button))
        .expect("border")
        .top;
    assert_eq!(border, scheme.color(SemanticToken::Outline));

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(button, FocusCause::Navigated);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    let border = app
        .world()
        .get::<BorderColor>(painted_of(&app, button))
        .expect("border")
        .top;
    assert_eq!(
        border,
        scheme.color(SemanticToken::Primary),
        "focused outlined buttons paint a primary 1 dp side"
    );

    // Flutter's buttons do not take the focus on a click, so a focus that
    // came from the pointer keeps the outline.
    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = true;
    tick(&mut app, Duration::ZERO);
    let border = app
        .world()
        .get::<BorderColor>(painted_of(&app, button))
        .expect("border")
        .top;
    assert_eq!(
        border,
        scheme.color(SemanticToken::Outline),
        "a click does not change the side"
    );
    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = false;

    app.world_mut().resource_mut::<InputFocus>().clear();
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    let border = app
        .world()
        .get::<BorderColor>(painted_of(&app, button))
        .expect("border")
        .top;
    assert_eq!(
        border,
        scheme.color(SemanticToken::Outline),
        "losing focus restores the outline side"
    );
}

#[test]
fn common_button_minimum_width_is_64_for_baseline_and_48_for_expressive_tiers() {
    // The Flutter gallery mirror sizes the minimum width as
    // `baseline ? 64 : 48` (Flutter gallery `_ActionSize.minWidth`): the baseline tier keeps
    // Flutter's `Size(64, 40)` (`_ElevatedButtonDefaultsM3.minimumSize`),
    // every expressive tier sizes down to the 48 dp touch target. The old
    // uniform 64 dp made XS/S buttons measure 16 dp too wide in the
    // deterministic capture audit.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let mut entities = Vec::new();
    for size in Md3ButtonSize::ALL {
        entities.push({
            let mut commands = app.world_mut().commands();
            Md3CommonButton::new("A")
                .size(size)
                .spawn(&mut commands, parent, &theme)
        });
    }
    app.update();

    for (entity, expected_width) in entities.into_iter().zip([
        Val::Px(48.0), // Xs
        Val::Px(48.0), // Small
        Val::Px(64.0), // Baseline
        Val::Px(48.0), // Medium
        Val::Px(48.0), // Large
        Val::Px(48.0), // Xl
    ]) {
        assert_eq!(
            app.world().get::<Node>(entity).expect("node").min_width,
            expected_width
        );
    }
}

/// WP-6: flat `Md3ButtonStyle` overrides resolve spec > style > variant.
#[test]
fn button_style_overrides_follow_spec_style_variant_priority() {
    use bevy::color::Color;
    use bevy::prelude::TextColor;
    use bevy_ui_material::components::actions::{Md3ButtonIcon, Md3ButtonStyle};
    use bevy_ui_material::effects::state_layer::Md3StateLayerFade;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let red = Color::srgb(0.8, 0.1, 0.1);
    let green = Color::srgb(0.1, 0.8, 0.1);
    let blue = Color::srgb(0.1, 0.1, 0.8);

    // Style icon colour beats the spec content colour for the glyph only;
    // the label keeps the spec content colour.
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .icon(bevy_ui_material::core::assets::Md3IconId::Add)
            .content_color(red)
            .style(Md3ButtonStyle::empty().icon_color(green))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let children = app
        .world()
        .entity(painted_of(&app, button))
        .get::<bevy::prelude::Children>()
        .expect("children")
        .iter()
        .copied()
        .collect::<Vec<_>>();
    let icon = children
        .iter()
        .copied()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
        .expect("icon");
    let label = children
        .iter()
        .copied()
        .find(|child| {
            app.world()
                .entity(*child)
                .get::<bevy::prelude::Text>()
                .is_some_and(|text| text.0 == "Save")
        })
        .expect("label");
    assert_eq!(
        app.world().get::<TextColor>(icon).expect("icon color").0,
        green
    );
    assert_eq!(
        app.world().get::<TextColor>(label).expect("label color").0,
        red
    );

    // Disabled overrides beat the variant disabled tints.
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Off")
            .variant(Md3ButtonVariant::Outlined)
            .disabled(true)
            .style(
                Md3ButtonStyle::empty()
                    .disabled_background_color(blue)
                    .disabled_foreground_color(green)
                    .side_color(red)
                    .side_width_dp(3.0),
            )
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let background = app
        .world()
        .entity(painted_of(&app, disabled))
        .get::<bevy::prelude::BackgroundColor>()
        .expect("background")
        .0;
    assert_eq!(background, blue);
    let border = app
        .world()
        .entity(painted_of(&app, disabled))
        .get::<BorderColor>()
        .expect("border");
    assert_eq!(border.top, red);
    assert_eq!(node(&app, disabled).border.top, Val::Px(3.0));
    let disabled_label = app
        .world()
        .entity(painted_of(&app, disabled))
        .get::<bevy::prelude::Children>()
        .expect("children")
        .iter()
        .copied()
        .find(|child| app.world().get::<TextColor>(*child).is_some())
        .expect("label");
    assert_eq!(
        app.world()
            .get::<TextColor>(disabled_label)
            .expect("label")
            .0,
        green
    );

    // Elevation, radius, and overlay overrides land on the spawn.
    let styled = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Lift")
            .style(
                Md3ButtonStyle::empty()
                    .elevation(ElevationLevel::Level2)
                    .corner_radius_dp(4.0)
                    .overlay_color(blue)
                    .overlay_alpha(0.5),
            )
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(painted_of(&app, styled))
            .expect("elevation")
            .level,
        ElevationLevel::Level2
    );
    let styled_node = node(&app, styled);
    assert_eq!(styled_node.border_radius.top_left.x, Val::Px(4.0));
    let fade = app.world().get::<Md3StateLayerFade>(styled).expect("fade");
    assert_eq!(fade.tint, Some(blue));
    assert!((fade.hover_alpha - 0.04).abs() < 1e-6);
    let _ = scheme;
}

use super::common::{
    assert_px, background_token, children_of, current_theme, node, painted_of, spawn_parent,
    test_app, text_token,
};

use super::label_child;

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::prelude::Text;

use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::{BackgroundColor, BorderColor, Val};
use bevy_ui_material::components::actions::{
    CommonButton, Md3ButtonIcon, Md3ButtonVariant, Md3CommonButton, Md3Fab, Md3IconButton,
    Md3IconButtonVariant, Md3SegmentItem, Md3SegmentedButton, Md3SegmentedButtonState,
    Md3SplitButton, SegmentedButton, SplitButton, md_elevated_button, md_outlined_button,
    md_text_button, md_tonal_button,
};

use bevy_ui_material::core::assets::Md3IconId;

use bevy_ui_material::core::states::{Md3Disabled, Md3Selected};
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::foundations::state_layer::srgb_matched_alpha;
use bevy_ui_material::foundations::theme::{ThemeBorderColor, ThemeTextColor};
use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy_ui_material::{Md3RippleState, SemanticToken};
/// Returns the icon slot below `root` (on the painted inner surface).
fn icon_child(app: &App, root: Entity) -> Entity {
    children_of(app, painted_of(app, root))
        .into_iter()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
        .expect("icon child")
}

#[test]
/// Ports `test/elevated_button_test.dart` › `ElevatedButton, ElevatedButton.icon defaults`
/// (M3 branch).
fn elevated_button_defaults_match_m3() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        md_elevated_button(&mut commands, parent, &theme, "Elevated")
    };
    app.update();

    let spec = app
        .world()
        .entity(button)
        .get::<CommonButton>()
        .expect("common button");
    assert_eq!(spec.variant, Md3ButtonVariant::Elevated);
    assert_eq!(
        background_token(&app, button),
        Some(SemanticToken::SurfaceContainerLow)
    );
    assert_eq!(text_token(&app, button), Some(SemanticToken::Primary));
    let elevation = app
        .world()
        .entity(painted_of(&app, button))
        .get::<ThemeElevation>()
        .expect("elevation");
    assert_eq!(elevation.level, ElevationLevel::Level1);
    assert!((elevation.dp() - 1.0).abs() < 1e-3);
    let layout = node(&app, button);
    assert_px(layout.column_gap, 8.0);
}

#[test]
/// Ports `test/elevated_button_test.dart` › `ElevatedButton, ElevatedButton.icon defaults`
/// (disabled elevation branch).
fn disabled_elevated_button_has_zero_elevation() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Elevated")
            .variant(Md3ButtonVariant::Elevated)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let elevation = app
        .world()
        .entity(painted_of(&app, button))
        .get::<ThemeElevation>()
        .expect("elevation");
    assert_eq!(elevation.level, ElevationLevel::Level0);
    assert!((elevation.dp() - 0.0).abs() < 1e-3);
}

#[test]
/// A toggleable common button keeps its variant's resting emphasis palette
/// while selected.
///
/// Flutter's `FilledButton`, `FilledButton.tonal`, `OutlinedButton`,
/// `ElevatedButton`, and `TextButton` resolve no `WidgetState.selected`
/// colours (`filled_button_defaults_m3.g.dart`,
/// `filled_tonal_button_defaults_m3.g.dart`,
/// `outlined_button_defaults_m3.g.dart`, `elevated_button_defaults_m3.g.dart`,
/// `text_button_defaults_m3.g.dart`), so the gallery's selected toggles render
/// like their unselected siblings. Only `IconButton` has an M3 selected
/// palette.
fn toggled_common_buttons_keep_their_resting_palette() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let (outlined, tonal, filled) = {
        let mut commands = app.world_mut().commands();
        (
            Md3CommonButton::new("Selected")
                .variant(Md3ButtonVariant::Outlined)
                .toggle(true)
                .spawn(&mut commands, parent, &theme),
            Md3CommonButton::new("Tonal off")
                .variant(Md3ButtonVariant::Tonal)
                .toggle(false)
                .spawn(&mut commands, parent, &theme),
            Md3CommonButton::new("Filled on")
                .variant(Md3ButtonVariant::Filled)
                .toggle(true)
                .spawn(&mut commands, parent, &theme),
        )
    };
    app.update();

    // A selected outlined toggle uses the selected `secondaryContainer`
    // surface with an `onSecondaryContainer` label (audit A01-2) and keeps
    // the 1 dp `outline` side; it must not invert to `inverseSurface`.
    assert_eq!(
        background_token(&app, outlined),
        Some(SemanticToken::SecondaryContainer)
    );
    assert_eq!(
        text_token(&app, outlined),
        Some(SemanticToken::OnSecondaryContainer)
    );
    let border = app
        .world()
        .entity(painted_of(&app, outlined))
        .get::<ThemeBorderColor>()
        .expect("outlined border token");
    assert_eq!(border.0, SemanticToken::Outline);
    assert!(app.world().entity(outlined).get::<Md3Selected>().is_some());

    // An unselected tonal toggle keeps the tonal container instead of falling
    // back to the neutral `surfaceContainerHighest`.
    assert_eq!(
        background_token(&app, tonal),
        Some(SemanticToken::SecondaryContainer)
    );
    assert_eq!(
        text_token(&app, tonal),
        Some(SemanticToken::OnSecondaryContainer)
    );

    // A selected filled toggle restores the primary container (this one is
    // unchanged by the fix and guards against over-correcting).
    assert_eq!(background_token(&app, filled), Some(SemanticToken::Primary));
    assert_eq!(text_token(&app, filled), Some(SemanticToken::OnPrimary));
}

#[test]
/// Ports `test/filled_button_test.dart` › `M3 FilledButton has correct padding`
/// and `FilledButton, FilledButton.icon defaults` (enabled colours).
fn filled_button_defaults_match_flutter() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save").spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = app
        .world()
        .entity(button)
        .get::<CommonButton>()
        .expect("common button");
    assert_eq!(spec.variant, Md3ButtonVariant::Filled);
    assert_eq!(background_token(&app, button), Some(SemanticToken::Primary));
    assert_eq!(text_token(&app, button), Some(SemanticToken::OnPrimary));
    let layout = node(&app, button);
    assert_px(layout.padding.left, 24.0);
    assert_px(layout.padding.right, 24.0);
    let typography = app
        .world()
        .entity(button)
        .get::<ThemeTypography>()
        .expect("typography");
    assert_eq!(typography.0, TypeScaleToken::LabelLarge);
}

#[test]
/// Ports `test/filled_button_test.dart` › `FilledButton, FilledButton.icon defaults`
/// (Flutter `minimumSize` of `Size(64, 40)`).
fn filled_button_minimum_size_is_64_by_40() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save").spawn(&mut commands, parent, &theme)
    };
    app.update();

    let layout = node(&app, button);
    assert_px(layout.min_width, 64.0);
    assert_eq!(layout.height, Val::Auto);
    assert_px(layout.min_height, 40.0);
}

#[test]
/// Ports `test/filled_button_test.dart` › `FilledButton, FilledButton.icon defaults`
/// (disabled `ColorScheme.onSurface` branch).
fn filled_button_disabled_container_is_not_primary() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_ne!(background_token(&app, button), Some(SemanticToken::Primary));
    assert!(app.world().entity(button).get::<Md3Disabled>().is_some());
}

#[test]
/// M3 disabled actions use `onSurface` tints: container 12 %, content 38 %,
/// and an outline at 12 %.
///
/// Ports the disabled branches of `test/filled_button_test.dart`,
/// `test/outlined_button_test.dart`, and `test/icon_button_test.dart`.
/// Sources: `filled_button.dart` › `_FilledButtonDefaultsM3`
/// (background/foreground), `outlined_button.dart` ›
/// `_OutlinedButtonDefaultsM3` (side), `icon_button.dart` ›
/// `_IconButtonDefaultsM3`. The FAB is the exception: Flutter paints a
/// disabled FAB exactly like an enabled one
/// (`floating_action_button.dart:518-522,779-813`), asserted below.
fn disabled_actions_paint_m3_opacity_tokens() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let (filled, outlined, icon_button, fab) = {
        let mut commands = app.world_mut().commands();
        (
            Md3CommonButton::new("Save")
                .disabled(true)
                .spawn(&mut commands, parent, &theme),
            Md3CommonButton::new("Outlined")
                .variant(Md3ButtonVariant::Outlined)
                .disabled(true)
                .spawn(&mut commands, parent, &theme),
            Md3IconButton::new(Md3IconId::Delete)
                .variant(Md3IconButtonVariant::Filled)
                .disabled(true)
                .spawn(&mut commands, parent, &theme),
            Md3Fab::new(Md3IconId::Add)
                .disabled(true)
                .spawn(&mut commands, parent, &theme),
        )
    };
    app.update();

    // Filled containers are `onSurface` at 12 %, not the enabled role.
    for entity in [filled, icon_button] {
        let ripple = app
            .world()
            .entity(entity)
            .get::<Md3RippleState>()
            .expect("ripple state");
        assert_eq!(ripple.base_token, SemanticToken::OnSurface);
        assert!((ripple.base_alpha).abs() < 1e-3);
        let background = app
            .world()
            .entity(painted_of(&app, entity))
            .get::<BackgroundColor>()
            .expect("background")
            .0;
        assert!(
            (background.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.12))
                .abs()
                < 1e-3
        );
        assert_eq!(background.to_srgba().red, scheme.on_surface.to_srgba().red);
        assert!(
            background_token(&app, entity).is_none(),
            "the disabled tint must not carry the opaque theme mirror"
        );
    }

    // Labels and icons are `onSurface` at 38 % with no opaque theme mirror.
    let label = label_child(&app, filled);
    let label_color = app.world().get::<TextColor>(label).expect("label color").0;
    assert!(
        (label_color.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.38)).abs()
            < 1e-3
    );
    assert_eq!(label_color.to_srgba().red, scheme.on_surface.to_srgba().red);
    assert!(
        app.world().get::<ThemeTextColor>(label).is_none(),
        "disabled content must not carry the opaque theme mirror"
    );
    // The disabled FAB keeps its enabled colours (`floating_action_button.dart`).
    let icon = icon_child(&app, fab);
    let icon_color = app.world().get::<TextColor>(icon).expect("icon color").0;
    assert!((icon_color.alpha() - 1.0).abs() < 1e-3);
    assert_eq!(icon_color, scheme.color(SemanticToken::OnPrimaryContainer));

    // The outlined variant keeps the transparent container and replaces the
    // 1 dp outline with `onSurface` at 12 %.
    assert_eq!(background_token(&app, outlined), None);
    let border = app
        .world()
        .entity(painted_of(&app, outlined))
        .get::<BorderColor>()
        .expect("border colour")
        .top;
    assert!(
        (border.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.12)).abs() < 1e-3
    );
    assert_eq!(border.to_srgba().red, scheme.on_surface.to_srgba().red);
    assert!(
        app.world()
            .get::<ThemeBorderColor>(painted_of(&app, outlined))
            .is_none(),
        "disabled outlines must not carry the opaque theme mirror"
    );
}

#[test]
/// Disabled split and segmented buttons reuse the 12 %/38 % token pair.
///
/// Ports `SegmentedButton` disabled styling from
/// `test/segmented_button_test.dart`; source
/// `segmented_button.dart` › `_SegmentedButtonDefaultsM3`.
fn disabled_groups_use_m3_opacity_tokens() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let split = {
        let mut commands = app.world_mut().commands();
        Md3SplitButton::new("Actions")
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment_selected(true)
            .segment("File")
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let split_spec = app
        .world()
        .entity(split)
        .get::<SplitButton>()
        .expect("split button");
    for half in [split_spec.primary, split_spec.trigger] {
        let ripple = app
            .world()
            .entity(half)
            .get::<Md3RippleState>()
            .expect("ripple state");
        assert_eq!(ripple.base_token, SemanticToken::OnSurface);
        assert!((ripple.base_alpha).abs() < 1e-3);
        let background = app
            .world()
            .entity(painted_of(&app, half))
            .get::<BackgroundColor>()
            .expect("background")
            .0;
        assert!(
            (background.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.12))
                .abs()
                < 1e-3
        );
        assert_eq!(background.to_srgba().red, scheme.on_surface.to_srgba().red);
    }

    let spec = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .expect("segmented button");
    for (index, item) in spec.items.iter().enumerate() {
        let surface = app
            .world()
            .entity(*item)
            .get::<Md3SegmentItem>()
            .expect("segment item")
            .surface;
        let background = app
            .world()
            .entity(surface)
            .get::<BackgroundColor>()
            .expect("segment background")
            .0;
        // Flutter's disabled segmented background is `null` for selected and
        // unselected segments alike (`segmented_button.dart:1201-1209`); the
        // 12 % selected tint is a gallery override.
        assert!(
            background.alpha().abs() < 1e-3,
            "segment {index} stays transparent while the group is disabled"
        );
        let border = app
            .world()
            .entity(surface)
            .get::<BorderColor>()
            .expect("segment border")
            .top;
        assert!(
            (border.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.12)).abs()
                < 1e-3
        );
        assert_eq!(border.to_srgba().red, scheme.on_surface.to_srgba().red);
        assert!(
            app.world().get::<ThemeBorderColor>(surface).is_none(),
            "disabled segment outlines must not carry a theme mirror"
        );
    }

    let first_surface = app
        .world()
        .entity(spec.items[0])
        .get::<Md3SegmentItem>()
        .expect("segment item")
        .surface;
    let label = children_of(&app, first_surface)
        .into_iter()
        .find(|child| {
            app.world().get::<Md3ButtonIcon>(*child).is_none()
                && app.world().get::<Text>(*child).is_some()
        })
        .expect("segment label");
    let label_color = app.world().get::<TextColor>(label).expect("label color").0;
    assert!(
        (label_color.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.38)).abs()
            < 1e-3
    );
}

#[test]
/// Ports `test/filled_button_test.dart` › `FilledButton.tonal, FilledButton.tonalIcon defaults`.
fn filled_tonal_button_uses_secondary_container() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        md_tonal_button(&mut commands, parent, &theme, "Tonal")
    };
    app.update();

    let spec = app
        .world()
        .entity(button)
        .get::<CommonButton>()
        .expect("common button");
    assert_eq!(spec.variant, Md3ButtonVariant::Tonal);
    assert_eq!(
        background_token(&app, button),
        Some(SemanticToken::SecondaryContainer)
    );
    assert_eq!(
        text_token(&app, button),
        Some(SemanticToken::OnSecondaryContainer)
    );
}

#[test]
/// Ports `test/filled_button_test.dart` › `FilledButton.icon does not overflow`
/// (default `iconSize` of 18).
fn filled_button_icon_size_is_eighteen() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .icon(Md3IconId::Add)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let font = app
        .world()
        .entity(icon_child(&app, button))
        .get::<TextFont>()
        .expect("icon font");
    let FontSize::Px(size) = font.font_size else {
        panic!("icon font size is not expressed in pixels");
    };
    assert!((size - 18.0).abs() < 1e-3, "icon size is {size} dp");
}

#[test]
/// Ports `test/outlined_button_test.dart` › `OutlinedButton, OutlinedButton.icon defaults`
/// (1 dp outline side).
fn outlined_button_has_one_dp_outline_border() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        md_outlined_button(&mut commands, parent, &theme, "Outlined")
    };
    app.update();

    let border = app
        .world()
        .entity(painted_of(&app, button))
        .get::<ThemeBorderColor>()
        .expect("outline token");
    assert_eq!(border.0, SemanticToken::Outline);
    let layout = node(&app, button);
    assert_px(layout.border.top, 1.0);
    assert_px(layout.border.left, 1.0);
    assert_eq!(background_token(&app, button), None);
}

#[test]
/// Flutter paints the outline inside the horizontal padding, so the
/// bordered button's total width is `content + 2 * 24` dp (baseline tier),
/// not `content + 2 * 24 + 2` dp. The node therefore carries 23 dp of
/// padding next to its 1 dp border (23 + 1 = the tier's 24 dp inset);
/// borderless variants keep the full tier padding (see
/// `filled_button_defaults_match_flutter`).
fn outlined_button_padding_absorbs_the_border() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        md_outlined_button(&mut commands, parent, &theme, "Outlined")
    };
    app.update();

    let layout = node(&app, button);
    assert_px(layout.padding.left, 23.0);
    assert_px(layout.padding.right, 23.0);
    assert_px(layout.border.left, 1.0);
    assert_px(layout.border.right, 1.0);
}

#[test]
/// Ports `test/text_button_test.dart` › `TextButton, TextButton.icon defaults`.
fn text_button_is_transparent_with_primary_content() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        md_text_button(&mut commands, parent, &theme, "Text")
    };
    app.update();

    let spec = app
        .world()
        .entity(button)
        .get::<CommonButton>()
        .expect("common button");
    assert_eq!(spec.variant, Md3ButtonVariant::Text);
    assert_eq!(background_token(&app, button), None);
    assert_eq!(text_token(&app, button), Some(SemanticToken::Primary));
    assert!(
        app.world()
            .entity(painted_of(&app, button))
            .get::<ThemeBorderColor>()
            .is_none()
    );
}

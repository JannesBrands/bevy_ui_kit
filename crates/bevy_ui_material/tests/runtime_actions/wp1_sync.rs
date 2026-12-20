//! WP-1 runtime sync regressions: programmatic `Changed` mutations of a
//! spawned action spec must repaint exactly like a fresh spawn — the
//! disabled palette (Flutter M3 disabled defaults: container `onSurface`
//! 12 %, content 38 %, border 12 %), label/icon content, the filled
//! `selectedIcon` glyph, and the standard FAB palette/icon/elevation.
//!
//! References: `filled_button.dart` › `_FilledButtonDefaultsM3`
//! (disabled background/foreground), `icon_button.dart` ›
//! `_IconButtonDefaultsM3`, `outlined_button.dart` (1 dp outline), and
//! `button_style_button.dart` › `_ButtonStyleButton.build` (Flutter
//! resolves label, icon, and colours per state on every rebuild).

use super::common::{children_of, current_theme, node, painted_of, ripple, root, test_app, tick};

use super::background_color;

use std::time::Duration;

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::{Color, Text};
use bevy::text::{FontVariationTag, FontVariations, TextColor, TextFont};
use bevy::ui::BorderColor;

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::actions::{
    CommonButton, Fab, IconButton, Md3ButtonIcon, Md3ButtonVariant, Md3CommonButton, Md3Fab,
    Md3IconButton, ToggleState,
};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::states::Md3Disabled;
use bevy_ui_material::effects::ACTION_PALETTE_TRANSITION_SECS;
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::foundations::theme::{ThemeBackgroundColor, ThemeBorderColor};

/// Advances one full 200 ms palette blend (`Material` rebuild animation,
/// `Curves.fastOutSlowIn`, `material.dart`).
fn settle_palette(app: &mut App) {
    tick(app, Duration::from_secs_f32(ACTION_PALETTE_TRANSITION_SECS));
}

/// Returns the built-in icon child of `entity` (on the painted surface).
fn icon_child_of(app: &App, entity: Entity) -> Entity {
    children_of(app, painted_of(app, entity))
        .into_iter()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
        .expect("icon child")
}

/// Returns the built-in label child of `entity` (on the painted surface).
fn label_child_of(app: &App, entity: Entity) -> Entity {
    children_of(app, painted_of(app, entity))
        .into_iter()
        .find(|child| {
            app.world().get::<Md3ButtonIcon>(*child).is_none()
                && app.world().get::<Text>(*child).is_some()
        })
        .expect("label child")
}

/// Expected Material Symbols `FILL` variation coordinates of a glyph.
fn fill_variations(filled: bool) -> FontVariations {
    FontVariations::builder()
        .set(
            FontVariationTag::new(b"FILL"),
            if filled { 1.0 } else { 0.0 },
        )
        .build()
}

#[test]
fn common_button_disabled_mutation_repaints_disabled_palette_and_back() {
    // Regression (Z-03): the disabled branch of the toggle repaint used to
    // return before applying any palette, so disabling a spawned button
    // kept the enabled colours. Flutter resolves the disabled state
    // colours on rebuild (`filled_button.dart` ›
    // `_FilledButtonDefaultsM3`: background `onSurface` at 12 %,
    // foreground at 38 %; `outlined_button.dart` keeps a 1 dp outline at
    // the same 12 %).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let filled = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    let outlined = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Outline")
            .variant(Md3ButtonVariant::Outlined)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(
        background_color(&app, filled),
        scheme.color(SemanticToken::Primary)
    );

    for entity in [filled, outlined] {
        app.world_mut()
            .get_mut::<CommonButton>(entity)
            .expect("common button spec")
            .disabled = true;
    }
    app.update();
    settle_palette(&mut app);

    let disabled_container = scheme.on_surface.with_alpha(0.12);
    let disabled_content = scheme.on_surface.with_alpha(0.38);
    assert_eq!(
        background_color(&app, filled),
        disabled_container,
        "disabled container is `onSurface` at 12 %"
    );
    assert!(
        app.world()
            .get::<ThemeBackgroundColor>(painted_of(&app, filled))
            .is_none(),
        "the disabled container tint is painted directly, not via the token"
    );
    assert_eq!(
        app.world()
            .get::<TextColor>(filled)
            .expect("root text colour")
            .0,
        disabled_content,
        "disabled content is `onSurface` at 38 %"
    );
    let label = label_child_of(&app, filled);
    assert_eq!(
        app.world().get::<TextColor>(label).expect("label colour").0,
        disabled_content,
        "the label follows the disabled content tint"
    );
    assert_eq!(
        app.world()
            .get::<BorderColor>(painted_of(&app, outlined))
            .expect("border")
            .top,
        disabled_container,
        "the disabled outline is `onSurface` at 12 %"
    );
    assert!(
        app.world()
            .get::<ThemeBorderColor>(painted_of(&app, outlined))
            .is_none(),
        "the disabled outline bypasses the theme token (no enabled-outline restore)"
    );
    assert!(app.world().get::<Md3Disabled>(filled).is_some());
    assert!(
        app.world().get::<TabIndex>(filled).is_none(),
        "disabled buttons are not tab stops"
    );
    let ripple = ripple(&app, filled);
    assert_eq!(ripple.state_layer_token, SemanticToken::OnSurface);
    assert!((ripple.base_alpha - 0.0).abs() < 1.0e-5);

    // Re-enabling restores the variant palette through the same blend.
    app.world_mut()
        .get_mut::<CommonButton>(filled)
        .expect("common button spec")
        .disabled = false;
    app.update();
    settle_palette(&mut app);
    assert_eq!(
        background_color(&app, filled),
        scheme.color(SemanticToken::Primary),
        "re-enabled filled button restores the primary container"
    );
    assert_eq!(
        app.world()
            .get::<ThemeBackgroundColor>(painted_of(&app, filled))
            .map(|binding| binding.0),
        Some(SemanticToken::Primary)
    );
    assert!(app.world().get::<Md3Disabled>(filled).is_none());
    assert!(app.world().get::<TabIndex>(filled).is_some());
}

#[test]
fn common_button_label_and_icon_mutations_follow_the_spec() {
    // Flutter rebuilds the label/icon subtree from the widget props
    // (`button_style_button.dart` › `_ButtonStyleButton.build`); mutating
    // `label`/`icon` on the spec must mirror onto the built-in children,
    // including adding and removing them at the alignment position.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .icon(Md3IconId::Add)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let icon_child = icon_child_of(&app, button);
    let label_child = label_child_of(&app, button);
    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(icon_child)
            .expect("icon")
            .icon,
        Md3IconId::Add
    );

    {
        let mut spec = app
            .world_mut()
            .get_mut::<CommonButton>(button)
            .expect("common button spec");
        spec.label = Some("Open".to_owned());
        spec.icon = Some(Md3IconId::Delete);
    }
    app.update();
    assert_eq!(
        app.world().get::<Text>(label_child).expect("label").0,
        "Open",
        "the label text follows the spec"
    );
    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(icon_child)
            .expect("icon")
            .icon,
        Md3IconId::Delete,
        "the icon glyph follows the spec"
    );
    assert_eq!(
        app.world().get::<Text>(icon_child).expect("glyph").0,
        "\u{E872}",
        "the delete glyph codepoint is painted"
    );

    {
        let mut spec = app
            .world_mut()
            .get_mut::<CommonButton>(button)
            .expect("common button spec");
        spec.label = None;
        spec.icon = None;
    }
    app.update();
    assert!(
        children_of(&app, painted_of(&app, button)).is_empty(),
        "clearing label and icon removes the built-in children"
    );

    {
        let mut spec = app
            .world_mut()
            .get_mut::<CommonButton>(button)
            .expect("common button spec");
        spec.label = Some("Back".to_owned());
        spec.icon = Some(Md3IconId::Add);
    }
    app.update();
    let children = children_of(&app, painted_of(&app, button));
    assert_eq!(children.len(), 2, "label and icon are re-inserted");
    assert!(
        app.world().get::<Md3ButtonIcon>(children[0]).is_some(),
        "a start-aligned icon is inserted before the label"
    );
    assert_eq!(
        app.world().get::<Text>(children[1]).expect("label").0,
        "Back"
    );
}

#[test]
fn icon_button_spec_mutation_swaps_glyph_including_filled_selected() {
    // Flutter `IconButton.selectedIcon` is the filled counterpart
    // codepoint (`icon_button.dart`); in Material Symbols that design is
    // `FILL 1.0`. A programmatic selection/icon mutation must swap the
    // glyph exactly like activation does.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .toggle(false)
            .selected_icon(Md3IconId::Check)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let icon_child = icon_child_of(&app, button);
    assert_eq!(
        app.world()
            .get::<TextFont>(icon_child)
            .expect("font")
            .font_variations,
        fill_variations(false),
        "the resting glyph paints the outline design"
    );

    app.world_mut()
        .get_mut::<IconButton>(button)
        .expect("icon button spec")
        .toggle_state = ToggleState::Toggleable { selected: true };
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(icon_child)
            .expect("icon")
            .icon,
        Md3IconId::Check,
        "selection swaps to the selected icon without activation"
    );
    assert_eq!(
        app.world().get::<Text>(icon_child).expect("glyph").0,
        "\u{E5CA}"
    );
    assert_eq!(
        app.world()
            .get::<TextFont>(icon_child)
            .expect("font")
            .font_variations,
        fill_variations(true),
        "the selected glyph paints the filled (`FILL 1`) design"
    );

    {
        let mut spec = app
            .world_mut()
            .get_mut::<IconButton>(button)
            .expect("icon button spec");
        spec.selected_icon = None;
        spec.icon = Md3IconId::Delete;
    }
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(icon_child)
            .expect("icon")
            .icon,
        Md3IconId::Delete
    );
    assert_eq!(
        app.world()
            .get::<TextFont>(icon_child)
            .expect("font")
            .font_variations,
        fill_variations(false),
        "without a `selected_icon`, selection alone never fills the glyph"
    );
}

#[test]
fn fab_spec_mutation_repaints_without_respawn() {
    // Regression (Z-03): the standard `Fab` had no `Changed` sync at all,
    // so mutating `icon`/`background_color`/`foreground_color`/`disabled`
    // after spawn never repainted. Flutter resolves
    // `FloatingActionButton` colours/icon per build
    // (`floating_action_button.dart`), and a disabled FAB keeps its
    // enabled colours (`:518-522,779-813`) — only ink/focus/accessibility
    // change.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let icon_child = icon_child_of(&app, fab);
    let container = Color::srgb(0.11, 0.22, 0.33);
    let content = Color::srgb(0.77, 0.66, 0.55);

    {
        let mut spec = app.world_mut().get_mut::<Fab>(fab).expect("fab spec");
        spec.icon = Md3IconId::Delete;
        spec.background_color = Some(container);
        spec.foreground_color = Some(content);
        spec.elevation = Some(ElevationLevel::Level1);
    }
    app.update();
    settle_palette(&mut app);

    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(icon_child)
            .expect("icon")
            .icon,
        Md3IconId::Delete,
        "the FAB glyph follows the mutated icon"
    );
    assert_eq!(
        app.world().get::<Text>(icon_child).expect("glyph").0,
        "\u{E872}"
    );
    assert_eq!(
        background_color(&app, fab),
        container,
        "the explicit background colour repaints without a respawn"
    );
    assert_eq!(
        app.world()
            .get::<TextColor>(icon_child)
            .expect("icon colour")
            .0,
        content,
        "the explicit foreground colour reaches the glyph"
    );
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(painted_of(&app, fab))
            .expect("elevation")
            .level,
        ElevationLevel::Level1,
        "the elevation override repaints the resting level"
    );

    app.world_mut()
        .get_mut::<Fab>(fab)
        .expect("fab spec")
        .disabled = true;
    app.update();
    assert!(app.world().get::<Md3Disabled>(fab).is_some());
    assert!(
        app.world().get::<TabIndex>(fab).is_none(),
        "a disabled FAB leaves the tab ring"
    );
    assert!(
        app.world().get::<Md3A11yMeta>(fab).expect("meta").disabled,
        "the accessibility state follows the disabled mutation"
    );
    settle_palette(&mut app);
    assert_eq!(
        background_color(&app, fab),
        container,
        "a disabled FAB keeps painting its enabled colours"
    );

    {
        let mut spec = app.world_mut().get_mut::<Fab>(fab).expect("fab spec");
        spec.disabled = false;
        spec.background_color = None;
        spec.foreground_color = None;
    }
    app.update();
    settle_palette(&mut app);
    assert_eq!(
        background_color(&app, fab),
        scheme.color(SemanticToken::PrimaryContainer),
        "clearing the overrides restores the colour role"
    );
    assert!(app.world().get::<Md3Disabled>(fab).is_none());
    assert!(app.world().get::<TabIndex>(fab).is_some());
}

#[test]
fn fixed_size_pair_is_tight_and_density_constrained() {
    // Re-audit B03: Flutter `ButtonStyle.fixedSize` is a `Size(width,
    // height)` (`button_style_button.dart:481-495`): the effective
    // constraints (resolved minimum/maximum after the visual-density
    // adjustment, `VisualDensity.effectiveConstraints` in
    // `theme_data.dart`) constrain the fixed size, then each finite axis
    // becomes tight (`min == max == size`); before this fix only
    // `width`/`height` were set (both to the same scalar) while the tier
    // minima stayed in place.
    use bevy::prelude::Val;
    use bevy_ui_material::Md3VisualDensity;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fixed = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Fixed")
            .fixed_size_dp(80.0, 48.0)
            .spawn(&mut commands, parent, &theme)
    };
    let small_fixed = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Small")
            .fixed_size_dp(48.0, 36.0)
            .spawn(&mut commands, parent, &theme)
    };

    let mut compact_theme = current_theme(&app);
    compact_theme.visual_density = Md3VisualDensity::COMPACT;
    let compact_fixed = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Compact")
            .fixed_size_dp(48.0, 36.0)
            .spawn(&mut commands, parent, &compact_theme)
    };
    let compact_minimum = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Minimum")
            .minimum_width_dp(120.0)
            .spawn(&mut commands, parent, &compact_theme)
    };
    app.update();

    let fixed_node = node(&app, fixed);
    assert_eq!(fixed_node.width, Val::Px(80.0));
    assert_eq!(fixed_node.height, Val::Px(48.0));
    assert_eq!(fixed_node.min_width, Val::Px(80.0), "fixed width is tight");
    assert_eq!(fixed_node.max_width, Val::Px(80.0));
    assert_eq!(
        fixed_node.min_height,
        Val::Px(48.0),
        "fixed height is tight"
    );
    assert_eq!(fixed_node.max_height, Val::Px(48.0));

    // Below the resolved minimum the fixed size is still constrained by
    // it (`button_style.dart` › `fixedSize`: "still constrained by the
    // style's minimumSize and maximumSize"): baseline `64x40` wins and
    // becomes the tight size.
    let small_node = node(&app, small_fixed);
    assert_eq!(small_node.width, Val::Px(64.0));
    assert_eq!(small_node.min_width, Val::Px(64.0));
    assert_eq!(small_node.max_width, Val::Px(64.0));
    assert_eq!(small_node.height, Val::Px(40.0));
    assert_eq!(small_node.min_height, Val::Px(40.0));
    assert_eq!(small_node.max_height, Val::Px(40.0));

    // Compact density lowers the tier minimum to 56x32, so a fixed width
    // of 48 is constrained up to 56 while the height stays 36.
    let compact_node = node(&app, compact_fixed);
    assert_eq!(compact_node.width, Val::Px(56.0));
    assert_eq!(compact_node.min_width, Val::Px(56.0));
    assert_eq!(compact_node.max_width, Val::Px(56.0));
    assert_eq!(compact_node.height, Val::Px(36.0));
    assert_eq!(compact_node.min_height, Val::Px(36.0));

    // Explicit minima are density-adjusted like the tier defaults
    // (120 - 8 = 112 under compact density).
    let minimum_node = node(&app, compact_minimum);
    assert_eq!(minimum_node.min_width, Val::Px(112.0));
}

#[test]
fn outlined_style_side_color_survives_focus_border_sync() {
    // Re-audit B15: an explicit `Md3ButtonStyle.side_color` is the widget
    // side and wins over the outlined variant resolver (focused `primary`,
    // otherwise `outline`; `outlined_button.dart` ›
    // `_OutlinedButtonDefaultsM3.side`) in every state.
    use bevy::input_focus::{FocusCause, InputFocus};
    use bevy_ui_material::components::actions::Md3ButtonStyle;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let side = Color::srgb(0.8, 0.1, 0.1);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Side")
            .variant(Md3ButtonVariant::Outlined)
            .style(Md3ButtonStyle::empty().side_color(side))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(
        app.world()
            .get::<BorderColor>(painted_of(&app, button))
            .expect("border")
            .top,
        side,
        "the unfocused style side is not overwritten by the outline resolver"
    );

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(button, FocusCause::Navigated);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        app.world()
            .get::<BorderColor>(painted_of(&app, button))
            .expect("border")
            .top,
        side,
        "the focused style side is not overwritten by the primary resolver"
    );
}

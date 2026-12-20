//! WP-28-1 regressions (md-buttons B26/B01/B02):
//! extended-FAB runtime sync (disabled markers, palette, icon/label
//! content, fade tints, feedback gate, elevation/geometry bindings),
//! live transient `Md3ButtonStyle` state properties on hover/press/focus,
//! and the chip/FAB-extended/toggle theme fields.

#![allow(
    clippy::similar_names,
    reason = "test colour fixtures pair background/foreground names"
)]

use super::common::{
    activate, children_of, color_close, current_theme, node, painted_of, root, test_app, tick,
};
use super::{hover, press_pointer, release_pointer};

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::Text;
use bevy::text::TextColor;
use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;
use bevy::ui::{BackgroundColor, BorderColor, Display, InteractionDisabled, UiRect, Val};
use bevy_ui_foundation::FeedbackRequested;

use bevy_ui_material::components::actions::{
    ExtendedFab, Md3ButtonIcon, Md3ButtonStyle, Md3ButtonVariant, Md3CommonButton, Md3ExtendedFab,
    Md3ExtendedFabSize, Md3Fab, Md3FabSize, Md3IconButton, Md3ToggleButtonCell, Md3ToggleButtons,
};
use bevy_ui_material::components::selection::{Md3Chip, Md3ChipKind, Md3ChipState};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3FocusRing};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::core::layout::Md3EdgeInsets;
use bevy_ui_material::core::states::Md3Disabled;
use bevy_ui_material::effects::state_layer::Md3BaseElevation;
use bevy_ui_material::effects::{Md3StackedHighlights, Md3StateLayerFade};
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeShadowColor};
use bevy_ui_material::foundations::state_property::Md3StateProperty as StateProperty;
use bevy_ui_material::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy_ui_material::{
    Md3ChipThemeData, Md3FabSizeConstraints, Md3FloatingActionButtonThemeData,
    Md3ThemeGeometryBinding, Md3ToggleButtonsThemeData,
};

/// Advances one full 200 ms palette blend (`Material` rebuild animation).
fn settle_palette(app: &mut App) {
    tick(app, Duration::from_secs_f32(0.2));
}

/// Finds the built-in label child (Text without the icon marker).
fn label_child(app: &App, entity: Entity) -> Entity {
    children_of(app, painted_of(app, entity))
        .into_iter()
        .find(|child| {
            app.world().get::<Md3ButtonIcon>(*child).is_none()
                && app.world().get::<Text>(*child).is_some()
        })
        .expect("label child")
}

/// Finds the built-in icon child (carries `Md3ButtonIcon`).
fn icon_child(app: &App, entity: Entity) -> Option<Entity> {
    children_of(app, painted_of(app, entity))
        .into_iter()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
}

/// B26: a `Changed<ExtendedFab>` mutation reapplies disabled markers,
/// palette/tokens, icon and label content, fade tints, feedback gate,
/// elevation binding, expanded geometry, and the theme geometry binding.
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one end-to-end extended-FAB sync scenario covering every reapplied state"
)]
fn wp28_extended_fab_sync_reapplies_all_states() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create")
            .collapsible(true)
            .expanded(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let painted = painted_of(&app, fab);
    let label_entity = app
        .world()
        .get::<ExtendedFab>(fab)
        .expect("extended fab spec")
        .label_entity;
    let binding = app
        .world()
        .get::<Md3ThemeGeometryBinding>(fab)
        .expect("spawn geometry binding");
    assert_eq!(binding.painted_entity, Some(painted));
    assert_eq!(
        binding.base_padding_dp,
        [16.0, 0.0, 20.0, 0.0],
        "expanded Small icon FAB starts at 16/20 dp"
    );
    assert_eq!(binding.base_min_height_dp, 56.0);
    assert_eq!(binding.base_min_width_dp, 56.0);

    let feedback = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&feedback);
    app.world_mut()
        .entity_mut(fab)
        .observe(move |_: On<FeedbackRequested>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });

    let focus_tint = Color::srgb_u8(0xF0, 0x10, 0x10);
    let hover_tint = Color::srgb_u8(0x10, 0xF0, 0x10);
    let splash_tint = Color::srgb_u8(0x10, 0x10, 0xF0);
    {
        let mut spec = app.world_mut().get_mut::<ExtendedFab>(fab).expect("spec");
        spec.disabled = true;
        spec.icon = Some(Md3IconId::Delete);
        spec.label = "Delete task".to_owned();
        spec.background_token = Some(bevy_ui_material::SemanticToken::TertiaryContainer);
        spec.foreground_token = Some(bevy_ui_material::SemanticToken::OnTertiaryContainer);
        spec.focus_color = Some(focus_tint);
        spec.hover_color = Some(hover_tint);
        spec.splash_color = Some(splash_tint);
        spec.enable_feedback = Some(false);
        spec.elevation = Some(ElevationLevel::Level1);
    }
    app.update();
    settle_palette(&mut app);

    assert!(app.world().get::<Md3Disabled>(fab).is_some());
    assert!(app.world().get::<InteractionDisabled>(fab).is_some());
    assert!(app.world().get::<TabIndex>(fab).is_none());
    assert!(app.world().get::<Md3FocusRing>(fab).is_none());
    assert!(app.world().get::<AutoDirectionalNavigation>(fab).is_none());
    let a11y = app.world().get::<Md3A11yMeta>(fab).expect("a11y");
    assert!(a11y.disabled);
    assert_eq!(a11y.label.as_deref(), Some("Delete task"));
    assert_eq!(
        app.world().get::<Text>(label_entity).expect("label text").0,
        "Delete task"
    );
    let icon = icon_child(&app, fab).expect("icon child follows spec.icon");
    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(icon)
            .expect("icon marker")
            .icon,
        Md3IconId::Delete
    );
    assert_eq!(
        app.world()
            .get::<ThemeBackgroundColor>(painted)
            .expect("background token")
            .0,
        bevy_ui_material::SemanticToken::TertiaryContainer
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(painted)
            .expect("background")
            .0,
        scheme.color(bevy_ui_material::SemanticToken::TertiaryContainer)
    );
    assert_eq!(
        app.world()
            .get::<TextColor>(label_entity)
            .expect("label colour")
            .0,
        scheme.color(bevy_ui_material::SemanticToken::OnTertiaryContainer)
    );
    assert_eq!(
        app.world().get::<TextColor>(icon).expect("icon colour").0,
        scheme.color(bevy_ui_material::SemanticToken::OnTertiaryContainer)
    );
    let fade = app.world().get::<Md3StateLayerFade>(fab).expect("fade");
    assert_eq!(fade.hover_tint, Some(hover_tint));
    assert_eq!(fade.pressed_tint, Some(splash_tint));
    assert_eq!(fade.focus_tint, Some(focus_tint));
    let stacked = app
        .world()
        .get::<Md3StackedHighlights>(fab)
        .expect("stacked");
    assert_eq!(stacked.hover_tint, Some(hover_tint));
    assert_eq!(stacked.pressed_tint, Some(splash_tint));
    assert_eq!(stacked.focus_tint, Some(focus_tint));
    let base = app
        .world()
        .get::<Md3BaseElevation>(fab)
        .expect("base elevation");
    assert_eq!(base.level, ElevationLevel::Level1);

    // Disabled FABs ignore activation requests.
    app.world_mut().trigger(Activate { entity: fab });
    app.update();
    assert_eq!(feedback.load(Ordering::SeqCst), 0);

    // Re-enable with feedback gated off, collapse to a label-only Large FAB.
    {
        let mut spec = app.world_mut().get_mut::<ExtendedFab>(fab).expect("spec");
        spec.disabled = false;
        spec.enable_feedback = Some(false);
        spec.expanded = false;
        spec.icon = None;
        spec.size = Md3ExtendedFabSize::Large;
        spec.elevation = None;
    }
    app.update();
    settle_palette(&mut app);
    assert!(app.world().get::<Md3Disabled>(fab).is_none());
    assert!(app.world().get::<InteractionDisabled>(fab).is_none());
    assert!(app.world().get::<TabIndex>(fab).is_some());
    assert!(app.world().get::<Md3FocusRing>(fab).is_some());
    assert!(app.world().get::<AutoDirectionalNavigation>(fab).is_some());
    let a11y = app.world().get::<Md3A11yMeta>(fab).expect("a11y");
    assert!(!a11y.disabled);
    assert!(!a11y.selected);
    assert_eq!(a11y.toggled, Some(bevy_ui_material::Md3A11yToggled::False));
    assert!(
        icon_child(&app, fab).is_none(),
        "clearing spec.icon despawns the glyph child"
    );
    let collapsed_node = node(&app, fab);
    assert_eq!(collapsed_node.width, Val::Px(96.0));
    assert_eq!(collapsed_node.height, Val::Px(96.0));
    assert_eq!(collapsed_node.padding, UiRect::ZERO);
    assert_eq!(
        app.world()
            .get::<bevy::prelude::Node>(label_entity)
            .expect("label node")
            .display,
        Display::None
    );
    let binding = app
        .world()
        .get::<Md3ThemeGeometryBinding>(fab)
        .expect("updated geometry binding");
    assert_eq!(binding.base_min_height_dp, 96.0);
    assert_eq!(binding.base_min_width_dp, 96.0);
    assert_eq!(binding.base_padding_dp, [0.0; 4]);

    // Activation expands it again; feedback stays gated off.
    app.world_mut().trigger(Activate { entity: fab });
    app.update();
    assert_eq!(
        feedback.load(Ordering::SeqCst),
        0,
        "feedback gate suppresses"
    );
    assert!(app.world().get::<ExtendedFab>(fab).expect("spec").expanded);
    assert_eq!(
        app.world()
            .get::<bevy::prelude::Node>(label_entity)
            .expect("label node")
            .display,
        Display::Flex
    );
    let expanded_node = node(&app, fab);
    assert_eq!(expanded_node.padding.left, Val::Px(20.0));
    assert_eq!(expanded_node.padding.right, Val::Px(32.0));
    assert_eq!(expanded_node.height, Val::Px(96.0));

    // Re-enabling feedback lets the next activation request it once.
    app.world_mut()
        .get_mut::<ExtendedFab>(fab)
        .expect("spec")
        .enable_feedback = Some(true);
    app.update();
    app.world_mut().trigger(Activate { entity: fab });
    app.update();
    assert_eq!(feedback.load(Ordering::SeqCst), 1);
}

/// B01: transient `Md3ButtonStyle` foreground/background/shadow slots
/// resolve live on hover/pressed/focus for common buttons.
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one state-transition matrix across hover, press, release, and focus"
)]
fn wp28_button_style_transient_state_properties_live() {
    let base_bg = Color::srgb_u8(0x10, 0x20, 0x30);
    let hover_bg = Color::srgb_u8(0x20, 0x30, 0x40);
    let pressed_bg = Color::srgb_u8(0x30, 0x40, 0x50);
    let focused_bg = Color::srgb_u8(0x40, 0x50, 0x60);
    let base_fg = Color::srgb_u8(0xA0, 0xB0, 0xC0);
    let hover_fg = Color::srgb_u8(0xB0, 0xC0, 0xD0);
    let pressed_fg = Color::srgb_u8(0xC0, 0xD0, 0xE0);
    let focused_fg = Color::srgb_u8(0xD0, 0xE0, 0xF0);
    let shadow_base = Color::srgb_u8(0x01, 0x02, 0x03);
    let shadow_hover = Color::srgb_u8(0x04, 0x05, 0x06);
    let style = Md3ButtonStyle {
        background_color: Some(
            StateProperty::new()
                .with_default(base_bg)
                .with_hovered(hover_bg)
                .with_pressed(pressed_bg)
                .with_focused(focused_bg),
        ),
        foreground_color: Some(
            StateProperty::new()
                .with_default(base_fg)
                .with_hovered(hover_fg)
                .with_pressed(pressed_fg)
                .with_focused(focused_fg),
        ),
        shadow_color: Some(
            StateProperty::new()
                .with_default(shadow_base)
                .with_hovered(shadow_hover),
        ),
        ..Md3ButtonStyle::empty()
    };

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Go")
            .variant(Md3ButtonVariant::Filled)
            .icon(Md3IconId::Add)
            .style(style)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let painted = painted_of(&app, button);
    let label = label_child(&app, button);
    let icon = icon_child(&app, button).expect("icon");

    let assert_state = |app: &App, bg: Color, fg: Color, shadow: Color, state: &str| {
        assert_eq!(
            app.world()
                .get::<BackgroundColor>(painted)
                .expect("background")
                .0,
            bg,
            "{state} background"
        );
        assert_eq!(
            app.world()
                .get::<TextColor>(button)
                .expect("root content")
                .0,
            fg,
            "{state} root content"
        );
        assert_eq!(
            app.world()
                .get::<TextColor>(label)
                .expect("label content")
                .0,
            fg,
            "{state} label content"
        );
        assert_eq!(
            app.world().get::<TextColor>(icon).expect("icon content").0,
            fg,
            "{state} icon content"
        );
        assert_eq!(
            app.world()
                .get::<ThemeShadowColor>(painted)
                .expect("shadow channel")
                .0,
            shadow,
            "{state} shadow"
        );
    };

    assert_state(&app, base_bg, base_fg, shadow_base, "resting");

    hover(&mut app, button, true);
    settle_palette(&mut app);
    assert_state(&app, hover_bg, hover_fg, shadow_hover, "hovered");

    press_pointer(&mut app, button);
    settle_palette(&mut app);
    // The shadow property has no pressed slot, so the resolver falls
    // through pressed -> hovered while the pointer still hovers.
    assert_state(&app, pressed_bg, pressed_fg, shadow_hover, "pressed");

    release_pointer(&mut app, button);
    settle_palette(&mut app);
    assert_state(&app, hover_bg, hover_fg, shadow_hover, "released-hover");

    hover(&mut app, button, false);
    settle_palette(&mut app);
    assert_state(&app, base_bg, base_fg, shadow_base, "left");

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(button, FocusCause::Navigated);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    settle_palette(&mut app);
    assert_state(&app, focused_bg, focused_fg, shadow_base, "focused");
}

/// B01: icon buttons resolve the same live style-property colour slots.
#[test]
fn wp28_icon_button_style_transient_state_properties_live() {
    let base_bg = Color::srgb_u8(0x11, 0x22, 0x33);
    let hover_bg = Color::srgb_u8(0x22, 0x33, 0x44);
    let pressed_bg = Color::srgb_u8(0x33, 0x44, 0x55);
    let base_fg = Color::srgb_u8(0xAA, 0xBB, 0xCC);
    let hover_fg = Color::srgb_u8(0xBB, 0xCC, 0xDD);
    let pressed_fg = Color::srgb_u8(0xCC, 0xDD, 0xEE);
    let style = Md3ButtonStyle {
        background_color: Some(
            StateProperty::new()
                .with_default(base_bg)
                .with_hovered(hover_bg)
                .with_pressed(pressed_bg),
        ),
        foreground_color: Some(
            StateProperty::new()
                .with_default(base_fg)
                .with_hovered(hover_fg)
                .with_pressed(pressed_fg),
        ),
        ..Md3ButtonStyle::empty()
    };
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .style(style)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let painted = painted_of(&app, button);
    let icon = icon_child(&app, button).expect("icon");
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(painted)
            .expect("background")
            .0,
        base_bg
    );
    assert_eq!(
        app.world().get::<TextColor>(icon).expect("icon colour").0,
        base_fg
    );

    hover(&mut app, button, true);
    settle_palette(&mut app);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(painted)
            .expect("background")
            .0,
        hover_bg
    );
    assert_eq!(
        app.world().get::<TextColor>(icon).expect("icon colour").0,
        hover_fg
    );

    press_pointer(&mut app, button);
    settle_palette(&mut app);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(painted)
            .expect("background")
            .0,
        pressed_bg
    );
    assert_eq!(
        app.world().get::<TextColor>(icon).expect("icon colour").0,
        pressed_fg
    );
}

/// B02: chip theme `selectedColor`, `disabledColor`, and `pressElevation`
/// resolve from `Md3Theme.chip_theme` at spawn and survive the selection
/// repaint (`chip.dart:1174-1210,1351-1353`, `_IndividualOverrides`).
#[test]
fn wp28_chip_theme_disabled_selected_and_press_elevation() {
    let selected_color = Color::srgb_u8(0x11, 0x22, 0x33);
    let disabled_color = Color::srgb_u8(0x44, 0x55, 0x66);
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().chip_theme = Some(Md3ChipThemeData {
        selected_color: Some(selected_color),
        disabled_color: Some(disabled_color),
        press_elevation: Some(ElevationLevel::Level4),
        ..Md3ChipThemeData::default()
    });
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let spawn_chip = |app: &mut App, build: Md3Chip| {
        let mut commands = app.world_mut().commands();
        build.spawn(&mut commands, parent, &theme)
    };
    let selected = spawn_chip(
        &mut app,
        Md3Chip::new("Selected", Md3ChipKind::Filter).selected(true),
    );
    let disabled = spawn_chip(
        &mut app,
        Md3Chip::new("Disabled", Md3ChipKind::Filter).disabled(),
    );
    let disabled_selected = spawn_chip(
        &mut app,
        Md3Chip::new("Off", Md3ChipKind::Filter)
            .selected(true)
            .disabled(),
    );
    app.update();
    let paint_of = |app: &App, chip: Entity| children_of(app, chip)[0];
    let selected_paint = paint_of(&app, selected);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(selected_paint)
            .expect("selected fill")
            .0,
        selected_color
    );
    assert!(
        app.world()
            .get::<ThemeBackgroundColor>(selected_paint)
            .is_none(),
        "a concrete theme selectedColor paints directly"
    );
    let disabled_paint = paint_of(&app, disabled);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(disabled_paint)
            .expect("disabled fill")
            .0,
        disabled_color
    );
    let disabled_selected_paint = paint_of(&app, disabled_selected);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(disabled_selected_paint)
            .expect("disabled selected fill")
            .0,
        selected_color,
        "disabled selected prefers selectedColor (Flutter _IndividualOverrides)"
    );
    assert_eq!(
        app.world()
            .get::<Md3BaseElevation>(selected)
            .expect("chip base elevation")
            .pressed,
        Some(ElevationLevel::Level4),
        "theme pressElevation drives the pressed elevation slot"
    );

    // Selection repaint resolves the same theme fields.
    let toggle = spawn_chip(&mut app, Md3Chip::new("Toggle", Md3ChipKind::Filter));
    app.update();
    activate(&mut app, toggle);
    tick(&mut app, Duration::from_millis(250));
    let toggle_paint = paint_of(&app, toggle);
    assert!(color_close(
        app.world()
            .get::<BackgroundColor>(toggle_paint)
            .expect("repainted fill")
            .0,
        selected_color
    ));
    assert!(
        app.world()
            .get::<ThemeBackgroundColor>(toggle_paint)
            .is_none()
    );

    // Runtime disabled flip paints the theme disabledColor.
    let mut state = app
        .world()
        .get::<Md3ChipState>(disabled)
        .expect("chip state")
        .clone();
    state.disabled = true;
    app.world_mut().entity_mut(disabled).insert(state);
    app.update();
    let disabled_paint = paint_of(&app, disabled);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(disabled_paint)
            .expect("disabled fill after repaint")
            .0,
        disabled_color
    );
}

/// B02: FAB theme size-constraint family, extended padding, label style,
/// and icon-label spacing resolve under the spec and builder theme
/// (`floating_action_button_theme.dart:151-165`,
/// `floating_action_button.dart:455-466,555-576`).
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one spawn assertion for each newly modelled FAB theme field"
)]
fn wp28_fab_theme_constraints_extended_slots_resolve() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .floating_action_button_theme = Some(Md3FloatingActionButtonThemeData {
        size_constraints: Some(Md3FabSizeConstraints::tight(64.0, 64.0)),
        small_size_constraints: Some(Md3FabSizeConstraints::tight(44.0, 44.0)),
        large_size_constraints: Some(Md3FabSizeConstraints::tight(100.0, 100.0)),
        extended_size_constraints: Some(Md3FabSizeConstraints::tight(120.0, 64.0)),
        extended_padding: Some(Md3EdgeInsets::new(0.0, 22.0, 0.0, 14.0)),
        extended_text_style: Some(TypeScaleToken::TitleMedium),
        extended_icon_label_spacing: Some(12.0),
        ..Md3FloatingActionButtonThemeData::default()
    });
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let standard = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add).spawn(&mut commands, parent, &theme)
    };
    let small = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .size(Md3FabSize::Small)
            .spawn(&mut commands, parent, &theme)
    };
    let large = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .size(Md3FabSize::Large)
            .spawn(&mut commands, parent, &theme)
    };
    let extended = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create").spawn(&mut commands, parent, &theme)
    };
    let widget = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .theme_data(Md3FloatingActionButtonThemeData {
                size_constraints: Some(Md3FabSizeConstraints::tight(72.0, 72.0)),
                ..Md3FloatingActionButtonThemeData::default()
            })
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let standard_node = node(&app, standard);
    assert_eq!(standard_node.width, Val::Px(64.0));
    assert_eq!(standard_node.height, Val::Px(64.0));
    let small_node = node(&app, small);
    assert_eq!(small_node.width, Val::Px(44.0));
    assert_eq!(small_node.height, Val::Px(44.0));
    let large_node = node(&app, large);
    assert_eq!(large_node.width, Val::Px(100.0));
    assert_eq!(large_node.height, Val::Px(100.0));
    let widget_node = node(&app, widget);
    assert_eq!(widget_node.width, Val::Px(72.0));
    assert_eq!(widget_node.height, Val::Px(72.0));

    let extended_node = node(&app, extended);
    assert_eq!(extended_node.height, Val::Px(64.0));
    assert_eq!(extended_node.min_height, Val::Px(64.0));
    assert_eq!(extended_node.min_width, Val::Px(120.0));
    assert_eq!(extended_node.max_width, Val::Px(120.0));
    assert_eq!(extended_node.padding.left, Val::Px(14.0));
    assert_eq!(extended_node.padding.right, Val::Px(22.0));
    assert_eq!(extended_node.column_gap, Val::Px(12.0));
    assert_eq!(
        app.world()
            .get::<ThemeTypography>(extended)
            .expect("extended label typography")
            .0,
        TypeScaleToken::TitleMedium
    );
}

/// B02: `ToggleButtons` theme/builder `renderBorder` hides the group frame
/// and every cell divider (`toggle_buttons.dart:233,590-662`).
#[test]
fn wp28_toggle_theme_render_border_hides_frame_and_dividers() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let bordered = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("A")
            .item("B")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(node(&app, bordered).border.left, Val::Px(1.0));
    let cells = children_of(&app, bordered);
    let second_surface = app
        .world()
        .get::<Md3ToggleButtonCell>(cells[1])
        .expect("second cell")
        .surface;
    assert_eq!(node(&app, second_surface).border.left, Val::Px(1.0));

    app.world_mut()
        .resource_mut::<Md3Theme>()
        .toggle_buttons_theme = Some(Md3ToggleButtonsThemeData {
        render_border: Some(false),
        border_width_dp: Some(2.0),
        ..Md3ToggleButtonsThemeData::default()
    });
    let theme = current_theme(&app);
    let hidden = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("A")
            .item("B")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(node(&app, hidden).border, UiRect::ZERO);
    assert_eq!(
        app.world()
            .get::<BorderColor>(hidden)
            .expect("root border colour")
            .top,
        Color::NONE
    );
    let hidden_cells = children_of(&app, hidden);
    let hidden_surface = app
        .world()
        .get::<Md3ToggleButtonCell>(hidden_cells[1])
        .expect("cell")
        .surface;
    assert_eq!(node(&app, hidden_surface).border, UiRect::ZERO);
    assert_eq!(
        app.world()
            .get::<BorderColor>(hidden_surface)
            .expect("cell border colour")
            .top,
        Color::NONE
    );
    // Selection repaints keep the border hidden.
    activate(&mut app, hidden_cells[0]);
    app.update();
    assert_eq!(
        app.world()
            .get::<BorderColor>(hidden_cells[0])
            .expect("cell border after selection")
            .top,
        Color::NONE
    );
    assert_eq!(
        app.world()
            .get::<BorderColor>(hidden)
            .expect("root border colour")
            .top,
        Color::NONE
    );

    // Builder flag also hides the border.
    let builder_hidden = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .render_border(false)
            .item("A")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(node(&app, builder_hidden).border, UiRect::ZERO);
}

/// B02: the new chip/FAB/toggle theme fields blend/flip through
/// `Md3Theme::lerp` and fill gaps through `filled_from_opt`.
#[test]
fn wp28_theme_lerp_and_fill_cover_new_button_theme_fields() {
    let mut from = Md3Theme::default();
    from.chip_theme = Some(Md3ChipThemeData {
        disabled_color: Some(Color::srgb(0.0, 0.0, 0.0)),
        selected_color: Some(Color::srgb(0.0, 0.0, 0.0)),
        press_elevation: Some(ElevationLevel::Level0),
        ..Md3ChipThemeData::default()
    });
    from.floating_action_button_theme = Some(Md3FloatingActionButtonThemeData {
        size_constraints: Some(Md3FabSizeConstraints::tight(60.0, 60.0)),
        extended_padding: Some(Md3EdgeInsets::new(0.0, 20.0, 0.0, 10.0)),
        extended_text_style: Some(TypeScaleToken::LabelLarge),
        extended_icon_label_spacing: Some(8.0),
        ..Md3FloatingActionButtonThemeData::default()
    });
    from.toggle_buttons_theme = Some(Md3ToggleButtonsThemeData {
        render_border: Some(true),
        ..Md3ToggleButtonsThemeData::default()
    });
    let mut to = Md3Theme::default();
    to.chip_theme = Some(Md3ChipThemeData {
        disabled_color: Some(Color::srgb(1.0, 1.0, 1.0)),
        selected_color: Some(Color::srgb(1.0, 1.0, 1.0)),
        press_elevation: Some(ElevationLevel::Level4),
        ..Md3ChipThemeData::default()
    });
    to.floating_action_button_theme = Some(Md3FloatingActionButtonThemeData {
        size_constraints: Some(Md3FabSizeConstraints::tight(68.0, 68.0)),
        extended_padding: Some(Md3EdgeInsets::new(0.0, 28.0, 0.0, 22.0)),
        extended_text_style: Some(TypeScaleToken::TitleMedium),
        extended_icon_label_spacing: Some(16.0),
        ..Md3FloatingActionButtonThemeData::default()
    });
    to.toggle_buttons_theme = Some(Md3ToggleButtonsThemeData {
        render_border: Some(false),
        ..Md3ToggleButtonsThemeData::default()
    });
    let mid = from.lerp(to, 0.5);
    let chip = mid.chip_theme.expect("mid chip theme");
    assert!(color_close(
        chip.disabled_color.expect("mid disabled colour"),
        Color::srgb(0.5, 0.5, 0.5)
    ));
    assert!(color_close(
        chip.selected_color.expect("mid selected colour"),
        Color::srgb(0.5, 0.5, 0.5)
    ));
    assert_eq!(chip.press_elevation, Some(ElevationLevel::Level2));
    let fab = mid.floating_action_button_theme.expect("mid FAB theme");
    let constraints = fab.size_constraints.expect("mid constraints");
    assert_eq!(constraints.min_width_dp, Some(64.0));
    assert_eq!(constraints.max_height_dp, Some(64.0));
    let padding = fab.extended_padding.expect("mid extended padding");
    assert_eq!(padding.left, 16.0);
    assert_eq!(padding.right, 24.0);
    assert_eq!(fab.extended_text_style, Some(TypeScaleToken::TitleMedium));
    assert_eq!(fab.extended_icon_label_spacing, Some(12.0));
    assert_eq!(
        mid.toggle_buttons_theme
            .expect("mid toggle theme")
            .render_border,
        Some(false)
    );

    let filled = Md3ChipThemeData::default().filled_from_opt(Some(&Md3ChipThemeData {
        disabled_color: Some(Color::srgb(0.2, 0.2, 0.2)),
        selected_color: Some(Color::srgb(0.3, 0.3, 0.3)),
        press_elevation: Some(ElevationLevel::Level3),
        ..Md3ChipThemeData::default()
    }));
    assert_eq!(filled.disabled_color, Some(Color::srgb(0.2, 0.2, 0.2)));
    assert_eq!(filled.selected_color, Some(Color::srgb(0.3, 0.3, 0.3)));
    assert_eq!(filled.press_elevation, Some(ElevationLevel::Level3));
}

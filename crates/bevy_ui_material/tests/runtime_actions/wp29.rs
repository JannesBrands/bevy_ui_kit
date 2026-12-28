//! WP-29-1 (md-buttons B18/B27/B28/B29):
//! runtime geometry bindings on FAB/extended-FAB/segmented/toggle/chip,
//! palette-snap clearing of running transitions, extended-FAB size/icon
//! synchronization, and extended-FAB widget parameters.

use super::common::{
    children_of, color_close, current_theme, has_text, node, painted_of, root, test_app, tick,
};
use super::{click_pointer, hover};

use std::time::Duration;

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::input_focus::InputFocus;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Node, Text, Val};
use bevy::text::{FontSize, TextFont};
use bevy::ui::BackgroundColor;

use bevy_ui_material::components::actions::{
    ExtendedFab, Md3ButtonIcon, Md3ButtonStyle, Md3ButtonVariant, Md3CommonButton, Md3ExtendedFab,
    Md3ExtendedFabSize, Md3Fab, Md3FabSize, Md3SegmentedButton, Md3SegmentedButtonState,
    Md3ToggleButtons,
};
use bevy_ui_material::components::communication::Md3TooltipState;
use bevy_ui_material::components::selection::{Md3Chip, Md3ChipKind};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::states::Md3Disabled;
use bevy_ui_material::effects::state_layer::Md3ActionPaletteTransition;
use bevy_ui_material::foundations::state_property::Md3StateProperty as StateProperty;
use bevy_ui_material::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy_ui_material::{
    Md3FabSizeConstraints, Md3FloatingActionButtonThemeData, Md3MaterialTapTargetSize,
    Md3ThemeGeometryBinding, Md3VisualDensity,
};

/// Finds the built-in label child of an action root.
fn label_child(app: &App, entity: Entity) -> Entity {
    children_of(app, painted_of(app, entity))
        .into_iter()
        .find(|child| {
            app.world().get::<Text>(*child).is_some()
                && app.world().get::<Md3ButtonIcon>(*child).is_none()
        })
        .expect("label child")
}

/// Finds the built-in icon child of an action root.
fn icon_child(app: &App, entity: Entity) -> Option<Entity> {
    children_of(app, painted_of(app, entity))
        .into_iter()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
}

/// B18: the Extended-FAB geometry binding leaves an unset widget
/// tap-target policy unpinned and keeps its adopted baseline across
/// syncs, so a runtime theme tap-target change rewrites the footprint.
#[test]
fn wp29_extended_fab_geometry_binding_follows_theme_tap_target_at_runtime() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .floating_action_button_theme = Some(Md3FloatingActionButtonThemeData {
        extended_size_constraints: Some(Md3FabSizeConstraints::tight(120.0, 40.0)),
        ..Md3FloatingActionButtonThemeData::default()
    });
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create").spawn(&mut commands, parent, &theme)
    };
    app.update();
    let binding = app
        .world()
        .get::<Md3ThemeGeometryBinding>(fab)
        .expect("extended binding");
    assert_eq!(
        binding.tap_target_size, None,
        "an unset widget tap target follows the theme (not pinned)"
    );
    let outer = node(&app, fab); // painted
    assert_eq!(outer.height, Val::Px(40.0));
    assert_eq!(outer.min_width, Val::Px(120.0));
    let root_node = app.world().get::<Node>(fab).expect("root node");
    assert_eq!(root_node.min_height, Val::Px(48.0));

    // Mutate the theme tap target and the spec's label in the same frame:
    // the re-stamped binding must preserve its adopted baseline and apply
    // the unpinned tap-target change.
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .material_tap_target_size = Md3MaterialTapTargetSize::ShrinkWrap;
    app.world_mut()
        .get_mut::<ExtendedFab>(fab)
        .expect("spec")
        .label = "Create task".to_owned();
    app.update();
    app.update();
    let root_node = app.world().get::<Node>(fab).expect("root node");
    assert_eq!(
        root_node.min_height,
        Val::Px(40.0),
        "shrink-wrap drops the 48 dp footprint floor"
    );
    let binding = app
        .world()
        .get::<Md3ThemeGeometryBinding>(fab)
        .expect("binding");
    assert!(binding.baseline_synced);
    assert_eq!(
        binding.applied_tap_target_size,
        Md3MaterialTapTargetSize::ShrinkWrap
    );

    // Compact density does not shrink the FAB (pinned standard), while
    // padded tap target restores the 48 dp standard footprint.
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.visual_density = Md3VisualDensity::COMPACT;
        theme.material_tap_target_size = Md3MaterialTapTargetSize::Padded;
    }
    app.update();
    app.update();
    let painted = node(&app, fab);
    assert_eq!(painted.height, Val::Px(40.0));
    assert_eq!(painted.min_width, Val::Px(120.0));
    let root_node = app.world().get::<Node>(fab).expect("root node");
    assert_eq!(
        root_node.min_height,
        Val::Px(48.0),
        "FAB footprint stays at the standard 48 dp padded target"
    );
}

/// B18: the standard FAB stamps the same binding; small FAB footprint
/// follows the theme tap target at runtime.
#[test]
fn wp29_standard_fab_geometry_binding_follows_theme_tap_target() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .size(Md3FabSize::Small)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let binding = app
        .world()
        .get::<Md3ThemeGeometryBinding>(fab)
        .expect("standard FAB binding");
    assert_eq!(binding.tap_target_size, None);
    assert_eq!(
        app.world().get::<Node>(fab).expect("root").min_height,
        Val::Px(48.0)
    );

    app.world_mut()
        .resource_mut::<Md3Theme>()
        .material_tap_target_size = Md3MaterialTapTargetSize::ShrinkWrap;
    app.update();
    let root_node = app.world().get::<Node>(fab).expect("root");
    assert_eq!(root_node.min_height, Val::Px(40.0));
    assert_eq!(root_node.min_width, Val::Px(40.0));
}

/// B18: segmented/toggle/chip bindings follow runtime density and
/// tap-target changes as far as their `Node` geometry permits.
#[test]
fn wp29_segmented_toggle_chip_geometry_follow_theme_at_runtime() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .spawn(&mut commands, parent, &theme)
    };
    let toggle = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("A")
            .constraints_min(32.0, 32.0)
            .spawn(&mut commands, parent, &theme)
    };
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Tag", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(
        app.world()
            .get::<Md3ThemeGeometryBinding>(segmented)
            .is_some(),
        "segmented root stamps the geometry binding"
    );
    let toggle_cell = children_of(&app, toggle)[0];
    let toggle_binding = app
        .world()
        .get::<Md3ThemeGeometryBinding>(toggle_cell)
        .expect("toggle cell binding");
    assert_eq!(toggle_binding.tap_target_size, None);
    let chip_binding = app
        .world()
        .get::<Md3ThemeGeometryBinding>(chip)
        .expect("chip binding");
    assert_eq!(chip_binding.tap_target_size, None);

    // Compact density + padded: segmented bar 40 (40 + dy + 8), toggle
    // cell keeps its standard-density 48 cross floor, chip root 40.
    app.world_mut().resource_mut::<Md3Theme>().visual_density = Md3VisualDensity::COMPACT;
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .get::<Node>(segmented)
            .expect("segmented node")
            .height,
        Val::Px(40.0)
    );
    let toggle_cell_node = app.world().get::<Node>(toggle_cell).expect("cell node");
    assert_eq!(toggle_cell_node.min_width, Val::Px(32.0));
    assert_eq!(toggle_cell_node.min_height, Val::Px(48.0));
    let chip_node = app.world().get::<Node>(chip).expect("chip node");
    assert_eq!(chip_node.height, Val::Px(40.0));
    assert_eq!(chip_node.min_width, Val::Px(40.0));

    // Shrink-wrap: segmented collapses to its 32 dp compact bar, toggle
    // cross floor drops, chip collapses to its painted height (the
    // spawn-resolved 38 dp floor at standard density).
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .material_tap_target_size = Md3MaterialTapTargetSize::ShrinkWrap;
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .get::<Node>(segmented)
            .expect("segmented node")
            .height,
        Val::Px(32.0)
    );
    let toggle_cell_node = app.world().get::<Node>(toggle_cell).expect("cell node");
    assert_eq!(toggle_cell_node.min_width, Val::Px(32.0));
    assert_eq!(toggle_cell_node.min_height, Val::Px(32.0));
    let chip_node = app.world().get::<Node>(chip).expect("chip node");
    assert_eq!(chip_node.height, Val::Px(38.0));
    assert_eq!(chip_node.min_width, Val::Px(0.0));
}

/// B27: a palette snap removes a still-running older transition so it
/// cannot overwrite the freshly seeded target colours on later frames.
#[test]
fn wp29_palette_snap_clears_running_transition() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let first = Color::srgb_u8(0x10, 0x20, 0x30);
    let second = Color::srgb_u8(0xF0, 0xE0, 0xD0);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add).spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.world_mut()
        .get_mut::<bevy_ui_material::components::actions::Fab>(fab)
        .expect("fab")
        .background_color = Some(first);
    app.update();
    assert!(
        app.world().get::<Md3ActionPaletteTransition>(fab).is_some(),
        "first color change starts the 200 ms palette blend"
    );
    tick(&mut app, Duration::from_millis(100));
    let painted = painted_of(&app, fab);
    assert!(
        !color_close(
            app.world()
                .get::<BackgroundColor>(painted)
                .expect("background")
                .0,
            first
        ),
        "transition is still mid-flight at 100 ms"
    );

    // Reduced Motion snaps to the new target and clears the old blend.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    app.world_mut()
        .get_mut::<bevy_ui_material::components::actions::Fab>(fab)
        .expect("fab")
        .background_color = Some(second);
    app.update();
    assert!(
        app.world().get::<Md3ActionPaletteTransition>(fab).is_none(),
        "snap removes the running transition"
    );
    assert!(
        color_close(
            app.world()
                .get::<BackgroundColor>(painted)
                .expect("background")
                .0,
            second
        ),
        "snap seeds the target color immediately"
    );
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(16));
        assert!(
            color_close(
                app.world()
                    .get::<BackgroundColor>(painted)
                    .expect("background")
                    .0,
                second
            ),
            "the removed old transition cannot overwrite the target"
        );
    }
}

/// B27: the live style-state snap path (`style_live.rs`) also clears a
/// running transition when Reduced Motion flips mid-flight.
#[test]
fn wp29_style_live_snap_clears_running_transition() {
    let base = Color::srgb_u8(0x10, 0x20, 0x30);
    let hovered_color = Color::srgb_u8(0x90, 0xA0, 0xB0);
    let style = Md3ButtonStyle {
        background_color: Some(
            StateProperty::new()
                .with_default(base)
                .with_hovered(hovered_color),
        ),
        animation_duration_secs: Some(0.2),
        ..Md3ButtonStyle::empty()
    };
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Hover")
            .variant(Md3ButtonVariant::Filled)
            .style(style)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let painted = painted_of(&app, button);
    hover(&mut app, button, true);
    assert!(
        app.world()
            .get::<Md3ActionPaletteTransition>(button)
            .is_some(),
        "hover starts a running transition"
    );
    tick(&mut app, Duration::from_millis(100));
    assert!(
        !color_close(
            app.world()
                .get::<BackgroundColor>(painted)
                .expect("background")
                .0,
            base
        ),
        "hover transition is mid-flight"
    );

    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    app.world_mut()
        .entity_mut(button)
        .insert(PickingInteraction::None);
    app.update();
    assert!(
        app.world()
            .get::<Md3ActionPaletteTransition>(button)
            .is_none(),
        "live style snap removes the running transition"
    );
    assert!(
        color_close(
            app.world()
                .get::<BackgroundColor>(painted)
                .expect("background")
                .0,
            base
        ),
        "live style snap seeds the target immediately"
    );
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(16));
        assert!(
            color_close(
                app.world()
                    .get::<BackgroundColor>(painted)
                    .expect("background")
                    .0,
                base
            ),
            "old transition cannot overwrite the live snap"
        );
    }
}

/// B27: zero `ButtonStyle.animationDuration` from a running 200 ms blend
/// snaps and clears the old transition.
#[test]
fn wp29_zero_animation_duration_snap_clears_running_transition() {
    let base = Color::srgb_u8(0x20, 0x30, 0x40);
    let hovered_color = Color::srgb_u8(0x80, 0x90, 0xA0);
    let style = Md3ButtonStyle {
        background_color: Some(
            StateProperty::new()
                .with_default(base)
                .with_hovered(hovered_color),
        ),
        animation_duration_secs: Some(0.2),
        ..Md3ButtonStyle::empty()
    };
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Duration")
            .variant(Md3ButtonVariant::Filled)
            .style(style)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let painted = painted_of(&app, button);
    hover(&mut app, button, true);
    tick(&mut app, Duration::from_millis(100));
    assert!(
        app.world()
            .get::<Md3ActionPaletteTransition>(button)
            .is_some()
    );
    app.world_mut()
        .get_mut::<bevy_ui_material::components::actions::CommonButton>(button)
        .expect("spec")
        .style
        .animation_duration_secs = Some(0.0);
    app.update();
    assert!(
        app.world()
            .get::<Md3ActionPaletteTransition>(button)
            .is_none()
    );
    assert!(color_close(
        app.world()
            .get::<BackgroundColor>(painted)
            .expect("background")
            .0,
        hovered_color
    ));
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(16));
        assert!(color_close(
            app.world()
                .get::<BackgroundColor>(painted)
                .expect("background")
                .0,
            hovered_color
        ));
    }
}

/// B28: runtime `size`/`icon_size_dp` mutations update root typography, label
/// font, icon font/node size, and the content gap.
#[test]
fn wp29_extended_fab_size_and_icon_size_mutations_sync_typography_and_gap() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .floating_action_button_theme = Some(Md3FloatingActionButtonThemeData {
        extended_icon_label_spacing: Some(12.0),
        ..Md3FloatingActionButtonThemeData::default()
    });
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create").spawn(&mut commands, parent, &theme)
    };
    app.update();
    let label = app
        .world()
        .get::<ExtendedFab>(fab)
        .expect("spec")
        .label_entity;
    let icon = icon_child(&app, fab).expect("icon");
    assert_eq!(
        app.world().get::<ThemeTypography>(fab).expect("root").0,
        TypeScaleToken::LabelLarge
    );
    assert_eq!(
        app.world().get::<ThemeTypography>(label),
        None,
        "label inherits the root token; sync writes its concrete font"
    );
    assert_eq!(
        node(&app, fab).column_gap,
        Val::Px(12.0),
        "theme extendedIconLabelSpacing at spawn"
    );

    // Small -> Large: tier label token changes LabelLarge -> TitleMedium
    // (14 -> 16 sp) and icon 24 -> 36 dp.
    app.world_mut()
        .get_mut::<ExtendedFab>(fab)
        .expect("spec")
        .size = Md3ExtendedFabSize::Large;
    app.update();
    assert_eq!(
        app.world().get::<ThemeTypography>(fab).expect("root").0,
        TypeScaleToken::TitleMedium
    );
    let label_font = app
        .world()
        .get::<TextFont>(label)
        .expect("label font")
        .font_size;
    assert!(
        matches!(label_font, FontSize::Px(px) if (px - 16.0).abs() < 1.0e-4),
        "large extended label uses titleMedium 16 sp, got {label_font:?}"
    );
    let icon_font = app
        .world()
        .get::<TextFont>(icon)
        .expect("icon font")
        .font_size;
    assert!(
        matches!(icon_font, FontSize::Px(px) if (px - 36.0).abs() < 1.0e-4),
        "large extended icon paints 36 dp, got {icon_font:?}"
    );
    let icon_node = app.world().get::<Node>(icon).expect("icon node");
    assert_eq!(icon_node.width, Val::Px(36.0));
    assert_eq!(icon_node.height, Val::Px(36.0));
    assert_eq!(node(&app, fab).column_gap, Val::Px(12.0));

    // Runtime iconSize override updates the existing glyph without respawn.
    {
        let mut spec = app.world_mut().get_mut::<ExtendedFab>(fab).expect("spec");
        spec.icon_size_dp = Some(20.0);
        spec.icon = Some(Md3IconId::Delete);
    }
    app.update();
    let icon = icon_child(&app, fab).expect("icon");
    let icon_font = app
        .world()
        .get::<TextFont>(icon)
        .expect("icon font")
        .font_size;
    assert!(
        matches!(icon_font, FontSize::Px(px) if (px - 20.0).abs() < 1.0e-4),
        "iconSize override updates icon font, got {icon_font:?}"
    );
    let icon_node = app.world().get::<Node>(icon).expect("icon node");
    assert_eq!(icon_node.width, Val::Px(20.0));
    assert_eq!(icon_node.height, Val::Px(20.0));
    assert_eq!(
        app.world().get::<Md3ButtonIcon>(icon).expect("marker").icon,
        Md3IconId::Delete
    );
    assert_eq!(node(&app, fab).column_gap, Val::Px(12.0));
}

/// B29: `ExtendedFab` accepts background/foreground colors, tooltip,
/// autofocus, and custom child parameters with spawn and runtime wiring.
#[test]
fn wp29_extended_fab_widget_parameters_background_tooltip_autofocus_child() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let bg = Color::srgb_u8(0x11, 0x22, 0x33);
    let fg = Color::srgb_u8(0xEE, 0xDD, 0xCC);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create item")
            .background_color(bg)
            .foreground_color(fg)
            .tooltip("Create tip")
            .autofocus(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let painted = painted_of(&app, fab);
    let label = label_child(&app, fab);
    let icon = icon_child(&app, fab).expect("icon");
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(painted)
            .expect("background")
            .0,
        bg
    );
    assert!(
        app.world().get::<ThemeBackgroundColor>(painted).is_none(),
        "explicit background paints directly"
    );
    assert_eq!(
        app.world()
            .get::<bevy::text::TextColor>(label)
            .expect("label color")
            .0,
        fg
    );
    assert_eq!(
        app.world()
            .get::<bevy::text::TextColor>(icon)
            .expect("icon color")
            .0,
        fg
    );
    assert!(app.world().get::<Md3TooltipState>(fab).is_some());
    assert!(has_text(&app, fab, "Create tip"));
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(fab));

    // Runtime parameter mutations repaint colors and tooltip.
    let bg2 = Color::srgb_u8(0x44, 0x55, 0x66);
    let fg2 = Color::srgb_u8(0xAA, 0xBB, 0xCC);
    {
        let mut spec = app.world_mut().get_mut::<ExtendedFab>(fab).expect("spec");
        spec.background_color = Some(bg2);
        spec.foreground_color = Some(fg2);
        spec.tooltip = Some("Updated tip".to_owned());
    }
    app.update();
    tick(&mut app, Duration::from_secs_f32(0.2));
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(painted)
            .expect("background")
            .0,
        bg2
    );
    assert_eq!(
        app.world()
            .get::<bevy::text::TextColor>(label)
            .expect("label color")
            .0,
        fg2
    );
    assert!(has_text(&app, fab, "Updated tip"));
    assert!(!has_text(&app, fab, "Create tip"));

    // Custom child replaces the built-in row; content sync leaves it alone.
    let custom = app
        .world_mut()
        .spawn((Text::new("Custom"), Node::default()))
        .id();
    let custom_fab = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Ignored")
            .child(custom)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(
        children_of(&app, painted_of(&app, custom_fab)),
        vec![custom]
    );
    let mut spec = app
        .world_mut()
        .get_mut::<ExtendedFab>(custom_fab)
        .expect("spec");
    spec.label = "Still ignored".to_owned();
    spec.disabled = true;
    app.update();
    assert_eq!(
        children_of(&app, painted_of(&app, custom_fab)),
        vec![custom],
        "content sync keeps the host-owned child untouched"
    );
    assert!(app.world().get::<Md3Disabled>(custom_fab).is_some());

    // Disabled extended FAB never takes autofocus.
    let mut disabled_app = test_app();
    let disabled_parent = root(&mut disabled_app);
    let disabled_theme = current_theme(&disabled_app);
    {
        let mut commands = disabled_app.world_mut().commands();
        let _ = Md3ExtendedFab::new(Md3IconId::Add, "Disabled")
            .autofocus(true)
            .disabled(true)
            .spawn(&mut commands, disabled_parent, &disabled_theme);
    }
    disabled_app.update();
    assert_eq!(disabled_app.world().resource::<InputFocus>().get(), None);
}

/// B29/activation: extended FAB collapse/expand continues to work after
/// adding the new widget parameters, and press/release helpers remain used.
#[test]
fn wp29_extended_fab_collapse_with_explicit_parameters() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let bg = Color::srgb_u8(0x01, 0x02, 0x03);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Collapse")
            .collapsible(true)
            .background_color(bg)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let label = app
        .world()
        .get::<ExtendedFab>(fab)
        .expect("spec")
        .label_entity;
    click_pointer(&mut app, fab);
    assert!(!app.world().get::<ExtendedFab>(fab).expect("spec").expanded);
    assert_eq!(node(&app, fab).width, Val::Px(56.0));
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(painted_of(&app, fab))
            .expect("background")
            .0,
        bg
    );
    assert_eq!(
        app.world().get::<Node>(label).expect("label node").display,
        bevy::ui::Display::None
    );
}

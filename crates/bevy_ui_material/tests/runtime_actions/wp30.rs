//! WP-30-1 (md-buttons B30/B31/B18-rest/B15):
//! palette-transition stop on chip/segmented disable, extended-FAB shared
//! typography resolution, runtime layout/theme-replacement/fixed-size/icon
//! binding coverage, and the mouse-cursor contract across action widgets.

use super::common::{children_of, current_theme, node, painted_of, root, test_app, tick};
use super::hover;

use std::time::Duration;

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Node, Text, TextColor, Val};
use bevy::text::{FontSize, FontWeight, LetterSpacing, LineHeight, TextFont};
use bevy::ui::BackgroundColor;
use bevy::window::{CursorIcon, SystemCursorIcon, Window};
use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent, MouseCursor, TextScaler};

use bevy_ui_material::Md3ThemeGeometryBinding;
use bevy_ui_material::components::actions::{
    ExtendedFab, Fab, Md3ButtonIcon, Md3ButtonSize, Md3ButtonStyle, Md3ButtonVariant,
    Md3CommonButton, Md3ExtendedFab, Md3Fab, Md3IconButton, Md3IconButtonConstraints,
    Md3IconButtonVariant, Md3SegmentItem, Md3SegmentedButton, Md3SegmentedButtonState,
    Md3ToggleButtons, SegmentedButton, ToggleButtons,
};
use bevy_ui_material::components::selection::{Md3Chip, Md3ChipKind, Md3ChipState};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::interaction::{Md3InteractionState, Md3MouseCursor};
use bevy_ui_material::effects::state_layer::Md3ActionPaletteTransition;
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_layer::disabled_color;
use bevy_ui_material::foundations::state_property::Md3StateProperty as StateProperty;
use bevy_ui_material::foundations::text_theme::{PartialTypeStyle, ThemeTypographyPatch};
use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};
use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy_ui_material::{Md3FloatingActionButtonThemeData, Md3MaterialTapTargetSize};

fn label_child(app: &App, entity: Entity) -> Entity {
    children_of(app, painted_of(app, entity))
        .into_iter()
        .find(|child| {
            app.world().get::<Text>(*child).is_some()
                && app.world().get::<Md3ButtonIcon>(*child).is_none()
        })
        .expect("label child")
}

fn icon_child(app: &App, entity: Entity) -> Entity {
    children_of(app, painted_of(app, entity))
        .into_iter()
        .find(|child| app.world().get::<Md3ButtonIcon>(*child).is_some())
        .expect("icon child")
}

fn cursor_resolves_to(app: &App, entity: Entity, expected: SystemCursorIcon) {
    let cursor = app
        .world()
        .get::<Md3MouseCursor>(entity)
        .expect("Md3MouseCursor component");
    assert_eq!(
        cursor.resolve(Md3InteractionState::new()),
        Some(MouseCursor::System(expected))
    );
}

// ── B30: disabling stops a running palette transition ─────────────────────

#[test]
fn wp30_chip_disable_stops_running_palette_transition() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    // A widget background override makes Flutter's tween endpoints
    // differ, so selection animates; a framework-default chip snaps
    // (covered in the chip runtime tests).
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Tag", Md3ChipKind::Filter)
            .background_color(StateProperty::constant(SemanticToken::Primary))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let paint = children_of(&app, chip)[0];
    let label = children_of(&app, paint)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Text>(*child)
                .is_some_and(|text| text.0 == "Tag")
        })
        .expect("chip label");

    // Selecting starts the 195 ms chip palette blend.
    app.world_mut()
        .get_mut::<Md3ChipState>(chip)
        .expect("chip state")
        .selected = true;
    app.update();
    assert!(
        app.world()
            .get::<Md3ActionPaletteTransition>(chip)
            .is_some(),
        "selection starts the chip palette transition"
    );
    tick(&mut app, Duration::from_millis(100));

    // Disabling mid-flight must remove the running blend and keep the
    // disabled palette on screen for the following frames.
    app.world_mut()
        .get_mut::<Md3ChipState>(chip)
        .expect("chip state")
        .disabled = true;
    app.update();
    assert!(
        app.world()
            .get::<Md3ActionPaletteTransition>(chip)
            .is_none(),
        "disabling removes the running chip transition"
    );
    let scheme = current_theme(&app).color_scheme();
    let disabled_container = disabled_color(&scheme, 0.12);
    let disabled_content = disabled_color(&scheme, 0.38);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(paint)
            .expect("paint background")
            .0,
        disabled_container
    );
    assert_eq!(
        app.world().get::<TextColor>(label).expect("label color").0,
        disabled_content
    );
    for _ in 0..5 {
        tick(&mut app, Duration::from_millis(16));
        assert_eq!(
            app.world()
                .get::<BackgroundColor>(paint)
                .expect("paint background")
                .0,
            disabled_container,
            "the old blend cannot overwrite the disabled container"
        );
        assert_eq!(
            app.world().get::<TextColor>(label).expect("label color").0,
            disabled_content,
            "the old blend cannot overwrite the disabled content"
        );
    }
}

#[test]
fn wp30_segmented_disable_stops_running_palette_transition() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let items = app
        .world()
        .get::<SegmentedButton>(group)
        .expect("segmented spec")
        .items
        .clone();
    let item = app
        .world()
        .get::<Md3SegmentItem>(items[0])
        .expect("segment item");
    let surface = item.surface;
    let label = item.label_entity.expect("segment label");

    // Programmatic selection change starts the 200 ms segment palette blend.
    app.world_mut()
        .get_mut::<SegmentedButton>(group)
        .expect("segmented spec")
        .selected = vec![0];
    app.update();
    assert!(
        app.world()
            .get::<Md3ActionPaletteTransition>(items[0])
            .is_some(),
        "selection starts the segment palette transition"
    );
    tick(&mut app, Duration::from_millis(100));

    // Disabling the group mid-flight removes the running blend and paints
    // the disabled (transparent + 38 % content) row.
    app.world_mut()
        .get_mut::<SegmentedButton>(group)
        .expect("segmented spec")
        .disabled = true;
    app.update();
    for item in &items {
        assert!(
            app.world()
                .get::<Md3ActionPaletteTransition>(*item)
                .is_none(),
            "disabling removes running segment transitions"
        );
    }
    let scheme = current_theme(&app).color_scheme();
    let disabled_content = disabled_color(&scheme, 0.38);
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(surface)
            .expect("surface background")
            .0,
        Color::NONE
    );
    assert_eq!(
        app.world()
            .get::<TextColor>(surface)
            .expect("surface content")
            .0,
        disabled_content
    );
    assert_eq!(
        app.world()
            .get::<TextColor>(label)
            .expect("label content")
            .0,
        disabled_content
    );
    for _ in 0..5 {
        tick(&mut app, Duration::from_millis(16));
        assert_eq!(
            app.world()
                .get::<BackgroundColor>(surface)
                .expect("surface background")
                .0,
            Color::NONE,
            "the old blend cannot overwrite the disabled surface"
        );
        assert_eq!(
            app.world()
                .get::<TextColor>(label)
                .expect("label content")
                .0,
            disabled_content,
            "the old blend cannot overwrite the disabled label"
        );
    }
}

// ── B31: extended-FAB typography uses the shared resolver in-frame ────────

#[test]
fn wp30_extended_fab_size_change_uses_shared_typography_resolver() {
    let mut app = test_app();
    let parent = root(&mut app);
    app.world_mut().entity_mut(parent).insert((
        ThemeTypographyPatch::new(
            PartialTypeStyle::new()
                .with_size_sp(18.0)
                .with_weight(700)
                .with_tracking_sp(0.75),
        ),
        MediaQueryDataComponent(
            MediaQueryData::default().with_text_scaler(TextScaler::linear(2.0)),
        ),
    ));
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create").spawn(&mut commands, parent, &theme)
    };
    app.update();
    let label = app
        .world()
        .get::<ExtendedFab>(fab)
        .expect("extended fab")
        .label_entity;

    app.world_mut()
        .get_mut::<ExtendedFab>(fab)
        .expect("extended fab")
        .size = bevy_ui_material::components::actions::Md3ExtendedFabSize::Large;
    app.update();

    assert_eq!(
        app.world()
            .get::<ThemeTypography>(fab)
            .expect("root token")
            .0,
        TypeScaleToken::TitleMedium
    );
    let font = app.world().get::<TextFont>(label).expect("label font");
    assert!(
        matches!(font.font_size, FontSize::Px(px) if (px - 36.0).abs() < 1.0e-4),
        "patched 18 sp × media scaler 2.0 = 36px in the same frame, got {:?}",
        font.font_size
    );
    assert_eq!(
        font.weight,
        FontWeight(700),
        "ancestor weight patch survives the size sync"
    );
    assert_eq!(
        app.world()
            .get::<LetterSpacing>(label)
            .expect("letter spacing"),
        &LetterSpacing::Px(0.75)
    );
    assert_eq!(
        app.world().get::<LineHeight>(label).expect("line height"),
        &LineHeight::RelativeToFont(24.0 / 16.0),
        "line height keeps the TitleMedium ratio across the size patch"
    );
}

// ── B18 rest: global theme replacement + live layout + bindings ───────────

#[test]
fn wp30_global_theme_replacement_repaints_concrete_disabled_colors() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .variant(Md3ButtonVariant::Filled)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.world_mut()
        .get_mut::<bevy_ui_material::components::actions::CommonButton>(button)
        .expect("common spec")
        .disabled = true;
    app.update();
    tick(&mut app, Duration::from_millis(250));
    let label = label_child(&app, button);

    // Plain global resource replacement (no ThemeScope/transitional theme)
    // must repaint direct disabled colours, not wait for a spec mutation.
    let mut new_theme = current_theme(&app)
        .with_color_override(SemanticToken::OnSurface, Color::srgb(0.9, 0.1, 0.1));
    new_theme.reduced_motion = true;
    app.world_mut().insert_resource(new_theme);
    app.update();

    let scheme = current_theme(&app).color_scheme();
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(painted_of(&app, button))
            .expect("disabled background")
            .0,
        disabled_color(&scheme, 0.12)
    );
    assert_eq!(
        app.world()
            .get::<TextColor>(label)
            .expect("disabled label")
            .0,
        disabled_color(&scheme, 0.38)
    );
}

#[test]
fn wp30_common_button_live_text_scale_rtl_and_spec_size() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .variant(Md3ButtonVariant::Filled)
            .icon(Md3IconId::Add)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(node(&app, button).padding.left, Val::Px(16.0));
    assert_eq!(node(&app, button).padding.right, Val::Px(24.0));
    let label = label_child(&app, button);
    let icon = icon_child(&app, button);
    assert_eq!(
        app.world()
            .get::<TextFont>(label)
            .expect("label font")
            .font_size,
        FontSize::Px(14.0)
    );

    // Runtime theme text scale: baseline padding/gap shrink and label grows.
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_text_scale(2.0);
    app.update();
    let scaled = node(&app, button);
    assert_eq!(scaled.padding.left, Val::Px(8.0));
    assert_eq!(scaled.padding.right, Val::Px(12.0));
    assert_eq!(scaled.column_gap, Val::Px(4.0));
    assert_eq!(
        app.world()
            .get::<TextFont>(label)
            .expect("label font")
            .font_size,
        FontSize::Px(28.0),
        "label follows the 2× text scale without a respawn"
    );

    // Runtime theme direction: padding mirrors and the logical start icon
    // moves behind the label (physical first child becomes the label).
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    app.update();
    let rtl = node(&app, button);
    assert_eq!(rtl.padding.left, Val::Px(12.0));
    assert_eq!(rtl.padding.right, Val::Px(8.0));
    let order = children_of(&app, painted_of(&app, button));
    assert_eq!(order.first().copied(), Some(label));
    assert_eq!(order.get(1).copied(), Some(icon));

    // Spec size mutation: geometry, label token/font, and icon size follow.
    app.world_mut()
        .get_mut::<bevy_ui_material::components::actions::CommonButton>(button)
        .expect("common spec")
        .size = Md3ButtonSize::Large;
    app.update();
    assert_eq!(node(&app, button).min_height, Val::Px(96.0));
    assert_eq!(
        app.world()
            .get::<ThemeTypography>(button)
            .expect("root token")
            .0,
        TypeScaleToken::HeadlineSmall
    );
    let large_font = app
        .world()
        .get::<TextFont>(label)
        .expect("label font")
        .font_size;
    assert!(
        matches!(large_font, FontSize::Px(px) if (px - 48.0).abs() < 1.0e-4),
        "HeadlineSmall 24 sp × 2.0 = 48px, got {large_font:?}"
    );
    let icon_node = app.world().get::<Node>(icon).expect("icon node");
    assert_eq!(icon_node.width, Val::Px(32.0));
    assert_eq!(icon_node.height, Val::Px(32.0));
    assert_eq!(
        app.world()
            .get::<TextFont>(icon)
            .expect("icon font")
            .font_size,
        FontSize::Px(32.0)
    );
}

#[test]
fn wp30_fixed_size_common_and_constrained_icon_keep_geometry_binding() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fixed = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Fixed")
            .fixed_size_dp(80.0, 40.0)
            .spawn(&mut commands, parent, &theme)
    };
    let constrained = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .variant(Md3IconButtonVariant::Filled)
            .constraints(
                Md3IconButtonConstraints::new(32.0, 32.0)
                    .with_max_width_dp(60.0)
                    .with_max_height_dp(60.0),
            )
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(
        app.world().get::<Md3ThemeGeometryBinding>(fixed).is_some(),
        "fixed-size common buttons carry the geometry binding"
    );
    let icon_binding = app
        .world()
        .get::<Md3ThemeGeometryBinding>(constrained)
        .expect("constrained icon binding");
    assert_eq!(icon_binding.max_width_dp, Some(60.0));
    assert_eq!(icon_binding.max_height_dp, Some(60.0));

    let fixed_painted = node(&app, fixed);
    assert_eq!(fixed_painted.width, Val::Px(80.0));
    assert_eq!(fixed_painted.height, Val::Px(40.0));
    let fixed_root = app.world().get::<Node>(fixed).expect("fixed root node");
    assert_eq!(fixed_root.min_height, Val::Px(48.0));
    let icon_root = app
        .world()
        .get::<Node>(constrained)
        .expect("icon root node");
    assert_eq!(icon_root.min_height, Val::Px(48.0));

    // Runtime tap-target policy change rewrites both footprints.
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .material_tap_target_size = Md3MaterialTapTargetSize::ShrinkWrap;
    app.update();
    let fixed_root = app.world().get::<Node>(fixed).expect("fixed root node");
    assert_eq!(fixed_root.min_width, Val::Px(80.0));
    assert_eq!(fixed_root.min_height, Val::Px(40.0));
    let fixed_painted = node(&app, fixed);
    assert_eq!(fixed_painted.width, Val::Px(80.0));
    assert_eq!(fixed_painted.height, Val::Px(40.0));
    let icon_root = app
        .world()
        .get::<Node>(constrained)
        .expect("icon root node");
    assert_eq!(icon_root.min_width, Val::Px(32.0));
    assert_eq!(icon_root.min_height, Val::Px(32.0));
}

#[test]
fn wp30_segmented_rebuilds_on_theme_text_scale_and_direction() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let first_items = app
        .world()
        .get::<SegmentedButton>(group)
        .expect("segmented spec")
        .items
        .clone();
    let first_surface = app
        .world()
        .get::<Md3SegmentItem>(first_items[0])
        .expect("segment item")
        .surface;
    assert_eq!(
        app.world()
            .get::<Node>(first_surface)
            .expect("surface node")
            .padding
            .left,
        Val::Px(12.0)
    );

    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_text_scale(2.0);
    app.update();
    let scaled_items = app
        .world()
        .get::<SegmentedButton>(group)
        .expect("segmented spec")
        .items
        .clone();
    let scaled_surface = app
        .world()
        .get::<Md3SegmentItem>(scaled_items[0])
        .expect("segment item")
        .surface;
    assert_eq!(
        app.world()
            .get::<Node>(scaled_surface)
            .expect("surface node")
            .padding
            .left,
        Val::Px(8.0),
        "runtime text scale refreshes the scaled segment padding"
    );

    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    app.update();
    assert_eq!(
        app.world()
            .get::<Node>(group)
            .expect("group node")
            .flex_direction,
        bevy::prelude::FlexDirection::RowReverse
    );
    let rtl_items = app
        .world()
        .get::<SegmentedButton>(group)
        .expect("segmented spec")
        .items
        .clone();
    let rtl_first_surface = app
        .world()
        .get::<Md3SegmentItem>(rtl_items[0])
        .expect("segment item")
        .surface;
    let radii = app
        .world()
        .get::<Node>(rtl_first_surface)
        .expect("surface node")
        .border_radius;
    assert_eq!(radii.top_right.x, Val::Px(19.0));
    assert_eq!(radii.top_left.x, Val::Px(0.0));
}

#[test]
fn wp30_fab_icon_size_mutation_and_extended_fab_rtl_update_live() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .size(bevy_ui_material::components::actions::Md3FabSize::Standard)
            .spawn(&mut commands, parent, &theme)
    };
    let extended = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create").spawn(&mut commands, parent, &theme)
    };
    app.update();
    let fab_icon = icon_child(&app, fab);
    assert_eq!(
        app.world()
            .get::<TextFont>(fab_icon)
            .expect("fab icon font")
            .font_size,
        FontSize::Px(24.0)
    );
    app.world_mut()
        .get_mut::<Fab>(fab)
        .expect("fab spec")
        .icon_size_dp = Some(32.0);
    app.update();
    assert_eq!(
        app.world()
            .get::<TextFont>(fab_icon)
            .expect("fab icon font")
            .font_size,
        FontSize::Px(32.0)
    );
    let icon_node = app.world().get::<Node>(fab_icon).expect("fab icon node");
    assert_eq!(icon_node.width, Val::Px(32.0));
    assert_eq!(icon_node.height, Val::Px(32.0));

    let initial = node(&app, extended);
    assert_eq!(initial.padding.left, Val::Px(16.0));
    assert_eq!(initial.padding.right, Val::Px(20.0));
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    app.update();
    let rtl = node(&app, extended);
    assert_eq!(rtl.flex_direction, bevy::prelude::FlexDirection::RowReverse);
    assert_eq!(rtl.padding.left, Val::Px(20.0));
    assert_eq!(rtl.padding.right, Val::Px(16.0));
}

// ── B15: mouse-cursor contract across buttons ─────────────────────────────

#[test]
fn wp30_icon_button_style_mouse_cursor_is_published_and_drives_window() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let style = Md3ButtonStyle::empty().mouse_cursor(StateProperty::constant(MouseCursor::System(
        SystemCursorIcon::Grab,
    )));
    let button = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .style(style)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(
        app.world().get::<Md3MouseCursor>(button).is_some(),
        "IconButton style.mouseCursor is published on the root"
    );
    let window = app.world_mut().spawn(Window::default()).id();
    hover(&mut app, button, true);
    assert_eq!(
        app.world()
            .get::<CursorIcon>(window)
            .expect("window cursor"),
        &CursorIcon::System(SystemCursorIcon::Grab)
    );
}

#[test]
fn wp30_disabled_ancestor_and_default_clickable_follow_adaptive_cursor() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Disabled")
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    let child = app.world_mut().spawn(PickingInteraction::default()).id();
    app.world_mut().entity_mut(button).add_child(child);
    let window = app.world_mut().spawn(Window::default()).id();
    app.update();

    hover(&mut app, child, true);
    assert_eq!(
        app.world()
            .get::<CursorIcon>(window)
            .expect("window cursor"),
        &CursorIcon::System(SystemCursorIcon::default()),
        "a hovered child of a disabled root resolves the basic cursor"
    );

    let clickable_style =
        Md3ButtonStyle::empty().mouse_cursor(StateProperty::constant(MouseCursor::click()));
    let clickable = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Clickable")
            .style(clickable_style)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    hover(&mut app, clickable, true);
    assert_eq!(
        app.world()
            .get::<CursorIcon>(window)
            .expect("window cursor"),
        &CursorIcon::System(SystemCursorIcon::Pointer),
        "explicit clickable cursor still resolves the pointer hand"
    );
    hover(&mut app, clickable, false);
    hover(&mut app, child, false);
}

#[test]
fn wp30_all_action_families_publish_configured_mouse_cursors() {
    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.floating_action_button_theme = Some(Md3FloatingActionButtonThemeData {
        mouse_cursor: Some(StateProperty::constant(MouseCursor::System(
            SystemCursorIcon::Crosshair,
        ))),
        ..Md3FloatingActionButtonThemeData::default()
    });
    app.world_mut().insert_resource(theme.clone());
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add).spawn(&mut commands, parent, &theme)
    };
    let explicit_fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .mouse_cursor(MouseCursor::System(SystemCursorIcon::Grab))
            .spawn(&mut commands, parent, &theme)
    };
    let extended = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create")
            .mouse_cursor(MouseCursor::System(SystemCursorIcon::Help))
            .spawn(&mut commands, parent, &theme)
    };
    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .mouse_cursor(MouseCursor::System(SystemCursorIcon::Wait))
            .spawn(&mut commands, parent, &theme)
    };
    let toggles = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("Bold")
            .mouse_cursor(MouseCursor::System(SystemCursorIcon::Progress))
            .spawn(&mut commands, parent, &theme)
    };
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Tag", Md3ChipKind::Filter)
            .mouse_cursor(MouseCursor::System(SystemCursorIcon::NotAllowed))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    cursor_resolves_to(&app, fab, SystemCursorIcon::Crosshair);
    cursor_resolves_to(&app, explicit_fab, SystemCursorIcon::Grab);
    cursor_resolves_to(&app, extended, SystemCursorIcon::Help);
    let segment_items = app
        .world()
        .get::<SegmentedButton>(segmented)
        .expect("segmented spec")
        .items
        .clone();
    for item in segment_items {
        cursor_resolves_to(&app, item, SystemCursorIcon::Wait);
    }
    let cells = app
        .world()
        .get::<ToggleButtons>(toggles)
        .expect("toggle spec")
        .items
        .clone();
    for cell in cells {
        cursor_resolves_to(&app, cell, SystemCursorIcon::Progress);
    }
    cursor_resolves_to(&app, chip, SystemCursorIcon::NotAllowed);
}

//! md-inputs WP-27-1 acceptance tests (Re-Audit #9 rests):
//! MAT-14 toggle tap target resolves `builder ?? theme`, MAT-16
//! switch thumb shadow (M3 default 0 dp / theme slot), MAT-17
//! dropdown-button `alignment` + icon/underline entity slots,
//! MAT-18 dropdown-menu `focus_node` target, MAT-31-Rest slider
//! geometry slots (`trackHeight`, shapes, `minThumbSeparation`).

use super::common::{children_of, current_theme, root, slider_state, test_app};
use super::descendants;

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::Node;
use bevy::text::{Justify, TextLayout};
use bevy::ui::{BackgroundColor, BoxShadow, PositionType, Val};

use bevy_ui_material::Md3MaterialTapTargetSize;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::Md3VisualDensity;
use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3DropdownButton, Md3DropdownButtonAlignment, Md3DropdownButtonState,
    Md3DropdownMenu, Md3DropdownMenuState, Md3RadioButton, Md3Slider, Md3Switch, Md3TapTargetSize,
};
use bevy_ui_material::foundations::elevation::ThemeElevation;
use bevy_ui_material::foundations::shape::ShapeSpec;
use bevy_ui_material::foundations::state_property::{Md3SliderThemeData, Md3SwitchThemeData};
use bevy_ui_material::foundations::theme::LayoutDirection;

fn node_size(app: &App, entity: Entity) -> (f32, f32) {
    let node = app.world().get::<Node>(entity).expect("node");
    let Val::Px(w) = node.width else {
        panic!("expected fixed width, got {:?}", node.width);
    };
    let Val::Px(h) = node.height else {
        panic!("expected fixed height, got {:?}", node.height);
    };
    (w, h)
}

fn theme_with(material_tap_target_size: Md3MaterialTapTargetSize) -> Md3Theme {
    let mut theme = Md3Theme::default();
    theme.material_tap_target_size = material_tap_target_size;
    theme.visual_density = Md3VisualDensity::STANDARD;
    theme
}

/// MAT-14: without a builder size the toggle spawn reads
/// `theme.materialTapTargetSize` (`checkbox.dart:510-525`); the
/// builder override stays highest priority.
#[test]
fn toggle_tap_target_follows_theme_material_tap_target_size() {
    let mut app = test_app();
    let parent = root(&mut app);
    let shrink = theme_with(Md3MaterialTapTargetSize::ShrinkWrap);
    let padded = theme_with(Md3MaterialTapTargetSize::Padded);

    let spawn_all = |app: &mut App, theme: &Md3Theme, shrink_wrap: bool| {
        let mut commands = app.world_mut().commands();
        let checkbox = {
            let builder = Md3Checkbox::new();
            let builder = if shrink_wrap {
                builder.tap_target_size(Md3TapTargetSize::ShrinkWrap)
            } else {
                builder
            };
            builder.spawn(&mut commands, parent, theme)
        };
        let radio = Md3RadioButton::new(0).spawn(&mut commands, parent, theme);
        let switch = Md3Switch::new(false).spawn(&mut commands, parent, theme);
        (checkbox, radio, switch)
    };

    let (checkbox, radio, switch) = spawn_all(&mut app, &shrink, false);
    app.update();
    assert_eq!(
        node_size(&app, checkbox),
        (40.0, 40.0),
        "desktop shrink-wrap theme shrinks the checkbox root to 40 dp"
    );
    assert_eq!(node_size(&app, radio), (40.0, 40.0), "radio follows");
    assert_eq!(
        node_size(&app, switch),
        (60.0, 40.0),
        "switch wrapper collapses to 40 dp height"
    );

    let (checkbox, radio, switch) = spawn_all(&mut app, &padded, false);
    app.update();
    assert_eq!(node_size(&app, checkbox), (48.0, 48.0), "padded theme");
    assert_eq!(node_size(&app, radio), (48.0, 48.0));
    assert_eq!(node_size(&app, switch), (60.0, 48.0));

    // Builder override beats the theme in both directions.
    let (checkbox, _, _) = spawn_all(&mut app, &padded, true);
    app.update();
    assert_eq!(
        node_size(&app, checkbox),
        (40.0, 40.0),
        "explicit builder shrink-wrap wins over a padded theme"
    );
}

fn thumb_of(app: &App, switch: Entity) -> Entity {
    descendants(app, switch)
        .into_iter()
        .find(|entity| app.world().get::<ThemeElevation>(*entity).is_some())
        .expect("switch thumb carries the shadow elevation")
}

/// MAT-16: the M3 default thumb carries no shadow
/// (`_SwitchConfigM3.thumbShadow = kElevationToShadow[0]`, empty);
/// the theme slot and the builder parameter resolve over it, and
/// `0.0` removes the shadow.
#[test]
fn switch_thumb_shadow_uses_elevation_token_and_theme_slot() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let plain = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true).spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let thumb = thumb_of(&app, plain);
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(thumb)
            .expect("thumb elevation")
            .dp(),
        0.0,
        "default thumb shadow is M3 elevation 0 dp"
    );
    assert!(
        app.world().get::<BoxShadow>(thumb).is_none(),
        "M3 default paints no thumb shadow"
    );

    // Theme slot (`Md3Theme.switch_theme`) raises the binding.
    let mut themed = theme_with(Md3MaterialTapTargetSize::Padded);
    themed.switch_theme = Some(Md3SwitchThemeData {
        thumb_shadow_elevation_dp: Some(3.0),
        ..Default::default()
    });
    let themed_switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &themed)
    };
    app.update();
    let themed_thumb = thumb_of(&app, themed_switch);
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(themed_thumb)
            .expect("thumb elevation")
            .dp(),
        3.0,
        "theme thumbShadow slot reaches the thumb"
    );
    let shadow = app
        .world()
        .get::<BoxShadow>(themed_thumb)
        .expect("thumb shadow paint")
        .clone();
    assert!(
        !shadow.0.is_empty(),
        "nonzero elevation paints shadow layers"
    );
    assert_eq!(
        shadow.0[0].y_offset,
        Val::Px(3.0),
        "themed 3 dp shadow starts at y offset 3"
    );

    // Builder parameter wins over the theme slot; 0 removes paint.
    let bare = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false)
            .thumb_shadow_elevation_dp(0.0)
            .spawn(&mut commands, parent, &themed)
    };
    app.update();
    app.update();
    let bare_thumb = thumb_of(&app, bare);
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(bare_thumb)
            .expect("thumb elevation")
            .dp(),
        0.0,
        "builder 0 dp wins over the theme slot"
    );
    assert!(
        app.world().get::<BoxShadow>(bare_thumb).is_none(),
        "elevation 0 paints no thumb shadow"
    );
}

fn button_trigger(app: &App, dropdown: Entity) -> Entity {
    children_of(app, dropdown)
        .into_iter()
        .find(|child| app.world().get::<TabIndex>(*child).is_some())
        .expect("trigger tab stop")
}

fn trigger_label(app: &App, dropdown: Entity) -> Entity {
    let trigger = button_trigger(app, dropdown);
    children_of(app, trigger)
        .into_iter()
        .find(|child| app.world().get::<TextLayout>(*child).is_some())
        .expect("label with alignment layout")
}

/// MAT-17: `alignment` justifies the trigger label direction-aware
/// (Flutter default `centerStart`, `dropdown.dart:1014,1309`).
#[test]
fn dropdown_button_alignment_justifies_trigger_label() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let cases = [
        (Md3DropdownButtonAlignment::Start, Justify::Left),
        (Md3DropdownButtonAlignment::Center, Justify::Center),
        (Md3DropdownButtonAlignment::End, Justify::Right),
    ];
    for (alignment, expected) in cases {
        let dropdown = {
            let mut commands = app.world_mut().commands();
            Md3DropdownButton::new()
                .items(["One"])
                .alignment(alignment)
                .spawn(&mut commands, parent, &theme)
        };
        app.update();
        let label = trigger_label(&app, dropdown);
        let layout = app.world().get::<TextLayout>(label).expect("label layout");
        assert_eq!(layout.justify, expected, "alignment {alignment:?} (LTR)");
        assert_eq!(
            app.world()
                .get::<Md3DropdownButtonState>(dropdown)
                .expect("state")
                .alignment,
            alignment
        );
    }

    // RTL mirrors Start to the physical right edge.
    let mut rtl_theme = theme_with(Md3MaterialTapTargetSize::Padded);
    rtl_theme.direction = LayoutDirection::Rtl;
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButton::new()
            .items(["One"])
            .alignment(Md3DropdownButtonAlignment::Start)
            .spawn(&mut commands, parent, &rtl_theme)
    };
    app.update();
    let layout = app
        .world()
        .get::<TextLayout>(trigger_label(&app, dropdown))
        .expect("label layout");
    assert_eq!(layout.justify, Justify::Right, "centerStart under RTL");
}

/// MAT-17: the `icon` entity slot replaces the built-in caret and
/// the `underline` entity slot replaces the bottom border
/// (`dropdown.dart:1188,1193`).
#[test]
fn dropdown_button_icon_and_underline_entity_slots() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let icon_color = Color::srgb(0.1, 0.9, 0.2);
    let icon = app
        .world_mut()
        .spawn((Node::default(), BackgroundColor(icon_color)))
        .id();
    let underline = app.world_mut().spawn(Node::default()).id();

    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButton::new()
            .items(["One", "Two"])
            .icon(icon)
            .underline(underline)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let trigger = button_trigger(&app, dropdown);
    assert_eq!(
        app.world().get::<ChildOf>(icon).expect("icon parent").0,
        trigger,
        "custom icon reparents onto the trigger"
    );
    assert!(
        children_of(&app, trigger).contains(&icon),
        "icon slot entity sits on the trigger"
    );
    let state = app
        .world()
        .get::<Md3DropdownButtonState>(dropdown)
        .expect("state");
    assert_eq!(state.icon, Some(icon));
    assert_eq!(state.underline, Some(underline));

    let node = app.world().get::<Node>(underline).expect("underline node");
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.left, Val::Px(0.0));
    assert_eq!(node.right, Val::Px(0.0));
    assert_eq!(
        node.bottom,
        Val::Px(8.0),
        "non-dense fixed-height underline anchors 8 dp above the bottom"
    );
    assert_eq!(
        app.world().get::<ChildOf>(underline).expect("parent").0,
        dropdown,
        "underline slot sits on the root's bottom edge"
    );
    let trigger_node = app.world().get::<Node>(trigger).expect("trigger node");
    assert_eq!(
        trigger_node.border.bottom,
        Val::Px(0.0),
        "border underline is suppressed while the slot is set"
    );
}

fn spawn_focus_node(app: &mut App) -> Entity {
    app.world_mut().spawn(Node::default()).id()
}

/// MAT-18: the `focus_node` entity carries the tab stop instead of
/// the inner field, and focusing it hands off to the field
/// (`dropdown_menu.dart:433,502`).
#[test]
fn dropdown_menu_focus_node_takes_over_tab_stop() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let node_entity = spawn_focus_node(&mut app);

    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([bevy_ui_material::components::selection::Md3MenuItem::new(
                "apple", "Apple",
            )])
            .focus_node(node_entity)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let state = app
        .world()
        .get::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .clone();
    assert_eq!(state.focus_node, Some(node_entity));
    assert_eq!(
        app.world().get::<TabIndex>(node_entity),
        Some(&TabIndex(0)),
        "host node is the registered tab stop"
    );
    assert!(
        app.world().get::<TabIndex>(state.field).is_none(),
        "the inner field no longer carries a second tab stop"
    );

    // Programmatic focus on the host node hands off to the field.
    if !app.world().contains_resource::<InputFocus>() {
        app.world_mut().insert_resource(InputFocus::default());
    }
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(node_entity, bevy::input_focus::FocusCause::Navigated);
    app.update();
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(state.field),
        "focus on the node redirects to the editable field"
    );

    // A disabled menu registers the marker only: no tab stop.
    let disabled_node = spawn_focus_node(&mut app);
    let disabled_dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([bevy_ui_material::components::selection::Md3MenuItem::new(
                "apple", "Apple",
            )])
            .disabled()
            .focus_node(disabled_node)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(
        app.world().get::<TabIndex>(disabled_node).is_none(),
        "disabled dropdown registers no tab stop on the node"
    );
    assert_eq!(
        app.world()
            .get::<Md3DropdownMenuState>(disabled_dropdown)
            .expect("state")
            .focus_node,
        Some(disabled_node)
    );
}

/// MAT-31-Rest: `trackHeight` and `minThumbSeparation` resolve from
/// builder/theme into the state and drive thickness + separation.
#[test]
fn slider_geometry_slots_track_height_and_separation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .track_height(10.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let state = slider_state(&app, slider);
    assert_eq!(state.track_height_dp, Some(10.0));
    assert_eq!(state.track_thickness_dp(), 10.0, "trackHeight wins");
    let first_child = children_of(&app, slider)[0];
    assert_eq!(
        app.world()
            .get::<Node>(first_child)
            .expect("track node")
            .height,
        Val::Px(10.0),
        "inactive track paints at the resolved height"
    );

    // Theme slot path (`Md3Theme.slider_theme.trackHeight`).
    let mut themed = theme_with(Md3MaterialTapTargetSize::Padded);
    themed.slider_theme = Some(Md3SliderThemeData {
        track_height_dp: Some(6.0),
        min_thumb_separation_dp: Some(48.0),
        ..Default::default()
    });
    let themed_range = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range().spawn(&mut commands, parent, &themed)
    };
    app.update();
    let state = slider_state(&app, themed_range);
    assert_eq!(state.track_height_dp, Some(6.0), "theme trackHeight");
    assert_eq!(state.track_thickness_dp(), 6.0);
    assert_eq!(state.min_thumb_separation_dp, Some(48.0));

    // Separation converts against the 192 dp nominal length:
    // 48 dp over span 1.0 -> 0.25 value units (the 2023 generation
    // default would be 8/192).
    let mut state = slider_state(&app, themed_range);
    assert_eq!(state.set_range_end(0.05), 0.25);
    // Builder parameter wins over the theme slot.
    let builder_range = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .min_thumb_separation(24.0)
            .spawn(&mut commands, parent, &themed)
    };
    app.update();
    let mut state = slider_state(&app, builder_range);
    assert_eq!(state.min_thumb_separation_dp, Some(24.0));
    assert_eq!(
        state.set_range_end(0.05),
        0.125,
        "builder separation 24 dp over 192 dp nominal length"
    );
}

/// MAT-31-Rest: the shape slots paint their corner radii on the
/// thumb, tracks, overlay halo, tick dots, and bubble.
#[test]
fn slider_shape_slots_paint_corner_radii() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .steps(Some(4))
            .value_label()
            .thumb_shape(ShapeSpec::symmetrical(0.0))
            .track_shape(ShapeSpec::symmetrical(1.0))
            .overlay_shape(ShapeSpec::symmetrical(4.0))
            .tick_mark_shape(ShapeSpec::symmetrical(0.0))
            .value_indicator_shape(ShapeSpec::symmetrical(2.0))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let radius_is = |app: &App, entity: Entity, expected: f32, part: &str| {
        let node = app.world().get::<Node>(entity).expect("part node");
        assert_eq!(
            node.border_radius.top_left,
            Val::Px(expected).into(),
            "{part} corner radius"
        );
    };
    let find_node = |app: &App, slider: Entity, width: f32, height: f32| {
        descendants(app, slider)
            .into_iter()
            .find(|entity| {
                app.world().get::<Node>(*entity).is_some_and(|node| {
                    node.width == Val::Px(width) && node.height == Val::Px(height)
                })
            })
            .unwrap_or_else(|| panic!("part sized {width}x{height}"))
    };

    // Track (first child is the inactive track).
    radius_is(&app, children_of(&app, slider)[0], 1.0, "track");
    // Thumb: 2023 Md handle is a Ø20 square.
    radius_is(&app, find_node(&app, slider, 20.0, 20.0), 0.0, "thumb");
    // Overlay halo: Ø48.
    radius_is(&app, find_node(&app, slider, 48.0, 48.0), 4.0, "overlay");
    // Tick dot: Ø2 at track height 4 (`track / 4` radius).
    radius_is(&app, find_node(&app, slider, 2.0, 2.0), 0.0, "tick");
    // Bubble: 32 dp tall.
    let bubble = descendants(&app, slider)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Node>(*entity)
                .is_some_and(|node| node.height == Val::Px(32.0))
        })
        .expect("value bubble");
    radius_is(&app, bubble, 2.0, "value indicator");

    let state = slider_state(&app, slider);
    assert_eq!(state.thumb_shape, Some(ShapeSpec::symmetrical(0.0)));
    assert_eq!(state.track_shape, Some(ShapeSpec::symmetrical(1.0)));
    assert_eq!(state.overlay_shape, Some(ShapeSpec::symmetrical(4.0)));
    assert_eq!(state.tick_mark_shape, Some(ShapeSpec::symmetrical(0.0)));
    assert_eq!(
        state.value_indicator_shape,
        Some(ShapeSpec::symmetrical(2.0))
    );
}

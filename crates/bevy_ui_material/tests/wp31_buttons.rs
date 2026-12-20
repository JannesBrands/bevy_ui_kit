//! WP-31/BTN-01/BTN-02 tests: `Md3ButtonStyle` carries
//! `iconAlignment` and the `minimumSize`/`maximumSize`/`fixedSize`
//! family (Flutter `button_style.dart`), applied under the spec
//! fields in the common/icon button spawn paths, and the per-state
//! `side` property plus per-corner `shape` spec (with the legacy
//! flat side/radius fields as fallback) in spawn and live syncs.

#![allow(clippy::expect_used, clippy::float_cmp, clippy::panic)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::{Color, MinimalPlugins, Node, Val};
use bevy::ui::{BorderColor, UiRect};

use bevy_ui_material::components::actions::{
    CommonButton, IconButton, Md3ButtonVariant, Md3CommonButton, Md3IconAlignment, Md3IconButton,
};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::button_style::{Md3ButtonSide, Md3ButtonStyle};
use bevy_ui_material::foundations::shape::ShapeSpec;
use bevy_ui_material::foundations::state_property::Md3StateProperty;
use bevy_ui_material::foundations::visual_density::Md3VisualDensity;
use bevy_ui_material::{Md3ActionPaintedSurface, Md3Plugin, Md3Theme};

fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(Md3Plugin);
    app
}

fn painted_of(app: &App, entity: Entity) -> Entity {
    app.world()
        .get::<Md3ActionPaintedSurface>(entity)
        .map_or(entity, |marker| marker.painted)
}

fn standard_theme() -> Md3Theme {
    Md3Theme::default().with_visual_density(Md3VisualDensity::STANDARD)
}

// ---------- BTN-01: style-level sizes + alignment ----------

#[test]
fn style_size_and_alignment_slots_fill_and_blend() {
    let widget = Md3ButtonStyle::empty().minimum_size_dp(120.0, 44.0);
    let theme_layer = Md3ButtonStyle::empty()
        .minimum_size_dp(90.0, 40.0)
        .maximum_size_dp(200.0, 48.0)
        .icon_alignment(Md3IconAlignment::End);
    let filled = widget.filled_from_opt(Some(&theme_layer));
    assert_eq!(
        filled.minimum_size_dp,
        Some([120.0, 44.0]),
        "widget minimum wins"
    );
    assert_eq!(
        filled.maximum_size_dp,
        Some([200.0, 48.0]),
        "theme maximum fills the gap"
    );
    assert_eq!(filled.icon_alignment, Some(Md3IconAlignment::End));

    let from = Md3ButtonStyle::empty().minimum_size_dp(100.0, 40.0);
    let to = Md3ButtonStyle::empty().minimum_size_dp(200.0, 80.0);
    assert_eq!(
        from.lerp(to, 0.5).minimum_size_dp,
        Some([150.0, 60.0]),
        "size pairs blend per axis like Flutter's Size.lerp"
    );
}

#[test]
fn style_sizes_and_alignment_apply_under_the_spec_at_spawn() {
    let mut app = test_app();
    let parent = app.world_mut().spawn_empty().id();
    let theme = standard_theme();
    let style = Md3ButtonStyle::empty()
        .minimum_size_dp(120.0, 44.0)
        .maximum_size_dp(200.0, 48.0)
        .icon_alignment(Md3IconAlignment::End);
    let themed = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Hi")
            .variant(Md3ButtonVariant::Outlined)
            .icon(Md3IconId::Star)
            .style(style)
            .spawn(&mut commands, parent, &theme)
    };
    let explicit = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Hi")
            .variant(Md3ButtonVariant::Outlined)
            .minimum_width_dp(90.0)
            .style(style)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = app
        .world()
        .get::<CommonButton>(themed)
        .expect("common button spec");
    assert_eq!(spec.minimum_width_dp, Some(120.0), "style minimum width");
    assert_eq!(spec.minimum_height_dp, Some(44.0), "style minimum height");
    assert_eq!(spec.maximum_width_dp, Some(200.0), "style maximum width");
    assert_eq!(spec.maximum_height_dp, Some(48.0), "style maximum height");
    assert_eq!(
        spec.icon_alignment,
        Md3IconAlignment::End,
        "style iconAlignment fills the default spec alignment"
    );
    let painted_node = app
        .world()
        .get::<Node>(painted_of(&app, themed))
        .expect("painted node");
    assert_eq!(painted_node.min_width, Val::Px(120.0));
    assert_eq!(painted_node.max_width, Val::Px(200.0));

    let spec = app
        .world()
        .get::<CommonButton>(explicit)
        .expect("common button spec");
    assert_eq!(
        spec.minimum_width_dp,
        Some(90.0),
        "an explicit spec minimum wins over the style"
    );
}

#[test]
fn style_fixed_size_applies_to_common_and_icon_buttons() {
    let mut app = test_app();
    let parent = app.world_mut().spawn_empty().id();
    let theme = standard_theme();
    let common = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Fixed")
            .variant(Md3ButtonVariant::Filled)
            .style(Md3ButtonStyle::empty().fixed_size_dp(150.0, 50.0))
            .spawn(&mut commands, parent, &theme)
    };
    let icon = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .style(Md3ButtonStyle::empty().fixed_size_dp(56.0, 56.0))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = app
        .world()
        .get::<CommonButton>(common)
        .expect("common button spec");
    assert_eq!(spec.fixed_size_dp, Some([150.0, 50.0]));
    let painted_node = app
        .world()
        .get::<Node>(painted_of(&app, common))
        .expect("painted node");
    assert_eq!(
        painted_node.min_width,
        Val::Px(150.0),
        "fixed width is tight"
    );
    assert_eq!(painted_node.width, Val::Px(150.0));

    let _icon_spec = app.world().get::<IconButton>(icon).expect("icon spec");
    let painted_node = app
        .world()
        .get::<Node>(painted_of(&app, icon))
        .expect("painted node");
    assert_eq!(
        painted_node.min_width,
        Val::Px(56.0),
        "icon button painted size takes the style fixedSize"
    );
    assert_eq!(painted_node.min_height, Val::Px(56.0));
}

// ---------- BTN-02: per-state side + shape spec ----------

#[test]
fn per_state_side_paints_at_spawn_and_live() {
    let mut app = test_app();
    let parent = app.world_mut().spawn_empty().id();
    let theme = standard_theme();
    let red = Color::srgb_u8(0xC0, 0x20, 0x20);
    let blue = Color::srgb_u8(0x20, 0x20, 0xC0);
    let style = Md3ButtonStyle {
        side: Some(
            Md3StateProperty::constant(Md3ButtonSide::new(3.0, red))
                .with_pressed(Md3ButtonSide::new(5.0, blue)),
        ),
        ..Md3ButtonStyle::empty()
    };
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Side")
            .variant(Md3ButtonVariant::Outlined)
            .style(style)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let painted = painted_of(&app, button);
    let border = app
        .world()
        .get::<BorderColor>(painted)
        .expect("painted border");
    assert_eq!(border.top, red, "resting side colour at spawn");
    let node = app.world().get::<Node>(painted).expect("painted node");
    assert_eq!(node.border, UiRect::all(Val::Px(3.0)), "resting side width");

    // Live repaint: pressing resolves the pressed side slot.
    {
        let mut interaction = app
            .world_mut()
            .get_mut::<Md3InteractionState>(button)
            .expect("interaction state");
        interaction.pressed = true;
    }
    app.update();
    let border = app
        .world()
        .get::<BorderColor>(painted)
        .expect("painted border");
    assert_eq!(border.top, blue, "pressed side colour live");
    let node = app.world().get::<Node>(painted).expect("painted node");
    assert_eq!(node.border, UiRect::all(Val::Px(5.0)), "pressed side width");
}

#[test]
fn legacy_flat_side_remains_the_fallback() {
    let mut app = test_app();
    let parent = app.world_mut().spawn_empty().id();
    let theme = standard_theme();
    let green = Color::srgb_u8(0x20, 0xA0, 0x20);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Legacy")
            .variant(Md3ButtonVariant::Outlined)
            .style(Md3ButtonStyle::empty().side_width_dp(2.0).side_color(green))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let painted = painted_of(&app, button);
    let border = app
        .world()
        .get::<BorderColor>(painted)
        .expect("painted border");
    assert_eq!(border.top, green, "legacy flat side colour still paints");
    let node = app.world().get::<Node>(painted).expect("painted node");
    assert_eq!(node.border, UiRect::all(Val::Px(2.0)));
}

#[test]
fn shape_spec_paints_per_corner_with_radius_fallback() {
    let mut app = test_app();
    let parent = app.world_mut().spawn_empty().id();
    let theme = standard_theme();
    let shaped = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Shaped")
            .variant(Md3ButtonVariant::Filled)
            .style(Md3ButtonStyle::empty().shape(ShapeSpec::corners([4.0, 8.0, 12.0, 16.0])))
            .spawn(&mut commands, parent, &theme)
    };
    let radiused = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Radius")
            .variant(Md3ButtonVariant::Filled)
            .style(Md3ButtonStyle::empty().corner_radius_dp(6.0))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let node = app
        .world()
        .get::<Node>(painted_of(&app, shaped))
        .expect("painted node");
    assert_eq!(node.border_radius.top_left.x, Val::Px(4.0));
    assert_eq!(node.border_radius.top_right.x, Val::Px(8.0));
    assert_eq!(node.border_radius.bottom_right.x, Val::Px(12.0));
    assert_eq!(node.border_radius.bottom_left.x, Val::Px(16.0));

    let node = app
        .world()
        .get::<Node>(painted_of(&app, radiused))
        .expect("painted node");
    assert_eq!(
        node.border_radius.top_left.x,
        Val::Px(6.0),
        "legacy uniform radius remains the fallback"
    );
    assert_eq!(node.border_radius.bottom_right.x, Val::Px(6.0));
}

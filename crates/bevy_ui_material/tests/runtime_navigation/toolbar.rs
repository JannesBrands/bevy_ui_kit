use super::common::{settle, spawn_ui, test_app_with_keyboard};

use bevy::ecs::hierarchy::ChildOf;

use bevy::input_focus::tab_navigation::TabIndex;

use bevy::prelude::Node;
use bevy::prelude::Text;
use bevy::text::TextColor;

use bevy::ui::{
    BackgroundColor, BorderRadius, FlexDirection, InteractionDisabled, PositionType, UiRect, Val,
};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::{
    Md3Toolbar, Md3ToolbarOrientation, Md3ToolbarStyle, Md3ToolbarVariant,
};

use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeTextColor};

#[test]
fn toolbar_is_layout_only_and_docks_the_fab_by_geometry() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    // Docked toolbar: full width, 80 dp, unrounded, Row, tonal Level0
    // (WP-3, N-08: docked BottomAppBar sets shadowColor transparent).
    let docked = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new().spawn(parent, theme)
    });
    app.update();
    let node = app
        .world()
        .entity(docked)
        .get::<Node>()
        .expect("docked toolbar node");
    assert_eq!(node.width, Val::Percent(100.0));
    assert_eq!(node.height, Val::Px(80.0));
    assert_eq!(node.padding, UiRect::axes(Val::Px(16.0), Val::Px(12.0)));
    assert_eq!(node.flex_direction, FlexDirection::Row);
    assert_eq!(node.border_radius, BorderRadius::all(Val::Px(0.0)));
    assert_eq!(
        app.world()
            .entity(docked)
            .get::<ThemeElevation>()
            .expect("docked elevation")
            .level,
        ElevationLevel::Level0
    );
    assert_eq!(
        app.world()
            .entity(docked)
            .get::<BackgroundColor>()
            .expect("docked background")
            .0,
        scheme.surface_container
    );
    assert_eq!(
        app.world()
            .entity(docked)
            .get::<ThemeBackgroundColor>()
            .expect("docked token")
            .0,
        SemanticToken::SurfaceContainer
    );

    // Floating horizontal: 56 dp tall, 16 dp radius
    // (`TOOLBAR_FLOATING_VERTICAL_WIDTH_DP`, `TOOLBAR_FLOATING_RADIUS_DP`).
    let floating = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new()
            .variant(Md3ToolbarVariant::Floating)
            .style(Md3ToolbarStyle::Vibrant)
            .spawn(parent, theme)
    });
    app.update();
    let node = app
        .world()
        .entity(floating)
        .get::<Node>()
        .expect("floating toolbar node");
    assert_eq!(node.width, Val::Auto);
    assert_eq!(node.height, Val::Px(56.0));
    // Floating strips pad by 8 dp on every side, unlike the docked 16/12 dp
    // (`TOOLBAR_FLOATING_PADDING_DP`).
    assert_eq!(node.padding, UiRect::axes(Val::Px(8.0), Val::Px(8.0)));
    assert_eq!(node.border_radius, BorderRadius::all(Val::Px(16.0)));
    assert_eq!(
        app.world()
            .entity(floating)
            .get::<BackgroundColor>()
            .expect("vibrant background")
            .0,
        scheme.primary_container
    );

    // Floating vertical: 56 dp wide, Column (`bars.rs:712-715`).
    let vertical = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new()
            .variant(Md3ToolbarVariant::Floating)
            .orientation(Md3ToolbarOrientation::Vertical)
            .spawn(parent, theme)
    });
    app.update();
    let node = app
        .world()
        .entity(vertical)
        .get::<Node>()
        .expect("vertical toolbar node");
    assert_eq!(node.width, Val::Px(56.0));
    assert_eq!(node.height, Val::Auto);
    assert_eq!(node.flex_direction, FlexDirection::Column);
    assert_eq!(node.padding, UiRect::axes(Val::Px(8.0), Val::Px(8.0)));

    // A toolbar has no interaction contract: no button, no tab index, no
    // observers. The only behaviour is layout; this test is the complete
    // runtime cover for the component.
    assert!(
        app.world()
            .entity(docked)
            .get::<bevy::ui_widgets::Button>()
            .is_none()
    );
    assert!(app.world().entity(docked).get::<TabIndex>().is_none());
    assert!(
        app.world()
            .entity(docked)
            .get::<InteractionDisabled>()
            .is_none()
    );

    // Docked horizontal FAB: the slot is absolute at right 16 px and bottom
    // 80 - 56/2 = 52 px (`bars.rs:749-776`).
    let docked_fab = app.world_mut().spawn_empty().id();
    let bar_with_fab = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new().fab(docked_fab).spawn(parent, theme)
    });
    app.update();
    let slot = app
        .world()
        .entity(docked_fab)
        .get::<ChildOf>()
        .expect("docked fab parent")
        .parent();
    assert_ne!(slot, bar_with_fab);
    let slot_node = app
        .world()
        .entity(slot)
        .get::<Node>()
        .expect("fab slot node");
    assert_eq!(slot_node.position_type, PositionType::Absolute);
    assert_eq!(slot_node.right, Val::Px(16.0));
    assert_eq!(slot_node.bottom, Val::Px(52.0));

    // A floating toolbar keeps the FAB as a regular item (`bars.rs:749-755`).
    let floating_fab = app.world_mut().spawn_empty().id();
    let floating_with_fab = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new()
            .variant(Md3ToolbarVariant::Floating)
            .fab(floating_fab)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        app.world()
            .entity(floating_fab)
            .get::<ChildOf>()
            .expect("floating fab parent")
            .parent(),
        floating_with_fab
    );
}

#[test]
fn toolbar_applies_its_style_foreground_to_item_icons_and_text() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let item = app
        .world_mut()
        .spawn((
            Text::new("Icon"),
            TextColor(scheme.on_surface_variant),
            ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
        ))
        .id();
    let toolbar = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new()
            .variant(Md3ToolbarVariant::Floating)
            .style(Md3ToolbarStyle::Vibrant)
            .item(item)
            .spawn(parent, theme)
    });
    settle(&mut app);
    settle(&mut app);

    assert_eq!(
        app.world()
            .entity(toolbar)
            .get::<ThemeBackgroundColor>()
            .expect("vibrant toolbar token")
            .0,
        SemanticToken::PrimaryContainer
    );
    assert_eq!(
        app.world()
            .entity(item)
            .get::<ThemeTextColor>()
            .expect("foreground token")
            .0,
        SemanticToken::OnPrimaryContainer
    );
    assert_eq!(
        app.world()
            .entity(item)
            .get::<TextColor>()
            .expect("resolved text colour")
            .0,
        scheme.on_primary_container
    );
}

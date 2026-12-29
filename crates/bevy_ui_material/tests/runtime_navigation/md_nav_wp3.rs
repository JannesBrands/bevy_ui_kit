//! md-nav WP-3 acceptance tests: tonal elevation defaults, RTL row
//! mirroring, RTL back glyph, pill-scoped state layer, real FAB size,
//! and the `SideSheet` radius parameter. Flutter references inline.

use super::common::shared::node;
use super::common::{current_theme, spawn_ui, test_app, test_app_with_keyboard};
use super::{destinations, indicator_of, items_of, subtree};

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, BorderRadius, FlexDirection, Val};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::actions::Md3ButtonIcon;
use bevy_ui_material::components::containment::Md3SideSheet;
use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3BackButton, Md3NavigationBar, Md3NavigationDrawer, Md3NavigationRail, Md3Toolbar,
    Md3ToolbarVariant,
};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::foundations::state_layer::{srgb_blended_color, srgb_matched_color_to};
use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};

fn elevation(app: &bevy::app::App, entity: Entity) -> ElevationLevel {
    app.world()
        .entity(entity)
        .get::<ThemeElevation>()
        .expect("elevation")
        .level
}

fn set_rtl(app: &mut bevy::app::App) {
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
}

#[test]
fn wp3_docked_toolbar_and_drawer_are_tonal_by_default() {
    let mut app = test_app();
    // WP-3 (N-08): docked BottomAppBar shadow transparent
    // (`bottom_app_bar.dart:330-333`); drawer likewise tonal
    // (`drawer.dart:789-795`).
    let docked = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new().spawn(parent, theme)
    });
    app.update();
    assert_eq!(elevation(&app, docked), ElevationLevel::Level0);

    let floating = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new()
            .variant(Md3ToolbarVariant::Floating)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(elevation(&app, floating), ElevationLevel::Level2);

    // Explicit opt-in restores a shadow.
    let explicit = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new()
            .elevation(ElevationLevel::Level1)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(elevation(&app, explicit), ElevationLevel::Level1);

    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    assert_eq!(elevation(&app, drawer), ElevationLevel::Level0);
}

#[test]
fn wp3_rtl_mirrors_appbar_navbar_and_expanded_rail_rows() {
    let mut app = test_app();
    set_rtl(&mut app);
    // WP-3 (N-09): `NavigationToolbar` mirrors slots in RTL
    // (`navigation_toolbar.dart:111-127`).
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    assert_eq!(node(&app, bar).flex_direction, FlexDirection::RowReverse);

    let app_bar = spawn_ui(&mut app, |parent, theme| {
        Md3AppBar::new("Title").spawn(parent, theme)
    });
    app.update();
    // WP-5: the root is a column; the toolbar row mirrors in RTL.
    let row = super::children_of(&app, app_bar)[0];
    assert_eq!(node(&app, row).flex_direction, FlexDirection::RowReverse);

    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .expanded(true)
            .spawn(parent, theme)
    });
    app.update();
    for (item, _) in items_of(&app, rail) {
        let item_node = node(&app, item);
        assert_eq!(item_node.flex_direction, FlexDirection::RowReverse);
        // Symmetric 12 dp padding is its own mirror image.
        assert_eq!(item_node.padding.left, item_node.padding.right);
    }

    // LTR control: rows stay forward.
    let mut app = test_app();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    assert_eq!(node(&app, bar).flex_direction, FlexDirection::Row);
}

#[test]
fn wp3_back_button_substitutes_forward_glyph_in_rtl() {
    // WP-3 (N-10): `arrow_back` has `matchTextDirection: true`
    // (`icons.dart:2290-2294`), so RTL paints `arrow_forward`.
    let mut app = test_app_with_keyboard();
    let theme = current_theme(&app);
    let parent = app.world_mut().spawn(Node::default()).id();
    let back = {
        let mut commands = app.world_mut().commands();
        Md3BackButton::new().spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    assert!(
        subtree(&app, back).iter().any(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3ButtonIcon>()
                .is_some_and(|icon| icon.icon == Md3IconId::ArrowBack)
        }),
        "LTR paints arrow_back"
    );

    set_rtl(&mut app);
    let theme = current_theme(&app);
    let back_rtl = {
        let mut commands = app.world_mut().commands();
        Md3BackButton::new().spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    assert!(
        subtree(&app, back_rtl).iter().any(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3ButtonIcon>()
                .is_some_and(|icon| icon.icon == Md3IconId::ArrowForward)
        }),
        "RTL substitutes arrow_forward"
    );
}

#[test]
fn wp3_docked_fab_slot_uses_real_fab_height_and_margin() {
    // WP-3 (N-36): a 72 dp FAB centres on the bar top edge:
    // bottom = 80 - 72/2 = 44, not the fixed 56 dp FAB's 52.
    let mut app = test_app();
    let fab = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(72.0),
            height: Val::Px(72.0),
            ..Default::default()
        })
        .id();
    let toolbar = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new().fab(fab).spawn(parent, theme)
    });
    app.update();
    let slot = app
        .world()
        .entity(fab)
        .get::<bevy::ecs::hierarchy::ChildOf>()
        .expect("fab slot parent")
        .parent();
    assert_ne!(slot, toolbar);
    let slot_node = node(&app, slot);
    assert_eq!(slot_node.bottom, Val::Px(44.0));
    assert_eq!(slot_node.right, Val::Px(16.0));

    // Margin is a builder parameter.
    let mut app = test_app();
    let fab = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(72.0),
            height: Val::Px(72.0),
            ..Default::default()
        })
        .id();
    let _toolbar = spawn_ui(&mut app, |parent, theme| {
        Md3Toolbar::new()
            .fab(fab)
            .fab_margin_dp(8.0)
            .spawn(parent, theme)
    });
    app.update();
    let slot = app
        .world()
        .entity(fab)
        .get::<bevy::ecs::hierarchy::ChildOf>()
        .expect("fab slot parent")
        .parent();
    assert_eq!(node(&app, slot).right, Val::Px(8.0));
}

#[test]
fn wp3_state_layer_paints_the_pill_not_the_bar_item() {
    // WP-3 (N-21): Flutter restricts the bar highlight to the indicator
    // rect (`navigation_bar.dart:638-645`).
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    let items = items_of(&app, bar);
    let item = items[0].0;
    let pill = indicator_of(&app, item).expect("selected pill");

    app.world_mut()
        .entity_mut(item)
        .insert(Md3InteractionState {
            hovered: true,
            ..Default::default()
        });
    app.update();
    app.update();

    let item_bg = app
        .world()
        .entity(item)
        .get::<BackgroundColor>()
        .expect("item background")
        .0;
    assert_eq!(item_bg, Color::NONE, "item surface itself stays unpainted");
    let pill_bg = app
        .world()
        .entity(pill)
        .get::<BackgroundColor>()
        .expect("pill background")
        .0;
    assert_eq!(
        pill_bg, scheme.secondary_container,
        "the pill fill itself stays at the indicator colour"
    );
    // Flutter's bar hover is `ThemeData.hoverColor` (black at 4 %,
    // `theme_data.dart:562`) painted over the pill: the overlay node
    // carries that colour re-solved to the sRGB blend result.
    let backdrop = scheme.secondary_container;
    let expected = srgb_matched_color_to(
        Color::BLACK,
        backdrop,
        srgb_blended_color(Color::BLACK, backdrop, 0.04),
        0.04,
    );
    let overlay_bg = subtree(&app, pill)
        .into_iter()
        .filter(|entity| *entity != pill)
        .find_map(|entity| app.world().get::<BackgroundColor>(entity).map(|bg| bg.0))
        .expect("pill overlay node");
    assert_eq!(
        overlay_bg, expected,
        "hover overlay lands on Flutter's sRGB blend over the pill"
    );
}

#[test]
fn wp3_side_sheet_corner_radius_is_parametrised() {
    // WP-3 (N-40): the side sheet is a Bevy extension; radius defaults
    // to the drawer-borrowed 16 dp but is now a builder parameter.
    let mut app = test_app();
    let sheet = spawn_ui(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .corner_radius_dp(24.0)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        node(&app, sheet).border_radius,
        BorderRadius::px(0.0, 24.0, 24.0, 0.0)
    );
    let _ = SemanticToken::Surface;
}

//! md-surfaces WP-27-2 acceptance tests (F27, F28, F29, F30, F35).
//!
//! * F27: `ExpansionTile` separate expanded/collapsed shape radii
//!   (lerped over the expansion tween), `splashColor` on the header
//!   ripple, and direct background setters that win over theme data.
//! * F28: `CarouselView` padding / concrete background / elevation /
//!   full item shape / overlay colour / `enableSplash` gate, plus
//!   the `Md3CarouselItemTapped` event fired from item `Activate`.
//! * F29: `PopupMenu` panel widths snap up to the 56 dp step grid
//!   (112/168/224/280 dp).
//! * F30: continuous `elevation_dp` doubles in the card/dialog/menu
//!   theme data (including the menu-anchor style projection and the
//!   card runtime repaint).
//! * F35: submenu `hoverOpenDelay` — a per-row timer opened only
//!   after the delay, cancelled on pointer-out.

use super::click_pointer;
use super::common::{
    children_of, collect, current_theme, hit_data, pointer, root, spawn_ui_frame, test_app,
    test_app_containment, tick,
};

use std::time::Duration;

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::math::{Vec2, Vec4};
use bevy::picking::events::{PointerOut, PointerOver};
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, BorderRadius, ComputedNode, Overflow, UiGlobalTransform, Val};

use bevy_ui_material::MenuItem as UiMenuItem;
use bevy_ui_material::components::containment::{
    CAROUSEL_ITEM_PADDING_DP, Md3Card, Md3Carousel, Md3CarouselItemClipBehavior,
    Md3CarouselItemTapped, Md3CarouselLayout, Md3CarouselState, Md3Dialog, Md3ExpansionTile,
    Md3ExpansionTileConfig, Md3ExpansionTileParts, Md3ExpansionTileState, Md3ExpansionTileStyle,
};
use bevy_ui_material::components::selection::{
    Md3Menu, Md3MenuItem, Md3MenuKind, Md3MenuState, Md3SubmenuPanel,
};
use bevy_ui_material::core::layout::Md3EdgeInsets;
use bevy_ui_material::foundations::component_themes::{
    Md3CardThemeData, Md3DialogThemeData, Md3MenuThemeData,
};
use bevy_ui_material::foundations::component_themes_more::{
    Md3CarouselThemeData, Md3ExpansionTileThemeData,
};
use bevy_ui_material::foundations::component_themes_rest::{
    Md3MenuAnchorThemeData, Md3MenuStyleData,
};
use bevy_ui_material::foundations::elevation::ElevationLevel;
use bevy_ui_material::foundations::shape::ShapeSpec;
use bevy_ui_material::{
    Md3RippleState, Md3StateLayerFade, Md3Theme, SemanticToken, ThemeBackgroundColor,
    ThemeElevation,
};

fn node_of(app: &bevy::app::App, entity: Entity) -> Node {
    app.world()
        .get::<Node>(entity)
        .expect("entity node")
        .clone()
}

/// Finds the submenu panel entity of `menu`, if any.
fn submenu_panel(app: &mut bevy::app::App, menu: Entity) -> Option<Entity> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<(Entity, &Md3SubmenuPanel), With<Md3SubmenuPanel>>();
    query
        .iter(world)
        .find(|(_, panel)| panel.parent_menu == menu)
        .map(|(entity, _)| entity)
}

/// Spawns an opened menu with one submenu entry; returns (menu, row).
fn spawn_submenu_menu(
    app: &mut bevy::app::App,
    configure: impl FnOnce(Md3Menu) -> Md3Menu,
) -> (Entity, Entity) {
    let parent = root(app);
    let theme = current_theme(app);
    let menu = {
        let mut commands = app.world_mut().commands();
        configure(
            Md3Menu::new()
                .item(
                    Md3MenuItem::new("share", "Share")
                        .submenu_items([Md3MenuItem::new("link", "Copy link")]),
                )
                .item(Md3MenuItem::new("open", "Open"))
                .opened(),
        )
        .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let row = children_of(app, menu)
        .into_iter()
        .find(|child| app.world().get::<UiMenuItem>(*child).is_some())
        .expect("first row");
    (menu, row)
}

/// Seeds a fake laid-out rect (center + size) on `entity`.
fn seed_rect(app: &mut bevy::app::App, entity: Entity, center: Vec2, size: Vec2) {
    app.world_mut().entity_mut(entity).insert((
        ComputedNode {
            size,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_translation(center),
    ));
}

// ---------------------------------------------------------------------------
// F27: ExpansionTile shapes / splash / direct background setters
// ---------------------------------------------------------------------------

#[test]
fn expansion_tile_separate_shapes_lerp_and_splash_and_direct_backgrounds() {
    // Flutter `ExpansionTile.shape` vs `collapsedShape`
    // (`expansion_tile.dart:373,384`): separate border shapes tweened
    // over the expansion animation; `splashColor` reaches the header
    // ListTile InkWell (`expansion_tile.dart:433,653`).
    let mut app = test_app_containment(Duration::from_millis(50));
    let splash = Color::srgb(1.0, 0.25, 0.5);
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .child("First row")
            .theme_data(Md3ExpansionTileThemeData {
                background_color: Some(SemanticToken::Surface),
                collapsed_background_color: Some(SemanticToken::SurfaceContainer),
                ..Md3ExpansionTileThemeData::default()
            })
            .shape_dp(20.0)
            .collapsed_shape_dp(4.0)
            .splash_color(splash)
            .background_color(SemanticToken::Error)
            .collapsed_background_color(SemanticToken::Primary)
            .spawn(parent, theme)
    });

    // Direct background setters win over the theme-data slots.
    let style = app
        .world()
        .get::<Md3ExpansionTileStyle>(tile)
        .expect("tile style");
    assert_eq!(style.background, Some(SemanticToken::Error));
    assert_eq!(style.collapsed_background, Some(SemanticToken::Primary));

    let config = app
        .world()
        .get::<Md3ExpansionTileConfig>(tile)
        .expect("tile config");
    assert_eq!(config.shape_radii, [20.0; 4]);
    assert_eq!(config.collapsed_shape_radii, [4.0; 4]);
    assert_eq!(config.splash_color, Some(splash));

    // Collapsed at spawn: the collapsed shape paints.
    assert_eq!(
        node_of(&app, tile).border_radius,
        BorderRadius::px(4.0, 4.0, 4.0, 4.0),
        "collapsedShape radius at spawn"
    );
    // The splash colour binds onto the header's pressed tint.
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("tile parts");
    let fade = app
        .world()
        .get::<Md3StateLayerFade>(parts.header)
        .expect("header fade");
    assert_eq!(fade.pressed_tint, Some(splash), "splashColor pressed tint");

    // Expand and let the 200 ms tween settle (50 ms steps).
    app.world_mut()
        .get_mut::<Md3ExpansionTileState>(tile)
        .expect("tile state")
        .set_expanded(true);
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(
        node_of(&app, tile).border_radius,
        BorderRadius::px(20.0, 20.0, 20.0, 20.0),
        "expanded shape radius after the tween"
    );

    // Per-corner ShapeSpec forms resolve onto the root directly.
    let cornered = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Cornered")
            .initially_expanded(true)
            .shape(ShapeSpec::corners([8.0, 12.0, 16.0, 20.0]))
            .collapsed_shape(ShapeSpec::symmetrical(2.0))
            .spawn(parent, theme)
    });
    assert_eq!(
        node_of(&app, cornered).border_radius,
        BorderRadius::px(8.0, 12.0, 16.0, 20.0),
        "per-corner expanded shape at spawn"
    );
    let cornered_config = app
        .world()
        .get::<Md3ExpansionTileConfig>(cornered)
        .expect("cornered config");
    assert_eq!(cornered_config.collapsed_shape_radii, [2.0; 4]);

    // Theme-data shapes/splash fill when the widget sets nothing.
    let themed_splash = Color::srgb(0.1, 0.2, 0.9);
    let themed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Themed")
            .theme_data(Md3ExpansionTileThemeData {
                shape: Some(ShapeSpec::symmetrical(6.0)),
                collapsed_shape: Some(ShapeSpec::symmetrical(3.0)),
                splash_color: Some(themed_splash),
                ..Md3ExpansionTileThemeData::default()
            })
            .spawn(parent, theme)
    });
    let themed_config = app
        .world()
        .get::<Md3ExpansionTileConfig>(themed)
        .expect("themed config");
    assert_eq!(themed_config.shape_radii, [6.0; 4]);
    assert_eq!(themed_config.collapsed_shape_radii, [3.0; 4]);
    assert_eq!(themed_config.splash_color, Some(themed_splash));
    assert_eq!(
        node_of(&app, themed).border_radius,
        BorderRadius::px(3.0, 3.0, 3.0, 3.0),
    );
}

#[test]
fn expansion_tile_legacy_corner_radius_applies_to_both_states() {
    // The unified `corner_radius_dp` field keeps its historical
    // meaning: the same radius in both shapes.
    let mut app = test_app_containment(Duration::from_millis(50));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Legacy")
            .child("row")
            .corner_radius_dp(24.0)
            .spawn(parent, theme)
    });
    assert_eq!(
        node_of(&app, tile).border_radius,
        BorderRadius::px(24.0, 24.0, 24.0, 24.0),
    );
    app.world_mut()
        .get_mut::<Md3ExpansionTileState>(tile)
        .expect("tile state")
        .set_expanded(true);
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(
        node_of(&app, tile).border_radius,
        BorderRadius::px(24.0, 24.0, 24.0, 24.0),
        "legacy radius is state-independent"
    );
}

// ---------------------------------------------------------------------------
// F28: Carousel item surface overrides + onTap + splash gate
// ---------------------------------------------------------------------------

#[test]
fn carousel_item_overrides_pad_shape_elevate_overlay_and_concrete_fill() {
    // Flutter `CarouselView` item slots (`carousel.dart:329-364`,
    // `608-620,637-651`): padding, backgroundColor, elevation,
    // shape, overlayColor.
    let mut app = test_app();
    let fill = Color::srgb(0.2, 0.9, 0.3);
    let overlay = Color::srgb(0.1, 0.3, 0.9);
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(3)
            .padding_dp(6.0)
            .shape(ShapeSpec::corners([4.0, 8.0, 12.0, 16.0]))
            .elevation_dp(4.0)
            .overlay_color(overlay)
            .background_color(fill)
            .spawn(parent, theme)
    });
    // WP-28-1/F38: the direct child is the extent-sized slot
    // wrapper; the painted surface (margin, radius, fill, ripple)
    // is its only child.
    let slot = children_of(&app, carousel)[0];
    let item = children_of(&app, slot)[0];
    assert_eq!(
        node_of(&app, slot).margin,
        bevy::ui::UiRect::all(Val::Px(0.0)),
        "slot footprint carries no margin (pitch stays extent + gap)"
    );
    let node = node_of(&app, item);
    assert_eq!(
        node.margin,
        bevy::ui::UiRect::all(Val::Px(6.0)),
        "item padding insets the surface inside its slot"
    );
    assert_eq!(node.border_radius, BorderRadius::px(4.0, 8.0, 12.0, 16.0));
    assert_eq!(node.overflow, Overflow::clip(), "default antiAlias clip");

    let binding = app
        .world()
        .get::<ThemeElevation>(item)
        .expect("item elevation");
    assert_eq!(binding.dp(), 4.0, "continuous item elevation");
    assert!(binding.is_continuous());

    assert_eq!(
        app.world()
            .get::<BackgroundColor>(item)
            .expect("item background")
            .0,
        fill,
        "concrete backgroundColor paints as a snapshot"
    );
    assert!(
        app.world().get::<ThemeBackgroundColor>(item).is_none(),
        "concrete fill carries no token binding"
    );
    let ripple = app
        .world()
        .get::<Md3RippleState>(item)
        .expect("item ripple");
    assert_eq!(ripple.corner_radii_px, Vec4::new(4.0, 8.0, 12.0, 16.0));
    assert_eq!(
        ripple.base_alpha, 0.0,
        "no opaque token base under concrete"
    );
    let fade = app
        .world()
        .get::<Md3StateLayerFade>(item)
        .expect("item fade");
    // WP-28-1/F28-rest: the uniform overlay binds per state.
    assert_eq!(
        fade.pressed_tint,
        Some(overlay),
        "overlayColor pressed tint"
    );
    assert_eq!(fade.hover_tint, Some(overlay), "overlayColor hovered tint");
    assert_eq!(fade.focus_tint, Some(overlay), "overlayColor focused tint");
    assert_eq!(fade.tint, None, "no single fallback tint");
}

#[test]
fn carousel_defaults_are_flutter_4dp_padding_flat_and_28dp_shape() {
    // Flutter defaults (`carousel.dart:136-148,329-364`): padding
    // `EdgeInsets.all(4.0)`, elevation `0.0`, shape radius `28.0`,
    // clip `antiAlias`, splash enabled, token fill.
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(2)
            .spawn(parent, theme)
    });
    let slot = children_of(&app, carousel)[0];
    let item = children_of(&app, slot)[0];
    assert_eq!(
        node_of(&app, slot).margin,
        bevy::ui::UiRect::all(Val::Px(0.0)),
        "WP-28-1/F38: slot footprint is the bare extent"
    );
    let node = node_of(&app, item);
    assert_eq!(
        node.margin,
        bevy::ui::UiRect::all(Val::Px(CAROUSEL_ITEM_PADDING_DP))
    );
    assert_eq!(node.border_radius, BorderRadius::px(28.0, 28.0, 28.0, 28.0));
    assert_eq!(node.overflow, Overflow::clip());
    let binding = app
        .world()
        .get::<ThemeElevation>(item)
        .expect("default flat elevation binding");
    assert_eq!(binding.dp(), 0.0);
    let token_binding = app
        .world()
        .get::<ThemeBackgroundColor>(item)
        .expect("token fill keeps its runtime binding by default");
    assert_eq!(
        token_binding.0,
        SemanticToken::Surface,
        "WP-28-1/F28-rest: Flutter default item fill is `surface` (carousel.dart:610-612)"
    );
    let ripple = app
        .world()
        .get::<Md3RippleState>(item)
        .expect("splash on by default");
    assert_eq!(ripple.base_alpha, 1.0);
    assert!(app.world().get::<Md3StateLayerFade>(item).is_some());
}

#[test]
fn carousel_theme_data_fills_item_slots_and_builder_wins() {
    // `CarouselViewThemeData` slots (`carousel_theme.dart:37-79`)
    // resolve under the widget parameters.
    let mut app = test_app();
    let overlay = Color::srgb(0.9, 0.1, 0.1);
    let fill = Color::srgb(0.1, 0.1, 0.9);
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(2)
            .elevation_dp(7.0)
            .theme_data(Md3CarouselThemeData {
                background_color_value: Some(fill),
                elevation_dp: Some(2.0),
                shape: Some(ShapeSpec::symmetrical(10.0)),
                padding: Some(Md3EdgeInsets::all(2.0)),
                overlay_color: Some(overlay),
                item_clip_behavior: Some(Md3CarouselItemClipBehavior::Visible),
                ..Md3CarouselThemeData::default()
            })
            .spawn(parent, theme)
    });
    let slot = children_of(&app, carousel)[0];
    let item = children_of(&app, slot)[0];
    let node = node_of(&app, item);
    assert_eq!(
        node.margin,
        bevy::ui::UiRect::all(Val::Px(2.0)),
        "theme padding"
    );
    assert_eq!(node.border_radius, BorderRadius::px(10.0, 10.0, 10.0, 10.0));
    assert_eq!(node.overflow, Overflow::visible(), "theme clip none");
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(item)
            .expect("item elevation")
            .dp(),
        7.0,
        "builder elevation wins over theme elevation_dp"
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(item)
            .expect("item background")
            .0,
        fill,
        "theme concrete background"
    );
    let fade = app
        .world()
        .get::<Md3StateLayerFade>(item)
        .expect("item fade");
    assert_eq!(
        fade.pressed_tint,
        Some(overlay),
        "theme overlay pressed tint"
    );
    assert_eq!(fade.hover_tint, Some(overlay), "theme overlay hovered tint");
    assert_eq!(fade.focus_tint, Some(overlay), "theme overlay focused tint");
}

#[test]
fn carousel_item_tapped_fires_from_activate_and_splash_gate_applies() {
    // Flutter `onTap(index)` (`carousel.dart:428-438,637-651`): the
    // ECS form is `Md3CarouselItemTapped`, fired by the item's
    // `Activate` observer on every tap; `enableSplash: false`
    // spawns gesture-only items that still report it.
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(3)
            .spawn(parent, theme)
    });
    let tapped = collect::<Md3CarouselItemTapped>(&mut app, carousel);
    // WP-28-1/F38: taps land on the surface button inside the slot.
    let items: Vec<Entity> = children_of(&app, carousel)
        .iter()
        .map(|slot| children_of(&app, *slot)[0])
        .collect();
    click_pointer(&mut app, items[2]);
    app.update();
    {
        let log = tapped.lock().expect("tapped log");
        assert_eq!(
            *log,
            vec![Md3CarouselItemTapped {
                entity: carousel,
                index: 2,
            }],
            "tap reports the tapped index once"
        );
    }
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(state.active_index, 2, "tap still pages the item");

    // Splash gate: no ripple/state-layer components, taps still fire.
    let quiet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(2)
            .enable_splash(false)
            .spawn(parent, theme)
    });
    let quiet_items: Vec<Entity> = children_of(&app, quiet)
        .iter()
        .map(|slot| children_of(&app, *slot)[0])
        .collect();
    for item in &quiet_items {
        assert!(
            app.world().get::<Md3RippleState>(*item).is_none(),
            "enableSplash:false spawns no ripple"
        );
        assert!(
            app.world().get::<Md3StateLayerFade>(*item).is_none(),
            "enableSplash:false spawns no state-layer fade"
        );
    }
    let quiet_tapped = collect::<Md3CarouselItemTapped>(&mut app, quiet);
    click_pointer(&mut app, quiet_items[1]);
    app.update();
    assert_eq!(
        quiet_tapped.lock().expect("quiet tapped log").len(),
        1,
        "gesture-only items still report taps"
    );
}

// ---------------------------------------------------------------------------
// F29: PopupMenu 56 dp width stepping
// ---------------------------------------------------------------------------

#[test]
fn popup_menu_panel_width_snaps_to_56dp_steps_runtime() {
    // Flutter `IntrinsicWidth(stepWidth: 56)` inside the 112–280 dp
    // clamp (`popup_menu.dart:45-47,759-763`): a laid-out 130 dp
    // panel measures 168 dp, 240 dp measures 280 dp.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let popup = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .kind(Md3MenuKind::PopupMenu)
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
            ])
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    let anchor_menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .items([Md3MenuItem::new("a", "Alpha")])
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();

    for (measured, expected_min) in [(130.0, 168.0), (240.0, 280.0), (300.0, 280.0)] {
        seed_rect(
            &mut app,
            popup,
            Vec2::new(200.0, 200.0),
            Vec2::new(measured, 96.0),
        );
        seed_rect(
            &mut app,
            anchor_menu,
            Vec2::new(200.0, 200.0),
            Vec2::new(measured, 96.0),
        );
        app.update();
        assert_eq!(
            node_of(&app, popup).min_width,
            Val::Px(expected_min),
            "popup {measured} dp measures {expected_min} dp"
        );
        assert_eq!(
            node_of(&app, anchor_menu).min_width,
            Val::Auto,
            "menu-anchor panels never step"
        );
    }
}

// ---------------------------------------------------------------------------
// F30: theme-side continuous elevation_dp
// ---------------------------------------------------------------------------

#[test]
fn card_theme_elevation_dp_binds_exactly_and_repaints_at_runtime() {
    // `CardThemeData.elevation` is a free double in Flutter
    // (`card.dart:185`); the theme `*_dp` slot binds it exactly and
    // wins over the level alias (WP-27-2/F30 + WP-26-11 repaint).
    let mut app = test_app();

    // Level-only theme keeps the discrete rung (no regression).
    let level_only = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .theme_data(Md3CardThemeData {
                elevation: Some(ElevationLevel::Level4),
                ..Md3CardThemeData::default()
            })
            .spawn(parent, theme)
    });
    let binding = app
        .world()
        .get::<ThemeElevation>(level_only)
        .expect("level card elevation");
    assert_eq!(binding.dp(), 8.0);
    assert!(!binding.is_continuous());

    // Continuous theme double wins over the level alias.
    let continuous = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .theme_data(Md3CardThemeData {
                elevation: Some(ElevationLevel::Level5),
                elevation_dp: Some(2.0),
                ..Md3CardThemeData::default()
            })
            .spawn(parent, theme)
    });
    let binding = app
        .world()
        .get::<ThemeElevation>(continuous)
        .expect("continuous card elevation");
    assert_eq!(
        binding.dp(),
        2.0,
        "theme elevation_dp beats the level alias"
    );
    assert!(binding.is_continuous());

    // Md3Theme-field double repaints at runtime (WP-26-11 channel).
    app.world_mut().resource_mut::<Md3Theme>().card_theme = Some(Md3CardThemeData {
        elevation_dp: Some(2.0),
        ..Md3CardThemeData::default()
    });
    let themed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new().spawn(parent, theme)
    });
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(themed)
            .expect("themed card elevation")
            .dp(),
        2.0,
    );
    app.world_mut().resource_mut::<Md3Theme>().card_theme = Some(Md3CardThemeData {
        elevation_dp: Some(10.0),
        ..Md3CardThemeData::default()
    });
    app.update();
    let binding = app
        .world()
        .get::<ThemeElevation>(themed)
        .expect("repainted card elevation");
    assert_eq!(
        binding.dp(),
        10.0,
        "runtime theme edit repaints the exact dp"
    );
    assert!(binding.is_continuous());
}

#[test]
fn dialog_and_menu_theme_elevation_dp_bind_continuously() {
    let mut app = test_app();

    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Plain")
            .theme_data(Md3DialogThemeData {
                elevation: Some(ElevationLevel::Level5),
                elevation_dp: Some(4.0),
                ..Md3DialogThemeData::default()
            })
            .spawn(parent, theme)
    });
    let binding = app
        .world()
        .get::<ThemeElevation>(dialog)
        .expect("dialog elevation");
    assert_eq!(
        binding.dp(),
        4.0,
        "dialog theme elevation_dp wins over level"
    );
    assert!(binding.is_continuous());

    let parent = root(&mut app);
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .theme_data(Md3MenuThemeData {
                elevation: Some(ElevationLevel::Level5),
                elevation_dp: Some(4.0),
                ..Md3MenuThemeData::default()
            })
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let binding = app
        .world()
        .get::<ThemeElevation>(menu)
        .expect("menu elevation");
    assert_eq!(
        binding.dp(),
        4.0,
        "popup theme elevation_dp wins over level"
    );
    assert!(binding.is_continuous());

    // The menu-anchor style projection carries the double through
    // untouched instead of quantising onto the nearest rung.
    let style = Md3MenuStyleData {
        elevation_dp: Some(6.0),
        ..Md3MenuStyleData::default()
    };
    let projected = style.popup_theme_data();
    assert_eq!(projected.elevation_dp, Some(6.0));

    let anchored = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .menu_anchor_theme_data(Md3MenuAnchorThemeData {
                style: Some(style),
                ..Md3MenuAnchorThemeData::default()
            })
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let binding = app
        .world()
        .get::<ThemeElevation>(anchored)
        .expect("anchored menu elevation");
    assert_eq!(binding.dp(), 6.0, "anchor-style elevation_dp binds exactly");
    assert!(binding.is_continuous());
}

// ---------------------------------------------------------------------------
// F35: submenu hover-open delay timer
// ---------------------------------------------------------------------------

#[test]
fn submenu_hover_opens_only_after_the_delay_elapses() {
    // Flutter `SubmenuButton.hoverOpenDelay` (`menu_anchor.dart:1771,
    // 2336-2350`): hover arms a timer; the panel opens on expiry.
    let mut app = test_app();
    let (menu, row) = spawn_submenu_menu(&mut app, |menu| menu.hover_open_delay_secs(0.25));
    app.world_mut().trigger(PointerOver {
        entity: row,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    assert!(
        submenu_panel(&mut app, menu).is_none(),
        "no panel before the delay elapses"
    );
    tick(&mut app, Duration::from_millis(100));
    assert!(
        submenu_panel(&mut app, menu).is_none(),
        "still waiting at 100 ms of 250 ms"
    );
    tick(&mut app, Duration::from_millis(200));
    let panel = submenu_panel(&mut app, menu).expect("panel opens after the delay");
    let panel_state = app.world().get::<Md3MenuState>(panel).expect("panel state");
    assert_eq!(panel_state.items[0].label, "Copy link");
}

#[test]
fn submenu_hover_delay_is_cancelled_on_pointer_out() {
    // Leaving the row cancels the hover timer (Flutter clears it on
    // exit, `menu_anchor.dart:2175-2178`): no panel ever opens.
    let mut app = test_app();
    let (menu, row) = spawn_submenu_menu(&mut app, |menu| menu.hover_open_delay_secs(0.25));
    app.world_mut().trigger(PointerOver {
        entity: row,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    app.world_mut().trigger(PointerOut {
        entity: row,
        pointer: pointer(),
        hit: hit_data(),
    });
    tick(&mut app, Duration::from_millis(300));
    assert!(
        submenu_panel(&mut app, menu).is_none(),
        "pointer-out cancels the pending hover opening"
    );
}

#[test]
fn submenu_per_item_hover_delay_wins_over_the_menu_delay() {
    // A per-item `hoverOpenDelay` (the Flutter per-button slot)
    // overrides the menu-surface default.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .hover_open_delay_secs(1.0)
            .item(
                Md3MenuItem::new("share", "Share")
                    .hover_open_delay_secs(0.1)
                    .submenu_items([Md3MenuItem::new("link", "Copy link")]),
            )
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let row = children_of(&app, menu)
        .into_iter()
        .find(|child| app.world().get::<UiMenuItem>(*child).is_some())
        .expect("first row");
    app.world_mut().trigger(PointerOver {
        entity: row,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    tick(&mut app, Duration::from_millis(150));
    assert!(
        submenu_panel(&mut app, menu).is_some(),
        "per-item 100 ms delay beats the menu's 1 s delay"
    );
}

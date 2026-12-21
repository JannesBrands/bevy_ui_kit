//! Audit batch 28 (Cupertino navigation samples) — shared-widget
//! regression tests.
//!
//! Covers findings 28-01/28-03/28-09/28-10/28-13/28-14/28-16/28-17 (icon
//! glyphs rendering as identical fallback boxes), 28-06 (page-scaffold
//! overlay bar painted under its content) and 28-15 (icon-only tabs
//! without a semantics label). Everything runs headless on
//! `MinimalPlugins` without a renderer or window.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::float_cmp)]

use bevy::app::App;
use bevy::asset::{AssetPlugin, AssetServer, Assets, Handle};
use bevy::ecs::entity::Entity;
use bevy::image::{Image, TextureAtlasLayout};
use bevy::prelude::*;
use bevy::text::{Font, FontSource, TextFont};
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::ZIndex;

use bevy_ui_cupertino::components::navigation::{CupertinoTabItem, CupertinoTabItemMarker};
use bevy_ui_cupertino::foundation::SemanticsProperties;
use bevy_ui_cupertino::{
    CupertinoIcon, CupertinoIconFontOverride, CupertinoIconGlyph, CupertinoNavigationBar,
    CupertinoNavigationPlugin, CupertinoPageScaffold, CupertinoPageScaffoldOverlay,
    CupertinoTabBar,
};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use common::{navigation_test_app, spawn_widget, theme};

/// App with real UI layout (taffy) plus the navigation plugin, and an
/// asset server rooted at the workspace `assets/` directory so the real
/// `CupertinoIcons.ttf` can load exactly as in the sample runtime.
fn layout_app_with_real_icon_font() -> (App, Handle<Font>) {
    let mut app = App::new();
    let assets_dir = format!("{}/../../assets", env!("CARGO_MANIFEST_DIR"));
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            file_path: assets_dir,
            ..AssetPlugin::default()
        },
        bevy::input::InputPlugin,
        PickingPlugin,
        InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy_ui_cupertino::foundation::UiFoundationPlugin,
        bevy_ui_cupertino::CupertinoFoundationsPlugin,
        CupertinoNavigationPlugin,
    ));
    common::add_visibility_propagation(&mut app);
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(
        std::time::Duration::ZERO,
    ));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(std::time::Duration::from_secs(60));

    let server = app.world().resource::<AssetServer>().clone();
    let handle = server.load::<Font>("fonts/CupertinoIcons.ttf");
    app.insert_resource(CupertinoIconFontOverride(handle.clone()));
    app.update();
    (app, handle)
}

fn wait_for_font(app: &mut App, handle: &Handle<Font>) {
    for _ in 0..240 {
        app.update();
        if app
            .world()
            .resource::<Assets<Font>>()
            .get(handle.id())
            .is_some()
        {
            return;
        }
    }
    panic!("CupertinoIcons.ttf never reached Assets<Font>");
}

/// Findings 28-01/03/09/10/13/14/16/17: with the real icon font loaded
/// and registered, every glyph the navigation widgets spawn (tab-bar
/// icons, navigation-bar back chevron) must carry that font, and two
/// different icons must shape to different advances (not one shared
/// `.notdef` box).
#[test]
fn audit28_navigation_icon_glyphs_use_the_loaded_cupertino_icon_font() {
    let (mut app, handle) = layout_app_with_real_icon_font();
    wait_for_font(&mut app, &handle);

    let theme = theme(&app);
    let mut commands = app.world_mut().commands();
    let host = commands
        .spawn(Node {
            width: Val::Px(480.0),
            height: Val::Px(200.0),
            ..default()
        })
        .id();
    // Tab bar glyphs (28-14/16/17) and the nav-bar back chevron (28-01).
    let _bar = CupertinoTabBar::new([
        CupertinoTabItem::new(CupertinoIcon::Home, "Home").active_icon(CupertinoIcon::HouseFill),
        CupertinoTabItem::new(CupertinoIcon::Map, "Map").active_icon(CupertinoIcon::MapFill),
        CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
    ])
    .spawn(&mut commands, host, &theme);
    let _nav = CupertinoNavigationBar::new("Settings")
        .previous_page_title("Home")
        .spawn(&mut commands, host, &theme);
    // Shaping probes: same size/font handle the override stamps on the
    // tab glyphs, unconstrained width.
    let probe_font = FontSource::Handle(handle.clone());
    let probe = |commands: &mut Commands, icon: CupertinoIcon| {
        commands
            .spawn((
                Text::new(icon.glyph()),
                TextFont {
                    font: probe_font.clone(),
                    font_size: FontSize::Px(30.0),
                    ..default()
                },
                ChildOf(host),
            ))
            .id()
    };
    let home_probe = probe(&mut commands, CupertinoIcon::Home);
    let map_probe = probe(&mut commands, CupertinoIcon::Map);
    app.world_mut().flush();

    for _ in 0..30 {
        app.update();
    }

    // (a) The loaded font is really there.
    assert!(
        app.world()
            .resource::<Assets<Font>>()
            .get(handle.id())
            .is_some(),
        "CupertinoIcons.ttf must be loaded"
    );

    // (b) Every widget-spawned glyph carries the override font.
    let target = FontSource::Handle(handle.clone());
    let mut glyph_count = 0usize;
    let mut mismatches = Vec::new();
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoIconGlyph, &TextFont)>();
    for (entity, glyph, font) in query.iter(app.world()) {
        glyph_count += 1;
        if font.font != target {
            mismatches.push(format!("{entity} ({:?}) font={:?}", glyph.0, font.font));
        }
    }
    assert!(
        glyph_count >= 4,
        "expected widget glyphs, found {glyph_count}"
    );
    assert!(
        mismatches.is_empty(),
        "icon glyphs not stamped with the Cupertino icon font: {mismatches:?}"
    );

    // (c) Distinct icons shape to distinct advances at 30 pt (a shared
    // fallback box would shape identically).
    let width_of = |app: &App, entity: Entity| {
        app.world()
            .get::<ComputedNode>(entity)
            .map_or(0.0, |node| node.size().x)
    };
    let home_w = width_of(&app, home_probe);
    let map_w = width_of(&app, map_probe);
    assert!(
        (home_w - map_w).abs() > 1.0,
        "Home ({home_w}px) and Map ({map_w}px) shaped identically — shared fallback glyph?"
    );
}

/// Finding 28-06: in overlay mode the (translucent) navigation bar must
/// paint above the scaffold content (Flutter's `Stack` model), so an
/// opaque banner scrolling underneath cannot cover the bar. Paint order
/// in Bevy UI follows sibling order and `ZIndex`.
#[test]
fn audit28_page_scaffold_overlay_bar_paints_above_content() {
    let mut app = navigation_test_app();
    let theme = theme(&app);
    let mut commands = app.world_mut().commands();
    let host = commands.spawn(Node::default()).id();
    let banner = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(72.0),
                ..default()
            },
            BackgroundColor(Color::srgb(0.35, 0.78, 0.98)),
            ChildOf(host),
        ))
        .id();
    let scaffold = CupertinoPageScaffold::new()
        .navigation_bar(
            CupertinoNavigationBar::new("Scaffold")
                .back_button(false)
                .automatic_background_visibility(false),
        )
        .overlay_navigation_bar(true)
        .child(banner)
        .spawn(&mut commands, host, &theme);
    app.world_mut().flush();
    app.update();

    let overlay = app
        .world()
        .get::<CupertinoPageScaffoldOverlay>(scaffold)
        .expect("overlay wiring stamped on scaffold root")
        .clone();
    let z_of = |entity: Entity| app.world().get::<ZIndex>(entity).map_or(0, |z| z.0);
    let bar_z = z_of(overlay.bar);
    let content_z = z_of(overlay.content);
    let order: Vec<Entity> = app
        .world()
        .get::<Children>(scaffold)
        .expect("scaffold children")
        .iter()
        .collect();
    let bar_pos = order.iter().position(|e| *e == overlay.bar);
    let content_pos = order.iter().position(|e| *e == overlay.content);

    let paints_above = bar_z > content_z
        || matches!(
            (bar_pos, content_pos),
            (Some(b), Some(c)) if b > c
        );
    assert!(
        paints_above,
        "overlay bar must paint above content (bar_z={bar_z}, content_z={content_z}, \
         bar_pos={bar_pos:?}, content_pos={content_pos:?}); an opaque banner would cover it"
    );
}

/// Finding 28-15: icon-only tabs must still carry a non-empty semantics
/// label so screen readers can name them.
#[test]
fn audit28_icon_only_tabs_carry_a_semantics_label() {
    let mut app = navigation_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::icon_only(CupertinoIcon::Home).active_icon(CupertinoIcon::HouseFill),
            CupertinoTabItem::icon_only(CupertinoIcon::Map),
        ])
        .spawn(commands, parent, theme)
    });
    let _ = bar;
    app.update();

    let mut labels = Vec::new();
    let mut query = app
        .world_mut()
        .query::<(&CupertinoTabItemMarker, Option<&SemanticsProperties>)>();
    for (marker, props) in query.iter(app.world()) {
        let label = props.and_then(|p| p.label.clone());
        labels.push((marker.index, label));
    }
    labels.sort_by_key(|(index, _)| *index);
    assert_eq!(labels.len(), 2, "expected two tab items, got {labels:?}");
    for (index, label) in &labels {
        assert!(
            label.as_deref().is_some_and(|l| !l.is_empty()),
            "icon-only tab {index} has no semantics label (got {label:?})"
        );
    }
}

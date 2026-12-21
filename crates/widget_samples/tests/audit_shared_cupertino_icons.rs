//! Shared-fix regression test (systemic Cupertino icon tofu): in the
//! combined Material + Cupertino app, the Material gallery's
//! `apply_md3_font_overrides_system` (running in `Update`) forces the
//! Inter font onto every text node that is not a Material button icon —
//! including `CupertinoIconGlyph` nodes. The Cupertino icon-font system
//! must still win *before* Bevy shapes text, or the private-use glyphs
//! are laid out in Inter and render as fallback boxes even when the
//! end-of-frame `TextFont` looks right.
//!
//! Drives the real `Md3Plugin` + `CupertinoFoundationsPlugin` pair
//! headlessly with embedded fonts (no AssetServer paths), spawns two
//! different Cupertino icon glyphs, and asserts the effective layout:
//! distinct advances (not one shared Inter `.notdef` box), the
//! CupertinoIcons `TextFont` at end of frame, and the host Inter
//! override still applying to plain text.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::float_cmp)]

use std::time::Duration;

use bevy::app::App;
use bevy::asset::{AssetPlugin, Assets};
use bevy::ecs::entity::Entity;
use bevy::image::{Image, TextureAtlasLayout};
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource, TextFont};
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy_ui_cupertino::{
    CupertinoFoundationsPlugin, CupertinoIcon, CupertinoIconFontOverride, CupertinoIconGlyph,
};

fn combined_app() -> (App, Handle<Font>, Handle<Font>) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        bevy::input::InputPlugin,
        PickingPlugin,
        InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy_ui_foundation::UiFoundationPlugin,
        bevy_ui_material::Md3Plugin,
        CupertinoFoundationsPlugin,
    ));
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));

    let inter = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .add(Font::from_bytes(
            include_bytes!("../../../assets/fonts/Inter-Variable.ttf").to_vec(),
        ));
    let cupertino = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .add(Font::from_bytes(
            include_bytes!("../../../assets/fonts/CupertinoIcons.ttf").to_vec(),
        ));
    let material_icons = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .add(Font::from_bytes(
            include_bytes!("../../../assets/fonts/MaterialSymbolsRounded.ttf").to_vec(),
        ));
    app.insert_resource(CupertinoIconFontOverride(cupertino.clone()));
    // Mirror the sample runtime: Inter as the ambient text override and
    // Material Symbols as the Material icon override.
    app.insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter.clone()));
    app.insert_resource(bevy_ui_material::Md3IconFontOverride::new(material_icons));
    app.update();
    (app, inter, cupertino)
}

#[test]
fn cupertino_icons_keep_cupertino_font_in_combined_material_app() {
    let (mut app, inter, cupertino) = combined_app();

    let mut commands = app.world_mut().commands();
    let host = commands
        .spawn(Node {
            width: Val::Px(480.0),
            height: Val::Px(200.0),
            ..default()
        })
        .id();
    app.world_mut().flush();

    let spawn_glyph = |app: &mut App, icon: CupertinoIcon| {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((
                Text::new(icon.glyph()),
                CupertinoIconGlyph(icon),
                TextFont {
                    font_size: FontSize::Px(30.0),
                    ..default()
                },
                Node::default(),
                ChildOf(host),
            ))
            .id()
    };
    let home = spawn_glyph(&mut app, CupertinoIcon::Home);
    let map = spawn_glyph(&mut app, CupertinoIcon::Map);
    let control = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((
                Text::new("Hello"),
                TextFont {
                    font_size: FontSize::Px(30.0),
                    ..default()
                },
                Node::default(),
                ChildOf(host),
            ))
            .id()
    };
    app.world_mut().flush();

    for _ in 0..12 {
        app.update();
    }

    let cupertino_source = FontSource::Handle(cupertino);
    let inter_source = FontSource::Handle(inter);

    for (entity, icon) in [(home, CupertinoIcon::Home), (map, CupertinoIcon::Map)] {
        let font = app
            .world()
            .get::<TextFont>(entity)
            .expect("glyph TextFont")
            .font
            .clone();
        assert_eq!(
            font, cupertino_source,
            "glyph {icon:?} must end the frame on the CupertinoIcons font \
             despite the Material Update override, got {font:?}"
        );
        assert!(
            app.world()
                .get::<bevy::text::ComputedTextBlock>(entity)
                .is_some(),
            "glyph {icon:?} must have a ComputedTextBlock"
        );
    }

    let control_font = app
        .world()
        .get::<TextFont>(control)
        .expect("control TextFont")
        .font
        .clone();
    assert_eq!(
        control_font, inter_source,
        "plain text must keep the Material Inter override, got {control_font:?}"
    );

    let width_of = |app: &App, entity: Entity| {
        app.world()
            .get::<ComputedNode>(entity)
            .map_or(0.0, |node| node.size().x)
    };
    let home_w = width_of(&app, home);
    let map_w = width_of(&app, map);
    assert!(
        (home_w - map_w).abs() > 1.0,
        "Home ({home_w}px) and Map ({map_w}px) shaped identically in the \
         combined app — shared Inter .notdef fallback (icon tofu)"
    );
}

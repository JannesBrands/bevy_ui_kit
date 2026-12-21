//! Shared-fix regression test: Cupertino icon glyphs must keep the
//! CupertinoIcons font in a combined app whose host forces an ambient
//! text font on every text node in `Update` (the Material gallery's
//! `apply_md3_font_overrides_system` contract: every node that is not a
//! Material button icon gets the Inter handle, every frame).
//!
//! This crate cannot depend on `bevy_ui_material` (dev-dependencies are
//! out of scope for the shared fix), so the hostile Update override is
//! replicated faithfully here; the widget_samples combined-app test
//! (`audit_shared_cupertino_icons.rs` there) drives the real
//! `Md3Plugin` system.
//!
//! The defect: `apply_cupertino_icon_font_system` only re-stamped
//! added/changed glyphs on idle frames and ran in `PostUpdate` without
//! ordering against `bevy_text::detect_text_needs_rerender` /
//! `UiSystems::Content` (`measure_text_system`). The Update override
//! flipped `TextFont` back to Inter every frame, so the glyphs were
//! shaped (and stayed) in Inter — private-use codepoints render as
//! fallback boxes on screen even though a TextFont-only check in a
//! Cupertino-only app passes.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::float_cmp)]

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

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

/// Test-local stand-in for the host ambient-font override resource
/// (`Md3TextFontOverride`): the Inter handle is force-applied to every
/// text node in `Update`, exactly like the Material gallery does.
#[derive(Resource, Clone)]
struct HostileTextFontOverride(Handle<Font>);

/// Faithful replica of `apply_md3_font_overrides_system`'s text branch:
/// every `TextFont` that is not a Material button icon is forced onto
/// the override font, every frame, in `Update`.
fn hostile_update_text_font_override_system(
    override_font: Option<Res<HostileTextFontOverride>>,
    mut texts: Query<&mut TextFont>,
) {
    let Some(override_font) = override_font else {
        return;
    };
    let source = FontSource::Handle(override_font.0.clone());
    for mut font in &mut texts {
        if font.font != source {
            font.font = source.clone();
        }
    }
}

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
        bevy_ui_cupertino::foundation::UiFoundationPlugin,
        CupertinoFoundationsPlugin,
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

    // Real fonts, embedded synchronously (no AssetServer path involved).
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
    app.insert_resource(CupertinoIconFontOverride(cupertino.clone()));
    app.insert_resource(HostileTextFontOverride(inter.clone()));
    app.add_systems(Update, hostile_update_text_font_override_system);
    app.update();
    (app, inter, cupertino)
}

fn spawn_glyph(app: &mut App, host: Entity, icon: CupertinoIcon) -> Entity {
    let glyph = icon.glyph().to_owned();
    let mut commands = app.world_mut().commands();
    commands
        .spawn((
            Text::new(glyph),
            CupertinoIconGlyph(icon),
            TextFont {
                font_size: FontSize::Px(30.0),
                ..default()
            },
            Node::default(),
            ChildOf(host),
        ))
        .id()
}

/// Combined-app steady state: after several frames the glyphs' effective
/// text layout must be shaped with the CupertinoIcons font, not with the
/// ambient Inter font the Update override keeps writing.
#[test]
fn cupertino_icon_glyphs_keep_icon_font_under_hostile_update_override() {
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
    let home = spawn_glyph(&mut app, host, CupertinoIcon::Home);
    let map = spawn_glyph(&mut app, host, CupertinoIcon::Map);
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

    let cupertino_source = FontSource::Handle(cupertino.clone());
    let inter_source = FontSource::Handle(inter.clone());

    // (a) The glyph text content is the icon's private-use codepoint.
    for (entity, icon) in [(home, CupertinoIcon::Home), (map, CupertinoIcon::Map)] {
        let text = app
            .world()
            .get::<Text>(entity)
            .expect("glyph text")
            .0
            .clone();
        assert_eq!(text, icon.glyph(), "glyph {icon:?} text content");
    }

    // (b) End-of-frame TextFont of every glyph is the CupertinoIcons
    // handle, despite the Update override writing Inter every frame.
    for (entity, icon) in [(home, CupertinoIcon::Home), (map, CupertinoIcon::Map)] {
        let font = app
            .world()
            .get::<TextFont>(entity)
            .expect("glyph TextFont")
            .font
            .clone();
        assert_eq!(
            font, cupertino_source,
            "glyph {icon:?} must end the frame on the CupertinoIcons font, \
             got Inter-overridden source {font:?}"
        );
    }

    // (c) The plain control text still honours the host override: the fix
    // must re-stamp only icon glyphs, not disable the ambient override.
    let control_font = app
        .world()
        .get::<TextFont>(control)
        .expect("control TextFont")
        .font
        .clone();
    assert_eq!(
        control_font, inter_source,
        "plain text must keep the host Inter override, got {control_font:?}"
    );

    // (d) Layout proof: Home and Map shape to *different* advances with
    // the CupertinoIcons font at 30 px. Shaped in Inter both are the
    // same .notdef box and come out identical (the on-screen tofu).
    let width_of = |app: &App, entity: Entity| {
        app.world()
            .get::<ComputedNode>(entity)
            .map_or(0.0, |node| node.size().x)
    };
    let home_w = width_of(&app, home);
    let map_w = width_of(&app, map);
    assert!(
        (home_w - map_w).abs() > 1.0,
        "Home ({home_w}px) and Map ({map_w}px) shaped identically — \
         shared Inter .notdef fallback (icon tofu)"
    );

    // (e) A layout was actually built for both glyphs.
    for (entity, icon) in [(home, CupertinoIcon::Home), (map, CupertinoIcon::Map)] {
        assert!(
            app.world()
                .get::<bevy::text::ComputedTextBlock>(entity)
                .is_some(),
            "glyph {icon:?} must have a ComputedTextBlock"
        );
    }
}

/// Guard: the `UiSystems::Prepare` + `before(detect_text_needs_rerender)`
/// registration must stay a plain `PostUpdate` system when the host has
/// neither `TextPlugin` nor `UiPlugin` (the MinimalPlugins-only headless
/// harness shape most Cupertino tests use) — no schedule panic, and the
/// glyph is still stamped.
#[test]
fn cupertino_icon_font_apply_runs_without_text_or_ui_plugin() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        CupertinoFoundationsPlugin,
    ));
    app.init_asset::<Font>();
    let cupertino = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .add(Font::from_bytes(
            include_bytes!("../../../assets/fonts/CupertinoIcons.ttf").to_vec(),
        ));
    app.insert_resource(CupertinoIconFontOverride(cupertino.clone()));
    let glyph = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((
                Text::new(CupertinoIcon::Search.glyph()),
                CupertinoIconGlyph(CupertinoIcon::Search),
                TextFont::default(),
            ))
            .id()
    };
    app.world_mut().flush();
    for _ in 0..3 {
        app.update();
    }
    let font = app
        .world()
        .get::<TextFont>(glyph)
        .expect("glyph TextFont")
        .font
        .clone();
    assert_eq!(
        font,
        FontSource::Handle(cupertino),
        "glyph must be stamped even without TextPlugin/UiPlugin"
    );
}

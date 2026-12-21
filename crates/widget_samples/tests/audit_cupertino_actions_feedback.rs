//! Audit regression tests for Batch 30 (Cupertino actions + feedback).
//!
//! Spawns the real samples headlessly through the public sample dispatch
//! and checks the concrete, objective expectations from the audit report:
//! caption contrast (G1), leading-icon font resolution (F01), equal
//! context-menu anchor heights (F04), activity/linear progress slider
//! consistency (F06/F09), viewport heights that are whole multiples of
//! the row height (F11/F14/F18), carousel card spacing (F12), and the
//! hold-only wording of the Complete Refresh caption (F15).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use std::time::Duration;

use bevy::app::App;
use bevy::asset::{AssetPlugin, AssetServer, Assets};
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource};
use bevy::time::TimeUpdateStrategy;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoContextMenu, CupertinoIcon,
    CupertinoIconFontOverride, CupertinoIconGlyph, CupertinoSliderChanged, CupertinoSliderState,
    CupertinoTextColor, CupertinoThemeData,
};
use widget_samples::runtime::{SampleContext, SampleEnv};

fn mount_sample(app: &mut App, route: &str) {
    let root = app.world_mut().spawn(Node::default()).id();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    #[cfg(feature = "runtime-material")]
    let md3_theme = app.world().resource::<bevy_ui_material::Md3Theme>().clone();
    let env = SampleEnv::default();
    {
        let mut commands = app.world_mut().commands();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            #[cfg(feature = "runtime-material")]
            md3_theme: &md3_theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &theme,
        };
        let spawned = widget_samples::samples::spawn(route, &mut cx);
        assert!(spawned, "route {route} must spawn");
    }
    app.world_mut().flush();
}

fn sample_app(route: &str) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(AssetPlugin::default());
    app.init_asset::<Font>();
    app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
    #[cfg(feature = "runtime-material")]
    app.add_plugins(bevy_ui_material::Md3Plugin);
    #[cfg(feature = "runtime-cupertino")]
    app.add_plugins(bevy_ui_cupertino::CupertinoPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    mount_sample(&mut app, route);
    app
}

fn texts(app: &mut App) -> Vec<(Entity, String)> {
    let mut query = app.world_mut().query::<(Entity, &Text)>();
    query
        .iter(app.world())
        .map(|(entity, text)| (entity, text.0.clone()))
        .collect()
}

fn text_entity(app: &mut App, needle: &str) -> Entity {
    texts(app)
        .into_iter()
        .find(|(_, text)| text.contains(needle))
        .map(|(entity, _)| entity)
        .unwrap_or_else(|| panic!("no text containing {needle:?}"))
}

fn parent_of(app: &App, entity: Entity) -> Option<Entity> {
    app.world().get::<ChildOf>(entity).map(|child| child.0)
}

fn ancestors(app: &App, entity: Entity) -> Vec<Entity> {
    let mut chain = Vec::new();
    let mut current = parent_of(app, entity);
    while let Some(parent) = current {
        chain.push(parent);
        current = parent_of(app, parent);
    }
    chain
}

fn px(value: Val) -> Option<f32> {
    match value {
        Val::Px(px) => Some(px),
        _ => None,
    }
}

fn linearize(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(rgb: (f32, f32, f32)) -> f32 {
    0.2126 * linearize(rgb.0) + 0.7152 * linearize(rgb.1) + 0.0722 * linearize(rgb.2)
}

fn composite_over(fg: Color, bg_rgb: (f32, f32, f32)) -> (f32, f32, f32) {
    let fg = fg.to_srgba();
    let alpha = fg.alpha;
    (
        fg.red.mul_add(alpha, bg_rgb.0 * (1.0 - alpha)),
        fg.green.mul_add(alpha, bg_rgb.1 * (1.0 - alpha)),
        fg.blue.mul_add(alpha, bg_rgb.2 * (1.0 - alpha)),
    )
}

fn contrast(a: (f32, f32, f32), b: (f32, f32, f32)) -> f32 {
    let (hi, lo) = if luminance(a) >= luminance(b) {
        (luminance(a), luminance(b))
    } else {
        (luminance(b), luminance(a))
    };
    (hi + 0.05) / (lo + 0.05)
}

/// G1: long explanatory captions (13 dp, bound text colour) must reach
/// WCAG AA contrast (>= 4.5:1) against the card background.
#[test]
fn g1_captions_have_aa_contrast() {
    for route in [
        "cupertino-cupertinobutton",
        "cupertino-cupertinoactivityindicator",
    ] {
        let mut app = sample_app(route);
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let card_bg = theme.resolved_color(&CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND);
        let card_rgb = {
            let c = card_bg.to_srgba();
            (c.red, c.green, c.blue)
        };
        let rows: Vec<(String, Color, f32)> = {
            let mut query = app
                .world_mut()
                .query::<(&Text, &TextColor, &CupertinoTextColor, &TextFont)>();
            query
                .iter(app.world())
                .filter_map(|(text, color, _binding, font)| {
                    let FontSize::Px(size) = font.font_size else {
                        return None;
                    };
                    ((size - 13.0).abs() <= 0.6 && text.0.chars().count() > 44).then_some((
                        text.0.clone(),
                        color.0,
                        size,
                    ))
                })
                .collect()
        };
        assert!(
            rows.len() >= 2,
            "G1: expected captions in {route}, found {}",
            rows.len()
        );
        for (text, color, _size) in rows {
            let effective = composite_over(color, card_rgb);
            let ratio = contrast(effective, card_rgb);
            assert!(
                ratio >= 4.5,
                "G1: caption in {route} has contrast {ratio:.2} (< 4.5): {:?}",
                &text[..text.len().min(60)]
            );
        }
    }
}

/// F01: leading button icons must resolve to a *loaded* CupertinoIcons
/// font asset. The runtime inserts an AssetServer handle for
/// `fonts/CupertinoIcons.ttf`; when that path does not resolve (native
/// capture), the sample must still end up with a usable font so the
/// private-use glyphs do not render as fallback boxes.
#[test]
fn f01_leading_icons_use_a_loaded_font_asset() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(AssetPlugin::default());
    app.init_asset::<Font>();
    app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
    #[cfg(feature = "runtime-material")]
    app.add_plugins(bevy_ui_material::Md3Plugin);
    #[cfg(feature = "runtime-cupertino")]
    app.add_plugins(bevy_ui_cupertino::CupertinoPlugin);

    // Mirror runtime setup: path-based handle inserted before the sample.
    let path_handle = {
        let server = app.world().resource::<AssetServer>().clone();
        server.load::<Font>("fonts/CupertinoIcons.ttf")
    };
    app.world_mut()
        .insert_resource(CupertinoIconFontOverride(path_handle));
    mount_sample(&mut app, "cupertino-cupertinobutton");
    for _ in 0..3 {
        app.update();
    }

    let icons: Vec<(CupertinoIcon, String, FontSource)> = {
        let mut query = app
            .world_mut()
            .query::<(&CupertinoIconGlyph, &TextFont, &Text)>();
        query
            .iter(app.world())
            .map(|(glyph, font, text)| (glyph.0, text.0.clone(), font.font.clone()))
            .collect()
    };
    let assets = app.world().resource::<Assets<Font>>();
    let loaded = |source: &FontSource| match source {
        FontSource::Handle(handle) => assets.get(handle).is_some(),
        other => *other == FontSource::default(),
    };
    let plus = icons
        .iter()
        .find(|(icon, _, _)| *icon == CupertinoIcon::Plus)
        .expect("F01: Plus leading icon must spawn");
    let share = icons
        .iter()
        .find(|(icon, _, _)| *icon == CupertinoIcon::Share)
        .expect("F01: Share leading icon must spawn");
    assert_eq!(plus.1, CupertinoIcon::Plus.glyph(), "F01: Plus glyph text");
    assert_eq!(
        share.1,
        CupertinoIcon::Share.glyph(),
        "F01: Share glyph text"
    );
    assert!(
        loaded(&plus.2) && loaded(&share.2),
        "F01: leading icon TextFont must reference a loaded font asset; \
         plus_loaded={} share_loaded={} sources={:?}/{:?}",
        loaded(&plus.2),
        loaded(&share.2),
        plus.2,
        share.2
    );
}

/// F04: the two context-menu anchors in the side-by-side row must have
/// the same height so their captions line up.
#[test]
fn f04_context_menu_anchors_have_equal_height() {
    let mut app = sample_app("cupertino-cupertinocontextmenu");
    let heights: Vec<f32> = {
        let mut query = app.world_mut().query::<(&CupertinoContextMenu, &Node)>();
        query
            .iter(app.world())
            .filter_map(|(_, node)| px(node.height))
            .collect()
    };
    assert!(
        heights.len() >= 2,
        "F04: expected two context-menu anchors, found {heights:?}"
    );
    let first = heights[0];
    assert!(
        heights.iter().all(|height| (height - first).abs() < 0.01),
        "F04: anchor heights must match, got {heights:?}"
    );
}

/// F06: the determinate progress slider and the status line must agree,
/// initially and after toggling spinning back on.
#[test]
fn f06_activity_progress_slider_agrees_with_status() {
    let mut app = sample_app("cupertino-cupertinoactivityindicator");
    app.update();

    let progress_slider = {
        let mut query = app.world_mut().query::<(Entity, &CupertinoSliderState)>();
        let found = query.iter(app.world()).find_map(|(entity, state)| {
            (state.min == 0.0 && state.max == 1.0 && state.divisions == Some(8)).then_some(entity)
        });
        found.expect("F06: progress slider must spawn")
    };
    fn status_percent(app: &mut App) -> f32 {
        let text = texts(app)
            .into_iter()
            .map(|(_, text)| text)
            .find(|text| text.starts_with("Activity:"))
            .expect("F06: status line must exist");
        let start = text.find("progress ").expect("F06: status has progress") + "progress ".len();
        let end = text[start..].find('%').expect("F06: status has %") + start;
        text[start..end]
            .parse::<f32>()
            .expect("F06: percent parses")
    }
    let slider_percent = |app: &mut App| -> f32 {
        app.world()
            .get::<CupertinoSliderState>(progress_slider)
            .expect("F06: slider state")
            .value
            * 100.0
    };

    assert!(
        (slider_percent(&mut app) - status_percent(&mut app)).abs() < 1.0,
        "F06: initial slider {}% vs status {}%",
        slider_percent(&mut app),
        status_percent(&mut app)
    );

    // Drag to 50% (handler pauses spinning), then toggle spinning on:
    // progress returns to 100% and the slider must follow.
    app.world_mut().trigger(CupertinoSliderChanged {
        entity: progress_slider,
        value: 0.5,
    });
    app.update();
    let toggle_text = text_entity(&mut app, "Toggle Spinning");
    let toggle = parent_of(&app, toggle_text).expect("F06: toggle button parent");
    app.world_mut()
        .trigger(CupertinoActivated { entity: toggle });
    app.update();
    assert!(
        (slider_percent(&mut app) - status_percent(&mut app)).abs() < 1.0,
        "F06: after re-enabling spin, slider {}% vs status {}%",
        slider_percent(&mut app),
        status_percent(&mut app)
    );
}

/// F09: while the linear loader runs, the progress slider must follow
/// the animated progress (within half a division).
#[test]
fn f09_linear_progress_slider_follows_animation() {
    let mut app = sample_app("cupertino-cupertinolinearactivityindicator");
    for _ in 0..15 {
        app.update();
    }
    let status = texts(&mut app)
        .into_iter()
        .map(|(_, text)| text)
        .find(|text| text.starts_with("Loader:"))
        .expect("F09: status line must exist");
    let start = status.find("Loader: ").expect("F09: prefix") + "Loader: ".len();
    let end = status[start..].find('%').expect("F09: %") + start;
    let status_percent: f32 = status[start..end].parse().expect("F09: percent parses");

    let slider_value = {
        let mut query = app.world_mut().query::<&CupertinoSliderState>();
        let found = query.iter(app.world()).find_map(|state| {
            (state.min == 0.0 && state.max == 1.0 && state.divisions == Some(20))
                .then_some(state.value)
        });
        found.expect("F09: progress slider must spawn")
    };
    let slider_percent = slider_value * 100.0;
    assert!(
        (slider_percent - status_percent).abs() <= 2.6,
        "F09: slider {slider_percent}% desyncs from animated status {status_percent}%"
    );
}

fn viewport_height_multiple(app: &mut App, row_needle: &str, row_height: f32) {
    let row_text = text_entity(app, row_needle);
    let viewport = ancestors(app, row_text)
        .into_iter()
        .find_map(|ancestor| {
            let node = app.world().get::<Node>(ancestor)?;
            let height = px(node.height)?;
            (height > 100.0).then_some(height)
        })
        .unwrap_or_else(|| panic!("viewport for {row_needle} must have a px height"));
    let remainder = viewport % row_height;
    assert!(
        remainder.abs() < 0.01 || (remainder - row_height).abs() < 0.01,
        "viewport {viewport} must be a whole multiple of row height {row_height}"
    );
}

/// F11: the vertical-list viewport height is a whole multiple of the
/// 30 px rows so no row is sliced in half.
#[test]
fn f11_scrollbar_viewport_is_row_multiple() {
    let mut app = sample_app("cupertino-cupertinoscrollbar");
    viewport_height_multiple(&mut app, "Scroll row 01", 30.0);
}

/// F12: horizontal carousel cards carry a horizontal margin so adjacent
/// cards do not butt directly against each other.
#[test]
fn f12_carousel_cards_have_spacing() {
    let mut app = sample_app("cupertino-cupertinoscrollbar");
    let mut checked = 0usize;
    for (entity, text) in texts(&mut app) {
        if !text.starts_with("Card ") {
            continue;
        }
        let parent = parent_of(&app, entity).expect("F12: card parent");
        let node = app.world().get::<Node>(parent).expect("F12: card node");
        let left = px(node.margin.left).unwrap_or(0.0);
        let right = px(node.margin.right).unwrap_or(0.0);
        assert!(
            left + right >= 4.0,
            "F12: {text} card spacing {} (left {left} + right {right}) must be > 0",
            left + right
        );
        checked += 1;
    }
    assert!(
        checked >= 8,
        "F12: expected carousel cards, found {checked}"
    );
}

/// F14/F18: the refresh list viewport height is a whole multiple of the
/// 34 px rows in both refresh samples.
#[test]
fn f14_f18_refresh_viewport_is_row_multiple() {
    for route in [
        "cupertino-cupertinorefreshindicator",
        "cupertino-cupertinosliverrefreshcontrol",
    ] {
        let mut app = sample_app(route);
        viewport_height_multiple(&mut app, "Refresh row 01", 34.0);
    }
}

/// F15: the Complete Refresh affordance only works during the refresh
/// hold, and the caption must say so.
#[test]
fn f15_complete_refresh_caption_scopes_button_to_hold() {
    let cases = [
        (
            "cupertino-cupertinorefreshindicator",
            "you can finish it immediately",
        ),
        (
            "cupertino-cupertinosliverrefreshcontrol",
            "Complete Refresh finishes immediately",
        ),
    ];
    for (route, needle) in cases {
        let mut app = sample_app(route);
        let caption = texts(&mut app)
            .into_iter()
            .map(|(_, text)| text)
            .find(|text| text.contains(needle))
            .unwrap_or_else(|| panic!("F15: caption containing {needle:?} in {route}"));
        assert!(
            caption.contains("during"),
            "F15: caption in {route} must scope the button to the refresh hold: {caption:?}"
        );
    }
}

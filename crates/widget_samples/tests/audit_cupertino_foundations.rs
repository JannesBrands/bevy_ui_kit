//! Regression tests for the Cupertino foundations sample audit (batch 26):
//! CUP-F01 theme icons, CUP-F02 quadrant captions, CUP-F03 scaler labels,
//! CUP-F04 icon browser, CUP-F05 interface-level chips, CUP-F06 focus-halo
//! switch, CUP-F07 initial locale, CUP-F08 backdrop preview.
//!
//! Each test spawns the real sample scene headlessly (MinimalPlugins plus
//! the Cupertino plugin bundle, frozen clock) and asserts on the spawned
//! ECS tree. F06 is the shared-code handoff case: it stays red until the
//! focus-halo policy gains a persistent suppression mode (see the fix
//! report); every other test here must be green.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::prelude::*;
use bevy::text::{Font, FontSource};
use bevy::time::TimeUpdateStrategy;
use bevy::ui::CornerRadius;

use bevy_ui_cupertino::{
    CupertinoButton, CupertinoFocusHaloPolicy, CupertinoIcon, CupertinoIconFontOverride,
    CupertinoIconGlyph, CupertinoSwitchChanged, CupertinoSwitchState, CupertinoThemeData,
    CupertinoThemeScope,
};
use bevy_ui_foundation::ScrollViewState;

use widget_samples::runtime::{SampleContext, SampleEnv};

/// Builds the headless app (no window/renderer; asset server present so the
/// icon-font override path of the runtime can be mirrored).
fn empty_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(AssetPlugin::default());
    app.init_asset::<Font>();
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.insert_resource(Assets::<Mesh>::default());
    app.insert_resource(Assets::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>::default());
    app.add_plugins(bevy_ui_cupertino::CupertinoPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    // Prime every system once against the empty world.
    app.update();
    app
}

/// Spawns one sample route into `app` and lets the sync systems settle.
fn spawn_into(app: &mut App, route: &str) {
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    #[cfg(feature = "runtime-material")]
    let md3_theme = bevy_ui_material::Md3Theme::default();
    let env = SampleEnv::default();
    let mut commands = app.world_mut().commands();
    let root = commands.spawn(Node::default()).id();
    {
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            #[cfg(feature = "runtime-material")]
            md3_theme: &md3_theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &theme,
        };
        assert!(
            widget_samples::samples::spawn(route, &mut cx),
            "sample route {route} must spawn"
        );
    }
    app.world_mut().flush();
    app.update();
    app.update();
}

/// Builds a headless app with one sample already spawned.
fn spawn_sample(route: &str) -> App {
    let mut app = empty_app();
    spawn_into(&mut app, route);
    app
}

/// Finds the (single) `Text` entity whose content equals `content`.
fn text_entity(app: &mut App, content: &str) -> Entity {
    let mut query = app.world_mut().query::<(Entity, &Text)>();
    query
        .iter(app.world())
        .find_map(|(entity, text)| (text.0 == content).then_some(entity))
        .unwrap_or_else(|| panic!("text entity {content:?} not found"))
}

/// Finds the probe chip colour under the interface-level panel labelled
/// `panel_label` (the fixed 300 dp wide chip in each scoped panel).
fn chip_color(app: &mut App, panel_label: &str) -> Color {
    let label = text_entity(app, panel_label);
    let panel = ancestors(app, label)[0];
    descendants(app, panel)
        .into_iter()
        .find_map(|entity| {
            let node = app.world().get::<Node>(entity)?;
            (node.width == Val::Px(300.0))
                .then(|| app.world().get::<BackgroundColor>(entity).map(|bg| bg.0))
                .flatten()
        })
        .unwrap_or_else(|| panic!("probe chip under the {panel_label:?} panel"))
}

/// Ancestor chain of `entity` (parent first), walking `ChildOf` links.
fn ancestors(app: &App, entity: Entity) -> Vec<Entity> {
    let mut chain = Vec::new();
    let mut current = entity;
    while let Some(child_of) = app.world().get::<ChildOf>(current) {
        current = child_of.0;
        chain.push(current);
        if chain.len() > 64 {
            break;
        }
    }
    chain
}

/// All descendants of `root` (breadth-first), excluding `root` itself.
fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let mut found = Vec::new();
    let mut queue = vec![root];
    while let Some(entity) = queue.pop() {
        if let Some(children) = app.world().get::<Children>(entity) {
            for child in children.iter() {
                found.push(child);
                queue.push(child);
            }
        }
    }
    found
}

/// Relative luminance of an sRGB colour (WCAG formula, alpha ignored).
fn luminance(color: Color) -> f32 {
    let srgba = color.to_srgba();
    let linear = |channel: f32| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(srgba.red) + 0.7152 * linear(srgba.green) + 0.0722 * linear(srgba.blue)
}

/// WCAG contrast ratio between two colours.
fn contrast_ratio(a: Color, b: Color) -> f32 {
    let (lighter, darker) = {
        let (la, lb) = (luminance(a), luminance(b));
        if la >= lb { (la, lb) } else { (lb, la) }
    };
    (lighter + 0.05) / (darker + 0.05)
}

// ── CUP-F02 ────────────────────────────────────────────────────────────────

/// F02-B1 (Medium): the Dark quadrant captions must not sit inside the
/// dark `CupertinoThemeScope` panel — inside the scope their
/// `SECONDARY_LABEL` binding re-resolves to the dark (light-text) variant
/// while the panel itself has no dark background, so the captions render
/// white-on-white over the light card.
#[test]
fn f02_dark_quadrant_captions_stay_outside_dark_scope() {
    let mut app = spawn_sample("cupertino-colors-dynamiccolor");
    for label in ["Dark · Normal", "Dark · High contrast"] {
        let caption = text_entity(&mut app, label);
        let scoped = ancestors(&app, caption)
            .iter()
            .any(|ancestor| app.world().get::<CupertinoThemeScope>(*ancestor).is_some());
        assert!(
            !scoped,
            "caption {label:?} must live outside the dark CupertinoThemeScope \
             (its SECONDARY_LABEL binding would otherwise resolve against the \
             dark scope over the light card background)"
        );
    }
    // After the runtime colour sync the dark captions must also read as
    // dark text (light-scope LABEL family), not light text.
    for label in ["Dark · Normal", "Dark · High contrast"] {
        let caption = text_entity(&mut app, label);
        let color = app
            .world()
            .entity(caption)
            .get::<TextColor>()
            .expect("caption text colour")
            .0;
        assert!(
            luminance(color) < 0.35,
            "caption {label:?} text must be dark on the light card, got {color:?}"
        );
    }
}

// ── CUP-F07 ────────────────────────────────────────────────────────────────

/// F07-B2 (Low): the initial status line must show the active preset's tag
/// (`en-US`, as documented) instead of the theme default locale (`en`),
/// and the theme locale must agree with the selected preset from the start.
#[test]
fn f07_initial_status_shows_preset_tag() {
    let mut app = spawn_sample("cupertino-localizations");
    let mut query = app.world_mut().query::<&Text>();
    let status = query
        .iter(app.world())
        .map(|text| text.0.as_str())
        .find(|content| content.starts_with("Active preset: English"))
        .expect("initial locale status line");
    assert_eq!(
        status, "Active preset: English · CupertinoThemeData.locale: en-US",
        "initial status must show the preset tag en-US (docs), not the platform default"
    );
    let theme = app.world().resource::<CupertinoThemeData>();
    assert_eq!(
        theme.locale.as_str(),
        "en-US",
        "selected preset (English) must also write CupertinoThemeData.locale at spawn"
    );
}

// ── CUP-F08 ────────────────────────────────────────────────────────────────

/// F08-B1 (Medium): the preview overlay text must be readable on the
/// translucent fallback fill. In the default light appearance the fill is
/// near-white, so hard-coded white text is white-on-white (contrast ~1).
#[test]
fn f08_preview_text_is_readable_on_light_fill() {
    let mut app = spawn_sample("cupertino-backdrop-filters");
    let label = text_entity(
        &mut app,
        "UiBackdropFilter spec stamped · translucent fallback fill",
    );
    let text_color = app
        .world()
        .entity(label)
        .get::<TextColor>()
        .expect("preview text colour")
        .0;
    let overlay = ancestors(&app, label)[0];
    let fill = app
        .world()
        .entity(overlay)
        .get::<BackgroundColor>()
        .expect("overlay fallback fill")
        .0;
    let ratio = contrast_ratio(text_color, fill);
    assert!(
        ratio >= 4.5,
        "preview text must contrast with the light fallback fill (ratio {ratio:.2} < 4.5): \
         text {text_color:?} on fill {fill:?}"
    );
}

/// F08-B2 (Low): the saturated backdrop stripes must not poke square
/// corners past the rounded preview overlay. The first/last stripe carry
/// the stage radius on their outer corners so the corner triangles the
/// audit screenshot shows cannot appear.
#[test]
fn f08_outer_stripes_carry_the_corner_radius() {
    let mut app = spawn_sample("cupertino-backdrop-filters");
    let label = text_entity(
        &mut app,
        "UiBackdropFilter spec stamped · translucent fallback fill",
    );
    let overlay = ancestors(&app, label)[0];
    let stage = ancestors(&app, label)[1];
    let stripes = app
        .world()
        .entity(stage)
        .get::<Children>()
        .expect("stage children")
        .iter()
        .find(|child| *child != overlay)
        .expect("stripes container under the stage");
    let stripe_children: Vec<Entity> = app
        .world()
        .entity(stripes)
        .get::<Children>()
        .expect("stripe children")
        .iter()
        .collect();
    assert!(stripe_children.len() >= 2, "expected the colour stripe row");
    let radius_of = |entity: Entity| {
        app.world()
            .entity(entity)
            .get::<Node>()
            .expect("stripe node")
            .border_radius
    };
    let first = radius_of(stripe_children[0]);
    let last = radius_of(*stripe_children.last().expect("last stripe"));
    let corner = CornerRadius::circular(Val::Px(12.0));
    assert_eq!(first.top_left, corner, "first stripe top-left corner");
    assert_eq!(first.bottom_left, corner, "first stripe bottom-left corner");
    assert_eq!(last.top_right, corner, "last stripe top-right corner");
    assert_eq!(last.bottom_right, corner, "last stripe bottom-right corner");
}

// ── CUP-F05 ────────────────────────────────────────────────────────────────

/// F05-B2 (Low): the Base and Elevated scope chips in the interface-level
/// sample must be visually distinguishable at a glance — the whole point
/// of the sample. The audit measured an RGB distance of ~30 between the
/// two probe quadrants; require a clearly perceptible step (> 60).
#[test]
fn f05_base_and_elevated_chips_are_distinguishable() {
    let mut app = spawn_sample("cupertino-interface-level");
    let base = chip_color(&mut app, "Base scope").to_srgba();
    let elevated = chip_color(&mut app, "Elevated scope").to_srgba();
    let distance = ((base.red - elevated.red).powi(2)
        + (base.green - elevated.green).powi(2)
        + (base.blue - elevated.blue).powi(2))
    .sqrt()
        * 255.0;
    assert!(
        distance > 60.0,
        "Base vs Elevated probe chips must differ clearly (RGB distance {distance:.1} <= 60)"
    );
}

// ── CUP-F04 (viewport) ─────────────────────────────────────────────────────

/// F04-B2 (Low): the icon browser viewport height must fit whole tile
/// rows (64 dp tiles + 4 dp row gap + 4 dp grid padding top/bottom), so
/// the last visible row is never sliced in half.
#[test]
fn f04_icon_viewport_height_aligns_to_tile_rows() {
    let mut app = spawn_sample("cupertino-icons-icon-theme");
    let mut query = app.world_mut().query::<(&Node, &ScrollViewState)>();
    let height = query
        .iter(app.world())
        .find_map(|(node, _)| match node.height {
            Val::Px(height) => Some(height),
            _ => None,
        })
        .expect("the icon browser ScrollView viewport node with a fixed height");
    let aligns = (1..=8).any(|rows: u32| {
        let rows = rows as f32;
        (8.0 + rows * 64.0 + (rows - 1.0) * 4.0 - height).abs() < 0.5
    });
    assert!(
        aligns,
        "browser viewport height {height} must equal whole tile rows \
         (8 + n*64 + (n-1)*4), otherwise the last row is cut mid-tile"
    );
}

// ── CUP-F03 ────────────────────────────────────────────────────────────────

/// F03-B1 (Medium): the mode switcher's longest label must fit the
/// classic segmented control's intrinsic per-character basis on one line.
/// "Clamped 0.9-1.2" (15 chars) wrapped to two lines in the audit
/// screenshot; the range stays available in the status readout, so the
/// segment itself carries the short mode name.
#[test]
fn f03_scaler_mode_labels_fit_one_line() {
    let mut app = spawn_sample("cupertino-text-theme-text-scaler");
    let mut query = app.world_mut().query::<&Text>();
    let labels: Vec<String> = query
        .iter(app.world())
        .map(|text| text.0.clone())
        .filter(|content| {
            matches!(
                content.as_str(),
                "Linear" | "Clamped" | "Clamped 0.9-1.2" | "No scaling"
            )
        })
        .collect();
    assert!(
        labels.iter().any(|label| label == "Clamped"),
        "the clamped mode segment must carry the short label (got {labels:?})"
    );
    for label in &labels {
        assert!(
            label.chars().count() <= 10,
            "segment label {label:?} is too long for the intrinsic basis and wraps"
        );
    }
}

// ── CUP-F01 / F04 (icon font assignment) ───────────────────────────────────

/// F01-B1 / F04-B1: every spawned `CupertinoIconGlyph` must end up with
/// the `CupertinoIcons` font handle assigned (mirroring the runtime,
/// which inserts `CupertinoIconFontOverride` before spawning samples).
/// If this holds headlessly, the audit's fallback boxes come from the
/// screenshot harness (asset load timing / asset root), not from the
/// sample code — see the fix report.
#[test]
fn f01_f04_icon_glyphs_receive_the_cupertino_icon_font() {
    for route in ["cupertino-theme-appearance", "cupertino-icons-icon-theme"] {
        let mut app = empty_app();
        let handle = {
            let server = app.world().resource::<AssetServer>().clone();
            server.load::<Font>("fonts/CupertinoIcons.ttf")
        };
        app.world_mut()
            .insert_resource(CupertinoIconFontOverride(handle.clone()));
        spawn_into(&mut app, route);
        app.update();

        let mut query = app.world_mut().query::<(&CupertinoIconGlyph, &TextFont)>();
        let fonts: Vec<FontSource> = query
            .iter(app.world())
            .map(|(_, font)| font.font.clone())
            .collect();
        let glyphs = fonts.len();
        for font in &fonts {
            let loaded = match font {
                FontSource::Handle(handle) => app
                    .world()
                    .resource::<Assets<Font>>()
                    .get(handle.id())
                    .is_some(),
                _ => false,
            };
            assert!(
                loaded,
                "{route}: icon glyph must carry a loaded CupertinoIcons font, got {font:?}"
            );
        }
        assert!(glyphs > 0, "{route}: expected spawned icon glyphs");

        // The directional pair of F01 must be among them with distinct glyphs.
        if route == "cupertino-theme-appearance" {
            assert_ne!(
                CupertinoIcon::Back.glyph(),
                CupertinoIcon::Forward.glyph(),
                "Back/Forward mirror pair must be distinct glyphs"
            );
        }
    }
}

// ── CUP-F06 (shared handoff — expected red until shared fix) ───────────────

/// F06-B1 (Low, shared handoff): turning the sample's "Keyboard focus
/// highlights" switch off must keep halos suppressed until the switch is
/// turned back on. The sample maps "off" onto
/// `CupertinoFocusHaloPolicy::pointer_focus = true`, but the shared
/// `clear_cupertino_pointer_focus_system` clears that flag as soon as
/// keyboard traversal sets `InputFocusVisible`, so the halo reappears
/// while the sample status still claims `pointer_focus: true`.
/// KEEP RED: needs a persistent suppression mode in the shared policy.
#[test]
fn f06_policy_switch_off_stays_suppressed_after_tab() {
    let mut app = spawn_sample("cupertino-focus-halo");

    // The single policy switch in the sample.
    let switch = {
        let mut query = app.world_mut().query::<(Entity, &CupertinoSwitchState)>();
        query
            .iter(app.world())
            .next()
            .map(|(entity, _)| entity)
            .expect("policy CupertinoSwitch in the focus-halo sample")
    };
    app.world_mut().trigger(CupertinoSwitchChanged {
        entity: switch,
        value: false,
    });
    app.world_mut().flush();
    assert!(
        app.world()
            .resource::<CupertinoFocusHaloPolicy>()
            .pointer_focus,
        "switch off must set pointer_focus (sample status claims suppression)"
    );

    // Simulate the next Tab traversal exactly like Bevy navigation does:
    // focus-visible flips on and focus lands on the first button.
    let button = {
        let mut query = app.world_mut().query::<(Entity, &CupertinoButton)>();
        query
            .iter(app.world())
            .find_map(|(entity, button)| (button.label == "Default halo").then_some(entity))
            .expect("'Default halo' button")
    };
    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocusVisible>()
        .0 = true;
    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocus>()
        .set(button, bevy::input_focus::FocusCause::Navigated);
    app.update();

    assert!(
        app.world()
            .resource::<CupertinoFocusHaloPolicy>()
            .pointer_focus,
        "pointer_focus must stay true while the sample switch is off, \
         even after Tab sets InputFocusVisible (shared clear system must not \
         resurrect halos against an explicit off switch)"
    );
}

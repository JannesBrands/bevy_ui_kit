//! Regression tests for the Batch-27 Cupertino containment sample audit
//! (CUP-X01..X10). Each test spawns one sample route headlessly (no
//! window/GPU) and pins one audit finding:
//!
//! - B1 captions must meet WCAG AA contrast on their card background.
//! - X01-F1 the locked-barrier dialog must be closable via its OK action.
//! - X01-F2/X02-F1/X03-F1 (initially-presented modal previews) are
//!   recorded as design notes in the fix report, not pinned here.
//! - X04-F1/X10-F2 segmented labels stay on one line (shared-code handoff
//!   until the intrinsic-width basis is fixed upstream).
//! - X04-F2 the unpainted popup variant label is readable on indigo.
//! - X05-F1/X06-F1/X09-F1 icon glyphs resolve to a *loaded* icon font.
//! - X05-F2 disabled tiles carry disabled semantics with no visual dimming
//!   (pinned here and stated in the widget docs).
//! - X08-F1 the live form-row caption states the field text alignment.
//! - X10-F1 the long inset-grouped footer wraps inside the section
//!   (shared-code handoff until the label shell constrains the text node).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![cfg(all(feature = "runtime-cupertino", feature = "cat-cupertino-containment"))]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::cast_precision_loss
)]

use std::time::Duration;

use bevy::asset::{AssetId, AssetPlugin, AssetServer, Assets};
use bevy::camera::visibility::VisibilityPlugin;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::input::InputPlugin;
use bevy::prelude::*;
use bevy::text::{Font, FontSource, TextFont, TextLayoutInfo, TextPlugin};
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::{InteractionDisabled, UiPlugin};
use bevy::ui_widgets::Activate;
use bevy_ui_cupertino::components::containment::CupertinoAlertDialogState;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoButton, CupertinoContainmentPlugin, CupertinoControlPart,
    CupertinoDialogActionButton, CupertinoFoundationsPlugin, CupertinoIconFontOverride,
    CupertinoIconGlyph, CupertinoListTileRoot, CupertinoListTileText, CupertinoListTileTextRole,
    CupertinoPopupSurfaceRoot, CupertinoSelectionPlugin, CupertinoTextInputsPlugin,
    CupertinoThemeData,
};
use bevy_ui_material::Md3Theme;

use widget_samples::runtime::{SampleContext, SampleEnv};

const ROUTE_DIALOG: &str = "cupertino-cupertinoalertdialog-dialogaction";
const ROUTE_POPUP: &str = "cupertino-cupertinopopupsurface";
const ROUTE_LIST_TILE: &str = "cupertino-cupertinolisttile";
const ROUTE_LIST_SECTION: &str = "cupertino-cupertinolistsection";
const ROUTE_FORM_ROW: &str = "cupertino-cupertinoformrow";
const ROUTE_EXPANSION: &str = "cupertino-cupertinoexpansiontile";
const ROUTE_HAIRLINE: &str = "cupertino-cupertinohairline";

/// Headless app mirroring the sample runtime's relevant plugin shape:
/// real Bevy UI layout, Inter as the default font (as `runtime.rs`
/// installs it), and the Cupertino icon-font override inserted from an
/// async `AssetServer` load (as `runtime.rs` does) so icon tests see the
/// same starting state as the running samples.
fn sample_app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        InputPlugin,
        PickingPlugin,
        InteractionPlugin,
        TextPlugin,
        UiPlugin,
        VisibilityPlugin,
        bevy_ui_foundation::UiFoundationPlugin,
        CupertinoFoundationsPlugin,
        bevy_ui_cupertino::CupertinoActionsPlugin,
        CupertinoContainmentPlugin,
        CupertinoSelectionPlugin,
        CupertinoTextInputsPlugin,
    ));
    app.insert_resource(Assets::<Mesh>::default());
    app.insert_resource(Assets::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>::default());
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));

    // Inter as the ambient/default font, like the sample runtime.
    let inter_bytes = include_bytes!("../../../assets/fonts/Inter-Variable.ttf").to_vec();
    let _ = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .insert(AssetId::default(), Font::from_bytes(inter_bytes.clone()));
    let inter = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .add(Font::from_bytes(inter_bytes));
    app.insert_resource(
        bevy_ui_cupertino::CupertinoFontRegistry::new().with_system_fonts(inter.clone(), inter),
    );
    if app.world().get_resource::<CupertinoThemeData>().is_none() {
        app.insert_resource(CupertinoThemeData::default());
    }
    // The runtime's async icon-font load. In this test binary the file
    // does not resolve under `assets/`, so the handle stays unloaded
    // unless the sample replaces it with a synchronously available font.
    let icons = app
        .world()
        .resource::<AssetServer>()
        .load::<Font>("fonts/CupertinoIcons.ttf");
    app.insert_resource(CupertinoIconFontOverride(icons));
    app.update();
    app
}

/// Spawns `route` under a 960 dp root and flushes commands.
fn spawn_sample(app: &mut App, route: &str) -> Entity {
    let theme = app
        .world()
        .get_resource::<CupertinoThemeData>()
        .cloned()
        .unwrap_or_default();
    let md3_theme = Md3Theme::default();
    let env = SampleEnv::default();
    let root = {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(960.0),
                height: Val::Px(1200.0),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .id();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            md3_theme: &md3_theme,
            cupertino_theme: &theme,
        };
        assert!(
            widget_samples::samples::spawn(route, &mut cx),
            "unknown sample route {route}"
        );
        root
    };
    app.world_mut().flush();
    root
}

fn run_frames(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn ancestors(app: &App, mut entity: Entity) -> Vec<Entity> {
    let mut out = Vec::new();
    while let Some(parent) = app
        .world()
        .entity(entity)
        .get::<ChildOf>()
        .map(ChildOf::parent)
    {
        out.push(parent);
        entity = parent;
    }
    out
}

fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let mut out = vec![root];
    let mut index = 0;
    while index < out.len() {
        let entity = out[index];
        index += 1;
        if let Some(children) = app.world().entity(entity).get::<Children>() {
            for child in children.iter() {
                out.push(child);
            }
        }
    }
    out
}

/// Every entity whose `Text` equals `label` exactly.
fn text_entities(app: &mut App, label: &str) -> Vec<Entity> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Text)>();
    query
        .iter(world)
        .filter(|(_, text)| text.0 == label)
        .map(|(entity, _)| entity)
        .collect()
}

/// The first entity whose `Text` starts with `prefix`.
fn text_entity_with_prefix(app: &mut App, prefix: &str) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Text)>();
    let found = query
        .iter(world)
        .find(|(_, text)| text.0.starts_with(prefix))
        .map(|(entity, _)| entity);
    found.unwrap_or_else(|| panic!("no text starting with {prefix:?}"))
}

fn text_of(app: &App, entity: Entity) -> String {
    app.world()
        .entity(entity)
        .get::<Text>()
        .map(|text| text.0.clone())
        .unwrap_or_default()
}

fn srgb_rgba(color: Color) -> (f32, f32, f32, f32) {
    let c = color.to_srgba();
    (c.red, c.green, c.blue, c.alpha)
}

fn luminance(rgb: (f32, f32, f32)) -> f32 {
    let lin = |channel: f32| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(rgb.0) + 0.7152 * lin(rgb.1) + 0.0722 * lin(rgb.2)
}

/// WCAG contrast of `fg` (alpha-blended) over an opaque `bg`.
fn contrast_over(fg: Color, bg: Color) -> f32 {
    let (fr, fg_g, fb, fa) = srgb_rgba(fg);
    let (br, bg_g, bb, _) = srgb_rgba(bg);
    let blended = (
        fr * fa + br * (1.0 - fa),
        fg_g * fa + bg_g * (1.0 - fa),
        fb * fa + bb * (1.0 - fa),
    );
    let (l_fg, l_bg) = (luminance(blended), luminance((br, bg_g, bb)));
    let (lighter, darker) = if l_fg >= l_bg {
        (l_fg, l_bg)
    } else {
        (l_bg, l_fg)
    };
    (lighter + 0.05) / (darker + 0.05)
}

fn theme_of(app: &App) -> CupertinoThemeData {
    app.world()
        .get_resource::<CupertinoThemeData>()
        .cloned()
        .unwrap_or_default()
}

/// Logical (unscaled) laid-out size of a text entity.
fn logical_text_size(app: &App, entity: Entity) -> (f32, f32) {
    let layout = app
        .world()
        .entity(entity)
        .get::<TextLayoutInfo>()
        .expect("laid-out text");
    let scale = if layout.scale_factor > 0.0 {
        layout.scale_factor
    } else {
        1.0
    };
    (layout.size.x / scale, layout.size.y / scale)
}

fn font_size_of(app: &App, entity: Entity) -> f32 {
    match app.world().entity(entity).get::<TextFont>() {
        Some(font) => match font.font_size {
            FontSize::Px(size) => size,
            _ => 17.0,
        },
        None => 17.0,
    }
}

/// Asserts that every icon glyph in the app resolves to a font asset that
/// is actually loaded (not merely a handle queued for async load).
fn assert_icon_glyphs_use_loaded_font(app: &mut App, context: &str) {
    let glyphs: Vec<(Entity, FontSource)> = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<(Entity, &TextFont), With<CupertinoIconGlyph>>();
        query
            .iter(world)
            .map(|(entity, font)| (entity, font.font.clone()))
            .collect()
    };
    assert!(
        !glyphs.is_empty(),
        "{context}: expected at least one Cupertino icon glyph"
    );
    let assets = app.world().resource::<Assets<Font>>();
    for (entity, font_source) in &glyphs {
        let loaded = match font_source {
            FontSource::Handle(handle) => assets.get(handle).is_some(),
            _ => false,
        };
        assert!(
            loaded,
            "{context}: icon glyph {entity:?} points at font {font_source:?}, \
             which is not loaded (async CupertinoIcons.ttf still pending) -> tofu"
        );
    }
}

// ---------------------------------------------------------------------------
// B1 — batchwide caption contrast
// ---------------------------------------------------------------------------

#[test]
fn b1_caption_text_meets_wcag_aa_on_card_background() {
    let mut app = sample_app();
    spawn_sample(&mut app, ROUTE_DIALOG);
    run_frames(&mut app, 3);

    let caption = text_entity_with_prefix(&mut app, "Two actions lay out horizontally");
    let fg = app
        .world()
        .entity(caption)
        .get::<TextColor>()
        .expect("caption text colour")
        .0;
    let bg = theme_of(&app)
        .resolved_color(&bevy_ui_cupertino::CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND);
    let ratio = contrast_over(fg, bg);
    assert!(
        ratio >= 4.5,
        "caption contrast {ratio:.2}:1 against its card background is below \
         WCAG AA 4.5:1 for 13 dp explanatory text (fg={fg:?} bg={bg:?})"
    );
}

// ---------------------------------------------------------------------------
// X01-F1 — locked dialog must be closable through its action
// ---------------------------------------------------------------------------

#[test]
fn x01_locked_barrier_dialog_ok_action_dismisses() {
    let mut app = sample_app();
    spawn_sample(&mut app, ROUTE_DIALOG);
    run_frames(&mut app, 3);

    // Activate the "Locked barrier" launcher button.
    let label = text_entities(&mut app, "Locked barrier")
        .into_iter()
        .next()
        .expect("locked barrier launcher label");
    let button = ancestors(&app, label)
        .into_iter()
        .chain([label])
        .find(|entity| app.world().entity(*entity).contains::<CupertinoButton>())
        .expect("launcher button ancestor");
    app.world_mut()
        .trigger(CupertinoActivated { entity: button });
    run_frames(&mut app, 3);

    // Find the presented dialog's OK action button.
    let actions: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<CupertinoDialogActionButton>>();
        query.iter(world).collect()
    };
    let ok_button = actions
        .into_iter()
        .find(|action| {
            descendants(&app, *action)
                .iter()
                .any(|desc| text_of(&app, *desc) == "OK")
        })
        .expect("locked dialog OK action");
    let state_entity = ancestors(&app, ok_button)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .contains::<CupertinoAlertDialogState>()
        })
        .expect("dialog state ancestor of OK");
    assert!(
        app.world()
            .entity(state_entity)
            .get::<CupertinoAlertDialogState>()
            .expect("dialog state")
            .presenting,
        "dialog starts presented"
    );

    app.world_mut().trigger(Activate { entity: ok_button });
    run_frames(&mut app, 3);

    let presenting = app
        .world()
        .get_entity(state_entity)
        .ok()
        .and_then(|entity| entity.get::<CupertinoAlertDialogState>())
        .map(|state| state.presenting);
    assert_ne!(
        presenting,
        Some(true),
        "activating OK on the locked-barrier (barrier_dismissible=false) dialog \
         must start its dismissal; barrier/Escape are blocked, so the action is \
         the only close path and the dialog must not stay presented forever"
    );
}

// ---------------------------------------------------------------------------
// X04-F1 / X10-F2 — segmented labels must stay on one line (shared handoff)
// ---------------------------------------------------------------------------

fn assert_segment_single_line(app: &mut App, label: &str, context: &str) {
    // The label text now lives on the segment's centred label child;
    // its laid-out height is the segment's single-line check.
    let segment = text_entities(app, label)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<bevy::ecs::hierarchy::ChildOf>()
                .is_some_and(|parent| {
                    matches!(
                        app.world()
                            .entity(parent.parent())
                            .get::<CupertinoControlPart>(),
                        Some(CupertinoControlPart::Segment(_))
                    )
                })
        })
        .unwrap_or_else(|| panic!("{context}: segment {label:?} not found"));
    let (_, height) = logical_text_size(app, segment);
    let font_size = font_size_of(app, segment);
    assert!(
        height <= font_size * 1.6,
        "{context}: segment {label:?} wraps to multiple lines \
         (laid-out height {height:.1} at font size {font_size:.1}); \
         segments must be single-line at standard control height"
    );
}

#[test]
fn x04_segmented_unpainted_clip_label_stays_single_line() {
    let mut app = sample_app();
    spawn_sample(&mut app, ROUTE_POPUP);
    run_frames(&mut app, 12);
    assert_segment_single_line(&mut app, "Unpainted clip", "X04-F1");
}

#[test]
fn x10_segmented_physical_pixel_label_stays_single_line() {
    let mut app = sample_app();
    spawn_sample(&mut app, ROUTE_HAIRLINE);
    run_frames(&mut app, 12);
    assert_segment_single_line(&mut app, "Physical pixel", "X10-F2");
}

// ---------------------------------------------------------------------------
// X04-F2 — unpainted variant label readable on indigo
// ---------------------------------------------------------------------------

#[test]
fn x04_unpainted_variant_label_is_readable_on_indigo() {
    let mut app = sample_app();
    spawn_sample(&mut app, ROUTE_POPUP);
    run_frames(&mut app, 3);

    let label = text_entities(&mut app, "Unpainted clip")
        .into_iter()
        .find(|entity| {
            ancestors(&app, *entity).iter().any(|ancestor| {
                app.world()
                    .entity(*ancestor)
                    .get::<CupertinoPopupSurfaceRoot>()
                    .is_some_and(|surface| !surface.surface_painted)
            })
        })
        .expect("unpainted variant cell label");
    let fg = app
        .world()
        .entity(label)
        .get::<TextColor>()
        .expect("variant label colour")
        .0;
    let bg = theme_of(&app).resolved_color(&bevy_ui_cupertino::CupertinoColors::SYSTEM_INDIGO);
    let ratio = contrast_over(fg, bg);
    assert!(
        ratio >= 4.5,
        "unpainted-clip variant label contrast {ratio:.2}:1 on indigo is \
         below WCAG AA 4.5:1 (fg={fg:?} bg={bg:?}); a transparent surface \
         over a dark stage needs a light label"
    );
}

// ---------------------------------------------------------------------------
// X05-F1 / X06-F1 / X09-F1 — icon glyphs must use a loaded icon font
// ---------------------------------------------------------------------------

#[test]
fn x05_list_tile_icons_use_loaded_icon_font() {
    let mut app = sample_app();
    spawn_sample(&mut app, ROUTE_LIST_TILE);
    run_frames(&mut app, 6);
    assert_icon_glyphs_use_loaded_font(&mut app, "X05-F1");
}

#[test]
fn x06_list_section_icons_use_loaded_icon_font() {
    let mut app = sample_app();
    spawn_sample(&mut app, ROUTE_LIST_SECTION);
    run_frames(&mut app, 6);
    assert_icon_glyphs_use_loaded_font(&mut app, "X06-F1");
}

#[test]
fn x09_expansion_chevrons_use_loaded_icon_font() {
    let mut app = sample_app();
    spawn_sample(&mut app, ROUTE_EXPANSION);
    run_frames(&mut app, 6);
    assert_icon_glyphs_use_loaded_font(&mut app, "X09-F1");
}

// ---------------------------------------------------------------------------
// X05-F2 — disabled tiles: semantics only, no visual dimming (doc contract)
// ---------------------------------------------------------------------------

#[test]
fn x05_disabled_tiles_carry_semantics_without_visual_dimming() {
    let mut app = sample_app();
    spawn_sample(&mut app, ROUTE_LIST_TILE);
    run_frames(&mut app, 3);

    // Title colour of an enabled tile (reference).
    let enabled_title = {
        let wifi = text_entities(&mut app, "Wi-Fi")
            .into_iter()
            .next()
            .expect("Wi-Fi tile label");
        app.world()
            .entity(wifi)
            .get::<TextColor>()
            .expect("enabled title colour")
            .0
    };

    let disabled: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &CupertinoListTileRoot)>();
        query
            .iter(world)
            .filter(|(_, root)| !root.enabled)
            .map(|(entity, _)| entity)
            .collect()
    };
    assert_eq!(
        disabled.len(),
        2,
        "expected the two disabled demo tiles (Airplane Mode, Restrictions)"
    );
    for tile in &disabled {
        assert!(
            app.world().entity(*tile).contains::<InteractionDisabled>(),
            "disabled tile {tile:?} must carry InteractionDisabled semantics"
        );
        let title = descendants(&app, *tile)
            .into_iter()
            .find(|desc| {
                app.world()
                    .entity(*desc)
                    .get::<CupertinoListTileText>()
                    .is_some_and(|marker| marker.role == CupertinoListTileTextRole::Title)
            })
            .expect("disabled tile title");
        let colour = app
            .world()
            .entity(title)
            .get::<TextColor>()
            .expect("disabled title colour")
            .0;
        assert_eq!(
            colour, enabled_title,
            "pinned current spec: enabled(false) changes semantics/interaction \
             only and does not dim the title (Flutter parity); the docs must \
             state this explicitly"
        );
    }

    let doc = include_str!("../../../docs/src/cupertino/cupertinolisttile.md");
    assert!(
        doc.contains("no visual dimming"),
        "cupertinolisttile.md must state that disabled tiles get no visual \
         dimming (semantics/interaction only)"
    );
}

// ---------------------------------------------------------------------------
// X08-F1 — live form-row caption must state the field text alignment
// ---------------------------------------------------------------------------

#[test]
fn x08_live_form_row_caption_clarifies_field_text_alignment() {
    let mut app = sample_app();
    spawn_sample(&mut app, ROUTE_FORM_ROW);
    run_frames(&mut app, 3);

    let caption_entity = text_entity_with_prefix(&mut app, "The row provides the prefix");
    let caption = text_of(&app, caption_entity);
    assert!(
        caption.contains("start-aligned"),
        "the live-row caption must clarify that the expanding text field's \
         text stays start-aligned inside the end-aligned slot; caption was: \
         {caption:?}"
    );

    let doc = include_str!("../../../docs/src/cupertino/cupertinoformrow.md");
    assert!(
        doc.contains("start-aligned"),
        "cupertinoformrow.md must clarify the child-slot vs field-text alignment"
    );
}

// ---------------------------------------------------------------------------
// X10-F1 — long inset footer must wrap inside the section (shared handoff)
// ---------------------------------------------------------------------------

#[test]
fn x10_inset_footer_wraps_inside_section() {
    let mut app = sample_app();
    spawn_sample(&mut app, ROUTE_HAIRLINE);
    run_frames(&mut app, 12);

    let footer = text_entity_with_prefix(&mut app, "Rows here are real CupertinoListTile");
    let (width, height) = logical_text_size(&app, footer);
    let font_size = font_size_of(&app, footer);
    assert!(
        width > 0.0 && height > 0.0,
        "footer text must be laid out (width={width:.1} height={height:.1})"
    );
    assert!(
        width < 1000.0,
        "X10-F1: footer laid out {width:.1} dp wide inside a 960 dp page; it \
         must wrap within the section's padded width instead of running off \
         the right edge"
    );
    assert!(
        height > font_size * 1.6,
        "X10-F1: footer must wrap onto multiple lines (height {height:.1} at \
         font size {font_size:.1})"
    );
}

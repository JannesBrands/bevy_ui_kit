//! Audit regression tests for foundation/display samples (Batch 05 + 06).
//!
//! Run (headless, no GPU/X11 needed):
//! `cargo test -p widget_samples --no-default-features --features cat-foundation-display --test audit_foundation_display -- --nocapture`
//!
//! Each test spawns the real sample route in a headless Bevy app with the
//! real `UiPlugin` layout pass and asserts on ECS state (text content,
//! component values, computed layout geometry).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::asset::{AssetId, AssetPlugin, Assets, Handle};
use bevy::ecs::hierarchy::Children;
use bevy::input::InputPlugin;
use bevy::math::Vec2;
use bevy::picking::{InteractionPlugin, PickingPlugin};
use bevy::prelude::*;
use bevy::text::{Font, TextBackgroundColor, TextColor, TextFont, TextLayout};
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::CornerRadius;
use bevy::ui::widget::ImageNode;
use bevy_ui_foundation::GestureActivated;
use bevy_ui_foundation::SelectableTextState;
use widget_samples::runtime::{SampleContext, SampleEnv};

const INTER_FONT: &[u8] = include_bytes!("../../../assets/fonts/Inter-Variable.ttf");

fn spawn_sample(route: &str) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        InputPlugin,
        PickingPlugin,
        InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy_ui_foundation::UiFoundationPlugin,
    ));
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    #[cfg(feature = "runtime-material")]
    app.insert_resource(bevy_ui_material::Md3Theme::default());
    #[cfg(feature = "runtime-cupertino")]
    app.insert_resource(bevy_ui_cupertino::CupertinoThemeData::default());
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    let _ = app
        .world_mut()
        .resource_mut::<Assets<Font>>()
        .insert(AssetId::default(), Font::from_bytes(INTER_FONT.to_vec()));
    app.insert_resource(SampleEnv::default());
    let route = route.to_owned();
    app.add_systems(
        Startup,
        move |mut commands: Commands,
              env: Res<SampleEnv>,
              #[cfg(feature = "runtime-material")] md3: Option<Res<bevy_ui_material::Md3Theme>>,
              #[cfg(feature = "runtime-cupertino")] cupertino: Option<
            Res<bevy_ui_cupertino::CupertinoThemeData>,
        >| {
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
                #[cfg(feature = "runtime-material")]
                md3_theme: md3.as_deref().expect("Md3Theme"),
                #[cfg(feature = "runtime-cupertino")]
                cupertino_theme: cupertino.as_deref().expect("CupertinoThemeData"),
            };
            let spawned = widget_samples::samples::spawn(&route, &mut cx);
            assert!(spawned, "route {route} should spawn");
        },
    );
    for _ in 0..8 {
        app.update();
    }
    app
}

fn all_texts(app: &mut App) -> Vec<(Entity, String)> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Text)>();
    let world = &*world;
    query.iter(world).map(|(e, t)| (e, t.0.clone())).collect()
}

fn find_text(app: &mut App, needle: &str) -> Entity {
    all_texts(app)
        .into_iter()
        .find(|(_, t)| t == needle)
        .map(|(e, _)| e)
        .unwrap_or_else(|| {
            panic!(
                "text {needle:?} not found; texts: {:?}",
                all_texts(app)
                    .iter()
                    .map(|(_, t)| t.clone())
                    .collect::<Vec<_>>()
            )
        })
}

fn find_text_containing(app: &mut App, needle: &str) -> Entity {
    all_texts(app)
        .into_iter()
        .find(|(_, t)| t.contains(needle))
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("text containing {needle:?} not found"))
}

fn text_of(app: &App, entity: Entity) -> String {
    app.world()
        .get::<Text>(entity)
        .map(|t| t.0.clone())
        .unwrap_or_default()
}

fn parent_of(app: &App, entity: Entity) -> Entity {
    app.world()
        .get::<ChildOf>(entity)
        .expect("entity has ChildOf")
        .0
}

fn children_of(app: &App, entity: Entity) -> Vec<Entity> {
    app.world()
        .get::<Children>(entity)
        .map_or_else(Vec::new, |c| c.iter().collect())
}

fn descendants(app: &mut App, root: Entity) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(e) = stack.pop() {
        for child in children_of(app, e) {
            out.push(child);
            stack.push(child);
        }
    }
    out
}

fn button_for(app: &mut App, label: &str) -> Entity {
    // Buttons are InkWell surfaces whose child carries the label text.
    let label_entity = find_text(app, label);
    let btn = parent_of(app, label_entity);
    // The label may be nested one more level in some builders; walk up
    // until the parent is not itself a label-carrying text node parent is
    // unnecessary: the immediate parent spawned by `button()` holds it.
    btn
}

fn click(app: &mut App, entity: Entity) {
    app.world_mut().trigger(GestureActivated { entity });
    app.world_mut().flush();
    for _ in 0..3 {
        app.update();
    }
}

fn computed_size(app: &App, entity: Entity) -> Vec2 {
    let computed = app
        .world()
        .entity(entity)
        .get::<ComputedNode>()
        .expect("ComputedNode");
    computed.size() * computed.inverse_scale_factor()
}

fn global_centre(app: &App, entity: Entity) -> Vec2 {
    let world = app.world();
    let t = world
        .entity(entity)
        .get::<UiGlobalTransform>()
        .expect("UiGlobalTransform")
        .translation;
    let computed = world
        .entity(entity)
        .get::<ComputedNode>()
        .expect("ComputedNode");
    Vec2::new(t.x, t.y) * computed.inverse_scale_factor()
}

fn global_left(app: &App, entity: Entity) -> f32 {
    global_centre(app, entity).x - computed_size(app, entity).x / 2.0
}

// ---------------------------------------------------------------------------
// FND-D02 B1/B2: RichText status + reversible toggles
// ---------------------------------------------------------------------------

fn span_styles(app: &mut App) -> Vec<(String, FontWeight, Color, Option<Color>)> {
    let root = find_text(app, "Read ");
    let mut out = Vec::new();
    for e in descendants(app, root) {
        let span_text = app
            .world()
            .get::<Text>(e)
            .map(|t| t.0.clone())
            .or_else(|| app.world().get::<TextSpan>(e).map(|s| s.0.clone()));
        if let Some(text) = span_text {
            let weight = app
                .world()
                .get::<TextFont>(e)
                .map(|f| f.weight)
                .unwrap_or(FontWeight::NORMAL);
            let color = app
                .world()
                .get::<TextColor>(e)
                .map_or(Color::WHITE, |c| c.0);
            let bg = app.world().get::<TextBackgroundColor>(e).map(|b| b.0);
            out.push((text, weight, color, bg));
        }
    }
    out
}

#[test]
fn f02_rich_status_reflects_authored_styles() {
    let mut app = spawn_sample("foundation-uitextspan-richtext");
    let styles = span_styles(&mut app);
    eprintln!("all texts: {:?}", all_texts(&mut app));
    eprintln!("initial span styles: {styles:?}");
    // Authored design: one span bold, one highlighted.
    assert!(
        styles.iter().any(|(_, w, _, _)| *w == FontWeight::BOLD),
        "authored bold span present: {styles:?}"
    );
    assert!(
        styles.iter().any(|(_, _, _, bg)| bg.is_some()),
        "authored highlighted span present: {styles:?}"
    );
    let status = all_texts(&mut app)
        .into_iter()
        .map(|(_, t)| t)
        .find(|t| t.starts_with("bold spans:"))
        .expect("rich status line");
    eprintln!("status: {status}");
    assert!(
        !status.contains("bold spans: off"),
        "status must not deny the authored bold span: {status}"
    );
    assert!(
        !status.contains("highlight: off"),
        "status must not deny the authored highlight: {status}"
    );
}

#[test]
fn f02_rich_toggles_restore_authored_styles() {
    let mut app = spawn_sample("foundation-uitextspan-richtext");
    let initial = span_styles(&mut app);
    eprintln!("initial: {initial:?}");

    let bold_btn = button_for(&mut app, "Bold spans");
    click(&mut app, bold_btn);
    click(&mut app, bold_btn);
    let after_bold = span_styles(&mut app);
    assert_eq!(
        after_bold, initial,
        "toggling Bold spans twice must restore the authored per-span weights"
    );

    let hl_btn = button_for(&mut app, "Highlight");
    click(&mut app, hl_btn);
    click(&mut app, hl_btn);
    let after_hl = span_styles(&mut app);
    assert_eq!(
        after_hl, initial,
        "toggling Highlight twice must restore authored backgrounds"
    );

    let palette_btn = button_for(&mut app, "Palette");
    for _ in 0..4 {
        click(&mut app, palette_btn);
    }
    let after_palette = span_styles(&mut app);
    assert_eq!(
        after_palette, initial,
        "cycling Palette back to start must restore authored span colors"
    );
}

// ---------------------------------------------------------------------------
// FND-D03 B3/B4: SelectableText initial selection + phrase boundary
// ---------------------------------------------------------------------------

fn selectable_state(app: &mut App) -> (Entity, SelectableTextState) {
    let world = app.world_mut();
    let mut query =
        world.query_filtered::<(Entity, &SelectableTextState), With<SelectableTextState>>();
    let world = &*world;
    let found: Vec<(Entity, SelectableTextState)> =
        query.iter(world).map(|(e, s)| (e, s.clone())).collect();
    found
        .into_iter()
        .max_by_key(|(_, s)| s.grapheme_len())
        .expect("a SelectableTextState")
}

#[test]
fn f03_selectable_initial_selection_present() {
    let mut app = spawn_sample("foundation-uiselectabletext-selectionhandle");
    let (_, state) = selectable_state(&mut app);
    eprintln!("initial selection: {:?}", state.selection_range());
    assert!(
        state.selection_range().is_some(),
        "initial state should demonstrate a selection (handles/toolbar), got none"
    );
    let status = all_texts(&mut app)
        .into_iter()
        .map(|(_, t)| t)
        .find(|t| t.starts_with("selection "))
        .expect("selectable status line");
    assert!(
        status.contains("0.."),
        "status should report the initial selection range: {status}"
    );
}

#[test]
fn f03_select_phrase_ends_at_word_boundary() {
    let mut app = spawn_sample("foundation-uiselectabletext-selectionhandle");
    let btn = button_for(&mut app, "Select phrase");
    click(&mut app, btn);
    let (_, state) = selectable_state(&mut app);
    let selected = state.selected_text().to_owned();
    eprintln!(
        "phrase selection: {:?} {:?}",
        state.selection_range(),
        selected
    );
    assert_eq!(
        selected, "Drag across this",
        "Select phrase must end at a word boundary, not mid-word: {selected:?}"
    );
}

// ---------------------------------------------------------------------------
// FND-D05 B5/B6/B7: TextScaler status, specimen alignment, orphan unit
// ---------------------------------------------------------------------------

#[test]
fn f05_textscaler_status_reports_initial_factor() {
    let mut app = spawn_sample("foundation-textscaler");
    let status = all_texts(&mut app)
        .into_iter()
        .map(|(_, t)| t)
        .find(|t| t.contains("raw") || t.contains("Move the factor"))
        .expect("scaler status");
    eprintln!("status: {status}");
    assert!(
        status.contains("raw 1.40") && status.contains("clamped 1.25"),
        "initial status must report raw/linear/clamped factors (1.40 starts): {status}"
    );
}

#[test]
fn f05_specimen_row_aligns_start() {
    let mut app = spawn_sample("foundation-textscaler");
    let linear_title = find_text(&mut app, "Linear subtree");
    let card = parent_of(&mut app, linear_title);
    let row = parent_of(&mut app, card);
    let node = app.world().entity(row).get::<Node>().expect("row Node");
    eprintln!("specimen row align_items: {:?}", node.align_items);
    assert_eq!(
        node.align_items,
        AlignItems::FlexStart,
        "specimen cards must share a common top edge (FlexStart), not be vertically centred"
    );
}

#[test]
fn f05_override_unit_not_split() {
    let mut app = spawn_sample("foundation-textscaler");
    let entity = all_texts(&mut app)
        .into_iter()
        .find(|(_, t)| t.contains("NoScaling override stays"))
        .map(|(e, _)| e)
        .expect("override text");
    let text = text_of(&mut app, entity);
    eprintln!("override text: {text:?}");
    assert!(
        text.contains("12\u{a0}px"),
        "number and unit must be kept together with a non-breaking space: {text:?}"
    );
    let _ = entity;
}

// ---------------------------------------------------------------------------
// FND-D07 B8: refresh glyph in gallery
// ---------------------------------------------------------------------------

#[test]
fn f07_icon_gallery_shows_refresh() {
    let mut app = spawn_sample("foundation-uiicon-uiiconregistry");
    let has_tile = all_texts(&mut app).iter().any(|(_, t)| t == "refresh");
    assert!(
        has_tile,
        "gallery must show a `refresh` tile matching the caption"
    );
}

// ---------------------------------------------------------------------------
// FND-D08 B9/B10: asymmetric image + full-width frame
// ---------------------------------------------------------------------------

#[test]
fn f08_image_asset_asymmetric_both_axes() {
    let mut app = spawn_sample("foundation-uiimage-uiimagefit");
    let (entity, handle) = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<(Entity, &ImageNode), With<ImageNode>>();
        let world = &*world;
        let (entity, node) = query
            .iter(world)
            .next()
            .expect("an ImageNode in the sample");
        (entity, node.image.clone())
    };
    let assets = app.world().resource::<Assets<Image>>();
    let image = assets
        .get(&handle)
        .unwrap_or_else(|| panic!("image asset for {entity:?} must resolve to procedural pixels"));
    let data = image.data.as_ref().expect("image has pixel data");
    let size = image.texture_descriptor.size;
    let (w, h) = (size.width as usize, size.height as usize);
    let px = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * w + x) * 4;
        [data[i], data[i + 1], data[i + 2], data[i + 3]]
    };
    eprintln!(
        "corners TL={:?} TR={:?} BL={:?} BR={:?}",
        px(0, 0),
        px(w - 1, 0),
        px(0, h - 1),
        px(w - 1, h - 1)
    );
    assert_ne!(
        px(0, 0),
        px(w - 1, 0),
        "flip X must be visible: left and right edges must differ"
    );
    assert_ne!(
        px(0, 0),
        px(0, h - 1),
        "flip Y must be visible: top and bottom edges must differ"
    );
}

#[test]
fn f08_preview_frame_fills_card_width() {
    let mut app = spawn_sample("foundation-uiimage-uiimagefit");
    let image_entity = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<ImageNode>>();
        let world = &*world;
        query.iter(world).next().expect("image entity")
    };
    let frame = parent_of(&mut app, image_entity);
    let width = computed_size(&mut app, frame).x;
    eprintln!("frame computed width: {width}");
    assert!(
        width >= 700.0,
        "preview frame should fill the 760px card width, got {width}px"
    );
}

// ---------------------------------------------------------------------------
// FND-D09 B12: placeholder status below controls
// ---------------------------------------------------------------------------

#[test]
fn f09_placeholder_status_below_controls() {
    let mut app = spawn_sample("foundation-placeholder");
    let status = all_texts(&mut app)
        .into_iter()
        .find(|(_, t)| t.starts_with("fallback "))
        .map(|(e, _)| e)
        .expect("placeholder status");
    let card = parent_of(&mut app, status);
    let size_btn = button_for(&mut app, "Size");
    let controls = parent_of(&mut app, size_btn);
    let kids = children_of(&mut app, card);
    let status_idx = kids
        .iter()
        .position(|e| *e == status)
        .expect("status in card");
    let controls_idx = kids
        .iter()
        .position(|e| *e == controls)
        .expect("controls in card");
    eprintln!("card children: status@{status_idx} controls@{controls_idx}");
    assert!(
        status_idx > controls_idx,
        "status line must sit below the controls like sibling samples"
    );
}

// ---------------------------------------------------------------------------
// FND-D13/D14: clip label centering + ClipOval scissor caption
// ---------------------------------------------------------------------------

fn label_centre_offset(app: &mut App, label: &str) -> f32 {
    let text_entity = find_text(app, label);
    let container = parent_of(app, text_entity);
    let clip = parent_of(app, container);
    let text_centre = global_centre(app, text_entity);
    let clip_centre = global_centre(app, clip);
    (text_centre.y - clip_centre.y).abs()
}

#[test]
fn f13_cliprrect_label_centered_in_clip() {
    let mut app = spawn_sample("foundation-cliprrect");
    let offset = label_centre_offset(&mut app, "Rounded clip content");
    eprintln!("cliprrect label vertical offset: {offset}");
    assert!(
        offset < 2.0,
        "label must be vertically centred in the clip, offset {offset}px"
    );
}

#[test]
fn f14_clipoval_label_centered_in_clip() {
    let mut app = spawn_sample("foundation-clipoval");
    let offset = label_centre_offset(&mut app, "Overflowing child");
    eprintln!("clipoval label vertical offset: {offset}");
    assert!(
        offset < 2.0,
        "label must be vertically centred in the clip, offset {offset}px"
    );
}

#[test]
fn f14_clipoval_caption_notes_rectangular_scissor() {
    let mut app = spawn_sample("foundation-clipoval");
    let texts = all_texts(&mut app);
    let ok = texts
        .iter()
        .any(|(_, t)| t.contains("rectangular") && t.contains("scissor"));
    assert!(
        ok,
        "sample must caption the documented rectangular-scissor limitation; texts: {:?}",
        texts.iter().map(|(_, t)| t.clone()).collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------------
// FND-D15 B16/B17: backdrop stripes + surface text
// ---------------------------------------------------------------------------

#[test]
fn f15_backdrop_stripes_share_stage_width() {
    let mut app = spawn_sample("foundation-uibackdropfilter");
    let stripe_colors = [
        Color::srgb(0.36, 0.56, 0.96),
        Color::srgb(0.92, 0.55, 0.30),
        Color::srgb(0.32, 0.76, 0.52),
        Color::srgb(0.66, 0.46, 0.92),
        Color::srgb(0.82, 0.36, 0.65),
    ];
    let entities: Vec<Entity> = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<(Entity, &BackgroundColor), With<BackgroundColor>>();
        let world = &*world;
        query
            .iter(world)
            .filter(|(_, bg)| {
                stripe_colors
                    .iter()
                    .any(|c| c.to_srgba() == bg.0.to_srgba())
            })
            .map(|(e, _)| e)
            .collect()
    };
    assert_eq!(entities.len(), 5, "five backdrop stripes");
    let widths: Vec<f32> = entities
        .iter()
        .map(|e| computed_size(&mut app, *e).x)
        .collect();
    eprintln!("stripe widths: {widths:?}");
    let total: f32 = widths.iter().sum();
    // Stage is 720 px; each stripe should be ~144 px, not 720 px apiece.
    for w in &widths {
        assert!(
            *w > 100.0 && *w < 200.0,
            "each stripe should be about a fifth of the stage, got widths {widths:?}"
        );
    }
    assert!(
        (total - 720.0).abs() < 5.0,
        "stripes sum to stage width, got {total}"
    );
    // Outer corners of the first/last stripe honour the stage rounding.
    let first = entities[0];
    let last = entities[4];
    let first_node = app
        .world()
        .entity(first)
        .get::<Node>()
        .expect("stripe Node");
    let last_node = app.world().entity(last).get::<Node>().expect("stripe Node");
    eprintln!(
        "first radius top_left={:?} bottom_left={:?}; last top_right={:?} bottom_right={:?}",
        first_node.border_radius.top_left,
        first_node.border_radius.bottom_left,
        last_node.border_radius.top_right,
        last_node.border_radius.bottom_right
    );
    let expected: CornerRadius = Val::Px(14.0).into();
    assert_eq!(first_node.border_radius.top_left, expected);
    assert_eq!(first_node.border_radius.bottom_left, expected);
    assert_eq!(last_node.border_radius.top_right, expected);
    assert_eq!(last_node.border_radius.bottom_right, expected);
}

#[test]
fn f15_backdrop_surface_text_not_full_width_left() {
    let mut app = spawn_sample("foundation-uibackdropfilter");
    let text_entity = find_text_containing(&mut app, "UiBackdropFilter surface");
    let surface = parent_of(&mut app, text_entity);
    let text_width = computed_size(&mut app, text_entity).x;
    let surface_width = computed_size(&mut app, surface).x;
    let justify = app
        .world()
        .entity(text_entity)
        .get::<TextLayout>()
        .map(|l| l.justify);
    eprintln!("text width {text_width} surface width {surface_width} justify {justify:?}");
    assert!(
        text_width < surface_width - 1.0,
        "surface text must shrink-wrap (not w_full) so centring can apply; text {text_width} surface {surface_width}"
    );
    assert_eq!(
        justify,
        Some(Justify::Center),
        "surface text should be centre-aligned within the surface"
    );
}

// ---------------------------------------------------------------------------
// FND-D18: caret aligned with text origin
// ---------------------------------------------------------------------------

#[test]
fn f18_caret_aligned_with_text_origin() {
    let mut app = spawn_sample("foundation-text-layout-metrics");
    let text_entity = all_texts(&mut app)
        .into_iter()
        .find(|(_, t)| t.starts_with("Layout metrics snapshot"))
        .map(|(e, _)| e)
        .expect("metrics paragraph");
    // Caret: absolute 2px-wide node with the accent2 background.
    let caret_color = Color::srgb(0.92, 0.55, 0.30);
    let caret = {
        let world = app.world_mut();
        let mut query =
            world.query_filtered::<(Entity, &BackgroundColor, &Node), With<BackgroundColor>>();
        let world = &*world;
        query
            .iter(world)
            .find(|(_, bg, node)| {
                bg.0.to_srgba() == caret_color.to_srgba()
                    && node.width == Val::Px(2.0)
                    && node.position_type == PositionType::Absolute
            })
            .map(|(e, _, _)| e)
            .expect("caret entity")
    };
    let diff = global_left(&mut app, caret) - global_left(&mut app, text_entity);
    eprintln!("caret left - text left: {diff} (caret centre-left offset)");
    assert!(
        diff.abs() < 1.5,
        "caret at grapheme 0 must sit at the text origin (offset {diff}px)"
    );
}

#[allow(dead_code)]
fn _unused(_: Handle<Font>) {}

//! Audit regression tests for batches 01-04 (foundation Layout samples
//! FND-L01..FND-L45).
//!
//! Each test spawns the real sample route headlessly with Bevy's real
//! `UiPlugin` layout (the foundation `test_app_with_ui` recipe) plus the
//! bundled Inter font at the default font asset id (the sample runtime
//! recipe), settles several frames so PostLayout runtime passes land,
//! and asserts the geometry/label the sample docs promise.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

use std::time::Duration;

use bevy::app::App;
use bevy::asset::{AssetApp as _, AssetId};
use bevy::ecs::entity::Entity;
use bevy::prelude::*;
use bevy::text::Font;
use bevy::text::TextColor;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::{ComputedNode, PositionType, UiGlobalTransform, UiTransform};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    AspectRatioNode, ConstrainedBoxNode, ConstraintsTransformBoxNode, CustomMultiChildLayoutNode,
    DisplayFeatureSubScreenNode, FittedBoxNode, FlowNode, GestureActivated, IntrinsicAxis,
    IntrinsicNode, LimitedBoxNode, OverflowBoxNode, SizedBoxNode, StackNode, TickerModeNode,
    UnconstrainedBoxNode,
};
use widget_samples::runtime::{SampleContext, SampleEnv};

fn settle(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn spawn_sample(route: &str) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        bevy::input::InputPlugin,
        PickingPlugin,
        InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        UiFoundationPlugin,
    ));
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    // Same default-font replacement as `widget_samples::runtime::run`:
    // Bevy's bundled default font lacks the glyphs these samples use.
    let _ = app.world_mut().resource_mut::<Assets<Font>>().insert(
        AssetId::default(),
        Font::from_bytes(include_bytes!("../../../assets/fonts/Inter-Variable.ttf").to_vec()),
    );

    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(960.0),
            height: Val::Px(1200.0),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .id();
    let env = SampleEnv::default();
    #[cfg(feature = "runtime-material")]
    let md3_theme = bevy_ui_material::Md3Theme::default();
    #[cfg(feature = "runtime-cupertino")]
    let cupertino_theme = bevy_ui_cupertino::CupertinoThemeData::default();
    {
        let mut commands = app.world_mut().commands();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent,
            env: &env,
            #[cfg(feature = "runtime-material")]
            md3_theme: &md3_theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &cupertino_theme,
        };
        let spawned = widget_samples::samples::spawn(route, &mut cx);
        assert!(spawned, "route {route} did not spawn");
    }
    app.world_mut().flush();
    settle(&mut app, 8);
    app
}

fn children_of(app: &App, entity: Entity) -> Vec<Entity> {
    match app.world().get::<Children>(entity) {
        Some(children) => children.iter().collect(),
        None => Vec::new(),
    }
}

fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let mut result = Vec::new();
    let mut stack: Vec<Entity> = children_of(app, root).into_iter().rev().collect();
    while let Some(entity) = stack.pop() {
        result.push(entity);
        stack.extend(children_of(app, entity).into_iter().rev());
    }
    result
}

fn text_parent(app: &mut App, label: &str) -> Entity {
    let text = find_text(app, label);
    parent_of(app, text)
}

fn parent_of(app: &App, entity: Entity) -> Entity {
    app.world()
        .get::<ChildOf>(entity)
        .unwrap_or_else(|| panic!("entity {entity:?} must have a parent"))
        .0
}

fn ancestors(app: &App, mut entity: Entity) -> Vec<Entity> {
    let mut result = Vec::new();
    while let Some(parent) = app.world().get::<ChildOf>(entity).map(|child| child.0) {
        result.push(parent);
        entity = parent;
    }
    result
}

fn node(app: &App, entity: Entity) -> Node {
    app.world()
        .get::<Node>(entity)
        .unwrap_or_else(|| panic!("entity {entity:?} must have a Node"))
        .clone()
}

fn computed_size(app: &App, entity: Entity) -> Vec2 {
    app.world()
        .entity(entity)
        .get::<ComputedNode>()
        .unwrap_or_else(|| panic!("entity {entity:?} must be laid out"))
        .size()
        * app
            .world()
            .entity(entity)
            .get::<ComputedNode>()
            .expect("laid-out node")
            .inverse_scale_factor()
}

fn global_centre(app: &App, entity: Entity) -> Vec2 {
    let computed = app
        .world()
        .entity(entity)
        .get::<ComputedNode>()
        .expect("laid-out node");
    app.world()
        .entity(entity)
        .get::<UiGlobalTransform>()
        .expect("global transform")
        .to_scale_angle_translation()
        .2
        * computed.inverse_scale_factor()
}

fn top_left(app: &App, entity: Entity, visual_size: Vec2) -> Vec2 {
    global_centre(app, entity) - visual_size * 0.5
}

fn bottom_right(app: &App, entity: Entity, visual_size: Vec2) -> Vec2 {
    global_centre(app, entity) + visual_size * 0.5
}

fn entities_with<C: Component>(app: &mut App) -> Vec<Entity> {
    let mut query = app.world_mut().query_filtered::<Entity, With<C>>();
    query.iter(app.world()).collect()
}

fn single_with<C: Component>(app: &mut App, what: &str) -> Entity {
    let found = entities_with::<C>(app);
    assert_eq!(
        found.len(),
        1,
        "expected exactly one {what} ({}), got {}: {found:?}",
        std::any::type_name::<C>(),
        found.len()
    );
    found[0]
}

fn all_texts(app: &mut App) -> Vec<(Entity, String)> {
    let mut query = app.world_mut().query::<(Entity, &Text)>();
    query
        .iter(app.world())
        .map(|(entity, text)| (entity, text.0.clone()))
        .collect()
}

fn find_text(app: &mut App, needle: &str) -> Entity {
    let all = all_texts(app);
    all.iter()
        .find(|(_, text)| text == needle)
        .map(|(entity, _)| *entity)
        .unwrap_or_else(|| panic!("text {needle:?} not found; texts: {all:?}"))
}

fn find_text_containing(app: &mut App, needle: &str) -> (Entity, String) {
    let all = all_texts(app);
    all.iter()
        .find(|(_, text)| text.contains(needle))
        .cloned()
        .unwrap_or_else(|| panic!("no text containing {needle:?}; texts: {all:?}"))
}

fn trigger_button(app: &mut App, label: &str) {
    let text_entity = find_text(app, label);
    let button = parent_of(app, text_entity);
    app.world_mut().trigger(GestureActivated { entity: button });
    settle(app, 5);
}

fn assert_close(actual: f32, expected: f32, tolerance: f32, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: expected {expected} +/- {tolerance}, got {actual}"
    );
}

fn assert_point_close(actual: Vec2, expected: Vec2, tolerance: f32, what: &str) {
    assert!(
        (actual.x - expected.x).abs() <= tolerance && (actual.y - expected.y).abs() <= tolerance,
        "{what}: expected {expected} +/- {tolerance}, got {actual}"
    );
}

fn ancestor_with<C: Component>(app: &App, entity: Entity, what: &str) -> Entity {
    ancestors(app, entity)
        .into_iter()
        .find(|ancestor| app.world().get::<C>(*ancestor).is_some())
        .unwrap_or_else(|| panic!("{entity:?} must have a {what} ancestor"))
}

fn relative_luminance(color: Color) -> f64 {
    let srgba = color.to_srgba();
    let linear = |channel: f32| {
        let channel = f64::from(channel);
        if channel <= 0.03928 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(srgba.red) + 0.7152 * linear(srgba.green) + 0.0722 * linear(srgba.blue)
}

fn contrast_ratio(foreground: Color, background: Color) -> f64 {
    let (fg, bg) = (
        relative_luminance(foreground),
        relative_luminance(background),
    );
    let (lighter, darker) = if fg >= bg { (fg, bg) } else { (bg, fg) };
    (lighter + 0.05) / (darker + 0.05)
}

fn label_contrast(app: &mut App, label: &str, what: &str) -> f64 {
    let text_entity = find_text(app, label);
    let foreground = app
        .world()
        .get::<TextColor>(text_entity)
        .map(|text_color| text_color.0)
        .expect("label must have a TextColor");
    let card = parent_of(app, text_entity);
    let background = app
        .world()
        .get::<BackgroundColor>(card)
        .map(|color| color.0)
        .unwrap_or_else(|| panic!("{what} card must have a BackgroundColor"));
    contrast_ratio(foreground, background)
}

// ---------------------------------------------------------------------------
// Batch 01
// ---------------------------------------------------------------------------

/// FND-L01/L02 (already correct in content; the audit flagged only the
/// capture artefact): Row starts at the main-axis start with the tiles
/// left-to-right.
#[test]
fn fnd_l01_row_sample_places_tiles_at_start() {
    let mut app = spawn_sample("foundation-row");
    let a = text_parent(&mut app, "A");
    let b = text_parent(&mut app, "B");
    let c = text_parent(&mut app, "C");
    let (ax, bx, cx) = (
        global_centre(&app, a).x,
        global_centre(&app, b).x,
        global_centre(&app, c).x,
    );
    assert!(
        ax < bx && bx < cx,
        "tiles must run left-to-right: {ax}, {bx}, {cx}"
    );
    let row = parent_of(&app, a);
    let a_left = global_centre(&app, a).x - computed_size(&app, a).x * 0.5;
    let row_left = global_centre(&app, row).x - computed_size(&app, row).x * 0.5;
    assert_close(
        a_left - row_left,
        6.0,
        2.0,
        "first tile sits at the row start (6px padding)",
    );
}

/// FND-L02: Column starts at the main-axis start with tiles top-to-bottom.
#[test]
fn fnd_l02_column_sample_places_tiles_at_start() {
    let mut app = spawn_sample("foundation-column");
    let top = text_parent(&mut app, "Top");
    let middle = text_parent(&mut app, "Middle");
    let bottom = text_parent(&mut app, "Bottom");
    let (ty, my, by) = (
        global_centre(&app, top).y,
        global_centre(&app, middle).y,
        global_centre(&app, bottom).y,
    );
    assert!(
        ty < my && my < by,
        "tiles must run top-to-bottom: {ty}, {my}, {by}"
    );
}

/// FND-L07: the Stack layer tile appended to the spawned stack must be
/// laid out absolutely at full stack size (stack docs: "Every direct
/// child is laid out absolutely").
#[test]
fn fnd_l07_stack_layer_is_absolute_and_full_size() {
    let mut app = spawn_sample("foundation-stack");
    let tile = text_parent(&mut app, "Stack layer");
    let stack = parent_of(&app, tile);
    assert_eq!(
        node(&app, tile).position_type,
        PositionType::Absolute,
        "stack layer appended after spawn must be absolute"
    );
    assert_point_close(
        computed_size(&app, tile),
        Vec2::new(220.0, 120.0),
        2.0,
        "stack layer fills the 220x120 stack",
    );
    assert_point_close(
        global_centre(&app, tile),
        global_centre(&app, stack),
        2.0,
        "stack layer is centred on the stack",
    );
}

/// FND-L09 (High): the visible IndexedStack page must fill the 220x96
/// stack, not shrink to ~1/3 width as a relative flex child.
#[test]
fn fnd_l09_indexedstack_visible_page_fills_stack() {
    let mut app = spawn_sample("foundation-indexedstack");
    let stack = single_with::<StackNode>(&mut app, "IndexedStack root");
    let marker = app
        .world()
        .get::<StackNode>(stack)
        .expect("stack marker")
        .clone();
    assert!(marker.indexed, "sample root must be indexed");
    let kids = children_of(&app, stack);
    assert_eq!(kids.len(), 3, "three pages expected");
    for kid in &kids {
        assert_eq!(
            node(&app, *kid).position_type,
            PositionType::Absolute,
            "indexed stack pages must be absolute, got {:?} for {kid:?}",
            node(&app, *kid).position_type
        );
        assert_point_close(
            computed_size(&app, *kid),
            Vec2::new(220.0, 96.0),
            2.0,
            "each page keeps the authored 220x96 size",
        );
    }

    // Cycling to page 1 must show page 1 at full size.
    trigger_button(&mut app, "Next page");
    let marker = app
        .world()
        .get::<StackNode>(stack)
        .expect("stack marker after cycle")
        .clone();
    assert_eq!(marker.index, Some(1));
    let page1 = text_parent(&mut app, "Page 1 · index 1");
    assert_point_close(
        computed_size(&app, page1),
        Vec2::new(220.0, 96.0),
        2.0,
        "page 1 fills the stack after cycling",
    );
}

// ---------------------------------------------------------------------------
// Batch 02
// ---------------------------------------------------------------------------

/// FND-L18: SizedBox text must stay centred inside the tight box
/// (sizedbox.md: "while the SizedBox text stays centered inside the
/// tight box"), not be forced to fill the box so its glyphs paint at
/// the top-left corner and straddle the box edge.
#[test]
fn fnd_l18_sizedbox_text_is_centred_not_fill_forced() {
    let mut app = spawn_sample("foundation-sizedbox");
    // The page title is also "SizedBox"; pick the label inside the box.
    let text = all_texts(&mut app)
        .into_iter()
        .filter(|(_, label)| label == "SizedBox")
        .map(|(entity, _)| entity)
        .find(|entity| {
            ancestors(&app, *entity)
                .iter()
                .any(|ancestor| app.world().get::<SizedBoxNode>(*ancestor).is_some())
        })
        .expect("the SizedBox label inside the box must exist");
    let sized_box = ancestor_with::<SizedBoxNode>(&app, text, "SizedBoxNode");
    let box_size = computed_size(&app, sized_box);
    assert_point_close(
        box_size,
        Vec2::new(160.0, 84.0),
        3.0,
        "sized box keeps its authored 160x84 size",
    );
    let text_size = computed_size(&app, text);
    assert!(
        text_size.x < box_size.x - 20.0 && text_size.y < box_size.y - 20.0,
        "text node must not be forced to fill the whole box (text {text_size:?} vs box {box_size:?})"
    );
    assert_point_close(
        global_centre(&app, text),
        global_centre(&app, sized_box),
        3.0,
        "text centre matches the SizedBox centre",
    );
}

/// FND-L19: ConstrainedBox label must sit centred inside the tight
/// 150x48 box instead of filling it and painting at the top-left.
#[test]
fn fnd_l19_constrainedbox_text_is_centred_not_fill_forced() {
    let mut app = spawn_sample("foundation-constrainedbox");
    let text = find_text(&mut app, "Constrained");
    let box_entity = ancestor_with::<ConstrainedBoxNode>(&app, text, "ConstrainedBoxNode");
    let box_size = computed_size(&app, box_entity);
    assert_point_close(
        box_size,
        Vec2::new(150.0, 48.0),
        3.0,
        "constrained box keeps its tight 150x48 size",
    );
    let text_size = computed_size(&app, text);
    assert!(
        text_size.x < box_size.x - 20.0 && text_size.y < box_size.y - 20.0,
        "text node must not be forced to fill the whole box (text {text_size:?} vs box {box_size:?})"
    );
    assert_point_close(
        global_centre(&app, text),
        global_centre(&app, box_entity),
        3.0,
        "text centre matches the ConstrainedBox centre",
    );
}

/// FND-L22: AspectRatio caption must sit centred in the ratio box
/// instead of filling it and painting at the top-left corner.
#[test]
fn fnd_l22_aspectratio_caption_is_centred_not_fill_forced() {
    let mut app = spawn_sample("foundation-aspectratio");
    let text = find_text(&mut app, "2 : 1");
    let box_entity = ancestor_with::<AspectRatioNode>(&app, text, "AspectRatioNode");
    let box_size = computed_size(&app, box_entity);
    assert_point_close(
        box_size,
        Vec2::new(224.0, 112.0),
        3.0,
        "2:1 box in the 280x112 frame is 224x112",
    );
    let text_size = computed_size(&app, text);
    assert!(
        text_size.x < box_size.x - 40.0 && text_size.y < box_size.y - 40.0,
        "caption node must not be forced to fill the whole box (text {text_size:?} vs box {box_size:?})"
    );
    assert_point_close(
        global_centre(&app, text),
        global_centre(&app, box_entity),
        3.0,
        "caption centre matches the AspectRatio box centre",
    );
}

/// FND-L23: in Contain mode the FITTED label must lie completely
/// inside the fixed 180x70 box (fittedbox.md: Contain scales the
/// child so it fits entirely).
#[test]
fn fnd_l23_fittedbox_contain_label_stays_inside_box() {
    let mut app = spawn_sample("foundation-fittedbox");
    let fitted = single_with::<FittedBoxNode>(&mut app, "FittedBox root");
    let box_size = computed_size(&app, fitted);
    assert_point_close(box_size, Vec2::new(180.0, 70.0), 3.0, "fitted box size");

    // The fitted child root sits below an inner pass-through node.
    let inner = children_of(&app, fitted)
        .into_iter()
        .next()
        .expect("fitted box must have an inner node");
    let kind = children_of(&app, inner)
        .into_iter()
        .next()
        .expect("inner node must have the fitted child");
    let transform = app
        .world()
        .get::<UiTransform>(kind)
        .copied()
        .unwrap_or_default();
    let visual = computed_size(&app, kind) * transform.scale;
    assert!(
        visual.x <= box_size.x + 2.0 && visual.y <= box_size.y + 2.0,
        "contained child visual size {visual:?} must fit the box {box_size:?} (scale {:?}, layout {:?})",
        transform.scale,
        computed_size(&app, kind)
    );
    assert_point_close(
        global_centre(&app, kind),
        global_centre(&app, fitted),
        3.0,
        "contained child stays centred in the box",
    );
}

/// FND-L20 (geometry): the LimitedBox demo height must stay at the
/// documented 44px (limitedbox.md: "The height cap stays 44 px") and
/// the width cap must hold at 140px in the horizontal ScrollView.
#[test]
fn fnd_l20_limitedbox_height_stays_at_cap() {
    let mut app = spawn_sample("foundation-limitedbox");
    let limited = single_with::<LimitedBoxNode>(&mut app, "LimitedBox root");
    let size = computed_size(&app, limited);
    assert_close(size.x, 140.0, 3.0, "limited box width cap");
    assert_close(
        size.y,
        44.0,
        3.0,
        "limited box height (4px padding + 36px child + 4px padding)",
    );
}

/// FND-L16: the 12px white "Centred" label on ACCENT2 must reach the
/// WCAG AA small-text contrast of 4.5:1.
#[test]
fn fnd_l16_center_label_meets_aa_contrast() {
    let mut app = spawn_sample("foundation-center");
    let ratio = label_contrast(&mut app, "Centred", "Center");
    assert!(
        ratio >= 4.5,
        "Centred label contrast {ratio:.2}:1 must be >= 4.5:1"
    );
}

/// FND-L20 (contrast): the 12px white "260 px child" label on
/// ACCENT2 must reach 4.5:1.
#[test]
fn fnd_l20_limitedbox_label_meets_aa_contrast() {
    let mut app = spawn_sample("foundation-limitedbox");
    let ratio = label_contrast(&mut app, "260 px child", "LimitedBox");
    assert!(
        ratio >= 4.5,
        "LimitedBox label contrast {ratio:.2}:1 must be >= 4.5:1"
    );
}

// ---------------------------------------------------------------------------
// Batch 03
// ---------------------------------------------------------------------------

/// FND-L24: the IntrinsicWidth outer box (step 16 around a 120x36
/// child, 4px padding) must shrink-wrap height to about 44px instead
/// of filling the panel height.
#[test]
fn fnd_l24_intrinsicwidth_shrink_wraps_height() {
    let mut app = spawn_sample("foundation-intrinsicwidth");
    let outer = {
        let mut found = entities_with::<IntrinsicNode>(&mut app)
            .into_iter()
            .filter(|entity| {
                app.world()
                    .get::<IntrinsicNode>(*entity)
                    .is_some_and(|marker| marker.axis == IntrinsicAxis::Width)
            })
            .collect::<Vec<_>>();
        assert_eq!(found.len(), 1, "exactly one IntrinsicWidth expected");
        found.remove(0)
    };
    let size = computed_size(&app, outer);
    // 120px child snapped up to a 16px step is 128px wide (+8px padding).
    assert_close(size.x, 136.0, 6.0, "stepped intrinsic width + padding");
    assert!(
        size.y <= 56.0,
        "intrinsic width box must shrink-wrap to child height + padding (~44px), got {size:?}"
    );
}

/// FND-L25: the IntrinsicHeight outer box must snap its height to
/// the tallest child (70px, step 16 -> 80px, +8px padding) and its
/// width to the row content, instead of filling the panel.
#[test]
fn fnd_l25_intrinsicheight_shrink_wraps_to_tallest_child() {
    let mut app = spawn_sample("foundation-intrinsicheight");
    let outer = {
        let mut found = entities_with::<IntrinsicNode>(&mut app)
            .into_iter()
            .filter(|entity| {
                app.world()
                    .get::<IntrinsicNode>(*entity)
                    .is_some_and(|marker| marker.axis == IntrinsicAxis::Height)
            })
            .collect::<Vec<_>>();
        assert_eq!(found.len(), 1, "exactly one IntrinsicHeight expected");
        found.remove(0)
    };
    let size = computed_size(&app, outer);
    assert_close(
        size.y,
        88.0,
        6.0,
        "stepped tallest-child height (80) + padding (8)",
    );
    assert!(
        size.x <= 280.0,
        "intrinsic height box width must hug the row content (~230px), got {size:?}"
    );

    // Cycling the step to 48 must re-snap: 70 -> 96 (+8 padding = 104).
    trigger_button(&mut app, "Cycle step height");
    let size = computed_size(&app, outer);
    assert_close(
        size.y,
        104.0,
        6.0,
        "height re-snaps to the 48px step after cycling",
    );
}

/// FND-L27: the IgnoreBaseline row (including its background) must
/// stay inside the demo panel instead of protruding past its right
/// edge.
#[test]
fn fnd_l27_ignorebaseline_row_stays_inside_panel() {
    let mut app = spawn_sample("foundation-ignorebaseline");
    let base = find_text(&mut app, "Base 14");
    let row = parent_of(&app, base);
    let panel = parent_of(&app, row);
    let row_right = bottom_right(&app, row, computed_size(&app, row)).x;
    let panel_right = bottom_right(&app, panel, computed_size(&app, panel)).x;
    // The panel helper pads by 12px, so content must end at the
    // panel's inner (content-box) right edge, not just its border.
    let content_right = panel_right - 12.0;
    assert!(
        row_right <= content_right + 1.0,
        "row right edge {row_right} must stay inside the panel content edge {content_right} (row {:?}, panel {:?})",
        computed_size(&app, row),
        computed_size(&app, panel)
    );
    // And every label must end inside the panel content box too.
    for label in ["Base 14", "Ignored 30", "Base 20"] {
        let text = find_text(&mut app, label);
        let text_right = bottom_right(&app, text, computed_size(&app, text)).x;
        assert!(
            text_right <= content_right + 1.0,
            "{label:?} right edge {text_right} must stay inside the panel content box ({content_right})"
        );
    }
}

/// FND-L28: clicking "Toggle flow layout" must actually move the
/// tiles to the spread placement (paint positions (16,60),
/// (112,42), (208,24) for the 70x32 tiles in the 316x120 flow).
#[test]
fn fnd_l28_flow_toggle_moves_tiles_to_spread() {
    let mut app = spawn_sample("foundation-flow");
    let flow = single_with::<FlowNode>(&mut app, "Flow root");
    let tile_of = |app: &App, label: &str| -> Entity {
        // The tile container is the text's parent.
        let text = descendants(app, flow)
            .into_iter()
            .find(|entity| {
                app.world()
                    .get::<Text>(*entity)
                    .is_some_and(|text| text.0 == label)
            })
            .unwrap_or_else(|| panic!("tile label {label:?} not found under flow"));
        parent_of(app, text)
    };
    let centres_before: Vec<Vec2> = ["One", "Two", "Three"]
        .iter()
        .map(|label| global_centre(&app, tile_of(&app, label)))
        .collect();
    trigger_button(&mut app, "Toggle flow layout");
    let centres_after: Vec<Vec2> = ["One", "Two", "Three"]
        .iter()
        .map(|label| global_centre(&app, tile_of(&app, label)))
        .collect();
    // The compact placement steps (+22, +32) per tile; the spread
    // placement steps (+96, -18). Toggling must flip the step.
    let step_before = centres_before[1] - centres_before[0];
    let step_after_1 = centres_after[1] - centres_after[0];
    let step_after_2 = centres_after[2] - centres_after[1];
    assert!(
        step_before.y > 10.0,
        "compact placement steps downwards before toggling, got step {step_before:?}"
    );
    for (index, step) in [step_after_1, step_after_2].iter().enumerate() {
        assert_point_close(
            *step,
            Vec2::new(96.0, -18.0),
            6.0,
            &format!(
                "spread step {index} after toggling (before {centres_before:?}, after {centres_after:?})"
            ),
        );
    }
}

/// FND-L29A: the initial CustomMultiChildLayout arrangement must be
/// the vertical stack (tiles at x=10, y=10/42/74) fully inside the
/// 316x112 container and without overlap.
#[test]
fn fnd_l29a_custommultichildlayout_starts_as_inside_stack() {
    let mut app = spawn_sample("foundation-custommultichildlayout");
    let layout = single_with::<CustomMultiChildLayoutNode>(&mut app, "CMCL root");
    let container_size = computed_size(&app, layout);
    let container_tl = top_left(&app, layout, container_size);
    let tiles: Vec<Entity> = ["One", "Two", "Three"]
        .iter()
        .map(|label| text_parent(&mut app, label))
        .collect();
    let mut lefts = Vec::new();
    for (index, tile) in tiles.iter().enumerate() {
        let size = computed_size(&app, *tile);
        let tl = top_left(&app, *tile, size);
        let br = bottom_right(&app, *tile, size);
        lefts.push(tl.x - container_tl.x);
        assert!(
            tl.x >= container_tl.x - 1.0
                && tl.y >= container_tl.y - 1.0
                && br.x <= container_tl.x + container_size.x + 1.0
                && br.y <= container_tl.y + container_size.y + 1.0,
            "tile {index} ({tl:?}..{br:?}) must stay inside the container ({container_tl:?} + {container_size:?})"
        );
        if index > 0 {
            let prev = tiles[index - 1];
            let prev_bottom = bottom_right(&app, prev, computed_size(&app, prev)).y;
            assert!(
                tl.y >= prev_bottom - 0.5,
                "tile {index} top {} must not overlap tile {} bottom {}",
                tl.y,
                index - 1,
                prev_bottom
            );
        }
    }
    assert!(
        (lefts[0] - lefts[1]).abs() < 2.0 && (lefts[1] - lefts[2]).abs() < 2.0,
        "vertical stack keeps one shared x offset, got lefts {lefts:?}"
    );
}

/// FND-L29B: clicking "Toggle delegate layout" must switch to the
/// centred horizontal row on one shared y.
#[test]
fn fnd_l29b_custommultichildlayout_toggle_switches_to_row() {
    let mut app = spawn_sample("foundation-custommultichildlayout");
    let layout = single_with::<CustomMultiChildLayoutNode>(&mut app, "CMCL root");
    trigger_button(&mut app, "Toggle delegate layout");
    let tiles: Vec<Entity> = ["One", "Two", "Three"]
        .iter()
        .map(|label| text_parent(&mut app, label))
        .collect();
    let centres: Vec<Vec2> = tiles
        .iter()
        .map(|tile| global_centre(&app, *tile))
        .collect();
    assert!(
        (centres[0].y - centres[1].y).abs() < 2.0 && (centres[1].y - centres[2].y).abs() < 2.0,
        "horizontal row shares one y, got centres {centres:?}"
    );
    assert!(
        centres[0].x < centres[1].x && centres[1].x < centres[2].x,
        "tiles run left-to-right in the row, got centres {centres:?}"
    );
    let step = centres[1].x - centres[0].x;
    assert_close(step, 98.0, 4.0, "row tile step");
    let _ = layout;
}

/// FND-L33: the overflowing OverflowBox text must not cover the
/// "Cycle max width" button (and should stay inside the demo frame).
#[test]
fn fnd_l33_overflowbox_text_stays_off_the_button() {
    let mut app = spawn_sample("foundation-overflowbox");
    let (text, _) = find_text_containing(&mut app, "OverflowBox lays its child out");
    let text_bottom = bottom_right(&app, text, computed_size(&app, text)).y;
    let button_text = find_text(&mut app, "Cycle max width");
    let button = parent_of(&app, button_text);
    let button_top = top_left(&app, button, computed_size(&app, button)).y;
    assert!(
        text_bottom <= button_top + 1.0,
        "overflow text bottom {text_bottom} must not reach the button top {button_top}"
    );
    // The frame around the 150x72 box should catch the overflow:
    // the text stays inside the frame that centres the box.
    let overflow = ancestor_with::<OverflowBoxNode>(&app, text, "OverflowBoxNode");
    let frame = parent_of(&app, overflow);
    let frame_bottom = bottom_right(&app, frame, computed_size(&app, frame)).y;
    assert!(
        text_bottom <= frame_bottom + 1.0,
        "overflow text bottom {text_bottom} must stay inside the demo frame (bottom {frame_bottom})"
    );
}

// ---------------------------------------------------------------------------
// Batch 04
// ---------------------------------------------------------------------------

/// FND-L35-2: the intentionally overflowing child must stay
/// inside the demo panel (it may overflow the 190x92 frame, but not
/// the panel card).
#[test]
fn fnd_l35_unconstrainedbox_overflow_stays_inside_panel() {
    let mut app = spawn_sample("foundation-unconstrainedbox");
    let (text, _) = find_text_containing(&mut app, "Unwrapped child text");
    let child = text;
    let unconstrained = ancestor_with::<UnconstrainedBoxNode>(&app, text, "UnconstrainedBoxNode");
    let frame = parent_of(&app, unconstrained);
    let panel = parent_of(&app, frame);
    let child_tl = top_left(&app, child, computed_size(&app, child));
    let child_br = bottom_right(&app, child, computed_size(&app, child));
    let panel_tl = top_left(&app, panel, computed_size(&app, panel));
    let panel_br = bottom_right(&app, panel, computed_size(&app, panel));
    assert!(
        child_tl.x >= panel_tl.x - 1.0 && child_br.x <= panel_br.x + 1.0,
        "overflowing child ({child_tl:?}..{child_br:?}) must stay inside the panel ({panel_tl:?}..{panel_br:?}); frame {:?} at {:?}",
        computed_size(&app, frame),
        global_centre(&app, frame)
    );
}

/// FND-L35-1: cycling the constrained axis must visibly change how
/// the child overflows (unconstrainedbox.md: watch the child
/// overflow the 190x92 frame differently in each mode).
#[test]
fn fnd_l35_unconstrainedbox_cycle_changes_child_geometry() {
    let mut app = spawn_sample("foundation-unconstrainedbox");
    let (text, _) = find_text_containing(&mut app, "Unwrapped child text");
    let child = text;
    let sizes = {
        let mut modes = Vec::new();
        modes.push(computed_size(&app, child));
        trigger_button(&mut app, "Cycle constrained axis");
        modes.push(computed_size(&app, child));
        trigger_button(&mut app, "Cycle constrained axis");
        modes.push(computed_size(&app, child));
        modes
    };
    let distinct = sizes
        .iter()
        .any(|size| (size.x - sizes[0].x).abs() > 10.0 || (size.y - sizes[0].y).abs() > 10.0);
    assert!(
        distinct,
        "the three constrained-axis modes must not all size the child identically, got {sizes:?}"
    );
}

/// FND-L36 (High): with the transform capping the child's max width
/// at 110px the text must wrap (narrow, multi-line); toggling the
/// transform must visibly change it to running wide.
#[test]
fn fnd_l36_constraintstransformbox_capped_text_wraps() {
    let mut app = spawn_sample("foundation-constraintstransformbox");
    let _box = single_with::<ConstraintsTransformBoxNode>(&mut app, "CTB root");
    let (text, _) = find_text_containing(&mut app, "ConstraintsTransformBox rewrites");
    let capped = computed_size(&app, text);
    assert!(
        capped.x <= 160.0,
        "capped text must wrap at ~110px instead of running wide, got width {} (size {capped:?})",
        capped.x
    );
    trigger_button(&mut app, "Toggle transform");
    let free = computed_size(&app, text);
    assert!(
        free.x > capped.x + 100.0,
        "toggling to the uncapped transform must let the text run wide (capped {capped:?}, free {free:?})"
    );
}

/// FND-L40: the demo stage must show the 4px fold strip at
/// x=166..170 and the pane content must not sit flush in the stage
/// corner.
#[test]
fn fnd_l40_displayfeature_stage_marks_fold_and_insets_content() {
    let mut app = spawn_sample("foundation-displayfeaturesubscreen");
    let subscreen = single_with::<DisplayFeatureSubScreenNode>(&mut app, "subscreen");
    let stage = parent_of(&app, subscreen);
    let stage_size = computed_size(&app, stage);
    let stage_tl = top_left(&app, stage, stage_size);

    let pane_text = find_text(&mut app, "Pane content");
    let pane = parent_of(&app, pane_text);
    let pane_tl = top_left(&app, pane, computed_size(&app, pane));
    let offset = pane_tl - stage_tl;
    assert!(
        offset.x >= 8.0 && offset.y >= 8.0,
        "pane content must be inset from the stage corner, got offset {offset:?}"
    );

    let mut fold = None;
    for entity in descendants(&app, stage) {
        let size = computed_size(&app, entity);
        if (size.x - 4.0).abs() < 1.5
            && (size.y - stage_size.y).abs() < 2.0
            && ((top_left(&app, entity, size) - stage_tl).x - 166.0).abs() < 2.0
        {
            fold = Some(entity);
            break;
        }
    }
    fold.expect("a 4px-wide fold marker at x=166 must be drawn on the stage");
}

/// FND-L43: the ViewAnchor/ViewCollection demo must not imply the
/// three panes live in distinct windows; a caption must say they
/// share the host window in this demo.
#[test]
fn fnd_l43_viewanchor_demo_discloses_shared_window() {
    let mut app = spawn_sample("foundation-viewanchor-viewcollection");
    let all = all_texts(&mut app);
    let disclosed = all.iter().any(|(_, text)| {
        let lower = text.to_lowercase();
        lower.contains("same window") || lower.contains("share") && lower.contains("window")
    });
    assert!(
        disclosed,
        "demo must disclose that its panes share the host window; texts: {all:?}"
    );
}

/// FND-L44: the TickerMode toggle must communicate its state in
/// text, not only through the stage background colour.
#[test]
fn fnd_l44_tickermode_toggle_updates_status_text() {
    let mut app = spawn_sample("foundation-tickermode");
    let has_status =
        |app: &mut App, needle: &str| all_texts(app).iter().any(|(_, text)| text == needle);
    assert!(
        has_status(&mut app, "Ticker: on"),
        "initial status text must read \"Ticker: on\"; texts: {:?}",
        all_texts(&mut app)
    );
    trigger_button(&mut app, "Ticker on/off");
    assert!(
        has_status(&mut app, "Ticker: off"),
        "status text must switch to \"Ticker: off\" after toggling; texts: {:?}",
        all_texts(&mut app)
    );
    let ticker = single_with::<TickerModeNode>(&mut app, "TickerMode root");
    let enabled = app
        .world()
        .get::<TickerModeNode>(ticker)
        .expect("ticker marker")
        .enabled;
    assert!(!enabled, "ticker must be disabled after one toggle");
}

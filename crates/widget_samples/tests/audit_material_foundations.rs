//! Regression tests for the Material Foundations widget-sample audit
//! (batches 15–17, MD3-F01..F26).
//!
//! Every test spawns one sample route headlessly (MinimalPlugins + real
//! `UiPlugin`/`TextPlugin` layout plugins + `UiFoundationPlugin` +
//! `Md3Plugin`, no window/GPU) and asserts the concrete expectation the
//! audit derived from the docs/Flutter reference: token-cell widths,
//! theme bindings, initial readouts, marker positions, dialog staging,
//! density-policy box sizes, button shrink behaviour, and so on.
//! Assertions walk the spawned tree from the sample root via component
//! `get`s, so no world queries are needed.
//!
//! Shared-widget defects that cannot be fixed inside the sample routes
//! live in `crates/bevy_ui_material/tests/audit_material_foundations.rs`
//! as intentionally failing handoff tests.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    clippy::too_many_lines
)]

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::prelude::*;
use bevy::text::{FontVariationTag, FontVariations};
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy_ui_material::components::actions::SegmentedButton;
use bevy_ui_material::components::communication::Md3TooltipState;
use bevy_ui_material::components::containment::Md3ModalScrim;
use bevy_ui_material::components::selection::Md3CheckboxState;
use bevy_ui_material::components::text_inputs::Md3TextFieldState;
use bevy_ui_material::core::events::{Activate, Md3CheckboxChanged, Md3CheckboxValue};
use bevy_ui_material::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};
use bevy_ui_material::{
    EasingToken, Md3ActionPaintedSurface, Md3ButtonIcon, Md3IconRegistry, Md3ListState, Md3Theme,
    Md3ThemeTransition, SemanticToken, ThemeBackgroundColor, ThemeTextColor,
};
use widget_samples::runtime::{SampleContext, SampleEnv};
use widget_samples::samples::material::foundations;

/// Builds a headless app, spawns `route`, runs two frames, and returns
/// the app plus the sample root entity.
fn spawn_sample(route: &str) -> (App, Entity) {
    spawn_sample_with_theme(route, Md3Theme::default(), false)
}

/// Like [`spawn_sample`], with an explicit theme and optional shape-morph
/// material asset storage (the storage a renderer-backed host registers).
fn spawn_sample_with_theme(
    route: &str,
    theme: Md3Theme,
    with_morph_materials: bool,
) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.add_plugins(AssetPlugin::default());
    app.add_plugins(bevy::input::InputPlugin);
    app.add_plugins(PickingPlugin);
    app.add_plugins(InteractionPlugin);
    app.add_plugins(bevy::text::TextPlugin);
    app.add_plugins(bevy::ui::UiPlugin);
    app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
    app.add_plugins(bevy_ui_material::Md3Plugin);
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.init_asset::<Mesh>();
    app.init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();
    if with_morph_materials {
        app.init_asset::<bevy_ui_material::Md3ShapeMorphMaterial>();
    }
    app.insert_resource(theme.clone());
    // Mirror the runtime font/registry resources the samples read.
    let asset_server = app.world().resource::<AssetServer>().clone();
    let inter = asset_server.load::<Font>("fonts/Inter-Variable.ttf");
    app.world_mut()
        .insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter.clone()));
    let icons = asset_server.load::<Font>("fonts/MaterialSymbolsRounded.ttf");
    app.world_mut()
        .insert_resource(bevy_ui_material::Md3IconFontOverride::new(icons));
    app.world_mut()
        .insert_resource(Md3IconRegistry::with_default_assets());
    app.world_mut()
        .insert_resource(bevy_ui_material::Md3FontRegistry::with_default_assets(
            &asset_server,
        ));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));

    let env = SampleEnv::default();
    let root = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(960.0),
            height: Val::Px(1200.0),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .id();
    {
        #[cfg(feature = "runtime-cupertino")]
        let cupertino_theme = bevy_ui_cupertino::CupertinoThemeData::default();
        let mut commands = app.world_mut().commands();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            md3_theme: &theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &cupertino_theme,
        };
        assert!(
            foundations::spawn(route, &mut cx),
            "unknown sample route {route}"
        );
    }
    app.world_mut().flush();
    app.update();
    app.update();
    (app, root)
}

fn children_of(app: &App, entity: Entity) -> Vec<Entity> {
    app.world()
        .get::<Children>(entity)
        .map_or_else(Vec::new, |children| children.iter().collect())
}

/// Every entity in the sample tree (root first, depth-first).
fn all_entities(app: &App, root: Entity) -> Vec<Entity> {
    let mut result = vec![root];
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        for child in children_of(app, entity) {
            result.push(child);
            stack.push(child);
        }
    }
    result
}

fn entities_with<C: Component>(app: &App, root: Entity) -> Vec<Entity> {
    all_entities(app, root)
        .into_iter()
        .filter(|entity| app.world().get::<C>(*entity).is_some())
        .collect()
}

fn texts(app: &App, root: Entity) -> Vec<(Entity, String)> {
    all_entities(app, root)
        .into_iter()
        .filter_map(|entity| {
            app.world()
                .get::<Text>(entity)
                .map(|text| (entity, text.0.clone()))
        })
        .collect()
}

fn all_texts(app: &App, root: Entity) -> Vec<String> {
    texts(app, root).into_iter().map(|(_, text)| text).collect()
}

fn find_text(app: &App, root: Entity, exact: &str) -> Entity {
    texts(app, root)
        .into_iter()
        .find_map(|(entity, text)| (text == exact).then_some(entity))
        .unwrap_or_else(|| panic!("no exact text {exact:?}"))
}

fn find_text_containing(app: &App, root: Entity, needle: &str) -> Entity {
    texts(app, root)
        .into_iter()
        .find_map(|(entity, text)| text.contains(needle).then_some(entity))
        .unwrap_or_else(|| panic!("no text containing {needle:?}"))
}

fn parent_of(app: &App, entity: Entity) -> Entity {
    app.world()
        .get::<ChildOf>(entity)
        .unwrap_or_else(|| panic!("entity {entity:?} has no parent"))
        .0
}

fn ancestors(app: &App, mut entity: Entity) -> Vec<Entity> {
    let mut chain = vec![entity];
    while let Some(parent) = app.world().get::<ChildOf>(entity).map(|c| c.0) {
        chain.push(parent);
        entity = parent;
    }
    chain
}

fn node_of(app: &App, entity: Entity) -> Node {
    app.world()
        .get::<Node>(entity)
        .unwrap_or_else(|| panic!("entity {entity:?} has no Node"))
        .clone()
}

fn px_or(value: Val, fallback: f32) -> f32 {
    match value {
        Val::Px(px) => px,
        _ => fallback,
    }
}

/// Finds the action-button root that owns the label starting with `label`
/// (exact match first, then prefix — toggle buttons may gain a state
/// marker), via the `Md3ActionPaintedSurface` marker on the root.
fn button_root(app: &App, root: Entity, label: &str) -> Entity {
    let text_entity = texts(app, root)
        .into_iter()
        .find_map(|(entity, text)| (text == label).then_some(entity))
        .or_else(|| {
            texts(app, root)
                .into_iter()
                .find_map(|(entity, text)| text.starts_with(label).then_some(entity))
        })
        .unwrap_or_else(|| panic!("no button label {label:?}"));
    ancestors(app, text_entity)
        .into_iter()
        .find(|ancestor| {
            app.world()
                .get::<Md3ActionPaintedSurface>(*ancestor)
                .is_some()
        })
        .unwrap_or_else(|| panic!("label {label:?} has no Md3CommonButton root"))
}

fn activate_label(app: &mut App, root: Entity, label: &str) {
    let button = button_root(app, root, label);
    app.world_mut().trigger(Activate { entity: button });
    app.world_mut().flush();
    app.update();
}

fn step(app: &mut App, step: Duration, frames: usize) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
    for _ in 0..frames {
        app.update();
    }
}

// ---------------------------------------------------------------------------
// Batch 15 (MD3-F01..F09)
// ---------------------------------------------------------------------------

/// B-F01-1: token swatches in the live preview must not each take a full
/// row (`helpers::column` sets `width: 100%`); each item keeps a fixed,
/// content-sized width so several swatches sit side by side.
#[test]
fn f01_token_swatches_are_not_full_width_columns() {
    let (app, root) = spawn_sample("material-theme-seed");
    let label = find_text(&app, root, "SecondaryContainer");
    let item = parent_of(&app, label);
    let width = node_of(&app, item).width;
    assert!(
        px_or(width, 0.0) >= 110.0,
        "swatch item width should be a fixed >=110px, got {width:?}"
    );
}

/// B-F02-1: role labels ("OnPrimaryContainer", "SurfaceContainerHighest")
/// overflowed their 104px cells. Cells must be wide enough for the
/// longest caption at 12sp.
#[test]
fn f02_role_label_cells_fit_longest_names() {
    let (app, root) = spawn_sample("material-color-system-hct-roles");
    for name in ["OnPrimaryContainer", "SurfaceContainerHighest"] {
        let label = find_text(&app, root, name);
        let cell = parent_of(&app, label);
        let width = px_or(node_of(&app, cell).width, 0.0);
        assert!(
            width >= 165.0,
            "role cell for {name} should be >=165px wide, got {width}"
        );
    }
}

/// B-F02-2: tonal ramp cells (notably tone 100, white) need a visible
/// border like `helpers::bound_swatch`.
#[test]
fn f02_ramp_cells_have_borders() {
    let (app, root) = spawn_sample("material-color-system-hct-roles");
    let mut checked = 0;
    for entity in all_entities(&app, root) {
        let Some(node) = app.world().get::<Node>(entity) else {
            continue;
        };
        if px_or(node.width, 0.0) == 28.0 && px_or(node.height, 0.0) == 18.0 {
            checked += 1;
            assert!(
                px_or(node.border.top, 0.0) >= 1.0,
                "ramp cell {entity:?} has no visible border (top={:?})",
                node.border.top
            );
        }
    }
    assert!(checked >= 50, "expected the 5x11 ramp cells, saw {checked}");
}

/// B-F03-1: the contrast-pair grid used two 100%-wide `helpers::column`
/// hosts, collapsing to one column and scrambling the reading order.
/// Each column must take only its share (<100%) of the grid row.
#[test]
fn f03_pair_columns_share_the_row() {
    let (app, root) = spawn_sample("material-contrast-accessible-pairs");
    let label = find_text_containing(&app, root, "Primary / OnPrimary:");
    let row = parent_of(&app, label);
    let column = parent_of(&app, row);
    match node_of(&app, column).width {
        Val::Percent(pct) => assert!(
            (40.0..100.0).contains(&pct),
            "pair column should be a partial share of the row, got {pct}%"
        ),
        other => panic!("pair column width should be a percent share, got {other:?}"),
    }
}

/// B-F03-2: "Aa" preview chips need a visible border so light chips read
/// as tiles, not loose text.
#[test]
fn f03_preview_chips_have_borders() {
    let (app, root) = spawn_sample("material-contrast-accessible-pairs");
    let mut checked = 0;
    for (entity, text) in texts(&app, root) {
        if text == "Aa" {
            checked += 1;
            let chip = parent_of(&app, entity);
            let border = node_of(&app, chip).border.top;
            assert!(
                px_or(border, 0.0) >= 1.0,
                "preview chip {entity:?} border top is {border:?}"
            );
        }
    }
    assert!(checked >= 20, "expected many Aa chips, saw {checked}");
}

/// B-F04-1: the readout printed the same value twice ("text scale 1.00× ·
/// media scaler resolves 1.00×"). The redundant duplicate must be gone.
#[test]
fn f04_readout_does_not_duplicate_the_scale() {
    let (app, root) = spawn_sample("material-typography-scale");
    assert!(
        !all_texts(&app, root)
            .iter()
            .any(|text| text.contains("media scaler resolves")),
        "readout still duplicates the scale: {:?}",
        all_texts(&app, root)
            .into_iter()
            .filter(|t| t.contains("text scale"))
            .collect::<Vec<_>>()
    );
}

/// B-F04-2: metric lines repeated the full token name plus metrics,
/// wrapping mid-word in the cards. Metric labels must be short and the
/// name line must not carry the "(emphasized)" suffix inline.
#[test]
fn f04_metric_lines_are_short() {
    let (app, root) = spawn_sample("material-typography-scale");
    let mut metrics = 0;
    for (_, text) in texts(&app, root) {
        if text.contains(" sp · w") {
            metrics += 1;
            assert!(
                text.chars().count() <= 26,
                "metric line too long for its card: {text:?}"
            );
        }
        assert!(
            !text.contains("(emphasized)") && !text.contains("(baseline)"),
            "token name line still carries an inline suffix: {text:?}"
        );
    }
    assert_eq!(metrics, 30, "expected 30 metric labels");
}

/// B-F04-3: metric cards were hard-coded colours; metric texts must be
/// theme-bound (`ThemeTextColor`) and cards theme-bound backgrounds so
/// they follow light/dark like the live samples (docs claim live update).
#[test]
fn f04_metric_cards_are_theme_bound() {
    let (app, root) = spawn_sample("material-typography-scale");
    let mut checked = 0;
    for (entity, text) in texts(&app, root) {
        if text.contains(" sp · w") {
            checked += 1;
            assert!(
                app.world().get::<ThemeTextColor>(entity).is_some(),
                "metric text {text:?} has no ThemeTextColor binding"
            );
            let card = parent_of(&app, entity);
            assert!(
                app.world().get::<ThemeBackgroundColor>(card).is_some(),
                "metric card for {text:?} has no ThemeBackgroundColor binding"
            );
        }
    }
    assert_eq!(checked, 30);
}

/// B-F05-1: the initial readout said "unclamped" while the clamp subtree
/// was spawned active (`clamp_mode = 1`), and its format differed from
/// `custom_summary` after the first click. The initial readout must use
/// the summary format with the active clamp.
#[test]
fn f05_initial_readout_reflects_active_clamp() {
    let (app, root) = spawn_sample("material-custom-typography-text-scale");
    let readout = texts(&app, root)
        .into_iter()
        .find_map(|(_, text)| text.starts_with("BodyLarge patch:").then_some(text))
        .expect("BodyLarge readout");
    assert!(
        readout.contains("clamp 0.5–1.0×"),
        "initial readout must report the active clamp, got {readout:?}"
    );
    assert!(
        readout.contains("family"),
        "initial readout must use the custom_summary format, got {readout:?}"
    );
    assert!(
        !readout.contains("unclamped"),
        "initial readout contradicts the spawned clamp state: {readout:?}"
    );
}

/// B-F05-2: `helpers::row` centers items (`align_items: Center`), floating
/// the shorter right preview cell mid-height. The preview row must align
/// to the start (top).
#[test]
fn f05_preview_row_is_top_aligned() {
    let (app, root) = spawn_sample("material-custom-typography-text-scale");
    let caption = find_text(&app, root, "Global scale (no subtree clamp)");
    let cell = parent_of(&app, caption);
    let row = parent_of(&app, cell);
    assert_eq!(
        node_of(&app, row).align_items,
        AlignItems::FlexStart,
        "preview row should top-align its cells"
    );
}

/// B-F06-1/B-F06-3: shape token cells were 82px, overflowing the longest
/// labels ("ExtraLargeIncreased") and orphaning "Full" on its own row.
/// Cells must be wide enough for the longest name (which also keeps the
/// ten tokens from stranding a single orphan).
#[test]
fn f06_shape_token_cells_fit_longest_names() {
    let (app, root) = spawn_sample("material-shape-scale-shape-morph");
    for name in ["ExtraLargeIncreased", "ExtraExtraLarge"] {
        let label = find_text_containing(&app, root, name);
        let cell = parent_of(&app, label);
        let width = px_or(node_of(&app, cell).width, 0.0);
        assert!(
            width >= 140.0,
            "shape cell for {name} should be >=140px wide, got {width}"
        );
    }
}

/// B-F06-2: when material asset storage exists (renderer-backed host),
/// the morph preview must receive its SDF `MaterialNode`. (In a purely
/// headless host without assets the attach system is a documented no-op;
/// the screenshot environment is not reproducible headlessly.)
#[test]
fn f06_morph_preview_gets_sdf_material_when_assets_exist() {
    let (app, root) = spawn_sample_with_theme(
        "material-shape-scale-shape-morph",
        Md3Theme::default(),
        true,
    );
    // Corrected selection: common buttons also carry `Md3ShapeMorphState`
    // (with ripple state, deliberately excluded from SDF attach), so the
    // preview is the morph entity without `Md3RippleState` — taking the
    // first morph entity picked an action button instead.
    let preview = entities_with::<bevy_ui_material::Md3ShapeMorphState>(&app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<bevy_ui_material::Md3RippleState>(*entity)
                .is_none()
        })
        .expect("morph preview with Md3ShapeMorphState");
    assert!(
        app.world()
            .get::<MaterialNode<bevy_ui_material::Md3ShapeMorphMaterial>>(preview)
            .is_some(),
        "morph preview has no MaterialNode<Md3ShapeMorphMaterial> attached"
    );
}

/// B-F08-1: the easing marker spawned at the raw progress percent (35%)
/// while the readout reported the eased value (0.751). The initial marker
/// position must be the eased position.
#[test]
fn f08_marker_starts_at_eased_position() {
    let (app, root) = spawn_sample("material-motion-tokens");
    let expected = EasingToken::Standard.sample(0.35) * 100.0;
    let mut found = None;
    for entity in all_entities(&app, root) {
        if let Some(node) = app.world().get::<Node>(entity) {
            if px_or(node.width, 0.0) == 14.0 && px_or(node.height, 0.0) == 14.0 {
                if let Val::Percent(left) = node.left {
                    found = Some(left);
                }
            }
        }
    }
    let left = found.expect("motion marker node (14x14 absolute)");
    assert!(
        (left - expected).abs() < 1.0,
        "marker should start at eased {expected:.1}%, got {left:.1}%"
    );
}

/// B-F08-2: "Cycle highlighted spring" changed only the readout; the
/// selected spring card must be visibly highlighted (distinct
/// background), starting with the initially selected spring.
#[test]
fn f08_selected_spring_card_is_highlighted() {
    let (mut app, root) = spawn_sample("material-motion-tokens");
    let card_bg = |app: &App, spring_text: &str| {
        let label = find_text(app, root, spring_text);
        let card = parent_of(app, label);
        app.world()
            .get::<BackgroundColor>(card)
            .unwrap_or_else(|| panic!("spring card for {spring_text} has no background"))
            .0
    };
    let first = card_bg(&app, "Fast spatial");
    let second = card_bg(&app, "Default spatial");
    assert_ne!(
        first, second,
        "initially selected spring card (Fast spatial) must be highlighted"
    );
    activate_label(&mut app, root, "Cycle highlighted spring");
    let first_after = card_bg(&app, "Fast spatial");
    let second_after = card_bg(&app, "Default spatial");
    assert_ne!(
        first_after, second_after,
        "after cycling, the newly selected spring card must be highlighted"
    );
    assert_eq!(
        second_after, first,
        "highlight must move to the newly selected card"
    );
}

/// B-F08-3: duration tokens flowed as one text stream and the
/// reduced-motion toggle hung at the end of the same row. Each token
/// gets its own cell and the toggle lives outside the token row.
#[test]
fn f08_duration_tokens_have_cells_and_toggle_is_separate() {
    let (app, root) = spawn_sample("material-motion-tokens");
    let token = find_text_containing(&app, root, "Short1:");
    let cell = parent_of(&app, token);
    let width = px_or(node_of(&app, cell).width, 0.0);
    assert!(
        width >= 120.0,
        "duration token cell should be >=120px, got {width}"
    );
    let token_row = parent_of(&app, cell);
    let toggle_root = button_root(&app, root, "Toggle reduced motion");
    assert_ne!(
        parent_of(&app, toggle_root),
        token_row,
        "reduced-motion toggle must not sit in the duration token row"
    );
}

/// B-F09-1: `refresh_state_layer` snapped the overlay alpha to the target
/// instantly; the `Md3StateLayerFade` on the surface was never driven for
/// this plain node (its driver only runs for ripple entities). After
/// toggling Hovered, the overlay alpha must pass through intermediate
/// values and settle at the hover alpha (0.08).
#[test]
fn f09_state_layer_fades_over_time() {
    let (mut app, root) = spawn_sample("material-state-layers-interaction-states");
    let label = find_text(&app, root, "State layer surface");
    let surface = parent_of(&app, label);
    let overlay = children_of(&app, surface)
        .into_iter()
        .find(|child| node_of(&app, *child).position_type == PositionType::Absolute)
        .expect("state layer overlay");
    let alpha = |app: &App| {
        app.world()
            .get::<BackgroundColor>(overlay)
            .expect("overlay background")
            .0
            .to_srgba()
            .alpha
    };
    activate_label(&mut app, root, "Hovered");
    step(&mut app, Duration::from_millis(16), 1);
    let mid = alpha(&app);
    assert!(
        mid > 0.001 && mid < 0.079,
        "overlay alpha one frame after toggling should be mid-fade, got {mid}"
    );
    step(&mut app, Duration::from_millis(16), 10);
    let settled = alpha(&app);
    assert!(
        (settled - 0.08).abs() < 0.005,
        "overlay alpha should settle at the hover alpha 0.08, got {settled}"
    );
}

/// B-F09-2: flag buttons looked identical regardless of state and the
/// status said only "Toggled Hovered". The status must name the new
/// value and the button label must carry a state marker.
#[test]
fn f09_flag_buttons_report_and_show_their_state() {
    let (mut app, root) = spawn_sample("material-state-layers-interaction-states");
    activate_label(&mut app, root, "Hovered");
    assert!(
        all_texts(&app, root)
            .iter()
            .any(|text| text.contains("Hovered: on") || text.contains("Hovered: true")),
        "status should report the new Hovered value, saw {:?}",
        all_texts(&app, root)
            .into_iter()
            .filter(|t| t.contains("Hovered"))
            .collect::<Vec<_>>()
    );
    let label_text = texts(&app, root)
        .into_iter()
        .find_map(|(_, text)| text.starts_with("Hovered").then_some(text))
        .expect("Hovered button label");
    assert_ne!(
        label_text, "Hovered",
        "active flag button label must show its state"
    );
    activate_label(&mut app, root, "Hovered");
    assert!(
        all_texts(&app, root)
            .iter()
            .any(|text| text.contains("Hovered: off") || text.contains("Hovered: false")),
        "status should report Hovered turning off"
    );
}

// ---------------------------------------------------------------------------
// Batch 16 (MD3-F12..F18)
// ---------------------------------------------------------------------------

/// B16-01: the sample called `.with_duration_secs(demo_duration)` after
/// `between_themes`, overriding the reduced-motion snap. With reduced
/// motion on, the triggered transition must snap (duration 0) and the
/// status must say so.
#[test]
fn b16_01_reduced_motion_transition_snaps() {
    let theme = Md3Theme::default().with_reduced_motion(true);
    let (mut app, root) = spawn_sample_with_theme(
        "material-theme-transitions-component-theme-lerp",
        theme,
        false,
    );
    activate_label(&mut app, root, "Animate light / dark");
    let transition = app.world().resource::<Md3ThemeTransition>().clone();
    assert_eq!(
        transition.duration_secs(),
        0.0,
        "reduced-motion transition must snap to 0s, got {}s",
        transition.duration_secs()
    );
    assert!(
        all_texts(&app, root)
            .iter()
            .any(|text| text.contains("over 0.00s")),
        "status should report the snapped 0s duration"
    );
}

/// B16-02: `helpers::column` (width 100%) forced the lerp controls column
/// under the 190px preview box instead of beside it. The controls host
/// inside the row must not be full-width.
#[test]
fn b16_02_lerp_controls_sit_beside_the_preview_box() {
    let (app, root) = spawn_sample("material-theme-transitions-component-theme-lerp");
    let readout = find_text_containing(&app, root, "t=0.00");
    let controls = parent_of(&app, readout);
    match node_of(&app, controls).width {
        Val::Px(_) | Val::Auto => {}
        other => {
            panic!("lerp controls column should shrink-wrap beside the box, got width {other:?}")
        }
    }
}

/// B16-03 (sample side): the selected segment ("Week") overflowed into
/// "Month" because its checkmark slot was not reserved. The sample must
/// mark the Week seed as selected (`segment_selected(true)`) so the
/// width measurement reserves icon+gap; the equal segment width then
/// covers checkmark + label + padding. (The underlying builder bug for
/// hosts that only call `.selected([..])` is covered by the shared
/// handoff test in bevy_ui_material.)
#[test]
fn b16_03_selected_segment_width_reserves_the_checkmark() {
    let (app, root) = spawn_sample("material-component-themes-actions");
    let group_entity = entities_with::<SegmentedButton>(&app, root)
        .into_iter()
        .next()
        .expect("segmented button group");
    let items = app
        .world()
        .get::<SegmentedButton>(group_entity)
        .expect("segmented spec")
        .items
        .clone();
    let widths: Vec<f32> = items
        .iter()
        .map(|item| px_or(node_of(&app, *item).width, 0.0))
        .collect();
    assert_eq!(widths.len(), 3, "expected 3 segments, saw {widths:?}");
    assert!(
        widths.iter().all(|width| *width >= 80.0),
        "every segment must reserve checkmark+gap space (>=80px), saw {widths:?}"
    );
}

/// B16-04: a tooltip was painted at rest in the capture. Headlessly, no
/// tooltip may be painted without hover/focus (default state is hidden).
/// This documents the finding as not reproduced at rest.
#[test]
fn b16_04_no_tooltip_painted_at_rest() {
    let (app, root) = spawn_sample("material-component-themes-actions");
    let painted = entities_with::<Md3TooltipState>(&app, root)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3TooltipState>(*entity)
                .is_some_and(|state| state.is_painted())
        })
        .count();
    assert_eq!(painted, 0, "{painted} tooltips painted at rest");
}

/// B16-05: the dialog stage reserved a fixed 120px strip and confined
/// the modal scrim (100% of its parent) to that strip. The stage must be
/// an absolute full-parent overlay so the scrim covers the viewport and
/// a closed dialog reserves no flow height.
#[test]
fn b16_05_dialog_stage_is_absolute_full_parent() {
    let (app, root) = spawn_sample("material-component-themes-surfaces-navigation");
    let scrim = entities_with::<Md3ModalScrim>(&app, root)
        .into_iter()
        .next()
        .expect("dialog modal scrim");
    // The scrim is spawned in the dialog's parent: that parent is the stage.
    let stage = parent_of(&app, scrim);
    let stage_node = node_of(&app, stage);
    assert_eq!(
        stage_node.position_type,
        PositionType::Absolute,
        "dialog stage must be absolutely positioned (no reserved flow height)"
    );
    assert!(
        matches!(stage_node.width, Val::Percent(100.0))
            && matches!(stage_node.height, Val::Percent(100.0)),
        "dialog stage must span the full parent, got {:?}x{:?}",
        stage_node.width,
        stage_node.height
    );
}

/// B16-07: six auto-width text fields were crushed into one row, values
/// clipped. Every field must carry a minimum width so the wrap row wraps
/// whole fields at a readable width.
#[test]
fn b16_07_text_fields_have_readable_min_widths() {
    let (app, root) = spawn_sample("material-input-decoration-theme");
    let fields = entities_with::<Md3TextFieldState>(&app, root);
    assert_eq!(fields.len(), 6, "expected 6 text fields");
    for entity in fields {
        let node = node_of(&app, entity);
        let min_width = px_or(node.min_width, 0.0);
        assert!(
            min_width >= 240.0,
            "text field {entity:?} min_width should be >=240px, got {min_width} ({:?})",
            node.min_width
        );
    }
}

/// B16-08: the borderless specimen showed only loose label/supporting
/// text (no value, placeholder hidden behind the resting label). It must
/// carry a value so it reads as a field (label floats, value visible).
#[test]
fn b16_08_borderless_field_shows_a_value() {
    let (app, root) = spawn_sample("material-input-decoration-theme");
    assert!(
        all_texts(&app, root)
            .iter()
            .any(|text| text == "Borderless value"),
        "borderless field should show a value; texts: {:?}",
        all_texts(&app, root)
            .into_iter()
            .filter(|t| t.contains("Borderless") || t.contains("value"))
            .collect::<Vec<_>>()
    );
}

fn density_theme(tap: Md3MaterialTapTargetSize) -> Md3Theme {
    Md3Theme::default()
        .with_visual_density(Md3VisualDensity::STANDARD)
        .with_material_tap_target_size(tap)
}

/// Finds the box that precedes the label containing `needle` inside a
/// column cell (the density specimen layout), returning the box node.
fn density_box_for_label(app: &App, root: Entity, needle: &str) -> Node {
    let label = find_text_containing(app, root, needle);
    let cell = parent_of(app, label);
    let kids = children_of(app, cell);
    let box_entity = kids
        .into_iter()
        .find(|kid| *kid != label)
        .expect("specimen box sibling of label");
    node_of(app, box_entity)
}

/// B16-09: footprint/tap-target labels were printed inside the tiny
/// specimen boxes and overflowed them. Labels must live outside (below)
/// the boxes: the label's parent is the column cell, not the box.
#[test]
fn b16_09_density_labels_live_outside_the_boxes() {
    let (app, root) = spawn_sample_with_theme(
        "material-visual-density-touch-targets",
        density_theme(Md3MaterialTapTargetSize::Padded),
        false,
    );
    for needle in ["tap 48 dp", "footprint 48"] {
        let label = find_text_containing(&app, root, needle);
        let parent = parent_of(&app, label);
        let parent_node = node_of(&app, parent);
        assert_eq!(
            parent_node.flex_direction,
            FlexDirection::Column,
            "label {needle:?} should be below its box in a column cell"
        );
        assert!(
            !(px_or(parent_node.width, 0.0) == 48.0 && px_or(parent_node.height, 0.0) == 48.0),
            "label {needle:?} must not sit inside the 48x48 box"
        );
    }
}

/// B16-10: the tap-target policy changed only label text, never box
/// sizes. Under ShrinkWrap the footprint falls back to the
/// density-adjusted 32x24 spec and no 48dp minimum is enforced; under
/// Padded both boxes grow to the 48dp tap target.
#[test]
fn b16_10_density_boxes_follow_the_tap_target_policy() {
    let (mut app, root) = spawn_sample_with_theme(
        "material-visual-density-touch-targets",
        density_theme(Md3MaterialTapTargetSize::ShrinkWrap),
        false,
    );
    // Needle "tap 48 dp" (not just "tap "): the density readout text
    // ("... tap target 48 dp") also contains "tap " and must not win.
    let tap_box = density_box_for_label(&app, root, "tap 48 dp");
    // Needle "footprint 32": the section title "Live footprint preview"
    // also contains "footprint" and must not win the lookup.
    let footprint_box = density_box_for_label(&app, root, "footprint 32");
    assert_eq!(
        (px_or(tap_box.width, 0.0), px_or(tap_box.height, 0.0)),
        (32.0, 24.0),
        "shrink-wrap tap box must be the 32x24 painted spec, got {:?}x{:?}",
        tap_box.width,
        tap_box.height
    );
    assert_eq!(
        (
            px_or(footprint_box.width, 0.0),
            px_or(footprint_box.height, 0.0)
        ),
        (32.0, 24.0),
        "shrink-wrap footprint must fall back to 32x24"
    );
    activate_label(&mut app, root, "Toggle Padded / ShrinkWrap");
    let tap_box = density_box_for_label(&app, root, "tap 48 dp");
    let footprint_box = density_box_for_label(&app, root, "footprint 48");
    assert_eq!(
        (px_or(tap_box.width, 0.0), px_or(tap_box.height, 0.0)),
        (48.0, 48.0),
        "padded tap box must grow to the 48dp minimum"
    );
    assert_eq!(
        (
            px_or(footprint_box.width, 0.0),
            px_or(footprint_box.height, 0.0)
        ),
        (48.0, 48.0),
        "padded footprint must grow to the enforced 48dp minimum"
    );
}

/// B16-11: the raw/effective width bars had no legend. Labelled texts
/// must name each bar with its current dp value.
#[test]
fn b16_11_breakpoint_bars_are_labelled() {
    let (app, root) = spawn_sample("material-breakpoints-viewport-context");
    let all = all_texts(&app, root);
    assert!(
        all.iter()
            .any(|text| text.starts_with("raw ") && text.contains("850")),
        "missing 'raw 850 dp' bar label in {all:?}"
    );
    assert!(
        all.iter()
            .any(|text| text.starts_with("effective ") && text.contains("850")),
        "missing 'effective 850 dp' bar label in {all:?}"
    );
}

// ---------------------------------------------------------------------------
// Systemic button finding (batch 15 lows, B16-12, batch 17 lows)
// ---------------------------------------------------------------------------

/// Control buttons wrapped their labels mid-pill with uneven heights
/// because the button root (and label) could shrink below intrinsic
/// width (`flex_shrink` default 1) instead of the wrap row moving the
/// whole button to the next line. Every `helpers::action_button` root
/// must opt out of shrinking. Checked on two representative routes
/// (F01 theme-seed and F19 safe-area, whose findings name this pattern).
#[test]
fn systemic_action_buttons_do_not_shrink() {
    for route in [
        "material-theme-seed",
        "material-safe-area-mediaquery-projection",
    ] {
        let (app, root) = spawn_sample(route);
        let buttons = entities_with::<Md3ActionPaintedSurface>(&app, root);
        assert!(
            buttons.len() >= 3,
            "{route}: expected several action buttons"
        );
        for entity in buttons {
            let node = node_of(&app, entity);
            assert_eq!(
                node.flex_shrink, 0.0,
                "{route}: action button {entity:?} must not shrink (flex_shrink={})",
                node.flex_shrink
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Batch 17 (MD3-F19..F26)
// ---------------------------------------------------------------------------

/// F20: all direction chips were hard-wired to `OnPrimary`, making
/// "Middle" (on SecondaryContainer) white-on-lavender. Each chip label
/// must use its paired on-token, bound live.
#[test]
fn f20_middle_chip_uses_on_secondary_container() {
    let (app, root) = spawn_sample("material-direction-locale-rtl");
    for (label, expected) in [
        ("Start", SemanticToken::OnPrimary),
        ("Middle", SemanticToken::OnSecondaryContainer),
        ("End", SemanticToken::OnTertiary),
    ] {
        let entity = find_text(&app, root, label);
        let token = app
            .world()
            .get::<ThemeTextColor>(entity)
            .map(|binding| binding.0);
        assert_eq!(
            token,
            Some(expected),
            "chip {label:?} must be bound to {expected:?}"
        );
    }
}

/// F20: the corner-box caption stuck to the box's top edge (no padding,
/// no centering). The box must inset and center its label.
#[test]
fn f20_corner_box_label_is_inset_and_centered() {
    let (app, root) = spawn_sample("material-direction-locale-rtl");
    let label = find_text(&app, root, "corners [4, 8, 12, 16]");
    let box_node = node_of(&app, parent_of(&app, label));
    assert!(
        px_or(box_node.padding.top, 0.0) >= 6.0,
        "corner box needs top padding, got {:?}",
        box_node.padding.top
    );
    assert_eq!(
        box_node.justify_content,
        JustifyContent::Center,
        "corner box label should be centered"
    );
    assert_eq!(
        box_node.align_items,
        AlignItems::Center,
        "corner box label should be centered"
    );
}

/// F21: the intro promised visible fill/grade/optical-size effects, but
/// those axes were never written to the glyphs. The sample text must not
/// claim them as rendered effects (rendered axes: size, weight, opacity;
/// fill/grade/optical are recorded in the theme/readout), and the
/// toggles must actually write `FontVariations` to the glyphs.
#[test]
fn f21_icon_axes_write_font_variations() {
    let (mut app, root) = spawn_sample("material-icons-material-symbols");
    assert!(
        !all_texts(&app, root)
            .iter()
            .any(|text| text.contains("vary icon theme size, fill")),
        "intro must not promise unrendered fill/grade/optical effects"
    );
    let glyph = entities_with::<Md3ButtonIcon>(&app, root)
        .into_iter()
        .next()
        .expect("an icon glyph entity");
    let variations = |app: &App| {
        app.world()
            .get::<TextFont>(glyph)
            .expect("glyph TextFont")
            .font_variations
            .clone()
    };
    activate_label(&mut app, root, "Toggle fill axis");
    assert_eq!(
        variations(&app),
        FontVariations::builder()
            .set(FontVariationTag::new(b"FILL"), 1.0)
            .set(FontVariationTag::new(b"GRDE"), 0.0)
            .set(FontVariationTag::new(b"opsz"), 48.0)
            .build(),
        "fill toggle must write FILL/GRDE/opsz variations to the glyphs"
    );
    activate_label(&mut app, root, "Cycle grade axis");
    assert_eq!(
        variations(&app),
        FontVariations::builder()
            .set(FontVariationTag::new(b"FILL"), 1.0)
            .set(FontVariationTag::new(b"GRDE"), 200.0)
            .set(FontVariationTag::new(b"opsz"), 48.0)
            .build(),
        "grade cycle must write the GRDE variation"
    );
    activate_label(&mut app, root, "Cycle optical size");
    // Corrected expectation: the sample's pre-existing cycle maps the
    // initial 48 dp to 64 dp (`direction_icons.rs`, optical match), so the
    // first cycle writes opsz 64 — not 24 (24 is the wrap value after 64).
    assert_eq!(
        variations(&app),
        FontVariations::builder()
            .set(FontVariationTag::new(b"FILL"), 1.0)
            .set(FontVariationTag::new(b"GRDE"), 200.0)
            .set(FontVariationTag::new(b"opsz"), 64.0)
            .build(),
        "optical size cycle must write the opsz variation"
    );
}

/// F22: the live-region caption inside the dark InverseSurface panel was
/// printed in the generic `on_surface_variant` caption colour. It must
/// use InverseOnSurface, bound live.
#[test]
fn f22_live_region_caption_uses_inverse_on_surface() {
    let (app, root) = spawn_sample("material-material-accessibility");
    let caption = find_text_containing(&app, root, "Status role + live region");
    let token = app
        .world()
        .get::<ThemeTextColor>(caption)
        .map(|binding| binding.0);
    assert_eq!(
        token,
        Some(SemanticToken::InverseOnSurface),
        "caption on InverseSurface must bind to InverseOnSurface"
    );
}

/// F24: the list viewport height (196dp) sliced the fourth one-line row
/// (56dp pitch) is half. The viewport must be a whole multiple of the
/// 56dp one-line pitch.
#[test]
fn f24_list_viewport_height_is_whole_rows() {
    let (app, root) = spawn_sample("material-list-detail-scaffold");
    let list = entities_with::<Md3ListState>(&app, root)
        .into_iter()
        .next()
        .expect("Md3List root");
    let height = px_or(node_of(&app, list).height, f32::NAN);
    assert!(
        height > 0.0 && (height / 56.0).fract().abs() < 0.001,
        "list viewport height must be a whole number of 56dp rows, got {height}"
    );
}

/// F24: the list spawned with `selected_index(0)` while the demo state
/// had no selection (`detail_visible false`), so Item 0 looked chosen
/// with no detail open and the first "Select next item" re-picked it.
/// The list must start unselected, matching the demo state.
#[test]
fn f24_list_starts_without_a_selection() {
    let (app, root) = spawn_sample("material-list-detail-scaffold");
    let list = entities_with::<Md3ListState>(&app, root)
        .into_iter()
        .next()
        .expect("Md3List root");
    let state = app.world().get::<Md3ListState>(list).expect("Md3ListState");
    assert_eq!(
        state.selected_index, None,
        "list must start unselected while detail_visible is false"
    );
}

/// F25: the "Pin supporting pane" checkbox had no observer — a dead
/// control. Checking it must open the supporting pane (same state the
/// "Toggle supporting pane" button drives).
#[test]
fn f25_pin_checkbox_drives_the_supporting_pane() {
    let (mut app, root) = spawn_sample("material-supporting-pane-scaffold");
    // Corrected lookup: `Md3Checkbox::spawn` returns the state entity and
    // spawns the visible label as a sibling under a shared row, so the
    // label is never a descendant of the state entity. Find the state
    // entity sharing the label's row ancestor instead.
    let label = find_text(&app, root, "Pin supporting pane");
    let checkbox = ancestors(&app, label)
        .into_iter()
        .find_map(|ancestor| {
            children_of(&app, ancestor)
                .into_iter()
                .find(|child| app.world().get::<Md3CheckboxState>(*child).is_some())
        })
        .or_else(|| {
            entities_with::<Md3CheckboxState>(&app, root)
                .into_iter()
                .find(|entity| {
                    ancestors(&app, *entity)
                        .iter()
                        .any(|ancestor| ancestors(&app, label).contains(ancestor))
                })
        })
        .expect("Pin supporting pane checkbox");
    app.world_mut().trigger(Md3CheckboxChanged {
        entity: checkbox,
        state: Md3CheckboxValue::Checked,
    });
    app.world_mut().flush();
    app.update();
    assert!(
        all_texts(&app, root)
            .iter()
            .any(|text| text.contains("supporting_open true")),
        "checking Pin must open the supporting pane; readout: {:?}",
        all_texts(&app, root)
            .into_iter()
            .filter(|t| t.contains("supporting_open"))
            .collect::<Vec<_>>()
    );
}

/// F25: the filled "Primary action" button in the narrow scaled pane
/// wrapped to two lines. Like the control-row buttons, it must not
/// shrink below its intrinsic width.
#[test]
fn f25_primary_action_button_does_not_shrink() {
    let (app, root) = spawn_sample("material-supporting-pane-scaffold");
    let button = button_root(&app, root, "Primary action");
    assert_eq!(
        node_of(&app, button).flex_shrink,
        0.0,
        "Primary action button must not shrink and wrap its label"
    );
}

/// F26: the Filled card (SurfaceContainerHighest) sat on the
/// SurfaceContainerHigh stage with ~6/255 separation and no edge. The
/// feed stage must use a ground tone one step further from the filled
/// card fill (Surface) so the card reads as a card.
#[test]
fn f26_feed_stage_contrasts_with_the_filled_card() {
    let (app, root) = spawn_sample("material-feed-scaffold");
    // The feed grid is the only grid-template node; its parent is the stage.
    let grid = all_entities(&app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Node>(*entity)
                .is_some_and(|node| !node.grid_template_columns.is_empty())
        })
        .expect("feed grid");
    let stage = parent_of(&app, grid);
    let stage_token = app
        .world()
        .get::<ThemeBackgroundColor>(stage)
        .map(|binding| binding.0);
    assert_eq!(
        stage_token,
        Some(SemanticToken::Surface),
        "feed stage ground should be Surface, not one step from the filled card fill"
    );
}

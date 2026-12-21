//! Audit Batch 18 (material actions, MD3-A01…A09) sample-level regression
//! tests. Each test spawns the real sample route headlessly (sample runtime
//! plugins, real fonts) and asserts the sample-side fix for one finding:
//! pinned widths, per-segment selection flags, toggle constraints,
//! captioned sections, and explanatory captions. Shared-widget root causes
//! behind the same findings are pinned separately in
//! `crates/bevy_ui_material/tests/audit_material_actions.rs`.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::default_trait_access,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::{FlexDirection, MinimalPlugins, Node, Text, Time, Val, Virtual};
use bevy::time::TimeUpdateStrategy;
use bevy_ui_material::components::actions::buttons::CommonButton;
use bevy_ui_material::components::actions::{Md3ToggleButtonCell, SegmentedButton, ToggleButtons};
use bevy_ui_material::{Md3MaterialTapTargetSize, Md3Theme, Md3VisualDensity};
use widget_samples::runtime::{SampleContext, SampleEnv};
use widget_samples::samples::spawn as spawn_sample;

/// Builds the headless sample app (mirrors `runtime::run` without a window),
/// spawns `route`, settles a few frames, and returns the app.
fn sample_app(route: &str) -> App {
    use bevy::asset::AssetApp as _;
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::camera::visibility::VisibilityPlugin,
        bevy::asset::AssetPlugin::default(),
        bevy::input::InputPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy_ui_foundation::UiFoundationPlugin,
        bevy_ui_material::Md3Plugin,
    ));
    app.init_asset::<bevy::image::Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
    app.init_asset::<bevy::mesh::Mesh>();
    app.init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();
    // Pin the standard-density theme the geometry expectations use.
    let mut theme = app.world().resource::<Md3Theme>().clone();
    theme.visual_density = Md3VisualDensity::STANDARD;
    theme.material_tap_target_size = Md3MaterialTapTargetSize::Padded;
    app.insert_resource(theme.clone());
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));

    // Real fonts, installed like the sample runtime.
    {
        use bevy::asset::AssetId;
        use bevy::text::Font;
        let _ = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<Font>>()
            .insert(
                AssetId::default(),
                Font::from_bytes(
                    include_bytes!("../../../assets/fonts/Inter-Variable.ttf").to_vec(),
                ),
            );
        let inter = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<Font>>()
            .add(Font::from_bytes(
                include_bytes!("../../../assets/fonts/Inter-Variable.ttf").to_vec(),
            ));
        let material = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<Font>>()
            .add(Font::from_bytes(
                include_bytes!("../../../assets/fonts/MaterialSymbolsRounded.ttf").to_vec(),
            ));
        app.world_mut()
            .insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter));
        app.world_mut()
            .insert_resource(bevy_ui_material::Md3IconFontOverride::new(material));
    }

    app.update(); // prime the real-clock baseline

    let env = SampleEnv::default();
    #[cfg(feature = "runtime-cupertino")]
    let cupertino_theme = bevy_ui_cupertino::CupertinoThemeData::default();
    let parent = app
        .world_mut()
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            width: Val::Px(900.0),
            height: Val::Px(1200.0),
            ..Node::default()
        })
        .id();
    {
        let mut commands = app.world_mut().commands();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent,
            env: &env,
            md3_theme: &theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &cupertino_theme,
        };
        assert!(spawn_sample(route, &mut cx), "route {route} spawned");
    }
    app.world_mut().flush();
    for _ in 0..3 {
        app.update();
    }
    app
}

/// All `Text` contents currently in the world.
fn all_texts(app: &mut App) -> Vec<String> {
    let mut query = app.world_mut().query::<&Text>();
    query.iter(app.world()).map(|text| text.0.clone()).collect()
}

fn any_text_contains(app: &mut App, needle: &str) -> bool {
    all_texts(app)
        .iter()
        .any(|text| text.to_lowercase().contains(needle))
}

// ---------------------------------------------------------------------------
// A01-1 (sample side): the multi-word toggle/disabled common buttons pin a
// minimum width so their labels cannot shrink to first-word min-content.
// ---------------------------------------------------------------------------
#[test]
fn a01_1_common_sample_pins_multiline_button_widths() {
    let mut app = sample_app("material-md3commonbutton");
    let specs: Vec<(String, Option<f32>)> = {
        let mut query = app.world_mut().query::<&CommonButton>();
        query
            .iter(app.world())
            .filter_map(|button| {
                button
                    .label
                    .clone()
                    .map(|label| (label, button.minimum_width_dp))
            })
            .collect()
    };
    for label in [
        "Star on",
        "Star off",
        "Disabled filled",
        "Disabled outlined",
    ] {
        let width = specs
            .iter()
            .find(|(text, _)| text == label)
            .map(|(_, width)| *width)
            .unwrap_or(None);
        assert!(
            width.is_some_and(|width| width >= 120.0),
            "A01-1: sample button {label:?} must pin a minimum width \
             that fits its full label (got {width:?})"
        );
    }
}

// ---------------------------------------------------------------------------
// A03-1 (doc + sample): the docs no longer promise dimming, and the sample
// explains that a disabled FAB paints like an enabled one.
// ---------------------------------------------------------------------------
#[test]
fn a03_1_fab_doc_does_not_promise_dimming() {
    let doc = include_str!("../../../docs/src/material/md3fab.md");
    assert!(
        !doc.contains("dims and blocks"),
        "A03-1: md3fab.md must not claim .disabled(true) dims the FAB"
    );
    assert!(
        doc.contains("painting with the enabled colours"),
        "A03-1: md3fab.md must describe the Flutter-parity painting"
    );
}

#[test]
fn a03_1_fab_sample_explains_disabled_painting() {
    let mut app = sample_app("material-md3fab");
    assert!(
        any_text_contains(&mut app, "paints like an enabled"),
        "A03-1: FAB sample must explain the disabled painting; texts: {:?}",
        all_texts(&mut app)
    );
}

// ---------------------------------------------------------------------------
// A04-1 (sample side): single-word collapsible labels cannot wrap at a
// space; A04-3: the icon-only collapsed state is identified in the sample.
// ---------------------------------------------------------------------------
#[test]
fn a04_1_extended_sample_uses_single_word_collapsible_labels() {
    let mut app = sample_app("material-md3extendedfab");
    let texts = all_texts(&mut app);
    assert!(
        texts.iter().any(|text| text == "Expanded") && texts.iter().any(|text| text == "Collapsed"),
        "A04-1: collapsible sample FABs must use single-word labels; texts: {texts:?}"
    );
    assert!(
        !texts.iter().any(|text| text == "Collapsible on"),
        "A04-1: two-word label 'Collapsible on' wraps in the sample"
    );
}

#[test]
fn a04_3_collapsed_fab_is_identified_in_sample() {
    let mut app = sample_app("material-md3extendedfab");
    assert!(
        any_text_contains(&mut app, "icon only"),
        "A04-3: sample must identify the collapsed icon-only FAB; texts: {:?}",
        all_texts(&mut app)
    );
}

// ---------------------------------------------------------------------------
// A05-1 / A05-3 (sample): the three FAB menus live in their own captioned
// sections so trigger/actions/close stay grouped under Closed/Open/Disabled.
// ---------------------------------------------------------------------------
#[test]
fn a05_1_fab_menu_sample_captions_each_menu_state() {
    let mut app = sample_app("material-md3fabmenu");
    let texts = all_texts(&mut app);
    for caption in ["Closed", "Open"] {
        assert!(
            texts.iter().any(|text| text == caption),
            "A05-1: FAB menu sample needs a {caption:?} caption; texts: {texts:?}"
        );
    }
}

#[test]
fn a05_3_disabled_fab_menu_is_captioned_in_sample() {
    let mut app = sample_app("material-md3fabmenu");
    let texts = all_texts(&mut app);
    assert!(
        texts.iter().any(|text| text == "Disabled"),
        "A05-3: disabled FAB menu must be captioned so it differs from the closed one; \
         texts: {texts:?}"
    );
}

// ---------------------------------------------------------------------------
// A07-1 (sample side): initial selection via per-segment flags reserves
// the selected-icon slot in the spawn-time width measurement.
// ---------------------------------------------------------------------------
#[test]
fn a07_1_segmented_sample_reserves_selected_icon_slot() {
    let mut app = sample_app("material-md3segmentedbutton");
    let raw_groups: Vec<(Entity, Vec<usize>, Vec<String>)> = {
        let mut query = app.world_mut().query::<(Entity, &SegmentedButton)>();
        query
            .iter(app.world())
            .map(|(entity, spec)| {
                let labels = spec
                    .segments
                    .iter()
                    .filter_map(|segment| segment.label.clone())
                    .collect();
                (entity, spec.selected.clone(), labels)
            })
            .collect()
    };
    let groups: Vec<(Vec<usize>, Vec<String>, f32)> = raw_groups
        .iter()
        .map(|(entity, selected, labels)| {
            let width = match app.world().get::<Node>(*entity).expect("group node").width {
                Val::Px(width) => width,
                other => panic!("expected fixed group width, got {other:?}"),
            };
            (selected.clone(), labels.clone(), width)
        })
        .collect();
    let single = groups
        .iter()
        .find(|(selected, labels, _)| {
            selected == &[1] && labels.iter().any(|label| label == "Month")
        })
        .expect("single-select Day/Week/Month group");
    assert!(
        single.2 >= 260.0,
        "A07-1: single-select sample group width {} must reserve the checkmark slot",
        single.2
    );
    let multi = groups
        .iter()
        .find(|(selected, _, _)| selected == &[0, 2])
        .expect("multi-select group");
    assert!(
        multi.2 >= 340.0,
        "A07-1: multi-select sample group width {} must reserve both icon slots",
        multi.2
    );
}

// ---------------------------------------------------------------------------
// A08-1 (sample side): the sample calls out the transparent Elevated/Text
// trigger so the floating arrow reads as intentional.
// ---------------------------------------------------------------------------
#[test]
fn a08_1_split_sample_explains_docked_trigger() {
    let mut app = sample_app("material-md3splitbutton");
    assert!(
        any_text_contains(&mut app, "dock with a flat container"),
        "A08-1: split-button sample must explain the docked flat trigger container; texts: {:?}",
        all_texts(&mut app)
    );
}

// ---------------------------------------------------------------------------
// A09-1 (sample side): horizontal toggle groups pin per-cell minimum
// widths sized to their longest icon+label content.
// ---------------------------------------------------------------------------
#[test]
fn a09_1_toggle_sample_cells_are_wide_enough() {
    let mut app = sample_app("material-md3togglebuttons");
    // (disabled, vertical, cell labels, cell min_widths)
    let raw_specs: Vec<ToggleButtons> = {
        let mut query = app.world_mut().query::<&ToggleButtons>();
        query.iter(app.world()).cloned().collect()
    };
    let groups: Vec<(bool, bool, Vec<Option<String>>, Vec<f32>)> = raw_specs
        .iter()
        .map(|spec| {
            let mut labels = Vec::new();
            let mut widths = Vec::new();
            for item in &spec.items {
                let cell = app.world().get::<Md3ToggleButtonCell>(*item).expect("cell");
                labels.push(cell.label.clone());
                widths.push(
                    match app.world().get::<Node>(*item).expect("cell node").min_width {
                        Val::Px(width) => width,
                        other => panic!("expected px min_width, got {other:?}"),
                    },
                );
            }
            (spec.disabled, spec.vertical, labels, widths)
        })
        .collect();
    let check = |groups: &Vec<(bool, bool, Vec<Option<String>>, Vec<f32>)>,
                 pick: &dyn Fn(&(bool, bool, Vec<Option<String>>, Vec<f32>)) -> bool,
                 minimum: f32,
                 what: &str| {
        let group = groups
            .iter()
            .find(|group| pick(group))
            .unwrap_or_else(|| panic!("A09-1: {what} group not found in {groups:?}"));
        assert!(
            group.3.iter().all(|width| *width >= minimum),
            "A09-1: {what} sample cells must be at least {minimum}px wide (got {:?})",
            group.3
        );
    };
    check(
        &groups,
        &|g| {
            !g.0 && !g.1
                && g.2
                    .iter()
                    .any(|label| label.as_deref() == Some("Favourite"))
        },
        120.0,
        "multi-select horizontal",
    );
    check(
        &groups,
        &|g| !g.0 && !g.1 && g.2.iter().any(|label| label.as_deref() == Some("Week")),
        88.0,
        "single-select horizontal",
    );
    check(&groups, &|g| g.0, 88.0, "disabled");
}

// ---------------------------------------------------------------------------
// Guard against accidental label-height regressions in the remaining
// sample routes touched above: every spawned route still renders text.
// ---------------------------------------------------------------------------
#[test]
fn sample_routes_render_text() {
    for route in [
        "material-md3commonbutton",
        "material-md3fab",
        "material-md3fabmenu",
        "material-md3segmentedbutton",
        "material-md3togglebuttons",
    ] {
        let mut app = sample_app(route);
        assert!(!all_texts(&mut app).is_empty(), "{route} renders text");
    }
}

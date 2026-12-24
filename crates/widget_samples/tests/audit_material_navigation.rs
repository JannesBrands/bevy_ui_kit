//! Regression tests for the Batch-22 Material navigation sample audit.
//!
//! Each test spawns one sample route headlessly (no window/GPU) and pins
//! the sample-level presentation contract: control buttons must not
//! shrink/wrap their labels inside the wrapping control row
//! (B-22-03/06/07/10/13/17/18), stage sizes must match the hosted
//! widget sizes (B-22-09/12/14), closed modal stages must say they are
//! closed (B-22-08/11), wrapping rows top-align their cells
//! (B-22-05/07/09), and the search app-bar sample supplies its leading
//! search icon (part of B-22-01).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![cfg(feature = "runtime-material")]
#![allow(clippy::expect_used, clippy::panic)]

use bevy::app::App;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::With;
use bevy::prelude::*;
use bevy_ui_material::components::actions::IconButton;
use bevy_ui_material::components::navigation::Md3AppBarSearchField;
use bevy_ui_material::{Md3IconId, Md3Plugin, Md3Theme};

use widget_samples::runtime::{SampleContext, SampleEnv};

fn sample_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.add_plugins(AssetPlugin::default());
    app.insert_resource(Assets::<Mesh>::default());
    app.insert_resource(Assets::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>::default());
    app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
    app.add_plugins(Md3Plugin);
    app
}

/// Spawns `route` under a fresh root and flushes commands (no frame:
/// node/text components are inspected exactly as authored).
fn spawn_sample(route: &str) -> App {
    let mut app = sample_app();
    let theme = app.world().resource::<Md3Theme>().clone();
    #[cfg(feature = "runtime-cupertino")]
    let cupertino_theme = bevy_ui_cupertino::CupertinoThemeData::default();
    let env = SampleEnv::default();
    {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(960.0),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .id();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            md3_theme: &theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &cupertino_theme,
        };
        assert!(
            widget_samples::samples::material::navigation::spawn(route, &mut cx),
            "unknown sample route {route}"
        );
    }
    app.world_mut().flush();
    app
}

const fn px(val: Val) -> Option<f32> {
    match val {
        Val::Px(v) => Some(v),
        _ => None,
    }
}

fn node_of(app: &App, entity: Entity) -> Option<Node> {
    app.world().entity(entity).get::<Node>().cloned()
}

fn parent_of(app: &App, entity: Entity) -> Option<Entity> {
    app.world()
        .entity(entity)
        .get::<ChildOf>()
        .map(ChildOf::parent)
}

fn ancestors(app: &App, mut entity: Entity) -> Vec<Entity> {
    let mut out = Vec::new();
    while let Some(parent) = parent_of(app, entity) {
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

fn text_entity(app: &mut App, label: &str) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Text)>();
    query
        .iter(world)
        .find(|(_, text)| text.0 == label)
        .expect("label text entity")
        .0
}

fn all_texts(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut query = world.query::<&Text>();
    query.iter(world).map(|text| text.0.clone()).collect()
}

/// `(width, height)` of every `helpers::stage` node: fixed pixel size
/// with `min_height == height`, clipped and framed by a 1 px border.
fn stage_sizes(app: &mut App) -> Vec<(f32, f32)> {
    let world = app.world_mut();
    let mut query = world.query::<&Node>();
    let mut sizes: Vec<(f32, f32)> = query
        .iter(world)
        .filter_map(|node| {
            let (w, h) = (px(node.width)?, px(node.height)?);
            (px(node.min_height) == Some(h)
                && node.overflow == Overflow::clip()
                && node.border == UiRect::all(Val::Px(1.0)))
            .then_some((w, h))
        })
        .collect();
    sizes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    sizes
}

/// B-22-03 (+06/07/10/13/17/18): the sample control buttons live in a
/// wrapping row; the button root must refuse to shrink
/// (`flex_shrink == 0`) so the row wraps the whole button onto the next
/// line instead of squeezing the label into a narrow multi-line pill.
#[test]
fn action_buttons_do_not_shrink_inside_the_wrap_row() {
    for (route, label) in [
        (
            "material-md3scaffoldmessenger",
            "Show floating with action and close",
        ),
        ("material-md3tabs", "Select last tab"),
        ("material-md3appbar", "Toggle medium bar scrolled"),
        ("material-md3navigationrail", "Toggle modal rail"),
        ("material-md3navigationdrawer", "Toggle modal drawer"),
        ("material-md3scaffold", "Move FAB"),
        ("material-md3tabbarview", "Previous page"),
    ] {
        let mut app = spawn_sample(route);
        let text = text_entity(&mut app, label);
        let button = ancestors(&app, text)
            .into_iter()
            .find(|ancestor| {
                parent_of(&app, *ancestor)
                    .and_then(|parent| node_of(&app, parent))
                    .is_some_and(|node| node.flex_wrap == FlexWrap::Wrap)
            })
            .unwrap_or_else(|| panic!("{label} button root above the wrap row"));
        let node = node_of(&app, button).expect("button root node");
        assert_eq!(
            node.flex_shrink, 0.0,
            "{label} ({route}) must not shrink in the wrap row"
        );
    }
}

/// B-22-09: rail stages must be exactly the rail widths — collapsed
/// rails are 80 dp and the expanded rail is 256 dp (docs:
/// `md3navigationrail.md`); a wider stage leaves a grey strip beside
/// the rail.
#[test]
fn rail_stage_widths_match_the_rail_widths() {
    let mut app = spawn_sample("material-md3navigationrail");
    let widths: Vec<f32> = stage_sizes(&mut app).iter().map(|(w, _)| *w).collect();
    assert_eq!(widths, vec![80.0, 80.0, 256.0, 256.0]);
}

/// B-22-12: drawer stages must match the drawer widths — the standard
/// drawer is 304 dp and the sample's modal drawer is configured at
/// 280 dp (`width_dp(280.0)`).
#[test]
fn drawer_stage_widths_match_the_drawer_widths() {
    let mut app = spawn_sample("material-md3navigationdrawer");
    let widths: Vec<f32> = stage_sizes(&mut app).iter().map(|(w, _)| *w).collect();
    assert_eq!(widths, vec![280.0, 304.0]);
}

/// B-22-14: drawer-header stages must fit the documented header block
/// (161 dp + 8 dp bottom margin = 169 dp), not leave a ~40 px empty
/// strip below the divider.
#[test]
fn drawer_header_stage_heights_fit_the_header_block() {
    let mut app = spawn_sample("material-md3navigationdrawerheader");
    let heights: Vec<f32> = stage_sizes(&mut app).iter().map(|(_, h)| *h).collect();
    assert_eq!(heights, vec![169.0, 169.0]);
}

/// B-22-09 (alignment part): wrapping rows must top-align their cells
/// so captions of side-by-side stages sit on one line even when the
/// cells have different heights.
#[test]
fn wrap_rows_top_align_their_cells() {
    let mut app = spawn_sample("material-md3navigationrail");
    let world = app.world_mut();
    let mut query = world.query::<&Node>();
    let rows: Vec<Node> = query
        .iter(world)
        .filter(|node| {
            node.flex_wrap == FlexWrap::Wrap && node.flex_direction == FlexDirection::Row
        })
        .cloned()
        .collect();
    assert!(!rows.is_empty(), "expected wrapping rows");
    assert!(
        rows.iter()
            .all(|node| node.align_items == AlignItems::FlexStart),
        "wrap rows must top-align cells, got {:?}",
        rows.iter().map(|n| n.align_items).collect::<Vec<_>>()
    );
}

/// B-22-08: the modal rail starts closed (hidden, spec-conform), so
/// its empty stage caption must disclose the closed state instead of
/// presenting a blank grey panel as the specimen.
#[test]
fn modal_rail_caption_discloses_the_closed_state() {
    let mut app = spawn_sample("material-md3navigationrail");
    assert!(
        all_texts(&mut app)
            .iter()
            .any(|t| t.contains("Modal expansion") && t.contains("closed")),
        "modal rail caption must say it starts closed"
    );
}

/// B-22-11: same for the initially closed modal drawer: the caption
/// must disclose it instead of promising a visible divider/badge/
/// disabled entry in the untouched screenshot.
#[test]
fn modal_drawer_caption_discloses_the_closed_state() {
    let mut app = spawn_sample("material-md3navigationdrawer");
    assert!(
        all_texts(&mut app)
            .iter()
            .any(|t| t.contains("Modal drawer") && t.contains("closed")),
        "modal drawer caption must say it starts closed"
    );
}

/// B-22-01 (sample part): the search app-bar sample must supply its
/// leading search icon inside the embedded search field; the shared
/// stack height/hint placement defects are covered by the
/// `bevy_ui_material` audit tests.
#[test]
fn search_app_bar_sample_supplies_a_leading_search_icon() {
    let mut app = spawn_sample("material-md3appbar");
    let field = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Md3AppBarSearchField>>();
        let fields: Vec<Entity> = query.iter(world).collect();
        assert_eq!(fields.len(), 1, "expected one embedded search field");
        fields[0]
    };
    let has_search_icon = descendants(&app, field).iter().any(|entity| {
        app.world()
            .entity(*entity)
            .get::<IconButton>()
            .is_some_and(|button| matches!(button.icon, Md3IconId::Search))
    });
    assert!(
        has_search_icon,
        "embedded search field must contain the leading Search icon button"
    );
}

/// B-22-08 (docs part): the rail doc's Try-it must not list the modal
/// rail among the visible specimens to compare; the rail starts
/// closed/hidden and only appears via the toggle.
#[test]
fn rail_doc_discloses_the_modal_rail_starts_closed() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/src/material/md3navigationrail.md");
    let doc = std::fs::read_to_string(&path).expect("rail doc");
    let try_it = doc
        .split("## Try it")
        .nth(1)
        .expect("Try it section")
        .split("##")
        .next()
        .expect("Try it body");
    assert!(
        try_it.contains("initially closed"),
        "Try it must disclose the modal rail starts closed: {try_it}"
    );
}

/// Regression for #176: Bevy clips to a rectangle only, so a rounded preview
/// frame lets its children paint over the corners of its border.
#[test]
fn scaffold_preview_frames_are_square() {
    let mut app = spawn_sample("material-md3scaffold");
    let mut query = app.world_mut().query::<(&Node, &BorderColor)>();
    let radii: Vec<BorderRadius> = query
        .iter(app.world())
        .filter(|(node, _)| {
            node.overflow == Overflow::clip() && node.border == UiRect::all(Val::Px(1.0))
        })
        .map(|(node, _)| node.border_radius)
        .collect();
    assert!(!radii.is_empty(), "expected a clipped preview frame");
    assert!(
        radii
            .iter()
            .all(|radius| *radius == BorderRadius::default()),
        "{radii:?}"
    );
}

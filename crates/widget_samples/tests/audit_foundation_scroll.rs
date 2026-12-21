//! Regression tests for the foundation/scroll widget-sample audit
//! (batches 09 + 10): FND-S05 panic, FND-S09 nested-header shrink,
//! FND-S12 pinned-track documentation, FND-S18 "square tiles" intro text,
//! FND-S20 floating-header label, and FND-S23 restoration caption.
//!
//! Each test spawns the real sample route headlessly and checks the
//! spawned ECS state (text content, laid-out sizes, scrollbar state)
//! against the behaviour its documentation promises.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![cfg(feature = "cat-foundation-scroll")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use bevy::asset::AssetApp as _;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::prelude::*;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::{ComputedNode, widget::Text};
use bevy::window::{PrimaryWindow, Window, WindowResolution};
use widget_samples::runtime::{SampleContext, SampleEnv};

/// Headless app mirroring the foundation integration-test harness:
/// real `UiPlugin` layout, frozen zero clock, primed once.
fn headless_app() -> App {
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
    ));
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.world_mut().spawn((
        Window {
            resolution: WindowResolution::new(960, 1200),
            ..default()
        },
        PrimaryWindow,
    ));
    // Prime every system once against the empty world.
    app.update();
    app
}

/// Spawns a sample route under a fixed-size root and flushes commands.
fn spawn_sample(app: &mut App, route: &str) -> Entity {
    let env = SampleEnv::default();
    #[cfg(feature = "runtime-material")]
    let md3_theme = bevy_ui_material::Md3Theme::default();
    #[cfg(feature = "runtime-cupertino")]
    let cupertino_theme = bevy_ui_cupertino::CupertinoThemeData::default();
    let root = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(960.0),
            height: Val::Px(1200.0),
            ..default()
        })
        .id();
    app.world_mut().flush();
    {
        let mut commands = app.world_mut().commands();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            #[cfg(feature = "runtime-material")]
            md3_theme: &md3_theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &cupertino_theme,
        };
        assert!(
            widget_samples::samples::spawn(route, &mut cx),
            "route {route} should spawn"
        );
    }
    app.world_mut().flush();
    root
}

fn settle(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// Every `Text` string in the subtree below `root` (root included).
fn all_texts(app: &App, root: Entity) -> Vec<String> {
    let mut texts = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(text) = app.world().get::<Text>(entity) {
            texts.push(text.0.clone());
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            for child in children.iter() {
                stack.push(child);
            }
        }
    }
    texts
}

/// First entity in the subtree whose text equals `needle` exactly.
fn find_text_entity(app: &App, root: Entity, needle: &str) -> Option<Entity> {
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if app
            .world()
            .get::<Text>(entity)
            .is_some_and(|text| text.0 == needle)
        {
            return Some(entity);
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            for child in children.iter() {
                stack.push(child);
            }
        }
    }
    None
}

fn parent_of(app: &App, entity: Entity) -> Option<Entity> {
    app.world().get::<ChildOf>(entity).map(ChildOf::parent)
}

/// First ancestor of `entity` (walking `ChildOf` links) carrying `C`.
fn ancestor_with<C: Component>(app: &App, entity: Entity) -> Option<Entity> {
    let mut current = parent_of(app, entity);
    while let Some(parent) = current {
        if app.world().get::<C>(parent).is_some() {
            return Some(parent);
        }
        current = parent_of(app, parent);
    }
    None
}

fn computed_size(app: &App, entity: Entity) -> Vec2 {
    let computed = app
        .world()
        .entity(entity)
        .get::<ComputedNode>()
        .expect("laid-out node");
    computed.size() * computed.inverse_scale_factor()
}

/// FND-S05 (High): the notification readout system used two
/// `Query<&mut Text, With<_>>` parameters, which Bevy rejects with a
/// B0001 conflict panic at system initialisation. Running the sample
/// must not panic, and both live readouts must be written.
#[test]
fn s05_notification_readout_system_runs_without_conflict_panic() {
    let mut app = headless_app();
    let root = spawn_sample(&mut app, "foundation-scrollnotification-metrics");
    // Panics here (error[B0001]) before the fix.
    settle(&mut app, 3);
    let texts = all_texts(&app, root);
    assert!(
        texts.iter().any(|t| t.starts_with("Last:")),
        "event readout should be updated by the system, got: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.starts_with("Metrics: pixels")),
        "metrics readout should be updated by the system, got: {texts:?}"
    );
}

/// FND-S09 (Medium): the outer header is declared 120 px and the inner
/// view 260 px, but as flex children of the 260 px outer viewport they
/// shrank proportionally (82 px / 178 px in the audit screenshot).
/// Both must keep their declared heights after layout.
#[test]
fn s09_nested_header_and_inner_keep_declared_heights() {
    let mut app = headless_app();
    let root = spawn_sample(&mut app, "foundation-nestedscrollcoordinator");
    settle(&mut app, 6);

    let header_text = find_text_entity(&app, root, "Outer collapsible header · 120 px")
        .expect("header label spawned");
    let header = parent_of(&app, header_text).expect("header container");
    let header_size = computed_size(&app, header);
    assert!(
        (header_size.y - 120.0).abs() <= 2.0,
        "header should paint at its declared 120 px, got {} px",
        header_size.y
    );

    let inner_row = find_text_entity(&app, root, "Inner row 01").expect("inner row spawned");
    let inner = ancestor_with::<bevy_ui_foundation::ScrollViewState>(&app, inner_row)
        .expect("inner scroll view root");
    let inner_size = computed_size(&app, inner);
    assert!(
        (inner_size.y - 260.0).abs() <= 2.0,
        "inner view should keep its declared 260 px height, got {} px",
        inner_size.y
    );
}

/// FND-S12 (Low, documentation): the VirtualGridView sample pins the
/// scrollbar track, but the foundation default track colour is fully
/// transparent, so nothing is painted. The doc must say so instead of
/// promising a visible track that "shows the scroll range".
#[test]
fn s12_virtualgrid_doc_matches_transparent_pinned_track() {
    let mut app = headless_app();
    let root = spawn_sample(&mut app, "foundation-virtualgridview");
    settle(&mut app, 3);

    // Behavioural fact: the grid's scrollbar track colour is transparent.
    let mut grid_query = app
        .world_mut()
        .query_filtered::<Entity, With<bevy_ui_foundation::VirtualGridState>>();
    let grid = grid_query
        .iter(app.world())
        .next()
        .expect("virtual grid root spawned");
    let mut track_query = app.world_mut().query_filtered::<(
        Entity,
        &ChildOf,
        &bevy_ui_foundation::scroll::ScrollbarVisibility,
    ), With<bevy_ui_foundation::ScrollViewScrollbarTrack>>(
    );
    let track_alpha = track_query
        .iter(app.world())
        .find_map(|(_, child_of, visibility)| {
            (child_of.parent() == grid).then_some(visibility.track_color.alpha())
        })
        .expect("grid scrollbar track spawned");
    assert_eq!(
        track_alpha, 0.0,
        "foundation default track colour should be fully transparent \
         (the sample sets no track colour)"
    );

    // Documentation must describe that fact, not promise a painted track.
    let doc_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/src/foundation/virtualgridview.md");
    let doc = std::fs::read_to_string(&doc_path).expect("virtualgridview doc readable");
    assert!(
        !doc.contains("pinned track shows the scroll range"),
        "doc must not promise a visible track while the track colour is transparent"
    );
    assert!(
        doc.contains("transparent") && doc.contains("pinned") && doc.contains("thumb"),
        "doc should state that the pinned track is transparent and only the thumb paints"
    );
    let _ = root;
}

/// FND-S18 (Medium): the SliverGrid intro claims "72 square tiles",
/// but the delegate pins `main_axis_extent_px: Some(58.0)` over a
/// 760 px cross axis, so tiles are ~186 x 58 px rectangles. The intro
/// text must not call them square.
#[test]
fn s18_slivergrid_intro_does_not_claim_square_tiles() {
    let mut app = headless_app();
    let root = spawn_sample(&mut app, "foundation-slivergrid");
    settle(&mut app, 3);
    let texts = all_texts(&app, root);
    assert!(
        !texts.iter().any(|t| t.contains("square tiles")),
        "intro must not describe the rectangular 58 px tiles as square, got: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("72") && t.contains("tiles")),
        "intro should still describe the 72 tiles, got: {texts:?}"
    );
}

/// FND-S20 (Low): the floating header is labelled "96 -> 44 px", but a
/// floating header scrolls off (its paint extent clamps to 0) and
/// reveals on reverse scroll; it never sits visible at 44 px. Only the
/// pinned header shrinks to a visible 44 px. The floating label and
/// the shared intro must not claim a visible 44 px end height.
#[test]
fn s20_floating_header_label_does_not_claim_visible_44px_shrink() {
    let mut app = headless_app();
    let root = spawn_sample(&mut app, "foundation-sliverpersistentheader");
    settle(&mut app, 4);
    let texts = all_texts(&app, root);

    let floating_label = texts
        .iter()
        .find(|t| t.starts_with("Floating header"))
        .expect("floating header label materialized");
    assert!(
        !floating_label.contains("44 px"),
        "floating header never rests at a visible 44 px, got: {floating_label:?}"
    );
    assert!(
        !texts
            .iter()
            .any(|t| t.contains("both shrink from 96 to 44")),
        "intro must not claim both headers shrink to a visible 44 px, got: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("scrolls off") || t.contains("reveals on reverse")),
        "floating behaviour (scrolls off / reveals) should be described, got: {texts:?}"
    );
}

/// FND-S23 (Low): the head caption says one press will "despawn and
/// respawn both views", but the toggle handler despawns on the first
/// press and respawns only on the second. The caption must describe
/// the two-press toggle.
#[test]
fn s23_restoration_caption_describes_two_press_toggle() {
    let mut app = headless_app();
    let root = spawn_sample(&mut app, "foundation-scroll-restoration");
    settle(&mut app, 3);
    let texts = all_texts(&app, root);
    assert!(
        !texts
            .iter()
            .any(|t| t.contains("press the button to despawn and respawn both views")),
        "caption must not promise despawn+respawn from a single press, got: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("once") && t.contains("despawn") && t.contains("again")),
        "caption should say press once to despawn and again to respawn, got: {texts:?}"
    );
}

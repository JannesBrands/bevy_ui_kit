//! Regression tests for issue #61: an open context menu at rest must
//! not rewrite its layout, transforms, opacity, shadow, or scrim on
//! every frame. The step system used to paint unconditionally while
//! mounted, so `Changed<Node>` matched the sheet each frame.
//!
//! The probe runs in `Last` and counts, per frame, the entities the
//! step system paints (anchor, preview surface, sheet, portal scrim)
//! whose components changed during `Update`.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use std::time::Duration;

use bevy::app::{App, Last};
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Changed, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::{Val, Vec2};
use bevy::text::{FontSize, TextFont};
use bevy::ui::{BackgroundColor, BoxShadow, ComputedNode, Node, UiGlobalTransform, UiTransform};

use bevy_ui_cupertino::components::actions::{
    CUPERTINO_CONTEXT_MENU_OPEN_SCALE, CupertinoContextMenu, CupertinoContextMenuAction,
    CupertinoContextMenuPhase, CupertinoContextMenuState,
};
use bevy_ui_cupertino::foundation::{GestureLongPressed, UiOpacity};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{actions_test_app, assert_close, menu_state, root, text_child, tick};
use super::spawn_menu;

/// Per-frame `Changed` counts over the entities the context-menu step
/// system paints. `background` covers the portal scrim only (the sheet
/// background is owned by the theme colour sync, not the step system).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    node: usize,
    transform: usize,
    opacity: usize,
    background: usize,
    shadow: usize,
    state: usize,
    preview_font: usize,
}

/// Probe bookkeeping: the painted entities plus the per-frame counts.
#[derive(Resource, Default)]
struct IdleProbe {
    targets: Vec<Entity>,
    portal: Option<Entity>,
    preview_label: Option<Entity>,
    per_frame: Vec<Counts>,
}

fn probe_idle(
    nodes: Query<Entity, Changed<Node>>,
    transforms: Query<Entity, Changed<UiTransform>>,
    opacities: Query<Entity, Changed<UiOpacity>>,
    backgrounds: Query<Entity, Changed<BackgroundColor>>,
    shadows: Query<Entity, Changed<BoxShadow>>,
    fonts: Query<Entity, Changed<TextFont>>,
    states: Query<
        (),
        (
            With<CupertinoContextMenuState>,
            Changed<CupertinoContextMenuState>,
        ),
    >,
    mut probe: ResMut<IdleProbe>,
) {
    let targets = &probe.targets;
    let count = |entities: Vec<Entity>| entities.iter().filter(|e| targets.contains(e)).count();
    let counts = Counts {
        node: count(nodes.iter().collect()),
        transform: count(transforms.iter().collect()),
        opacity: count(opacities.iter().collect()),
        background: backgrounds
            .iter()
            .filter(|entity| Some(entity) == probe.portal.as_ref())
            .count(),
        shadow: count(shadows.iter().collect()),
        state: states.iter().count(),
        preview_font: fonts
            .iter()
            .filter(|entity| Some(*entity) == probe.preview_label)
            .count(),
    };
    probe.per_frame.push(counts);
}

/// The menu's painted entities: anchor, preview surface, sheet, portal.
struct MenuParts {
    anchor: Entity,
    surface: Entity,
    label: Entity,
    sheet: Entity,
    portal: Entity,
}

fn probe_app() -> App {
    let mut app = actions_test_app();
    app.insert_resource(IdleProbe::default());
    app.add_systems(Last, probe_idle);
    app
}

/// Fakes the layout pass (no `UiPlugin` in this harness): a 400x800
/// portrait screen, a 100x100 anchor centred at (200, 200), and a
/// 250x100 sheet — the final rect is left 75, top 220.
fn fake_layout(app: &mut App, parts: &MenuParts) {
    app.world_mut().entity_mut(parts.portal).insert((
        ComputedNode {
            size: Vec2::new(400.0, 800.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(200.0, 400.0),
    ));
    app.world_mut().entity_mut(parts.anchor).insert((
        ComputedNode {
            size: Vec2::new(100.0, 100.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(200.0, 200.0),
    ));
    app.world_mut().entity_mut(parts.sheet).insert((
        ComputedNode {
            size: Vec2::new(250.0, 100.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(200.0, 400.0),
    ));
}

/// Spawns a menu with a preview label, registers the probe targets,
/// fakes layout, opens the menu, and drains the full timeline.
fn settled_open_app() -> (App, MenuParts) {
    let mut app = probe_app();
    let parent = root(&mut app);
    let anchor = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Action")]).preview("File"),
    );
    app.update();
    let state = menu_state(&app, anchor);
    let surface = state.preview.expect("preview surface");
    let parts = MenuParts {
        anchor,
        surface,
        label: text_child(&app, surface),
        sheet: state.sheet,
        portal: state.portal,
    };
    app.world_mut().resource_mut::<IdleProbe>().targets =
        vec![parts.anchor, parts.surface, parts.sheet, parts.portal];
    app.world_mut().resource_mut::<IdleProbe>().portal = Some(parts.portal);
    app.world_mut().resource_mut::<IdleProbe>().preview_label = Some(parts.label);
    fake_layout(&mut app, &parts);
    app.world_mut()
        .trigger(GestureLongPressed { entity: anchor });
    app.update();
    for _ in 0..14 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        menu_state(&app, anchor).phase(),
        CupertinoContextMenuPhase::Open,
        "menu fully open"
    );
    (app, parts)
}

fn clear_probe(app: &mut App) {
    app.world_mut()
        .resource_mut::<IdleProbe>()
        .per_frame
        .clear();
}

fn last_counts(app: &App) -> Counts {
    app.world()
        .resource::<IdleProbe>()
        .per_frame
        .last()
        .copied()
        .expect("probe must run once per frame")
}

/// Runs `frames` idle frames (small positive deltas, nothing moving)
/// and asserts the probe recorded silence on every one.
fn assert_idle(app: &mut App, frames: usize, context: &str) {
    clear_probe(app);
    for _ in 0..frames {
        tick(app, Duration::from_millis(16));
    }
    let per_frame = app.world().resource::<IdleProbe>().per_frame.clone();
    assert_eq!(
        per_frame.len(),
        frames,
        "{context}: probe must run once per idle frame"
    );
    for (frame, counts) in per_frame.iter().enumerate() {
        assert_eq!(
            *counts,
            Counts::default(),
            "{context}: idle frame {frame} rewrote menu components: {counts:?}"
        );
    }
}

fn font_px(app: &App, label: Entity) -> f32 {
    match app
        .world()
        .get::<TextFont>(label)
        .expect("label font")
        .font_size
    {
        FontSize::Px(px) => px,
        other => panic!("preview font size in px, got {other:?}"),
    }
}

#[test]
fn open_menu_idle_frames_write_nothing() {
    let (mut app, parts) = settled_open_app();

    // Settled paint values: final sheet rect, full opacity, open-scale
    // preview, at-rest drag translation.
    let scrim = app
        .world()
        .get::<BackgroundColor>(parts.portal)
        .expect("portal scrim")
        .0;
    {
        let node = app.world().get::<Node>(parts.sheet).expect("sheet node");
        assert_eq!(node.left, Val::Px(75.0), "settled sheet left edge");
        assert_eq!(node.top, Val::Px(220.0), "settled sheet top edge");
        let opacity = app
            .world()
            .get::<UiOpacity>(parts.sheet)
            .expect("sheet opacity");
        assert_close(opacity.0, 1.0, 1e-6, "settled sheet opacity");
        let transform = app
            .world()
            .get::<UiTransform>(parts.surface)
            .expect("preview transform");
        assert_eq!(
            transform.scale,
            Vec2::splat(CUPERTINO_CONTEXT_MENU_OPEN_SCALE),
            "settled preview scale"
        );
    }

    assert_idle(&mut app, 6, "open menu at rest");

    // Silence came from compare-before-write, not from skipping the
    // paint: the settled values still stand.
    let node = app.world().get::<Node>(parts.sheet).expect("sheet node");
    assert_eq!(node.left, Val::Px(75.0));
    assert_eq!(node.top, Val::Px(220.0));
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(parts.portal)
            .expect("portal scrim")
            .0,
        scrim,
        "scrim colour unchanged"
    );
}

#[test]
fn window_resize_while_open_repaints_same_frame_then_idles() {
    let (mut app, parts) = settled_open_app();

    // Resize to an 800x400 landscape screen: the sheet moves beside
    // the preview (centre (460, 200) -> left 335, top 150).
    clear_probe(&mut app);
    app.world_mut().entity_mut(parts.portal).insert((
        ComputedNode {
            size: Vec2::new(800.0, 400.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(400.0, 200.0),
    ));
    tick(&mut app, Duration::from_millis(16));
    let counts = last_counts(&app);
    assert!(
        counts.node >= 1,
        "resize must repaint the sheet node the same frame: {counts:?}"
    );
    let node = app.world().get::<Node>(parts.sheet).expect("sheet node");
    assert_eq!(node.left, Val::Px(335.0), "landscape sheet left edge");
    assert_eq!(node.top, Val::Px(150.0), "landscape sheet top edge");

    assert_idle(&mut app, 3, "open menu after resize");
}

#[test]
fn text_scale_change_while_open_lands_same_frame_then_idles() {
    let (mut app, parts) = settled_open_app();
    let before = font_px(&app, parts.label);

    clear_probe(&mut app);
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 2.0;
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(
        font_px(&app, parts.label),
        before * 2.0,
        "preview label rescales the same frame"
    );
    assert_eq!(
        last_counts(&app).preview_font,
        1,
        "the rescale is a real TextFont change"
    );

    assert_idle(&mut app, 3, "open menu after text-scale change");
}

#[test]
fn brightness_change_while_open_does_not_repaint_menu() {
    use bevy_ui_cupertino::CupertinoBrightness;

    let (mut app, parts) = settled_open_app();
    let scrim = app
        .world()
        .get::<BackgroundColor>(parts.portal)
        .expect("portal scrim")
        .0;

    // The step paint derives nothing from brightness (the scrim alpha
    // is a constant), so the flip must not rewrite the painted
    // components. `preview_font` is not asserted: the shared text
    // projection re-marks fonts on theme-change frames.
    clear_probe(&mut app);
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    tick(&mut app, Duration::from_millis(16));
    let counts = last_counts(&app);
    assert_eq!(counts.node, 0, "brightness flip rewrote Node: {counts:?}");
    assert_eq!(
        counts.transform, 0,
        "brightness flip rewrote UiTransform: {counts:?}"
    );
    assert_eq!(
        counts.opacity, 0,
        "brightness flip rewrote UiOpacity: {counts:?}"
    );
    assert_eq!(
        counts.background, 0,
        "brightness flip rewrote the scrim: {counts:?}"
    );
    assert_eq!(
        counts.shadow, 0,
        "brightness flip rewrote BoxShadow: {counts:?}"
    );
    assert_eq!(counts.state, 0, "brightness flip rewrote state: {counts:?}");
    assert_eq!(
        menu_state(&app, parts.anchor).phase(),
        CupertinoContextMenuPhase::Open,
        "menu stays open"
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(parts.portal)
            .expect("portal scrim")
            .0,
        scrim,
        "scrim colour is brightness-independent"
    );

    assert_idle(&mut app, 3, "open menu after brightness change");
}

#[test]
fn open_and_close_animations_still_paint() {
    let mut app = probe_app();
    let parent = root(&mut app);
    let anchor = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Action")]).preview("File"),
    );
    app.update();
    let state = menu_state(&app, anchor);
    let surface = state.preview.expect("preview surface");
    let parts = MenuParts {
        anchor,
        surface,
        label: text_child(&app, surface),
        sheet: state.sheet,
        portal: state.portal,
    };
    app.world_mut().resource_mut::<IdleProbe>().targets =
        vec![parts.anchor, parts.surface, parts.sheet, parts.portal];
    app.world_mut().resource_mut::<IdleProbe>().portal = Some(parts.portal);
    app.world_mut().resource_mut::<IdleProbe>().preview_label = Some(parts.label);
    fake_layout(&mut app, &parts);

    app.world_mut()
        .trigger(GestureLongPressed { entity: anchor });
    app.update();
    for _ in 0..8 {
        tick(&mut app, Duration::from_millis(100));
    }
    // Mid-popup: the slide, sheet scale, and opacity are all moving.
    clear_probe(&mut app);
    tick(&mut app, Duration::from_millis(100));
    let counts = last_counts(&app);
    assert!(
        counts.node >= 1 && counts.transform >= 1 && counts.opacity >= 1,
        "popup phase must keep painting: {counts:?}"
    );
    for _ in 0..6 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        menu_state(&app, anchor).phase(),
        CupertinoContextMenuPhase::Open,
        "menu fully open"
    );

    // Close: the reverse popup keeps painting until the timeline ends.
    app.world_mut()
        .get_mut::<CupertinoContextMenuState>(anchor)
        .expect("menu state")
        .begin_close();
    clear_probe(&mut app);
    tick(&mut app, Duration::from_millis(100));
    let counts = last_counts(&app);
    assert!(
        counts.transform >= 1 && counts.opacity >= 1,
        "close animation must keep painting: {counts:?}"
    );
    for _ in 0..12 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        menu_state(&app, anchor).phase(),
        CupertinoContextMenuPhase::Closed,
        "menu closed"
    );

    assert_idle(&mut app, 3, "closed menu");
}

/// Builds a headless pointer for direct picking-event injection.
fn test_pointer() -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position: Vec2::new(8.0, 8.0),
        },
    )
}

/// Builds a minimal hit description for direct picking-event injection.
fn test_hit() -> HitData {
    HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
}

#[test]
fn drag_and_snap_back_paint_same_frame_then_idle() {
    let (mut app, parts) = settled_open_app();

    // Swipe the open content down 32 dp in sixteen small moves (one
    // cumulative event would read as a fling); the damped offset must
    // land on the preview transform in the same frame it is reported.
    clear_probe(&mut app);
    app.world_mut().trigger(PointerDragStart {
        entity: parts.portal,
        pointer: test_pointer(),
        button: PointerButton::Primary,
        hit: test_hit(),
    });
    let total = Vec2::new(0.0, 32.0);
    for step in 1..=16 {
        tick(&mut app, Duration::from_millis(100));
        app.world_mut().trigger(PointerDrag {
            entity: parts.portal,
            pointer: test_pointer(),
            button: PointerButton::Primary,
            distance: total * (step as f32 / 16.0),
            delta: total / 16.0,
        });
    }
    app.update();
    {
        let transform = app
            .world()
            .get::<UiTransform>(parts.surface)
            .expect("preview transform");
        assert_eq!(transform.translation.x, Val::Px(0.0), "drag x translation");
        assert_eq!(
            transform.translation.y,
            Val::Px(32.0),
            "drag offset paints the same frame"
        );
    }
    assert!(
        last_counts(&app).transform >= 1,
        "the drag frame is a real transform change"
    );

    // Release without fling speed: the elastic snap-back keeps
    // painting the returning offset until it settles home.
    app.world_mut().trigger(PointerDragEnd {
        entity: parts.portal,
        pointer: test_pointer(),
        button: PointerButton::Primary,
        distance: total,
    });
    app.update();
    assert!(
        menu_state(&app, parts.anchor).is_drag_returning(),
        "small swipe springs back"
    );
    clear_probe(&mut app);
    tick(&mut app, Duration::from_millis(120));
    {
        let state = menu_state(&app, parts.anchor);
        assert_ne!(state.drag_offset.y, 0.0, "snap-back still travelling");
        let transform = app
            .world()
            .get::<UiTransform>(parts.surface)
            .expect("preview transform");
        assert_eq!(
            transform.translation.y,
            Val::Px(state.drag_offset.y),
            "snap-back offset paints the same frame"
        );
    }
    assert!(
        last_counts(&app).transform >= 1,
        "the snap-back frame is a real transform change"
    );
    for _ in 0..8 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        menu_state(&app, parts.anchor).drag_offset,
        Vec2::ZERO,
        "snap-back settles home"
    );

    assert_idle(&mut app, 3, "open menu after snap-back");
}

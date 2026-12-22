//! Issue #54: settled scroll views must not mark components changed
//! on idle frames. A probe system in `Last` counts
//! `Changed<...>` matches per frame for the glow edges, virtual
//! rows/cells, scrollbar track/thumb, and the accessibility node;
//! after every animation has settled all counts must be zero, while
//! real value/theme/size/action/animation changes still land (and
//! flag) in the same frame they are made.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::excessive_precision,
    clippy::suboptimal_flops,
    clippy::doc_markdown,
    clippy::field_reassign_with_default,
    clippy::items_after_statements,
    clippy::explicit_iter_loop,
    clippy::too_many_lines,
    clippy::redundant_clone,
    clippy::assert_is_empty
)]

use bevy::a11y::AccessibilityNode;
use bevy::app::{App, Last};
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::{Changed, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, ResMut};
use bevy::math::Vec2;
use bevy::ui::{BackgroundColor, Node, ScrollPosition, Val};
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    OverscrollIndicator, OverscrollIndicatorMode, ScrollAxis, ScrollOverscrollGlowEdge,
    ScrollPhysics, ScrollViewScrollbarThumb, ScrollViewScrollbarTrack, ScrollbarVisibility,
    VirtualGridItemPosition, VirtualListItemPosition, VirtualListState,
};

use super::common::{scroll_test_app, tick};
use super::{hover, scrollbar_nodes, send_wheel};

/// Per-frame `Changed` counts for one probe run.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct IdleCounts {
    glow_node: usize,
    glow_bg: usize,
    row_node: usize,
    row_pos: usize,
    grid_node: usize,
    grid_pos: usize,
    track_node: usize,
    track_vis: usize,
    thumb_node: usize,
    a11y: usize,
    state: usize,
    pos: usize,
}

impl IdleCounts {
    const fn total(&self) -> usize {
        self.glow_node
            + self.glow_bg
            + self.row_node
            + self.row_pos
            + self.grid_node
            + self.grid_pos
            + self.track_node
            + self.track_vis
            + self.thumb_node
            + self.a11y
            + self.state
            + self.pos
    }
}

#[derive(Resource, Default)]
struct IdleProbe {
    frames: Vec<IdleCounts>,
}

fn probe_idle(
    mut probe: ResMut<IdleProbe>,
    glow_node: Query<(), (With<ScrollOverscrollGlowEdge>, Changed<Node>)>,
    glow_bg: Query<(), (With<ScrollOverscrollGlowEdge>, Changed<BackgroundColor>)>,
    row_node: Query<(), (With<VirtualListItemPosition>, Changed<Node>)>,
    row_pos: Query<(), Changed<VirtualListItemPosition>>,
    grid_node: Query<(), (With<VirtualGridItemPosition>, Changed<Node>)>,
    grid_pos: Query<(), Changed<VirtualGridItemPosition>>,
    track_node: Query<(), (With<ScrollViewScrollbarTrack>, Changed<Node>)>,
    track_vis: Query<(), (With<ScrollViewScrollbarTrack>, Changed<ScrollbarVisibility>)>,
    thumb_node: Query<(), (With<ScrollViewScrollbarThumb>, Changed<Node>)>,
    a11y: Query<(), (With<ScrollViewState>, Changed<AccessibilityNode>)>,
    state: Query<(), Changed<ScrollViewState>>,
    pos: Query<(), (With<ScrollViewState>, Changed<ScrollPosition>)>,
) {
    probe.frames.push(IdleCounts {
        glow_node: glow_node.iter().count(),
        glow_bg: glow_bg.iter().count(),
        row_node: row_node.iter().count(),
        row_pos: row_pos.iter().count(),
        grid_node: grid_node.iter().count(),
        grid_pos: grid_pos.iter().count(),
        track_node: track_node.iter().count(),
        track_vis: track_vis.iter().count(),
        thumb_node: thumb_node.iter().count(),
        a11y: a11y.iter().count(),
        state: state.iter().count(),
        pos: pos.iter().count(),
    });
}

fn probed_app() -> App {
    let mut app = scroll_test_app();
    app.init_resource::<IdleProbe>();
    app.add_systems(Last, probe_idle);
    app
}

/// Runs `frames` frames of 16 ms each so fades/recedes settle.
fn settle(app: &mut App, frames: usize) {
    for _ in 0..frames {
        tick(app, 0.016);
    }
}

fn clear_frames(app: &mut App) {
    app.world_mut().resource_mut::<IdleProbe>().frames.clear();
}

fn last_frame(app: &App) -> IdleCounts {
    *app.world()
        .resource::<IdleProbe>()
        .frames
        .last()
        .expect("probe observed a frame")
}

fn item_factory(_index: usize, commands: &mut Commands, parent: Entity) -> Entity {
    commands.spawn((Node::default(), ChildOf(parent))).id()
}

/// Spawns the three settled views the idle probe watches and returns
/// their roots: a glow view with a scrollbar, a virtual list with a
/// scrollbar, and a virtual grid.
fn spawn_views(app: &mut App) -> (Entity, Entity, Entity) {
    let mut commands = app.world_mut().commands();
    let glow = ScrollView::vertical()
        .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
        .physics(ScrollPhysics::Clamping)
        .overscroll_indicator(OverscrollIndicatorMode::Glow)
        .show_scrollbar(true)
        .spawn_into(&mut commands, None);
    let list = VirtualListView::new(100, 50.0, 200.0, item_factory)
        .show_scrollbar(true)
        .spawn_into(&mut commands, None);
    let grid = VirtualGridView::new(100, 4, 50.0, 100.0, 200.0, item_factory)
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    (glow, list, grid)
}

/// `(alpha, main_size_px)` of one glow edge under `root`.
fn glow_edge(app: &App, root: Entity, leading: bool) -> (f32, f32) {
    let children = app
        .world()
        .entity(root)
        .get::<Children>()
        .expect("scroll root has children");
    for child in children.iter() {
        let entity = app.world().entity(*child);
        let Some(edge) = entity.get::<ScrollOverscrollGlowEdge>() else {
            continue;
        };
        if edge.leading != leading {
            continue;
        }
        let alpha = entity
            .get::<BackgroundColor>()
            .expect("glow edge paints a background")
            .0
            .alpha();
        let size = match entity.get::<Node>().expect("glow edge node").height {
            Val::Px(px) => px,
            other => panic!("vertical glow edge height is px, got {other:?}"),
        };
        return (alpha, size);
    }
    panic!("glow edge leading={leading} under root");
}

fn set_state_offset(app: &mut App, root: Entity, offset: Vec2) {
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .offset = offset;
}

#[test]
fn settled_scroll_views_are_silent_on_idle_frames() {
    let mut app = probed_app();
    let (glow, list, _grid) = spawn_views(&mut app);
    app.update();

    // Non-vacuous setup: glow edges, a scrollbar and virtual rows all
    // exist before the idle assertion.
    let _ = glow_edge(&app, glow, true);
    let (track, _thumb) = scrollbar_nodes(&mut app, glow);
    assert!(
        app.world().entity(track).contains::<Node>(),
        "scrollbar track spawned with a node"
    );
    let view = app.world().entity(glow).get::<ScrollViewState>().unwrap();
    assert_eq!(view.viewport_extent, Vec2::new(400.0, 200.0));
    let rows = app
        .world()
        .entity(list)
        .get::<VirtualListState>()
        .unwrap()
        .materialized
        .len();
    assert!(rows > 0, "virtual rows materialized, got {rows}");

    settle(&mut app, 240);
    clear_frames(&mut app);
    settle(&mut app, 10);

    let frames = app.world().resource::<IdleProbe>().frames.clone();
    assert!(frames.len() >= 8, "probe observed frames: {}", frames.len());
    // The first two frames absorb probe initialization; every later
    // idle frame must be completely silent.
    for (index, frame) in frames.iter().enumerate().skip(2) {
        assert_eq!(
            frame.total(),
            0,
            "idle frame {index} marked components changed: {frame:?}"
        );
    }
}

#[test]
fn accessibility_value_extent_and_actions_arrive_same_frame() {
    let mut app = probed_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    settle(&mut app, 10);

    // Value: a new offset reaches `ScrollPosition` and the a11y
    // scroll property in the same frame.
    set_state_offset(&mut app, root, Vec2::new(0.0, 120.0));
    clear_frames(&mut app);
    app.update();
    let node = app
        .world()
        .entity(root)
        .get::<AccessibilityNode>()
        .expect("scroll root a11y node");
    assert_eq!(node.0.scroll_y(), Some(120.0));
    assert!(
        last_frame(&app).a11y > 0,
        "offset change flags the a11y node same frame"
    );
    let position = app
        .world()
        .entity(root)
        .get::<ScrollPosition>()
        .expect("scroll position");
    assert_eq!(position.0, Vec2::new(0.0, 120.0));

    // Extent: growing the content publishes the new maximum at once.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .set_extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 2_000.0));
    clear_frames(&mut app);
    app.update();
    let node = app.world().entity(root).get::<AccessibilityNode>().unwrap();
    assert_eq!(node.0.scroll_y_max(), Some(1_800.0));
    assert!(
        last_frame(&app).a11y > 0,
        "extent change flags the a11y node same frame"
    );

    // Enabled actions follow the axis in the same frame.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .axis = ScrollAxis::Horizontal;
    clear_frames(&mut app);
    app.update();
    let node = app.world().entity(root).get::<AccessibilityNode>().unwrap();
    assert!(
        node.0.supports_action(accesskit::Action::ScrollRight),
        "horizontal axis advertises ScrollRight same frame"
    );
    assert!(
        last_frame(&app).a11y > 0,
        "axis change flags the a11y node same frame"
    );
}

#[test]
fn overscroll_glow_theme_and_pull_arrive_same_frame() {
    let mut app = probed_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .physics(ScrollPhysics::Clamping)
            .overscroll_indicator(OverscrollIndicatorMode::Glow)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    settle(&mut app, 10);

    // Theme: the glow color lands on the edge paint in one frame.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<OverscrollIndicator>()
        .unwrap()
        .color = Color::srgb(1.0, 0.0, 0.0);
    clear_frames(&mut app);
    app.update();
    let (alpha, _) = glow_edge(&app, root, true);
    assert_eq!(alpha, 0.0, "idle glow stays transparent");
    let color = {
        let children = app.world().entity(root).get::<Children>().unwrap();
        let mut found = None;
        for child in children.iter() {
            let entity = app.world().entity(*child);
            if entity.contains::<ScrollOverscrollGlowEdge>() {
                found = Some(
                    entity
                        .get::<BackgroundColor>()
                        .expect("glow background")
                        .0
                        .to_srgba(),
                );
                break;
            }
        }
        found.expect("a glow edge exists")
    };
    assert_eq!(color.red, 1.0, "theme color reaches the glow paint");
    assert!(
        last_frame(&app).glow_bg > 0,
        "theme change flags the glow paint same frame"
    );

    // Pull: one wheel notch past the end sizes the trailing glow.
    set_state_offset(&mut app, root, Vec2::new(0.0, 800.0));
    app.update();
    hover(&mut app, root);
    clear_frames(&mut app);
    send_wheel(&mut app, -1.0);
    app.update();
    let (alpha, size_px) = glow_edge(&app, root, false);
    assert!(alpha > 0.15, "trailing glow lit, alpha {alpha}");
    assert!(
        size_px > 10.0,
        "trailing glow sized same frame, got {size_px}px"
    );
    assert!(
        last_frame(&app).glow_node > 0,
        "pull flags the glow node same frame"
    );
}

#[test]
fn scrollbar_track_size_change_arrives_same_frame() {
    let mut app = probed_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    settle(&mut app, 10);
    let (track, _thumb) = scrollbar_nodes(&mut app, root);
    let before = match app.world().entity(track).get::<Node>().unwrap().height {
        Val::Px(px) => px,
        other => panic!("track height is px, got {other:?}"),
    };
    assert!(before > 0.0, "track has a painted length, got {before}");

    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .set_extents(Vec2::new(400.0, 300.0), Vec2::new(400.0, 1_000.0));
    clear_frames(&mut app);
    app.update();

    let after = match app.world().entity(track).get::<Node>().unwrap().height {
        Val::Px(px) => px,
        other => panic!("track height is px, got {other:?}"),
    };
    assert_eq!(
        after,
        before + 100.0,
        "track length follows the viewport grow same frame"
    );
    assert!(
        last_frame(&app).track_node > 0,
        "size change flags the track node same frame"
    );
}

#[test]
fn virtual_row_extent_and_host_reset_arrive_same_frame() {
    let mut app = probed_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity =
            VirtualListView::new(100, 50.0, 200.0, item_factory).spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    settle(&mut app, 10);
    let row_two = app
        .world()
        .entity(root)
        .get::<VirtualListState>()
        .unwrap()
        .materialized[&2];
    let node = app.world().entity(row_two).get::<Node>().unwrap();
    assert_eq!(node.top, Val::Px(100.0));
    assert_eq!(node.height, Val::Px(50.0));

    // Extent: occupied rows reposition and resize in one frame.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<VirtualListState>()
        .unwrap()
        .item_extent_px = 25.0;
    clear_frames(&mut app);
    app.update();
    let node = app.world().entity(row_two).get::<Node>().unwrap();
    assert_eq!(node.top, Val::Px(50.0), "index 2 * new 25px extent");
    assert_eq!(node.height, Val::Px(25.0), "system-written size follows");
    let frame = last_frame(&app);
    assert!(
        frame.row_node > 0,
        "extent change flags row nodes same frame"
    );
    assert!(
        frame.row_pos > 0,
        "extent change flags row placements same frame"
    );

    // Host reset: a `Node`-only reset to `Auto` is picked up next
    // frame even though the placement did not change.
    app.world_mut()
        .entity_mut(row_two)
        .get_mut::<Node>()
        .unwrap()
        .height = Val::Auto;
    clear_frames(&mut app);
    app.update();
    let node = app.world().entity(row_two).get::<Node>().unwrap();
    assert_eq!(node.height, Val::Px(25.0), "host Auto reset re-sized");
    assert!(
        last_frame(&app).row_node > 0,
        "host reset flags the row node same frame"
    );
}

#[test]
fn overscroll_glow_animation_progress_marks_changed_until_settled() {
    let mut app = probed_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .physics(ScrollPhysics::Clamping)
            .overscroll_indicator(OverscrollIndicatorMode::Glow)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    settle(&mut app, 10);
    set_state_offset(&mut app, root, Vec2::new(0.0, 800.0));
    app.update();
    hover(&mut app, root);
    send_wheel(&mut app, -1.0);
    app.update();
    let (mut previous, _) = glow_edge(&app, root, false);
    assert!(previous > 0.15, "pull lights the glow, alpha {previous}");

    clear_frames(&mut app);
    let mut saw_change = false;
    let mut saw_drop = false;
    for _ in 0..240 {
        tick(&mut app, 0.016);
        if last_frame(&app).glow_node > 0 {
            saw_change = true;
        }
        let (alpha, _) = glow_edge(&app, root, false);
        if alpha < previous - 1e-6 {
            saw_drop = true;
        }
        previous = alpha;
    }
    assert!(saw_change, "receding glow flags its node while animating");
    assert!(saw_drop, "receding glow alpha decreases over frames");
    assert!(previous < 0.01, "glow recedes to dark, alpha {previous}");
    let frames = app.world().resource::<IdleProbe>().frames.clone();
    for frame in frames.iter().rev().take(5) {
        assert_eq!(frame.glow_node, 0, "settled glow stays silent: {frame:?}");
    }
}

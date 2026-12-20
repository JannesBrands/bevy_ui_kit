//! WP-13/SCROLL-17 integration tests: Md3 scroll roots run on the
//! foundation engine (Material `ScrollConfig`, drag observers, wheel,
//! virtual window driven by the foundation state) instead of the
//! stock `ScrollArea` path.
//!
//! Flutter references: Material scroll behavior is the Android
//! platform preset (`widgets/scroll_configuration.dart:227-257`);
//! one line notch moves `53 px` (`kScrollOffsetMultiplier`,
//! `scrollable.dart:968` `pointerScroll`); the mouse hit slop is
//! `1 px` (`gestures/constants.dart:103`); the cache extent resolves
//! to `0.8 × viewport` (`rendering/viewport.dart:301-303`).

#![allow(clippy::expect_used, clippy::float_cmp_const)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::{children_of, root, spawn_ui_frame, test_app, tick};

use std::time::Duration;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::{Node, Overflow, RelativeCursorPosition};

use bevy::color::Alpha;
use bevy::ecs::hierarchy::Children;
use bevy::ui::BackgroundColor;
use bevy_ui_foundation::{
    OverscrollIndicator, OverscrollIndicatorMode, ScrollAxis, ScrollConfig, ScrollDragTracker,
    ScrollOverscrollGlowEdge, ScrollPhysics, ScrollPlatform, ScrollViewState,
};
use bevy_ui_material::foundations::color::SemanticToken;

use bevy_ui_material::components::containment::{Md3List, Md3ListItemIndex, ONE_LINE_HEIGHT_DP};
use bevy_ui_material::components::navigation::destinations::Md3Tabs;
use bevy_ui_material::components::selection::{Md3Menu, Md3MenuItem};
use bevy_ui_material::core::layout::Md3VirtualListState;

fn drag_pointer() -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(100.0, 100.0),
        },
    )
}

fn drag_hit() -> HitData {
    HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
}

fn trigger_drag_start(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer: drag_pointer(),
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
}

fn trigger_drag(app: &mut App, entity: Entity, distance: Vec2, delta: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: drag_pointer(),
        button: PointerButton::Primary,
        distance,
        delta,
    });
}

fn trigger_drag_end(app: &mut App, entity: Entity, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: drag_pointer(),
        button: PointerButton::Primary,
        distance,
    });
}

fn spawn_virtual_list(app: &mut App) -> Entity {
    spawn_ui_frame(app, |parent, theme| {
        Md3List::new()
            .virtualized(10_000, ONE_LINE_HEIGHT_DP, 4)
            .viewport_height(560.0)
            .spawn(parent, theme)
    })
}

#[test]
fn md3_list_root_carries_material_config_and_drag_observers() {
    // WP-13/SCROLL-17: the list root is a foundation scroll root —
    // Material (Android) config materialized onto the state, drag
    // tracker from the foundation observers, and never the stock
    // `ScrollArea` wheel consumer.
    let mut app = test_app();
    let list = spawn_virtual_list(&mut app);

    let config = app
        .world()
        .get::<ScrollConfig>(list)
        .expect("list root carries the material ScrollConfig");
    assert_eq!(config.platform, Some(ScrollPlatform::Android));
    assert_eq!(
        config.physics,
        ScrollPhysics::Clamping,
        "the Android Material preset is clamping \
         (`scroll_configuration.dart:227-257`)"
    );
    let state = app
        .world()
        .get::<ScrollViewState>(list)
        .expect("list root carries ScrollViewState");
    assert_eq!(state.axis, ScrollAxis::Vertical);
    assert_eq!(state.physics, ScrollPhysics::Clamping);
    assert!(
        app.world().entity(list).contains::<ScrollDragTracker>(),
        "foundation drag observers registered on the list root"
    );
    assert!(
        !app.world()
            .entity(list)
            .contains::<bevy::ui_widgets::ScrollArea>(),
        "no stock ScrollArea wheel consumer on the Md3 list root"
    );
}

#[test]
fn md3_list_root_carries_material_overscroll_glow() {
    // WP-24-9/SCROLL-02: the list root stamps the Material glow
    // spec (scheme secondary, Flutter's
    // `GlowingOverscrollIndicator` color,
    // `material/app.dart:905-909`) and spawns both edge nodes; a
    // wheel notch past the start edge paints the leading glow at
    // `53 / 560 * 0.8 ≈ 0.076`.
    let mut app = test_app();
    app.add_message::<MouseWheel>();
    let list = spawn_virtual_list(&mut app);

    let spec = app
        .world()
        .get::<OverscrollIndicator>(list)
        .expect("list root carries the material overscroll spec");
    assert_eq!(spec.mode, OverscrollIndicatorMode::Glow);
    let theme = common::current_theme(&app);
    assert_eq!(
        spec.color,
        theme.color_scheme().color(SemanticToken::Secondary),
        "glow color is the scheme secondary"
    );
    let glow_edges = |app: &App| -> Vec<(bool, f32)> {
        let children = app
            .world()
            .entity(list)
            .get::<Children>()
            .expect("list root has children");
        children
            .iter()
            .filter_map(|child| {
                let entity = app.world().entity(*child);
                let edge = entity.get::<ScrollOverscrollGlowEdge>()?;
                let alpha = entity.get::<BackgroundColor>()?.0.alpha();
                Some((edge.leading, alpha))
            })
            .collect()
    };
    assert_eq!(glow_edges(&app).len(), 2, "leading + trailing glow edges");

    app.world_mut()
        .entity_mut(list)
        .insert(RelativeCursorPosition {
            cursor_over: true,
            normalized: Some(Vec2::ZERO),
        });
    app.update();
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y: 1.0,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Moved,
    });
    app.update();

    let edges = glow_edges(&app);
    let leading = edges
        .iter()
        .find(|(leading, _)| *leading)
        .expect("leading glow edge");
    assert!(
        (0.05..0.10).contains(&leading.1),
        "wheel past the start paints the leading glow ≈ 0.076, got {}",
        leading.1
    );
}

#[test]
fn md3_list_drag_scrolls_and_flings_through_foundation() {
    // Steady 1000 px/s upward mouse drag on the Md3 list root: the
    // first 1 px is eaten by the precise-pointer hit slop (Flutter
    // `kPrecisePointerHitSlop` = 1 px, `gestures/constants.dart:103`),
    // the rest applies 1:1, and the release seeds a fling through
    // the foundation gates — behaviour the stock `ScrollArea` path
    // never had (no fling, no rubber-band, no slop).
    let mut app = test_app();
    let list = spawn_virtual_list(&mut app);
    let offset_y = |app: &App| {
        app.world()
            .entity(list)
            .get::<ScrollViewState>()
            .expect("list ScrollViewState")
            .offset
            .y
    };

    trigger_drag_start(&mut app, list);
    tick(&mut app, Duration::from_millis(10));
    trigger_drag(&mut app, list, Vec2::new(0.0, -10.0), Vec2::new(0.0, -10.0));
    app.update();
    assert_eq!(offset_y(&app), 9.0, "10 px travel minus the 1 px slop");

    for distance in [-20.0, -30.0, -40.0, -50.0, -60.0, -70.0, -80.0, -90.0] {
        tick(&mut app, Duration::from_millis(10));
        trigger_drag(
            &mut app,
            list,
            Vec2::new(0.0, distance),
            Vec2::new(0.0, -10.0),
        );
        app.update();
    }
    assert!(
        (offset_y(&app) - 89.0).abs() < 1e-3,
        "90 px travel minus slop applies, got {}",
        offset_y(&app)
    );

    trigger_drag_end(&mut app, list, Vec2::new(0.0, -90.0));
    app.update();
    let velocity = app
        .world()
        .entity(list)
        .get::<ScrollViewState>()
        .expect("list ScrollViewState")
        .scroll_velocity
        .y;
    assert!(
        (velocity - 1000.0).abs() < 25.0,
        "release seeds the ~1000 px/s foundation fling, got {velocity}"
    );
}

#[test]
fn md3_list_wheel_notch_moves_offset_once() {
    // One line notch = Flutter's 53 px desktop step
    // (`kScrollOffsetMultiplier`, Linux embedder), consumed exactly
    // once by the foundation wheel system.
    let mut app = test_app();
    app.add_message::<MouseWheel>();
    let list = spawn_virtual_list(&mut app);
    app.world_mut()
        .entity_mut(list)
        .insert(RelativeCursorPosition {
            cursor_over: true,
            normalized: Some(Vec2::ZERO),
        });
    app.update();

    // Bevy `MouseWheel` positive y is wheel-up (toward the start);
    // a forward notch is negative, exactly as the foundation suite's
    // `send_wheel(-1.0)` drives it.
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y: -1.0,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Moved,
    });
    app.update();

    let offset = app
        .world()
        .entity(list)
        .get::<ScrollViewState>()
        .expect("list ScrollViewState")
        .offset
        .y;
    assert!(
        (offset - 53.0).abs() < 1e-3,
        "one notch moves the list offset by 53 px, got {offset}"
    );
}

#[test]
fn md3_virtual_window_follows_foundation_state_writes() {
    // WP-13: the virtual window is driven by the foundation state —
    // a programmatic `jump_to` on `ScrollViewState` re-windows the
    // 10,000-item list while materialization stays bounded.
    let mut app = test_app();
    let list = spawn_virtual_list(&mut app);

    let _ = app
        .world_mut()
        .get_mut::<ScrollViewState>(list)
        .expect("foundation state")
        .jump_to(Vec2::new(0.0, 50_000.0));
    app.update();
    app.update();

    let state = app
        .world()
        .get::<Md3VirtualListState>(list)
        .expect("virtual state");
    assert_eq!(state.visible_range, 888..906);
    let indices: Vec<usize> = children_of(&app, list)
        .iter()
        .filter_map(|child| app.world().get::<Md3ListItemIndex>(*child).map(|i| i.0))
        .collect();
    assert_eq!(indices.len(), 18);
    assert_eq!(indices.first().copied(), Some(888));
    assert!(
        children_of(&app, list).len() < 64,
        "10k list stays O(visible window) entities"
    );
}

#[test]
fn md3_list_cache_extent_derives_overscan() {
    // WP-13: `virtualized_cached` derives the overscan from Flutter's
    // cache extent resolution (`rendering/viewport.dart:301-303`):
    // viewport 280, pitch 56 → cache 224 → overscan 4; visible count
    // 5 → window 0..9.
    let mut app = test_app();
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3List::new()
            .virtualized_cached(1_000, ONE_LINE_HEIGHT_DP, None)
            .viewport_height(280.0)
            .spawn(parent, theme)
    });
    let state = app
        .world()
        .get::<Md3VirtualListState>(list)
        .expect("virtual state");
    assert!(!state.overscan_is_explicit);
    assert_eq!(state.visible_range, 0..9);
}

#[test]
fn md3_tabs_strip_carries_material_config() {
    // WP-13/13c: the scrollable tab strip root carries the Material
    // config and a horizontal foundation state.
    let mut app = test_app();
    let labels: Vec<String> = (0..20).map(|index| format!("Tab {index}")).collect();
    let strip = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Tabs::new(labels).scrollable(true).spawn(parent, theme)
    });

    let config = app
        .world()
        .get::<ScrollConfig>(strip)
        .expect("tab strip carries ScrollConfig");
    assert_eq!(config.platform, Some(ScrollPlatform::Android));
    let state = app
        .world()
        .get::<ScrollViewState>(strip)
        .expect("tab strip carries ScrollViewState");
    assert_eq!(state.axis, ScrollAxis::Horizontal);
    assert!(
        !app.world()
            .entity(strip)
            .contains::<bevy::ui_widgets::ScrollArea>(),
        "no stock ScrollArea on the tab strip"
    );
}

#[test]
fn md3_menu_panel_is_a_foundation_scroll_root() {
    // WP-13/13c: the (capped) menu panel scrolls through the
    // foundation — state + Material config + drag observers, panel
    // overflow `scroll_y` instead of painting rows past the box.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = common::current_theme(&app);
    let mut menu = Md3Menu::new().max_height(112.0).opened();
    for index in 0..10 {
        menu = menu.item(Md3MenuItem::new(
            format!("item-{index}"),
            format!("Item {index}"),
        ));
    }
    let entity = {
        let mut commands = app.world_mut().commands();
        menu.spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    app.update();

    let state = app
        .world()
        .entity(entity)
        .get::<ScrollViewState>()
        .expect("menu panel carries ScrollViewState");
    assert_eq!(state.axis, ScrollAxis::Vertical);
    assert_eq!(state.viewport_extent.y, 112.0, "capped by max_height");
    assert!(
        state.content_extent.y > 112.0,
        "ten 48dp rows exceed the cap"
    );
    let config = app
        .world()
        .entity(entity)
        .get::<ScrollConfig>()
        .expect("menu panel carries ScrollConfig");
    assert_eq!(config.platform, Some(ScrollPlatform::Android));
    assert!(
        app.world().entity(entity).contains::<ScrollDragTracker>(),
        "foundation drag observers on the menu panel"
    );
    let node = app
        .world()
        .entity(entity)
        .get::<Node>()
        .expect("panel node");
    assert_eq!(node.overflow, Overflow::scroll_y());
}

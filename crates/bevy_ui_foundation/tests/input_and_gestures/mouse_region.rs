//! Mouse region tests, split from `input_and_gestures`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use bevy::app::App;
use bevy::ecs::entity::{Entity, EntityHashMap};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::backend::HitData;
use bevy::picking::cursor::{CursorIconPlugin, EntityCursor};
use bevy::picking::events::{PointerMove, PointerOut, PointerOver};
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::PointerId;
use bevy::window::{CursorIcon, SystemCursorIcon, Window};
use bevy_ui_foundation::input::{GestureState, MouseCursor, MouseRegion, MouseRegionState};
use bevy_ui_foundation::prelude::*;
use std::sync::Arc;

use super::common::gesture_test_app;
use super::{bump, count, counter, hit, pointer, pointer_at};

// ── MouseRegion ────────────────────────────────────────────────────────────

#[test]
fn mouse_region_tracks_enter_hover_exit_and_cursor() {
    let mut app = gesture_test_app();
    let enter = counter();
    let exit = counter();
    let hover = counter();

    let region = {
        let mut commands = app.world_mut().commands();
        let mut region = MouseRegion::new().cursor(MouseCursor::click());
        {
            let counter = Arc::clone(&enter);
            region = region.on_enter(move |_| bump(&counter));
        }
        {
            let counter = Arc::clone(&exit);
            region = region.on_exit(move |_| bump(&counter));
        }
        {
            let counter = Arc::clone(&hover);
            region = region.on_hover(move |_, _| bump(&counter));
        }
        let entity = region.spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let state = *app
        .world()
        .entity(region)
        .get::<MouseRegionState>()
        .unwrap();
    assert!(!state.hovered);
    assert_eq!(state.cursor.system(), Some(SystemCursorIcon::Pointer));

    app.world_mut().trigger(PointerOver {
        entity: region,
        pointer: pointer_at(10.0, 20.0),
        hit: hit(),
    });
    let state = *app
        .world()
        .entity(region)
        .get::<MouseRegionState>()
        .unwrap();
    assert!(state.hovered);
    assert_eq!(state.position, Vec2::new(10.0, 20.0));
    assert_eq!(count(&enter), 1);

    // Repeated PointerOver events do not re-enter.
    app.world_mut().trigger(PointerOver {
        entity: region,
        pointer: pointer_at(10.0, 20.0),
        hit: hit(),
    });
    assert_eq!(count(&enter), 1);

    app.world_mut().trigger(PointerMove {
        entity: region,
        pointer: pointer_at(30.0, 40.0),
        hit: hit(),
        delta: Vec2::new(20.0, 20.0),
    });
    assert_eq!(count(&hover), 1);
    assert_eq!(
        app.world()
            .entity(region)
            .get::<MouseRegionState>()
            .unwrap()
            .position,
        Vec2::new(30.0, 40.0)
    );

    app.world_mut().trigger(PointerOut {
        entity: region,
        pointer: pointer_at(300.0, 400.0),
        hit: hit(),
    });
    assert_eq!(count(&exit), 1);
    assert!(
        !app.world()
            .entity(region)
            .get::<MouseRegionState>()
            .unwrap()
            .hovered
    );

    // Flutter's `opaque: false` maps onto translucent picking.
    let transparent = {
        let mut commands = app.world_mut().commands();
        let entity = MouseRegion::new()
            .opaque(false)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let pickable = app.world().entity(transparent).get::<Pickable>().unwrap();
    assert!(pickable.is_hoverable && !pickable.should_block_lower);
}

fn spawn_window(app: &mut App) -> Entity {
    app.world_mut().spawn(Window::default()).id()
}

fn window_cursor(app: &App, window: Entity) -> Option<CursorIcon> {
    app.world().get::<CursorIcon>(window).cloned()
}

fn spawn_mouse_region(app: &mut App, cursor: MouseCursor) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = MouseRegion::new()
        .cursor(cursor)
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    entity
}

/// Hovering a `MouseRegion` that requests Flutter's `SystemMouseCursors.click`
/// (the gallery's "MouseRegion · Hover target" target) must put the pointing
/// hand (`SystemCursorIcon::Pointer`) on the window, and leaving the region
/// must restore the platform default arrow.
#[test]
fn mouse_region_click_cursor_drives_the_window_cursor() {
    let mut app = gesture_test_app();
    let window = spawn_window(&mut app);
    let region = spawn_mouse_region(&mut app, MouseCursor::click());

    // No hover yet: the cursor system owns nothing and writes nothing.
    app.update();
    assert_eq!(window_cursor(&app, window), None);

    app.world_mut().trigger(PointerOver {
        entity: region,
        pointer: pointer_at(10.0, 20.0),
        hit: hit(),
    });
    app.update();
    assert_eq!(
        window_cursor(&app, window),
        Some(CursorIcon::System(SystemCursorIcon::Pointer)),
        "click cursor resolves to the pointing hand"
    );

    app.world_mut().trigger(PointerOut {
        entity: region,
        pointer: pointer_at(300.0, 400.0),
        hit: hit(),
    });
    app.update();
    assert_eq!(
        window_cursor(&app, window),
        Some(CursorIcon::System(SystemCursorIcon::default())),
        "leaving the region restores the default arrow"
    );
}

/// Spot-check of the Flutter → winit mapping: `SystemMouseCursors.text`
/// resolves to the I-beam (`SystemCursorIcon::Text`).
#[test]
fn mouse_region_text_cursor_drives_the_window_cursor() {
    let mut app = gesture_test_app();
    let window = spawn_window(&mut app);
    let region = spawn_mouse_region(&mut app, MouseCursor::from(SystemCursorIcon::Text));

    app.world_mut().trigger(PointerOver {
        entity: region,
        pointer: pointer(),
        hit: hit(),
    });
    app.update();
    assert_eq!(
        window_cursor(&app, window),
        Some(CursorIcon::System(SystemCursorIcon::Text))
    );

    app.world_mut().trigger(PointerOut {
        entity: region,
        pointer: pointer(),
        hit: hit(),
    });
    app.update();
    assert_eq!(
        window_cursor(&app, window),
        Some(CursorIcon::System(SystemCursorIcon::default()))
    );
}

/// Regression for the swapped hand cursor: a bare `GestureDetector` (Flutter's
/// has no cursor property) must keep the basic arrow even when another cursor
/// owner already put the pointing hand on the window — as the Material
/// backend does for the `Button` every gesture surface spawns internally.
#[test]
fn bare_gesture_detector_hover_resolves_to_the_basic_cursor() {
    let mut app = gesture_test_app();
    let window = spawn_window(&mut app);
    app.world_mut()
        .entity_mut(window)
        .insert(CursorIcon::System(SystemCursorIcon::Pointer));

    let detector = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .opaque()
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    app.world_mut().trigger(PointerOver {
        entity: detector,
        pointer: pointer(),
        hit: hit(),
    });
    assert!(
        app.world()
            .entity(detector)
            .get::<GestureState>()
            .unwrap()
            .hovered
    );
    app.update();
    assert_eq!(
        window_cursor(&app, window),
        Some(CursorIcon::System(SystemCursorIcon::default())),
        "a bare GestureDetector shows the basic arrow, not the hand"
    );

    app.world_mut().trigger(PointerOut {
        entity: detector,
        pointer: pointer(),
        hit: hit(),
    });
    app.update();
    assert_eq!(
        window_cursor(&app, window),
        Some(CursorIcon::System(SystemCursorIcon::default()))
    );
}

/// Flutter's first-non-deferred rule: an inner region with
/// `MouseCursor.defer` (the default) falls through to the outer region's
/// click cursor, and the hand only clears when every hovered region is gone.
#[test]
fn nested_deferring_mouse_region_falls_through_to_outer_click() {
    let mut app = gesture_test_app();
    let window = spawn_window(&mut app);
    let outer = spawn_mouse_region(&mut app, MouseCursor::click());
    let inner = {
        let mut commands = app.world_mut().commands();
        let entity = MouseRegion::new().spawn_into(&mut commands, Some(outer));
        app.world_mut().flush();
        entity
    };

    app.world_mut().trigger(PointerOver {
        entity: inner,
        pointer: pointer(),
        hit: hit(),
    });
    app.world_mut().trigger(PointerOver {
        entity: outer,
        pointer: pointer(),
        hit: hit(),
    });
    app.update();
    assert_eq!(
        window_cursor(&app, window),
        Some(CursorIcon::System(SystemCursorIcon::Pointer)),
        "defer falls through to the outer click region"
    );

    app.world_mut().trigger(PointerOut {
        entity: inner,
        pointer: pointer(),
        hit: hit(),
    });
    app.update();
    assert_eq!(
        window_cursor(&app, window),
        Some(CursorIcon::System(SystemCursorIcon::Pointer)),
        "the outer region is still hovered"
    );

    app.world_mut().trigger(PointerOut {
        entity: outer,
        pointer: pointer(),
        hit: hit(),
    });
    app.update();
    assert_eq!(
        window_cursor(&app, window),
        Some(CursorIcon::System(SystemCursorIcon::default()))
    );
}

/// WP-27-1/F-27: resolution follows hit order, not hierarchy depth.
/// The back region sits deeper in the tree (which the pre-F-27
/// deepest-wins rule would pick) but the front region's hit depth is
/// smaller in the picking `HoverMap` (the UI backend numbers hits
/// front-to-back), so the front region's text cursor must win.
#[test]
fn mouse_region_resolution_follows_hit_order_not_hierarchy_depth() {
    let mut app = gesture_test_app();
    let window = spawn_window(&mut app);
    // Back region: click cursor, nested two levels deep.
    let outer = spawn_mouse_region(&mut app, MouseCursor::Defer);
    let middle = {
        let mut commands = app.world_mut().commands();
        let entity = MouseRegion::new().spawn_into(&mut commands, Some(outer));
        app.world_mut().flush();
        entity
    };
    let back = {
        let mut commands = app.world_mut().commands();
        let entity = MouseRegion::new()
            .cursor(MouseCursor::click())
            .spawn_into(&mut commands, Some(middle));
        app.world_mut().flush();
        entity
    };
    // Front region: text cursor at the root (shallower, but hit first).
    let front = spawn_mouse_region(&mut app, MouseCursor::from(SystemCursorIcon::Text));

    for entity in [back, front] {
        app.world_mut().trigger(PointerOver {
            entity,
            pointer: pointer(),
            hit: hit(),
        });
    }
    let mut hits = EntityHashMap::new();
    hits.insert(front, HitData::new(front, 0.0, None, None));
    hits.insert(back, HitData::new(back, 0.5, None, None));
    let mut hover_map = HoverMap::default();
    hover_map.insert(PointerId::Mouse, hits);
    app.world_mut().insert_resource(hover_map);

    app.update();
    assert_eq!(
        window_cursor(&app, window),
        Some(CursorIcon::System(SystemCursorIcon::Text)),
        "hit order wins over hierarchy depth (F-27)"
    );
}

/// WP-27-1/F-27: with `CursorIconPlugin` registered (the canonical
/// owner), the MouseRegion sync stamps `EntityCursor` on the
/// claiming region instead of writing the window, and removes its
/// stamp when the hover ends.
#[test]
fn mouse_region_stamps_entity_cursor_when_cursor_plugin_owns_the_window() {
    let mut app = gesture_test_app();
    app.add_plugins(CursorIconPlugin);
    bevy_ui_foundation::refresh_native_cursor_icon_active(&mut app);
    let window = spawn_window(&mut app);
    let region = spawn_mouse_region(&mut app, MouseCursor::click());

    app.world_mut().trigger(PointerOver {
        entity: region,
        pointer: pointer(),
        hit: hit(),
    });
    app.update();
    assert_eq!(
        app.world().get::<EntityCursor>(region),
        Some(&EntityCursor::System(SystemCursorIcon::Pointer)),
        "the claiming region carries the EntityCursor stamp"
    );
    assert_ne!(
        window_cursor(&app, window),
        Some(CursorIcon::System(SystemCursorIcon::Pointer)),
        "the foundation writer must not write the window while the plugin owns it"
    );

    app.world_mut().trigger(PointerOut {
        entity: region,
        pointer: pointer(),
        hit: hit(),
    });
    app.update();
    assert!(
        app.world().get::<EntityCursor>(region).is_none(),
        "leaving the region removes the stamp"
    );
}

//! Wheel tests, split from `scroll_and_virtual`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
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

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;
use bevy::picking::events::PointerScroll;
use bevy::ui_widgets::ScrollArea;
use bevy::window::{Window, WindowResolution};
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{ClampingScrollSimulation, ScrollPhysics};

use super::common::{scroll_test_app, test_app_with_ui, tick};
use super::{drag_hit, drag_pointer, send_wheel, spawn_vertical_view};

fn send_pixel_wheel(app: &mut App, pixels: f32) {
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Pixel,
        x: 0.0,
        y: pixels,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Moved,
    });
}

/// One pixel wheel event in an explicit pan phase (trackpad two-finger pan:
/// `Started` → `Moved` → `Ended`, as winit reports it on Wayland/libinput).
fn send_pixel_wheel_phase(app: &mut App, pixels: f32, phase: TouchPhase) {
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Pixel,
        x: 0.0,
        y: pixels,
        window: Entity::PLACEHOLDER,
        phase,
    });
}

/// One phased pixel wheel event addressed to a real `Window` entity, so the
/// wheel system resolves that window's `scale_factor` (HiDPI tests).
fn send_pixel_wheel_phase_on_window(app: &mut App, pixels: f32, phase: TouchPhase, window: Entity) {
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Pixel,
        x: 0.0,
        y: pixels,
        window,
        phase,
    });
}

/// One phase-less (`Moved`-only) pixel wheel event addressed to a real `Window`.
fn send_pixel_wheel_on_window(app: &mut App, pixels: f32, window: Entity) {
    send_pixel_wheel_phase_on_window(app, pixels, TouchPhase::Moved, window);
}

/// Spawns a headless `Window` entity whose resolution reports `scale_factor`
/// (the scale the wheel conversion divides by).
fn spawn_window_with_scale_factor(app: &mut App, scale_factor: f32) -> Entity {
    let mut window = Window::default();
    window.resolution = WindowResolution::new(800, 600).with_scale_factor_override(scale_factor);
    app.world_mut().spawn(window).id()
}

// ---------------------------------------------------------------------------
// Wheel speed and ballistic continuation
// ---------------------------------------------------------------------------

#[test]
fn wheel_line_notch_scrolls_flutter_desktop_distance() {
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );

    send_wheel(&mut app, -1.0);
    app.update();

    // Flutter's Linux embedder multiplies each discrete wheel step by
    // `kScrollOffsetMultiplier = 53` physical px (engine
    // `fl_scrolling_manager.cc`, from Chromium's `kWheelScrollAmount`); the
    // framework's `pointerScroll` then applies it 1:1. Staged parity
    // captures measure 159 px for three notches on both backends. (Was
    // pinned at 90 px in an 80..=100 band — 1.70x Flutter's step.)
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 53.0).abs() < 1e-3,
        "one line notch must move exactly 53 px like Flutter desktop, got {}",
        state.offset.y
    );
}

#[test]
fn wheel_pixel_delta_is_not_multiplied_by_the_line_height() {
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );

    // Trackpad / high-resolution wheel events already arrive in logical pixels.
    send_pixel_wheel(&mut app, -90.0);
    app.update();

    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 90.0).abs() < 1e-3,
        "pixel deltas must not be scaled by the 53 px line height, got {}",
        state.offset.y
    );
}

#[test]
fn wheel_notch_moves_exactly_its_delta_without_coast() {
    // Flutter `pointerScroll` applies the wheel delta directly: one notch
    // moves exactly 53 px and the view stops there (no seeded velocity).
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );

    send_wheel(&mut app, -1.0);
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 53.0).abs() < 1e-3,
        "one notch moves exactly its delta, got {}",
        state.offset.y
    );
    assert_eq!(
        state.scroll_velocity,
        Vec2::ZERO,
        "wheel input must not seed a ballistic velocity"
    );

    for _ in 0..40 {
        tick(&mut app, 0.016);
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 53.0).abs() < 1e-3,
        "no coast after the wheel stops, got {}",
        state.offset.y
    );
    assert_eq!(state.scroll_velocity, Vec2::ZERO);
}

#[test]
fn reduced_motion_stops_wheel_momentum_immediately() {
    let mut app = scroll_test_app();
    app.insert_resource(UiMotionConfig::new(true));
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );

    send_wheel(&mut app, -1.0);
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!((state.offset.y - 53.0).abs() < 1e-3);
    assert_eq!(
        state.scroll_velocity,
        Vec2::ZERO,
        "reduced motion must not start a coast"
    );

    tick(&mut app, 0.25);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 53.0).abs() < 1e-3,
        "reduced motion must stop hard, got {}",
        state.offset.y
    );
}

#[test]
fn momentum_stops_at_the_scroll_end_without_overshooting() {
    let mut app = scroll_test_app();
    // Only 60 px of scroll range.
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 260.0),
        false,
    );

    send_wheel(&mut app, -3.0);
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!((state.offset.y - 60.0).abs() < 1e-3);

    tick(&mut app, 0.05);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!((state.offset.y - 60.0).abs() < 1e-3);
    assert_eq!(
        state.scroll_velocity,
        Vec2::ZERO,
        "velocity must be dropped at the boundary"
    );
}

#[test]
fn tiny_wheel_delta_does_not_start_a_coast() {
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );

    // Wheel input applies its delta directly and never starts a coast, so
    // even a 1 px step lands exactly and stays put.
    send_pixel_wheel(&mut app, -1.0);
    app.update();

    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!((state.offset.y - 1.0).abs() < 1e-3);
    assert_eq!(state.scroll_velocity, Vec2::ZERO);

    tick(&mut app, 0.1);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 1.0).abs() < 1e-3,
        "no ballistic continuation below the fling threshold"
    );
}

#[test]
fn never_scrollable_physics_blocks_wheel_but_allows_programmatic_offsets() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 800.0))
            .physics(ScrollPhysics::NeverScrollable)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    send_wheel(&mut app, -3.0);
    app.update();

    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.offset, Vec2::ZERO);
    assert_eq!(state.scroll_velocity, Vec2::ZERO);

    // Programmatic scrolling still works, like NeverScrollableScrollPhysics.
    let applied = app
        .world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .jump_to(Vec2::new(0.0, 120.0));
    assert!((applied.y - 120.0).abs() < 1e-3);
}

#[test]
fn trackpad_pan_seeds_coast_on_ended_and_settles_on_spline() {
    // Trackpad two-finger pan (phased pixel wheel): deltas apply while the
    // fingers move, Ended seeds the tracked velocity, and the view coasts
    // ballistically after the last event with no further input (Flutter pan
    // → fling). The raw winit values below are Wayland axis units at unit
    // scale (`10.0 / 5.3` per step): the handler rescales them by
    // `(53.0 / 10.0) / scale_factor`, so each step lands as exactly `10` logical
    // px — `10 px per 10 ms over 10 events = 1000 px/s`, whose clamping
    // spline distance is 194.314 px (see the drag fling test). (Before the
    // Wayland conversion these same logical numbers were sent as raw `-10.0`
    // and applied 1:1.)
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let offset_y = |app: &App| {
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y
    };

    for step in 0..10 {
        tick(&mut app, 0.01);
        let phase = if step == 0 {
            TouchPhase::Started
        } else {
            TouchPhase::Moved
        };
        send_pixel_wheel_phase(&mut app, -(10.0 / 5.3), phase);
        app.update();
    }
    assert!(
        (offset_y(&app) - 100.0).abs() < 1e-3,
        "pan deltas apply at Flutter's 5.3x Wayland conversion while the fingers move, got {}",
        offset_y(&app)
    );
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .scroll_velocity,
        Vec2::ZERO,
        "no coast seeds before the fingers lift"
    );

    // Fingers lift: the Ended phase (zero delta, as libinput's axis-stop
    // reports) releases the tracked ~1000 px/s velocity.
    send_pixel_wheel_phase(&mut app, 0.0, TouchPhase::Ended);
    app.update();
    let velocity = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .scroll_velocity
        .y;
    assert!(
        (velocity - 1000.0).abs() < 25.0,
        "pan release seeds the ~1000 px/s fling, got {velocity}"
    );

    // Coast continues over pumped frames with NO further input, then settles
    // at pan total + spline distance.
    for _ in 0..10 {
        tick(&mut app, 0.1);
    }
    assert!(
        (offset_y(&app) - (100.0 + 194.314)).abs() < 1.5,
        "pan coast settles at 100 + 194.314, got {}",
        offset_y(&app)
    );
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .scroll_velocity,
        Vec2::ZERO
    );
}

#[test]
fn plain_pixel_wheel_moved_only_does_not_coast() {
    // Phase-less pixel wheel (high-resolution mouse, X11): instant
    // pointerScroll with no velocity seeding, exactly like a line notch. This
    // app has no `Window`, so the physical-to-logical conversion falls back to
    // a scale factor of `1.0` and the deltas apply 1:1 (the HiDPI division by
    // a real window's scale factor is pinned separately below).
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );

    send_pixel_wheel(&mut app, -90.0);
    app.update();
    send_pixel_wheel(&mut app, -90.0);
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 180.0).abs() < 1e-3,
        "pixel deltas apply 1:1 instantly, got {}",
        state.offset.y
    );
    assert_eq!(
        state.scroll_velocity,
        Vec2::ZERO,
        "phase-less pixel wheel must not seed a coast"
    );
    for _ in 0..10 {
        tick(&mut app, 0.1);
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 180.0).abs() < 1e-3,
        "no coast after phase-less pixel wheel stops, got {}",
        state.offset.y
    );
}

#[test]
fn trackpad_pan_under_reduced_motion_does_not_coast() {
    let mut app = scroll_test_app();
    app.insert_resource(UiMotionConfig::new(true));
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );

    for step in 0..10 {
        tick(&mut app, 0.01);
        let phase = if step == 0 {
            TouchPhase::Started
        } else {
            TouchPhase::Moved
        };
        // Same Wayland-scale raw values as the coast test above: `10.0 / 5.3`
        // raw units per step land as `10` logical px after the `5.3x`
        // conversion, still `100` logical px of pan travel in total.
        send_pixel_wheel_phase(&mut app, -(10.0 / 5.3), phase);
        app.update();
    }
    send_pixel_wheel_phase(&mut app, 0.0, TouchPhase::Ended);
    app.update();
    for _ in 0..10 {
        tick(&mut app, 0.1);
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 100.0).abs() < 1e-3,
        "reduced motion stops with the pan deltas only, got {}",
        state.offset.y
    );
    assert_eq!(state.scroll_velocity, Vec2::ZERO);
}

#[test]
fn trackpad_pan_wayland_axis_values_match_flutter_at_unit_and_hidpi_scale() {
    // Realistic Wayland axis values: `wl_pointer.axis` reports `2.0` units per
    // event, ten events `10 ms` apart. Winit delivers `wl * scale_factor` as a
    // pixel delta; Flutter's GTK embedder computes
    // `(wl / 10.0) * 53.0 * scale / dpr`, which at `scale == dpr` is
    // `5.3 * wl` logical px — `10.6` logical px per event, `106` px travelled,
    // `1060 px/s` contact speed — *independent* of the window scale factor.
    // The second run at scale `2.0` sends winit's doubled raw values and must
    // land on exactly the same logical numbers (the `5.3 / scale_factor`
    // division), not double them.
    fn run_wayland_pan(scale_factor: f32) -> (f32, f32, f32) {
        let mut app = scroll_test_app();
        let window = spawn_window_with_scale_factor(&mut app, scale_factor);
        let root = spawn_vertical_view(
            &mut app,
            Vec2::new(400.0, 200.0),
            Vec2::new(400.0, 5_000.0),
            false,
        );
        let offset_y = |app: &App| {
            app.world()
                .entity(root)
                .get::<ScrollViewState>()
                .unwrap()
                .offset
                .y
        };

        // Winit's raw pixel value for a `2.0` Wayland axis step at this scale.
        let raw_step = -(2.0 * scale_factor);
        for step in 0..10 {
            tick(&mut app, 0.01);
            let phase = if step == 0 {
                TouchPhase::Started
            } else {
                TouchPhase::Moved
            };
            send_pixel_wheel_phase_on_window(&mut app, raw_step, phase, window);
            app.update();
        }
        let pan_offset = offset_y(&app);

        send_pixel_wheel_phase_on_window(&mut app, 0.0, TouchPhase::Ended, window);
        app.update();
        let seeded_velocity = app
            .world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .scroll_velocity
            .y;

        for _ in 0..30 {
            tick(&mut app, 0.1);
        }
        let settled_offset = offset_y(&app);
        let settled_velocity = app
            .world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .scroll_velocity;
        assert_eq!(
            settled_velocity,
            Vec2::ZERO,
            "the coast must settle, not run forever (scale {scale_factor})"
        );
        (pan_offset, seeded_velocity, settled_offset)
    }

    for scale_factor in [1.0, 2.0] {
        let (pan_offset, seeded_velocity, settled_offset) = run_wayland_pan(scale_factor);
        assert!(
            (pan_offset - 106.0).abs() < 0.01,
            "scale {scale_factor}: 10 Wayland steps of 2.0 travel 106 logical px, got {pan_offset}"
        );
        assert!(
            (seeded_velocity - 1060.0).abs() < 25.0,
            "scale {scale_factor}: contact speed seeds a ~1060 px/s fling, got {seeded_velocity}"
        );
        let spline_distance = ClampingScrollSimulation::new(0.0, seeded_velocity).distance();
        assert!(
            (settled_offset - (106.0 + spline_distance)).abs() < 1.5,
            "scale {scale_factor}: coast settles at 106 + spline({seeded_velocity}) = {}, got {settled_offset}",
            106.0 + spline_distance
        );
    }
}

#[test]
fn trackpad_pan_slow_wayland_swipe_passes_fling_gates_after_conversion() {
    // The `5.3x` deficit regression: a slow, deliberate swipe of `0.5` Wayland
    // units per `10 ms` over 10 events. At the old plain `1.0x` handling that
    // read as `50 px/s` over `5 px`, failing both fling gates (`> 50 px/s`
    // and `> 18 px`) and stopping dead. At Flutter's conversion it is
    // `265 px/s` over `26.5 px`, which legitimately seeds a coast.
    let mut app = scroll_test_app();
    let window = spawn_window_with_scale_factor(&mut app, 1.0);
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    let offset_y = |app: &App| {
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y
    };

    for step in 0..10 {
        tick(&mut app, 0.01);
        let phase = if step == 0 {
            TouchPhase::Started
        } else {
            TouchPhase::Moved
        };
        send_pixel_wheel_phase_on_window(&mut app, -0.5, phase, window);
        app.update();
    }
    assert!(
        (offset_y(&app) - 26.5).abs() < 0.01,
        "slow swipe travels 26.5 logical px while the fingers move, got {}",
        offset_y(&app)
    );

    send_pixel_wheel_phase_on_window(&mut app, 0.0, TouchPhase::Ended, window);
    app.update();
    let seeded_velocity = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .scroll_velocity
        .y;
    assert!(
        (seeded_velocity - 265.0).abs() < 25.0,
        "slow swipe now seeds its ~265 px/s fling instead of stopping dead, got {seeded_velocity}"
    );

    for _ in 0..20 {
        tick(&mut app, 0.1);
    }
    let spline_distance = ClampingScrollSimulation::new(0.0, seeded_velocity).distance();
    assert!(
        (offset_y(&app) - (26.5 + spline_distance)).abs() < 1.5,
        "slow-swipe coast settles at 26.5 + spline({seeded_velocity}) = {}, got {}",
        26.5 + spline_distance,
        offset_y(&app)
    );
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .scroll_velocity,
        Vec2::ZERO
    );
}

#[test]
fn plain_pixel_wheel_divides_by_window_scale_factor_without_coasting() {
    // Phase-less pixel deltas are physical pixels: at scale `2.0` a raw `-90`
    // step converts to `45` logical px (`90 / scale_factor`), instantly, with
    // no coast — the HiDPI counterpart of the headless `1:1` case above.
    let mut app = scroll_test_app();
    let window = spawn_window_with_scale_factor(&mut app, 2.0);
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );

    send_pixel_wheel_on_window(&mut app, -90.0, window);
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 45.0).abs() < 1e-3,
        "phase-less pixel deltas convert at 1/scale_factor, got {}",
        state.offset.y
    );
    assert_eq!(
        state.scroll_velocity,
        Vec2::ZERO,
        "phase-less pixel wheel must not seed a coast at any scale"
    );
    for _ in 0..10 {
        tick(&mut app, 0.1);
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 45.0).abs() < 1e-3,
        "no coast after phase-less pixel wheel at HiDPI, got {}",
        state.offset.y
    );
}

#[test]
fn trackpad_pan_coast_survives_stock_scroll_area_observer() {
    // With picking + `ScrollAreaPlugin` active (the real windowed stack:
    // `test_app_with_ui` bundles `InputPlugin`, `PickingPlugin`, and
    // `UiFoundationPlugin`, which registers the stock observer), a phased pan's
    // `Ended` must seed a smooth coast that is *not* killed by the stock
    // observer writing `ScrollPosition`. The stock observer's query requires
    // the `ScrollArea` component, which primitives roots no longer carry, so
    // dispatching the very `PointerScroll` the picking backend would emit for
    // the `Ended` (zero delta) leaves the coast untouched.
    let mut app = test_app_with_ui();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );
    assert!(
        !app.world().entity(root).contains::<ScrollArea>(),
        "precondition: the root carries no stock ScrollArea for the observer to act on"
    );

    for step in 0..10 {
        tick(&mut app, 0.01);
        let phase = if step == 0 {
            TouchPhase::Started
        } else {
            TouchPhase::Moved
        };
        // Wayland-scale raw values landing as `10` logical px per step (see the
        // coast test above), for the familiar `1000 px/s` release.
        send_pixel_wheel_phase(&mut app, -(10.0 / 5.3), phase);
        app.update();
    }
    send_pixel_wheel_phase(&mut app, 0.0, TouchPhase::Ended);
    app.update();
    let seeded_velocity = app
        .world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .scroll_velocity
        .y;
    assert!(
        (seeded_velocity - 1000.0).abs() < 25.0,
        "pan release seeds the ~1000 px/s fling, got {seeded_velocity}"
    );

    // The picking backend's `Ended` scroll event reaching the stock observer:
    // with no `ScrollArea` on the root it must not write `ScrollPosition`.
    app.world_mut().trigger(PointerScroll {
        entity: root,
        pointer: drag_pointer(),
        unit: MouseScrollUnit::Pixel,
        x: 0.0,
        y: 0.0,
        hit: drag_hit(),
        phase: TouchPhase::Ended,
    });
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.scroll_velocity.y - seeded_velocity).abs() < 1e-3,
        "stock ScrollArea observer must not stop the seeded coast, velocity is now {:?}",
        state.scroll_velocity
    );

    // Coast continues smoothly over pumped frames with no further input.
    tick(&mut app, 0.1);
    tick(&mut app, 0.1);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        state.offset.y > 100.0 && state.scroll_velocity.y > 0.0,
        "coast is still moving after the stock-observer dispatch, offset {} velocity {:?}",
        state.offset.y,
        state.scroll_velocity
    );
    for _ in 0..10 {
        tick(&mut app, 0.1);
    }
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - (100.0 + 194.314)).abs() < 1.5,
        "pan coast settles at 100 + 194.314 despite ScrollAreaPlugin, got {}",
        state.offset.y
    );
    assert_eq!(state.scroll_velocity, Vec2::ZERO);
}

#[test]
fn shift_held_wheel_flips_axes_like_flutter() {
    // Flutter `pointerAxisModifiers` (Shift by default): with Shift held, a
    // vertical view consumes the wheel event's horizontal component
    // (`_pointerSignalEventDelta` flips the axis for mouse input).
    let mut app = scroll_test_app();
    let mut keys = ButtonInput::<KeyCode>::default();
    keys.press(KeyCode::ShiftLeft);
    app.insert_resource(keys);
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 200.0),
        Vec2::new(400.0, 5_000.0),
        false,
    );

    // Wheel motion: +1 line on x (flipped: +53 px of vertical offset),
    // 2 lines up on y (unflipped that would clamp at 0 and move nothing).
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 1.0,
        y: 2.0,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Moved,
    });
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 53.0).abs() < 1e-3,
        "shift+wheel consumes the flipped (horizontal) component, got {}",
        state.offset.y
    );
}

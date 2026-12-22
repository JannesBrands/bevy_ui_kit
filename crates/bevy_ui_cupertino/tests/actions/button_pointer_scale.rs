//! Pointer positions are window-logical pixels; node sizes,
//! transforms, and `contains_point` are physical pixels. Physical
//! is window-logical `*` window factor; dp lengths scale by window
//! factor `* UiScale`.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use std::time::Duration;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerMove, PointerOut};
use bevy::picking::pointer::{Location, PointerId};
use bevy::ui::{ComputedNode, ResolvedBorderRadius, UiGlobalTransform, UiScale};

use bevy_ui_cupertino::components::actions::{
    CUPERTINO_BUTTON_PRESS_FADE_SECS, CUPERTINO_BUTTON_PRESSED_OPACITY,
    CUPERTINO_BUTTON_RELEASE_FADE_SECS, CupertinoButton,
};

use super::common::{actions_test_app, assert_close, button_state, root, theme, tick};
use super::tap_down;

/// Logical button size and centre used by every case below.
const LOGICAL_SIZE: Vec2 = Vec2::new(100.0, 40.0);
const LOGICAL_CENTRE: Vec2 = Vec2::new(150.0, 100.0);
/// `(window factor, UiScale)` pairs stamped below.
const SCALES: [(f32, f32); 4] = [(1.0, 1.0), (2.0, 1.0), (1.0, 2.0), (2.0, 1.5)];

/// Builds a headless pointer at a window-logical position.
fn pointer_at(position: Vec2) -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position,
        },
    )
}

/// Triggers a `PointerMove` at a dp position (window-logical is
/// dp `* UiScale`).
fn move_pointer(app: &mut App, entity: Entity, dp_position: Vec2, ui_scale: f32) {
    let position = dp_position * ui_scale;
    app.world_mut().trigger(PointerMove {
        entity,
        pointer: pointer_at(position),
        hit: HitData::new(entity, 0.0, None, None),
        delta: position - LOGICAL_CENTRE * ui_scale,
    });
}

/// Triggers a `PointerOut` at a dp position.
fn out_pointer(app: &mut App, entity: Entity, dp_position: Vec2, ui_scale: f32) {
    app.world_mut().trigger(PointerOut {
        entity,
        pointer: pointer_at(dp_position * ui_scale),
        hit: HitData::new(entity, 0.0, None, None),
    });
}

/// Spawns a button stamped as Bevy layout would for (`window_factor`,
/// `ui_scale`): sizes and positions in physical pixels (dp `*` window
/// factor `* UiScale`), `inverse_scale_factor` the reciprocal of the
/// combined factor. No layout pass runs in this harness.
fn spawn_button_at_scale(
    app: &mut App,
    window_factor: f32,
    ui_scale: f32,
    press_slop: f32,
    corner_radius_dp: f32,
) -> Entity {
    app.world_mut().insert_resource(UiScale(ui_scale));
    let parent = root(app);
    let theme = theme(app);
    let mut commands = app.world_mut().commands();
    let button = CupertinoButton::filled("Save")
        .press_slop(press_slop)
        .spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    let combined = window_factor * ui_scale;
    let physical_radius = Vec2::splat(corner_radius_dp * combined);
    app.world_mut().entity_mut(button).insert((
        ComputedNode {
            size: LOGICAL_SIZE * combined,
            unrounded_size: LOGICAL_SIZE * combined,
            inverse_scale_factor: 1.0 / combined,
            border_radius: ResolvedBorderRadius {
                top_left: physical_radius,
                top_right: physical_radius,
                bottom_right: physical_radius,
                bottom_left: physical_radius,
            },
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(LOGICAL_CENTRE.x * combined, LOGICAL_CENTRE.y * combined),
    ));
    // Consume the first-update zero delta so `tick` steps are exact.
    app.update();
    button
}

/// Completes the press fade so target assertions read the active leg.
fn complete_press_fade(app: &mut App) {
    for _ in 0..2 {
        tick(
            app,
            Duration::from_secs_f32(CUPERTINO_BUTTON_PRESS_FADE_SECS / 2.0),
        );
    }
}

#[test]
fn pointer_move_inside_stays_pressed_at_every_scale() {
    for (window_factor, ui_scale) in SCALES {
        let mut app = actions_test_app();
        let button = spawn_button_at_scale(&mut app, window_factor, ui_scale, 0.0, 0.0);

        tap_down(&mut app, button);
        assert!(
            button_state(&app, button).pressed,
            "window {window_factor} ui {ui_scale}: press held"
        );
        complete_press_fade(&mut app);

        // One dp of travel, still inside: the pressed look survives.
        move_pointer(
            &mut app,
            button,
            LOGICAL_CENTRE + Vec2::new(1.0, 0.0),
            ui_scale,
        );
        let moved_inside = button_state(&app, button);
        assert!(
            moved_inside.pressed && moved_inside.held && moved_inside.inside,
            "window {window_factor} ui {ui_scale}: moving inside keeps the press"
        );
        assert_close(
            moved_inside.target_opacity(),
            CUPERTINO_BUTTON_PRESSED_OPACITY,
            1e-5,
            "pressed target",
        );

        // Clearly outside: the released look returns.
        move_pointer(
            &mut app,
            button,
            LOGICAL_CENTRE + Vec2::new(250.0, 0.0),
            ui_scale,
        );
        let moved_outside = button_state(&app, button);
        assert!(
            !moved_outside.pressed && !moved_outside.inside,
            "window {window_factor} ui {ui_scale}: moving outside releases"
        );
        assert_close(moved_outside.target_opacity(), 1.0, 1e-5, "released target");

        // Zero slop: return does not re-press.
        move_pointer(
            &mut app,
            button,
            LOGICAL_CENTRE + Vec2::new(1.0, 0.0),
            ui_scale,
        );
        let back_inside = button_state(&app, button);
        assert!(
            !back_inside.pressed && !back_inside.held,
            "window {window_factor} ui {ui_scale}: zero-slop return stays released"
        );
        assert_close(
            back_inside.target_opacity(),
            1.0,
            1e-5,
            "stays released target",
        );
    }
}

#[test]
fn pointer_move_slop_edges_at_every_scale() {
    // 10 dp slop: inflated half-width is 50 + 10 = 60 dp.
    for (window_factor, ui_scale) in SCALES {
        let mut app = actions_test_app();
        let button = spawn_button_at_scale(&mut app, window_factor, ui_scale, 10.0, 0.0);

        tap_down(&mut app, button);
        assert!(
            button_state(&app, button).pressed,
            "window {window_factor} ui {ui_scale}: press held"
        );
        complete_press_fade(&mut app);

        // Just inside the inflated edge (outside the exact bounds).
        move_pointer(
            &mut app,
            button,
            LOGICAL_CENTRE + Vec2::new(59.0, 0.0),
            ui_scale,
        );
        let inside_edge = button_state(&app, button);
        assert!(
            inside_edge.pressed && inside_edge.held && inside_edge.inside,
            "window {window_factor} ui {ui_scale}: 59 dp stays pressed"
        );
        assert_close(
            inside_edge.target_opacity(),
            CUPERTINO_BUTTON_PRESSED_OPACITY,
            1e-5,
            "inside inflated target",
        );

        // Just outside the inflated edge: un-presses, hold survives.
        move_pointer(
            &mut app,
            button,
            LOGICAL_CENTRE + Vec2::new(61.0, 0.0),
            ui_scale,
        );
        let outside_edge = button_state(&app, button);
        assert!(
            !outside_edge.pressed && outside_edge.held && !outside_edge.inside,
            "window {window_factor} ui {ui_scale}: 61 dp un-presses, hold survives"
        );
        assert_close(
            outside_edge.target_opacity(),
            1.0,
            1e-5,
            "outside inflated target",
        );

        // Returning inside the inflated edge re-presses.
        move_pointer(
            &mut app,
            button,
            LOGICAL_CENTRE + Vec2::new(59.0, 0.0),
            ui_scale,
        );
        let back = button_state(&app, button);
        assert!(
            back.pressed && back.held && back.inside,
            "window {window_factor} ui {ui_scale}: return re-presses"
        );
        tick(
            &mut app,
            Duration::from_secs_f32(CUPERTINO_BUTTON_RELEASE_FADE_SECS),
        );
        assert_close(
            button_state(&app, button).target_opacity(),
            CUPERTINO_BUTTON_PRESSED_OPACITY,
            1e-5,
            "re-press target",
        );
    }
}

#[test]
fn pointer_out_slop_edges_at_every_scale() {
    for (window_factor, ui_scale) in SCALES {
        let mut app = actions_test_app();
        let button = spawn_button_at_scale(&mut app, window_factor, ui_scale, 10.0, 0.0);

        tap_down(&mut app, button);
        assert!(
            button_state(&app, button).pressed,
            "window {window_factor} ui {ui_scale}: press held"
        );
        complete_press_fade(&mut app);

        out_pointer(
            &mut app,
            button,
            LOGICAL_CENTRE + Vec2::new(59.0, 0.0),
            ui_scale,
        );
        let inside_edge = button_state(&app, button);
        assert!(
            inside_edge.pressed && inside_edge.held && inside_edge.inside,
            "window {window_factor} ui {ui_scale}: pointer-out at 59 dp keeps press"
        );

        out_pointer(
            &mut app,
            button,
            LOGICAL_CENTRE + Vec2::new(61.0, 0.0),
            ui_scale,
        );
        let outside_edge = button_state(&app, button);
        assert!(
            !outside_edge.pressed && outside_edge.held && !outside_edge.inside,
            "window {window_factor} ui {ui_scale}: pointer-out at 61 dp un-presses"
        );
    }
}

#[test]
fn pointer_move_into_rounded_corner_releases_at_scale_2() {
    // The zero-slop hit test keeps Bevy's rounded-corner test: inside
    // the rect but outside the corner radius counts as outside.
    let mut app = actions_test_app();
    let button = spawn_button_at_scale(&mut app, 2.0, 1.0, 0.0, 10.0);

    tap_down(&mut app, button);
    assert!(button_state(&app, button).pressed, "press held");
    complete_press_fade(&mut app);

    // (49, 19) dp from the centre: inside the 100x40 rect, in the
    // cut-off corner of the 10 dp radius.
    move_pointer(
        &mut app,
        button,
        LOGICAL_CENTRE + Vec2::new(49.0, 19.0),
        1.0,
    );
    let corner = button_state(&app, button);
    assert!(
        !corner.pressed && !corner.inside,
        "the rounded corner cut-out releases the press"
    );
    assert_close(corner.target_opacity(), 1.0, 1e-5, "corner release target");
}

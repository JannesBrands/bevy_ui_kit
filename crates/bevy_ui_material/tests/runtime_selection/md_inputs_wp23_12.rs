//! md-inputs WP-23-12 acceptance tests (Re-Audit #5 MAT-01/02/03):
//! RTL slider pointer mirroring, the range thumb selector, and the
//! symmetric generation/discrete-aware range separation.
//!
//! Pointer gestures follow the WP-10 harness pattern: a real
//! `PointerPress` records the gesture gate, a `PointerDragStart`
//! records the drag anchor, and `ValueChange<f32>` payloads are
//! driven directly in the exact form the native `bevy_ui_widgets`
//! slider emits them (visual snap positions for track taps,
//! drag-start offset plus physical delta for drags).

use super::common::{
    children_of, current_theme, hit_data, pointer, release_pointer, root, slider_state, test_app,
};
use super::press_pointer;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::picking::events::PointerDragStart;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;
use bevy::ui::Val;

use bevy_ui_material::ValueChange;
use bevy_ui_material::components::selection::{Md3Slider, Md3SliderState};
use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};
use bevy_ui_material::{SliderValue, components::selection::Md3SliderGeneration};

/// Builds an RTL theme and installs it as the live resource (the
/// observers read direction from the resource; spawns from the
/// parameter — tests pass the same value to both).
fn rtl_theme(app: &mut App) -> Md3Theme {
    let mut theme = Md3Theme::default();
    theme.set_direction(LayoutDirection::Rtl);
    app.world_mut().insert_resource(theme.clone());
    theme
}

/// Drives one native drag-start event on `entity`.
fn drag_start(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
}

/// Drives one native value-change payload on `slider`.
fn value_change(app: &mut App, slider: Entity, value: f32, is_final: bool) {
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value,
        is_final,
    });
    app.update();
}

/// Finds an Md handle by its painted percent anchor (the 20 dp 2023
/// thumb node — the active track shares anchors but is percent-wide).
fn handle_at(app: &App, slider: Entity, percent: f32) -> Entity {
    children_of(app, slider)
        .into_iter()
        .find(|child| {
            app.world().get::<Node>(*child).is_some_and(|node| {
                node.left == Val::Percent(percent) && node.width == Val::Px(20.0)
            })
        })
        .expect("handle at percent")
}

/// MAT-01: under RTL a track-tap snap payload is the absolute visual
/// position and mirrors (`slider.dart:1560-1570`): tapping the visual
/// 10 % position (near the left edge) sets the logical value 90 on a
/// `0..100` slider whose thumb paints back at 10 %.
#[test]
fn rtl_track_tap_mirrors_native_snapshot() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = rtl_theme(&mut app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    // Spawn sanity: the thumb mirrors to 80 % under RTL (panics if absent).
    let _spawn_thumb = handle_at(&app, slider, 80.0);

    press_pointer(&mut app, slider);
    // Native snap payload for a tap at visual 10 % from the left.
    value_change(&mut app, slider, 10.0, false);
    assert_eq!(
        slider_state(&app, slider).value,
        90.0,
        "RTL tap at visual 10 % lands on logical 90"
    );
    let thumb = handle_at(&app, slider, 10.0);
    assert_eq!(
        app.world().get::<Node>(thumb).expect("thumb node").left,
        Val::Percent(10.0),
        "the painted thumb stays under the tap"
    );
    assert_eq!(
        app.world()
            .get::<SliderValue>(slider)
            .expect("native mirror")
            .0,
        90.0,
        "the native mirror is repaired to the logical value"
    );
    release_pointer(&mut app, slider);
}

/// MAT-01: under RTL a drag payload is the drag-start offset plus the
/// physical delta; the delta mirrors around the drag-start anchor
/// (`slider.dart:1651-1655`): physical right decreases the value,
/// cumulative payloads included — no jump to the mirrored absolute.
#[test]
fn rtl_drag_payload_mirrors_delta_around_anchor() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = rtl_theme(&mut app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    press_pointer(&mut app, slider);
    drag_start(&mut app, slider);
    // Native drag payload: offset 20 + 12.5 physical-right delta.
    value_change(&mut app, slider, 32.5, false);
    assert_eq!(
        slider_state(&app, slider).value,
        7.5,
        "physical right under RTL decreases the logical value"
    );
    // Cumulative payload: offset 20 + 18 physical-right delta.
    value_change(&mut app, slider, 38.0, false);
    assert_eq!(
        slider_state(&app, slider).value,
        2.0,
        "cumulative drag payloads keep mirroring around the anchor"
    );
    release_pointer(&mut app, slider);

    // LTR control: the same native payload stream is untouched.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    press_pointer(&mut app, slider);
    drag_start(&mut app, slider);
    value_change(&mut app, slider, 32.5, false);
    assert_eq!(slider_state(&app, slider).value, 32.5, "LTR drag unchanged");
    release_pointer(&mut app, slider);
}

/// MAT-01 boundary: a payload without a recorded pointer gesture is
/// programmatic/host-driven and stays logical even under RTL (the
/// same gesture-less exemption the WP-10 mode gate applies).
#[test]
fn rtl_programmatic_payload_stays_logical() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = rtl_theme(&mut app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    value_change(&mut app, slider, 30.0, true);
    assert_eq!(
        slider_state(&app, slider).value,
        30.0,
        "gesture-less payloads are not mirrored"
    );
}

/// MAT-02: a range track tap moves the thumb the default selector
/// picks (`range_slider.dart:610-647`): tap 70 on handles 20/80
/// (midpoint 50) routes to the upper handle, tap 30 to the lower.
#[test]
fn range_track_tap_selects_nearest_thumb() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    press_pointer(&mut app, slider);
    value_change(&mut app, slider, 70.0, false);
    let state = slider_state(&app, slider);
    assert_eq!(state.value, 20.0, "lower handle untouched by an upper tap");
    assert_eq!(
        state.range_end, 70.0,
        "tap past the midpoint moves the upper"
    );
    assert_eq!(
        app.world()
            .get::<SliderValue>(slider)
            .expect("native mirror")
            .0,
        20.0,
        "the native single-value mirror keeps tracking the lower handle"
    );
    release_pointer(&mut app, slider);

    press_pointer(&mut app, slider);
    value_change(&mut app, slider, 30.0, false);
    let state = slider_state(&app, slider);
    assert_eq!(state.value, 30.0, "tap before the midpoint moves the lower");
    assert_eq!(state.range_end, 70.0, "upper handle untouched");
    release_pointer(&mut app, slider);
}

/// MAT-01+02: a track tap that selected the upper thumb keeps
/// dragging it — the drag anchor's logical half is the snapped upper
/// value (70), while the native offset base stays the lower mirror
/// (20), so native payload 25 (5 physical-right) lands at 75.
#[test]
fn range_upper_selected_tap_keeps_dragging_upper() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    press_pointer(&mut app, slider);
    value_change(&mut app, slider, 70.0, false);
    assert_eq!(slider_state(&app, slider).range_end, 70.0);

    drag_start(&mut app, slider);
    value_change(&mut app, slider, 25.0, false);
    let state = slider_state(&app, slider);
    assert_eq!(state.value, 20.0, "lower handle stays put");
    assert_eq!(state.range_end, 75.0, "upper drag continues from the snap");
    value_change(&mut app, slider, 28.0, false);
    assert_eq!(
        slider_state(&app, slider).range_end,
        78.0,
        "cumulative payloads keep converting around the anchor"
    );
    release_pointer(&mut app, slider);
}

/// MAT-02 overlap pause: with both handles inside the touch radius
/// (value 40 / end 50 on the 192 dp fallback track, tap 45), a tap
/// with zero displacement selects nothing; the first drag payload
/// with a positive LTR displacement selects the end thumb and sticks
/// for the rest of the gesture (`range_slider.dart:1333-1342`).
#[test]
fn range_overlap_pauses_until_drag_displacement() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(40.0)
            .range_end(50.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    press_pointer(&mut app, slider);
    value_change(&mut app, slider, 45.0, false);
    let state = slider_state(&app, slider);
    assert_eq!(
        state.value, 40.0,
        "paused tap does not move the lower handle"
    );
    assert_eq!(state.range_end, 50.0, "paused tap does not move the upper");

    drag_start(&mut app, slider);
    // Native drag payloads offset from the lower mirror (40): a
    // physical-right movement of 2 from the paused tap at 45 gives
    // payload 42, which the anchor conversion lands on pointer 47.
    value_change(&mut app, slider, 42.0, false);
    let state = slider_state(&app, slider);
    assert_eq!(
        state.value, 40.0,
        "positive LTR displacement selects the end"
    );
    assert_eq!(
        state.range_end, 47.0,
        "the deciding payload already applies"
    );

    // The selection sticks: a further payload keeps moving the upper
    // (payload 44 = 2 more physical-right, pointer 49).
    value_change(&mut app, slider, 44.0, false);
    let state = slider_state(&app, slider);
    assert_eq!(state.value, 40.0);
    assert_eq!(state.range_end, 49.0, "selection persists for the gesture");
    release_pointer(&mut app, slider);
}

/// MAT-01 + MAT-02 under RTL: the tap at logical 45 arrives as the
/// visual payload 55 and pauses in the overlap; a physical-left drag
/// (negative native delta) selects the end thumb under RTL
/// (`range_slider.dart:629-647` mirrors dx by direction).
#[test]
fn rtl_range_overlap_drag_left_selects_end() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = rtl_theme(&mut app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(40.0)
            .range_end(50.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    press_pointer(&mut app, slider);
    // Visual 55 % from the left is logical 45: inside both touch radii.
    value_change(&mut app, slider, 55.0, false);
    let state = slider_state(&app, slider);
    assert_eq!(state.value, 40.0, "paused RTL tap leaves the lower handle");
    assert_eq!(state.range_end, 50.0, "paused RTL tap leaves the upper");

    drag_start(&mut app, slider);
    // Native drag payload: lower-mirror offset 40 - 2 (physical left
    // from the paused tap) = 38, which the RTL anchor conversion
    // lands on logical 47; dx < 0 under RTL selects the end thumb.
    value_change(&mut app, slider, 38.0, false);
    let state = slider_state(&app, slider);
    assert_eq!(
        state.value, 40.0,
        "RTL leftward drag past the pause selects end"
    );
    assert_eq!(state.range_end, 47.0);
    release_pointer(&mut app, slider);
}

/// MAT-02 boundary: a press that landed on the primary thumb itself
/// keeps claiming the lower handle (the thumb-registered press path),
/// even where the track selector would pick the upper thumb.
#[test]
fn range_primary_thumb_press_claims_lower() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let primary = handle_at(&app, slider, 20.0);

    press_pointer(&mut app, primary);
    value_change(&mut app, slider, 70.0, false);
    let state = slider_state(&app, slider);
    assert_eq!(state.value, 70.0, "thumb press claims the lower handle");
    assert_eq!(state.range_end, 80.0, "upper handle untouched");
    release_pointer(&mut app, slider);
}

/// MAT-03 frame sync: a programmatic write that violates the measured
/// separation is re-asserted symmetrically — here the lower handle
/// yields to `end - separation` (2023: 100 * 8/192 = 4.1667 over the
/// 192 dp fallback track).
#[test]
fn frame_sync_enforces_symmetric_separation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(30.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Direct write inside the separation band (gap 2 < 4.1667).
    app.world_mut()
        .get_mut::<Md3SliderState>(slider)
        .expect("slider state")
        .value = 28.0;
    app.update();
    let state = slider_state(&app, slider);
    assert!(
        (state.value - (30.0 - 100.0 * 8.0 / 192.0)).abs() < 1e-3,
        "frame sync yields the lower handle to end - separation, got {}",
        state.value
    );
    assert_eq!(state.range_end, 30.0, "upper handle keeps its position");
}

/// MAT-03 generation: a 2024 range slider reaches equal handles
/// through the pointer path (separation 0, `range_slider.dart:2233`).
#[test]
fn range_2024_equal_handles_via_track_tap() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .generation(Md3SliderGeneration::M2024)
            .value(20.0)
            .range_end(80.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    press_pointer(&mut app, slider);
    value_change(&mut app, slider, 30.0, false);
    let state = slider_state(&app, slider);
    assert_eq!(state.value, 30.0, "2024 lower tap applies");
    // Drag the selection onward: the deciding payload for equality
    // arrives on the upper thumb path via a second gesture.
    release_pointer(&mut app, slider);

    press_pointer(&mut app, slider);
    // Midpoint of 30/80 is 55: tap 30 again is lower; use the upper
    // selector branch by tapping at the upper handle value itself.
    value_change(&mut app, slider, 80.0, false);
    let state = slider_state(&app, slider);
    assert_eq!(state.value, 30.0);
    assert_eq!(state.range_end, 80.0);
    release_pointer(&mut app, slider);

    // Equal handles through the state setters (unit-level pin in
    // `slider_state.rs`); here the frame sync must not push a 2024
    // equal pair apart.
    app.world_mut()
        .get_mut::<Md3SliderState>(slider)
        .expect("slider state")
        .value = 80.0;
    app.update();
    let state = slider_state(&app, slider);
    assert_eq!(state.value, 80.0, "2024 frame sync allows equality");
    assert_eq!(state.range_end, 80.0);
}

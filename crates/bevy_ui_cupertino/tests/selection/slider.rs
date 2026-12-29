//! Slider tests, split from `selection`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use accesskit::Role;
use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKey};
use bevy::input::{ButtonState, InputPlugin};
use bevy::input_focus::{
    FocusCause, FocusedInput, InputDispatchPlugin, InputFocus, InputFocusPlugin,
};
use bevy::math::Vec2;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{MinimalPlugins, Window};
use bevy::ui::{
    BackgroundColor, ComputedNode, ComputedUiRenderTargetInfo, UiGlobalTransform, UiRect, Val,
};
use bevy::ui_widgets::{Slider, SliderRange, SliderStep, SliderThumb, SliderValue};
use bevy::window::PrimaryWindow;
use bevy_a11y::AccessibilityNode;

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoSelectionPlugin, CupertinoSlider, CupertinoSliderChanged,
    CupertinoSliderState, SLIDER_DEFAULT_WIDTH_DP, SLIDER_HEIGHT_DP, SLIDER_PADDING_DP,
    SLIDER_THUMB_DIAMETER_DP, SLIDER_TRACK_HEIGHT_DP,
};
use bevy_ui_cupertino::foundation::UiOpacity;
use bevy_ui_cupertino::foundations::{
    CupertinoBgColor, CupertinoColors, CupertinoFoundationsPlugin, CupertinoThemeData,
};

use super::common::{
    bevy_driven_app, node, pickers_test_app, selection_test_app, spawn_widget, tick,
};
use super::{child_with, collect, collected, drag, hit_data, key, pointer_at, press};

// ── CupertinoSlider ─────────────────────────────────────────────────

#[test]
fn slider_geometry_matches_ios_metrics() {
    assert_eq!(SLIDER_THUMB_DIAMETER_DP, 28.0);
    assert_eq!(SLIDER_TRACK_HEIGHT_DP, 2.0);
    assert_eq!(SLIDER_HEIGHT_DP, 44.0);
    assert_eq!(SLIDER_DEFAULT_WIDTH_DP, 176.0);

    let state = CupertinoSliderState::new(0.5);
    assert_eq!(state.track_length(), 160.0);
    assert_eq!(state.thumb_travel(), 132.0);
    assert_eq!(state.fraction_at_x(8.0), 0.0);
    assert_eq!(state.fraction_at_x(88.0), 0.5);
    assert_eq!(state.fraction_at_x(168.0), 1.0);
    // Positions outside the track clamp.
    assert_eq!(state.fraction_at_x(-40.0), 0.0);
    assert_eq!(state.fraction_at_x(400.0), 1.0);
}

#[test]
fn slider_thumb_hit_zone_matches_flutter_hit_test() {
    // Flutter reference: `(position.dx - _thumbCenter).abs() <
    // CupertinoThumbPainter.radius + _kPadding` (`slider.dart:552-554`),
    // thumb radius 14 + padding 8 = 22, strict inequality.
    let mut state = CupertinoSliderState::new(0.0);
    state.max = 100.0;
    // LTR at value 0: centre = 8 + 14 = 22.
    assert!(
        !state.hit_test_thumb(0.0, false),
        "exactly radius+padding away misses"
    );
    assert!(state.hit_test_thumb(1.0, false));
    assert!(state.hit_test_thumb(22.0, false));
    assert!(state.hit_test_thumb(43.9, false));
    assert!(!state.hit_test_thumb(44.0, false));
    // RTL mirrors the centre (value 0 rests at the right end):
    // centre = 8 + 14 + 132 = 154 on the default 176 width.
    assert!(state.hit_test_thumb(140.0, true));
    assert!(!state.hit_test_thumb(120.0, true));
    assert_eq!(state.thumb_center_x(true), 154.0);
    assert_eq!(state.visual_fraction(true), 1.0);
    state.set_value(100.0);
    assert_eq!(state.thumb_center_x(true), 22.0);
    assert_eq!(state.visual_fraction(false), 1.0);
}

#[test]
fn slider_active_color_follows_runtime_primary_change() {
    // Regression: the spawn-derived active colour copied the primary
    // value, so a runtime `primary_color` change never reached the
    // active track. An explicit `activeColor` must stay put.
    let mut app = selection_test_app();
    let derived = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let explicit = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .active_color(CupertinoColors::SYSTEM_GREEN)
            .spawn(commands, parent, theme)
    });
    app.update();

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .primary_color = CupertinoColors::SYSTEM_RED;
    app.update();

    let derived_active = slider_part(&app, derived, CupertinoControlPart::SliderActiveTrack);
    assert_eq!(
        app.world()
            .entity(derived_active)
            .get::<CupertinoBgColor>()
            .expect("active track binding")
            .0,
        CupertinoColors::SYSTEM_RED,
        "spawn-derived active track follows the runtime primary"
    );
    let explicit_active = slider_part(&app, explicit, CupertinoControlPart::SliderActiveTrack);
    assert_eq!(
        app.world()
            .entity(explicit_active)
            .get::<CupertinoBgColor>()
            .expect("active track binding")
            .0,
        CupertinoColors::SYSTEM_GREEN,
        "explicit activeColor is untouched by primary changes"
    );
}

#[test]
fn slider_colors_follow_builder_and_theme_primary() {
    // Flutter reference: `activeColor` defaults to the theme primary
    // colour, `thumbColor` to white (`slider.dart:87-88,282-286`).
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .primary_color = CupertinoColors::SYSTEM_RED;
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let active = slider_part(&app, slider, CupertinoControlPart::SliderActiveTrack);
    let binding = app
        .world()
        .entity(active)
        .get::<CupertinoBgColor>()
        .expect("active track binding");
    assert_eq!(
        binding.0,
        CupertinoColors::SYSTEM_RED,
        "default follows primary"
    );
    let thumb = slider_part(&app, slider, CupertinoControlPart::SliderThumb);
    let binding = app
        .world()
        .entity(thumb)
        .get::<CupertinoBgColor>()
        .expect("thumb binding");
    assert_eq!(binding.0, CupertinoColors::WHITE, "thumb defaults to white");

    // Explicit builder colours win over the defaults.
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .active_color(CupertinoColors::SYSTEM_GREEN)
            .thumb_color(CupertinoColors::SYSTEM_RED)
            .spawn(commands, parent, theme)
    });
    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert_eq!(state.active_color, CupertinoColors::SYSTEM_GREEN);
    assert_eq!(state.thumb_color, CupertinoColors::SYSTEM_RED);
    let thumb = slider_part(&app, slider, CupertinoControlPart::SliderThumb);
    let background = app
        .world()
        .entity(thumb)
        .get::<BackgroundColor>()
        .expect("thumb background");
    assert_eq!(background.0, CupertinoColors::SYSTEM_RED.color);
}

#[test]
fn slider_disabled_paints_at_solved_half_opacity() {
    // Flutter wraps a disabled slider in `Opacity(0.5)`
    // (`slider.dart:20-21,296-299`): every part's nominal alpha
    // halves, re-solved against the scaffold at paint time. The
    // white thumb on the white scaffold stays opaque white (its
    // opacity-layer composite over the page is still white); there
    // is no root `UiOpacity`.
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(25.0)
            .range(0.0, 100.0)
            .disabled()
            .spawn(commands, parent, theme)
    });
    assert!(
        app.world().entity(slider).get::<UiOpacity>().is_none(),
        "disabled sliders carry no root opacity dimming"
    );
    let thumb = slider_part(&app, slider, CupertinoControlPart::SliderThumb);
    let background = app
        .world()
        .entity(thumb)
        .get::<BackgroundColor>()
        .expect("thumb background");
    assert_eq!(background.0, CupertinoColors::WHITE.color);
    let active = slider_part(&app, slider, CupertinoControlPart::SliderActiveTrack);
    let background = app
        .world()
        .entity(active)
        .get::<BackgroundColor>()
        .expect("active background");
    let expected = bevy_ui_cupertino::foundation::srgb_exact_color(
        CupertinoColors::ACTIVE_BLUE.color,
        bevy::color::Color::WHITE,
        0.5,
    );
    let (actual_lin, expected_lin) = (background.0.to_linear(), expected.to_linear());
    assert!(
        (background.0.alpha() - expected.alpha()).abs() < 1e-4
            && (actual_lin.red - expected_lin.red).abs() < 1e-3
            && (actual_lin.green - expected_lin.green).abs() < 1e-3
            && (actual_lin.blue - expected_lin.blue).abs() < 1e-3,
        "disabled active track paints at the exact-solved half alpha: {:?} vs {expected:?}",
        background.0
    );
}

#[test]
fn slider_repaints_active_track_when_disabled_changes_at_runtime() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(25.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    app.update();
    let active = slider_part(&app, slider, CupertinoControlPart::SliderActiveTrack);
    let active_alpha = |app: &App| {
        app.world()
            .entity(active)
            .get::<BackgroundColor>()
            .expect("active background")
            .0
            .alpha()
    };
    assert_eq!(
        active_alpha(&app),
        CupertinoColors::ACTIVE_BLUE.color.alpha(),
        "enabled active track paints at full alpha"
    );
    app.world_mut()
        .get_mut::<CupertinoSliderState>(slider)
        .expect("slider state")
        .disabled = true;
    app.update();
    assert_eq!(
        active_alpha(&app),
        bevy_ui_cupertino::foundation::srgb_exact_color(
            CupertinoColors::ACTIVE_BLUE.color,
            bevy::color::Color::WHITE,
            0.5,
        )
        .alpha(),
        "disabling at runtime dims the active track to the scaffold-solved half alpha"
    );
    app.world_mut()
        .get_mut::<CupertinoSliderState>(slider)
        .expect("slider state")
        .disabled = false;
    app.update();
    assert_eq!(
        active_alpha(&app),
        CupertinoColors::ACTIVE_BLUE.color.alpha(),
        "re-enabling at runtime restores full alpha"
    );
}

#[test]
fn spawned_rtl_slider_paints_mirrored_geometry() {
    // Flutter reference: RTL mirrors the visual position
    // (`slider.dart:488-498`) and paints the active segment on the
    // right of the thumb centre (`slider.dart:566-597`).
    let mut app = selection_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = bevy_ui_cupertino::foundations::CupertinoTextDirection::Rtl;
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(25.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    // Travel 132: visual fraction 0.75 -> thumb left 99; active
    // segment from centre 113 to the right end, width 14 + 33 = 47.
    let thumb = slider_part(&app, slider, CupertinoControlPart::SliderThumb);
    assert_eq!(node(&app, thumb).left, Val::Px(99.0));
    let active = slider_part(&app, slider, CupertinoControlPart::SliderActiveTrack);
    assert_eq!(node(&app, active).left, Val::Px(113.0));
    assert_eq!(node(&app, active).width, Val::Px(47.0));
}

#[test]
fn spawned_slider_places_thumb_on_the_track() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    assert_eq!(node(&app, slider).width, Val::Percent(100.0));
    assert_eq!(node(&app, slider).height, Val::Px(SLIDER_HEIGHT_DP));
    // The root carries the 8 dp padding; the inner track entity fills the
    // remaining content box.
    assert_eq!(
        node(&app, slider).padding,
        UiRect::horizontal(Val::Px(SLIDER_PADDING_DP))
    );
    let inner = slider_inner(&app, slider);
    assert_eq!(node(&app, inner).width, Val::Percent(100.0));
    assert_eq!(node(&app, inner).height, Val::Px(SLIDER_HEIGHT_DP));

    let active = slider_part(&app, slider, CupertinoControlPart::SliderActiveTrack);
    assert_eq!(node(&app, active).width, Val::Px(80.0));

    let thumb = slider_part(&app, slider, CupertinoControlPart::SliderThumb);
    assert_eq!(node(&app, thumb).width, Val::Px(SLIDER_THUMB_DIAMETER_DP));
    // Inner coordinates: halfway along the 132 dp travel is 66 dp.
    assert_eq!(node(&app, thumb).left, Val::Px(66.0));
}

#[test]
fn slider_width_override_pins_the_root() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.5)
            .width(240.0)
            .spawn(commands, parent, theme)
    });
    assert_eq!(node(&app, slider).width, Val::Px(240.0));

    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert_eq!(state.width, 240.0);
    assert_eq!(state.track_length(), 224.0);
    assert_eq!(state.thumb_travel(), 196.0);

    let track = slider_part(&app, slider, CupertinoControlPart::SliderTrack);
    assert_eq!(node(&app, track).width, Val::Px(224.0));
}

#[test]
fn slider_keyboard_arrows_step_and_clamp() {
    // Bevy-driven shape (dispatch + window): Bevy owns the horizontal
    // keys in native space, Cupertino's focused-input observer owns
    // the vertical ones (WP-9).
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    let inner = slider_inner(&app, slider);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(inner, FocusCause::Navigated);

    key(&mut app, KeyCode::ArrowRight);
    key(&mut app, KeyCode::ArrowLeft);
    key(&mut app, KeyCode::Home);
    key(&mut app, KeyCode::ArrowLeft);
    key(&mut app, KeyCode::End);

    let values: Vec<f32> = collected(&events).iter().map(|event| event.value).collect();
    assert_eq!(values.len(), 4);
    for (actual, expected) in values.iter().zip([60.0, 50.0, 0.0, 100.0]) {
        assert!((*actual - expected).abs() < 1e-3, "{actual} != {expected}");
    }

    // RTL mirrors the horizontal arrows (one frame for the sync pass
    // to re-mirror `SliderValue` under the new direction).
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = bevy_ui_cupertino::foundations::CupertinoTextDirection::Rtl;
    app.update();
    key(&mut app, KeyCode::ArrowRight);
    let last = collected(&events).last().copied().map(|event| event.value);
    assert!(last.is_some_and(|value| (value - 90.0).abs() < 1e-3));
}

#[test]
fn discrete_slider_display_snaps_under_reduced_motion() {
    let mut state = CupertinoSliderState::new(0.0);
    state.min = 0.0;
    state.max = 100.0;
    state.divisions = Some(4);
    state.set_value_animated(75.0);
    assert!(state.display_value() < 75.0);
    assert!(state.advance(0.001, true));
    assert_eq!(state.display_value(), 75.0);
}

#[test]
fn slider_disabled_emits_nothing() {
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(25.0)
            .range(0.0, 100.0)
            .disabled()
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    let inner = slider_inner(&app, slider);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(inner, FocusCause::Navigated);

    press(&mut app, inner, 88.0);
    drag(&mut app, inner, 40.0);
    key(&mut app, KeyCode::ArrowRight);

    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert_eq!(state.value, 25.0);
    assert!(!state.dragging);
    assert_eq!(collected(&events), [] as [CupertinoSliderChanged; 0]);
}

// ── CupertinoSlider on Bevy Slider (P3.5 pilot) ─────────────────────

/// Returns the inner track entity of a slider (its child carrying
/// `SliderValue`).
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared between the split slider test modules"
)]
pub(crate) fn slider_inner(app: &App, slider: Entity) -> Entity {
    let children = app
        .world()
        .entity(slider)
        .get::<Children>()
        .expect("slider root with children");
    children
        .iter()
        .copied()
        .find(|child| app.world().entity(*child).contains::<SliderValue>())
        .expect("inner track entity carrying SliderValue")
}

/// Finds a visual part of a slider (visuals are grandchildren of the root,
/// inside the inner track entity).
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared between the split slider test modules"
)]
pub(crate) fn slider_part(app: &App, slider: Entity, part: CupertinoControlPart) -> Entity {
    let inner = slider_inner(app, slider);
    child_with(app, inner, part)
}

/// Returns the Bevy `SliderValue` carried by the slider's inner entity.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared between the split slider test modules"
)]
pub(crate) fn bevy_slider_value(app: &App, entity: Entity) -> f32 {
    let inner = slider_inner(app, entity);
    app.world()
        .entity(inner)
        .get::<SliderValue>()
        .expect("bevy slider value")
        .0
}

/// Triggers a Bevy-style drag start (anchors Bevy's drag offset).
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared between the split slider test modules"
)]
pub(crate) fn bevy_drag_start(app: &mut App, inner: Entity) {
    app.world_mut().trigger(PointerDragStart {
        entity: inner,
        pointer: pointer_at(8.0),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
}

/// Triggers a Bevy drag with `total_x` as the *total* distance from drag
/// start (Bevy's drag observer scales `distance`, not `delta`).
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared between the split slider test modules"
)]
pub(crate) fn bevy_drag_total(app: &mut App, inner: Entity, total_x: f32) {
    app.world_mut().trigger(PointerDrag {
        entity: inner,
        pointer: pointer_at(8.0 + total_x),
        button: PointerButton::Primary,
        distance: Vec2::new(total_x, 0.0),
        delta: Vec2::new(total_x, 0.0),
    });
    app.update();
}

/// Triggers a Bevy drag end at `total_x` total distance from drag start.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared between the split slider test modules"
)]
pub(crate) fn bevy_drag_end(app: &mut App, inner: Entity, total_x: f32) {
    app.world_mut().trigger(PointerDragEnd {
        entity: inner,
        pointer: pointer_at(8.0 + total_x),
        button: PointerButton::Primary,
        distance: Vec2::new(total_x, 0.0),
    });
    app.update();
}

/// Fakes a resolved layout pass for a slider: the *inner* track entity
/// gets a 160x44 `ComputedNode` (176 root minus 2x8 padding) centred where
/// the root centre sits on the surface, and the thumb a 28x28 one, so
/// Bevy's pointer observers — which require `ComputedNode` — can drive it,
/// exactly as they would after a real `UiPlugin` layout.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared between the split slider test modules"
)]
pub(crate) fn fake_slider_layout(app: &mut App, slider: Entity) {
    let inner = slider_inner(app, slider);
    let thumb = slider_part(app, slider, CupertinoControlPart::SliderThumb);
    let track_width = 2.0f32.mul_add(-SLIDER_PADDING_DP, SLIDER_DEFAULT_WIDTH_DP);
    app.world_mut().entity_mut(inner).insert((
        ComputedNode {
            size: Vec2::new(track_width, SLIDER_HEIGHT_DP),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(SLIDER_DEFAULT_WIDTH_DP * 0.5, SLIDER_HEIGHT_DP * 0.5),
        ComputedUiRenderTargetInfo::default(),
    ));
    app.world_mut().entity_mut(thumb).insert(ComputedNode {
        size: Vec2::new(SLIDER_THUMB_DIAMETER_DP, SLIDER_THUMB_DIAMETER_DP),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
}

#[test]
fn spawned_slider_carries_bevy_behavior_components() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(62.0)
            .range(0.0, 100.0)
            .divisions(4)
            .spawn(commands, parent, theme)
    });

    // Bevy behavior lives on the inner track entity, not the root.
    assert!(!app.world().entity(slider).contains::<Slider>());
    let inner = slider_inner(&app, slider);
    let world = app.world().entity(inner);
    assert!(world.contains::<Slider>());
    // The Bevy value starts at the quantized Cupertino value (62 snaps to
    // the 50 step), and the step mirrors the one-division keyboard step.
    assert_eq!(world.get::<SliderValue>().expect("slider value").0, 50.0);
    let range = world.get::<SliderRange>().expect("slider range");
    assert_eq!(range.start(), 0.0);
    assert_eq!(range.end(), 100.0);
    assert_eq!(world.get::<SliderStep>().expect("slider step").0, 25.0);

    let thumb = slider_part(&app, slider, CupertinoControlPart::SliderThumb);
    assert!(app.world().entity(thumb).contains::<SliderThumb>());
}

#[test]
fn bevy_keyboard_steps_cupertino_slider() {
    // Bevy-driven shape (see `bevy_driven_app`): input + focused-input
    // dispatch registered, so Bevy's focused-input observer handles
    // slider horizontal keys (registration order vs.
    // `CupertinoSelectionPlugin` does not matter — see
    // `slider_keyboard_delegation_is_order_independent`).
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    let inner = slider_inner(&app, slider);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(inner, FocusCause::Navigated);

    // The continuous keyboard step is 10 % of the range; Bevy's focused
    // -input observer proposes ±step through `ValueChange`, which the
    // Cupertino observer applies and writes back to `SliderValue`.
    key(&mut app, KeyCode::ArrowRight);
    assert_eq!(bevy_slider_value(&app, slider), 60.0);
    key(&mut app, KeyCode::ArrowLeft);
    key(&mut app, KeyCode::Home);
    key(&mut app, KeyCode::End);
    // Bevy has no ArrowUp/Down handling; the Cupertino handler keeps
    // those (End clamped at 100, so step up is a no-op first).
    key(&mut app, KeyCode::Home);
    key(&mut app, KeyCode::ArrowUp);

    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert_eq!(state.value, 10.0);
    assert_eq!(bevy_slider_value(&app, slider), 10.0);
    let values: Vec<f32> = collected(&events).iter().map(|event| event.value).collect();
    assert_eq!(values, vec![60.0, 50.0, 0.0, 100.0, 0.0, 10.0]);
}

#[test]
fn bevy_keyboard_mirrors_arrows_in_rtl() {
    // Bevy-driven shape (see `bevy_driven_app`): input + focused-input
    // dispatch registered. WP-9: `Slider` stays mounted in RTL; Bevy's
    // focused-input observer owns the horizontal keys in *native*
    // value space and the Cupertino `ValueChange` observer mirrors
    // each proposal (`x → min + max − x`), so ArrowRight steps the
    // logical value down and ArrowLeft up (Flutter's material slider
    // mirrors the horizontal intents in RTL,
    // `material/slider.dart:745-750`). Home/End are Bevy's native
    // track ends: in RTL Home lands on the logical maximum (visual
    // track start) and End on the logical minimum. ArrowUp is
    // Cupertino's focused-input observer and stays logical.
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = bevy_ui_cupertino::foundations::CupertinoTextDirection::Rtl;
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(inner, FocusCause::Navigated);

    assert!(
        app.world().entity(inner).contains::<Slider>(),
        "Slider stays mounted in RTL (stable schema, no direction gate)"
    );
    key(&mut app, KeyCode::ArrowRight);
    key(&mut app, KeyCode::ArrowLeft);
    key(&mut app, KeyCode::Home);
    key(&mut app, KeyCode::End);
    key(&mut app, KeyCode::ArrowUp);
    let values: Vec<f32> = collected(&events).iter().map(|event| event.value).collect();
    assert_eq!(values, vec![40.0, 50.0, 100.0, 0.0, 10.0]);
    // The native copy is the mirror image of the logical value.
    assert_eq!(bevy_slider_value(&app, slider), 90.0);

    // Flipping back to LTR re-mirrors `SliderValue` (logical value and
    // event history untouched) and delegation resumes with a single
    // step in the other direction.
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = bevy_ui_cupertino::foundations::CupertinoTextDirection::Ltr;
    app.update();
    assert!(app.world().entity(inner).contains::<Slider>());
    assert_eq!(bevy_slider_value(&app, slider), 10.0);
    key(&mut app, KeyCode::ArrowRight);
    let values: Vec<f32> = collected(&events).iter().map(|event| event.value).collect();
    assert_eq!(values, vec![40.0, 50.0, 100.0, 0.0, 10.0, 20.0]);
}

#[test]
fn direction_is_selection_only_in_cupertino_today() {
    // DOCUMENTATION TEST — pins the current intended split: the selection
    // controls (slider, switch) read `CupertinoTextDirection` and mirror
    // horizontal input under RTL, while pickers (and likewise navigation
    // and containment) do not consult it today. If direction support is
    // widened deliberately, update this test in the same change.
    //
    // Selection side: an RTL slider mirrors its horizontal arrows.
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = bevy_ui_cupertino::foundations::CupertinoTextDirection::Rtl;
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(inner, FocusCause::Navigated);
    key(&mut app, KeyCode::ArrowRight);
    let value = |app: &App| {
        app.world()
            .entity(slider)
            .get::<CupertinoSliderState>()
            .expect("slider state")
            .value
    };
    assert_eq!(
        value(&app),
        40.0,
        "RTL selection control: ArrowRight steps the value down (mirrored)"
    );
    key(&mut app, KeyCode::ArrowLeft);
    assert_eq!(
        value(&app),
        50.0,
        "RTL selection control: ArrowLeft steps up"
    );

    // Non-selection side: a picker wheel under the same RTL theme behaves
    // exactly as in LTR — ArrowDown still advances, ArrowUp still goes
    // back, with no mirroring or swapping.
    let mut app = pickers_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = bevy_ui_cupertino::foundations::CupertinoTextDirection::Rtl;
    let picker = spawn_widget(&mut app, |commands, parent, theme| {
        bevy_ui_cupertino::components::pickers::CupertinoPicker::new()
            .items(["A", "B", "C"])
            .spawn(commands, parent, theme)
    });
    let press_focused = |app: &mut App, key_code: KeyCode| {
        app.world_mut().trigger(FocusedInput::new(
            picker,
            KeyboardInput {
                key_code,
                logical_key: Key::Unidentified(NativeKey::Unidentified),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            },
            Entity::PLACEHOLDER,
        ));
        for _ in 0..12 {
            tick(app, Duration::from_millis(50));
        }
    };
    let wheel_index = |app: &App| {
        app.world()
            .entity(picker)
            .get::<bevy_ui_cupertino::components::pickers::CupertinoWheelState>()
            .expect("wheel state")
            .selected_index()
    };
    press_focused(&mut app, KeyCode::ArrowDown);
    assert_eq!(
        wheel_index(&app),
        1,
        "RTL picker (non-selection): ArrowDown still advances, unmirrored"
    );
    press_focused(&mut app, KeyCode::ArrowUp);
    assert_eq!(wheel_index(&app), 0);
}

#[test]
fn cupertino_and_bevy_values_sync_both_ways() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(10.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);

    // Programmatic Cupertino write (pure state method, no Bevy event)
    // flows into `SliderValue` on the next frame, without emitting.
    app.world_mut()
        .get_mut::<CupertinoSliderState>(slider)
        .expect("slider state mut")
        .set_value(42.0);
    app.update();
    assert_eq!(bevy_slider_value(&app, slider), 42.0);
    assert_eq!(collected(&events), [] as [CupertinoSliderChanged; 0]);

    // A direct Bevy-side insert (host data binding on the inner entity)
    // flows back into the Cupertino state and emits like any other change.
    let inner = slider_inner(&app, slider);
    app.world_mut().entity_mut(inner).insert(SliderValue(30.0));
    app.update();
    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert_eq!(state.value, 30.0);
    assert_eq!(
        collected(&events),
        vec![CupertinoSliderChanged {
            entity: slider,
            value: 30.0,
        }]
    );
}

#[test]
fn slider_both_sides_moving_to_same_value_emits_nothing() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(10.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);

    // Own programmatic write and a native `SliderValue` insert in the
    // same frame agree: the value follows exactly once, nothing emits.
    app.world_mut()
        .get_mut::<CupertinoSliderState>(slider)
        .expect("slider state mut")
        .set_value(42.0);
    let inner = slider_inner(&app, slider);
    app.world_mut().entity_mut(inner).insert(SliderValue(42.0));
    app.update();
    app.update();
    let state = app
        .world()
        .entity(slider)
        .get::<CupertinoSliderState>()
        .expect("slider state");
    assert_eq!(state.value, 42.0);
    assert_eq!(bevy_slider_value(&app, slider), 42.0);
    assert_eq!(collected(&events), [] as [CupertinoSliderChanged; 0]);
}

#[test]
fn selection_plugin_does_not_double_register_slider_plugin() {
    // Hosts that add Bevy's `SliderPlugin` themselves (e.g. via
    // `UiWidgetsPlugins`) before `CupertinoSelectionPlugin` must not hit
    // Bevy's duplicate-plugin panic: the Cupertino plugin guards with
    // `is_plugin_added`.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(bevy::ui_widgets::SliderPlugin);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoSelectionPlugin);

    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(25.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    assert_eq!(bevy_slider_value(&app, slider), 25.0);
}

#[test]
fn slider_keyboard_delegation_is_order_independent() {
    // Registering `InputDispatchPlugin` *after*
    // `CupertinoSelectionPlugin` must still delegate horizontal keys to
    // Bevy exactly once: ownership is per-key at the `FocusedInput`
    // observer level (WP-9), with no runtime dispatch probe.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoSelectionPlugin);
    app.add_plugins((InputPlugin, InputFocusPlugin, InputDispatchPlugin));
    let _window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.update();

    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(50.0)
            .range(0.0, 100.0)
            .spawn(commands, parent, theme)
    });
    let inner = slider_inner(&app, slider);
    let events = collect::<CupertinoSliderChanged>(&mut app, slider);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(inner, FocusCause::Navigated);

    key(&mut app, KeyCode::ArrowRight);
    // Up is not in Bevy's key map: Cupertino's focused-input observer
    // owns it, still exactly once.
    key(&mut app, KeyCode::ArrowUp);

    let values: Vec<f32> = collected(&events).iter().map(|event| event.value).collect();
    assert_eq!(values, vec![60.0, 70.0]);
    assert_eq!(bevy_slider_value(&app, slider), 70.0);
}

#[test]
fn slider_label_builder_sets_the_inner_accessibility_label() {
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(25.0)
            .range(0.0, 100.0)
            .label("Volume")
            .spawn(commands, parent, theme)
    });
    app.update();
    let inner = slider_inner(&app, slider);
    let node = app
        .world()
        .get::<AccessibilityNode>(inner)
        .expect("slider inner accessibility node");
    assert_eq!(node.role(), Role::Slider);
    assert_eq!(node.label(), Some("Volume"));
}

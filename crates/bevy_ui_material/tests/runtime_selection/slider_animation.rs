use super::common::{
    assert_percent, background_token, children_of, current_theme, hit_data, pointer, root,
    slider_state, test_app, tick,
};

use super::descendants;

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::picking::events::{PointerDrag, PointerDragStart, PointerPress, PointerRelease};
use std::time::Duration;

use bevy::picking::pointer::PointerButton;
use bevy::prelude::{Node, Text, Vec2};
use bevy::text::{FontSize, TextFont};

use bevy::ui::{BackgroundColor, Display, UiTransform, Val};

use bevy_ui_material::components::selection::sliders_menus::Md3SliderOverlay;

use bevy_ui_material::components::selection::{
    Md3Slider, Md3SliderOrientation, Md3SliderState, Md3SliderValueBubble,
};

use bevy_ui_material::core::interaction::Md3InteractionState;

use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_layer::{srgb_blended_color, srgb_matched_color_to};

use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};

use bevy_ui_material::ValueChange;

/// Opacity Flutter paints slider tick marks with (`slider.dart:2206-2215`).
const TICK_ALPHA: f32 = 0.38;

/// Collects the 4 dp tick dots of a discrete slider, ordered by position.
fn slider_ticks(app: &App, slider: Entity) -> Vec<Entity> {
    let mut ticks: Vec<Entity> = children_of(app, slider)
        .into_iter()
        .filter(|child| {
            app.world()
                .get::<Node>(*child)
                // WP-6/SL2: 2023 tick radius = track/4 = 1, dot Ø2.
                .is_some_and(|node| node.width == Val::Px(2.0))
        })
        .collect();
    ticks.sort_by(|left, right| {
        let position = |entity: Entity| {
            app.world()
                .get::<Node>(entity)
                .and_then(|node| match node.left {
                    Val::Percent(value) => Some(value),
                    _ => None,
                })
                .unwrap_or(0.0)
        };
        position(*left)
            .partial_cmp(&position(*right))
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    ticks
}

#[test]
fn slider_ticks_use_on_primary_on_the_active_track_and_retint_on_change() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .steps(Some(4))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let ticks = slider_ticks(&app, slider);
    assert_eq!(ticks.len(), 5, "four steps produce five stop dots");
    let colors: Vec<_> = ticks
        .iter()
        .map(|tick| {
            app.world()
                .get::<BackgroundColor>(*tick)
                .expect("tick background")
                .0
        })
        .collect();
    // Active span is 0.0..=0.25, so the first two ticks use `onPrimary` and the
    // remainder `onSurfaceVariant`, both at 38 % like Flutter's `year2023`
    // defaults (`slider.dart:2206-2209`).
    assert_eq!(colors[0], scheme.on_primary.with_alpha(TICK_ALPHA));
    assert_eq!(colors[1], scheme.on_primary.with_alpha(TICK_ALPHA));
    assert_eq!(colors[2], scheme.on_surface_variant.with_alpha(TICK_ALPHA));
    assert_eq!(colors[3], scheme.on_surface_variant.with_alpha(TICK_ALPHA));

    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 0.75,
        is_final: true,
    });
    app.update();
    let colors: Vec<_> = ticks
        .iter()
        .map(|tick| {
            app.world()
                .get::<BackgroundColor>(*tick)
                .expect("tick background")
                .0
        })
        .collect();
    assert_eq!(colors[2], scheme.on_primary.with_alpha(TICK_ALPHA));
    assert_eq!(colors[3], scheme.on_primary.with_alpha(TICK_ALPHA));
    assert_eq!(colors[4], scheme.on_surface_variant.with_alpha(TICK_ALPHA));
}

#[test]
fn range_slider_upper_thumb_drags_and_clamps_against_the_lower_value() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 1.0)
            .value(0.2)
            .range_end(0.6)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let handles: Vec<Entity> = children_of(&app, slider)
        .into_iter()
        .filter(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .collect();
    assert_eq!(handles.len(), 2, "a range slider has two handles");
    let upper = *handles
        .iter()
        .find(|handle| {
            app.world()
                .get::<Node>(**handle)
                .is_some_and(|node| node.left == Val::Percent(57.5))
        })
        .expect("upper handle");

    // 24 px of the 144 dp inset track (192 - 2*24) equals 0.1667 of the span.
    app.world_mut().trigger(PointerDrag {
        entity: upper,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(24.0, 0.0),
        delta: Vec2::new(24.0, 0.0),
    });
    app.update();

    let state = slider_state(&app, slider);
    assert!(
        (state.range_end - 0.7667).abs() < 0.001,
        "the upper thumb follows the pointer, got {}",
        state.range_end
    );
    assert!(
        (state.value - 0.2).abs() < 0.001,
        "the lower value stays put"
    );
    assert_eq!(
        app.world()
            .get::<Node>(upper)
            .expect("upper handle node")
            .left,
        Val::Percent(70.0)
    );

    // Dragging the upper thumb below the lower value clamps to the lower one.
    app.world_mut().trigger(PointerDrag {
        entity: upper,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-1000.0, 0.0),
        delta: Vec2::new(-1000.0, 0.0),
    });
    app.update();
    let state = slider_state(&app, slider);
    // Clamps at the 8 dp minimum separation (8/144 of the 0..1 span
    // over the inset track), not on the lower value.
    assert!((state.range_end - state.value - 8.0 / 144.0).abs() < 0.001);
}

/// Regression (parity `range_slider_press_and_move`): pressing the end
/// thumb and dragging right must leave the start thumb at its Flutter
/// value 20.0. Picking delivers the gesture to every hovered entity, so
/// the native single-value slider also sees the drag on the root; its
/// payloads must be suppressed while the upper thumb owns the interaction
/// (Flutter `range_slider.dart` drags only the thumb `_lastThumbSelection`
/// picked). The native payloads below replay the exact values the native
/// widget produced in the parity run (press click clamped at 80, then
/// `80 + distance/220 * 100` per step), interleaved upper-first like the
/// picking dispatch.
#[test]
fn range_slider_upper_thumb_drag_never_moves_the_lower_value() {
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

    let upper = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0) && node.left == Val::Percent(72.5))
        })
        .expect("upper handle");

    // (painted at the inset-mapped 72.5 % of the nominal 192 dp track)
    // Press on the upper thumb: this must claim the interaction before any
    // native payload for the same gesture is applied.
    app.world_mut().trigger(PointerPress {
        entity: upper,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();

    // Four 5 dp drag steps (20 dp total, the parity scenario geometry),
    // each followed by the root-targeted native payload for that step.
    for (step, distance) in [5.0_f32, 10.0, 15.0, 20.0].into_iter().enumerate() {
        let step = step + 1;
        app.world_mut().trigger(PointerDrag {
            entity: upper,
            pointer: pointer(),
            button: PointerButton::Primary,
            distance: Vec2::new(distance, 0.0),
            delta: Vec2::new(5.0, 0.0),
        });
        app.update();
        app.world_mut().trigger(ValueChange::<f32> {
            source: slider,
            value: 80.0 + distance * 100.0 / 192.0,
            is_final: false,
        });
        app.update();
        assert_eq!(
            slider_state(&app, slider).value,
            20.0,
            "the lower value stays at the Flutter start value while the upper thumb drags (step {step})"
        );
    }

    let state = slider_state(&app, slider);
    assert_eq!(state.value, 20.0);
    // The upper thumb follows the pointer delta over the 144 dp inset
    // track (192 - 2*24).
    assert!(
        (state.range_end - (80.0 + 20.0 * 100.0 / 144.0)).abs() < 0.001,
        "the upper thumb follows the drag, got {}",
        state.range_end
    );

    // After release the suppression lifts: a native payload drives the
    // lower handle again.
    app.world_mut().trigger(PointerRelease {
        entity: upper,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 30.0,
        is_final: false,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 30.0);
}

#[test]
fn slider_value_indicator_bubble_animates_in_and_out() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .steps(Some(5))
            .value(10.0)
            .value_label()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let bubble = descendants(&app, slider)
        .into_iter()
        .find(|entity| app.world().get::<Md3SliderValueBubble>(*entity).is_some())
        .expect("value indicator bubble");
    assert_eq!(
        app.world()
            .get::<Node>(bubble)
            .expect("bubble node")
            .display,
        Display::None,
        "the indicator is hidden at rest"
    );
    let bubble_text = children_of(&app, bubble)[0];
    assert_eq!(
        app.world().get::<Text>(bubble_text).expect("bubble text").0,
        "10"
    );

    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 62.0,
        is_final: false,
    });
    app.update();
    // The indicator scales in over 100 ms on `Curves.fastOutSlowIn`
    // (`slider.dart:1208,2064`): at 50 ms the scale is
    // `fastOutSlowIn(0.5) = 0.7756` while the label font stays at 14 dp.
    tick(&mut app, Duration::from_millis(50));
    let mid_scale = app
        .world()
        .get::<UiTransform>(bubble)
        .expect("bubble transform")
        .scale
        .x;
    assert!(
        (mid_scale - 0.7756).abs() < 0.03,
        "the bubble is ~78% scaled at 50 ms, got {mid_scale}"
    );
    match app
        .world()
        .get::<TextFont>(bubble_text)
        .expect("bubble font")
        .font_size
    {
        FontSize::Px(size) => assert!(
            (size - 14.0).abs() < f32::EPSILON,
            "the bubble label font never resizes, got {size}"
        ),
        other => panic!("expected px font size, got {other:?}"),
    }
    tick(&mut app, Duration::from_millis(70));
    assert_eq!(
        app.world()
            .get::<Node>(bubble)
            .expect("bubble node")
            .display,
        Display::Flex,
        "dragging a discrete slider reveals the bubble"
    );
    assert_eq!(
        app.world().get::<Text>(bubble_text).expect("bubble text").0,
        "60",
        "the label follows the snapped value"
    );
    match app
        .world()
        .get::<TextFont>(bubble_text)
        .expect("bubble font")
        .font_size
    {
        FontSize::Px(size) => assert!((size - 14.0).abs() < f32::EPSILON),
        other => panic!("expected px font size, got {other:?}"),
    }

    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 60.0,
        is_final: true,
    });
    tick(&mut app, Duration::from_millis(120));
    assert_eq!(
        app.world()
            .get::<Node>(bubble)
            .expect("bubble node")
            .display,
        Display::None,
        "the indicator pops out when the drag ends"
    );
}

#[test]
fn slider_discrete_tap_animates_the_painted_thumb_position() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .steps(Some(10))
            .value(0.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    // A standard slider's handle is the 20 dp-wide child (the native
    // `SliderThumb` marker rides the invisible measure node).
    let thumb = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .expect("primary thumb");
    let thumb_left = |app: &App| match app.world().get::<Node>(thumb).expect("thumb node").left {
        Val::Percent(percent) => percent,
        other => panic!("expected percent left, got {other:?}"),
    };

    // A track tap reports the tapped stop immediately (the logical value and
    // the emitted event are final), but Flutter animates the painted
    // position over `75 ms / distance` on `Curves.easeInOut`
    // (`slider.dart:1278-1285`): 0.8 of the track takes ~94 ms.
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 80.0,
        is_final: false,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 80.0);
    // Painted percents map through the track inset at the nominal
    // 192 dp length: logical 0 paints at 24/192 = 12.5 %, logical 80 %
    // at 12.5 + 0.8 * 75 = 72.5 %.
    assert_percent(
        app.world().get::<Node>(thumb).expect("thumb node").left,
        12.5,
    );

    tick(&mut app, Duration::from_millis(47));
    let mid = thumb_left(&app);
    assert!(
        (mid - 42.5).abs() < 3.0,
        "easeInOut midpoint puts the thumb near the mapped 42.5 %, got {mid} %"
    );

    tick(&mut app, Duration::from_millis(47));
    assert_percent(
        app.world().get::<Node>(thumb).expect("thumb node").left,
        72.5,
    );
}

#[test]
fn slider_overlay_halo_reacts_over_one_hundred_milliseconds() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.5)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let overlay = descendants(&app, slider)
        .into_iter()
        .find(|entity| app.world().get::<Md3SliderOverlay>(*entity).is_some())
        .expect("slider overlay halo");
    let halo_alpha = |app: &App| {
        app.world()
            .get::<BackgroundColor>(overlay)
            .expect("overlay background")
            .0
            .alpha()
    };
    assert!(
        halo_alpha(&app).abs() < f32::EPSILON,
        "resting halo is clear"
    );

    // Pressing raises the 100 ms `fastOutSlowIn` reaction
    // (`slider.dart:688,1204`) towards the 0.10 pressed state-layer alpha:
    // at 50 ms the nominal sits at `0.10 * fastOutSlowIn(0.5) = 0.0776`,
    // painted at the sRGB-matched alpha (`srgb_matched_alpha` against
    // the scheme surface, since Bevy blends in linear space).
    use bevy_ui_material::foundations::state_layer::srgb_matched_alpha;
    let scheme = current_theme(&app).color_scheme();
    let fg = scheme.color(SemanticToken::Primary);
    app.world_mut()
        .get_mut::<Md3InteractionState>(slider)
        .expect("interaction state")
        .pressed = true;
    app.update();
    tick(&mut app, Duration::from_millis(50));
    let mid = halo_alpha(&app);
    let mid_expected = srgb_matched_alpha(fg, scheme.surface, 0.0776);
    assert!(
        (mid - mid_expected).abs() < 0.005,
        "the halo reacts mid-flight at the solved ~0.078 alpha ({mid_expected}), got {mid}"
    );
    tick(&mut app, Duration::from_millis(50));
    let settled = halo_alpha(&app);
    let settled_expected = srgb_matched_alpha(fg, scheme.surface, 0.10);
    assert!(
        (settled - settled_expected).abs() < 0.005,
        "the settled halo carries the sRGB-matched pressed alpha ({settled_expected}), got {settled}"
    );

    app.world_mut()
        .get_mut::<Md3InteractionState>(slider)
        .expect("interaction state")
        .pressed = false;
    tick(&mut app, Duration::from_millis(100));
    assert!(
        halo_alpha(&app).abs() < f32::EPSILON,
        "releasing fades the halo back out"
    );
}

#[test]
fn slider_enable_disable_crossfades_over_seventy_five_milliseconds() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.5)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let active_track = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            background_token(&app, *child) == Some(SemanticToken::Primary)
                && app
                    .world()
                    .get::<Node>(*child)
                    .is_some_and(|node| matches!(node.width, Val::Percent(_)))
        })
        .expect("active track");
    let track_color = |app: &App| {
        app.world()
            .get::<BackgroundColor>(active_track)
            .expect("active track background")
            .0
    };
    assert_eq!(track_color(&app), scheme.primary);

    // Disabling cross-fades colours over 75 ms on `Curves.easeInOut`
    // (`slider.dart:628,1210`); halfway through, the active track is a
    // midpoint mix between `primary` and disabled `onSurface` at the
    // solved 38 %.
    app.world_mut()
        .get_mut::<Md3SliderState>(slider)
        .expect("slider state")
        .disabled = true;
    app.update();
    assert_eq!(
        track_color(&app),
        scheme.primary,
        "the cross-fade starts from the enabled colour"
    );
    tick(&mut app, Duration::from_millis(37));
    let mid = track_color(&app).to_srgba();
    let solved_alpha = srgb_matched_color_to(
        scheme.on_surface,
        srgb_blended_color(scheme.on_surface, scheme.surface, 0.12),
        srgb_blended_color(scheme.on_surface, scheme.surface, 0.38),
        0.38,
    )
    .to_srgba()
    .alpha;
    assert!(
        (mid.alpha - (1.0 + solved_alpha) / 2.0).abs() < 0.08,
        "mid-fade alpha sits between 1.0 and the solved 38 % ({solved_alpha}), got {}",
        mid.alpha
    );
    let primary = scheme.primary.to_srgba();
    let disabled = scheme.on_surface.to_srgba();
    assert!(
        (mid.red - (primary.red + disabled.red) / 2.0).abs() < 0.08,
        "mid-fade red is the midpoint mix, got {}",
        mid.red
    );
    tick(&mut app, Duration::from_millis(38));
    let settled = track_color(&app).to_srgba();
    assert!(
        (settled.alpha - solved_alpha).abs() < 0.01
            && (settled.red - disabled.red).abs() < 0.02
            && (settled.green - disabled.green).abs() < 0.02
            && (settled.blue - disabled.blue).abs() < 0.02,
        "the settled fade is exactly the disabled colour"
    );
}

/// Real-layout drag (Wave 5): with `test_app_with_ui` the slider's
/// `ComputedNode`/`UiGlobalTransform` come from Bevy's real `UiPlugin`
/// Taffy pass instead of faked geometry, and a `PointerPress` at the
/// computed 75%-position moves the native slider value there.
#[test]
fn slider_pointer_press_at_computed_position_with_real_layout() {
    use bevy::picking::events::PointerPress;
    use bevy::ui::{ComputedNode, UiGlobalTransform};

    let mut app = super::common::test_app_with_ui();
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(480.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let world = app.world();
    let computed = world
        .get::<ComputedNode>(slider)
        .expect("slider laid out by UiPlugin");
    let size = computed.size() * computed.inverse_scale_factor();
    let centre = world
        .get::<UiGlobalTransform>(slider)
        .expect("slider global transform")
        .to_scale_angle_translation()
        .2
        * computed.inverse_scale_factor();
    let left = centre.x - size.x / 2.0;
    assert!(size.x > 100.0, "real laid-out width, got {size:?}");

    // A standard slider's handle is the 20 dp-wide child (the native
    // `SliderThumb` marker rides the invisible measure node; see the
    // slider spawn).
    let _thumb = children_of(&app, slider)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Node>(*entity)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .expect("slider thumb");

    // Flutter maps a standard-slider press through the track rect
    // inset by the overlay radius at both ends (`getPreferredRect`):
    // a press at 75% of the 480 dp box lands at
    // `(360 - 24) / (480 - 48) = 0.7778`. The native widget measures
    // the same inset track via the measure thumb (`Md3SliderMeasureThumb`).
    let target = Vec2::new(left + size.x * 0.75, centre.y);
    let expected = (size.x * 0.75 - 24.0) / (size.x - 48.0);
    app.world_mut().trigger(PointerPress {
        entity: slider,
        pointer: super::common::pointer_at(target),
        button: PointerButton::Primary,
        hit: bevy::picking::backend::HitData::new(slider, 0.0, None, None),
        count: 1,
    });
    app.update();

    let state = slider_state(&app, slider);
    assert!(
        (state.value - expected).abs() < 0.01,
        "press at 75% of the laid-out track sets value {expected}, got {} (size {size:?}, left {left}, target {target})",
        state.value
    );
}

/// Flutter parity (`slider_press_and_move`): a continuous slider starting
/// at 40, pressed at the track centre, then dragged 40 dp right over a
/// 240 dp box, lands on 70.8333 — Flutter adds `primaryDelta /
/// trackRect.width` to the press value 50 (`slider.dart`
/// `_handleDragUpdate`), and the track rect is the box inset by the
/// 24 dp overlay radius at both ends (192 dp wide,
/// `BaseSliderTrackShape.getPreferredRect`). The native widget used to
/// divide by the full width (240), landing on 66.6667.
#[test]
fn slider_drag_matches_flutter_inset_track_mapping() {
    use bevy::picking::hover::PointerCaptureMap;
    use bevy::ui::{ComputedNode, UiGlobalTransform};

    let mut app = super::common::test_app_with_ui();
    if !app.world().contains_resource::<PointerCaptureMap>() {
        app.world_mut().init_resource::<PointerCaptureMap>();
    }
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(480.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(40.0)
            // WP-6/SL2: default root is now Percent(100) of the parent;
            // pin the classic 240 dp length for the drag mapping math.
            .length(240.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let world = app.world();
    let computed = world
        .get::<ComputedNode>(slider)
        .expect("slider laid out by UiPlugin");
    let size = computed.size() * computed.inverse_scale_factor();
    let centre = world
        .get::<UiGlobalTransform>(slider)
        .expect("slider global transform")
        .to_scale_angle_translation()
        .2
        * computed.inverse_scale_factor();
    assert!(
        (size.x - 240.0).abs() < 0.01,
        "the slider track is the default 240 dp wide, got {size:?}"
    );

    // Press at the track centre: Flutter's tap mapping jumps 40 -> 50.
    let hit = bevy::picking::backend::HitData::new(slider, 0.0, None, None);
    app.world_mut().trigger(PointerPress {
        entity: slider,
        pointer: super::common::pointer_at(centre),
        button: PointerButton::Primary,
        hit: hit.clone(),
        count: 1,
    });
    app.update();
    assert!(
        (slider_state(&app, slider).value - 50.0).abs() < 0.01,
        "centre press sets 50, got {}",
        slider_state(&app, slider).value
    );

    // Drag 40 dp right: Flutter `50 + 40/192 * 100 = 70.8333`.
    app.world_mut().trigger(PointerDragStart {
        entity: slider,
        pointer: super::common::pointer_at(centre),
        button: PointerButton::Primary,
        hit,
    });
    app.update();
    app.world_mut().trigger(PointerDrag {
        entity: slider,
        pointer: super::common::pointer_at(centre + Vec2::new(40.0, 0.0)),
        button: PointerButton::Primary,
        distance: Vec2::new(40.0, 0.0),
        delta: Vec2::new(40.0, 0.0),
    });
    app.update();

    let value = slider_state(&app, slider).value;
    assert!(
        (value - 70.8333).abs() < 0.01,
        "40 dp drag from the centre press lands on Flutter's 70.8333, got {value}"
    );
}

/// Regression (Bug 3): on a narrow track the upper-thumb drag must
/// enforce the full 8 dp separation against the measured width, not
/// the nominal default-length fraction (which is smaller at 80 dp).
#[test]
fn range_drag_enforces_eight_dp_separation_on_a_narrow_track() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 1.0)
            .value(0.2)
            .range_end(0.6)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    // Narrow the track to 80 dp so the nominal-length fraction and the
    // measured separation disagree by 3x.
    app.world_mut()
        .get_mut::<Node>(slider)
        .expect("slider root node")
        .width = Val::Px(80.0);

    let handles: Vec<Entity> = children_of(&app, slider)
        .into_iter()
        .filter(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .collect();
    assert_eq!(handles.len(), 2, "a range slider has two handles");
    // At the nominal 192 dp length the upper handle (logical 0.6)
    // paints inset-mapped at 12.5 + 0.6 * 75 = 57.5 %.
    let upper = *handles
        .iter()
        .find(|handle| {
            app.world()
                .get::<Node>(**handle)
                .is_some_and(|node| node.left == Val::Percent(57.5))
        })
        .expect("upper handle");

    // Drag the upper thumb far past the lower one; assert on the state
    // the drag observer wrote (before any frame sync could repair it).
    // Separation reads against the track rect: the 80 dp root insets to
    // a 32 dp track, so 8 dp of separation is 0.25 of the span.
    app.world_mut().trigger(PointerDrag {
        entity: upper,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-1000.0, 0.0),
        delta: Vec2::new(-1000.0, 0.0),
    });
    let state = slider_state(&app, slider);
    let separation_dp = (state.range_end - state.value) * 32.0;
    assert!(
        separation_dp >= 8.0 - 0.001,
        "the drag keeps at least 8 dp of separation on a 32 dp track, got {separation_dp} dp"
    );

    // The frame sync re-asserts the same rule after the drag settles.
    app.update();
    let state = slider_state(&app, slider);
    let separation_dp = (state.range_end - state.value) * 32.0;
    assert!(
        separation_dp >= 8.0 - 0.001,
        "the sync keeps at least 8 dp of separation, got {separation_dp} dp"
    );
}

/// WP-19-1/A-02 (re-audit-3): the upper-thumb drag converts pointer
/// deltas against the *rendered* track length, not the nominal
/// default length. The default spawn sizes the root `Percent(100)` of its
/// parent, so `Node::width` carries no length — Flutter drags
/// against the laid-out track rect (`range_slider.dart:1310-1314`
/// maps through `_trackRect.width`; the minimum separation divides
/// by it at `range_slider.dart:1007-1008`). On a 480 dp parent a
/// 48 dp drag is 10 % of the span (80 → 90); the old nominal-length
/// fallback read it as 20 % (80 → 100).
#[test]
fn range_upper_thumb_drag_uses_rendered_track_length_for_percent_root() {
    use bevy::picking::events::PointerPress;
    use bevy::picking::hover::PointerCaptureMap;
    use bevy::ui::ComputedNode;

    let mut app = super::common::test_app_with_ui();
    if !app.world().contains_resource::<PointerCaptureMap>() {
        app.world_mut().init_resource::<PointerCaptureMap>();
    }
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(480.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        // No `.length(..)`: the root spawns at `Percent(100)` width.
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Precondition pins the bug shape: requested width is a percent,
    // rendered width is the parent's 480 dp.
    assert_eq!(
        app.world().get::<Node>(slider).expect("slider node").width,
        Val::Percent(100.0),
        "default spawn is percent-sized"
    );
    let computed = app
        .world()
        .get::<ComputedNode>(slider)
        .expect("slider laid out by UiPlugin");
    let rendered = computed.size().x * computed.inverse_scale_factor();
    assert!(
        (rendered - 480.0).abs() < 0.01,
        "the percent root renders at the parent width, got {rendered}"
    );
    // One more frame so the geometry sync repaints at the rendered
    // length (the first frame may still read the nominal fallback).
    app.update();

    let upper = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world().get::<Node>(*child).is_some_and(|node| {
                node.width == Val::Px(20.0)
                    && matches!(node.left, Val::Percent(p) if (p - 77.0).abs() < 0.01)
            })
        })
        .expect("upper handle");

    // Press claims the upper thumb, then drag 48 dp right:
    // 48 / 432 inset track = 11.111 % of the 0..100 span.
    app.world_mut().trigger(PointerPress {
        entity: upper,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
    app.world_mut().trigger(PointerDrag {
        entity: upper,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(48.0, 0.0),
        delta: Vec2::new(48.0, 0.0),
    });
    app.update();

    let state = slider_state(&app, slider);
    assert!(
        (state.range_end - 91.1111).abs() < 0.001,
        "48 dp over the rendered 432 dp inset track moves the upper thumb by 11.111, got {}",
        state.range_end
    );
    assert_eq!(state.value, 20.0, "the lower handle stays put");

    // Dragging far past the track end clamps at `max`, like Flutter's
    // discretize clamp (`range_slider.dart:1316-1324`).
    app.world_mut().trigger(PointerDrag {
        entity: upper,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(1000.0, 0.0),
        delta: Vec2::new(1000.0, 0.0),
    });
    app.update();
    assert_eq!(
        slider_state(&app, slider).range_end,
        100.0,
        "dragging past the rendered track end clamps at max"
    );

    // Dragging far back left clamps at the lower handle plus the
    // 8 dp minimum separation measured against the rendered inset
    // track (`range_slider.dart:1424`): 20 + 100 * 8/432 = 21.8519.
    app.world_mut().trigger(PointerDrag {
        entity: upper,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-1000.0, 0.0),
        delta: Vec2::new(-1000.0, 0.0),
    });
    app.update();
    let state = slider_state(&app, slider);
    assert!(
        (state.range_end - (20.0 + 800.0 / 432.0)).abs() < 0.001,
        "the separation clamp uses the rendered inset track length, got {}",
        state.range_end
    );
    assert_eq!(state.value, 20.0, "the lower handle stays put");
}

/// T07 (md-inputs WP-2): under RTL the horizontal upper-thumb drag delta
/// is logical — physical right decreases `range_end`, physical left
/// increases it — while the painted thumb already mirrors
/// (`display_fraction`). Flutter negates `primaryDelta` under RTL
/// (`slider.dart:1651-1654`); the un-negated delta ran opposite to the
/// painted thumb. Vertical deltas stay direction-independent.
#[test]
fn range_upper_thumb_drag_mirrors_delta_under_rtl() {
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
    let vertical = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 100.0)
            .value(20.0)
            .range_end(80.0)
            .orientation(Md3SliderOrientation::Vertical)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let upper = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            let node = app.world().get::<Node>(*child).expect("handle node");
            node.width == Val::Px(20.0) && node.left == Val::Percent(72.5)
        })
        .expect("horizontal upper handle");
    let vertical_upper = children_of(&app, vertical)
        .into_iter()
        .find(|child| {
            let node = app.world().get::<Node>(*child).expect("handle node");
            node.height == Val::Px(20.0) && node.bottom == Val::Percent(72.5)
        })
        .expect("vertical upper handle");
    let drag = |app: &mut App, entity: Entity, delta: Vec2| {
        app.world_mut().trigger(PointerDrag {
            entity,
            pointer: pointer(),
            button: PointerButton::Primary,
            distance: delta,
            delta,
        });
        app.update();
    };

    // RTL: 24 dp physical right over the 144 dp inset track
    // (192 - 2*24) is a logical -16.667 on the 0..100 span.
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    drag(&mut app, upper, Vec2::new(24.0, 0.0));
    let state = slider_state(&app, slider);
    assert!(
        (state.range_end - 63.3333).abs() < 0.001,
        "RTL rightward drag decreases range_end, got {}",
        state.range_end
    );
    assert_eq!(state.value, 20.0, "lower handle unchanged");

    // RTL: 12 dp physical left is a logical +8.333.
    drag(&mut app, upper, Vec2::new(-12.0, 0.0));
    let state = slider_state(&app, slider);
    assert!(
        (state.range_end - 71.6667).abs() < 0.001,
        "RTL leftward drag increases range_end, got {}",
        state.range_end
    );

    // Vertical is not mirrored: dragging up still increases the end.
    drag(&mut app, vertical_upper, Vec2::new(0.0, -24.0));
    let state = slider_state(&app, vertical);
    assert!(
        (state.range_end - 96.6667).abs() < 0.001,
        "vertical drag ignores RTL, got {}",
        state.range_end
    );

    // Back in LTR the same physical drag increases the end again.
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Ltr;
    drag(&mut app, upper, Vec2::new(24.0, 0.0));
    let state = slider_state(&app, slider);
    assert!(
        (state.range_end - 88.3333).abs() < 0.001,
        "LTR rightward drag increases range_end, got {}",
        state.range_end
    );
}

#[test]
fn slider_drag_with_ui_scale() {
    let mut app = test_app();
    app.world_mut().insert_resource(bevy::ui::UiScale(2.0));
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .bounds(0.0, 1.0)
            .value(0.2)
            .range_end(0.6)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let handles: Vec<Entity> = children_of(&app, slider)
        .into_iter()
        .filter(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .collect();
    let upper = *handles
        .iter()
        .find(|handle| {
            app.world()
                .get::<Node>(**handle)
                .is_some_and(|node| node.left == Val::Percent(57.5))
        })
        .expect("upper handle");

    // 48 window px is 24 dp of the 144 dp inset track (0.1667 of the
    // 0..1 span), taking the upper thumb from 0.6 to 0.7667.
    app.world_mut().trigger(PointerDrag {
        entity: upper,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(48.0, 0.0),
        delta: Vec2::new(48.0, 0.0),
    });
    app.update();

    let state = slider_state(&app, slider);
    assert!(
        (state.range_end - 0.7667).abs() < 0.001,
        "the upper thumb follows the dp drag, got {}",
        state.range_end
    );
    assert!(
        (state.value - 0.2).abs() < 0.001,
        "the lower value stays put"
    );
}

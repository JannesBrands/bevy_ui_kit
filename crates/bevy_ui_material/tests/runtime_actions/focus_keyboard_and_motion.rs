use super::common::shared::observe_keyboard_activated;
use super::common::{
    assert_close, current_theme, gesture, interaction, painted_of, press_key, ripple, root,
    test_app, tick,
};

use super::{filled_button, hover, move_pointer, observe_activate, press_pointer, release_pointer};

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use std::time::Duration;

use bevy::prelude::{Color, Val, Vec2};

use bevy::ui::{Outline, Pressed};

use bevy_ui_material::components::actions::{
    CommonButton, IconButton, Md3CommonButton, Md3IconButton, Md3IconButtonVariant,
    Md3SegmentedButton, Md3SegmentedButtonState, SegmentedButton,
};

use bevy_ui_material::core::a11y::{
    Md3FocusRing, Md3FocusRingPolicy, Md3FocusTraversal, Md3TouchOutcome, Md3TouchThresholds,
    classify_touch_gesture,
};
use bevy_ui_material::core::assets::Md3IconId;

use bevy_ui_material::core::interaction::{Md3LongPress, Md3TouchGestureState};
use bevy_ui_material::core::states::Md3Selected;

use bevy_ui_material::effects::{
    FOCUS_STATE_ALPHA, HOVER_STATE_ALPHA, HOVER_STATE_FADE_SECS, Md3RipplePhase,
    Md3StackedHighlights, Md3StateLayerFade, PRESSED_STATE_ALPHA, RIPPLE_HELD_PROGRESS,
    RIPPLE_RADIUS_SECS,
};

use bevy_ui_material::foundations::state_layer::FOCUS_OPACITY;

use bevy_ui_material::foundations::theme::Md3Theme;

use bevy_ui_material::Md3RippleState;

/// Observes `Md3LongPress` and counts the emitted events.
fn observe_long_press(app: &mut App, entity: Entity) -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&count);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |_: On<Md3LongPress>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    count
}

#[test]
fn holding_drives_the_long_press_state_and_raises_an_event() {
    let mut app = test_app();
    let parent = root(&mut app);
    let button = filled_button(&mut app, parent, "Hold");
    app.update();

    let activations = observe_activate(&mut app, button);
    let long_presses = observe_long_press(&mut app, button);

    press_pointer(&mut app, button);

    // Every action surface owns a gesture state and the pointer observers seed
    // it with the real contact origin (`track_md3_pointer_press`).
    let started = gesture(&app, button);
    assert!(started.active, "pressing starts the gesture");
    assert!(!started.long_press, "the threshold is not reached yet");
    assert!(!started.dragging, "a stationary press is not a drag");
    assert_close(
        started.press_duration_secs,
        0.0,
        1.0e-5,
        "gesture start duration",
    );

    // The threshold comes from `Md3TouchThresholds` and defaults to 500 ms
    // (`Md3TouchGestureState::LONG_PRESS_SECS`, Flutter `kLongPressTimeout`).
    let thresholds = *app.world().resource::<Md3TouchThresholds>();
    assert_close(
        thresholds.long_press_secs,
        Md3TouchGestureState::LONG_PRESS_SECS,
        1.0e-5,
        "default long-press threshold",
    );

    // Halfway through the threshold the hold exists but has not fired.
    tick(&mut app, Duration::from_millis(250));
    let halfway = gesture(&app, button);
    assert!(halfway.active);
    assert!(!halfway.long_press);
    assert_close(
        halfway.press_duration_secs,
        0.25,
        1.0e-5,
        "gesture half duration",
    );
    assert_eq!(
        long_presses.load(Ordering::SeqCst),
        0,
        "no long press before the threshold"
    );

    // Crossing the threshold flips the gesture state and raises exactly one
    // `Md3LongPress`, the native `onLongPress` counterpart.
    tick(&mut app, Duration::from_millis(250));
    let held = gesture(&app, button);
    assert!(held.active, "the hold is still in progress");
    assert!(held.long_press, "500 ms of contact is a long press");
    assert!(
        held.press_duration_secs >= thresholds.long_press_secs,
        "the recorded duration crossed the threshold"
    );
    assert_eq!(
        long_presses.load(Ordering::SeqCst),
        1,
        "the long press fires once"
    );
    assert_eq!(
        classify_touch_gesture(&held, Default::default(), &thresholds),
        Md3TouchOutcome::LongPress,
        "classification follows src/core/a11y.rs"
    );

    // Holding longer keeps the gesture state and does not repeat the event.
    tick(&mut app, Duration::from_millis(250));
    assert_eq!(
        long_presses.load(Ordering::SeqCst),
        1,
        "a continued hold does not re-emit"
    );
    assert!(
        app.world().entity(button).get::<Pressed>().is_some(),
        "a held pointer keeps the button pressed"
    );
    assert_close(
        ripple(&app, button).state_alpha,
        (1.0 - HOVER_STATE_ALPHA).mul_add(-(1.0 - PRESSED_STATE_ALPHA), 1.0),
        1.0e-5,
        "hover under pressed (0.172) stays raised while held",
    );
    // The unconfirmed ripple persists while held (`ink_ripple.dart`): at
    // 750 ms it is still inside the 1 s radius crawl
    // (`ease(0.75) ≈ 0.96`, shader progress ≈0.486 of the 0.5 park),
    // still visible, instead of draining to 1.0 during the hold.
    let held_ripple = ripple(&app, button);
    assert_eq!(held_ripple.phase, Md3RipplePhase::Expanding);
    assert!(
        (0.47..0.50).contains(&held_ripple.ripple_progress),
        "the held ripple persists during a long press: {}",
        held_ripple.ripple_progress
    );
    assert!(held_ripple.is_visible());
    assert_eq!(
        activations.load(Ordering::SeqCst),
        0,
        "a long hold must not activate: ButtonPlugin only fires on PointerClick"
    );

    // Releasing without a `PointerClick` ends the hold without activating.
    release_pointer(&mut app, button);
    assert!(app.world().entity(button).get::<Pressed>().is_none());
    let ended = gesture(&app, button);
    assert!(!ended.active, "release resets the gesture");
    assert!(!ended.long_press);
    assert_eq!(long_presses.load(Ordering::SeqCst), 1);
    assert_eq!(activations.load(Ordering::SeqCst), 0);

    // Moving beyond the 8 dp tap slop turns the hold into a drag; Flutter's
    // long-press recognizer loses the gesture arena after `kTouchSlop`, so the
    // runtime must not raise `Md3LongPress` for a dragged contact.
    press_pointer(&mut app, button);
    move_pointer(&mut app, button, Vec2::new(48.0, 8.0));
    let dragging = gesture(&app, button);
    assert!(dragging.dragging, "40 dp exceeds the tap slop");
    assert!(!dragging.is_tap());
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(250));
    }
    let dragged = gesture(&app, button);
    assert!(dragged.dragging);
    assert!(!dragged.long_press, "a drag never becomes a long press");
    assert_eq!(
        long_presses.load(Ordering::SeqCst),
        1,
        "the dragged hold emits nothing"
    );
    release_pointer(&mut app, button);
    assert_eq!(activations.load(Ordering::SeqCst), 0);
}

#[test]
fn focus_ring_and_state_layer_follow_input_focus() {
    let mut app = test_app();
    let parent = root(&mut app);
    let button = filled_button(&mut app, parent, "Focus");
    app.update();

    let activations = observe_activate(&mut app, button);

    // `InputFocus` is the runtime source for `focused`
    // (`sync_focus_interaction_state_system`, `src/core/a11y.rs:609-628`).
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(button, FocusCause::Navigated);
    // Two frames: the ring becomes visible in the first and the deferred
    // `Outline` insert lands before the second. The focus layer then fades in
    // over the Flutter hover/focus duration of 50 ms.
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_secs_f32(HOVER_STATE_FADE_SECS));

    let state = interaction(&app, button);
    assert!(state.focused);
    assert_close(
        state.state_layer_alpha(),
        FOCUS_OPACITY,
        1.0e-5,
        "focus state-layer alpha",
    );
    assert_close(
        ripple(&app, button).state_alpha,
        FOCUS_STATE_ALPHA,
        1.0e-5,
        "focus overlay",
    );
    assert_eq!(
        activations.load(Ordering::SeqCst),
        0,
        "focus alone must not activate"
    );

    // M3 focus indicator: 3 dp ring offset 2 dp from the outline
    // (`FOCUS_RING_WIDTH_DP`/`FOCUS_RING_OFFSET_DP`, `src/core/a11y.rs:49-52`,
    // painted by `sync_focus_ring_visual_system`, `src/core/a11y.rs:669-698`).
    let ring = *app
        .world()
        .entity(button)
        .get::<Md3FocusRing>()
        .expect("focus ring");
    assert!(ring.is_visible());
    assert_close(ring.width_dp, 3.0, 1.0e-5, "focus ring width");
    assert_close(ring.offset_dp, 2.0, 1.0e-5, "focus ring offset");
    let outline = *app
        .world()
        .get::<Outline>(painted_of(&app, button))
        .expect("ring outline");
    assert_eq!(outline.width, Val::Px(3.0));
    assert_eq!(outline.offset, Val::Px(2.0));
    assert_ne!(outline.color, Color::NONE);
    // The ring follows the painted pill; the larger touch target around it
    // has square corners.
    assert!(app.world().get::<Outline>(button).is_none());

    // Losing focus fades the overlay out over 50 ms and removes the ring.
    app.world_mut().resource_mut::<InputFocus>().clear();
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_secs_f32(HOVER_STATE_FADE_SECS));
    assert!(!interaction(&app, button).focused);
    assert!(
        !app.world()
            .entity(button)
            .get::<Md3FocusRing>()
            .expect("focus ring")
            .is_visible()
    );
    let hidden = *app
        .world()
        .get::<Outline>(painted_of(&app, button))
        .expect("collapsed outline");
    assert_eq!(hidden.width, Val::Px(0.0));
    assert_close(
        ripple(&app, button).state_alpha,
        0.0,
        1.0e-5,
        "unfocused overlay",
    );

    // Disabled controls are not tab stops and carry no focus ring; Flutter's
    // disabled `Focus` node has `canRequestFocus: false`. A forced
    // `InputFocus` entry therefore never reaches the focus-state mirror, which
    // only runs for entities that own an `Md3FocusRing`.
    let disabled = {
        let theme = current_theme(&app);
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Disabled")
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(
        app.world().get::<TabIndex>(disabled).is_none(),
        "disabled actions are not tab stops"
    );
    assert!(
        app.world().get::<Md3FocusRing>(disabled).is_none(),
        "disabled actions carry no focus ring"
    );
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(disabled, FocusCause::Navigated);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert!(
        !interaction(&app, disabled).focused,
        "disabled actions never mirror focus"
    );
    assert_close(
        interaction(&app, disabled).state_layer_alpha(),
        0.0,
        1.0e-5,
        "disabled focus layer is suppressed",
    );
}

#[test]
fn pointer_focus_hides_the_ring_until_keyboard_traversal() {
    // Flutter's `FocusHighlightMode.traditional` draws the indicator only for
    // keyboard navigation. Clicking a button focuses it but must not paint the
    // Material ring; the next `Tab` restores it.
    let mut app = test_app();
    let parent = root(&mut app);
    let button = filled_button(&mut app, parent, "Focus");
    app.update();

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(button, FocusCause::Navigated);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert!(
        app.world()
            .entity(button)
            .get::<Md3FocusRing>()
            .expect("focus ring")
            .is_visible(),
        "keyboard focus paints the ring"
    );

    // The production pointer path focuses the button through
    // `PointerFocusPlugin`; its `PointerPress` must suppress the ring even
    // while the button keeps `InputFocus`.
    press_pointer(&mut app, button);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(button),
        "the pointer press keeps focus on the button"
    );
    assert!(
        !app.world()
            .entity(button)
            .get::<Md3FocusRing>()
            .expect("focus ring")
            .is_visible(),
        "pointer focus never paints the ring"
    );
    let hidden = *app
        .world()
        .get::<Outline>(painted_of(&app, button))
        .expect("outline");
    assert_eq!(hidden.width, Val::Px(0.0));

    release_pointer(&mut app, button);
    assert!(
        !app.world()
            .entity(button)
            .get::<Md3FocusRing>()
            .expect("focus ring")
            .is_visible(),
        "releasing the pointer keeps the ring hidden"
    );

    app.world_mut().resource_mut::<Md3FocusTraversal>().order = vec![button];
    press_key(&mut app, KeyCode::Tab);
    assert!(
        app.world()
            .entity(button)
            .get::<Md3FocusRing>()
            .expect("focus ring")
            .is_visible(),
        "keyboard traversal restores the focus indicator"
    );
}

#[test]
fn reduced_motion_scales_ripple_fades_and_elevation_to_their_end_state() {
    let mut app = test_app();
    let parent = root(&mut app);
    let button = filled_button(&mut app, parent, "Reduziert");
    app.update();

    // Reduced Motion scales every choreographed duration to 5%
    // (`MotionTokens::effective_secs`, Flutter `Normal`): the same
    // state machines play, twenty times faster, instead of snapping.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;

    // Hover: the 50 ms fade runs at 2.5 ms — done after a 5 ms tick,
    // not in the hover frame itself.
    hover(&mut app, button, true);
    tick(&mut app, Duration::from_millis(5));
    assert_close(
        ripple(&app, button).state_alpha,
        HOVER_STATE_ALPHA,
        1.0e-5,
        "reduced hover fade completes at 5% duration",
    );
    assert_close(
        ripple(&app, button).ripple_progress,
        1.0,
        1.0e-5,
        "hover does not start the radial ripple",
    );

    // Press: the radial ripple expands at 20x time and parks held after
    // a 50 ms tick (1 s effective > the distance-scaled expansion). The
    // stacked pressed highlight (200 ms → 10 ms effective) settles over
    // the hover layer within the same tick: composed 0.172.
    press_pointer(&mut app, button);
    assert!(
        ripple(&app, button).ripple_progress < RIPPLE_HELD_PROGRESS,
        "reduced press does not snap the ripple in the press frame"
    );
    tick(&mut app, Duration::from_millis(50));
    assert_close(
        ripple(&app, button).state_alpha,
        (1.0 - HOVER_STATE_ALPHA).mul_add(-(1.0 - PRESSED_STATE_ALPHA), 1.0),
        1.0e-5,
        "the stacked pressed overlay is applied under reduced motion",
    );
    assert_close(
        ripple(&app, button).ripple_progress,
        RIPPLE_HELD_PROGRESS,
        1.0e-5,
        "reduced ripple reaches the held park at 5% duration",
    );

    // Release: the deactivating pressed fade (200 ms → 10 ms) lands on
    // hover after a 10 ms tick; the confirmed radial fade-out
    // (225 ms → 11.25 ms effective) completes within the next ticks.
    release_pointer(&mut app, button);
    tick(&mut app, Duration::from_millis(10));
    assert_close(
        ripple(&app, button).state_alpha,
        HOVER_STATE_ALPHA,
        1.0e-5,
        "release under reduced motion lands on hover at 5% duration",
    );
    tick(&mut app, Duration::from_millis(20));
    assert_close(
        ripple(&app, button).ripple_progress,
        1.0,
        1.0e-5,
        "no residual loop",
    );

    // A half-way fade is snapped when Reduced Motion flips on mid-flight.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = false;
    hover(&mut app, button, false);
    tick(
        &mut app,
        Duration::from_secs_f32(HOVER_STATE_FADE_SECS / 2.0),
    );
    let mid_flight = ripple(&app, button).state_alpha;
    assert!(
        mid_flight > 0.0 && mid_flight < HOVER_STATE_ALPHA,
        "the hover fade is mid-flight: {mid_flight}"
    );
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    tick(&mut app, Duration::ZERO);
    assert_close(
        ripple(&app, button).state_alpha,
        0.0,
        1.0e-5,
        "reduced motion snaps an in-flight fade",
    );

    // A half-way radial ripple keeps flying at 20x time instead of
    // snapping: a zero tick leaves it mid-flight, a 20 ms tick
    // (400 ms effective) settles it at the held park.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3RippleState>(button)
            .expect("ripple state");
        state.press(Vec2::splat(0.5));
        state.advance(RIPPLE_RADIUS_SECS * 0.5);
        assert_eq!(state.phase, Md3RipplePhase::Expanding);
        assert!(
            state.ripple_progress > 0.0 && state.ripple_progress < RIPPLE_HELD_PROGRESS,
            "mid-flight ripple: {}",
            state.ripple_progress
        );
    }
    tick(&mut app, Duration::ZERO);
    assert!(
        ripple(&app, button).ripple_progress < RIPPLE_HELD_PROGRESS,
        "reduced motion does not snap an in-flight ripple"
    );
    tick(&mut app, Duration::from_millis(50));
    assert_close(
        ripple(&app, button).ripple_progress,
        RIPPLE_HELD_PROGRESS,
        1.0e-5,
        "in-flight ripple settles at the held park at 5% duration",
    );
}

#[test]
fn keyboard_tab_enter_and_space_activate_action_buttons_and_segments() {
    // `Tab` walks the sequential traversal,
    // `Enter`/`Space` activate the focused control through the same `Activate`
    // observer as a pointer click, and the keyboard path paints a centred
    // ripple. Sources: `handle_md3_keyboard_traversal_system`
    // (`src/core/a11y.rs`), Flutter's `FocusTraversalGroup` + `ActivateIntent`.
    let mut app = test_app();
    app.init_resource::<ButtonInput<KeyCode>>();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Keyboard")
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    let icon = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star)
            .variant(Md3IconButtonVariant::Filled)
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("A")
            .segment("B")
            .segment("C")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let items = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .expect("segmented button")
        .items
        .clone();
    assert_eq!(items.len(), 3);
    for item in [button, icon, items[0], items[1], items[2]] {
        assert!(
            app.world().get::<TabIndex>(item).is_some(),
            "every keyboard target carries a TabIndex"
        );
        assert!(app.world().get::<Md3FocusRing>(item).is_some());
    }

    app.world_mut().resource_mut::<Md3FocusTraversal>().order =
        vec![button, icon, items[0], items[1], items[2]];
    let button_keyboard = observe_keyboard_activated(&mut app, button);
    let icon_keyboard = observe_keyboard_activated(&mut app, icon);
    let segment_keyboard = observe_keyboard_activated(&mut app, items[1]);

    // `Tab` starts at the first entry and advances one control per press.
    press_key(&mut app, KeyCode::Tab);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(button));
    press_key(&mut app, KeyCode::Tab);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(icon));
    assert_eq!(button_keyboard.load(Ordering::SeqCst), 0);

    // `Enter` toggles the focused icon button and starts a centred ripple.
    press_key(&mut app, KeyCode::Enter);
    assert_eq!(icon_keyboard.load(Ordering::SeqCst), 1);
    assert!(
        app.world()
            .entity(icon)
            .get::<IconButton>()
            .expect("icon button")
            .is_selected(),
        "Enter flips the toggle"
    );
    assert!(app.world().get::<Md3Selected>(icon).is_some());
    assert_eq!(
        ripple(&app, icon).ripple_origin,
        Vec2::splat(0.5),
        "keyboard activation ripples from the centre"
    );
    assert!(
        ripple(&app, icon).ripple_progress < 1.0,
        "the centred ripple has started"
    );

    // `Space` performs the same activation for common buttons and segments.
    press_key(&mut app, KeyCode::Tab);
    press_key(&mut app, KeyCode::Tab);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(items[1]));
    press_key(&mut app, KeyCode::Space);
    assert_eq!(segment_keyboard.load(Ordering::SeqCst), 1);
    assert_eq!(
        app.world()
            .entity(segmented)
            .get::<SegmentedButton>()
            .expect("segmented button")
            .selected,
        vec![1]
    );
    assert!(app.world().get::<Md3Selected>(items[1]).is_some());

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(button, FocusCause::Navigated);
    app.update();
    press_key(&mut app, KeyCode::Space);
    assert_eq!(button_keyboard.load(Ordering::SeqCst), 1);
    assert!(
        app.world()
            .entity(button)
            .get::<CommonButton>()
            .expect("common button")
            .is_selected(),
        "Space flips the toggle"
    );
}

/// Hovered+focused stacks hover under focus on a spawned surface, while
/// the single-layer paths (fade without the stack, and the instant
/// no-fade path) still resolve the hover layer alone.
///
/// Flutter keeps one `InkHighlight` per state type and resolves each
/// colour from its single state (`ink_well.dart:1352-1372`), so hover
/// (`0.08`) and focus (`0.10`) compose source-over to
/// `1 - (1 - 0.08) * (1 - 0.10) = 0.172` (re-audit A02). Without
/// `Md3StackedHighlights` the surface delegates to the single-source
/// `StateLayerTokens::resolve`, where Flutter's `ButtonStyle` overlay
/// order pressed → hovered → focused (`elevated_button.dart:548-560`)
/// makes the hover layer win.
#[test]
fn hovered_and_focused_stacks_on_spawned_surface_and_resolves_hover_on_single_layer() {
    let mut app = test_app();
    let parent = root(&mut app);
    let faded = filled_button(&mut app, parent, "Faded");
    let instant = filled_button(&mut app, parent, "Instant");
    app.update();

    // The instant path is the historical data-model behaviour: the same
    // surface without its fade (or stacked) component.
    app.world_mut()
        .entity_mut(instant)
        .remove::<(Md3StateLayerFade, Md3StackedHighlights)>();

    // Spawned surface: focused + hovered, then let the 50 ms fades settle.
    // Both highlights paint, composed source-over.
    hover(&mut app, faded, true);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(faded, FocusCause::Navigated);
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_secs_f32(HOVER_STATE_FADE_SECS));
    let faded_state = interaction(&app, faded);
    assert!(faded_state.hovered && faded_state.focused);
    assert_close(
        ripple(&app, faded).state_alpha,
        (1.0 - HOVER_STATE_ALPHA).mul_add(-(1.0 - FOCUS_STATE_ALPHA), 1.0),
        1.0e-5,
        "spawned surface stacks hover 0.08 under focus 0.10 (0.172)",
    );

    // Instant single-layer path: focus moves to the fade-less surface;
    // one frame paints the resolved hover alpha directly.
    hover(&mut app, instant, true);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(instant, FocusCause::Navigated);
    tick(&mut app, Duration::ZERO);
    let instant_state = interaction(&app, instant);
    assert!(instant_state.hovered && instant_state.focused);
    assert_close(
        ripple(&app, instant).state_alpha,
        HOVER_STATE_ALPHA,
        1.0e-5,
        "instant path resolves the hover alpha, not the focus alpha",
    );
}

/// Focus acquired through a pointer press paints no focused highlight
/// (Flutter's touch highlight mode, the same policy that suppresses
/// the focus ring): the mirrored `focused` flag stays true, but the
/// state-layer alpha stays at zero until keyboard navigation clears
/// the pointer-focus policy.
#[test]
fn pointer_acquired_focus_paints_no_focused_highlight() {
    let mut app = test_app();
    let parent = root(&mut app);
    let button = filled_button(&mut app, parent, "Tap target");
    app.update();

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(button, FocusCause::Navigated);
    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = true;
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_secs_f32(HOVER_STATE_FADE_SECS));
    assert!(
        interaction(&app, button).focused,
        "the button still holds focus after a tap"
    );
    assert_close(
        ripple(&app, button).state_alpha,
        0.0,
        1.0e-5,
        "pointer-acquired focus paints no focused highlight",
    );

    // Keyboard navigation clears the policy: the highlight appears.
    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = false;
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::from_secs_f32(HOVER_STATE_FADE_SECS));
    assert_close(
        ripple(&app, button).state_alpha,
        FOCUS_STATE_ALPHA,
        1.0e-5,
        "keyboard focus paints the focused highlight again",
    );
}

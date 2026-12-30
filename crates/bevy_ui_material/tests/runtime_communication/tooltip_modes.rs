use super::common::{
    assert_close, pump, spawn_widget, test_app_with_raised_clamp, test_app_with_ui, tooltip_state,
};

use super::{EPS, click_pointer, observe_activate, observe_dismissed};

use bevy::app::App;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;

use bevy::ecs::observer::On;
use bevy::picking::Pickable;

use bevy::picking::hover::PickingInteraction;

use bevy::ui_widgets::Button as UiWidgetButton;

use bevy_ui_material::components::communication::{
    DismissReason, Md3Tooltip, Md3TooltipFeedbackRequested, Md3TooltipState, Md3TooltipTriggerMode,
    Md3TooltipTriggered, Md3TooltipVisibility, fast_out_slow_in,
};

use bevy_ui_material::Md3Theme;
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3FocusRing};

#[test]
fn tooltip_fade_uses_fast_out_slow_in_curve() {
    // Flutter's default tooltip animation style is `Curves.fastOutSlowIn`
    // over 150 ms in / 75 ms out (`widgets/raw_tooltip.dart:27-31`): the raw
    // controller moves linearly and the painted opacity is the curve of the
    // raw value in both directions.
    assert_close(
        fast_out_slow_in(0.5),
        0.7756,
        0.005,
        "fastOutSlowIn(0.5) reference value",
    );
    let mut tooltip = Md3Tooltip::plain("Info")
        .with_hover_delay(0.0)
        .with_exit_duration(0.0)
        .build();
    assert!(
        tooltip.advance_hover(0.01),
        "zero hover delay shows at once"
    );
    // Half of the 150 ms enter: raw 0.5, painted fastOutSlowIn(0.5) ~ 0.776,
    // not the old linear 0.5.
    tooltip.advance_fade(TOOLTIP_ENTER_HALF_SECS, false);
    assert_close(tooltip.raw_fade_progress(), 0.5, EPS, "raw enter midpoint");
    assert_close(
        tooltip.painted_opacity(),
        0.7756,
        0.005,
        "painted opacity at 75 ms of the enter",
    );
    assert_close(
        tooltip.fade(),
        0.7756,
        0.005,
        "fade field is the eased value",
    );
    tooltip.advance_fade(TOOLTIP_ENTER_HALF_SECS, false);
    assert_close(
        tooltip.painted_opacity(),
        1.0,
        EPS,
        "enter completes at 150 ms",
    );

    // Exit over 75 ms: at its midpoint the raw value is again 0.5, so the
    // painted opacity is again fastOutSlowIn(0.5) (same curve applied to the
    // reversing controller), then reaches 0.
    tooltip.end_hover();
    tooltip.advance_fade(0.0375, false);
    assert_close(tooltip.raw_fade_progress(), 0.5, EPS, "raw exit midpoint");
    assert_close(
        tooltip.painted_opacity(),
        0.7756,
        0.005,
        "painted opacity at the exit midpoint",
    );
    tooltip.advance_fade(0.0375, false);
    assert_close(tooltip.raw_fade_progress(), 0.0, EPS, "raw exit complete");
    assert_close(
        tooltip.painted_opacity(),
        0.0,
        EPS,
        "exit completes at 75 ms",
    );
    assert!(!tooltip.is_painted());
}

/// Half of the `150 ms` tooltip enter duration used by the fade test above.
const TOOLTIP_ENTER_HALF_SECS: f32 = 0.075;

// ---------------------------------------------------------------------------
// Badge (purely informational, no interaction)
// ---------------------------------------------------------------------------

#[test]
fn rich_tooltip_action_is_clickable_and_closes_the_tooltip() {
    let mut app = test_app_with_raised_clamp();
    let tooltip = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::rich("Sync", "Last backed up 2 minutes ago.")
            .add_action("Sync now")
            .with_hover_delay(0.3)
            .spawn(commands, parent, theme)
    });

    // Flutter only ignores pointer input for plain tooltips
    // (`ignorePointer ?? message != null`); a rich tooltip keeps hit testing
    // so its action links are usable.
    let pickable = app
        .world()
        .entity(tooltip)
        .get::<Pickable>()
        .copied()
        .expect("rich tooltip is pickable");
    assert!(pickable.is_hoverable);
    assert!(pickable.should_block_lower);

    let button = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &ChildOf, &UiWidgetButton)>();
        query
            .iter(world)
            .find_map(|(entity, child_of, _)| (child_of.0 == tooltip).then_some(entity))
            .expect("rich tooltip action button")
    };
    assert!(
        app.world().entity(button).get::<Md3FocusRing>().is_some(),
        "rich tooltip actions are keyboard focusable"
    );

    let activations = observe_activate(&mut app, button);
    let dismissed = observe_dismissed(&mut app, tooltip);

    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.35);
    assert!(
        tooltip_state(&app, tooltip).is_visible(),
        "tooltip is shown"
    );

    click_pointer(&mut app, button);
    assert_eq!(
        activations.load(Ordering::SeqCst),
        1,
        "the action uses the stock button activation path"
    );
    assert!(
        !tooltip_state(&app, tooltip).is_visible(),
        "activating an action hides the tooltip"
    );
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Action]
    );
}

// ---------------------------------------------------------------------------
// Progress: four-colour cycle and colour overrides
// ---------------------------------------------------------------------------

#[test]
fn tooltip_trigger_mode_and_triggered_event() {
    let mut app = test_app_with_raised_clamp();
    let manual = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Info")
            .with_hover_delay(0.0)
            .with_trigger_mode(Md3TooltipTriggerMode::Manual)
            .spawn(commands, parent, theme)
    });
    let triggered = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&triggered);
    app.world_mut()
        .entity_mut(manual)
        .observe(move |_: On<Md3TooltipTriggered>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });

    // Manual mode disables only the touch press path: a press never shows
    // it (`widgets/raw_tooltip.dart:700-702` instantiates no recognizer),
    // but hover still shows it — `triggerMode` "does not affect mouse
    // devices" (`raw_tooltip.dart:352-358`, re-audit F03).
    app.world_mut()
        .entity_mut(manual)
        .insert(PickingInteraction::Pressed);
    pump(&mut app, 0.5);
    assert!(
        !tooltip_state(&app, manual).is_visible(),
        "manual trigger mode ignores presses"
    );
    assert_eq!(triggered.load(Ordering::SeqCst), 0);

    app.world_mut()
        .entity_mut(manual)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.0);
    assert!(
        tooltip_state(&app, manual).is_visible(),
        "manual trigger mode still shows on hover"
    );
    assert_eq!(
        triggered.load(Ordering::SeqCst),
        1,
        "the hover show triggers onTriggered"
    );
    app.world_mut()
        .entity_mut(manual)
        .insert(PickingInteraction::None);
    pump(&mut app, 0.0);
    assert!(
        !tooltip_state(&app, manual).is_visible(),
        "hover leave hides"
    );

    // An explicit show triggers `onTriggered` exactly once.
    app.world_mut()
        .entity_mut(manual)
        .get_mut::<Md3TooltipState>()
        .expect("tooltip state")
        .show();
    pump(&mut app, 0.0);
    assert_eq!(
        triggered.load(Ordering::SeqCst),
        2,
        "onTriggered fires again"
    );
    pump(&mut app, 0.1);
    assert_eq!(
        triggered.load(Ordering::SeqCst),
        2,
        "onTriggered does not repeat while visible"
    );

    // Tap mode shows on a press without waiting for the long-press timeout.
    let tap = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Tap")
            .with_trigger_mode(Md3TooltipTriggerMode::Tap)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .entity_mut(tap)
        .insert(PickingInteraction::Pressed);
    pump(&mut app, 0.0);
    assert!(
        tooltip_state(&app, tap).is_visible(),
        "tap trigger shows on press"
    );
}

#[test]
fn tooltip_semantics_can_be_excluded() {
    let mut app = test_app_with_raised_clamp();
    let announced = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Save").spawn(commands, parent, theme)
    });
    assert!(
        app.world().entity(announced).get::<Md3A11yMeta>().is_some(),
        "tooltips are announced by default"
    );

    let excluded = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Save")
            .exclude_from_semantics(true)
            .spawn(commands, parent, theme)
    });
    assert!(
        app.world().entity(excluded).get::<Md3A11yMeta>().is_none(),
        "excludeFromSemantics removes the tooltip node"
    );
}

/// A tooltip surface is a foundation `OverlayPortal` anchored centred
/// below its trigger by default (`prefer_below`, bottom edge + vertical
/// offset gap) with flip-to-fit enabled; flipping `prefer_below` at runtime
/// re-anchors the portal placement above the trigger.
///
/// Source: Flutter `positionDependentBox` (`painting/geometry.dart:42-72`)
/// centres the tooltip on the target, prefers below, and flips when the
/// preferred side does not fit, keeping a `10 dp` margin.
#[test]
fn tooltip_prefer_below_and_vertical_offset_position_surface() {
    use bevy_ui_foundation::input::{
        AnchorAlign, AnchorSide, OverlayAnchorPlacement, OverlayFlipToFit, OverlayPortal,
    };

    let mut app = test_app_with_raised_clamp();
    let below = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Below")
            .with_vertical_offset(24.0)
            .spawn(commands, parent, theme)
    });
    let above = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Above")
            .prefer_below(false)
            .with_vertical_offset(10.0)
            .spawn(commands, parent, theme)
    });

    let portal = app
        .world()
        .entity(below)
        .get::<OverlayPortal>()
        .expect("tooltip surface is a portal");
    assert!(portal.anchor.is_some(), "portal anchors to the trigger");
    assert_eq!(
        portal.anchor_placement,
        Some(
            OverlayAnchorPlacement::new()
                .side(AnchorSide::Below)
                .align(AnchorAlign::Center)
                .offset(bevy::math::Vec2::new(0.0, 24.0))
        ),
        "below, centred, with the vertical offset as the gap"
    );
    assert!(!portal.dismiss_on_scrim);
    assert!(!portal.dismiss_on_escape);
    let flip = app
        .world()
        .entity(below)
        .get::<OverlayFlipToFit>()
        .copied()
        .expect("tooltip flips to fit by default");
    assert_eq!(flip.margin, 10.0, "Flutter's positionDependentBox margin");

    let portal = app
        .world()
        .entity(above)
        .get::<OverlayPortal>()
        .expect("tooltip surface is a portal");
    assert_eq!(
        portal.anchor_placement,
        Some(
            OverlayAnchorPlacement::new()
                .side(AnchorSide::Above)
                .align(AnchorAlign::Center)
                .offset(bevy::math::Vec2::new(0.0, -10.0))
        ),
        "above anchors at the top edge with the offset as the gap"
    );

    // Runtime flip: prefer_below/vertical_offset writes update the portal
    // placement on the next frame.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TooltipState>(below)
            .expect("tooltip state");
        state.prefer_below = false;
        state.vertical_offset_dp = 32.0;
    }
    pump(&mut app, 0.0);
    let portal = app
        .world()
        .entity(below)
        .get::<OverlayPortal>()
        .expect("tooltip surface is a portal");
    assert_eq!(
        portal.anchor_placement,
        Some(
            OverlayAnchorPlacement::new()
                .side(AnchorSide::Above)
                .align(AnchorAlign::Center)
                .offset(bevy::math::Vec2::new(0.0, -32.0))
        ),
        "the runtime flip re-anchors the portal above"
    );

    // And back below with a different gap.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TooltipState>(below)
            .expect("tooltip state");
        state.prefer_below = true;
        state.vertical_offset_dp = 4.0;
    }
    pump(&mut app, 0.0);
    let portal = app
        .world()
        .entity(below)
        .get::<OverlayPortal>()
        .expect("tooltip surface is a portal");
    assert_eq!(
        portal.anchor_placement,
        Some(
            OverlayAnchorPlacement::new()
                .side(AnchorSide::Below)
                .align(AnchorAlign::Center)
                .offset(bevy::math::Vec2::new(0.0, 4.0))
        )
    );

    // Turning flip off at runtime removes the marker.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TooltipState>(below)
            .expect("tooltip state");
        state.flip_to_fit = false;
    }
    pump(&mut app, 0.0);
    assert!(
        app.world()
            .entity(below)
            .get::<OverlayFlipToFit>()
            .is_none(),
        "runtime flip_to_fit=false removes the marker"
    );
}

/// Flutter's `positionDependentBox` measures `verticalOffset` from the
/// trigger centre (`painting/geometry.dart:42-72`; the target is
/// `childSize.center` in `raw_tooltip.dart`), not from the trigger's
/// edge. On a 48 dp trigger the default 24 dp offset therefore puts the
/// surface flush with the bottom edge below (portal offset 0), and a
/// 10 dp offset above converts to a +14 top-edge placement. The sync
/// converts with the anchor's laid-out height.
#[test]
fn tooltip_vertical_offset_is_measured_from_trigger_centre() {
    use bevy::math::Vec2;
    use bevy::ui::ComputedNode;
    use bevy_ui_foundation::input::{AnchorSide, OverlayPortal};
    use bevy_ui_material::components::communication::tooltip_portal_main_axis_offset;

    // Pure conversion (edge-based portal offset from a centre-based gap).
    assert_close(
        tooltip_portal_main_axis_offset(true, 24.0, 48.0),
        0.0,
        EPS,
        "below: centre + 24dp is flush with a 48dp trigger's bottom edge",
    );
    assert_close(
        tooltip_portal_main_axis_offset(false, 10.0, 48.0),
        14.0,
        EPS,
        "above: centre - 10dp converted to the top-edge placement",
    );
    assert_close(
        tooltip_portal_main_axis_offset(true, 24.0, 0.0),
        24.0,
        EPS,
        "no laid-out anchor height keeps the plain edge gap",
    );

    let mut app = test_app_with_raised_clamp();
    let below = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Below").spawn(commands, parent, theme)
    });
    let above = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Above")
            .prefer_below(false)
            .with_vertical_offset(10.0)
            .spawn(commands, parent, theme)
    });
    for entity in [below, above] {
        let trigger = app
            .world()
            .entity(entity)
            .get::<ChildOf>()
            .expect("surface parent")
            .parent();
        app.world_mut().entity_mut(trigger).insert(ComputedNode {
            size: Vec2::new(80.0, 48.0),
            ..ComputedNode::default()
        });
    }
    pump(&mut app, 0.0);
    let below_placement = app
        .world()
        .entity(below)
        .get::<OverlayPortal>()
        .expect("below portal")
        .anchor_placement
        .expect("below placement");
    assert_eq!(below_placement.side, AnchorSide::Below);
    assert_close(
        below_placement.offset.y,
        0.0,
        EPS,
        "below: the default 24dp offset from the centre is flush with the 48dp trigger's bottom edge",
    );
    let above_placement = app
        .world()
        .entity(above)
        .get::<OverlayPortal>()
        .expect("above portal")
        .anchor_placement
        .expect("above placement");
    assert_eq!(above_placement.side, AnchorSide::Above);
    assert_close(
        above_placement.offset.y,
        14.0,
        EPS,
        "above: 24dp half-height minus the 10dp offset from the centre",
    );
}

/// The touch path must not wait out `exitDuration` after `showDuration`:
/// Flutter's `_handlePressUp` schedules the reverse after `touchDelay`
/// directly (`raw_tooltip.dart:762-767`); the dismiss delay applies only
/// to mouse exit (`_handleMouseExit`). Measured in the widget parity
/// test, the extra 100ms left the kit bubble painted at release+1600ms
/// where Flutter was done.
#[test]
fn touch_hold_exit_fades_immediately_without_exit_delay() {
    let mut tooltip = Md3Tooltip::plain("Info").with_long_press_delay(0.0).build();
    assert!(tooltip.advance_long_press(0.01), "long press shows");
    tooltip.advance_fade(1.0, false);
    assert_close(tooltip.raw_fade_progress(), 1.0, EPS, "fully entered");
    tooltip.end_long_press();
    assert!(tooltip.touch_hold, "release holds for the touch delay");
    assert!(
        !tooltip.advance_touch_hold(1.5),
        "hidden once the 1.5s touch delay elapses"
    );
    assert_eq!(
        tooltip.exit_pending_secs, 0.0,
        "no exit delay is queued on the touch path"
    );
    tooltip.advance_fade(0.0375, false);
    assert_close(
        tooltip.raw_fade_progress(),
        0.5,
        EPS,
        "the 75ms reverse is already half done 37.5ms after the touch delay",
    );
    tooltip.advance_fade(0.0375, false);
    assert!(
        !tooltip.is_painted(),
        "exit completes 75ms after the touch delay"
    );

    // A zero show duration reverses on release, also with no exit delay.
    let mut instant = Md3Tooltip::plain("Info")
        .with_long_press_delay(0.0)
        .with_show_duration(0.0)
        .build();
    assert!(instant.advance_long_press(0.01), "long press shows");
    instant.advance_fade(1.0, false);
    instant.end_long_press();
    assert!(!instant.is_visible(), "zero touch delay hides on release");
    assert_eq!(instant.exit_pending_secs, 0.0);
    instant.advance_fade(0.0375, false);
    assert_close(
        instant.raw_fade_progress(),
        0.5,
        EPS,
        "the reverse starts on the release frame",
    );
}

/// Flutter requests feedback only when a tap/long press *creates* the
/// tooltip and `enableFeedback` is true (`Feedback.forTap` /
/// `Feedback.forLongPress`, `widgets/raw_tooltip.dart:736-760`); hover
/// shows stay silent. The Bevy hook is the
/// [`Md3TooltipFeedbackRequested`] event (no-op by default).
#[test]
fn tooltip_feedback_requested_only_for_press_shows_when_enabled() {
    let mut app = test_app_with_raised_clamp();

    // Tap mode with feedback on: the press shows and requests feedback
    // exactly once.
    let tap = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Tap")
            .with_trigger_mode(Md3TooltipTriggerMode::Tap)
            .spawn(commands, parent, theme)
    });
    let feedback = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&feedback);
    app.world_mut()
        .entity_mut(tap)
        .observe(move |_: On<Md3TooltipFeedbackRequested>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    app.world_mut()
        .entity_mut(tap)
        .insert(PickingInteraction::Pressed);
    pump(&mut app, 0.0);
    assert!(
        tooltip_state(&app, tap).is_visible(),
        "tap shows the tooltip"
    );
    assert_eq!(
        feedback.load(Ordering::SeqCst),
        1,
        "press-triggered show requests feedback"
    );
    pump(&mut app, 0.1);
    assert_eq!(
        feedback.load(Ordering::SeqCst),
        1,
        "feedback fires only on the creating transition"
    );

    // Feedback off: the press still shows, but nothing is requested.
    // (Fresh app per sub-case: pressed tap tooltips re-show every frame
    // and would fight the one-tooltip-at-a-time rule.)
    let mut app = test_app_with_raised_clamp();
    let silent = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Quiet")
            .with_trigger_mode(Md3TooltipTriggerMode::Tap)
            .enable_feedback(false)
            .spawn(commands, parent, theme)
    });
    let silent_feedback = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&silent_feedback);
    app.world_mut()
        .entity_mut(silent)
        .observe(move |_: On<Md3TooltipFeedbackRequested>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    app.world_mut()
        .entity_mut(silent)
        .insert(PickingInteraction::Pressed);
    pump(&mut app, 0.0);
    assert!(
        tooltip_state(&app, silent).is_visible(),
        "enableFeedback=false still shows on tap"
    );
    assert_eq!(
        silent_feedback.load(Ordering::SeqCst),
        0,
        "enableFeedback=false emits no feedback request"
    );

    // Hover shows never request feedback, even with feedback enabled.
    let mut app = test_app_with_raised_clamp();
    let hovered = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Hover")
            .with_hover_delay(0.0)
            .spawn(commands, parent, theme)
    });
    let hover_feedback = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&hover_feedback);
    app.world_mut()
        .entity_mut(hovered)
        .observe(move |_: On<Md3TooltipFeedbackRequested>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    app.world_mut()
        .entity_mut(hovered)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.0);
    assert!(
        tooltip_state(&app, hovered).is_visible(),
        "hover shows the tooltip"
    );
    assert_eq!(
        hover_feedback.load(Ordering::SeqCst),
        0,
        "hover shows emit no feedback request"
    );
}

/// Flutter's `TooltipVisibility(false)` visually disables descendant
/// tooltips on hover/tap/long-press while semantics continue
/// (`material/tooltip_visibility.dart:21-48`); the Bevy resource gates the
/// drive system the same way.
#[test]
fn tooltip_visibility_resource_suppresses_shows() {
    let mut app = test_app_with_raised_clamp();
    assert!(
        app.world().resource::<Md3TooltipVisibility>().0,
        "tooltips are visible by default"
    );
    let tooltip = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Info")
            .with_hover_delay(0.0)
            .spawn(commands, parent, theme)
    });

    app.world_mut().insert_resource(Md3TooltipVisibility(false));
    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.2);
    assert!(
        !tooltip_state(&app, tooltip).is_visible(),
        "visibility=false suppresses the hover show"
    );

    // Re-enabling lets the still-hovered tooltip show.
    app.world_mut().insert_resource(Md3TooltipVisibility(true));
    pump(&mut app, 0.0);
    assert!(
        tooltip_state(&app, tooltip).is_visible(),
        "visibility=true restores the hover show"
    );

    // Disabling while visible soft-hides the tooltip.
    app.world_mut().insert_resource(Md3TooltipVisibility(false));
    pump(&mut app, 0.0);
    assert!(
        !tooltip_state(&app, tooltip).is_visible(),
        "visibility=false dismisses a visible tooltip"
    );
}

/// Flutter's `enableTapToDismiss` (default `true`) also applies to a tooltip
/// shown in `Tap` mode: tapping the trigger again dismisses the visible
/// tooltip instead of re-showing it in the same frame, and a fresh tap after
/// release shows it again.
#[test]
fn tap_mode_second_tap_dismisses_and_next_tap_shows_again() {
    let mut app = test_app_with_raised_clamp();
    let tap = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Tap")
            .with_hover_delay(10.0)
            .with_trigger_mode(Md3TooltipTriggerMode::Tap)
            .spawn(commands, parent, theme)
    });

    app.world_mut()
        .entity_mut(tap)
        .insert(PickingInteraction::Pressed);
    pump(&mut app, 0.0);
    assert!(
        tooltip_state(&app, tap).is_visible(),
        "first tap shows the tooltip"
    );

    app.world_mut()
        .entity_mut(tap)
        .insert(PickingInteraction::None);
    pump(&mut app, 0.0);
    assert!(
        tooltip_state(&app, tap).is_visible(),
        "release starts the touch hold"
    );

    app.world_mut()
        .entity_mut(tap)
        .insert(PickingInteraction::Pressed);
    pump(&mut app, 0.0);
    assert!(
        !tooltip_state(&app, tap).is_visible(),
        "second tap dismisses the visible tooltip"
    );
    pump(&mut app, 0.2);
    assert!(
        !tooltip_state(&app, tap).is_visible(),
        "the same held tap does not re-show the tooltip"
    );

    app.world_mut()
        .entity_mut(tap)
        .insert(PickingInteraction::None);
    pump(&mut app, 0.0);
    app.world_mut()
        .entity_mut(tap)
        .insert(PickingInteraction::Pressed);
    pump(&mut app, 0.0);
    assert!(
        tooltip_state(&app, tap).is_visible(),
        "a fresh tap after release shows the tooltip again"
    );
}

/// Flutter's `enableTapToDismiss` (default `true`,
/// `material/tooltip.dart:131`) gates the press-dismiss of a
/// hover-visible tooltip (`widgets/raw_tooltip.dart:726-734`): with it
/// off, the press leaves the visible tooltip alone.
#[test]
fn tooltip_tap_to_dismiss_can_be_disabled() {
    let mut app = test_app_with_raised_clamp();
    let tooltip = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Info")
            .with_hover_delay(0.0)
            .enable_tap_to_dismiss(false)
            .spawn(commands, parent, theme)
    });
    assert!(!tooltip_state(&app, tooltip).enable_tap_to_dismiss);

    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.1);
    assert!(tooltip_state(&app, tooltip).is_visible(), "hover shows");

    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::Pressed);
    pump(&mut app, 0.0);
    assert!(
        tooltip_state(&app, tooltip).is_visible(),
        "enableTapToDismiss=false keeps the hover-visible tooltip on press"
    );
}

/// Issue #367: an action tooltip (icon button / popup menu trigger) paints
/// Flutter's plain-tooltip default text colour -- white in light
/// brightness, black in dark (`material/tooltip.dart` ›
/// `TooltipState.build`) -- not the `InverseOnSurface` token the action
/// path used to bind, which measured (245,239,247) against Flutter's
/// (255,255,255) in the popup-menu hover parity shot. The colour carries
/// no theme-token binding; the tooltip sync repaints it on a brightness
/// flip, like the plain `Md3Tooltip` spawn path.
#[test]
fn action_tooltip_text_is_white_in_light_and_black_in_dark() {
    use bevy::prelude::{Text, TextColor};

    use bevy_ui_material::components::actions::buttons::Md3IconButton;
    use bevy_ui_material::core::assets::Md3IconId;
    use bevy_ui_material::foundations::theme::ThemeTextColor;

    let mut app = test_app_with_ui();
    let _button = spawn_widget(&mut app, |commands, parent, theme| {
        Md3IconButton::new(Md3IconId::MoreVert)
            .tooltip("Show menu")
            .spawn(commands, parent, theme)
    });

    let text_entity = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Text)>();
        query
            .iter(world)
            .find(|(_, text)| text.0 == "Show menu")
            .map(|(entity, _)| entity)
            .expect("action tooltip text entity")
    };
    assert!(
        app.world()
            .entity(text_entity)
            .get::<ThemeTextColor>()
            .is_none(),
        "action tooltip text carries no scheme-role binding"
    );
    let rgb = |app: &App| {
        let color = app
            .world()
            .entity(text_entity)
            .get::<TextColor>()
            .expect("tooltip text colour")
            .0
            .to_srgba();
        (color.red, color.green, color.blue)
    };
    let (light_r, light_g, light_b) = rgb(&app);
    assert_close(
        light_r,
        1.0,
        1e-4,
        "light action tooltip text is Colors.white (red)",
    );
    assert_close(
        light_g,
        1.0,
        1e-4,
        "light action tooltip text is Colors.white (green)",
    );
    assert_close(
        light_b,
        1.0,
        1e-4,
        "light action tooltip text is Colors.white (blue)",
    );

    app.world_mut().resource_mut::<Md3Theme>().system_is_dark = true;
    pump(&mut app, 0.02);
    let (dark_r, dark_g, dark_b) = rgb(&app);
    assert_close(
        dark_r,
        0.0,
        1e-4,
        "dark action tooltip text repaints to Colors.black (red)",
    );
    assert_close(
        dark_g,
        0.0,
        1e-4,
        "dark action tooltip text repaints to Colors.black (green)",
    );
    assert_close(
        dark_b,
        0.0,
        1e-4,
        "dark action tooltip text repaints to Colors.black (blue)",
    );
}

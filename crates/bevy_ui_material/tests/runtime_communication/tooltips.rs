use super::common::{
    assert_close, current_theme, pump, spawn_widget, test_app_with_raised_clamp, test_app_with_ui,
    tooltip_state,
};

use super::EPS;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{BackgroundColor, Node, Visibility};

use bevy_ui_foundation::UiOpacity;

use bevy_ui_material::components::communication::{Md3Tooltip, dismiss_all_tooltips};

use bevy_ui_material::Md3Theme;

#[test]
fn plain_tooltip_hover_delay_and_state_transitions() {
    let mut tooltip = Md3Tooltip::plain("Save").with_hover_delay(0.3).build();

    // Source: `Md3TooltipState::begin_hover` / `advance_hover` /
    // `end_hover` (`src/components/communication/feedback.rs:558-581`).
    assert!(!tooltip.is_visible());
    assert_eq!(tooltip.hover_elapsed_secs, 0.0);
    assert_eq!(tooltip.supporting_text(), "Save");
    assert_eq!(tooltip.title(), None);
    assert!(!tooltip.is_rich());

    tooltip.begin_hover();
    assert_eq!(tooltip.hover_elapsed_secs, 0.0);

    assert!(!tooltip.advance_hover(0.2), "before the 0.3 s delay");
    assert!(!tooltip.is_visible());
    assert_close(tooltip.hover_elapsed_secs, 0.2, EPS, "hover elapsed");

    assert!(tooltip.advance_hover(0.15), "after the 0.3 s delay");
    assert!(tooltip.is_visible());
    assert_close(tooltip.hover_elapsed_secs, 0.35, EPS, "hover elapsed");

    // Hover has no auto-hide: Flutter's mouse path schedules only the show
    // (`_handleMouseEnter`, `raw_tooltip.dart:778-800`); the tooltip stays
    // visible while hovered, far past `showDuration` (which is the *touch*
    // delay). It hides when the pointer leaves (`end_hover` below).
    assert!(
        tooltip.advance_hover(10.0),
        "hover stays visible past showDuration"
    );
    assert!(tooltip.is_visible());

    // Leaving the target resets the timer and clears the dismissal.
    tooltip.end_hover();
    assert!(!tooltip.is_visible());
    assert_eq!(tooltip.hover_elapsed_secs, 0.0);

    // `begin_hover` resets the timer without hiding an already visible
    // tooltip (`feedback.rs:558-561`).
    tooltip.show();
    tooltip.begin_hover();
    assert!(tooltip.is_visible(), "re-hover keeps a visible tooltip");
    assert_eq!(tooltip.hover_elapsed_secs, 0.0);

    // `hide` clears the visibility and both timers (`feedback.rs:613-618`).
    tooltip.begin_long_press();
    let _ = tooltip.advance_long_press(0.1);
    tooltip.hide();
    assert!(!tooltip.is_visible());
    assert_eq!(tooltip.hover_elapsed_secs, 0.0);
    assert_eq!(tooltip.long_press_elapsed_secs, 0.0);
}

#[test]
fn tooltip_default_delays_and_invalid_deltas() {
    // The default hover delay is zero, matching both references the gallery
    // builds against: Flutter's `_defaultWaitDuration = Duration.zero`
    // (`material/tooltip.dart:394,550`) and `package:material_ui` 1.12.0
    // (`lib/src/tooltip.dart:431,627`). The 500 ms dwell only appears where
    // a demo passes `waitDuration` explicitly, as the Flutter gallery's
    // communication section does.
    let mut plain = Md3Tooltip::plain("Info").build();
    assert_close(
        plain.hover_delay_secs,
        0.0,
        EPS,
        "default hover delay is zero",
    );
    // Flutter's `Tooltip` places the overlay 24 dp below the target and prefers
    // the space below it (`_defaultVerticalOffset`, `preferBelow = true`).
    assert!(plain.prefer_below, "tooltips prefer below by default");
    assert_close(
        plain.vertical_offset_dp,
        24.0,
        EPS,
        "default vertical offset",
    );
    assert!(
        plain.advance_hover(0.0),
        "zero delay shows on the first frame"
    );
    assert!(plain.is_visible());

    // Touch long press uses Flutter's `kLongPressTimeout` of 500 ms
    // (`gestures/constants.dart:29`) and the crate's
    // `DEFAULT_TOOLTIP_LONG_PRESS_DELAY_SECS` (`feedback.rs:47`).
    let mut long_press = Md3Tooltip::plain("Info").build();
    assert_eq!(long_press.long_press_delay_secs, 0.5);
    assert!(!long_press.advance_long_press(0.25));
    assert!(!long_press.is_visible());
    assert!(long_press.advance_long_press(0.25));
    assert!(long_press.is_visible());

    // Non-finite and non-positive deltas are ignored (`feedback.rs:573-581`).
    let mut guarded = Md3Tooltip::plain("Info").with_hover_delay(0.3).build();
    assert!(!guarded.advance_hover(f32::NAN));
    assert!(!guarded.advance_hover(f32::INFINITY));
    assert!(!guarded.advance_hover(-1.0));
    assert!(!guarded.advance_hover(0.0));
    assert_eq!(guarded.hover_elapsed_secs, 0.0);
    assert!(!guarded.is_visible());

    // Negative builder delays are clamped to zero (`sanitize_delay`,
    // `feedback.rs:927-934`).
    let clamped = Md3Tooltip::plain("Info").with_hover_delay(-3.0).build();
    assert_eq!(clamped.hover_delay_secs, 0.0);
    let clamped_long = Md3Tooltip::plain("Info")
        .with_long_press_delay(f32::NAN)
        .build();
    assert_eq!(clamped_long.long_press_delay_secs, 0.0);
}

#[test]
fn tooltip_visibility_is_driven_by_picking_interaction() {
    let mut app = test_app_with_raised_clamp();
    let tooltip = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Info")
            .with_hover_delay(0.3)
            .spawn(commands, parent, theme)
    });

    // The component starts hidden. `drive_tooltip_visibility_system` only
    // touches entities that carry `PickingInteraction`, which keeps decorative
    // gallery tooltips static.
    let state = tooltip_state(&app, tooltip);
    assert!(!state.is_visible());
    assert_eq!(state.hover_elapsed_secs, 0.0);

    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.2);
    let state = tooltip_state(&app, tooltip);
    assert!(!state.is_visible(), "0.2 s is before the 0.3 s hover delay");
    assert_close(
        state.hover_elapsed_secs,
        0.2,
        EPS,
        "hover timer accumulates",
    );

    // Source: Flutter `RawTooltip._handleMouseEnter`
    // (`widgets/raw_tooltip.dart:780-800`) schedules the show after
    // `hoverDelay`; `_defaultWaitDuration` is zero but the builder can set a
    // delay.
    pump(&mut app, 0.15);
    let state = tooltip_state(&app, tooltip);
    assert!(state.is_visible(), "hover delay reached");
    assert_close(
        state.hover_elapsed_secs,
        0.35,
        EPS,
        "hover timer keeps running",
    );

    // Leaving the target ends the logical visibility; the painted surface
    // holds during `exitDuration` and then fades (`_handleMouseExit`).
    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::None);
    pump(&mut app, 0.0);
    let state = tooltip_state(&app, tooltip);
    assert!(!state.is_visible());
    assert_eq!(state.hover_elapsed_secs, 0.0);

    // An explicitly zero hover delay shows on the first hovered frame.
    let instant = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Now")
            .with_hover_delay(0.0)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .entity_mut(instant)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.0);
    assert!(tooltip_state(&app, instant).is_visible());

    // Touch uses the 500 ms long press (`kLongPressTimeout`,
    // `gestures/constants.dart:29`). A large hover delay isolates the press
    // path from the hover timer.
    let press = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Long press")
            .with_hover_delay(10.0)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .entity_mut(press)
        .insert(PickingInteraction::Pressed);
    pump(&mut app, 0.49);
    let state = tooltip_state(&app, press);
    assert!(!state.is_visible(), "0.49 s is before the long-press delay");
    assert_close(state.long_press_elapsed_secs, 0.49, EPS, "long-press timer");

    pump(&mut app, 0.01);
    let state = tooltip_state(&app, press);
    assert!(state.is_visible(), "long press shows after 500 ms");
    assert_close(
        state.long_press_elapsed_secs,
        0.5,
        EPS,
        "long-press reached",
    );

    // Releasing the touch does not hide the tooltip at once: Flutter's
    // `_handlePressUp` (`raw_tooltip.dart:762-767`) schedules the dismiss
    // with `touchDelay` (`showDuration`, 1.5 s by default). The press timer
    // still resets.
    app.world_mut()
        .entity_mut(press)
        .insert(PickingInteraction::None);
    pump(&mut app, 0.0);
    let state = tooltip_state(&app, press);
    assert!(
        state.is_visible(),
        "release holds the tooltip for the touch delay"
    );
    assert!(state.touch_hold);
    assert_eq!(state.long_press_elapsed_secs, 0.0);

    pump(&mut app, 1.4);
    assert!(
        tooltip_state(&app, press).is_visible(),
        "still held at 1.4 s after release"
    );
    pump(&mut app, 0.2);
    assert!(
        !tooltip_state(&app, press).is_visible(),
        "hidden once the 1.5 s touch delay elapses"
    );
}

/// A primary press on a hover-visible tooltip dismisses it
/// (`enableTapToDismiss`, default `true`): for a hovering pointer the
/// tooltip's long-press recognizer only accepts non-hovering devices, so
/// pointer-down runs `_handleTapToDismiss` instead of showing
/// (`widgets/raw_tooltip.dart:672-746`). The same held press must not
/// re-show the tooltip through the long-press timer, while a press that
/// starts hidden still shows it after the long-press delay.
#[test]
fn tooltip_press_dismisses_hover_visible_tooltip() {
    let mut app = test_app_with_raised_clamp();
    let tooltip = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Info")
            .with_hover_delay(0.0)
            .spawn(commands, parent, theme)
    });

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
        !tooltip_state(&app, tooltip).is_visible(),
        "press-down dismisses a hover-visible tooltip"
    );
    pump(&mut app, 0.6);
    assert!(
        !tooltip_state(&app, tooltip).is_visible(),
        "the same held press does not re-show past the long-press delay"
    );

    // Releasing while still hovered must not re-show either: the dismissal
    // latch survives the Pressed -> Hovered edge (only leaving resets it).
    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.6);
    assert!(
        !tooltip_state(&app, tooltip).is_visible(),
        "release while hovered keeps the tap-to-dismiss latch"
    );

    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::None);
    pump(&mut app, 0.0);
    assert!(!tooltip_state(&app, tooltip).is_visible());

    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.1);
    assert!(
        tooltip_state(&app, tooltip).is_visible(),
        "leaving and re-entering clears the latch and shows again"
    );

    // Contrast: a press that starts while hidden (touch) still shows the
    // tooltip after the 500 ms long-press delay — the dismissal latch only
    // engages for a press that began on a visible tooltip.
    let touch = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Long press")
            .with_hover_delay(10.0)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .entity_mut(touch)
        .insert(PickingInteraction::Pressed);
    pump(&mut app, 0.5);
    assert!(
        tooltip_state(&app, touch).is_visible(),
        "hidden-start long press still shows"
    );
}

#[test]
fn tooltip_surface_fades_visibility_and_opacity() {
    let mut app = test_app_with_raised_clamp();
    let tooltip = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Info")
            .with_hover_delay(0.0)
            .spawn(commands, parent, theme)
    });

    // Spawned tooltips start hidden and fully transparent.
    assert_eq!(
        app.world().entity(tooltip).get::<Visibility>(),
        Some(&Visibility::Hidden)
    );
    assert_close(
        app.world()
            .entity(tooltip)
            .get::<UiOpacity>()
            .expect("opacity")
            .0,
        0.0,
        EPS,
        "hidden tooltip is transparent",
    );

    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.2);
    assert_eq!(
        app.world().entity(tooltip).get::<Visibility>(),
        Some(&Visibility::Inherited),
        "a visible tooltip is painted"
    );
    assert_close(
        app.world()
            .entity(tooltip)
            .get::<UiOpacity>()
            .expect("opacity")
            .0,
        1.0,
        EPS,
        "the enter fade reaches full opacity",
    );

    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::None);
    pump(&mut app, 0.04);
    let fading = app
        .world()
        .entity(tooltip)
        .get::<UiOpacity>()
        .expect("opacity")
        .0;
    assert_close(
        fading,
        1.0,
        EPS,
        "exitDuration holds the tooltip before the fade",
    );
    assert_eq!(
        app.world().entity(tooltip).get::<Visibility>(),
        Some(&Visibility::Inherited),
        "the surface is still painted during the exit delay"
    );

    pump(&mut app, 0.1);
    let fading = app
        .world()
        .entity(tooltip)
        .get::<UiOpacity>()
        .expect("opacity")
        .0;
    assert!(
        fading > 0.0 && fading < 1.0,
        "the exit fade runs after the delay"
    );
    assert_eq!(
        app.world().entity(tooltip).get::<Visibility>(),
        Some(&Visibility::Inherited),
        "the surface is still painted during the exit fade"
    );

    pump(&mut app, 0.1);
    assert_eq!(
        app.world().entity(tooltip).get::<Visibility>(),
        Some(&Visibility::Hidden),
        "the surface hides after the exit fade"
    );
    assert_close(
        app.world()
            .entity(tooltip)
            .get::<UiOpacity>()
            .expect("opacity")
            .0,
        0.0,
        EPS,
        "the exit fade empties the opacity",
    );
}

/// A plain tooltip spawned onto a trigger parent (`Md3Tooltip::spawn`)
/// carries its state on the hidden, `Pickable::IGNORE` surface, so real
/// picking never reports the surface itself. The drive system must resolve
/// the hover from the trigger parent instead, or the tooltip could never
/// appear (the spawn-time hidden surface must not stay hidden forever).
#[test]
fn plain_tooltip_shows_when_trigger_parent_is_hovered() {
    let mut app = test_app_with_raised_clamp();
    let active_theme = current_theme(&app);
    let parent = app.world_mut().spawn(Node::default()).id();
    let tooltip = {
        let mut commands = app.world_mut().commands();
        Md3Tooltip::plain("Info")
            .with_hover_delay(0.0)
            .spawn(&mut commands, parent, &active_theme)
    };
    app.world_mut().flush();

    assert_eq!(
        app.world().entity(tooltip).get::<Visibility>(),
        Some(&Visibility::Hidden),
        "spawned plain tooltip starts hidden"
    );
    assert!(!tooltip_state(&app, tooltip).is_visible());

    app.world_mut()
        .entity_mut(parent)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.2);
    assert!(
        tooltip_state(&app, tooltip).is_visible(),
        "hovering the trigger parent shows the plain tooltip"
    );
    assert_eq!(
        app.world().entity(tooltip).get::<Visibility>(),
        Some(&Visibility::Inherited),
        "the surface leaves its spawn-time hidden state"
    );
    assert_close(
        app.world()
            .entity(tooltip)
            .get::<UiOpacity>()
            .expect("opacity")
            .0,
        1.0,
        EPS,
        "the enter fade reaches full opacity",
    );

    app.world_mut()
        .entity_mut(parent)
        .insert(PickingInteraction::None);
    pump(&mut app, 0.0);
    assert!(
        !tooltip_state(&app, tooltip).is_visible(),
        "leaving the trigger parent hides the tooltip again"
    );
}

/// Flutter shows at most one tooltip: moving straight from a visible
/// tooltip to the next one dismisses the first and shows the second without
/// waiting out its hover delay (`raw_tooltip.dart:790-798` schedules the
/// show with zero delay when another tooltip was dismissed).
#[test]
fn tooltip_switch_bypasses_hover_delay_and_replaces_previous() {
    let mut app = test_app_with_raised_clamp();
    let first = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("First")
            .with_hover_delay(0.0)
            .spawn(commands, parent, theme)
    });
    let second = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Second")
            .with_hover_delay(5.0)
            .spawn(commands, parent, theme)
    });

    app.world_mut()
        .entity_mut(first)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.2);
    assert!(
        tooltip_state(&app, first).is_visible(),
        "first tooltip shows"
    );
    assert!(!tooltip_state(&app, second).is_visible());

    app.world_mut()
        .entity_mut(first)
        .insert(PickingInteraction::None);
    app.world_mut()
        .entity_mut(second)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.016);
    assert!(
        tooltip_state(&app, second).is_visible(),
        "switching directly to the second tooltip bypasses its 5 s hover delay"
    );
    assert!(
        !tooltip_state(&app, first).is_visible(),
        "only one tooltip is visible at a time"
    );
}

/// When a second tooltip shows while the first is still visible, the first
/// is dismissed and latched: it must not re-show while its pointer remains
/// over the target (same latch semantics as the press-dismiss path).
#[test]
fn tooltip_second_show_dismisses_first_and_latches_it() {
    let mut app = test_app_with_raised_clamp();
    let first = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("First")
            .with_hover_delay(0.0)
            .spawn(commands, parent, theme)
    });
    let second = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Second")
            .with_hover_delay(0.0)
            .spawn(commands, parent, theme)
    });

    app.world_mut()
        .entity_mut(first)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.2);
    assert!(tooltip_state(&app, first).is_visible());

    app.world_mut()
        .entity_mut(second)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.016);
    assert!(
        tooltip_state(&app, second).is_visible(),
        "the newly shown tooltip wins"
    );
    assert!(
        !tooltip_state(&app, first).is_visible(),
        "the previously visible tooltip is dismissed"
    );

    pump(&mut app, 0.2);
    assert!(
        !tooltip_state(&app, first).is_visible(),
        "the displaced tooltip stays dismissed while still hovered"
    );
    assert!(tooltip_state(&app, second).is_visible());
}

/// The plain bubble paints Flutter's default decoration exactly: grey 700
/// at 0.9 alpha in light mode (`Color(0xe6616161)`), repainted to white at
/// 0.9 alpha when the theme switches to dark.
#[test]
fn plain_tooltip_paints_flutter_grey_alpha_and_repaints_on_dark() {
    let mut app = test_app_with_raised_clamp();
    let tooltip = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Info")
            .with_hover_delay(0.0)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.2);
    assert!(tooltip_state(&app, tooltip).is_visible());

    // The fill is sRGB-matched against the scheme surface (Bevy blends
    // in linear space, Flutter in sRGB), so assert the painted result:
    // the linear blend of the fill over the surface must land on
    // Flutter's sRGB blend of the nominal decoration colour at 0xE6
    // alpha over that surface. (The nominal authored paint itself is
    // pinned at spawn, at fade 0, in `flutter_parity_communication`.)
    let assert_painted = |app: &App, nominal_srgb: f32, msg: &str| {
        let scheme = current_theme(app).color_scheme();
        let fill = app
            .world()
            .entity(tooltip)
            .get::<BackgroundColor>()
            .expect("plain tooltip fill")
            .0;
        let fill_linear = fill.to_linear();
        let surface_linear = scheme.surface.to_linear();
        let surface_srgb = scheme.surface.to_srgba();
        let alpha = fill.to_srgba().alpha;
        let nominal_alpha = 0xE6 as f32 / 255.0;
        let painted = |fg: f32, bg: f32| alpha.mul_add(fg - bg, bg);
        let expected = bevy::color::Color::srgb(
            nominal_alpha.mul_add(nominal_srgb - surface_srgb.red, surface_srgb.red),
            nominal_alpha.mul_add(nominal_srgb - surface_srgb.green, surface_srgb.green),
            nominal_alpha.mul_add(nominal_srgb - surface_srgb.blue, surface_srgb.blue),
        )
        .to_linear();
        assert_close(
            painted(fill_linear.red, surface_linear.red),
            expected.red,
            0.004,
            msg,
        );
        assert_close(
            painted(fill_linear.green, surface_linear.green),
            expected.green,
            0.004,
            msg,
        );
        assert_close(
            painted(fill_linear.blue, surface_linear.blue),
            expected.blue,
            0.004,
            msg,
        );
    };
    assert_painted(
        &app,
        0x61 as f32 / 255.0,
        "light bubble blends to Flutter's grey-700 result over the surface",
    );

    app.world_mut().resource_mut::<Md3Theme>().system_is_dark = true;
    pump(&mut app, 0.02);
    assert_painted(
        &app,
        1.0,
        "dark bubble blends to Flutter's white result over the dark surface",
    );
}

/// Spawns a trigger node carrying the picking interaction component that
/// [`Md3Tooltip::spawn`] expects on its parent.
fn spawn_tooltip_trigger(app: &mut App) -> Entity {
    app.world_mut()
        .spawn((Node::default(), PickingInteraction::default()))
        .id()
}

/// Spawns a tooltip attached to `trigger` with the active theme.
fn spawn_tooltip_under_trigger(
    app: &mut App,
    trigger: Entity,
    build: impl FnOnce(Md3Tooltip) -> Md3Tooltip,
) -> Entity {
    let active_theme = current_theme(app);
    let tooltip = {
        let mut commands = app.world_mut().commands();
        build(Md3Tooltip::plain("Info")).spawn(&mut commands, trigger, &active_theme)
    };
    app.world_mut().flush();
    tooltip
}

/// Tooltip surfaces are overlays above regular page content. Spawned as
/// children of their trigger, a local z-index only orders them among the
/// trigger's children, so later page siblings (controls, captions) painted
/// over the card; the tooltip layer must be a global z-index.
#[test]
fn tooltip_surfaces_paint_in_the_tooltip_z_layer() {
    use bevy::ui::GlobalZIndex;
    use bevy_ui_material::core::layout::Md3ZLayer;

    let mut app = test_app_with_raised_clamp();
    let plain = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Plain").spawn(commands, parent, theme)
    });
    let rich = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::rich("Title", "Body").spawn(commands, parent, theme)
    });
    let expected = GlobalZIndex(Md3ZLayer::Tooltip.z_index());
    for (name, entity) in [("plain", plain), ("rich", rich)] {
        assert_eq!(
            app.world().get::<GlobalZIndex>(entity),
            Some(&expected),
            "{name} tooltip surface must paint in the tooltip z-layer above page content"
        );
    }
}

/// Only the tooltip's own trigger (and, for rich tooltips, the tooltip
/// surface itself) is a hover target. Walking past the trigger to page or
/// scroll ancestors made every tooltip treat a pointer anywhere in the page
/// as hovering it, showing a tooltip at rest and latching the others.
#[test]
fn tooltip_does_not_show_when_only_a_page_ancestor_is_hovered() {
    use bevy::ecs::hierarchy::ChildOf;

    let mut app = test_app_with_raised_clamp();
    let page = app.world_mut().spawn(Node::default()).id();
    let trigger = app
        .world_mut()
        .spawn((
            Node::default(),
            PickingInteraction::default(),
            ChildOf(page),
        ))
        .id();
    let tooltip = spawn_tooltip_under_trigger(&mut app, trigger, |tip| tip.with_hover_delay(0.0));

    app.world_mut()
        .entity_mut(page)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.5);
    assert!(
        !tooltip_state(&app, tooltip).is_visible(),
        "hovering a page ancestor must not show the tooltip"
    );

    app.world_mut()
        .entity_mut(page)
        .insert(PickingInteraction::None);
    app.world_mut()
        .entity_mut(trigger)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.05);
    assert!(
        tooltip_state(&app, tooltip).is_visible(),
        "hovering the actual trigger still shows the tooltip"
    );
}

/// Rich tooltip action buttons are pickable children of the tooltip
/// surface. When the pointer is over an action button, the button blocks
/// lower hits, so the surface's own `PickingInteraction` is `None`; Bevy's
/// descendant-inclusive `Hovered` marker keeps the surface hovered so the
/// tooltip stays visible long enough to click the action.
#[test]
fn rich_tooltip_stays_visible_while_a_descendant_action_is_hovered() {
    use bevy::picking::hover::Hovered;

    let mut app = test_app_with_raised_clamp();
    let trigger = spawn_tooltip_trigger(&mut app);
    let tooltip = spawn_tooltip_under_trigger(&mut app, trigger, |_| {
        Md3Tooltip::rich("Title", "Body")
            .add_action("Action")
            .with_hover_delay(0.0)
    });
    assert!(
        app.world().get::<Hovered>(tooltip).is_some(),
        "rich tooltip surface must opt into Bevy's descendant-inclusive Hovered tracking"
    );

    app.world_mut()
        .entity_mut(trigger)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.05);
    assert!(tooltip_state(&app, tooltip).is_visible(), "hover shows");

    // Pointer moves onto an action button: the trigger is no longer
    // hovered and the blocking action button keeps the surface's own
    // PickingInteraction at None, but Hovered becomes true for the surface.
    app.world_mut()
        .entity_mut(trigger)
        .insert(PickingInteraction::None);
    app.world_mut()
        .entity_mut(tooltip)
        .insert((PickingInteraction::None, Hovered(true)));
    pump(&mut app, 0.05);
    assert!(
        tooltip_state(&app, tooltip).is_visible(),
        "descendant action hover keeps the rich tooltip visible"
    );
    pump(&mut app, 0.2);
    assert!(
        tooltip_state(&app, tooltip).is_visible(),
        "the tooltip stays visible while the action button is hovered"
    );
}

/// The tooltip surface is part of the hover target: moving the pointer from
/// the trigger toward a rich tooltip's action links crosses the 24 dp gap,
/// which briefly ends the trigger hover. Re-entering the still-painted
/// surface must cancel the pending exit and resume the tooltip immediately
/// instead of restarting the hover delay and fading out under the pointer.
#[test]
fn tooltip_hover_transfers_from_trigger_to_surface_without_rehover_delay() {
    let mut app = test_app_with_raised_clamp();
    let parent = spawn_tooltip_trigger(&mut app);
    let tooltip = spawn_tooltip_under_trigger(&mut app, parent, |_| {
        Md3Tooltip::rich("Title", "Body")
            .add_action("Action")
            .with_hover_delay(0.3)
    });

    app.world_mut()
        .entity_mut(parent)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.35);
    assert!(
        tooltip_state(&app, tooltip).is_visible(),
        "trigger hover shows the tooltip after its delay"
    );

    // Pointer crosses the gap below the trigger: logical visibility ends and
    // the exit delay starts, while the surface stays painted.
    app.world_mut()
        .entity_mut(parent)
        .insert(PickingInteraction::None);
    pump(&mut app, 0.016);
    assert!(
        !tooltip_state(&app, tooltip).is_visible(),
        "leaving the trigger starts the exit delay"
    );
    assert!(
        tooltip_state(&app, tooltip).is_painted(),
        "the exit delay keeps the surface painted"
    );

    // Pointer enters the tooltip surface on its way to an action link: the
    // pending exit is cancelled and the already-shown tooltip stays visible
    // without waiting out the 0.3 s hover delay again.
    app.world_mut()
        .entity_mut(tooltip)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.016);
    assert!(
        tooltip_state(&app, tooltip).is_visible(),
        "hovering the tooltip surface keeps it visible"
    );
    pump(&mut app, 0.2);
    assert!(
        tooltip_state(&app, tooltip).is_visible(),
        "the tooltip stays visible while its surface is hovered"
    );
    assert_close(
        tooltip_state(&app, tooltip).fade(),
        1.0,
        EPS,
        "the resumed tooltip stays fully opaque",
    );
}

/// Flutter's `RawTooltip.dismissAllToolTips()`
/// (`widgets/raw_tooltip.dart:484-491`) dismisses every open tooltip; the
/// crate helper hides all of them and latches each one, so a still-hovered
/// tooltip does not re-show until the pointer leaves and re-enters.
#[test]
fn dismiss_all_tooltips_hides_and_latches_every_tooltip() {
    use bevy_ui_material::components::communication::Md3TooltipState;

    let mut app = test_app_with_raised_clamp();
    let first = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("First")
            .with_hover_delay(0.0)
            .spawn(commands, parent, theme)
    });
    let second = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Tooltip::plain("Second")
            .with_hover_delay(0.0)
            .spawn(commands, parent, theme)
    });
    for entity in [first, second] {
        app.world_mut()
            .entity_mut(entity)
            .get_mut::<Md3TooltipState>()
            .expect("tooltip state")
            .show();
    }
    assert!(tooltip_state(&app, first).is_visible());
    assert!(tooltip_state(&app, second).is_visible());

    // Commands-side helper (like `dismiss`/`open_dialog`): no query
    // parameter and no return count — queue it and let commands apply.
    {
        let mut commands = app.world_mut().commands();
        dismiss_all_tooltips(&mut commands);
    }
    pump(&mut app, 0.0);
    assert!(
        !tooltip_state(&app, first).is_visible() && !tooltip_state(&app, second).is_visible(),
        "both tooltips dismissed"
    );
    for entity in [first, second] {
        let state = tooltip_state(&app, entity);
        assert!(!state.is_visible(), "dismissed tooltip stays hidden");
        assert!(state.hover_dismissed, "dismissal latches the hover");
        assert!(!state.touch_hold);
    }

    // A latched hover does not re-show through the hover timer.
    let mut state = app
        .world_mut()
        .get_mut::<Md3TooltipState>(first)
        .expect("tooltip state");
    assert!(!state.advance_hover(1.0), "latched hover stays hidden");
}

/// Laid-out logical rect of `entity` under a real `UiPlugin` layout.
fn laid_out_rect(app: &App, entity: Entity) -> bevy::math::Rect {
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    let entity_ref = app.world().entity(entity);
    let computed = entity_ref.get::<ComputedNode>().expect("computed node");
    let inverse = computed.inverse_scale_factor;
    let centre = entity_ref
        .get::<UiGlobalTransform>()
        .expect("global transform")
        .translation
        * inverse;
    bevy::math::Rect::from_center_size(centre, computed.size() * inverse)
}

/// A tooltip at the bottom edge flips above its anchor (centred on it);
/// a tooltip centred past the left edge clamps to the 10 dp viewport
/// margin.
///
/// Source: Flutter `positionDependentBox` (`painting/geometry.dart:42-72`):
/// flip when the preferred side does not fit, centre horizontally on the
/// target, keep `margin = 10.0` from the container edges.
#[test]
fn tooltip_portal_centers_flips_and_clamps_in_layout() {
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ui::{Node, PositionType, Val};

    // Bottom edge: prefer below cannot fit, so the portal flips above.
    let mut app = test_app_with_ui();
    let (anchor, tooltip) = {
        let theme = current_theme(&app);
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                ..Node::default()
            })
            .id();
        let anchor = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(380.0),
                    top: Val::Px(560.0),
                    width: Val::Px(40.0),
                    height: Val::Px(20.0),
                    ..Node::default()
                },
                ChildOf(root),
            ))
            .id();
        let tooltip =
            Md3Tooltip::plain("Info")
                .with_hover_delay(0.0)
                .spawn(&mut commands, anchor, &theme);
        app.world_mut().flush();
        (anchor, tooltip)
    };
    app.world_mut()
        .entity_mut(anchor)
        .insert(PickingInteraction::Hovered);
    for _ in 0..8 {
        pump(&mut app, 0.05);
    }
    assert!(
        tooltip_state(&app, tooltip).is_visible(),
        "portal tooltip shows on hover"
    );
    let rect = laid_out_rect(&app, tooltip);
    assert!(rect.height() > 0.0, "tooltip has laid-out height: {rect:?}");
    // Flipped above: the bubble bottom sits the 24 dp vertical offset
    // above the anchor centre (centre 570 - 24 = 546, Flutter's
    // centre-based `positionDependentBox`), instead of overflowing below.
    assert_close(
        rect.max.y,
        546.0,
        1.5,
        "tooltip flipped above the bottom-edge anchor",
    );
    assert_close(
        rect.center().x,
        400.0,
        1.5,
        "tooltip is centred on the anchor",
    );

    // Left edge: centring on the anchor would cross the margin, so the
    // portal clamps its left edge to 10 dp.
    let mut app = test_app_with_ui();
    let (anchor, tooltip) = {
        let theme = current_theme(&app);
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                ..Node::default()
            })
            .id();
        let anchor = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(290.0),
                    width: Val::Px(20.0),
                    height: Val::Px(20.0),
                    ..Node::default()
                },
                ChildOf(root),
            ))
            .id();
        let tooltip = Md3Tooltip::plain("Information")
            .with_hover_delay(0.0)
            .spawn(&mut commands, anchor, &theme);
        app.world_mut().flush();
        (anchor, tooltip)
    };
    app.world_mut()
        .entity_mut(anchor)
        .insert(PickingInteraction::Hovered);
    for _ in 0..8 {
        pump(&mut app, 0.05);
    }
    assert!(tooltip_state(&app, tooltip).is_visible());
    let rect = laid_out_rect(&app, tooltip);
    assert_close(
        rect.min.x,
        10.0,
        1.5,
        "tooltip clamps to the 10 dp viewport margin",
    );
    assert!(
        rect.max.y <= 590.0,
        "tooltip stays inside the viewport: {rect:?}"
    );
}

/// An action tooltip (icon button) near a window edge stays inside the
/// window with Flutter's 10 dp margin, and flips above its button when
/// below does not fit (#359).
///
/// Source: Flutter `positionDependentBox` (`painting/geometry.dart:42-72`)
/// via `Tooltip` (`material/tooltip.dart:451-472`, 24 dp vertical offset
/// from the target centre, `preferBelow`).
#[test]
fn action_tooltip_clamps_at_both_edges_and_flips_up_in_layout() {
    use bevy::ecs::hierarchy::{ChildOf, Children};
    use bevy::ecs::query::With;
    use bevy::ui::{Node, PositionType, Val};

    use bevy_ui_material::components::actions::buttons::Md3IconButton;
    use bevy_ui_material::components::communication::Md3TooltipSurface;
    use bevy_ui_material::core::assets::Md3IconId;

    // (wrapper left, wrapper top) for the left edge, the right edge and
    // the bottom edge of an 800x600 window; the button footprint is 48 dp.
    for (index, &(left, top)) in [(0.0, 290.0), (752.0, 290.0), (376.0, 552.0)]
        .iter()
        .enumerate()
    {
        let mut app = test_app_with_ui();
        let (button, holder) = {
            let theme = current_theme(&app);
            let mut commands = app.world_mut().commands();
            let root = commands
                .spawn(Node {
                    width: Val::Px(800.0),
                    height: Val::Px(600.0),
                    ..Node::default()
                })
                .id();
            let wrapper = commands
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(left),
                        top: Val::Px(top),
                        width: Val::Px(48.0),
                        height: Val::Px(48.0),
                        ..Node::default()
                    },
                    ChildOf(root),
                ))
                .id();
            let button = Md3IconButton::new(Md3IconId::Settings)
                .tooltip("Show menu information please")
                .spawn(&mut commands, wrapper, &theme);
            app.world_mut().flush();
            let holder = app
                .world_mut()
                .query_filtered::<Entity, With<Md3TooltipSurface>>()
                .single(app.world())
                .expect("one action tooltip holder");
            // No font is loaded in this harness, so the text measures 0 dp
            // wide; give the painted bubble a fixed width so the clamp
            // geometry does not depend on text measurement.
            let bubble = app.world().get::<Children>(holder).expect("bubble")[0];
            app.world_mut()
                .get_mut::<Node>(bubble)
                .expect("bubble node")
                .min_width = Val::Px(160.0);
            (button, holder)
        };
        app.world_mut()
            .entity_mut(button)
            .insert(PickingInteraction::Hovered);
        for _ in 0..8 {
            pump(&mut app, 0.05);
        }
        assert!(
            tooltip_state(&app, button).is_visible(),
            "action tooltip shows on hover at ({left}, {top})"
        );
        let rect = laid_out_rect(&app, holder);
        assert!(
            rect.width() > 28.0 && rect.height() > 0.0,
            "action tooltip bubble has laid-out size at ({left}, {top}): {rect:?}"
        );
        if index == 0 {
            // Centring on the button (centre x24) would cross the left
            // margin, so the bubble clamps to x10 like Flutter.
            assert_close(
                rect.min.x,
                10.0,
                1.5,
                "action tooltip clamps to the 10 dp left viewport margin",
            );
        } else if index == 1 {
            assert_close(
                rect.max.x,
                790.0,
                1.5,
                "action tooltip clamps to the 10 dp right viewport margin",
            );
            assert!(
                rect.min.x >= 8.5,
                "action tooltip stays inside the viewport: {rect:?}"
            );
        } else {
            // Bottom edge: below does not fit, so the bubble flips above
            // the button; its bottom sits the 24 dp vertical offset above
            // the button centre (centre y576 - 24 = 552).
            assert_close(
                rect.max.y,
                552.0,
                1.5,
                "action tooltip flips above the bottom-edge button",
            );
            assert_close(
                rect.center().x,
                400.0,
                1.5,
                "action tooltip is centred on the button",
            );
            assert!(
                rect.min.y >= 8.5,
                "action tooltip stays inside the viewport: {rect:?}"
            );
        }
    }
}

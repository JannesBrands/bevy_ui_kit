//! WP-25-5 (re-audit #7 B16+B25): activation feedback for segmented
//! buttons and toggle buttons, and runtime synchronisation of the
//! `AutoDirectionalNavigation` marker with the disabled state.
//!
//! B16: the foundation `FeedbackRequested` event (WP-24-6) fired at
//! the `Activate` point of the `spawn_action_parts` families
//! (common/icon/FAB) but never for segmented or toggle cells, which
//! own separate activation observers. Flutter carries
//! `ButtonStyle.enableFeedback` into every segment
//! (`segmented_button.dart:546`) and hard-codes `enableFeedback: true`
//! for toggle cells (`toggle_buttons.dart:817`); `InkWell` fires
//! `Feedback.forTap` before `onTap` (`ink_well.dart:1220-1222`) and
//! `Feedback.forLongPress` before `onLongPress` (`:1245-1247`), gated
//! by the same flag — so one request fires per activation/long press
//! when feedback is enabled, and none when it (or the widget) is
//! disabled.
//!
//! B25: `sync_disabled_markers` dropped only `TabIndex`/`Md3FocusRing`
//! on a runtime `disabled` flip, leaving the directional marker in
//! place — the foundation feed collects marked entities by geometry
//! alone, so a deactivated root stayed an arrow-key target, and a
//! spawn-disabled root enabled later never became one. The marker
//! now rides the same enabled branch as the tab stop in both
//! directions. Chips are arrow targets too: Flutter's chip `InkWell`
//! is focusable while enabled (`canRequestFocus: widget.isEnabled`,
//! `chip.dart:1417`) and the delete `InkWell` defaults
//! `canRequestFocus: true` (`ink_well.dart:335`), so the earlier
//! marker-less chip tab stops were an inconsistency, not a contract
//! — chip root and delete button now carry (and runtime-sync) the
//! marker.

use super::common::{activate, children_of, current_theme, root, test_app};

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;
use bevy_ui_foundation::FeedbackRequested;

use bevy_ui_material::components::actions::{
    CommonButton, Md3CommonButton, Md3SegmentedButton, Md3SegmentedButtonState, Md3ToggleButtons,
    SegmentedButton, ToggleButtons,
};
use bevy_ui_material::components::selection::{Md3Chip, Md3ChipKind, Md3ChipState};
use bevy_ui_material::core::interaction::Md3LongPress;
use bevy_ui_material::{Md3ButtonStyle, Md3SegmentedButtonThemeData, Md3Theme};

/// Records every `FeedbackRequested` entity observed on `entity`.
fn observe_feedback(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<Entity>>> {
    let log = Arc::new(Mutex::new(Vec::new()));
    attach_feedback_observer(app, entity, &log);
    log
}

/// Attaches the recording observer to `entity`, appending to `log`
/// (an entity event is delivered to observers of its own entity, so
/// multi-surface tests attach it per surface).
fn attach_feedback_observer(app: &mut App, entity: Entity, log: &Arc<Mutex<Vec<Entity>>>) {
    let sink = Arc::clone(log);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<FeedbackRequested>| {
            sink.lock().expect("feedback log").push(event.entity);
        });
}

/// Number of recorded feedback requests.
fn feedback_count(log: &Arc<Mutex<Vec<Entity>>>) -> usize {
    log.lock().expect("feedback log").len()
}

/// Whether `entity` carries the directional-navigation marker.
fn carries_marker(app: &App, entity: Entity) -> bool {
    app.world()
        .get::<AutoDirectionalNavigation>(entity)
        .is_some()
}

/// Whether `entity` is a tab stop.
fn is_tabbable(app: &App, entity: Entity) -> bool {
    app.world().get::<TabIndex>(entity).is_some()
}

/// Segment entities of a segmented group, in declaration order.
fn segment_items(app: &App, group: Entity) -> Vec<Entity> {
    app.world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("segmented spec")
        .items
        .clone()
}

/// Cell entities of a toggle-buttons group, in declaration order.
fn toggle_cells(app: &App, group: Entity) -> Vec<Entity> {
    app.world()
        .entity(group)
        .get::<ToggleButtons>()
        .expect("toggle buttons spec")
        .items
        .clone()
}

/// The delete button entity of an input chip (the `Button` child of
/// the painted row; the glyph child carries no button component).
fn delete_button_of(app: &App, chip: Entity) -> Entity {
    let paint = children_of(app, chip)[0];
    children_of(app, paint)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<bevy::ui_widgets::Button>(*child)
                .is_some()
        })
        .expect("chip delete button")
}

/// B16: a segmented activation requests feedback exactly once, on
/// the activated segment — including a re-tap that leaves the
/// selection unchanged (Flutter fires `forTap` before `onTap`
/// regardless of the host's selection bookkeeping).
#[test]
fn wp25_segmented_activation_requests_feedback_once_per_activation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment_selected(true)
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let items = segment_items(&app, group);
    assert_eq!(items.len(), 2);
    let requests = observe_feedback(&mut app, items[1]);
    attach_feedback_observer(&mut app, items[0], &requests);

    activate(&mut app, items[1]);
    assert_eq!(
        *requests.lock().expect("feedback log"),
        vec![items[1]],
        "one request naming the activated segment"
    );

    // Re-tapping the only selected segment changes nothing (empty
    // selection not allowed) but is still an activation.
    activate(&mut app, items[1]);
    assert_eq!(feedback_count(&requests), 2);
    activate(&mut app, items[0]);
    assert_eq!(
        *requests.lock().expect("feedback log"),
        vec![items[1], items[1], items[0]]
    );
}

/// B16: `enableFeedback = false` — from the widget style or from the
/// segmented theme's `ButtonStyle` — suppresses the request, and a
/// disabled segment or group never requests feedback.
#[test]
fn wp25_segmented_feedback_gate_and_disabled_never_fire() {
    // Widget style gate.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .enable_feedback(false)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let items = segment_items(&app, group);
    let requests = observe_feedback(&mut app, items[0]);
    activate(&mut app, items[0]);
    activate(&mut app, items[1]);
    assert_eq!(
        feedback_count(&requests),
        0,
        "enableFeedback = false suppresses every segment request"
    );

    // Theme style gate (`segmented_button.dart:546` carries the
    // theme style into every segment).
    let mut app = test_app();
    {
        let mut theme = app.world_mut().resource_mut::<Md3Theme>();
        theme.segmented_button_theme = Some(Md3SegmentedButtonThemeData {
            style: Some(Md3ButtonStyle::empty().enable_feedback(false)),
            ..Md3SegmentedButtonThemeData::default()
        });
    }
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let spec = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("segmented spec")
        .clone();
    assert_eq!(
        spec.style.enable_feedback,
        Some(false),
        "the theme ButtonStyle gate lands on the flat segment style"
    );
    let items = segment_items(&app, group);
    let requests = observe_feedback(&mut app, items[1]);
    activate(&mut app, items[1]);
    assert_eq!(feedback_count(&requests), 0, "theme gate suppresses");

    // One disabled segment in an enabled group.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .segment_disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let items = segment_items(&app, group);
    let requests = observe_feedback(&mut app, items[1]);
    activate(&mut app, items[1]);
    assert_eq!(
        feedback_count(&requests),
        0,
        "a disabled segment never requests feedback"
    );

    // A disabled group.
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .disabled(true)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let items = segment_items(&app, group);
    let requests = observe_feedback(&mut app, items[0]);
    activate(&mut app, items[0]);
    assert_eq!(
        feedback_count(&requests),
        0,
        "a disabled group never requests feedback"
    );
}

/// B16: toggle cells always request feedback on activation (Flutter
/// pins `enableFeedback: true`, `toggle_buttons.dart:817`), once per
/// activation, and never while disabled.
#[test]
fn wp25_toggle_buttons_activation_requests_feedback() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("Bold")
            .item("Italic")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let cells = toggle_cells(&app, group);
    assert_eq!(cells.len(), 2);
    let requests = observe_feedback(&mut app, cells[0]);

    activate(&mut app, cells[0]);
    assert_eq!(*requests.lock().expect("feedback log"), vec![cells[0]]);
    activate(&mut app, cells[0]);
    assert_eq!(feedback_count(&requests), 2, "once per activation");

    // Disabled cell in an enabled group.
    let group = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("Bold")
            .item("Italic")
            .item_disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let cells = toggle_cells(&app, group);
    let requests = observe_feedback(&mut app, cells[1]);
    activate(&mut app, cells[1]);
    assert_eq!(
        feedback_count(&requests),
        0,
        "a disabled toggle cell never requests feedback"
    );

    // Disabled group.
    let group = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .disabled(true)
            .item("Bold")
            .item("Italic")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let cells = toggle_cells(&app, group);
    let requests = observe_feedback(&mut app, cells[0]);
    activate(&mut app, cells[0]);
    assert_eq!(
        feedback_count(&requests),
        0,
        "a disabled toggle group never requests feedback"
    );
}

/// B16 long-press path: `Md3LongPress` requests the same feedback
/// (Flutter `Feedback.forLongPress`) under the same gates — the
/// style gate on common and segmented surfaces, always on for
/// toggle cells, and never on a disabled surface.
#[test]
fn wp25_long_press_requests_feedback_under_the_same_gates() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    // Common button, default gate.
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Hold").spawn(&mut commands, parent, &theme)
    };
    app.update();
    let requests = observe_feedback(&mut app, button);
    app.world_mut().trigger(Md3LongPress { entity: button });
    app.update();
    assert_eq!(*requests.lock().expect("feedback log"), vec![button]);

    // Common button, feedback disabled by style.
    let silent = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Silent")
            .style(Md3ButtonStyle::empty().enable_feedback(false))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let requests = observe_feedback(&mut app, silent);
    app.world_mut().trigger(Md3LongPress { entity: silent });
    app.update();
    assert_eq!(
        feedback_count(&requests),
        0,
        "enableFeedback = false suppresses long-press feedback"
    );

    // Runtime-disabled common button: neither long-press nor
    // activation feedback fires (the `Md3Disabled` guard).
    app.world_mut()
        .get_mut::<CommonButton>(button)
        .expect("common button spec")
        .disabled = true;
    app.update();
    let requests = observe_feedback(&mut app, button);
    app.world_mut().trigger(Md3LongPress { entity: button });
    app.update();
    activate(&mut app, button);
    assert_eq!(
        feedback_count(&requests),
        0,
        "a disabled surface never requests feedback"
    );

    // Segmented segment: default gate fires, style gate silences.
    for (enable_feedback, expected) in [(None, 1), (Some(false), 0)] {
        let mut builder = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week");
        if let Some(enabled) = enable_feedback {
            builder = builder.enable_feedback(enabled);
        }
        let group = {
            let mut commands = app.world_mut().commands();
            builder.spawn(&mut commands, parent, &theme)
        };
        app.update();
        let items = segment_items(&app, group);
        let requests = observe_feedback(&mut app, items[0]);
        app.world_mut().trigger(Md3LongPress { entity: items[0] });
        app.update();
        assert_eq!(
            feedback_count(&requests),
            expected,
            "segment long-press feedback for gate {enable_feedback:?}"
        );
    }

    // Toggle cell: always on while enabled.
    let group = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("Bold")
            .item("Italic")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let cells = toggle_cells(&app, group);
    let requests = observe_feedback(&mut app, cells[1]);
    app.world_mut().trigger(Md3LongPress { entity: cells[1] });
    app.update();
    assert_eq!(
        *requests.lock().expect("feedback log"),
        vec![cells[1]],
        "toggle long-press feedback fires unconditionally"
    );
}

/// B25: a runtime-disabled common button leaves the directional
/// feed (marker and tab stop gone) and rejoins it on re-enable; a
/// spawn-disabled button gains the marker when enabled later.
#[test]
fn wp25_runtime_disabled_common_button_leaves_directional_feed() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Save")
            .toggle(false)
            .spawn(&mut commands, parent, &theme)
    };
    let spawned_disabled = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Off")
            .toggle(false)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(carries_marker(&app, button) && is_tabbable(&app, button));
    assert!(
        !carries_marker(&app, spawned_disabled) && !is_tabbable(&app, spawned_disabled),
        "spawn-disabled buttons start outside the directional feed"
    );

    app.world_mut()
        .get_mut::<CommonButton>(button)
        .expect("common button spec")
        .disabled = true;
    app.world_mut()
        .get_mut::<CommonButton>(spawned_disabled)
        .expect("common button spec")
        .disabled = false;
    app.update();
    assert!(
        !carries_marker(&app, button) && !is_tabbable(&app, button),
        "runtime-disabled button is no longer an arrow target"
    );
    assert!(
        carries_marker(&app, spawned_disabled) && is_tabbable(&app, spawned_disabled),
        "re-enabled button rejoins the directional feed"
    );

    app.world_mut()
        .get_mut::<CommonButton>(button)
        .expect("common button spec")
        .disabled = false;
    app.update();
    assert!(
        carries_marker(&app, button) && is_tabbable(&app, button),
        "re-enabling restores the marker symmetrically"
    );
}

/// B25: segmented segments and toggle cells follow the same
/// runtime marker sync through their group `disabled` flips.
#[test]
fn wp25_runtime_disabled_group_cells_leave_directional_feed() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    let toggles = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("Bold")
            .item("Italic")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let segments = segment_items(&app, segmented);
    let cells = toggle_cells(&app, toggles);
    for entity in segments.iter().chain(&cells) {
        assert!(
            carries_marker(&app, *entity) && is_tabbable(&app, *entity),
            "enabled cells start in the directional feed"
        );
    }

    app.world_mut()
        .get_mut::<SegmentedButton>(segmented)
        .expect("segmented spec")
        .disabled = true;
    app.world_mut()
        .get_mut::<ToggleButtons>(toggles)
        .expect("toggle spec")
        .disabled = true;
    app.update();
    for entity in segments.iter().chain(&cells) {
        assert!(
            !carries_marker(&app, *entity) && !is_tabbable(&app, *entity),
            "runtime-disabled cells leave the directional feed"
        );
    }

    app.world_mut()
        .get_mut::<SegmentedButton>(segmented)
        .expect("segmented spec")
        .disabled = false;
    app.world_mut()
        .get_mut::<ToggleButtons>(toggles)
        .expect("toggle spec")
        .disabled = false;
    app.update();
    for entity in segments.iter().chain(&cells) {
        assert!(
            carries_marker(&app, *entity) && is_tabbable(&app, *entity),
            "re-enabled cells rejoin the directional feed"
        );
    }
}

/// B25 chip question, clarified: enabled chips (and their delete
/// buttons) are arrow targets like every other enabled tab stop —
/// Flutter's chip `InkWell` requests focus while enabled
/// (`chip.dart:1417`) — and a runtime `disabled` flip syncs the
/// marker with the tab stop on both targets.
#[test]
fn wp25_chips_carry_directional_marker_only_when_enabled() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Anna", Md3ChipKind::Input)
            .selected(true)
            .trailing_remove()
            .spawn(&mut commands, parent, &theme)
    };
    let disabled_chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Off", Md3ChipKind::Filter)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let delete = delete_button_of(&app, chip);
    assert!(
        carries_marker(&app, chip) && is_tabbable(&app, chip),
        "enabled chip root carries the marker"
    );
    assert!(
        carries_marker(&app, delete) && is_tabbable(&app, delete),
        "enabled delete button carries the marker"
    );
    assert!(
        !carries_marker(&app, disabled_chip) && !is_tabbable(&app, disabled_chip),
        "disabled chip carries no marker"
    );

    app.world_mut()
        .get_mut::<Md3ChipState>(chip)
        .expect("chip state")
        .disabled = true;
    app.update();
    assert!(
        !carries_marker(&app, chip) && !is_tabbable(&app, chip),
        "runtime-disabled chip leaves the directional feed"
    );
    assert!(
        !carries_marker(&app, delete) && !is_tabbable(&app, delete),
        "runtime-disabled chip drops the delete marker too"
    );

    app.world_mut()
        .get_mut::<Md3ChipState>(chip)
        .expect("chip state")
        .disabled = false;
    app.update();
    assert!(
        carries_marker(&app, chip) && is_tabbable(&app, chip),
        "re-enabled chip rejoins the directional feed"
    );
    assert!(
        carries_marker(&app, delete) && is_tabbable(&app, delete),
        "re-enabled chip restores the delete marker"
    );
}

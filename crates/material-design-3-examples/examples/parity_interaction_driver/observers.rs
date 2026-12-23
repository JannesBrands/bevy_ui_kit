//! Observer registration: records semantic/callback events emitted by the
//! gallery widgets during a replay into the callback log.

use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use serde_json::{Value, json};

use bevy_ui_foundation::{
    DismissDirection, DismissibleDismissed, GestureActivated, GestureDetectorMarker,
    GestureDoubleTapped, GestureLongPressed, GestureTapCancelled, MouseRegionEntered,
    MouseRegionExited,
};

use bevy_ui_material::components::containment::{
    Md3ExpansionChanged, Md3StepTapped, Md3StepperState,
};
use bevy_ui_material::components::selection::{
    Md3ChipDeleted, Md3DateChanged, Md3DropdownMenuState, Md3PickerCancelled, Md3RadioGroupState,
    Md3TimePickerState,
};
use bevy_ui_material::components::text_inputs::{Md3SearchClearButton, Md3TextFieldClearButton};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::events::{
    Activate, Md3CheckboxChanged, Md3CheckboxValue, Md3DatePicked, Md3Dismissed,
    Md3MultiSelectionChanged, Md3SelectionChanged, Md3SliderChanged, Md3TextChanged,
    Md3TextSubmitted, Md3TimePicked, Md3Toggled,
};
use bevy_ui_material::core::interaction::Md3LongPress;
use material_design_3_examples::gallery::ParityKey;

use bevy_ui_cupertino::components::actions::{
    CupertinoActivated, CupertinoButtonState, CupertinoContextMenuAction,
};
use bevy_ui_cupertino::components::containment::{
    CupertinoActionSheetActionButton, CupertinoDialogActionActivated, CupertinoDialogActionButton,
    CupertinoExpansionChanged, CupertinoListTileActivated, CupertinoListTileRoot,
    CupertinoListTileTapCompleted, CupertinoSheetDismissed,
};
use bevy_ui_cupertino::components::feedback::CupertinoRefreshTriggered;
use bevy_ui_cupertino::components::navigation::CupertinoTabChanged;
use bevy_ui_cupertino::components::pickers::{
    CupertinoDateTimeChanged, CupertinoPickerChanged, CupertinoTimerChanged,
};
use bevy_ui_cupertino::components::selection::{
    CupertinoCheckboxChanged, CupertinoMenuSelected, CupertinoRadioChanged,
    CupertinoSegmentedChanged, CupertinoSliderChanged, CupertinoSwitchChanged,
};
use bevy_ui_cupertino::components::text_inputs::{CupertinoSubmitted, CupertinoTextChanged};

use crate::replay::{CallbackLog, ReplayState};
use crate::replay_ops::{observe_cupertino, record_semantic};
use crate::scenario::Action;
use crate::trackers::InteractionTracker;

/// Whether the running phase is a `move_away` (its contract is the
/// departure itself), mirroring the interaction tracker's check.
fn phase_is_move_away(replay: &ReplayState) -> bool {
    replay
        .current()
        .and_then(|scenario| scenario.phases.get(replay.phase_index))
        .is_some_and(|phase| phase.action == Action::MoveAway)
}

/// The gallery root's fallback `ParityKey`, mirroring the snapshot
/// collector's contract (`snapshot/mod.rs`): a callback key resolving
/// only to the root is gallery furniture, not a widget identity.
const GALLERY_ROOT_KEY: &str = "md3-gallery-root";

/// Resolves the entity a step-tap callback is attributed to.
///
/// The crate emits [`Md3StepTapped`] on the stepper root, whose own `ParityKey` names the stepper
/// *body* (`containment-stepper-body-*`).
///
/// The gallery wraps that root in a keyed stage carrying the outer stepper key
/// (`containment-stepper-*`, Flutter's `KeyedSubtree` around the `Stepper`), and the scenario
/// contract keys the callback to the outer wrapper.
///
/// So when the stepper root's immediate parent carries a non-root `ParityKey`, the callback is
/// attributed to that wrapper; otherwise the event entity is kept (its key resolution then lands
/// on the body key exactly as before).
///
/// The walk to the stepper root is bounded like the other ancestor walks in this module, so a
/// header descendant event resolves the same way.
fn stepper_callback_entity(
    entity: Entity,
    parent_of: impl Fn(Entity) -> Option<Entity>,
    is_stepper_root: impl Fn(Entity) -> bool,
    is_wrapper_key: impl Fn(Entity) -> bool,
) -> Entity {
    let mut current = Some(entity);
    let mut root = None;
    for _ in 0..8 {
        let Some(node) = current else { break };
        if is_stepper_root(node) {
            root = Some(node);
            break;
        }
        current = parent_of(node);
    }
    let Some(root) = root else {
        return entity;
    };
    match parent_of(root) {
        Some(parent) if is_wrapper_key(parent) => parent,
        _ => entity,
    }
}

/// Callback value for a checkbox change, in the Flutter `onChanged`
/// encoding: `bool`, with the tri-state middle value as `null`
/// (Flutter's `Checkbox.value` is likewise nullable for tristate).
const fn checkbox_callback_value(state: Md3CheckboxValue) -> Value {
    match state {
        Md3CheckboxValue::Checked => Value::Bool(true),
        Md3CheckboxValue::Unchecked => Value::Bool(false),
        // Indeterminate (and future variants): no bool form.
        _ => Value::Null,
    }
}

/// Callback value for a [`DismissibleDismissed`]: Flutter serializes
/// `DismissDirection` by its Dart enum name (`endToStart`), while the
/// Rust `Debug` form is PascalCase (`EndToStart`); the differ compares
/// present strings exactly, so lowercase the first letter.
fn dismiss_direction_value(direction: DismissDirection) -> String {
    let debug = format!("{direction:?}");
    let mut chars = debug.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().collect::<String>() + chars.as_str(),
        None => debug,
    }
}

/// Callback `(name, value)` for an [`Md3SelectionChanged`], or `None` when a dedicated tracker owns
/// the callback.
///
/// Radio groups report the Flutter `RadioGroup.onChanged` group value.
///
/// Dropdowns are owned by the semantic tracker's selected-entry change (`onSelected` with
/// `"Beta"`, not the selection index `1`), so the generic index emission would duplicate it with
/// the wrong encoding. Every other family (segmented, tabs, navigation, carousel, menus) keeps the
/// index-valued `onSelected`.
fn selection_callback(
    is_radio_group: bool,
    is_dropdown: bool,
    index: usize,
) -> Option<(&'static str, Value)> {
    if is_dropdown {
        None
    } else if is_radio_group {
        Some(("onChanged", json!(index)))
    } else {
        Some(("onSelected", json!(index)))
    }
}

/// Registers the Material Design 3 observers that translate widget events into Flutter-named
/// callbacks in the callback log.
pub(crate) fn register_observers(app: &mut App) {
    app.add_observer(
        |event: On<Activate>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>,
         cupertino_buttons: Query<(), With<CupertinoButtonState>>,
         cupertino_context_actions: Query<(), With<CupertinoContextMenuAction>>,
         cupertino_dialog_actions: Query<(), With<CupertinoDialogActionButton>>,
         cupertino_list_tiles: Query<(), With<CupertinoListTileRoot>>,
         cupertino_sheet_actions: Query<(), With<CupertinoActionSheetActionButton>>,
         field_clear_buttons: Query<(), With<Md3TextFieldClearButton>>,
         search_clear_buttons: Query<(), With<Md3SearchClearButton>>| {
            // Transport suppression: `Activate` is the bevy_ui_widgets
            // transport every button-like entity receives, but several
            // widget families translate it (or the underlying gesture)
            // into a dedicated semantic event that this driver already
            // records — Cupertino buttons/context-menu actions/dialog
            // actions/list tiles emit their `Cupertino*Activated`
            // events, text/search clear buttons clear from their
            // `PointerClick` handler below. Recording the transport
            // here too double-recorded one press as several
            // `onPressed` callbacks (cupertino button, clear buttons,
            // dialog/list-tile/action-sheet actions). (`GestureDetector`
            // surfaces are handled on the `GestureActivated` side
            // below: some of them, like the dropdown trigger, only
            // ever emit `Activate`, so suppressing it there would
            // lose the press entirely.)
            let mut current = Some(event.entity);
            let mut dedicated = false;
            for _ in 0..8 {
                let Some(node) = current else { break };
                if cupertino_buttons.contains(node)
                    || cupertino_context_actions.contains(node)
                    || cupertino_dialog_actions.contains(node)
                    || cupertino_list_tiles.contains(node)
                    || cupertino_sheet_actions.contains(node)
                    || field_clear_buttons.contains(node)
                    || search_clear_buttons.contains(node)
                {
                    dedicated = true;
                    break;
                }
                current = parents.get(node).ok().map(ChildOf::parent);
            }
            if dedicated {
                return;
            }
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onPressed",
                Value::Null,
                "Activate",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    // The text/search clear buttons clear from a crate `PointerClick`
    // observer instead of the `Activate` path every other button uses,
    // so no `Activate` reaches the log for them. Mirror that here: a
    // `PointerClick` landing on (or bubbling up from a child of) a
    // clear-button entity is the widget's `onPressed`; the label comes
    // from the button's a11y meta via `record_semantic`. Keyboard
    // activation of a focused clear button is already covered by the
    // global `Activate` observer above.
    app.add_observer(
        |event: On<PointerClick>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>,
         field_clear_buttons: Query<(), With<Md3TextFieldClearButton>>,
         search_clear_buttons: Query<(), With<Md3SearchClearButton>>| {
            let mut current = Some(event.original_event_target());
            let mut button = None;
            let mut bevy_event = "Md3TextFieldClearButton.PointerClick";
            for _ in 0..8 {
                let Some(entity) = current else { break };
                if field_clear_buttons.contains(entity) {
                    button = Some(entity);
                    break;
                }
                if search_clear_buttons.contains(entity) {
                    button = Some(entity);
                    bevy_event = "Md3SearchClearButton.PointerClick";
                    break;
                }
                current = parents.get(entity).ok().map(ChildOf::parent);
            }
            // The observer runs at every propagation step (icon child,
            // then the button, then ancestors above it); resolving the
            // button from the original target at each step recorded
            // the same click twice. Record only at the button's own
            // propagation step.
            if let Some(button) = button
                && event.entity == button
            {
                record_semantic(
                    &replay,
                    &mut log,
                    button,
                    "onPressed",
                    Value::Null,
                    bevy_event,
                    &a11y,
                    &texts,
                    &children,
                    &parents,
                );
            }
        },
    );
    app.add_observer(
        |event: On<Md3LongPress>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onLongPress",
                Value::Null,
                "Md3LongPress",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3Toggled>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onChanged",
                json!(event.selected),
                "Md3Toggled",
                &a11y,
                &texts,
                &children,
                &parents,
            );
            // Flutter names the same toggle `onSelected` on filter
            // chips; emit both canonical translations (the comparator
            // subsequence-matches, so the extra name is harmless where
            // the scenario only expects one of them).
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onSelected",
                json!(event.selected),
                "Md3Toggled",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3CheckboxChanged>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onChanged",
                checkbox_callback_value(event.state),
                "Md3CheckboxChanged",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3SelectionChanged>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>,
         radio_groups: Query<(), With<Md3RadioGroupState>>,
         dropdowns: Query<(), With<Md3DropdownMenuState>>| {
            // The emitting entity may sit below the owning group/menu
            // (dropdown menu items), so classify by walking up.
            let mut current = Some(event.entity);
            let mut is_radio_group = false;
            let mut is_dropdown = false;
            for _ in 0..8 {
                let Some(node) = current else { break };
                is_radio_group |= radio_groups.contains(node);
                is_dropdown |= dropdowns.contains(node);
                current = parents.get(node).ok().map(ChildOf::parent);
            }
            let Some((name, value)) = selection_callback(is_radio_group, is_dropdown, event.index)
            else {
                return;
            };
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                name,
                value,
                "Md3SelectionChanged",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3MultiSelectionChanged>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onSelected",
                json!(event.indices),
                "Md3MultiSelectionChanged",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3SliderChanged>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onChanged",
                json!(event.value),
                "Md3SliderChanged",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3TextChanged>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onChanged",
                json!(event.value),
                "Md3TextChanged",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3TextSubmitted>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onSubmitted",
                json!(event.value),
                "Md3TextSubmitted",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3Dismissed>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onDismissed",
                json!(format!("{:?}", event.reason)),
                "Md3Dismissed",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3ExpansionChanged>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onExpanded",
                json!(event.expanded),
                "Md3ExpansionChanged",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3DatePicked>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onSelected",
                json!(format!(
                    "{:04}-{:02}-{:02}",
                    event.start.year, event.start.month, event.start.day
                )),
                "Md3DatePicked",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    // Docked `CalendarDatePicker.onDateChanged`: fired by the widget on
    // every day tap / valid typed commit (replaces the former semantic
    // tracker's selection mirror). `Md3DatePicked` above stays the
    // OK-confirm (`onSelected`) event.
    app.add_observer(
        |event: On<Md3DateChanged>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onChanged",
                json!(format!(
                    "{:04}-{:02}-{:02}",
                    event.start.year, event.start.month, event.start.day
                )),
                "Md3DateChanged",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3TimePicked>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onSelected",
                json!(format!("{:02}:{:02}", event.hour, event.minute)),
                "Md3TimePicked",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<GestureActivated>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>,
         cupertino_buttons: Query<(), With<CupertinoButtonState>>,
         cupertino_context_actions: Query<(), With<CupertinoContextMenuAction>>,
         gesture_detectors: Query<(), With<GestureDetectorMarker>>| {
            // Cupertino buttons and context-menu actions translate
            // `GestureActivated` into `CupertinoActivated`, which the
            // Cupertino observers below record; recording the gesture
            // transport here too double-recorded the same press.
            if cupertino_buttons.contains(event.entity)
                || cupertino_context_actions.contains(event.entity)
            {
                return;
            }
            // `GestureDetector` surfaces also receive the
            // bevy_ui_widgets `Activate` transport for the same tap,
            // which the `Activate` observer above records once.
            // (Suppression lives here, not on `Activate`: some
            // detector-marked surfaces — the dropdown trigger — only
            // ever emit `Activate`.)
            if gesture_detectors.contains(event.entity) {
                return;
            }
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onPressed",
                Value::Null,
                "GestureActivated",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<GestureLongPressed>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onLongPress",
                Value::Null,
                "GestureLongPressed",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<GestureDoubleTapped>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onDoubleTap",
                Value::Null,
                "GestureDoubleTapped",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<DismissibleDismissed>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onDismissed",
                json!(dismiss_direction_value(event.direction)),
                "DismissibleDismissed",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<GestureTapCancelled>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onDismissed",
                Value::Null,
                "GestureTapCancelled",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<MouseRegionEntered>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            // A move-away phase records only the departure: an enter
            // of whatever sits under the corner destination is
            // incidental and must not shadow the target's leave
            // (mirrors the interaction tracker's move-away enter
            // suppression in `trackers.rs`).
            if phase_is_move_away(&replay) {
                return;
            }
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onHover",
                json!(true),
                "MouseRegionEntered",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<MouseRegionExited>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         mut tracker: ResMut<InteractionTracker>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            // Departure-teleport suppression, mirroring the
            // interaction tracker's phase-start leave suppression:
            // every phase starts by teleporting the pointer to a
            // corner, so a region already hovered at phase start
            // (the reveal slid it under the stationary pointer)
            // exits before the phase's own gesture runs. Recording
            // that false `onHover` first shadowed the genuine enter
            // in the mouse-region scenario. Only the first exit of
            // a phase-start-hovered region is suppressed, and never
            // in a move-away phase, where the leave is the gesture.
            if !phase_is_move_away(&replay)
                && tracker.phase_start_mouse_regions.remove(&event.entity)
            {
                return;
            }
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onHover",
                json!(false),
                "MouseRegionExited",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3ChipDeleted>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onDeleted",
                Value::Null,
                "Md3ChipDeleted",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3StepTapped>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>,
         steppers: Query<(), With<Md3StepperState>>,
         keys: Query<&ParityKey>| {
            // The event originates on the stepper root (body key); the
            // scenario contract keys it to the outer keyed wrapper
            // around the stepper (see `stepper_callback_entity`).
            let entity = stepper_callback_entity(
                event.entity,
                |node| parents.get(node).ok().map(ChildOf::parent),
                |node| steppers.contains(node),
                |node| keys.get(node).is_ok_and(|key| key.0 != GALLERY_ROOT_KEY),
            );
            record_semantic(
                &replay,
                &mut log,
                entity,
                "onSelected",
                json!(event.index),
                "Md3StepTapped",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    app.add_observer(
        |event: On<Md3PickerCancelled>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.entity,
                "onDismissed",
                Value::Null,
                "Md3PickerCancelled",
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
    // The inline Bevy time picker has no separate dialog surface:
    // activating its display (the "10 : 30" header) is the tap that
    // opens the Flutter `TimePickerDialog`, so translate an activation
    // anywhere inside a time picker into `onExpanded`.
    app.add_observer(
        |event: On<Activate>,
         replay: Res<ReplayState>,
         mut log: ResMut<CallbackLog>,
         a11y: Query<&Md3A11yMeta>,
         texts: Query<&Text>,
         children: Query<&Children>,
         parents: Query<&ChildOf>,
         pickers: Query<(), With<Md3TimePickerState>>| {
            let mut current = Some(event.entity);
            let mut picker = None;
            for _ in 0..8 {
                let Some(entity) = current else { break };
                if pickers.contains(entity) {
                    picker = Some(entity);
                    break;
                }
                current = parents.get(entity).ok().map(ChildOf::parent);
            }
            if let Some(picker) = picker {
                record_semantic(
                    &replay,
                    &mut log,
                    picker,
                    "onExpanded",
                    json!(true),
                    "Activate.TimePicker",
                    &a11y,
                    &texts,
                    &children,
                    &parents,
                );
            }
        },
    );
}

/// Cupertino counterparts of the Material observers above.
///
/// They are always registered: without Cupertino entities no event fires,
/// so the callback log format stays uniform across families.
pub(crate) fn register_cupertino_observers(app: &mut App) {
    // The `name` is the canonical Flutter callback name recorded in the
    // parity log; `bevy_event` keeps the original Bevy type name.
    observe_cupertino::<CupertinoActivated>(app, "onPressed", "CupertinoActivated", |_| {
        Value::Null
    });
    observe_cupertino::<CupertinoSwitchChanged>(
        app,
        "onChanged",
        "CupertinoSwitchChanged",
        |event| json!(event.value),
    );
    observe_cupertino::<CupertinoCheckboxChanged>(
        app,
        "onChanged",
        "CupertinoCheckboxChanged",
        |event| json!(event.value),
    );
    observe_cupertino::<CupertinoRadioChanged>(
        app,
        "onChanged",
        "CupertinoRadioChanged",
        |event| json!(event.value),
    );
    observe_cupertino::<CupertinoSliderChanged>(
        app,
        "onChanged",
        "CupertinoSliderChanged",
        |event| json!(event.value),
    );
    observe_cupertino::<CupertinoSegmentedChanged>(
        app,
        "onChanged",
        "CupertinoSegmentedChanged",
        |event| json!(event.value),
    );
    observe_cupertino::<CupertinoMenuSelected>(
        app,
        "onSelected",
        "CupertinoMenuSelected",
        |event| json!(event.index),
    );
    // Flutter's `CupertinoTabBar.onTap` is the tap callback (the
    // scenario expects `onPressed` with the index as args), unlike
    // MD3 tabs whose selection callback is `onSelected`.
    observe_cupertino::<CupertinoTabChanged>(app, "onPressed", "CupertinoTabChanged", |event| {
        json!(event.index)
    });
    observe_cupertino::<CupertinoExpansionChanged>(
        app,
        "onExpanded",
        "CupertinoExpansionChanged",
        |event| json!(event.expanded),
    );
    observe_cupertino::<CupertinoDialogActionActivated>(
        app,
        "onPressed",
        "CupertinoDialogActionActivated",
        |_| Value::Null,
    );
    observe_cupertino::<CupertinoPickerChanged>(
        app,
        "onSelected",
        "CupertinoPickerChanged",
        |event| json!(event.index),
    );
    observe_cupertino::<CupertinoDateTimeChanged>(
        app,
        "onChanged",
        "CupertinoDateTimeChanged",
        |event| json!(event.timestamp_secs),
    );
    observe_cupertino::<CupertinoTimerChanged>(
        app,
        "onChanged",
        "CupertinoTimerChanged",
        |event| json!(event.duration_secs),
    );
    observe_cupertino::<CupertinoTextChanged>(app, "onChanged", "CupertinoTextChanged", |event| {
        json!(event.text)
    });
    observe_cupertino::<CupertinoSubmitted>(app, "onSubmitted", "CupertinoSubmitted", |_| {
        Value::Null
    });
    observe_cupertino::<CupertinoRefreshTriggered>(
        app,
        "onPressed",
        "CupertinoRefreshTriggered",
        |_| Value::Null,
    );
    observe_cupertino::<CupertinoListTileActivated>(
        app,
        "onPressed",
        "CupertinoListTileActivated",
        |_| Value::Null,
    );
    // The gallery's Flutter `onTap: _noop` completes immediately, so
    // the driver's host completes the tile's pending press at once
    // (WP-11/C47 `CupertinoListTileTapCompleted` contract).
    app.add_observer(
        |event: On<CupertinoListTileActivated>, mut commands: Commands| {
            commands.trigger(CupertinoListTileTapCompleted {
                entity: event.entity,
            });
        },
    );
    observe_cupertino::<CupertinoSheetDismissed>(
        app,
        "onDismissed",
        "CupertinoSheetDismissed",
        |event| json!(format!("{:?}", event.reason)),
    );
}

#[cfg(test)]
mod tests {
    use super::{
        checkbox_callback_value, dismiss_direction_value, selection_callback,
        stepper_callback_entity,
    };
    use bevy::prelude::Entity;
    use bevy_ui_foundation::DismissDirection;
    use bevy_ui_material::core::events::Md3CheckboxValue;
    use serde_json::{Value, json};
    use std::collections::HashMap;

    #[test]
    fn dismiss_direction_values_use_flutter_camel_case() {
        assert_eq!(
            dismiss_direction_value(DismissDirection::EndToStart),
            "endToStart"
        );
        assert_eq!(
            dismiss_direction_value(DismissDirection::StartToEnd),
            "startToEnd"
        );
        assert_eq!(dismiss_direction_value(DismissDirection::Up), "up");
    }

    #[test]
    fn checkbox_values_use_the_flutter_bool_encoding() {
        assert_eq!(
            checkbox_callback_value(Md3CheckboxValue::Checked),
            json!(true)
        );
        assert_eq!(
            checkbox_callback_value(Md3CheckboxValue::Unchecked),
            json!(false)
        );
        // Tristate middle value has no bool form (Flutter null).
        assert_eq!(
            checkbox_callback_value(Md3CheckboxValue::Indeterminate),
            Value::Null
        );
    }

    #[test]
    fn selection_values_follow_the_family_contract() {
        // Radio groups: Flutter `RadioGroup.onChanged` group index.
        assert_eq!(
            selection_callback(true, false, 1),
            Some(("onChanged", json!(1)))
        );
        // Dropdowns: owned by the label tracker, never the index.
        assert_eq!(selection_callback(false, true, 1), None);
        assert_eq!(selection_callback(true, true, 1), None);
        // Everything else keeps the index-valued `onSelected`.
        assert_eq!(
            selection_callback(false, false, 2),
            Some(("onSelected", json!(2)))
        );
    }

    #[test]
    fn stepper_callbacks_attribute_to_the_keyed_wrapper() {
        // Gallery shape (both axes): keyed stage -> stepper root
        // (body key, `Md3StepperState`) -> header. The tap event
        // originates on the root, but the callback must resolve to
        // the stage's outer key.
        let gallery_root = Entity::from_bits(1);
        let stage = Entity::from_bits(2);
        let body = Entity::from_bits(3);
        let header = Entity::from_bits(4);
        let parents: HashMap<Entity, Entity> =
            HashMap::from([(stage, gallery_root), (body, stage), (header, body)]);
        let parent_of = |node: Entity| parents.get(&node).copied();
        let is_root = |node: Entity| node == body;
        let is_wrapper = |node: Entity| node == stage;

        // Event on the root itself attributes to the wrapper.
        assert_eq!(
            stepper_callback_entity(body, parent_of, is_root, is_wrapper),
            stage
        );
        // Event below the root (a header) attributes the same way.
        assert_eq!(
            stepper_callback_entity(header, parent_of, is_root, is_wrapper),
            stage
        );
        // Without a keyed wrapper the event entity is kept, so the
        // body key still resolves (gallery-root-only parents never
        // count as wrappers: the predicate excludes them).
        let no_wrapper = |_: Entity| false;
        assert_eq!(
            stepper_callback_entity(body, parent_of, is_root, no_wrapper),
            body
        );
        // No stepper root in the chain: identity, untouched.
        let no_root = |_: Entity| false;
        assert_eq!(
            stepper_callback_entity(header, parent_of, no_root, is_wrapper),
            header
        );
    }
}

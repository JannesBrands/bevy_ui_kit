//! Modal dialog hosting shared by the date and time pickers (WP-22-7,
//! F-09).
//!
//! One presentation contract for both pickers, mirroring Flutter where
//! `DatePickerDialog` (`date_picker.dart:310,744-756`) and
//! `TimePickerDialog` (`time_picker.dart:2297,2662-2674`) both build a
//! `Dialog` around their content and `showDatePicker`/`showTimePicker`
//! present it through a `DialogRoute` (`dialog.dart:1816`):
//!
//! * A modal presentation (the `Md3DatePickerMode::Modal` family, or a
//!   time picker built with `.modal(true)`) spawns its content surface
//!   inside an [`Md3Dialog`] composed through
//!   [`Md3Dialog::spawn_with_content`].
//! * That wrapper supplies the modal scrim (`ModalDialogBarrier`), the
//!   native `Dialog`/`ModalDialog` pair, the modal `TabGroup` focus
//!   trap, barrier dismissal, Escape (`RequestClose`), and the
//!   entry/exit fade; the picker has no modal engine of its own.
//! * Inline presentations (docked date picker, default time picker)
//!   stay naked surfaces with no scrim, like Flutter's inline
//!   `CalendarDatePicker` (`calendar_date_picker.dart`).
//! * The date and time builders' `spawn` methods always return the
//!   *picker* entity in both presentations. In a
//!   modal presentation the hosting dialog surface is the picker's
//!   ancestor carrying `Md3DialogState` (reachable through the
//!   `ChildOf` chain or the [`Md3PickerDialogHost`] back-reference).
//! * Inside a modal presentation the picker's `OK`/`Cancel` actions
//!   dismiss the hosting dialog ([`DismissReason::Action`]).
//! * A barrier tap or Escape dismisses it with
//!   [`DismissReason::OutsideClick`]/[`DismissReason::Escape`], and the
//!   builders' dismissal observers restore the last confirmed snapshot
//!   and emit `Md3PickerCancelled`, exactly like Flutter popping the
//!   route with `null`.

use crate::components::containment::Md3Dialog;
use crate::core::events::{DismissReason, Md3Dismissed};
use crate::core::layout::Md3EdgeInsets;
use crate::foundations::theme::Md3Theme;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Query};
use bevy::ui::{FlexDirection, Node, UiRect, Val};

/// Back-reference from a modally hosted picker to its dialog surface.
///
/// Inserted by [`spawn_in_picker_dialog`] on the picker root whenever
/// the picker is spawned inside an [`Md3Dialog`] wrapper; inline
/// pickers never carry it. The confirm/cancel handlers read it to
/// dismiss the hosting dialog, and the builders' `Md3Dismissed`
/// observers resolve the reverse direction with [`picker_hosted_by`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3PickerDialogHost {
    /// The hosting dialog surface entity (`Md3DialogState` carrier).
    pub(super) dialog: Entity,
}

/// Dismisses the dialog hosting `picker`, if any, with
/// [`DismissReason::Action`].
///
/// Called by the pickers' confirm/cancel handlers after they have
/// reported the picked/cancelled outcome, mirroring Flutter's
/// `Navigator.pop` in `_handleOk`/`_handleCancel`
/// (`date_picker.dart`, `time_picker.dart:2479-2496`). Inline pickers
/// (no host marker) are left untouched.
pub(super) fn dismiss_picker_dialog(
    commands: &mut Commands,
    hosts: &Query<(Entity, &Md3PickerDialogHost)>,
    picker: Entity,
) {
    if let Ok((_, host)) = hosts.get(picker) {
        let dialog = host.dialog;
        commands.trigger(Md3Dismissed {
            entity: dialog,
            reason: DismissReason::Action,
        });
    }
}

/// Returns the picker hosted by `dialog`, if one is registered.
pub(super) fn picker_hosted_by(
    dialog: Entity,
    hosts: &Query<(Entity, &Md3PickerDialogHost)>,
) -> Option<Entity> {
    hosts
        .iter()
        .find_map(|(picker, host)| (host.dialog == dialog).then_some(picker))
}

/// Spawns `parent`'s child dialog with the picker as its content and
/// returns `(dialog surface, picker)`.
///
/// The dialog is a plain basic [`Md3Dialog`] with a tight `width_dp`
/// and the Flutter picker's `inset` (`Md3EdgeInsets::axes(24, 16)` =
/// `EdgeInsets.symmetric(horizontal: 16, vertical: 24)`,
/// `date_picker.dart:333`, `time_picker.dart:2666-2673`; zero inset
/// for the full-viewport range calendar, `date_picker.dart:1666-1667`).
///
/// `content_padding_dp` pads the picker content inside the surface
/// (the landscape time dialog's 24 dp `Padding`,
/// `time_picker.dart:2674-2675,3791`); zero leaves the picker to pad
/// itself (portrait time and date content carry their own padding).
///
/// `spawn_picker` receives the commands, the entity the picker root
/// must be parented to (the dialog surface, or the padded content
/// container), and the dialog surface entity for viewport patches.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "cohesive modal-host spawn: parent, theme, dialog geometry and the picker spawn closure"
)]
pub(super) fn spawn_in_picker_dialog<F>(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    width_dp: f32,
    inset: Md3EdgeInsets,
    content_padding_dp: f32,
    spawn_picker: F,
) -> (Entity, Entity)
where
    F: FnOnce(&mut Commands, Entity, Entity) -> Entity,
{
    let mut dialog_slot = None;
    let mut picker_slot = None;
    commands.entity(parent).with_children(|child| {
        let dialog = Md3Dialog::new()
            .width(width_dp)
            .inset_padding(inset)
            .spawn_with_content(child, theme, |content, dialog_entity| {
                let picker_parent = if content_padding_dp > 0.0 {
                    content
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            padding: UiRect::all(Val::Px(content_padding_dp)),
                            ..Node::default()
                        })
                        .id()
                } else {
                    dialog_entity
                };
                let picker = spawn_picker(content.commands_mut(), picker_parent, dialog_entity);
                picker_slot = Some(picker);
            });
        dialog_slot = Some(dialog);
    });
    let dialog = dialog_slot.unwrap_or(Entity::PLACEHOLDER);
    let picker = picker_slot.unwrap_or(Entity::PLACEHOLDER);
    if picker != Entity::PLACEHOLDER {
        commands
            .entity(picker)
            .insert(Md3PickerDialogHost { dialog });
    }
    (dialog, picker)
}

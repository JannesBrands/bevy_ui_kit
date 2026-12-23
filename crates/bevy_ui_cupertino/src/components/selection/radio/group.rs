//! Radio group state: `CupertinoRadioGroupState`, the owner marker, the
//! membership tracker, and the lazy group binding run at spawn.

use super::observers::on_cupertino_radio_group_value_change;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::world::World;
use bevy::ui_widgets::RadioGroup as UiRadioGroup;
use bevy_ui_foundation::ControlledSync;

// ── CupertinoRadioGroup ───────────────────────────────────────────────

/// Runtime state of a single-selection radio group, carried by the group
/// owner entity (the spawn parent by default).
///
/// Values must be unique within the group (Bevy's `RadioGroup` documents the
/// same requirement): the group selection is identified by value, so two
/// members sharing a value would both mirror a selection of that value.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CupertinoRadioGroupState {
    /// Currently selected application-defined option value, if any.
    pub selected_value: Option<u32>,
    /// Whether the whole group ignores user activation.
    pub disabled: bool,
}

impl CupertinoRadioGroupState {
    /// Creates a group with no selection.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            selected_value: None,
            disabled: false,
        }
    }

    /// Returns a copy with the selected value set.
    #[must_use]
    pub const fn with_selected_value(mut self, value: Option<u32>) -> Self {
        self.selected_value = value;
        self
    }

    /// Returns a copy with the disabled flag enabled.
    #[must_use]
    pub const fn with_disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Selects `value` and reports whether the selection changed.
    ///
    /// Selecting the already selected value or selecting while disabled is
    /// a no-op. The member carrying `value` mirrors the new selection (and
    /// `Checked` follows) on the next sync pass, without emitting
    /// [`super::CupertinoRadioChanged`].
    pub fn select_value(&mut self, value: u32) -> bool {
        if self.disabled || self.selected_value == Some(value) {
            return false;
        }
        self.selected_value = Some(value);
        true
    }

    /// Clears the selection.
    pub const fn clear(&mut self) {
        self.selected_value = None;
    }

    /// Returns `true` when `value` is the group's selection.
    #[must_use]
    pub const fn is_selected(&self, value: u32) -> bool {
        matches!(self.selected_value, Some(selected) if selected == value)
    }
}

/// Owner of a radio button's [`CupertinoRadioGroupState`].
///
/// Inserted by [`super::CupertinoRadio::spawn`] on every spawned radio: the spawn
/// parent by default, or the entity given to [`super::CupertinoRadio::group`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoRadioGroup(pub Entity);

/// Membership tracker beside the foundation `ControlledSync<Option<u32>>`
/// consensus marker on the group owner.
///
/// [`super::sync_cupertino_radio_bevy_system`] reconciles
/// [`CupertinoRadioGroupState`], the members' `selected` flags, and Bevy's
/// `Checked` presence against the `ControlledSync` marker: whichever side
/// moved away from it is the change source and is copied to the others, so
/// a change is applied exactly once.
///
/// This tracker only remembers which members the previous sync pass saw
/// (new members join at the group selection silently) and whether that
/// first adopting pass has run.
///
/// Presence of this component (inserted by the lazy group binding in
/// `CupertinoRadio::spawn`, together with the `ControlledSync`) opts the
/// owner into the sync and marks the `ValueChange<Entity>` observer as
/// attached.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::components::selection) struct CupertinoRadioGroupTracker {
    /// Member entities seen on the previous sync pass (new members join at
    /// the group selection silently).
    pub(super) members: Vec<Entity>,
    /// Whether the first (adopting) sync pass has run.
    pub(super) initialized: bool,
}

/// Lazily binds the group owner: ensures Bevy's `RadioGroup` and our group
/// state/sync/observer exist.
///
/// Runs as a queued world command after the spawning radio's own commands,
/// so member `Checked` state at spawn is already visible.
///
/// A pre-created `CupertinoRadioGroupState` (host-spawned owner) is kept
/// as-is; a missing one is seeded from the spawning radio's builder
/// selection. Once bound, a later radio spawned `selected` seeds an empty
/// group selection (host builder flags stay authoritative while the group
/// has no selection yet).
pub(super) fn ensure_cupertino_radio_group(
    world: &mut World,
    owner: Entity,
    _radio: Entity,
    value: u32,
    selected: bool,
) {
    let mut agreed: Option<u32> = None;
    {
        let Ok(mut entity) = world.get_entity_mut(owner) else {
            return;
        };
        if entity.contains::<CupertinoRadioGroupTracker>() {
            if !entity.contains::<UiRadioGroup>() {
                entity.insert(UiRadioGroup);
            }
            let needs_seed = selected
                && entity
                    .get::<CupertinoRadioGroupState>()
                    .is_none_or(|group| group.selected_value.is_none());
            if needs_seed {
                if entity.contains::<CupertinoRadioGroupState>() {
                    if let Some(mut group) = entity.get_mut::<CupertinoRadioGroupState>() {
                        group.selected_value = Some(value);
                    }
                } else {
                    entity.insert(CupertinoRadioGroupState::new().with_selected_value(Some(value)));
                }
                if let Some(mut sync) = entity.get_mut::<ControlledSync<Option<u32>>>() {
                    sync.adopt(Some(value));
                }
            }
            return;
        }
        if !entity.contains::<UiRadioGroup>() {
            entity.insert(UiRadioGroup);
        }
        if !entity.contains::<CupertinoRadioGroupState>() {
            entity.insert(
                CupertinoRadioGroupState::new().with_selected_value(selected.then_some(value)),
            );
        }
        if let Some(group) = entity.get::<CupertinoRadioGroupState>() {
            agreed = group.selected_value;
        }
        let controlled_sync = ControlledSync::adopted(agreed);
        entity.insert((
            CupertinoRadioGroupTracker {
                members: Vec::new(),
                initialized: false,
            },
            controlled_sync,
        ));
        entity.observe(on_cupertino_radio_group_value_change);
        // No tab stop on the owner (Flutter's `_SkipUnselectedRadioPolicy`,
        // `radio_group.dart:349-391`): sequential focus lands on the
        // selected (else first enabled) member, whose roving
        // `TabIndex(0)` the sync system maintains.
    }
    // The consensus marker was adopted from the group state above; the
    // first sync pass re-adopts the (possibly just-seeded) group truth
    // after joining new members, so no checked-member scan is needed here.
}

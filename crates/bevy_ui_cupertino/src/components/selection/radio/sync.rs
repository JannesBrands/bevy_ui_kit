//! Radio sync and step systems: the three-way reconciliation of group
//! state, member flags, and Bevy's `Checked`, plus the animation step.

use super::super::shared::{
    CupertinoControlPart, PartVisuals, advance_and_paint, find_control_part, reduced_motion_scoped,
    step_context, sync_accessibility_disabled, sync_disabled_surface, sync_part_halo,
};
use super::group::{CupertinoRadioGroup, CupertinoRadioGroupState, CupertinoRadioGroupTracker};
use super::paint::paint_radio;
use super::state::{CupertinoRadioChanged, CupertinoRadioState, RadioMember};
use crate::foundation::{UiMotionConfig, UiOpacity};
use crate::foundations::colors::CupertinoThemeScope;
use crate::foundations::theme::{CupertinoFocusHalo, CupertinoFocusHaloColor, CupertinoThemeData};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::time::Time;
use bevy::ui::{Checked, InteractionDisabled};
use bevy::ui_widgets::RadioButton as UiRadioButton;
use bevy_ui_foundation::{ControlledSync, SemanticsProperties, reconcile};

/// Reconciles group state, member `selected` flags, and Bevy's `Checked` presence for every
/// radio group.
///
/// The `ControlledSync<Option<u32>>` marker holds the last agreed selection: whichever side
/// moved away from it is the change source and is copied to the others, applied exactly once.
///
/// The member side is first projected onto the group value (group write wins over a member
/// write, mirroring the previous three-way precedence), then [`reconcile`] decides the
/// Bevy↔group consensus with native priority.
///
/// This covers the paths the observers cannot see. A host writing a member via `set_selected`
/// (or a direct `selected` field write) moves the group and deselects the siblings; a
/// `CupertinoRadioGroupState::select_value` write moves the members; and a host
/// inserting/removing `Checked` directly moves both (repainted and emitted, like any other
/// Bevy-originated change).
///
/// If both sides moved in the same frame to disagreeing values, `Checked` wins (it is the
/// widget truth when the plugin is active).
///
/// Members first seen on this pass join at the group selection silently; a builder-`selected`
/// member adopts an empty group.
///
/// Disabled groups are frozen in both directions (the marker stays stale, so pending
/// divergence applies once re-enabled, Bevy side first).
///
/// Also syncs the runtime focus surface: the single `TabIndex(0)` tab stop rides the winner
/// member (the selected enabled member, else the first enabled one; Flutter's
/// `_SkipUnselectedRadioPolicy`, `radio_group.dart:349-391`).
///
/// The owner's auto `TabIndex(0)` is removed, and every other enabled member keeps
/// the roving `TabIndex(-1)` + halo (present iff the member is enabled).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive three-way group reconciliation (checked/group/member precedence)"
)]
pub(in crate::components::selection) fn sync_cupertino_radio_bevy_system(
    mut groups: Query<(
        Entity,
        &mut CupertinoRadioGroupState,
        &mut ControlledSync<Option<u32>>,
        &mut CupertinoRadioGroupTracker,
        Option<&TabIndex>,
    )>,
    mut radios: Query<(
        Entity,
        &mut CupertinoRadioState,
        &Children,
        Option<&CupertinoRadioGroup>,
        Has<Checked>,
        Has<UiRadioButton>,
        Option<&TabIndex>,
        Has<InteractionDisabled>,
        Option<&UiOpacity>,
        Option<&mut SemanticsProperties>,
    )>,
    mut parts: Query<PartVisuals<'_>>,
    part_kinds: Query<&CupertinoControlPart>,
    part_halos: Query<(Option<&CupertinoFocusHaloColor>, Has<CupertinoFocusHalo>)>,
    mut commands: Commands,
    // Reused scratch buffers: this system runs every frame, so the
    // per-frame snapshot / per-group member lists / new-member list and the
    // `tracker.members` replacement must clear and refill instead of
    // allocating fresh `Vec`s. Capacity survives across frames/groups.
    mut snapshot: Local<Vec<(Entity, RadioMember)>>,
    mut members: Local<Vec<RadioMember>>,
    mut new_members: Local<Vec<RadioMember>>,
) {
    // Owned snapshots first: applying a selection mutates members through
    // `get_mut`, which cannot overlap the iteration that reads them.
    snapshot.clear();
    snapshot.extend(radios.iter_mut().filter_map(
        |(
            entity,
            state,
            children,
            marker,
            checked,
            ui_radio_button,
            tab_index,
            has_interaction_disabled,
            opacity,
            _,
        )| {
            marker.map(|marker| {
                // CUP-21: the halo carrier is the ring part, so the
                // snapshot resolves it (and its marker/basis) here.
                let ring =
                    find_control_part(children, CupertinoControlPart::RadioRing, &part_kinds);
                let (has_halo, halo_basis) = ring
                    .and_then(|ring| part_halos.get(ring).ok())
                    .map_or((false, None), |(basis, has)| (has, basis.copied()));
                (
                    marker.0,
                    RadioMember {
                        entity,
                        value: state.value,
                        selected: state.selected,
                        disabled: state.disabled,
                        checked,
                        ui_radio_button,
                        tab_index: tab_index.copied(),
                        active_color: state.active_color,
                        ring,
                        has_halo,
                        halo_basis,
                        has_interaction_disabled,
                        opacity: opacity.map(|opacity| opacity.0),
                    },
                )
            })
        },
    ));

    for (owner, mut group, mut controlled_sync, mut tracker, owner_tab) in &mut groups {
        members.clear();
        members.extend(
            snapshot
                .iter()
                .filter(|(member_owner, _)| *member_owner == owner)
                .map(|(_, member)| *member),
        );
        if members.is_empty() {
            continue;
        }
        // No tab stop on the owner: sequential focus lands on the
        // winner member (below). A host-authored non-zero owner index
        // is left alone; the auto `TabIndex(0)` of earlier spawns is
        // retired.
        if matches!(owner_tab, Some(TabIndex(0))) {
            commands.entity(owner).remove::<TabIndex>();
        }
        // The one tab stop: the selected enabled member (group value,
        // else a member flag already moved), else the first enabled
        // member — Flutter's skip-unselected traversal policy. A
        // disabled group has no stop at all.
        let tab_stop_entity = if group.disabled {
            None
        } else {
            members
                .iter()
                .filter(|member| member.ui_radio_button && !member.disabled)
                .find(|member| group.selected_value == Some(member.value))
                .or_else(|| {
                    members.iter().find(|member| {
                        member.ui_radio_button && !member.disabled && member.selected
                    })
                })
                .or_else(|| {
                    members
                        .iter()
                        .find(|member| member.ui_radio_button && !member.disabled)
                })
                .map(|member| member.entity)
        };
        // Member focus surface (roving): the tab-stop member is `0`,
        // other enabled spawned members are `-1` tab stops with a
        // halo, disabled members have neither. This is where a
        // runtime `disabled` flip post-spawn takes effect.
        for member in &members {
            // Runtime disabled surface + accessibility flag follow the
            // member state in both directions (the tab stop/halo below is
            // presence-gated on Bevy's `RadioButton`). Disabled colours
            // paint explicitly (`radio_paint`), so no opacity dim here.
            let opacity_snapshot = member.opacity.map(UiOpacity);
            let surface_changed = sync_disabled_surface(
                &mut commands,
                member.entity,
                member.disabled,
                member.has_interaction_disabled,
                opacity_snapshot.as_ref(),
                false,
            );
            if let Ok((_, state, children, _, _, _, _, _, _, mut accessibility)) =
                radios.get_mut(member.entity)
            {
                if let Some(node) = accessibility.as_mut() {
                    sync_accessibility_disabled(node, state.disabled);
                    // Mirror the reconciled selection onto the
                    // properties' toggled state (WP-5/A-07: the
                    // foundation sync is the single node writer).
                    let toggled = accesskit::Toggled::from(state.selected);
                    if node.checked != Some(toggled) {
                        node.checked = Some(toggled);
                    }
                }
                if surface_changed {
                    paint_radio(children, &state, &mut parts);
                }
            }
            if !member.ui_radio_button {
                continue;
            }
            if member.disabled {
                if member.tab_index.is_some() {
                    commands.entity(member.entity).remove::<TabIndex>();
                }
            } else {
                let want = if tab_stop_entity == Some(member.entity) {
                    0
                } else {
                    -1
                };
                if member.tab_index != Some(TabIndex(want)) {
                    commands.entity(member.entity).insert(TabIndex(want));
                }
            }
            // CUP-21: the halo marker toggles on the ring part, and
            // its basis follows runtime `active_color` writes.
            if let Some(ring) = member.ring {
                let _ = sync_part_halo(&mut commands, ring, !member.disabled, member.has_halo);
                if member.halo_basis != Some(CupertinoFocusHaloColor(member.active_color)) {
                    commands
                        .entity(ring)
                        .insert(CupertinoFocusHaloColor(member.active_color));
                }
            }
        }

        if group.disabled {
            continue;
        }

        let winner_value = group.selected_value;
        // New members join at the group selection silently. A new member
        // spawned `selected` while the group has no selection yet adopts
        // the group (builder flags seed an empty group, as at spawn).
        new_members.clear();
        new_members.extend(
            members
                .iter()
                .copied()
                .filter(|member| !tracker.members.contains(&member.entity)),
        );
        let mut seed_value = winner_value;
        for member in &new_members {
            if seed_value.is_none() && member.selected {
                seed_value = Some(member.value);
            }
        }
        if seed_value != winner_value {
            group.selected_value = seed_value;
        }
        // Applies one member's selection (state + paint + `Checked`
        // projection); shared by the seeding pass below and the winner
        // pass further down.
        let mut apply_member = |entity: Entity, should_select: bool| {
            if let Ok((_, mut state, children, ..)) = radios.get_mut(entity)
                && state.set_selected(should_select)
            {
                paint_radio(children, &state, &mut parts);
            }
            if should_select {
                commands.entity(entity).insert(Checked);
            } else {
                commands.entity(entity).remove::<Checked>();
            }
        };
        for member in &new_members {
            let should_select = seed_value == Some(member.value);
            apply_member(member.entity, should_select);
        }
        tracker.members.clear();
        tracker
            .members
            .extend(members.iter().map(|member| member.entity));
        if !tracker.initialized {
            // First pass adopts the (possibly just-seeded) group truth
            // without emitting: spawn is not a change.
            tracker.initialized = true;
            controlled_sync.adopt(group.selected_value);
            continue;
        }
        if !new_members.is_empty() {
            // Joining members were applied above; leave the marker at the
            // group truth so the divergence checks below stay quiet.
            controlled_sync.adopt(group.selected_value);
        }

        // Bevy side projected onto the group value space: the (enabled)
        // checked member's value, or `None` when no member is checked.
        let last_agreed = controlled_sync.last_agreed().copied().flatten();
        let checked_entity = members
            .iter()
            .find(|member| member.checked && !member.disabled)
            .or_else(|| {
                members
                    .iter()
                    .find(|member| member.checked && Some(member.value) == last_agreed)
            })
            .map(|member| member.entity);
        let native_value = checked_entity.and_then(|entity| {
            members
                .iter()
                .find(|member| member.entity == entity)
                .map(|member| member.value)
        });
        let native_changed = native_value != last_agreed;
        let group_changed = group.selected_value != last_agreed;
        // Member side moved when a member is selected that is not the agreed
        // selection (programmatic `set_selected(true)`), or when the agreed
        // member was deselected (`set_selected(false)`).
        let intruder = members
            .iter()
            .find(|member| member.selected && Some(member.value) != last_agreed);
        let member_selected = intruder.or_else(|| {
            if last_agreed.is_some() && !members.iter().any(|member| member.selected) {
                None
            } else {
                members.iter().find(|member| member.selected)
            }
        });
        let member_changed = intruder.is_some()
            || (last_agreed.is_some() && !members.iter().any(|member| member.selected));
        if !native_changed && !group_changed && !member_changed {
            continue;
        }
        // Own side projected onto the group value, preserving the previous
        // three-way precedence below the native side: a group write wins
        // over a member write; a member write is used only when neither
        // the group nor (per `reconcile`) the native side moved.
        let own_value = if group_changed {
            group.selected_value
        } else if member_changed {
            member_selected.map(|member| member.value)
        } else {
            group.selected_value
        };
        let previous_own = own_value;
        let outcome = reconcile(Some(&native_value), &own_value, &mut controlled_sync);
        let winner_val = *outcome.value();
        let winner_entity = winner_val.and_then(|value| {
            members
                .iter()
                .find(|member| member.value == value)
                .map(|member| member.entity)
        });
        for member in &members {
            apply_member(member.entity, winner_entity == Some(member.entity));
        }
        group.selected_value = winner_val;
        // The marker already adopted the winner in `reconcile`. Emit only
        // on a Bevy-led real change (outcome differs from the previous
        // own projection; both sides pulling to the same value reports
        // `Native` but emits nothing).
        if outcome.is_native()
            && winner_val != previous_own
            && let (Some(entity), Some(value)) = (winner_entity, winner_val)
        {
            commands.trigger(CupertinoRadioChanged { entity, value });
        }
    }
}

/// Advances radio selection animations.
pub(in crate::components::selection) fn step_cupertino_radio_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut radios: Query<(Entity, &mut CupertinoRadioState, &Children)>,
    mut parts: Query<PartVisuals<'_>>,
) {
    let Some((dt, _global_reduced_motion)) =
        step_context(time.as_deref(), theme.as_deref(), motion.as_deref())
    else {
        return;
    };
    let theme_ref = theme.as_deref();
    let motion_ref = motion.as_deref();
    // The pressed overlay keys on the theme's raw brightness field
    // (Flutter); resolve it per entity from the nearest theme scope
    // (else the global theme) so a scoped subtree keeps its own
    // overlay across runtime theme changes.
    for (entity, mut state, children) in &mut radios {
        let fields =
            super::super::shared::scoped_theme_fields(entity, theme_ref, &scopes, &parents);
        let expected = super::super::shared::pressed_overlay_color(fields.brightness);
        if state.pressed_overlay_color != expected {
            state.pressed_overlay_color = expected;
            paint_radio(children, &state, &mut parts);
        }
    }
    advance_and_paint(
        &mut radios,
        &mut parts,
        dt,
        |entity| reduced_motion_scoped(entity, theme_ref, motion_ref, &scopes, &parents),
        paint_radio,
    );
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "inline tests assert on entities/components that must exist after spawn"
    )]
    use super::*;
    use crate::components::selection::test_support::test_app;
    use crate::foundations::theme::CupertinoThemeData;
    use crate::{
        CupertinoRadio, CupertinoRadioChanged, CupertinoRadioGroupState, CupertinoRadioState,
    };
    use bevy::app::App;
    use bevy::ecs::observer::On;
    use bevy::ui::Node;
    use std::sync::{Arc, Mutex};

    /// Spawns a two-member group (`10`, `20`) under a fresh owner, with
    /// the `selected` / `disabled` values flagged on their member.
    fn spawn_group(
        app: &mut App,
        selected: Option<u32>,
        disabled: Option<u32>,
    ) -> (Entity, Vec<Entity>) {
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let owner = commands
            .spawn(Node {
                flex_direction: bevy::ui::FlexDirection::Row,
                ..Node::default()
            })
            .id();
        commands.entity(owner).insert(ChildOf(parent));
        let members = [10, 20]
            .iter()
            .map(|value| {
                let mut radio = CupertinoRadio::new(*value).selected(selected == Some(*value));
                if disabled == Some(*value) {
                    radio = radio.disabled();
                }
                radio.spawn(&mut commands, owner, &theme)
            })
            .collect();
        app.world_mut().flush();
        (owner, members)
    }

    /// Observes [`CupertinoRadioChanged`] on `entity` and returns the
    /// shared collector.
    fn collect_changed(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<CupertinoRadioChanged>>> {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        app.world_mut()
            .entity_mut(entity)
            .observe(move |event: On<CupertinoRadioChanged>| {
                if let Ok(mut collected) = sink.lock() {
                    collected.push(*event);
                }
            });
        events
    }

    /// Copies the collected events out of the shared sink.
    fn collected(events: &Arc<Mutex<Vec<CupertinoRadioChanged>>>) -> Vec<CupertinoRadioChanged> {
        events
            .lock()
            .map_or_else(|_| Vec::new(), |collected| collected.clone())
    }

    /// Group selection read back from the owner state.
    fn group_selected(app: &App, owner: Entity) -> Option<u32> {
        app.world()
            .entity(owner)
            .get::<CupertinoRadioGroupState>()
            .expect("group state")
            .selected_value
    }

    /// Selected flags of `members` in order.
    fn selected_flags(app: &App, members: &[Entity]) -> Vec<bool> {
        members
            .iter()
            .map(|entity| {
                app.world()
                    .get::<CupertinoRadioState>(*entity)
                    .is_some_and(|state| state.selected)
            })
            .collect()
    }

    #[test]
    fn selected_and_disabled_radio_keeps_its_selection() {
        // A member spawned `selected(true).disabled()` into an enabled
        // group adopts the group on the first pass; later passes must
        // not read its `Checked` (filtered out as disabled) as a
        // native-led deselection.
        let mut app = test_app();
        let (owner, members) = spawn_group(&mut app, Some(10), Some(10));
        let first_events = collect_changed(&mut app, members[0]);
        let second_events = collect_changed(&mut app, members[1]);

        app.update();
        app.update();
        app.update();

        assert_eq!(selected_flags(&app, &members), vec![true, false]);
        assert_eq!(group_selected(&app, owner), Some(10));
        assert!(app.world().entity(members[0]).contains::<Checked>());
        assert!(!app.world().entity(members[1]).contains::<Checked>());
        assert_eq!(collected(&first_events), [] as [CupertinoRadioChanged; 0]);
        assert_eq!(collected(&second_events), [] as [CupertinoRadioChanged; 0]);
    }

    #[test]
    fn disabling_a_selected_radio_at_runtime_preserves_its_selection() {
        let mut app = test_app();
        let (owner, members) = spawn_group(&mut app, Some(10), None);
        app.update();
        let first_events = collect_changed(&mut app, members[0]);
        let second_events = collect_changed(&mut app, members[1]);

        if let Some(mut state) = app.world_mut().get_mut::<CupertinoRadioState>(members[0]) {
            state.disabled = true;
        }
        app.update();
        app.update();

        assert_eq!(selected_flags(&app, &members), vec![true, false]);
        assert_eq!(group_selected(&app, owner), Some(10));
        assert!(app.world().entity(members[0]).contains::<Checked>());
        assert_eq!(collected(&first_events), [] as [CupertinoRadioChanged; 0]);
        assert_eq!(collected(&second_events), [] as [CupertinoRadioChanged; 0]);
    }

    #[test]
    fn checked_on_an_unselected_disabled_radio_does_not_select_it() {
        // The `last_agreed` fallback only preserves an already-agreed
        // selection: a disabled member that was never agreed must not
        // become selected via a stray `Checked`.
        let mut app = test_app();
        let (owner, members) = spawn_group(&mut app, None, Some(20));
        app.update();
        let first_events = collect_changed(&mut app, members[0]);
        let second_events = collect_changed(&mut app, members[1]);

        app.world_mut().entity_mut(members[1]).insert(Checked);
        app.update();
        app.update();

        assert_eq!(selected_flags(&app, &members), vec![false, false]);
        assert_eq!(group_selected(&app, owner), None);
        assert_eq!(collected(&first_events), [] as [CupertinoRadioChanged; 0]);
        assert_eq!(collected(&second_events), [] as [CupertinoRadioChanged; 0]);
    }
}

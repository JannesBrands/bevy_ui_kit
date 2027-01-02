//! Applies a [`Md3StepState`](super::Md3StepState) an app changed in
//! [`Md3StepperSteps`]: Flutter rebuilds the step from its new `Step`.

use super::state::Md3StepperSteps;
use super::transition::Md3StepOwner;
use super::widgets::{Md3StepDimmedLabel, Md3StepMarker, Md3StepText, spawn_step_marker};
use crate::components::containment::Md3StepHeader;
use crate::core::a11y::{Md3A11yMeta, Md3FocusRing};
use crate::core::states::Md3Disabled;
use crate::foundations::state_layer::{DISABLED_CONTENT_OPACITY, disabled_color};
use crate::foundations::theme::{Md3Theme, ThemeTextColor};
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands, Children};
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::text::TextColor;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Button;

/// Spawns the marker of a changed step again, re-inks its header lines and
/// enables or disables its header.
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by Md3ContainmentPlugin through the stepper module's pub(crate) re-export"
)]
pub(crate) fn sync_md3_stepper_step_states_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    steppers: Query<Ref<Md3StepperSteps>>,
    markers: Query<(Entity, &Md3StepMarker, &ChildOf)>,
    children: Query<&Children>,
    mut texts: Query<(Entity, &Md3StepText, &mut TextColor)>,
    mut headers: Query<(
        Entity,
        &Md3StepHeader,
        &Md3StepOwner,
        &mut Md3A11yMeta,
        Has<Button>,
    )>,
) {
    let fallback_theme = Md3Theme::default();
    let theme = theme.as_deref().unwrap_or(&fallback_theme);
    let state_of = |owner: Entity, index: usize| {
        let steps = steppers.get(owner).ok()?;
        let status = steps.0.get(index).copied()?;
        steps.is_changed().then_some(status)
    };

    for (entity, marker, parent) in &markers {
        let Some(status) = state_of(marker.owner, marker.index) else {
            continue;
        };
        if status.state == marker.step.state {
            continue;
        }
        let parent = parent.parent();
        let Some(position) = children
            .get(parent)
            .ok()
            .and_then(|kids| kids.iter().position(|kid| *kid == entity))
        else {
            continue;
        };
        let mut step = marker.step.clone();
        step.state = status.state;
        let mut spawned = None;
        commands
            .entity(parent)
            .with_children(|column: &mut ChildSpawnerCommands<'_>| {
                spawned = Some(spawn_step_marker(
                    column,
                    theme,
                    marker.owner,
                    marker.index,
                    &step,
                    status.active,
                    marker.margin,
                    marker.size_dp.0,
                    marker.size_dp.1,
                ));
            });
        commands.entity(entity).despawn();
        if let Some(spawned) = spawned {
            commands
                .entity(parent)
                .insert_children(position, &[spawned]);
        }

        let scheme = theme.color_scheme();
        for (text, line, mut color) in &mut texts {
            if line.owner != marker.owner || line.index != marker.index {
                continue;
            }
            let token = line.role.token(step.style, step.state);
            if step.state.is_disabled() {
                color.0 = disabled_color(&scheme, DISABLED_CONTENT_OPACITY);
                commands
                    .entity(text)
                    .remove::<ThemeTextColor>()
                    .insert(Md3StepDimmedLabel);
            } else {
                color.0 = scheme.color(token);
                commands
                    .entity(text)
                    .remove::<Md3StepDimmedLabel>()
                    .insert(ThemeTextColor::new(token));
            }
        }

        for (header, index, owner, mut meta, tappable) in &mut headers {
            if owner.0 != marker.owner || index.0 != marker.index {
                continue;
            }
            let disabled = step.state.is_disabled();
            meta.disabled = disabled;
            let mut header = commands.entity(header);
            if disabled {
                header.insert((Md3Disabled, InteractionDisabled));
                header.remove::<(TabIndex, Md3FocusRing)>();
            } else {
                header.remove::<(Md3Disabled, InteractionDisabled)>();
                if tappable {
                    header.insert((TabIndex(0), Md3FocusRing::new()));
                }
            }
        }
    }
}

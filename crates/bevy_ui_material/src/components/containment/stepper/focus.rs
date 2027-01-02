//! Keeps collapsed step bodies out of reach (#413).
//!
//! Flutter's `AnimatedCrossFade` wraps its hidden child in `ExcludeFocus`
//! and the horizontal panels are `Visibility` children, so the controls and
//! content of an inactive step cannot be focused.

use super::state::{Md3StepContent, Md3StepperState};
use super::transition::Md3StepOwner;
use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Has;
use bevy::ecs::system::{Commands, Query};
use bevy::ui::{Node, Val};
use bevy_ui_foundation::FocusExcluded;

/// Excludes every inactive body from focus as soon as the step changes,
/// and hides it once it has collapsed, which also takes it out of the tab
/// order.
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by Md3ContainmentPlugin through the stepper module's pub(crate) re-export"
)]
pub(crate) fn sync_md3_stepper_body_focus_system(
    mut commands: Commands,
    steppers: Query<&Md3StepperState>,
    mut bodies: Query<(
        Entity,
        &Md3StepContent,
        &Md3StepOwner,
        &Node,
        &mut Visibility,
        Has<FocusExcluded>,
    )>,
) {
    for (body, content, owner, node, mut visibility, excluded) in &mut bodies {
        let Ok(state) = steppers.get(owner.0) else {
            continue;
        };
        let inactive = !state.is_current(content.0);
        if inactive != excluded {
            if inactive {
                commands.entity(body).insert(FocusExcluded);
            } else {
                commands.entity(body).remove::<FocusExcluded>();
            }
        }
        let wanted = if inactive && node.height == Val::Px(0.0) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
}

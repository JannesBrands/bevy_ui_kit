//! Flutter's press deadline (#397).
//!
//! A tap recognizer that shares the arena reports `onTapDown`, and with it
//! the splash and the pressed look, only after `kPressTimeout`
//! (`gestures/tap.dart`, `deadline`) or at the release, whichever comes
//! first. Alone in the arena it wins at pointer-down. For a finger or a pen
//! the kit's competitors are the long press of a tooltip or of the surface
//! itself ([`Md3LongPressable`]), a dismissible row, and the drag of a
//! scroll view that accepts one. Tooltips and scroll views do not listen to
//! the mouse (`raw_tooltip.dart` `_handlePointerDown`,
//! `ScrollBehavior.dragDevices`).

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Or, With};
use bevy::ecs::system::{Commands, Query, Res, SystemParam};
use bevy::time::Time;
use bevy::ui::Pressed;
use bevy_ui_foundation::{DismissDirection, DismissibleState, MAX_ANCESTOR_WALK, ScrollViewState};

use super::observers::SplashStarter;
use crate::components::communication::Md3TooltipState;
use crate::components::navigation::destinations::Md3NavigationBarTooltip;
use crate::core::interaction::{Md3LongPress, Md3LongPressable};

/// Flutter's `kPressTimeout`.
const PRESS_TIMEOUT_SECS: f32 = 0.1;

/// The held-back press of an ink surface.
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts about one pointer press, each read on its own"
)]
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct Md3PressDeadline {
    /// The current pointer press has a competitor.
    pub(crate) armed: bool,
    /// The surface is pressed, but neither splash nor pressed look started.
    pub waiting: bool,
    /// Seconds the press has waited.
    pub(crate) elapsed_secs: f32,
    /// A long press competes: once it wins, the press ends without a tap.
    pub(crate) long_press: bool,
    /// The long press won: the finger is still down, the press is over.
    pub lost: bool,
}

/// Finds what competes with a surface for a finger.
#[derive(SystemParam)]
pub struct PressCompetitors<'w, 's> {
    tooltips: Query<'w, 's, (), Or<(With<Md3TooltipState>, With<Md3NavigationBarTooltip>)>>,
    long_presses: Query<'w, 's, (), With<Md3LongPressable>>,
    dismissibles: Query<'w, 's, &'static DismissibleState>,
    scrolls: Query<'w, 's, &'static ScrollViewState>,
    children: Query<'w, 's, &'static Children>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl PressCompetitors<'_, '_> {
    /// Whether a long press competes for this pointer: the surface's own,
    /// or for a finger that of a tooltip around it.
    pub(super) fn long_press(&self, entity: Entity, touch: bool) -> bool {
        self.long_presses.contains(entity)
            || (touch
                && self
                    .lineage(entity)
                    .any(|current| self.has_tooltip(current)))
    }

    fn lineage(&self, entity: Entity) -> impl Iterator<Item = Entity> {
        std::iter::successors(Some(entity), |current| {
            self.parents.get(*current).ok().map(ChildOf::parent)
        })
        .take(MAX_ANCESTOR_WALK)
    }

    pub(super) fn any(&self, entity: Entity) -> bool {
        if self.long_presses.contains(entity) {
            return true;
        }
        self.lineage(entity).any(|current| {
            self.has_tooltip(current)
                || self
                    .dismissibles
                    .get(current)
                    .is_ok_and(|row| row.direction != DismissDirection::None)
                || (current != entity && self.drags(current))
        })
    }

    /// `Md3Tooltip::spawn` puts the tooltip's state on a child of its
    /// trigger; the navigation bar keeps it on the destination itself.
    fn has_tooltip(&self, entity: Entity) -> bool {
        self.tooltips.contains(entity)
            || self
                .children
                .get(entity)
                .is_ok_and(|children| children.iter().any(|child| self.tooltips.contains(*child)))
    }

    /// Whether the scroll view at `entity` takes a drag
    /// (`ScrollPhysics.shouldAcceptUserOffset`).
    fn drags(&self, entity: Entity) -> bool {
        self.scrolls
            .get(entity)
            .is_ok_and(|scroll| scroll.always_scrollable || scroll.max_offset().max_element() > 0.0)
    }
}

/// Ends a press whose competing long press won, as Flutter's arena does:
/// the highlight fades and the release is no tap.
pub fn on_md3_press_lost_to_long_press(
    press: On<Md3LongPress>,
    mut deadlines: Query<&mut Md3PressDeadline>,
    mut commands: Commands,
) {
    if let Ok(mut deadline) = deadlines.get_mut(press.entity)
        && deadline.long_press
    {
        deadline.lost = true;
        commands.entity(press.entity).try_remove::<Pressed>();
    }
}

/// Starts the presses whose deadline has passed.
pub fn advance_md3_press_deadlines_system(
    time: Option<Res<Time>>,
    mut deadlines: Query<(Entity, &mut Md3PressDeadline), With<Pressed>>,
    mut starter: SplashStarter,
) {
    let delta = time.map_or(0.0, |time| time.delta_secs());
    for (entity, mut deadline) in &mut deadlines {
        if !deadline.waiting {
            continue;
        }
        deadline.elapsed_secs += delta;
        if deadline.elapsed_secs >= PRESS_TIMEOUT_SECS {
            deadline.waiting = false;
            starter.start(entity);
        }
    }
}

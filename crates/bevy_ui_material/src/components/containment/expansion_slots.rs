//! Host entity slots for expansion tiles (SURF-01).
//!
//! Split out of `expansion.rs` for the LOC limit. It holds the
//! [`Md3ExpansionTile::leading_entity`] /
//! [`Md3ExpansionTile::trailing_entity`] builders, the slot-resolution
//! plan the header spawn consumes, and the spawn-time reparenting of
//! host subtrees into the header row.
//!
//! Flutter's `leading`/`trailing` are arbitrary widgets
//! (`expansion_tile.dart:169,222`); the crate's string slots remain the
//! default when no entity is supplied.

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;

use super::expansion::Md3ExpansionTile;

/// Effective header slots after entity-slot resolution (SURF-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the four independent spawn decisions mirror the tile builder options"
)]
pub(super) struct ExpansionSlotPlan {
    /// Spawn the rotating chevron in the leading position.
    pub(super) icon_leading: bool,
    /// Spawn the trailing chevron (when not leading).
    pub(super) show_trailing_icon: bool,
    /// Spawn the string `leading` text.
    pub(super) use_leading_text: bool,
    /// Spawn the string `trailing_glyph` on whichever chevron shows.
    pub(super) use_trailing_glyph: bool,
}

/// Resolves which default header slots survive entity slots (SURF-01):
/// a leading entity wins over leading text and, with `icon_leading`,
/// over the chevron; a trailing entity wins over the trailing glyph
/// and chevron. Mirrors Flutter's `leading ?? leadingIcon` /
/// `trailing ?? trailingIcon` (`expansion_tile.dart:657-662`).
#[must_use]
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "mirrors the tile's independent icon/string slot options"
)]
pub(super) const fn expansion_slot_plan(
    icon_leading: bool,
    show_trailing_icon: bool,
    has_leading_entity: bool,
    has_trailing_entity: bool,
) -> ExpansionSlotPlan {
    ExpansionSlotPlan {
        icon_leading: icon_leading && !has_leading_entity,
        show_trailing_icon: show_trailing_icon
            && !has_trailing_entity
            && !(icon_leading && has_leading_entity),
        use_leading_text: !has_leading_entity,
        use_trailing_glyph: !has_trailing_entity && (!icon_leading || !has_leading_entity),
    }
}

/// Reparents host slot subtrees into the header row (SURF-01): leading
/// first, trailing last.
///
/// `insert_children` sets `ChildOf` and detaches any previous parent.
/// The entities are direct header children, so header-builder rebuilds
/// (label column only) and chevron painting (keyed on
/// `Md3ExpansionTileParts::icon`, suppressed in these slots) never
/// overwrite them.
pub(super) fn reparent_expansion_slots(
    child: &mut ChildSpawnerCommands<'_>,
    header: Entity,
    leading_entity: Option<Entity>,
    trailing_entity: Option<Entity>,
    plan: ExpansionSlotPlan,
    has_leading_text: bool,
) {
    let header_slots = usize::from(plan.icon_leading || has_leading_text)
        + 1
        + usize::from(plan.show_trailing_icon && !plan.icon_leading);
    if let Some(entity) = trailing_entity {
        child
            .commands()
            .entity(header)
            .insert_children(header_slots, &[entity]);
    }
    if let Some(entity) = leading_entity {
        child
            .commands()
            .entity(header)
            .insert_children(0, &[entity]);
    }
}

impl Md3ExpansionTile {
    /// Places a pre-spawned entity subtree into the leading slot
    /// (SURF-01, Flutter `ExpansionTile.leading` widget slot).
    ///
    /// The entity is reparented as the header row's first child at spawn
    /// (its previous parent, if any, loses it) and wins over
    /// [`Self::leading`] text and, with [`Self::icon_leading`], over the
    /// rotating chevron. Unset keeps the string/chevron slots.
    #[must_use]
    pub const fn leading_entity(mut self, entity: Entity) -> Self {
        self.leading_entity = Some(entity);
        self
    }

    /// Places a pre-spawned entity subtree into the trailing slot
    /// (SURF-01, Flutter `ExpansionTile.trailing` widget slot).
    ///
    /// Reparented as the header row's last child at spawn; wins over
    /// [`Self::trailing_glyph`] and the trailing chevron. See
    /// [`Self::leading_entity`] for the reparenting contract.
    #[must_use]
    pub const fn trailing_entity(mut self, entity: Entity) -> Self {
        self.trailing_entity = Some(entity);
        self
    }
}

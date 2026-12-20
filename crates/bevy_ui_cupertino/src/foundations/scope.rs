//! Nearest-[`CupertinoThemeScope`] resolution (WP-24-7, CUP-F02;
//! public surface WP-26-5).
//!
//! Flutter's `CupertinoTheme.of` returns the *full* theme of the nearest
//! enclosing `CupertinoTheme` (`cupertino/theme.dart:69-73`): its
//! `textTheme`, the implied icon theme, and its brightness all govern
//! descendants, and iOS direction/locale flow through the enclosing
//! `Directionality`/localizations. The ECS equivalent is the
//! [`CupertinoThemeScope`] snapshot component on an ancestor. The colour
//! sync already resolved bindings against the nearest snapshot
//! (`foundations::theme`); this module is the one bounded ancestor walk
//! every other runtime consumer shares — the WP-3 font syncs
//! (`text_theme`), the button/icon syncs (`icon_theme`), the runtime
//! direction consumers (icon glyph mirroring, text-field justification,
//! page transitions, segmented rows, selection controls), the
//! date-picker locale sync, and the reduced-motion step systems
//! (`scoped_reduced_motion`, WP-26-5) — so a scoped subtree's *whole*
//! snapshot governs, not just its colours and text scale.
//!
//! The resolvers are the public `CupertinoTheme.of` equivalent for
//! hosts (WP-26-5, CUP-F02 rest): [`scoped_theme`] returns the
//! effective theme snapshot for an entity, and the axis resolvers
//! ([`scoped_text_theme`], [`scoped_icon_theme`],
//! [`scoped_direction`], [`scoped_locale`],
//! [`scoped_reduced_motion`]) read one axis each.
//!
//! Every resolver walks `ChildOf` from the entity itself (a scoped
//! root's own text resolves under its scope) for at most
//! `bevy_ui_foundation::MAX_ANCESTOR_WALK` steps, mirroring the colour
//! sync, and falls back to the global theme when no scope is in reach.
//! The boundary that remains (decision F-02) is spawn-time builders that
//! take a cloned theme explicitly: values they already baked into plain
//! components at spawn are only rewritten by the runtime syncs that own
//! those components, never retroactively by the scope alone. Widgets
//! without a runtime sync of their own (label-only surfaces such as
//! list-tile/form-row text) therefore stay spawn-scoped; every label
//! with a font step system resolves its style through these helpers.

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Query;
use bevy_ui_foundation::date::Locale;

use super::colors::CupertinoThemeScope;
use super::icon_theme::CupertinoIconThemeData;
use super::text_theme::CupertinoTextThemeData;
use super::theme::{CupertinoTextDirection, CupertinoThemeData};

/// The nearest [`CupertinoThemeScope`] entity at or above `entity`
/// (bounded walk, self first), or `None` when no scope is in reach.
#[must_use]
pub fn nearest_theme_scope_entity(
    entity: Entity,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    let mut current = entity;
    for _ in 0..bevy_ui_foundation::MAX_ANCESTOR_WALK {
        if scopes.get(current).is_ok() {
            return Some(current);
        }
        match parents.get(current) {
            Ok(parent) => current = parent.parent(),
            Err(_) => return None,
        }
    }
    None
}

/// The effective theme for `entity`: the nearest scope snapshot when
/// one is in reach, else `global` cloned (WP-26-5, CUP-F02 — the
/// public `CupertinoTheme.of(context)` equivalent,
/// `cupertino/theme.dart:69-73`).
#[must_use]
pub fn scoped_theme(
    entity: Entity,
    global: &CupertinoThemeData,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> CupertinoThemeData {
    nearest_theme_scope_entity(entity, scopes, parents)
        .and_then(|scope_entity| scopes.get(scope_entity).ok())
        .map_or_else(|| global.clone(), |scope| scope.0.clone())
}

/// The effective text theme for `entity`.
///
/// The nearest scope snapshot's `text_theme` when one is in reach,
/// else the global theme's (WP-24-7, CUP-F02 — Flutter's
/// `CupertinoTheme.of(context).textTheme`, `cupertino/theme.dart:69-73`).
#[must_use]
pub fn scoped_text_theme(
    entity: Entity,
    global: &CupertinoThemeData,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> CupertinoTextThemeData {
    nearest_theme_scope_entity(entity, scopes, parents)
        .and_then(|scope_entity| scopes.get(scope_entity).ok())
        .map_or_else(
            || global.text_theme.clone(),
            |scope| scope.0.text_theme.clone(),
        )
}

/// The effective icon theme for `entity`.
///
/// The nearest scope snapshot's `icon_theme` when one is in reach,
/// else the global theme's (WP-24-7, CUP-F02 — Flutter's implied
/// `IconTheme` of the nearest `CupertinoTheme`,
/// `cupertino/theme.dart:122-131`).
#[must_use]
pub fn scoped_icon_theme(
    entity: Entity,
    global: &CupertinoThemeData,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> CupertinoIconThemeData {
    nearest_theme_scope_entity(entity, scopes, parents)
        .and_then(|scope_entity| scopes.get(scope_entity).ok())
        .map_or(global.icon_theme, |scope| scope.0.icon_theme)
}

/// The effective writing direction for `entity`, with fallback.
///
/// The nearest scope snapshot's `direction` when one is in reach,
/// else `fallback` (the global theme's direction, or `Ltr` for
/// headless hosts without one; WP-24-7, CUP-F02).
#[must_use]
pub fn scoped_direction_or(
    entity: Entity,
    fallback: CupertinoTextDirection,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> CupertinoTextDirection {
    nearest_theme_scope_entity(entity, scopes, parents)
        .and_then(|scope_entity| scopes.get(scope_entity).ok())
        .map_or(fallback, |scope| scope.0.direction)
}

/// The effective writing direction for `entity` under `global` (see
/// [`scoped_direction_or`]).
#[must_use]
pub fn scoped_direction(
    entity: Entity,
    global: &CupertinoThemeData,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> CupertinoTextDirection {
    scoped_direction_or(entity, global.direction, scopes, parents)
}

/// The effective reduced-motion flag for `entity`, with fallback.
///
/// The nearest scope snapshot's `reduced_motion` when one is in
/// reach, else `fallback` (the global theme's flag; WP-26-5,
/// CUP-F02 rest — a scoped subtree snaps its animations on its
/// snapshot's preference exactly like it inherits the snapshot's
/// text theme, instead of reading only the global resource).
#[must_use]
pub fn scoped_reduced_motion_or(
    entity: Entity,
    fallback: bool,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> bool {
    nearest_theme_scope_entity(entity, scopes, parents)
        .and_then(|scope_entity| scopes.get(scope_entity).ok())
        .map_or(fallback, |scope| scope.0.reduced_motion)
}

/// The effective reduced-motion flag for `entity` under `global`
/// (see [`scoped_reduced_motion_or`]).
#[must_use]
pub fn scoped_reduced_motion(
    entity: Entity,
    global: &CupertinoThemeData,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> bool {
    scoped_reduced_motion_or(entity, global.reduced_motion, scopes, parents)
}

/// The nearest scope snapshot's locale for `entity`, if any.
///
/// `None` when no scope is in reach (WP-24-7, CUP-F02). Callers with
/// a spawn-time locale snapshot of their own (the date picker) keep
/// it when this returns `None`, and fall back to the global theme's
/// locale otherwise.
#[must_use]
pub fn scope_locale(
    entity: Entity,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> Option<Locale> {
    nearest_theme_scope_entity(entity, scopes, parents)
        .and_then(|scope_entity| scopes.get(scope_entity).ok())
        .map(|scope| scope.0.locale.clone())
}

/// The effective locale for `entity` under `global`.
///
/// The nearest scope snapshot's locale when one is in reach, else
/// the global theme's (WP-26-5, CUP-F02 — the [`scope_locale`]
/// reading plus the global fallback folded in).
#[must_use]
pub fn scoped_locale(
    entity: Entity,
    global: &CupertinoThemeData,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
) -> Locale {
    scope_locale(entity, scopes, parents).unwrap_or_else(|| global.locale.clone())
}

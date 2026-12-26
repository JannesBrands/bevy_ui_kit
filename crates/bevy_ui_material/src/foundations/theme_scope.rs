//! Per-subtree theme inheritance: the `ThemeScope` component.
//!
//! Flutter resolves ambient theme data from the *nearest* ancestor
//! `Theme` widget (`Theme.of`, `material/theme.dart:136-153`): a
//! nested `Theme` shadows the application theme for its subtree,
//! and descendants are rebuilt when that inherited theme changes.
//! [`ThemeScope`] is the Bevy equivalent: attach it to any entity
//! and its whole [`ChildOf`] subtree (the entity itself included,
//! exactly like `ThemeContext`) resolves the carried [`Md3Theme`]
//! instead of the global `Md3Theme` resource.
//!
//! Resolution precedence for a themed entity, highest first:
//!
//! 1. the nearest [`ThemeScope`] at or above the entity;
//! 2. a published transitional scheme (the running `AnimatedTheme`
//!    colour blend), then a published [`Md3TransitionalTheme`]
//!    (its typography/density/ink blend);
//! 3. the global [`Md3Theme`] resource.
//!
//! Entities outside every scope keep resolving the global resource,
//! so existing `Res<Md3Theme>` hosts are unaffected: a scope only
//! shadows its descendants. The foundational syncs (colours,
//! typography, elevation shadows, touch-target density) consult
//! this module per entity and keep writing only the native
//! `BackgroundColor`/`BorderColor`/`TextColor`/`TextFont`/`BoxShadow`
//! components of the `bevy_ui` nodes they already own. Scope edits
//! (insert, mutate, remove) and reparenting into or out of a scope
//! re-resolve the affected subtree in the same frame through the
//! syncs' change gates.
//!
//! The effect runtimes (ripple, shape-morph, button repaints) and
//! the scrollbar/card binding syncs resolve through the same
//! precedence per entity (WP-26-11/MAT-02+MAT-03), so a blended or
//! scoped subtree paints its own theme instead of snapping to the
//! global target. Builder *spawns* still take an explicit
//! `theme: &Md3Theme` (a `ChildSpawnerCommands` cannot read
//! ancestors): the spawn obligation is to pass
//! [`theme_for_spawn_parent`]'s result when the parent chain is
//! known — the `spawn_scoped` builder variants do exactly that for
//! `World` hosts, Flutter's `Theme.of` at build time.
//!
//! ```text
//! let panel = commands.spawn(ThemeScope::new(dark_theme)).id();
//! commands.entity(panel).with_children(|parent| {
//!     parent.spawn(ThemeBackgroundColor(SemanticToken::Primary));
//! });
//! ```

use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Query, Res, SystemParam};
use bevy::ecs::world::World;

use crate::foundations::color::Md3ColorScheme;
use crate::foundations::theme::{
    MAX_THEME_CONTEXT_DEPTH, Md3Theme, SchemeCache, cached_color_scheme, walk_ancestors,
};
use crate::foundations::theme_transition::{Md3TransitionalScheme, Md3TransitionalTheme};

/// A per-subtree theme override (Flutter's nested `Theme` widget).
///
/// The entity carrying it and every `ChildOf` descendant resolve
/// this [`Md3Theme`] in the foundational syncs instead of the
/// global `Md3Theme` resource; the nearest scope wins when scopes
/// nest. Mutating the component (or inserting/removing it, or
/// reparenting an entity across it) re-resolves the subtree in the
/// same frame.
#[derive(Component, Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ThemeScope(pub Md3Theme);

impl ThemeScope {
    /// Creates a scope carrying `theme`.
    #[must_use]
    pub const fn new(theme: Md3Theme) -> Self {
        Self(theme)
    }

    /// Returns the scoped theme.
    #[must_use]
    pub const fn theme(&self) -> &Md3Theme {
        &self.0
    }

    /// Replaces the scoped theme; descendants re-resolve next frame.
    pub fn set_theme(&mut self, theme: Md3Theme) {
        self.0 = theme;
    }
}

/// Returns the nearest scope theme at or above `entity`, if any.
///
/// This is the `Theme.of` lookup (`material/theme.dart:136-153`):
/// the entity itself is visited first, then its `ChildOf`
/// ancestors, bounded by [`MAX_THEME_CONTEXT_DEPTH`] like the
/// `ThemeContext` walk.
#[must_use]
pub fn nearest_theme_scope(
    entity: Entity,
    scopes: &Query<&ThemeScope>,
    parents: &Query<&ChildOf>,
) -> Option<Md3Theme> {
    nearest_theme_scope_ref(entity, scopes, parents).map(|(_, theme)| theme.clone())
}

/// Like [`nearest_theme_scope`], but borrows the theme and also returns the
/// entity that carries the scope.
pub(crate) fn nearest_theme_scope_ref<'a>(
    entity: Entity,
    scopes: &'a Query<&ThemeScope>,
    parents: &Query<&ChildOf>,
) -> Option<(Entity, &'a Md3Theme)> {
    // #252: without any scope in the world the answer is always None,
    // so per-entity frame systems must not walk to the root for it.
    if scopes.is_empty() {
        return None;
    }
    let mut found = None;
    walk_ancestors(entity, parents, MAX_THEME_CONTEXT_DEPTH, |node| {
        found = scopes.get(node).ok().map(|scope| (node, &scope.0));
        found.is_some()
    });
    found
}

/// Resolves the theme `Theme.of` would return for `entity`: the
/// nearest [`ThemeScope`] theme when one exists, otherwise
/// `fallback` (usually the global `Md3Theme` resource).
#[must_use]
pub fn theme_for_entity(
    entity: Entity,
    scopes: &Query<&ThemeScope>,
    parents: &Query<&ChildOf>,
    fallback: &Md3Theme,
) -> Md3Theme {
    nearest_theme_scope_ref(entity, scopes, parents)
        .map_or_else(|| fallback.clone(), |(_, theme)| theme.clone())
}

/// Resolves the effective theme for a foundational sync:
/// nearest [`ThemeScope`], then a published
/// [`Md3TransitionalTheme`], then `fallback` (the global resource,
/// when the host registered one).
pub(crate) fn effective_theme_for_entity_opt(
    entity: Entity,
    scopes: &Query<&ThemeScope>,
    parents: &Query<&ChildOf>,
    transitional: Option<&Md3TransitionalTheme>,
    fallback: Option<&Md3Theme>,
) -> Option<Md3Theme> {
    if let Some((_, scoped)) = nearest_theme_scope_ref(entity, scopes, parents) {
        return Some(scoped.clone());
    }
    if let Some(theme) = transitional.and_then(Md3TransitionalTheme::theme_ref) {
        return Some(theme.clone());
    }
    fallback.cloned()
}

/// The theme values a sync applied last.
///
/// Syncs that share their target with the host only repaint when the value
/// of the theme changes, not on every write.
#[derive(Debug, Default)]
pub(crate) struct ThemeSnapshot {
    global: Option<Md3Theme>,
    transitional: Option<Md3Theme>,
}

impl ThemeSnapshot {
    /// Takes over both themes and returns whether one has a new value.
    /// Compares and copies them only on frames that wrote one.
    pub(crate) fn update(
        &mut self,
        global: Option<&Res<Md3Theme>>,
        transitional: Option<&Res<Md3TransitionalTheme>>,
    ) -> bool {
        let written = global.map_or_else(|| self.global.is_some(), DetectChanges::is_changed)
            || transitional.is_some_and(DetectChanges::is_changed);
        if !written {
            return false;
        }
        let next = Self {
            global: global.map(|theme| Md3Theme::clone(theme)),
            transitional: transitional.and_then(|theme| theme.theme()),
        };
        let changed = self.global != next.global || self.transitional != next.transitional;
        *self = next;
        changed
    }
}

/// Resolves the theme a spawn under `parent` must use.
///
/// The nearest [`ThemeScope`] at or above `parent` (the spawn
/// obligation for builder `spawn` methods, WP-26-11/MAT-02 — a
/// builder receiving `theme: &Md3Theme` cannot read the ancestor
/// scope itself, so the caller with `World` access resolves it
/// here and passes the result), otherwise `fallback` (usually the
/// global resource).
#[must_use]
pub fn theme_for_spawn_parent(world: &World, parent: Entity, fallback: &Md3Theme) -> Md3Theme {
    let mut current = parent;
    for _ in 0..MAX_THEME_CONTEXT_DEPTH {
        let Ok(entity_ref) = world.get_entity(current) else {
            break;
        };
        if let Some(scope) = entity_ref.get::<ThemeScope>() {
            return scope.0.clone();
        }
        let Some(parent_ref) = entity_ref.get::<ChildOf>() else {
            break;
        };
        current = parent_ref.parent();
    }
    fallback.clone()
}

/// Bundled scope/transitional queries for frame systems.
///
/// One `SystemParam` carrying the [`ThemeScope`] and parent walks
/// plus the published [`Md3TransitionalTheme`]
/// (WP-26-11/MAT-02+MAT-03), so scope-aware runtimes (ripple,
/// shape-morph, buttons) resolve per entity through
/// `ScopedThemeQueries::effective` without exceeding the system
/// parameter limit. Precedence matches the foundational syncs:
/// nearest scope, then transitional theme, then the caller's
/// global fallback.
#[derive(SystemParam)]
pub struct ScopedThemeQueries<'w, 's> {
    /// Nearest-scope lookup queries.
    pub scopes: Query<'w, 's, &'static ThemeScope>,
    /// Ancestor (`ChildOf`) walk query, shared with the caller's
    /// other hierarchy walks.
    pub parents: Query<'w, 's, &'static ChildOf>,
    /// Published transitional theme override, when one runs.
    pub transitional: Option<Res<'w, Md3TransitionalTheme>>,
    /// Focus-highlight policy, when the a11y plugin runs: `true` while
    /// focus was acquired by pointer (mouse or touch), suppressing the
    /// focused state-layer highlight the same way the focus ring is
    /// suppressed (Flutter's touch highlight mode).
    pub pointer_focus: Option<Res<'w, crate::core::a11y::Md3FocusRingPolicy>>,
}

impl ScopedThemeQueries<'_, '_> {
    /// Resolves the effective theme for `entity`.
    pub(crate) fn effective(
        &self,
        entity: Entity,
        fallback: Option<&Md3Theme>,
    ) -> Option<Md3Theme> {
        effective_theme_for_entity_opt(
            entity,
            &self.scopes,
            &self.parents,
            self.transitional.as_deref(),
            fallback,
        )
    }

    /// Cow form of [`Self::effective`] for per-frame runtimes: every
    /// source (scope, transitional, global fallback) is borrowed, so
    /// resolving per entity/frame allocates nothing and copies no
    /// theme (#252); callers that need an owned theme clone once from
    /// the borrow.
    pub(crate) fn effective_cow<'a>(
        &'a self,
        entity: Entity,
        fallback: Option<&'a Md3Theme>,
    ) -> Option<std::borrow::Cow<'a, Md3Theme>> {
        if let Some((_, scoped)) = nearest_theme_scope_ref(entity, &self.scopes, &self.parents) {
            return Some(std::borrow::Cow::Borrowed(scoped));
        }
        if let Some(theme) = self
            .transitional
            .as_deref()
            .and_then(Md3TransitionalTheme::theme_ref)
        {
            return Some(std::borrow::Cow::Borrowed(theme));
        }
        fallback.map(std::borrow::Cow::Borrowed)
    }
}

/// Resolves the colour scheme for `entity` under the scope
/// precedence: nearest scope theme, then a published transitional
/// scheme (Flutter's directly lerped `colorScheme` field), then a
/// published transitional theme (through `cache`), else the
/// caller's already-resolved `fallback_scheme` (the global path).
pub(crate) fn effective_scheme_for_entity(
    entity: Entity,
    scopes: &Query<&ThemeScope>,
    parents: &Query<&ChildOf>,
    transitional: Option<&Md3TransitionalTheme>,
    transitional_scheme: Option<&Md3TransitionalScheme>,
    fallback_scheme: &Md3ColorScheme,
    cache: &mut SchemeCache,
) -> Md3ColorScheme {
    if let Some((_, scoped)) = nearest_theme_scope_ref(entity, scopes, parents) {
        return cached_color_scheme(scoped, cache);
    }
    if let Some(scheme) = transitional_scheme.and_then(Md3TransitionalScheme::scheme) {
        return scheme;
    }
    if let Some(theme) = transitional.and_then(Md3TransitionalTheme::theme) {
        return cached_color_scheme(&theme, cache);
    }
    *fallback_scheme
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use bevy::app::{App, Update};
    use bevy::color::Color;
    use bevy::ecs::component::Component;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::query::With;
    use bevy::ecs::resource::Resource;
    use bevy::ecs::system::{Query, Res, ResMut};
    use bevy::prelude::Text;
    use bevy::text::{FontSize, LetterSpacing, TextFont};
    use bevy::ui::{BackgroundColor, BoxShadow};

    use super::{Md3TransitionalTheme, ScopedThemeQueries, ThemeScope};
    use crate::core::a11y::enforce_min_touch_target_system;
    use crate::core::interaction::Md3InteractionState;
    use crate::core::layout::Md3LayoutSpec;
    use crate::foundations::color::SemanticToken;
    use crate::foundations::elevation::{
        ElevationLevel, ThemeElevation, sync_theme_elevation_shadows_system,
    };
    use crate::foundations::text_theme::{Md3TextTheme, PartialTypeStyle};
    use crate::foundations::theme::{
        Md3SchemeCache, Md3Theme, ThemeBackgroundColor, sync_theme_colors_system,
    };
    use crate::foundations::theme_transition::Md3ThemeTransition;
    use crate::foundations::typography::{
        ThemeTypography, TypeScaleToken, sync_theme_typography_system,
    };
    use crate::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};

    fn seed_theme(seed: Color) -> Md3Theme {
        Md3Theme::default().with_seed_color(seed)
    }

    fn primary(theme: &Md3Theme) -> Color {
        theme.color_scheme().color(SemanticToken::Primary)
    }

    fn color_app(global: Md3Theme) -> App {
        let mut app = App::new();
        app.insert_resource(global)
            .init_resource::<Md3SchemeCache>()
            .add_systems(Update, sync_theme_colors_system);
        app
    }

    fn bound_child(app: &mut App, parent: Option<Entity>) -> Entity {
        let mut entity = app.world_mut().spawn((
            ThemeBackgroundColor::new(SemanticToken::Primary),
            BackgroundColor(Color::WHITE),
        ));
        if let Some(parent) = parent {
            entity.insert(ChildOf(parent));
        }
        entity.id()
    }

    #[test]
    fn scope_shadows_the_global_theme_for_descendants_only() {
        // Flutter `Theme.of`: the nearest ancestor `Theme` wins for
        // its subtree; everything outside keeps the app theme.
        let global = Md3Theme::default();
        let scoped = seed_theme(Color::srgb_u8(0x00, 0x80, 0x40));
        let mut app = color_app(global.clone());

        let scope_root = app.world_mut().spawn(ThemeScope::new(scoped.clone())).id();
        let inside = bound_child(&mut app, Some(scope_root));
        let outside = bound_child(&mut app, None);

        app.update();
        let world = app.world();
        assert_eq!(
            world.get::<BackgroundColor>(inside).map(|color| color.0),
            Some(primary(&scoped))
        );
        assert_eq!(
            world.get::<BackgroundColor>(outside).map(|color| color.0),
            Some(primary(&global))
        );
        // The two seeds really resolve to different primaries, so
        // the shadowing (not a shared scheme) produced the colours.
        assert_ne!(primary(&scoped), primary(&global));
    }

    #[test]
    fn nested_scopes_resolve_to_the_nearest_ancestor() {
        let global = Md3Theme::default();
        let outer = seed_theme(Color::srgb_u8(0x67, 0x50, 0xA4));
        let inner = seed_theme(Color::srgb_u8(0x00, 0x80, 0x40));
        let mut app = color_app(global);

        let outer_root = app.world_mut().spawn(ThemeScope::new(outer.clone())).id();
        let inner_root = app
            .world_mut()
            .spawn((ThemeScope::new(inner.clone()), ChildOf(outer_root)))
            .id();
        let deep = bound_child(&mut app, Some(inner_root));
        let shallow = bound_child(&mut app, Some(outer_root));

        app.update();
        let world = app.world();
        assert_eq!(
            world.get::<BackgroundColor>(deep).map(|color| color.0),
            Some(primary(&inner))
        );
        assert_eq!(
            world.get::<BackgroundColor>(shallow).map(|color| color.0),
            Some(primary(&outer))
        );
    }

    #[test]
    fn scope_mutation_removal_and_reparenting_re_resolve_descendants() {
        let global = Md3Theme::default();
        let first = seed_theme(Color::srgb_u8(0x00, 0x80, 0x40));
        let second = seed_theme(Color::srgb_u8(0xB0, 0x00, 0x00));
        let mut app = color_app(global.clone());

        let scope_root = app.world_mut().spawn(ThemeScope::new(first.clone())).id();
        let leaf = bound_child(&mut app, Some(scope_root));
        app.update();
        assert_eq!(
            app.world()
                .get::<BackgroundColor>(leaf)
                .map(|color| color.0),
            Some(primary(&first))
        );

        // Mutating the scope component re-resolves its subtree.
        assert!(
            app.world_mut()
                .get_mut::<ThemeScope>(scope_root)
                .is_some_and(|mut scope| {
                    scope.set_theme(second.clone());
                    true
                })
        );
        app.update();
        assert_eq!(
            app.world()
                .get::<BackgroundColor>(leaf)
                .map(|color| color.0),
            Some(primary(&second))
        );

        // Removing the scope falls back to the global theme.
        app.world_mut()
            .entity_mut(scope_root)
            .remove::<ThemeScope>();
        app.update();
        assert_eq!(
            app.world()
                .get::<BackgroundColor>(leaf)
                .map(|color| color.0),
            Some(primary(&global))
        );

        // Reparenting a bound entity into a scope re-resolves it
        // without any theme-resource change.
        let wandering = bound_child(&mut app, None);
        app.update();
        assert_eq!(
            app.world()
                .get::<BackgroundColor>(wandering)
                .map(|color| color.0),
            Some(primary(&global))
        );
        app.world_mut()
            .entity_mut(wandering)
            .insert(ChildOf(scope_root));
        app.world_mut()
            .entity_mut(scope_root)
            .insert(ThemeScope::new(first.clone()));
        app.update();
        assert_eq!(
            app.world()
                .get::<BackgroundColor>(wandering)
                .map(|color| color.0),
            Some(primary(&first))
        );
    }

    fn body_medium_theme(size_sp: f32) -> Md3Theme {
        Md3Theme {
            text_theme: Some(
                Md3TextTheme::default()
                    .with_body_medium(PartialTypeStyle::default().with_size_sp(size_sp)),
            ),
            ..Md3Theme::default()
        }
    }

    fn text_child(app: &mut App, parent: Option<Entity>) -> Entity {
        let mut entity = app.world_mut().spawn((
            Text::new("label"),
            TextFont::default(),
            LetterSpacing::default(),
            ThemeTypography::new(TypeScaleToken::BodyMedium),
        ));
        if let Some(parent) = parent {
            entity.insert(ChildOf(parent));
        }
        entity.id()
    }

    #[test]
    fn typography_sync_honours_scopes_and_the_transitional_theme() {
        // Global BodyMedium 14sp; the scope overrides to 28sp; a
        // mid-blend transitional theme (14 -> 28 at t = 0.5) yields
        // 21sp outside the scope — typography blends with the
        // AnimatedTheme instead of snapping.
        let global = body_medium_theme(14.0);
        let scoped = body_medium_theme(28.0);
        let mid = global.clone().lerp(scoped.clone(), 0.5);
        let mut app = App::new();
        app.insert_resource(global)
            .insert_resource(Md3TransitionalTheme::new(mid))
            .add_systems(Update, sync_theme_typography_system);

        let scope_root = app.world_mut().spawn(ThemeScope::new(scoped)).id();
        let inside = text_child(&mut app, Some(scope_root));
        let outside = text_child(&mut app, None);

        app.update();
        let world = app.world();
        let size = |entity: Entity| world.get::<TextFont>(entity).map(|font| font.font_size);
        assert_eq!(size(inside), Some(FontSize::Px(28.0)));
        assert_eq!(size(outside), Some(FontSize::Px(21.0)));
    }

    #[test]
    fn elevation_shadows_use_the_scoped_shadow_role() {
        let global = Md3Theme::default();
        let red = Color::srgb_u8(0xB0, 0x00, 0x00);
        let scoped = Md3Theme::default().with_color_override(SemanticToken::Shadow, red);
        let mut app = App::new();
        app.insert_resource(global.clone())
            .init_resource::<Md3SchemeCache>()
            .add_systems(Update, sync_theme_elevation_shadows_system);

        let scope_root = app.world_mut().spawn(ThemeScope::new(scoped)).id();
        let inside = app
            .world_mut()
            .spawn((
                ThemeElevation::new(ElevationLevel::Level2),
                ChildOf(scope_root),
            ))
            .id();
        let outside = app
            .world_mut()
            .spawn(ThemeElevation::new(ElevationLevel::Level2))
            .id();

        app.update();
        let world = app.world();
        let first_layer = |entity: Entity| {
            world
                .get::<BoxShadow>(entity)
                .and_then(|shadow| shadow.0.first().map(|layer| layer.color))
        };
        let inside_color = first_layer(inside).unwrap_or_default();
        // The scoped shadow override paints the scoped subtree's
        // elevation in the override's hue: `drawShadow`'s tonal
        // conversion scales the RGB (here the ambient layer of a
        // saturated red), so the red channel is the override's red
        // scaled down, never the global (black) role's.
        let expected = bevy_ui_foundation::flutter_draw_shadow(3.0, red).0[0]
            .color
            .to_srgba();
        assert!(
            (inside_color.to_srgba().red - expected.red).abs() < 1.0e-6
                && (inside_color.to_srgba().green - expected.green).abs() < 1.0e-6
                && expected.red > 0.0
                && expected.red < red.to_srgba().red
        );
        let global_shadow = global
            .color_scheme()
            .color(SemanticToken::Shadow)
            .to_srgba();
        let outside_color = first_layer(outside).unwrap_or_default().to_srgba();
        assert!((outside_color.red - global_shadow.red).abs() < 1.0e-6);
    }

    #[test]
    fn touch_target_density_follows_scope_then_transitional_theme() {
        // Flutter density: standard padded target 48dp, compact
        // (-2/-2) lowers it to 40dp (`theme_data.dart:3307-3314`).
        // A scope with Compact density enforces 40 inside its
        // subtree; the transitional theme (mid-blend density)
        // drives the rest.
        let global = Md3Theme::default()
            .with_visual_density(Md3VisualDensity::STANDARD)
            .with_material_tap_target_size(Md3MaterialTapTargetSize::Padded);
        let compact = global
            .clone()
            .with_visual_density(Md3VisualDensity::COMPACT);
        let mid = global.clone().lerp(compact.clone(), 0.5);
        assert_eq!(
            mid.visual_density.tap_target_dp(),
            Md3VisualDensity::COMFORTABLE.tap_target_dp()
        );
        let mut app = App::new();
        app.insert_resource(global)
            .insert_resource(Md3TransitionalTheme::new(mid))
            .add_systems(Update, enforce_min_touch_target_system);

        let scope_root = app.world_mut().spawn(ThemeScope::new(compact)).id();
        let spawn_spec = |app: &mut App, parent: Option<Entity>| {
            let mut entity = app
                .world_mut()
                .spawn((Md3LayoutSpec::default(), Md3InteractionState::default()));
            if let Some(parent) = parent {
                entity.insert(ChildOf(parent));
            }
            entity.id()
        };
        let inside = spawn_spec(&mut app, Some(scope_root));
        let outside = spawn_spec(&mut app, None);

        app.update();
        let world = app.world();
        let min_width = |entity: Entity| {
            world
                .get::<Md3LayoutSpec>(entity)
                .and_then(|spec| spec.min_width)
        };
        assert_eq!(min_width(inside), Some(40.0));
        assert_eq!(
            min_width(outside),
            Some(Md3VisualDensity::COMFORTABLE.tap_target_dp())
        );
    }

    #[test]
    fn spawn_parent_resolution_walks_to_the_nearest_scope() {
        // WP-26-11/MAT-02: builders with `World` access resolve the
        // spawn theme from the parent chain (Flutter `Theme.of` at
        // build time); outside every scope the fallback wins.
        use crate::foundations::theme_scope::theme_for_spawn_parent;

        let global = Md3Theme::default();
        let outer = seed_theme(Color::srgb_u8(0x67, 0x50, 0xA4));
        let inner = seed_theme(Color::srgb_u8(0x00, 0x80, 0x40));
        let mut app = App::new();
        let outer_root = app.world_mut().spawn(ThemeScope::new(outer.clone())).id();
        let inner_root = app
            .world_mut()
            .spawn((ThemeScope::new(inner.clone()), ChildOf(outer_root)))
            .id();
        let leaf = app.world_mut().spawn(ChildOf(inner_root)).id();
        let stray = app.world_mut().spawn_empty().id();

        let world = app.world();
        assert_eq!(theme_for_spawn_parent(world, leaf, &global), inner);
        assert_eq!(theme_for_spawn_parent(world, inner_root, &global), inner);
        assert_eq!(theme_for_spawn_parent(world, outer_root, &global), outer);
        assert_eq!(theme_for_spawn_parent(world, stray, &global), global);
    }

    #[test]
    fn animated_theme_blend_drives_typography_through_the_transition() {
        // End-to-end MAT-03: a between-themes transition advanced
        // to its raw midpoint publishes the Md3Theme::lerp blend
        // (fastOutSlowIn-eased) that the typography sync reads —
        // BodyMedium sits strictly between the 14sp and 28sp
        // endpoints instead of snapping to either.
        let from = body_medium_theme(14.0);
        let to = body_medium_theme(28.0);
        let mut transition = Md3ThemeTransition::between_themes(&from, &to);
        transition.advance(0.1);
        let eased = transition.eased_progress();
        assert!(eased > 0.5 && eased < 1.0);
        let blended = transition.current_theme().unwrap_or_default();
        let expected = from.lerp(to.clone(), eased);
        assert_eq!(blended, expected);

        let mut app = App::new();
        app.insert_resource(to)
            .insert_resource(Md3TransitionalTheme::new(blended))
            .add_systems(Update, sync_theme_typography_system);
        let text = text_child(&mut app, None);
        app.update();
        let expected_size = 14.0_f32.mul_add(eased, 14.0);
        let actual = app.world().get::<TextFont>(text).map(|font| font.font_size);
        assert!(
            matches!(actual, Some(FontSize::Px(px)) if (px - expected_size).abs() < 1.0e-4),
            "expected blended BodyMedium {expected_size}px, got {actual:?}"
        );
    }

    #[derive(Component)]
    struct CowProbeTarget;

    #[derive(Resource, Default)]
    struct CowProbeResults {
        results: Vec<(Entity, bool, Option<Md3Theme>)>,
    }

    fn cow_probe_system(
        scoped: ScopedThemeQueries<'_, '_>,
        fallback: Option<Res<Md3Theme>>,
        mut out: ResMut<CowProbeResults>,
        targets: Query<Entity, With<CowProbeTarget>>,
    ) {
        for entity in &targets {
            let cow = scoped.effective_cow(entity, fallback.as_deref());
            out.results.push((
                entity,
                matches!(cow, Some(Cow::Borrowed(_))),
                cow.as_deref().cloned(),
            ));
        }
    }

    #[test]
    #[allow(clippy::expect_used, reason = "probe must have seen the target")]
    fn effective_cow_borrows_for_every_input_without_cloning_the_theme() {
        // #252: per-entity resolution must not clone an Md3Theme.
        // A Cow::Borrowed result is the countable proof (zero clones);
        // an Owned result would mean one full theme copy per entity.
        // Every input (no scope / transitional / scope / mutation /
        // removal / nested scope / no fallback) must still resolve to
        // exactly the theme it resolved to before.
        let global = seed_theme(Color::srgb_u8(0x67, 0x50, 0xA4));
        let transitional = seed_theme(Color::srgb_u8(0x00, 0x80, 0x40));
        let scoped = seed_theme(Color::srgb_u8(0xB0, 0x00, 0x00));
        let scoped_again = seed_theme(Color::srgb_u8(0x00, 0x00, 0xB0));
        let inner = seed_theme(Color::srgb_u8(0x80, 0x40, 0x00));
        let mut app = App::new();
        app.insert_resource(global.clone())
            .init_resource::<CowProbeResults>()
            .add_systems(Update, cow_probe_system);
        // Deep chain: root -> ... -> mid -> leaf.
        let root = app.world_mut().spawn_empty().id();
        let mut mid = root;
        for _ in 0..8 {
            mid = app.world_mut().spawn(ChildOf(mid)).id();
        }
        let leaf = app.world_mut().spawn((CowProbeTarget, ChildOf(mid))).id();
        let outer_leaf = app.world_mut().spawn((CowProbeTarget, ChildOf(root))).id();

        let run = |app: &mut App| {
            app.world_mut()
                .resource_mut::<CowProbeResults>()
                .results
                .clear();
            app.update();
            app.world()
                .resource::<CowProbeResults>()
                .results
                .iter()
                .map(|(entity, borrowed, theme)| (*entity, *borrowed, theme.clone()))
                .collect::<Vec<_>>()
        };
        let expect =
            |results: &[(Entity, bool, Option<Md3Theme>)], entity: Entity, theme: &Md3Theme| {
                let (_, borrowed, got) = results
                    .iter()
                    .find(|(candidate, _, _)| *candidate == entity)
                    .expect("probe saw the target");
                assert!(
                    borrowed,
                    "effective theme for {theme:?} must be borrowed, not cloned"
                );
                assert_eq!(got.as_ref(), Some(theme));
            };

        // No ThemeScope anywhere: the global fallback, borrowed.
        let results = run(&mut app);
        expect(&results, leaf, &global);

        // Transitional theme published: borrowed, scope still absent.
        app.world_mut()
            .insert_resource(Md3TransitionalTheme::new(transitional.clone()));
        let results = run(&mut app);
        expect(&results, leaf, &transitional);

        // A scope at the root shadows both, borrowed (no clone).
        app.world_mut()
            .entity_mut(root)
            .insert(ThemeScope::new(scoped.clone()));
        let results = run(&mut app);
        expect(&results, leaf, &scoped);
        expect(&results, outer_leaf, &scoped);

        // Mutating the scope re-resolves to the new theme, borrowed.
        if let Some(mut scope) = app.world_mut().get_mut::<ThemeScope>(root) {
            scope.set_theme(scoped_again.clone());
        }
        let results = run(&mut app);
        expect(&results, leaf, &scoped_again);

        // A nearer scope wins for its subtree only.
        app.world_mut()
            .entity_mut(mid)
            .insert(ThemeScope::new(inner.clone()));
        let results = run(&mut app);
        expect(&results, leaf, &inner);
        expect(&results, outer_leaf, &scoped_again);

        // Removing the inner scope falls back to the outer one.
        app.world_mut().entity_mut(mid).remove::<ThemeScope>();
        let results = run(&mut app);
        expect(&results, leaf, &scoped_again);

        // Removing the outer scope falls back to transitional, then global.
        app.world_mut().entity_mut(root).remove::<ThemeScope>();
        let results = run(&mut app);
        expect(&results, leaf, &transitional);
        app.world_mut().remove_resource::<Md3TransitionalTheme>();
        let results = run(&mut app);
        expect(&results, leaf, &global);

        // No fallback at all: None.
        app.world_mut().remove_resource::<Md3Theme>();
        let results = run(&mut app);
        let (_, _, got) = results
            .iter()
            .find(|(candidate, _, _)| *candidate == leaf)
            .expect("probe saw the target");
        assert_eq!(*got, None);
    }
}

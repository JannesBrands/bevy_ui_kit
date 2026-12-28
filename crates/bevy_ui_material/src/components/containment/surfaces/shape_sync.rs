//! Runtime sync of [`ThemeShape`] bindings onto [`Node::border_radius`].
//!
//! Cards, dialogs, and sheets spawn their `Node` with
//! `border_radius: shape_to_border_radius(shape)` next to a
//! `ThemeShape(shape)` binding carrying the same spec, so the first run of
//! this system writes the value the spawn already wrote (and the
//! value-equality guard makes that a no-op). Mutating the binding at
//! runtime re-derives the radius through exactly the same
//! [`shape_to_border_radius`] conversion — including its `999 dp`
//! clamp for the infinite [`ShapeToken::Full`] radius — so a runtime
//! shape change follows without respawning the surface.
//!
//! Action surfaces (buttons, FABs, icon buttons) also carry a
//! `ThemeShape`, but their node radius is owned by the shape-morph /
//! ripple state (`corner_radii` inputs, e.g. a stadium's `height / 2`),
//! not by the token spec the binding snapshots. Those entities carry a
//! [`Md3ShapeMorphState`] and are excluded here: the morph runtime
//! (`retarget_action_shape` / radii morph) remains the only writer of
//! their radii, so the token snapshot can never clobber a morph target.

use std::collections::HashMap;

use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Changed, With, Without};
use bevy::ecs::system::{Query, Res};
use bevy::math::Vec4;
use bevy::text::TextColor;
use bevy::ui::{BackgroundColor, BorderColor, Node};

use crate::components::containment::shape_to_border_radius;
use crate::components::containment::surfaces::card::Md3CardBorderOverlay;
use crate::core::states::Md3Disabled;
use crate::effects::Md3ShapeMorphState;
use crate::effects::ripple::Md3RippleState;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::shape::{ShapeSpec, ThemeShape};
use crate::foundations::state_layer::{
    DISABLED_CONTAINER_OPACITY, DISABLED_CONTENT_OPACITY, disabled_color, srgb_matched_color,
};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor};
use crate::foundations::theme_scope::{ScopedThemeQueries, ThemeScope, ThemeSnapshot};

/// Re-derives [`Node::border_radius`] from a changed [`ThemeShape`].
///
/// Change-gated like the colour/elevation syncs: only entities whose
/// binding changed since the last run are visited, and the radius is
/// written only when it differs from the conversion of the new spec.
/// Entities with a [`Md3ShapeMorphState`] are skipped (see the module
/// docs — their radii belong to the morph runtime).
pub fn sync_theme_shape_system(
    mut shapes: Query<
        (Entity, &ThemeShape, &mut Node),
        (Changed<ThemeShape>, Without<Md3ShapeMorphState>),
    >,
) {
    for (_entity, shape, mut node) in &mut shapes {
        let expected = shape_to_border_radius(shape.0);
        if node.border_radius != expected {
            node.border_radius = expected;
        }
    }
}

/// Spawn-time theme provenance of a card's shape/elevation bindings
/// (WP-26-11/MAT-01+MAT-02): stamped by the card spawn so
/// [`sync_card_theme_bindings_system`] can repaint the bindings from
/// the *effective* theme (scope > transitional > global) at runtime
/// instead of leaving the spawn snapshot frozen. Fields whose widget
/// parameter was explicit (`shape_from_theme`/`elevation_from_theme`
/// false) are never rewritten.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3CardThemeSource {
    /// Builder `theme_data` clone shape (pre-`Md3Theme` fill).
    pub builder_shape: Option<ShapeSpec>,
    /// Builder `theme_data` clone elevation level.
    pub builder_elevation: Option<ElevationLevel>,
    /// Builder `theme_data` clone continuous elevation in dp
    /// (WP-27-2/F30); wins over every level at repaint resolution.
    pub builder_elevation_dp: Option<f32>,
    /// Whether the widget shape parameter was unset.
    pub shape_from_theme: bool,
    /// Whether the widget elevation parameter was unset (and the
    /// card is not disabled, whose level stays pinned at 0).
    pub elevation_from_theme: bool,
    /// Variant default shape when neither builder nor theme set one.
    pub default_shape: ShapeSpec,
    /// Variant default elevation when neither builder nor theme set one.
    pub default_elevation: ElevationLevel,
    /// Whether the spawn fill came from the disabled tint (no
    /// explicit colour): the disabled repaint system may then
    /// re-solve the root background for a new scheme.
    pub disabled_tint_background: bool,
}

/// Re-resolves card [`ThemeShape`]/[`ThemeElevation`] bindings from
/// the effective theme (WP-26-11/MAT-01+MAT-02+MAT-03).
///
/// Binding colours already repaint through the foundational syncs,
/// but shape/elevation were spawn snapshots: a `Md3Theme.card_theme`
/// edit, a [`ThemeScope`](crate::foundations::theme_scope::ThemeScope)
/// mutation, or a running `AnimatedTheme` blend now rewrites the
/// stamped cards' bindings in the same frame (the shape sync above
/// then re-derives the node radius, and an interactive card's ripple
/// corner radii follow the new spec). Explicit widget shape/elevation
/// parameters are untouched. Change-gated like the colour sync:
/// idle frames stay write-free.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system parameters are injected by position; grouping them would invent a throwaway config type"
)]
#[allow(
    private_interfaces,
    reason = "the snapshot is internal while the system stays public for standalone hosts"
)]
pub fn sync_card_theme_bindings_system(
    theme: Option<Res<Md3Theme>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    changed_scopes: Query<Entity, Changed<ThemeScope>>,
    mut removed_scopes: RemovedComponents<ThemeScope>,
    mut snapshot: bevy::ecs::system::Local<ThemeSnapshot>,
    cards: Query<(
        Entity,
        Ref<Md3CardThemeSource>,
        &mut ThemeShape,
        &mut ThemeElevation,
        Option<&mut Md3RippleState>,
    )>,
) {
    // Value-snapshot gate (not the `Changed` tick): other syncs may
    // write the theme resource without changing `card_theme`, and a
    // host's manual `ThemeShape` mutation must survive frames where
    // the effective card theme did not actually change.
    let inputs_changed = snapshot.update(theme.as_ref(), scoped_theme.transitional.as_ref());
    let global_dirty = inputs_changed
        || changed_scopes.iter().next().is_some()
        || removed_scopes.read().count() > 0;
    for (entity, source, mut shape_binding, mut elevation_binding, mut ripple) in cards {
        // Scope mutations/removals are part of `global_dirty`, so a
        // scoped card repaints in the same frame its scope changed.
        if !global_dirty && !source.is_changed() {
            continue;
        }
        let Some(effective) = scoped_theme.effective_cow(entity, theme.as_deref()) else {
            continue;
        };
        if source.shape_from_theme {
            let resolved = source
                .builder_shape
                .or_else(|| effective.card_theme.as_ref().and_then(|theme| theme.shape))
                .unwrap_or(source.default_shape);
            if shape_binding.0 != resolved {
                shape_binding.0 = resolved;
                if let Some(ripple) = ripple.as_deref_mut() {
                    let radii = resolved.radii();
                    ripple.corner_radii_px = Vec4::new(radii[0], radii[1], radii[2], radii[3]);
                }
            }
        }
        if source.elevation_from_theme {
            // WP-27-2/F30: continuous doubles win over level aliases,
            // builder layer over the effective theme layer, exactly
            // like the spawn-time filled-theme resolution.
            let card_theme = effective.card_theme.as_ref();
            let resolved = source
                .builder_elevation_dp
                .or_else(|| card_theme.and_then(|theme| theme.elevation_dp))
                .map_or_else(
                    || {
                        ThemeElevation::new(
                            source
                                .builder_elevation
                                .or_else(|| card_theme.and_then(|theme| theme.elevation))
                                .unwrap_or(source.default_elevation),
                        )
                    },
                    ThemeElevation::at_dp,
                );
            if *elevation_binding != resolved {
                *elevation_binding = resolved;
            }
        }
    }
}

/// Re-solves a disabled card's concrete tints on a theme change.
///
/// The disabled fill, outline and content inks are spawn snapshots
/// (their alphas are scheme-dependent), so a light-to-dark switch
/// would keep the old scheme's solved values. Content solves over
/// the card fill itself, mirroring the spawn paint. Gated on the
/// theme change; writes only on difference.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system parameters are injected by position; grouping them would invent a throwaway config type"
)]
pub fn sync_card_disabled_system(
    theme: Option<Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    disabled_roots: Query<(), With<Md3Disabled>>,
    mut cards: Query<(
        Entity,
        &Md3CardThemeSource,
        &mut BackgroundColor,
        Option<&ThemeBackgroundColor>,
    )>,
    mut overlays: Query<
        (Entity, &mut BorderColor, Option<&ThemeBorderColor>),
        With<Md3CardBorderOverlay>,
    >,
    mut texts: Query<(Entity, &mut TextColor, Option<&ThemeTextColor>)>,
) {
    let Some(theme) = theme else {
        return;
    };
    if !theme.is_changed() {
        return;
    }
    let scheme = theme.color_scheme();
    let disabled_container = disabled_color(&scheme, DISABLED_CONTAINER_OPACITY);
    // Phase 1: disabled card roots — repaint the tint fill and
    // remember each root's current fill as the content backdrop.
    let mut card_fill: HashMap<Entity, bevy::color::Color> = HashMap::new();
    for (entity, source, mut background, binding) in &mut cards {
        if !disabled_roots.contains(entity) {
            continue;
        }
        if source.disabled_tint_background
            && binding.is_none()
            && background.0 != disabled_container
        {
            background.0 = disabled_container;
        }
        card_fill.insert(entity, background.0);
    }
    if card_fill.is_empty() {
        return;
    }
    let card_root_of = |mut entity: Entity| {
        for _ in 0..6 {
            if card_fill.contains_key(&entity) {
                return Some(entity);
            }
            let Ok(parent) = parents.get(entity) else {
                return None;
            };
            entity = parent.parent();
        }
        None
    };
    // Phase 2: foreground border overlays of disabled cards.
    for (entity, mut border, binding) in &mut overlays {
        if binding.is_none() && card_root_of(entity).is_some() && border.top != disabled_container {
            *border = BorderColor::all(disabled_container);
        }
    }
    // Phase 3: title/supporting inks solve over the card fill.
    for (entity, mut color, binding) in &mut texts {
        if binding.is_some() {
            continue;
        }
        if let Some(root) = card_root_of(entity) {
            let expected = srgb_matched_color(
                scheme.on_surface,
                card_fill[&root],
                DISABLED_CONTENT_OPACITY,
            );
            if color.0 != expected {
                color.0 = expected;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::sync_theme_shape_system;
    use crate::components::containment::surfaces::card::{CARD_CORNER_RADIUS_DP, Md3Card};
    use crate::foundations::shape::{ShapeSpec, ShapeToken, ThemeShape};
    use crate::foundations::theme::Md3Theme;
    use bevy::app::App;
    use bevy::prelude::{MinimalPlugins, Node};
    use bevy::ui::{BorderRadius, Val};

    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "inline tests assert on the fixture entities they spawned"
    )]
    #[test]
    fn card_runtime_theme_shape_change_drives_border_radius() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_systems(bevy::app::Update, sync_theme_shape_system);
        let theme = Md3Theme::default();
        let root = app.world_mut().spawn(Node::default()).id();
        let mut card = bevy::ecs::entity::Entity::PLACEHOLDER;
        {
            let mut commands = app.world_mut().commands();
            commands.entity(root).with_children(|child| {
                card = Md3Card::<()>::new().spawn(child, &theme);
            });
        }
        app.world_mut().flush();
        app.update();
        // Spawn parity: the card's spawn already wrote exactly this
        // radius, so the sync's first run leaves it untouched.
        assert_eq!(
            app.world()
                .get::<Node>(card)
                .expect("card node")
                .border_radius,
            BorderRadius::all(Val::Px(CARD_CORNER_RADIUS_DP))
        );

        // A runtime binding change drives the node radius on the next frame.
        *app.world_mut()
            .get_mut::<ThemeShape>(card)
            .expect("card shape") = ThemeShape(ShapeSpec::corners([4.0, 8.0, 12.0, 16.0]));
        app.update();
        assert_eq!(
            app.world()
                .get::<Node>(card)
                .expect("card node")
                .border_radius,
            BorderRadius::px(4.0, 8.0, 12.0, 16.0),
            "asymmetric corners follow the new spec in [tl, tr, br, bl] order"
        );

        // The pill token resolves through the same finite clamp the
        // spawn helper uses.
        *app.world_mut()
            .get_mut::<ThemeShape>(card)
            .expect("card shape") = ThemeShape::from_token(ShapeToken::Full);
        app.update();
        assert_eq!(
            app.world()
                .get::<Node>(card)
                .expect("card node")
                .border_radius,
            BorderRadius::px(999.0, 999.0, 999.0, 999.0)
        );
    }

    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "inline tests assert on the fixture entities they spawned"
    )]
    #[test]
    fn core_plugin_chain_drives_card_radius_from_theme_shape() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::Md3CorePlugin);
        let theme = Md3Theme::default();
        let root = app.world_mut().spawn(Node::default()).id();
        let mut card = bevy::ecs::entity::Entity::PLACEHOLDER;
        {
            let mut commands = app.world_mut().commands();
            commands.entity(root).with_children(|child| {
                card = Md3Card::<()>::new().spawn(child, &theme);
            });
        }
        app.world_mut().flush();
        app.update();
        *app.world_mut()
            .get_mut::<ThemeShape>(card)
            .expect("card shape") = ThemeShape::from_token(ShapeToken::Large);
        app.update();
        assert_eq!(
            app.world()
                .get::<Node>(card)
                .expect("card node")
                .border_radius,
            BorderRadius::all(Val::Px(ShapeToken::Large.radius_dp()))
        );
    }

    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "inline tests assert on the fixture entities they spawned"
    )]
    #[test]
    fn card_bindings_follow_scope_at_runtime_not_spawn_snapshot() {
        use super::Md3CardThemeSource;
        use crate::components::containment::surfaces::Md3CardVariant;
        use crate::foundations::component_themes::Md3CardThemeData;
        use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
        use crate::foundations::theme_scope::ThemeScope;

        // WP-26-11/MAT-01+MAT-02: the card spawns with the global
        // theme (12 dp snapshot) under a scope whose `cardTheme`
        // carries 28 dp / Level4 — the runtime binding repaint
        // rewrites shape+elevation from the effective (scoped)
        // theme in the same frame, and removing the scope falls
        // back to the variant defaults. Flutter `Theme.of` +
        // `CardThemeData` resolution, no respawn.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::Md3CorePlugin);
        let global = Md3Theme::default();
        let scoped = Md3Theme {
            card_theme: Some(Md3CardThemeData {
                shape: Some(ShapeSpec::symmetrical(28.0)),
                elevation: Some(ElevationLevel::Level4),
                ..Md3CardThemeData::default()
            }),
            ..Md3Theme::default()
        };
        let scope_root = app.world_mut().spawn(ThemeScope::new(scoped)).id();
        let mut card = bevy::ecs::entity::Entity::PLACEHOLDER;
        {
            let mut commands = app.world_mut().commands();
            commands.entity(scope_root).with_children(|child| {
                card = Md3Card::<()>::new().spawn(child, &global);
            });
        }
        app.world_mut().flush();
        // Spawn snapshot first (global theme), stamped for repaint.
        assert!(app.world().get::<Md3CardThemeSource>(card).is_some());
        assert_eq!(
            app.world()
                .get::<Node>(card)
                .expect("card node")
                .border_radius,
            BorderRadius::all(Val::Px(CARD_CORNER_RADIUS_DP))
        );
        app.update();
        assert_eq!(
            app.world()
                .get::<Node>(card)
                .expect("card node")
                .border_radius,
            BorderRadius::all(Val::Px(28.0)),
            "scoped cardTheme.shape repaints the runtime radius"
        );
        assert_eq!(
            app.world()
                .get::<ThemeElevation>(card)
                .expect("card elevation")
                .level,
            ElevationLevel::Level4
        );

        app.world_mut()
            .entity_mut(scope_root)
            .remove::<ThemeScope>();
        app.update();
        assert_eq!(
            app.world()
                .get::<Node>(card)
                .expect("card node")
                .border_radius,
            BorderRadius::all(Val::Px(CARD_CORNER_RADIUS_DP)),
            "scope removal falls back to the variant default shape"
        );
        assert_eq!(
            app.world()
                .get::<ThemeElevation>(card)
                .expect("card elevation")
                .level,
            Md3CardVariant::Elevated.elevation()
        );
    }
}

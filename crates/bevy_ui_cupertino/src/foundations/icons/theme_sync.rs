//! Live icon-theme application for binding-carrying icon spawns
//! (WP-28-1, CUP-F06).
//!
//! [`sync_cupertino_icon_theme_system`] re-derives the glyph size,
//! variable-font axes, and colour binding of every
//! [`CupertinoIconThemeBinding`] entity from its effective
//! (nearest-scope) theme whenever the theme or a governing scope
//! changes.
//!
//! Flutter rebuilds `Icon` widgets when the ambient `IconTheme` changes
//! (`widgets/icon.dart:267-282`); this is the ECS equivalent on
//! `bevy_ui` text components.
//!
//! Size precedence is Flutter's: the binding's explicit size wins, else
//! the theme size, else the spawn fallback, scaled only when the resolved
//! `applyTextScaling` gate holds.
//!
//! Colour precedence is explicit binding colour, else icon-theme colour,
//! else the theme primary (Flutter's implied `IconTheme(primaryColor)`,
//! `cupertino/theme.dart:124-130`), with the theme opacity dimmed in
//! quadrant-wise.
//!
//! The text-scale factor is the effective theme's (scope snapshot or
//! global, already converged with the media query by `theme_sync`).
//! Per-entity subtree `TextScaler` components are a component-sync
//! concern (the button font sync owns its icons), not re-resolved here.

use bevy::ecs::change_detection::{DetectChanges, Mut, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::Or;
use bevy::ecs::system::{ParamSet, Query, Res};
use bevy::text::{FontSize, TextColor, TextFont};

use super::super::colors::{CupertinoDynamicColor, CupertinoThemeScope};
use super::super::scope::scoped_theme;
use super::super::theme::{CupertinoIconColor, CupertinoThemeData};

/// Spawn-time inputs the live icon-theme sync re-resolves against
/// the effective theme (WP-28-1, CUP-F06).
///
/// Stamped by the shared icon spawns (`components::shared`) next to
/// the `CupertinoIconColor` binding they seed.
///
/// `explicit_size` is the authored widget size (`Some` for explicit
/// spawns, `None` for themed spawns — Flutter's `Icon.size`,
/// `widgets/icon.dart:271`). `fallback_size` is the spawn's
/// widget-default size used when neither an explicit size nor a theme
/// size exists.
///
/// `explicit_color` is the authored spawn colour (`None` for themed
/// spawns, whose colour follows the live icon theme).
///
/// Icons spawned without this binding (raw `CupertinoIconGlyph` spawns
/// owned by widget syncs such as the tab bar's) are not touched by the
/// live sync.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoIconThemeBinding {
    /// Authored widget size, if the spawn carried one explicitly.
    pub explicit_size: Option<f32>,
    /// Widget-default size when neither explicit nor theme size set.
    pub fallback_size: f32,
    /// Authored spawn colour, if any; `None` follows the live
    /// icon-theme colour / primary fallback.
    pub explicit_color: Option<CupertinoDynamicColor>,
}

impl CupertinoIconThemeBinding {
    /// Creates a binding from its three spawn-time inputs.
    #[must_use]
    pub const fn new(
        explicit_size: Option<f32>,
        fallback_size: f32,
        explicit_color: Option<CupertinoDynamicColor>,
    ) -> Self {
        Self {
            explicit_size,
            fallback_size,
            explicit_color,
        }
    }
}

/// Re-derives glyph size, axes, and colour bindings from the
/// effective icon theme (see the module docs).
///
/// Gated like [`sync_cupertino_icons_system`](super::sync_cupertino_icons_system):
/// idle frames only touch added/changed bindings; a global theme edit, a
/// governing-scope edit/removal, or a reparenting dues the full pass.
///
/// Writes land only on divergence, so a settled tree stays untouched and
/// the colour sync's own `TextColor` writes are never fought (both derive
/// from the same binding colour).
#[allow(
    clippy::too_many_arguments,
    reason = "the cohesive icon-theme sync: theme input plus scope dirty signals and binding queries share one gated pass"
)]
pub fn sync_cupertino_icon_theme_system(
    theme: Option<Res<CupertinoThemeData>>,
    mut bindings: ParamSet<(
        Query<
            (
                Entity,
                &CupertinoIconThemeBinding,
                &mut TextFont,
                &mut CupertinoIconColor,
                Option<&mut TextColor>,
            ),
            Or<(
                bevy::ecs::query::Added<CupertinoIconThemeBinding>,
                bevy::ecs::query::Changed<CupertinoIconThemeBinding>,
            )>,
        >,
        Query<(
            Entity,
            &CupertinoIconThemeBinding,
            &mut TextFont,
            &mut CupertinoIconColor,
            Option<&mut TextColor>,
        )>,
    )>,
    theme_scopes_changed: Query<Ref<CupertinoThemeScope>>,
    theme_scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut removed_theme_scopes: RemovedComponents<CupertinoThemeScope>,
    reparented: Query<
        (),
        Or<(
            bevy::ecs::query::Added<ChildOf>,
            bevy::ecs::query::Changed<ChildOf>,
        )>,
    >,
) {
    let scope_dirty = removed_theme_scopes.read().count() > 0
        || theme_scopes_changed.iter().any(|scope| scope.is_changed())
        || reparented.iter().next().is_some();
    let changed_inputs = theme.as_ref().is_some_and(DetectChanges::is_changed) || scope_dirty;
    let fallback_theme = CupertinoThemeData::default();
    let global_theme = theme.as_deref().unwrap_or(&fallback_theme);

    // `Mut` keeps equal values unmarked; plain `&mut` would not.
    let apply = |entity: Entity,
                 binding: &CupertinoIconThemeBinding,
                 font: &mut Mut<TextFont>,
                 color_binding: &mut Mut<CupertinoIconColor>,
                 text_color: Option<&mut Mut<TextColor>>| {
        let scoped = scoped_theme(entity, global_theme, &theme_scopes, &parents);
        let icon_theme = &scoped.icon_theme;
        let size = icon_theme.resolved_size_with_explicit_and_factor(
            binding.explicit_size,
            binding.fallback_size,
            scoped.effective_text_scale(),
        );
        if font.font_size != FontSize::Px(size) {
            font.font_size = FontSize::Px(size);
        }
        let variations = icon_theme.font_variations();
        if font.font_variations != variations {
            font.font_variations = variations;
        }
        let base = binding
            .explicit_color
            .unwrap_or_else(|| icon_theme.color_or_primary(&scoped));
        let dimmed = icon_theme.dimmed_color(base);
        if color_binding.0 != dimmed {
            color_binding.0 = dimmed;
        }
        if let Some(text_color) = text_color {
            let resolved = scoped.resolved_color(&dimmed);
            if text_color.0 != resolved {
                text_color.0 = resolved;
            }
        }
    };

    if changed_inputs {
        for (entity, binding, mut font, mut color_binding, mut text_color) in &mut bindings.p1() {
            apply(
                entity,
                binding,
                &mut font,
                &mut color_binding,
                text_color.as_mut(),
            );
        }
    } else {
        for (entity, binding, mut font, mut color_binding, mut text_color) in &mut bindings.p0() {
            apply(
                entity,
                binding,
                &mut font,
                &mut color_binding,
                text_color.as_mut(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "assertions on just-spawned fixture entities"
    )]

    use bevy::app::{App, Update};
    use bevy::color::Color;
    use bevy::ecs::component::Component;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::prelude::MinimalPlugins;
    use bevy::text::{FontSize, FontVariationTag, FontVariations, TextColor, TextFont};
    use bevy::ui::Node;
    use bevy::ui::widget::Text;

    use super::{CupertinoIconThemeBinding, sync_cupertino_icon_theme_system};
    use crate::foundations::colors::{CupertinoColors, CupertinoThemeScope};
    use crate::foundations::icon_theme::CupertinoIconThemeData;
    use crate::foundations::theme::{CupertinoIconColor, CupertinoThemeData};

    /// Marker for the fixture parent carrying the initial theme.
    #[derive(Component)]
    struct FixtureParent;

    fn test_app(theme: CupertinoThemeData) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(theme)
            .add_systems(Update, sync_cupertino_icon_theme_system);
        app
    }

    /// Spawns one binding-carrying icon under `parent` with the
    /// given binding and seed components.
    fn spawn_icon(
        app: &mut App,
        parent: Entity,
        binding: CupertinoIconThemeBinding,
        size: f32,
        color: crate::foundations::colors::CupertinoDynamicColor,
    ) -> Entity {
        app.world_mut()
            .spawn((
                binding,
                Text::new("+"),
                TextFont {
                    font_size: FontSize::Px(size),
                    ..TextFont::default()
                },
                CupertinoIconColor(color),
                TextColor(Color::NONE),
                ChildOf(parent),
            ))
            .id()
    }

    fn font_px(app: &App, entity: Entity) -> Option<f32> {
        match app.world().get::<TextFont>(entity)?.font_size {
            FontSize::Px(px) => Some(px),
            _ => None,
        }
    }

    fn binding_color(
        app: &App,
        entity: Entity,
    ) -> Option<crate::foundations::colors::CupertinoDynamicColor> {
        app.world().get::<CupertinoIconColor>(entity).map(|c| c.0)
    }

    #[test]
    fn icon_theme_size_opacity_and_colour_apply_live() {
        // CUP-F06 acceptance: a runtime `icon_theme` edit reaches
        // already-spawned icons — theme size for size-less spawns,
        // opacity dimming on the binding, colour from the live
        // icon theme (explicit binding colour stays put).
        let mut app = test_app(CupertinoThemeData::default());
        let parent = app.world_mut().spawn((FixtureParent, Node::default())).id();
        let themed = spawn_icon(
            &mut app,
            parent,
            CupertinoIconThemeBinding::new(None, 20.0, None),
            20.0,
            CupertinoColors::ACTIVE_BLUE,
        );
        let explicit = spawn_icon(
            &mut app,
            parent,
            CupertinoIconThemeBinding::new(Some(22.0), 20.0, Some(CupertinoColors::LABEL)),
            22.0,
            CupertinoColors::LABEL,
        );
        app.update();
        assert_eq!(font_px(&app, themed), Some(20.0));
        assert_eq!(
            binding_color(&app, themed),
            Some(CupertinoColors::ACTIVE_BLUE)
        );

        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .icon_theme = CupertinoIconThemeData::default()
            .with_size(30.0)
            .with_opacity(0.5)
            .with_color(CupertinoColors::SYSTEM_RED)
            .with_fill(1.0);
        app.update();

        assert_eq!(
            font_px(&app, themed),
            Some(30.0),
            "the theme size reaches the size-less spawn live"
        );
        assert_eq!(
            binding_color(&app, themed),
            Some(CupertinoColors::SYSTEM_RED.scaled_alpha(0.5)),
            "live colour with the opacity baked in"
        );
        assert_eq!(
            font_px(&app, explicit),
            Some(22.0),
            "the explicit widget size wins over the theme size, live too"
        );
        assert_eq!(
            binding_color(&app, explicit),
            Some(CupertinoColors::LABEL.scaled_alpha(0.5)),
            "explicit colour wins; opacity still applies"
        );
        assert_eq!(
            app.world().get::<TextFont>(themed).unwrap().font_variations,
            FontVariations::builder()
                .set(FontVariationTag::new(b"FILL"), 1.0)
                .build(),
            "the FILL axis lands live"
        );

        // Primary fallback follows live edits for colour-less spawns.
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .icon_theme = CupertinoIconThemeData::default();
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .primary_color = CupertinoColors::SYSTEM_GREEN;
        app.update();
        assert_eq!(font_px(&app, themed), Some(20.0), "fallback size restored");
        assert_eq!(
            binding_color(&app, themed),
            Some(CupertinoColors::SYSTEM_GREEN),
            "the primary fallback follows the live primary"
        );
    }

    #[test]
    fn scoped_icon_theme_governs_live_and_removal_falls_back() {
        // The nearest scope snapshot governs the live pass
        // (CupertinoTheme.of icon theme); removing it restores the
        // global theme's values on the next frame.
        let mut app = test_app(CupertinoThemeData::default());
        let scope_parent = app
            .world_mut()
            .spawn((
                CupertinoThemeScope::new(
                    CupertinoThemeData::default()
                        .with_icon_theme(CupertinoIconThemeData::default().with_size(34.0)),
                ),
                Node::default(),
            ))
            .id();
        let icon = spawn_icon(
            &mut app,
            scope_parent,
            CupertinoIconThemeBinding::new(None, 20.0, None),
            20.0,
            CupertinoColors::ACTIVE_BLUE,
        );
        app.update();
        assert_eq!(font_px(&app, icon), Some(34.0), "scope size governs");

        app.world_mut()
            .entity_mut(scope_parent)
            .remove::<CupertinoThemeScope>();
        app.update();
        assert_eq!(
            font_px(&app, icon),
            Some(20.0),
            "removal restores the global fallback size"
        );
    }
}

//! Live [`TextScaler`] sync for `UiText`-spawned text.
//!
//! Flutter resolves the effective scaler on every build from the
//! nearest `MediaQuery` (or the widget's own `textScaler`), so an
//! ambient scale change re-renders text without the widget being
//! rebuilt by hand (`widgets/text.dart:755-760`).
//!
//! The Bevy equivalent is this sync system: `UiText` records each
//! root's and span's unscaled base size in [`UiTextBaseFontSize`] at
//! spawn, and [`sync_ui_text_scaler_system`] rewrites
//! `TextFont.font_size` to the base times the resolved factor whenever
//! the nearest [`TextScaler`] at or above the entity, the base itself,
//! or the global media-query factor changes.
//!
//! The global (inherited) factor is the nearest media query's
//! `text_scaler` ([`MediaQueryData::text_scaler`](crate::MediaQueryData::text_scaler)),
//! resolved against `1.0` - the host/OS-fed source WP-7 unified on.
//! This matches Flutter's `MediaQueryData.textScaler` from the nearest
//! ambient `MediaQuery` (`media_query.dart:222,328,377-378`).
//!
//! The nearest `TextScaler` component resolves against that global:
//! a subtree `clamped_max(1.3)` caps the media factor at `1.3`,
//! `Linear` replaces it, and `NoScaling` ignores it (Flutter's replace
//! nesting, `text_scaler.dart:20-45,62-75`).
//!
//! A font-size `CustomScale` maps the base size directly
//! (`scale(fontSize)`); with no component, the global factor applies
//! directly.
//!
//! Per entity the nearest
//! [`MediaQueryDataComponent`](crate::MediaQueryDataComponent) ancestor
//! wins (WP-24-3/ADAPT-01: pane, scaffold-body, and display-feature
//! shadowing reach text); without one the [`MediaQueryData`] resource
//! feeds the global.
//!
//! Reading auto per-window components is safe since WP-24-3/ADAPT-04:
//! they are seeded from the resource and refreshed when its mirror
//! fields change, so they no longer shadow a host-driven resource
//! scaler with creation-time defaults.
//!
//! Without the resource (standalone scheduling) the global factor is
//! the identity `1.0`, the pre-WP-7 behaviour.
//!
//! Ownership: an entity carrying [`UiTextBaseFontSize`] is owned by
//! this sync for its `font_size`. Only `UiText`-spawned roots and
//! spans carry the marker, so token-bound text owned by a design
//! system's typography sync (which spawns plain `TextFont`s) is
//! untouched; do not bind both syncs to the same entity.
//!
//! Manual `font_size` edits are left alone until the next
//! scaler/base/parent change re-derives the size. The exception is
//! `AnimatedDefaultTextStyle`, whose step system writes the animated
//! size into the base marker as well, so the interpolated size is the
//! pre-scaler base the sync scales (identity without a scaler).

use super::text_scaler::{TextScaler, nearest_text_scaler, sanitize_text_scale_factor};
use crate::MediaQueryData;
use crate::media_query::{MediaQueryDataComponent, nearest_media_query};
use bevy::ecs::change_detection::{DetectChanges as _, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Query, Res};
use bevy::text::{FontSize, TextFont};

/// Unscaled base font size of a `UiText`-spawned root or span, in
/// logical pixels before any [`TextScaler`] is applied.
///
/// Inserted by `UiText` at spawn: the authored `font_size` for the
/// root, and the span's own size or the root size for spans
/// (`Text.fontSize`/`TextSpan` style, `text_style.dart:531-532`).
///
/// Editing this component re-derives `TextFont.font_size` through
/// [`sync_ui_text_scaler_system`] on the next run. A non-finite or
/// negative base sanitises to `0.0` there instead of poisoning the
/// font size.
///
/// Presence of this component is also the ownership marker described
/// in the module docs.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct UiTextBaseFontSize {
    /// The unscaled font size in logical pixels.
    pub font_size: f32,
}

impl UiTextBaseFontSize {
    /// Creates a base-size marker for `font_size` (logical pixels).
    #[must_use]
    pub const fn new(font_size: f32) -> Self {
        Self { font_size }
    }
}

/// Sanitises a base size for scaling: finite and `>= 0.0` passes,
/// anything else becomes `0.0` (a corrupt base renders empty text
/// rather than `NaN`/`∞`-point text).
fn sanitized_base(font_size: f32) -> f32 {
    if font_size.is_finite() && font_size >= 0.0 {
        font_size
    } else {
        0.0
    }
}

/// The font size the sync writes for `base` under `scaler`, resolved
/// against the global media-query factor.
///
/// With no [`TextScaler`] at or above the entity the global factor
/// applies directly (Flutter's ambient `MediaQuery` scaler). A
/// component resolves against it with replace semantics: `Linear` and
/// `NoScaling` ignore it, `Custom` and pass-through `Clamped` shapes
/// such as `clamped_max` consume it, and the font-size
/// [`TextScaler::CustomScale`] hook maps `base` itself (Flutter's open
/// `scale(fontSize)`).
#[cfg(test)]
fn scaled_font_size(base: f32, scaler: Option<&TextScaler>, global_factor: f32) -> FontSize {
    let base = sanitized_base(base);
    let global_factor = sanitize_text_scale_factor(global_factor);
    let result = scaler.map_or(base * global_factor, |resolved| {
        resolved.scale_font_size(base, global_factor)
    });
    // A finite base times a sanitised finite factor can only overflow
    // to `+∞`; cap it so a hostile factor cannot spawn infinite text.
    FontSize::Px(result.min(f32::MAX))
}

/// Font-size-aware sibling of [`scaled_font_size`] for the system: the
/// ambient media-query scaler is itself a [`TextScaler`] (possibly a
/// font-size-dependent [`TextScaler::CustomScale`]), not just a factor.
///
/// With a subtree `scaler`, the ambient scaler's resolved size becomes
/// the inherited factor (`global_scaled / base`) that a pass-through
/// clamp or factor-custom subtree scaler consumes; replacing shapes
/// (`Linear`/`NoScaling`/`CustomScale`) ignore it as before.
///
/// Without a subtree scaler the ambient scaler maps `base` directly.
fn scaled_font_size_with_global(
    base: f32,
    scaler: Option<&TextScaler>,
    global_scaler: Option<&TextScaler>,
) -> FontSize {
    let base = sanitized_base(base);
    let result = match (scaler, global_scaler) {
        (Some(scaler), Some(global)) => {
            let ambient_scaled = global.scale_font_size(base, 1.0);
            let inherited = if base > 0.0 {
                sanitize_text_scale_factor(ambient_scaled / base)
            } else {
                global.resolve_factor(1.0)
            };
            scaler.scale_font_size(base, inherited)
        }
        (Some(scaler), None) => scaler.scale_font_size(base, 1.0),
        (None, Some(global)) => global.scale_font_size(base, 1.0),
        (None, None) => base,
    };
    // A finite base under a finite scaler can only overflow to `+∞`;
    // cap it so a hostile scaler cannot spawn infinite text.
    FontSize::Px(result.min(f32::MAX))
}

/// Re-derives `TextFont.font_size` for every [`UiTextBaseFontSize`]
/// entity from its base size, the nearest [`TextScaler`], and the
/// global media-query factor.
///
/// Registered by `UiFoundationPlugin` in `PostUpdate` under
/// `UiSystems::Prepare` - before Bevy's content/measurement phase
/// shapes text - so a scaler change lands in the same frame's layout
/// with no respawn.
///
/// The write is change-driven (ECS-native polling, no per-frame
/// churn): an entity is only re-derived when its base changed, when
/// any `TextScaler` was added/changed/removed, when the
/// [`MediaQueryData`] resource or any hosted
/// [`MediaQueryDataComponent`] changed, or when it was reparented
/// under a different subtree. The size is written only when the
/// derived value differs.
///
/// Entities without the base marker (plain `TextFont` text,
/// design-system token text) are never queried, and span children
/// resolve their scaler through the usual ancestor walk from the span
/// entity.
pub fn sync_ui_text_scaler_system(
    scalers: Query<&TextScaler>,
    changed_scalers: Query<(), Changed<TextScaler>>,
    mut removed_scalers: RemovedComponents<TextScaler>,
    media: Option<Res<MediaQueryData>>,
    media_components: Query<&MediaQueryDataComponent>,
    changed_media_components: Query<(), Changed<MediaQueryDataComponent>>,
    parents: Query<&ChildOf>,
    changed_parents: Query<(), Changed<ChildOf>>,
    mut texts: Query<(Entity, Ref<UiTextBaseFontSize>, &mut TextFont)>,
) {
    // Drained every run so removals never accumulate past one frame.
    let scaler_removed = removed_scalers.read().count() > 0;
    let scaler_changed = changed_scalers.iter().next().is_some() || scaler_removed;
    let media_changed = media.as_ref().is_some_and(Res::is_changed)
        || changed_media_components.iter().next().is_some();
    for (entity, base, mut font) in &mut texts {
        let parent_changed = changed_parents.get(entity).is_ok();
        if !base.is_changed() && !scaler_changed && !media_changed && !parent_changed {
            continue;
        }
        let hosted_media = nearest_media_query(entity, &media_components, &parents);
        let global_scaler = hosted_media
            .as_ref()
            .map(|media| &media.text_scaler)
            .or_else(|| media.as_deref().map(|media| &media.text_scaler));
        let local_scaler = nearest_text_scaler(entity, &scalers, &parents);
        let scaled =
            scaled_font_size_with_global(base.font_size, local_scaler.as_ref(), global_scaler);
        if font.font_size != scaled {
            font.font_size = scaled;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        UiTextBaseFontSize, sanitized_base, scaled_font_size, scaled_font_size_with_global,
        sync_ui_text_scaler_system,
    };
    use crate::display::text_scaler::TextScaler;
    use bevy::text::FontSize;

    #[test]
    fn base_size_sanitises_corrupt_values_to_zero() {
        assert_eq!(sanitized_base(14.0), 14.0);
        assert_eq!(sanitized_base(0.0), 0.0);
        assert_eq!(sanitized_base(-1.0), 0.0);
        assert_eq!(sanitized_base(f32::NAN), 0.0);
        assert_eq!(sanitized_base(f32::INFINITY), 0.0);
    }

    #[test]
    fn scaled_size_applies_the_scaler_to_the_base() {
        // No scaler anywhere and an identity global: the base passes
        // through (the `UiText` spawn-time `text_scale` rides its own
        // `Linear` component, which the ancestor walk finds on the
        // root itself).
        assert_eq!(scaled_font_size(14.0, None, 1.0), FontSize::Px(14.0));
        assert_eq!(
            scaled_font_size(14.0, Some(&TextScaler::linear(2.0)), 1.0),
            FontSize::Px(28.0)
        );
        assert_eq!(
            scaled_font_size(14.0, Some(&TextScaler::no_scaling()), 1.0),
            FontSize::Px(14.0)
        );
        assert_eq!(
            scaled_font_size(14.0, Some(&TextScaler::linear(0.0)), 1.0),
            FontSize::Px(0.0)
        );
        assert_eq!(
            scaled_font_size(14.0, Some(&TextScaler::clamped_max(1.3)), 1.0),
            FontSize::Px(14.0)
        );
        assert_eq!(UiTextBaseFontSize::new(14.0).font_size, 14.0);
    }

    #[test]
    fn scaled_size_resolves_against_the_media_query_global() {
        // WP-7/A12: the global factor is the media query's scaler
        // (Flutter `MediaQueryData.textScaler`, `media_query.dart:222`).
        // With no component it applies directly; a component resolves
        // against it with replace semantics — `Linear`/`NoScaling`
        // ignore it, a pass-through clamp caps it (the plan's
        // 1.5-global + `clamped_max(1.3)` → 18.2px case, base 14).
        assert_eq!(scaled_font_size(14.0, None, 1.5), FontSize::Px(21.0));
        assert_eq!(
            scaled_font_size(14.0, Some(&TextScaler::clamped_max(1.3)), 1.5),
            FontSize::Px(14.0 * 1.3)
        );
        assert_eq!(
            scaled_font_size(14.0, Some(&TextScaler::no_scaling()), 1.5),
            FontSize::Px(14.0)
        );
        assert_eq!(
            scaled_font_size(14.0, Some(&TextScaler::linear(2.0)), 1.5),
            FontSize::Px(28.0)
        );
    }

    #[test]
    fn scaled_size_applies_a_font_size_dependent_custom_scaler() {
        fn degressive(size: f32) -> f32 {
            if size <= 16.0 {
                size * 1.5
            } else {
                (size - 16.0).mul_add(1.2, 24.0)
            }
        }

        let scaler = TextScaler::custom_scale(degressive);
        assert_eq!(
            scaled_font_size(10.0, Some(&scaler), 3.0),
            FontSize::Px(15.0)
        );
        assert_eq!(
            scaled_font_size(26.0, Some(&scaler), 3.0),
            FontSize::Px(36.0)
        );
        // Clamped custom scalers clamp per font size, not a factor.
        let clamped = scaler.clamp(1.2, 1.4);
        assert_eq!(
            scaled_font_size(10.0, Some(&clamped), 1.0),
            FontSize::Px(14.0)
        );
        assert_eq!(
            scaled_font_size(26.0, Some(&clamped), 1.005),
            FontSize::Px(36.0)
        );
    }

    #[test]
    fn custom_global_media_scaler_scales_per_font_size_and_composes() {
        fn degressive(size: f32) -> f32 {
            if size <= 16.0 {
                size * 1.5
            } else {
                (size - 16.0).mul_add(1.2, 24.0)
            }
        }

        let global = TextScaler::custom_scale(degressive);
        assert_eq!(
            scaled_font_size_with_global(10.0, None, Some(&global)),
            FontSize::Px(15.0)
        );
        assert_eq!(
            scaled_font_size_with_global(26.0, None, Some(&global)),
            FontSize::Px(36.0)
        );
        // A pass-through subtree clamp narrows the ambient scaler's
        // per-size result; a replacing subtree scaler ignores it.
        let capped = TextScaler::clamped_max(1.2);
        assert_eq!(
            scaled_font_size_with_global(10.0, Some(&capped), Some(&global)),
            FontSize::Px(12.0)
        );
        assert_eq!(
            scaled_font_size_with_global(26.0, Some(&capped), Some(&global)),
            FontSize::Px(26.0 * 1.2)
        );
        let fixed = TextScaler::linear(2.0);
        assert_eq!(
            scaled_font_size_with_global(26.0, Some(&fixed), Some(&global)),
            FontSize::Px(52.0)
        );
        assert_eq!(
            scaled_font_size_with_global(26.0, Some(&global), Some(&TextScaler::linear(2.0))),
            FontSize::Px(36.0)
        );
    }

    #[test]
    fn nearest_media_query_scaler_shadows_the_resource() {
        use crate::media_query::{MediaQueryData, MediaQueryDataComponent};
        use bevy::app::{App, Update};
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::text::{FontSize, TextFont};

        // ADAPT-01: Flutter resolves the ambient scaler from the
        // nearest `MediaQuery` (`widgets/text.dart:755-760`), so a
        // pane-hosted component (2.0) wins over the resource (1.5)
        // for its subtree; text without a hosted ancestor keeps the
        // resource factor. A later pane change re-derives its text.
        let mut app = App::new();
        app.insert_resource(MediaQueryData::default().with_text_scaler(TextScaler::linear(1.5)))
            .add_systems(Update, sync_ui_text_scaler_system);
        let pane = app
            .world_mut()
            .spawn(MediaQueryDataComponent(
                MediaQueryData::default().with_text_scaler(TextScaler::linear(2.0)),
            ))
            .id();
        let text_font = |font_size: f32| TextFont {
            font_size: FontSize::Px(font_size),
            ..TextFont::default()
        };
        let pane_text = app
            .world_mut()
            .spawn((
                ChildOf(pane),
                UiTextBaseFontSize::new(14.0),
                text_font(14.0),
            ))
            .id();
        let orphan_text = app
            .world_mut()
            .spawn((UiTextBaseFontSize::new(14.0), text_font(14.0)))
            .id();
        app.update();
        let size_of = |app: &App, entity: bevy::ecs::entity::Entity| {
            app.world()
                .get::<TextFont>(entity)
                .map_or_else(|| FontSize::Px(-1.0), |font| font.font_size)
        };
        assert_eq!(size_of(&app, pane_text), FontSize::Px(28.0));
        assert_eq!(size_of(&app, orphan_text), FontSize::Px(21.0));

        if let Some(mut hosted) = app.world_mut().get_mut::<MediaQueryDataComponent>(pane) {
            hosted.0.text_scaler = TextScaler::linear(3.0);
        }
        app.update();
        assert_eq!(size_of(&app, pane_text), FontSize::Px(42.0));
        assert_eq!(size_of(&app, orphan_text), FontSize::Px(21.0));
    }
}

//! Scrollbar-theme sync (WP-26-11/MAT-01): applies
//! [`Md3Theme::scrollbar_theme`](super::theme::Md3Theme::scrollbar_theme)
//! (`ScrollbarThemeData`, `scrollbar_theme.dart:36-...`) onto the
//! foundation [`ScrollbarVisibility`] tracks.
//!
//! The foundation owns the scrollbar paint (`bevy_ui_foundation`'s
//! scroll sync reads `ScrollbarVisibility` every frame), and the
//! layering rule forbids the foundation depending on this crate —
//! so the theme application lives here as a small Md3 system that
//! writes the foundation component's fields per track. Only the
//! slots the type carries are written; `None` slots keep whatever
//! the track already paints (the Material defaults the foundation
//! spawns with). The sync is change-gated like the other theme
//! syncs (theme write, transitional publish/clear, or a scope
//! edit/removal), so idle frames never overwrite host writes; when
//! no scrollbar theme is set anywhere it is a no-op.

use bevy::ecs::entity::Entity;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Query, Res};
use bevy_ui_foundation::ScrollbarVisibility;

use super::theme::Md3Theme;
use super::theme_scope::{ScopedThemeQueries, ThemeScope};

/// Sanitises a themed dp slot: finite non-negative values pass,
/// everything else keeps the track's current value.
fn themed_dp(value: Option<f32>, current: f32) -> f32 {
    value
        .filter(|dp| dp.is_finite() && *dp >= 0.0)
        .unwrap_or(current)
}

/// Applies the effective scrollbar theme to every foundation
/// scrollbar track whose fields are themed.
///
/// Resolution per track follows the foundational precedence
/// (nearest [`ThemeScope`], then the transitional blend, then the
/// global [`Md3Theme`]), so a scoped or mid-transition scrollbar
/// paints the blended/scoped theme instead of snapping to the
/// target (WP-26-11/MAT-02+MAT-03).
pub fn sync_md3_scrollbar_theme_system(
    theme: Option<Res<Md3Theme>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    changed_scopes: Query<Entity, Changed<ThemeScope>>,
    mut removed_scopes: RemovedComponents<ThemeScope>,
    mut snapshot: bevy::ecs::system::Local<(Option<Md3Theme>, Option<Md3Theme>)>,
    mut tracks: Query<(Entity, &mut ScrollbarVisibility)>,
) {
    // Value-snapshot gate (mirrors the card binding sync): a theme
    // write that does not change the value must not overwrite host
    // writes to a track, while a real change (including every
    // blended frame and the final clear) repaints in the same frame.
    let theme_now = theme.as_deref().cloned();
    let transitional_now = scoped_theme
        .transitional
        .as_deref()
        .and_then(crate::foundations::theme_transition::Md3TransitionalTheme::theme);
    let inputs_changed = theme_now != snapshot.0 || transitional_now != snapshot.1;
    snapshot.0 = theme_now;
    snapshot.1 = transitional_now;
    let scope_dirty = changed_scopes.iter().next().is_some() || removed_scopes.read().count() > 0;
    if !inputs_changed && !scope_dirty {
        return;
    }
    for (entity, mut visibility) in &mut tracks {
        let Some(effective) = scoped_theme.effective_cow(entity, theme.as_deref()) else {
            continue;
        };
        let Some(scrollbar) = effective.scrollbar_theme else {
            continue;
        };
        if let Some(thumb) = scrollbar.thumb_visibility {
            visibility.mode = visibility.mode.with_thumb_visibility(thumb);
        }
        if let Some(track) = scrollbar.track_visibility {
            visibility.mode = visibility.mode.with_track_visibility(track);
        }
        let base_thickness = themed_dp(scrollbar.thickness_dp, visibility.base_thickness_px);
        if (base_thickness - visibility.base_thickness_px).abs() > f32::EPSILON {
            visibility.base_thickness_px = base_thickness;
            visibility.hover_thickness_px = visibility.hover_thickness_px.max(base_thickness);
        }
        visibility.corner_radius_px = themed_dp(scrollbar.radius_dp, visibility.corner_radius_px);
        if let Some(color) = scrollbar.thumb_color {
            visibility.thumb_color = color;
        }
        if let Some(color) = scrollbar.hover_thumb_color {
            visibility.hover_thumb_color = Some(color);
        }
        if let Some(color) = scrollbar.drag_thumb_color {
            visibility.drag_thumb_color = Some(color);
        }
        if let Some(color) = scrollbar.track_color {
            visibility.track_color = color;
        }
        visibility.cross_axis_margin_px = themed_dp(
            scrollbar.cross_axis_margin_dp,
            visibility.cross_axis_margin_px,
        );
        visibility.main_axis_margin_px = themed_dp(
            scrollbar.main_axis_margin_dp,
            visibility.main_axis_margin_px,
        );
        visibility.min_thumb_length_px = themed_dp(
            scrollbar.min_thumb_length_dp,
            visibility.min_thumb_length_px,
        );
    }
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "inline tests assert on the fixture track entities they spawned"
)]
mod tests {
    use super::sync_md3_scrollbar_theme_system;
    use crate::foundations::component_themes_rest::Md3ScrollbarThemeData;
    use crate::foundations::theme::Md3Theme;
    use crate::foundations::theme_scope::ThemeScope;
    use crate::foundations::theme_transition::Md3TransitionalTheme;
    use bevy::app::{App, Update};
    use bevy::color::Color;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy_ui_foundation::{ScrollbarVisibility, ScrollbarVisibilityMode};

    fn scrollbar_app(theme: Md3Theme) -> App {
        let mut app = App::new();
        app.insert_resource(theme)
            .add_systems(Update, sync_md3_scrollbar_theme_system);
        app
    }

    #[test]
    fn scrollbar_theme_applies_onto_foundation_track() {
        // Flutter Material defaults: thickness 8 dp, hovered-with-
        // track 12 dp (`scrollbar.dart`); theme overrides thickness
        // 10, pins the thumb, and repaints thumb/track.
        let theme = Md3Theme {
            scrollbar_theme: Some(Md3ScrollbarThemeData {
                thumb_visibility: Some(true),
                thickness_dp: Some(10.0),
                thumb_color: Some(Color::srgb_u8(0x10, 0x20, 0x30)),
                track_color: Some(Color::srgb_u8(0x50, 0x60, 0x70)),
                min_thumb_length_dp: Some(48.0),
                ..Md3ScrollbarThemeData::default()
            }),
            ..Md3Theme::default()
        };
        let mut app = scrollbar_app(theme);
        let track = app.world_mut().spawn(ScrollbarVisibility::default()).id();
        app.update();
        let visibility = app
            .world()
            .get::<ScrollbarVisibility>(track)
            .expect("track");
        assert_eq!(visibility.mode, ScrollbarVisibilityMode::ThumbOnly);
        assert_eq!(visibility.base_thickness_px, 10.0);
        assert_eq!(visibility.thumb_color, Color::srgb_u8(0x10, 0x20, 0x30));
        assert_eq!(visibility.track_color, Color::srgb_u8(0x50, 0x60, 0x70));
        assert_eq!(visibility.min_thumb_length_px, 48.0);
    }

    #[test]
    fn scrollbar_theme_follows_scope_then_transitional_theme() {
        let global = Md3Theme {
            scrollbar_theme: Some(Md3ScrollbarThemeData {
                thickness_dp: Some(8.0),
                ..Md3ScrollbarThemeData::default()
            }),
            ..Md3Theme::default()
        };
        let scoped_theme = Md3Theme {
            scrollbar_theme: Some(Md3ScrollbarThemeData {
                thickness_dp: Some(20.0),
                ..Md3ScrollbarThemeData::default()
            }),
            ..Md3Theme::default()
        };
        // Mid-blend transitional theme: 8 -> 16 dp at t = 0.5 = 12.
        let transitional = global.clone().lerp(
            Md3Theme {
                scrollbar_theme: Some(Md3ScrollbarThemeData {
                    thickness_dp: Some(16.0),
                    ..Md3ScrollbarThemeData::default()
                }),
                ..Md3Theme::default()
            },
            0.5,
        );
        assert_eq!(
            transitional.scrollbar_theme.and_then(|t| t.thickness_dp),
            Some(12.0)
        );
        let mut app = scrollbar_app(global);
        app.insert_resource(Md3TransitionalTheme::new(transitional));
        let scope_root = app.world_mut().spawn(ThemeScope::new(scoped_theme)).id();
        let inside = app
            .world_mut()
            .spawn((ScrollbarVisibility::default(), ChildOf(scope_root)))
            .id();
        let outside = app.world_mut().spawn(ScrollbarVisibility::default()).id();
        app.update();
        let thickness = |entity: bevy::ecs::entity::Entity| {
            app.world()
                .get::<ScrollbarVisibility>(entity)
                .map(|visibility| visibility.base_thickness_px)
        };
        // Scope wins inside (20), transitional blend outside (12)
        // instead of snapping to either endpoint/global (8/16).
        assert_eq!(thickness(inside), Some(20.0));
        assert_eq!(thickness(outside), Some(12.0));
    }

    #[test]
    fn unset_scrollbar_theme_leaves_tracks_untouched() {
        let mut app = scrollbar_app(Md3Theme::default());
        let track = app.world_mut().spawn(ScrollbarVisibility::default()).id();
        let before = *app
            .world()
            .get::<ScrollbarVisibility>(track)
            .expect("track");
        app.update();
        assert_eq!(
            app.world()
                .get::<ScrollbarVisibility>(track)
                .expect("track"),
            &before
        );
    }
}

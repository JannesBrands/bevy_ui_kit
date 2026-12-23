//! Bidirectional projection between the foundation
//! [`MediaQueryData`] resource and [`Md3ViewportContext`] /
//! [`Md3Theme`] (WP-6, A5/F3/F5).
//!
//! The foundation media query is the single viewport truth; this
//! sync keeps the Md3 mirrors coherent with it without creating a
//! second writer for any field:
//!
//! **Geometry group** (`size` + `device_pixel_ratio` +
//! `view_padding` + `view_insets` + `system_gesture_insets` +
//! `display_features`): whichever side changed since the last
//! projection wins the group and is written to the other side
//! (foundation wins a same-frame tie — it is fed by the actual
//! `Window` entities, and on foldables by the platform-fed feature
//! list; WP-24-10/ADAPT-03). The Md3
//! `safe_area` field is deliberately *not* written here: it stays
//! the output of `sync_md3_viewport_context_system`, which derives
//! it from the basis/view-insets pair this projection maintains
//! (and mirrors into the foundation inset resources), so the WP-1
//! derivation keeps exactly one owner.
//!
//! **Brightness:** `platform_brightness` mirrors
//! [`Md3Theme::system_is_dark`] (the theme side wins a same-frame
//! tie — the arrow in the WP-6 plan), and a media-query host/preset
//! override flows back into `system_is_dark` when the theme side
//! did not change.
//!
//! **Text scale** (WP-7, A12): the theme's effective factor is
//! mirrored into `MediaQueryData.text_scaler` as `Linear(factor)`
//! while no host value is driven there (the theme wins a same-frame
//! tie, like brightness); a host-driven media scaler wins instead
//! and its resolved factor is mirrored back into the theme so
//! theme-side readers stay coherent. Typography and the foundation
//! `UiText` scaler sync then read the one media-query source —
//! never theme and media query at once.
//!
//! The previous pair is tracked in a [`Local`] (the WP-1
//! `PreviousInsets` pattern) so the sync's own writes are never
//! mistaken for host changes. First-frame priming: an untouched
//! (all-default) foundation group yields to a host-seeded Md3
//! context and vice versa, so the common headless host pattern
//! (insert a sized `Md3ViewportContext`, let the plugin run) seeds
//! the media query instead of being overwritten by its defaults.
//!
//! `disable_animations` and `reduce_motion` are *not* projected
//! here: `disable_animations` is host-fed on the foundation side
//! (Flutter's engine flag), while the foundation sync mirrors
//! `reduce_motion` <-> `UiMotionConfig.reduced_motion` and the
//! existing Md3 motion sync owns theme <-> motion config; the
//! theme and media-query sides converge frame-by-frame through
//! the shared motion-config pair.

use crate::foundations::breakpoints::{
    Md3ViewportContext, Md3ViewportContextComponent, SafeAreaInsets as Md3Insets,
};
use crate::foundations::theme::Md3Theme;
use bevy::ecs::change_detection::DetectChanges as _;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::window::Window;
use bevy_ui_foundation::{
    DisplayFeature, MediaQueryData, PlatformBrightness, SafeAreaInsets, TextScaler,
};

/// The projected geometry group, sanitised on extraction from
/// either side.
#[derive(Debug, Default, Clone, PartialEq)]
struct ProjectionGroup {
    size: Vec2,
    device_pixel_ratio: f32,
    view_padding: SafeAreaInsets,
    view_insets: SafeAreaInsets,
    system_gesture_insets: SafeAreaInsets,
    display_features: Vec<DisplayFeature>,
}

impl ProjectionGroup {
    /// Returns `true` when every field is at its Flutter/host
    /// default (zero size, ratio `1.0`, zero insets, no display
    /// features) — the first-frame priming signal.
    fn is_default(&self) -> bool {
        self.size == Vec2::ZERO
            && self.device_pixel_ratio.to_bits() == 1.0_f32.to_bits()
            && self.view_padding == SafeAreaInsets::default()
            && self.view_insets == SafeAreaInsets::default()
            && self.system_gesture_insets == SafeAreaInsets::default()
            && self.display_features.is_empty()
    }
}

/// Collapses a non-finite or negative logical dimension to `0.0`.
const fn sanitize_dimension(dimension: f32) -> f32 {
    if dimension.is_finite() {
        dimension.max(0.0)
    } else {
        0.0
    }
}

/// Collapses a non-finite or non-positive pixel ratio to `1.0`.
const fn sanitize_device_pixel_ratio(device_pixel_ratio: f32) -> f32 {
    if device_pixel_ratio.is_finite() && device_pixel_ratio > 0.0 {
        device_pixel_ratio
    } else {
        1.0
    }
}

/// Extracts the sanitised geometry group from the foundation media
/// query (its derived `padding` is recomputed from the basis pair
/// on every read, so only the stored groups travel).
fn group_from_media(media: &MediaQueryData) -> ProjectionGroup {
    ProjectionGroup {
        size: Vec2::new(
            sanitize_dimension(media.size.x),
            sanitize_dimension(media.size.y),
        ),
        device_pixel_ratio: sanitize_device_pixel_ratio(media.device_pixel_ratio),
        view_padding: SafeAreaInsets::new(
            media.view_padding.top,
            media.view_padding.right,
            media.view_padding.bottom,
            media.view_padding.left,
        ),
        view_insets: SafeAreaInsets::new(
            media.view_insets.top,
            media.view_insets.right,
            media.view_insets.bottom,
            media.view_insets.left,
        ),
        system_gesture_insets: SafeAreaInsets::new(
            media.system_gesture_insets.top,
            media.system_gesture_insets.right,
            media.system_gesture_insets.bottom,
            media.system_gesture_insets.left,
        ),
        display_features: sanitized_features(&media.display_features),
    }
}

/// Sanitises a host feature list for the projection (per-feature
/// repair, like the foundation `with_display_features`).
fn sanitized_features(features: &[DisplayFeature]) -> Vec<DisplayFeature> {
    features
        .iter()
        .copied()
        .map(DisplayFeature::sanitized)
        .collect()
}

/// Extracts the sanitised geometry group from the Md3 context. The
/// derived `safe_area` mirror is not part of the group (see the
/// module docs).
fn group_from_md3(viewport: &Md3ViewportContext) -> ProjectionGroup {
    ProjectionGroup {
        size: Vec2::new(
            sanitize_dimension(viewport.width_dp),
            sanitize_dimension(viewport.height_dp),
        ),
        device_pixel_ratio: sanitize_device_pixel_ratio(viewport.effective_device_pixel_ratio()),
        view_padding: SafeAreaInsets::new(
            viewport.view_padding.top,
            viewport.view_padding.right,
            viewport.view_padding.bottom,
            viewport.view_padding.left,
        ),
        view_insets: SafeAreaInsets::new(
            viewport.view_insets.top,
            viewport.view_insets.right,
            viewport.view_insets.bottom,
            viewport.view_insets.left,
        ),
        system_gesture_insets: SafeAreaInsets::new(
            viewport.system_gesture_insets.top,
            viewport.system_gesture_insets.right,
            viewport.system_gesture_insets.bottom,
            viewport.system_gesture_insets.left,
        ),
        display_features: sanitized_features(&viewport.display_features),
    }
}

/// Writes the group to the foundation media query (per-field
/// equality guards). Takes the `ResMut` itself: a plain `&mut` borrow
/// would mark the resource as changed on steady frames too.
fn apply_to_media(group: &ProjectionGroup, media: &mut ResMut<MediaQueryData>) {
    if media.size != group.size {
        media.size = group.size;
    }
    #[allow(
        clippy::float_cmp,
        reason = "exact equality is the change guard: an epsilon would rewrite the resource every frame or miss real ratio changes"
    )]
    {
        if media.device_pixel_ratio != group.device_pixel_ratio {
            media.device_pixel_ratio = group.device_pixel_ratio;
        }
    }
    if media.view_padding != group.view_padding {
        media.view_padding = group.view_padding;
    }
    if media.view_insets != group.view_insets {
        media.view_insets = group.view_insets;
    }
    if media.system_gesture_insets != group.system_gesture_insets {
        media.system_gesture_insets = group.system_gesture_insets;
    }
    if media.display_features != group.display_features {
        media.display_features.clone_from(&group.display_features);
    }
}

/// Writes the group to the Md3 context. `safe_area` is left to
/// `sync_md3_viewport_context_system` (see the module docs).
#[allow(
    clippy::float_cmp,
    reason = "exact equality is the change guard: an epsilon would rewrite the resource every frame or miss real ratio changes"
)]
fn apply_to_md3(group: &ProjectionGroup, viewport: &mut ResMut<Md3ViewportContext>) {
    if viewport.width_dp != group.size.x || viewport.height_dp != group.size.y {
        viewport.update_from_size(group.size.x, group.size.y);
    }
    if viewport.effective_device_pixel_ratio() != group.device_pixel_ratio {
        viewport.set_device_pixel_ratio(group.device_pixel_ratio);
    }
    let view_padding = Md3Insets::from_foundation(group.view_padding);
    if viewport.view_padding != view_padding {
        viewport.view_padding = view_padding;
    }
    let view_insets = Md3Insets::from_foundation(group.view_insets);
    if viewport.view_insets != view_insets {
        viewport.view_insets = view_insets;
    }
    let system_gesture_insets = Md3Insets::from_foundation(group.system_gesture_insets);
    if viewport.system_gesture_insets != system_gesture_insets {
        viewport.system_gesture_insets = system_gesture_insets;
    }
    if viewport.display_features != group.display_features {
        viewport
            .display_features
            .clone_from(&group.display_features);
    }
}

/// Converts a foundation inset quadruple into the Md3 mirror type
/// (sanitised by the Md3 constructor, like every other crossing).
trait FromFoundationInsets {
    /// Converts the quadruple.
    fn from_foundation(insets: SafeAreaInsets) -> Self;
}

impl FromFoundationInsets for Md3Insets {
    fn from_foundation(insets: SafeAreaInsets) -> Self {
        Self::new(insets.top, insets.right, insets.bottom, insets.left)
    }
}

/// Previous projected state of both sides (the anti-loop tracker):
/// after every run both groups equal the written winner, so a side
/// that changed since is exactly a host/window/foundation change.
#[doc(hidden)]
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PreviousProjection {
    initialized: bool,
    media: ProjectionGroup,
    md3: ProjectionGroup,
    media_brightness: PlatformBrightness,
    theme_dark: bool,
    media_scaler: TextScaler,
    theme_scale: f32,
}

/// Projects the geometry group, platform brightness, and text
/// scale between the foundation [`MediaQueryData`] and the Md3
/// mirrors bidirectionally (see the module docs for the winner
/// rules).
///
/// Registered in `Md3CorePlugin`'s `Update` chain directly after
/// `sync_md3_viewport_context_system`, so the Md3 inset derivation
/// (which owns `safe_area` and the foundation inset resources)
/// settles in the same frame. Requires the foundation
/// [`MediaQueryData`] resource (the foundation plugin registers it;
/// standalone scheduling must insert it first).
pub fn sync_md3_media_query_projection_system(
    mut media: ResMut<MediaQueryData>,
    mut viewport: ResMut<Md3ViewportContext>,
    mut theme: ResMut<Md3Theme>,
    mut previous: Local<PreviousProjection>,
) {
    let media_group = group_from_media(&media);
    let md3_group = group_from_md3(&viewport);

    let winner = if !previous.initialized {
        // First frame: a default side yields to a seeded side; when
        // both are seeded (or both default) the foundation wins.
        if media_group.is_default() && !md3_group.is_default() {
            md3_group
        } else {
            media_group
        }
    } else if media_group != previous.media {
        media_group
    } else if md3_group != previous.md3 {
        md3_group
    } else {
        previous.media.clone()
    };
    apply_to_media(&winner, &mut media);
    apply_to_md3(&winner, &mut viewport);

    let theme_brightness = PlatformBrightness::from_system_is_dark(theme.system_is_dark);
    let winner_brightness = if !previous.initialized {
        // Theme feeds the media query (the plan's arrow), except a
        // media query seeded Dark against a default-unseeded theme
        // is honoured as the host override it is.
        if media.platform_brightness.is_dark() && !theme.system_is_dark {
            PlatformBrightness::Dark
        } else {
            theme_brightness
        }
    } else if theme.system_is_dark != previous.theme_dark {
        theme_brightness
    } else if media.platform_brightness != previous.media_brightness {
        media.platform_brightness
    } else {
        previous.media_brightness
    };
    if media.platform_brightness != winner_brightness {
        media.platform_brightness = winner_brightness;
    }
    if theme.system_is_dark != winner_brightness.is_dark() {
        theme.system_is_dark = winner_brightness.is_dark();
    }

    // Text scale (WP-7, A12): theme factor <-> media-query scaler,
    // with the brightness winner rules (theme wins ties; a seeded
    // non-default media value against a default theme factor is
    // honoured on the first frame).
    let theme_scale = theme.effective_text_scale();
    let media_scaler = media.text_scaler.sanitized();
    let winner_scaler = if !previous.initialized {
        if media_scaler != TextScaler::linear(1.0) && theme_scale.to_bits() == 1.0_f32.to_bits() {
            media_scaler
        } else {
            TextScaler::linear(theme_scale)
        }
    } else if theme_scale.to_bits() != previous.theme_scale.to_bits() {
        TextScaler::linear(theme_scale)
    } else if media_scaler != previous.media_scaler {
        media_scaler
    } else {
        previous.media_scaler.clone()
    };
    if media.text_scaler != winner_scaler {
        media.text_scaler = winner_scaler.clone();
    }
    // Mirror the resolved factor back so theme-side readers
    // (`scaled_sp`, `clamped_text_scale`) stay coherent with a
    // host-driven media scaler.
    let winner_factor = winner_scaler.resolve_factor(1.0);
    if theme.effective_text_scale().to_bits() != winner_factor.to_bits() {
        theme.set_text_scale(winner_factor);
    }

    *previous = PreviousProjection {
        initialized: true,
        media: winner.clone(),
        md3: winner,
        media_brightness: winner_brightness,
        theme_dark: winner_brightness.is_dark(),
        media_scaler: winner_scaler,
        theme_scale: winner_factor,
    };
}

/// Publishes a per-window [`Md3ViewportContextComponent`] on every
/// window entity (WP-24-3/ADAPT-04).
///
/// The Md3 analogue of the foundation's
/// `sync_media_query_window_components_system`: each window carries
/// its own context component (Flutter's per-view
/// `MediaQueryData.fromView`, `media_query.dart:324-375`) derived
/// from that window's logical size and scale factor, so a subtree
/// rooted at a secondary window resolves its viewport from the
/// window entity via `nearest_viewport_context` instead of the
/// primary resource. The inset groups and display features mirror
/// the [`Md3ViewportContext`] resource (the single host-fed inset /
/// foldable source — Bevy exposes no per-window keyboard/notch
/// insets or hinge reports on desktop; WP-24-10/ADAPT-03), with
/// `safe_area` re-derived as `padding()` so the component is
/// internally coherent. Targets are every
/// `Changed<Window>` plus, when the resource itself changed, every
/// window, so an inset change reaches secondary windows in the
/// same frame; writes are equality-guarded. Registered by
/// `Md3CorePlugin` directly after
/// [`sync_md3_media_query_projection_system`] and before the
/// safe-area fold that reads the nearest context.
pub fn sync_md3_window_viewport_contexts_system(
    mut commands: Commands,
    viewport: Res<Md3ViewportContext>,
    windows: Query<(Entity, &Window), Changed<Window>>,
    all_windows: Query<(Entity, &Window)>,
    mut contexts: Query<&mut Md3ViewportContextComponent>,
) {
    let refresh_all = viewport.is_changed();
    let mut targets: Vec<(Entity, f32, f32, f32)> = windows
        .iter()
        .map(|(entity, window)| {
            (
                entity,
                window.width(),
                window.height(),
                window.scale_factor(),
            )
        })
        .collect();
    if refresh_all {
        for (entity, window) in all_windows.iter() {
            if targets.iter().all(|(known, ..)| *known != entity) {
                targets.push((
                    entity,
                    window.width(),
                    window.height(),
                    window.scale_factor(),
                ));
            }
        }
    }
    let view_padding = viewport.view_padding_basis();
    let view_insets = viewport.view_insets;
    let system_gesture_insets = viewport.system_gesture_insets;
    let display_features = viewport.display_features.clone();
    for (entity, width_dp, height_dp, scale_factor) in targets {
        let mut derived = Md3ViewportContext::new(width_dp, height_dp)
            .with_device_pixel_ratio(scale_factor)
            .with_view_padding(view_padding)
            .with_view_insets(view_insets)
            .with_system_gesture_insets(system_gesture_insets)
            .with_display_features(display_features.clone());
        derived.safe_area = derived.padding();
        match contexts.get_mut(entity) {
            Ok(mut existing) => {
                if existing.0 != derived {
                    existing.0 = derived;
                }
            }
            Err(_) => {
                commands
                    .entity(entity)
                    .insert(Md3ViewportContextComponent(derived));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::sync_md3_media_query_projection_system;
    use crate::foundations::breakpoints::{Md3ViewportContext, SafeAreaInsets as Md3Insets};
    use crate::foundations::theme::Md3Theme;
    use bevy::app::{App, Update};
    use bevy::ecs::schedule::IntoScheduleConfigs;
    use bevy::math::Vec2;
    use bevy_ui_foundation::{
        MediaQueryData, PlatformBrightness, SafeAreaInsets, TextScaler, ViewInsets,
        ViewPaddingInsets,
    };

    fn projection_app(media: MediaQueryData, viewport: Md3ViewportContext) -> App {
        let mut app = App::new();
        app.insert_resource(media)
            .insert_resource(viewport)
            .insert_resource(Md3Theme::default())
            .add_systems(Update, sync_md3_media_query_projection_system);
        app
    }

    fn seeded_media() -> MediaQueryData {
        MediaQueryData::new(Vec2::new(800.0, 600.0), 2.0)
            .with_view_padding(SafeAreaInsets::new(24.0, 0.0, 34.0, 12.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0))
            .with_system_gesture_insets(SafeAreaInsets::new(0.0, 0.0, 12.0, 0.0))
    }

    #[test]
    fn foundation_group_projects_to_md3_context() {
        let mut app = projection_app(seeded_media(), Md3ViewportContext::default());
        app.update();
        let viewport = app.world().resource::<Md3ViewportContext>();
        assert_eq!((viewport.width_dp, viewport.height_dp), (800.0, 600.0));
        assert_eq!(viewport.device_pixel_ratio, 2.0);
        assert_eq!(viewport.scale_factor(), 2.0);
        assert_eq!(viewport.view_padding, Md3Insets::new(24.0, 0.0, 34.0, 12.0));
        assert_eq!(viewport.view_insets.bottom, 300.0);
        assert_eq!(viewport.system_gesture_insets.bottom, 12.0);
        // The foundation side is untouched by its own projection.
        let media = app.world().resource::<MediaQueryData>();
        assert_eq!(media.size, Vec2::new(800.0, 600.0));
        assert_eq!(media.padding().bottom, 0.0);
    }

    #[test]
    fn md3_host_seed_projects_to_foundation_on_first_frame() {
        // Headless hosts seed `Md3ViewportContext` directly (the
        // pre-WP-6 pattern); the untouched media-query defaults must
        // not overwrite that seed.
        let viewport = Md3ViewportContext::new(1000.0, 700.0)
            .with_device_pixel_ratio(1.5)
            .with_view_padding(Md3Insets::new(0.0, 0.0, 34.0, 0.0))
            .with_view_insets(Md3Insets::new(0.0, 0.0, 300.0, 0.0));
        let mut app = projection_app(MediaQueryData::default(), viewport);
        app.update();
        let media = app.world().resource::<MediaQueryData>();
        assert_eq!(media.size, Vec2::new(1000.0, 700.0));
        assert_eq!(media.device_pixel_ratio, 1.5);
        assert_eq!(media.view_padding.bottom, 34.0);
        assert_eq!(media.padding().bottom, 0.0);
        assert_eq!(
            app.world().resource::<Md3ViewportContext>().width_dp,
            1000.0,
            "the Md3 seed itself is unchanged"
        );
    }

    #[test]
    fn mid_run_host_overrides_win_on_either_side() {
        let mut app = projection_app(seeded_media(), Md3ViewportContext::default());
        app.update();

        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .update_from_size(500.0, 400.0);
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().size,
            Vec2::new(500.0, 400.0),
            "the Md3 host override reaches the media query"
        );

        app.world_mut().resource_mut::<MediaQueryData>().size = Vec2::new(320.0, 240.0);
        app.update();
        let viewport = app.world().resource::<Md3ViewportContext>();
        assert_eq!(
            (viewport.width_dp, viewport.height_dp),
            (320.0, 240.0),
            "and back: the foundation side wins its own change"
        );
    }

    #[test]
    fn system_gesture_insets_project_both_ways() {
        let mut app = projection_app(seeded_media(), Md3ViewportContext::default());
        app.update();
        assert_eq!(
            app.world()
                .resource::<Md3ViewportContext>()
                .system_gesture_insets
                .bottom,
            12.0
        );
        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .system_gesture_insets = Md3Insets::new(0.0, 0.0, 20.0, 0.0);
        app.update();
        assert_eq!(
            app.world()
                .resource::<MediaQueryData>()
                .system_gesture_insets
                .bottom,
            20.0
        );
    }

    #[test]
    fn display_features_project_between_foundation_and_md3_both_ways() {
        // WP-24-10/ADAPT-03: the hinge list rides the geometry
        // group — foundation-seeded features land on the Md3
        // context, an Md3 posture update reaches the media query,
        // and a foundation update wins back, with no change churn
        // on steady frames.
        use bevy_ui_foundation::{
            DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect,
        };

        let hinge = DisplayFeature::new(
            DisplayRect::new(390.0, 0.0, 410.0, 600.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        );
        let media = seeded_media().with_display_features(vec![hinge]);
        let mut app = projection_app(media, Md3ViewportContext::default());
        app.update();
        assert_eq!(
            app.world()
                .resource::<Md3ViewportContext>()
                .display_features,
            vec![hinge],
            "foundation features project onto the Md3 context"
        );
        // Steady frame: nothing rewrites (the anti-loop tracker
        // treats the projection's own writes as settled).
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().display_features,
            vec![hinge]
        );

        // Posture change driven from the Md3 side reaches the
        // foundation media query (half-opened fold, Flutter's
        // zero-height posture case).
        let fold = DisplayFeature::new(
            DisplayRect::new(0.0, 300.0, 800.0, 600.0),
            DisplayFeatureType::Fold,
            DisplayFeatureState::PostureHalfOpened,
        );
        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .display_features = vec![fold];
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().display_features,
            vec![fold],
            "the Md3-side posture update reaches the media query"
        );

        // And back: a foundation-side clear empties the Md3 context.
        app.world_mut()
            .resource_mut::<MediaQueryData>()
            .display_features = Vec::new();
        app.update();
        assert_eq!(
            app.world()
                .resource::<Md3ViewportContext>()
                .display_features,
            Vec::new(),
            "the foundation-side clear reaches the Md3 context"
        );
    }

    #[test]
    fn md3_seeded_display_features_win_the_first_frame() {
        // Headless hosts seed the hinge on the Md3 context only;
        // the untouched media-query default (no features) must not
        // erase that seed on frame one.
        use bevy_ui_foundation::{
            DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect,
        };

        let hinge = DisplayFeature::new(
            DisplayRect::new(790.0, 0.0, 810.0, 900.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        );
        let viewport = Md3ViewportContext::new(1600.0, 900.0).with_display_features(vec![hinge]);
        let mut app = projection_app(MediaQueryData::default(), viewport);
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().display_features,
            vec![hinge]
        );
        assert_eq!(
            app.world()
                .resource::<Md3ViewportContext>()
                .effective_width_breakpoint(),
            crate::foundations::breakpoints::Breakpoint::Medium,
            "the projected hinge immediately classifies the usable width"
        );
    }

    #[test]
    fn platform_brightness_follows_system_is_dark_and_back() {
        // F5 wiring: `platform_brightness` <- `Md3Theme.system_is_dark`
        // (`theme.rs:349`), with a media-query override flowing back
        // when the theme side did not change.
        let mut app = projection_app(seeded_media(), Md3ViewportContext::default());
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().platform_brightness,
            PlatformBrightness::Light
        );

        app.world_mut()
            .resource_mut::<Md3Theme>()
            .set_system_is_dark(true);
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().platform_brightness,
            PlatformBrightness::Dark,
            "the theme drives the media query"
        );

        app.world_mut()
            .resource_mut::<MediaQueryData>()
            .platform_brightness = PlatformBrightness::Light;
        app.update();
        assert!(
            !app.world().resource::<Md3Theme>().system_is_dark,
            "the media-query override drives the theme back"
        );
    }

    #[test]
    fn seeded_dark_media_query_is_honoured_on_first_frame() {
        let media = MediaQueryData::default().with_platform_brightness(PlatformBrightness::Dark);
        let mut app = projection_app(media, Md3ViewportContext::default());
        app.update();
        assert!(app.world().resource::<Md3Theme>().system_is_dark);
        assert_eq!(
            app.world().resource::<MediaQueryData>().platform_brightness,
            PlatformBrightness::Dark
        );
    }

    #[test]
    fn theme_text_scale_projects_to_media_query() {
        // WP-7/A12 legacy path: a theme-only host keeps scaling
        // through the one media-query source (typography reads the
        // media query, the theme factor is mirrored into it).
        let mut app = projection_app(seeded_media(), Md3ViewportContext::default());
        app.update();
        app.world_mut()
            .resource_mut::<Md3Theme>()
            .set_text_scale(2.0);
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().text_scaler,
            TextScaler::linear(2.0)
        );
    }

    #[test]
    fn driven_media_scaler_wins_and_mirrors_back_to_theme() {
        let mut app = projection_app(seeded_media(), Md3ViewportContext::default());
        app.update();
        app.world_mut().resource_mut::<MediaQueryData>().text_scaler = TextScaler::linear(2.5);
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().text_scaler,
            TextScaler::linear(2.5),
            "the driven media value is kept"
        );
        assert_eq!(
            app.world().resource::<Md3Theme>().effective_text_scale(),
            2.5,
            "the resolved factor mirrors back to the theme"
        );

        // A later theme change wins again (the legacy override path).
        app.world_mut()
            .resource_mut::<Md3Theme>()
            .set_text_scale(0.5);
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().text_scaler,
            TextScaler::linear(0.5)
        );
    }

    #[test]
    fn seeded_media_scaler_is_honoured_on_first_frame() {
        let media = MediaQueryData::default().with_text_scaler(TextScaler::linear(2.0));
        let mut app = projection_app(media, Md3ViewportContext::default());
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().text_scaler,
            TextScaler::linear(2.0)
        );
        assert_eq!(
            app.world().resource::<Md3Theme>().effective_text_scale(),
            2.0
        );
    }

    #[test]
    fn keyboard_cycle_is_stable_across_all_three_syncs() {
        // Full WP-1/WP-6 loop in plugin order (foundation media sync,
        // Md3 viewport sync, projection): the keyboard basis must
        // survive every frame with no shrink loop, and closing the
        // keyboard restores the derived padding everywhere.
        let mut app = App::new();
        app.insert_resource(MediaQueryData::default())
            .insert_resource(Md3ViewportContext::new(400.0, 800.0))
            .insert_resource(Md3Theme::default())
            .insert_resource(SafeAreaInsets::default())
            .insert_resource(ViewPaddingInsets::new(0.0, 0.0, 34.0, 0.0))
            .insert_resource(ViewInsets::new(0.0, 0.0, 300.0, 0.0))
            .insert_resource(bevy_ui_foundation::GestureConfig::default())
            .insert_resource(bevy_ui_foundation::UiMotionConfig::default())
            .add_systems(
                Update,
                (
                    bevy_ui_foundation::sync_media_query_system,
                    crate::sync_md3_viewport_context_system,
                    sync_md3_media_query_projection_system,
                )
                    .chain(),
            );
        for _frame in 0..3 {
            app.update();
            let media = app.world().resource::<MediaQueryData>();
            assert_eq!(media.view_padding.bottom, 34.0, "MQ basis survives");
            assert_eq!(media.padding().bottom, 0.0);
            let viewport = app.world().resource::<Md3ViewportContext>();
            assert_eq!(viewport.view_padding.bottom, 34.0, "Md3 basis survives");
            assert_eq!(viewport.view_insets.bottom, 300.0);
            assert_eq!(viewport.safe_area.bottom, 0.0, "Md3 derived padding");
            assert_eq!(
                app.world().resource::<ViewPaddingInsets>().bottom,
                34.0,
                "foundation basis survives"
            );
        }

        app.world_mut()
            .resource_mut::<ViewInsets>()
            .set(0.0, 0.0, 0.0, 0.0);
        app.update();
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().padding().bottom,
            34.0
        );
        let viewport = app.world().resource::<Md3ViewportContext>();
        assert_eq!(viewport.padding().bottom, 34.0);
        assert_eq!(viewport.safe_area.bottom, 34.0);
    }

    #[test]
    fn per_window_contexts_carry_their_own_size_and_the_resource_insets() {
        use super::sync_md3_window_viewport_contexts_system;
        use crate::foundations::breakpoints::Md3ViewportContextComponent;
        use bevy::window::{PrimaryWindow, Window};

        // ADAPT-04: every window entity carries its own context
        // (Flutter's per-view `MediaQueryData.fromView`,
        // `media_query.dart:324-375`); the inset groups mirror the
        // host-fed resource and refresh onto secondary windows when
        // the resource changes.
        fn test_window(width: f32, height: f32, scale_factor: f32) -> Window {
            let mut window = Window::default();
            window.resolution.set_scale_factor(scale_factor);
            window.resolution.set(width, height);
            window
        }

        let hinge = bevy_ui_foundation::DisplayFeature::new(
            bevy_ui_foundation::DisplayRect::new(390.0, 0.0, 410.0, 600.0),
            bevy_ui_foundation::DisplayFeatureType::Hinge,
            bevy_ui_foundation::DisplayFeatureState::Unknown,
        );
        let mut app = App::new();
        app.insert_resource(
            Md3ViewportContext::new(800.0, 600.0)
                .with_view_padding(Md3Insets::new(24.0, 0.0, 34.0, 12.0))
                .with_display_features(vec![hinge]),
        )
        .add_systems(Update, sync_md3_window_viewport_contexts_system);
        let primary = app
            .world_mut()
            .spawn((test_window(800.0, 600.0, 2.0), PrimaryWindow))
            .id();
        let secondary = app.world_mut().spawn(test_window(400.0, 300.0, 1.0)).id();
        app.update();

        let context_of = |app: &App, entity: bevy::ecs::entity::Entity| {
            app.world()
                .get::<Md3ViewportContextComponent>(entity)
                .map(|component| component.0.clone())
        };
        let primary_context = context_of(&app, primary).unwrap_or_default();
        assert_eq!(
            (primary_context.width_dp, primary_context.height_dp),
            (800.0, 600.0)
        );
        assert_eq!(primary_context.effective_device_pixel_ratio(), 2.0);
        assert_eq!(primary_context.view_padding.bottom, 34.0);
        assert_eq!(primary_context.safe_area.bottom, 34.0);
        let secondary_context = context_of(&app, secondary).unwrap_or_default();
        assert_eq!(
            (secondary_context.width_dp, secondary_context.height_dp),
            (400.0, 300.0),
            "the secondary window carries its own size"
        );
        assert_eq!(secondary_context.view_padding.bottom, 34.0);
        // WP-24-10/ADAPT-03: the resource's display features mirror
        // onto every window component (the single host-fed foldable
        // source), so a secondary window's subtree resolves the
        // same hinge as the primary's.
        assert_eq!(primary_context.display_features, vec![hinge]);
        assert_eq!(secondary_context.display_features, vec![hinge]);

        // Keyboard opens on the resource: both window components
        // refresh their view insets and derived safe area.
        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .view_insets = Md3Insets::new(0.0, 0.0, 300.0, 0.0);
        app.update();
        let secondary_context = context_of(&app, secondary).unwrap_or_default();
        assert_eq!(secondary_context.view_insets.bottom, 300.0);
        assert_eq!(secondary_context.safe_area.bottom, 0.0);
        assert_eq!(
            secondary_context.view_padding.bottom, 34.0,
            "basis survives"
        );
    }

    #[test]
    fn viewport_resource_falls_back_to_the_first_window_without_a_primary() {
        use bevy::window::{PrimaryWindow, Window};

        // ADAPT-04 fallback parity with the foundation sync: with no
        // primary window the first changed window drives the
        // resource; once a primary exists, secondary resizes never
        // rewrite it.
        fn test_window(width: f32, height: f32) -> Window {
            let mut window = Window::default();
            window.resolution.set(width, height);
            window
        }

        let mut app = App::new();
        app.insert_resource(Md3ViewportContext::default())
            .add_systems(Update, crate::sync_md3_viewport_context_system);
        let _only = app.world_mut().spawn(test_window(640.0, 480.0)).id();
        app.update();
        let viewport = app.world().resource::<Md3ViewportContext>();
        assert_eq!((viewport.width_dp, viewport.height_dp), (640.0, 480.0));

        let _primary = app
            .world_mut()
            .spawn((test_window(800.0, 600.0), PrimaryWindow))
            .id();
        let secondary = app.world_mut().spawn(test_window(400.0, 300.0)).id();
        app.update();
        if let Some(mut window) = app.world_mut().get_mut::<Window>(secondary) {
            window.resolution.set(320.0, 240.0);
        }
        app.update();
        let viewport = app.world().resource::<Md3ViewportContext>();
        assert_eq!(
            (viewport.width_dp, viewport.height_dp),
            (800.0, 600.0),
            "the primary wins; the secondary resize is ignored"
        );
    }
}

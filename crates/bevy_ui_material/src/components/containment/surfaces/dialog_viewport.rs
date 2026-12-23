//! Dialog viewport sync: view insets, safe area, and alignment.
//!
//! Flutter's `Dialog` builds its effective padding as
//! `MediaQuery.viewInsetsOf(context) + (insetPadding ?? ...)`
//! (`dialog.dart:268`) and animates it through
//! `AnimatedPadding(duration: insetAnimationDuration, curve:
//! insetAnimationCurve)` (`dialog.dart:306-310`), while `DialogRoute`
//! wraps the dialog in a `SafeArea` when `useSafeArea` is true (the
//! route default, `dialog.dart:1827,1844-1846`). Until now this crate
//! only spawned the static authored inset, so a dialog on a
//! keyboard/notch device sat under the system UI.
//!
//! [`Md3DialogViewportPolicy`] carries the dialog's authored base inset
//! and its safe-area gate on the surface; [`sync_md3_dialog_viewport_system`]
//! (registered by `Md3ContainmentPlugin`, ordered after the core
//! safe-area fold and the foundation display-feature publication, so it
//! always sees the final published child media query of the frame)
//! derives the effective inset per edge — base + `viewInsets` + safe
//! area when the gate is on, every term sanitised — from the ambient
//! [`MediaQueryDataComponent`] above the surface (the route's Foundation
//! `DisplayFeatureSubScreen` wrapper publishes the
//! `remove_display_features`-reduced query there, ADAPT-29) and, only
//! when the target moved by more than the epsilon, inserts a replacement
//! [`Md3DialogInsetPadding`]. The existing insert hook then retargets
//! the scrim's `AnimatedPaddingState` on the dialog's own
//! duration/curve clock, so no new animation path exists. With no
//! published media query (or zero insets) the derived inset is the
//! authored base and nothing is rewritten: the spawn stays
//! byte-identical. Because the derivation always starts from the
//! captured base — never from the previous target — repeated syncs
//! cannot accumulate insets. The sub-screen placement itself is the
//! wrapper's `Node.padding` (Flutter's `Padding` composition); this
//! policy no longer adds sub-screen gaps of its own (ADAPT-29).
//!
//! The sync also publishes the dialog's consumed child media query on
//! the surface (route `SafeArea` padding when enabled, then
//! `removeViewInsets`, ADAPT-31): the surface's own component is for
//! descendants, while inset derivation reads strictly from ancestors.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::ui::{AlignItems, JustifyContent};
use bevy_ui_foundation::layout::UiRect as EdgeFlags;
use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent, nearest_media_query};

use crate::core::layout::Md3EdgeInsets;
use crate::foundations::safe_area_sync::sanitize_safe_area_inset;

use super::scrim::Md3DialogInsetPadding;

/// Smallest effective-inset change (per edge, in `dp`) the viewport sync
/// acts on. Sub-hundredth-of-a-pixel jitter from window-derived insets
/// must not restart the 100 ms `AnimatedPadding` retarget every frame.
pub(crate) const DIALOG_VIEWPORT_EPSILON_DP: f32 = 0.01;

/// Where a dialog aligns inside its scrim.
///
/// Flutter's free `AlignmentGeometry` (`dialog.dart:82,234-240`) is
/// deliberately not reproduced: the scrim is a `bevy_ui` flex row, so
/// the nine canonical positions map onto `JustifyContent` (horizontal)
/// and `AlignItems` (vertical) — see
/// [`Md3DialogAlignment::justify_content`] /
/// [`Md3DialogAlignment::align_items`].
///
/// The default is [`Self::Center`], matching `Alignment.center` in
/// Flutter's M3 dialog defaults (`dialog.dart:1964`
/// `alignment: Alignment.center`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3DialogAlignment {
    /// Top-left corner (`Alignment.topLeft`).
    TopLeft,
    /// Top edge, centred horizontally (`Alignment.topCenter`).
    TopCenter,
    /// Top-right corner (`Alignment.topRight`).
    TopRight,
    /// Left edge, centred vertically (`Alignment.centerLeft`).
    CenterLeft,
    /// Centre of the scrim (`Alignment.center`, the Flutter default).
    #[default]
    Center,
    /// Right edge, centred vertically (`Alignment.centerRight`).
    CenterRight,
    /// Bottom-left corner (`Alignment.bottomLeft`).
    BottomLeft,
    /// Bottom edge, centred horizontally (`Alignment.bottomCenter`).
    BottomCenter,
    /// Bottom-right corner (`Alignment.bottomRight`).
    BottomRight,
}

impl Md3DialogAlignment {
    /// Every alignment in reading order (top row first).
    pub const ALL: [Self; 9] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::CenterLeft,
        Self::Center,
        Self::CenterRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    /// Horizontal placement for the (row-direction) scrim: start, centre,
    /// or end along the main axis.
    #[must_use]
    pub const fn justify_content(self) -> JustifyContent {
        match self {
            Self::TopLeft | Self::CenterLeft | Self::BottomLeft => JustifyContent::FlexStart,
            Self::TopCenter | Self::Center | Self::BottomCenter => JustifyContent::Center,
            Self::TopRight | Self::CenterRight | Self::BottomRight => JustifyContent::FlexEnd,
        }
    }

    /// Vertical placement for the (row-direction) scrim: start, centre,
    /// or end along the cross axis.
    #[must_use]
    pub const fn align_items(self) -> AlignItems {
        match self {
            Self::TopLeft | Self::TopCenter | Self::TopRight => AlignItems::FlexStart,
            Self::CenterLeft | Self::Center | Self::CenterRight => AlignItems::Center,
            Self::BottomLeft | Self::BottomCenter | Self::BottomRight => AlignItems::FlexEnd,
        }
    }

    /// Returns `true` for the centred default placement.
    #[must_use]
    pub const fn is_center(self) -> bool {
        matches!(self, Self::Center)
    }
}

/// Per-dialog viewport policy spawned on every dialog surface.
///
/// `base_inset` is the resolved authored inset (the builder's explicit
/// `inset_padding`, otherwise the kind default — `ZERO` for full-screen
/// dialogs, whose Flutter `insetPadding` is `EdgeInsets.zero`); it never
/// changes at runtime, which is what keeps the sync accumulation-free.
///
/// `use_safe_area` mirrors `DialogRoute.useSafeArea` (default `true`,
/// `dialog.dart:1827`): the `SafeArea` wrapper only, because the
/// `viewInsets` term always applies (`dialog.dart:268`).
///
/// `synced_inset` is the last effective inset this policy pushed into
/// [`Md3DialogInsetPadding`].
///
/// The sync compares against it — not against the component's current
/// target — so a host that inserts its own `Md3DialogInsetPadding`
/// replacement (the documented manual retarget path) is never fought by
/// the next frame's sync; only an actual media-query change moves the
/// target again.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3DialogViewportPolicy {
    /// Authored inset the media-query terms are added to.
    pub base_inset: Md3EdgeInsets,
    /// Whether the child media query's `padding()` is added
    /// (`useSafeArea`).
    pub use_safe_area: bool,
    /// Last effective inset pushed by the sync (starts at the base).
    pub synced_inset: Md3EdgeInsets,
}

impl Md3DialogViewportPolicy {
    /// Creates a policy for a resolved base inset and safe-area gate.
    #[must_use]
    pub(crate) const fn new(base_inset: Md3EdgeInsets, use_safe_area: bool) -> Self {
        Self {
            base_inset,
            use_safe_area,
            synced_inset: base_inset,
        }
    }

    /// Resolves the effective inset for `media` (see module docs).
    ///
    /// With no published media query the result is the sanitised base,
    /// so a headless/manual host keeps the authored spawn geometry
    /// exactly.
    #[must_use]
    pub(crate) fn effective_inset(self, media: Option<&MediaQueryData>) -> Md3EdgeInsets {
        effective_dialog_inset(self.base_inset, media, self.use_safe_area)
    }

    /// Returns `true` when `effective` differs from the last synced
    /// inset by more than the viewport epsilon.
    #[must_use]
    pub(crate) const fn needs_retarget(self, effective: Md3EdgeInsets) -> bool {
        inset_moved_beyond_epsilon(effective, self.synced_inset)
    }
}

/// Resolves a dialog's effective inset for one media-query state.
///
/// Per edge: sanitised `base` + the published child media query's
/// `view_insets` + its derived `padding()` (only when `use_safe_area`).
///
/// Mirrors Flutter's
/// `effectivePadding = MediaQuery.viewInsetsOf(context) + insetPadding`
/// (`dialog.dart:268`) inside the route's `SafeArea`
/// (`dialog.dart:1844-1846`): the route's Foundation
/// `DisplayFeatureSubScreen` wrapper publishes the
/// `remove_display_features`-reduced query on the child, so the avoided
/// sub-screen cuts are already subtracted and the wrapper's padding owns
/// the sub-screen placement (ADAPT-29; no sub-screen gap is added here).
///
/// Sanitisation collapses non-finite/negative edges to `0.0`, so a
/// corrupt host write can never poison the scrim padding.
#[must_use]
pub(crate) fn effective_dialog_inset(
    base_inset: Md3EdgeInsets,
    media: Option<&MediaQueryData>,
    use_safe_area: bool,
) -> Md3EdgeInsets {
    let sanitized = media.cloned().map(MediaQueryData::sanitized);
    let (view_top, view_right, view_bottom, view_left) =
        sanitized.as_ref().map_or((0.0, 0.0, 0.0, 0.0), |query| {
            (
                sanitize_safe_area_inset(query.view_insets.top),
                sanitize_safe_area_inset(query.view_insets.right),
                sanitize_safe_area_inset(query.view_insets.bottom),
                sanitize_safe_area_inset(query.view_insets.left),
            )
        });
    let (safe_top, safe_right, safe_bottom, safe_left) = match (&sanitized, use_safe_area) {
        (Some(query), true) => {
            let padding = query.padding();
            (
                sanitize_safe_area_inset(padding.top),
                sanitize_safe_area_inset(padding.right),
                sanitize_safe_area_inset(padding.bottom),
                sanitize_safe_area_inset(padding.left),
            )
        }
        _ => (0.0, 0.0, 0.0, 0.0),
    };
    Md3EdgeInsets::new(
        sanitize_safe_area_inset(base_inset.top) + view_top + safe_top,
        sanitize_safe_area_inset(base_inset.right) + view_right + safe_right,
        sanitize_safe_area_inset(base_inset.bottom) + view_bottom + safe_bottom,
        sanitize_safe_area_inset(base_inset.left) + view_left + safe_left,
    )
}

/// Returns `true` when any edge of `a` differs from `b` by more than the
/// viewport epsilon.
const fn inset_moved_beyond_epsilon(a: Md3EdgeInsets, b: Md3EdgeInsets) -> bool {
    (a.top - b.top).abs() > DIALOG_VIEWPORT_EPSILON_DP
        || (a.right - b.right).abs() > DIALOG_VIEWPORT_EPSILON_DP
        || (a.bottom - b.bottom).abs() > DIALOG_VIEWPORT_EPSILON_DP
        || (a.left - b.left).abs() > DIALOG_VIEWPORT_EPSILON_DP
}

/// Reduces a dialog child media query by the insets the dialog route
/// consumes (ADAPT-31).
///
/// Flutter's `DialogRoute` wraps the dialog in `SafeArea` when
/// `useSafeArea` is true (removing `padding`/reducing `viewPadding` on all
/// edges, `dialog.dart:1844-1846`, `widgets/safe_area.dart:121-136`), and
/// `Dialog.build` always wraps its content in `MediaQuery.removeViewInsets`
/// (`dialog.dart:310-315`).
///
/// The dialog surface publishes the remainder to its descendants so a
/// nested `SafeAreaNode`/`Scaffold` does not add the already-consumed
/// system insets a second time.
#[must_use]
pub(crate) fn consumed_dialog_media_query(
    media: &MediaQueryData,
    use_safe_area: bool,
) -> MediaQueryData {
    let mut reduced = media.clone().sanitized();
    if use_safe_area {
        reduced = reduced.remove_padding(EdgeFlags::all(true));
    }
    reduced.remove_view_insets(EdgeFlags::all(true))
}

/// Keeps every spawned dialog's [`Md3DialogInsetPadding`] target in step
/// with its route's published child media query, and publishes the
/// consumed child media query onto the dialog surface (ADAPT-31).
///
/// Runs in `Update` ordered after `sync_md3_safe_area_system` and the
/// foundation display-feature publication (registered by
/// `Md3ContainmentPlugin`), so it reads the frame's final reduced inset
/// values.
///
/// For each [`Md3DialogViewportPolicy`] carrier the effective inset is
/// derived from the captured base (never from the previous target, so
/// repeated runs cannot accumulate) and a replacement inset state —
/// preserving the dialog's own duration and curve — is inserted only when
/// it moved beyond [`DIALOG_VIEWPORT_EPSILON_DP`] from the last inset this
/// policy synced.
///
/// The insert hook in `scrim.rs` then retargets the scrim's animated
/// padding (100 ms `Curves.decelerate` by default; `Duration.zero` for
/// full-screen dialogs snaps, and Reduced Motion snaps through
/// `UiMotionConfig`).
///
/// Without a published media query the derived inset equals the base and
/// nothing is written.
///
/// The ambient media query is read strictly from the surface's ancestors
/// (the route wrapper): the surface's own published component is the
/// child-facing consumed query and must never feed its own inset fold.
pub(crate) fn sync_md3_dialog_viewport_system(
    media_components: Query<&MediaQueryDataComponent>,
    fallback_media: Option<Res<MediaQueryData>>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
    mut query: Query<(Entity, &mut Md3DialogViewportPolicy, &Md3DialogInsetPadding)>,
) {
    let fallback = fallback_media.as_deref().cloned();
    for (entity, mut policy, inset) in &mut query {
        let parent = parents.get(entity).ok().map(ChildOf::parent);
        let media = parent
            .and_then(|parent| nearest_media_query(parent, &media_components, &parents))
            .or_else(|| fallback.clone());
        let effective = policy.effective_inset(media.as_ref());
        if policy.needs_retarget(effective) {
            policy.synced_inset = effective;
            commands.entity(entity).insert(inset.retargeted(effective));
        }
        if let Some(ambient) = media.as_ref() {
            let reduced = consumed_dialog_media_query(ambient, policy.use_safe_area);
            let changed = media_components
                .get(entity)
                .map_or(true, |existing| existing.0.clone().sanitized() != reduced);
            if changed {
                commands
                    .entity(entity)
                    .insert(MediaQueryDataComponent::new(reduced));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Md3DialogAlignment, Md3DialogViewportPolicy, consumed_dialog_media_query,
        effective_dialog_inset, inset_moved_beyond_epsilon,
    };
    use crate::core::layout::Md3EdgeInsets;
    use crate::foundations::breakpoints::{
        DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect, SafeAreaInsets,
    };
    use bevy::math::Vec2;
    use bevy::ui::{AlignItems, JustifyContent};
    use bevy_ui_foundation::MediaQueryData;

    /// Basic-dialog base inset: Flutter's default
    /// `EdgeInsets.symmetric(horizontal: 40, vertical: 24)`
    /// (`dialog.dart` `insetPadding` default, `dialog.dart:205-211`).
    const BASE: Md3EdgeInsets = Md3EdgeInsets::axes(24.0, 40.0);

    #[test]
    fn keyboard_view_insets_grow_the_matching_edge() {
        // Flutter: `effectivePadding = viewInsets + insetPadding`
        // (`dialog.dart:268`), so a 300 dp software keyboard pushes the
        // bottom inset from 24 to 324 and leaves the other edges alone.
        let media =
            MediaQueryData::default().with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
        let policy = Md3DialogViewportPolicy::new(BASE, false);
        assert_eq!(
            policy.effective_inset(Some(&media)),
            Md3EdgeInsets::new(24.0, 40.0, 324.0, 40.0)
        );
    }

    #[test]
    fn safe_area_is_added_only_behind_the_gate() {
        // `DialogRoute.useSafeArea` defaults to `true` and wraps the
        // dialog in a `SafeArea` (`dialog.dart:1827,1844-1846`); with the
        // gate off only the view-insets term applies.
        let with_keyboard = MediaQueryData::default()
            .with_view_padding(SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
        // Derived padding is max(0, viewPadding - viewInsets): top 47,
        // bottom 0; the keyboard term itself is 300.
        assert_eq!(
            Md3DialogViewportPolicy::new(BASE, true).effective_inset(Some(&with_keyboard)),
            Md3EdgeInsets::new(71.0, 40.0, 324.0, 40.0),
            "top 24+47, bottom 24+300+0"
        );
        assert_eq!(
            Md3DialogViewportPolicy::new(BASE, false).effective_inset(Some(&with_keyboard)),
            Md3EdgeInsets::new(24.0, 40.0, 324.0, 40.0),
            "safe area excluded, keyboard still applies"
        );
        let notch_only =
            MediaQueryData::default().with_view_padding(SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0));
        assert_eq!(
            Md3DialogViewportPolicy::new(BASE, true).effective_inset(Some(&notch_only)),
            Md3EdgeInsets::new(71.0, 40.0, 58.0, 40.0),
            "safe area terms added with no keyboard"
        );
    }

    #[test]
    fn fullscreen_base_is_zero_and_missing_media_is_identity() {
        // `Dialog.fullscreen` pins `insetPadding = EdgeInsets.zero`
        // (`dialog.dart:99-105`), so only the media-query terms remain.
        let media =
            MediaQueryData::default().with_view_insets(SafeAreaInsets::new(24.0, 0.0, 300.0, 0.0));
        assert_eq!(
            effective_dialog_inset(Md3EdgeInsets::ZERO, Some(&media), false),
            Md3EdgeInsets::new(24.0, 0.0, 300.0, 0.0)
        );
        // No media query: the authored base survives untouched (the
        // spawn geometry of a headless host is byte-identical).
        assert_eq!(effective_dialog_inset(BASE, None, true), BASE);
        // Zero insets in a present media query are the same identity.
        let quiet = MediaQueryData::default();
        assert_eq!(effective_dialog_inset(BASE, Some(&quiet), true), BASE);
    }

    #[test]
    fn derived_insets_sanitise_and_never_accumulate() {
        // Direct field writes bypass the constructors' clamping; the
        // derivation sanitises every term, so hostile values collapse
        // to zero contributions instead of poisoning the padding.
        let hostile = MediaQueryData {
            view_insets: SafeAreaInsets {
                top: f32::NAN,
                right: -5.0,
                bottom: f32::INFINITY,
                left: 12.0,
            },
            ..MediaQueryData::default()
        };
        assert_eq!(
            effective_dialog_inset(BASE, Some(&hostile), false),
            Md3EdgeInsets::new(24.0, 40.0, 24.0, 52.0)
        );
        // The derivation always starts from the captured base, so two
        // sync passes over the same media query yield the same target —
        // the property that keeps repeated frames accumulation-free.
        let first = effective_dialog_inset(BASE, Some(&hostile), true);
        let second = effective_dialog_inset(BASE, Some(&hostile), true);
        assert_eq!(first, second);
        assert!(!inset_moved_beyond_epsilon(first, second));
        assert!(inset_moved_beyond_epsilon(
            Md3EdgeInsets::new(24.0, 40.0, 24.02, 40.0),
            BASE
        ));
    }

    #[test]
    fn sync_compares_against_its_own_last_push_not_the_live_target() {
        // A host may insert its own `Md3DialogInsetPadding` replacement
        // (the documented manual retarget): the policy must not fight
        // it on the next frame. It only retargets when the *viewport*
        // derivation moved away from what the policy itself last
        // pushed, which starts at the authored base.
        let policy = Md3DialogViewportPolicy::new(BASE, true);
        assert!(!policy.needs_retarget(BASE), "unchanged viewport: no push");
        assert!(!policy.needs_retarget(Md3EdgeInsets::new(24.0, 40.0, 24.005, 40.0)));
        assert!(policy.needs_retarget(Md3EdgeInsets::new(24.0, 40.0, 324.0, 40.0)));
    }

    #[test]
    fn reduced_child_media_query_feeds_insets_without_sub_screen_gaps() {
        // ADAPT-29: the route's Foundation DisplayFeatureSubScreen
        // wrapper pads to the sub-screen and publishes the
        // `remove_display_features`-reduced child media query. The
        // dialog inset only adds that child's viewInsets + padding to
        // its base — no 810 dp sub-screen origin is folded into the
        // inset (the wrapper padding owns the placement).
        let hinge = DisplayFeature::new(
            DisplayRect::new(790.0, 0.0, 810.0, 800.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        );
        let full = MediaQueryData::new(Vec2::new(1600.0, 800.0), 1.0)
            .with_view_padding(SafeAreaInsets::new(47.0, 10.0, 34.0, 10.0))
            .with_display_features(vec![hinge]);
        let sub_screen = full.closest_sub_screen(Vec2::new(1200.0, 400.0));
        assert_eq!(sub_screen, DisplayRect::new(810.0, 0.0, 1600.0, 800.0));
        let child = full.remove_display_features(sub_screen);
        // Left edge faces away from the right sub-screen: its safe-area
        // padding is cut to zero; top/right/bottom survive.
        assert_eq!(child.padding().left, 0.0);
        assert_eq!(child.padding().right, 10.0);
        assert_eq!(child.padding().top, 47.0);
        assert_eq!(child.padding().bottom, 34.0);
        let policy = Md3DialogViewportPolicy::new(BASE, true);
        assert_eq!(
            policy.effective_inset(Some(&child)),
            Md3EdgeInsets::new(71.0, 50.0, 58.0, 40.0),
            "base + reduced child padding, no 810 origin gap"
        );
        // Full-screen base stays zero; a missing media query is identity.
        assert_eq!(
            effective_dialog_inset(Md3EdgeInsets::ZERO, Some(&child), false),
            Md3EdgeInsets::ZERO
        );
        let plain = MediaQueryData::default();
        assert_eq!(policy.effective_inset(Some(&plain)), BASE);
    }

    #[test]
    fn alignment_maps_onto_scrim_flex_axes() {
        // Flutter defaults to `Alignment.center` (`dialog.dart:1964`);
        // the nine placements split into horizontal justify (main axis
        // of the row scrim) and vertical align (cross axis).
        let expected = [
            (
                Md3DialogAlignment::TopLeft,
                JustifyContent::FlexStart,
                AlignItems::FlexStart,
            ),
            (
                Md3DialogAlignment::TopCenter,
                JustifyContent::Center,
                AlignItems::FlexStart,
            ),
            (
                Md3DialogAlignment::TopRight,
                JustifyContent::FlexEnd,
                AlignItems::FlexStart,
            ),
            (
                Md3DialogAlignment::CenterLeft,
                JustifyContent::FlexStart,
                AlignItems::Center,
            ),
            (
                Md3DialogAlignment::Center,
                JustifyContent::Center,
                AlignItems::Center,
            ),
            (
                Md3DialogAlignment::CenterRight,
                JustifyContent::FlexEnd,
                AlignItems::Center,
            ),
            (
                Md3DialogAlignment::BottomLeft,
                JustifyContent::FlexStart,
                AlignItems::FlexEnd,
            ),
            (
                Md3DialogAlignment::BottomCenter,
                JustifyContent::Center,
                AlignItems::FlexEnd,
            ),
            (
                Md3DialogAlignment::BottomRight,
                JustifyContent::FlexEnd,
                AlignItems::FlexEnd,
            ),
        ];
        assert_eq!(Md3DialogAlignment::ALL.len(), 9);
        assert_eq!(Md3DialogAlignment::default(), Md3DialogAlignment::Center);
        for (alignment, justify, align) in expected {
            assert_eq!(
                alignment.justify_content(),
                justify,
                "{alignment:?} justify"
            );
            assert_eq!(alignment.align_items(), align, "{alignment:?} align");
        }
    }

    #[test]
    fn consumed_dialog_media_query_removes_route_terms() {
        // ADAPT-31: with `useSafeArea` on, the route's SafeArea removes all
        // padding edges and Dialog removes all view insets from the child
        // query; with the gate off only viewInsets are removed.
        let ambient = MediaQueryData::default()
            .with_view_padding(SafeAreaInsets::new(47.0, 10.0, 34.0, 10.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 10.0, 300.0, 0.0));
        let consumed = consumed_dialog_media_query(&ambient, true);
        assert!(consumed.padding().is_zero());
        assert!(consumed.view_padding.is_zero());
        assert!(consumed.view_insets.is_zero());
        assert_eq!(consumed.size, ambient.size);

        let gated_off = consumed_dialog_media_query(&ambient, false);
        assert_eq!(
            gated_off.padding(),
            SafeAreaInsets::new(47.0, 0.0, 0.0, 10.0),
            "safe area padding stays (minus the removed view insets)"
        );
        assert_eq!(
            gated_off.view_padding,
            SafeAreaInsets::new(47.0, 0.0, 0.0, 10.0),
            "view padding subtracts the removed view insets per Flutter removeViewInsets"
        );
        assert!(gated_off.view_insets.is_zero());
    }
}

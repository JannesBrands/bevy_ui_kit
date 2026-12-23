//! Route media-query consumption for modal bottom/side sheets (ADAPT-31).
//!
//! Flutter's `ModalBottomSheetRoute.buildPage` wraps the route content in
//! `SafeArea(bottom: false, child: content)` when `useSafeArea` is true and
//! in `MediaQuery.removePadding(removeTop: true, ...)` otherwise
//! (`material/bottom_sheet.dart:1164-1166`).
//!
//! The route's Foundation `DisplayFeatureSubScreen` wrapper publishes the
//! `remove_display_features` reduction; this system publishes the
//! further-reduced query on the sheet surface so nested
//! `SafeAreaNode`/`Scaffold` content does not re-add the insets the sheet
//! route already consumed (top always; the edges the `Md3SafeAreaPolicy`
//! maintains).

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res};
use bevy_ui_foundation::{MediaQueryData, MediaQueryDataComponent, nearest_media_query};

/// Per-edge boolean flags (`UiRect<bool>`) marking which physical padding
/// edges a consumer has taken.
type EdgeFlags = bevy_ui_foundation::layout::UiRect<bool>;

use super::sheet_state::Md3SheetState;
use crate::components::containment::surfaces::Md3RouteDisplayFeatureSubScreen;
use crate::foundations::safe_area_sync::Md3SafeAreaPolicy;

/// Physical padding edges consumed by the sheet route for `policy`.
///
/// Top is always removed (Flutter's route applies `removeTop: true` with and
/// without `useSafeArea`, `bottom_sheet.dart:830-835,1164-1166`). The
/// sheet's own `Md3SafeAreaPolicy` consumes the edges it maintains, mapped to
/// physical sides via `start_on_left`.
#[must_use]
pub(crate) const fn sheet_consumed_edges(policy: Option<&Md3SafeAreaPolicy>) -> EdgeFlags {
    let mut edges = EdgeFlags {
        left: false,
        right: false,
        top: true,
        bottom: false,
    };
    if let Some(policy) = policy {
        let (start, end) = if policy.start_on_left {
            (policy.maintain_start, policy.maintain_end)
        } else {
            (policy.maintain_end, policy.maintain_start)
        };
        edges.left |= start;
        edges.right |= end;
        edges.top |= policy.maintain_top;
        edges.bottom |= policy.maintain_bottom;
    }
    edges
}

/// Returns the sheet-surface child media query after removing the insets
/// consumed by the modal sheet route and its safe-area policy.
#[must_use]
pub(crate) fn consumed_sheet_media_query(
    media: &MediaQueryData,
    policy: Option<&Md3SafeAreaPolicy>,
) -> MediaQueryData {
    let edges = sheet_consumed_edges(policy);
    let reduced = media.clone().sanitized().remove_padding(edges);
    if let Some(policy) = policy
        && policy.maintain_bottom
        && policy.maintain_bottom_view_padding
    {
        // `maintainBottomViewPadding` consumes the view-padding basis; drop
        // that residual edge too so a nested maintained consumer cannot add
        // the same bottom inset again.
        return reduced.remove_view_padding(EdgeFlags {
            left: false,
            right: false,
            top: false,
            bottom: true,
        });
    }
    reduced
}

/// Publishes the consumed child media query on every modal sheet surface
/// under a route `DisplayFeatureSubScreen` wrapper.
pub(crate) fn sync_md3_sheet_route_media_query_system(
    media_components: Query<&MediaQueryDataComponent>,
    parents: Query<&ChildOf>,
    routes: Query<(), With<Md3RouteDisplayFeatureSubScreen>>,
    fallback_media: Option<Res<MediaQueryData>>,
    mut commands: Commands,
    sheets: Query<(Entity, &Md3SheetState, Option<&Md3SafeAreaPolicy>)>,
) {
    let fallback = fallback_media.as_deref().cloned();
    for (entity, state, policy) in &sheets {
        if !state.mode.is_modal() {
            continue;
        }
        let Some(parent) = parents.get(entity).ok().map(ChildOf::parent) else {
            continue;
        };
        if !routes.contains(parent) {
            continue;
        }
        let ambient =
            nearest_media_query(parent, &media_components, &parents).or_else(|| fallback.clone());
        let Some(ambient) = ambient else {
            continue;
        };
        let reduced = consumed_sheet_media_query(&ambient, policy);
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

#[cfg(test)]
mod tests {
    use super::{consumed_sheet_media_query, sheet_consumed_edges};
    use crate::foundations::breakpoints::SafeAreaInsets;
    use crate::foundations::safe_area_sync::Md3SafeAreaPolicy;
    use bevy_ui_foundation::MediaQueryData;

    #[test]
    fn default_sheet_route_removes_top_padding_only() {
        // Flutter `MediaQuery.removePadding(removeTop: true)` with
        // `useSafeArea: false` (`bottom_sheet.dart:1164-1166`).
        let ambient = MediaQueryData::default()
            .with_view_padding(SafeAreaInsets::new(47.0, 10.0, 34.0, 12.0));
        let edges = sheet_consumed_edges(None);
        assert!(edges.top && !edges.bottom && !edges.left && !edges.right);
        let consumed = consumed_sheet_media_query(&ambient, None);
        assert_eq!(consumed.padding().top, 0.0);
        assert_eq!(consumed.padding().bottom, 34.0);
        assert_eq!(consumed.padding().left, 12.0);
        assert_eq!(consumed.padding().right, 10.0);
    }

    #[test]
    fn safe_area_policy_edges_are_removed_from_the_sheet_query() {
        // Our bottom-sheet `useSafeArea` model maintains the bottom edge
        // (`Md3SafeAreaPolicy::maintain_bottom`), so both the always-removed
        // top and the consumed bottom leave the child query.
        let ambient = MediaQueryData::default()
            .with_view_padding(SafeAreaInsets::new(47.0, 10.0, 34.0, 12.0));
        let policy = Md3SafeAreaPolicy::new().maintain_bottom(true);
        let consumed = consumed_sheet_media_query(&ambient, Some(&policy));
        assert_eq!(consumed.padding().top, 0.0);
        assert_eq!(consumed.padding().bottom, 0.0);
        assert_eq!(consumed.padding().left, 12.0);
        assert_eq!(consumed.padding().right, 10.0);
        assert_eq!(
            consumed.view_padding.bottom, 0.0,
            "removePadding subtracts the consumed derived padding from viewPadding"
        );
    }

    #[test]
    fn maintained_view_padding_basis_is_also_removed() {
        let ambient = MediaQueryData::default()
            .with_view_padding(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
        let policy = Md3SafeAreaPolicy::new()
            .maintain_bottom(true)
            .maintain_bottom_view_padding(true);
        let consumed = consumed_sheet_media_query(&ambient, Some(&policy));
        assert_eq!(consumed.view_padding.bottom, 0.0);
        assert_eq!(consumed.padding().bottom, 0.0);
    }
}

//! Gallery reset/populate systems for the replay state machine (split out
//! of `replay.rs`, move-only).

use bevy::prelude::*;

use bevy_ui_material::Md3Theme;

use crate::replay::ReplayState;
use crate::trackers::{InteractionTracker, ScrollOffsetTracker, SemanticTracker};
use material_design_3_examples::gallery::*;

/// Rebuilds the gallery for the next scenario when a reset is pending.
///
/// Applies the scenario's family and preview width, despawns the old
/// gallery roots and cameras, clears the trackers, and re-runs `setup`.
pub(crate) fn reset_gallery_when_requested(
    mut state: ResMut<ReplayState>,
    mut commands: Commands,
    theme: Res<Md3Theme>,
    mut layout: ResMut<GalleryLayout>,
    mut family: ResMut<GalleryFamily>,
    assets: Res<AssetServer>,
    roots: Query<Entity, With<GalleryRoot>>,
    cameras: Query<Entity, With<Camera2d>>,
    mut tracker: ResMut<InteractionTracker>,
    mut scroll_tracker: ResMut<ScrollOffsetTracker>,
    mut semantic_tracker: ResMut<SemanticTracker>,
) {
    if !state.reset_pending {
        return;
    }
    state.reset_pending = false;
    state.pending_populate = 2;
    // Switch family/preview width before `setup` spawns the fresh
    // preview frame, so the frame is born at the scenario's width and
    // both the scheme-change rebuild and the explicit populate spawn
    // the scenario's family (the section filter was pinned earlier by
    // `start_next`).
    if let Some(scenario_family) = state.pending_family.take() {
        *family = scenario_family;
    }
    if let Some(width_override) = state.pending_preview_width.take() {
        layout.width_override_px = width_override;
    }
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    for entity in &cameras {
        commands.entity(entity).despawn();
    }
    tracker.previous.clear();
    tracker.pressed_hold_secs.clear();
    tracker.long_press_fired.clear();
    scroll_tracker.previous.clear();
    semantic_tracker.dropdowns.clear();
    semantic_tracker.tables.clear();
    semantic_tracker.carousels.clear();
    semantic_tracker.searches.clear();
    semantic_tracker.navs.clear();
    semantic_tracker.tooltips.clear();
    semantic_tracker.portals.clear();
    setup(commands, theme, layout, assets);
}

/// Fills the fresh preview after a replay reset.
///
/// `setup` spawns an empty `PreviewFrame`; the gallery normally fills it
/// from `rebuild_preview_on_scheme_change` when the theme changes. A replay
/// reset reuses the same theme, so that system correctly sees no scheme
/// change and would leave the fresh preview empty. Populate it explicitly
/// one frame after the reset commands have been applied.
pub(crate) fn populate_reset_preview(
    mut state: ResMut<ReplayState>,
    mut commands: Commands,
    theme: Res<Md3Theme>,
    images: Res<DemoImages>,
    family: Res<GalleryFamily>,
    previews: Query<(Entity, Option<&Children>), With<PreviewFrame>>,
) {
    if state.pending_populate == 0 {
        return;
    }
    state.pending_populate -= 1;
    if state.pending_populate > 0 {
        return;
    }
    let Some((preview, children)) = previews.iter().next() else {
        state.pending_populate = 1;
        return;
    };
    // A family switch makes `rebuild_preview_on_scheme_change` (ordered
    // before this system, so its commands have applied) spawn the fresh
    // content already. Despawning and respawning it here would churn the
    // whole subtree a second time in the same frame, and any system that
    // queued deferred commands against the first copy in between would
    // then apply them to despawned entities. Only populate when the
    // preview is still empty (the same-theme reset path).
    if children.is_some_and(|children| !children.is_empty()) {
        return;
    }
    commands.entity(preview).despawn_children();
    spawn_family_gallery_content(&mut commands, preview, &theme, &images, *family);
}

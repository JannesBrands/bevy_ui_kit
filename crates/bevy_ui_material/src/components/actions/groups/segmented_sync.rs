//! Segmented-button selection repaint layout and the `Changed` sync:
//! the re-measured widths/padding a selection change applies in place
//! ([`SegmentedRepaintLayout`]) and the root sync that repaints or
//! rebuilds a group whose spec was mutated directly
//! ([`sync_segmented_button_system`]).

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::ecs::change_detection::Ref;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::prelude::DetectChanges;
use bevy::ui::{BorderColor, ComputedNode, Val};
use bevy_ui_foundation::numeric::non_negative_or;

use crate::components::actions::buttons::resolve_tap_target_size;
use crate::foundations::theme::Md3Theme;
use crate::foundations::theme_scope::ScopedThemeQueries;

use super::segmented::{
    SEGMENTED_BUTTON_VISUAL_HEIGHT_DP, SegmentedButton, clamp_segment_selection,
    debug_assert_unique_segment_values, resolved_segment_value, segment_slot_shown,
    segmented_content_shift_dp, segmented_segment_width_at,
};
use super::segmented_group_spawn::{Md3SegmentedGroupSnapshot, rebuild_segmented_group};
use super::segmented_spawn::{SegmentedVisuals, apply_segmented_selection};

/// Layout inputs of one selection repaint, resolved by the caller from the
/// effective theme and the post-change selection.
///
/// Flutter rebuilds on a selection change: the segment gaining the
/// checkmark switches to the icon-segment padding and intrinsic width, so
/// the uniform segment width and the group width are re-measured
/// (`segmented_button.dart:559-607,950-971`). The kit repaint therefore
/// carries the re-measured widths (horizontal, non-expanded groups only)
/// and the text scale / direction the per-segment padding follows.
pub(super) struct SegmentedRepaintLayout {
    /// Effective text scale for the segment padding stages.
    pub(super) text_scale: f32,
    /// Whether the group lays out right-to-left (padding sides mirror).
    pub(super) rtl: bool,
    /// Whether the group stacks segments vertically (divider halves sit
    /// on the top/bottom padding sides instead of the left/right ones).
    pub(super) vertical: bool,
    /// `(group root, interior segment width, painted group width)` to
    /// resize in place; `None` for expanded or vertical groups, whose
    /// segment sizes the layout owns.
    pub(super) resize: Option<(Entity, f32, f32)>,
}

impl SegmentedRepaintLayout {
    /// Resolves the repaint layout for `spec` after a selection change to
    /// `spec.selected`, measured under `theme`.
    ///
    /// The metrics are the layout snapshot's (the metrics the group was
    /// spawned or last rebuilt under) instead of the effective theme's: a
    /// group spawned under an explicit builder theme keeps its
    /// builder-measured widths and padding through the adoption repaint,
    /// exactly like its un-repainted geometry did, and a runtime theme
    /// change reaches the repaint only through the rebuild that precedes
    /// it (the snapshot mismatch rebuilds the group first).
    pub(super) fn for_spec(
        theme: &Md3Theme,
        spec: &SegmentedButton,
        root: Entity,
        snapshot: Option<&Md3SegmentedGroupSnapshot>,
    ) -> Self {
        let vertical = spec.direction.is_vertical();
        let (text_scale, density_delta_x_dp, direction) = snapshot.map_or_else(
            || {
                (
                    theme.effective_text_scale(),
                    theme.visual_density.min_size_delta_x_dp(),
                    theme.direction,
                )
            },
            |snapshot| {
                (
                    snapshot.text_scale,
                    snapshot.visual_density.min_size_delta_x_dp(),
                    snapshot.theme_direction,
                )
            },
        );
        let resize = if vertical || spec.is_effectively_expanded() || spec.segments.is_empty() {
            None
        } else {
            // Fold the live selection into the seed flags the measurement
            // reads the leading slot from (the spawn fold in
            // `populate_segmented_group`).
            let mut seeds = spec.segments.clone();
            for (index, seed) in seeds.iter_mut().enumerate() {
                seed.selected = spec.selected.contains(&index);
            }
            let size_sp = spec.style.label_token().style().size_sp;
            let label_size_dp = if size_sp.is_finite() {
                size_sp * text_scale
            } else {
                0.0
            };
            let segment_width = segmented_segment_width_at(
                &seeds,
                spec.show_checkmark,
                spec.style,
                label_size_dp,
                text_scale,
                density_delta_x_dp,
            );
            let group_width = segment_width.mul_add(crate::usize_to_f32(seeds.len()), 2.0);
            Some((root, segment_width, group_width))
        };
        Self {
            text_scale,
            rtl: direction.is_rtl() && !vertical,
            vertical,
            resize,
        }
    }
}

/// A `Changed<SegmentedButton>` root captured before any rebuild writes
/// despawn the previous subtree (commands apply later, so the snapshots
/// stay readable for the whole pass).
struct SegmentedSyncPending {
    root_entity: Entity,
    spec: SegmentedButton,
    snapshot: Option<Md3SegmentedGroupSnapshot>,
    /// The snapshot as spawned, captured before a builder-theme adoption
    /// overwrites its metrics with the effective theme's: the repaint
    /// re-measures with the spawn metrics (see
    /// [`SegmentedRepaintLayout::for_spec`]) while the divergence checks
    /// above run against the adopted `snapshot`.
    spawn_snapshot: Option<Md3SegmentedGroupSnapshot>,
    children: Vec<Entity>,
    theme: Md3Theme,
}

/// Returns `true` when the spawned items no longer match the segment
/// seeds stored on the component — the dynamic-set case (segment added,
/// removed, or label/icon/tooltip/value/disabled-seed changed, or the
/// checkmark/selected-icon configuration changed).
///
/// The seeds' `selected` flags are spawn-time only and deliberately not
/// compared: the live selection lives in [`SegmentedButton::selected`],
/// and an activation rewrites it without touching the seeds. The
/// group-disabled flag masks per-seed disabled at spawn (every item is
/// effectively disabled), so a seed mismatch only proves divergence
/// while the group itself is enabled; enabling a spawn-disabled group
/// surfaces the mismatch and rebuilds.
fn segment_set_diverges(visuals: &SegmentedVisuals, spec: &SegmentedButton) -> bool {
    if spec.segments.len() != spec.items.len() {
        return true;
    }
    for (index, (segment, item_entity)) in spec.segments.iter().zip(&spec.items).enumerate() {
        let Ok(item) = visuals.items.get(*item_entity) else {
            return true;
        };
        let seed_diverges = !spec.disabled && item.disabled != segment.disabled;
        if item.index != index
            || item.label != segment.label
            || item.icon != segment.icon
            || item.tooltip != segment.tooltip
            || item.value != resolved_segment_value(segment, index)
            || seed_diverges
            || item.show_checkmark != spec.show_checkmark
            || item.selected_icon != spec.selected_icon
        {
            return true;
        }
    }
    false
}

/// Repaints segmented buttons whose [`SegmentedButton`] root was mutated
/// directly, and rebuilds the group in place when the mutation is
/// structural.
///
/// Selection-only (and disabled-only) mutations take the fast path: an
/// event-free [`apply_segmented_selection`] repaint over the existing
/// items, keeping every item entity stable. Mutating the segment list
/// (`segments`), the checkmark configuration, or any layout field
/// (`expanded`, `expanded_insets`, `direction`, `tap_target_size`,
/// `style`, `mode`) diverges from the spawned items / layout snapshot
/// and respawns the segment subtree under the same root with the
/// selection clamped to the new segment count.
///
/// Registered lazily by `ensure_action_sync_runtime`; observer writes land
/// here too, so the repaint stays idempotent and event-free (the activation
/// observer owns the selection events).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive Changed-sync pass over every segmented root (builder-theme adoption, divergence checks, rebuild-or-repaint dispatch)"
)]
pub(crate) fn sync_segmented_button_system(
    mut visuals: SegmentedVisuals,
    mut roots: Query<(
        Entity,
        Ref<SegmentedButton>,
        Option<&mut Md3SegmentedGroupSnapshot>,
        Option<&Children>,
    )>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    computed: Query<'_, '_, &'static ComputedNode>,
    changed_computed: Query<'_, '_, Entity, Changed<ComputedNode>>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    // Entities whose laid-out geometry changed since this system last
    // ran (Bevy's layout only marks `ComputedNode` changed when the
    // values differ): the wrapped-label shift pass below runs only for
    // groups one of these belongs to, the spec, or the snapshot.
    let changed_computed: Vec<Entity> = changed_computed.iter().collect();
    let mut layout_dirty: Vec<Entity> = Vec::new();
    let mut pending: Vec<SegmentedSyncPending> = Vec::new();
    let theme_changed = theme.as_ref().is_some_and(DetectChanges::is_changed);
    for (root_entity, spec, mut snapshot, children) in &mut roots {
        let Some(effective) = scoped_theme.effective_cow(root_entity, theme.as_deref()) else {
            continue;
        };
        let spec_changed = spec.is_changed();
        if spec_changed || theme_changed {
            layout_dirty.push(root_entity);
        }
        let layout_diverges = snapshot
            .as_deref()
            .is_some_and(|snapshot| !snapshot.matches_spec(&spec));
        let theme_diverges = snapshot
            .as_deref()
            .is_some_and(|snapshot| !snapshot.matches_theme(&spec, &effective));
        let segment_diverges = segment_set_diverges(&visuals, &spec);
        if !layout_diverges && !theme_diverges && !segment_diverges {
            if let Some(snapshot) = snapshot.as_deref_mut()
                && !snapshot.baseline_synced
            {
                snapshot.baseline_synced = true;
                layout_dirty.push(root_entity);
            }
            if !spec_changed && !theme_changed {
                continue;
            }
        }
        // Builder-theme spawn contract: adopt the effective theme as the
        // geometry baseline on the first sync without rebuilding, exactly
        // like `Md3ThemeGeometryBinding::adopting_baseline_on_first_sync`.
        let mut spawn_snapshot = None;
        if theme_diverges
            && !layout_diverges
            && !segment_diverges
            && snapshot
                .as_deref()
                .is_some_and(|snapshot| !snapshot.baseline_synced)
        {
            spawn_snapshot = snapshot.as_deref().cloned();
            if let Some(snapshot) = snapshot.as_deref_mut() {
                snapshot.visual_density = effective.visual_density.sanitised();
                snapshot.resolved_tap_target =
                    resolve_tap_target_size(&effective, spec.tap_target_size);
                snapshot.theme_direction = effective.direction;
                snapshot.text_scale = effective.effective_text_scale();
                snapshot.baseline_synced = true;
            }
            layout_dirty.push(root_entity);
            if !spec_changed {
                continue;
            }
        }
        layout_dirty.push(root_entity);
        pending.push(SegmentedSyncPending {
            root_entity,
            spec: (*spec).clone(),
            snapshot: snapshot.as_deref().cloned(),
            spawn_snapshot,
            children: children.map_or_else(Vec::new, |children| children.iter().copied().collect()),
            theme: effective.into_owned(),
        });
    }
    for pending in pending {
        let spec = &pending.spec;
        let theme = &pending.theme;
        let scheme = theme.color_scheme();
        let reduced_motion = theme.reduced_motion;
        let layout_diverges = pending
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| !snapshot.matches(spec, theme));
        if layout_diverges || segment_set_diverges(&visuals, spec) {
            let mut draft = pending.spec.clone();
            draft.selected = clamp_segment_selection(
                &draft.selected,
                draft.segments.len(),
                draft.mode.is_multi(),
            );
            draft.items = Vec::new();
            debug_assert_unique_segment_values(&draft.segments);
            let old_items = pending.spec.items.clone();
            rebuild_segmented_group(
                &mut commands,
                pending.root_entity,
                theme,
                draft,
                &pending.children,
                &old_items,
            );
            continue;
        }
        if pending.snapshot.is_none() {
            // A host-inserted component whose items already match its
            // seeds (or a pre-snapshot spawn): adopt the current layout
            // snapshot instead of rebuilding a matching group.
            commands
                .entity(pending.root_entity)
                .insert(Md3SegmentedGroupSnapshot::from_spec(spec, theme));
        }
        let repaint_layout = SegmentedRepaintLayout::for_spec(
            theme,
            spec,
            pending.root_entity,
            pending
                .spawn_snapshot
                .as_ref()
                .or(pending.snapshot.as_ref()),
        );
        apply_segmented_selection(
            &mut visuals,
            &spec.items,
            &spec.selected,
            spec.disabled,
            spec.style,
            &scheme,
            reduced_motion,
            &repaint_layout,
            &mut commands,
        );
        // The group pill's outline is a concrete colour while the
        // group is disabled (the enabled pill rides the
        // `ThemeBorderColor` binding instead): repaint the solved
        // disabled tint for the current scheme. The pill is the one
        // root child that is not a segment item.
        if spec.disabled
            && let Some(pill) = pending
                .children
                .iter()
                .find(|child| !spec.items.contains(child))
        {
            commands
                .entity(*pill)
                .insert(BorderColor::all(spec.style.group_border(&scheme, true)));
        }
    }
    // Wrapped-label content shift from the laid-out label heights:
    // Flutter clamps the uniform child width to the parent
    // (`segmented_button.dart:962`), and a label that wraps there grows
    // the child height past the group height, shifting every segment's
    // contents down (`:950-971`). The text engine's laid-out label
    // heights are the wrap's result, so the shift is measured from
    // them (`ComputedNode` size scaled to logical dp) rather than
    // re-estimated from widths. The pass runs only when a label's or
    // surface's `ComputedNode`, the spec, or the snapshot changed
    // since the last run — a resting group does no measuring at all.
    // It cannot oscillate: the shift moves dp between the surface's
    // top and bottom padding (their sum is unchanged), so the content
    // box — and with it every laid-out label height — is the same
    // after the write as before, and an unchanged padding pair is
    // never rewritten. Headless runs without layout keep centred rows.
    for (root_entity, spec, snapshot, _children) in &mut roots {
        if spec.items.is_empty() || spec.direction.is_vertical() || spec.is_effectively_expanded() {
            continue;
        }
        let triggered = layout_dirty.contains(&root_entity)
            || spec.items.iter().any(|item_entity| {
                visuals.items.get(*item_entity).is_ok_and(|item| {
                    changed_computed.contains(&item.surface)
                        || item
                            .label_entity
                            .is_some_and(|label| changed_computed.contains(&label))
                })
            });
        if !triggered {
            continue;
        }
        let snapshot = snapshot.as_deref();
        let metrics = snapshot.map_or_else(
            || {
                theme.as_deref().map(|theme| {
                    (
                        theme.visual_density.min_size_delta_y_dp(),
                        resolve_tap_target_size(theme, spec.tap_target_size).is_shrink_wrap(),
                    )
                })
            },
            |snapshot| {
                Some((
                    snapshot.visual_density.min_size_delta_y_dp(),
                    snapshot.resolved_tap_target.is_shrink_wrap(),
                ))
            },
        );
        let Some((density_delta_y, shrink_wrap)) = metrics else {
            continue;
        };
        if shrink_wrap {
            continue;
        }
        // Laid-out content height per segment: the taller of the
        // label's laid-out height and the shown leading icon. Any
        // label without laid-out geometry yet leaves the group
        // centred this run; its `ComputedNode` change re-triggers.
        let mut content_heights_dp: Vec<f32> = Vec::with_capacity(spec.items.len());
        let mut laid_out = true;
        for item_entity in &spec.items {
            let Ok(item) = visuals.items.get(*item_entity) else {
                laid_out = false;
                break;
            };
            let label_height_dp = if let Some(label) = item.label_entity {
                if let Ok(node) = computed.get(label) {
                    node.size().y * node.inverse_scale_factor
                } else {
                    laid_out = false;
                    break;
                }
            } else {
                0.0
            };
            if !label_height_dp.is_finite() {
                laid_out = false;
                break;
            }
            let slot_shown = segment_slot_shown(
                item.icon.is_some(),
                spec.show_checkmark,
                spec.selected.contains(&item.index),
            );
            let icon_height_dp = if slot_shown {
                spec.style.icon_size()
            } else {
                0.0
            };
            content_heights_dp.push(label_height_dp.max(icon_height_dp));
        }
        if !laid_out {
            continue;
        }
        let visual_height_dp = (SEGMENTED_BUTTON_VISUAL_HEIGHT_DP + density_delta_y).max(0.0);
        let shift_dp =
            segmented_content_shift_dp(&content_heights_dp, spec.style, visual_height_dp);
        let (base_top_dp, base_bottom_dp) = spec.style.padding_dp.map_or((4.0, 4.0), |padding| {
            (
                non_negative_or(padding[1], 8.0),
                non_negative_or(padding[3], 8.0),
            )
        });
        let clamped_shift_dp = shift_dp.min(base_bottom_dp);
        let want_top = Val::Px(base_top_dp + clamped_shift_dp);
        let want_bottom = Val::Px((base_bottom_dp - clamped_shift_dp).max(0.0));
        for item_entity in &spec.items {
            let Some(surface) = visuals
                .items
                .get(*item_entity)
                .ok()
                .map(|item| item.surface)
            else {
                continue;
            };
            if let Ok(mut node) = visuals.nodes.get_mut(surface)
                && (node.padding.top != want_top || node.padding.bottom != want_bottom)
            {
                node.padding.top = want_top;
                node.padding.bottom = want_bottom;
            }
        }
    }
}

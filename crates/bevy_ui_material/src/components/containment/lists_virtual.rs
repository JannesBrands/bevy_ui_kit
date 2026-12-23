//! Runtime windowing for virtualized [`Md3List`](super::lists::Md3List)s.
//!
//! At spawn the list materializes the window for its initial scroll offset.
//! This module owns the runtime half: whenever the list's scroll moves,
//! [`sync_virtual_list_window_system`] recomputes the visible range and
//! diffs it against the materialized rows kept in
//! [`Md3VirtualMaterialized`].
//!
//! A scroll move is any of: a foundation `ScrollViewState` change
//! (wheel/drag/ballistic drivers, WP-13/SCROLL-17), a host
//! [`Md3ScrollViewport`] input write, a backend `ScrollPosition` change, or
//! a measured viewport resize.
//!
//! The diff keeps rows whose index stays in the window (same entity),
//! spawns entering indices, and despawns leaving indices. The two
//! pitch-sized spacers are recreated with the new window's heights (they
//! are stateless layout nodes), preserving the logical scroll extent.
//!
//! As a result, scrolling a 10,000-item list never materializes more than
//! the visible window plus overscan.
//!
//! The spawn recipe (item spec, density, gap, pitch, configured viewport
//! height) travels on the list root as [`Md3VirtualListRecipe`], because
//! the generated items carry no spec of their own to rebuild from.

use crate::{f32_to_usize, usize_to_f32};
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildSpawnerCommands, Children};
use bevy::ecs::query::{Changed, Has, Or};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::picking::Pickable;
use bevy::ui::{Node, ScrollPosition, Val};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use super::lists::{Md3ListItem, Md3ListItemIndex, Md3ListItemSpec, Md3ListState};
use crate::core::layout::{Md3ScrollViewport, Md3VirtualListState};
use crate::core::states::Md3Selected;
use crate::foundations::theme::Md3Theme;
use bevy_ui_foundation::ScrollViewState;

/// Spawn recipe of a virtualized list, captured at spawn time.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct Md3VirtualListRecipe {
    /// Item specification every generated item is spawned with.
    pub(super) item_spec: Md3ListItemSpec,
    /// Whether generated items use the dense height tier.
    pub(super) dense: bool,
    /// Gap between items in density-independent pixels.
    pub(super) gap_dp: f32,
    /// Item height plus gap: the pitch one window step advances.
    pub(super) pitch_dp: f32,
    /// Configured viewport height, used until layout measures the list.
    pub(super) viewport_height_dp: f32,
}

/// Row entities materialized for the current window, keyed by index.
///
/// Installed by [`sync_virtual_list_window_system`] on its first diff
/// (bootstrapped from the spawn-time children, so the spawn path in
/// `super::lists` needs no change) and refreshed on every later diff.
///
/// The recipe and selection snapshot record what the retained rows
/// were spawned with.
///
/// A recipe change invalidates every row (rows carry no spec of their own
/// to re-derive geometry from), and a selection change respawns only the
/// previously/newly selected rows whose painted selection would otherwise
/// go stale.
#[derive(Component, Debug, Clone, PartialEq)]
pub(super) struct Md3VirtualMaterialized {
    /// Materialized row entity per logical index (ascending order).
    pub(super) rows: BTreeMap<usize, Entity>,
    /// Leading offset spacer, when the window starts past index 0.
    pub(super) top_spacer: Option<Entity>,
    /// Trailing offset spacer, when the window ends before the total.
    pub(super) bottom_spacer: Option<Entity>,
    /// Recipe the retained rows were spawned with.
    pub(super) recipe: Md3VirtualListRecipe,
    /// Selection the retained rows were painted with.
    pub(super) selected_index: Option<usize>,
}

/// Computes the materialized window for `scroll_y` at the given pitch.
///
/// Mirrors [`Md3VirtualListState::recompute_visible`] (overscan on both
/// sides, clamped to `total_items`, empty for degenerate inputs) but steps
/// by the physical pitch (`item height + gap`) so the window, the spacers,
/// and the flex layout agree when a gap is configured. With no gap the
/// pitch equals the item height and the result is identical to the core
/// computation, preserving the spawn-time windows pinned by the 10k tests.
pub(super) fn virtual_window(
    total_items: usize,
    pitch_dp: f32,
    scroll_y: f32,
    viewport_height_dp: f32,
    overscan: usize,
) -> Range<usize> {
    if total_items == 0
        || pitch_dp <= 0.0
        || !pitch_dp.is_finite()
        || viewport_height_dp <= 0.0
        || !viewport_height_dp.is_finite()
    {
        return 0..0;
    }
    let scroll_y = scroll_y.max(0.0);
    let first_visible = if scroll_y.is_finite() {
        f32_to_usize((scroll_y / pitch_dp).floor())
    } else {
        usize::MAX
    };
    let visible_count = f32_to_usize((viewport_height_dp / pitch_dp).ceil().max(1.0));
    let start = first_visible.saturating_sub(overscan).min(total_items);
    let end = first_visible
        .saturating_add(visible_count)
        .saturating_add(overscan)
        .min(total_items);
    start..end.max(start)
}

/// Spawns one generated list item for `index`.
///
/// The item's own [`Md3ListItem::spawn`] installs the activation observer
/// that moves the owning list's selection, so generated and hand-spawned
/// items behave identically.
pub(super) fn spawn_generated_item(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    item_spec: Md3ListItemSpec,
    index: usize,
    selected: bool,
    dense: bool,
) -> Entity {
    Md3ListItem::<()>::new()
        .spec(item_spec)
        .index(index)
        .headline(format!("Item {index}"))
        .selected(selected)
        .dense(dense)
        .spawn(parent, theme)
}

/// Spawns a fixed-height spacer used to preserve the logical scroll extent.
pub(super) fn spawn_spacer(parent: &mut ChildSpawnerCommands<'_>, height_dp: f32) {
    let _ = spawn_spacer_entity(parent, height_dp);
}

/// Spawns one offset spacer and returns its entity (`None` for a
/// non-positive height, matching [`spawn_spacer`]'s no-op).
pub(super) fn spawn_spacer_entity(
    parent: &mut ChildSpawnerCommands<'_>,
    height_dp: f32,
) -> Option<Entity> {
    if height_dp <= 0.0 {
        return None;
    }
    Some(
        parent
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(height_dp),
                    flex_shrink: 0.0,
                    ..Node::default()
                },
                Pickable::IGNORE,
            ))
            .id(),
    )
}

/// Height of the leading spacer for a window starting at `start`:
/// the skipped pitch minus the trailing gap, exactly as
/// [`spawn_virtual_window_children`] computes it (non-positive when
/// `start` is 0 or the extent degenerates, i.e. no spacer).
const fn top_spacer_height_dp(start: usize, pitch_dp: f32, gap_dp: f32) -> f32 {
    if start == 0 {
        0.0
    } else {
        usize_to_f32(start).mul_add(pitch_dp, -gap_dp)
    }
}

/// Height of the trailing spacer for a window ending at `end` (see
/// [`top_spacer_height_dp`]).
const fn bottom_spacer_height_dp(
    end: usize,
    total_items: usize,
    pitch_dp: f32,
    gap_dp: f32,
) -> f32 {
    if end >= total_items {
        0.0
    } else {
        usize_to_f32(total_items - end).mul_add(pitch_dp, -gap_dp)
    }
}

/// Spawns the spacer/item/spacer children materializing `window`.
///
/// The generated headline is `Item {index}`; hosts that need custom labels
/// spawn their own [`Md3ListItem`] children instead of using a virtualized
/// list (see [`Md3List`](super::lists::Md3List) builder docs).
pub(super) fn spawn_virtual_window_children(
    child: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    item_spec: Md3ListItemSpec,
    dense: bool,
    selected_index: Option<usize>,
    window: Range<usize>,
    total_items: usize,
    pitch_dp: f32,
    gap_dp: f32,
) {
    let start = window.start;
    let end = window.end.min(total_items);
    if start > 0 {
        spawn_spacer(child, usize_to_f32(start).mul_add(pitch_dp, -gap_dp));
    }
    for index in start..end {
        spawn_generated_item(
            child,
            theme,
            item_spec,
            index,
            selected_index == Some(index),
            dense,
        );
    }
    if end < total_items {
        spawn_spacer(
            child,
            usize_to_f32(total_items - end).mul_add(pitch_dp, -gap_dp),
        );
    }
}

/// Diffs a virtualized list's window whenever its scroll viewport moves.
///
/// Runs in `Update` (registered by
/// [`Md3ContainmentPlugin`](super::Md3ContainmentPlugin)) and only touches
/// lists whose foundation [`ScrollViewState`], whose
/// [`Md3ScrollViewport`] host input, or whose backend [`ScrollPosition`]
/// changed since the last frame.
///
/// An unchanged window is a no-op, so steady-state scrolling costs one
/// range comparison per list.
///
/// The viewport height resolves from the measured
/// [`Md3ScrollViewport::viewport_size`] when layout has reported one, and
/// falls back to the configured spawn height before that. Without a
/// [`Md3Theme`] resource the window is left stale rather than spawning
/// unthemed items.
///
/// Rows still inside the new window keep their entity (the
/// [`Md3VirtualMaterialized`] map), only entering indices spawn through
/// the same [`spawn_generated_item`] recipe the spawn path uses, and
/// leaving indices despawn.
///
/// The stateless spacers are recreated with the new window's heights on
/// every diff. New children spawn appended (the only order a child
/// spawner offers), so when the appended order differs from the logical
/// window order the parent's children are replaced with the desired
/// sequence: retained and new entities alike survive that reorder.
///
/// A recipe change respawns every row; a selection change respawns only
/// the rows whose painted selection flips. Despawned rows are removed from
/// the map in the same pass, and despawning the list itself despawns its
/// children with it, so no row entity can outlive its list.
#[allow(
    clippy::too_many_lines,
    clippy::option_if_let_else,
    reason = "cohesive window diff: bootstrap/snapshot adoption, respawn set, spacer recreation, spawn + reorder"
)]
pub(super) fn sync_virtual_list_window_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    indices: Query<(&Md3ListItemIndex, Has<Md3Selected>)>,
    mut lists: Query<
        (
            Entity,
            &mut Md3VirtualListState,
            Ref<Md3ScrollViewport>,
            Option<&ScrollPosition>,
            Option<Ref<ScrollViewState>>,
            &Md3VirtualListRecipe,
            &Md3ListState,
            Option<&Children>,
            Option<&Md3VirtualMaterialized>,
        ),
        Or<(
            Changed<Md3ScrollViewport>,
            Changed<ScrollPosition>,
            Changed<ScrollViewState>,
        )>,
    >,
) {
    let Some(theme) = theme.as_deref() else {
        return;
    };
    for (
        entity,
        mut state,
        viewport,
        scroll_position,
        scroll_state,
        recipe,
        list_state,
        children,
        materialized,
    ) in &mut lists
    {
        let recipe_now = *recipe;
        let selected_now = list_state.selected_index;
        let viewport_height_dp = if viewport.viewport_size.y > 0.0 {
            viewport.viewport_size.y
        } else {
            recipe_now.viewport_height_dp
        };
        // WP-2/A-16 + WP-13/SCROLL-17: the live offset normally comes
        // from the foundation state (wheel/drag/ballistic drivers own
        // it; there is no mirror into the viewport). A viewport write
        // is checked first: hosts/Md3 drivers are the only writers of
        // the viewport, so a fresh host input wins even when the
        // foundation state also changed last frame (system order in
        // `Update` is not sequenced against the foundation sync — if
        // the sync already adopted the projected write, both arms
        // agree anyway). The backend `ScrollPosition` covers native
        // writers that bypass the state (host thumb drags, ballistic
        // writes through bypass change detection).
        let scroll_y = match (&scroll_state, scroll_position) {
            _ if viewport.is_changed() || scroll_position.is_none() => viewport.offset.y,
            (Some(foundation), _) if foundation.is_changed() => foundation.offset.y,
            _ => scroll_position.map_or(viewport.offset.y, |position| position.0.y),
        };
        let window = virtual_window(
            state.total_items,
            recipe_now.pitch_dp,
            scroll_y,
            viewport_height_dp,
            // WP-13: explicit overscan wins; otherwise the overscan
            // derives from the pixel cache extent (foundation
            // `effective_overscan` formula, `cacheExtent`
            // `rendering/viewport.dart:301-303`).
            state.effective_overscan(viewport_height_dp, recipe_now.pitch_dp),
        );
        let current_children: Vec<Entity> =
            children.map_or_else(Vec::new, |children| children.iter().copied().collect());

        // Adopt the retained rows/spacers: from the materialized map
        // when present (pruned to entities still parented here), else
        // bootstrapped from the spawn-time children — index-carrying
        // children are rows, the strays before the first / after the
        // last row are the offset spacers, anything else is stray.
        let bootstrap = materialized.is_none();
        let (rows, top_spacer, bottom_spacer, previous_recipe, previous_selected) =
            if let Some(snapshot) = materialized.as_ref() {
                (
                    snapshot
                        .rows
                        .iter()
                        .filter(|(_, row)| current_children.contains(row))
                        .map(|(index, row)| (*index, *row))
                        .collect(),
                    snapshot
                        .top_spacer
                        .filter(|spacer| current_children.contains(spacer)),
                    snapshot
                        .bottom_spacer
                        .filter(|spacer| current_children.contains(spacer)),
                    snapshot.recipe,
                    snapshot.selected_index,
                )
            } else {
                let mut rows: BTreeMap<usize, Entity> = BTreeMap::new();
                let mut painted_selected = None;
                for child in &current_children {
                    if let Ok((index, selected)) = indices.get(*child) {
                        rows.insert(index.0, *child);
                        if selected {
                            painted_selected = Some(index.0);
                        }
                    }
                }
                let is_row = |child: Entity| rows.values().any(|row| *row == child);
                let first_row = current_children.iter().position(|child| is_row(*child));
                let last_row = current_children.iter().rposition(|child| is_row(*child));
                let top_candidates: Vec<Entity> = first_row.map_or_else(
                    || {
                        current_children
                            .iter()
                            .copied()
                            .filter(|child| !is_row(*child))
                            .take(1)
                            .collect()
                    },
                    |first| {
                        current_children[..first]
                            .iter()
                            .copied()
                            .filter(|child| !is_row(*child))
                            .collect()
                    },
                );
                let bottom_candidates: Vec<Entity> = last_row.map_or_else(
                    || {
                        current_children
                            .iter()
                            .copied()
                            .filter(|child| !is_row(*child))
                            .skip(1)
                            .collect()
                    },
                    |last| {
                        current_children[last + 1..]
                            .iter()
                            .copied()
                            .filter(|child| !is_row(*child))
                            .collect()
                    },
                );
                (
                    rows,
                    top_candidates.first().copied(),
                    bottom_candidates.last().copied(),
                    recipe_now,
                    painted_selected,
                )
            };
        // Children that are neither retained rows nor retained spacers
        // (externally despawned/replaced rows pruned above, stray
        // children) leave with this diff.
        let mut despawns: Vec<Entity> = current_children
            .iter()
            .copied()
            .filter(|child| {
                !rows.values().any(|row| row == child)
                    && top_spacer != Some(*child)
                    && bottom_spacer != Some(*child)
            })
            .collect();

        if window == state.visible_range {
            if bootstrap {
                // Materialize the map from the spawn-time children so
                // the next window move diffs instead of rescanning.
                commands.entity(entity).insert(Md3VirtualMaterialized {
                    rows,
                    top_spacer,
                    bottom_spacer,
                    recipe: previous_recipe,
                    selected_index: previous_selected,
                });
            }
            continue;
        }
        state.visible_range = window.clone();
        let total_items = state.total_items;

        // Rows to respawn in place: every row after a recipe change,
        // or just the selection-flipped rows after a selection change
        // (their painted colours were fixed at spawn).
        let mut respawn: BTreeSet<usize> = BTreeSet::new();
        if previous_recipe != recipe_now {
            respawn.extend(rows.keys().copied());
        } else if previous_selected != selected_now {
            for index in [previous_selected, selected_now].into_iter().flatten() {
                if rows.contains_key(&index) && window.contains(&index) {
                    respawn.insert(index);
                }
            }
        }
        let mut top_spacer = top_spacer;
        let mut bottom_spacer = bottom_spacer;
        let mut retained: BTreeMap<usize, Entity> = BTreeMap::new();
        for (index, row) in rows {
            if window.contains(&index) && !respawn.contains(&index) {
                retained.insert(index, row);
            } else {
                despawns.push(row);
            }
        }
        let mut rows = retained;

        // Spacers are stateless layout nodes (a `Node` plus
        // `Pickable::IGNORE`, no observers or focus identity), so —
        // unlike rows — they are recreated on every diff with the new
        // window's heights instead of being retained and resized.
        // This keeps the pre-diffing entity lifecycle for spacers
        // (a disjoint window jump leaves no first-window entity
        // behind) while rows diff.
        let top_height = top_spacer_height_dp(window.start, recipe_now.pitch_dp, recipe_now.gap_dp);
        let bottom_height = bottom_spacer_height_dp(
            window.end,
            total_items,
            recipe_now.pitch_dp,
            recipe_now.gap_dp,
        );
        let want_top = top_height > 0.0;
        let want_bottom = bottom_height > 0.0;
        if let Some(spacer) = top_spacer.take() {
            despawns.push(spacer);
        }
        if let Some(spacer) = bottom_spacer.take() {
            despawns.push(spacer);
        }

        for child in despawns.iter().copied() {
            commands.entity(child).despawn();
        }

        // Spawn entering rows (and any newly needed spacers) through
        // the unchanged spawn recipes, appended after the retained
        // children; the reorder below restores logical order.
        let entering: Vec<usize> = window
            .clone()
            .filter(|index| !rows.contains_key(index))
            .collect();
        let spawn_top = want_top;
        let spawn_bottom = want_bottom;
        let mut spawned_top: Option<Entity> = None;
        let mut spawned_bottom: Option<Entity> = None;
        let mut spawned_rows: Vec<(usize, Entity)> = Vec::new();
        if spawn_top || !entering.is_empty() || spawn_bottom {
            commands.entity(entity).with_children(|child| {
                if spawn_top {
                    spawned_top = spawn_spacer_entity(child, top_height);
                }
                for index in &entering {
                    let row = spawn_generated_item(
                        child,
                        theme,
                        recipe_now.item_spec,
                        *index,
                        selected_now == Some(*index),
                        recipe_now.dense,
                    );
                    spawned_rows.push((*index, row));
                }
                if spawn_bottom {
                    spawned_bottom = spawn_spacer_entity(child, bottom_height);
                }
            });
        }
        if spawn_top {
            top_spacer = spawned_top;
        }
        if spawn_bottom {
            bottom_spacer = spawned_bottom;
        }
        for (index, row) in spawned_rows.iter().copied() {
            rows.insert(index, row);
        }

        // Desired logical order: top spacer, window rows ascending,
        // bottom spacer. Projected order is the current children
        // minus the despawns plus the appended spawns in spawn order;
        // when they differ, replace the child sequence wholesale
        // (retained/new entities survive, despawned ones are gone).
        let mut desired: Vec<Entity> = Vec::with_capacity(window.len() + 2);
        if want_top && let Some(spacer) = top_spacer {
            desired.push(spacer);
        }
        for index in window {
            if let Some(row) = rows.get(&index) {
                desired.push(*row);
            }
        }
        if want_bottom && let Some(spacer) = bottom_spacer {
            desired.push(spacer);
        }
        let mut projected: Vec<Entity> = current_children
            .iter()
            .copied()
            .filter(|child| !despawns.contains(child))
            .collect();
        if spawn_top && let Some(spacer) = spawned_top {
            projected.push(spacer);
        }
        projected.extend(spawned_rows.iter().map(|(_, row)| *row));
        if spawn_bottom && let Some(spacer) = spawned_bottom {
            projected.push(spacer);
        }
        if projected != desired {
            commands.entity(entity).replace_children(&desired);
        }

        commands.entity(entity).insert(Md3VirtualMaterialized {
            rows,
            top_spacer,
            bottom_spacer,
            recipe: recipe_now,
            selected_index: selected_now,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::virtual_window;

    #[test]
    fn virtual_window_matches_spawn_windows_without_gap() {
        // The 10k spawn expectations: pitch == item height when gap is 0.
        assert_eq!(virtual_window(10_000, 56.0, 0.0, 560.0, 4), 0..14);
        assert_eq!(virtual_window(10_000, 56.0, 50_000.0, 560.0, 4), 888..906);
        assert_eq!(
            virtual_window(10_000, 56.0, 559_000.0, 560.0, 4),
            9_978..9_996
        );
    }

    #[allow(
        clippy::expect_used,
        clippy::too_many_lines,
        reason = "inline test asserts on the fixture entities it spawned through two window slides"
    )]
    #[test]
    fn window_diff_retains_still_visible_rows() {
        use super::Md3VirtualMaterialized;
        use crate::components::containment::Md3ContainmentPlugin;
        use crate::components::containment::lists::{
            Md3List, Md3ListItemIndex, Md3ListState, ONE_LINE_HEIGHT_DP,
        };
        use crate::core::layout::Md3ScrollViewport;
        use crate::foundations::theme::Md3Theme;
        use bevy::app::App;
        use bevy::ecs::entity::Entity;
        use bevy::ecs::hierarchy::Children;
        use bevy::prelude::{MinimalPlugins, Node};
        use bevy::ui::Val;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3ContainmentPlugin);
        app.insert_resource(Md3Theme::default());
        let theme = Md3Theme::default();
        let root = app.world_mut().spawn(Node::default()).id();
        let mut list = Entity::PLACEHOLDER;
        {
            let mut commands = app.world_mut().commands();
            commands.entity(root).with_children(|child| {
                list = Md3List::new()
                    .virtualized(100, ONE_LINE_HEIGHT_DP, 0)
                    .viewport_height(168.0)
                    .scroll_offset(0.0)
                    .selected_index(1)
                    .spawn(child, &theme);
            });
        }
        app.world_mut().flush();
        app.update();

        let rows_in_order = |app: &App| -> Vec<(usize, Entity)> {
            let world = app.world();
            world
                .get::<Children>(list)
                .map_or_else(Vec::new, |children| {
                    children
                        .iter()
                        .copied()
                        .filter_map(|child| {
                            world
                                .get::<Md3ListItemIndex>(child)
                                .map(|index| (index.0, child))
                        })
                        .collect()
                })
        };
        let children_of = |app: &App| -> Vec<Entity> {
            app.world()
                .get::<Children>(list)
                .map_or_else(Vec::new, |children| children.iter().copied().collect())
        };

        let initial = rows_in_order(&app);
        assert_eq!(
            initial.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
            [0, 1, 2]
        );
        let row0 = initial[0].1;
        let row1 = initial[1].1;
        let row2 = initial[2].1;
        let initial_bottom_spacer = *children_of(&app).last().expect("initial spacer");
        assert!(
            app.world().get::<Md3VirtualMaterialized>(list).is_some(),
            "the first frame materializes the row map"
        );

        // Slide by one row: 1 and 2 keep their entities, 0 despawns,
        // 3 spawns, and child order is spacer/rows/spacer again.
        app.world_mut()
            .get_mut::<Md3ScrollViewport>(list)
            .expect("viewport")
            .offset
            .y = ONE_LINE_HEIGHT_DP;
        app.update();

        let slid = rows_in_order(&app);
        assert_eq!(
            slid.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
            [1, 2, 3],
            "children stay in logical window order after the diff"
        );
        assert_eq!(slid[0].1, row1, "still-visible row 1 is retained");
        assert_eq!(slid[1].1, row2, "still-visible row 2 is retained");
        assert_ne!(slid[2].1, row1);
        assert_ne!(slid[2].1, row2);
        assert!(
            app.world().get_entity(row0).is_err(),
            "the row that left the window is despawned"
        );
        let row3 = slid[2].1;
        let children = children_of(&app);
        let top_spacer = children[0];
        assert_eq!(
            app.world().get::<Node>(top_spacer).expect("spacer").height,
            Val::Px(ONE_LINE_HEIGHT_DP)
        );
        let bottom_spacer = *children.last().expect("bottom spacer");
        assert_ne!(
            bottom_spacer, initial_bottom_spacer,
            "spacers are recreated per diff (rows are the retained entities)"
        );
        assert_eq!(
            app.world()
                .get::<Node>(bottom_spacer)
                .expect("spacer")
                .height,
            Val::Px(96.0 * ONE_LINE_HEIGHT_DP)
        );

        // Selection flip + slide: only the newly selected row (3)
        // respawns; row 2 is retained.
        app.world_mut()
            .get_mut::<Md3ListState>(list)
            .expect("list state")
            .selected_index = Some(3);
        app.world_mut()
            .get_mut::<Md3ScrollViewport>(list)
            .expect("viewport")
            .offset
            .y = 2.0 * ONE_LINE_HEIGHT_DP;
        app.update();

        let slid = rows_in_order(&app);
        assert_eq!(
            slid.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
            [2, 3, 4]
        );
        assert_eq!(slid[0].1, row2, "unrelated row 2 is retained");
        assert_ne!(
            slid[1].1, row3,
            "the newly selected row respawns with its new paint"
        );
        let children = children_of(&app);
        assert_ne!(children[0], top_spacer, "top spacer is recreated");
        let top_spacer = children[0];
        assert_eq!(
            app.world().get::<Node>(top_spacer).expect("spacer").height,
            Val::Px(2.0 * ONE_LINE_HEIGHT_DP)
        );
        assert_ne!(
            *children.last().expect("bottom spacer"),
            bottom_spacer,
            "bottom spacer is recreated"
        );
        assert_eq!(
            app.world()
                .get::<Node>(*children.last().expect("bottom spacer"))
                .expect("spacer")
                .height,
            Val::Px(95.0 * ONE_LINE_HEIGHT_DP)
        );
    }

    #[test]
    fn virtual_window_steps_by_pitch_with_gap() {
        // Pitch 66 (56 + 10 gap): offset 500 lands in item 7, not item 8.
        assert_eq!(virtual_window(100, 66.0, 500.0, 100.0, 0), 7..9);
        assert_eq!(virtual_window(0, 56.0, 0.0, 100.0, 2), 0..0);
        assert_eq!(virtual_window(10, 0.0, 0.0, 100.0, 2), 0..0);
        assert!(virtual_window(10, 56.0, f32::INFINITY, 100.0, 2).is_empty());
    }
}

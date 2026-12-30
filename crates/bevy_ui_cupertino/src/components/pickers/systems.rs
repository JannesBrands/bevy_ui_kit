//! Wheel runtime systems (WP-3):
//!
//! * [`sync_wheel_selection_system`] mirrors the foundation
//!   `ScrollViewState`/`FixedExtentSnap` offset into the
//!   `CupertinoWheelState` adapter, measures the drum height from
//!   the laid-out `ComputedNode` (C25), and reports selection
//!   crossings/settle reports (with tap-suppressed haptics, C33).
//!   All motion itself is stepped by the foundation sync pass.
//! * [`sync_wheel_visuals_system`] is the cylindrical paint sync:
//!   from the scroll offset it derives each pool slot's
//!   representative index, cylindrical centre/scale/origin
//!   (`wheel_paint.rs`), and content-space top.
//! * Programmatic date/timer column syncs animate wheels through
//!   `FixedExtentSnap::animate_to_item`.
//! * Font and tab-stop syncs are unchanged from the pre-WP-3 stack.

use super::{
    AlignItems, BandContainerKind, Changed, Commands, CupertinoColors, CupertinoDateColumn,
    CupertinoDatePickerState, CupertinoDynamicColor, CupertinoTextColor, CupertinoThemeData,
    CupertinoTimerPickerState, CupertinoWheelItemText, CupertinoWheelKind, CupertinoWheelLayout,
    CupertinoWheelState, CupertinoWheelTarget, CupertinoWheelUnitLabel, DATE_PICKER_COLUMN_PAD_DP,
    DATE_PICKER_WIDTH, Entity, JustifyContent, Node, PositionType, Query, Res,
    TIMER_PICKER_FONT_MAGNIFICATION, Text, TextColor, Val, usize_to_f32,
};
use crate::foundations::colors::CupertinoThemeScope;
use crate::foundations::localization::CupertinoLocalizations;
use crate::foundations::localization_scope::{
    CupertinoLocalizationInputs, CupertinoLocalizationScope, scoped_localizations,
};
use crate::foundations::scope::scope_locale;
use bevy::a11y::AccessibilityNode;
use bevy::ecs::change_detection::{DetectChanges as _, Ref};
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Added, Or, Without};
use bevy::ecs::system::ParamSet;
use bevy::math::Vec2;
use bevy::text::{Justify, LetterSpacing, TextFont, TextLayout, TextLayoutInfo};
use bevy::ui::{BackgroundColor, ComputedNode, ScrollPosition, UiRect, UiTransform, Val2};
use bevy_ui_foundation::SemanticsProperties;
use bevy_ui_foundation::numeric::i32_to_f32;
use bevy_ui_foundation::scroll::{FixedExtentSnap, ScrollAxis, ScrollViewState};
use bevy_ui_foundation::{UiOpacity, VirtualListBuilder};

use super::wheel_observers::{localized_timer_unit_word, sync_wheel_accessibility};
use super::wheel_paint::{
    BandCopyData, BandRowKind, TimerColumnLayout, band_row_kind, band_row_needs_outside_copy,
    cylindrical_center_offset_px, date_column_text_alignment, dimmed_row_color, drum_edge_opacity,
    magnified_center_offset_px, row_scales, row_translation_x, timer_label_width_px,
    timer_number_width_px,
};

pub(super) fn sync_date_picker_scope_locale_system(
    theme: Option<Res<CupertinoThemeData>>,
    mut owners: Query<(Entity, &mut CupertinoDatePickerState)>,
    mut wheels: Query<(&CupertinoWheelTarget, &mut CupertinoWheelState)>,
    theme_scopes_changed: Query<Ref<CupertinoThemeScope>>,
    theme_scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut removed_theme_scopes: RemovedComponents<CupertinoThemeScope>,
    reparented: Query<(), Or<(Added<ChildOf>, Changed<ChildOf>)>>,
) {
    let scope_dirty = removed_theme_scopes.read().count() > 0
        || theme_scopes_changed.iter().any(|scope| scope.is_changed())
        || reparented.iter().next().is_some();
    if !scope_dirty {
        return;
    }
    let mut updated: std::collections::HashMap<Entity, CupertinoDatePickerState> =
        std::collections::HashMap::new();
    for (owner, mut state) in &mut owners {
        let effective = scope_locale(owner, &theme_scopes, &parents)
            .or_else(|| theme.as_deref().map(|theme| theme.locale.clone()));
        let Some(effective) = effective else {
            continue;
        };
        if state.locale != effective {
            state.locale = effective;
            updated.insert(owner, state.clone());
        }
    }
    if updated.is_empty() {
        return;
    }
    refresh_date_picker_wheels(&mut wheels, &updated);
}

/// Regenerates the materialized label/semantics vectors and swaps the
/// lazy medium-date/year providers for every wheel of an updated date
/// picker owner.
fn refresh_date_picker_wheels(
    wheels: &mut Query<(&CupertinoWheelTarget, &mut CupertinoWheelState)>,
    updated: &std::collections::HashMap<Entity, CupertinoDatePickerState>,
) {
    for (target, mut wheel) in wheels.iter_mut() {
        let CupertinoWheelKind::DateColumn(column) = target.kind else {
            continue;
        };
        let Some(owner_state) = updated.get(&target.owner) else {
            continue;
        };
        if wheel.label_provider.is_some() {
            // Lazy columns (medium date/year): swap the provider for
            // one closing over the re-localized snapshot, exactly like
            // the spawn in `date_spawn`.
            let snapshot = owner_state.clone();
            wheel.label_provider = Some(super::wheel::WheelLabelProvider::new(move |index| {
                snapshot.column_label_at(column, index)
            }));
        } else {
            wheel.labels.clone_from(&owner_state.column_labels(column));
            wheel
                .semantics_labels
                .clone_from(&owner_state.column_semantics_labels(column));
        }
    }
}

/// Live date-picker localization (CUP-F09): applies the effective
/// (scope-aware) localization strings — AM/PM labels, today label, and
/// hour/minute semantics formats — to each picker owner and regenerates
/// its wheels' labels/semantics without a respawn.
///
/// Gated on resource/scope/removal/reparent changes and newly added
/// owner states, mirroring the timer-wheel paint cache busting;
/// `date_order` stays a spawn snapshot because the column layout is
/// spawned once.
pub(super) fn sync_date_picker_localizations_system(
    mut localization_inputs: CupertinoLocalizationInputs,
    mut owners: ParamSet<(
        Query<(Entity, &mut CupertinoDatePickerState)>,
        Query<(), Added<CupertinoDatePickerState>>,
    )>,
    mut wheels: Query<(&CupertinoWheelTarget, &mut CupertinoWheelState)>,
) {
    let loc_dirty = localization_inputs.changed();
    let owns_added = owners.p1().iter().next().is_some();
    if !loc_dirty && !owns_added {
        return;
    }
    let mut updated: std::collections::HashMap<Entity, CupertinoDatePickerState> =
        std::collections::HashMap::new();
    for (owner, mut state) in &mut owners.p0() {
        let effective = localization_inputs.resolve(owner);
        if state.apply_localization_strings(effective) {
            updated.insert(owner, state.clone());
        }
    }
    if updated.is_empty() {
        return;
    }
    refresh_date_picker_wheels(&mut wheels, &updated);
}

/// Cylindrical paint sync (WP-3/C26/C27): positions pool rows from the
/// foundation scroll offset.
///
/// For each pool slot, the representative index recycles in place (labels
/// compared as `&str` before any clone; builder rows are despawned/rebuilt
/// through the `VirtualItemBuildFn` delegate).
///
/// The row's content-space `top` is
/// `legal_offset + centre + sin(angle) * radius - extent / 2` (the root's
/// `ScrollPosition` shifts content back to screen space), and its
/// `UiTransform` carries the non-uniform cylindrical scale plus the off-axis
/// origin translation from the measured column width.
///
/// Rows crossing the drum edge cull to opacity 0 (audit P01-1/P02-1/P03-1).
/// The spacer height, timer-unit top/left, and default overlay top follow the
/// same legal-offset arithmetic. Writes land only on divergence, so a parked
/// wheel stays quiet.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive paint pass over pool rows, unit label, overlay, and a11y per wheel"
)]
pub(super) fn sync_wheel_visuals_system(
    mut wheels: Query<(
        Entity,
        &CupertinoWheelState,
        &CupertinoWheelTarget,
        &ScrollViewState,
        Option<&ScrollPosition>,
        Option<&ComputedNode>,
        &mut CupertinoWheelLayout,
        Option<&mut SemanticsProperties>,
        Option<&VirtualListBuilder>,
    )>,
    mut dates: Query<&mut CupertinoDatePickerState>,
    timers: Query<&CupertinoTimerPickerState>,
    loc_scopes: Query<&CupertinoLocalizationScope>,
    parents: Query<&ChildOf>,
    // Spacer/overlay nodes, pool rows, and unit labels all carry
    // `&mut Node`; the ParamSet keeps the three node accesses
    // sequentially disjoint (B0001).
    mut node_access: ParamSet<(
        Query<&mut Node>,
        Query<(
            Entity,
            &mut CupertinoWheelItemText,
            Option<&mut Text>,
            Option<&mut TextColor>,
            Option<&TextFont>,
            Option<&LetterSpacing>,
            Option<&mut TextLayout>,
            Option<&TextLayoutInfo>,
            Option<&ComputedNode>,
            &mut Node,
            &mut UiTransform,
        )>,
        Query<
            (
                &CupertinoWheelUnitLabel,
                &mut Text,
                Option<&TextLayoutInfo>,
                Option<&ComputedNode>,
                &mut Node,
            ),
            Without<CupertinoWheelItemText>,
        >,
        Query<&ComputedNode>,
        Query<&mut BackgroundColor>,
        Query<(
            Entity,
            &super::CupertinoWheelBandCopy,
            Option<&mut Text>,
            Option<&mut TextColor>,
            Option<&mut TextFont>,
            Option<&mut LetterSpacing>,
            Option<&mut TextLayout>,
            &mut Node,
            &mut UiTransform,
            &mut bevy::prelude::Visibility,
        )>,
    )>,
    theme: Res<CupertinoThemeData>,
    localizations: Option<Res<CupertinoLocalizations>>,
    loc_scopes_changed: Query<Ref<CupertinoLocalizationScope>>,
    mut removed_loc_scopes: RemovedComponents<CupertinoLocalizationScope>,
    reparented_loc: Query<(), Or<(Added<ChildOf>, Changed<ChildOf>)>>,
    mut previous_loc_snapshot: bevy::ecs::system::Local<Option<CupertinoLocalizations>>,
    mut commands: Commands,
) {
    // WP-28-1/CUP-F09: a localization edit (resource or subtree
    // scope) must bust the paint cache below, or a parked timer
    // wheel would keep its English unit word/semantics forever —
    // the cache key knows nothing about strings.
    let loc_snapshot_changed = match (&*previous_loc_snapshot, localizations.as_deref()) {
        (Some(previous), Some(current)) if previous == current => false,
        (_, Some(current)) => {
            *previous_loc_snapshot = Some(current.clone());
            true
        }
        (Some(_), None) => {
            *previous_loc_snapshot = None;
            true
        }
        (None, None) => false,
    };
    let loc_changed = loc_snapshot_changed
        || removed_loc_scopes.read().count() > 0
        || loc_scopes_changed.iter().any(|scope| scope.is_changed())
        || reparented_loc.iter().next().is_some();
    for (
        wheel_entity,
        state,
        target,
        scroll_state,
        scroll_position,
        computed,
        mut layout,
        mut wheel_a11y,
        builder,
    ) in &mut wheels
    {
        let extent = state.item_extent();
        let height = state.drum_height();
        let count = state.item_count();
        let pool_size = state.slot_pool_size();
        let anchor = state.slot_pool_anchor(pool_size);
        // CUP-04: distances run pivot-relative so a rebased wheel's
        // sub-item fraction survives `f32` (the domain anchor can
        // sit millions of rows out). At pivot `0` this is the
        // historical domain arithmetic verbatim.
        let anchor_rel = anchor.saturating_sub(state.index_offset());
        let anchor_f32 = i32_to_f32(i32::try_from(anchor_rel).unwrap_or(if anchor_rel < 0 {
            i32::MIN
        } else {
            i32::MAX
        }));
        layout.item_offset = -anchor_f32;

        // Spacer carries the pinned content extent (C25 follows the
        // measured drum height synced into the adapter). CUP-04:
        // an unbounded wheel's spacer is one drum tall — its
        // symbolic domain range lives only in the pinned scroll
        // extents, never in a materialized node.
        let content_extent = if state.is_unbounded() {
            height
        } else {
            usize_to_f32(count.saturating_sub(1)).mul_add(extent, height)
        };
        if let Ok(mut spacer_node) = node_access.p0().get_mut(layout.spacer)
            && spacer_node.height != Val::Px(content_extent)
        {
            spacer_node.height = Val::Px(content_extent);
        }

        // Screen-space shift applied by layout = the legal
        // ScrollPosition the foundation sync wrote.
        let legal_px = scroll_position.map_or_else(
            || scroll_state.clamped_offset(scroll_state.offset).y,
            |position| position.0.y,
        );
        let measured_width = computed.map(|computed| {
            FixedExtentSnap::viewport_extent_from_computed(computed, ScrollAxis::Horizontal)
        });
        let width_px = state.paint_width_px(measured_width);
        let rep_frac = state.relative_offset_items();

        // Date columns grey invalid rows (WP-4/C32): the owner state
        // decides per logical row; plain/timer wheels have no owner
        // state and every row stays valid.
        let date_owner = match target.kind {
            CupertinoWheelKind::DateColumn(column) => dates
                .get(target.owner)
                .ok()
                .map(|owner_state| (column, owner_state)),
            CupertinoWheelKind::Picker | CupertinoWheelKind::TimerColumn(_) => None,
        };

        // Date columns: Flutter's per-item `Align`/`Padding` placement
        // (row text justification + pad) and the layout delegate's
        // column slots — measured content plus 2×12 dp pads, leftover
        // width split between the first and last columns, the whole
        // picker (`max(320, total)`) centred in a wider parent
        // (`_DatePickerLayoutDelegate`, `date_picker.dart:105-150`).
        // The slot share is re-derived from the measured owner width
        // so a parent-filled picker follows its laid-out width;
        // writes land only on divergence. A picker showing the `:`
        // separator keeps its spawn shares (the separator node has no
        // wheel to re-measure through).
        let date_alignment = date_owner.as_ref().map(|(column, owner_state)| {
            let columns = owner_state.columns();
            let position = columns.iter().position(|candidate| candidate == column);
            let alignment = date_column_text_alignment(
                owner_state.mode(),
                position.unwrap_or(0),
                columns.len(),
            );
            let alignment = if theme.direction.is_rtl() {
                alignment.mirrored()
            } else {
                alignment
            };
            let content_width = owner_state.measured_column_content_width(
                *column,
                theme.text_theme.date_time_picker.font_size,
            );
            (alignment, content_width, columns, position)
        });
        if let Some((_, _, columns, Some(position))) = &date_alignment
            && !columns.contains(&CupertinoDateColumn::TimeSeparator)
            && let Ok(owner_node) = node_access.p3().get(target.owner)
        {
            let owner_width = owner_node.size().x * owner_node.inverse_scale_factor;
            if owner_width > 0.0 && owner_width.is_finite() {
                let font_size = theme.text_theme.date_time_picker.font_size;
                let pad2 = DATE_PICKER_COLUMN_PAD_DP * 2.0;
                let contents: Vec<f32> = columns
                    .iter()
                    .map(|column| {
                        date_owner.as_ref().map_or(0.0, |(_, owner_state)| {
                            owner_state.measured_column_content_width(*column, font_size)
                        })
                    })
                    .collect();
                let total: f32 = contents.iter().map(|c| c + pad2).sum();
                let max_width = total.max(DATE_PICKER_WIDTH);
                let remaining = max_width.min(owner_width);
                let extra = remaining - total;
                let edge = *position == 0 || *position + 1 == columns.len();
                let slot = (contents.get(*position).copied().unwrap_or(0.0)
                    + pad2
                    + if edge { extra / 2.0 } else { 0.0 })
                .max(0.0);
                let share = Val::Percent(100.0 * slot / owner_width);
                if let Ok(mut wheel_node) = node_access.p0().get_mut(wheel_entity) {
                    if wheel_node.width != share {
                        wheel_node.width = share;
                    }
                    if *position == 0 {
                        let margin_left = ((owner_width - remaining) / 2.0).max(0.0);
                        if wheel_node.margin.left != Val::Px(margin_left) {
                            wheel_node.margin.left = Val::Px(margin_left);
                        }
                    }
                }
            }
        }
        let backdrop = theme.resolved_scaffold_background_color();

        // Paint cache: when the fractional offset, drum height,
        // column width, item count, and pool anchor are unchanged
        // since the last full pass, every row's cylindrical
        // projection (`asin`/`sin`/`cos` per row) and recycle/label
        // outcome is identical — skip the whole per-wheel pass
        // instead of scanning every pool row of every wheel each
        // frame. Date columns are exempt: their row validity also
        // follows the owner date at a fixed offset (e.g. February
        // greying day rows while the day wheel itself is parked).
        // The timer unit label's `left` derives from the magnified
        // picker font size (audit P03-2), so the size joins the
        // paint-cache key: a font-size-only theme edit repaints the
        // label instead of leaving it parked on the old measure.
        let picker_font_size = theme.text_theme.picker.font_size * TIMER_PICKER_FONT_MAGNIFICATION;
        let cacheable = !matches!(target.kind, CupertinoWheelKind::DateColumn(_));
        // Centred (timer) rows derive their top pad from the laid-out
        // line height, which only exists after the first text layout:
        // don't park the pass until a paint has measured it (the
        // font-size key below re-busts the cache on theme edits).
        let centred_kind = matches!(
            target.kind,
            CupertinoWheelKind::DateColumn(_) | CupertinoWheelKind::TimerColumn(_)
        );
        if cacheable
            && (!centred_kind || layout.paint_line_height > 0.0)
            && !theme.is_changed()
            && !loc_changed
            && layout.paint_primed
            && layout.paint_offset_items.to_bits() == rep_frac.to_bits()
            && layout.paint_height.to_bits() == height.to_bits()
            && layout.paint_width.to_bits() == width_px.to_bits()
            && layout.paint_count == count
            && layout.paint_anchor == anchor
            && layout.paint_picker_font_size.to_bits() == picker_font_size.to_bits()
        {
            continue;
        }
        layout.paint_offset_items = rep_frac;
        layout.paint_height = height;
        layout.paint_width = width_px;
        layout.paint_count = count;
        layout.paint_anchor = anchor;
        layout.paint_picker_font_size = picker_font_size;
        layout.paint_primed = true;

        // Effective localizations for this wheel (WP-28-1/CUP-F09):
        // the nearest localization scope over the global resource,
        // resolved once per timer wheel per pass.
        let fallback_loc = CupertinoLocalizations::default();
        let effective_loc: Option<CupertinoLocalizations> = match target.kind {
            CupertinoWheelKind::TimerColumn(_) => Some(scoped_localizations(
                wheel_entity,
                localizations.as_deref().unwrap_or(&fallback_loc),
                &loc_scopes,
                &parents,
            )),
            _ => None,
        };

        // Timer columns place the number and its unit label as one
        // group, derived from the measured column width and the
        // effective unit words (the paint-cache key above busts on
        // font-size and localization edits).
        let timer_layout = match (target.kind, effective_loc.as_ref()) {
            (CupertinoWheelKind::TimerColumn(column), Some(loc)) => {
                let columns = timers
                    .get(target.owner)
                    .map_or_else(|_| Vec::new(), CupertinoTimerPickerState::columns);
                let position = columns.iter().position(|candidate| *candidate == column);
                Some(TimerColumnLayout::new(
                    width_px,
                    timer_number_width_px(
                        state,
                        picker_font_size,
                        layout.measured_row_width_ratio,
                        theme.text_theme.picker.letter_spacing,
                    ),
                    timer_label_width_px(
                        loc,
                        column,
                        picker_font_size,
                        layout.measured_unit_width_ratio,
                        theme.text_theme.picker.letter_spacing,
                    ),
                    position.unwrap_or(0),
                    columns.len(),
                ))
            }
            _ => None,
        };
        let off_axis_factor =
            timer_layout.map_or_else(|| state.off_axis_factor(), |layout| layout.off_axis_factor);

        let mut selected_label: Option<String> = None;
        let mut measured_line_height: Option<f32> = None;
        let mut measured_row_width: f32 = 0.0;
        // Magnifier band split (Flutter `_paintChildWithMagnifier`,
        // `list_wheel_viewport.dart:888`): taken whenever the
        // magnifier is on OR the centre opacity is below 1, at every
        // offset including rest — at rest the neighbours count as
        // inCenter and their cylindrical parts clip to the band
        // halves. Measured on the date-picker rest shot (m=1.119):
        // the "May" descender above the selection ends 22 dp above
        // the drum centre, clear of the band top at 17.9 dp, so no
        // glyph crosses there; the split only becomes visible once
        // `32 * m / 2` passes the descender depth (~m > 1.375 for
        // 21 pt text in a 32 dp extent). Copies are static at rest:
        // application writes land only on divergence and the parked
        // paint pass is cache-gated above.
        let band_active = state.splits_at_band();
        // Several rows can be inCenter on the same side at once
        // (magnification >= 1: row tops one extent apart in an
        // interval of width m extents), so outside copies collect
        // per row, never a single overwriting slot.
        let mut band_copies: Vec<BandCopyData> = Vec::new();
        let mut top_outside_copies: Vec<BandCopyData> = Vec::new();
        let mut bottom_outside_copies: Vec<BandCopyData> = Vec::new();
        for (
            item_entity,
            mut item,
            mut text,
            mut text_color,
            row_font,
            row_spacing,
            mut text_layout,
            text_info,
            row_computed,
            mut node,
            mut transform,
        ) in &mut node_access.p1()
        {
            if item.wheel != wheel_entity {
                continue;
            }
            let unwrapped = anchor.saturating_add(i64::try_from(item.index).unwrap_or(i64::MAX));
            let logical = state.pool_logical_index(unwrapped);

            // Recycle: builder subtrees rebuild on index change.
            if item.logical_index != logical {
                item.logical_index = logical;
                if let Some(builder) = builder {
                    if let Some(old) = item.built.take() {
                        commands.entity(old).despawn();
                    }
                    if let Some(index) = logical {
                        item.built = Some(builder.build(index, &mut commands, item_entity));
                    }
                }
            }

            // Desired plain label (text rows only), from the central
            // list or the lazy provider (CUP-14 pool recycling;
            // `None` only for a label-less hand-built wheel, whose
            // slots keep their spawned labels).
            let central_label: Option<String> =
                logical.map_or(Some(String::new()), |index| state.label_string_at(index));
            if let Some(desired) = &central_label
                && item.label != *desired
            {
                desired.clone_into(&mut item.label);
            }

            let distance = usize_to_f32(item.index) + anchor_f32 - rep_frac;
            // Magnifier band split (Flutter `_paintChildWithMagnifier`):
            // inCenter text rows paint through their copies instead —
            // the original hides (opacity 0) and the band/outside copies
            // below carry the magnified-inside / dimmed-outside
            // parts. Builder rows keep whole-row painting (their
            // subtrees cannot be copied).
            let band_kind = if band_active {
                band_row_kind(distance, height, extent, state.magnification())
            } else {
                BandRowKind::Outside
            };
            let copyable_row = text.is_some() && item.built.is_none() && logical.is_some();
            let band_hidden = band_active && copyable_row && band_kind != BandRowKind::Outside;
            // Audit P01-1/P02-1/P03-1: rows whose cylindrical span
            // crosses or leaves the drum cull to opacity 0 (never
            // sliced at the edge); inside rows keep the centre/
            // neighbour split verbatim.
            let opacity = if band_hidden {
                0.0
            } else {
                logical.map_or(0.0, |index| {
                    drum_edge_opacity(
                        state.item_opacity(index),
                        distance,
                        height,
                        extent,
                        state.diameter_ratio(),
                        state.squeeze(),
                    )
                })
            };
            let valid = logical.is_none_or(|index| {
                date_owner
                    .as_ref()
                    .is_none_or(|(column, owner_state)| owner_state.row_is_valid(*column, index))
            });
            // Invalid rows paint `inactiveGray` (Flutter
            // `_themeTextStyle(isValid: false)`,
            // `date_picker.dart:56-61`); builder-built subtrees
            // keep host colours and only lose their slot's own
            // accessibility node below (Flutter
            // `ExcludeSemantics`, `date_picker.dart:904-911`).
            let base = if valid {
                item.base
            } else {
                CupertinoColors::INACTIVE_GRAY
            };
            // A text-theme colour edit lands in `item.base`
            // through the font sync while the wheel is parked;
            // repaint when the effective base diverges from the
            // last painted one, not only on opacity/validity. The
            // dimmed colour is solved against the scaffold backdrop
            // (Flutter's sRGB opacity layer vs Bevy's linear blend)
            // and compared against the live `TextColor`, so a
            // backdrop (light/dark) switch repaints even when the
            // binding is unchanged. The marker carries the solved
            // colour as a constant binding so the theme colour sync
            // re-resolves to the same solved value instead of the
            // unsolved translucent binding; the paint pass re-solves
            // it on the next theme change (the cache bust above).
            let desired_color = dimmed_row_color(theme.resolved_color(&base), backdrop, opacity);
            let colour_changed = text_color
                .as_ref()
                .is_some_and(|current| current.0 != desired_color);
            if (item.opacity - opacity).abs() > f32::EPSILON
                || item.valid != valid
                || item.painted_base != base
                || colour_changed
            {
                item.opacity = opacity;
                item.valid = valid;
                item.painted_base = base;
                if let Some(text_color) = text_color.as_deref_mut() {
                    text_color.0 = desired_color;
                    commands.entity(item_entity).insert(CupertinoTextColor(
                        CupertinoDynamicColor::new(desired_color),
                    ));
                } else {
                    commands.entity(item_entity).insert(UiOpacity(opacity));
                }
                if !valid {
                    commands.entity(item_entity).remove::<AccessibilityNode>();
                }
            }

            // Date-column text placement (Flutter's per-item
            // `Align` + `Padding`): justification and pad are
            // written only on divergence. Date/timer items are
            // also centred vertically in the extent (Flutter's
            // `Align`); Bevy top-aligns the line box in the fixed
            // row box, so the top pad carries half the slack
            // (plain-picker items sit at the extent top in Flutter
            // too, and keep a zero top pad).
            if let Some((alignment, _, _, _)) = &date_alignment {
                // Read immutably first: `as_deref_mut` alone would
                // mark the layout changed on every pass.
                let justify = alignment.justify();
                let justify_stale = text_layout
                    .as_ref()
                    .is_some_and(|layout| layout.justify != justify);
                if justify_stale && let Some(layout) = text_layout.as_deref_mut() {
                    layout.justify = justify;
                }
            }
            let centred_rows = matches!(
                target.kind,
                CupertinoWheelKind::DateColumn(_) | CupertinoWheelKind::TimerColumn(_)
            );
            if centred_rows || date_alignment.is_some() {
                let (pad_left, pad_right) = date_alignment
                    .as_ref()
                    .map_or((0.0, 0.0), |align| align.0.padding_px(width_px, align.1));
                let pad_top = if centred_rows {
                    match (&text_info, &row_computed) {
                        (Some(info), Some(computed)) => {
                            // Widest laid-out row width feeds the
                            // owner's measured column cache (Flutter
                            // measures every label with TextPainter;
                            // pooled rows converge on the same value).
                            let row_width = info.size.x * computed.inverse_scale_factor;
                            if row_width > measured_row_width && row_width.is_finite() {
                                measured_row_width = row_width;
                            }
                            super::wheel_paint::row_line_height_px(
                                info,
                                computed.inverse_scale_factor,
                            )
                            .map_or(0.0, |line_height| {
                                if measured_line_height.is_none() {
                                    measured_line_height = Some(line_height);
                                }
                                ((extent - line_height) / 2.0).max(0.0)
                            })
                        }
                        _ => 0.0,
                    }
                } else {
                    0.0
                };
                let desired_padding = UiRect::new(
                    Val::Px(pad_left),
                    Val::Px(pad_right),
                    Val::Px(pad_top),
                    Val::Px(0.0),
                );
                if node.padding != desired_padding {
                    node.padding = desired_padding;
                }
            }

            let scale_xy = if logical.is_some() {
                row_scales(
                    distance,
                    height,
                    extent,
                    state.diameter_ratio(),
                    state.squeeze(),
                    state.perspective(),
                    state.splits_at_band(),
                    state.magnification(),
                )
            } else {
                Vec2::ONE
            };
            if (item.scale - scale_xy.y).abs() > f32::EPSILON {
                item.scale = scale_xy.y;
            }
            let content_shift = timer_layout.map_or(0.0, |layout| {
                layout.row_shift_px(
                    &item.label,
                    picker_font_size,
                    theme.text_theme.picker.letter_spacing,
                )
            });
            let desired_translation = Val2::new(
                Val::Px(row_translation_x(
                    width_px,
                    off_axis_factor,
                    scale_xy.x,
                    content_shift,
                )),
                Val::Px(0.0),
            );
            if transform.scale != scale_xy || transform.translation != desired_translation {
                transform.scale = scale_xy;
                transform.translation = desired_translation;
            }

            let desired_top = legal_px
                + height / 2.0
                + cylindrical_center_offset_px(
                    distance,
                    height,
                    extent,
                    state.diameter_ratio(),
                    state.squeeze(),
                    state.perspective(),
                )
                - extent / 2.0;
            if node.top != Val::Px(desired_top) {
                node.top = Val::Px(desired_top);
            }

            // Rows always paint their plain label; timer wheels carry
            // the unit on the separate overlay label below (WP-12 C34,
            // Flutter's `_buildLabel`).
            let desired_label: &str = central_label.as_deref().unwrap_or(item.label.as_str());
            if logical == Some(state.selected_index())
                && state.selected_label().is_none()
                && selected_label.is_none()
                && text.is_some()
            {
                selected_label = Some(desired_label.to_owned());
            }
            if let Some(text) = text.as_mut()
                && text.0 != desired_label
            {
                desired_label.clone_into(&mut text.0);
            }

            // Collect this row's band/outside copy data (applied
            // after the loop; the original row is hidden above).
            if band_hidden && let Some(font) = row_font {
                let top_px = desired_top;
                let translation_x = match desired_translation.x {
                    Val::Px(x) => x,
                    _ => 0.0,
                };
                let data = BandCopyData {
                    label: item.label.clone(),
                    base,
                    font: font.clone(),
                    letter_spacing: row_spacing.copied(),
                    justify: text_layout
                        .as_deref()
                        .map_or(Justify::Center, |layout| layout.justify),
                    distance,
                    content_shift,
                    off_axis_factor,
                    padding: node.padding,
                    scale_xy,
                    translation_x,
                    screen_top_cyl: top_px - legal_px,
                };
                match band_kind {
                    BandRowKind::InCenterTop => {
                        if band_row_needs_outside_copy(
                            band_kind,
                            distance,
                            height,
                            extent,
                            state.magnification(),
                        ) {
                            top_outside_copies.push(data.clone());
                        }
                        band_copies.push(data);
                    }
                    BandRowKind::InCenterBottom => {
                        if band_row_needs_outside_copy(
                            band_kind,
                            distance,
                            height,
                            extent,
                            state.magnification(),
                        ) {
                            bottom_outside_copies.push(data.clone());
                        }
                        band_copies.push(data);
                    }
                    BandRowKind::Outside => {}
                }
            }
        }

        if let Some(line_height) = measured_line_height
            && layout.paint_line_height.to_bits() != line_height.to_bits()
        {
            layout.paint_line_height = line_height;
        }

        if measured_row_width > 0.0
            && let Some((column, _)) = &date_owner
            && let Ok(mut owner) = dates.get_mut(target.owner)
        {
            owner.record_measured_content_width(
                *column,
                measured_row_width,
                theme.text_theme.date_time_picker.font_size,
            );
        }

        // Timer number width cache (see `timer_number_width_px`):
        // the widest pooled row this pass, as a font-size ratio.
        if measured_row_width > 0.0 && picker_font_size > 0.0 {
            let ratio = measured_row_width / picker_font_size;
            if ratio > layout.measured_row_width_ratio {
                layout.measured_row_width_ratio = ratio;
            }
        }

        // Magnifier band copies (Flutter `_paintChildWithMagnifier`):
        // containers follow the legal offset; copies paint the
        // inCenter rows' band and clipped outside parts whenever
        // the split path is active (also at rest, where the copies
        // are static), and stay hidden otherwise.
        if layout.band_containers.is_some() {
            let magnification = state.magnification();
            let band_height = extent * magnification;
            let band_top_screen = height / 2.0 - band_height / 2.0;
            let band_bottom_screen = band_top_screen + band_height;
            if let Some(containers) = layout.band_containers {
                let specs = [
                    (0.0_f32, band_top_screen),
                    (band_top_screen, band_height),
                    (band_bottom_screen, (height - band_bottom_screen).max(0.0)),
                ];
                for (container, (screen_top, container_height)) in containers.iter().zip(specs) {
                    if let Ok(mut node) = node_access.p0().get_mut(*container) {
                        let desired_top = Val::Px(legal_px + screen_top);
                        if node.top != desired_top {
                            node.top = desired_top;
                        }
                        if node.height != Val::Px(container_height) {
                            node.height = Val::Px(container_height);
                        }
                    }
                }
            }
            // Grow the copy pools when the collected rows outnumber
            // the spawned slots (the magnification was raised at
            // runtime past the spawn sizing): steady state spawns
            // nothing, and surplus slots stay hidden below.
            if band_active && let Some(containers) = layout.band_containers {
                let needed = [
                    (
                        BandContainerKind::TopOutside,
                        top_outside_copies.len(),
                        containers[0],
                    ),
                    (BandContainerKind::Band, band_copies.len(), containers[1]),
                    (
                        BandContainerKind::BottomOutside,
                        bottom_outside_copies.len(),
                        containers[2],
                    ),
                ];
                let mut existing = [0_usize; 3];
                for (_, copy, ..) in &mut node_access.p5() {
                    if copy.wheel == wheel_entity {
                        let slot_count = match copy.kind {
                            BandContainerKind::TopOutside => &mut existing[0],
                            BandContainerKind::Band => &mut existing[1],
                            BandContainerKind::BottomOutside => &mut existing[2],
                        };
                        *slot_count = (*slot_count).max(copy.slot + 1);
                    }
                }
                for (kind_index, (kind, need, container)) in needed.into_iter().enumerate() {
                    for slot in existing[kind_index]..need {
                        commands.spawn((
                            Text::new(""),
                            TextFont::default(),
                            LetterSpacing::Px(0.0),
                            TextColor(bevy::prelude::Color::WHITE),
                            TextLayout::justify(Justify::Center),
                            Node {
                                position_type: PositionType::Absolute,
                                top: Val::Px(0.0),
                                left: Val::Px(0.0),
                                width: Val::Percent(100.0),
                                height: Val::Px(extent),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..Node::default()
                            },
                            bevy::prelude::Visibility::Hidden,
                            bevy::picking::Pickable::IGNORE,
                            super::CupertinoWheelBandCopy {
                                wheel: wheel_entity,
                                kind,
                                slot,
                            },
                            ChildOf(container),
                        ));
                    }
                }
            }
            for (
                _copy_entity,
                copy,
                mut text,
                mut color,
                mut font,
                mut spacing,
                mut copy_layout,
                mut node,
                mut transform,
                mut visibility,
            ) in &mut node_access.p5()
            {
                if copy.wheel != wheel_entity {
                    continue;
                }
                let data = if band_active {
                    match copy.kind {
                        BandContainerKind::Band => band_copies.get(copy.slot),
                        BandContainerKind::TopOutside => top_outside_copies.get(copy.slot),
                        BandContainerKind::BottomOutside => bottom_outside_copies.get(copy.slot),
                    }
                } else {
                    None
                };
                let Some(data) = data else {
                    if *visibility != bevy::prelude::Visibility::Hidden {
                        *visibility = bevy::prelude::Visibility::Hidden;
                    }
                    continue;
                };
                if text.as_ref().is_some_and(|t| t.0 != data.label)
                    && let Some(text) = text.as_deref_mut()
                {
                    data.label.clone_into(&mut text.0);
                }
                if font.as_ref().is_some_and(|f| **f != data.font)
                    && let Some(font) = font.as_deref_mut()
                {
                    *font = data.font.clone();
                }
                if let (Some(current), Some(ls)) = (spacing.as_ref(), data.letter_spacing.as_ref())
                    && **current != *ls
                    && let Some(spacing) = spacing.as_deref_mut()
                {
                    *spacing = *ls;
                }
                if copy_layout
                    .as_ref()
                    .is_some_and(|layout| layout.justify != data.justify)
                    && let Some(layout) = copy_layout.as_deref_mut()
                {
                    layout.justify = data.justify;
                }
                let base_resolved = theme.resolved_color(&data.base);
                let desired_color = if copy.kind == BandContainerKind::Band {
                    dimmed_row_color(base_resolved, backdrop, 1.0)
                } else {
                    dimmed_row_color(
                        base_resolved,
                        backdrop,
                        state.over_and_under_center_opacity(),
                    )
                };
                if color.as_ref().is_some_and(|c| c.0 != desired_color)
                    && let Some(color) = color.as_deref_mut()
                {
                    color.0 = desired_color;
                }
                let (desired_top, desired_scale, desired_translation) = match copy.kind {
                    BandContainerKind::Band => {
                        let centre = height / 2.0
                            + magnified_center_offset_px(data.distance, extent, magnification);
                        (
                            centre - extent / 2.0 - band_top_screen,
                            Vec2::splat(magnification),
                            Val2::new(
                                Val::Px(row_translation_x(
                                    width_px,
                                    data.off_axis_factor,
                                    magnification,
                                    data.content_shift,
                                )),
                                Val::Px(0.0),
                            ),
                        )
                    }
                    BandContainerKind::TopOutside => (
                        data.screen_top_cyl,
                        data.scale_xy,
                        Val2::new(Val::Px(data.translation_x), Val::Px(0.0)),
                    ),
                    BandContainerKind::BottomOutside => (
                        data.screen_top_cyl - band_bottom_screen,
                        data.scale_xy,
                        Val2::new(Val::Px(data.translation_x), Val::Px(0.0)),
                    ),
                };
                let desired_top = Val::Px(desired_top);
                if node.top != desired_top {
                    node.top = desired_top;
                }
                if node.padding != data.padding {
                    node.padding = data.padding;
                }
                if transform.scale != desired_scale || transform.translation != desired_translation
                {
                    transform.scale = desired_scale;
                    transform.translation = desired_translation;
                }
                if *visibility != bevy::prelude::Visibility::Visible {
                    *visibility = bevy::prelude::Visibility::Visible;
                }
            }
        }

        let desired_unit_left =
            Val::Percent(timer_layout.map_or(0.0, |layout| layout.label_left_percent));
        // Timer unit overlay: repaint the word for the centred row's
        // value (localized through the effective localizations) and
        // keep its content-space top centred like the rows; its
        // `left` comes from the group layout computed above.
        for (unit, mut text, unit_info, unit_computed, mut node) in &mut node_access.p2() {
            if unit.wheel != wheel_entity {
                continue;
            }
            // Widest laid-out unit word feeds the timer label width
            // cache (per unit of the 17 pt paint size).
            if let (Some(info), Some(computed)) = (&unit_info, &unit_computed)
                && info.size.x > 0.0
            {
                let width = info.size.x * computed.inverse_scale_factor;
                if width > 0.0 && width.is_finite() {
                    let ratio = width / super::TIMER_PICKER_LABEL_FONT_SIZE_DP;
                    if ratio > layout.measured_unit_width_ratio {
                        layout.measured_unit_width_ratio = ratio;
                    }
                }
            }
            let desired = localized_timer_unit_word(
                effective_loc.as_ref(),
                unit.column,
                state.selected_index(),
            );
            if text.0 != desired {
                text.0 = desired;
            }
            let desired_top = Val::Px(legal_px + (height / 2.0 - 8.5).max(0.0));
            if node.top != desired_top {
                node.top = desired_top;
            }
            if node.left != desired_unit_left {
                node.left = desired_unit_left;
            }
        }

        // Default overlay follows the legal offset + measured drum.
        if let Some(overlay) = layout.overlay
            && let Ok(mut node) = node_access.p0().get_mut(overlay)
            && let Val::Px(overlay_height) = node.height
        {
            let desired_top = Val::Px(legal_px + ((height - overlay_height) / 2.0).max(0.0));
            if node.top != desired_top {
                node.top = desired_top;
            }
        }
        // Overlay fill re-solves against the scaffold backdrop
        // whenever it (or the theme) changed: written only on
        // divergence, so a parked wheel stays quiet.
        if let Some(overlay) = layout.overlay
            && let Some(binding) = layout.overlay_color
        {
            let desired = super::wheel_paint::overlay_fill_color(
                theme.resolved_color(&binding),
                backdrop,
                theme.resolved_color(&CupertinoColors::LABEL),
            );
            if let Ok(mut background) = node_access.p4().get_mut(overlay)
                && background.0 != desired
            {
                background.0 = desired;
            }
        }

        // Timer semantics value follows the effective
        // localizations live (WP-28-1/CUP-F09): the spawn snapshot
        // in the wheel adapter is overridden with the owner's
        // localized row label, so resource/scope edits announce
        // without re-spawning.
        let timer_semantics: Option<String> = match target.kind {
            CupertinoWheelKind::TimerColumn(column) => {
                timers.get(target.owner).ok().and_then(|timer| {
                    let labels = effective_loc.as_ref().map_or_else(
                        || timer.column_semantics_labels(column),
                        |loc| timer.column_semantics_labels_with_localizations(column, loc),
                    );
                    labels.get(state.selected_index()).cloned()
                })
            }
            _ => None,
        };
        if let Some(properties) = &mut wheel_a11y {
            sync_wheel_accessibility(
                state,
                selected_label.as_deref(),
                timer_semantics.as_deref(),
                properties,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::app::{App, Update};
    use bevy::ecs::hierarchy::ChildOf;
    use bevy_ui_foundation::date::Locale;

    use super::super::wheel::WheelLabelProvider;
    use super::{
        CupertinoDatePickerState, CupertinoThemeData, CupertinoWheelKind, CupertinoWheelState,
        CupertinoWheelTarget, sync_date_picker_scope_locale_system,
    };
    use crate::components::pickers::{
        CupertinoDateColumn, CupertinoDatePickerMode, CupertinoDateTime,
    };
    use crate::foundations::colors::CupertinoThemeScope;

    #[test]
    fn scope_locale_relocalizes_date_owner_and_column_wheels() {
        // WP-24-7/CUP-F02: a `CupertinoThemeScope` governing a date
        // picker supplies its locale — the owner state's locale
        // follows the snapshot and its wheels regenerate (materialized
        // month column: "January" -> "Januar", the de-DE wide month
        // name; lazy medium-date column: provider swapped). Removing
        // the scope falls back to the global theme's locale.
        let de = Locale::parse("de-DE").unwrap_or_default();
        let initial = CupertinoDateTime::new(2024, 6, 15, 0, 0, 0);
        let en_state = CupertinoDatePickerState::new(CupertinoDatePickerMode::Date, initial);

        let mut app = App::new();
        app.insert_resource(CupertinoThemeData::default())
            .add_systems(Update, sync_date_picker_scope_locale_system);

        let mut month_wheel = CupertinoWheelState::new(12, 32.0);
        month_wheel.labels = en_state.column_labels(CupertinoDateColumn::Month);
        let mut lazy_wheel = CupertinoWheelState::new(0, 32.0);
        let snapshot = en_state;
        lazy_wheel.label_provider = Some(WheelLabelProvider::new(move |index| {
            snapshot.column_label_at(CupertinoDateColumn::Date, index)
        }));
        let old_provider = lazy_wheel.label_provider.clone();

        let world = app.world_mut();
        let scope_parent = world
            .spawn(CupertinoThemeScope::new(
                CupertinoThemeData::default().with_locale(de),
            ))
            .id();
        let owner = world
            .spawn((
                CupertinoDatePickerState::new(CupertinoDatePickerMode::Date, initial),
                ChildOf(scope_parent),
            ))
            .id();
        let month_wheel_entity = world
            .spawn((
                CupertinoWheelTarget {
                    owner,
                    kind: CupertinoWheelKind::DateColumn(CupertinoDateColumn::Month),
                },
                month_wheel,
                ChildOf(owner),
            ))
            .id();
        let lazy_wheel_entity = world
            .spawn((
                CupertinoWheelTarget {
                    owner,
                    kind: CupertinoWheelKind::DateColumn(CupertinoDateColumn::Date),
                },
                lazy_wheel,
                ChildOf(owner),
            ))
            .id();

        app.update();

        let state = app.world().get::<CupertinoDatePickerState>(owner);
        assert_eq!(
            state.map(|state| state.locale().as_str()),
            Some("de-DE"),
            "owner locale follows the scope snapshot"
        );
        let wheel = app.world().get::<CupertinoWheelState>(month_wheel_entity);
        assert_eq!(
            wheel.and_then(|wheel| wheel.labels.first().map(String::as_str)),
            Some("Januar"),
            "materialized month labels regenerate in the scoped locale"
        );
        let lazy = app.world().get::<CupertinoWheelState>(lazy_wheel_entity);
        let provider_swapped = lazy.is_some_and(|wheel| {
            wheel.label_provider.is_some() && wheel.label_provider != old_provider
        });
        assert!(provider_swapped, "lazy provider swaps to the new snapshot");

        app.world_mut()
            .entity_mut(scope_parent)
            .remove::<CupertinoThemeScope>();
        app.update();

        let state = app.world().get::<CupertinoDatePickerState>(owner);
        assert_eq!(
            state.map(|state| state.locale().as_str()),
            Some("en"),
            "scope removal falls back to the global theme locale"
        );
        let wheel = app.world().get::<CupertinoWheelState>(month_wheel_entity);
        assert_eq!(
            wheel.and_then(|wheel| wheel.labels.first().map(String::as_str)),
            Some("January")
        );
    }
}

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
    Changed, Commands, CupertinoColors, CupertinoDateColumn, CupertinoDatePickerState,
    CupertinoPickerSelectedIndex, CupertinoTextColor, CupertinoThemeData, CupertinoTimerColumn,
    CupertinoTimerPickerState, CupertinoWheelFontStyle, CupertinoWheelItemText, CupertinoWheelKind,
    CupertinoWheelLayout, CupertinoWheelState, CupertinoWheelTarget, CupertinoWheelUnitLabel,
    DATE_COLUMN_SCROLL_DURATION_SECS, EasingCurve, Entity, Node, Query, Res,
    TIMER_PICKER_FONT_MAGNIFICATION, Text, TextColor, Val, animate_picker_to_item,
    normalize_date_settle, report_wheel_change, timer_unit_word, usize_to_f32,
};
use crate::components::shared::{
    TextScaleInputs, effective_letter_spacing, effective_text_style, project_text_font,
    scaled_size_for_factor, style_binding_color,
};
use crate::foundations::colors::CupertinoThemeScope;
use crate::foundations::font_registry::CupertinoFontRegistry;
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
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::text::{FontSize, FontWeight, LetterSpacing, TextFont};
use bevy::ui::{ComputedNode, ScrollPosition, UiTransform, Val2};
use bevy_ui_foundation::SemanticsProperties;
use bevy_ui_foundation::numeric::i32_to_f32;
use bevy_ui_foundation::scroll::{FixedExtentSnap, ScrollAxis, ScrollPhysics, ScrollViewState};
use bevy_ui_foundation::{UiOpacity, VirtualListBuilder};

use super::wheel_paint::{
    TimerColumnLayout, cylindrical_center_offset_px, drum_edge_opacity, row_scales,
    row_translation_x, timer_label_width_px, timer_number_width_px,
};

// ── Selection sync ────────────────────────────────────────────────────────

/// Mirrors foundation scroll state into each wheel adapter and
/// reports selection changes.
///
/// Per wheel: the drum height is re-measured from `ComputedNode`
/// (C25 — a 150 dp parent re-centres the drum at 75 dp and re-pins
/// the scroll extents so the snap range follows), physics/enabled
/// are kept in step with the adapter, the adapter caches are
/// refreshed from `ScrollViewState`/`FixedExtentSnap`, index
/// crossings report per `changeReportingBehavior` (haptics unless
/// tap-suppressed), settle edges normalize date columns, and
/// [`CupertinoPickerSelectedIndex`] follows the representative
/// index. Runs after the foundation sync pass in the plugin chain,
/// so same-frame settlements report in the same frame.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive per-wheel sync: measure, mirror, report, settle"
)]
pub(super) fn sync_wheel_selection_system(
    mut wheels: Query<(
        Entity,
        &mut CupertinoWheelState,
        &CupertinoWheelTarget,
        &mut ScrollViewState,
        Option<&mut FixedExtentSnap>,
        Option<&bevy_ui_foundation::ScrollDragTracker>,
        Option<&ComputedNode>,
        Option<&mut CupertinoPickerSelectedIndex>,
    )>,
    mut dates: Query<&mut CupertinoDatePickerState>,
    mut timers: Query<&mut CupertinoTimerPickerState>,
    mut commands: Commands,
) {
    for (
        _entity,
        mut wheel,
        target,
        mut state,
        mut snap_opt,
        tracker,
        computed,
        selected_component,
    ) in &mut wheels
    {
        let count = wheel.item_count();

        // C25: drum height from the laid-out parent extent. Re-pin
        // the scroll extents when it moves so max_offset stays
        // `(count - 1) * extent` under the new viewport. CUP-04:
        // the range is pivot-relative — `min_extent` carries the
        // first row's (negative) pixel offset and the content
        // extent ends at the last row's pixel offset + viewport
        // (identical to the historical values at pivot `0`).
        if let Some(computed) = computed {
            let measured =
                FixedExtentSnap::viewport_extent_from_computed(computed, ScrollAxis::Vertical);
            if measured > 0.0
                && wheel
                    .measured_height_px()
                    .is_none_or(|height| (height - measured).abs() > 0.5)
            {
                wheel.set_measured_height_px(Some(measured));
                state.min_extent.y = wheel.pixel_min_offset();
                let content = if count > 0 {
                    wheel.pixel_max_offset() + measured
                } else {
                    measured
                };
                state.set_extents(
                    Vec2::ZERO.with_y(measured),
                    Vec2::ZERO.with_y(content.max(measured)),
                );
            }
        }

        // Enabled flips keep physics + snap policy in step.
        let expected_physics = if wheel.is_enabled() {
            ScrollPhysics::Bouncing
        } else {
            ScrollPhysics::NeverScrollable
        };
        if state.physics != expected_physics {
            state.physics = expected_physics;
        }
        if let Some(snap) = snap_opt.as_deref_mut()
            && snap.enabled != wheel.is_enabled()
        {
            snap.enabled = wheel.is_enabled();
        }
        let snap = snap_opt
            .as_deref()
            .copied()
            .unwrap_or_else(|| wheel.snap_mirror());

        let dragging = tracker.is_some_and(bevy_ui_foundation::ScrollDragTracker::is_active);
        let moving = state.is_animating()
            || snap.snapping_target().is_some()
            || state.scroll_velocity != Vec2::ZERO
            || dragging;
        let was_moving = wheel.was_moving;
        let previous_selected = wheel.selected_index();

        wheel.apply_scroll_snapshot(&state, &snap, dragging);
        let selected = wheel.selected_index();
        let selected_changed = count > 0 && selected != previous_selected;

        if selected_changed
            && wheel.change_reporting_behavior()
                == super::CupertinoChangeReportingBehavior::OnScrollUpdate
        {
            wheel.mark_reported(selected);
            report_wheel_change(
                *target,
                selected,
                wheel.suppresses_haptics(),
                &mut dates,
                &mut timers,
                &mut commands,
            );
        }
        if !moving
            && wheel.change_reporting_behavior()
                == super::CupertinoChangeReportingBehavior::OnScrollEnd
            && selected != wheel.reported_index()
            && count > 0
        {
            wheel.mark_reported(selected);
            report_wheel_change(
                *target,
                selected,
                wheel.suppresses_haptics(),
                &mut dates,
                &mut timers,
                &mut commands,
            );
        }

        // Settle edge (motion -> idle, or an instant jump): date
        // columns normalize + report once; tap suppression lifts
        // only after this frame's crossings had their chance to
        // report through the suppressed path.
        let settle_edge = (selected_changed || was_moving) && !moving;
        if settle_edge {
            normalize_date_settle(*target, &mut dates, &mut commands);
        }
        if !moving {
            wheel.set_suppress_haptics(false);
        }
        wheel.was_moving = moving;

        if let Some(mut component) = selected_component
            && component.index != selected
        {
            component.index = selected;
        }
    }
}

// ── Programmatic column syncs ─────────────────────────────────────────────

/// Animates one column wheel toward `desired` when it is not already
/// there or heading there (shared by the date/timer syncs).
fn animate_column_toward(
    wheel: &CupertinoWheelState,
    state: &mut ScrollViewState,
    snap: &FixedExtentSnap,
    dragging: bool,
    desired: usize,
    duration_secs: f32,
    curve: EasingCurve,
) {
    if dragging || wheel.item_count() == 0 {
        return;
    }
    let Ok(desired_i) = i64::try_from(desired) else {
        return;
    };
    // A wheel already flying programmatically must not be retargeted
    // by the crossings of its own flight: each crossing reports into
    // the owner state, making the *intermediate* index the desired
    // one for a frame. When the wheel's current selection already
    // equals that intermediate desire, the running flight (started
    // for the final target) owns the wheel — the pre-WP-3 guard.
    if state.is_animating() && wheel.selected_index() == desired {
        return;
    }
    let current_logical = snap.logical_index_for_offset(state.offset.y);
    let desired_logical = snap.nearest_representative_index(desired_i, current_logical);
    let desired_px = snap.offset_for_index(desired_logical);
    if state.is_animating()
        && let Some(target) = state.animation_target()
        && (target.y - desired_px).abs() <= wheel.item_extent() / 2.0
    {
        return;
    }
    if !state.is_animating()
        && snap.snapping_target().is_none()
        && (state.offset.y - desired_px).abs() <= wheel.item_extent() / 2.0
    {
        return;
    }
    let _ = animate_picker_to_item(state, snap, desired_i, duration_secs, curve);
}

/// WP-24-7/CUP-F02: a [`CupertinoThemeScope`] governing a date picker
/// supplies its locale (Flutter's nearest `CupertinoTheme` governing
/// descendants, `cupertino/theme.dart:69-73`): the owner state's locale
/// follows the scope snapshot, and every date-column wheel regenerates
/// its labels/semantics (materialized columns) or swaps its lazy label
/// provider (medium/year columns) from the updated state, so month
/// names, weekday prefixes, and medium-date rows repaint in the scoped
/// locale on the next visuals pass. Removing the scope falls back to
/// the global theme's current locale. Without a scope edit the
/// spawn-time snapshot (`date_spawn`) stands untouched — a global
/// locale edit alone never rewrites a live picker (the documented
/// snapshot policy), and idle frames return after draining the
/// removal store.
#[allow(
    clippy::too_many_arguments,
    reason = "the locale sync shares one gated pass over the scope dirty signals, owner states, and column wheels"
)]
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

/// Animates date-picker column wheels toward a programmatically changed
/// [`CupertinoDatePickerState`] (200 ms `easeInOut`; meridiem 300 ms
/// `easeOut`). Wheels that caused the change already sit on the new index
/// and are left alone, as are wheels mid-drag.
///
/// The day column's weekday prefixes (`show_day_of_week`) are computed
/// from the selected year/month at spawn, so a month/year edit also
/// regenerates the day wheel's materialized labels and semantics
/// labels (Flutter rebuilds the day column for the new month);
/// without the weekday the plain day numbers compare equal and no
/// write lands.
pub(super) fn sync_date_column_programmatic_system(
    owners: Query<(Entity, &CupertinoDatePickerState), Changed<CupertinoDatePickerState>>,
    mut wheels: Query<(
        &mut CupertinoWheelState,
        &CupertinoWheelTarget,
        &mut ScrollViewState,
        &FixedExtentSnap,
        Option<&bevy_ui_foundation::ScrollDragTracker>,
    )>,
) {
    for (owner, state) in &owners {
        for (mut wheel, target, mut scroll, snap, tracker) in &mut wheels {
            if target.owner != owner {
                continue;
            }
            let CupertinoWheelKind::DateColumn(column) = target.kind else {
                continue;
            };
            if column == CupertinoDateColumn::Day && wheel.label_provider.is_none() {
                let labels = state.column_labels(column);
                if wheel.labels != labels {
                    wheel.labels.clone_from(&labels);
                    wheel
                        .semantics_labels
                        .clone_from(&state.column_semantics_labels(column));
                }
            }
            let Some(desired) = state.selected_index(column) else {
                continue;
            };
            let (duration, curve) = state.column_scroll_animation(column);
            animate_column_toward(
                &wheel,
                &mut scroll,
                snap,
                tracker.is_some_and(bevy_ui_foundation::ScrollDragTracker::is_active),
                desired,
                duration,
                curve,
            );
        }
    }
}

/// Animates timer-picker column wheels toward a programmatically changed
/// [`CupertinoTimerPickerState`] (200 ms `easeInOut`, like the date
/// columns). This is the mirror of
/// [`sync_date_column_programmatic_system`]: without it,
/// `set_duration_secs` would update the state while the wheels stayed
/// parked on the old duration. Wheels that caused the change already sit
/// on the new index and are left alone, as are wheels mid-drag.
pub(super) fn sync_timer_column_programmatic_system(
    owners: Query<(Entity, &CupertinoTimerPickerState), Changed<CupertinoTimerPickerState>>,
    mut wheels: Query<(
        &CupertinoWheelState,
        &CupertinoWheelTarget,
        &mut ScrollViewState,
        &FixedExtentSnap,
        Option<&bevy_ui_foundation::ScrollDragTracker>,
    )>,
) {
    for (owner, state) in &owners {
        for (wheel, target, mut scroll, snap, tracker) in &mut wheels {
            if target.owner != owner {
                continue;
            }
            let CupertinoWheelKind::TimerColumn(column) = target.kind else {
                continue;
            };
            let Some(desired) = state.selected_index(column) else {
                continue;
            };
            animate_column_toward(
                wheel,
                &mut scroll,
                snap,
                tracker.is_some_and(bevy_ui_foundation::ScrollDragTracker::is_active),
                desired,
                DATE_COLUMN_SCROLL_DURATION_SECS,
                EasingCurve::EaseInOut,
            );
        }
    }
}

// ── Fonts & tab stops ─────────────────────────────────────────────────────

/// Re-derives wheel row font sizes/weights/tracking from the bound
/// theme styles when any text-scale input changes (WP-16 live text
/// scaling; WP-3 subtree gate). Idle frames return unless the
/// theme, media query, a subtree scaler, or a scope changed (or
/// was removed); writes land only on divergence, and the base size
/// always comes from the theme style, never back-computed from a
/// previously scaled size. Timer rows re-derive from
/// `pickerTextStyle` magnified by 34/32, date rows from
/// `dateTimePickerTextStyle` — but both stay at scale 1.0 under
/// Flutter's `withNoTextScaling` wrappers (re-audit C-05), while
/// plain-picker rows follow the resolved ambient scale. Timer
/// unit labels keep their fixed 17 pt/w600 base, with tracking
/// inherited from the picker style.
pub(super) fn sync_wheel_fonts_system(
    theme: Res<CupertinoThemeData>,
    registry: Option<Res<CupertinoFontRegistry>>,
    mut scale_inputs: TextScaleInputs<'_, '_>,
    mut items: Query<
        (
            Entity,
            &mut CupertinoWheelItemText,
            &mut TextFont,
            Option<&mut LetterSpacing>,
        ),
        Without<CupertinoWheelUnitLabel>,
    >,
    mut units: Query<
        (
            Entity,
            &CupertinoWheelUnitLabel,
            &mut TextFont,
            Option<&mut LetterSpacing>,
        ),
        Without<CupertinoWheelItemText>,
    >,
) {
    if !scale_inputs.dirty(theme.is_changed(), Some(theme.effective_text_scale())) {
        return;
    }
    // WP-26-5 (CUP-F01/F05): rows project the whole effective style
    // (slant/features/variations/font/weight) and the media-query
    // overrides (`boldText`, `letterSpacingOverride`); the marker's
    // base colour follows the scoped style colour so the paint
    // sync's opacity dimming re-derives from it.
    let registry = registry.as_deref();
    let bold_text = scale_inputs.bold_text();
    let letter_override = scale_inputs.letter_spacing_override();
    for (entity, mut item, mut font, spacing) in &mut items {
        // Flutter wraps every date/timer build in
        // `MediaQuery.withNoTextScaling` (`date_picker.dart:1318,
        // 1761,2104,2941`): date rows stay at their style size and
        // timer rows at style size × 34/32 regardless of the ambient
        // text scale (re-audit C-05). Only plain-picker rows follow
        // the live ambient scale, resolved per row through the
        // subtree scalers/scopes.
        // WP-24-7/CUP-F02: the bound styles resolve through the
        // nearest theme scope snapshot when one governs the row.
        let text_theme = scale_inputs.text_theme_for(entity, &theme);
        let (style, size) = match item.font_style {
            CupertinoWheelFontStyle::Picker => {
                let style = &text_theme.picker;
                (
                    style,
                    scaled_size_for_factor(style.font_size, scale_inputs.factor(entity, &theme)),
                )
            }
            CupertinoWheelFontStyle::DateTimePicker => {
                let style = &text_theme.date_time_picker;
                (style, unscaled_style_size(style.font_size))
            }
            CupertinoWheelFontStyle::TimerPicker => {
                let style = &text_theme.picker;
                (
                    style,
                    unscaled_style_size(style.font_size) * TIMER_PICKER_FONT_MAGNIFICATION,
                )
            }
        };
        if font.font_size != FontSize::Px(size) {
            font.font_size = FontSize::Px(size);
        }
        let scoped_theme = scale_inputs.theme_for(entity, &theme);
        let effective = effective_text_style(style, &scoped_theme);
        project_text_font(&mut font, &effective, bold_text, registry, None);
        item.base = style_binding_color(&effective);
        if let Some(mut spacing) = spacing
            && *spacing != LetterSpacing::Px(effective_letter_spacing(&effective, letter_override))
        {
            *spacing = LetterSpacing::Px(effective_letter_spacing(&effective, letter_override));
        }
    }
    // Timer unit labels are explicitly styled at 17 pt
    // (`_kTimerPickerLabelFontSize`, `date_picker.dart:54,2483-2486`)
    // under the same no-text-scaling wrapper: fixed, never scaled.
    let unit_size = 17.0;
    for (unit_entity, _unit, mut font, spacing) in &mut units {
        // WP-24-7/CUP-F02 + WP-26-5 (CUP-F01/F05): the unit label's
        // slant/features/font/tracking inherit the picker style of
        // the nearest scope governing it (its 17 pt/w600 base stays
        // explicit), with the media overrides applied.
        let scoped_theme = scale_inputs.theme_for(unit_entity, &theme);
        let picker = effective_text_style(&scoped_theme.text_theme.picker, &scoped_theme);
        let unit_spacing = LetterSpacing::Px(effective_letter_spacing(&picker, letter_override));
        if font.font_size != FontSize::Px(unit_size) {
            font.font_size = FontSize::Px(unit_size);
        }
        project_text_font(
            &mut font,
            &picker,
            bold_text,
            registry,
            Some(FontWeight(600)),
        );
        if let Some(mut spacing) = spacing
            && *spacing != unit_spacing
        {
            *spacing = unit_spacing;
        }
    }
}

/// Unscaled style size for no-text-scaling rows: finite sizes pass
/// through (floored at 0), non-finite collapse to 0 — the
/// factor-1.0 case of `CupertinoThemeData::scaled_font_size`.
const fn unscaled_style_size(font_size: f32) -> f32 {
    if font_size.is_finite() {
        font_size.max(0.0)
    } else {
        0.0
    }
}

/// Keeps every wheel's tab stop in sync with its enabled flag: enabled
/// wheels are `TabIndex(0)` keyboard stops, disabled wheels have none
/// (spawn inserts the initial stop; runtime `set_enabled` flips land here).
pub(super) fn sync_wheel_tab_index_system(
    mut wheels: Query<(Entity, &CupertinoWheelState, Option<&TabIndex>)>,
    mut commands: Commands,
) {
    for (entity, wheel, tab_index) in &mut wheels {
        if wheel.is_enabled() {
            if tab_index != Some(&TabIndex(0)) {
                commands.entity(entity).insert(TabIndex(0));
            }
        } else if tab_index.is_some() {
            commands.entity(entity).remove::<TabIndex>();
        }
    }
}

// ── Paint sync ────────────────────────────────────────────────────────────

/// Unit word painted beside the centred row of a timer wheel,
/// localized through the effective localizations when present
/// (WP-12/13 + WP-28-1/CUP-F09; Flutter's `timerPickerHourLabel` /
/// `MinuteLabel` / `SecondLabel` methods).
fn localized_timer_unit_word(
    localizations: Option<&CupertinoLocalizations>,
    column: CupertinoTimerColumn,
    value: usize,
) -> String {
    let Some(loc) = localizations else {
        return timer_unit_word(column, value).to_owned();
    };
    let hour = u32::try_from(value).unwrap_or_default();
    let label = match column {
        CupertinoTimerColumn::Hour => loc.timer_picker_hour_label(hour),
        CupertinoTimerColumn::Minute => loc.timer_picker_minute_label(hour),
        CupertinoTimerColumn::Second => loc.timer_picker_second_label(hour),
    };
    label.unwrap_or_else(|| timer_unit_word(column, value).to_owned())
}

/// Cylindrical paint sync (WP-3/C26/C27): positions pool rows from
/// the foundation scroll offset.
///
/// For each pool slot: the representative index recycles in place
/// (labels compared as `&str` before any clone; builder rows are
/// despawned/rebuilt through the `VirtualItemBuildFn` delegate),
/// the row's content-space `top` is
/// `legal_offset + centre + sin(angle) * radius - extent / 2` (the
/// root's `ScrollPosition` shifts content back to screen space),
/// and its `UiTransform` carries the non-uniform cylindrical scale
/// plus the off-axis origin translation from the measured column
/// width. Rows crossing the drum edge cull to opacity 0 (audit
/// P01-1/P02-1/P03-1). The spacer height, timer-unit top/left, and
/// default overlay top follow the same legal-offset arithmetic.
/// Writes land only on divergence, so a parked wheel stays quiet.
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
    dates: Query<&CupertinoDatePickerState>,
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
            &mut Node,
            &mut UiTransform,
        )>,
        Query<(&CupertinoWheelUnitLabel, &mut Text, &mut Node), Without<CupertinoWheelItemText>>,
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
        // A text-theme colour edit updates each row's `base`
        // through the font sync, but a parked wheel would fail
        // every cache key above and stay on the old colour: bust
        // the cache while any row's effective base diverges from
        // its last painted base (a plain colour compare per row,
        // still skipping the cylindrical projection).
        let base_stale = node_access.p1().iter().any(|(_, item, ..)| {
            item.wheel == wheel_entity
                && item.painted_base
                    != if item.valid {
                        item.base
                    } else {
                        CupertinoColors::INACTIVE_GRAY
                    }
        });
        let cacheable = !matches!(target.kind, CupertinoWheelKind::DateColumn(_));
        if cacheable
            && !base_stale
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
                    timer_number_width_px(state, picker_font_size),
                    timer_label_width_px(loc, column, picker_font_size),
                    position.unwrap_or(0),
                    columns.len(),
                ))
            }
            _ => None,
        };
        let content_shift = timer_layout.map_or(0.0, |layout| layout.number_shift_px);
        let off_axis_factor =
            timer_layout.map_or_else(|| state.off_axis_factor(), |layout| layout.off_axis_factor);

        let mut selected_label: Option<String> = None;
        for (item_entity, mut item, mut text, mut text_color, mut node, mut transform) in
            &mut node_access.p1()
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
            // Audit P01-1/P02-1/P03-1: rows whose cylindrical span
            // crosses or leaves the drum cull to opacity 0 (never
            // sliced at the edge); inside rows keep the centre/
            // neighbour split verbatim.
            let opacity = logical.map_or(0.0, |index| {
                drum_edge_opacity(
                    state.item_opacity(index),
                    distance,
                    height,
                    extent,
                    state.diameter_ratio(),
                    state.squeeze(),
                )
            });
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
            // last painted one, not only on opacity/validity.
            if (item.opacity - opacity).abs() > f32::EPSILON
                || item.valid != valid
                || item.painted_base != base
            {
                item.opacity = opacity;
                item.valid = valid;
                item.painted_base = base;
                if let Some(text_color) = text_color.as_deref_mut() {
                    let dimmed = base.scaled_alpha(opacity);
                    text_color.0 = theme.resolved_color(&dimmed);
                    commands
                        .entity(item_entity)
                        .insert(CupertinoTextColor(dimmed));
                } else {
                    commands.entity(item_entity).insert(UiOpacity(opacity));
                }
                if !valid {
                    commands.entity(item_entity).remove::<AccessibilityNode>();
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
                    state.use_magnifier(),
                    state.magnification(),
                )
            } else {
                Vec2::ONE
            };
            if (item.scale - scale_xy.y).abs() > f32::EPSILON {
                item.scale = scale_xy.y;
            }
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
            if let Some(text) = text.as_deref_mut()
                && text.0 != desired_label
            {
                desired_label.clone_into(&mut text.0);
            }
        }

        let desired_unit_left =
            Val::Percent(timer_layout.map_or(0.0, |layout| layout.label_left_percent));
        // Timer unit overlay: repaint the word for the centred row's
        // value (localized through the effective localizations) and
        // keep its content-space top centred like the rows; its
        // `left` comes from the group layout computed above.
        for (unit, mut text, mut node) in &mut node_access.p2() {
            if unit.wheel != wheel_entity {
                continue;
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

        sync_wheel_accessibility(state, selected_label.as_deref(), wheel_a11y.as_deref_mut());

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
        if let (Some(semantics), Some(properties)) = (&timer_semantics, wheel_a11y.as_deref_mut())
            && properties.value.as_deref() != Some(semantics.as_str())
        {
            properties.value = Some(semantics.clone());
        }
    }
}

/// Mirrors the selection into a wheel's accessibility node (adjustable
/// spin-button): numeric index within range + selected label.
///
/// The label is borrowed straight from the central label list; the
/// owned fallback only fires for label-less hand-built wheels.
fn sync_wheel_accessibility(
    state: &CupertinoWheelState,
    fallback_label: Option<&str>,
    wheel_a11y: Option<&mut SemanticsProperties>,
) {
    let Some(properties) = wheel_a11y else {
        return;
    };
    let count = state.item_count();
    let selected = u32::try_from(state.selected_index()).unwrap_or(u32::MAX);
    let expected = f64::from(selected);
    if properties
        .numeric_value
        .is_none_or(|value| value.total_cmp(&expected) != std::cmp::Ordering::Equal)
    {
        properties.numeric_value = Some(expected);
    }
    // Looping wheels have no maximum (Flutter: the loop does not
    // count as max, C33); bounded wheels clamp to the last index.
    if state.looping() {
        if properties.numeric_max.is_some() {
            properties.numeric_max = None;
        }
    } else {
        let max = u32::try_from(count.saturating_sub(1)).unwrap_or(u32::MAX);
        let expected_max = f64::from(max);
        if properties
            .numeric_max
            .is_none_or(|value| value.total_cmp(&expected_max) != std::cmp::Ordering::Equal)
        {
            properties.numeric_max = Some(expected_max);
        }
    }
    let announced = state.selected_label().or(fallback_label);
    if let Some(label) = announced
        && properties.label.as_deref() != Some(label)
    {
        properties.label = Some(label.to_owned());
    }
    // WP-12 C33: textual value = the selected row's screen-reader
    // label; Increment/Decrement track neighbour existence (always
    // on looping wheels) via the properties' `can_increment` /
    // `can_decrement` (WP-5/A-07).
    let semantics_value = state.selected_semantics_label().or(fallback_label);
    if properties.value.as_deref() != semantics_value {
        properties.value = semantics_value.map(str::to_owned);
    }
    // Flutter `_RenderCupertinoPickerSemantics` carries the adjacent
    // rows' labels as increased/decreased value; AccessKit has no
    // node carrier, so the data-only SemanticsProperties fields track
    // them live from the wheel's central/lazy labels.
    let (decreased, increased) = state.neighbor_semantics_labels();
    if properties.decreased_value != decreased {
        properties.decreased_value = decreased;
    }
    if properties.increased_value != increased {
        properties.increased_value = increased;
    }
    if properties
        .numeric_min
        .is_none_or(|value| value.total_cmp(&0.0) != std::cmp::Ordering::Equal)
    {
        properties.numeric_min = Some(0.0);
    }
    let can_increment = state.looping() || state.selected_index() + 1 < count;
    let can_decrement = state.looping() || state.selected_index() > 0;
    if properties.can_increment != Some(can_increment) {
        properties.can_increment = Some(can_increment);
    }
    if properties.can_decrement != Some(can_decrement) {
        properties.can_decrement = Some(can_decrement);
    }
    let disabled = !state.is_enabled();
    if properties.is_disabled() != disabled {
        properties.disabled = Some(disabled);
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

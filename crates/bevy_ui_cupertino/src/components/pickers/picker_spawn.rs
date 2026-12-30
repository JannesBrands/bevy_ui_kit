//! Multi-column wheel spawning (date/timer columns, WP-3 split of
//! `picker.rs`): one foundation `ScrollView` wheel per column, plus
//! the plain `:` separator node.

use super::{
    BackgroundColor, Color, Commands, CupertinoThemeData, CupertinoTimerColumn,
    CupertinoWheelFontStyle, CupertinoWheelKind, CupertinoWheelState, DATE_TIME_PICKER_SQUEEZE,
    Entity, Node, Pickable, PickerColumnParams, Text, TextColor, TextFont, Val, WheelOverlayParams,
    WheelSpawnParams, spawn_wheel_column, usize_to_f32, wheel_pickable, wheel_semantics_properties,
};
use crate::components::pickers::{
    CupertinoPickerSelectedIndex, CupertinoWheelDrag, CupertinoWheelTarget,
};
use bevy::ecs::hierarchy::ChildOf;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::text::{FontSize, FontWeight, Justify, LetterSpacing, TextLayout};
use bevy::ui::PositionType;
use bevy_ui_foundation::scroll::{FixedExtentSnap, ScrollConfig, ScrollPhysics};
use bevy_ui_foundation::{IntoUiElement, ScrollView, Styled};

/// Scroll config of one wheel drum: zero hit slop on every device
/// kind, mirroring `DragStartBehavior.down`
/// (`cupertino/picker.dart:379`, also used by every date/timer
/// column through `CupertinoPicker.builder`): the first drag update
/// carries the pointer's full displacement since the press, with no
/// slop deducted and no arena delay.
#[must_use]
pub(super) fn wheel_scroll_config() -> ScrollConfig {
    ScrollConfig {
        mouse_hit_slop_px: Some(0.0),
        touch_hit_slop_px: Some(0.0),
        pen_hit_slop_px: Some(0.0),
        ..ScrollConfig::default()
    }
}

/// Spawns one wheel column of a multi-column picker (date or timer).
///
/// Shared by the date and timer pickers: both build the same
/// foundation-`ScrollView` wheel (clipped, `FixedExtentSnap`, slot pool,
/// selection overlay), differing only in the target kind and the timer unit
/// column.
///
/// The bound text style follows the family: date columns use
/// `date_time_picker`, timer columns use `picker` (Flutter `_textStyleFrom`,
/// `cupertino/date_picker.dart:2722-2727`).
#[allow(
    clippy::too_many_arguments,
    reason = "column spawn mirrors the date/timer spawn fields one for one"
)]
pub(super) fn spawn_picker_column(
    commands: &mut Commands,
    root: Entity,
    theme: &CupertinoThemeData,
    labels: &[String],
    selected: usize,
    looping: bool,
    enabled: bool,
    height: f32,
    position: usize,
    column_count: usize,
    kind: CupertinoWheelKind,
    timer_column: Option<CupertinoTimerColumn>,
    params: PickerColumnParams,
) {
    // CUP-14: lazily labelled columns (medium/year date) pass an
    // empty slice plus an explicit count; their labels are
    // generated per pool slot from `params.label_provider`.
    let item_count = params.item_count_override.unwrap_or(labels.len());
    let selected = if item_count == 0 {
        0
    } else {
        selected.min(item_count - 1)
    };
    let mut wheel_state = CupertinoWheelState::new(item_count, params.item_extent)
        .with_index_offset(params.index_offset)
        .with_unbounded(params.unbounded)
        .with_semantics_labels(params.semantics_labels.clone())
        .with_squeeze(DATE_TIME_PICKER_SQUEEZE)
        .with_magnification(params.magnification)
        .with_use_magnifier(params.use_magnifier)
        .with_off_axis_factor(params.off_axis_factor)
        .with_perspective(params.perspective)
        .with_change_reporting_behavior(params.change_reporting_behavior)
        .with_height(height)
        .with_looping(looping)
        .with_initial_index(selected);
    wheel_state.set_label_source(labels, params.label_provider.clone());
    wheel_state.width_hint_px = params.width_hint_px;
    wheel_state.set_enabled(enabled);

    // Flutter binds the two column families to different text styles:
    // date columns pass explicit `dateTimePickerTextStyle` item styles
    // (`cupertino/date_picker.dart:56-61,907`), while timer columns are
    // plain `CupertinoPicker`s under a theme whose `pickerTextStyle` is
    // `_textStyleFrom` magnified by 34/32
    // (`cupertino/date_picker.dart:2722-2727,2944-2946`). Timer rows
    // carry their own `TimerPicker` font kind so the live font sync in
    // `systems.rs` re-derives size/weight/tracking from `picker`
    // without applying the ambient text scale (`withNoTextScaling`,
    // re-audit C-05).
    let (font_style, font_kind) = if timer_column.is_some() {
        (
            &theme.text_theme.picker,
            CupertinoWheelFontStyle::TimerPicker,
        )
    } else {
        (
            &theme.text_theme.date_time_picker,
            CupertinoWheelFontStyle::DateTimePicker,
        )
    };

    let (snap, content_extent, min_px, spawn_offset_px) =
        column_snap_extents(&params, item_count, selected, looping, enabled, height);
    // No `with_initial_item`: the spawn offset already sits on
    // `selected` (see the plain-picker spawn).
    let mut view = ScrollView::vertical()
        .scroll_config(wheel_scroll_config())
        .fixed_extent_snap(snap)
        .physics(if enabled {
            ScrollPhysics::Bouncing
        } else {
            ScrollPhysics::NeverScrollable
        })
        .extents(
            Vec2::ZERO.with_y(height),
            Vec2::ZERO.with_y(content_extent.max(height)),
        )
        .min_extent(Vec2::ZERO.with_y(min_px))
        .offset(Vec2::ZERO.with_y(spawn_offset_px));
    view.style_mut().width = Val::Percent(params.width_share_percent);
    view.style_mut().height = Val::Percent(100.0);
    let wheel = view.spawn_into(commands, Some(root));

    // Spawn the virtualized slot pool while `wheel_state` is borrowed.
    spawn_wheel_column(
        commands,
        wheel,
        theme,
        &wheel_state,
        WheelSpawnParams {
            show_overlay: true,
            cap_start: position == 0,
            cap_end: position + 1 == column_count,
            unit_column: timer_column,
            timer_unit_word: params.timer_unit_word.clone(),
            overlay: WheelOverlayParams::default(),
            item_builder: None,
            selection_overlay_builder: params.selection_overlay_builder.clone(),
            overlay_column_index: position,
            overlay_column_count: column_count,
        },
        font_style,
        font_kind,
    );

    let selected_label = wheel_state.label_string_at(selected);
    commands.entity(wheel).insert((
        BackgroundColor(Color::NONE),
        wheel_pickable(enabled),
        wheel_semantics_properties(
            selected,
            item_count,
            selected_label.as_deref(),
            params
                .semantics_labels
                .get(selected)
                .map(String::as_str)
                .or(selected_label.as_deref()),
            looping,
            enabled,
        ),
        wheel_state,
        CupertinoPickerSelectedIndex { index: selected },
        CupertinoWheelDrag::default(),
        CupertinoWheelTarget {
            owner: params.target_owner.unwrap_or(root),
            kind,
        },
    ));
    if enabled {
        commands.entity(wheel).insert(TabIndex(0));
    }
    super::attach_wheel_observers(commands, wheel);
}

/// Snap policy and pinned pixel extents of one picker column:
/// `(snap, content_extent, min_extent_y, spawn_offset_y)`.
///
/// CUP-04: an unbounded column (the medium date column) runs
/// `total_count: None` with the pixel origin pivoted onto the spawn
/// selection, so the spawn offset is `0` px instead of
/// `selected * extent` (≈140M px at `f32` half-item spacing).
///
/// The pinned state extents still carry the symbolic domain pixel range
/// (`min_extent` = first row's pivot-relative offset, content = last row's
/// offset + viewport) so drags, wheel input, and momentum clamp at the domain
/// ends; no node ever materializes that extent (the spacer is one drum tall,
/// see `wheel_spawn.rs`).
fn column_snap_extents(
    params: &PickerColumnParams,
    item_count: usize,
    selected: usize,
    looping: bool,
    enabled: bool,
    height: f32,
) -> (FixedExtentSnap, f32, f32, f32) {
    let snap_base = if params.unbounded {
        FixedExtentSnap::new(params.item_extent)
    } else {
        FixedExtentSnap::bounded(params.item_extent, item_count)
    };
    let snap = snap_base
        .with_index_offset(params.index_offset)
        .with_looping(looping)
        .with_enabled(enabled);
    let (content_extent, min_px) = if params.unbounded && item_count > 0 {
        let last = i64::try_from(item_count - 1).unwrap_or(i64::MAX);
        (
            snap.offset_for_index(last) + height,
            snap.offset_for_index(0),
        )
    } else {
        (
            usize_to_f32(item_count.saturating_sub(1)).mul_add(params.item_extent, height),
            0.0,
        )
    };
    let selected_i64 = i64::try_from(selected).unwrap_or(i64::MAX);
    (
        snap,
        content_extent,
        min_px,
        snap.offset_for_index(selected_i64),
    )
}

/// Spawns the plain `:` separator between hour and minute columns
/// (C33): a static centred text node — no wheel state, no
/// `TabIndex`, no spin-button accessibility node, never focusable.
pub(super) fn spawn_picker_separator(
    commands: &mut Commands,
    root: Entity,
    theme: &CupertinoThemeData,
    width_share_percent: f32,
) {
    let style = &theme.text_theme.date_time_picker;
    let base = style
        .color
        .unwrap_or(crate::foundations::colors::CupertinoColors::LABEL);
    commands.spawn((
        Text::new(":"),
        TextFont {
            font: style.font_source(),
            font_size: FontSize::Px(style.font_size),
            weight: FontWeight(style.font_weight),
            style: style.font_style.unwrap_or_default(),
            font_features: style.font_features.clone().unwrap_or_default(),
            font_variations: style.resolved_font_variations(),
            ..TextFont::default()
        },
        LetterSpacing::Px(style.letter_spacing),
        TextColor(theme.resolved_color(&base)),
        crate::foundations::theme::CupertinoTextColor(base),
        TextLayout::justify(Justify::Center),
        Node {
            width: Val::Percent(width_share_percent),
            // Auto height (audit P02-2): the glyph box hugs the `:`
            // and the picker row's `align_items: Center` centres it
            // vertically on the selection row. A full-height text
            // node with `justify_content: Center` on itself could
            // never centre its own glyphs (they paint at the top of
            // the box), pinning the separator to the drum's top edge.
            height: Val::Auto,
            position_type: PositionType::Relative,
            ..Node::default()
        },
        Pickable::IGNORE,
        ChildOf(root),
    ));
}

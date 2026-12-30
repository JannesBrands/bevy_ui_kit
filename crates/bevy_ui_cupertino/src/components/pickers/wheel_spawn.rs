//! Wheel column spawning: the virtualized slot pool, timer unit
//! label, and selection overlay of one wheel drum.
//!
//! Split out of `picker.rs` (WP-12) to keep that file under the
//! 1,000-line limit; the spawns read geometry/labels from
//! [`CupertinoWheelState`] and are driven by `picker.rs` (plain
//! picker) and `spawn_picker_column` (date/timer columns).
//!
//! Since WP-3 the pool rows are absolutely positioned paint slots
//! under the wheel root (a foundation `ScrollView`): the paint sync
//! writes each row's content-space `top` from the cylindrical
//! projection, and the root's `ScrollPosition` (clamped legal
//! offset) shifts them to screen space during layout. A flow spacer
//! inside the scroll root carries the pinned content extent so the
//! foundation scroll range and Bevy's measured range agree.

use super::wheel_paint::{
    TimerColumnLayout, cylindrical_center_offset_px, drum_edge_opacity, estimated_picker_width_px,
    row_scales, row_translation_x, timer_number_width_px,
};
use super::{
    AlignItems, BorderRadius, ChildOf, Commands, Component, CupertinoChangeReportingBehavior,
    CupertinoColors, CupertinoDynamicColor, CupertinoSelectionOverlayBuilder,
    CupertinoSelectionOverlayContext, CupertinoTimerColumn, CupertinoWheelState,
    DEFAULT_ITEM_EXTENT, Entity, FontSize, Justify, JustifyContent, Node, Pickable, PositionType,
    SELECTION_OVERLAY_HORIZONTAL_MARGIN, SELECTION_OVERLAY_RADIUS, TIMER_PICKER_FONT_MAGNIFICATION,
    Text, TextColor, TextFont, TextLayout, Val, WHEEL_PERSPECTIVE, usize_to_f32,
};
use crate::foundations::theme::{CupertinoTextColor, CupertinoThemeData};
use bevy::color::Color;
use bevy::math::Vec2;
use bevy::prelude::Visibility;
use bevy::text::LetterSpacing;
use bevy::ui::Val2;
use bevy::ui::{BackgroundColor, Overflow, UiTransform};
use bevy_ui_foundation::UiOpacity;
use bevy_ui_foundation::VirtualItemBuildFn;
use std::sync::Arc;

/// Which theme text style a wheel's rows were spawned from (WP-16
/// live scaling re-derives sizes from the matching style).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CupertinoWheelFontStyle {
    /// Plain picker rows (`text_theme.picker`, live-scaled by the
    /// ambient text scale).
    #[default]
    Picker,
    /// Date column rows (`text_theme.date_time_picker`, frozen at
    /// scale 1.0 under Flutter's `withNoTextScaling`).
    DateTimePicker,
    /// Timer column rows (`text_theme.picker` magnified by
    /// [`TIMER_PICKER_FONT_MAGNIFICATION`], likewise unscaled).
    TimerPicker,
}

/// One text row (pool slot) of a wheel drum.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct CupertinoWheelItemText {
    /// Wheel that owns the row.
    pub wheel: Entity,
    /// Stable pool-slot ordinal (`0..pool_size`, top to bottom inside
    /// the column). The slot entity itself never moves; the visual
    /// sync recycles its label as the wheel scrolls.
    pub index: usize,
    /// Logical row index this slot currently paints, or `None` for a
    /// slot outside the data range (bounded wheels whose clamped
    /// window still leaves a slot empty; painted invisible).
    pub logical_index: Option<usize>,
    /// Plain label currently painted, without any timer unit (empty
    /// for a hidden slot).
    pub label: String,
    /// Subtree root built by the `VirtualItemBuildFn` delegate for
    /// the current logical index (builder rows only; text rows
    /// paint themselves and keep this `None`).
    pub built: Option<Entity>,
    /// Timer column this row belongs to, if any; the centred row of a timer
    /// wheel additionally paints the column's unit (`hours`, `min.`, `sec.`).
    pub unit_column: Option<CupertinoTimerColumn>,
    /// Base dynamic colour before the wheel dims it.
    pub base: CupertinoDynamicColor,
    /// Effective base colour last painted (the valid/invalid base
    /// after the validity swap): a text-theme colour edit updates
    /// [`Self::base`] through the font sync, and this marker tells
    /// the paint sync the row still owes a repaint.
    pub painted_base: CupertinoDynamicColor,
    /// Opacity currently applied to [`Self::base`].
    pub opacity: f32,
    /// Whether the painted row is selectable (date columns only,
    /// WP-4/C32): invalid rows paint `inactiveGray` instead of
    /// [`Self::base`] and carry no accessibility node (Flutter
    /// `ExcludeSemantics`, `date_picker.dart:1491`). Plain/timer
    /// wheels always report `true`.
    pub valid: bool,
    /// Vertical cylindrical-projection scale currently applied to the row.
    pub scale: f32,
    /// Theme style the row font derives from (WP-16).
    pub font_style: CupertinoWheelFontStyle,
}

/// Column node and pool-window metadata of a wheel.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoWheelLayout {
    /// Entity of the absolutely positioned pool column (inset `0`
    /// under the wheel root; rows carry their own content-space tops).
    pub column: Entity,
    /// Flow spacer carrying the pinned scroll content extent under
    /// the wheel root (its height follows the measured drum height).
    pub spacer: Entity,
    /// Default selection overlay entity, when the default bar was
    /// spawned (custom `selectionOverlayBuilder` hooks own their
    /// node and report `None` here).
    pub overlay: Option<Entity>,
    /// Negated unwrapped index of pool slot 0 (`-anchor`): legacy
    /// layout metadata kept for existing readers; the paint sync
    /// rewrites it whenever the pool window recycles.
    pub item_offset: f32,
    /// Paint-cache key of the last full paint pass (fractional item
    /// offset): when offset/height/width/count/anchor all match, the
    /// paint sync skips the per-row cylindrical projection entirely
    /// (date columns exempt — their row validity also follows the
    /// owner date, not just the offset).
    pub paint_offset_items: f32,
    /// Paint-cache key: drum height at the last full paint.
    pub paint_height: f32,
    /// Paint-cache key: column width at the last full paint.
    pub paint_width: f32,
    /// Paint-cache key: item count at the last full paint.
    pub paint_count: usize,
    /// Paint-cache key: pool anchor at the last full paint.
    pub paint_anchor: i64,
    /// Paint-cache key: magnified picker font size at the last full
    /// paint (the timer unit label's `left` derives from it — audit
    /// P03-2 — so a font-size-only theme edit must bust the cache).
    pub paint_picker_font_size: f32,
    /// Laid-out row line height (logical px) measured by the last
    /// full paint, `0.0` until measured: centred (date/timer) rows
    /// derive their top pad from it, so a cacheable wheel must not
    /// park its paint pass before the first text layout reports.
    pub paint_line_height: f32,
    /// Colour binding of the default selection overlay bar, when
    /// the default bar was spawned (`None` for custom overlay
    /// builders, which own their subtree): the paint sync re-solves
    /// its translucent fill against the scaffold backdrop
    /// (`wheel_paint::overlay_fill_color`) whenever the backdrop
    /// (light/dark) changes.
    pub(super) overlay_color: Option<CupertinoDynamicColor>,
    /// Widest laid-out timer row width per unit font size (the
    /// monotonic measured cache behind the timer number width,
    /// `0.0` until a row was laid out).
    pub measured_row_width_ratio: f32,
    /// Widest laid-out timer unit-label width per unit font size
    /// (same cache discipline as [`Self::measured_row_width_ratio`]).
    pub measured_unit_width_ratio: f32,
    /// Whether any full paint pass ran for this layout yet.
    pub paint_primed: bool,
    /// Magnifier band clip containers `[top-outside, band,
    /// bottom-outside]` in drum order, when the wheel magnifies
    /// (`useMagnifier`): their copy slots paint the magnified band
    /// portion and the dimmed outside portions of straddling rows
    /// while the wheel is between items (see
    /// [`CupertinoWheelBandCopy`]); `None` otherwise.
    pub band_containers: Option<[Entity; 3]>,
}

/// Which magnifier-band clip region a container/copy belongs to
/// (top outside part, the band itself, bottom outside part).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandContainerKind {
    /// Drum region above the magnifier band.
    TopOutside,
    /// The magnifier band itself.
    Band,
    /// Drum region below the magnifier band.
    BottomOutside,
}

/// Marker on one pre-spawned magnifier copy slot (a text-only copy
/// of a pool row), painted only while its row straddles the band
/// edge or sits inside the band mid-scroll.
#[derive(Component, Debug, Clone, Copy)]
pub struct CupertinoWheelBandCopy {
    /// Wheel root the copy belongs to.
    pub wheel: Entity,
    /// Region the copy paints into.
    pub kind: BandContainerKind,
    /// Slot index within its region (band slots recycle over the
    /// rows intersecting the band; outside regions hold one copy).
    pub slot: usize,
}

/// Selection-overlay overrides for one wheel (Flutter's
/// `selectionOverlay` widget parameters, simplified to colour/height).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct WheelOverlayParams {
    /// Overlay fill override (`tertiarySystemFill` when unset).
    pub color: Option<CupertinoDynamicColor>,
    /// Overlay height override (magnified item extent when unset).
    pub height: Option<f32>,
}

/// Spawn-time parameters of one wheel column (pool rows + overlay).
#[allow(
    clippy::struct_excessive_bools,
    reason = "overlay and end caps are independent wheel-column options"
)]
pub(super) struct WheelSpawnParams {
    /// Whether to spawn the selection overlay at all.
    pub show_overlay: bool,
    /// Whether the overlay caps (insets/radius) its start edge.
    pub cap_start: bool,
    /// Whether the overlay caps (insets/radius) its end edge.
    pub cap_end: bool,
    /// Timer unit column painted beside the centred row, if any.
    pub unit_column: Option<CupertinoTimerColumn>,
    /// Spawn-frame unit word for timer columns (WP-28-1/CUP-F09:
    /// the localized snapshot word; `None` paints the English
    /// default and the paint sync localizes next frame).
    pub timer_unit_word: Option<String>,
    /// Default-overlay colour/height overrides.
    pub overlay: WheelOverlayParams,
    /// Custom row builder delegate (`VirtualListView`'s
    /// `VirtualItemBuildFn`): rows become containers whose subtree
    /// the delegate builds per representative index (C28).
    pub item_builder: Option<Arc<VirtualItemBuildFn>>,
    /// Custom selection overlay hook (F10); `None` spawns the
    /// default `tertiarySystemFill` bar.
    pub selection_overlay_builder: Option<Arc<CupertinoSelectionOverlayBuilder>>,
    /// Column position/count handed to the overlay hook (Flutter's
    /// `selectionOverlayBuilder(selectedIndex:, columnCount:)`,
    /// `date_picker.dart:1263-1268`).
    pub overlay_column_index: usize,
    /// Total column count handed to the overlay hook.
    pub overlay_column_count: usize,
}

/// Spawns the spacer, pool column, and selection overlay of one wheel.
///
/// Only the virtualized slot pool is materialized: `state` carries the
/// central labels and geometry, the pool size/window come from
/// [`CupertinoWheelState::slot_pool_size`] /
/// [`CupertinoWheelState::slot_pool_anchor`], and the paint sync
/// recycles each slot as the wheel scrolls (modulo the item count
/// when looping, so no tripled copies are spawned). Rows are either
/// plain text (labels convenience path) or containers filled by the
/// `VirtualItemBuildFn` delegate.
#[allow(
    clippy::too_many_arguments,
    reason = "column spawn mirrors the wheel spawn fields one for one"
)]
pub(super) fn spawn_wheel_column(
    commands: &mut Commands,
    wheel: Entity,
    theme: &CupertinoThemeData,
    state: &CupertinoWheelState,
    params: WheelSpawnParams,
    font_style: &crate::foundations::theme::CupertinoTextStyle,
    font_kind: CupertinoWheelFontStyle,
) {
    let item_extent = state.item_extent();
    let height = state.drum_height();
    let count = state.item_count();
    // CUP-04: an unbounded wheel materializes no giant extent —
    // its spacer is one drum tall and the pinned scroll extents
    // carry the (symbolic) domain pixel range instead. Bounded
    // wheels keep the full content spacer.
    let content_extent = if state.is_unbounded() {
        height
    } else {
        usize_to_f32(count.saturating_sub(1)).mul_add(item_extent, height)
    };
    // Legal scroll offset at spawn (the root's ScrollPosition):
    // content-space row/overlay tops are legal + screen-space tops.
    let legal_px = state.snap_mirror().normalized_offset(state.offset_px());
    let pool_size = state.slot_pool_size();
    let anchor = state.slot_pool_anchor(pool_size);
    let item_offset = -anchor_to_f32(anchor.saturating_sub(state.index_offset()));
    let base = font_style.color.unwrap_or(CupertinoColors::LABEL);

    let (spacer, column) = spawn_spacer_and_column(commands, wheel, content_extent);
    spawn_pool_rows(
        commands,
        PoolRowsSpawn {
            wheel,
            column,
            theme,
            state,
            params: &params,
            font_style,
            font_kind,
        },
    );

    // Magnifier band clip containers + copy slots (painted for
    // inCenter rows whenever the split path is active — magnifier
    // on or centre opacity < 1 — also at rest). Builder-built rows
    // keep the whole-row behaviour: their subtrees cannot be copied
    // into the band/outside clips.
    let band_containers = if state.splits_at_band() && params.item_builder.is_none() {
        Some(spawn_band_containers(
            commands, wheel, theme, state, font_style, font_kind, legal_px,
        ))
    } else {
        None
    };

    // Timer wheels paint their unit as a separate label node beside
    // the centred number (Flutter `_buildLabel`, 17 pt w600 — WP-12
    // C34), not appended to the row text.
    if let Some(column_kind) = params.unit_column {
        spawn_timer_unit_label(
            commands,
            wheel,
            theme,
            state,
            column_kind,
            params.timer_unit_word.as_deref(),
            base,
            height,
            legal_px,
            params.overlay_column_index,
            params.overlay_column_count,
        );
    }

    // Selection overlay: the builder hook spawns its own; otherwise
    // the default bar is spawned here and bound into the layout.
    let mut overlay_entity = None;
    let mut overlay_color = None;
    if params.show_overlay {
        if let Some(builder) = &params.selection_overlay_builder {
            let context = CupertinoSelectionOverlayContext {
                column_index: params.overlay_column_index,
                column_count: params.overlay_column_count,
                drum_height: height,
                item_extent,
            };
            let _ = builder(commands, wheel, context);
        } else {
            let (overlay, binding) = spawn_selection_overlay(
                commands,
                wheel,
                theme,
                height,
                legal_px,
                item_extent,
                params.cap_start,
                params.cap_end,
                params.overlay,
                state,
            );
            overlay_entity = Some(overlay);
            overlay_color = Some(binding);
        }
    }
    commands.entity(wheel).insert(CupertinoWheelLayout {
        column,
        spacer,
        overlay: overlay_entity,
        item_offset,
        paint_offset_items: f32::NAN,
        paint_height: 0.0,
        paint_width: 0.0,
        paint_count: 0,
        paint_anchor: 0,
        paint_picker_font_size: 0.0,
        paint_line_height: 0.0,
        overlay_color,
        measured_row_width_ratio: 0.0,
        measured_unit_width_ratio: 0.0,
        paint_primed: false,
        band_containers,
    });
}

/// Converts a pool anchor to `f32` layout units, clamped to the
/// `i32` range the paint sync conversions use.
fn anchor_to_f32(anchor: i64) -> f32 {
    bevy_ui_foundation::numeric::i32_to_f32(i32::try_from(anchor).unwrap_or(if anchor < 0 {
        i32::MIN
    } else {
        i32::MAX
    }))
}

/// Spawns the flow spacer carrying the pinned content extent and the
/// absolutely positioned pool column under `wheel`.
fn spawn_spacer_and_column(
    commands: &mut Commands,
    wheel: Entity,
    content_extent: f32,
) -> (Entity, Entity) {
    let spacer = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(content_extent),
                flex_shrink: 0.0,
                ..Node::default()
            },
            Pickable::IGNORE,
            ChildOf(wheel),
        ))
        .id();

    let column = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0),
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                bottom: Val::Px(0.0),
                ..Node::default()
            },
            Pickable::IGNORE,
            ChildOf(wheel),
        ))
        .id();
    (spacer, column)
}

/// Spawn-time inputs shared by every pool row of one wheel column.
struct PoolRowsSpawn<'a> {
    /// Wheel root the rows belong to.
    wheel: Entity,
    /// Pool column entity the rows are parented under.
    column: Entity,
    /// Theme resolving row colours.
    theme: &'a CupertinoThemeData,
    /// Wheel adapter carrying labels and geometry.
    state: &'a CupertinoWheelState,
    /// Column spawn parameters (unit column, row builder).
    params: &'a WheelSpawnParams,
    /// Bound theme text style the rows derive their font from.
    font_style: &'a crate::foundations::theme::CupertinoTextStyle,
    /// Theme style kind recorded on each row marker.
    font_kind: CupertinoWheelFontStyle,
}

/// Per-row spawn inputs derived once per column by [`spawn_pool_rows`].
struct PoolRowSpawn<'a> {
    /// Wheel root the row belongs to.
    wheel: Entity,
    /// Pool column entity the row is parented under.
    column: Entity,
    /// Theme resolving the row colour.
    theme: &'a CupertinoThemeData,
    /// Wheel adapter carrying labels and geometry.
    state: &'a CupertinoWheelState,
    /// Column spawn parameters (unit column, row builder).
    params: &'a WheelSpawnParams,
    /// Theme style kind recorded on the row marker.
    font_kind: CupertinoWheelFontStyle,
    /// Stable pool-slot ordinal (`0..pool_size`).
    slot: usize,
    /// Unwrapped (representative) domain index painted by pool
    /// slot 0.
    anchor: i64,
    /// Pivot-relative unwrapped index of pool slot 0
    /// (`anchor - index_offset`): the distance arithmetic runs
    /// here so a rebased wheel keeps `f32` precision (CUP-04).
    anchor_rel: i64,
    /// Legal scroll offset at spawn.
    legal_px: f32,
    /// Representative fractional scroll offset in item units.
    rep_frac: f32,
    /// Column width used by the off-axis paint origin.
    width_px: f32,
    /// Number and label layout of timer columns.
    timer_layout: Option<TimerColumnLayout>,
    /// Base dynamic colour before the wheel dims the row.
    base: CupertinoDynamicColor,
    /// Bound style font size in logical pixels.
    font_size: f32,
    /// Bound style font weight.
    font_weight: bevy::text::FontWeight,
    /// Bound style letter tracking in logical pixels.
    letter_spacing: f32,
    /// Bound style behind the row (WP-26-5/CUP-F01): slant, features,
    /// variations, and font handle project from it at spawn.
    font_style: &'a crate::foundations::theme::CupertinoTextStyle,
}

/// Spawns every pool row slot of one wheel column.
fn spawn_pool_rows(commands: &mut Commands, spawn: PoolRowsSpawn<'_>) {
    let pool_size = spawn.state.slot_pool_size();
    let anchor = spawn.state.slot_pool_anchor(pool_size);
    // Legal scroll offset at spawn (the root's ScrollPosition):
    // content-space row tops are legal + screen-space tops.
    let legal_px = spawn
        .state
        .snap_mirror()
        .normalized_offset(spawn.state.offset_px());
    let rep_frac = spawn.state.relative_offset_items();
    let anchor_rel = anchor.saturating_sub(spawn.state.index_offset());
    let width_px = spawn.state.paint_width_px(None);
    let base = spawn
        .font_style
        .resolved_binding_color()
        .unwrap_or(CupertinoColors::LABEL);
    // Timer rows magnify the picker style by 34/32 at spawn (Flutter
    // `_textStyleFrom(context, _kTimerPickerMagnification)`,
    // `date_picker.dart:2721-2727,2944-2946`); date rows already spawn
    // at the unscaled style size (`withNoTextScaling`).
    let font_size = match spawn.font_kind {
        CupertinoWheelFontStyle::TimerPicker => {
            spawn.font_style.font_size * TIMER_PICKER_FONT_MAGNIFICATION
        }
        CupertinoWheelFontStyle::Picker | CupertinoWheelFontStyle::DateTimePicker => {
            spawn.font_style.font_size
        }
    };
    let font_weight = bevy::text::FontWeight(spawn.font_style.font_weight);
    // Row tracking rides along with the bound style: plain and timer
    // rows use `pickerTextStyle` (-0.6, `cupertino/text_theme.dart:101-108`;
    // timer rows via `_textStyleFrom`, `cupertino/date_picker.dart:2722-2727`)
    // and date rows use `dateTimePickerTextStyle` (+0.4, explicit item
    // styles, `cupertino/date_picker.dart:56-61`). `spawn_picker_column`
    // binds the matching style per column family, so every facet
    // (size, weight, colour, tracking) follows the one bound style.
    let letter_spacing = spawn.font_style.letter_spacing;
    // Spawn-frame layout of timer rows; the paint sync derives it
    // again from the effective localizations.
    let timer_layout = spawn.params.unit_column.map(|column| {
        spawn_timer_layout(
            spawn.state,
            column,
            spawn.params.timer_unit_word.as_deref(),
            font_size,
            width_px,
            letter_spacing,
            (
                spawn.params.overlay_column_index,
                spawn.params.overlay_column_count,
            ),
        )
    });
    for slot in 0..pool_size {
        spawn_pool_row(
            commands,
            PoolRowSpawn {
                wheel: spawn.wheel,
                column: spawn.column,
                theme: spawn.theme,
                state: spawn.state,
                params: spawn.params,
                font_kind: spawn.font_kind,
                slot,
                anchor,
                anchor_rel,
                legal_px,
                rep_frac,
                width_px,
                timer_layout,
                base,
                font_size,
                font_weight,
                letter_spacing,
                font_style: spawn.font_style,
            },
        );
    }
}

/// Spawns one pool row slot: a plain text row, or a container filled
/// by the `VirtualItemBuildFn` delegate for builder wheels.
#[allow(clippy::too_many_lines)]
fn spawn_pool_row(commands: &mut Commands, row: PoolRowSpawn<'_>) {
    let state = row.state;
    let item_extent = state.item_extent();
    let height = state.drum_height();
    let slot = row.slot;
    let unwrapped = row
        .anchor
        .saturating_add(i64::try_from(slot).unwrap_or(i64::MAX));
    let logical = state.pool_logical_index(unwrapped);
    let distance = usize_to_f32(slot) + anchor_to_f32(row.anchor_rel) - row.rep_frac;
    let label = logical
        .and_then(|index| state.label_string_at(index))
        .unwrap_or_default();
    // Audit P01-1/P02-1/P03-1: pool slots whose cylindrical span
    // crosses or leaves the drum spawn hidden (opacity 0) instead of
    // sliced; the paint sync maintains the same culling per frame.
    let opacity = logical.map_or(0.0, |index| {
        drum_edge_opacity(
            state.item_opacity(index),
            distance,
            height,
            item_extent,
            state.diameter_ratio(),
            state.squeeze(),
        )
    });
    let scale_xy = logical.map_or(Vec2::ONE, |_| wheel_row_scales(state, distance));
    let top = row.legal_px
        + height / 2.0
        + cylindrical_center_offset_px(
            distance,
            height,
            item_extent,
            state.diameter_ratio(),
            state.squeeze(),
            state.perspective(),
        )
        - item_extent / 2.0;
    let (off_axis_factor, content_shift) = row.timer_layout.map_or_else(
        || (state.off_axis_factor(), 0.0),
        |layout| {
            (
                layout.off_axis_factor,
                layout.row_shift_px(&label, row.font_size, row.letter_spacing),
            )
        },
    );
    let translation_x = row_translation_x(row.width_px, off_axis_factor, scale_xy.x, content_shift);
    let transform = UiTransform {
        translation: Val2::new(Val::Px(translation_x), Val::Px(0.0)),
        scale: scale_xy,
        rotation: bevy::math::Rot2::IDENTITY,
    };
    let row_node = Node {
        position_type: PositionType::Absolute,
        top: Val::Px(top),
        left: Val::Px(0.0),
        width: Val::Percent(100.0),
        height: Val::Px(item_extent),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..Node::default()
    };
    let marker = CupertinoWheelItemText {
        wheel: row.wheel,
        index: slot,
        logical_index: logical,
        label: label.clone(),
        built: None,
        unit_column: row.params.unit_column,
        base: row.base,
        painted_base: row.base,
        opacity,
        valid: true,
        scale: scale_xy.y,
        font_style: row.font_kind,
    };
    if let Some(builder) = &row.params.item_builder {
        let slot_entity = commands
            .spawn((
                row_node,
                Pickable::IGNORE,
                transform,
                // Builder rows paint their own children, so the row's
                // above/below-centre dimming rides the slot root's
                // opacity (text rows dim their colour directly). Seed it
                // at spawn: the paint cache compares against the marker's
                // stored opacity, so a later sync would see no change and
                // never insert it.
                UiOpacity(opacity),
                ChildOf(row.column),
                marker.clone(),
            ))
            .id();
        if let Some(logical_index) = logical {
            let built = builder(logical_index, commands, slot_entity);
            let mut updated = marker;
            updated.built = Some(built);
            commands.entity(slot_entity).insert(updated);
        }
    } else {
        // Spawn-frame dimming matches the paint sync's solved colour
        // (sRGB opacity layer re-solved for Bevy's linear blend over
        // the scaffold backdrop; see `dimmed_row_color`).
        let dimmed = super::wheel_paint::dimmed_row_color(
            row.theme.resolved_color(&row.base),
            row.theme.resolved_scaffold_background_color(),
            opacity,
        );
        commands.spawn((
            Text::new(label),
            TextFont {
                font: row.font_style.font_source(),
                font_size: FontSize::Px(row.font_size),
                weight: row.font_weight,
                style: row.font_style.font_style.unwrap_or_default(),
                font_features: row.font_style.font_features.clone().unwrap_or_default(),
                font_variations: row.font_style.resolved_font_variations(),
                ..TextFont::default()
            },
            LetterSpacing::Px(row.letter_spacing),
            TextColor(dimmed),
            CupertinoTextColor(CupertinoDynamicColor::new(dimmed)),
            // Date/timer row labels never wrap (Flutter's items are
            // single-line): shape them unbounded and let the paint
            // sync's justification/padding place them, instead of
            // shaping against the row width.
            if matches!(
                row.font_kind,
                CupertinoWheelFontStyle::DateTimePicker | CupertinoWheelFontStyle::TimerPicker
            ) {
                TextLayout::new(Justify::Center, bevy::text::LineBreak::NoWrap)
            } else {
                TextLayout::justify(Justify::Center)
            },
            row_node,
            Pickable::IGNORE,
            transform,
            ChildOf(row.column),
            marker,
        ));
    }
}

/// Paint scales for one slot at spawn (shared formula with the paint
/// sync, which owns later writes).
fn wheel_row_scales(state: &CupertinoWheelState, distance: f32) -> Vec2 {
    row_scales(
        distance,
        state.drum_height(),
        state.item_extent(),
        state.diameter_ratio(),
        state.squeeze(),
        state.perspective(),
        state.splits_at_band(),
        state.magnification(),
    )
}

/// Timer column layout at spawn time, with the unit word of the first
/// frame. `slot` is the position of the column and the column count.
fn spawn_timer_layout(
    state: &CupertinoWheelState,
    column: CupertinoTimerColumn,
    word: Option<&str>,
    font_size: f32,
    width_px: f32,
    letter_spacing: f32,
    slot: (usize, usize),
) -> TimerColumnLayout {
    let word = word.unwrap_or_else(|| super::timer_unit_word(column, state.selected_index()));
    TimerColumnLayout::new(
        width_px,
        timer_number_width_px(state, font_size, 0.0, letter_spacing),
        estimated_picker_width_px(word, font_size, letter_spacing),
        slot.0,
        slot.1,
    )
}

/// Spawns the separate timer unit label node beside the centred
/// number. Its horizontal position derives from the widest number
/// at the magnified picker size (column centre plus half the number
/// plus label pad, audit P03-2); the paint sync rewrites its word,
/// horizontal position, and vertical (content-space) top as the
/// measured column width and theme font size move.
#[allow(
    clippy::too_many_arguments,
    reason = "unit label spawn mirrors the wheel column fields"
)]
fn spawn_timer_unit_label(
    commands: &mut Commands,
    wheel: Entity,
    theme: &CupertinoThemeData,
    state: &CupertinoWheelState,
    column_kind: CupertinoTimerColumn,
    initial_word: Option<&str>,
    base: CupertinoDynamicColor,
    height: f32,
    legal_px: f32,
    position: usize,
    column_count: usize,
) {
    // Spawn-frame word: the localized snapshot word when the
    // column carried one (WP-28-1/CUP-F09), else the English
    // default the paint sync localizes from the next frame.
    let word =
        initial_word.unwrap_or_else(|| super::timer_unit_word(column_kind, state.selected_index()));
    let layout = spawn_timer_layout(
        state,
        column_kind,
        initial_word,
        theme.text_theme.picker.font_size * TIMER_PICKER_FONT_MAGNIFICATION,
        state.paint_width_px(None),
        theme.text_theme.picker.letter_spacing,
        (position, column_count),
    );
    commands.spawn((
        Text::new(word),
        TextFont {
            font: theme.text_theme.picker.font_source(),
            font_size: FontSize::Px(17.0),
            weight: bevy::text::FontWeight(600),
            style: theme.text_theme.picker.font_style.unwrap_or_default(),
            font_features: theme
                .text_theme
                .picker
                .font_features
                .clone()
                .unwrap_or_default(),
            font_variations: theme.text_theme.picker.resolved_font_variations(),
            ..TextFont::default()
        },
        // The unit label's explicit style sets only size/weight
        // (`cupertino/date_picker.dart:2483-2486`) and therefore
        // inherits colour and tracking from the surrounding picker
        // style (`_textStyleFrom`, `date_picker.dart:2924-2927`):
        // `base` already is the picker-bound colour (timer columns
        // bind `picker`, see `spawn_picker_column`) and the tracking
        // reads the picker style directly (-0.6 default).
        LetterSpacing::Px(theme.text_theme.picker.letter_spacing),
        TextColor(theme.resolved_color(&base)),
        CupertinoTextColor(base),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(layout.label_left_percent),
            top: Val::Px(legal_px + (height / 2.0 - 8.5).max(0.0)),
            ..Node::default()
        },
        Pickable::IGNORE,
        ChildOf(wheel),
        CupertinoWheelUnitLabel {
            wheel,
            column: column_kind,
        },
    ));
}

/// Unit-label node of a timer wheel (WP-12 C34): the separate
/// 17 pt/w600 word painted beside the centred number.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CupertinoWheelUnitLabel {
    /// Wheel that owns the label.
    pub wheel: Entity,
    /// Timer column the label belongs to.
    pub column: CupertinoTimerColumn,
}

/// Spawns the iOS 14 selection bar above a wheel column.
///
/// The bar is one item tall, uses `tertiarySystemFill`, has 8 dp corners on the
/// capped edges, and is inset by 9 dp on each capped side
/// (`CupertinoPickerDefaultSelectionOverlay`). Its `top` is in
/// content coordinates (`legal + screen top`); the paint sync
/// rewrites it as the legal offset and drum height change.
#[allow(
    clippy::too_many_arguments,
    reason = "overlay spawn mirrors the wheel column fields"
)]
fn spawn_selection_overlay(
    commands: &mut Commands,
    wheel: Entity,
    theme: &CupertinoThemeData,
    height: f32,
    legal_px: f32,
    item_extent: f32,
    cap_start: bool,
    cap_end: bool,
    overlay: WheelOverlayParams,
    state: &CupertinoWheelState,
) -> (Entity, CupertinoDynamicColor) {
    // Flutter `picker.dart:326` / `_buildSelectionOverlay`: the overlay
    // is as tall as `itemExtent * magnification` unconditionally — a
    // non-unit magnification sizes the bar even when the viewport's
    // centre magnifier is switched off.
    let overlay_height = overlay
        .height
        .unwrap_or_else(|| item_extent * state.magnification());
    let top = legal_px + ((height - overlay_height) / 2.0).max(0.0);
    let start_margin = if cap_start {
        SELECTION_OVERLAY_HORIZONTAL_MARGIN
    } else {
        0.0
    };
    let end_margin = if cap_end {
        SELECTION_OVERLAY_HORIZONTAL_MARGIN
    } else {
        0.0
    };
    let start_radius = if cap_start {
        SELECTION_OVERLAY_RADIUS
    } else {
        0.0
    };
    let end_radius = if cap_end {
        SELECTION_OVERLAY_RADIUS
    } else {
        0.0
    };
    let binding = overlay
        .color
        .unwrap_or(CupertinoColors::TERTIARY_SYSTEM_FILL);
    // The translucent fill is solved against the scaffold backdrop
    // at spawn (Flutter composites it in sRGB over the scaffold);
    // the paint sync re-solves it on backdrop changes from the
    // binding kept on the wheel layout. No `CupertinoBgColor`
    // marker: the theme colour sync would re-resolve the binding
    // to the unsolved translucent colour.
    let fill = super::wheel_paint::overlay_fill_color(
        theme.resolved_color(&binding),
        theme.resolved_scaffold_background_color(),
        theme.resolved_color(&CupertinoColors::LABEL),
    );
    let entity = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(top),
                left: Val::Px(start_margin),
                right: Val::Px(end_margin),
                height: Val::Px(overlay_height),
                border_radius: BorderRadius::px(start_radius, end_radius, end_radius, start_radius),
                ..Node::default()
            },
            BackgroundColor(fill),
            Pickable::IGNORE,
            ChildOf(wheel),
        ))
        .id();
    (entity, binding)
}

/// Spawns the magnifier band's three clip containers (top outside
/// part, band, bottom outside part) with their hidden copy slots,
/// as children of the wheel root (screen-space like the selection
/// overlay: tops are `legal + screen top`). The paint sync owns
/// their tops/heights and copy contents while scrolling; at rest
/// every copy stays hidden and the containers paint nothing.
#[allow(
    clippy::too_many_arguments,
    reason = "band spawn mirrors the wheel column fields"
)]
fn spawn_band_containers(
    commands: &mut Commands,
    wheel: Entity,
    _theme: &CupertinoThemeData,
    state: &CupertinoWheelState,
    font_style: &crate::foundations::theme::CupertinoTextStyle,
    font_kind: CupertinoWheelFontStyle,
    legal_px: f32,
) -> [Entity; 3] {
    let height = state.drum_height();
    let item_extent = state.item_extent();
    let band_height = item_extent * state.magnification();
    let top_height = ((height - band_height) / 2.0).max(0.0);
    // Slot counts from Flutter's inCenter geometry: row tops are
    // one item extent apart, so the band interval (width
    // 2 * extent * m) holds at most floor(2m) + 1 tops and each
    // outside half (width extent * m) at most ceil(m). The paint
    // sync grows the pools further if the magnification is raised
    // at runtime past the spawn sizing.
    let magnification = state.magnification().max(0.0);
    let band_slots = super::f32_to_usize(2.0 * magnification) + 1;
    let outside_slots = super::f32_to_usize(magnification.ceil()).max(1);
    let specs = [
        (
            BandContainerKind::TopOutside,
            0.0_f32,
            top_height,
            outside_slots,
        ),
        (BandContainerKind::Band, top_height, band_height, band_slots),
        (
            BandContainerKind::BottomOutside,
            top_height + band_height,
            top_height,
            outside_slots,
        ),
    ];
    let font_size = match font_kind {
        CupertinoWheelFontStyle::TimerPicker => {
            font_style.font_size * TIMER_PICKER_FONT_MAGNIFICATION
        }
        CupertinoWheelFontStyle::Picker | CupertinoWheelFontStyle::DateTimePicker => {
            font_style.font_size
        }
    };
    let mut containers = [Entity::PLACEHOLDER; 3];
    for (index, (kind, screen_top, container_height, slots)) in specs.into_iter().enumerate() {
        let container = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(legal_px + screen_top),
                    left: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Px(container_height),
                    overflow: Overflow::hidden(),
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(wheel),
            ))
            .id();
        containers[index] = container;
        for slot in 0..slots {
            commands.spawn((
                Text::new(""),
                TextFont {
                    font: font_style.font_source(),
                    font_size: FontSize::Px(font_size),
                    weight: bevy::text::FontWeight(font_style.font_weight),
                    style: font_style.font_style.unwrap_or_default(),
                    font_features: font_style.font_features.clone().unwrap_or_default(),
                    font_variations: font_style.resolved_font_variations(),
                    ..TextFont::default()
                },
                LetterSpacing::Px(font_style.letter_spacing),
                TextColor(Color::WHITE),
                TextLayout::justify(Justify::Center),
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(0.0),
                    left: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Px(item_extent),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..Node::default()
                },
                Visibility::Hidden,
                Pickable::IGNORE,
                CupertinoWheelBandCopy { wheel, kind, slot },
                ChildOf(container),
            ));
        }
    }
    containers
}

/// Per-column parameters shared by the date/timer column spawns.
#[derive(Clone)]
pub(super) struct PickerColumnParams {
    /// Uniform row extent threaded to the wheel (WP-11 C26).
    pub item_extent: f32,
    /// This column's share of the picker width, in percent
    /// (content-width weighted, WP-11 C26).
    pub width_share_percent: f32,
    /// Magnifier zoom for the column (date/timer `2.35 / 2.1`).
    pub magnification: f32,
    /// Whether the centred row zooms (date/timer on).
    pub use_magnifier: bool,
    /// Selection reporting cadence for the column.
    pub change_reporting_behavior: CupertinoChangeReportingBehavior,
    /// Per-row screen-reader labels (WP-12 C33).
    pub semantics_labels: Vec<String>,
    /// Spawn-frame timer unit word (WP-28-1/CUP-F09): the localized
    /// snapshot word painted by timer columns at spawn; `None`
    /// falls back to the English default word.
    pub timer_unit_word: Option<String>,
    /// Projection/magnifier centre offset for the column (C26:
    /// date first column `-0.45 * direction`, later columns
    /// `+0.45 * direction`; timer `(i - 1) * 0.3 * direction`).
    pub off_axis_factor: f32,
    /// Perspective strength of the simplified cylindrical paint
    /// projection (F10, default [`WHEEL_PERSPECTIVE`]).
    pub perspective: f32,
    /// Spawn-time column width hint in logical pixels (column share
    /// of the explicit picker width), used by the off-axis paint
    /// origin until layout measures the column (C26).
    pub width_hint_px: Option<f32>,
    /// Custom selection overlay hook for the column (F10).
    pub selection_overlay_builder: Option<Arc<CupertinoSelectionOverlayBuilder>>,
    /// Row-count override for lazily labelled columns (CUP-14):
    /// the mount's `labels` slice is empty and the count comes
    /// from here (the medium/year date columns).
    pub item_count_override: Option<usize>,
    /// Lazy per-row label generator for oversized columns
    /// (CUP-14, Flutter's builder delegate); `None` paints the
    /// materialized labels.
    pub label_provider: Option<super::wheel::WheelLabelProvider>,
    /// Runs the snap policy unbounded (CUP-04, the medium date
    /// column): `total_count: None` on the foundation snap, the
    /// scroll extents carry the symbolic domain pixel range, the
    /// spacer stays one drum tall, and domain bounds come from
    /// the label provider plus the owner's settle clamp.
    pub unbounded: bool,
    /// Domain index at pixel offset `0` (CUP-04 rebase pivot, see
    /// `FixedExtentSnap::index_offset`); `0` for bounded wheels.
    pub index_offset: i64,
    /// Owning widget entity the wheel target reports to when it
    /// differs from the column's layout parent (the timer
    /// picker's alignment content box); `None` reports to the
    /// parent the column spawns under.
    pub target_owner: Option<Entity>,
}

impl PickerColumnParams {
    /// Default column parameters: the default item extent, full width
    /// share, the date/time magnification and perspective, magnifier on,
    /// per-update change reporting, and no overrides or builder hooks.
    pub(super) const fn new() -> Self {
        Self {
            item_extent: DEFAULT_ITEM_EXTENT,
            width_share_percent: 100.0,
            magnification: super::DATE_TIME_PICKER_MAGNIFICATION,
            use_magnifier: true,
            change_reporting_behavior: CupertinoChangeReportingBehavior::OnScrollUpdate,
            semantics_labels: Vec::new(),
            timer_unit_word: None,
            off_axis_factor: 0.0,
            perspective: WHEEL_PERSPECTIVE,
            width_hint_px: None,
            selection_overlay_builder: None,
            item_count_override: None,
            label_provider: None,
            unbounded: false,
            index_offset: 0,
            target_owner: None,
        }
    }
}

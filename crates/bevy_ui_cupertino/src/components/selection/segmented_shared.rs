//! Shared building blocks of the classic and sliding segmented controls.
//!
//! Only the parts that are byte-identical between `segmented.rs` and
//! `sliding_segmented.rs` live here: the change event, the label
//! component, item/value bookkeeping, the radio-button accessibility
//! node and its sync, and the per-segment focus/disabled surface.
//!
//! The animation models stay separate by design — colour fades with
//! per-segment disabled values (classic) versus the spring-driven
//! thumb with a whole-control disabled flag (sliding). There is
//! deliberately no shared state trait: each widget keeps its own
//! `select_index`/`advance` and delegates only the identical pieces.

use super::shared::{CupertinoControlPart, sync_accessibility_disabled, sync_disabled_surface};
use crate::foundation::UiOpacity;
use crate::foundations::colors::CupertinoDynamicColor;
use accesskit::{Role, Toggled};
use bevy::color::Alpha as _;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::{Commands, Query};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::EntityEvent;
use bevy::text::TextLayoutInfo;
use bevy::ui::InteractionDisabled;
use bevy_ui_foundation::SemanticsProperties;
use bevy_ui_foundation::numeric::positive_or;

/// Emitted when a segmented control selects a different value.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoSegmentedChanged {
    /// The segmented-control root entity.
    pub entity: Entity,
    /// The newly selected application-defined value.
    pub value: u32,
}

/// Item labels of a classic or sliding segmented control, parallel to
/// the state's `values` (visual order).
///
/// Kept in a dedicated component (instead of re-reading the segment
/// `Text`) so the accessibility sync can label every segment without
/// a second `Text` query conflicting with the paint queries' mutable
/// text access. Inserted by both segmented spawns; hand-built states
/// without it simply carry no segment labels.
#[derive(Component, Debug, Clone, PartialEq)]
pub(super) struct CupertinoSegmentLabels(pub Vec<String>);

impl CupertinoSegmentLabels {
    /// Builds the label component from `(value, label)` items.
    pub(super) fn from_items(items: &[(u32, String)]) -> Self {
        Self(items.iter().map(|(_, label)| label.clone()).collect())
    }
}

/// Collects `(value, label)` items for a segmented builder.
pub(super) fn collect_segment_items<I, S>(items: I) -> Vec<(u32, String)>
where
    I: IntoIterator<Item = (u32, S)>,
    S: Into<String>,
{
    items
        .into_iter()
        .map(|(value, label)| (value, label.into()))
        .collect()
}

/// Approximate intrinsic advance width of one segment label in logical
/// pixels.
///
/// Bevy cannot measure text at spawn; the segmented controls use a
/// per-character advance approximation (`0.55 × font size`) as the
/// intrinsic basis until a real layout measurement is available.
///
/// Sliding segments add `2 × SLIDING_SEGMENTED_MIN_PADDING_DP` on top of
/// this (`_kSegmentMinPadding`, `sliding_segmented_control.dart:1258-1278`);
/// classic segments have no per-segment padding (`segmented_control.dart:
/// 751-767`).
pub(super) fn approximate_label_intrinsic_width(label: &str, font_size_dp: f32) -> f32 {
    if !font_size_dp.is_finite() || font_size_dp <= 0.0 {
        return 0.0;
    }
    crate::usize_to_f32(label.chars().count()).mul_add(font_size_dp * 0.55, 0.0)
}

/// Logical width of a shaped label from Bevy's [`TextLayoutInfo`], or
/// `None` when no text layout has been produced yet (headless harnesses
/// without a font asset).
pub(super) fn text_layout_width(layout: &TextLayoutInfo) -> Option<f32> {
    let scale = positive_or(layout.scale_factor, 1.0);
    let width = layout.size.x / scale;
    (width.is_finite() && width > 0.0).then_some(width)
}

/// Intrinsic width of one label in logical pixels: the larger of the
/// measured text-layout width and the scaled per-character
/// approximation at `effective_font_size` (CUP-16/17 `TextScale` basis).
///
/// The measured width of an already-wrapped layout reports only the
/// widest wrapped line, so adopting it verbatim would lock a segment
/// at its wrapped width (`audit_shared_cupertino_segmented`).
///
/// The approximation over the full label is the unwrapped floor; a real
/// measurement above it (wider glyphs than the average advance) still
/// wins, so adoption can only grow from the floor.
pub(super) fn label_intrinsic_width(
    label: &str,
    effective_font_size: f32,
    measured_width: Option<f32>,
) -> f32 {
    let approximate = approximate_label_intrinsic_width(label, effective_font_size);
    measured_width.map_or(approximate, |measured| measured.max(approximate))
}
/// Re-solves `fg`'s alpha quadrant by quadrant so Bevy's linear
/// blend over `backdrop` lands on Flutter's sRGB blend of `fg` at
/// nominal alpha `fg.alpha * alpha_factor` over the same backdrop
/// (the foundation `srgb_matched_alpha` solve via
/// [`CupertinoDynamicColor::solved_against_backdrop`]).
///
/// `backdrop` is the assumed opaque colour underneath (usually the
/// theme scaffold colour, or the opaque composite a translucent
/// fill makes over it). Foreground RGB is never altered. Every
/// quadrant is solved against its own backdrop quadrant, so a
/// light/dark switch re-solves through ordinary binding resolution
/// with no extra system.
pub(super) fn solved_against_backdrop_dynamic(
    backdrop: &CupertinoDynamicColor,
    fg: &CupertinoDynamicColor,
    alpha_factor: f32,
) -> CupertinoDynamicColor {
    fg.solved_against_backdrop(backdrop, |fg_color, bg_color, _| {
        let nominal = (fg_color.alpha() * alpha_factor).clamp(0.0, 1.0);
        fg_color.with_alpha(bevy_ui_foundation::srgb_matched_alpha(
            fg_color, bg_color, nominal,
        ))
    })
}

/// Like [`solved_against_backdrop_dynamic`] but solving colour and
/// alpha together with the foundation exact solve, which lands
/// exactly on Flutter's sRGB blend over the backdrop. For
/// translucent *theme-default* colours (whose RGB the kit may
/// adjust); explicit host colours keep [`solved_against_backdrop_dynamic`]
/// so their RGB stays verbatim.
pub(super) fn exact_against_backdrop_dynamic(
    backdrop: &CupertinoDynamicColor,
    fg: &CupertinoDynamicColor,
    alpha_factor: f32,
) -> CupertinoDynamicColor {
    fg.solved_against_backdrop(backdrop, |fg_color, bg_color, _| {
        let nominal = (fg_color.alpha() * alpha_factor).clamp(0.0, 1.0);
        if nominal >= 1.0 {
            // An opaque nominal paint is already exact on any
            // backdrop; keep the foreground verbatim (the exact
            // solve would return a transparent colour when the
            // target equals the backdrop, which only paints right
            // over the assumed backdrop).
            fg_color
        } else {
            let exact = bevy_ui_foundation::srgb_exact_color(fg_color, bg_color, nominal);
            if exact.alpha() <= 0.0 {
                fg_color.with_alpha(0.0)
            } else {
                exact
            }
        }
    })
}

/// Returns the opaque sRGB blend of `fg` at nominal alpha
/// `fg.alpha * alpha_factor` over `backdrop`, quadrant by quadrant
/// ([`CupertinoDynamicColor::blend_over`] at the factored alpha):
/// the colour Flutter effectively shows through the translucent
/// `fg` over `backdrop`, as an opaque dynamic colour usable as a
/// solved-text backdrop.
pub(super) fn blended_against_backdrop_dynamic(
    backdrop: &CupertinoDynamicColor,
    fg: &CupertinoDynamicColor,
    alpha_factor: f32,
) -> CupertinoDynamicColor {
    fg.solved_against_backdrop(backdrop, |fg_color, bg_color, _| {
        let nominal = (fg_color.alpha() * alpha_factor).clamp(0.0, 1.0);
        crate::foundations::colors::alpha_blend_color(fg_color.with_alpha(nominal), bg_color)
    })
}

/// Scales corner occluders under `children` to physical pixels for
/// the current inverse scale factor.
///
/// `spawn_shape_clip_occluders` stores radii/centres in logical
/// pixels, but the occluder shader measures in physical pixels:
/// at a window scale above 1 the arc would come out at half the
/// intended radius. Re-deriving the physical values from the
/// logical radius each frame is a read-only comparison at rest
/// (writes only when the scale actually differs).
pub(super) fn scale_corner_occluders(
    occluders: &mut Query<&mut bevy_ui_foundation::ClipCornerOccluder>,
    children: &Children,
    radius_dp: f32,
    inverse_scale_factor: f32,
) {
    if inverse_scale_factor.total_cmp(&0.0) != std::cmp::Ordering::Greater
        || (inverse_scale_factor - 1.0).abs() < f32::EPSILON
    {
        return;
    }
    let target_radius = radius_dp / inverse_scale_factor;
    for child in children.iter().copied() {
        if let Ok(mut occluder) = occluders.get_mut(child)
            && (occluder.radius_px - target_radius).abs() > 0.01
        {
            let center_x = if occluder.corner_center.x > 0.0 {
                target_radius
            } else {
                0.0
            };
            let center_y = if occluder.corner_center.y > 0.0 {
                target_radius
            } else {
                0.0
            };
            occluder.radius_px = target_radius;
            occluder.corner_center = bevy::math::Vec2::new(center_x, center_y);
        }
    }
}

/// Application values of `items` plus the index selected by
/// `group_value`. A `None` group value (or one not among the items)
/// selects nothing — Flutter's null `groupValue` paints no selection
/// (`segmented_control.dart:94-100`); there is no fallback to index 0.
pub(super) fn segment_values_and_selected(
    items: &[(u32, String)],
    group_value: Option<u32>,
) -> (Vec<u32>, Option<usize>) {
    let values: Vec<u32> = items.iter().map(|(value, _)| *value).collect();
    let selected_index = group_value.and_then(|value| index_of_segment_value(&values, value));
    (values, selected_index)
}

/// Currently selected application value.
pub(super) fn selected_segment_value(values: &[u32], selected_index: Option<usize>) -> Option<u32> {
    selected_index.and_then(|index| values.get(index).copied())
}

/// Visual index of an application value.
pub(super) fn index_of_segment_value(values: &[u32], value: u32) -> Option<usize> {
    values.iter().position(|candidate| *candidate == value)
}

/// Builds the semantic change event for the current selection.
pub(super) fn segment_changed_event(
    entity: Entity,
    values: &[u32],
    selected_index: Option<usize>,
) -> Option<CupertinoSegmentedChanged> {
    selected_segment_value(values, selected_index)
        .map(|value| CupertinoSegmentedChanged { entity, value })
}

/// Seeded semantics properties of one segment: radio-button role with
/// the item label and selected state (kept in sync afterwards by
/// [`sync_segment_accessibility`]; WP-5/A-07 — the foundation sync
/// publishes the node as the single writer).
pub(super) fn segment_semantics_properties(
    label: &str,
    selected: bool,
    disabled: bool,
) -> SemanticsProperties {
    // Flutter radio semantics carry both `selected` and `checked`
    // (`segmented_control.dart:537-543` via RadioClient); AccessKit maps
    // `checked` onto the toggled property.
    SemanticsProperties::new(Role::RadioButton)
        .label(label)
        .selected(selected)
        .checked(Toggled::from(selected))
        .disabled(disabled)
}

/// Syncs one segment's accessibility label and selected state (and
/// radio role) on its semantics properties, writing only on divergence
/// (WP-5/A-07).
///
/// `label` is the segment's item label; `None` clears the properties'
/// label. The role is kept on the properties so the foundation sync
/// re-asserts it after `PostLayout` against Bevy's `button_changed`
/// rewrite; the selected flag is what screen readers announce.
pub(super) fn sync_segment_accessibility(
    accessibility: &mut Mut<SemanticsProperties>,
    label: Option<&str>,
    selected: bool,
    disabled: bool,
) {
    if accessibility.role != Role::RadioButton {
        accessibility.role = Role::RadioButton;
    }
    if accessibility.label.as_deref() != label {
        accessibility.label = label.map(str::to_owned);
    }
    if accessibility.selected != Some(selected) {
        accessibility.selected = Some(selected);
    }
    let toggled = Toggled::from(selected);
    if accessibility.checked != Some(toggled) {
        accessibility.checked = Some(toggled);
    }
    sync_accessibility_disabled(accessibility, disabled);
}

/// Rewrites every segment child's accessibility selected state and
/// label from `values` / `selected_index` / `labels`.
///
/// `part_value` extracts the application value from a segment's
/// [`CupertinoControlPart`] (`Segment` for the classic control,
/// `SlidingSegment` for the sliding one); non-segment children are
/// skipped.
pub(super) fn sync_segment_accessibility_children<F, D>(
    children: &Children,
    values: &[u32],
    selected_index: Option<usize>,
    labels: Option<&CupertinoSegmentLabels>,
    mut segments: Query<(&CupertinoControlPart, Option<&mut SemanticsProperties>)>,
    part_value: F,
    is_disabled: D,
) where
    F: Fn(&CupertinoControlPart) -> Option<u32>,
    D: Fn(u32) -> bool,
{
    for child in children.iter().copied() {
        let Ok((part, Some(mut accessibility))) = segments.get_mut(child) else {
            continue;
        };
        let Some(value) = part_value(part) else {
            continue;
        };
        let Some(index) = index_of_segment_value(values, value) else {
            continue;
        };
        sync_segment_accessibility(
            &mut accessibility,
            labels
                .and_then(|labels| labels.0.get(index))
                .map(String::as_str),
            Some(index) == selected_index,
            is_disabled(value),
        );
    }
}

/// Step-system focus surface of one segment: the roving tab stop iff
/// the segment is enabled, none when it is disabled.
///
/// Flutter's segmented controls paint no focus halo on their segments
/// (re-audit C-47 — the classic/sliding segments carry no
/// `CupertinoFocusHalo` marker at spawn or in this sync), so unlike the
/// toggleable controls only the tab stop is managed here; the roving
/// `TabIndex` stays so keyboard focus can rest on a segment.
#[allow(
    clippy::too_many_arguments,
    clippy::fn_params_excessive_bools,
    reason = "segment surface state read from one query row"
)]
pub(super) fn sync_segment_focus_surface(
    commands: &mut Commands,
    entity: Entity,
    tab_index: Option<&TabIndex>,
    disabled: bool,
    has_interaction_disabled: bool,
    opacity: Option<&UiOpacity>,
    dim: bool,
    is_tab_stop: bool,
) {
    sync_disabled_surface(
        commands,
        entity,
        disabled,
        has_interaction_disabled,
        opacity,
        dim,
    );
    if disabled {
        if tab_index.is_some() {
            commands.entity(entity).remove::<TabIndex>();
        }
    } else {
        // Roving tab index (radio-group pattern): the tab-stop segment
        // carries 0, every other enabled segment -1 (still clickable /
        // programmatically focusable).
        let want = if is_tab_stop { 0 } else { -1 };
        if tab_index != Some(&TabIndex(want)) {
            commands.entity(entity).insert(TabIndex(want));
        }
    }
}

/// The roving tab-stop index for a control: the selected segment when
/// it is enabled, else the first enabled segment, else `None`.
pub(super) fn segment_tab_stop_index(enabled: &[bool], selected: Option<usize>) -> Option<usize> {
    match selected {
        Some(index) if enabled.get(index).copied().unwrap_or(false) => Some(index),
        _ => enabled.iter().position(|segment_enabled| *segment_enabled),
    }
}

/// Next enabled index when roaming by `forward` from `current`
/// (wrapping, disabled segments skipped). `None` when no segment is
/// enabled or the only enabled segment is `current` itself.
pub(super) fn roving_next_index(enabled: &[bool], current: usize, forward: bool) -> Option<usize> {
    let count = enabled.len();
    if count == 0 || current >= count {
        return None;
    }
    for step in 1..count {
        let candidate = if forward {
            (current + step) % count
        } else {
            (current + count - step % count) % count
        };
        if enabled[candidate] {
            return Some(candidate);
        }
    }
    None
}

/// Spawn-time focus surface of one segment: an enabled segment joins
/// the tab order; a disabled one gains [`InteractionDisabled`] (and no
/// tab stop). Neither carries a focus halo (Flutter paints none on
/// segmented segments, re-audit C-47).
pub(super) fn apply_segment_focus_or_disabled(
    commands: &mut Commands,
    segment: Entity,
    enabled: bool,
    is_tab_stop: bool,
) {
    if enabled {
        commands
            .entity(segment)
            .insert(TabIndex(if is_tab_stop { 0 } else { -1 }));
    } else {
        commands.entity(segment).insert(InteractionDisabled);
    }
}

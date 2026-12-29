//! Segmented-button group spawn and in-place rebuild.
//!
//! [`spawn_segmented_group`] builds a fresh group under a parent;
//! [`rebuild_segmented_group`] reuses the existing root entity (the
//! dynamic-set path of the `Changed<SegmentedButton>` sync): it despawns
//! the owned children (pill plus segment subtrees) and repopulates the
//! root from the mutated component, preserving the root identity and the
//! clamped selection. Both share [`populate_segmented_group`].

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::prelude::{
    AlignItems, AlignSelf, BackgroundColor, BorderColor, BorderRadius, Color, FlexDirection, Node,
    Overflow, UiRect, Val,
};

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::assets::Md3IconId;
use crate::core::states::Md3Disabled;
use crate::foundations::theme::{LayoutDirection, Md3Theme, ThemeBorderColor};
use crate::foundations::theme_geometry_sync::Md3ThemeGeometryBinding;
use crate::foundations::visual_density::Md3VisualDensity;

use crate::components::actions::buttons::{
    Md3TapTargetSize, resolve_tap_target_size, tap_target_material,
};

use super::segmented::{
    Md3SegmentedButtonState, Md3SegmentedDirection, SEGMENTED_BUTTON_VISUAL_HEIGHT_DP,
    SegmentLayout, SegmentedButton, clamp_segment_selection, debug_assert_unique_segment_values,
    segmented_content_shift_dp, segmented_segment_width,
};
use super::segmented_spawn::{on_segmented_button_activate, spawn_segment};
use super::segmented_style::{Md3ExpandedInsets, Md3SegmentedStyle};

/// Spawn-time snapshot of the layout-affecting [`SegmentedButton`] fields.
///
/// The `Changed` sync compares the live component against this snapshot:
/// a mismatch (host mutated `expanded`, `expanded_insets`, `direction`,
/// `tap_target_size`, `style`, `mode`, `show_checkmark`, or
/// `selected_icon`) means the painted subtree no longer matches the spec
/// and the group must be rebuilt under the same root.
///
/// Selection-only and segment-list mutations are detected separately
/// (segment list by comparing
/// [`Md3Segment`](super::segmented::Md3Segment) seeds against the spawned
/// items, selection by the fast-path repaint).
#[derive(Component, Debug, Clone, PartialEq)]
pub(crate) struct Md3SegmentedGroupSnapshot {
    pub(crate) mode: Md3SegmentedButtonState,
    pub(crate) expanded: bool,
    pub(crate) expanded_insets: Option<Md3ExpandedInsets>,
    pub(crate) direction: Md3SegmentedDirection,
    pub(crate) tap_target_size: Option<Md3TapTargetSize>,
    pub(crate) style: Md3SegmentedStyle,
    pub(crate) show_checkmark: bool,
    pub(crate) selected_icon: Option<Md3IconId>,
    /// Effective theme density at spawn (WP-29-1/B18 runtime density sync).
    pub(crate) visual_density: Md3VisualDensity,
    /// Effective resolved tap-target policy at spawn (WP-29-1/B18).
    pub(crate) resolved_tap_target: Md3TapTargetSize,
    /// Effective theme reading direction at spawn (WP-30-1/B18 runtime RTL).
    pub(crate) theme_direction: LayoutDirection,
    /// Effective theme text scale at spawn (WP-30-1/B18 runtime text-scale
    /// padding/label rebuild).
    pub(crate) text_scale: f32,
    /// Whether the runtime theme geometry baseline was adopted (the
    /// builder-theme spawn contract: an explicit builder theme may
    /// diverge from the global resource until the effective theme
    /// actually changes).
    pub(crate) baseline_synced: bool,
}

impl Md3SegmentedGroupSnapshot {
    /// Snapshots the layout-affecting fields of `spec` under `theme`.
    pub(crate) fn from_spec(spec: &SegmentedButton, theme: &Md3Theme) -> Self {
        Self {
            mode: spec.mode,
            expanded: spec.expanded,
            // Sanitised like the layout itself: non-finite/hostile inset
            // values snapshot as their clamped form, so matching cannot
            // diverge forever on `NaN != NaN` and respawn every frame.
            expanded_insets: spec.expanded_insets.map(Md3ExpandedInsets::sanitized),
            direction: spec.direction,
            tap_target_size: spec.tap_target_size,
            style: spec.style,
            show_checkmark: spec.show_checkmark,
            selected_icon: spec.selected_icon.clone(),
            visual_density: theme.visual_density.sanitised(),
            resolved_tap_target: resolve_tap_target_size(theme, spec.tap_target_size),
            theme_direction: theme.direction,
            text_scale: theme.effective_text_scale(),
            baseline_synced: false,
        }
    }

    /// Returns `true` when the snapshot still describes the layout fields
    /// of `spec`.
    pub(crate) fn matches_spec(&self, spec: &SegmentedButton) -> bool {
        self.mode == spec.mode
            && self.expanded == spec.expanded
            && self.expanded_insets == spec.expanded_insets.map(Md3ExpandedInsets::sanitized)
            && self.direction == spec.direction
            && self.tap_target_size == spec.tap_target_size
            && self.style == spec.style
            && self.show_checkmark == spec.show_checkmark
            && self.selected_icon == spec.selected_icon
    }

    /// Returns `true` when the snapshot's theme geometry still matches the
    /// effective `theme` for `spec` (density, tap target, direction, and
    /// text scale all shape the group's layout, WP-30-1/B18).
    pub(crate) fn matches_theme(&self, spec: &SegmentedButton, theme: &Md3Theme) -> bool {
        self.visual_density == theme.visual_density.sanitised()
            && self.resolved_tap_target == resolve_tap_target_size(theme, spec.tap_target_size)
            && self.theme_direction == theme.direction
            && self.text_scale.to_bits() == theme.effective_text_scale().to_bits()
    }

    /// Returns `true` when the snapshot still describes `spec` under
    /// `theme` (including the effective density/tap-target policy).
    pub(crate) fn matches(&self, spec: &SegmentedButton, theme: &Md3Theme) -> bool {
        self.matches_spec(spec) && self.matches_theme(spec, theme)
    }
}

/// Spawns a segmented-button group under `parent` from `spec` (whose
/// `selected` the caller already resolved/clamped and whose `items` are
/// filled in here) and returns the root entity.
pub(super) fn spawn_segmented_group(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    spec: SegmentedButton,
) -> Entity {
    let root = commands
        .spawn((
            Node::default(),
            BackgroundColor(Color::NONE),
            Md3A11yMeta::new(Md3A11yRole::Generic),
            ChildOf(parent),
        ))
        .id();
    populate_segmented_group(commands, root, theme, spec, Vec::new(), false);
    root
}

/// Rebuilds the group under the existing `root`: despawns the owned
/// `old_children` (pill plus stale segment subtrees) and repopulates the
/// root from `spec`, clamping the selection to the new segment count.
/// `old_items` are the stale segment entities whose directional-nav
/// edges the rebuild removes before wiring the new ones.
pub(super) fn rebuild_segmented_group(
    commands: &mut Commands<'_, '_>,
    root: Entity,
    theme: &Md3Theme,
    spec: SegmentedButton,
    old_children: &[Entity],
    old_items: &[Entity],
) {
    for child in old_children {
        commands.entity(*child).despawn();
    }
    populate_segmented_group(commands, root, theme, spec, old_items.to_vec(), true);
}

/// Writes the root node, spawns the pill and every segment, wires the
/// directional edges, and stores the final [`SegmentedButton`] spec plus
/// its layout snapshot on `root`.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of the group, pill, and segment subtree (shared by fresh spawn and dynamic-set rebuild)"
)]
#[allow(
    clippy::too_many_arguments,
    reason = "cohesive spawn of the group, pill, and segment subtree shared by fresh spawn and dynamic-set/theme rebuild"
)]
fn populate_segmented_group(
    commands: &mut Commands<'_, '_>,
    root: Entity,
    theme: &Md3Theme,
    mut spec: SegmentedButton,
    stale_items: Vec<Entity>,
    baseline_synced: bool,
) {
    let mode = spec.mode;
    let group_disabled = spec.disabled;
    let vertical = spec.direction.is_vertical();
    let rtl = theme.direction.is_rtl() && !vertical;
    // `expandedInsets != null` expands (Flutter `segmented_button.dart:701`);
    // the legacy `expanded` flag expands too.
    let expanded = spec.is_effectively_expanded();
    let insets = spec
        .expanded_insets
        .map_or(Md3ExpandedInsets::ZERO, Md3ExpandedInsets::sanitized);
    let shrink_wrap = resolve_tap_target_size(theme, spec.tap_target_size).is_shrink_wrap();
    let visual_height_dp =
        (SEGMENTED_BUTTON_VISUAL_HEIGHT_DP + theme.visual_density.min_size_delta_y_dp()).max(0.0);
    let len = spec.segments.len();
    debug_assert_unique_segment_values(&spec.segments);
    // The selection is preserved but clamped: a dynamic-set removal can
    // invalidate trailing indices, and a single-select group keeps one.
    spec.selected = clamp_segment_selection(&spec.selected, len, mode.is_multi());
    let selected = spec.selected.clone();
    // Fold the clamped selection into the seed flags before measuring:
    // `.selected([..])` sets only `spec.selected`, while the width
    // measurement reserves the leading slot from `segment.selected`.
    // The builder spawn already merged per-segment seeds into
    // `spec.selected`, so the clamped indices are authoritative here
    // (and on rebuilds, where they are the live selection).
    for (index, segment) in spec.segments.iter_mut().enumerate() {
        segment.selected = selected.contains(&index);
    }

    let scheme = theme.color_scheme();
    let segment_width =
        segmented_segment_width(theme, &spec.segments, spec.show_checkmark, spec.style);
    // Wrapped-label content shift like Flutter's clamped child height
    // (`segmented_button.dart:950-971`); only the padded horizontal
    // non-expanded group centres its contents in the fixed tap height.
    let content_shift_dp = if vertical || expanded || shrink_wrap {
        0.0
    } else {
        segmented_content_shift_dp(
            &spec.segments,
            spec.show_checkmark,
            spec.style,
            theme.scaled_sp(spec.style.label_token().style().size_sp),
            theme.effective_text_scale(),
            segment_width,
            visual_height_dp,
        )
    };
    // Flutter paints one outline around the whole segmented button and one
    // divider between neighbouring segments, never a border per segment
    // (`segmented_button.dart` › `_SegmentedButtonRenderWidget.paint`).
    // The group outline is `outline` (or the style override) when enabled
    // and `onSurface` at 12 % when the whole group is disabled
    // (`_SegmentedButtonDefaultsM3.side`).
    let group_border = spec.style.group_border(&scheme, group_disabled);

    // The intrinsic group width is the segment sum plus the 1 dp outline
    // on each side: Flutter's total box includes the painted border
    // around the laid-out segments (`segmented_button.dart` ›
    // `_RenderSegmentedButton.paint` deflates the border rect for the
    // children), so the root takes that width explicitly and insets the
    // segments by the 1 dp the outline occupies.
    let group_width_dp = f32::mul_add(segment_width, crate::usize_to_f32(len), 2.0);
    // The group box: horizontal groups own the 48 dp tap target with the
    // painted 40 dp pill centred inside (Flutter's
    // `tapTargetVerticalPadding`, `segmented_button.dart`); vertical
    // groups stack their 48 dp segments and size to them. An expanded
    // group takes the parent's size on the main axis — `Percent(100)` on
    // that axis plus `align_self: Stretch` on the cross axis, which fills
    // both row and column parents without growing the definite cross size
    // (a root `flex_grow` would inflate the height inside a column) — and
    // the segments divide that size equally
    // (`_calculateHorizontalChildSize` / `_calculateVerticalChildSize` with
    // `_isExpanded`, `segmented_button.dart:950-970`). The root height of
    // a horizontal group grows by the vertical insets so the 48 dp tap
    // target keeps its size inside the padding.
    let (flex_direction, group_width, group_height, group_padding) = if vertical {
        (
            FlexDirection::Column,
            if expanded {
                Val::Percent(100.0)
            } else {
                Val::Px(insets.horizontal_dp.mul_add(2.0, segment_width + 2.0))
            },
            if expanded {
                Val::Percent(100.0)
            } else {
                Val::Auto
            },
            insets.root_padding(true),
        )
    } else {
        let tap_height_dp = if shrink_wrap {
            visual_height_dp
        } else {
            visual_height_dp + 8.0
        };
        (
            if rtl {
                FlexDirection::RowReverse
            } else {
                FlexDirection::Row
            },
            if expanded {
                Val::Percent(100.0)
            } else {
                Val::Px(group_width_dp)
            },
            Val::Px(insets.vertical_dp.mul_add(2.0, tap_height_dp)),
            insets.root_padding(false),
        )
    };
    // The group sizes to its segments unless expanded; without
    // `align_self: Start` a stretch-aligned column would stretch the
    // whole bar to the available width (M3 sizes segmented buttons to
    // their content). Expanded groups deliberately stretch to fill.
    let align_self = if expanded {
        AlignSelf::Stretch
    } else {
        AlignSelf::Start
    };
    commands.entity(root).insert((
        Node {
            flex_direction,
            align_items: AlignItems::Center,
            column_gap: Val::Px(0.0),
            row_gap: Val::Px(0.0),
            width: group_width,
            // Flutter clamps the uniform child width to
            // `constraints.maxWidth / childCount` in a narrower parent
            // (`segmented_button.dart:962`): a definite parent width caps
            // the group at its content width here and the shrinking
            // segments divide the capped width equally (their labels wrap
            // inside instead of overflowing). An indefinite parent width
            // leaves the percentage unresolved and the group keeps its
            // measured width.
            max_width: if vertical || expanded {
                Val::Auto
            } else {
                Val::Percent(100.0)
            },
            padding: group_padding,
            height: group_height,
            overflow: Overflow::visible(),
            align_self,
            ..Node::default()
        },
        BackgroundColor(Color::NONE),
        Md3A11yMeta::new(Md3A11yRole::Generic),
    ));

    // The one outlined pill behind the segment surfaces. Horizontal
    // groups centre the 40 dp pill in the 48 dp tap target (4 dp above
    // and below); expanded groups stretch it over the parent-sized box
    // minus the expansion insets; vertical groups span the stacked
    // segments. Flutter paints the single group outline over the segment
    // surfaces (`segmented_button.dart` › `_SegmentedButtonRenderWidget.paint`).
    let pill_top_dp = if shrink_wrap { 0.0 } else { 4.0 };
    let (pill_left, pill_right, pill_top, pill_bottom, pill_width, pill_height) = if vertical {
        if expanded {
            (
                Val::Px(insets.horizontal_dp),
                Val::Px(insets.horizontal_dp),
                Val::Px(insets.vertical_dp),
                Val::Px(insets.vertical_dp),
                Val::Auto,
                Val::Auto,
            )
        } else {
            (
                Val::Px(insets.horizontal_dp),
                Val::Auto,
                Val::Px(insets.vertical_dp),
                Val::Auto,
                Val::Px(segment_width + 2.0),
                Val::Percent(100.0),
            )
        }
    } else if expanded {
        (
            Val::Px(insets.horizontal_dp),
            Val::Px(insets.horizontal_dp),
            Val::Px(pill_top_dp + insets.vertical_dp),
            Val::Auto,
            Val::Auto,
            Val::Px(visual_height_dp),
        )
    } else {
        // The pill stretches between the horizontal insets instead of
        // carrying the measured group width, so a parent-capped group
        // (see the root's `max_width`) keeps its outline inside the
        // capped segments.
        (
            Val::Px(insets.horizontal_dp),
            Val::Px(insets.horizontal_dp),
            Val::Px(pill_top_dp + insets.vertical_dp),
            Val::Auto,
            Val::Auto,
            Val::Px(visual_height_dp),
        )
    };
    let pill = commands
        .spawn((
            Node {
                position_type: bevy::ui::PositionType::Absolute,
                left: pill_left,
                right: pill_right,
                top: pill_top,
                bottom: pill_bottom,
                width: pill_width,
                height: pill_height,
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(visual_height_dp * 0.5)),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            BorderColor::all(group_border),
            bevy::picking::Pickable::IGNORE,
            ChildOf(root),
        ))
        .id();
    if !group_disabled && !spec.style.has_explicit_border() {
        commands.entity(pill).insert(ThemeBorderColor::new(
            crate::foundations::color::SemanticToken::Outline,
        ));
    }

    let mut items = Vec::with_capacity(len);
    let effective_disabled: Vec<bool> = spec
        .segments
        .iter()
        .map(|segment| group_disabled || segment.disabled)
        .collect();
    for (index, segment) in spec.segments.iter().enumerate() {
        let is_selected = selected.contains(&index);
        // A divider is enabled when either neighbouring segment is
        // (`segmented_button.dart:1119-1121` `_RenderSegmentedButton`).
        let divider_enabled =
            index > 0 && (!effective_disabled[index - 1] || !effective_disabled[index]);
        let trailing_divider_enabled =
            index + 1 < len && (!effective_disabled[index] || !effective_disabled[index + 1]);
        let item = spawn_segment(
            commands,
            root,
            theme,
            index,
            len,
            segment_width,
            segment,
            is_selected,
            group_disabled,
            spec.show_checkmark,
            spec.selected_icon.as_ref(),
            SegmentLayout {
                vertical,
                expanded,
                divider_enabled,
                trailing_divider_enabled,
                shrink_wrap,
                visual_height_dp,
                rtl,
                mutually_exclusive: !mode.is_multi(),
                style: spec.style,
                content_shift_dp,
            },
        );
        commands.entity(item).observe(on_segmented_button_activate);
        if let Some(tooltip) = &segment.tooltip {
            crate::components::actions::buttons::attach_action_tooltip(
                commands, item, tooltip, theme,
            );
        }
        items.push(item);
    }

    // Deterministic arrow-key edges between neighbouring segments
    // (`segmented_button.dart:610-625` TextButtons in a directional
    // traversal scope), mirrored in RTL; manual edges take precedence
    // over the targets' automatic geometric navigation. A rebuild first
    // drops the stale items' edges so no dead entity stays routable.
    {
        let edge_items = items.clone();
        commands.queue(move |world: &mut bevy::ecs::world::World| {
            if let Some(mut map) =
                world.get_resource_mut::<bevy::input_focus::directional_navigation::DirectionalNavigationMap>()
            {
                for stale in &stale_items {
                    map.remove(*stale);
                }
                for pair in edge_items.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    let (forward, back) = if vertical {
                        (
                            bevy::math::CompassOctant::South,
                            bevy::math::CompassOctant::North,
                        )
                    } else if rtl {
                        (
                            bevy::math::CompassOctant::West,
                            bevy::math::CompassOctant::East,
                        )
                    } else {
                        (
                            bevy::math::CompassOctant::East,
                            bevy::math::CompassOctant::West,
                        )
                    };
                    map.add_edge(a, b, forward);
                    map.add_edge(b, a, back);
                }
            }
        });
    }

    // WP-29-1/B18: stamp the runtime theme geometry binding on the group
    // root so density/tap-target changes are tracked by the shared theme
    // geometry sync (the group rebuild refreshes the binding together
    // with the full segmented layout).
    let px_or_zero = |value: Val| match value {
        Val::Px(px) => px.max(0.0),
        _ => 0.0,
    };
    let base_width =
        (px_or_zero(group_width) - theme.visual_density.min_size_delta_x_dp()).max(0.0);
    let base_height = (visual_height_dp - theme.visual_density.min_size_delta_y_dp()).max(0.0);
    let base_padding = [
        px_or_zero(group_padding.left),
        px_or_zero(group_padding.top),
        px_or_zero(group_padding.right),
        px_or_zero(group_padding.bottom),
    ];
    let resolved_tap = tap_target_material(resolve_tap_target_size(theme, spec.tap_target_size));
    let mut geometry_binding = Md3ThemeGeometryBinding::new(base_width, base_height, base_padding)
        .with_applied_geometry(theme.visual_density.sanitised(), resolved_tap)
        .adopting_baseline_on_first_sync();
    geometry_binding.tap_target_size = spec.tap_target_size.map(tap_target_material);
    let mut snapshot = Md3SegmentedGroupSnapshot::from_spec(&spec, theme);
    // A rebuild was spawned from the already-resolved effective theme, so
    // its snapshot is immediately a valid baseline (WP-30-1/B18: consecutive
    // runtime theme changes must not be swallowed by first-sync adoption).
    snapshot.baseline_synced = baseline_synced;
    spec.items = items;
    commands
        .entity(root)
        .insert((spec, snapshot, geometry_binding));
    if group_disabled {
        commands.entity(root).insert(Md3Disabled);
    } else {
        commands.entity(root).remove::<Md3Disabled>();
    }
}

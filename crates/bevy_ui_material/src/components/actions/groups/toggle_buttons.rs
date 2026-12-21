//! Flutter `ToggleButtons` state, builder, and group spawn.
//!
//! Flutter's `ToggleButtons` (`toggle_buttons.dart`) is a stateless,
//! host-driven row or column of toggle cells: the host owns the
//! selection list and `onPressed(index)` rewrites it however it wants
//! (`toggle_buttons.dart:74-174`). This crate's ECS convention instead
//! stores the selection on the [`ToggleButtons`] root component and
//! rewrites it from the cell `Activate` observer, so hosts read or
//! mutate the component directly and react through the `Md3Toggled`
//! and `Md3MultiSelectionChanged` events. Neither event fires for
//! programmatic component mutations (the `Changed` sync owns repaint
//! only), mirroring the segmented-button observer/sync split.
//!
//! Paint defaults (Flutter `toggle_buttons.dart`):
//!
//! * selected fill `primary` at 12 % (`_DefaultFillColor`, lines
//!   927-932), transparent otherwise — and transparent while disabled,
//!   because the `selected` widget state is only added when
//!   `onPressed != null` (lines 738-744);
//! * content `primary` when selected, `onSurface` at 87 % when
//!   unselected, and `onSurface` at 38 % when disabled (lines
//!   746-757);
//! * overlay `primary`/`onSurface` at hovered 4 %, focused 12 %,
//!   pressed 16 % (`_ToggleButtonDefaultOverlay`, lines 958-980);
//! * border `onSurface` at 12 % in every state (lines 596-619,
//!   630-653, 672-695 — all three border colours default to the same
//!   value), radius `0`, padding `0` in Flutter (lines 501, 809) —
//!   this crate pads horizontal cells by 8 dp per main-axis side so
//!   neighbouring content does not touch across the dividers (audit
//!   A09-1, see `toggle_buttons_spawn`);
//! * `bodyMedium` text (lines 758-759) and 24 dp icons (line 793);
//! * a 48 dp minimum per cell (`Size.square(kMinInteractiveDimension)`,
//!   lines 761-763), or the host `constraints` smallest size, with the
//!   padded tap target extending only across the layout axis
//!   (horizontal: minimum height 48 dp; vertical: minimum width
//!   48 dp, lines 765-775);
//! * `checked` semantics per cell, never `selected` (lines 835-841).

use bevy::color::Alpha;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::prelude::{
    AlignItems, AlignSelf, BackgroundColor, BorderColor, BorderRadius, Color, FlexDirection, Node,
    Overflow, UiRect, Val,
};
use bevy_ui_foundation::MouseCursor;

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::assets::Md3IconId;
use crate::core::states::Md3Disabled;
use crate::foundations::state_layer::DISABLED_CONTAINER_OPACITY;
use crate::foundations::theme::Md3Theme;

use crate::components::actions::buttons::{
    MIN_ACTION_TARGET_DP, Md3TapTargetSize, ensure_action_sync_runtime, resolve_tap_target_size,
};

use super::toggle_buttons_spawn::{on_toggle_buttons_activate, spawn_toggle_cell};

/// Edge length of a toggle-cell icon in logical pixels.
///
/// Flutter fixes `iconSize: 24.0` for every toggle cell
/// (`toggle_buttons.dart:793`).
pub(super) const TOGGLE_BUTTON_ICON_DP: f32 = 24.0;

/// Hovered overlay opacity of a toggle cell (Flutter `0.04`,
/// `toggle_buttons.dart:964,974`).
pub(super) const TOGGLE_BUTTON_HOVER_ALPHA: f32 = 0.04;

/// Focused overlay opacity of a toggle cell (Flutter `0.12`,
/// `toggle_buttons.dart:967,977`).
pub(super) const TOGGLE_BUTTON_FOCUS_ALPHA: f32 = 0.12;

/// Pressed overlay opacity of a toggle cell (Flutter `0.16`,
/// `toggle_buttons.dart:961,971`).
pub(super) const TOGGLE_BUTTON_PRESSED_ALPHA: f32 = 0.16;

/// Content opacity of an unselected enabled cell (Flutter
/// `onSurface.withOpacity(0.87)`, `toggle_buttons.dart:751`).
pub(super) const TOGGLE_BUTTON_UNSELECTED_CONTENT_ALPHA: f32 = 0.87;

/// Selected fill opacity (Flutter `primary.withOpacity(0.12)`,
/// `toggle_buttons.dart:929`).
pub(super) const TOGGLE_BUTTON_SELECTED_FILL_ALPHA: f32 = 0.12;

/// Per-cell layout inputs shared by the group spawn.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "internal spawn options mirror the independent group properties"
)]
pub(super) struct ToggleLayout {
    /// Whether cells stack vertically (`Axis.vertical`).
    pub vertical: bool,
    /// Whether the vertical axis runs bottom-to-top
    /// (`VerticalDirection.up`, `toggle_buttons.dart:845-853`).
    pub vertical_direction_reversed: bool,
    /// Whether the horizontal axis runs right-to-left.
    pub rtl: bool,
    /// Whether the padded tap target floors the cross axis at 48 dp.
    pub padded: bool,
    /// Sanitised per-cell painted minimum size (`[width, height]`).
    pub constraints_min_dp: [f32; 2],
    /// Explicit widget tap-target override; `None` follows the theme at
    /// runtime through the stamped geometry binding (WP-29-1/B18).
    pub tap_target_size: Option<Md3TapTargetSize>,
    /// Resolved component-theme snapshot (WP-24-6/B02).
    pub theme: crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
    /// Explicit cell mouse cursor (`ToggleButtons.mouseCursor`).
    pub mouse_cursor: Option<MouseCursor>,
}

/// Sanitises a per-cell minimum size: finite values clamp at `0`,
/// non-finite values fall back to Flutter's 48 dp default
/// (`toggle_buttons.dart:762`).
pub(super) fn sanitise_constraints_min(constraints_min_dp: [f32; 2]) -> [f32; 2] {
    constraints_min_dp.map(|value| {
        if value.is_finite() {
            value.max(0.0)
        } else {
            MIN_ACTION_TARGET_DP
        }
    })
}

/// Configuration of one toggle cell (`children[index]` in Flutter).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Md3ToggleButtonItem {
    /// Visible label.
    pub label: Option<String>,
    /// Leading icon.
    pub icon: Option<Md3IconId>,
    /// Initial selected state (`isSelected[index]`).
    pub selected: bool,
    /// Whether this cell ignores activation.
    pub disabled: bool,
    /// Hover/long-press tooltip.
    pub tooltip: Option<String>,
}

/// One spawned toggle cell of a [`ToggleButtons`] group.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3ToggleButtonCell {
    /// Zero-based index inside the group.
    pub index: usize,
    /// Visible label.
    pub label: Option<String>,
    /// Leading icon.
    pub icon: Option<Md3IconId>,
    /// Current selected state.
    pub selected: bool,
    /// Per-cell disabled seed (the group flag lives on
    /// [`ToggleButtons::disabled`]; effective disabled is either).
    pub disabled: bool,
    /// The painted inner surface entity.
    pub surface: Entity,
    /// Optional label text child.
    pub label_entity: Option<Entity>,
    /// Optional leading icon child.
    pub icon_entity: Option<Entity>,
}

/// A row or column of toggle buttons (Flutter `ToggleButtons`).
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public component mirrors Flutter's independent ToggleButtons parameters (allowMultipleSelection/direction/verticalDirection/onPressed-null)"
)]
pub struct ToggleButtons {
    /// Selected indices in ascending order.
    pub selected: Vec<usize>,
    /// Whether cells toggle independently (`true`, the Flutter
    /// examples' convention) or activating a cell selects only that
    /// cell and re-tapping it clears the selection (`false`, the
    /// crate's ECS convention for single-select groups; Flutter
    /// itself is stateless and host-driven).
    pub allow_multiple_selection: bool,
    /// Whether cells stack vertically (`Axis.vertical`).
    pub vertical: bool,
    /// Whether the vertical axis runs bottom-to-top
    /// (`VerticalDirection.up`); ignored on the horizontal axis.
    pub vertical_direction_reversed: bool,
    /// Tap-target footprint mode (`MaterialTapTargetSize`); `None`
    /// resolves against the theme at spawn
    /// (`toggle_buttons.dart:765`).
    pub tap_target_size: Option<Md3TapTargetSize>,
    /// Per-cell painted minimum size `[width, height]` in logical
    /// pixels (Flutter `constraints.smallest`, default 48×48
    /// `toggle_buttons.dart:762`).
    pub constraints_min_dp: [f32; 2],
    /// Spawned cell entities in declaration order.
    pub items: Vec<Entity>,
    /// Whether every cell ignores activation (Flutter
    /// `onPressed == null`, `toggle_buttons.dart:740`).
    pub disabled: bool,
    /// Whether the outer frame and cell dividers paint
    /// (`ToggleButtons.renderBorder`, `toggle_buttons.dart:233`);
    /// `None` resolves against the theme snapshot (`true` default).
    pub render_border: Option<bool>,
    /// Resolved component-theme snapshot (WP-24-6/B02): the
    /// builder's `theme_data(…)` clone filled from
    /// `Md3Theme.toggle_buttons_theme` at spawn. The selection
    /// repaint reads it, so mutating it repaints colours/tints;
    /// geometry slots (border width/radius, constraints) are
    /// spawn-time snapshots like every other action geometry.
    pub theme_data: crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
    /// Explicit cell mouse cursor (`ToggleButtons.mouseCursor`,
    /// `toggle_buttons.dart:275,813`); unset keeps the adaptive clickable
    /// default.
    pub mouse_cursor: Option<MouseCursor>,
}

/// Fluent builder for [`ToggleButtons`].
#[derive(Debug, Clone, PartialEq)]
pub struct Md3ToggleButtons {
    /// The component produced by the builder.
    pub spec: ToggleButtons,
    entries: Vec<Md3ToggleButtonItem>,
    selected_overrides: Vec<(usize, bool)>,
    theme_data: Option<crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData>,
}

impl Md3ToggleButtons {
    /// Starts an empty toggle-button group with independent cells.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            spec: ToggleButtons {
                selected: Vec::new(),
                allow_multiple_selection: true,
                vertical: false,
                vertical_direction_reversed: false,
                tap_target_size: None,
                constraints_min_dp: [MIN_ACTION_TARGET_DP, MIN_ACTION_TARGET_DP],
                items: Vec::new(),
                disabled: false,
                render_border: None,
                mouse_cursor: None,
                theme_data:
                    crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData {
                        text_style: None,
                        constraints_min_dp: None,
                        color: None,
                        selected_color: None,
                        disabled_color: None,
                        fill_color: None,
                        focus_color: None,
                        highlight_color: None,
                        splash_color: None,
                        hover_color: None,
                        border_color: None,
                        selected_border_color: None,
                        disabled_border_color: None,
                        border_width_dp: None,
                        border_radius_dp: None,
                        render_border: None,
                    },
            },
            entries: Vec::new(),
            selected_overrides: Vec::new(),
            theme_data: None,
        }
    }

    /// Adds a text-only cell.
    #[must_use]
    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.entries.push(Md3ToggleButtonItem {
            label: Some(label.into()),
            ..Md3ToggleButtonItem::default()
        });
        self
    }

    /// Adds a cell with a leading icon and a label.
    #[must_use]
    pub fn item_icon(mut self, icon: Md3IconId, label: impl Into<String>) -> Self {
        self.entries.push(Md3ToggleButtonItem {
            label: Some(label.into()),
            icon: Some(icon),
            ..Md3ToggleButtonItem::default()
        });
        self
    }

    /// Adds an icon-only cell.
    #[must_use]
    pub fn item_icon_only(mut self, icon: Md3IconId) -> Self {
        self.entries.push(Md3ToggleButtonItem {
            icon: Some(icon),
            ..Md3ToggleButtonItem::default()
        });
        self
    }

    /// Adds a fully specified cell.
    #[must_use]
    pub fn entry(mut self, entry: Md3ToggleButtonItem) -> Self {
        self.entries.push(entry);
        self
    }

    /// Marks the most recently added cell as selected.
    #[must_use]
    pub fn item_selected(mut self, selected: bool) -> Self {
        if let Some(entry) = self.entries.last_mut() {
            entry.selected = selected;
        }
        self
    }

    /// Marks the most recently added cell as disabled.
    #[must_use]
    pub fn item_disabled(mut self, disabled: bool) -> Self {
        if let Some(entry) = self.entries.last_mut() {
            entry.disabled = disabled;
        }
        self
    }

    /// Sets the hover/long-press tooltip of the most recently added cell.
    #[must_use]
    pub fn item_tooltip(mut self, tooltip: impl Into<String>) -> Self {
        if let Some(entry) = self.entries.last_mut() {
            entry.tooltip = Some(tooltip.into());
        }
        self
    }

    /// Sets the initial selected state of the cell at `index`.
    ///
    /// Works whether placed before or after the cell is added; at
    /// spawn the overrides win over each entry's own `selected` flag
    /// in call order.
    #[must_use]
    pub fn selected(mut self, index: usize, selected: bool) -> Self {
        self.selected_overrides.push((index, selected));
        self
    }

    /// Sets whether cells toggle independently (`true`) or the group
    /// behaves as a single-select group (`false`).
    #[must_use]
    pub const fn allow_multiple_selection(mut self, allow: bool) -> Self {
        self.spec.allow_multiple_selection = allow;
        self
    }

    /// Stacks the cells vertically (`Axis.vertical`).
    #[must_use]
    pub const fn vertical(mut self, vertical: bool) -> Self {
        self.spec.vertical = vertical;
        self
    }

    /// Reverses the vertical axis (`VerticalDirection.up`): the first
    /// cell paints at the bottom. Ignored on the horizontal axis.
    #[must_use]
    pub const fn vertical_direction_reversed(mut self, reversed: bool) -> Self {
        self.spec.vertical_direction_reversed = reversed;
        self
    }

    /// Sets the per-cell painted minimum size `[width, height]`
    /// (Flutter `constraints`, `toggle_buttons.dart:761-763`).
    #[must_use]
    pub const fn constraints_min(mut self, width: f32, height: f32) -> Self {
        self.spec.constraints_min_dp = [width, height];
        self
    }

    /// Sets the tap-target footprint mode (`MaterialTapTargetSize`);
    /// padded floors the cross axis of every cell at 48 dp
    /// (`toggle_buttons.dart:765-775`).
    #[must_use]
    pub const fn tap_target_size(mut self, tap_target_size: Md3TapTargetSize) -> Self {
        self.spec.tap_target_size = Some(tap_target_size);
        self
    }

    /// Sets the disabled state for the whole group.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.spec.disabled = disabled;
        self
    }

    /// Sets whether the outer frame and cell dividers paint
    /// (`ToggleButtons.renderBorder`, `toggle_buttons.dart:233`).
    #[must_use]
    pub const fn render_border(mut self, render_border: bool) -> Self {
        self.spec.render_border = Some(render_border);
        self
    }

    /// Sets the explicit mouse cursor of every cell
    /// (`ToggleButtons.mouseCursor`, `toggle_buttons.dart:275,813`);
    /// unset keeps the adaptive clickable default.
    #[must_use]
    pub const fn mouse_cursor(mut self, cursor: MouseCursor) -> Self {
        self.spec.mouse_cursor = Some(cursor);
        self
    }

    /// Sets the toggle-buttons component-theme overrides
    /// (`ToggleButtonsThemeData`, WP-24-6/B02) resolved under the
    /// builder's own parameters and over
    /// `Md3Theme.toggle_buttons_theme` (`widget > builder theme >
    /// Md3Theme field > M3 defaults`, `toggle_buttons.dart:743-759`).
    #[must_use]
    pub const fn theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_buttons::Md3ToggleButtonsThemeData,
    ) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Spawns the toggle-button group under `parent` and returns the
    /// group root.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the group root, cells, and navigation edges"
    )]
    pub fn spawn(
        self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        let group_disabled = self.spec.disabled;
        let vertical = self.spec.vertical;
        let reversed = self.spec.vertical_direction_reversed;
        let rtl = theme.direction.is_rtl() && !vertical;
        let padded = !resolve_tap_target_size(theme, self.spec.tap_target_size).is_shrink_wrap();
        // WP-24-6/B02: builder theme over the `Md3Theme` field; the
        // resolved snapshot lands on the component below. The
        // constraints minimum fills only when the builder kept its
        // 48 dp default (Flutter `constraints ?? theme.constraints`,
        // `toggle_buttons.dart:760-763` — there is no explicitness
        // tracking for an explicitly-set default).
        let mut effective_theme = self
            .theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.toggle_buttons_theme.as_ref());
        let render_border = self
            .spec
            .render_border
            .or(effective_theme.render_border)
            .unwrap_or(true);
        effective_theme.render_border = Some(render_border);
        let constraints_min_dp = sanitise_constraints_min(self.spec.constraints_min_dp);
        let constraints_min_dp =
            if constraints_min_dp.map(f32::to_bits) == [MIN_ACTION_TARGET_DP.to_bits(); 2] {
                effective_theme
                    .constraints_min_dp
                    .map_or(constraints_min_dp, sanitise_constraints_min)
            } else {
                constraints_min_dp
            };
        let allow_multiple = self.spec.allow_multiple_selection;
        let len = self.entries.len();
        ensure_action_sync_runtime(commands);

        // Initial selection: entry flags first, then the builder's
        // index overrides in call order.
        let mut selected: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.selected)
            .map(|(index, _)| index)
            .collect();
        for (index, on) in &self.selected_overrides {
            if *on {
                if !selected.contains(index) {
                    selected.push(*index);
                }
            } else if let Some(position) = selected.iter().position(|entry| entry == index) {
                selected.remove(position);
            }
        }
        selected.retain(|index| *index < len);
        selected.sort_unstable();
        selected.dedup();
        if !allow_multiple {
            selected.truncate(1);
        }

        let scheme = theme.color_scheme();
        // Every border side — outer frame and dividers — defaults to
        // `onSurface` at 12 % (`toggle_buttons.dart:596-619,630-653,
        // 672-695`); the theme's border/disabled-border colours and
        // width/radius fill under the widget defaults (WP-24-6). The
        // frame paints one colour for all edges (the crate's divider
        // simplification): the enabled border colour, or the
        // disabled one for a disabled group.
        let border_width_dp = effective_theme
            .border_width_dp
            .filter(|width| width.is_finite() && *width >= 0.0)
            .unwrap_or(1.0);
        let border_radius_dp = effective_theme
            .border_radius_dp
            .filter(|radius| radius.is_finite() && *radius >= 0.0)
            .unwrap_or(0.0);
        let border_color = (if group_disabled {
            effective_theme.disabled_border_color
        } else {
            effective_theme.border_color
        })
        .unwrap_or_else(|| scheme.on_surface.with_alpha(DISABLED_CONTAINER_OPACITY));
        let flex_direction = if vertical {
            if reversed {
                FlexDirection::ColumnReverse
            } else {
                FlexDirection::Column
            }
        } else if rtl {
            FlexDirection::RowReverse
        } else {
            FlexDirection::Row
        };
        let root = commands
            .spawn((
                Node {
                    flex_direction,
                    align_items: AlignItems::Stretch,
                    justify_content: bevy::prelude::JustifyContent::FlexStart,
                    width: Val::Auto,
                    height: Val::Auto,
                    padding: UiRect::ZERO,
                    border: if render_border {
                        UiRect::all(Val::Px(border_width_dp))
                    } else {
                        UiRect::ZERO
                    },
                    border_radius: if border_radius_dp == 0.0 {
                        BorderRadius::ZERO
                    } else {
                        BorderRadius::all(Val::Px(border_radius_dp))
                    },
                    overflow: Overflow::visible(),
                    // The group sizes to its cells (Flutter's
                    // `IntrinsicHeight`/`IntrinsicWidth` wrappers,
                    // `toggle_buttons.dart:845-862`); without this a
                    // stretch-aligning column parent would widen the
                    // whole group.
                    align_self: AlignSelf::Start,
                    ..Node::default()
                },
                BackgroundColor(Color::NONE),
                BorderColor::all(if render_border {
                    border_color
                } else {
                    Color::NONE
                }),
                Md3A11yMeta::new(Md3A11yRole::Generic),
                ChildOf(parent),
            ))
            .id();

        let layout = ToggleLayout {
            vertical,
            vertical_direction_reversed: reversed,
            rtl,
            padded,
            constraints_min_dp,
            tap_target_size: self.spec.tap_target_size,
            theme: effective_theme,
            mouse_cursor: self.spec.mouse_cursor,
        };
        let mut items = Vec::with_capacity(len);
        for (index, entry) in self.entries.into_iter().enumerate() {
            let is_selected = selected.contains(&index);
            let item = spawn_toggle_cell(
                commands,
                root,
                theme,
                index,
                &entry,
                is_selected,
                group_disabled,
                &layout,
            );
            commands.entity(item).observe(on_toggle_buttons_activate);
            if let Some(tooltip) = &entry.tooltip {
                crate::components::actions::buttons::attach_action_tooltip(
                    commands, item, tooltip, theme,
                );
            }
            items.push(item);
        }

        // Deterministic arrow-key edges between neighbouring cells,
        // mirrored for RTL and for the reversed vertical axis (the
        // next declared cell sits above the current one).
        {
            let edge_items = items.clone();
            commands.queue(move |world: &mut bevy::ecs::world::World| {
                if let Some(mut map) =
                    world.get_resource_mut::<bevy::input_focus::directional_navigation::DirectionalNavigationMap>()
                {
                    for pair in edge_items.windows(2) {
                        let (a, b) = (pair[0], pair[1]);
                        let (forward, back) = if vertical {
                            if reversed {
                                (
                                    bevy::math::CompassOctant::North,
                                    bevy::math::CompassOctant::South,
                                )
                            } else {
                                (
                                    bevy::math::CompassOctant::South,
                                    bevy::math::CompassOctant::North,
                                )
                            }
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

        commands.entity(root).insert(ToggleButtons {
            selected,
            items,
            theme_data: effective_theme,
            ..self.spec
        });
        if group_disabled {
            commands.entity(root).insert(Md3Disabled);
        }
        root
    }
}

impl Default for Md3ToggleButtons {
    /// The default builder: independent cells on the horizontal axis.
    fn default() -> Self {
        Self::new()
    }
}

/// Spawns a toggle-button group of text labels under `parent`.
///
/// Convenience over [`Md3ToggleButtons`] for label-only groups,
/// mirroring `md_segmented_button`.
#[must_use]
pub fn md_toggle_buttons(
    commands: &mut Commands<'_, '_>,
    parent: Entity,
    theme: &Md3Theme,
    labels: impl IntoIterator<Item = String>,
) -> Entity {
    let mut builder = Md3ToggleButtons::new();
    for label in labels {
        builder = builder.item(label);
    }
    builder.spawn(commands, parent, theme)
}

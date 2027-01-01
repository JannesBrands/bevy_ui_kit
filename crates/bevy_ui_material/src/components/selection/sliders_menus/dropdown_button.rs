//! Classic `DropdownButton` (md-inputs WP-8/DD1).
//!
//! Index-based widget (`dropdown.dart:990-1015`): an underlined button
//! trigger showing the selected entry (or hint), opening an
//! [`Md3Menu`] overlay anchored to the trigger. The menu surface,
//! scroll, and item painting stay in the surfaces-owned menu module;
//! this module owns only the trigger, state, and selection wiring.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::menu::Md3Menu;
use super::menu_state::{DROPDOWN_BUTTON_VIEWPORT_MARGIN_DP, Md3MenuItem, Md3MenuState};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::assets::{Md3ButtonIcon, Md3IconId};
use crate::core::events::{Activate, Md3SelectionChanged};
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::shape::ShapeSpec;
use crate::foundations::state_layer::{StateLayerTokens, disabled_color};
use crate::foundations::theme::{Md3Theme, ThemeBorderColor, ThemeTextColor};
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Rot2;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, Justify, TextFont, TextLayout};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, FlexDirection, InteractionDisabled,
    JustifyContent, Node, PositionType, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_foundation::{SemanticsCollapse, SemanticsExpand};

/// Dense trigger/menu-row height in logical pixels (md-inputs
/// WP-8/T23): Flutter's `_kDenseButtonHeight`
/// (`dropdown.dart:37`), applied when `isDense` shrinks the button
/// (`dropdown.dart:1638`).
const DENSE_BUTTON_HEIGHT_DP: f32 = 24.0;

/// Emitted when an entry of a [`Md3DropdownButton`] is selected.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct Md3DropdownButtonSelected {
    /// The dropdown button root.
    pub entity: Entity,
    /// Index of the chosen entry.
    pub index: usize,
    /// Label of the chosen entry.
    pub text: String,
    /// Committed value of the chosen entry (md-inputs WP-26-9/MAT-17;
    /// Flutter's `DropdownMenuItem.value`). Defaults to [`Self::text`]
    /// for label-only entries.
    pub value: String,
}

/// One typed dropdown-button entry (md-inputs WP-26-9/MAT-17).
///
/// Flutter's `DropdownMenuItem<T>` carries a value distinct from the
/// displayed child (`dropdown.dart:1158`); the Bevy equivalent keeps
/// the host value as a `String` next to the label (full `<T>`
/// generics stay rejected, md-inputs F06) plus a per-entry disabled
/// flag. The value defaults to the label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md3DropdownButtonItem {
    /// Visible label shown in the menu and (unless a selected-item
    /// formatter is set) on the trigger.
    pub label: String,
    /// Host value committed on selection; defaults to the label.
    pub value: String,
    /// Whether this entry ignores activation.
    pub disabled: bool,
}

impl Md3DropdownButtonItem {
    /// Creates an enabled entry whose value is its label.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            value: label.clone(),
            label,
            disabled: false,
        }
    }

    /// Creates an entry with a value distinct from its label.
    #[must_use]
    pub fn with_value(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            disabled: false,
        }
    }

    /// Disables this entry (Flutter `DropdownMenuItem.enabled = false`).
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
}

/// Horizontal alignment of the selected entry / hint inside the
/// trigger (WP-27-1/MAT-17; Flutter `alignment`).
///
/// The vertical component stays the trigger's centred cross axis,
/// this slot carries the direction-aware horizontal component
/// (`centerStart` / `center` / `centerEnd`,
/// `dropdown.dart:1014,1309-1312`) onto the label's text
/// justification.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3DropdownButtonAlignment {
    /// Leading edge (`AlignmentDirectional.centerStart`, the Flutter
    /// default): left in LTR, right in RTL.
    #[default]
    Start,
    /// Centred (`AlignmentDirectional.center`).
    Center,
    /// Trailing edge (`AlignmentDirectional.centerEnd`).
    End,
}

impl Md3DropdownButtonAlignment {
    /// Returns the physical text justification of the trigger label
    /// for this alignment under `rtl`.
    #[must_use]
    pub const fn text_justify(self, rtl: bool) -> Justify {
        match (self, rtl) {
            (Self::Center, _) => Justify::Center,
            (Self::Start, false) | (Self::End, true) => Justify::Left,
            (Self::Start, true) | (Self::End, false) => Justify::Right,
        }
    }
}

/// Runtime state of a classic dropdown button.
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity state; flags mirror independent DropdownButton properties (open/disabled/dense/underline)"
)]
#[allow(
    unpredictable_function_pointer_comparisons,
    reason = "the state equality includes the host display formatter's identity, like other fn-pointer builder fields in this crate"
)]
pub struct Md3DropdownButtonState {
    /// Entry labels in menu order.
    pub items: Vec<String>,
    /// Selected entry index, if any.
    pub selected_index: Option<usize>,
    /// Whether the attached menu is open.
    pub open: bool,
    /// Whether the trigger ignores activation.
    pub disabled: bool,
    /// The attached menu surface.
    pub menu: Entity,
    /// The trigger button entity (crate-internal focus return target).
    pub(crate) trigger: Entity,
    /// Item height in logical pixels, or `None` for content-sized
    /// rows/trigger (md-inputs WP-8/T23; Flutter `itemHeight == null`,
    /// `dropdown.dart:1231-1242`). The default is `Some(48.0)`.
    pub item_height: Option<f32>,
    /// Whether the dense layout applies (md-inputs WP-8/T23; Flutter
    /// `isDense`, `dropdown.dart:1004,1216-1222`).
    pub is_dense: bool,
    /// Host value per entry, parallel to [`Self::items`] (WP-26-9/
    /// MAT-17; defaults to the label).
    pub values: Vec<String>,
    /// Per-entry disabled flags, parallel to [`Self::items`].
    pub item_disabled: Vec<bool>,
    /// Menu elevation in dp (WP-26-9/MAT-17; Flutter `elevation`,
    /// default 8, `dropdown.dart:1001`).
    pub elevation_dp: f32,
    /// Free menu fill colour (`dropdownColor`, `dropdown.dart:1285`),
    /// or `None` for the menu theme surface.
    pub dropdown_color: Option<Color>,
    /// Explicit menu height cap (`menuMaxHeight`), or `None` for the
    /// viewport-derived clamp.
    pub menu_max_height: Option<f32>,
    /// Menu corner radius in dp (`borderRadius`), or `None` for the
    /// menu default shape.
    pub border_radius_dp: Option<f32>,
    /// Tap feedback gate (`enableFeedback`); `None` (the default)
    /// keeps platform feedback enabled.
    pub enable_feedback: Option<bool>,
    /// Whether the trigger underline paints (WP-26-9/MAT-17).
    pub show_underline: bool,
    /// Free underline colour, or `None` for the outline-variant role.
    pub underline_color: Option<Color>,
    /// Underline thickness in dp (Flutter's default 1 dp bottom
    /// border, `dropdown.dart:1188-1193`).
    pub underline_height_dp: f32,
    /// Selected-entry display formatter (`selectedItemBuilder`
    /// text equivalent), applied to the trigger label on write-back.
    pub selected_item_formatter: Option<fn(usize, &str) -> String>,
    /// Horizontal alignment of the trigger label (WP-27-1/MAT-17;
    /// Flutter `alignment`).
    pub alignment: Md3DropdownButtonAlignment,
    /// Custom icon slot entity replacing the default caret
    /// (WP-27-1/MAT-17; Flutter `icon`, `dropdown.dart:1193`), or
    /// `None` for the built-in caret.
    pub icon: Option<Entity>,
    /// Custom underline slot entity replacing the trigger's bottom
    /// border (WP-27-1/MAT-17; Flutter `underline`,
    /// `dropdown.dart:1188`), or `None` for the border underline.
    pub underline: Option<Entity>,
    /// Trigger label entity (crate-internal repaint target for the
    /// disabled label tint on theme changes).
    pub(crate) label: Entity,
}

impl Md3DropdownButtonState {
    /// Returns the committed value of entry `index` (its label when
    /// no distinct value was stored).
    #[must_use]
    pub fn value_of(&self, index: usize) -> Option<&str> {
        self.items.get(index).map(|label| {
            self.values
                .get(index)
                .filter(|value| !value.is_empty())
                .map_or(label.as_str(), String::as_str)
        })
    }
}

/// Caret glyph of a dropdown button trigger (rotates with open state).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Md3DropdownButtonArrow {
    /// Owning dropdown button root.
    pub(super) dropdown: Entity,
}

/// Builder for a classic Material Design 3 dropdown button (DD1).
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; flags mirror independent DropdownButton options (disabled/expanded/dense/underline)"
)]
#[allow(
    unpredictable_function_pointer_comparisons,
    reason = "the builder equality includes the host display formatter's identity, like other fn-pointer builder fields in this crate"
)]
pub struct Md3DropdownButton {
    items: Vec<Md3DropdownButtonItem>,
    selected_index: Option<usize>,
    hint: Option<String>,
    disabled_hint: Option<String>,
    disabled: bool,
    is_expanded: bool,
    is_dense: bool,
    item_height: Option<f32>,
    width_dp: Option<f32>,
    elevation_dp: f32,
    dropdown_color: Option<Color>,
    menu_max_height: Option<f32>,
    border_radius_dp: Option<f32>,
    enable_feedback: Option<bool>,
    show_underline: bool,
    underline_color: Option<Color>,
    underline_height_dp: f32,
    selected_item_formatter: Option<fn(usize, &str) -> String>,
    alignment: Md3DropdownButtonAlignment,
    icon: Option<Entity>,
    underline: Option<Entity>,
}

impl Default for Md3DropdownButton {
    /// The Flutter defaults (`dropdown.dart:1004-1006`): not dense,
    /// `itemHeight = kMinInteractiveDimension` (48 dp).
    fn default() -> Self {
        Self::new()
    }
}

/// Sanitises a requested item height (md-inputs WP-8/T23, re-audit
/// MAT-08): a positive finite value clamps up to the 48 dp minimum
/// Flutter asserts (`itemHeight == null || itemHeight >=
/// kMinInteractiveDimension`, `dropdown.dart:1035`) instead of
/// panicking; anything else (non-positive, non-finite, or `None`)
/// selects content-sized auto height.
const fn sanitized_item_height(height_dp: Option<f32>) -> Option<f32> {
    match height_dp {
        Some(height) if height.is_finite() && height > 0.0 => {
            Some(if height < 48.0 { 48.0 } else { height })
        }
        _ => None,
    }
}

impl Md3DropdownButton {
    /// Creates an empty dropdown button (no entries).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            items: Vec::new(),
            selected_index: None,
            hint: None,
            disabled_hint: None,
            disabled: false,
            is_expanded: false,
            is_dense: false,
            item_height: Some(48.0),
            width_dp: None,
            elevation_dp: 8.0,
            dropdown_color: None,
            menu_max_height: None,
            border_radius_dp: None,
            enable_feedback: None,
            show_underline: true,
            underline_color: None,
            underline_height_dp: 1.0,
            selected_item_formatter: None,
            alignment: Md3DropdownButtonAlignment::Start,
            icon: None,
            underline: None,
        }
    }

    /// Sets the entries (labels in menu order; each value defaults
    /// to its label).
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.items = items
            .into_iter()
            .map(|label| Md3DropdownButtonItem::new(label.into()))
            .collect();
        self
    }

    /// Adds one entry whose value is its label.
    #[must_use]
    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.items.push(Md3DropdownButtonItem::new(label));
        self
    }

    /// Adds one entry with a value distinct from its label
    /// (WP-26-9/MAT-17; Flutter `DropdownMenuItem.value`).
    #[must_use]
    pub fn item_with_value(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.items
            .push(Md3DropdownButtonItem::with_value(label, value));
        self
    }

    /// Adds one typed entry.
    #[must_use]
    pub fn item_typed(mut self, item: Md3DropdownButtonItem) -> Self {
        self.items.push(item);
        self
    }

    /// Replaces the entries with `(label, value)` pairs.
    #[must_use]
    pub fn items_with_values(
        mut self,
        items: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        self.items = items
            .into_iter()
            .map(|(label, value)| Md3DropdownButtonItem::with_value(label, value))
            .collect();
        self
    }

    /// Replaces the entries with typed items.
    #[must_use]
    pub fn items_typed(mut self, items: impl IntoIterator<Item = Md3DropdownButtonItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    /// Sets the menu elevation in dp (WP-26-9/MAT-17; Flutter
    /// `elevation`, default 8, `dropdown.dart:1001`): forwarded to
    /// the attached menu's continuous elevation binding. Negative
    /// values collapse to 0; non-finite input keeps the current
    /// elevation.
    #[must_use]
    pub const fn elevation(mut self, elevation_dp: f32) -> Self {
        if elevation_dp.is_finite() {
            self.elevation_dp = elevation_dp.max(0.0);
        }
        self
    }

    /// Sets the free menu fill colour (WP-26-9/MAT-17; Flutter
    /// `dropdownColor`, `dropdown.dart:1285`).
    #[must_use]
    pub const fn dropdown_color(mut self, color: Color) -> Self {
        self.dropdown_color = Some(color);
        self
    }

    /// Caps the menu height in dp (WP-26-9/MAT-17; Flutter
    /// `menuMaxHeight`, `dropdown.dart:1285`): the panel height is
    /// the smaller of this cap and the viewport-derived bound
    /// (window height minus 96 dp, `dropdown.dart:409-416`).
    #[must_use]
    pub fn menu_max_height(mut self, height_dp: f32) -> Self {
        if height_dp.is_finite() && height_dp > 0.0 {
            self.menu_max_height = Some(height_dp);
        }
        self
    }

    /// Sets the menu corner radius in dp (WP-26-9/MAT-17; Flutter
    /// `borderRadius`, `dropdown.dart:1297`).
    #[must_use]
    pub fn border_radius(mut self, radius_dp: f32) -> Self {
        if radius_dp.is_finite() && radius_dp >= 0.0 {
            self.border_radius_dp = Some(radius_dp);
        }
        self
    }

    /// Gates tap feedback (`enableFeedback`,
    /// `dropdown.dart:1290`): `Some(false)` suppresses the
    /// foundation `FeedbackRequested` on trigger activation.
    #[must_use]
    pub const fn enable_feedback(mut self, enable_feedback: bool) -> Self {
        self.enable_feedback = Some(enable_feedback);
        self
    }

    /// Shows or hides the trigger underline (WP-26-9/MAT-17;
    /// Flutter's `underline` widget slot, `dropdown.dart:1188`).
    #[must_use]
    pub const fn show_underline(mut self, show: bool) -> Self {
        self.show_underline = show;
        self
    }

    /// Sets the free underline colour (WP-26-9/MAT-17).
    #[must_use]
    pub const fn underline_color(mut self, color: Color) -> Self {
        self.underline_color = Some(color);
        self
    }

    /// Sets the underline thickness in dp (default 1).
    #[must_use]
    pub fn underline_height(mut self, height_dp: f32) -> Self {
        if height_dp.is_finite() && height_dp >= 0.0 {
            self.underline_height_dp = height_dp;
        }
        self
    }

    /// Sets the selected-entry display formatter (WP-26-9/MAT-17;
    /// the text equivalent of Flutter's `selectedItemBuilder`,
    /// `dropdown.dart:1158`: receives the selected index and label
    /// and returns the trigger text; the menu keeps the label).
    #[must_use]
    pub const fn selected_item_formatter(mut self, formatter: fn(usize, &str) -> String) -> Self {
        self.selected_item_formatter = Some(formatter);
        self
    }

    /// Sets the horizontal alignment of the selected entry / hint
    /// inside the trigger (WP-27-1/MAT-17; Flutter `alignment`,
    /// `dropdown.dart:1014`): applied to the label's text
    /// justification at spawn (direction-aware under RTL); the
    /// caret stays at the trailing edge like Flutter's row.
    #[must_use]
    pub const fn alignment(mut self, alignment: Md3DropdownButtonAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Sets a custom icon entity replacing the default caret
    /// (WP-27-1/MAT-17; Flutter `icon` widget slot,
    /// `dropdown.dart:1193`): the entity is pre-spawned by the host
    /// and reparented onto the trigger at spawn; it is not rotated
    /// with the open state (the built-in caret is).
    #[must_use]
    pub const fn icon(mut self, icon: Entity) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets a custom underline entity replacing the trigger's
    /// bottom-border underline (WP-27-1/MAT-17; Flutter `underline`
    /// widget slot, `dropdown.dart:1188`).
    ///
    /// The entity is pre-spawned by the host, reparented under the root
    /// at spawn, and anchored along the bottom edge (8 dp above it, or
    /// flush when dense / auto-height, like Flutter's `Positioned`). The
    /// border underline is suppressed while the slot is set.
    #[must_use]
    pub const fn underline(mut self, underline: Entity) -> Self {
        self.underline = Some(underline);
        self
    }

    /// Preselects an entry by index.
    #[must_use]
    pub const fn selected_index(mut self, index: usize) -> Self {
        self.selected_index = Some(index);
        self
    }

    /// Sets the hint shown while nothing is selected.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Sets the hint shown while disabled with no selection.
    #[must_use]
    pub fn disabled_hint(mut self, hint: impl Into<String>) -> Self {
        self.disabled_hint = Some(hint.into());
        self
    }

    /// Disables the trigger.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Expands the trigger to the parent width (`isExpanded`).
    #[must_use]
    pub const fn is_expanded(mut self, expanded: bool) -> Self {
        self.is_expanded = expanded;
        self
    }

    /// Shrinks the trigger and menu rows to the 24 dp dense height
    /// (md-inputs WP-8/T23; Flutter `isDense`, `dropdown.dart:1004`)
    /// instead of the item height.
    #[must_use]
    pub const fn is_dense(mut self, dense: bool) -> Self {
        self.is_dense = dense;
        self
    }

    /// Sets the item/trigger height in logical pixels (default 48,
    /// `dropdown.dart:1006`).
    ///
    /// A positive finite value below the 48 dp minimum clamps to 48
    /// (Flutter asserts `itemHeight >= 48`, `dropdown.dart:1035`). A
    /// non-positive or non-finite value selects content-sized auto
    /// height instead of being ignored (md-inputs WP-8/T23); use
    /// `item_height_option(None)` (see [`Self::item_height_option`])
    /// for the same effect explicitly.
    #[must_use]
    pub const fn item_height(mut self, height_dp: f32) -> Self {
        self.item_height = sanitized_item_height(Some(height_dp));
        self
    }

    /// Sets the item height from an option (md-inputs WP-8/T23):
    /// `Some(height)` fixes trigger and menu-row heights (clamped to
    /// the 48 dp minimum like [`Self::item_height`]); `None` sizes
    /// trigger and rows to their content (Flutter
    /// `itemHeight == null`, `dropdown.dart:1231-1242`).
    #[must_use]
    pub const fn item_height_option(mut self, height_dp: Option<f32>) -> Self {
        self.item_height = sanitized_item_height(height_dp);
        self
    }

    /// Sets an explicit trigger width in logical pixels.
    #[must_use]
    pub const fn width(mut self, width_dp: f32) -> Self {
        if width_dp.is_finite() && width_dp > 0.0 {
            self.width_dp = Some(width_dp);
        }
        self
    }

    /// Returns the currently displayed trigger text.
    #[must_use]
    pub fn display_text(&self) -> String {
        if let Some(index) = self.selected_index
            && let Some(item) = self.items.get(index)
        {
            return self.selected_item_formatter.map_or_else(
                || item.label.clone(),
                |formatter| formatter(index, &item.label),
            );
        }
        if self.disabled
            && let Some(hint) = &self.disabled_hint
        {
            return hint.clone();
        }
        self.hint.clone().unwrap_or_default()
    }

    /// Spawns the dropdown button as a child of `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of trigger, caret, menu, and observers"
    )]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let scheme = theme.color_scheme();
        let disabled = self.disabled;
        let is_dense = self.is_dense;
        let item_height = self.item_height;
        // WP-8/T23: dense wins over the item height for both the
        // trigger (`dropdown.dart:1638`) and the menu rows; without a
        // dense flag or an explicit height the trigger sizes to its
        // content (Flutter `itemHeight == null`).
        let trigger_height = if is_dense {
            Val::Px(DENSE_BUTTON_HEIGHT_DP)
        } else {
            item_height.map_or(Val::Auto, Val::Px)
        };
        let menu_row_height = if is_dense {
            Some(DENSE_BUTTON_HEIGHT_DP)
        } else {
            item_height
        };
        let field_text = self.display_text();
        let is_hint = self.selected_index.is_none() && !(disabled && self.disabled_hint.is_some());
        let intrinsic_width = self
            .items
            .iter()
            .map(|item| item.label.chars().count())
            .chain(self.hint.as_ref().map(|hint| hint.chars().count()))
            .max()
            .map_or(112.0, |chars| {
                crate::usize_to_f32(chars).mul_add(8.0, 64.0).max(112.0)
            });
        let root_width = if self.is_expanded {
            Val::Percent(100.0)
        } else {
            Val::Px(self.width_dp.unwrap_or(intrinsic_width))
        };

        let root = commands
            .spawn((
                Md3InteractionState::new(),
                ChildOf(parent),
                Node {
                    width: root_width,
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
            ))
            .id();

        let trigger = commands
            .spawn((
                bevy_ui_foundation::TapSlopGuard,
                UiWidgetButton,
                PickingInteraction::default(),
                Md3InteractionState {
                    disabled,
                    selected: self.selected_index.is_some(),
                    ..Md3InteractionState::new()
                },
                Md3A11yMeta::new(Md3A11yRole::Button)
                    .with_label(field_text.clone())
                    .with_expanded(false),
                Node {
                    width: Val::Percent(100.0),
                    height: trigger_height,
                    padding: UiRect::horizontal(Val::Px(12.0)),
                    column_gap: Val::Px(12.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    border: UiRect::bottom(Val::Px(
                        if self.show_underline && self.underline.is_none() {
                            self.underline_height_dp
                        } else {
                            0.0
                        },
                    )),
                    border_radius: BorderRadius::all(
                        self.border_radius_dp.map_or(Val::Px(0.0), Val::Px),
                    ),
                    ..Node::default()
                },
                BackgroundColor(Color::NONE),
                BorderColor::all(if disabled {
                    disabled_color(&scheme, StateLayerTokens::DISABLED_CONTAINER)
                } else {
                    self.underline_color
                        .unwrap_or_else(|| scheme.color(SemanticToken::OutlineVariant))
                }),
                ChildOf(root),
            ))
            .id();
        if disabled {
            commands
                .entity(trigger)
                .insert((InteractionDisabled, Md3Disabled));
        } else {
            commands
                .entity(trigger)
                .insert((TabIndex(0), Md3FocusRing::new()));
        }
        // WP-26-9/MAT-17: a free underline colour paints as a
        // snapshot (no token binding, like the dropdown colour).
        if !disabled && self.underline_color.is_none() {
            commands
                .entity(trigger)
                .insert(ThemeBorderColor::new(SemanticToken::OutlineVariant));
        }

        let label_entity = commands
            .spawn((
                Text::new(field_text),
                TextFont {
                    font_size: FontSize::Px(theme.scaled_sp(16.0)),
                    ..TextFont::default()
                },
                TextColor(if disabled {
                    disabled_color(&scheme, StateLayerTokens::DISABLED_CONTENT)
                } else if is_hint {
                    scheme.color(SemanticToken::OnSurfaceVariant)
                } else {
                    scheme.color(SemanticToken::OnSurface)
                }),
                // WP-27-1/MAT-17: the `alignment` slot justifies the
                // label inside its flexible trigger area.
                TextLayout::justify(self.alignment.text_justify(theme.direction.is_rtl())),
                Node {
                    flex_grow: 1.0,
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(trigger),
            ))
            .id();
        // WP-27-1/MAT-17: a custom `icon` entity replaces the
        // built-in caret (reparented onto the trigger; unlike the
        // caret it carries no rotation marker).
        if let Some(icon) = self.icon {
            commands.entity(icon).insert(ChildOf(trigger));
        } else {
            let arrow = commands
                .spawn((
                    Md3DropdownButtonArrow { dropdown: root },
                    Md3ButtonIcon {
                        icon: Md3IconId::ArrowDropDown,
                    },
                    UiTransform::default(),
                    Text::new(super::menu_state::ARROW_DROP_DOWN_GLYPH),
                    TextFont {
                        font_size: FontSize::Px(24.0),
                        ..TextFont::default()
                    },
                    TextColor(if disabled {
                        // Flutter dims a disabled icon to `onSurface` at 38 %.
                        disabled_color(&scheme, StateLayerTokens::DISABLED_CONTENT)
                    } else {
                        scheme.color(SemanticToken::OnSurfaceVariant)
                    }),
                    TextLayout::justify(Justify::Center),
                    Pickable::IGNORE,
                    ChildOf(trigger),
                ))
                .id();
            if !disabled {
                // The theme binding would repaint the opaque enabled role
                // over the dimmed disabled colour.
                commands
                    .entity(arrow)
                    .insert(ThemeTextColor::new(SemanticToken::OnSurfaceVariant));
            }
        }
        let _ = label_entity;
        // WP-27-1/MAT-17: a custom `underline` entity replaces the
        // bottom border: reparented under the root and anchored
        // along its bottom edge (Flutter's `Positioned`:
        // `bottom = isDense || itemHeight == null ? 0 : 8`).
        if let Some(underline_entity) = self.underline {
            commands.entity(underline_entity).insert(ChildOf(root));
            let underline_bottom = if is_dense || item_height.is_none() {
                0.0
            } else {
                8.0
            };
            commands.queue(move |world: &mut bevy::ecs::world::World| {
                if let Some(mut node) = world.get_mut::<Node>(underline_entity) {
                    node.position_type = PositionType::Absolute;
                    node.left = Val::Px(0.0);
                    node.right = Val::Px(0.0);
                    node.bottom = Val::Px(underline_bottom);
                }
            });
        }

        let menu_items: Vec<Md3MenuItem> = self
            .items
            .iter()
            .map(|item| {
                let menu_item = Md3MenuItem::new(item.value.clone(), item.label.clone());
                if item.disabled {
                    menu_item.disabled()
                } else {
                    menu_item
                }
            })
            .collect();
        // WP-26-9/MAT-17: elevation (default 8 dp), free dropdown
        // colour, explicit height cap, and corner radius forward to
        // the shared menu engine. Unlike the Material-backed menus,
        // Flutter's DropdownButton menu paints the `kElevationToShadow`
        // table (`_DropdownMenuPainter`), so the panel is marked for
        // the table shadow model.
        let mut menu = Md3Menu::new()
            .items(menu_items)
            .dropdown(root)
            .item_height_option(menu_row_height)
            .elevation_dp(self.elevation_dp)
            .elevation_table_shadow();
        if let Some(color) = self.dropdown_color {
            menu = menu.background_color(color);
        }
        if let Some(cap) = self.menu_max_height {
            menu = menu.max_height(cap);
        }
        if let Some(radius) = self.border_radius_dp {
            menu = menu.shape(ShapeSpec::symmetrical(radius));
        }
        menu.state.selected_index = self.selected_index;
        // Flutter scrolls the selected row into the capped panel on
        // open (`dropdown.dart:632-638` centres it over the button;
        // the display sync's ensure-visible leg is the approximation
        // here, so a preselection below the fold is not hidden).
        menu.state.initial_selected_index = self.selected_index;
        // Issue #263: record Flutter's viewport bound (view height
        // minus two item heights, `dropdown.dart:409-416`) before
        // spawn; the display sync resolves `min(explicit, bound)`,
        // applies it to the panel and scroll extents, and re-resolves
        // it on every later window resize.
        menu.state.viewport_max_height_margin_dp = Some(DROPDOWN_BUTTON_VIEWPORT_MARGIN_DP);
        if disabled {
            menu = menu.disabled();
        }
        let menu_entity = menu.spawn(commands, root, theme);

        let state_items: Vec<String> = self.items.iter().map(|item| item.label.clone()).collect();
        let state_values: Vec<String> = self.items.iter().map(|item| item.value.clone()).collect();
        let state_disabled: Vec<bool> = self.items.iter().map(|item| item.disabled).collect();
        commands.entity(root).insert(Md3DropdownButtonState {
            items: state_items,
            selected_index: self.selected_index,
            open: false,
            disabled,
            menu: menu_entity,
            trigger,
            item_height,
            is_dense,
            values: state_values,
            item_disabled: state_disabled,
            elevation_dp: self.elevation_dp,
            dropdown_color: self.dropdown_color,
            menu_max_height: self.menu_max_height,
            border_radius_dp: self.border_radius_dp,
            enable_feedback: self.enable_feedback,
            show_underline: self.show_underline,
            underline_color: self.underline_color,
            underline_height_dp: self.underline_height_dp,
            selected_item_formatter: self.selected_item_formatter,
            alignment: self.alignment,
            icon: self.icon,
            underline: self.underline,
            label: label_entity,
        });

        // Trigger activation toggles the menu and rotates the caret.
        // WP-8/T24: the trigger's expanded flag follows at once (the
        // frame sync catches dismissals that bypass the trigger).
        let root_for_trigger = root;
        let trigger_for_observer = trigger;
        commands.entity(trigger).observe(
            move |_: On<Activate>,
                  mut menus: Query<&mut Md3MenuState>,
                  dropdowns: Query<&Md3DropdownButtonState>,
                  mut arrows: Query<(&Md3DropdownButtonArrow, &mut UiTransform)>,
                  mut metas: Query<&mut Md3A11yMeta>,
                  mut commands: Commands| {
                let Ok(mut menu) = menus.get_mut(menu_entity) else {
                    return;
                };
                let Ok(dropdown) = dropdowns.get(root_for_trigger) else {
                    return;
                };
                if dropdown.disabled {
                    return;
                }
                // WP-26-9/MAT-17: `enableFeedback` gates the tap
                // feedback request (`dropdown.dart:1290`).
                if dropdown.enable_feedback != Some(false) {
                    commands.trigger(bevy_ui_foundation::FeedbackRequested {
                        entity: trigger_for_observer,
                    });
                }
                let opening = !menu.is_open();
                if opening {
                    menu.open();
                } else {
                    menu.close();
                }
                if let Ok(mut meta) = metas.get_mut(trigger_for_observer)
                    && meta.expanded != Some(opening)
                {
                    meta.expanded = Some(opening);
                }
                for (arrow, mut transform) in &mut arrows {
                    if arrow.dropdown == root_for_trigger {
                        transform.rotation =
                            Rot2::radians(if opening { core::f32::consts::PI } else { 0.0 });
                    }
                }
            },
        );

        // WP-8/T24: assistive-technology Expand/Collapse on the trigger
        // opens/closes the menu (Flutter `expanded: _isMenuExpanded`,
        // `dropdown.dart:1770`, with the tap handler driving it).
        let root_for_expand = root;
        let trigger_for_expand = trigger;
        commands.entity(trigger).observe(
            move |_: On<SemanticsExpand>,
                  mut menus: Query<&mut Md3MenuState>,
                  dropdowns: Query<&Md3DropdownButtonState>,
                  mut metas: Query<&mut Md3A11yMeta>| {
                let Ok(dropdown) = dropdowns.get(root_for_expand) else {
                    return;
                };
                if dropdown.disabled {
                    return;
                }
                if let Ok(mut menu) = menus.get_mut(menu_entity) {
                    menu.open();
                }
                if let Ok(mut meta) = metas.get_mut(trigger_for_expand)
                    && meta.expanded != Some(true)
                {
                    meta.expanded = Some(true);
                }
            },
        );
        let root_for_collapse = root;
        let trigger_for_collapse = trigger;
        commands.entity(trigger).observe(
            move |_: On<SemanticsCollapse>,
                  mut menus: Query<&mut Md3MenuState>,
                  dropdowns: Query<&Md3DropdownButtonState>,
                  mut metas: Query<&mut Md3A11yMeta>| {
                let Ok(dropdown) = dropdowns.get(root_for_collapse) else {
                    return;
                };
                if dropdown.disabled {
                    return;
                }
                if let Ok(mut menu) = menus.get_mut(menu_entity) {
                    menu.close();
                }
                if let Ok(mut meta) = metas.get_mut(trigger_for_collapse)
                    && meta.expanded != Some(false)
                {
                    meta.expanded = Some(false);
                }
            },
        );

        // Selection writes back, closes the menu, resets the caret, and
        // returns focus to the trigger.
        let root_for_selection = root;
        commands.entity(menu_entity).observe(
            move |event: On<Md3SelectionChanged>,
                  mut dropdowns: Query<&mut Md3DropdownButtonState>,
                  mut labels: Query<&mut Text>,
                  mut arrows: Query<(&Md3DropdownButtonArrow, &mut UiTransform)>,
                  mut metas: Query<&mut Md3A11yMeta>,
                  mut commands: Commands| {
                let Ok(mut dropdown) = dropdowns.get_mut(root_for_selection) else {
                    return;
                };
                if dropdown
                    .item_disabled
                    .get(event.index)
                    .is_some_and(|disabled| *disabled)
                {
                    return;
                }
                let Some(text) = dropdown.items.get(event.index).cloned() else {
                    return;
                };
                let value = dropdown
                    .value_of(event.index)
                    .map_or_else(|| text.clone(), ToOwned::to_owned);
                let mut core = super::menu_state::Md3DropdownStateCore::from_parts(
                    dropdown.open,
                    dropdown.selected_index,
                    dropdown.disabled,
                );
                if core.select(event.index, dropdown.items.len()) {
                    dropdown.selected_index = core.selected_index;
                }
                dropdown.open = false;
                // WP-8/T24: a committed selection collapses the trigger.
                let trigger_entity_for_meta = dropdown.trigger;
                if let Ok(mut meta) = metas.get_mut(trigger_entity_for_meta)
                    && meta.expanded != Some(false)
                {
                    meta.expanded = Some(false);
                }
                if let Ok(mut label) = labels.get_mut(label_entity) {
                    dropdown
                        .selected_item_formatter
                        .map_or_else(|| text.clone(), |formatter| formatter(event.index, &text))
                        .clone_into(&mut label.0);
                }
                for (arrow, mut transform) in &mut arrows {
                    if arrow.dropdown == root_for_selection {
                        transform.rotation = Rot2::radians(0.0);
                    }
                }
                let trigger_entity = dropdown.trigger;
                commands.trigger(Md3DropdownButtonSelected {
                    entity: root_for_selection,
                    index: event.index,
                    text,
                    value,
                });
                // Focus returns to the trigger on close (SE3).
                commands.queue(move |world: &mut bevy::ecs::world::World| {
                    if let Some(mut focus) =
                        world.get_resource_mut::<bevy::input_focus::InputFocus>()
                    {
                        focus.set(trigger_entity, bevy::input_focus::FocusCause::Navigated);
                    }
                });
            },
        );

        root
    }
}

/// Mirrors the attached menu's open state into the button state, the
/// trigger caret rotation, and the trigger's accessibility `expanded`
/// flag (md-inputs WP-8/T24).
///
/// The spawn observers update the flag immediately for trigger-driven
/// toggles; this pass catches the paths that bypass them (Escape,
/// outside click, selection handled by the menu, programmatic
/// closes), so assistive technology never announces an open menu as
/// collapsed. Writes are presence-checked, so steady frames stay
/// write-free.
pub(crate) fn sync_dropdown_button_state_system(
    theme: Option<bevy::ecs::system::Res<Md3Theme>>,
    mut dropdowns: Query<(Entity, &mut Md3DropdownButtonState)>,
    menus: Query<(&Md3MenuState, Option<&super::menu_state::Md3MenuTransition>)>,
    mut arrows: Query<
        (
            &Md3DropdownButtonArrow,
            &mut UiTransform,
            &mut TextColor,
            Option<&ThemeTextColor>,
        ),
        bevy::ecs::query::With<Md3DropdownButtonArrow>,
    >,
    mut metas: Query<&mut Md3A11yMeta>,
    mut trigger_borders: Query<&mut BorderColor>,
    mut label_texts: Query<&mut TextColor, bevy::ecs::query::Without<Md3DropdownButtonArrow>>,
) {
    let theme_changed = theme
        .as_ref()
        .is_some_and(bevy::ecs::change_detection::DetectChanges::is_changed);
    for (entity, mut dropdown) in &mut dropdowns {
        // The disabled trigger paints concrete tints (underline at
        // the solved 12 %, label/caret at the solved 38 %); re-solve
        // them for the new scheme on a theme change.
        if dropdown.disabled
            && theme_changed
            && let Some(scheme) = theme.as_deref().map(Md3Theme::color_scheme)
        {
            let disabled_content = disabled_color(&scheme, StateLayerTokens::DISABLED_CONTENT);
            let disabled_container = disabled_color(&scheme, StateLayerTokens::DISABLED_CONTAINER);
            if dropdown.show_underline
                && dropdown.underline.is_none()
                && let Ok(mut border) = trigger_borders.get_mut(dropdown.trigger)
                && border.bottom != disabled_container
            {
                *border = BorderColor::all(disabled_container);
            }
            if let Ok(mut label) = label_texts.get_mut(dropdown.label)
                && label.0 != disabled_content
            {
                label.0 = disabled_content;
            }
            for (arrow, _, mut color, binding) in &mut arrows {
                if arrow.dropdown == entity && binding.is_none() && color.0 != disabled_content {
                    color.0 = disabled_content;
                }
            }
        }
        let Ok((menu, transition)) = menus.get(dropdown.menu) else {
            continue;
        };
        let open = menu.is_open();
        if dropdown.open != open {
            dropdown.open = open;
        }
        if let Ok(mut meta) = metas.get_mut(dropdown.trigger)
            && meta.expanded != Some(open)
        {
            meta.expanded = Some(open);
        }
        let raw = transition.map_or_else(|| f32::from(u8::from(open)), |transition| transition.raw);
        let rotation = Rot2::radians(core::f32::consts::PI * raw);
        for (arrow, mut transform, _, _) in &mut arrows {
            if arrow.dropdown == entity && transform.rotation != rotation {
                transform.rotation = rotation;
            }
        }
    }
}

/// Spawns a dropdown button and returns its entity.
#[must_use]
pub fn md_dropdown_button(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    items: Vec<String>,
) -> Entity {
    Md3DropdownButton::new()
        .items(items)
        .spawn(commands, parent, theme)
}

//! Menu item/state types and menu animation fractions.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use crate::core::events::{DismissReason, Md3Dismissed};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::ElevationLevel;
use crate::foundations::motion::{EasingToken, sample_cubic};
use crate::foundations::state_layer::srgb_matched_color;
use crate::foundations::theme::LayoutDirection;
use crate::usize_to_f32;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy_ui_foundation::numeric::{finite_or, non_negative_or, positive_or};
use bevy_ui_foundation::{AnchorAlign, OverlayAnchorPlacement, numeric::interval_progress};

/// Shared open/selected/disabled core of the three dropdown-like states
/// ([`Md3MenuState`], `Md3DropdownMenuState`, `Md3DropdownButtonState`).
///
/// The three public states keep their documented fields (embedding this
/// core would break exhaustive struct literals downstream), so the shared
/// selection rules live here instead: a selection is accepted only for an
/// enabled surface and an in-range index, and a stored selection clamps to
/// `None` once its item disappears.
///
/// The dropdown filter observer additionally maps a selection through
/// `filtered_indices` with [`filtered_position`] — never by label equality,
/// which picks the wrong row when labels repeat.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DropdownStateCore {
    /// Whether the surface is open.
    pub(super) open: bool,
    /// Selected entry index, if any.
    pub(super) selected_index: Option<usize>,
    /// Whether the surface ignores activation.
    pub(super) disabled: bool,
}

impl Md3DropdownStateCore {
    /// Builds the core from a state's current fields.
    #[must_use]
    pub(super) const fn from_parts(
        open: bool,
        selected_index: Option<usize>,
        disabled: bool,
    ) -> Self {
        Self {
            open,
            selected_index,
            disabled,
        }
    }

    /// Selects `index` when enabled and in range; reports acceptance.
    pub(super) const fn select(&mut self, index: usize, item_count: usize) -> bool {
        if self.disabled || index >= item_count {
            return false;
        }
        self.selected_index = Some(index);
        true
    }

    /// Drops a selection that fell out of range after the items changed.
    pub(super) fn clamp_selection(&mut self, item_count: usize) {
        if self.selected_index.is_some_and(|index| index >= item_count) {
            self.selected_index = None;
        }
    }
}

/// Maps an index in the full item list to its position in the filtered
/// list (`filtered_indices[position] == index`), or `None` when the
/// selected entry is currently filtered out.
#[must_use]
pub(super) fn filtered_position(
    filtered_indices: &[usize],
    selected_index: Option<usize>,
) -> Option<usize> {
    let selected = selected_index?;
    filtered_indices.iter().position(|index| *index == selected)
}

/// Menu opening duration (`_kMenuOpeningDuration`, `menu_anchor.dart:92`).
pub(super) const MENU_OPEN_SECS: f32 = 0.5;

/// Popup-menu opening duration (Flutter `PopupMenu` 300 ms,
/// `popup_menu.dart:42,1001`).
pub(super) const MENU_POPUP_OPEN_SECS: f32 = 0.3;

/// Menu closing duration (`_kMenuClosingDuration`, `menu_anchor.dart:95`).
pub(super) const MENU_CLOSE_SECS: f32 = 0.15;

/// Height of a built-in menu divider box in logical pixels.
///
/// Flutter's popup-menu divider is a 16 dp box with the hairline centred
/// (`popup_menu.dart:44,115`).
pub const MENU_DIVIDER_HEIGHT_DP: f32 = 16.0;

/// Which Flutter menu surface a spawned menu behaves like.
///
/// The kind drives the width clamp (112–280 dp only for
/// [`Self::PopupMenu`], `popup_menu.dart:45-47` vs the intrinsic
/// `MenuAnchor` panel, `menu_anchor.dart:3667-3678`) and the opening
/// duration (300 ms popup vs 500 ms menu anchor).
///
/// It lives on the builder/`Md3MenuTransition` rather than the public
/// `Md3MenuState`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3MenuKind {
    /// `MenuAnchor` panel: intrinsic width, 500 ms opening.
    #[default]
    MenuAnchor,
    /// `PopupMenu` surface: 112–280 dp width clamp, 300 ms opening.
    PopupMenu,
    /// `DropdownMenu` attached panel: intrinsic width (anchor-width floor
    /// applied by the anchor sync), 500 ms opening.
    Dropdown,
    /// Flutter `DropdownMenu` panel: the `MenuAnchor` it builds does not
    /// pass `animated: true` (`dropdown_menu.dart:1316-1324` with
    /// `menu_anchor.dart:286`), so the panel opens and closes instantly
    /// — no height/opacity animation at all.
    DropdownMenu,
}

/// Whether a `PopupMenu` surface opens over or under its button.
///
/// Mirrors Flutter's `PopupMenuPosition` (`popup_menu_theme.dart:102-106`):
/// the theme default is [`Self::Over`], which places the panel's top edge
/// at the button's top edge instead of below it. Only
/// [`Md3MenuKind::PopupMenu`] surfaces honour the position; menu-anchor
/// and dropdown panels always hang below their anchor.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3PopupMenuPosition {
    /// The panel opens directly over the button (panel top aligned with
    /// the button's top edge), Flutter's default.
    #[default]
    Over,
    /// The panel opens below the button (panel top aligned with the
    /// button's bottom edge, less the button's vertical padding for
    /// icon buttons, `popup_menu.dart:1656-1667`).
    Under,
}

/// Nearest [`ElevationLevel`] for an elevation in logical pixels.
///
/// Retained as the level-half helper of the continuous binding
/// ([`ThemeElevation::at_dp`](crate::foundations::elevation::ThemeElevation::at_dp)):
/// Flutter takes elevation as a free `double` (`popup_menu.dart:965`),
/// the builders bind that exact height, and this helper only supplies the
/// nearest rung (`0/1/3/6/8/12` dp, ties up).
///
/// Non-finite input collapses to [`ElevationLevel::Level2`] (the M3
/// popup-menu default of 3 dp, `_PopupMenuDefaultsM3` in
/// `popup_menu.dart:1839`) and negative input to
/// [`ElevationLevel::Level0`].
#[must_use]
pub(super) const fn menu_elevation_level_for_dp(dp: f32) -> ElevationLevel {
    if !dp.is_finite() {
        return ElevationLevel::Level2;
    }
    ElevationLevel::nearest(dp)
}

/// Scroll offset that brings row `selected_index` into view.
///
/// Mirrors Flutter's `Scrollable.ensureVisible` for the `initialValue` row
/// (`popup_menu.dart:992-995,1026-1028`): the minimal downwards scroll that
/// makes the row's bottom edge visible, `0.0` when the row already fits,
/// clamped to the scrollable range.
///
/// Row tops accumulate the row height (`item_height_dp`, 48 dp by default —
/// `MENU_ITEM_HEIGHT_DP`), the density `gap_dp` between children, and the
/// 16 dp divider boxes that follow earlier rows (`popup_menu.dart:44`),
/// matching the spawn-time height computation in `Md3Menu::spawn`.
#[must_use]
pub(super) fn initial_menu_scroll_offset_dp(
    items: &[Md3MenuItem],
    selected_index: usize,
    gap_dp: f32,
    viewport_height_dp: f32,
    item_height_dp: f32,
) -> f32 {
    let gap_dp = positive_or(gap_dp, 0.0);
    let viewport_height_dp = non_negative_or(viewport_height_dp, 0.0);
    let item_height_dp = positive_or(item_height_dp, MENU_ITEM_HEIGHT_DP);
    let mut row_top = 0.0;
    let mut selected_top = 0.0;
    for (index, item) in items.iter().enumerate() {
        if index == selected_index {
            selected_top = row_top;
        }
        row_top += item_height_dp;
        if item.divider_after {
            row_top += MENU_DIVIDER_HEIGHT_DP;
        }
        if index + 1 < items.len() {
            row_top += gap_dp;
        }
    }
    if selected_index >= items.len() {
        return 0.0;
    }
    let max_scroll = (row_top - viewport_height_dp).max(0.0);
    (selected_top + item_height_dp - viewport_height_dp)
        .max(0.0)
        .min(max_scroll)
}

impl Md3MenuKind {
    /// Opening duration in seconds for this kind.
    #[must_use]
    pub const fn open_duration_secs(self) -> f32 {
        match self {
            Self::PopupMenu => MENU_POPUP_OPEN_SECS,
            Self::MenuAnchor | Self::Dropdown => MENU_OPEN_SECS,
            Self::DropdownMenu => 0.0,
        }
    }

    /// Closing duration in seconds for this kind: the popup route
    /// reverses over its full 300 ms transition
    /// (`popup_menu.dart:1015`), anchored menus close over
    /// `MENU_CLOSE_SECS`, and a `DropdownMenu` panel closes
    /// instantly (`animated: false`).
    #[must_use]
    pub const fn close_duration_secs(self) -> f32 {
        match self {
            Self::PopupMenu => MENU_POPUP_OPEN_SECS,
            Self::MenuAnchor | Self::Dropdown => MENU_CLOSE_SECS,
            Self::DropdownMenu => 0.0,
        }
    }

    /// Returns `true` when the 112–280 dp width clamp applies.
    #[must_use]
    pub const fn clamps_width(self) -> bool {
        matches!(self, Self::PopupMenu)
    }
}

/// Compatibility wrapper around the foundation
/// [`scaled_menu_padding_dp`](bevy_ui_foundation::scaled_menu_padding_dp)
/// at neutral (standard) density.
///
/// Flutter's `_scaledPadding` (`menu_anchor.dart:4196-4225`) combines the
/// visual-density term, an 8 dp floor, and the
/// `ButtonStyleButton.scaledPadding` 1x/2x/3x interpolation; the row spawn
/// now calls the foundation function directly with the theme density.
///
/// This two-argument form keeps its original signature for existing
/// callers and resolves density `0.0`, so at text scale 1 it yields the
/// authored base padding and at scale 1.5 the 12 dp base yields 10 dp
/// (previously the simplified clamped multiplication yielded 18 dp).
#[must_use]
pub const fn menu_scaled_padding_dp(base_dp: f32, text_scale: f32) -> f32 {
    bevy_ui_foundation::scaled_menu_padding_dp(base_dp, 0.0, text_scale)
}

/// Menu panel `(min_width, max_width)` for an entity anchor.
///
/// Flutter's `crossAxisUnconstrained` (`menu_anchor.dart:264,384`)
/// defaults to `true`: the panel renders at its natural size. The existing
/// entity-anchor floor (`min_width` = anchor width, with the 112 dp floor
/// for [`Md3MenuKind::PopupMenu`]) applies, and the popup-kind 280 dp cap is
/// the only maximum.
///
/// When constrained (`false`, as `DropdownMenu` sets it,
/// `dropdown_menu.dart:1232`), the panel is capped at the anchor width —
/// tight, so `min_width` follows the cap (also under the popup 280 dp
/// ceiling) instead of exceeding it. `max_width` is `None` for an unbounded
/// panel.
#[must_use]
pub(super) const fn menu_panel_width_constraints_dp(
    kind: Md3MenuKind,
    anchor_width_dp: f32,
    cross_axis_unconstrained: bool,
) -> (f32, Option<f32>) {
    if cross_axis_unconstrained {
        let floor = if kind.clamps_width() {
            MENU_MIN_WIDTH_DP
        } else {
            0.0
        };
        let max_width = if kind.clamps_width() {
            Some(MENU_MAX_WIDTH_DP)
        } else {
            None
        };
        (anchor_width_dp.max(floor), max_width)
    } else if kind.clamps_width() {
        let cap = anchor_width_dp.min(MENU_MAX_WIDTH_DP);
        (cap, Some(cap))
    } else {
        (anchor_width_dp, Some(anchor_width_dp))
    }
}

/// Height of a menu row in logical pixels.
pub const MENU_ITEM_HEIGHT_DP: f32 = 48.0;

/// Viewport-cap margin of a `DropdownButton` panel: Flutter caps the
/// menu at the view height minus two menu-item heights
/// (`dropdown.dart:409-416,578-581`), i.e. 96 dp at the 48 dp default.
pub(super) const DROPDOWN_BUTTON_VIEWPORT_MARGIN_DP: f32 = 96.0;

/// Viewport-cap margin of a `DropdownMenu` panel: zero. Without a
/// `menuHeight`, Flutter's `MenuAnchor` (with `reservedPadding:
/// EdgeInsets.zero`) bounds the panel by the full overlay height
/// (`dropdown_menu.dart:1215-1234`, `menu_anchor.dart:3407-3411`).
pub(super) const DROPDOWN_MENU_VIEWPORT_MARGIN_DP: f32 = 0.0;

/// Fallback viewport cap when the viewport height is unknown (no
/// window / headless context at `0` dp): the historical 320 dp bound,
/// so a context-less host keeps a bounded, scrollable panel instead
/// of a zero-height one.
const FALLBACK_VIEWPORT_CAP_DP: f32 = 320.0;

/// Default width of a menu surface in logical pixels.
pub const MENU_DEFAULT_WIDTH_DP: f32 = 280.0;

/// Minimum width of a content-sized menu surface in logical pixels.
///
/// Mirrors `PopupMenu`'s 112 dp lower bound when the surface sizes itself to
/// its entries.
pub(super) const MENU_MIN_WIDTH_DP: f32 = 112.0;

/// Maximum width of a content-sized menu surface in logical pixels.
///
/// Flutter never grows a popup menu past 280 dp; wider labels wrap instead.
pub(super) const MENU_MAX_WIDTH_DP: f32 = 280.0;

/// Width quantum of a `PopupMenu` panel in logical pixels (WP-27-2/F29).
///
/// Flutter wraps the panel in `IntrinsicWidth(stepWidth: 56)`
/// (`popup_menu.dart:45-47,759-763`): the laid-out width snaps *up* to
/// the next multiple of 56 dp inside the 112–280 dp clamp, so popup
/// panels measure 112, 168, 224, or 280 dp — never e.g. 130 dp.
pub(super) const MENU_WIDTH_STEP_DP: f32 = 56.0;

/// Snaps a desired `PopupMenu` panel width up to the 56 dp step grid
/// (WP-27-2/F29).
///
/// The result is the smallest multiple of [`MENU_WIDTH_STEP_DP`] that
/// is `>= desired_dp` (with a sub-pixel epsilon so a panel already
/// sitting exactly on a step does not jump to the next one),
/// clamped into `112..=280` dp. Non-finite input resolves to the
/// 112 dp floor. Only [`Md3MenuKind::PopupMenu`] panels step — the
/// caller gates on `Md3MenuKind::clamps_width`.
#[must_use]
pub(super) const fn menu_stepped_width_dp(desired_dp: f32) -> f32 {
    if !desired_dp.is_finite() {
        return MENU_MIN_WIDTH_DP;
    }
    let steps = ((desired_dp - 0.01) / MENU_WIDTH_STEP_DP).ceil();
    let stepped = steps * MENU_WIDTH_STEP_DP;
    if stepped < MENU_MIN_WIDTH_DP {
        MENU_MIN_WIDTH_DP
    } else if stepped > MENU_MAX_WIDTH_DP {
        MENU_MAX_WIDTH_DP
    } else {
        stepped
    }
}

/// Material Icons glyph of the closed dropdown caret.
pub(super) const ARROW_DROP_DOWN_GLYPH: &str = "\u{E5C5}";

/// Visual density of a Material Design 3 menu.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3MenuDensity {
    /// Compact baseline menu.
    #[default]
    Baseline,
    /// Taller vertical expressive menu.
    VerticalExpressive,
}

impl Md3MenuDensity {
    /// Returns the row gap in logical pixels.
    #[must_use]
    pub const fn gap_dp(self) -> f32 {
        match self {
            Self::Baseline => 0.0,
            Self::VerticalExpressive => 8.0,
        }
    }

    /// Returns the corner radius in logical pixels.
    #[must_use]
    pub const fn corner_radius_dp(self) -> f32 {
        match self {
            Self::Baseline => 4.0,
            Self::VerticalExpressive => 12.0,
        }
    }
}

/// Colour treatment of a Material Design 3 menu.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3MenuStyle {
    /// Standard surface treatment.
    #[default]
    Standard,
    /// Higher-emphasis vibrant surface treatment.
    Vibrant,
}

impl Md3MenuStyle {
    /// Returns the surface role for this menu style.
    #[must_use]
    pub const fn background_token(self) -> SemanticToken {
        match self {
            Self::Standard => SemanticToken::SurfaceContainer,
            Self::Vibrant => SemanticToken::SecondaryContainer,
        }
    }
}

/// Anchor that positions a menu relative to its trigger or pointer.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Md3MenuAnchor {
    /// The menu is anchored to its declared parent entity.
    #[default]
    Parent,
    /// The menu is anchored to a specific dropdown trigger entity.
    Entity(Entity),
    /// The menu is a context menu opened at a pointer position.
    Cursor(Vec2),
}

impl Md3MenuAnchor {
    /// Returns `true` when this is a cursor-anchored context menu.
    #[must_use]
    pub const fn is_context_menu(self) -> bool {
        matches!(self, Self::Cursor(_))
    }

    /// Returns `true` when this is a dropdown menu.
    #[must_use]
    pub const fn is_dropdown(self) -> bool {
        matches!(self, Self::Parent | Self::Entity(_))
    }
}

/// One entry in a Material Design 3 menu.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; flags mirror independent Flutter options"
)]
pub struct Md3MenuItem {
    /// Stable item identifier.
    pub id: String,
    /// Visible label.
    pub label: String,
    /// Whether the item ignores activation.
    pub disabled: bool,
    /// Whether the item is marked selected.
    pub selected: bool,
    /// Whether a divider follows this item.
    pub divider_after: bool,
    /// Optional leading icon name (`MenuItemButton.leadingIcon`).
    pub leading_icon: Option<String>,
    /// Optional trailing icon name (`MenuItemButton.trailingIcon`).
    pub trailing_icon: Option<String>,
    /// Optional keyboard shortcut label shown before the trailing icon.
    pub shortcut: Option<String>,
    /// Whether the item opens a submenu.
    ///
    /// A submenu entry paints Flutter's directional chevron affordance in
    /// the trailing slot when no explicit trailing icon is set.
    pub submenu: bool,
    /// Child entries opened as a submenu panel when the item is hovered or
    /// activated (`SubmenuButton`, `menu_anchor.dart:1750`).
    pub children: Vec<Self>,
    /// Per-item hover-open delay for this item's submenu panel in
    /// milliseconds (WP-27-2/F35, Flutter `SubmenuButton.hoverOpenDelay`,
    /// `menu_anchor.dart:1771,1882-1892`).
    ///
    /// `None` inherits the menu surface's
    /// [`Md3MenuState::hover_open_delay_secs`]. Stored in whole milliseconds
    /// so the item type stays `Eq`.
    pub hover_open_delay_ms: Option<u32>,
}

impl Md3MenuItem {
    /// Creates an enabled, unselected item without a divider.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            disabled: false,
            selected: false,
            divider_after: false,
            leading_icon: None,
            trailing_icon: None,
            shortcut: None,
            submenu: false,
            children: Vec::new(),
            hover_open_delay_ms: None,
        }
    }

    /// Disables activation of the item.
    #[must_use]
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Marks the item as selected.
    #[must_use]
    pub const fn selected(mut self) -> Self {
        self.selected = true;
        self
    }

    /// Inserts a divider after the item.
    #[must_use]
    pub const fn divider_after(mut self) -> Self {
        self.divider_after = true;
        self
    }

    /// Sets the leading icon name.
    #[must_use]
    pub fn leading_icon(mut self, icon: impl Into<String>) -> Self {
        self.leading_icon = Some(icon.into());
        self
    }

    /// Sets the trailing icon name.
    #[must_use]
    pub fn trailing_icon(mut self, icon: impl Into<String>) -> Self {
        self.trailing_icon = Some(icon.into());
        self
    }

    /// Sets the shortcut label.
    #[must_use]
    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Marks the item as opening a submenu.
    #[must_use]
    pub const fn submenu(mut self) -> Self {
        self.submenu = true;
        self
    }

    /// Sets the submenu entries opened by this item (and marks it a submenu
    /// entry, painting the directional chevron).
    #[must_use]
    pub fn submenu_items(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        self.children = children.into_iter().collect();
        self.submenu = true;
        self
    }

    /// Returns `true` when the item carries submenu entries.
    #[must_use]
    pub const fn has_children(&self) -> bool {
        !self.children.is_empty()
    }

    /// Sets this item's hover-open delay in seconds (Flutter
    /// `SubmenuButton.hoverOpenDelay`, `menu_anchor.dart:1771`): the submenu
    /// panel opens only after the pointer has rested on the row this long,
    /// and leaving the row first cancels the opening.
    ///
    /// Non-finite or negative input collapses to an immediate (`0 ms`)
    /// opening. Wins over the menu-level delay.
    #[must_use]
    pub fn hover_open_delay_secs(mut self, delay_secs: f32) -> Self {
        self.hover_open_delay_ms = Some(hover_delay_ms_from_secs(delay_secs));
        self
    }

    /// Sets this item's hover-open delay in whole milliseconds; see
    /// [`Self::hover_open_delay_secs`].
    #[must_use]
    pub const fn hover_open_delay_ms(mut self, delay_ms: u32) -> Self {
        self.hover_open_delay_ms = Some(delay_ms);
        self
    }

    /// Effective hover-open delay in seconds for this item.
    ///
    /// Uses the per-item value when set, otherwise the menu surface delay
    /// `menu_delay_secs`. Non-finite or negative inputs resolve to `0.0`
    /// (open immediately, the Flutter `Duration.zero` default,
    /// `menu_anchor.dart:1892`).
    #[must_use]
    pub fn resolved_hover_open_delay_secs(&self, menu_delay_secs: f32) -> f32 {
        self.hover_open_delay_ms.map_or_else(
            || positive_or(menu_delay_secs, 0.0),
            |delay_ms| crate::u32_to_f32(delay_ms) / 1000.0,
        )
    }
}

/// Converts a hover-open delay in seconds to whole milliseconds
/// (negative/non-finite input collapses to `0`), saturating at
/// `u32::MAX` milliseconds.
fn hover_delay_ms_from_secs(delay_secs: f32) -> u32 {
    if !delay_secs.is_finite() || delay_secs <= 0.0 {
        return 0;
    }
    let ms = (delay_secs * 1000.0).round();
    if ms >= crate::u32_to_f32(u32::MAX) {
        u32::MAX
    } else {
        #[allow(
            clippy::cast_sign_loss,
            clippy::cast_possible_truncation,
            reason = "range-checked into 0..=u32::MAX above"
        )]
        let ms = ms as u32;
        ms
    }
}

/// Runtime state of a Material Design 3 menu.
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity state; flags mirror independent Flutter MenuAnchor options"
)]
pub struct Md3MenuState {
    /// Visual density.
    pub density: Md3MenuDensity,
    /// Colour treatment.
    pub style: Md3MenuStyle,
    /// Whether the surface is currently open.
    pub open: bool,
    /// Stack of item indices that lead to the active submenu.
    pub submenu_stack: Vec<usize>,
    /// Anchor used for dropdown or context placement.
    pub anchor: Md3MenuAnchor,
    /// Menu entries in visual order.
    pub items: Vec<Md3MenuItem>,
    /// Extra gap between entries in logical pixels.
    pub gap_dp: f32,
    /// Whether a divider is drawn after every entry except the last one.
    ///
    /// Applied at spawn, because a live menu does not rebuild its rows.
    pub show_dividers: bool,
    /// Index of the selected entry, if any.
    pub selected_index: Option<usize>,
    /// Effective maximum surface height in logical pixels, or `None`
    /// to size to content.
    ///
    /// The menu display sync owns this field when the menu carries a
    /// viewport-derived cap (see the crate-private
    /// `viewport_max_height_margin_dp` field):
    /// it writes the resolved cap (`min(explicit, viewport - margin)`)
    /// here every frame, so a later window resize re-resolves it. A
    /// host write that differs from the last sync-applied value is
    /// adopted as a new explicit cap.
    pub max_height: Option<f32>,
    /// Explicit host cap in logical pixels (`Md3Menu::max_height`,
    /// `DropdownMenu.menuHeight`, `DropdownButton.menuMaxHeight`), or
    /// `None` when the host set no cap. Kept separate from
    /// [`Self::max_height`] (the effective cap) so a viewport-derived
    /// shrink never destroys the explicit value a later grow needs.
    pub(crate) explicit_max_height: Option<f32>,
    /// Viewport-derived cap margin in logical pixels, or `None` for a
    /// plain menu with no viewport cap.
    ///
    /// `Some(96.0)` for a `DropdownButton` (Flutter caps the menu at
    /// the view height minus two menu-item heights,
    /// `dropdown.dart:409-416`); `Some(0.0)` for a `DropdownMenu`
    /// (Flutter's `MenuAnchor` there reserves no padding and sets no
    /// default maximum size, so the overlay height itself bounds the
    /// panel, `dropdown_menu.dart:1215-1219,1228-1234` together with
    /// `menu_anchor.dart:3407-3411,3665-3672`).
    pub(crate) viewport_max_height_margin_dp: Option<f32>,
    /// Whether the menu ignores user input.
    pub disabled: bool,
    /// Extra placement offset in logical pixels from the anchor
    /// (Flutter `PopupMenuButton.offset`).
    ///
    /// Physical: applied as authored in both directions; see
    /// [`Self::alignment_offset`] for the directional Flutter
    /// `MenuAnchor.alignmentOffset`.
    pub offset: Vec2,
    /// Whether the panel may render wider than its anchor
    /// (Flutter `MenuAnchor.crossAxisUnconstrained`,
    /// `menu_anchor.dart:264`, default `true`).
    ///
    /// When `false` the panel `Node` is capped at the anchor width (see
    /// `menu_panel_width_constraints_dp`).
    pub cross_axis_unconstrained: bool,
    /// Whether a tap on the anchor closes an open menu
    /// (Flutter `MenuAnchor.anchorTapClosesMenu`,
    /// `menu_anchor.dart:260`, default `false`).
    ///
    /// The spawn-time observer on the anchor entity closes the menu on
    /// `Activate` only when this is `true`; it never opens the menu.
    pub anchor_tap_closes_menu: bool,
    /// Directional placement offset from the anchor (Flutter
    /// `MenuAnchor.alignmentOffset`, `menu_anchor.dart:297-317`,
    /// default `Offset.zero`).
    ///
    /// `dx` moves right in LTR and left in RTL, so
    /// [`Self::effective_alignment_offset`] mirrors `dx` under RTL. Added to
    /// the physical [`Self::offset`].
    pub alignment_offset: Vec2,
    /// Whether a `PopupMenu`-kind panel opens over or under its button.
    ///
    /// Flutter's `PopupMenuButton.position` (`popup_menu.dart:1656-1667`)
    /// defaults to [`Md3PopupMenuPosition::Over`]
    /// (`popup_menu_theme.dart:102-106`). Applied only to
    /// [`Md3MenuKind::PopupMenu`] surfaces; other kinds always hang below
    /// their anchor.
    pub popup_position: Md3PopupMenuPosition,
    /// Index of the entry highlighted when the menu opens (Flutter
    /// `PopupMenuButton.initialValue`, `popup_menu.dart:964,1018-1028`).
    ///
    /// The display sync scrolls the panel so this row is visible (see
    /// `initial_menu_scroll_offset_dp`) and the spawn paints it highlighted
    /// like a selected row. `None` (default) opens scrolled to the top with
    /// no initial highlight.
    pub initial_selected_index: Option<usize>,
    /// Transient search highlight as an index into the current
    /// [`Self::items`] list (md-inputs WP-8/T08).
    ///
    /// `DropdownMenu` search computes the first matching entry and
    /// highlights it without narrowing the list (`dropdown_menu.dart:603-629`,
    /// `:1162-1184`). The highlight sync paints this row like a selected row
    /// on popup surfaces; closing the menu clears it. Unlike
    /// [`Self::selected_index`] this is not a committed selection.
    pub highlighted_index: Option<usize>,
    /// Explicit row height in logical pixels, or `None` for the
    /// [`MENU_ITEM_HEIGHT_DP`] default (md-inputs WP-8/T23).
    ///
    /// A `DropdownButton` forwards its `itemHeight` (or the 24 dp dense
    /// height) here. Non-positive or non-finite values resolve to the
    /// default via [`Self::resolved_item_height_dp`].
    pub item_height: Option<f32>,
    /// Whether rows size to their content instead of a fixed height
    /// (md-inputs WP-8/T23).
    ///
    /// `DropdownButton.itemHeight == null` maps here, so row `Node`s carry no
    /// fixed `min_height` and Taffy measures the label. Height estimates for
    /// the open animation still use [`MENU_ITEM_HEIGHT_DP`].
    pub item_height_auto: bool,
    /// Delay in seconds before hovering a submenu entry opens its panel
    /// (WP-27-2/F35, Flutter `SubmenuButton.hoverOpenDelay` default
    /// `Duration.zero`, `menu_anchor.dart:1771,1892`).
    ///
    /// `0.0` opens on hover entry exactly like before; a positive value arms
    /// a per-row timer that opens the panel only after the delay elapses and
    /// is cancelled when the pointer leaves the row first. A per-item
    /// [`Md3MenuItem::hover_open_delay_ms`] wins over this surface default.
    /// Non-finite/negative values resolve to immediate.
    pub hover_open_delay_secs: f32,
}

impl Default for Md3MenuState {
    /// The closed baseline menu; see [`Md3MenuState::new`] (the
    /// `cross_axis_unconstrained` default is `true`, so `Default`
    /// cannot be derived — it would yield `false`).
    fn default() -> Self {
        Self::new()
    }
}

impl Md3MenuState {
    /// Directional alignment offset resolved for `direction`.
    ///
    /// `dx` is mirrored under RTL (Flutter `menu_anchor.dart:3446-3456`),
    /// `dy` passes through. Non-finite components sanitise to `0.0`.
    #[must_use]
    pub const fn effective_alignment_offset(&self, direction: LayoutDirection) -> Vec2 {
        let x = if self.alignment_offset.x.is_finite() {
            direction.mirror_x(self.alignment_offset.x)
        } else {
            0.0
        };
        let y = finite_or(self.alignment_offset.y, 0.0);
        Vec2::new(x, y)
    }

    /// Total placement offset for `direction`.
    ///
    /// The physical [`Self::offset`] plus the directional
    /// [`Self::effective_alignment_offset`]. Non-finite physical components
    /// sanitise to `0.0`.
    #[must_use]
    pub const fn effective_offset(&self, direction: LayoutDirection) -> Vec2 {
        let aligned = self.effective_alignment_offset(direction);
        Vec2::new(
            if self.offset.x.is_finite() {
                self.offset.x + aligned.x
            } else {
                aligned.x
            },
            if self.offset.y.is_finite() {
                self.offset.y + aligned.y
            } else {
                aligned.y
            },
        )
    }

    /// Creates a closed baseline menu with no entries.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            density: Md3MenuDensity::Baseline,
            style: Md3MenuStyle::Standard,
            open: false,
            submenu_stack: Vec::new(),
            anchor: Md3MenuAnchor::Parent,
            items: Vec::new(),
            gap_dp: 0.0,
            show_dividers: false,
            selected_index: None,
            max_height: None,
            explicit_max_height: None,
            viewport_max_height_margin_dp: None,
            disabled: false,
            offset: Vec2::ZERO,
            cross_axis_unconstrained: true,
            anchor_tap_closes_menu: false,
            alignment_offset: Vec2::ZERO,
            popup_position: Md3PopupMenuPosition::Over,
            initial_selected_index: None,
            highlighted_index: None,
            item_height: None,
            item_height_auto: false,
            hover_open_delay_secs: 0.0,
        }
    }

    /// Effective hover-open delay in seconds for `item` on this menu.
    ///
    /// The per-item delay when set, otherwise this menu's
    /// [`Self::hover_open_delay_secs`] (sanitised to `0.0`). See
    /// [`Md3MenuItem::resolved_hover_open_delay_secs`].
    #[must_use]
    pub fn resolved_hover_open_delay_secs(&self, item: &Md3MenuItem) -> f32 {
        item.resolved_hover_open_delay_secs(self.hover_open_delay_secs)
    }

    /// Row height used for panel-height estimates and fixed row `min_height`s.
    ///
    /// The explicit [`Self::item_height`] when finite and positive, otherwise
    /// the 48 dp menu default (`MENU_ITEM_HEIGHT_DP`, `dropdown.dart:36`).
    #[must_use]
    pub const fn resolved_item_height_dp(&self) -> f32 {
        match self.item_height {
            Some(height) if height.is_finite() && height > 0.0 => height,
            _ => MENU_ITEM_HEIGHT_DP,
        }
    }

    /// Sanitises an explicit cap value (`None` for non-finite or
    /// non-positive input, mirroring the builders' `max_height`
    /// guards).
    pub(crate) const fn sanitized_explicit_max_height(cap: Option<f32>) -> Option<f32> {
        match cap {
            Some(height) if height.is_finite() && height > 0.0 => Some(height),
            _ => None,
        }
    }

    /// Effective panel-height cap for a viewport of
    /// `viewport_height_dp`: `min(explicit, viewport - margin)` over
    /// whichever of the two caps the menu carries, or `None` (size to
    /// content) when it carries neither.
    ///
    /// Mirrors Flutter's `DropdownButton` (`dropdown.dart:578-581`:
    /// `min(available - 2 * itemHeight, menuMaxHeight)`) and
    /// `DropdownMenu` (overlay height, additionally bounded by a
    /// `menuHeight` maximum size, `dropdown_menu.dart:1215-1219`).
    /// An unknown viewport height (`0` or non-finite, e.g. a headless
    /// host without a window) resolves to the historical 320 dp
    /// fallback instead of collapsing the panel.
    #[must_use]
    pub(crate) fn resolved_max_height_dp(&self, viewport_height_dp: f32) -> Option<f32> {
        let explicit = Self::sanitized_explicit_max_height(self.explicit_max_height);
        let viewport_cap = self
            .viewport_max_height_margin_dp
            .filter(|margin| margin.is_finite() && *margin >= 0.0)
            .map(|margin| {
                if viewport_height_dp.is_finite() && viewport_height_dp > margin {
                    viewport_height_dp - margin
                } else if viewport_height_dp.is_finite() && viewport_height_dp > 0.0 {
                    // A real but tiny viewport: keep the panel inside
                    // the window instead of Flutter's degenerate
                    // zero-height bound.
                    viewport_height_dp
                } else {
                    FALLBACK_VIEWPORT_CAP_DP
                }
            });
        match (explicit, viewport_cap) {
            (Some(explicit), Some(cap)) => Some(explicit.min(cap)),
            (Some(explicit), None) => Some(explicit),
            (None, Some(cap)) => Some(cap),
            (None, None) => None,
        }
    }

    /// Adds an entry.
    pub fn push_item(&mut self, item: Md3MenuItem) {
        self.items.push(item);
    }

    /// Returns `true` when the menu is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// Returns the depth of the active submenu stack.
    #[must_use]
    pub const fn submenu_depth(&self) -> usize {
        self.submenu_stack.len()
    }

    /// Opens the menu at `anchor` and clears any old submenu stack.
    pub fn open_at(&mut self, anchor: Md3MenuAnchor) {
        self.anchor = anchor;
        self.open = true;
        self.submenu_stack.clear();
    }

    /// Opens the menu.
    pub const fn open(&mut self) {
        self.open = true;
    }

    /// Closes the menu and clears the submenu stack and any transient search
    /// highlight.
    ///
    /// The highlight describes the typing run that just ended, not the next
    /// opening (md-inputs WP-8/T08).
    pub fn close(&mut self) {
        self.open = false;
        self.submenu_stack.clear();
        self.highlighted_index = None;
    }

    /// Enters the submenu at `index`.
    ///
    /// Returns `false` when the menu is closed or disabled, when the index does
    /// not exist, or when the target item is disabled.
    #[must_use]
    pub fn push_submenu(&mut self, index: usize) -> bool {
        if !self.open || self.disabled {
            return false;
        }
        let Some(item) = self.items.get(index) else {
            return false;
        };
        if item.disabled {
            return false;
        }
        self.submenu_stack.push(index);
        true
    }

    /// Leaves the active submenu and returns its item index.
    #[must_use]
    pub fn pop_submenu(&mut self) -> Option<usize> {
        self.submenu_stack.pop()
    }

    /// Returns the index of the active submenu entry.
    #[must_use]
    pub fn active_submenu(&self) -> Option<usize> {
        self.submenu_stack.last().copied()
    }

    /// Returns the entry that is currently selected.
    #[must_use]
    pub fn selected_item(&self) -> Option<&Md3MenuItem> {
        self.items.get(self.selected_index?)
    }

    /// Marks the menu as dismissed and builds the dismissal event.
    #[must_use]
    pub fn dismiss(&mut self, entity: Entity, reason: DismissReason) -> Md3Dismissed {
        self.close();
        Md3Dismissed { entity, reason }
    }

    /// Builds a dismissal event without changing the state.
    #[must_use]
    pub const fn dismissed_event(entity: Entity, reason: DismissReason) -> Md3Dismissed {
        Md3Dismissed { entity, reason }
    }

    /// Foundation portal placement for an entity-anchored panel.
    ///
    /// Below the anchor, aligned to its directional start edge (physical
    /// start in LTR, physical end in RTL), offset by
    /// [`Self::effective_offset`].
    #[must_use]
    pub(crate) const fn portal_placement(
        &self,
        direction: LayoutDirection,
    ) -> OverlayAnchorPlacement {
        OverlayAnchorPlacement::below_start()
            .align(if direction.is_rtl() {
                AnchorAlign::End
            } else {
                AnchorAlign::Start
            })
            .offset(self.effective_offset(direction))
    }
}

/// Index of the menu entry a spawned row represents.
///
/// The menu row list also contains dividers, so a row cannot derive its
/// [`Md3MenuState::items`] index from its position among the children. The
/// native `MenuEvent` observer uses this marker to record the selected entry.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Md3MenuItemIndex(pub(super) usize);

/// Open/close animation state of a menu surface.
///
/// Flutter's `MenuAnchor` runs one controller with a 500 ms opening and
/// 150 ms closing duration (`menu_anchor.dart:92-95`); the panel height,
/// panel opacity, and per-item fades are three `CurvedAnimation`s over that
/// controller.
///
/// `raw` is the linear controller value; the curves in
/// [`menu_height_fraction`], [`menu_opacity_fraction`], and
/// [`menu_item_opacity`] shape it per direction.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Md3MenuTransition {
    /// Menu surface kind (width clamp + opening duration source).
    pub(super) kind: Md3MenuKind,
    /// Opening duration in seconds for this surface's kind.
    pub(super) open_duration_secs: f32,
    /// Closing duration in seconds for this surface's kind.
    pub(super) close_duration_secs: f32,
    /// Last settled panel width in logical pixels, measured from the
    /// laid-out panel while its width was `Auto`. The popup width
    /// animation scales this width by
    /// [`menu_popup_width_fraction`]; `0.0` until first measured.
    pub(super) measured_width_dp: f32,
    /// Base alphas of the panel's elevation shadow styles, captured
    /// while settled. The open/close fade scales them by the same
    /// opacity as the panel surface (Flutter fades the whole
    /// `Material`, shadow included); `shadow_count == 0` until captured.
    pub(super) shadow_base_alpha: [f32; 4],
    /// Number of valid entries in [`Self::shadow_base_alpha`].
    pub(super) shadow_count: u8,
    /// Linear controller value, `1.0` fully open and `0.0` fully closed.
    pub(super) raw: f32,
    /// Wall-clock seconds accrued while the menu sat under a disabled
    /// `TickerMode` gate, applied to `raw` on the resume step
    /// (WP-27-3/C-L16, WP-29-1/ANIM-15).
    pub(super) muted_elapsed_secs: f32,
    /// Settled surface height in logical pixels (content height, capped by
    /// the effective `max_height`); the height animation reveals this
    /// much of the panel. Recomputed from [`Self::uncapped_height_dp`]
    /// whenever the effective cap resolves (spawn, host write, window
    /// resize) so the open/close clip always matches the settled cap.
    pub(super) full_height_dp: f32,
    /// Settled surface height without any cap, in logical pixels
    /// (padding, rows, dividers, gaps as estimated at spawn).
    pub(super) uncapped_height_dp: f32,
    /// Effective cap the display sync last applied to
    /// [`Md3MenuState::max_height`], the panel node, and the scroll
    /// extents. A host write to `max_height` that differs from this
    /// value is adopted as a new explicit cap; the sync's own writes
    /// always match it.
    pub(super) applied_max_height_dp: Option<f32>,
    /// Surface background colour at full opacity.
    pub(super) surface_color: Color,
    /// Surface border colour at full opacity.
    pub(super) border_color: Color,
    /// Highlight fill for selected/initial/search-highlighted popup
    /// rows (`onSurface` at 12 %, `dropdown_menu.dart:943,970-975`):
    /// the display sync repaints row backgrounds from this colour
    /// whenever the highlight moves (md-inputs WP-8/T08).
    pub(super) highlight_color: Color,
    /// Row state-layer fill while hovered (`MenuItemButton` M3 overlay
    /// `onSurface` 8 %, `menu_defaults_m3.g.dart:144-148`; popup items
    /// use the plain `InkWell` hover `onSurface` 4 %,
    /// `theme_data.dart:562`), sRGB-matched over the panel surface.
    pub(super) hover_color: Color,
    /// Row state-layer fill while pressed (`MenuItemButton` M3 overlay
    /// `onSurface` 10 % plus its splash, measured at the nominal 12 %
    /// sRGB blend; popup items paint the `InkWell` highlight/splash
    /// stack, measured near 10 %), sRGB-matched over the panel.
    pub(super) pressed_color: Color,
    /// Row state-layer fill while focused (`MenuItemButton` M3 overlay
    /// `onSurface` 10 %; popup items use the plain `InkWell` focus
    /// colour at 12 %), sRGB-matched over the panel surface.
    pub(super) focused_color: Color,
    /// Panel background role, kept so a theme change can re-resolve
    /// `surface_color` (and the disabled-row backdrop) for the new
    /// scheme instead of keeping the spawn palette.
    pub(super) background_token: SemanticToken,
    /// Explicit builder background colour, if any (paints as a
    /// snapshot surface; the disabled-row backdrop when set).
    pub(super) background_override: Option<Color>,
    /// Resolved surface tint colour, if any.
    pub(super) surface_tint_color: Option<Color>,
    /// Resolved elevation in dp (the surface-tint step).
    pub(super) elevation_dp: f32,
    /// Border role for the vibrant/explicit-side outline, if any.
    pub(super) border_token: Option<SemanticToken>,
    /// Explicit side colour, if any (wins over `border_token`).
    pub(super) side_color: Option<Color>,
    /// Dropdown-kind focus watch (WP-A01): keyboard focus has been inside
    /// the menu or its anchor subtree since the menu opened.
    ///
    /// Focus loss closes an armed dropdown with
    /// [`DismissReason::OutsideClick`](crate::core::events::DismissReason::OutsideClick);
    /// a dropdown opened without focus inside (programmatic or headless
    /// activation) stays open until focus enters and leaves.
    pub(super) focus_was_inside: bool,
    /// Whether the current open run has announced `Md3MenuOpened`.
    ///
    /// The display sync latches it on the closed→open edge (and scrolls the
    /// `initialValue` row into view), then clears it on close so the next
    /// open announces again. Spawned-open menus start latched, so they never
    /// announce a transition nobody observed.
    pub(super) announced_open: bool,
}

/// Per-row fade bookkeeping for the staggered menu item animation.
///
/// Flutter spreads the item fade-ins across the first half of the opening
/// and the fade-outs across the closing run (`menu_anchor.dart:596-625`).
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Md3MenuItemFade {
    /// Item index in visual order.
    pub(super) index: usize,
    /// Text colour alpha at full opacity (disabled rows sit at 38 %).
    pub(super) base_alpha: f32,
}

/// Panel height fraction for a controller `raw` value.
///
/// Forward is `_kMenuPanelHeightForwardCurve = Cubic(.3, 0, 0, 1)`
/// (`menu_anchor.dart:107`); reverse is
/// `_TweenCurve(0.35, 1, curve: FlippedCurve(Easing.emphasizedAccelerate))`
/// (`menu_anchor.dart:111-114`), so a closing panel shrinks to 35 % of its
/// height as it vanishes.
///
/// A `PopupMenu` panel instead follows the popup route: its controller
/// is linear forward and `Interval(0, 2/3)` in reverse
/// (`popup_menu.dart:44-45,995-1001`), and the panel height is
/// `Interval(0, unit * item_count)` of that curved value with
/// `unit = 1 / (item_count + 1.5)` (`popup_menu.dart:772-774`); the
/// panel stays at full height until the curved value drops below the
/// interval end, then shrinks to nothing at the end of the close.
pub(super) fn menu_height_fraction(
    raw: f32,
    opening: bool,
    kind: Md3MenuKind,
    count: usize,
) -> f32 {
    if kind == Md3MenuKind::PopupMenu {
        let unit = 1.0 / (usize_to_f32(count) + 1.5);
        let v = menu_popup_curved_value(raw, opening);
        return interval_progress(v, 0.0, unit * usize_to_f32(count));
    }
    if opening {
        sample_cubic([0.3, 0.0, 0.0, 1.0], raw)
    } else {
        let flipped = 1.0 - EasingToken::EmphasizedAccelerate.sample(1.0 - raw.clamp(0.0, 1.0));
        0.65f32.mul_add(flipped, 0.35)
    }
}

/// Popup panel width fraction for a controller `raw` value:
/// `Interval(0, unit)` of the route's curved value with
/// `unit = 1 / (count + 1.5)` (`popup_menu.dart:772`), so the panel
/// reaches full width in the first `unit` of the curved run and the
/// visible box grows from the panel's left edge (the layout delegate
/// positions the width-factored box at the button's left,
/// `popup_menu.dart:849-867`).
pub(super) fn menu_popup_width_fraction(raw: f32, opening: bool, count: usize) -> f32 {
    let unit = 1.0 / (usize_to_f32(count) + 1.5);
    interval_progress(menu_popup_curved_value(raw, opening), 0.0, unit)
}

/// The popup route's curved animation value for a controller `raw`:
/// linear forward, `Interval(0, 2/3)` in reverse
/// (`popup_menu.dart:44-45,995-1001`).
fn menu_popup_curved_value(raw: f32, opening: bool) -> f32 {
    let raw = raw.clamp(0.0, 1.0);
    if opening {
        raw
    } else {
        interval_progress(raw, 0.0, 2.0 / 3.0)
    }
}

/// Panel opacity fraction for a controller `raw` value.
///
/// Forward is `Interval(0, 50/500)` — fully opaque after the first 50 ms of
/// the 500 ms opening (`menu_anchor.dart:118`). Reverse is
/// `FlippedCurve(Interval(100/150, 1))` (`menu_anchor.dart:121`).
///
/// A `PopupMenu` panel fades over `Interval(0, 1/3)` of the route's
/// curved value (`popup_menu.dart:771`).
pub(super) fn menu_opacity_fraction(raw: f32, opening: bool, kind: Md3MenuKind) -> f32 {
    if kind == Md3MenuKind::PopupMenu {
        return interval_progress(menu_popup_curved_value(raw, opening), 0.0, 1.0 / 3.0);
    }
    if opening {
        interval_progress(raw, 0.0, 50.0 / 500.0)
    } else {
        // `FlippedCurve(Interval(100/150, 1))` (`menu_anchor.dart:121`):
        // a flipped curve evaluates `1 - curve(1 - t)`, so the panel
        // stays fully opaque until `raw` drops below 1/3, then fades to 0
        // as `raw` reaches 0. Evaluating the interval at `raw` instead would
        // invert the fade (opaque at the end of the close).
        1.0 - interval_progress(1.0 - raw.clamp(0.0, 1.0), 100.0 / 150.0, 1.0)
    }
}

/// Opacity of item `index` of `count` for a controller `raw` value.
///
/// Forward intervals start at `index * 0.5 / (count - 1)` and last half the
/// run; reverse intervals start at `index * (1/3) / (count - 1)` and last a
/// third of the run (`menu_anchor.dart:596-625`).
///
/// A `PopupMenu` item fades over `Interval((index + 1) * unit,
/// (index + 1) * unit + 1.5 * unit)` of the route's curved value with
/// `unit = 1 / (count + 1.5)`, in both directions (the per-item
/// `CurvedAnimation` carries no reverse curve,
/// `popup_menu.dart:708-714`).
pub(super) fn menu_item_opacity(
    raw: f32,
    opening: bool,
    index: usize,
    count: usize,
    kind: Md3MenuKind,
) -> f32 {
    if kind == Md3MenuKind::PopupMenu {
        let unit = 1.0 / (usize_to_f32(count) + 1.5);
        let start = unit * usize_to_f32(index + 1);
        let end = 1.5f32.mul_add(unit, start).min(1.0);
        return interval_progress(menu_popup_curved_value(raw, opening), start, end);
    }
    if count <= 1 {
        return 1.0;
    }
    let denominator = usize_to_f32(count - 1);
    if opening {
        let begin = usize_to_f32(index) * 0.5 / denominator;
        interval_progress(raw, begin, begin + 0.5)
    } else {
        let begin = usize_to_f32(index) * (1.0 / 3.0) / denominator;
        interval_progress(raw, begin, begin + 1.0 / 3.0)
    }
}

/// Nominal `(hovered, pressed, focused)` `onSurface` alphas for a row
/// state layer, per surface kind: `MenuItemButton` M3 overlays are
/// 8 % / 10 % / 10 % (`menu_defaults_m3.g.dart:140-151`; the pressed
/// paint stacks the splash over the 10 % overlay and measures at the
/// 12 % sRGB blend), while a `PopupMenuItem` is a plain `InkWell`
/// (hover 4 % `theme_data.dart:562`, focus 12 %).
pub(super) const fn menu_row_state_alphas(kind: Md3MenuKind) -> (f32, f32, f32) {
    match kind {
        Md3MenuKind::PopupMenu => (0.04, 0.10, 0.12),
        Md3MenuKind::MenuAnchor | Md3MenuKind::Dropdown | Md3MenuKind::DropdownMenu => {
            (0.08, 0.12, 0.10)
        }
    }
}

/// Resolves the `(highlighted, hovered, pressed, focused)` row fills
/// for one panel: each is `on_surface` at its nominal alpha, solved
/// so Bevy's linear blend over `backdrop` (the tinted panel surface)
/// lands on Flutter's sRGB blend.
pub(super) fn menu_row_colors(
    kind: Md3MenuKind,
    on_surface: Color,
    backdrop: Color,
) -> (Color, Color, Color, Color) {
    let (hover, pressed, focused) = menu_row_state_alphas(kind);
    (
        srgb_matched_color(on_surface, backdrop, 0.12),
        srgb_matched_color(on_surface, backdrop, hover),
        srgb_matched_color(on_surface, backdrop, pressed),
        srgb_matched_color(on_surface, backdrop, focused),
    )
}

#[cfg(test)]
mod tests {
    use super::{
        Md3MenuItem, Md3MenuKind, initial_menu_scroll_offset_dp, menu_elevation_level_for_dp,
        menu_height_fraction, menu_item_opacity, menu_opacity_fraction, menu_popup_width_fraction,
        menu_stepped_width_dp,
    };
    use crate::foundations::elevation::ElevationLevel;

    #[test]
    fn closing_opacity_is_flipped_interval_not_inverted() {
        // Re-audit M4: `FlippedCurve(Interval(100/150, 1))`
        // (`menu_anchor.dart:121`) keeps the panel opaque until raw
        // drops below 1/3, then fades to 0 at raw 0. The previous
        // `1 - interval(raw, 2/3, 1)` vanished at close start and
        // reappeared while shrinking.
        assert!((menu_opacity_fraction(1.0, false, Md3MenuKind::MenuAnchor) - 1.0).abs() < 1e-6);
        assert!((menu_opacity_fraction(0.75, false, Md3MenuKind::MenuAnchor) - 1.0).abs() < 1e-6);
        assert!((menu_opacity_fraction(0.5, false, Md3MenuKind::MenuAnchor) - 1.0).abs() < 1e-6);
        assert!((menu_opacity_fraction(0.25, false, Md3MenuKind::MenuAnchor) - 0.75).abs() < 1e-6);
        assert!(menu_opacity_fraction(0.0, false, Md3MenuKind::MenuAnchor).abs() < 1e-6);
        // Forward leg unchanged: `Interval(0, 50/500)`.
        assert!(menu_opacity_fraction(0.0, true, Md3MenuKind::MenuAnchor).abs() < 1e-6);
        assert!((menu_opacity_fraction(0.05, true, Md3MenuKind::MenuAnchor) - 0.5).abs() < 1e-6);
        assert!((menu_opacity_fraction(0.1, true, Md3MenuKind::MenuAnchor) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn popup_curves_follow_the_popup_route_intervals() {
        // Flutter `_PopupMenu`: linear route forward, `Interval(0, 2/3)`
        // reverse; height `Interval(0, n/(n+1.5))`, panel opacity
        // `Interval(0, 1/3)`, item `i` over
        // `((i+1)u, (i+1)u + 1.5u)` with `u = 1/(n+1.5)`
        // (`popup_menu.dart:44-45,708-774,995-1001`). Three items:
        // u = 1/4.5, height interval ends at 2/3.
        let kind = Md3MenuKind::PopupMenu;
        // Opening at raw 1/6 (50 ms of 300 ms): height 25 %, panel
        // opacity 50 %, first item mid-fade ((1/6 - u) / 1.5u = 0.75…
        // (0.1667-0.2222) <0 so item 0 has not started: 0).
        assert!((menu_height_fraction(1.0 / 6.0, true, kind, 3) - 0.25).abs() < 1e-6);
        // Width factor `Interval(0, unit)`: 75 % at raw 1/6, full from
        // raw 2/9 on.
        assert!((menu_popup_width_fraction(1.0 / 6.0, true, 3) - 0.75).abs() < 1e-6);
        assert!((menu_popup_width_fraction(0.5, true, 3) - 1.0).abs() < 1e-6);
        assert!((menu_opacity_fraction(1.0 / 6.0, true, kind) - 0.5).abs() < 1e-6);
        assert!(menu_item_opacity(1.0 / 6.0, true, 0, 3, kind).abs() < 1e-6);
        // Opening at raw 0.5 (150 ms): height 75 %, opacity full,
        // item 0 nearly in (83 %), item 1 just starting (17 %), item
        // 2 not started.
        assert!((menu_height_fraction(0.5, true, kind, 3) - 0.75).abs() < 1e-6);
        assert!((menu_opacity_fraction(0.5, true, kind) - 1.0).abs() < 1e-6);
        let item0 = menu_item_opacity(0.5, true, 0, 3, kind);
        assert!(
            (0.8..0.87).contains(&item0),
            "item 0 nearly in, got {item0}"
        );
        let item1 = menu_item_opacity(0.5, true, 1, 3, kind);
        assert!(
            (0.13..0.2).contains(&item1),
            "item 1 just starting, got {item1}"
        );
        assert!(menu_item_opacity(0.5, true, 2, 3, kind).abs() < 1e-6);
        // Closing: raw 0.5 of the 300 ms reverse curves to 0.75, so
        // the panel is still at full height and only the last item
        // has begun to fade.
        assert!((menu_height_fraction(0.5, false, kind, 3) - 1.0).abs() < 1e-6);
        assert!((menu_opacity_fraction(0.5, false, kind) - 1.0).abs() < 1e-6);
        assert!((menu_item_opacity(0.5, false, 0, 3, kind) - 1.0).abs() < 1e-6);
        let closing_last = menu_item_opacity(0.5, false, 2, 3, kind);
        assert!(
            (0.2..0.35).contains(&closing_last),
            "last item fading first, got {closing_last}"
        );
        // Durations: popup route 300 ms both ways; a `DropdownMenu`
        // panel is instant (`animated: false`).
        assert_eq!(kind.close_duration_secs(), 0.3);
        assert_eq!(Md3MenuKind::DropdownMenu.open_duration_secs(), 0.0);
        assert_eq!(Md3MenuKind::DropdownMenu.close_duration_secs(), 0.0);
    }

    #[test]
    fn popup_width_snaps_up_to_the_56dp_step_grid() {
        // Flutter `IntrinsicWidth(stepWidth: 56)` inside the
        // 112–280 dp clamp (`popup_menu.dart:45-47,759-763`): widths
        // snap up to 112/168/224/280, never e.g. 130.
        let cases = [
            (0.0, 112.0),
            (100.0, 112.0),
            (112.0, 112.0),
            (113.0, 168.0),
            (130.0, 168.0),
            (168.0, 168.0),
            (200.0, 224.0),
            (224.0, 224.0),
            (240.0, 280.0),
            (280.0, 280.0),
            (281.0, 280.0),
            (999.0, 280.0),
            (f32::NAN, 112.0),
        ];
        for (desired, expected) in cases {
            assert_eq!(
                menu_stepped_width_dp(desired),
                expected,
                "desired={desired}"
            );
        }
        // Per-item hover delay wins over the menu delay; unset items
        // inherit it; garbage resolves to immediate (Flutter
        // `Duration.zero`, `menu_anchor.dart:1892`).
        let item = Md3MenuItem::new("a", "A").hover_open_delay_secs(0.25);
        assert_eq!(item.resolved_hover_open_delay_secs(0.5), 0.25);
        let plain = Md3MenuItem::new("b", "B");
        assert_eq!(plain.resolved_hover_open_delay_secs(0.5), 0.5);
        assert_eq!(plain.resolved_hover_open_delay_secs(-1.0), 0.0);
        assert_eq!(plain.resolved_hover_open_delay_secs(f32::NAN), 0.0);
    }

    #[test]
    fn elevation_dp_rounds_to_nearest_level() {
        // Flutter `PopupMenuButton.elevation` is a free dp
        // (`popup_menu.dart:965`); levels are 0/1/3/6/8/12 dp.
        let cases = [
            (-4.0, ElevationLevel::Level0),
            (0.0, ElevationLevel::Level0),
            (1.0, ElevationLevel::Level1),
            (3.0, ElevationLevel::Level2),
            (6.0, ElevationLevel::Level3),
            (8.0, ElevationLevel::Level4),
            (12.0, ElevationLevel::Level5),
            (99.0, ElevationLevel::Level5),
            (f32::NAN, ElevationLevel::Level2),
        ];
        for (dp, expected) in cases {
            assert_eq!(menu_elevation_level_for_dp(dp), expected, "dp={dp}");
        }
    }

    #[test]
    fn initial_scroll_matches_ensure_visible_math() {
        // 10 rows of 48 dp, no gap/divider: content 480 dp.
        let items: Vec<Md3MenuItem> = (0..10)
            .map(|index| Md3MenuItem::new(format!("item-{index}"), "Entry"))
            .collect();
        // Row 2 (96..144) already fits a 200 dp viewport: no scroll.
        assert_eq!(
            initial_menu_scroll_offset_dp(&items, 2, 0.0, 200.0, 48.0),
            0.0
        );
        // Row 6 (288..336) scrolls just enough to reveal its bottom.
        assert_eq!(
            initial_menu_scroll_offset_dp(&items, 6, 0.0, 200.0, 48.0),
            136.0
        );
        // The last row clamps at the maximum scroll (480 - 200).
        assert_eq!(
            initial_menu_scroll_offset_dp(&items, 9, 0.0, 200.0, 48.0),
            280.0
        );
        // Out-of-range selections never scroll.
        assert_eq!(
            initial_menu_scroll_offset_dp(&items, 10, 0.0, 200.0, 48.0),
            0.0
        );

        // A divider after row 0 and an 8 dp gap shift later rows:
        // row 2 top = (48 + 16 + 8) + (48 + 8) = 128.
        let items: Vec<Md3MenuItem> = vec![
            Md3MenuItem::new("a", "A").divider_after(),
            Md3MenuItem::new("b", "B"),
            Md3MenuItem::new("c", "C"),
        ];
        assert_eq!(
            initial_menu_scroll_offset_dp(&items, 2, 8.0, 100.0, 48.0),
            76.0
        );

        // Dense 24 dp rows (`dropdown.dart:37` `_kDenseButtonHeight`):
        // row 6 top = 144, bottom 168, so a 150 dp viewport scrolls 18.
        let items: Vec<Md3MenuItem> = (0..10)
            .map(|index| Md3MenuItem::new(format!("item-{index}"), "Entry"))
            .collect();
        assert_eq!(
            initial_menu_scroll_offset_dp(&items, 6, 0.0, 150.0, 24.0),
            18.0
        );
    }
}

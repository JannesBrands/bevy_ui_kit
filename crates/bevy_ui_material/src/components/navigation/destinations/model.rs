//! Shared destination data, styles, markers, and dimension constants.

use crate::core::assets::Md3IconId;
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::ElevationLevel;
use crate::foundations::shape::ShapeSpec;
use crate::foundations::state_property::Md3StateProperty;
use crate::foundations::typography::TypeScaleToken;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::prelude::EntityEvent;
use bevy_ui_foundation::{DragStartBehavior, MouseCursor, ScrollPhysics};

/// Minimum number of destinations supported by a navigation bar.
pub const NAVIGATION_BAR_MIN_DESTINATIONS: usize = 3;

/// Maximum number of destinations supported by a navigation bar.
pub const NAVIGATION_BAR_MAX_DESTINATIONS: usize = 5;

/// Height of a navigation bar in density-independent pixels.
pub const NAVIGATION_BAR_HEIGHT_DP: f32 = 80.0;

/// Minimum number of destinations supported by a navigation rail.
pub const NAVIGATION_RAIL_MIN_DESTINATIONS: usize = 3;

/// Maximum number of destinations supported by a navigation rail.
pub const NAVIGATION_RAIL_MAX_DESTINATIONS: usize = 7;

/// Width of a collapsed navigation rail in density-independent pixels.
pub const NAVIGATION_RAIL_COLLAPSED_WIDTH_DP: f32 = 80.0;

/// Width of an expanded navigation rail in density-independent pixels.
pub const NAVIGATION_RAIL_EXPANDED_WIDTH_DP: f32 = 256.0;

/// Top spacer above a rail's destination group in density-independent
/// pixels (Flutter's `_verticalSpacer = SizedBox(height: 8.0)`,
/// `navigation_rail.dart:1179`, applied at `:561`).
pub const NAVIGATION_RAIL_TOP_SPACER_DP: f32 = 8.0;

/// Height of one rail destination without a visible label, in dp.
///
/// Flutter's `_RailDestination` with `labelType: none` stacks a 6 dp
/// spacer, the 32 dp indicator, and a 6 dp spacer
/// (`navigation_rail.dart:740-768`, spacing constant at `:1181`), so
/// destinations pitch 44 dp with no extra group gap. An extended
/// destination is the same 44 dp icon part with the label beside it
/// (`:787-820`).
pub const NAVIGATION_RAIL_DESTINATION_HEIGHT_DP: f32 = 44.0;

/// Height of a collapsed rail destination whose label is shown, in dp.
///
/// The 32 dp indicator, the 4 dp M3 icon/label gap
/// (`_verticalIconLabelSpacingM3`, `:1180`), the 16 dp `labelMedium`
/// line, and the 12 dp bottom spacing (`_verticalDestinationSpacingM3`,
/// `:1181`) of the `selected`/`all` branches
/// (`navigation_rail.dart:822-938`).
pub const NAVIGATION_RAIL_COLLAPSED_LABEL_DESTINATION_HEIGHT_DP: f32 = 64.0;

/// Width of a navigation drawer in density-independent pixels.
///
/// Flutter's `Drawer` renders at 304 dp (`Drawer._kWidth`).
pub const NAVIGATION_DRAWER_WIDTH_DP: f32 = 304.0;

/// Horizontal tile padding of a navigation drawer in density-independent
/// pixels.
///
/// Flutter's `NavigationDrawer` defaults to
/// `tilePadding: EdgeInsets.symmetric(horizontal: 12.0)`.
pub const NAVIGATION_DRAWER_TILE_PADDING_DP: f32 = 12.0;

/// Height of a navigation-drawer header in density-independent pixels.
///
/// Flutter's `DrawerHeader` is `_kDrawerHeaderHeight = 160.0 + 1.0` dp high;
/// the extra pixel is the edge of the bottom divider.
pub const NAVIGATION_DRAWER_HEADER_HEIGHT_DP: f32 = 161.0;

/// Trailing margin of a navigation-drawer header in density-independent
/// pixels (`DrawerHeader.margin = EdgeInsets.only(bottom: 8.0)`).
pub const NAVIGATION_DRAWER_HEADER_MARGIN_DP: f32 = 8.0;

/// Horizontal inset a drawer header retains inside the crate's drawer
/// after the drawer builder's reduction (WP-8, N-26).
///
/// A standalone header carries Flutter's full 16 dp inset
/// (`EdgeInsets.fromLTRB(16, 16, 16, 8)`); the drawer body contributes
/// [`NAVIGATION_DRAWER_TILE_PADDING_DP`] (12 dp), so the attached header
/// keeps the remaining 4 dp and the effective inset stays 16 dp.
pub const NAVIGATION_DRAWER_HEADER_INLINE_INSET_DP: f32 = 16.0 - NAVIGATION_DRAWER_TILE_PADDING_DP;

/// Vertical top padding of a navigation-drawer header in density-independent
/// pixels.
pub const NAVIGATION_DRAWER_HEADER_TOP_PADDING_DP: f32 = 16.0;

/// Vertical bottom padding of a navigation-drawer header in density-independent
/// pixels.
pub const NAVIGATION_DRAWER_HEADER_BOTTOM_PADDING_DP: f32 = 8.0;

/// Edge length of a user-accounts drawer header's current-account picture
/// in density-independent pixels.
///
/// Flutter defaults `currentAccountPictureSize` to `Size.square(72.0)`
/// (`material/user_accounts_drawer_header.dart:296`).
pub const NAVIGATION_DRAWER_HEADER_PICTURE_DP: f32 = 72.0;

/// Edge length of another account's picture in a user-accounts drawer
/// header in density-independent pixels.
///
/// Flutter defaults `otherAccountsPicturesSize` to `Size.square(40.0)`
/// (`material/user_accounts_drawer_header.dart:297`); at most three other
/// accounts are shown (`:43`).
pub const NAVIGATION_DRAWER_HEADER_OTHER_PICTURE_DP: f32 = 40.0;

/// Settle duration of a sliding navigation drawer in seconds.
///
/// Flutter's `DrawerController` settles over `_kBaseSettleDuration = 246 ms`
/// (`drawer.dart:68`).
pub const NAVIGATION_DRAWER_SETTLE_SECS: f32 = 0.246;

/// Width of a closed drawer's edge-drag strip in density-independent pixels.
///
/// Flutter's `DrawerController` collapses a dismissed drawer to a translucent
/// gesture detector `_kEdgeDragWidth = 20.0` dp wide (`drawer.dart:62`,
/// `:663-679`).
pub const NAVIGATION_DRAWER_EDGE_DRAG_WIDTH_DP: f32 = 20.0;

/// Height of a navigation or drawer item in density-independent pixels.
pub const NAVIGATION_ITEM_HEIGHT_DP: f32 = 56.0;

/// Gap between a navigation-bar destination's indicator and its label.
///
/// Flutter's M3 `NavigationBar` has no flex gap: the 4 dp separation is the
/// label's default `labelPadding` top edge (`navigation_bar.dart:270-273`,
/// `_NavigationBarDefaultsM3.labelPadding`). The crate keeps that gap on the
/// item column, so the label extent used by the icon-shift delegate math
/// adds it back.
pub(super) const NAVIGATION_BAR_LABEL_GAP_DP: f32 = 4.0;

/// Opacity of the M3 scrim token (`ColorScheme.scrim`, 32 %).
///
/// Kept as the named token for surfaces whose barrier is the M3 scrim
/// itself (the modal navigation rail).
pub const NAVIGATION_SCRIM_OPACITY: f32 = 0.32;

/// Default nominal opacity of a modal drawer scrim.
///
/// Flutter's M3 drawer default is `ColorScheme.scrim` at 32 %
/// (`material/drawer.dart:751-756`,
/// `generated/drawer_defaults_m3.g.dart:20`), multiplied by the
/// reveal progress at runtime (`drawer.dart:757-758`).
/// `Colors.black54` is only the Material 2 fallback. The painted
/// alpha is re-solved against the scheme surface per progress (see
/// the scrim sync system), so this nominal is not the linear alpha.
///
/// Hosts override it per drawer via `Md3NavigationDrawer::scrim_alpha`
/// or an explicit `Md3NavigationDrawerScrimStyle` colour (kept
/// verbatim).
pub const NAVIGATION_DRAWER_SCRIM_OPACITY: f32 = 0.32;

/// Content height of a text-only or icon-only tab (Flutter `_kTabHeight`).
///
/// The strip adds the raw layout indicator weight on top
/// (`TabBar.preferredSize`, `material/tabs.dart:1516`), so the default
/// strip is [`TABS_HEIGHT_DP`].
pub const TAB_HEIGHT_DP: f32 = 46.0;

/// Default height of a tab strip in density-independent pixels: the 46 dp
/// tab content plus `TabBar`'s default raw `indicatorWeight` of 2 dp
/// (Flutter `tabs.dart:1020`, `:1516`).
pub const TABS_HEIGHT_DP: f32 = 48.0;

/// Content height of an icon-and-label tab (Flutter `_kTextAndIconTabHeight`).
///
/// The strip adds the raw layout indicator weight on top, so the default
/// icon-and-label strip is 74 dp.
pub const TABS_ICON_LABEL_HEIGHT_DP: f32 = 72.0;

/// Edge length of a tab icon in density-independent pixels.
pub const TAB_ICON_SIZE_DP: f32 = 24.0;

/// Painted weight of a label-size primary tab indicator in dp: Flutter's
/// `_TabsPrimaryDefaultsM3.indicatorWeight(label)` (`material/tabs.dart:2862-2867`).
/// Tab-size primary indicators paint at 2 dp instead.
pub const TABS_PRIMARY_INDICATOR_HEIGHT_DP: f32 = 3.0;

/// Height of the secondary tab active indicator in density-independent pixels.
pub const TABS_SECONDARY_INDICATOR_HEIGHT_DP: f32 = 2.0;

/// Fallback width of a primary tab active indicator in dp.
///
/// Used only before the first measurement (spawn and unmeasured-layout
/// resets): Flutter has no 24 dp tab-size bar — its tab branch spans the
/// whole tab slot (`material/tabs.dart:606-629`), and its label branch
/// takes the measured label width (`:610-618`).
pub const TABS_PRIMARY_INDICATOR_MIN_WIDTH_DP: f32 = 24.0;

/// Horizontal label padding of one tab in density-independent pixels.
///
/// Flutter's `kTabLabelPadding` (`material/constants.dart:54`), which
/// `TabBar` applies around every tab unless `labelPadding` overrides it
/// (`material/tabs.dart:1974`) (md-nav WP-12, NAV-10).
pub const TAB_LABEL_PADDING_DP: f32 = 16.0;

/// Bottom icon margin of a primary icon-and-label tab in density-independent
/// pixels (`_TabsPrimaryDefaultsM3.iconMargin`, `material/tabs.dart:2872`;
/// md-nav WP-12, NAV-14).
pub const TAB_ICON_MARGIN_PRIMARY_DP: f32 = 2.0;

/// Bottom icon margin of a secondary icon-and-label tab, in dp.
///
/// Md-nav WP-12 (NAV-14): the WP-12 plan keeps the 10 dp margin
/// (`_TabsDefaultsM2.iconMargin`,
/// `material/tabs.dart:2785`) for secondary strips; hosts wanting
/// Flutter's M3 primary margin (2 dp, `tabs.dart:2872`) on a secondary
/// strip pass `icon_margin_dp(2.0)`.
pub const TAB_ICON_MARGIN_SECONDARY_DP: f32 = 10.0;

/// Width assumed for one tab in density-independent pixels while its real
/// width has not been measured yet (headless layout estimation in
/// `tab_layout`).
///
/// This is deliberately *not* a `Node` minimum width any more (md-nav WP-12,
/// re-audit NAV-08): Flutter lays fixed tabs out as `Expanded` slots with no
/// minimum (`material/tabs.dart:2109-2111`) and scrollable tabs at their
/// intrinsic width, so the spawned tab `min_width` defaults to `0` (see
/// [`Md3TabsStyle::resolved_min_width_dp`]).
///
/// Hosts that want a floor on a scrollable strip pass `min_width_dp`
/// explicitly. The constant is retained for the unmeasured-layout fallback
/// and for back-compat.
pub const TAB_MIN_WIDTH_DP: f32 = 90.0;

/// Leading inset of a scrollable strip with
/// [`Md3TabAlignment::StartOffset`] in density-independent pixels
/// (Flutter's `_kStartOffset`, `material/tabs.dart:32`).
///
/// Flutter adds this to the scroll view's padding (`tabs.dart:2141-2144`)
/// but *not* to the centred scroll target: `_tabScrollOffset`
/// (`tabs.dart:1802-1818`) adds only `TabBar.padding`'s start inset, so
/// the active tab rests half this inset right of the viewport centre.
pub(super) const TAB_START_OFFSET_DP: f32 = 52.0;

/// Maximum number of characters displayed in a destination badge.
pub const MD3_BADGE_MAX_CHARS: usize = 4;

/// Formats a raw destination badge for display (md-nav WP-2, N-35).
///
/// Numeric badges follow Flutter's `Badge` counter rule: `0` hides the
/// badge, `1..=99` renders the number, and anything above `99` renders
/// `99+`. Non-numeric text is kept verbatim but capped at
/// [`MD3_BADGE_MAX_CHARS`] characters; an empty result hides the badge.
#[must_use]
pub fn format_badge_text(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(count) = trimmed.parse::<u64>() {
        return match count {
            0 => None,
            1..=99 => Some(count.to_string()),
            _ => Some("99+".to_owned()),
        };
    }
    let text: String = trimmed.chars().take(MD3_BADGE_MAX_CHARS).collect();
    (!text.is_empty()).then_some(text)
}

/// Localised `Tab <index> of <total>` position text (md-nav WP-2, N-27).
///
/// Flutter localises this phrase (`tabLabel` in
/// `material_localizations.dart`); the crate's built-in label table has no
/// templated entry, so German gets its phrase (`Tab x von y`) and every
/// other locale falls back to English.
pub(super) fn tab_position_description(
    locale: &bevy_ui_foundation::date::Locale,
    index: usize,
    total: usize,
) -> String {
    if locale.language() == "de" {
        format!("Tab {} von {total}", index + 1)
    } else {
        format!("Tab {} of {total}", index + 1)
    }
}

/// One navigation destination rendered by a bar, rail, or drawer.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3NavigationDestination {
    /// Stable application-defined identifier.
    pub id: u32,
    /// Visible and accessible label.
    pub label: String,
    /// Material Symbols icon identifier.
    pub icon: Md3IconId,
    /// Alternative glyph shown while the destination is selected.
    ///
    /// Mirrors Flutter's `NavigationDestination.selectedIcon`: when set, the
    /// destination swaps from [`Self::icon`] to this glyph on selection.
    /// Flutter's selected codepoint is the *filled* counterpart of the
    /// outline resting glyph (`Icons.home` vs `Icons.home_outlined`);
    /// Material Symbols carries both designs in one codepoint, so while
    /// this glyph is on show the destination paints it at `FILL 1` — the
    /// same rule `IconButton.selectedIcon` applies. Passing the same id
    /// as [`Self::icon`] therefore gives the outline→filled swap.
    pub selected_icon: Option<Md3IconId>,
    /// Optional badge text, truncated to [`MD3_BADGE_MAX_CHARS`].
    pub badge: Option<String>,
    /// Optional tooltip text (md-nav WP-2, F-12).
    ///
    /// For a navigation bar this is the text of the MD3 tooltip shown on
    /// hover and long press, defaulting to [`Self::label`] when `None` and
    /// disabled when `Some("")` (Flutter's `NavigationDestination.tooltip`,
    /// `navigation_bar.dart:432-438,619-620`); the navigation rail and
    /// drawer keep Flutter's tooltip-free destinations. Independently of
    /// the painted tooltip, a set value is also the destination's
    /// accessibility description at spawn.
    pub tooltip: Option<String>,
    /// Whether the destination ignores activation and renders dimmed.
    ///
    /// Flutter's `NavigationDestination(enabled: false)` /
    /// `NavigationDrawerDestination(enabled: false)` block taps and dim the
    /// icon/label to 38 % `onSurface` (`navigation_bar_defaults_m3.g.dart:37,57`).
    pub disabled: bool,
    /// Pre-spawned host-built content entity (md-nav WP-13, NAV-F4).
    ///
    /// Flutter destinations carry arbitrary widgets in their icon slot:
    ///
    /// - `NavigationDestination.icon` is a `Widget`
    ///   (`material/navigation_bar.dart:389-419`) painted over a
    ///   `NavigationIndicator` in a centred `Stack` (`:471-497`).
    /// - `NavigationRailDestination.icon`/`selectedIcon` are `Widget`s with
    ///   the indicator behind them
    ///   (`material/navigation_rail.dart:1131-1172`).
    /// - `NavigationDrawerDestination.icon` is likewise a `Widget`
    ///   (`material/navigation_drawer.dart:219-256`, `:284-297`).
    ///
    /// This field is the crate's entity-slot analogue: when set, spawn
    /// reparents the entity under the destination's content slot (inside the
    /// pill for bar/rail layouts, in the icon slot of the drawer row) *instead
    /// of* the icon glyph and the visible text label, so the host owns the
    /// whole depiction.
    ///
    /// The entity keeps its own `Node` layout — the builder neither restyles
    /// nor resizes it — and should be `Pickable::IGNORE` at its root if
    /// pointer presses must reach the destination button, exactly like the
    /// crate's own icon nodes.
    ///
    /// The selection pill, state layer, badge, and the accessibility
    /// label/description on the item root (still fed by [`Self::label`]) are
    /// unchanged, and the custom content is always visible regardless of the
    /// bar/rail label behaviour; the [`Self::selected_icon`] glyph swap does
    /// not apply while custom content is set.
    ///
    /// Each entity can be placed in one destination only: `Some` on a second
    /// destination reparents it there, and the destination tree owns it
    /// afterwards.
    ///
    /// Despawning the destination (or a surface that respawns its
    /// destinations, like the adaptive scaffold's hard swap) despawns the
    /// entity with it, exactly like `Md3DrawerEntry::Custom` entries and
    /// tab-bar-view pages.
    pub custom_widget: Option<Entity>,
}

impl Md3NavigationDestination {
    /// Creates a destination without a badge.
    #[must_use]
    pub fn new(id: u32, label: impl Into<String>, icon: Md3IconId) -> Self {
        Self {
            id,
            label: label.into(),
            icon,
            selected_icon: None,
            badge: None,
            tooltip: None,
            disabled: false,
            custom_widget: None,
        }
    }

    /// Sets the glyph shown while the destination is selected.
    #[must_use]
    pub fn selected_icon(mut self, icon: Md3IconId) -> Self {
        self.selected_icon = Some(icon);
        self
    }

    /// Adds a badge, formatted by [`format_badge_text`]: a zero count hides
    /// the badge, counts above 99 render as `99+`, and non-numeric text is
    /// truncated to [`MD3_BADGE_MAX_CHARS`] characters.
    #[must_use]
    pub fn with_badge(mut self, badge: impl Into<String>) -> Self {
        self.badge = format_badge_text(&badge.into());
        self
    }

    /// Sets the tooltip text shown on hover/long press (bar destinations)
    /// and carried as the accessibility description. An empty string
    /// disables the painted tooltip.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Returns the badge text as rendered, after [`format_badge_text`].
    ///
    /// Spawn applies the same formatting, so a struct-literal badge that
    /// bypassed [`Self::with_badge`] is still normalised on screen.
    #[must_use]
    pub fn badge_text(&self) -> Option<String> {
        self.badge.as_deref().and_then(format_badge_text)
    }

    /// Enables or disables the destination.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Returns `true` when the destination carries a visible badge.
    #[must_use]
    pub fn has_badge(&self) -> bool {
        self.badge_text().is_some()
    }

    /// Returns `true` when the destination ignores activation.
    #[must_use]
    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Sets the pre-spawned host-built content `entity` for this
    /// destination (md-nav WP-13, NAV-F4; see [`Self::custom_widget`]).
    ///
    /// The entity is reparented under the destination's content slot at
    /// spawn, mirroring `Md3TabSpec::custom` for tabs; the host owns its
    /// `Node` size/position. The destination's `id`, accessible `label`,
    /// badge, tooltip, and disabled state keep their usual meaning.
    #[must_use]
    pub const fn custom(mut self, entity: Entity) -> Self {
        self.custom_widget = Some(entity);
        self
    }

    /// Returns `true` when the destination renders host-built custom
    /// content instead of its icon glyph and visible label.
    #[must_use]
    pub const fn has_custom(&self) -> bool {
        self.custom_widget.is_some()
    }

    /// Returns the pre-spawned custom content entity, if any.
    #[must_use]
    pub const fn custom_entity(&self) -> Option<Entity> {
        self.custom_widget
    }
}

/// One entry of a navigation drawer's scrollable list (WP-8, N-25).
///
/// Mirrors Flutter's `NavigationDrawer.children` slot list: destinations,
/// dividers, and arbitrary custom entities interleaved in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Md3DrawerEntry {
    /// A selectable destination.
    Destination(Md3NavigationDestination),
    /// A 1 dp `outlineVariant` divider with 8 dp vertical spacing.
    Divider,
    /// An arbitrary pre-spawned entity tree.
    Custom(Entity),
}

/// Label visibility of a collapsed navigation rail.
///
/// Mirrors Flutter's `NavigationRailLabelType` (`material/navigation_rail.dart`):
/// an extended rail always shows its labels, while a collapsed rail follows
/// this rule.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3NavigationRailLabelType {
    /// No label is shown while the rail is collapsed.
    #[default]
    None,
    /// Only the selected destination shows its label.
    Selected,
    /// Every destination shows its label.
    All,
}

impl Md3NavigationRailLabelType {
    /// Every label type in stable declaration order.
    pub const ALL: [Self; 3] = [Self::None, Self::Selected, Self::All];

    /// Returns `true` when a destination in `selected` state renders its label.
    #[must_use]
    pub const fn shows_label(self, selected: bool) -> bool {
        match self {
            Self::None => false,
            Self::Selected => selected,
            Self::All => true,
        }
    }
}

/// Per-instance configuration of a navigation bar.
///
/// Flutter resolves each `NavigationBar` property through
/// `NavigationBarThemeData` before its M3 defaults; the crate keeps the
/// resolved values on the bar root so runtime systems can repaint with the
/// same configuration.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3NavigationBarStyle {
    /// Container role of the bar.
    pub background: SemanticToken,
    /// Fill role of the active indicator.
    pub indicator: SemanticToken,
    /// Height of the bar in density-independent pixels.
    pub height_dp: f32,
    /// Type scale of the destination labels.
    pub label_style: TypeScaleToken,
    /// Active-indicator corner geometry
    /// (`NavigationBarThemeData.indicatorShape`, WP-31/NAV-01); `None`
    /// keeps the pill radius (half the indicator height).
    pub indicator_shape: Option<ShapeSpec>,
    /// Continuous bar elevation in dp
    /// (`NavigationBarThemeData.elevation`, WP-31/NAV-01); `None`
    /// keeps the M3 shadow-free bar.
    pub elevation_dp: Option<f32>,
    /// Shadow colour (`NavigationBarThemeData.shadowColor`).
    pub shadow_color: Option<Color>,
    /// Surface tint colour (`NavigationBarThemeData.surfaceTintColor`).
    pub surface_tint_color: Option<Color>,
    /// Destination state overlay (`NavigationBarThemeData.overlayColor`),
    /// carried for the state-layer sync.
    pub overlay_color: Option<Md3StateProperty<Color>>,
    /// Destination label top padding in dp
    /// (`NavigationBarThemeData.labelPadding`, WP-31/NAV-01).
    pub label_padding_dp: Option<f32>,
    /// Selected destination icon colour resolved from the theme icon
    /// property / legacy bottom-bar theme at spawn.
    pub selected_icon_color: Option<SemanticToken>,
    /// Unselected destination icon colour (see
    /// [`Self::selected_icon_color`]).
    pub unselected_icon_color: Option<SemanticToken>,
    /// Selected destination label colour resolved at spawn.
    pub selected_label_color: Option<SemanticToken>,
    /// Unselected destination label colour resolved at spawn.
    pub unselected_label_color: Option<SemanticToken>,
}

impl Default for Md3NavigationBarStyle {
    fn default() -> Self {
        Self {
            background: SemanticToken::SurfaceContainer,
            indicator: SemanticToken::SecondaryContainer,
            height_dp: NAVIGATION_BAR_HEIGHT_DP,
            label_style: TypeScaleToken::LabelMedium,
            indicator_shape: None,
            elevation_dp: None,
            shadow_color: None,
            surface_tint_color: None,
            overlay_color: None,
            label_padding_dp: None,
            selected_icon_color: None,
            unselected_icon_color: None,
            selected_label_color: None,
            unselected_label_color: None,
        }
    }
}

/// Per-instance configuration of a navigation rail.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3NavigationRailStyle {
    /// Collapsed width in density-independent pixels.
    pub min_width_dp: f32,
    /// Extended width in density-independent pixels.
    pub min_extended_width_dp: f32,
    /// Label visibility while collapsed.
    pub label_type: Md3NavigationRailLabelType,
    /// Whether the selected destination paints its active indicator pill.
    pub use_indicator: bool,
    /// Fill role of the active indicator.
    pub indicator: SemanticToken,
    /// Container role of the rail surface.
    pub background: SemanticToken,
    /// Elevation of the rail surface.
    pub elevation: ElevationLevel,
    /// Active-indicator corner geometry
    /// (`NavigationRailThemeData.indicatorShape`, WP-31/NAV-01);
    /// `None` keeps the pill radius.
    pub indicator_shape: Option<ShapeSpec>,
    /// Continuous rail elevation in dp
    /// (`NavigationRailThemeData.elevation` double); wins over
    /// [`Self::elevation`] at spawn when set.
    pub elevation_dp: Option<f32>,
    /// Selected destination label type scale
    /// (`NavigationRailThemeData.selectedLabelTextStyle`).
    pub selected_label_style: Option<TypeScaleToken>,
    /// Unselected destination label type scale
    /// (`NavigationRailThemeData.unselectedLabelTextStyle`).
    pub unselected_label_style: Option<TypeScaleToken>,
    /// Selected destination icon colour role
    /// (`NavigationRailThemeData.selectedIconTheme` colour part).
    pub selected_icon_color: Option<SemanticToken>,
    /// Unselected destination icon colour role
    /// (`NavigationRailThemeData.unselectedIconTheme` colour part).
    pub unselected_icon_color: Option<SemanticToken>,
}

impl Default for Md3NavigationRailStyle {
    fn default() -> Self {
        Self {
            min_width_dp: NAVIGATION_RAIL_COLLAPSED_WIDTH_DP,
            min_extended_width_dp: NAVIGATION_RAIL_EXPANDED_WIDTH_DP,
            label_type: Md3NavigationRailLabelType::None,
            use_indicator: true,
            indicator: SemanticToken::SecondaryContainer,
            background: SemanticToken::Surface,
            elevation: ElevationLevel::Level0,
            indicator_shape: None,
            elevation_dp: None,
            selected_label_style: None,
            unselected_label_style: None,
            selected_icon_color: None,
            unselected_icon_color: None,
        }
    }
}

/// Fill role of one navigation active indicator.
///
/// Attached to every indicator pill (and to drawer items, which are their own
/// pill) so selection repaints use the owner's configured role instead of a
/// hard-coded `secondaryContainer`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3NavigationIndicatorStyle {
    /// Indicator fill role.
    pub token: SemanticToken,
    /// Indicator corner geometry (`indicatorShape` theme slots,
    /// WP-31/NAV-01); `None` keeps the pill radius.
    pub shape: Option<ShapeSpec>,
}

impl Default for Md3NavigationIndicatorStyle {
    fn default() -> Self {
        Self {
            token: SemanticToken::SecondaryContainer,
            shape: None,
        }
    }
}

/// Which edge a navigation drawer docks to (WP-10, F-09).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3NavigationDrawerPlacement {
    /// Docks to the start edge (left in LTR), Flutter's default.
    #[default]
    Start,
    /// Docks to the end edge (right in LTR).
    End,
}

impl Md3NavigationDrawerPlacement {
    /// Every placement in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Start, Self::End];

    /// Returns `true` for [`Self::End`].
    #[must_use]
    pub const fn is_end(self) -> bool {
        matches!(self, Self::End)
    }

    /// Returns `true` when the drawer docks to the physical left edge
    /// under `rtl` (RTL mirrors the start edge to the right).
    #[must_use]
    pub const fn docks_left(self, rtl: bool) -> bool {
        matches!(self, Self::Start) != rtl
    }
}

/// How a navigation drawer reveals its panel while it settles or is
/// dragged (md-nav WP-15, NAV-13; md-nav WP-21-1, NAV-01).
///
/// Flutter reveals the panel through `Align(widthFactor: _controller.value)`
/// between an outer align at the docked edge and an inner align at the
/// opposite edge (`material/drawer.dart:721-730`, `:642-645`), so the
/// allocated width — and with it the visible panel — grows from the docked
/// edge instead of the panel sliding across the surface.
///
/// The default [`Self::Translation`] paints exactly that inner-align
/// geometry: constant layout width, translated by the remaining width,
/// so the panel's docked-edge side stays flush with the revealed edge
/// while the content keeps its full size (parity #346).
///
/// [`Self::WidthFactor`] mirrors the allocation on the panel `Node`
/// itself instead: the surface sync writes `progress × width_dp` into
/// the node's `width`/`max_width`, so Taffy re-lays the content out in
/// the factored width (no scale distortion, no slide translation).
/// [`Self::Squeeze`] (`UiTransform.scale.x = progress` at constant layout
/// width, which paints the content squeezed) remains available too.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3NavigationDrawerRevealMode {
    /// The panel grows from the docked edge through its allocated
    /// width (`Align(widthFactor:)`; md-nav WP-21-1, NAV-01):
    /// `Node.width = progress × width_dp` with the content re-laid out
    /// in the factored width.
    WidthFactor,
    /// The panel slides in from the docked edge by translating by the
    /// remaining width at constant layout width 304 dp (crate default:
    /// it paints Flutter's inner-align geometry, parity #346).
    #[default]
    Translation,
    /// The panel squeezes open from the docked edge: `scale.x` follows
    /// the reveal progress at constant layout width (content paints
    /// squeezed, unlike [`Self::WidthFactor`]'s re-layout).
    Squeeze,
}

impl Md3NavigationDrawerRevealMode {
    /// Every reveal mode in stable declaration order.
    pub const ALL: [Self; 3] = [Self::WidthFactor, Self::Translation, Self::Squeeze];

    /// Returns `true` for [`Self::WidthFactor`].
    #[must_use]
    pub const fn is_width_factor(self) -> bool {
        matches!(self, Self::WidthFactor)
    }

    /// Returns `true` for [`Self::Translation`].
    #[must_use]
    pub const fn is_translation(self) -> bool {
        matches!(self, Self::Translation)
    }

    /// Returns `true` for [`Self::Squeeze`].
    #[must_use]
    pub const fn is_squeeze(self) -> bool {
        matches!(self, Self::Squeeze)
    }
}

/// Configured modal scrim appearance of a navigation drawer (WP-10, N-23).
///
/// Attached to the drawer root by the builder; the runtime scrim spawn
/// and the scrim sync read it so a drawer opened after spawn darkens
/// exactly like an initially-open one.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3NavigationDrawerScrimStyle {
    /// Scrim alpha before the open-progress multiplier.
    pub alpha: f32,
    /// Scrim colour; `None` is black.
    pub color: Option<Color>,
}

impl Default for Md3NavigationDrawerScrimStyle {
    fn default() -> Self {
        Self {
            alpha: NAVIGATION_DRAWER_SCRIM_OPACITY,
            color: None,
        }
    }
}

/// Barrier behaviour of an open modal navigation drawer.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationDrawerBarrier {
    /// Whether activating the scrim dismisses the drawer.
    ///
    /// Mirrors Flutter's `DrawerController.drawerBarrierDismissible`.
    pub dismissible: bool,
}

impl Default for Md3NavigationDrawerBarrier {
    fn default() -> Self {
        Self { dismissible: true }
    }
}

/// Emitted when the account-details affordance of a drawer header is activated.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3NavigationDrawerDetailsPressed {
    /// The header entity that owns the details affordance.
    pub entity: Entity,
}

/// How the tab active indicator animates between tabs.
///
/// Mirrors Flutter's `TabIndicatorAnimation` (`material/tabs.dart`).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TabIndicatorAnimation {
    /// The indicator rect lerps between adjacent tabs (piecewise, so a
    /// multi-tab jump passes through every intermediate tab).
    #[default]
    Linear,
    /// The indicator stretches asymmetrically: the leading edge accelerates
    /// (`1 - cos(f·π/2)`) while the trailing edge decelerates (`sin(f·π/2)`),
    /// mirroring `_IndicatorPainter._applyElasticEffect`.
    Elastic,
}

/// Alias matching the crate's `Md3Tabs*` naming for the indicator animation.
pub type Md3TabsIndicatorAnimation = Md3TabIndicatorAnimation;

impl Md3TabIndicatorAnimation {
    /// Every indicator animation in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Linear, Self::Elastic];

    /// Returns `true` for [`Self::Elastic`].
    #[must_use]
    pub const fn is_elastic(self) -> bool {
        matches!(self, Self::Elastic)
    }
}

/// Size the tab active indicator is trimmed to.
///
/// Mirrors Flutter's `TabBarIndicatorSize` (`material/tabs.dart`): `Tab`
/// spans the whole tab slot for both variants, `Label` trims to the
/// measured label width (WP-7, N-16); both deflate only by
/// `indicatorPadding` (`material/tabs.dart:610-629`).
///
/// The size also selects the default [`Md3TabIndicatorAnimation`] the way
/// Flutter does.
///
/// With no explicit size, primary strips default to `Label`
/// (`_TabsPrimaryDefaultsM3.indicatorSize`, `material/tabs.dart:2798`) and
/// secondary strips to `Tab` (`_TabsSecondaryDefaultsM3.indicatorSize`,
/// `material/tabs.dart:2877`); see [`Md3TabsStyle::resolved_indicator_size`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TabIndicatorSize {
    /// The indicator spans the tab (secondary default; explicit opt-in
    /// for primary strips).
    #[default]
    Tab,
    /// The indicator is trimmed to the label (primary default); Flutter
    /// defaults this to the elastic animation.
    Label,
}

impl Md3TabIndicatorSize {
    /// Every indicator size in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Tab, Self::Label];

    /// Returns the animation Flutter defaults to for this size.
    #[must_use]
    pub const fn default_animation(self) -> Md3TabIndicatorAnimation {
        match self {
            Self::Label => Md3TabIndicatorAnimation::Elastic,
            Self::Tab => Md3TabIndicatorAnimation::Linear,
        }
    }
}

/// Horizontal alignment of a tab strip (WP-7, N-18).
///
/// Mirrors Flutter's `TabBar.tabAlignment` (`material/tabs.dart`).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TabAlignment {
    /// Tabs share the strip width evenly / pack from the start.
    #[default]
    Fill,
    /// The tab group is centred in the strip.
    Center,
    /// Tabs pack from the start edge with no offset (Flutter
    /// `TabAlignment.start`, `material/tabs.dart`); the Md3 gallery passes
    /// this explicitly for its scrollable strips.
    Start,
    /// Scrollable strips start 52 dp in from the start edge
    /// (Flutter's default for scrollable bars).
    StartOffset,
}

impl Md3TabAlignment {
    /// Every alignment in stable declaration order.
    pub const ALL: [Self; 4] = [Self::Fill, Self::Center, Self::Start, Self::StartOffset];

    /// Resolves the effective alignment: explicit value wins, otherwise
    /// scrollable strips use `StartOffset` and fixed strips `Fill`
    /// (Flutter's defaults).
    #[must_use]
    pub const fn resolved(explicit: Option<Self>, scrollable: bool) -> Self {
        match explicit {
            Some(alignment) => alignment,
            None => {
                if scrollable {
                    Self::StartOffset
                } else {
                    Self::Fill
                }
            }
        }
    }
}

/// Marker on the tab-strip divider line (WP-7, N-17).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TabDivider;

/// Per-instance label colours and geometry of a tab strip.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3TabsStyle {
    /// Overrides the selected label role.
    pub label_color: Option<SemanticToken>,
    /// Overrides the unselected label role.
    pub unselected_label_color: Option<SemanticToken>,
    /// Overrides how the active indicator animates (`TabBar.indicatorAnimation`).
    ///
    /// When `None`, the mode follows the resolved indicator size
    /// ([`Self::resolved_indicator_size`]): elastic for label-size
    /// indicators, linear for tab-size ones (Flutter's size-based default,
    /// `material/tabs.dart:1706-1709`). With neither field set, primary
    /// strips therefore animate elastically and secondary strips linearly.
    pub indicator_animation: Option<Md3TabIndicatorAnimation>,
    /// Size the indicator is trimmed to (`TabBar.indicatorSize`); see
    /// [`Md3TabIndicatorSize`] and [`Self::resolved_indicator_size`].
    pub indicator_size: Option<Md3TabIndicatorSize>,
    /// Overrides the indicator weight in dp (`TabBar.indicatorWeight`,
    /// WP-7 N-15).
    ///
    /// The value is Flutter's *raw* field: it drives the strip height through
    /// [`Self::resolved_layout_indicator_weight`] (default 2 dp; `0`
    /// contributes nothing, as in the gallery's custom-indicator strips).
    ///
    /// The painted bar thickness resolves separately through
    /// [`Self::resolved_indicator_weight`]: the maximum of this value (2 dp
    /// when unset) and the (variant, size) default — 3 dp for label-size
    /// primary, 2 dp otherwise (`material/tabs.dart:1619-1624`).
    pub indicator_weight_dp: Option<f32>,
    /// Overrides the indicator bottom inset in dp (WP-7 N-15); `None` keeps
    /// Flutter's framework default of `0` (the indicator sits on the strip's
    /// bottom edge, `TabBar.indicatorPadding = EdgeInsets.zero`,
    /// `material/tabs.dart:1021`; md-nav WP-12, re-audit NAV-09).
    ///
    /// The Flutter *gallery* passes 12 dp for text tabs and 8 dp for
    /// icon-and-label tabs — pass those values explicitly to reproduce the
    /// gallery strip.
    pub indicator_bottom_dp: Option<f32>,
    /// Overrides the horizontal indicator padding in dp
    /// (`TabBar.indicatorPadding` horizontal component, deflating the
    /// indicator rect on both sides, `material/tabs.dart:619-629`;
    /// md-nav WP-12, NAV-14). `None` resolves to `0`.
    pub indicator_padding_x_dp: Option<f32>,
    /// Overrides the bottom margin around a tab icon in dp
    /// (`Tab.iconMargin`, `material/tabs.dart:154,206-210`; md-nav WP-12,
    /// NAV-14). `None` resolves per variant through
    /// [`Self::resolved_icon_margin_dp`]. A per-tab
    /// `Md3TabSpec::icon_margin_dp` wins over this strip-level value.
    pub icon_margin_dp: Option<f32>,
    /// Overrides the horizontal padding around every tab's content in dp
    /// (`TabBar.labelPadding`, default `kTabLabelPadding` = 16 dp,
    /// `material/tabs.dart:1308,1974`, `material/constants.dart:54`;
    /// md-nav WP-12, re-audit NAV-10). `None` resolves to 16 dp.
    pub label_padding_dp: Option<f32>,
    /// Minimum tab width in dp for *scrollable* strips (md-nav WP-12,
    /// re-audit NAV-08). `None` resolves to `0` (intrinsic width, like
    /// Flutter); fixed strips always resolve to `0` because their
    /// `Expanded` slots have no minimum (`material/tabs.dart:2109-2111`).
    pub min_width_dp: Option<f32>,
    /// Horizontal padding of the strip itself in dp (`TabBar.padding`,
    /// `material/tabs.dart:1017,2141-2144`; md-nav WP-12, NAV-14),
    /// applied as the root node's horizontal padding so scrollable
    /// content (including the start-offset spacer) sits inside it.
    /// `None` resolves to `0`.
    pub padding_horizontal_dp: Option<f32>,
    /// Scroll physics of a scrollable strip (`TabBar.physics`,
    /// `material/tabs.dart:1038,2146-2155`; md-nav WP-12, NAV-15). `None`
    /// resolves to [`ScrollPhysics::Clamping`] (Flutter's non-iOS
    /// default, and the strip's historical behaviour).
    pub scroll_physics: Option<ScrollPhysics>,
    /// Where a strip drag begins (`TabBar.dragStartBehavior`, default
    /// `start`, `material/tabs.dart:1031`; md-nav WP-12, re-audit
    /// NAV-11). `None` resolves to [`DragStartBehavior::Start`].
    pub drag_start_behavior: Option<DragStartBehavior>,
    /// Overrides the divider role (`TabBar.dividerColor`); `None` is
    /// `outlineVariant`, Flutter's M3 default.
    pub divider_color: Option<SemanticToken>,
    /// Divider thickness in dp (default 1.0); `0.0` removes the divider.
    pub divider_height_dp: f32,
    /// Strip-local text scale override (`TabBar.textScaler`, WP-7 N-20);
    /// `None` uses the theme scale.
    pub text_scale: Option<f32>,
    /// Active-indicator fill override
    /// (`TabBarThemeData.indicatorColor`, WP-31/NAV-01); `None` is the
    /// variant's `primary` role.
    pub indicator_color: Option<SemanticToken>,
    /// Selected label type scale (`TabBarThemeData.labelStyle`,
    /// WP-31/NAV-01); `None` is `titleSmall`.
    pub label_style: Option<TypeScaleToken>,
    /// Unselected label type scale
    /// (`TabBarThemeData.unselectedLabelStyle`); `None` is `titleSmall`.
    pub unselected_label_style: Option<TypeScaleToken>,
    /// State overlay colour (`TabBarThemeData.overlayColor`,
    /// WP-31/NAV-01), carried for the state-layer sync.
    pub overlay_color: Option<Color>,
    /// Tab mouse cursor (`TabBarThemeData.mouseCursor`, WP-31/NAV-01);
    /// `None` keeps the clickable default.
    pub mouse_cursor: Option<Md3StateProperty<MouseCursor>>,
    /// Splash clipping radius in dp
    /// (`TabBarThemeData.splashBorderRadius`, WP-31/NAV-01), applied
    /// to every tab slot's corner radius.
    pub splash_border_radius_dp: Option<f32>,
}

impl Default for Md3TabsStyle {
    fn default() -> Self {
        Self {
            label_color: None,
            unselected_label_color: None,
            indicator_animation: None,
            indicator_size: None,
            indicator_weight_dp: None,
            indicator_bottom_dp: None,
            indicator_padding_x_dp: None,
            icon_margin_dp: None,
            label_padding_dp: None,
            min_width_dp: None,
            padding_horizontal_dp: None,
            scroll_physics: None,
            drag_start_behavior: None,
            divider_color: None,
            divider_height_dp: 1.0,
            text_scale: None,
            indicator_color: None,
            label_style: None,
            unselected_label_style: None,
            overlay_color: None,
            mouse_cursor: None,
            splash_border_radius_dp: None,
        }
    }
}

impl Md3TabsStyle {
    /// Resolves the effective indicator size: the explicit value wins,
    /// otherwise primary strips default to label width and secondary
    /// strips to tab width (Flutter's `_TabsPrimaryDefaultsM3` /
    /// `_TabsSecondaryDefaultsM3` `indicatorSize` defaults,
    /// `material/tabs.dart:2798` and `:2877`).
    #[must_use]
    pub const fn resolved_indicator_size(self, variant: Md3TabsVariant) -> Md3TabIndicatorSize {
        match self.indicator_size {
            Some(size) => size,
            None => match variant {
                Md3TabsVariant::Primary => Md3TabIndicatorSize::Label,
                Md3TabsVariant::Secondary => Md3TabIndicatorSize::Tab,
            },
        }
    }

    /// Resolves the effective indicator animation, applying Flutter's
    /// size-based default when no animation was chosen explicitly
    /// (`material/tabs.dart:1706-1709`): label size animates elastically,
    /// tab size linearly. With no explicit size either, the variant
    /// default size above picks the mode (primary → elastic,
    /// secondary → linear).
    #[must_use]
    pub const fn resolved_indicator_animation(
        self,
        variant: Md3TabsVariant,
    ) -> Md3TabIndicatorAnimation {
        match self.indicator_animation {
            Some(animation) => animation,
            None => self.resolved_indicator_size(variant).default_animation(),
        }
    }

    /// Resolves the *layout* indicator weight in dp: the configured raw value
    /// (including `0`), otherwise Flutter's default raw `indicatorWeight` of
    /// 2 dp (`material/tabs.dart:1020`).
    ///
    /// This — not the painted thickness — is what `TabBar.preferredSize` adds
    /// to the tab content height (`tabs.dart:1516`) and what the build pads
    /// below each tab (`tabs.dart:2090`).
    #[must_use]
    pub const fn resolved_layout_indicator_weight(self) -> f32 {
        match self.indicator_weight_dp {
            Some(weight) if weight.is_finite() && weight >= 0.0 => weight,
            _ => 2.0,
        }
    }

    /// Resolves the painted indicator thickness in dp (WP-7, N-15; md-nav
    /// WP-1, NAV-02).
    ///
    /// Flutter's effective weight is the maximum of the configured raw weight
    /// (2 dp when unset, `material/tabs.dart:1020`) and the (variant, resolved
    /// size) default: 3 dp for label-size primary, 2 dp for tab-size primary
    /// and for either secondary size (`material/tabs.dart:1619-1624`,
    /// `:2862-2867`, `:2941`).
    ///
    /// A raw layout weight of `0` therefore still paints the default bar
    /// (3 dp primary-label / 2 dp otherwise), mirroring Flutter strips that
    /// pass a custom indicator with weight 0.
    ///
    /// The weight is a strip-level value in Flutter, so it does not depend on
    /// any single tab carrying a label.
    #[must_use]
    pub const fn resolved_indicator_weight(self, variant: Md3TabsVariant) -> f32 {
        let default_weight = match (variant, self.resolved_indicator_size(variant)) {
            (Md3TabsVariant::Primary, Md3TabIndicatorSize::Label) => 3.0,
            _ => 2.0,
        };
        let configured = match self.indicator_weight_dp {
            Some(weight) if weight.is_finite() && weight >= 0.0 => weight,
            _ => 2.0,
        };
        if configured > default_weight {
            configured
        } else {
            default_weight
        }
    }

    /// Resolves the painted indicator's top-corner radius in dp
    /// (md-nav WP-1, NAV-02): only label-size primary indicators are
    /// rounded, with the effective painted weight as the radius; every
    /// other geometry paints square corners (Flutter's
    /// `primaryWithLabelIndicator` gate, `material/tabs.dart:1625-1635`).
    #[must_use]
    pub const fn resolved_indicator_radius_dp(self, variant: Md3TabsVariant) -> f32 {
        match (variant, self.resolved_indicator_size(variant)) {
            (Md3TabsVariant::Primary, Md3TabIndicatorSize::Label) => {
                self.resolved_indicator_weight(variant)
            }
            _ => 0.0,
        }
    }

    /// Resolves the indicator bottom inset in dp (WP-7, N-15; md-nav WP-12,
    /// re-audit NAV-09).
    ///
    /// The configured value wins; otherwise Flutter's framework default `0`
    /// (`TabBar.indicatorPadding = EdgeInsets.zero`,
    /// `material/tabs.dart:1021`), so the painted bar sits on the strip's
    /// bottom edge above the divider.
    ///
    /// The gallery's 12 dp / 8 dp bottoms are gallery choices, not framework
    /// defaults; pass `indicator_bottom_dp(12.0)` / `(8.0)` for gallery
    /// parity.
    #[must_use]
    pub const fn resolved_indicator_bottom(self) -> f32 {
        match self.indicator_bottom_dp {
            Some(bottom) if bottom.is_finite() && bottom >= 0.0 => bottom,
            _ => 0.0,
        }
    }

    /// Resolves the horizontal indicator padding in dp (md-nav WP-12,
    /// NAV-14): the configured value wins, otherwise `0` (Flutter's
    /// `indicatorPadding` default, `material/tabs.dart:1021`). The
    /// padding deflates the indicator rect on both sides
    /// (`material/tabs.dart:619-629`).
    #[must_use]
    pub const fn resolved_indicator_padding_x_dp(self) -> f32 {
        match self.indicator_padding_x_dp {
            Some(padding) if padding.is_finite() && padding >= 0.0 => padding,
            _ => 0.0,
        }
    }

    /// Resolves the icon bottom margin in dp (md-nav WP-12, NAV-14;
    /// `Tab.iconMargin`, `material/tabs.dart:154,206-210`): the
    /// configured value wins; otherwise primary strips use 2 dp
    /// ([`TAB_ICON_MARGIN_PRIMARY_DP`], `_TabsPrimaryDefaultsM3.iconMargin`,
    /// `tabs.dart:2872`) and secondary strips 10 dp
    /// ([`TAB_ICON_MARGIN_SECONDARY_DP`]) per the WP-12 plan.
    #[must_use]
    pub const fn resolved_icon_margin_dp(self, variant: Md3TabsVariant) -> f32 {
        match self.icon_margin_dp {
            Some(margin) if margin.is_finite() && margin >= 0.0 => margin,
            _ => match variant {
                Md3TabsVariant::Primary => TAB_ICON_MARGIN_PRIMARY_DP,
                Md3TabsVariant::Secondary => TAB_ICON_MARGIN_SECONDARY_DP,
            },
        }
    }

    /// Resolves the horizontal label padding in dp (md-nav WP-12,
    /// re-audit NAV-10): the configured value wins; otherwise Flutter's
    /// `kTabLabelPadding` of 16 dp (`material/constants.dart:54`,
    /// applied at `material/tabs.dart:1974`).
    #[must_use]
    pub const fn resolved_label_padding_dp(self) -> f32 {
        match self.label_padding_dp {
            Some(padding) if padding.is_finite() && padding >= 0.0 => padding,
            _ => TAB_LABEL_PADDING_DP,
        }
    }

    /// Resolves the tab minimum width in dp (md-nav WP-12, re-audit
    /// NAV-08): fixed strips always resolve to `0` (Flutter's `Expanded`
    /// tabs have no minimum width, `material/tabs.dart:2109-2111`, so
    /// they can shrink below any floor); scrollable strips use the
    /// configured value, otherwise `0` (intrinsic width).
    #[must_use]
    pub const fn resolved_min_width_dp(self, scrollable: bool) -> f32 {
        if !scrollable {
            return 0.0;
        }
        match self.min_width_dp {
            Some(width) if width.is_finite() && width >= 0.0 => width,
            _ => 0.0,
        }
    }

    /// Resolves the strip's own horizontal padding in dp (md-nav WP-12,
    /// NAV-14; `TabBar.padding`, `material/tabs.dart:1017`): the
    /// configured value wins, otherwise `0`.
    #[must_use]
    pub const fn resolved_padding_horizontal_dp(self) -> f32 {
        match self.padding_horizontal_dp {
            Some(padding) if padding.is_finite() && padding >= 0.0 => padding,
            _ => 0.0,
        }
    }

    /// Resolves the scrollable strip's physics (md-nav WP-12, NAV-15):
    /// the configured value wins; otherwise [`ScrollPhysics::Clamping`]
    /// (Flutter's default for a non-iOS `TabBar`,
    /// `material/tabs.dart:2146-2155`).
    #[must_use]
    pub const fn resolved_scroll_physics(self) -> ScrollPhysics {
        match self.scroll_physics {
            Some(physics) => physics,
            None => ScrollPhysics::Clamping,
        }
    }

    /// Resolves where a strip drag begins (md-nav WP-12, re-audit
    /// NAV-11): the configured value wins; otherwise
    /// [`DragStartBehavior::Start`] (`TabBar.dragStartBehavior`,
    /// `material/tabs.dart:1031`).
    #[must_use]
    pub const fn resolved_drag_start_behavior(self) -> DragStartBehavior {
        match self.drag_start_behavior {
            Some(behavior) => behavior,
            None => DragStartBehavior::Start,
        }
    }

    /// Resolves the divider role (WP-7, N-17).
    #[must_use]
    pub const fn resolved_divider_token(self) -> SemanticToken {
        match self.divider_color {
            Some(token) => token,
            None => SemanticToken::OutlineVariant,
        }
    }

    /// Resolves the active-indicator fill role (WP-31/NAV-01): the
    /// themed override wins, otherwise the variant's `primary` role.
    #[must_use]
    pub const fn resolved_indicator_token(self, variant: Md3TabsVariant) -> SemanticToken {
        match self.indicator_color {
            Some(token) => token,
            None => variant.indicator_token(),
        }
    }

    /// Resolves a tab label's type scale (WP-31/NAV-01): the
    /// selected/unselected themed style wins per state, otherwise
    /// Flutter's `titleSmall` label default.
    #[must_use]
    pub const fn resolved_label_style(self, selected: bool) -> TypeScaleToken {
        let themed = if selected {
            self.label_style
        } else {
            self.unselected_label_style
        };
        match themed {
            Some(style) => style,
            None => TypeScaleToken::TitleSmall,
        }
    }

    /// Resolves the splash clipping radius in dp (WP-31/NAV-01);
    /// unset/invalid resolves to `0` (square tab slots).
    #[must_use]
    pub const fn resolved_splash_border_radius_dp(self) -> f32 {
        match self.splash_border_radius_dp {
            Some(radius) if radius.is_finite() && radius >= 0.0 => radius,
            _ => 0.0,
        }
    }
}

/// Selection and surface state shared by navigation bars, rails, and drawers.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationState {
    /// Index of the active destination.
    pub selected_index: usize,
    /// Number of destinations, when known (the builders set it from
    /// their item list; `None` leaves [`Self::select`] unbounded, the
    /// pre-count behaviour for hand-built states). Mirrors
    /// `Md3RadioGroupState::count`.
    pub count: Option<usize>,
    /// Whether the navigation rail is expanded.
    pub rail_expanded: bool,
    /// Whether the navigation drawer is open.
    pub drawer_open: bool,
}

impl Md3NavigationState {
    /// Creates a state with `selected_index` and collapsed, closed surfaces.
    #[must_use]
    pub const fn new(selected_index: usize) -> Self {
        Self {
            selected_index,
            count: None,
            rail_expanded: false,
            drawer_open: false,
        }
    }

    /// Returns this state with the destination count set (bounds
    /// [`Self::select`] to the valid index range).
    #[must_use]
    pub const fn with_count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// Returns this state with the rail expansion flag set.
    #[must_use]
    pub const fn with_rail_expanded(mut self, expanded: bool) -> Self {
        self.rail_expanded = expanded;
        self
    }

    /// Returns this state with the drawer flag set.
    #[must_use]
    pub const fn with_drawer_open(mut self, open: bool) -> Self {
        self.drawer_open = open;
        self
    }

    /// Selects `index` and reports whether the selection changed.
    ///
    /// When [`Self::count`] is known the index clamps to the last valid
    /// destination instead of storing an out-of-range selection the
    /// surface sync would paint nowhere.
    pub const fn select(&mut self, index: usize) -> bool {
        let index = match self.count {
            Some(count) if count > 0 => {
                if index >= count {
                    count - 1
                } else {
                    index
                }
            }
            _ => index,
        };
        if self.selected_index == index {
            return false;
        }
        self.selected_index = index;
        true
    }

    /// Sets the rail expansion flag and reports whether it changed.
    pub const fn set_rail_expanded(&mut self, expanded: bool) -> bool {
        if self.rail_expanded == expanded {
            return false;
        }
        self.rail_expanded = expanded;
        true
    }

    /// Sets the drawer flag and reports whether it changed.
    pub const fn set_drawer_open(&mut self, open: bool) -> bool {
        if self.drawer_open == open {
            return false;
        }
        self.drawer_open = open;
        true
    }

    /// Returns `true` when `index` is the active destination.
    #[must_use]
    pub const fn is_selected(self, index: usize) -> bool {
        self.selected_index == index
    }
}

/// Marker component on one rendered navigation destination.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationItem {
    /// Zero-based destination index.
    pub index: usize,
}

/// Visibility rule for navigation-bar destination labels.
///
/// Mirrors Flutter's `NavigationDestinationLabelBehavior`
/// (`material/navigation_bar.dart`). The bar reserves the label's slot in every
/// mode, so switching the behaviour never changes the bar height.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3NavigationLabelBehavior {
    /// Every destination shows its label.
    #[default]
    AlwaysShow,
    /// No destination shows a label.
    AlwaysHide,
    /// Only the selected destination shows its label, animated with the 500 ms
    /// selection animation (`NavigationBar.animationDuration` default).
    OnlyShowSelected,
}

impl Md3NavigationLabelBehavior {
    /// Every label behaviour in stable declaration order.
    pub const ALL: [Self; 3] = [Self::AlwaysShow, Self::AlwaysHide, Self::OnlyShowSelected];

    /// Returns `true` when the label of a destination in `selected` state is
    /// rendered.
    #[must_use]
    pub const fn shows_label(self, selected: bool) -> bool {
        match self {
            Self::AlwaysShow => true,
            Self::AlwaysHide => false,
            Self::OnlyShowSelected => selected,
        }
    }

    /// Returns `true` for [`Self::OnlyShowSelected`], the only mode whose labels
    /// are animated by the selection transition.
    #[must_use]
    pub const fn is_selection_dependent(self) -> bool {
        matches!(self, Self::OnlyShowSelected)
    }
}

/// Marker component on a rendered navigation icon.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationIcon;

/// Marker component on a rendered navigation label.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Md3NavigationLabel;

/// Active indicator of a navigation item or tab.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationIndicator {
    /// Whether the owning item is selected.
    pub selected: bool,
}

/// Active-indicator pill of an *expanded* navigation rail destination.
///
/// Flutter's extended rail wraps the icon in the same `SecondaryContainer`
/// indicator as the collapsed rail when `useIndicator` is enabled (the M3
/// default, `navigation_rail.dart` › `useIndicator` and `_RailDestination`).
///
/// The expanded rail keeps a separate marker because its indicator is a
/// direct child of the row and must not be mistaken for the collapsed icon
/// pill by `NavigationVisuals`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationRailIndicator {
    /// Whether the owning destination is selected.
    pub selected: bool,
}

/// Marker component on a destination badge.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationBadge;

/// Modal scrim belonging to an expanded rail or an open modal drawer.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationScrim {
    /// Surface entity that receives the dismissal.
    pub owner: Entity,
}

/// Closed-drawer edge-drag strip belonging to a navigation drawer.
///
/// Flutter's dismissed `DrawerController` collapses to a translucent 20 dp
/// gesture detector at the start edge (`drawer.dart:663-679`); the crate
/// spawns this strip as a *sibling* of the drawer root (the panel is
/// `Display::None` while dismissed, so a child strip could never be picked)
/// and links it back to its owner like [`Md3NavigationScrim`].
///
/// The strip carries no a11y paint of its own, mirroring Flutter's
/// `excludeFromSemantics: true` edge detector.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3NavigationDrawerEdgeStrip {
    /// Drawer root that receives the drag.
    pub owner: Entity,
    /// Whether opening by edge drag is enabled
    /// (`DrawerController.enableOpenDragGesture`); the surface sync hides the
    /// strip while disabled, and hosts may flip this at runtime.
    pub enabled: bool,
    /// Whether a pointer drag that started on this strip currently owns the
    /// drawer (keeps the strip pickable past the half-way threshold, where
    /// `drawer_open` flips while the finger is still down).
    pub(super) dragging: bool,
}

/// Marker component for a navigation-bar root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationBarMarker;

/// Marker component for a navigation-rail root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationRailMarker;

/// Marker component for a non-scrollable rail's destination-group
/// wrapper (md-nav WP-26-6/NAV-01).
///
/// Flutter wraps the destination group in a `Flexible` whose
/// `Align(alignment: Alignment(0, groupAlignment))` positions it continuously
/// (`navigation_rail.dart:566-568`).
///
/// The wrapper is the `Flexible` equivalent (`flex_grow: 1.0`) between the
/// fixed leading (FAB) slot above and a `trailingAtBottom` slot below, and its
/// first/last children are the alignment spacer pair
/// (`flex_grow` `(a + 1) : (1 - a)`).
///
/// Scrollable rails carry no group wrapper: their group lives in the scroll
/// viewport.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationRailGroup;

/// Marker component for a navigation-drawer root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationDrawerMarker;

/// Marker component on a navigation-drawer header.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3NavigationDrawerHeaderMarker;

/// Marker component for a tab-strip root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TabsMarker;

/// Expansion behaviour of a navigation rail.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3NavigationRailMode {
    /// The rail pushes adjacent content aside when it expands.
    #[default]
    NonModal,
    /// The expanded rail overlays the content behind a scrim.
    Modal,
}

impl Md3NavigationRailMode {
    /// Every rail mode in stable declaration order.
    pub const ALL: [Self; 2] = [Self::NonModal, Self::Modal];

    /// Returns `true` for [`Self::Modal`].
    #[must_use]
    pub const fn is_modal(self) -> bool {
        matches!(self, Self::Modal)
    }
}

/// The two navigation-drawer variants.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3NavigationDrawerVariant {
    /// Permanent drawer that stays inside the layout.
    #[default]
    Standard,
    /// Overlay drawer behind a modal scrim.
    Modal,
}

impl Md3NavigationDrawerVariant {
    /// Every drawer variant in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Standard, Self::Modal];

    /// Returns `true` for [`Self::Modal`].
    #[must_use]
    pub const fn is_modal(self) -> bool {
        matches!(self, Self::Modal)
    }
}

/// Primary or secondary Material Design 3 tab style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TabsVariant {
    /// Primary tabs: label-size 3 dp active indicator by default
    /// (2 dp when the indicator size is explicitly `Tab`).
    #[default]
    Primary,
    /// Secondary tabs with a 2 dp active indicator.
    Secondary,
}

impl Md3TabsVariant {
    /// Every tab variant in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Primary, Self::Secondary];

    /// Returns the variant's default painted indicator weight in dp
    /// (label-size primary / secondary). Prefer
    /// [`Md3TabsStyle::resolved_indicator_weight`], which also honours
    /// the configured weight and the resolved indicator size.
    #[must_use]
    pub const fn indicator_height_dp(self) -> f32 {
        match self {
            Self::Primary => TABS_PRIMARY_INDICATOR_HEIGHT_DP,
            Self::Secondary => TABS_SECONDARY_INDICATOR_HEIGHT_DP,
        }
    }

    /// Returns the indicator role.
    #[must_use]
    pub const fn indicator_token(self) -> SemanticToken {
        match self {
            Self::Primary | Self::Secondary => SemanticToken::Primary,
        }
    }

    /// Returns the label role for the selected or unselected state.
    ///
    /// Primary tabs use the primary role for the selected label; secondary
    /// tabs keep the label on the surface role and rely on the indicator.
    #[must_use]
    pub const fn label_token(self, selected: bool) -> SemanticToken {
        if selected {
            match self {
                Self::Primary => SemanticToken::Primary,
                Self::Secondary => SemanticToken::OnSurface,
            }
        } else {
            SemanticToken::OnSurfaceVariant
        }
    }
}

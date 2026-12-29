//! Navigation bar root: the `CupertinoNavigationBar` builder, the marker
//! components of its spawned subtree, and the title-scaling sync pass.

use super::nav_bar_leading::{
    on_nav_search_section_press, spawn_back_button, spawn_cancel_button, spawn_search_cancel_button,
};
use super::nav_bar_middle::sync_nav_bar_middle_insets;
use super::nav_bar_scroll::{CupertinoNavBarScrollLink, CupertinoNavBarSearchState};
use super::shared::solved_bar_background;
use super::{
    Added, AlignItems, BackgroundColor, ChildOf, Color, Commands, Component, CupertinoBgColor,
    CupertinoDynamicColor, CupertinoNavBarBottomMode, CupertinoNavBarLeadingKind,
    CupertinoThemeData, Entity, FlexDirection, HAIRLINE_DP, JustifyContent,
    NAV_BAR_BACK_BUTTON_WIDTH_DP, NAV_BAR_BORDER_COLOR, NAV_BAR_BOTTOM_PADDING_DP,
    NAV_BAR_EDGE_PADDING_DP, NAV_BAR_HEIGHT_DP, NAV_BAR_ICON_BOX_DP, NAV_BAR_LARGE_TITLE_HEIGHT_DP,
    NAV_BAR_MIDDLE_SPACING_DP, NAV_BAR_SEARCH_FIELD_HEIGHT_DP, Node, ParamSet, Pickable,
    PositionType, Query, Res, UiRect, Val, large_title_font_size, scaled_font_size,
    top_safe_area_node,
};
use crate::components::shared::{
    TextScaleInputs, effective_letter_spacing, effective_line_height, effective_text_style,
    mirror_ui_rect, project_text_color, project_text_font, rtl_row_direction,
    scaled_size_for_factor, spawn_text_styled_with_size, style_binding_color,
    sync_text_style_decorations, write_letter_spacing,
};
use crate::components::text_inputs::CupertinoSearchTextField;
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::theme::CupertinoTextColor;
use accesskit::Role;
use bevy::color::Alpha;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{With, Without};
use bevy::text::{Justify, LetterSpacing, TextColor, TextFont, TextLayout};
use bevy::ui::ComputedNode;
use bevy::ui::Overflow;
use bevy_ui_foundation::{SemanticsProperties, TimedCurve, UiOpacity};

// ── Navigation bar ──────────────────────────────────────────────────────────

/// Marker for the root of a [`CupertinoNavigationBar`] or
/// [`CupertinoSliverNavigationBar`](super::CupertinoSliverNavigationBar).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavigationBarMarker;

/// Marker for the root of a
/// [`CupertinoSliverNavigationBar`](super::CupertinoSliverNavigationBar).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoSliverNavigationBarMarker;

/// Marker for the 44 dp row holding leading, middle, and trailing slots.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarRow;

/// Marker for the leading slot of a navigation bar.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarLeading;

/// Marker for the automatically implied leading back button.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarBackButton;

/// Marker for the centred middle-title overlay.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarMiddle;

/// Marker for the middle-title text.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarTitle;

/// Marker for the trailing actions slot.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarTrailing;

/// Marker for the large-title section of a sliver-style navigation bar.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarLargeTitle;

/// Marker for the bottom hairline painted by a navigation bar.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarHairline;

/// Marker for the previous-page-title label next to the back chevron.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarBackLabel;

/// Marker for a 32 dp icon box wrapping leading/trailing slot content.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarIconBox;

/// Marker for the implied leading "Cancel" button (fullscreen-dialog
/// routes, `cupertino/nav_bar.dart:1999-2010`).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarCancelButton;

/// Which implied affordance a leading button carries; read by the
/// `CupertinoBackRequested` observer so one handler serves both the
/// back chevron and the Cancel button.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarLeadingButtonKind {
    /// Back or Cancel.
    pub kind: CupertinoNavBarLeadingKind,
}

/// Marker for the large-title text node (the font sync's query target).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarLargeTitleText;

/// Marker for the bottom search section of a searchable sliver bar
/// (Flutter's `_InactiveSearchableBottom`/`_ActiveSearchableBottom`
/// slot, `cupertino/nav_bar.dart:2433-2548`).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarSearchSection;

/// Marker for the animated-width Cancel container inside the search
/// section (Flutter's 67 dp cancel slot, `cupertino/nav_bar.dart:89`).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoNavBarSearchCancel;

/// Backdrop-blur parameters of a navigation bar.
///
/// Mirrors Flutter's `_wrapWithBackground` filter
/// (`cupertino/nav_bar.dart:252-258`): sigma 10 dp, enabled only below full
/// alpha and when `enableBackgroundFilterBlur` holds.
///
/// At spawn the parameters are copied into the root's foundation
/// `UiBackdropFilter` spec. `bevy_ui` has no backdrop pass to paint it
/// (translucent fills remain the documented fallback), so a host backdrop pass
/// consumes the spec (see `foundations::backdrop`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoNavBarBackdropBlur {
    /// Blur sigma in dp (Flutter `ImageFilter.blur(sigmaX: 10.0)`).
    pub sigma_dp: f32,
    /// Whether the backdrop blur would be active.
    pub enabled: bool,
}

/// Fluent builder for a Cupertino navigation bar.
///
/// The toolbar row is 44 dp high. The total height grows with a large title,
/// bottom slot, safe area, or search section. The bar is filled with the
/// theme's translucent
/// [`bar_background_color`](CupertinoThemeData::bar_background_color), and
/// separated from the content by a 0.5 dp bottom hairline. The middle title is
/// centred over the whole bar independent of the leading and trailing slots,
/// matching Flutter's centred navigation title.
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "builder options mirror Flutter's independent nav-bar flags"
)]
pub struct CupertinoNavigationBar {
    pub(super) middle: Option<String>,
    pub(super) large_title: Option<String>,
    pub(super) leading: Option<Entity>,
    back_button: bool,
    pub(super) trailing: Vec<Entity>,
    pub(super) background_color: Option<CupertinoDynamicColor>,
    pub(super) border_color: Option<CupertinoDynamicColor>,
    pub(super) apply_safe_area: bool,
    pub(super) bottom: Option<Entity>,
    pub(super) padding: Option<UiRect>,
    pub(super) stretch: bool,
    pub(super) previous_page_title: Option<String>,
    pub(super) implies_leading: bool,
    pub(super) scroll_entity: Option<Entity>,
    pub(super) leading_kind: Option<CupertinoNavBarLeadingKind>,
    pub(super) automatic_background_visibility: bool,
    pub(super) enable_background_filter_blur: bool,
    pub(super) bottom_height_dp: f32,
    pub(super) bottom_mode: CupertinoNavBarBottomMode,
    pub(super) always_show_middle: bool,
    pub(super) search_field: Option<CupertinoSearchTextField>,
    pub(super) automatically_imply_title: bool,
    pub(super) route_title: Option<String>,
    pub(super) sliver_style: bool,
    pub(super) page_scaffold_background: Option<CupertinoDynamicColor>,
}

impl CupertinoNavigationBar {
    /// Creates a standard bar with a centred `title` and an implied back
    /// button.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            middle: Some(title.into()),
            large_title: None,
            leading: None,
            back_button: true,
            trailing: Vec::new(),
            background_color: None,
            border_color: None,
            apply_safe_area: true,
            bottom: None,
            padding: None,
            stretch: false,
            previous_page_title: None,
            implies_leading: true,
            scroll_entity: None,
            leading_kind: None,
            automatic_background_visibility: true,
            enable_background_filter_blur: true,
            bottom_height_dp: 0.0,
            bottom_mode: CupertinoNavBarBottomMode::Automatic,
            always_show_middle: true,
            search_field: None,
            automatically_imply_title: true,
            route_title: None,
            sliver_style: false,
            page_scaffold_background: None,
        }
    }

    /// Creates a bar with a left-aligned large title (the static expanded
    /// layout of the sliver navigation bar).
    #[must_use]
    pub fn large(title: impl Into<String>) -> Self {
        Self {
            middle: None,
            large_title: Some(title.into()),
            leading: None,
            back_button: true,
            trailing: Vec::new(),
            background_color: None,
            border_color: None,
            apply_safe_area: true,
            bottom: None,
            padding: None,
            stretch: false,
            previous_page_title: None,
            implies_leading: true,
            scroll_entity: None,
            leading_kind: None,
            automatic_background_visibility: true,
            enable_background_filter_blur: true,
            bottom_height_dp: 0.0,
            bottom_mode: CupertinoNavBarBottomMode::Automatic,
            always_show_middle: true,
            search_field: None,
            automatically_imply_title: true,
            route_title: None,
            sliver_style: true,
            page_scaffold_background: None,
        }
    }

    /// Sets or replaces the centred middle title.
    #[must_use]
    pub fn middle(mut self, title: impl Into<String>) -> Self {
        self.middle = Some(title.into());
        self
    }

    /// Creates a bar with no titles at all: the middle title derives
    /// from [`Self::route_title`] when implication is on (the
    /// default) — Flutter's route-derived title for bars whose route
    /// carries the title (`cupertino/nav_bar.dart:1972-1984`).
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            middle: None,
            large_title: None,
            leading: None,
            back_button: true,
            trailing: Vec::new(),
            background_color: None,
            border_color: None,
            apply_safe_area: true,
            bottom: None,
            padding: None,
            stretch: false,
            previous_page_title: None,
            implies_leading: true,
            scroll_entity: None,
            leading_kind: None,
            automatic_background_visibility: true,
            enable_background_filter_blur: true,
            bottom_height_dp: 0.0,
            bottom_mode: CupertinoNavBarBottomMode::Automatic,
            always_show_middle: true,
            search_field: None,
            automatically_imply_title: true,
            route_title: None,
            sliver_style: false,
            page_scaffold_background: None,
        }
    }

    /// Adds a large title section below the standard bar.
    #[must_use]
    pub fn large_title(mut self, title: impl Into<String>) -> Self {
        self.large_title = Some(title.into());
        self
    }

    /// Replaces the leading slot with a pre-spawned entity.
    ///
    /// Takes precedence over the implied back button.
    #[must_use]
    pub const fn leading(mut self, entity: Entity) -> Self {
        self.leading = Some(entity);
        self
    }

    /// Shows or hides the implied leading back button.
    #[must_use]
    pub const fn back_button(mut self, show: bool) -> Self {
        self.back_button = show;
        self
    }

    /// Sets the bottom widget below the toolbar row (Flutter's
    /// `bottom` slot of the sliver navigation bar): a pre-spawned
    /// entity re-parented under the bar root.
    #[must_use]
    pub const fn bottom(mut self, entity: Entity) -> Self {
        self.bottom = Some(entity);
        self
    }

    /// Overrides the toolbar row padding (Flutter's `padding`).
    /// Applied to the row node; defaults to zero padding.
    #[must_use]
    pub const fn padding(mut self, padding: UiRect) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Stores the sliver stretch flag (Flutter's `stretch`).
    ///
    /// Stored only: Bevy has no sliver overscroll protocol to
    /// stretch against, so hosts read it back via
    /// [`Self::is_stretch`] and implement any stretch presentation
    /// themselves (the plan's simplified stretch verdict).
    #[must_use]
    pub const fn stretch(mut self, stretch: bool) -> Self {
        self.stretch = stretch;
        self
    }

    /// Returns the stored stretch flag.
    #[must_use]
    pub const fn is_stretch(&self) -> bool {
        self.stretch
    }

    /// Sets the previous page's title shown next to the implied
    /// back chevron (Flutter's `previousPageTitle`). Titles longer
    /// than 12 characters fall back to "Back"
    /// (`cupertino/nav_bar.dart:2378-2382`); Bevy has no route stack
    /// to derive a title from, so (like Flutter's explicit field)
    /// only an explicit value renders a label.
    #[must_use]
    pub fn previous_page_title(mut self, title: impl Into<String>) -> Self {
        self.previous_page_title = Some(title.into());
        self
    }

    /// Returns the configured previous page title, if any.
    #[must_use]
    pub fn previous_page_title_text(&self) -> Option<&str> {
        self.previous_page_title.as_deref()
    }

    /// Controls whether the leading back button may be implied at
    /// all (Flutter's `automaticallyImplyLeading`): with `false`
    /// the implied back button never spawns, even when
    /// [`Self::back_button`] is on. An explicit
    /// [`Self::leading`] still wins.
    #[must_use]
    pub const fn implies_leading(mut self, implies: bool) -> Self {
        self.implies_leading = implies;
        self
    }

    /// Returns whether the leading back button may be implied.
    #[must_use]
    pub const fn is_implies_leading(&self) -> bool {
        self.implies_leading
    }

    /// Links a foundation scroll view whose vertical offset drives
    /// the bar's scroll-under fade (and large-title collapse) over
    /// [`NAV_BAR_SCROLL_UNDER_EXTENT_DP`](super::NAV_BAR_SCROLL_UNDER_EXTENT_DP) via
    /// `sync_cupertino_nav_bar_scroll_system`. Without a link the
    /// bar is static, exactly as before.
    #[must_use]
    pub const fn scroll_entity(mut self, entity: Entity) -> Self {
        self.scroll_entity = Some(entity);
        self
    }

    /// Returns the linked scroll-view entity, if any.
    #[must_use]
    pub const fn linked_scroll_entity(&self) -> Option<Entity> {
        self.scroll_entity
    }

    /// Sets the implied leading affordance explicitly (C38).
    ///
    /// `Back` is a chevron plus label, `Cancel` a fullscreen-dialog text button,
    /// and `None` neither. An explicit kind wins over [`Self::back_button`] and
    /// [`Self::implies_leading`], while an explicit [`Self::leading`] entity
    /// still wins over every kind.
    ///
    /// Without a kind the bar keeps the legacy behaviour: `Back` exactly when
    /// the implied back button would spawn.
    #[must_use]
    pub const fn leading_kind(mut self, kind: CupertinoNavBarLeadingKind) -> Self {
        self.leading_kind = Some(kind);
        self
    }

    /// Returns the explicitly configured leading kind, if any.
    #[must_use]
    pub const fn leading_kind_value(&self) -> Option<CupertinoNavBarLeadingKind> {
        self.leading_kind
    }

    /// Resolves the leading kind this bar spawns (explicit kind, else
    /// the legacy implied-back rule).
    #[must_use]
    pub const fn resolved_leading_kind(&self) -> CupertinoNavBarLeadingKind {
        match self.leading_kind {
            Some(kind) => kind,
            None if self.back_button && self.implies_leading => CupertinoNavBarLeadingKind::Back,
            None => CupertinoNavBarLeadingKind::None,
        }
    }

    /// Controls `automaticBackgroundVisibility` (Flutter default
    /// `true`, `cupertino/nav_bar.dart:377`). When on and the bar is
    /// spawned inside a page scaffold, the bar paints the scaffold
    /// colour with a transparent border until content scrolls under
    /// (then lerps to the bar/hairline colours); when off the bar
    /// always paints its own colours.
    #[must_use]
    pub const fn automatic_background_visibility(mut self, automatic: bool) -> Self {
        self.automatic_background_visibility = automatic;
        self
    }

    /// Returns the `automaticBackgroundVisibility` flag.
    #[must_use]
    pub const fn is_automatic_background_visibility(&self) -> bool {
        self.automatic_background_visibility
    }

    /// Stores `enableBackgroundFilterBlur` (Flutter default `true`,
    /// `cupertino/nav_bar.dart:378,595-598`). Honest scope: `bevy_ui`
    /// has no backdrop pass, so at spawn the flag (folded with the
    /// background alpha) is stamped onto the bar root as a
    /// `UiBackdropFilter` spec for a host backdrop pass and paints
    /// nothing in stock Bevy (C43/CUP-20).
    #[must_use]
    pub const fn enable_background_filter_blur(mut self, enable: bool) -> Self {
        self.enable_background_filter_blur = enable;
        self
    }

    /// Returns the `enableBackgroundFilterBlur` flag.
    #[must_use]
    pub const fn is_background_filter_blur_enabled(&self) -> bool {
        self.enable_background_filter_blur
    }

    /// Declares the height of the [`Self::bottom`] slot in dp
    /// (Flutter's `bottom.preferredSize.height`,
    /// `cupertino/nav_bar.dart:646`). Included in [`Self::height_dp`]
    /// and painted as the slot wrapper's height; `0.0` (default) sizes
    /// the slot to its content and is measured after layout for the
    /// scroll shrink.
    #[must_use]
    pub const fn bottom_height(mut self, height_dp: f32) -> Self {
        self.bottom_height_dp = height_dp.max(0.0);
        self
    }

    /// Sets whether the bottom slot shrinks while scrolling
    /// (`bottomMode`, Flutter default `automatic`,
    /// `cupertino/nav_bar.dart:35-41,1469`).
    #[must_use]
    pub const fn bottom_mode(mut self, mode: CupertinoNavBarBottomMode) -> Self {
        self.bottom_mode = mode;
        self
    }

    /// Returns the configured bottom mode.
    #[must_use]
    pub const fn bottom_mode_value(&self) -> CupertinoNavBarBottomMode {
        self.bottom_mode
    }

    /// Controls `alwaysShowMiddle` (Flutter default `true`,
    /// `cupertino/nav_bar.dart:958`): with `false`, a user middle title
    /// hides while the large title is expanded and fades in on
    /// collapse, exactly like the transferred title.
    #[must_use]
    pub const fn always_show_middle(mut self, always: bool) -> Self {
        self.always_show_middle = always;
        self
    }

    /// Returns the `alwaysShowMiddle` flag.
    #[must_use]
    pub const fn is_always_show_middle(&self) -> bool {
        self.always_show_middle
    }

    /// Sets the host route title used by the automatic title derivation (C-07).
    ///
    /// When `automaticallyImplyTitle` holds (the default,
    /// [`Self::automatically_imply_title`]) and no explicit title is
    /// configured, a sliver-style bar derives its large title from it and a
    /// static bar derives its middle title (Flutter's `_derivedTitle`,
    /// `cupertino/nav_bar.dart:1972-1984`).
    ///
    /// Bevy has no route stack, so the host supplies the current route's
    /// title.
    #[must_use]
    pub fn route_title(mut self, title: impl Into<String>) -> Self {
        self.route_title = Some(title.into());
        self
    }

    /// Controls `automaticallyImplyTitle` (Flutter default `true`):
    /// with `false` the route title never fills an absent title slot.
    #[must_use]
    pub const fn automatically_imply_title(mut self, imply: bool) -> Self {
        self.automatically_imply_title = imply;
        self
    }

    /// Returns the `automaticallyImplyTitle` flag.
    #[must_use]
    pub const fn is_automatically_imply_title(&self) -> bool {
        self.automatically_imply_title
    }

    /// Effective large title: the explicit one, else the route title
    /// on sliver-style bars when implication is on.
    #[must_use]
    pub fn effective_large_title(&self) -> Option<&str> {
        if self.large_title.is_some() {
            self.large_title.as_deref()
        } else if self.sliver_style && self.automatically_imply_title {
            self.route_title.as_deref()
        } else {
            None
        }
    }

    /// Effective middle title: the explicit one, else the route title
    /// on static bars when implication is on.
    #[must_use]
    pub fn effective_middle_title(&self) -> Option<&str> {
        if self.middle.is_some() {
            self.middle.as_deref()
        } else if !self.sliver_style && self.automatically_imply_title && self.large_title.is_none()
        {
            self.route_title.as_deref()
        } else {
            None
        }
    }

    /// Attaches a search field to the bottom slot: the searchable sliver
    /// variant (`CupertinoSliverNavigationBar.search`,
    /// `cupertino/nav_bar.dart:1009-1038`).
    ///
    /// The field sits at its damped 36 dp height under the large title, and
    /// tapping it toggles the active search morph (Cancel slides in, row and
    /// large title collapse over 300 ms). Prefer the
    /// [`CupertinoSliverNavigationBar::search`](super::CupertinoSliverNavigationBar::search)
    /// constructor.
    #[must_use]
    pub fn search_field(mut self, field: CupertinoSearchTextField) -> Self {
        self.search_field = Some(field);
        self
    }

    /// Returns `true` when a search field is attached.
    #[must_use]
    pub const fn is_searchable(&self) -> bool {
        self.search_field.is_some()
    }

    /// Appends a trailing action entity.
    #[must_use]
    pub fn trailing(mut self, entity: Entity) -> Self {
        self.trailing.push(entity);
        self
    }

    /// Overrides the translucent bar fill.
    #[must_use]
    pub const fn background(mut self, color: CupertinoDynamicColor) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Overrides the bottom hairline colour.
    #[must_use]
    pub const fn border(mut self, color: CupertinoDynamicColor) -> Self {
        self.border_color = Some(color);
        self
    }

    /// Keeps the bar clear of the top safe-area inset (the status bar or
    /// notch).
    ///
    /// Mirrors Flutter's `SafeArea` around the toolbar with the bar height
    /// grown by `MediaQuery.padding.top` (`cupertino/nav_bar.dart:1860-1865`).
    /// Default `true`; set `false` when the host already pads for the inset
    /// itself, so the inset is not applied twice.
    ///
    /// The inset is driven at runtime by the foundation `sync_safe_area_system`
    /// (registered by `UiFoundationPlugin`, which `CupertinoPlugin` bundles);
    /// at a zero inset the layout is unchanged.
    #[must_use]
    pub const fn apply_safe_area(mut self, apply: bool) -> Self {
        self.apply_safe_area = apply;
        self
    }

    /// Returns `true` when the top safe-area inset is applied.
    #[must_use]
    pub const fn applies_safe_area(&self) -> bool {
        self.apply_safe_area
    }

    /// Returns the total bar height in density-independent pixels:
    /// the 44 dp row, the 52 dp large-title section when a large
    /// title is effective, the declared bottom slot height, and the
    /// searchable bottom (36 dp field + 8 dp bottom padding)
    /// (Flutter `preferredSize`, `cupertino/nav_bar.dart:645-653,
    /// 1240-1248`).
    #[must_use]
    pub fn height_dp(&self) -> f32 {
        let mut height = NAV_BAR_HEIGHT_DP + self.bottom_height_dp;
        if self.effective_large_title().is_some() {
            height += NAV_BAR_LARGE_TITLE_HEIGHT_DP;
        }
        if self.search_field.is_some() {
            height += NAV_BAR_SEARCH_FIELD_HEIGHT_DP + NAV_BAR_BOTTOM_PADDING_DP;
        }
        height
    }

    /// Returns `true` when a large title section is effective
    /// (explicit or route-derived on a sliver-style bar).
    #[must_use]
    pub fn has_large_title(&self) -> bool {
        self.effective_large_title().is_some()
    }

    /// Spawns the bar as a child of `parent` and returns its root entity.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the bar subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        // Automatic background visibility (C37): inside a page scaffold
        // the bar starts at the scaffold colour with a transparent
        // border and lerps to its own colours under scroll
        // (`cupertino/nav_bar.dart:745-757`); the full colours are the
        // explicit/default bar colours either way.
        let scaffold_bg = self.page_scaffold_background;
        let automatic = self.automatic_background_visibility && scaffold_bg.is_some();
        let tinted = automatic && self.background_color.is_none();
        // The default bar material takes the exact sRGB solve against
        // the scaffold; an explicit host colour keeps its RGB (see
        // `solved_bar_background`).
        let bar_color = solved_bar_background(
            &self.background_color.unwrap_or(theme.bar_background_color),
            theme,
            self.background_color.is_none(),
        );
        let background = if tinted {
            scaffold_bg.unwrap_or(theme.bar_background_color)
        } else {
            bar_color
        };
        let border = self.border_color.unwrap_or(NAV_BAR_BORDER_COLOR);
        let border_initial = if automatic {
            CupertinoDynamicColor::new(Color::NONE)
        } else {
            border
        };
        let background_full_color = theme.resolved_color(&bar_color);
        let background_start_color = if automatic {
            theme.resolved_color(&scaffold_bg.unwrap_or(theme.bar_background_color))
        } else {
            background_full_color
        };
        let border_full_color = theme.resolved_color(&border);
        let border_start_color = if automatic {
            Color::NONE
        } else {
            border_full_color
        };
        let leading_kind = self.resolved_leading_kind();
        let effective_large = self.effective_large_title().map(ToOwned::to_owned);
        let searchable = self.search_field.is_some();

        let root = commands
            .spawn((
                CupertinoNavigationBarMarker,
                Node {
                    width: Val::Percent(100.0),
                    // `min_height`, not a fixed height: the safe-area top
                    // padding must grow the total bar height past the
                    // inset-free 44/96 dp (Flutter `nav_bar.dart:1860`),
                    // which a fixed `height` would squeeze away.
                    min_height: Val::Px(self.height_dp()),
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
                BackgroundColor(theme.resolved_color(&background)),
                CupertinoBgColor(background),
                CupertinoNavBarBackdropBlur {
                    sigma_dp: 10.0,
                    enabled: self.enable_background_filter_blur
                        && background_full_color.alpha() < 1.0,
                },
                // CUP-20: the same parameters as the foundation
                // backdrop spec a host backdrop pass consumes
                // (sigma 10, `nav_bar.dart:252-255`).
                crate::foundations::backdrop::cupertino_bar_backdrop_filter(
                    self.enable_background_filter_blur,
                    background_full_color.alpha(),
                ),
                ChildOf(parent),
            ))
            .id();
        if self.apply_safe_area {
            commands.entity(root).insert(top_safe_area_node());
        }

        commands.spawn((
            CupertinoNavBarHairline,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                // Inset by its own thickness: `bevy_ui` rounds layout to
                // physical pixels, so a hairline flush with the bottom edge
                // collapses to zero height at 1x. One hairline above the edge
                // keeps a single pixel.
                bottom: Val::Px(HAIRLINE_DP),
                height: Val::Px(HAIRLINE_DP),
                ..Node::default()
            },
            BackgroundColor(theme.resolved_color(&border_initial)),
            CupertinoBgColor(border_initial),
            Pickable::IGNORE,
            ChildOf(root),
        ));

        let row = commands
            .spawn((
                CupertinoNavBarRow,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(NAV_BAR_HEIGHT_DP),
                    // RTL spawn: leading/trailing swap sides (Flutter
                    // `NavigationToolbar` resolves against textDirection).
                    flex_direction: rtl_row_direction(theme.direction),
                    align_items: AlignItems::Center,
                    padding: self.padding.unwrap_or_default(),
                    // Flutter's `NavigationToolbar` spans the full bar. Only a
                    // user-supplied leading/trailing widget is inset by 16 dp;
                    // the automatically implied back button starts at the
                    // edge of its 50 dp tap target.
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(root),
            ))
            .id();

        let leading = commands
            .spawn((
                CupertinoNavBarLeading,
                Node {
                    height: Val::Percent(100.0),
                    align_items: AlignItems::Center,
                    padding: if self.leading.is_some() || leading_kind.is_cancel() {
                        // User leading and the implied Cancel both sit
                        // behind the 16 dp start inset
                        // (`cupertino/nav_bar.dart:2018-2019`); the back
                        // chevron starts at its tap-target edge.
                        mirror_ui_rect(
                            UiRect::left(Val::Px(NAV_BAR_EDGE_PADDING_DP)),
                            theme.direction,
                        )
                    } else {
                        UiRect::default()
                    },
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(row),
            ))
            .id();

        if let Some(entity) = self.leading {
            // Leading content sits in a 32 dp icon box (Flutter's
            // slot `IconThemeData(size: 32.0)` merge).
            let icon_box = spawn_nav_icon_box(commands, leading);
            commands.entity(entity).insert(ChildOf(icon_box));
        } else {
            match leading_kind {
                CupertinoNavBarLeadingKind::Back => {
                    spawn_back_button(
                        commands,
                        leading,
                        theme,
                        self.previous_page_title.as_deref(),
                    );
                }
                CupertinoNavBarLeadingKind::Cancel => {
                    spawn_cancel_button(commands, leading, theme);
                }
                CupertinoNavBarLeadingKind::None => {}
            }
        }
        if searchable {
            commands.entity(leading).insert(UiOpacity(1.0));
        }

        // Spawn-time middle-spacing approximation: Flutter's
        // `NavigationToolbar` keeps `middleSpacing` (6 dp) between
        // the middle and both slots (`cupertino/nav_bar.dart:1849`).
        // Bevy has no slot or title widths at spawn, so the middle is
        // approximated centred between slot widths estimated from the
        // configured slot kinds: a user leading entity (16 dp inset +
        // 32 dp box), the implied back button (50 dp tap target),
        // trailing icon boxes (32 dp each plus the 8 dp column gap)
        // plus their insets. Once layout has measured the real slot,
        // row, and title boxes, the post-layout sync in
        // `sync_cupertino_nav_bar_fonts_system` replaces these
        // approximations with Flutter's centred-and-clamped insets
        // (see `middle_insets_dp`, CUP-06).
        let leading_width = if self.leading.is_some() {
            NAV_BAR_EDGE_PADDING_DP + NAV_BAR_ICON_BOX_DP
        } else if !leading_kind.is_none_kind() {
            NAV_BAR_BACK_BUTTON_WIDTH_DP
        } else {
            0.0
        };
        let trailing_width = if self.trailing.is_empty() {
            0.0
        } else {
            let count = crate::usize_to_f32(self.trailing.len());
            (count - 1.0).max(0.0).mul_add(
                8.0,
                count.mul_add(NAV_BAR_ICON_BOX_DP, NAV_BAR_EDGE_PADDING_DP),
            )
        };
        let leading_inset = leading_width + NAV_BAR_MIDDLE_SPACING_DP;
        let trailing_inset = trailing_width + NAV_BAR_MIDDLE_SPACING_DP;
        // The middle slot is absolutely positioned with physical
        // left/right, so under RTL (leading on the right) the
        // insets swap sides.
        let (middle_left, middle_right) = if theme.direction.is_rtl() {
            (trailing_inset, leading_inset)
        } else {
            (leading_inset, trailing_inset)
        };
        // With a linked scroll view, a large title transfers into
        // the middle slot as it collapses: spawn that middle hidden
        // (opacity driven by the scroll link) when no explicit
        // (user) middle exists, or when `alwaysShowMiddle` is off.
        let effective_middle = self.effective_middle_title().map(ToOwned::to_owned);
        let scroll_linked = self.scroll_entity.is_some() || searchable;
        let transfer_title = if effective_middle.is_none() && scroll_linked {
            effective_large.as_deref()
        } else {
            None
        };
        let middle_is_user = effective_middle.is_some();
        let hidden_until_collapse = scroll_linked
            && effective_large.is_some()
            && (!middle_is_user || !self.always_show_middle);
        let mut middle_overlay: Option<Entity> = None;
        if let Some(middle) = effective_middle.as_deref().or(transfer_title) {
            let mut overlay_cmd = commands.spawn((
                CupertinoNavBarMiddle,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(middle_left),
                    right: Val::Px(middle_right),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(row),
            ));
            if hidden_until_collapse {
                overlay_cmd.insert(UiOpacity(0.0));
            }
            let overlay = overlay_cmd.id();
            middle_overlay = Some(overlay);
            // WP-26-5/CUP-F01: the styled spawn carries the whole
            // `navTitleTextStyle` (tracking -0.41,
            // `cupertino/nav_bar.dart:1817-1818` +
            // `cupertino/text_theme.dart:77`, plus slant/features/
            // variations/font/decorations) at the nav-clamped size.
            let title = spawn_text_styled_with_size(
                commands,
                overlay,
                middle,
                &theme.text_theme.nav_title,
                theme,
                scaled_font_size(&theme.text_theme.nav_title, theme),
            );
            commands.entity(title).insert((
                CupertinoNavBarTitle,
                // Flutter wraps the middle in `Semantics(header: true)`
                // (`cupertino/nav_bar.dart:1819`).
                SemanticsProperties::new(Role::Heading).heading_level(1),
                TextLayout::justify(Justify::Center),
            ));
        }

        let trailing = commands
            .spawn((
                CupertinoNavBarTrailing,
                Node {
                    // The auto margin sits on the main-start side, which
                    // RowReverse flips: LTR pushes trailing right with a
                    // left auto margin, RTL pushes it left with a right one.
                    margin: mirror_ui_rect(UiRect::left(Val::Auto), theme.direction),
                    height: Val::Percent(100.0),
                    flex_direction: rtl_row_direction(theme.direction),
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0),
                    padding: if self.trailing.is_empty() {
                        UiRect::default()
                    } else {
                        mirror_ui_rect(
                            UiRect::right(Val::Px(NAV_BAR_EDGE_PADDING_DP)),
                            theme.direction,
                        )
                    },
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(row),
            ))
            .id();
        for entity in &self.trailing {
            let icon_box = spawn_nav_icon_box(commands, trailing);
            commands.entity(*entity).insert(ChildOf(icon_box));
        }
        if searchable {
            commands.entity(trailing).insert(UiOpacity(1.0));
        }

        let mut large_title_section: Option<Entity> = None;
        if let Some(title) = &effective_large {
            let large = commands
                .spawn((
                    CupertinoNavBarLargeTitle,
                    // The scroll system fades the section out across
                    // the transfer threshold (Flutter's large-title
                    // `AnimatedOpacity`, `nav_bar.dart:1546-1549`).
                    UiOpacity(1.0),
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(NAV_BAR_LARGE_TITLE_HEIGHT_DP),
                        align_items: AlignItems::FlexEnd,
                        // Directional start-only padding plus the
                        // 8 dp bottom pad (`cupertino/nav_bar.dart:
                        // 797-800`): `EdgeInsetsDirectional.only(start:
                        // 16, bottom: 8)` — no end inset.
                        padding: mirror_ui_rect(
                            UiRect {
                                left: Val::Px(NAV_BAR_EDGE_PADDING_DP),
                                right: Val::ZERO,
                                top: Val::ZERO,
                                bottom: Val::Px(NAV_BAR_BOTTOM_PADDING_DP),
                            },
                            theme.direction,
                        ),
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                    ChildOf(root),
                ))
                .id();
            large_title_section = Some(large);
            // WP-26-5/CUP-F01: styled spawn at the damped large-title
            // size — tracking (+0.38, `cupertino/nav_bar.dart:803-804`
            // + `cupertino/text_theme.dart:86`) and every other facet
            // ride the `navLargeTitleTextStyle`.
            let large_title = spawn_text_styled_with_size(
                commands,
                large,
                title.as_str(),
                &theme.text_theme.nav_large_title,
                theme,
                large_title_font_size(&theme.text_theme.nav_large_title, theme),
            );
            commands.entity(large_title).insert((
                CupertinoNavBarLargeTitleText,
                // Flutter wraps the large title in
                // `Semantics(header: true)` (`nav_bar.dart:801-802`).
                SemanticsProperties::new(Role::Heading).heading_level(1),
                TextLayout::justify(Justify::Center),
            ));
        }

        // Bottom slot after the large title (Flutter's column order
        // row → large title → bottom, `cupertino/nav_bar.dart:
        // 792-817`); a declared height gets its own wrapper so the
        // scroll shrink can drive the slot height.
        let mut bottom_slot: Option<Entity> = None;
        if let Some(entity) = self.bottom {
            if self.bottom_height_dp > 0.0 {
                let wrapper = commands
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(self.bottom_height_dp),
                            flex_direction: FlexDirection::Column,
                            ..Node::default()
                        },
                        Pickable::IGNORE,
                        ChildOf(root),
                    ))
                    .id();
                commands.entity(entity).insert(ChildOf(wrapper));
                bottom_slot = Some(wrapper);
            } else {
                commands.entity(entity).insert(ChildOf(root));
                bottom_slot = Some(entity);
            }
        }

        // Searchable bottom (Flutter's `CupertinoSliverNavigationBar
        // .search` slot): the search field at its damped 36 dp height
        // plus 8 dp bottom padding, with the Cancel container beside
        // it (`cupertino/nav_bar.dart:1240-1248,2451-2548`).
        let mut search_cancel: Option<Entity> = None;
        if let Some(field) = &self.search_field {
            debug_assert!(
                self.bottom.is_none(),
                "a searchable bar carries a search field instead of a bottom slot"
            );
            let scale = theme.effective_text_scale();
            let damped = if scale < 1.0 {
                if scale.is_finite() {
                    scale.max(super::NAV_BAR_MIN_SCALE_FACTOR)
                } else {
                    1.0
                }
            } else {
                1.0 + (scale - 1.0) / super::NAV_BAR_MAX_SCALE_FACTOR
            };
            let field_height = NAV_BAR_SEARCH_FIELD_HEIGHT_DP * damped;
            let section_height = field_height + NAV_BAR_BOTTOM_PADDING_DP;
            let section = commands
                .spawn((
                    CupertinoNavBarSearchSection,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(section_height),
                        flex_direction: rtl_row_direction(theme.direction),
                        align_items: AlignItems::Center,
                        padding: UiRect {
                            left: Val::Px(NAV_BAR_EDGE_PADDING_DP),
                            right: Val::Px(NAV_BAR_EDGE_PADDING_DP),
                            top: Val::ZERO,
                            bottom: Val::Px(NAV_BAR_BOTTOM_PADDING_DP),
                        },
                        overflow: Overflow::clip(),
                        ..Node::default()
                    },
                    ChildOf(root),
                ))
                .id();
            commands
                .entity(section)
                .observe(on_nav_search_section_press);
            let field_container = commands
                .spawn((
                    Node {
                        flex_grow: 1.0,
                        height: Val::Px(field_height),
                        ..Node::default()
                    },
                    ChildOf(section),
                ))
                .id();
            // WP-14/C50: bind the bar's scroll view (when the host
            // linked one) so the search chrome fades with the
            // collapsible bottom slot, as in Flutter's sliver.
            let mut field = field.clone();
            if let Some(scroll) = self.scroll_entity {
                field = field.scroll_entity(scroll);
            }
            let _field_root = field.spawn(commands, field_container, theme);
            let cancel_container = commands
                .spawn((
                    CupertinoNavBarSearchCancel,
                    UiOpacity(0.0),
                    Node {
                        width: Val::Px(0.0),
                        height: Val::Px(field_height),
                        overflow: Overflow::clip(),
                        ..Node::default()
                    },
                    ChildOf(section),
                ))
                .id();
            search_cancel = Some(cancel_container);
            spawn_search_cancel_button(commands, cancel_container, theme);
            bottom_slot = Some(section);
            commands
                .entity(root)
                .insert(CupertinoNavBarSearchState::new());
        }

        if self.scroll_entity.is_some() || searchable {
            let scroll = self.scroll_entity.unwrap_or(root);
            let mut link = CupertinoNavBarScrollLink::new(
                scroll,
                background_start_color,
                background_full_color,
                border_start_color,
                border_full_color,
            );
            link.large_title_section = large_title_section;
            link.middle_overlay = middle_overlay;
            link.middle_is_user = middle_is_user;
            link.always_show_middle = self.always_show_middle;
            if hidden_until_collapse {
                link.middle_fade = TimedCurve::settled_at(0.0);
                link.middle_visible = false;
            } else {
                link.middle_fade = TimedCurve::settled_at(1.0);
                link.middle_visible = true;
            }
            link.row = Some(row);
            if searchable {
                link.leading_slot = Some(leading);
                link.trailing_slot = Some(trailing);
            }
            link.bottom = bottom_slot;
            link.bottom_mode = self.bottom_mode;
            // Searchable bottoms measure their damped height from the
            // section node; declared bottom heights come from the
            // builder.
            link.bottom_height_dp = if searchable {
                0.0
            } else {
                self.bottom_height_dp
            };
            link.search_cancel = search_cancel;
            link.enable_background_filter_blur = self.enable_background_filter_blur;
            commands.entity(root).insert(link);
        }

        root
    }
}

/// Spawns a 32 dp icon box (leading/trailing slot contents) under
/// `parent` and returns the box entity.
fn spawn_nav_icon_box(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((
            CupertinoNavBarIconBox,
            Node {
                width: Val::Px(NAV_BAR_ICON_BOX_DP),
                height: Val::Px(NAV_BAR_ICON_BOX_DP),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..Node::default()
            },
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id()
}

/// Live text scaling for nav-bar titles (C56, WP-3 gate).
///
/// Each title resolves its scale through the subtree scalers: a scaffold-owned
/// bar carries `NoScaling`, so its titles stay authored, while a standalone
/// bar clamps to `1.0..=1.235` (Flutter's `_clampedTextScaler`,
/// `cupertino/nav_bar.dart:2203-2206`). Large titles use the damped factor
/// instead (`_dampScaleFactor`, `:261-266`).
///
/// Idle frames return unless a scale input (theme, media query, subtree
/// scaler, or scope) changed or was removed.
pub(super) fn sync_cupertino_nav_bar_fonts_system(
    theme: Res<CupertinoThemeData>,
    registry: Option<Res<CupertinoFontRegistry>>,
    mut scale_inputs: TextScaleInputs<'_, '_>,
    // The three title queries share their components, so they ride
    // one `ParamSet` (p0 middle, p1 large, p2 added-middle, p3
    // added-large, p4 added-back-label, p5 back label); the slot
    // measurements ride a second set for the middle-inset sync. That
    // bundling also keeps this pass under the parameter limit.
    mut titles: ParamSet<(
        Query<
            (
                Entity,
                &mut TextFont,
                Option<&mut LetterSpacing>,
                Option<&mut CupertinoTextColor>,
                Option<&mut TextColor>,
            ),
            With<CupertinoNavBarTitle>,
        >,
        Query<
            (
                Entity,
                &mut TextFont,
                Option<&mut LetterSpacing>,
                Option<&mut CupertinoTextColor>,
                Option<&mut TextColor>,
            ),
            (
                With<CupertinoNavBarLargeTitleText>,
                Without<CupertinoNavBarTitle>,
            ),
        >,
        Query<(), Added<CupertinoNavBarTitle>>,
        Query<(), Added<CupertinoNavBarLargeTitleText>>,
        Query<(), Added<CupertinoNavBarBackLabel>>,
        Query<
            (
                Entity,
                &mut TextFont,
                Option<&mut LetterSpacing>,
                Option<&mut CupertinoTextColor>,
                Option<&mut TextColor>,
            ),
            With<CupertinoNavBarBackLabel>,
        >,
    )>,
    // CUP-06: the middle-inset measurement rides this registered
    // pass (see `sync_nav_bar_middle_insets`).
    middles: Query<(Entity, &mut Node), With<CupertinoNavBarMiddle>>,
    row_children: Query<&Children>,
    parents: Query<&ChildOf>,
    mut slots: ParamSet<(
        Query<&ComputedNode, With<CupertinoNavBarRow>>,
        Query<&ComputedNode>,
        Query<&ComputedNode, With<CupertinoNavBarLeading>>,
        Query<&ComputedNode, With<CupertinoNavBarTrailing>>,
    )>,
    mut commands: Commands,
) {
    sync_nav_bar_middle_insets(
        theme.direction.is_rtl(),
        middles,
        &row_children,
        &parents,
        &mut slots,
    );
    // A freshly spawned title dues the pass even when no scale input
    // changed since startup (the spawn itself carries no registry
    // access, so the first pass is what binds the registered font).
    let mut title_added = titles.p2().iter().next().is_some();
    if !title_added {
        title_added = titles.p3().iter().next().is_some();
    }
    if !title_added {
        title_added = titles.p4().iter().next().is_some();
    }
    if !scale_inputs.dirty(theme.is_changed(), Some(theme.effective_text_scale())) && !title_added {
        return;
    }
    // WP-26-5 (CUP-F01/F02/F05): besides the size, every gated pass
    // projects the whole effective (scoped) style — slant,
    // features, variations, font handle, weight, tracking — the
    // media-query overrides (`boldText`, letter/line-height), the
    // decorations, and the colour binding from the scoped style.
    let registry = registry.as_deref();
    let bold_text = scale_inputs.bold_text();
    let letter_override = scale_inputs.letter_spacing_override();
    let line_override = scale_inputs.line_height_override();
    for (entity, mut font, mut spacing, mut binding, mut color) in &mut titles.p0() {
        let scale = scale_inputs
            .factor(entity, &theme)
            .clamp(1.0, super::NAV_BAR_MAX_SCALE_FACTOR);
        // WP-24-7/CUP-F02: base sizes resolve through the nearest
        // theme scope snapshot when one governs the title.
        let scoped_theme = scale_inputs.theme_for(entity, &theme);
        let style = effective_text_style(&scoped_theme.text_theme.nav_title, &scoped_theme);
        let size = scaled_size_for_factor(style.font_size, scale);
        crate::components::shared::write_font_size_if_changed(&mut font, size);
        project_text_font(font.reborrow(), &style, bold_text, registry, None);
        let tracking = LetterSpacing::Px(effective_letter_spacing(&style, letter_override));
        write_letter_spacing(&mut commands, entity, spacing.as_mut(), tracking);
        if let (Some(binding), Some(color)) = (binding.as_deref_mut(), color.as_deref_mut()) {
            project_text_color(binding, color, style_binding_color(&style), &scoped_theme);
        }
        let line_height = effective_line_height(&style, line_override);
        sync_text_style_decorations(&mut commands, entity, &style, &scoped_theme, line_height);
    }
    for (entity, mut font, mut spacing, mut binding, mut color) in &mut titles.p1() {
        let scale = super::helpers::damped_scale_factor(scale_inputs.factor(entity, &theme));
        let scoped_theme = scale_inputs.theme_for(entity, &theme);
        let style = effective_text_style(&scoped_theme.text_theme.nav_large_title, &scoped_theme);
        let size = scaled_size_for_factor(style.font_size, scale);
        crate::components::shared::write_font_size_if_changed(&mut font, size);
        project_text_font(font.reborrow(), &style, bold_text, registry, None);
        let tracking = LetterSpacing::Px(effective_letter_spacing(&style, letter_override));
        write_letter_spacing(&mut commands, entity, spacing.as_mut(), tracking);
        if let (Some(binding), Some(color)) = (binding.as_deref_mut(), color.as_deref_mut()) {
            project_text_color(binding, color, style_binding_color(&style), &scoped_theme);
        }
        let line_height = effective_line_height(&style, line_override);
        sync_text_style_decorations(&mut commands, entity, &style, &scoped_theme, line_height);
    }
    // The implied back button's previous-title label binds the
    // `navActionTextStyle` at the nav-clamped size, like the middle
    // title (`cupertino/nav_bar.dart:2276,2291-2292`); its spawn
    // carries no registry access, so this pass binds the font.
    for (entity, mut font, mut spacing, mut binding, mut color) in &mut titles.p5() {
        let scale = scale_inputs
            .factor(entity, &theme)
            .clamp(1.0, super::NAV_BAR_MAX_SCALE_FACTOR);
        let scoped_theme = scale_inputs.theme_for(entity, &theme);
        let style = effective_text_style(&scoped_theme.text_theme.nav_action, &scoped_theme);
        let size = scaled_size_for_factor(style.font_size, scale);
        crate::components::shared::write_font_size_if_changed(&mut font, size);
        project_text_font(font.reborrow(), &style, bold_text, registry, None);
        let tracking = LetterSpacing::Px(effective_letter_spacing(&style, letter_override));
        write_letter_spacing(&mut commands, entity, spacing.as_mut(), tracking);
        if let (Some(binding), Some(color)) = (binding.as_deref_mut(), color.as_deref_mut()) {
            let resolved_color = scoped_theme.resolved_color(&binding.0);
            if color.0 != resolved_color {
                color.0 = resolved_color;
            }
        }
        let line_height = effective_line_height(&style, line_override);
        sync_text_style_decorations(&mut commands, entity, &style, &scoped_theme, line_height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::app::App;
    use bevy::prelude::MinimalPlugins;

    use crate::foundations::theme::CupertinoTextDirection;

    fn middle_insets(direction: CupertinoTextDirection) -> Option<(Val, Val)> {
        let theme = CupertinoThemeData::default().with_direction(direction);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let _bar = CupertinoNavigationBar::new("Title").spawn(&mut commands, parent, &theme);
        app.world_mut().flush();
        let mut query = app
            .world_mut()
            .query_filtered::<&Node, With<CupertinoNavBarMiddle>>();
        query
            .iter(app.world())
            .next()
            .map(|node| (node.left, node.right))
    }

    #[test]
    fn middle_insets_mirror_under_rtl() {
        // Default back button (50 dp leading, no trailing actions):
        // LTR insets are 56 px left / 6 px right; RTL mirrors them so
        // the back button on the physical right is not overlapped.
        let leading_inset = Val::Px(NAV_BAR_BACK_BUTTON_WIDTH_DP + NAV_BAR_MIDDLE_SPACING_DP);
        let trailing_inset = Val::Px(NAV_BAR_MIDDLE_SPACING_DP);
        assert_eq!(
            middle_insets(CupertinoTextDirection::Ltr),
            Some((leading_inset, trailing_inset)),
            "LTR middle insets favour the leading back button"
        );
        assert_eq!(
            middle_insets(CupertinoTextDirection::Rtl),
            Some((trailing_inset, leading_inset)),
            "RTL middle insets mirror to the physical right"
        );
    }
}

//! App-bar variant, state, and height constants.
//!
//! Split from `app_bar.rs` for the 1,000-line limit (md-nav
//! WP-26-6); `app_bar` re-exports every item so the historical
//! `bars::app_bar::…` paths (and the `bars` facade) are unchanged.

use bevy::ecs::component::Component;

use crate::foundations::color::SemanticToken;
use crate::foundations::typography::TypeScaleToken;

/// Height of a small app bar in density-independent pixels.
///
/// Flutter's non-sliver `AppBar` resolves its toolbar height as
/// `widget.toolbarHeight ?? theme.toolbarHeight ?? kToolbarHeight`
/// (`material/app_bar.dart:924-925`), so the stock default is the
/// 56 dp `kToolbarHeight` (`material/constants.dart:30`), not the
/// 64 dp the generated `_AppBarDefaultsM3` class declares (that value
/// is not consulted by `AppBar.build`/`preferredSize`).
pub const APP_BAR_SMALL_HEIGHT_DP: f32 = 56.0;
/// Gallery total height of a small or centre-aligned app bar, in dp.
///
/// WP-5 (N-03): gallery/examples that mirror Flutter's
/// `toolbarHeight: 80` pass this value explicitly via
/// `Md3AppBar::toolbar_height_dp`.
pub const APP_BAR_SMALL_TOTAL_HEIGHT_DP: f32 = 80.0;
/// Height of a medium flexible app bar in density-independent pixels.
pub const APP_BAR_MEDIUM_HEIGHT_DP: f32 = 112.0;
/// Height of a large flexible app bar in density-independent pixels.
pub const APP_BAR_LARGE_HEIGHT_DP: f32 = 152.0;
/// Toolbar height of a small (sliver) app bar in dp.
///
/// Flutter's `kToolbarHeight` (`material/constants.dart:30`), the
/// `SliverAppBar.toolbarHeight` default (`material/app_bar.dart:1600`).
pub const APP_BAR_TOOLBAR_HEIGHT_DP: f32 = 56.0;
/// Toolbar height of the flexible medium/large app bars in dp.
///
/// Their `_ScrollUnderFlexibleConfig.collapsedHeight`
/// (`material/app_bar.dart:2580,2603`), also their named-constructor
/// `toolbarHeight` defaults (`:1671,1742`).
pub const APP_BAR_FLEXIBLE_TOOLBAR_HEIGHT_DP: f32 = 64.0;
/// Height of a search app bar in density-independent pixels.
pub const APP_BAR_SEARCH_HEIGHT_DP: f32 = 56.0;
/// Total stacked height of a search app bar in density-independent pixels.
///
/// WP-5 (N-07): the title/subtitle column plus the 56 dp search field
/// stack to 128 dp at spawn, honestly above the 56 dp field height
/// [`APP_BAR_SEARCH_HEIGHT_DP`] that [`Md3AppBarVariant::height_dp`]
/// reports. [`Md3AppBarState::height_dp`] reports this stacked total.
pub const APP_BAR_SEARCH_STACKED_HEIGHT_DP: f32 = 128.0;
/// Horizontal padding of the toolbar row, shared by every variant.
///
/// Flutter's `NavigationToolbar` lays its leading, middle and trailing
/// slots out from the bar's edges with no outer padding
/// (`widgets/navigation_toolbar.dart:111-127`); the insets next to the
/// title come from `leadingWidth`/`titleSpacing`/`actionsPadding`.
pub const APP_BAR_HORIZONTAL_PADDING_DP: f32 = 0.0;

/// The Material Design 3 app-bar variant.
///
/// Flexible variants reserve additional vertical space below the title row and
/// collapse it while the content scrolls, which is why they report a larger
/// [`Self::height_dp`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3AppBarVariant {
    /// Single-row app bar, 56 dp high (Flutter's `kToolbarHeight`).
    #[default]
    Small,
    /// Medium flexible app bar, 112 dp high.
    MediumFlexible,
    /// Large flexible app bar, 152 dp high.
    LargeFlexible,
    /// Single-row app bar with the title optically centred between the leading
    /// and trailing actions, 56 dp high.
    CenterAligned,
    /// Search app bar with an embedded search field, 56 dp high.
    SearchAppBar,
}

impl Md3AppBarVariant {
    /// The four canonical app-bar variants in stable declaration order.
    ///
    /// [`Self::CenterAligned`] is a presentation of the small app bar and is
    /// therefore not part of this list, keeping the historical four entries of
    /// `ALL` stable for callers that enumerate it.
    pub const ALL: [Self; 4] = [
        Self::Small,
        Self::MediumFlexible,
        Self::LargeFlexible,
        Self::SearchAppBar,
    ];

    /// Returns the resting height of the app bar in density-independent pixels.
    #[must_use]
    pub const fn height_dp(self) -> f32 {
        match self {
            Self::Small | Self::CenterAligned => APP_BAR_SMALL_HEIGHT_DP,
            Self::MediumFlexible => APP_BAR_MEDIUM_HEIGHT_DP,
            Self::LargeFlexible => APP_BAR_LARGE_HEIGHT_DP,
            Self::SearchAppBar => APP_BAR_SEARCH_HEIGHT_DP,
        }
    }

    /// Returns the total spawned height, including stacked children
    /// (WP-5, N-07). Only the search variant stacks above its field
    /// height; every other variant matches [`Self::height_dp`].
    #[must_use]
    pub const fn stacked_height_dp(self) -> f32 {
        match self {
            Self::SearchAppBar => APP_BAR_SEARCH_STACKED_HEIGHT_DP,
            _ => self.height_dp(),
        }
    }

    /// Returns `true` for the medium and large flexible variants.
    #[must_use]
    pub const fn is_flexible(self) -> bool {
        matches!(self, Self::MediumFlexible | Self::LargeFlexible)
    }

    /// Returns `true` for [`Self::SearchAppBar`].
    #[must_use]
    pub const fn has_search_field(self) -> bool {
        matches!(self, Self::SearchAppBar)
    }

    /// Returns `true` when the title is horizontally centred in the bar.
    #[must_use]
    pub const fn is_centered(self) -> bool {
        matches!(self, Self::CenterAligned)
    }

    /// Returns the bottom corner radius of the bar container.
    ///
    /// Stock Flutter leaves `AppBar.shape`/`SliverAppBar.shape` null
    /// for every variant (including `SliverAppBar.medium`/`.large`),
    /// and `Material`'s default shape is a rectangle, so the corners
    /// are square in every state — scrolled-under included, where a
    /// rounded corner would show the canvas through the tinted fill
    /// (`app_bar.dart:1243`, `:1599,1670,1741`). Hosts that want the
    /// gallery's rounded flexible bars clip the bar themselves.
    #[must_use]
    pub const fn bottom_radius_dp(self) -> f32 {
        0.0
    }

    /// Returns the sliver toolbar height in density-independent pixels
    /// (md-nav WP-21-2, NAV-03).
    ///
    /// Flutter's base `SliverAppBar` defaults `toolbarHeight` to
    /// `kToolbarHeight` = 56 dp (`material/app_bar.dart:1600`,
    /// `material/constants.dart:30`), so the small/centre-aligned and search
    /// variants use [`APP_BAR_TOOLBAR_HEIGHT_DP`]. The named medium/large
    /// constructors default it to their config collapsed height of 64 dp
    /// (`app_bar.dart:1671,1742,2580,2603`).
    ///
    /// This is the *sliver* toolbar height; the non-sliver small bar rests
    /// at the same value because both resolve to `kToolbarHeight`
    /// ([`Self::height_dp`], `app_bar.dart:924-925`).
    #[must_use]
    pub const fn toolbar_height_dp(self) -> f32 {
        match self {
            Self::MediumFlexible | Self::LargeFlexible => APP_BAR_FLEXIBLE_TOOLBAR_HEIGHT_DP,
            Self::Small | Self::CenterAligned | Self::SearchAppBar => APP_BAR_TOOLBAR_HEIGHT_DP,
        }
    }

    /// Returns the height the bar collapses to once the content scrolls.
    ///
    /// WP-21-2 (NAV-03): the collapsed height is derived from the
    /// toolbar height ([`Self::toolbar_height_dp`]) exactly like
    /// Flutter. The base `SliverAppBar` defaults
    /// `collapsedHeight ?? toolbarHeight` (`material/app_bar.dart:2093`),
    /// so a small sliver collapses to its 56 dp toolbar height, and
    /// the medium/large configs collapse to their
    /// 64 dp toolbar height (`app_bar.dart:2580,2603`).
    ///
    /// The crate renders flexible variants at their expanded height; hosts
    /// that implement the collapse themselves can read this value.
    #[must_use]
    pub const fn collapsed_height_dp(self) -> f32 {
        self.toolbar_height_dp()
    }

    /// Returns the M3 title style of the expanded flexible bar.
    ///
    /// Medium top app bars use `headlineSmall` (24 sp) and large ones
    /// `headlineMedium` (28 sp) while expanded; every other variant keeps
    /// `titleLarge` (22 sp).
    ///
    /// A bottom-aligned spawn (the flexible variants' default, mirroring
    /// `SliverAppBar.medium`/`.large`) resolves this token when no
    /// explicit title style is set; centred spawns keep `titleLarge`.
    #[must_use]
    pub const fn expanded_title_token(self) -> TypeScaleToken {
        match self {
            Self::MediumFlexible => TypeScaleToken::HeadlineSmall,
            Self::LargeFlexible => TypeScaleToken::HeadlineMedium,
            Self::Small | Self::CenterAligned | Self::SearchAppBar => TypeScaleToken::TitleLarge,
        }
    }

    /// Returns the expanded flexible title's bottom padding in
    /// density-independent pixels.
    ///
    /// Flutter's `expandedTitlePadding` is `EdgeInsets.fromLTRB(16, 0, 16, 20)`
    /// for medium and `... 28` for large bars (`material/app_bar.dart:2592`,
    /// `:2623`).
    #[must_use]
    pub const fn expanded_title_padding_dp(self) -> f32 {
        match self {
            Self::MediumFlexible => 20.0,
            Self::LargeFlexible => 28.0,
            Self::Small | Self::CenterAligned | Self::SearchAppBar => 0.0,
        }
    }

    /// Returns the expanded title's *effective* bottom padding for a
    /// title column `title_height_dp` high.
    ///
    /// Flutter's `_RenderExpandedTitleBox` bottom-aligns the title in
    /// the flexible region (`expanded - collapsed` high) with the
    /// padding below it, clamped so the title never starts above the
    /// region top (`app_bar.dart:2418-2436`): when the title plus its
    /// padding is taller than the region (medium: 32 + 20 > 48), the
    /// surplus eats into the padding instead of pushing the title
    /// below the bar.
    #[must_use]
    pub const fn effective_expanded_title_padding_dp(self, title_height_dp: f32) -> f32 {
        let padding = self.expanded_title_padding_dp();
        let region = self.height_dp() - self.collapsed_height_dp();
        let surplus = title_height_dp + padding - region;
        if surplus > 0.0 {
            let effective = padding - surplus;
            if effective > 0.0 { effective } else { 0.0 }
        } else {
            padding
        }
    }
}

/// Clamps an `AppBar` opacity input to `0.0..=1.0` (non-finite
/// values fall back to the opaque Flutter default `1.0`).
pub(super) const fn sanitize_bar_opacity(opacity: f32) -> f32 {
    if !opacity.is_finite() || opacity >= 1.0 {
        1.0
    } else if opacity <= 0.0 {
        0.0
    } else {
        opacity
    }
}

/// Runtime state of an app bar.
///
/// Inserting a new state re-applies the scroll-triggered fill through the
/// observer that every [`crate::components::navigation::Md3AppBar`]
/// installs, so applications can simply replace the component when their
/// scroll offset crosses the threshold:
///
/// ```ignore
/// app.world_mut()
///     .entity_mut(bar)
///     .insert(Md3AppBarState::new(Md3AppBarVariant::Small).with_scrolled(true));
/// ```
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3AppBarState {
    /// Active app-bar variant.
    pub variant: Md3AppBarVariant,
    /// Whether the content below the app bar has scrolled away from the top.
    pub scrolled: bool,
}

impl Md3AppBarState {
    /// Creates an unscrolled state for `variant`.
    #[must_use]
    pub const fn new(variant: Md3AppBarVariant) -> Self {
        Self {
            variant,
            scrolled: false,
        }
    }

    /// Returns this state with the scroll flag set to `scrolled`.
    #[must_use]
    pub const fn with_scrolled(mut self, scrolled: bool) -> Self {
        self.scrolled = scrolled;
        self
    }

    /// Sets the scroll flag and reports whether it actually changed.
    pub const fn set_scrolled(&mut self, scrolled: bool) -> bool {
        if self.scrolled == scrolled {
            return false;
        }
        self.scrolled = scrolled;
        true
    }

    /// Returns `true` when the content has scrolled away from the top.
    #[must_use]
    pub const fn is_scrolled(self) -> bool {
        self.scrolled
    }

    /// Returns the current app-bar height in density-independent pixels.
    ///
    /// This is the *stacked* spawn height
    /// ([`Md3AppBarVariant::stacked_height_dp`]): the search variant
    /// reports the honest 128 dp total (72 dp title/subtitle column
    /// plus the 56 dp field), not the 56 dp field height that
    /// [`Md3AppBarVariant::height_dp`] keeps reporting.
    ///
    /// See md-nav WP-5/NAV-16; Flutter's `AppBar.preferredSize` is the
    /// toolbar plus the bottom slot (`material/app_bar.dart:230`).
    #[must_use]
    pub const fn height_dp(self) -> f32 {
        self.variant.stacked_height_dp()
    }

    /// Returns the container role for the scroll-triggered fill.
    ///
    /// Material deliberately changes the container colour instead of adding a
    /// drop shadow, which keeps the app bar visually attached to the content.
    #[must_use]
    pub const fn fill_token(self) -> SemanticToken {
        if self.scrolled {
            SemanticToken::SurfaceContainer
        } else {
            SemanticToken::Surface
        }
    }
}

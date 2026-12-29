//! Material Design 3 app bars and toolbars.
//!
//! The module provides the app-bar variants (small, medium flexible, large
//! flexible, center-aligned, and search) plus the expressive toolbar that
//! supersedes the deprecated bottom app bar. A docked toolbar can host a FAB
//! through its FAB slot, which renders the "bottom app bar with FAB" pattern.
//!
//! Both components follow the crate's uniform builder contract: a fluent
//! builder spawns a themed entity tree.
//!
//! App bars switch from
//! [`SemanticToken::Surface`](crate::foundations::color::SemanticToken::Surface) to
//! [`SemanticToken::SurfaceContainer`](crate::foundations::color::SemanticToken::SurfaceContainer)
//! when their [`Md3AppBarState`] is marked as scrolled, which is the Material
//! "scroll-triggered fill" behaviour.
//!
//! Like Flutter's `AppBar.scrolledUnderElevation` the scrolled state is
//! *tonal* by default: the 3 dp rung composites the scheme surface tint
//! over the container fill while Material's transparent default shadow
//! paints nothing, unless a host resolves explicit
//! `elevation`/`scrolledUnderElevation`/`shadowColor` values (md-nav
//! WP-26-6/NAV-02), which bind through `ThemeElevation`.

mod app_bar;
mod app_bar_components;
mod app_bar_elevation;
mod app_bar_variant;
mod auto_leading;
mod bottom_app_bar;
mod center_title;
mod collapse;
mod foreground;
mod search_field;
mod sliver_link;
mod toolbar;

pub use app_bar::{
    APP_BAR_FLEXIBLE_TOOLBAR_HEIGHT_DP, APP_BAR_HORIZONTAL_PADDING_DP, APP_BAR_LARGE_HEIGHT_DP,
    APP_BAR_MEDIUM_HEIGHT_DP, APP_BAR_SEARCH_HEIGHT_DP, APP_BAR_SEARCH_STACKED_HEIGHT_DP,
    APP_BAR_SMALL_HEIGHT_DP, APP_BAR_SMALL_TOTAL_HEIGHT_DP, APP_BAR_TOOLBAR_HEIGHT_DP, Md3AppBar,
    Md3AppBarBottom, Md3AppBarCollapse, Md3AppBarMarker, Md3AppBarState, Md3AppBarTitle,
    Md3AppBarTitleAlignment, Md3AppBarToolbarRow, Md3AppBarVariant, md_app_bar,
};
pub(crate) use app_bar_elevation::sync_md3_app_bar_scrolled_under_system;
pub(crate) use auto_leading::sync_app_bar_auto_leading_system;
pub use auto_leading::{
    Md3AppBarAutoLeadingButton, Md3AppBarAutoLeadingKind, Md3AppBarLeading, Md3AppBarLeadingContext,
};
pub use bottom_app_bar::{
    BOTTOM_APP_BAR_NOTCH_MARGIN_DP, Md3BottomAppBar, Md3BottomAppBarClipBehavior, md_bottom_app_bar,
};
pub use center_title::Md3AppBarSlots;
pub(crate) use center_title::sync_app_bar_center_title_system;
pub(crate) use collapse::sync_app_bar_collapse_system;
pub use search_field::Md3AppBarSearchField;
pub(crate) use sliver_link::sync_md3_sliver_link_system;
pub use sliver_link::{MD3_SLIVER_MAX_STRETCH_FRACTION, Md3SliverLink, Md3SliverLinkOptions};
pub use toolbar::{
    Md3Toolbar, Md3ToolbarFabSlot, Md3ToolbarMarker, Md3ToolbarOrientation, Md3ToolbarSpec,
    Md3ToolbarStyle, Md3ToolbarVariant, TOOLBAR_DOCKED_FAB_MARGIN_DP, TOOLBAR_DOCKED_FAB_SIZE_DP,
    TOOLBAR_DOCKED_HEIGHT_DP, TOOLBAR_FLOATING_PADDING_DP, TOOLBAR_FLOATING_RADIUS_DP,
    TOOLBAR_FLOATING_VERTICAL_WIDTH_DP, md_toolbar,
};

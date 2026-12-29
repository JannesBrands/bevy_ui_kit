//! Shared constants, events, and content types of the Cupertino navigation
//! widgets: geometry, tab/back events, and the content slot.

use super::{Color, Component, CupertinoDynamicColor, Entity, EntityEvent};
use crate::foundations::theme::CupertinoThemeData;
use bevy::color::Alpha as _;

/// Re-solves a translucent bar background against the theme scaffold
/// colour (the assumed backdrop), quadrant by quadrant, so Bevy's
/// linear blend lands on Flutter's sRGB blend there. With `exact`
/// (the theme default bar material) the colour+alpha solve lands
/// byte-exactly; an explicit host colour keeps its RGB and only
/// its alpha is re-solved. Solving per appearance quadrant keeps
/// the result correct through light/dark switches via ordinary
/// binding resolution.
pub(super) fn solved_bar_background(
    color: &CupertinoDynamicColor,
    theme: &CupertinoThemeData,
    exact: bool,
) -> CupertinoDynamicColor {
    color.solved_against_backdrop(&theme.scaffold_background_color, |fg, bg, _brightness| {
        if fg.alpha() >= 1.0 {
            fg
        } else if exact {
            bevy_ui_foundation::srgb_exact_color(fg, bg, fg.alpha())
        } else {
            fg.with_alpha(bevy_ui_foundation::srgb_matched_alpha(fg, bg, fg.alpha()))
        }
    })
}

// ── Geometry ────────────────────────────────────────────────────────────────

/// Height of the standard `iOS` navigation bar without the status bar, in
/// density-independent pixels.
///
/// Flutter's `_kNavBarPersistentHeight` is `kMinInteractiveDimensionCupertino`,
/// which is 44 dp.
pub const NAV_BAR_HEIGHT_DP: f32 = 44.0;

/// Height added by the large-title section of a sliver-style navigation bar.
///
/// Flutter's `_kNavBarLargeTitleHeightExtension` is 52 dp, so the expanded
/// header is 96 dp in total.
pub const NAV_BAR_LARGE_TITLE_HEIGHT_DP: f32 = 52.0;

/// Horizontal inset of the leading/trailing slots and the large title.
pub const NAV_BAR_EDGE_PADDING_DP: f32 = 16.0;

/// Bottom padding below the large title.
pub const NAV_BAR_BOTTOM_PADDING_DP: f32 = 8.0;

/// Width of the tappable back-button area.
pub const NAV_BAR_BACK_BUTTON_WIDTH_DP: f32 = 50.0;

/// Glyph size of the leading back chevron.
///
/// Flutter's `_BackChevron` paints `CupertinoIcons.back` at 30 pt.
pub const NAV_BAR_BACK_ICON_SIZE_DP: f32 = 30.0;

/// Minimum spacing between the middle title and the leading /
/// trailing slots (`middleSpacing: 6.0`,
/// `cupertino/nav_bar.dart:1849`).
pub const NAV_BAR_MIDDLE_SPACING_DP: f32 = 6.0;

/// Edge length of the 32 dp icon boxes wrapping leading/trailing
/// slot contents (Flutter's `IconThemeData(size: 32.0)` merge for
/// the toolbar slots, `cupertino/nav_bar.dart:1999-2070`).
pub const NAV_BAR_ICON_BOX_DP: f32 = 32.0;

/// Leading inset of the implied back button's chevron.
///
/// Flutter's back button row starts with 8 dp of padding before the chevron
/// (which itself carries 6 dp start / 2 dp end padding).
pub(super) const NAV_BAR_BACK_BUTTON_LEADING_INSET_DP: f32 = 8.0;

/// Height of the translucent bottom tab bar.
///
/// Flutter's `_kTabBarHeight` is the standard `iOS` 10 value of 50 dp.
pub const TAB_BAR_HEIGHT_DP: f32 = 50.0;

/// Default icon size of a tab bar item.
pub const TAB_BAR_ICON_SIZE_DP: f32 = 30.0;

/// Thickness of the navigation-bar and tab-bar hairlines.
///
/// Flutter paints a `width: 0.0` border, which is one *physical* pixel. At the
/// common 2x device pixel ratio that is 0.5 dp; the crate uses the logical
/// value directly so it stays visible headless.
pub const HAIRLINE_DP: f32 = 0.5;

/// Scroll distance before the large title transfers to the middle slot,
/// in logical pixels (`_kNavBarShowLargeTitleThreshold`, 10 dp,
/// `cupertino/nav_bar.dart:54`).
pub const NAV_BAR_SHOW_LARGE_TITLE_THRESHOLD_DP: f32 = 10.0;

/// Duration of the large-title/middle-title transfer fade in
/// milliseconds (`_kNavBarTitleFadeDuration`, 150 ms,
/// `cupertino/nav_bar.dart:104`).
pub const NAV_BAR_TITLE_FADE_DURATION_MS: u32 = 150;

/// Maximum text scale applied to toolbar titles and actions.
///
/// `_kMaxScaleFactor` (`cupertino/nav_bar.dart:78`): standalone
/// nav-bar content scales within `1.0..=1.235` (Flutter's
/// `_clampedTextScaler`, `nav_bar.dart:2203-2206`); scaffold-wrapped
/// bars use `NoScaling` instead (C56), so the clamp only bites
/// standalone.
pub const NAV_BAR_MAX_SCALE_FACTOR: f32 = 1.235;

/// Minimum scale the damped large-title scaler applies
/// (`_kMinScaleFactor`, 0.9, `cupertino/nav_bar.dart:72`).
pub const NAV_BAR_MIN_SCALE_FACTOR: f32 = 0.9;

/// Damping ratio of the large-title scaler (`_kLargeTitleScaleDampingRatio`,
/// 3.0, `cupertino/nav_bar.dart:83`): the large title grows at a third of
/// the ambient rate (`_dampScaleFactor`, `nav_bar.dart:261-266`).
pub const NAV_BAR_LARGE_TITLE_DAMPING_RATIO: f32 = 3.0;

/// Unscaled height of the sliver nav bar's search field
/// (`_kSearchFieldHeight`, 36 dp, `cupertino/nav_bar.dart:93`).
pub const NAV_BAR_SEARCH_FIELD_HEIGHT_DP: f32 = 36.0;

/// Width reserved for the search field's Cancel button at full
/// expansion (`_kSearchFieldCancelButtonWidth`, 67 dp,
/// `cupertino/nav_bar.dart:89`).
pub const NAV_BAR_SEARCH_CANCEL_WIDTH_DP: f32 = 67.0;

/// Duration of the searchable-nav-bar toggle animation in milliseconds
/// (`_kNavBarSearchDuration`, 300 ms, `cupertino/nav_bar.dart:97`); the
/// curve is `Curves.easeInOut` (`_kNavBarSearchCurve`, `:101`).
pub const NAV_BAR_SEARCH_DURATION_MS: u32 = 300;

/// Default navigation-bar bottom hairline (`0x4D000000` in both appearances).
pub(super) const NAV_BAR_BORDER_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::new(Color::srgba_u8(0, 0, 0, 0x4D));

/// Default tab-bar top hairline (`0x4D000000` light, `0x29000000` dark).
pub(super) const TAB_BAR_BORDER_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0, 0, 0, 0x4D),
    Color::srgba_u8(0, 0, 0, 0x29),
);

// ── Events ──────────────────────────────────────────────────────────────────

/// Emitted when the active tab of a [`crate::components::navigation::CupertinoTabBar`] changes.
///
/// The event targets the tab bar root; [`crate::components::navigation::CupertinoTabScaffold`] observes it on
/// its own tab bar to swap the visible tab view.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoTabChanged {
    /// The tab bar whose active index changed.
    pub entity: Entity,
    /// The newly active zero-based tab index.
    pub index: usize,
}

/// Emitted on every tap of a [`crate::components::navigation::CupertinoTabBar`] item,
/// including re-tapping the already-selected tab (CUP-05).
///
/// Mirrors Flutter's `CupertinoTabBar.onTap` (`bottom_tab_bar.dart:90,
/// 228-232`), which fires for every tap with no same-index suppression;
/// Bevy's `TabList` proposals never re-emit for the selected tab, so
/// this event is emitted by dedicated tap observers on each item (and
/// by the legacy no-`TabList` activation fallback). A tap that changes
/// the selection emits this event first, then [`CupertinoTabChanged`];
/// a re-tap emits only this event. Programmatic `SelectedTab` writes
/// emit neither tap nor (on no change) changed events beyond the
/// existing change semantics. Disabled bars and disabled items emit
/// nothing.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoTabTapped {
    /// The tab bar whose item was tapped.
    pub entity: Entity,
    /// The tapped zero-based tab index.
    pub index: usize,
}

/// Which leading affordance a navigation bar shows.
///
/// Flutter's implied leading resolution
/// (`cupertino/nav_bar.dart:1999-2050`): a route that can pop shows
/// the back chevron (plus label), a fullscreen-dialog route shows a
/// plain "Cancel" button, and a route that cannot pop (or a bar
/// with `automaticallyImplyLeading` off) shows nothing. The host
/// resolves its route state into this enum and passes it with
/// [`CupertinoNavigationBar::leading_kind`](super::CupertinoNavigationBar::leading_kind);
/// without an explicit kind the bar keeps its legacy
/// `back_button && implies_leading` behaviour (`Back` when both
/// hold).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoNavBarLeadingKind {
    /// Back chevron with the previous-page label (the default pop
    /// affordance).
    #[default]
    Back,
    /// Plain "Cancel" text button (fullscreen-dialog routes).
    Cancel,
    /// No implied leading affordance.
    None,
}

impl CupertinoNavBarLeadingKind {
    /// Every kind in stable declaration order.
    pub const ALL: [Self; 3] = [Self::Back, Self::Cancel, Self::None];

    /// Returns `true` for [`Self::Back`].
    #[must_use]
    pub const fn is_back(self) -> bool {
        matches!(self, Self::Back)
    }

    /// Returns `true` for [`Self::Cancel`].
    #[must_use]
    pub const fn is_cancel(self) -> bool {
        matches!(self, Self::Cancel)
    }

    /// Returns `true` for [`Self::None`].
    #[must_use]
    pub const fn is_none_kind(self) -> bool {
        matches!(self, Self::None)
    }
}

/// Emitted when the implied leading back/cancel button of a navigation
/// bar is activated (Flutter's `Navigator.maybePop` call in the back
/// button's `onPressed`, `cupertino/nav_bar.dart:2005-2007,2311-2317`).
///
/// The event targets the back/cancel button entity; `bar` names the
/// navigation bar root the button belongs to. When the bar lives in
/// a route of a [`super::CupertinoNavigator`], the navigator pops
/// that route itself (WP-21-2/CUP-16); outside a navigator the pop
/// stays the host's decision (the same split as
/// [`CupertinoBackSwipe`](super::CupertinoBackSwipe)).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoBackRequested {
    /// The activated leading button entity (the event target).
    pub entity: Entity,
    /// The navigation bar root owning the button.
    pub bar: Entity,
    /// Which affordance was activated.
    pub kind: CupertinoNavBarLeadingKind,
}

/// Duration of the status-bar-tap scroll-to-top animation in milliseconds.
///
/// Flutter eyeballed 500 ms from iOS with `Curves.linearToEaseOut`
/// (`cupertino/page_scaffold.dart:129-133`; WP-16/C58/F8). The exact
/// curve/duration live in the foundation scroll-to-top
/// (`STATUS_BAR_TAP_DURATION_SECS`); this constant names the Flutter value at
/// the Cupertino surface.
pub const STATUS_BAR_TAP_DURATION_MS: u32 = 500;

/// Emitted by the host when the iOS status bar is tapped while this
/// scaffold is in the foreground (Flutter's
/// `CupertinoPageScaffold.handleStatusBarTap`,
/// `cupertino/page_scaffold.dart:114-134`; WP-16/C58/F8).
///
/// The event targets the page (or tab) scaffold root; the scaffold's
/// observer forwards a foundation
/// [`ScrollToTop`](bevy_ui_foundation::ScrollToTop) scoped to the
/// scaffold subtree, so only primary scroll views
/// ([`PrimaryScrollView`](bevy_ui_foundation::PrimaryScrollView))
/// inside it animate to offset zero over 500 ms — Flutter's
/// `primaryScrollController.animateTo(0.0, ...)` guarded to the
/// hit-testable foreground scaffold (`page_scaffold.dart:118-127`),
/// simplified to "the host emits on the foreground scaffold" because
/// Bevy has no status-bar hit test of its own. Bevy/winit delivers no
/// status-bar tap, so — like the keyboard inset — the host owns the
/// signal (OS tap, shortcut, …) and emits this event.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoStatusBarTap {
    /// The scaffold root the tap applies to (the event target).
    pub entity: Entity,
}

/// Emitted when a searchable sliver navigation bar toggles between its
/// inactive and active search states (Flutter's
/// `CupertinoSliverNavigationBar.search` tap handling,
/// `cupertino/nav_bar.dart:1333-1338`).
///
/// The event targets the navigation bar root with the new active state;
/// hosts use it to show/hide search results. The 300 ms `easeInOut`
/// morph itself is driven internally (`step_cupertino_nav_bar_search_system`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoNavBarSearchToggled {
    /// The navigation bar root (the event target).
    pub entity: Entity,
    /// `true` when the search UI just became active.
    pub active: bool,
}

// ── Shared content slot ─────────────────────────────────────────────────────

/// Whether a sliver navigation bar's bottom slot stays pinned.
///
/// `NavigationBarBottomMode` (`cupertino/nav_bar.dart:35-41`):
/// `Automatic` shrinks the bottom away over the first
/// `bottomHeight` of scroll, `Always` keeps it (the searchable
/// variant forces `Always` while the search UI is active).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoNavBarBottomMode {
    /// Shrink the bottom slot as the page scrolls.
    #[default]
    Automatic,
    /// Keep the bottom slot pinned at full height.
    Always,
}

impl CupertinoNavBarBottomMode {
    /// Returns `true` for [`Self::Always`].
    #[must_use]
    pub const fn is_always(self) -> bool {
        matches!(self, Self::Always)
    }
}

/// Content accepted by Cupertino scaffolds and tab views.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum CupertinoContent {
    /// No content.
    #[default]
    Empty,
    /// A text label rendered with the Cupertino body text style.
    Text(String),
    /// A pre-spawned entity re-parented into the slot.
    Entity(Entity),
}

/// Marker for text spawned from [`CupertinoContent::Text`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoContentText;

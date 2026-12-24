//! The sliver-style large-title navigation bar, `CupertinoSliverNavigationBar`.

use super::nav_bar::{CupertinoNavigationBar, CupertinoSliverNavigationBarMarker};
use super::{
    Commands, CupertinoDynamicColor, CupertinoNavBarBottomMode, CupertinoNavBarLeadingKind,
    CupertinoThemeData, Entity, NAV_BAR_BOTTOM_PADDING_DP, NAV_BAR_HEIGHT_DP,
    NAV_BAR_SEARCH_FIELD_HEIGHT_DP, UiRect,
};
use crate::components::text_inputs::CupertinoSearchTextField;

/// Fluent builder for the large-title (sliver-style) navigation bar.
///
/// Flutter's `CupertinoSliverNavigationBar` is a sliver that collapses while
/// the page scrolls. `bevy_ui` has no sliver protocol, so this crate renders
/// it as a header: the standard 44 dp row on top and the 52 dp large-title
/// section below it (96 dp total before extras). Link a scroll view with
/// [`Self::scroll_entity`] to drive scroll-under fade and large-title collapse.
///
/// Flutter also collapses the large title in landscape orientation; without a
/// `MediaQuery` the Bevy header cannot observe that, so
/// [`CupertinoSliverNavigationBar::collapsed`] exposes the same presentation
/// explicitly.
#[derive(Debug, Clone)]
pub struct CupertinoSliverNavigationBar {
    pub(super) bar: CupertinoNavigationBar,
    collapsed: bool,
}

impl CupertinoSliverNavigationBar {
    /// Creates a sliver-style bar with a large title.
    #[must_use]
    pub fn new(large_title: impl Into<String>) -> Self {
        Self {
            bar: CupertinoNavigationBar::large(large_title),
            collapsed: false,
        }
    }

    /// Renders only the 44 dp persistent row.
    ///
    /// Mirrors Flutter's collapsed sliver (landscape orientation or a fully
    /// scrolled page): the large title moves into the middle slot and the
    /// 52 dp extension disappears. An explicit [`Self::middle`] title wins.
    #[must_use]
    pub const fn collapsed(mut self) -> Self {
        self.collapsed = true;
        self
    }

    /// Sets or replaces the centred middle title.
    #[must_use]
    pub fn middle(mut self, title: impl Into<String>) -> Self {
        self.bar.middle = Some(title.into());
        self
    }

    /// Replaces the leading slot with a pre-spawned entity.
    #[must_use]
    pub fn leading(mut self, entity: Entity) -> Self {
        self.bar = self.bar.leading(entity);
        self
    }

    /// Shows or hides the implied leading back button.
    #[must_use]
    pub fn back_button(mut self, show: bool) -> Self {
        self.bar = self.bar.back_button(show);
        self
    }

    /// Appends a trailing action entity.
    #[must_use]
    pub fn trailing(mut self, entity: Entity) -> Self {
        self.bar = self.bar.trailing(entity);
        self
    }

    /// Overrides the translucent bar fill.
    #[must_use]
    pub fn background(mut self, color: CupertinoDynamicColor) -> Self {
        self.bar = self.bar.background(color);
        self
    }

    /// Overrides the bottom hairline colour.
    #[must_use]
    pub fn border(mut self, color: CupertinoDynamicColor) -> Self {
        self.bar = self.bar.border(color);
        self
    }

    /// Sets the bottom widget below the toolbar row.
    #[must_use]
    pub fn bottom(mut self, entity: Entity) -> Self {
        self.bar = self.bar.bottom(entity);
        self
    }

    /// Overrides the toolbar row padding.
    #[must_use]
    pub fn padding(mut self, padding: UiRect) -> Self {
        self.bar = self.bar.padding(padding);
        self
    }

    /// Stores the sliver stretch flag (see
    /// [`CupertinoNavigationBar::stretch`]).
    #[must_use]
    pub const fn stretch(mut self, stretch: bool) -> Self {
        self.bar.stretch = stretch;
        self
    }

    /// Sets the previous page title shown next to the back chevron.
    #[must_use]
    pub fn previous_page_title(mut self, title: impl Into<String>) -> Self {
        self.bar = self.bar.previous_page_title(title);
        self
    }

    /// Controls whether the leading back button may be implied.
    #[must_use]
    pub const fn implies_leading(mut self, implies: bool) -> Self {
        self.bar.implies_leading = implies;
        self
    }

    /// Links a scroll view driving the scroll-under fade and
    /// large-title collapse (see
    /// [`CupertinoNavigationBar::scroll_entity`]).
    #[must_use]
    pub const fn scroll_entity(mut self, entity: Entity) -> Self {
        self.bar.scroll_entity = Some(entity);
        self
    }

    /// Creates the searchable variant (Flutter's
    /// `CupertinoSliverNavigationBar.search`,
    /// `cupertino/nav_bar.dart:1009-1038`): the search field sits in
    /// the bottom slot; tapping it activates the search morph (row,
    /// slots, and large title collapse, Cancel slides in) and tapping
    /// Cancel reverses it, each transition emitting
    /// [`CupertinoNavBarSearchToggled`](super::CupertinoNavBarSearchToggled).
    #[must_use]
    pub fn search(large_title: impl Into<String>, search_field: CupertinoSearchTextField) -> Self {
        let mut bar = CupertinoNavigationBar::large(large_title);
        bar.search_field = Some(search_field);
        Self {
            bar,
            collapsed: false,
        }
    }

    /// Attaches (or replaces) the search field of the searchable
    /// variant; see [`Self::search`].
    #[must_use]
    pub fn search_field(mut self, field: CupertinoSearchTextField) -> Self {
        self.bar.search_field = Some(field);
        self
    }

    /// Sets the implied leading affordance (see
    /// [`CupertinoNavigationBar::leading_kind`]).
    #[must_use]
    pub const fn leading_kind(mut self, kind: CupertinoNavBarLeadingKind) -> Self {
        self.bar.leading_kind = Some(kind);
        self
    }

    /// Controls `automaticBackgroundVisibility` (see
    /// [`CupertinoNavigationBar::automatic_background_visibility`]).
    #[must_use]
    pub const fn automatic_background_visibility(mut self, automatic: bool) -> Self {
        self.bar.automatic_background_visibility = automatic;
        self
    }

    /// Stores `enableBackgroundFilterBlur` (see
    /// [`CupertinoNavigationBar::enable_background_filter_blur`]).
    #[must_use]
    pub const fn enable_background_filter_blur(mut self, enable: bool) -> Self {
        self.bar.enable_background_filter_blur = enable;
        self
    }

    /// Declares the height of the [`Self::bottom`] slot (see
    /// [`CupertinoNavigationBar::bottom_height`]).
    #[must_use]
    pub const fn bottom_height(mut self, height_dp: f32) -> Self {
        self.bar.bottom_height_dp = height_dp.max(0.0);
        self
    }

    /// Sets whether the bottom slot shrinks while scrolling (see
    /// [`CupertinoNavigationBar::bottom_mode`]).
    #[must_use]
    pub const fn bottom_mode(mut self, mode: CupertinoNavBarBottomMode) -> Self {
        self.bar.bottom_mode = mode;
        self
    }

    /// Controls `alwaysShowMiddle` (see
    /// [`CupertinoNavigationBar::always_show_middle`]).
    #[must_use]
    pub const fn always_show_middle(mut self, always: bool) -> Self {
        self.bar.always_show_middle = always;
        self
    }

    /// Sets the host route title for automatic derivation (see
    /// [`CupertinoNavigationBar::route_title`]).
    #[must_use]
    pub fn route_title(mut self, title: impl Into<String>) -> Self {
        self.bar.route_title = Some(title.into());
        self
    }

    /// Controls `automaticallyImplyTitle` (see
    /// [`CupertinoNavigationBar::automatically_imply_title`]).
    #[must_use]
    pub const fn automatically_imply_title(mut self, imply: bool) -> Self {
        self.bar.automatically_imply_title = imply;
        self
    }

    /// Keeps the header clear of the top safe-area inset; see
    /// [`CupertinoNavigationBar::apply_safe_area`].
    #[must_use]
    pub const fn apply_safe_area(mut self, apply: bool) -> Self {
        self.bar.apply_safe_area = apply;
        self
    }

    /// Returns `true` when the top safe-area inset is applied.
    #[must_use]
    pub const fn applies_safe_area(&self) -> bool {
        self.bar.apply_safe_area
    }

    /// Returns the total header height in density-independent pixels.
    #[must_use]
    pub fn height_dp(&self) -> f32 {
        if self.collapsed {
            let mut height = NAV_BAR_HEIGHT_DP + self.bar.bottom_height_dp;
            if self.bar.search_field.is_some() {
                height += NAV_BAR_SEARCH_FIELD_HEIGHT_DP + NAV_BAR_BOTTOM_PADDING_DP;
            }
            height
        } else {
            self.bar.height_dp()
        }
    }

    /// Spawns the header as a child of `parent` and returns its root entity.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let bar: CupertinoNavigationBar = self.clone().into();
        let root = bar.spawn(commands, parent, theme);
        commands
            .entity(root)
            .insert(CupertinoSliverNavigationBarMarker);
        root
    }
}

impl From<CupertinoSliverNavigationBar> for CupertinoNavigationBar {
    fn from(value: CupertinoSliverNavigationBar) -> Self {
        let mut bar = value.bar;
        if value.collapsed {
            if bar.middle.is_none() {
                bar.middle = bar.effective_large_title().map(ToOwned::to_owned);
            }
            bar.large_title = None;
            // The route title must not re-derive the large section
            // the collapse just removed.
            bar.route_title = None;
        }
        bar
    }
}

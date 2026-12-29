//! Title marker and host-driven collapse/bottom state components of
//! [`Md3AppBar`](super::app_bar::Md3AppBar), split out of `app_bar.rs`
//! for the 1,000-line limit; `app_bar` re-exports every item so the
//! historical `bars::app_bar::…` paths are unchanged.

use bevy::ecs::component::Component;

/// Marker on the rendered app-bar title text (WP-5, N-04).
///
/// The collapse sync resolves the title through this marker to swap its
/// type token between the expanded flexible token and `titleLarge`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3AppBarTitle;

/// Host-driven collapse fraction of a flexible app bar (WP-5, N-04).
///
/// `fraction` is `0.0` fully expanded and `1.0` fully collapsed to
/// [`super::app_bar_variant::Md3AppBarVariant::collapsed_height_dp`]; hosts derive it from their
/// scroll offset (`offset / (expanded - collapsed)`) since Bevy has no
/// sliver contract.
///
/// Inserting or mutating this component interpolates the root height,
/// swaps the title token at the halfway point, and scales the
/// expanded-title bottom padding. Without it the bar keeps its static
/// spawned height.
///
/// Scroll-coupled bars (WP-11) drive this component from the foundation
/// collapse link instead (see [`super::app_bar::Md3AppBar::sliver_link`]); negative
/// fractions stretch the bar past its expanded height (the sync clamps
/// them to `-1.0` and the height formula extrapolates linearly, while the
/// title token/padding stay at their expanded values).
///
/// Fractions above `1.0` (WP-21-2, NAV-03) scroll an unpinned bar off:
/// the sync extends them until the toolbar portion reaches `0.0`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3AppBarCollapse {
    /// Collapse fraction (clamped by the sync; negative values are
    /// the bounded stretch range, values above `1.0` scroll off).
    pub fraction: f32,
}

impl Md3AppBarCollapse {
    /// Creates a collapse component at `fraction` (`0.0` expanded).
    #[must_use]
    pub const fn new(fraction: f32) -> Self {
        Self { fraction }
    }
}

/// Configured height of an app-bar bottom slot (WP-5, F-11).
///
/// Attached to the bar root by [`super::app_bar::Md3AppBar::bottom`]; the collapse sync
/// adds it to the interpolated toolbar height.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3AppBarBottom {
    /// Bottom slot height in density-independent pixels.
    pub height_dp: f32,
}

/// Vertical placement of an app-bar title.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3AppBarTitleAlignment {
    /// Title vertically centred in the bar.
    ///
    /// This is the spawn default for the single-row variants and matches
    /// the gallery reference bars, which pass the title through Flutter's
    /// `AppBar.title` inside the toolbar row.
    #[default]
    Center,
    /// Title anchored to the bottom of the bar.
    ///
    /// Material's flexible top app bars place their expanded title at the
    /// bottom and add [`super::app_bar_variant::Md3AppBarVariant::expanded_title_padding_dp`] below it
    /// (`SliverAppBar.medium`/`.large`, `material/app_bar.dart:2572-2625`).
    Bottom,
}

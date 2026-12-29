//! Scroll-coupled app-bar adapter (md-nav WP-11, NAV-05/08a/F2).
//!
//! [`Md3AppBar::sliver_link`](super::app_bar::Md3AppBar::sliver_link)
//! stamps a foundation [`CollapseLink`] plus [`CollapseFraction`] on
//! the bar root (expanded/collapsed heights from the variant, the
//! same interpolation the host-driven
//! [`Md3AppBarCollapse`](super::app_bar::Md3AppBarCollapse) sync
//! already paints).
//!
//! This module's sync maps the generic fraction onto that component
//! and derives the scrolled-under fill from the same scroll entity:
//! Flutter's `_scrolledUnder` is `metrics.extentBefore > 0`
//! (`material/app_bar.dart:855-857`), so the adapter sets
//! `Md3AppBarState.scrolled` from `offset > 0` and re-points the
//! container token (`surface` ↔ `surfaceContainer`, the tonal
//! scrolled-under fill at `app_bar.dart:934-951`).
//!
//! Single-writer contract: while a bar carries an [`Md3SliverLink`],
//! the adapter owns its `Md3AppBarCollapse.fraction`,
//! `Md3AppBarState.scrolled`, the resolved elevation/tint paint
//! (WP-26-6/NAV-02), the toolbar row's and bottom slot's
//! [`ThemeColorAlpha`] (the Flutter delegate toolbar/bottom
//! opacities, WP-21-2/NAV-03), and (when supplied) the
//! flexible-space entity's alpha.
//!
//! Hosts must not drive those components on the same bar.
//!
//! Restlücke (documented): `Md3AppBar` carries a `flexibleSpace`
//! slot since WP-26-6/NAV-04 (builder or link options, first child
//! behind the toolbar row), but the title crossfade is still
//! reduced to an endpoint swap — the flexible-space entity fades
//! out once the fraction crosses the existing collapse-token
//! threshold `0.5`, while the toolbar title stays opaque.
//!
//! Flutter's full `FlexibleSpaceBar` crossfade and collapse/stretch modes
//! (`material/app_bar.dart:1373-1379`, `flexible_space_bar.dart:89-90`)
//! are deliberately not faked.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::ui::{BackgroundColor, ScrollPosition};
use bevy_ui_foundation::numeric::{finite_or, positive_or};
use bevy_ui_foundation::{CollapseFraction, CollapseLink, EasingCurve};

use super::app_bar::{Md3AppBarCollapse, Md3AppBarState, Md3AppBarVariant};
use super::app_bar_elevation::Md3AppBarElevationStyle;
use super::app_bar_elevation::Md3AppBarExplicitFill;
use crate::foundations::elevation::{ThemeElevation, apply_surface_tint};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeColorAlpha};

/// Lowest fraction the MD3 adapter forwards (bounded stretch).
///
/// One collapse range of stretch travel above the expanded height;
/// the foundation link bounds by its own stretch range first.
pub const MD3_SLIVER_MAX_STRETCH_FRACTION: f32 = -1.0;

/// Options for [`Md3AppBar::sliver_link`](super::app_bar::Md3AppBar::sliver_link)
/// (Flutter `SliverAppBar` flags, `material/app_bar.dart:1593-1597`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity options; each flag mirrors an independent SliverAppBar property (pinned/floating/snap/stretch)"
)]
pub struct Md3SliverLinkOptions {
    /// Keep the (collapsed) bar visible at the top
    /// (`SliverAppBar.pinned`).
    pub pinned: bool,
    /// Reveal the bar on upward scroll (`SliverAppBar.floating`).
    pub floating: bool,
    /// Snap fully in/out at rest (`SliverAppBar.snap`; requires
    /// `floating`, `material/app_bar.dart:1609`).
    pub snap: bool,
    /// Stretch past the expanded height on overscroll
    /// (`SliverAppBar.stretch`).
    pub stretch: bool,
    /// Overscroll range mapped to the negative fraction floor
    /// (`SliverAppBar.stretchTriggerOffset`, default `100`,
    /// `material/app_bar.dart:1597`).
    pub stretch_range_dp: f32,
    /// Optional flexible-space entity whose alpha swaps at the
    /// `0.5` collapse threshold (see the module Restlücke).
    pub flexible_space: Option<Entity>,
    /// Explicit collapsed toolbar height (`SliverAppBar.collapsedHeight`,
    /// `material/app_bar.dart:1591,1875`); `None` derives it from the
    /// toolbar height (WP-21-2, NAV-03).
    pub collapsed_height_dp: Option<f32>,
    /// Explicit expanded toolbar height (`SliverAppBar.expandedHeight`,
    /// `material/app_bar.dart:1592,1885`); `None` derives it from the
    /// variant height.
    pub expanded_height_dp: Option<f32>,
}

impl Default for Md3SliverLinkOptions {
    fn default() -> Self {
        Self {
            pinned: false,
            floating: false,
            snap: false,
            stretch: false,
            stretch_range_dp: bevy_ui_foundation::DEFAULT_COLLAPSE_STRETCH_RANGE_DP,
            flexible_space: None,
            collapsed_height_dp: None,
            expanded_height_dp: None,
        }
    }
}

impl Md3SliverLinkOptions {
    /// Creates options with Flutter's `SliverAppBar` defaults (all
    /// flags off, stretch range `100`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pinned: false,
            floating: false,
            snap: false,
            stretch: false,
            stretch_range_dp: bevy_ui_foundation::DEFAULT_COLLAPSE_STRETCH_RANGE_DP,
            flexible_space: None,
            collapsed_height_dp: None,
            expanded_height_dp: None,
        }
    }

    /// Creates the options of Flutter's named sliver constructors
    /// for `variant` (md-nav WP-21-2, NAV-03): the base
    /// `SliverAppBar` defaults are all flags off
    /// (`material/app_bar.dart:1593-1597`), while
    /// `SliverAppBar.medium`/`.large` additionally default
    /// `pinned = true` (`:1665,1736`).
    #[must_use]
    pub const fn for_variant(variant: Md3AppBarVariant) -> Self {
        let pinned = match variant {
            Md3AppBarVariant::MediumFlexible | Md3AppBarVariant::LargeFlexible => true,
            Md3AppBarVariant::Small
            | Md3AppBarVariant::CenterAligned
            | Md3AppBarVariant::SearchAppBar => false,
        };
        Self {
            pinned,
            floating: false,
            snap: false,
            stretch: false,
            stretch_range_dp: bevy_ui_foundation::DEFAULT_COLLAPSE_STRETCH_RANGE_DP,
            flexible_space: None,
            collapsed_height_dp: None,
            expanded_height_dp: None,
        }
    }

    /// Sets `pinned`.
    #[must_use]
    pub const fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// Sets `floating`.
    #[must_use]
    pub const fn floating(mut self, floating: bool) -> Self {
        self.floating = floating;
        self
    }

    /// Sets `snap`.
    #[must_use]
    pub const fn snap(mut self, snap: bool) -> Self {
        self.snap = snap;
        self
    }

    /// Sets `stretch`.
    #[must_use]
    pub const fn stretch(mut self, stretch: bool) -> Self {
        self.stretch = stretch;
        self
    }

    /// Sets the stretch overscroll range; negative or non-finite
    /// values sanitise to `0.0`.
    #[must_use]
    pub const fn stretch_range_dp(mut self, range_dp: f32) -> Self {
        self.stretch_range_dp = positive_or(range_dp, 0.0);
        self
    }

    /// Supplies the flexible-space entity for the alpha swap.
    #[must_use]
    pub const fn flexible_space(mut self, entity: Entity) -> Self {
        self.flexible_space = Some(entity);
        self
    }

    /// Sets the explicit collapsed toolbar height
    /// (`SliverAppBar.collapsedHeight`); non-positive or non-finite
    /// values clear the override (the toolbar-derived default
    /// returns, WP-21-2).
    #[must_use]
    pub const fn collapsed_height_dp(mut self, height_dp: f32) -> Self {
        self.collapsed_height_dp = if height_dp.is_finite() && height_dp > 0.0 {
            Some(height_dp)
        } else {
            None
        };
        self
    }

    /// Sets the explicit expanded toolbar height
    /// (`SliverAppBar.expandedHeight`); non-positive or non-finite
    /// values clear the override (the variant-height default returns).
    #[must_use]
    pub const fn expanded_height_dp(mut self, height_dp: f32) -> Self {
        self.expanded_height_dp = if height_dp.is_finite() && height_dp > 0.0 {
            Some(height_dp)
        } else {
            None
        };
        self
    }
}

/// Adapter marker/state on a bar root carrying a scroll link: the
/// scroll entity plus the options the fraction mapping reads.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3SliverLink {
    /// Entity carrying the driving `ScrollPosition`.
    pub scroll: Entity,
    /// Link options supplied to
    /// [`Md3AppBar::sliver_link`](super::app_bar::Md3AppBar::sliver_link).
    pub options: Md3SliverLinkOptions,
    /// Toolbar-row entity whose [`ThemeColorAlpha`] receives the
    /// delegate toolbar opacity (WP-21-2, NAV-03).
    pub toolbar_row: Option<Entity>,
    /// Bottom-slot entity whose [`ThemeColorAlpha`] receives the
    /// delegate bottom opacity (WP-21-2, NAV-03).
    pub bottom: Option<Entity>,
}

/// Applies Flutter's `AppBar` opacity painting transform
/// `Interval(0.25, 1.0, Curves.fastOutSlowIn)` to a raw
/// toolbar/bottom opacity (`material/app_bar.dart:984-989,1173-1182`):
/// `0.25` and below paint fully transparent, `1.0` stays opaque.
#[allow(
    clippy::redundant_pub_crate,
    reason = "used by the app-bar spawn in the sibling module; crate-private like the other bar helpers"
)]
pub(crate) fn app_bar_opacity_transform(raw_opacity: f32) -> f32 {
    let raw = sanitize_opacity(raw_opacity);
    if raw <= 0.25 {
        0.0
    } else {
        EasingCurve::FastOutSlowIn.ease((raw - 0.25) / 0.75)
    }
}

/// Clamps `opacity` into `0.0..=1.0`; non-finite values count as fully opaque.
const fn sanitize_opacity(opacity: f32) -> f32 {
    if !opacity.is_finite() || opacity >= 1.0 {
        1.0
    } else if opacity <= 0.0 {
        0.0
    } else {
        opacity
    }
}

/// Maps foundation [`CollapseFraction`]s onto MD3 app bars: writes
/// `Md3AppBarCollapse.fraction` (clamped to the adapter stretch
/// floor and the link's scroll-off maximum, WP-21-2), derives
/// `scrolled` from the scroll offset, writes the delegate
/// toolbar/bottom opacities (painting-transformed) onto the toolbar
/// row and bottom slot, and swaps the flexible-space alpha at the
/// `0.5` threshold. Runs before the collapse sync so the height
/// interpolation paints the fraction the same frame.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system signature: separate queries per role keep the adapter writes borrow-safe"
)]
#[allow(
    clippy::too_many_lines,
    reason = "cohesive adapter pass: fraction mapping plus scrolled/elevation paint per linked bar"
)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "re-exported through `bars` for the navigation plugin registration"
)]
pub(crate) fn sync_md3_sliver_link_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    bars: Query<(Entity, &Md3SliverLink, &CollapseFraction)>,
    links: Query<&CollapseLink>,
    positions: Query<&ScrollPosition>,
    mut collapses: Query<&mut Md3AppBarCollapse>,
    mut states: Query<&mut Md3AppBarState>,
    mut fills: Query<&mut ThemeBackgroundColor>,
    explicit_fills: Query<&Md3AppBarExplicitFill>,
    elevation_styles: Query<&Md3AppBarElevationStyle>,
    mut elevations: Query<&mut ThemeElevation>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut alphas: Query<&mut ThemeColorAlpha>,
) {
    // Collect first so the per-bar writes below do not borrow the
    // `bars` iteration across the other queries. The link-derived
    // values (range, scroll-off maximum, raw opacities) are copied
    // out here while the bars query is still borrowed.
    type PendingBar = (
        Entity,
        Entity,
        Md3SliverLinkOptions,
        f32,
        f32,
        f32,
        f32,
        f32,
        Option<Entity>,
        Option<Entity>,
        Option<Md3AppBarElevationStyle>,
    );
    let pending: Vec<PendingBar> = bars
        .iter()
        .map(|(bar, link, fraction)| {
            let derived = links.get(bar).ok();
            let range = derived.map_or(0.0, CollapseLink::range_dp);
            let max_fraction = derived.map_or(1.0, CollapseLink::max_fraction).max(1.0);
            let toolbar_opacity = derived.map_or(1.0, CollapseLink::toolbar_opacity);
            let bottom_opacity = derived.map_or(1.0, CollapseLink::bottom_opacity);
            (
                bar,
                link.scroll,
                link.options,
                fraction.0,
                range,
                max_fraction,
                toolbar_opacity,
                bottom_opacity,
                link.toolbar_row,
                link.bottom,
                elevation_styles.get(bar).ok().copied(),
            )
        })
        .collect();
    for (
        bar,
        scroll,
        options,
        raw_fraction,
        range,
        max_fraction,
        raw_toolbar_opacity,
        raw_bottom_opacity,
        toolbar_row,
        bottom_slot,
        elevation_style,
    ) in pending
    {
        let min_fraction = if options.stretch && range > 0.0 && options.stretch_range_dp > 0.0 {
            (-options.stretch_range_dp / range).max(MD3_SLIVER_MAX_STRETCH_FRACTION)
        } else {
            0.0
        };
        let fraction = if raw_fraction.is_finite() {
            raw_fraction.clamp(min_fraction, max_fraction)
        } else {
            0.0
        };
        match collapses.get_mut(bar) {
            Ok(mut collapse) => {
                if collapse.fraction.total_cmp(&fraction) != std::cmp::Ordering::Equal {
                    collapse.fraction = fraction;
                }
            }
            Err(_) => {
                commands
                    .entity(bar)
                    .insert(Md3AppBarCollapse::new(fraction));
            }
        }
        let offset = positions
            .get(scroll)
            .map_or(0.0, |position| finite_or(position.0.y, 0.0));
        let scrolled = offset > 0.0;
        let scrolled_changed = states
            .get_mut(bar)
            .is_ok_and(|mut state| state.set_scrolled(scrolled));
        if scrolled_changed {
            // An explicit widget/theme background wins over the
            // scrolled-under fill in every state (`app_bar.dart:934-951`,
            // WP-20-1/F03); a theme state property resolves its
            // `scrolledUnder` slot on the flip (WP-30-1/MAT-26).
            let state_now = states.get(bar).copied().unwrap_or_else(|_| {
                Md3AppBarState::new(Md3AppBarVariant::Small).with_scrolled(scrolled)
            });
            let fill_token = explicit_fills
                .get(bar)
                .ok()
                .and_then(|fill| fill.resolve(scrolled))
                .unwrap_or_else(|| state_now.fill_token());
            // WP-26-6/NAV-02: mirror the state-insert observer — the
            // elevation binding follows the scrolled flag, and a
            // resolved surface tint repaints as a snapshot instead of
            // the token binding.
            let tint = elevation_style.and_then(|style| style.surface_tint_color);
            if let Some(style) = elevation_style {
                let elevation = if scrolled {
                    style.scrolled_under
                } else {
                    style.resting
                };
                match elevations.get_mut(bar) {
                    Ok(mut current) => {
                        if *current != elevation {
                            *current = elevation;
                        }
                    }
                    Err(_) => {
                        commands.entity(bar).insert(elevation);
                    }
                }
                match tint {
                    // The tint composites only above elevation 0; at rest
                    // the fill keeps its token binding (observer parity).
                    Some(tint_color) if elevation.dp() > 0.0 => {
                        if let Some(theme) = theme.as_deref()
                            && let Ok(mut background) = backgrounds.get_mut(bar)
                        {
                            let scheme = theme.color_scheme();
                            background.0 = apply_surface_tint(
                                scheme.color(fill_token),
                                Some(tint_color),
                                elevation.dp(),
                            );
                        }
                        commands.entity(bar).remove::<ThemeBackgroundColor>();
                    }
                    _ => {
                        if let Ok(mut fill) = fills.get_mut(bar) {
                            fill.0 = fill_token;
                        } else {
                            commands
                                .entity(bar)
                                .insert(ThemeBackgroundColor::new(fill_token));
                        }
                    }
                }
            } else if let Ok(mut fill) = fills.get_mut(bar) {
                fill.0 = fill_token;
            }
        }
        let flexible_target = if fraction >= 0.5 { 0.0 } else { 1.0 };
        write_theme_alpha(&mut alphas, options.flexible_space, flexible_target);
        // WP-21-2: delegate toolbar/bottom opacities through the
        // `AppBar` painting transform (`app_bar.dart:984-989` for the
        // toolbar, `:1173-1182` for the bottom).
        write_theme_alpha(
            &mut alphas,
            toolbar_row,
            app_bar_opacity_transform(raw_toolbar_opacity),
        );
        write_theme_alpha(
            &mut alphas,
            bottom_slot,
            app_bar_opacity_transform(raw_bottom_opacity),
        );
    }
}

/// Writes `target` into `entity`'s [`ThemeColorAlpha`] when it has
/// one and the value changed (absent alphas stay absent).
fn write_theme_alpha(
    alphas: &mut Query<&mut ThemeColorAlpha>,
    entity: Option<Entity>,
    target: f32,
) {
    if let Some(entity) = entity
        && let Ok(mut alpha) = alphas.get_mut(entity)
        && alpha.0.total_cmp(&target) != std::cmp::Ordering::Equal
    {
        alpha.0 = target;
    }
}

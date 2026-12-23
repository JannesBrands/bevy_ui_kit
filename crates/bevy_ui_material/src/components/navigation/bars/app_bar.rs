//! App bar variants, state, builder, and spawn.

use bevy::color::Color;
use bevy::ecs::bundle::Bundle;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::text::{FontSize, Justify, LineBreak, TextColor, TextFont, TextLayout};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, FlexDirection, JustifyContent, Node, Overflow,
    UiRect, Val,
};

use super::app_bar_elevation::{
    Md3AppBarElevationStyle, on_app_bar_state_inserted, resolve_app_bar_elevation,
    stamp_flexible_space,
};
use super::app_bar_variant::sanitize_bar_opacity;
pub use super::app_bar_variant::{
    APP_BAR_FLEXIBLE_TOOLBAR_HEIGHT_DP, APP_BAR_HORIZONTAL_PADDING_DP, APP_BAR_LARGE_HEIGHT_DP,
    APP_BAR_MEDIUM_HEIGHT_DP, APP_BAR_SEARCH_HEIGHT_DP, APP_BAR_SEARCH_STACKED_HEIGHT_DP,
    APP_BAR_SMALL_HEIGHT_DP, APP_BAR_SMALL_TOTAL_HEIGHT_DP, APP_BAR_TOOLBAR_HEIGHT_DP,
    Md3AppBarState, Md3AppBarVariant,
};
use super::auto_leading::Md3AppBarLeading;
use super::center_title::Md3AppBarSlots;
use super::collapse::on_app_bar_collapse_inserted;
use super::foreground::queue_foreground_role;
use super::search_field::{Md3AppBarSearchOptions, spawn_search_field};
use super::sliver_link::{Md3SliverLink, Md3SliverLinkOptions, app_bar_opacity_transform};
use crate::components::containment::spawn_text;
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::interaction::{Md3InteractionState, Md3ScrolledUnder};
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3AppBarThemeData;
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use crate::foundations::safe_area_sync::{Md3SafeAreaPolicy, sanitize_safe_area_inset};
use crate::foundations::state_property::{Md3StateProperty, resolve_state_property};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeColorAlpha, ThemeTextColor};
use crate::foundations::typography::{ThemeTextScaleClamp, ThemeTypography, TypeScaleToken};
use bevy_ui_foundation::{
    CollapseFraction, CollapseLink, TextScaler, UiTextLimits, UiTextOverflow,
};

/// Explicit container fill stamped at spawn (WP-20-1/F03, WP-30-1/MAT-26).
///
/// An explicit widget background (`AppBar.backgroundColor`) wins over the
/// scrolled-under fill in every state, while a theme
/// `AppBarThemeData.backgroundColor` state property is resolved against
/// [`WidgetState.scrolledUnder`](bevy_ui_foundation::WidgetState) on every
/// scrolled flip (`app_bar.dart:534-535,916-953`): the state-insert observer
/// and the sliver-link adapter consult this marker instead of deriving the
/// fill from [`Md3AppBarState::fill_token`] alone.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the sliver-link system signature (pub(crate) for plugin registration) carries this type; pub(crate) keeps it out of the public API while satisfying private-interfaces"
)]
pub(crate) struct Md3AppBarExplicitFill {
    /// Direct widget background token (`AppBar.backgroundColor`), constant
    /// in every state.
    widget_token: Option<SemanticToken>,
    /// Theme background state property (`AppBarThemeData.backgroundColor`),
    /// resolved per scrolled state.
    theme_property: Option<Md3StateProperty<SemanticToken>>,
}

impl Md3AppBarExplicitFill {
    /// Creates the fill source from a widget token and/or theme property.
    pub(crate) const fn new(
        widget_token: Option<SemanticToken>,
        theme_property: Option<Md3StateProperty<SemanticToken>>,
    ) -> Self {
        Self {
            widget_token,
            theme_property,
        }
    }

    /// Resolves the explicit container token for the scrolled state
    /// (`WidgetState.scrolledUnder`), `None` when neither source yields one.
    pub(crate) fn resolve(&self, scrolled: bool) -> Option<SemanticToken> {
        let state = Md3InteractionState {
            scrolled_under: scrolled,
            ..Md3InteractionState::new()
        };
        self.widget_token.or_else(|| {
            self.theme_property
                .as_ref()
                .and_then(|property| property.resolve(state))
                .copied()
        })
    }
}

/// Marker on the rendered app-bar title text (WP-5, N-04).
///
/// The collapse sync resolves the title through this marker to swap its
/// type token between the expanded flexible token and `titleLarge`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3AppBarTitle;

/// Host-driven collapse fraction of a flexible app bar (WP-5, N-04).
///
/// `fraction` is `0.0` fully expanded and `1.0` fully collapsed to
/// [`Md3AppBarVariant::collapsed_height_dp`]; hosts derive it from their
/// scroll offset (`offset / (expanded - collapsed)`) since Bevy has no
/// sliver contract. Inserting or mutating this component interpolates
/// the root height, swaps the title token at the halfway point, and
/// scales the expanded-title bottom padding. Without it the bar keeps
/// its static spawned height.
///
/// Scroll-coupled bars (WP-11) drive this component from the
/// foundation collapse link instead (see [`Md3AppBar::sliver_link`]);
/// negative fractions stretch the bar past its expanded height (the
/// sync clamps them to `-1.0` and the height formula extrapolates
/// linearly, while the title token/padding stay at their expanded
/// values). Fractions above `1.0` (WP-21-2, NAV-03) scroll an
/// unpinned bar off: the sync extends them until the toolbar
/// portion reaches `0.0`.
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
/// Attached to the bar root by [`Md3AppBar::bottom`]; the collapse sync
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
    /// This is the crate default and matches the gallery reference bars, which
    /// pass the title through Flutter's `AppBar.title` inside the toolbar row.
    #[default]
    Center,
    /// Title anchored to the bottom of the bar.
    ///
    /// Material's flexible top app bars place their expanded title at the
    /// bottom and add [`Md3AppBarVariant::expanded_title_padding_dp`] below it
    /// (`SliverAppBar.medium`/`.large`, `material/app_bar.dart:2572-2625`).
    Bottom,
}

/// Fluent builder for a Material Design 3 app bar.
///
/// The builder is generic over the action bundle so callers can attach any
/// [`Bundle`] to the app-bar root with [`Self::action`], following the uniform
/// component contract of the crate.
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; each flag mirrors an independent AppBar property (scrolled, primary, automaticallyImplyLeading, search clear button)"
)]
pub struct Md3AppBar<A: Bundle = ()> {
    title: String,
    subtitle: Option<String>,
    variant: Md3AppBarVariant,
    scrolled: bool,
    title_alignment: Md3AppBarTitleAlignment,
    title_style: Option<TypeScaleToken>,
    leading: Vec<Entity>,
    automatically_imply_leading: bool,
    trailing: Vec<Entity>,
    icon_theme: Option<SemanticToken>,
    actions_icon_theme: Option<SemanticToken>,
    primary: bool,
    top_inset_dp: Option<f32>,
    toolbar_height_dp: Option<f32>,
    leading_width_dp: Option<f32>,
    title_spacing_dp: f32,
    actions_padding_dp: f32,
    bottom: Option<Entity>,
    bottom_height_dp: f32,
    flexible_space: Option<Entity>,
    elevation: Option<ThemeElevation>,
    scrolled_under_elevation: Option<ThemeElevation>,
    shadow_color: Option<Color>,
    surface_tint_color: Option<Color>,
    search_hint: Option<String>,
    search_query: String,
    search_leading: Option<Entity>,
    search_trailing: Vec<Entity>,
    search_clear_button: bool,
    sliver_link: Option<(Entity, Md3SliverLinkOptions)>,
    toolbar_opacity: f32,
    bottom_opacity: f32,
    background_token: Option<SemanticToken>,
    foreground_token: Option<SemanticToken>,
    theme_data: Option<Md3AppBarThemeData>,
    action: A,
}

impl Md3AppBar<()> {
    /// Creates a small app bar with the given title.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            variant: Md3AppBarVariant::Small,
            scrolled: false,
            title_alignment: Md3AppBarTitleAlignment::Center,
            title_style: None,
            leading: Vec::new(),
            // Flutter `AppBar.automaticallyImplyLeading` defaults to true
            // (`material/app_bar.dart:197`); implication itself stays
            // deferred until a leading context appears (NAV-04).
            automatically_imply_leading: true,
            trailing: Vec::new(),
            icon_theme: None,
            actions_icon_theme: None,
            primary: true,
            top_inset_dp: None,
            toolbar_height_dp: None,
            leading_width_dp: None,
            title_spacing_dp: 16.0,
            actions_padding_dp: 0.0,
            bottom: None,
            bottom_height_dp: 0.0,
            flexible_space: None,
            elevation: None,
            scrolled_under_elevation: None,
            shadow_color: None,
            surface_tint_color: None,
            search_hint: None,
            search_query: String::new(),
            search_leading: None,
            search_trailing: Vec::new(),
            search_clear_button: false,
            sliver_link: None,
            // Flutter `AppBar.toolbarOpacity`/`bottomOpacity` default
            // to 1.0 (`material/app_bar.dart:217-218`).
            toolbar_opacity: 1.0,
            bottom_opacity: 1.0,
            background_token: None,
            foreground_token: None,
            theme_data: None,
            action: (),
        }
    }
}

impl<A: Bundle> Md3AppBar<A> {
    /// Selects the app-bar variant.
    #[must_use]
    pub const fn variant(mut self, variant: Md3AppBarVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets an optional supporting subtitle.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Marks the app bar as scrolled, or removes the flag.
    #[must_use]
    pub const fn scrolled(mut self, scrolled: bool) -> Self {
        self.scrolled = scrolled;
        self
    }

    /// Anchors the title to the centre or the bottom of the bar.
    #[must_use]
    pub const fn title_alignment(mut self, alignment: Md3AppBarTitleAlignment) -> Self {
        self.title_alignment = alignment;
        self
    }

    /// Overrides the title's type scale.
    ///
    /// The default is [`TypeScaleToken::TitleLarge`], Flutter's
    /// `_AppBarDefaultsM3.titleTextStyle`. Pass
    /// [`Md3AppBarVariant::expanded_title_token`] for an M3 expanded flexible
    /// title.
    #[must_use]
    pub const fn title_style(mut self, style: TypeScaleToken) -> Self {
        self.title_style = Some(style);
        self
    }

    /// Adds a leading action entity, for example a menu button.
    #[must_use]
    pub fn leading(mut self, entity: Entity) -> Self {
        self.leading.push(entity);
        self
    }

    /// Sets whether the bar implies its leading button when none is set
    /// (`AppBar.automaticallyImplyLeading`, default `true` in Flutter,
    /// `material/app_bar.dart:197`).
    ///
    /// With implication enabled (the default) a deferred sync spawns a
    /// drawer/back/close button into the 56 dp leading slot as soon as a
    /// [`Md3AppBarLeadingContext`](super::auto_leading::Md3AppBarLeadingContext)
    /// is stamped on an ancestor (the scaffold); the button follows
    /// Flutter's priority — drawer over dismissal
    /// (`material/app_bar.dart:1008-1015`). Bars with an explicit
    /// [`Self::leading`] are never implied, and `false` opts out
    /// entirely, leaving the title to stretch to the start.
    #[must_use]
    pub const fn automatically_imply_leading(mut self, imply: bool) -> Self {
        self.automatically_imply_leading = imply;
        self
    }

    /// Adds a trailing action entity, for example an overflow menu button.
    #[must_use]
    pub fn trailing(mut self, entity: Entity) -> Self {
        self.trailing.push(entity);
        self
    }

    /// Applies an icon role to the leading actions (`AppBar.iconTheme`).
    ///
    /// Flutter themes leading icons through `IconThemeData`; the crate walks
    /// the caller-supplied leading subtrees and rebinds their text colour to
    /// `token`.
    #[must_use]
    pub const fn icon_theme(mut self, token: SemanticToken) -> Self {
        self.icon_theme = Some(token);
        self
    }

    /// Applies an icon role to the trailing actions
    /// (`AppBar.actionsIconTheme`).
    #[must_use]
    pub const fn actions_icon_theme(mut self, token: SemanticToken) -> Self {
        self.actions_icon_theme = Some(token);
        self
    }

    /// Overrides the container fill (`AppBar.backgroundColor`).
    ///
    /// Wins over [`Self::theme_data`]'s background and over the
    /// scrolled-under fill in every state
    /// (`app_bar.dart:927-943`); unset, the bar keeps the tonal
    /// `surface` → `surfaceContainer` swap.
    #[must_use]
    pub const fn background_token(mut self, token: SemanticToken) -> Self {
        self.background_token = Some(token);
        self
    }

    /// Overrides the title colour (`AppBar.foregroundColor` applied to
    /// the title text).
    ///
    /// Wins over [`Self::theme_data`]'s foreground; unset, the title
    /// keeps `onSurface`.
    #[must_use]
    pub const fn foreground_token(mut self, token: SemanticToken) -> Self {
        self.foreground_token = Some(token);
        self
    }

    /// Overrides the resting elevation (`AppBar.elevation`,
    /// `app_bar.dart:203`; md-nav WP-26-6/NAV-02).
    ///
    /// Wins over [`Self::theme_data`]'s elevation slots; stored as a
    /// [`ThemeElevation`] binding on the bar root, so a non-zero
    /// resting height paints the elevation shadow (subject to
    /// [`Self::shadow_color`]). Unset, the bar keeps the tonal M3
    /// default: level 0 in both states with the `surface` →
    /// `surfaceContainer` scrolled-under fill swap — Flutter's
    /// implicit 3 dp scrolled-under rung (`app_bar.dart:2524`)
    /// stays tonal instead of painting a shadow.
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = Some(ThemeElevation::new(elevation));
        self
    }

    /// Overrides the resting elevation with a continuous height in
    /// dp (Flutter `AppBar.elevation` is a free `double`, so values
    /// such as 4 dp bind exactly instead of snapping to an M3 rung).
    ///
    /// Wins over [`Self::elevation`] / theme data when called last;
    /// non-finite or negative values collapse to 0 dp.
    #[must_use]
    pub const fn elevation_dp(mut self, elevation_dp: f32) -> Self {
        self.elevation = Some(ThemeElevation::at_dp(elevation_dp));
        self
    }

    /// Overrides the elevation applied while content is scrolled
    /// under the bar (`AppBar.scrolledUnderElevation`,
    /// `app_bar.dart:204`).
    ///
    /// Applied by the state-insert observer (and the sliver-link
    /// adapter) whenever [`Md3AppBarState::scrolled`] flips; unset,
    /// the scrolled state keeps the resting elevation.
    #[must_use]
    pub const fn scrolled_under_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.scrolled_under_elevation = Some(ThemeElevation::new(elevation));
        self
    }

    /// Overrides the scrolled-under elevation with a continuous
    /// height in dp; wins over [`Self::scrolled_under_elevation`]
    /// when called last.
    #[must_use]
    pub const fn scrolled_under_elevation_dp(mut self, elevation_dp: f32) -> Self {
        self.scrolled_under_elevation = Some(ThemeElevation::at_dp(elevation_dp));
        self
    }

    /// Sets the shadow colour under the bar (`AppBar.shadowColor`,
    /// `app_bar.dart:206`), painted through the root's
    /// [`ThemeShadowColor`] elevation channel.
    ///
    /// Wins over [`Self::theme_data`]'s shadow colour; unset, the
    /// elevation runtime falls back to the scheme shadow role (the
    /// M3 default stays shadowless only because the default
    /// elevation is level 0).
    #[must_use]
    pub const fn shadow_color(mut self, color: Color) -> Self {
        self.shadow_color = Some(color);
        self
    }

    /// Sets the surface tint colour (`AppBar.surfaceTintColor`,
    /// `app_bar.dart:207`), composited over the fill at the
    /// effective elevation's M3 opacity (`apply_surface_tint`).
    ///
    /// Wins over [`Self::theme_data`]'s tint; with a tint set the
    /// fill paints as a spawn/observers snapshot (no
    /// `ThemeBackgroundColor` binding), matching the button/bottom
    /// sheet precedent. Unset keeps the token fill in both states.
    #[must_use]
    pub const fn surface_tint_color(mut self, color: Color) -> Self {
        self.surface_tint_color = Some(color);
        self
    }

    /// Sets the component-theme overrides (`AppBarThemeData`,
    /// `app_bar_theme.dart:419-467`) resolved under every explicit
    /// builder parameter (`widget > theme > M3 defaults`, WP-20-1/F03).
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3AppBarThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets whether the bar avoids the top system inset
    /// (`AppBar.primary`, default `true` in Flutter,
    /// `material/app_bar.dart:213`).
    ///
    /// With `primary` set, the safe-area sync adds the viewport's top
    /// inset to the bar's top padding and to its height (the
    /// `SafeArea(bottom: false)` wrap at `material/app_bar.dart:1189-1190`).
    /// Calling [`Self::top_inset_dp`] afterwards re-enables it with
    /// the pinned value.
    #[must_use]
    pub const fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    /// Pins a hard top inset in `dp` instead of reading the viewport.
    ///
    /// The value wins over `Md3ViewportContext.safe_area.top` and
    /// also applies when no viewport context exists; negative or
    /// non-finite values sanitise to `0.0`. Setting it re-enables
    /// [`Self::primary`].
    #[must_use]
    pub const fn top_inset_dp(mut self, inset_dp: f32) -> Self {
        self.primary = true;
        self.top_inset_dp = Some(sanitize_safe_area_inset(inset_dp));
        self
    }

    /// Overrides the toolbar height in density-independent pixels
    /// (`AppBar.toolbarHeight`, WP-5 N-03).
    ///
    /// Defaults to the variant height (64 dp small/centre-aligned, the
    /// Flutter framework default); gallery-style bars pass
    /// [`APP_BAR_SMALL_TOTAL_HEIGHT_DP`] (80) explicitly. Non-positive
    /// or non-finite values clear the override.
    #[must_use]
    pub const fn toolbar_height_dp(mut self, height_dp: f32) -> Self {
        self.toolbar_height_dp = if height_dp.is_finite() && height_dp > 0.0 {
            Some(height_dp)
        } else {
            None
        };
        self
    }

    /// Sets how opaque the toolbar part of the bar is
    /// (`AppBar.toolbarOpacity`, default `1.0` in Flutter,
    /// `material/app_bar.dart:217,656-665`; md-nav WP-21-2, NAV-03).
    ///
    /// Painting follows Flutter's `AppBar` transform
    /// `Interval(0.25, 1.0, fastOutSlowIn)` (`app_bar.dart:984-989`):
    /// values at or below `0.25` paint fully transparent. With a
    /// [`Self::sliver_link`] the scroll-computed Flutter delegate
    /// opacity (`app_bar.dart:1371-1372`) replaces this static value
    /// every frame. Out-of-range values clamp to `0.0..=1.0`;
    /// non-finite values fall back to `1.0`.
    #[must_use]
    pub const fn toolbar_opacity(mut self, opacity: f32) -> Self {
        self.toolbar_opacity = sanitize_bar_opacity(opacity);
        self
    }

    /// Sets how opaque the bottom slot is (`AppBar.bottomOpacity`,
    /// default `1.0` in Flutter, `material/app_bar.dart:218,667-676`;
    /// md-nav WP-21-2, NAV-03).
    ///
    /// Painting follows the same `Interval(0.25, 1.0, fastOutSlowIn)`
    /// transform as the toolbar (`app_bar.dart:1173-1182`). With a
    /// [`Self::sliver_link`] the scroll-computed delegate opacity
    /// (`app_bar.dart:1416`) replaces this static value every frame.
    #[must_use]
    pub const fn bottom_opacity(mut self, opacity: f32) -> Self {
        self.bottom_opacity = sanitize_bar_opacity(opacity);
        self
    }

    /// Sets the tight leading slot width in density-independent pixels
    /// (`AppBar.leadingWidth`, WP-5 N-05). Defaults to 56 dp when a
    /// leading action is present.
    #[must_use]
    pub const fn leading_width_dp(mut self, width_dp: f32) -> Self {
        self.leading_width_dp = if width_dp.is_finite() && width_dp > 0.0 {
            Some(width_dp)
        } else {
            None
        };
        self
    }

    /// Sets the space around the title in density-independent pixels
    /// (`AppBar.titleSpacing`, default 16, WP-5 N-05).
    #[must_use]
    pub const fn title_spacing_dp(mut self, spacing_dp: f32) -> Self {
        self.title_spacing_dp = if spacing_dp.is_finite() && spacing_dp >= 0.0 {
            spacing_dp
        } else {
            0.0
        };
        self
    }

    /// Sets trailing actions padding in density-independent pixels
    /// (`AppBar.actionsPadding`, default 0, WP-5 N-05).
    #[must_use]
    pub const fn actions_padding_dp(mut self, padding_dp: f32) -> Self {
        self.actions_padding_dp = if padding_dp.is_finite() && padding_dp >= 0.0 {
            padding_dp
        } else {
            0.0
        };
        self
    }

    /// Attaches a bottom slot entity below the toolbar row
    /// (`AppBar.bottom`, WP-5 F-11) — the place a `TabBar` mounts under
    /// the app bar. `height_dp` is the slot's reserved height.
    #[must_use]
    pub const fn bottom(mut self, bottom: Entity, height_dp: f32) -> Self {
        self.bottom = Some(bottom);
        self.bottom_height_dp = if height_dp.is_finite() && height_dp > 0.0 {
            height_dp
        } else {
            0.0
        };
        self
    }

    /// Attaches a flexible-space entity behind the toolbar row
    /// (`AppBar.flexibleSpace`, `app_bar.dart:201,1195`; md-nav
    /// WP-26-6/NAV-04).
    ///
    /// The entity becomes the bar root's first child (painted
    /// behind the toolbar row like Flutter's `Stack`), stamped
    /// `PositionType::Absolute` with zero insets, `Overflow::clip`,
    /// and `Pickable::IGNORE` — the host owns its subtree and its
    /// content sizing inside the full bar extent. Combined with
    /// [`Self::sliver_link`], the collapse-link adapter owns the
    /// entity's alpha (the existing endpoint swap at the `0.5`
    /// collapse threshold); a `flexible_space` supplied through
    /// [`Md3SliverLinkOptions::flexible_space`](super::sliver_link::Md3SliverLinkOptions::flexible_space)
    /// takes precedence over this slot for the link. Flutter's
    /// `FlexibleSpaceBar` collapse/stretch modes (parallax/pin/
    /// zoom/blur) are not modelled — see the sliver-link module
    /// Restlücke.
    #[must_use]
    pub const fn flexible_space(mut self, entity: Entity) -> Self {
        self.flexible_space = Some(entity);
        self
    }

    /// Sets the search field hint for [`Md3AppBarVariant::SearchAppBar`]
    /// bars (WP-9, N-07); defaults to the localized "Search" label.
    #[must_use]
    pub fn search_hint(mut self, hint: impl Into<String>) -> Self {
        self.search_hint = Some(hint.into());
        self
    }

    /// Sets the initial search query for search app bars (WP-9, N-07).
    #[must_use]
    pub fn search_query(mut self, query: impl Into<String>) -> Self {
        self.search_query = query.into();
        self
    }

    /// Sets the search field's leading slot (WP-9, N-07).
    #[must_use]
    pub const fn search_leading(mut self, leading: Entity) -> Self {
        self.search_leading = Some(leading);
        self
    }

    /// Adds a trailing slot to the search field (WP-9, N-07).
    #[must_use]
    pub fn search_trailing(mut self, trailing: Entity) -> Self {
        self.search_trailing.push(trailing);
        self
    }

    /// Shows the search field's clear trailing action (WP-9, N-07).
    #[must_use]
    pub const fn search_clear_button(mut self, clear: bool) -> Self {
        self.search_clear_button = clear;
        self
    }

    /// Returns the preferred total height: toolbar height (configured
    /// or variant) plus the bottom slot height (WP-5, F-11).
    ///
    /// Without an explicit (widget or theme) toolbar height the search
    /// variant reserves its stacked total
    /// ([`Md3AppBarVariant::stacked_height_dp`], 128 dp: title/subtitle
    /// column plus the 56 dp field), not the bare 56 dp field height
    /// [`Md3AppBarVariant::height_dp`] reports (B-22-01).
    #[must_use]
    pub const fn preferred_height_dp(&self) -> f32 {
        // WP-20-1/F03: a theme toolbar height sits under the widget
        // parameter, exactly as at spawn.
        let theme_height = match &self.theme_data {
            Some(theme) => match theme.toolbar_height_dp {
                Some(height) if height.is_finite() && height > 0.0 => Some(height),
                _ => None,
            },
            None => None,
        };
        let toolbar = match self.toolbar_height_dp {
            Some(height) => height,
            None => match theme_height {
                Some(height) => height,
                None => self.variant.stacked_height_dp(),
            },
        };
        let bottom = if self.bottom.is_some() {
            self.bottom_height_dp
        } else {
            0.0
        };
        toolbar + bottom
    }

    /// Couples the bar to a scroll entity (md-nav WP-11, NAV-05):
    /// the foundation collapse link derives the collapse fraction
    /// from the entity's `ScrollPosition` (`pinned`/`floating`/
    /// `snap`/`stretch` per [`Md3SliverLinkOptions`]) and the MD3
    /// adapter maps it onto [`Md3AppBarCollapse`] plus the
    /// scrolled-under fill — the Bevy stand-in for a
    /// `SliverAppBar` (`material/app_bar.dart:1567-1613`) without a
    /// sliver protocol. Bars without a link keep the static spawned
    /// height (host-driven fraction unchanged).
    ///
    /// Heights come from the variant ([`Md3AppBarVariant::height_dp`]
    /// expanded, [`Md3AppBarVariant::collapsed_height_dp`] collapsed
    /// = [`Md3AppBarVariant::toolbar_height_dp`], md-nav WP-21-2)
    /// unless `options` overrides them; a small bar's collapsed
    /// height follows an explicitly configured toolbar height like
    /// Flutter's `collapsedHeight ?? toolbarHeight`
    /// (`material/app_bar.dart:2093`), while the flexible variants
    /// keep their 64 dp config collapsed height.
    ///
    /// # Panics (debug builds)
    ///
    /// Panics when the effective collapsed height is below the
    /// effective toolbar height (Flutter:
    /// "`collapsedHeight` has to be larger than or equal to
    /// `toolbarHeight`", `material/app_bar.dart:1612-1613`) or when
    /// `snap` is set without `floating` (`material/app_bar.dart:1609`).
    /// Call [`Self::toolbar_height_dp`]/[`Self::theme_data`] before
    /// this method so the assert sees the final toolbar height.
    #[must_use]
    pub fn sliver_link(mut self, scroll: Entity, options: Md3SliverLinkOptions) -> Self {
        let explicit_toolbar = self.toolbar_height_dp.or_else(|| {
            self.theme_data
                .as_ref()
                .and_then(|theme| theme.toolbar_height_dp)
                .filter(|height| height.is_finite() && *height > 0.0)
        });
        let toolbar_dp = explicit_toolbar.unwrap_or_else(|| self.variant.toolbar_height_dp());
        let collapsed_dp = options
            .collapsed_height_dp
            .unwrap_or_else(|| match self.variant {
                Md3AppBarVariant::MediumFlexible | Md3AppBarVariant::LargeFlexible => {
                    self.variant.collapsed_height_dp()
                }
                _ => toolbar_dp,
            });
        debug_assert!(
            collapsed_dp >= toolbar_dp,
            "collapsedHeight ({collapsed_dp}) has to be larger than or equal to toolbarHeight ({toolbar_dp})"
        );
        debug_assert!(
            !options.snap || options.floating,
            "the snap argument only makes sense for floating app bars"
        );
        self.sliver_link = Some((scroll, options));
        self
    }

    /// Replaces the action bundle attached to the app-bar root.
    #[must_use]
    pub fn action<B: Bundle>(self, action: B) -> Md3AppBar<B> {
        let Self {
            title,
            subtitle,
            variant,
            scrolled,
            title_alignment,
            title_style,
            leading,
            automatically_imply_leading,
            trailing,
            icon_theme,
            actions_icon_theme,
            primary,
            top_inset_dp,
            toolbar_height_dp,
            leading_width_dp,
            title_spacing_dp,
            actions_padding_dp,
            bottom,
            bottom_height_dp,
            flexible_space,
            elevation,
            scrolled_under_elevation,
            shadow_color,
            surface_tint_color,
            search_hint,
            search_query,
            search_leading,
            search_trailing,
            search_clear_button,
            sliver_link,
            toolbar_opacity,
            bottom_opacity,
            background_token,
            foreground_token,
            theme_data,
            ..
        } = self;
        Md3AppBar {
            title,
            subtitle,
            variant,
            scrolled,
            title_alignment,
            title_style,
            leading,
            automatically_imply_leading,
            trailing,
            icon_theme,
            actions_icon_theme,
            primary,
            top_inset_dp,
            toolbar_height_dp,
            leading_width_dp,
            title_spacing_dp,
            actions_padding_dp,
            bottom,
            bottom_height_dp,
            flexible_space,
            elevation,
            scrolled_under_elevation,
            shadow_color,
            surface_tint_color,
            search_hint,
            search_query,
            search_leading,
            search_trailing,
            search_clear_button,
            sliver_link,
            toolbar_opacity,
            bottom_opacity,
            background_token,
            foreground_token,
            theme_data,
            action,
        }
    }

    /// Spawns the app bar as a child of `parent` and returns its entity.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            title,
            subtitle,
            variant,
            scrolled,
            title_alignment,
            title_style,
            leading,
            automatically_imply_leading,
            trailing,
            icon_theme,
            actions_icon_theme,
            primary,
            top_inset_dp,
            toolbar_height_dp,
            leading_width_dp,
            title_spacing_dp,
            actions_padding_dp,
            bottom,
            bottom_height_dp,
            flexible_space,
            elevation,
            scrolled_under_elevation,
            shadow_color,
            surface_tint_color,
            search_hint,
            search_query,
            search_leading,
            search_trailing,
            search_clear_button,
            sliver_link,
            toolbar_opacity,
            bottom_opacity,
            background_token,
            foreground_token,
            theme_data,
            action,
        } = self;
        let scheme = theme.color_scheme();
        // WP-20-1/F03: widget parameter > component theme > M3 default
        // (`AppBarThemeData`, `app_bar_theme.dart:419-467`). Colour
        // state properties resolve against the scrolled state
        // (`WidgetState.scrolledUnder` -> `Md3ScrolledUnder` writer,
        // WP-30-1/MAT-26), including the scrolled-under background slot
        // (`app_bar.dart:534-535,916-953`).
        // WP-24-5: the `Md3Theme.app_bar_theme` field fills the
        // builder clone per field; the ambient icon themes sit under
        // the AppBar slots (primary wins over the ambient theme,
        // `app_bar.dart` icon resolution against
        // `ThemeData.primaryIconTheme`/`iconTheme`).
        let theme_data = theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.app_bar_theme.as_ref());
        let state = Md3AppBarState { variant, scrolled };
        let scrolled_state = Md3InteractionState {
            scrolled_under: state.scrolled,
            ..Md3InteractionState::new()
        };
        let background_style = (background_token.is_some()
            || theme_data.background_color.is_some())
        .then(|| Md3AppBarExplicitFill::new(background_token, theme_data.background_color));
        let explicit_fill = background_style
            .as_ref()
            .and_then(|style| style.resolve(state.scrolled));
        let foreground_token = foreground_token
            .or_else(|| {
                resolve_state_property(None, theme_data.foreground_color.as_ref(), scrolled_state)
                    .copied()
            })
            .unwrap_or(SemanticToken::OnSurface);
        let icon_theme = icon_theme
            .or(theme_data.icon_theme)
            .or_else(|| theme.primary_icon_theme.and_then(|icon| icon.color))
            .or_else(|| theme.icon_theme.and_then(|icon| icon.color));
        let actions_icon_theme = actions_icon_theme.or(theme_data.actions_icon_theme);
        let title_style = title_style.or(theme_data.title_text_style);
        let toolbar_height_dp = toolbar_height_dp.or_else(|| {
            theme_data
                .toolbar_height_dp
                .filter(|height| height.is_finite() && *height > 0.0)
        });
        // WP-26-6/NAV-02: the elevation/shadow/tint slots resolve
        // `widget > builder theme > Md3Theme field > tonal default`
        // (`app_bar.dart:948-955,1234-1240`) and ride on the root as
        // `Md3AppBarElevationStyle`, which the state observer (and the
        // sliver adapter) reapplies on every scrolled flip.
        let resting_elevation =
            resolve_app_bar_elevation(elevation, theme_data.elevation_dp, theme_data.elevation)
                .unwrap_or_else(|| Md3AppBarElevationStyle::tonal_default().resting);
        let scrolled_under_elevation = resolve_app_bar_elevation(
            scrolled_under_elevation,
            theme_data.scrolled_under_elevation_dp,
            theme_data.scrolled_under_elevation,
        )
        .unwrap_or(resting_elevation);
        let resolved_shadow_color = shadow_color.or(theme_data.shadow_color);
        let resolved_surface_tint = surface_tint_color.or(theme_data.surface_tint_color);
        let elevation_style = Md3AppBarElevationStyle {
            resting: resting_elevation,
            scrolled_under: scrolled_under_elevation,
            shadow_color: resolved_shadow_color,
            surface_tint_color: resolved_surface_tint,
        };
        let radius = variant.bottom_radius_dp();
        // A bottom-aligned flexible title spans the full bar height; Flutter
        // places it in a `SizedBox(height: toolbarHeight)` (the gallery's
        // `bottomAlignedTitle` branch). The centred variants instead keep the
        // vertical padding that calibrates the title/subtitle rows.
        let bottom_aligned = title_alignment == Md3AppBarTitleAlignment::Bottom;
        // `.scrolled(true)` has to take effect at spawn time, not only when a
        // later `Md3AppBarState` insert reaches the observer (`bars.rs`
        // `on_app_bar_state_inserted`). Flutter derives the container role and
        // the scrolled-under elevation from the very first build
        // (`material/app_bar.dart` › `_AppBarState._scrolledUnder`).
        //
        // M3 AppBars tonal-elevate through the `surfaceContainer` fill and set
        // `shadowColor: Colors.transparent`; with no explicit
        // elevation/shadow/tint resolved the crate therefore keeps
        // `ElevationLevel::Level0` for both states and paints no drop
        // shadow (`app_bar_defaults_m3.g.dart` › `scrolledUnderElevation`).
        // Explicit host values (WP-26-6/NAV-02) bind through
        // `ThemeElevation::at_dp`/`ThemeShadowColor` instead.
        let initial_elevation = elevation_style.elevation_for(state);

        // The Flutter reference builds the small and centre-aligned bars with
        // `toolbarHeight: 80` (`lib/sections/navigation.dart` `_topAppBar`), the
        // 48 dp action row plus 16 dp vertical padding. With the old 12 dp
        // inset the bar stopped at 72 dp and every following demo sat 8 dp too
        // high. The 112/152 dp flexible bars and the 128 dp search stack are
        // already calibrated against Flutter with the 12 dp inset.
        //
        // The small/centre-aligned variants therefore carry a fixed
        // border-box `height` of [`APP_BAR_SMALL_TOTAL_HEIGHT_DP`] instead of
        // relying on `min_height` alone: with only `min_height: 64` the
        // gallery's title + subtitle column (28 dp title line + 2 dp row gap
        // + 20 dp subtitle line = 50 dp) plus the 32 dp vertical padding
        // drove the panel to 82 dp in the deterministic capture audit,
        // because content taller than the padding box grows a
        // `min_height` node. A fixed height clamps the total to the
        // Flutter `toolbarHeight` of 80 dp, exactly like Flutter's fixed
        // toolbar. The flexible (112/152 dp) variants keep their
        // `min_height` sizing, which the audit measured pixel-identical;
        // the search variant pins the stacked 128 dp total (B-22-01)
        // like the single-row bars, since its title/subtitle column plus
        // the 56 dp field and the 12 dp insets stack to exactly that.
        let vertical_padding = if bottom_aligned {
            0.0
        } else if variant.is_flexible() || variant.has_search_field() {
            12.0
        } else {
            16.0
        };
        // WP-5 (N-03): the toolbar height is honest — the variant height
        // (64 dp for small/centre-aligned) unless the host configured an
        // explicit `toolbar_height_dp` (the gallery's 80 dp). Single-row
        // variants pin it as a fixed height like Flutter's toolbar; the
        // flexible stacks keep `min_height` sizing. The search variant
        // resolves to its stacked total (128 dp, B-22-01) so the root
        // and toolbar row reserve title/subtitle plus field, not the
        // bare 56 dp field height `height_dp()` reports.
        let resolved_toolbar_height =
            toolbar_height_dp.unwrap_or_else(|| variant.stacked_height_dp());
        let fixed_height = match variant {
            Md3AppBarVariant::Small | Md3AppBarVariant::CenterAligned => {
                Val::Px(resolved_toolbar_height)
            }
            _ => Val::Auto,
        };
        let bottom_height = if bottom.is_some() {
            bottom_height_dp
        } else {
            0.0
        };
        let preferred_height = resolved_toolbar_height + bottom_height;
        // An explicit widget/theme background wins over the
        // scrolled-under fill in both states (`app_bar.dart:934-951`).
        let fill_token = explicit_fill.unwrap_or_else(|| state.fill_token());
        // WP-26-6/NAV-02: a resolved surface tint composites over the
        // fill at the effective elevation and paints as a snapshot
        // (no `ThemeBackgroundColor` binding — the button/bottom-sheet
        // precedent), so the token sync cannot erase the blend.
        let initial_background = resolved_surface_tint.map_or_else(
            || scheme.color(fill_token),
            |tint| apply_surface_tint(scheme.color(fill_token), Some(tint), initial_elevation.dp()),
        );
        // WP-5 (F-11): the root is a column — toolbar row first, then the
        // optional bottom slot — so a tab bar can mount under the toolbar.
        let mut root = parent.spawn((
            Md3AppBarMarker,
            state,
            Md3A11yMeta::new(Md3A11yRole::Generic).with_label(title.clone()),
            Node {
                width: Val::Percent(100.0),
                // Single-row variants and the stacked search bar pin the
                // preferred total (the safe-area fold adds insets to pixel
                // geometry); flexible bars keep auto height over the
                // preferred minimum so taller content can still grow.
                height: match variant {
                    Md3AppBarVariant::Small
                    | Md3AppBarVariant::CenterAligned
                    | Md3AppBarVariant::SearchAppBar => Val::Px(preferred_height),
                    _ => Val::Auto,
                },
                min_height: Val::Px(preferred_height),
                flex_direction: FlexDirection::Column,
                border_radius: BorderRadius::px(0.0, 0.0, radius, radius),
                ..Default::default()
            },
            BackgroundColor(initial_background),
            initial_elevation,
            action,
        ));
        if resolved_surface_tint.is_none() {
            root.insert(ThemeBackgroundColor::new(fill_token));
        }
        if let Some(shadow) = resolved_shadow_color {
            root.insert(ThemeShadowColor::new(shadow));
        }
        root.insert(elevation_style);
        if let Some(style) = background_style {
            root.insert(style);
        }
        if state.scrolled {
            root.insert(Md3ScrolledUnder);
        }
        if bottom.is_some() {
            root.insert(Md3AppBarBottom {
                height_dp: bottom_height,
            });
        }
        root.observe(on_app_bar_state_inserted);
        root.observe(on_app_bar_collapse_inserted);
        // `AppBar.primary` (Flutter default `true`,
        // `material/app_bar.dart:213`): the top inset grows both the
        // top padding and the (minimum) height, leaving the content
        // box at its spawn size. At zero insets nothing changes.
        if primary || top_inset_dp.is_some() {
            let mut policy = Md3SafeAreaPolicy::top_primary().maintain_top(primary);
            if let Some(inset) = top_inset_dp {
                policy = policy.top_inset_dp(inset);
            }
            root.insert(policy);
        }
        let owner = root.id();

        if let Some(token) = icon_theme {
            let color = scheme.color(token);
            queue_foreground_role(&mut root.commands(), &leading, token, color);
        }
        if let Some(token) = actions_icon_theme {
            let color = scheme.color(token);
            queue_foreground_role(&mut root.commands(), &trailing, token, color);
        }

        let leading_slot_width = leading_width_dp.unwrap_or(56.0);
        let show_leading_slot = !leading.is_empty() || leading_width_dp.is_some();
        let show_trailing_slot = !trailing.is_empty() || actions_padding_dp > 0.0;
        let rtl = theme.direction.is_rtl();
        // Centre-title slot bookkeeping (md-nav WP-5, NAV-03): the
        // nested spawn closures record the slot/body entities here so
        // the root can be stamped with `Md3AppBarSlots` afterwards. The
        // estimates feed the centre sync before the first layout.
        let estimated_leading_dp = if show_leading_slot {
            leading_slot_width
        } else {
            0.0
        };
        let estimated_trailing_dp = if show_trailing_slot {
            // Standard 48 dp action targets plus the actions padding.
            48.0f32.mul_add(crate::usize_to_f32(trailing.len()), actions_padding_dp)
        } else {
            0.0
        };
        let slots_title_spacing_dp = title_spacing_dp;
        let mut leading_slot_entity: Option<Entity> = None;
        let mut trailing_slot_entity: Option<Entity> = None;
        let mut title_body_entity: Option<Entity> = None;
        let mut toolbar_row_entity: Option<Entity> = None;

        root.with_children(|root_children| {
            // The toolbar row: leading slot, title body, trailing slot.
            let mut row = root_children.spawn((
                Md3AppBarToolbarRow,
                Node {
                    width: Val::Percent(100.0),
                    height: fixed_height,
                    min_height: Val::Px(resolved_toolbar_height),
                    padding: UiRect::axes(
                        Val::Px(APP_BAR_HORIZONTAL_PADDING_DP),
                        Val::Px(vertical_padding),
                    ),
                    // WP-3 (N-09): mirror the slot order in RTL like
                    // Flutter's `NavigationToolbar`
                    // (`navigation_toolbar.dart:111-127`).
                    flex_direction: if rtl {
                        FlexDirection::RowReverse
                    } else {
                        FlexDirection::Row
                    },
                    align_items: AlignItems::Center,
                    ..Default::default()
                },
            ));
            toolbar_row_entity = Some(row.id());
            if show_leading_slot {
                row.with_children(|row_children| {
                    let mut slot = row_children.spawn(Node {
                        width: Val::Px(leading_slot_width),
                        flex_shrink: 0.0,
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        ..Default::default()
                    });
                    leading_slot_entity = Some(slot.id());
                    for entity in &leading {
                        slot.add_child(*entity);
                    }
                });
            }
            row.with_children(|bar| {
                // The search app bar stacks title, subtitle, and its own
                // 56 dp field; the generic 2 dp row gap would add 4 dp
                // there. Keep the gap for title/subtitle-only bars.
                let body_row_gap = if variant.has_search_field() { 0.0 } else { 2.0 };
                // WP-5 (N-05): the title body is in-flow between the
                // leading and trailing slots in every variant, so a long
                // title can never paint over the actions and the body
                // clip (N-06) bounds any overflow. Centre-aligned bars
                // additionally shift this body by margin in the
                // centre-title sync (`center_title`, md-nav WP-5 /
                // NAV-03) so the title centres in the full toolbar
                // width under Flutter's clamp, not in the remaining
                // space.
                let body_node = Node {
                    flex_grow: 1.0,
                    // Issue #10: the in-flow title body shrinks below the
                    // title's intrinsic width (down to zero) so a long
                    // title truncates inside the bar instead of pushing
                    // past the actions.
                    flex_shrink: 1.0,
                    min_width: Val::Px(0.0),
                    height: if bottom_aligned && !variant.is_centered() {
                        Val::Percent(100.0)
                    } else {
                        Val::Auto
                    },
                    margin: UiRect::axes(Val::Px(title_spacing_dp), Val::Px(0.0)),
                    flex_direction: FlexDirection::Column,
                    // Every variant stretches the text nodes to the body
                    // width so over-long lines ellipsise at a definite
                    // width; the centred variant centres the glyphs inside
                    // the stretched nodes instead (issue #120).
                    align_items: AlignItems::Stretch,
                    justify_content: if bottom_aligned && !variant.is_centered() {
                        JustifyContent::FlexEnd
                    } else {
                        JustifyContent::Center
                    },
                    padding: UiRect::bottom(Val::Px(if bottom_aligned && !variant.is_centered() {
                        variant.expanded_title_padding_dp()
                    } else {
                        0.0
                    })),
                    row_gap: Val::Px(body_row_gap),
                    overflow: Overflow::clip(),
                    ..Default::default()
                };
                let body = bar.spawn(body_node).id();
                title_body_entity = Some(body);

                // Bevy ignores the justification of `NoWrap` text. Centred
                // text breaks at any character instead, and its limit of
                // one line cuts it like the unwrapped text.
                let text_layout = if variant.is_centered() {
                    TextLayout::new(Justify::Center, LineBreak::AnyCharacter)
                } else {
                    TextLayout::no_wrap()
                };
                let title_style_token = title_style.unwrap_or(TypeScaleToken::TitleLarge);
                let mut body_commands = bar.commands();
                body_commands.entity(body).with_children(|column| {
                    // WP-5 (N-06): the title scale is capped at 1.34
                    // (`app_bar.dart:1083-1097`) — spawn at the capped
                    // size and pin matching clamps (`ThemeTextScaleClamp`
                    // for the md3 sync, foundation `TextScaler` for
                    // subtree resolution) so scaling cannot regrow it.
                    let style = title_style_token.style();
                    let capped_scale = theme.effective_text_scale().min(1.34);
                    column.spawn((
                        Md3AppBarTitle,
                        TextScaler::clamped_max(1.34),
                        Text::new(title),
                        TextFont {
                            font_size: FontSize::Px(style.size_sp * capped_scale),
                            ..Default::default()
                        },
                        // Issue #10: Flutter's toolbar title stays on one
                        // line and ellipsizes instead of wrapping inside
                        // the fixed-height bar.
                        text_layout,
                        UiTextLimits {
                            max_lines: Some(1),
                            overflow: UiTextOverflow::Ellipsis,
                        },
                        Node {
                            flex_shrink: 1.0,
                            min_width: Val::Px(0.0),
                            ..Default::default()
                        },
                        TextColor(scheme.color(foreground_token)),
                        ThemeTextColor::new(foreground_token),
                        ThemeTypography::new(title_style_token),
                        ThemeTextScaleClamp::new(0.0, 1.34),
                    ));
                    if let Some(subtitle) = subtitle {
                        let subtitle_entity = spawn_text(
                            column,
                            theme,
                            subtitle,
                            SemanticToken::OnSurfaceVariant,
                            TypeScaleToken::BodyMedium,
                        );
                        column.commands().entity(subtitle_entity).insert((
                            text_layout,
                            UiTextLimits {
                                max_lines: Some(1),
                                overflow: UiTextOverflow::Ellipsis,
                            },
                            Node {
                                flex_shrink: 1.0,
                                min_width: Val::Px(0.0),
                                ..Default::default()
                            },
                        ));
                    }
                    if variant.has_search_field() {
                        spawn_search_field(
                            column,
                            theme,
                            &Md3AppBarSearchOptions {
                                hint: search_hint.clone(),
                                query: search_query.clone(),
                                leading: search_leading,
                                trailing: search_trailing.clone(),
                                clear_button: search_clear_button,
                            },
                        );
                    }
                });
            });
            if show_trailing_slot {
                let outer_padding = if rtl {
                    UiRect::left(Val::Px(actions_padding_dp))
                } else {
                    UiRect::right(Val::Px(actions_padding_dp))
                };
                row.with_children(|row_children| {
                    let mut slot = row_children.spawn(Node {
                        flex_shrink: 0.0,
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        padding: outer_padding,
                        ..Default::default()
                    });
                    trailing_slot_entity = Some(slot.id());
                    for entity in &trailing {
                        slot.add_child(*entity);
                    }
                });
            }
        });

        // Stamp the centre-title slots (md-nav WP-5, NAV-03) so the
        // measured sync in `center_title` can shift the title body to
        // the Flutter full-width centre. Other variants keep their
        // spawn-time symmetric margins untouched.
        if variant.is_centered()
            && let Some(body) = title_body_entity
        {
            root.insert(Md3AppBarSlots {
                leading: leading_slot_entity,
                trailing: trailing_slot_entity,
                body,
                title_spacing_dp: slots_title_spacing_dp,
                estimated_leading_dp,
                estimated_trailing_dp,
                rtl,
            });
        }

        // Stamp the auto-leading bookkeeping (md-nav WP-7, NAV-04) so the
        // deferred sync in `auto_leading` can imply a drawer/back/close
        // button into the leading slot once a host context appears on an
        // ancestor. An explicit leading already occupies the slot.
        if let Some(row) = toolbar_row_entity {
            root.insert(Md3AppBarLeading {
                slot: leading_slot_entity,
                row,
                width_dp: leading_slot_width,
                automatically_imply_leading,
                leading_taken: !leading.is_empty(),
                icon_theme,
            });
        }

        // Stamp the scroll coupling (md-nav WP-11, NAV-05; WP-21-2,
        // NAV-03): the foundation link derives the fraction from the
        // scroll entity, the adapter in `sliver_link` maps it here.
        // Heights are total heights including the bottom strip
        // (Flutter `maxExtent`/`minExtent`, `app_bar.dart:1338-1343`):
        // the collapsed portion derives from the toolbar height
        // (small bars follow an explicitly configured toolbar height,
        // flexible bars keep their 64 dp config value), and explicit
        // `collapsedHeight`/`expandedHeight` options win.
        if let Some((scroll, mut options)) = sliver_link {
            // WP-26-6/NAV-04: the builder's `flexible_space` slot is
            // the bar's flexible space; a link-supplied entity wins
            // for the adapter (existing WP-11 contract).
            if options.flexible_space.is_none() {
                options.flexible_space = flexible_space;
            }
            let sliver_toolbar_dp =
                toolbar_height_dp.unwrap_or_else(|| variant.toolbar_height_dp());
            let collapsed_portion_dp =
                options
                    .collapsed_height_dp
                    .unwrap_or_else(|| match variant {
                        Md3AppBarVariant::MediumFlexible | Md3AppBarVariant::LargeFlexible => {
                            variant.collapsed_height_dp()
                        }
                        _ => sliver_toolbar_dp,
                    });
            let expanded_portion_dp = options.expanded_height_dp.unwrap_or_else(|| match variant {
                Md3AppBarVariant::MediumFlexible | Md3AppBarVariant::LargeFlexible => {
                    variant.height_dp()
                }
                // B-22-01: a linked search bar expands to its stacked
                // 128 dp total (not the 56 dp field height), matching
                // the static spawn resolution above; the collapse link
                // would otherwise immediately reset the root to 56 dp.
                _ => variant.stacked_height_dp().max(sliver_toolbar_dp),
            });
            let link = CollapseLink::new(
                scroll,
                expanded_portion_dp + bottom_height,
                collapsed_portion_dp + bottom_height,
            )
            .pinned(options.pinned)
            .floating(options.floating)
            .snap(options.snap)
            .stretch(options.stretch)
            .stretch_range_dp(options.stretch_range_dp)
            .toolbar_height_dp(sliver_toolbar_dp)
            .bottom_height_dp(bottom_height);
            root.insert(link);
            root.insert(CollapseFraction::new(0.0));
            root.insert(Md3SliverLink {
                scroll,
                options,
                toolbar_row: toolbar_row_entity,
                bottom,
            });
            root.insert(Md3AppBarCollapse::new(0.0));
            // The adapter owns the toolbar/bottom alphas while the
            // link is live (WP-21-2): seed them opaque at spawn.
            if let Some(row) = toolbar_row_entity {
                root.commands()
                    .entity(row)
                    .insert(ThemeColorAlpha::new(1.0));
            }
            if let Some(bottom_entity) = bottom {
                root.commands()
                    .entity(bottom_entity)
                    .insert(ThemeColorAlpha::new(1.0));
            }
            if let Some(flexible) = options.flexible_space {
                // Behind the toolbar row; the adapter owns its alpha
                // while the link is live.
                root.insert_children(0, &[flexible]);
                stamp_flexible_space(&mut root.commands(), flexible);
                root.commands()
                    .entity(flexible)
                    .insert(ThemeColorAlpha::new(1.0));
            }
        } else {
            // WP-26-6/NAV-04: the static `flexibleSpace` slot sits
            // behind the toolbar row (first root child) for the
            // bar's whole life; no adapter owns its alpha here.
            if let Some(flexible) = flexible_space {
                root.insert_children(0, &[flexible]);
                stamp_flexible_space(&mut root.commands(), flexible);
            }
            // Static `AppBar.toolbarOpacity`/`bottomOpacity`
            // (WP-21-2): stamp the `Interval(0.25, 1.0,
            // fastOutSlowIn)` painting transform onto the toolbar row
            // and bottom slot when set below the opaque default.
            if toolbar_opacity < 1.0
                && let Some(row) = toolbar_row_entity
            {
                root.commands().entity(row).insert(ThemeColorAlpha::new(
                    app_bar_opacity_transform(toolbar_opacity),
                ));
            }
            if bottom_opacity < 1.0
                && let Some(bottom_entity) = bottom
            {
                root.commands()
                    .entity(bottom_entity)
                    .insert(ThemeColorAlpha::new(app_bar_opacity_transform(
                        bottom_opacity,
                    )));
            }
        }

        if let Some(bottom) = bottom {
            root.add_child(bottom);
            if bottom_height > 0.0 {
                root.commands()
                    .queue(move |world: &mut bevy::ecs::world::World| {
                        if let Some(mut node) = world.get_mut::<Node>(bottom) {
                            node.height = Val::Px(bottom_height);
                            node.min_height = Val::Px(bottom_height);
                        }
                    });
            }
        }

        owner
    }
}

/// Marker component for an app-bar root.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3AppBarMarker;

/// Marker component for the toolbar row inside an app-bar root (WP-5).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3AppBarToolbarRow;

/// Spawns a small app bar with the given title.
pub fn md_app_bar(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    title: impl Into<String>,
) -> Entity {
    Md3AppBar::new(title).spawn(parent, theme)
}

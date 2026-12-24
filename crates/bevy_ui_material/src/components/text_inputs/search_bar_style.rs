//! Search-bar builder setters and slot-foreground queue.
//!
//! Split out of `search_bar.rs` for the 1,000-line limit (md-nav
//! WP-26-6): the `Md3Search` setters for slots/width/border/
//! elevation/shadow/tint/overlay/side/padding and the leading/
//! trailing foreground queue live here; respawn wiring stays in
//! `search_bar`.

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::ecs::world::World;
use bevy::text::TextColor;
use bevy::ui::widget::Text;

use super::search_bar::Md3Search;
use super::search_state::Md3SearchStyle;
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::theme::ThemeTextColor;

impl Md3Search {
    /// Sets the leading slot entity (WP-9, N-33; typically a search icon).
    /// Setting it also narrows the bar's horizontal padding to 8 dp,
    /// unless [`Self::padding_x_dp`] resolves a value (WP-26-6).
    #[must_use]
    pub const fn leading(mut self, leading: Option<Entity>) -> Self {
        self.leading = leading;
        self
    }

    /// Sets the trailing slot entities, rendered after the query text
    /// and before the clear button (WP-9, N-33).
    #[must_use]
    pub fn trailing(mut self, trailing: Vec<Entity>) -> Self {
        self.trailing = trailing;
        self
    }

    /// Sets the bar width constraints in dp (WP-9, N-33; Flutter
    /// `SearchBar.constraints` 360..800 by default).
    #[must_use]
    pub const fn width_range(mut self, min_dp: f32, max_dp: f32) -> Self {
        if min_dp.is_finite() && max_dp.is_finite() && min_dp >= 0.0 && max_dp >= min_dp {
            self.width_range = (min_dp, max_dp);
        }
        self
    }

    /// Overrides the bar border width in dp. Default: contained `0`
    /// (no border — elevation carries the separation), divided `1`.
    #[must_use]
    pub const fn bar_border_width(mut self, width_dp: f32) -> Self {
        self.bar_border_width = if width_dp.is_finite() && width_dp >= 0.0 {
            Some(width_dp)
        } else {
            None
        };
        self
    }

    /// Overrides the bar elevation (`SearchBar.elevation`,
    /// `search_anchor.dart:1422`; md-nav WP-26-6/NAV-13).
    ///
    /// Wins over [`Self::theme_data`]'s elevation slots and binds
    /// through [`ThemeElevation`] on the bar container (the M3
    /// default stays level 3 = 6 dp, `:1866-1867`); a disabled bar
    /// still resolves to level 0.
    #[must_use]
    pub const fn elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = Some(ThemeElevation::new(elevation));
        self
    }

    /// Overrides the bar elevation with a continuous height in dp
    /// (Flutter's `elevation` is a free `double`); wins over
    /// [`Self::elevation`] / theme data when called last.
    #[must_use]
    pub const fn elevation_dp(mut self, elevation_dp: f32) -> Self {
        self.elevation = Some(ThemeElevation::at_dp(elevation_dp));
        self
    }

    /// Sets the shadow colour under the bar (`SearchBar.shadowColor`,
    /// `search_anchor.dart:1424`), painted through the container's
    /// [`crate::foundations::elevation::ThemeShadowColor`] channel.
    /// Wins over theme data; unset
    /// keeps the scheme shadow role at the resolved elevation.
    #[must_use]
    pub const fn shadow_color(mut self, color: Color) -> Self {
        self.shadow_color = Some(color);
        self
    }

    /// Sets the surface tint colour (`SearchBar.surfaceTintColor`,
    /// `search_anchor.dart:1425`), composited over the bar fill at
    /// the resolved elevation's opacity. Wins over theme data;
    /// with a tint set the fill paints as a snapshot (no token
    /// binding on the container), matching the button precedent.
    #[must_use]
    pub const fn surface_tint_color(mut self, color: Color) -> Self {
        self.surface_tint_color = Some(color);
        self
    }

    /// Sets the state overlay colour (`SearchBar.overlayColor`,
    /// `search_anchor.dart:1426`).
    ///
    /// Wins over theme data; resolved onto the bar container as
    /// [`crate::components::text_inputs::Md3SearchBarOverlayColor`]
    /// — the crate's search bar has no
    /// `InkWell` state-layer painter yet, so the colour is carried
    /// for host state-layer systems instead of dropped (Flutter's
    /// per-state `WidgetStateProperty` resolution is not modelled).
    #[must_use]
    pub const fn overlay_color(mut self, color: Color) -> Self {
        self.overlay_color = Some(color);
        self
    }

    /// Sets the border side colour (`SearchBar.side`,
    /// `search_anchor.dart:1427`).
    ///
    /// Wins over theme data and paints as a direct `BorderColor`
    /// snapshot on the bar container; the side width stays the
    /// [`Self::bar_border_width`] slot (divided default 1 dp).
    #[must_use]
    pub const fn side_color(mut self, color: Color) -> Self {
        self.side_color = Some(color);
        self
    }

    /// Sets the bar's horizontal padding in dp (`SearchBar.padding`,
    /// `search_anchor.dart:1429`; md-nav WP-26-6/NAV-13).
    ///
    /// Wins over theme data and over the leading-derived default
    /// (8 dp with a leading slot, 20 dp without); the vertical
    /// padding stays 8 dp. Negative/non-finite values are ignored.
    #[must_use]
    pub const fn padding_x_dp(mut self, padding_dp: f32) -> Self {
        if padding_dp.is_finite() && padding_dp >= 0.0 {
            self.padding_x_dp = Some(padding_dp);
        }
        self
    }
}

/// Queues the foreground role onto every text descendant of `entities`
/// (WP-9 step 5; mirrors `queue_foreground_role` for app-bar slots).
pub(super) fn queue_search_slot_foreground(
    commands: &mut Commands,
    entities: &[Entity],
    token: SemanticToken,
    color: Color,
) {
    for &entity in entities {
        commands.queue(move |world: &mut World| {
            /// Repaints one entity's text colour and recurses into its children.
            fn apply(world: &mut World, entity: Entity, token: SemanticToken, color: Color) {
                if world.get::<Text>(entity).is_some() {
                    if let Some(mut text_color) = world.get_mut::<TextColor>(entity) {
                        text_color.0 = color;
                    }
                    if world.get::<ThemeTextColor>(entity).is_some() {
                        if let Some(mut theme_color) = world.get_mut::<ThemeTextColor>(entity) {
                            theme_color.0 = token;
                        }
                    } else {
                        world.entity_mut(entity).insert(ThemeTextColor::new(token));
                    }
                }
                let children: Vec<Entity> = world
                    .get::<bevy::ecs::hierarchy::Children>(entity)
                    .map_or_else(Vec::new, |children| children.iter().copied().collect());
                for child in children {
                    apply(world, child, token, color);
                }
            }
            apply(world, entity, token, color);
        });
    }
}

/// Container role of the rendered panel for a search style.
///
/// Flutter's `SearchView` paints `surfaceContainerHigh`; the divided
/// extension keeps the lower container it already uses.
pub(super) const fn search_view_token(style: Md3SearchStyle) -> SemanticToken {
    if style.is_divided() {
        SemanticToken::SurfaceContainerLow
    } else {
        SemanticToken::SurfaceContainerHigh
    }
}

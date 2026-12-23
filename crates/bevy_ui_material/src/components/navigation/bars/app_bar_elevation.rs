//! App-bar elevation style, flexible-space stamping, and the
//! state-insert observer (md-nav WP-26-6/NAV-02, NAV-04).
//!
//! Split from `app_bar.rs` for the 1,000-line limit; `app_bar`
//! imports/re-exports the items so existing paths are unchanged.

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::lifecycle::Insert;
use bevy::ecs::observer::On;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::picking::Pickable;
use bevy::ui::{BackgroundColor, Node, Overflow, PositionType, Val};

use super::app_bar::Md3AppBarExplicitFill;
use super::app_bar_variant::Md3AppBarState;
use crate::core::interaction::{Md3InteractionState, Md3ScrolledUnder};
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};

/// Resolved elevation/shadow/tint style (md-nav WP-26-6/NAV-02).
///
/// Stamped on every bar root at spawn from the resolution chain
/// `widget > builder theme > Md3Theme.app_bar_theme > M3 default`
/// (Flutter `AppBar.elevation`/`scrolledUnderElevation`/
/// `shadowColor`/`surfaceTintColor`, `app_bar.dart:203-207,948-955`).
///
/// The state-insert observer and the sliver-link adapter both re-apply it
/// when the scrolled flag flips, so hosts only ever toggle
/// [`Md3AppBarState`]. Defaults stay tonal: both elevations resolve to
/// level 0 and no shadow/tint components are stamped unless a value was
/// explicitly resolved.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the sliver-link adapter (pub(crate) for plugin registration) carries this type; pub(crate) keeps it out of the public API while satisfying private-interfaces"
)]
pub(crate) struct Md3AppBarElevationStyle {
    /// Resting elevation binding (`AppBar.elevation`).
    pub(crate) resting: ThemeElevation,
    /// Scrolled-under elevation binding
    /// (`AppBar.scrolledUnderElevation`); falls back to `resting`
    /// when unset.
    pub(crate) scrolled_under: ThemeElevation,
    /// Shadow colour override (`AppBar.shadowColor`), when resolved.
    pub(crate) shadow_color: Option<Color>,
    /// Surface tint colour (`AppBar.surfaceTintColor`), when resolved.
    pub(crate) surface_tint_color: Option<Color>,
}

impl Md3AppBarElevationStyle {
    /// The tonal M3 default: level 0 in both states, no shadow/tint.
    pub(super) const fn tonal_default() -> Self {
        Self {
            resting: ThemeElevation::new(ElevationLevel::Level0),
            scrolled_under: ThemeElevation::new(ElevationLevel::Level0),
            shadow_color: None,
            surface_tint_color: None,
        }
    }

    /// The elevation binding for `state`.
    pub(super) const fn elevation_for(self, state: Md3AppBarState) -> ThemeElevation {
        if state.scrolled {
            self.scrolled_under
        } else {
            self.resting
        }
    }
}

/// Resolves one elevation slot: the widget/builder binding wins,
/// then the continuous theme `dp`, then the discrete theme level
/// (md-nav WP-26-6/NAV-02; `*_dp` wins over the level field,
/// WP-26-1 precedent).
///
/// Non-finite/negative theme `dp` values are ignored rather than
/// collapsing the slot to 0.
pub(super) fn resolve_app_bar_elevation(
    widget: Option<ThemeElevation>,
    theme_dp: Option<f32>,
    theme_level: Option<ElevationLevel>,
) -> Option<ThemeElevation> {
    widget
        .or_else(|| {
            theme_dp
                .filter(|dp| dp.is_finite() && *dp >= 0.0)
                .map(ThemeElevation::at_dp)
        })
        .or_else(|| theme_level.map(ThemeElevation::new))
}

/// Stamps a flexible-space entity as the bar's full-extent,
/// non-picking background layer (WP-26-6/NAV-04): absolute with
/// zero insets (Flutter hands `flexibleSpace` the bar's full size
/// in its `Stack`, `app_bar.dart:1195`), clipped to the bar, and
/// ignored by picking so the toolbar row keeps its hits.
///
/// The entity's own subtree/content sizing is untouched.
pub(super) fn stamp_flexible_space(commands: &mut Commands, entity: Entity) {
    commands.entity(entity).insert(Pickable::IGNORE);
    commands.queue(move |world: &mut bevy::ecs::world::World| {
        if let Some(mut node) = world.get_mut::<Node>(entity) {
            node.position_type = PositionType::Absolute;
            node.left = Val::Px(0.0);
            node.right = Val::Px(0.0);
            node.top = Val::Px(0.0);
            node.bottom = Val::Px(0.0);
            node.overflow = Overflow::clip();
        }
    });
}

/// Observer that re-applies the scroll-triggered container role
/// and elevation style (md-nav WP-26-6/NAV-02).
///
/// With no explicit elevation resolved this keeps the tonal M3
/// default: Flutter uses `scrolledUnderElevation: 3.0` only for the
/// tonal `surfaceContainer` fill and sets
/// `shadowColor: Colors.transparent` (`app_bar_defaults_m3.g.dart`),
/// so [`ThemeElevation`] stays at [`ElevationLevel::Level0`] and no
/// drop shadow paints.
///
/// Bars that resolved elevations via the builder/theme slots re-apply
/// their `Md3AppBarElevationStyle` (resting ↔ scrolled-under binding,
/// shadow colour, tinted fill snapshot) on every state insert.
pub(super) fn on_app_bar_state_inserted(
    insert: On<Insert<Md3AppBarState>>,
    states: Query<&Md3AppBarState>,
    explicit_fills: Query<&Md3AppBarExplicitFill>,
    elevation_styles: Query<&Md3AppBarElevationStyle>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let Ok(state) = states.get(insert.entity) else {
        return;
    };
    let state = *state;
    // An explicit widget/theme background wins in every state
    // (`app_bar.dart:934-951`, WP-20-1/F03); a theme state property
    // resolves against the scrolled state (`WidgetState.scrolledUnder`,
    // WP-30-1/MAT-26).
    let fill_token = explicit_fills
        .get(insert.entity)
        .ok()
        .and_then(|fill| fill.resolve(state.scrolled))
        .unwrap_or_else(|| state.fill_token());
    let style = elevation_styles
        .get(insert.entity)
        .ok()
        .copied()
        .unwrap_or_else(Md3AppBarElevationStyle::tonal_default);
    let elevation = style.elevation_for(state);
    let mut entity = commands.entity(insert.entity);
    if state.scrolled {
        entity.insert(Md3ScrolledUnder);
    } else {
        entity.remove::<Md3ScrolledUnder>();
    }
    entity.insert(elevation);
    if let Some(shadow) = style.shadow_color {
        entity.insert(ThemeShadowColor::new(shadow));
    }
    match style.surface_tint_color {
        Some(tint) if let Some(theme) = theme.as_deref() => {
            // Snapshot semantics (WP-26-6): repaint the tinted fill
            // for the new state and drop the token binding so the
            // theme colour sync cannot erase the blend.
            let scheme = theme.color_scheme();
            entity
                .insert(BackgroundColor(apply_surface_tint(
                    scheme.color(fill_token),
                    Some(tint),
                    elevation.dp(),
                )))
                .remove::<ThemeBackgroundColor>();
        }
        _ => {
            entity.insert(ThemeBackgroundColor::new(fill_token));
        }
    }
}

/// Mirrors [`Md3AppBarState::scrolled`] into the production
/// [`Md3ScrolledUnder`] marker and [`Md3InteractionState::scrolled_under`]
/// flag (WP-30-1/MAT-26).
///
/// Covers both inserts (spawn / host replacement, also handled by the
/// state observer) and in-place mutations such as the sliver-link adapter's
/// `set_scrolled`.
///
/// The marker is what the central
/// [`crate::core::interaction::sync_md3_scrolled_under_system`] mirrors as
/// well, so app bars feed `WidgetState.scrolledUnder` like Flutter's
/// `_AppBarState._scrolledUnder` (`material/app_bar.dart:824-882`).
#[allow(
    clippy::redundant_pub_crate,
    reason = "re-exported through `bars` for the navigation plugin registration"
)]
pub(crate) fn sync_md3_app_bar_scrolled_under_system(
    mut commands: Commands,
    mut bars: Query<
        (
            Entity,
            &Md3AppBarState,
            Option<&Md3ScrolledUnder>,
            Option<&mut Md3InteractionState>,
        ),
        Changed<Md3AppBarState>,
    >,
) {
    for (entity, state, marker, interaction) in &mut bars {
        if state.scrolled && marker.is_none() {
            commands.entity(entity).insert(Md3ScrolledUnder);
        } else if !state.scrolled && marker.is_some() {
            commands.entity(entity).remove::<Md3ScrolledUnder>();
        }
        match interaction {
            Some(mut interaction) => {
                if interaction.scrolled_under != state.scrolled {
                    interaction.scrolled_under = state.scrolled;
                }
            }
            None if state.scrolled => {
                commands.entity(entity).insert(Md3InteractionState {
                    scrolled_under: true,
                    ..Md3InteractionState::new()
                });
            }
            None => {}
        }
    }
}

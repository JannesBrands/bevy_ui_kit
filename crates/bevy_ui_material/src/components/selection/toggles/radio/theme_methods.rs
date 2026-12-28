//! Radio builder fill/theme setters (WP-24-5 split from `radio.rs`
//! for the line limit).

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::ui::{
    AlignItems, AlignSelf, BackgroundColor, BorderColor, BorderRadius, BoxSizing, JustifyContent,
    JustifySelf, Node, UiRect, Val,
};

use super::super::common::{
    Md3TapTargetSize, RADIO_BORDER_DP, RADIO_DOT_DP, RADIO_INNER_DP, RADIO_OUTER_DP,
    TOGGLE_REACTION_RADIUS_DP, disabled_content_color, selected_overlay_token, tap_target_dp,
};
use super::{Md3RadioButton, Md3RadioDot, Md3RadioRing, Md3RadioStyleProperties};
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::state_property::{Md3RadioThemeData, Md3StateProperty};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor};
use crate::foundations::visual_density::Md3MaterialTapTargetSize;
use bevy::picking::Pickable;

impl Md3RadioButton {
    /// Sets the ring/dot fill colour per interaction state (WP-2).
    ///
    /// Mirrors Flutter's `Radio.fillColor` `WidgetStateProperty`
    /// (`radio.dart:672-782`); resolved once at spawn.
    #[must_use]
    pub const fn fill_color(mut self, fill_color: Md3StateProperty<SemanticToken>) -> Self {
        self.fill_color = Some(fill_color);
        self
    }

    /// Sets the component-theme overrides (`RadioThemeData`,
    /// WP-24-5) resolved under the widget `fill_color` property and
    /// over `Md3Theme::radio_theme`, per interaction state.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3RadioThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }
    /// Sets the selected dot's radius in logical pixels.
    ///
    /// Flutter's `Radio.innerRadius` is a radius (default 4.5 dp, dot
    /// Ø9); the dot diameter is clamped to the ring's inner face
    /// ([`RADIO_INNER_DP`], 14 dp for the Ø18 border-box ring) so it
    /// always stays concentric with the 2 dp stroke (`radio.dart:32`).
    #[must_use]
    pub fn inner_radius(mut self, radius_dp: f32) -> Self {
        if radius_dp.is_finite() {
            self.dot_diameter = (radius_dp * 2.0).clamp(0.0, RADIO_INNER_DP);
        }
        self
    }
}

/// Themed spawn geometry of one radio button (WP-27-1 split for the
/// line limit): everything the spawn derives from the effective
/// `RadioThemeData` under the builder defaults.
pub(super) struct ThemedRadioSpawn {
    /// Tap-target box edge in dp.
    pub(super) tap_dp: f32,
    /// Effective dot diameter in dp.
    pub(super) dot_diameter: f32,
    /// Ripple corner radii (themed splash radius or tap box).
    pub(super) splash_radii: [f32; 4],
    /// Ripple state-layer token (themed overlay or selection token).
    pub(super) overlay_token: SemanticToken,
    /// Themed background token, when set.
    pub(super) background_token: Option<SemanticToken>,
    /// Themed side colour token, when set (ring only).
    pub(super) side_color_token: Option<SemanticToken>,
    /// Ring side width in dp.
    pub(super) side_width_dp: f32,
}

/// Resolves the themed spawn geometry (WP-27-1).
///
/// Themed density and tap-target fill the builder defaults
/// (`visualDensity`/`materialTapTargetSize`, `radio_theme.dart:78-89`); an
/// explicit builder tap-target other than the `Padded` default wins.
///
/// The themed dot radius fills the builder's default diameter (sentinel:
/// Flutter's 4.5 dp default radius, Ø9).
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "spawn inputs are independent builder/theme values; grouping them would invent a throwaway config type used once"
)]
pub(super) fn themed_spawn(
    theme_data: &Md3RadioThemeData,
    theme: &Md3Theme,
    builder_tap_target_size: Option<Md3TapTargetSize>,
    builder_dot_diameter: f32,
    disabled: bool,
    selected: bool,
) -> ThemedRadioSpawn {
    let density = theme_data.visual_density.unwrap_or(theme.visual_density);
    // WP-27-1/MAT-14: builder override > theme-data override > theme
    // default (`RadioThemeData.materialTapTargetSize` over the
    // theme-wide `materialTapTargetSize`).
    let themed_target = theme_data
        .material_tap_target_size
        .unwrap_or(theme.material_tap_target_size);
    let tap_target_size = builder_tap_target_size.unwrap_or(match themed_target {
        Md3MaterialTapTargetSize::Padded => Md3TapTargetSize::Padded,
        Md3MaterialTapTargetSize::ShrinkWrap => Md3TapTargetSize::ShrinkWrap,
    });
    let tap_dp = tap_target_dp(tap_target_size, density);
    let spawn_interaction = Md3InteractionState {
        disabled,
        selected,
        ..Md3InteractionState::new()
    };
    let resolve = |property: &Option<Md3StateProperty<SemanticToken>>| {
        property
            .as_ref()
            .and_then(|property| property.resolve(spawn_interaction))
            .copied()
    };
    let dot_diameter = if builder_dot_diameter.to_bits() == RADIO_DOT_DP.to_bits() {
        theme_data
            .inner_radius
            .as_ref()
            .and_then(|property| property.resolve(spawn_interaction))
            .map_or(builder_dot_diameter, |radius| {
                (radius * 2.0).clamp(0.0, RADIO_INNER_DP)
            })
    } else {
        builder_dot_diameter
    };
    ThemedRadioSpawn {
        tap_dp,
        dot_diameter,
        // Flutter's default is `kRadialReactionRadius` (20 dp,
        // `radio.dart` splashRadius fallback), not the tap-target box.
        splash_radii: theme_data
            .splash_radius_dp
            .filter(|radius| radius.is_finite() && *radius >= 0.0)
            .map_or([TOGGLE_REACTION_RADIUS_DP; 4], |radius| [radius; 4]),
        overlay_token: resolve(&theme_data.overlay_color)
            .unwrap_or_else(|| selected_overlay_token(selected)),
        background_token: resolve(&theme_data.background_color),
        side_color_token: resolve(&theme_data.side_color),
        side_width_dp: theme_data
            .side_width_dp
            .filter(|width| width.is_finite() && *width >= 0.0)
            .unwrap_or(RADIO_BORDER_DP),
    }
}

/// Resolves the themed overlay token for the group repaint
/// (WP-27-1), falling back to `fallback` while unset.
#[must_use]
pub(super) fn themed_overlay_token(
    style: Option<&Md3RadioStyleProperties>,
    live: Md3InteractionState,
    fallback: SemanticToken,
) -> SemanticToken {
    style
        .and_then(|style| style.theme_overlay_color.as_ref())
        .and_then(|property| property.resolve(live))
        .copied()
        .unwrap_or(fallback)
}

/// Resolves the themed ring-side token for the group repaint
/// (WP-27-1), falling back to the fill token while unset.
#[must_use]
pub(super) fn themed_side_token(
    style: Option<&Md3RadioStyleProperties>,
    live: Md3InteractionState,
    fallback: SemanticToken,
) -> SemanticToken {
    style
        .and_then(|style| style.theme_side_color.as_ref())
        .and_then(|property| property.resolve(live))
        .copied()
        .unwrap_or(fallback)
}

/// Spawns the ring and dot indicator under `entity` (WP-27-1 split for the
/// line limit).
///
/// `Radio` M3 defaults resolve both through `fillColor`; a disabled option
/// uses `onSurface` at 38 % (`radio_defaults_m3.g.dart:20-40`). A themed
/// `side` colour/width governs the ring only; the dot keeps the fill token.
#[allow(
    clippy::too_many_arguments,
    reason = "indicator inputs are independent spawn values; grouping them would invent a throwaway config type used once"
)]
pub(super) fn spawn_radio_indicator(
    commands: &mut Commands,
    entity: Entity,
    scheme: &Md3ColorScheme,
    fill_color: Option<&Md3StateProperty<SemanticToken>>,
    theme_fill_color: Option<&Md3StateProperty<SemanticToken>>,
    side_color_token: Option<SemanticToken>,
    side_width_dp: f32,
    dot_diameter: f32,
    disabled: bool,
    selected: bool,
) {
    let spawn_interaction = Md3InteractionState {
        disabled,
        selected,
        ..Md3InteractionState::new()
    };
    let border_token = crate::foundations::state_property::resolve_state_property(
        fill_color,
        theme_fill_color,
        spawn_interaction,
    )
    .copied()
    .unwrap_or(if selected {
        SemanticToken::Primary
    } else {
        SemanticToken::OnSurfaceVariant
    });
    let side_token = side_color_token.unwrap_or(border_token);
    let border_color = if disabled {
        disabled_content_color(scheme)
    } else {
        scheme.color(side_token)
    };
    let ring = commands
        .spawn((
            Md3RadioRing,
            Node {
                width: Val::Px(RADIO_OUTER_DP),
                height: Val::Px(RADIO_OUTER_DP),
                min_width: Val::Px(RADIO_OUTER_DP),
                min_height: Val::Px(RADIO_OUTER_DP),
                flex_shrink: 0.0,
                border: UiRect::all(Val::Px(side_width_dp)),
                border_radius: BorderRadius::all(Val::Px(RADIO_OUTER_DP / 2.0)),
                // The dot is centred by the layout engine inside the
                // 16 dp inner face. Explicit zero margin/padding keeps every
                // side at the same 3 dp gap instead of inheriting a stray
                // offset, and `BorderBox` makes the 20 dp include the 2 dp
                // stroke like Flutter's `CircleBorder`.
                box_sizing: BoxSizing::BorderBox,
                margin: UiRect::ZERO,
                padding: UiRect::ZERO,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            BorderColor::all(border_color),
            // Ring and dot never take the hit: picking lands on the root
            // so its `PickingInteraction` hover mirror follows the pointer
            // over the ring centre (checkbox indicator, same pattern).
            Pickable::IGNORE,
            ChildOf(entity),
        ))
        .id();
    if !disabled {
        commands
            .entity(ring)
            .insert(ThemeBorderColor::new(side_token));
    }
    let dot_color = if !selected {
        Color::NONE
    } else if disabled {
        disabled_content_color(scheme)
    } else {
        scheme.color(border_token)
    };
    let dot_size = if selected { dot_diameter } else { 0.0 };
    let dot = commands
        .spawn((
            Md3RadioDot,
            Node {
                width: Val::Px(dot_size),
                height: Val::Px(dot_size),
                min_width: Val::Px(0.0),
                min_height: Val::Px(0.0),
                // The selection dot never participates in flex sizing: the
                // ring's `justify_content`/`align_items` centre it, and the
                // explicit zero insets keep the 3 dp ring gap symmetric on
                // all four sides while the dot scales in.
                flex_shrink: 0.0,
                align_self: AlignSelf::Center,
                justify_self: JustifySelf::Center,
                box_sizing: BoxSizing::BorderBox,
                margin: UiRect::ZERO,
                padding: UiRect::ZERO,
                border_radius: BorderRadius::all(Val::Px(dot_size / 2.0)),
                ..Node::default()
            },
            BackgroundColor(dot_color),
            Pickable::IGNORE,
            ChildOf(ring),
        ))
        .id();
    if selected && !disabled {
        commands
            .entity(dot)
            .insert(ThemeBackgroundColor::new(border_token));
    }
}

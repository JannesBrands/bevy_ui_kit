//! Runtime state-layer fades and hover elevation bindings for action surfaces.
//!
//! Flutter's `InkResponse` does not jump between state-layer opacities: the
//! pressed highlight fades over `200 ms`, hover and focus highlights fade over
//! `50 ms` (`flutter/lib/src/material/ink_well.dart` ›
//! `getFadeDurationForType`). [`Md3StateLayerFade`] carries that interpolation
//! for [`Md3RippleState`](crate::effects::Md3RippleState); without the component
//! the ripple state keeps its historical instantaneous behaviour, so hosts that
//! only use the data model are unaffected.
//!
//! [`Md3BaseElevation`] remembers the resting elevation so a hover can raise
//! `ThemeElevation` by one level and restore it afterwards (Flutter:
//! `ElevatedButton` `1 → 3`, FAB `6 → 8`).

use bevy::color::{Alpha, Color};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;

use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::motion::sample_cubic;
use crate::foundations::state_layer::{FOCUS_OPACITY, HOVER_OPACITY, PRESSED_OPACITY};
use crate::foundations::theme::Md3Theme;
use bevy_ui_foundation::numeric::{fraction_or, non_negative_or};

/// Duration of a hover or focus state-layer fade in seconds.
///
/// Source: Flutter `InkResponse.getFadeDurationForType`
/// (`packages/flutter/lib/src/material/ink_well.dart`, hover/focus case
/// returns `Duration(milliseconds: 50)`).
pub const HOVER_STATE_FADE_SECS: f32 = 0.05;

/// Duration of a pressed state-layer fade in seconds.
///
/// Source: Flutter `InkResponse.getFadeDurationForType`
/// (`packages/flutter/lib/src/material/ink_well.dart`, pressed case returns
/// `Duration(milliseconds: 200)`).
pub const PRESSED_STATE_FADE_SECS: f32 = 0.2;

/// Hover opacity of a plain Flutter `InkWell` surface (list tile, expansion
/// tile header, interactive card).
///
/// `ListTile` passes no `hoverColor` and no `overlayColor` into its `InkWell`
/// (`list_tile.dart`, `expansion_tile.dart` header), so the hover highlight
/// falls back to `ThemeData.hoverColor` (`ink_well.dart` › hover case), which
/// defaults to black/white at `0.04` (`theme_data.dart:468`).
///
/// This crate resolves that fallback through the surface's `onSurface`
/// state-layer role at `0.04`.
///
/// M3 buttons and the FAB are different: their `ButtonStyle.overlayColor` /
/// `hoverColor` defaults resolve the hovered state to the foreground role at
/// `0.08` (`elevated_button.dart` ›
/// `_ElevatedButtonDefaultsM3.overlayColor`, `floating_action_button.dart` ›
/// `_FloatingActionButtonDefaultsM3.hoverColor`), so they keep the `0.08` token
/// ([`HOVER_OPACITY`]).
pub const INK_WELL_HOVER_ALPHA: f32 = 0.04;

/// Focus opacity of a plain Flutter `InkWell` surface (list tile, expansion
/// tile header, interactive card).
///
/// Without a `focusColor`, the focus highlight in `InkResponse` falls back
/// to `ThemeData.focusColor` (`ink_well.dart` › focus case), which defaults
/// to black/white at `0.12` (`theme_data.dart:467`).
///
/// M3 buttons are different: their `overlayColor` resolves the focused state
/// to the foreground role at `0.10` ([`FOCUS_OPACITY`]), so they keep that
/// token.
///
/// The pressed state deliberately has no `InkWell` counterpart here:
/// Flutter's `highlightColor` fallback (`0x66BCBCBC`/`0x40CCCCCC` greys,
/// `theme_data.dart:501`) is not an `on*` role with alpha, so the single-layer
/// fade keeps the M3 pressed token like every other surface.
///
/// Plain surfaces that need Flutter's stacked highlights (separate
/// hover/focus/pressed controllers, pressed grey from the theme) attach
/// [`Md3StackedHighlights`](crate::effects::Md3StackedHighlights) instead,
/// which resolves the pressed grey through the theme ink colours.
pub const INK_WELL_FOCUS_ALPHA: f32 = 0.12;

/// Resolved state-layer tint of one interaction state.
///
/// Either an explicit colour (a per-state tint or the single
/// [`Md3StateLayerFade::tint`]) or a semantic role the caller resolves
/// through its colour scheme. Returned by
/// [`Md3StateLayerFade::resolve_state_tint`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Md3ResolvedStateTint {
    /// An explicit colour wins over every role.
    Color(Color),
    /// A semantic role to resolve through the caller's colour scheme.
    Token(SemanticToken),
}

/// Interpolates the single MD3 state layer between two opacities.
///
/// Attach this component to an entity that also owns
/// [`Md3RippleState`](crate::effects::Md3RippleState) to let its `state_alpha`
/// fade instead of jumping. Entities without the component keep the
/// instantaneous data-model behaviour.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3StateLayerFade {
    /// Opacity at the start of the current fade.
    pub from_alpha: f32,
    /// Opacity the fade is heading towards.
    pub target_alpha: f32,
    /// Seconds elapsed in the current fade.
    pub elapsed_secs: f32,
    /// Total duration of the current fade in seconds; `0.0` settles instantly.
    pub duration_secs: f32,
    /// `true` when [`Self::target_alpha`] belongs to the pressed state.
    ///
    /// Focus and pressed share the same `0.10` opacity, so the flag is the only
    /// way to choose Flutter's `200 ms` pressed fade over the `50 ms`
    /// hover/focus fade.
    pub target_pressed: bool,
    /// Opacity the fade settles on while hovered.
    ///
    /// M3 state-layer surfaces (buttons, FAB) use the `0.08` token; plain
    /// `InkWell` surfaces (list tiles, expansion-tile headers, interactive
    /// cards) use [`INK_WELL_HOVER_ALPHA`] (`0.04`, Flutter's
    /// `ThemeData.hoverColor` fallback).
    pub hover_alpha: f32,
    /// Opacity the fade settles on while pressed (and while the splash
    /// snapshot is taken in
    /// [`Md3RippleSplashAlpha`](crate::effects::Md3RippleSplashAlpha)).
    ///
    /// Defaults to the M3 `0.10` token ([`PRESSED_OPACITY`]) and is also the
    /// press-edge splash snapshot for single-layer surfaces.
    ///
    /// Plain `InkWell` surfaces carrying
    /// [`Md3StackedHighlights`](crate::effects::Md3StackedHighlights) resolve
    /// the pressed highlight (and splash) from the theme's
    /// `highlightColor`/`splashColor` greys instead — see
    /// [`INK_WELL_FOCUS_ALPHA`].
    pub pressed_alpha: f32,
    /// Opacity the fade settles on while focused.
    ///
    /// M3 state-layer surfaces use the `0.10` token ([`FOCUS_OPACITY`]);
    /// plain `InkWell` surfaces use [`INK_WELL_FOCUS_ALPHA`] (`0.12`,
    /// Flutter's `ThemeData.focusColor` fallback, `theme_data.dart:467`).
    pub focus_alpha: f32,
    /// Duration of hover and focus fades in seconds.
    ///
    /// Flutter's `InkResponse` accepts a `hoverDuration` that governs both
    /// the hover and the focus highlight (`ink_well.dart` ›
    /// `getFadeDurationForType`, default `50 ms`); the pressed highlight
    /// keeps its own `200 ms` token regardless of this value.
    pub hover_duration_secs: f32,
    /// Optional explicit tint overriding the theme's state-layer colour role.
    ///
    /// Flutter's `InkHighlight`/`InkResponse` accept an arbitrary highlight
    /// colour; when set, the ripple material uses this colour instead of the
    /// [`Md3RippleState::state_layer_token`](crate::effects::Md3RippleState::state_layer_token)
    /// role.
    ///
    /// A per-state [`Self::hover_tint`] / [`Self::pressed_tint`] /
    /// [`Self::focus_tint`] wins over this single tint for its state (see
    /// [`Self::resolve_state_tint`]).
    pub tint: Option<Color>,
    /// Optional state-layer role while hovered (`overlayColor` for the
    /// `hovered` state, e.g. an outlined icon button's `onSurfaceVariant`
    /// hover wash over its `onSurface` pressed wash,
    /// `icon_button.dart` › `_OutlinedIconButtonDefaultsM3.overlayColor`).
    ///
    /// `None` falls back to the surface's single state-layer token
    /// ([`Md3RippleState::state_layer_token`](crate::effects::Md3RippleState::state_layer_token)).
    pub hover_token: Option<SemanticToken>,
    /// Optional state-layer role while pressed or dragged (Flutter resolves
    /// the pressed overlay colour per state; `dragged` has no tint of its
    /// own in this fade and reuses the pressed one).
    pub pressed_token: Option<SemanticToken>,
    /// Optional state-layer role while keyboard-focused.
    pub focus_token: Option<SemanticToken>,
    /// Optional explicit tint while hovered; beats [`Self::tint`] and
    /// [`Self::hover_token`] for the hovered state (a FAB's
    /// `hoverColor`, whose RGB replaces the `on*` role while the settled
    /// alpha stays the surface's hover token).
    pub hover_tint: Option<Color>,
    /// Optional explicit tint while pressed/dragged; beats [`Self::tint`]
    /// and [`Self::pressed_token`] (a FAB's `splashColor`).
    pub pressed_tint: Option<Color>,
    /// Optional explicit tint while focused; beats [`Self::tint`] and
    /// [`Self::focus_token`] (a FAB's `focusColor`).
    pub focus_tint: Option<Color>,
    /// `true` for plain Flutter `InkWell` surfaces (list tile, expansion-tile
    /// header, interactive card) that carry no `overlayColor`.
    ///
    /// The ripple runtime then resolves the hover/focus fade targets from
    /// the theme's ink colours (`Md3Theme::hover_color` /
    /// `focus_color`, `theme_data.dart:467-468`): a host override wins, and
    /// with `None` the snapshotted [`INK_WELL_HOVER_ALPHA`] /
    /// [`INK_WELL_FOCUS_ALPHA`] defaults apply.
    ///
    /// M3 button/FAB surfaces keep their `overlayColor` tokens (`0.08`/`0.10`)
    /// regardless of the theme ink fields, mirroring Flutter's precedence
    /// (`ink_well.dart:1363-1367`).
    ///
    /// The pressed target is unaffected here; plain surfaces that also carry
    /// [`Md3StackedHighlights`](crate::effects::Md3StackedHighlights) resolve
    /// the pressed highlight and splash greys from the theme instead (WP-6).
    pub plain_ink_well: bool,
}

impl Default for Md3StateLayerFade {
    fn default() -> Self {
        Self {
            from_alpha: 0.0,
            target_alpha: 0.0,
            elapsed_secs: 0.0,
            duration_secs: 0.0,
            target_pressed: false,
            hover_alpha: HOVER_OPACITY,
            pressed_alpha: PRESSED_OPACITY,
            focus_alpha: FOCUS_OPACITY,
            hover_duration_secs: HOVER_STATE_FADE_SECS,
            tint: None,
            hover_token: None,
            pressed_token: None,
            focus_token: None,
            hover_tint: None,
            pressed_tint: None,
            focus_tint: None,
            plain_ink_well: false,
        }
    }
}

impl Md3StateLayerFade {
    /// Creates a settled fade at `alpha`.
    #[must_use]
    pub const fn settled(alpha: f32) -> Self {
        Self {
            from_alpha: alpha,
            target_alpha: alpha,
            elapsed_secs: 0.0,
            duration_secs: 0.0,
            target_pressed: false,
            hover_alpha: HOVER_OPACITY,
            pressed_alpha: PRESSED_OPACITY,
            focus_alpha: FOCUS_OPACITY,
            hover_duration_secs: HOVER_STATE_FADE_SECS,
            tint: None,
            hover_token: None,
            pressed_token: None,
            focus_token: None,
            hover_tint: None,
            pressed_tint: None,
            focus_tint: None,
            plain_ink_well: false,
        }
    }

    /// Sets the opacity the fade settles on while hovered.
    ///
    /// Non-finite values fall back to the `0.08` M3 hover token; finite
    /// values clamp to `0.0..=1.0`. Plain `InkWell` surfaces pass
    /// [`INK_WELL_HOVER_ALPHA`] (`0.04`).
    #[must_use]
    pub const fn with_hover_alpha(mut self, hover_alpha: f32) -> Self {
        self.hover_alpha = fraction_or(hover_alpha, HOVER_OPACITY);
        self
    }

    /// Sets the opacity the fade settles on while pressed.
    ///
    /// Non-finite values fall back to the `0.10` M3 pressed token; finite
    /// values clamp to `0.0..=1.0`.
    ///
    /// The settled pressed opacity is also the splash snapshot the ripple
    /// runtime feeds to the shader
    /// ([`Md3RippleSplashAlpha`](crate::effects::Md3RippleSplashAlpha)), so
    /// a custom value weakens or strengthens the splash together with the
    /// state layer, mirroring Flutter, where both are driven by the one
    /// resolved overlay colour (`ink_well.dart` › `InkHighlight`,
    /// `ink_ripple.dart` fade tweens on `color.alpha`).
    #[must_use]
    pub const fn with_pressed_alpha(mut self, pressed_alpha: f32) -> Self {
        self.pressed_alpha = fraction_or(pressed_alpha, PRESSED_OPACITY);
        self
    }

    /// Sets the opacity the fade settles on while focused.
    ///
    /// Non-finite values fall back to the `0.10` M3 focus token; finite
    /// values clamp to `0.0..=1.0`. Plain `InkWell` surfaces pass
    /// [`INK_WELL_FOCUS_ALPHA`] (`0.12`).
    #[must_use]
    pub const fn with_focus_alpha(mut self, focus_alpha: f32) -> Self {
        self.focus_alpha = fraction_or(focus_alpha, FOCUS_OPACITY);
        self
    }

    /// Sets the duration of hover and focus fades in seconds.
    ///
    /// Finite values clamp to a minimum of `0.0` (a negative duration
    /// settles instantly, matching [`Self::retarget`]); non-finite values
    /// fall back to the `50 ms` Flutter default
    /// ([`HOVER_STATE_FADE_SECS`]). The pressed fade keeps its `200 ms`
    /// token regardless.
    #[must_use]
    pub const fn with_hover_duration(mut self, hover_duration_secs: f32) -> Self {
        self.hover_duration_secs = non_negative_or(hover_duration_secs, HOVER_STATE_FADE_SECS);
        self
    }

    /// Sets an explicit state-layer tint.
    ///
    /// The tint survives [`Self::retarget`] and overrides the theme role that
    /// the ripple material would otherwise resolve.
    #[must_use]
    pub const fn with_tint(mut self, tint: Color) -> Self {
        self.tint = Some(tint);
        self
    }

    /// Sets the state-layer role used while hovered (see
    /// [`Self::hover_token`]).
    #[must_use]
    pub const fn with_hover_token(mut self, token: SemanticToken) -> Self {
        self.hover_token = Some(token);
        self
    }

    /// Sets the state-layer role used while pressed/dragged (see
    /// [`Self::pressed_token`]).
    #[must_use]
    pub const fn with_pressed_token(mut self, token: SemanticToken) -> Self {
        self.pressed_token = Some(token);
        self
    }

    /// Sets the state-layer role used while focused (see
    /// [`Self::focus_token`]).
    #[must_use]
    pub const fn with_focus_token(mut self, token: SemanticToken) -> Self {
        self.focus_token = Some(token);
        self
    }

    /// Sets the explicit tint used while hovered (see [`Self::hover_tint`]).
    #[must_use]
    pub const fn with_hover_tint(mut self, tint: Color) -> Self {
        self.hover_tint = Some(tint);
        self
    }

    /// Sets the explicit tint used while pressed/dragged (see
    /// [`Self::pressed_tint`]).
    #[must_use]
    pub const fn with_pressed_tint(mut self, tint: Color) -> Self {
        self.pressed_tint = Some(tint);
        self
    }

    /// Sets the explicit tint used while focused (see [`Self::focus_tint`]).
    #[must_use]
    pub const fn with_focus_tint(mut self, tint: Color) -> Self {
        self.focus_tint = Some(tint);
        self
    }

    /// Resolves the state-layer tint for `state`.
    ///
    /// The active state follows the single-source precedence of
    /// [`StateLayerTokens::resolve`](crate::foundations::state_layer::StateLayerTokens::resolve)
    /// (disabled > dragged > pressed > hovered > focused; `dragged` reuses
    /// the pressed entry).
    ///
    /// For the active kind the resolution is: its explicit tint
    /// ([`Self::hover_tint`] / [`Self::pressed_tint`] / [`Self::focus_tint`]),
    /// then the single [`Self::tint`], then its token ([`Self::hover_token`] /
    /// [`Self::pressed_token`] / [`Self::focus_token`]), and last
    /// `fallback_token` (the ripple state's single state-layer token).
    ///
    /// A disabled or resting state resolves to `fallback_token`: Flutter
    /// creates disabled highlights at alpha `0` (`ink_well.dart:1048`) and
    /// paints no layer at rest, so no tint applies there.
    ///
    /// The returned [`Md3ResolvedStateTint::Token`] still needs a colour
    /// scheme to become a colour; the ripple runtime resolves it through its
    /// cached scheme.
    #[must_use]
    pub const fn resolve_state_tint(
        &self,
        state: &Md3InteractionState,
        fallback_token: SemanticToken,
    ) -> Md3ResolvedStateTint {
        if state.disabled {
            return Md3ResolvedStateTint::Token(fallback_token);
        }
        if state.dragged || state.pressed {
            if let Some(tint) = self.pressed_tint {
                return Md3ResolvedStateTint::Color(tint);
            }
            if let Some(tint) = self.tint {
                return Md3ResolvedStateTint::Color(tint);
            }
            if let Some(token) = self.pressed_token {
                return Md3ResolvedStateTint::Token(token);
            }
            return Md3ResolvedStateTint::Token(fallback_token);
        }
        if state.hovered {
            if let Some(tint) = self.hover_tint {
                return Md3ResolvedStateTint::Color(tint);
            }
            if let Some(tint) = self.tint {
                return Md3ResolvedStateTint::Color(tint);
            }
            if let Some(token) = self.hover_token {
                return Md3ResolvedStateTint::Token(token);
            }
            return Md3ResolvedStateTint::Token(fallback_token);
        }
        if state.focused {
            if let Some(tint) = self.focus_tint {
                return Md3ResolvedStateTint::Color(tint);
            }
            if let Some(tint) = self.tint {
                return Md3ResolvedStateTint::Color(tint);
            }
            if let Some(token) = self.focus_token {
                return Md3ResolvedStateTint::Token(token);
            }
        }
        Md3ResolvedStateTint::Token(fallback_token)
    }

    /// Marks this fade as a plain `InkWell` surface whose hover/focus
    /// targets follow the theme's ink colours (`ThemeData.hoverColor` /
    /// `focusColor`, `theme_data.dart:467-468`); see [`Self::plain_ink_well`].
    #[must_use]
    pub const fn with_plain_ink_well(mut self, plain_ink_well: bool) -> Self {
        self.plain_ink_well = plain_ink_well;
        self
    }

    /// Resolves the effective `(hover, focus)` fade targets for `theme`.
    ///
    /// M3 button/FAB surfaces (not [`Self::plain_ink_well`]) always keep
    /// their snapshotted alphas — Flutter resolves their overlay through
    /// `ButtonStyle.overlayColor`, which outranks the theme ink colours
    /// (`ink_well.dart:1363-1367`).
    ///
    /// Plain `InkWell` surfaces read the theme's `hover_color` / `focus_color`
    /// overrides (`theme_data.dart:467-468`) when they are `Some`; a `None`
    /// field (or a missing theme) keeps the snapshotted Flutter-default alphas
    /// ([`INK_WELL_HOVER_ALPHA`] / [`INK_WELL_FOCUS_ALPHA`]).
    ///
    /// A stored override alpha is clamped to `0.0..=1.0`, with a non-finite
    /// alpha falling back to the snapshotted value.
    #[must_use]
    pub fn effective_hover_focus_alphas(&self, theme: Option<&Md3Theme>) -> (f32, f32) {
        if !self.plain_ink_well {
            return (self.hover_alpha, self.focus_alpha);
        }
        let ink_alpha = |override_color: Option<Color>, fallback: f32| -> f32 {
            override_color.map_or(fallback, |color| {
                let alpha = color.alpha();
                fraction_or(alpha, fallback)
            })
        };
        theme.map_or((self.hover_alpha, self.focus_alpha), |theme| {
            (
                ink_alpha(theme.hover_color, self.hover_alpha),
                ink_alpha(theme.focus_color, self.focus_alpha),
            )
        })
    }

    /// Restarts the fade at `current` and heads towards `target`.
    ///
    /// A non-finite or negative `duration_secs` collapses to an instant jump,
    /// which is how Reduced Motion is expressed.
    ///
    /// When the new target heads back to the origin of the fade currently in
    /// flight (a hover flicker leaving mid-fade, a re-entry halfway out),
    /// the duration scales by the remaining fraction
    /// `|target - current| / |previous_target - previous_from|`.
    ///
    /// Flutter's `AnimationController` scales `reverse()`/`forward()` the same
    /// way (`animation_controller.dart:660-666`), so interrupting a `50 ms`
    /// hover fade-in at its midpoint settles back in `25 ms` instead of
    /// restarting the full duration.
    ///
    /// Transitions to a *new* state keep the full duration: a settled pressed
    /// layer releasing onto hover is a fresh blend (the deactivating pressed
    /// highlight in Flutter runs its own controller), not a reversal of the
    /// pressed fade-in.
    pub const fn retarget(
        &mut self,
        current: f32,
        target: f32,
        target_pressed: bool,
        duration_secs: f32,
    ) {
        let current = fraction_or(current, 0.0);
        let target = fraction_or(target, 0.0);
        self.duration_secs = retargeted_duration(
            self.from_alpha,
            self.target_alpha,
            current,
            target,
            duration_secs,
        );
        self.from_alpha = current;
        self.target_alpha = target;
        self.target_pressed = target_pressed;
        self.elapsed_secs = 0.0;
    }

    /// Advances the fade by `delta_secs` and returns the current opacity.
    ///
    /// Non-finite or non-positive deltas leave the fade untouched, matching the
    /// crate's deterministic zero-length-frame contract.
    pub fn advance(&mut self, delta_secs: f32) -> f32 {
        if delta_secs.is_finite() && delta_secs > 0.0 && self.duration_secs > 0.0 {
            self.elapsed_secs = (self.elapsed_secs + delta_secs).min(self.duration_secs);
        }
        self.alpha()
    }

    /// Returns the current interpolated opacity.
    #[must_use]
    pub fn alpha(&self) -> f32 {
        if self.duration_secs <= 0.0 {
            return self.target_alpha;
        }
        let progress = (self.elapsed_secs / self.duration_secs).clamp(0.0, 1.0);
        (self.target_alpha - self.from_alpha).mul_add(progress, self.from_alpha)
    }

    /// Returns `true` once the fade has reached its target.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.duration_secs <= 0.0 || self.elapsed_secs >= self.duration_secs
    }
}

/// Scales `duration_secs` by the remaining fraction when `target` heads back
/// to the origin of the fade currently in flight.
///
/// Shared by [`Md3StateLayerFade::retarget`] and
/// [`Md3HighlightChannel`](crate::effects::Md3HighlightChannel): reversing a
/// fade scales its duration by
/// `|target - current| / |previous_target - previous_from|`.
///
/// Flutter's `AnimationController` scales `reverse()`/`forward()` the same way
/// (`animation_controller.dart:660-666`) while a transition to a new state
/// keeps the full duration.
///
/// A non-finite or negative duration collapses to an instant jump.
pub(crate) const fn retargeted_duration(
    previous_from: f32,
    previous_target: f32,
    current: f32,
    target: f32,
    duration_secs: f32,
) -> f32 {
    let full_range = (previous_target - previous_from).abs();
    let reversing = (target - previous_from).abs() <= f32::EPSILON && full_range > f32::EPSILON;
    let fraction = if reversing {
        ((target - current).abs() / full_range).clamp(0.0, 1.0)
    } else {
        1.0
    };
    if duration_secs.is_finite() {
        duration_secs.max(0.0) * fraction
    } else {
        0.0
    }
}

/// Resting elevation of an action surface, used by the hover elevation binding.
///
/// The runtime system raises [`ThemeElevation`] by one level while
/// [`Md3InteractionState::hovered`] is set and restores this resting level
/// afterwards, unless the spawn set an explicit hover level through
/// [`Self::with_hover_level`] (a FAB's `hoverElevation`). Material only
/// elevates surfaces that already have a shadow, so level 0 is never raised
/// by the implicit one-level raise (an explicit hover level still applies).
///
/// Optional per-state levels follow Flutter's elevation resolvers:
/// Elevated/Filled buttons resolve disabled → `0 dp` and focused → their
/// resting level (`elevated_button.dart:571-585`, `filled_button.dart` ›
/// `_FilledButtonDefaultsM3.elevation`), while a FAB's `focusElevation`
/// defaults to `6 dp` and its `disabledElevation` falls back to the resting
/// elevation (`floating_action_button.dart:518-522`, `_FABDefaultsM3`).
///
/// Spawn sites that follow those defaults opt in via
/// [`Self::with_disabled_level`] / [`Self::with_focused_level`] /
/// [`Self::with_hover_level`]; hosts that set none keep the historical
/// resting fallback for every state.
///
/// All per-state levels resolve through the single precedence in
/// [`Self::target_for`] (disabled > pressed > hovered > focused > resting),
/// so an explicit hover level never shadows a pressed level the way the
/// legacy exclusive hover channel did.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct Md3BaseElevation {
    /// The resting elevation level of the surface.
    pub level: ElevationLevel,
    /// Optional elevation while the surface is pressed (Flutter's
    /// `highlightElevation`, e.g. `6 dp` for a FAB). `None` keeps the resting
    /// level while pressed, which is every other M3 action surface.
    pub pressed: Option<ElevationLevel>,
    /// Optional elevation while the surface is disabled. `None` keeps the
    /// resting level (Flutter's FAB `disabledElevation ?? elevation`); M3
    /// buttons set `Level0`, since their disabled elevation resolves to
    /// `0.0` (`elevated_button.dart:573-575`).
    pub disabled: Option<ElevationLevel>,
    /// Optional elevation while the surface is keyboard-focused. `None`
    /// keeps the resting level; a FAB sets its `focusElevation` (`6 dp` by
    /// default, `floating_action_button.dart` › `_FABDefaultsM3`).
    pub focused: Option<ElevationLevel>,
    /// Optional explicit elevation while the surface is hovered (Flutter's
    /// `hoverElevation`, e.g. `8 dp` for a FAB). `None` keeps the historical
    /// implicit raise by one level (level 0 stays flat); a FAB with an
    /// explicit `hoverElevation` sets its level here instead of switching
    /// to the separate hover channel, so `pressed`/`focused` keep resolving
    /// above it (`floating_action_button.dart` › `_FABDefaultsM3`).
    pub hover: Option<ElevationLevel>,
    /// Optional elevation-animation duration in seconds. `None` keeps the
    /// shared `200 ms` hover-elevation transition; a surface whose
    /// `Material` carries a shorter `animationDuration` (a chip's
    /// `pressedAnimationDuration`, 75 ms — `chip.dart:999,1408`) sets its
    /// own so the shadow reaches the pressed level on Flutter's clock.
    pub transition_secs: Option<f32>,
}

impl Md3BaseElevation {
    /// Creates the resting elevation binding.
    #[must_use]
    pub const fn new(level: ElevationLevel) -> Self {
        Self {
            level,
            pressed: None,
            disabled: None,
            focused: None,
            hover: None,
            transition_secs: None,
        }
    }

    /// Sets the explicit pressed elevation (`highlightElevation`).
    #[must_use]
    pub const fn with_pressed_level(mut self, level: ElevationLevel) -> Self {
        self.pressed = Some(level);
        self
    }

    /// Sets the explicit disabled elevation (`disabledElevation`).
    ///
    /// M3 buttons pass `Level0` (Flutter resolves disabled elevations to
    /// `0.0`, `elevated_button.dart:573-575`); FAB spawns pass their
    /// `disabledElevation` override or leave the field unset so the
    /// resting level applies (`floating_action_button.dart:518-522`).
    #[must_use]
    pub const fn with_disabled_level(mut self, level: ElevationLevel) -> Self {
        self.disabled = Some(level);
        self
    }

    /// Sets the explicit focused elevation (`focusElevation`).
    #[must_use]
    pub const fn with_focused_level(mut self, level: ElevationLevel) -> Self {
        self.focused = Some(level);
        self
    }

    /// Sets the explicit hovered elevation (`hoverElevation`).
    ///
    /// Unlike the implicit one-level raise, an explicit level applies even
    /// to a flat (level 0) resting surface, and it resolves *below* pressed
    /// and disabled but above focused in [`Self::target_for`].
    #[must_use]
    pub const fn with_hover_level(mut self, level: ElevationLevel) -> Self {
        self.hover = Some(level);
        self
    }

    /// Sets the elevation-animation duration in seconds (see
    /// [`Self::transition_secs`]); non-finite or negative values clear the
    /// override back to the shared transition.
    #[must_use]
    pub const fn with_transition_secs(mut self, secs: f32) -> Self {
        self.transition_secs = if secs.is_finite() && secs >= 0.0 {
            Some(secs)
        } else {
            None
        };
        self
    }

    /// Returns the elevated binding used while hovering.
    ///
    /// An explicit [`Self::hover`] level wins verbatim; without one the
    /// resting level rises by one, except level 0 which stays at 0 (M3 does
    /// not add a shadow to a flat surface on hover).
    #[must_use]
    pub const fn hovered(self) -> ThemeElevation {
        self.hover_target()
    }

    /// Returns the hovered elevation binding (see [`Self::hovered`]).
    #[must_use]
    pub const fn hover_target(self) -> ThemeElevation {
        match self.hover {
            Some(level) => ThemeElevation::new(level),
            None => {
                if matches!(self.level, ElevationLevel::Level0) {
                    ThemeElevation::new(ElevationLevel::Level0)
                } else {
                    ThemeElevation::new(self.level).hovered()
                }
            }
        }
    }

    /// Returns the resting elevation binding.
    #[must_use]
    pub const fn resting(self) -> ThemeElevation {
        ThemeElevation::new(self.level)
    }

    /// Returns the pressed elevation binding.
    ///
    /// Surfaces without an explicit pressed level keep their resting level,
    /// matching Flutter's state resolution for ordinary buttons.
    #[must_use]
    pub const fn pressed_target(self) -> ThemeElevation {
        match self.pressed {
            Some(level) => ThemeElevation::new(level),
            None => ThemeElevation::new(self.level),
        }
    }

    /// Returns the disabled elevation binding.
    ///
    /// Surfaces without an explicit disabled level keep their resting
    /// level (Flutter's FAB `disabledElevation ?? elevation`); M3 buttons
    /// set `Level0` through [`Self::with_disabled_level`].
    #[must_use]
    pub const fn disabled_target(self) -> ThemeElevation {
        match self.disabled {
            Some(level) => ThemeElevation::new(level),
            None => ThemeElevation::new(self.level),
        }
    }

    /// Returns the focused elevation binding.
    ///
    /// Surfaces without an explicit focused level keep their resting
    /// level, matching Flutter's button defaults (focused resolves to the
    /// resting elevation, `elevated_button.dart:571-585`); a FAB sets its
    /// `focusElevation` through [`Self::with_focused_level`].
    #[must_use]
    pub const fn focused_target(self) -> ThemeElevation {
        match self.focused {
            Some(level) => ThemeElevation::new(level),
            None => ThemeElevation::new(self.level),
        }
    }

    /// Resolves the elevation target for an interaction state.
    ///
    /// Priority: disabled > pressed > hovered > focused > resting,
    /// mirroring Flutter's elevation resolvers (`elevated_button.dart:571-585`:
    /// disabled `0`, pressed `1`, hovered `3`, focused/resting `1`; the FAB
    /// defaults in `_FABDefaultsM3` resolve the same order with
    /// `focusElevation`).
    ///
    /// Hovered uses the explicit [`Self::hover`] level when set, otherwise it
    /// raises the resting level by one unless the surface is flat. The
    /// `dragged` flag carries no elevation in Flutter's button/FAB resolvers
    /// and is ignored.
    #[must_use]
    pub const fn target_for_state(self, state: &Md3InteractionState) -> ThemeElevation {
        self.target_for(state)
    }

    /// Resolves the elevation target for an interaction state (see
    /// [`Self::target_for_state`]).
    #[must_use]
    pub const fn target_for(self, state: &Md3InteractionState) -> ThemeElevation {
        if state.disabled {
            self.disabled_target()
        } else if state.pressed {
            self.pressed_target()
        } else if state.hovered {
            self.hovered()
        } else if state.focused {
            self.focused_target()
        } else {
            self.resting()
        }
    }

    /// Resolves the elevation target from the three legacy flags.
    ///
    /// Compatibility façade over [`Self::target_for`] without a focused
    /// input: the disabled field (when set) applies, and the focused
    /// branch is unreachable. Prefer [`Self::target_for`] in new code.
    #[must_use]
    pub const fn target(self, hovered: bool, pressed: bool, disabled: bool) -> ThemeElevation {
        self.target_for(&Md3InteractionState {
            disabled,
            hovered,
            focused: false,
            pressed,
            dragged: false,
            selected: false,
            error: false,
            scrolled_under: false,
        })
    }
}

/// Duration of an action palette (colour + elevation) transition in seconds.
///
/// Flutter's `Material` widget animates colour, shape, and elevation rebuilds
/// over `kThemeChangeDuration` (`200 ms`) through `AnimatedPhysicalModel`.
pub const ACTION_PALETTE_TRANSITION_SECS: f32 = 0.2;

/// Easing curve of Flutter's palette/elevation animation,
/// `Curves.fastOutSlowIn` (`cubic-bezier(0.4, 0.0, 0.2, 1.0)`).
///
/// This is also the M3 `Legacy` token in `foundations::motion` (single
/// source: [`FAST_OUT_SLOW_IN`](crate::foundations::motion::FAST_OUT_SLOW_IN)).
pub const ACTION_PALETTE_EASING: [f32; 4] = crate::foundations::motion::FAST_OUT_SLOW_IN;

/// Interpolates an action surface's container, content, and border colours
/// plus its elevation between two palettes over
/// [`ACTION_PALETTE_TRANSITION_SECS`].
///
/// Flutter's `Material` widget tweens every rebuild of colour/elevation over
/// `200 ms` with `Curves.fastOutSlowIn` instead of swapping the palette in one
/// frame.
///
/// Toggle observers attach this component when the selected palette changes;
/// `update_md3_ripple_materials_system` advances it and paints the lerped
/// colours (and the interpolated elevation shadow) after the theme sync has
/// already written the target token colours, so the visible frame is always
/// the in-flight blend.
///
/// The `Theme*Color` token mirrors are updated to the target immediately,
/// keeping theme switches and token assertions exact. Reduced Motion is
/// expressed as a zero duration and snaps to the target.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3ActionPaletteTransition {
    /// Container colour at the start of the transition.
    pub from_container: Color,
    /// Container colour the transition is heading towards.
    pub to_container: Color,
    /// Content (label/icon) colour at the start of the transition.
    pub from_content: Color,
    /// Content colour the transition is heading towards.
    pub to_content: Color,
    /// Border colour at the start of the transition.
    pub from_border: Color,
    /// Border colour the transition is heading towards.
    pub to_border: Color,
    /// Elevation in `dp` at the start of the transition.
    pub from_elevation_dp: f32,
    /// Elevation in `dp` the transition is heading towards.
    pub to_elevation_dp: f32,
    /// Seconds elapsed in the current transition.
    pub elapsed_secs: f32,
    /// Total duration in seconds; `0.0` settles instantly.
    pub duration_secs: f32,
    /// Entities whose `BackgroundColor` receives the container lerp.
    ///
    /// Empty means "the entity carrying this component" (ordinary buttons).
    /// Segmented buttons paint the fill on their surface child instead.
    pub container_entities: Vec<Entity>,
    /// Entities whose `TextColor` receives the content lerp.
    ///
    /// Empty means "the entity carrying this component".
    pub content_entities: Vec<Entity>,
    /// Entities whose `BorderColor` receives the border lerp.
    ///
    /// Empty means "the entity carrying this component".
    pub border_entities: Vec<Entity>,
    /// Advances the lerp linearly instead of over
    /// [`ACTION_PALETTE_EASING`].
    ///
    /// Segmented-button selection is the consumer: Flutter snaps the segment
    /// background (Material does not animate its colour) but lerps the
    /// foreground over `kThemeChangeDuration` through `AnimatedTheme`,
    /// whose curve is linear (`button_style_button.dart` › build,
    /// `segmented_button.dart` defaults).
    pub linear_progress: bool,
}

/// Mixes two colours in premultiplied space.
///
/// A straight (non-premultiplied) mix toward a transparent endpoint
/// drags the RGB toward transparent black as the alpha falls, so the
/// blended colour painted over a backdrop lands *darker than both
/// endpoints* mid-transition. Premultiplying first keeps the RGB of the
/// opaque endpoint intact while its alpha interpolates, which is how a
/// translucent colour painted over a surface actually blends. For the
/// common opaque-to-opaque case both mixes coincide.
fn premultiplied_mix(from: Color, to: Color, t: f32) -> Color {
    // Endpoints return the authored colours verbatim (the
    // premultiply/divide round-trip would drift by float ulps).
    if t <= 0.0 {
        return from;
    }
    if t >= 1.0 {
        return to;
    }
    let from = from.to_srgba();
    let to = to.to_srgba();
    let t = t.clamp(0.0, 1.0);
    let alpha = from.alpha.mul_add(1.0 - t, to.alpha * t);
    if alpha <= f32::EPSILON {
        return Color::NONE;
    }
    let mix_premultiplied =
        |a: f32, b: f32| (a * from.alpha).mul_add(1.0 - t, b * to.alpha * t) / alpha;
    Color::Srgba(bevy::color::Srgba::new(
        mix_premultiplied(from.red, to.red).clamp(0.0, 1.0),
        mix_premultiplied(from.green, to.green).clamp(0.0, 1.0),
        mix_premultiplied(from.blue, to.blue).clamp(0.0, 1.0),
        alpha.clamp(0.0, 1.0),
    ))
}

impl Md3ActionPaletteTransition {
    /// Starts a palette transition between the two colour/elevation pairs.
    #[must_use]
    pub const fn new(
        from_container: Color,
        to_container: Color,
        from_content: Color,
        to_content: Color,
        from_elevation_dp: f32,
        to_elevation_dp: f32,
    ) -> Self {
        Self {
            from_container,
            to_container,
            from_content,
            to_content,
            from_border: Color::NONE,
            to_border: Color::NONE,
            from_elevation_dp: non_negative_or(from_elevation_dp, 0.0),
            to_elevation_dp: non_negative_or(to_elevation_dp, 0.0),
            elapsed_secs: 0.0,
            duration_secs: ACTION_PALETTE_TRANSITION_SECS,
            container_entities: Vec::new(),
            content_entities: Vec::new(),
            border_entities: Vec::new(),
            linear_progress: false,
        }
    }

    /// Sets whether the lerp runs linearly (see [`Self::linear_progress`])
    /// instead of over [`ACTION_PALETTE_EASING`].
    #[must_use]
    pub const fn with_linear_progress(mut self, linear: bool) -> Self {
        self.linear_progress = linear;
        self
    }

    /// Sets the border colours being tweened.
    #[must_use]
    pub const fn with_border(mut self, from_border: Color, to_border: Color) -> Self {
        self.from_border = from_border;
        self.to_border = to_border;
        self
    }

    /// Sets the transition duration; negative or non-finite values snap.
    #[must_use]
    pub const fn with_duration(mut self, duration_secs: f32) -> Self {
        self.duration_secs = non_negative_or(duration_secs, 0.0);
        self
    }

    /// Restarts the transition from its current blended colours towards a new
    /// palette, keeping the paint-target entity lists.
    pub fn retarget(
        &mut self,
        to_container: Color,
        to_content: Color,
        to_border: Color,
        to_elevation_dp: f32,
        duration_secs: f32,
    ) {
        self.from_container = self.container_color();
        self.from_content = self.content_color();
        self.from_border = self.border_color();
        self.from_elevation_dp = self.elevation_dp();
        self.to_container = to_container;
        self.to_content = to_content;
        self.to_border = to_border;
        self.to_elevation_dp = non_negative_or(to_elevation_dp, 0.0);
        self.elapsed_secs = 0.0;
        self.duration_secs = non_negative_or(duration_secs, 0.0);
    }

    /// Advances the transition and returns the eased progress.
    pub fn advance(&mut self, delta_secs: f32) -> f32 {
        if delta_secs.is_finite() && delta_secs > 0.0 && self.duration_secs > 0.0 {
            self.elapsed_secs = (self.elapsed_secs + delta_secs).min(self.duration_secs);
        }
        self.eased_progress()
    }

    /// Returns the normalised progress before easing.
    #[must_use]
    pub fn progress(&self) -> f32 {
        if self.duration_secs <= 0.0 {
            return 1.0;
        }
        (self.elapsed_secs / self.duration_secs).clamp(0.0, 1.0)
    }

    /// Returns the eased progress (`Curves.fastOutSlowIn`, or the raw
    /// progress when [`Self::linear_progress`] is set).
    #[must_use]
    pub fn eased_progress(&self) -> f32 {
        if self.linear_progress {
            self.progress()
        } else {
            sample_cubic(ACTION_PALETTE_EASING, self.progress())
        }
    }

    /// Returns the current blended container colour.
    #[must_use]
    pub fn container_color(&self) -> Color {
        premultiplied_mix(
            self.from_container,
            self.to_container,
            self.eased_progress(),
        )
    }

    /// Returns the current blended content colour.
    #[must_use]
    pub fn content_color(&self) -> Color {
        premultiplied_mix(self.from_content, self.to_content, self.eased_progress())
    }

    /// Returns the current blended border colour.
    #[must_use]
    pub fn border_color(&self) -> Color {
        premultiplied_mix(self.from_border, self.to_border, self.eased_progress())
    }

    /// Returns the current blended elevation in `dp`.
    #[must_use]
    pub fn elevation_dp(&self) -> f32 {
        (self.to_elevation_dp - self.from_elevation_dp)
            .mul_add(self.eased_progress(), self.from_elevation_dp)
    }

    /// Returns `true` while the colours or elevation are still changing.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.duration_secs > 0.0
            && self.elapsed_secs < self.duration_secs
            && (self.from_container != self.to_container
                || self.from_content != self.to_content
                || self.from_border != self.to_border
                || (self.from_elevation_dp - self.to_elevation_dp).abs() > f32::EPSILON)
    }

    /// Returns `true` once the transition has reached its target palette.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.duration_secs <= 0.0 || self.elapsed_secs >= self.duration_secs
    }
}

#[cfg(test)]
mod tests {
    use super::{
        HOVER_STATE_FADE_SECS, Md3BaseElevation, Md3StateLayerFade, PRESSED_STATE_FADE_SECS,
    };
    use crate::foundations::elevation::{ElevationLevel, ThemeElevation};

    #[test]
    fn fade_interpolates_and_settles() {
        let mut fade = Md3StateLayerFade::default();
        fade.retarget(0.0, 0.08, false, HOVER_STATE_FADE_SECS);
        assert!(fade.alpha().abs() < 1.0e-6);
        let half = fade.advance(HOVER_STATE_FADE_SECS / 2.0);
        assert!((half - 0.04).abs() < 1.0e-6);
        let done = fade.advance(HOVER_STATE_FADE_SECS);
        assert!((done - 0.08).abs() < 1.0e-6);
        assert!(fade.is_settled());
    }

    #[test]
    fn zero_duration_and_invalid_deltas_snap() {
        let mut fade = Md3StateLayerFade::settled(0.0);
        fade.retarget(0.0, 0.1, true, 0.0);
        assert!((fade.alpha() - 0.1).abs() < 1.0e-6);
        let mut hover = Md3StateLayerFade::default();
        hover.retarget(0.0, 0.08, false, PRESSED_STATE_FADE_SECS);
        assert_eq!(hover.advance(f32::NAN), 0.0);
        assert_eq!(hover.advance(-1.0), 0.0);
    }

    #[test]
    fn hovered_elevation_skips_flat_surfaces() {
        assert_eq!(
            Md3BaseElevation::new(ElevationLevel::Level1).hovered(),
            ThemeElevation::new(ElevationLevel::Level2)
        );
        assert_eq!(
            Md3BaseElevation::new(ElevationLevel::Level3).hovered(),
            ThemeElevation::new(ElevationLevel::Level4)
        );
        assert_eq!(
            Md3BaseElevation::new(ElevationLevel::Level0).hovered(),
            ThemeElevation::new(ElevationLevel::Level0)
        );
        assert_eq!(
            Md3BaseElevation::new(ElevationLevel::Level3).resting(),
            ThemeElevation::new(ElevationLevel::Level3)
        );
    }

    #[test]
    fn pressed_elevation_target_prefers_highlight_then_hover_then_resting() {
        use crate::foundations::elevation::ElevationLevel as Level;
        let fab = Md3BaseElevation::new(Level::Level3).with_pressed_level(Level::Level3);
        assert_eq!(
            fab.target(false, true, false),
            ThemeElevation::new(Level::Level3)
        );
        let lowered = Md3BaseElevation::new(Level::Level1).with_pressed_level(Level::Level3);
        assert_eq!(
            lowered.target(true, true, false),
            ThemeElevation::new(Level::Level3),
            "pressed wins over hovered"
        );
        assert_eq!(
            lowered.target(true, false, false),
            ThemeElevation::new(Level::Level2),
            "hover still raises by one level"
        );
        assert_eq!(
            lowered.target(true, true, true),
            ThemeElevation::new(Level::Level1),
            "disabled stays at rest"
        );
        // Without an explicit level the pressed target is the resting level.
        let plain = Md3BaseElevation::new(Level::Level1);
        assert_eq!(plain.pressed_target(), ThemeElevation::new(Level::Level1));
        assert_eq!(plain.pressed, None);
    }

    #[test]
    fn target_for_resolves_disabled_pressed_hovered_focused_in_priority_order() {
        use crate::core::interaction::Md3InteractionState;
        use crate::foundations::elevation::ElevationLevel as Level;

        // ElevatedButton defaults (elevated_button.dart:571-585): resting and
        // focused 1 dp, pressed 1 dp, hovered 3 dp, disabled 0 dp.
        let elevated = Md3BaseElevation::new(Level::Level1)
            .with_disabled_level(Level::Level0)
            .with_focused_level(Level::Level1);
        let state =
            |disabled: bool, pressed: bool, hovered: bool, focused: bool| Md3InteractionState {
                disabled,
                hovered,
                focused,
                pressed,
                ..Md3InteractionState::default()
            };
        assert_eq!(
            elevated.target_for(&state(true, true, true, true)),
            ThemeElevation::new(Level::Level0),
            "disabled wins over every other state and drops the 1 dp shadow"
        );
        assert_eq!(
            elevated.target_for(&state(false, true, true, true)),
            ThemeElevation::new(Level::Level1),
            "pressed wins over hovered and focused"
        );
        assert_eq!(
            elevated.target_for(&state(false, false, true, true)),
            ThemeElevation::new(Level::Level2),
            "hovered (3 dp) wins over focused"
        );
        assert_eq!(
            elevated.target_for(&state(false, false, false, true)),
            ThemeElevation::new(Level::Level1),
            "focused resolves to its explicit level"
        );
        assert_eq!(
            elevated.target_for(&state(false, false, false, false)),
            ThemeElevation::new(Level::Level1),
            "resting applies with no state"
        );

        // FAB fallback (floating_action_button.dart:518-522): with no
        // explicit disabled level a disabled FAB keeps its resting shadow,
        // and an explicit focused level wins only below hovered/pressed.
        let fab = Md3BaseElevation::new(Level::Level3)
            .with_pressed_level(Level::Level3)
            .with_focused_level(Level::Level1);
        assert_eq!(fab.disabled, None);
        assert_eq!(
            fab.target_for(&state(true, false, false, false)),
            ThemeElevation::new(Level::Level3),
            "disabled FAB without an override stays at rest"
        );
        assert_eq!(
            fab.target_for(&state(false, false, false, true)),
            ThemeElevation::new(Level::Level1),
            "explicit focusElevation applies while focused"
        );
        assert_eq!(
            fab.target_for(&state(false, false, true, true)),
            ThemeElevation::new(Level::Level4),
            "hovered (8 dp) still wins over focused"
        );

        // The legacy façade delegates (disabled field applies, no focused
        // input) and keeps the historical resting fallback when unset.
        assert_eq!(
            elevated.target(true, false, true),
            ThemeElevation::new(Level::Level0),
            "target() honours the explicit disabled level"
        );
        assert_eq!(
            Md3BaseElevation::new(Level::Level1).target(true, true, true),
            ThemeElevation::new(Level::Level1),
            "target() without an override keeps disabled at rest"
        );
    }

    #[test]
    fn explicit_hover_level_loses_to_pressed_and_disabled_but_beats_focused() {
        use crate::core::interaction::Md3InteractionState;
        use crate::foundations::elevation::ElevationLevel as Level;

        // A lowered FAB with every override set (Flutter defaults:
        // resting 1, hover 8, pressed/focused 6, disabled = resting).
        // The explicit hover level must not kill the pressed level the way
        // the legacy exclusive hover channel did (`fab.rs` A05).
        let fab = Md3BaseElevation::new(Level::Level1)
            .with_pressed_level(Level::Level3)
            .with_focused_level(Level::Level3)
            .with_hover_level(Level::Level4);
        let state =
            |disabled: bool, pressed: bool, hovered: bool, focused: bool| Md3InteractionState {
                disabled,
                hovered,
                focused,
                pressed,
                ..Md3InteractionState::default()
            };
        assert_eq!(fab.hover, Some(Level::Level4));
        assert_eq!(fab.hover_target(), ThemeElevation::new(Level::Level4));
        assert_eq!(fab.hovered(), ThemeElevation::new(Level::Level4));
        assert_eq!(
            fab.target_for_state(&state(false, true, true, true)),
            ThemeElevation::new(Level::Level3),
            "pressed (highlightElevation 6 dp) wins over the explicit hover level"
        );
        assert_eq!(
            fab.target_for_state(&state(true, true, true, true)),
            ThemeElevation::new(Level::Level1),
            "disabled without an override keeps the resting level"
        );
        assert_eq!(
            fab.target_for_state(&state(false, false, true, true)),
            ThemeElevation::new(Level::Level4),
            "explicit hoverElevation (8 dp) wins over focused"
        );
        assert_eq!(
            fab.target_for_state(&state(false, false, false, true)),
            ThemeElevation::new(Level::Level3),
            "focused alone resolves its explicit level"
        );
        // `target_for_state` and `target_for` are the same resolution.
        assert_eq!(
            fab.target_for_state(&state(false, false, true, false)),
            fab.target_for(&state(false, false, true, false))
        );

        // An explicit hover level also lifts a flat surface, while the
        // implicit raise keeps level 0 flat.
        let flat_explicit = Md3BaseElevation::new(Level::Level0).with_hover_level(Level::Level1);
        assert_eq!(
            flat_explicit.hovered(),
            ThemeElevation::new(Level::Level1),
            "explicit hoverElevation applies verbatim even at rest 0"
        );
        assert_eq!(
            Md3BaseElevation::new(Level::Level0).hovered(),
            ThemeElevation::new(Level::Level0),
            "implicit hover raise never shadows a flat surface"
        );
    }

    #[test]
    fn palette_transition_lerps_colours_and_elevation() {
        use bevy::color::Color;

        use super::{ACTION_PALETTE_TRANSITION_SECS, Md3ActionPaletteTransition};
        let black = Color::srgb(0.0, 0.0, 0.0);
        let white = Color::srgb(1.0, 1.0, 1.0);
        let mut transition = Md3ActionPaletteTransition::new(black, white, white, black, 1.0, 6.0);
        assert!(transition.is_active());
        let eased = transition.advance(ACTION_PALETTE_TRANSITION_SECS / 2.0);
        // fastOutSlowIn front-loads: past the linear midpoint at half time.
        assert!((0.7..0.85).contains(&eased), "{eased}");
        let container = transition.container_color().to_srgba();
        assert!(container.red > 0.0 && container.red < 1.0, "{container:?}");
        let dp = transition.elevation_dp();
        assert!(dp > 1.0 && dp < 6.0, "{dp}");
        transition.advance(ACTION_PALETTE_TRANSITION_SECS);
        assert!(transition.is_settled());
        assert_eq!(transition.container_color(), white);
        assert!((transition.elevation_dp() - 6.0).abs() < 1.0e-6);

        // Zero duration (Reduced Motion) snaps straight to the target.
        let snapped = Md3ActionPaletteTransition::new(black, white, white, black, 0.0, 3.0)
            .with_duration(0.0);
        assert!(snapped.is_settled());
        assert_eq!(snapped.container_color(), white);
    }

    #[test]
    fn palette_transition_linear_progress_advances_straight() {
        use bevy::color::Color;

        use super::{ACTION_PALETTE_TRANSITION_SECS, Md3ActionPaletteTransition};
        let black = Color::srgb(0.0, 0.0, 0.0);
        let white = Color::srgb(1.0, 1.0, 1.0);
        let mut transition = Md3ActionPaletteTransition::new(black, white, white, black, 0.0, 0.0)
            .with_linear_progress(true);
        let half = transition.advance(ACTION_PALETTE_TRANSITION_SECS / 2.0);
        // Linear: exactly the midpoint at half duration, where the default
        // fastOutSlowIn easing is already past it (asserted above).
        assert!(
            (half - 0.5).abs() < 1.0e-6,
            "linear progress at half duration: {half}"
        );
        let content = transition.content_color().to_srgba();
        assert!(
            (content.red - 0.5).abs() < 1.0e-6,
            "linear content midpoint: {content:?}"
        );
    }

    #[test]
    fn palette_transition_mixes_toward_transparent_in_premultiplied_space() {
        use bevy::color::Color;

        use super::Md3ActionPaletteTransition;
        // A straight mix toward transparent black would halve the RGB
        // as the alpha falls, landing darker than both endpoints over
        // a backdrop. Premultiplied mixing keeps the opaque endpoint's
        // RGB intact at the interpolated alpha.
        let container = Color::srgb(0.8, 0.4, 0.2);
        let mut transition = Md3ActionPaletteTransition::new(
            container,
            Color::NONE,
            container,
            Color::NONE,
            0.0,
            0.0,
        )
        .with_duration(1.0);
        transition.advance(0.5);
        let blended = transition.container_color().to_srgba();
        assert!(
            blended.alpha > 0.1 && blended.alpha < 0.9,
            "mid-transition alpha interpolates, got {blended:?}"
        );
        assert!(
            (blended.red - 0.8).abs() < 1.0e-4
                && (blended.green - 0.4).abs() < 1.0e-4
                && (blended.blue - 0.2).abs() < 1.0e-4,
            "RGB survives the fade to transparent, got {blended:?}"
        );
    }

    #[test]
    fn hover_alpha_defaults_to_m3_token_and_clamps() {
        use super::INK_WELL_HOVER_ALPHA;

        assert_eq!(Md3StateLayerFade::default().hover_alpha, 0.08);
        assert_eq!(Md3StateLayerFade::settled(0.0).hover_alpha, 0.08);
        assert_eq!(
            Md3StateLayerFade::default()
                .with_hover_alpha(INK_WELL_HOVER_ALPHA)
                .hover_alpha,
            0.04
        );
        assert_eq!(
            Md3StateLayerFade::default()
                .with_hover_alpha(2.0)
                .hover_alpha,
            1.0
        );
        assert_eq!(
            Md3StateLayerFade::default()
                .with_hover_alpha(f32::NAN)
                .hover_alpha,
            0.08,
            "non-finite hover alpha falls back to the M3 token"
        );
    }

    #[test]
    fn pressed_focus_and_hover_duration_defaults_and_builders_sanitize() {
        use super::INK_WELL_FOCUS_ALPHA;

        // M3 tokens (foundations/state_layer.rs): pressed/focused 0.10,
        // hover 50 ms. Plain InkWell focus is Flutter's ThemeData.focusColor
        // fallback at 0.12 (theme_data.dart:467).
        assert_eq!(INK_WELL_FOCUS_ALPHA.to_bits(), 0.12f32.to_bits());
        let fade = Md3StateLayerFade::default();
        assert_eq!(fade.pressed_alpha.to_bits(), 0.10f32.to_bits());
        assert_eq!(fade.focus_alpha.to_bits(), 0.10f32.to_bits());
        assert_eq!(fade.hover_duration_secs.to_bits(), 0.05f32.to_bits());
        assert_eq!(Md3StateLayerFade::settled(0.0).focus_alpha, 0.10);

        assert_eq!(
            Md3StateLayerFade::default()
                .with_focus_alpha(INK_WELL_FOCUS_ALPHA)
                .focus_alpha,
            0.12
        );
        assert_eq!(
            Md3StateLayerFade::default()
                .with_pressed_alpha(2.0)
                .pressed_alpha,
            1.0
        );
        assert_eq!(
            Md3StateLayerFade::default()
                .with_pressed_alpha(f32::NAN)
                .pressed_alpha,
            0.10,
            "non-finite pressed alpha falls back to the M3 token"
        );
        assert_eq!(
            Md3StateLayerFade::default()
                .with_focus_alpha(f32::INFINITY)
                .focus_alpha,
            0.10,
            "non-finite focus alpha falls back to the M3 token"
        );
        assert_eq!(
            Md3StateLayerFade::default()
                .with_hover_duration(0.2)
                .hover_duration_secs,
            0.2
        );
        assert_eq!(
            Md3StateLayerFade::default()
                .with_hover_duration(-1.0)
                .hover_duration_secs,
            0.0,
            "negative durations settle instantly, like retarget"
        );
        assert_eq!(
            Md3StateLayerFade::default()
                .with_hover_duration(f32::NAN)
                .hover_duration_secs
                .to_bits(),
            HOVER_STATE_FADE_SECS.to_bits(),
            "non-finite hover duration falls back to the 50 ms default"
        );
    }

    #[test]
    fn interrupted_hover_fade_reverses_over_the_remaining_fraction() {
        // Flutter AnimationController scales reverse() by the remaining
        // fraction (animation_controller.dart:661-666): leaving halfway
        // through the 50 ms hover fade-in (ink_well.dart
        // getFadeDurationForType) settles back in ~25 ms, not a fresh 50 ms.
        let mut fade = Md3StateLayerFade::default();
        fade.retarget(0.0, fade.hover_alpha, false, HOVER_STATE_FADE_SECS);
        // Not a reversal of an in-flight fade yet: full duration applies.
        assert_eq!(
            fade.duration_secs.to_bits(),
            HOVER_STATE_FADE_SECS.to_bits()
        );
        let mid = fade.advance(HOVER_STATE_FADE_SECS / 2.0);
        assert!((mid - 0.04).abs() < 1.0e-6, "midpoint {mid}");

        fade.retarget(mid, 0.0, false, HOVER_STATE_FADE_SECS);
        assert!(
            (fade.duration_secs - HOVER_STATE_FADE_SECS / 2.0).abs() < 1.0e-6,
            "reversal duration {}",
            fade.duration_secs
        );
        let settled = fade.advance(HOVER_STATE_FADE_SECS / 2.0);
        assert!((settled - 0.0).abs() < 1.0e-6, "settled {settled}");
        assert!(fade.is_settled());

        // A fresh transition to a new state keeps the full duration even
        // from a settled alpha (pressed releasing onto hover blends over
        // the full pressed duration).
        let mut settled_hover = Md3StateLayerFade::default();
        settled_hover.retarget(0.0, 0.10, true, PRESSED_STATE_FADE_SECS);
        settled_hover.advance(PRESSED_STATE_FADE_SECS);
        settled_hover.retarget(0.10, 0.08, false, PRESSED_STATE_FADE_SECS);
        assert_eq!(
            settled_hover.duration_secs.to_bits(),
            PRESSED_STATE_FADE_SECS.to_bits(),
            "pressed -> hover is a new blend, not a reversal to the origin"
        );
    }

    #[test]
    fn plain_ink_well_alphas_follow_theme_overrides_but_m3_alphas_do_not() {
        use bevy::color::{Alpha, Color};

        use crate::foundations::theme::{Md3Theme, ThemeMode};

        // Plain InkWell spawn defaults (theme_data.dart:467-468).
        let plain = Md3StateLayerFade::default()
            .with_hover_alpha(super::INK_WELL_HOVER_ALPHA)
            .with_focus_alpha(super::INK_WELL_FOCUS_ALPHA)
            .with_plain_ink_well(true);
        assert!(plain.plain_ink_well);
        assert!(!Md3StateLayerFade::default().plain_ink_well);

        // No theme / no overrides: snapshotted defaults stand.
        assert_eq!(plain.effective_hover_focus_alphas(None), (0.04, 0.12));
        let default_theme = Md3Theme::default().with_mode(ThemeMode::Light);
        assert_eq!(
            plain.effective_hover_focus_alphas(Some(&default_theme)),
            (0.04, 0.12)
        );

        // Host overrides (ThemeData.hoverColor/focusColor) win per field.
        let custom = Md3Theme::default()
            .with_mode(ThemeMode::Light)
            .with_hover_color(Some(Color::srgb(0.1, 0.2, 0.3).with_alpha(0.2)));
        assert_eq!(
            plain.effective_hover_focus_alphas(Some(&custom)),
            (0.2, 0.12),
            "hover follows the theme override, focus keeps its default"
        );

        // M3 surfaces ignore the theme ink fields (overlayColor precedence,
        // ink_well.dart:1363-1367) even when the theme overrides them.
        let m3 = Md3StateLayerFade::default();
        assert_eq!(m3.effective_hover_focus_alphas(Some(&custom)), (0.08, 0.10));
    }

    #[test]
    fn explicit_tint_survives_retargeting() {
        let tint = bevy::color::Color::srgb(1.0, 0.0, 0.0);
        let mut fade = Md3StateLayerFade::default().with_tint(tint);
        assert_eq!(fade.tint, Some(tint));
        fade.retarget(0.0, 0.08, false, HOVER_STATE_FADE_SECS);
        assert_eq!(fade.tint, Some(tint));
        assert_eq!(Md3StateLayerFade::settled(0.1).tint, None);
    }

    #[test]
    fn per_state_tints_resolve_by_kind_with_explicit_beating_token() {
        use bevy::color::Color;

        use super::Md3ResolvedStateTint;
        use crate::core::interaction::Md3InteractionState;
        use crate::foundations::color::SemanticToken;

        // The outlined-icon-button row (icon_button.dart:1498-1520):
        // hover/focus wash in `onSurfaceVariant`, pressed in `onSurface`.
        let fallback = SemanticToken::OnSurface;
        let fade = Md3StateLayerFade::default()
            .with_hover_token(SemanticToken::OnSurfaceVariant)
            .with_focus_token(SemanticToken::OnSurfaceVariant)
            .with_pressed_token(SemanticToken::OnSurface);
        let state = |disabled: bool, dragged: bool, pressed: bool, hovered: bool, focused: bool| {
            Md3InteractionState {
                disabled,
                hovered,
                focused,
                pressed,
                dragged,
                ..Md3InteractionState::default()
            }
        };
        assert_eq!(
            fade.resolve_state_tint(&state(false, false, false, true, false), fallback),
            Md3ResolvedStateTint::Token(SemanticToken::OnSurfaceVariant),
            "hovered alone resolves the hover token"
        );
        assert_eq!(
            fade.resolve_state_tint(&state(false, false, false, false, true), fallback),
            Md3ResolvedStateTint::Token(SemanticToken::OnSurfaceVariant),
            "focused alone resolves the focus token"
        );
        assert_eq!(
            fade.resolve_state_tint(&state(false, false, true, true, true), fallback),
            Md3ResolvedStateTint::Token(SemanticToken::OnSurface),
            "pressed beats hovered and focused (single-source precedence)"
        );
        assert_eq!(
            fade.resolve_state_tint(&state(false, true, false, true, false), fallback),
            Md3ResolvedStateTint::Token(SemanticToken::OnSurface),
            "dragged reuses the pressed token"
        );
        assert_eq!(
            fade.resolve_state_tint(&state(true, false, true, true, true), fallback),
            Md3ResolvedStateTint::Token(fallback),
            "disabled paints no layer: the fallback token stands"
        );
        assert_eq!(
            fade.resolve_state_tint(&state(false, false, false, false, false), fallback),
            Md3ResolvedStateTint::Token(fallback),
            "resting resolves the fallback token"
        );

        // Precedence inside one kind: per-state explicit > single tint >
        // per-state token > fallback.
        let hover_rgb = Color::srgb(1.0, 0.0, 0.0);
        let single_rgb = Color::srgb(0.0, 1.0, 0.0);
        let pressed_rgb = Color::srgb(0.0, 0.0, 1.0);
        let layered = fade
            .with_tint(single_rgb)
            .with_hover_tint(hover_rgb)
            .with_pressed_tint(pressed_rgb);
        assert_eq!(
            layered.resolve_state_tint(&state(false, false, false, true, false), fallback),
            Md3ResolvedStateTint::Color(hover_rgb),
            "the hover tint beats the single tint and the hover token"
        );
        assert_eq!(
            layered.resolve_state_tint(&state(false, false, false, false, true), fallback),
            Md3ResolvedStateTint::Color(single_rgb),
            "focus has no explicit tint: the single tint beats the focus token"
        );
        assert_eq!(
            layered.resolve_state_tint(&state(false, true, false, false, false), fallback),
            Md3ResolvedStateTint::Color(pressed_rgb),
            "dragged reuses the pressed tint"
        );
        assert_eq!(layered.hover_token, Some(SemanticToken::OnSurfaceVariant));
        assert_eq!(layered.pressed_tint, Some(pressed_rgb));
        assert_eq!(layered.focus_tint, None);
        assert_eq!(
            Md3StateLayerFade::default()
                .resolve_state_tint(&state(false, false, false, true, false), fallback),
            Md3ResolvedStateTint::Token(fallback),
            "a default fade resolves every state to the fallback token"
        );
    }
}

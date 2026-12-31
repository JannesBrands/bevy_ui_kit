//! Stacked `InkWell` highlights: independent hover/focus/pressed fades.
//!
//! # Why the highlights stack
//!
//! Flutter's `InkResponse` does not paint one state layer at a time. It keeps
//! a separate [`InkHighlight`](https://api.flutter.dev/flutter/material/InkHighlight-class)
//! per highlight type (pressed, hover, focus) in the `_highlights` map
//! (`ink_well.dart:842-850`).
//!
//! Each highlight has its own `AnimationController` fading the *resolved
//! colour's alpha*: pressed over `200 ms`, hover/focus over the widget's
//! `hoverDuration` (default `50 ms`) -- `ink_well.dart:994-1000` ›
//! `getFadeDurationForType`, `ink_highlight.dart` › `_alphaController`.
//!
//! Every active highlight is painted over the surface, so a hovered+pressed
//! plain surface stacks to `1 - (1 - hover) * (1 - pressed)` instead of
//! snapping to a single token.
//!
//! A crossfade is therefore two controllers running at once: the pressed
//! highlight reverses over its `200 ms` while the hover highlight is already
//! settled (or fades in over `50 ms`). It is never one blended scalar.
//!
//! # What this module models
//!
//! [`Md3StackedHighlights`] models exactly that for plain `InkWell` surfaces
//! (list tiles, expansion-tile headers, interactive cards): three
//! [`Md3HighlightChannel`]s with independent fade state, composed CPU-side
//! source-over into the one `(color, alpha)` pair the existing ripple
//! `UiMaterial` uniforms consume.
//!
//! No shader change is needed in this stage, because every highlight covers
//! the same rectangle as the state layer.
//!
//! M3 action surfaces (common/icon buttons, FAB, segmented segments,
//! toggle-button cells, chips) attach the M3 mode since re-audit A02.
//!
//! Flutter resolves each highlight's colour from its single state
//! (`ink_well.dart:1352-1372` › `getHighlightColorForType`), so the hover
//! highlight stays `primary` at `0.08` under the pressed highlight at
//! `0.10`, and the three `InkHighlight`s stack source-over to
//! `1 - (1 - hover) * (1 - pressed) = 0.172` on a hovered press.
//!
//! The single-scalar precedence resolver
//! ([`StateLayerTokens::resolve`](crate::foundations::state_layer::StateLayerTokens::resolve))
//! still governs the splash snapshot and surfaces without this component.
//!
//! # Colours
//!
//! Colours follow Flutter's per-type resolution
//! (`ink_well.dart:1037-1039,1363-1367`):
//!
//! - Plain surfaces resolve hover from `ThemeData.hoverColor`, focus from
//!   `ThemeData.focusColor`, and pressed from `ThemeData.highlightColor` (the
//!   greys `0x66BCBCBC`/`0x40CCCCCC`, `theme_data.dart:500-502`) through
//!   [`Md3Theme::ink_colors`].
//! - The splash snapshot taken at the press edge likewise reads
//!   `ThemeData.splashColor` for stacked plain surfaces (see the ripple
//!   observers).
//! - The M3 mode paints every channel in the surface's `on*` state-layer
//!   colour at the `0.08`/`0.10`/`0.10` tokens.
//! - A disabled surface suppresses every channel, mirroring Flutter creating
//!   disabled highlights at alpha `0` (`ink_well.dart:1048`).
//!
//! # Multiple splashes
//!
//! Multiple simultaneous splashes (Flutter's `_splashes` set,
//! `ink_well.dart:847,1207-1208`) are modelled by splash child entities
//! ([`Md3SplashChild`]).
//!
//! When a surface carries [`Md3MaxSplashes`] and is pressed again while an
//! earlier splash is still on screen, the ripple press observer spawns a
//! splash-only child entity with its own `Md3RippleState` + material instead
//! of restarting the surface's own splash, capped at the configured count.
//!
//! Finished children are despawned by
//! [`cleanup_md3_splash_children_system`].
//!
//! [`Md3Theme::ink_colors`]: crate::foundations::theme::Md3Theme::ink_colors

use bevy::color::{Color, Srgba};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query};
use bevy_ui_foundation::numeric::{fraction_or, non_negative_or};

use super::ripple::Md3RipplePhase;
use crate::effects::state_layer::{
    HOVER_STATE_FADE_SECS, INK_WELL_FOCUS_ALPHA, INK_WELL_HOVER_ALPHA, PRESSED_STATE_FADE_SECS,
    retargeted_duration,
};
use crate::foundations::color::SemanticToken;
use crate::foundations::motion::reduced_secs;
use crate::foundations::state_layer::{FOCUS_OPACITY, HOVER_OPACITY, PRESSED_OPACITY};
use crate::foundations::theme::{Md3InkColors, Md3Theme};

/// One highlight fade channel: an independent `0..=1` progress controller.
///
/// Mirrors one Flutter `InkHighlight` alpha controller
/// (`ink_highlight.dart` › `_alphaController` driving
/// `IntTween(begin: 0, end: color.alpha)`): the channel stores the
/// *progress* toward its target, and the painted alpha is the layer
/// colour's alpha multiplied by [`Self::progress`].
///
/// Reversing a fade in flight scales the duration by the remaining fraction
/// via `super::state_layer::retargeted_duration`, the same
/// `AnimationController` behaviour `Md3StateLayerFade` uses
/// (`animation_controller.dart:660-666`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3HighlightChannel {
    /// Progress at the start of the current fade (`0.0` = invisible).
    pub from_progress: f32,
    /// Progress the fade is heading towards (`0.0` or `1.0`).
    pub target_progress: f32,
    /// Seconds elapsed in the current fade.
    pub elapsed_secs: f32,
    /// Total duration of the current fade in seconds; `0.0` settles instantly.
    pub duration_secs: f32,
}

impl Md3HighlightChannel {
    /// Creates a settled channel at `active` visibility with no fade.
    #[must_use]
    pub const fn settled(active: bool) -> Self {
        let progress = if active { 1.0 } else { 0.0 };
        Self {
            from_progress: progress,
            target_progress: progress,
            elapsed_secs: 0.0,
            duration_secs: 0.0,
        }
    }

    /// Restarts the fade at `current` and heads towards `active`.
    ///
    /// A reversal back to the origin of the fade in flight scales
    /// `duration_secs` by the remaining fraction (Flutter's
    /// `AnimationController.reverse()`, `animation_controller.dart:661-666`);
    /// a fresh activation keeps the full duration. Non-finite durations
    /// collapse to an instant jump.
    pub const fn retarget(&mut self, current: f32, active: bool, duration_secs: f32) {
        let target = if active { 1.0 } else { 0.0 };
        let current = current.clamp(0.0, 1.0);
        self.duration_secs = retargeted_duration(
            self.from_progress,
            self.target_progress,
            current,
            target,
            duration_secs,
        );
        self.from_progress = current;
        self.target_progress = target;
        self.elapsed_secs = 0.0;
    }

    /// Advances the fade by `delta_secs` and returns the new progress.
    ///
    /// Non-finite or non-positive deltas leave the fade untouched, matching
    /// the crate's deterministic zero-length-frame contract.
    pub fn advance(&mut self, delta_secs: f32) -> f32 {
        if delta_secs.is_finite() && delta_secs > 0.0 && self.duration_secs > 0.0 {
            self.elapsed_secs = (self.elapsed_secs + delta_secs).min(self.duration_secs);
        }
        self.progress()
    }

    /// Returns the current interpolated progress in `0.0..=1.0`.
    #[must_use]
    pub const fn progress(&self) -> f32 {
        if self.duration_secs <= 0.0 {
            return self.target_progress;
        }
        let progress = (self.elapsed_secs / self.duration_secs).clamp(0.0, 1.0);
        (self.target_progress - self.from_progress)
            .mul_add(progress, self.from_progress)
            .clamp(0.0, 1.0)
    }

    /// Returns `true` once the fade has reached its target.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        self.duration_secs <= 0.0 || self.elapsed_secs >= self.duration_secs
    }
}

impl Default for Md3HighlightChannel {
    /// An invisible, settled channel.
    fn default() -> Self {
        Self::settled(false)
    }
}

/// Stacked hover/focus/pressed highlights for one plain `InkWell` surface.
///
/// Attach alongside `Md3RippleState` (the plain-surface builders do); the
/// ripple update system then advances the three channels from the surface's
/// interaction state.
///
/// It feeds the source-over composition into the ripple material's
/// `state_layer_color`/`state_alpha` uniforms, replacing the single-scalar
/// `Md3StateLayerFade` result for that entity. Without the component the
/// historical single-layer behaviour is untouched.
///
/// Paint order (bottom to top) is hover, focus, pressed: Flutter paints
/// highlights in creation order (`MaterialInkController` feature list), so
/// the pressed highlight -- created last on a pointer press -- sits on top.
///
/// The fixed order here only matters when the layer colours differ, and
/// pressed-on-top is the press-gesture case Flutter produces.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3StackedHighlights {
    /// Hover highlight controller (fades over [`Self::hover_duration_secs`]).
    pub hover: Md3HighlightChannel,
    /// Focus highlight controller (shares the hover duration, like
    /// Flutter's `hoverDuration` governing both types).
    pub focus: Md3HighlightChannel,
    /// Pressed highlight controller (fades over `200 ms`,
    /// [`PRESSED_STATE_FADE_SECS`]).
    pub pressed: Md3HighlightChannel,
    /// Duration of the hover and focus fades in seconds (Flutter's
    /// `hoverDuration`, default `50 ms`).
    pub hover_duration_secs: f32,
    /// `true` for plain `InkWell` surfaces: layer colours resolve from the
    /// theme ink colours ([`Md3Theme::ink_colors`]). `false` paints every
    /// channel in the surface's `on*` state-layer role at the per-surface
    /// alphas below.
    pub plain_ink_well: bool,
    /// Settled alpha of the hover layer in M3 mode (the `0.08` token by
    /// default; toggle-button cells use `0.04`, `toggle_buttons.dart`).
    /// Ignored in plain mode, which follows the theme ink colours.
    pub hover_alpha: f32,
    /// Settled alpha of the focus layer in M3 mode (the `0.10` token by
    /// default; toggle-button cells use `0.12`). Ignored in plain mode.
    pub focus_alpha: f32,
    /// Settled alpha of the pressed layer in M3 mode (the `0.10` token by
    /// default; toggle-button cells use `0.16`). Ignored in plain mode,
    /// which paints the theme's `highlightColor` grey.
    pub pressed_alpha: f32,
    /// Optional explicit tint overriding the theme's state-layer colour
    /// role for every M3-mode layer (a button style's `overlayColor`).
    /// Ignored in plain mode, whose layers keep their theme ink colours.
    /// A per-channel [`Self::hover_tint`] / [`Self::pressed_tint`] /
    /// [`Self::focus_tint`] wins over this single tint for its layer.
    pub tint: Option<Color>,
    /// Optional state-layer role of the hover layer in M3 mode (Flutter
    /// resolves each highlight's colour from its single state,
    /// `ink_well.dart:1352-1372` — an outlined icon button's hover wash is
    /// `onSurfaceVariant` while its pressed wash is `onSurface`). `None`
    /// paints the surface's single state-layer colour. Ignored in plain
    /// mode.
    pub hover_token: Option<SemanticToken>,
    /// Optional state-layer role of the pressed layer in M3 mode (the
    /// dragged state folds into the pressed channel). Ignored in plain
    /// mode.
    pub pressed_token: Option<SemanticToken>,
    /// Optional state-layer role of the focus layer in M3 mode. Ignored
    /// in plain mode.
    pub focus_token: Option<SemanticToken>,
    /// Optional explicit tint of the hover layer; beats
    /// [`Self::tint`] and [`Self::hover_token`] for that layer (a FAB's
    /// `hoverColor`). Only the colour's RGB is used — the settled alpha
    /// stays the hover token (in plain mode the plain ink hover alpha),
    /// like every explicit overlay tint in this crate.
    pub hover_tint: Option<Color>,
    /// Optional explicit tint of the pressed layer (a FAB's
    /// `splashColor`, an `ExpansionTile` header's `splashColor`). In plain
    /// mode it replaces the pressed `ThemeData.highlightColor` RGB while
    /// keeping that ink colour's alpha.
    pub pressed_tint: Option<Color>,
    /// Optional explicit tint of the focus layer (a FAB's
    /// `focusColor`). In plain mode it replaces the focus ink RGB while
    /// keeping the plain ink focus alpha.
    pub focus_tint: Option<Color>,
    /// Optional explicit splash-disc colour (`InkWell.splashColor`): when
    /// set, the ripple runtime paints the disc in this colour instead of
    /// the pressed layer's colour. Flutter resolves the disc colour
    /// independently of the pressed highlight (`ink_well.dart` ›
    /// `_createSplash`), which matters where the two differ — a FAB's
    /// disc is `onPrimaryContainer` while its pressed highlight is the
    /// theme grey (see [`Self::pressed_plain_highlight`]).
    pub splash_tint: Option<Color>,
    /// Optional splash-disc role resolved through the scheme when no
    /// [`Self::splash_tint`] is set (a FAB's default `splashColor`,
    /// `onPrimaryContainer`). Kept as a role so a light/dark switch
    /// re-resolves it like every other scheme colour.
    pub splash_token: Option<SemanticToken>,
    /// Whether the splash disc paints the effective theme's splash ink
    /// (`ThemeData.splashColor`, `theme_data.dart:502`) instead of the
    /// pressed layer's colour, when neither [`Self::splash_tint`] nor
    /// [`Self::splash_token`] is set. Flutter resolves the disc colour
    /// independently of the pressed highlight (`ink_well.dart:1093-1096`):
    /// a plain `InkWell` disc is the splash grey `0x66C8C8C8` (light)
    /// while its pressed highlight is the darker highlight grey
    /// `0x66BCBCBC` (`theme_data.dart:500-502`). Plain surfaces paint it
    /// implicitly; this flag carries the same resolution on an M3-mode
    /// stack whose layers stay off (a navigation destination whose
    /// hover/focus paint comes from its own overlay sync — the bar's
    /// `_IndicatorInkWell` passes no `splashColor`, so its disc is the
    /// theme splash, `navigation_bar.dart:624-632`). The press-edge
    /// alpha snapshot likewise reads the ink splash alpha when set.
    pub splash_from_theme_ink: bool,
    /// Optional press-edge splash alpha override (`InkWell.splashColor`
    /// alpha): when set, the press observer snapshots this alpha into
    /// [`Md3RippleSplashAlpha`](super::ripple::Md3RippleSplashAlpha)
    /// instead of the plain ink splash alpha or the fade's pressed
    /// alpha. A rail destination's disc is `primary` at `12 %`
    /// (`navigation_rail.dart:968-975`), an alpha no pressed-layer
    /// token carries, so its builder sets the override at spawn.
    pub splash_alpha: Option<f32>,
    /// Whether the pressed layer paints the plain `InkWell` highlight
    /// (`ThemeData.highlightColor`, resolved from the effective theme
    /// per frame) instead of the M3 pressed token/tint at
    /// [`Self::pressed_alpha`]. A FAB's `RawMaterialButton` `InkWell`
    /// passes no `highlightColor`, so Flutter paints that grey under
    /// its `onPrimaryContainer` hover/focus/disc colours
    /// (`floating_action_button.dart` › defaults, `button.dart:400-403`).
    pub pressed_plain_highlight: bool,
}

impl Default for Md3StackedHighlights {
    /// The M3 mode: `on*`-role layers at `0.08`/`0.10`/`0.10`, all settled
    /// invisible, hover/focus over `50 ms` and pressed over `200 ms`.
    fn default() -> Self {
        Self {
            hover: Md3HighlightChannel::settled(false),
            focus: Md3HighlightChannel::settled(false),
            pressed: Md3HighlightChannel::settled(false),
            hover_duration_secs: HOVER_STATE_FADE_SECS,
            plain_ink_well: false,
            hover_alpha: HOVER_OPACITY,
            focus_alpha: FOCUS_OPACITY,
            pressed_alpha: PRESSED_OPACITY,
            tint: None,
            hover_token: None,
            pressed_token: None,
            focus_token: None,
            hover_tint: None,
            pressed_tint: None,
            focus_tint: None,
            splash_tint: None,
            splash_token: None,
            splash_from_theme_ink: false,
            splash_alpha: None,
            pressed_plain_highlight: false,
        }
    }
}

impl Md3StackedHighlights {
    /// Creates the plain-`InkWell` variant used by list tiles, expansion
    /// headers and interactive cards: theme ink colours per channel
    /// (hover `ThemeData.hoverColor`, focus `focusColor`, pressed
    /// `highlightColor` grey).
    #[must_use]
    pub const fn plain() -> Self {
        Self {
            hover: Md3HighlightChannel::settled(false),
            focus: Md3HighlightChannel::settled(false),
            pressed: Md3HighlightChannel::settled(false),
            hover_duration_secs: HOVER_STATE_FADE_SECS,
            plain_ink_well: true,
            hover_alpha: HOVER_OPACITY,
            focus_alpha: FOCUS_OPACITY,
            pressed_alpha: PRESSED_OPACITY,
            tint: None,
            hover_token: None,
            pressed_token: None,
            focus_token: None,
            hover_tint: None,
            pressed_tint: None,
            focus_tint: None,
            splash_tint: None,
            splash_token: None,
            splash_from_theme_ink: false,
            splash_alpha: None,
            pressed_plain_highlight: false,
        }
    }

    /// Marks (or unmarks) this stack as a plain `InkWell` surface; see
    /// [`Self::plain_ink_well`].
    #[must_use]
    pub const fn with_plain_ink_well(mut self, plain_ink_well: bool) -> Self {
        self.plain_ink_well = plain_ink_well;
        self
    }

    /// Sets the shared hover/focus fade duration in seconds.
    ///
    /// Finite values clamp to a minimum of `0.0`; non-finite values fall
    /// back to the `50 ms` Flutter default. The pressed fade keeps its
    /// `200 ms` token regardless.
    #[must_use]
    pub const fn with_hover_duration(mut self, hover_duration_secs: f32) -> Self {
        self.hover_duration_secs = non_negative_or(hover_duration_secs, HOVER_STATE_FADE_SECS);
        self
    }

    /// Sets the settled hover-layer alpha in M3 mode.
    ///
    /// Non-finite values fall back to the `0.08` M3 hover token; finite
    /// values clamp to `0.0..=1.0`, mirroring
    /// [`with_hover_alpha`](super::state_layer::Md3StateLayerFade::with_hover_alpha).
    /// Toggle-button cells pass `0.04` (`toggle_buttons.dart:958-980`).
    #[must_use]
    pub const fn with_hover_alpha(mut self, hover_alpha: f32) -> Self {
        self.hover_alpha = fraction_or(hover_alpha, HOVER_OPACITY);
        self
    }

    /// Sets the settled focus-layer alpha in M3 mode.
    ///
    /// Non-finite values fall back to the `0.10` M3 focus token; finite
    /// values clamp to `0.0..=1.0`. Toggle-button cells pass `0.12`.
    #[must_use]
    pub const fn with_focus_alpha(mut self, focus_alpha: f32) -> Self {
        self.focus_alpha = fraction_or(focus_alpha, FOCUS_OPACITY);
        self
    }

    /// Sets the settled pressed-layer alpha in M3 mode.
    ///
    /// Non-finite values fall back to the `0.10` M3 pressed token; finite
    /// values clamp to `0.0..=1.0`. Toggle-button cells pass `0.16`.
    #[must_use]
    pub const fn with_pressed_alpha(mut self, pressed_alpha: f32) -> Self {
        self.pressed_alpha = fraction_or(pressed_alpha, PRESSED_OPACITY);
        self
    }

    /// Sets an explicit tint overriding the theme's state-layer colour role
    /// for every M3-mode layer (a button style's `overlayColor`); the
    /// ripple runtime feeds it as the composition base colour in place of
    /// the resolved `on*` role.
    #[must_use]
    pub const fn with_tint(mut self, tint: Color) -> Self {
        self.tint = Some(tint);
        self
    }

    /// Sets the state-layer role of the hover layer in M3 mode (see
    /// [`Self::hover_token`]).
    #[must_use]
    pub const fn with_hover_token(mut self, token: SemanticToken) -> Self {
        self.hover_token = Some(token);
        self
    }

    /// Sets the state-layer role of the pressed layer in M3 mode (see
    /// [`Self::pressed_token`]).
    #[must_use]
    pub const fn with_pressed_token(mut self, token: SemanticToken) -> Self {
        self.pressed_token = Some(token);
        self
    }

    /// Sets the state-layer role of the focus layer in M3 mode (see
    /// [`Self::focus_token`]).
    #[must_use]
    pub const fn with_focus_token(mut self, token: SemanticToken) -> Self {
        self.focus_token = Some(token);
        self
    }

    /// Sets the explicit tint of the hover layer in M3 mode (see
    /// [`Self::hover_tint`]).
    #[must_use]
    pub const fn with_hover_tint(mut self, tint: Color) -> Self {
        self.hover_tint = Some(tint);
        self
    }

    /// Sets the explicit tint of the pressed layer in M3 mode (see
    /// [`Self::pressed_tint`]).
    #[must_use]
    pub const fn with_pressed_tint(mut self, tint: Color) -> Self {
        self.pressed_tint = Some(tint);
        self
    }

    /// Sets the explicit tint of the focus layer in M3 mode (see
    /// [`Self::focus_tint`]).
    #[must_use]
    pub const fn with_focus_tint(mut self, tint: Color) -> Self {
        self.focus_tint = Some(tint);
        self
    }

    /// Sets the explicit splash-disc colour (see [`Self::splash_tint`]).
    #[must_use]
    pub const fn with_splash_tint(mut self, tint: Color) -> Self {
        self.splash_tint = Some(tint);
        self
    }

    /// Sets the splash-disc role resolved through the scheme (see
    /// [`Self::splash_token`]).
    #[must_use]
    pub const fn with_splash_token(mut self, token: SemanticToken) -> Self {
        self.splash_token = Some(token);
        self
    }

    /// Marks (or unmarks) the splash disc as painted from the effective
    /// theme's splash ink (see [`Self::splash_from_theme_ink`]).
    #[must_use]
    pub const fn with_splash_from_theme_ink(mut self, from_theme_ink: bool) -> Self {
        self.splash_from_theme_ink = from_theme_ink;
        self
    }

    /// Sets the press-edge splash alpha override (see
    /// [`Self::splash_alpha`]); non-finite values fall back to the fade's
    /// pressed alpha at resolution time.
    #[must_use]
    pub const fn with_splash_alpha(mut self, alpha: f32) -> Self {
        self.splash_alpha = Some(fraction_or(alpha, PRESSED_OPACITY));
        self
    }

    /// Marks (or unmarks) the pressed layer as the plain `InkWell`
    /// highlight (see [`Self::pressed_plain_highlight`]).
    #[must_use]
    pub const fn with_pressed_plain_highlight(mut self, plain: bool) -> Self {
        self.pressed_plain_highlight = plain;
        self
    }

    /// Advances every channel towards its state's target and advances the
    /// fades by `delta_secs`.
    ///
    /// Each channel retargets independently (only when its target changed),
    /// so a release starts the pressed `200 ms` fade-out while a hover
    /// fade-in started in the same frame runs its own `50 ms` controller —
    /// Flutter's two-controller crossfade.
    ///
    /// `dragged` callers fold into `pressed`: the stacked layers have no
    /// separate dragged channel, and the single-layer M3 path keeps the
    /// `0.16` dragged token.
    ///
    /// A disabled surface targets every channel at `0.0` (Flutter creates
    /// disabled highlights at alpha `0`, `ink_well.dart:1048`). Reduced Motion
    /// scales newly started fades to `5 %` duration, like the single-layer
    /// fade runtime.
    #[allow(
        clippy::fn_params_excessive_bools,
        reason = "the four flags mirror Flutter's independent InkWell highlight states"
    )]
    pub fn advance(
        &mut self,
        hovered: bool,
        focused: bool,
        pressed: bool,
        disabled: bool,
        delta_secs: f32,
        reduced_motion: bool,
    ) {
        let hover_duration = if reduced_motion {
            reduced_secs(self.hover_duration_secs)
        } else {
            self.hover_duration_secs
        };
        let pressed_duration = if reduced_motion {
            reduced_secs(PRESSED_STATE_FADE_SECS)
        } else {
            PRESSED_STATE_FADE_SECS
        };
        let hover_retargeted =
            retarget_if_changed(&mut self.hover, hovered && !disabled, hover_duration);
        let focus_retargeted =
            retarget_if_changed(&mut self.focus, focused && !disabled, hover_duration);
        let pressed_retargeted =
            retarget_if_changed(&mut self.pressed, pressed && !disabled, pressed_duration);
        if reduced_motion {
            // Mirror the single-layer fade runtime: a fade already in
            // flight when Reduced Motion flips on snaps to its target
            // instead of playing out at the old duration. Channels that
            // retargeted this frame already carry the reduced duration.
            if !hover_retargeted {
                snap_in_flight_channel(&mut self.hover);
            }
            if !focus_retargeted {
                snap_in_flight_channel(&mut self.focus);
            }
            if !pressed_retargeted {
                snap_in_flight_channel(&mut self.pressed);
            }
        }
        self.hover.advance(delta_secs);
        self.focus.advance(delta_secs);
        self.pressed.advance(delta_secs);
    }

    /// Resolves the settled `(color, alpha)` per layer, bottom to top:
    /// hover, focus, pressed.
    ///
    /// Plain mode reads the colours from `theme`'s ink colours (or the light
    /// defaults without a theme). The hover/focus *alphas* follow the
    /// snapshotted `0.04`/`0.12` tokens unless the host set the theme field
    /// -- the same convention as
    /// `Md3StateLayerFade::effective_hover_focus_alphas` -- and the pressed
    /// grey is taken verbatim from `highlightColor`.
    ///
    /// M3 mode resolves each layer's colour per channel, in precedence order:
    ///
    /// - its explicit tint ([`Self::hover_tint`] / [`Self::pressed_tint`] /
    ///   [`Self::focus_tint`]);
    /// - the single [`Self::tint`];
    /// - its token ([`Self::hover_token`] / [`Self::pressed_token`] /
    ///   [`Self::focus_token`]), resolved through `theme`'s colour scheme here
    ///   (the ripple runtime passes its cached scheme through
    ///   [`Self::layers_with_resolver`] instead);
    /// - `state_layer_color`.
    ///
    /// Each layer uses this surface's alpha ([`Self::hover_alpha`] /
    /// [`Self::focus_alpha`] / [`Self::pressed_alpha`], the `0.08`/`0.10`/`0.10`
    /// tokens by default). Each returned alpha is the layer's settled alpha;
    /// multiply by the channel progress for the live value (see
    /// [`Self::composed`]).
    #[must_use]
    pub fn layers(&self, theme: Option<&Md3Theme>, state_layer_color: Color) -> [(Color, f32); 3] {
        let scheme = theme.map(Md3Theme::color_scheme);
        self.layers_with_resolver(theme, state_layer_color, |token| {
            scheme.map_or(state_layer_color, |scheme| scheme.color(token))
        })
    }

    /// [`Self::layers`] with the caller's token resolver (the ripple
    /// runtime resolves through its cached scheme and nearest theme
    /// context, so per-frame composition never regenerates a scheme).
    /// The resolver is only consulted for M3 layers that carry a token
    /// and no explicit tint.
    #[must_use]
    pub fn layers_with_resolver(
        &self,
        theme: Option<&Md3Theme>,
        state_layer_color: Color,
        resolve_token: impl Fn(SemanticToken) -> Color,
    ) -> [(Color, f32); 3] {
        if self.plain_ink_well {
            let ink = theme.map_or(Md3InkColors::LIGHT, Md3Theme::ink_colors);
            let hover_alpha = ink_alpha(
                theme.and_then(|theme| theme.hover_color),
                INK_WELL_HOVER_ALPHA,
            );
            let focus_alpha = ink_alpha(
                theme.and_then(|theme| theme.focus_color),
                INK_WELL_FOCUS_ALPHA,
            );
            // WP-28-2/F27-Rest: explicit per-channel tints (an ExpansionTile
            // `splashColor`) replace that channel's ink RGB while the plain
            // InkWell's own alpha tokens (hover 4 %, focus 12 %, pressed
            // highlight alpha) stay authoritative — the same RGB-only tint
            // convention the M3 mode and `Md3StateLayerFade` use.
            let pressed_alpha = ink.highlight.to_srgba().alpha;
            [
                (
                    with_alpha(self.hover_tint.unwrap_or(ink.hover), hover_alpha),
                    hover_alpha,
                ),
                (
                    with_alpha(self.focus_tint.unwrap_or(ink.focus), focus_alpha),
                    focus_alpha,
                ),
                (
                    with_alpha(self.pressed_tint.unwrap_or(ink.highlight), pressed_alpha),
                    pressed_alpha,
                ),
            ]
        } else {
            let channel_color = |explicit: Option<Color>, token: Option<SemanticToken>| -> Color {
                if let Some(color) = explicit {
                    return color;
                }
                if let Some(color) = self.tint {
                    return color;
                }
                token.map_or(state_layer_color, &resolve_token)
            };
            let layer = |color: Color, alpha: f32| {
                let srgb = color.to_srgba();
                (
                    Color::Srgba(Srgba::new(srgb.red, srgb.green, srgb.blue, alpha)),
                    alpha,
                )
            };
            // A plain pressed highlight (a FAB's InkWell) keeps the theme
            // `highlightColor` verbatim — RGB and its own alpha — resolved
            // from the effective theme so a brightness switch repaints it.
            let pressed = if self.pressed_plain_highlight {
                theme
                    .map_or(Md3InkColors::LIGHT, Md3Theme::ink_colors)
                    .highlight
            } else {
                let color = channel_color(self.pressed_tint, self.pressed_token);
                let alpha = self.pressed_alpha;
                let srgb = color.to_srgba();
                Color::Srgba(Srgba::new(srgb.red, srgb.green, srgb.blue, alpha))
            };
            [
                layer(
                    channel_color(self.hover_tint, self.hover_token),
                    self.hover_alpha,
                ),
                layer(
                    channel_color(self.focus_tint, self.focus_token),
                    self.focus_alpha,
                ),
                (pressed, pressed.to_srgba().alpha),
            ]
        }
    }

    /// Composes the three live layers source-over into one colour.
    ///
    /// The result is the single `(color, alpha)` pair the ripple material
    /// consumes: the colour (with its alpha set to the composed alpha) is
    /// the un-premultiplied source-over stack over transparency, so feeding
    /// it as the shader's state layer reproduces the three-highlight paint
    /// over any base. Fully inactive stacks compose to transparent black.
    #[must_use]
    pub fn composed(&self, theme: Option<&Md3Theme>, state_layer_color: Color) -> Color {
        let scheme = theme.map(Md3Theme::color_scheme);
        self.composed_with_resolver(theme, state_layer_color, |token| {
            scheme.map_or(state_layer_color, |scheme| scheme.color(token))
        })
    }

    /// [`Self::composed`] with the caller's token resolver (see
    /// [`Self::layers_with_resolver`]).
    #[must_use]
    pub fn composed_with_resolver(
        &self,
        theme: Option<&Md3Theme>,
        state_layer_color: Color,
        resolve_token: impl Fn(SemanticToken) -> Color,
    ) -> Color {
        let layers = self.layers_with_resolver(theme, state_layer_color, resolve_token);
        let progresses = [
            self.hover.progress(),
            self.focus.progress(),
            self.pressed.progress(),
        ];
        compose_layers(&layers, &progresses)
    }

    /// Returns the composed alpha (the shader's `state_alpha` before
    /// ancestor-opacity scaling).
    #[must_use]
    pub fn alpha(&self, theme: Option<&Md3Theme>, state_layer_color: Color) -> f32 {
        self.composed(theme, state_layer_color).to_srgba().alpha
    }

    /// Returns `true` once every channel reached its target.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        self.hover.is_settled() && self.focus.is_settled() && self.pressed.is_settled()
    }
}

/// Retargets `channel` when its active target changed; returns `true`
/// when it did.
fn retarget_if_changed(
    channel: &mut Md3HighlightChannel,
    active: bool,
    duration_secs: f32,
) -> bool {
    let target = if active { 1.0 } else { 0.0 };
    if (channel.target_progress - target).abs() > f32::EPSILON {
        let current = channel.progress();
        channel.retarget(current, active, duration_secs);
        true
    } else {
        false
    }
}

/// Snaps an in-flight `channel` to its target at Reduced Motion's scaled
/// duration (see [`Md3StackedHighlights::advance`]).
fn snap_in_flight_channel(channel: &mut Md3HighlightChannel) {
    if !channel.is_settled() && channel.duration_secs > 0.0 {
        let active = channel.target_progress > 0.5;
        let duration = reduced_secs(channel.duration_secs);
        channel.retarget(channel.target_progress, active, duration);
    }
}

/// Sanitizes an optional ink-field alpha: the snapshotted token when the
/// host set no override, the clamped override alpha otherwise (non-finite
/// overrides fall back to the token), mirroring
/// `Md3StateLayerFade::effective_hover_focus_alphas`.
fn ink_alpha(override_color: Option<Color>, fallback: f32) -> f32 {
    override_color.map_or(fallback, |color| {
        let alpha = color.to_srgba().alpha;
        fraction_or(alpha, fallback)
    })
}

/// Replaces `color`'s alpha with `alpha`, keeping its RGB values.
fn with_alpha(color: Color, alpha: f32) -> Color {
    let srgb = color.to_srgba();
    Color::Srgba(Srgba::new(srgb.red, srgb.green, srgb.blue, alpha))
}

/// Composes `layers` (bottom to top) at `progresses` source-over.
fn compose_layers(layers: &[(Color, f32); 3], progresses: &[f32; 3]) -> Color {
    let mut premultiplied = [0.0_f32; 3];
    let mut remaining = 1.0_f32;
    for index in (0..3).rev() {
        let (color, settled_alpha) = layers[index];
        let alpha = progress_component(progresses[index]) * settled_alpha.clamp(0.0, 1.0);
        if alpha.is_finite() && alpha > 0.0 {
            let srgb = color.to_srgba();
            premultiplied[0] = (srgb.red * alpha).mul_add(remaining, premultiplied[0]);
            premultiplied[1] = (srgb.green * alpha).mul_add(remaining, premultiplied[1]);
            premultiplied[2] = (srgb.blue * alpha).mul_add(remaining, premultiplied[2]);
            remaining *= 1.0 - alpha;
        }
    }
    let alpha = 1.0 - remaining;
    if alpha <= f32::EPSILON {
        return Color::Srgba(Srgba::NONE);
    }
    Color::Srgba(Srgba::new(
        (premultiplied[0] / alpha).clamp(0.0, 1.0),
        (premultiplied[1] / alpha).clamp(0.0, 1.0),
        (premultiplied[2] / alpha).clamp(0.0, 1.0),
        alpha,
    ))
}

/// Sanitizes a channel progress read from public fields.
const fn progress_component(progress: f32) -> f32 {
    fraction_or(progress, 0.0)
}

/// Caps the number of simultaneous splash entities on one surface.
///
/// Flutter keeps every splash in the `_splashes` set until it finishes
/// (`ink_well.dart:847,1207-1208`), so rapid re-presses paint overlapping
/// ripples. The Bevy port spawns one splash child entity per extra press
/// (see [`Md3SplashChild`]); this component bounds that fan-out.
///
/// The surface's own splash counts as the first; presses at the cap restart
/// the surface splash as before. `0` disables child splashes entirely.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3MaxSplashes(pub u32);

impl Md3MaxSplashes {
    /// Builder default attached by the plain-surface builders: the surface
    /// splash plus up to three overlapping child splashes (Flutter is
    /// unbounded; the cap only bounds entity fan-out on pathological
    /// press spam). Hosts override it by inserting their own component.
    pub const DEFAULT: Self = Self(4);

    /// Creates a cap of `cap` simultaneous splashes (`0` disables).
    #[must_use]
    pub const fn new(cap: u32) -> Self {
        Self(cap)
    }

    /// Returns the cap, counting the surface's own splash.
    #[must_use]
    pub const fn cap(self) -> u32 {
        self.0
    }
}

impl Default for Md3MaxSplashes {
    /// [`Self::DEFAULT`].
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Marker on a splash child entity spawned for an overlapping press.
///
/// The child carries its own `Md3RippleState` (splash-only: transparent
/// base, zero state layer) and material, lives as an absolutely positioned
/// fill child of the pressed surface, and is despawned by
/// [`cleanup_md3_splash_children_system`] once its ripple settles idle.
///
/// Hosts observe splashes through the parent surface, not the child
/// entities, and should not insert this marker manually (the cleanup
/// system owns marked entities' lifetimes). It is public only because the
/// ripple observers' query signatures name it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SplashChild;

/// Despawns finished splash child entities.
///
/// A [`Md3SplashChild`] is spawned mid-ripple (`Expanding`), so it only
/// returns to `Idle` when its splash has fully faded (confirmed `375 ms`
/// or cancelled `75 ms`, sparkle `617 ms`); the next run removes it.
/// Registered by `Md3CorePlugin` after the ripple update system.
pub fn cleanup_md3_splash_children_system(
    mut commands: Commands,
    children: Query<(Entity, &super::ripple::Md3RippleState), With<Md3SplashChild>>,
) {
    for (entity, ripple) in &children {
        if ripple.phase == Md3RipplePhase::Idle {
            commands.entity(entity).despawn();
        }
    }
}

/// Builds the splash-only [`super::ripple::Md3RippleState`] for a child
/// spawned by the press observer, pressed at `origin`.
///
/// The base is transparent and the state layer zeroed after
/// [`Md3RippleState::press`](super::ripple::Md3RippleState::press): the child
/// quad must paint *only* its splash disc over the parent surface (whose own
/// state layer/highlights are already painted), never a second base or wash.
pub(crate) fn splash_child_state(
    parent: &super::ripple::Md3RippleState,
    origin: bevy::math::Vec2,
) -> super::ripple::Md3RippleState {
    let mut child = super::ripple::Md3RippleState {
        base_token: parent.base_token,
        base_alpha: 0.0,
        state_layer_token: parent.state_layer_token,
        state_alpha: 0.0,
        corner_radii_px: parent.corner_radii_px,
        ..super::ripple::Md3RippleState::default()
    };
    child.press(origin);
    child.state_alpha = 0.0;
    child
}

#[cfg(test)]
mod tests {
    use super::{Md3HighlightChannel, Md3StackedHighlights, compose_layers, splash_child_state};
    use crate::effects::ripple::{Md3RipplePhase, Md3RippleState};
    use crate::foundations::color::SemanticToken;
    use crate::foundations::theme::{Md3Theme, ThemeMode};
    use bevy::color::{Color, Srgba};
    use bevy::math::Vec2;

    fn light_theme() -> Md3Theme {
        Md3Theme::default().with_mode(ThemeMode::Light)
    }

    fn alpha_of(color: Color) -> f32 {
        color.to_srgba().alpha
    }

    #[test]
    fn pressed_fade_out_and_hover_fade_in_run_as_independent_controllers() {
        // Flutter crossfade (ink_well.dart:994-1000, ink_highlight.dart):
        // pressed reverses over 200 ms while hover keeps its own settled
        // controller. Composed alpha at the midpoint is the source-over
        // stack 1-(1-0.04)*(1-0.40*0.5) = 0.232, never the single-layer
        // 0.10 -> 0.04 blend (0.07 at the midpoint).
        let theme = light_theme();
        let mut stacked = Md3StackedHighlights::plain();
        // Hover settles at 0.04 over ThemeData.hoverColor black.
        stacked.advance(true, false, false, false, 0.05, false);
        assert!((alpha_of(stacked.composed(Some(&theme), Color::BLACK)) - 0.04).abs() < 1e-6);
        // Press: pressed grey fades in over 200 ms, hover stays settled.
        stacked.advance(true, false, true, false, 0.2, false);
        let pressed_alpha = alpha_of(stacked.composed(Some(&theme), Color::BLACK));
        assert!(
            (pressed_alpha - 0.96_f32.mul_add(-0.6, 1.0)).abs() < 1e-6,
            "hover+pressed stack {pressed_alpha}"
        );
        // Release: halfway through the pressed fade-out the stack is
        // hover 0.04 under pressed grey at half progress (0.20).
        stacked.advance(true, false, false, false, 0.1, false);
        let mid = alpha_of(stacked.composed(Some(&theme), Color::BLACK));
        assert!((mid - 0.232).abs() < 1e-6, "crossfade midpoint {mid}");
        assert!(mid > 0.15, "not the single-scalar blend: {mid}");
        // The pressed channel needed the full 200 ms (fresh fade-out), the
        // hover channel never restarted.
        assert!(!stacked.pressed.is_settled());
        assert!(stacked.hover.is_settled());
        stacked.advance(true, false, false, false, 0.1, false);
        assert!(stacked.is_settled());
        assert!(
            (alpha_of(stacked.composed(Some(&theme), Color::BLACK)) - 0.04).abs() < 1e-6,
            "settles back to hover alone"
        );
    }

    #[test]
    fn disabled_suppresses_every_layer() {
        let theme = light_theme();
        let mut stacked = Md3StackedHighlights::plain();
        stacked.advance(true, true, true, false, 0.5, false);
        assert!(stacked.hover.progress() > 0.0 && stacked.pressed.progress() > 0.0);
        stacked.advance(true, true, true, true, 0.5, false);
        assert_eq!(stacked.hover.progress(), 0.0);
        assert_eq!(stacked.focus.progress(), 0.0);
        assert_eq!(stacked.pressed.progress(), 0.0);
        assert_eq!(
            alpha_of(stacked.composed(Some(&theme), Color::BLACK)),
            0.0,
            "disabled paints no highlight (ink_well.dart:1048)"
        );
    }

    #[test]
    fn plain_pressed_uses_the_theme_highlight_grey() {
        // Light ThemeData.highlightColor = 0x66BCBCBC (theme_data.dart:501):
        // pressed-only stack is that grey at alpha 0x66/255 = 0.4.
        let theme = light_theme();
        let mut stacked = Md3StackedHighlights::plain();
        stacked.advance(false, false, true, false, 0.2, false);
        let composed = stacked.composed(Some(&theme), Color::WHITE).to_srgba();
        assert!(
            (composed.alpha - 102.0 / 255.0).abs() < 1e-6,
            "{composed:?}"
        );
        let grey = 188.0 / 255.0;
        assert!((composed.red - grey).abs() < 1e-6, "{composed:?}");
        assert!((composed.green - grey).abs() < 1e-6);
        assert!((composed.blue - grey).abs() < 1e-6);

        // A host highlightColor override wins verbatim (RGB and alpha).
        let custom =
            light_theme().with_highlight_color(Some(Color::Srgba(Srgba::new(1.0, 0.0, 0.0, 0.5))));
        let composed = stacked.composed(Some(&custom), Color::WHITE).to_srgba();
        assert!((composed.alpha - 0.5).abs() < 1e-6, "{composed:?}");
        assert!((composed.red - 1.0).abs() < 1e-6, "{composed:?}");
        assert!(composed.green.abs() < 1e-6 && composed.blue.abs() < 1e-6);
    }

    #[test]
    fn m3_mode_stacks_on_role_tokens_over_the_state_layer_colour() {
        // M3 tokens (foundations/state_layer.rs): hover 0.08, pressed 0.10
        // in the on* role colour; stack = 1-(1-0.08)*(1-0.10) = 0.172.
        let theme = light_theme();
        let mut stacked = Md3StackedHighlights::default();
        assert!(!stacked.plain_ink_well);
        stacked.advance(true, false, true, false, 0.25, false);
        let composed = stacked
            .composed(Some(&theme), Color::Srgba(Srgba::new(1.0, 0.0, 0.0, 1.0)))
            .to_srgba();
        assert!((composed.alpha - 0.172).abs() < 1e-6, "{composed:?}");
        assert!(
            (composed.red - 1.0).abs() < 1e-6,
            "every layer paints the on* role"
        );
        assert!(composed.green.abs() < 1e-6 && composed.blue.abs() < 1e-6);
    }

    #[test]
    fn m3_mode_stacks_at_per_surface_alphas_with_sanitized_builders() {
        // Toggle-button cells (toggle_buttons.dart:958-980): hover 0.04,
        // focus 0.12, pressed 0.16 over the per-selection tint. Hovered +
        // pressed stacks to 1 - (1-0.04)*(1-0.16) = 0.1936, never the
        // single-layer 0.16 (re-audit A02).
        let theme = light_theme();
        let mut stacked = Md3StackedHighlights::default()
            .with_hover_alpha(0.04)
            .with_focus_alpha(0.12)
            .with_pressed_alpha(0.16);
        stacked.advance(true, false, true, false, 0.25, false);
        let composed = stacked
            .composed(Some(&theme), Color::Srgba(Srgba::new(1.0, 0.0, 0.0, 1.0)))
            .to_srgba();
        assert!((composed.alpha - 0.1936).abs() < 1e-6, "{composed:?}");
        // Hovered + focused alone stacks 0.04 under 0.12: 0.1552.
        let mut hover_focus = Md3StackedHighlights::default()
            .with_hover_alpha(0.04)
            .with_focus_alpha(0.12)
            .with_pressed_alpha(0.16);
        hover_focus.advance(true, true, false, false, 0.25, false);
        let composed = hover_focus
            .composed(Some(&theme), Color::Srgba(Srgba::new(1.0, 0.0, 0.0, 1.0)))
            .to_srgba();
        assert!((composed.alpha - 0.1552).abs() < 1e-6, "{composed:?}");

        // Builders sanitize like `Md3StateLayerFade`'s: clamp finite
        // values, fall back to the M3 tokens for non-finite ones.
        let sanitized = Md3StackedHighlights::default()
            .with_hover_alpha(2.0)
            .with_focus_alpha(f32::NAN)
            .with_pressed_alpha(-1.0);
        assert_eq!(sanitized.hover_alpha, 1.0);
        assert_eq!(sanitized.focus_alpha.to_bits(), 0.10f32.to_bits());
        assert_eq!(sanitized.pressed_alpha, 0.0);
        assert_eq!(sanitized.tint, None);
        let tinted = sanitized.with_tint(Color::Srgba(Srgba::new(0.2, 0.4, 0.6, 0.5)));
        assert_eq!(
            tinted.tint,
            Some(Color::Srgba(Srgba::new(0.2, 0.4, 0.6, 0.5)))
        );
    }

    #[test]
    fn m3_layers_resolve_per_channel_tints_and_tokens() {
        use crate::foundations::color::SemanticToken;

        // The outlined-icon-button row: hover/focus wash in
        // `onSurfaceVariant`, pressed in `onSurface`
        // (`icon_button.dart:1498-1520`); each layer settles at its token
        // alpha with its own RGB (Flutter resolves every highlight colour
        // from its single state, `ink_well.dart:1352-1372`).
        let theme = light_theme();
        let scheme = theme.color_scheme();
        let stacked = Md3StackedHighlights::default()
            .with_hover_token(SemanticToken::OnSurfaceVariant)
            .with_focus_token(SemanticToken::OnSurfaceVariant)
            .with_pressed_token(SemanticToken::OnSurface)
            .with_focus_alpha(0.08);
        let layers = stacked.layers(Some(&theme), Color::BLACK);
        let rgb = |color: Color| {
            let srgb = color.to_srgba();
            (srgb.red, srgb.green, srgb.blue)
        };
        assert_eq!(
            rgb(layers[0].0),
            rgb(scheme.color(SemanticToken::OnSurfaceVariant))
        );
        assert_eq!(layers[0].1, 0.08, "hover settles at the 0.08 token");
        assert_eq!(
            rgb(layers[1].0),
            rgb(scheme.color(SemanticToken::OnSurfaceVariant))
        );
        assert_eq!(
            layers[1].1, 0.08,
            "outlined focus settles at 0.08, not 0.10"
        );
        assert_eq!(
            rgb(layers[2].0),
            rgb(scheme.color(SemanticToken::OnSurface))
        );
        assert_eq!(layers[2].1, 0.10, "pressed settles at the 0.10 token");

        // Hovered alone therefore composes to the hover role at 0.08; the
        // fallback colour never leaks into a token-carrying layer.
        let mut hovered = stacked;
        hovered.advance(true, false, false, false, 0.25, false);
        let composed = hovered.composed(Some(&theme), Color::BLACK).to_srgba();
        assert!((composed.alpha - 0.08).abs() < 1e-6, "{composed:?}");
        let want = rgb(scheme.color(SemanticToken::OnSurfaceVariant));
        assert!(
            (composed.red - want.0).abs() < 1e-6
                && (composed.green - want.1).abs() < 1e-6
                && (composed.blue - want.2).abs() < 1e-6,
            "hovered-only wash is the hover role: {composed:?} vs {want:?}"
        );

        // Per-channel explicit tints beat the single tint, which beats
        // the tokens (the FAB `hoverColor`/`splashColor` row); the
        // settled alphas stay the tokens regardless of tint alpha.
        let hover_rgb = Color::Srgba(Srgba::new(1.0, 0.0, 0.0, 1.0));
        let single_rgb = Color::Srgba(Srgba::new(0.0, 1.0, 0.0, 0.5));
        let pressed_rgb = Color::Srgba(Srgba::new(0.0, 0.0, 1.0, 1.0));
        let tinted = Md3StackedHighlights::default()
            .with_hover_token(SemanticToken::OnSurfaceVariant)
            .with_pressed_token(SemanticToken::OnSurface)
            .with_tint(single_rgb)
            .with_hover_tint(hover_rgb)
            .with_pressed_tint(pressed_rgb);
        let layers = tinted.layers(Some(&theme), Color::BLACK);
        assert_eq!(rgb(layers[0].0), (1.0, 0.0, 0.0), "hover tint wins");
        assert_eq!(
            rgb(layers[1].0),
            (0.0, 1.0, 0.0),
            "single tint beats tokens"
        );
        assert_eq!(rgb(layers[2].0), (0.0, 0.0, 1.0), "pressed tint wins");
        assert_eq!(
            layers[1].1, 0.10,
            "tint alpha does not move the settled alpha"
        );
        assert_eq!(tinted.hover_token, Some(SemanticToken::OnSurfaceVariant));
        assert_eq!(tinted.focus_tint, None);
    }

    #[test]
    fn m3_plain_pressed_highlight_uses_the_theme_highlight_grey() {
        // A FAB's InkWell passes no `highlightColor`, so its pressed
        // layer is `ThemeData.highlightColor` verbatim (light
        // `0x66BCBCBC`, dark `0x40CCCCCC`) even in M3 mode, while hover
        // keeps the surface's own token/tint row.
        let stacked = Md3StackedHighlights::default()
            .with_pressed_plain_highlight(true)
            .with_pressed_token(SemanticToken::OnSurface)
            .with_pressed_tint(Color::Srgba(Srgba::new(0.0, 0.0, 1.0, 1.0)))
            .with_splash_token(SemanticToken::OnPrimaryContainer);
        assert_eq!(
            stacked.splash_token,
            Some(SemanticToken::OnPrimaryContainer)
        );
        assert_eq!(stacked.splash_tint, None);

        let light = light_theme();
        let layers = stacked.layers(Some(&light), Color::BLACK);
        let grey = layers[2].0.to_srgba();
        let bc = 188.0_f32 / 255.0;
        assert!(
            (grey.red - bc).abs() < 1e-6
                && (grey.green - bc).abs() < 1e-6
                && (grey.blue - bc).abs() < 1e-6,
            "light pressed highlight is the 0xBC grey, tint/token ignored: {grey:?}"
        );
        assert!(
            (layers[2].1 - 102.0_f32 / 255.0).abs() < 1e-6,
            "light highlight alpha is 0x66/255, not the 0.10 token: {}",
            layers[2].1
        );

        // A brightness switch re-resolves the grey (and its alpha) from
        // the effective theme instead of keeping the light snapshot.
        let dark = Md3Theme::default().with_mode(ThemeMode::Dark);
        let layers = stacked.layers(Some(&dark), Color::BLACK);
        let grey = layers[2].0.to_srgba();
        let cc = 204.0_f32 / 255.0;
        assert!(
            (grey.red - cc).abs() < 1e-6 && (layers[2].1 - 64.0_f32 / 255.0).abs() < 1e-6,
            "dark pressed highlight is the 0xCC grey at 0x40/255: {grey:?} @{}",
            layers[2].1
        );
    }

    #[test]
    fn interrupted_hover_fade_reverses_over_the_remaining_fraction() {
        // AnimationController scaling (animation_controller.dart:661-666):
        // leaving halfway through the 50 ms hover fade-in settles back in
        // 25 ms, not a fresh 50 ms.
        let mut stacked = Md3StackedHighlights::plain();
        stacked.advance(true, false, false, false, 0.025, false);
        assert!((stacked.hover.progress() - 0.5).abs() < 1e-6);
        stacked.advance(false, false, false, false, 0.0125, false);
        assert!(
            (stacked.hover.progress() - 0.25).abs() < 1e-6,
            "halfway back: {}",
            stacked.hover.progress()
        );
        assert!(
            (stacked.hover.duration_secs - 0.025).abs() < 1e-6,
            "reversal duration {}",
            stacked.hover.duration_secs
        );
        stacked.advance(false, false, false, false, 0.0125, false);
        assert!(stacked.hover.is_settled());
        assert_eq!(stacked.hover.progress(), 0.0);
    }

    #[test]
    fn reduced_motion_collapses_new_fades_to_five_percent() {
        let mut stacked = Md3StackedHighlights::plain();
        stacked.advance(false, false, true, false, 0.01, true);
        assert!(
            (stacked.pressed.progress() - 1.0).abs() < 1e-6,
            "200 ms at 5 % settles in 10 ms: {}",
            stacked.pressed.progress()
        );
        stacked.advance(true, false, false, false, 0.0025, true);
        assert!(
            (stacked.hover.progress() - 1.0).abs() < 1e-6,
            "50 ms at 5 % settles in 2.5 ms: {}",
            stacked.hover.progress()
        );
    }

    #[test]
    fn channel_settled_and_retarget_defaults_are_sanitized() {
        let mut channel = Md3HighlightChannel::default();
        assert_eq!(channel.progress(), 0.0);
        assert!(channel.is_settled());
        channel.retarget(f32::NAN, true, f32::NAN);
        assert_eq!(channel.duration_secs, 0.0, "non-finite duration snaps");
        assert_eq!(channel.progress(), 1.0);
        assert_eq!(Md3HighlightChannel::settled(true).progress(), 1.0);
        assert_eq!(Md3HighlightChannel::settled(false).progress(), 0.0);
    }

    #[test]
    fn compose_layers_is_source_over_over_transparency() {
        // Two half-alpha layers, red below blue: alpha 0.75, and the top
        // layer attenuates the bottom one (blue over red).
        let red = Color::Srgba(Srgba::new(1.0, 0.0, 0.0, 0.5));
        let blue = Color::Srgba(Srgba::new(0.0, 0.0, 1.0, 0.5));
        let clear = Color::Srgba(Srgba::NONE);
        let composed =
            compose_layers(&[(red, 0.5), (blue, 0.5), (clear, 0.0)], &[1.0, 1.0, 1.0]).to_srgba();
        assert!((composed.alpha - 0.75).abs() < 1e-6, "{composed:?}");
        // Premultiplied: blue 0.5 + red 0.5*0.5 = 0.25 over alpha 0.75.
        assert!(
            ((composed.blue - (0.5 / 0.75)).abs() < 1e-6),
            "{composed:?}"
        );
        assert!(
            ((composed.red - (0.25 / 0.75)).abs() < 1e-6),
            "{composed:?}"
        );
        let empty = compose_layers(&[(clear, 0.0); 3], &[0.0, 0.0, 0.0]).to_srgba();
        assert_eq!(empty.alpha, 0.0);
    }

    #[test]
    fn splash_child_state_is_splash_only_and_pressed_at_the_origin() {
        let parent = Md3RippleState::new(SemanticToken::Primary)
            .with_state_layer(SemanticToken::OnPrimary)
            .with_corner_radii_array([19.0, 0.0, 0.0, 19.0]);
        let child = splash_child_state(&parent, Vec2::new(0.25, 0.75));
        assert_eq!(child.base_alpha, 0.0, "no second base paint");
        assert_eq!(child.state_alpha, 0.0, "no second state wash");
        assert_eq!(child.base_token, SemanticToken::Primary);
        assert_eq!(child.state_layer_token, SemanticToken::OnPrimary);
        assert_eq!(child.corner_radii_px, parent.corner_radii_px);
        assert_eq!(child.ripple_origin, Vec2::new(0.25, 0.75));
        assert_eq!(child.phase, Md3RipplePhase::Expanding);
    }

    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture app must build; failure is a test failure"
    )]
    fn stacked_app() -> bevy::prelude::App {
        use super::cleanup_md3_splash_children_system;
        use crate::effects::ripple::{
            attach_md3_ripple_materials_system, on_md3_ripple_pressed, on_md3_ripple_released,
            update_md3_ripple_materials_system, wake_md3_ripples_system,
        };
        use bevy::asset::Assets;
        use bevy::ecs::schedule::IntoScheduleConfigs;
        use bevy::prelude::{App, MinimalPlugins, Update};
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<Assets<crate::effects::Md3RippleMaterial>>();
        app.init_resource::<crate::effects::ripple::Md3RippleMaterialSelfWrites>();
        app.insert_resource(light_theme());
        app.add_observer(on_md3_ripple_pressed)
            .add_observer(on_md3_ripple_released);
        app.add_systems(
            Update,
            (
                attach_md3_ripple_materials_system,
                wake_md3_ripples_system,
                update_md3_ripple_materials_system,
                cleanup_md3_splash_children_system,
            )
                .chain(),
        );
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        app.update();
        app
    }

    fn tick_stacked_app(app: &mut bevy::prelude::App, secs: f32) {
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;

        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            secs,
        )));
        app.update();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entity must carry the material; failure is a test failure"
    )]
    fn stacked_plain_entity_composes_into_state_alpha_and_material() {
        use crate::core::interaction::Md3InteractionState;
        use crate::effects::state_layer::Md3StateLayerFade;
        use crate::effects::{Md3RippleMaterial, Md3StackedHighlights};
        use bevy::asset::Assets;
        use bevy::prelude::*;
        use bevy::ui::Pressed;
        use bevy::ui_render::prelude::MaterialNode;

        // Plain InkWell surface with both the legacy single fade and the
        // stacked highlights attached (as the builders spawn them): the
        // stacked composition wins. Hover settled (0.04 black) under the
        // pressed highlight grey at full progress (0x66BCBCBC, alpha 0.4)
        // composes source-over to 1 - 0.96*0.6 = 0.424 at grey RGB —
        // Flutter's two-highlight paint (ink_well.dart:842-850), not the
        // single 0.10 pressed token.
        let mut app = stacked_app();
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                Md3StateLayerFade::default().with_plain_ink_well(true),
                Md3StackedHighlights::plain(),
                Md3InteractionState {
                    hovered: true,
                    pressed: true,
                    ..Md3InteractionState::default()
                },
            ))
            .id();
        app.world_mut().entity_mut(entity).insert(Pressed);
        tick_stacked_app(&mut app, 0.25);

        let state_alpha = app
            .world()
            .get::<Md3RippleState>(entity)
            .map_or(f32::NAN, |state| state.state_alpha);
        assert!(
            (state_alpha - 0.424).abs() < 1e-6,
            "composed state alpha {state_alpha}"
        );

        let handle = app
            .world()
            .get::<MaterialNode<Md3RippleMaterial>>(entity)
            .expect("stacked entity carries the ripple material")
            .0
            .id();
        let material = app
            .world()
            .resource::<Assets<Md3RippleMaterial>>()
            .get(handle)
            .expect("fed material");
        assert!((material.state_alpha - 0.424).abs() < 1e-6);
        // Composed sRGB grey ≈ 0.70 -> linear ≈ 0.44 on every channel:
        // the highlight grey, not the onSurface role colour (near black).
        assert!(
            (material.state_layer_color.red - 0.44).abs() < 0.06,
            "composed grey red {}",
            material.state_layer_color.red
        );
        assert!((material.state_layer_color.green - material.state_layer_color.red).abs() < 1e-6);
        assert!((material.state_layer_color.blue - material.state_layer_color.red).abs() < 1e-6);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entity must exist; failure is a test failure"
    )]
    fn plain_press_snapshots_the_transitional_splash_ink() {
        use crate::effects::Md3StackedHighlights;
        use crate::effects::ripple::Md3RippleSplashAlpha;
        use crate::effects::state_layer::Md3StateLayerFade;
        use crate::foundations::theme_transition::Md3TransitionalTheme;
        use bevy::prelude::*;
        use bevy::ui::Pressed;

        // WP-26-11/MAT-03: a plain-InkWell press snapshots the
        // *blended* splash ink (alpha 0.33 mid-blend) instead of
        // snapping to the installed light target (0x66C8C8C8 →
        // alpha 0.4, `theme_data.dart:502`).
        let mut app = stacked_app();
        let blended_splash = Color::srgba(0.2, 0.4, 0.6, 0.33);
        let mid = light_theme().with_splash_color(Some(blended_splash));
        assert!((mid.ink_colors().splash.to_srgba().alpha - 0.33).abs() < 1e-6);
        app.insert_resource(Md3TransitionalTheme::new(mid));

        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                Md3StateLayerFade::default().with_plain_ink_well(true),
                Md3StackedHighlights::plain(),
            ))
            .id();
        app.world_mut().entity_mut(entity).insert(Pressed);
        tick_stacked_app(&mut app, 0.0);

        let snapshot = app
            .world()
            .get::<Md3RippleSplashAlpha>(entity)
            .expect("press snapshots the splash strength")
            .0;
        assert!(
            (snapshot - 0.33).abs() < 1e-6,
            "expected blended splash alpha 0.33, got {snapshot}"
        );
        let light_default = light_theme().ink_colors().splash.to_srgba().alpha;
        assert!((light_default - snapshot).abs() > 0.01);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    fn overlapping_presses_paint_two_splashes_and_cleanup_removes_the_child() {
        use crate::effects::state_layer::Md3StateLayerFade;
        use crate::effects::{Md3MaxSplashes, Md3StackedHighlights};
        use bevy::prelude::*;
        use bevy::ui::Pressed;

        // Flutter `_splashes` (ink_well.dart:847,1207-1208): a second press
        // while the first splash is still fading spawns its own splash
        // instead of restarting the first. The first splash keeps fading
        // out on the surface; the child splash expands independently and
        // confirms with the surface on release.
        let mut app = stacked_app();
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                Md3RippleState::new(SemanticToken::OnSurface),
                Md3StateLayerFade::default().with_plain_ink_well(true),
                Md3StackedHighlights::plain(),
                Md3MaxSplashes::new(2),
            ))
            .id();
        let splash_children = |app: &mut App| -> Vec<Md3RipplePhase> {
            let mut query = app
                .world_mut()
                .query::<(&super::Md3SplashChild, &Md3RippleState)>();
            query
                .iter(app.world())
                .map(|(_marker, state)| state.phase)
                .collect()
        };

        app.world_mut().entity_mut(entity).insert(Pressed);
        tick_stacked_app(&mut app, 0.016);
        app.world_mut().entity_mut(entity).remove::<Pressed>();
        tick_stacked_app(&mut app, 0.016);
        let main_phase = app
            .world()
            .get::<Md3RippleState>(entity)
            .map_or(Md3RipplePhase::Idle, |state| state.phase);
        assert_eq!(main_phase, Md3RipplePhase::FadingOutConfirmed);

        // Second press 16 ms into the first splash's fade-out (< 200 ms).
        app.world_mut().entity_mut(entity).insert(Pressed);
        tick_stacked_app(&mut app, 0.016);
        let children = splash_children(&mut app);
        assert_eq!(children.len(), 1, "second press spawns one splash child");
        assert_eq!(children[0], Md3RipplePhase::Expanding);
        let main_phase = app
            .world()
            .get::<Md3RippleState>(entity)
            .map_or(Md3RipplePhase::Idle, |state| state.phase);
        assert_eq!(
            main_phase,
            Md3RipplePhase::FadingOutConfirmed,
            "the first splash is not restarted by the second press"
        );

        // Release confirms the child splash together with the surface.
        app.world_mut().entity_mut(entity).remove::<Pressed>();
        tick_stacked_app(&mut app, 0.016);
        let children = splash_children(&mut app);
        assert_eq!(children.len(), 1);
        assert_eq!(children[0], Md3RipplePhase::FadingOutConfirmed);

        // Past both 375 ms confirmed fade-outs the child is despawned
        // (two frames: Bevy's Time clamps a single delta to 250 ms).
        tick_stacked_app(&mut app, 0.25);
        tick_stacked_app(&mut app, 0.25);
        assert!(
            splash_children(&mut app).is_empty(),
            "finished splash children are cleaned up"
        );
    }
}

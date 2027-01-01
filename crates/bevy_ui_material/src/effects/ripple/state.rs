//! Ripple constants, phase/factory types, and the ripple state machine.

use crate::foundations::color::SemanticToken;
use crate::foundations::state_layer::{
    DRAGGED_OPACITY, FOCUS_OPACITY, HOVER_OPACITY, PRESSED_OPACITY,
};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::math::{Vec2, Vec4};
use bevy_ui_foundation::numeric::{finite_or, fraction_or};

/// Radius-growth duration after a press is *confirmed*, in seconds
/// (`225 ms`, `Curves.ease` in `material/ink_ripple.dart:21`).
///
/// `confirm()` swaps the radius controller's duration to this value and
/// calls `forward()` (`ink_ripple.dart:199-201`).
///
/// So the controller value — and with it the eased radius — completes
/// over the *remaining* fraction (`animation_controller.dart:660-666`):
/// the value advances at `1 / 225 ms` until it reaches `1.0`.
///
/// It is not the held-press duration: see
/// [`RIPPLE_UNCONFIRMED_RADIUS_SECS`].
pub const RIPPLE_RADIUS_SECS: f32 = 0.225;

/// Radius-growth duration of an *unconfirmed* (still held) press, in
/// seconds.
///
/// This is the `1 s` `_kUnconfirmedRippleDuration` from
/// `ink_ripple.dart:19`, applied at `ink_ripple.dart:152`: the radius
/// controller starts on this duration and crawls through `Curves.ease`
/// for a full second while the pointer stays down.
///
/// Only `confirm()` accelerates it to [`RIPPLE_RADIUS_SECS`]. Growing a
/// held ripple over `225 ms` instead made the Bevy wavefront reach the
/// held park ~4.4x sooner than Flutter's (radius at `50 %` of target:
/// `~66 ms` vs Flutter's `~196 ms`).
pub const RIPPLE_UNCONFIRMED_RADIUS_SECS: f32 = 1.0;

/// Initial radius of the Flutter radius tween as a fraction of its target.
///
/// This is `0.30` (`ink_ripple.dart:155-158`:
/// `Tween(begin: _targetRadius * 0.30, end: _targetRadius + 5.0)` chained
/// through `Curves.ease`): the splash appears at `30 %` of its final
/// diameter the instant the press lands and eases the remaining `70 %`
/// out.
///
/// The tween fraction maps onto the held park as `0.30 + 0.70 * eased`
/// on the CPU; the shader inverts that mapping to evaluate Flutter's
/// exact pixel radius (`0.30 * target -> target + 5`, see
/// [`RIPPLE_FINAL_RADIUS_OVERSHOOT_PX`] and the `InkRipple` branch of
/// `md_ripple.wgsl`).
pub const RIPPLE_INITIAL_RADIUS_FRACTION: f32 = 0.30;

/// Logical-pixel overshoot of Flutter's final ink radius past its target
/// radius.
///
/// This is the `+ 5.0` in `ink_ripple.dart:158` (`end: _targetRadius +
/// 5.0`), where the target is the half-diagonal (`_getTargetRadius`,
/// `ink_ripple.dart:43-53`).
///
/// Flutter measures both in logical pixels and lets the canvas scale them
/// by the device pixel ratio; the WGSL shader therefore receives this
/// logical value multiplied by its `scale_factor` uniform (see
/// [`physical_final_radius_overshoot_px`]), because its `size` is already
/// in physical pixels. Keep the shader's `5.0` in sync with this constant
/// (WGSL cannot import it).
pub const RIPPLE_FINAL_RADIUS_OVERSHOOT_PX: f32 = 5.0;

/// Sanitised physical-pixel scale factor of a ripple paint node.
///
/// `ComputedNode` reports physical pixels for its size and stores the
/// reciprocal of the window scale as `inverse_scale_factor`, so the
/// physical-per-logical factor the shader runs in is `1.0 /
/// inverse_scale_factor`. A non-finite or non-positive inverse (for
/// example before the first layout pass) falls back to `1.0`, matching the
/// spawn-time logical geometry.
#[must_use]
pub const fn ripple_scale_factor(inverse_scale_factor: f32) -> f32 {
    if inverse_scale_factor.is_finite() && inverse_scale_factor > 0.0 {
        1.0 / inverse_scale_factor
    } else {
        1.0
    }
}

/// Converts logical-pixel corner radii to the physical pixels the ripple
/// shader's `size` uses.
///
/// [`Md3RippleState::corner_radii_px`] stores Flutter-style logical radii
/// (the half-diagonal target radius itself is also logical,
/// `ink_ripple.dart:43-53`); at a window scale of `2.0` the shader compares
/// them against a physical-pixel box, so each radius is multiplied by
/// [`ripple_scale_factor`] (`radii / inverse_scale_factor`) before it
/// reaches the material.
#[must_use]
pub const fn physical_corner_radii(logical_radii: Vec4, inverse_scale_factor: f32) -> Vec4 {
    let scale_factor = ripple_scale_factor(inverse_scale_factor);
    let [x, y, z, w] = logical_radii.to_array();
    Vec4::new(
        x * scale_factor,
        y * scale_factor,
        z * scale_factor,
        w * scale_factor,
    )
}

/// Physical-pixel equivalent of Flutter's final-radius overshoot.
///
/// ([`RIPPLE_FINAL_RADIUS_OVERSHOOT_PX`], `ink_ripple.dart:158`): the
/// logical `5.0` scaled by [`ripple_scale_factor`], exactly as the shader
/// evaluates `target_radius + 5.0 * material.scale_factor` against its
/// physical-pixel target radius.
#[must_use]
pub const fn physical_final_radius_overshoot_px(inverse_scale_factor: f32) -> f32 {
    RIPPLE_FINAL_RADIUS_OVERSHOOT_PX * ripple_scale_factor(inverse_scale_factor)
}

/// Fade-in duration of a press in seconds (`75 ms` in `ink_ripple.dart`),
/// overlapping the radius growth.
pub const RIPPLE_FADE_IN_SECS: f32 = 0.075;

/// Fade-out duration after a *confirmed* press (release/click) in seconds
/// (`375 ms` in `ink_ripple.dart`).
pub const RIPPLE_FADE_OUT_CONFIRM_SECS: f32 = 0.375;

/// Fade-out duration after a *cancelled* press (pointer moved out or past the
/// tap slop while held) in seconds (`75 ms` in `ink_ripple.dart`).
pub const RIPPLE_FADE_OUT_CANCEL_SECS: f32 = 0.075;

/// Shader radius progress a held ripple settles on.
///
/// The WGSL shader receives alpha as a separate uniform
/// (`ripple_alpha_progress`, fed from [`Md3RippleState::ripple_alpha`]),
/// so this value only parks the *radius*: holding at `0.5` keeps the
/// wavefront on screen indefinitely at full alpha.
///
/// During a confirmed or cancelled fade-out the radius uniform likewise
/// never passes the park. It completes to `0.5` (over the remaining
/// `225 ms` fraction after a confirm, or along the `1 s` crawl after a
/// cancel) and stays there while the alpha uniform drains.
///
/// That matches Flutter, whose radius tween ends at `target + 5`
/// (`ink_ripple.dart:158`) and whose fade-out never touches the radius
/// controller duration again (`confirm()` only swaps it to `225 ms`
/// once, `ink_ripple.dart:199-201`).
///
/// The previous sweep of the radius uniform from the park to `1.0` over
/// the fade-out painted a disc up to ~2x Flutter's final radius during
/// the drain (modelled at `+58 %`..`+71 %` at `300 ms` after release for
/// a `100x40` button). Only the idle sentinel `1.0` sits past the park,
/// at alpha `0`.
///
/// The park is reached on Flutter's unconfirmed clock: the `1 s`
/// `Curves.ease` crawl from [`RIPPLE_INITIAL_RADIUS_FRACTION`]
/// (`ink_ripple.dart:19,152,157-158`).
///
/// Flutter's target radius is the half-diagonal
/// (`ink_ripple.dart:50-52`), so `0.5` here is Flutter's final radius
/// from the (justified) box centre; the shader inverts the park mapping
/// to recover the exact pixel radius.
pub const RIPPLE_HELD_PROGRESS: f32 = 0.5;

/// `Curves.ease` control points (`cubic-bezier(0.25, 0.1, 0.25, 1.0)`) used
/// for the radius growth in `ink_ripple.dart` (both the `1 s` unconfirmed
/// crawl and the `225 ms` confirmed completion).
pub const RIPPLE_EASE_CURVE: [f32; 4] = crate::foundations::motion::EASE;

/// Fraction of the confirmed fade-out controller during which the alpha
/// stays full (`225 / 375`, `ink_ripple.dart:26` › `_kFadeOutIntervalStart`).
///
/// Applied by the `Interval(0.6, 1.0)` tween at `ink_ripple.dart:193-195`:
/// the `375 ms` fade-out only drains over its last `150 ms`.
pub const RIPPLE_FADE_OUT_INTERVAL_START: f32 = 225.0 / 375.0;

/// Total `InkSparkle` animation duration in seconds (`617 ms`,
/// `ink_sparkle.dart:181` › `_animationDuration`).
pub const SPARKLE_ANIMATION_SECS: f32 = 0.617;

/// `InkSparkle` target-radius multiplier (`2.3`, `ink_sparkle.dart:182`):
/// the shader's farthest-corner radius is scaled by this factor, so the
/// sparkle disc comfortably overfills the widget.
pub const SPARKLE_TARGET_RADIUS_MULTIPLIER: f32 = 2.3;

/// Fraction of the sparkle animation over which the radius grows
/// (`weight: 75` of `100`, `ink_sparkle.dart:134-137`); the remainder is a
/// constant fully-grown radius while the alpha drains.
///
/// The ramp curve is `Curves.fastOutSlowIn` (`cubic-bezier(0.4, 0.0, 0.2,
/// 1.0)`, the same curve as `HOVER_ELEVATION_EASING`).
pub const SPARKLE_RADIUS_RAMP_FRACTION: f32 = 0.75;

/// `Curves.fastOutSlowIn` control points (`cubic-bezier(0.4, 0.0, 0.2, 1.0)`)
/// driving the sparkle radius ramp (`ink_sparkle.dart:135`); single source:
/// [`FAST_OUT_SLOW_IN`](crate::foundations::motion::FAST_OUT_SLOW_IN).
pub const SPARKLE_FAST_OUT_SLOW_IN: [f32; 4] = crate::foundations::motion::FAST_OUT_SLOW_IN;

/// Fraction of the sparkle animation at which the wave alpha finishes
/// fading in (`weight: 13` of `100`, `ink_sparkle.dart:151-155`).
pub const SPARKLE_ALPHA_FADE_IN_END: f32 = 0.13;

/// Fraction of the sparkle animation at which the wave alpha starts
/// fading out (`(13 + 27) / 100`, `ink_sparkle.dart:151-155`).
pub const SPARKLE_ALPHA_FADE_OUT_START: f32 = 0.40;

/// Fraction of the sparkle animation at which the speckle alpha finishes
/// fading in (`13 / (13 + 27 + 50)`, `ink_sparkle.dart:157-161`; the
/// weights sum to `90`, so every segment is normalised by `90`).
pub const SPARKLE_NOISE_ALPHA_FADE_IN_END: f32 = 13.0 / 90.0;

/// Fraction at which the speckle alpha starts fading out
/// (`(13 + 27) / 90`, `ink_sparkle.dart:157-161`).
pub const SPARKLE_NOISE_ALPHA_FADE_OUT_START: f32 = 40.0 / 90.0;

/// Phase of the Flutter `InkRipple` state machine.
///
/// `Expanding` covers the overlapping fade-in (`75 ms`) and the
/// unconfirmed radius crawl (`1 s`, `Curves.ease`, from the `30 %`
/// initial radius). `Held` is the persisted, fully grown ripple an
/// unconfirmed (still pressed) splash parks on once the crawl completes.
///
/// The two `FadingOut*` phases drain the *alpha* over the confirmed
/// (`375 ms`, radius completing over the remaining `225 ms` fraction and
/// then resting at [`RIPPLE_HELD_PROGRESS`]) or cancelled (`75 ms`,
/// radius continuing along the `1 s` crawl) fade-out. Flutter never
/// sweeps the radius past its final `target + 5` during a fade-out.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3RipplePhase {
    /// No ripple; the shader progress rests at `1.0` (invisible).
    #[default]
    Idle,
    /// Press just landed: fading in while the radius eases out.
    Expanding,
    /// Radius fully grown and still held; the ripple persists unchanged.
    Held,
    /// Released/confirmed: fading out over `375 ms`.
    FadingOutConfirmed,
    /// Cancelled (moved out / past tap slop): fading out over `75 ms`.
    FadingOutCancelled,
}

impl Md3RipplePhase {
    /// Returns `true` for either fade-out phase.
    #[must_use]
    pub const fn is_fading_out(self) -> bool {
        matches!(self, Self::FadingOutConfirmed | Self::FadingOutCancelled)
    }
}

/// Which Flutter ink factory a surface uses (`splashFactory`).
///
/// Flutter's `ThemeData` picks the factory by platform
/// (`material/theme_data.dart:415-420`): Material 3 on Android (non-web)
/// defaults to [`Md3SplashFactory::InkSparkle`], every other platform to
/// [`Md3SplashFactory::InkRipple`]. Material 2 defaults to `InkSplash`,
/// which this crate does not model.
///
/// [`Md3SplashFactory::DEFAULT`] mirrors that rule, so desktop surfaces
/// keep the established `InkRipple` visuals while Android builds get the
/// M3 sparkle by default.
///
/// Flutter also ships `NoSplash.splashFactory` (no splash feature at all,
/// while the separate `InkHighlight` state layer still paints), modelled
/// here as [`Md3SplashFactory::NoSplash`].
///
/// Attach this component to a surface to override the default for that
/// surface only. Without it the ripple systems resolve the effective
/// theme's `splashFactory` field
/// ([`Md3Theme::splash_factory`](crate::foundations::theme::Md3Theme::splash_factory),
/// scope > transitional > global, WP-28-1/MAT-09) and finally
/// [`Md3SplashFactory::DEFAULT`].
///
/// It is a sibling component rather than a field of [`Md3RippleState`]
/// because several widget builders construct that state with exhaustive
/// struct literals.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SplashFactory {
    /// Flutter's `InkRipple.splashFactory` (`ink_ripple.dart:190`): a
    /// circular wavefront that fades in over `75 ms`, eases its radius out
    /// over the `1 s` unconfirmed crawl (accelerating to the remaining
    /// `225 ms` fraction on confirm), persists while held, then fades out
    /// over `375 ms` (confirmed) or `75 ms` (cancelled).
    InkRipple,
    /// Flutter's `InkSparkle.splashFactory` (`ink_sparkle.dart:215`): a
    /// soft disc with white speckles on a single `617 ms` timeline.
    /// `InteractiveInkFeature.confirm/cancel` are no-ops
    /// (`ink_well.dart:59,65`), so a sparkle neither persists while held
    /// nor reacts to release — it always runs to completion.
    InkSparkle,
    /// Flutter's `NoSplash.splashFactory` (`no_splash.dart:57-68`): the
    /// splash feature paints nothing — no wavefront, no sparkle — while
    /// the independent state-layer highlight (`InkHighlight`) still fades
    /// through hover/focus/pressed exactly as usual. The ripple runtime
    /// snaps the splash to idle and reports zero splash alpha for this
    /// factory, but it never suppresses the state-layer fade.
    NoSplash,
}

impl Md3SplashFactory {
    /// Platform default mirroring Flutter's `ThemeData` rule
    /// (`theme_data.dart:415-420`): `InkSparkle` on Android (non-web),
    /// `InkRipple` everywhere else.
    pub const DEFAULT: Self = cfg_select! {
        all(target_os = "android", not(target_arch = "wasm32")) => Self::InkSparkle,
        _ => Self::InkRipple,
    };

    /// Returns `true` for the sparkle factory.
    #[must_use]
    pub const fn is_sparkle(self) -> bool {
        matches!(self, Self::InkSparkle)
    }

    /// Returns `true` for the no-splash factory: no splash is painted,
    /// while the state layer still shows (`NoSplash.splashFactory`,
    /// `no_splash.dart:57-68`).
    #[must_use]
    pub const fn is_no_splash(self) -> bool {
        matches!(self, Self::NoSplash)
    }

    /// Shader `splash_mode` uniform selecting the sparkle branch
    /// (`1.0`) or the ripple wavefront branch (`0.0`). `NoSplash` shares
    /// the ripple branch value: its splash alpha progress is always `0.0`
    /// (see [`Md3RippleState::alpha_progress`]), so the branch paints
    /// nothing regardless of the mode.
    #[must_use]
    pub const fn shader_mode(self) -> f32 {
        if self.is_sparkle() { 1.0 } else { 0.0 }
    }
}

impl Default for Md3SplashFactory {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Default corner radius used by generated MD3 surfaces.
pub const DEFAULT_CORNER_RADIUS_PX: f32 = 12.0;

/// State-layer alpha while the pointer hovers the widget.
///
/// This is the M3 button/FAB token (`overlayColor` at `0.08`). Plain
/// `InkWell` surfaces override it per surface through
/// `Md3StateLayerFade::hover_alpha` (`0.04`, Flutter's
/// `ThemeData.hoverColor` default).
pub const HOVER_STATE_ALPHA: f32 = HOVER_OPACITY;

/// State-layer alpha while the widget is pressed.
pub const PRESSED_STATE_ALPHA: f32 = PRESSED_OPACITY;

/// State-layer alpha while the widget owns keyboard focus.
pub const FOCUS_STATE_ALPHA: f32 = FOCUS_OPACITY;

/// State-layer alpha while the widget is dragged (`0.16`, the M3 dragged
/// token — Flutter's `WidgetState.dragged`, `widget_state.dart:187-191`).
///
/// Dragged outranks pressed in the M3 precedence (disabled > dragged >
/// pressed > hovered > focused, mirroring Flutter's `ButtonStyle`
/// overlay resolution `elevated_button.dart:548-560`), so a dragged slider
/// or sheet shows the stronger layer even while its pointer is still down.
pub const DRAGGED_STATE_ALPHA: f32 = DRAGGED_OPACITY;

/// Deterministic `InkSparkle` turbulence seed (`1337.0`).
///
/// Mirrors Flutter's `_InkSparkleFactory.constantSeed`
/// (`ink_sparkle.dart`, the seed `constantTurbulenceSeedSplashFactory`
/// and every test run use — "In tests, randomness can cause flakes").
///
/// Hosts that need reproducible sparkles insert [`Md3RippleSparkleSeed`]
/// with this value.
///
/// The press runtime otherwise derives a per-press seed from the entity
/// and a press counter (see `sparkle_seed_for`), staying inside
/// Flutter's random-seed range (`Random().nextDouble() * 1000.0`,
/// `ink_sparkle.dart:172`).
pub const SPARKLE_CONSTANT_SEED: f32 = 1337.0;

/// Ambient ripple state attached to an MD3 interactive surface.
///
/// An ink surface is a Flutter `InkWell`, so its tap is cancelled past the
/// touch slop: [`TapSlopGuard`](bevy_ui_foundation::TapSlopGuard) comes with it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(bevy_ui_foundation::TapSlopGuard, super::Md3PressDeadline)]
pub struct Md3RippleState {
    /// Semantic role used for the base colour.
    pub base_token: SemanticToken,
    /// Opacity of the material base colour (`0.0` for outlined surfaces).
    pub base_alpha: f32,
    /// Semantic role used for the state layer and ripple tint.
    pub state_layer_token: SemanticToken,
    /// Current state-layer opacity.
    pub state_alpha: f32,
    /// Ripple origin in normalised UV space.
    pub ripple_origin: Vec2,
    /// Radius progress in `0..=1`; `1.0` means the ripple has finished.
    ///
    /// This is the radius uniform fed to `md_ripple.wgsl`: a held
    /// `InkRipple` therefore parks at [`RIPPLE_HELD_PROGRESS`] instead of
    /// advancing to `1.0`, while alpha travels separately through
    /// [`Md3RippleState::ripple_alpha`] (the material's
    /// `ripple_alpha_progress` uniform). For `InkSparkle` this field
    /// instead carries the sparkle `_radiusScale` (`0..=1`).
    pub ripple_progress: f32,
    /// Current [`Md3RipplePhase`] of the `InkRipple` state machine.
    pub phase: Md3RipplePhase,
    /// Seconds since the current ripple was pressed; drives the `75 ms`
    /// fade-in and the `1 s` unconfirmed eased radius crawl, and keeps
    /// counting through a fade-out so a quick tap still finishes growing.
    ///
    /// The press age at confirm/cancel is recoverable as
    /// `press_elapsed_secs - fade_elapsed_secs`, because both clocks
    /// advance together once a fade-out starts.
    pub press_elapsed_secs: f32,
    /// Seconds since the current fade-out (confirmed or cancelled) began.
    pub fade_elapsed_secs: f32,
    /// Shader progress captured when the current fade-out began.
    ///
    /// Retained for observability (and by the exhaustive struct literals
    /// of the widget builders): since the fade-out radius sweep was
    /// removed, the radius during a fade-out derives directly from
    /// [`Md3RippleState::radius_progress`] instead of from this capture.
    /// Flutter's radius tween simply completes to its final
    /// `target + 5` and rests there while the alpha drains
    /// (`ink_ripple.dart:157-158,199-201`).
    ///
    /// Deprecated for new code: read [`Md3RippleState::radius_progress`]
    /// for the live radius. This field is documentation-hidden in spirit
    /// (kept only so exhaustive builders keep compiling) and will be
    /// removed once those builders migrate.
    pub fade_start_progress: f32,
    /// `true` once the press was confirmed (released on the widget).
    pub confirmed: bool,
    /// `true` once the press was cancelled (moved out / past the tap slop).
    pub cancelled: bool,
    /// Per-corner radii in logical pixels as `(tl, tr, br, bl)`.
    ///
    /// The material systems scale these by the paint node's
    /// `1 / inverse_scale_factor` (see [`physical_corner_radii`]) before
    /// feeding the shader, whose box is measured in physical pixels.
    pub corner_radii_px: Vec4,
    /// Absolute press point of the current splash (see
    /// [`Md3RipplePressPoint`]). `None` until a pointer press stamps
    /// it; reset by every splash start so it can never be stale.
    pub press_point: Option<Md3RipplePressPoint>,
}

/// Paints this entity's `Md3RippleMaterial` on another UI node.
///
/// The ripple *state* stays on the owning entity (interaction, fade,
/// gesture, `Pressed` observers and the per-frame advance all key on it),
/// but the GPU material node is attached to — and its uniforms are fed
/// through — the target entity instead.
///
/// This exists for segmented buttons: their 48 dp touch-target root owns
/// the state, while Flutter clips each segment's ink to the 38 dp surface
/// inside the 1 dp group outline (`segmented_button.dart` ›
/// `_RenderSegmentedButton.paint` clips every child to the stadium's
/// inner path, then paints the border over it). Painting the material on
/// the touch-target root let the hover wash paint 4 dp above and below
/// the pill and over the outline.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3RipplePaintTarget(pub Entity);

/// Names a coloured sibling surface painted behind this paint target.
///
/// The ripple shader blends its ink in sRGB and converts the result
/// against an assumed destination colour (`backdrop_color`). That
/// assumption is exact when the paint target's own background (filled
/// buttons, segmented surfaces, chips) is the surface the ink lands
/// on, but a translucent paint target floating over a coloured
/// sibling — the switch's Ø40 dp reaction disc between the track and
/// the thumb — blends over two destinations at once: the sibling's
/// rect and the surface behind the widget. Naming the sibling here
/// feeds its laid-out rect (with corner radii) and current
/// background colour to the shader, which assumes that destination
/// inside the rect and the plain backdrop outside it. The rect and
/// colour are re-sampled every frame, so a repainted or moving
/// source (the switch track mid-toggle) stays correct.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3RippleBackdropRect {
    /// Entity whose background paints behind the paint target inside
    /// its laid-out rect.
    pub source: Entity,
}

/// Splash opacity snapshot taken at the press edge, fed to the shader's
/// `splash_alpha` uniform.
///
/// Flutter's ink features fade the *resolved overlay colour* itself
/// (`ink_ripple.dart` fade tweens run on `color.alpha`; the M3 pressed
/// overlay resolves to `0.10`, `elevated_button.dart:548-560`), so the
/// splash strength equals the pressed state-layer alpha of that press —
/// it must not follow the fade-out target after release.
///
/// The runtime writes this component in the `Pressed` observer from the
/// [`pressed_alpha`](crate::effects::state_layer::Md3StateLayerFade::pressed_alpha)
/// field of `Md3StateLayerFade` (or [`PRESSED_STATE_ALPHA`] without a
/// fade) and leaves it untouched until the next press.
///
/// It is a sibling component rather than a field of [`Md3RippleState`]
/// because the widget builders construct that state with exhaustive
/// struct literals; surfaces that never receive a press fall back to
/// [`PRESSED_STATE_ALPHA`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3RippleSplashAlpha(pub f32);

impl Default for Md3RippleSplashAlpha {
    fn default() -> Self {
        Self(PRESSED_STATE_ALPHA)
    }
}

impl Md3RippleSplashAlpha {
    /// Creates a snapshot from `alpha`, clamped to `0.0..=1.0` (non-finite
    /// values fall back to [`PRESSED_STATE_ALPHA`]).
    #[must_use]
    pub const fn new(alpha: f32) -> Self {
        Self(fraction_or(alpha, PRESSED_STATE_ALPHA))
    }
}

/// Per-press `InkSparkle` turbulence seed, fed to the shader's
/// `sparkle_seed` uniform.
///
/// Flutter seeds each sparkle randomly in `0.0..1000.0`
/// (`ink_sparkle.dart:172`) so identical presses do not speckle alike; a
/// constant seed exists for tests (`constantTurbulenceSeed`, `1337.0`,
/// see [`SPARKLE_CONSTANT_SEED`]).
///
/// The press runtime writes a deterministic seed derived from the entity
/// bits and a press counter (different entities and repeated presses get
/// different seeds, the same inputs reproduce the same seed).
///
/// Hosts override it by inserting this component directly — e.g. with
/// [`SPARKLE_CONSTANT_SEED`] for reproducible screenshots — until the
/// next press rewrites it. Sibling component for the same reason as
/// [`Md3RippleSplashAlpha`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3RippleSparkleSeed(pub f32);

impl Default for Md3RippleSparkleSeed {
    fn default() -> Self {
        Self(SPARKLE_CONSTANT_SEED)
    }
}

impl Md3RippleSparkleSeed {
    /// Creates a seed component from `seed` (non-finite values fall back
    /// to [`SPARKLE_CONSTANT_SEED`]).
    #[must_use]
    pub const fn new(seed: f32) -> Self {
        Self(finite_or(seed, SPARKLE_CONSTANT_SEED))
    }
}

/// Absolute press point of the current splash, in logical pixels
/// relative to the paint node's top-left at splash creation, plus the
/// paint node's centre at creation (`size * 0.5` then).
///
/// Flutter's `InkSparkle` tweens its centre from the absolute tap
/// offset, captured at creation, to the reference box centre captured
/// at creation (`ink_sparkle.dart:141-149`); neither moves when the
/// paint node later resizes (a chip's avatar drawer closing mid-splash
/// shrinks its surface). The normalised
/// [`Md3RippleState::ripple_origin`] uv would drift with the resize, so
/// the sparkle shader consumes this absolute pair instead. It lives on
/// [`Md3RippleState`] (not a sibling component) so it belongs to
/// exactly one splash: `press`/`start_confirmed` reset it, the
/// press-edge stamp and gesture sync refill it for pointer presses,
/// and `snap_to_finished` clears it. A splash started without a
/// pointer press (keyboard) therefore falls back to the uv origin over
/// the current size instead of a stale click point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Md3RipplePressPoint {
    /// Contact point in logical pixels from the paint node's top-left.
    pub position: Vec2,
    /// Paint-node centre in logical pixels from its top-left, captured
    /// at splash creation.
    pub centre: Vec2,
}

impl Md3RipplePressPoint {
    /// Creates a press point from logical-pixel `position` and
    /// `centre` (both sanitised to finite values).
    #[must_use]
    pub const fn new(position: Vec2, centre: Vec2) -> Self {
        Self {
            position: Vec2::new(finite_or(position.x, 0.0), finite_or(position.y, 0.0)),
            centre: Vec2::new(finite_or(centre.x, 0.0), finite_or(centre.y, 0.0)),
        }
    }
}

impl Default for Md3RippleState {
    fn default() -> Self {
        Self {
            base_token: SemanticToken::Primary,
            base_alpha: 1.0,
            state_layer_token: SemanticToken::OnSurface,
            state_alpha: 0.0,
            ripple_origin: Vec2::splat(0.5),
            ripple_progress: 1.0,
            phase: Md3RipplePhase::Idle,
            press_elapsed_secs: 0.0,
            fade_elapsed_secs: 0.0,
            fade_start_progress: 1.0,
            confirmed: false,
            cancelled: false,
            corner_radii_px: Vec4::splat(DEFAULT_CORNER_RADIUS_PX),
            press_point: None,
        }
    }
}

impl Md3RippleState {
    /// Creates a ripple state for `base_token` with the standard foreground
    /// state layer and a finished ripple.
    #[must_use]
    pub const fn new(base_token: SemanticToken) -> Self {
        Self {
            base_token,
            base_alpha: 1.0,
            state_layer_token: SemanticToken::OnSurface,
            state_alpha: 0.0,
            ripple_origin: Vec2::splat(0.5),
            ripple_progress: 1.0,
            phase: Md3RipplePhase::Idle,
            press_elapsed_secs: 0.0,
            fade_elapsed_secs: 0.0,
            fade_start_progress: 1.0,
            confirmed: false,
            cancelled: false,
            corner_radii_px: Vec4::splat(DEFAULT_CORNER_RADIUS_PX),
            press_point: None,
        }
    }

    /// Creates a ripple state with a custom state-layer role.
    #[must_use]
    pub const fn with_state_layer(mut self, token: SemanticToken) -> Self {
        self.state_layer_token = token;
        self
    }

    /// Sets the four corner radii from a `[tl, tr, br, bl]` array.
    #[must_use]
    pub const fn with_corner_radii_array(mut self, radii: [f32; 4]) -> Self {
        self.corner_radii_px = Vec4::new(radii[0], radii[1], radii[2], radii[3]);
        self
    }

    /// Returns the corner radii as `[tl, tr, br, bl]`.
    #[must_use]
    pub const fn corner_radii_array(self) -> [f32; 4] {
        self.corner_radii_px.to_array()
    }

    /// Starts a ripple from `origin` and raises the pressed state layer.
    pub const fn press(&mut self, origin: Vec2) {
        self.state_alpha = PRESSED_STATE_ALPHA;
        self.ripple_origin = origin;
        self.press_point = None;
        self.ripple_progress = 0.0;
        self.phase = Md3RipplePhase::Expanding;
        self.press_elapsed_secs = 0.0;
        self.fade_elapsed_secs = 0.0;
        self.fade_start_progress = 0.0;
        self.confirmed = false;
        self.cancelled = false;
    }

    /// Confirms the press: the ripple fades out over
    /// [`RIPPLE_FADE_OUT_CONFIRM_SECS`] (`375 ms`) while its radius finishes
    /// growing, exactly like Flutter's `InkRipple.confirmSplash`.
    pub const fn confirm(&mut self) {
        self.state_alpha = 0.0;
        match self.phase {
            Md3RipplePhase::Expanding | Md3RipplePhase::Held => {
                self.phase = Md3RipplePhase::FadingOutConfirmed;
                self.confirmed = true;
                self.cancelled = false;
                self.fade_elapsed_secs = 0.0;
                self.fade_start_progress = self.ripple_progress;
            }
            _ => {}
        }
    }

    /// Releases the pressed state layer and confirms the ripple fade-out.
    pub const fn release(&mut self) {
        self.confirm();
    }

    /// Cancels the press: the ripple fades out over
    /// [`RIPPLE_FADE_OUT_CANCEL_SECS`] (`75 ms`), like Flutter's
    /// `InkRipple.cancelSplash` when the gesture is cancelled or leaves the
    /// widget. The state-layer alpha is left to the interaction observers.
    pub const fn cancel(&mut self) {
        match self.phase {
            Md3RipplePhase::Expanding | Md3RipplePhase::Held => {
                self.phase = Md3RipplePhase::FadingOutCancelled;
                self.cancelled = true;
                self.confirmed = false;
                self.fade_elapsed_secs = 0.0;
                self.fade_start_progress = self.ripple_progress;
            }
            _ => {}
        }
    }

    /// Starts an already-confirmed ripple (keyboard activation): the splash
    /// grows from `origin` and fades out over the confirmed duration without
    /// raising the pressed state layer first.
    pub const fn start_confirmed(&mut self, origin: Vec2) {
        self.ripple_origin = origin;
        self.press_point = None;
        self.ripple_progress = 0.0;
        self.phase = Md3RipplePhase::FadingOutConfirmed;
        self.press_elapsed_secs = 0.0;
        self.fade_elapsed_secs = 0.0;
        self.fade_start_progress = 0.0;
        self.confirmed = true;
        self.cancelled = false;
    }

    /// Snaps the ripple to its finished state (Reduced Motion).
    pub(crate) const fn snap_to_finished(&mut self) {
        self.ripple_progress = 1.0;
        self.phase = Md3RipplePhase::Idle;
        self.press_elapsed_secs = 0.0;
        self.fade_elapsed_secs = 0.0;
        self.fade_start_progress = 1.0;
        self.confirmed = false;
        self.cancelled = false;
        self.press_point = None;
    }

    /// Fade-in factor in `0..=1` (`75 ms` from the press, `ink_ripple.dart`).
    ///
    /// A cancelled press freezes the factor at the value it had when
    /// `cancel()` stopped Flutter's fade-in controller
    /// (`ink_ripple.dart:209` › `_fadeInController.stop()`); the press age
    /// at the cancel is `press_elapsed_secs - fade_elapsed_secs` because
    /// both clocks advance together during the fade-out.
    #[must_use]
    pub const fn fade_in_alpha(&self) -> f32 {
        match self.phase {
            Md3RipplePhase::Idle => 0.0,
            Md3RipplePhase::FadingOutCancelled => {
                ((self.press_elapsed_secs - self.fade_elapsed_secs) / RIPPLE_FADE_IN_SECS)
                    .clamp(0.0, 1.0)
            }
            _ => (self.press_elapsed_secs / RIPPLE_FADE_IN_SECS).clamp(0.0, 1.0),
        }
    }

    /// Fade-out factor in `0..=1`.
    ///
    /// Confirmed (`375 ms`, `ink_ripple.dart:22,163-168`): the alpha stays
    /// at `1.0` for the first `225 ms` and only then drains over the last
    /// `150 ms`, because Flutter drives the `IntTween` through
    /// `Interval(_kFadeOutIntervalStart, 1.0)` (`ink_ripple.dart:26,193-195`).
    ///
    /// Cancelled (`75 ms`, `ink_ripple.dart:23`): this returns the full
    /// Flutter alpha instead of a multiplicative factor, because
    /// `cancel()` stops the fade-in controller and presets the fade-out
    /// controller to `1 - fadeIn.value` (`ink_ripple.dart:208-218`), then
    /// `animateTo(1.0, duration: 75 ms)` drives that same
    /// `Interval(0.6, 1.0)` tween.
    ///
    /// So after a completed fade-in the alpha stays full for the first
    /// `45 ms` and drains over the last `30 ms`, and a cancel mid-fade-in
    /// snaps the alpha to the preset interval value.
    /// [`Self::alpha_progress`] uses this value directly for a cancelled
    /// ripple instead of the fade-in × fade-out product.
    #[must_use]
    pub const fn fade_out_alpha(&self) -> f32 {
        match self.phase {
            Md3RipplePhase::Idle => 0.0,
            Md3RipplePhase::FadingOutConfirmed
                if self.fade_elapsed_secs
                    < RIPPLE_FADE_OUT_INTERVAL_START * RIPPLE_FADE_OUT_CONFIRM_SECS =>
            {
                1.0
            }
            Md3RipplePhase::FadingOutConfirmed => (1.0
                - RIPPLE_FADE_OUT_INTERVAL_START
                    .mul_add(-RIPPLE_FADE_OUT_CONFIRM_SECS, self.fade_elapsed_secs)
                    / RIPPLE_FADE_OUT_INTERVAL_START
                        .mul_add(-RIPPLE_FADE_OUT_CONFIRM_SECS, RIPPLE_FADE_OUT_CONFIRM_SECS))
            .clamp(0.0, 1.0),
            Md3RipplePhase::FadingOutCancelled => {
                // `ink_ripple.dart:213-216`: the fade-out controller is
                // preset to `1 - fadeIn.value` at the cancel (the press age
                // then is `press - fade`, both clocks advancing together)
                // and animated to `1.0` over an explicit `75 ms`, through
                // the same `Interval(_kFadeOutIntervalStart, 1.0)` tween
                // as the confirmed fade-out (`ink_ripple.dart:193-195`).
                let start_value = 1.0 - self.fade_in_alpha();
                let t = (self.fade_elapsed_secs / RIPPLE_FADE_OUT_CANCEL_SECS).clamp(0.0, 1.0);
                let value = (1.0 - start_value).mul_add(t, start_value);
                1.0 - ((value - RIPPLE_FADE_OUT_INTERVAL_START)
                    / (1.0 - RIPPLE_FADE_OUT_INTERVAL_START))
                    .clamp(0.0, 1.0)
            }
            _ => 1.0,
        }
    }

    /// Flutter-model ripple opacity factor in `0..=1` for the platform
    /// default factory ([`Md3SplashFactory::DEFAULT`]): fade-in × fade-out
    /// for `InkRipple`, the sparkle wave-alpha tween sequence for
    /// `InkSparkle`. Use [`Self::alpha_progress`] to sample an explicit
    /// factory. This value is fed to the shader as the separate
    /// `ripple_alpha_progress` uniform, independent of the radius uniform.
    #[must_use]
    pub const fn ripple_alpha(&self) -> f32 {
        self.alpha_progress(Md3SplashFactory::DEFAULT)
    }

    /// Wave-alpha factor in `0..=1` for `factory`, independent of radius.
    #[must_use]
    pub const fn alpha_progress(&self, factory: Md3SplashFactory) -> f32 {
        match factory {
            Md3SplashFactory::InkRipple => match self.phase {
                Md3RipplePhase::Idle => 0.0,
                // Flutter's `cancel()` stops the fade-in controller, so
                // the painted alpha is the fade-out tween alone
                // (`ink_ripple.dart:209,236`), not the product.
                Md3RipplePhase::FadingOutCancelled => self.fade_out_alpha(),
                _ => self.fade_in_alpha() * self.fade_out_alpha(),
            },
            Md3SplashFactory::InkSparkle => self.sparkle_wave_alpha(),
            // NoSplash paints no splash feature at all
            // (`no_splash.dart:57-68`); the state-layer highlight is a
            // separate Flutter feature and keeps running.
            Md3SplashFactory::NoSplash => 0.0,
        }
    }

    /// Sparkle wave-alpha tween sequence in `0..=1`
    /// (`ink_sparkle.dart:151-155`): fade in over the first `13 %`, hold
    /// until `40 %`, then fade out over the remaining `60 %` of `617 ms`.
    #[must_use]
    pub const fn sparkle_wave_alpha(&self) -> f32 {
        self.sparkle_tween_alpha(SPARKLE_ALPHA_FADE_IN_END, SPARKLE_ALPHA_FADE_OUT_START)
    }

    /// Shared sparkle tween: fade in until `fade_in_end`, hold until
    /// `fade_out_start`, then fade out. Idle ripples report `0.0`.
    const fn sparkle_tween_alpha(&self, fade_in_end: f32, fade_out_start: f32) -> f32 {
        if matches!(self.phase, Md3RipplePhase::Idle) {
            0.0
        } else {
            let x = (self.press_elapsed_secs / SPARKLE_ANIMATION_SECS).clamp(0.0, 1.0);
            if x < fade_in_end {
                x / fade_in_end
            } else if x < fade_out_start {
                1.0
            } else {
                (1.0 - (x - fade_out_start) / (1.0 - fade_out_start)).clamp(0.0, 1.0)
            }
        }
    }

    /// Sparkle speckle-alpha tween sequence in `0..=1`
    /// (`ink_sparkle.dart:157-161`): fade in over `13/90`, hold until
    /// `40/90`, then fade out over the remaining `50/90` of `617 ms`.
    #[must_use]
    pub const fn sparkle_noise_alpha(&self) -> f32 {
        self.sparkle_tween_alpha(
            SPARKLE_NOISE_ALPHA_FADE_IN_END,
            SPARKLE_NOISE_ALPHA_FADE_OUT_START,
        )
    }

    /// Sparkle `_radiusScale` in `0..=1` (`ink_sparkle.dart:134-137`):
    /// `Curves.fastOutSlowIn` over the first `75 %` of the animation, then
    /// a constant `1.0`. Like [`Self::radius_progress`], the idle state
    /// reports the finished value `1.0`.
    #[must_use]
    pub const fn sparkle_radius_progress(&self) -> f32 {
        if matches!(self.phase, Md3RipplePhase::Idle) {
            1.0
        } else {
            let x = (self.press_elapsed_secs / SPARKLE_ANIMATION_SECS).clamp(0.0, 1.0);
            if x < SPARKLE_RADIUS_RAMP_FRACTION {
                sparkle_fast_out_slow_in(x / SPARKLE_RADIUS_RAMP_FRACTION)
            } else {
                1.0
            }
        }
    }

    /// Eased radius-tween factor in `0..=1` (`Curves.ease` over the Flutter
    /// radius tween from [`RIPPLE_INITIAL_RADIUS_FRACTION`] to `1.0`).
    ///
    /// While unconfirmed this is the controller value after
    /// `press_elapsed / 1 s` (`ink_ripple.dart:19,152`).
    ///
    /// A confirmed press continues from the controller value it had at
    /// the confirm (`(press - fade) / 1 s`, both clocks advancing
    /// together) at the `225 ms` rate (`ink_ripple.dart:199-201` ›
    /// `AnimationController.forward`).
    ///
    /// The controller's remaining-fraction scaling
    /// (`animation_controller.dart:660-666`) makes the value complete after
    /// `(1 - v) * 225 ms`.
    ///
    /// A cancelled press leaves the `1 s` crawl untouched (`cancel()`
    /// never touches the radius controller, `ink_ripple.dart:208-218`).
    #[must_use]
    pub const fn radius_progress(&self) -> f32 {
        match self.phase {
            Md3RipplePhase::Idle => 1.0,
            Md3RipplePhase::FadingOutConfirmed => {
                let confirmed_at = ((self.press_elapsed_secs - self.fade_elapsed_secs)
                    / RIPPLE_UNCONFIRMED_RADIUS_SECS)
                    .clamp(0.0, 1.0);
                ripple_ease(confirmed_at + self.fade_elapsed_secs / RIPPLE_RADIUS_SECS)
            }
            _ => ripple_ease(self.press_elapsed_secs / RIPPLE_UNCONFIRMED_RADIUS_SECS),
        }
    }

    /// Shader radius progress for an `InkRipple` at any point of its
    /// timeline (held and both fade-outs): the Flutter tween (`0.30` of
    /// target at the press, easing to `target + 5`) mapped onto the
    /// held park, whose `0.5` the shader inverts back to Flutter's
    /// exact pixel radius.
    const fn held_shader_progress(&self) -> f32 {
        RIPPLE_HELD_PROGRESS
            * (1.0 - RIPPLE_INITIAL_RADIUS_FRACTION)
                .mul_add(self.radius_progress(), RIPPLE_INITIAL_RADIUS_FRACTION)
    }

    /// Radius factor in `0..=1` for `factory`, independent of alpha: the
    /// eased `InkRipple` growth (the `1 s` unconfirmed crawl, completing
    /// over the remaining `225 ms` fraction after a confirm), the sparkle
    /// `_radiusScale` for `InkSparkle`.
    #[must_use]
    pub const fn radius_progress_for(&self, factory: Md3SplashFactory) -> f32 {
        match factory {
            Md3SplashFactory::InkRipple => self.radius_progress(),
            Md3SplashFactory::InkSparkle => self.sparkle_radius_progress(),
            Md3SplashFactory::NoSplash => 1.0,
        }
    }

    /// Splash centre of an `InkRipple` in normalised UV space, with
    /// Flutter's centre justification applied (`ink_ripple.dart:240-244`):
    /// `Offset.lerp(position, box_centre, Curves.ease(radius_controller.value))`.
    ///
    /// The lerp factor is the *eased* radius-controller value — the same
    /// [`Md3RippleState::radius_progress`] that drives the radius tween
    /// (`ink_ripple.dart:243` applies `Curves.ease` to the raw controller
    /// value, and `:157-158` chains the identical curve into the radius
    /// tween).
    ///
    /// So the centre migrates from the press point to the box centre in
    /// lockstep with the disc's growth: barely moved during a short hold
    /// (`ease(0.1) ≈ 0.095` at `100 ms`), at the box centre once the crawl
    /// completes, and on the remaining-`225 ms` clock after a confirm.
    ///
    /// A cancelled press keeps crawling on the `1 s` clock for its `75 ms`
    /// fade-out (`cancel()` never touches the radius controller,
    /// `ink_ripple.dart:208-218`). The stored
    /// [`Md3RippleState::ripple_origin`] field remains the raw press
    /// point; only the value fed to the shader's `ripple_origin` uniform
    /// is justified.
    #[must_use]
    pub const fn justified_ripple_origin(&self) -> Vec2 {
        let eased = self.radius_progress();
        Vec2::new(
            (0.5 - self.ripple_origin.x).mul_add(eased, self.ripple_origin.x),
            (0.5 - self.ripple_origin.y).mul_add(eased, self.ripple_origin.y),
        )
    }

    /// Splash centre fed to the shader's `ripple_origin` uniform for
    /// `factory`: the justified centre for `InkRipple` (see
    /// [`Md3RippleState::justified_ripple_origin`]), the raw press point
    /// for `InkSparkle`, whose shader performs its own centre mix
    /// (`mix(touch, centre, clamp(2 * radius_scale))`, mirroring
    /// `ink_sparkle.dart:140-149`).
    #[must_use]
    pub const fn splash_origin(&self, factory: Md3SplashFactory) -> Vec2 {
        match factory {
            Md3SplashFactory::InkRipple => self.justified_ripple_origin(),
            Md3SplashFactory::InkSparkle | Md3SplashFactory::NoSplash => self.ripple_origin,
        }
    }

    /// Returns `true` while the ripple is on screen (any non-idle phase with
    /// a non-zero Flutter-model alpha).
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        self.ripple_alpha() > 0.0
    }

    /// Advances the ripple by `delta_secs` under the platform default
    /// factory ([`Md3SplashFactory::DEFAULT`]).
    pub const fn advance(&mut self, delta_secs: f32) {
        self.advance_with_factory(delta_secs, Md3SplashFactory::DEFAULT);
    }

    /// Advances the ripple by `delta_secs` under `factory`.
    ///
    /// Non-finite or non-positive deltas are ignored.
    ///
    /// For `InkRipple`, while pressed the radius eases out over the `1 s`
    /// unconfirmed crawl and the ripple then *persists* at
    /// [`RIPPLE_HELD_PROGRESS`] for as long as it is held (Flutter's
    /// unconfirmed splash).
    ///
    /// A confirm (`375 ms`) or cancel (`75 ms`) drains only the *alpha*:
    /// the radius completes to the park over the remaining `225 ms`
    /// fraction (confirm) or along the `1 s` crawl (cancel) and rests
    /// there. That matches Flutter, whose radius tween ends at
    /// `target + 5` (`ink_ripple.dart:158`) with no fade-out radius sweep.
    ///
    /// For `InkSparkle` the single `617 ms` timeline runs to completion
    /// regardless of the phase (Flutter's
    /// `InteractiveInkFeature.confirm/cancel` are no-ops
    /// `ink_well.dart:59,65`), and [`Self::ripple_progress`] carries the
    /// sparkle radius scale instead of the parked held progress.
    pub const fn advance_with_factory(&mut self, delta_secs: f32, factory: Md3SplashFactory) {
        if !delta_secs.is_finite() || delta_secs <= 0.0 {
            return;
        }
        match factory {
            Md3SplashFactory::NoSplash => {
                // NoSplash never leaves idle (`no_splash.dart:57-68`): a
                // press recorded by the observer settles straight back to
                // finished instead of growing a splash nobody paints. The
                // update system applies the same guard without needing a
                // positive delta first.
                self.snap_to_finished();
                return;
            }
            Md3SplashFactory::InkSparkle => {
                if matches!(self.phase, Md3RipplePhase::Idle) {
                } else {
                    self.press_elapsed_secs += delta_secs;
                    if self.press_elapsed_secs >= SPARKLE_ANIMATION_SECS {
                        self.snap_to_finished();
                    } else {
                        self.ripple_progress = self.sparkle_radius_progress();
                    }
                }
                return;
            }
            Md3SplashFactory::InkRipple => {}
        }
        match self.phase {
            Md3RipplePhase::Idle => {}
            Md3RipplePhase::Expanding | Md3RipplePhase::Held => {
                self.press_elapsed_secs += delta_secs;
                self.ripple_progress = self.held_shader_progress();
                if self.press_elapsed_secs >= RIPPLE_UNCONFIRMED_RADIUS_SECS {
                    self.phase = Md3RipplePhase::Held;
                }
            }
            Md3RipplePhase::FadingOutConfirmed | Md3RipplePhase::FadingOutCancelled => {
                let duration = match self.phase {
                    Md3RipplePhase::FadingOutConfirmed => RIPPLE_FADE_OUT_CONFIRM_SECS,
                    _ => RIPPLE_FADE_OUT_CANCEL_SECS,
                };
                self.fade_elapsed_secs += delta_secs;
                self.press_elapsed_secs += delta_secs;
                if self.fade_elapsed_secs >= duration {
                    self.snap_to_finished();
                } else {
                    // No radius sweep during the fade-out: Flutter's
                    // radius tween (`ink_ripple.dart:157-158`) completes
                    // to `target + 5` — over the remaining `225 ms`
                    // fraction after a confirm (`:199-201`), along the
                    // `1 s` crawl after a cancel (`:208-218` leaves the
                    // radius controller untouched) — and then rests at
                    // the held park while only the alpha drains. The
                    // previous linear sweep of the radius uniform to
                    // `1.0` over the fade duration painted a disc up to
                    // ~2x Flutter's final radius (and, on the `75 ms`
                    // cancel, raced there within one fade).
                    self.ripple_progress = self.held_shader_progress();
                }
            }
        }
    }
}

/// Samples `Curves.ease` (`cubic-bezier(0.25, 0.1, 0.25, 1.0)`) at `t`.
const fn ripple_ease(t: f32) -> f32 {
    bevy_ui_foundation::numeric::cubic_bezier_ease_const(
        RIPPLE_EASE_CURVE[0],
        RIPPLE_EASE_CURVE[1],
        RIPPLE_EASE_CURVE[2],
        RIPPLE_EASE_CURVE[3],
        t,
    )
}

/// Deterministic per-press sparkle seed in Flutter's random range
/// (`0.0..1000.0`, `ink_sparkle.dart:172`).
///
/// Mixes the entity bits with a monotonically increasing press counter
/// (SplitMix-style finaliser in wrapping `u64` arithmetic), so two
/// surfaces never speckle alike and repeated presses on one surface keep
/// varying, while the same `(entity, counter)` pair always reproduces
/// the same seed — the property screenshots and tests rely on instead of
/// Flutter's constant `1337.0` test seed (see [`SPARKLE_CONSTANT_SEED`],
/// which hosts can pin through [`Md3RippleSparkleSeed`] directly).
#[allow(
    clippy::cast_precision_loss,
    reason = "the modulo keeps the value below 1000, exactly representable in f32"
)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "seed derivation is crate-internal; the state module is private, so pub(crate) is the widest useful visibility"
)]
pub(crate) fn sparkle_seed_for(entity: Entity, press_counter: u32) -> f32 {
    let mut hash = entity
        .to_bits()
        .wrapping_add(u64::from(press_counter).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    hash ^= hash >> 30;
    hash = hash.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    hash ^= hash >> 27;
    hash = hash.wrapping_mul(0x94D0_49BB_1331_11EB);
    hash ^= hash >> 31;
    (hash % 1000) as f32
}

/// Samples `Curves.fastOutSlowIn` (`cubic-bezier(0.4, 0.0, 0.2, 1.0)`) at
/// `t`, the curve of the sparkle radius ramp (`ink_sparkle.dart:135`).
const fn sparkle_fast_out_slow_in(t: f32) -> f32 {
    bevy_ui_foundation::numeric::cubic_bezier_ease_const(
        SPARKLE_FAST_OUT_SLOW_IN[0],
        SPARKLE_FAST_OUT_SLOW_IN[1],
        SPARKLE_FAST_OUT_SLOW_IN[2],
        SPARKLE_FAST_OUT_SLOW_IN[3],
        t,
    )
}

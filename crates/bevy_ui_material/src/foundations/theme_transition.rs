//! Animated theme switching: the `AnimatedTheme` equivalent.
//!
//! Flutter's `AnimatedTheme` interpolates the whole `ThemeData` over
//! `kThemeChangeDuration` (`200 ms`, `material/constants.dart:39`) with the
//! `fastOutSlowIn` curve (`Curves.fastOutSlowIn`,
//! `cubic-bezier(0.4, 0.0, 0.2, 1.0)`) instead of snapping every colour in one
//! frame.
//!
//! [`Md3ThemeTransition`] is the opt-in Bevy resource for that behaviour: the
//! host installs the *target* [`Md3Theme`] as usual, then inserts a transition
//! between the two themes.
//!
//! [`advance_theme_transition_system`] (registered by `Md3CorePlugin` directly
//! before the colour sync) steps the transition once per frame. It publishes
//! the currently blended theme (a full [`Md3Theme::lerp`] evaluation,
//! `theme_data.dart:1938-1986`) into [`Md3TransitionalTheme`], together with
//! its scheme, published as before into [`Md3TransitionalScheme`].
//!
//! The colour, typography, elevation-shadow, and touch-target syncs read that
//! published theme first (below a nearer `ThemeScope`, see `theme_scope`), so
//! typography, density-dependent sizes, and ink colours blend in the same
//! frame as the colours instead of snapping to the target. They do so through
//! the existing native write paths on `bevy_ui` nodes, with no paint path
//! rewritten.
//!
//! The ripple, shape-morph, and button runtimes resolve the same effective
//! theme per entity (WP-26-11/MAT-02+MAT-03), so their ink strengths and
//! palette paints blend mid-transition too instead of snapping to the target.
//!
//! Transitions built from bare schemes ([`Md3ThemeTransition::new`],
//! deprecated) keep the historical scheme-only blend and publish no theme.
//!
//! Lifecycle: when the transition finishes, the advance system publishes the
//! exact target scheme for one frame and clears the override on the next,
//! which forces one final sync pass against the installed target theme. Hosts
//! that never insert a transition keep today's snap behaviour unchanged (the
//! registered default transition is already finished and publishes nothing).
//!
//! Reduced Motion: a transition built from themes
//! ([`Md3ThemeTransition::between_themes`]) whose *target* theme has
//! `reduced_motion` set gets duration `0` and therefore snaps — the same rule
//! the rest of the crate applies to effect durations.
//!
//! Theme-built transitions publish the full theme blend from
//! [`Md3Theme::lerp`]: its endpoints are exact, its continuous fields (seed,
//! contrast, text scale, visual density, ink colours, text-theme slots) blend
//! linearly, and its discrete fields flip at the midpoint
//! (`theme_data.dart:1938-1986`).
//!
//! The published scheme always follows Flutter's `colorScheme` field rule: a
//! direct
//! [`Md3ColorScheme::lerp`](crate::foundations::color::Md3ColorScheme::lerp)
//! of the endpoint schemes (`theme_data.dart:1966`,
//! `color_scheme.dart:1281-1336`).
//!
//! Effect runtimes (ripple observers, shape-morph, button repaints) resolve
//! the effective theme per entity (nearest `ThemeScope`, then this published
//! blend, then the installed target): a press landing mid-blend snapshots the
//! *blended* ink strength rather than the target's (WP-26-11/MAT-03;
//! previously these paths snapped to the target while the foundational syncs
//! blended around them).

use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Res, ResMut};
use bevy::time::Time;
use bevy_ui_foundation::numeric::positive_or;

use crate::foundations::color::Md3ColorScheme;
use crate::foundations::motion::{DurationToken, FAST_OUT_SLOW_IN, sample_cubic};
use crate::foundations::theme::{Md3SchemeCache, Md3Theme, resolve_scheme};

/// Flutter's `kThemeChangeDuration`: `200 ms`
/// (`material/constants.dart:39`), also the
/// [`DurationToken::Short4`] token.
pub const THEME_CHANGE_DURATION_SECS: f32 = DurationToken::Short4.as_secs_f32();

/// The scheme currently being blended by a [`Md3ThemeTransition`],
/// published frame-by-frame for the colour sync.
///
/// `None` (the default, and the steady state whenever no transition
/// runs) means "resolve the scheme from the installed [`Md3Theme`]".
/// The colour sync reads this resource first (via the crate-private
/// `resolve_scheme_with_transitional` helper).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Md3TransitionalScheme {
    scheme: Option<Md3ColorScheme>,
}

impl Md3TransitionalScheme {
    /// Creates an override holding `scheme`.
    #[must_use]
    pub const fn new(scheme: Md3ColorScheme) -> Self {
        Self {
            scheme: Some(scheme),
        }
    }

    /// Returns the published scheme, if a transition is running.
    #[must_use]
    pub const fn scheme(&self) -> Option<Md3ColorScheme> {
        self.scheme
    }

    /// Returns `true` while a blended scheme is published.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.scheme.is_some()
    }

    /// Publishes `scheme` as the override the colour sync reads first.
    pub const fn set(&mut self, scheme: Md3ColorScheme) {
        self.scheme = Some(scheme);
    }

    /// Drops the override; the sync resolves from the theme again.
    pub const fn clear(&mut self) {
        self.scheme = None;
    }
}

/// The full theme currently being blended by a theme-built
/// [`Md3ThemeTransition`], published frame-by-frame alongside
/// [`Md3TransitionalScheme`] for the foundational syncs.
///
/// `None` (the default, and the steady state whenever no theme-built
/// transition runs) means "resolve the theme from the installed
/// [`Md3Theme`] resource". The colour, typography, elevation-shadow,
/// and touch-target syncs read this override before the global
/// resource (below a nearer `ThemeScope`), so a running
/// `AnimatedTheme` blend moves text sizes, density-dependent
/// minimum sizes, and ink colours together with the colours.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Md3TransitionalTheme {
    theme: Option<Md3Theme>,
}

impl Md3TransitionalTheme {
    /// Creates an override holding `theme`.
    #[must_use]
    pub const fn new(theme: Md3Theme) -> Self {
        Self { theme: Some(theme) }
    }

    /// Returns the published theme, if a theme-built transition runs.
    #[must_use]
    pub fn theme(&self) -> Option<Md3Theme> {
        self.theme.clone()
    }

    /// Borrowing form of [`Self::theme`] for per-entity resolution
    /// (#252): callers that only read the theme borrow it instead of
    /// cloning a whole [`Md3Theme`] per entity.
    #[must_use]
    pub(crate) const fn theme_ref(&self) -> Option<&Md3Theme> {
        self.theme.as_ref()
    }

    /// Returns `true` while a blended theme is published.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.theme.is_some()
    }

    /// Publishes `theme` as the override the foundational syncs read
    /// before the global [`Md3Theme`] resource.
    pub fn set(&mut self, theme: Md3Theme) {
        self.theme = Some(theme);
    }

    /// Drops the override; the syncs resolve from the theme again.
    pub fn clear(&mut self) {
        self.theme = None;
    }
}

/// An opt-in animated switch between two themes (or, historically,
/// between two resolved colour schemes).
///
/// Insert it *after* installing the target [`Md3Theme`] resource (the
/// transition blends between the two themes; the target theme stays
/// the source of truth once the blend finishes):
///
/// ```text
/// let from = Md3Theme::default();
/// let to = from.clone().with_mode(ThemeMode::Dark);
/// world.resource_mut::<Md3Theme>() = to.clone(); // or the setter path
/// world.insert_resource(Md3ThemeTransition::between_themes(&from, &to));
/// ```
///
/// The default value is the finished baseline transition (both schemes
/// are [`Md3ColorScheme::default_light`], already elapsed), so hosts
/// that never insert one see no behaviour change.
#[derive(Resource, Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Md3ThemeTransition {
    from_scheme: Md3ColorScheme,
    to_scheme: Md3ColorScheme,
    from_theme: Option<Md3Theme>,
    to_theme: Option<Md3Theme>,
    elapsed_secs: f32,
    duration_secs: f32,
}

impl Default for Md3ThemeTransition {
    /// The finished baseline transition: nothing animates.
    fn default() -> Self {
        Self {
            from_scheme: Md3ColorScheme::default_light(),
            to_scheme: Md3ColorScheme::default_light(),
            from_theme: Some(Md3Theme::default()),
            to_theme: Some(Md3Theme::default()),
            elapsed_secs: THEME_CHANGE_DURATION_SECS,
            duration_secs: THEME_CHANGE_DURATION_SECS,
        }
    }
}

impl Md3ThemeTransition {
    /// Starts a transition between two resolved schemes over Flutter's
    /// `kThemeChangeDuration` (`200 ms`, `material/constants.dart:39`).
    #[deprecated(
        note = "scheme-only transitions publish no Md3TransitionalTheme blend, so typography/density/ink and the ripple/button runtimes cannot follow; use Md3ThemeTransition::between_themes instead (WP-26-11/MAT-03)"
    )]
    #[must_use]
    pub const fn new(from_scheme: Md3ColorScheme, to_scheme: Md3ColorScheme) -> Self {
        Self {
            from_scheme,
            to_scheme,
            from_theme: None,
            to_theme: None,
            elapsed_secs: 0.0,
            duration_secs: THEME_CHANGE_DURATION_SECS,
        }
    }

    /// Starts a transition with an explicit duration in seconds
    /// (sanitised: non-positive or non-finite snaps instantly).
    #[deprecated(
        note = "scheme-only transitions publish no Md3TransitionalTheme blend, so typography/density/ink and the ripple/button runtimes cannot follow; use Md3ThemeTransition::between_themes_with_duration instead (WP-26-11/MAT-03)"
    )]
    #[must_use]
    pub const fn with_duration(
        from_scheme: Md3ColorScheme,
        to_scheme: Md3ColorScheme,
        duration_secs: f32,
    ) -> Self {
        Self {
            from_scheme,
            to_scheme,
            from_theme: None,
            to_theme: None,
            elapsed_secs: 0.0,
            duration_secs: positive_or(duration_secs, 0.0),
        }
    }

    /// Starts a transition between two full themes, retaining both
    /// so [`Self::current_theme`] can evaluate [`Md3Theme::lerp`]
    /// per frame (colours, typography, density, and ink together).
    ///
    /// The duration is Flutter's `kThemeChangeDuration` (`200 ms`),
    /// unless the *target* theme requests Reduced Motion, in which
    /// case it snaps (`duration_secs == 0.0`). The schemes backing
    /// [`Self::from_scheme`]/[`Self::to_scheme`] are the themes' fully
    /// generated `color_scheme()` values, overrides included.
    #[must_use]
    pub fn between_themes(from: &Md3Theme, to: &Md3Theme) -> Self {
        Self::between_themes_with_duration(from, to, THEME_CHANGE_DURATION_SECS)
    }

    /// Starts a theme-built transition with an explicit duration in
    /// seconds (sanitised like [`Self::with_duration`]; a target theme
    /// with `reduced_motion` still snaps to `0.0`).
    #[must_use]
    pub fn between_themes_with_duration(
        from: &Md3Theme,
        to: &Md3Theme,
        duration_secs: f32,
    ) -> Self {
        let duration_secs = if to.reduced_motion {
            0.0
        } else {
            positive_or(duration_secs, 0.0)
        };
        Self {
            from_scheme: from.color_scheme(),
            to_scheme: to.color_scheme(),
            from_theme: Some(from.clone()),
            to_theme: Some(to.clone()),
            elapsed_secs: 0.0,
            duration_secs,
        }
    }

    /// Returns this transition with its duration replaced (sanitised;
    /// the elapsed time is clamped onto the new duration).
    #[must_use]
    pub fn with_duration_secs(mut self, duration_secs: f32) -> Self {
        self.duration_secs = positive_or(duration_secs, 0.0);
        if self.elapsed_secs > self.duration_secs {
            self.elapsed_secs = self.duration_secs;
        }
        self
    }

    /// The scheme the blend started from.
    #[must_use]
    pub const fn from_scheme(&self) -> Md3ColorScheme {
        self.from_scheme
    }

    /// The scheme the blend ends at (exact target at completion).
    #[must_use]
    pub const fn to_scheme(&self) -> Md3ColorScheme {
        self.to_scheme
    }

    /// The full source theme, when this transition was built from
    /// themes ([`Self::between_themes`]); `None` for scheme-only
    /// transitions ([`Self::new`]).
    #[must_use]
    pub const fn from_theme(&self) -> Option<&Md3Theme> {
        self.from_theme.as_ref()
    }

    /// The full target theme, when this transition was built from
    /// themes ([`Self::between_themes`]); `None` for scheme-only
    /// transitions ([`Self::new`]).
    #[must_use]
    pub const fn to_theme(&self) -> Option<&Md3Theme> {
        self.to_theme.as_ref()
    }

    /// Elapsed seconds since the transition started.
    #[must_use]
    pub const fn elapsed_secs(&self) -> f32 {
        self.elapsed_secs
    }

    /// Total duration in seconds (`0.0` snaps).
    #[must_use]
    pub const fn duration_secs(&self) -> f32 {
        self.duration_secs
    }

    /// Returns `true` while the blend is still running.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.elapsed_secs < self.duration_secs
    }

    /// Returns `true` once the blend has reached its target.
    #[must_use]
    pub const fn is_finished(&self) -> bool {
        !self.is_active()
    }

    /// Raw (uneased) progress in `0.0..=1.0`; a zero-duration or
    /// finished transition reports `1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        if self.duration_secs <= 0.0 {
            1.0
        } else {
            (self.elapsed_secs / self.duration_secs).clamp(0.0, 1.0)
        }
    }

    /// Progress eased by `fastOutSlowIn`
    /// (`cubic-bezier(0.4, 0.0, 0.2, 1.0)`, Flutter's `AnimatedTheme`
    /// curve) — the value actually fed into the scheme blend.
    #[must_use]
    pub fn eased_progress(&self) -> f32 {
        sample_cubic(FAST_OUT_SLOW_IN, self.progress())
    }

    /// The full theme to publish right now: the exact endpoint themes
    /// outside the open interval, the `fastOutSlowIn`-eased
    /// [`Md3Theme::lerp`] blend inside it (Flutter's `AnimatedTheme`
    /// evaluating `ThemeData.lerp`, `theme.dart:313-317`).
    ///
    /// Returns `None` for scheme-only transitions, which carry no
    /// typography, density, or ink endpoints to blend.
    #[must_use]
    pub fn current_theme(&self) -> Option<Md3Theme> {
        let (from, to) = (self.from_theme.as_ref()?, self.to_theme.as_ref()?);
        let progress = self.progress();
        if progress <= 0.0 {
            return Some(from.clone());
        }
        if progress >= 1.0 {
            return Some(to.clone());
        }
        Some(from.clone().lerp(to.clone(), self.eased_progress()))
    }

    /// The scheme to publish right now: the exact endpoints outside
    /// the open interval, the `fastOutSlowIn`-eased
    /// [`Md3ColorScheme::lerp`] blend inside it.
    ///
    /// Flutter's `ThemeData.lerp` lerps the `colorScheme` field directly
    /// (`ColorScheme.lerp`, `theme_data.dart:1966`) while the remaining fields
    /// lerp through [`Md3Theme::lerp`].
    ///
    /// The transition therefore publishes the scheme blend here and the
    /// full-theme blend via [`Self::current_theme`], each field following its
    /// own Flutter rule in the same frame.
    #[must_use]
    pub fn current_scheme(&self) -> Md3ColorScheme {
        let progress = self.progress();
        if progress <= 0.0 {
            return self.from_scheme;
        }
        if progress >= 1.0 {
            return self.to_scheme;
        }
        self.from_scheme.lerp(self.to_scheme, self.eased_progress())
    }

    /// Advances the blend by `delta_secs` (sanitised: non-positive or
    /// non-finite deltas are ignored) and returns `true` when the
    /// call was consumed by a running transition.
    pub fn advance(&mut self, delta_secs: f32) -> bool {
        if !self.is_active() {
            return false;
        }
        let delta = positive_or(delta_secs, 0.0);
        self.elapsed_secs = (self.elapsed_secs + delta).min(self.duration_secs);
        true
    }
}

/// Resolves the scheme for `theme`, preferring a published
/// [`Md3TransitionalScheme`] override when one is present.
///
/// This is the global (scope-less) hook the colour sync uses;
/// scope-aware resolution lives in `theme_scope`. The effect
/// runtimes resolve per entity through `theme_scope` instead
/// (WP-26-11/MAT-03), falling back to this transitional scheme
/// only through the effective-theme path.
pub(crate) fn resolve_scheme_with_transitional(
    theme: &Md3Theme,
    shared: Option<&mut Md3SchemeCache>,
    transitional: Option<&Md3TransitionalScheme>,
) -> Md3ColorScheme {
    transitional
        .and_then(Md3TransitionalScheme::scheme)
        .unwrap_or_else(|| resolve_scheme(theme, shared))
}

/// Steps the running [`Md3ThemeTransition`] and publishes its current
/// theme and scheme into [`Md3TransitionalTheme`] /
/// [`Md3TransitionalScheme`] for the foundational syncs in the same
/// frame.
///
/// Registered by `Md3CorePlugin` directly before
/// `sync_theme_colors_system` (the typography, elevation, and
/// touch-target syncs run after it in the same chain, so they see
/// the same frame's blend).
///
/// All resources are optional so the system is safe to register
/// standalone: without a transition resource it does nothing, and
/// without an override resource the blend still advances but is never
/// published.
///
/// Scheme-only transitions publish no theme (and clear any stale theme
/// override).
///
/// When the transition finishes, the exact target stays published for one
/// frame; the next run clears both overrides, which marks the resources
/// changed and forces one final sync pass against the installed target theme
/// before going idle again. A finished transition never re-marks an override
/// changed on idle frames.
pub fn advance_theme_transition_system(
    time: Option<Res<Time>>,
    transition: Option<ResMut<Md3ThemeTransition>>,
    transitional: Option<ResMut<Md3TransitionalScheme>>,
    transitional_theme: Option<ResMut<Md3TransitionalTheme>>,
) {
    let Some(mut transition) = transition else {
        return;
    };
    if transition.is_active() {
        let delta = time.map_or(0.0, |time| time.delta_secs());
        transition.advance(delta);
        if let Some(mut transitional) = transitional {
            transitional.set(transition.current_scheme());
        }
        if let Some(mut transitional_theme) = transitional_theme {
            match transition.current_theme() {
                Some(theme) => transitional_theme.set(theme),
                None if transitional_theme.is_active() => {
                    transitional_theme.clear();
                }
                None => {}
            }
        }
    } else {
        if let Some(mut transitional) = transitional
            && transitional.is_active()
        {
            transitional.clear();
        }
        if let Some(mut transitional_theme) = transitional_theme
            && transitional_theme.is_active()
        {
            transitional_theme.clear();
        }
    }
}

#[cfg(test)]
#[allow(
    deprecated,
    reason = "pins the deprecated scheme-only constructors' historical behaviour (WP-26-11/MAT-03)"
)]
mod tests {
    use super::{Md3ThemeTransition, THEME_CHANGE_DURATION_SECS};
    use bevy_ui_foundation::numeric::{lerp, lerp_srgba};

    use crate::foundations::color::Md3ColorScheme;
    use crate::foundations::motion::{FAST_OUT_SLOW_IN, sample_cubic};
    use crate::foundations::text_theme::{Md3TextTheme, PartialTypeStyle};
    use crate::foundations::theme::{Md3Theme, ThemeMode};
    use crate::foundations::typography::TypeScaleToken;
    use crate::foundations::visual_density::Md3VisualDensity;

    #[test]
    fn theme_change_duration_matches_flutter_k_theme_change_duration() {
        // `kThemeChangeDuration = Duration(milliseconds: 200)`
        // (`material/constants.dart:39`).
        assert!((THEME_CHANGE_DURATION_SECS - 0.2).abs() < 1.0e-6);
    }

    #[test]
    fn transition_blends_schemes_with_fast_out_slow_in_and_exact_endpoints() {
        let from = Md3ColorScheme::default_light();
        let to = Md3ColorScheme::default_dark();
        let mut transition = Md3ThemeTransition::new(from, to);
        assert!(transition.is_active());
        assert_eq!(transition.current_scheme(), from);

        transition.advance(0.1);
        assert_eq!(transition.progress(), 0.5);
        let eased = sample_cubic(FAST_OUT_SLOW_IN, 0.5);
        assert_eq!(transition.eased_progress(), eased);
        assert_eq!(transition.current_scheme(), from.lerp(to, eased));
        // The blend is genuinely halfway through the sRGB channel
        // range for the primary role (not snapped to either side).
        let mid_primary = transition.current_scheme().primary.to_srgba();
        let expected = lerp_srgba(from.primary, to.primary, eased).to_srgba();
        assert!((mid_primary.red - expected.red).abs() < 1.0e-6);
        assert!((mid_primary.green - expected.green).abs() < 1.0e-6);
        assert!((expected.red - from.primary.to_srgba().red).abs() > 0.01);
        assert!((expected.red - to.primary.to_srgba().red).abs() > 0.01);

        transition.advance(10.0);
        assert!(transition.is_finished());
        assert_eq!(transition.current_scheme(), to);
        // A finished transition ignores further deltas.
        assert!(!transition.advance(1.0));
        assert_eq!(transition.current_scheme(), to);
    }

    #[test]
    fn zero_and_sanitised_durations_snap_to_the_target() {
        let from = Md3ColorScheme::default_light();
        let to = Md3ColorScheme::default_dark();
        for duration in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            let transition = Md3ThemeTransition::with_duration(from, to, duration);
            assert_eq!(transition.duration_secs(), 0.0);
            assert!(transition.is_finished());
            assert_eq!(transition.current_scheme(), to);
        }
        // The registered default is finished and publishes nothing new.
        let default = Md3ThemeTransition::default();
        assert!(default.is_finished());
        assert_eq!(default.from_scheme(), default.to_scheme());
    }

    #[test]
    fn between_themes_uses_the_target_themes_reduced_motion() {
        let light = Md3Theme::default().with_mode(ThemeMode::Light);
        let dark = Md3Theme::default().with_mode(ThemeMode::Dark);
        let transition = Md3ThemeTransition::between_themes(&light, &dark);
        assert!((transition.duration_secs() - THEME_CHANGE_DURATION_SECS).abs() < 1.0e-6);
        assert_eq!(transition.from_scheme(), light.color_scheme());
        assert_eq!(transition.to_scheme(), dark.color_scheme());

        let calm_dark = dark.clone().with_reduced_motion(true);
        let snapped = Md3ThemeTransition::between_themes(&light, &calm_dark);
        assert_eq!(snapped.duration_secs(), 0.0);
        assert_eq!(snapped.current_scheme(), calm_dark.color_scheme());

        // The fluent duration setter sanitises and clamps elapsed.
        let mut transition = Md3ThemeTransition::new(light.color_scheme(), dark.color_scheme());
        transition.advance(10.0);
        let shortened = transition.with_duration_secs(0.05);
        assert_eq!(shortened.duration_secs(), 0.05);
        assert!(shortened.is_finished());
        assert_eq!(shortened.current_scheme(), dark.color_scheme());
    }

    #[test]
    fn between_themes_blends_the_full_theme_not_only_the_scheme() {
        // Flutter `AnimatedTheme` evaluates `ThemeData.lerp`
        // (`theme.dart:313-317`, `theme_data.dart:1938-1986`):
        // colours, typography, density, and ink move together.
        fn body_theme(mode: ThemeMode, size_sp: f32, density: Md3VisualDensity) -> Md3Theme {
            Md3Theme {
                mode,
                visual_density: density,
                text_theme: Some(
                    Md3TextTheme::default()
                        .with_body_medium(PartialTypeStyle::default().with_size_sp(size_sp)),
                ),
                ..Md3Theme::default()
            }
        }
        let from = body_theme(ThemeMode::Light, 14.0, Md3VisualDensity::STANDARD);
        let to = body_theme(ThemeMode::Dark, 28.0, Md3VisualDensity::COMPACT);
        let mut transition = Md3ThemeTransition::between_themes(&from, &to);
        assert_eq!(transition.from_theme(), Some(&from));
        assert_eq!(transition.to_theme(), Some(&to));
        assert_eq!(transition.current_theme(), Some(from.clone()));

        // Just after the start the discrete appearance still
        // belongs to the source (t < 0.5 keeps `a`).
        transition.advance(0.01);
        assert_eq!(
            transition.current_theme().map(|theme| theme.mode),
            Some(ThemeMode::Light)
        );

        transition.advance(0.09);
        let eased = transition.eased_progress();
        assert!(eased > 0.5 && eased < 1.0);
        let blended = transition.current_theme().unwrap_or_default();
        assert_eq!(blended, from.clone().lerp(to.clone(), eased));
        // Discrete fields flipped with the eased midpoint.
        assert_eq!(blended.mode, ThemeMode::Dark);
        // Density blends linearly (VisualDensity.lerp).
        assert_eq!(
            blended.visual_density,
            Md3VisualDensity::STANDARD.lerp(Md3VisualDensity::COMPACT, eased)
        );
        // Ink colours blend through their resolved values.
        assert_eq!(
            blended.hover_color,
            Some(lerp_srgba(
                from.ink_colors().hover,
                to.ink_colors().hover,
                eased
            ))
        );
        // Text-theme slots blend size-wise (TextTheme.lerp).
        let blended_size = blended
            .text_theme
            .as_ref()
            .and_then(|theme| theme.slot(TypeScaleToken::BodyMedium))
            .and_then(|patch| patch.size_sp);
        assert_eq!(blended_size, Some(lerp(14.0, 28.0, eased)));
        // The published scheme follows Flutter's `colorScheme`
        // field rule: a direct lerp of the endpoint schemes.
        assert_eq!(
            transition.current_scheme(),
            from.color_scheme().lerp(to.color_scheme(), eased)
        );

        transition.advance(10.0);
        assert!(transition.is_finished());
        assert_eq!(transition.current_theme().as_ref(), Some(&to));

        // Explicit-duration theme transitions still snap when the
        // target requests Reduced Motion.
        let calm = to.with_reduced_motion(true);
        let snapped = Md3ThemeTransition::between_themes_with_duration(&from, &calm, 0.5);
        assert_eq!(snapped.duration_secs(), 0.0);
        assert_eq!(snapped.current_theme(), Some(calm));

        // Scheme-only transitions carry no theme to blend.
        let scheme_only = Md3ThemeTransition::new(
            Md3ColorScheme::default_light(),
            Md3ColorScheme::default_dark(),
        );
        assert_eq!(scheme_only.from_theme(), None);
        assert_eq!(scheme_only.current_theme(), None);
    }

    #[test]
    fn non_finite_deltas_do_not_advance_the_blend() {
        let mut transition = Md3ThemeTransition::new(
            Md3ColorScheme::default_light(),
            Md3ColorScheme::default_dark(),
        );
        transition.advance(f32::NAN);
        assert_eq!(transition.elapsed_secs(), 0.0);
        transition.advance(-1.0);
        assert_eq!(transition.elapsed_secs(), 0.0);
        transition.advance(f32::INFINITY);
        assert_eq!(transition.elapsed_secs(), 0.0);
    }
}

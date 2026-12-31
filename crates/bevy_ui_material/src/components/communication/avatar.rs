//! Material Design 3 circle avatar.
//!
//! [`Md3CircleAvatar`] is the circular identity chip used by list tiles,
//! comment headers, and account surfaces. It mirrors Flutter's `CircleAvatar`
//! (`material/circle_avatar.dart`) in the Material 3 configuration:
//!
//! * `40 × 40 dp` by default (`radius: 20`), resizable through
//!   `minRadius`/`maxRadius`,
//! * [`SemanticToken::PrimaryContainer`] fill with
//!   [`SemanticToken::OnPrimaryContainer`] initials,
//! * `titleMedium` label that does **not** follow the platform text scale,
//!   because Flutter wraps the child in `MediaQuery.withNoTextScaling`,
//! * a `200 ms` linear lerp of diameter (minimum and maximum) and background
//!   ([`Md3CircleAvatarTransition`])
//!   when the style changes at runtime, mirroring Flutter's `AnimatedContainer`
//!   with `kThemeChangeDuration`.

use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut as _;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::picking::Pickable;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, TextFont};
use bevy::time::Time;
use bevy::ui::{AlignItems, BackgroundColor, BorderRadius, JustifyContent, Node, Val};
use bevy_ui_foundation::numeric::lerp;
use bevy_ui_foundation::{EasingCurve, TimedColor, TimedCurve};

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::theme::{
    Md3SchemeCache, Md3Theme, ThemeBackgroundColor, ThemeTextColor, resolve_scheme,
};
use crate::foundations::typography::{ThemeTextScaleClamp, ThemeTypography, TypeScaleToken};

/// Default radius of a circle avatar in device-independent pixels.
///
/// Flutter's `CircleAvatar._defaultRadius` is `20.0`, which is the size
/// recommended for `ListTile.leading`.
pub const DEFAULT_AVATAR_RADIUS_DP: f32 = 20.0;

/// Duration of the avatar diameter/background lerp in seconds.
///
/// Flutter's `CircleAvatar` builds an `AnimatedContainer` with
/// `duration: kThemeChangeDuration` (`200 ms`,
/// `material/constants.dart:39`); `AnimatedContainer`'s default curve is
/// linear, so the lerp below is linear. Reduced Motion snaps to the target.
pub const AVATAR_TRANSITION_DURATION_SECS: f32 = 0.2;

/// Persistent content of a Material Design 3 circle avatar.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3CircleAvatarState {
    /// Initials or short label shown when the avatar has no image.
    pub initials: Option<String>,
    /// Minimum avatar diameter in device-independent pixels.
    pub min_diameter_dp: f32,
    /// Maximum avatar diameter in device-independent pixels.
    ///
    /// `None` means unconstrained, matching Flutter's default
    /// `maxRadius = double.infinity`.
    pub max_diameter_dp: Option<f32>,
    /// Accessible name override.
    pub label: Option<String>,
    /// Explicit fill colour (`backgroundColor`).
    ///
    /// Stored on the state (the builder used to keep it only at spawn time)
    /// so a runtime change can drive the `200 ms` background lerp in
    /// [`Md3CircleAvatarTransition`]. `None` resolves to
    /// [`SemanticToken::PrimaryContainer`].
    pub background_color: Option<Color>,
    /// Explicit initials colour (`foregroundColor`).
    ///
    /// Stored for completeness; the initials colour is applied at spawn and
    /// is not part of the diameter/background lerp.
    pub foreground_color: Option<Color>,
}

impl Md3CircleAvatarState {
    /// Returns the fixed or minimum radius in device-independent pixels.
    #[must_use]
    pub const fn radius_dp(&self) -> f32 {
        self.min_diameter_dp * 0.5
    }

    /// Returns the maximum radius in device-independent pixels, when bounded.
    #[must_use]
    pub const fn max_radius_dp(&self) -> Option<f32> {
        match self.max_diameter_dp {
            Some(diameter) => Some(diameter * 0.5),
            None => None,
        }
    }

    /// Returns `true` for a fixed-size avatar.
    #[must_use]
    pub const fn is_fixed(&self) -> bool {
        match self.max_diameter_dp {
            Some(diameter) => diameter <= self.min_diameter_dp,
            None => false,
        }
    }

    /// Resolves the avatar fill role.
    #[must_use]
    pub const fn background_color(scheme: &Md3ColorScheme) -> Color {
        scheme.primary_container
    }

    /// Resolves the initials role.
    #[must_use]
    pub const fn foreground_color(scheme: &Md3ColorScheme) -> Color {
        scheme.on_primary_container
    }

    /// Returns the avatar fill token.
    #[must_use]
    pub const fn background_token() -> SemanticToken {
        SemanticToken::PrimaryContainer
    }

    /// Returns the initials token.
    #[must_use]
    pub const fn foreground_token() -> SemanticToken {
        SemanticToken::OnPrimaryContainer
    }

    /// Returns the target diameter (twice [`Self::radius_dp`]) the painted
    /// node lerps towards when the radius changes at runtime.
    #[must_use]
    pub const fn target_diameter_dp(&self) -> f32 {
        self.min_diameter_dp
    }
}

/// Runtime diameter/background lerp of a spawned [`Md3CircleAvatar`].
///
/// Flutter's `CircleAvatar` paints through an `AnimatedContainer`
/// (`material/circle_avatar.dart:224-231`) whose constraints and decoration
/// colour animate over `kThemeChangeDuration` (`200 ms`, linear default
/// curve) whenever the widget configuration changes.
///
/// This component carries the same interpolation for the crate's `bevy_ui`
/// surface: when the state's target diameter, maximum diameter, or explicit
/// background changes, [`advance_avatar_transitions_system`] starts a
/// `200 ms` linear lerp from the currently displayed values and paints the
/// node from them.
///
/// A finite maximum diameter lerps together with the diameter, because
/// `BoxConstraints.lerp` interpolates every constraint field; becoming
/// bounded or unbounded cannot interpolate finite/infinite values, so that
/// change applies directly. The initials colour is not part of the lerp.
///
/// Reduced Motion snaps the lerp to its target.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3CircleAvatarTransition {
    /// Diameter the lerp started from, in `dp`.
    pub from_diameter_dp: f32,
    /// Diameter the lerp is heading to, in `dp`.
    pub to_diameter_dp: f32,
    /// Background the lerp started from.
    pub from_background_color: Color,
    /// Background the lerp is heading to.
    pub to_background_color: Color,
    /// Elapsed lerp time in seconds.
    pub elapsed_secs: f32,
    /// Currently displayed diameter in `dp`.
    pub displayed_diameter_dp: f32,
    /// Currently displayed background colour.
    pub displayed_background_color: Color,
    /// Maximum diameter the lerp started from, in `dp` (`None` = unbounded).
    pub(crate) from_max_diameter_dp: Option<f32>,
    /// Maximum diameter the lerp is heading to, in `dp` (`None` = unbounded).
    pub(crate) to_max_diameter_dp: Option<f32>,
    /// Currently displayed maximum diameter in `dp` (`None` = unbounded).
    pub(crate) displayed_max_diameter_dp: Option<f32>,
    /// Foundation timed curves driving the diameter/background lerp.
    ///
    /// The `from_*`/`to_*`/`elapsed_secs`/`displayed_*` fields above are
    /// mirrors of these curves, kept so hosts can inspect the lerp the
    /// same way they did before the migration.
    pub(crate) diameter_curve: TimedCurve,
    /// Colour counterpart of [`Self::diameter_curve`].
    pub(crate) background_curve: TimedColor,
}

impl Md3CircleAvatarTransition {
    /// Creates a resting transition already settled on `diameter_dp`/`background`.
    #[must_use]
    pub fn resting(diameter_dp: f32, background: Color) -> Self {
        Self::resting_with_max(diameter_dp, Some(diameter_dp), background)
    }

    /// Creates a resting transition settled on the given maximum diameter.
    #[must_use]
    pub(crate) fn resting_with_max(
        diameter_dp: f32,
        max_diameter_dp: Option<f32>,
        background: Color,
    ) -> Self {
        Self {
            from_diameter_dp: diameter_dp,
            to_diameter_dp: diameter_dp,
            from_background_color: background,
            to_background_color: background,
            elapsed_secs: AVATAR_TRANSITION_DURATION_SECS,
            displayed_diameter_dp: diameter_dp,
            displayed_background_color: background,
            from_max_diameter_dp: max_diameter_dp,
            to_max_diameter_dp: max_diameter_dp,
            displayed_max_diameter_dp: max_diameter_dp,
            diameter_curve: TimedCurve::settled_at(diameter_dp),
            background_curve: TimedColor::settled_at(background),
        }
    }

    /// Returns the clamped linear lerp progress in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        self.diameter_curve.progress()
    }

    /// Returns `true` while the lerp is still running.
    #[must_use]
    pub fn is_animating(&self) -> bool {
        self.progress() < 1.0
    }
}

impl Default for Md3CircleAvatarTransition {
    fn default() -> Self {
        Self::resting(DEFAULT_AVATAR_RADIUS_DP * 2.0, Color::NONE)
    }
}

/// Builder for an [`Md3CircleAvatarState`].
#[derive(Debug, Clone)]
pub struct Md3CircleAvatar {
    initials: Option<String>,
    min_diameter_dp: f32,
    max_diameter_dp: Option<f32>,
    label: Option<String>,
    background_color: Option<Color>,
    foreground_color: Option<Color>,
}

impl Default for Md3CircleAvatar {
    fn default() -> Self {
        Self::new()
    }
}

impl Md3CircleAvatar {
    /// Creates a `40 dp` avatar with the Material 3 container colours.
    #[must_use]
    pub fn new() -> Self {
        Self {
            initials: None,
            min_diameter_dp: DEFAULT_AVATAR_RADIUS_DP * 2.0,
            max_diameter_dp: Some(DEFAULT_AVATAR_RADIUS_DP * 2.0),
            label: None,
            background_color: None,
            foreground_color: None,
        }
    }

    /// Sets the initials shown in the avatar.
    #[must_use]
    pub fn with_initials(mut self, initials: impl Into<String>) -> Self {
        self.initials = Some(initials.into());
        self
    }

    /// Sets both the minimum and maximum radius, like Flutter's `radius`.
    #[must_use]
    pub fn with_radius(mut self, radius_dp: f32) -> Self {
        let diameter = sanitize_diameter(radius_dp * 2.0, DEFAULT_AVATAR_RADIUS_DP * 2.0);
        self.min_diameter_dp = diameter;
        self.max_diameter_dp = Some(diameter);
        self
    }

    /// Sets the minimum radius, like Flutter's `minRadius`.
    ///
    /// Replaces an explicit [`Self::with_radius`]; Flutter asserts that
    /// `radius` and `minRadius`/`maxRadius` are mutually exclusive, here the
    /// last call wins.
    #[must_use]
    pub fn with_min_radius(mut self, radius_dp: f32) -> Self {
        self.min_diameter_dp = sanitize_diameter(radius_dp * 2.0, 0.0);
        if self.is_fixed_by_max() {
            self.max_diameter_dp = Some(self.min_diameter_dp);
        }
        self
    }

    /// Sets the maximum radius, like Flutter's `maxRadius`.
    #[must_use]
    pub fn with_max_radius(mut self, radius_dp: f32) -> Self {
        self.max_diameter_dp = Some(sanitize_diameter(radius_dp * 2.0, f32::MAX));
        self
    }

    /// Overrides the accessible name.
    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Overrides the avatar fill colour, like Flutter's `backgroundColor`.
    ///
    /// Without an override the avatar paints
    /// [`SemanticToken::PrimaryContainer`]. An explicit colour detaches the node
    /// from the theme binding so the override is not overwritten each frame.
    #[must_use]
    pub const fn with_background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Overrides the initials colour, like Flutter's `foregroundColor`.
    ///
    /// Without an override the initials paint
    /// [`SemanticToken::OnPrimaryContainer`].
    #[must_use]
    pub const fn with_foreground_color(mut self, color: Color) -> Self {
        self.foreground_color = Some(color);
        self
    }

    /// Builds the avatar state component.
    #[must_use]
    pub fn build(self) -> Md3CircleAvatarState {
        Md3CircleAvatarState {
            initials: self.initials,
            min_diameter_dp: self.min_diameter_dp,
            max_diameter_dp: self.max_diameter_dp,
            label: self.label,
            background_color: self.background_color,
            foreground_color: self.foreground_color,
        }
    }

    /// Spawns the avatar as a child of `parent`.
    ///
    /// The circle is a full-radius [`SemanticToken::PrimaryContainer`] node with
    /// centred `titleMedium` initials in
    /// [`SemanticToken::OnPrimaryContainer`]. The label is exposed as an image
    /// role, matching the semantics of a profile picture without a text
    /// alternative of its own.
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let background_override = self.background_color;
        let foreground_override = self.foreground_color;
        let state = self.build();
        let scheme = theme.color_scheme();
        let diameter = state.min_diameter_dp;
        let initials = state.initials.clone();
        let label = state
            .label
            .clone()
            .or_else(|| initials.clone())
            .unwrap_or_else(|| String::from("Avatar"));

        let max_diameter = sanitized_max_diameter(state.max_diameter_dp);
        let max_width = max_diameter.map_or(Val::Auto, Val::Px);
        let background =
            background_override.unwrap_or_else(|| Md3CircleAvatarState::background_color(&scheme));
        let foreground =
            foreground_override.unwrap_or_else(|| Md3CircleAvatarState::foreground_color(&scheme));

        let entity = commands
            .spawn((
                state,
                Md3CircleAvatarTransition::resting_with_max(diameter, max_diameter, background),
                Md3A11yMeta::new(Md3A11yRole::Image).with_label(label),
                ChildOf(parent),
                Node {
                    width: Val::Px(diameter),
                    height: Val::Px(diameter),
                    min_width: Val::Px(diameter),
                    min_height: Val::Px(diameter),
                    max_width,
                    max_height: max_width,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(diameter * 0.5)),
                    overflow: bevy::ui::Overflow::clip(),
                    ..Node::default()
                },
                BackgroundColor(background),
                Pickable::IGNORE,
            ))
            .id();

        if background_override.is_none() {
            commands
                .entity(entity)
                .insert(ThemeBackgroundColor::new(SemanticToken::PrimaryContainer));
        }

        if let Some(initials) = initials {
            let style = TypeScaleToken::TitleMedium.style();
            let text = commands
                .spawn((
                    Text::new(initials),
                    TextFont {
                        // Flutter disables text scaling inside the avatar
                        // (`MediaQuery.withNoTextScaling`), so the raw sp value is
                        // intentional here; the no-scaling clamp below pins the
                        // typography sync to the same factor.
                        font_size: FontSize::Px(style.size_sp),
                        ..TextFont::default()
                    },
                    TextColor(foreground),
                    ThemeTypography::new(TypeScaleToken::TitleMedium),
                    ThemeTextScaleClamp::no_scaling(),
                    Pickable::IGNORE,
                    ChildOf(entity),
                ))
                .id();
            if foreground_override.is_none() {
                commands
                    .entity(text)
                    .insert(ThemeTextColor::new(SemanticToken::OnPrimaryContainer));
            }
        }

        entity
    }

    /// Returns `true` when the maximum equals the minimum, i.e. the avatar is
    /// fixed-size.
    const fn is_fixed_by_max(&self) -> bool {
        match self.max_diameter_dp {
            Some(max) => max <= self.min_diameter_dp,
            None => false,
        }
    }
}

/// Clamps a diameter to a finite, non-negative value.
fn sanitize_diameter(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        fallback
    }
}

/// Returns a usable maximum bound, repairing direct state writes the
/// builder would already have sanitised (`None` stays unbounded).
fn sanitized_max_diameter(max_diameter_dp: Option<f32>) -> Option<f32> {
    max_diameter_dp.filter(|diameter| diameter.is_finite() && *diameter >= 0.0)
}

/// Interpolates the displayed maximum at `progress`.
///
/// Only two finite bounds interpolate, as in Flutter's `BoxConstraints.lerp`.
/// A change to or from the unbounded value applies directly.
fn displayed_max_diameter(from: Option<f32>, to: Option<f32>, progress: f32) -> Option<f32> {
    match (from, to) {
        (Some(from), Some(to)) if progress < 1.0 => Some(lerp(from, to, progress)),
        _ => to,
    }
}

/// Advances every avatar lerp and paints diameter/background onto its node.
///
/// A changed target diameter (state `min_diameter_dp`), maximum diameter
/// (`max_diameter_dp`), or explicit background colour starts a `200 ms`
/// linear lerp from the currently displayed values; a finite maximum lerps
/// with the diameter, while a change to or from the unbounded maximum
/// applies directly. Without a [`Md3Theme`] and without an override the
/// background target is left alone.
///
/// Reduced Motion snaps the lerp in the same frame it starts. Missing
/// [`Time`]/[`Md3Theme`] resources are tolerated headless. The advance
/// runs on a copy with `set_if_neq`, so a settled avatar marks nothing
/// changed.
pub fn advance_avatar_transitions_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    mut commands: Commands,
    mut avatars: Query<(
        Entity,
        &Md3CircleAvatarState,
        &mut Md3CircleAvatarTransition,
        &mut Node,
        &mut BackgroundColor,
        Option<&ThemeBackgroundColor>,
    )>,
) {
    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());
    let reduced_motion = theme.as_ref().is_some_and(|theme| theme.reduced_motion);
    // Resolved once before the loop through the shared cache instead of
    // regenerating the 43-role scheme per avatar per frame; without a
    // theme the background target stays unset, as before.
    let scheme = theme
        .as_deref()
        .map(|theme| resolve_scheme(theme, scheme_cache.as_deref_mut()));
    for (entity, state, mut transition_mut, mut node, mut background, theme_background) in
        &mut avatars
    {
        // Advance through a change-detection bypass and only mark the
        // transition changed when a field actually moved, so a settled
        // avatar stays silent. The node/background writes below stay
        // equality-guarded as before.
        let before: Md3CircleAvatarTransition = {
            let current: &Md3CircleAvatarTransition = &transition_mut;
            current.clone()
        };
        let transition = transition_mut.bypass_change_detection();
        let target_diameter =
            sanitize_diameter(state.target_diameter_dp(), transition.displayed_diameter_dp);
        let target_background = state
            .background_color
            .or_else(|| scheme.as_ref().map(Md3CircleAvatarState::background_color));
        let target_max_diameter = sanitized_max_diameter(state.max_diameter_dp);
        let target_changed = (target_diameter - transition.to_diameter_dp).abs() > f32::EPSILON
            || transition.to_max_diameter_dp != target_max_diameter
            || target_background.is_some_and(|target| target != transition.to_background_color);
        if target_changed {
            transition.from_diameter_dp = transition.displayed_diameter_dp;
            transition.to_diameter_dp = target_diameter;
            transition.from_max_diameter_dp = transition.displayed_max_diameter_dp;
            transition.to_max_diameter_dp = target_max_diameter;
            if let Some(target) = target_background {
                transition.from_background_color = transition.displayed_background_color;
                transition.to_background_color = target;
            }
            // Retarget the foundation curves from the currently displayed
            // values; their `step` owns the clock (and the Reduced Motion
            // snap), replacing the hand-rolled elapsed counter.
            transition.diameter_curve = TimedCurve::new(
                transition.displayed_diameter_dp,
                target_diameter,
                AVATAR_TRANSITION_DURATION_SECS,
                EasingCurve::Linear,
            );
            if let Some(target) = target_background {
                transition.background_curve = TimedColor::new(
                    transition.displayed_background_color,
                    target,
                    AVATAR_TRANSITION_DURATION_SECS,
                    EasingCurve::Linear,
                );
            }
            transition.elapsed_secs = 0.0;
            // An explicit runtime override must not be overwritten by the
            // theme binding the spawn installed for the token colour.
            if state.background_color.is_some() && theme_background.is_some() {
                commands.entity(entity).remove::<ThemeBackgroundColor>();
            }
        }
        let _ = transition.diameter_curve.step(delta_secs, reduced_motion);
        let _ = transition.background_curve.step(delta_secs, reduced_motion);
        transition.elapsed_secs = transition.diameter_curve.elapsed_secs;
        transition.displayed_diameter_dp = transition.diameter_curve.value();
        transition.displayed_background_color = transition.background_curve.value();
        // The maximum shares the diameter curve's clock and progress, so
        // both constraints move as one `BoxConstraints` lerp.
        transition.displayed_max_diameter_dp = displayed_max_diameter(
            transition.from_max_diameter_dp,
            transition.to_max_diameter_dp,
            transition.diameter_curve.progress(),
        );
        let diameter = Val::Px(transition.displayed_diameter_dp);
        if node.width != diameter {
            node.width = diameter;
        }
        if node.height != diameter {
            node.height = diameter;
        }
        if node.min_width != diameter {
            node.min_width = diameter;
        }
        if node.min_height != diameter {
            node.min_height = diameter;
        }
        let max_diameter = transition
            .displayed_max_diameter_dp
            .map_or(Val::Auto, Val::Px);
        if node.max_width != max_diameter {
            node.max_width = max_diameter;
        }
        if node.max_height != max_diameter {
            node.max_height = max_diameter;
        }
        let radius = BorderRadius::all(Val::Px(transition.displayed_diameter_dp * 0.5));
        if node.border_radius != radius {
            node.border_radius = radius;
        }
        if background.0 != transition.displayed_background_color {
            background.0 = transition.displayed_background_color;
        }
        if *transition != before {
            transition_mut.set_changed();
        }
    }
}

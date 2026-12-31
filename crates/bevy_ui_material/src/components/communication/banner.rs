//! Material Design 3 banner (`MaterialBanner`).
//!
//! A banner is a persistent, non-modal message at the top of the screen that
//! offers one or more actions. It is the heavier sibling of the transient
//! [`Md3Snackbar`](super::Md3Snackbar): it never auto-dismisses and it keeps
//! its actions beside the message when there is exactly one and they fit.
//!
//! The builder mirrors Flutter's `MaterialBanner` defaults
//! (`material/banner.dart`):
//!
//! * surface: [`SemanticToken::SurfaceContainerLow`] at
//!   [`ElevationLevel::Level0`] (Flutter's code default is `0.0`,
//!   `banner.dart:375`; the generated M3 token elevation of `1.0` at
//!   `banner.dart:500-502` is never consulted for the elevation),
//! * message: `bodyMedium` in [`SemanticToken::OnSurface`], with the text
//!   scale clamped to [`BANNER_MAX_CONTENT_TEXT_SCALE`] (`banner.dart:26`),
//! * actions: `labelLarge` in [`SemanticToken::Primary`], likewise clamped,
//! * action bar: `52 dp` minimum height with an `8 dp` gap, laid out as a
//!   foundation `OverflowBar` (end-aligned, flips to a column on overflow),
//! * one action sits in the content row, two or more stack below,
//! * a `1 dp` [`SemanticToken::OutlineVariant`] divider closes the banner when
//!   it has no elevation,
//! * a `250 ms` show/dismiss transition ([`Md3BannerTransition`]): height with
//!   `fastOutSlowIn` and a slide-out on exit, mounted during the exit.

#![allow(
    deprecated,
    reason = "the transition impl reads/writes its own deprecated mirror fields to keep host-posed values working"
)]

use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut as _;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::prelude::{EntityEvent, Text, TextColor};
use bevy::text::{FontSize, LetterSpacing, LineHeight, TextFont};
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BackgroundColor, ComputedNode, FlexDirection, JustifyContent, Node, Overflow,
    PositionType, UiRect, UiTransform, Val, Val2,
};
use bevy_ui_foundation::numeric::{fraction_or, non_negative_or};
use bevy_ui_foundation::{
    EasingCurve, MainAxisAlignment, OverflowBarAlignment, OverflowBarNode, TextDirection,
    TextScaler, VerticalDirection,
};

use super::feedback::{Md3EnterExitCurve, fast_out_slow_in};
use crate::components::actions::{Md3ButtonVariant, Md3CommonButton};
use crate::components::containment::{directional_padding, insets_to_rect};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3LiveRegion};
use crate::core::assets::Md3ButtonIcon;
use crate::core::events::Activate;
use crate::core::layout::Md3EdgeInsets;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::component_themes_more::Md3BannerThemeData;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::theme::{LayoutDirection, Md3Theme, ThemeBackgroundColor, ThemeTextColor};
use crate::foundations::typography::{ThemeTextScaleClamp, TypeScaleToken};

/// Minimum height of the banner action bar in device-independent pixels.
///
/// Flutter defaults `MaterialBanner.minActionBarHeight` to `52.0`.
pub const BANNER_MIN_ACTION_BAR_HEIGHT_DP: f32 = 52.0;

/// Gap between two banner actions in device-independent pixels.
///
/// Flutter lays the actions out in an `OverflowBar` with `spacing: 8`.
pub const BANNER_ACTION_GAP_DP: f32 = 8.0;

/// Horizontal padding around the banner action bar in device-independent
/// pixels.
///
/// Flutter wraps the action bar in `EdgeInsets.symmetric(horizontal: 8)`.
pub const BANNER_ACTION_BAR_PADDING_DP: f32 = 8.0;

/// Maximum text scale factor applied to the banner content and actions.
///
/// Flutter wraps the content and the action bar in
/// `MediaQuery.withClampedTextScaling(maxScaleFactor:
/// _kMaxContentTextScaleFactor)` with `_kMaxContentTextScaleFactor = 1.5`
/// (`material/banner.dart:26,404-420`), so larger accessibility scales do
/// not reflow the fixed banner hierarchy.
pub const BANNER_MAX_CONTENT_TEXT_SCALE: f32 = 1.5;

/// Horizontal and vertical padding of a multi-row banner in device-independent
/// pixels.
///
/// Flutter uses `EdgeInsetsDirectional.only(start: 16, top: 24, end: 16,
/// bottom: 4)` when the actions sit below the content.
const BANNER_CONTENT_PADDING_DP: (f32, f32, f32, f32) = (16.0, 24.0, 16.0, 4.0);

/// Padding of a single-row banner content in device-independent pixels.
///
/// Flutter uses `EdgeInsetsDirectional.only(start: 16, top: 2)` when one action
/// shares the content row.
const BANNER_SINGLE_ROW_PADDING_DP: (f32, f32, f32, f32) = (16.0, 2.0, 0.0, 0.0);

/// Space between the optional leading widget and the message.
const BANNER_LEADING_PADDING_DP: f32 = 16.0;

/// Bottom margin of an elevated banner in device-independent pixels.
///
/// Flutter defaults `margin` to `bottom: elevation > 0 ? 10 : 0`.
const BANNER_ELEVATED_MARGIN_DP: f32 = 10.0;

/// Show/dismiss transition duration of a banner in seconds.
///
/// Flutter's `_materialBannerTransitionDuration` is `250 ms`
/// (`material/banner.dart:24`), used by
/// `MaterialBanner.createAnimationController` for banners presented through
/// `ScaffoldMessenger`.
pub const BANNER_TRANSITION_DURATION_SECS: f32 = 0.25;

/// Show/dismiss transition of a spawned [`Md3Banner`].
///
/// Flutter wraps the banner in two animations over the single `250 ms`
/// controller (`material/banner.dart:24-25,300-315,438-470`):
///
/// * height: `Align(heightFactor: fastOutSlowIn(parent))`, and
/// * slide: a `SlideTransition` from `Offset(0, -1)` to `Offset.zero` driven
///   by `Threshold(0.0)`.
///
/// [`Self::height_factor`] ports the height curve exactly. For the slide,
/// Flutter's `Threshold(0.0)` holds the offset at zero for every parent value
/// above `0.0` and jumps to a full banner height up only at the dismissed
/// end state; this component instead interpolates the mounted exit as
/// `translateY = -exit × height` (`exit` is the fraction of the exit already
/// run, i.e. `height × (1.0 - progress)`), so the exit remains visible while
/// the banner is mounted.
///
/// The banner stays mounted until the exit completes ([`Self::is_mounted`]).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3BannerTransition {
    /// Entrance progress in `0.0..=1.0` (raw controller value).
    ///
    /// Deprecated mirror of the shared enter/exit curve: read
    /// [`Self::progress`] instead and drive the transition through
    /// [`Self::advance`]/[`Self::begin_exit`]/[`Self::show`]. The field
    /// stays readable (and is still adopted back when posed directly).
    #[deprecated(note = "mirror field; use progress() and advance()/begin_exit()")]
    pub enter: f32,
    /// Exit progress in `0.0..=1.0` (fraction of the exit already run).
    /// Deprecated mirror, see [`Self::enter`].
    #[deprecated(note = "mirror field; use progress() and advance()/begin_exit()")]
    pub exit: f32,
    /// Whether the exit is running. Deprecated mirror, see [`Self::enter`].
    #[deprecated(note = "mirror field; use progress() and advance()/begin_exit()")]
    pub exiting: bool,
    /// Largest measured natural height in `dp`, learned by
    /// [`sync_banner_transition_nodes_system`] from layout so the slide-out
    /// can be expressed in dp. `0.0` until the first layout pass.
    pub measured_height_dp: f32,
    /// Foundation timed curve driving the single parent progress.
    ///
    /// `enter`/`exit`/`exiting` above are mirrors of this curve (and of
    /// each other) kept for hosts that read or write them directly:
    /// [`Self::advance`] adopts manual field writes back into the curve
    /// before stepping it, then re-mirrors the fields from the curve.
    pub(crate) curve: Md3EnterExitCurve,
}

impl Default for Md3BannerTransition {
    fn default() -> Self {
        Self {
            enter: 0.0,
            exit: 0.0,
            exiting: false,
            measured_height_dp: 0.0,
            curve: Md3EnterExitCurve::settled_at(0.0),
        }
    }
}

impl Md3BannerTransition {
    /// Returns the single-parent controller value: `enter` while showing,
    /// `1.0 - exit` once exiting.
    #[must_use]
    pub fn progress(&self) -> f32 {
        let progress = if self.exiting {
            1.0 - fraction_or(self.exit, 0.0)
        } else {
            fraction_or(self.enter, 0.0)
        };
        progress.clamp(0.0, 1.0)
    }

    /// Returns the painted height factor: `fastOutSlowIn(progress)` in both
    /// directions (the Flutter height curve has no separate reverse curve).
    #[must_use]
    pub fn height_factor(&self) -> f32 {
        fast_out_slow_in(self.progress())
    }

    /// Returns the slide-out offset as a fraction of the banner height:
    /// `0.0` while showing, `-exit` while exiting (up by
    /// `height × (1.0 - progress)`), reaching `-1.0` at the dismissed end.
    #[must_use]
    pub fn slide_offset_fraction(&self) -> f32 {
        if self.exiting {
            -fraction_or(self.exit, 0.0)
        } else {
            0.0
        }
    }

    /// Returns the slide-out offset in `dp`, using the measured height.
    #[must_use]
    pub fn slide_offset_dp(&self) -> f32 {
        let height = non_negative_or(self.measured_height_dp, 0.0);
        self.slide_offset_fraction() * height
    }

    /// Returns `true` while the banner should stay mounted: always during
    /// the entrance/dwell, and during the exit until it completes.
    #[must_use]
    pub fn is_mounted(&self) -> bool {
        !(self.exiting && fraction_or(self.exit, 0.0) >= 1.0)
    }

    /// Restarts the entrance from `0.0` (for reusing a dismissed banner).
    pub fn show(&mut self) {
        self.enter = 0.0;
        self.exit = 0.0;
        self.exiting = false;
        self.curve = Md3EnterExitCurve::new(
            0.0,
            1.0,
            BANNER_TRANSITION_DURATION_SECS,
            EasingCurve::Linear,
        );
    }

    /// Starts the dismiss exit.
    ///
    /// The exit seeds from the current entrance progress
    /// (`exit = 1.0 - enter`) so the painted height is continuous when a
    /// banner is dismissed mid-entrance instead of jumping to full height.
    pub fn begin_exit(&mut self) {
        let current = self.progress();
        self.exiting = true;
        self.exit = 1.0 - current;
        self.curve = Md3EnterExitCurve::new(
            current,
            0.0,
            BANNER_TRANSITION_DURATION_SECS * current,
            EasingCurve::Linear,
        );
    }

    /// Alias for [`Self::begin_exit`].
    pub fn dismiss(&mut self) {
        self.begin_exit();
    }

    /// Advances the entrance and exit progress over
    /// [`BANNER_TRANSITION_DURATION_SECS`].
    ///
    /// The shared enter/exit curve owns the clock; Reduced Motion snaps
    /// straight to the end state (fully shown, or fully dismissed when
    /// exiting) through the curve's own reduced-motion step, mirroring
    /// Flutter's `accessibleNavigation`.
    pub fn advance(&mut self, delta_secs: f32, reduced_motion: bool) {
        let field_progress = self.progress().clamp(0.0, 1.0);
        let desired = if self.exiting { 0.0 } else { 1.0 };
        // Adopt manual `enter`/`exit` writes (hosts that pose the fields
        // directly) and retarget when the exit state flipped since the
        // curve was created; the retarget keeps the same linear rate, so
        // a seeded exit travels exactly the remaining progress.
        if (self.curve.to_value() - desired).abs() > f32::EPSILON
            || (field_progress - self.curve.value().clamp(0.0, 1.0)).abs() > 1e-4
        {
            self.curve = Md3EnterExitCurve::new(
                field_progress,
                desired,
                BANNER_TRANSITION_DURATION_SECS * (desired - field_progress).abs(),
                EasingCurve::Linear,
            );
        }
        let _ = self.curve.step(delta_secs, reduced_motion);
        let progress = self.curve.value().clamp(0.0, 1.0);
        if self.exiting {
            self.exit = 1.0 - progress;
            // Legacy mirror: while exiting, `enter` keeps advancing at the
            // same rate it did before the curve migration (from the
            // progress captured when the exit curve started).
            self.enter =
                (self.exit + 2.0f32.mul_add(self.curve.from_value(), -1.0)).clamp(0.0, 1.0);
        } else {
            self.enter = progress;
        }
    }
}

/// Full-height content wrapper inside a banner's clip surface.
///
/// The wrapper never shrinks (`flex_shrink: 0`), so its laid-out height is
/// the banner's natural height at every reveal fraction; the surface clips
/// it with an animated explicit height (Flutter's `Align(heightFactor:)`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3BannerClipContent;

/// Advances every banner transition by the frame delta.
///
/// Missing [`Time`] and [`Md3Theme`] resources are tolerated so the system
/// runs headless. The advance runs on a copy with `set_if_neq`, so a
/// settled banner marks nothing changed.
pub fn advance_banner_transitions_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut transitions: Query<&mut Md3BannerTransition>,
) {
    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());
    let reduced_motion = theme.as_ref().is_some_and(|theme| theme.reduced_motion);
    for mut transition in &mut transitions {
        let current: &Md3BannerTransition = &transition;
        let mut next = *current;
        next.advance(delta_secs, reduced_motion);
        transition.set_if_neq(next);
    }
}

/// Mirrors the banner transition onto the painted surface.
///
/// The height reveal is a clip, mirroring Flutter's
/// `Align(heightFactor: fastOutSlowIn(parent))`: the surface carries
/// `Overflow::clip()` and an animated explicit height
/// (`measured_height_dp × height_factor`, auto once fully shown), while
/// the [`Md3BannerClipContent`] wrapper inside keeps its natural height
/// (`flex_shrink: 0`) and is clipped by the surface.
///
/// The natural height is learned from the wrapper's layout ([`ComputedNode`])
/// and kept on the transition for the slide-out. The exit additionally
/// translates the surface upward; the Y scale stays at `1.0` (no squash).
pub fn sync_banner_transition_nodes_system(
    mut banners: Query<(
        &mut Md3BannerTransition,
        &mut UiTransform,
        &mut Node,
        &Children,
    )>,
    clip_contents: Query<&ComputedNode, With<Md3BannerClipContent>>,
) {
    for (mut transition, mut transform, mut node, children) in &mut banners {
        if let Some(content) = children
            .iter()
            .find(|child| clip_contents.contains(**child))
            && let Ok(computed) = clip_contents.get(*content)
        {
            let measured = computed.size().y * computed.inverse_scale_factor();
            if measured.is_finite()
                && measured > 0.0
                && (transition.measured_height_dp - measured).abs() > f32::EPSILON
            {
                transition.measured_height_dp = measured;
            }
        }
        if transform.scale != Vec2::ONE {
            transform.scale = Vec2::ONE;
        }
        let next_translation = Val2::new(Val::ZERO, Val::Px(transition.slide_offset_dp()));
        if transform.translation != next_translation {
            transform.translation = next_translation;
        }
        let height_factor = transition.height_factor();
        let next_height = if height_factor >= 1.0 {
            Val::Auto
        } else {
            Val::Px(transition.measured_height_dp * height_factor)
        };
        if node.height != next_height {
            node.height = next_height;
        }
    }
}

/// One action button of an [`Md3Banner`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md3BannerAction {
    /// Visible label of the action.
    pub label: String,
}

impl Md3BannerAction {
    /// Creates an action with `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

/// Identity of one spawned banner action button.
///
/// Flutter's `MaterialBanner.actions` are arbitrary widgets with their own
/// callbacks; the crate spawns stock buttons, so this component gives each
/// button its declaration index and owning banner. It is attached to the
/// button entity and lets a host match an [`Activate`] to the action that fired.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3BannerActionButton {
    /// Banner that owns the action.
    pub banner: Entity,
    /// Zero-based position in [`Md3BannerState::actions`].
    pub index: usize,
    /// Visible label of the action.
    pub label: String,
}

/// Emitted when a banner action button is activated.
///
/// The Bevy equivalent of invoking the callback of one entry in Flutter's
/// `MaterialBanner.actions`: the event carries the action's declaration index
/// and label so a host can dispatch to the matching handler. It is triggered on
/// the banner entity.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct Md3BannerActionPressed {
    /// The banner that owns the action.
    pub entity: Entity,
    /// Zero-based position of the activated action.
    pub index: usize,
    /// Visible label of the activated action.
    pub label: String,
}

/// Persistent content of a Material Design 3 banner.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3BannerState {
    /// Message text.
    pub message: String,
    /// Actions in declaration order.
    pub actions: Vec<Md3BannerAction>,
    /// Optional leading icon glyph.
    pub leading: Option<String>,
    /// Forces the actions below the message even when there is only one.
    pub force_actions_below: bool,
    /// Surface elevation.
    pub elevation: ElevationLevel,
}

impl Md3BannerState {
    /// Returns `true` when the actions share the message row.
    ///
    /// Flutter's rule is `actions.length == 1 && !forceActionsBelow`.
    #[must_use]
    pub const fn is_single_row(&self) -> bool {
        self.actions.len() == 1 && !self.force_actions_below
    }

    /// Returns `true` for a banner without actions.
    #[must_use]
    pub const fn is_actionless(&self) -> bool {
        self.actions.is_empty()
    }

    /// Returns the action labels in declaration order.
    #[must_use]
    pub fn action_labels(&self) -> Vec<&str> {
        self.actions
            .iter()
            .map(|action| action.label.as_str())
            .collect()
    }

    /// Resolves the surface fill role.
    #[must_use]
    pub const fn container_color(scheme: &Md3ColorScheme) -> Color {
        scheme.surface_container_low
    }

    /// Resolves the message text role.
    #[must_use]
    pub const fn text_color(scheme: &Md3ColorScheme) -> Color {
        scheme.on_surface
    }

    /// Resolves the action label role.
    #[must_use]
    pub const fn action_color(scheme: &Md3ColorScheme) -> Color {
        scheme.primary
    }

    /// Resolves the divider role.
    #[must_use]
    pub const fn divider_color(scheme: &Md3ColorScheme) -> Color {
        scheme.outline_variant
    }

    /// Returns the surface token.
    #[must_use]
    pub const fn container_token() -> SemanticToken {
        SemanticToken::SurfaceContainerLow
    }

    /// Returns the message token.
    #[must_use]
    pub const fn text_token() -> SemanticToken {
        SemanticToken::OnSurface
    }

    /// Returns the action token.
    #[must_use]
    pub const fn action_token() -> SemanticToken {
        SemanticToken::Primary
    }

    /// Returns the divider token.
    #[must_use]
    pub const fn divider_token() -> SemanticToken {
        SemanticToken::OutlineVariant
    }
}

/// Builder for an [`Md3BannerState`].
#[derive(Debug, Clone)]
pub struct Md3Banner {
    message: String,
    actions: Vec<Md3BannerAction>,
    leading: Option<String>,
    force_actions_below: bool,
    elevation: Option<ElevationLevel>,
    background_color: Option<Color>,
    divider_color: Option<Color>,
    padding: Option<Md3EdgeInsets>,
    leading_padding: Option<Md3EdgeInsets>,
    theme_data: Option<Md3BannerThemeData>,
}

impl Md3Banner {
    /// Creates a banner with Flutter's default elevation of zero.
    ///
    /// Flutter resolves the elevation as `widget.elevation ??
    /// bannerTheme.elevation ?? 0.0` (`material/banner.dart:375`), so a
    /// default banner paints the closing divider instead of a shadow and
    /// carries no bottom margin.
    ///
    /// The generated M3 defaults class declares `elevation: 1.0`
    /// (`banner.dart:500-502`), but `build` never reads `defaults.elevation`
    /// — only its background, divider, and text style.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            actions: Vec::new(),
            leading: None,
            force_actions_below: false,
            elevation: None,
            background_color: None,
            divider_color: None,
            padding: None,
            leading_padding: None,
            theme_data: None,
        }
    }

    /// Appends an action button.
    #[must_use]
    pub fn with_action(mut self, label: impl Into<String>) -> Self {
        self.actions.push(Md3BannerAction::new(label));
        self
    }

    /// Appends every label as an action, in order.
    #[must_use]
    pub fn with_actions<I, S>(mut self, labels: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.actions
            .extend(labels.into_iter().map(Md3BannerAction::new));
        self
    }

    /// Adds a leading icon glyph before the message.
    #[must_use]
    pub fn with_leading(mut self, glyph: impl Into<String>) -> Self {
        self.leading = Some(glyph.into());
        self
    }

    /// Forces the actions below the message even for a single action.
    #[must_use]
    pub const fn force_actions_below(mut self, force: bool) -> Self {
        self.force_actions_below = force;
        self
    }

    /// Sets the surface elevation.
    ///
    /// Flutter defaults the banner elevation to `0.0`
    /// (`material/banner.dart:375`). An [`ElevationLevel::Level0`] banner
    /// paints the closing divider instead of a shadow and carries no
    /// elevated bottom margin.
    #[must_use]
    pub const fn with_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = Some(elevation);
        self
    }

    /// Sets the component-theme overrides (`BannerThemeData`,
    /// WP-24-5) resolved under the widget parameters and over
    /// `Md3Theme::banner_theme`.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3BannerThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Overrides the banner fill colour, like Flutter's `backgroundColor`.
    ///
    /// Without an override the surface paints
    /// [`SemanticToken::SurfaceContainerLow`].
    #[must_use]
    pub const fn with_background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Overrides the closing divider colour, like Flutter's `dividerColor`.
    ///
    /// The divider is only painted at [`ElevationLevel::Level0`]. Without an
    /// override it paints [`SemanticToken::OutlineVariant`].
    #[must_use]
    pub const fn with_divider_color(mut self, color: Color) -> Self {
        self.divider_color = Some(color);
        self
    }

    /// Overrides the content padding, like Flutter's `padding`.
    ///
    /// Flutter defaults to `EdgeInsetsDirectional.only(start: 16, top: 24,
    /// end: 16, bottom: 4)` below the message, or `(start: 16, top: 2)` for
    /// a single-row banner (`material/banner.dart:349-354`). The insets are
    /// applied as physical left/right values, like every
    /// [`Md3EdgeInsets`] consumer in this crate.
    #[must_use]
    pub const fn with_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Overrides the leading-widget padding, like Flutter's
    /// `leadingPadding`.
    ///
    /// Flutter defaults to `EdgeInsetsDirectional.only(end: 16)`
    /// (`material/banner.dart:355-358`). The insets are applied as physical
    /// left/right values, like every [`Md3EdgeInsets`] consumer in this
    /// crate.
    #[must_use]
    pub const fn with_leading_padding(mut self, leading_padding: Md3EdgeInsets) -> Self {
        self.leading_padding = Some(leading_padding);
        self
    }

    /// Builds the banner state component.
    #[must_use]
    pub fn build(self) -> Md3BannerState {
        Md3BannerState {
            message: self.message,
            actions: self.actions,
            leading: self.leading,
            force_actions_below: self.force_actions_below,
            elevation: self.elevation.unwrap_or(ElevationLevel::Level0),
        }
    }

    /// Spawns the banner as a child of `parent`.
    ///
    /// The banner is announced politely as a status region, matching Flutter's
    /// `Semantics(container: true, liveRegion: true)`. Every action is a stock
    /// text button ([`Md3CommonButton`] in its text variant), so activation,
    /// focus, and the ripple are shared with
    /// the rest of the crate.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        // WP-24-5: effective theme = builder clone filled from
        // `Md3Theme.banner_theme`, under the widget parameters.
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.banner_theme.as_ref());
        let builder_elevation = self.elevation;
        let background_override = self.background_color;
        let divider_override = self.divider_color;
        let padding_override = self.padding.or(theme_data.padding);
        let leading_padding_override = self.leading_padding.or(theme_data.leading_padding);
        let mut state = self.build();
        if let Some(elevation) = builder_elevation.or(theme_data.elevation) {
            state.elevation = elevation;
        }
        let scheme = theme.color_scheme();
        let background_token = theme_data
            .background_color
            .unwrap_or(SemanticToken::SurfaceContainerLow);
        let divider_token = theme_data
            .divider_color
            .unwrap_or(SemanticToken::OutlineVariant);
        let single_row = state.is_single_row();
        let message = state.message.clone();
        let leading = state.leading.clone();
        let actions: Vec<String> = state.actions.iter().map(|a| a.label.clone()).collect();
        let elevation = state.elevation;

        let (start, top, end, bottom) = if single_row {
            BANNER_SINGLE_ROW_PADDING_DP
        } else {
            BANNER_CONTENT_PADDING_DP
        };
        // Flutter resolves `widget.padding ?? bannerTheme.padding ?? default`
        // and `widget.leadingPadding ?? bannerTheme.leadingPadding ??` an
        // `end: 16` inset (`banner.dart:349-358`); the builder overrides
        // are the widget-level slot of that chain.
        let padding = padding_override.map_or_else(
            || directional_padding(theme.direction, start, top, end, bottom),
            insets_to_rect,
        );
        let leading_padding = leading_padding_override.map_or_else(
            || directional_padding(theme.direction, 0.0, 0.0, BANNER_LEADING_PADDING_DP, 0.0),
            insets_to_rect,
        );

        let mut surface = commands.spawn((
            state,
            Md3BannerTransition::default(),
            UiTransform::default(),
            Md3A11yMeta::new(Md3A11yRole::Status)
                .with_label(message.clone())
                .with_live(Md3LiveRegion::Polite),
            ChildOf(parent),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                // The surface is the clip container for the height reveal:
                // its explicit height animates and the full-height content
                // wrapper below is clipped (Flutter `Align(heightFactor:)`).
                overflow: Overflow::clip(),
                margin: UiRect::bottom(Val::Px(if elevation == ElevationLevel::Level0 {
                    0.0
                } else {
                    BANNER_ELEVATED_MARGIN_DP
                })),
                ..Node::default()
            },
            BackgroundColor(background_override.unwrap_or_else(|| scheme.color(background_token))),
            ThemeElevation::new(elevation),
            Pickable::IGNORE,
        ));

        let surface_entity = surface.id();

        if background_override.is_none() {
            surface.insert(ThemeBackgroundColor::new(background_token));
        }

        // The divider only replaces the shadow at elevation zero; an elevated
        // banner already separates itself from the content below. Flutter's
        // `Divider(height: 0)` paints its 1dp line inside the column's last
        // layout row without adding height (`banner.dart:440`); a bottom
        // border would add 1dp to the border-box height instead, so the
        // line is an absolute overlay on the surface's bottom edge.
        let divider = (elevation == ElevationLevel::Level0).then(|| {
            (
                divider_override.unwrap_or_else(|| scheme.color(divider_token)),
                divider_override.is_none(),
            )
        });

        surface.with_children(|banner| {
            banner
                .spawn((
                    Md3BannerClipContent,
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        // Never shrink below the natural height: the surface
                        // height animates the reveal and clips the overflow.
                        flex_shrink: 0.0,
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|content| {
                    let row_padding = padding;
                    content
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                padding: row_padding,
                                ..Node::default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|row| {
                            if let Some(glyph) = leading {
                                row.spawn((
                                    Md3ButtonIcon {
                                        icon: crate::core::assets::Md3IconId::Info,
                                    },
                                    Text::new(glyph),
                                    TextFont {
                                        font_size: FontSize::Px(theme.scaled_sp(24.0)),
                                        ..TextFont::default()
                                    },
                                    TextColor(scheme.color(SemanticToken::OnSurfaceVariant)),
                                    ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
                                    Node {
                                        padding: leading_padding,
                                        ..Node::default()
                                    },
                                    Pickable::IGNORE,
                                ));
                            }

                            let body = TypeScaleToken::BodyMedium.style();
                            // Flutter wraps the content in
                            // `MediaQuery.withClampedTextScaling(maxScaleFactor: 1.5)`
                            // (`banner.dart:26,404-412`) and installs
                            // `bodyMedium` (14 sp / 20 sp, `banner.dart:518`) as
                            // the text style, so both the font size and the line
                            // box follow the token height at the clamped scale
                            // — not the gallery's `height: 1.25` override.
                            let clamped_scale =
                                theme.clamped_text_scale(BANNER_MAX_CONTENT_TEXT_SCALE);
                            row.spawn((
                                Text::new(message),
                                TextFont {
                                    font_size: FontSize::Px(body.size_sp * clamped_scale),
                                    weight: body.font_weight(),
                                    ..TextFont::default()
                                },
                                // bodyMedium tracking (0.25 dp at scale 1):
                                // without it the message ends several dp
                                // short of Flutter's (parity #346).
                                LetterSpacing::Px(body.tracking_sp * clamped_scale),
                                LineHeight::Px(body.line_height_sp * clamped_scale),
                                TextColor(Md3BannerState::text_color(&scheme)),
                                ThemeTextColor::new(SemanticToken::OnSurface),
                                Node {
                                    flex_grow: 1.0,
                                    ..Node::default()
                                },
                                Pickable::IGNORE,
                            ));

                            if single_row && !actions.is_empty() {
                                spawn_action_bar(row, theme, &actions, surface_entity);
                            }
                        });

                    if !single_row && !actions.is_empty() {
                        content
                            .spawn((
                                banner_overflow_bar(theme),
                                Node {
                                    width: Val::Percent(100.0),
                                    min_height: Val::Px(BANNER_MIN_ACTION_BAR_HEIGHT_DP),
                                    flex_direction: FlexDirection::Row,
                                    justify_content: JustifyContent::End,
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(BANNER_ACTION_GAP_DP),
                                    padding: UiRect::horizontal(Val::Px(
                                        BANNER_ACTION_BAR_PADDING_DP,
                                    )),
                                    ..Node::default()
                                },
                                Pickable::IGNORE,
                            ))
                            .with_children(|bar| {
                                spawn_actions(bar, theme, &actions, surface_entity);
                            });
                    }
                });
        });

        if let Some((divider_color, themed)) = divider {
            surface.with_children(|banner| {
                let mut line = banner.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        right: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                        height: Val::Px(1.0),
                        ..Node::default()
                    },
                    BackgroundColor(divider_color),
                    Pickable::IGNORE,
                ));
                if themed {
                    line.insert(ThemeBackgroundColor::new(divider_token));
                }
            });
        }

        surface_entity
    }
}

impl Default for Md3Banner {
    fn default() -> Self {
        Self::new(String::new())
    }
}

/// Builds the foundation overflow-bar state for a banner action bar.
///
/// Flutter lays the actions out in an `OverflowBar(spacing: 8,
/// overflowAlignment: end)` (`material/banner.dart:366-370`, the widget's
/// `overflowAlignment` itself defaults to `end` at `:120`) inside the
/// `52 dp` minimum-height, `8 dp` horizontal-padding wrapper.
///
/// The foundation [`OverflowBarNode`] flips the bar to an end-aligned column
/// when the actions no longer fit, like `dialog_actions.rs`.
const fn banner_overflow_bar(theme: &Md3Theme) -> OverflowBarNode {
    let text_direction = match theme.direction {
        LayoutDirection::Rtl => TextDirection::Rtl,
        LayoutDirection::Ltr => TextDirection::Ltr,
    };
    OverflowBarNode {
        spacing: BANNER_ACTION_GAP_DP,
        alignment: Some(MainAxisAlignment::End),
        overflow_spacing: 0.0,
        overflow_alignment: OverflowBarAlignment::End,
        overflow_direction: VerticalDirection::Down,
        text_direction,
        horizontal: true,
        width_is_runtime_fill: false,
    }
}

/// Spawns the single-row action bar with the Flutter `52 dp` minimum height.
fn spawn_action_bar(
    row: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    actions: &[String],
    banner: Entity,
) {
    row.spawn((
        banner_overflow_bar(theme),
        Node {
            min_height: Val::Px(BANNER_MIN_ACTION_BAR_HEIGHT_DP),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::End,
            align_items: AlignItems::Center,
            column_gap: Val::Px(BANNER_ACTION_GAP_DP),
            padding: UiRect::horizontal(Val::Px(BANNER_ACTION_BAR_PADDING_DP)),
            ..Node::default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|bar| {
        spawn_actions(bar, theme, actions, banner);
    });
}

/// Spawns one stock text button per action label.
///
/// Flutter's `MaterialBanner.actions` are `TextButton`s with the full
/// M3 button surface (state layers, splash, 64x40 minimum), so the
/// actions spawn through [`Md3CommonButton`] in its text variant rather
/// than a bare button node. Every button additionally carries an
/// [`Md3BannerActionButton`] identity and reports
/// [`Md3BannerActionPressed`] on the banner when activated, so hosts can
/// tell which action fired just like Flutter's per-action callbacks.
fn spawn_actions(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    actions: &[String],
    banner: Entity,
) {
    // Flutter clamps the action bar's text scale to
    // `_kMaxContentTextScaleFactor = 1.5` (`banner.dart:26,413-420`).
    // The common button spawns its label at the theme scale, so a queued
    // pass pins the banner clamp (and the clamped size) onto the label
    // the button built, keeping the typography sync from regrowing it.
    let clamped_scale = theme.clamped_text_scale(BANNER_MAX_CONTENT_TEXT_SCALE);
    let label_size_sp = TypeScaleToken::LabelLarge.style().size_sp * clamped_scale;
    for (index, label) in actions.iter().enumerate() {
        let target = parent.target_entity();
        let button = Md3CommonButton::new(label.clone())
            .variant(Md3ButtonVariant::Text)
            .spawn(parent.commands_mut(), target, theme);
        let commands = parent.commands_mut();
        commands.entity(button).insert(Md3BannerActionButton {
            banner,
            index,
            label: label.clone(),
        });
        commands.entity(button).observe(on_banner_action_activate);
        commands.queue(move |world: &mut bevy::ecs::world::World| {
            if let Some(text_entity) = find_banner_action_label(world, button) {
                if let Some(mut font) = world.get_mut::<TextFont>(text_entity) {
                    font.font_size = FontSize::Px(label_size_sp);
                }
                world.entity_mut(text_entity).insert((
                    ThemeTextScaleClamp::new(0.0, BANNER_MAX_CONTENT_TEXT_SCALE),
                    TextScaler::clamped_max(BANNER_MAX_CONTENT_TEXT_SCALE),
                ));
            }
        });
    }
}

/// Finds the label text entity inside a spawned banner action button
/// (the only text descendant without an icon marker).
fn find_banner_action_label(world: &bevy::ecs::world::World, root: Entity) -> Option<Entity> {
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if world.get::<Text>(entity).is_some()
            && world.get::<Md3ButtonIcon>(entity).is_none()
            && entity != root
        {
            return Some(entity);
        }
        if let Some(children) = world.get::<Children>(entity) {
            stack.extend(children.iter());
        }
    }
    None
}

/// Reports the activated banner action on its banner entity.
fn on_banner_action_activate(
    activate: On<Activate>,
    buttons: Query<&Md3BannerActionButton>,
    mut commands: Commands,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    commands.trigger(Md3BannerActionPressed {
        entity: button.banner,
        index: button.index,
        label: button.label.clone(),
    });
}

#[cfg(test)]
mod tests {
    use super::Md3BannerTransition;

    #[test]
    fn begin_exit_mid_entrance_keeps_height_continuous() {
        let mut transition = Md3BannerTransition::default();
        transition.advance(0.125, false);
        let before = transition.height_factor();
        transition.begin_exit();
        assert!(
            (transition.height_factor() - before).abs() < 1e-6,
            "height must not jump when exiting mid-entrance"
        );
        assert!((transition.exit - 0.5).abs() < 1e-6);
        transition.advance(0.125, false);
        assert!(!transition.is_mounted());
    }
}

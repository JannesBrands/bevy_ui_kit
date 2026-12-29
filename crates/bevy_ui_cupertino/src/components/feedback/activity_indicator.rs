//! Cupertino activity indicators: the radial tick spinner and the linear
//! progress bar.
//!
//! Mirrors Flutter's `cupertino/activity_indicator.dart`: the radial spinner
//! paints eight ticks whose alphas fade around the ring, and the linear
//! indicator paints a rounded progress fill over a `systemFill` track.

use super::{
    AlignItems, Alpha, BackgroundColor, BorderRadius, ChildOf, Color, Commands, Component,
    CupertinoDynamicColor, CupertinoThemeData, Entity, JustifyContent, Node, PositionType, Query,
    Res, Rot2, Time, UiMotionConfig, UiTransform, Val, f32_to_usize, usize_to_f32,
};
use crate::components::shared::reduced_motion;
use crate::foundations::colors::CupertinoColors;
use crate::foundations::theme::CupertinoBgColor;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::query::{Changed, Without};
use bevy_ui_foundation::TickerGate;
use bevy_ui_foundation::display::BaseBackgroundColor;
use bevy_ui_foundation::numeric::{fraction_or, non_negative_or, positive_or};

// ---------------------------------------------------------------------------
// Activity indicator
// ---------------------------------------------------------------------------

/// Default spinner radius in logical pixels
/// (`_kDefaultIndicatorRadius`, `activity_indicator.dart`).
pub const ACTIVITY_INDICATOR_DEFAULT_RADIUS_DP: f32 = 10.0;

/// Number of radial ticks drawn by the spinner (`_kAlphaValues.length`).
pub const ACTIVITY_INDICATOR_TICK_COUNT: usize = 8;

/// Duration of one full spinner revolution in seconds (Flutter's
/// `AnimationController(duration: Duration(seconds: 1))`).
pub const ACTIVITY_INDICATOR_REVOLUTION_SECS: f32 = 1.0;

/// Tick alpha values extracted from the native iOS component for the spinning
/// frame (`_kAlphaValues`), in draw order.
const TICK_ALPHAS: [u8; ACTIVITY_INDICATOR_TICK_COUNT] = [47, 47, 47, 47, 72, 97, 122, 147];

/// Alpha used while the spinner is partially revealed
/// (`_partiallyRevealedAlpha`).
const PARTIALLY_REVEALED_ALPHA: u8 = 147;

/// Active tick colour: `0xFF3C3C44` light, `0xFFEBEBF5` dark
/// (`_kActiveTickColor`).
pub const ACTIVITY_INDICATOR_TICK_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgb_u8(0x3C, 0x3C, 0x44),
    Color::srgb_u8(0xEB, 0xEB, 0xF5),
);

/// Runtime state of a [`CupertinoActivityIndicator`].
#[derive(Component, Debug, Clone, PartialEq)]
pub struct CupertinoActivityIndicatorState {
    /// Spinner radius in logical pixels.
    pub radius: f32,
    /// Whether the spinner advances its rotation.
    pub animating: bool,
    /// Fraction of ticks revealed in `0.0..=1.0`.
    pub progress: f32,
    /// Current rotation in turns (`0.0..1.0`), advanced by the step system.
    pub rotation: f32,
    /// Tick colour override (Flutter's `color`); `None` paints the
    /// native [`ACTIVITY_INDICATOR_TICK_COLOR`].
    pub color: Option<CupertinoDynamicColor>,
}

impl Default for CupertinoActivityIndicatorState {
    fn default() -> Self {
        Self::new()
    }
}

impl CupertinoActivityIndicatorState {
    /// Creates a fully revealed, animating spinner with the default radius.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            radius: ACTIVITY_INDICATOR_DEFAULT_RADIUS_DP,
            animating: true,
            progress: 1.0,
            rotation: 0.0,
            color: None,
        }
    }

    /// Creates a non-animating spinner revealing `progress` ticks.
    ///
    /// Flutter asserts `0.0 <= progress <= 1.0`
    /// (`cupertino/activity_indicator.dart:63-70`); the same
    /// `debug_assert` guards this constructor (release builds keep the
    /// sanitised fraction).
    #[must_use]
    pub fn partially_revealed(progress: f32) -> Self {
        debug_assert!(
            progress.is_finite() && (0.0..=1.0).contains(&progress),
            "CupertinoActivityIndicator.partiallyRevealed progress must be in 0.0..=1.0"
        );
        Self {
            animating: false,
            progress: fraction_or(progress, 0.0),
            ..Self::new()
        }
    }

    /// Number of ticks currently painted.
    ///
    /// Matches Flutter's `for (i = 0; i < tickCount * progress; ++i)` loop,
    /// which paints `ceil(tickCount * progress)` ticks.
    #[must_use]
    pub fn visible_tick_count(&self) -> usize {
        let count = (usize_to_f32(ACTIVITY_INDICATOR_TICK_COUNT) * self.progress).ceil();
        if count <= 0.0 {
            0
        } else {
            f32_to_usize(count).min(ACTIVITY_INDICATOR_TICK_COUNT)
        }
    }

    /// Index of the tick at the head of the fading tail.
    #[must_use]
    pub fn active_tick(&self) -> usize {
        f32_to_usize((usize_to_f32(ACTIVITY_INDICATOR_TICK_COUNT) * self.rotation).floor())
            % ACTIVITY_INDICATOR_TICK_COUNT
    }

    /// Relative alpha of tick `index` in `0.0..=1.0`.
    ///
    /// Ticks beyond [`Self::visible_tick_count`] are transparent; while
    /// partially revealed every visible tick shares the native partial alpha,
    /// exactly like Flutter's painter.
    #[must_use]
    pub fn tick_alpha(&self, index: usize) -> f32 {
        if index >= self.visible_tick_count() {
            return 0.0;
        }
        if self.progress < 1.0 {
            return f32::from(PARTIALLY_REVEALED_ALPHA) / 255.0;
        }
        let active = self.active_tick();
        let phase =
            (index + ACTIVITY_INDICATOR_TICK_COUNT - active) % ACTIVITY_INDICATOR_TICK_COUNT;
        f32::from(TICK_ALPHAS[phase]) / 255.0
    }

    /// Advances the rotation by `dt_secs`.
    ///
    /// One revolution takes [`ACTIVITY_INDICATOR_REVOLUTION_SECS`]. Under
    /// Reduced Motion (or while not animating) the rotation is a static frame
    /// and the method returns `false`.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        if !self.animating || reduced_motion {
            return false;
        }
        let dt = positive_or(dt_secs, 0.0);
        if dt == 0.0 {
            return false;
        }
        self.rotation = (self.rotation + dt / ACTIVITY_INDICATOR_REVOLUTION_SECS).rem_euclid(1.0);
        true
    }
}

/// The painted colour of tick `index`: the default tick colour's
/// nominal alpha re-solved against the scaffold backdrop, or the
/// explicit host colour verbatim at its nominal alpha.
///
/// Flutter blends the tick alphas (`_kAlphaValues`,
/// `activity_indicator.dart:166`) in sRGB; Bevy blends in linear
/// space, where the same alpha paints pale. Solving against the
/// scaffold (the assumed backdrop, as elsewhere in the kit) lands
/// the linear blend on Flutter's sRGB bytes within the
/// least-squares fit. An explicit `color` is a host choice and
/// stays verbatim.
fn solved_tick_color(
    theme: &CupertinoThemeData,
    state: &CupertinoActivityIndicatorState,
    base_color: Color,
    index: usize,
) -> Color {
    let nominal_alpha = state.tick_alpha(index);
    if state.color.is_some() {
        return base_color.with_alpha(nominal_alpha);
    }
    let scaffold = theme.resolved_scaffold_background_color();
    let opaque = base_color.with_alpha(1.0);
    opaque.with_alpha(bevy_ui_foundation::srgb_matched_alpha(
        opaque,
        scaffold,
        nominal_alpha,
    ))
}

/// One radial tick of a [`CupertinoActivityIndicator`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActivityTick {
    /// Owning activity indicator root.
    pub owner: Entity,
    /// Tick index in draw order (`0..8`).
    pub index: usize,
}

/// Builder for an iOS activity indicator.
#[derive(Debug, Clone)]
pub struct CupertinoActivityIndicator {
    pub(super) radius_dp: f32,
    pub(super) animating: bool,
    pub(super) progress: f32,
    pub(super) color: Option<CupertinoDynamicColor>,
}

impl Default for CupertinoActivityIndicator {
    fn default() -> Self {
        Self::new()
    }
}

impl CupertinoActivityIndicator {
    /// Creates a fully revealed, animating spinner.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            radius_dp: ACTIVITY_INDICATOR_DEFAULT_RADIUS_DP,
            animating: true,
            progress: 1.0,
            color: None,
        }
    }

    /// Creates a non-animating spinner that reveals `progress` ticks
    /// (`CupertinoActivityIndicator.partiallyRevealed`).
    ///
    /// Flutter asserts `0.0 <= progress <= 1.0`
    /// (`cupertino/activity_indicator.dart:63-70`).
    #[must_use]
    pub fn partially_revealed(progress: f32) -> Self {
        debug_assert!(
            progress.is_finite() && (0.0..=1.0).contains(&progress),
            "CupertinoActivityIndicator.partiallyRevealed progress must be in 0.0..=1.0"
        );
        Self {
            radius_dp: ACTIVITY_INDICATOR_DEFAULT_RADIUS_DP,
            animating: false,
            progress: fraction_or(progress, 0.0),
            color: None,
        }
    }

    /// Overrides the tick colour (Flutter's `color`); the default is
    /// the native extracted tick colour.
    #[must_use]
    pub const fn color(mut self, color: CupertinoDynamicColor) -> Self {
        self.color = Some(color);
        self
    }

    /// Overrides the radius in logical pixels.
    ///
    /// Flutter asserts `radius > 0` (`cupertino/activity_indicator.dart:58`).
    #[must_use]
    pub fn radius(mut self, radius_dp: f32) -> Self {
        debug_assert!(
            radius_dp.is_finite() && radius_dp > 0.0,
            "CupertinoActivityIndicator radius must be > 0"
        );
        self.radius_dp = non_negative_or(radius_dp, ACTIVITY_INDICATOR_DEFAULT_RADIUS_DP);
        self
    }

    /// Enables or disables the rotation.
    #[must_use]
    pub const fn animating(mut self, animating: bool) -> Self {
        self.animating = animating;
        self
    }

    /// Sets the revealed tick fraction.
    ///
    /// Flutter asserts `0.0 <= progress <= 1.0`
    /// (`cupertino/activity_indicator.dart:68-69`).
    #[must_use]
    pub fn progress(mut self, progress: f32) -> Self {
        debug_assert!(
            progress.is_finite() && (0.0..=1.0).contains(&progress),
            "CupertinoActivityIndicator progress must be in 0.0..=1.0"
        );
        self.progress = fraction_or(progress, 0.0);
        self
    }

    /// Returns the configured state.
    #[must_use]
    pub const fn state(&self) -> CupertinoActivityIndicatorState {
        CupertinoActivityIndicatorState {
            radius: self.radius_dp,
            animating: self.animating,
            progress: self.progress,
            rotation: 0.0,
            color: self.color,
        }
    }

    /// Spawns the spinner under `parent` and returns the root entity.
    ///
    /// Every tick is a full-size rotated wrapper holding a small rounded bar at
    /// the top centre; the sync system animates their alphas instead of moving
    /// the nodes.
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let state = self.state();
        let diameter = state.radius * 2.0;
        let tick_width = (state.radius / 5.0).max(0.1);
        let tick_height = state.radius * 2.0 / 3.0;
        let tick_radius = (state.radius / ACTIVITY_INDICATOR_DEFAULT_RADIUS_DP).max(0.1);
        let root = commands
            .spawn((
                Node {
                    width: Val::Px(diameter),
                    height: Val::Px(diameter),
                    ..Node::default()
                },
                state.clone(),
                ChildOf(parent),
            ))
            .id();

        let base_color =
            theme.resolved_color(&state.color.unwrap_or(ACTIVITY_INDICATOR_TICK_COLOR));

        for index in 0..ACTIVITY_INDICATOR_TICK_COUNT {
            let angle = std::f32::consts::TAU * usize_to_f32(index)
                / usize_to_f32(ACTIVITY_INDICATOR_TICK_COUNT);
            let wrapper = commands
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Px(diameter),
                        height: Val::Px(diameter),
                        align_items: AlignItems::FlexStart,
                        justify_content: JustifyContent::Center,
                        ..Node::default()
                    },
                    UiTransform::from_rotation(Rot2::radians(angle)),
                    ChildOf(root),
                ))
                .id();
            commands.spawn((
                Node {
                    width: Val::Px(tick_width),
                    height: Val::Px(tick_height),
                    border_radius: BorderRadius::all(Val::Px(tick_radius)),
                    ..Node::default()
                },
                BackgroundColor(solved_tick_color(theme, &state, base_color, index)),
                CupertinoActivityTick { owner: root, index },
                ChildOf(wrapper),
            ));
        }

        root
    }
}

/// Advances every activity indicator's rotation from the frame delta.
///
/// `TickerMode` gate (WP-27-3/C-L16, ANIM-15): rotation is a plain
/// accumulator with no completion edge, so this step always accrues
/// it (a muted spinner's clock keeps running); the paint system
/// below suppresses tick writes for gated owners, so the spinner
/// freezes visually and jumps to its wall-clock rotation on
/// re-enable.
pub fn step_activity_indicators_system(
    time: Option<Res<Time>>,
    theme: Res<CupertinoThemeData>,
    motion: Option<Res<UiMotionConfig>>,
    mut indicators: Query<&mut CupertinoActivityIndicatorState>,
) {
    let dt = time.map_or_default(|time| time.delta_secs());
    let reduced_motion = reduced_motion(Some(&theme), motion.as_deref());
    for mut indicator in &mut indicators {
        // Advance on a plain copy: calling `advance` through `&mut`
        // marks the component even when it early-returns without
        // turning (not animating, reduced motion, zero delta), so a
        // resting spinner stayed changed on every frame.
        let current: &CupertinoActivityIndicatorState = &indicator;
        let mut next = current.clone();
        if next.advance(dt, reduced_motion) {
            indicator.set_if_neq(next);
        }
    }
}

/// Paints tick alphas and geometry from the owning indicator state.
///
/// Ticks whose owner sits under a disabled `TickerMode` gate are
/// not repainted (WP-27-3/ANIM-15); they jump to the accrued
/// rotation when the gate re-opens.
pub fn sync_activity_indicator_ticks_system(
    theme: Res<CupertinoThemeData>,
    indicators: Query<&CupertinoActivityIndicatorState>,
    mut ticks: Query<(
        Entity,
        &CupertinoActivityTick,
        &mut BackgroundColor,
        &mut Node,
        Option<&mut BaseBackgroundColor>,
    )>,
    ticker_gate: TickerGate,
    mut commands: Commands,
) {
    for (entity, tick, mut background, mut node, base) in &mut ticks {
        if !ticker_gate.allows(tick.owner) {
            continue;
        }
        let Ok(state) = indicators.get(tick.owner) else {
            continue;
        };
        let base_color =
            theme.resolved_color(&state.color.unwrap_or(ACTIVITY_INDICATOR_TICK_COLOR));
        let authored = solved_tick_color(&theme, state, base_color, tick.index);
        // Write the authored colour through the propagation base:
        // writing the live fill directly fights opacity propagation,
        // which re-derives it from the base (dimmed by any ancestor
        // `UiOpacity`), so both systems rewrote visible ticks every
        // frame. The live fill is still set on a real authored change
        // so hosts without the propagation pass paint it directly.
        let base_differs = base.as_ref().is_none_or(|stored| stored.0 != authored);
        if base_differs {
            match base {
                Some(mut stored) => {
                    stored.0 = authored;
                }
                None => {
                    commands
                        .entity(entity)
                        .insert(BaseBackgroundColor(authored));
                }
            }
            if background.0 != authored {
                background.0 = authored;
            }
        }
        let width = Val::Px((state.radius / 5.0).max(0.1));
        let height = Val::Px(state.radius * 2.0 / 3.0);
        if node.width != width {
            node.width = width;
        }
        if node.height != height {
            node.height = height;
        }
    }
}

// ---------------------------------------------------------------------------
// Linear activity indicator (M07)
// ---------------------------------------------------------------------------

/// Default height of the linear progress bar in logical pixels
/// (`height = 4.5`, `cupertino/activity_indicator.dart:234`).
pub const LINEAR_ACTIVITY_INDICATOR_DEFAULT_HEIGHT_DP: f32 = 4.5;

/// Runtime state of a [`CupertinoLinearActivityIndicator`].
#[derive(Component, Debug, Clone, PartialEq)]
pub struct CupertinoLinearActivityIndicatorState {
    /// Completed fraction in `0.0..=1.0`.
    pub progress: f32,
    /// Bar height in logical pixels.
    pub height_dp: f32,
    /// Progress colour override; `None` paints `activeBlue`
    /// (Flutter's default, `cupertino/activity_indicator.dart:246`).
    pub color: Option<CupertinoDynamicColor>,
}

/// Marker on the full-width track behind a linear indicator.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoLinearActivityIndicatorTrack {
    /// Owning linear indicator root.
    pub owner: Entity,
}

/// Marker on the filled progress portion of a linear indicator.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoLinearActivityIndicatorBar {
    /// Owning linear indicator root.
    pub owner: Entity,
}

/// An `iOS`-style determinate linear progress bar.
///
/// `CupertinoLinearActivityIndicator`
/// (`cupertino/activity_indicator.dart:214-290`): a `systemFill`
/// track with a rounded progress fill whose width is `progress`
/// of the track.
///
/// Flutter asserts `height > 0` and `0.0 <= progress <= 1.0`; the
/// same `debug_assert`s guard the builders here.
#[derive(Debug, Clone)]
pub struct CupertinoLinearActivityIndicator {
    pub(super) progress: f32,
    pub(super) height_dp: f32,
    pub(super) color: Option<CupertinoDynamicColor>,
}

impl Default for CupertinoLinearActivityIndicator {
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl CupertinoLinearActivityIndicator {
    /// Creates a bar at `progress` (`0.0..=1.0`) with the default
    /// 4.5 dp height.
    #[must_use]
    pub fn new(progress: f32) -> Self {
        debug_assert!(
            progress.is_finite() && (0.0..=1.0).contains(&progress),
            "CupertinoLinearActivityIndicator progress must be in 0.0..=1.0"
        );
        Self {
            progress: fraction_or(progress, 0.0),
            height_dp: LINEAR_ACTIVITY_INDICATOR_DEFAULT_HEIGHT_DP,
            color: None,
        }
    }

    /// Sets the completed fraction (`0.0..=1.0`, asserted).
    #[must_use]
    pub fn progress(mut self, progress: f32) -> Self {
        debug_assert!(
            progress.is_finite() && (0.0..=1.0).contains(&progress),
            "CupertinoLinearActivityIndicator progress must be in 0.0..=1.0"
        );
        self.progress = fraction_or(progress, 0.0);
        self
    }

    /// Overrides the bar height in logical pixels (default 4.5,
    /// asserted `> 0`).
    #[must_use]
    pub fn height(mut self, height_dp: f32) -> Self {
        debug_assert!(
            height_dp.is_finite() && height_dp > 0.0,
            "CupertinoLinearActivityIndicator height must be > 0"
        );
        self.height_dp = non_negative_or(height_dp, LINEAR_ACTIVITY_INDICATOR_DEFAULT_HEIGHT_DP);
        self
    }

    /// Overrides the progress colour (default `activeBlue`).
    #[must_use]
    pub const fn color(mut self, color: CupertinoDynamicColor) -> Self {
        self.color = Some(color);
        self
    }

    /// Returns the configured state.
    #[must_use]
    pub const fn state(&self) -> CupertinoLinearActivityIndicatorState {
        CupertinoLinearActivityIndicatorState {
            progress: self.progress,
            height_dp: self.height_dp,
            color: self.color,
        }
    }

    /// Spawns the bar under `parent` and returns the root entity.
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let state = self.state();
        let radius = BorderRadius::all(Val::Px(state.height_dp / 2.0));
        let root = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    min_height: Val::Px(state.height_dp),
                    ..Node::default()
                },
                state.clone(),
                ChildOf(parent),
            ))
            .id();
        commands.spawn((
            CupertinoLinearActivityIndicatorTrack { owner: root },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Px(state.height_dp),
                border_radius: radius,
                ..Node::default()
            },
            BackgroundColor(theme.resolved_color(&CupertinoColors::SYSTEM_FILL)),
            CupertinoBgColor(CupertinoColors::SYSTEM_FILL),
            ChildOf(root),
        ));
        let bar_color = state.color.unwrap_or(CupertinoColors::ACTIVE_BLUE);
        commands.spawn((
            CupertinoLinearActivityIndicatorBar { owner: root },
            Node {
                width: Val::Percent(state.progress.clamp(0.0, 1.0) * 100.0),
                height: Val::Px(state.height_dp),
                border_radius: radius,
                ..Node::default()
            },
            BackgroundColor(theme.resolved_color(&bar_color)),
            CupertinoBgColor(bar_color),
            ChildOf(root),
        ));
        root
    }
}

/// Repaints linear indicator tracks/bars from changed state
/// (progress width, height, and the bar's colour binding).
///
/// Colours themselves are owned by the spawn-time
/// [`CupertinoBgColor`] bindings, which re-resolve on theme
/// (brightness) and theme-scope changes without a state edit;
/// this pass only repoints the bar binding when the state's
/// colour changes.
pub fn sync_cupertino_linear_activity_indicators_system(
    states: Query<
        (Entity, &CupertinoLinearActivityIndicatorState),
        Changed<CupertinoLinearActivityIndicatorState>,
    >,
    mut tracks: Query<
        (&CupertinoLinearActivityIndicatorTrack, &mut Node),
        Without<CupertinoLinearActivityIndicatorBar>,
    >,
    mut bars: Query<
        (
            &CupertinoLinearActivityIndicatorBar,
            &mut Node,
            &mut CupertinoBgColor,
        ),
        Without<CupertinoLinearActivityIndicatorTrack>,
    >,
) {
    for (root, state) in &states {
        for (track, mut node) in &mut tracks {
            if track.owner != root {
                continue;
            }
            let radius = BorderRadius::all(Val::Px(state.height_dp / 2.0));
            if node.border_radius != radius {
                node.border_radius = radius;
            }
            let height = Val::Px(state.height_dp);
            if node.height != height {
                node.height = height;
            }
        }
        let bar_binding = state.color.unwrap_or(CupertinoColors::ACTIVE_BLUE);
        for (bar, mut node, mut binding) in &mut bars {
            if bar.owner != root {
                continue;
            }
            if binding.0 != bar_binding {
                binding.0 = bar_binding;
            }
            let radius = BorderRadius::all(Val::Px(state.height_dp / 2.0));
            if node.border_radius != radius {
                node.border_radius = radius;
            }
            let height = Val::Px(state.height_dp);
            if node.height != height {
                node.height = height;
            }
            let width = Val::Percent(state.progress.clamp(0.0, 1.0) * 100.0);
            if node.width != width {
                node.width = width;
            }
        }
    }
}

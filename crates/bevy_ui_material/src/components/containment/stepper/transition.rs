//! Step content cross-fade transition and its frame system.
//!
//! The cross-fade progress clock below is a foundation `TimedCurve`
//! (linear, 200 ms). Only the clock migrated: the outgoing/incoming
//! opacities sample different sub-intervals (`0.0..0.6` / `0.4..1.0`) of
//! that one progress, and the body-height lerp reads the same value each
//! frame, including the mid-flight retarget settle in
//! `animate_md3_stepper_transitions_system`.
//!
//! Interval shaping and height fallback logic therefore stay in this
//! module around the shared clock.

use super::state::{
    Md3StepContent, Md3StepControlButton, Md3StepControlKind, Md3StepHeader,
    Md3StepperConfiguration, Md3StepperState, STEPPER_CONTENT_BOTTOM_DP, STEPPER_HEADER_PADDING_DP,
    step_control_disabled,
};
use super::widgets::{
    Md3StepConnector, Md3StepDimmedLabel, Md3StepMarkerPaint, STEPPER_INACTIVE_CONNECTOR_COLOR,
    marker_paint_for,
};
use crate::core::a11y::{Md3A11yMeta, Md3FocusRing};
use crate::core::events::Activate;
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::motion::DurationToken;
use crate::foundations::state_layer::{
    DISABLED_CONTENT_OPACITY, disabled_color, disabled_color_for,
};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeColorAlpha, ThemeTextColor};
use crate::foundations::typography::TypeScaleToken;
use crate::usize_to_f32;
use bevy::color::{Alpha, Color, Mix};
use std::collections::HashMap;

use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::EntityEvent;
use bevy::text::TextColor;
use bevy::time::Time;
use bevy::ui::{BackgroundColor, ComputedNode, InteractionDisabled, Node, Overflow, UiRect, Val};
use bevy_ui_foundation::motion::ReducedMotionStyle;
use bevy_ui_foundation::{EasingCurve, TickerGate, TimedCurve};

/// Maps `progress` onto `fastOutSlowIn` over one cross-fade interval.
fn interval_eased(progress: f32, start: f32, end: f32) -> f32 {
    if end <= start {
        return if progress >= end { 1.0 } else { 0.0 };
    }
    EasingCurve::FastOutSlowIn.ease(((progress - start) / (end - start)).clamp(0.0, 1.0))
}

/// Cross-fade transition state of a spawned `Md3Stepper`.
///
/// Flutter wraps each step's content in an `AnimatedCrossFade` and the
/// whole body in an `AnimatedSize` (`stepper.dart:526, 580, 823, 962`).
///
/// On a step change the outgoing content fades out on
/// `Interval(0.0, 0.6)` and the incoming content fades in on
/// `Interval(0.4, 1.0)`, both over `kThemeAnimationDuration` (200 ms,
/// [`DurationToken::Short4`]) with `fastOutSlowIn`.
///
/// The container height lerps between the measured old and new heights.
///
/// Every step's body is mounted at spawn (inactive ones collapsed to zero
/// height), so this component additionally snapshots every step's content
/// at spawn time for the fallback heights.
/// [`animate_md3_stepper_transitions_system`] un-collapses the entering
/// body, cross-fades both bodies through `ThemeColorAlpha`, lerps their
/// explicit heights when layout measurements are available, and collapses
/// the exiting body back to zero height at the end.
///
/// Where no measurement exists yet (a headless host without a layout
/// pass) the height falls back to the deterministic content-spec estimate
/// of `step_body_fallback_height_dp` (body-medium line boxes plus the body
/// padding), so the lerp still animates; a real measurement replaces the
/// estimate as soon as layout provides one.
///
/// A step without content simply fades the previous body out. Reduced
/// Motion swaps the bodies in one step.
///
/// Bodies keep their spawn slots for the whole cross-fade: vertically each
/// body sits directly after its own header, and the horizontal panels sit
/// in step order after the header row, so both bodies render in their step
/// slots without any reparenting.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3StepperTransition {
    /// Content text of every step, snapshotted at spawn time.
    contents: Vec<Option<String>>,
    /// Pre-spawned content entity of every step (`Md3Step::content_widget`),
    /// snapshotted at spawn so a host-built body also has a deterministic
    /// fallback height (its explicit/measured height, else a text line)
    /// while the cross-fade runs.
    content_widgets: Vec<Option<Entity>>,
    /// Whether bodies use the vertical (centered, inset) layout.
    centered: bool,
    /// Extra fallback height of every vertical body contributed by the
    /// default continue/cancel controls row (`16 + 48 dp`,
    /// `stepper.dart:627-631`); `0.0` for horizontal bodies (their single
    /// controls row sits below the panels, outside every body) and when
    /// the controls are hidden or custom.
    controls_height_dp: f32,
    /// Resolved settled padding of every body, restored when an inactive
    /// body activates (WP-29-1, NAV-05: `contentPadding` /
    /// `content_padding_dp` including the `stepIconMargin.left` start
    /// adjustment, `stepper.dart:792-800`).
    content_padding: UiRect,
    /// Step whose body is settled on screen while no transition runs.
    displayed_step: usize,
    /// Step fading out during a transition.
    exiting_step: Option<usize>,
    /// Step fading in during a transition.
    entering_step: Option<usize>,
    /// Body entity of the exiting step, when it has one.
    exiting_body: Option<Entity>,
    /// Body entity of the entering step, when it has content.
    entering_body: Option<Entity>,
    /// Linear transition clock over 200 ms; its progress in `0.0..=1.0`
    /// drives both cross-fade intervals and the height lerp. Idle (no
    /// transition running) the curve is parked at `0.0..0.0`, so
    /// [`Self::progress`] reads `0.0` exactly as before.
    progress_curve: TimedCurve,
    /// Measured height of the exiting body in dp (`0.0` until measured).
    from_height_dp: f32,
    /// Measured height of the entering body in dp (`0.0` until measured).
    to_height_dp: f32,
    /// Content-spec fallback height of the exiting body in dp, used while
    /// `from_height_dp` has no measurement.
    fallback_from_height_dp: f32,
    /// Content-spec fallback height of the entering body in dp, used while
    /// `to_height_dp` has no measurement.
    fallback_to_height_dp: f32,
    /// Host-built custom-controls entity (`custom_controls(...)`), when
    /// the stepper replaced the default row. In a vertical stepper the
    /// transition system re-parents it into the active step's body on
    /// every step change (WP-25-4, NAV-12); horizontal steppers mount
    /// it once in the shared controls row and never move it.
    custom_controls: Option<Entity>,
    /// Per-entity `(base alpha, base text colour)` captured at the
    /// first subtree-alpha application, so the cross-fade scales each
    /// descendant absolutely (no compounding) and settled alphas
    /// restore exactly at completion. Bases persist across
    /// transitions (a faded-out frame colour must never become the
    /// next transition's base); theme changes and control repaints
    /// invalidate them. Tinted (unbound) texts fade through their
    /// `TextColor` directly.
    subtree_alpha_bases: HashMap<Entity, (f32, Option<Color>)>,
}

impl Md3StepperTransition {
    /// Creates the settled transition state for a freshly spawned stepper.
    pub(super) fn spawned(
        contents: Vec<Option<String>>,
        content_widgets: Vec<Option<Entity>>,
        centered: bool,
        controls_height_dp: f32,
        content_padding: UiRect,
        displayed_step: usize,
        custom_controls: Option<Entity>,
    ) -> Self {
        Self {
            contents,
            content_widgets,
            centered,
            controls_height_dp,
            content_padding,
            displayed_step,
            exiting_step: None,
            entering_step: None,
            exiting_body: None,
            entering_body: None,
            progress_curve: Self::parked_curve(),
            subtree_alpha_bases: HashMap::new(),
            from_height_dp: 0.0,
            to_height_dp: 0.0,
            fallback_from_height_dp: 0.0,
            fallback_to_height_dp: 0.0,
            custom_controls,
        }
    }

    /// The idle cross-fade clock: parked at progress `0.0` (a `0.0..=0.0`
    /// curve over the transition duration, so [`Self::progress`] reads
    /// `0.0` while no transition runs, as the former counter did).
    fn parked_curve() -> TimedCurve {
        TimedCurve::new(
            0.0,
            0.0,
            DurationToken::Short4.as_secs_f32(),
            EasingCurve::Linear,
        )
    }

    /// Returns the linear transition progress in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        self.progress_curve.progress()
    }

    /// Returns the step whose body is settled while no transition runs.
    #[must_use]
    pub const fn displayed_step(&self) -> usize {
        self.displayed_step
    }

    /// Returns `true` while a cross-fade is running.
    #[must_use]
    pub const fn is_transitioning(&self) -> bool {
        self.entering_step.is_some()
    }

    /// Opacity of the outgoing content: `1 - fastOutSlowIn` over
    /// `Interval(0.0, 0.6)` (`stepper.dart` cross-fade curves).
    #[must_use]
    pub fn outgoing_opacity(&self) -> f32 {
        1.0 - interval_eased(self.progress(), 0.0, 0.6)
    }

    /// Opacity of the incoming content: `fastOutSlowIn` over
    /// `Interval(0.4, 1.0)` (`stepper.dart` cross-fade curves).
    #[must_use]
    pub fn incoming_opacity(&self) -> f32 {
        interval_eased(self.progress(), 0.4, 1.0)
    }

    /// Effective exiting height in dp: the measured height when layout has
    /// provided one, otherwise the content-spec fallback.
    fn effective_from_height_dp(&self) -> f32 {
        if self.from_height_dp > 0.0 {
            self.from_height_dp
        } else {
            self.fallback_from_height_dp
        }
    }

    /// Effective entering height in dp: the measured height when layout has
    /// provided one, otherwise the content-spec fallback.
    fn effective_to_height_dp(&self) -> f32 {
        if self.to_height_dp > 0.0 {
            self.to_height_dp
        } else {
            self.fallback_to_height_dp
        }
    }

    /// Interpolated container height in dp between the exiting and entering
    /// heights (`AnimatedSize` behaviour), using measured heights when
    /// available and the content-spec fallbacks otherwise; `0.0` while no
    /// transition is running.
    #[must_use]
    pub fn height_dp(&self) -> f32 {
        let from = self.effective_from_height_dp();
        (self.effective_to_height_dp() - from)
            .mul_add(EasingCurve::FastOutSlowIn.ease(self.progress()), from)
    }
}

/// Emitted when a step header is activated.
///
/// This is the crate's equivalent of Flutter's `Stepper.onStepTapped`: the
/// stepper state has already moved to `index` when the event fires.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3StepTapped {
    /// The stepper root entity.
    pub entity: Entity,
    /// Index of the tapped step.
    pub index: usize,
}

/// Back-reference from a step header to its stepper root.
///
/// Stored on the header so the activation observer does not depend on the
/// header depth (vertical headers are direct children, horizontal ones sit in
/// a header row).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3StepOwner(pub Entity);

/// Observer that moves the stepper to the activated header and reports it.
pub(super) fn on_md3_step_header_activated(
    activate: On<Activate>,
    headers: Query<(&Md3StepHeader, &Md3StepOwner)>,
    disabled: Query<(), With<Md3Disabled>>,
    mut steppers: Query<&mut Md3StepperState>,
    mut commands: Commands,
) {
    let header = activate.entity;
    let Ok((marker, owner)) = headers.get(header) else {
        return;
    };
    if disabled.contains(header) {
        return;
    }
    let stepper = owner.0;
    let Ok(mut state) = steppers.get_mut(stepper) else {
        return;
    };
    let index = marker.0;
    state.go_to(index);
    commands.trigger(Md3StepTapped {
        entity: stepper,
        index,
    });
}

/// Emitted when the default Continue control is activated.
///
/// This is the crate's equivalent of Flutter's `controlsBuilder` +
/// `onStepContinue` (`stepper.dart:600-610, 636-657`): the stepper state
/// has already advanced by one step when the event fires, and [`Self::index`]
/// is the step that was current at activation (Flutter's
/// `ControlsDetails.currentStep`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3StepContinue {
    /// The stepper root entity.
    pub entity: Entity,
    /// Step current at activation.
    pub index: usize,
}

/// Emitted when the default Cancel control is activated.
///
/// Equivalent of `onStepCancel` (`stepper.dart:600-610, 660-673`): the
/// stepper state has already moved back by one step when the event
/// fires, and [`Self::index`] is the step current at activation.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3StepCancelled {
    /// The stepper root entity.
    pub entity: Entity,
    /// Step current at activation.
    pub index: usize,
}

/// Observer for the default continue/cancel controls.
///
/// Mirrors the header-tap contract: a disabled control is inert, an
/// enabled one moves [`Md3StepperState`] (`next` for Continue, `back`
/// for Cancel) and then reports the activation with the pre-move index.
///
/// A Continue on the last step (or Cancel on the first) moves nothing
/// but still reports, like Flutter firing its callbacks unconditionally
/// when the host button is enabled.
pub(super) fn on_md3_step_control_activated(
    activate: On<Activate>,
    controls: Query<&Md3StepControlButton>,
    disabled: Query<(), With<Md3Disabled>>,
    mut steppers: Query<&mut Md3StepperState>,
    mut commands: Commands,
) {
    let button = activate.entity;
    let Ok(control) = controls.get(button) else {
        return;
    };
    if disabled.contains(button) {
        return;
    }
    let stepper = control.owner;
    let kind = control.kind;
    let Ok(mut state) = steppers.get_mut(stepper) else {
        return;
    };
    let index = state.current_step;
    match kind {
        Md3StepControlKind::Continue => {
            state.next();
            commands.trigger(Md3StepContinue {
                entity: stepper,
                index,
            });
        }
        Md3StepControlKind::Cancel => {
            state.back();
            commands.trigger(Md3StepCancelled {
                entity: stepper,
                index,
            });
        }
    }
}

/// Deterministic content-spec height of one step body in dp.
///
/// The body is one `bodyMedium` text block inside the Flutter padding
/// (`start: 60, end: 24, bottom: 24` vertically, `24` on every side
/// horizontally, `stepper.dart:791-841, 944-968`), so its height is the
/// explicit line count times the body-medium line height plus the
/// vertical padding.
///
/// Wrapping at the laid-out width is layout-dependent and stays with the
/// measured path; this estimate only carries the transition until (or
/// unless) layout measures the body.
fn step_body_fallback_height_dp(
    content: Option<&str>,
    centered: bool,
    controls_height_dp: f32,
    theme: &Md3Theme,
) -> f32 {
    let Some(content) = content else {
        return 0.0;
    };
    let lines = usize_to_f32(content.lines().count().max(1));
    let line_height = theme.scaled_sp(TypeScaleToken::BodyMedium.style().line_height_sp);
    let vertical_padding = if centered {
        STEPPER_CONTENT_BOTTOM_DP
    } else {
        // Horizontal panels carry only the top `ListView` padding;
        // the bottom padding sits below the shared controls row.
        STEPPER_HEADER_PADDING_DP
    };
    lines.mul_add(line_height, vertical_padding + controls_height_dp)
}

/// Deterministic fallback height of a host-built content body in dp: an
/// explicit `Node.height` in px wins, then a measured `ComputedNode`
/// extent, else one body-medium line (the entity's own children were not
/// measured yet, so the estimate keeps the cross-fade height non-zero).
fn step_widget_fallback_height_dp(
    widget: Option<Entity>,
    centered: bool,
    controls_height_dp: f32,
    theme: &Md3Theme,
    nodes: &Query<&Node, Without<Md3StepContent>>,
    computed: &Query<&ComputedNode>,
) -> f32 {
    let Some(widget) = widget else {
        return 0.0;
    };
    if let Ok(node) = nodes.get(widget)
        && let Val::Px(height) = node.height
        && height.is_finite()
        && height > 0.0
    {
        return height;
    }
    if let Ok(measured) = computed.get(widget) {
        let height = measured.size().y * measured.inverse_scale_factor();
        if height.is_finite() && height > 0.0 {
            return height;
        }
    }
    step_body_fallback_height_dp(Some(""), centered, controls_height_dp, theme)
}

/// Collapses a settled inactive body to zero height: no padding, fully
/// transparent ink (the text alpha is driven alongside by the caller).
/// The body stays mounted and clipped, like Flutter's cross-fade first
/// child (`stepper.dart:823-839`); the next activation restores its
/// padding via `body_padding`.
const fn collapse_step_body(node: &mut Node, alpha: &mut ThemeColorAlpha) {
    node.height = Val::Px(0.0);
    node.padding = UiRect::ZERO;
    // A collapsed body clips its mounted content (Flutter's
    // `ClipRect` around the cross-fade child); without the clip the
    // content would overflow the zero height over the next header.
    node.overflow = Overflow::clip();
    *alpha = ThemeColorAlpha::new(0.0);
}

/// Writes `alpha` onto every descendant of `body`, scaled over the
/// base alpha/colour captured at the transition's first application
/// (see [`Md3StepperTransition::subtree_alpha_bases`]): token-bound
/// colours fade through their `ThemeColorAlpha` multiplier, tinted
/// (unbound) text colours are scaled directly.
fn set_body_subtree_alpha(
    body: Entity,
    alpha: f32,
    bases: &mut HashMap<Entity, (f32, Option<Color>)>,
    children: &Query<&Children>,
    alphas: &mut Query<&mut ThemeColorAlpha, Without<Md3StepContent>>,
    texts: &mut Query<&mut TextColor>,
    commands: &mut Commands,
) {
    let mut stack: Vec<Entity> = children
        .get(body)
        .map_or_else(|_| Vec::new(), |kids| kids.iter().copied().collect());
    while let Some(entity) = stack.pop() {
        let (base_alpha, base_text) = *bases.entry(entity).or_insert_with(|| {
            (
                alphas.get(entity).map_or(1.0, |value| value.0),
                texts.get(entity).ok().map(|color| color.0),
            )
        });
        // A captured alpha of zero is the collapsed spawn state, not
        // the entity's settled multiplier: treat it as opaque so the
        // entering body fades in from its settled colours.
        let base_alpha = if base_alpha > 0.0 { base_alpha } else { 1.0 };
        let scaled = base_alpha * alpha;
        if let Ok(mut value) = alphas.get_mut(entity) {
            *value = ThemeColorAlpha::new(scaled);
        } else {
            commands.entity(entity).insert(ThemeColorAlpha::new(scaled));
        }
        if let Some(base_color) = base_text
            && let Ok(mut color) = texts.get_mut(entity)
        {
            // A captured alpha of zero is a faded-out frame colour:
            // the RGB channels still carry the ink, so write with
            // the corrected base alpha instead of skipping.
            let write_alpha = if base_color.alpha() > 0.0 {
                base_color.alpha() * alpha
            } else {
                base_alpha * alpha
            };
            color.0 = base_color.with_alpha(write_alpha);
        }
        if let Ok(kids) = children.get(entity) {
            stack.extend(kids.iter().copied());
        }
    }
}

/// Re-solves step marker, connector and dimmed-label paints on a
/// theme change: all three are concrete spawn snapshots (the solved
/// disabled tint is scheme-dependent), so without this pass a
/// light-to-dark switch keeps the old scheme's colours. Gated on
/// the theme change; writes land only on difference. Split from the
/// transition system above to stay under the system-parameter limit.
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by Md3ContainmentPlugin through the stepper module's pub(crate) re-export"
)]
pub(crate) fn sync_stepper_disabled_paints_system(
    theme: Option<Res<Md3Theme>>,
    children: Query<&Children>,
    mut markers: Query<
        (Entity, &Md3StepMarkerPaint, &mut BackgroundColor),
        (With<Md3StepMarkerPaint>, Without<Md3StepConnector>),
    >,
    mut connectors: Query<
        (&Md3StepConnector, &mut BackgroundColor),
        (With<Md3StepConnector>, Without<Md3StepMarkerPaint>),
    >,
    mut dimmed_labels: Query<&mut TextColor, With<Md3StepDimmedLabel>>,
    mut texts: Query<&mut TextColor, Without<Md3StepDimmedLabel>>,
) {
    if !theme.as_ref().is_some_and(DetectChanges::is_changed) {
        return;
    }
    let Some(scheme) = theme.as_deref().map(Md3Theme::color_scheme) else {
        return;
    };
    let tint = disabled_color(&scheme, DISABLED_CONTENT_OPACITY);
    for (marker_entity, paint, mut background) in &mut markers {
        let expected = if paint.tint_background {
            tint
        } else {
            scheme.color(paint.background_token)
        };
        if background.0 != expected {
            background.0 = expected;
        }
        if paint.dimmed_text
            && let Ok(kids) = children.get(marker_entity)
        {
            let ink = disabled_color_for(
                &scheme,
                scheme.color(paint.content_token),
                DISABLED_CONTENT_OPACITY,
            );
            for kid in kids.iter().copied() {
                if let Ok(mut color) = texts.get_mut(kid)
                    && color.0 != ink
                {
                    color.0 = ink;
                }
            }
        }
    }
    for (connector, mut background) in &mut connectors {
        let expected = connector
            .token
            .map_or(STEPPER_INACTIVE_CONNECTOR_COLOR, |token| {
                scheme.color(token)
            });
        if background.0 != expected {
            background.0 = expected;
        }
    }
    for mut color in &mut dimmed_labels {
        if color.0 != tint {
            color.0 = tint;
        }
    }
}

/// Re-solves step marker and connector paints from the live
/// `current_step`.
///
/// Flutter animates the marker circle colour over the theme duration
/// (`AnimatedContainer`, `stepper.dart:521-537`) while the connector
/// lines switch colour instantly (`ColoredBox` through
/// `_connectorColor`, `stepper.dart:472-484`); both follow
/// `Step.isActive`, which the host derives from `currentStep`. This
/// system runs after the cross-fade system in the plugin chain, so
/// its eased progress matches the bodies it paints alongside.
/// Writes land only on difference.
#[allow(
    clippy::too_many_arguments,
    reason = "repaint system over the stepper roots plus marker/connector/text queries"
)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by Md3ContainmentPlugin through the stepper module's pub(crate) re-export"
)]
pub(crate) fn repaint_md3_stepper_step_paints_system(
    theme: Option<Res<Md3Theme>>,
    ticker_gate: TickerGate,
    children: Query<&Children>,
    mut commands: Commands,
    roots: Query<(Entity, &Md3StepperState, &Md3StepperTransition)>,
    mut markers: Query<
        (Entity, &mut Md3StepMarkerPaint, &mut BackgroundColor),
        (
            With<Md3StepMarkerPaint>,
            Without<Md3StepConnector>,
            Without<Md3StepControlButton>,
        ),
    >,
    mut connectors: Query<
        (Entity, &mut Md3StepConnector, &mut BackgroundColor),
        (
            With<Md3StepConnector>,
            Without<Md3StepMarkerPaint>,
            Without<Md3StepControlButton>,
        ),
    >,
    mut texts: Query<&mut TextColor>,
) {
    let fallback_theme = Md3Theme::default();
    let theme = theme.as_deref().unwrap_or(&fallback_theme);
    let scheme = theme.color_scheme();
    let tint = disabled_color(&scheme, DISABLED_CONTENT_OPACITY);

    for (root, state, transition) in &roots {
        if !ticker_gate.allows(root) {
            continue;
        }
        let current = state.current_step;
        let eased = EasingCurve::FastOutSlowIn.ease(transition.progress());
        for (entity, mut paint, mut background) in &mut markers {
            if paint.owner != root {
                continue;
            }
            let settled = marker_paint_for(
                paint.style_color,
                paint.is_error,
                paint.disabled_step,
                paint.index == current,
                paint.index_color,
            );
            let settled_bg = if settled.0 {
                tint
            } else {
                scheme.color(settled.1)
            };
            let mut paint_bg = settled_bg;
            if transition.entering_step.is_some() {
                let from_active = transition.exiting_step == Some(paint.index);
                let is_entering = transition.entering_step == Some(paint.index);
                if from_active || is_entering {
                    let from = marker_paint_for(
                        paint.style_color,
                        paint.is_error,
                        paint.disabled_step,
                        from_active,
                        paint.index_color,
                    );
                    let from_bg = if from.0 { tint } else { scheme.color(from.1) };
                    paint_bg = from_bg.mix(&settled_bg, eased);
                }
            }
            if background.0 != paint_bg {
                background.0 = paint_bg;
            }
            if paint.tint_background != settled.0 {
                paint.tint_background = settled.0;
            }
            if paint.background_token != settled.1 {
                paint.background_token = settled.1;
            }
            let content_changed = paint.content_token != settled.2;
            if content_changed {
                paint.content_token = settled.2;
            }
            paint.dimmed_text = paint.disabled_step;
            if content_changed
                && let Ok(kids) = children.get(entity)
                && let Some(child) = kids.first().copied()
            {
                let ink = if paint.dimmed_text {
                    disabled_color_for(&scheme, scheme.color(settled.2), DISABLED_CONTENT_OPACITY)
                } else {
                    scheme.color(settled.2)
                };
                if let Ok(mut color) = texts.get_mut(child) {
                    color.0 = ink;
                }
                if paint.dimmed_text {
                    commands.entity(child).remove::<ThemeTextColor>();
                } else {
                    commands
                        .entity(child)
                        .insert(ThemeTextColor::new(settled.2));
                }
            }
        }
        for (_entity, mut connector, mut background) in &mut connectors {
            if connector.owner != root {
                continue;
            }
            let resolved = connector.resolved_token(current);
            if connector.token != resolved {
                connector.token = resolved;
            }
            let expected = resolved.map_or(STEPPER_INACTIVE_CONNECTOR_COLOR, |token| {
                scheme.color(token)
            });
            if background.0 != expected {
                background.0 = expected;
            }
        }
    }
}

/// Advances the step cross-fade of every spawned stepper.
///
/// Flutter cross-fades step contents over `kThemeAnimationDuration`
/// (200 ms) with `Interval(0.0, 0.6)` / `Interval(0.4, 1.0)` curves on
/// `fastOutSlowIn` and lerps the container height (`AnimatedSize`,
/// `stepper.dart:526, 580, 823, 962`).
///
/// When [`Md3StepperState::current_step`] changes (through the header
/// activation observer or a host write), the entering body (always
/// mounted, collapsed while inactive) is un-collapsed and both bodies
/// fade through `ThemeColorAlpha`.
///
/// Their explicit heights lerp between the measured old/new heights when
/// layout measurements are available, with content-spec fallback heights
/// otherwise, so headless hosts still animate a deterministic height. The
/// exiting body collapses back to zero height at the end.
///
/// A mid-flight retarget settles the running transition instantly before
/// starting the next one. Reduced Motion swaps bodies in one step.
///
/// Body heights are read from the previous layout pass's `ComputedNode`
/// values (this system runs in `Update`, before layout); a resize is
/// picked up one frame later, like every other `ComputedNode` reader in
/// the crate.
///
/// Header accessibility selection is re-synced from `current_step` here
/// so runtime step changes move `Md3A11yMeta::selected` with the visuals.
///
/// The system also repaints the controls live (WP-25-4, NAV-12). The
/// horizontal stepper's single shared row below the panels
/// (`stepper.dart:967`) re-derives its Continue/Cancel disabled state
/// from `current_step` via `step_control_disabled`, toggling
/// `Md3Disabled`/`InteractionDisabled` against `TabIndex`/`Md3FocusRing`
/// exactly as spawn stamps them.
///
/// A vertical stepper's custom-controls entity is re-parented into the
/// active step's body (Flutter rebuilds `controlsBuilder` per step,
/// `stepper.dart:600-611, 830`). Vertical default rows live inside their
/// own body and are spawned with that body's index, so they never need a
/// repaint.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive widget visual synchronisation step"
)]
pub fn animate_md3_stepper_transitions_system(
    theme: Option<Res<Md3Theme>>,
    time: Option<Res<Time>>,
    ticker_gate: TickerGate,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    computed: Query<&ComputedNode>,
    widget_nodes: Query<&Node, Without<Md3StepContent>>,
    mut commands: Commands,
    mut roots: Query<(
        Entity,
        &Md3StepperState,
        &mut Md3StepperTransition,
        Option<&Md3StepperConfiguration>,
    )>,
    mut bodies: Query<
        (
            Entity,
            &Md3StepContent,
            &Md3StepOwner,
            &mut Node,
            &mut ThemeColorAlpha,
        ),
        With<Md3StepContent>,
    >,
    mut alphas: Query<&mut ThemeColorAlpha, Without<Md3StepContent>>,
    mut header_metas: Query<(&Md3StepHeader, &Md3StepOwner, &mut Md3A11yMeta), With<Md3StepHeader>>,
    mut controls: Query<
        (
            Entity,
            &Md3StepControlButton,
            &mut Md3A11yMeta,
            &mut Md3InteractionState,
            &mut BackgroundColor,
        ),
        Without<Md3StepHeader>,
    >,
    mut texts: Query<&mut TextColor>,
) {
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let delta_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    // `kThemeAnimationDuration` (200 ms) is `DurationToken::Short4`.
    let duration_secs = DurationToken::Short4.as_secs_f32();
    let theme_changed = theme.as_ref().is_some_and(DetectChanges::is_changed);
    let fallback_theme = Md3Theme::default();
    let theme = theme.as_deref().unwrap_or(&fallback_theme);

    for (root, state, mut transition, configuration) in &mut roots {
        if theme_changed {
            // Settled colours changed with the theme: recapture bases.
            transition.subtree_alpha_bases.clear();
        }
        let settled_overflow = configuration.map_or(Overflow::visible(), |config| {
            config.clip_behavior.overflow()
        });
        for (header, owner, mut meta) in &mut header_metas {
            if owner.0 == root {
                let selected = header.0 == state.current_step;
                if meta.selected != selected {
                    meta.selected = selected;
                }
            }
        }
        // WP-25-4 (NAV-12): repaint the horizontal shared controls row
        // from the live step index. `centered` is the vertical layout
        // flag, so only horizontal steppers (`!centered`) take this
        // path; their one row serves every step and must follow
        // `current_step` like Flutter's rebuild at `stepper.dart:967`.
        if !transition.centered {
            let scheme = theme.color_scheme();
            for (entity, control, mut meta, mut interaction, mut background) in &mut controls {
                if control.owner != root {
                    continue;
                }
                let disabled =
                    step_control_disabled(control.kind, state.current_step, state.step_count);
                if meta.disabled == disabled {
                    continue;
                }
                meta.disabled = disabled;
                interaction.disabled = disabled;
                let mut entity_commands = commands.entity(entity);
                if disabled {
                    entity_commands.insert((Md3Disabled, InteractionDisabled));
                    entity_commands.remove::<(TabIndex, Md3FocusRing, ThemeBackgroundColor)>();
                    background.0 = Color::NONE;
                } else {
                    entity_commands.insert((TabIndex(0), Md3FocusRing::new()));
                    entity_commands.remove::<(Md3Disabled, InteractionDisabled)>();
                    match control.kind {
                        Md3StepControlKind::Continue if !scheme.is_dark => {
                            background.0 = scheme.color(SemanticToken::Primary);
                            entity_commands
                                .insert(ThemeBackgroundColor::new(SemanticToken::Primary));
                        }
                        Md3StepControlKind::Continue | Md3StepControlKind::Cancel => {
                            background.0 = Color::NONE;
                        }
                    }
                }
                // Repaint the label ink with its disabled state: the
                // disabled tint, or the enabled token/tint per kind.
                let label_child = children
                    .get(entity)
                    .ok()
                    .and_then(|kids| kids.first().copied());
                if let Some(child) = label_child {
                    let ink = if disabled {
                        disabled_color(&scheme, DISABLED_CONTENT_OPACITY)
                    } else if control.kind == Md3StepControlKind::Continue {
                        scheme.color(if scheme.is_dark {
                            SemanticToken::OnSurface
                        } else {
                            SemanticToken::OnPrimary
                        })
                    } else if scheme.is_dark {
                        disabled_color_for(&scheme, Color::WHITE, 0.70)
                    } else {
                        disabled_color_for(&scheme, Color::BLACK, 0.54)
                    };
                    if let Ok(mut color) = texts.get_mut(child) {
                        color.0 = ink;
                    }
                    transition.subtree_alpha_bases.remove(&child);
                    let mut child_commands = commands.entity(child);
                    if disabled || control.kind != Md3StepControlKind::Continue {
                        child_commands.remove::<ThemeTextColor>();
                    } else {
                        child_commands.insert(ThemeTextColor::new(if scheme.is_dark {
                            SemanticToken::OnSurface
                        } else {
                            SemanticToken::OnPrimary
                        }));
                    }
                }
            }
        }
        // WP-25-4 (NAV-12): a vertical custom-controls entity can only
        // live in one body, so follow the active step into its body
        // (`stepper.dart:830` builds the controls per step). A step
        // without a body keeps the entity in its last mounted body,
        // which is collapsed and clipped while inactive.
        if transition.centered
            && let Some(custom) = transition.custom_controls
        {
            let active_body = bodies.iter().find_map(|(entity, content, owner, _, _)| {
                (owner.0 == root && content.0 == state.current_step).then_some(entity)
            });
            if let Some(body) = active_body {
                let parented_to_body = parents
                    .get(custom)
                    .is_ok_and(|parent| parent.parent() == body);
                if !parented_to_body {
                    commands.entity(custom).insert(ChildOf(body));
                }
            }
        }
        // A retarget mid-flight settles the running transition first.
        if transition
            .entering_step
            .is_some_and(|entering| entering != state.current_step)
        {
            if let Some(exiting_body) = transition.exiting_body.take() {
                if let Ok((_, _, _, mut node, mut alpha)) = bodies.get_mut(exiting_body) {
                    collapse_step_body(&mut node, &mut alpha);
                }
                set_body_subtree_alpha(
                    exiting_body,
                    0.0,
                    &mut transition.subtree_alpha_bases,
                    &children,
                    &mut alphas,
                    &mut texts,
                    &mut commands,
                );
            }
            if let Some(entering_body) = transition.entering_body {
                if let Ok((_, _, _, mut node, mut alpha)) = bodies.get_mut(entering_body) {
                    node.height = Val::Auto;
                    node.overflow = settled_overflow;
                    *alpha = ThemeColorAlpha::new(1.0);
                }
                set_body_subtree_alpha(
                    entering_body,
                    1.0,
                    &mut transition.subtree_alpha_bases,
                    &children,
                    &mut alphas,
                    &mut texts,
                    &mut commands,
                );
            }
            let settled_step = transition
                .entering_step
                .take()
                .unwrap_or(transition.displayed_step);
            transition.displayed_step = settled_step;
            transition.exiting_step = None;
            transition.exiting_body = None;
            transition.entering_body = None;
            transition.progress_curve = Md3StepperTransition::parked_curve();
            transition.from_height_dp = 0.0;
            transition.to_height_dp = 0.0;
            transition.fallback_from_height_dp = 0.0;
            transition.fallback_to_height_dp = 0.0;
        }

        if transition.entering_step.is_none() && state.current_step != transition.displayed_step {
            let exiting_step = transition.displayed_step;
            let mut exiting_body = None;
            let mut entering_body = None;
            // Bodies live under the scroll wrapper (vertical) or the
            // wrapper's panel column (horizontal), so they are found by
            // their `Md3StepOwner` back-reference instead of a direct
            // `root -> child` walk.
            for (entity, content, owner, _, _) in &bodies {
                if owner.0 != root {
                    continue;
                }
                if content.0 == exiting_step {
                    exiting_body = Some(entity);
                } else if content.0 == state.current_step {
                    entering_body = Some(entity);
                }
            }
            transition.from_height_dp = exiting_body
                .and_then(|body| computed.get(body).ok())
                .map_or(0.0, |measured| {
                    measured.size().y * measured.inverse_scale_factor()
                });
            // Deterministic fallbacks carry the height lerp where layout
            // has not measured (headless hosts, the still-collapsed
            // entering body); measured heights above/below take precedence.
            let centered = transition.centered;
            let controls_height_dp = transition.controls_height_dp;
            let content_padding = transition.content_padding;
            let fallback_from_height = transition
                .contents
                .get(exiting_step)
                .and_then(|content| content.as_deref())
                .map_or_else(
                    || {
                        step_widget_fallback_height_dp(
                            transition
                                .content_widgets
                                .get(exiting_step)
                                .copied()
                                .flatten(),
                            centered,
                            controls_height_dp,
                            theme,
                            &widget_nodes,
                            &computed,
                        )
                    },
                    |content| {
                        step_body_fallback_height_dp(
                            Some(content),
                            centered,
                            controls_height_dp,
                            theme,
                        )
                    },
                );
            let fallback_to_height = transition
                .contents
                .get(state.current_step)
                .and_then(|content| content.as_deref())
                .map_or_else(
                    || {
                        step_widget_fallback_height_dp(
                            transition
                                .content_widgets
                                .get(state.current_step)
                                .copied()
                                .flatten(),
                            centered,
                            controls_height_dp,
                            theme,
                            &widget_nodes,
                            &computed,
                        )
                    },
                    |content| {
                        step_body_fallback_height_dp(
                            Some(content),
                            centered,
                            controls_height_dp,
                            theme,
                        )
                    },
                );
            transition.fallback_from_height_dp = fallback_from_height;
            transition.fallback_to_height_dp = fallback_to_height;
            // The entering body is already mounted in its step slot,
            // collapsed to zero height; restore its settled padding so the
            // cross-fade below can lerp its height and alpha from zero.
            // (Its height/alpha are driven by the lerp further down; the
            // settled branch restores `Val::Auto` at completion.)
            if let Some(body) = entering_body
                && let Ok((_, _, _, mut node, _)) = bodies.get_mut(body)
            {
                node.padding = content_padding;
                // Clip both bodies for the cross-fade: their explicit
                // heights are below the content height while fading.
                node.overflow = Overflow::clip();
            }
            if let Some(body) = exiting_body
                && let Ok((_, _, _, mut node, _)) = bodies.get_mut(body)
            {
                node.overflow = Overflow::clip();
                // Zero the padding so the explicit animated height is
                // not floored by the padding sum (a `24 dp` top padding
                // would hold the exiting slot open invisibly).
                node.padding = UiRect::ZERO;
            }
            transition.exiting_step = Some(exiting_step);
            transition.entering_step = Some(state.current_step);
            transition.exiting_body = exiting_body;
            transition.entering_body = entering_body;
            transition.progress_curve =
                TimedCurve::new(0.0, 1.0, duration_secs, EasingCurve::Linear);
            transition.to_height_dp = 0.0;
        }

        let Some(entering_step) = transition.entering_step else {
            continue;
        };
        // `TickerMode` gate (ANIM-15/MOT-01): a muted stepper accrues the
        // wall-clock progress without painting bodies, moving heights, or
        // settling the transition; the resume frame jumps to the accrued
        // position (or completes under Reduced Motion).
        if !ticker_gate.allows(root) {
            transition.progress_curve.accrue_muted(
                delta_secs,
                reduced_motion,
                ReducedMotionStyle::Snap,
            );
            continue;
        }
        // `TimedCurve::step` snaps to `1.0` under Reduced Motion and
        // otherwise advances the same linear 200 ms progress; the
        // completion branch below keys off `progress() >= 1.0` unchanged.
        let _ = transition.progress_curve.step(delta_secs, reduced_motion);
        // No measured-height capture here: the entering body always
        // spawns collapsed, so any measurement taken mid-lerp would
        // capture a partial height as the target. The deterministic
        // fallbacks computed at transition start carry both axes.

        // Horizontal steppers swap panels instantly behind a
        // `Visibility` while `AnimatedSize` grows the container
        // (`stepper.dart:933-970`): no cross-fade, and the entering
        // panel's height follows the size curve, not the fade
        // interval. Vertical bodies cross-fade as computed above.
        let horizontal = !transition.centered;
        let outgoing = if horizontal {
            0.0
        } else {
            transition.outgoing_opacity()
        };
        let incoming = if horizontal {
            1.0
        } else {
            transition.incoming_opacity()
        };
        // Both axes size their cross-fade containers with the
        // `sizeCurve` (`fastOutSlowIn` of the overall progress,
        // `stepper.dart:832-841`); only the opacity intervals differ
        // from the height factors. Horizontal bodies swap instantly,
        // so the exiting panel contributes no height.
        let eased_size = EasingCurve::FastOutSlowIn.ease(transition.progress());
        let entering_height_factor = eased_size;
        let exiting_height_factor = if horizontal { 0.0 } else { 1.0 - eased_size };
        let effective_from_height = transition.effective_from_height_dp();
        let effective_to_height = transition.effective_to_height_dp();
        if let Some(exiting_body) = transition.exiting_body {
            if let Ok((_, _, _, mut node, mut alpha)) = bodies.get_mut(exiting_body) {
                if effective_from_height > 0.0 && transition.progress() < 1.0 {
                    node.height = Val::Px(effective_from_height * exiting_height_factor);
                }
                *alpha = ThemeColorAlpha::new(outgoing);
            }
            set_body_subtree_alpha(
                exiting_body,
                outgoing,
                &mut transition.subtree_alpha_bases,
                &children,
                &mut alphas,
                &mut texts,
                &mut commands,
            );
        }
        if let Some(entering_body) = transition.entering_body {
            if let Ok((_, _, _, mut node, mut alpha)) = bodies.get_mut(entering_body) {
                if effective_to_height > 0.0 && transition.progress() < 1.0 {
                    // Horizontal panels animate only the content box
                    // (`AnimatedSize` around the panel, with the
                    // `ListView` padding outside it): the top padding
                    // stays put and the factor applies below it, so
                    // the entering text is never glyph-clipped.
                    let height = if horizontal {
                        let pad_top = match transition.content_padding.top {
                            Val::Px(value) => value.max(0.0),
                            _ => 0.0,
                        };
                        f32::mul_add(
                            (effective_to_height - pad_top).max(0.0),
                            entering_height_factor,
                            pad_top,
                        )
                    } else {
                        effective_to_height * entering_height_factor
                    };
                    node.height = Val::Px(height);
                }
                *alpha = ThemeColorAlpha::new(incoming);
            }
            set_body_subtree_alpha(
                entering_body,
                incoming,
                &mut transition.subtree_alpha_bases,
                &children,
                &mut alphas,
                &mut texts,
                &mut commands,
            );
        }

        if transition.progress() >= 1.0 {
            if let Some(exiting_body) = transition.exiting_body.take() {
                if let Ok((_, _, _, mut node, mut alpha)) = bodies.get_mut(exiting_body) {
                    collapse_step_body(&mut node, &mut alpha);
                }
                set_body_subtree_alpha(
                    exiting_body,
                    0.0,
                    &mut transition.subtree_alpha_bases,
                    &children,
                    &mut alphas,
                    &mut texts,
                    &mut commands,
                );
            }
            if let Some(entering_body) = transition.entering_body {
                if let Ok((_, _, _, mut node, mut alpha)) = bodies.get_mut(entering_body) {
                    node.height = Val::Auto;
                    node.overflow = settled_overflow;
                    *alpha = ThemeColorAlpha::new(1.0);
                }
                set_body_subtree_alpha(
                    entering_body,
                    1.0,
                    &mut transition.subtree_alpha_bases,
                    &children,
                    &mut alphas,
                    &mut texts,
                    &mut commands,
                );
            }
            transition.displayed_step = entering_step;
            transition.exiting_step = None;
            transition.entering_step = None;
            transition.exiting_body = None;
            transition.entering_body = None;
            transition.progress_curve = Md3StepperTransition::parked_curve();
            transition.from_height_dp = 0.0;
            transition.to_height_dp = 0.0;
            transition.fallback_from_height_dp = 0.0;
            transition.fallback_to_height_dp = 0.0;
        }
    }
}

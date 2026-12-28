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
    Md3StepContent, Md3StepControlButton, Md3StepControlKind, Md3StepHeader, Md3StepperState,
    STEPPER_CONTENT_BOTTOM_DP, STEPPER_HEADER_PADDING_DP, step_control_disabled,
};
use super::widgets::{Md3StepConnector, Md3StepDimmedLabel, Md3StepMarkerPaint};
use crate::core::a11y::{Md3A11yMeta, Md3FocusRing};
use crate::core::events::Activate;
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::motion::DurationToken;
use crate::foundations::state_layer::{
    DISABLED_CONTENT_OPACITY, disabled_color, disabled_color_for,
};
use crate::foundations::theme::{Md3Theme, ThemeColorAlpha};
use crate::foundations::typography::TypeScaleToken;
use crate::usize_to_f32;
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
use bevy::ui::{BackgroundColor, ComputedNode, InteractionDisabled, Node, UiRect, Val};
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
        2.0 * STEPPER_HEADER_PADDING_DP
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
    *alpha = ThemeColorAlpha::new(0.0);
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
    if !theme
        .as_ref()
        .is_some_and(bevy::ecs::change_detection::DetectChanges::is_changed)
    {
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
        let expected = scheme.color(connector.token);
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
    mut roots: Query<(Entity, &Md3StepperState, &mut Md3StepperTransition)>,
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
        ),
        Without<Md3StepHeader>,
    >,
) {
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let delta_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    // `kThemeAnimationDuration` (200 ms) is `DurationToken::Short4`.
    let duration_secs = DurationToken::Short4.as_secs_f32();
    let fallback_theme = Md3Theme::default();
    let theme = theme.as_deref().unwrap_or(&fallback_theme);

    for (root, state, mut transition) in &mut roots {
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
            for (entity, control, mut meta, mut interaction) in &mut controls {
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
                    entity_commands.remove::<(TabIndex, Md3FocusRing)>();
                } else {
                    entity_commands.insert((TabIndex(0), Md3FocusRing::new()));
                    entity_commands.remove::<(Md3Disabled, InteractionDisabled)>();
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
                if let Ok(kids) = children.get(exiting_body)
                    && let Some(text) = kids.iter().next().copied()
                    && let Ok(mut alpha) = alphas.get_mut(text)
                {
                    *alpha = ThemeColorAlpha::new(0.0);
                }
            }
            if let Some(entering_body) = transition.entering_body {
                if let Ok((_, _, _, mut node, mut alpha)) = bodies.get_mut(entering_body) {
                    node.height = Val::Auto;
                    *alpha = ThemeColorAlpha::new(1.0);
                }
                if let Ok(kids) = children.get(entering_body)
                    && let Some(text) = kids.iter().next().copied()
                    && let Ok(mut alpha) = alphas.get_mut(text)
                {
                    *alpha = ThemeColorAlpha::new(1.0);
                }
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
        if transition.to_height_dp <= 0.0
            && let Some(entering_body) = transition.entering_body
            && let Ok(measured) = computed.get(entering_body)
        {
            let height = measured.size().y * measured.inverse_scale_factor();
            if height > 0.0 {
                transition.to_height_dp = height;
            }
        }

        let outgoing = transition.outgoing_opacity();
        let incoming = transition.incoming_opacity();
        let effective_from_height = transition.effective_from_height_dp();
        let effective_to_height = transition.effective_to_height_dp();
        if let Some(exiting_body) = transition.exiting_body {
            if let Ok((_, _, _, mut node, mut alpha)) = bodies.get_mut(exiting_body) {
                if effective_from_height > 0.0 && transition.progress() < 1.0 {
                    node.height = Val::Px(effective_from_height * outgoing);
                }
                *alpha = ThemeColorAlpha::new(outgoing);
            }
            if let Ok(kids) = children.get(exiting_body)
                && let Some(text) = kids.iter().next().copied()
                && let Ok(mut alpha) = alphas.get_mut(text)
            {
                *alpha = ThemeColorAlpha::new(outgoing);
            }
        }
        if let Some(entering_body) = transition.entering_body {
            if let Ok((_, _, _, mut node, mut alpha)) = bodies.get_mut(entering_body) {
                if effective_to_height > 0.0 && transition.progress() < 1.0 {
                    node.height = Val::Px(effective_to_height * incoming);
                }
                *alpha = ThemeColorAlpha::new(incoming);
            }
            if let Ok(kids) = children.get(entering_body)
                && let Some(text) = kids.iter().next().copied()
                && let Ok(mut alpha) = alphas.get_mut(text)
            {
                *alpha = ThemeColorAlpha::new(incoming);
            }
        }

        if transition.progress() >= 1.0 {
            if let Some(exiting_body) = transition.exiting_body.take() {
                if let Ok((_, _, _, mut node, mut alpha)) = bodies.get_mut(exiting_body) {
                    collapse_step_body(&mut node, &mut alpha);
                }
                if let Ok(kids) = children.get(exiting_body)
                    && let Some(text) = kids.iter().next().copied()
                    && let Ok(mut alpha) = alphas.get_mut(text)
                {
                    *alpha = ThemeColorAlpha::new(0.0);
                }
            }
            if let Some(entering_body) = transition.entering_body {
                if let Ok((_, _, _, mut node, mut alpha)) = bodies.get_mut(entering_body) {
                    node.height = Val::Auto;
                    *alpha = ThemeColorAlpha::new(1.0);
                }
                if let Ok(kids) = children.get(entering_body)
                    && let Some(text) = kids.iter().next().copied()
                    && let Ok(mut alpha) = alphas.get_mut(text)
                {
                    *alpha = ThemeColorAlpha::new(1.0);
                }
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

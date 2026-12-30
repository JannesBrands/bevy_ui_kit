//! Eased selection transitions shared by the toggles.

use super::checkbox::{Md3CheckboxState, Md3CheckboxStyleProperties};
use super::chip::{CHIP_AVATAR_DP, ChipLeading, Md3ChipAvatar, Md3ChipCheckmark, Md3ChipState};
use super::common::{
    Md3CheckboxIndicator, Md3CheckboxMarkPlate, Md3CheckboxStroke, Md3CheckboxStrokeKind,
    Md3ToggleReactionDisc, RADIO_DOT_DP, checkbox_border_token_for_state, checkbox_fill_token,
    checkbox_mark_placements, checkbox_morph_extent_dp, radio_fill_token_for_state,
};
use super::radio::{Md3RadioButtonState, Md3RadioDot, Md3RadioRing, Md3RadioStyleProperties};
use super::switch::{
    Md3SwitchState, Md3SwitchStyleProperties, Md3SwitchThumb, Md3SwitchThumbIcon, Md3SwitchTrack,
    Md3SwitchTrackOutline, SWITCH_THUMB_PRESSED_RADIUS_DP, switch_default_thumb_token,
    switch_icon_color_at_progress, switch_thumb_icon_for_progress, switch_thumb_margin_for,
    switch_thumb_size,
};
use crate::core::assets::Md3ButtonIcon;
use crate::core::events::Md3CheckboxValue;
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_layer::{srgb_blended_color, srgb_matched_alpha_to};
use crate::foundations::state_property::resolve_state_property;
use crate::foundations::theme::Md3Theme;
use bevy::color::Alpha as _;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Query, Res};
use bevy::math::Vec2;
use bevy::prelude::{Text, TextColor};
use bevy::time::Time;
use bevy::ui::{AlignSelf, BorderRadius, Display, JustifySelf, Node, UiRect, UiTransform, Val};
use bevy::ui::{BackgroundColor, BorderColor};
use bevy_ui_foundation::TickerGate;
use bevy_ui_foundation::motion::{EasingCurve, ReducedMotionStyle, TimedCurve};
use bevy_ui_foundation::numeric::lerp_srgba;

// ---------------------------------------------------------------------------
// State transitions
// ---------------------------------------------------------------------------

/// Duration of the checkbox toggle animation.
///
/// Flutter's `ToggleableStateMixin` uses `_kToggleDuration = 200 ms`
/// (`flutter/packages/flutter/lib/src/widgets/toggleable.dart:22`) for the
/// check mark and the radio dot.
pub(super) const CHECKBOX_TOGGLE_SECS: f32 = 0.2;

/// Duration of the switch thumb animation.
///
/// The M3 switch config sets `toggleDuration => 300`
/// (`material_ui-1.12.0/lib/src/generated/switch_defaults_m3.g.dart:221`,
/// applied through `switch.dart:931`).
pub(super) const SWITCH_TOGGLE_SECS: f32 = 0.3;

/// Duration of the chip select controller.
///
/// `_kSelectDuration = 195 ms` in `chip.dart:42`.
pub(super) const CHIP_SELECT_SECS: f32 = 0.195;

/// Forward duration of the chip check-mark reveal inside the select run.
///
/// `_kCheckmarkDuration = 150 ms` in `chip.dart:43`; the checkmark curve is
/// the `Interval(1 - 150/195, 1)` tail of the select controller
/// (`chip.dart:1062-1070`).
pub(super) const CHIP_CHECKMARK_FORWARD_SECS: f32 = 0.15;

/// Reverse duration of the chip check-mark reveal.
///
/// `_kCheckmarkReverseDuration = 50 ms` in `chip.dart:44`; the reverse curve
/// is the `Interval(1 - 50/195, 1)` tail (`chip.dart:1064-1070`).
pub(super) const CHIP_CHECKMARK_REVERSE_SECS: f32 = 0.05;

/// Default duration of the chip enable/disable colour animation.
///
/// `_kDisableDuration = 75 ms` in `chip.dart:47`, wired as the
/// `enableAnimation` controller duration in `chip.dart:1053`
/// (`ChipAnimationStyle.enableAnimation`).
pub(super) const CHIP_ENABLE_SECS: f32 = 0.075;

/// Duration of the switch press reaction (thumb growth to 28 dp).
///
/// Flutter's radial reaction controller runs over `kRadialReactionDuration`
/// (100 ms, `switch.dart:795`) with `Curves.fastOutSlowIn`
/// (`toggleable.dart:164-168`).
pub(super) const SWITCH_PRESS_SECS: f32 = 0.1;

/// Delay before the switch press reaction starts: the tap
/// recognizer's press deadline (`kPressTimeout = 100 ms`,
/// `gestures/constants.dart:14`), at which `onTapDown` fires
/// (`tap.dart:344-352` `didExceedDeadline`).
pub(super) const SWITCH_PRESS_DEADLINE_SECS: f32 = 0.1;

/// Easing curve of one toggle segment (direction-aware).
///
/// Each control mirrors its Flutter `CurvedAnimation` pair:
///
/// * checkbox/radio: `EaseIn` forward, `EaseOut` reverse
///   (`toggleable.dart:159-163`),
/// * switch (M3): `EaseOutBack` forward, `EaseOutBack.flipped()` reverse
///   (`switch.dart:800-801`),
/// * chip: `FastOutSlowIn` over the checkmark `Interval` tail of the
///   195 ms select controller (`chip.dart:1067-1070`); the interval begin
///   inside [`EasingCurve::interval`] carries the forward/reverse split.
///
/// The curves are the canonical foundation [`EasingCurve`] variants
/// (identical control points to the Flutter literals this replaces).
///
/// Segment form: a [`TimedCurve`] eases its own `from -> to` fraction,
/// while Flutter's `CurvedAnimation` applies its curve to the raw
/// controller value (`animations.dart:444-469`). A reverse run starts
/// at raw 1 and reaches Flutter's reverse-curve value
/// `reverseCurve(1 - s)` at segment fraction `s`, which a from-to
/// segment reproduces only with the *flipped* reverse curve:
/// checkbox/radio reverse therefore eases with `EaseIn`
/// (`EaseOut.flipped`), and the switch reverse with `EaseOutBack`
/// again (`EaseOutBack.flipped.flipped`).
fn selection_easing_curve(
    kind: Md3SelectionTransitionKind,
    reversing: bool,
    chip_select_secs: f32,
) -> EasingCurve {
    match (kind, reversing) {
        (Md3SelectionTransitionKind::Checkbox | Md3SelectionTransitionKind::Radio, _) => {
            EasingCurve::EaseIn
        }
        (Md3SelectionTransitionKind::Switch, true | false) => EasingCurve::EaseOutBack,
        // The checkmark interval tails stay proportional to the effective
        // select duration (WP-5): at the framework default of 195 ms these
        // are exactly Flutter's `Interval(1 - 150/195, 1)` forward and
        // `Interval(1 - 50/195, 1)` reverse tails (`chip.dart:1062-1070`),
        // and a custom `select_duration_secs` scales the tails with the
        // controller instead of silently keeping the 195 ms fractions.
        // Flutter's `CurvedAnimation` evaluates the reverse curve
        // directly on the reversing controller (`animations.dart:444-466`):
        // the checkmark amount is `Interval(0.743, 1).transform(1)` at
        // the start of the reverse and reaches 0 as soon as the
        // controller crosses the interval begin (50 ms in). A
        // from-to segment needs the flipped interval to land on the
        // same values.
        (Md3SelectionTransitionKind::Chip, true) => EasingCurve::try_interval(
            1.0 - (CHIP_CHECKMARK_REVERSE_SECS / chip_select_secs).clamp(0.0, 1.0),
            1.0,
            EasingCurve::FastOutSlowIn,
        )
        .and_then(EasingCurve::try_flipped)
        .unwrap_or(EasingCurve::FastOutSlowIn),
        (Md3SelectionTransitionKind::Chip, false) => EasingCurve::try_interval(
            1.0 - (CHIP_CHECKMARK_FORWARD_SECS / chip_select_secs).clamp(0.0, 1.0),
            1.0,
            EasingCurve::FastOutSlowIn,
        )
        .unwrap_or(EasingCurve::FastOutSlowIn),
    }
}

/// Duration of the radio dot scale.
///
/// Flutter's `ToggleableStateMixin` uses `_kToggleDuration = 200 ms`
/// (`toggleable.dart:22`); `radio.dart:849-865` scales the inner dot from
/// `0` to its full radius over the same curve.
pub(super) const RADIO_TOGGLE_SECS: f32 = 0.2;

/// Which selectable control a [`Md3SelectionTransition`] belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::components::selection) enum Md3SelectionTransitionKind {
    /// Checkbox check mark.
    Checkbox,
    /// Switch thumb size and position.
    Switch,
    /// Radio button inner dot diameter.
    Radio,
    /// Filter chip check mark.
    Chip,
}

/// Eased progress between the unselected and selected visuals.
///
/// The component is attached to the control root. Toggling the control
/// retargets the transition; [`advance_selection_transitions_system`] eases it
/// and writes the interpolated geometry back.
///
/// The elapsed/duration/ease mechanics are a foundation [`TimedCurve`] (with
/// its Reduced-Motion snap); each control family eases with its own Flutter
/// `CurvedAnimation` pair (see `selection_easing_curve`). The switch overshoots
/// on `easeOutBack`, the checkbox and radio follow `easeIn`/`easeOut`, and the
/// chip reveals its checkmark over the `fastOutSlowIn` interval tail.
///
/// Retargeting selects the forward/reverse leg from the *current* eased value,
/// so interrupting a run (press -> release mid-transition) continues without a
/// jump and lands exactly on the new target. Under [`Md3Theme::reduced_motion`]
/// the progress snaps to the target immediately, matching the Reduced Motion
/// rule for spatial motion (`foundations/motion.rs`).
///
/// `progress`/`press_progress` are the rendered values as of the last
/// [`Self::advance`] (spawn settles them); the live curve value is
/// `curve.value()` / `press_curve.value()`. Keeping the rendered cache
/// preserves the pre-migration contract that a retarget alone does not move
/// the painted geometry — only the next advance does.
#[derive(Component, Debug, Clone, Copy)]
pub(in crate::components::selection) struct Md3SelectionTransition {
    /// Control family whose visuals this transition drives.
    pub(super) kind: Md3SelectionTransitionKind,
    /// Eased position between the unselected (`0.0`) and selected (`1.0`)
    /// visuals, as of the last advance. The switch's `easeOutBack` curve
    /// legitimately overshoots past `1.0` (and undershoots below `0.0` on
    /// the flipped reverse leg); consumers that cannot overshoot clamp
    /// locally.
    pub(super) progress: f32,
    /// Timed clock of the selection segment; its curve is re-picked on
    /// every retarget (forward vs. flipped/reverse leg).
    pub(super) curve: TimedCurve,
    /// Eased 100 ms press-reaction progress for the switch thumb morph, as
    /// of the last advance.
    pub(super) press_progress: f32,
    /// Timed clock of the press reaction (`FastOutSlowIn`, 100 ms).
    pub(super) press_curve: TimedCurve,
    /// Seconds of the tap recognizer's 100 ms press deadline
    /// (`kPressTimeout`, `gestures/constants.dart:14`) still to run
    /// before the press reaction starts: Flutter's `onTapDown` fires
    /// at the deadline (`tap.dart` `didExceedDeadline`), so a press
    /// held for exactly 100 ms has reaction value 0.
    pub(super) press_delay_left_secs: f32,
    /// Raw (linear) 300 ms controller progress of the switch, as of
    /// the last advance. Flutter drives the switch colour animation
    /// and the thumb-size `TweenSequence` from the raw controller
    /// (`switch.dart:1131-1135,1590`), not from the eased position.
    pub(super) raw_progress: f32,
    /// Timed clock of the raw switch controller (linear).
    pub(super) raw_curve: TimedCurve,
    /// Colour-channel progress of the switch, as of the last advance:
    /// `Curves.easeOut` forward / `Curves.easeIn` reverse applied to
    /// the raw controller (`switch.dart:1131-1135`), in from-to
    /// segment form `EaseOut` in both directions (the reverse leg is
    /// the flipped `easeIn`).
    pub(super) color_progress: f32,
    /// Timed clock of the switch colour channel.
    pub(super) color_curve: TimedCurve,
    /// Thumb radii the switch painter froze for the pressed state
    /// (`_pressedInactiveThumbRadius`/`_pressedActiveThumbRadius`,
    /// `switch.dart:1503-1534`): updated while the reaction runs
    /// forward, frozen while it reverses.
    pub(super) pressed_inactive_radius: f32,
    /// Active-side counterpart of [`Self::pressed_inactive_radius`].
    pub(super) pressed_active_radius: f32,
}

impl Md3SelectionTransition {
    /// Creates a settled transition at `progress`.
    pub(super) const fn settled(kind: Md3SelectionTransitionKind, progress: f32) -> Self {
        /// Builds a completed curve fixed at `value`.
        const fn settled_curve(value: f32) -> TimedCurve {
            TimedCurve {
                from: value,
                to: value,
                elapsed_secs: 0.0,
                duration_secs: 0.0,
                full_duration_secs: 0.0,
                curve: EasingCurve::Linear,
                completed: true,
            }
        }
        Self {
            kind,
            progress,
            curve: settled_curve(progress),
            press_progress: 0.0,
            press_curve: settled_curve(0.0),
            press_delay_left_secs: 0.0,
            raw_progress: progress,
            raw_curve: settled_curve(progress),
            color_progress: progress,
            color_curve: settled_curve(progress),
            pressed_inactive_radius: 8.0,
            pressed_active_radius: 12.0,
        }
    }

    /// Starts a new transition towards `target`.
    ///
    /// Retargeting keeps the current eased curve value as the new segment's
    /// start, so interrupting an animation mid-flight never jumps — the same
    /// guarantee Flutter's controller gives when it reverses from its
    /// current value. The forward/reverse curve leg is chosen against that
    /// current value. Repeating the active target is a no-op.
    pub(super) fn retarget(&mut self, target: f32, duration: f32) {
        let target = target.clamp(0.0, 1.0);
        if (target - self.curve.to).abs() <= f32::EPSILON {
            return;
        }
        let current = self.curve.value();
        let reversing = target < current;
        self.curve = TimedCurve::new(
            current,
            target,
            duration,
            selection_easing_curve(self.kind, reversing, duration),
        );
        if matches!(self.kind, Md3SelectionTransitionKind::Switch) {
            // The raw controller runs at a constant rate
            // (`AnimationController.forward/reverse`): the remaining
            // leg takes `duration` scaled by the raw distance left.
            // The colour channel shares the controller; in segment
            // form it eases with `EaseOut` both ways (see the field
            // docs), scaled by its own remaining distance.
            let raw_current = self.raw_curve.value();
            let raw_duration = duration * (target - raw_current).abs();
            self.raw_curve =
                TimedCurve::new(raw_current, target, raw_duration, EasingCurve::Linear);
            let color_current = self.color_curve.value();
            let color_duration = duration * (target - color_current).abs();
            self.color_curve =
                TimedCurve::new(color_current, target, color_duration, EasingCurve::EaseOut);
        }
    }

    /// Snaps the rendered progress to `progress` with no animation
    /// (WP-3 switch drag-follow): the curve restarts settled at the
    /// drag position so the transition system does not fight the drag,
    /// and a later retarget continues from there.
    pub(super) const fn snap_progress(&mut self, progress: f32) {
        /// Builds a settled curve pinned at `progress`.
        const fn settled(progress: f32) -> TimedCurve {
            TimedCurve {
                from: progress,
                to: progress,
                elapsed_secs: 0.0,
                duration_secs: 0.0,
                full_duration_secs: 0.0,
                curve: EasingCurve::Linear,
                completed: true,
            }
        }
        let progress = progress.clamp(0.0, 1.0);
        self.progress = progress;
        self.raw_progress = progress;
        self.color_progress = progress;
        self.curve = settled(progress);
        self.raw_curve = settled(progress);
        self.color_curve = settled(progress);
    }

    /// Retargets the 100 ms switch press reaction.
    ///
    /// Like [`Self::retarget`], the reaction restarts from its current eased
    /// curve value, so pressing or releasing mid-morph never jumps.
    pub(super) fn retarget_press(&mut self, target: f32) {
        let target = target.clamp(0.0, 1.0);
        if (target - self.press_curve.to).abs() <= f32::EPSILON {
            return;
        }
        if target > 0.5 && self.press_curve.value() <= f32::EPSILON {
            // A fresh press (not a re-press mid-release): the tap
            // recognizer's 100 ms deadline runs first
            // (`kPressTimeout`, `gestures/constants.dart:14`).
            self.press_delay_left_secs = SWITCH_PRESS_DEADLINE_SECS;
        } else {
            self.press_delay_left_secs = 0.0;
        }
        self.press_curve = TimedCurve::new(
            self.press_curve.value(),
            target,
            SWITCH_PRESS_SECS,
            EasingCurve::FastOutSlowIn,
        );
    }

    /// Refreshes the frozen pressed thumb radii from the live
    /// reaction (`switch.dart:1503-1534`): while the reaction is not
    /// reversing, a completed reaction lerps both radii to the
    /// pressed radius, and at the position endpoints the resting
    /// side resets to its plain radius. While reversing the radii
    /// stay frozen at the release values.
    pub(super) fn update_pressed_radii(&mut self, show_icons: bool) {
        // `reaction.status == AnimationStatus.reverse` freezes the
        // radii; a settled released reaction (dismissed, value 0)
        // resumes updates and resets them to the resting radii.
        let reversing = self.press_curve.to <= 0.0 && !self.press_curve.is_complete();
        if reversing {
            return;
        }
        let (inactive_rest, active_rest) = if show_icons {
            (12.0, 12.0)
        } else {
            (8.0, 12.0)
        };
        let reaction = self.press_progress;
        if self.press_curve.is_complete() && self.press_curve.to > 0.5 {
            self.pressed_inactive_radius =
                (SWITCH_THUMB_PRESSED_RADIUS_DP - inactive_rest).mul_add(reaction, inactive_rest);
            self.pressed_active_radius =
                (SWITCH_THUMB_PRESSED_RADIUS_DP - active_rest).mul_add(reaction, active_rest);
        }
        if self.progress <= f32::EPSILON {
            self.pressed_inactive_radius =
                (SWITCH_THUMB_PRESSED_RADIUS_DP - inactive_rest).mul_add(reaction, inactive_rest);
            self.pressed_active_radius = active_rest;
        }
        if self.progress >= 1.0 - f32::EPSILON {
            self.pressed_active_radius =
                (SWITCH_THUMB_PRESSED_RADIUS_DP - active_rest).mul_add(reaction, active_rest);
            self.pressed_inactive_radius = inactive_rest;
        }
    }

    /// Accrues the transition under a disabled `TickerMode` gate
    /// (ANIM-15): both clocks keep running against wall time while no
    /// rendered field changes, so re-opening the gate jumps to the
    /// accumulated position on the next [`Self::advance`].
    pub(super) fn accrue_muted(&mut self, dt_secs: f32, reduced_motion: bool) {
        self.curve
            .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Scale);
        if matches!(self.kind, Md3SelectionTransitionKind::Switch) {
            self.raw_curve
                .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Scale);
            self.color_curve
                .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Scale);
            self.press_curve
                .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Scale);
            if dt_secs.is_finite() && dt_secs > 0.0 {
                self.press_delay_left_secs = (self.press_delay_left_secs - dt_secs).max(0.0);
            }
        }
    }

    /// Advances the transition and returns `true` when the visuals changed.
    ///
    /// Reduced Motion (and a zero duration) snap straight to the target via
    /// [`TimedCurve::step`]; a non-finite frame delta snaps as well,
    /// matching the pre-migration hand-rolled advance. The switch press
    /// reaction advances on the same clock so a held press keeps morphing
    /// while the toggle itself is settled.
    pub(super) fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        let snap = reduced_motion || !dt_secs.is_finite();
        let mut changed = false;
        if !self.curve.is_complete() || (self.curve.value() - self.progress).abs() > f32::EPSILON {
            let was_in_flight = (self.progress - self.curve.to).abs() > f32::EPSILON
                || (self.curve.value() - self.progress).abs() > f32::EPSILON;
            let _ = self.curve.step(dt_secs, snap);
            self.progress = self.curve.value();
            changed |= was_in_flight;
        }
        if matches!(self.kind, Md3SelectionTransitionKind::Switch) {
            if !self.raw_curve.is_complete()
                || (self.raw_curve.value() - self.raw_progress).abs() > f32::EPSILON
            {
                let was_in_flight = (self.raw_progress - self.raw_curve.to).abs() > f32::EPSILON
                    || (self.raw_curve.value() - self.raw_progress).abs() > f32::EPSILON;
                let _ = self.raw_curve.step(dt_secs, snap);
                self.raw_progress = self.raw_curve.value();
                changed |= was_in_flight;
            }
            if !self.color_curve.is_complete()
                || (self.color_curve.value() - self.color_progress).abs() > f32::EPSILON
            {
                let was_in_flight = (self.color_progress - self.color_curve.to).abs()
                    > f32::EPSILON
                    || (self.color_curve.value() - self.color_progress).abs() > f32::EPSILON;
                let _ = self.color_curve.step(dt_secs, snap);
                self.color_progress = self.color_curve.value();
                changed |= was_in_flight;
            }
        }
        if matches!(self.kind, Md3SelectionTransitionKind::Switch) {
            // The press deadline consumes wall time before the
            // reaction clock starts (reduced motion snaps both).
            let press_dt = if snap {
                self.press_delay_left_secs = 0.0;
                dt_secs
            } else if self.press_delay_left_secs > 0.0 && dt_secs.is_finite() && dt_secs > 0.0 {
                let spent = self.press_delay_left_secs.min(dt_secs);
                self.press_delay_left_secs -= spent;
                dt_secs - spent
            } else {
                dt_secs
            };
            if self.press_delay_left_secs <= 0.0
                && (!self.press_curve.is_complete()
                    || (self.press_curve.value() - self.press_progress).abs() > f32::EPSILON)
            {
                let was_in_flight = (self.press_progress - self.press_curve.to).abs()
                    > f32::EPSILON
                    || (self.press_curve.value() - self.press_progress).abs() > f32::EPSILON;
                let _ = self.press_curve.step(press_dt, snap);
                self.press_progress = self.press_curve.value();
                changed |= was_in_flight;
            }
        }
        changed
    }
}

/// Queries used by [`advance_selection_transitions_system`].
///
/// They are bundled in one `SystemParam` so the system stays under Bevy's
/// per-system parameter limit (WP-3 added the colour-channel queries).
#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::components::selection) struct SelectionTransitionQueries<'w, 's> {
    transitions: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Md3SelectionTransition,
            &'static Children,
        ),
    >,
    children: Query<'w, 's, &'static Children>,
    interactions: Query<'w, 's, &'static Md3InteractionState>,
    /// Focus-highlight policy: animated colours read the gated
    /// focused flag ([`highlighted_focus`]).
    focus_policy: Option<Res<'w, crate::core::a11y::Md3FocusRingPolicy>>,
    switches: Query<'w, 's, &'static Md3SwitchState>,
    thumb_nodes: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<Md3SwitchThumb>,
            Without<Md3RadioDot>,
            Without<Md3ChipCheckmark>,
            Without<Md3ChipAvatar>,
            Without<Md3CheckboxStroke>,
        ),
    >,
    dot_nodes: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<Md3RadioDot>,
            Without<Md3SwitchThumb>,
            Without<Md3ChipCheckmark>,
            Without<Md3ChipAvatar>,
            Without<Md3CheckboxStroke>,
        ),
    >,
    radio_rings: Query<'w, 's, (), With<Md3RadioRing>>,
    radio_buttons: Query<'w, 's, &'static Md3RadioButtonState>,
    radio_styles: Query<'w, 's, &'static Md3RadioStyleProperties>,
    ring_borders: Query<
        'w,
        's,
        &'static mut BorderColor,
        (
            With<Md3RadioRing>,
            Without<Md3SwitchTrack>,
            Without<Md3SwitchTrackOutline>,
        ),
    >,
    dot_backgrounds: Query<
        'w,
        's,
        &'static mut BackgroundColor,
        (
            With<Md3RadioDot>,
            Without<Md3SwitchThumb>,
            Without<Md3SwitchTrack>,
            Without<Md3ChipCheckmark>,
        ),
    >,
    switch_styles: Query<'w, 's, &'static Md3SwitchStyleProperties>,
    track_colors: Query<
        'w,
        's,
        &'static mut BackgroundColor,
        (
            With<Md3SwitchTrack>,
            Without<Md3SwitchThumb>,
            Without<Md3RadioDot>,
            Without<Md3ChipCheckmark>,
        ),
    >,
    track_outlines: Query<
        'w,
        's,
        &'static mut BorderColor,
        (
            With<Md3SwitchTrackOutline>,
            Without<Md3SwitchThumb>,
            Without<Md3RadioDot>,
            Without<Md3ChipCheckmark>,
            Without<Md3RadioRing>,
            Without<Md3CheckboxIndicator>,
        ),
    >,
    outline_nodes: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<Md3SwitchTrackOutline>,
            Without<Md3SwitchThumb>,
            Without<Md3RadioDot>,
            Without<Md3ChipCheckmark>,
            Without<Md3ChipAvatar>,
            Without<Md3CheckboxIndicator>,
            Without<Md3ToggleReactionDisc>,
            Without<Md3CheckboxStroke>,
        ),
    >,
    thumb_backgrounds: Query<
        'w,
        's,
        &'static mut BackgroundColor,
        (
            With<Md3SwitchThumb>,
            Without<Md3RadioDot>,
            Without<Md3SwitchTrack>,
            Without<Md3ChipCheckmark>,
        ),
    >,
    switch_thumb_icons: Query<
        'w,
        's,
        (
            &'static mut Text,
            &'static mut Md3ButtonIcon,
            &'static mut TextColor,
        ),
        (With<Md3SwitchThumbIcon>, Without<Md3ChipCheckmark>),
    >,
    checkbox_plates: Query<'w, 's, (), With<Md3CheckboxMarkPlate>>,
    checkbox_strokes: Query<
        'w,
        's,
        (
            &'static mut Node,
            &'static mut UiTransform,
            &'static Md3CheckboxStroke,
        ),
        (
            With<Md3CheckboxStroke>,
            Without<Md3SwitchThumb>,
            Without<Md3SwitchTrack>,
            Without<Md3RadioDot>,
            Without<Md3ChipCheckmark>,
            Without<Md3ChipAvatar>,
            Without<Md3CheckboxIndicator>,
        ),
    >,
    checkbox_indicators: Query<
        'w,
        's,
        (
            &'static mut Node,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
        (
            With<Md3CheckboxIndicator>,
            Without<Md3SwitchThumb>,
            Without<Md3SwitchTrack>,
            Without<Md3RadioDot>,
            Without<Md3RadioRing>,
            Without<Md3ChipCheckmark>,
            Without<Md3ChipAvatar>,
            Without<Md3CheckboxStroke>,
            Without<Md3SwitchTrackOutline>,
        ),
    >,
    checkbox_states: Query<
        'w,
        's,
        (
            &'static Md3CheckboxState,
            Option<&'static Md3CheckboxStyleProperties>,
        ),
    >,
    chip_marks: Query<
        'w,
        's,
        (
            &'static mut Node,
            &'static mut Text,
            &'static mut TextColor,
            &'static Md3ChipCheckmark,
            &'static mut UiTransform,
        ),
        (
            With<Md3ChipCheckmark>,
            Without<Md3SwitchThumb>,
            Without<Md3SwitchThumbIcon>,
            Without<Md3RadioDot>,
            Without<Md3ChipAvatar>,
            Without<Md3CheckboxStroke>,
        ),
    >,
    chip_avatars: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<Md3ChipAvatar>,
            Without<Md3ChipCheckmark>,
            Without<Md3SwitchThumb>,
            Without<Md3RadioDot>,
            Without<Md3CheckboxStroke>,
        ),
    >,
    chips: Query<'w, 's, &'static Md3ChipState>,
}

/// Advances the checkbox, switch, radio, and chip transitions.
///
/// The system only writes visuals while a transition is in flight (or the
/// switch's press morph changed), so a resting control keeps the exact
/// geometry [`spawn`](super::checkbox::Md3Checkbox::spawn) produced and the
/// static gallery captures stay byte-identical.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive per-family transition application step"
)]
pub(in crate::components::selection) fn advance_selection_transitions_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    ticker_gate: TickerGate,
    mut queries: SelectionTransitionQueries,
) {
    let SelectionTransitionQueries {
        transitions,
        children,
        interactions,
        focus_policy,
        switches,
        thumb_nodes,
        dot_nodes,
        radio_rings,
        radio_buttons,
        radio_styles,
        ring_borders,
        dot_backgrounds,
        switch_styles,
        track_colors,
        track_outlines,
        outline_nodes,
        thumb_backgrounds,
        switch_thumb_icons,
        checkbox_plates,
        checkbox_strokes,
        checkbox_indicators,
        checkbox_states,
        chip_marks,
        chip_avatars,
        chips,
    } = &mut queries;
    let dt_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);

    for (entity, mut transition, root_children) in transitions.iter_mut() {
        // The switch thumb grows to 28 dp over the 100 ms radial reaction
        // while pressed (`switch.dart:795,1505-1617`); Reduced Motion still
        // suppresses the spatial growth entirely.
        let pressed = !reduced_motion
            && matches!(transition.kind, Md3SelectionTransitionKind::Switch)
            && interactions
                .get(entity)
                .is_ok_and(|state| state.pressed && !state.disabled);
        transition.retarget_press(f32::from(u8::from(pressed)));

        if !ticker_gate.allows(entity) {
            transition.accrue_muted(dt_secs, reduced_motion);
            continue;
        }
        if !transition.advance(dt_secs, reduced_motion) {
            continue;
        }
        let progress = transition.progress;
        match transition.kind {
            Md3SelectionTransitionKind::Switch => {
                let show_icons = switches.get(entity).is_ok_and(|state| state.show_icons);
                // The painter's thumb size (`switch.dart:1593-1617`):
                // a completed press reaction paints the pressed-radius
                // circle; otherwise the position `TweenSequence` runs
                // on the raw controller between the frozen pressed
                // radii. The 34x22 transitional size appears only
                // mid-travel, never as a press morph.
                transition.update_pressed_radii(show_icons);
                let press_completed =
                    transition.press_curve.to > 0.5 && transition.press_curve.is_complete();
                let (thumb_w, thumb_h) = if press_completed {
                    (
                        SWITCH_THUMB_PRESSED_RADIUS_DP * 2.0,
                        SWITCH_THUMB_PRESSED_RADIUS_DP * 2.0,
                    )
                } else {
                    switch_thumb_size(
                        transition.raw_progress,
                        transition.curve.to > 0.5,
                        transition.pressed_inactive_radius,
                        transition.pressed_active_radius,
                    )
                };
                let margin = switch_thumb_margin_for(
                    progress,
                    (thumb_w, thumb_h),
                    theme
                        .as_deref()
                        .is_some_and(|theme| theme.direction.is_rtl()),
                );
                // Colour channel (skipped for disabled/error/styled
                // switches, whose direct colours the spawn/apply
                // paths own): colours follow the separate
                // easeOut/easeIn colour animation over the raw
                // controller (`switch.dart:1131-1135,1623-1643`), not
                // the overshooting position curve.
                let lerp_colors = theme.as_deref().is_some()
                    && switch_styles.get(entity).is_ok_and(|style| {
                        // WP-24-5: themed track/thumb roles own the
                        // direct colours exactly like widget properties.
                        style.track.is_none()
                            && style.thumb.is_none()
                            && style.theme_track.is_none()
                            && style.theme_thumb.is_none()
                    })
                    && switches
                        .get(entity)
                        .is_ok_and(|state| !state.disabled && !state.error);
                let scheme = theme.as_deref().map(Md3Theme::color_scheme);
                let color_t = transition.color_progress.clamp(0.0, 1.0);
                // The resolved outline width rides the style properties
                // (switch/mod.rs) onto the outline sibling node.
                let outline_width = switch_styles.get(entity).map_or(2.0, |style| {
                    if style.outline_width_dp > 0.0 && style.outline_width_dp.is_finite() {
                        style.outline_width_dp
                    } else {
                        2.0
                    }
                });
                for child in root_children.iter().copied() {
                    if let Ok(mut node) = thumb_nodes.get_mut(child) {
                        node.width = Val::Px(thumb_w);
                        node.height = Val::Px(thumb_h);
                        node.border_radius = BorderRadius::all(Val::Px(thumb_w.min(thumb_h) / 2.0));
                        node.margin = margin;
                    }
                    // The reaction disc follows the thumb centre in
                    // the reaction system (`reaction.rs`).
                    if lerp_colors && let Some(scheme) = scheme.as_ref() {
                        if let Ok(mut background) = track_colors.get_mut(child) {
                            background.0 = lerp_srgba(
                                scheme.color(SemanticToken::SurfaceContainerHighest),
                                scheme.color(SemanticToken::Primary),
                                color_t,
                            );
                        }
                        // The outline strokes over the fill at a
                        // constant 2 dp (`_paintTrackWith`); only its
                        // colour lerps toward transparent.
                        if let Ok(mut border) = track_outlines.get_mut(child) {
                            *border = BorderColor::all(lerp_srgba(
                                scheme.color(SemanticToken::Outline),
                                Color::NONE,
                                color_t,
                            ));
                        }
                        if let Ok(mut outline_node) = outline_nodes.get_mut(child) {
                            outline_node.border = UiRect::all(Val::Px(outline_width));
                        }
                        if let Ok(mut background) = thumb_backgrounds.get_mut(child) {
                            // Flutter lerps thumb colours by the colour
                            // animation, picking the pressed pair while
                            // the reaction is live and mixing one
                            // pressed colour in from the travel
                            // direction otherwise (`switch.dart:1634-1643`).
                            // The resting colours resolve without the
                            // pressed flag (the mixin states never carry
                            // it); the pressed colours resolve with it.
                            let live = interactions.get(entity).copied().unwrap_or_default();
                            let live = Md3InteractionState {
                                focused: crate::core::a11y::highlighted_focus(
                                    live.focused,
                                    focus_policy.as_deref(),
                                ),
                                ..live
                            };
                            let resting = Md3InteractionState {
                                pressed: false,
                                ..live
                            };
                            let pressed = Md3InteractionState {
                                pressed: true,
                                ..live
                            };
                            let inactive = switch_default_thumb_token(
                                false,
                                Md3InteractionState {
                                    selected: false,
                                    ..resting
                                },
                            );
                            let active = switch_default_thumb_token(
                                true,
                                Md3InteractionState {
                                    selected: true,
                                    ..resting
                                },
                            );
                            let inactive_pressed = switch_default_thumb_token(
                                false,
                                Md3InteractionState {
                                    selected: false,
                                    ..pressed
                                },
                            );
                            let active_pressed = switch_default_thumb_token(
                                true,
                                Md3InteractionState {
                                    selected: true,
                                    ..pressed
                                },
                            );
                            let reaction_dismissed = transition.press_progress <= f32::EPSILON
                                && (transition.press_delay_left_secs > 0.0
                                    || (transition.press_curve.is_complete()
                                        && transition.press_curve.to <= 0.5));
                            let (from, to) = if !reaction_dismissed {
                                (inactive_pressed, active_pressed)
                            } else if transition.curve.is_complete() {
                                (inactive, active)
                            } else if transition.curve.to > 0.5 {
                                (inactive_pressed, active)
                            } else {
                                (inactive, active_pressed)
                            };
                            background.0 =
                                lerp_srgba(scheme.color(from), scheme.color(to), color_t);
                        }
                    }
                }
                // WP-26-2/MAT-16: the thumb icon follows the animated
                // position (flips at 0.5 of the eased progress, colour
                // lerped), not the target `checked`
                // (`switch.dart` `_SwitchPainter.paint`).
                if show_icons && let Some(scheme) = scheme.as_ref() {
                    let (glyph, icon_id) = switch_thumb_icon_for_progress(progress);
                    let disabled = switches.get(entity).is_ok_and(|state| state.disabled);
                    let icon_color =
                        switch_icon_color_at_progress(scheme, transition.color_progress, disabled);
                    for child in root_children.iter().copied() {
                        let Ok(thumb_children) = children.get(child) else {
                            continue;
                        };
                        for icon_entity in thumb_children.iter().copied() {
                            if let Ok((mut text, mut icon, mut color)) =
                                switch_thumb_icons.get_mut(icon_entity)
                            {
                                glyph.clone_into(&mut text.0);
                                icon.icon = icon_id.clone();
                                color.0 = icon_color;
                            }
                        }
                    }
                }
            }
            Md3SelectionTransitionKind::Radio => {
                // `radio.dart:849` scales the inner dot from zero to its full
                // radius over 200 ms. Locate the ring/dot by their markers so a
                // label or slot sibling can never be mistaken for the geometry.
                let Some(ring) = root_children
                    .iter()
                    .copied()
                    .find(|child| radio_rings.contains(*child))
                else {
                    continue;
                };
                let Ok(ring_children) = children.get(ring) else {
                    continue;
                };
                let Some(dot) = ring_children
                    .iter()
                    .copied()
                    .find(|child| dot_nodes.contains(*child))
                else {
                    continue;
                };
                if let Ok(mut node) = dot_nodes.get_mut(dot) {
                    let dot_diameter = radio_buttons
                        .get(entity)
                        .map_or(RADIO_DOT_DP, |button| button.dot_diameter);
                    let diameter = dot_diameter * progress.clamp(0.0, 1.0);
                    node.width = Val::Px(diameter);
                    node.height = Val::Px(diameter);
                    node.min_width = Val::Px(0.0);
                    node.min_height = Val::Px(0.0);
                    node.border_radius = BorderRadius::all(Val::Px(diameter / 2.0));
                    // Keep the dot concentric with the ring while it scales:
                    // the ring layout centres it, and zero offsets split the
                    // remaining inner face symmetrically on all sides.
                    node.margin = UiRect::ZERO;
                    node.padding = UiRect::ZERO;
                    node.align_self = AlignSelf::Center;
                    node.justify_self = JustifySelf::Center;
                }
                // Colour channel: ring and dot colours lerp in sRGB
                // between the inactive and active fill colours, each
                // resolved under the live interaction with its own
                // selected flag (`radio.dart:841-849`): while the
                // pointer hovers, the inactive fill is `onSurface`,
                // not the resting `onSurfaceVariant`, and the dot
                // stays opaque at every size. Skipped for disabled or
                // fill-styled buttons.
                let disabled = interactions.get(entity).is_ok_and(|state| state.disabled);
                let styled = radio_styles
                    .get(entity)
                    .is_ok_and(|style| style.fill_color.is_some());
                if !disabled
                    && !styled
                    && let Some(theme) = theme.as_deref()
                {
                    let scheme = theme.color_scheme();
                    let clamped = progress.clamp(0.0, 1.0);
                    let live = interactions.get(entity).copied().unwrap_or_default();
                    let live = Md3InteractionState {
                        focused: crate::core::a11y::highlighted_focus(
                            live.focused,
                            focus_policy.as_deref(),
                        ),
                        ..live
                    };
                    let style = radio_styles.get(entity).ok();
                    let widget_fill = style.and_then(|style| style.fill_color.as_ref());
                    let theme_fill = style.and_then(|style| style.theme_fill_color.as_ref());
                    let inactive_token = radio_fill_token_for_state(
                        false,
                        Md3InteractionState {
                            selected: false,
                            ..live
                        },
                        widget_fill,
                        theme_fill,
                    );
                    let active_token = radio_fill_token_for_state(
                        true,
                        Md3InteractionState {
                            selected: true,
                            ..live
                        },
                        widget_fill,
                        theme_fill,
                    );
                    let inactive_color = scheme.color(inactive_token);
                    let active_color = scheme.color(active_token);
                    if let Ok(mut border) = ring_borders.get_mut(ring) {
                        *border =
                            BorderColor::all(lerp_srgba(inactive_color, active_color, clamped));
                    }
                    if let Ok(mut background) = dot_backgrounds.get_mut(dot) {
                        background.0 = lerp_srgba(inactive_color, active_color, clamped);
                    }
                }
            }
            Md3SelectionTransitionKind::Checkbox => {
                // Marker-based lookup (like the radio arm): the indicator and
                // its glyph are found by marker, never by child position, so
                // a label sibling can never be scaled by mistake.
                let Some(indicator) = root_children
                    .iter()
                    .copied()
                    .find(|child| checkbox_indicators.contains(*child))
                else {
                    continue;
                };
                let Ok((mut indicator_node, mut background, mut border)) =
                    checkbox_indicators.get_mut(indicator)
                else {
                    continue;
                };
                // Flutter's `_CheckboxPainter`: the square shrinks by one
                // stroke width at the midpoint (`_outerRectAt`) and its
                // fill/outline lerp over the first 25 % / 50 % of the run.
                let extent = checkbox_morph_extent_dp(progress);
                indicator_node.width = Val::Px(extent);
                indicator_node.height = Val::Px(extent);
                let scheme = theme.as_deref().map(Md3Theme::color_scheme);
                if let Ok((state, style)) = checkbox_states.get(entity)
                    && !state.disabled
                    && let Some(scheme) = scheme.as_ref()
                {
                    let live = interactions.get(entity).copied().unwrap_or_default();
                    let live = Md3InteractionState {
                        focused: crate::core::a11y::highlighted_focus(
                            live.focused,
                            focus_policy.as_deref(),
                        ),
                        ..live
                    };
                    let active_interaction = Md3InteractionState {
                        selected: true,
                        disabled: false,
                        error: state.error,
                        ..live
                    };
                    let inactive_interaction = Md3InteractionState {
                        selected: false,
                        ..active_interaction
                    };
                    let active_token = resolve_state_property(
                        style.and_then(|style| style.fill.as_ref()),
                        style.and_then(|style| style.theme_fill.as_ref()),
                        active_interaction,
                    )
                    .copied()
                    .or_else(|| checkbox_fill_token(Md3CheckboxValue::Checked, state.error));
                    let inactive_token = resolve_state_property(
                        style.and_then(|style| style.fill.as_ref()),
                        style.and_then(|style| style.theme_fill.as_ref()),
                        inactive_interaction,
                    )
                    .copied()
                    .or_else(|| checkbox_fill_token(Md3CheckboxValue::Unchecked, state.error));
                    let active_border = checkbox_border_token_for_state(
                        Md3CheckboxValue::Checked,
                        state.error,
                        active_interaction,
                        style.and_then(|style| style.border.as_ref()),
                        style.and_then(|style| style.theme_border.as_ref()),
                    );
                    let inactive_border = checkbox_border_token_for_state(
                        Md3CheckboxValue::Unchecked,
                        state.error,
                        inactive_interaction,
                        style.and_then(|style| style.border.as_ref()),
                        style.and_then(|style| style.theme_border.as_ref()),
                    );
                    let t = progress.clamp(0.0, 1.0);
                    let active_fill = active_token.map_or(Color::NONE, |token| scheme.color(token));
                    let inactive_fill =
                        inactive_token.map_or(Color::NONE, |token| scheme.color(token));
                    // Fill lerps in sRGB (`_colorAt`, `checkbox.dart:773-776`);
                    // Bevy composites the translucent fill in linear
                    // space over the surface, so the alpha is re-solved
                    // to land on Flutter's sRGB blend over the surface.
                    let lerped_fill =
                        lerp_srgba(inactive_fill, active_fill, (t / 0.25).clamp(0.0, 1.0));
                    let surface = scheme.color(SemanticToken::Surface);
                    let fill_target = srgb_blended_color(lerped_fill, surface, lerped_fill.alpha());
                    background.0 = lerped_fill.with_alpha(srgb_matched_alpha_to(
                        lerped_fill,
                        surface,
                        fill_target,
                        lerped_fill.alpha(),
                    ));
                    // `BorderSide.lerp(inactiveSide, activeSide, t)` while
                    // `t <= 0.5`, then the active side verbatim
                    // (`checkbox.dart:885-889`).
                    let inactive_border_color = scheme.color(inactive_border);
                    let active_border_color = scheme.color(active_border);
                    *border = BorderColor::all(if t <= 0.5 {
                        lerp_srgba(inactive_border_color, active_border_color, t)
                    } else {
                        active_border_color
                    });
                }
                // Mark strokes on the plate (see
                // `Md3CheckboxMarkPlate`): placements follow the
                // painter progress directly, with the dash standing
                // in for the check while indeterminate.
                let Some(plate) = root_children
                    .iter()
                    .copied()
                    .find(|child| checkbox_plates.contains(*child))
                else {
                    continue;
                };
                let Ok(plate_children) = children.get(plate) else {
                    continue;
                };
                let dash = checkbox_states
                    .get(entity)
                    .is_ok_and(|(state, _)| matches!(state.value, Md3CheckboxValue::Indeterminate));
                let placements = checkbox_mark_placements(progress, dash);
                for stroke_entity in plate_children.iter().copied() {
                    let Ok((mut node, mut transform, kind)) =
                        checkbox_strokes.get_mut(stroke_entity)
                    else {
                        continue;
                    };
                    let (left, top, width, angle) = placements[match kind.0 {
                        Md3CheckboxStrokeKind::CheckShort => 0,
                        Md3CheckboxStrokeKind::CheckLong => 1,
                        Md3CheckboxStrokeKind::Dash => 2,
                    }];
                    node.position_type = bevy::ui::PositionType::Absolute;
                    node.left = Val::Px(left);
                    node.top = Val::Px(top);
                    node.width = Val::Px(width);
                    transform.rotation = bevy::math::Rot2::radians(angle);
                }
            }
            Md3SelectionTransitionKind::Chip => {
                // Flutter reveals the checkmark with a transform scale and an
                // opacity fade (`chip.dart:1067-1070`), not a font resize:
                // the glyph keeps its 18 dp font while its container scales
                // and its colour alpha follows the eased reveal. The
                // checkmark lives under the 32 dp paint child, so descend
                // one level before matching markers.
                let mut candidates: Vec<Entity> = root_children.iter().copied().collect();
                for child in root_children.iter().copied() {
                    if let Ok(grandchildren) = children.get(child) {
                        candidates.extend(grandchildren.iter().copied());
                    }
                }
                // `showCheckmark=false` (WP-5, `chip.dart:1363-1364,1808`)
                // suppresses the checkmark entirely: the glyph stays hidden
                // and the avatar drawer never draws the avatar out, so the
                // leading avatar/icon remains in place when selected.
                let checkmark_allowed = chips
                    .get(entity)
                    .map_or(true, |state| state.show_checkmark.unwrap_or(true));
                // Slot-capable chips (no avatar/icon competing for the
                // slot) animate the checkmark node's width with the
                // drawer instead of unmounting it at the settle; see
                // `chip_checkmark_slot_capable` in the chip tokens.
                let slot_capable = chips.get(entity).is_ok_and(|state| {
                    state.show_checkmark.unwrap_or(true)
                        && matches!(state.leading, ChipLeading::None | ChipLeading::Checkmark)
                        && (state.kind.is_toggling() || state.leading.is_checkmark())
                });
                for child in candidates {
                    if let Ok((mut node, mut text, mut color, mark, mut transform)) =
                        chip_marks.get_mut(child)
                    {
                        let scale = if checkmark_allowed {
                            progress.clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        transform.scale = Vec2::splat(scale);
                        color.0 = color.0.with_alpha(mark.base_alpha * scale);
                        if checkmark_allowed && (progress > 0.0 || transition.curve.to > 0.0) {
                            node.display = Display::Flex;
                            if slot_capable {
                                node.width = Val::Px(mark.slot_width_dp * scale);
                            }
                        } else if slot_capable {
                            // Settled dismissed: stay mounted at width 0
                            // (no glyph space reserved) so the drawer can
                            // animate from here on the next selection.
                            node.display = Display::Flex;
                            node.width = Val::Px(0.0);
                            text.0.clear();
                        } else {
                            node.display = Display::None;
                            // Settled hidden: clear the glyph so the slot
                            // reserves no space, exactly as at spawn.
                            text.0.clear();
                        }
                    }
                    if let Ok(mut node) = chip_avatars.get_mut(child) {
                        // Avatar drawer (`chip.dart:1876-1888`): the slot
                        // width follows the eased progress complement, so
                        // selecting draws the avatar out and deselecting
                        // draws it back in over the same select controller.
                        // With `showCheckmark=false` the drawer stays open
                        // and the avatar keeps its full width.
                        let width = if checkmark_allowed {
                            CHIP_AVATAR_DP * (1.0 - progress.clamp(0.0, 1.0))
                        } else {
                            CHIP_AVATAR_DP
                        };
                        node.width = Val::Px(width);
                        node.display = if width > 0.01 {
                            Display::Flex
                        } else {
                            Display::None
                        };
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Md3SelectionTransition, Md3SelectionTransitionKind};
    use bevy_ui_foundation::motion::EasingCurve;

    #[test]
    fn reverse_leg_uses_the_flipped_reverse_curve() {
        // Flutter's CurvedAnimation applies the reverse curve to the
        // raw controller (`animations.dart:444-469`): a from-to
        // segment must ease with the flipped reverse curve, so a
        // checkbox untoggle at half-time sits at `1 - easeIn(0.5)`,
        // not at `1 - easeOut(0.5)`.
        let mut checkbox =
            Md3SelectionTransition::settled(Md3SelectionTransitionKind::Checkbox, 1.0);
        checkbox.retarget(0.0, 0.2);
        assert!(checkbox.advance(0.1, false));
        let expected = 1.0 - EasingCurve::EaseIn.ease(0.5);
        assert!(
            (checkbox.progress - expected).abs() < 1e-6,
            "halfway untoggle: got {}, want {}",
            checkbox.progress,
            expected
        );
        assert!(checkbox.advance(10.0, false));
        assert_eq!(checkbox.progress, 0.0);

        // Switch reverse: `easeOutBack.flipped` on the raw value is
        // the segment easing `easeOutBack` again (double flip).
        let mut switch = Md3SelectionTransition::settled(Md3SelectionTransitionKind::Switch, 1.0);
        switch.retarget(0.0, 0.3);
        assert!(switch.advance(0.15, false));
        let expected = 1.0 - EasingCurve::EaseOutBack.ease(0.5);
        assert!(
            (switch.progress - expected).abs() < 1e-6,
            "halfway switch reverse: got {}, want {}",
            switch.progress,
            expected
        );
    }

    #[test]
    fn switch_colour_and_raw_channels_run_separate_from_position() {
        // The colour animation is `easeOut`/`easeIn` over the raw
        // 300 ms controller (`switch.dart:1131-1135`): at 75 ms the
        // raw value is 0.25 and the colour progress is
        // `easeOut(0.25)`, while the position rides `easeOutBack`.
        let mut transition =
            Md3SelectionTransition::settled(Md3SelectionTransitionKind::Switch, 0.0);
        transition.retarget(1.0, 0.3);
        assert!(transition.advance(0.075, false));
        assert!((transition.raw_progress - 0.25).abs() < 1e-6);
        let expected_color = EasingCurve::EaseOut.ease(0.25);
        assert!(
            (transition.color_progress - expected_color).abs() < 1e-6,
            "colour at 75 ms: got {}, want {}",
            transition.color_progress,
            expected_color
        );
        assert!(
            (transition.progress - EasingCurve::EaseOutBack.ease(0.25)).abs() < 1e-6,
            "position stays on easeOutBack"
        );
        // Reverse: the colour channel eases back with the flipped
        // easeIn segment (EaseOut), landing on 0 with the run.
        transition.retarget(0.0, 0.3);
        assert!(transition.advance(10.0, false));
        assert_eq!(transition.color_progress, 0.0);
        assert_eq!(transition.raw_progress, 0.0);
        assert_eq!(transition.progress, 0.0);
    }

    #[test]
    fn press_reaction_waits_for_the_tap_deadline() {
        // `onTapDown` fires at the 100 ms press deadline
        // (`kPressTimeout`): a press held 100 ms has reaction 0, and
        // the 100 ms fastOutSlowIn run starts only after that.
        let mut transition =
            Md3SelectionTransition::settled(Md3SelectionTransitionKind::Switch, 0.0);
        transition.retarget_press(1.0);
        let _ = transition.advance(0.1, false);
        assert_eq!(transition.press_progress, 0.0);
        let _ = transition.advance(0.05, false);
        let expected = EasingCurve::FastOutSlowIn.ease(0.5);
        assert!(
            (transition.press_progress - expected).abs() < 1e-6,
            "150 ms held (50 ms of reaction): got {}, want {}",
            transition.press_progress,
            expected
        );
        // Releasing before the deadline never starts the reaction.
        let mut quick = Md3SelectionTransition::settled(Md3SelectionTransitionKind::Switch, 0.0);
        quick.retarget_press(1.0);
        let _ = quick.advance(0.05, false);
        quick.retarget_press(0.0);
        let _ = quick.advance(0.2, false);
        assert_eq!(quick.press_progress, 0.0);
    }

    #[test]
    fn reversing_mid_transition_lands_exactly_on_end_values() {
        // Press -> release mid-flight (switch, overshooting curve): the
        // reverse leg starts from the current eased value and settles
        // exactly on 0.0; a following forward run settles exactly on 1.0.
        let mut transition =
            Md3SelectionTransition::settled(Md3SelectionTransitionKind::Switch, 0.0);
        transition.retarget(1.0, 0.3);
        assert!(transition.advance(0.15, false));
        // `easeOutBack` legitimately overshoots past 1.0 mid-flight.
        assert!(transition.progress > 0.0 && (transition.progress - 1.0).abs() > 0.01);
        transition.retarget_press(1.0);
        transition.retarget(0.0, 0.3);
        assert!(transition.advance(0.1, false));
        transition.retarget_press(0.0);
        assert!(transition.advance(0.1, false));
        assert!(transition.advance(10.0, false));
        assert_eq!(transition.progress, 0.0);
        assert_eq!(transition.press_progress, 0.0);

        transition.retarget(1.0, 0.3);
        assert!(transition.advance(10.0, false));
        assert_eq!(transition.progress, 1.0);
    }

    #[test]
    fn chip_custom_select_duration_shortens_the_run() {
        // WP-5: a custom `select_duration_secs` (e.g. 100 ms instead of the
        // framework 195 ms, `chip.dart:42`) completes the chip select run
        // proportionally sooner; the checkmark interval tail scales with
        // the controller instead of keeping the 195 ms fractions.
        let mut transition = Md3SelectionTransition::settled(Md3SelectionTransitionKind::Chip, 0.0);
        transition.retarget(1.0, 0.1);
        assert!(transition.advance(0.05, false));
        assert!(
            transition.progress > 0.0 && transition.progress < 1.0,
            "mid-run at half of the custom duration, got {}",
            transition.progress
        );
        assert!(transition.advance(0.05, false));
        assert_eq!(transition.progress, 1.0);

        // At the framework default the forward tail still starts at
        // 1 - 150/195 of the run (`chip.dart:1062`): 40 ms into 195 ms the
        // eased value is still exactly 0.
        let mut standard = Md3SelectionTransition::settled(Md3SelectionTransitionKind::Chip, 0.0);
        standard.retarget(1.0, super::CHIP_SELECT_SECS);
        assert!(standard.advance(0.04, false));
        assert_eq!(standard.progress, 0.0);
        assert!(standard.advance(10.0, false));
        assert_eq!(standard.progress, 1.0);
    }

    #[test]
    fn reduced_motion_snaps_both_channels() {
        let mut transition =
            Md3SelectionTransition::settled(Md3SelectionTransitionKind::Switch, 0.0);
        transition.retarget(1.0, 0.3);
        transition.retarget_press(1.0);
        assert!(transition.advance(0.001, true));
        assert_eq!(transition.progress, 1.0);
        assert_eq!(transition.press_progress, 1.0);
        assert!(!transition.advance(0.001, true));
    }
}

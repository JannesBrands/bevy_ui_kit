//! Eased selection transitions shared by the toggles.

use super::checkbox::{Md3CheckboxState, Md3CheckboxStyleProperties};
use super::chip::{CHIP_AVATAR_DP, ChipLeading, Md3ChipAvatar, Md3ChipCheckmark, Md3ChipState};
use super::common::{
    CHECKBOX_GLYPH_DP, Md3CheckboxGlyph, Md3CheckboxIndicator, Md3ToggleReactionDisc, RADIO_DOT_DP,
    checkbox_border_token_for_state, checkbox_fill_token, checkbox_glyph_scale,
    checkbox_morph_extent_dp,
};
use super::radio::{Md3RadioButtonState, Md3RadioDot, Md3RadioRing, Md3RadioStyleProperties};
use super::switch::{
    Md3SwitchState, Md3SwitchStyleProperties, Md3SwitchThumb, Md3SwitchThumbIcon, Md3SwitchTrack,
    switch_default_thumb_token, switch_disc_left, switch_icon_color_at_progress,
    switch_pressed_size, switch_thumb_icon_for_progress, switch_thumb_margin_for,
};
use crate::core::assets::Md3ButtonIcon;
use crate::core::events::Md3CheckboxValue;
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_property::resolve_state_property;
use crate::foundations::theme::Md3Theme;
use bevy::color::Alpha;
use bevy::color::{Color, Mix};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Query, Res};
use bevy::math::Vec2;
use bevy::prelude::{Text, TextColor};
use bevy::text::{FontSize, TextFont};
use bevy::time::Time;
use bevy::ui::{AlignSelf, BorderRadius, Display, JustifySelf, Node, UiRect, UiTransform, Val};
use bevy::ui::{BackgroundColor, BorderColor};
use bevy_ui_foundation::TickerGate;
use bevy_ui_foundation::motion::{EasingCurve, ReducedMotionStyle, TimedCurve};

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
fn selection_easing_curve(
    kind: Md3SelectionTransitionKind,
    reversing: bool,
    chip_select_secs: f32,
) -> EasingCurve {
    match (kind, reversing) {
        (Md3SelectionTransitionKind::Checkbox | Md3SelectionTransitionKind::Radio, true) => {
            EasingCurve::EaseOut
        }
        (Md3SelectionTransitionKind::Checkbox | Md3SelectionTransitionKind::Radio, false) => {
            EasingCurve::EaseIn
        }
        (Md3SelectionTransitionKind::Switch, true) => EasingCurve::EaseOutBack
            .try_flipped()
            .unwrap_or(EasingCurve::EaseOutBack),
        (Md3SelectionTransitionKind::Switch, false) => EasingCurve::EaseOutBack,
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
    }

    /// Snaps the rendered progress to `progress` with no animation
    /// (WP-3 switch drag-follow): the curve restarts settled at the
    /// drag position so the transition system does not fight the drag,
    /// and a later retarget continues from there.
    pub(super) const fn snap_progress(&mut self, progress: f32) {
        let progress = progress.clamp(0.0, 1.0);
        self.progress = progress;
        self.curve = TimedCurve {
            from: progress,
            to: progress,
            elapsed_secs: 0.0,
            duration_secs: 0.0,
            full_duration_secs: 0.0,
            curve: EasingCurve::Linear,
            completed: true,
        };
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
        self.press_curve = TimedCurve::new(
            self.press_curve.value(),
            target,
            SWITCH_PRESS_SECS,
            EasingCurve::FastOutSlowIn,
        );
    }

    /// Accrues the transition under a disabled `TickerMode` gate
    /// (ANIM-15): both clocks keep running against wall time while no
    /// rendered field changes, so re-opening the gate jumps to the
    /// accumulated position on the next [`Self::advance`].
    pub(super) fn accrue_muted(&mut self, dt_secs: f32, reduced_motion: bool) {
        self.curve
            .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Scale);
        if matches!(self.kind, Md3SelectionTransitionKind::Switch) {
            self.press_curve
                .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Scale);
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
        if matches!(self.kind, Md3SelectionTransitionKind::Switch)
            && (!self.press_curve.is_complete()
                || (self.press_curve.value() - self.press_progress).abs() > f32::EPSILON)
        {
            let was_in_flight = (self.press_progress - self.press_curve.to).abs() > f32::EPSILON
                || (self.press_curve.value() - self.press_progress).abs() > f32::EPSILON;
            let _ = self.press_curve.step(dt_secs, snap);
            self.press_progress = self.press_curve.value();
            changed |= was_in_flight;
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
        ),
    >,
    radio_rings: Query<'w, 's, (), With<Md3RadioRing>>,
    radio_buttons: Query<'w, 's, &'static Md3RadioButtonState>,
    radio_styles: Query<'w, 's, &'static Md3RadioStyleProperties>,
    ring_borders:
        Query<'w, 's, &'static mut BorderColor, (With<Md3RadioRing>, Without<Md3SwitchTrack>)>,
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
        (&'static mut BackgroundColor, &'static mut BorderColor),
        (
            With<Md3SwitchTrack>,
            Without<Md3SwitchThumb>,
            Without<Md3RadioDot>,
            Without<Md3ChipCheckmark>,
        ),
    >,
    track_nodes: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<Md3SwitchTrack>,
            Without<Md3SwitchThumb>,
            Without<Md3RadioDot>,
            Without<Md3ChipCheckmark>,
            Without<Md3ChipAvatar>,
            Without<Md3CheckboxIndicator>,
            Without<Md3ToggleReactionDisc>,
        ),
    >,
    reaction_discs: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<Md3ToggleReactionDisc>,
            Without<Md3SwitchThumb>,
            Without<Md3SwitchTrack>,
            Without<Md3RadioDot>,
            Without<Md3ChipCheckmark>,
            Without<Md3ChipAvatar>,
            Without<Md3CheckboxIndicator>,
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
    fonts: Query<'w, 's, &'static mut TextFont>,
    checkbox_glyphs: Query<'w, 's, (), With<Md3CheckboxGlyph>>,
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
        track_nodes,
        reaction_discs,
        thumb_backgrounds,
        switch_thumb_icons,
        fonts,
        checkbox_glyphs,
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
                let (thumb_w, thumb_h) =
                    switch_pressed_size(progress, show_icons, transition.press_progress);
                let margin = switch_thumb_margin_for(
                    progress,
                    show_icons,
                    transition.press_progress,
                    theme
                        .as_deref()
                        .is_some_and(|theme| theme.direction.is_rtl()),
                );
                // WP-3/S3 colour channel: track/thumb colours lerp with
                // progress (skipped for disabled/error/styled switches,
                // whose direct colours the spawn/apply paths own).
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
                let clamped = progress.clamp(0.0, 1.0);
                // The resolved outline width rides the style properties
                // (switch/mod.rs): a fully transparent outline takes zero
                // border width so the fill spans the whole track.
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
                    if let Ok(mut node) = reaction_discs.get_mut(child) {
                        node.left = Val::Px(switch_disc_left(margin, thumb_w));
                    }
                    if lerp_colors && let Some(scheme) = scheme.as_ref() {
                        if let Ok((mut background, mut border)) = track_colors.get_mut(child) {
                            background.0 = scheme
                                .color(SemanticToken::SurfaceContainerHighest)
                                .mix(&scheme.color(SemanticToken::Primary), clamped);
                            *border = BorderColor::all(
                                scheme
                                    .color(SemanticToken::Outline)
                                    .mix(&Color::NONE, clamped),
                            );
                        }
                        if let Ok(mut track_node) = track_nodes.get_mut(child) {
                            track_node.border = UiRect::all(Val::Px(if clamped >= 1.0 {
                                0.0
                            } else {
                                outline_width
                            }));
                        }
                        if let Ok(mut background) = thumb_backgrounds.get_mut(child) {
                            // WP-26-2: Flutter lerps the inactive/active
                            // thumb colours, each resolved with its own
                            // selected state under the same live
                            // hover/focus/press flags
                            // (`switch_defaults_m3.g.dart` thumbColor).
                            let live = interactions.get(entity).copied().unwrap_or_default();
                            let inactive = switch_default_thumb_token(
                                false,
                                Md3InteractionState {
                                    selected: false,
                                    ..live
                                },
                            );
                            let active = switch_default_thumb_token(
                                true,
                                Md3InteractionState {
                                    selected: true,
                                    ..live
                                },
                            );
                            background.0 =
                                scheme.color(inactive).mix(&scheme.color(active), clamped);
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
                    let icon_color = switch_icon_color_at_progress(scheme, progress, disabled);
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
                // WP-3/R3 colour channel: ring/dot colours lerp with
                // progress (`radio.dart:860-874`), skipped for disabled
                // or fill-styled buttons.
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
                    if let Ok(mut border) = ring_borders.get_mut(ring) {
                        *border = BorderColor::all(
                            scheme
                                .color(SemanticToken::OnSurfaceVariant)
                                .mix(&scheme.color(SemanticToken::Primary), clamped),
                        );
                    }
                    if let Ok(mut background) = dot_backgrounds.get_mut(dot) {
                        background.0 =
                            Color::NONE.mix(&scheme.color(SemanticToken::Primary), clamped);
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
                    background.0 = inactive_fill.mix(&active_fill, (t / 0.25).clamp(0.0, 1.0));
                    // `BorderSide.lerp(inactiveSide, activeSide, t)` while
                    // `t <= 0.5`, then the active side verbatim
                    // (`checkbox.dart:797-810`).
                    let inactive_border_color = scheme.color(inactive_border);
                    let active_border_color = scheme.color(active_border);
                    *border = BorderColor::all(if t <= 0.5 {
                        inactive_border_color.mix(&active_border_color, t)
                    } else {
                        active_border_color
                    });
                }
                let Ok(indicator_children) = children.get(indicator) else {
                    continue;
                };
                let Some(glyph) = indicator_children
                    .iter()
                    .copied()
                    .find(|child| checkbox_glyphs.contains(*child))
                else {
                    continue;
                };
                if let Ok(mut font) = fonts.get_mut(glyph) {
                    font.font_size =
                        FontSize::Px(CHECKBOX_GLYPH_DP * checkbox_glyph_scale(progress));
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

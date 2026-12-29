//! Flutter's radial toggle reaction disc (`ToggleablePainter.paintRadialReaction`).
//!
//! Flutter paints one translucent disc per toggleable: a reaction
//! controller (100 ms, `fastOutSlowIn`) started by the tap
//! recognizer at its 100 ms press deadline (`kPressTimeout`,
//! `gestures/constants.dart:14`), plus 50 ms hover and focus fade
//! controllers (`widgets/toggleable.dart:164-186`). The disc radius
//! is the splash radius while hovered or focused and otherwise
//! grows with the reaction (`toggleable.dart:641-650`); its colour
//! lerps inactive-pressed to active-pressed by the position, then
//! toward the hover colour by the hover fade and the focus colour
//! by the focus fade (`toggleable.dart:631-640`). This module ports
//! that paint for the checkbox, radio and switch discs (the ripple
//! effect itself is unchanged for other widgets).

use super::checkbox::{Md3CheckboxState, Md3CheckboxStyleProperties};
use super::common::{
    Md3ToggleReactionDisc, checkbox_overlay_token_for_state, radio_overlay_token_for_state,
    switch_overlay_token_for_state,
};
use super::radio::Md3RadioStyleProperties;
use super::switch::{Md3SwitchState, Md3SwitchStyleProperties, Md3SwitchThumb};
use super::transition::{Md3SelectionTransition, Md3SelectionTransitionKind};
use crate::core::events::Md3CheckboxValue;
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::state_layer::srgb_matched_color;
use crate::foundations::state_property::{Md3StateProperty, resolve_state_property};
use crate::foundations::theme::Md3Theme;
use bevy::color::Alpha as _;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Query, Res, SystemParam};
use bevy::time::Time;
use bevy::ui::{BackgroundColor, BorderRadius, Node, PositionType, UiRect, Val};
use bevy_ui_foundation::TickerGate;
use bevy_ui_foundation::motion::EasingCurve;
use bevy_ui_foundation::numeric::{lerp_srgba, move_towards};

/// Duration of the radial reaction controller (`kRadialReactionDuration`,
/// `material/constants.dart:45`, applied in `toggleable.dart:164-168`).
pub(super) const REACTION_DURATION_SECS: f32 = 0.1;

/// Duration of the hover/focus reaction fades (`_kReactionFadeDuration`,
/// `toggleable.dart:24`).
pub(super) const REACTION_FADE_SECS: f32 = 0.05;

/// Tap recognizer press deadline (`kPressTimeout`,
/// `gestures/constants.dart:14`): `onTapDown` fires at the deadline
/// (`tap.dart` `didExceedDeadline`), so the reaction starts 100 ms
/// after the pointer goes down if it is still down.
pub(super) const PRESS_DEADLINE_SECS: f32 = 0.1;

/// Moves `current` toward `target` by `step`, snapping the last
/// sub-microsecond of float accumulation onto the bound (Flutter's
/// controllers land exactly on 0.0/1.0).
fn approach(current: f32, target: f32, step: f32) -> f32 {
    let value = move_towards(current, target, step);
    if (target - value).abs() <= 1e-6 {
        target
    } else {
        value
    }
}

/// Live pointer/focus input for one reaction advance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the flags mirror Flutter's independent toggleable states (pressed/hovered/focused/disabled)"
)]
pub(super) struct ReactionInput {
    /// Primary pointer is down.
    pub(super) pressed: bool,
    /// Pointer hovers the control.
    pub(super) hovered: bool,
    /// Control owns keyboard focus.
    pub(super) focused: bool,
    /// Control is disabled (never interactive).
    pub(super) disabled: bool,
}

/// Radial reaction state of one toggle root: the raw (linear)
/// reaction/hover-fade/focus-fade controllers and the press
/// deadline gate in front of the reaction.
#[derive(Component, Debug, Clone, Copy)]
pub(in crate::components::selection) struct Md3ToggleReaction {
    /// Splash radius in dp the disc grows to (`splashRadius`).
    splash_radius_dp: f32,
    /// Raw reaction controller value 0..1 (100 ms linear clock).
    reaction_raw: f32,
    /// Raw hover-fade controller value 0..1 (50 ms).
    hover_raw: f32,
    /// Raw focus-fade controller value 0..1 (50 ms).
    focus_raw: f32,
    /// Seconds of press deadline left before `down_active`.
    press_delay_left_secs: f32,
    /// The deadline passed while still pressed (`downPosition != null`).
    down_active: bool,
    /// Pressed flag of the previous advance (press edge detect).
    was_pressed: bool,
}

impl Md3ToggleReaction {
    /// Creates a settled (dismissed) reaction for `splash_radius_dp`.
    pub(super) const fn new(splash_radius_dp: f32) -> Self {
        Self {
            splash_radius_dp,
            reaction_raw: 0.0,
            hover_raw: 0.0,
            focus_raw: 0.0,
            press_delay_left_secs: 0.0,
            down_active: false,
            was_pressed: false,
        }
    }

    /// Eased reaction value (`Curves.fastOutSlowIn` over the raw clock).
    pub(super) fn reaction_curve(&self) -> f32 {
        EasingCurve::FastOutSlowIn.ease(self.reaction_raw)
    }

    /// Eased hover-fade value.
    pub(super) fn hover_curve(&self) -> f32 {
        EasingCurve::FastOutSlowIn.ease(self.hover_raw)
    }

    /// Eased focus-fade value.
    pub(super) fn focus_curve(&self) -> f32 {
        EasingCurve::FastOutSlowIn.ease(self.focus_raw)
    }

    /// Whether every controller is dismissed (Flutter paints nothing then).
    pub(super) fn is_dismissed(&self) -> bool {
        self.reaction_raw <= 0.0 && self.hover_raw <= 0.0 && self.focus_raw <= 0.0
    }

    /// Disc radius in dp: the full splash radius while hovered or
    /// focused, otherwise the reaction-grown radius
    /// (`toggleable.dart:645-650`).
    pub(super) fn disc_radius_dp(&self, input: ReactionInput) -> f32 {
        if input.disabled {
            return 0.0;
        }
        if input.hovered || input.focused {
            self.splash_radius_dp
        } else {
            self.splash_radius_dp * self.reaction_curve()
        }
    }

    /// Advances the controllers by `dt_secs` toward the targets the
    /// live input implies. Reduced Motion snaps every controller to
    /// its target (and skips the press deadline), matching the kit's
    /// reduced-motion rule for timed motion.
    pub(super) fn advance(&mut self, dt_secs: f32, input: ReactionInput, reduced_motion: bool) {
        if input.disabled {
            self.reaction_raw = 0.0;
            self.hover_raw = 0.0;
            self.focus_raw = 0.0;
            self.press_delay_left_secs = 0.0;
            self.down_active = false;
            self.was_pressed = input.pressed;
            return;
        }
        if reduced_motion || !dt_secs.is_finite() {
            self.down_active = input.pressed;
            self.press_delay_left_secs = 0.0;
            self.was_pressed = input.pressed;
            self.reaction_raw = f32::from(self.down_active);
            self.hover_raw = f32::from(input.hovered);
            self.focus_raw = f32::from(input.focused);
            return;
        }
        if input.pressed && !self.was_pressed && !self.down_active {
            self.press_delay_left_secs = PRESS_DEADLINE_SECS;
        }
        self.was_pressed = input.pressed;
        // The reaction steps toward the down state as of frame
        // entry: on the deadline frame itself `forward()` has just
        // been called and the controller still reads 0.
        let reaction_target = if input.pressed {
            self.down_active
        } else {
            false
        };
        if !input.pressed {
            self.press_delay_left_secs = 0.0;
            self.down_active = false;
        } else if !self.down_active {
            self.press_delay_left_secs -= dt_secs;
            if self.press_delay_left_secs <= 1e-6 {
                self.press_delay_left_secs = 0.0;
                self.down_active = true;
            }
        }
        let reaction_step = dt_secs / REACTION_DURATION_SECS;
        let fade_step = dt_secs / REACTION_FADE_SECS;
        self.reaction_raw = approach(
            self.reaction_raw,
            f32::from(reaction_target),
            reaction_step.max(0.0),
        );
        self.hover_raw = approach(self.hover_raw, f32::from(input.hovered), fade_step.max(0.0));
        self.focus_raw = approach(self.focus_raw, f32::from(input.focused), fade_step.max(0.0));
    }
}

/// Overlay alpha of a resolved field colour by state precedence
/// (M3 defaults: pressed 0.10, then hovered 0.08, then focused 0.10).
const fn overlay_alpha(interaction: Md3InteractionState) -> f32 {
    if interaction.pressed {
        0.10
    } else if interaction.hovered {
        0.08
    } else if interaction.focused {
        0.10
    } else {
        0.0
    }
}

/// Resolves one reaction field colour: the themed overlay token
/// when the carried theme property resolves under `synthetic`,
/// else the control's default token; alpha by state precedence.
fn field_color(
    scheme: &Md3ColorScheme,
    theme_overlay: Option<&Md3StateProperty<SemanticToken>>,
    synthetic: Md3InteractionState,
    default_token: SemanticToken,
) -> Color {
    let token = resolve_state_property(None, theme_overlay, synthetic)
        .copied()
        .unwrap_or(default_token);
    scheme.color(token).with_alpha(overlay_alpha(synthetic))
}

/// The four painter field colours of one disc paint.
struct ReactionFieldColors {
    inactive_pressed: Color,
    active_pressed: Color,
    hover: Color,
    focus: Color,
}

/// Flutter's chained lerp (`toggleable.dart:631-640`) in sRGB.
fn reaction_paint_color(
    fields: &ReactionFieldColors,
    reaction: &Md3ToggleReaction,
    position: f32,
) -> Color {
    let pressed = lerp_srgba(fields.inactive_pressed, fields.active_pressed, position);
    let hovered = lerp_srgba(pressed, fields.hover, reaction.hover_curve());
    lerp_srgba(hovered, fields.focus, reaction.focus_curve())
}

/// Queries used by [`advance_toggle_reactions_system`].
#[derive(SystemParam)]
pub(in crate::components::selection) struct ToggleReactionQueries<'w, 's> {
    reactions: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Md3ToggleReaction,
            &'static Md3InteractionState,
            Option<&'static Md3SelectionTransition>,
            &'static Children,
        ),
    >,
    discs: Query<
        'w,
        's,
        (&'static mut Node, &'static mut BackgroundColor),
        (With<Md3ToggleReactionDisc>, Without<Md3SwitchThumb>),
    >,
    thumbs: Query<'w, 's, &'static Node, (With<Md3SwitchThumb>, Without<Md3ToggleReactionDisc>)>,
    checkbox_states: Query<
        'w,
        's,
        (
            &'static Md3CheckboxState,
            Option<&'static Md3CheckboxStyleProperties>,
        ),
    >,
    radio_styles: Query<'w, 's, &'static Md3RadioStyleProperties>,
    switch_states: Query<
        'w,
        's,
        (
            &'static Md3SwitchState,
            Option<&'static Md3SwitchStyleProperties>,
        ),
    >,
}

/// Builds the synthetic interaction for one painter field colour:
/// Flutter resolves each field against its own state set (the live
/// flags with selected/pressed/hovered/focused overridden).
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "the flags mirror Flutter's independent widget states in each resolved state set"
)]
const fn synthetic(
    live: Md3InteractionState,
    selected: bool,
    pressed: bool,
    hovered: bool,
    focused: bool,
) -> Md3InteractionState {
    Md3InteractionState {
        hovered,
        focused,
        pressed,
        selected,
        ..live
    }
}

/// Checkbox painter fields (`checkbox.dart:616-648`): the hover and
/// focus colours are overwritten with the pressed colours while the
/// pointer is down (`downPosition != null` between the deadline and
/// the release).
fn checkbox_fields(
    scheme: &Md3ColorScheme,
    state: Md3CheckboxState,
    style: Option<&Md3CheckboxStyleProperties>,
    live: Md3InteractionState,
    down_active: bool,
) -> ReactionFieldColors {
    let theme_overlay = style.and_then(|style| style.theme_overlay.as_ref());
    let error = state.error;
    let value = state.value;
    let live = Md3InteractionState { error, ..live };
    let selected = value.is_checked() || matches!(value, Md3CheckboxValue::Indeterminate);
    let inactive_pressed = field_color(
        scheme,
        theme_overlay,
        synthetic(live, false, true, live.hovered, live.focused),
        checkbox_overlay_token_for_state(
            Md3CheckboxValue::Unchecked,
            error,
            synthetic(live, false, true, live.hovered, live.focused),
        ),
    );
    let active_pressed = field_color(
        scheme,
        theme_overlay,
        synthetic(live, true, true, live.hovered, live.focused),
        checkbox_overlay_token_for_state(
            Md3CheckboxValue::Checked,
            error,
            synthetic(live, true, true, live.hovered, live.focused),
        ),
    );
    let (hover, focus) = if down_active {
        let pressed_color = if selected {
            active_pressed
        } else {
            inactive_pressed
        };
        (pressed_color, pressed_color)
    } else {
        (
            field_color(
                scheme,
                theme_overlay,
                synthetic(live, selected, false, true, live.focused),
                checkbox_overlay_token_for_state(
                    value,
                    error,
                    synthetic(live, selected, false, true, live.focused),
                ),
            ),
            field_color(
                scheme,
                theme_overlay,
                synthetic(live, selected, false, live.hovered, true),
                checkbox_overlay_token_for_state(
                    value,
                    error,
                    synthetic(live, selected, false, live.hovered, true),
                ),
            ),
        )
    };
    ReactionFieldColors {
        inactive_pressed,
        active_pressed,
        hover,
        focus,
    }
}

/// Radio painter fields (`radio.dart:670-705`): same down-position
/// overwrite of the hover/focus fields as the checkbox.
fn radio_fields(
    scheme: &Md3ColorScheme,
    theme_overlay: Option<&Md3StateProperty<SemanticToken>>,
    live: Md3InteractionState,
    down_active: bool,
) -> ReactionFieldColors {
    let inactive_pressed = field_color(
        scheme,
        theme_overlay,
        synthetic(live, false, true, live.hovered, live.focused),
        radio_overlay_token_for_state(
            false,
            synthetic(live, false, true, live.hovered, live.focused),
        ),
    );
    let active_pressed = field_color(
        scheme,
        theme_overlay,
        synthetic(live, true, true, live.hovered, live.focused),
        radio_overlay_token_for_state(
            true,
            synthetic(live, true, true, live.hovered, live.focused),
        ),
    );
    let selected = live.selected;
    let (hover, focus) = if down_active {
        let pressed_color = if selected {
            active_pressed
        } else {
            inactive_pressed
        };
        (pressed_color, pressed_color)
    } else {
        (
            field_color(
                scheme,
                theme_overlay,
                synthetic(live, selected, false, true, live.focused),
                radio_overlay_token_for_state(
                    selected,
                    synthetic(live, selected, false, true, live.focused),
                ),
            ),
            field_color(
                scheme,
                theme_overlay,
                synthetic(live, selected, false, live.hovered, true),
                radio_overlay_token_for_state(
                    selected,
                    synthetic(live, selected, false, live.hovered, true),
                ),
            ),
        )
    };
    ReactionFieldColors {
        inactive_pressed,
        active_pressed,
        hover,
        focus,
    }
}

/// Switch painter fields (`switch.dart:1004-1033`): unlike
/// checkbox/radio, the hover/focus fields are not overwritten while
/// down, and the pressed hue never swaps.
fn switch_fields(
    scheme: &Md3ColorScheme,
    theme_overlay: Option<&Md3StateProperty<SemanticToken>>,
    live: Md3InteractionState,
) -> ReactionFieldColors {
    let inactive_pressed = field_color(
        scheme,
        theme_overlay,
        synthetic(live, false, true, live.hovered, live.focused),
        switch_overlay_token_for_state(
            false,
            synthetic(live, false, true, live.hovered, live.focused),
        ),
    );
    let active_pressed = field_color(
        scheme,
        theme_overlay,
        synthetic(live, true, true, live.hovered, live.focused),
        switch_overlay_token_for_state(
            true,
            synthetic(live, true, true, live.hovered, live.focused),
        ),
    );
    let selected = live.selected;
    let hover = field_color(
        scheme,
        theme_overlay,
        synthetic(live, selected, false, true, live.focused),
        switch_overlay_token_for_state(
            selected,
            synthetic(live, selected, false, true, live.focused),
        ),
    );
    let focus = field_color(
        scheme,
        theme_overlay,
        synthetic(live, selected, false, live.hovered, true),
        switch_overlay_token_for_state(
            selected,
            synthetic(live, selected, false, live.hovered, true),
        ),
    );
    ReactionFieldColors {
        inactive_pressed,
        active_pressed,
        hover,
        focus,
    }
}

/// Advances every toggle reaction disc and repaints it at Flutter's
/// sRGB result over the scheme surface. Runs after
/// [`advance_selection_transitions_system`](super::transition::advance_selection_transitions_system)
/// so the switch disc follows the current thumb geometry. Writes
/// are guarded: a settled disc at rest keeps its exact spawn paint
/// and idle frames stay quiet.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive per-kind disc advance and paint step"
)]
pub(in crate::components::selection) fn advance_toggle_reactions_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    ticker_gate: TickerGate,
    mut queries: ToggleReactionQueries,
) {
    let dt_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);

    for (entity, mut reaction, interaction, transition, root_children) in
        queries.reactions.iter_mut()
    {
        let kind = transition.map(|t| t.kind);
        let kind_disabled = match kind {
            Some(Md3SelectionTransitionKind::Checkbox) => queries
                .checkbox_states
                .get(entity)
                .is_ok_and(|(state, _)| state.disabled),
            Some(Md3SelectionTransitionKind::Switch) => queries
                .switch_states
                .get(entity)
                .is_ok_and(|(state, _)| state.disabled),
            _ => false,
        };
        let input = ReactionInput {
            pressed: interaction.pressed,
            hovered: interaction.hovered,
            focused: interaction.focused,
            disabled: interaction.disabled || kind_disabled,
        };
        let muted = !ticker_gate.allows(entity);
        reaction.advance(dt_secs, input, reduced_motion);
        if muted {
            continue;
        }
        let Some(scheme) = scheme.as_ref() else {
            continue;
        };
        let Some(transition_kind) = kind else {
            continue;
        };
        let position =
            transition.map_or_else(|| f32::from(u8::from(interaction.selected)), |t| t.progress);
        let live = *interaction;

        let fields = match transition_kind {
            Md3SelectionTransitionKind::Checkbox => {
                let Ok((state, style)) = queries.checkbox_states.get(entity) else {
                    continue;
                };
                checkbox_fields(scheme, *state, style, live, reaction.down_active)
            }
            Md3SelectionTransitionKind::Radio => {
                let theme_overlay = queries
                    .radio_styles
                    .get(entity)
                    .ok()
                    .and_then(|style| style.theme_overlay_color.as_ref());
                radio_fields(scheme, theme_overlay, live, reaction.down_active)
            }
            Md3SelectionTransitionKind::Switch => {
                let theme_overlay = queries
                    .switch_states
                    .get(entity)
                    .ok()
                    .and_then(|(_, style)| style.and_then(|style| style.theme_overlay.as_ref()));
                switch_fields(scheme, theme_overlay, live)
            }
            Md3SelectionTransitionKind::Chip => continue,
        };

        let radius = reaction.disc_radius_dp(input);
        let dismissed = reaction.is_dismissed() || radius <= 0.0;
        let paint = if dismissed {
            Color::NONE
        } else {
            let color = reaction_paint_color(&fields, &reaction, position.clamp(0.0, 1.0));
            srgb_matched_color(color, scheme.surface, color.alpha())
        };

        for child in root_children.iter().copied() {
            let Ok((mut node, mut background)) = queries.discs.get_mut(child) else {
                continue;
            };
            let diameter = Val::Px(radius * 2.0);
            if node.width != diameter {
                node.width = diameter;
            }
            if node.height != diameter {
                node.height = diameter;
            }
            let radii = BorderRadius::all(Val::Px(radius));
            if node.border_radius != radii {
                node.border_radius = radii;
            }
            if matches!(transition_kind, Md3SelectionTransitionKind::Switch) {
                // Centre on the thumb: Flutter's origin x is the
                // thumb paint offset plus half the thumb *height*
                // (`switch.dart:1666-1669`); y is the track centre.
                let thumb = root_children
                    .iter()
                    .copied()
                    .find(|candidate| queries.thumbs.contains(*candidate));
                if let Some(thumb) = thumb
                    && let Ok(thumb_node) = queries.thumbs.get(thumb)
                {
                    let margin_left = match thumb_node.margin.left {
                        Val::Px(px) => px,
                        _ => 0.0,
                    };
                    let thumb_h = match thumb_node.height {
                        Val::Px(px) => px,
                        _ => 24.0,
                    };
                    let left = margin_left + thumb_h / 2.0 - radius;
                    let left_val = Val::Px(left);
                    if node.left != left_val {
                        node.left = left_val;
                    }
                }
                let top_margin = Val::Px(-radius);
                if node.margin.top != top_margin {
                    node.margin.top = top_margin;
                }
                node.position_type = PositionType::Absolute;
            } else {
                let neg = Val::Px(-radius);
                if node.margin != UiRect::all(neg) {
                    node.margin = UiRect::all(neg);
                }
            }
            if background.0 != paint {
                background.0 = paint;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Md3ToggleReaction, PRESS_DEADLINE_SECS, REACTION_DURATION_SECS, REACTION_FADE_SECS,
        ReactionFieldColors, ReactionInput, overlay_alpha, reaction_paint_color,
    };
    use crate::core::interaction::Md3InteractionState;
    use bevy::color::{Alpha as _, Color};
    use bevy_ui_foundation::motion::EasingCurve;

    const fn input(pressed: bool, hovered: bool, focused: bool) -> ReactionInput {
        ReactionInput {
            pressed,
            hovered,
            focused,
            disabled: false,
        }
    }

    #[test]
    fn press_reaction_starts_only_at_the_deadline() {
        // `onTapDown` fires at the 100 ms deadline: held for exactly
        // 100 ms the reaction is still dismissed (`tap.dart`).
        let mut reaction = Md3ToggleReaction::new(20.0);
        for _ in 0..10 {
            reaction.advance(0.01, input(true, false, false), false);
        }
        assert_eq!(reaction.reaction_raw, 0.0);
        assert!(reaction.down_active);
        assert!(reaction.is_dismissed());
        // 50 ms into the reaction the raw clock is halfway.
        for _ in 0..5 {
            reaction.advance(0.01, input(true, false, false), false);
        }
        assert!((reaction.reaction_raw - 0.5).abs() < 1e-6);
        assert!((reaction.reaction_curve() - EasingCurve::FastOutSlowIn.ease(0.5)).abs() < 1e-6);
        assert!(
            reaction
                .disc_radius_dp(input(true, false, false))
                .mul_add(-1.0, 20.0 * EasingCurve::FastOutSlowIn.ease(0.5))
                .abs()
                < 1e-4,
            "radius follows fastOutSlowIn"
        );
    }

    #[test]
    fn quick_tap_before_the_deadline_never_starts() {
        // Released at 60 ms: at the up the arena accepts, tapDown and
        // tapUp fire together; the reaction value stays 0.
        let mut reaction = Md3ToggleReaction::new(20.0);
        for _ in 0..6 {
            reaction.advance(0.01, input(true, false, false), false);
        }
        reaction.advance(0.01, input(false, false, false), false);
        for _ in 0..20 {
            reaction.advance(0.01, input(false, false, false), false);
        }
        assert_eq!(reaction.reaction_raw, 0.0);
        assert!(!reaction.down_active);
        assert!(reaction.is_dismissed());
        assert_eq!(reaction.disc_radius_dp(input(false, false, false)), 0.0);
    }

    #[test]
    fn touch_press_without_hover_grows_only_after_deadline() {
        // No hover: radius comes from the reaction alone.
        let mut reaction = Md3ToggleReaction::new(20.0);
        for _ in 0..10 {
            reaction.advance(0.01, input(true, false, false), false);
        }
        assert_eq!(reaction.disc_radius_dp(input(true, false, false)), 0.0);
        for _ in 0..10 {
            reaction.advance(0.01, input(true, false, false), false);
        }
        assert_eq!(reaction.disc_radius_dp(input(true, false, false)), 20.0);
    }

    #[test]
    fn hover_and_focus_give_full_radius_and_fade_over_50ms() {
        let mut reaction = Md3ToggleReaction::new(20.0);
        // Hovered: full radius immediately, fade completes in 50 ms.
        reaction.advance(0.01, input(false, true, false), false);
        assert_eq!(reaction.disc_radius_dp(input(false, true, false)), 20.0);
        assert!((reaction.hover_raw - 0.2).abs() < 1e-6);
        for _ in 0..4 {
            reaction.advance(0.01, input(false, true, false), false);
        }
        assert_eq!(reaction.hover_raw, 1.0);
        // Leaving hover fades back out over 50 ms.
        for _ in 0..5 {
            reaction.advance(0.01, input(false, false, false), false);
        }
        assert_eq!(reaction.hover_raw, 0.0);
        assert!(reaction.is_dismissed());
        // Focus behaves the same on its own fade clock.
        for _ in 0..5 {
            reaction.advance(0.01, input(false, false, true), false);
        }
        assert_eq!(reaction.focus_raw, 1.0);
        assert_eq!(reaction.disc_radius_dp(input(false, false, true)), 20.0);
    }

    #[test]
    fn keyboard_activation_never_starts_the_reaction() {
        // ActivateIntent toggles without any pointer press: the
        // reaction target stays 0 no matter how long passes.
        let mut reaction = Md3ToggleReaction::new(20.0);
        for _ in 0..50 {
            reaction.advance(0.01, input(false, false, true), false);
        }
        assert_eq!(reaction.reaction_raw, 0.0);
        assert!(!reaction.down_active);
        // The focus fade still paints the focus disc.
        assert!(!reaction.is_dismissed());
    }

    #[test]
    fn disabled_controls_stay_dismissed() {
        let mut reaction = Md3ToggleReaction::new(20.0);
        let disabled = ReactionInput {
            pressed: true,
            hovered: true,
            focused: true,
            disabled: true,
        };
        for _ in 0..50 {
            reaction.advance(0.01, disabled, false);
        }
        assert!(reaction.is_dismissed());
        assert_eq!(reaction.disc_radius_dp(disabled), 0.0);
    }

    #[test]
    fn reduced_motion_snaps_controllers_and_deadline() {
        let mut reaction = Md3ToggleReaction::new(20.0);
        reaction.advance(0.001, input(true, true, false), true);
        assert_eq!(reaction.reaction_raw, 1.0);
        assert_eq!(reaction.hover_raw, 1.0);
        assert!(reaction.down_active);
        reaction.advance(0.001, input(false, false, false), true);
        assert!(reaction.is_dismissed());
    }

    #[test]
    fn overlay_alpha_follows_state_precedence() {
        // M3 defaults: pressed 0.10 wins over hovered 0.08 over focused 0.10.
        let base = Md3InteractionState::new();
        assert_eq!(overlay_alpha(base), 0.0);
        assert_eq!(
            overlay_alpha(Md3InteractionState {
                hovered: true,
                ..base
            }),
            0.08
        );
        assert_eq!(
            overlay_alpha(Md3InteractionState {
                focused: true,
                hovered: true,
                ..base
            }),
            0.08
        );
        assert_eq!(
            overlay_alpha(Md3InteractionState {
                pressed: true,
                hovered: true,
                ..base
            }),
            0.10
        );
    }

    #[test]
    fn paint_color_chains_pressed_hover_focus_lerps() {
        // `lerp(lerp(lerp(inactive, active, position), hover, hoverFade),
        // focus, focusFade)` (`toggleable.dart:631-640`).
        let fields = ReactionFieldColors {
            inactive_pressed: Color::srgb(0.0, 0.0, 0.0).with_alpha(0.10),
            active_pressed: Color::srgb(1.0, 1.0, 1.0).with_alpha(0.10),
            hover: Color::srgb(1.0, 0.0, 0.0).with_alpha(0.08),
            focus: Color::srgb(0.0, 0.0, 1.0).with_alpha(0.10),
        };
        let mut reaction = Md3ToggleReaction::new(20.0);
        // Position halfway, no fades: halfway between the pressed colours.
        let mid = reaction_paint_color(&fields, &reaction, 0.5);
        let mid_srgb = mid.to_srgba();
        assert!((mid_srgb.red - 0.5).abs() < 1e-6 && (mid_srgb.alpha - 0.10).abs() < 1e-6);
        // Hover fade full: the hover colour replaces the pressed mix.
        reaction.hover_raw = 1.0;
        let hovered = reaction_paint_color(&fields, &reaction, 0.5).to_srgba();
        assert!((hovered.red - 1.0).abs() < 1e-6 && (hovered.alpha - 0.08).abs() < 1e-6);
        // Focus fade full on top: the focus colour wins.
        reaction.focus_raw = 1.0;
        let focused = reaction_paint_color(&fields, &reaction, 0.5).to_srgba();
        assert!((focused.blue - 1.0).abs() < 1e-6 && (focused.alpha - 0.10).abs() < 1e-6);
    }

    #[test]
    fn constants_match_flutter_durations() {
        assert_eq!(REACTION_DURATION_SECS.to_bits(), 0.1f32.to_bits());
        assert_eq!(REACTION_FADE_SECS.to_bits(), 0.05f32.to_bits());
        assert_eq!(PRESS_DEADLINE_SECS.to_bits(), 0.1f32.to_bits());
    }
}

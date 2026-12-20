//! Status indicators: badges, progress, and loading.

use crate::{f32_to_usize, usize_to_f32};
use std::f32::consts::TAU;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::picking::Pickable;
use bevy::prelude::Visibility;
use bevy::ui::{BackgroundColor, BorderRadius, Node, PositionType, Val};

use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};

use super::constants::{WAVE_DOT_DIAMETER_DP, WAVE_HEAD_DOT_DIAMETER_DP, WAVE_WAVELENGTH_DP};
use super::loading_geometry::{CIRCULAR_WAVE_DOT_COUNT, CIRCULAR_WAVE_LOBES};
use super::progress_nodes::{
    Md3ProgressCircularWaveDot, Md3ProgressEndStopNode, Md3ProgressWaveDot,
};
use super::progress_painters::ensure_progress_runtime;
use super::progress_state::Md3ProgressState;

/// Vertical offset of a wavy-track sample in device-independent pixels.
///
/// Implements the Expressive travelling wave
/// `y = amplitude * sin(x / wavelength * τ + phase * τ)`, matching the
/// Flutter gallery painter's
/// `angle = (t * width / wavelength + wavePhase) * τ`
/// (`communication.dart:692`). At `phase == 0` — the determinate reference
/// frame — the sign is invisible and the track is the static sine. The dot
/// centre sits at `center_dp + offset`; callers that only need the offset use
/// this helper directly (the frame system and the gallery's spawn path share
/// it).
#[must_use]
pub fn linear_wave_y_dp(x_dp: f32, amplitude_dp: f32, wavelength_dp: f32, wave_phase: f32) -> f32 {
    let wavelength = if wavelength_dp.is_finite() && wavelength_dp > 0.0 {
        wavelength_dp
    } else {
        WAVE_WAVELENGTH_DP
    };
    let amplitude = if amplitude_dp.is_finite() {
        amplitude_dp
    } else {
        0.0
    };
    amplitude * wave_phase.mul_add(TAU, (x_dp / wavelength) * TAU).sin()
}

/// Spawns the sampled sine-dot children of a linear wavy track.
///
/// The dots carry [`Md3ProgressWaveDot`]; a lazily registered frame system
/// re-evaluates [`linear_wave_y_dp`] and the active/inactive paint from the
/// owning [`Md3ProgressState`] every frame. Determinate indicators paint the
/// static reference wave at phase zero, clipped at their value. Indeterminate
/// indicators derive both the wave phase (over `WAVE_DURATION_SECS`) and
/// the fill sweep (over `WAVE_INDETERMINATE_FILL_DURATION_SECS` inside
/// each wave cycle) from the same controller phase, so the active portion
/// grows, wraps and repeats instead of standing at full width. Under Reduced
/// Motion
/// [`Md3ProgressState::advance`] freezes `wave_phase` at zero and the
/// indeterminate fill stays unclipped (every dot active), which leaves the
/// same dots as a static reference wave.
///
/// Active dots paint the indicator colour and inactive dots the track colour,
/// mirroring [`Md3ProgressState::indicator_paint_color`] and
/// [`Md3ProgressState::track_paint_color`]; the inactive region keeps painting
/// the same sine in the track colour. An indicator with its end stop enabled
/// also gets the thicker head dot ([`WAVE_HEAD_DOT_DIAMETER_DP`]) centred on
/// the sine path at the current fill value, following the value as it changes.
pub fn spawn_linear_wave_dots(
    commands: &mut Commands,
    track: Entity,
    theme: &Md3Theme,
    state: &Md3ProgressState,
    width_dp: f32,
    height_dp: f32,
    wavelength_dp: f32,
    dot_dp: f32,
    dot_count: usize,
) {
    ensure_progress_runtime(commands);
    let scheme = theme.color_scheme();
    let amplitude = state.wave_amplitude_dp();
    let center = height_dp * 0.5;
    let phase = state.effective_wave_phase();
    let fill = state.wave_fill_fraction(theme.reduced_motion);
    let active_color = state.indicator_paint_color(&scheme);
    let active_token = state.indicator_paint_token();
    let inactive_color = state.track_paint_color(&scheme);
    let count = dot_count.max(2);

    for index in 0..count {
        let t = usize_to_f32(index) / usize_to_f32(count - 1);
        let x = width_dp * t;
        let y = center + linear_wave_y_dp(x, amplitude, wavelength_dp, phase);
        let active = fill.is_none_or(|value| t <= value);
        let (color, token, bind_theme) = if active {
            (active_color, active_token, state.color_override.is_none())
        } else {
            (
                inactive_color,
                SemanticToken::SecondaryContainer,
                state.track_color_override.is_none(),
            )
        };
        let mut dot_entity = commands.spawn((
            Md3ProgressWaveDot {
                x_dp: x,
                center_dp: center,
                dot_dp,
                wavelength_dp,
                track_width_dp: width_dp,
                is_head_dot: false,
            },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(dot_dp.mul_add(-0.5, x)),
                top: Val::Px(dot_dp.mul_add(-0.5, y)),
                width: Val::Px(dot_dp),
                height: Val::Px(dot_dp),
                border_radius: BorderRadius::all(Val::Px(dot_dp * 0.5)),
                ..Node::default()
            },
            BackgroundColor(color),
            Pickable::IGNORE,
            ChildOf(track),
        ));
        // An explicit override must not carry a theme binding: the theme
        // sync would overwrite the custom colour every frame. The wave
        // painter still rewrites the background from the state each frame.
        if bind_theme {
            dot_entity.insert(ThemeBackgroundColor::new(token));
        }
    }

    let Some(stop) = state.end_stop() else {
        return;
    };
    // Flutter paints the head dot at the current fill: the fixed value when
    // determinate, the sweeping fill when indeterminate, and the trailing
    // edge for the unclipped Reduced Motion reference frame.
    let value = fill.unwrap_or(1.0);
    let diameter = stop
        .diameter_dp
        .max(dot_dp + 1.0)
        .max(WAVE_HEAD_DOT_DIAMETER_DP);
    let x = width_dp * value.clamp(0.0, 1.0);
    let y = center + linear_wave_y_dp(x, amplitude, wavelength_dp, phase);
    let mut head_dot = commands.spawn((
        Md3ProgressWaveDot {
            x_dp: x,
            center_dp: center,
            dot_dp: diameter,
            wavelength_dp,
            track_width_dp: width_dp,
            is_head_dot: true,
        },
        stop,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(f32::mul_add(diameter, -0.5, x)),
            top: Val::Px(f32::mul_add(diameter, -0.5, y)),
            width: Val::Px(diameter),
            height: Val::Px(diameter),
            border_radius: BorderRadius::all(Val::Px(diameter * 0.5)),
            ..Node::default()
        },
        BackgroundColor(state.stop_paint_color(&scheme)),
        Visibility::Visible,
        Pickable::IGNORE,
        ChildOf(track),
    ));
    if state.stop_color_override.is_none() {
        head_dot.insert(ThemeBackgroundColor::new(state.stop_paint_token()));
    }
}

/// Returns the centreline radius a wavy circular dot paints at math angle `theta`.
///
/// `theta` is the standard math angle (`-π/2` at the top, increasing
/// clockwise in screen space because `y` grows downwards). The radius is the
/// shared wave formula `base + amplitude * sin(5θ + phase * τ)` used by the
/// spawn path, the frame painter, and the stop dot, so the stop dot always
/// sits exactly on the wavy path.
#[must_use]
pub fn circular_wave_radius_dp(
    base_radius_dp: f32,
    amplitude_dp: f32,
    theta: f32,
    phase: f32,
) -> f32 {
    amplitude_dp.mul_add(
        phase.mul_add(TAU, CIRCULAR_WAVE_LOBES * theta).sin(),
        base_radius_dp,
    )
}

/// Spawns the scalloped dot children of a wavy circular ring.
///
/// Dots paint the indicator colour while active and the track colour while
/// inactive, mirroring the gallery reference ring: determinate rings clip at
/// their value, indeterminate rings sweep the active portion with
/// [`Md3ProgressState::wave_fill_fraction`] while the scallop itself travels
/// with the effective wave phase. A determinate indicator with its end stop
/// enabled also gets a stop dot placed with the same
/// [`circular_wave_radius_dp`] formula at the stop angle. The `PostUpdate`
/// painter (`sync_circular_wave_dots_system`) owns the dots from spawn on.
pub fn spawn_circular_wave_dots(
    commands: &mut Commands,
    ring: Entity,
    theme: &Md3Theme,
    state: &Md3ProgressState,
) {
    ensure_progress_runtime(commands);
    let scheme = theme.color_scheme();
    // Honour a `with_size`/`with_stroke_width` diameter here as well as in
    // the flat ring spawn, so the scallop tracks the painted ring box: the
    // centre includes the circular track padding and the base radius is the
    // stroke-align-aware centreline radius.
    let size_dp = state.effective_size_dp();
    let base_radius = state.effective_centreline_radius_dp();
    let center = size_dp.mul_add(0.5, state.effective_circular_track_padding_dp());
    let amplitude = state.wave_amplitude_dp();
    let phase = if theme.reduced_motion {
        0.0
    } else {
        state.effective_wave_phase()
    };
    let fill = state.wave_fill_fraction(theme.reduced_motion);
    let active_color = state.indicator_paint_color(&scheme);
    let inactive_color = state.track_paint_color(&scheme);

    for index in 0..CIRCULAR_WAVE_DOT_COUNT {
        let fraction = usize_to_f32(index) / usize_to_f32(CIRCULAR_WAVE_DOT_COUNT);
        let theta = TAU.mul_add(fraction, -std::f32::consts::FRAC_PI_2);
        let radius = circular_wave_radius_dp(base_radius, amplitude, theta, phase);
        let x = radius.mul_add(theta.cos(), center);
        let y = radius.mul_add(theta.sin(), center);
        let active_count = fill.map_or(CIRCULAR_WAVE_DOT_COUNT, |value| {
            f32_to_usize((value.clamp(0.0, 1.0) * usize_to_f32(CIRCULAR_WAVE_DOT_COUNT)).ceil())
        });
        let active = index < active_count;
        let (color, token, bind_theme) = if active {
            (
                active_color,
                state.indicator_paint_token(),
                state.color_override.is_none(),
            )
        } else {
            (
                inactive_color,
                Md3ProgressState::track_token(),
                state.track_color_override.is_none(),
            )
        };
        let mut dot = commands.spawn((
            Md3ProgressCircularWaveDot {
                index,
                dot_dp: WAVE_DOT_DIAMETER_DP,
                is_stop_dot: false,
            },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(WAVE_DOT_DIAMETER_DP.mul_add(-0.5, x)),
                top: Val::Px(WAVE_DOT_DIAMETER_DP.mul_add(-0.5, y)),
                width: Val::Px(WAVE_DOT_DIAMETER_DP),
                height: Val::Px(WAVE_DOT_DIAMETER_DP),
                border_radius: BorderRadius::all(Val::Px(WAVE_DOT_DIAMETER_DP * 0.5)),
                ..Node::default()
            },
            BackgroundColor(color),
            Pickable::IGNORE,
            ChildOf(ring),
        ));
        if bind_theme {
            dot.insert(ThemeBackgroundColor::new(token));
        }
    }

    let (Some(value), Some(stop)) = (state.value(), state.end_stop()) else {
        return;
    };
    let diameter = stop.diameter_dp;
    let theta = TAU.mul_add(value.clamp(0.0, 1.0), -std::f32::consts::FRAC_PI_2);
    let radius = circular_wave_radius_dp(base_radius, amplitude, theta, phase);
    let x = radius.mul_add(theta.cos(), center);
    let y = radius.mul_add(theta.sin(), center);
    let mut stop_dot = commands.spawn((
        Md3ProgressCircularWaveDot {
            index: CIRCULAR_WAVE_DOT_COUNT,
            dot_dp: diameter,
            is_stop_dot: true,
        },
        Md3ProgressEndStopNode,
        stop,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(f32::mul_add(diameter, -0.5, x)),
            top: Val::Px(f32::mul_add(diameter, -0.5, y)),
            width: Val::Px(diameter),
            height: Val::Px(diameter),
            border_radius: BorderRadius::all(Val::Px(diameter * 0.5)),
            ..Node::default()
        },
        BackgroundColor(state.stop_paint_color(&scheme)),
        Visibility::Visible,
        Pickable::IGNORE,
        ChildOf(ring),
    ));
    if state.stop_color_override.is_none() {
        stop_dot.insert(ThemeBackgroundColor::new(state.stop_paint_token()));
    }
}

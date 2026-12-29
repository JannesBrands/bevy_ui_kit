//! Status indicators: badges, progress, and loading.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use crate::{f32_to_usize, usize_to_f32};
use std::f32::consts::TAU;

use bevy::app::PostUpdate;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::ecs::world::World;
use bevy::prelude::Visibility;
use bevy::ui::{BackgroundColor, ComputedNode, Node, UiRect, UiSystems, UiTransform, Val};
use bevy_ui_foundation::numeric::{fraction_or, positive_or};

use crate::foundations::theme::{Md3SchemeCache, Md3Theme, ThemeBackgroundColor, resolve_scheme};

use super::loading::sync_loading_paint_system;
use super::progress_nodes::{
    CIRCULAR_PROGRESS_SEGMENTS, Md3ProgressArcTick, Md3ProgressCircularWaveDot,
    Md3ProgressRingNode, Md3ProgressWaveDot, apply_arc_tick_geometry, arc_cap_extension_radians,
    arc_tick_geometry_for_interval, circular_reduced_motion_arc,
};
use super::progress_state::Md3ProgressState;
use super::wave::{circular_wave_radius_dp, linear_wave_y_dp};
use super::wave_geometry::CIRCULAR_WAVE_DOT_COUNT;

/// Marker resource that makes the progress-runtime registration idempotent.
///
/// [`Md3CommunicationPlugin`](super::super::Md3CommunicationPlugin) inserts it when
/// it registers the `PostUpdate` painters directly in `build`; the deferred
/// fallback below then becomes a no-op. Headless hosts that never add the
/// plugin still get the painters through the deferred fallback.
#[derive(Resource, Debug, Default)]
pub(crate) struct Md3ProgressRuntimeRegistered;

/// Queues the one-time registration of the animated progress frame systems.
///
/// Safe no-op whenever the plugin already registered the painters (the
/// queued closure sees [`Md3ProgressRuntimeRegistered`] and returns); still
/// works as a fallback for headless tests without the plugin.
pub(super) fn ensure_progress_runtime(commands: &mut Commands) {
    commands.queue(register_progress_runtime);
}

/// Registers the wavy-dot and indeterminate-arc systems once per world.
///
/// The systems run in [`PostUpdate`] before `bevy_ui` layout so the rewritten
/// dot positions and arc ticks reach the frame that advances the phase in
/// `Update`. Registration is deferred because adding to the currently running
/// `Update` schedule would be discarded by Bevy.
fn register_progress_runtime(world: &mut World) {
    if world.contains_resource::<Md3ProgressRuntimeRegistered>() {
        return;
    }
    // Only mark the runtime as registered once the `PostUpdate` schedule
    // accepted the systems. `try_schedule_scope` fails while that schedule is
    // already running (or does not exist yet); claiming success anyway would
    // lose the indeterminate-ring painter for the rest of the app's life and
    // leave every indeterminate ring invisible. A later spawn retries.
    match world.try_schedule_scope(PostUpdate, |_world, schedule| {
        schedule.add_systems(
            (
                sync_progress_wave_nodes_system,
                sync_circular_wave_dots_system,
                animate_indeterminate_rings_system,
                sync_loading_paint_system,
            )
                .chain()
                .before(UiSystems::Layout),
        );
    }) {
        Ok(()) => world.insert_resource(Md3ProgressRuntimeRegistered),
        // Same warn pattern as the action/FAB lazy fallbacks: a silently
        // swallowed failure would freeze every indeterminate ring.
        Err(error) => bevy::log::warn!(
            "bevy_ui_material: failed to register progress painters in PostUpdate: {error}"
        ),
    }
}

/// Rewrites every wavy dot from its owning [`Md3ProgressState`].
///
/// Determinate states sample the wave at the frozen effective phase zero and
/// clip the active paint at their value, so neither the dot positions nor
/// their colours move between frames.
///
/// Indeterminate states advance both the wave phase and the sweeping fill, so
/// regular dots travel vertically and switch between the active and track
/// paints as the fill boundary crosses them, while the head dot also follows
/// the fill horizontally.
///
/// Reduced Motion (read from the theme, like the ring system below) keeps the
/// effective phase at zero and leaves the indeterminate fill unclipped.
/// Without a theme the positions still sync and only the paint stays at its
/// spawn colours.
pub(crate) fn sync_progress_wave_nodes_system(
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    mut dots: Query<(
        &ChildOf,
        &mut Md3ProgressWaveDot,
        &mut Node,
        &mut BackgroundColor,
        Option<&mut ThemeBackgroundColor>,
    )>,
    states: Query<&Md3ProgressState>,
    computed: Query<&ComputedNode>,
) {
    let reduced_motion = theme.as_ref().is_some_and(|theme| theme.reduced_motion);
    // Resolved lazily through the shared cache on the first painted dot:
    // an empty query never generates the 43-role scheme.
    let mut scheme_cell = None;
    for (child, mut dot, mut node, mut background, token) in &mut dots {
        let Ok(state) = states.get(child.parent()) else {
            continue;
        };
        // A `Md3ProgressIndicator::spawn` wavy track is `100 %` wide, so the
        // dots sampled at the nominal width are rescaled to the track's
        // computed layout width (previous frame's layout, before this
        // frame's re-layout). Tracks spawned at an explicit pixel width
        // (gallery/tests) have matching nominal/computed widths and are
        // unaffected; a missing or zero computed width keeps the nominal.
        //
        // Scheduling note (deliberately unchanged): this painter runs in
        // `PostUpdate` before [`UiSystems::Layout`] (both registration
        // sites), and `ComputedNode` only updates during that layout pass,
        // so any pre-layout read is previous-frame by construction. Moving
        // only this width-dependent computation to `UiSystems::PostLayout`
        // would read the current width but write the dot `Node` positions
        // after layout has already consumed them: the positions would take
        // effect one frame late, lagging the wave phase (advanced in
        // `Update`) while the width arrives a frame early — no fresher
        // frame overall. Caching the width in a PostLayout sync system
        // would return exactly the value `ComputedNode` still holds here
        // next frame. Keeping the pre-layout read applies the (one-frame
        // stale) width to the current phase in the same layout pass.
        let effective_width = computed
            .get(child.parent())
            .map_or(dot.track_width_dp, |node| {
                let width = node.size().x * node.inverse_scale_factor();
                positive_or(width, dot.track_width_dp)
            });
        let scale = if dot.track_width_dp > 0.0 {
            effective_width / dot.track_width_dp
        } else {
            1.0
        };
        let phase = state.effective_wave_phase();
        let fill = state.wave_fill_fraction(reduced_motion);
        let x = if dot.is_head_dot {
            let x = dot.track_width_dp * fill.unwrap_or(1.0).clamp(0.0, 1.0);
            dot.x_dp = x;
            x * scale
        } else {
            dot.x_dp * scale
        };
        let amplitude = state.wave_amplitude_dp();
        let y = dot.center_dp + linear_wave_y_dp(x, amplitude, dot.wavelength_dp, phase);
        let top = Val::Px(f32::mul_add(dot.dot_dp, -0.5, y));
        if node.top != top {
            node.top = top;
        }
        let left = Val::Px(f32::mul_add(dot.dot_dp, -0.5, x));
        if node.left != left {
            node.left = left;
        }
        if let Some(theme) = theme.as_ref() {
            let scheme = scheme_cell
                .get_or_insert_with(|| resolve_scheme(theme, scheme_cache.as_deref_mut()));
            let active = dot.is_head_dot || fill.is_none_or(|value| x <= effective_width * value);
            let (next_color, next_token) = if dot.is_head_dot {
                (state.stop_paint_color(scheme), state.stop_paint_token())
            } else if active {
                (
                    state.indicator_paint_color(scheme),
                    state.indicator_paint_token(),
                )
            } else {
                (state.track_paint_color(scheme), state.track_paint_token())
            };
            if background.0 != next_color {
                background.0 = next_color;
            }
            if let Some(mut token) = token
                && token.0 != next_token
            {
                token.0 = next_token;
            }
        }
    }
}

/// Repaints every wavy circular dot from its owning [`Md3ProgressState`].
///
/// Positions recompute through [`circular_wave_radius_dp`] at the effective
/// wave phase (zero when determinate or under Reduced Motion), so the stop dot
/// stays on the wavy path as the scallop travels.
///
/// Regular dots clip at the wave fill fraction and switch between the
/// indicator and track paints; the stop dot always paints the stop colour.
/// Without a theme only the positions sync.
pub(crate) fn sync_circular_wave_dots_system(
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    mut dots: Query<(
        &ChildOf,
        &Md3ProgressCircularWaveDot,
        &mut Node,
        &mut BackgroundColor,
        Option<&mut ThemeBackgroundColor>,
    )>,
    states: Query<&Md3ProgressState>,
) {
    let reduced_motion = theme.as_ref().is_some_and(|theme| theme.reduced_motion);
    // Resolved lazily through the shared cache on the first painted dot:
    // an empty query never generates the 43-role scheme.
    let mut scheme_cell = None;
    for (child, dot, mut node, mut background, token) in &mut dots {
        let Ok(state) = states.get(child.parent()) else {
            continue;
        };
        // Follow a `with_size`/`with_stroke_width` ring like the spawn path:
        // the centre includes the circular track padding and the base
        // radius is the stroke-align-aware centreline radius.
        let size_dp = state.effective_size_dp();
        let base_radius = state.effective_centreline_radius_dp();
        let center = size_dp.mul_add(0.5, state.effective_circular_track_padding_dp());
        let fill = state.wave_fill_fraction(reduced_motion);
        let fraction = if dot.is_stop_dot {
            state.value().or(fill).unwrap_or(1.0).clamp(0.0, 1.0)
        } else {
            usize_to_f32(dot.index) / usize_to_f32(CIRCULAR_WAVE_DOT_COUNT)
        };
        let theta = TAU.mul_add(fraction, -std::f32::consts::FRAC_PI_2);
        let phase = if reduced_motion {
            0.0
        } else {
            state.effective_wave_phase()
        };
        let radius = circular_wave_radius_dp(base_radius, state.wave_amplitude_dp(), theta, phase);
        let x = radius.mul_add(theta.cos(), center);
        let y = radius.mul_add(theta.sin(), center);
        let left = Val::Px(f32::mul_add(dot.dot_dp, -0.5, x));
        if node.left != left {
            node.left = left;
        }
        let top = Val::Px(f32::mul_add(dot.dot_dp, -0.5, y));
        if node.top != top {
            node.top = top;
        }
        if let Some(theme) = theme.as_ref() {
            let scheme = scheme_cell
                .get_or_insert_with(|| resolve_scheme(theme, scheme_cache.as_deref_mut()));
            let active_count = fill.map_or(CIRCULAR_WAVE_DOT_COUNT, |value| {
                f32_to_usize((value.clamp(0.0, 1.0) * usize_to_f32(CIRCULAR_WAVE_DOT_COUNT)).ceil())
            });
            let (next_color, next_token) = if dot.is_stop_dot {
                (state.stop_paint_color(scheme), state.stop_paint_token())
            } else if dot.index < active_count {
                (
                    state.indicator_paint_color(scheme),
                    state.indicator_paint_token(),
                )
            } else {
                (state.track_paint_color(scheme), state.track_paint_token())
            };
            if background.0 != next_color {
                background.0 = next_color;
            }
            if let Some(mut token) = token
                && token.0 != next_token
            {
                token.0 = next_token;
            }
        }
    }
}

/// Paints Flutter's head/tail sweep and rotation on indeterminate rings.
///
/// `bevy_ui` cannot stroke an arbitrary arc, so the ring drops its rounded
/// border quarters and paints [`Md3ProgressArcTick`] children instead. The
/// start/sweep pair comes from [`Md3ProgressState::circular_indeterminate_arc`];
/// under Reduced Motion the ring shows the static left-open reference arc of
/// [`circular_reduced_motion_arc`]. Every tick is trimmed to its intersection
/// with the cap-extended interval ([`arc_cap_extension_radians`]: Flutter's
/// indeterminate square cap, `progress_indicator.dart:754-757`), so head and
/// tail land on the exact angles instead of snapping to tick centres.
pub(crate) fn animate_indeterminate_rings_system(
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    mut rings: Query<(&Md3ProgressState, &mut Node), With<Md3ProgressRingNode>>,
    mut ticks: Query<
        (
            &ChildOf,
            &Md3ProgressArcTick,
            &mut Visibility,
            &mut BackgroundColor,
            &mut Node,
            &mut UiTransform,
        ),
        bevy::ecs::query::Without<Md3ProgressRingNode>,
    >,
    states: Query<&Md3ProgressState>,
) {
    let reduced_motion = theme.as_ref().is_some_and(|theme| theme.reduced_motion);
    // Resolved lazily through the shared cache on the first painted tick:
    // an empty query never generates the 43-role scheme.
    let mut scheme_cell = None;
    let zero_border = UiRect::all(Val::Px(0.0));

    for (state, mut node) in &mut rings {
        // `sync_progress_ring_nodes_system` still writes the quarter-border
        // approximation for indeterminate rings; clear it again before layout.
        if state.is_indeterminate() && node.border != zero_border {
            node.border = zero_border;
        }
    }

    for (child, tick, mut visibility, mut background, mut node, mut transform) in &mut ticks {
        let Ok(state) = states.get(child.parent()) else {
            continue;
        };
        if !state.is_indeterminate() {
            // Determinate ticks are driven by `sync_progress_ring_nodes_system`.
            continue;
        }
        let (start, sweep) = if reduced_motion {
            circular_reduced_motion_arc()
        } else {
            state.circular_indeterminate_arc()
        };
        let radius = state.effective_centreline_radius_dp();
        let stroke = state.effective_stroke_width_dp();
        let cap = arc_cap_extension_radians(radius, stroke, true);
        let centre = bevy::math::Vec2::splat(
            state
                .effective_size_dp()
                .mul_add(0.5, state.effective_circular_track_padding_dp()),
        );
        let geometry = arc_tick_geometry_for_interval(
            tick.index,
            CIRCULAR_PROGRESS_SEGMENTS,
            start - cap,
            start + sweep + cap,
            centre,
            radius,
            stroke,
        );
        let next_visibility = if geometry.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next_visibility {
            *visibility = next_visibility;
        }
        if let Some(geometry) = &geometry {
            apply_arc_tick_geometry(&mut node, &mut transform, geometry);
        }
        if let Some(theme) = theme.as_ref() {
            let scheme = scheme_cell
                .get_or_insert_with(|| resolve_scheme(theme, scheme_cache.as_deref_mut()));
            let next = state.indicator_paint_color(scheme);
            if background.0 != next {
                background.0 = next;
            }
        }
    }
}

/// Mirrors a linear fill segment for right-to-left layout.
///
/// Flutter's linear painter resolves the text direction when it places the
/// fill (`progress_indicator.dart:223-227`): an RTL segment that spans
/// `start..end` in logical coordinates paints at `1 - end..1 - start`, i.e.
/// `left = 100 - left - width` in percentages. LTR segments pass through
/// unchanged. Both the spawn path and the runtime fill painter apply this.
#[must_use]
pub(crate) const fn mirror_progress_segment(left: f32, width: f32, rtl: bool) -> (f32, f32) {
    if rtl {
        (100.0 - left - width, width)
    } else {
        (left, width)
    }
}

/// Returns the `(left, width)` percentages of one linear fill bar.
///
/// Determinate indicators paint a single bar from the leading edge to the
/// value. Indeterminate indicators paint two staggered bars whose endpoints
/// follow the four Material curves from
/// `progress_indicator.dart:187-208` over a `1800 ms` cycle.
pub(crate) fn progress_fill_segment(state: &Md3ProgressState, bar: u8) -> (f32, f32) {
    if let Some(value) = state.value() {
        if bar == 0 {
            return (0.0, value * 100.0);
        }
        return (0.0, 0.0);
    }

    let t = state.phase.clamp(0.0, 1.0);
    let (start, end) = if bar == 0 {
        (line1_tail(t), line1_head(t))
    } else {
        (line2_tail(t), line2_head(t))
    };
    if end <= start {
        return (start * 100.0, 0.0);
    }
    (start * 100.0, (end - start) * 100.0)
}

/// Returns one logical linear track segment as
/// `(start, end, start_gap_dp, end_gap_dp)` fractions/`dp`.
///
/// Determinate segment `0` spans `value..1` and starts after the ramped track
/// gap (`progress_indicator.dart:267-273`).
///
/// Indeterminate segments flank the two staggered bars in paint order
/// (`progress_indicator.dart:299-348`): segment `0` runs from the first head to
/// the trailing edge, segment `1` from the second head to the first tail,
/// segment `2` from the leading edge to the second tail.
///
/// Each gapped edge carries the ramped gap of its neighbouring endpoint, as
/// Flutter's `getEffectiveTrackGapFraction` adjustments do
/// (`progress_indicator.dart:300-347`). Segments outside the painted count
/// return a zero-width span at the leading edge.
pub(crate) fn linear_track_segment(state: &Md3ProgressState, segment: u8) -> (f32, f32, f32, f32) {
    if let Some(value) = state.value() {
        if segment == 0 {
            return (value, 1.0, state.effective_track_gap_dp_at(value), 0.0);
        }
        return (0.0, 0.0, 0.0, 0.0);
    }
    let t = state.phase.clamp(0.0, 1.0);
    let first_head = line1_head(t);
    let first_tail = line1_tail(t);
    let second_head = line2_head(t);
    let second_tail = line2_tail(t);
    match segment {
        0 => (
            first_head,
            1.0,
            state.effective_track_gap_dp_at(first_head),
            0.0,
        ),
        1 => (
            second_head,
            first_tail,
            state.effective_track_gap_dp_at(second_head),
            state.effective_track_gap_dp_at(1.0 - first_tail),
        ),
        2 => (
            0.0,
            second_tail,
            0.0,
            state.effective_track_gap_dp_at(1.0 - second_tail),
        ),
        _ => (0.0, 0.0, 0.0, 0.0),
    }
}

/// Returns the `Node` insets and margins painting linear track segment
/// `segment` of `state`.
///
/// The segment stretches between percentage insets mirroring Flutter's
/// logical `start..end` span (mirrored for RTL like the fill bars, via
/// [`mirror_progress_segment`]'s `1 - end..1 - start` rule).
///
/// The ramped track gaps ride as pixel margins on the gapped edges, which
/// represents the `dp` gap exactly without needing the laid-out track width
/// the way Flutter's `trackGapFraction` does (`progress_indicator.dart:262`).
/// Used by both the spawn path and the runtime fill painter.
pub(crate) fn linear_track_segment_insets(
    state: &Md3ProgressState,
    segment: u8,
    rtl: bool,
) -> (Val, Val, UiRect) {
    let (start, end, start_gap, end_gap) = linear_track_segment(state, segment);
    let start = fraction_or(start, 0.0).clamp(0.0, 1.0);
    let end = fraction_or(end, 0.0).clamp(0.0, 1.0).max(start);
    let (left_fraction, right_fraction, left_gap, right_gap) = if rtl {
        (1.0 - end, 1.0 - start, end_gap, start_gap)
    } else {
        (start, 1.0 - end, start_gap, end_gap)
    };
    (
        Val::Percent(left_fraction * 100.0),
        Val::Percent(right_fraction * 100.0),
        UiRect::new(
            Val::Px(left_gap.max(0.0)),
            Val::Px(right_gap.max(0.0)),
            Val::Px(0.0),
            Val::Px(0.0),
        ),
    )
}

/// First indeterminate line head (`line1Head`, 0..750 ms, cubic(0.2, 0, 0.8, 1)).
fn line1_head(t: f32) -> f32 {
    interval_curve(t, 0.0, 750.0 / 1800.0, 0.2, 0.0, 0.8, 1.0)
}

/// First indeterminate line tail (`line1Tail`, 333..1083 ms, cubic(0.4, 0, 1, 1)).
fn line1_tail(t: f32) -> f32 {
    interval_curve(t, 333.0 / 1800.0, 1083.0 / 1800.0, 0.4, 0.0, 1.0, 1.0)
}

/// Second indeterminate line head (`line2Head`, 1000..1567 ms, cubic(0, 0, 0.65, 1)).
fn line2_head(t: f32) -> f32 {
    interval_curve(t, 1000.0 / 1800.0, 1567.0 / 1800.0, 0.0, 0.0, 0.65, 1.0)
}

/// Second indeterminate line tail (`line2Tail`, 1267..1800 ms, cubic(0.1, 0, 0.45, 1)).
fn line2_tail(t: f32) -> f32 {
    interval_curve(t, 1267.0 / 1800.0, 1.0, 0.1, 0.0, 0.45, 1.0)
}

/// Applies a cubic-bezier `Interval` curve to the normalized cycle time.
fn interval_curve(t: f32, begin: f32, end: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    if t <= begin {
        return 0.0;
    }
    if t >= end {
        return 1.0;
    }
    bevy_ui_foundation::numeric::cubic_bezier_ease(x1, y1, x2, y2, (t - begin) / (end - begin))
}

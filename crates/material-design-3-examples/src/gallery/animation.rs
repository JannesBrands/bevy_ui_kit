//! Animation and live-binding systems for the primitive catalog demos.

use super::*;

// ---------------------------------------------------------------------------
// Animation and live bindings
// ---------------------------------------------------------------------------

/// Copies the theme's primary and tertiary colours into `DemoPalette`
/// whenever the theme changes.
pub(crate) fn refresh_demo_palette(theme: Res<Md3Theme>, mut palette: ResMut<DemoPalette>) {
    if !theme.is_changed() {
        return;
    }
    let scheme = theme.color_scheme();
    if palette.primary != scheme.primary {
        palette.primary = scheme.primary;
    }
    if palette.tertiary != scheme.tertiary {
        palette.tertiary = scheme.tertiary;
    }
}

/// Drives the motion demo: alternates the animated box and opacity between
/// expanded and collapsed phases, counts pulses, and updates the label and
/// elapsed time. Reduced motion freezes the phase and zeroes the durations.
pub(crate) fn animate_motion_demo(
    time: Res<Time>,
    theme: Res<Md3Theme>,
    palette: Res<DemoPalette>,
    mut phase: Local<f32>,
    mut was_expanded: Local<bool>,
    mut boxes: Query<&mut AnimatedBoxState, With<DemoAnimatedBox>>,
    mut fades: Query<&mut AnimatedOpacityState, With<DemoAnimatedOpacity>>,
    mut labels: Query<&mut Text, With<DemoMotionLabel>>,
    mut demo: ResMut<MotionDemo>,
) {
    let reduced_motion = theme.reduced_motion;
    let delta = time.delta_secs().max(0.0);
    if reduced_motion {
        *phase = 0.0;
        if demo.pulses != 0 {
            demo.pulses = 0;
        }
    } else {
        let cycle = PULSE_HALF_SECS * 2.0;
        *phase = (*phase + delta) % cycle;
    }
    let expanded = !reduced_motion && *phase < PULSE_HALF_SECS;
    let flipped = expanded != *was_expanded;

    // Timed transitions are started only on the phase flip — never retargeted
    // per frame. This mirrors Flutter's repeating 1.8 s controller driving an
    // `AnimatedContainer(duration: 650 ms, curve: Curves.easeOutBack)` plus an
    // `AnimatedOpacity(duration: 650 ms)` (linear, the Flutter default).
    // Reduced Motion collapses both durations to zero, matching Flutter's
    // `Duration.zero` under `disableAnimations`.
    if flipped {
        let duration = if reduced_motion {
            0.0
        } else {
            MOTION_TRANSITION_SECS
        };
        let (target_size, target_color) = if expanded {
            (72.0, palette.tertiary)
        } else {
            (56.0, palette.primary)
        };
        for mut state in &mut boxes {
            state.set_timed_size(target_size, target_size, duration, EasingCurve::EaseOutBack);
            state.set_timed_bg(target_color, duration, EasingCurve::EaseOutBack);
        }
        let target_opacity = if expanded { 1.0 } else { 0.35 };
        for mut state in &mut fades {
            state.set_timed(target_opacity, duration, EasingCurve::Linear);
        }
    }

    if expanded && !*was_expanded {
        let pulses = demo.pulses.saturating_add(1);
        demo.pulses = pulses;
    }
    *was_expanded = expanded;

    let label = if expanded { "expand" } else { "collapse" };
    for mut text in &mut labels {
        if text.0 != label {
            text.0 = label.to_string();
        }
    }

    let elapsed = if reduced_motion {
        0
    } else {
        time.elapsed_secs().max(0.0) as u32
    };
    if demo.elapsed_secs != elapsed {
        demo.elapsed_secs = elapsed;
    }
}

/// Mirrors the materialized row count of the demo virtual list into
/// `VirtualDemoStats`.
pub(crate) fn track_virtual_list_stats(
    lists: Query<&VirtualListState, With<DemoVirtualList>>,
    mut stats: ResMut<VirtualDemoStats>,
) {
    let materialized = lists
        .iter()
        .next()
        .map_or(0, |state| state.materialized.len());
    if stats.materialized != materialized {
        stats.materialized = materialized;
    }
}

/// Rotates the gallery-owned loading orb: the indeterminate wavy circular
/// ring, whose dots are hand-spawned by the communication section.
///
/// One turn takes [`WAVY_CIRCULAR_TURN_SECS`] (1400 ms), mirroring the
/// Flutter gallery's `_WavyCircularProgress` controller.
pub(crate) fn animate_loading_orbs(
    time: Res<Time>,
    theme: Res<Md3Theme>,
    mut orbs: Query<&mut UiTransform, With<LoadingOrb>>,
) {
    let angle = if theme.reduced_motion {
        0.0
    } else {
        time.elapsed_secs() * (std::f32::consts::TAU / WAVY_CIRCULAR_TURN_SECS)
    };
    for mut transform in &mut orbs {
        transform.rotation = Rot2::radians(angle);
    }
}

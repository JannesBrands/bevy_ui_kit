//! Tweens, curves, springs, motion config, and transform-composition samples FND-M24..FND-M28.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent};
use bevy_ui_foundation::EasingCurve;
use bevy_ui_foundation::motion::Tolerance;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    AnimatedBoxState, AnimatedTransformState, AnimationControllerState, AnimationValue,
    GestureActivated, MotionDriver, ReducedMotionStyle, ScaleTransition, TweenSequence,
    TweenSequenceItem, UiMotionConfig,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Builds the Flutter-style sequence used by the tween sample.
///
/// The weights are 50% ramp from 0 to 1, 20% hold at 1, then 30% ramp back to 0.
fn flutter_sequence() -> TweenSequence<f32> {
    TweenSequence::<f32>::new(vec![
        TweenSequenceItem::new(Tween::new(0.0, 1.0), 50.0),
        TweenSequenceItem::constant(1.0, 20.0),
        TweenSequenceItem::new(Tween::new(1.0, 0.0), 30.0),
    ])
}

/// Steps a progress value through `Tween`, `TweenSequence` and a flipped sequence.
///
/// Each sample is shown on a bar whose width follows the sequence value.
pub(super) fn tweens_tween_sequence(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Tweens & TweenSequence",
        "Step a linear progress value through Tween, TweenSequence and FlippedTweenSequence evaluators.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Stateless tween evaluation");
    let preview = stage(cx, card, 540.0, 190.0);
    let widget = AnimatedBox::new(0.35)
        .curve(EasingCurve::Linear)
        .size_px(60.0, 38.0)
        .rounded(19.0)
        .bg(ACCENT)
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(
        cx,
        card,
        "t=0.00 · Tween(0→1, easeIn)=0.00 · sequence=0.00 · flipped=0.00 · width=60 px",
    );
    cx.commands.entity(card).insert(Step(0));
    on_complete(
        cx,
        widget,
        label,
        "Bar reached sampled width · press Step t +0.25 for the next sample",
    );

    let step_btn = button(cx, controls, "Step t +0.25");
    cx.commands.entity(step_btn).observe(
        move |_: On<GestureActivated>,
              mut steps: Query<&mut Step>,
              mut boxes: Query<&mut AnimatedBoxState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut step) = steps.get_mut(card) else {
                return;
            };
            step.0 = (step.0 + 1) % 5;
            let t = step.0 as f32 * 0.25;
            let sequence = flutter_sequence();
            let sequence_value = sequence.transform(t);
            let flipped_value = flutter_sequence().flipped().transform(t);
            let tween_value = Tween::new(0.0_f32, 1.0_f32).evaluate(EasingCurve::EaseIn, t);
            let width = 60.0 + sequence_value * 240.0;
            if let Ok(mut state) = boxes.get_mut(widget) {
                state.set_target_size(width, 38.0);
            }
            set_text(
                &mut texts,
                label,
                format!(
                    "t={t:.2} · Tween(0→1, easeIn)={tween_value:.2} · sequence={sequence_value:.2} · flipped={flipped_value:.2} · width={width:.0} px"
                ),
            );
        },
    );
    caption(
        cx,
        card,
        "Sequence weights: 0→1 over 50%, hold 1 over 20%, 1→0 over 30%; the bar animates to each sampled width.",
    );
}

/// Returns the seven named easing curves cycled by the curve sample.
fn demo_curves() -> [(&'static str, EasingCurve); 7] {
    [
        ("Linear", EasingCurve::Linear),
        ("EaseIn", EasingCurve::EaseIn),
        ("EaseOut", EasingCurve::EaseOut),
        ("EaseInOut", EasingCurve::EaseInOut),
        ("EaseOutBack", EasingCurve::EaseOutBack),
        ("BounceOut", EasingCurve::BounceOut),
        ("ElasticOut(0.4)", EasingCurve::elastic_out(0.4)),
    ]
}

/// Formats a curve's name, sampled ease values and target scale for the label.
fn curve_summary(name: &str, curve: EasingCurve, scale: f32) -> String {
    format!(
        "{name} · ease(0.25)={:.2} · ease(0.50)={:.2} · ease(0.75)={:.2} · scale target {scale:.2}",
        curve.ease(0.25),
        curve.ease(0.50),
        curve.ease(0.75),
    )
}

/// Cycles standard and bounce/elastic curves on an `AnimatedScale`.
///
/// A controller-bound `CurvedAnimation` handle is shown too, but stays static
/// because its controller is never started and no host stepper is registered.
pub(super) fn easing_curve_curved_animation(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "EasingCurve & CurvedAnimation",
        "Cycle standard and bounce/elastic curves, and compare them with a controller-bound CurvedAnimation handle. That handle is static in this sample: its controller is never started and no host stepper is registered, so the green tile stays at its initial 0.80 scale (batch 13, FND-M25).",
    );
    let card = panel(cx, page, 780.0);
    heading(cx, card, "Curve easing + curved handle");
    let preview = stage(cx, card, 580.0, 210.0);
    let row = Row::new()
        .spacing(28.0)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .wrap_row()
        .spawn_into(cx.commands, Some(preview));
    let controller = cx.commands.spawn(AnimationControllerState::new(1.0)).id();
    let curved_handle = cx
        .commands
        .spawn(AnimationValue::curved(
            0.8_f32,
            1.25_f32,
            controller,
            EasingCurve::EaseOut,
            Some(EasingCurve::EaseIn),
        ))
        .id();
    let curved_node = Container::new()
        .size_px(145.0, 88.0)
        .rounded(14.0)
        .bg(ACCENT3)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("CurvedAnimation\n(static · 0.80)")
                .size(12.0)
                .color(ON_ACCENT),
        )
        .spawn_into(cx.commands, Some(row));
    cx.commands
        .entity(curved_node)
        .insert((ScaleTransition::new(curved_handle), UiTransform::default()));
    let widget = AnimatedScale::new(1.0, 0.8)
        .curve(EasingCurve::EaseInOut)
        .size_px(145.0, 88.0)
        .rounded(14.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("AnimatedScale").size(12.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(row));
    let controls = wrap_row(cx, card);
    let curves = demo_curves();
    let label = status(
        cx,
        card,
        format!(
            "{} · curved handle static at 0.80",
            curve_summary(curves[3].0, curves[3].1, 1.0)
        ),
    );
    cx.commands.entity(card).insert((Step(3), Toggle(false)));
    on_complete(cx, widget, label, "Curve scale transition complete");

    let next_btn = button(cx, controls, "Next curve + toggle scale");
    cx.commands.entity(next_btn).observe(
        move |_: On<GestureActivated>,
              mut steps: Query<&mut Step>,
              mut toggles: Query<&mut Toggle>,
              mut transforms: Query<&mut AnimatedTransformState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut step) = steps.get_mut(card) else {
                return;
            };
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            let curves = demo_curves();
            step.0 = (step.0 + 1) % curves.len();
            toggle.0 = !toggle.0;
            let (name, curve) = curves[step.0];
            let scale = if toggle.0 { 1.25 } else { 0.85 };
            if let Ok(mut state) = transforms.get_mut(widget) {
                state.set_driver(MotionDriver::timed(0.8, curve));
                state.set_target_scale(scale);
            }
            set_text(&mut texts, label, curve_summary(name, curve, scale));
        },
    );
    let toggle_btn = button(cx, controls, "Toggle scale on current curve");
    cx.commands.entity(toggle_btn).observe(
        move |_: On<GestureActivated>,
              mut steps: Query<&mut Step>,
              mut toggles: Query<&mut Toggle>,
              mut transforms: Query<&mut AnimatedTransformState>,
              mut texts: Query<&mut Text>| {
            let Ok(step) = steps.get_mut(card) else {
                return;
            };
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            let curves = demo_curves();
            let (name, curve) = curves[step.0 % curves.len()];
            toggle.0 = !toggle.0;
            let scale = if toggle.0 { 1.25 } else { 0.85 };
            if let Ok(mut state) = transforms.get_mut(widget) {
                state.set_driver(MotionDriver::timed(0.8, curve));
                state.set_target_scale(scale);
            }
            set_text(&mut texts, label, curve_summary(name, curve, scale));
        },
    );
    caption(
        cx,
        card,
        "The curved handle feeds ScaleTransition; smooth host-synced playback requires register_animation_value_system::<f32>. Without a stepper it stays at its initial 0.80 scale, as labelled.",
    );
}

/// Returns one of three springs, cycling by index, with a display name.
///
/// The variants are underdamped (ratio 0.35), critically damped (1.0) and
/// overdamped (1.8).
fn demo_spring(index: usize) -> (SpringDescription, &'static str) {
    match index % 3 {
        0 => (
            SpringDescription::with_damping_ratio(1.0, 300.0, 0.35),
            "Underdamped · ratio 0.35",
        ),
        1 => (
            SpringDescription::with_damping_ratio(1.0, 300.0, 1.0),
            "Critically damped · ratio 1.0",
        ),
        _ => (
            SpringDescription::with_damping_ratio(1.0, 300.0, 1.8),
            "Overdamped · ratio 1.8",
        ),
    }
}

/// Sample index for the `SpringSimulation` probe button.
#[derive(Component, Clone, Copy, Default)]
struct Probe(usize);

/// Retargets a spring-driven box across damping ratios.
///
/// The probe button also samples `SpringSimulation` at fixed times using an
/// explicit `Tolerance`.
pub(super) fn springs_simulations(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Springs & Simulations",
        "Retarget a spring-driven box across damping ratios and probe SpringSimulation with an explicit Tolerance.",
    );
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Spring driver + simulation probe");
    let preview = stage(cx, card, 540.0, 230.0);
    let (initial_desc, initial_name) = demo_spring(0);
    let widget = AnimatedBox::new_spring(initial_desc)
        .size_px(110.0, 110.0)
        .rounded(20.0)
        .bg(ACCENT3)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Spring").size(14.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(preview));
    let controls = wrap_row(cx, card);
    let label = status(
        cx,
        card,
        format!(
            "{initial_name} · duration {:.2} s · bounce {:.2} · target collapsed 110×110",
            initial_desc.duration_secs(),
            initial_desc.bounce(),
        ),
    );
    cx.commands
        .entity(card)
        .insert((Step(0), Toggle(false), Probe(0)));
    on_complete(cx, widget, label, "Spring box settled");

    let toggle_btn = button(cx, controls, "Toggle target");
    cx.commands.entity(toggle_btn).observe(
        move |_: On<GestureActivated>,
              mut toggles: Query<&mut Toggle>,
              mut steps: Query<&mut Step>,
              mut boxes: Query<&mut AnimatedBoxState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            let Ok(step) = steps.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let (desc, name) = demo_spring(step.0);
            let (width, height) = if toggle.0 {
                (230.0, 150.0)
            } else {
                (110.0, 110.0)
            };
            if let Ok(mut state) = boxes.get_mut(widget) {
                state.set_driver(MotionDriver::spring(desc));
                state.set_target_size(width, height);
                state.set_target_radius(if toggle.0 { 42.0 } else { 20.0 });
            }
            set_text(
                &mut texts,
                label,
                format!(
                    "{name} · duration {:.2} s · bounce {:.2} · target {width:.0}×{height:.0}",
                    desc.duration_secs(),
                    desc.bounce(),
                ),
            );
        },
    );
    let spring_btn = button(cx, controls, "Next spring type");
    cx.commands.entity(spring_btn).observe(
        move |_: On<GestureActivated>,
              mut steps: Query<&mut Step>,
              mut toggles: Query<&mut Toggle>,
              mut boxes: Query<&mut AnimatedBoxState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut step) = steps.get_mut(card) else {
                return;
            };
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            step.0 = (step.0 + 1) % 3;
            toggle.0 = !toggle.0;
            let (desc, name) = demo_spring(step.0);
            let (width, height) = if toggle.0 {
                (230.0, 150.0)
            } else {
                (110.0, 110.0)
            };
            if let Ok(mut state) = boxes.get_mut(widget) {
                state.set_driver(MotionDriver::spring(desc));
                state.set_target_size(width, height);
                state.set_target_radius(if toggle.0 { 42.0 } else { 20.0 });
            }
            set_text(
                &mut texts,
                label,
                format!(
                    "{name} · duration {:.2} s · bounce {:.2} · target {width:.0}×{height:.0}",
                    desc.duration_secs(),
                    desc.bounce(),
                ),
            );
        },
    );
    let probe_btn = button(cx, controls, "Probe SpringSimulation");
    cx.commands.entity(probe_btn).observe(
        move |_: On<GestureActivated>,
              mut steps: Query<&mut Step>,
              mut probes: Query<&mut Probe>,
              mut texts: Query<&mut Text>| {
            let Ok(step) = steps.get_mut(card) else {
                return;
            };
            let Ok(mut probe) = probes.get_mut(card) else {
                return;
            };
            let samples = [0.05_f32, 0.10, 0.20, 0.40, 0.80];
            // Show the current sample, then advance (batch 13,
            // FND-M26): incrementing first skipped t=0.05 on the
            // first click.
            let t = samples[probe.0 % samples.len()];
            probe.0 = (probe.0 + 1) % samples.len();
            let (desc, _) = demo_spring(step.0);
            let simulation = SpringSimulation::new(desc, 0.0, 1.0, 0.0)
                .with_tolerance(Tolerance::new(0.001, 0.01));
            set_text(
                &mut texts,
                label,
                format!(
                    "SpringSimulation t={t:.2} · x={:.3} · dx={:.3} · done={} · Tolerance(0.001, 0.01)",
                    simulation.position_at(t),
                    simulation.velocity_at(t),
                    simulation.is_done_at(t),
                ),
            );
        },
    );
    caption(
        cx,
        card,
        "MotionDriver::spring shapes the box springs; SpringSimulation exposes position, velocity and tolerance checks.",
    );
}

/// Cycles normal, reduced-scale and reduced-snap motion modes.
///
/// Timed and spring boxes are retargeted so their response under
/// `UiMotionConfig` can be compared.
pub(super) fn ui_motion_config_reduced_motion(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "UiMotionConfig & ReducedMotion",
        "Toggle reduced motion (Scale or Snap) and retarget timed and spring boxes to compare their response.",
    );
    let initial_reduced = cx.env.reduced_motion;
    cx.commands
        .insert_resource(UiMotionConfig::new(initial_reduced));
    let card = panel(cx, page, 760.0);
    heading(cx, card, "Shared reduced-motion resource");
    let preview = stage(cx, card, 560.0, 230.0);
    let row = Row::new()
        .spacing(32.0)
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .wrap_row()
        .spawn_into(cx.commands, Some(preview));
    let timed_box = AnimatedBox::new(0.8)
        .curve(EasingCurve::EaseInOutCubic)
        .size_px(110.0, 70.0)
        .rounded(16.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Timed").size(13.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(row));
    let spring_box =
        AnimatedBox::new_spring(SpringDescription::with_damping_ratio(1.0, 300.0, 0.35))
            .size_px(110.0, 70.0)
            .rounded(16.0)
            .bg(ACCENT2)
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center)
            .child(UiText::new("Spring").size(13.0).color(ON_ACCENT))
            .spawn_into(cx.commands, Some(row));
    let controls = wrap_row(cx, card);
    let initial_mode = if initial_reduced { 1 } else { 0 };
    let initial_text = match initial_mode {
        0 => "Normal motion · timed 0.8 s · spring bounces",
        1 => "Reduced motion · Scale (time ×0.05) · springs snap",
        _ => "Reduced motion · Snap · timed and spring jump instantly",
    };
    let label = status(cx, card, initial_text);
    cx.commands
        .entity(card)
        .insert((Step(initial_mode), Toggle(false)));
    on_complete(cx, timed_box, label, "Timed transition complete");

    let retarget_btn = button(cx, controls, "Retarget timed + spring");
    cx.commands.entity(retarget_btn).observe(
        move |_: On<GestureActivated>,
              mut toggles: Query<&mut Toggle>,
              mut boxes: Query<&mut AnimatedBoxState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut toggle) = toggles.get_mut(card) else {
                return;
            };
            toggle.0 = !toggle.0;
            let big = toggle.0;
            let (width, height, radius) = if big {
                (185.0, 110.0, 30.0)
            } else {
                (110.0, 70.0, 16.0)
            };
            for entity in [timed_box, spring_box] {
                if let Ok(mut state) = boxes.get_mut(entity) {
                    state.set_target_size(width, height);
                    state.set_target_radius(radius);
                }
            }
            set_text(
                &mut texts,
                label,
                format!("Target {width:.0}×{height:.0} · retargeting timed and spring boxes"),
            );
        },
    );
    let mode_btn = button(cx, controls, "Cycle motion mode");
    cx.commands.entity(mode_btn).observe(
        move |_: On<GestureActivated>,
              mut steps: Query<&mut Step>,
              mut motion: ResMut<UiMotionConfig>,
              mut texts: Query<&mut Text>| {
            let Ok(mut step) = steps.get_mut(card) else {
                return;
            };
            step.0 = (step.0 + 1) % 3;
            let message = match step.0 {
                0 => {
                    motion.set_reduced_motion(false);
                    "Normal motion · timed 0.8 s · spring bounces"
                }
                1 => {
                    motion.set_reduced_motion(true);
                    motion.set_reduced_motion_style(ReducedMotionStyle::Scale);
                    "Reduced motion · Scale (time ×0.05) · springs snap"
                }
                _ => {
                    motion.set_reduced_motion(true);
                    motion.set_reduced_motion_style(ReducedMotionStyle::Snap);
                    "Reduced motion · Snap · timed and spring jump instantly"
                }
            };
            set_text(&mut texts, label, message);
        },
    );
    caption(
        cx,
        card,
        "UiMotionConfig is shared by every motion step system; scale mode runs timed curves 20× faster while springs snap.",
    );
}

/// Pairs `AnimatedTransformState` with `AnimatedBoxState` on one entity.
///
/// Scale, rotation and offset are interpolated together as a single group.
pub(super) fn animated_transform_state(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "AnimatedTransformState & Transform Interpolation",
        "Co-locate AnimatedTransformState with AnimatedBoxState and interpolate scale, rotation and slide as one group.",
    );
    let card = panel(cx, page, 740.0);
    heading(cx, card, "Transform state on an AnimatedBox");
    let preview = stage(cx, card, 540.0, 230.0);
    let widget = AnimatedBox::new(0.5)
        .curve(EasingCurve::EaseInOutCubic)
        .size_px(150.0, 86.0)
        .rounded(18.0)
        .bg(ACCENT4)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(UiText::new("Transform").size(14.0).color(ON_ACCENT))
        .spawn_into(cx.commands, Some(preview));
    let mut transform_state = AnimatedTransformState::default();
    transform_state.set_target_scale(1.0);
    transform_state.set_target_turns(0.0);
    transform_state.set_target_offset(Vec2::ZERO);
    transform_state.set_driver(MotionDriver::timed(0.6, EasingCurve::EaseInOutCubic));
    cx.commands
        .entity(widget)
        .insert((transform_state, UiTransform::default()));
    let controls = wrap_row(cx, card);
    let label = status(
        cx,
        card,
        "Identity · scale 1.00 · turns 0.00 · offset (0, 0)",
    );
    cx.commands.entity(card).insert(Step(0));
    on_complete(
        cx,
        widget,
        label,
        "Transform group settled (scale + turns + offset)",
    );

    let pose_btn = button(cx, controls, "Cycle pose");
    cx.commands.entity(pose_btn).observe(
        move |_: On<GestureActivated>,
              mut steps: Query<&mut Step>,
              mut states: Query<&mut AnimatedTransformState>,
              mut texts: Query<&mut Text>| {
            let Ok(mut step) = steps.get_mut(card) else {
                return;
            };
            step.0 = (step.0 + 1) % 3;
            let (scale, turns, offset, summary) = match step.0 {
                0 => (
                    1.0,
                    0.0,
                    Vec2::ZERO,
                    "Identity · scale 1.00 · turns 0.00 · offset (0, 0)",
                ),
                1 => (
                    1.25,
                    0.25,
                    Vec2::new(0.15, 0.0),
                    "Scale 1.25 · turns 0.25 (90°) · offset (+0.15, 0)",
                ),
                _ => (
                    0.85,
                    0.5,
                    Vec2::new(-0.18, 0.08),
                    "Scale 0.85 · turns 0.50 (180°) · offset (-0.18, +0.08)",
                ),
            };
            if let Ok(mut state) = states.get_mut(widget) {
                state.set_target_scale(scale);
                state.set_target_turns(turns);
                state.set_target_offset(offset);
            }
            set_text(&mut texts, label, summary);
        },
    );
    caption(
        cx,
        card,
        "AnimatedBoxState writes Node/colour while AnimatedTransformState writes UiTransform; both step systems share the entity.",
    );
}

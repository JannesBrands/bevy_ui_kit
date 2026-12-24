//! Phase translation: converts a scenario `PhasePlan` into the replay
//! micro-op queue, plus the callback/semantic event recording helpers used
//! by the observers and trackers.

use std::collections::VecDeque;
use std::path::Path;

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKeyCode};
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use serde_json::{Value, json};

use bevy_ui_material::components::actions::SegmentedButton;
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::interaction::Md3InteractionState;

use bevy_ui_cupertino::components::containment::CupertinoActionSheetRoot;
use bevy_ui_cupertino::components::feedback::CupertinoScrollbarThumb;

use material_design_3_examples::gallery::*;

use crate::replay::{CallbackLog, MicroOp, ReplayState, TargetHit};
use crate::scenario::Action;
use crate::scenario::PhasePlan;
use crate::target::MarkerQueries;
use crate::target_entity::{is_coords_target, point_pair, resolve_target};

/// Translates one scenario phase into its replay micro-op queue.
///
/// Resolves the phase target (falling back to coordinates or the window
/// centre only when allowed) and returns the built ops together with the
/// resolved target hit, if any.
pub(crate) fn build_phase_ops(
    phase: &PhasePlan,
    default_target: Option<&Value>,
    frames_dir: &Path,
    window_size: Vec2,
    texts: &Query<(Entity, &Text, &UiGlobalTransform, &ComputedNode)>,
    a11y: &Query<(Entity, &Md3A11yMeta, &UiGlobalTransform)>,
    segments: &Query<(Entity, &UiGlobalTransform, &ComputedNode), With<SegmentedButton>>,
    keys: &Query<(Entity, &ParityKey)>,
    scrollbars: &Query<(Entity, &UiGlobalTransform, &ComputedNode), With<CupertinoScrollbarThumb>>,
    action_sheets: &Query<
        (Entity, &UiGlobalTransform, &ComputedNode),
        With<CupertinoActionSheetRoot>,
    >,
    markers: &MarkerQueries<'_, '_>,
    nodes: &Query<(&UiGlobalTransform, &ComputedNode)>,
    parents: &Query<&ChildOf>,
    interactions: &Query<&Md3InteractionState>,
) -> (VecDeque<MicroOp>, Option<TargetHit>) {
    let target_spec = phase.target.as_ref().or(default_target);
    let hit = target_spec.and_then(|target| {
        resolve_target(
            target,
            window_size,
            texts,
            a11y,
            segments,
            keys,
            scrollbars,
            action_sheets,
            markers,
            nodes,
            parents,
            interactions,
        )
    });
    let fallback = TargetHit {
        entity: Entity::PLACEHOLDER,
        center: window_size * 0.5,
        size: Vec2::new(80.0, 48.0),
    };
    // Keep the unresolved case distinguishable: when the phase names a
    // target that cannot be resolved yet (hidden subtree, layout not
    // settled), the caller retries on a later frame instead of aiming
    // at the fallback centre. The centre fallback may only stand in for a
    // target-less phase or an explicit coordinates target; an unresolved
    // key/text/type target builds no ops and is reported (and skipped)
    // as an error by the caller, never clicked at the centre.
    let resolved = hit.clone();
    let allow_center_fallback = target_spec.is_none_or(is_coords_target);
    if resolved.is_none() && !allow_center_fallback {
        return (VecDeque::new(), None);
    }
    let hit = hit.unwrap_or(fallback);
    let center = hit.center;
    let size = hit.size;
    // Fractional `anchor` inside the target rect (Flutter
    // `_phasePoint`): the pointer point for hover/click/wheel phases
    // and the drag start when no explicit `start` is given. `center`
    // stays the rect centre for `target_fraction` drag maths.
    let point = phase
        .anchor
        .as_ref()
        .and_then(|anchor| anchor_point(anchor, center, size))
        .unwrap_or(center);
    let phase_path = frames_dir.join(format!("bevy_{}.png", phase.slug));
    let pressed_path = frames_dir.join(format!("bevy_{}_PressDown.png", phase.slug));
    let settle = phase.settle_ms;
    let mut ops: VecDeque<MicroOp> = VecDeque::new();

    let capture_phase = |ops: &mut VecDeque<MicroOp>| {
        if phase.capture {
            ops.push_back(MicroOp::Capture {
                path: phase_path.clone(),
                label: phase.slug.clone(),
            });
        }
    };

    // Departure point for the first move of a phase: a window corner
    // outside the target rect. The pointer can already be over the
    // target when a phase starts (the previous scenario ended there, or
    // the reveal/scroll slid the target under the stationary pointer
    // while the replay was inactive), and Bevy's picking backend then
    // generates no fresh `PointerOver` on arrival — the crate's
    // `MouseRegionEntered` and friends are lost even though the later
    // depart generates `PointerOut`. Real pointer travel always crosses
    // space first (as the Flutter driver's `moveTo` does), so every
    // phase starts by moving to this corner and waiting a beat, which
    // forces a genuine Out -> Over/Enter sequence on arrival. Mid-drag
    // steps never depart: the button is held and the surface must track
    // the pointer 1:1.
    let departure = [
        Vec2::new(8.0, 8.0),
        Vec2::new(window_size.x - 8.0, 8.0),
        Vec2::new(8.0, window_size.y - 8.0),
        Vec2::new(window_size.x - 8.0, window_size.y - 8.0),
    ]
    .into_iter()
    .find(|corner| {
        let half = size * 0.5;
        corner.x < center.x - half.x
            || corner.x > center.x + half.x
            || corner.y < center.y - half.y
            || corner.y > center.y + half.y
    })
    .unwrap_or(Vec2::new(8.0, 8.0));

    match phase.action {
        Action::Idle | Action::Capture | Action::None => {
            ops.push_back(MicroOp::Wait(settle.max(0.05)));
            capture_phase(&mut ops);
        }
        Action::Hover => {
            ops.push_back(MicroOp::Move(departure));
            ops.push_back(MicroOp::Wait(0.05));
            ops.push_back(MicroOp::Move(point));
            let dwell = if phase.duration_ms > 0.0 {
                phase.duration_ms
            } else {
                settle.max(0.30)
            };
            ops.push_back(MicroOp::Wait(dwell));
            capture_phase(&mut ops);
        }
        Action::Move => {
            let destination = phase
                .to
                .as_ref()
                .and_then(|to| point_pair(to, window_size, Some((center, size))))
                .map(|(x, y)| Vec2::new(x, y))
                .or_else(|| {
                    phase
                        .move_by
                        .as_ref()
                        .and_then(|move_by| offset_from_move_by(move_by, point, size))
                })
                .unwrap_or(point);
            ops.push_back(MicroOp::Move(departure));
            ops.push_back(MicroOp::Wait(0.05));
            ops.push_back(MicroOp::Move(destination));
            ops.push_back(MicroOp::Wait(settle.max(0.05)));
            capture_phase(&mut ops);
        }
        Action::MoveAway => {
            ops.push_back(MicroOp::Move(Vec2::new(8.0, 8.0)));
            ops.push_back(MicroOp::Wait(settle.max(0.10)));
            capture_phase(&mut ops);
        }
        Action::Press => {
            ops.push_back(MicroOp::Move(departure));
            ops.push_back(MicroOp::Wait(0.05));
            ops.push_back(MicroOp::Move(point));
            ops.push_back(MicroOp::Wait(0.05));
            ops.push_back(MicroOp::Press);
            ops.push_back(MicroOp::Wait(settle.max(0.05)));
            capture_phase(&mut ops);
        }
        Action::Release => {
            ops.push_back(MicroOp::Move(point));
            ops.push_back(MicroOp::Release);
            ops.push_back(MicroOp::Wait(settle.max(0.05)));
            capture_phase(&mut ops);
        }
        Action::Click | Action::DoubleClick => {
            let repetitions = if phase.action == Action::DoubleClick {
                2
            } else {
                1
            };
            // Timed phases freeze a mid-animation frame, so the fixed
            // waits around the press shrink to one frame (16 ms, the
            // Flutter hover pump); settled captures keep the 50 ms
            // breathing room the real-time pipeline needs.
            let press_wait = if phase.timed { 0.016 } else { 0.05 };
            // Flutter semantics (parity_interaction_driver_test.dart):
            // the MAIN frame is always captured after release +
            // settle; `capture_before_release == true` only adds the
            // `<phase>_PressDown` extra frame before release.
            for repetition in 0..repetitions {
                if repetition == 0 {
                    ops.push_back(MicroOp::Move(departure));
                    ops.push_back(MicroOp::Wait(0.05));
                }
                ops.push_back(MicroOp::Move(point));
                ops.push_back(MicroOp::Wait(press_wait));
                ops.push_back(MicroOp::Press);
                ops.push_back(MicroOp::Wait(phase.delay_ms.max(press_wait)));
                if captures_pressdown_before_release(phase.action, phase.capture_before_release) {
                    ops.push_back(MicroOp::Capture {
                        path: pressed_path.clone(),
                        label: format!("{}_PressDown", phase.slug),
                    });
                }
                ops.push_back(MicroOp::Release);
                if repetition + 1 < repetitions {
                    ops.push_back(MicroOp::Wait(0.10));
                }
            }
            // Flutter floors a non-timed click settle at 350 ms plus one
            // extra 16 ms frame (double-tap recognizer commit); timed
            // clicks honour the exact settle so both drivers freeze the
            // same point of the animation timeline.
            let click_settle = if phase.timed {
                settle.max(0.05)
            } else {
                settle.max(0.35) + 0.016
            };
            ops.push_back(MicroOp::Wait(click_settle));
            capture_phase(&mut ops);
        }
        Action::LongPress => {
            // Flutter holds 700 ms by default and captures the held
            // frame unless `capture_before_release` is explicitly
            // `false`; the explicit-false case (and only that case)
            // captures after release + settle instead.
            let hold = if phase.hold_ms > 0.0 {
                phase.hold_ms
            } else {
                0.7
            };
            ops.push_back(MicroOp::Move(departure));
            ops.push_back(MicroOp::Wait(0.05));
            ops.push_back(MicroOp::Move(point));
            ops.push_back(MicroOp::Wait(0.05));
            ops.push_back(MicroOp::Press);
            ops.push_back(MicroOp::Wait(hold));
            if captures_pressdown_before_release(Action::LongPress, phase.capture_before_release) {
                ops.push_back(MicroOp::Capture {
                    path: pressed_path.clone(),
                    label: format!("{}_PressDown", phase.slug),
                });
            }
            ops.push_back(MicroOp::Release);
            ops.push_back(MicroOp::Wait(settle.max(0.05)));
            capture_phase(&mut ops);
        }
        Action::Drag => {
            let start = phase
                .start
                .as_ref()
                .and_then(|start| point_pair(start, window_size, Some((center, size))))
                .map(|(x, y)| {
                    if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) {
                        // Keep the press safely inside the target rect:
                        // fractions like x=0.99 of a 3 dp scrollbar thumb
                        // sit sub-pixel from the edge and miss the pick.
                        let half = size * 0.5;
                        let margin = half.min(Vec2::splat(2.0));
                        Vec2::new(center.x + (x - 0.5) * size.x, center.y + (y - 0.5) * size.y)
                            .clamp(center - half + margin, center + half - margin)
                    } else {
                        Vec2::new(x, y)
                    }
                })
                .unwrap_or(point);
            // Cupertino slider thumb start (mirrors the Flutter
            // driver's `_sliderThumbStart`): the native slider only
            // accepts pointers within the thumb radius, so snap a
            // far-off start onto the thumb (value fraction along the
            // track); a start already near the thumb is kept.
            let cupertino_slider = resolved
                .as_ref()
                .and_then(|hit| markers.cupertino_sliders.get(hit.entity).ok().copied());
            let start = if let Some(state) = cupertino_slider {
                let span = state.max - state.min;
                let fraction = if span > 0.0 {
                    ((state.value - state.min) / span).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                cupertino_slider_thumb_start(center, size, fraction, start)
            } else {
                start
            };
            let end = phase
                .to
                .as_ref()
                .and_then(|to| point_pair(to, window_size, Some((center, size))))
                .map(|(x, y)| Vec2::new(x, y))
                .or_else(|| {
                    // `move_by` is a delta from the drag START (matching
                    // the Flutter driver's `_dragDelta`): the helper
                    // returns the absolute centre+offset point, so
                    // rebase it onto `start`. Computing the end from
                    // the centre instead shrank drags whose start sits
                    // off-centre (e.g. by the start offset itself).
                    phase.move_by.as_ref().and_then(|move_by| {
                        offset_from_move_by(move_by, center, size)
                            .map(|absolute| start + (absolute - center))
                    })
                })
                .unwrap_or(start + Vec2::new(70.0, 50.0));
            // Flutter's Switch drag recognizer commits on release
            // anywhere; Bevy's UiCheckbox only activates when the
            // release lands back on the switch. Clamp an MD switch
            // drag's release point onto the track (the thumb stops
            // at the track end in Flutter too) so the toggle fires.
            // Cupertino switches are excluded: their widget commits
            // by drag travel fraction (0.7 of the track) during the
            // drag, and clamping the end onto the track caps a
            // centre-start drag at ~0.5 of the track — below the
            // commit threshold, so the toggle would never fire (and
            // the follow-up click is swallowed as a drag).
            let end = if resolved
                .as_ref()
                .is_some_and(|hit| markers.switches.contains(hit.entity))
            {
                let half = size * 0.5;
                let margin = half.min(Vec2::splat(2.0));
                end.clamp(center - half + margin, center + half - margin)
            } else {
                end
            };
            let steps = phase.steps.max(1);
            let step_seconds = if phase.step_ms > 0.0 {
                phase.step_ms
            } else if phase.duration_ms > 0.0 {
                phase.duration_ms / steps as f32
            } else {
                0.016
            };
            ops.push_back(MicroOp::Move(departure));
            ops.push_back(MicroOp::Wait(0.05));
            ops.push_back(MicroOp::Move(start));
            ops.push_back(MicroOp::Wait(0.05));
            ops.push_back(MicroOp::Press);
            // `press_ms` (parsed into `delay_ms`) is a long-press hold
            // before the pointer moves, e.g. staying on a scrollbar
            // thumb long enough for the drag to engage it.
            if phase.delay_ms > 0.0 {
                ops.push_back(MicroOp::Wait(phase.delay_ms));
            }
            // Cupertino slider prime (mirrors the Flutter driver's
            // cupertino drag priming): the gesture recognizer swallows
            // the first ~2 px slop-crossing delta before reporting
            // updates, so prime it with a 2 px move along the drag
            // vector; the step loop then lands the full authored
            // delta (122 px seen by the widget, not 120 px).
            if cupertino_slider.is_some() {
                let delta = end - start;
                if delta.length_squared() > 0.0 {
                    let prime = start + delta.normalize() * 2.0;
                    ops.push_back(MicroOp::Move(prime));
                    ops.push_back(MicroOp::Wait(step_seconds));
                }
            }
            for step in 1..=steps {
                let t = step as f32 / steps as f32;
                // One op per step with the wait folded in, matching the
                // Flutter driver's `moveTo` + `pump(step_ms)` rhythm
                // (parity_interaction_driver_test.dart press_and_move).
                // The generic Move wait (35 ms) plus a separate Wait
                // op stacked ~50 ms per step of pressed time, which
                // pushed short drags past the 500 ms long-press
                // timeout in real time even though the scenario's
                // own timeline (8 x 15 ms) stays well under it.
                ops.push_back(MicroOp::MoveWait(start.lerp(end, t), step_seconds));
            }
            // Same main-frame semantics as clicks (see above): the
            // main frame is post-release + settle; the PressDown extra
            // is emitted before release when the Flutter driver would.
            if captures_pressdown_before_release(Action::Drag, phase.capture_before_release) {
                ops.push_back(MicroOp::Capture {
                    path: pressed_path.clone(),
                    label: format!("{}_PressDown", phase.slug),
                });
            }
            ops.push_back(MicroOp::Release);
            ops.push_back(MicroOp::Wait(settle.max(0.05)));
            capture_phase(&mut ops);
        }
        Action::Wheel => {
            ops.push_back(MicroOp::Move(departure));
            ops.push_back(MicroOp::Wait(0.05));
            ops.push_back(MicroOp::Move(point));
            ops.push_back(MicroOp::Wait(0.05));
            // Flutter loops `notches` × PointerScrollEvent with a
            // `step_ms` (default 50 ms) pump between events; emit the
            // same number of `MouseWheel` events here, spaced by the
            // same gaps so downstream scroll physics sees the same
            // sequence.
            let between_notches = if phase.step_ms > 0.0 {
                phase.step_ms
            } else {
                0.05
            };
            for _ in 0..phase.notches.max(1) {
                ops.push_back(MicroOp::Wheel(phase.delta));
                ops.push_back(MicroOp::Wait(between_notches));
            }
            ops.push_back(MicroOp::Wait(settle.max(0.10)));
            capture_phase(&mut ops);
        }
        Action::KeyPress => {
            let step = if phase.step_ms > 0.0 {
                phase.step_ms
            } else {
                0.016
            };
            for key in &phase.keys {
                ops.push_back(MicroOp::Key {
                    entity: hit.entity,
                    text: key.clone(),
                });
                ops.push_back(MicroOp::Wait(step));
            }
            ops.push_back(MicroOp::Wait(settle.max(0.05)));
            capture_phase(&mut ops);
        }
        Action::Wait => {
            let wait = if phase.hold_ms > 0.0 {
                phase.hold_ms
            } else if phase.duration_ms > 0.0 {
                phase.duration_ms
            } else {
                settle.max(0.10)
            };
            ops.push_back(MicroOp::Wait(wait));
            capture_phase(&mut ops);
        }
    }
    (ops, resolved)
}

/// Snaps a Cupertino slider drag start onto the thumb, mirroring
/// the Flutter driver's `_sliderThumbStart`: thumb radius 14 dp
/// (`CupertinoThumbPainter.radius`, 28 dp thumb), track padding
/// 8 dp. A requested start within radius+padding of the thumb
/// centre is kept; a farther start moves to the thumb (vertical
/// position becomes the rect centre, as in Flutter).
fn cupertino_slider_thumb_start(center: Vec2, size: Vec2, fraction: f32, requested: Vec2) -> Vec2 {
    const RADIUS: f32 = 14.0;
    const PADDING: f32 = 8.0;
    let extent = if size.x > 2.0 * (PADDING + RADIUS) {
        size.x - 2.0 * (PADDING + RADIUS)
    } else {
        0.0
    };
    let thumb = Vec2::new(
        center.x - size.x * 0.5 + PADDING + RADIUS + fraction.clamp(0.0, 1.0) * extent,
        center.y,
    );
    if (requested - thumb).length() <= RADIUS + PADDING {
        requested
    } else {
        thumb
    }
}

/// Resolves a phase `anchor` (fraction map or named position) to a
/// point inside the target rect, mirroring `_phasePoint`.
fn anchor_point(anchor: &Value, center: Vec2, size: Vec2) -> Option<Vec2> {
    let (fraction_x, fraction_y) = if let Some(object) = anchor.as_object() {
        (
            object.get("x").and_then(Value::as_f64).unwrap_or(0.5) as f32,
            object.get("y").and_then(Value::as_f64).unwrap_or(0.5) as f32,
        )
    } else if let Some(name) = anchor.as_str() {
        match name {
            "topLeft" => (0.0, 0.0),
            "topRight" => (1.0, 0.0),
            "bottomLeft" => (0.0, 1.0),
            "bottomRight" => (1.0, 1.0),
            "leading" => (0.18, 0.5),
            "trailing" => (0.82, 0.5),
            _ => (0.5, 0.5),
        }
    } else {
        return None;
    };
    Some(Vec2::new(
        center.x + (fraction_x - 0.5) * size.x,
        center.y + (fraction_y - 0.5) * size.y,
    ))
}

/// Resolves a `move_by` value into an absolute point.
///
/// Accepts `dx`/`dy` (or `x`/`y`) offsets from the target centre; a
/// `space` of `target_fraction` scales the offsets by the target size.
fn offset_from_move_by(value: &Value, center: Vec2, size: Vec2) -> Option<Vec2> {
    let object = value.as_object()?;
    let dx = object
        .get("dx")
        .or_else(|| object.get("x"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0) as f32;
    let dy = object
        .get("dy")
        .or_else(|| object.get("y"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0) as f32;
    let space = object.get("space").and_then(Value::as_str).unwrap_or("");
    Some(if space == "target_fraction" {
        Vec2::new(center.x + dx * size.x, center.y + dy * size.y)
    } else {
        Vec2::new(center.x + dx, center.y + dy)
    })
}

/// Builds one synthetic keyboard message for a `key_press` phase entry.
///
/// Scenario keys are mostly single characters; the named `enter`,
/// `space`, and `backspace` aliases keep the text-input contract usable
/// without a platform keyboard.
pub(crate) fn synthetic_keyboard_input(
    text: &str,
    window: Entity,
    state: ButtonState,
) -> KeyboardInput {
    let (key_code, logical_key) = match text {
        "enter" | "return" => (KeyCode::Enter, Key::Enter),
        "space" => (KeyCode::Space, Key::Space),
        "backspace" => (KeyCode::Backspace, Key::Backspace),
        other => (
            KeyCode::Unidentified(NativeKeyCode::Unidentified),
            Key::Character(other.into()),
        ),
    };
    let produced = match &logical_key {
        Key::Character(value) => Some(value.clone()),
        Key::Space => Some(" ".into()),
        _ => None,
    };
    KeyboardInput {
        key_code,
        logical_key,
        state,
        text: produced,
        repeat: false,
        window,
    }
}

// -----------------------------------------------------------------------
// Callback / event / state logging
// -----------------------------------------------------------------------

/// Best human-readable label for an entity in a recorded event.
///
/// Walks up to eight ancestors looking for an accessibility label or
/// non-empty text, then falls back to the first descendant text and
/// finally to the entity debug name.
pub(crate) fn event_label(
    entity: Entity,
    a11y: &Query<&Md3A11yMeta>,
    texts: &Query<&Text>,
    children: &Query<&Children>,
    parents: &Query<&ChildOf>,
) -> String {
    let mut current = Some(entity);
    for _ in 0..8 {
        let Some(entity) = current else {
            break;
        };
        if let Ok(meta) = a11y.get(entity)
            && let Some(label) = meta.label.as_deref()
        {
            return label.to_owned();
        }
        if let Ok(text) = texts.get(entity)
            && !text.0.trim().is_empty()
        {
            return text.0.trim().to_owned();
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    if let Some(text) = first_descendant_text(entity, texts, children, 0) {
        return text;
    }
    format!("{entity:?}")
}

/// First non-empty text found in the descendants of `entity`.
///
/// Recurses at most five levels deep and returns `None` when nothing is
/// found.
pub(crate) fn first_descendant_text(
    entity: Entity,
    texts: &Query<&Text>,
    children: &Query<&Children>,
    depth: usize,
) -> Option<String> {
    if depth > 5 {
        return None;
    }
    if let Ok(child_list) = children.get(entity) {
        for child in child_list.iter() {
            if let Ok(text) = texts.get(child)
                && !text.0.trim().is_empty()
            {
                return Some(text.0.trim().to_owned());
            }
            if let Some(text) = first_descendant_text(child, texts, children, depth + 1) {
                return Some(text);
            }
        }
        if let Ok(text) = texts.get(entity)
            && !text.0.trim().is_empty()
        {
            return Some(text.0.trim().to_owned());
        }
    }
    None
}

/// Appends one callback event to the log when logging is active.
///
/// Writes the shared Material schema (`event`, `callback`, `value`,
/// `phase`, `bevy_event`, `widget`) plus the entity bits the snapshot
/// collector uses to resolve keys.
pub(crate) fn push_event(
    log: &mut CallbackLog,
    phase: &str,
    entity: Entity,
    name: &str,
    value: Value,
    bevy_event: &str,
    label: String,
) {
    if !log.active {
        return;
    }
    log.events.push(json!({
        "event": name,
        "callback": name,
        "value": value,
        "phase": phase,
        "bevy_event": bevy_event,
        "entity": format!("{entity:?}"),
        // Additive fields for the snapshot collector: the exact entity
        // bits let it resolve the `ParityKey` (own or nearest keyed
        // ancestor) without threading a key query through every
        // observer; `key` stays `null` in the callback log itself.
        "entity_bits": entity.to_bits(),
        "key": Value::Null,
        "widget": label,
        "backend": "bevy",
    }));
}

/// Records a semantic event for an entity while a replay is active.
///
/// Resolves a display label for the entity and forwards the event to
/// [`push_event`] using the replay's current phase.
pub(crate) fn record_semantic(
    replay: &ReplayState,
    log: &mut CallbackLog,
    entity: Entity,
    name: &str,
    value: Value,
    bevy_event: &str,
    a11y: &Query<&Md3A11yMeta>,
    texts: &Query<&Text>,
    children: &Query<&Children>,
    parents: &Query<&ChildOf>,
) {
    if !replay.active {
        return;
    }
    let label = event_label(entity, a11y, texts, children, parents);
    push_event(
        log,
        &replay.current_phase,
        entity,
        name,
        value,
        bevy_event,
        label,
    );
}

/// Registers an observer that mirrors one Cupertino semantic event into
/// the shared callback log.
///
/// The Cupertino family exposes one event type per widget callback, so a
/// generic helper keeps all of them on the exact Material log schema
/// (`event`/`callback`/`value`/`phase`/`bevy_event`/`widget`).
pub(crate) fn observe_cupertino<E>(
    app: &mut App,
    name: &'static str,
    bevy_event: &'static str,
    value: fn(&E) -> Value,
) where
    E: EntityEvent + EventPattern<Event = E>,
{
    app.add_observer(
        move |event: On<E>,
              replay: Res<ReplayState>,
              mut log: ResMut<CallbackLog>,
              a11y: Query<&Md3A11yMeta>,
              texts: Query<&Text>,
              children: Query<&Children>,
              parents: Query<&ChildOf>| {
            record_semantic(
                &replay,
                &mut log,
                event.event_target(),
                name,
                value(&*event),
                bevy_event,
                &a11y,
                &texts,
                &children,
                &parents,
            );
        },
    );
}

/// Whether this action should emit the extra `<phase>_PressDown` frame
/// before release. Matches the Flutter parity driver:
/// - click: only when `capture_before_release` is explicitly `true`
/// - drag/long_press: unless `capture_before_release` is explicitly `false`
fn captures_pressdown_before_release(action: Action, capture_before_release: Option<bool>) -> bool {
    match action {
        Action::Click | Action::DoubleClick => capture_before_release == Some(true),
        Action::Drag | Action::LongPress => capture_before_release != Some(false),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CallbackLog, anchor_point, captures_pressdown_before_release, cupertino_slider_thumb_start,
        offset_from_move_by, push_event, synthetic_keyboard_input,
    };
    use crate::scenario::Action;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode};
    use bevy::prelude::*;
    use serde_json::json;

    fn assert_vec2_close(actual: Option<Vec2>, expected: Vec2) {
        let actual = actual.expect("expected a resolved point");
        assert!(
            (actual - expected).length() < 1e-3,
            "expected {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn cupertino_slider_thumb_start_snaps_only_far_starts() {
        // Rect 534 wide centred at 267: extent 534-44=490, fraction
        // 0.4 puts the thumb at 22 + 0.4*490 = 218 (from the left).
        let center = Vec2::new(267.0, 100.0);
        let size = Vec2::new(534.0, 28.0);
        // Centre start is 49 px from the thumb (> 22): snap.
        assert_eq!(
            cupertino_slider_thumb_start(center, size, 0.4, center),
            Vec2::new(218.0, 100.0)
        );
        // A start within radius+padding of the thumb is kept as-is.
        assert_eq!(
            cupertino_slider_thumb_start(center, size, 0.4, Vec2::new(230.0, 100.0)),
            Vec2::new(230.0, 100.0)
        );
        // Fraction clamps: 1.0 puts the thumb at the right inner edge.
        assert_eq!(
            cupertino_slider_thumb_start(center, size, 1.0, Vec2::ZERO),
            Vec2::new(512.0, 100.0)
        );
    }

    #[test]
    fn anchor_point_resolves_fractions_and_named_positions() {
        let center = Vec2::new(100.0, 100.0);
        let size = Vec2::new(40.0, 20.0);

        assert_vec2_close(
            anchor_point(&json!({"x": 0.0, "y": 1.0}), center, size),
            Vec2::new(80.0, 110.0),
        );
        // Missing fractions default to the centre.
        assert_vec2_close(anchor_point(&json!({}), center, size), center);
        assert_vec2_close(
            anchor_point(&json!({"x": 1.0}), center, size),
            Vec2::new(120.0, 100.0),
        );
        assert_vec2_close(
            anchor_point(&json!("topLeft"), center, size),
            Vec2::new(80.0, 90.0),
        );
        assert_vec2_close(
            anchor_point(&json!("bottomRight"), center, size),
            Vec2::new(120.0, 110.0),
        );
        assert_vec2_close(
            anchor_point(&json!("leading"), center, size),
            Vec2::new(87.2, 100.0),
        );
        assert_vec2_close(
            anchor_point(&json!("trailing"), center, size),
            Vec2::new(112.8, 100.0),
        );
        // Unknown names fall back to the centre; non-string/object anchors
        // do not resolve at all.
        assert_vec2_close(anchor_point(&json!("middle"), center, size), center);
        assert_eq!(anchor_point(&json!(42), center, size), None);
        assert_eq!(anchor_point(&json!(null), center, size), None);
    }

    #[test]
    fn offset_from_move_by_resolves_absolute_and_target_fraction_offsets() {
        let center = Vec2::new(100.0, 100.0);
        let size = Vec2::new(40.0, 20.0);

        assert_vec2_close(
            offset_from_move_by(&json!({"dx": 5, "dy": -2}), center, size),
            Vec2::new(105.0, 98.0),
        );
        assert_vec2_close(
            offset_from_move_by(&json!({"x": 5, "y": -2}), center, size),
            Vec2::new(105.0, 98.0),
        );
        assert_vec2_close(offset_from_move_by(&json!({}), center, size), center);
        assert_vec2_close(
            offset_from_move_by(
                &json!({"dx": 0.5, "dy": -1.0, "space": "target_fraction"}),
                center,
                size,
            ),
            Vec2::new(120.0, 80.0),
        );
        assert_eq!(offset_from_move_by(&json!("5, -2"), center, size), None);
        assert_eq!(offset_from_move_by(&json!([5, -2]), center, size), None);
    }

    #[test]
    fn synthetic_keyboard_input_maps_named_keys_and_characters() {
        let window = Entity::PLACEHOLDER;

        let enter = synthetic_keyboard_input("enter", window, ButtonState::Pressed);
        assert_eq!(enter.key_code, KeyCode::Enter);
        assert_eq!(enter.logical_key, Key::Enter);
        assert_eq!(enter.text, None);
        assert_eq!(enter.state, ButtonState::Pressed);
        assert_eq!(enter.window, window);
        assert!(!enter.repeat);

        let ret = synthetic_keyboard_input("return", window, ButtonState::Released);
        assert_eq!(ret.key_code, KeyCode::Enter);
        assert_eq!(ret.state, ButtonState::Released);

        let space = synthetic_keyboard_input("space", window, ButtonState::Pressed);
        assert_eq!(space.key_code, KeyCode::Space);
        assert_eq!(space.logical_key, Key::Space);
        assert_eq!(space.text.as_deref(), Some(" "));

        let backspace = synthetic_keyboard_input("backspace", window, ButtonState::Pressed);
        assert_eq!(backspace.key_code, KeyCode::Backspace);
        assert_eq!(backspace.text, None);

        let character = synthetic_keyboard_input("a", window, ButtonState::Pressed);
        assert_eq!(character.logical_key, Key::Character("a".into()));
        assert_eq!(character.text.as_deref(), Some("a"));

        let word = synthetic_keyboard_input("ab", window, ButtonState::Pressed);
        assert_eq!(word.text.as_deref(), Some("ab"));
    }

    #[test]
    fn push_event_records_only_into_an_active_log() {
        let entity = Entity::PLACEHOLDER;

        let mut inactive = CallbackLog::default();
        push_event(
            &mut inactive,
            "hover",
            entity,
            "onHover",
            json!(true),
            "MouseRegionEntered",
            "Save".to_owned(),
        );
        assert!(inactive.events.is_empty());

        let mut active = CallbackLog {
            active: true,
            ..CallbackLog::default()
        };
        push_event(
            &mut active,
            "hover",
            entity,
            "onHover",
            json!(true),
            "MouseRegionEntered",
            "Save".to_owned(),
        );
        assert_eq!(active.events.len(), 1);
        let event = &active.events[0];
        assert_eq!(event["event"], "onHover");
        assert_eq!(event["callback"], "onHover");
        assert_eq!(event["value"], json!(true));
        assert_eq!(event["phase"], "hover");
        assert_eq!(event["bevy_event"], "MouseRegionEntered");
        assert_eq!(event["entity"], format!("{entity:?}"));
        assert_eq!(event["widget"], "Save");
        assert_eq!(event["backend"], "bevy");
    }

    #[test]
    fn pressdown_capture_matches_flutter_capture_before_release_rules() {
        // Click: only when explicitly true (Flutter `== true`).
        assert!(captures_pressdown_before_release(Action::Click, Some(true)));
        assert!(!captures_pressdown_before_release(
            Action::Click,
            Some(false)
        ));
        assert!(!captures_pressdown_before_release(Action::Click, None));
        assert!(captures_pressdown_before_release(
            Action::DoubleClick,
            Some(true)
        ));
        assert!(!captures_pressdown_before_release(
            Action::DoubleClick,
            None
        ));

        // Drag: unless explicitly false (Flutter `!= false`, default true).
        assert!(captures_pressdown_before_release(Action::Drag, Some(true)));
        assert!(captures_pressdown_before_release(Action::Drag, None));
        assert!(!captures_pressdown_before_release(
            Action::Drag,
            Some(false)
        ));

        // Long press: same default-true rule.
        assert!(captures_pressdown_before_release(
            Action::LongPress,
            Some(true)
        ));
        assert!(captures_pressdown_before_release(Action::LongPress, None));
        assert!(!captures_pressdown_before_release(
            Action::LongPress,
            Some(false)
        ));

        // Non-press actions never emit a pressdown frame.
        assert!(!captures_pressdown_before_release(
            Action::Hover,
            Some(true)
        ));
        assert!(!captures_pressdown_before_release(Action::Wait, Some(true)));
    }
}

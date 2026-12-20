//! Mouse-wheel and trackpad-pan scroll input.

use super::config::AxisDirection;
use super::config::ScrollConfig;
use super::config::ScrollDragDevice;
use super::constants::DRAG_SLOP_PX;
use super::constants::DRAG_VELOCITY_HISTORY_SIZE;
use super::constants::MAX_HIERARCHY_DEPTH;
use super::constants::WAYLAND_AXIS_DIVISOR;
use super::constants::WHEEL_LINE_HEIGHT_PX;
use super::drag::ScrollPanTracker;
use super::drag::estimate_velocity;
use super::drag::fling_axis_velocity;
use super::nested::NestedScrollCoordinator;
use super::nested::NestedScrollSnapshot;
use super::nested::ancestor_chain;
use super::nested::distribute;
use super::nested::forward_leftover_with;
use super::nested::leftover_after;
use super::physics::ScrollAxis;
use super::state::ScrollViewState;
use crate::motion::UiMotionConfig;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::MessageReader;
use bevy::ecs::system::Local;
use bevy::ecs::system::Query;
use bevy::ecs::system::Res;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::MouseScrollUnit;
use bevy::input::mouse::MouseWheel;
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;
use bevy::time::Time;
use bevy::ui::RelativeCursorPosition;
use bevy::window::Window;
use std::cmp::Reverse;

/// Applies accumulated [`MouseWheel`] input to hovered [`ScrollViewState`] containers.
///
/// Containers are visited innermost-first and the delta is distributed
/// along the chain (found-scroll-sliver WP-5, S-07 simplified from
/// Flutter's `NestedScrollView` coordinator,
/// `widgets/nested_scroll_view.dart:981-1022`): each view registers only
/// for the part it can actually consume — `shouldAcceptUserOffset`
/// (including fits-content views, Flutter's
/// `ScrollableState._receivedPointerSignal` gate,
/// `widgets/scrollable.dart:955-965`) decides registration, the clamped
/// target moving (or bouncing rubber-band consumption on its scroll
/// axes) decides the stop condition, and the unconsumed remainder is
/// forwarded to the next candidate in the same event. Components along
/// axes a view does not scroll on are untouched by
/// [`ScrollViewState::scroll_by`]'s axis mask and likewise pass on.
/// (Pre-WP-5 this system trapped the whole same-axis remainder at the
/// innermost view, mirroring the `PointerSignalResolver`'s single
/// registered handler; the nested handoff replaces that trap.)
/// When the innermost eligible view is a
/// [`NestedScrollCoordinator`] inner instead (WP-10/SCROLL-07), the
/// whole event distributes through the coordinator table
/// ([`super::nested::distribute`]) and this legacy chain is skipped.
///
/// A hovered view whose physics disallows user scrolling
/// ([`super::physics::ScrollPhysics::NeverScrollable`], Flutter's
/// `NeverScrollableScrollPhysics` with `allowUserScrolling == false`) does
/// not register in Flutter's `_receivedPointerSignal` either
/// (`shouldAcceptUserOffset` is false), so the event propagates to the next
/// ancestor that allows scrolling; this system likewise skips it instead
/// of trapping the event.
///
/// The system is headless-safe: when no [`MouseWheel`] message resource
/// exists (for example in a test app without the input plugin) the optional reader is absent and
/// the system returns without touching the world. States without a [`RelativeCursorPosition`], or
/// whose cursor position has not been measured yet, scroll unconditionally; measured states are
/// gated on pointer hover.
///
/// [`MouseScrollUnit::Line`] notches move `53 px` (Flutter's Linux embedder
/// `kScrollOffsetMultiplier`, see `WHEEL_LINE_HEIGHT_PX`). Phase-less
/// [`MouseScrollUnit::Pixel`] deltas are physical pixels and convert to logical pixels
/// at `1 / scale_factor` of the event's window (`1.0` when the window is missing, e.g.
/// headless). Phased trackpad-pan pixel deltas instead scale by
/// `(53.0 / 10.0) / scale_factor` — winit already multiplied the raw Wayland axis value
/// by the scale factor, and Flutter's GTK embedder computes
/// `(wl / 10.0) * 53.0 * scale / dpr`, so the raw winit delta must be rescaled by
/// `5.3 / scale_factor` to land on the same logical pixels (see
/// `WAYLAND_AXIS_DIVISOR`). Holding Shift flips the
/// wheel axes for mouse input, exactly like Flutter's
/// `ScrollBehavior.pointerAxisModifiers` (`shiftLeft`/`shiftRight` by
/// default): a vertical view then consumes the event's horizontal component
/// (`ScrollableState._pointerSignalEventDelta`,
/// `widgets/scrollable.dart:934-952`). Like Flutter's `pointerScroll`, the
/// delta is applied directly and exactly: it never seeds
/// [`ScrollViewState::scroll_velocity`], so a notch moves the view by
/// precisely the consumed distance and stops there (any running drag-fling
/// momentum is cancelled, as a new scroll activity replaces the old one).
///
/// Trackpad two-finger pans are the one wheel-shaped exception. On
/// Wayland/libinput, winit reports a smooth pan as pixel wheel events with
/// `TouchPhase::Started` → `Moved` → `Ended` phases (the `Ended` arrives
/// with the compositor's axis-stop notification when the fingers lift), and
/// Flutter treats that stream as a pan gesture: deltas apply while the
/// fingers move, and the release velocity seeds a ballistic fling that
/// coasts on after the last event. This system mirrors that: a phased pixel
/// event (`Started`/`Ended`/`Canceled`, or `Moved` while the target view's
/// [`ScrollPanTracker`] is already active) feeds that tracker with the
/// `5.3 / scale_factor` logical delta, applies through `applyUserOffset`
/// semantics, and on `Ended` seeds [`ScrollViewState::scroll_velocity`]
/// through the drag fling gates (never under reduced motion, which stops
/// dead). `Canceled` ends the pan with zero velocity, like Flutter's
/// `goBallistic(0)`. Pixel events with only `Moved` and no active pan
/// (high-resolution mouse wheels; X11, where winit never emits pan phases)
/// stay on the instant `pointerScroll` path above and never coast.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive wheel/pan event drain: pan phases, scaling, and the instant pointerScroll path share per-event state"
)]
pub fn handle_mouse_wheel_scroll_system(
    wheel_reader: Option<MessageReader<MouseWheel>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    time: Option<Res<Time>>,
    motion: Option<Res<UiMotionConfig>>,
    mut views: Query<(
        Entity,
        &mut ScrollViewState,
        Option<&RelativeCursorPosition>,
    )>,
    configs: Query<&ScrollConfig>,
    coordinators: Query<&NestedScrollCoordinator>,
    mut pans: Query<(Entity, &mut ScrollPanTracker)>,
    parents: Query<&ChildOf>,
    windows: Query<&Window>,
    mut candidates_buf: Local<Vec<(usize, Entity, bool)>>,
) {
    let Some(mut wheel_reader) = wheel_reader else {
        return;
    };
    let now_secs = time.as_deref().map_or_default(Time::elapsed_secs);
    let reduced_motion = motion.as_ref().is_some_and(|motion| motion.reduced_motion);

    // The axis-flip modifier set is per view (`pointerAxisModifiers`,
    // WP-4): each candidate decides from its own `ScrollConfig` below,
    // and phased trackpad pans never flip (S-10). Views without a
    // config keep the historical Shift default.

    // Innermost-first hover order, built lazily into the reused `Local`
    // buffer on the first event of an eventful frame that actually needs
    // the ordering (hover state does not change while this system drains
    // the wheel messages). Frames without wheel events -- the common case
    // -- pay no hierarchy walk, sort, or allocation at all.
    let mut candidates_built = false;

    for event in wheel_reader.read() {
        if !event.x.is_finite() || !event.y.is_finite() {
            continue;
        }
        let active_pan = pans
            .iter()
            .find(|(_, tracker)| tracker.active)
            .map(|(e, _)| e);

        // Physical-to-logical conversion for this event's window. Headless
        // events (no `Window` for `event.window`, e.g. `Entity::PLACEHOLDER`
        // in tests) fall back to a unit scale factor, preserving the plain
        // `1:1` logical behaviour those streams expect.
        let window_scale_factor = windows.get(event.window).map_or(1.0, |window| {
            let scale_factor = window.scale_factor();
            if scale_factor.is_finite() && scale_factor > 0.0 {
                scale_factor
            } else {
                1.0
            }
        });
        // A phased trackpad pan: winit only emits `Started`/`Ended`/`Canceled`
        // for a genuine two-finger pan, and `Moved` continues one only while
        // the target view's tracker is already active (opened by `Started`).
        // Such deltas carry raw Wayland axis values already multiplied by the
        // scale factor, so they rescale by `(53.0 / 10.0) / scale_factor`
        // (Flutter's `(wl / 10.0) * 53.0 * scale / dpr`). Phase-less pixel
        // deltas (high-resolution mouse wheels) are plain physical pixels and
        // convert at `1.0 / scale_factor` on the instant path below.
        let phased_trackpad_pan = event.unit == MouseScrollUnit::Pixel
            && (matches!(
                event.phase,
                TouchPhase::Started | TouchPhase::Ended | TouchPhase::Canceled
            ) || active_pan.is_some());
        let pixel_scale = if phased_trackpad_pan {
            (WHEEL_LINE_HEIGHT_PX / WAYLAND_AXIS_DIVISOR) / window_scale_factor
        } else {
            1.0 / window_scale_factor
        };
        let scale = match event.unit {
            MouseScrollUnit::Line => WHEEL_LINE_HEIGHT_PX,
            MouseScrollUnit::Pixel => pixel_scale,
        };
        // No global flip here (WP-4): the instant path flips per
        // candidate view from its config, and phased pans never flip.
        let delta = Vec2::new(event.x, -event.y) * scale;

        // `Started` always opens a pan (on the innermost consumer);
        // `Moved`/`Ended`/`Canceled` only continue one that is already open,
        // so a stray `Ended`/`Canceled` without an active pan falls through to
        // the instant path (with the phased scaling above, since winit only
        // sends those phases for trackpad pans).
        let pan_event = event.unit == MouseScrollUnit::Pixel
            && (event.phase == TouchPhase::Started || active_pan.is_some());

        if pan_event {
            match event.phase {
                TouchPhase::Started => {
                    if active_pan.is_none() && !candidates_built {
                        fill_wheel_candidates(&mut candidates_buf, &views, &parents);
                        candidates_built = true;
                    }
                    let target = active_pan
                        .or_else(|| innermost_wheel_target(&candidates_buf, &mut views, &configs));
                    let mut handled = false;
                    let mut pan_leftover = Vec2::ZERO;
                    let mut pan_source_direction = AxisDirection::Down;
                    if let Some(target) = target
                        && let Ok((_, mut tracker)) = pans.get_mut(target)
                    {
                        // Reversed views negate the pan delta (WP-4,
                        // unified on `AxisDirection` in WP-3/SCROLL-04).
                        pan_source_direction = pan_direction(&views, &configs, target);
                        let delta = pan_source_direction.offset_delta_for_wheel(delta);
                        tracker.active = true;
                        tracker.samples.clear();
                        tracker.samples.push((now_secs, delta));
                        handled = true;
                        // A pan is a new scroll activity: it replaces any
                        // running coast (apply_user_offset stops momentum).
                        // The unconsumed remainder hands off to ancestors
                        // (WP-5), like the drag path — or distributes
                        // coordinator-first when the target is a
                        // `NestedScrollCoordinator` inner (WP-10).
                        pan_leftover = apply_pan_delta(
                            target,
                            delta,
                            pan_source_direction,
                            &mut views,
                            &configs,
                            &coordinators,
                        );
                    }
                    if handled {
                        if let Some(target) = target {
                            forward_pan_leftover(
                                target,
                                pan_leftover,
                                pan_source_direction,
                                &mut views,
                                &configs,
                                &parents,
                            );
                        }
                        continue;
                    }
                    // No pan-capable target (host-built state without a
                    // tracker): fall through to the instant path below.
                }
                TouchPhase::Moved => {
                    let Some(target) = active_pan else { continue };
                    let source_direction = pan_direction(&views, &configs, target);
                    let delta = source_direction.offset_delta_for_wheel(delta);
                    if let Ok((_, mut tracker)) = pans.get_mut(target) {
                        let cumulative =
                            tracker.samples.last().map_or_default(|sample| sample.1) + delta;
                        tracker.samples.push((now_secs, cumulative));
                        while tracker.samples.len() > DRAG_VELOCITY_HISTORY_SIZE {
                            tracker.samples.remove(0);
                        }
                    }
                    let pan_leftover = apply_pan_delta(
                        target,
                        delta,
                        source_direction,
                        &mut views,
                        &configs,
                        &coordinators,
                    );
                    forward_pan_leftover(
                        target,
                        pan_leftover,
                        source_direction,
                        &mut views,
                        &configs,
                        &parents,
                    );
                    continue;
                }
                TouchPhase::Ended => {
                    let Some(target) = active_pan else { continue };
                    let source_direction = pan_direction(&views, &configs, target);
                    let delta = source_direction.offset_delta_for_wheel(delta);
                    let mut pan_leftover = Vec2::ZERO;
                    if let Ok((_, mut tracker)) = pans.get_mut(target) {
                        let cumulative =
                            tracker.samples.last().map_or_default(|sample| sample.1) + delta;
                        tracker.samples.push((now_secs, cumulative));
                        while tracker.samples.len() > DRAG_VELOCITY_HISTORY_SIZE {
                            tracker.samples.remove(0);
                        }
                        if delta != Vec2::ZERO {
                            pan_leftover = apply_pan_delta(
                                target,
                                delta,
                                source_direction,
                                &mut views,
                                &configs,
                                &coordinators,
                            );
                        }
                        if let Ok((_, mut state, _)) = views.get_mut(target) {
                            seed_pan_fling(&mut state, &mut tracker, now_secs, reduced_motion);
                        }
                    }
                    forward_pan_leftover(
                        target,
                        pan_leftover,
                        source_direction,
                        &mut views,
                        &configs,
                        &parents,
                    );
                    continue;
                }
                TouchPhase::Canceled => {
                    let Some(target) = active_pan else { continue };
                    if let Ok((_, mut tracker)) = pans.get_mut(target) {
                        // Flutter cancels to `goBallistic(0)`: no fling.
                        tracker.active = false;
                        tracker.samples.clear();
                    }
                    continue;
                }
            }
        }

        // Instant path (`pointerScroll`): phase-less pixel deltas and all
        // line notches. A non-pan event also abandons any half-finished pan
        // without seeding it.
        if let Some(pan) = active_pan
            && let Ok((_, mut tracker)) = pans.get_mut(pan)
        {
            tracker.active = false;
            tracker.samples.clear();
        }
        if delta == Vec2::ZERO {
            continue;
        }

        if !candidates_built {
            fill_wheel_candidates(&mut candidates_buf, &views, &parents);
            candidates_built = true;
        }
        let mut remaining = delta;
        // Coordinator distribution (WP-10/SCROLL-07): when the
        // innermost eligible hovered view is a
        // `NestedScrollCoordinator` inner, the whole event distributes
        // through the coordinator table (header first towards the end,
        // inners first towards the start) instead of the legacy
        // innermost-first chain below. Input over the outer only (the
        // inner not hovered) never engages it and keeps the legacy
        // single-view path.
        let mut handled_by_coordinator = false;
        let coordinator_trigger = candidates_buf
            .iter()
            .filter(|(_, _, hovered)| *hovered)
            .map(|(_, entity, _)| *entity)
            .find(|entity| {
                coordinators
                    .iter()
                    .any(|coordinator| coordinator.is_inner(*entity))
                    && views.get(*entity).is_ok_and(|(_, state, _)| {
                        (state.should_accept_user_offset() || !state.has_measured_extents())
                            && state.physics.allows_user_scrolling()
                    })
            });
        if let Some(trigger) = coordinator_trigger
            && let Some(coordinator) = coordinators
                .iter()
                .find(|coordinator| coordinator.is_inner(trigger))
                .map(|coordinator| (*coordinator).clone())
        {
            let (flip, direction) = configs.get(trigger).map_or_else(
                |_| {
                    (
                        keys.as_ref().is_some_and(|keys| {
                            keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight)
                        }),
                        views
                            .get(trigger)
                            .map_or(AxisDirection::Down, |(_, state, _)| {
                                AxisDirection::from_axis_and_reverse(state.axis, false)
                            }),
                    )
                },
                |view_config| {
                    let axis = views
                        .get(trigger)
                        .map_or(ScrollAxis::Vertical, |(_, state, _)| state.axis);
                    (
                        keys.as_ref()
                            .is_some_and(|keys| view_config.axis_flip_held(keys)),
                        view_config.axis_direction_for(axis),
                    )
                },
            );
            let effective = {
                let value = if flip {
                    Vec2::new(remaining.y, remaining.x)
                } else {
                    remaining
                };
                direction.offset_delta_for_wheel(value)
            };
            let snapshots: Vec<(Entity, NestedScrollSnapshot)> = std::iter::once(coordinator.outer)
                .chain(coordinator.inners.iter().copied())
                .filter_map(|member| {
                    views
                        .get(member)
                        .map(|(_, state, _)| (member, NestedScrollSnapshot::from_state(state)))
                        .ok()
                })
                .collect();
            for (member, allocation) in distribute(effective, &coordinator, &snapshots) {
                let Ok((_, mut state, _)) = views.get_mut(member) else {
                    continue;
                };
                if !state.physics.allows_user_scrolling() {
                    continue;
                }
                if state.has_measured_extents() && !state.should_accept_user_offset() {
                    continue;
                }
                let member_direction = configs.get(member).map_or_else(
                    |_| AxisDirection::from_axis_and_reverse(state.axis, false),
                    |config| config.axis_direction_for(state.axis),
                );
                let requested = if member_direction.is_reversed() == direction.is_reversed() {
                    allocation
                } else {
                    -allocation
                };
                // `pointerScroll` semantics, per member: stopped
                // momentum, exact clamped consumption, no seeding.
                state.stop_momentum();
                let _ = state.scroll_by(requested);
            }
            handled_by_coordinator = true;
        }
        if !handled_by_coordinator {
            for (_, entity, hovered) in &*candidates_buf {
                if !hovered {
                    continue;
                }
                let Ok((_, mut state, _)) = views.get_mut(*entity) else {
                    continue;
                };
                if !state.physics.allows_user_scrolling() {
                    // Flutter's `_receivedPointerSignal` returns without registering
                    // when `shouldAcceptUserOffset` is false (e.g.
                    // `NeverScrollableScrollPhysics`), so the signal propagates to
                    // the next ancestor Listener instead of being trapped here.
                    continue;
                }
                // Registration gate (WP-5): a measured fits-content view does
                // not accept user offsets (`shouldAcceptUserOffset`), so the
                // event passes through it untouched — the same gate the drag
                // start applies. Unmeasured views keep the permissive
                // historical behaviour (`scroll_by` still clamps per axis,
                // and the leftover below forwards whatever it rejects).
                if state.has_measured_extents() && !state.should_accept_user_offset() {
                    continue;
                }
                // Per-view transform (WP-4): the view's `pointerAxisModifiers`
                // flip the axes for mouse-wheel input (never for phased
                // pans, which do not reach this path), and the view's
                // `AxisDirection` (SCROLL-04/WP-3 — explicit direction,
                // else axis + `reverse`) applies the wheel sign. Views
                // without a config keep the historical Shift/flip default
                // on their own axis.
                let (flip, direction) = configs.get(*entity).map_or_else(
                    |_| {
                        (
                            keys.as_ref().is_some_and(|keys| {
                                keys.pressed(KeyCode::ShiftLeft)
                                    || keys.pressed(KeyCode::ShiftRight)
                            }),
                            AxisDirection::from_axis_and_reverse(state.axis, false),
                        )
                    },
                    |view_config| {
                        (
                            keys.as_ref()
                                .is_some_and(|keys| view_config.axis_flip_held(keys)),
                            view_config.axis_direction_for(state.axis),
                        )
                    },
                );
                let transform = |value: Vec2| {
                    let value = if flip {
                        Vec2::new(value.y, value.x)
                    } else {
                        value
                    };
                    direction.offset_delta_for_wheel(value)
                };
                let effective = transform(remaining);
                // Per-axis distribution (WP-5): this view consumes the part
                // of its scroll-axis delta that `scroll_by` actually applies
                // (the clamped target moving), except that bouncing physics
                // rubber-consumes its whole scroll-axis share — the
                // `leftover_after` stop condition. The unconsumed remainder
                // stays in `remaining` and is offered to the next candidate
                // (the next ancestor), so nested views chain instead of
                // trapping. Components along axes this view does not scroll
                // on likewise survive in `remaining`.
                let trapped = state.axis.mask(effective);
                if trapped == Vec2::ZERO {
                    continue;
                }
                // Wheel input takes over from a running drag fling, and the delta
                // applies directly with no ballistic seeding (Flutter
                // `pointerScroll`): a notch moves exactly the consumed distance.
                state.stop_momentum();
                let consumed = state.scroll_by(effective);
                let after = leftover_after(trapped, consumed, state.axis, state.physics);
                // The transform is its own inverse (swap and negate commute
                // and square to identity), so the consumed part maps back
                // into the untransformed remaining delta.
                remaining -= transform(trapped - after);
                if remaining == Vec2::ZERO {
                    break;
                }
            }
        }
    }
}

/// The [`AxisDirection`] a pan target scrolls along: its config's
/// resolved direction for its state axis (SCROLL-04/WP-3), falling
/// back to the non-reversed derivation for config-less or
/// state-less targets.
fn pan_direction(
    views: &Query<(
        Entity,
        &mut ScrollViewState,
        Option<&RelativeCursorPosition>,
    )>,
    configs: &Query<&ScrollConfig>,
    target: Entity,
) -> AxisDirection {
    let axis = views
        .get(target)
        .map_or(ScrollAxis::Vertical, |(_, state, _)| state.axis);
    configs.get(target).map_or_else(
        |_| AxisDirection::from_axis_and_reverse(axis, false),
        |config| config.axis_direction_for(axis),
    )
}

/// Applies one pan-step `delta` (already in `source_direction`'s
/// offset space) to `target` and returns the leftover for
/// [`forward_pan_leftover`]: the legacy single-view application, or —
/// when `target` is a [`NestedScrollCoordinator`] inner (WP-10) —
/// the coordinator distribution ([`distribute`], applied through
/// `apply_user_offset` like a drag), which consumes the whole step
/// inside the coordinator set and reports no leftover.
#[allow(
    clippy::too_many_arguments,
    reason = "the wheel system's own query set, forwarded whole to the handoff"
)]
fn apply_pan_delta(
    target: Entity,
    delta: Vec2,
    source_direction: AxisDirection,
    views: &mut Query<(
        Entity,
        &mut ScrollViewState,
        Option<&RelativeCursorPosition>,
    )>,
    configs: &Query<&ScrollConfig>,
    coordinators: &Query<&NestedScrollCoordinator>,
) -> Vec2 {
    if let Some(coordinator) = coordinators
        .iter()
        .find(|coordinator| coordinator.is_inner(target))
    {
        let snapshots: Vec<(Entity, NestedScrollSnapshot)> = std::iter::once(coordinator.outer)
            .chain(coordinator.inners.iter().copied())
            .filter_map(|member| {
                views
                    .get(member)
                    .map(|(_, state, _)| (member, NestedScrollSnapshot::from_state(state)))
                    .ok()
            })
            .collect();
        let plan = distribute(delta, coordinator, &snapshots);
        for (member, allocation) in plan {
            let Ok((_, mut state, _)) = views.get_mut(member) else {
                continue;
            };
            if !state.physics.allows_user_scrolling() || !state.should_accept_user_offset() {
                continue;
            }
            let member_direction = configs.get(member).map_or_else(
                |_| AxisDirection::from_axis_and_reverse(state.axis, false),
                |config| config.axis_direction_for(state.axis),
            );
            let requested = if member_direction.is_reversed() == source_direction.is_reversed() {
                allocation
            } else {
                -allocation
            };
            let _ = state.apply_user_offset(requested);
        }
        return Vec2::ZERO;
    }
    match views.get_mut(target) {
        Ok((_, mut state, _)) => {
            let result = state.apply_user_offset(delta);
            leftover_after(delta, result.consumed, state.axis, state.physics)
        }
        Err(_) => Vec2::ZERO,
    }
}

/// Forwards a trackpad pan's unconsumed remainder from `target` up its
/// ancestor chain (WP-5 nested handoff, innermost first). Ancestors
/// receive it through `apply_user_offset` in their own reverse
/// convention; no fling is seeded on them — the pan target's release
/// velocity (see [`seed_pan_fling`]) stays leading, exactly like a drag.
#[allow(
    clippy::too_many_arguments,
    reason = "the wheel system's own query set, forwarded whole to the handoff"
)]
fn forward_pan_leftover(
    target: Entity,
    leftover: Vec2,
    source_direction: AxisDirection,
    views: &mut Query<(
        Entity,
        &mut ScrollViewState,
        Option<&RelativeCursorPosition>,
    )>,
    configs: &Query<&ScrollConfig>,
    parents: &Query<&ChildOf>,
) {
    if leftover == Vec2::ZERO {
        return;
    }
    let chain = ancestor_chain(target, parents);
    let _ = forward_leftover_with(&chain, leftover, |ancestor, leftover| {
        let (_, mut state, _) = views.get_mut(ancestor).ok()?;
        if !state.physics.allows_user_scrolling() || !state.should_accept_user_offset() {
            return Some(Vec2::ZERO);
        }
        let ancestor_reverse = configs.get(ancestor).map_or_else(
            |_| AxisDirection::from_axis_and_reverse(state.axis, false).is_reversed(),
            |config| config.axis_direction_for(state.axis).is_reversed(),
        );
        let requested = if ancestor_reverse == source_direction.is_reversed() {
            leftover
        } else {
            -leftover
        };
        let result = state.apply_user_offset(requested);
        let after = leftover_after(requested, result.consumed, state.axis, state.physics);
        let consumed = requested - after;
        Some(if ancestor_reverse == source_direction.is_reversed() {
            consumed
        } else {
            -consumed
        })
    });
}

/// Seeds the ballistic coast at the end of a trackpad pan from the tracked
/// cumulative pan deltas, through the same per-axis fling gates as a drag
/// release (minimum/maximum fling velocity and travelled distance). The pan
/// delta is already in scroll-offset sign convention (wheel-down moves the
/// offset forward), so the tracked velocity seeds directly. Reduced motion
/// never seeds: the view stops with the fingers.
fn seed_pan_fling(
    state: &mut ScrollViewState,
    tracker: &mut ScrollPanTracker,
    now_secs: f32,
    reduced_motion: bool,
) {
    let samples = std::mem::take(&mut tracker.samples);
    tracker.active = false;
    if reduced_motion {
        return;
    }
    let estimate = estimate_velocity(&samples, now_secs);
    let candidate = state.axis.mask(estimate.velocity);
    let min_fling = state.physics.min_fling_velocity();
    let max_fling = state.physics.max_fling_velocity(state.deceleration_rate);
    // Trackpad pans gate on the estimate's window offset like a drag
    // release (Flutter `isFlingGesture`); a trackpad is not a precise
    // pointer for hit-slop purposes (`computeHitSlop` returns the touch
    // slop for the trackpad kind, `gestures/events.dart:2550-2562`), so
    // the min distance is the 18 px touch slop constant — unless a
    // policy `minFlingDistance` override is materialized on the state
    // (SCROLL-01).
    let min_distance = state.effective_min_fling_distance(DRAG_SLOP_PX);
    state.scroll_velocity = Vec2::new(
        fling_axis_velocity(
            candidate.x,
            0.0,
            estimate.offset.x,
            min_distance,
            min_fling,
            max_fling,
            now_secs,
            f32::NEG_INFINITY,
        ),
        fling_axis_velocity(
            candidate.y,
            0.0,
            estimate.offset.y,
            min_distance,
            min_fling,
            max_fling,
            now_secs,
            f32::NEG_INFINITY,
        ),
    );
    // A fresh pan-fling seed starts a new ballistic activity (S-15).
    state.reset_rubber_band_decision();
}

/// Fills `buf` with the innermost-first hover order of the scroll views:
/// `(hierarchy depth, entity, hovered)`, deepest first. Called lazily on
/// the first event of a frame that needs the ordering; the buffer is a
/// reused `Local` so eventful frames do not allocate either.
fn fill_wheel_candidates(
    buf: &mut Vec<(usize, Entity, bool)>,
    views: &Query<(
        Entity,
        &mut ScrollViewState,
        Option<&RelativeCursorPosition>,
    )>,
    parents: &Query<&ChildOf>,
) {
    buf.clear();
    buf.extend(views.iter().map(|(entity, _state, cursor)| {
        (
            hierarchy_depth(entity, parents),
            entity,
            cursor.is_none_or(|hover| hover.cursor_over || hover.normalized.is_none()),
        )
    }));
    buf.sort_unstable_by_key(|(depth, _, _)| Reverse(*depth));
}

/// The innermost hovered view that allows user scrolling, or `None`.
///
/// Used to place a trackpad pan: like the instant wheel path, the deepest
/// hovered scrollable claims the gesture and ancestors never see it.
fn innermost_wheel_target(
    candidates: &[(usize, Entity, bool)],
    views: &mut Query<(
        Entity,
        &mut ScrollViewState,
        Option<&RelativeCursorPosition>,
    )>,
    configs: &Query<&ScrollConfig>,
) -> Option<Entity> {
    candidates.iter().find_map(|(_, entity, hovered)| {
        if !hovered {
            return None;
        }
        let (_, state, _) = views.get_mut(*entity).ok()?;
        if !state.physics.allows_user_scrolling() {
            return None;
        }
        // Measured fits-content views do not accept the pan either
        // (`shouldAcceptUserOffset` registration gate, WP-5).
        if state.has_measured_extents() && !state.should_accept_user_offset() {
            return None;
        }
        // Trackpad pans respect the view's `dragDevices` (WP-4); views
        // without a config accept every device.
        if configs
            .get(*entity)
            .is_ok_and(|config| !config.drag_devices.contains(ScrollDragDevice::TrackpadPan))
        {
            return None;
        }
        Some(*entity)
    })
}

/// Counts the ancestors of `entity` so nested scroll views can be processed innermost-first.
fn hierarchy_depth(entity: Entity, parents: &Query<&ChildOf>) -> usize {
    let mut depth = 0_usize;
    let mut current = entity;
    while let Ok(child_of) = parents.get(current) {
        depth = depth.saturating_add(1);
        current = child_of.parent();
        if depth >= MAX_HIERARCHY_DEPTH {
            break;
        }
    }
    depth
}

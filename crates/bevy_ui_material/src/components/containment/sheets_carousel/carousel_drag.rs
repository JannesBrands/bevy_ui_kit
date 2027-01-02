//! Carousel drag, snapping, parallax, and tap/keyboard paging handling.

use super::carousel::{
    CAROUSEL_ANIMATE_TO_ITEM_CURVE_POINTS, CAROUSEL_ANIMATE_TO_ITEM_SECS,
    CAROUSEL_FLING_VELOCITY_DP_S, CAROUSEL_NOMINAL_VIEWPORT_DP, Md3CarouselDragTracker,
    Md3CarouselItemIndex, Md3CarouselState,
};
use super::carousel_window::normalized_offset_for;
use super::carousel_wrap::nearest_in_cycle;
use crate::components::containment::axis_dominant;
use crate::core::events::{
    Activate, Md3CarouselAnimateToItem, Md3CarouselIndexChanged, Md3CarouselItemTapped,
};
use crate::core::layout::Md3ScrollViewport;
use crate::f32_to_usize;
use crate::foundations::theme::Md3Theme;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, EntityCommands, Query, Res, ResMut};
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::math::Vec2;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerId;
use bevy::time::Time;
use bevy_ui_foundation::{
    AnimatedTransformState, DragCompetition, EasingCurve, GestureConfig, GesturePointerKind,
    PointerSpace, ScrollConfig, ScrollViewState, compute_slops,
};

/// Returns the main-axis extent the carousel should resolve item
/// extents against (the measured width, or height for a vertical
/// carousel; the nominal fallback when unmeasured).
pub(super) fn carousel_viewport_extent(viewport: &Md3ScrollViewport, vertical: bool) -> f32 {
    let measured = if vertical {
        viewport.viewport_size.y
    } else {
        viewport.viewport_size.x
    };
    if measured > 0.0 {
        measured
    } else {
        CAROUSEL_NOMINAL_VIEWPORT_DP
    }
}

/// Projects a drag vector onto the carousel's main axis.
///
/// The returned primary value is the signed travel along the scroll
/// axis (finger space): dragging towards the leading edge is
/// negative, away from it positive — flipped when `reverse` is set
/// (Flutter `reverse`, `carousel.dart:146`, packs items from the
/// trailing edge, so the same finger motion moves the logical
/// offset the other way). The cross value is the other component.
pub(super) const fn project_drag(distance: Vec2, vertical: bool, reverse: bool) -> (f32, f32) {
    let (primary, cross) = if vertical {
        (distance.y, distance.x)
    } else {
        (distance.x, distance.y)
    };
    if reverse {
        (-primary, cross)
    } else {
        (primary, cross)
    }
}

/// Refreshes the primitives scroll extents from the logical carousel state
/// so `animate_to`/`jump_to` clamp against the main-axis extent the
/// caller resolved; the foundation axis follows the carousel axis.
pub(super) const fn sync_carousel_scroll_extents(
    state: &Md3CarouselState,
    viewport_width: f32,
    scroll: &mut ScrollViewState,
) {
    scroll.axis = state.effective_axis();
    // Infinite carousels report an unbounded content extent so the
    // foundation never clamps the modulo-cycle offset back into the
    // finite content range (Flutter's max scroll offset is infinite,
    // `carousel.dart:1277-1279`).
    let content_main = if state.infinite {
        f32::INFINITY
    } else {
        state.content_width(viewport_width)
    };
    scroll.content_extent = state.main_vec(content_main);
    scroll.viewport_extent = state.main_vec(viewport_width.max(0.0));
}

/// Retargets the per-item parallax springs at the shifts for the state's
/// current (target) scroll offset.
///
/// [`Md3CarouselState::parallax_shift`] was previously dead code — computed
/// but never applied to an item. Items in parallax layouts now carry an
/// [`AnimatedTransformState`] whose x spring chases the shift (as a fraction
/// of the item extent, since `UiTransform` translations are percentages),
/// so the page animation and the parallax drift settle together.
pub(super) fn retarget_carousel_parallax(
    carousel: Entity,
    state: &Md3CarouselState,
    viewport_width: f32,
    children: &Query<&Children>,
    indices: &Query<&Md3CarouselItemIndex>,
    transforms: &mut Query<&mut AnimatedTransformState>,
) {
    if state.parallax <= 0.0 || !state.layout.supports_parallax() {
        return;
    }
    let Ok(items) = children.get(carousel) else {
        return;
    };
    for &item in items {
        let Ok(index) = indices.get(item) else {
            continue;
        };
        // Per-item divisor: flex-sized items have variable extents,
        // uniform sizings answer the same value for every index.
        let extent = state.item_extent_at(index.0, viewport_width);
        if extent <= 0.0 {
            continue;
        }
        let fraction = state.parallax_shift(index.0, viewport_width) / extent;
        if let Ok(mut transform) = transforms.get_mut(item) {
            let previous = transform.offset_value().unwrap_or(Vec2::ZERO);
            let target = if state.is_vertical() {
                Vec2::new(previous.x, fraction)
            } else {
                Vec2::new(fraction, previous.y)
            };
            transform.set_target_offset(target);
        }
    }
}

/// Resets the carousel drag bookkeeping at the start of a gesture.
///
/// The drag anchors at the *rendered* offset (which may still be animating
/// towards the previous page), not at the logical target.
pub(super) fn reset_carousel_drag(
    carousel: Entity,
    carousels: &mut Query<(
        &Md3CarouselState,
        &mut Md3CarouselDragTracker,
        Option<&ScrollViewState>,
    )>,
    uncontested: bool,
) {
    if let Ok((state, mut tracker, scroll)) = carousels.get_mut(carousel) {
        tracker.start_offset = scroll.map_or(state.scroll_offset, |scroll| {
            state.main_extent_of(scroll.offset)
        });
        tracker.velocity.reset();
        tracker.pending = 0.0;
        tracker.accepted = false;
        tracker.uncontested = uncontested;
        tracker.accept_distance = 0.0;
    }
}

/// Fires [`Md3CarouselIndexChanged`] when the active index moved
/// between `previous` and `current` — the crate's `onIndexChanged`
/// delivery point (Flutter `_handleScroll`, `carousel.dart:574-586`).
/// Empty carousels never report (no leading item exists).
pub(super) fn fire_carousel_index_changed(
    commands: &mut Commands,
    carousel: Entity,
    previous: usize,
    current: usize,
    item_count: usize,
) {
    if item_count > 0 && previous != current {
        commands.trigger(Md3CarouselIndexChanged {
            entity: carousel,
            index: current,
        });
    }
}

/// Moves the carousel state, its scroll viewport, and the animated scroll
/// state with an in-flight drag.
///
/// `Md3CarouselState::scroll_offset` is the logical offset,
/// `Md3ScrollViewport::offset` the host-desired input, and
/// `ScrollViewState::offset` the rendered offset the page animations start
/// from; writing all three in one place keeps them from drifting apart.
/// A live drag jumps the rendered offset (cancelling any
/// running page animation) and records a windowed fling velocity.
pub(super) fn apply_carousel_drag(
    carousel: Entity,
    drag: &PointerDrag,
    space: &PointerSpace<'_>,
    time: Option<&Time>,
    hit_slop: f32,
    carousels: &mut Query<(
        &mut Md3CarouselState,
        &mut Md3CarouselDragTracker,
        &mut Md3ScrollViewport,
        &mut ScrollViewState,
    )>,
    commands: &mut Commands,
) -> bool {
    let Ok((mut state, mut tracker, mut viewport, mut scroll)) = carousels.get_mut(carousel) else {
        return false;
    };
    // Only axis-consistent drags are consumed: a cross-axis-dominant
    // drag (a scroll gesture over the carousel) is left to its other
    // consumer. The drag sign stays physical (the finger-following
    // main-axis distance) in RTL as well — the laid-out row/column is
    // physical in this backend, so flipping the sign would move the
    // content against the finger. `reverse` does flip it (Flutter
    // `reverse`, `carousel.dart:146`).
    let vertical = state.is_vertical();
    let distance = space.to_dp(drag.distance);
    let (primary_dp, cross_dp) = project_drag(distance, vertical, state.reverse);
    if !axis_dominant(primary_dp, cross_dp) {
        return false;
    }
    let (delta_primary, _) = project_drag(space.to_dp(drag.delta), vertical, state.reverse);
    // Velocity samples record every axis-consistent sample from the
    // press, including pre-acceptance ones (Flutter's tracker), so
    // the release fling is seeded exactly as before (#390).
    if let Some(time) = time {
        tracker.velocity.record(-delta_primary, time.delta_secs());
    }
    // #390: contested drags drop everything up to and including the
    // acceptance sample (Flutter `DragStartBehavior.start`); only
    // post-acceptance increments move the carousel. Uncontested
    // drags keep the full press-relative distance (the previous
    // behaviour, which is also the uncontested Flutter result).
    let effective_primary = if tracker.uncontested {
        primary_dp
    } else if tracker.accepted {
        primary_dp - tracker.accept_distance
    } else {
        tracker.pending += delta_primary;
        if tracker.pending.abs() > hit_slop {
            tracker.accepted = true;
            tracker.accept_distance = primary_dp;
            0.0
        } else {
            return false;
        }
    };
    let width = carousel_viewport_extent(&viewport, vertical);
    let next = normalized_offset_for(&state, tracker.start_offset - effective_primary, width);
    state.scroll_offset = next;
    // Flutter's `_CarouselViewState._handleScroll` fires `onIndexChanged`
    // as soon as `_CarouselPosition.leadingItem` changes during the
    // scroll itself (`carousel.dart`, `_handleScroll`/`leadingItem`
    // getters in the Flutter reference), so the active index follows
    // the truncated leading item mid-drag instead of only changing
    // when the release settles.
    let previous_index = state.active_index;
    state.active_index = state.leading_index(width);
    let item_count = state.item_count;
    let current_index = state.active_index;
    viewport.offset = state.main_vec(next);
    sync_carousel_scroll_extents(&state, width, &mut scroll);
    let _ = scroll.jump_to(state.main_vec(next));
    fire_carousel_index_changed(
        commands,
        carousel,
        previous_index,
        current_index,
        item_count,
    );
    true
}

/// Moves the roving tab stop to `active_index`.
///
/// Exactly the active item's surface carries [`TabIndex(0)`];
/// siblings carry no `TabIndex` and stay out of tab traversal
/// (every item keeps its focus ring for pointer focus). Called on
/// tap paging, drag settlement, and keyboard paging so the single
/// tab stop always follows the active page. WP-28-1/F38: the index
/// lives on the slot wrapper, the focus target on its surface
/// child button.
pub(super) fn sync_carousel_roving_tabindex(
    carousel: Entity,
    active_index: usize,
    children: &Query<&Children>,
    indices: &Query<&Md3CarouselItemIndex>,
    commands: &mut Commands,
) {
    let Ok(items) = children.get(carousel) else {
        return;
    };
    // A looping row can hold copies of an item: one takes the tab stop.
    let mut taken = false;
    for &slot in items {
        let Ok(index) = indices.get(slot) else {
            continue;
        };
        let Some(surface) = children
            .get(slot)
            .ok()
            .and_then(|surfaces| surfaces.iter().next().copied())
        else {
            continue;
        };
        if index.0 == active_index && !taken {
            taken = true;
            commands.entity(surface).insert(TabIndex(0));
        } else {
            commands.entity(surface).remove::<TabIndex>();
        }
    }
}

/// Settles a finished carousel drag onto an item boundary.
///
/// The snap target is computed in **item units**, exactly like Flutter's
/// `CarouselScrollPhysics._getTargetPixels` (`carousel.dart` in the
/// Flutter reference, lines 1505-1531): the released offset divided by
/// the item pitch, plus a half-item bias when the release velocity
/// exceeds [`CAROUSEL_FLING_VELOCITY_DP_S`], rounded to the nearest
/// item. A quarter-viewport drag on the multi-browse layout is
/// ≈0.62 pitch, so it already commits to the next item even without a
/// fling — rounding in viewport-page units instead (the `PageView`
/// analogy) would wrongly settle it back onto the starting page.
/// The rendered offset then animates to the target over a
/// remaining-distance-proportional slice of the 300 ms page duration
/// (`Curves.ease`) instead of jumping. `Md3CarouselState` carries the
/// logical target immediately; the viewport/scroll layers catch up.
pub(super) fn finish_carousel_drag(
    carousel: Entity,
    end: &PointerDragEnd,
    space: &PointerSpace<'_>,
    theme: Option<&Md3Theme>,
    carousels: &mut Query<(
        &mut Md3CarouselState,
        &Md3CarouselDragTracker,
        &mut Md3ScrollViewport,
        &mut ScrollViewState,
    )>,
    children: &Query<&Children>,
    indices: &Query<&Md3CarouselItemIndex>,
    transforms: &mut Query<&mut AnimatedTransformState>,
    commands: &mut Commands,
) {
    let Ok((mut state, tracker, viewport, mut scroll)) = carousels.get_mut(carousel) else {
        return;
    };
    let vertical = state.is_vertical();
    let width = carousel_viewport_extent(&viewport, vertical);
    // A cross-axis-dominant release never paginates: the carousel settles
    // back onto the page it started the gesture from.
    let (primary_dp, cross_dp) = project_drag(space.to_dp(end.distance), vertical, state.reverse);
    let dominant = axis_dominant(primary_dp, cross_dp);
    // Release from the travel the drag actually applied (#390):
    // contested drags discarded everything up to acceptance, so the
    // settled position is `primary_dp` minus the acceptance distance
    // (and a drag that never accepted settles at its start), not the
    // raw press-relative distance.
    let effective_primary = if !dominant || (!tracker.uncontested && !tracker.accepted) {
        0.0
    } else if tracker.uncontested {
        primary_dp
    } else {
        primary_dp - tracker.accept_distance
    };
    let released = normalized_offset_for(&state, tracker.start_offset - effective_primary, width);
    let velocity = if dominant {
        tracker.velocity.velocity_dp_s
    } else {
        0.0
    };
    let pitch = state.item_pitch(width);
    let leading = if state.layout.aligns_center() {
        (width.max(0.0) - state.item_extent(width)).max(0.0) / 2.0
    } else {
        0.0
    };
    let nearest_index = |offset: f32| {
        if pitch > 0.0 && state.item_count > 0 {
            state.wrapped_index(f32_to_usize(((offset + leading) / pitch).round().max(0.0)))
        } else {
            state.active_index
        }
    };
    let (target_offset, target_index) = if state.snap {
        // Item-unit snap, mirroring Flutter's
        // `CarouselScrollPhysics._getTargetPixels` (`carousel.dart`
        // lines 1505-1531 in the Flutter reference): absolute released
        // pixels divided by the item pitch, a half-item fling bias in
        // item units when the release velocity exceeds tolerance, then
        // rounded to the nearest item. A non-dominant (vertical)
        // release has zero velocity and the drag-start offset as its
        // released position, so it settles back onto the start item.
        let index = if state.item_count == 0 {
            0
        } else if pitch > 0.0 {
            let fling_bias = if velocity > CAROUSEL_FLING_VELOCITY_DP_S {
                0.5
            } else if velocity < -CAROUSEL_FLING_VELOCITY_DP_S {
                -0.5
            } else {
                0.0
            };
            let items = (released + leading) / pitch + fling_bias;
            state.wrapped_index(f32_to_usize(items.round().max(0.0)))
        } else {
            nearest_index(released)
        };
        (state.offset_for_index(index, width), index)
    } else {
        (released, nearest_index(released))
    };
    let previous_index = state.active_index;
    let item_count = state.item_count;
    state.scroll_offset = target_offset;
    state.active_index = target_index;
    sync_carousel_scroll_extents(&state, width, &mut scroll);
    scroll.offset = state.main_vec(released);
    let reduced_motion = theme.is_some_and(|theme| theme.reduced_motion);
    // Infinite targets live in the same modulo cycle as the release,
    // so the remaining travel is the shorter way around the cycle.
    let remaining = if state.infinite {
        let cycle = state.cycle_extent(width);
        let direct = (target_offset - released).abs();
        if cycle > 0.0 {
            direct.min(cycle - direct)
        } else {
            direct
        }
    } else {
        (target_offset - released).abs()
    };
    let duration_secs = if reduced_motion {
        0.0
    } else if pitch > 0.0 {
        (remaining / pitch * CAROUSEL_ANIMATE_TO_ITEM_SECS)
            .clamp(0.080, CAROUSEL_ANIMATE_TO_ITEM_SECS)
    } else {
        CAROUSEL_ANIMATE_TO_ITEM_SECS
    };
    let rendered_target = if state.infinite {
        nearest_in_cycle(released, target_offset, state.cycle_extent(width))
    } else {
        target_offset
    };
    scroll.animate_to(
        state.main_vec(rendered_target),
        duration_secs,
        EasingCurve::Cubic(CAROUSEL_ANIMATE_TO_ITEM_CURVE_POINTS),
    );
    retarget_carousel_parallax(carousel, &state, width, children, indices, transforms);
    sync_carousel_roving_tabindex(carousel, target_index, children, indices, commands);
    fire_carousel_index_changed(commands, carousel, previous_index, target_index, item_count);
}
/// Pages the carousel to `index` (tap or keyboard) over the
/// Flutter `animateToItem` defaults (300 ms, `Curves.ease`) and
/// moves the roving tab stop onto the newly active item.
pub(super) fn activate_carousel_page(
    carousel_entity: Entity,
    index: usize,
    theme: Option<&Md3Theme>,
    carousels: &mut Query<(
        &mut Md3CarouselState,
        &mut Md3ScrollViewport,
        &mut ScrollViewState,
    )>,
    children: &Query<&Children>,
    indices: &Query<&Md3CarouselItemIndex>,
    transforms: &mut Query<&mut AnimatedTransformState>,
    commands: &mut Commands,
) {
    activate_carousel_page_timed(
        carousel_entity,
        index,
        CAROUSEL_ANIMATE_TO_ITEM_SECS,
        EasingCurve::Cubic(CAROUSEL_ANIMATE_TO_ITEM_CURVE_POINTS),
        false,
        theme,
        carousels,
        children,
        indices,
        transforms,
        commands,
    );
}

/// Pages the carousel to `index` with an explicit duration/curve.
///
/// With `use_controller_target` this is the
/// `Md3CarouselAnimateToItem` delivery path (Flutter
/// `CarouselController.animateToItem`, `carousel.dart:1958-1983`):
/// flex-weighted targets step by first-child extents via
/// [`Md3CarouselState::controller_target_offset`] (the target item
/// occupies the max slot with `consumeMaxWeight`), the active
/// index becomes the leading item at the target, and infinite
/// carousels always scroll forward to the next occurrence of the
/// target in the cycle (`_adjustForInfiniteCycle`,
/// `carousel.dart:2022-2038`). Without it (tap/keyboard) the
/// existing `set_active` semantics apply unchanged. Either way a
/// changed active index fires `Md3CarouselIndexChanged`.
#[allow(
    clippy::too_many_arguments,
    reason = "observer-style paging entry mirroring the other carousel handlers (state/viewport/scroll queries plus animation parameters)"
)]
pub(super) fn activate_carousel_page_timed(
    carousel_entity: Entity,
    index: usize,
    duration_secs: f32,
    curve: EasingCurve,
    use_controller_target: bool,
    theme: Option<&Md3Theme>,
    carousels: &mut Query<(
        &mut Md3CarouselState,
        &mut Md3ScrollViewport,
        &mut ScrollViewState,
    )>,
    children: &Query<&Children>,
    indices: &Query<&Md3CarouselItemIndex>,
    transforms: &mut Query<&mut AnimatedTransformState>,
    commands: &mut Commands,
) {
    let Ok((mut state, viewport, mut scroll)) = carousels.get_mut(carousel_entity) else {
        return;
    };
    if state.item_count == 0 {
        return;
    }
    let width = carousel_viewport_extent(&viewport, state.is_vertical());
    let previous_index = state.active_index;
    let item_count = state.item_count;
    let rendered_target = if use_controller_target {
        let clamped = index.min(item_count - 1);
        let target = normalized_offset_for(
            &state,
            state.controller_target_offset(clamped, width),
            width,
        );
        state.scroll_offset = target;
        state.active_index = if state.has_flex_weights() {
            state.leading_index(width)
        } else {
            state.wrapped_index(clamped)
        };
        // Infinite animateToItem always scrolls forward to the
        // next occurrence of the target within the cycle
        // (`carousel.dart:2022-2038`); the logical offset stays
        // inside the cycle.
        if state.infinite {
            let cycle = state.cycle_extent(width);
            let current = state.main_extent_of(scroll.offset);
            if cycle > 0.0 {
                let cycle_start = (current / cycle).floor() * cycle;
                let same_cycle = cycle_start + target;
                if same_cycle >= current {
                    same_cycle
                } else {
                    same_cycle + cycle
                }
            } else {
                target
            }
        } else {
            target
        }
    } else {
        state.set_active(index, width);
        if state.infinite {
            let current = state.main_extent_of(scroll.offset);
            nearest_in_cycle(current, state.scroll_offset, state.cycle_extent(width))
        } else {
            state.scroll_offset
        }
    };
    let active_index = state.active_index;
    sync_carousel_scroll_extents(&state, width, &mut scroll);
    let reduced_motion = theme.is_some_and(|theme| theme.reduced_motion);
    scroll.animate_to(
        state.main_vec(rendered_target),
        if reduced_motion {
            0.0
        } else {
            duration_secs.max(0.0)
        },
        curve,
    );
    retarget_carousel_parallax(
        carousel_entity,
        &state,
        width,
        children,
        indices,
        transforms,
    );
    sync_carousel_roving_tabindex(carousel_entity, active_index, children, indices, commands);
    fire_carousel_index_changed(
        commands,
        carousel_entity,
        previous_index,
        active_index,
        item_count,
    );
}

/// Pages the carousel when an arrow key reaches a focused item.
///
/// Registered on every item (like the radio group's per-button observer)
/// and on the root as a fallback for items without the per-item observer.
/// Keys follow the scroll axis: horizontal arrows on a horizontal
/// carousel (right is forward in LTR, backward in RTL), up/down on a
/// vertical one; `reverse` flips the forward sign and `infinite` wraps
/// the target index. The roving tab stop and keyboard focus both move
/// to the newly active item. Unlike drags — whose sign stays physical,
/// following the finger — keyboard paging is logical, so it mirrors in RTL.
///
/// `focused_entity` cannot identify the item at the root: as an entity
/// event bubbles, Bevy rewrites the `#[event_target]` field to the
/// entity currently being notified (the carousel root), so the handler
/// resolves the item from the original event target first, then the
/// (possibly already rewritten) focused entity, then the [`InputFocus`]
/// resource. A successful page stops propagation, so the per-item and
/// root registrations never both fire for one key press.
pub(super) fn on_carousel_focused_input(
    mut input: On<FocusedInput<KeyboardInput>>,
    theme: Option<Res<Md3Theme>>,
    focus: Option<ResMut<InputFocus>>,
    parents: Query<&ChildOf>,
    mut carousels: Query<(
        &mut Md3CarouselState,
        &mut Md3ScrollViewport,
        &mut ScrollViewState,
    )>,
    children: Query<&Children>,
    indices: Query<&Md3CarouselItemIndex>,
    mut transforms: Query<&mut AnimatedTransformState>,
    mut commands: Commands,
) {
    let event = &input.event().input;
    if event.state != ButtonState::Pressed || event.repeat {
        return;
    }
    let focused_from_resource = focus.as_deref().and_then(InputFocus::get);
    let candidates = [
        Some(input.original_event_target()),
        Some(input.focused_entity),
        focused_from_resource,
    ];
    // WP-28-1/F38: the focused entity is the surface button; its
    // slot wrapper (one level up) carries the item index and the
    // carousel root (two levels up). Climb from the candidate so
    // both the surface target and a legacy slot target resolve.
    let resolved = candidates.into_iter().find_map(|candidate| {
        let mut current = candidate?;
        for _ in 0..3 {
            if let Ok(index) = indices.get(current) {
                let index = index.0;
                if let Ok(parent) = parents.get(current) {
                    let carousel_entity = parent.parent();
                    if carousels.get(carousel_entity).is_ok() {
                        return Some((carousel_entity, index));
                    }
                }
            }
            current = parents.get(current).ok()?.parent();
        }
        None
    });
    let Some((carousel_entity, current)) = resolved else {
        return;
    };
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    let Ok((state, _, _)) = carousels.get(carousel_entity) else {
        return;
    };
    if state.item_count == 0 {
        return;
    }
    // Axis-aware keys (Flutter `scrollDirection`, `carousel.dart:145`):
    // a vertical carousel pages on Up/Down only, a horizontal one on
    // Left/Right (mirrored in RTL); `reverse` flips the forward sign
    // on the main axis in both orientations.
    let logical_forward = if state.is_vertical() {
        match event.key_code {
            KeyCode::ArrowDown => true,
            KeyCode::ArrowUp => false,
            _ => return,
        }
    } else {
        match event.key_code {
            KeyCode::ArrowRight => !rtl,
            KeyCode::ArrowLeft => rtl,
            _ => return,
        }
    };
    let forward = logical_forward ^ state.reverse;
    let next = if forward {
        if state.infinite {
            (current + 1) % state.item_count
        } else {
            (current + 1).min(state.item_count - 1)
        }
    } else if state.infinite {
        (current + state.item_count - 1) % state.item_count
    } else {
        current.saturating_sub(1)
    };
    if next == current {
        return;
    }
    input.propagate(false);
    activate_carousel_page(
        carousel_entity,
        next,
        theme.as_deref(),
        &mut carousels,
        &children,
        &indices,
        &mut transforms,
        &mut commands,
    );
    if let Some(mut focus) = focus
        && let Ok(items) = children.get(carousel_entity)
    {
        // Focus lands on the surface button inside the matching
        // slot (WP-28-1/F38), where the roving tab stop also sits.
        for &slot in items {
            if indices.get(slot).is_ok_and(|index| index.0 == next)
                && let Ok(surfaces) = children.get(slot)
                && let Some(surface) = surfaces.iter().next().copied()
            {
                focus.set(surface, FocusCause::Navigated);
                break;
            }
        }
    }
}
/// #390: decide once per drag whether anything on the
/// hit→carousel path competes (the carousel's own per-item tap
/// observers make most drags contested, like Flutter's permanent
/// `InkWell` overlay). `always_keep_slop` on the carousel's scroll
/// config forces the contested path.
fn carousel_drag_uncontested(
    hit: Entity,
    pointer_id: PointerId,
    carousel: Entity,
    configs: &Query<&ScrollConfig>,
    competition: &DragCompetition<'_, '_>,
) -> bool {
    !configs
        .get(carousel)
        .is_ok_and(|config| config.always_keep_slop)
        && competition.is_uncontested(hit, carousel, pointer_id)
}

/// Resolves the pointer-kind hit slop for a carousel drag: gesture
/// defaults layered with the carousel's per-view overrides.
fn carousel_hit_slop_px(
    carousel: Entity,
    kind: GesturePointerKind,
    configs: &Query<&ScrollConfig>,
    config: Option<&GestureConfig>,
) -> f32 {
    let default_config = GestureConfig::default();
    let slops = compute_slops(kind, config.unwrap_or(&default_config));
    configs.get(carousel).map_or(slops.hit, |view_config| {
        view_config.resolve_slops(kind, slops.hit, slops.pan).0
    })
}

/// Installs the carousel-level drag observers on the root.
///
/// Pointer drags on an item bubble to the carousel; the observers move the
/// state machine and the scroll viewport together. Only axis-consistent
/// (horizontal-dominant) drags are consumed with `propagate(false)`.
/// The drag-start (decision + reset, #390) and drag (travel
/// application) observers, split out of
/// [`install_carousel_root_observers`] to keep it readable.
fn install_carousel_drag_observers(entity: &mut EntityCommands<'_>, carousel_entity: Entity) {
    entity.observe(
        move |start: On<PointerDragStart>,
              mut carousels: Query<(
            &Md3CarouselState,
            &mut Md3CarouselDragTracker,
            Option<&ScrollViewState>,
        )>,
              configs: Query<&ScrollConfig>,
              competition: DragCompetition<'_, '_>| {
            let uncontested = carousel_drag_uncontested(
                start.original_event_target(),
                start.pointer.id,
                carousel_entity,
                &configs,
                &competition,
            );
            reset_carousel_drag(carousel_entity, &mut carousels, uncontested);
        },
    );
    entity.observe(
        move |mut drag: On<PointerDrag>,
              time: Option<Res<Time>>,
              configs: Query<&ScrollConfig>,
              config: Option<Res<GestureConfig>>,
              mut carousels: Query<(
            &mut Md3CarouselState,
            &mut Md3CarouselDragTracker,
            &mut Md3ScrollViewport,
            &mut ScrollViewState,
        )>,
              mut commands: Commands,
              space: PointerSpace| {
            let kind = GesturePointerKind::from_pointer_id(drag.pointer.id);
            let hit_slop = carousel_hit_slop_px(carousel_entity, kind, &configs, config.as_deref());
            if apply_carousel_drag(
                carousel_entity,
                &drag,
                &space,
                time.as_deref(),
                hit_slop,
                &mut carousels,
                &mut commands,
            ) {
                drag.propagate(false);
            }
        },
    );
}

pub(super) fn install_carousel_root_observers(
    entity: &mut EntityCommands<'_>,
    carousel_entity: Entity,
) {
    install_carousel_drag_observers(entity, carousel_entity);
    // Programmatic `animateToItem`/`jumpToItem` requests
    // (Flutter `CarouselController`, `carousel.dart:1958-1983`):
    // the root observer is the delivery point, so hosts trigger
    // `Md3CarouselAnimateToItem` on the carousel entity.
    entity.observe(
        move |request: On<Md3CarouselAnimateToItem>,
              theme: Option<Res<Md3Theme>>,
              mut carousels: Query<(
            &mut Md3CarouselState,
            &mut Md3ScrollViewport,
            &mut ScrollViewState,
        )>,
              children: Query<&Children>,
              indices: Query<&Md3CarouselItemIndex>,
              mut transforms: Query<&mut AnimatedTransformState>,
              mut commands: Commands| {
            let request = *request.event();
            activate_carousel_page_timed(
                carousel_entity,
                request.index,
                request.duration_secs,
                request.curve,
                true,
                theme.as_deref(),
                &mut carousels,
                &children,
                &indices,
                &mut transforms,
                &mut commands,
            );
        },
    );
    entity.observe(
        move |end: On<PointerDragEnd>,
              theme: Option<Res<Md3Theme>>,
              mut carousels: Query<(
            &mut Md3CarouselState,
            &Md3CarouselDragTracker,
            &mut Md3ScrollViewport,
            &mut ScrollViewState,
        )>,
              children: Query<&Children>,
              indices: Query<&Md3CarouselItemIndex>,
              mut transforms: Query<&mut AnimatedTransformState>,
              mut commands: Commands,
              space: PointerSpace| {
            finish_carousel_drag(
                carousel_entity,
                &end,
                &space,
                theme.as_deref(),
                &mut carousels,
                &children,
                &indices,
                &mut transforms,
                &mut commands,
            );
        },
    );
}

/// Installs the per-item observers: drag-end re-observation and tap paging.
///
/// The stock `Button` observer consumes `PointerDragEnd` with
/// `propagate(false)` (`bevy_ui_widgets-0.20.1/src/button.rs:116-121`), so
/// the carousel-level observer would never see the end of a drag that
/// started on an item. Observing on the item as well covers that case
/// without double-settling (the event stops at the item).
pub(super) fn install_carousel_item_observers(
    item: &mut EntityCommands<'_>,
    carousel_entity: Entity,
    index: usize,
) {
    item.observe(
        move |end: On<PointerDragEnd>,
              theme: Option<Res<Md3Theme>>,
              mut carousels: Query<(
            &mut Md3CarouselState,
            &Md3CarouselDragTracker,
            &mut Md3ScrollViewport,
            &mut ScrollViewState,
        )>,
              children: Query<&Children>,
              indices: Query<&Md3CarouselItemIndex>,
              mut transforms: Query<&mut AnimatedTransformState>,
              mut commands: Commands,
              space: PointerSpace| {
            finish_carousel_drag(
                carousel_entity,
                &end,
                &space,
                theme.as_deref(),
                &mut carousels,
                &children,
                &indices,
                &mut transforms,
                &mut commands,
            );
        },
    );
    // Keyboard paging is observed on the item itself (like the radio
    // group's per-button `FocusedInput` observer): `FocusedInput` is an
    // entity event whose `focused_entity` target is rewritten to each
    // ancestor as it bubbles, so at the carousel root the original item
    // is only reachable via the original event target. Observing here
    // keeps the item in hand; a successful page stops propagation, so
    // the root observer never double-pages.
    item.observe(on_carousel_focused_input);
    // Tapping an item pages it into the active slot over 300 ms with
    // `Curves.ease`, matching Flutter's `CarouselController.animateToItem`
    // (`carousel.dart:1958-1961`). WP-27-2/F28: the tap also reports
    // `Md3CarouselItemTapped` (Flutter `onTap`, `carousel.dart:428-438`)
    // for every activation — including taps on the already-active
    // item and the `enableSplash: false` gesture path.
    item.observe(
        move |_: On<Activate>,
              theme: Option<Res<Md3Theme>>,
              mut carousels: Query<(
            &mut Md3CarouselState,
            &mut Md3ScrollViewport,
            &mut ScrollViewState,
        )>,
              children: Query<&Children>,
              indices: Query<&Md3CarouselItemIndex>,
              mut transforms: Query<&mut AnimatedTransformState>,
              mut commands: Commands| {
            commands.trigger(Md3CarouselItemTapped {
                entity: carousel_entity,
                index,
            });
            activate_carousel_page(
                carousel_entity,
                index,
                theme.as_deref(),
                &mut carousels,
                &children,
                &indices,
                &mut transforms,
                &mut commands,
            );
        },
    );
}

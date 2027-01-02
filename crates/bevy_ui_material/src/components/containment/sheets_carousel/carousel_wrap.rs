//! Looping of an infinite carousel (#412).
//!
//! Flutter's infinite sliver has no end: item `v` is child `v % n` and the
//! edge items are squeezed like in a finite carousel. Here the offset
//! stays one number and every slot is placed relative to it, modulo the
//! length of the materialized items. When the viewport is longer than one
//! cycle less an item, further copies of the items fill it.

use super::carousel::Md3CarouselState;
use crate::{f32_to_usize, usize_to_f32};

/// Extent of item `index` plus its trailing gap.
fn pitch_of(state: &Md3CarouselState, index: usize, viewport: f32) -> f32 {
    let extent = if state.has_flex_weights() {
        state.morphing_item_extent_at(index, viewport)
    } else {
        state.item_extent_at(index, viewport)
    };
    extent + state.gap_dp.max(0.0)
}

/// Length of one cycle and the longest item in it.
fn cycle_of(state: &Md3CarouselState, viewport: f32) -> (f32, f32) {
    (0..state.item_count)
        .map(|index| pitch_of(state, index, viewport))
        .fold((0.0, 0.0_f32), |(sum, longest), pitch| {
            (sum + pitch, longest.max(pitch))
        })
}

/// How often the items have to be materialized to fill the viewport.
pub(super) fn wrap_copies(state: &Md3CarouselState, viewport: f32) -> usize {
    let (cycle, longest) = cycle_of(state, viewport);
    if !state.infinite || cycle <= 0.0 {
        return 1;
    }
    f32_to_usize(((viewport.max(0.0) + longest) / cycle).ceil()).max(1)
}

/// Where the slot of copy `copy` of item `index` starts, seen from the
/// leading edge of a viewport scrolled by `offset`. The item under the
/// leading edge gets a start at or before zero.
pub(super) fn wrapped_start(
    state: &Md3CarouselState,
    index: usize,
    copy: usize,
    offset: f32,
    viewport: f32,
) -> f32 {
    let (cycle, _) = cycle_of(state, viewport);
    let total = cycle * usize_to_f32(wrap_copies(state, viewport));
    if total <= 0.0 {
        return 0.0;
    }
    let prefix: f32 = (0..index)
        .map(|before| pitch_of(state, before, viewport))
        .sum();
    let start = (usize_to_f32(copy).mul_add(cycle, prefix) - offset).rem_euclid(total);
    // Half a dp of slack keeps an item that just left at the far end.
    if start > total - pitch_of(state, index, viewport) + 0.5 {
        start - total
    } else {
        start
    }
}

/// The offset equal to `target` modulo `cycle` that is the shortest way
/// from `current`, without going below zero.
pub(super) fn nearest_in_cycle(current: f32, target: f32, cycle: f32) -> f32 {
    if cycle <= 0.0 {
        return target;
    }
    let forward = (target - current).rem_euclid(cycle);
    if forward > cycle / 2.0 && current + forward - cycle >= 0.0 {
        current + forward - cycle
    } else {
        current + forward
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::containment::sheets_carousel::Md3CarouselLayout;

    fn state(count: usize) -> Md3CarouselState {
        let mut state = Md3CarouselState::new(Md3CarouselLayout::MultiBrowse).with_infinite(true);
        state.item_count = count;
        state.gap_dp = 0.0;
        state.sizing = crate::components::containment::Md3CarouselSizing::ItemExtent(120.0);
        state
    }

    #[test]
    fn a_short_cycle_is_repeated() {
        assert_eq!(wrap_copies(&state(3), 312.0), 2);
        assert_eq!(wrap_copies(&state(5), 312.0), 1);
    }

    #[test]
    fn items_before_the_leading_edge_move_to_the_end() {
        let state = state(5);
        // Scrolled to the last item: item 0 follows it.
        assert_eq!(wrapped_start(&state, 4, 0, 480.0, 312.0), 0.0);
        assert_eq!(wrapped_start(&state, 0, 0, 480.0, 312.0), 120.0);
        // Half an item on: item 4 straddles the leading edge.
        assert_eq!(wrapped_start(&state, 4, 0, 540.0, 312.0), -60.0);
    }

    #[test]
    fn paging_takes_the_short_way() {
        assert_eq!(nearest_in_cycle(480.0, 0.0, 600.0), 600.0);
        assert_eq!(nearest_in_cycle(600.0, 480.0, 600.0), 480.0);
        // Backwards would go below zero.
        assert_eq!(nearest_in_cycle(0.0, 480.0, 600.0), 480.0);
    }
}

//! Item extents of a list section with their start offsets.

use super::sliver::{sane_extent, sane_offset};
use std::ops::Range;

/// Start of every item, followed by the end of the last one. Negative and
/// non-finite extents count as `0.0`.
pub(super) fn item_edges(extents_px: impl ExactSizeIterator<Item = f32>) -> Vec<f32> {
    let mut edges_px = Vec::with_capacity(extents_px.len() + 1);
    let mut end = 0.0_f32;
    edges_px.push(end);
    for extent in extents_px {
        end += sane_extent(extent);
        edges_px.push(end);
    }
    edges_px
}

/// Items between `edges_px` that intersect the window
/// `window_start..window_end`, without empty items at both ends. A window
/// behind the last item gives an empty range at the end of the list.
pub(super) fn items_in_window(
    edges_px: &[f32],
    window_start: f32,
    window_end: f32,
) -> Range<usize> {
    let start_value = sane_offset(window_start).max(0.0);
    let end_value = sane_offset(window_end).max(0.0);
    let count = edges_px.len().saturating_sub(1);
    if count == 0 || end_value <= start_value {
        return 0..0;
    }
    // The first edge past the window start ends the first visible item.
    let first = edges_px
        .partition_point(|&edge| edge <= start_value)
        .saturating_sub(1);
    let mut end = edges_px
        .partition_point(|&edge| edge < end_value)
        .min(count)
        .max(first);
    while end > first + 1 && edges_px[end] <= edges_px[end - 1] {
        end -= 1;
    }
    first..end
}

/// Main-axis extents of the items of a list, with the start offset of each
/// item.
///
/// The offsets are summed once on creation, so a lookup does not have to
/// walk the whole list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SliverItemExtents {
    extents_px: Vec<f32>,
    /// Start of every item, followed by the end of the last one.
    edges_px: Vec<f32>,
}

impl SliverItemExtents {
    /// Creates the extents of a list. Negative and non-finite values count
    /// as `0.0`.
    #[must_use]
    pub fn new(mut extents_px: Vec<f32>) -> Self {
        for extent in &mut extents_px {
            *extent = sane_extent(*extent);
        }
        let edges_px = item_edges(extents_px.iter().copied());
        Self {
            extents_px,
            edges_px,
        }
    }

    /// Number of items.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.extents_px.len()
    }

    /// Whether the list has no items.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.extents_px.is_empty()
    }

    /// Extent of item `index`, or `None` behind the last item.
    #[must_use]
    pub fn extent_px(&self, index: usize) -> Option<f32> {
        self.extents_px.get(index).copied()
    }

    /// Start offset of item `index`, or the total extent behind the last
    /// item.
    #[must_use]
    pub fn start_px(&self, index: usize) -> f32 {
        self.edges_px
            .get(index)
            .copied()
            .unwrap_or_else(|| self.total_px())
    }

    /// Sum of all extents.
    #[must_use]
    pub fn total_px(&self) -> f32 {
        self.edges_px.last().copied().unwrap_or(0.0)
    }

    /// Items that intersect the window `window_start..window_end`, without
    /// empty items at both ends.
    #[must_use]
    pub fn window_range(&self, window_start: f32, window_end: f32) -> Range<usize> {
        items_in_window(&self.edges_px, window_start, window_end)
    }
}

#[cfg(test)]
mod tests {
    use super::SliverItemExtents;

    #[test]
    fn starts_and_total_follow_the_sanitized_extents() {
        let items = SliverItemExtents::new(vec![10.0, f32::NAN, -5.0, 30.0]);
        assert_eq!(
            [0, 1, 2, 3, 4, 9].map(|index| items.start_px(index)),
            [0.0, 10.0, 10.0, 10.0, 40.0, 40.0]
        );
        assert_eq!(items.extent_px(1), Some(0.0));
        assert_eq!(items.extent_px(4), None);
        assert!(
            SliverItemExtents::default()
                .window_range(0.0, 10.0)
                .is_empty()
        );
    }

    /// The range is the same as the one of a walk over all items.
    #[test]
    fn window_range_matches_a_scan() {
        let extents = [0.0, 10.0, 0.0, 20.0, 5.0, 0.0, 0.0, 15.0, 0.0];
        let items = SliverItemExtents::new(extents.to_vec());
        for start in -2_i16..56 {
            for end in -2_i16..60 {
                let (from, to) = (f32::from(start), f32::from(end));
                let visible: Vec<usize> = (0..extents.len())
                    .filter(|&index| {
                        extents[index] > 0.0
                            && items.start_px(index) < to.max(0.0)
                            && items.start_px(index + 1) > from.max(0.0)
                    })
                    .collect();
                let behind = to > from && from >= items.total_px();
                let expected = match (visible.first(), visible.last()) {
                    (Some(&first), Some(&last)) if to.max(0.0) > from.max(0.0) => first..last + 1,
                    _ if behind => extents.len()..extents.len(),
                    _ => 0..0,
                };
                assert_eq!(items.window_range(from, to), expected, "{from}..{to}");
            }
        }
    }
}

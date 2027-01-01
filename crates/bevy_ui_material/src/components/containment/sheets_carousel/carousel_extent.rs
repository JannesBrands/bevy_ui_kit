//! Squeezing of the edge items of a fixed-extent carousel (#396),
//! Flutter's `_RenderSliverFixedExtentCarousel` (`carousel.dart`,
//! `_buildItemExtent` and `indexToLayoutOffset`).
//!
//! Every item keeps its slot of `extent` in the row, so positions and the
//! scroll range stay as they are. Only the visible part of the first and
//! last visible slot shrinks: margins inside the slot take up the rest.

/// The visible part of one slot, in dp along the scroll axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Md3CarouselSlot {
    /// Empty space before the item.
    pub(super) before: f32,
    /// Extent of the item.
    pub(super) extent: f32,
    /// Empty space after the item.
    pub(super) after: f32,
}

/// Lays out slot `index` of items `extent` long, `gap` apart, in a
/// viewport scrolled by `offset`.
///
/// The first visible item stays at the leading edge and shrinks by what
/// has scrolled off; the last one takes what is left. Neither goes below
/// the viewport's remainder or `shrink`: from there the first one slides
/// out and the last one sticks out.
#[allow(clippy::cast_precision_loss, reason = "item indices are small")]
pub(super) fn fixed_extent_slot(
    offset: f32,
    index: usize,
    viewport: f32,
    extent: f32,
    gap: f32,
    shrink: f32,
) -> Md3CarouselSlot {
    let full = Md3CarouselSlot {
        before: 0.0,
        extent,
        after: 0.0,
    };
    let pitch = extent + gap.max(0.0);
    if !(extent > 0.0 && viewport > 0.0 && offset.is_finite()) {
        return full;
    }
    let offset = offset.max(0.0);
    let floor = (viewport % extent).max(shrink.max(0.0)).min(extent);
    let start = index as f32 * pitch;
    // The first visible slot is the one the leading edge is in.
    if start <= offset && offset < start + pitch {
        let visible = (extent - (offset - start)).max(floor);
        return Md3CarouselSlot {
            before: extent - visible,
            extent: visible,
            after: 0.0,
        };
    }
    let end = offset + viewport;
    if start < end && end <= start + pitch {
        let visible = (end - start).clamp(floor, extent);
        return Md3CarouselSlot {
            before: 0.0,
            extent: visible,
            after: extent - visible,
        };
    }
    full
}

#[cfg(test)]
mod tests {
    use super::{Md3CarouselSlot, fixed_extent_slot};

    fn slot(offset: f32, index: usize) -> Md3CarouselSlot {
        fixed_extent_slot(offset, index, 312.0, 200.0, 0.0, 0.0)
    }

    fn parts(slot: Md3CarouselSlot) -> (f32, f32, f32) {
        (slot.before, slot.extent, slot.after)
    }

    #[test]
    fn at_rest_the_last_item_takes_the_remainder() {
        assert_eq!(parts(slot(0.0, 0)), (0.0, 200.0, 0.0));
        assert_eq!(parts(slot(0.0, 1)), (0.0, 112.0, 88.0));
    }

    #[test]
    fn the_first_item_is_pinned_while_it_shrinks() {
        assert_eq!(parts(slot(60.0, 0)), (60.0, 140.0, 0.0));
        assert_eq!(parts(slot(60.0, 1)), (0.0, 172.0, 28.0));
    }

    #[test]
    fn below_the_remainder_the_first_item_slides_out() {
        assert_eq!(parts(slot(150.0, 0)), (88.0, 112.0, 0.0));
    }
}

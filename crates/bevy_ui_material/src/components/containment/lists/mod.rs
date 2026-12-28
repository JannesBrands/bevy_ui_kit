//! Material Design 3 list containers, list items, and section headers.
//!
//! Lists follow the baseline and expressive list specifications with standard
//! and segmented item shapes. Item heights are minimum heights fixed by the
//! number of text lines: one line is 56 dp, two lines are 72 dp, and three
//! lines are 88 dp; taller content grows the tile past its tier, matching
//! Flutter's `max(targetHeight, contentHeight + 2 * minVerticalPadding)`
//! (`list_tile.dart:1620`).
//!
//! Very long lists can opt into windowing through [`Md3List::virtualized`].
//! The spawned list keeps a
//! [`Md3VirtualListState`](crate::core::layout::Md3VirtualListState) whose
//! visible range only materializes the items that intersect the viewport plus
//! the configured overscan, so 10,000 logical items still cost
//! `O(visible_window)` entities.
//!
//! The window is not a spawn-time snapshot: the containment plugin's
//! virtual-list sync system observes the list's foundation `ScrollViewState`
//! (plus the host
//! [`Md3ScrollViewport`](crate::core::layout::Md3ScrollViewport) input and
//! backend `ScrollPosition`) and recycles the window children whenever
//! the scroll offset (or the measured viewport height) moves,
//! preserving the logical extent with pitch-sized spacers around the
//! materialized items.
//!
//! The root itself is a foundation scroll root (WP-13/SCROLL-17): Material
//! config, drag observers, wheel/drag/fling and notifications all run through
//! `bevy_ui_foundation::scroll`.
//!
//! The list-item text-colour selection transition
//! (`Md3ListItemTextColorTransition`) runs on the foundation `TimedColor`
//! primitive, like banner and avatar.

mod baseline_metrics;
mod container;
mod item;
mod observers;
mod section_header;
mod spec;
mod transition;

pub(crate) use baseline_metrics::sync_md3_list_item_text_baselines_system;
pub use container::Md3List;
pub use item::Md3ListItem;
pub(crate) use item::sync_list_item_disabled_system;
pub use section_header::md_section_header;
pub use spec::{
    LIST_ITEM_BASELINE_FRACTION, LIST_ITEM_END_PADDING_DP, LIST_ITEM_MIN_LEADING_WIDTH_DP,
    LIST_ITEM_MIN_TRAILING_RESERVE_DP, LIST_ITEM_MIN_VERTICAL_PADDING_DP, LIST_ITEM_PADDING_DP,
    LIST_ITEM_SLOT_GAP_DP, LIST_ITEM_START_PADDING_DP, Md3ListItemIndex, Md3ListItemKind,
    Md3ListItemLines, Md3ListItemSpec, Md3ListItemStyle, Md3ListItemTextOffsets, Md3ListState,
    Md3ListTitleAlignment, Md3VisualDensity, ONE_LINE_HEIGHT_DP, SEGMENTED_ITEM_RADIUS_DP,
    THREE_LINE_HEIGHT_DP, TWO_LINE_HEIGHT_DP, list_item_baseline_dp,
};
pub use transition::{Md3ListItemTextColorTransition, animate_md3_list_item_text_colors_system};

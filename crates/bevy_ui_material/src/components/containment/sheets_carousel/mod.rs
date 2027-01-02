//! Material Design 3 bottom sheets, side sheets, and carousels.
//!
//! Bottom sheets dock to the bottom edge with a 28 dp top corner radius,
//! content sizing (with the modal 9/16 cap and optional fraction detents),
//! an opt-in drag handle, and swipe-to-dismiss support. Side sheets dock to
//! the leading or trailing edge and mirror automatically for right-to-left
//! layouts. Carousels implement all six Material Design 3 layouts, including
//! snapping and parallax.

mod bottom_sheet;
mod carousel;
mod carousel_controller;
mod carousel_drag;
mod carousel_extent;
mod carousel_sizing;
mod carousel_window;
mod carousel_wrap;
mod sheet_drag;
mod sheet_interaction;
mod sheet_route;
mod sheet_route_media;
mod sheet_state;
mod side_sheet;

pub use crate::core::events::{
    Md3CarouselAnimateToItem, Md3CarouselIndexChanged, Md3CarouselItemTapped,
};
pub use bottom_sheet::{
    BOTTOM_SHEET_BARRIER_ALPHA, BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP,
    BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP, BOTTOM_SHEET_MODAL_MAX_HEIGHT_RATIO,
    BOTTOM_SHEET_TOP_RADIUS_DP, Md3BottomSheet, Md3BottomSheetClipBehavior,
};
pub use carousel::{
    CAROUSEL_ANIMATE_TO_ITEM_CURVE_POINTS, CAROUSEL_ANIMATE_TO_ITEM_SECS, CAROUSEL_ITEM_RADIUS_DP,
    Md3Carousel, Md3CarouselItemIndex, Md3CarouselLayout, Md3CarouselState,
};
pub use carousel_controller::{
    Md3CarouselController, animate_carousel_to_item, animate_carousel_to_item_timed,
    jump_carousel_to_item,
};
pub use carousel_sizing::{
    MAX_CAROUSEL_FLEX_WEIGHTS, Md3CarouselSizing, morphing_extent_at, resolve_item_extents,
};
pub use carousel_window::{
    CAROUSEL_ITEM_PADDING_DP, CAROUSEL_LAZY_WINDOW_RADIUS, Md3CarouselItemClipBehavior,
    Md3CarouselItemOverlay,
};
pub(crate) use carousel_window::{
    sync_carousel_item_widths_system, sync_carousel_lazy_window_system,
};
pub(crate) use sheet_interaction::on_sheet_pointer_drag_end_fallback;
pub use sheet_interaction::{
    Md3SheetDragEnded, Md3SheetDragStarted, Md3SheetOpened, dismiss_sheet, open_sheet,
};
pub use sheet_route::{
    Md3SheetCompletion, Md3SheetOutcomeReceiver, Md3SheetRoute, Md3SheetRouteOutcome,
    show_modal_bottom_sheet, show_modal_bottom_sheet_with_content,
    show_modal_bottom_sheet_with_outcome_and_content, show_modal_bottom_sheet_with_outcome_channel,
    show_modal_bottom_sheet_with_value, show_modal_bottom_sheet_with_value_and_content,
};
pub(crate) use sheet_route_media::sync_md3_sheet_route_media_query_system;
pub use sheet_state::{
    Md3SheetAnchorPoint, Md3SheetAnimationStyle, Md3SheetDetent, Md3SheetDetents,
    Md3SheetDragHandle, Md3SheetKind, Md3SheetMode, Md3SheetSizing, Md3SheetState,
    Md3SwipeToDismiss, SHEET_DETENT_DISTANCE_DP, SHEET_DISMISS_DISTANCE_DP,
    SHEET_DISMISS_HEIGHT_FRACTION, SHEET_DISMISS_MIN_DISTANCE_DP, SHEET_DISMISS_VELOCITY_DP_S,
    SHEET_ENTER_CURVE_POINTS, SHEET_ENTER_SECS, SHEET_EXIT_CURVE_POINTS, SHEET_EXIT_SECS,
    SHEET_FLING_VELOCITY_DP_S,
};
pub use side_sheet::{
    Md3ResolvedSide, Md3SideSheet, Md3SideSheetPlacement, SIDE_SHEET_MODAL_RADIUS_DP,
};

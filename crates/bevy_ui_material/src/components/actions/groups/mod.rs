//! Grouped Material Design 3 actions: button groups, split buttons, and
//! segmented buttons.
//!
//! Groups are containers whose children are ordinary action surfaces. The
//! container components store their child entities so observers and host
//! applications can update the whole group without walking the hierarchy.

mod button_group;
mod segmented;
mod segmented_group_spawn;
mod segmented_spawn;
mod segmented_style;
mod segmented_sync;
mod segmented_visuals;
mod split_button;
mod toggle_buttons;
mod toggle_buttons_spawn;

pub use button_group::{
    ButtonGroup, Md3ButtonGroup, Md3ButtonGroupEntry, Md3ButtonGroupState,
    md_connected_button_group,
};
pub use segmented::{
    Md3Segment, Md3SegmentItem, Md3SegmentedButton, Md3SegmentedButtonState, Md3SegmentedDirection,
    SEGMENTED_BUTTON_TOUCH_TARGET_DP, SEGMENTED_BUTTON_VISUAL_HEIGHT_DP, SEGMENTED_MIN_WIDTH_DP,
    SegmentedButton,
};
pub use segmented_spawn::md_segmented_button;
pub use segmented_style::{Md3ExpandedInsets, Md3SegmentedStyle};
pub(crate) use segmented_sync::sync_segmented_button_system;
pub(crate) use split_button::sync_split_button_system;
pub use split_button::{Md3SplitButton, Md3SplitButtonState, SplitButton};
pub use toggle_buttons::{
    Md3ToggleButtonCell, Md3ToggleButtonItem, Md3ToggleButtons, ToggleButtons, md_toggle_buttons,
};
pub(crate) use toggle_buttons_spawn::sync_toggle_buttons_system;

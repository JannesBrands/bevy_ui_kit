//! Backend-neutral core primitives shared by every Material Design 3 widget.
//!
//! The core layer owns the data contract: semantic events, interaction and
//! gesture state, state markers, pluggable asset registries, accessibility
//! metadata, and neutral layout specs. Rendering backends translate these
//! types to their own layout and input components without leaking backend
//! types into public widget APIs.

pub mod a11y;
pub mod assets;
pub mod events;
pub(crate) mod form_order;
pub mod interaction;
pub mod layout;
pub mod states;

pub use a11y::{MIN_TOUCH_TARGET_DP, Md3A11yMeta, Md3A11yRole};
pub use assets::{
    FontRole, Md3ButtonIcon, Md3FontFamily, Md3FontRegistry, Md3GeometricFallback, Md3IconGlyph,
    Md3IconId, Md3IconRegistry, Md3IconResolution,
};
pub use events::{
    Activate, DismissReason, Md3CarouselAnimateToItem, Md3CarouselIndexChanged,
    Md3CarouselItemTapped, Md3CheckboxChanged, Md3CheckboxValue, Md3Date, Md3DatePicked,
    Md3Dismissed, Md3MenuCancelled, Md3MenuOpened, Md3MultiSelectionChanged, Md3SearchViewClosed,
    Md3SearchViewOpened, Md3SegmentSelectionChanged, Md3SelectionChanged, Md3SliderChanged,
    Md3TabTapped, Md3TextChanged, Md3TextSubmitted, Md3TimePicked, Md3Toggled,
};
#[allow(
    deprecated,
    reason = "the deprecated Md3ImeState host shim stays re-exported until its planned 0.2.0 removal (found-text-input WP-5/T17)"
)]
pub use interaction::{
    Md3ImeState, Md3InteractionState, Md3LongPress, Md3LongPressable, Md3MouseCursor,
    Md3PointerCursor, Md3ScrolledUnder, Md3TouchGestureState, sync_md3_scrolled_under_system,
};
pub use layout::{Md3LayoutSpec, Md3MeasuredSize, Md3ScrollViewport, Md3VirtualListState};
pub use states::{Md3Disabled, Md3Focused, Md3Pressed, Md3Selected};

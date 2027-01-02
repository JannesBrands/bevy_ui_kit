//! Material Design 3 steppers.
//!
//! [`Md3Stepper`] walks the user through a sequence of steps. The geometry
//! follows Flutter's `Stepper`:
//!
//! * The step marker is a `24 dp` circle with a `1 dp` connector line above and
//!   below it (`stepper.dart:122-132, 470-490`).
//! * The vertical header is padded `24 dp` horizontally, the title block sits
//!   `12 dp` after the marker, and the content below the header is padded
//!   `start: 60, end: 24, bottom: 24` (`stepper.dart:126-132, 778-840`). Every
//!   header reserves both `16 dp` connector segments, including the zero-width
//!   first/last stubs, and the icon carries `8 dp` vertical padding
//!   (`Padding(vertical: 8)`), so each vertical header is
//!   `16 + 8 + 24 + 8 + 16 = 72 dp` (`stepper.dart:480-484, 521-522, 771-778`).
//! * The horizontal header row is `72 dp` high with `24 dp` horizontal padding,
//!   the marker is centred in that row, and the title sits `12 dp` to its right
//!   (`stepper.dart:878-931`). When any step carries a `label`, the row grows
//!   to `104 dp` and each icon gains `24 dp` slots above and below
//!   (`stepper.dart:464-466, 894-905`).
//! * Titles use `bodyLarge`, subtitles `bodySmall`
//!   (`stepper.dart:728-760`).
//! * The active step paints its marker in `primary` with `onPrimary` content;
//!   inactive markers use `onSurface` at 38 %. Error steps use the `error`
//!   role and disabled steps dim to 38 % (`stepper.dart:500-600`).
//!
//! The steps live in a vertical scroll container (Flutter's vertical
//! `ListView` / horizontal content `ListView`, `stepper.dart:844-876,
//! 956-970`) whose physics the builder's `physics(...)` setter chooses.
//!
//! The default Continue/Cancel controls (`stepper.dart:600-678`) are
//! spawned inside every vertical body and once below the horizontal
//! panels; activating them moves the state and emits
//! [`Md3StepContinue`] / [`Md3StepCancelled`].
//!
//! Both buttons are enabled on every step; an app disables them through
//! [`Md3StepperControls`] on the stepper root. A vertical custom-controls
//! entity follows the active body (WP-25-4, NAV-12).
//!
//! A host-built subtree can replace them through the `controlsBuilder`
//! analogue `custom_controls(...)`, and `show_controls(false)` hides them.

mod builder;
mod controls;
mod focus;
mod state;
mod status;
mod transition;
mod widgets;

pub use builder::{Md3Stepper, md_stepper};
pub(crate) use focus::sync_md3_stepper_body_focus_system;
pub use state::{
    Md3Step, Md3StepContent, Md3StepContentSource, Md3StepControlButton, Md3StepControlKind,
    Md3StepHeader, Md3StepState, Md3StepStatus, Md3StepStyle, Md3StepperAxis,
    Md3StepperClipBehavior, Md3StepperConfiguration, Md3StepperControls, Md3StepperScrollView,
    Md3StepperState, Md3StepperSteps, STEPPER_CONNECTOR_LENGTH_DP, STEPPER_CONNECTOR_THICKNESS_DP,
    STEPPER_CONTENT_BOTTOM_DP, STEPPER_CONTENT_END_DP, STEPPER_CONTENT_START_DP,
    STEPPER_CONTROLS_BUTTON_HEIGHT_DP, STEPPER_CONTROLS_BUTTON_PADDING_DP, STEPPER_CONTROLS_GAP_DP,
    STEPPER_CONTROLS_HEIGHT_DP, STEPPER_CONTROLS_RADIUS_DP, STEPPER_CONTROLS_TOP_PADDING_DP,
    STEPPER_CONTROLS_TOTAL_HEIGHT_DP, STEPPER_HEADER_PADDING_DP,
    STEPPER_HORIZONTAL_HEADER_HEIGHT_DP, STEPPER_HORIZONTAL_HEADER_HEIGHT_WITH_LABEL_DP,
    STEPPER_ICON_VERTICAL_PADDING_DP, STEPPER_LABEL_SLOT_HEIGHT_DP, STEPPER_MARKER_SIZE_DP,
    STEPPER_MAX_ICON_SIZE_DP, STEPPER_MIN_ICON_SIZE_DP, STEPPER_TITLE_GAP_DP,
    STEPPER_VERTICAL_HEADER_HEIGHT_DP, stepper_horizontal_header_height,
};
pub(crate) use status::sync_md3_stepper_step_states_system;
pub use transition::{
    Md3StepCancelled, Md3StepContinue, Md3StepOwner, Md3StepTapped, Md3StepperTransition,
    animate_md3_stepper_transitions_system,
};
pub(crate) use transition::{
    repaint_md3_stepper_step_paints_system, sync_stepper_disabled_paints_system,
};

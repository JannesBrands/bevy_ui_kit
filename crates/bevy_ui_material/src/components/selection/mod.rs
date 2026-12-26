//! Material Design 3 selection components.
//!
//! The selection category contains the eight Material Design 3 controls that
//! either toggle a value or pick one from a bounded set:
//!
//! * [`Md3Checkbox`], [`Md3RadioButton`], [`Md3Switch`], and [`Md3Chip`] in
//!   [`toggles`],
//! * [`Md3Slider`] and [`Md3Menu`] in [`sliders_menus`],
//! * [`Md3DatePicker`] and [`Md3TimePicker`] in [`pickers`].
//!
//! Every component exposes a builder plus a headless-safe `spawn` method. The
//! `md_*` helpers are the concise templates intended for application code.

pub mod pickers;
mod runtime;
pub use runtime::Md3SelectionPlugin;
pub mod sliders_menus;
pub mod toggles;

pub use crate::core::events::Md3CheckboxValue;
pub use pickers::{
    DATE_PICKER_CELL_DP, DATE_PICKER_GRID_CELLS, DATE_PICKER_WIDTH_DP, Md3DateChanged,
    Md3DatePicker, Md3DatePickerCompletion, Md3DatePickerEntryMode, Md3DatePickerMode,
    Md3DatePickerSelection, Md3DatePickerState, Md3DateRangePickerCompletion, Md3HourFormat,
    Md3InputDateFormFieldState, Md3InputDatePickerFormField, Md3PickerCancelled,
    Md3PickerDialogOrientation, Md3SelectableRangePredicate, Md3TimePicker,
    Md3TimePickerCompletion, Md3TimePickerMode, Md3TimePickerOrientation, Md3TimePickerState,
    md_date_picker, md_time_picker, show_date_picker, show_date_range_picker, show_time_picker,
    weekday,
};
pub use sliders_menus::{
    MENU_DEFAULT_WIDTH_DP, MENU_DIVIDER_HEIGHT_DP, MENU_ITEM_HEIGHT_DP, Md3DropdownButton,
    Md3DropdownButtonAlignment, Md3DropdownButtonFormField, Md3DropdownButtonFormFieldState,
    Md3DropdownButtonItem, Md3DropdownButtonSelected, Md3DropdownButtonState,
    Md3DropdownCloseBehavior, Md3DropdownCloseRequested, Md3DropdownMenu, Md3DropdownMenuFormField,
    Md3DropdownMenuFormFieldState, Md3DropdownMenuSelected, Md3DropdownMenuState,
    Md3DropdownOpenRequested, Md3Menu, Md3MenuAnchor, Md3MenuBar, Md3MenuBarSection,
    Md3MenuBarState, Md3MenuDensity, Md3MenuItem, Md3MenuKind, Md3MenuState, Md3MenuStyle,
    Md3PopupMenuButton, Md3PopupMenuPosition, Md3ShowValueIndicator, Md3Slider,
    Md3SliderAllowedInteraction, Md3SliderChangeEnd, Md3SliderChangeStart, Md3SliderGeneration,
    Md3SliderKind, Md3SliderOrientation, Md3SliderSize, Md3SliderState, Md3SliderValueBubble,
    Md3SubmenuButton, Md3SubmenuPanel, POPUP_MENU_BUTTON_PADDING_DP, SLIDER_DEFAULT_LENGTH_DP,
    SLIDER_TOUCH_TARGET_DP, md_dropdown_button, md_dropdown_menu, md_menu, md_popup_menu_button,
    md_slider,
};
pub use toggles::{
    ChipLeading, Md3Checkbox, Md3CheckboxListTile, Md3CheckboxState, Md3Chip, Md3ChipBorderOverlay,
    Md3ChipDeleted, Md3ChipKind, Md3ChipState, Md3ListTileControlAffinity, Md3RadioActivation,
    Md3RadioButton, Md3RadioButtonGroup, Md3RadioButtonState, Md3RadioDeselected,
    Md3RadioGroupState, Md3RadioListTile, Md3Switch, Md3SwitchListTile, Md3SwitchState,
    Md3TapTargetSize, SELECTION_INDICATOR_DP, SELECTION_TOUCH_TARGET_DP, md_checkbox, md_chip,
    md_radio_button, md_switch, sync_checkbox_value,
};

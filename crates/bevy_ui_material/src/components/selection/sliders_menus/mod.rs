//! Material Design 3 selection sliders and menus.
//!
//! The slider supports the standard, centered, and range layouts in horizontal
//! or vertical orientation, both continuous and discrete value tracks, five
//! size steps, an optional inset icon, and an optional value label. The menu
//! supports the baseline and vertical expressive densities, standard and
//! vibrant surfaces, nested submenu stacks, gaps, dividers, context menus, and
//! dropdown anchors.
//!
//! Both builders are backend-neutral: they only require `Md3Theme` and a
//! `Commands` handle, so the headless test suite can spawn and inspect them.

mod dropdown;
mod dropdown_button;
mod dropdown_controller;
mod dropdown_form_field;
mod menu;
mod menu_bar;
mod menu_display;
mod menu_events;
mod menu_focus;
mod menu_highlight;
mod menu_portal;
mod menu_state;
mod menu_submenu;
mod slider;
mod slider_advance;
mod slider_bubbles;
mod slider_indicator;
mod slider_keyboard;
mod slider_paint;
mod slider_press;
mod slider_semantics;
mod slider_state;
mod slider_state_ext;
mod slider_stop;
mod slider_systems;

pub use dropdown::{
    Md3DropdownArrow, Md3DropdownLeadingIcon, Md3DropdownMenu, Md3DropdownMenuState,
    md_dropdown_menu,
};
pub(super) use dropdown_button::sync_dropdown_button_state_system;
pub use dropdown_button::{
    Md3DropdownButton, Md3DropdownButtonAlignment, Md3DropdownButtonItem,
    Md3DropdownButtonSelected, Md3DropdownButtonState, md_dropdown_button,
};
pub(super) use dropdown_controller::sync_dropdown_menu_state_system;
pub use dropdown_controller::{
    Md3DropdownCloseBehavior, Md3DropdownCloseRequested, Md3DropdownMenuSelected,
    Md3DropdownOpenRequested,
};
pub(crate) use dropdown_controller::{Md3DropdownFieldOwner, handle_dropdown_menu_nav_key};
pub use dropdown_form_field::{
    Md3DropdownButtonFormField, Md3DropdownButtonFormFieldState, Md3DropdownMenuFormField,
    Md3DropdownMenuFormFieldState,
};
pub(super) use dropdown_form_field::{
    sync_dropdown_button_form_field_system, sync_dropdown_menu_form_field_system,
};
pub use menu::{Md3Menu, md_menu};
pub use menu_bar::{Md3MenuBar, Md3MenuBarSection, Md3MenuBarState, Md3SubmenuButton};
pub(super) use menu_display::sync_menu_display_system;
pub(super) use menu_focus::on_menu_pointer_press_outside;
pub(super) use menu_highlight::sync_menu_highlight_system;
pub use menu_state::{
    MENU_DEFAULT_WIDTH_DP, MENU_DIVIDER_HEIGHT_DP, MENU_ITEM_HEIGHT_DP, Md3MenuAnchor,
    Md3MenuDensity, Md3MenuItem, Md3MenuKind, Md3MenuState, Md3MenuStyle, Md3PopupMenuPosition,
    menu_scaled_padding_dp,
};
pub(super) use menu_submenu::advance_submenu_hover_timers_system;
pub(super) use menu_submenu::sync_submenu_panels_system;
pub use menu_submenu::{
    Md3PopupMenuButton, Md3SubmenuPanel, POPUP_MENU_BUTTON_PADDING_DP, md_popup_menu_button,
};
pub use slider::{Md3Slider, md_slider};
pub(super) use slider_advance::advance_slider_value_indicators_system;
pub use slider_state::{
    Md3ShowValueIndicator, Md3SliderAllowedInteraction, Md3SliderChangeEnd, Md3SliderChangeStart,
    Md3SliderGeneration, Md3SliderKind, Md3SliderOrientation, Md3SliderOverlay, Md3SliderSize,
    Md3SliderState, Md3SliderValueBubble, Md3SliderValueBubbleText, SLIDER_DEFAULT_LENGTH_DP,
    SLIDER_TOUCH_TARGET_DP,
};
pub(super) use slider_stop::sync_slider_track_geometry_system;
pub(super) use slider_systems::sync_slider_native_value_system;

//! Material Design 3 component builders across all 6 official categories (36 components).
//!
//! Each submodule implements one category of the official `m3.material.io` catalog
//! (including M3 Expressive updates). Components share the crate-wide builder
//! contract, automatic 3-layer wiring, and semantic observer events.

pub mod actions;
pub mod communication;
pub mod containment;
pub mod navigation;
pub mod selection;
#[cfg(test)]
mod test_strategies;
pub mod text_inputs;

pub use actions::{
    Md3ActionPaintedSurface, Md3ActionShape, Md3ButtonGroup, Md3ButtonMarker, Md3ButtonShape,
    Md3ButtonSize, Md3ButtonVariant, Md3CommonButton, Md3ExtendedFab, Md3Fab, Md3FabMenu,
    Md3FabMenuState, Md3HoverElevation, Md3IconAlignment, Md3IconButton, Md3SegmentedButton,
    Md3SegmentedButtonState, Md3SplitButton, Md3SplitButtonState, Md3ToggleButtonCell,
    Md3ToggleButtonItem, Md3ToggleButtons, ToggleButtons, ToggleState, md_elevated_button,
    md_filled_button, md_icon_button, md_outlined_button, md_text_button, md_tonal_button,
};
pub use communication::{
    Md3Badge, Md3BadgeAlignment, Md3BadgePhysicalCorner, Md3BadgeState, Md3Banner, Md3BannerAction,
    Md3BannerState, Md3CircleAvatar, Md3CircleAvatarState, Md3CommunicationPlugin,
    Md3LoadingIndicator, Md3LoadingIndicatorState, Md3ProgressIndicator, Md3ProgressState,
    Md3RefreshIndicator, Md3RefreshIndicatorState, Md3RefreshTriggerMode, Md3Snackbar,
    Md3SnackbarAction, Md3SnackbarBehavior, Md3SnackbarBehaviorTag, Md3SnackbarDismissDirection,
    Md3SnackbarEntry, Md3SnackbarQueue, Md3SnackbarTransition, Md3Tooltip,
    Md3TooltipFeedbackRequested, Md3TooltipState, Md3TooltipVisibility,
};
pub use containment::{
    Md3BottomSheet, Md3Card, Md3CardClipBehavior, Md3CardVariant, Md3Carousel,
    Md3CarouselController, Md3CarouselIndexChanged, Md3CarouselLayout, Md3CarouselSizing,
    Md3CarouselState, Md3ContainmentPlugin, Md3DataTable, Md3Dialog, Md3DialogAction,
    Md3DialogActionActivated, Md3DialogAlignment, Md3DialogKind, Md3DialogState, Md3Divider,
    Md3DividerHairline, Md3DividerInset, Md3DividerOrientation, Md3DividerSpec,
    Md3ExpansionPanelList, Md3ExpansionTile, Md3List, Md3ListItem, Md3ListItemLines,
    Md3ListItemSpec, Md3ListState, Md3ListTitleAlignment, Md3ModalScrim, Md3SheetAnimationStyle,
    Md3SheetDetent, Md3SheetKind, Md3SheetMode, Md3SheetState, Md3SideSheet, Md3SimpleDialog,
    Md3SimpleDialogOption, Md3SimpleDialogOptionButton, Md3SimpleDialogSelected, Md3Stepper,
    Md3VisualDensity, md_card, md_data_table, md_dialog, md_expansion_panel_list,
    md_expansion_tile, md_section_header, md_stepper,
};
#[allow(
    deprecated,
    reason = "back-compat re-export of the deprecated geometry resolver"
)]
pub use navigation::{
    Md3AppBar, Md3AppBarAutoLeadingButton, Md3AppBarAutoLeadingKind, Md3AppBarCollapse,
    Md3AppBarLeading, Md3AppBarLeadingContext, Md3AppBarSlots, Md3AppBarState, Md3AppBarTitle,
    Md3AppBarTitleAlignment, Md3AppBarVariant, Md3BackButton, Md3CloseButton, Md3FabAnimator,
    Md3FabLocation, Md3FabVerticalPlacement, Md3NavigationBar, Md3NavigationDestination,
    Md3NavigationDrawer, Md3NavigationDrawerHeader, Md3NavigationDrawerHeaderMarker,
    Md3NavigationLabelBehavior, Md3NavigationPlugin, Md3NavigationRail, Md3NavigationRailIndicator,
    Md3NavigationState, Md3Scaffold, Md3ScaffoldFooterAlignment, Md3ScaffoldFooterDecoration,
    Md3ScaffoldGeometry, Md3ScaffoldMessenger, Md3ScaffoldNoFabSlot, Md3ScaffoldState,
    Md3SliverLinkOptions, Md3TabBarView, Md3Tabs, Md3TabsState, Md3Toolbar, Md3ToolbarOrientation,
    Md3ToolbarSpec, Md3ToolbarStyle, Md3ToolbarVariant, NAVIGATION_DRAWER_HEADER_HEIGHT_DP,
    NAVIGATION_DRAWER_HEADER_INLINE_INSET_DP, NAVIGATION_DRAWER_HEADER_MARGIN_DP,
    NAVIGATION_DRAWER_SETTLE_SECS, NAVIGATION_DRAWER_TILE_PADDING_DP,
    SCAFFOLD_DRAWER_EDGE_DRAG_WIDTH_DP, SCAFFOLD_FAB_MARGIN_DP,
    TABS_PRIMARY_INDICATOR_MIN_WIDTH_DP, back_button_tooltip, close_button_tooltip,
    effective_drawer_edge_drag_width_dp, md_app_bar, md_back_button, md_close_button,
    md_navigation_drawer_header, md_tab_bar_view, md_toolbar, resolve_scaffold_geometry,
    resolve_scaffold_geometry_with_slots,
};
// md-nav WP-29-1 (NAV-03): dedicated BottomAppBar builder and clip type.
pub use navigation::{
    BOTTOM_APP_BAR_NOTCH_MARGIN_DP, Md3BottomAppBar, Md3BottomAppBarClipBehavior, md_bottom_app_bar,
};
pub use selection::{
    ChipLeading, Md3Checkbox, Md3CheckboxListTile, Md3CheckboxState, Md3Chip, Md3ChipBorderOverlay,
    Md3ChipDeleted, Md3ChipKind, Md3ChipState, Md3DatePicker, Md3DatePickerEntryMode,
    Md3DatePickerMode, Md3DatePickerState, Md3DropdownMenu, Md3DropdownMenuState,
    Md3ListTileControlAffinity, Md3Menu, Md3MenuBar, Md3MenuBarSection, Md3MenuBarState,
    Md3MenuKind, Md3MenuState, Md3PickerCancelled, Md3PopupMenuButton, Md3PopupMenuPosition,
    Md3RadioButton, Md3RadioButtonGroup, Md3RadioGroupState, Md3RadioListTile, Md3Slider,
    Md3SliderState, Md3SubmenuButton, Md3SubmenuPanel, Md3Switch, Md3SwitchListTile,
    Md3SwitchState, Md3TimePicker, Md3TimePickerState, md_chip, md_date_picker, md_dropdown_menu,
    md_menu, md_popup_menu_button, md_slider, md_time_picker, show_date_picker,
    show_date_range_picker, show_time_picker,
};
pub use text_inputs::{
    Md3Search, Md3SearchClearButton, Md3SearchState, Md3SearchStyle, Md3SearchViewBarrier,
    Md3SearchViewMotion, Md3SearchViewPanel, Md3TextField, Md3TextFieldClearButton,
    Md3TextFieldHoverLayer, Md3TextFieldMotion, Md3TextFieldState, Md3TextFieldVariant,
    Md3TextInputsPlugin, Md3TextSelectionAction, Md3TextSelectionActionRequested,
    Md3TextSelectionToolbar, Md3TextSelectionToolbarButton,
};

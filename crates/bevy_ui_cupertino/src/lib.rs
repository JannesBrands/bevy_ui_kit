//! Standalone Cupertino (Apple Human Interface Guidelines) UI library for Bevy.
//!
//! ## Interactive samples
//!
//! Every Cupertino foundation and component has an English guide and an
//! interactive WASM demo on the <a href="../../samples/">widget samples
//! site</a> (Cupertino binary: <a href="../../demo/cupertino/">/demo/cupertino/</a>).
//!
//! `bevy_ui_cupertino` is a peer of `bevy_ui_material`: both build solely on the
//! design-system-agnostic [`bevy_ui_foundation`] layer and never on each other.
//! The crate mirrors Flutter's `cupertino` library module by module
//! (upstream: <https://github.com/flutter/flutter>):
//!
//! * [`foundations`] - dynamic colors, theme/text-theme data, focus halo, icons.
//! * [`components`] - actions, selection, navigation, containment, pickers,
//!   text inputs and feedback widgets.
//!
//! [`CupertinoPlugin`] is the drop-in bundle: it registers the theme resource,
//! resolves the semantic color bindings on runtime theme changes, and keeps
//! [`bevy_ui_foundation::UiMotionConfig`] synchronized with
//! [`CupertinoThemeData::reduced_motion`](foundations::theme::CupertinoThemeData).
//!
//! A default theme follows the platform (OS) brightness, Flutter's
//! `brightnessOf` fallback to `platformBrightness`, and pinning
//! `CupertinoThemeData::with_brightness` overrides it.
//!
//! `high_contrast` stays a host flag (Bevy/winit expose no contrast
//! API): feed it on the theme or on
//! [`bevy_ui_foundation::MediaQueryData::high_contrast`] and the
//! appearance sync converges the two.
//!
//! # Quickstart
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//!
//! fn main() {
//!     App::new()
//!         .add_plugins((DefaultPlugins, bevy_ui_cupertino::CupertinoPlugin))
//!         .run();
//! }
//! ```

use bevy::app::{App, Plugin, Update};
use bevy::camera::visibility::InheritedVisibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::input::keyboard::KeyCode;
use bevy::input::{ButtonInput, InputPlugin};
use bevy::input_focus::directional_navigation::{
    DirectionalNavigationMap, DirectionalNavigationPlugin, NavNeighbor,
};
use bevy::input_focus::tab_navigation::{
    NavAction, TabIndex, TabNavigation, TabNavigationError, TabNavigationPlugin,
};
use bevy::input_focus::{
    FocusCause, InputDispatchPlugin, InputFocus, InputFocusPlugin, InputFocusVisible,
};
use bevy::math::CompassOctant;
use bevy::picking::PickingPlugin;
use bevy::ui::UiPlugin;
use bevy::ui_widgets::popover::PopoverPlugin;
use bevy::ui_widgets::{
    ButtonPlugin, CheckboxPlugin, DialogPlugin, ListBoxPlugin, MenuPlugin, ModalDialogPlugin,
    RadioGroupPlugin, ScrollAreaPlugin, ScrollbarPlugin, SliderPlugin, TabPlugin, TextInputPlugin,
};
use bevy::window::{PrimaryWindow, WindowPlugin};
use bevy_ui_foundation::{
    FocusKeyFrameState, FocusSurfaceState, NativeTabNavigationActive, TabGroupGatherable,
};

pub use bevy_ui_foundation as foundation;

pub mod components;
pub mod foundations;

pub use components::CupertinoComponentsPlugin;
pub use components::actions::{
    CupertinoActionsPlugin, CupertinoActivated, CupertinoButton, CupertinoButtonAlignment,
    CupertinoButtonFocusChanged, CupertinoButtonLabel, CupertinoButtonLongPress,
    CupertinoButtonPendingFade, CupertinoButtonSize, CupertinoButtonState, CupertinoButtonVariant,
    CupertinoContextMenu, CupertinoContextMenuAction, CupertinoContextMenuPhase,
    CupertinoContextMenuPreviewBuilder, CupertinoContextMenuPreviewBuilderFn,
    CupertinoContextMenuState, CupertinoContextMenuTrigger, MenuDrag,
    sync_cupertino_button_fonts_system,
};
pub use components::containment::{
    CupertinoActionSheet, CupertinoActionSheetAction, CupertinoActionSheetActionButton,
    CupertinoActionSheetActionLabel, CupertinoActionSheetCancel, CupertinoActionSheetCancelGap,
    CupertinoActionSheetDismissed, CupertinoActionSheetGroup, CupertinoActionSheetLayout,
    CupertinoActionSheetRoot, CupertinoActionSheetState, CupertinoActionSheetText,
    CupertinoActionSheetTextRole, CupertinoAlertDialog, CupertinoAlertDialogDismissed,
    CupertinoAlertDialogRoot, CupertinoAlertDialogState, CupertinoAlertDialogSurface,
    CupertinoAlertDialogText, CupertinoAlertDialogTextRole, CupertinoContainmentPlugin,
    CupertinoDialogAction, CupertinoDialogActionActivated, CupertinoDialogActionButton,
    CupertinoDialogActionDivider, CupertinoDialogActionLabel, CupertinoDialogActionOrientation,
    CupertinoDialogActions, CupertinoDialogActionsScrollView, CupertinoExpansionChanged,
    CupertinoExpansionTile, CupertinoExpansionTileBody, CupertinoExpansionTileChevron,
    CupertinoExpansionTileContent, CupertinoExpansionTileHeader, CupertinoExpansionTileParts,
    CupertinoExpansionTileState, CupertinoExpansionTileText, CupertinoExpansionTileTransitionMode,
    CupertinoFormRow, CupertinoFormRowRoot, CupertinoFormRowText, CupertinoFormRowTextRole,
    CupertinoFormSection, CupertinoFormSectionRoot, CupertinoFormSectionRow,
    CupertinoFormSectionRows, CupertinoFormValidator, CupertinoHairline, CupertinoListSection,
    CupertinoListSectionRoot, CupertinoListSectionRows, CupertinoListSectionText,
    CupertinoListSectionTextRole, CupertinoListSectionVariant, CupertinoListTile,
    CupertinoListTileActivated, CupertinoListTileChevron, CupertinoListTileLeading,
    CupertinoListTileRoot, CupertinoListTileTapCompleted, CupertinoListTileText,
    CupertinoListTileTextRole, CupertinoListTileVariant, CupertinoPopupSurface,
    CupertinoPopupSurfaceRoot, CupertinoSheet, CupertinoSheetDismissReason,
    CupertinoSheetDismissed, CupertinoSheetDragHandle, CupertinoSheetParts, CupertinoSheetRoot,
    CupertinoSheetScrim, CupertinoSheetStack, CupertinoSheetState, CupertinoSheetText,
    CupertinoSheetTextRole,
};
pub use components::content::{CupertinoContentSpawnFn, CupertinoWidgetContent};
pub use components::feedback::{
    CupertinoActivityIndicator, CupertinoActivityIndicatorState, CupertinoActivityTick,
    CupertinoFeedbackPlugin, CupertinoLinearActivityIndicator, CupertinoLinearActivityIndicatorBar,
    CupertinoLinearActivityIndicatorState, CupertinoLinearActivityIndicatorTrack,
    CupertinoRefreshControlState, CupertinoRefreshIndicator, CupertinoRefreshIndicatorMode,
    CupertinoRefreshTriggered, CupertinoScrollbar, CupertinoScrollbarThumb,
    CupertinoScrollbarTrack, CupertinoScrollbarVisibility, CupertinoSliverRefreshControl,
    ScrollbarVisibilityMode, cupertino_scroll_behavior, cupertino_scroll_config,
};
pub use components::navigation::{
    CUPERTINO_DEFAULT_ROUTE_NAME, CupertinoBackRequested, CupertinoBackSwipe,
    CupertinoBackSwipeDecision, CupertinoContent, CupertinoContentText, CupertinoDialogRoute,
    CupertinoModalPopupRoute, CupertinoNavBarBackButton, CupertinoNavBarBackLabel,
    CupertinoNavBarBackdropBlur, CupertinoNavBarBottomMode, CupertinoNavBarCancelButton,
    CupertinoNavBarHairline, CupertinoNavBarIconBox, CupertinoNavBarLargeTitle,
    CupertinoNavBarLargeTitleText, CupertinoNavBarLeading, CupertinoNavBarLeadingButtonKind,
    CupertinoNavBarLeadingKind, CupertinoNavBarMiddle, CupertinoNavBarRow,
    CupertinoNavBarScrollLink, CupertinoNavBarSearchCancel, CupertinoNavBarSearchSection,
    CupertinoNavBarSearchState, CupertinoNavBarSearchToggled, CupertinoNavBarTitle,
    CupertinoNavBarTrailing, CupertinoNavigationBar, CupertinoNavigationBarMarker,
    CupertinoNavigationPlugin, CupertinoNavigator, CupertinoNavigatorMarker,
    CupertinoNavigatorRoutes, CupertinoNavigatorState, CupertinoPageEdgeShadow, CupertinoPageRoute,
    CupertinoPageScaffold, CupertinoPageScaffoldContent, CupertinoPageScaffoldMarker,
    CupertinoPageScaffoldOverlay, CupertinoPageTransition, CupertinoPageTransitionMode,
    CupertinoRoute, CupertinoRouteEntry, CupertinoRouteFactory, CupertinoRouteKind,
    CupertinoRoutePopped, CupertinoRoutePushed, CupertinoRouteReplaced, CupertinoRouteRestoration,
    CupertinoRouteSettings, CupertinoSliverNavigationBar, CupertinoSliverNavigationBarMarker,
    CupertinoStatusBarTap, CupertinoTabBar, CupertinoTabBarHairline, CupertinoTabBarMarker,
    CupertinoTabBarState, CupertinoTabBarTint, CupertinoTabChanged, CupertinoTabContentArea,
    CupertinoTabContentMarker, CupertinoTabItem, CupertinoTabItemEntityIcon, CupertinoTabItemIcon,
    CupertinoTabItemLabel, CupertinoTabItemMarker, CupertinoTabScaffold,
    CupertinoTabScaffoldMarker, CupertinoTabScaffoldPendingTabs, CupertinoTabScaffoldState,
    CupertinoTabTapped, CupertinoTabView, CupertinoTabViewMarker,
    DIALOG_ROUTE_TRANSITION_DURATION_MS, MODAL_BARRIER_DISMISS_LABEL,
    MODAL_POPUP_ROUTE_TRANSITION_DURATION_MS, STATUS_BAR_TAP_DURATION_MS,
    cleanup_popped_cupertino_routes_system, maybe_pop_cupertino_route,
    observe_cupertino_page_transition, pop_cupertino_route, pop_until_named_cupertino_route,
    push_cupertino_dialog_route, push_cupertino_modal_popup_route, push_cupertino_page_route,
    push_named_cupertino_route, push_replacement_cupertino_page_route, remove_cupertino_route,
    restore_cupertino_routes, spawn_cupertino_page_edge_shadow,
    step_cupertino_nav_bar_search_system, sync_cupertino_nav_bar_scroll_system,
};
pub use components::pickers::{
    CupertinoChangeReportingBehavior, CupertinoDateColumn, CupertinoDateOrder, CupertinoDatePicker,
    CupertinoDatePickerMode, CupertinoDatePickerState, CupertinoDateTime, CupertinoDateTimeChanged,
    CupertinoPicker, CupertinoPickerChanged, CupertinoPickerSelectedIndex, CupertinoPickersPlugin,
    CupertinoSelectableDayPredicate, CupertinoSelectionOverlayBuilder,
    CupertinoSelectionOverlayContext, CupertinoTimerChanged, CupertinoTimerColumn,
    CupertinoTimerPicker, CupertinoTimerPickerMode, CupertinoTimerPickerState, CupertinoWheelDrag,
    CupertinoWheelItemText, CupertinoWheelKind, CupertinoWheelLayout, CupertinoWheelMotionPhase,
    CupertinoWheelState, CupertinoWheelTarget, animate_picker_to_item, jump_picker_to_item,
};
pub use components::selection::{
    CupertinoCheckbox, CupertinoCheckboxChanged, CupertinoCheckboxState, CupertinoControlPart,
    CupertinoMenuAnchor, CupertinoMenuAnchorState, CupertinoMenuCheckGlyph, CupertinoMenuOwner,
    CupertinoMenuSelected, CupertinoRadio, CupertinoRadioChanged, CupertinoRadioGroup,
    CupertinoRadioGroupState, CupertinoRadioState, CupertinoSegmentedChanged,
    CupertinoSegmentedControl, CupertinoSegmentedControlState, CupertinoSelectionPlugin,
    CupertinoSlider, CupertinoSliderChangeEnded, CupertinoSliderChangeStarted,
    CupertinoSliderChanged, CupertinoSliderState, CupertinoSlidingSegmentedControl,
    CupertinoSlidingSegmentedControlState, CupertinoSwitch, CupertinoSwitchChanged,
    CupertinoSwitchState, SlidingSegmentPulse, sliding_segment_momentary_pulse,
};
pub use components::text_inputs::{
    CupertinoClearButtonMode, CupertinoDesktopTextSelectionMenuOpen,
    CupertinoDesktopTextSelectionToolbar, CupertinoEditingComplete, CupertinoKeyboardType,
    CupertinoNativeTextEditingEnabled, CupertinoNativeTextInput, CupertinoOverlayVisibilityMode,
    CupertinoSearchScrollLink, CupertinoSearchSuffixTapBehavior, CupertinoSearchSuffixTapped,
    CupertinoSearchTextField, CupertinoSearchTextFieldIcon, CupertinoSearchTextFieldRoot,
    CupertinoSubmitted, CupertinoTapOutside, CupertinoTextAlign, CupertinoTextCapitalization,
    CupertinoTextChanged, CupertinoTextField, CupertinoTextFieldBorderWidth,
    CupertinoTextFieldCaret, CupertinoTextFieldClearButton, CupertinoTextFieldPlaceholderText,
    CupertinoTextFieldPrefixText, CupertinoTextFieldRoot, CupertinoTextFieldScrollBinding,
    CupertinoTextFieldScrollView, CupertinoTextFieldStack, CupertinoTextFieldState,
    CupertinoTextFieldSuffixText, CupertinoTextFieldSurface, CupertinoTextFieldUndoController,
    CupertinoTextFieldValueText, CupertinoTextFormFieldErrorText, CupertinoTextFormFieldLink,
    CupertinoTextFormFieldRow, CupertinoTextFormFieldRowState, CupertinoTextFormFieldSaved,
    CupertinoTextInputAction, CupertinoTextInputsPlugin, CupertinoTextMagnifier,
    CupertinoTextSelectionAction, CupertinoTextSelectionActionKind,
    CupertinoTextSelectionFormFactor, CupertinoTextSelectionToolbar,
    CupertinoTextSelectionToolbarAuto, CupertinoTextSelectionToolbarButton,
    CupertinoTextSelectionToolbarButtonState, CupertinoTextSelectionToolbarDismissed,
    CupertinoTextSelectionToolbarDivider, CupertinoTextSelectionToolbarRoot,
    CupertinoTextSelectionToolbarState, CupertinoValidatorId, cupertino_desktop_toolbar_origin,
    cupertino_desktop_toolbar_saturation_matrix, cupertino_text_selection_toolbar_should_show,
    ios_caret_opacity_at, search_scroll_fade_extent,
};
pub use foundations::CupertinoFoundationsPlugin;
pub use foundations::{
    CUPERTINO_BAR_BACKDROP_BLUR_SIGMA_DP, CUPERTINO_BUTTON_BORDER_RADIUS_DP,
    CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP, CUPERTINO_BUTTON_DEFAULT_ICON_SIZE_DP,
    CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP, CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP,
    CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP, CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP,
    CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP,
    CUPERTINO_BUTTON_MIN_SIZE_DP, CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP,
    CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP,
    CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP, CUPERTINO_BUTTON_TINTED_OPACITY_DARK,
    CUPERTINO_BUTTON_TINTED_OPACITY_LIGHT, CUPERTINO_FOCUS_COLOR_LIGHTNESS,
    CUPERTINO_FOCUS_COLOR_OPACITY, CUPERTINO_FOCUS_COLOR_SATURATION, CUPERTINO_FOCUS_HALO_WIDTH_DP,
    CUPERTINO_MIN_INTERACTIVE_DIMENSION_DP, CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP,
    CUPERTINO_POPUP_SATURATION_MATRIX_DARK, CUPERTINO_POPUP_SATURATION_MATRIX_LIGHT,
    CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY, CUPERTINO_SYSTEM_TEXT_FONT_FAMILY,
    CupertinoAppearanceSyncPlugin, CupertinoBgColor, CupertinoBorderColor, CupertinoBrightness,
    CupertinoColors, CupertinoDynamicColor, CupertinoFocusHalo, CupertinoFocusHaloColor,
    CupertinoFocusHaloExactColor, CupertinoFocusHaloGeometry, CupertinoFocusHaloPolicy,
    CupertinoFocusPlugin, CupertinoFontRegistry, CupertinoHapticKind, CupertinoHapticRequested,
    CupertinoIcon, CupertinoIconColor, CupertinoIconFontOverride, CupertinoIconFontWarningState,
    CupertinoIconGlyph, CupertinoIconRegistry, CupertinoIconSemanticLabel, CupertinoIconSpec,
    CupertinoIconThemeBinding, CupertinoIconThemeData, CupertinoInterfaceLevel,
    CupertinoInterfaceLevelScope, CupertinoLocalizationLabel, CupertinoLocalizationLabelKind,
    CupertinoLocalizationOverrides, CupertinoLocalizationScope, CupertinoLocalizations,
    CupertinoLocalizationsDelegate, CupertinoTargetPlatform, CupertinoTextColor,
    CupertinoTextDecoration, CupertinoTextDecorationStyle, CupertinoTextDirection,
    CupertinoTextScaler, CupertinoTextShadow, CupertinoTextStyle, CupertinoTextThemeData,
    CupertinoThemeData, CupertinoThemePlugin, CupertinoThemeScope, CupertinoUserInterfaceLevel,
    DatePickerDateOrder, DatePickerDateTimeOrder, NoDefaultCupertinoThemeData,
    cupertino_bar_backdrop_filter, cupertino_button_default_press_slop, cupertino_focus_halo_color,
    cupertino_popup_backdrop_filter, nearest_localization_scope_entity, nearest_theme_scope_entity,
    resolve_cupertino_locale, scope_locale, scope_localizations, scoped_direction,
    scoped_icon_theme, scoped_locale, scoped_localizations, scoped_reduced_motion,
    scoped_text_theme, scoped_theme,
};

// Crate-private numeric conversions shared by the components, re-exported
// from the foundation crate's canonical helpers.
pub(crate) use bevy_ui_foundation::numeric::{
    f32_to_i64, f32_to_u32, f32_to_usize, u32_to_f32, usize_to_f32,
};

/// Commonly used Cupertino types for rapid Apple-style UI authoring.
pub mod prelude {
    pub use crate::{
        CupertinoActionSheet, CupertinoActionSheetAction, CupertinoActivated, CupertinoAlertDialog,
        CupertinoBgColor, CupertinoBorderColor, CupertinoButton, CupertinoButtonVariant,
        CupertinoCheckbox, CupertinoCheckboxChanged, CupertinoColors, CupertinoComponentsPlugin,
        CupertinoContainmentPlugin, CupertinoDialogAction, CupertinoDynamicColor,
        CupertinoExpansionTile, CupertinoFocusHalo, CupertinoFontRegistry, CupertinoFormRow,
        CupertinoFormSection, CupertinoFoundationsPlugin, CupertinoIcon, CupertinoIconColor,
        CupertinoIconFontOverride, CupertinoIconThemeData, CupertinoInterfaceLevelScope,
        CupertinoKeyboardType, CupertinoListSection, CupertinoListTile, CupertinoListTileActivated,
        CupertinoMenuAnchor, CupertinoNavigationBar, CupertinoNavigator, CupertinoPageRoute,
        CupertinoPageScaffold, CupertinoPicker, CupertinoPickerChanged, CupertinoPlugin,
        CupertinoPopupSurface, CupertinoRadio, CupertinoSearchSuffixTapBehavior,
        CupertinoSearchTextField, CupertinoSegmentedChanged, CupertinoSegmentedControl,
        CupertinoSheet, CupertinoSlider, CupertinoSliderChanged, CupertinoSlidingSegmentedControl,
        CupertinoSubmitted, CupertinoSwitch, CupertinoSwitchChanged, CupertinoTabBar,
        CupertinoTabChanged, CupertinoTabTapped, CupertinoTextAlign, CupertinoTextChanged,
        CupertinoTextColor, CupertinoTextDecoration, CupertinoTextDecorationStyle,
        CupertinoTextField, CupertinoTextScaler, CupertinoTextShadow, CupertinoTextStyle,
        CupertinoTextThemeData, CupertinoThemeData, CupertinoThemeScope,
        CupertinoUserInterfaceLevel, CupertinoWidgetContent,
    };
}

/// Registers the focus-navigation and activation plugins Cupertino widgets
/// rely on, each guarded by `is_plugin_added`.
///
/// Mirrors the Md3 core bundle: `InputFocusPlugin` first (it owns the
/// `InputFocus`/`InputFocusVisible` resources the navigation observers
/// read), then `TabNavigationPlugin`/`DirectionalNavigationPlugin`
/// unconditionally (both are headless-safe; tab navigation attaches its
/// observer to the primary window at `Startup` when one exists), and
/// `ButtonPlugin` (observer-only uptake for the `Button` surfaces spawn).
///
/// `InputDispatchPlugin` is the one exception: its dispatch systems read
/// the keyboard/mouse/gamepad message stores `InputPlugin` registers, so
/// it is added only when `InputPlugin` is present.
///
/// Called from both `build` and `finish`; the latter covers hosts that
/// add `InputPlugin` after [`CupertinoPlugin`].
fn register_cupertino_focus_navigation(app: &mut App) {
    if !app.is_plugin_added::<InputFocusPlugin>() {
        app.add_plugins(InputFocusPlugin);
    }
    if app.is_plugin_added::<InputPlugin>() && !app.is_plugin_added::<InputDispatchPlugin>() {
        app.add_plugins(InputDispatchPlugin);
    }
    if !app.is_plugin_added::<TabNavigationPlugin>() {
        app.add_plugins(TabNavigationPlugin);
    }
    if !app.is_plugin_added::<DirectionalNavigationPlugin>() {
        app.add_plugins(DirectionalNavigationPlugin);
    }
    if !app.is_plugin_added::<ButtonPlugin>() {
        app.add_plugins(ButtonPlugin);
    }
}

/// Maps an arrow key to a physical [`CompassOctant`]: `ArrowRight`
/// is east on screen in both reading directions. Flutter's
/// directional traversal sorts rectangles physically
/// (`focus_traversal.dart` `_sortAndFilterHorizontally`); reading
/// order only applies to sequential `Tab` and to the `RadioGroup`
/// shortcut table. Mirroring here double-negated on mirrored rows
/// and disagreed with the foundation's physical pass (#375).
const fn cupertino_arrow_octant(key: KeyCode) -> Option<CompassOctant> {
    match key {
        KeyCode::ArrowDown => Some(CompassOctant::South),
        KeyCode::ArrowUp => Some(CompassOctant::North),
        KeyCode::ArrowRight => Some(CompassOctant::East),
        KeyCode::ArrowLeft => Some(CompassOctant::West),
        _ => None,
    }
}

/// Bundled tab-tier access for [`handle_cupertino_tab_fallback_system`]
/// (keeps the system and its extracted tab step within parameter limits).
#[derive(bevy::ecs::system::SystemParam)]
struct CupertinoTabTier<'w, 's> {
    gatherable: TabGroupGatherable<'w, 's>,
    tabs: Query<
        'w,
        's,
        (
            Entity,
            &'static TabIndex,
            Option<&'static InheritedVisibility>,
        ),
        Without<FocusSurfaceState>,
    >,
    tab_navigation: TabNavigation<'w, 's>,
    primary_windows: Query<'w, 's, Entity, With<PrimaryWindow>>,
}

/// One `Tab`/`Shift+Tab` step for the Cupertino fallback tier.
///
/// A descendant focus (a text field's native editor child, #351)
/// uses the shared foundation step from its ancestor stop; a stop
/// focus delegates to upstream navigation (its
/// `NoTabGroupForCurrentFocus` recovery taken only for a
/// primary-window focus, WP-25-3/FOK-18); anything else falls to
/// the sequential stop list.
fn step_cupertino_tab(
    tier: &CupertinoTabTier<'_, '_>,
    focus: &mut InputFocus,
    current: Option<Entity>,
    ancestor_stop: Option<Entity>,
    forward: bool,
) -> bool {
    if let Some(current_entity) = current.filter(|_| ancestor_stop.is_some()) {
        return tier
            .gatherable
            .step_tab_from_descendant_focus(&tier.tab_navigation, focus, current_entity, forward)
            .is_some();
    }
    let action = if forward {
        NavAction::Next
    } else {
        NavAction::Previous
    };
    let recovered = match tier.tab_navigation.navigate(focus, action) {
        Ok(next) => Some(next),
        Err(TabNavigationError::NoTabGroupForCurrentFocus {
            previous_focus,
            new_focus,
        }) if tier.primary_windows.contains(previous_focus) => Some(new_focus),
        Err(_) => None,
    };
    if let Some(next) = recovered {
        focus.set(next, FocusCause::Navigated);
        return true;
    }
    let mut stops: Vec<(i32, u32, Entity)> = tier
        .tabs
        .iter()
        .filter(|(_, tab_index, visibility)| {
            tab_index.0 >= 0 && visibility.is_none_or(|visible| visible.get())
        })
        .map(|(entity, tab_index, _)| (tab_index.0, entity.index().index(), entity))
        .collect();
    stops.sort_by_key(|(index, ordinal, _)| (*index, *ordinal));
    bevy_ui_foundation::step_tab_focus(focus, &stops, current, forward).is_some()
}

/// Provides the `Tab`/`Shift+Tab` fallback plus the arrow tier
/// (WP-22-9/F-08).
///
/// Arrow presses consult Bevy's [`DirectionalNavigationMap`] (manual
/// edges plus the foundation feed's generated geometric edges for
/// marked roots) by physical direction, in both reading directions,
/// exactly like the Md3 traversal and Flutter's rect-based
/// directional traversal.
///
/// A `Set` moves focus, a `Blocked` is terminal, and either outcome is
/// recorded in the shared [`FocusKeyFrameState`] so the foundation
/// directional pass registered after this system never steps the same
/// press twice; an `Auto` result falls through to that pass's scope
/// tier.
///
/// Flutter traversal always has an authority: the root focus scope
/// exists unconditionally (`focus_manager.dart:1668`, policies in
/// `focus_traversal.dart:780`).
///
/// Upstream's `TabNavigation::navigate` errors `NoTabGroups` until a
/// group is queryable and `NoFocusableEntities` until one gathers a
/// visible sequential stop, and its window observer only recovers from
/// `NoTabGroupForCurrentFocus`.
///
/// Cupertino previously registered that engine
/// (`register_cupertino_focus_navigation`) but had no `Tab` fallback at
/// all, so a default windowed app had a dead `Tab` key: the root group
/// on the primary window gathers nothing because Bevy UI roots are
/// parentless.
///
/// Since WP-25-3/F-38 the foundation materializes the root group on
/// parentless root containers, so that shape gathers natively and only
/// stops outside every `Node` root reach this tier.
///
/// This system mirrors the Md3 traversal tiers for `Tab` (plus the
/// arrow tier above). It delegates to `TabNavigation` when the
/// hierarchy gathers; otherwise it steps the native sequential
/// `TabIndex` stops in `(TabIndex, spawn ordinal)` order through the
/// foundation's shared [`bevy_ui_foundation::step_tab_focus`].
///
/// That is the same tier the text inputs' `next`/`previous` actions
/// use.
///
/// Foundation-bound `FocusSurfaceState` stops are excluded, since
/// foundation polling owns those while no group gathers for the
/// current focus.
///
/// It stands down exactly when the upstream observer will fire this
/// frame: foundation probe ([`NativeTabNavigationActive`]) on, primary
/// window present, and the engine gathering from the current focus
/// ([`TabGroupGatherable::is_gatherable_for`], WP-25-3/FOK-18). A
/// grouped app thus still steps exactly once, through upstream.
///
/// A successful fallback step also restores [`InputFocusVisible`],
/// like upstream's observer, so the keyboard focus halo returns on the
/// first `Tab` after a pointer press.
///
/// Registered by [`CupertinoPlugin`]; tolerates missing
/// `ButtonInput`/`InputFocus` resources (headless hosts included).
#[allow(
    clippy::too_many_arguments,
    reason = "Bevy system parameters are injected, not called; each is an independent optional resource/query the gated fallback needs"
)]
#[allow(
    private_interfaces,
    reason = "the bundled tab-tier type is a module-private detail of this registered system (same split as the Md3 probes)"
)]
pub fn handle_cupertino_tab_fallback_system(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    focus: Option<ResMut<InputFocus>>,
    mut visible: Option<ResMut<InputFocusVisible>>,
    native_tab_navigation: Option<Res<NativeTabNavigationActive>>,
    // WP-22-5/F-03: the shared foundation frame state — a `Tab` a
    // focus handler handled or a shortcut consumed this frame does
    // not also step here (fresh from `PreUpdate` dispatch when
    // dispatch owns the keys; registration edge orders this system
    // after the foundation passes on the polling path).
    // `ResMut` since WP-22-9/F-08 so handled arrows are recorded for
    // the foundation directional pass registered after this one.
    mut frame: Option<ResMut<FocusKeyFrameState>>,
    // WP-22-9/F-08: the directional map (manual + foundation-fed
    // edges). Arrows are physical, so no theme direction is read.
    directional_map: Option<Res<DirectionalNavigationMap>>,
    tab_tier: CupertinoTabTier<'_, '_>,
) {
    let (Some(keys), Some(mut focus)) = (keys, focus) else {
        return;
    };
    // WP-25-3/FOK-18: per-focus gather gate (a primary-window focus
    // counts as no focus, like upstream's recovery).
    let gate_current = focus
        .get()
        .filter(|entity| !tab_tier.primary_windows.contains(*entity))
        .and_then(|entity| tab_tier.gatherable.tab_stop_of(entity).or(Some(entity)));
    let native_owns = native_tab_navigation
        .as_deref()
        .is_some_and(|probe| probe.0)
        && !tab_tier.primary_windows.is_empty()
        && tab_tier.gatherable.is_gatherable_for(gate_current);
    // Tab tier: stands down exactly when the upstream observer owns
    // `Tab` this frame (the F-01 gate above), and when the foundation
    // traversal terminal step already owned this press
    // (traversal-consumed — the dispatch-path owner for ungrouped
    // focuses under `closedLoop`, FOK-18); arrows have no upstream
    // observer and always run their tier below.
    if !native_owns
        && keys.just_pressed(KeyCode::Tab)
        && !frame.as_deref().is_some_and(|frame| {
            frame.stops(KeyCode::Tab)
                || frame.shortcut_consumed(KeyCode::Tab)
                || frame.traversal_consumed(KeyCode::Tab)
        })
    {
        let forward = !(keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight));
        let current = focus.get();
        // #351: focus can rest on a descendant of a stop (a text
        // field's native editor child); upstream navigation cannot
        // position it and would return the first/last stop, so a
        // descendant uses the shared foundation step from its
        // ancestor stop (tree order and modal traps included).
        let ancestor_stop = current
            .filter(|entity| !tab_tier.tabs.contains(*entity))
            .and_then(|entity| tab_tier.gatherable.ancestor_tab_stop(entity))
            .filter(|ancestor| tab_tier.tabs.contains(*ancestor));
        let stepped = step_cupertino_tab(&tab_tier, &mut focus, current, ancestor_stop, forward);
        if stepped && let Some(visible) = visible.as_deref_mut() {
            visible.0 = true;
        }
    }
    // Arrow tier (WP-22-9/F-08): consult the directional map (manual
    // edges + foundation-fed geometric edges) by physical direction.
    // No sequential resource exists on the Cupertino side — an `Auto`
    // result falls through to the foundation directional pass.
    for key in [
        KeyCode::ArrowDown,
        KeyCode::ArrowUp,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
    ] {
        if !keys.just_pressed(key) {
            continue;
        }
        if frame
            .as_deref()
            .is_some_and(|frame| frame.stops(key) || frame.shortcut_consumed(key))
        {
            continue;
        }
        let (Some(map), Some(from), Some(octant)) = (
            directional_map.as_deref(),
            focus.get(),
            cupertino_arrow_octant(key),
        ) else {
            continue;
        };
        let mut handled = false;
        let mut moved = false;
        match map.get_neighbor(from, octant) {
            NavNeighbor::Set(next) => {
                focus.set(next, FocusCause::Navigated);
                handled = true;
                moved = true;
            }
            NavNeighbor::Blocked => handled = true,
            NavNeighbor::Auto => {}
        }
        if moved && let Some(visible) = visible.as_deref_mut() {
            visible.0 = true;
        }
        if handled && let Some(frame) = frame.as_deref_mut() {
            frame.mark_stopped(key);
        }
    }
}

/// Registers the full `bevy_ui_widgets` subset Cupertino widgets compose
/// on, but only in a full app (`UiPlugin` + `PickingPlugin` +
/// `WindowPlugin` all present, the same condition `Md3CorePlugin` uses).
///
/// Minimal headless hosts keep the headless-safe subset their group
/// plugins register (Button, Tab, Slider, Checkbox, `RadioGroup`,
/// `MenuPlugin` since WP-25-7/F-11 via the selection plugin,
/// Scrollbar, `ModalDialog`).
///
/// The remaining plugins (`TextInputPlugin`, `ListBoxPlugin`,
/// `DialogPlugin`,
/// `bevy::input_focus::pointer_focus::PointerFocusPlugin`,
/// `bevy::picking::cursor::CursorIconPlugin` (WP-27-1/F-27, the
/// canonical `EntityCursor` consumer), …) need the UI/picking/window
/// stack live.
///
/// Every addition is individually guarded, so hosts that already added
/// `UiWidgetsPlugins`/`DefaultPlugins` keep exactly one registration.
/// Called from both `build` and `finish`.
fn register_cupertino_full_widgets(app: &mut App) {
    if !app.is_plugin_added::<UiPlugin>()
        || !app.is_plugin_added::<PickingPlugin>()
        || !app.is_plugin_added::<WindowPlugin>()
    {
        return;
    }
    if !app.is_plugin_added::<ButtonPlugin>() {
        app.add_plugins(ButtonPlugin);
    }
    if !app.is_plugin_added::<CheckboxPlugin>() {
        app.add_plugins(CheckboxPlugin);
    }
    if !app.is_plugin_added::<TextInputPlugin>() {
        app.add_plugins(TextInputPlugin);
    }
    if !app.is_plugin_added::<ListBoxPlugin>() {
        app.add_plugins(ListBoxPlugin);
    }
    if !app.is_plugin_added::<MenuPlugin>() {
        app.add_plugins(MenuPlugin);
    }
    if !app.is_plugin_added::<DialogPlugin>() {
        app.add_plugins(DialogPlugin);
    }
    if !app.is_plugin_added::<ModalDialogPlugin>() {
        app.add_plugins(ModalDialogPlugin);
    }
    if !app.is_plugin_added::<PopoverPlugin>() {
        app.add_plugins(PopoverPlugin);
    }
    if !app.is_plugin_added::<RadioGroupPlugin>() {
        app.add_plugins(RadioGroupPlugin);
    }
    if !app.is_plugin_added::<ScrollAreaPlugin>() {
        app.add_plugins(ScrollAreaPlugin);
    }
    if !app.is_plugin_added::<ScrollbarPlugin>() {
        app.add_plugins(ScrollbarPlugin);
    }
    if !app.is_plugin_added::<SliderPlugin>() {
        app.add_plugins(SliderPlugin);
    }
    if !app.is_plugin_added::<TabPlugin>() {
        app.add_plugins(TabPlugin);
    }
    if !app.is_plugin_added::<bevy::input_focus::pointer_focus::PointerFocusPlugin>() {
        app.add_plugins(bevy::input_focus::pointer_focus::PointerFocusPlugin);
    }
    // Canonical cursor owner (WP-27-1/F-27): Cupertino buttons stamp
    // `EntityCursor` at spawn (Flutter's `mouseCursor` →
    // `MouseRegion`, `cupertino/button.dart:94,540`); without the
    // picking `CursorIconPlugin` nothing consumed it. Guarded like
    // the rest of the subset, then the foundation probe is refreshed
    // so the MouseRegion/Md3 writers gate onto `EntityCursor` stamps.
    if !app.is_plugin_added::<bevy::picking::cursor::CursorIconPlugin>() {
        app.add_plugins(bevy::picking::cursor::CursorIconPlugin);
    }
    bevy_ui_foundation::refresh_native_cursor_icon_active(app);
}

/// Marker resource making [`CupertinoPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoRegistered;

/// Registers the headless-safe Cupertino UI core.
///
/// The plugin is idempotent: adding it twice (for example through a
/// gallery and a test harness) does not duplicate resources or systems.
///
/// `CupertinoRegistered` guards it, and `is_unique` is disabled so the
/// marker, not Bevy's unique-plugin panic, decides. Sub-plugins the
/// host already added are kept via the `is_plugin_added` guards below.
///
/// The bundle also registers [`bevy_ui_foundation::UiFoundationPlugin`]
/// (guarded) so a Cupertino-only host still gets the foundation
/// resources and systems, and Bevy's `bevy_a11y::AccessibilityPlugin`
/// (guarded) so the accessibility nodes the widgets spawn have their
/// requested/managed resources.
///
/// Bevy's focus-navigation and activation plugins
/// (`TabNavigationPlugin`, `DirectionalNavigationPlugin`,
/// `InputDispatchPlugin` when `InputPlugin` is present, `ButtonPlugin`)
/// are registered guarded as well, and the full widget subset follows
/// in a full app (`UiPlugin` + picking + window), mirroring
/// `Md3CorePlugin`.
///
/// Hosts only supply the window/renderer/input stack (`DefaultPlugins`
/// or its equivalents), never these widget plugins by hand. Decisions
/// that depend on plugins added after this bundle are re-evaluated in
/// `finish`.
///
/// The foundation registration also spawns the non-modal root
/// `TabGroup::new(0)` on the primary window and on parentless UI roots
/// (WP-22-1/F-01 + WP-25-3/F-38), and the bundle adds
/// [`handle_cupertino_tab_fallback_system`] so `Tab` still steps native
/// stops while no group gathers the current focus.
#[derive(Default)]
pub struct CupertinoPlugin;

impl Plugin for CupertinoPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<CupertinoRegistered>() {
            return;
        }
        // The foundation layer is registered first (guarded like the
        // sub-plugins below; `UiFoundationPlugin` is itself idempotent):
        // Cupertino foundations and components read its shared resources
        // (motion config, icon registry, UI scale), and a Cupertino-only
        // host still needs its systems (`step_animated_primitives`, scroll
        // sync, opacity propagation, safe area, icons, clip). MD3 adds the
        // foundation plugin after its own widget plugins; here first is
        // the safer order because the Cupertino group plugins assume the
        // foundation resources already exist.
        if !app.is_plugin_added::<bevy_ui_foundation::UiFoundationPlugin>() {
            app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
        }
        // Bevy's accessibility plugin (the `bevy_a11y::AccessibilityPlugin`
        // path MD3 registers): initialises the `AccessibilityRequested` /
        // `ManageAccessibilityUpdates` resources the spawned
        // `AccessibilityNode`s and the action-request handling read.
        // Guarded like the other sub-plugins so a host-provided
        // registration (e.g. via `DefaultPlugins`) is kept exactly once.
        if !app.is_plugin_added::<bevy_a11y::AccessibilityPlugin>() {
            app.add_plugins(bevy_a11y::AccessibilityPlugin);
        }
        // Focus navigation + activation (guarded; `finish` re-evaluates):
        // without these, `TabIndex` surfaces are inert and keyboard
        // activation never reaches the widgets in a Cupertino-only host.
        register_cupertino_focus_navigation(app);
        // Tab fallback for shapes the native observer cannot step
        // (no gatherable group yet, WP-22-1/F-01); guarded by the
        // `CupertinoRegistered` early return above, so `finish` never
        // double-registers it. The system itself stands down whenever
        // the upstream observer owns Tab this frame.
        app.add_systems(
            Update,
            handle_cupertino_tab_fallback_system
                .after(bevy_ui_foundation::handle_focus_keys_system)
                .after(bevy_ui_foundation::handle_shortcuts_system)
                // WP-22-9/F-08: before the foundation arrow pass, so
                // a map-handled arrow (recorded in the shared frame
                // state) is never stepped twice.
                .before(bevy_ui_foundation::handle_focus_directional_system),
        );
        if !app.is_plugin_added::<CupertinoFoundationsPlugin>() {
            app.add_plugins(CupertinoFoundationsPlugin);
        }
        if !app.is_plugin_added::<CupertinoComponentsPlugin>() {
            app.add_plugins(CupertinoComponentsPlugin);
        }
        // The primitives motion layer needs its config resource to exist even
        // when the host never registers `UiFoundationPlugin` itself;
        // `init_resource` is a no-op when the host already supplied one.
        app.init_resource::<bevy_ui_foundation::UiMotionConfig>();
        if !app.is_plugin_added::<CupertinoMotionSyncPlugin>() {
            app.add_plugins(CupertinoMotionSyncPlugin);
        }
        // Full widget subset when the host stack is already complete
        // (`finish` retries for hosts that add it after this bundle).
        register_cupertino_full_widgets(app);
        app.init_resource::<CupertinoRegistered>();
    }

    /// Re-evaluates the plugin-presence decisions against the final
    /// plugin set.
    ///
    /// `build` runs when this plugin is added, which is too early to know
    /// whether the host will still add `InputPlugin` (enabling
    /// `InputDispatchPlugin`) or the full UI stack (`UiPlugin`, picking,
    /// `WindowPlugin`, enabling the full widget subset) afterwards.
    /// `finish` runs after every plugin is built, so both registration
    /// orders end up complete; every addition is individually guarded by
    /// `is_plugin_added`, keeping the step idempotent.
    fn finish(&self, app: &mut App) {
        register_cupertino_focus_navigation(app);
        register_cupertino_full_widgets(app);
        // Defense-in-depth (WP-11/A-03): this bundle may have just
        // registered `TextInputPlugin` itself above (full-widget
        // subset), after `CupertinoTextInputsPlugin::build` latched
        // its probe — refresh against the final plugin set, mirroring
        // `Md3CorePlugin::finish`. The text-inputs plugin's own
        // `finish` re-evaluates too; both writes agree.
        bevy_ui_foundation::refresh_native_text_input_active(app);
    }
}

/// Synchronizes [`CupertinoThemeData::reduced_motion`] and
/// [`bevy_ui_foundation::UiMotionConfig::reduced_motion`] bidirectionally.
///
/// Whichever side changed since the previous frame wins and is
/// propagated to the other, so hosts may drive the preference from
/// either the Cupertino theme or the primitives config directly, and
/// toggling it back off works from both sides.
///
/// If both sides change in the same frame to conflicting values, the
/// theme wins. The previous pair is tracked in a
/// [`bevy::ecs::system::Local`] so the system's own writes are not
/// mistaken for host changes on the next frame.
pub fn sync_cupertino_motion_system(
    mut theme: ResMut<CupertinoThemeData>,
    mut motion: ResMut<bevy_ui_foundation::UiMotionConfig>,
    mut previous: bevy::ecs::system::Local<(bool, bool)>,
) {
    let reduced = bevy_ui_foundation::motion::sync_reduced_motion(
        theme.reduced_motion,
        motion.reduced_motion,
        &mut previous,
    );
    // Write only a different value: a write marks the resource as changed.
    if theme.reduced_motion != reduced {
        theme.reduced_motion = reduced;
    }
    if motion.reduced_motion != reduced {
        motion.reduced_motion = reduced;
    }
}

/// Marker resource making [`CupertinoMotionSyncPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoMotionSyncRegistered;

/// Registers [`sync_cupertino_motion_system`] exactly once (guarded by
/// `CupertinoMotionSyncRegistered`, `is_unique` disabled so the marker —
/// not Bevy's unique-plugin panic — decides).
#[derive(Debug, Default, Clone, Copy)]
pub struct CupertinoMotionSyncPlugin;

impl Plugin for CupertinoMotionSyncPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<CupertinoMotionSyncRegistered>()
        {
            return;
        }
        app.add_systems(Update, sync_cupertino_motion_system)
            .init_resource::<CupertinoMotionSyncRegistered>();
    }
}

#[cfg(test)]
mod tests {
    use super::{CupertinoPlugin, CupertinoTextDirection, CupertinoThemeData};
    use bevy::app::App;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::input::{ButtonState, InputPlugin};
    use bevy::input_focus::InputFocus;
    use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
    use bevy::prelude::MinimalPlugins;
    use bevy::window::{PrimaryWindow, Window};
    use bevy_ui_foundation::NativeTabNavigationActive;

    /// Writes one keyboard message and runs one frame (the `InputPlugin`
    /// records the `ButtonInput` edge the fallback system reads).
    fn send_key(app: &mut App, window: Entity, key_code: KeyCode, state: ButtonState) {
        let logical_key = match key_code {
            KeyCode::ShiftLeft => Key::Shift,
            KeyCode::ArrowUp => Key::ArrowUp,
            KeyCode::ArrowDown => Key::ArrowDown,
            KeyCode::ArrowLeft => Key::ArrowLeft,
            KeyCode::ArrowRight => Key::ArrowRight,
            _ => Key::Tab,
        };
        assert!(
            app.world_mut()
                .write_message(KeyboardInput {
                    key_code,
                    logical_key,
                    state,
                    text: None,
                    repeat: false,
                    window,
                })
                .is_some(),
            "keyboard message store must be registered by InputPlugin"
        );
        app.update();
    }

    /// Full bundle app with a primary window; the first update runs
    /// `Startup` (root `TabGroup` spawn + upstream observer attach).
    fn cupertino_window_app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, InputPlugin, CupertinoPlugin));
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.finish();
        app.update();
        (app, window)
    }

    /// WP-22-1/F-01 host shape: Cupertino bundle + window + dispatch,
    /// native stops under a parentless root, *no* explicit `TabGroup`.
    /// Upstream errors `NoTabGroups` (the window root group gathers
    /// only window-parented subtrees), so the Cupertino fallback tier
    /// must step exactly one stop per `Tab`/`Shift+Tab`. Before the
    /// fix Cupertino had no Tab handling at all.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "test assertion on the spawned root TabGroup component"
    )]
    fn tab_fallback_steps_native_stops_without_explicit_group() {
        let (mut app, window) = cupertino_window_app();
        assert_eq!(
            app.world().resource::<NativeTabNavigationActive>(),
            &NativeTabNavigationActive(true),
            "bundle app: native tab engine registered"
        );
        let root_group = app
            .world()
            .get::<TabGroup>(window)
            .expect("root TabGroup spawned on the primary window");
        assert_eq!(root_group.order, 0);
        assert!(!root_group.modal, "the root group is non-modal");

        let root = app.world_mut().spawn_empty().id();
        let first = app.world_mut().spawn((TabIndex(0), ChildOf(root))).id();
        let second = app.world_mut().spawn((TabIndex(1), ChildOf(root))).id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(first, bevy::input_focus::FocusCause::Navigated);
        app.update();

        send_key(&mut app, window, KeyCode::Tab, ButtonState::Released);
        send_key(&mut app, window, KeyCode::Tab, ButtonState::Pressed);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(second),
            "Tab moves exactly one native stop with no explicit TabGroup"
        );
        send_key(&mut app, window, KeyCode::Tab, ButtonState::Released);
        send_key(&mut app, window, KeyCode::ShiftLeft, ButtonState::Pressed);
        send_key(&mut app, window, KeyCode::Tab, ButtonState::Pressed);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(first),
            "Shift+Tab steps back exactly one stop"
        );
    }

    /// Gatherable-group shape: the upstream observer owns `Tab`, so the
    /// fallback must stand down — one press advances exactly one stop
    /// (a double-step with two stops would wrap back to the first).
    #[test]
    fn tab_fallback_stands_down_when_group_gathers() {
        let (mut app, window) = cupertino_window_app();
        let group = app.world_mut().spawn(TabGroup::new(0)).id();
        let first = app.world_mut().spawn((TabIndex(0), ChildOf(group))).id();
        let second = app.world_mut().spawn((TabIndex(1), ChildOf(group))).id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(first, bevy::input_focus::FocusCause::Navigated);
        app.update();

        send_key(&mut app, window, KeyCode::Tab, ButtonState::Released);
        send_key(&mut app, window, KeyCode::Tab, ButtonState::Pressed);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(second),
            "exactly one step: upstream owns Tab once a group gathers"
        );
    }

    /// WP-22-5/F-03: a `Tab` a foundation `FocusKeyHandler`
    /// handled on the dispatch bubble (recorded in the shared
    /// `FocusKeyFrameState`) must not also step through the
    /// Cupertino fallback tier; removing the handler restores the
    /// fallback step. Before the binding the fallback consulted
    /// only the tab-probe/window/gatherable gate and stepped anyway.
    #[test]
    fn tab_fallback_honours_handled_tab_from_frame_state() {
        use bevy_ui_foundation::{FocusKeyHandler, KeyEventResult};

        let (mut app, window) = cupertino_window_app();
        let root = app.world_mut().spawn_empty().id();
        let first = app.world_mut().spawn((TabIndex(0), ChildOf(root))).id();
        let second = app.world_mut().spawn((TabIndex(1), ChildOf(root))).id();
        app.world_mut()
            .entity_mut(first)
            .insert(FocusKeyHandler::new(|_, event| {
                if event.key_code == KeyCode::Tab {
                    KeyEventResult::Handled
                } else {
                    KeyEventResult::Ignored
                }
            }));
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(first, bevy::input_focus::FocusCause::Navigated);
        app.update();

        send_key(&mut app, window, KeyCode::Tab, ButtonState::Released);
        send_key(&mut app, window, KeyCode::Tab, ButtonState::Pressed);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(first),
            "handler-handled Tab does not step the Cupertino fallback"
        );
        assert!(
            app.world()
                .resource::<bevy_ui_foundation::FocusKeyFrameState>()
                .stops(KeyCode::Tab),
            "the bubble recorded the handled Tab in the shared frame state"
        );

        app.world_mut()
            .entity_mut(first)
            .remove::<FocusKeyHandler>();
        send_key(&mut app, window, KeyCode::Tab, ButtonState::Released);
        send_key(&mut app, window, KeyCode::Tab, ButtonState::Pressed);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(second),
            "without the handler the fallback steps exactly one stop"
        );
    }

    /// WP-22-9/F-08: arrows navigate marked roots generically and
    /// exactly once per press in a Cupertino bundle app — the
    /// foundation feed's generated map edge carries the step (the
    /// `DirectionalNavigationPlugin` resource-init alone left the
    /// map empty), and a manual map edge overrides the fed one.
    /// Before the wiring Cupertino had no arrow handling at all.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "test assertions on the fed navigation map and focus steps"
    )]
    fn arrows_navigate_marked_roots_via_fed_map_once_per_press() {
        use bevy::camera::visibility::InheritedVisibility;
        use bevy::input_focus::directional_navigation::{DirectionalNavigationMap, NavNeighbor};
        use bevy::math::{CompassOctant, Vec2};
        use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;
        use bevy::ui::{ComputedNode, ComputedUiTargetCamera, UiGlobalTransform};

        let (mut app, window) = cupertino_window_app();
        let marked = |app: &mut App, center: Vec2| {
            app.world_mut()
                .spawn((
                    AutoDirectionalNavigation::default(),
                    ComputedUiTargetCamera::default(),
                    ComputedNode {
                        size: Vec2::new(50.0, 50.0),
                        ..ComputedNode::default()
                    },
                    UiGlobalTransform::from_translation(center),
                    InheritedVisibility::VISIBLE,
                ))
                .id()
        };
        let left = marked(&mut app, Vec2::new(25.0, 25.0));
        let right = marked(&mut app, Vec2::new(125.0, 25.0));
        let below = marked(&mut app, Vec2::new(25.0, 125.0));
        app.update();
        assert_eq!(
            app.world()
                .resource::<DirectionalNavigationMap>()
                .get_neighbor(left, CompassOctant::East),
            NavNeighbor::Set(right),
            "the foundation feed generated the East edge for marked roots"
        );
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(left, bevy::input_focus::FocusCause::Navigated);
        app.update();

        let tap = |app: &mut App, key: KeyCode| {
            send_key(app, window, key, ButtonState::Released);
            send_key(app, window, key, ButtonState::Pressed);
        };
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(right),
            "one ArrowRight press steps exactly once (fed edge, no double-step)"
        );
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(left),
            "ArrowLeft steps back exactly once"
        );
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(below),
            "ArrowDown lands on the marked root below"
        );

        // Manual override beats the fed geometric edge.
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(left, bevy::input_focus::FocusCause::Navigated);
        app.world_mut()
            .resource_mut::<DirectionalNavigationMap>()
            .add_edge(left, below, CompassOctant::East);
        app.update();
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(below),
            "a manual map edge overrides the fed East edge"
        );
    }

    /// #375: in RTL the shared arrow tier stays physical — with two
    /// marked roots side by side on screen, `ArrowRight` moves to
    /// the root on the right and `ArrowLeft` back, exactly as in
    /// LTR (Flutter's rect-based directional traversal). Before the
    /// fix the octant mirrored left/right in RTL, so both presses
    /// went the wrong way.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "test assertions on the RTL arrow steps between the two marked roots"
    )]
    fn arrows_stay_physical_in_rtl_between_sibling_roots() {
        use bevy::camera::visibility::InheritedVisibility;
        use bevy::math::Vec2;
        use bevy::ui::auto_directional_navigation::AutoDirectionalNavigation;
        use bevy::ui::{ComputedNode, ComputedUiTargetCamera, UiGlobalTransform};

        let (mut app, window) = cupertino_window_app();
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .direction = CupertinoTextDirection::Rtl;
        let marked = |app: &mut App, center: Vec2| {
            app.world_mut()
                .spawn((
                    AutoDirectionalNavigation::default(),
                    ComputedUiTargetCamera::default(),
                    ComputedNode {
                        size: Vec2::new(50.0, 50.0),
                        ..ComputedNode::default()
                    },
                    UiGlobalTransform::from_translation(center),
                    InheritedVisibility::VISIBLE,
                ))
                .id()
        };
        let left = marked(&mut app, Vec2::new(25.0, 25.0));
        let right = marked(&mut app, Vec2::new(125.0, 25.0));
        app.update();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(left, bevy::input_focus::FocusCause::Navigated);
        app.update();

        let tap = |app: &mut App, key: KeyCode| {
            send_key(app, window, key, ButtonState::Released);
            send_key(app, window, key, ButtonState::Pressed);
        };
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(right),
            "RTL ArrowRight moves to the root on the right"
        );
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(left),
            "RTL ArrowLeft moves back to the root on the left"
        );
    }
}

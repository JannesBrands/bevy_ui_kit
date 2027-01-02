//! Standalone Material Design 3 UI library for Bevy.
//!
//! ## Interactive samples
//!
//! Every Material Design 3 foundation and component has an English guide and
//! an interactive WASM demo on the <a href="../../samples/">widget samples
//! site</a> (Material binary: <a href="../../demo/material/">/demo/material/</a>).
//!
//! Preserves a three-layer architecture:
//! * **Layer 1 (Behavior & Accessibility)** — observer-driven widgets (`bevy_ui_widgets`,
//!   `bevy_input_focus`, `bevy_a11y`) emitting semantic `EntityEvent`s.
//! * **Layer 2 (Design System)** — dynamic HCT/CAM16 color schemes (43 roles), 15+15 typography,
//!   10-step shape scale, Elevation 0–5, Motion, State Layers, 5 Breakpoints, and `ThemeContext`.
//! * **Layer 3 (Visual Effects)** — embedded WGSL `UiMaterial` shaders for
//!   state-layer ripples and expressive shape morphing, registered only when
//!   a renderer is present.
//!
//! [`Md3Plugin`] is the drop-in bundle. [`Md3CorePlugin`] registers the theme
//! resources, widget observers, sync systems, and input-focus navigation
//! without requiring a renderer, window, or asset server *at runtime*: a
//! headless host (for example a `MinimalPlugins` test app) can build and run
//! the full core with no window, GPU, or asset server. That is a runtime
//! property, not a compile-time one — the crate always compiles against
//! Bevy's render/UI stack (`bevy_ui_render`, `bevy_render`, … are
//! unconditional dependencies), and the `bevy_ui_backend` feature only gates
//! whether [`Md3Plugin`] *registers* the default `bevy_ui` backend plugin,
//! not whether the render stack is compiled. Splitting the render
//! dependencies behind the feature is a deferred change; until then,
//! "headless" here means no window or renderer is required to run, never
//! that a headless build is render-free. GPU materials are registered only
//! when [`RenderPlugin`] is present.
//!
//! # Quickstart
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//!
//! fn main() {
//!     App::new()
//!         .add_plugins((DefaultPlugins, bevy_ui_material::Md3Plugin))
//!         .run();
//! }
//! ```

// The workspace clippy config disallows allocation-heavy/`std` APIs that
// are problematic on `wasm`; deny them there. On native targets the same
// APIs are legitimate throughout the crate (including all widget
// components), so the allow stays crate-wide rather than per-module:
// narrowing it would require touching every components module for zero
// native benefit.
#![cfg_attr(
    target_family = "wasm",
    deny(clippy::disallowed_methods, clippy::disallowed_types)
)]
#![cfg_attr(
    not(target_family = "wasm"),
    allow(clippy::disallowed_methods, clippy::disallowed_types)
)]

use bevy::app::{App, Plugin, PostUpdate, Update};
use bevy::ecs::query::{Changed, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::Query;
use bevy::input::InputPlugin;
use bevy::input_focus::directional_navigation::DirectionalNavigationPlugin;
use bevy::input_focus::tab_navigation::TabNavigationPlugin;
use bevy::input_focus::{InputDispatchPlugin, InputFocusPlugin};
use bevy::picking::PickingPlugin;
use bevy::picking::hover::PointerCaptureMap;
use bevy::render::RenderPlugin;
use bevy::time::Time;
use bevy::ui::{UiPlugin, UiScale};
use bevy::ui_render::prelude::UiMaterialPlugin;
use bevy::ui_widgets::popover::PopoverPlugin;
use bevy::ui_widgets::{
    ButtonPlugin, CheckboxPlugin, DialogPlugin, ListBoxPlugin, MenuPlugin, ModalDialogPlugin,
    RadioGroupPlugin, ScrollAreaPlugin, ScrollbarPlugin, SliderPlugin, TabPlugin, TextInputPlugin,
    UiWidgetsPlugins,
};
use bevy::window::{PrimaryWindow, Window, WindowPlugin};

use crate::effects::{
    Md3RippleMaterialSelfWrites, advance_md3_press_deadlines_system,
    attach_md3_circular_arc_materials_system, attach_md3_filled_polygon_materials_system,
    attach_md3_ripple_materials_system, attach_md3_shape_morph_materials_system,
    cleanup_md3_splash_children_system, on_md3_press_lost_to_long_press,
    on_md3_ripple_pointer_press, on_md3_ripple_pressed, on_md3_ripple_released,
    register_md3_circular_arc_shader, register_md3_filled_polygon_shader,
    register_md3_ripple_shader, register_md3_shape_morph_shader,
    update_md3_circular_arc_materials_system, update_md3_filled_polygon_materials_system,
    update_md3_ripple_materials_system, update_md3_shape_morph_materials_system,
    wake_md3_ripples_system,
};

pub mod adaptive;
pub mod backend;
pub mod components;
pub mod core;
pub mod effects;
pub mod foundations;

pub use adaptive::{
    ABOUT_CLOSE_ACTION_ID, ABOUT_TEXT_VERTICAL_SEPARATION_DP, AdaptiveNavigationChild,
    AdaptiveNavigationDestinations, AdaptiveNavigationPatternState, AdaptiveNavigationScaffold,
    FeedScaffold, LICENSE_PAGE_DEFAULT_VIEWPORT_HEIGHT_DP, LICENSE_PAGE_MAX_WIDTH_DP,
    ListDetailScaffold, Md3AboutDialog, Md3AboutDialogState, Md3AboutListTile,
    Md3AboutListTileActivated, Md3AboutListTileState, Md3AdaptiveDialog, Md3AdaptiveDialogConfig,
    Md3AdaptiveDialogPlatform, Md3CanonicalLayoutMode, Md3CanonicalPane, Md3CanonicalScaffoldState,
    Md3DetailArguments, Md3LicenseBackRequested, Md3LicenseEntry, Md3LicenseEntryView,
    Md3LicensePage, Md3LicensePageState, Md3NavigationPattern, Md3PaneRole, SupportingPaneScaffold,
    navigation_pattern_from_constraints, on_md3_detail_pop_invoked, request_canonical_detail_pop,
    show_about_dialog, show_adaptive_about_dialog, show_adaptive_dialog, show_license_page,
    sync_adaptive_navigation_system, sync_adaptive_pane_contexts_system,
    sync_canonical_scaffolds_system,
};
// The `bevy_ui` backend module is private (sealed behind these root
// re-exports); it always compiles, so the re-exports are unconditional —
// only `Md3Plugin`'s auto-registration of `Md3BevyUiPlugin` is gated by the
// `bevy_ui_backend` feature.
pub use backend::bevy_ui::{
    Md3BevyUiPlugin, apply_bevy_ui_layout_system, apply_bevy_ui_scroll_offset_system,
    sync_bevy_ui_interaction_system, sync_bevy_ui_measured_size_system,
};
/// Bevy's native `bevy_ui_widgets` types, re-exported for host convenience.
///
/// Note the scrollbar name split (WP-2/A-13): `Scrollbar`, `ScrollbarThumb`,
/// and `ScrollArea` here are Bevy's *native* widget types — the native
/// thumb drag writes `ScrollPosition` directly (clamped, no
/// rubber-band/fling) and the stock `ScrollArea` wheel path is
/// phase-blind. The foundation's own overlay markers are the distinct
/// `bevy_ui_foundation::ScrollViewScrollbarThumb` /
/// `ScrollViewScrollbarTrack` types (deprecated aliases
/// `ScrollbarThumb`/`ScrollbarTrack` in that crate), driven through
/// `ScrollViewState::apply_user_offset`. Md3 scrollables spawn the
/// foundation bundle, never the native pair.
pub use bevy::ui_widgets::{
    Checkbox, Dialog, MenuEvent, MenuItem, MenuPopup, ModalDialog, ModalDialogBarrier, RadioButton,
    RadioGroup, RequestClose, ScrollArea, Scrollbar, ScrollbarThumb, SelectedTab, Slider,
    SliderRange, SliderStep, SliderThumb, SliderValue, Tab, TabList, TextInput, ValueChange,
};
pub use bevy_ui_foundation as foundation;

/// Material scroll preset (found-scroll-sliver WP-4).
///
/// The Android platform configuration (clamping physics) for hosts
/// building scroll views by hand — pass it per view via
/// `ScrollView::scroll_config`, or insert [`material_scroll_behavior`]
/// once as the app-wide resource instead (WP-2/SCROLL-02): builder
/// spawns without their own config/physics then inherit this preset,
/// exactly like Flutter's `MaterialScrollBehavior`
/// (`material/app.dart`, `MaterialScrollBehavior`).
#[must_use]
pub fn material_scroll_config() -> foundation::ScrollConfig {
    foundation::ScrollConfig::platform(foundation::ScrollPlatform::Android)
}

/// The scroll config every hand-built Md3 scroll root spawns with
/// (found-scroll-sliver WP-13/SCROLL-17): the Material preset above,
/// with the viewport's `bounce` opt-in translated into
/// `ScrollPhysics::Bouncing` at spawn. Flutter's platform mapping is
/// the reference (`widgets/scroll_configuration.dart:227-257` — Android
/// clamping for the Material preset; bouncing is the iOS/macOS physics
/// a bouncing viewport asks for explicitly). The translation is
/// spawn-time only: later `bounce` flips on the live
/// [`Md3ScrollViewport`] do not rewrite physics — mutate the root's
/// `ScrollConfig` component (or its `ScrollViewState::physics`)
/// instead.
pub(crate) fn md3_scroll_config(bounce: bool) -> foundation::ScrollConfig {
    let mut config = material_scroll_config();
    if bounce {
        config.physics = foundation::ScrollPhysics::Bouncing;
    }
    config
}

/// Material inherited scroll behavior (WP-2/SCROLL-02).
///
/// The resource form of [`material_scroll_config`]: the Android
/// platform preset (clamping physics, `platform: Some(Android)`) plus
/// the Material indicator intent — overscroll indicators on
/// (WP-24-9/SCROLL-02: the inherited switch now spawns the default
/// glow paint on builder-silent roots; hand-built Md3 roots stamp
/// [`material_overscroll_indicator`] instead, with the scheme
/// secondary glow color), auto scrollbars off (the Android
/// preset spawns no desktop chrome; a view that wants a bar opts in
/// with `show_scrollbar(true)`, which always wins).
///
/// Insert it once when building the app —
/// `app.insert_resource(material_scroll_behavior())`, before or after
/// adding `UiFoundationPlugin` — and every foundation scroll root
/// without an explicit physics/config inherits the preset live
/// (a nearer `ScrollBehaviorComponent` pane ancestor, WP-24-8, still
/// shadows it). Nothing is seeded automatically: an app that never
/// inserts this keeps the foundation default (clamping, all drag
/// devices) unchanged.
#[must_use]
pub fn material_scroll_behavior() -> foundation::ScrollBehaviorResource {
    foundation::ScrollBehaviorResource::platform(foundation::ScrollPlatform::Android)
        .with_scrollbars(false)
        .with_overscroll(true)
}

/// The overscroll indicator Md3 scroll roots stamp at spawn
/// (WP-24-9/SCROLL-02).
///
/// The Flutter glow paint in the scheme secondary color
/// (`GlowingOverscrollIndicator` with
/// `Theme.of(context).colorScheme.secondary`,
/// `material/app.dart:905-909` — the Android/Fuchsia glow arm).
///
/// Hand-built Md3 roots (lists, tabs, drawer, dialogs, …) insert
/// this spec and spawn its glow edges through
/// `foundation::scroll::spawn_overscroll_indicator`; the foundation
/// paint system then drives the edges from the root's overscroll
/// emissions (and respawns edges a windowed reconciliation
/// despawned). Builder-spawned roots get the foundation default
/// glow from the inherited `overscroll` switch instead
/// ([`material_scroll_behavior`]); an explicit per-view spec
/// always wins over both.
#[must_use]
pub fn material_overscroll_indicator(theme: &Md3Theme) -> foundation::OverscrollIndicator {
    foundation::OverscrollIndicator::glow(theme.color_scheme().color(SemanticToken::Secondary))
}
pub use components::actions::Md3ActionsPlugin;
pub use components::selection::Md3SelectionPlugin;
pub use components::{
    ChipLeading, Md3ActionPaintedSurface, Md3ActionShape, Md3AppBar, Md3AppBarCollapse,
    Md3AppBarTitle, Md3AppBarTitleAlignment, Md3BackButton, Md3Badge, Md3BadgeAlignment,
    Md3BadgePhysicalCorner, Md3Banner, Md3BottomSheet, Md3ButtonGroup, Md3ButtonMarker,
    Md3ButtonShape, Md3ButtonSize, Md3ButtonVariant, Md3Card, Md3CardClipBehavior, Md3CardVariant,
    Md3Carousel, Md3Checkbox, Md3CheckboxListTile, Md3Chip, Md3ChipBorderOverlay, Md3ChipDeleted,
    Md3ChipKind, Md3CircleAvatar, Md3CloseButton, Md3CommonButton, Md3ContainmentPlugin,
    Md3DataTable, Md3DatePicker, Md3Dialog, Md3DialogAction, Md3DialogActionActivated,
    Md3DialogAlignment, Md3DialogKind, Md3Divider, Md3DividerHairline, Md3DropdownMenu,
    Md3DropdownMenuState, Md3ExpansionPanelList, Md3ExpansionTile, Md3ExtendedFab, Md3Fab,
    Md3FabAnimator, Md3FabLocation, Md3FabMenu, Md3FabVerticalPlacement, Md3HoverElevation,
    Md3IconAlignment, Md3IconButton, Md3List, Md3ListItem, Md3ListItemLines, Md3ListItemSpec,
    Md3ListState, Md3ListTileControlAffinity, Md3ListTitleAlignment, Md3LoadingIndicator, Md3Menu,
    Md3MenuBar, Md3MenuBarSection, Md3MenuBarState, Md3MenuKind, Md3NavigationBar,
    Md3NavigationDrawer, Md3NavigationDrawerHeader, Md3NavigationLabelBehavior,
    Md3NavigationPlugin, Md3NavigationRail, Md3PickerCancelled, Md3PopupMenuButton,
    Md3PopupMenuPosition, Md3ProgressIndicator, Md3RadioButton, Md3RadioButtonGroup,
    Md3RadioListTile, Md3RefreshIndicator, Md3Scaffold, Md3ScaffoldFooterAlignment,
    Md3ScaffoldFooterDecoration, Md3ScaffoldGeometry, Md3ScaffoldMessenger, Md3ScaffoldNoFabSlot,
    Md3ScaffoldState, Md3Search, Md3SearchViewMotion, Md3SegmentedButton, Md3SheetAnimationStyle,
    Md3SideSheet, Md3SimpleDialog, Md3SimpleDialogOption, Md3SimpleDialogOptionButton,
    Md3SimpleDialogSelected, Md3Slider, Md3SliverLinkOptions, Md3Snackbar, Md3SnackbarBehavior,
    Md3SnackbarBehaviorTag, Md3SnackbarDismissDirection, Md3SnackbarQueue, Md3SplitButton,
    Md3Stepper, Md3SubmenuButton, Md3Switch, Md3SwitchListTile, Md3TabBarView, Md3Tabs,
    Md3TextField, Md3TextInputsPlugin, Md3TextSelectionAction, Md3TextSelectionToolbar,
    Md3TimePicker, Md3ToggleButtonCell, Md3ToggleButtonItem, Md3ToggleButtons, Md3Toolbar,
    Md3Tooltip, Md3TooltipFeedbackRequested, Md3TooltipVisibility, Md3VisualDensity, ToggleButtons,
    ToggleState, md_app_bar, md_back_button, md_card, md_chip, md_close_button, md_data_table,
    md_date_picker, md_dialog, md_dropdown_menu, md_elevated_button, md_expansion_panel_list,
    md_expansion_tile, md_filled_button, md_icon_button, md_menu, md_navigation_drawer_header,
    md_outlined_button, md_section_header, md_slider, md_stepper, md_tab_bar_view, md_text_button,
    md_time_picker, md_tonal_button, md_toolbar,
};
// WP-21-2 carousel controller/event re-exports stay in their own
// statement so parallel surface WPs adding names to the big block
// above merge without rewrap conflicts.
pub use components::containment::{
    Md3CarouselController, Md3CarouselIndexChanged, Md3CarouselItemTapped,
};
// md-buttons WP-8 segmented style/insets types likewise (own statement).
pub use components::actions::groups::{Md3ExpandedInsets, Md3SegmentedStyle};
// md-nav WP-29-1 (NAV-03) bottom-app-bar builder likewise (own statement).
pub use components::{
    BOTTOM_APP_BAR_NOTCH_MARGIN_DP, Md3BottomAppBar, Md3BottomAppBarClipBehavior, md_bottom_app_bar,
};
// md-inputs WP-23-14 date-picker entry mode and show_* route wrappers likewise.
pub use components::selection::{
    Md3DatePickerEntryMode, show_date_picker, show_date_range_picker, show_time_picker,
};
// md-inputs WP-26-9 search-portal/dropdown-completion types likewise
// (own statement so parallel input WPs merge without rewrap conflicts).
pub use components::selection::{
    Md3DropdownButtonFormField, Md3DropdownButtonFormFieldState, Md3DropdownButtonItem,
    Md3DropdownCloseBehavior, Md3DropdownCloseRequested, Md3DropdownMenuFormField,
    Md3DropdownMenuFormFieldState, Md3DropdownMenuSelected, Md3DropdownOpenRequested,
};
// md-inputs WP-27-1 dropdown-button alignment slot (own statement,
// same pattern as above).
pub use components::selection::Md3DropdownButtonAlignment;
pub use core::events::{Md3SearchViewClosed, Md3SearchViewOpened, Md3TabTapped};
// md-surfaces WP-26-1 showDialog/showModalBottomSheet route types likewise
// (own statement so parallel surface WPs merge without rewrap conflicts).
pub use components::containment::{
    Md3DialogCompletion, Md3DialogRoute, Md3DialogRouteOutcome, Md3SheetAnchorPoint,
    Md3SheetCompletion, Md3SheetRoute, Md3SheetRouteOutcome, show_dialog, show_dialog_with_content,
    show_modal_bottom_sheet,
};
// md-surfaces WP-27-1 card/dialog override types likewise (own statement).
pub use components::containment::{
    Md3CardBorderOverlay, Md3DialogClipBehavior, SIMPLE_DIALOG_TITLE_PADDING,
};
// md-surfaces WP-27-3 bottom-sheet clip/drag/outcome types likewise (own statement).
pub use components::containment::{
    Md3BottomSheetClipBehavior, Md3DialogOutcomeReceiver, Md3SheetDragEnded, Md3SheetDragStarted,
    Md3SheetOutcomeReceiver, Md3TraversalEdgeBehavior, TraversalEdgeBehavior,
    show_dialog_with_outcome_and_content, show_dialog_with_outcome_channel,
    show_modal_bottom_sheet_with_content, show_modal_bottom_sheet_with_outcome_and_content,
    show_modal_bottom_sheet_with_outcome_channel,
};
// md-surfaces WP-28-2 generic pop-value routes + shared traversal lifecycle
// (own statement so parallel surface WPs merge without rewrap conflicts).
pub use components::containment::{
    Md3RouteValuePopped, Md3RouteValueReceiver, pop_route_with_value, show_dialog_with_value,
    show_dialog_with_value_and_content, show_modal_bottom_sheet_with_value,
    show_modal_bottom_sheet_with_value_and_content,
};
pub use core::a11y::{
    Md3A11yPlugin, Md3A11yToggled, Md3LiveRegion, Md3NativeKeyboardActivation,
    sync_focus_ring_visual_system,
};
pub use core::assets::{
    FontRole, MATERIAL_SYMBOL_GLYPHS, Md3ButtonIcon, Md3FontFamily, Md3FontRegistry,
    Md3IconFontOverride, Md3IconGlyph, Md3IconId, Md3IconRegistry, Md3IconResolution,
    Md3TextFontOverride, apply_md3_font_overrides_system, material_symbol_glyph,
    populate_foundation_icon_registry, sync_md3_icon_glyphs_system,
};
pub use core::interaction::{
    Md3InteractionState, Md3LongPress, Md3LongPressable, Md3MouseCursor, Md3ScrolledUnder,
    Md3TouchGestureState, sync_md3_scrolled_under_system,
};
pub use core::layout::{Md3LayoutSpec, Md3MeasuredSize, Md3ScrollViewport, Md3VirtualListState};
pub use core::states::{Md3Disabled, Md3Focused, Md3Pressed, Md3Selected};
pub use effects::{
    DEFAULT_CORNER_RADIUS_PX, DEFAULT_WAVE_AMPLITUDE, DRAGGED_STATE_ALPHA, HOVER_STATE_FADE_SECS,
    INK_WELL_FOCUS_ALPHA, INK_WELL_HOVER_ALPHA, Md3ArcCapMode, Md3BaseElevation,
    Md3CircularArcMaterial, Md3CircularArcPaint, Md3FilledPolygonMaterial, Md3FilledPolygonPaint,
    Md3HighlightChannel, Md3MaxSplashes, Md3ResolvedStateTint, Md3RippleMaterial,
    Md3RipplePressPoint, Md3RippleSparkleSeed, Md3RippleSplashAlpha, Md3RippleState,
    Md3ShapeMorphMaterial, Md3ShapeMorphState, Md3SplashFactory, Md3StackedHighlights,
    Md3StateLayerFade, PRESSED_STATE_ALPHA, PRESSED_STATE_FADE_SECS, SHAPE_MORPH_DURATION_SECS,
    SPARKLE_CONSTANT_SEED, morph_shape_shader_id,
};
pub use foundations::breakpoints::{
    DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect,
    Md3AutoPaneViewportContext, Md3ViewportContext, Md3ViewportContextComponent,
    ViewportOrientation, nearest_viewport_context,
};
pub use foundations::button_style::{Md3ButtonSide, Md3ButtonStyle};
pub use foundations::color::{
    ContrastLevel, Md3ColorScheme, SchemeVariant, SemanticToken, TEXT_CONTRAST_PAIRS,
    UI_CONTRAST_PAIRS,
};
pub use foundations::component_theme_lerp::{Md3ComponentThemeLerp, lerp_component_theme};
pub use foundations::component_themes::{
    Md3AppBarThemeData, Md3CardThemeData, Md3ChipThemeData, Md3DialogThemeData,
    Md3DividerThemeData, Md3FabSizeConstraints, Md3FloatingActionButtonThemeData, Md3MenuThemeData,
    Md3NavigationBarThemeData, Md3TabBarThemeData,
};
pub use foundations::component_themes_buttons::{
    Md3ElevatedButtonThemeData, Md3FilledButtonThemeData, Md3IconButtonThemeData,
    Md3OutlinedButtonThemeData, Md3SegmentedButtonThemeData, Md3TextButtonThemeData,
    Md3ToggleButtonsThemeData,
};
pub use foundations::component_themes_more::{
    Md3BadgeThemeData, Md3BannerThemeData, Md3BottomSheetThemeData, Md3CarouselThemeData,
    Md3DataTableThemeData, Md3DatePickerDayKind, Md3DatePickerThemeData, Md3ExpansionTileThemeData,
    Md3IconThemeData, Md3ListTileThemeData, Md3NavigationDrawerThemeData,
    Md3NavigationRailThemeData, Md3ProgressIndicatorThemeData, Md3SearchBarThemeData,
    Md3SearchViewThemeData, Md3SnackBarThemeData, Md3TimePickerThemeData, Md3TooltipThemeData,
};
pub use foundations::component_themes_rest::{
    BUTTON_THEME_DEFAULT_HEIGHT_DP, BUTTON_THEME_DEFAULT_MIN_WIDTH_DP, Md3BottomAppBarThemeData,
    Md3BottomNavigationBarThemeData, Md3ButtonTextTheme, Md3ButtonThemeData, Md3DrawerThemeData,
    Md3DropdownMenuThemeData, Md3MenuAnchorThemeData, Md3MenuBarThemeData, Md3MenuButtonThemeData,
    Md3MenuStyleData, Md3ScrollbarThemeData, Md3TextSelectionThemeData,
};
pub use foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeElevationBoxShadowTable, ThemeShadowColor,
    sync_theme_elevation_shadows_system,
};
pub use foundations::input_decoration_theme::{
    Md3FloatingLabelAlignment, Md3FloatingLabelBehavior, Md3InputBorder, Md3InputBorderSpec,
    Md3InputBorderThemeData, Md3InputDecorationConstraints, Md3InputDecorationThemeData,
};
pub use foundations::media_query_sync::{
    sync_md3_media_query_projection_system, sync_md3_window_viewport_contexts_system,
};
pub use foundations::motion::{
    DurationToken, EasingToken, MotionTokens, REDUCED_MOTION_SCALE, SpringPreset,
};
pub use foundations::safe_area_sync::{
    Md3SafeAreaPolicy, capture_md3_safe_area_bases_system, sync_md3_safe_area_system,
};
pub use foundations::scrollbar_theme_sync::sync_md3_scrollbar_theme_system;
pub use foundations::shape::{MorphShapeId, ShapeSpec, ShapeToken, ThemeShape};
pub use foundations::state_property::{Md3StateColor, Md3StateProperty, Md3StateResolver};
pub use foundations::text_theme::{
    Md3DefaultTextStyle, Md3ScriptCategory, Md3TextTheme, Md3TextThemeApply, Md3Typography,
    PartialTypeStyle, ThemeTypographyPatch,
};
#[allow(
    deprecated,
    reason = "back-compat re-export of the deprecated density-preset enum (WP-3)"
)]
pub use foundations::theme::{
    BASELINE_SEED, DEFAULT_SEED, LayoutDirection, MAX_TEXT_SCALE, MIN_TEXT_SCALE, Md3InkColors,
    Md3MaterialTapTargetSize, Md3SchemeCache, Md3Theme, Md3ThemeDensity, ResolvedTheme,
    ThemeBackgroundColor, ThemeBorderColor, ThemeBorderTopTransparent, ThemeColorAlpha,
    ThemeColorExact, ThemeContext, ThemeIconColor, ThemeMode, ThemeTextColor,
    nearest_theme_context, sync_theme_colors_system,
};
// WP-31/THEME-01 action-icon theme types (own statement so parallel
// surface WPs adding names above merge without rewrap conflicts).
pub use foundations::theme::{Md3ActionIconKind, Md3ActionIconThemeData};
pub use foundations::theme_geometry_sync::{
    Md3ResolvedThemeGeometry, Md3ThemeGeometryBinding, sync_theme_geometry_system,
};
pub use foundations::theme_scope::{
    ThemeScope, nearest_theme_scope, theme_for_entity, theme_for_spawn_parent,
};
pub use foundations::theme_transition::{
    Md3ThemeTransition, Md3TransitionalScheme, Md3TransitionalTheme, THEME_CHANGE_DURATION_SECS,
    advance_theme_transition_system,
};
pub use foundations::typography::{
    Md3AppliedTextColor, Md3TextColorExplicit, ThemeTextScaleClamp, ThemeTypography,
    ThemeTypographyStyle, TypeScaleToken, TypeStyle, nearest_custom_typography_style,
    nearest_default_text_style, nearest_text_scale_clamp, nearest_typography,
    sync_theme_typography_system,
};
pub use foundations::typography_aggregate::Md3TargetPlatform;

// Crate-private numeric conversions shared by the components, re-exported
// from the foundation crate's canonical helpers.
pub(crate) use bevy_ui_foundation::numeric::{
    f32_to_i32, f32_to_u8, f32_to_usize, i32_to_f32, i32_to_u8, i64_to_u8, isize_to_usize,
    u32_to_f32, usize_to_f32, usize_to_isize,
};

/// Marker resource making [`Md3CorePlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct Md3CoreRegistered;

/// Registers the headless-safe Material Design 3 core.
///
/// The plugin
/// * initialises [`Md3Theme`], [`Md3ViewportContext`], [`Md3FontRegistry`],
///   [`Md3SchemeCache`], and [`Md3IconRegistry`],
/// * registers [`Md3A11yPlugin`] so `AccessKit`
///   synchronisation, the focus ring, and keyboard traversal are active by
///   default,
/// * keeps [`Md3ViewportContext`] in sync with the primary window,
/// * ensures the widget observers and input-focus navigation plugins exist,
/// * registers the ripple observers and the theme/effect sync systems, and
/// * registers [`UiMaterialPlugin`]s plus the embedded shaders only when
///   [`RenderPlugin`] is present.
///
/// Every step is idempotent: plugins are added only when missing, so the core
/// can be layered on top of `DefaultPlugins` without duplicate observers.
///
/// Plugin-ordering precondition: the headless-vs-full widget decision,
/// focused-input dispatch registration, native keyboard-activation
/// ownership, and renderer/material registration are (re)evaluated in
/// [`Plugin::finish`] against the final plugin set, so hosts may add
/// `DefaultPlugins` (or `RenderPlugin`/`InputPlugin`) either before or
/// after `Md3CorePlugin`.
///
/// System-ordering precondition: the `Update` chain registered here is
/// load-bearing — viewport context, then safe-area folding, then theme
/// colours, then elevation shadows, typography, and
/// font overrides, then ripple attach/update (whose palette paint blends
/// over the token colours), then hover-elevation/border syncs, then shape
/// morph attach/update. Hosts adding their own theme-sensitive systems
/// should order them with `.after(sync_theme_colors_system)` (or the
/// relevant named system) instead of assuming insertion order.
#[derive(Debug, Default, Clone, Copy)]
pub struct Md3CorePlugin;

/// Registers the opt-in theme-transition resources and step system.
///
/// [`Md3ThemeTransition`] is finished by default (inert); hosts insert
/// a running transition to animate a theme switch. The step system is
/// ordered before [`sync_theme_colors_system`] so each frame's blend
/// is published into [`Md3TransitionalTheme`] /
/// [`Md3TransitionalScheme`] before bindings resolve against it. The
/// shared scheme cache is initialised here too — it backs the same
/// resolution path the colour sync reads.
fn register_md3_theme_transition(app: &mut App) {
    app.init_resource::<Md3ThemeTransition>()
        .init_resource::<Md3TransitionalScheme>()
        .init_resource::<Md3TransitionalTheme>()
        .init_resource::<Md3SchemeCache>();
    app.add_systems(
        Update,
        advance_theme_transition_system.before(sync_theme_colors_system),
    );
}

/// Registers the ripple/shape-morph `UiMaterialPlugin`s and embedded
/// shaders when the host application has a renderer.
fn register_md3_effect_shaders(app: &mut App) {
    if !app.is_plugin_added::<RenderPlugin>() {
        return;
    }
    if !app.is_plugin_added::<UiMaterialPlugin<Md3RippleMaterial>>() {
        app.add_plugins(UiMaterialPlugin::<Md3RippleMaterial>::default());
    }
    if !app.is_plugin_added::<UiMaterialPlugin<Md3ShapeMorphMaterial>>() {
        app.add_plugins(UiMaterialPlugin::<Md3ShapeMorphMaterial>::default());
    }
    if !app.is_plugin_added::<UiMaterialPlugin<Md3CircularArcMaterial>>() {
        app.add_plugins(UiMaterialPlugin::<Md3CircularArcMaterial>::default());
    }
    if !app.is_plugin_added::<UiMaterialPlugin<Md3FilledPolygonMaterial>>() {
        app.add_plugins(UiMaterialPlugin::<Md3FilledPolygonMaterial>::default());
    }
    let _ = register_md3_ripple_shader(app);
    let _ = register_md3_shape_morph_shader(app);
    let _ = register_md3_circular_arc_shader(app);
    let _ = register_md3_filled_polygon_shader(app);
}

/// Registers the ripple observers and the ordered `Update` chain
/// (extracted from `build` for its line budget).
fn register_md3_core_update_chain(app: &mut App) {
    app.init_resource::<Md3RippleMaterialSelfWrites>();
    app.add_observer(on_md3_ripple_pointer_press)
        .add_observer(on_md3_ripple_pressed)
        .add_observer(on_md3_ripple_released)
        .add_observer(on_md3_press_lost_to_long_press)
        .add_systems(
            Update,
            advance_md3_press_deadlines_system.before(sync_bevy_ui_interaction_system),
        )
        // Canonical list/detail back handling (WP-27-3/ADAPT-21):
        // a popped nested detail route clears the detail selection.
        .add_observer(on_md3_detail_pop_invoked)
        .add_systems(
            Update,
            (
                // One merged Local-guided sync owns the window size
                // and the bidirectional insets projection (the
                // former viewport sync + safe-area bridge pair).
                sync_md3_viewport_context_system,
                // Foundation media-query projection (WP-6): geometry and
                // brightness settle after the context derivation and
                // before the foundation display-feature publication so a
                // route wrapper publishes this frame's projected data
                // (ADAPT-29).
                sync_md3_media_query_projection_system,
                // MAT-06: mirror the `Md3ScrolledUnder` marker into the
                // interaction flag before any resolver reads it.
                sync_md3_scrolled_under_system,
            )
                .chain()
                // Foundation media-query sync must observe the foundation
                // resources before the Md3 inset bridge writes them: running
                // it after would seed the generic view_padding from this
                // frame's Md3 context and defeat the projection's first-frame
                // primed-side rule (clearing display features/size).
                .after(bevy_ui_foundation::sync_media_query_system)
                .before(bevy_ui_foundation::resolve_display_feature_sub_screens_system),
        )
        .add_systems(
            Update,
            (
                // Safe-area folding runs after the foundation
                // display-feature apply (which publishes the route
                // wrapper's reduced child media query, ADAPT-29) and
                // before every other system that reads node geometry:
                // capture first so a surface spawned this frame is
                // folded against its spawn geometry.
                capture_md3_safe_area_bases_system,
                sync_md3_safe_area_system,
            )
                .chain()
                .after(bevy_ui_foundation::apply_display_feature_sub_screens_system)
                .after(sync_md3_media_query_projection_system),
        )
        .add_systems(
            Update,
            (
                sync_md3_motion_to_primitives_system,
                sync_theme_colors_system,
                // WP-27-2/ADAPT-19: the elevation sync stamps
                // `BoxShadow` via commands on every
                // `ThemeElevation` surface; ordered explicitly
                // before the scaffold messenger (which despawns
                // snackbar surfaces) so an unrelated schedule
                // reshuffle — the foundation view-wrapper sync
                // flipped the executor tie-break — can never stamp
                // a despawned surface. Same hardening shape as the
                // ripple ordering below.
                sync_theme_elevation_shadows_system
                    .before(components::navigation::sync_md3_scaffold_messenger_system),
                sync_theme_typography_system,
                components::containment::surfaces::sync_card_theme_bindings_system,
                components::containment::surfaces::sync_theme_shape_system,
                sync_md3_scrollbar_theme_system,
                apply_md3_font_overrides_system,
                // Registry-driven glyph overrides run after the font overrides
                // and after the widget repaint systems that may rewrite icon
                // text from the static tables: the host registration wins.
                sync_md3_icon_glyphs_system,
                attach_md3_ripple_materials_system,
                // WP-25-3/FOK-18: the ripple paint reads the
                // focused flag `sync_focus_interaction_state_system`
                // mirrors from `InputFocus` — order it explicitly
                // so focused elevation/state paints in the same
                // frame focus lands instead of lagging one frame
                // whenever unrelated systems (e.g. the foundation
                // root-tab-group materialization) reshuffle the
                // schedule.
                update_md3_ripple_materials_system
                    .after(core::a11y::sync_focus_interaction_state_system),
                cleanup_md3_splash_children_system,
                components::actions::buttons::sync_action_hover_elevations_system,
                components::actions::buttons::sync_outlined_button_focus_borders_system,
                attach_md3_shape_morph_materials_system,
                update_md3_shape_morph_materials_system,
                attach_md3_circular_arc_materials_system,
                update_md3_circular_arc_materials_system,
                attach_md3_filled_polygon_materials_system,
                update_md3_filled_polygon_materials_system,
            )
                .chain()
                .after(sync_md3_safe_area_system),
        )
        // #369: sleeping (settled) ripples wake here when an input
        // changed, between material attach and the per-frame
        // update. Registered separately (the chain tuple above is
        // at Bevy's 20-system limit) and ordered by identity.
        .add_systems(
            Update,
            wake_md3_ripples_system
                .after(attach_md3_ripple_materials_system)
                .before(update_md3_ripple_materials_system),
        )
        .add_systems(
            Update,
            components::containment::surfaces::sync_card_disabled_system
                .after(sync_theme_colors_system),
        );
}

/// Registers the per-window viewport-context mirrors.
///
/// Every window entity carries its own `Md3ViewportContextComponent`
/// (WP-24-3/ADAPT-04), refreshed after the media-query projection settles
/// and before the safe-area fold reads the nearest context. Kept out of
/// `build` for its line budget.
fn register_md3_per_window_contexts(app: &mut App) {
    app.add_systems(
        Update,
        sync_md3_window_viewport_contexts_system
            .after(sync_md3_media_query_projection_system)
            .before(sync_md3_safe_area_system),
    );
}

impl Plugin for Md3CorePlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<Md3CoreRegistered>() {
            return;
        }
        app.init_resource::<Md3Theme>()
            .init_resource::<Md3ViewportContext>()
            .init_resource::<Md3FontRegistry>()
            .init_resource::<Md3IconRegistry>();
        register_md3_theme_transition(app);

        // Accessibility is headless-safe, so it belongs to the core bundle:
        // hosts get `AccessKit` synchronisation, the focus ring, and keyboard
        // traversal without opting in. `Md3A11yPlugin` guards its own
        // `AccessibilityPlugin` registration, so adding it here never
        // duplicates `DefaultPlugins` or an explicit addition by the host.
        if !app.is_plugin_added::<Md3A11yPlugin>() {
            app.add_plugins(Md3A11yPlugin);
        }

        // `InputFocus` is required by widget observers and menu systems. The
        // plugin is headless-safe (it only touches a window when one exists).
        if !app.is_plugin_added::<InputFocusPlugin>() {
            app.add_plugins(InputFocusPlugin);
        }

        // Full widget observers (including pointer-focus, popover, and text
        // input IME) need `bevy_ui`, picking, and window resources; minimal
        // headless apps still register every headless-safe widget observer so
        // CI tests exercise the exact same native widget state machines.
        if !app.is_plugin_added::<ButtonPlugin>() {
            let full_widgets = app.is_plugin_added::<UiPlugin>()
                && app.is_plugin_added::<PickingPlugin>()
                && app.is_plugin_added::<WindowPlugin>();
            if full_widgets {
                app.add_plugins(UiWidgetsPlugins);
                // Canonical cursor owner (WP-27-1/F-27): the picking
                // `CursorIconPlugin` (not part of `UiWidgetsPlugins`)
                // consumes the `EntityCursor` stamps below; guarded
                // so a host registration is kept exactly once. The
                // foundation probe seeded later in this `build` (and
                // re-evaluated in `finish`) gates the backend writer.
                if !app.is_plugin_added::<bevy::picking::cursor::CursorIconPlugin>() {
                    app.add_plugins(bevy::picking::cursor::CursorIconPlugin);
                }
            } else {
                app.init_resource::<Time>()
                    .init_resource::<UiScale>()
                    .init_resource::<PointerCaptureMap>()
                    .add_plugins((
                        ButtonPlugin,
                        CheckboxPlugin,
                        RadioGroupPlugin,
                        SliderPlugin,
                        TabPlugin,
                        MenuPlugin,
                        DialogPlugin,
                        ModalDialogPlugin,
                        ScrollAreaPlugin,
                        ScrollbarPlugin,
                    ));
            }
        }

        // Focused-input dispatch reads keyboard, mouse, and gamepad messages
        // that only exist when `InputPlugin` is present.
        if app.is_plugin_added::<InputPlugin>() && !app.is_plugin_added::<InputDispatchPlugin>() {
            app.add_plugins(InputDispatchPlugin);
        }
        // Record whether native widgets own keyboard activation (see
        // `Md3NativeKeyboardActivation`); `finish` recomputes this against
        // the final plugin set for hosts that add `InputPlugin` later.
        app.insert_resource(Md3NativeKeyboardActivation(
            app.is_plugin_added::<InputDispatchPlugin>(),
        ));
        if !app.is_plugin_added::<TabNavigationPlugin>() {
            app.add_plugins(TabNavigationPlugin);
        }
        if !app.is_plugin_added::<DirectionalNavigationPlugin>() {
            app.add_plugins(DirectionalNavigationPlugin);
        }

        if !app.is_plugin_added::<bevy_ui_foundation::UiFoundationPlugin>() {
            app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
        }
        if let Some(mut registry) = app
            .world_mut()
            .get_resource_mut::<bevy_ui_foundation::UiIconRegistry>()
        {
            populate_foundation_icon_registry(&mut registry);
        }

        register_md3_core_update_chain(app);
        // Per-pane viewport contexts (WP-19-1/ADAPT-01): derive each
        // adaptive scaffold pane's `Md3ViewportContextComponent`
        // from its measured `ComputedNode` content box, in the same
        // post-layout slot the foundation `LayoutBuilder` uses.
        // `sync_adaptive_navigation_system` runs directly after it
        // in the same PostLayout pass (ADAPT-10): a pane resize swaps
        // the bar/rail surface in the frame the new measurement
        // lands instead of one frame later (it also reads the
        // measured size directly, so standalone registrations
        // classify pane-locally too). The destination-index focus
        // restore completes on the following pass, once the spawned
        // surface has flushed through the command queue.
        app.add_systems(
            PostUpdate,
            sync_adaptive_pane_contexts_system
                .in_set(bevy::ui::UiSystems::PostLayout)
                .after(bevy::ui::widget::text_system),
        );
        app.add_systems(
            PostUpdate,
            sync_adaptive_navigation_system
                .in_set(bevy::ui::UiSystems::PostLayout)
                .after(sync_adaptive_pane_contexts_system),
        );
        // Runtime canonical scaffolds (WP-27-3/ADAPT-21): pane hosts,
        // display toggling, cached detail arguments, focus tracking,
        // and nested PopScope/BlockSemantics wiring, in the same
        // post-layout pass after the pane contexts are published.
        app.add_systems(
            PostUpdate,
            sync_canonical_scaffolds_system
                .in_set(bevy::ui::UiSystems::PostLayout)
                .after(sync_adaptive_pane_contexts_system)
                .after(sync_adaptive_navigation_system),
        );
        register_md3_per_window_contexts(app);
        // Containment frame systems (expansion-tile animation). Headless-safe,
        // so it belongs to the core bundle; `is_plugin_added` keeps hosts that
        // add `Md3ContainmentPlugin` themselves from double-registering it.
        if !app.is_plugin_added::<Md3ContainmentPlugin>() {
            app.add_plugins(Md3ContainmentPlugin);
        }
        register_md3_effect_shaders(app);
        // Bundled fonts for the `default-assets` registry (no-op without
        // the feature or without an `AssetPlugin`; `finish` retries for
        // hosts that add this plugin before `AssetPlugin`).
        #[cfg(feature = "default-assets")]
        core::assets::register_embedded_default_fonts(app);
        app.init_resource::<Md3CoreRegistered>();
    }

    /// Re-evaluates build-time plugin-presence decisions against the final
    /// plugin set.
    ///
    /// `build` runs when `Md3CorePlugin` is added, which is too early to
    /// know whether the host will still add `DefaultPlugins` (or just
    /// `InputPlugin`/`RenderPlugin`) afterwards — the previous behaviour
    /// permanently locked such hosts into the headless widget subset with
    /// no focused-input dispatch and no GPU materials. `finish` runs after
    /// every plugin is built, so late decisions made here are correct for
    /// both orderings; every addition is individually guarded by
    /// `is_plugin_added`, keeping the step idempotent.
    fn finish(&self, app: &mut App) {
        // Focused-input dispatch + native activation ownership.
        if app.is_plugin_added::<InputPlugin>() && !app.is_plugin_added::<InputDispatchPlugin>() {
            app.add_plugins(InputDispatchPlugin);
        }
        app.insert_resource(Md3NativeKeyboardActivation(
            app.is_plugin_added::<InputDispatchPlugin>(),
        ));

        // Full widget stack added after this plugin: fill in any
        // `UiWidgetsPlugins` constituents `build` could not see (the
        // headless subset covers the state machines but not text input,
        // list boxes, popovers, or pointer focus).
        if app.is_plugin_added::<UiPlugin>()
            && app.is_plugin_added::<PickingPlugin>()
            && app.is_plugin_added::<WindowPlugin>()
        {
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
            // Canonical cursor owner (WP-27-1/F-27), guarded like the
            // rest of the full-widget subset: hosts that add the
            // plugin themselves keep exactly one registration.
            if !app.is_plugin_added::<bevy::picking::cursor::CursorIconPlugin>() {
                app.add_plugins(bevy::picking::cursor::CursorIconPlugin);
            }
        }

        // Defense-in-depth for the text-input probe: the block above may
        // have just added `TextInputPlugin` (or the host added it after
        // this plugin's `build`), so re-evaluate
        // `Md3NativeTextEditingEnabled` against the final plugin set here.
        // `Md3TextInputsPlugin::finish` runs the same refresh; keeping both
        // makes the probe correct regardless of which Md3 plugin a host
        // added before its text plugins.
        bevy_ui_foundation::refresh_native_text_input_active(app);

        // Cursor-icon probe (WP-27-1/F-27): the block above may have
        // just registered `CursorIconPlugin`, after the foundation
        // plugin latched its probe in its own `build` — re-evaluate
        // against the final plugin set so the backend stamps
        // `EntityCursor` instead of writing the window directly.
        bevy_ui_foundation::refresh_native_cursor_icon_active(app);

        // Order opacity propagation after the theme-colour sync so its base
        // capture observes theme-resolved colours, not spawn-time seeds.
        app.configure_sets(
            Update,
            bevy_ui_foundation::OpacityPropagationSet.after(sync_theme_colors_system),
        );

        // Renderer added after this plugin: register materials + shaders.
        if app.is_plugin_added::<RenderPlugin>() {
            if !app.is_plugin_added::<UiMaterialPlugin<Md3RippleMaterial>>() {
                app.add_plugins(UiMaterialPlugin::<Md3RippleMaterial>::default());
            }
            if !app.is_plugin_added::<UiMaterialPlugin<Md3ShapeMorphMaterial>>() {
                app.add_plugins(UiMaterialPlugin::<Md3ShapeMorphMaterial>::default());
            }
            if !app.is_plugin_added::<UiMaterialPlugin<Md3CircularArcMaterial>>() {
                app.add_plugins(UiMaterialPlugin::<Md3CircularArcMaterial>::default());
            }
            if !app.is_plugin_added::<UiMaterialPlugin<Md3FilledPolygonMaterial>>() {
                app.add_plugins(UiMaterialPlugin::<Md3FilledPolygonMaterial>::default());
            }
            let _ = register_md3_ripple_shader(app);
            let _ = register_md3_shape_morph_shader(app);
            let _ = register_md3_circular_arc_shader(app);
            let _ = register_md3_filled_polygon_shader(app);
        }
        // See `build`: embedded default fonts, retried here because the
        // `AssetPlugin` (and thus the embedded registry) may only have
        // been added after this plugin's `build` ran.
        #[cfg(feature = "default-assets")]
        core::assets::register_embedded_default_fonts(app);
    }
}

/// Sanitised edge quadruple snapshot of both inset truths after the
/// last projection, tracked in a [`bevy::ecs::system::Local`] (the
/// `sync_reduced_motion` pattern) so the sync's own writes are never
/// mistaken for host changes on the next frame.
///
/// The foundation [`bevy_ui_foundation::SafeAreaInsets`] type doubles
/// as the plain edge quadruple for every group (basis, view insets,
/// derived padding); the three foundation resources and the three Md3
/// context fields each carry one group.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct PreviousInsets {
    /// Effective basis resolved by the last projection.
    basis: bevy_ui_foundation::SafeAreaInsets,
    /// Effective view insets resolved by the last projection.
    view_insets: bevy_ui_foundation::SafeAreaInsets,
    /// Last seen Md3 `safe_area` (derived padding mirror).
    md3_safe_area: bevy_ui_foundation::SafeAreaInsets,
    /// Last seen Md3 `view_padding` (basis mirror).
    md3_view_padding: bevy_ui_foundation::SafeAreaInsets,
    /// Last seen Md3 `view_insets`.
    md3_view_insets: bevy_ui_foundation::SafeAreaInsets,
    /// Last seen foundation `SafeAreaInsets` (derived padding mirror).
    foundation_safe_area: bevy_ui_foundation::SafeAreaInsets,
    /// Last seen foundation `ViewPaddingInsets` (basis).
    foundation_view_padding: bevy_ui_foundation::SafeAreaInsets,
    /// Last seen foundation `ViewInsets`.
    foundation_view_insets: bevy_ui_foundation::SafeAreaInsets,
}

/// The basis / view-insets / derived-padding triple one projection
/// settles on, as sanitised edge quadruples.
struct ResolvedInsets {
    basis: bevy_ui_foundation::SafeAreaInsets,
    view_insets: bevy_ui_foundation::SafeAreaInsets,
    padding: bevy_ui_foundation::SafeAreaInsets,
}

/// Flattens an Md3 inset value into a sanitised edge quadruple.
const fn md3_insets_quadruple(
    insets: foundations::breakpoints::SafeAreaInsets,
) -> bevy_ui_foundation::SafeAreaInsets {
    bevy_ui_foundation::SafeAreaInsets::new(insets.top, insets.right, insets.bottom, insets.left)
}

/// Flattens a foundation inset resource into a sanitised edge quadruple.
const fn safe_area_quadruple(
    insets: &bevy_ui_foundation::SafeAreaInsets,
) -> bevy_ui_foundation::SafeAreaInsets {
    bevy_ui_foundation::SafeAreaInsets::new(insets.top, insets.right, insets.bottom, insets.left)
}

/// Flattens the foundation view-padding resource into a quadruple.
const fn view_padding_quadruple(
    insets: &bevy_ui_foundation::ViewPaddingInsets,
) -> bevy_ui_foundation::SafeAreaInsets {
    bevy_ui_foundation::SafeAreaInsets::new(insets.top, insets.right, insets.bottom, insets.left)
}

/// Flattens the foundation view-insets resource into a quadruple.
const fn view_insets_quadruple(
    insets: &bevy_ui_foundation::ViewInsets,
) -> bevy_ui_foundation::SafeAreaInsets {
    bevy_ui_foundation::SafeAreaInsets::new(insets.top, insets.right, insets.bottom, insets.left)
}

/// Returns `true` when every edge of a sanitised quadruple is zero.
fn quadruple_is_zero(quadruple: bevy_ui_foundation::SafeAreaInsets) -> bool {
    quadruple.top == 0.0
        && quadruple.right == 0.0
        && quadruple.bottom == 0.0
        && quadruple.left == 0.0
}

/// Derives Flutter's `MediaQuery.padding` (`max(0, basis - view_insets)`
/// per edge, `widgets/media_query.dart`) from sanitised quadruples.
fn derived_padding_quadruple(
    basis: bevy_ui_foundation::SafeAreaInsets,
    view_insets: bevy_ui_foundation::SafeAreaInsets,
) -> bevy_ui_foundation::SafeAreaInsets {
    bevy_ui_foundation::SafeAreaInsets::new(
        (basis.top - view_insets.top).max(0.0),
        (basis.right - view_insets.right).max(0.0),
        (basis.bottom - view_insets.bottom).max(0.0),
        (basis.left - view_insets.left).max(0.0),
    )
}

/// Resolves the one inset truth both sides project to.
///
/// Each group — basis (`view_padding`), transient insets (`view_insets`),
/// and the legacy safe-area mirror — is resolved independently against
/// `previous`: whichever side changed since the last projection wins that
/// group, and the foundation side wins a same-group tie (it is the single
/// inset source).
///
/// The safe-area group only ever acts as a *legacy basis*: while no basis
/// change arrived and one of these holds, a safe-area change on either side
/// (the pre-existing direct-field host pattern) becomes the basis:
/// * the resolved view insets are zero (pure legacy mode — without transient
///   insets Flutter's padding and view padding coincide),
/// * no basis was established yet (a first-frame host that drives only the
///   keyboard against the legacy safe area must not lose that basis).
///
/// Otherwise the derived padding is recomputed from basis and view insets and
/// safe-area writes are overwritten by the projection. The derived value is
/// never fed back into the basis, so an open keyboard cannot erode it frame
/// over frame.
fn resolve_inset_projection(
    md3_safe_area: bevy_ui_foundation::SafeAreaInsets,
    md3_view_padding: bevy_ui_foundation::SafeAreaInsets,
    md3_view_insets: bevy_ui_foundation::SafeAreaInsets,
    foundation_safe_area: Option<bevy_ui_foundation::SafeAreaInsets>,
    foundation_view_padding: Option<bevy_ui_foundation::SafeAreaInsets>,
    foundation_view_insets: Option<bevy_ui_foundation::SafeAreaInsets>,
    previous: &PreviousInsets,
) -> ResolvedInsets {
    // A missing foundation resource mirrors the Md3 side virtually, so
    // it can never register as a change (headless/manual scheduling).
    let found_safe = foundation_safe_area.unwrap_or(md3_safe_area);
    let found_view_padding = foundation_view_padding.unwrap_or(md3_view_padding);
    let found_view_insets = foundation_view_insets.unwrap_or(md3_view_insets);

    let basis_changed_md3 = md3_view_padding != previous.md3_view_padding;
    let basis_changed_foundation =
        foundation_view_padding.is_some() && found_view_padding != previous.foundation_view_padding;
    let view_insets_changed_md3 = md3_view_insets != previous.md3_view_insets;
    let view_insets_changed_foundation =
        foundation_view_insets.is_some() && found_view_insets != previous.foundation_view_insets;
    let safe_area_changed_md3 = md3_safe_area != previous.md3_safe_area;
    let safe_area_changed_foundation =
        foundation_safe_area.is_some() && found_safe != previous.foundation_safe_area;

    let view_insets = if view_insets_changed_foundation {
        found_view_insets
    } else if view_insets_changed_md3 {
        md3_view_insets
    } else {
        previous.view_insets
    };

    let mut basis = if basis_changed_foundation {
        found_view_padding
    } else if basis_changed_md3 {
        md3_view_padding
    } else {
        previous.basis
    };
    if !basis_changed_md3
        && !basis_changed_foundation
        && (quadruple_is_zero(view_insets) || quadruple_is_zero(previous.basis))
    {
        // Legacy basis adoption: a direct safe-area write is a basis
        // write in the old model — in pure legacy mode, and on the
        // first frames before any basis was established (keyboard-first
        // hosts shrink the legacy basis instead of losing it).
        if safe_area_changed_foundation {
            basis = found_safe;
        } else if safe_area_changed_md3 {
            basis = md3_safe_area;
        }
    }

    let padding = derived_padding_quadruple(basis, view_insets);
    ResolvedInsets {
        basis,
        view_insets,
        padding,
    }
}

/// Keeps [`Md3ViewportContext`] in sync with the primary window and
/// reconciles the inset truths of the context and the foundation
/// resources bidirectionally.
///
/// Runs in `Md3CorePlugin`'s `Update` chain (first), gated on
/// `Changed<Window>`: when the primary window's logical size or scale
/// factor differs from the stored one, the context is updated in place
/// (insets retained; a pure scale-factor change with no size change
/// also lands).
///
/// While no primary window exists the first changed window drives the
/// resource instead (the foundation media-query fallback, WP-24-3/ADAPT-04);
/// a secondary window's resize never rewrites the resource while a primary
/// exists.
///
/// Per-window component mirrors for *every* window are maintained separately
/// by `sync_md3_window_viewport_contexts_system`.
///
/// For insets this system is the merged successor of the former viewport sync
/// (foundation → context mirror) and safe-area bridge (context → foundation).
///
/// One [`bevy::ecs::system::Local`]-guided projection (see
/// `resolve_inset_projection`) writes the resolved basis, view insets, and
/// derived padding to *both* truths: [`Md3ViewportContext::view_padding`] /
/// `view_insets` / `safe_area` and the foundation `ViewPaddingInsets` /
/// `ViewInsets` / `SafeAreaInsets` resources.
///
/// Scaffold geometry and foundation `SafeAreaNode` padding therefore never
/// disagree, in windowed and headless apps alike.
///
/// The foundation is the single inset source: it wins same-frame ties, hosts
/// may equally drive the Md3 context fields (whoever changed since the last
/// projection wins their group), and derived padding is never written back
/// into a basis field.
///
/// Hosts that drive adaptive layouts from a custom pane size may overwrite
/// the resource in systems ordered after this one — the change-tracking means
/// unchanged frames never rewrite it, so such overrides survive.
#[allow(
    clippy::float_cmp,
    reason = "window-size/scale change detection must be exact: an epsilon would either rewrite the resource every frame or miss real resizes"
)]
pub fn sync_md3_viewport_context_system(
    mut viewport: bevy::ecs::system::ResMut<Md3ViewportContext>,
    windows: Query<(bevy::ecs::entity::Entity, &Window), Changed<Window>>,
    primary_windows: Query<bevy::ecs::entity::Entity, With<PrimaryWindow>>,
    mut foundation_insets: Option<bevy::ecs::system::ResMut<bevy_ui_foundation::SafeAreaInsets>>,
    mut foundation_view_padding: Option<
        bevy::ecs::system::ResMut<bevy_ui_foundation::ViewPaddingInsets>,
    >,
    mut foundation_view_insets: Option<bevy::ecs::system::ResMut<bevy_ui_foundation::ViewInsets>>,
    mut previous: bevy::ecs::system::Local<PreviousInsets>,
) {
    // The primary window drives the resource; with no primary, the
    // first changed window does (the foundation fallback).
    let primary_entity = primary_windows.iter().next();
    let mut driving_window: Option<&Window> = None;
    for (entity, window) in windows.iter() {
        let drives_resource =
            primary_entity.map_or_else(|| driving_window.is_none(), |primary| primary == entity);
        if drives_resource {
            driving_window = Some(window);
        }
    }
    if let Some(window) = driving_window {
        let (width_dp, height_dp) = (window.width(), window.height());
        let scale_factor = window.scale_factor();
        if viewport.width_dp != width_dp
            || viewport.height_dp != height_dp
            || viewport.effective_device_pixel_ratio() != scale_factor
        {
            viewport.update_from_size(width_dp, height_dp);
            viewport.set_device_pixel_ratio(scale_factor);
        }
    }

    let resolved = resolve_inset_projection(
        md3_insets_quadruple(viewport.safe_area),
        md3_insets_quadruple(viewport.view_padding),
        md3_insets_quadruple(viewport.view_insets),
        foundation_insets.as_deref().map(safe_area_quadruple),
        foundation_view_padding
            .as_deref()
            .map(view_padding_quadruple),
        foundation_view_insets.as_deref().map(view_insets_quadruple),
        &previous,
    );

    // Project to the Md3 context (equality-guarded on sanitised
    // values, so unchanged frames produce no change churn).
    // WP-10: the Md3 inset fields are the foundation type itself
    // (type alias in `foundations::breakpoints`), so the resolved
    // quadruples assign directly — no conversion layer remains.
    if md3_insets_quadruple(viewport.safe_area) != resolved.padding {
        viewport.safe_area = resolved.padding;
    }
    if md3_insets_quadruple(viewport.view_padding) != resolved.basis {
        viewport.view_padding = resolved.basis;
    }
    if md3_insets_quadruple(viewport.view_insets) != resolved.view_insets {
        viewport.view_insets = resolved.view_insets;
    }

    // Project to the foundation resources — the derived padding into
    // `SafeAreaInsets`, the untouched basis and transient insets into
    // their own resources, so `sync_safe_area_system` derives the same
    // padding and the basis survives keyboard frames.
    //
    // `as_mut`, not `as_deref_mut`: the latter marks the resources as
    // changed even when nothing is written.
    if let Some(insets) = foundation_insets.as_mut()
        && **insets != resolved.padding
    {
        insets.set(
            resolved.padding.top,
            resolved.padding.right,
            resolved.padding.bottom,
            resolved.padding.left,
        );
    }
    if let Some(view_padding) = foundation_view_padding.as_mut() {
        let target = view_padding_quadruple(view_padding);
        if target != resolved.basis {
            view_padding.set(
                resolved.basis.top,
                resolved.basis.right,
                resolved.basis.bottom,
                resolved.basis.left,
            );
        }
    }
    if let Some(view_insets) = foundation_view_insets.as_mut() {
        let target = view_insets_quadruple(view_insets);
        if target != resolved.view_insets {
            view_insets.set(
                resolved.view_insets.top,
                resolved.view_insets.right,
                resolved.view_insets.bottom,
                resolved.view_insets.left,
            );
        }
    }

    *previous = PreviousInsets {
        basis: resolved.basis,
        view_insets: resolved.view_insets,
        md3_safe_area: resolved.padding,
        md3_view_padding: resolved.basis,
        md3_view_insets: resolved.view_insets,
        foundation_safe_area: resolved.padding,
        foundation_view_padding: resolved.basis,
        foundation_view_insets: resolved.view_insets,
    };
}

/// One-way bridge from the Md3 viewport context to the foundation
/// inset resources, kept for hosts that schedule it standalone.
///
/// `Md3CorePlugin` no longer registers this system: the merged
/// [`sync_md3_viewport_context_system`] supersedes it (bidirectional,
/// `Local`-guided).
///
/// Standalone, the bridge keeps its former contract: inert while neither Md3
/// inset field is driven, so legacy foundation-only hosts keep the foundation
/// as their single source.
///
/// The basis-loss is fixed: the effective basis is the Md3 `view_padding` when
/// driven, else the foundation basis, else the legacy foundation safe area,
/// and that basis (never the shrunk derived padding) is what lands in
/// `ViewPaddingInsets`. Writes are equality-guarded.
pub fn sync_md3_safe_area_bridge_system(
    viewport: bevy::ecs::system::Res<Md3ViewportContext>,
    mut insets: Option<bevy::ecs::system::ResMut<bevy_ui_foundation::SafeAreaInsets>>,
    mut view_padding: Option<bevy::ecs::system::ResMut<bevy_ui_foundation::ViewPaddingInsets>>,
    mut view_insets: Option<bevy::ecs::system::ResMut<bevy_ui_foundation::ViewInsets>>,
) {
    if viewport.view_padding.is_zero() && viewport.view_insets.is_zero() {
        return;
    }
    let md3_basis = md3_insets_quadruple(viewport.view_padding);
    let foundation_basis = view_padding.as_deref().map(view_padding_quadruple);
    let basis = if !quadruple_is_zero(md3_basis) {
        md3_basis
    } else if let Some(basis) = foundation_basis.filter(|basis| !quadruple_is_zero(*basis)) {
        basis
    } else {
        insets.as_deref().map_or(md3_basis, safe_area_quadruple)
    };
    let resolved_view_insets = md3_insets_quadruple(viewport.view_insets);
    let padding = derived_padding_quadruple(basis, resolved_view_insets);

    if let Some(insets) = insets.as_mut()
        && **insets != padding
    {
        insets.set(padding.top, padding.right, padding.bottom, padding.left);
    }
    if let Some(view_padding) = view_padding.as_mut()
        && view_padding_quadruple(view_padding) != basis
    {
        view_padding.set(basis.top, basis.right, basis.bottom, basis.left);
    }
    if let Some(view_insets) = view_insets.as_mut()
        && view_insets_quadruple(view_insets) != resolved_view_insets
    {
        view_insets.set(
            resolved_view_insets.top,
            resolved_view_insets.right,
            resolved_view_insets.bottom,
            resolved_view_insets.left,
        );
    }
}

/// Synchronizes [`Md3Theme::reduced_motion`] and
/// [`bevy_ui_foundation::UiMotionConfig::reduced_motion`] bidirectionally.
///
/// Whichever side changed since the previous frame wins and is propagated to
/// the other, so hosts may drive the preference from either the theme
/// (gallery control bar) or the primitives config directly, and toggling it
/// back off works from both sides. If both sides change in the same frame to
/// conflicting values, the theme wins.
///
/// The previous pair is tracked in a [`bevy::ecs::system::Local`] so the
/// system's own writes are not mistaken for host changes on the next frame.
pub fn sync_md3_motion_to_primitives_system(
    mut theme: bevy::ecs::system::ResMut<Md3Theme>,
    mut motion: bevy::ecs::system::ResMut<bevy_ui_foundation::UiMotionConfig>,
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

/// Marker resource making [`Md3Plugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct Md3PluginRegistered;

/// Convenience bundle: [`Md3CorePlugin`] plus the default `bevy_ui` backend.
///
/// The backend adapter is selected by the `bevy_ui_backend` Cargo feature,
/// which is enabled by default.
#[derive(Debug, Default, Clone, Copy)]
pub struct Md3Plugin;

impl Plugin for Md3Plugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<Md3PluginRegistered>() {
            return;
        }
        if !app.is_plugin_added::<Md3CorePlugin>() {
            app.add_plugins(Md3CorePlugin);
        }
        // Navigation destination frame systems live in their own plugin
        // (next to the core bundle here) rather than inside
        // `Md3A11yPlugin`; hosts on a core-only bundle add
        // `Md3NavigationPlugin` themselves. Guarded like the other
        // category plugins below so a host-provided registration is not
        // duplicated.
        if !app.is_plugin_added::<Md3NavigationPlugin>() {
            app.add_plugins(Md3NavigationPlugin);
        }
        #[cfg(feature = "bevy_ui_backend")]
        if !app.is_plugin_added::<Md3BevyUiPlugin>() {
            app.add_plugins(Md3BevyUiPlugin);
        }
        if !app.is_plugin_added::<components::communication::Md3CommunicationPlugin>() {
            app.add_plugins(components::communication::Md3CommunicationPlugin);
        }
        if !app.is_plugin_added::<Md3TextInputsPlugin>() {
            app.add_plugins(Md3TextInputsPlugin);
        }
        if !app.is_plugin_added::<Md3ActionsPlugin>() {
            app.add_plugins(Md3ActionsPlugin);
        }
        if !app.is_plugin_added::<Md3SelectionPlugin>() {
            app.add_plugins(Md3SelectionPlugin);
        }
        app.init_resource::<Md3PluginRegistered>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_behavior_preset_matches_material_scroll_config() {
        // WP-2/SCROLL-02: the resource form carries exactly the Android
        // preset config (clamping via `ScrollConfig::platform(Android)`,
        // `widgets/scroll_configuration.dart:227-257`), with the Material
        // switch intent: overscroll indicators on, auto scrollbars off.
        let behavior = material_scroll_behavior();
        assert_eq!(behavior.config, material_scroll_config());
        assert_eq!(
            behavior.config.platform,
            Some(foundation::ScrollPlatform::Android)
        );
        assert_eq!(behavior.overscroll, Some(true));
        assert_eq!(behavior.scrollbars, Some(false));
    }

    #[test]
    fn md3_scroll_config_translates_bounce_at_spawn() {
        // WP-13/SCROLL-17: `Md3ScrollViewport::bounce` becomes
        // `ScrollPhysics::Bouncing` in the spawned root's config; without
        // the opt-in the Material/Android preset stays clamping
        // (`widgets/scroll_configuration.dart:227-257`).
        let bouncing = md3_scroll_config(true);
        assert_eq!(bouncing.physics, foundation::ScrollPhysics::Bouncing);
        assert_eq!(bouncing.platform, Some(foundation::ScrollPlatform::Android));

        let clamping = md3_scroll_config(false);
        assert_eq!(clamping, material_scroll_config());
    }
}

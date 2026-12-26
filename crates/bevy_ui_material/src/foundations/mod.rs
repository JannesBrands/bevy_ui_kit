//! Material Design 3 design-token foundations.
//!
//! These modules are backend-neutral: they describe color, typography, shape,
//! elevation, motion, state-layer opacity, and adaptive breakpoints without
//! depending on a specific UI layout backend.

pub mod action_icon_theme;
pub mod breakpoints;
pub mod button_style;
pub mod color;
pub mod component_theme_lerp;
pub mod component_theme_lerp_pickers;
pub mod component_themes;
pub mod component_themes_buttons;
pub mod component_themes_more;
pub mod component_themes_rest;
pub mod elevation;
pub mod hct;
pub mod input_decoration_theme;
pub mod media_query_sync;
pub mod motion;
pub(crate) mod polygon;
pub mod safe_area_sync;
pub mod scheme_cache;
pub mod scrollbar_theme_sync;
pub mod shape;
pub mod state_layer;
pub mod state_property;
pub mod state_resolver;
pub mod text_theme;
pub mod theme;
pub mod theme_geometry_sync;
pub mod theme_ink;
pub mod theme_lerp;
pub mod theme_scope;
pub mod theme_transition;
pub mod typography;
pub mod typography_aggregate;
pub mod typography_gate;
pub mod visual_density;

pub use button_style::{Md3ButtonSide, Md3ButtonStyle};
pub use component_theme_lerp::{Md3ComponentThemeLerp, lerp_component_theme};
pub use component_themes::{
    Md3AppBarThemeData, Md3CardThemeData, Md3ChipThemeData, Md3DialogThemeData,
    Md3DividerThemeData, Md3FabSizeConstraints, Md3FloatingActionButtonThemeData, Md3MenuThemeData,
    Md3NavigationBarThemeData, Md3TabBarThemeData,
};
pub use component_themes_buttons::{
    Md3ElevatedButtonThemeData, Md3FilledButtonThemeData, Md3IconButtonThemeData,
    Md3OutlinedButtonThemeData, Md3SegmentedButtonThemeData, Md3TextButtonThemeData,
    Md3ToggleButtonsThemeData,
};
pub use component_themes_more::{
    Md3BadgeThemeData, Md3BannerThemeData, Md3BottomSheetThemeData, Md3CarouselThemeData,
    Md3DataTableThemeData, Md3DatePickerDayKind, Md3DatePickerThemeData, Md3ExpansionTileThemeData,
    Md3IconThemeData, Md3ListTileThemeData, Md3NavigationDrawerThemeData,
    Md3NavigationRailThemeData, Md3ProgressIndicatorThemeData, Md3SearchBarThemeData,
    Md3SearchViewThemeData, Md3SnackBarThemeData, Md3TimePickerThemeData, Md3TooltipThemeData,
};
pub use component_themes_rest::{
    BUTTON_THEME_DEFAULT_HEIGHT_DP, BUTTON_THEME_DEFAULT_MIN_WIDTH_DP, Md3BottomAppBarThemeData,
    Md3BottomNavigationBarThemeData, Md3ButtonTextTheme, Md3ButtonThemeData, Md3DrawerThemeData,
    Md3DropdownMenuThemeData, Md3MenuAnchorThemeData, Md3MenuBarThemeData, Md3MenuButtonThemeData,
    Md3MenuStyleData, Md3ScrollbarThemeData, Md3TextSelectionThemeData,
};
pub use input_decoration_theme::{
    Md3FloatingLabelAlignment, Md3FloatingLabelBehavior, Md3InputBorder, Md3InputBorderSpec,
    Md3InputBorderThemeData, Md3InputDecorationConstraints, Md3InputDecorationThemeData,
};
pub use state_property::{
    Md3CheckboxThemeData, Md3RadioThemeData, Md3SliderThemeData, Md3StateColor, Md3StateProperty,
    Md3SwitchThemeData, resolve_state_property, resolve_state_resolver, resolve_token,
};
pub use state_resolver::Md3StateResolver;
pub use text_theme::{
    Md3DefaultTextStyle, Md3ScriptCategory, Md3TextTheme, Md3TextThemeApply, Md3Typography,
    PartialTypeStyle, ThemeTypographyPatch,
};
#[allow(
    deprecated,
    reason = "back-compat re-export of the deprecated density-preset enum (WP-3)"
)]
pub use theme::{
    BASELINE_SEED, DEFAULT_SEED, LayoutDirection, MAX_TEXT_SCALE, MAX_THEME_CONTEXT_DEPTH,
    Md3ActionIconKind, Md3ActionIconThemeData, Md3SchemeCache, Md3Theme, Md3ThemeDensity,
    ResolvedTheme, ThemeBackgroundColor, ThemeBorderColor, ThemeBorderTopTransparent,
    ThemeColorAlpha, ThemeColorExact, ThemeContext, ThemeIconColor, ThemeMode, ThemeTextColor,
    nearest_theme_context, sync_theme_colors_system,
};
pub use theme_geometry_sync::{Md3ThemeGeometryBinding, sync_theme_geometry_system};
pub use theme_ink::Md3InkColors;
pub use theme_scope::{ThemeScope, nearest_theme_scope, theme_for_entity, theme_for_spawn_parent};
pub use theme_transition::{
    Md3ThemeTransition, Md3TransitionalScheme, Md3TransitionalTheme, THEME_CHANGE_DURATION_SECS,
    advance_theme_transition_system,
};
pub use typography::{Md3AppliedTextColor, Md3TextColorExplicit};
pub use typography_aggregate::Md3TargetPlatform;
pub use visual_density::{
    DENSITY_INTERVAL_DP, MAX_DENSITY, MIN_DENSITY, MIN_INTERACTIVE_DIMENSION_DP,
    Md3MaterialTapTargetSize, Md3VisualDensity,
};

//! Cupertino foundations: dynamic colors, theme data, icons, and focus halo.
//!
//! Mirrors Flutter's `cupertino` foundation modules:
//! `colors.dart`, `interface_level.dart`, `constants.dart` (colors),
//! `theme.dart`, `text_theme.dart`, `icon_theme_data.dart`, `localizations.dart`
//! (theme), `icons.dart` (icons), `cupertino_focus_halo.dart` (focus halo),
//! and `painting/text_scaler.dart` (text scaling, [`text_scaler`]).

pub mod backdrop;
pub mod colors;
pub mod constants;
pub mod focus_halo;
pub mod font_registry;
pub mod haptics;
pub mod icon_theme;
pub mod icons;
pub mod localization;
pub mod localization_scope;
pub mod no_default_theme;
pub mod scope;
pub mod text_scaler;
pub mod text_theme;
pub mod theme;
pub mod theme_sync;

use bevy::app::{App, Plugin, PostUpdate, Update};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ui::UiSystems;

pub use backdrop::{
    CUPERTINO_BAR_BACKDROP_BLUR_SIGMA_DP, CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP,
    CUPERTINO_POPUP_SATURATION_MATRIX_DARK, CUPERTINO_POPUP_SATURATION_MATRIX_LIGHT,
    cupertino_bar_backdrop_filter, cupertino_popup_backdrop_filter,
};
pub use bevy_ui_foundation::{DatePickerDateOrder, DatePickerDateTimeOrder};
pub use colors::{
    CupertinoBrightness, CupertinoColors, CupertinoDynamicColor, CupertinoInterfaceLevel,
    CupertinoInterfaceLevelScope, CupertinoThemeScope, CupertinoUserInterfaceLevel,
    alpha_blend_color,
};
pub use constants::{
    CUPERTINO_BUTTON_BORDER_RADIUS_DP, CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP,
    CUPERTINO_BUTTON_DEFAULT_ICON_SIZE_DP, CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP,
    CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP,
    CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP, CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP,
    CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP, CUPERTINO_BUTTON_MIN_SIZE_DP,
    CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP, CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP,
    CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP, CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP,
    CUPERTINO_BUTTON_TINTED_OPACITY_DARK, CUPERTINO_BUTTON_TINTED_OPACITY_LIGHT,
    CUPERTINO_FOCUS_COLOR_LIGHTNESS, CUPERTINO_FOCUS_COLOR_OPACITY,
    CUPERTINO_FOCUS_COLOR_SATURATION, CUPERTINO_FOCUS_HALO_WIDTH_DP,
    CUPERTINO_MIN_INTERACTIVE_DIMENSION_DP, cupertino_button_default_press_slop,
};
pub use focus_halo::{
    CupertinoFocusHalo, CupertinoFocusHaloColor, CupertinoFocusHaloExactColor,
    CupertinoFocusHaloGeometry, CupertinoFocusHaloPolicy, CupertinoFocusPlugin,
    cupertino_focus_halo_color,
};
pub use font_registry::CupertinoFontRegistry;
pub use haptics::{CupertinoHapticKind, CupertinoHapticRequested};
pub use icon_theme::CupertinoIconThemeData;
pub use icons::{
    CupertinoIcon, CupertinoIconFontOverride, CupertinoIconFontWarningState, CupertinoIconGlyph,
    CupertinoIconRegistry, CupertinoIconSemanticLabel, CupertinoIconSpec,
    CupertinoIconThemeBinding, sync_cupertino_icon_theme_system,
};
pub use localization::{
    CupertinoLocalizationLabel, CupertinoLocalizationLabelKind, CupertinoLocalizations,
    sync_cupertino_localization_labels_system,
};
pub use localization_scope::{
    CupertinoLocalizationOverrides, CupertinoLocalizationScope, CupertinoLocalizationsDelegate,
    nearest_localization_scope_entity, resolve_cupertino_locale, scope_localizations,
    scoped_localizations,
};
pub use no_default_theme::NoDefaultCupertinoThemeData;
pub use scope::{
    nearest_theme_scope_entity, scope_locale, scoped_direction, scoped_direction_or,
    scoped_icon_theme, scoped_locale, scoped_reduced_motion, scoped_reduced_motion_or,
    scoped_text_theme, scoped_theme,
};
pub use text_scaler::CupertinoTextScaler;
pub use theme::{
    CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY, CUPERTINO_SYSTEM_TEXT_FONT_FAMILY,
    CupertinoAppearanceSyncPlugin, CupertinoBgColor, CupertinoBorderColor, CupertinoIconColor,
    CupertinoTargetPlatform, CupertinoTextColor, CupertinoTextDecoration,
    CupertinoTextDecorationStyle, CupertinoTextDirection, CupertinoTextShadow, CupertinoTextStyle,
    CupertinoTextThemeData, CupertinoThemeData, CupertinoThemePlugin,
    sync_cupertino_brightness_from_window_system, sync_cupertino_interface_level_system,
    sync_cupertino_primary_cascade_system,
};

/// Marker resource making [`CupertinoFoundationsPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoFoundationsRegistered;

/// Registers the Cupertino foundation resources and systems.
///
/// The plugin also bundles [`bevy_ui_foundation::UiFoundationPlugin`]
/// (guarded) as the single accessibility-node writer for Cupertino
/// properties (WP-5/A-07), and pre-fills the shared
/// [`bevy_ui_foundation::UiIconRegistry`] with the generated Cupertino
/// icon catalog: glyphs a host registered before this plugin are
/// preserved, glyphs written after the plugin win over the catalog (a
/// host that replaces the whole registry resource afterwards
/// re-registers via [`CupertinoIcon::register_catalog`]).
///
/// Idempotent like the group plugins it mounts: a second add is a no-op
/// (guarded by `CupertinoFoundationsRegistered`, `is_unique` disabled so
/// the marker — not Bevy's unique-plugin panic — decides), so the icon
/// systems are never registered twice.
#[derive(Default)]
pub struct CupertinoFoundationsPlugin;

impl Plugin for CupertinoFoundationsPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<CupertinoFoundationsRegistered>()
        {
            return;
        }
        // WP-5/A-07: Cupertino widgets carry foundation
        // `SemanticsProperties` and the foundation sync (PostUpdate,
        // after PostLayout) is the single `AccessibilityNode` writer.
        // Bundle the foundation plugin (guarded, idempotent — the
        // `CupertinoPlugin` path registers it first and this is then
        // a no-op) so group-plugin-only hosts (foundations +
        // selection/text/pickers, the test-app shape) still publish
        // nodes. The pickers plugin already bundles it the same way.
        if !app.is_plugin_added::<bevy_ui_foundation::UiFoundationPlugin>() {
            app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
        }
        // Pre-fill the shared string-keyed registry with the generated
        // 1,322-name Cupertino catalog (WP-4/C-04), filling only names
        // the host has not already defined.
        if !app
            .world()
            .contains_resource::<bevy_ui_foundation::UiIconRegistry>()
        {
            app.init_resource::<bevy_ui_foundation::UiIconRegistry>();
        }
        if let Some(mut registry) = app
            .world_mut()
            .get_resource_mut::<bevy_ui_foundation::UiIconRegistry>()
        {
            icons::ensure_cupertino_catalog_registered(&mut registry);
        }
        app.add_plugins(CupertinoThemePlugin)
            .init_resource::<CupertinoLocalizations>()
            .init_resource::<CupertinoFontRegistry>()
            .init_resource::<CupertinoIconRegistry>()
            .init_resource::<CupertinoIconFontWarningState>()
            .add_systems(
                Update,
                (
                    icons::sync_cupertino_icons_system,
                    // Colour bindings written here show in the same frame.
                    sync_cupertino_icon_theme_system
                        .before(theme::sync_cupertino_theme_colors_system),
                    sync_cupertino_localization_labels_system,
                ),
            )
            // The icon-font assignment runs in `PostUpdate` so it wins over
            // hosts that force an ambient text font on every text node in
            // `Update` (as the Material gallery does): in the combined
            // showcase the Cupertino system must be the last font writer.
            // It sits in `UiSystems::Prepare` — ahead of the
            // `UiSystems::Propagate`/`Content` chain — and explicitly
            // before `bevy_text::detect_text_needs_rerender`, so a
            // re-stamp lands before Bevy flags the text for re-render
            // and before `measure_text_system` (in `UiSystems::Content`)
            // / `text_system` shape the glyphs. Unordered (or
            // added/changed-glyph-only) assignment loses the race
            // against the Update override: the layout is then built
            // with the ambient font and the private-use codepoints
            // render as fallback boxes, even though the end-of-frame
            // `TextFont` may look correct in a Cupertino-only app.
            .add_systems(
                PostUpdate,
                icons::apply_cupertino_icon_font_system
                    .in_set(UiSystems::Prepare)
                    .before(bevy::text::detect_text_needs_rerender),
            )
            .init_resource::<CupertinoFoundationsRegistered>();
    }
}

//! Cupertino containment and lists.
//!
//! Mirrors Flutter's `cupertino` containment modules: `list_section.dart`,
//! `list_tile.dart`, `form_section.dart`, `form_row.dart`,
//! `expansion_tile.dart`, `dialog.dart`, and `sheet.dart`.
//!
//! Every widget is a chainable builder that spawns a `bevy_ui` node tree into an
//! existing parent:
//!
//! ```ignore
//! CupertinoListSection::inset_grouped()
//!     .header("General")
//!     .row(CupertinoListTile::notched("Wi-Fi").trailing_chevron(true))
//!     .spawn(&mut commands, root, &theme);
//! ```
//!
//! Semantic colours are attached as `CupertinoBgColor`,
//! `CupertinoTextColor`, and `CupertinoIconColor` bindings so a runtime
//! theme switch re-resolves every surface instead of leaving a baked colour
//! behind. Headless hosts run the whole module under `MinimalPlugins`: no
//! renderer, window, or asset server is required.

mod action_sheet;
mod action_sheet_fonts;
mod dialog;
mod dialog_fonts;
mod dialog_metrics;
mod dialog_paint;
mod dialog_slide_tap;
mod expansion;
mod form;
mod list_section;
mod list_tile;
mod modal_slide;
mod popup;
mod shared;
mod sheet;
mod sheet_state;

pub use self::action_sheet::{
    ACTION_SHEET_ACTION_PRESSED_COLOR, ACTION_SHEET_ACTIONS_SECTION_MIN_HEIGHT_DP,
    ACTION_SHEET_BACKGROUND_COLOR, ACTION_SHEET_BUTTON_HORIZONTAL_PADDING_DP,
    ACTION_SHEET_BUTTON_MIN_HEIGHT_DP, ACTION_SHEET_CANCEL_COLOR,
    ACTION_SHEET_CANCEL_CORNER_RADIUS_DP, ACTION_SHEET_CANCEL_GAP_DP,
    ACTION_SHEET_CANCEL_PRESSED_COLOR, ACTION_SHEET_CONTENT_FONT_SIZE,
    ACTION_SHEET_CONTENT_HORIZONTAL_PADDING_DP, ACTION_SHEET_CONTENT_TEXT_COLOR,
    ACTION_SHEET_CONTENT_VERTICAL_PADDING_DP, ACTION_SHEET_CORNER_RADIUS_DP,
    ACTION_SHEET_DIALOG_EDGE_PADDING_DP, ACTION_SHEET_DIVIDER_COLOR,
    ACTION_SHEET_DIVIDER_THICKNESS_DP, ACTION_SHEET_EDGE_PADDING_DP, CupertinoActionSheet,
    CupertinoActionSheetAction, CupertinoActionSheetActionButton, CupertinoActionSheetActionLabel,
    CupertinoActionSheetActions, CupertinoActionSheetActionsScrollView,
    CupertinoActionSheetBarrier, CupertinoActionSheetCancel, CupertinoActionSheetCancelGap,
    CupertinoActionSheetContentScrollView, CupertinoActionSheetDismissed,
    CupertinoActionSheetGroup, CupertinoActionSheetLayout, CupertinoActionSheetRoot,
    CupertinoActionSheetState, CupertinoActionSheetText, CupertinoActionSheetTextRole,
    action_sheet_short_side_width_dp, action_sheet_top_padding_dp,
    step_cupertino_action_sheets_system, sync_cupertino_action_sheet_geometry_system,
};
pub use self::action_sheet_fonts::{
    ACTION_SHEET_ACTION_FONT_SIZE, ACTION_SHEET_BUTTON_VERTICAL_PADDING_BASE_DP,
    ACTION_SHEET_BUTTON_VERTICAL_PADDING_FACTOR, action_sheet_actions_min_height_dp,
    action_sheet_button_font_size, action_sheet_button_font_size_for_theme,
    sync_cupertino_action_sheet_fonts_system,
};
pub use self::dialog::{
    CupertinoAlertDialog, CupertinoAlertDialogBarrier, CupertinoAlertDialogDismissed,
    CupertinoAlertDialogRoot, CupertinoAlertDialogState, CupertinoAlertDialogSurface,
    CupertinoAlertDialogText, CupertinoAlertDialogTextRole, CupertinoDialogAction,
    CupertinoDialogActionActivated, CupertinoDialogActionButton, CupertinoDialogActionDivider,
    CupertinoDialogActionLabel, CupertinoDialogActionOrientation, CupertinoDialogActions,
    CupertinoDialogActionsScrollView, CupertinoDialogContentScrollView,
    DIALOG_ACCESSIBILITY_TEXT_SCALE_FACTOR, DIALOG_ACCESSIBILITY_WIDTH_DP, DIALOG_ACTION_FONT_SIZE,
    DIALOG_ACTION_MIN_HEIGHT_DP, DIALOG_ACTION_PRESSED_COLOR, DIALOG_ACTIONS_SECTION_MIN_HEIGHT_DP,
    DIALOG_CLIP_RADIUS_DP, DIALOG_CONTENT_FONT_SIZE, DIALOG_CORNER_RADIUS_DP,
    DIALOG_DIVIDER_THICKNESS_DP, DIALOG_EDGE_PADDING_DP, DIALOG_FONT_REFERENCE_SIZE,
    DIALOG_OVERLAY_VERTICAL_PADDING_DP, DIALOG_SURFACE_COLOR, DIALOG_TITLE_FONT_SIZE,
    DIALOG_TITLE_TO_CONTENT_SPACING_DP, DIALOG_WIDTH_DP, dialog_action_at_position,
    dialog_action_orientation, dialog_is_accessibility_mode, dialog_width_dp,
    step_cupertino_alert_dialogs_system,
};
pub use self::dialog_fonts::sync_cupertino_dialog_fonts_system;
pub use self::dialog_metrics::dialog_actions_min_height_dp;
pub use self::dialog_paint::paint_cupertino_dialog_springs_system;
pub use self::expansion::{
    CupertinoExpansionChanged, CupertinoExpansionTile, CupertinoExpansionTileBody,
    CupertinoExpansionTileChevron, CupertinoExpansionTileContent, CupertinoExpansionTileHeader,
    CupertinoExpansionTileParts, CupertinoExpansionTileState, CupertinoExpansionTileText,
    CupertinoExpansionTileTransitionMode, EXPANSION_TILE_CHEVRON_TURNS, EXPANSION_TILE_DURATION_MS,
    EXPANSION_TILE_HEADER_HEIGHT_DP, EXPANSION_TILE_ICON_FONT_SIZE,
    step_cupertino_expansion_tiles_system,
};
pub use self::form::{
    CupertinoFormRow, CupertinoFormRowRoot, CupertinoFormRowText, CupertinoFormRowTextRole,
    CupertinoFormSection, CupertinoFormSectionRoot, CupertinoFormSectionRow,
    CupertinoFormSectionRows, CupertinoFormValidator, FORM_ROW_ERROR_FONT_WEIGHT,
    FORM_ROW_PADDING_END_DP, FORM_ROW_PADDING_START_DP, FORM_ROW_PADDING_VERTICAL_DP,
};
pub use self::list_section::{
    CupertinoListSection, CupertinoListSectionClipBehavior, CupertinoListSectionRoot,
    CupertinoListSectionRows, CupertinoListSectionText, CupertinoListSectionTextRole,
    CupertinoListSectionVariant, LIST_SECTION_BASE_ADDITIONAL_DIVIDER_MARGIN_DP,
    LIST_SECTION_BASE_DIVIDER_MARGIN_DP, LIST_SECTION_HEADER_FONT_SIZE,
    LIST_SECTION_HEADER_FOOTER_COLOR, LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_DP,
    LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_WITHOUT_LEADING_DP,
    LIST_SECTION_INSET_DIVIDER_MARGIN_DP, LIST_SECTION_INSET_GROUPED_MARGIN_DP,
    LIST_SECTION_INSET_GROUPED_RADIUS_DP, LIST_SECTION_INSET_HEADER_FONT_SIZE,
    LIST_SECTION_TOP_MARGIN_DP,
};
#[allow(
    deprecated,
    reason = "LIST_TILE_TAP_HOLD_MIN_SECS stays re-exported one minor version as a deprecated alias"
)]
pub use self::list_tile::{
    CupertinoListTile, CupertinoListTileActivated, CupertinoListTileChevron,
    CupertinoListTileLeading, CupertinoListTileRoot, CupertinoListTileTapCompleted,
    CupertinoListTileText, CupertinoListTileTextRole, CupertinoListTileTrailing,
    CupertinoListTileVariant, LIST_TILE_ADDITIONAL_INFO_TO_TRAILING_DP, LIST_TILE_LEADING_SIZE_DP,
    LIST_TILE_LEADING_TO_TITLE_DP, LIST_TILE_MIN_HEIGHT_DP, LIST_TILE_MIN_HEIGHT_WITH_SUBTITLE_DP,
    LIST_TILE_NOTCHED_LEADING_SIZE_DP, LIST_TILE_NOTCHED_LEADING_TO_TITLE_DP,
    LIST_TILE_NOTCHED_MIN_HEIGHT_DP, LIST_TILE_NOTCHED_MIN_HEIGHT_WITHOUT_LEADING_DP,
    LIST_TILE_NOTCHED_SUBTITLE_FONT_SIZE, LIST_TILE_NOTCHED_TITLE_WITH_SUBTITLE_FONT_SIZE,
    LIST_TILE_SUBTITLE_FONT_SIZE, LIST_TILE_TAP_HOLD_MIN_SECS, LIST_TILE_TITLE_TO_SUBTITLE_DP,
};
pub use self::popup::{
    CupertinoPopupSurface, CupertinoPopupSurfaceRoot, POPUP_SURFACE_CORNER_RADIUS_DP,
    POPUP_SURFACE_DEFAULT_BLUR_SIGMA,
};
pub use self::shared::{
    CUPERTINO_MODAL_BARRIER_COLOR, CupertinoHairline, DIALOG_ENTRY_SCALE, DIALOG_SPRING_DAMPING,
    DIALOG_SPRING_STIFFNESS, LIST_SECTION_DIVIDER_THICKNESS_DP, MODAL_SCRIM_COLOR,
    TRANSPARENT_FILL, fast_ease_in_to_slow_ease_out, hairline_thickness_dp,
    saturated_modal_backdrop, solved_dialog_surface_color,
    sync_cupertino_hairline_thickness_system,
};
pub use self::shared::{DIALOG_CONTENT_LETTER_SPACING_DP, DIALOG_TITLE_LETTER_SPACING_DP};
pub use self::sheet::{CupertinoSheet, step_cupertino_sheets_system};
pub use self::sheet_state::{
    CupertinoSheetCoverKind, CupertinoSheetCoveredDim, CupertinoSheetDismissReason,
    CupertinoSheetDismissed, CupertinoSheetDragHandle, CupertinoSheetParts,
    CupertinoSheetPointerDrag, CupertinoSheetRoot, CupertinoSheetScrim, CupertinoSheetStack,
    CupertinoSheetState, CupertinoSheetText, CupertinoSheetTextRole, SHEET_CORNER_RADIUS_DP,
    SHEET_COVERED_DIM_COLOR_DARK, SHEET_COVERED_DIM_COLOR_LIGHT, SHEET_COVERED_DIM_OPACITY,
    SHEET_COVERED_MID_UP_OFFSET, SHEET_COVERED_SCALE, SHEET_COVERED_TOP_OFFSET,
    SHEET_COVERING_RESTING_OFFSET, SHEET_DISMISS_THRESHOLD, SHEET_DRAG_HANDLE_CONTENT_PADDING_DP,
    SHEET_DRAG_HANDLE_HEIGHT_DP, SHEET_DRAG_HANDLE_TOP_PADDING_DP, SHEET_DRAG_HANDLE_WIDTH_DP,
    SHEET_DROPPED_DRAG_DURATION_MS, SHEET_MIN_FLING_VELOCITY, SHEET_ROUTE_DURATION_MS,
    SHEET_ROW_FONT_SIZE_DP, SHEET_SCRIM_ALPHA, SHEET_STRETCH_BACK_DURATION_MS,
    SHEET_STRETCHED_TOP_GAP_RATIO, SHEET_TITLE_TO_ROW_SPACING_DP, SHEET_TOP_GAP_RATIO,
    sheet_covering_resting_offset_percent, sheet_should_drag_sheet,
};

use bevy::app::{App, Plugin, Update};
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query};

use self::list_section::sync_cupertino_list_section_fonts_system;
use self::list_tile::sync_cupertino_list_tile_fonts_system;

/// Marker resource making [`CupertinoContainmentPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoContainmentRegistered;

/// Observer: a dialog or action-sheet action reports its semantic activation.
fn on_containment_action_activated(
    activate: On<bevy::ui_widgets::Activate>,
    dialog_actions: Query<&CupertinoDialogActionButton>,
    sheet_actions: Query<&CupertinoActionSheetActionButton>,
    mut commands: Commands,
) {
    if dialog_actions.get(activate.entity).is_err() && sheet_actions.get(activate.entity).is_err() {
        return;
    }
    commands.trigger(CupertinoDialogActionActivated {
        entity: activate.entity,
    });
}

/// Registers the containment widgets' animation systems.
///
/// The plugin is idempotent and headless-safe: it never requires a renderer,
/// window, asset server, or picking backend.
///
/// It also registers Bevy's `ButtonPlugin` (pointer/keyboard `Activate` for
/// dialog actions, list tiles, expansion headers, and sheet scrims) and
/// `ModalDialogPlugin` (modal tab trap, barrier-press and Escape `RequestClose`
/// for presented dialogs and action sheets). Each is added only when the host
/// has not added it already, following the navigation plugin's guard pattern:
/// both are unique plugins that Bevy panics on when added twice.
#[derive(Default)]
pub struct CupertinoContainmentPlugin;

impl Plugin for CupertinoContainmentPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<CupertinoContainmentRegistered>()
        {
            return;
        }
        if !app.is_plugin_added::<bevy::ui_widgets::ButtonPlugin>() {
            app.add_plugins(bevy::ui_widgets::ButtonPlugin);
        }
        if !app.is_plugin_added::<bevy::ui_widgets::ModalDialogPlugin>() {
            app.add_plugins(bevy::ui_widgets::ModalDialogPlugin);
        }
        app.add_systems(
            Update,
            (
                step_cupertino_expansion_tiles_system,
                step_cupertino_sheets_system,
                paint_cupertino_dialog_springs_system,
                step_cupertino_alert_dialogs_system,
                step_cupertino_action_sheets_system,
                sync_cupertino_action_sheet_geometry_system,
                sync_cupertino_hairline_thickness_system
                    .after(crate::foundations::theme::sync_cupertino_theme_colors_system),
                // Resolved text colours land before the theme colour
                // sync so a binding change paints in the same frame.
                sync_cupertino_dialog_fonts_system
                    .before(crate::foundations::theme::sync_cupertino_theme_colors_system),
                sync_cupertino_action_sheet_fonts_system
                    .before(crate::foundations::theme::sync_cupertino_theme_colors_system),
                sync_cupertino_list_tile_fonts_system
                    .before(crate::foundations::theme::sync_cupertino_theme_colors_system),
                sync_cupertino_list_section_fonts_system
                    .before(crate::foundations::theme::sync_cupertino_theme_colors_system),
            ),
        )
        .init_resource::<CupertinoSheetStack>()
        .init_resource::<CupertinoContainmentRegistered>();
    }
}

//! Material Design 3 containment components.
//!
//! Containment components group related content and establish the surface
//! elevation context for everything inside them. The category covers:
//!
//! * [`surfaces`] — cards, dividers, and dialogs.
//! * [`lists`] — list containers, list items, section headers, and
//!   windowed virtualization for very long lists.
//! * [`sheets_carousel`] — bottom sheets, side sheets, and carousels.
//! * [`expansion`] — animated expansion tiles.
//! * [`table`] — data tables with a heading row and row dividers.
//! * [`stepper`] — vertical and horizontal multi-step containers.
//!
//! Every builder follows the same shape: configure it with chained methods and
//! call [`spawn`](Md3Card::spawn) with a parent [`ChildSpawnerCommands`] and
//! the active [`Md3Theme`].
//!
//! [`Md3ContainmentPlugin`] registers the frame system that animates expansion
//! tiles; the static containers need no plugin of their own.
//!
//! # Spawn contracts
//!
//! This category has two spawn contracts, and builders are consistent within
//! their category:
//!
//! * **Child-spawner builders** (this category and [`navigation`]): the
//!   builder owns its whole subtree and observers. Call
//!   `builder.spawn(parent: &mut ChildSpawnerCommands, theme: &Md3Theme)`;
//!   the returned entity is the widget root, theming is snapshotted from
//!   `theme` at spawn, and later runtime changes go through the state
//!   components the spawn installs.
//! * **Commands-plus-parent builders** (the communication category, e.g.
//!   banners, tooltips, progress and loading indicators): call
//!   `builder.spawn(commands: &mut Commands, parent: Entity, theme)` where
//!   `parent` is an already-spawned entity that becomes the widget's parent
//!   (and, for tooltips, its positioning anchor). These builders exist
//!   because their hosts assemble surfaces imperatively instead of inside a
//!   `with_children` closure.
//!
//! [`navigation`]: crate::components::navigation
//!
//! A standalone [`Md3ListItem`] spawned with the child-spawner contract
//! installs the same activation observer as list-generated items: activation
//! moves selection only when the item's direct parent owns an
//! [`Md3ListState`]; a parentless (or non-list-parented) item is a documented
//! no-op that still emits the stock `Activate` for host observers.

use bevy::app::{App, Plugin, PostUpdate, Update};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Added, Has, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists_and_changed;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::input_focus::InputFocus;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::prelude::Color;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{BorderRadius, UiRect, Val};
use bevy_ui_foundation::numeric::finite_or;

use crate::core::layout::{Md3EdgeInsets, Md3SizeMode};
use crate::foundations::color::SemanticToken;
use crate::foundations::shape::ShapeSpec;
use crate::foundations::theme::{LayoutDirection, Md3Theme, ThemeTextColor};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};

pub mod expansion;
pub mod expansion_panel_list;
mod expansion_slots;
mod expansion_spawn;
mod expansion_step;
mod route_value;

pub(crate) use route_value::attach_route_value_channel;
pub use route_value::{Md3RouteValuePopped, Md3RouteValueReceiver, pop_route_with_value};

pub use expansion_panel_list::{
    EXPANSION_PANEL_EXPANDED_HEADER_PADDING, EXPANSION_PANEL_EXPANDED_HEADER_PADDING_DP,
    EXPANSION_PANEL_EXPANDED_HEADER_PADDING_SIDE_DP, EXPANSION_PANEL_HEADER_MIN_HEIGHT_DP,
    Md3ExpansionPanelHeaderPadding, Md3ExpansionPanelWrapper, expansion_panel_header_padding_dp,
};
pub mod lists;
mod lists_virtual;
pub mod sheets_carousel;
pub mod stepper;
pub mod surfaces;
pub mod table;

pub use expansion::{
    EXPANSION_PANEL_GAP_DP, EXPANSION_TILE_BORDER_THICKNESS_DP,
    EXPANSION_TILE_DENSE_HEADER_HEIGHT_DP, EXPANSION_TILE_DENSE_SUBTITLE_HEADER_HEIGHT_DP,
    EXPANSION_TILE_DURATION_MS, EXPANSION_TILE_HEADER_HEIGHT_DP, EXPANSION_TILE_ICON_INSET_DP,
    EXPANSION_TILE_ICON_SIZE_DP, EXPANSION_TILE_ICON_TURNS, EXPANSION_TILE_PADDING_DP,
    EXPANSION_TILE_SUBTITLE_HEADER_HEIGHT_DP, EXPANSION_TILE_TITLE_GAP_DP, Md3ExpansionChanged,
    Md3ExpansionContentBuilder, Md3ExpansionHeaderBuilder, Md3ExpansionPanel, Md3ExpansionPanelGap,
    Md3ExpansionPanelGroup, Md3ExpansionPanelIdentity, Md3ExpansionPanelList, Md3ExpansionTile,
    Md3ExpansionTileBody, Md3ExpansionTileConfig, Md3ExpansionTileContent, Md3ExpansionTileHeader,
    Md3ExpansionTileIcon, Md3ExpansionTileParts, Md3ExpansionTileState, Md3ExpansionTileStyle,
    expansion_duration_seconds, expansion_header_height_dp, md_expansion_panel_list,
    md_expansion_tile, notify_expansion, step_md3_expansion_tiles_system,
};
pub use lists::{
    LIST_ITEM_BASELINE_FRACTION, LIST_ITEM_END_PADDING_DP, LIST_ITEM_MIN_LEADING_WIDTH_DP,
    LIST_ITEM_MIN_TRAILING_RESERVE_DP, LIST_ITEM_MIN_VERTICAL_PADDING_DP, LIST_ITEM_PADDING_DP,
    LIST_ITEM_SLOT_GAP_DP, LIST_ITEM_START_PADDING_DP, Md3List, Md3ListItem, Md3ListItemIndex,
    Md3ListItemKind, Md3ListItemLines, Md3ListItemSpec, Md3ListItemStyle,
    Md3ListItemTextColorTransition, Md3ListItemTextOffsets, Md3ListState, Md3ListTitleAlignment,
    Md3VisualDensity, ONE_LINE_HEIGHT_DP, SEGMENTED_ITEM_RADIUS_DP, THREE_LINE_HEIGHT_DP,
    TWO_LINE_HEIGHT_DP, list_item_baseline_dp, md_section_header,
};
pub use sheets_carousel::{
    BOTTOM_SHEET_BARRIER_ALPHA, BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP,
    BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP, BOTTOM_SHEET_TOP_RADIUS_DP,
    CAROUSEL_ANIMATE_TO_ITEM_CURVE_POINTS, CAROUSEL_ANIMATE_TO_ITEM_SECS, CAROUSEL_ITEM_PADDING_DP,
    CAROUSEL_ITEM_RADIUS_DP, CAROUSEL_LAZY_WINDOW_RADIUS, MAX_CAROUSEL_FLEX_WEIGHTS,
    Md3BottomSheet, Md3BottomSheetClipBehavior, Md3Carousel, Md3CarouselAnimateToItem,
    Md3CarouselController, Md3CarouselIndexChanged, Md3CarouselItemClipBehavior,
    Md3CarouselItemIndex, Md3CarouselItemOverlay, Md3CarouselItemTapped, Md3CarouselLayout,
    Md3CarouselSizing, Md3CarouselState, Md3ResolvedSide, Md3SheetAnchorPoint,
    Md3SheetAnimationStyle, Md3SheetCompletion, Md3SheetDetent, Md3SheetDetents, Md3SheetDragEnded,
    Md3SheetDragHandle, Md3SheetDragStarted, Md3SheetKind, Md3SheetMode, Md3SheetOutcomeReceiver,
    Md3SheetRoute, Md3SheetRouteOutcome, Md3SheetSizing, Md3SheetState, Md3SideSheet,
    Md3SideSheetPlacement, Md3SwipeToDismiss, SHEET_DETENT_DISTANCE_DP, SHEET_DISMISS_DISTANCE_DP,
    SHEET_DISMISS_HEIGHT_FRACTION, SHEET_DISMISS_MIN_DISTANCE_DP, SHEET_DISMISS_VELOCITY_DP_S,
    SHEET_ENTER_CURVE_POINTS, SHEET_ENTER_SECS, SHEET_EXIT_CURVE_POINTS, SHEET_EXIT_SECS,
    SHEET_FLING_VELOCITY_DP_S, SIDE_SHEET_MODAL_RADIUS_DP, animate_carousel_to_item,
    animate_carousel_to_item_timed, dismiss_sheet, jump_carousel_to_item, morphing_extent_at,
    resolve_item_extents, show_modal_bottom_sheet, show_modal_bottom_sheet_with_content,
    show_modal_bottom_sheet_with_outcome_and_content, show_modal_bottom_sheet_with_outcome_channel,
    show_modal_bottom_sheet_with_value, show_modal_bottom_sheet_with_value_and_content,
};
pub use stepper::{
    Md3Step, Md3StepCancelled, Md3StepContent, Md3StepContentSource, Md3StepContinue,
    Md3StepControlButton, Md3StepControlKind, Md3StepHeader, Md3StepState, Md3StepStatus,
    Md3StepStyle, Md3StepTapped, Md3Stepper, Md3StepperAxis, Md3StepperClipBehavior,
    Md3StepperConfiguration, Md3StepperControls, Md3StepperScrollView, Md3StepperState,
    Md3StepperSteps, Md3StepperTransition, STEPPER_CONNECTOR_LENGTH_DP,
    STEPPER_CONNECTOR_THICKNESS_DP, STEPPER_CONTENT_BOTTOM_DP, STEPPER_CONTENT_END_DP,
    STEPPER_CONTENT_START_DP, STEPPER_CONTROLS_BUTTON_HEIGHT_DP,
    STEPPER_CONTROLS_BUTTON_PADDING_DP, STEPPER_CONTROLS_GAP_DP, STEPPER_CONTROLS_HEIGHT_DP,
    STEPPER_CONTROLS_RADIUS_DP, STEPPER_CONTROLS_TOP_PADDING_DP, STEPPER_CONTROLS_TOTAL_HEIGHT_DP,
    STEPPER_HEADER_PADDING_DP, STEPPER_HORIZONTAL_HEADER_HEIGHT_DP,
    STEPPER_HORIZONTAL_HEADER_HEIGHT_WITH_LABEL_DP, STEPPER_ICON_VERTICAL_PADDING_DP,
    STEPPER_LABEL_SLOT_HEIGHT_DP, STEPPER_MARKER_SIZE_DP, STEPPER_MAX_ICON_SIZE_DP,
    STEPPER_MIN_ICON_SIZE_DP, STEPPER_TITLE_GAP_DP, STEPPER_VERTICAL_HEADER_HEIGHT_DP, md_stepper,
    stepper_horizontal_header_height,
};
pub use surfaces::{
    CARD_CORNER_RADIUS_DP, DIALOG_BARRIER_ALPHA, DIALOG_BASIC_MAX_WIDTH_DP,
    DIALOG_BASIC_MAX_WIDTH_PERCENT, DIALOG_BASIC_MIN_WIDTH_DP, DIALOG_BASIC_WIDTH_DP,
    DIALOG_CORNER_RADIUS_DP, DIALOG_HORIZONTAL_PADDING_DP, DIALOG_INSET_PADDING, DIVIDER_INSET_DP,
    DIVIDER_THICKNESS_DP, MODAL_SCRIM_ALPHA, Md3Card, Md3CardBorderOverlay, Md3CardClipBehavior,
    Md3CardVariant, Md3Dialog, Md3DialogAction, Md3DialogActionActivated, Md3DialogAlignment,
    Md3DialogClipBehavior, Md3DialogCompletion, Md3DialogInsetPadding, Md3DialogKind,
    Md3DialogOpened, Md3DialogOutcomeReceiver, Md3DialogRoute, Md3DialogRouteOutcome,
    Md3DialogSemantics, Md3DialogState, Md3Divider, Md3DividerHairline, Md3DividerInset,
    Md3DividerOrientation, Md3DividerSpec, Md3ModalScrim, Md3SimpleDialog, Md3SimpleDialogOption,
    Md3SimpleDialogOptionButton, Md3SimpleDialogSelected, SIMPLE_DIALOG_CONTENT_PADDING,
    SIMPLE_DIALOG_OPTION_PADDING, SIMPLE_DIALOG_TITLE_PADDING, dismiss,
    divider_hairline_thickness_dp, md_card, md_dialog, open_dialog,
    scaled_dialog_horizontal_padding_dp, show_dialog, show_dialog_with_content,
    show_dialog_with_outcome_and_content, show_dialog_with_outcome_channel, show_dialog_with_value,
    show_dialog_with_value_and_content, sync_md3_divider_hairlines_system,
};
pub use table::{
    DATA_TABLE_COLUMN_SPACING_DP, DATA_TABLE_DIVIDER_THICKNESS_DP, DATA_TABLE_HEADING_HEIGHT_DP,
    DATA_TABLE_HORIZONTAL_MARGIN_DP, DATA_TABLE_ROW_HEIGHT_DP, DATA_TABLE_SELECTED_LAYER_ALPHA,
    DATA_TABLE_SORT_ARROW_GAP_DP, Md3DataColumn, Md3DataRow, Md3DataTable, Md3DataTableCell,
    Md3DataTableHeading, Md3DataTableRow, Md3DataTableSortArrow, Md3DataTableSortArrowTransition,
    Md3DataTableState, md_data_table,
};

/// Flutter's `TraversalEdgeBehavior` (`focus_manager.dart:1365`), re-exported
/// so route builders can name it without reaching into the foundation crate.
pub use bevy_ui_foundation::TraversalEdgeBehavior;

/// Sequential traversal edge policy of an open modal route.
///
/// Flutter assigns this policy per modal route: `showDialog` takes a
/// `traversalEdgeBehavior` argument and defaults it to `closedLoop`
/// (`dialog.dart:1551-1553,1631,1665`).
///
/// `showModalBottomSheet` has no such parameter
/// (`bottom_sheet.dart:1286-1333`): its `ModalBottomSheetRoute` falls back
/// to `Navigator.routeTraversalEdgeBehavior` (`routes.dart:1120-1134`),
/// whose default is `parentScope` (`navigator.dart:1278,1606`).
///
/// Bevy has no Navigator route stack or per-route focus-scope node. This
/// crate models each route's open lifetime with this carrier component next
/// to the modal `TabGroup`, and publishes the most recently opened carrier
/// into its single foundation
/// [`FocusScopeState`](bevy_ui_foundation::FocusScopeState).
///
/// That scope's terminal-step dispatch owns every non-`closedLoop` edge.
///
/// An unset dialog policy resolves to Flutter's `closedLoop`; an unset
/// modal-sheet policy resolves to Flutter's route default `parentScope`,
/// and [`Md3BottomSheet::traversal_edge_behavior`][sheet-edge] is a Bevy
/// extension to override it (a standard sheet is not a route and publishes
/// none).
///
/// While the route is open the carrier publishes its policy; dismissing it
/// removes the carrier (the resolved policy is stashed so
/// `open_dialog`/`open_sheet` restores it) and the stack falls back to the
/// next open route or `closedLoop` when the top one ends.
///
/// [sheet-edge]: sheets_carousel::Md3BottomSheet::traversal_edge_behavior
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TraversalEdgeBehavior(pub TraversalEdgeBehavior);

/// Resolved traversal edge behaviour remembered across dismiss/reopen
/// (WP-28-2/F36, WP-29-1/F36), so `open_dialog`/`open_sheet` can restore
/// the carrier.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Md3TraversalEdgeBehaviorStash(pub(crate) TraversalEdgeBehavior);

/// Ends the traversal carrier when its modal surface is dismissed
/// (WP-28-2/F36): a dismissed surface stays in the world for its exit
/// transition and must not keep publishing its route edge policy.
fn on_md3_traversal_dismissed(
    dismissed: On<crate::core::events::Md3Dismissed>,
    stashes: Query<&Md3TraversalEdgeBehaviorStash>,
    mut commands: Commands,
) {
    if stashes.get(dismissed.entity).is_ok() {
        commands
            .entity(dismissed.entity)
            .remove::<Md3TraversalEdgeBehavior>();
    }
}

/// Restores the traversal carrier when a dismissed dialog reopens.
fn on_md3_traversal_dialog_opened(
    opened: On<Md3DialogOpened>,
    stashes: Query<&Md3TraversalEdgeBehaviorStash>,
    carriers: Query<&Md3TraversalEdgeBehavior>,
    mut commands: Commands,
) {
    if let Ok(stash) = stashes.get(opened.entity)
        && carriers.get(opened.entity).is_err()
    {
        commands
            .entity(opened.entity)
            .insert(Md3TraversalEdgeBehavior(stash.0));
    }
}

/// Restores the traversal carrier when a dismissed sheet reopens.
fn on_md3_traversal_sheet_opened(
    opened: On<sheets_carousel::Md3SheetOpened>,
    stashes: Query<&Md3TraversalEdgeBehaviorStash>,
    carriers: Query<&Md3TraversalEdgeBehavior>,
    mut commands: Commands,
) {
    if let Ok(stash) = stashes.get(opened.entity)
        && carriers.get(opened.entity).is_err()
    {
        commands
            .entity(opened.entity)
            .insert(Md3TraversalEdgeBehavior(stash.0));
    }
}

/// Reinstalls a modal sheet's focus trap and barrier on reopening.
///
/// A sheet spawned at the hidden detent (or dismissed) carries no
/// `ModalDialog`/modal `TabGroup` and its scrim no `ModalDialogBarrier`;
/// `open_sheet` restores both here, mirroring the dialog lifecycle.
///
/// Lives at plugin level because the sheet's entity-scoped opened observer
/// is already at Bevy's system-parameter limit.
fn on_md3_sheet_modal_opened(
    opened: On<sheets_carousel::Md3SheetOpened>,
    mut commands: Commands,
    sheets: Query<&Md3SheetState>,
    parents: Query<&ChildOf>,
    scrims: Query<&Md3ModalScrim>,
) {
    if !sheets
        .get(opened.entity)
        .is_ok_and(|state| state.mode.is_modal())
    {
        return;
    }
    // Remove/reinsert `Dialog` in the same flush (mirrors the dialog
    // lifecycle): a hidden spawn registered the sheet as a floating
    // dialog, and the remove step deregisters that stale stack entry
    // before the modal pair lands.
    commands
        .entity(opened.entity)
        .remove::<bevy::ui_widgets::Dialog>();
    commands.entity(opened.entity).insert((
        bevy::ui_widgets::Dialog,
        bevy::input_focus::tab_navigation::TabGroup {
            order: 0,
            modal: true,
        },
        bevy::ui_widgets::ModalDialog,
    ));
    if let Some(scrim) = surfaces::nearest_modal_scrim(opened.entity, &parents, &scrims) {
        commands
            .entity(scrim)
            .insert(bevy::ui_widgets::ModalDialogBarrier);
    }
}

/// Publishes [`Md3TraversalEdgeBehavior`] carriers into the foundation
/// [`FocusScopeState`](bevy_ui_foundation::FocusScopeState) edge policy.
///
/// This is the crate's single-scope adaptation of Flutter's per-route focus
/// scopes: the carrier stack picks the most recently added open route, so a
/// dismissed top route restores the underlying open route's behaviour
/// (WP-28-2/F36).
///
/// An empty stack restores the base scope's `closedLoop` default
/// (`focus_manager.dart:1365`).
pub(crate) fn sync_md3_traversal_edge_behavior_system(
    added: Query<(Entity, &Md3TraversalEdgeBehavior), Added<Md3TraversalEdgeBehavior>>,
    carriers: Query<&Md3TraversalEdgeBehavior>,
    mut removed: RemovedComponents<Md3TraversalEdgeBehavior>,
    mut scope: Option<ResMut<bevy_ui_foundation::FocusScopeState>>,
    mut stack: Local<Vec<Entity>>,
) {
    let removed_entities: Vec<Entity> = removed.read().collect();
    let mut changed = !removed_entities.is_empty();
    if !removed_entities.is_empty() {
        stack.retain(|entity| !removed_entities.contains(entity));
    }
    for (entity, _) in &added {
        stack.retain(|entry| *entry != entity);
        stack.push(entity);
        changed = true;
    }
    let before_prune = stack.len();
    stack.retain(|entity| carriers.get(*entity).is_ok());
    if stack.len() != before_prune {
        changed = true;
    }
    if !changed {
        return;
    }
    let Some(scope) = scope.as_mut() else {
        return;
    };
    let behavior = stack
        .last()
        .and_then(|entity| carriers.get(*entity).ok())
        .map_or(TraversalEdgeBehavior::ClosedLoop, |carrier| carrier.0);
    scope.set_edge_behavior(behavior);
}

/// Mirrors the sheet-handle wrapper's focus onto its pill.
///
/// The wrapper keeps the 48 dp hit area and the `TabIndex` stop, while
/// the compact pill carries the `Md3FocusRing`. The shared ring sync
/// lights a ring only for the focused entity itself, so this pass
/// stamps [`Md3Focused`](crate::core::states::Md3Focused) on the pill
/// exactly while its wrapper owns `InputFocus`.
fn sync_md3_sheet_handle_focus_system(
    focus: Option<Res<InputFocus>>,
    pills: Query<
        (Entity, &ChildOf, Has<crate::core::states::Md3Focused>),
        With<Md3SheetDragHandle>,
    >,
    mut commands: Commands,
) {
    let Some(focus) = focus else {
        return;
    };
    let focused = focus.get();
    for (pill, parent, marked) in &pills {
        let wrapper_focused = focused == Some(parent.parent());
        if wrapper_focused && !marked {
            commands
                .entity(pill)
                .insert(crate::core::states::Md3Focused);
        } else if !wrapper_focused && marked {
            commands
                .entity(pill)
                .remove::<crate::core::states::Md3Focused>();
        }
    }
}

/// Marker resource making [`Md3ContainmentPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct Md3ContainmentRegistered;

/// Registers the frame systems of the containment components.
///
/// The expansion tile needs a per-frame system: it advances the headless
/// [`TimedCurve`](bevy_ui_foundation::TimedCurve) height factor and mirrors it
/// into the body height, the chevron rotation, and the animated colours.
/// Reduced Motion is read from [`Md3Theme::reduced_motion`].
#[derive(Debug, Default, Clone, Copy)]
pub struct Md3ContainmentPlugin;

impl Plugin for Md3ContainmentPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<Md3ContainmentRegistered>() {
            return;
        }
        app.add_observer(sheets_carousel::on_sheet_pointer_drag_end_fallback)
            .add_observer(on_md3_traversal_dismissed)
            .add_observer(on_md3_traversal_dialog_opened)
            .add_observer(on_md3_traversal_sheet_opened)
            .add_observer(on_md3_sheet_modal_opened)
            // Dialog viewport insets fold directly after the core
            // safe-area fold, so they read the frame's final mirrored
            // insets (the insert hook then animates the scrim padding).
            .add_systems(
                Update,
                surfaces::sync_md3_dialog_viewport_system
                    .after(crate::foundations::safe_area_sync::sync_md3_safe_area_system)
                    .after(bevy_ui_foundation::apply_display_feature_sub_screens_system),
            )
            .add_systems(
                Update,
                surfaces::sync_md3_route_directionality_system
                    .before(bevy_ui_foundation::resolve_display_feature_sub_screens_system),
            )
            // Dialog scrim fades paint through background alpha; the
            // sync advances their factor clock and stamps the colour
            // before layout/extraction reads it. The theme sync
            // re-solves default scrim alphas (dialog and sheet) plus
            // derived clip backdrops when the scheme changes.
            .add_systems(
                Update,
                (
                    surfaces::sync_md3_scrim_fade_system,
                    surfaces::sync_md3_scrim_theme_system
                        .run_if(resource_exists_and_changed::<Md3Theme>),
                ),
            )
            .add_systems(
                Update,
                sheets_carousel::sync_md3_sheet_route_media_query_system
                    .after(bevy_ui_foundation::apply_display_feature_sub_screens_system),
            )
            // One-device-pixel divider hairlines follow the layout scale.
            .add_systems(Update, sync_md3_divider_hairlines_system)
            // Route traversal edge behaviour publishes into the
            // foundation focus scope (WP-27-3/F36).
            .add_systems(Update, sync_md3_traversal_edge_behavior_system)
            // Sheet-handle focus mirrors onto the pill's compact ring.
            .add_systems(Update, sync_md3_sheet_handle_focus_system)
            // Carousel fixed/flex widths re-resolve when the measured
            // viewport width changes (spawn used the nominal 360 dp);
            // lazy carousels keep their ±2 item window materialized.
            .add_systems(
                Update,
                (
                    sheets_carousel::sync_carousel_item_widths_system,
                    sheets_carousel::sync_carousel_lazy_window_system,
                ),
            )
            .add_systems(Update, step_md3_expansion_tiles_system)
            .add_systems(
                Update,
                expansion_panel_list::sync_expansion_panel_gaps_system
                    .after(step_md3_expansion_tiles_system),
            )
            .add_systems(Update, lists_virtual::sync_virtual_list_window_system)
            // Phase-9 animation transitions: stepper cross-fade, data-table
            // sort arrow, and list-tile selection colours. Each writes
            // interpolated colours/heights, so they run after the theme
            // token sync that establishes their targets.
            .add_systems(
                Update,
                (
                    stepper::animate_md3_stepper_transitions_system
                        .after(crate::foundations::theme::sync_theme_colors_system),
                    stepper::repaint_md3_stepper_step_paints_system
                        .after(crate::foundations::theme::sync_theme_colors_system),
                    stepper::sync_stepper_disabled_paints_system
                        .after(crate::foundations::theme::sync_theme_colors_system),
                    stepper::sync_md3_stepper_body_focus_system,
                    stepper::sync_md3_stepper_step_states_system,
                    table::animate_md3_data_table_sort_arrows_system
                        .after(crate::foundations::theme::sync_theme_colors_system),
                    table::sync_md3_data_table_column_widths_system
                        .after(crate::foundations::theme::sync_theme_colors_system),
                    lists::animate_md3_list_item_text_colors_system
                        .after(crate::foundations::theme::sync_theme_colors_system),
                    lists::sync_list_item_disabled_system
                        .after(crate::foundations::theme::sync_theme_colors_system),
                )
                    .chain(),
            );
        // SURF-04: refine list title/supporting top insets from the
        // shaped text's real baselines in the post-layout phase.
        app.add_systems(
            PostUpdate,
            lists::sync_md3_list_item_text_baselines_system.in_set(bevy::ui::UiSystems::PostLayout),
        );
        app.init_resource::<Md3ContainmentRegistered>();
    }
}

/// Converts a backend-neutral size request into a [`Val`].
pub(crate) const fn size_mode_to_val(mode: Md3SizeMode) -> Val {
    match mode {
        Md3SizeMode::Fit | Md3SizeMode::Grow => Val::Auto,
        Md3SizeMode::Fixed(dp) => Val::Px(dp),
        Md3SizeMode::Percent(percent) => Val::Percent(percent),
    }
}

/// Sanitises corner radii `[tl, tr, br, bl]`: `NaN`/negative corners
/// collapse to `0.0`, a positive-infinite corner (a pill radius)
/// clamps to the finite `999 dp` the card shape conversion uses,
/// finite corners pass through.
pub(super) const fn sanitize_radii(radii: [f32; 4]) -> [f32; 4] {
    let mut sanitized = [0.0_f32; 4];
    let mut index = 0_usize;
    while index < 4 {
        let radius = radii[index];
        sanitized[index] = if radius.is_nan() || radius < 0.0 {
            0.0
        } else if radius.is_infinite() {
            999.0
        } else {
            radius
        };
        index += 1;
    }
    sanitized
}

/// Converts backend-neutral edge insets into a [`UiRect`].
pub(crate) const fn insets_to_rect(insets: Md3EdgeInsets) -> UiRect {
    UiRect::new(
        Val::Px(insets.left),
        Val::Px(insets.right),
        Val::Px(insets.top),
        Val::Px(insets.bottom),
    )
}

/// Converts a [`ShapeSpec`] into a `bevy_ui` [`BorderRadius`].
///
/// [`ShapeToken::Full`](crate::foundations::shape::ShapeToken::Full) resolves
/// to infinity; the value is clamped to a large finite radius so the backend
/// can produce a pill without receiving a non-finite length.
pub(crate) const fn shape_to_border_radius(shape: ShapeSpec) -> BorderRadius {
    BorderRadius::px(
        finite_radius(shape.top_left),
        finite_radius(shape.top_right),
        finite_radius(shape.bottom_right),
        finite_radius(shape.bottom_left),
    )
}

/// Replaces a non-finite radius with a value large enough to render a pill.
const fn finite_radius(radius: f32) -> f32 {
    finite_or(radius, 999.0)
}

/// Builds a physical padding/margin rectangle from logical start/end values.
///
/// `start`/`end` are reading-direction edges: in LTR `start` maps to `left`
/// and `end` to `right`; in RTL they swap. Top and bottom pass through
/// unchanged. Shared by every containment/communication builder that accepts
/// directional insets (stepper content, dividers, banners).
pub(crate) const fn directional_padding(
    direction: LayoutDirection,
    start: f32,
    top: f32,
    end: f32,
    bottom: f32,
) -> UiRect {
    let (left, right) = match direction {
        LayoutDirection::Ltr => (start, end),
        LayoutDirection::Rtl => (end, start),
    };
    UiRect::new(Val::Px(left), Val::Px(right), Val::Px(top), Val::Px(bottom))
}

/// Cross-axis travel in dp beyond which a drag no longer counts as
/// axis-dominant.
///
/// This is the sheet/carousel/drawer drags' own veto threshold, not a
/// tap rule: Flutter has no cross-axis veto constant for drag
/// recognizers (axis locking there is arena-driven), so it stays at
/// its long-standing 8 dp independently of
/// [`Md3TouchGestureState::TAP_SLOP_DP`][tap-slop].
///
/// [tap-slop]: crate::core::interaction::Md3TouchGestureState
pub(crate) const AXIS_VETO_CROSS_DP: f32 = 8.0;

/// Returns `true` when a drag's primary axis dominates its cross axis.
///
/// The cross axis only vetoes the gesture once it exceeds both the primary
/// travel and [`AXIS_VETO_CROSS_DP`].
///
/// Sub-threshold jitter on the cross axis never cancels an otherwise
/// axis-consistent drag, and a purely cross-axis drag beyond the
/// threshold is left for the cross-axis consumer instead of being
/// consumed by this gesture.
pub(crate) fn axis_dominant(primary_dp: f32, cross_dp: f32) -> bool {
    let primary = primary_dp.abs();
    let cross = cross_dp.abs();
    if !primary.is_finite() || !cross.is_finite() {
        return false;
    }
    primary >= cross || cross <= AXIS_VETO_CROSS_DP
}

/// Splits a drag/offset vector into `(primary, cross)` travel magnitudes for
/// [`axis_dominant`], where `horizontal` names the primary axis.
pub(crate) const fn drag_axes(distance: Vec2, horizontal: bool) -> (f32, f32) {
    if horizontal {
        (distance.x, distance.y)
    } else {
        (distance.y, distance.x)
    }
}

/// Windowed release-velocity estimate shared by sheets, carousels, and
/// drawers.
///
/// Keeps the last three `(delta, dt)` samples and reports
/// `sum(delta) / sum(dt)` over the window, so one coarse drag event cannot
/// fling a surface on its own (Flutter's `VelocityTracker` behaviour).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct WindowedVelocity {
    /// Estimated velocity in dp/s from the current window.
    pub(crate) velocity_dp_s: f32,
    /// Recent `(delta, dt)` samples, oldest first.
    pub(crate) samples: [(f32, f32); 3],
    /// Number of valid entries in [`Self::samples`].
    pub(crate) sample_count: u8,
}

impl WindowedVelocity {
    /// Clears the window and the estimate.
    pub(crate) const fn reset(&mut self) {
        self.velocity_dp_s = 0.0;
        self.samples = [(0.0, 0.0); 3];
        self.sample_count = 0;
    }

    /// Records one drag event and refreshes the windowed estimate.
    pub(crate) fn record(&mut self, delta_dp: f32, dt_secs: f32) {
        if dt_secs.partial_cmp(&f32::EPSILON) != Some(core::cmp::Ordering::Greater)
            || !dt_secs.is_finite()
            || !delta_dp.is_finite()
        {
            return;
        }
        if self.sample_count < 3 {
            self.samples[self.sample_count as usize] = (delta_dp, dt_secs);
            self.sample_count += 1;
        } else {
            self.samples = [self.samples[1], self.samples[2], (delta_dp, dt_secs)];
        }
        let (mut delta_sum, mut dt_sum) = (0.0_f32, 0.0_f32);
        for &(delta, dt) in self.samples.iter().take(self.sample_count as usize) {
            delta_sum += delta;
            dt_sum += dt;
        }
        if dt_sum > f32::EPSILON {
            self.velocity_dp_s = delta_sum / dt_sum;
        }
    }
}

/// Spawns a themed text child.
///
/// The label is decorative: it carries [`Pickable::IGNORE`] so it never
/// takes the pointer (hover/press) from the interactive container it sits
/// in (list tile headline, card title, stepper control label, ...).
/// Every caller spawns plain labels under a container or button; none
/// attaches picking behaviour to the returned entity.
pub(crate) fn spawn_text(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    text: impl Into<String>,
    color_token: SemanticToken,
    type_token: TypeScaleToken,
) -> Entity {
    let text = text.into();
    let style = type_token.style();
    parent
        .spawn((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(style.size_sp)),
                ..TextFont::default()
            },
            TextColor(theme.color_scheme().color(color_token)),
            ThemeTextColor::new(color_token),
            ThemeTypography::new(type_token),
            Pickable::IGNORE,
        ))
        .id()
}

/// Spawns a text child with a resolved colour and no theme mirror.
///
/// Disabled content uses this path: M3 paints labels at `onSurface` 38 % and
/// a [`ThemeTextColor`] mirror would let `sync_theme_colors_system` restore
/// the opaque enabled colour on the next frame. Like [`spawn_text`] the
/// label is decorative and carries [`Pickable::IGNORE`].
pub(crate) fn spawn_text_tinted(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    text: impl Into<String>,
    color: Color,
    type_token: TypeScaleToken,
) -> Entity {
    let text = text.into();
    let style = type_token.style();
    parent
        .spawn((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(style.size_sp)),
                ..TextFont::default()
            },
            TextColor(color),
            ThemeTypography::new(type_token),
            Pickable::IGNORE,
        ))
        .id()
}

#[cfg(test)]
mod tests {
    use super::{WindowedVelocity, axis_dominant, directional_padding, drag_axes};
    use crate::foundations::theme::LayoutDirection;
    use bevy::math::Vec2;
    use bevy::ui::{UiRect, Val};

    #[test]
    fn axis_dominance_rejects_pure_cross_axis_beyond_slop() {
        assert!(axis_dominant(100.0, 0.0));
        assert!(axis_dominant(100.0, 40.0));
        assert!(axis_dominant(0.0, 8.0), "at the slop the gesture survives");
        assert!(!axis_dominant(0.0, 40.0));
        assert!(!axis_dominant(10.0, 80.0));
        assert_eq!(drag_axes(Vec2::new(3.0, 9.0), true), (3.0, 9.0));
        assert_eq!(drag_axes(Vec2::new(3.0, 9.0), false), (9.0, 3.0));
    }

    #[test]
    fn directional_padding_swaps_start_end_in_rtl() {
        let ltr = directional_padding(LayoutDirection::Ltr, 60.0, 0.0, 24.0, 8.0);
        assert_eq!(
            ltr,
            UiRect::new(Val::Px(60.0), Val::Px(24.0), Val::Px(0.0), Val::Px(8.0))
        );
        let rtl = directional_padding(LayoutDirection::Rtl, 60.0, 0.0, 24.0, 8.0);
        assert_eq!(
            rtl,
            UiRect::new(Val::Px(24.0), Val::Px(60.0), Val::Px(0.0), Val::Px(8.0))
        );
    }

    #[test]
    fn windowed_velocity_averages_the_last_three_samples() {
        let mut velocity = WindowedVelocity::default();
        velocity.record(30.0, 0.1);
        velocity.record(30.0, 0.1);
        velocity.record(-60.0, 0.1);
        assert!(velocity.velocity_dp_s.abs() <= f32::EPSILON);
        velocity.record(90.0, 0.1);
        // Window now holds (30, -60, 90) over 0.3 s.
        assert!((velocity.velocity_dp_s - 200.0).abs() < 1e-3);
        velocity.reset();
        assert_eq!(velocity.velocity_dp_s, 0.0);
        assert_eq!(velocity.sample_count, 0);
    }
}

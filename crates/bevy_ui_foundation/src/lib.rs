//! Standalone, design-system-agnostic foundation UI primitives for Bevy 2D UI.
//!
//! ## Interactive samples
//!
//! Every foundation primitive has an English guide and an interactive WASM
//! demo on the <a href="../../samples/">widget samples site</a> (foundation
//! binary: <a href="../../demo/foundation/">/demo/foundation/</a>).
//!
//! Provides zero-macro fluent layout, display, scrolling, virtualization, input/form,
//! overlay, motion, and native ECS reactive primitives with zero dependencies on any
//! specific design system.
//!
//! The ICU4X-backed localized date module (`date`) is behind the
//! default-on `date` Cargo feature: build with `--no-default-features`
//! to drop the module (including the `Locale` and civil
//! `Date`/`Weekday` re-exports), this crate's direct ICU4X
//! dependencies, and `jiff` when no calendar or date-picker UI is
//! needed.
//!
//! Measured with `cargo tree`, that removes 11 of the 22
//! `icu_*` crates; the other 11 remain transitively via
//! `bevy_text`/`parley` text shaping, so the ICU dependency tree is
//! reduced, not eliminated.
//!
//! # Quickstart
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use bevy_ui_foundation::prelude::*;
//!
//! fn main() {
//!     App::new()
//!         .add_plugins((DefaultPlugins, UiFoundationPlugin))
//!         .add_systems(Startup, spawn_ui)
//!         .run();
//! }
//!
//! fn spawn_ui(mut commands: Commands) {
//!     Column::new()
//!         .gap(12.0)
//!         .padding(16.0)
//!         .child(UiText::new("Hello, bevy_ui_kit"))
//!         .child(Row::new().gap(8.0).child(Spacer::new()))
//!         .spawn_into(&mut commands, None);
//! }
//! ```
//!
//! Reduced-motion detection is a host duty: Bevy 0.20 exposes no reliable
//! OS `prefers-reduced-motion` source, so hosts populate
//! [`UiMotionConfig::reduced_motion`] from their platform/theme settings
//! ([`sync_reduced_motion`] bridges theme and config).
//!
//! Hosts also choose the [`ReducedMotionStyle`] applied to timed
//! transitions and controller flings: fast-running `Scale` by default
//! (mirroring Flutter's `0.05` duration scale), or instant `Snap` as an
//! opt-in. Animations with [`AnimationBehavior::Preserve`] ignore
//! reduced motion entirely.
//!
//! Per-view environment values live in the consolidated
//! [`MediaQueryData`] resource/component (Flutter's `MediaQueryData`).
//! The foundation sync mirrors window size/ratio, the WP-1 insets, and
//! the gesture touch slop into it, and `reduce_motion` synchronises with
//! [`UiMotionConfig::reduced_motion`] (the separate `disable_animations`
//! engine flag stays host-fed).
//!
//! Host-fed `display_features` drive the [`DisplayFeatureSubScreen`]
//! foldable placement; design crates project onto it (Md3
//! brightness/size/insets) without owning a second viewport truth.
//!
//! [`View`] wrappers bind a subtree to one window entity with its own
//! published media query and focus scope (WP-27-2/ADAPT-19, the
//! `View.of` lookup family).

pub mod a11y;
pub mod color_blend;
pub mod controlled_sync;
pub mod core;
#[cfg(feature = "date")]
pub mod date;
pub mod date_order;
pub mod display;
mod editable_content_size;
pub mod input;
pub mod layout;
pub mod media_query;
pub mod motion;
pub mod numeric;
pub mod reactive;
pub mod scroll;
pub mod state_property;
#[cfg(feature = "test-support")]
pub mod test_support;
pub mod text;
pub mod text_edit;
pub(crate) mod text_edit_history;
pub mod text_edit_selection;
pub mod text_smart_punct;

use bevy::app::{App, Plugin, PostUpdate, Update};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ui::UiScale;
use bevy::ui_widgets::popover::PopoverPlugin;
use bevy::ui_widgets::{ScrollAreaPlugin, ScrollbarPlugin};

pub use a11y::{
    ANNOUNCE_TTL_SECS, AnnounceOverride, AnnouncementPlatform, AttributedString,
    BlockSemanticsNode, ExcludeSemanticsNode, IOS_FORM_ANNOUNCEMENT_DELAY_SECS, MergeSemantics,
    MergeSemanticsNode, OrdinalSortKey, PendingAnnouncements, SEMANTICS_ACTION_COPY_ID,
    SEMANTICS_ACTION_CUT_ID, SEMANTICS_ACTION_DISMISS_ID, SEMANTICS_ACTION_LONG_PRESS_ID,
    SEMANTICS_ACTION_PASTE_ID, Semantics, SemanticsCollapse, SemanticsCustomAction,
    SemanticsDecrement, SemanticsExpand, SemanticsIncrement, SemanticsInputType,
    SemanticsPassthroughNode, SemanticsProperties, SemanticsScrollIntoView, SemanticsSetValue,
    SemanticsSortKey, SemanticsStringAttribute, advance_pending_announcements_system, announce,
    apply_form_field_to_semantics, clamp_numeric, copy_custom_action, cut_custom_action,
    deliver_form_announcement, dismiss_custom_action, handle_accessibility_action_requests,
    long_press_custom_action, paste_custom_action, sync_announce_overrides_system,
    sync_blocked_semantics_system, sync_excluded_semantics_system,
    sync_form_field_semantics_system, sync_merged_semantics_system,
    sync_semantics_passthrough_system, sync_semantics_properties_system,
};
pub use color_blend::{
    srgb_blended_color, srgb_exact_color, srgb_matched_alpha, srgb_matched_alpha_to,
    srgb_matched_color, srgb_matched_color_to,
};
pub use controlled_sync::{ControlledOutcome, ControlledSync, reconcile};
pub use core::{
    AnyUiElement, IntoUiElement, MAX_ANCESTOR_WALK, ParentElement, RenderOnce, Styled, UiStyle,
    current_spawn_direction, self_and_ancestors,
};
#[cfg(feature = "date")]
pub use date::Locale;
pub use date_order::{DatePickerDateOrder, DatePickerDateTimeOrder};
pub use display::{
    BaseBackgroundColor, BaseBorderColor, BaseBoxShadow, BaseImageColor, BaseOutlineColor,
    BaseTextColor, CLIP_CORNER_WGSL, ClipCornerMaterial, ClipCornerOccluder, ClipOval, ClipRRect,
    ClipRect, DEFAULT_SELECTABLE_SELECTION_COLOR, DEFAULT_TEXT_FONT_SIZE, DIVIDER_M3_SPACE_DP,
    DIVIDER_M3_THICKNESS_DP, DefaultTextStyle, DimmedColors, Divider, DividerAxis,
    EffectiveOpacity, FALLBACK_GLYPH, FractionalTranslation, IDENTITY_COLOR_MATRIX,
    MAX_TEXT_SCALER_DEPTH, Opacity, OpacityPropagationSet, PLACEHOLDER_DEFAULT_COLOR,
    PLACEHOLDER_DEFAULT_FALLBACK, PLACEHOLDER_DEFAULT_STROKE_WIDTH, Placeholder,
    SELECTABLE_TEXT_TOOLBAR_GAP_DP, SELECTABLE_TEXT_TOOLBAR_SURFACE_COLOR,
    SELECTION_HANDLE_DEFAULT_COLOR, SELECTION_HANDLE_SIZE_DP, SELECTION_TOOLBAR_Z_INDEX,
    SelectableTextCopyRequested, SelectableTextState, SelectableTextToolbarAction,
    SelectableTextToolbarButton, SelectableTextToolbarPortal, SelectionHandle,
    SelectionHandlePosition, SelectionHandleSide, TextGlyphHit, TextLayoutCaretPosition,
    TextLayoutCluster, TextLayoutLine, TextLayoutMetrics, TextLayoutSelectionRect, TextScaler,
    TransformBox, UiBackdropFilter, UiClipBehavior, UiDefaultTextStyle, UiDirectionality,
    UiEllipsisAdvanceCache, UiIcon, UiIconGlyphOverride, UiIconMarker, UiIconRegistry, UiImage,
    UiImageFillMarker, UiImageFit, UiOpacity, UiPinnedTextFont, UiProportionalLeading,
    UiSelectableText, UiText, UiTextAlign, UiTextBaseFontSize, UiTextBaseStyle, UiTextLimits,
    UiTextLocale, UiTextOverflow, UiTextSectionState, UiTextSpan, UiTextTruncationState,
    UiTextWidthBasis, apply_ui_text_limits_system, center_icon_glyph, compose_text_scale,
    copy_selectable_selection, effective_opacity_of, flutter_box_shadow, flutter_draw_shadow,
    grapheme_hit_at_pointer, grapheme_hit_from_glyphs, grapheme_index_from_glyphs,
    is_selection_handle, minimal_caret_scroll_offset_x, minimal_caret_scroll_offset_y,
    nearest_text_scaler, nearest_ui_default_text_style, nearest_ui_directionality,
    propagate_opacity_system, register_clip_corner_shader, sanitize_text_scale_bounds,
    sanitize_text_scale_factor, selection_handle_insets, selection_handle_position,
    spawn_selection_handles, spawn_shape_clip_occluders, spawn_text,
    sync_clip_corner_materials_system, sync_fill_image_content_size_system,
    sync_selectable_text_paint_system, sync_selectable_text_position_system, sync_ui_icons_system,
    sync_ui_text_scaler_system, sync_ui_text_style_system, text_layout_pointer_position,
};
pub use input::FormFieldNativeTextInputDelegated;
pub use input::{
    ActionDispatcher, ActionHandler, ActionInvoked, ActionListener, ActionOverrides,
    ActionPredicate, Actions, AnchorAlign, AnchorSide, AppInteractionUiExt, ArenaMode,
    AutofillGroup, AutofillHint, AutofillHints, AutofillSecret, AutofillSystems, AutovalidateMode,
    ButtonPressState, CharacterChord, ConfirmDismissFn, ConfirmDismissRequested,
    DEFAULT_MENU_ATTACHMENT_OFFSET_DP, DEFAULT_MENU_OVERLAY_PADDING_DP,
    DEFAULT_OVERLAY_FLIP_MARGIN, DISMISS_FLING_VELOCITY_SCALE, DISMISS_INTENT,
    DISMISS_MIN_FLING_VELOCITY, DISMISS_MIN_FLING_VELOCITY_DELTA, DISMISS_THRESHOLD,
    DeferredConfirmDismissFn, DismissDirection, DismissFlingKind, DismissHandler, DismissRequested,
    DismissUpdateDetails, DismissUpdateFn, Dismissible, DismissibleBackground,
    DismissibleCallbacks, DismissibleContent, DismissibleDismissed, DismissiblePhase,
    DismissibleSecondaryBackground, DismissibleState, DragDownDetails, DragDownHandler,
    DragEndDetails, DragEndHandler, DragFamilyLifecycle, DragGestureState, DragStartBehavior,
    DragStartDetails, DragStartHandler, DragUpdateDetails, DragUpdateHandler,
    EarlyKeyEventHandlers, EarlyKeyHandlers, FeedbackRequested, FocusDirection, FocusEntityMap,
    FocusId, FocusKeyFrameState, FocusKeyHandler, FocusKeyHandlerFn, FocusOrderKey,
    FocusScopeState, FocusSurface, FocusSurfaceState, FollowerLink, FormFieldNativeTextInput,
    FormFieldState, FormGroupState, GestureActivated, GestureArenaKind, GestureArenaMember,
    GestureArenaState, GestureCallbacks, GestureConfig, GestureDetector, GestureDetectorMarker,
    GestureDoubleTapped, GestureDragCancelled, GestureDragDown, GestureDragEnded,
    GestureDragStarted, GestureDragUpdated, GestureHorizontalDragCancelled,
    GestureHorizontalDragDown, GestureHorizontalDragEnded, GestureHorizontalDragStarted,
    GestureHorizontalDragUpdated, GestureLongPressMove, GestureLongPressUp, GestureLongPressed,
    GesturePanCancelled, GesturePanDown, GesturePanEnded, GesturePanStarted, GesturePanUpdated,
    GesturePointerKind, GestureScaleEnded, GestureScaleStarted, GestureScaleUpdated,
    GestureSecondaryTapCancelled, GestureSecondaryTapDown, GestureSecondaryTapUp,
    GestureSecondaryTapped, GestureSlops, GestureState, GestureTapCancelled, GestureTapDown,
    GestureTapUp, GestureTertiaryTapCancelled, GestureTertiaryTapDown, GestureTertiaryTapUp,
    GestureTertiaryTapped, GestureVerticalDragCancelled, GestureVerticalDragDown,
    GestureVerticalDragEnded, GestureVerticalDragStarted, GestureVerticalDragUpdated,
    GlobalKeyEventHandlerFn, HeadlessImeBatch, HeadlessImeStep, HitTestBehavior, HoverHandler,
    InkWell, InkWellInteraction, InkWellMarker, InterleavedKeyDispatchRegistered, InvokeOutcome,
    K_DOUBLE_TAP_MIN_TIME_MS, K_DOUBLE_TAP_SLOP, K_DOUBLE_TAP_TIMEOUT_MS, K_LONG_PRESS_TIMEOUT_MS,
    K_PAN_SLOP, K_PRECISE_POINTER_HIT_SLOP, K_PRECISE_POINTER_PAN_SLOP,
    K_PRECISE_POINTER_SCALE_SLOP, K_PRESS_TIMEOUT_MS, K_SCALE_SLOP, K_TOUCH_SLOP, KeyChord,
    KeyDispatchSuspended, KeyEventResult, LateKeyEventHandlers, LateKeyHandlers, LeaderLink,
    LogicalKeyChord, LogicalKeySetChord, LongPressMoveDetails, LongPressMoveHandler,
    LongPressUpDetails, LongPressUpHandler, MIN_TOUCH_TARGET_DP, Modifiers, MouseCursor,
    MouseRegion, MouseRegionCallbacks, MouseRegionEntered, MouseRegionExited, MouseRegionHovered,
    MouseRegionState, NativeCursorIconActive, NativeDirectionalNavigationActive,
    NativeInputDispatchActive, NativeTabNavigationActive, NativeTextInputActive,
    OVERLAY_HOST_Z_INDEX, OverlayAnchorPlacement, OverlayChildBuilder, OverlayEntry,
    OverlayFlipToFit, OverlayHost, OverlayMenuPlacement, OverlayOccludedNode, OverlayOpenPosition,
    OverlayPortal, OverlayPortalBuilder, OverlayPortalController, OverlayRootViewport,
    PAGE_DOWN_INTENT, PAGE_UP_INTENT, PointerSpace, PopInvoked, PopRequested, PopResult, PopScope,
    PortalOverlayChild, ScaleEndDetails, ScaleEndHandler, ScaleGestureState, ScaleStartDetails,
    ScaleStartHandler, ScaleUpdateDetails, ScaleUpdateHandler, ShortcutActivator,
    ShortcutChainAccess, ShortcutMap, Shortcuts, TabGroupGatherable, TapHandler, TapKeepsPastSlop,
    TapSlopGuard, TapSlopTracker, TextEditShortcutProfile, TextEditingDelta,
    TextEditingDeltaApplied, TextSelectionPolicy, TraversalEdgeBehavior, TraversalPolicy,
    UnfocusDisposition, VelocityTrackerKind, adopt_native_text_inputs_system,
    anchored_menu_position, anchored_position, anchored_position_at, anchored_position_flipped,
    anchored_position_in_viewport, apply_headless_ime_step_to_core,
    apply_headless_ime_step_to_core_at, apply_ime_preedit_to_core, cancel_ime_composing_in_core,
    clear_ime_preedit_mirror, clear_touch_only_hover_system, combine_key_event_results,
    commit_ime_to_core, commit_ime_to_core_at, compute_slops, diff_text_editing_delta,
    dismissible_resize_height_factor, drain_ime_messages_system, edit_now_ms,
    edit_shortcut_character, effective_navigation_key_code, form_field_native_mirror,
    grapheme_boundaries, grapheme_index_of_byte, handle_focus_directional_system,
    handle_focus_keys_system, handle_focus_traversal_system, handle_form_field_keyboard_system,
    handle_key_dispatch_system, handle_overlay_escape_system, handle_shortcuts_system,
    ime_mirror_composing_range, is_touch_only_hover, layer_link_position,
    layer_link_position_flipped, mask_obscured_compose, matches_edit_shortcut,
    mirror_input_focus_system, native_editable_text, native_preedit, native_push_deferred,
    native_selection_key, native_text_input_enabled, obscured_value_after_pull,
    on_dismissible_cancel, on_dismissible_drag, on_dismissible_drag_end, on_dismissible_drag_start,
    pointer_to_physical, position_overlay_portals_system, project_native_text_edits_system,
    proportional_glyph_ordinal, push_native_text_inputs_system, refresh_native_cursor_icon_active,
    refresh_native_text_input_active, request_pop, request_pop_with_result, selection_policy,
    set_ime_preedit_mirror, step_dismissibles_system, step_tab_focus, sync_autofill_secret,
    sync_directional_navigation_map_system, sync_dismissible_slots_system,
    sync_focus_excluded_system, sync_focus_rects_system, sync_focus_surfaces_system,
    sync_focus_tab_indices_system, sync_focus_tree_links_system,
    sync_form_field_validation_announcements_system,
    sync_form_group_validation_announcements_system, sync_layer_links_system,
    sync_mouse_region_cursor_system, sync_overlay_host_entries_system, sync_overlay_portals_system,
    update_gesture_arenas_system, update_gesture_state_system, validate_form_fields_on_blur_system,
    write_text_editing_delta,
};
pub use layout::{
    Align, AlignNode, Alignment, AlignmentDirectional, AspectRatio, AspectRatioNode, Axis,
    Baseline, BaselineNode, BlockSemantics, BoxConstraints, BoxConstraintsTransformFn, Center,
    Column, ConstrainedBox, ConstrainedBoxNode, ConstraintsTransformBox,
    ConstraintsTransformBoxNode, Container, ContainerFill, CrossAxisAlignment, CustomAlignmentNode,
    CustomMultiChildLayout, CustomMultiChildLayoutDelegate, CustomMultiChildLayoutNode,
    DeviceOrientationBuilder, DeviceOrientationBuilderCallback, DeviceOrientationBuilderContext,
    DeviceOrientationBuilderFn, DeviceOrientationBuilderNode, DeviceOrientationBuilderReuseFn,
    Directionality, DisplayCornerRadii, DisplayFeature, DisplayFeatureState,
    DisplayFeatureSubScreen, DisplayFeatureSubScreenNode, DisplayFeatureType, DisplayRect,
    ExcludeSemantics, Expanded, FittedBox, FittedBoxFit, FittedBoxNode, Flex, FlexBaselineNode,
    FlexChildKind, FlexContainerNode, FlexDirectionNode, FlexFillNode, FlexFit, Flexible, Flow,
    FlowChildPaint, FlowDelegate, FlowGetConstraintsForChildFn, FlowGetSizeFn, FlowNode,
    FlowPaintChildrenFn, FlowPaintingContext, FocusExcluded, FractionalSizedBoxNode,
    FractionallySizedBox, Grid, GridNode, IgnoreBaseline, IgnoreBaselineNode, IndexedStack,
    IntrinsicAxis, IntrinsicHeight, IntrinsicNode, IntrinsicWidth, LayoutBuilder,
    LayoutBuilderCallback, LayoutBuilderContext, LayoutBuilderFn, LayoutBuilderNode,
    LayoutBuilderReuseFn, LimitedBox, LimitedBoxNode, MENU_VIEW_PADDING_DP, MainAxisAlignment,
    MainAxisSize, MultiChildGetSizeFn, MultiChildLayoutContext, MultiChildPerformLayoutFn,
    Offstage, OrientationBuilder, OrientationBuilderCallback, OrientationBuilderContext,
    OrientationBuilderFn, OrientationBuilderNode, OrientationBuilderReuseFn, OverflowBar,
    OverflowBarAlignment, OverflowBarDirectionNode, OverflowBarNode, OverflowBox, OverflowBoxFit,
    OverflowBoxNode, Padding, PaddingDeltaLayer, PaddingDeltaSource, PaddingDirectionNode,
    PassThroughNode, Positioned, PositionedDirectionNode, PositionedNode, ProbeContext,
    RebuildFilter, RebuildFilterFn, Row, SafeArea, SafeAreaBase, SafeAreaInsets, SafeAreaMinimum,
    SafeAreaNode, SizedBox, SizedBoxAxisExtent, SizedBoxNode, SizedOverflowBox,
    SizedOverflowBoxNode, Spacer, Stack, StackAlignmentNode, StackChildNode, StackFillNode,
    StackFit, StackNode, StackOffsetNode, Table, TableBorder, TableBorderSide, TableCell,
    TableCellNode, TableCellVerticalAlignment, TableColumnWidth, TableDirectionNode, TableNode,
    TableOverlayNode, TableRow, TableRowDecoration, TextBaseline, TextDirection, TickerGate,
    TickerMode, TickerModeNode, UiRect, UnconstrainedBox, UnconstrainedBoxNode, VerticalDirection,
    View, ViewAnchor, ViewAnchorNode, ViewCollection, ViewContext, ViewInsets, ViewNode,
    ViewPaddingInsets, Visibility, Wrap, WrapCrossAlignment, WrapDirectionNode, WrapNode,
    apply_display_feature_sub_screens_system, avoid_bounds, cap_anchor_point,
    cleanup_padding_delta_layers, closest_sub_screen, compute_table_column_widths,
    constraints_from_node, distance_from_point_to_rect, footprint_inset, grid_columns_for_extent,
    grid_tile_height, maybe_view_of, nearest_window_entity, orientation_from_constraints,
    release_container_fill_system, resolve_display_feature_sub_screens_system,
    scaled_menu_padding_dp, scaled_padding_dp, split_padding_addition, sub_screens_in_bounds,
    sync_baseline_system, sync_custom_alignment_system, sync_custom_multi_child_layout_system,
    sync_escape_boxes_system, sync_fitted_boxes_system, sync_flex_runtime_system, sync_flow_system,
    sync_grid_runtime_system, sync_intrinsic_system, sync_layout_direction_system,
    sync_padding_delta_layer, sync_safe_area_system, sync_sizing_boxes_system,
    sync_stack_runtime_system, sync_table_decorations_system, sync_table_runtime_system,
    sync_view_wrappers_system, sync_wrap_runtime_system, tap_target_inner_node,
    tap_target_outer_node, text_layout_first_baseline_px,
    update_device_orientation_builders_system, update_layout_builders_system,
    update_orientation_builders_system, update_overflow_bars_system, view_context_of,
    view_for_spawn_parent, view_of, window_for_spawn_parent,
};
pub use media_query::{
    GestureSettings, MAX_MEDIA_QUERY_DEPTH, MediaQueryData, MediaQueryDataComponent,
    MediaQueryOrientation, NavigationMode, PlatformBrightness, nearest_media_query,
    supports_announce_for, sync_media_query_system, sync_media_query_window_components_system,
};
pub use motion::{
    Animatable, AnimatedBox, AnimatedBoxState, AnimatedCrossFade, AnimatedCrossFadeState,
    AnimatedDefaultTextStyle, AnimatedDefaultTextStyleState, AnimatedFractionallySizedBox,
    AnimatedFractionallySizedBoxState, AnimatedOpacity, AnimatedOpacityState, AnimatedPadding,
    AnimatedPaddingState, AnimatedPhysicalModel, AnimatedPhysicalModelState, AnimatedPositioned,
    AnimatedPositionedState, AnimatedPrimitiveCompleted, AnimatedRotation, AnimatedScale,
    AnimatedSize, AnimatedSizeState, AnimatedSlide, AnimatedSwitcher, AnimatedSwitcherState,
    AnimatedTextStyle, AnimatedTransformState, AnimatedVisibility, AnimatedVisibilityState,
    AnimatedVisibilityStyle, AnimatedVisibilityTimed, AnimationBehavior, AnimationControllerState,
    AnimationInterpolate, AnimationSimulation, AnimationStatus, AnimationStatusChanged,
    AnimationValue, ClosureHeroRectTween, ColorTween, ConstantTween, CreateHeroRectTween,
    CrossFadeLayer, CrossFadeLayoutBuilder, CurvedAnimation, DEFAULT_ELASTIC_PERIOD,
    DEFAULT_SPRING_DAMPING, DEFAULT_SPRING_MASS, DEFAULT_SPRING_STIFFNESS, EasingCurve,
    FADE_IN_IMAGE_DEFAULT_DURATION_SECS, FADE_IN_IMAGE_DEFAULT_FADE_OUT_DURATION_SECS,
    FLING_SPRING_MASS, FLING_SPRING_STIFFNESS, FLING_TOLERANCE_DISTANCE, FadeInImage,
    FadeInImageState, FadeInImageTransition, FadeTransition, FlippedTweenSequence,
    FractionallySizedLayer, Hero, HeroCreateRectTween, HeroFlight, HeroFlightDirection,
    HeroFlightRequest, HeroFlightShuttleBuilder, HeroMode, HeroPlaceholderBuilder, HeroRegistry,
    HeroState, HeroTag, IgnoreAnimatedTextStyle, IntTween, LinearHeroRectTween, MotionDriver,
    PhysicalModelShape, PhysicalModelStyle, REDUCED_MOTION_DT_SCALE,
    REDUCED_MOTION_FLING_VELOCITY_SCALE, RectTween, ReducedMotionStyle, ScaleTransition, SizeTween,
    SlideTransition, SpringDescription, SpringScalar, SpringSimulation, StepTween, SwitcherChild,
    SwitcherLayer, SwitcherLayoutBuilder, TimedColor, TimedConfig, TimedCurve, Tween,
    TweenAnimationBuilder, TweenAnimationState, TweenColorAnimationBuilder,
    TweenColorAnimationState, TweenSequence, TweenSequenceItem, UiMotionConfig,
    register_animation_value_system, step_animation_values_system, sync_reduced_motion,
};
pub use numeric::{VelocitySmoother, char_to_byte_index, spring_solution, truncate_chars};
pub use reactive::{
    AppReactiveUiExt, KeyExtractFn, KeyedItemBuildFn, KeyedItemUpdateFn, KeyedList,
    ProgressComputeFn, ReactiveBuildFn, ReactiveBuilder, ReactiveDisposeFn, ReactiveEffect,
    ReactiveEffectFn, ReactiveOutput, ReactiveProgress, ReactiveSyncSet, ReactiveText,
    ReactiveVisible, TextComputeFn, ValueNotifier, VisiblePredicateFn, sync_keyed_list_system,
    sync_reactive_builders_system, sync_reactive_effects_system, sync_reactive_progress_system,
    sync_reactive_text_system, sync_reactive_visible_system,
};
#[allow(
    deprecated,
    reason = "the deprecated foundation `ScrollbarThumb`/`ScrollbarTrack` aliases stay re-exported at the crate root for one minor version"
)]
pub use scroll::{
    AxisDirection, BallisticSimulationRequest, BouncingScrollSimulation, BoundedFrictionSimulation,
    COLLAPSE_SNAP_DURATION_SECS, ClampedSimulation, ClampingScrollSimulation, CollapseFraction,
    CollapseLink, ControllerId, CustomScrollView, DEFAULT_COLLAPSE_STRETCH_RANGE_DP,
    DEFAULT_SNAP_DURATION_SECS, DEFAULT_STRETCH_TRIGGER_OFFSET_PX, DragCompetition,
    EffectiveScrollPhysics, EnsureVisible, EnsureVisibleAlignmentPolicy, EnsureVisibleTargetRect,
    FixedExtentSnap, FloatingHeaderSnapConfiguration, FloatingHeaderState, FrictionSimulation,
    GravitySimulation, GrowthDirection, KeyboardIncrementCalculator, KeyboardIncrementCalculatorFn,
    KeyboardScrollExempt, LazyGrid, MATERIAL_SCROLLBAR_MIN_THUMB_DP,
    MAX_PRIMARY_SCROLL_CONTROLLER_DEPTH, MAX_SCROLL_BEHAVIOR_DEPTH, MultitouchDragStrategy,
    NestedScrollCoordinator, NestedScrollSnapshot, OverScrollHeaderStretchConfiguration,
    OverscrollIndicator, OverscrollIndicatorMode, PageSnap, PersistentHeaderLayout,
    PersistentHeaderMode, PersistentHeaderShowOnScreenConfiguration, PrimaryScrollController,
    PrimaryScrollControllerComponent, PrimaryScrollTarget, PrimaryScrollView,
    RAW_SCROLLBAR_MIN_THUMB_DP, RAW_SCROLLBAR_THICKNESS_DP, STATUS_BAR_TAP_DURATION_SECS,
    ScrollAnimationCompleted, ScrollAxis, ScrollBallisticOverride, ScrollBallisticSpringFactory,
    ScrollBehaviorComponent, ScrollBehaviorResource, ScrollClipBehavior, ScrollConfig,
    ScrollContentWrapper, ScrollControllerHandle, ScrollControllerMembership,
    ScrollControllerRegistry, ScrollDecelerationRate, ScrollDelta, ScrollDirection,
    ScrollDragDevice, ScrollDragDevices, ScrollDragTracker, ScrollExtentsMeasured, ScrollHandle,
    ScrollHold, ScrollIncrementDetails, ScrollIncrementType, ScrollMetricsSnapshot,
    ScrollNotification, ScrollOverscrollGlowEdge, ScrollPageRequest, ScrollPageTarget,
    ScrollPanTracker, ScrollPhysics, ScrollPhysicsPolicy, ScrollPlatform, ScrollRestorationStore,
    ScrollSpringDescription, ScrollSpringSimulation, ScrollTo, ScrollToController, ScrollToPage,
    ScrollToTop, ScrollView, ScrollViewKeyboardDismissBehavior, ScrollViewScrollbarThumb,
    ScrollViewScrollbarTrack, ScrollViewState, ScrollbarSide, ScrollbarThumb, ScrollbarThumbDrag,
    ScrollbarTrack, ScrollbarVisibility, ScrollbarVisibilityMode, Simulation, Sliver,
    SliverBoxBuildFn, SliverConstraints, SliverFixedExtentList, SliverGeometry, SliverGrid,
    SliverGridChildGeometry, SliverGridDelegate, SliverGridLayout, SliverHeaderBuildFn,
    SliverHeaderBuildInputs, SliverHeaderOptions, SliverHeaderShouldRebuildFn, SliverItemBuildFn,
    SliverItemPosition, SliverList, SliverPadding, SliverPersistentHeader, SliverSection,
    SliverSectionLayout, SliverSectionPosition, SliverSectionRuntime, SliverSections,
    SliverToBoxAdapter, SliverViewportLayout, SliverViewportState, SpringType, Tolerance,
    TwoDimensionalChildGeometry, TwoDimensionalChildPlacement, TwoDimensionalGridDelegate,
    TwoDimensionalGridView, TwoDimensionalHandles, TwoDimensionalLayoutQuery,
    TwoDimensionalMainAxis, TwoDimensionalRoot, TwoDimensionalScrollView, TwoDimensionalVicinity,
    TwoDimensionalVicinityBuildFn, TwoDimensionalViewportBinding, TwoDimensionalViewportDelegate,
    TwoDimensionalViewportLayout, TwoDimensionalViewportState, TwoDimensionalViewportView,
    VelocityEstimate, VirtualGridBuilder, VirtualGridItemPosition, VirtualGridItemSpec,
    VirtualGridLayout, VirtualGridLayoutItem, VirtualGridState, VirtualGridView,
    VirtualItemBuildFn, VirtualListBuilder, VirtualListItemPosition, VirtualListState,
    VirtualListView, advance_stretch_trigger, animate_scroll_to, animate_scroll_to_controller,
    animate_scroll_to_page, apply_growth_direction_to_scroll_direction,
    apply_inherited_scroll_behavior_system, cross_axis_direction_for,
    distribute as distribute_nested_scroll_delta, ensure_visible_system, estimate_pointer_velocity,
    estimate_velocity, estimate_velocity_with_kind, fast_out_slow_in,
    handle_mouse_wheel_scroll_system, jump_scroll_to, jump_scroll_to_controller,
    jump_scroll_to_page, jump_two_dimensional_scroll_to, keyboard_scroll_system,
    layout_sliver_sequence, nearest_primary_scroll_controller, nearest_scroll_behavior,
    next_scroll_page, position_sliver_items_system, position_sliver_sections_system,
    position_two_dimensional_children_system, position_virtual_grid_items_system,
    position_virtual_list_items_system, previous_scroll_page, register_scroll_drag_observers,
    register_scrollbar_thumb_drag_observers, scroll_to_controller_system, scroll_to_page_system,
    scroll_to_top_system, standard_box_geometry, sync_collapse_links_system,
    sync_nested_ballistic_system, sync_overscroll_indicators_system,
    sync_scroll_accessibility_system, sync_scroll_controller_registry_system,
    sync_scroll_views_system, sync_sliver_viewport_system, sync_two_dimensional_handles_system,
    sync_two_dimensional_viewport_system, sync_virtual_grid_system, sync_virtual_lists_system,
};
pub use state_property::{WidgetState, WidgetStates, WidgetStatesConstraint};
pub use text_edit::{
    ComposingRange, DEFAULT_HISTORY_LIMIT, FormattedTextValue, MaxLengthEnforcement,
    SelectionDirection, TextAffinity, TextCapitalization, TextEditCore, TextInputFormatter,
    TextInputFormatterFn,
};
pub use text_smart_punct::{apply_smart_punctuation, smarten_dashes, smarten_quotes};

/// Commonly used types and traits for rapid Flutter/`gpui-kit`-style UI authoring.
pub mod prelude {
    pub use crate::{
        Align, Alignment, AlignmentDirectional, AnimatedBox, AnimatedCrossFade,
        AnimatedDefaultTextStyle, AnimatedFractionallySizedBox, AnimatedOpacity, AnimatedPadding,
        AnimatedPhysicalModel, AnimatedPositioned, AnimatedRotation, AnimatedScale, AnimatedSize,
        AnimatedSlide, AnimatedSwitcher, AnimatedTextStyle, AnimatedVisibility, AnimationBehavior,
        AnimationControllerState, AnimationStatus, AnimationValue, AnyUiElement,
        AppInteractionUiExt, AppReactiveUiExt, ArenaMode, AspectRatio, AutovalidateMode, Axis,
        Baseline, BlockSemantics, BoxConstraints, Center, ClipCornerMaterial, ClipCornerOccluder,
        ClipOval, ClipRRect, ClipRect, ColorTween, Column, ComposingRange, ConstrainedBox,
        ConstraintsTransformBox, Container, ControlledOutcome, ControlledSync, ControllerId,
        CrossAxisAlignment, CustomMultiChildLayout, CustomMultiChildLayoutDelegate,
        CustomScrollView, DEFAULT_HISTORY_LIMIT, DatePickerDateOrder, DatePickerDateTimeOrder,
        DefaultTextStyle, DeviceOrientationBuilder, Directionality, DismissDirection,
        DismissRequested, Dismissible, DisplayCornerRadii, DisplayFeature, DisplayFeatureState,
        DisplayFeatureSubScreen, DisplayFeatureType, DisplayRect, Divider, DragStartBehavior,
        EarlyKeyEventHandlers, EasingCurve, ExcludeSemantics, Expanded, FadeInImage,
        FadeTransition, FittedBox, FittedBoxFit, FixedExtentSnap, Flex, FlexFit, Flexible, Flow,
        FlowChildPaint, FlowDelegate, FocusDirection, FocusKeyHandler, FocusScopeState,
        FocusSurface, FollowerLink, FormFieldNativeTextInput, FormFieldState, FormGroupState,
        FractionalTranslation, FractionallySizedBox, GestureArenaKind, GestureArenaState,
        GestureConfig, GestureDetector, GestureSettings, Grid, Hero, HeroRegistry, HeroTag,
        HitTestBehavior, IgnoreBaseline, IndexedStack, InkWell, InkWellInteraction, IntoUiElement,
        IntrinsicHeight, IntrinsicWidth, KeyChord, KeyEventResult, KeyedList, LateKeyEventHandlers,
        LazyGrid, LeaderLink, LimitedBox, MainAxisAlignment, MainAxisSize, MaxLengthEnforcement,
        MediaQueryData, MediaQueryDataComponent, MediaQueryOrientation, MergeSemantics, Modifiers,
        MouseCursor, MouseRegion, NativeCursorIconActive, NativeDirectionalNavigationActive,
        NativeInputDispatchActive, NativeTabNavigationActive, NavigationMode,
        NestedScrollCoordinator, Offstage, Opacity, OrientationBuilder, OverflowBar,
        OverflowBarAlignment, OverflowBox, OverflowBoxFit, OverlayAnchorPlacement, OverlayEntry,
        OverlayHost, OverlayMenuPlacement, OverlayOccludedNode, OverlayPortal,
        OverlayPortalBuilder, OverscrollIndicator, OverscrollIndicatorMode, Padding, PageSnap,
        ParentElement, Placeholder, PlatformBrightness, PopScope, Positioned,
        PrimaryScrollController, PrimaryScrollControllerComponent, PrimaryScrollTarget,
        PrimaryScrollView, ReactiveBuilder, ReactiveEffect, ReactiveOutput, ReactiveProgress,
        ReactiveText, ReactiveVisible, RenderOnce, Row, SafeArea, SafeAreaInsets, ScaleTransition,
        ScrollAxis, ScrollBehaviorComponent, ScrollBehaviorResource, ScrollControllerHandle,
        ScrollControllerMembership, ScrollControllerRegistry, ScrollOverscrollGlowEdge,
        ScrollPageRequest, ScrollPageTarget, ScrollToController, ScrollToPage, ScrollView,
        ScrollbarVisibility, ScrollbarVisibilityMode, SelectionDirection, Semantics,
        SemanticsInputType, SemanticsProperties, SemanticsSortKey, SemanticsStringAttribute,
        Shortcuts, SizedBox, SizedOverflowBox, SlideTransition, Spacer, SpringDescription,
        SpringScalar, SpringSimulation, Stack, StackFit, Styled, Table, TableBorder,
        TableBorderSide, TableCell, TableCellVerticalAlignment, TableColumnWidth, TableRow,
        TableRowDecoration, TextAffinity, TextBaseline, TextDirection, TextEditCore,
        TextEditShortcutProfile, TextEditingDelta, TextGlyphHit, TextLayoutMetrics,
        TextSelectionPolicy, TimedConfig, TransformBox, TraversalEdgeBehavior, Tween,
        TweenAnimationBuilder, TwoDimensionalGridDelegate, TwoDimensionalGridView,
        TwoDimensionalHandles, TwoDimensionalScrollView, TwoDimensionalVicinity,
        TwoDimensionalViewportView, UiClipBehavior, UiDefaultTextStyle, UiDirectionality,
        UiEllipsisAdvanceCache, UiFoundationPlugin, UiIcon, UiIconRegistry, UiImage, UiImageFit,
        UiMotionConfig, UiOpacity, UiSelectableText, UiStyle, UiText, UiTextAlign,
        UiTextBaseFontSize, UiTextBaseStyle, UiTextLimits, UiTextLocale, UiTextOverflow,
        UiTextSectionState, UiTextSpan, UiTextTruncationState, UiTextWidthBasis, UnconstrainedBox,
        UnfocusDisposition, ValueNotifier, VelocitySmoother, VerticalDirection, View, ViewAnchor,
        ViewCollection, ViewInsets, VirtualGridItemSpec, VirtualGridView, VirtualListView,
        Visibility, WidgetState, WidgetStates, WidgetStatesConstraint, Wrap, WrapCrossAlignment,
        apply_ui_text_limits_system, center_icon_glyph, handle_accessibility_action_requests,
        reconcile, sync_ui_text_scaler_system, sync_ui_text_style_system,
    };
}

/// Internal marker resource ensuring [`UiFoundationPlugin`] registration is idempotent.
#[derive(bevy::ecs::resource::Resource, Debug, Default)]
struct UiFoundationRegistered;

/// Internal marker resource recording that [`UiFoundationPlugin`] registered
/// Bevy's `PopoverPlugin`.
///
/// Insert only via [`UiFoundationPlugin`]; presence selects fallback
/// routing.
///
/// [`position_overlay_portals_system`](crate::input::position_overlay_portals_system)
/// reads its presence to decide whether Bevy's popover placement owns
/// child-of-anchor portals or the foundation math fallback positions
/// them. Hand-inserting this resource (for example alongside a direct
/// `PopoverPlugin` registration) flips that routing decision without
/// the rest of the plugin's registration having run, so construction
/// is sealed behind the crate-private `new` below.
///
/// The type itself stays public only because system signatures name
/// it. Apps that skip [`UiFoundationPlugin`] (for example by calling
/// `register_interaction_primitives` directly) keep the foundation
/// path.
#[doc(hidden)]
#[derive(bevy::ecs::resource::Resource, Debug, Default)]
pub struct BevyPopoverRegistered {
    /// Seals construction to this crate: a private marker field with
    /// no payload, so external code cannot build the resource literal.
    _registered: (),
}

impl BevyPopoverRegistered {
    /// Creates the marker. Crate-private on purpose: only
    /// [`UiFoundationPlugin`] may insert it (see the type docs).
    pub(crate) const fn new() -> Self {
        Self { _registered: () }
    }
}

/// Bevy plugin registering all core `bevy_ui_foundation` resources and update systems.
///
/// Registration is idempotent: adding this plugin multiple times is safe.
///
/// Bevy's `ButtonPlugin` (the activation observers for hosts' own native
/// `Button` spawns; gesture surfaces carry their own activation observers
/// since WP-22-2) and `PointerFocusPlugin` (click-to-focus for `TabIndex`
/// surfaces, WP-27-1/F-23) are registered guarded in `build` and
/// re-checked in `finish`, so hosts do not need to remember them for
/// activation or pointer focus to work.
///
/// The [`NativeCursorIconActive`] probe (same latch) mirrors Bevy's
/// picking `CursorIconPlugin`, the canonical cursor owner the design
/// bundles register guarded: while it is on, the foundation cursor
/// writers stamp `EntityCursor` instead of writing the window. The
/// standalone `register_interaction_primitives` path gets the same
/// guarded registrations plus a finish-time probe refresh and a
/// `Startup` probe upgrade, so no foundation registration path freezes a
/// probe at seed time (WP-27-1/F-23).
///
/// The [`NativeTabNavigationActive`] probe mirrors whether the host's
/// stack registered Bevy's native tab engine (`TabNavigationPlugin` +
/// `InputDispatchPlugin`, evaluated in both phases), and the interaction
/// registrations spawn the non-modal root `TabGroup::new(0)` on the
/// primary window at `Startup` (WP-22-1/F-01), so the foundation focus
/// polling never double-steps a native tab engine nor stays dead in an
/// app whose observer cannot fire: no engine, no primary window for it to
/// attach to, or no `TabGroup` gathering a stop yet
/// ([`TabGroupGatherable`], WP-6).
///
/// The sibling [`NativeInputDispatchActive`] probe (same build/`finish`
/// latch) mirrors `InputDispatchPlugin` alone: while it is on and a
/// primary window exists, the foundation keyboard paths run as
/// `FocusedInput` observers during `PreUpdate` dispatch and their
/// `Update` polling counterparts stand down as fallback (WP-22-5/F-03).
#[derive(Debug, Default, Clone, Copy)]
pub struct UiFoundationPlugin;

/// Registers the clip-corner material plugin and shader when a renderer
/// is present in the app's plugin set.
///
/// Both registrations are guarded: the material plugin only when it is
/// not already added (`is_plugin_added`), the shader by
/// `register_clip_corner_shader`'s own per-app idempotence. It is called
/// from both `build` (renderer already present) and `finish` (renderer
/// added after this plugin), so either registration order ends up
/// complete.
fn register_clip_corner_material_if_rendering(app: &mut App) {
    if !app.is_plugin_added::<bevy::render::RenderPlugin>() {
        return;
    }
    if !app.is_plugin_added::<bevy::ui_render::prelude::UiMaterialPlugin<ClipCornerMaterial>>() {
        app.add_plugins(bevy::ui_render::prelude::UiMaterialPlugin::<
            ClipCornerMaterial,
        >::default());
    }
    // Discarding the bool is correct here: `false` means the app has no
    // `Assets<Shader>` storage (registration is per-app idempotent —
    // see `display::clip`), and `ClipCornerMaterial`'s fragment shader
    // falls back to Bevy's default shader in that case. There is no
    // logging dependency to report to, and neither outcome is an error.
    let _ = register_clip_corner_shader(app);
}

/// Form-field bridge + semantics syncs (WP-15/WP-5, WP-16, WP-23-5):
/// the bridge mirrors `FormFieldState` onto the properties, the
/// properties sync publishes the node (with
/// bounds/text-direction/selection), the exclude/block toggles own
/// the hidden flags, the merge sync reads the just-synced descendant
/// properties and merges them into roots/boundaries, the announce
/// override re-asserts, and the passthrough sync finally materialises
/// `Unknown` nodes on nodeless ancestors of semantic nodes so the
/// presented tree keeps the ECS hierarchy (SEM-01).
///
/// They are chained in that order in `PostUpdate` after
/// `UiSystems::PostLayout` (so the chain re-asserts custom roles against
/// `button_changed` in the same frame) and before Bevy's tree
/// publication (`AccessibilitySystems::Update`).
fn register_semantics_sync_systems(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (
            sync_form_field_semantics_system,
            sync_semantics_properties_system,
            sync_excluded_semantics_system,
            sync_blocked_semantics_system,
            sync_merged_semantics_system,
            sync_announce_overrides_system,
        )
            .chain()
            .after(bevy::ui::UiSystems::PostLayout)
            .before(bevy_a11y::AccessibilitySystems::Update),
    );
    // Seventh link (WP-23-5/SEM-01): the chain tuple is full, so the
    // passthrough sync registers separately, ordered after the
    // announce sync and still before tree publication.
    app.add_systems(
        PostUpdate,
        sync_semantics_passthrough_system
            .after(sync_announce_overrides_system)
            .before(bevy_a11y::AccessibilitySystems::Update),
    );
    // Scroll ownership (WP-25-9/SEM-04): the scroll accessibility sync
    // runs *after* the properties/merge rewrites above (in `PostUpdate`,
    // reading the `ScrollViewState` the `Update` sync pass settled), so
    // a properties-carrying scroll root — `ScrollView` or sliver root
    // alike — publishes its live scroll properties/actions in the same
    // frame the properties sync last rewrote its node, instead of
    // losing them until the next frame's `Update` pass. The properties
    // and merge syncs also preserve the carried scroll state across
    // their rewrites (see `preserve_scroll_state` in `a11y::sync`), so
    // the node is correct even between these two writers.
    app.add_systems(
        PostUpdate,
        sync_scroll_accessibility_system
            .after(sync_semantics_passthrough_system)
            .before(bevy_a11y::AccessibilitySystems::Update),
    );
}

/// Registers the media-query pieces kept out of the big chained
/// tuple (chain tuple arity limit, like the WP-8 grids).
///
/// It registers the [`MediaQueryData`] resource, the window-component
/// sync ordered between the resource sync ([`sync_media_query_system`],
/// in the chain) and the safe-area consumption walk, the view-wrapper
/// sync (WP-27-2) chained directly after the window components, and the
/// display-feature resolve/apply pair (WP-9) after the view sync.
///
/// That order means a `DisplayFeatureSubScreen` inside a [`View`] and a
/// wrapper's reduced-inset child media query (full source size and
/// absolute feature bounds, ADAPT-05) always derive from this frame's
/// published values.
fn register_media_query_systems(app: &mut App) {
    app.init_resource::<MediaQueryData>()
        .add_systems(
            Update,
            sync_media_query_window_components_system
                .after(sync_media_query_system)
                .before(sync_safe_area_system),
        )
        .add_systems(
            Update,
            (
                resolve_display_feature_sub_screens_system,
                apply_display_feature_sub_screens_system,
            )
                .chain()
                .after(sync_media_query_window_components_system)
                .before(sync_safe_area_system),
        )
        .add_systems(
            Update,
            sync_view_wrappers_system
                .after(sync_media_query_window_components_system)
                .before(sync_safe_area_system),
        );
}

/// Registers the fill-image intrinsic measure in `UiSystems::Content`
/// after Bevy's own image sizing, so Bevy's clear of non-`Auto`
/// measures on an image change cannot win the frame over the
/// measure [`sync_fill_image_content_size_system`] installs for
/// `UiImage::fill` nodes before layout runs.
fn register_fill_image_sizing(app: &mut App) {
    app.add_systems(
        PostUpdate,
        sync_fill_image_content_size_system
            .in_set(bevy::ui::UiSystems::Content)
            .after(bevy::ui::widget::update_image_content_size_system),
    );
}

/// Registers the runtime-sizing systems in `PostUpdate` /
/// `UiSystems::PostLayout` (WP-13/A-18), after Bevy's `text_system`
/// (the same slot [`apply_ui_text_limits_system`] uses).
///
/// These systems reconstruct Flutter's in-layout sizing from
/// [`ComputedNode`](bevy::ui::ComputedNode) measurements. Registered
/// here they run *after* the layout pass that produced those
/// measurements, so a resize is measured fresh in the frame it happens
/// and the [`Node`](bevy::ui::Node) writes they emit land in the next
/// layout pass (Taffy has no solver hook, so that one-pass lag for the
/// *writes* remains).
///
/// They used to run in `Update` against the previous frame's
/// measurements, where a pre-layout spec apply (the Md3 backend runs
/// before `UiSystems::Layout`) could overwrite a runtime-owned fill field
/// between the measurement and the next layout; the field-ownership
/// table in [`crate::layout`] now assigns each `Node` field one owner,
/// and the two phases can no longer fight within one layout pass.
///
/// Scroll syncs deliberately stay in `Update`: `ScrollPosition` must be
/// written *before* layout.
///
/// The chained order preserves the former `Update` order: overflow flip,
/// builder rebuilds, flex, stack, container-fill release, then sizing,
/// the escape-box pass, fitted boxes, intrinsic boxes and baseline
/// margin stamps, the delegate-driven `Flow`/`CustomMultiChildLayout`
/// passes, and grid tracks. Each pass keeps its reason for sitting where
/// it does:
///
/// - the escape-box pass (WP-21-2) runs after sizing so a tight parent's
///   pixel stamps price the incoming interval in the same frame;
/// - fitted boxes run after sizing so a tight `SizedBox` parent's pixel
///   stamps price the fit in the same frame (WP-14);
/// - intrinsic boxes and baseline margin stamps follow them (WP-27-1);
/// - `Flow`/`CustomMultiChildLayout` sit beside the chain after the
///   baseline pass (WP-27-2; the chain tuple is full).
///
/// [`motion::step_fractionally_sized_system`] is the one motion step
/// that runs here, immediately before [`sync_sizing_boxes_system`]: it
/// writes the animated factor as a percentage on the inner fractional
/// node, and the sizing pass supersedes that percentage with a pixel
/// extent on definite axes. Kept in `Update` it would rewrite the
/// percentage over the sizing pass's pixel value before every layout, so
/// a definite-parent animated fractional box would never lay out at its
/// pixel size.
fn register_runtime_sizing_systems(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (
            update_overflow_bars_system.in_set(bevy::ui::UiSystems::PostLayout),
            update_layout_builders_system.in_set(bevy::ui::UiSystems::PostLayout),
            update_orientation_builders_system.in_set(bevy::ui::UiSystems::PostLayout),
            update_device_orientation_builders_system.in_set(bevy::ui::UiSystems::PostLayout),
            sync_flex_runtime_system.in_set(bevy::ui::UiSystems::PostLayout),
            sync_stack_runtime_system.in_set(bevy::ui::UiSystems::PostLayout),
            release_container_fill_system.in_set(bevy::ui::UiSystems::PostLayout),
            motion::step_fractionally_sized_system.in_set(bevy::ui::UiSystems::PostLayout),
            sync_sizing_boxes_system.in_set(bevy::ui::UiSystems::PostLayout),
            // WP-21-2/C-03..C-05: after the sizing pass so a tight
            // parent's pixel stamps on an escape root are visible when
            // its incoming interval is priced.
            sync_escape_boxes_system.in_set(bevy::ui::UiSystems::PostLayout),
            sync_fitted_boxes_system.in_set(bevy::ui::UiSystems::PostLayout),
            // WP-27-1/C-L20: after the fitted pass so a tight parent's
            // pixel stamps price the intrinsic interval in the same
            // frame; the baseline margin stamps follow.
            sync_intrinsic_system.in_set(bevy::ui::UiSystems::PostLayout),
            sync_baseline_system.in_set(bevy::ui::UiSystems::PostLayout),
            sync_grid_runtime_system.in_set(bevy::ui::UiSystems::PostLayout),
            sync_table_runtime_system.in_set(bevy::ui::UiSystems::PostLayout),
            sync_wrap_runtime_system.in_set(bevy::ui::UiSystems::PostLayout),
        )
            .chain()
            .after(bevy::ui::widget::text_system),
    );
    // WP-27-2/C-L21: the delegate-driven multi-child passes sit
    // beside the full chain tuple, after the baseline pass, so a
    // tight parent's pixel stamps from the sizing pass are visible
    // when their incoming intervals are priced in the same frame.
    app.add_systems(
        PostUpdate,
        (sync_flow_system, sync_custom_multi_child_layout_system)
            .chain()
            .in_set(bevy::ui::UiSystems::PostLayout)
            .after(sync_baseline_system),
    );
    // LAYOUT-01: border/row-decoration overlay geometry follows the
    // table runtime's priced tracks (registered beside the chain,
    // whose tuple is full, ordered after the table pass).
    app.add_systems(
        PostUpdate,
        sync_table_decorations_system
            .in_set(bevy::ui::UiSystems::PostLayout)
            .after(sync_table_runtime_system),
    );
    // WP-28-1/C-L05: live `UiDirectionality` changes reach existing
    // direction-sensitive widget nodes before the runtime sizing chain
    // (so a table's reversed columns are visible to the grid/table
    // pass in the same frame).
    app.add_systems(
        PostUpdate,
        sync_layout_direction_system
            .in_set(bevy::ui::UiSystems::PostLayout)
            .before(update_overflow_bars_system),
    );
    // WP-28-1/C-L04: continuous alignment placement for stacks and
    // shifted boxes runs after the sizing chain, using this frame's
    // fresh `ComputedNode` sizes (the batch's usual one-pass write lag).
    app.add_systems(
        PostUpdate,
        sync_custom_alignment_system
            .in_set(bevy::ui::UiSystems::PostLayout)
            .after(sync_wrap_runtime_system),
    );
}

/// Ordering anchor: keeps Bevy's editable-text content-size sync
/// before the UI text measurement pass (see `register_ui_text_systems`).
const fn order_editable_text_measure_system() {}

/// Registers the `PostUpdate` text systems.
///
/// The default-style sync and the live scaler sync run in
/// `UiSystems::Prepare`, before Bevy's content/measurement phase shapes
/// text, so an ancestor-default or scaler change lands in the same
/// frame's layout without a respawn. The style sync runs first because
/// it writes the pre-scaler base size the scaler sync then scales.
///
/// `UiTextLimits` enforcement runs in `UiSystems::PostLayout`, after
/// Bevy has shaped text at its laid-out bounds; without `UiPlugin` the
/// set/labels simply exist unordered and the limits system no-ops on
/// unshaped blocks.
fn register_ui_text_systems(app: &mut App) {
    app.init_resource::<UiEllipsisAdvanceCache>();
    app.add_systems(
        PostUpdate,
        (sync_ui_text_style_system, sync_ui_text_scaler_system)
            .chain()
            .in_set(bevy::ui::UiSystems::Prepare)
            .before(bevy::ui::widget::measure_text_system),
    );
    // Bevy 0.20 marks `update_editable_text_content_size` ambiguous
    // with `measure_text_system`, yet a native editable text node
    // carries both `Text` and `EditableText`: on an ordinary field
    // (no `visible_lines`/`visible_width`) the editable-text pass
    // clears the `ContentSize` the text-measure pass set. Serialise
    // them so the text measure always runs last in `Content`.
    app.add_systems(
        PostUpdate,
        order_editable_text_measure_system
            .in_set(bevy::ui::UiSystems::Content)
            .after(bevy::ui::widget::update_editable_text_content_size)
            .before(bevy::ui::widget::measure_text_system),
    );
    // Preserve Bevy's `visible_lines`/`visible_width` custom measure after
    // the text-measure pass: `measure_text_system` writes a `Text` measure
    // for every `Text` node and would otherwise overwrite the editable
    // visible-size bounds on a shared `Text` + `EditableText` entity.
    app.add_systems(
        PostUpdate,
        editable_content_size::restore_visible_editable_content_size_system
            .in_set(bevy::ui::UiSystems::Content)
            .after(bevy::ui::widget::measure_text_system),
    )
    .add_systems(
        PostUpdate,
        apply_ui_text_limits_system
            .in_set(bevy::ui::UiSystems::PostLayout)
            .after(bevy::ui::widget::text_system),
    )
    // Before the layout passes, which read the glyph positions.
    .add_systems(
        PostUpdate,
        display::align_unwrapped_text_system
            .in_set(bevy::ui::UiSystems::PostLayout)
            .after(bevy::ui::widget::text_system)
            .after(bevy::ui::widget::update_editable_text_layout)
            .before(update_overflow_bars_system),
    )
    // Proportional-leading baseline shift for marked texts (issue
    // #345), in the same post-layout slot: after Bevy wrote the
    // finished layout, before every pass that reads glyph/run
    // positions (baseline stamps, overflow bars, caret painting).
    .add_systems(
        PostUpdate,
        display::apply_proportional_leading_system
            .in_set(bevy::ui::UiSystems::PostLayout)
            .after(bevy::ui::widget::text_system)
            .after(bevy::ui::widget::update_editable_text_layout)
            .before(sync_baseline_system)
            .before(update_overflow_bars_system),
    )
    // WP-11/M01+M02: selectable-text paint + handle/caret/toolbar
    // positioning in `Update` (one layout frame of lag, like the
    // portal positioning pass); the paint rewrite owns the text
    // sections, so it never runs against the limits system above.
    .add_systems(
        Update,
        (
            sync_selectable_text_paint_system,
            sync_selectable_text_position_system,
        )
            .chain(),
    );
}

/// Registers scroll-related observers, message stores, and resources.
fn register_scroll_resources(app: &mut App) {
    // WP-7 scroll-side a11y bridge: `ScrollIntoView` semantics
    // events become `EnsureVisible` requests (the dispatch table
    // in `crate::a11y` is untouched).
    app.add_observer(scroll::semantics_scroll_into_view_observer);
    // Tap-slop cancellation (#386): global pointer observers acting
    // only on entities carrying `TapSlopGuard` (see `input::tap_slop`).
    app.add_observer(input::tap_slop::on_tap_slop_pointer_press);
    app.add_observer(input::tap_slop::on_tap_slop_pointer_drag);
    app.add_observer(input::tap_slop::on_tap_slop_pointer_release);
    app.add_observer(input::tap_slop::on_tap_slop_pointer_cancel);
    app.add_observer(input::tap_slop::on_tap_slop_pointer_drag_end);
    // Scroll programmatic control + lifecycle notifications (WP-6):
    // `sync_scroll_views_system` writes/consumes these messages and
    // reads the restoration store when they exist.
    if !app
        .world()
        .contains_resource::<bevy::ecs::message::Messages<ScrollTo>>()
    {
        app.add_message::<ScrollTo>();
    }
    if !app
        .world()
        .contains_resource::<bevy::ecs::message::Messages<ScrollNotification>>()
    {
        app.add_message::<ScrollNotification>();
    }
    // Status-bar-tap scroll-to-top (WP-16/C58/F8): `scroll_to_top_system`
    // consumes these ahead of the sync pass; design-crate observers
    // (e.g. the Cupertino page scaffold) write them.
    if !app
        .world()
        .contains_resource::<bevy::ecs::message::Messages<ScrollToTop>>()
    {
        app.add_message::<ScrollToTop>();
    }
    // Multi-view controller fan-out + page API (SCROLL-08/12/WP-4):
    // `scroll_to_controller_system`/`scroll_to_page_system` consume
    // these ahead of the sync pass; the registry reconciles
    // `ScrollControllerMembership` markers every frame, and the
    // primary resource stays empty until a host points it at a
    // controller id or entity (the WP-5 keyboard fallback consumer).
    if !app
        .world()
        .contains_resource::<bevy::ecs::message::Messages<ScrollToController>>()
    {
        app.add_message::<ScrollToController>();
    }
    if !app
        .world()
        .contains_resource::<bevy::ecs::message::Messages<ScrollToPage>>()
    {
        app.add_message::<ScrollToPage>();
    }
    app.init_resource::<ScrollControllerRegistry>();
    app.init_resource::<PrimaryScrollController>();
    app.init_resource::<ScrollRestorationStore>();
    // App-wide inherited scroll behavior (WP-2/SCROLL-02): hosts
    // replace this default by inserting their own
    // `ScrollBehaviorResource` before or after adding this plugin
    // (`init_resource` never overwrites an existing value).
    app.init_resource::<ScrollBehaviorResource>();
}

impl Plugin for UiFoundationPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    #[allow(
        clippy::too_many_lines,
        reason = "plugin registration composes scroll, input, a11y and runtime sizing chains in one ordered setup pass"
    )]
    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<UiFoundationRegistered>() {
            return;
        }
        app.init_resource::<UiScale>();
        // ARCH-01: the stock `ScrollAreaPlugin`/`ScrollbarPlugin` stay
        // registered for host-built roots that use Bevy's native widgets,
        // but foundation roots deliberately never carry the stock
        // `ScrollArea` (its phase-blind wheel observer would double-consume
        // input). `sync_scroll_views_system` guards the adopt path against
        // a root that does carry it, so the double-consumer trap degrades
        // to single-writer foundation scrolling instead of killed coasts.
        if !app.is_plugin_added::<ScrollAreaPlugin>() {
            app.add_plugins(ScrollAreaPlugin);
        }
        if !app.is_plugin_added::<ScrollbarPlugin>() {
            app.add_plugins(ScrollbarPlugin);
        }
        if !app.is_plugin_added::<PopoverPlugin>() {
            app.add_plugins(PopoverPlugin);
        }
        input::register_button_plugin_if_missing(app);
        // Pointer focus (WP-27-1/F-23): guarded, like `ButtonPlugin`
        // above — foundation is the layer every host builds on, so
        // click-to-focus for `TabIndex` surfaces (natively adopted
        // form fields carry `TabIndex(-1)`) must work in a bare
        // foundation app, not only inside the design bundles.
        input::register_pointer_focus_plugin_if_missing(app);
        refresh_native_probes(app);
        app.insert_resource(BevyPopoverRegistered::new());
        // Accessibility action requests: the message store is usually
        // already registered by winit's `AccessKitPlugin` (part of
        // `DefaultPlugins`); `add_message` on an existing store would
        // replace it and drop queued requests, so only register when
        // absent. `InputFocus` is initialized so the a11y focus path
        // works in headless apps that never added Bevy's
        // `InputFocusPlugin` (`init_resource` is a no-op when present).
        if !app
            .world()
            .contains_resource::<bevy::ecs::message::Messages<bevy::a11y::ActionRequest>>()
        {
            app.add_message::<bevy::a11y::ActionRequest>();
        }
        app.init_resource::<bevy::input_focus::InputFocus>();
        // `InputFocusVisible` is the resource the guarded
        // `PointerFocusPlugin` observers resolve on every press
        // (WP-27-1/F-23); init it alongside so a headless host without
        // `InputFocusPlugin` cannot panic on a press. No-op when the
        // input-focus plugin already provided it.
        app.init_resource::<bevy::input_focus::InputFocusVisible>();
        // Accessibility gating (WP-15 step 5): initialising
        // `AccessibilityRequested` here (like MD3/Cupertino do via
        // `AccessibilityPlugin`) lets the semantics sync systems pause
        // in windowed apps until assistive technology requests the
        // tree; `init_resource` is a no-op when winit or a design
        // crate already provided it. Headless hosts keep syncing
        // unconditionally (see `accessibility_sync_enabled`).
        app.init_resource::<bevy_a11y::AccessibilityRequested>();
        register_scroll_resources(app);
        register_semantics_sync_systems(app);
        register_clip_corner_material_if_rendering(app);
        app.init_resource::<UiFoundationRegistered>()
            .init_resource::<SafeAreaInsets>()
            .init_resource::<ViewPaddingInsets>()
            .init_resource::<ViewInsets>()
            .init_resource::<UiIconRegistry>()
            .init_resource::<FocusScopeState>()
            .init_resource::<UiMotionConfig>()
            .register_interaction_primitives()
            .add_systems(
                Update,
                (
                    // Hero flight requests (WP-13): spawn/divert queued
                    // registry flights before the motion step chain so a
                    // fresh shuttle is stepped in the same frame.
                    motion::process_hero_flight_requests_system,
                    // Consolidated media query (WP-6) before the safe-area walk (same WP-1 insets, same frame).
                    sync_media_query_system,
                    sync_safe_area_system,
                    handle_accessibility_action_requests,
                    // The semantics property/merge syncs run in
                    // PostUpdate after `UiSystems::PostLayout`
                    // (registered below, WP-5/A-08): as the last
                    // writer they win against Bevy's `button_changed`
                    // projection in the same frame.
                    // The runtime flex/stack/sizing/grid systems, the
                    // overflow-bar flip, the layout builders, and the
                    // container-fill release run in
                    // `UiSystems::PostLayout` (WP-13, registered below
                    // via `register_runtime_sizing_systems`): measuring
                    // this frame's fresh `ComputedNode`s there lets
                    // their writes land in the very next layout pass.
                    sync_ui_icons_system,
                    // Motion step systems: one per primitive domain,
                    // chained in the former single-system loop order
                    // (boxes, opacities, visibilities, cross-fades, sizes,
                    // transforms, tweens, tween colours, heroes, switchers,
                    // paddings, positioneds, physical, text styles,
                    // fade-in images, controllers, transitions) so frame
                    // semantics and `AnimatedPrimitiveCompleted` order
                    // are unchanged. The fractionally-sized step is the
                    // exception: it runs in `UiSystems::PostLayout`
                    // immediately before the sizing pass (WP-13, see
                    // `register_runtime_sizing_systems`).
                    (
                        motion::step_boxes_system,
                        motion::step_opacities_system,
                        motion::step_visibilities_system,
                        motion::step_cross_fades_system,
                        motion::step_sizes_system,
                        motion::step_transforms_system,
                        motion::step_tweens_system,
                        motion::step_tween_colors_system,
                        motion::step_heroes_system,
                        motion::step_hero_flights_system,
                        motion::step_switchers_system,
                        motion::step_paddings_system,
                        motion::step_positioneds_system,
                        motion::step_physical_system,
                        motion::step_text_styles_system,
                        motion::step_fade_images_system,
                        motion::step_controllers_system,
                        motion::step_transitions_system,
                    )
                        .chain(),
                    // In `OpacityPropagationSet` so design-system plugins can
                    // order their theme-colour syncs before propagation (see
                    // the set's docs); the chain position is unchanged.
                    propagate_opacity_system.in_set(OpacityPropagationSet),
                    sync_clip_corner_materials_system,
                    // Inherited scroll behavior (WP-2/WP-24-8): merges
                    // the nearest `ScrollBehaviorComponent` ancestor
                    // (else the `ScrollBehaviorResource`) into
                    // builder-spawned roots live, before the wheel/sync
                    // passes read their `ScrollConfig` this frame.
                    apply_inherited_scroll_behavior_system,
                    handle_mouse_wheel_scroll_system,
                    // Controller registry reconciliation + multi-view
                    // fan-out (SCROLL-08/12/WP-4): membership markers
                    // land in the registry, then `ScrollToController`/
                    // `ScrollToPage` requests resolve against live
                    // states — all before the sync pass below reads
                    // them this frame.
                    sync_scroll_controller_registry_system,
                    scroll_to_controller_system,
                    scroll_to_page_system,
                    scroll_to_top_system,
                    // Coordinator ballistics (WP-10/SCROLL-07): residual
                    // inner velocity at its boundary crosses to the
                    // outer header before the sync pass steps any
                    // simulation, so the fling coasts on this frame.
                    sync_nested_ballistic_system,
                    sync_scroll_views_system,
                    // Collapse links (md-nav WP-11): advance from the
                    // offset the scroll sync just settled this frame.
                    sync_collapse_links_system,
                    sync_virtual_lists_system,
                    position_virtual_list_items_system,
                    // `handle_overlay_escape_system`,
                    // `sync_overlay_portals_system`, and
                    // `handle_focus_traversal_system` are registered by
                    // `register_interaction_primitives` above (with
                    // position-before-sync ordering edges); adding them
                    // here too would run escape/traversal twice.
                )
                    .chain(),
            )
            // WP-8 grids: separate registration (chain tuple arity limit).
            .add_systems(Update, (sync_virtual_grid_system, position_virtual_grid_items_system).chain().after(sync_scroll_views_system))
            // WP-7 scroll keyboard/ensure-visible (scroll-side only).
            // The scroll accessibility sync lives in `PostUpdate` after
            // the semantics chain (WP-25-9/SEM-04, see
            // `register_semantics_sync_systems`).
            .add_systems(Update, (ensure_visible_system, keyboard_scroll_system).chain().after(sync_scroll_views_system))
            // WP-9 two-dimensional handles: separate registration
            // (chain tuple arity limit, like the grids above).
            .add_systems(Update, sync_two_dimensional_handles_system.after(sync_scroll_views_system))
            // SCROLL-01: true 2D viewport lazy materialization and
            // child paint placements follow the shared scroll state.
            .add_systems(
                Update,
                (
                    sync_two_dimensional_viewport_system,
                    position_two_dimensional_children_system,
                )
                    .chain()
                    .after(sync_scroll_views_system),
            )
            // WP-24-9 overscroll glow paint: consumes the emissions
            // the sync pass recorded this frame (separate registration
            // like the grids above).
            .add_systems(Update, sync_overscroll_indicators_system.after(sync_scroll_views_system))
            // WP-24-12 sliver viewport: lays out the sequence from
            // the settled scroll state, then positions containers
            // and items (separate registration like the grids).
            .add_systems(
                Update,
                (
                    sync_sliver_viewport_system,
                    position_sliver_sections_system,
                    position_sliver_items_system,
                )
                    .chain()
                    .after(sync_scroll_views_system),
            );
        register_media_query_systems(app);
        register_ui_text_systems(app);
        register_fill_image_sizing(app);
        register_runtime_sizing_systems(app);
    }

    /// Re-evaluates the renderer-presence and tab-engine decisions
    /// against the final plugin set.
    ///
    /// `build` runs when this plugin is added, which is too early to
    /// know whether the host will still add `DefaultPlugins` (and thus
    /// `RenderPlugin`) afterwards — registering only there permanently
    /// left such hosts without the clip-corner material. `finish` runs
    /// after every plugin is built, so a renderer added after this
    /// plugin still gets the material and shader; the guards in
    /// `register_clip_corner_material_if_rendering` keep the step
    /// idempotent when `build` already registered them. The same
    /// re-evaluation refreshes [`NativeTabNavigationActive`] (WP-6):
    /// a native tab engine registered after this plugin (e.g. by the
    /// Cupertino bundle) must still turn the foundation polling
    /// traversal off before the first frame.
    fn finish(&self, app: &mut App) {
        input::register_button_plugin_if_missing(app);
        input::register_pointer_focus_plugin_if_missing(app);
        refresh_native_probes(app);
        register_clip_corner_material_if_rendering(app);
    }
}

/// Re-evaluates every native-engine probe against the app's current
/// plugin set.
///
/// The probes cover tab navigation (WP-6/A-10, both halves of the
/// engine), input dispatch (WP-22-5/F-03), directional navigation
/// (WP-22-9/F-08), the cursor-icon plugin (WP-27-1/F-27 — the canonical
/// cursor owner the design bundles register guarded), and native text
/// input (WP-5/T17 — while Bevy's `TextInputPlugin` pipeline is live the
/// headless IME drain stands down so no commit applies twice).
///
/// It is called from `build` (hosts that added the native plugins
/// first) and again from `finish` (hosts and design bundles that add
/// them afterwards), so registration order does not matter.
fn refresh_native_probes(app: &mut App) {
    input::refresh_native_tab_navigation_active(app);
    input::refresh_native_input_dispatch_active(app);
    input::refresh_native_directional_navigation_active(app);
    refresh_native_cursor_icon_active(app);
    refresh_native_text_input_active(app);
}

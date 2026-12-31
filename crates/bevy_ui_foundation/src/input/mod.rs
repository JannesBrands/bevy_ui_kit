//! Interaction, keyboard focus, form state, and top-layer overlay portals.
//!
//! This module provides the headless behavior layer that sits on top of the
//! fluent builders in [`crate::core`]:
//!
//! * [`GestureDetector`] / [`InkWell`] spawn no native
//!   `bevy_ui_widgets::Button` (WP-22-2/F-02): the surface's own
//!   observers maintain the `Pressed` marker and emit `Activate` for a
//!   primary click / focused Enter or Space without ever stopping
//!   propagation, so nested surfaces all arm and the gesture arena
//!   alone resolves the winner. Register [`GestureActivated`]
//!   observers on the spawned entity to react to taps. [`InkWell`]
//!   additionally defaults to a 48 dp touch target and tracks
//!   hover/pressed state in [`InkWellInteraction`].
//! * Both gesture surfaces mirror Flutter's `GestureDetector` callback set:
//!   tap down / up / cancel, secondary (right) tap, double tap, long press,
//!   generic drag / pan / horizontal / vertical drag (down/start/update/
//!   end/cancel; directional families are axis-filtered and a drag-family
//!   recognizer still in its `possible` state answers a terminal pointer
//!   event with cancel, an accepted one with end — Flutter's
//!   `didStopTrackingLastPointer`, `gestures/monodrag.dart:759-764`), and
//!   multi-pointer scale.
//!   Drag/pan/scale recognizers exist only when a matching callback is
//!   registered, like Flutter. Timing and slop live in [`GestureConfig`]
//!   (resolved per pointer kind by [`compute_slops`]) and are advanced by
//!   [`update_gesture_state_system`]. [`HitTestBehavior`] mirrors Flutter's
//!   `HitTestBehavior` (`deferToChild` / `opaque` / `translucent`).
//! * [`GestureArenaState`] arbitrates the recognizer families (and nested
//!   surfaces) per pointer — one winner per pointer, like Flutter's
//!   gesture arena (`gestures/arena.dart`): explicit accepts (drag/pan/
//!   scale slop, long-press deadline) resolve immediately and stop the
//!   winning event's propagation, taps win by sweep at pointer-up, and a
//!   double-tap hold delays the sweep. Surfaces opt into eager or team
//!   resolution with [`ArenaMode`] via `arena_mode(..)`; secondary and
//!   tertiary taps compete as button-keyed tap members (WP-27-1), and
//!   passive (callback-less) event observers stay ungated.
//! * [`MouseRegion`] mirrors Flutter's `MouseRegion` with `on_enter` /
//!   `on_exit` / `on_hover` callbacks plus a [`MouseCursor`] request.
//! * [`Dismissible`] mirrors Flutter's swipe-to-dismiss list row: drag tracking,
//!   per-direction dismiss thresholds (exact lookup, strict `>`), fling
//!   dismissal from the tracker release velocity, leave-behind
//!   `background` / `secondary_background` slots shown per drag direction,
//!   `confirm_dismiss` consulted after the move animation completes
//!   (including deferred confirmation), update details, `on_resize`,
//!   movement and axis-aware resize animation, and the
//!   [`DismissibleDismissed`] / [`DismissRequested`] events — the host
//!   removes the row on completion (no self-hiding).
//! * [`ShortcutMap`] / [`Actions`] / [`ActionListener`] mirror Flutter's
//!   `Shortcuts` / `Actions` / `ActionListener` widgets: key chords map to intent
//!   IDs, an [`ActionOverrides`] map (deprecated name `ActionDispatcher`) can
//!   override handlers per subtree, and [`handle_shortcuts_system`] dispatches
//!   them along the focused entity's `ChildOf` chain only — no focused
//!   entity, no dispatch (WP-10/FOK-03; the former global fallback is
//!   gone). Handlers and shortcuts run as one interleaved walk per
//!   event (WP-23-3/FOK-03): at each chain entity the
//!   [`FocusKeyHandler`] runs before that entity's shortcut step —
//!   `Handled`/`SkipRemainingHandlers` stop the walk (suppressing
//!   shortcuts, traversal, and overlay escape for the key),
//!   `Ignored` continues upward, and ancestor
//!   [`ActionOverrides`] answer descendant-established intents
//!   override-first (WP-23-3/FOK-06). WP-22-5/F-03: while Bevy's
//!   native `FocusedInput` dispatch is registered (the
//!   [`NativeInputDispatchActive`] probe, latched like the tab probe)
//!   and a primary window exists, all paths instead run as
//!   `On<FocusedInput<KeyboardInput>>` observers on the dispatch
//!   bubble itself (the interleaved walk stepped per bubble step,
//!   traversal as the terminal step, escape at the window step —
//!   see `focus_dispatch`), and the polling systems stand down as
//!   the no-dispatch fallback; native widgets that consume a key on
//!   the bubble then pre-empt the foundation chain, as in Flutter.
//!   Shortcut activators match physical chords, logical keys,
//!   produced characters, and exact logical-key sets
//!   (WP-23-3/FOK-05).
//! * [`FocusScopeState`] tracks a deterministic focus order for Tab /
//!   Shift-Tab traversal across text fields and other focusable widgets,
//!   including `skip_traversal` entries and Flutter's
//!   [`TraversalEdgeBehavior`]. [`FocusSurface`] binds such an ID to an
//!   entity (spawn registers and derives a Bevy `TabIndex`, despawn
//!   unregisters, `autofocus` applies on first sync, per enclosing
//!   scope), [`FocusEntityMap`] holds the ID ↔ entity pairs, focus
//!   mirrors bidirectionally between the scope and `InputFocus`
//!   (FOK-01; sequential/directional edge behaviors are split per
//!   FOK-02), and while Bevy's native tab engine is registered the
//!   scope's effective traversal order is published onto bound surfaces
//!   as distinct `TabIndex` ranks (non-traversable: `-1`; explicit
//!   builder indices exempt — WP-21-1/FOK-01), and bound entities'
//!   rects feed reading-order and
//!   directional (`focus_in_direction`) traversal. Bevy's
//!   `TabNavigation` is the one tab engine whenever it can actually
//!   fire — engine plugins registered (the
//!   [`NativeTabNavigationActive`] probe, latched by
//!   [`crate::UiFoundationPlugin`] in `build`/`finish`) and a primary
//!   window present for its observer *and* the engine gathering from
//!   the current focus ([`TabGroupGatherable::is_gatherable_for`];
//!   the foundation registrations spawn the non-modal root group on
//!   the primary window and materialize it on parentless UI roots,
//!   WP-22-1/F-01 + WP-25-3/F-38) — and the scope becomes its
//!   mirror then; in every other shape (no engine, no dispatch, no
//!   window, or no group gathering this focus yet) the polling
//!   traversal steps instead (WP-6/A-10, WP-25-3/FOK-18 — a primary
//!   window alone never decides this).
//! * Arrow-key (directional) navigation runs through one foundation
//!   pass (WP-22-9/F-08, `focus_directional`): upstream's
//!   `auto_generate_navigation_edges` feeds the
//!   `DirectionalNavigationMap` from `AutoDirectionalNavigation`
//!   entities while the [`NativeDirectionalNavigationActive`] probe
//!   is on (manual edges preserved, generated edges rebuilt on
//!   geometry changes), and arrow presses delegate to Bevy's
//!   `AutoDirectionalNavigator` first and to the scope's geometric
//!   `focus_in_direction` for bound surfaces — recorded in the shared
//!   [`FocusKeyFrameState`] so design-crate passes never step the
//!   same press twice.
//! * [`FormFieldState`] and [`FormGroupState`] hold UTF-8-safe text editing
//!   state and grouped validation results, including Flutter's
//!   [`AutovalidateMode`] and `force_error` parity. [`TextSelectionPolicy`]
//!   is the one flag-level copy/cut/paste/select gate every crate asks
//!   instead of re-deriving Flutter's `ToolbarOptions` matrix, and the
//!   per-field [`FormFieldState::revision`] counter is the ECS-native
//!   stand-in for Flutter's `Form.onChanged` callback.
//! * [`handle_form_field_keyboard_system`] is the headless keyboard
//!   drain for bare [`FormFieldState`] fields (WP-26-3/TXT-10): the
//!   one profile-driven editing pass over the field's persistent
//!   core, gated off (drain-only) while Bevy's native
//!   `TextInputPlugin` owns `IME`/keys and inert for entities
//!   without a [`FormFieldState`] — and
//!   [`validate_form_fields_on_blur_system`] applies the
//!   `OnUnfocus` blur contract (plus an assertive announcement of a
//!   resulting error, TXT-09) on `InputFocus` transitions, so a
//!   bare field validates on blur with no manual call.
//! * [`drain_ime_messages_system`] is the headless `IME` drain (WP-5):
//!   it applies Bevy `Ime` preedits/commits to the focused
//!   [`FormFieldState`]'s core and synthesises [`TextEditingDelta`]s,
//!   standing down entirely when Bevy's native `TextInputPlugin`
//!   owns `IME` ([`NativeTextInputActive`]).
//! * [`adopt_native_text_inputs_system`] /
//!   [`push_native_text_inputs_system`] /
//!   [`project_native_text_edits_system`] are that native path
//!   (WP-20-1/A-01): while the probe is latched, every [`FormFieldState`]
//!   carries the same-entity `(TextInput, EditableText)` mirror, with
//!   programmatic writes pushed in `Update` and applied native edits
//!   pulled in `PostUpdate` after `EditableTextSystems` — one preedit
//!   model (outside the value), `TextEditCore` only as the headless
//!   adapter behind the probe.
//! * [`OverlayHost`] and [`OverlayPortal`] mount menus, tooltips, and popovers
//!   in a full-viewport top layer (WP-12: the host carries the ordered
//!   [`OverlayEntry`] list — `insert_entry` / `remove_entry` /
//!   `bring_to_front` — mirrored into its `Children` Z-order by
//!   [`sync_overlay_host_entries_system`], and a portal can mount its
//!   content in a separate overlay child whose state `maintain_state`
//!   discards on hide). Open portals dismiss on `Escape` (only the
//!   topmost candidate in the focused entity's ancestor chain; with no
//!   focus at all, the headless fallback closes only the topmost open
//!   portal — by `OverlayHost` entry order, then last-opened order,
//!   PORT-01 — instead of every open portal) and on scrim
//!   clicks by default. [`PopScope`] lets a modal veto those dismissals,
//!   [`OverlayAnchorPlacement`] positions a portal relative to an anchor
//!   entity (Bevy `Popover` delegation re-attaches once an overhang
//!   clears), and [`LeaderLink`] / [`FollowerLink`] follow arbitrary
//!   fractional anchor pairs ([`sync_layer_links_system`]).
//!
//! [`AppInteractionUiExt::register_interaction_primitives`] registers the
//! gesture, dismissible, and anchor-positioning runtime — including
//! [`sync_overlay_portals_system`], [`handle_overlay_escape_system`] (ordered
//! before the sync pass, with [`position_overlay_portals_system`]), and
//! [`handle_focus_traversal_system`] — in `Update`.
//! [`crate::UiFoundationPlugin`] calls it too. The registration
//! registers Bevy's `ButtonPlugin` guarded itself (WP-22-8/F-04) for
//! hosts' own native `Button` spawns; `UiFoundationPlugin` re-checks
//! in `build` and again in `finish` (gesture surfaces carry their own
//! activation observers since WP-22-2 and need no plugin for theirs).

mod autofill;
mod dismiss;
mod dismiss_runtime;
mod feedback;
mod focus;
mod focus_directional;
mod focus_dispatch;
mod focus_keys;
mod focus_navigation;
mod focus_surface;
mod focus_tree;
mod form_keyboard;
mod form_policy;
mod form_validation;
mod forms;
mod forms_visual;
mod gesture_arena;
mod gesture_core;
mod gesture_drag;
mod gesture_pending;
mod gesture_surface;
mod gesture_types;
mod gesture_velocity;
mod layer_link;
mod mouse_region;
pub mod native_text;
mod overlay_anchor;
mod pointer_space;
mod portal;
mod register;
mod scale_gesture;
mod shortcut_activators;
mod shortcuts;
mod shortcuts_dispatch;
pub mod soft_keyboard;
pub mod tap_slop;
mod text_ime;
mod touch_hover;
mod widgets;

pub use autofill::{
    AutofillGroup, AutofillHint, AutofillHints, AutofillSecret, AutofillSystems,
    sync_autofill_secret,
};
pub use dismiss::{
    ConfirmDismissFn, ConfirmDismissRequested, DISMISS_FLING_VELOCITY_SCALE,
    DISMISS_MIN_FLING_VELOCITY, DISMISS_MIN_FLING_VELOCITY_DELTA, DISMISS_THRESHOLD,
    DeferredConfirmDismissFn, DismissDirection, DismissFlingKind, DismissHandler, DismissRequested,
    DismissUpdateDetails, DismissUpdateFn, Dismissible, DismissibleBackground,
    DismissibleCallbacks, DismissibleContent, DismissibleDismissed, DismissiblePhase,
    DismissibleSecondaryBackground, DismissibleState, DragStartBehavior,
};
pub use dismiss_runtime::{
    dismissible_resize_height_factor, on_dismissible_cancel, on_dismissible_drag,
    on_dismissible_drag_end, on_dismissible_drag_start, step_dismissibles_system,
    sync_dismissible_slots_system,
};
pub use feedback::FeedbackRequested;
pub use focus::{
    FocusDirection, FocusOrderKey, FocusScopeState, TraversalEdgeBehavior, TraversalPolicy,
    UnfocusDisposition,
};
pub use focus_directional::{
    handle_focus_directional_system, sync_directional_navigation_map_system,
};
pub use focus_dispatch::WindowTabCorrection;
pub use focus_keys::{
    EarlyKeyEventHandlers, EarlyKeyHandlers, FocusKeyFrameState, FocusKeyHandler,
    FocusKeyHandlerFn, GlobalKeyEventHandlerFn, InterleavedKeyDispatchRegistered,
    KeyDispatchSuspended, KeyEventResult, LateKeyEventHandlers, LateKeyHandlers,
    combine_key_event_results, handle_focus_keys_system,
};
pub use focus_navigation::{
    NativeDirectionalNavigationActive, NativeInputDispatchActive, NativeTabNavigationActive,
    TabGroupGatherable, step_tab_focus, sync_focus_tab_indices_system,
};
pub(crate) use focus_navigation::{
    refresh_native_directional_navigation_active, refresh_native_input_dispatch_active,
    refresh_native_tab_navigation_active,
};
pub(crate) use focus_surface::focus_both;
pub use focus_surface::{
    FocusEntityMap, FocusSurface, FocusSurfaceState, mirror_input_focus_system,
    sync_focus_rects_system, sync_focus_surfaces_system,
};
pub use focus_tree::{
    handle_focus_traversal_system, sync_focus_excluded_system, sync_focus_tree_links_system,
};
pub use form_keyboard::{handle_form_field_keyboard_system, validate_form_fields_on_blur_system};
pub use form_policy::{TextSelectionPolicy, selection_policy};
pub use form_validation::{
    sync_form_field_validation_announcements_system,
    sync_form_group_validation_announcements_system,
};
pub use forms::{AutovalidateMode, FormFieldState, FormGroupState};
pub(crate) use gesture_arena::CompetingEventKeys;
pub use gesture_arena::{
    ArenaMode, GestureArenaKind, GestureArenaMember, GestureArenaState,
    update_gesture_arenas_system,
};
pub use gesture_core::{
    DragDownDetails, DragDownHandler, DragEndDetails, DragEndHandler, DragStartDetails,
    DragStartHandler, DragUpdateDetails, DragUpdateHandler, GestureActivated, GestureCallbacks,
    GestureConfig, GestureDetectorMarker, GestureDoubleTapped, GestureDragCancelled,
    GestureDragDown, GestureDragEnded, GestureDragStarted, GestureDragUpdated,
    GestureHorizontalDragCancelled, GestureHorizontalDragDown, GestureHorizontalDragEnded,
    GestureHorizontalDragStarted, GestureHorizontalDragUpdated, GestureLongPressMove,
    GestureLongPressUp, GestureLongPressed, GesturePanCancelled, GesturePanDown, GesturePanEnded,
    GesturePanStarted, GesturePanUpdated, GesturePointerKind, GestureScaleEnded,
    GestureScaleStarted, GestureScaleUpdated, GestureSecondaryTapCancelled,
    GestureSecondaryTapDown, GestureSecondaryTapUp, GestureSecondaryTapped, GestureSlops,
    GestureState, GestureTapCancelled, GestureTapDown, GestureTapUp, GestureTertiaryTapCancelled,
    GestureTertiaryTapDown, GestureTertiaryTapUp, GestureTertiaryTapped,
    GestureVerticalDragCancelled, GestureVerticalDragDown, GestureVerticalDragEnded,
    GestureVerticalDragStarted, GestureVerticalDragUpdated, HitTestBehavior, HoverHandler,
    InkWellMarker, K_DOUBLE_TAP_MIN_TIME_MS, K_DOUBLE_TAP_SLOP, K_DOUBLE_TAP_TIMEOUT_MS,
    K_LONG_PRESS_TIMEOUT_MS, K_PAN_SLOP, K_PRECISE_POINTER_HIT_SLOP, K_PRECISE_POINTER_PAN_SLOP,
    K_PRECISE_POINTER_SCALE_SLOP, K_PRESS_TIMEOUT_MS, K_SCALE_SLOP, K_TOUCH_SLOP,
    LongPressMoveDetails, LongPressMoveHandler, LongPressUpDetails, LongPressUpHandler,
    MIN_TOUCH_TARGET_DP, MouseCursor, ScaleEndDetails, ScaleEndHandler, ScaleStartDetails,
    ScaleStartHandler, ScaleUpdateDetails, ScaleUpdateHandler, TapHandler, VelocityTrackerKind,
    compute_slops, update_gesture_state_system,
};
pub use gesture_drag::{DragFamilyLifecycle, DragGestureState};
pub use gesture_pending::ButtonPressState;
pub use layer_link::{
    FollowerLink, LeaderLink, layer_link_position, layer_link_position_flipped,
    sync_layer_links_system,
};
pub use mouse_region::{
    MouseRegion, MouseRegionCallbacks, MouseRegionEntered, MouseRegionExited, MouseRegionHovered,
    MouseRegionState, NativeCursorIconActive, refresh_native_cursor_icon_active,
    sync_mouse_region_cursor_system,
};
pub use native_text::{
    FormFieldNativeTextInput, FormFieldNativeTextInputDelegated, adopt_native_text_inputs_system,
    form_field_native_mirror, grapheme_boundaries, grapheme_index_of_byte, mask_obscured_compose,
    native_editable_text, native_preedit, native_push_deferred, native_selection_key,
    obscured_value_after_pull, project_native_text_edits_system, proportional_glyph_ordinal,
    push_native_text_inputs_system, record_synced_value, seed_editor_letter_tracking,
    sync_text_read_write_mode,
};
pub use overlay_anchor::{
    AnchorAlign, AnchorSide, DEFAULT_MENU_ATTACHMENT_OFFSET_DP, DEFAULT_MENU_OVERLAY_PADDING_DP,
    DEFAULT_OVERLAY_FLIP_MARGIN, OVERLAY_HOST_Z_INDEX, OverlayAnchorPlacement, OverlayHost,
    anchored_menu_position, anchored_position, anchored_position_at, anchored_position_flipped,
    anchored_position_in_viewport,
};
pub use pointer_space::{PointerSpace, pointer_to_physical};
pub use portal::{
    OverlayChildBuilder, OverlayEntry, OverlayFlipToFit, OverlayMenuPlacement, OverlayOccludedNode,
    OverlayOpenPosition, OverlayPortal, OverlayPortalBuilder, OverlayPortalController,
    OverlayRootViewport, PopInvoked, PopRequested, PopResult, PopScope, PortalOverlayChild,
    handle_overlay_escape_system, position_overlay_portals_system, request_pop,
    request_pop_with_result, sync_overlay_host_entries_system, sync_overlay_portals_system,
};
pub use register::AppInteractionUiExt;
pub(crate) use register::{
    register_button_plugin_if_missing, register_pointer_focus_plugin_if_missing,
};
pub use scale_gesture::ScaleGestureState;
pub use shortcut_activators::{
    CharacterChord, LogicalKeyChord, LogicalKeySetChord, ShortcutActivator,
};
pub use shortcuts::{
    ActionDispatcher, ActionHandler, ActionInvoked, ActionListener, ActionOverrides,
    ActionPredicate, Actions, DISMISS_INTENT, FocusId, InvokeOutcome, KeyChord, Modifiers,
    PAGE_DOWN_INTENT, PAGE_UP_INTENT, ShortcutMap, Shortcuts, TextEditShortcutProfile,
    handle_shortcuts_system,
};
pub use shortcuts_dispatch::{ShortcutChainAccess, handle_key_dispatch_system};
pub use tap_slop::{
    TapSlopGuard, TapSlopTracker, on_tap_slop_pointer_cancel, on_tap_slop_pointer_drag,
    on_tap_slop_pointer_press, on_tap_slop_pointer_release,
};
pub use text_ime::{
    HeadlessImeBatch, HeadlessImeStep, NativeTextInputActive, TextEditingDelta,
    TextEditingDeltaApplied, apply_headless_ime_step_to_core, apply_headless_ime_step_to_core_at,
    apply_ime_preedit_to_core, cancel_ime_composing_in_core, clear_ime_preedit_mirror,
    commit_ime_to_core, commit_ime_to_core_at, diff_text_editing_delta, drain_ime_messages_system,
    edit_now_ms, edit_shortcut_character, effective_navigation_key_code,
    ime_mirror_composing_range, matches_edit_shortcut, native_text_input_enabled,
    refresh_native_text_input_active, set_ime_preedit_mirror, write_text_editing_delta,
};
pub use touch_hover::{clear_touch_only_hover_system, is_touch_only_hover};
pub use widgets::{GestureDetector, InkWell, InkWellInteraction};

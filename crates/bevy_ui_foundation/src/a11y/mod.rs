//! Accessibility action-request handling for assistive technologies.
//!
//! [`handle_accessibility_action_requests`] consumes Bevy's
//! [`ActionRequest`] messages (the `bevy_a11y` wrapper around the
//! AccessKit `ActionRequest` that winit's accessibility plugin forwards)
//! and translates the actions AccessKit/Bevy can carry into ECS events
//! on the target entity:
//!
//! * `Click` — [`Activate`] event (unchanged legacy behaviour).
//! * `Focus` — input focus via [`InputFocus::set`] with
//!   [`FocusCause::Auto`] (programmatic assignment), plus a direct
//!   [`FocusScopeState`] sync for bound entities (SEM-03/WP-10).
//! * `Increment` / `Decrement` — [`SemanticsIncrement`] /
//!   [`SemanticsDecrement`] with the optional numeric payload.
//! * `SetValue` — [`SemanticsSetValue`] (numeric or textual payload).
//! * `SetScrollOffset` — jump of the nearest scroll root to the
//!   payload offset (`ScrollTo` jump, axis-masked, clamped).
//! * `ScrollToPoint` — animated scroll of the nearest root so the
//!   payload point lands at the viewport start (content coordinates).
//! * `ScrollUp` / `ScrollDown` / `ScrollLeft` / `ScrollRight` —
//!   animated line/page step on the nearest scroll root.
//! * `ScrollIntoView` — [`SemanticsScrollIntoView`] with optional hint.
//! * `Expand` / `Collapse` — [`SemanticsExpand`] /
//!   [`SemanticsCollapse`].
//! * `CustomAction` — [`SemanticsCustomAction`] with the action id.
//! * `SetSequentialFocusNavigationStartingPoint` — records the anchor
//!   on [`FocusScopeState::sequential_focus_starting_point`].
//! * `SetTextSelection` — selection set on the target's text state
//!   (foundation [`FormFieldState`] here, the design-crate field
//!   states in their own handlers; see below).
//! * `ReplaceSelectedText` — text replaced in the target's text state
//!   (same routing as above).
//!
//! `Focus` syncing (SEM-03, WP-10): Bevy has no assistive-technology
//! [`FocusCause`], so AT focus is assigned with [`FocusCause::Auto`]
//! (programmatic assignment — this keeps the scope mirror's
//! keyboard-highlight logic from treating AT focus as keyboard
//! navigation).
//!
//! The handler additionally focuses the target's [`FocusScopeState`]
//! ID (when the entity carries a [`FocusId`] that is registered) and
//! hides the scope's keyboard indicator.
//!
//! The `InputFocus` → scope mirror (`mirror_input_focus_system`)
//! covers the same sync for every other focus source.
//!
//! [`FocusScopeState`]: crate::input::FocusScopeState
//! [`FocusId`]: crate::input::FocusId
//! [`FocusCause::Auto`]: bevy::input_focus::FocusCause::Auto
//! [`FocusCause`]: bevy::input_focus::FocusCause

//! Payloads are parsed from `request.data`:
//!
//! * `ActionData::NumericValue` — set-value/increment.
//! * `ActionData::Value` — textual set-value and
//!   replace-selected-text.
//! * `ActionData::ScrollHint` — scroll-into-view.
//! * `ActionData::CustomAction` — custom actions.
//! * `ActionData::SetTextSelection` — text selection.
//! * `ActionData::SetScrollOffset` / `ActionData::ScrollToPoint` /
//!   `ActionData::ScrollUnit` — the scroll actions below.
//!
//! `SetValue` and `CustomAction` requests with a missing, mistyped,
//! or (for numeric values) non-finite payload are dropped, as are
//! requests whose payload cannot be honoured.
//!
//! Every other action (`Blur`, tooltips, context menus,
//! sequential-focus navigation) is documented-dropped: foundation
//! widgets have no behaviour mapped to them yet, and silently
//! dropping an unsupported request is the AccessKit contract
//! (`ActionHandler` implementations must do nothing for unsupported
//! actions).
//!
//! Requests targeting despawned entities are likewise dropped
//! without panicking.
//!
//! Scroll actions (found-scroll-sliver WP-7 completion): the handler
//! resolves the target's nearest scroll root (ancestor-or-self carrying
//! a [`ScrollViewState`]) and enqueues
//! the existing `ScrollTo` machinery; targets outside every scroll
//! root are a silent no-op (the dispatch's drop convention).
//! * `SetScrollOffset{point}` jumps instantly (duration `0`) to the
//!   point as an absolute offset, per allowed axis — Flutter's
//!   `SemanticsAction.scrollToOffset` handler
//!   (`src/semantics/semantics.dart:5727-5752`), whose `Scrollable`
//!   implementation (`src/widgets/scrollable.dart:1701-1708`) picks the
//!   axis component and `jumpTo`s it without animation.
//!
//!   The landing offset is clamped to the measured range first.
//! * `ScrollDown`/`ScrollUp`/`ScrollLeft`/`ScrollRight` step by one
//!   unit — `ActionData::ScrollUnit::Item` is the `50 px` line step,
//!   `Page` (and a missing/mistyped payload, the default) is
//!   `80 %` of the viewport extent on the movement axis, over `100 ms`
//!   `EaseInOut` (axis-masked, clamped).
//!
//!   The magnitudes mirror Flutter's semantics page scroll
//!   (`kScrollFactor = 0.8`, `src/rendering/proxy_box.dart:4024`) and
//!   `ScrollAction` line/page increments
//!   (`src/widgets/scrollable_helpers.dart:444-447,510`).
//!
//!   Sign convention: `Down`/`Right` increase the offset (the
//!   foundation's `ArrowDown`/`PageDown` convention), *not* Flutter's
//!   finger-centric `scrollDown` (a finger-down drag, which decreases
//!   `pixels`, `proxy_box.dart:4185` + `applyUserOffset` negation) —
//!   AccessKit's `ScrollDown` means "scroll down by the unit", i.e.
//!   the offset grows.
//! * `ScrollToPoint{point}` scrolls (same `100 ms` animation) so the
//!   point sits at the viewport start on each allowed axis. Flutter
//!   has no `scrollToPoint` semantics action (verified in
//!   `semantics.dart`); AccessKit defines the point in platform-native
//!   window coordinates (physical px from the tree container's origin,
//!   y top-down).
//!
//!   WP-16/SEM-05: when the resolved root carries layout geometry
//!   (`ComputedNode` + `UiGlobalTransform`, which the WP-16 bounds
//!   publication also reads), the point converts window → content
//!   (logical px via the root's inverse scale factor, minus the root
//!   viewport origin, plus the current offset).
//!
//!   Without geometry the point keeps the historical
//!   *content*-coordinate interpretation as a documented fallback
//!   (headless/manual-layout hosts only). Requests with a missing,
//!   mistyped, or non-finite point are dropped. Directional
//!   `ScrollLeft`/`ScrollRight` swap in RTL layout (`Node.direction ==
//!   Rtl` on the root, SEM-05).
//!
//! Text actions (found-text-input WP-8, completed by WP-9/T28): the
//! handler applies `SetTextSelection` and `ReplaceSelectedText`
//! directly to a [`FormFieldState`] on the target entity.
//!
//! Targets without one are dropped *here* and picked up by the
//! design-system fields' own handlers (MD3/Cupertino text states,
//! registered by their text-input plugins reading the same request
//! stream, as the foundation cannot import them).
//!
//! Each handler is the single writer for its field type, applies
//! the central [`TextSelectionPolicy`](crate::input::TextSelectionPolicy)
//! gates (selection setting refused for read-only masked fields;
//! text replacement refused while edits are blocked).
//!
//! It also emits the field's usual change event, so
//! assistive-technology edits are indistinguishable from keyboard
//! edits.
//!
//! This runs in `Update`, ahead of the native-buffer push, so a
//! native (headless-unsupported) editor mirrors them from the
//! controller state like programmatic writes.
//!
//! AccessKit's `TextSelection` positions index into the node's
//! `character_lengths` — the smallest selectable unit per character —
//! which the field nodes publish per grapheme cluster (the form
//! bridge for [`FormFieldState`], the design-crate accessibility
//! syncs for their states; masked fields publish the display text's
//! lengths, never the secret's).
//!
//! The handlers therefore interpret `character_index` as a
//! grapheme-cluster index into the field value (the shared core's
//! smallest selectable unit), clamped to the value, and drop
//! positions whose node is not the request target (multi-run
//! selections are not supported).
//!
//! Replacing text goes through the field's normal insert path (timed
//! with the host
//! `Time` clock since WP-28-1/TXT-07, so AT edits share the anchored
//! 500 ms undo throttle), so `read_only`/
//! `disabled`/`max_length` policies apply and a masked field stays
//! masked on screen; an empty replacement deletes the selection.
//!
//! A textual `SetValue` request (Flutter's `onSetText`,
//! `rendering/editable.dart:1384-1386,1403-1411`) replaces the whole
//! value with the caret collapsed at its end on the design-system
//! fields; on foundation entities it keeps the legacy
//! [`SemanticsSetValue`] event contract.
//!
//! AccessKit 0.24 exposes no cursor-by-word/character actions, so
//! nothing is mapped for them
//! (Flutter's `onMoveCursorByWord`/`onMoveCursorByCharacter`,
//! `editable.dart:1388-1399`, have no carrier here).
//!
//! The handler and the semantics sync systems ([`Semantics`],
//! [`MergeSemantics`]) are registered once by
//! [`UiFoundationPlugin`](crate::UiFoundationPlugin) in the `Update`
//! schedule; design-system crates that register the plugin get them
//! automatically and must not register them again.
//!
//! The form-field bridge ([`sync_form_field_semantics_system`]) runs
//! before the properties sync in that chain, so
//! value/read-only/disabled/invalid changes republish in the same
//! frame.
//!
//! Sync gating (WP-15): the plugin initialises
//! `bevy_a11y::AccessibilityRequested`; the node sync systems then
//! pause in windowed apps until assistive technology requests
//! accessibility, while headless/windowless hosts keep syncing — see
//! `accessibility_sync_enabled` in [`semantics`] for the exact rule.
//!
//! [`ActionRequest`]: bevy::a11y::ActionRequest
//! [`Activate`]: bevy::ui_widgets::Activate
//! [`InputFocus::set`]: bevy::input_focus::InputFocus::set

pub mod announce_delivery;
pub mod form_bridge;
pub mod semantics;
pub mod semantics_fields;
pub mod sync;

pub use announce_delivery::{
    AnnouncementPlatform, IOS_FORM_ANNOUNCEMENT_DELAY_SECS, PendingAnnouncements,
    advance_pending_announcements_system, deliver_form_announcement,
};
pub use form_bridge::{apply_form_field_to_semantics, sync_form_field_semantics_system};
pub use semantics::{
    ANNOUNCE_TTL_SECS, AnnounceOverride, MergeSemantics, MergeSemanticsNode,
    SEMANTICS_ACTION_COPY_ID, SEMANTICS_ACTION_CUT_ID, SEMANTICS_ACTION_DISMISS_ID,
    SEMANTICS_ACTION_LONG_PRESS_ID, SEMANTICS_ACTION_PASTE_ID, Semantics, SemanticsCollapse,
    SemanticsCustomAction, SemanticsDecrement, SemanticsExpand, SemanticsIncrement,
    SemanticsProperties, SemanticsScrollIntoView, SemanticsSetValue, announce, copy_custom_action,
    cut_custom_action, dismiss_custom_action, long_press_custom_action, paste_custom_action,
};
pub use semantics_fields::{
    AttributedString, OrdinalSortKey, SemanticsInputType, SemanticsSortKey,
    SemanticsStringAttribute,
};
pub use sync::{
    BlockSemanticsNode, ExcludeSemanticsNode, SemanticsPassthroughNode,
    sync_announce_overrides_system, sync_blocked_semantics_system, sync_excluded_semantics_system,
    sync_merged_semantics_system, sync_semantics_passthrough_system,
    sync_semantics_properties_system,
};

use accesskit::{Action, ActionData, Point, ScrollUnit};
use bevy::a11y::ActionRequest;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::{MessageReader, MessageWriter};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::time::Time;

use crate::core::{MAX_ANCESTOR_WALK, logical_rect_with_scale, nearest_ancestor_matching};
use crate::input::{FocusId, FocusScopeState, FormFieldState, edit_now_ms, focus_both};
use crate::motion::EasingCurve;
use crate::scroll::{
    KEYBOARD_SCROLL_LINE_PX, SCROLL_PAGE_FRACTION, SCROLL_PROGRAMMATIC_PAGE_DURATION_SECS,
    ScrollHandle, ScrollTo, ScrollViewState, animate_scroll_to, jump_scroll_to,
};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::ui::{ComputedNode, InlineDirection, Node as UiNode, UiGlobalTransform};
use bevy::ui_widgets::Activate;

/// Consumes accessibility [`ActionRequest`] messages.
///
/// Applies the dispatch table documented at module level:
///
/// * `Click` keeps its original behaviour.
/// * `Focus` sets input focus and syncs the string scope
///   (SEM-03/WP-10).
/// * The remaining supported actions trigger the `Semantics*` entity
///   events defined in [`semantics`], the scroll actions enqueue
///   `ScrollTo` jumps/animations on the target's nearest scroll root
///   (see the module docs), and all other actions (plus requests
///   targeting despawned entities) are ignored.
///
/// AccessKit identifies nodes by an opaque `NodeId`.
///
/// Bevy's winit accessibility integration derives that id from the
/// ECS entity bits (`NodeId(entity.to_bits())`, see
/// `bevy_winit::accessibility`), so the target entity is recovered
/// with [`Entity::try_from_bits`] and then checked for existence
/// before anything is triggered.
///
/// A request that raced a despawn must never panic or fire observers
/// on a dead entity.
///
/// [`ActionRequest`]: bevy::a11y::ActionRequest
/// [`Activate`]: bevy::ui_widgets::Activate
#[allow(
    clippy::too_many_arguments,
    reason = "the accessibility action dispatch mirrors its query set; bundling the read-only queries would hide them"
)]
pub fn handle_accessibility_action_requests(
    mut requests: MessageReader<ActionRequest>,
    mut commands: Commands,
    time: Option<Res<Time>>,
    mut input_focus: Option<ResMut<InputFocus>>,
    mut scope: Option<ResMut<FocusScopeState>>,
    mut scroll_to: Option<MessageWriter<ScrollTo>>,
    focus_ids: Query<&FocusId>,
    mut text_fields: Query<&mut FormFieldState>,
    parents: Query<&ChildOf>,
    scroll_views: Query<&ScrollViewState>,
    geometries: Query<(&ComputedNode, &UiGlobalTransform)>,
    layout_nodes: Query<&UiNode>,
) {
    // WP-28-1/TXT-07: AT text replacements feed the same timed 500 ms
    // undo throttle as keyboard/IME edits (host clock; 0 without `Time`).
    let now_ms = edit_now_ms(time.as_deref());
    for request in requests.read() {
        let Some(entity) = Entity::try_from_bits(request.target_node.0) else {
            continue;
        };
        if commands.get_entity(entity).is_err() {
            continue;
        }
        // `ActionData` payloads are parsed per action below; steal the
        // payload pattern by reference so the reader borrow stays valid.
        let data = request.data.as_ref();
        match request.action {
            Action::Click => {
                commands.trigger(Activate { entity });
            }
            Action::Focus => apply_focus_action(entity, &mut input_focus, &mut scope, &focus_ids),
            Action::Increment => {
                commands.trigger(SemanticsIncrement {
                    entity,
                    value: numeric_payload(data),
                });
            }
            Action::Decrement => {
                commands.trigger(SemanticsDecrement {
                    entity,
                    value: numeric_payload(data),
                });
            }
            Action::SetValue => match data {
                Some(ActionData::NumericValue(value)) if value.is_finite() => {
                    commands.trigger(SemanticsSetValue {
                        entity,
                        numeric_value: Some(*value),
                        text_value: None,
                    });
                }
                Some(ActionData::Value(text)) => {
                    commands.trigger(SemanticsSetValue {
                        entity,
                        numeric_value: None,
                        text_value: Some(text.as_ref().to_owned()),
                    });
                }
                // Missing, mistyped, or non-finite payload: dropped.
                _ => {}
            },
            Action::ScrollIntoView => {
                commands.trigger(SemanticsScrollIntoView {
                    entity,
                    hint: match data {
                        Some(ActionData::ScrollHint(hint)) => Some(*hint),
                        _ => None,
                    },
                });
            }
            Action::SetScrollOffset
            | Action::ScrollToPoint
            | Action::ScrollDown
            | Action::ScrollUp
            | Action::ScrollLeft
            | Action::ScrollRight => {
                apply_scroll_action(
                    request.action,
                    data,
                    entity,
                    &mut scroll_to,
                    &parents,
                    &scroll_views,
                    &geometries,
                    &layout_nodes,
                );
            }
            Action::Expand => {
                commands.trigger(SemanticsExpand { entity });
            }
            Action::Collapse => {
                commands.trigger(SemanticsCollapse { entity });
            }
            // Missing or mistyped payload: dropped.
            Action::CustomAction => {
                if let Some(ActionData::CustomAction(action_id)) = data {
                    commands.trigger(SemanticsCustomAction {
                        entity,
                        action_id: *action_id,
                    });
                }
            }
            Action::SetSequentialFocusNavigationStartingPoint => {
                apply_sequential_focus_anchor(entity, &mut scope, &focus_ids);
            }
            Action::SetTextSelection | Action::ReplaceSelectedText => {
                apply_text_action(
                    request.action,
                    data,
                    entity,
                    request.target_node,
                    now_ms,
                    &mut text_fields,
                );
            }
            _ => {}
        }
    }
}

/// Records the sequential-focus starting point for an anchor request
/// (WP-16/SEM-05): the sortKey anchor substitute on the string scope;
/// the next Tab/Shift+Tab resumes after it.
///
/// Entities without a registered `FocusId` cannot anchor the string
/// scope and are dropped.
fn apply_sequential_focus_anchor(
    entity: Entity,
    scope: &mut Option<ResMut<FocusScopeState>>,
    focus_ids: &Query<&FocusId>,
) {
    if let Some(scope) = scope.as_deref_mut()
        && let Ok(focus_id) = focus_ids.get(entity)
        && scope.is_registered(&focus_id.0)
    {
        scope.sequential_focus_starting_point = Some(focus_id.0.clone());
    }
}

/// Applies a scroll action (`SetScrollOffset`, `ScrollToPoint`, or a
/// directional `Scroll*`) to the target's nearest scroll root by
/// enqueueing a [`ScrollTo`] jump/animation (see the module docs for
/// the per-action mapping).
///
/// Silent no-op outside every scroll root, with a
/// missing/mistyped/non-finite payload, or without a `ScrollTo`
/// message store.
#[allow(
    clippy::too_many_arguments,
    reason = "the scroll dispatch mirrors the handler's query set; bundling it into a struct would hide the read-only queries"
)]
fn apply_scroll_action(
    action: Action,
    data: Option<&ActionData>,
    entity: Entity,
    scroll_to: &mut Option<MessageWriter<ScrollTo>>,
    parents: &Query<&ChildOf>,
    scroll_views: &Query<&ScrollViewState>,
    geometries: &Query<(&ComputedNode, &UiGlobalTransform)>,
    layout_nodes: &Query<&UiNode>,
) {
    let Some((root, state)) = nearest_scroll_view(entity, parents, scroll_views) else {
        return;
    };
    let Some(writer) = scroll_to.as_mut() else {
        return;
    };
    let handle = ScrollHandle::new(root);
    match action {
        Action::SetScrollOffset => {
            if let Some(point) = match data {
                Some(ActionData::SetScrollOffset(point)) => finite_point(point),
                _ => None,
            } {
                let desired = state.clamped_offset(axis_offset(state.offset, point, state.axis));
                if desired != state.offset {
                    jump_scroll_to(writer, handle, desired);
                }
            }
        }
        Action::ScrollToPoint => {
            if let Some(point) = match data {
                Some(ActionData::ScrollToPoint(point)) => finite_point(point),
                _ => None,
            } {
                // WP-16/SEM-05: with layout geometry for the root, the
                // platform window point converts to content coordinates
                // (point − root origin + current offset, logical px);
                // without geometry the historical content-coordinate
                // interpretation remains as the fallback.
                let point =
                    window_point_to_content(point, root, &state, geometries).unwrap_or(point);
                let desired = state.clamped_offset(axis_offset(state.offset, point, state.axis));
                if desired != state.offset {
                    animate_scroll_to(
                        writer,
                        handle,
                        desired,
                        SCROLL_PROGRAMMATIC_PAGE_DURATION_SECS,
                        EasingCurve::EaseInOut,
                    );
                }
            }
        }
        Action::ScrollDown | Action::ScrollUp | Action::ScrollLeft | Action::ScrollRight => {
            let delta = scroll_step_delta(action, data, &state, root, layout_nodes);
            let desired = state.clamped_offset(state.offset + state.axis.mask(delta));
            if desired != state.offset {
                animate_scroll_to(
                    writer,
                    handle,
                    desired,
                    SCROLL_PROGRAMMATIC_PAGE_DURATION_SECS,
                    EasingCurve::EaseInOut,
                );
            }
        }
        _ => {}
    }
}

/// Converts a platform window point (AccessKit `ScrollToPoint`:
/// physical px from the tree container's origin, y top-down) into the
/// scroll root's content coordinates: logical window point minus the
/// root viewport's logical origin plus the current offset (the point
/// currently at the viewport start).
///
/// `None` without root geometry or with a degenerate scale factor.
#[allow(
    clippy::cast_possible_truncation,
    reason = "logical pixel coordinates fit f32 exactly well past any real viewport extent"
)]
fn window_point_to_content(
    point: Vec2,
    root: Entity,
    state: &ScrollViewState,
    geometries: &Query<(&ComputedNode, &UiGlobalTransform)>,
) -> Option<Vec2> {
    let (computed, transform) = geometries.get(root).ok()?;
    let inverse = computed.inverse_scale_factor;
    if !inverse.is_finite() || inverse <= 0.0 {
        return None;
    }
    let logical_point = point * inverse;
    let rect = logical_rect_with_scale(computed, transform, inverse);
    let content = logical_point - rect.min + state.offset;
    content.is_finite().then_some(content)
}

/// Whether the scroll root's layout direction is RTL (its own
/// `Node.direction`; WP-16/SEM-05 scroll inversion context).
fn scroll_root_is_rtl(root: Entity, layout_nodes: &Query<&UiNode>) -> bool {
    layout_nodes
        .get(root)
        .is_ok_and(|node| node.direction == InlineDirection::Rtl)
}

/// Whether a `SetTextSelection` payload names only the target node
/// (multi-run positions naming a foreign node are dropped); returns
/// the `(anchor, focus)` grapheme indices.
#[must_use]
pub fn selection_on_target(
    data: Option<&ActionData>,
    target_node: accesskit::NodeId,
) -> Option<(usize, usize)> {
    match data {
        Some(ActionData::SetTextSelection(selection))
            if selection.anchor.node == target_node && selection.focus.node == target_node =>
        {
            Some((
                selection.anchor.character_index,
                selection.focus.character_index,
            ))
        }
        _ => None,
    }
}

/// The textual payload of a `ReplaceSelectedText`/`SetValue`
/// request, when present and correctly typed.
#[must_use]
pub fn text_payload(data: Option<&ActionData>) -> Option<&str> {
    match data {
        Some(ActionData::Value(text)) => Some(text.as_ref()),
        _ => None,
    }
}

/// Applies a text action (`SetTextSelection`/`ReplaceSelectedText`) to
/// the target's [`FormFieldState`] (see the module docs for the
/// grapheme-index interpretation).
///
/// Multi-run positions (node != target), targets without a foundation
/// text state, and — for selection setting — fields whose selection
/// policy refuses interactive selection (`read_only && masked`,
/// WP-3/T24) are dropped.
fn apply_text_action(
    action: Action,
    data: Option<&ActionData>,
    entity: Entity,
    target_node: accesskit::NodeId,
    now_ms: u64,
    text_fields: &mut Query<&mut FormFieldState>,
) {
    match action {
        Action::SetTextSelection => {
            // WP-9/T28: the central interactive-selection gate
            // (read-only + masked refuses selection entirely,
            // WP-3/T24) — the design-crate handlers apply the
            // same policy to their states.
            if let Some((anchor, focus)) = selection_on_target(data, target_node)
                && let Ok(mut field) = text_fields.get_mut(entity)
                && field.can_select()
            {
                field.set_selection(anchor, focus);
            }
        }
        Action::ReplaceSelectedText => {
            if let Some(text) = text_payload(data)
                && let Ok(mut field) = text_fields.get_mut(entity)
            {
                if text.is_empty() {
                    field.delete_selection();
                } else {
                    // WP-28-1/TXT-07: timed insert so a collapsed
                    // replacement coalesces with the host-clock typing
                    // burst like a keyboard edit.
                    field.insert_str_at(text, now_ms);
                }
            }
        }
        _ => {}
    }
}

/// Applies an assistive-technology `Focus` request (SEM-03/WP-10): both
/// focus systems stay in step.
fn apply_focus_action(
    entity: Entity,
    input_focus: &mut Option<ResMut<InputFocus>>,
    scope: &mut Option<ResMut<FocusScopeState>>,
    focus_ids: &Query<&FocusId>,
) {
    // Bevy has no AT `FocusCause`; `Auto` (programmatic assignment) keeps
    // the WP-10 mirror's highlight logic from reading AT focus as keyboard
    // navigation, and the scope is synced directly here so hosts see the
    // string focus in the same frame regardless of system ordering. The
    // keyboard indicator hides: AT focus is not keyboard traversal.
    // `focus_both` is the shared paired write path: AT focus always
    // publishes to `InputFocus` (even for scope-unregistered ids) and
    // hides the indicator whenever a scope is present.
    let id = focus_ids
        .get(entity)
        .ok()
        .map(|focus_id| focus_id.0.clone());
    let _ = focus_both(
        scope.as_deref_mut(),
        input_focus.as_deref_mut(),
        entity,
        id.as_deref(),
        FocusCause::Auto,
        Some(false),
        true,
    );
}

/// Extracts a finite numeric payload from a request, when present.
const fn numeric_payload(data: Option<&ActionData>) -> Option<f64> {
    match data {
        Some(ActionData::NumericValue(value)) if value.is_finite() => Some(*value),
        _ => None,
    }
}

/// Converts an AccessKit scroll point payload to logical pixels.
///
/// Both components must be finite (in `f64` and after narrowing —
/// values past `f32::MAX` are dropped with the request, not clamped
/// into an infinity the state would sanitize to `0`).
#[allow(
    clippy::cast_possible_truncation,
    reason = "scroll offsets are logical pixels; f32's 24-bit mantissa is exact well past any viewport/content extent"
)]
fn finite_point(point: &Point) -> Option<Vec2> {
    if point.x.is_finite() && point.y.is_finite() {
        let converted = Vec2::new(point.x as f32, point.y as f32);
        converted.is_finite().then_some(converted)
    } else {
        None
    }
}

/// The offset/point `point` addresses on a view scrolling along
/// `axis`: allowed components replace the current offset, the rest
/// keep it (Flutter's axis-picked `scrollToOffset`, scrollable.dart).
const fn axis_offset(current: Vec2, point: Vec2, axis: crate::scroll::ScrollAxis) -> Vec2 {
    Vec2::new(
        if axis.allows_horizontal() {
            point.x
        } else {
            current.x
        },
        if axis.allows_vertical() {
            point.y
        } else {
            current.y
        },
    )
}

/// Resolves the nearest scroll root at or above `target` (the target
/// itself included, mirroring the ensure-visible bridge) and returns
/// its entity plus a snapshot of its state (requests are rare, so the
/// clone that keeps the queries unborrowed while enqueueing is fine).
///
/// `None` when no ancestor carries a [`ScrollViewState`].
fn nearest_scroll_view(
    target: Entity,
    parents: &Query<&ChildOf>,
    views: &Query<&ScrollViewState>,
) -> Option<(Entity, ScrollViewState)> {
    nearest_ancestor_matching(parents, target, MAX_ANCESTOR_WALK, |current| {
        views
            .get(current)
            .ok()
            .map(|state| (current, state.clone()))
    })
}

/// The step delta for a directional scroll action on `state`:
/// `ScrollUnit::Item` steps one `50 px` line, `Page` (and a missing or
/// mistyped payload — the default) steps `80 %` of the viewport
/// extent on the movement axis.
///
/// `Down`/`Right` increase the offset (see the module docs for the
/// Flutter sign note), except in RTL layout (WP-16/SEM-05): there the
/// horizontal pair swaps, because "right" in reading direction is
/// the decreasing-offset direction (Flutter's `ScrollPosition`
/// applies the ambient `Directionality` to `scrollLeft`/`scrollRight`
/// semantics actions).
fn scroll_step_delta(
    action: Action,
    data: Option<&ActionData>,
    state: &ScrollViewState,
    root: Entity,
    layout_nodes: &Query<&UiNode>,
) -> Vec2 {
    let viewport_main = match action {
        Action::ScrollLeft | Action::ScrollRight => state.viewport_extent.x,
        _ => state.viewport_extent.y,
    };
    let step = match data {
        Some(ActionData::ScrollUnit(ScrollUnit::Item)) => KEYBOARD_SCROLL_LINE_PX,
        _ => SCROLL_PAGE_FRACTION * viewport_main,
    };
    let action = if scroll_root_is_rtl(root, layout_nodes) {
        match action {
            Action::ScrollLeft => Action::ScrollRight,
            Action::ScrollRight => Action::ScrollLeft,
            other => other,
        }
    } else {
        action
    };
    match action {
        Action::ScrollDown => Vec2::new(0.0, step),
        Action::ScrollUp => Vec2::new(0.0, -step),
        Action::ScrollRight => Vec2::new(step, 0.0),
        Action::ScrollLeft => Vec2::new(-step, 0.0),
        _ => Vec2::ZERO,
    }
}

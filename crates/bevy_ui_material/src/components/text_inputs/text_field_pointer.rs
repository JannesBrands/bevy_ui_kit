//! Headless pointer caret/selection placement for Md3 text fields
//! and search bars (found-text-input WP-6/T14).
//!
//! Flutter places the caret under the pointer on tap, extends the
//! selection on drag, and selects the word/paragraph on double/triple
//! tap (`widgets/editable_text.dart:1668-1678`,
//! `widgets/text_selection.dart:2958-2970,3083`). The native
//! `TextInputPlugin` path already does exactly this on its
//! `EditableText` entity, so these observers are gated on the
//! foundation's native-editing probe
//! ([`Md3NativeTextEditingEnabled`]): with the plugin installed they
//! step aside entirely (no double caret, no competing selection), and
//! without it (headless hosts, tests) they place the caret/selection
//! on the Material state through the shared foundation glyph-hit
//! helper ([`bevy_ui_foundation::grapheme_hit_at_pointer`]) — the same
//! mapping the Cupertino pointer path uses, so the two design crates
//! can never diverge here again.
//!
//! Registration mirrors the long-press observers: the press observer
//! focuses the field (the native mirror entity when one exists, like
//! the click observer) and places the caret; the drag observer
//! extends the selection from the press anchor. The existing
//! tap-slop/long-press observers in `interaction.rs` are untouched
//! and keep their own drag/release events. A release needs no action
//! here: drag events simply stop, ending the extension with the
//! selection in place.
//!
//! Md-inputs WP-6/T18 adds the click half of the same gesture: hosts
//! that drive [`PointerClick`] directly (headless parity drivers,
//! synthetic streams without press/drag) get tap-to-caret and
//! double-click word selection from
//! [`on_text_field_pointer_click_place`], latched on
//! [`Md3TextClickLatch`] so the trailing click of a real press/drag
//! gesture steps aside instead of collapsing the placed selection.
//! The tap-outside observers at the bottom of this module (re-audit
//! MAT-03) are global and registered by `Md3TextInputsPlugin`, like
//! the Cupertino sibling's.
//!
//! Gates follow Flutter's toolbar matrix (WP-3/T24): disabled fields
//! ignore the press entirely; read-only fields still place the caret
//! and select (navigation stays available); read-only obscured
//! fields refuse selection placement but still take focus, exactly
//! like the click observer. Presses on the clear action or inside
//! the open search view panel are left to their own handlers.

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Or, With};
use bevy::ecs::system::{Commands, EntityCommands, Query, Res, ResMut};
use bevy::input_focus::InputFocus;
use bevy::math::Vec2;
use bevy::picking::events::{PointerClick, PointerDrag, PointerPress, PointerRelease};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::text::TextLayoutInfo;
use bevy::time::Time;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_ui_foundation::text::grapheme_count;
use bevy_ui_foundation::{
    MAX_ANCESTOR_WALK, SelectionHandle, TextGlyphHit, grapheme_hit_at_pointer, is_selection_handle,
};

use crate::components::selection::sliders_menus::Md3MenuState;
use crate::core::interaction::{
    Md3TouchGestureState, track_md3_pointer_move, track_md3_pointer_press,
};
use crate::core::states::Md3Disabled;
use crate::foundations::theme::Md3Theme;
use crate::foundations::typography_aggregate::Md3TargetPlatform;

use super::interaction::{
    Md3NativeTextEditingEnabled, on_text_field_pointer_drag, on_text_field_pointer_release,
    on_text_input_click,
};
use super::markers::{
    Md3NativeTextInput, Md3SearchClearButton, Md3SearchViewBarrier, Md3SearchViewPanel,
    Md3TextClickLatch, Md3TextFieldClearButton,
};
use super::search_state::Md3SearchState;
use super::selection::{
    Md3TextFieldSecondaryTap, Md3TextFieldTapOutside, Md3TextFieldTapUpOutside,
};
use super::text_state::Md3TextFieldState;

/// Attaches the click, long-press/slop, and headless pointer caret/selection
/// observers to an `Md3TextField` root entity.
pub(super) fn attach_text_field_observers(entity: &mut EntityCommands) {
    entity.observe(on_text_input_click);
    entity.observe(track_md3_pointer_press);
    entity.observe(track_md3_pointer_move);
    entity.observe(on_text_field_pointer_drag);
    entity.observe(on_text_field_pointer_release);
    entity.observe(on_text_field_pointer_press);
    entity.observe(on_text_field_pointer_drag_select);
    entity.observe(on_text_field_pointer_click_place);
    // md-inputs WP-28-1/MAT-25: Flutter's secondary-tap selection
    // handling (word/caret + toolbar), primary observers untouched.
    entity.observe(on_text_field_secondary_press);
}

/// Flutter double-tap timeout (`kDoubleTapTimeout`, 300 ms,
/// `gestures/constants.dart:35`): a second click-only placement
/// within this window of the previous one escalates the count.
pub(super) const DOUBLE_CLICK_TIMEOUT_SECS: f64 = 0.3;

/// Flutter double-tap slop (`kDoubleTapSlop`, 100 dp,
/// `gestures/constants.dart:49`): a second click-only placement
/// within this distance of the previous one escalates the count.
pub(super) const DOUBLE_CLICK_SLOP_DP: f32 = 100.0;

/// How long a recorded press may precede its trailing click and
/// still be recognised as the same gesture. Real press→click spans
/// are sub-second; the window only bounds the latch against stale
/// presses from synthetic streams that never send the click.
const PRESS_TO_CLICK_WINDOW_SECS: f64 = 1.0;

/// Effective multi-click count for a click-only placement
/// (md-inputs WP-6/T18): the reported Bevy `count`, escalated by
/// the latch when a previous click-only placement happened within
/// [`DOUBLE_CLICK_TIMEOUT_SECS`] and [`DOUBLE_CLICK_SLOP_DP`]
/// (Flutter `kDoubleTapTimeout`/`kDoubleTapSlop`). Pure function so
/// the latch arithmetic is unit-testable without an app.
fn effective_click_count(
    latch: Md3TextClickLatch,
    position: Vec2,
    now_secs: f64,
    reported_count: u8,
) -> u8 {
    let escalated = if latch.click_seen
        && now_secs - latch.click_time_secs <= DOUBLE_CLICK_TIMEOUT_SECS
        && position.distance(latch.click_position) <= DOUBLE_CLICK_SLOP_DP
    {
        latch.click_count.saturating_add(1).min(3)
    } else {
        1
    };
    reported_count.max(escalated).max(1)
}

/// Whether `position` is the trailing click of the press recorded
/// in the latch: inside the press→click window, and either the
/// press was dragged (the click trails a drag-select and must not
/// collapse it) or the click lands within the tap slop of the press
/// (the press already placed the caret/selection there).
fn click_trails_recorded_press(latch: Md3TextClickLatch, position: Vec2, now_secs: f64) -> bool {
    latch.press_seen
        && now_secs - latch.press_time_secs <= PRESS_TO_CLICK_WINDOW_SECS
        && (latch.press_dragged
            || position.distance(latch.press_position) <= Md3TouchGestureState::TAP_SLOP_DP)
}

/// Records a placed press in the owner's latch (preserving the
/// click half), so its trailing click can step aside.
fn record_press(
    owner: Entity,
    position: Vec2,
    now_secs: f64,
    latches: &Query<&Md3TextClickLatch>,
    commands: &mut Commands,
) {
    let mut latch = latches.get(owner).copied().unwrap_or_default();
    latch.press_position = position;
    latch.press_time_secs = now_secs;
    latch.press_seen = true;
    latch.press_dragged = false;
    commands.entity(owner).insert(latch);
}

/// Marks the owner's latch as dragged by the running drag-select,
/// re-arming the press half when the drag follows a consumed or
/// absent press (synthetic streams that drag after a click): the
/// click trailing this drag must not collapse the selection.
fn mark_latch_dragged(
    owner: Entity,
    latches: &mut Query<&mut Md3TextClickLatch>,
    time: Option<&Time>,
) {
    if let Ok(mut latch) = latches.get_mut(owner) {
        latch.press_dragged = true;
        if !latch.press_seen {
            latch.press_seen = true;
            latch.press_time_secs = time.map_or(0.0, Time::elapsed_secs_f64);
        }
    }
}

/// Writes the latch back after a click consumed or re-armed it.
fn store_latch(owner: Entity, latch: Md3TextClickLatch, commands: &mut Commands) {
    commands.entity(owner).insert(latch);
}

/// Whether the native `TextInputPlugin` pipeline currently owns
/// editing (and therefore pointer placement) for every field.
pub(super) fn native_active(native_editing: Option<&Md3NativeTextEditingEnabled>) -> bool {
    native_editing.is_some_and(|enabled| enabled.0)
}

/// Which owner a press landed on, with its resolved glyph hit.
enum Placement {
    Field(Option<TextGlyphHit>),
    Search(Option<TextGlyphHit>),
}

/// Whether the press target belongs to a clear action or the open
/// search view panel, whose own handlers own the gesture. Walks the
/// ancestors of the original event target within the shared
/// ancestor budget.
fn press_is_action_or_panel(
    target: Entity,
    parents: &Query<&ChildOf>,
    clear_fields: &Query<&Md3TextFieldClearButton>,
    clear_searches: &Query<&Md3SearchClearButton>,
    panels: &Query<(), Or<(With<Md3SearchViewPanel>, With<Md3SearchViewBarrier>)>>,
) -> bool {
    let mut current = Some(target);
    for _ in 0..MAX_ANCESTOR_WALK {
        let Some(entity) = current else {
            break;
        };
        if panels.contains(entity)
            || clear_fields.contains(entity)
            || clear_searches.contains(entity)
        {
            return true;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    false
}

/// Cloned layout snapshot of the value entity owned by `owner` (the
/// native mirror carrying the displayed text), so hit computation
/// does not hold a query borrow across the state mutation.
fn value_layout_for(
    owner: Entity,
    values: &Query<(
        &Md3NativeTextInput,
        Option<&TextLayoutInfo>,
        Option<&ComputedNode>,
        Option<&UiGlobalTransform>,
    )>,
) -> Option<(TextLayoutInfo, ComputedNode, UiGlobalTransform)> {
    values
        .iter()
        .find(|(native, ..)| native.owner == owner)
        .and_then(|(_, layout, computed, transform)| {
            Some(((*layout?).clone(), *computed?, *transform?))
        })
}

/// Grapheme hit for one owner from its display text: the single
/// painted segment is the whole display string (masked for obscured
/// fields, IME preedit spliced in; while composing the mapping is
/// therefore approximate and clamps to the committed length).
#[allow(
    clippy::too_many_arguments,
    reason = "one hit derivation over the owner snapshot and its layout components"
)]
pub(super) fn pointer_hit(
    owner: Entity,
    display_graphemes: usize,
    committed_graphemes: usize,
    position: Vec2,
    values: &Query<(
        &Md3NativeTextInput,
        Option<&TextLayoutInfo>,
        Option<&ComputedNode>,
        Option<&UiGlobalTransform>,
    )>,
) -> Option<TextGlyphHit> {
    pointer_hit_directional(
        owner,
        display_graphemes,
        committed_graphemes,
        position,
        values,
        false,
    )
}

/// [`pointer_hit`] with the theme direction applied to the
/// no-glyphs proportional fallback (md-inputs WP-6/T18): shaped
/// glyphs already carry their visual order (the foundation mapping
/// detects an RTL line from descending glyph x and maps back to
/// logical order), but the content-width fallback has no glyphs to
/// read, so under an RTL theme the local x fraction mirrors —
/// tapping near the right edge of an RTL field (where its text
/// starts) lands near the logical start, not the end.
#[allow(
    clippy::too_many_arguments,
    reason = "one hit derivation over the owner snapshot and its layout components"
)]
pub(super) fn pointer_hit_directional(
    owner: Entity,
    display_graphemes: usize,
    committed_graphemes: usize,
    position: Vec2,
    values: &Query<(
        &Md3NativeTextInput,
        Option<&TextLayoutInfo>,
        Option<&ComputedNode>,
        Option<&UiGlobalTransform>,
    )>,
    rtl: bool,
) -> Option<TextGlyphHit> {
    let (layout, computed, transform) = value_layout_for(owner, values)?;
    let mut hit = grapheme_hit_at_pointer(
        position,
        &layout,
        &computed,
        &transform,
        &[display_graphemes],
        display_graphemes,
        committed_graphemes,
    )?;
    if rtl && layout.glyphs.is_empty() {
        hit.grapheme = committed_graphemes.saturating_sub(hit.grapheme);
    }
    Some(hit)
}

/// Whether the active theme (when a resource is installed) writes
/// right-to-left; headless hosts without one stay left-to-right.
fn theme_is_rtl(theme: Option<&Md3Theme>) -> bool {
    theme.is_some_and(|theme| theme.direction.is_rtl())
}

/// Moves [`InputFocus`] onto the owner's native mirror entity when
/// one exists (the click observer's target), else the owner itself.
fn focus_owner(
    owner: Entity,
    natives: &Query<(Entity, &Md3NativeTextInput)>,
    focus: &mut InputFocus,
) {
    let target = natives
        .iter()
        .find_map(|(entity, native)| (native.owner == owner).then_some(entity))
        .unwrap_or(owner);
    focus.set(target, bevy::input_focus::FocusCause::Pressed);
}

/// Observer: pressing the field (headless path only) places the
/// caret under the pointer — or selects the word/paragraph there on
/// a double/triple press — and focuses the field. Registered on the
/// owner alongside the long-press tracking observers; picking
/// propagates the press from the hit descendant up to the owner.
#[allow(
    clippy::too_many_arguments,
    reason = "one pointer observer over the field/search states, their layouts, and focus"
)]
pub(super) fn on_text_field_pointer_press(
    press: On<PointerPress>,
    native_editing: Option<Res<Md3NativeTextEditingEnabled>>,
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    clear_fields: Query<&Md3TextFieldClearButton>,
    clear_searches: Query<&Md3SearchClearButton>,
    panels: Query<(), Or<(With<Md3SearchViewPanel>, With<Md3SearchViewBarrier>)>>,
    natives: Query<(Entity, &Md3NativeTextInput)>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    values: Query<(
        &Md3NativeTextInput,
        Option<&TextLayoutInfo>,
        Option<&ComputedNode>,
        Option<&UiGlobalTransform>,
    )>,
    handles: Query<&SelectionHandle>,
    latches: Query<&Md3TextClickLatch>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    if press.button != PointerButton::Primary || native_active(native_editing.as_deref()) {
        return;
    }
    // WP-11/M02: a press landing on a selection handle belongs to
    // the handle drag that follows, not to caret placement.
    if is_selection_handle(press.original_event_target(), &handles) {
        return;
    }
    if press_is_action_or_panel(
        press.original_event_target(),
        &parents,
        &clear_fields,
        &clear_searches,
        &panels,
    ) {
        return;
    }
    let owner = press.entity;
    // Resolve the hit and gates from the read side first (the
    // Cupertino press observer's shape): the WP-3 selection policy
    // decides placement, and a refused placement still focuses like
    // the click observer.
    let rtl = theme_is_rtl(theme.as_deref());
    let placement = if let Ok((state, disabled)) = fields.get(owner) {
        if disabled.is_some() || !state.enabled {
            return;
        }
        let hit = state.can_select().then(|| {
            pointer_hit_directional(
                owner,
                grapheme_count(&state.display_text()),
                state.char_count(),
                press.pointer.position,
                &values,
                rtl,
            )
        });
        Placement::Field(hit.flatten())
    } else if let Ok((state, disabled)) = searches.get(owner) {
        if disabled.is_some() {
            return;
        }
        let hit = state.can_select().then(|| {
            pointer_hit_directional(
                owner,
                grapheme_count(&state.display_text()),
                state.char_count(),
                press.pointer.position,
                &values,
                rtl,
            )
        });
        Placement::Search(hit.flatten())
    } else {
        return;
    };
    // WP-6/T18: latch the placed press so its trailing
    // `PointerClick` (also emitted after a drag) steps aside in
    // `on_text_field_pointer_click_place` instead of collapsing
    // the caret/selection placed here or by the following drag.
    record_press(
        owner,
        press.pointer.position,
        time.as_deref().map_or(0.0, Time::elapsed_secs_f64),
        &latches,
        &mut commands,
    );
    // Focus first (a press without a layout still focuses, like a
    // tap anywhere on the field), mirroring the click observer.
    match placement {
        Placement::Field(hit) => {
            if let Ok((mut state, _)) = fields.get_mut(owner) {
                state.focused = true;
            }
            if let Some(focus) = focus.as_deref_mut() {
                focus_owner(owner, &natives, focus);
            }
            let Some(hit) = hit else {
                return;
            };
            if let Ok((mut state, _)) = fields.get_mut(owner) {
                state.selection_toolbar_override = None;
                if press.count >= 3 {
                    state.select_paragraph_at(hit.grapheme);
                } else if press.count >= 2 {
                    state.select_word_at(hit.grapheme);
                } else {
                    state.set_cursor_grapheme_with_affinity(hit.grapheme, hit.affinity);
                }
            }
        }
        Placement::Search(hit) => {
            if let Ok((mut state, _)) = searches.get_mut(owner) {
                state.set_focused(true);
            }
            if let Some(focus) = focus.as_deref_mut() {
                focus_owner(owner, &natives, focus);
            }
            let Some(hit) = hit else {
                return;
            };
            if let Ok((mut state, _)) = searches.get_mut(owner) {
                if press.count >= 3 {
                    state.select_paragraph_at(hit.grapheme);
                } else if press.count >= 2 {
                    state.select_word_at(hit.grapheme);
                } else {
                    state.set_cursor_grapheme_with_affinity(hit.grapheme, hit.affinity);
                }
            }
        }
    }
}

/// Observer: dragging with the primary pointer held (headless path
/// only) extends the selection from the press anchor to the pointer
/// position. Runs alongside the tap-slop drag observer, which keeps
/// tracking the gesture for long-press purposes.
#[allow(
    clippy::too_many_arguments,
    reason = "one pointer observer over the field/search states and their layouts"
)]
pub(super) fn on_text_field_pointer_drag_select(
    drag: On<PointerDrag>,
    native_editing: Option<Res<Md3NativeTextEditingEnabled>>,
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    values: Query<(
        &Md3NativeTextInput,
        Option<&TextLayoutInfo>,
        Option<&ComputedNode>,
        Option<&UiGlobalTransform>,
    )>,
    handles: Query<&SelectionHandle>,
    mut latches: Query<&mut Md3TextClickLatch>,
) {
    if drag.button != PointerButton::Primary || native_active(native_editing.as_deref()) {
        return;
    }
    // WP-11/M02: handle drags move one endpoint through the
    // handle observer in `selection.rs`; the text drag-select
    // extension must not also run for the same gesture.
    if is_selection_handle(drag.original_event_target(), &handles) {
        return;
    }
    let owner = drag.entity;
    let rtl = theme_is_rtl(theme.as_deref());
    if let Ok((state, disabled)) = fields.get(owner) {
        if disabled.is_some() || !state.enabled || !state.can_select() {
            return;
        }
        // WP-6/T18: the trailing click of this drag must not
        // collapse the selection being extended (see the press
        // latch in `on_text_field_pointer_press`).
        mark_latch_dragged(owner, &mut latches, time.as_deref());
        let Some(hit) = pointer_hit_directional(
            owner,
            grapheme_count(&state.display_text()),
            state.char_count(),
            drag.pointer.position,
            &values,
            rtl,
        ) else {
            return;
        };
        if let Ok((mut state, _)) = fields.get_mut(owner) {
            state.selection_toolbar_override = None;
            state.extend_selection_to_grapheme(hit.grapheme, hit.affinity);
        }
        return;
    }
    if let Ok((state, disabled)) = searches.get(owner) {
        if disabled.is_some() || !state.can_select() {
            return;
        }
        mark_latch_dragged(owner, &mut latches, time.as_deref());
        let Some(hit) = pointer_hit_directional(
            owner,
            grapheme_count(&state.display_text()),
            state.char_count(),
            drag.pointer.position,
            &values,
            rtl,
        ) else {
            return;
        };
        if let Ok((mut state, _)) = searches.get_mut(owner) {
            state.extend_selection_to_grapheme(hit.grapheme, hit.affinity);
        }
    }
}

/// Observer: a click that arrives without a recorded press
/// (headless path only, md-inputs WP-6/T18) places the caret under
/// the pointer, or selects word/paragraph on a double/triple click.
///
/// Real picking streams always precede a click with the press this
/// module already placed the caret for, and Bevy emits a trailing
/// click after a drag-select ends on the field; both cases are
/// recognised through [`Md3TextClickLatch`] ([`click_trails_recorded_press`])
/// and step aside. Click-only streams escalate through the latch
/// ([`effective_click_count`]) when Bevy's own multi-click `count`
/// stays at 1. Focus and the `Md3TextFieldTapped`/`Md3SearchTapped`
/// events stay with `on_text_input_click` in `interaction.rs`, which
/// runs for every click regardless of this observer; placement here
/// mirrors the press observer's focus/gates so a click without a
/// layout still focuses like a tap anywhere on the field.
#[allow(
    clippy::too_many_arguments,
    reason = "one pointer observer over the field/search states, their layouts, latch, and focus"
)]
pub(super) fn on_text_field_pointer_click_place(
    click: On<PointerClick>,
    native_editing: Option<Res<Md3NativeTextEditingEnabled>>,
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    clear_fields: Query<&Md3TextFieldClearButton>,
    clear_searches: Query<&Md3SearchClearButton>,
    panels: Query<(), Or<(With<Md3SearchViewPanel>, With<Md3SearchViewBarrier>)>>,
    natives: Query<(Entity, &Md3NativeTextInput)>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    values: Query<(
        &Md3NativeTextInput,
        Option<&TextLayoutInfo>,
        Option<&ComputedNode>,
        Option<&UiGlobalTransform>,
    )>,
    handles: Query<&SelectionHandle>,
    latches: Query<&Md3TextClickLatch>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary || native_active(native_editing.as_deref()) {
        return;
    }
    if is_selection_handle(click.original_event_target(), &handles) {
        return;
    }
    if press_is_action_or_panel(
        click.original_event_target(),
        &parents,
        &clear_fields,
        &clear_searches,
        &panels,
    ) {
        return;
    }
    let owner = click.entity;
    let now_secs = time.as_deref().map_or(0.0, Time::elapsed_secs_f64);
    let mut latch = latches.get(owner).copied().unwrap_or_default();
    if click_trails_recorded_press(latch, click.pointer.position, now_secs) {
        // The press (and any drag after it) already placed the
        // caret/selection for this gesture; consume the latch and
        // leave the result untouched.
        latch.press_seen = false;
        latch.press_dragged = false;
        store_latch(owner, latch, &mut commands);
        return;
    }
    let effective_count =
        effective_click_count(latch, click.pointer.position, now_secs, click.count);
    let rtl = theme_is_rtl(theme.as_deref());
    let placement = if let Ok((state, disabled)) = fields.get(owner) {
        if disabled.is_some() || !state.enabled {
            return;
        }
        let hit = state.can_select().then(|| {
            pointer_hit_directional(
                owner,
                grapheme_count(&state.display_text()),
                state.char_count(),
                click.pointer.position,
                &values,
                rtl,
            )
        });
        Placement::Field(hit.flatten())
    } else if let Ok((state, disabled)) = searches.get(owner) {
        if disabled.is_some() {
            return;
        }
        let hit = state.can_select().then(|| {
            pointer_hit_directional(
                owner,
                grapheme_count(&state.display_text()),
                state.char_count(),
                click.pointer.position,
                &values,
                rtl,
            )
        });
        Placement::Search(hit.flatten())
    } else {
        return;
    };
    let placed = match &placement {
        Placement::Field(hit) | Placement::Search(hit) => hit.is_some(),
    };
    if !placed {
        // No layout (or a refused placement): focus like the press
        // observer does, and leave the click latch untouched so a
        // later laid-out click is not escalated by this one.
        focus_click_owner(owner, &natives, &mut fields, &mut searches, &mut focus);
        return;
    }
    match placement {
        Placement::Field(hit) => {
            if let Ok((mut state, _)) = fields.get_mut(owner) {
                state.focused = true;
            }
            if let Some(focus) = focus.as_deref_mut() {
                focus_owner(owner, &natives, focus);
            }
            if let (Ok((mut state, _)), Some(hit)) = (fields.get_mut(owner), hit) {
                place_at_count(&mut state, hit, effective_count);
            }
        }
        Placement::Search(hit) => {
            if let Ok((mut state, _)) = searches.get_mut(owner) {
                state.set_focused(true);
            }
            if let Some(focus) = focus.as_deref_mut() {
                focus_owner(owner, &natives, focus);
            }
            if let (Ok((mut state, _)), Some(hit)) = (searches.get_mut(owner), hit) {
                place_at_count_search(&mut state, hit, effective_count);
            }
        }
    }
    arm_click_latch(
        &mut latch,
        click.pointer.position,
        now_secs,
        effective_count,
    );
    store_latch(owner, latch, &mut commands);
}

/// Focus-only handling for a click without a usable hit: mirrors
/// the press observer (state flag plus `InputFocus` on the native
/// mirror), without touching the click latch.
#[allow(
    clippy::too_many_arguments,
    reason = "one focus pass over both owner states and the focus resource"
)]
fn focus_click_owner(
    owner: Entity,
    natives: &Query<(Entity, &Md3NativeTextInput)>,
    fields: &mut Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    searches: &mut Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    focus: &mut Option<ResMut<InputFocus>>,
) {
    if let Ok((mut state, _)) = fields.get_mut(owner) {
        state.focused = true;
    } else if let Ok((mut state, _)) = searches.get_mut(owner) {
        state.set_focused(true);
    }
    if let Some(focus) = focus.as_deref_mut() {
        focus_owner(owner, natives, focus);
    }
}

/// Records a click-only placement in the latch: press half
/// consumed, click half armed at the effective count.
const fn arm_click_latch(latch: &mut Md3TextClickLatch, position: Vec2, now_secs: f64, count: u8) {
    latch.press_seen = false;
    latch.press_dragged = false;
    latch.click_position = position;
    latch.click_time_secs = now_secs;
    latch.click_count = count;
    latch.click_seen = true;
}

/// Applies one placed hit at a multi-click count to a text field
/// state (1 = caret, 2 = word, ≥3 = paragraph).
fn place_at_count(state: &mut Md3TextFieldState, hit: TextGlyphHit, count: u8) {
    state.selection_toolbar_override = None;
    if count >= 3 {
        state.select_paragraph_at(hit.grapheme);
    } else if count >= 2 {
        state.select_word_at(hit.grapheme);
    } else {
        state.set_cursor_grapheme_with_affinity(hit.grapheme, hit.affinity);
    }
}

/// [`place_at_count`] for a search bar state.
fn place_at_count_search(state: &mut Md3SearchState, hit: TextGlyphHit, count: u8) {
    if count >= 3 {
        state.select_paragraph_at(hit.grapheme);
    } else if count >= 2 {
        state.select_word_at(hit.grapheme);
    } else {
        state.set_cursor_grapheme_with_affinity(hit.grapheme, hit.affinity);
    }
}

/// The text field a tap belongs to: the nearest ancestor carrying
/// [`Md3TextFieldState`] within the shared ancestor budget.
/// `None` for taps outside every field.
fn tap_owner(
    entity: Entity,
    fields: &Query<(Entity, &Md3TextFieldState, Option<&Md3Disabled>)>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    let mut current = Some(entity);
    for _ in 0..MAX_ANCESTOR_WALK {
        let entity = current?;
        if fields.contains(entity) {
            return Some(entity);
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    None
}

/// Whether `focused` belongs to `owner` (the owner itself, its
/// native mirror, or any descendant) within the shared ancestor
/// budget — the tap-outside unfocus only clears focus the field
/// actually owns, never a neighbour's.
fn focus_belongs_to(
    focused: Entity,
    owner: Entity,
    parents: &Query<&ChildOf>,
    natives: &Query<&Md3NativeTextInput>,
) -> bool {
    if natives
        .get(focused)
        .is_ok_and(|native| native.owner == owner)
    {
        return true;
    }
    let mut current = Some(focused);
    for _ in 0..MAX_ANCESTOR_WALK {
        let Some(entity) = current else {
            return false;
        };
        if entity == owner {
            return true;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    false
}

/// Arms (or reads) the tap-down latch of `entity` (md-inputs
/// WP-28-1/MAT-25, Flutter `_hadFocusOnTapDown`): a hand-spawned
/// field without a latch component simply reads as unarmed and
/// keeps the live-focus behaviour.
fn arm_tap_outside_latch(
    entity: Entity,
    latches: &Query<&Md3TextClickLatch>,
    commands: &mut Commands,
) {
    if let Ok(latch) = latches.get(entity) {
        let mut latch = *latch;
        latch.tap_outside_armed = true;
        commands.entity(entity).insert(latch);
    }
}

/// Consumes the tap-down latch of `entity`, returning whether it
/// was armed.
fn consume_tap_outside_latch(
    entity: Entity,
    latches: &Query<&Md3TextClickLatch>,
    commands: &mut Commands,
) -> bool {
    let Ok(latch) = latches.get(entity) else {
        return false;
    };
    let armed = latch.tap_outside_armed;
    if armed {
        let mut latch = *latch;
        latch.tap_outside_armed = false;
        commands.entity(entity).insert(latch);
    }
    armed
}

/// Whether `target` sits inside an open menu popup that belongs
/// to `field`'s composite widget (md-inputs WP-28-1/MAT-25): a
/// dropdown menu is spawned beside its text field under the
/// dropdown root, so a press on a menu row is part of the field's
/// own gesture (Flutter's `TextFieldTapRegion` grouping) — it must
/// not unfocus the field (the dropdown focus watch would close
/// the menu before the row activates). The menu's parent subtree
/// containing the field is the composite test.
fn inside_open_menu_of_field(
    target: Entity,
    field: Entity,
    parents: &Query<&ChildOf>,
    menus: &Query<&Md3MenuState>,
) -> bool {
    let mut menu_parent = None;
    let mut current = Some(target);
    for _ in 0..MAX_ANCESTOR_WALK {
        let Some(entity) = current else {
            break;
        };
        if menus.get(entity).is_ok_and(Md3MenuState::is_open) {
            menu_parent = parents.get(entity).ok().map(ChildOf::parent);
            break;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    let Some(menu_parent) = menu_parent else {
        return false;
    };
    let mut current = Some(field);
    for _ in 0..MAX_ANCESTOR_WALK {
        let Some(entity) = current else {
            return false;
        };
        if entity == menu_parent {
            return true;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    false
}

/// Whether an outside press of `pointer_id` unfocuses the field on
/// `platform` (md-inputs WP-29-1/MAT-25; Flutter
/// `_EditableTextTapOutsideAction`, `editable_text.dart:6963-6989`):
/// desktop platforms unfocus for every pointer; mobile platforms keep
/// focus for touch (except mobile web) while mouse/stylus still
/// unfocus. `touch_profile` is the host's `Md3Theme` pointer hint
/// (`Some(true)` mobile, `Some(false)` desktop, `None` build platform).
/// The observer resolves `platform` through `Md3Theme::effective_target_platform`
/// (Flutter `ThemeData.platform`, md-inputs WP-30-1/MAT-34).
#[must_use]
pub(super) fn tap_outside_unfocus_gate(
    platform: Md3TargetPlatform,
    touch_profile: Option<bool>,
    pointer_id: PointerId,
) -> bool {
    let mobile = touch_profile.unwrap_or(matches!(
        platform,
        Md3TargetPlatform::Android | Md3TargetPlatform::Fuchsia | Md3TargetPlatform::Ios
    ));
    if !mobile {
        return true;
    }
    !pointer_id.is_touch() || cfg!(target_arch = "wasm32")
}

/// Whether a secondary tap selects the word and shows the toolbar
/// (macOS/iOS) rather than toggling the toolbar and only placing the
/// caret when unfocused (Linux/Windows/Android/Fuchsia; Flutter
/// `TextSelectionGestureDetector.onSecondaryTap`,
/// `widgets/text_selection.dart:2910-2933`).
#[must_use]
pub(super) const fn secondary_tap_selects_word(platform: Md3TargetPlatform) -> bool {
    matches!(platform, Md3TargetPlatform::Ios | Md3TargetPlatform::MacOs)
}

/// Global observer (md-inputs WP-6, re-audit MAT-03; md-inputs
/// WP-28-1/MAT-25): a primary/secondary press outside a focused
/// text field's subtree emits [`Md3TextFieldTapOutside`] on that
/// field — Flutter's `TextField.onTapOutside`
/// (`material/text_field.dart:307`), which only fires while the
/// field has focus — and then applies Flutter's default action
/// (`_EditableTextTapOutsideAction`, `editable_text.dart:6958-6989`):
/// on desktop (and for mouse/stylus on mobile) the field unfocuses,
/// unless `unfocus_on_tap_outside` is `false` (the host-supplied
/// `onTapOutside` escape hatch; the notification still fires); touch
/// on mobile keeps focus while still emitting the notifications
/// (WP-29-1/MAT-25 pointer-art/platform gate). The latch armed here
/// lets the tap-up notification survive the unfocus, exactly like
/// Flutter's `_hadFocusOnTapDown` (`editable_text.dart:5723-5745`).
///
/// Global observers run at every propagation level with the event
/// target rewritten to the current ancestor, so only the first
/// step — where the current target is still the pressed entity —
/// acts; propagation is left alone so owner observers further up
/// the tree still see the press.
pub(super) fn on_text_field_tap_outside(
    press: On<PointerPress>,
    theme: Option<Res<Md3Theme>>,
    mut focus: Option<ResMut<InputFocus>>,
    parents: Query<&ChildOf>,
    natives: Query<&Md3NativeTextInput>,
    fields: Query<(Entity, &Md3TextFieldState, Option<&Md3Disabled>)>,
    latches: Query<&Md3TextClickLatch>,
    menus: Query<&Md3MenuState>,
    mut commands: Commands,
) {
    if !matches!(
        press.button,
        PointerButton::Primary | PointerButton::Secondary
    ) || press.entity != press.original_event_target()
    {
        return;
    }
    let owner = tap_owner(press.entity, &fields, &parents);
    let focused_entity = focus.as_deref().and_then(InputFocus::get);
    let platform = theme.as_deref().map_or_else(
        Md3TargetPlatform::current,
        Md3Theme::effective_target_platform,
    );
    let unfocus_pointer = tap_outside_unfocus_gate(
        platform,
        theme
            .as_deref()
            .and_then(|theme| theme.preferred_touch_profile),
        press.pointer.id,
    );
    for (entity, state, disabled) in &fields {
        if state.focused
            && disabled.is_none()
            && Some(entity) != owner
            && !inside_open_menu_of_field(press.entity, entity, &parents, &menus)
        {
            commands.trigger(Md3TextFieldTapOutside { entity });
            arm_tap_outside_latch(entity, &latches, &mut commands);
            if state.unfocus_on_tap_outside
                && unfocus_pointer
                && focused_entity
                    .is_some_and(|focused| focus_belongs_to(focused, entity, &parents, &natives))
                && let Some(focus) = focus.as_deref_mut()
            {
                focus.clear();
            }
        }
    }
}

/// Global observer (md-inputs WP-6, re-audit MAT-03; md-inputs
/// WP-28-1/MAT-25): the tap-up counterpart of
/// [`on_text_field_tap_outside`] — a primary/secondary release
/// outside a text field's subtree emits
/// [`Md3TextFieldTapUpOutside`] on that field (Flutter's
/// `onTapUpOutside`) when the field held focus at the preceding
/// outside tap-down (the latch) or still holds it. Notification
/// only (Flutter's tap-up default is a no-op), first propagation
/// step only, exactly like the press observer.
pub(super) fn on_text_field_tap_up_outside(
    release: On<PointerRelease>,
    parents: Query<&ChildOf>,
    fields: Query<(Entity, &Md3TextFieldState, Option<&Md3Disabled>)>,
    latches: Query<&Md3TextClickLatch>,
    menus: Query<&Md3MenuState>,
    mut commands: Commands,
) {
    if !matches!(
        release.button,
        PointerButton::Primary | PointerButton::Secondary
    ) || release.entity != release.original_event_target()
    {
        return;
    }
    let owner = tap_owner(release.entity, &fields, &parents);
    for (entity, state, disabled) in &fields {
        if disabled.is_some()
            || Some(entity) == owner
            || inside_open_menu_of_field(release.entity, entity, &parents, &menus)
        {
            continue;
        }
        let armed = consume_tap_outside_latch(entity, &latches, &mut commands);
        if state.focused || armed {
            commands.trigger(Md3TextFieldTapUpOutside { entity });
        }
    }
}

/// Observer: a secondary press on the field (md-inputs
/// WP-28-1/29-1/MAT-25; Flutter `onSecondaryTapDown`/`onSecondaryTap`,
/// `text_selection.dart:2910-2955`) focuses the field and applies
/// Flutter's platform split: macOS/iOS selects the word when the tap
/// lands outside the selection (or the field was unfocused) and shows
/// the toolbar; Linux/Windows/Android/Fuchsia only place the caret
/// when the field was unfocused (`selectPosition`) and toggle the
/// toolbar, including over a collapsed caret at the press point. The
/// default-on anchored toolbar portal follows the resulting selection
/// or explicit visibility override. The platform split resolves
/// `Md3Theme::effective_target_platform` (Flutter `ThemeData.platform`,
/// md-inputs WP-30-1/MAT-34) so web hosts can override the compile-target
/// fallback. Unlike the primary press observer
/// this runs in both editing modes: the native plugin does not own
/// secondary presses, and the Material state placement mirrors into
/// its buffer. The [`Md3TextFieldSecondaryTap`] event carries the
/// press position for host context menus.
#[allow(
    clippy::too_many_arguments,
    reason = "one pointer observer over the field state, its layout, and focus (secondary counterpart of the primary press observer)"
)]
pub(super) fn on_text_field_secondary_press(
    press: On<PointerPress>,
    theme: Option<Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    clear_fields: Query<&Md3TextFieldClearButton>,
    clear_searches: Query<&Md3SearchClearButton>,
    panels: Query<(), Or<(With<Md3SearchViewPanel>, With<Md3SearchViewBarrier>)>>,
    natives: Query<(Entity, &Md3NativeTextInput)>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    values: Query<(
        &Md3NativeTextInput,
        Option<&TextLayoutInfo>,
        Option<&ComputedNode>,
        Option<&UiGlobalTransform>,
    )>,
    handles: Query<&SelectionHandle>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    if press.button != PointerButton::Secondary {
        return;
    }
    if is_selection_handle(press.original_event_target(), &handles) {
        return;
    }
    if press_is_action_or_panel(
        press.original_event_target(),
        &parents,
        &clear_fields,
        &clear_searches,
        &panels,
    ) {
        return;
    }
    let owner = press.entity;
    let rtl = theme_is_rtl(theme.as_deref());
    let (was_focused, selection, hit) = {
        let Ok((state, disabled)) = fields.get(owner) else {
            return;
        };
        if disabled.is_some() || !state.enabled {
            return;
        }
        let hit = state.can_select().then(|| {
            pointer_hit_directional(
                owner,
                grapheme_count(&state.display_text()),
                state.char_count(),
                press.pointer.position,
                &values,
                rtl,
            )
        });
        (
            state.focused,
            state.selection_grapheme_range(),
            hit.flatten(),
        )
    };
    // Focus first (synchronously, like the primary press) so the
    // visual sync sees no focus edge and `selectAllOnFocus` cannot
    // overwrite this placement.
    if let Ok((mut state, _)) = fields.get_mut(owner) {
        state.focused = true;
    }
    if let Some(focus) = focus.as_deref_mut() {
        focus_owner(owner, &natives, focus);
    }
    if let Ok((mut state, _)) = fields.get_mut(owner)
        && state.can_select()
    {
        let platform = theme.as_deref().map_or_else(
            Md3TargetPlatform::current,
            Md3Theme::effective_target_platform,
        );
        let select_word = secondary_tap_selects_word(platform);
        let on_selection = selection.is_some_and(|(start, end)| {
            hit.is_some_and(|hit| hit.grapheme >= start && hit.grapheme <= end)
        });
        if select_word {
            if let Some(hit) = hit
                && (!was_focused || !on_selection)
            {
                state.select_word_at(hit.grapheme);
            }
            state.selection_toolbar_override = Some(true);
        } else {
            if let Some(hit) = hit
                && !was_focused
            {
                state.set_cursor_grapheme_with_affinity(hit.grapheme, hit.affinity);
            }
            let was_open = state.selection_toolbar_open();
            state.selection_toolbar_override = Some(!was_open);
        }
    }
    commands.trigger(Md3TextFieldSecondaryTap {
        entity: owner,
        position: press.pointer.position,
    });
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        reason = "assertions on just-spawned fixture entities"
    )]

    use super::super::Md3TextInputsPlugin;
    use super::super::markers::Md3NativeTextInput;
    use super::super::search_state::Md3SearchState;
    use super::super::text_state::Md3TextFieldState;
    use crate::foundations::theme::Md3Theme;
    use bevy::app::App;
    use bevy::asset::AssetId;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::ecs::entity::Entity;
    use bevy::input_focus::InputFocus;
    use bevy::math::{Rect, Vec2};
    use bevy::picking::backend::HitData;
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use bevy::prelude::MinimalPlugins;
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};
    use bevy::ui::{ComputedNode, Node, UiGlobalTransform};
    use bevy_ui_foundation::TextAffinity;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(Md3TextInputsPlugin);
        app
    }

    fn pointer(position: Vec2) -> bevy::picking::events::Pointer {
        bevy::picking::events::Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position,
            },
        )
    }

    fn press(app: &mut App, owner: Entity, position: Vec2, count: u8) {
        app.world_mut()
            .trigger(bevy::picking::events::PointerPress {
                entity: owner,
                pointer: pointer(position),
                button: PointerButton::Primary,
                hit: HitData::new(owner, 0.0, None, None),
                count,
            });
        app.update();
    }

    fn drag(app: &mut App, owner: Entity, position: Vec2) {
        app.world_mut().trigger(bevy::picking::events::PointerDrag {
            entity: owner,
            pointer: pointer(position),
            button: PointerButton::Primary,
            distance: Vec2::ZERO,
            delta: Vec2::ZERO,
        });
        app.update();
    }

    fn click(app: &mut App, owner: Entity, position: Vec2, count: u8) {
        app.world_mut()
            .trigger(bevy::picking::events::PointerClick {
                entity: owner,
                pointer: pointer(position),
                button: PointerButton::Primary,
                hit: HitData::new(owner, 0.0, None, None),
                duration: std::time::Duration::ZERO,
                count,
            });
        app.update();
    }

    /// Click variant without a frame: the observer runs
    /// synchronously on trigger and the world flush applies its
    /// latch write, so `Time` only moves when a test advances it.
    fn click_raw(app: &mut App, owner: Entity, position: Vec2, count: u8) {
        app.world_mut()
            .trigger(bevy::picking::events::PointerClick {
                entity: owner,
                pointer: pointer(position),
                button: PointerButton::Primary,
                hit: HitData::new(owner, 0.0, None, None),
                duration: std::time::Duration::ZERO,
                count,
            });
        app.world_mut().flush();
    }

    /// Spawns a text field under a fresh parent and returns
    /// `(owner, native value entity)`.
    fn spawn_field(
        app: &mut App,
        field: &super::super::text_field::Md3TextField,
    ) -> (Entity, Entity) {
        let theme = Md3Theme::default();
        let root = app.world_mut().spawn(Node::default()).id();
        let mut owner = Entity::PLACEHOLDER;
        {
            let mut commands = app.world_mut().commands();
            commands.entity(root).with_children(|child| {
                owner = field.spawn(child, &theme);
            });
        }
        app.world_mut().flush();
        let value = app
            .world_mut()
            .query::<(Entity, &Md3NativeTextInput)>()
            .iter(app.world())
            .find(|(_, native)| native.owner == owner)
            .map_or(Entity::PLACEHOLDER, |(entity, _)| entity);
        (owner, value)
    }

    /// Synthetic one-line layout: `count` glyphs of 10px in a
    /// `count*10` x 20 box, centres at `(i + 0.5) * 10` (the Cupertino
    /// fixture shape), so pointer placement is deterministic headless.
    fn insert_line_layout(app: &mut App, value: Entity, count: usize) {
        let width = bevy_ui_foundation::numeric::usize_to_f32(count) * 10.0;
        let layout = TextLayoutInfo {
            scale_factor: 1.0,
            glyphs: (0..count)
                .map(|index| PositionedGlyph {
                    position: Vec2::new(
                        (bevy_ui_foundation::numeric::usize_to_f32(index) + 0.5) * 10.0,
                        10.0,
                    ),
                    atlas_info: GlyphAtlasInfo {
                        texture: AssetId::default(),
                        rect: Rect::new(0.0, 0.0, 10.0, 20.0),
                        offset: Vec2::ZERO,
                        is_alpha_mask: false,
                    },
                    section_index: 0,
                    line_index: 0,
                })
                .collect(),
            size: Vec2::new(width, 20.0),
            ..TextLayoutInfo::default()
        };
        insert_layout(app, value, layout, Vec2::new(width, 20.0));
    }

    /// RTL mirror of [`insert_line_layout`]: glyphs stored
    /// logical-first with descending centres (105, 95, ..., 5 for
    /// 11 glyphs), as a shaped RTL line lays out.
    fn insert_rtl_line_layout(app: &mut App, value: Entity, count: usize) {
        let width = bevy_ui_foundation::numeric::usize_to_f32(count) * 10.0;
        let layout = TextLayoutInfo {
            scale_factor: 1.0,
            glyphs: (0..count)
                .map(|index| PositionedGlyph {
                    position: Vec2::new(
                        (bevy_ui_foundation::numeric::usize_to_f32(index) + 0.5)
                            .mul_add(-10.0, width),
                        10.0,
                    ),
                    atlas_info: GlyphAtlasInfo {
                        texture: AssetId::default(),
                        rect: Rect::new(0.0, 0.0, 10.0, 20.0),
                        offset: Vec2::ZERO,
                        is_alpha_mask: false,
                    },
                    section_index: 0,
                    line_index: 0,
                })
                .collect(),
            size: Vec2::new(width, 20.0),
            ..TextLayoutInfo::default()
        };
        insert_layout(app, value, layout, Vec2::new(width, 20.0));
    }

    /// Layout present but glyph-less (headless host before the
    /// first shaping pass): the hit falls back to the proportional
    /// content-width mapping over `size`.
    fn insert_fallback_layout(app: &mut App, value: Entity, size: Vec2) {
        let layout = TextLayoutInfo {
            scale_factor: 1.0,
            ..TextLayoutInfo::default()
        };
        insert_layout(app, value, layout, size);
    }

    /// Synthetic two-line layout for "aaaabbbb" (4 glyphs per line,
    /// centres 5/15/25/35, lines at y=10 and y=30 in a 40x40 box).
    fn insert_wrapped_layout(app: &mut App, value: Entity) {
        let glyph = |line_index: u32, x: f32, y: f32| PositionedGlyph {
            position: Vec2::new(x, y),
            atlas_info: GlyphAtlasInfo {
                texture: AssetId::default(),
                rect: Rect::new(0.0, 0.0, 10.0, 20.0),
                offset: Vec2::ZERO,
                is_alpha_mask: false,
            },
            section_index: 0,
            line_index,
        };
        let mut glyphs: Vec<PositionedGlyph> = (0..4)
            .map(|index| {
                glyph(
                    0,
                    bevy_ui_foundation::numeric::usize_to_f32(index).mul_add(10.0, 5.0),
                    10.0,
                )
            })
            .collect();
        glyphs.extend((0..4).map(|index| {
            glyph(
                1,
                bevy_ui_foundation::numeric::usize_to_f32(index).mul_add(10.0, 5.0),
                30.0,
            )
        }));
        let layout = TextLayoutInfo {
            scale_factor: 1.0,
            glyphs,
            size: Vec2::new(40.0, 40.0),
            ..TextLayoutInfo::default()
        };
        insert_layout(app, value, layout, Vec2::new(40.0, 40.0));
    }

    fn insert_layout(app: &mut App, value: Entity, layout: TextLayoutInfo, size: Vec2) {
        let computed = ComputedNode {
            size,
            content_size: size,
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        };
        app.world_mut().entity_mut(value).insert((
            layout,
            computed,
            UiGlobalTransform::from_translation(size * 0.5),
        ));
    }

    fn field_state(app: &App, owner: Entity) -> Md3TextFieldState {
        app.world().get::<Md3TextFieldState>(owner).unwrap().clone()
    }

    /// WP-6/T14 (Flutter `editable_text.dart:1668-1678` tap-to-caret,
    /// drag-select, `text_selection.dart:2958-2970` double-tap word,
    /// `:3083` triple-tap paragraph): the headless Md3 press/drag
    /// path mirrors the Cupertino fixture outcomes byte for byte.
    #[test]
    fn pointer_press_places_caret_drag_extends_double_and_triple_select() {
        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("hello world"),
        );
        insert_line_layout(&mut app, value, 11);

        // Press at x=65: six glyph centres (5..55) are left of it.
        press(&mut app, owner, Vec2::new(65.0, 10.0), 1);
        let state = field_state(&app, owner);
        assert!(state.focused, "press focuses the field");
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(value),
            "press focuses the native mirror like the click observer"
        );
        assert_eq!(state.cursor, 6, "press places the caret under the pointer");
        assert_eq!(state.caret_affinity(), TextAffinity::Downstream);
        assert_eq!(state.selection, None);

        // Drag to x=25: two centres left of it; selection spans anchor 6.
        drag(&mut app, owner, Vec2::new(25.0, 10.0));
        let state = field_state(&app, owner);
        assert_eq!(state.selection, Some((2, 6)));
        assert_eq!(state.selected_text(), Some("llo "));

        // Double press at x=95 selects the word there ("world").
        press(&mut app, owner, Vec2::new(95.0, 10.0), 2);
        let state = field_state(&app, owner);
        assert_eq!(state.selection, Some((6, 11)));
        assert_eq!(state.selected_text(), Some("world"));

        // Triple press selects the paragraph (the whole single-line value).
        press(&mut app, owner, Vec2::new(55.0, 10.0), 3);
        let state = field_state(&app, owner);
        assert_eq!(state.selection, Some((0, 11)));
        assert_eq!(state.selected_text(), Some("hello world"));
    }

    /// Regression: dragging with a secondary or middle button held
    /// must not extend the selection, clear
    /// `selection_toolbar_override`, or mark the click latch dragged
    /// — only a primary drag-select does (mirrors the press/click
    /// button gates).
    #[test]
    fn non_primary_drag_does_not_extend_selection_or_drag_latch() {
        use super::super::markers::Md3TextClickLatch;

        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("hello world"),
        );
        insert_line_layout(&mut app, value, 11);

        // Primary press anchors the caret at grapheme 6.
        press(&mut app, owner, Vec2::new(65.0, 10.0), 1);
        app.world_mut()
            .get_mut::<Md3TextFieldState>(owner)
            .unwrap()
            .selection_toolbar_override = Some(true);

        for button in [PointerButton::Secondary, PointerButton::Middle] {
            app.world_mut().trigger(bevy::picking::events::PointerDrag {
                entity: owner,
                pointer: pointer(Vec2::new(25.0, 10.0)),
                button,
                distance: Vec2::ZERO,
                delta: Vec2::ZERO,
            });
            app.update();
            let state = field_state(&app, owner);
            assert_eq!(
                state.selection, None,
                "{button:?} drag must not extend the selection"
            );
            assert_eq!(state.cursor, 6, "{button:?} drag must not move the caret");
            assert_eq!(
                state.selection_toolbar_override,
                Some(true),
                "{button:?} drag must not clear the toolbar override"
            );
            let latch = app.world().get::<Md3TextClickLatch>(owner).unwrap();
            assert!(
                !latch.press_dragged,
                "{button:?} drag must not mark the click latch dragged"
            );
        }
    }

    /// WP-6/TXT-12: a press past the last glyph of a soft-wrapped
    /// line lands upstream (end of the preceding line), not
    /// downstream at the next line's start.
    #[test]
    fn pointer_press_at_soft_wrap_lands_upstream() {
        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("aaaabbbb"),
        );
        insert_wrapped_layout(&mut app, value);
        press(&mut app, owner, Vec2::new(38.0, 10.0), 1);
        let state = field_state(&app, owner);
        assert_eq!(state.cursor, 4, "caret at the wrap boundary grapheme");
        assert_eq!(
            state.caret_affinity(),
            TextAffinity::Upstream,
            "the boundary belongs to the preceding line"
        );
    }

    /// WP-6 gates: read-only fields still place/select (navigation),
    /// read-only obscured fields refuse placement but focus, and
    /// disabled fields ignore the press entirely (WP-3/T24 policy).
    #[test]
    fn pointer_gates_read_only_obscured_and_disabled() {
        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("")
                .value("hello world")
                .read_only(true),
        );
        insert_line_layout(&mut app, value, 11);
        press(&mut app, owner, Vec2::new(65.0, 10.0), 1);
        assert_eq!(
            field_state(&app, owner).cursor,
            6,
            "read-only caret placement"
        );
        drag(&mut app, owner, Vec2::new(25.0, 10.0));
        assert_eq!(
            field_state(&app, owner).selection,
            Some((2, 6)),
            "read-only drag selection"
        );

        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("")
                .value("hello world")
                .read_only(true)
                .obscure_text(true),
        );
        insert_line_layout(&mut app, value, 11);
        press(&mut app, owner, Vec2::new(65.0, 10.0), 1);
        let state = field_state(&app, owner);
        assert!(state.focused, "read-only obscured still focuses on tap");
        assert_eq!(state.cursor, 11, "read-only obscured refuses placement");
        assert_eq!(state.selection, None);

        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("")
                .value("hello world")
                .disabled(true),
        );
        insert_line_layout(&mut app, value, 11);
        press(&mut app, owner, Vec2::new(65.0, 10.0), 1);
        let state = field_state(&app, owner);
        assert!(!state.focused, "disabled ignores the press");
        assert_eq!(state.cursor, 11);
    }

    /// WP-6 native gate: with `TextInputPlugin` installed
    /// (`NativeTextInputActive`), the headless observers step aside
    /// and Bevy owns pointer placement — no double caret.
    ///
    /// The triggers run without a frame on purpose: forcing the
    /// probe resource without the plugin itself leaves the native
    /// buffer unapplied, and the frame sync would project that
    /// buffer's caret back — unrelated to the observer behaviour
    /// pinned here (the observers run synchronously on trigger).
    #[test]
    fn pointer_observers_step_aside_when_native_editing_active() {
        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("hello world"),
        );
        insert_line_layout(&mut app, value, 11);
        app.world_mut()
            .insert_resource(bevy_ui_foundation::NativeTextInputActive(true));
        app.world_mut()
            .trigger(bevy::picking::events::PointerPress {
                entity: owner,
                pointer: pointer(Vec2::new(65.0, 10.0)),
                button: PointerButton::Primary,
                hit: HitData::new(owner, 0.0, None, None),
                count: 1,
            });
        app.world_mut().trigger(bevy::picking::events::PointerDrag {
            entity: owner,
            pointer: pointer(Vec2::new(25.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::ZERO,
            delta: Vec2::ZERO,
        });
        let state = field_state(&app, owner);
        assert!(!state.focused, "native path owns the press");
        assert_eq!(state.cursor, 11, "no headless caret placement");
        assert_eq!(state.selection, None);
    }

    /// WP-6/T14 search parity: the same press/drag placement works
    /// on the search bar's query entity.
    #[test]
    fn search_pointer_press_and_drag_place_selection() {
        let mut app = test_app();
        let theme = Md3Theme::default();
        let root = app.world_mut().spawn(Node::default()).id();
        let mut owner = Entity::PLACEHOLDER;
        {
            let mut commands = app.world_mut().commands();
            commands.entity(root).with_children(|child| {
                owner = super::super::search_bar::Md3Search::new()
                    .query("hello world")
                    .spawn(child, &theme);
            });
        }
        app.world_mut().flush();
        let value = app
            .world_mut()
            .query::<(Entity, &Md3NativeTextInput)>()
            .iter(app.world())
            .find(|(_, native)| native.owner == owner)
            .map_or(Entity::PLACEHOLDER, |(entity, _)| entity);
        insert_line_layout(&mut app, value, 11);

        press(&mut app, owner, Vec2::new(65.0, 10.0), 1);
        let state = app.world().get::<Md3SearchState>(owner).unwrap();
        assert!(state.focused, "press focuses the search bar");
        assert_eq!(state.cursor, 6, "press places the caret under the pointer");
        drag(&mut app, owner, Vec2::new(25.0, 10.0));
        let state = app.world().get::<Md3SearchState>(owner).unwrap();
        assert_eq!(state.selection, Some((2, 6)));
        assert_eq!(state.selected_text(), Some("llo "));
    }

    /// WP-6/T18 pure latch arithmetic: click escalation inside
    /// Flutter's 300 ms / 100 dp double-tap window, expiry outside
    /// it, reported-count precedence, and press-trailing detection.
    #[test]
    fn click_latch_helpers_escalate_expire_and_detect_trailing_press() {
        use super::super::markers::Md3TextClickLatch;
        let click_latch = Md3TextClickLatch {
            click_seen: true,
            click_position: Vec2::new(50.0, 10.0),
            click_time_secs: 1.0,
            click_count: 1,
            ..Md3TextClickLatch::default()
        };
        assert_eq!(
            super::effective_click_count(click_latch, Vec2::new(60.0, 10.0), 1.2, 1),
            2,
            "second click inside the double-tap window escalates"
        );
        assert_eq!(
            super::effective_click_count(click_latch, Vec2::new(60.0, 10.0), 2.0, 1),
            1,
            "past kDoubleTapTimeout (300 ms) the count resets"
        );
        assert_eq!(
            super::effective_click_count(click_latch, Vec2::new(500.0, 10.0), 1.2, 1),
            1,
            "past kDoubleTapSlop (100 dp) the count resets"
        );
        assert_eq!(
            super::effective_click_count(click_latch, Vec2::new(60.0, 10.0), 1.2, 3),
            3,
            "a reported multi-click count wins over the latch"
        );

        let press_latch = Md3TextClickLatch {
            press_seen: true,
            press_position: Vec2::new(50.0, 10.0),
            press_time_secs: 1.0,
            ..Md3TextClickLatch::default()
        };
        assert!(
            super::click_trails_recorded_press(press_latch, Vec2::new(52.0, 10.0), 1.1),
            "a click at the press spot trails the press"
        );
        assert!(
            !super::click_trails_recorded_press(press_latch, Vec2::new(80.0, 10.0), 1.1),
            "a far click is a new gesture, not the press trailing click"
        );
        let dragged_latch = Md3TextClickLatch {
            press_dragged: true,
            ..press_latch
        };
        assert!(
            super::click_trails_recorded_press(dragged_latch, Vec2::new(80.0, 10.0), 1.1),
            "the trailing click of a drag-select trails anywhere"
        );
        assert!(
            !super::click_trails_recorded_press(dragged_latch, Vec2::new(80.0, 10.0), 3.0),
            "a stale press latch expires"
        );
    }

    /// WP-6/T18: a click stream without presses (headless drivers
    /// triggering `PointerClick` directly) places the caret, and a
    /// second quick click — even with a reported count of 1 —
    /// selects the word through the latch; a reported triple click
    /// selects the paragraph.
    #[test]
    fn click_only_places_caret_double_click_selects_word_triple_paragraph() {
        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("hello world"),
        );
        insert_line_layout(&mut app, value, 11);

        click_raw(&mut app, owner, Vec2::new(65.0, 10.0), 1);
        let state = field_state(&app, owner);
        assert!(state.focused, "click focuses the field");
        assert_eq!(
            state.cursor, 6,
            "single click places the caret under the pointer"
        );
        assert_eq!(state.selection, None);

        // Second click 30 dp to the right, reported count still 1:
        // the latch escalates to a word selection at the new spot.
        click_raw(&mut app, owner, Vec2::new(95.0, 10.0), 1);
        let state = field_state(&app, owner);
        assert_eq!(state.selection, Some((6, 11)));
        assert_eq!(state.selected_text(), Some("world"));

        click(&mut app, owner, Vec2::new(55.0, 10.0), 3);
        let state = field_state(&app, owner);
        assert_eq!(state.selection, Some((0, 11)));
        assert_eq!(state.selected_text(), Some("hello world"));
    }

    /// WP-6/T18: two click-only placements farther apart than
    /// Flutter's double-tap timeout do not escalate.
    #[test]
    fn click_only_escalation_expires_after_double_tap_timeout() {
        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("hello world"),
        );
        insert_line_layout(&mut app, value, 11);

        click_raw(&mut app, owner, Vec2::new(65.0, 10.0), 1);
        app.world_mut()
            .resource_mut::<bevy::time::Time>()
            .advance_by(std::time::Duration::from_secs(1));
        click_raw(&mut app, owner, Vec2::new(65.0, 10.0), 1);
        let state = field_state(&app, owner);
        assert_eq!(state.cursor, 6, "the late click is a plain caret placement");
        assert_eq!(state.selection, None, "no word selection after the timeout");
    }

    /// WP-6/T18 dedupe: the trailing click of a press — and of a
    /// drag-select — must not re-place or collapse what the
    /// press/drag observers already put in place.
    #[test]
    fn trailing_click_after_press_and_drag_keeps_placement() {
        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("hello world"),
        );
        insert_line_layout(&mut app, value, 11);

        press(&mut app, owner, Vec2::new(65.0, 10.0), 1);
        click(&mut app, owner, Vec2::new(65.0, 10.0), 1);
        let state = field_state(&app, owner);
        assert_eq!(state.cursor, 6, "trailing click leaves the press caret");
        assert_eq!(state.selection, None);

        drag(&mut app, owner, Vec2::new(25.0, 10.0));
        assert_eq!(field_state(&app, owner).selection, Some((2, 6)));

        // Bevy emits this trailing click after the drag ends on the
        // field; it must not collapse the drag selection to a caret
        // at the release position.
        click(&mut app, owner, Vec2::new(25.0, 10.0), 1);
        let state = field_state(&app, owner);
        assert_eq!(state.selection, Some((2, 6)));
        assert_eq!(state.selected_text(), Some("llo "));
    }

    /// WP-6/T18 native gate for the click path: with the native
    /// pipeline active the click placement observer steps aside
    /// (mirrors the press gate above; no frame, so the native sync
    /// cannot project a transient buffer caret back).
    #[test]
    fn click_observer_steps_aside_when_native_editing_active() {
        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("hello world"),
        );
        insert_line_layout(&mut app, value, 11);
        app.world_mut()
            .insert_resource(bevy_ui_foundation::NativeTextInputActive(true));
        app.world_mut()
            .trigger(bevy::picking::events::PointerClick {
                entity: owner,
                pointer: pointer(Vec2::new(65.0, 10.0)),
                button: PointerButton::Primary,
                hit: HitData::new(owner, 0.0, None, None),
                duration: std::time::Duration::ZERO,
                count: 2,
            });
        let state = field_state(&app, owner);
        assert_eq!(state.cursor, 11, "no headless caret placement");
        assert_eq!(state.selection, None, "no headless word selection");
    }

    /// WP-6/T18 search parity for the click-only path.
    #[test]
    fn search_click_only_places_caret() {
        let mut app = test_app();
        let theme = Md3Theme::default();
        let root = app.world_mut().spawn(Node::default()).id();
        let mut owner = Entity::PLACEHOLDER;
        {
            let mut commands = app.world_mut().commands();
            commands.entity(root).with_children(|child| {
                owner = super::super::search_bar::Md3Search::new()
                    .query("hello world")
                    .spawn(child, &theme);
            });
        }
        app.world_mut().flush();
        let value = app
            .world_mut()
            .query::<(Entity, &Md3NativeTextInput)>()
            .iter(app.world())
            .find(|(_, native)| native.owner == owner)
            .map_or(Entity::PLACEHOLDER, |(entity, _)| entity);
        insert_line_layout(&mut app, value, 11);

        click(&mut app, owner, Vec2::new(65.0, 10.0), 1);
        let state = app.world().get::<Md3SearchState>(owner).unwrap();
        assert!(state.focused, "click focuses the search bar");
        assert_eq!(state.cursor, 6, "click places the caret under the pointer");
        assert_eq!(state.selection, None);
    }

    /// WP-6/T18 RTL: a shaped RTL line (glyphs stored logical-first,
    /// descending x) maps a tap near the right edge to the logical
    /// start and a tap near the left edge to the logical end.
    #[test]
    fn pointer_press_rtl_glyphs_mirror_to_logical_order() {
        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("hello world"),
        );
        insert_rtl_line_layout(&mut app, value, 11);

        // One glyph centre (105) is right of x=100: boundary 1.
        press(&mut app, owner, Vec2::new(100.0, 10.0), 1);
        assert_eq!(
            field_state(&app, owner).cursor,
            1,
            "right-edge tap is the logical start under RTL"
        );

        // Every centre except the leftmost (5) is right of x=10.
        press(&mut app, owner, Vec2::new(10.0, 10.0), 1);
        assert_eq!(
            field_state(&app, owner).cursor,
            10,
            "left-edge tap is near the logical end under RTL"
        );
    }

    /// WP-6/T18 RTL fallback: without glyphs the proportional
    /// content-width mapping mirrors under an RTL theme (tap near
    /// the right edge lands near the logical start) and stays
    /// left-to-right without one.
    #[test]
    fn pointer_press_rtl_fallback_mirrors_without_glyphs() {
        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("hello world"),
        );
        insert_fallback_layout(&mut app, value, Vec2::new(110.0, 20.0));
        // x=90 of 110: LTR fraction 9/11 rounds to grapheme 9.
        press(&mut app, owner, Vec2::new(90.0, 10.0), 1);
        assert_eq!(field_state(&app, owner).cursor, 9, "LTR fallback baseline");

        let (rtl_owner, rtl_value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("hello world"),
        );
        insert_fallback_layout(&mut app, rtl_value, Vec2::new(110.0, 20.0));
        let mut theme = Md3Theme::default();
        theme.set_direction(crate::foundations::theme::LayoutDirection::Rtl);
        app.world_mut().insert_resource(theme);
        press(&mut app, rtl_owner, Vec2::new(90.0, 10.0), 1);
        assert_eq!(
            field_state(&app, rtl_owner).cursor,
            2,
            "RTL fallback mirrors the fraction (11 - 9)"
        );
    }

    /// WP-6/MAT-03: tap-outside/-up-outside fire only for the
    /// focused field, and only for presses outside its subtree.
    #[test]
    fn tap_outside_emits_only_for_focused_field() {
        use std::sync::{Arc, Mutex};

        use bevy::ecs::observer::On;

        use super::super::selection::{Md3TextFieldTapOutside, Md3TextFieldTapUpOutside};

        let mut app = test_app();
        let (owner, _) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("hello"),
        );
        let outside = app.world_mut().spawn(Node::default()).id();

        let downs: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
        let ups: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&downs);
        app.world_mut()
            .add_observer(move |event: On<Md3TextFieldTapOutside>| {
                sink.lock().unwrap().push(event.entity);
            });
        let sink = Arc::clone(&ups);
        app.world_mut()
            .add_observer(move |event: On<Md3TextFieldTapUpOutside>| {
                sink.lock().unwrap().push(event.entity);
            });

        let press_outside = |app: &mut App| {
            app.world_mut()
                .trigger(bevy::picking::events::PointerPress {
                    entity: outside,
                    pointer: pointer(Vec2::new(300.0, 300.0)),
                    button: PointerButton::Primary,
                    hit: HitData::new(outside, 0.0, None, None),
                    count: 1,
                });
            app.update();
        };

        // Unfocused: no emission.
        press_outside(&mut app);
        assert!(
            downs.lock().unwrap().is_empty(),
            "unfocused field stays silent"
        );

        // Focus through `InputFocus` (the real source the visual
        // sync mirrors into the state each frame), not the flag.
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(owner, bevy::input_focus::FocusCause::Pressed);
        app.update();
        assert!(
            app.world().get::<Md3TextFieldState>(owner).unwrap().focused,
            "focus sync mirrors InputFocus into the state"
        );
        press_outside(&mut app);
        assert_eq!(
            *downs.lock().unwrap(),
            vec![owner],
            "press outside emits once"
        );

        app.world_mut()
            .trigger(bevy::picking::events::PointerRelease {
                entity: outside,
                pointer: pointer(Vec2::new(300.0, 300.0)),
                button: PointerButton::Primary,
                hit: HitData::new(outside, 0.0, None, None),
            });
        app.update();
        assert_eq!(
            *ups.lock().unwrap(),
            vec![owner],
            "release outside emits once"
        );

        // A press on the field itself is inside: no new emission.
        press(&mut app, owner, Vec2::new(10.0, 10.0), 1);
        assert_eq!(downs.lock().unwrap().len(), 1, "inside press stays silent");
    }

    fn secondary_press(app: &mut App, owner: Entity, position: Vec2) {
        app.world_mut()
            .trigger(bevy::picking::events::PointerPress {
                entity: owner,
                pointer: pointer(position),
                button: PointerButton::Secondary,
                hit: HitData::new(owner, 0.0, None, None),
                count: 1,
            });
        app.update();
    }

    /// WP-28-1/29-1/MAT-25 (Flutter `onSecondaryTap`,
    /// `text_selection.dart:2910-2933`): on Linux/Windows (the test
    /// host) an unfocused field takes the caret at the secondary tap
    /// (`selectPosition`) and the toolbar toggles open; a focused
    /// field keeps its selection and the next secondary tap toggles
    /// the toolbar closed. macOS/iOS `selectWord` behavior is pinned
    /// by `secondary_tap_platform_split_matches_flutter`.
    #[test]
    fn secondary_press_places_caret_then_toggles_toolbar() {
        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("").value("hello world"),
        );
        insert_line_layout(&mut app, value, 11);

        // Unfocused: caret lands under the tap (x=65 -> grapheme 6)
        // and the toolbar opens over the collapsed caret.
        secondary_press(&mut app, owner, Vec2::new(65.0, 10.0));
        let state = field_state(&app, owner);
        assert!(state.focused, "secondary press focuses the field");
        assert_eq!(state.cursor, 6, "unfocused secondary tap places the caret");
        assert_eq!(state.selection, None);
        assert!(
            state.selection_toolbar_open(),
            "Linux/Windows toggleToolbar opens over a collapsed caret"
        );

        // Focused on Linux: only the toolbar toggles; no word selection.
        secondary_press(&mut app, owner, Vec2::new(95.0, 10.0));
        let state = field_state(&app, owner);
        assert_eq!(state.selection, None, "Linux/Windows never selectWord");
        assert!(
            !state.selection_toolbar_open(),
            "a second secondary tap toggles the toolbar closed"
        );

        // A third secondary tap toggles it open again.
        secondary_press(&mut app, owner, Vec2::new(75.0, 10.0));
        assert!(field_state(&app, owner).selection_toolbar_open());
    }

    #[test]
    fn secondary_tap_platform_split_matches_flutter() {
        use crate::foundations::typography_aggregate::Md3TargetPlatform;

        for platform in [Md3TargetPlatform::Ios, Md3TargetPlatform::MacOs] {
            assert!(
                super::secondary_tap_selects_word(platform),
                "{platform:?} selects the word and shows the toolbar"
            );
        }
        for platform in [
            Md3TargetPlatform::Android,
            Md3TargetPlatform::Fuchsia,
            Md3TargetPlatform::Linux,
            Md3TargetPlatform::Windows,
        ] {
            assert!(
                !super::secondary_tap_selects_word(platform),
                "{platform:?} only places the position when unfocused and toggles the toolbar"
            );
        }
    }

    #[test]
    fn tap_outside_unfocus_gate_matches_flutter_pointer_matrix() {
        use crate::foundations::typography_aggregate::Md3TargetPlatform;
        use bevy::picking::pointer::PointerId;

        // Desktop platforms unfocus for every pointer kind including touch.
        for platform in [
            Md3TargetPlatform::Linux,
            Md3TargetPlatform::MacOs,
            Md3TargetPlatform::Windows,
        ] {
            for pointer in [PointerId::Mouse, PointerId::Touch(1)] {
                assert!(
                    super::tap_outside_unfocus_gate(platform, None, pointer),
                    "{platform:?} desktop unfocuses for {pointer:?}"
                );
            }
        }
        // Mobile platforms keep focus for touch but unfocus for mouse/stylus.
        for platform in [
            Md3TargetPlatform::Android,
            Md3TargetPlatform::Fuchsia,
            Md3TargetPlatform::Ios,
        ] {
            assert!(
                !super::tap_outside_unfocus_gate(platform, None, PointerId::Touch(1)),
                "{platform:?} touch keeps focus"
            );
            assert!(
                super::tap_outside_unfocus_gate(platform, None, PointerId::Mouse),
                "{platform:?} mouse still unfocuses"
            );
        }
        // Host touch profile overrides the platform default.
        assert!(!super::tap_outside_unfocus_gate(
            Md3TargetPlatform::Linux,
            Some(true),
            PointerId::Touch(1)
        ));
        assert!(super::tap_outside_unfocus_gate(
            Md3TargetPlatform::Android,
            Some(false),
            PointerId::Touch(1)
        ));
    }

    /// WP-28-1/MAT-25: a disabled field ignores the secondary
    /// press entirely (no focus, no event).
    #[test]
    fn secondary_press_ignores_disabled_field() {
        use std::sync::{Arc, Mutex};

        use bevy::ecs::observer::On;

        use super::super::selection::Md3TextFieldSecondaryTap;

        let mut app = test_app();
        let (owner, value) = spawn_field(
            &mut app,
            &super::super::text_field::Md3TextField::new("")
                .value("hello")
                .disabled(true),
        );
        insert_line_layout(&mut app, value, 5);

        let events: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        app.world_mut()
            .add_observer(move |event: On<Md3TextFieldSecondaryTap>| {
                sink.lock().unwrap().push(event.entity);
            });

        secondary_press(&mut app, owner, Vec2::new(25.0, 10.0));
        assert!(events.lock().unwrap().is_empty(), "disabled stays silent");
        assert!(
            !field_state(&app, owner).focused,
            "disabled field does not take focus"
        );
    }
}

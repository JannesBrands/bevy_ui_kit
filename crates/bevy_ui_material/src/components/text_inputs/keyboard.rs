//! Keyboard editing dispatch for Md3 text fields and search.
//!
//! Split from `interaction.rs` for the 1000-line limit (md-inputs
//! found-text WP-2).

use bevy::clipboard::{Clipboard, ClipboardRead};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::MessageReader;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input::{ButtonInput, ButtonState};
use bevy::input_focus::InputFocus;
use bevy::text::ComputedTextBlock;
use bevy::time::Time;
use bevy::ui::ComputedNode;
use bevy_ui_foundation::input::Modifiers;
use bevy_ui_foundation::{
    FocusKeyFrameState, NativeTextInputActive, TextLayoutMetrics, edit_now_ms,
    edit_shortcut_character, effective_navigation_key_code,
};

use crate::core::states::Md3Disabled;

use crate::components::selection::sliders_menus::{
    Md3DropdownFieldOwner, Md3DropdownMenuState, Md3MenuState, handle_dropdown_menu_nav_key,
};

use super::autocomplete::{Md3AutocompleteOwner, handle_autocomplete_nav_key};
use super::autocomplete_state::{AutocompleteNavKey, Md3AutocompleteState};
use super::caret_paint::{Md3FieldScrolls, apply_mac_scroll, cut_after_clipboard_write};
use super::keyboard_traits::{
    TextEditState, is_arrow_key, mark_arrow_stops, resolve_edit_owner, resolve_native_owner,
};
use super::markers::Md3NativeTextInput;
use super::search_state::Md3SearchState;
use super::selection::{Md3TextSelectionAction, Md3TextSelectionActionRequested};
use super::text_state::{Md3TextFieldState, Md3TextInputAction};

/// Optional clipboard access of the keyboard pass (WP-8/T23), bundled
/// into one system parameter so the keyboard system stays within
/// Bevy's 16-parameter limit.
///
/// It carries the live `Clipboard` resource (absent on headless hosts)
/// and the parked-paste store. Since WP-22-5/F-03 it also carries the
/// shared foundation frame state (handled/consumed keys) the pass
/// consults before editing.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Md3ClipboardAccess<'w, 's> {
    /// The OS clipboard, when the host installed one.
    clipboard: Option<ResMut<'w, Clipboard>>,
    /// Parked async paste reads (wasm32 only in practice).
    pending_paste: Option<ResMut<'w, PendingMd3ClipboardPaste>>,
    /// Shared foundation dispatched-key records this frame.
    frame: Option<ResMut<'w, FocusKeyFrameState>>,
    /// Host clock for the 500 ms undo window (WP-27-1/TXT-07).
    time: Option<Res<'w, Time>>,
    /// Single-line field scroll views for the macOS scroll
    /// intents (WP-27-1/TXT-04 rest).
    scrolls: Md3FieldScrolls<'w, 's>,
}

/// Bundled navigation-owner access for the keyboard pass
/// (WP-26-9/MAT-18): the autocomplete and dropdown-menu owner
/// queries ride one system parameter so
/// [`handle_text_field_keyboard_system`] stays within Bevy's
/// 16-parameter limit.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Md3NavAccess<'w, 's> {
    /// Autocomplete roots, keyed by their field entity.
    autocomplete_owners: Query<'w, 's, &'static Md3AutocompleteOwner>,
    /// Autocomplete pane states, keyed by root.
    autocomplete_states: Query<'w, 's, &'static mut Md3AutocompleteState>,
    /// Dropdown-menu roots, keyed by their inner field entity.
    dropdown_owners: Query<'w, 's, &'static Md3DropdownFieldOwner>,
    /// Dropdown-menu states, keyed by root.
    dropdowns: Query<'w, 's, &'static mut Md3DropdownMenuState>,
    /// Attached menu states, keyed by menu entity.
    menus: Query<'w, 's, &'static mut Md3MenuState>,
}

/// A paste request whose clipboard read has not resolved yet
/// (WP-8/T23).
///
/// On native targets `Clipboard::fetch_text` resolves synchronously,
/// so this stays empty; on wasm32 the read is parked here and polled
/// by [`handle_text_field_keyboard_system`] on later frames. A newer
/// paste request replaces a still-pending one.
#[derive(Resource, Debug, Default)]
struct PendingMd3ClipboardPaste {
    /// `(target field/search, in-flight read)` while a paste is unresolved.
    pending: Option<(Entity, ClipboardRead)>,
}

/// Copies the selection through the clipboard when one is present,
/// else emits the legacy request event (WP-8/T23).
///
/// Obscured fields and empty selections never copy. With a `Clipboard`
/// resource the selection is written before anything else happens and
/// the request event is *not* emitted, so a host observer cannot
/// double-handle the action.
///
/// Without the resource the [`Md3TextSelectionActionRequested`] event
/// remains the sole (headless) path, exactly as before. A failed write
/// is logged and the selection is kept.
pub(super) fn copy_selection_action<S: TextEditState>(
    state: &S,
    entity: Entity,
    clipboard: Option<&mut Clipboard>,
    commands: &mut Commands,
) {
    if !state.edit_selection_policy().can_copy {
        return;
    }
    let Some(selected) = state.edit_selected_text().filter(|text| !text.is_empty()) else {
        return;
    };
    match clipboard {
        Some(clipboard) => {
            if let Err(error) = clipboard.set_text(selected) {
                bevy::log::warn!("Md3 text field: clipboard copy failed: {error}");
            }
        }
        None => commands.trigger(Md3TextSelectionActionRequested {
            entity,
            action: Md3TextSelectionAction::Copy,
        }),
    }
}

/// Cuts the selection through the clipboard when one is present,
/// else emits the legacy request event and deletes locally
/// (WP-8/T23).
///
/// With a clipboard resource the selection is written first and
/// deleted only when the write succeeds (see
/// [`cut_after_clipboard_write`]); without the resource the
/// historic headless behaviour stands (event + local delete), so
/// `MinimalPlugins` hosts keep working.
pub(super) fn cut_selection_action<S: TextEditState>(
    state: &mut S,
    entity: Entity,
    editable: bool,
    clipboard: Option<&mut Clipboard>,
    commands: &mut Commands,
    now_ms: u64,
) {
    if !editable || !state.edit_selection_policy().can_cut {
        return;
    }
    let Some(selected) = state.edit_selected_text().filter(|text| !text.is_empty()) else {
        return;
    };
    if let Some(clipboard) = clipboard {
        let write = clipboard.set_text(selected);
        if let Some(changed) = cut_after_clipboard_write(state, entity, write, now_ms) {
            commands.trigger(changed);
        }
    } else {
        commands.trigger(Md3TextSelectionActionRequested {
            entity,
            action: Md3TextSelectionAction::Cut,
        });
        if let Some(changed) = state.edit_backspace_at(entity, now_ms) {
            commands.trigger(changed);
        }
    }
}

/// Pastes through the clipboard when one is present, else emits
/// the legacy request event (WP-8/T23).
///
/// The read resolves synchronously on native targets; an
/// unresolved (wasm32) read is parked in
/// [`PendingMd3ClipboardPaste`] and applied by
/// [`poll_pending_paste`] once it resolves. Without the resource
/// the paste request event remains the sole path and the host
/// answers it.
pub(super) fn paste_selection_action<S: TextEditState>(
    state: &mut S,
    entity: Entity,
    editable: bool,
    clipboard: Option<&mut Clipboard>,
    commands: &mut Commands,
    now_ms: u64,
) {
    if !editable || !state.edit_selection_policy().can_paste {
        return;
    }
    match clipboard {
        Some(clipboard) => {
            let mut read = clipboard.fetch_text();
            match read.poll_result() {
                Some(Ok(text)) => {
                    if let Some(changed) = state.edit_insert_str_at(entity, &text, now_ms) {
                        commands.trigger(changed);
                    }
                }
                Some(Err(_error)) => {}
                None => {
                    commands.insert_resource(PendingMd3ClipboardPaste {
                        pending: Some((entity, read)),
                    });
                }
            }
        }
        None => commands.trigger(Md3TextSelectionActionRequested {
            entity,
            action: Md3TextSelectionAction::Paste,
        }),
    }
}

/// Polls a parked paste read and applies it to its target once
/// resolved (WP-8/T23); unresolved reads are parked again for the
/// next frame. Targets that turned read-only (or disabled) since
/// the request refuse the paste.
fn poll_pending_paste(
    pending: Option<&mut ResMut<'_, PendingMd3ClipboardPaste>>,
    fields: &mut Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    searches: &mut Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    commands: &mut Commands,
    now_ms: u64,
) {
    let Some(pending) = pending else {
        return;
    };
    // Idle frames (no parked paste) must not take the mutable borrow.
    if pending.pending.is_none() {
        return;
    }
    let Some((target, mut read)) = pending.reborrow().pending.take() else {
        return;
    };
    match read.poll_result() {
        Some(Ok(text)) => {
            if let Ok((mut state, disabled)) = fields.get_mut(target) {
                if disabled.is_none()
                    && !state.edit_read_only()
                    && let Some(changed) = state.edit_insert_str_at(target, &text, now_ms)
                {
                    commands.trigger(changed);
                }
            } else if let Ok((mut state, disabled)) = searches.get_mut(target)
                && disabled.is_none()
                && !state.edit_read_only()
                && let Some(changed) = state.edit_insert_str_at(target, &text, now_ms)
            {
                commands.trigger(changed);
            }
        }
        Some(Err(_error)) => {}
        None => {
            pending.pending = Some((target, read));
        }
    }
}

/// Applies live keyboard editing to the focused text field or search surface.
///
/// The system is headless-safe: it returns early when [`InputFocus`] or
/// the [`KeyboardInput`] messages are unavailable. Only non-control
/// characters are inserted, and every edit emits `Md3TextChanged`.
///
/// `Enter` emits `Md3TextSubmitted` and unfocuses the field by default
/// (`unfocus_on_submit`, md-inputs WP-28-1/MAT-25, Flutter's
/// `_finalizeEditing` default).
///
/// When [`InputFocus`] sits on a [`Md3NativeTextInput`] entity instead
/// of the owning widget *and* the native editing pipeline is installed,
/// the native `bevy::ui_widgets::TextInputPlugin` is the sole live
/// editor: keyboard shortcuts, clipboard, `IME`, and pointer caret
/// included (WP-10/A-04). Its observer queues the edits,
/// `apply_text_edits` applies them in `PostUpdate`, and
/// `project_native_text_edits_system` projects the result into the
/// Material controller state.
///
/// This dispatch then only forwards what the native editor does not
/// own: `Enter` (submit, or the `Next`/`Previous` tab stepper, because a
/// single-line native input drops it and Flutter still reports
/// `onSubmitted`; an effective multiline field instead lets the native
/// plugin insert the break, md-inputs WP-1/T03), plus highlight keys the
/// native editor consumes at the focused entity.
///
/// Those highlight keys are search `ArrowDown`/`ArrowUp` while expanded
/// and `Escape` to collapse; autocomplete arrows and (while open,
/// WP-18/F-04) `Home`/`End`, delegated to the shared nav handler.
/// Autocomplete `Enter` is not delegated: it bubbles past the
/// single-line editor to the owner's `FocusedInput` observer, so this
/// dispatch skips it.
///
/// Without the native pipeline the owner is edited directly through the
/// states' `TextEditCore` adapter below, so headless hosts keep the same
/// keyboard contract.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive keyboard pass: profile/rtl resolution, native+headless paths, tab stepping"
)]
#[allow(
    private_interfaces,
    reason = "the bundled clipboard/nav access types are module-private details of this registered system"
)]
pub fn handle_text_field_keyboard_system(
    mut focus: Option<ResMut<InputFocus>>,
    theme: Option<Res<crate::foundations::theme::Md3Theme>>,
    shortcut_profile: Option<Res<bevy_ui_foundation::TextEditShortcutProfile>>,
    modifiers: Option<Res<ButtonInput<KeyCode>>>,
    native_editing: Option<Res<NativeTextInputActive>>,
    // WP-22-5/F-03: the shared frame state rides
    // `clipboard_access` (fresh from `PreUpdate` dispatch when
    // dispatch owns the keys; the registration edge orders this
    // system after the foundation passes on the polling path).
    // Absent without the foundation plugin: nothing is suppressed.
    mut clipboard_access: Md3ClipboardAccess<'_, '_>,
    mut messages: MessageReader<KeyboardInput>,
    parents: Query<&ChildOf>,
    natives: Query<&Md3NativeTextInput>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    mut searches: Query<(&mut Md3SearchState, Option<&Md3Disabled>)>,
    values: Query<(
        &Md3NativeTextInput,
        &ComputedTextBlock,
        Option<&ComputedNode>,
    )>,
    mut nav_access: Md3NavAccess<'_, '_>,
    tabs: Query<(Entity, &bevy::input_focus::tab_navigation::TabIndex)>,
    mut commands: Commands,
) {
    // WP-27-1/TXT-07: one host-clock reading per pass feeds every
    // timed edit below (0 without a `Time` resource).
    let now_ms = edit_now_ms(clipboard_access.time.as_deref());
    // WP-8/T23: a parked paste applies to its requesting field
    // independently of where focus sits now.
    poll_pending_paste(
        clipboard_access.pending_paste.as_mut(),
        &mut fields,
        &mut searches,
        &mut commands,
        now_ms,
    );
    let Some(focused) = focus.as_deref().and_then(InputFocus::get) else {
        return;
    };
    // WP-5/T10: ordered tab stops for Next/Previous Enter actions. Built
    // lazily on the first step of this frame: ordinary keystrokes never
    // pay the collect+sort, and the message loop below reads exactly as
    // before (the list is built from the same query on demand).
    let mut tab_stops: Option<Vec<(i32, u32, Entity)>> = None;
    let mut step_focus = |focus: &mut Option<ResMut<InputFocus>>, owner: Entity, forward: bool| {
        let tab_stops = tab_stops.get_or_insert_with(|| {
            let mut stops: Vec<(i32, u32, Entity)> = tabs
                .iter()
                .map(|(entity, tab)| (tab.0, entity.index().index(), entity))
                .collect();
            stops.sort_by_key(|(index, ordinal, _)| (*index, *ordinal));
            stops
        });
        // WP-14 (cupertino-components) dedupe: the stepper itself
        // lives in the foundation and is shared with the Cupertino
        // `textInputAction` dispatch; this closure keeps only the
        // lazy stop collection. The current stop is the owner when
        // it carries one, else the focused entity (native value).
        let current = if tab_stops.iter().any(|(_, _, entity)| *entity == owner) {
            Some(owner)
        } else {
            Some(focused)
        };
        if let Some(focus) = focus.as_deref_mut() {
            bevy_ui_foundation::step_tab_focus(focus, tab_stops, current, forward);
        }
    };
    let native_owner = resolve_native_owner(focused, &natives);
    let native_editing_active =
        native_owner.is_some() && native_editing.as_deref().is_some_and(|enabled| enabled.0);
    // The owner is resolved by walking ancestors from the focused entity,
    // so keys keep working while focus sits on the clear button, a
    // suggestion row, or any other descendant (the same walk
    // `on_text_input_click` uses for pointer clicks), bounded by the
    // shared ancestor-walk budget.
    let resolved_owner = resolve_edit_owner(focused, &parents, &fields, &searches, &natives);
    let modifiers = modifiers
        .as_deref()
        .map_or(Modifiers::NONE, Modifiers::from_keyboard);
    // Found-text WP-2: injected profile (tests/hosts) or target-OS default.
    let profile = shortcut_profile.as_deref().copied().unwrap_or_default();
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    let Md3NavAccess {
        autocomplete_owners,
        autocomplete_states,
        dropdown_owners,
        dropdowns,
        menus,
    } = &mut nav_access;

    let mut consumed_arrows: Vec<KeyCode> = Vec::new();
    for message in messages.read() {
        if message.state != ButtonState::Pressed {
            continue;
        }
        // WP-22-5/F-03: a key a focus handler handled/skipped or a
        // consuming shortcut owned this frame (shared foundation
        // frame state, not a per-widget guard) is not also edited,
        // submitted, or delegated to suggestion navigation here.
        // The native-editor ownership branch below is unaffected:
        // it only forwards keys the upstream editor did not take.
        if clipboard_access.frame.as_deref().is_some_and(|frame| {
            frame.stops(message.key_code) || frame.shortcut_consumed(message.key_code)
        }) {
            continue;
        }
        // A focused text field owns arrow keys; handled presses are recorded
        // after the message loop so later traversal passes stand down.
        let arrow_key = is_arrow_key(message.key_code);
        if native_editing_active {
            let Some(owner) = native_owner else {
                continue;
            };
            consumed_arrows.extend(arrow_key.then_some(message.key_code));
            match message.key_code {
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    if autocomplete_owners.contains(owner) || dropdown_owners.contains(owner) {
                        // WP-10/A-04 step 5: an autocomplete field's Enter
                        // belongs to its `FocusedInput` observer — the
                        // native single-line editor does not consume Enter,
                        // so it bubbles there (select/submit-query) and
                        // this dispatch must not submit a second time.
                        // WP-26-9/MAT-18: a dropdown-menu field's Enter
                        // rides the same path (open/commit/clear in its
                        // observer), so it is skipped here too.
                    } else if let Ok((mut state, disabled)) = fields.get_mut(owner)
                        && disabled.is_none()
                    {
                        // WP-5/T10: Next/Previous move focus instead of submitting.
                        match state.text_input_action {
                            Md3TextInputAction::Next => step_focus(&mut focus, owner, true),
                            Md3TextInputAction::Previous => {
                                step_focus(&mut focus, owner, false);
                            }
                            // md-inputs WP-1/T03: an effective multiline
                            // field inserts the break instead of
                            // submitting. The native plugin owns the
                            // insertion (`allow_newlines` is synced per
                            // frame), so nothing is queued here — the
                            // pull in `sync_native_text_input_system`
                            // applies the break to the state. A
                            // read-only field keeps the submit path,
                            // matching the headless dispatch.
                            _ if !state.read_only && state.enter_inserts_newline() => {}
                            _ => {
                                // md-inputs WP-28-1/MAT-25: Flutter's
                                // `_finalizeEditing` default unfocuses
                                // on submit (no editing-complete
                                // handler in this crate) unless the
                                // host opted out via `unfocus_on_submit`.
                                let unfocus = super::editing_value::submit_unfocuses_field(
                                    state.unfocus_on_submit,
                                    state.read_only,
                                    state.enter_inserts_newline(),
                                );
                                commands.trigger(state.submit(owner));
                                if unfocus && let Some(focus) = focus.as_deref_mut() {
                                    focus.clear();
                                }
                            }
                        }
                    } else if let Ok((mut state, disabled)) = searches.get_mut(owner)
                        && disabled.is_none()
                    {
                        // The native path commits the highlighted suggestion
                        // exactly like the headless path, instead of
                        // submitting the raw query.
                        submit_search(&mut state, owner, &mut commands);
                    }
                }
                KeyCode::Escape => {
                    if let Ok((mut state, disabled)) = searches.get_mut(owner)
                        && disabled.is_none()
                    {
                        collapse_search_view(&mut state);
                    }
                }
                // WP-10/A-04 step 5: highlight keys stay Md3-owned in
                // native mode. The upstream editor consumes the arrow
                // presses at the focused entity (`propagate(false)`), so
                // the autocomplete/search observers on the owner never see
                // them bubble; this dispatch delegates instead. The text
                // itself stays native-owned — the queued caret motion the
                // editor applies for the same press is single-line
                // start/end drift that the pull phase mirrors harmlessly
                // into the controller caret.
                // WP-18/F-04: Home/End ride the same delegation while
                // the pane is open; the state machine ignores them
                // while closed, so the native editor's caret
                // Home/End still applies then.
                KeyCode::ArrowDown | KeyCode::ArrowUp | KeyCode::Home | KeyCode::End => {
                    // WP-26-9/MAT-18: dropdown-menu fields delegate
                    // arrows to the shared nav helper (the native
                    // editor consumes the press, so the field's
                    // `FocusedInput` observer never sees it bubble).
                    let dropdown_handled =
                        if matches!(message.key_code, KeyCode::ArrowDown | KeyCode::ArrowUp)
                            && let Ok(owner_marker) = dropdown_owners.get(owner)
                            && let Ok(mut dropdown) = dropdowns.get_mut(owner_marker.root)
                            && let Ok((mut field_state, _disabled)) = fields.get_mut(owner)
                        {
                            let menu_entity = dropdown.menu;
                            menus.get_mut(menu_entity).is_ok_and(|mut menu| {
                                handle_dropdown_menu_nav_key(
                                    owner,
                                    message.key_code == KeyCode::ArrowDown,
                                    &mut dropdown,
                                    &mut field_state,
                                    &mut menu,
                                    &mut commands,
                                )
                            })
                        } else {
                            false
                        };
                    let handled = dropdown_handled
                        || if let Ok(marker) = autocomplete_owners.get(owner)
                            && let Ok(mut auto_state) = autocomplete_states.get_mut(marker.root)
                            && let Ok((mut field_state, _disabled)) = fields.get_mut(owner)
                        {
                            let ctrl = modifiers.contains(Modifiers::CONTROL);
                            let key = match message.key_code {
                                KeyCode::ArrowDown if ctrl => AutocompleteNavKey::CtrlDown,
                                KeyCode::ArrowDown => AutocompleteNavKey::Down,
                                KeyCode::ArrowUp if ctrl => AutocompleteNavKey::CtrlUp,
                                KeyCode::ArrowUp => AutocompleteNavKey::Up,
                                KeyCode::Home => AutocompleteNavKey::Home,
                                _ => AutocompleteNavKey::End,
                            };
                            handle_autocomplete_nav_key(
                                marker.root,
                                owner,
                                key,
                                &mut auto_state,
                                &mut field_state,
                                &mut commands,
                            )
                        } else {
                            false
                        };
                    if !handled
                        && matches!(message.key_code, KeyCode::ArrowDown | KeyCode::ArrowUp)
                        && let Ok((mut state, disabled)) = searches.get_mut(owner)
                        && disabled.is_none()
                        && state.expanded
                    {
                        let count = state.filter_suggestions().len();
                        if message.key_code == KeyCode::ArrowDown {
                            state.select_next(count);
                        } else {
                            state.select_previous(count);
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        let Some(target) = resolved_owner else {
            continue;
        };
        if let Ok((mut state, disabled)) = fields.get_mut(target) {
            if disabled.is_none() {
                consumed_arrows.extend(arrow_key.then_some(message.key_code));
                // WP-5/T10: Next/Previous Enter moves focus.
                let step = if matches!(message.key_code, KeyCode::Enter | KeyCode::NumpadEnter) {
                    match state.text_input_action {
                        Md3TextInputAction::Next => Some(true),
                        Md3TextInputAction::Previous => Some(false),
                        _ => None,
                    }
                } else {
                    None
                };
                // md-inputs WP-28-1/MAT-25: a submitting Enter (not
                // Next/Previous stepping, not a multiline newline
                // insert) unfocuses by default, like the native
                // path above.
                let submit_unfocus = step.is_none()
                    && matches!(message.key_code, KeyCode::Enter | KeyCode::NumpadEnter)
                    && super::editing_value::submit_unfocuses_field(
                        state.unfocus_on_submit,
                        state.read_only,
                        state.enter_inserts_newline(),
                    );
                if let Some(forward) = step {
                    step_focus(&mut focus, target, forward);
                } else {
                    handle_field_key(
                        &mut state,
                        target,
                        message,
                        modifiers,
                        &mut commands,
                        profile,
                        rtl,
                        &values,
                        clipboard_access.clipboard.as_deref_mut(),
                        now_ms,
                        &mut clipboard_access.scrolls,
                    );
                    if submit_unfocus && let Some(focus) = focus.as_deref_mut() {
                        focus.clear();
                    }
                }
            }
            continue;
        }
        if let Ok((mut state, disabled)) = searches.get_mut(target)
            && disabled.is_none()
        {
            consumed_arrows.extend(arrow_key.then_some(message.key_code));
            handle_search_key(
                &mut state,
                target,
                message,
                modifiers,
                &mut commands,
                profile,
                rtl,
                &values,
                clipboard_access.clipboard.as_deref_mut(),
                now_ms,
                &mut clipboard_access.scrolls,
            );
        }
    }
    if !consumed_arrows.is_empty() {
        mark_arrow_stops(clipboard_access.frame.as_deref_mut(), &consumed_arrows);
    }
}
/// Layout snapshot of `owner`'s value text plus its physical
/// viewport height (found-text WP-7/T13): the shaped
/// [`ComputedTextBlock`] lines over `display_text`. `None` while
/// composing (the display splice shifts grapheme indices) or
/// before the first shaping pass — callers keep their
/// paragraph/document fallbacks.
fn layout_metrics_for(
    owner: Entity,
    display_text: Option<&str>,
    values: &Query<(
        &Md3NativeTextInput,
        &ComputedTextBlock,
        Option<&ComputedNode>,
    )>,
) -> Option<(TextLayoutMetrics, f32)> {
    let display_text = display_text?;
    let (block, computed) = values
        .iter()
        .find(|(native, _block, _computed)| native.owner == owner)
        .map(|(_native, block, computed)| (block.clone(), computed.copied()))?;
    let metrics = TextLayoutMetrics::from_computed_text_block(&block, display_text)?;
    // Buffer units are physical pixels, like `ComputedNode::size`.
    let viewport_height = computed.map_or(0.0, |node| node.size().y.max(0.0));
    Some((metrics, viewport_height))
}

/// Applies one keyboard message to a text field state.
///
/// Navigation, selection, and submit stay available in a read-only field;
/// mutations (characters, `Backspace`, `Delete`, and `IME` composition) are
/// skipped, matching Flutter's `TextField.readOnly` contract
/// (`text_field.dart:264, 523-529`).
fn handle_field_key(
    state: &mut Md3TextFieldState,
    entity: Entity,
    message: &KeyboardInput,
    modifiers: Modifiers,
    commands: &mut Commands,
    profile: bevy_ui_foundation::TextEditShortcutProfile,
    rtl: bool,
    values: &Query<(
        &Md3NativeTextInput,
        &ComputedTextBlock,
        Option<&ComputedNode>,
    )>,
    clipboard: Option<&mut Clipboard>,
    now_ms: u64,
    scrolls: &mut Md3FieldScrolls<'_, '_>,
) {
    apply_edit_key(
        state, entity, message, modifiers, commands, profile, rtl, values, clipboard, now_ms,
        scrolls,
    );
}

/// Applies one keyboard message to a search state.
///
/// `ArrowDown`/`ArrowUp` move the highlight through the filtered
/// options (`select_next`/`select_previous`), `Escape` closes the
/// search view, and `Enter` commits the highlighted option before
/// submitting (see [`submit_search`]).
///
/// Every other key delegates to the shared [`apply_edit_key`] editing
/// path. A read-only bar only allows the non-mutating paths.
fn handle_search_key(
    state: &mut Md3SearchState,
    entity: Entity,
    message: &KeyboardInput,
    modifiers: Modifiers,
    commands: &mut Commands,
    profile: bevy_ui_foundation::TextEditShortcutProfile,
    rtl: bool,
    values: &Query<(
        &Md3NativeTextInput,
        &ComputedTextBlock,
        Option<&ComputedNode>,
    )>,
    clipboard: Option<&mut Clipboard>,
    now_ms: u64,
    scrolls: &mut Md3FieldScrolls<'_, '_>,
) {
    // Found-text WP-7/T22: logical-key navigation (numpad) also
    // drives the search highlight.
    let nav_code = effective_navigation_key_code(message, modifiers.contains(Modifiers::SHIFT));
    match nav_code {
        // Found-text WP-2: arrows highlight only while expanded; a
        // collapsed bar falls through to document caret motion.
        KeyCode::ArrowDown if state.expanded => {
            let count = state.filter_suggestions().len();
            state.select_next(count);
            return;
        }
        KeyCode::ArrowUp if state.expanded => {
            let count = state.filter_suggestions().len();
            state.select_previous(count);
            return;
        }
        KeyCode::Escape => {
            collapse_search_view(state);
            return;
        }
        KeyCode::Enter | KeyCode::NumpadEnter => {
            submit_search(state, entity, commands);
            return;
        }
        _ => {}
    }
    // Typing into the bar opens the view (Flutter `SearchBar.onChanged`
    // → `SearchController.openView`, `search_anchor.dart:1412-1414`).
    let query_before = state.query.clone();
    apply_edit_key(
        state, entity, message, modifiers, commands, profile, rtl, values, clipboard, now_ms,
        scrolls,
    );
    if state.focused && state.query != query_before {
        state.apply_expanded(true);
    }
}

/// Closes the search view and drops the highlighted entry (`Escape`).
const fn collapse_search_view(state: &mut Md3SearchState) {
    let _ = state.set_expanded(false);
    state.selected_index = None;
}

/// Commits the highlighted suggestion (if any) and submits the search.
///
/// Flutter's `Autocomplete` commits the highlighted option before
/// submitting; the typed query is submitted when nothing is highlighted or
/// the list became empty. Shared by the headless and native `Enter` paths.
fn submit_search(state: &mut Md3SearchState, entity: Entity, commands: &mut Commands) {
    let selected = state.selected_index.and_then(|index| {
        state
            .filter_suggestions()
            .get(index)
            .map(|item| (*item).clone())
    });
    if let Some(item) = selected {
        if let Some(changed) = state.set_query(entity, item.value) {
            commands.trigger(changed);
        }
        let _ = state.set_expanded(false);
    }
    commands.trigger(state.submit(entity));
}

/// Applies the editing keys shared by text fields and search queries.
///
/// Flutter binds `Shift` to extend-selection, `Control`/`Meta` (Super)
/// to word navigation and select-all, and `Alt` to line boundaries
/// (`default_text_editing_shortcuts.dart`, `_commonShortcuts`).
///
/// Control chords never insert text:
///
/// - `Ctrl+A` selects everything;
/// - `Ctrl+C`/`Ctrl+X` copy/cut through the clipboard when a
///   `Clipboard` resource is present (a cut deletes only after the
///   write succeeds, WP-8/T23) and emit the
///   [`Md3TextSelectionActionRequested`] events otherwise (the headless
///   legacy path, where cut also deletes locally);
/// - `Ctrl+V` pastes from the clipboard or emits the paste request;
/// - `Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z` undo and redo.
///
/// Character insertion is guarded by `!CONTROL` so a control letter can
/// never leak into the value.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "one cohesive edit-key dispatch; profile/rtl are dispatch context"
)]
fn apply_edit_key<S: TextEditState>(
    state: &mut S,
    entity: Entity,
    message: &KeyboardInput,
    modifiers: Modifiers,
    commands: &mut Commands,
    profile: bevy_ui_foundation::TextEditShortcutProfile,
    rtl: bool,
    values: &Query<(
        &Md3NativeTextInput,
        &ComputedTextBlock,
        Option<&ComputedNode>,
    )>,
    clipboard: Option<&mut Clipboard>,
    now_ms: u64,
    scrolls: &mut Md3FieldScrolls<'_, '_>,
) {
    let editable = !state.edit_read_only();
    // Found-text-input WP-3/T24: every copy/cut/paste/select-all gate
    // below asks the one foundation policy (Flutter's
    // `ToolbarOptions` matrix, `editable_text.dart:960-981`) instead
    // of re-deriving obscured/read-only checks per branch — notably
    // Ctrl/Cmd+A is refused for read-only obscured fields, which the
    // former unconditional select-all allowed.
    let policy = state.edit_selection_policy();
    let shift = modifiers.contains(Modifiers::SHIFT);
    let alt = modifiers.contains(Modifiers::ALT);
    let control_phys = modifiers.contains(Modifiers::CONTROL);
    let super_phys = modifiers.contains(Modifiers::SUPER);
    // Found-text WP-2/T07: the command modifier is profile-driven
    // (Ctrl on Windows/Linux, Cmd on macOS); Super is inert on
    // Windows/Linux and plain Ctrl is inert as command on macOS.
    let command = profile.command_is_active(control_phys, super_phys);
    let word_mod = profile.word_is_active(control_phys, super_phys, alt);
    let line_mod = profile.line_is_active(control_phys, super_phys, alt);
    // WP-A03/A03: the foundation's one shortcut-letter derivation.
    let letter = edit_shortcut_character(message);
    // Found-text WP-7/T22+T13: logical-key navigation code (numpad
    // keys) and the lazy layout snapshot for visual moves — built
    // only on the navigation branches below.
    let nav_code = effective_navigation_key_code(message, shift);
    let metrics_for =
        |state: &S| layout_metrics_for(entity, state.edit_metrics_text().as_deref(), values);

    // CUA clipboard keys (found-text F02): logical Copy/Cut/Paste keys.
    // WP-8/T23: with a clipboard resource the helpers write/read it
    // directly; without one they emit the legacy request events.
    match &message.logical_key {
        Key::Copy => {
            copy_selection_action(state, entity, clipboard, commands);
            return;
        }
        Key::Cut => {
            cut_selection_action(state, entity, editable, clipboard, commands, now_ms);
            return;
        }
        Key::Paste => {
            paste_selection_action(state, entity, editable, clipboard, commands, now_ms);
            return;
        }
        _ => {}
    }

    // macOS Emacs movements under plain Ctrl (found-text F01; Ctrl+T
    // transpose added by WP-25-6/TXT-04).
    if profile.is_mac_os() && control_phys && !super_phys {
        let handled = match letter {
            Some('a') => {
                // WP-24-1/TXT-05: macOS Ctrl+A rides the visual
                // `LineBoundary` (paragraph move only as the
                // layout-free fallback inside the trait).
                let data = metrics_for(state);
                state.edit_move_to_visual_line_break(
                    data.as_ref().map(|(metrics, _height)| metrics),
                    false,
                    shift,
                );
                true
            }
            Some('e') => {
                let data = metrics_for(state);
                state.edit_move_to_visual_line_break(
                    data.as_ref().map(|(metrics, _height)| metrics),
                    true,
                    shift,
                );
                true
            }
            Some('f') => {
                if shift {
                    state.edit_extend_selection_right();
                } else {
                    state.edit_move_cursor_right();
                }
                true
            }
            Some('b') => {
                if shift {
                    state.edit_extend_selection_left();
                } else {
                    state.edit_move_cursor_left();
                }
                true
            }
            Some('n') => {
                // Flutter macOS Ctrl+N is the adjacent-line move
                // (`default_text_editing_shortcuts.dart:743-747`).
                let data = metrics_for(state);
                state.edit_move_vertically(
                    data.as_ref().map(|(metrics, _height)| metrics),
                    true,
                    None,
                    shift,
                );
                true
            }
            Some('p') => {
                let data = metrics_for(state);
                state.edit_move_vertically(
                    data.as_ref().map(|(metrics, _height)| metrics),
                    false,
                    None,
                    shift,
                );
                true
            }
            Some('t') => {
                // WP-25-6/TXT-04: macOS Ctrl+T transposes the two
                // clusters around the caret
                // (`default_text_editing_shortcuts.dart:681-682`).
                if editable && let Some(changed) = state.edit_transpose_characters(entity) {
                    commands.trigger(changed);
                }
                true
            }
            _ => false,
        };
        if handled {
            return;
        }
    }

    if command {
        match letter {
            Some('a') => {
                // WP-3/T24: read-only obscured fields refuse
                // select-all (Flutter `_userSelectionEnabled` is
                // false for readOnly+obscure, `editable_text.dart:2164`).
                if policy.can_select_all {
                    state.edit_select_all();
                }
                return;
            }
            Some('c') => {
                // WP-5/T8 + WP-3/T24 + WP-8/T23: selection policy gates
                // copy/cut/paste; helpers write/read the clipboard when
                // present and emit the legacy event otherwise.
                copy_selection_action(state, entity, clipboard, commands);
                return;
            }
            Some('x') => {
                cut_selection_action(state, entity, editable, clipboard, commands, now_ms);
                return;
            }
            Some('v') => {
                paste_selection_action(state, entity, editable, clipboard, commands, now_ms);
                return;
            }
            Some('z') if shift => {
                if editable && let Some(changed) = state.edit_redo(entity) {
                    commands.trigger(changed);
                }
                return;
            }
            Some('z') => {
                if editable && let Some(changed) = state.edit_undo(entity) {
                    commands.trigger(changed);
                }
                return;
            }
            Some('y') => {
                if editable && let Some(changed) = state.edit_redo(entity) {
                    commands.trigger(changed);
                }
                return;
            }
            _ => {}
        }
    }

    // Found-text WP-7/T22: Super+navigation is inert on
    // Windows/Linux profiles (Flutter lists Meta+arrows as no-ops
    // there, `default_text_editing_shortcuts.dart:756-766`), guarded
    // before the arrow branches so Super+Arrow never falls through
    // to a plain move. macOS keeps Cmd navigation below.
    if super_phys
        && !profile.is_mac_os()
        && matches!(
            nav_code,
            KeyCode::ArrowLeft
                | KeyCode::ArrowRight
                | KeyCode::ArrowUp
                | KeyCode::ArrowDown
                | KeyCode::Home
                | KeyCode::End
                | KeyCode::PageUp
                | KeyCode::PageDown
        )
    {
        return;
    }

    // WP-27-1/TXT-06: Flutter's arrow intents are *logical*
    // (ArrowLeft = previous logical character even in RTL, where
    // the caret paints rightward;
    // `default_text_editing_shortcuts.dart:191-196`), so the
    // dispatch no longer swaps Left/Right from the theme direction.
    // The legacy visual swap survives only behind the explicit
    // per-field host flag (`visual_arrow_swap`).
    let visual_swap = rtl && state.edit_visual_arrow_swap();
    let key_code = match (visual_swap, nav_code) {
        (true, KeyCode::ArrowLeft) => KeyCode::ArrowRight,
        (true, KeyCode::ArrowRight) => KeyCode::ArrowLeft,
        (_, code) => code,
    };
    // Any Ctrl/Super chord never inserts text (inert Meta combos are
    // no-ops, not typed characters — found-text WP-2 acceptance).
    let chord_blocked = control_phys || super_phys;

    match key_code {
        // Word/line deletion (found-text T03): word modifier deletes to
        // the word boundary, line modifier to the line break.
        KeyCode::Backspace if editable && word_mod => {
            if let Some(changed) = state.edit_delete_to_word_boundary(entity, false) {
                commands.trigger(changed);
            }
        }
        KeyCode::Backspace if editable && line_mod => {
            // WP-24-1/TXT-05: delete to the visual-line boundary
            // (paragraph delete only as the layout-free fallback).
            let data = metrics_for(state);
            if let Some(changed) = state.edit_delete_to_visual_line_break(
                entity,
                data.as_ref().map(|(metrics, _height)| metrics),
                false,
            ) {
                commands.trigger(changed);
            }
        }
        KeyCode::Backspace if editable => {
            if let Some(changed) = state.edit_backspace_at(entity, now_ms) {
                commands.trigger(changed);
            }
        }
        // CUA Shift+Delete cuts (found-text F02, WP-8/T23 clipboard).
        KeyCode::Delete if editable && shift && !word_mod && !line_mod => {
            cut_selection_action(state, entity, editable, clipboard, commands, now_ms);
        }
        KeyCode::Delete if editable && word_mod => {
            if let Some(changed) = state.edit_delete_to_word_boundary(entity, true) {
                commands.trigger(changed);
            }
        }
        KeyCode::Delete if editable && line_mod => {
            let data = metrics_for(state);
            if let Some(changed) = state.edit_delete_to_visual_line_break(
                entity,
                data.as_ref().map(|(metrics, _height)| metrics),
                true,
            ) {
                commands.trigger(changed);
            }
        }
        KeyCode::Delete if editable => {
            if let Some(changed) = state.edit_delete_forward_at(entity, now_ms) {
                commands.trigger(changed);
            }
        }
        // CUA Ctrl+Insert copies, Shift+Insert pastes (found-text F02,
        // WP-8/T23 clipboard).
        KeyCode::Insert if command => {
            copy_selection_action(state, entity, clipboard, commands);
        }
        KeyCode::Insert if shift && policy.can_paste => {
            paste_selection_action(state, entity, editable, clipboard, commands, now_ms);
        }
        // Flutter: `Shift+Arrow` extends, word-modifier+Arrow moves by
        // word, line-modifier+Left/Right moves to the visual-line
        // boundary (`ExtendSelectionToLineBreakIntent`:
        // `default_text_editing_shortcuts.dart:228-240` on
        // Windows/Linux behind Alt, `:663-666,672-675` on macOS behind
        // Cmd — WP-24-1/TXT-03 routed to the profile `line_mod` by
        // WP-25-6/TXT-04; Shift extends there), and the plain arrow
        // collapses a selection to its logical start/end.
        KeyCode::ArrowLeft if shift && line_mod && !word_mod => {
            let data = metrics_for(state);
            // WP-27-1/TXT-04: macOS Shift+Cmd+Left is
            // `ExpandSelectionToLineBreakIntent` (the nearer
            // endpoint moves, the selection never shrinks).
            if profile.is_mac_os() && super_phys {
                state.edit_expand_selection_to_visual_line_break(
                    data.as_ref().map(|(metrics, _height)| metrics),
                    false,
                );
            } else {
                state.edit_move_to_visual_line_break(
                    data.as_ref().map(|(metrics, _height)| metrics),
                    false,
                    true,
                );
            }
        }
        KeyCode::ArrowLeft if shift && word_mod => {
            // WP-27-1/TXT-04: macOS Shift+Alt+Left collapses at the
            // anchor on reversal (OrCaretLocation).
            if profile.is_mac_os() && alt {
                state.edit_extend_word_collapse_at_reversal(false);
            } else {
                state.edit_extend_selection_word_left();
            }
        }
        KeyCode::ArrowLeft if shift => state.edit_extend_selection_left(),
        KeyCode::ArrowLeft if line_mod && !word_mod => {
            let data = metrics_for(state);
            state.edit_move_to_visual_line_break(
                data.as_ref().map(|(metrics, _height)| metrics),
                false,
                false,
            );
        }
        KeyCode::ArrowLeft if word_mod => state.edit_move_cursor_word_left(),
        KeyCode::ArrowLeft => state.edit_move_cursor_left(),
        KeyCode::ArrowRight if shift && line_mod && !word_mod => {
            let data = metrics_for(state);
            if profile.is_mac_os() && super_phys {
                state.edit_expand_selection_to_visual_line_break(
                    data.as_ref().map(|(metrics, _height)| metrics),
                    true,
                );
            } else {
                state.edit_move_to_visual_line_break(
                    data.as_ref().map(|(metrics, _height)| metrics),
                    true,
                    true,
                );
            }
        }
        KeyCode::ArrowRight if shift && word_mod => {
            if profile.is_mac_os() && alt {
                state.edit_extend_word_collapse_at_reversal(true);
            } else {
                state.edit_extend_selection_word_right();
            }
        }
        KeyCode::ArrowRight if shift => state.edit_extend_selection_right(),
        KeyCode::ArrowRight if line_mod && !word_mod => {
            let data = metrics_for(state);
            state.edit_move_to_visual_line_break(
                data.as_ref().map(|(metrics, _height)| metrics),
                true,
                false,
            );
        }
        KeyCode::ArrowRight if word_mod => state.edit_move_cursor_word_right(),
        KeyCode::ArrowRight => state.edit_move_cursor_right(),
        // Found-text WP-7/T13+T22: Up/Down move to the adjacent
        // visual line preserving the column (Flutter
        // `ExtendSelectionVerticallyToAdjacentLineIntent`), PageUp/
        // Down by a page of visible lines; Ctrl+Shift+Up/Down is
        // the paragraph chord (common map); on Windows/Linux
        // Alt+Up/Down and the command chord keep their document
        // meaning, while on macOS Alt+Up/Down is the line-break
        // chord (WP-25-6/TXT-04; Shift+Alt extends to the paragraph
        // boundary, `default_text_editing_shortcuts.dart:649-661`)
        // and without a layout snapshot the former document
        // fallback applies (Shift extends in every case).
        KeyCode::ArrowUp if control_phys && shift => {
            state.edit_move_to_line_break(false, true);
        }
        KeyCode::ArrowUp if profile.is_mac_os() && alt && !command => {
            if shift {
                // WP-27-1/TXT-04: Shift+Alt+Up collapses at the
                // anchor on reversal (OrCaretLocation).
                state.edit_extend_paragraph_collapse_at_reversal(false);
            } else {
                let data = metrics_for(state);
                state.edit_move_to_visual_line_break(
                    data.as_ref().map(|(metrics, _height)| metrics),
                    false,
                    false,
                );
            }
        }
        KeyCode::ArrowUp if command || (alt && !word_mod) => {
            // WP-27-1/TXT-04: macOS Shift+Cmd+Up expands to the
            // document boundary.
            if shift && profile.is_mac_os() && super_phys {
                state.edit_expand_selection_to_document_boundary(false);
            } else if shift {
                state.edit_extend_selection_to_start();
            } else {
                state.edit_move_cursor_home();
            }
        }
        KeyCode::ArrowUp => {
            let data = metrics_for(state);
            state.edit_move_vertically(
                data.as_ref().map(|(metrics, _height)| metrics),
                false,
                None,
                shift,
            );
        }
        KeyCode::ArrowDown if control_phys && shift => {
            state.edit_move_to_line_break(true, true);
        }
        KeyCode::ArrowDown if profile.is_mac_os() && alt && !command => {
            if shift {
                state.edit_extend_paragraph_collapse_at_reversal(true);
            } else {
                let data = metrics_for(state);
                state.edit_move_to_visual_line_break(
                    data.as_ref().map(|(metrics, _height)| metrics),
                    true,
                    false,
                );
            }
        }
        KeyCode::ArrowDown if command || (alt && !word_mod) => {
            if shift && profile.is_mac_os() && super_phys {
                state.edit_expand_selection_to_document_boundary(true);
            } else if shift {
                state.edit_extend_selection_to_end();
            } else {
                state.edit_move_cursor_end();
            }
        }
        KeyCode::ArrowDown => {
            let data = metrics_for(state);
            state.edit_move_vertically(
                data.as_ref().map(|(metrics, _height)| metrics),
                true,
                None,
                shift,
            );
        }
        // WP-27-1/TXT-04 rest (WP-25-6 caret no-op): plain
        // PageUp/PageDown on macOS scroll the field viewport by a
        // page (`ScrollIntent`,
        // `default_text_editing_shortcuts.dart:695-702`); the caret
        // stays put. Shift+Page keeps the page-extend below.
        KeyCode::PageUp | KeyCode::PageDown if profile.is_mac_os() && !shift => {
            if !super_phys && !control_phys {
                apply_mac_scroll(
                    state,
                    entity,
                    scrolls,
                    commands,
                    Some(key_code == KeyCode::PageDown),
                    key_code == KeyCode::PageDown,
                );
            }
        }
        KeyCode::PageUp => {
            let data = metrics_for(state);
            let rows = data
                .as_ref()
                .map_or(1, |(metrics, height)| metrics.page_rows(*height));
            state.edit_move_vertically(
                data.as_ref().map(|(metrics, _height)| metrics),
                false,
                Some(rows),
                shift,
            );
        }
        KeyCode::PageDown => {
            let data = metrics_for(state);
            let rows = data
                .as_ref()
                .map_or(1, |(metrics, height)| metrics.page_rows(*height));
            state.edit_move_vertically(
                data.as_ref().map(|(metrics, _height)| metrics),
                true,
                Some(rows),
                shift,
            );
        }
        // Home/End are visual-line motions (WP-7/T13, soft wraps
        // included); command+Home/End is the document. Without a
        // layout snapshot Home/End keep the paragraph-break move.
        // WP-27-1/TXT-04 rest (WP-25-6 caret no-op): on macOS plain
        // Home/End scroll the field viewport to the document
        // boundary (`ScrollToDocumentBoundaryIntent`,
        // `default_text_editing_shortcuts.dart:684-689`,
        // `editable_text.dart:5651-5658`) and Shift+Home/End
        // *expands* to the document boundary (`:690-693`);
        // Cmd/Ctrl+Home/End are inert there.
        KeyCode::Home if profile.is_mac_os() => {
            if shift && !super_phys && !control_phys {
                state.edit_expand_selection_to_document_boundary(false);
            } else if !shift && !super_phys && !control_phys {
                apply_mac_scroll(state, entity, scrolls, commands, None, false);
            }
        }
        KeyCode::Home if shift && command => state.edit_extend_selection_to_start(),
        KeyCode::Home if command => state.edit_move_cursor_home(),
        KeyCode::Home => {
            let data = metrics_for(state);
            state.edit_move_to_visual_line_boundary(
                data.as_ref().map(|(metrics, _height)| metrics),
                false,
                shift,
            );
        }
        KeyCode::End if profile.is_mac_os() => {
            if shift && !super_phys && !control_phys {
                state.edit_expand_selection_to_document_boundary(true);
            } else if !shift && !super_phys && !control_phys {
                apply_mac_scroll(state, entity, scrolls, commands, None, true);
            }
        }
        KeyCode::End if shift && command => state.edit_extend_selection_to_end(),
        KeyCode::End if command => state.edit_move_cursor_end(),
        KeyCode::End => {
            let data = metrics_for(state);
            state.edit_move_to_visual_line_boundary(
                data.as_ref().map(|(metrics, _height)| metrics),
                true,
                shift,
            );
        }
        KeyCode::Enter | KeyCode::NumpadEnter => {
            // WP-5/T8: multiline Enter inserts a break instead of submitting.
            if editable && state.edit_enter_inserts_newline() {
                if let Some(changed) = state.edit_insert_str_at(entity, "\n", now_ms) {
                    commands.trigger(changed);
                }
            } else {
                commands.trigger(state.edit_submit(entity));
            }
        }
        _ => {
            if editable
                && !chord_blocked
                && let Key::Character(text) = &message.logical_key
                && !text
                    .chars()
                    .any(|ch| ch.is_control() && !(ch == '\n' && state.edit_allows_newline()))
                && let Some(changed) = state.edit_insert_str_at(entity, text.as_str(), now_ms)
            {
                commands.trigger(changed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::clipboard::ClipboardError;

    use super::*;

    /// In-process clipboard contents (the fallback buffer resolves ready).
    fn clipboard_text(clipboard: &mut Clipboard) -> String {
        let mut read = clipboard.fetch_text();
        match read.poll_result() {
            Some(Ok(text)) => text,
            Some(Err(_)) | None => String::new(),
        }
    }

    /// WP-8/T23: a failed clipboard write keeps value and selection
    /// on cut — text is never lost to a clipboard error (Flutter
    /// writes through the platform clipboard before deleting,
    /// `services/clipboard.dart:26-48`); a successful write deletes
    /// the selection as before.
    #[test]
    fn cut_keeps_selection_when_the_clipboard_write_fails() {
        let entity = Entity::PLACEHOLDER;
        let mut state = Md3TextFieldState::with_value("secret");
        state.select_all();

        let failed = cut_after_clipboard_write(
            &mut state,
            entity,
            Err(ClipboardError::ClipboardNotSupported),
            0,
        );
        assert!(failed.is_none(), "a failed write reports no change");
        assert_eq!(state.value, "secret", "failed cut keeps the value");
        assert_eq!(
            state.selected_text(),
            Some("secret"),
            "failed cut keeps the selection"
        );

        let written = cut_after_clipboard_write(&mut state, entity, Ok(()), 0);
        assert!(written.is_some_and(|event| event.value.is_empty()));
        assert_eq!(state.value, "", "successful cut deletes the selection");
    }

    /// WP-8/T23: with an in-process `Clipboard` the copy/cut/paste
    /// helpers round-trip the selection (the fake-clipboard seam
    /// the integration suite drives through the keyboard system).
    #[test]
    fn clipboard_helpers_copy_cut_and_paste_round_trip() {
        let entity = Entity::PLACEHOLDER;
        let mut clipboard = Clipboard::default();
        assert!(clipboard.set_text("before").is_ok());

        let mut state = Md3TextFieldState::with_value("secret");
        state.select_all();
        let mut world = bevy::ecs::world::World::new();
        // Copy writes the selection and keeps value + selection.
        {
            let mut commands = world.commands();
            copy_selection_action(&state, entity, Some(&mut clipboard), &mut commands);
        }
        world.flush();
        assert_eq!(clipboard_text(&mut clipboard), "secret");
        assert_eq!(state.value, "secret");
        assert_eq!(state.selected_text(), Some("secret"));

        // Cut writes, then deletes.
        {
            let mut commands = world.commands();
            cut_selection_action(
                &mut state,
                entity,
                true,
                Some(&mut clipboard),
                &mut commands,
                0,
            );
        }
        world.flush();
        assert_eq!(state.value, "");
        assert_eq!(clipboard_text(&mut clipboard), "secret");

        // Paste inserts the clipboard text back.
        {
            let mut commands = world.commands();
            paste_selection_action(
                &mut state,
                entity,
                true,
                Some(&mut clipboard),
                &mut commands,
                0,
            );
        }
        world.flush();
        assert_eq!(state.value, "secret");
    }

    /// WP-8/T23: obscured fields refuse copy and cut at the helper
    /// level — the clipboard keeps its previous content and the
    /// value is untouched (WP-5/T8 secure policy).
    #[test]
    fn obscured_copy_and_cut_never_touch_the_clipboard() {
        let entity = Entity::PLACEHOLDER;
        let mut clipboard = Clipboard::default();
        assert!(clipboard.set_text("before").is_ok());

        let mut state = Md3TextFieldState::with_value("secret");
        state.obscure_text = true;
        state.select_all();

        let mut world = bevy::ecs::world::World::new();
        let mut commands = world.commands();
        copy_selection_action(&state, entity, Some(&mut clipboard), &mut commands);
        cut_selection_action(
            &mut state,
            entity,
            true,
            Some(&mut clipboard),
            &mut commands,
            0,
        );
        world.flush();

        assert_eq!(state.value, "secret");
        assert_eq!(clipboard_text(&mut clipboard), "before");
    }
}

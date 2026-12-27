//! Native `EditableText` adoption for [`FormFieldState`] (WP-20-1/A-01).
//!
//! Flutter keeps one editing owner per field
//! (`widgets/editable_text.dart:231`, `services/text_input.dart:1000`);
//! Bevy's mirror is `bevy::ui_widgets::TextInput` + `bevy::text::EditableText`.
//!
//! Until this module, a foundation form field never spawned that pair: its
//! [`TextEditCore`](crate::text_edit::TextEditCore) ran as a parallel editor
//! even in apps where Bevy's native pipeline was installed, and its `IME`
//! preedit was materialised *into* the value where the design-crate wrappers
//! (and Bevy) keep it *outside*.
//!
//! The adoption has three systems, all gated on the one shared probe
//! ([`NativeTextInputActive`], latched by `UiFoundationPlugin` in
//! `build`/`finish` and by [`super::AppInteractionUiExt`]):
//!
//! * **Adopt** ([`adopt_native_text_inputs_system`], `Update`): every
//!   [`FormFieldState`] entity in a native app gains the same-entity
//!   mirror `(TextInput, EditableText, FormFieldNativeTextInput,
//!   TabIndex(-1))` — the state entity *is* the text input, so
//!   `InputFocus` on it already routes Bevy's keyboard/`IME`/clipboard
//!   observers to it, and the `TabIndex(-1)` makes it pointer-focusable
//!   through `PointerFocusPlugin`'s acquire bridge without entering
//!   sequential tab order (the foundation scope owns that order for
//!   bound surfaces; WP-27-1/F-23).
//!
//!   The Md3 widgets use a child mirror entity with an `owner` link
//!   because their shell owns separate focus/paint entities; a bare form
//!   field has no such split.
//!
//!   Entities marked [`FormFieldNativeTextInputDelegated`] (editing owned
//!   by a child widget) are skipped. The mirror records the agreed stand
//!   for the push/pull comparison below.
//! * **Push** ([`push_native_text_inputs_system`], `Update`): a
//!   programmatic write to the field (value/caret/selection) is
//!   forwarded into the buffer. The push defers while native edits are
//!   in flight (`pending_edits`/`pending_paste`) or while the buffer
//!   still diverges from the agreed stand — the pull phase reconciles
//!   those first, so a live native edit deterministically lands before
//!   the next push, with no same-frame tie-break.
//! * **Pull** ([`project_native_text_edits_system`], `PostUpdate` after
//!   Bevy's `EditableTextSystems` set): every buffer whose
//!   `EditableText` changed is projected back into the field — value
//!   (sanitised to this field's grapheme limit, emitting one
//!   [`TextEditingDeltaApplied`] per accepted change), caret/selection
//!   (byte offsets translated to grapheme clusters), and the `IME`
//!   preedit (excluded from `EditableText::value`, projected onto
//!   [`FormFieldState::ime_preedit`]; it clears on commit/cancel
//!   because the committed text arrives through the value pull).
//!
//! Value model, one for the whole workspace (WP-20-1/A-01): the preedit
//! lives *outside* the committed value on the field as well as in the
//! native buffer.
//!
//! The pure [`TextEditCore`](crate::text_edit::TextEditCore) helpers in
//! `super::text_ime` keep Flutter's composing-inside-the-text shape for hosts
//! driving a core directly; [`FormFieldState`] and this mirror use Bevy's.
//!
//! Masked fields follow the Md3 obscured contract (md-inputs WP-1/T01):
//! the buffer only ever holds the bullet representation
//! ([`FormFieldState::display_text`]), the mirror's `synced_value` is
//! that masked stand, and a pull diffs the stand against the buffer to
//! recover the real inserted/deleted graphemes — cleartext never
//! reaches the buffer or the native `Text` paint.
//!
//! The transient `IME` compose region is masked in the buffer too
//! ([`mask_obscured_compose`], MAT-05): the editor paints glyphs from
//! its raw buffer, so a raw preedit would leak cleartext until commit.
//!
//! Read-only/disabled fields mirror [`TextReadWriteMode::ReadOnly`] onto the
//! entity and a diverged buffer is repaired back to the controller value on
//! pull (the controller wins, as in Flutter's `readOnly`).
//!
//! Headless hosts (no `TextPlugin`/`TextInputPlugin`, the probe off)
//! are unchanged: no mirror is attached and the foundation
//! `TextEditCore` behind the field plus the headless `IME` drain in
//! `super::text_ime` remain the editor.

use super::forms::FormFieldState;
use super::text_ime::{NativeTextInputActive, TextEditingDeltaApplied};
use crate::numeric::{f32_to_usize, usize_to_f32};
use crate::text::{grapheme_count, next_grapheme_boundary, truncate_graphemes};
use bevy::ecs::change_detection::{DetectChanges, Mut};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Changed, With, Without};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input_focus::FocusGained;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::text::{EditableText, TextEdit, TextReadWriteMode};
use bevy::ui_widgets::TextInput;

/// Agreed stand of one [`FormFieldState`] ↔ `EditableText` mirror.
///
/// Sits on the same entity as the field (see the module docs). The
/// push phase defers while the buffer diverges from `synced_value`,
/// and the pull phase projects exactly that divergence back — the
/// same bookkeeping shape as Md3's `Md3NativeTextInput`, in the
/// foundation's grapheme coordinates instead of Md3's byte offsets.
/// For a masked field `synced_value` is the bullet representation,
/// never the cleartext value.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct FormFieldNativeTextInput {
    /// Buffer representation both sides last agreed on (the masked
    /// bullet string for a masked field).
    pub synced_value: String,
    /// Caret (grapheme index) last mirrored into the buffer.
    pub synced_cursor: usize,
    /// Selection anchor (grapheme index) last mirrored, `None` for a
    /// collapsed caret at `synced_cursor`.
    pub synced_anchor: Option<usize>,
    /// Whether the caret/selection baseline has been established.
    ///
    /// A fresh native editor starts collapsed at `0` until its queued
    /// `TextEnd` applies; adoption records the field's caret as the
    /// baseline (and queues the moves that put the editor there), so
    /// the first pull never mistakes that transient for a user move.
    pub has_synced_selection: bool,
}

/// Marks a [`FormFieldState`] whose text editing is owned by another
/// entity (typically a child text-field widget) instead of by a
/// same-entity native mirror.
///
/// [`adopt_native_text_inputs_system`] skips marked entities in both
/// branches: no `EditableText` mirror and no seeded bookkeeping or
/// `TabIndex(-1)` is attached, so the value is painted and edited only by
/// the owning widget.
///
/// Insert the marker at spawn, alongside the `FormFieldState` it describes;
/// other handling of the field (validation, accessibility) is unaffected. A
/// field whose editor already sits on the same entity does not need the
/// marker: the seeded branch adopts that buffer in place.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FormFieldNativeTextInputDelegated;

/// The buffer representation of `field`: its value, or the bullet
/// string while masked (see the module docs).
fn representation(field: &FormFieldState) -> String {
    if field.masked {
        field.display_text()
    } else {
        field.value.clone()
    }
}

/// Builds the native buffer mirroring `field` at adoption time.
///
/// The representation is the field value (bullets while masked); the
/// native character limit is handed over as the field's grapheme
/// budget and re-applied per grapheme on the pull path. Newlines stay
/// allowed because `FormFieldState` carries no line policy (its core
/// has always accepted `\n`); `\r` is normalised away on pull.
#[must_use]
pub fn native_editable_text(field: &FormFieldState) -> EditableText {
    let representation = representation(field);
    let mut editable = EditableText::new(&representation);
    editable.allow_newlines = true;
    editable.max_characters = field.max_length;
    // Bevy expresses the native caret reveal margin as a viewport
    // fraction; 0.2 is Bevy's own default step (the Md3 mirror pins
    // the same value).
    editable.cursor_margin = Vec2::splat(0.2);
    queue_selection_edits(
        &mut editable,
        field.cursor_char,
        field.selection_anchor,
        grapheme_count(&representation),
    );
    editable
}

/// Seeds the native editor's letter tracking (logical pixels) into
/// its style set.
///
/// Bevy's editor layout (`update_editable_text_styles` in `bevy_ui`)
/// syncs the editor styles from `TextFont`/`LineHeight`/`TextLayout`
/// only — it never reads the `LetterSpacing` component, so a field
/// rendered through the native editor (the full `TextInputPlugin`
/// pipeline) would lose the tracking the span pipeline applies.
/// Seeding the editor style set once at spawn survives: the style
/// sync inserts the other properties into the same set without
/// removing this one. Design-system crates whose text styles carry
/// tracking (Material `bodyLarge`, Cupertino's `text` style) seed
/// their native buffers through this helper at spawn.
pub fn seed_editor_letter_tracking(editable: &mut EditableText, tracking_px: f32) {
    editable
        .editor_mut()
        .edit_styles()
        .insert(parley::StyleProperty::LetterSpacing(tracking_px));
}

/// Builds the full same-entity mirror bundle for `field`:
/// `(TextInput, EditableText, FormFieldNativeTextInput, TabIndex(-1))`.
///
/// The `TabIndex(-1)` is part of the adoption (WP-27-1/F-23): it
/// makes the field pointer-focusable through `PointerFocusPlugin`'s
/// acquire bridge while keeping it out of sequential tab order (the
/// foundation scope owns that order for bound surfaces, whose rank
/// sync may later overwrite the `-1`). Hosts that spawn a field
/// entity by hand (instead of letting
/// [`adopt_native_text_inputs_system`] attach the mirror when the
/// native pipeline is live) insert this bundle directly; the push/pull
/// systems then keep it in step from the first frame.
#[must_use]
pub fn form_field_native_mirror(
    field: &FormFieldState,
) -> (TextInput, EditableText, FormFieldNativeTextInput, TabIndex) {
    let representation = representation(field);
    let total = grapheme_count(&representation);
    let mirror = FormFieldNativeTextInput {
        synced_value: representation,
        synced_cursor: field.cursor_char.min(total),
        synced_anchor: field.selection_anchor.map(|anchor| anchor.min(total)),
        has_synced_selection: true,
    };
    (TextInput, native_editable_text(field), mirror, TabIndex(-1))
}

/// Queues the `TextEdit` moves that rebuild caret/selection (`cursor` /
/// `anchor`, grapheme indices into a `total`-grapheme buffer) from a
/// collapsed caret at the text start.
///
/// The caret moves to the anchor first and extends the selection from
/// there.
pub fn queue_selection_edits(
    editable: &mut EditableText,
    cursor: usize,
    anchor: Option<usize>,
    total: usize,
) {
    let cursor = cursor.min(total);
    let edits: Vec<TextEdit> = anchor.map_or_else(
        || collapsed_edits(cursor, total),
        |anchor| {
            let anchor = anchor.min(total);
            if anchor == cursor {
                collapsed_edits(cursor, total)
            } else if anchor == 0 && cursor == total {
                vec![TextEdit::SelectAll]
            } else {
                let mut edits = vec![TextEdit::TextStart(false)];
                edits.extend(std::iter::repeat_n(TextEdit::Right(false), anchor));
                if cursor > anchor {
                    edits.extend(std::iter::repeat_n(TextEdit::Right(true), cursor - anchor));
                } else {
                    edits.extend(std::iter::repeat_n(TextEdit::Left(true), anchor - cursor));
                }
                edits
            }
        },
    );
    editable.pending_edits.extend(edits);
}

/// The collapsed-caret form of [`queue_selection_edits`].
fn collapsed_edits(cursor: usize, total: usize) -> Vec<TextEdit> {
    if cursor == 0 {
        vec![TextEdit::TextStart(false)]
    } else if cursor == total {
        vec![TextEdit::TextEnd(false)]
    } else {
        let mut edits = vec![TextEdit::TextStart(false)];
        edits.extend(std::iter::repeat_n(TextEdit::Right(false), cursor));
        edits
    }
}

/// Keeps the selection of a native editor that gets the focus back at once.
///
/// Bevy moves the focus to the field around an editor on each press, and the
/// field moves it back. Bevy's text input queues two edits when an editor
/// loses the focus, which end the composition and collapse the selection. If
/// they are still the last ones when it gains the focus, the editor lost it
/// in the same step only, so they go.
pub(super) fn keep_selection_on_refocus(
    gained: On<FocusGained>,
    mut editors: Query<&mut EditableText, With<TextInput>>,
) {
    let Ok(mut editable) = editors.get_mut(gained.entity) else {
        return;
    };
    let lost = [TextEdit::clear_ime_compose(), TextEdit::CollapseSelection];
    if editable.pending_edits.ends_with(&lost) {
        let kept = editable.pending_edits.len() - lost.len();
        editable.pending_edits.truncate(kept);
    }
}

/// Records `representation` and the field's (clamped) caret/selection
/// as the agreed stand.
fn record_synced(
    mirror: &mut FormFieldNativeTextInput,
    field: &FormFieldState,
    representation: String,
) {
    let total = grapheme_count(&representation);
    mirror.synced_value = representation;
    mirror.synced_cursor = field.cursor_char.min(total);
    mirror.synced_anchor = field.selection_anchor.map(|anchor| anchor.min(total));
    mirror.has_synced_selection = true;
}

/// Records `value` as the text both sides agree on.
///
/// Leaves `synced_value` untouched when it already holds `value`;
/// otherwise reuses its buffer (clear + push) instead of reallocating.
pub fn record_synced_value(synced_value: &mut String, value: &str) {
    if synced_value != value {
        synced_value.clear();
        synced_value.push_str(value);
    }
}

/// Returns the grapheme-cluster index of `byte` in `value`, snapped
/// down to a char boundary first (the foundation mapping of the raw
/// byte offsets the native editor reports).
#[must_use]
pub fn grapheme_index_of_byte(value: &str, byte: usize) -> usize {
    let floored = value.floor_char_boundary(byte.min(value.len()));
    grapheme_count(&value[..floored])
}

/// Returns the grapheme-cluster byte boundaries of `text`.
///
/// The boundaries run from `0` through `text.len()` (one entry per
/// cluster plus the sentinel, so the result has
/// `grapheme_count(text) + 1` entries; an empty text yields
/// `vec![0]`).
#[must_use]
pub fn grapheme_boundaries(text: &str) -> Vec<usize> {
    let mut bounds = vec![0_usize];
    let mut start = 0_usize;
    while start < text.len() {
        start = next_grapheme_boundary(text, start);
        bounds.push(start);
    }
    bounds
}

/// Rebuilds the raw value after a secure (obscured) native edit.
///
/// `synced_representation` is the masked stand the buffer started
/// from and `native_buffer` is that stand after the native edit, so
/// the common grapheme prefix/suffix of the two brackets exactly the
/// inserted/deleted middle piece: the deleted graphemes leave the
/// raw value at the prefix position and the inserted (real)
/// graphemes take their place.
///
/// Positions are grapheme indices, clamped into the current raw value
/// (the both-sides-changed case may have rebased the raw value onto a
/// programmatic edit first).
///
/// A pure deletion has no inserted grapheme to anchor the diff: with
/// identical mask characters every position looks alike, so the
/// deletion site is taken from the native caret grapheme index
/// (`caret_grapheme`, where a backspace/forward-delete rests after
/// the edit) instead of the maximal common prefix.
///
/// The deletion end is clamped into the raw bounds (and the addition
/// saturates), so a buffer that dropped more graphemes than the raw
/// value holds can never index past the raw bounds.
#[must_use]
pub fn obscured_value_after_pull(
    current_raw: &str,
    synced_representation: &str,
    native_buffer: &str,
    caret_grapheme: usize,
) -> String {
    let synced_bounds = grapheme_boundaries(synced_representation);
    let buffer_bounds = grapheme_boundaries(native_buffer);
    let raw_bounds = grapheme_boundaries(current_raw);
    let synced_count = synced_bounds.len() - 1;
    let buffer_count = buffer_bounds.len() - 1;
    let raw_count = raw_bounds.len() - 1;

    let mut prefix = 0;
    while prefix < synced_count.min(buffer_count) {
        let synced_cluster =
            &synced_representation[synced_bounds[prefix]..synced_bounds[prefix + 1]];
        let buffer_cluster = &native_buffer[buffer_bounds[prefix]..buffer_bounds[prefix + 1]];
        if synced_cluster != buffer_cluster {
            break;
        }
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < synced_count.min(buffer_count) - prefix {
        let synced_cluster = &synced_representation
            [synced_bounds[synced_count - suffix - 1]..synced_bounds[synced_count - suffix]];
        let buffer_cluster = &native_buffer
            [buffer_bounds[buffer_count - suffix - 1]..buffer_bounds[buffer_count - suffix]];
        if synced_cluster != buffer_cluster {
            break;
        }
        suffix += 1;
    }

    let inserted = &native_buffer[buffer_bounds[prefix]..buffer_bounds[buffer_count - suffix]];
    let deleted = synced_count - prefix - suffix;
    if inserted.is_empty() && deleted > 0 {
        let delete_at = caret_grapheme.min(raw_count.saturating_sub(deleted));
        // `deleted` can exceed `raw_count` when the native buffer
        // dropped more masks than the raw value holds; clamp the end
        // index into the raw bounds (and saturate the addition) so
        // the slice index stays in range.
        let delete_end = delete_at.saturating_add(deleted).min(raw_count);
        let mut candidate = String::with_capacity(current_raw.len());
        candidate.push_str(&current_raw[..raw_bounds[delete_at]]);
        candidate.push_str(&current_raw[raw_bounds[delete_end]..]);
        return candidate;
    }
    let raw_prefix = prefix.min(raw_count);
    let raw_suffix = suffix.min(raw_count - raw_prefix);
    let mut candidate = String::with_capacity(current_raw.len() + inserted.len());
    candidate.push_str(&current_raw[..raw_bounds[raw_prefix]]);
    candidate.push_str(inserted);
    candidate.push_str(&current_raw[raw_bounds[raw_count - raw_suffix]..]);
    candidate
}

/// Maps a grapheme index proportionally to a glyph ordinal.
///
/// Design-crate caret fallbacks without shaped line metrics map a
/// grapheme index onto the `TextLayoutInfo` glyphs: the caret
/// boundary is the midpoint between glyphs `ordinal - 1` and
/// `ordinal`, where the ordinal is
/// `round-down(grapheme / total_graphemes * glyph_count + 0.5)`
/// clamped into `1..=(glyph_count - 1)`.
///
/// Returns `None` when `total_graphemes` is `0` or `glyph_count < 2`:
/// with fewer than two glyphs there is no interior boundary (and
/// `.clamp(1, glyph_count - 1)` would be the empty `1..=0` range),
/// so callers fall back to their endpoint/average-advance handling.
/// Checking the guard here — before any clamp — keeps that panic
/// class out of every caller.
#[must_use]
pub fn proportional_glyph_ordinal(
    grapheme: usize,
    total_graphemes: usize,
    glyph_count: usize,
) -> Option<usize> {
    if total_graphemes == 0 || glyph_count < 2 {
        return None;
    }
    let ordinal = (usize_to_f32(grapheme) / usize_to_f32(total_graphemes))
        .mul_add(usize_to_f32(glyph_count), 0.5);
    Some(f32_to_usize(ordinal).clamp(1, glyph_count - 1))
}

/// The native editor's `(focus, selection)` caret key, in byte
/// offsets into the raw editor buffer (`selection` is the ordered
/// `(min, max)` byte range, `None` when collapsed).
#[must_use]
pub fn native_selection_key(editable: &EditableText) -> (usize, Option<(usize, usize)>) {
    let selection = editable.editor().raw_selection();
    let anchor = selection.anchor().index();
    let focus = selection.focus().index();
    if selection.is_collapsed() {
        (focus, None)
    } else {
        (focus, Some((anchor.min(focus), anchor.max(focus))))
    }
}

/// The native editor's `(focus, anchor)` caret key in grapheme
/// clusters of `buffer` (`anchor` is `None` when collapsed).
fn native_selection_graphemes(editable: &EditableText, buffer: &str) -> (usize, Option<usize>) {
    let selection = editable.editor().raw_selection();
    let focus = grapheme_index_of_byte(buffer, selection.focus().index());
    if selection.is_collapsed() {
        (focus, None)
    } else {
        (
            focus,
            Some(grapheme_index_of_byte(buffer, selection.anchor().index())),
        )
    }
}

/// The native composing string, if the editor is composing.
///
/// The result is the slice of the raw editor buffer inside the
/// compose range (the range indexes the raw text, which includes
/// the preedit region, not `value()`, which excludes it — parley
/// `PlainEditor::raw_compose`/`raw_text` docs).
#[must_use]
pub fn native_preedit(editable: &EditableText) -> Option<String> {
    let editor = editable.editor();
    let range = editor.raw_compose().as_ref()?;
    editor
        .raw_text()
        .get(range.start..range.end)
        .filter(|preedit| !preedit.is_empty())
        .map(str::to_owned)
}

/// Masks the native editor's transient `IME` compose region in place.
///
/// Returns the projection-ready preedit string (md-inputs WP-23-13/
/// MAT-05; Flutter `EditableText.buildTextSpan` masks the composing
/// range too, `widgets/editable_text.dart:6100-6118`).
///
/// Bevy's editor splices the raw preedit into its buffer and paints it
/// from there, so an obscured field would show cleartext for the whole
/// composition unless the compose region itself is rewritten with one
/// mask character per grapheme.
///
/// Committing is unaffected: parley's `ImeCommit` clears the compose
/// region first and inserts the real committed string, which the masked
/// pull diff then recovers. The `IME` selection inside the preedit is
/// re-based onto the masked string through grapheme indices (a hidden
/// caret stays hidden).
///
/// When the region already holds only masks (an earlier pass masked
/// it), `previous` — the caller's real-text mirror — is returned
/// unchanged when it masks to the same string, so the mirror is never
/// overwritten with bullets.
pub fn mask_obscured_compose(
    editable: &mut EditableText,
    mask: char,
    previous: Option<&str>,
    font_context: Option<&mut bevy::text::FontCx>,
    layout_context: Option<&mut bevy::text::LayoutCx>,
) -> Option<String> {
    let (range, raw, anchor, focus, cursor_shown) = {
        let editor = editable.editor();
        let range = editor.raw_compose().clone()?;
        let raw = editor.raw_text().get(range.clone())?.to_owned();
        let selection = editor.raw_selection();
        (
            range,
            raw,
            selection.anchor().index(),
            selection.focus().index(),
            editor.cursor_geometry(0.0).is_some(),
        )
    };
    if raw.is_empty() {
        return None;
    }
    let masked: String = std::iter::repeat_n(mask, grapheme_count(&raw)).collect();
    if masked == raw {
        let kept = previous.filter(|mirror| {
            let mirror_masked: String = std::iter::repeat_n(mask, grapheme_count(mirror)).collect();
            mirror_masked == masked
        });
        return Some(kept.map_or(raw, str::to_owned));
    }
    let cursor = cursor_shown.then(|| {
        let to_masked = |byte: usize| {
            let relative = byte.saturating_sub(range.start).min(raw.len());
            truncate_graphemes(&masked, grapheme_index_of_byte(&raw, relative)).len()
        };
        (to_masked(anchor), to_masked(focus))
    });
    // Parley's compose setter lives on the driver (needs the font/
    // layout contexts the apply pass uses). Without them (a host
    // registering the pull without `TextPlugin` resources) queue the
    // same masked compose as a `TextEdit` for the next apply pass.
    if let (Some(fonts), Some(layouts)) = (font_context, layout_context) {
        editable
            .editor_mut()
            .driver(fonts, &mut layouts.0)
            .set_compose(&masked, cursor);
    } else {
        editable.queue_edit(TextEdit::ImeSetCompose {
            value: masked.as_str().into(),
            cursor: cursor.map(|(anchor, focus)| bevy::text::PreeditCursor { anchor, focus }),
        });
    }
    Some(raw)
}

/// Sanitises a pulled buffer: `\r` normalised away (newlines are kept —
/// the field has no line policy), then truncated to the grapheme budget.
fn sanitize_buffer(text: &str, max_length: Option<usize>) -> String {
    let cleaned: String = text.chars().filter(|ch| *ch != '\r').collect();
    match max_length {
        Some(max) => truncate_graphemes(&cleaned, max).to_owned(),
        None => cleaned,
    }
}

/// Recovers the real value behind a masked buffer pull.
///
/// A pure deletion of identical masks has no anchor in the diff, so the
/// native caret grapheme locates it (see [`obscured_value_after_pull`]).
fn masked_pull_value(
    field: &FormFieldState,
    stand: &str,
    buffer: &str,
    caret_grapheme: usize,
) -> String {
    let candidate = obscured_value_after_pull(&field.value, stand, buffer, caret_grapheme);
    sanitize_buffer(&candidate, field.max_length)
}

/// Whether a native-mode push must defer this frame.
///
/// Queued native edits (or an in-flight paste) have not landed yet,
/// or the buffer still diverges from the agreed stand
/// `synced_value` and the `PostUpdate` pull has not reconciled it
/// (see the module docs for the phase contract).
#[must_use]
pub fn native_push_deferred(synced_value: &str, editable: &EditableText) -> bool {
    !editable.pending_edits.is_empty()
        || editable.pending_paste.is_some()
        || editable.value() != synced_value
}

/// Whether a push must defer this frame (see [`native_push_deferred`]).
fn push_deferred(mirror: &FormFieldNativeTextInput, editable: &EditableText) -> bool {
    native_push_deferred(&mirror.synced_value, editable)
}

/// Writes the field's representation into the buffer and records it
/// (with the field caret/selection) as the agreed stand. The editor
/// selection is rebuilt with queued moves only when the stand moved,
/// so an idle push writes nothing.
fn push_state_value(
    field: &FormFieldState,
    mirror: &mut Mut<'_, FormFieldNativeTextInput>,
    editable: &mut Mut<'_, EditableText>,
) {
    if editable.max_characters != field.max_length {
        editable.max_characters = field.max_length;
    }
    if !editable.allow_newlines {
        editable.allow_newlines = true;
    }
    let representation = representation(field);
    if editable.value() != representation.as_str() {
        editable.editor_mut().set_text(&representation);
    }
    let total = grapheme_count(&representation);
    let cursor = field.cursor_char.min(total);
    let anchor = field.selection_anchor.map(|anchor| anchor.min(total));
    if mirror.synced_value != representation
        || mirror.synced_cursor != cursor
        || mirror.synced_anchor != anchor
    {
        queue_selection_edits(editable, cursor, anchor, total);
    }
    record_synced(mirror, field, representation);
}

/// Mirrors a field's read-only contract onto its native buffer.
///
/// `TextInput` consults [`TextReadWriteMode::ReadOnly`] before
/// mutating, so a runtime `read_only`/`disabled` change adds/removes
/// the component (absent = editable is the Bevy default,
/// [`TextReadWriteMode::Editable`]). Callers fold `disabled` into
/// `read_only`.
pub fn sync_text_read_write_mode(
    commands: &mut Commands,
    entity: Entity,
    read_only: bool,
    current: Option<&TextReadWriteMode>,
) {
    let is_read_only = current == Some(&TextReadWriteMode::ReadOnly);
    if read_only && !is_read_only {
        commands.entity(entity).insert(TextReadWriteMode::ReadOnly);
    } else if !read_only && is_read_only {
        commands.entity(entity).remove::<TextReadWriteMode>();
    }
}

/// Attaches the native mirror to every [`FormFieldState`] entity that
/// lacks one while Bevy's native pipeline is live.
///
/// See the module docs. An entity that already carries a host-built
/// `EditableText` gains only the stand bookkeeping, seeded from the live
/// buffer.
///
/// Entities marked [`FormFieldNativeTextInputDelegated`] are skipped in both
/// branches: their editing (and painting) belongs to the widget that owns
/// it, so adopting here would create a second editor for the same value.
pub fn adopt_native_text_inputs_system(
    mut commands: Commands,
    native: Option<Res<NativeTextInputActive>>,
    mut plain: Query<
        (Entity, &FormFieldState),
        (
            Without<EditableText>,
            Without<FormFieldNativeTextInputDelegated>,
        ),
    >,
    mut seeded: Query<
        (Entity, &EditableText, Option<&TabIndex>),
        (
            Without<FormFieldNativeTextInput>,
            Without<FormFieldNativeTextInputDelegated>,
            With<FormFieldState>,
        ),
    >,
) {
    if !native.as_deref().is_some_and(|active| active.0) {
        return;
    }
    for (entity, field) in &mut plain {
        let (input, editable, mirror, tab_index) = form_field_native_mirror(field);
        let mut entity_commands = commands.entity(entity);
        entity_commands.insert((input, editable, mirror, tab_index));
        if field.read_only || field.disabled {
            entity_commands.insert(TextReadWriteMode::ReadOnly);
        }
    }
    for (entity, editable, tab_index) in &mut seeded {
        let buffer = editable.value().to_string();
        let (cursor, anchor) = native_selection_graphemes(editable, &buffer);
        let mut entity_commands = commands.entity(entity);
        entity_commands.insert(FormFieldNativeTextInput {
            synced_value: buffer,
            synced_cursor: cursor,
            synced_anchor: anchor,
            has_synced_selection: true,
        });
        // Same pointer-focus adoption as the plain branch
        // (WP-27-1/F-23), without overwriting a host-chosen index.
        if tab_index.is_none() {
            entity_commands.insert(TabIndex(-1));
        }
    }
}

/// Push phase (`Update`): forwards programmatic field writes into the
/// native buffers, deferring while native edits are in flight (see the
/// module docs). Never reads a buffer back — the pull phase owns that.
pub fn push_native_text_inputs_system(
    mut commands: Commands,
    native: Option<Res<NativeTextInputActive>>,
    mut fields: Query<(
        Entity,
        &mut FormFieldState,
        &mut FormFieldNativeTextInput,
        &mut EditableText,
        Option<&TextReadWriteMode>,
    )>,
) {
    if !native.as_deref().is_some_and(|active| active.0) {
        return;
    }
    for (entity, field, mut mirror, mut editable, mode) in &mut fields {
        sync_text_read_write_mode(
            &mut commands,
            entity,
            field.read_only || field.disabled,
            mode,
        );
        if !field.is_changed() && mirror.has_synced_selection {
            continue;
        }
        if push_deferred(&mirror, &editable) {
            continue;
        }
        push_state_value(&field, &mut mirror, &mut editable);
    }
}

/// Pull phase (`PostUpdate`, after Bevy's `EditableTextSystems`).
///
/// Projects applied native edits — value, caret/selection, and the
/// `IME` preedit — into the owning fields. See the module docs for
/// the masked/read-only rules and the phase contract.
pub fn project_native_text_edits_system(
    native: Option<Res<NativeTextInputActive>>,
    mut font_context: Option<ResMut<bevy::text::FontCx>>,
    mut layout_context: Option<ResMut<bevy::text::LayoutCx>>,
    mut deltas: Option<MessageWriter<TextEditingDeltaApplied>>,
    mut fields: Query<
        (
            Entity,
            &mut FormFieldState,
            &mut FormFieldNativeTextInput,
            &mut EditableText,
        ),
        Changed<EditableText>,
    >,
) {
    if !native.as_deref().is_some_and(|active| active.0) {
        return;
    }
    for (entity, mut field, mut mirror, mut editable) in &mut fields {
        let buffer = editable.value().to_string();
        // MAT-05: a masked field's compose region is rewritten with
        // bullets in the buffer (the glyphs paint from there) while
        // the projection keeps the real mirror text.
        let preedit = if field.masked {
            mask_obscured_compose(
                &mut editable,
                '\u{2022}',
                field.ime_preedit.as_deref(),
                font_context.as_deref_mut(),
                layout_context.as_deref_mut(),
            )
        } else {
            native_preedit(&editable)
        };
        let (cursor, anchor) = native_selection_graphemes(&editable, &buffer);
        let blocked = field.read_only || field.disabled;
        if buffer != mirror.synced_value {
            if blocked {
                // The controller wins: repair the buffer to the field
                // representation and re-agree the stand (the native
                // pipeline already refuses destructive edits in
                // `ReadOnly` mode, so this only fires for direct
                // buffer writes racing the field).
                let representation = representation(&field);
                editable.editor_mut().set_text(&representation);
                let total = grapheme_count(&representation);
                queue_selection_edits(
                    &mut editable,
                    field.cursor_char,
                    field.selection_anchor,
                    total,
                );
                record_synced(&mut mirror, &field, representation);
                continue;
            }
            let before = field.value.clone();
            let new_value = if field.masked {
                masked_pull_value(&field, &mirror.synced_value, &buffer, cursor)
            } else {
                sanitize_buffer(&buffer, field.max_length)
            };
            let changed = field.apply_native_pull(new_value, cursor, anchor, preedit);
            if changed
                && let Some(delta) = super::text_ime::diff_text_editing_delta(&before, &field.value)
                && let Some(writer) = deltas.as_mut()
            {
                writer.write(TextEditingDeltaApplied { entity, delta });
            }
            // Push the accepted representation back whenever
            // sanitisation/truncation/re-masking made it differ from
            // the buffer, then record the stand. The resulting
            // `Changed<EditableText>` re-runs this pull next frame as
            // a no-op comparison.
            let representation = representation(&field);
            if representation != buffer {
                editable.editor_mut().set_text(&representation);
                let total = grapheme_count(&representation);
                queue_selection_edits(
                    &mut editable,
                    field.cursor_char,
                    field.selection_anchor,
                    total,
                );
            }
            record_synced(&mut mirror, &field, representation);
        } else if !mirror.has_synced_selection {
            // Establish the caret baseline from the controller (a
            // fresh editor starts collapsed at 0 until its queued
            // `TextEnd` applies).
            mirror.synced_cursor = field.cursor_char;
            mirror.synced_anchor = field.selection_anchor;
            mirror.has_synced_selection = true;
            project_preedit(&mut field, preedit);
        } else if cursor != mirror.synced_cursor || anchor != mirror.synced_anchor {
            // Selection-only native change (shift-selection,
            // select-all, pointer caret): mirror the caret into the
            // field, emit nothing.
            let current = field.value.clone();
            let _ = field.apply_native_pull(current, cursor, anchor, preedit);
            mirror.synced_cursor = field.cursor_char;
            mirror.synced_anchor = field.selection_anchor;
        } else {
            project_preedit(&mut field, preedit);
        }
    }
}

/// Projects the native compose state onto a field's preedit mirror
/// (display splice only; the committed value stays the buffer value).
fn project_preedit(field: &mut Mut<'_, FormFieldState>, preedit: Option<String>) {
    if field.ime_preedit != preedit {
        match preedit {
            Some(text) => field.set_ime_preedit(text),
            None => field.set_ime_preedit(String::new()),
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::{
        FormFieldNativeTextInput, FormFieldNativeTextInputDelegated, form_field_native_mirror,
    };
    use crate::input::{AppInteractionUiExt, FormFieldState};
    use bevy::app::App;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::message::{MessageCursor, Messages};
    use bevy::input_focus::tab_navigation::TabIndex;
    use bevy::prelude::MinimalPlugins;
    use bevy::text::{EditableText, TextEdit, TextReadWriteMode};
    use bevy::ui_widgets::TextInput;

    /// Native-pipeline fixture: `TextPlugin` + `TextInputPlugin` live,
    /// foundation interaction runtime registered (which latches the
    /// probe), one settled frame so adoption + the editor's queued
    /// start edits have applied.
    #[allow(
        clippy::expect_used,
        reason = "a missing text plugin in the fixture is a test-setup failure"
    )]
    fn native_app(field: FormFieldState) -> (App, Entity) {
        // The windowless native harness the design-crate native tests
        // use: the real pipeline plugins, with the `Ime` message and a
        // primary window registered by hand instead of `WindowPlugin`.
        use bevy::asset::AssetApp as _;
        use bevy::time::{TimeUpdateStrategy, Virtual};
        use std::time::Duration;

        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::input::InputPlugin,
            bevy::input_focus::InputDispatchPlugin,
            bevy::picking::PickingPlugin,
            bevy::picking::InteractionPlugin,
            bevy::text::TextPlugin,
            bevy::ui::UiPlugin,
            bevy::ui_widgets::TextInputPlugin,
            bevy_a11y::AccessibilityPlugin,
        ));
        app.add_message::<bevy::window::Ime>();
        app.world_mut()
            .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow));
        app.world_mut()
            .resource_mut::<bevy::a11y::AccessibilityRequested>()
            .set(true);
        app.init_asset::<bevy::image::Image>();
        app.init_asset::<bevy::image::TextureAtlasLayout>();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        app.world_mut()
            .resource_mut::<bevy::time::Time<Virtual>>()
            .set_max_delta(Duration::from_secs(60));
        app.init_resource::<bevy::input_focus::InputFocus>();
        let _ = app.register_interaction_primitives();
        let entity = app.world_mut().spawn(field).id();
        app.update();
        app.update();
        (app, entity)
    }

    /// [`native_app`] with a font: the editor only moves its caret over
    /// shaped text.
    pub(in crate::input) fn shaped_native_app(field: FormFieldState) -> (App, Entity) {
        use bevy::text::{Font, FontSource, TextFont};

        let (mut app, entity) = native_app(field);
        let font = include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec();
        let font = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<Font>>()
            .add(Font::from_bytes(font));
        app.world_mut().entity_mut(entity).insert(TextFont {
            font: FontSource::Handle(font),
            ..TextFont::default()
        });
        app.update();
        app.update();
        (app, entity)
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn native_pipeline_adopts_a_same_entity_mirror() {
        // WP-20-1/A-01: with `TextInputPlugin` live, a bare foundation
        // field gains the native `(TextInput, EditableText)` mirror on
        // its own entity, seeded from the field value.
        let (app, entity) = native_app(FormFieldState::new("name", "").with_value("ab"));
        let editable = app.world().get::<EditableText>(entity).expect("mirror");
        assert_eq!(editable.value().to_string(), "ab");
        assert!(
            app.world().get::<TextInput>(entity).is_some(),
            "the TextInput marker is adopted"
        );
        assert_eq!(
            app.world().get::<TabIndex>(entity),
            Some(&TabIndex(-1)),
            "WP-27-1/F-23: adoption adds TabIndex(-1) so PointerFocusPlugin can focus the field on press without a sequential tab stop"
        );
        let mirror = app
            .world()
            .get::<FormFieldNativeTextInput>(entity)
            .expect("stand recorded");
        assert_eq!(mirror.synced_value, "ab");
        assert_eq!(
            mirror.synced_cursor, 2,
            "the caret baseline is the field caret"
        );
    }

    #[test]
    fn selection_edits_go_to_the_anchor_and_extend_from_there() {
        use TextEdit::{Left, Right, SelectAll, TextStart};
        let edits = |cursor, anchor| {
            let mut editable = EditableText::new("hello");
            editable.pending_edits.clear();
            super::queue_selection_edits(&mut editable, cursor, anchor, 5);
            editable.pending_edits
        };
        assert_eq!(
            edits(2, None),
            [TextStart(false), Right(false), Right(false)]
        );
        assert_eq!(
            edits(2, Some(1)),
            [TextStart(false), Right(false), Right(true)]
        );
        assert_eq!(
            edits(0, Some(1)),
            [TextStart(false), Right(false), Left(true)]
        );
        assert_eq!(edits(5, Some(0)), [SelectAll]);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn a_selection_of_the_field_keeps_its_anchor_in_the_editor() {
        let (mut app, entity) =
            shaped_native_app(FormFieldState::new("name", "").with_value("hello"));
        for (anchor, cursor) in [(2, 4), (3, 1)] {
            let mut field = app
                .world_mut()
                .get_mut::<FormFieldState>(entity)
                .expect("field");
            field.selection_anchor = Some(anchor);
            field.cursor_char = cursor;
            app.update();
            app.update();
            let editable = app.world().get::<EditableText>(entity).expect("mirror");
            let selection = editable.editor().raw_selection();
            assert_eq!(
                (selection.anchor().index(), selection.focus().index()),
                (anchor, cursor)
            );
        }
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn delegated_field_is_not_adopted_but_bare_field_is() {
        // Editing owned by another entity: adoption leaves the marked
        // field alone in both branches (no plain mirror, no seeded
        // bookkeeping), while the bare field beside it is adopted.
        let (mut app, plain) = native_app(FormFieldState::new("name", "").with_value("ab"));
        let delegated = app
            .world_mut()
            .spawn((
                FormFieldState::new("delegated", "").with_value("xy"),
                FormFieldNativeTextInputDelegated,
            ))
            .id();
        let delegated_seeded = app
            .world_mut()
            .spawn((
                FormFieldState::new("seeded", "").with_value("seed"),
                FormFieldNativeTextInputDelegated,
                EditableText::new("seed"),
            ))
            .id();
        app.update();
        app.update();

        let editable = app.world().get::<EditableText>(plain).expect("mirror");
        assert_eq!(
            editable.value().to_string(),
            "ab",
            "bare field still adopted"
        );
        for entity in [delegated, delegated_seeded] {
            assert!(
                app.world()
                    .get::<FormFieldNativeTextInput>(entity)
                    .is_none(),
                "delegated field {entity:?} gains no adoption bookkeeping"
            );
            assert!(
                app.world().get::<TabIndex>(entity).is_none(),
                "delegated field {entity:?} gains no adoption TabIndex"
            );
        }
        assert!(
            app.world().get::<EditableText>(delegated).is_none(),
            "delegated field gains no mirror editor"
        );
        assert!(
            app.world().get::<EditableText>(delegated_seeded).is_some(),
            "the seeded branch leaves the host buffer itself in place"
        );
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn headless_hosts_get_no_mirror_and_keep_the_core_editor() {
        // Without the native pipeline the probe stays off: adoption
        // attaches nothing and the headless core/drain remain the
        // editor (the `TextEditCore` adapter path).
        let mut app = App::new();
        let _ = app
            .add_plugins(MinimalPlugins)
            .register_interaction_primitives();
        let entity = app
            .world_mut()
            .spawn(FormFieldState::new("name", "").with_value("ab"))
            .id();
        app.update();
        assert!(app.world().get::<EditableText>(entity).is_none());
        let mut field = app
            .world_mut()
            .get_mut::<FormFieldState>(entity)
            .expect("field");
        field.insert_str("x");
        assert_eq!(field.value, "abx", "the headless core still edits directly");
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn native_typing_pulls_into_the_field_once() {
        // A queued native insert applies in `EditableTextSystems` and
        // the pull projects value + caret into the field, emitting the
        // synthesised delta exactly once (Flutter `onChanged` mirror).
        let (mut app, entity) = native_app(FormFieldState::new("name", "").with_value("ab"));
        app.world_mut()
            .get_mut::<EditableText>(entity)
            .expect("mirror")
            .queue_edit(TextEdit::Insert("x".into()));
        app.update();
        let field = app.world().get::<FormFieldState>(entity).expect("field");
        assert_eq!(field.value, "abx");
        assert_eq!(
            field.cursor_char, 3,
            "the native caret mirrors into the field"
        );
        assert!(field.dirty && field.touched, "a native edit is a user edit");
        let mut cursor = MessageCursor::<crate::input::TextEditingDeltaApplied>::default();
        let messages = app
            .world()
            .resource::<Messages<crate::input::TextEditingDeltaApplied>>();
        let deltas: Vec<_> = cursor.read(messages).cloned().collect();
        assert!(
            deltas.iter().any(|applied| {
                applied.entity == entity
                    && applied.delta
                        == crate::input::TextEditingDelta::Insert {
                            start: 2,
                            text: "x".to_owned(),
                        }
            }),
            "one insertion delta, got {deltas:?}"
        );
        // A second frame converges: the pull's own stand writes do not
        // re-emit or re-edit.
        app.update();
        let field = app.world().get::<FormFieldState>(entity).expect("field");
        assert_eq!(field.value, "abx");
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn programmatic_writes_push_into_the_buffer() {
        let (mut app, entity) = native_app(FormFieldState::new("name", "").with_value("ab"));
        app.world_mut()
            .get_mut::<FormFieldState>(entity)
            .expect("field")
            .set_value("zz");
        app.update();
        let editable = app.world().get::<EditableText>(entity).expect("mirror");
        assert_eq!(
            editable.value().to_string(),
            "zz",
            "the push forwards the controller write"
        );
        let field = app.world().get::<FormFieldState>(entity).expect("field");
        assert_eq!(field.value, "zz", "the pull does not fight the push");
        assert_eq!(field.cursor_char, 2);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn native_preedit_stays_outside_the_value_until_commit() {
        // Bevy's preedit model (the one workspace model, WP-20-1/A-01):
        // `ImeSetCompose` projects onto `ime_preedit` without touching
        // the value; `ImeCommit` lands through the value pull.
        let (mut app, entity) = native_app(FormFieldState::new("name", "").with_value("ab"));
        app.world_mut()
            .get_mut::<EditableText>(entity)
            .expect("mirror")
            .queue_edit(TextEdit::ImeSetCompose {
                value: "に".into(),
                cursor: None,
            });
        app.update();
        let field = app.world().get::<FormFieldState>(entity).expect("field");
        assert_eq!(field.value, "ab", "the preedit is not in the value");
        assert_eq!(field.ime_preedit.as_deref(), Some("に"));
        assert_eq!(
            field.composing_range(),
            Some(crate::ComposingRange::new(2, 2)),
            "the collapsed mirror range sits at the caret"
        );
        app.world_mut()
            .get_mut::<EditableText>(entity)
            .expect("mirror")
            .queue_edit(TextEdit::ImeCommit {
                value: "に".into()
            });
        app.update();
        let field = app.world().get::<FormFieldState>(entity).expect("field");
        assert_eq!(field.value, "abに");
        assert_eq!(field.ime_preedit, None, "the commit clears the mirror");
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn masked_field_mirrors_bullets_and_pulls_real_graphemes() {
        // WP-1/T01 stand rule in the foundation mirror: the buffer
        // holds bullets only; a typed grapheme pulls back as the real
        // character and the buffer is re-masked.
        let (mut app, entity) = native_app(
            FormFieldState::new("pass", "")
                .masked(true)
                .with_value("ab"),
        );
        let editable = app.world().get::<EditableText>(entity).expect("mirror");
        assert_eq!(
            editable.value().to_string(),
            "••",
            "bullets, never cleartext"
        );
        app.world_mut()
            .get_mut::<EditableText>(entity)
            .expect("mirror")
            .queue_edit(TextEdit::Insert("x".into()));
        app.update();
        let field = app.world().get::<FormFieldState>(entity).expect("field");
        assert_eq!(field.value, "abx", "the real grapheme lands in the field");
        assert_eq!(field.cursor_char, 3);
        let editable = app.world().get::<EditableText>(entity).expect("mirror");
        assert_eq!(
            editable.value().to_string(),
            "•••",
            "re-masked after the pull"
        );
    }

    /// All mask characters are equal, so only the caret tells which one is gone.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn a_masked_field_deletes_the_character_at_the_caret() {
        for (edit, value) in [(TextEdit::Backspace, "134"), (TextEdit::Delete, "124")] {
            let (mut app, entity) = shaped_native_app(
                FormFieldState::new("pass", "")
                    .masked(true)
                    .with_value("1234"),
            );
            let mut editable = (app.world_mut().get_mut::<EditableText>(entity)).expect("mirror");
            for edit in [
                TextEdit::TextStart(false),
                TextEdit::Right(false),
                TextEdit::Right(false),
                edit,
            ] {
                editable.queue_edit(edit);
            }
            app.update();
            let field = app.world().get::<FormFieldState>(entity).expect("field");
            assert_eq!(field.value, value);
        }
    }

    /// MAT-05: a masked field's transient compose region is rewritten
    /// with bullets in the native buffer (the editor paints glyphs
    /// from its raw buffer), the mirror keeps the real preedit, and
    /// the commit lands the real graphemes through the value pull.
    /// Flutter reference: `buildTextSpan` masks the whole text
    /// including the composing range (`editable_text.dart:6100-6102`).
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn masked_field_masks_the_transient_compose_region() {
        let (mut app, entity) = native_app(
            FormFieldState::new("pass", "")
                .masked(true)
                .with_value("ab"),
        );
        app.world_mut()
            .get_mut::<EditableText>(entity)
            .expect("mirror")
            .queue_edit(TextEdit::ImeSetCompose {
                value: "にに".into(),
                cursor: Some(bevy::text::PreeditCursor {
                    anchor: 0,
                    focus: 3,
                }),
            });
        app.update();
        let editable = app.world().get::<EditableText>(entity).expect("mirror");
        let editor = editable.editor();
        let range = editor.raw_compose().clone().expect("still composing");
        assert_eq!(
            &editor.raw_text()[range],
            "••",
            "the compose region the editor paints is masked"
        );
        assert_eq!(
            editable.value().to_string(),
            "••",
            "committed buffer stays bullets"
        );
        let field = app.world().get::<FormFieldState>(entity).expect("field");
        assert_eq!(field.value, "ab", "the preedit is not committed yet");
        assert_eq!(
            field.ime_preedit.as_deref(),
            Some("にに"),
            "the mirror keeps the real preedit text"
        );
        // A second projection pass (the masking rewrite re-dirties the
        // buffer) must not overwrite the mirror with bullets.
        app.update();
        let field = app.world().get::<FormFieldState>(entity).expect("field");
        assert_eq!(field.ime_preedit.as_deref(), Some("にに"));
        app.world_mut()
            .get_mut::<EditableText>(entity)
            .expect("mirror")
            .queue_edit(TextEdit::ImeCommit {
                value: "にに".into(),
            });
        app.update();
        let field = app.world().get::<FormFieldState>(entity).expect("field");
        assert_eq!(field.value, "abにに", "the commit lands the real text");
        assert_eq!(field.ime_preedit, None, "the commit clears the mirror");
        let editable = app.world().get::<EditableText>(entity).expect("mirror");
        assert_eq!(editable.value().to_string(), "••••");
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn read_only_field_repairs_a_diverged_buffer() {
        let (mut app, entity) = native_app(
            FormFieldState::new("name", "")
                .with_value("ab")
                .read_only(true),
        );
        assert_eq!(
            app.world().get::<TextReadWriteMode>(entity),
            Some(&TextReadWriteMode::ReadOnly),
            "the read-only contract reaches the native buffer"
        );
        app.world_mut()
            .get_mut::<EditableText>(entity)
            .expect("mirror")
            .editor_mut()
            .set_text("ax");
        app.update();
        let field = app.world().get::<FormFieldState>(entity).expect("field");
        assert_eq!(field.value, "ab", "the controller value wins");
        let editable = app.world().get::<EditableText>(entity).expect("mirror");
        assert_eq!(editable.value().to_string(), "ab", "the buffer is repaired");
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn manual_bundle_adoption_seeds_the_stand() {
        // Hosts that build the mirror by hand (`form_field_native_mirror`)
        // get the same stand the adopt system would record; the push
        // phase leaves an untouched bundle alone.
        let field = FormFieldState::new("name", "").with_value("ab");
        let (_input, editable, mirror, tab_index) = form_field_native_mirror(&field);
        assert_eq!(
            tab_index,
            TabIndex(-1),
            "WP-27-1/F-23: the manual bundle carries the pointer-focus adoption"
        );
        assert_eq!(mirror.synced_value, "ab");
        assert_eq!(mirror.synced_cursor, 2);
        assert_eq!(editable.value().to_string(), "ab");
    }

    #[test]
    fn grapheme_boundaries_cover_empty_ascii_and_combining_text() {
        use super::grapheme_boundaries;

        assert_eq!(grapheme_boundaries(""), vec![0]);
        assert_eq!(grapheme_boundaries("ab"), vec![0, 1, 2]);
        // `e` + combining acute is one cluster spanning bytes 0..3.
        assert_eq!(grapheme_boundaries("e\u{301}x"), vec![0, 3, 4]);
    }

    /// Shared secure-diff oracle (ARCH-CUP-01): inserted graphemes
    /// are the real characters between the common masked
    /// prefix/suffix, a pure deletion is located by the native
    /// caret, replacement mixes both, and a deletion larger than
    /// the raw value clamps instead of panicking (CUP-02/MD3-02).
    #[test]
    fn obscured_value_after_pull_applies_insert_delete_replace_and_clamps() {
        use super::obscured_value_after_pull;

        assert_eq!(
            obscured_value_after_pull("hello", "•••••", "•••••x", 6),
            "hellox"
        );
        assert_eq!(
            obscured_value_after_pull("hello", "•••••", "••x•••", 3),
            "hexllo"
        );
        assert_eq!(
            obscured_value_after_pull("hello", "•••••", "••••", 2),
            "helo"
        );
        assert_eq!(
            obscured_value_after_pull("hello", "•••••", "••x••", 3),
            "hexlo"
        );
        assert_eq!(obscured_value_after_pull("aé🙂", "•••", "•••z", 4), "aé🙂z");
        // The native buffer dropped more masks than the raw value
        // holds: the deletion end must clamp to the raw length.
        assert_eq!(obscured_value_after_pull("a", "••", "", 0), "");
        assert_eq!(obscured_value_after_pull("ab", "•••", "", 5), "");
    }

    #[test]
    fn proportional_glyph_ordinal_guards_degenerate_counts() {
        use super::proportional_glyph_ordinal;

        // Fewer than two glyphs (or no graphemes at all) have no
        // interior boundary; the guard must precede any clamp.
        assert_eq!(proportional_glyph_ordinal(1, 2, 0), None);
        assert_eq!(proportional_glyph_ordinal(1, 2, 1), None);
        assert_eq!(proportional_glyph_ordinal(0, 0, 4), None);
        // Halfway through two graphemes over two glyphs lands
        // between the centres; the ends clamp into `1..=(count-1)`.
        assert_eq!(proportional_glyph_ordinal(1, 2, 2), Some(1));
        assert_eq!(proportional_glyph_ordinal(0, 2, 2), Some(1));
        assert_eq!(proportional_glyph_ordinal(1, 4, 4), Some(1));
        assert_eq!(proportional_glyph_ordinal(3, 4, 4), Some(3));
    }
}

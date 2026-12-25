//! The changes between the text of an HTML element and of an editor.

use crate::input::native_text::{grapheme_boundaries, grapheme_index_of_byte};
use bevy::ecs::prelude::*;
use bevy::math::Vec2;
use bevy::text::{EditableText, FontCx, LayoutCx, TextEdit, apply_text_edits};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation as _;

/// Text and selection as an HTML element has them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct DomText {
    pub(super) text: String,
    /// Start and end in UTF-16 code units.
    pub(super) selection: (usize, usize),
}

/// UTF-16 offset of `byte` in `text`.
fn utf16_offset(text: &str, byte: usize) -> usize {
    text.char_indices()
        .take_while(|(index, _)| *index < byte)
        .map(|(_, char)| char.len_utf16())
        .sum()
}

/// The byte in the current text of `editor` with as many graphemes before it
/// as `byte` has in `real`.
fn editor_byte(world: &World, editor: Entity, real: &str, byte: usize) -> usize {
    let masked = (world.get::<EditableText>(editor))
        .map_or_else(String::new, |editable| editable.value().to_string());
    same_grapheme(real, byte, &masked)
}

/// The byte in `to` with as many graphemes before it as `byte` has in `from`.
fn same_grapheme(from: &str, byte: usize, to: &str) -> usize {
    let bounds = grapheme_boundaries(to);
    (bounds.get(grapheme_index_of_byte(from, byte)).copied()).unwrap_or(to.len())
}

/// Text and selection of `editable`.
///
/// `secret` is the real text of an editor that holds only mask characters.
pub(super) fn editor_text(editable: &EditableText, secret: Option<&str>) -> DomText {
    let own = editable.value().to_string();
    let text = secret.unwrap_or(&own);
    let range = editable.editor().raw_selection().text_range();
    let offset = |byte| {
        let byte = secret.map_or(byte, |secret| same_grapheme(&own, byte, secret));
        utf16_offset(text, byte)
    };
    DomText {
        selection: (offset(range.start), offset(range.end)),
        text: text.to_owned(),
    }
}

/// The byte at a UTF-16 offset.
pub(super) fn byte_at(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    text.char_indices()
        .find(|(_, char)| {
            units += char.len_utf16();
            units > utf16
        })
        .map_or(text.len(), |(index, _)| index)
}

/// The changed bytes of `old` and the text in their place.
///
/// The caret decides between equal characters: `aa` can become `aaa` at three
/// places. The change never splits a grapheme.
fn text_change<'a>(old: &DomText, new: &'a DomText) -> (Range<usize>, &'a str) {
    let caret = byte_at(&old.text, old.selection.1).min(byte_at(&new.text, new.selection.1));
    let prefix = old
        .text
        .graphemes(true)
        .zip(new.text.graphemes(true))
        .take_while(|(a, b)| a == b)
        .map(|(grapheme, _)| grapheme.len())
        .scan(0, |end, len| {
            *end += len;
            Some(*end)
        })
        .take_while(|end| *end <= caret)
        .last()
        .unwrap_or(0);
    let (before, after) = (&old.text[prefix..], &new.text[prefix..]);
    let suffix: usize = before
        .graphemes(true)
        .rev()
        .zip(after.graphemes(true).rev())
        .take_while(|(a, b)| a == b)
        .map(|(grapheme, _)| grapheme.len())
        .sum();
    (
        prefix..old.text.len() - suffix,
        &after[..after.len() - suffix],
    )
}

/// Selects bytes. The moves of [`TextEdit`] go by the visual order and by the
/// clusters of the font, so they cannot do this for each text.
fn select_bytes(world: &mut World, editor: Entity, bytes: Range<usize>) {
    world.resource_scope(|world, mut fonts: Mut<FontCx>| {
        world.resource_scope(|world, mut layouts: Mut<LayoutCx>| {
            if let Some(mut editable) = world.get_mut::<EditableText>(editor) {
                editable
                    .editor_mut()
                    .driver(&mut fonts, &mut layouts.0)
                    .select_byte_range(bytes.start, bytes.end);
            }
        });
    });
}

fn queue_edit(world: &mut World, editor: Entity, edit: TextEdit) {
    if let Some(mut editable) = world.get_mut::<EditableText>(editor) {
        editable.queue_edit(edit);
    }
}

/// Brings the editor from `old` to `new`, within its filter and its limit.
///
/// With `secret`, `old` and `new` are the real text, while the editor holds one
/// mask character for each grapheme.
pub(super) fn apply_dom_change(
    world: &mut World,
    editor: Entity,
    old: &DomText,
    new: &DomText,
    secret: bool,
) {
    if old.text != new.text {
        let (mut bytes, mut text) = text_change(old, new);
        if secret {
            // Equal mask characters do not tell which of them are gone, so a
            // deletion writes the whole text.
            if text.is_empty() {
                (bytes, text) = (0..old.text.len(), &new.text);
            }
            bytes = editor_byte(world, editor, &old.text, bytes.start)
                ..editor_byte(world, editor, &old.text, bytes.end);
        }
        select_bytes(world, editor, bytes);
        queue_edit(
            world,
            editor,
            if text.is_empty() {
                TextEdit::Backspace
            } else {
                TextEdit::Insert(text.into())
            },
        );
        if let Err(error) = world.run_system_cached(apply_text_edits) {
            bevy::log::error!("on-screen keyboard: {error}");
        }
    }
    let mut start = byte_at(&new.text, new.selection.0);
    let mut end = byte_at(&new.text, new.selection.1);
    if secret {
        start = editor_byte(world, editor, &new.text, start);
        end = editor_byte(world, editor, &new.text, end);
    }
    select_bytes(world, editor, start..end);
    // A queued edit stops the fields from writing their older state to the
    // editor in this frame. The first one also scrolls to the caret.
    let keep_selection = if start == end {
        TextEdit::CollapseSelection
    } else {
        TextEdit::ScrollBy(Vec2::ZERO)
    };
    queue_edit(world, editor, keep_selection);
}

#[cfg(test)]
mod tests {
    use super::{DomText, apply_dom_change, editor_text, text_change};
    use crate::input::FormFieldState;
    use crate::input::native_text::tests::shaped_native_app;
    use bevy::text::EditableText;

    fn dom(text: &str, start: usize, end: usize) -> DomText {
        DomText {
            text: text.into(),
            selection: (start, end),
        }
    }

    #[test]
    fn the_caret_decides_between_equal_characters() {
        for (old, new, change) in [
            (dom("aa", 1, 1), dom("aaa", 2, 2), (1..1, "a")),
            (dom("aaa", 2, 2), dom("aa", 1, 1), (1..2, "")),
            (dom("form ", 5, 5), dom("from ", 5, 5), (1..3, "ro")),
            (dom("e", 1, 1), dom("e\u{301}", 2, 2), (0..1, "e\u{301}")),
            (dom("😀", 2, 2), dom("😀!", 3, 3), (4..4, "!")),
        ] {
            assert_eq!(text_change(&old, &new), change, "{old:?} to {new:?}");
        }
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn the_editor_follows_the_element() {
        let (mut app, entity) = shaped_native_app(FormFieldState::new("name", ""));
        let mut old = dom("", 0, 0);
        for new in [
            // Typed, and corrected by the keyboard.
            dom("form", 4, 4),
            dom("from ", 5, 5),
            dom("from end", 8, 8),
            // Selected, and replaced in the middle.
            dom("from end", 0, 4),
            dom("👨‍👩‍👧 end", 8, 8),
            dom("👨‍👩‍👧é end", 9, 9),
            // Deleted: a character, a word, all.
            dom("👨‍👩‍👧 end", 8, 8),
            dom("👨‍👩‍👧 end", 12, 12),
            dom("👨‍👩‍👧 ", 9, 9),
            dom("", 0, 0),
            // From right to left.
            dom("שלום abc", 8, 8),
            dom("שלום abc", 1, 3),
            dom("שxם abc", 2, 2),
        ] {
            let editable = app.world().get::<EditableText>(entity).expect("mirror");
            assert_eq!(editor_text(editable, None), old);
            apply_dom_change(app.world_mut(), entity, &old, &new, false);
            app.update();
            let editable = app.world().get::<EditableText>(entity).expect("mirror");
            assert_eq!(editor_text(editable, None), new);
            app.update();
            old = new;
        }
    }

    /// Two changes in one frame reach the editor in their order.
    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn changes_of_one_frame_add_up() {
        let (mut app, entity) = shaped_native_app(FormFieldState::new("name", ""));
        let steps = [
            dom("", 0, 0),
            dom("a", 1, 1),
            dom("ab", 2, 2),
            dom("Xab", 1, 1),
        ];
        for pair in steps.windows(2) {
            apply_dom_change(app.world_mut(), entity, &pair[0], &pair[1], false);
        }
        app.update();
        let editable = app.world().get::<EditableText>(entity).expect("mirror");
        assert_eq!(editor_text(editable, None), steps[3]);
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn the_masked_editor_follows_the_real_text() {
        let (mut app, entity) = shaped_native_app(FormFieldState::new("pass", "").masked(true));
        let mut old = dom("", 0, 0);
        for new in [
            // Typed, and corrected by the keyboard.
            dom("abc", 3, 3),
            dom("aXbc", 2, 2),
            // Selected, and replaced in the middle.
            dom("aXbc", 0, 2),
            dom("👨‍👩‍👧bc", 8, 8),
            dom("👨‍👩‍👧é bc", 10, 10),
            // Deleted: a character, all.
            dom("👨‍👩‍👧 bc", 8, 8),
            dom("", 0, 0),
            // A password manager replaces a long text with a short one.
            dom("longerpassword", 14, 14),
            dom("pw", 2, 2),
            // The rest of the old text, with the caret at the end.
            dom("xsecret", 7, 7),
            dom("secret", 6, 6),
        ] {
            let value = app
                .world()
                .get::<FormFieldState>(entity)
                .expect("field")
                .value
                .clone();
            assert_eq!(value, old.text);
            assert_eq!(
                editor_text(
                    app.world().get::<EditableText>(entity).expect("mirror"),
                    Some(&value)
                ),
                old
            );
            apply_dom_change(app.world_mut(), entity, &old, &new, true);
            app.update();
            // The pull re-masks the buffer and queues the caret for the next frame.
            app.update();
            let value = app
                .world()
                .get::<FormFieldState>(entity)
                .expect("field")
                .value
                .clone();
            assert_eq!(value, new.text);
            let editable = app.world().get::<EditableText>(entity).expect("mirror");
            assert!(
                editable.value().chars().all(|ch| ch == '\u{2022}'),
                "the editor holds only mask characters"
            );
            assert_eq!(editor_text(editable, Some(&value)), new);
            old = new;
        }
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing mirror in the native fixture is a test-setup failure"
    )]
    fn masked_changes_of_one_frame_add_up() {
        let (mut app, entity) = shaped_native_app(FormFieldState::new("pass", "").masked(true));
        let steps = [
            dom("", 0, 0),
            dom("a", 1, 1),
            dom("ab", 2, 2),
            dom("Xab", 1, 1),
        ];
        for pair in steps.windows(2) {
            apply_dom_change(app.world_mut(), entity, &pair[0], &pair[1], true);
        }
        app.update();
        app.update();
        let field = app.world().get::<FormFieldState>(entity).expect("field");
        assert_eq!(field.value, "Xab");
        let editable = app.world().get::<EditableText>(entity).expect("mirror");
        assert!(editable.value().chars().all(|ch| ch == '\u{2022}'));
        assert_eq!(editor_text(editable, Some(&field.value)), steps[3]);
    }
}

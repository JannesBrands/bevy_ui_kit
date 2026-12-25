//! The changes between the text of an HTML element and of an editor.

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

/// Text and selection of `editable`.
pub(super) fn editor_text(editable: &EditableText) -> DomText {
    let text = editable.value().to_string();
    let range = editable.editor().raw_selection().text_range();
    let utf16 = |byte| {
        text.char_indices()
            .take_while(|(index, _)| *index < byte)
            .map(|(_, char)| char.len_utf16())
            .sum()
    };
    let selection = (utf16(range.start), utf16(range.end));
    DomText { text, selection }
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
pub(super) fn apply_dom_change(world: &mut World, editor: Entity, old: &DomText, new: &DomText) {
    if old.text != new.text {
        let (bytes, text) = text_change(old, new);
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
    let start = byte_at(&new.text, new.selection.0);
    let end = byte_at(&new.text, new.selection.1);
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
            assert_eq!(editor_text(editable), old);
            apply_dom_change(app.world_mut(), entity, &old, &new);
            app.update();
            let editable = app.world().get::<EditableText>(entity).expect("mirror");
            assert_eq!(editor_text(editable), new);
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
            apply_dom_change(app.world_mut(), entity, &pair[0], &pair[1]);
        }
        app.update();
        let editable = app.world().get::<EditableText>(entity).expect("mirror");
        assert_eq!(editor_text(editable), steps[3]);
    }
}

//! The underline of the text that the on-screen keyboard still composes.
//!
//! As in Flutter, this text is already in the value of the field. Android
//! composes each word, so a search field would otherwise not follow the input.
//! Bevy underlines only the text that is not yet in the value.

use super::editing::{DomText, byte_at};
use bevy::app::{App, PostUpdate};
use bevy::ecs::prelude::*;
use bevy::math::{Rect, Vec2};
use bevy::text::{EditableText, RunGeometry, TextBrush, TextLayoutInfo};
use bevy::ui::UiSystems;
use bevy::ui::widget::update_editable_text_layout;
use parley::{Affinity, Cursor, Layout, Selection};
use std::ops::Range;

/// The editor and the bytes of its text that the keyboard composes.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct SoftKeyboardComposition(pub(super) Option<(Entity, Range<usize>)>);

pub(super) fn register(app: &mut App) {
    app.init_resource::<SoftKeyboardComposition>().add_systems(
        PostUpdate,
        underline_composition
            .in_set(UiSystems::PostLayout)
            .after(update_editable_text_layout),
    );
}

/// The bytes of `composed` in `text`.
///
/// The browser reports the composed text without its place. The caret is in
/// the text or next to it. `start` is the place in the last frame.
pub(super) fn composed_range(
    text: &DomText,
    composed: &str,
    start: Option<usize>,
) -> Option<Range<usize>> {
    if composed.is_empty() {
        return None;
    }
    let caret = byte_at(&text.text, text.selection.1);
    let fits = |start: &usize| {
        (*start..=start + composed.len()).contains(&caret)
            && text
                .text
                .get(*start..)
                .is_some_and(|rest| rest.starts_with(composed))
    };
    start
        .filter(fits)
        .or_else(|| text.text.char_indices().map(|(start, _)| start).find(fits))
        .map(|start| start..start + composed.len())
}

/// Adds the lines to the layout of the editor, where Bevy draws them.
fn underline_composition(
    composition: Res<SoftKeyboardComposition>,
    mut underlined: Local<Option<Entity>>,
    mut editors: Query<(&EditableText, &mut TextLayoutInfo)>,
) {
    let current = composition.0.as_ref();
    if let Some(last) = *underlined
        && current.is_none_or(|(editor, _)| *editor != last)
    {
        *underlined = None;
        if let Ok((_, mut info)) = editors.get_mut(last) {
            info.preedit_underline_rects.clear();
        }
    }
    let Some((editor, bytes)) = current else {
        return;
    };
    if let Ok((editable, mut info)) = editors.get_mut(*editor)
        && let Some(layout) = editable.editor().try_layout()
    {
        let lines = underlines(layout, bytes, &info.run_geometry);
        if info.preedit_underline_rects != lines {
            info.preedit_underline_rects = lines;
        }
        *underlined = Some(*editor);
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "the layout has pixels as `f64`, and Bevy draws them as `f32`"
)]
fn underlines(layout: &Layout<TextBrush>, bytes: &Range<usize>, runs: &[RunGeometry]) -> Vec<Rect> {
    let cursor = |byte| Cursor::from_byte_index(layout, byte, Affinity::Downstream);
    let mut lines = Vec::new();
    Selection::new(cursor(bytes.start), cursor(bytes.end)).geometry_with(layout, |area, _| {
        for run in runs {
            let middle = f64::from(run.bounds.center().y);
            let start = run.bounds.min.x.max(area.x0 as f32);
            let end = run.bounds.max.x.min(area.x1 as f32);
            if (area.y0..area.y1).contains(&middle) && start < end {
                lines.push(Rect {
                    min: Vec2::new(start, run.underline_y),
                    max: Vec2::new(end, run.underline_y + run.underline_thickness),
                });
            }
        }
    });
    lines
}

#[cfg(test)]
mod tests {
    use super::{SoftKeyboardComposition, composed_range, register};
    use crate::input::FormFieldState;
    use crate::input::native_text::tests::shaped_native_app;
    use crate::input::soft_keyboard::editing::DomText;
    use bevy::ecs::prelude::*;
    use bevy::math::Rect;
    use bevy::text::TextLayoutInfo;

    #[test]
    fn the_composed_text_is_found_at_the_caret() {
        for (text, caret, composed, start, range) in [
            ("one one", 7, "one", None, Some(4..7)),
            ("one one", 2, "one", None, Some(0..3)),
            // The caret in the word, and between two equal texts.
            ("a hello", 4, "hello", None, Some(2..7)),
            ("aaaa", 2, "aa", None, Some(0..2)),
            ("aaaa", 2, "aa", Some(1), Some(1..3)),
            // An old place that no longer fits.
            ("b aa", 4, "aa", Some(0), Some(2..4)),
            ("é😀に", 4, "に", None, Some(6..9)),
            // The mask of a password, and nothing composed.
            ("••", 2, "ab", None, None),
            ("ab", 2, "", None, None),
        ] {
            let dom = DomText {
                text: text.into(),
                selection: (caret, caret),
            };
            assert_eq!(composed_range(&dom, composed, start), range, "{text}");
        }
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "a missing layout in the native fixture is a test-setup failure"
    )]
    fn only_the_composed_text_is_underlined() {
        let (mut app, entity) =
            shaped_native_app(FormFieldState::new("name", "").with_value("one two"));
        register(&mut app);
        let mut lines = |composition| -> Vec<Rect> {
            app.insert_resource(SoftKeyboardComposition(composition));
            app.update();
            let info = app.world().get::<TextLayoutInfo>(entity).expect("layout");
            info.preedit_underline_rects.clone()
        };
        // The field is narrow, so each word has its own line.
        let all = lines(Some((entity, 0..7)));
        let word = lines(Some((entity, 4..7)));
        let part = lines(Some((entity, 5..7)));
        assert_eq!((all.len(), word.len(), part.len()), (2, 1, 1));
        assert!(all[0].max.y < all[1].min.y);
        assert_eq!(all[1], word[0]);
        assert!(word[0].min.x < part[0].min.x && part[0].min.x < part[0].max.x);
        assert!(word[0].height() > 0.0);

        // No composition, and one in an editor that is gone.
        assert_eq!(lines(None), []);
        assert_eq!(lines(Some((Entity::PLACEHOLDER, 0..1))), []);
    }
}

//! Alignment of text that does not wrap.

use bevy::ecs::change_detection::{DetectChangesMut, Mut};
use bevy::ecs::query::{Changed, Or, With};
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::text::{Justify, LineBreak, TextLayout, TextLayoutInfo};
use bevy::ui::ComputedNode;
use bevy::ui::widget::Text;

/// Aligns text with [`LineBreak::NoWrap`] within its node.
///
/// Bevy shapes such text without a width, so [`Justify::Center`],
/// [`Justify::Right`], and [`Justify::End`] only align its lines with each
/// other, and the text stays at the left edge of a wider node. This also
/// applies to a [`crate::UiText`] with `max_lines(1)`.
///
/// Runs after Bevy's `text_system` and `update_editable_text_layout`, which
/// both write the layout of an editable text. Text that is wider than its
/// node stays at the left edge.
///
/// [`crate::TextLayoutMetrics`] come from the unaligned text, see
/// [`crate::TextLayoutMetrics::aligned_to`].
pub fn align_unwrapped_text_system(
    mut texts: Query<
        (&TextLayout, &ComputedNode, &mut TextLayoutInfo),
        (
            With<Text>,
            Or<(Changed<TextLayoutInfo>, Changed<ComputedNode>)>,
        ),
    >,
) {
    for (layout, node, info) in &mut texts {
        if layout.linebreak != LineBreak::NoWrap {
            continue;
        }
        let share = match layout.justify {
            Justify::Center => 0.5,
            Justify::Right | Justify::End => 1.0,
            Justify::Start | Justify::Left | Justify::Justified => continue,
        };
        let free = (node.content_box().width() - info.size.x).max(0.0);
        shift_to(info, free * share);
    }
}

/// Left edge of the leftmost run, `None` without any text.
pub(super) fn left_edge(info: &TextLayoutInfo) -> Option<f32> {
    info.run_geometry
        .iter()
        .map(|run| run.bounds.min.x)
        .reduce(f32::min)
}

/// Moves the text so that its leftmost run starts at `start`. Bevy places
/// that run at `0.0`, so a text that was moved before does not move again.
fn shift_to(mut info: Mut<TextLayoutInfo>, start: f32) {
    let Some(current) = left_edge(&info) else {
        return;
    };
    let delta = Vec2::new(start - current, 0.0);
    if delta.x.abs() < 0.01 {
        return;
    }
    // Only this system and the renderer depend on the position, so the
    // layout does not count as changed again.
    let info = info.bypass_change_detection();
    for glyph in &mut info.glyphs {
        glyph.position += delta;
    }
    for run in &mut info.run_geometry {
        run.bounds.min += delta;
        run.bounds.max += delta;
    }
    for (_, _, rect) in &mut info.inline_boxes {
        rect.min += delta;
        rect.max += delta;
    }
}

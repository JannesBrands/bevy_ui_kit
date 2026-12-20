//! Classic segmented-control painting, split from `segmented.rs` for
//! the LOC limit (WP-10): the per-segment background/text fade paint
//! shared by the press, activation, and step paths.

use super::segmented::CupertinoSegmentedControlState;
use super::shared::{CupertinoControlPart, PartVisuals};
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::Query;

/// Paints every segment of a classic segmented control.
pub(super) fn paint_classic_segments(
    children: &Children,
    state: &CupertinoSegmentedControlState,
    parts: &mut Query<PartVisuals<'_>>,
) {
    for child in children.iter().copied() {
        let Ok((part, _, _, _, background, _, _, _, text_color, _)) = parts.get_mut(child) else {
            continue;
        };
        let CupertinoControlPart::Segment(value) = *part else {
            continue;
        };
        let Some(index) = state
            .values
            .iter()
            .position(|candidate| *candidate == value)
        else {
            continue;
        };
        let selected = state.selected_index == Some(index);
        let (fade_bg, fade_text) = state.segment_fades.get(index).map_or_else(
            || state.segment_colors(index),
            |fade| (fade.background(), fade.text_color()),
        );
        // Pressed paint wins over the fade fill for the pressed
        // *unselected* segment only (Flutter `_onTapDown` ignores the
        // selected segment, `segmented_control.dart:403-459`).
        let fade_bg = if state.pressed_index == Some(index) && !selected {
            state.pressed_color
        } else {
            fade_bg
        };
        if let Some(mut background) = background {
            background.0 = fade_bg;
        }
        if let Some(mut text_color) = text_color {
            text_color.0 = fade_text;
        }
    }
}

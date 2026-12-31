//! Classic segmented-control painting, split from `segmented.rs` for
//! the LOC limit (WP-10): the per-segment background/text fade paint
//! shared by the press, activation, and step paths.

use super::segmented::CupertinoSegmentedControlState;
use super::segmented_shared::{
    blended_against_backdrop_dynamic, exact_against_backdrop_dynamic,
    solved_against_backdrop_dynamic,
};
use super::shared::{CupertinoControlPart, PartVisuals};
use crate::foundations::colors::CupertinoDynamicColor;
use crate::foundations::theme::{CupertinoBgColor, CupertinoBorderColor, CupertinoTextColor};
use bevy::ecs::bundle::Bundle;
use bevy::ecs::component::Component;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::With;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Query;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{BackgroundColor, BorderColor};
use bevy::ui::Node;
use bevy::ui_widgets::RadioButton as UiRadioButton;
use bevy_ui_foundation::{SemanticsProperties, TapSlopGuard, TapSlopTracker};

/// Paints every segment of a classic segmented control.
///
/// Translucent nominal colours (the 20 % pressed fill, the fading
/// selection fill that starts from it, the 50 % disabled fill and
/// disabled text) are re-solved against the scaffold backdrop (the
/// fill) and against the opaque fill composite (the text) so Bevy's
/// linear blend lands on Flutter's sRGB blend over the page.
/// Theme-derived colours take the exact colour+alpha solve;
/// explicit host colours keep their RGB under the matched-alpha
/// solve. Opaque colours solve to themselves under both.
pub(super) fn paint_classic_segments(
    children: &Children,
    state: &CupertinoSegmentedControlState,
    parts: &mut Query<PartVisuals<'_>>,
    label_marker: &Query<(), With<ClassicSegmentLabel>>,
    segment_children: &Query<&Children>,
    commands: &mut Commands,
) {
    for child in children.iter().copied() {
        let Ok((part, _, _, _, background, _, _, _, _, _)) = parts.get_mut(child) else {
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
        let (paint_bg, paint_text) =
            classic_paint_colors(state, value, selected, &fade_bg, &fade_text);
        if let Some(mut background) = background {
            background.0 = paint_bg;
        }
        // The label binding writes through Commands: a direct
        // `&mut CupertinoTextColor` query would conflict with the
        // `PartVisuals` tuple's binding access in the same systems.
        if let Some(label_entity) = segment_children.get(child).ok().and_then(|label_children| {
            label_children
                .iter()
                .copied()
                .find(|label| label_marker.contains(*label))
        }) {
            commands
                .entity(label_entity)
                .insert(CupertinoTextColor(paint_text));
        }
    }
}

/// Solves one segment's nominal `(background, text)` pair for paint
/// (see [`paint_classic_segments`]): exact solves for theme-derived
/// colours, matched-alpha solves when any colour in the chain is
/// an explicit host colour. Shared by the spawn path so the first
/// frame already paints the solved colours.
pub(super) fn classic_paint_colors(
    state: &CupertinoSegmentedControlState,
    value: u32,
    selected: bool,
    fade_bg: &CupertinoDynamicColor,
    fade_text: &CupertinoDynamicColor,
) -> (CupertinoDynamicColor, CupertinoDynamicColor) {
    // Exact solves apply to theme-derived colours; any explicit
    // host colour in the fade chain keeps the matched solve so
    // its RGB stays verbatim.
    let all_derived = state.selected_color_from_primary
        && state.unselected_color_from_contrasting
        && state.pressed_color_from_primary;
    let disabled = state.is_segment_disabled(value);
    let bg_exact = if disabled && state.disabled_color.is_none() {
        if selected {
            state.selected_color_from_primary
        } else {
            state.unselected_color_from_contrasting
        }
    } else {
        all_derived
    };
    let text_exact = if disabled {
        state.disabled_text_color_from_default
    } else {
        all_derived
    };
    let paint_bg = if bg_exact {
        exact_against_backdrop_dynamic(&state.scaffold_color, fade_bg, 1.0)
    } else {
        solved_against_backdrop_dynamic(&state.scaffold_color, fade_bg, 1.0)
    };
    let backdrop = blended_against_backdrop_dynamic(&state.scaffold_color, fade_bg, 1.0);
    let paint_text = if text_exact {
        exact_against_backdrop_dynamic(&backdrop, fade_text, 1.0)
    } else {
        solved_against_backdrop_dynamic(&backdrop, fade_text, 1.0)
    };
    (paint_bg, paint_text)
}

/// Marker of a classic segment's centred label child.
///
/// Flutter lays the segment child out as a `Center` wrapping the
/// label (`segmented_control.dart:483`), so the kit segment is a
/// plain container and this child carries the text at its natural
/// line height, centred by the container's alignment — the same
/// structure as the list tile and button labels.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ClassicSegmentLabel;

/// Spawn bundle of one classic segment.
///
/// A named `Bundle` lifts the 15-component tuple-bundle limit that
/// previously forced a separate `TabIndex` insert after spawning the
/// segment tuple.
#[derive(Bundle)]
pub(super) struct ClassicSegmentBundle {
    pub(super) part: CupertinoControlPart,
    pub(super) background: BackgroundColor,
    pub(super) background_binding: CupertinoBgColor,
    pub(super) border: BorderColor,
    // Separator colour binding: the foundation theme sync re-resolves
    // the segment's `BorderColor` from this binding on a theme flip,
    // so the separator (the one painted border side) never goes stale
    // (WP-10/C24). The zero-width sides are invisible, so repainting
    // all four sides with the one separator colour is harmless.
    pub(super) border_binding: CupertinoBorderColor,
    pub(super) radio_button: UiRadioButton,
    pub(super) tap_slop_guard: TapSlopGuard,
    pub(super) tap_slop_tracker: TapSlopTracker,
    pub(super) picking_interaction: PickingInteraction,
    pub(super) pickable: Pickable,
    pub(super) accessibility: SemanticsProperties,
    pub(super) node: Node,
    pub(super) child_of: ChildOf,
}

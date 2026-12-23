//! Radio painting: the ring/dot/glyph paint and the shared
//! group-selection application used by the observers.

use super::super::shared::{
    CupertinoControlPart, PartVisuals, apply_radio_checked_projection, blend_over_dynamic,
    pressed_overlay_color,
};
use super::group::{CupertinoRadioGroup, CupertinoRadioGroupState, CupertinoRadioGroupTracker};
use super::state::{
    CupertinoRadioChanged, CupertinoRadioState, RADIO_BORDER_DP, RADIO_DEFAULT_BORDER_COLOR,
    RADIO_DISABLED_BORDER_COLOR, RADIO_DISABLED_FILL_COLOR, RADIO_DOT_DP,
};
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::{Commands, Query};
use bevy::ui::{UiRect, Val};
use bevy_ui_foundation::ControlledSync;

/// Binary paint table of a radio (`_RadioPainter.paint`,
/// `radio.dart:514-545`): value + disabled + pressed only — no
/// progress lerps and the dot is the fixed 5.95 dp circle.
///
/// * ring fill: checkmark style → none; disabled → white at 50 %;
///   selected → `active_color`; else `inactive_color`;
/// * ring border: transparent while selected-and-enabled, the
///   disabled border while disabled, else the default border
///   (audit B2 deviation: an unselected checkmark-style radio keeps
///   the default/disabled resting ring instead of painting nothing —
///   a fully transparent control is invisible until selected);
/// * dot: `fill_color` (disabled-selected falls back to the disabled
///   inner colour unless `fill_color` was set explicitly — sentinel
///   default), sized 5.95 dp only while selected;
/// * checkmark glyph paints the effective active colour.
///
/// A held pointer blends the pressed overlay over the ring fill. The
/// dark-mode opacity gradients Flutter paints are dropped (uniform
/// fills only). The 3.0-wide focus ring at radius+1.5 paints through
/// the `CupertinoFocusHalo` marker on the ring part (CUP-21).
pub(super) fn radio_paint(
    state: &CupertinoRadioState,
) -> (
    CupertinoDynamicColor,
    CupertinoDynamicColor,
    f32,
    CupertinoDynamicColor,
    f32,
    CupertinoDynamicColor,
) {
    let ring_fill = if state.use_checkmark_style {
        CupertinoDynamicColor::new(Color::NONE)
    } else if state.disabled {
        CupertinoColors::WHITE.with_alpha(0.5)
    } else if state.selected {
        state.active_color
    } else {
        state.inactive_color
    };
    let ring_fill = if state.pressed && !state.use_checkmark_style {
        blend_over_dynamic(pressed_overlay_color(), ring_fill)
    } else {
        ring_fill
    };
    // Audit B2: the checkmark style no longer suppresses the resting
    // ring — only the selected-and-enabled state (whose checkmark
    // glyph is the visible affordance) stays borderless, exactly
    // like the dot style.
    let (ring_border, ring_border_width) = if state.selected && !state.disabled {
        (CupertinoDynamicColor::new(Color::NONE), 0.0)
    } else if state.disabled {
        (RADIO_DISABLED_BORDER_COLOR, RADIO_BORDER_DP)
    } else {
        (RADIO_DEFAULT_BORDER_COLOR, RADIO_BORDER_DP)
    };
    let dot = if state.use_checkmark_style {
        CupertinoDynamicColor::new(Color::NONE)
    } else if state.disabled
        && state.selected
        && state.fill_color == super::state::RADIO_DEFAULT_FILL_COLOR
    {
        RADIO_DISABLED_FILL_COLOR
    } else {
        state.fill_color
    };
    let dot_size = if state.selected && !state.use_checkmark_style {
        RADIO_DOT_DP
    } else {
        0.0
    };
    let glyph_color = if state.use_checkmark_style {
        if state.disabled {
            CupertinoColors::WHITE.with_alpha(0.5)
        } else {
            state.active_color
        }
    } else {
        CupertinoDynamicColor::new(Color::NONE)
    };
    (
        ring_fill,
        ring_border,
        ring_border_width,
        dot,
        dot_size,
        glyph_color,
    )
}

/// Paints the radio ring, dot, and checkmark.
pub(super) fn paint_radio(
    children: &Children,
    state: &CupertinoRadioState,
    parts: &mut Query<PartVisuals<'_>>,
) {
    let (ring_fill, ring_border, ring_border_width, dot, dot_size, glyph_color) =
        radio_paint(state);
    let glyph = if state.selected && state.use_checkmark_style {
        "\u{2713}"
    } else {
        ""
    };
    for child in children.iter().copied() {
        let Ok((part, node, _, _, background, border, text, _, text_color, _)) =
            parts.get_mut(child)
        else {
            continue;
        };
        match *part {
            CupertinoControlPart::RadioRing => {
                if let Some(mut background) = background {
                    background.0 = ring_fill;
                }
                if let Some(mut border) = border {
                    border.0 = ring_border;
                }
                if let Some(mut node) = node {
                    node.border = UiRect::all(Val::Px(ring_border_width));
                }
            }
            CupertinoControlPart::RadioDot => {
                if let Some(mut background) = background {
                    background.0 = dot;
                }
                if let Some(mut node) = node {
                    node.width = Val::Px(dot_size);
                    node.height = Val::Px(dot_size);
                }
            }
            CupertinoControlPart::RadioGlyph => {
                if let Some(mut text) = text {
                    glyph.clone_into(&mut text.0);
                }
                if let Some(mut text_color) = text_color {
                    text_color.0 = glyph_color;
                }
            }
            _ => {}
        }
    }
}

/// Applies a group selection to the group state, every member, and their
/// `Checked` projection, returning whether anything changed.
///
/// `winner` is the resolved member entity when known (activation paths); otherwise the member
/// carrying `winner_value` wins.
///
/// The consensus marker is adopted with the write so the sync system never re-reads this
/// correction as a fresh Bevy-side edit. Emits [`CupertinoRadioChanged`] for the newly
/// selected member when `emit` and the selection moved.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for group, members, and parts"
)]
pub(super) fn apply_cupertino_radio_selection(
    owner: Entity,
    winner: Option<Entity>,
    winner_value: Option<u32>,
    radios: &mut Query<(
        Entity,
        &mut CupertinoRadioState,
        &Children,
        Option<&CupertinoRadioGroup>,
    )>,
    mut groups: Query<&mut CupertinoRadioGroupState>,
    mut syncs: Query<(
        &mut ControlledSync<Option<u32>>,
        &mut CupertinoRadioGroupTracker,
    )>,
    parts: &mut Query<PartVisuals<'_>>,
    commands: &mut Commands,
    emit: bool,
) -> bool {
    // Resolve the winner entity from the value when the caller only knows
    // the value (group-originated changes).
    let winner_entity = winner.or_else(|| {
        let value = winner_value?;
        let mut found = None;
        for (entity, state, _, marker) in &mut *radios {
            if marker.is_some_and(|marker| marker.0 == owner) && state.value == value {
                found = Some(entity);
                break;
            }
        }
        found
    });
    let previous = groups
        .get(owner)
        .ok()
        .and_then(|group| group.selected_value);
    let mut changed = false;
    let mut member_entities = Vec::new();
    let mut checked_members = Vec::new();
    for (entity, mut state, children, marker) in &mut *radios {
        if marker.is_none_or(|marker| marker.0 != owner) {
            continue;
        }
        member_entities.push(entity);
        let should_select = winner_entity == Some(entity);
        checked_members.push((entity, should_select));
        if state.set_selected(should_select) {
            changed = true;
            paint_radio(children, &state, parts);
        }
    }
    apply_radio_checked_projection(commands, checked_members);
    if let Ok(mut group) = groups.get_mut(owner) {
        if group.selected_value != winner_value {
            changed = true;
        }
        group.selected_value = winner_value;
    }
    if let Ok((mut controlled_sync, mut tracker)) = syncs.get_mut(owner) {
        controlled_sync.adopt(winner_value);
        tracker.members = member_entities;
    }
    let selection_moved = previous != winner_value || (previous.is_none() && changed);
    if emit
        && selection_moved
        && let (Some(entity), Some(value)) = (winner_entity, winner_value)
    {
        commands.trigger(CupertinoRadioChanged { entity, value });
    }
    changed
}

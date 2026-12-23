//! Shared layout, text, and status helpers for the Cupertino selection samples.

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoSegmentedChanged, CupertinoSegmentedControlState,
    CupertinoSlidingSegmentedControlState,
};

pub(super) use super::super::shared::{
    spawn_caption, spawn_card, spawn_node, spawn_row, spawn_text, spawn_text_weighted, status_pill,
    update_status, wrap_text,
};

/// Maps a segmented control root back to its readout and label table.
#[derive(Component)]
pub(super) struct SegmentReadout {
    pub title: &'static str,
    pub labels: &'static [&'static str],
    pub readout: Entity,
    pub status: Entity,
}

/// Updates the segment readout and status texts when a segmented control changes.
pub(super) fn on_segmented_changed(
    changed: On<CupertinoSegmentedChanged>,
    infos: Query<&SegmentReadout>,
    classic: Query<&CupertinoSegmentedControlState>,
    sliding: Query<&CupertinoSlidingSegmentedControlState>,
    mut texts: Query<&mut Text>,
) {
    let Ok(info) = infos.get(changed.entity) else {
        return;
    };
    // The emitted value is an application-defined segment value, not a
    // label index: resolve it through the control's own value list
    // (classic or sliding state) before indexing the label table.
    let position = classic
        .get(changed.entity)
        .ok()
        .and_then(|state| {
            state
                .values
                .iter()
                .position(|value| *value == changed.value)
        })
        .or_else(|| {
            sliding.get(changed.entity).ok().and_then(|state| {
                state
                    .values
                    .iter()
                    .position(|value| *value == changed.value)
            })
        });
    let label = position
        .and_then(|index| info.labels.get(index))
        .copied()
        .unwrap_or("segment");
    update_status(
        &mut texts,
        info.readout,
        format!("{}: {label} (value {})", info.title, changed.value),
    );
    update_status(
        &mut texts,
        info.status,
        format!(
            "CupertinoSegmentedChanged: {} selected {label} (value {})",
            info.title, changed.value
        ),
    );
}

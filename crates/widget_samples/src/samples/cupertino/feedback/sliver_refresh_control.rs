//! `CUP-B05`: `CupertinoSliverRefreshControl`
//! (`cupertino-cupertinosliverrefreshcontrol`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoSegmentedChanged, CupertinoSegmentedControl, CupertinoThemeData,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_dark_log_panel, spawn_node, spawn_row, spawn_text,
    spawn_text_weighted,
};
use super::refresh_common::{
    RefreshPhaseLabel, RefreshSpec, RefreshTriggerLog, register_refresh_systems,
    spawn_complete_button, spawn_refresh_list,
};

/// Marks the segmented control that selects the refresh geometry preset.
#[derive(Component)]
struct RefreshPresetControl;

/// Marks the text showing the active refresh geometry settings.
#[derive(Component)]
struct RefreshConfigLabel;

/// Marks the holder rebuilt with a new list when the preset changes.
#[derive(Component)]
struct RefreshListHolder;

/// Builds the `CUP-B05` page for comparing refresh geometry presets.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoSliverRefreshControl",
        "Drag the custom bouncing scroll view down, compare default and customized trigger distances, indicator extents, and spinner radii, and watch the phase log.",
    );
    register_refresh_systems(cx);
    let theme = cx.cupertino_theme;
    let (name, spec) = preset(0);

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Custom pull-to-refresh builder",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "CupertinoSliverRefreshControl exposes trigger_distance, indicator_extent, and radius. Because bevy_ui has no sliver protocol, it spawns as an absolute overlay pinned to the scroll viewport top; binding scroll_entity feeds the binding view's leading overscroll into pull and the drag-end edge into release.",
    );
    let preset_row = spawn_row(cx, controls, 10.0);
    let segmented =
        CupertinoSegmentedControl::new([(0_u32, "Default"), (1, "Compact"), (2, "Tall")], Some(0))
            .spawn(cx.commands, preset_row, theme);
    cx.commands
        .entity(segmented)
        .insert(RefreshPresetControl)
        .observe(on_preset_changed);
    let config = spawn_text(
        cx,
        controls,
        format_config(name, &spec),
        12.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(config).insert(RefreshConfigLabel);
    let phase = spawn_text(
        cx,
        controls,
        "Phase: inactive · pulled 0/100 dp · 0% · armed: false",
        13.0,
        CupertinoColors::LABEL,
    );
    cx.commands.entity(phase).insert(RefreshPhaseLabel);
    let log = spawn_dark_log_panel(
        cx,
        controls,
        "Refresh log: 0 trigger(s) · drag the list past the preset trigger distance",
    );
    cx.commands
        .entity(log)
        .insert(RefreshTriggerLog { triggers: 0 });
    let buttons = spawn_row(cx, controls, 8.0);
    let _ = spawn_complete_button(cx, buttons);
    spawn_caption(
        cx,
        buttons,
        "Auto-completes after 1.6 s in the refresh hold; during that hold, Complete Refresh finishes immediately.",
    );

    let list_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        list_card,
        "Bound bouncing scroll view · 24 rows",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        list_card,
        "Use .scroll_entity(view) (alias .bind_scroll) and spawn the control under the same view. The view needs ScrollPhysics::Bouncing; a clamping view never overscrolls and can never arm. Changing the preset rebuilds this list and control.",
    );
    let holder = spawn_node(
        cx,
        list_card,
        Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            ..default()
        },
    );
    cx.commands.entity(holder).insert(RefreshListHolder);
    let _ = spawn_refresh_list(cx.commands, holder, theme, spec, 24);
}

/// Maps a preset index to its name and geometry, defaulting to the default preset.
fn preset(value: u32) -> (&'static str, RefreshSpec) {
    match value {
        1 => (
            "Compact",
            RefreshSpec {
                trigger: 64.0,
                extent: 44.0,
                radius: 11.0,
            },
        ),
        2 => (
            "Tall",
            RefreshSpec {
                trigger: 128.0,
                extent: 72.0,
                radius: 16.0,
            },
        ),
        _ => (
            "Default",
            RefreshSpec {
                trigger: 100.0,
                extent: 60.0,
                radius: 14.0,
            },
        ),
    }
}

/// Formats a preset name and geometry for the configuration label.
fn format_config(name: &str, spec: &RefreshSpec) -> String {
    format!(
        "Preset: {name} · trigger {:.0} dp · extent {:.0} dp · radius {:.0} dp · linked scroll entity",
        spec.trigger, spec.extent, spec.radius
    )
}

/// Rebuilds the refresh list and control for the newly selected preset.
fn on_preset_changed(
    changed: On<CupertinoSegmentedChanged>,
    controls: Query<&RefreshPresetControl>,
    holders: Query<Entity, With<RefreshListHolder>>,
    theme: Res<CupertinoThemeData>,
    mut config_labels: Query<&mut Text, With<RefreshConfigLabel>>,
    mut commands: Commands,
) {
    if controls.get(changed.entity).is_err() {
        return;
    }
    let (name, spec) = preset(changed.value);
    let label = format_config(name, &spec);
    for holder in &holders {
        commands.entity(holder).despawn_children();
        let _ = spawn_refresh_list(&mut commands, holder, &theme, spec, 24);
    }
    for mut text in &mut config_labels {
        text.0.clone_from(&label);
    }
}

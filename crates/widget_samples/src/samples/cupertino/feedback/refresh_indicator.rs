//! `CUP-B04`: `CupertinoRefreshIndicator`
//! (`cupertino-cupertinorefreshindicator`).

use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoColors;

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_dark_log_panel, spawn_row, spawn_text, spawn_text_weighted,
};
use super::refresh_common::{
    RefreshPhaseLabel, RefreshSpec, RefreshTriggerLog, register_refresh_systems,
    spawn_complete_button, spawn_refresh_list,
};

/// Builds the `CUP-B04` page demonstrating the refresh indicator state machine.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoRefreshIndicator",
        "Pull the bouncing list downward to arm a refresh at the trigger distance, release to enter the refresh hold, and watch the spinner complete and retract.",
    );
    register_refresh_systems(cx);

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Pull-to-refresh state machine",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "CupertinoRefreshIndicator marks the activity indicator child driven by CupertinoRefreshControlState. Pull below 100 dp to watch the determinate spinner retract; cross 100 dp to emit CupertinoRefreshTriggered and request a medium haptic, release to hold the 60 dp extent, then complete to retract under the spring.",
    );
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
        "Refresh log: 0 trigger(s) · pull past 100 dp to cross the threshold",
    );
    cx.commands
        .entity(log)
        .insert(RefreshTriggerLog { triggers: 0 });
    let buttons = spawn_row(cx, controls, 8.0);
    let _ = spawn_complete_button(cx, buttons);
    spawn_caption(
        cx,
        buttons,
        "Refresh auto-completes after 1.6 s in the hold; during that hold, you can finish it immediately.",
    );

    let list_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        list_card,
        "Bouncing scroll view · 24 rows",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        list_card,
        "The refresh control is an absolute overlay with no sliver layout height. It needs ScrollPhysics::Bouncing so drags at the top open the leading overscroll that feeds the pull extent.",
    );
    let _ = spawn_refresh_list(
        cx.commands,
        list_card,
        cx.cupertino_theme,
        RefreshSpec {
            trigger: 100.0,
            extent: 60.0,
            radius: 14.0,
        },
        24,
    );
}

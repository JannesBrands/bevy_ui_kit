//! `CUP-B02`: `CupertinoLinearActivityIndicator`
//! (`cupertino-cupertinolinearactivityindicator`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoDynamicColor, CupertinoLinearActivityIndicator,
    CupertinoLinearActivityIndicatorState, CupertinoSegmentedChanged, CupertinoSegmentedControl,
    CupertinoSlider, CupertinoSliderChanged, CupertinoSliderState, CupertinoThemeData,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    small_button, spawn_caption, spawn_card, spawn_column, spawn_dark_log_panel, spawn_node,
    spawn_row, spawn_scroll_body, spawn_text, spawn_text_weighted,
};

/// Stores the live loader progress, speed, running flag, height choice, and
/// colour choice.
#[derive(Component, Clone, Copy)]
struct LinearDemoState {
    progress: f32,
    speed: f32,
    running: bool,
    height_index: u32,
    color_index: u32,
}

impl Default for LinearDemoState {
    fn default() -> Self {
        Self {
            progress: 0.35,
            speed: 0.25,
            running: true,
            height_index: 1,
            color_index: 0,
        }
    }
}

/// Marks the live loader bar advanced by the demo system.
#[derive(Component)]
struct InteractiveLinear;

/// Marks the status line that describes the current loader settings.
#[derive(Component)]
struct LinearStatus;

/// Marks the button that plays or pauses the loader advance.
#[derive(Component)]
struct LinearRunButton;

/// Identifies which loader slider produced a change event.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum LinearSliderKind {
    Progress,
    Speed,
}

/// Identifies which loader segmented control produced a change event.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum LinearSegmentedKind {
    Height,
    Color,
}

/// Guards one-time registration of the loader advance system in the app schedule.
#[derive(Resource)]
struct LinearDemoSystemsRegistered;

/// Builds the `CUP-B02` page with an animated determinate loader and preset bars.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoLinearActivityIndicator",
        "Drive a determinate linear loader: animate progress at a configurable speed, drag progress and speed sliders, and compare heights and colours.",
    );
    let body = spawn_scroll_body(cx, page);
    let theme = cx.cupertino_theme;
    let state = LinearDemoState::default();

    let controls = spawn_card(cx, body);
    cx.commands.entity(controls).insert(state);
    spawn_text_weighted(
        cx,
        controls,
        "Animated determinate loader",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "The bar is determinate only: its track paints SYSTEM_FILL, the filled bar defaults to ACTIVE_BLUE, and the corner radius always follows half the height. A demo system advances progress at the chosen speed and wraps at 100%.",
    );
    let stage = spawn_node(
        cx,
        controls,
        Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(10.0),
            padding: UiRect::all(Val::Px(12.0)),
            border_radius: BorderRadius::all(Val::Px(10.0)),
            ..default()
        },
    );
    cx.commands.entity(stage).insert(BackgroundColor(
        theme.resolved_color(&CupertinoColors::SECONDARY_SYSTEM_BACKGROUND),
    ));
    let bar = CupertinoLinearActivityIndicator::new(state.progress)
        .height(height_for(state.height_index))
        .spawn(cx.commands, stage, theme);
    cx.commands.entity(bar).insert(InteractiveLinear);

    let progress_row = spawn_row(cx, controls, 10.0);
    spawn_caption(cx, progress_row, "Progress 0-100% (20 divisions)");
    let progress = CupertinoSlider::new(state.progress)
        .range(0.0, 1.0)
        .divisions(20)
        .width(250.0)
        .label("Linear loader progress")
        .spawn(cx.commands, progress_row, theme);
    cx.commands
        .entity(progress)
        .insert(LinearSliderKind::Progress)
        .observe(on_progress_changed);

    let speed_row = spawn_row(cx, controls, 10.0);
    spawn_caption(cx, speed_row, "Speed 0.05-1.0 per second (19 divisions)");
    let speed = CupertinoSlider::new(state.speed)
        .range(0.05, 1.0)
        .divisions(19)
        .width(250.0)
        .label("Linear loader speed")
        .spawn(cx.commands, speed_row, theme);
    cx.commands
        .entity(speed)
        .insert(LinearSliderKind::Speed)
        .observe(on_speed_changed);

    let height_row = spawn_row(cx, controls, 10.0);
    spawn_caption(cx, height_row, "Bar height");
    let height = CupertinoSegmentedControl::new(
        [(0_u32, "2 dp"), (1, "4.5 dp"), (2, "8 dp"), (3, "12 dp")],
        Some(1),
    )
    .spawn(cx.commands, height_row, theme);
    cx.commands
        .entity(height)
        .insert(LinearSegmentedKind::Height)
        .observe(on_height_changed);

    let color_row = spawn_row(cx, controls, 10.0);
    spawn_caption(cx, color_row, "Progress colour");
    let color = CupertinoSegmentedControl::new(
        [
            (0_u32, "Active blue"),
            (1, "System green"),
            (2, "System orange"),
            (3, "System red"),
        ],
        Some(0),
    )
    .spawn(cx.commands, color_row, theme);
    cx.commands
        .entity(color)
        .insert(LinearSegmentedKind::Color)
        .observe(on_color_changed);

    let button_row = spawn_row(cx, controls, 10.0);
    let run = small_button(cx, button_row, "Play / Pause");
    cx.commands
        .entity(run)
        .insert(LinearRunButton)
        .observe(on_toggle_run);
    spawn_caption(
        cx,
        button_row,
        "Dragging progress pauses animation; use Play / Pause to resume or freeze the advance.",
    );

    let status = spawn_dark_log_panel(cx, controls, format_linear_status(state));
    cx.commands.entity(status).insert(LinearStatus);

    let variants = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        variants,
        "Determinate presets",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let progress_row = spawn_row(cx, variants, 12.0);
    for (label, value) in [("0%", 0.0_f32), ("25%", 0.25), ("60%", 0.6), ("100%", 1.0)] {
        let cell = spawn_column(cx, progress_row, 4.0);
        cx.commands
            .entity(cell)
            .entry::<Node>()
            .and_modify(|mut node| node.width = Val::Px(190.0));
        spawn_text(cx, cell, label, 11.0, CupertinoColors::SECONDARY_LABEL);
        let _ = CupertinoLinearActivityIndicator::new(value)
            .height(4.5)
            .spawn(cx.commands, cell, theme);
    }
    let height_row = spawn_row(cx, variants, 12.0);
    for (label, progress, height_dp, color) in [
        ("2 dp", 0.6_f32, 2.0_f32, None),
        ("8 dp", 0.6, 8.0, None),
        (
            "12 dp · green",
            0.65,
            12.0,
            Some(CupertinoColors::SYSTEM_GREEN),
        ),
        (
            "8 dp · orange",
            0.65,
            8.0,
            Some(CupertinoColors::SYSTEM_ORANGE),
        ),
        ("4.5 dp · red", 0.65, 4.5, Some(CupertinoColors::SYSTEM_RED)),
    ] {
        let cell = spawn_column(cx, height_row, 4.0);
        cx.commands
            .entity(cell)
            .entry::<Node>()
            .and_modify(|mut node| node.width = Val::Px(160.0));
        spawn_text(cx, cell, label, 11.0, CupertinoColors::SECONDARY_LABEL);
        let mut builder = CupertinoLinearActivityIndicator::new(progress).height(height_dp);
        if let Some(color) = color {
            builder = builder.color(color);
        }
        let _ = builder.spawn(cx.commands, cell, theme);
    }

    cx.commands.queue(|world: &mut World| {
        if world.contains_resource::<LinearDemoSystemsRegistered>() {
            return;
        }
        world.insert_resource(LinearDemoSystemsRegistered);
        if let Some(mut schedules) = world.get_resource_mut::<Schedules>() {
            schedules.add_systems(Update, advance_linear_demo_system);
        }
    });
}

/// Maps a height choice index to its bar height in dp.
fn height_for(index: u32) -> f32 {
    match index {
        0 => 2.0,
        1 => 4.5,
        2 => 8.0,
        _ => 12.0,
    }
}

/// Maps a colour choice index to an optional overriding bar colour.
fn color_for(index: u32) -> Option<CupertinoDynamicColor> {
    match index {
        1 => Some(CupertinoColors::SYSTEM_GREEN),
        2 => Some(CupertinoColors::SYSTEM_ORANGE),
        3 => Some(CupertinoColors::SYSTEM_RED),
        _ => None,
    }
}

/// Returns the display name for a colour choice index used in the status line.
fn color_name(index: u32) -> &'static str {
    match index {
        1 => "system green",
        2 => "system orange",
        3 => "system red",
        _ => "active blue",
    }
}

/// Formats the loader progress, speed, state, height, and colour as status text.
fn format_linear_status(state: LinearDemoState) -> String {
    format!(
        "Loader: {:.0}% · speed {:.2}/s · {} · height {:.1} dp · color {}",
        state.progress.clamp(0.0, 1.0) * 100.0,
        state.speed,
        if state.running { "running" } else { "paused" },
        height_for(state.height_index),
        color_name(state.color_index)
    )
}

/// Advances the live loader progress each frame and mirrors it into the bar
/// and sliders.
fn advance_linear_demo_system(
    time: Option<Res<Time>>,
    mut states: Query<&mut LinearDemoState>,
    mut bars: Query<
        (&mut CupertinoLinearActivityIndicatorState, &mut Node),
        With<InteractiveLinear>,
    >,
    mut statuses: Query<&mut Text, With<LinearStatus>>,
    mut sliders: Query<(&mut CupertinoSliderState, &LinearSliderKind)>,
) {
    let dt = time.map_or(0.0, |time| time.delta_secs());
    for mut state in &mut states {
        if state.running {
            state.progress = (state.progress + state.speed * dt).rem_euclid(1.0);
        }
        let height = height_for(state.height_index);
        let color = color_for(state.color_index);
        for (mut bar, mut node) in &mut bars {
            if (bar.progress - state.progress).abs() > 1e-4 {
                bar.progress = state.progress;
            }
            if (bar.height_dp - height).abs() > 1e-4 {
                bar.height_dp = height;
            }
            if bar.color != color {
                bar.color = color;
            }
            if node.min_height != Val::Px(height) {
                node.min_height = Val::Px(height);
            }
        }
        for mut text in &mut statuses {
            text.0 = format_linear_status(*state);
        }
        if state.running {
            for (mut slider, kind) in &mut sliders {
                if *kind == LinearSliderKind::Progress
                    && (slider.value - state.progress).abs() > 1e-4
                {
                    slider.set_value(state.progress);
                }
            }
        }
    }
}

/// Sets the loader progress from the slider and pauses the advance.
fn on_progress_changed(
    changed: On<CupertinoSliderChanged>,
    controls: Query<&LinearSliderKind>,
    mut states: Query<&mut LinearDemoState>,
) {
    if controls.get(changed.entity) != Ok(&LinearSliderKind::Progress) {
        return;
    }
    for mut state in &mut states {
        state.progress = changed.value;
        state.running = false;
    }
}

/// Stores the loader advance speed from the slider value.
fn on_speed_changed(
    changed: On<CupertinoSliderChanged>,
    controls: Query<&LinearSliderKind>,
    mut states: Query<&mut LinearDemoState>,
) {
    if controls.get(changed.entity) != Ok(&LinearSliderKind::Speed) {
        return;
    }
    for mut state in &mut states {
        state.speed = changed.value;
    }
}

/// Stores the selected bar height choice from the segmented control.
fn on_height_changed(
    changed: On<CupertinoSegmentedChanged>,
    controls: Query<&LinearSegmentedKind>,
    mut states: Query<&mut LinearDemoState>,
) {
    if controls.get(changed.entity) != Ok(&LinearSegmentedKind::Height) {
        return;
    }
    for mut state in &mut states {
        state.height_index = changed.value;
    }
}

/// Stores the selected bar colour choice from the segmented control.
fn on_color_changed(
    changed: On<CupertinoSegmentedChanged>,
    controls: Query<&LinearSegmentedKind>,
    mut states: Query<&mut LinearDemoState>,
) {
    if controls.get(changed.entity) != Ok(&LinearSegmentedKind::Color) {
        return;
    }
    for mut state in &mut states {
        state.color_index = changed.value;
    }
}

/// Toggles whether the demo system advances the loader progress.
fn on_toggle_run(
    event: On<CupertinoActivated>,
    buttons: Query<&LinearRunButton>,
    mut states: Query<&mut LinearDemoState>,
) {
    if buttons.get(event.entity).is_err() {
        return;
    }
    for mut state in &mut states {
        state.running = !state.running;
    }
}

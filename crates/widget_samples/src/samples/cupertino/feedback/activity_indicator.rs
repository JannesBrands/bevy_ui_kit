//! `CUP-B01`: `CupertinoActivityIndicator`
//! (`cupertino-cupertinoactivityindicator`).

use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoActivityIndicator, CupertinoActivityIndicatorState,
    CupertinoColors, CupertinoSegmentedChanged, CupertinoSegmentedControl, CupertinoSlider,
    CupertinoSliderChanged, CupertinoSliderState, CupertinoSwitch, CupertinoSwitchChanged,
    CupertinoThemeData,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    small_button, spawn_caption, spawn_card, spawn_column, spawn_dark_log_panel, spawn_node,
    spawn_row, spawn_scroll_body, spawn_text, spawn_text_weighted,
};

/// Stores the live spinner radius, progress, spinning flag, and tick colour
/// choice.
#[derive(Component, Clone, Copy)]
struct ActivityDemoState {
    radius: f32,
    animating: bool,
    progress: f32,
    color_mode: u32,
}

impl Default for ActivityDemoState {
    fn default() -> Self {
        Self {
            radius: 10.0,
            animating: true,
            progress: 1.0,
            color_mode: 0,
        }
    }
}

/// Marks the live spinner rebuilt from the demo controls.
#[derive(Component)]
struct InteractiveActivity;

/// Identifies which activity slider produced a change event.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum ActivitySliderKind {
    Radius,
    Progress,
}

/// Identifies the tick colour segmented control on change events.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum ActivityColorControl {
    Color,
}

/// Marks the status line that describes the current spinner settings.
#[derive(Component)]
struct ActivityStatus;

/// Marks the button that toggles spinner rotation on and off.
#[derive(Component)]
struct SpinToggleButton;

/// Marks the switch that toggles reduced motion for the spinner.
#[derive(Component)]
struct ReducedMotionSwitch;

/// Builds the `CUP-B01` page with a live spinner, its controls, and static
/// variants.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoActivityIndicator",
        "Drive the eight-tick spinner radius, animating state, determinate progress, tick colour, and Reduced Motion behavior.",
    );
    let body = spawn_scroll_body(cx, page);
    let theme = cx.cupertino_theme;
    let state = ActivityDemoState::default();

    let controls = spawn_card(cx, body);
    cx.commands.entity(controls).insert(state);
    spawn_text_weighted(
        cx,
        controls,
        "Live activity indicator",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "The spinner owns eight radial ticks whose rotation advances one revolution per second. Partially revealed mode freezes rotation and reveals ceil(8 × progress) ticks; color overrides the native dynamic tick colour.",
    );
    let stage = spawn_node(
        cx,
        controls,
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(92.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(Val::Px(10.0)),
            ..default()
        },
    );
    cx.commands.entity(stage).insert(BackgroundColor(
        theme.resolved_color(&CupertinoColors::SECONDARY_SYSTEM_BACKGROUND),
    ));
    let spinner = CupertinoActivityIndicator::new()
        .radius(state.radius)
        .spawn(cx.commands, stage, theme);
    cx.commands.entity(spinner).insert(InteractiveActivity);

    let radius_row = spawn_row(cx, controls, 10.0);
    spawn_caption(cx, radius_row, "Radius 6-28 dp (11 divisions)");
    let radius = CupertinoSlider::new(state.radius)
        .range(6.0, 28.0)
        .divisions(11)
        .width(240.0)
        .label("Indicator radius")
        .spawn(cx.commands, radius_row, theme);
    cx.commands
        .entity(radius)
        .insert(ActivitySliderKind::Radius)
        .observe(on_radius_changed);

    let progress_row = spawn_row(cx, controls, 10.0);
    spawn_caption(
        cx,
        progress_row,
        "Determinate progress 0-100% (8 divisions)",
    );
    let progress = CupertinoSlider::new(state.progress)
        .range(0.0, 1.0)
        .divisions(8)
        .width(240.0)
        .label("Partially revealed progress")
        .spawn(cx.commands, progress_row, theme);
    cx.commands
        .entity(progress)
        .insert(ActivitySliderKind::Progress)
        .observe(on_progress_changed);

    let color_row = spawn_row(cx, controls, 10.0);
    let color = CupertinoSegmentedControl::new(
        [
            (0_u32, "Default"),
            (1, "System red"),
            (2, "System green"),
            (3, "System blue"),
        ],
        Some(0),
    )
    .spawn(cx.commands, color_row, theme);
    cx.commands
        .entity(color)
        .insert(ActivityColorControl::Color)
        .observe(on_color_changed);

    let button_row = spawn_row(cx, controls, 10.0);
    let spin = small_button(cx, button_row, "Toggle Spinning");
    cx.commands
        .entity(spin)
        .insert(SpinToggleButton)
        .observe(on_toggle_spin);
    spawn_text(
        cx,
        button_row,
        "Reduced motion",
        12.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let reduced = CupertinoSwitch::new(theme.reduced_motion).spawn(cx.commands, button_row, theme);
    cx.commands
        .entity(reduced)
        .insert(ReducedMotionSwitch)
        .observe(on_reduced_motion_changed);
    spawn_caption(
        cx,
        button_row,
        "The determinate slider pauses rotation and sets progress.",
    );

    let status = spawn_dark_log_panel(cx, controls, format_status(state, theme));
    cx.commands.entity(status).insert(ActivityStatus);

    let variants = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        variants,
        "Static variants",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, variants, 8.0);
    for (label, builder) in [
        ("8 dp", CupertinoActivityIndicator::new().radius(8.0)),
        ("10 dp", CupertinoActivityIndicator::new().radius(10.0)),
        ("16 dp", CupertinoActivityIndicator::new().radius(16.0)),
        (
            "25%",
            CupertinoActivityIndicator::partially_revealed(0.25).radius(10.0),
        ),
        (
            "50%",
            CupertinoActivityIndicator::partially_revealed(0.5).radius(10.0),
        ),
        (
            "75%",
            CupertinoActivityIndicator::partially_revealed(0.75).radius(10.0),
        ),
        (
            "Paused",
            CupertinoActivityIndicator::new()
                .animating(false)
                .radius(10.0),
        ),
        (
            "Red",
            CupertinoActivityIndicator::new()
                .color(CupertinoColors::SYSTEM_RED)
                .radius(10.0),
        ),
        (
            "Green",
            CupertinoActivityIndicator::new()
                .color(CupertinoColors::SYSTEM_GREEN)
                .radius(10.0),
        ),
    ] {
        let cell = spawn_column(cx, row, 4.0);
        cx.commands
            .entity(cell)
            .entry::<Node>()
            .and_modify(|mut node| {
                node.width = Val::Px(78.0);
                node.align_items = AlignItems::Center;
            });
        let _ = builder.spawn(cx.commands, cell, theme);
        spawn_text(cx, cell, label, 11.0, CupertinoColors::SECONDARY_LABEL);
    }
}

/// Returns the display name for a tick colour mode index used in the status line.
fn color_name(mode: u32) -> &'static str {
    match mode {
        1 => "system red",
        2 => "system green",
        3 => "system blue",
        _ => "native tick",
    }
}

/// Formats the spinner mode, radius, progress, and colour as status panel text.
fn format_status(state: ActivityDemoState, theme: &CupertinoThemeData) -> String {
    let mode = if state.animating {
        "spinning"
    } else if state.progress < 1.0 {
        "partially revealed"
    } else {
        "paused"
    };
    format!(
        "Activity: {mode} · radius {:.0} dp · progress {:.0}% · color {} · reduced motion: {}",
        state.radius,
        state.progress.clamp(0.0, 1.0) * 100.0,
        color_name(state.color_mode),
        if theme.reduced_motion { "on" } else { "off" }
    )
}

/// Applies the demo state to the live spinner and refreshes the status text.
fn apply_activity_demo(
    theme: &CupertinoThemeData,
    state: ActivityDemoState,
    spinners: &mut Query<
        (&mut CupertinoActivityIndicatorState, &mut Node),
        With<InteractiveActivity>,
    >,
    statuses: &mut Query<&mut Text, With<ActivityStatus>>,
) {
    let color = match state.color_mode {
        1 => Some(CupertinoColors::SYSTEM_RED),
        2 => Some(CupertinoColors::SYSTEM_GREEN),
        3 => Some(CupertinoColors::SYSTEM_BLUE),
        _ => None,
    };
    let diameter = Val::Px(state.radius * 2.0);
    for (mut indicator, mut node) in spinners.iter_mut() {
        indicator.radius = state.radius;
        indicator.animating = state.animating;
        indicator.progress = state.progress.clamp(0.0, 1.0);
        indicator.color = color;
        node.width = diameter;
        node.height = diameter;
    }
    for mut text in statuses.iter_mut() {
        text.0 = format_status(state, theme);
    }
}

/// Updates the spinner radius from the slider and reapplies the demo state.
fn on_radius_changed(
    changed: On<CupertinoSliderChanged>,
    controls: Query<&ActivitySliderKind>,
    mut states: Query<&mut ActivityDemoState>,
    theme: Res<CupertinoThemeData>,
    mut spinners: Query<
        (&mut CupertinoActivityIndicatorState, &mut Node),
        With<InteractiveActivity>,
    >,
    mut statuses: Query<&mut Text, With<ActivityStatus>>,
) {
    if controls.get(changed.entity) != Ok(&ActivitySliderKind::Radius) {
        return;
    }
    let mut snapshot = None;
    for mut state in &mut states {
        state.radius = changed.value;
        snapshot = Some(*state);
    }
    if let Some(state) = snapshot {
        apply_activity_demo(&theme, state, &mut spinners, &mut statuses);
    }
}

/// Pauses rotation and sets the determinate progress from the slider value.
fn on_progress_changed(
    changed: On<CupertinoSliderChanged>,
    controls: Query<&ActivitySliderKind>,
    mut states: Query<&mut ActivityDemoState>,
    theme: Res<CupertinoThemeData>,
    mut spinners: Query<
        (&mut CupertinoActivityIndicatorState, &mut Node),
        With<InteractiveActivity>,
    >,
    mut statuses: Query<&mut Text, With<ActivityStatus>>,
) {
    if controls.get(changed.entity) != Ok(&ActivitySliderKind::Progress) {
        return;
    }
    let mut snapshot = None;
    for mut state in &mut states {
        state.progress = changed.value;
        state.animating = false;
        snapshot = Some(*state);
    }
    if let Some(state) = snapshot {
        apply_activity_demo(&theme, state, &mut spinners, &mut statuses);
    }
}

/// Updates the tick colour mode from the segmented control and reapplies the
/// demo state.
fn on_color_changed(
    changed: On<CupertinoSegmentedChanged>,
    controls: Query<&ActivityColorControl>,
    mut states: Query<&mut ActivityDemoState>,
    theme: Res<CupertinoThemeData>,
    mut spinners: Query<
        (&mut CupertinoActivityIndicatorState, &mut Node),
        With<InteractiveActivity>,
    >,
    mut statuses: Query<&mut Text, With<ActivityStatus>>,
) {
    if controls.get(changed.entity) != Ok(&ActivityColorControl::Color) {
        return;
    }
    let mut snapshot = None;
    for mut state in &mut states {
        state.color_mode = changed.value;
        snapshot = Some(*state);
    }
    if let Some(state) = snapshot {
        apply_activity_demo(&theme, state, &mut spinners, &mut statuses);
    }
}

/// Toggles spinner rotation and resets progress to full when spinning resumes.
fn on_toggle_spin(
    event: On<CupertinoActivated>,
    buttons: Query<&SpinToggleButton>,
    mut states: Query<&mut ActivityDemoState>,
    mut sliders: Query<(&mut CupertinoSliderState, &ActivitySliderKind)>,
    theme: Res<CupertinoThemeData>,
    mut spinners: Query<
        (&mut CupertinoActivityIndicatorState, &mut Node),
        With<InteractiveActivity>,
    >,
    mut statuses: Query<&mut Text, With<ActivityStatus>>,
) {
    if buttons.get(event.entity).is_err() {
        return;
    }
    let mut snapshot = None;
    for mut state in &mut states {
        state.animating = !state.animating;
        if state.animating {
            state.progress = 1.0;
        }
        snapshot = Some(*state);
    }
    if let Some(state) = snapshot {
        for (mut slider, kind) in &mut sliders {
            if *kind == ActivitySliderKind::Progress {
                slider.set_value(state.progress);
            }
        }
        apply_activity_demo(&theme, state, &mut spinners, &mut statuses);
    }
}

/// Applies the reduced motion switch value to the theme and refreshes the spinner.
fn on_reduced_motion_changed(
    changed: On<CupertinoSwitchChanged>,
    switches: Query<&ReducedMotionSwitch>,
    states: Query<&ActivityDemoState>,
    mut theme: ResMut<CupertinoThemeData>,
    mut spinners: Query<
        (&mut CupertinoActivityIndicatorState, &mut Node),
        With<InteractiveActivity>,
    >,
    mut statuses: Query<&mut Text, With<ActivityStatus>>,
) {
    if switches.get(changed.entity).is_err() {
        return;
    }
    theme.reduced_motion = changed.value;
    if let Some(state) = states.iter().next().copied() {
        apply_activity_demo(&theme, state, &mut spinners, &mut statuses);
    }
}

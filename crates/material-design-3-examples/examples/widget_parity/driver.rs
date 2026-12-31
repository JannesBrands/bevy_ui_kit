//! Replay driver: walks the cases and steps in the `Last` schedule
//! (after layout, before rendering) and drives virtual time exactly.
//!
//! Time rule (the README contract): `TimeUpdateStrategy` is set here
//! for the *next* frame — 10 ms for frames that belong to a `wait`,
//! zero for event frames and for every frame that only waits for the
//! renderer, fonts, pipelines or the screenshot file. A `wait` step is
//! one zero frame plus `ceil(ms / 10)` ten-millisecond frames, exactly
//! like the Flutter recorder's `pump()` plus 100 Hz pumps. A `shot`
//! takes no step of its own: the driver settles on zero-time frames
//! until fonts are loaded and layout is stable, then captures.

use std::path::PathBuf;
use std::time::Duration;

use bevy::app::AppExit;
use bevy::asset::{AssetServer, Handle, LoadState};
use bevy::ecs::prelude::*;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::MouseButtonInput;
use bevy::input::touch::TouchInput;
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::text::Font;
use bevy::time::TimeUpdateStrategy;
use bevy::window::{CursorLeft, CursorMoved, PrimaryWindow, Window, WindowEvent};

use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_material::{Md3ScaffoldMessenger, Md3SnackbarQueue, Md3Theme};

use crate::FontHandles;
use crate::capture::{ShotOutcome, new_outcome, poll_outcome, request_screenshot};
use crate::cases::{CaseSpec, DesignSystem, Step, wait_ticks};
use crate::cupertino_widgets::spawn_cupertino_widget;
use crate::input::{InputWriters, clear_inputs, emit_step};
use crate::widgets::spawn_widget;

/// One frame of a `wait` step.
const FRAME_MS: u64 = 10;
/// Virtual time before the first step of each case (the Flutter
/// recorder's one second), in 10 ms frames after one zero frame.
const INITIAL_TICKS: u32 = 100;
/// Zero frames given to the input clearing between cases.
const CLEAR_FRAMES: u32 = 3;
/// Minimum zero-time settle frames before a screenshot is requested,
/// so theme sync, layout and shader pipelines have all run.
const SHOT_MIN_SETTLE_FRAMES: u32 = 12;
/// Consecutive stable layout reads required before a screenshot.
const SHOT_STABLE_FRAMES: u32 = 3;
/// Give up waiting for fonts/layout or a screenshot file after this
/// many (zero-time) frames and fail the run.
const READY_TIMEOUT_FRAMES: u32 = 1200;

/// Which span of virtual time the frame that just ran belonged to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Inflight {
    /// A zero-time frame (event frame or settle frame).
    Zero,
    /// One 10 ms frame of a `wait` (or of the initial second).
    Tick,
}

/// Replay stage. Instant transitions run inside one driver invocation;
/// stages that set a wait plan return and resume when the plan elapses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Clear inputs and despawn the previous case, then settle.
    BeginCase,
    /// Clearing frames elapsed; spawn the current case next.
    SpawnCase,
    /// Run the case's steps.
    Steps,
    /// Wait plan for the current step is running.
    StepWait,
    /// Zero-time settle before requesting the screenshot.
    ShotSettle,
    /// Screenshot requested; poll its outcome.
    ShotWait,
    /// Move to the next case (or finish).
    FinishCase,
    /// All cases done; exit written.
    Done,
}

/// Driver state, one resource for the whole run.
#[derive(Resource)]
pub(crate) struct DriverState {
    cases: Vec<CaseSpec>,
    out_dir: PathBuf,
    case_index: usize,
    step_index: usize,
    stage: Stage,
    root: Option<Entity>,
    /// Wait plan: zero frames and 10 ms frames still to elapse.
    zero_left: u32,
    ticks_left: u32,
    /// Delta kind chosen for the frame now elapsing, if any.
    inflight: Option<Inflight>,
    /// What runs when the current wait plan elapses.
    after_wait: AfterWait,
    settle_frames: u32,
    stable_frames: u32,
    last_root_size: Option<Vec2>,
    shot_outcome: Option<ShotOutcome>,
    exit_written: bool,
    /// Direction last written to the theme, so the mutable theme
    /// access in `drive` happens only on per-case transitions
    /// (taking `ResMut` every frame would mark the theme changed
    /// every frame and retrigger the theme syncs into every shot).
    applied_rtl: Option<bool>,
}

/// Next stage after a wait plan elapses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AfterWait {
    SpawnCase,
    /// The initial second elapsed: run the first step without
    /// advancing the step index.
    FirstStep,
    /// A step elapsed: advance to the following step.
    NextStep,
}

impl DriverState {
    /// Creates the driver over the selected cases.
    pub(crate) const fn new(cases: Vec<CaseSpec>, out_dir: PathBuf) -> Self {
        Self {
            cases,
            out_dir,
            case_index: 0,
            step_index: 0,
            stage: Stage::BeginCase,
            root: None,
            zero_left: 0,
            ticks_left: 0,
            inflight: None,
            after_wait: AfterWait::SpawnCase,
            settle_frames: 0,
            stable_frames: 0,
            last_root_size: None,
            shot_outcome: None,
            exit_written: false,
            applied_rtl: None,
        }
    }

    fn case(&self) -> Option<&CaseSpec> {
        self.cases.get(self.case_index)
    }

    /// Sets the wait plan and the delta of the next frame.
    const fn plan_wait(
        &mut self,
        zero_frames: u32,
        ticks: u32,
        after: AfterWait,
        strategy: &mut TimeUpdateStrategy,
    ) {
        self.zero_left = zero_frames;
        self.ticks_left = ticks;
        self.after_wait = after;
        self.apply_next_delta(strategy);
    }

    /// Chooses the delta for the upcoming frame from the plan head.
    const fn apply_next_delta(&mut self, strategy: &mut TimeUpdateStrategy) {
        if self.zero_left > 0 {
            *strategy = TimeUpdateStrategy::ManualDuration(Duration::ZERO);
            self.inflight = Some(Inflight::Zero);
        } else if self.ticks_left > 0 {
            *strategy = TimeUpdateStrategy::ManualDuration(Duration::from_millis(FRAME_MS));
            self.inflight = Some(Inflight::Tick);
        } else {
            *strategy = TimeUpdateStrategy::ManualDuration(Duration::ZERO);
            self.inflight = None;
        }
    }

    /// Accounts for the frame that just ran. Returns `true` while the
    /// wait plan still has frames to run (with the next frame's delta
    /// already set), `false` when the plan just elapsed.
    const fn poll_wait(&mut self, strategy: &mut TimeUpdateStrategy) -> bool {
        match self.inflight {
            Some(Inflight::Zero) => self.zero_left = self.zero_left.saturating_sub(1),
            Some(Inflight::Tick) => self.ticks_left = self.ticks_left.saturating_sub(1),
            None => {}
        }
        if self.zero_left == 0 && self.ticks_left == 0 {
            self.inflight = None;
            return false;
        }
        self.apply_next_delta(strategy);
        true
    }

    /// Zero-time settle: keep the next frame at zero duration.
    const fn keep_zero_time(&mut self, strategy: &mut TimeUpdateStrategy) {
        *strategy = TimeUpdateStrategy::ManualDuration(Duration::ZERO);
        self.inflight = Some(Inflight::Zero);
    }

    /// Writes the exit message once.
    fn write_exit(&mut self, exit: &mut MessageWriter<'_, AppExit>, error: bool) {
        if !self.exit_written {
            self.exit_written = true;
            exit.write(if error {
                AppExit::error()
            } else {
                AppExit::Success
            });
        }
    }

    /// Fails the run: message on stderr, exit code 1, driver done.
    fn fail(&mut self, message: String, exit: &mut MessageWriter<'_, AppExit>) {
        eprintln!("widget_parity: {message}");
        self.stage = Stage::Done;
        self.write_exit(exit, true);
    }
}

/// Query bundle for the driver system (keeps the parameter list short).
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct DriverWorld<'w, 's> {
    windows: Query<'w, 's, &'static mut Window, With<PrimaryWindow>>,
    primary: Query<'w, 's, Entity, With<PrimaryWindow>>,
    nodes: Query<'w, 's, &'static ComputedNode>,
    window_events: MessageWriter<'w, WindowEvent>,
    cursor_moves: MessageWriter<'w, CursorMoved>,
    cursor_leaves: MessageWriter<'w, CursorLeft>,
    mouse_buttons: MessageWriter<'w, MouseButtonInput>,
    touches: MessageWriter<'w, TouchInput>,
    keyboard: MessageWriter<'w, KeyboardInput>,
    exit: MessageWriter<'w, AppExit>,
}

/// Per-invocation context shared by the stage helpers: the state, the
/// virtual-time strategy resource, and read-only theme/font inputs.
struct Ctx<'a> {
    state: &'a mut DriverState,
    strategy: &'a mut TimeUpdateStrategy,
    theme: Option<&'a Md3Theme>,
    cupertino_theme: Option<&'a CupertinoThemeData>,
    fonts: &'a FontHandles,
    asset_server: &'a AssetServer,
    window_entity: Entity,
}

/// The replay system. Runs in `Last`, once per rendered frame.
pub(crate) fn drive(
    mut state: ResMut<'_, DriverState>,
    mut strategy: ResMut<'_, TimeUpdateStrategy>,
    mut theme: Option<ResMut<'_, Md3Theme>>,
    mut cupertino_theme: Option<ResMut<'_, CupertinoThemeData>>,
    fonts: Res<'_, FontHandles>,
    asset_server: Res<'_, AssetServer>,
    mut focus: Option<ResMut<'_, InputFocus>>,
    mut messenger: Option<ResMut<'_, Md3ScaffoldMessenger>>,
    mut snackbar_queue: Option<ResMut<'_, Md3SnackbarQueue>>,
    mut commands: Commands<'_, '_>,
    mut world: DriverWorld<'_, '_>,
) {
    if state.stage == Stage::Done {
        return;
    }
    let Ok(window_entity) = world.primary.single() else {
        // No window yet (first frames); next frame retries.
        return;
    };
    // Per-case direction: take the mutable theme only on a case
    // transition (see `applied_rtl`), never per frame.
    if let Some(rtl) = state.case().map(|case| case.rtl)
        && state.applied_rtl != Some(rtl)
    {
        state.applied_rtl = Some(rtl);
        if let Some(theme) = theme.as_deref_mut() {
            theme.direction = if rtl {
                bevy_ui_material::foundations::theme::LayoutDirection::Rtl
            } else {
                bevy_ui_material::foundations::theme::LayoutDirection::Ltr
            };
        }
        // Cupertino cases read `CupertinoThemeData::direction`; set it
        // on the same transition so `"direction": "rtl"` works for
        // both systems (#375).
        if let Some(theme) = cupertino_theme.as_deref_mut() {
            theme.direction = if rtl {
                bevy_ui_cupertino::foundations::theme::CupertinoTextDirection::Rtl
            } else {
                bevy_ui_cupertino::foundations::theme::CupertinoTextDirection::Ltr
            };
        }
    }
    let mut ctx = Ctx {
        state: &mut state,
        strategy: &mut strategy,
        theme: theme.as_deref(),
        cupertino_theme: cupertino_theme.as_deref(),
        fonts: &fonts,
        asset_server: &asset_server,
        window_entity,
    };

    // A running wait plan owns this frame until it elapses.
    if ctx.state.inflight.is_some()
        && ctx.state.stage != Stage::ShotSettle
        && ctx.state.stage != Stage::ShotWait
        && ctx.state.poll_wait(ctx.strategy)
    {
        return;
    }
    finish_elapsed_wait(&mut ctx);

    // Instant transitions loop within this invocation; a bounded number
    // of iterations guards against a stage cycle bug.
    for _ in 0..8 {
        match ctx.state.stage {
            Stage::Done => return,
            Stage::BeginCase => {
                if begin_case(
                    &mut ctx,
                    &mut world,
                    &mut commands,
                    &mut focus,
                    &mut messenger,
                    &mut snackbar_queue,
                ) {
                    return;
                }
            }
            Stage::SpawnCase => {
                if spawn_case(&mut ctx, &mut world, &mut commands) {
                    return;
                }
            }
            Stage::Steps => {
                if run_step(&mut ctx, &mut world) {
                    return;
                }
            }
            Stage::StepWait => {
                // Reached only when no plan is inflight (defensive);
                // normally poll_wait above transitions out.
                ctx.state.stage = Stage::Steps;
            }
            Stage::ShotSettle => {
                if shot_settle(&mut ctx, &mut world, &mut commands) {
                    return;
                }
            }
            Stage::ShotWait => {
                if shot_wait(&mut ctx, &mut world) {
                    return;
                }
            }
            Stage::FinishCase => {
                ctx.state.case_index += 1;
                ctx.state.step_index = 0;
                ctx.state.stage = Stage::BeginCase;
                if ctx.state.case_index >= ctx.state.cases.len() {
                    ctx.state.stage = Stage::Done;
                    ctx.state.write_exit(&mut world.exit, false);
                    return;
                }
            }
        }
    }
}

/// Applies the successor of a wait plan that elapsed in `poll_wait`.
fn finish_elapsed_wait(ctx: &mut Ctx<'_>) {
    if ctx.state.inflight.is_some()
        || matches!(ctx.state.stage, Stage::ShotSettle | Stage::ShotWait)
    {
        return;
    }
    // poll_wait cleared inflight exactly when the plan elapsed; a
    // still-running plan returned earlier, so only successor stages
    // with a matching after_wait transition here. The stage guards
    // keep the settle stages (which never finish through a plan) out.
    match ctx.state.after_wait {
        AfterWait::SpawnCase if ctx.state.stage == Stage::SpawnCase => {}
        AfterWait::FirstStep if ctx.state.stage == Stage::StepWait => {
            ctx.state.stage = Stage::Steps;
        }
        AfterWait::NextStep if ctx.state.stage == Stage::StepWait => {
            ctx.state.step_index += 1;
            ctx.state.stage = Stage::Steps;
        }
        _ => {}
    }
}

/// `BeginCase`: despawn the previous case, park every input device and
/// clear focus, then settle for a few zero frames. Returns `true` once
/// the frame is consumed.
fn begin_case(
    ctx: &mut Ctx<'_>,
    world: &mut DriverWorld<'_, '_>,
    commands: &mut Commands<'_, '_>,
    focus: &mut Option<ResMut<'_, InputFocus>>,
    messenger: &mut Option<ResMut<'_, Md3ScaffoldMessenger>>,
    snackbar_queue: &mut Option<ResMut<'_, Md3SnackbarQueue>>,
) -> bool {
    let Some(case) = ctx.state.case().cloned() else {
        ctx.state.stage = Stage::Done;
        ctx.state.write_exit(&mut world.exit, false);
        return true;
    };
    println!(
        "widget_parity: case {}/{} {}",
        ctx.state.case_index + 1,
        ctx.state.cases.len(),
        case.id
    );
    if let Some(root) = ctx.state.root.take() {
        commands.entity(root).despawn();
    }
    if let Some(focus) = focus.as_deref_mut() {
        focus.clear();
    }
    // Each Flutter case runs as a fresh app (`testWidgets` per case), but
    // resources outlive the despawned case root: a snackbar shown by the
    // previous case would otherwise be re-delivered into this case's
    // scaffold at its first frame. Reset both snackbar resources so every
    // case starts with an empty messenger queue.
    if let Some(messenger) = messenger.as_deref_mut() {
        *messenger = Md3ScaffoldMessenger::default();
    }
    if let Some(queue) = snackbar_queue.as_deref_mut() {
        *queue = Md3SnackbarQueue::default();
    }
    ctx.state.last_root_size = None;
    ctx.state.stable_frames = 0;
    // The window is the screen of the case, like the Flutter test view:
    // overlays, sheets and media queries follow it.
    if let Ok(mut window) = world.windows.get_mut(ctx.window_entity) {
        window.resolution.set(case.width as f32, case.height as f32);
    }
    let mut writers = InputWriters {
        window_events: &mut world.window_events,
        cursor_moves: &mut world.cursor_moves,
        cursor_leaves: &mut world.cursor_leaves,
        mouse_buttons: &mut world.mouse_buttons,
        touches: &mut world.touches,
        keyboard: &mut world.keyboard,
    };
    clear_inputs(&mut writers, &mut world.windows, ctx.window_entity);
    ctx.state.step_index = 0;
    ctx.state.shot_outcome = None;
    ctx.state
        .plan_wait(CLEAR_FRAMES, 0, AfterWait::SpawnCase, ctx.strategy);
    ctx.state.stage = Stage::SpawnCase;
    true
}

/// `SpawnCase`: build the case root (canvas-sized, page background,
/// 24 px padding, widget top-left and loose) and its widget, then run
/// the initial second. Returns `true` once the frame is consumed.
fn spawn_case(
    ctx: &mut Ctx<'_>,
    world: &mut DriverWorld<'_, '_>,
    commands: &mut Commands<'_, '_>,
) -> bool {
    let Some(case) = ctx.state.case().cloned() else {
        ctx.state.stage = Stage::Done;
        ctx.state.write_exit(&mut world.exit, false);
        return true;
    };
    // The page background is the design system's own: the Material
    // `surface` colour, or the Cupertino scaffold colour
    // (`systemBackground` by default) a `CupertinoPageScaffold`
    // paints.
    let background = if case.system == DesignSystem::Cupertino {
        if let Some(theme) = ctx.cupertino_theme {
            theme.resolved_scaffold_background_color()
        } else {
            ctx.state.fail(
                format!("case {:?} needs the Cupertino theme", case.id),
                &mut world.exit,
            );
            return true;
        }
    } else if let Some(theme) = ctx.theme {
        theme.color_scheme().surface
    } else {
        ctx.state.fail(
            format!("case {:?} needs the Material theme", case.id),
            &mut world.exit,
        );
        return true;
    };
    let root = commands
        .spawn((
            Node {
                width: Val::Px(case.width as f32),
                height: Val::Px(case.height as f32),
                padding: UiRect::all(Val::Px(24.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                justify_content: JustifyContent::FlexStart,
                ..default()
            },
            BackgroundColor(background),
        ))
        .id();
    let spawned = if case.system == DesignSystem::Cupertino {
        if let Some(theme) = ctx.cupertino_theme {
            spawn_cupertino_widget(commands, root, &case.widget, theme, &ctx.fonts.inter)
        } else {
            false
        }
    } else if let Some(theme) = ctx.theme {
        spawn_widget(commands, root, &case.widget, theme, &ctx.fonts.inter)
    } else {
        false
    };
    if !spawned {
        ctx.state.fail(
            format!("no widget builder for case {:?}", case.id),
            &mut world.exit,
        );
        return true;
    }
    ctx.state.root = Some(root);
    // One zero frame for layout, then the initial second in 10 ms
    // frames, like the Flutter recorder.
    ctx.state
        .plan_wait(1, INITIAL_TICKS, AfterWait::FirstStep, ctx.strategy);
    ctx.state.stage = Stage::StepWait;
    true
}

/// `Steps`: dispatch the current step. Returns `true` once the frame is
/// consumed (every step either plans a wait or starts a shot settle).
fn run_step(ctx: &mut Ctx<'_>, world: &mut DriverWorld<'_, '_>) -> bool {
    let Some(case) = ctx.state.case().cloned() else {
        ctx.state.stage = Stage::FinishCase;
        return false;
    };
    let Some(step) = case.steps.get(ctx.state.step_index).cloned() else {
        ctx.state.stage = Stage::FinishCase;
        return false;
    };
    match step {
        Step::Shot(name) => {
            ctx.state.settle_frames = 0;
            ctx.state.stable_frames = 0;
            ctx.state.last_root_size = None;
            ctx.state.shot_outcome = Some(new_outcome());
            ctx.state.stage = Stage::ShotSettle;
            ctx.state.keep_zero_time(ctx.strategy);
            println!("widget_parity: {}/{name}", case.id);
        }
        Step::Wait(ms) => {
            let ticks = wait_ticks(ms);
            ctx.state
                .plan_wait(1, ticks, AfterWait::NextStep, ctx.strategy);
            ctx.state.stage = Stage::StepWait;
        }
        event_step => {
            let mut writers = InputWriters {
                window_events: &mut world.window_events,
                cursor_moves: &mut world.cursor_moves,
                cursor_leaves: &mut world.cursor_leaves,
                mouse_buttons: &mut world.mouse_buttons,
                touches: &mut world.touches,
                keyboard: &mut world.keyboard,
            };
            emit_step(
                &mut writers,
                &mut world.windows,
                ctx.window_entity,
                &event_step,
            );
            // One zero-time frame handles the event itself, like
            // tester.pump().
            ctx.state.plan_wait(1, 0, AfterWait::NextStep, ctx.strategy);
            ctx.state.stage = Stage::StepWait;
        }
    }
    true
}

/// `ShotSettle`: zero-time frames until the fonts are loaded, layout
/// is stable and the minimum settle has run; then request the shot.
fn shot_settle(
    ctx: &mut Ctx<'_>,
    world: &mut DriverWorld<'_, '_>,
    commands: &mut Commands<'_, '_>,
) -> bool {
    ctx.state.settle_frames += 1;
    if ctx.state.settle_frames > READY_TIMEOUT_FRAMES {
        ctx.state.fail(
            "timeout waiting for fonts/layout to settle before a screenshot".to_owned(),
            &mut world.exit,
        );
        return true;
    }
    track_stability(ctx.state, world);
    let ready = fonts_loaded(ctx.fonts, ctx.asset_server)
        && ctx.state.settle_frames >= SHOT_MIN_SETTLE_FRAMES
        && ctx.state.stable_frames >= SHOT_STABLE_FRAMES;
    if !ready {
        ctx.state.keep_zero_time(ctx.strategy);
        return true;
    }
    let Some(case) = ctx.state.case().cloned() else {
        ctx.state
            .fail("screenshot without a case".to_owned(), &mut world.exit);
        return true;
    };
    let Some(step) = case.steps.get(ctx.state.step_index).cloned() else {
        ctx.state
            .fail("screenshot without a step".to_owned(), &mut world.exit);
        return true;
    };
    let Step::Shot(name) = step else {
        ctx.state.fail(
            "screenshot stage on a non-shot step".to_owned(),
            &mut world.exit,
        );
        return true;
    };
    let path = ctx.state.out_dir.join(&case.id).join(format!("{name}.png"));
    if let Some(outcome) = &ctx.state.shot_outcome {
        let dpr = case.variant.dpr;
        request_screenshot(commands, path, case.width * dpr, case.height * dpr, outcome);
    }
    ctx.state.settle_frames = 0;
    ctx.state.stage = Stage::ShotWait;
    ctx.state.keep_zero_time(ctx.strategy);
    true
}

/// `ShotWait`: poll the screenshot outcome on zero-time frames.
/// Returns `true` while the frame is consumed (still waiting).
fn shot_wait(ctx: &mut Ctx<'_>, world: &mut DriverWorld<'_, '_>) -> bool {
    ctx.state.settle_frames += 1;
    if ctx.state.settle_frames > READY_TIMEOUT_FRAMES {
        ctx.state.fail(
            "timeout waiting for the screenshot file".to_owned(),
            &mut world.exit,
        );
        return true;
    }
    match ctx.state.shot_outcome.as_ref().and_then(poll_outcome) {
        Some(Ok(())) => {
            ctx.state.step_index += 1;
            ctx.state.stage = Stage::Steps;
            ctx.state.shot_outcome = None;
            false
        }
        Some(Err(error)) => {
            ctx.state.fail(error, &mut world.exit);
            true
        }
        None => {
            ctx.state.keep_zero_time(ctx.strategy);
            true
        }
    }
}

/// Whether both embedded fonts have finished loading.
fn fonts_loaded(fonts: &FontHandles, asset_server: &AssetServer) -> bool {
    let loaded = |handle: &Handle<Font>| {
        matches!(asset_server.get_load_state(handle), Some(LoadState::Loaded))
    };
    loaded(&fonts.inter) && loaded(&fonts.icons) && loaded(&fonts.cupertino_icons)
}

/// Tracks whether the case root's computed size held still this frame.
fn track_stability(state: &mut DriverState, world: &DriverWorld<'_, '_>) {
    let size = state
        .root
        .and_then(|root| world.nodes.get(root).ok())
        .map(|node| node.size() * node.inverse_scale_factor);
    match (size, state.last_root_size) {
        (Some(size), Some(previous)) if size == previous => {
            state.stable_frames += 1;
        }
        (Some(size), _) => {
            state.last_root_size = Some(size);
            state.stable_frames = 0;
        }
        (None, _) => {
            state.stable_frames = 0;
        }
    }
}

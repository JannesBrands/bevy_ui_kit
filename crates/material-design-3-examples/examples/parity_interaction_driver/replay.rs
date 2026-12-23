//! Replay state machine: scenario queue, micro-op execution, and target
//! resolution entry points. The gallery reset/populate systems live in
//! `replay_reset`.
//!
//! Target resolution lives in `target` / `target_entity`; screenshot
//! polling lives in `capture`; phase-to-micro-op translation lives in
//! `replay_ops`.

use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::ui::{ScrollPosition, UiGlobalTransform};
use bevy::window::{CursorMoved, PrimaryWindow, WindowEvent};
use serde_json::{Value, json};

use bevy_ui_foundation::{ScrollViewState, UiMotionConfig};

use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::SegmentedButton;
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::interaction::Md3InteractionState;

use bevy_ui_cupertino::components::containment::CupertinoActionSheetRoot;
use bevy_ui_cupertino::components::feedback::CupertinoScrollbarThumb;

use material_design_3_examples::gallery::*;

use crate::capture::PendingShot;
use crate::replay_ops::{build_phase_ops, synthetic_keyboard_input};
use crate::scenario::{
    DRIVER_HEIGHT, DRIVER_WIDTH, DriverOptions, RESET_SETTLE_SECS, ScenarioPlan,
};
use crate::snapshot::{PhaseSnapshotRequest, SnapshotCollector};
use crate::target::MarkerQueries;
use crate::target_entity::resolve_target;

// -----------------------------------------------------------------------
// Replay state
// -----------------------------------------------------------------------

/// A resolved interaction target: the matched entity, the pointer-space
/// centre of its hit rect and the size of that rect.
#[derive(Debug, Clone)]
pub(crate) struct TargetHit {
    pub(crate) entity: Entity,
    pub(crate) center: Vec2,
    pub(crate) size: Vec2,
}

/// Step of the replay state machine.
///
/// `Idle` starts the next queued scenario; then the driver settles the reset layout (`Layout`),
/// optionally applies the scenario's `scroll_y` (`Scroll`) and reveals its target (`Reveal`),
/// replays the phase micro-ops (`Ops`) and finishes the scenario (`Finish`). `Done` ends the run.
#[derive(Debug)]
pub(crate) enum Stage {
    Idle,
    Layout {
        remaining: f32,
    },
    /// Applies the scenario's synchronized `scroll_y` before the reveal /
    /// interaction phases. Polls until the request is reached or the
    /// clamped `max_offset` is stable across two polls, so a late extent
    /// measurement cannot clamp the requested offset away.
    Scroll {
        remaining: f32,
        attempts: u32,
        last_max_offset: Option<f32>,
    },
    Reveal {
        target: Value,
        attempts: u32,
        remaining: f32,
    },
    Ops,
    Finish,
    Done,
}

/// A single low-level input action produced from a scenario phase.
#[derive(Debug)]
pub(crate) enum MicroOp {
    Move(Vec2),
    /// Pointer move with an explicit post-move wait, used for drag
    /// steps so the per-step wait is exactly the scenario `step_ms`
    /// (Flutter pumps `step_ms` after each `moveTo`) instead of the
    /// generic 35 ms move wait stacked on top of a separate `Wait`.
    MoveWait(Vec2, f32),
    Press,
    Release,
    Wheel(f32),
    Key {
        entity: Entity,
        text: String,
    },
    Wait(f32),
    Capture {
        path: PathBuf,
        label: String,
    },
}
/// Synthetic frame rate for frame-counted waits.
///
/// Micro-op waits (including timed phases' `duration_ms`-derived waits) are converted to a whole
/// number of frames at this rate instead of decrementing a wall-clock `Time` delta, so a phase's
/// frame count does not drift with the host's actual fps.
///
/// Residual nondeterminism: the stage settle waits (`Layout`/`Scroll`/`Reveal`) and the widgets'
/// own animation clocks still run on real time, so a mid-animation capture can still land a frame
/// or two off when the render rate differs from 60 Hz.
pub(crate) const WAIT_HZ: f32 = 60.0;

/// Converts a wait in seconds to whole synthetic frames at [`WAIT_HZ`].
pub(crate) fn frames_for_wait(secs: f32) -> u32 {
    (secs.max(0.0) * WAIT_HZ).ceil() as u32
}

/// Interval between `Stage::Scroll` extent polls.
const SCROLL_POLL_SECS: f32 = 0.16;
/// Bounded `Stage::Scroll` poll count: about two seconds of polls.
const SCROLL_MAX_ATTEMPTS: u32 = 13;

/// Whether a `scroll_y` poll settled: the request was reached, or the
/// clamped offset sits at a measured `max_offset` that already held on
/// the previous poll (the request is genuinely beyond the content end).
fn scroll_poll_settled(
    requested: f32,
    applied: f32,
    max_offset: f32,
    last_max_offset: Option<f32>,
    measured: bool,
) -> bool {
    // A raw (unclamped, unmeasured) application of the request does not
    // count as reached: foundation `jump_to` stores the requested
    // offset verbatim, so an early poll against zero extents would
    // report success before the measured clamp is known.
    if measured && (applied - requested).abs() <= 0.01 {
        return true;
    }
    measured
        && (applied - max_offset).abs() <= 0.01
        && last_max_offset.is_some_and(|last| (max_offset - last).abs() <= 0.01)
}

/// Window-space top/bottom of a node from its centre transform.
fn node_top_bottom(transform: &UiGlobalTransform, computed: &ComputedNode) -> (f32, f32) {
    let scale = computed.inverse_scale_factor;
    let center_y = transform.translation.y * scale;
    let half_height = computed.size().y * scale * 0.5;
    (center_y - half_height, center_y + half_height)
}

/// The matched entity's own rect (Flutter `getRect(finder.first)`), not
/// the adopted interactive-ancestor size carried by [`TargetHit::size`].
fn own_top_bottom(
    hit: &TargetHit,
    nodes: &Query<(&UiGlobalTransform, &ComputedNode)>,
) -> (f32, f32) {
    nodes.get(hit.entity).map_or_else(
        |_| {
            (
                hit.center.y - hit.size.y * 0.5,
                hit.center.y + hit.size.y * 0.5,
            )
        },
        |(transform, computed)| node_top_bottom(transform, computed),
    )
}

/// Page-scroll offset that reveals a target the way the Flutter driver
/// does: Cupertino uses `_revealInPage` (the minimal move that brings
/// the rect inside the page viewport); Material uses
/// `tester.ensureVisible` at its default alignment 0 (the target top
/// aligned with the page viewport top, even when already visible).
fn reveal_offset_y(
    hit_top: f32,
    hit_bottom: f32,
    current_offset_y: f32,
    viewport_top: f32,
    viewport_bottom: f32,
    cupertino: bool,
) -> f32 {
    if cupertino {
        if hit_top < viewport_top {
            return current_offset_y - (viewport_top - hit_top);
        }
        if hit_bottom > viewport_bottom {
            return current_offset_y + (hit_bottom - viewport_bottom);
        }
        return current_offset_y;
    }
    hit_top + current_offset_y - viewport_top
}

/// Clamps a desired page-scroll offset to the measured legal range, mirroring the Flutter driver's
/// jumps.
///
/// `_applyScrollY` and `_revealInPage` clamp to `[minScrollExtent, maxScrollExtent]` before
/// `jumpTo`, and `Scrollable.ensureVisible` clamps its target the same way.
///
/// Foundation `ScrollViewState::jump_to` is unclamped (WP-6: out-of-range jumps settle through the
/// spring path), so the driver applies the clamp itself instead of relying on the settle; an
/// unmeasured extent keeps the raw request for the next poll.
const fn clamped_page_offset(desired: f32, max_offset: f32, measured: bool) -> f32 {
    if measured {
        desired.clamp(0.0, max_offset.max(0.0))
    } else {
        desired.max(0.0)
    }
}

/// Driver state for the running scenario: the scenario queue, the current
/// stage, the queued micro-ops and the records collected for the output log.
#[derive(Resource, Debug)]
pub(crate) struct ReplayState {
    pub(crate) options: DriverOptions,
    pub(crate) scenarios: Vec<ScenarioPlan>,
    pub(crate) index: usize,
    pub(crate) stage: Stage,
    pub(crate) ops: VecDeque<MicroOp>,
    /// Remaining micro-op wait, counted down one synthetic frame per
    /// `drive_replay` invocation (see [`WAIT_HZ`]).
    pub(crate) wait_frames: u32,
    pub(crate) shot: Option<PendingShot>,
    pub(crate) phase_index: usize,
    pub(crate) phase_active: bool,
    pub(crate) phase_frames: Vec<String>,
    pub(crate) phase_target: Option<Value>,
    pub(crate) phase_records: Vec<Value>,
    pub(crate) current_phase: String,
    pub(crate) active: bool,
    pub(crate) reset_pending: bool,
    pub(crate) pending_populate: u8,
    pub(crate) had_error: bool,
    pub(crate) started: bool,
    /// Offset actually applied to the page scroller for the running
    /// scenario (after clamping), mirrored into the output log.
    pub(crate) applied_scroll_y: f32,
    /// Bounded retries used to scroll an offscreen phase target into view.
    pub(crate) phase_scroll_attempts: u8,
    /// Reduced-motion value staged by `start_next` for the scenario that
    /// is about to run; applied to the theme/motion resources by
    /// `drive_replay` in the same frame the scenario starts.
    pub(crate) pending_reduced_motion: Option<bool>,
    /// Family staged by `start_next`; applied to the `GalleryFamily`
    /// resource by the reset system before the preview repopulates, so
    /// the scheme-change rebuild and the explicit populate both spawn
    /// the scenario's family.
    pub(crate) pending_family: Option<GalleryFamily>,
    /// Preview-width override staged by `start_next`; applied to
    /// `GalleryLayout` by the reset system in the same way.
    pub(crate) pending_preview_width: Option<Option<f32>>,
    /// Phase-end snapshot request staged where the phase record is
    /// pushed; drained later the same frame by the snapshot collector
    /// system (see `snapshot.rs`).
    pub(crate) pending_snapshot: Option<PhaseSnapshotRequest>,
}

/// Callback events recorded for the current scenario, mirrored into
/// `bevy_callbacks.json` and `bevy_callbacks.log`.
#[derive(Resource, Debug, Default)]
pub(crate) struct CallbackLog {
    pub(crate) events: Vec<Value>,
    pub(crate) phase: String,
    pub(crate) active: bool,
}

impl ReplayState {
    /// Creates the driver state for the given options and loaded scenarios.
    pub(crate) fn new(options: DriverOptions, scenarios: Vec<ScenarioPlan>) -> Self {
        Self {
            options,
            scenarios,
            index: 0,
            stage: Stage::Idle,
            ops: VecDeque::new(),
            wait_frames: 0,
            shot: None,
            phase_index: 0,
            phase_active: false,
            phase_frames: Vec::new(),
            phase_target: None,
            phase_records: Vec::new(),
            current_phase: "setup".to_owned(),
            active: false,
            reset_pending: false,
            pending_populate: 0,
            had_error: false,
            started: false,
            applied_scroll_y: 0.0,
            phase_scroll_attempts: 0,
            pending_reduced_motion: None,
            pending_family: None,
            pending_preview_width: None,
            pending_snapshot: None,
        }
    }

    /// The scenario currently being replayed, if any.
    pub(crate) fn current(&self) -> Option<&ScenarioPlan> {
        self.scenarios.get(self.index)
    }

    /// Applies the reduced-motion preference staged by `start_next`.
    ///
    /// Both resources are written together: components read `Md3Theme::reduced_motion` while
    /// `bevy_ui_foundation` springs and scrollbar fades read `UiMotionConfig`. The core sync system
    /// would mirror either side, but writing both keeps the driver explicit and immune to
    /// same-frame sync ordering.
    pub(crate) fn apply_pending_reduced_motion(
        &mut self,
        theme: &mut Md3Theme,
        motion_config: Option<&mut UiMotionConfig>,
    ) {
        let Some(reduced_motion) = self.pending_reduced_motion.take() else {
            return;
        };
        theme.reduced_motion = reduced_motion;
        if let Some(config) = motion_config {
            config.reduced_motion = reduced_motion;
        }
        println!("[parity-driver] reduced_motion={reduced_motion}");
    }

    /// Moves from setup into the reveal (if the scenario asks for one) or
    /// straight to the interaction phases.
    pub(crate) fn enter_interaction_stage(&mut self) {
        let reveal = self.current().and_then(|scenario| scenario.reveal.clone());
        if let Some(target) = reveal {
            self.stage = Stage::Reveal {
                target,
                attempts: 0,
                remaining: 0.2,
            };
        } else {
            self.stage = Stage::Ops;
        }
    }

    /// Starts the next queued scenario: clears its output directory, resets the
    /// collected state and stages the scenario's motion, family and
    /// preview-width overrides for the gallery reset.
    pub(crate) fn start_next(&mut self, log: &mut CallbackLog) {
        if self.index >= self.scenarios.len() {
            self.finish_all();
            return;
        }
        let scenario = self.scenarios[self.index].clone();
        let work_dir = self.options.out_dir.join(&scenario.slug);
        // Clear stale frames from earlier runs so a screenshot that never
        // arrives cannot be mistaken for a fresh capture (and leftover
        // PNGs never masquerade as this run's output).
        let frames_dir = work_dir.join("frames");
        match fs::remove_dir_all(&frames_dir) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                eprintln!(
                    "cannot clear stale frames dir {}: {error}",
                    frames_dir.display()
                );
                self.had_error = true;
            }
        }
        if let Err(error) = fs::create_dir_all(&frames_dir) {
            eprintln!("cannot create {}: {error}", frames_dir.display());
            self.had_error = true;
        }
        log.events.clear();
        log.phase = "setup".to_owned();
        // Stay silent until the first interaction phase: reset/layout
        // produces incidental focus and hover transitions that are not
        // part of the scenario contract.
        log.active = false;
        self.ops.clear();
        self.wait_frames = 0;
        self.shot = None;
        self.phase_index = 0;
        self.phase_active = false;
        self.phase_frames.clear();
        self.phase_target = None;
        self.phase_records.clear();
        self.current_phase = "setup".to_owned();
        self.active = true;
        self.reset_pending = true;
        self.pending_populate = 0;
        self.applied_scroll_y = 0.0;
        self.phase_scroll_attempts = 0;
        self.pending_snapshot = None;
        self.pending_reduced_motion = Some(scenario.reduced_motion);
        self.pending_family = Some(scenario.family);
        self.pending_preview_width = Some(scenario.breakpoint_px);
        // Pin the gallery section filter before the reset repopulates
        // the preview (the filter is consulted at spawn time).
        set_section_filter_override(scenario.section_filter.clone());
        self.stage = Stage::Layout {
            remaining: RESET_SETTLE_SECS,
        };
        println!(
            "[parity-driver] scenario {}/{}: {} ({})",
            self.index + 1,
            self.scenarios.len(),
            scenario.id,
            scenario.category
        );
    }

    /// Ends the run: writes the driver summary and moves the stage to `Done`.
    pub(crate) fn finish_all(&mut self) {
        self.active = false;
        self.stage = Stage::Done;
        let summary = json!({
            "backend": "bevy",
            "driver": "parity_interaction_driver",
            "scenarios_dir": self.options.scenarios_dir,
            "out_dir": self.options.out_dir,
            "scenario_count": self.index,
            "failed": self.had_error,
        });
        if let Err(error) = fs::create_dir_all(&self.options.out_dir) {
            eprintln!("cannot create {}: {error}", self.options.out_dir.display());
            self.had_error = true;
        }
        if let Err(error) = fs::write(
            self.options.out_dir.join("bevy_driver_summary.json"),
            serde_json::to_string_pretty(&summary).unwrap_or_default(),
        ) {
            eprintln!("cannot write bevy_driver_summary.json: {error}");
            self.had_error = true;
        }
    }

    /// Writes the callback log, the phase records and the snapshot for the
    /// finished scenario, then starts the next one.
    pub(crate) fn finish_scenario(
        &mut self,
        log: &mut CallbackLog,
        snapshots: &mut SnapshotCollector,
    ) {
        let Some(scenario) = self.scenarios.get(self.index).cloned() else {
            self.finish_all();
            return;
        };
        let work_dir = self.options.out_dir.join(&scenario.slug);
        let result = json!({
            "backend": "bevy",
            "driver": "parity_interaction_driver",
            "scenario": scenario.id,
            "category": scenario.category,
            "suite": scenario.suite,
            "scenario_path": scenario.path,
            "scroll_y": self.applied_scroll_y,
            "viewport": {
                "width": DRIVER_WIDTH,
                "height": DRIVER_HEIGHT,
                "device_pixel_ratio": 1.0,
            },
            "frames": self.phase_frames,
            "phases": self.phase_records,
            "events": log.events,
            "callbacks": log.events,
            "phase_at_finish": self.current_phase,
        });
        if let Err(error) = fs::write(
            work_dir.join("bevy_callbacks.json"),
            serde_json::to_string_pretty(&result).unwrap_or_default(),
        ) {
            eprintln!("cannot write bevy_callbacks.json: {error}");
            self.had_error = true;
        }
        crate::snapshot::write_snapshot_file(self, snapshots, &scenario);
        let mut jsonl = String::new();
        for event in &log.events {
            if let Ok(line) = serde_json::to_string(event) {
                jsonl.push_str(&line);
                jsonl.push('\n');
            }
        }
        if let Err(error) = fs::write(work_dir.join("bevy_callbacks.log"), jsonl) {
            eprintln!("cannot write bevy_callbacks.log: {error}");
            self.had_error = true;
        }
        println!(
            "[parity-driver] wrote {} ({} callbacks)",
            work_dir.display(),
            log.events.len()
        );
        log.active = false;
        self.index += 1;
        self.start_next(log);
    }
}

// -----------------------------------------------------------------------
// System: reset / reveal / drive
// -----------------------------------------------------------------------

/// Queries used by the replay state machine.
///
/// Grouping them keeps [`drive_replay`] under Bevy's 16-parameter limit
/// for `SystemParamFunction` tuple implementations.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct ReplayWorld<'w, 's> {
    window: Query<'w, 's, &'static mut Window, With<PrimaryWindow>>,
    primary: Query<'w, 's, Entity, With<PrimaryWindow>>,
    texts: Query<
        'w,
        's,
        (
            Entity,
            &'static Text,
            &'static UiGlobalTransform,
            &'static ComputedNode,
        ),
    >,
    a11y: Query<'w, 's, (Entity, &'static Md3A11yMeta, &'static UiGlobalTransform)>,
    segments: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<SegmentedButton>,
    >,
    keys: Query<'w, 's, (Entity, &'static ParityKey)>,
    scrollbar_tracks: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<CupertinoScrollbarThumb>,
    >,
    action_sheets: Query<
        'w,
        's,
        (Entity, &'static UiGlobalTransform, &'static ComputedNode),
        With<CupertinoActionSheetRoot>,
    >,
    markers: MarkerQueries<'w, 's>,
    nodes: Query<'w, 's, (&'static UiGlobalTransform, &'static ComputedNode)>,
    parents: Query<'w, 's, &'static ChildOf>,
    interactions: Query<'w, 's, &'static Md3InteractionState>,
    page_scrollers: Query<
        'w,
        's,
        (
            &'static mut ScrollViewState,
            &'static mut ScrollPosition,
            &'static UiGlobalTransform,
            &'static ComputedNode,
        ),
        With<PageScroller>,
    >,
}

/// Replay system: advances the current stage, emits synthetic window and input
/// events for the queued micro-ops and collects the phase output.
pub(crate) fn drive_replay(
    mut state: ResMut<ReplayState>,
    mut log: ResMut<CallbackLog>,
    mut commands: Commands,
    mut window_events: MessageWriter<WindowEvent>,
    mut mouse_wheel_events: MessageWriter<MouseWheel>,
    mut keyboard_events: MessageWriter<KeyboardInput>,
    mut focus: Option<ResMut<InputFocus>>,
    mut theme: ResMut<Md3Theme>,
    mut motion_config: Option<ResMut<UiMotionConfig>>,
    mut exit: MessageWriter<AppExit>,
    time: Res<Time>,
    mut snapshots: ResMut<SnapshotCollector>,
    mut world: ReplayWorld,
) {
    let dt = time.delta_secs().min(0.1);
    let window_size = world
        .window
        .single()
        .map(|window| Vec2::new(window.width(), window.height()))
        .unwrap_or(Vec2::new(DRIVER_WIDTH, DRIVER_HEIGHT));
    let Ok(window_entity) = world.primary.single() else {
        return;
    };

    if !state.started {
        state.started = true;
        state.start_next(&mut log);
        state.apply_pending_reduced_motion(&mut theme, motion_config.as_deref_mut());
    }

    // Frame-counted micro-op waits (see `WAIT_HZ`): one synthetic frame
    // per invocation, independent of the host's wall-clock frame rate.
    // The stage settles below still consume the real `dt`.
    if state.wait_frames > 0 {
        state.wait_frames -= 1;
        if state.wait_frames > 0 {
            return;
        }
    }

    if crate::capture::shot_still_pending(&mut state) {
        return;
    }

    match &state.stage {
        Stage::Idle => {
            state.start_next(&mut log);
            state.apply_pending_reduced_motion(&mut theme, motion_config.as_deref_mut());
        }
        Stage::Layout { remaining } => {
            let remaining = *remaining - dt;
            if remaining > 0.0 {
                state.stage = Stage::Layout { remaining };
            } else {
                let scroll_y = state.current().map_or(0.0, |scenario| scenario.scroll_y);
                if scroll_y > 0.0 {
                    state.stage = Stage::Scroll {
                        remaining: 0.0,
                        attempts: 0,
                        last_max_offset: None,
                    };
                } else {
                    state.enter_interaction_stage();
                }
            }
        }
        Stage::Scroll {
            remaining,
            attempts,
            last_max_offset,
        } => {
            // Copy the stage fields before touching `state` mutably: the
            // `match &state.stage` borrow must end first (E0502).
            let remaining = *remaining - dt;
            let attempts = *attempts;
            let last_max_offset = *last_max_offset;
            if remaining > 0.0 {
                state.stage = Stage::Scroll {
                    remaining,
                    attempts,
                    last_max_offset,
                };
                return;
            }
            // `scroll_y` is synchronized with the Flutter driver:
            // logical pixels from the top of the filtered section
            // content. Both sides clamp to the measured maximum extent,
            // so a request beyond the content end stops at the last full
            // viewport instead of overscrolling.
            let scroll_y = state
                .current()
                .map_or(0.0, |scenario| scenario.scroll_y)
                .max(0.0);
            let mut applied = 0.0;
            let mut max_offset = 0.0;
            let mut content_extent = 0.0;
            let mut measured = false;
            for (mut view, mut position, ..) in &mut world.page_scrollers {
                // Same mechanism as the gallery's `--scroll`: set the
                // `ScrollViewState` offset and mirror it into
                // `ScrollPosition`. Foundation `jump_to` is unclamped
                // (WP-6), so clamp the request against the measured
                // `max_offset` here, like Flutter's
                // `_applyScrollY` (`jumpTo(clamp(0, maxScrollExtent))`).
                max_offset = view.max_offset().y;
                content_extent = view.content_extent.y;
                measured = view.has_measured_extents();
                let target_y = clamped_page_offset(scroll_y, max_offset, measured);
                let target = Vec2::new(view.offset.x, target_y);
                applied = view.jump_to(target).y;
                position.0 = view.offset;
            }
            state.applied_scroll_y = applied;
            let attempts = attempts + 1;
            // Extents grow over several layout passes (fonts, lazy
            // sections), so a single early poll can clamp against a
            // short-lived extent. Keep polling until the request is
            // reached or `max_offset` is stable across two polls; the
            // attempt cap bounds the wait at about two seconds.
            let settled =
                scroll_poll_settled(scroll_y, applied, max_offset, last_max_offset, measured);
            if !settled && attempts < SCROLL_MAX_ATTEMPTS {
                state.stage = Stage::Scroll {
                    remaining: SCROLL_POLL_SECS,
                    attempts,
                    last_max_offset: Some(max_offset),
                };
                return;
            }
            println!(
                "[parity-driver] scroll_y requested {scroll_y} applied {applied} \
                 max_offset {max_offset} content_extent {content_extent} attempts {attempts}"
            );
            state.enter_interaction_stage();
        }
        Stage::Reveal {
            target,
            attempts,
            remaining,
        } => {
            let remaining = *remaining - dt;
            if remaining > 0.0 {
                state.stage = Stage::Reveal {
                    target: target.clone(),
                    attempts: *attempts,
                    remaining,
                };
                return;
            }
            let hit = resolve_target(
                target,
                window_size,
                &world.texts,
                &world.a11y,
                &world.segments,
                &world.keys,
                &world.scrollbar_tracks,
                &world.action_sheets,
                &world.markers,
                &world.nodes,
                &world.parents,
                &world.interactions,
            );
            let mut attempts = *attempts + 1;
            if let Some(hit) = hit {
                // Mirror the Flutter setup reveal against the page
                // scroller's own viewport (not the full window):
                // Material `ensureVisible` top-aligns the target even
                // when it is already visible, Cupertino `_revealInPage`
                // moves only by the minimal amount that brings the rect
                // inside the viewport. The previous window-centred
                // (55 %) band left targets that were visible in the
                // window but clipped above the scroller untouched and
                // landed every offscreen target at a different offset
                // than Flutter's rest frame.
                let cupertino = state
                    .current()
                    .is_some_and(|scenario| scenario.family == GalleryFamily::Cupertino);
                let (hit_top, hit_bottom) = own_top_bottom(&hit, &world.nodes);
                let mut moved = false;
                let mut applied_y = 0.0;
                for (mut view, mut position, transform, computed) in &mut world.page_scrollers {
                    let (viewport_top, viewport_bottom) = node_top_bottom(transform, computed);
                    let before_y = view.offset.y;
                    let desired = reveal_offset_y(
                        hit_top,
                        hit_bottom,
                        before_y,
                        viewport_top,
                        viewport_bottom,
                        cupertino,
                    );
                    // Flutter `_revealInPage` (and `ensureVisible`)
                    // clamp the jump target to the legal range.
                    let desired = clamped_page_offset(
                        desired,
                        view.max_offset().y,
                        view.has_measured_extents(),
                    );
                    let offset_x = view.offset.x;
                    applied_y = view.jump_to(Vec2::new(offset_x, desired)).y;
                    position.0 = view.offset;
                    moved = (applied_y - before_y).abs() > 0.01;
                    println!(
                        "[parity-driver] reveal attempt {attempts} hit_top {hit_top} \
                         hit_bottom {hit_bottom} viewport_top {viewport_top} \
                         viewport_bottom {viewport_bottom} before_y {before_y} \
                         desired {desired} applied_y {applied_y} moved {moved}"
                    );
                }
                if moved && attempts < 8 {
                    // Re-poll after a layout pass: a clamped jump (or a
                    // late layout shift) settles when a poll stops
                    // moving the offset.
                    state.stage = Stage::Reveal {
                        target: target.clone(),
                        attempts,
                        remaining: 0.16,
                    };
                    return;
                }
                println!(
                    "[parity-driver] reveal applied_scroll_y {applied_y} \
                     attempts {attempts} cupertino={cupertino}"
                );
                attempts = 8;
            }
            if attempts >= 8 {
                state.stage = Stage::Ops;
            } else {
                state.stage = Stage::Reveal {
                    target: target.clone(),
                    attempts,
                    remaining: 0.20,
                };
            }
        }
        Stage::Ops => {
            if !state.phase_active {
                let Some(scenario) = state.current().cloned() else {
                    state.stage = Stage::Finish;
                    return;
                };
                if state.phase_index >= scenario.phases.len() {
                    state.stage = Stage::Finish;
                    return;
                }
                let phase = scenario.phases[state.phase_index].clone();
                if state.phase_index == 0 {
                    log.events.clear();
                    log.active = true;
                    // Record the synchronized viewport offset so the
                    // comparator can assert both backends applied the
                    // same `scroll_y`. The name is not a widget
                    // callback, so callback comparison ignores it.
                    log.events.push(json!({
                        "event": "scroll_y",
                        "callback": "scroll_y",
                        "value": state.applied_scroll_y,
                        "phase": "setup",
                        "backend": "bevy",
                    }));
                }
                state.current_phase = phase.id.clone();
                log.phase = phase.id.clone();
                state.phase_frames.clear();
                state.phase_target = None;
                let work_dir = state.options.out_dir.join(&scenario.slug);
                let frames_dir = work_dir.join("frames");
                let default_target = scenario.target.as_ref();
                let (ops, hit) = build_phase_ops(
                    &phase,
                    default_target,
                    &frames_dir,
                    window_size,
                    &world.texts,
                    &world.a11y,
                    &world.segments,
                    &world.keys,
                    &world.scrollbar_tracks,
                    &world.action_sheets,
                    &world.markers,
                    &world.nodes,
                    &world.parents,
                    &world.interactions,
                );
                // Phase targets are resolved after the one-shot setup
                // reveal, so a later phase can still point below the
                // viewport (for example an action sheet's Cancel group).
                // Bring such a target into the reveal band before
                // replaying its gesture, with a bounded retry count.
                // An unresolved run (hidden/not-yet-laid-out subtree,
                // e.g. a sheet's reopen button right after dismissal)
                // retries on the next frame instead of aiming at the
                // fallback centre.
                if hit.is_none()
                    && (phase.target.is_some() || default_target.is_some())
                    && state.phase_scroll_attempts < 40
                {
                    state.phase_scroll_attempts += 1;
                    return;
                }
                if let Some(hit) = &hit
                    && state.phase_scroll_attempts < 3
                    && (hit.center.y < 0.0 || hit.center.y > window_size.y)
                {
                    // Rescue an offscreen phase target with the same
                    // Flutter reveal arithmetic as `Stage::Reveal`
                    // (page viewport, not the window's 55 % band).
                    let cupertino = scenario.family == GalleryFamily::Cupertino;
                    let (hit_top, hit_bottom) = own_top_bottom(hit, &world.nodes);
                    for (mut view, mut position, transform, computed) in &mut world.page_scrollers {
                        let (viewport_top, viewport_bottom) = node_top_bottom(transform, computed);
                        let desired = reveal_offset_y(
                            hit_top,
                            hit_bottom,
                            view.offset.y,
                            viewport_top,
                            viewport_bottom,
                            cupertino,
                        );
                        let desired = clamped_page_offset(
                            desired,
                            view.max_offset().y,
                            view.has_measured_extents(),
                        );
                        let offset_x = view.offset.x;
                        let applied = view.jump_to(Vec2::new(offset_x, desired));
                        position.0 = applied;
                    }
                    state.phase_scroll_attempts += 1;
                    return;
                }
                // Reaching here with no hit and a named target means the
                // bounded retries above are exhausted. The phase is an
                // error, never a centre click: set `had_error` (the exit
                // code derives from it), keep the `unresolved_target`
                // event in the callback log, record the skipped phase
                // with the usual record schema, and advance past it.
                // (A coordinates target cannot reach here unresolved:
                // `build_phase_ops` only falls back to the centre for
                // target-less/coordinate phases.)
                if hit.is_none() && (phase.target.is_some() || default_target.is_some()) {
                    let named_target = phase.target.as_ref().or(default_target).cloned();
                    state.had_error = true;
                    eprintln!(
                        "[parity-driver] WARN unresolved_target phase={} target={}",
                        phase.id,
                        named_target
                            .as_ref()
                            .map_or_else(|| "null".to_owned(), |value| value.to_string(),)
                    );
                    log.events.push(json!({
                        "event": "unresolved_target",
                        "callback": "unresolved_target",
                        "value": named_target.unwrap_or(Value::Null),
                        "phase": phase.id,
                        "backend": "bevy",
                    }));
                    state.pending_snapshot = Some(PhaseSnapshotRequest {
                        phase_index: state.phase_index,
                        skipped: true,
                    });
                    let frames = state.phase_frames.clone();
                    let target = state.phase_target.clone();
                    state.phase_records.push(json!({
                        "phase": phase.id,
                        "action": format!("{:?}", phase.action).to_lowercase(),
                        "frames": frames,
                        "target": target,
                    }));
                    state.phase_scroll_attempts = 0;
                    state.phase_index += 1;
                    return;
                }
                state.phase_scroll_attempts = 0;
                if let Some(hit) = hit {
                    state.phase_target = Some(json!({
                        "x": hit.center.x - hit.size.x * 0.5,
                        "y": hit.center.y - hit.size.y * 0.5,
                        "width": hit.size.x,
                        "height": hit.size.y,
                        "space": "window",
                    }));
                }
                state.ops = ops;
                state.phase_active = true;
                return;
            }

            if state.ops.is_empty() {
                let phase = state
                    .current()
                    .and_then(|scenario| scenario.phases.get(state.phase_index))
                    .cloned();
                if let Some(phase) = phase {
                    state.pending_snapshot = Some(PhaseSnapshotRequest {
                        phase_index: state.phase_index,
                        skipped: false,
                    });
                    let frames = state.phase_frames.clone();
                    let target = state.phase_target.clone();
                    state.phase_records.push(json!({
                        "phase": phase.id,
                        "action": format!("{:?}", phase.action).to_lowercase(),
                        "frames": frames,
                        "target": target,
                    }));
                }
                state.phase_active = false;
                state.phase_index += 1;
                state.phase_scroll_attempts = 0;
                return;
            }

            let Some(op) = state.ops.pop_front() else {
                return;
            };
            match op {
                MicroOp::Move(position) => {
                    window_events.write(WindowEvent::CursorMoved(CursorMoved {
                        window: window_entity,
                        position,
                        delta: Some(Vec2::ZERO),
                    }));
                    // `RelativeCursorPosition` (scrollbar hover reveal)
                    // reads Window::physical_cursor_position, which
                    // synthetic CursorMoved events do not update — set
                    // it explicitly like a real OS move would.
                    if let Ok(mut window) = world.window.get_mut(window_entity) {
                        let scale = window.scale_factor();
                        window.set_physical_cursor_position(Some((position * scale).as_dvec2()));
                    }
                    state.wait_frames = frames_for_wait(0.035);
                }
                MicroOp::MoveWait(position, wait) => {
                    window_events.write(WindowEvent::CursorMoved(CursorMoved {
                        window: window_entity,
                        position,
                        delta: Some(Vec2::ZERO),
                    }));
                    if let Ok(mut window) = world.window.get_mut(window_entity) {
                        let scale = window.scale_factor();
                        window.set_physical_cursor_position(Some((position * scale).as_dvec2()));
                    }
                    state.wait_frames = frames_for_wait(wait);
                }
                MicroOp::Press => {
                    window_events.write(WindowEvent::MouseButtonInput(MouseButtonInput {
                        button: MouseButton::Left,
                        state: ButtonState::Pressed,
                        window: window_entity,
                    }));
                    state.wait_frames = frames_for_wait(0.035);
                }
                MicroOp::Release => {
                    window_events.write(WindowEvent::MouseButtonInput(MouseButtonInput {
                        button: MouseButton::Left,
                        state: ButtonState::Released,
                        window: window_entity,
                    }));
                    state.wait_frames = frames_for_wait(0.035);
                }
                MicroOp::Wheel(delta) => {
                    // Scenario deltas are Flutter `PointerScrollEvent`
                    // logical pixels (positive = down). Bevy's
                    // `MouseWheel` convention is the opposite sign
                    // (positive = up), so emit the negated value as a
                    // Pixel-unit wheel on both channels: the generic
                    // `WindowEvent` channel feeds Bevy picking's
                    // pointer-scroll translation, while the foundation
                    // wheel system (`handle_mouse_wheel_scroll_system`)
                    // reads `Message<MouseWheel>` only — a channel the
                    // winit runner fills from OS events, which synthetic
                    // `WindowEvent` writes never reach. Writing only
                    // `WindowEvent` left every wheel phase inert.
                    // Pixel deltas are physical pixels, so scale by the
                    // window factor to land the scenario's logical px.
                    let scale_factor = world
                        .window
                        .get(window_entity)
                        .map_or(1.0, |window| window.scale_factor());
                    let wheel = MouseWheel {
                        unit: MouseScrollUnit::Pixel,
                        x: 0.0,
                        y: -delta * scale_factor,
                        window: window_entity,
                        phase: TouchPhase::Moved,
                    };
                    window_events.write(WindowEvent::MouseWheel(wheel));
                    mouse_wheel_events.write(wheel);
                    state.wait_frames = frames_for_wait(0.035);
                }
                MicroOp::Key { entity, text } => {
                    if entity != Entity::PLACEHOLDER
                        && let Some(focus) = focus.as_deref_mut()
                    {
                        focus.set(entity, FocusCause::Pressed);
                    }
                    keyboard_events.write(synthetic_keyboard_input(
                        &text,
                        window_entity,
                        ButtonState::Pressed,
                    ));
                    keyboard_events.write(synthetic_keyboard_input(
                        &text,
                        window_entity,
                        ButtonState::Released,
                    ));
                    state.wait_frames = frames_for_wait(0.016);
                }
                MicroOp::Wait(seconds) => state.wait_frames = frames_for_wait(seconds),
                MicroOp::Capture { path, label } => {
                    crate::capture::request_screenshot(&mut commands, path, label, &mut state);
                }
            }
        }
        Stage::Finish => {
            state.finish_scenario(&mut log, &mut snapshots);
            // `finish_scenario` already started the next scenario (and
            // staged its reduced-motion preference); apply it now so the
            // impending gallery reset spawns under the right setting.
            state.apply_pending_reduced_motion(&mut theme, motion_config.as_deref_mut());
            return;
        }
        Stage::Done => {
            exit.write(if state.had_error {
                AppExit::error()
            } else {
                AppExit::Success
            });
            return;
        }
    }

    if matches!(state.stage, Stage::Done) {
        exit.write(if state.had_error {
            AppExit::error()
        } else {
            AppExit::Success
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{clamped_page_offset, frames_for_wait, reveal_offset_y, scroll_poll_settled};

    #[test]
    fn waits_convert_to_whole_synthetic_frames() {
        assert_eq!(frames_for_wait(0.0), 0);
        assert_eq!(frames_for_wait(0.016), 1);
        assert_eq!(frames_for_wait(0.035), 3);
        assert_eq!(frames_for_wait(0.35), 21);
        assert_eq!(frames_for_wait(-1.0), 0);
    }

    #[test]
    fn scroll_poll_settles_on_request_or_stable_clamp() {
        // Request reached: settled on the first poll.
        assert!(scroll_poll_settled(526.0, 526.0, 2_000.0, None, true));
        // Clamped below the request: not settled until `max_offset`
        // repeats on a consecutive poll.
        assert!(!scroll_poll_settled(1_080.0, 411.0, 411.0, None, true));
        assert!(scroll_poll_settled(
            1_080.0,
            411.0,
            411.0,
            Some(411.0),
            true
        ));
        // A growing extent resets the stability streak.
        assert!(!scroll_poll_settled(
            1_080.0,
            411.0,
            411.0,
            Some(300.0),
            true
        ));
        // Unmeasured extents (max 0) never count as a stable clamp.
        assert!(!scroll_poll_settled(97.5, 0.0, 0.0, Some(0.0), false));
        // A raw unmeasured application of the request is not "reached"
        // either: foundation `jump_to` stores it verbatim, so the poll
        // must wait until the measured clamp is known.
        assert!(!scroll_poll_settled(1_080.0, 1_080.0, 0.0, None, false));
        // Zero max on a measured (shorter-than-viewport) page settles.
        assert!(scroll_poll_settled(1_760.0, 0.0, 0.0, Some(0.0), true));
    }

    #[test]
    fn reveal_offset_mirrors_flutter_algorithms() {
        // Material `ensureVisible`: target top aligned with the page
        // viewport top (299 in the baselines), even when visible.
        assert_eq!(
            reveal_offset_y(399.5, 419.5, 0.0, 299.0, 884.0, false),
            100.5
        );
        assert_eq!(
            reveal_offset_y(1_000.0, 1_200.0, 1_790.0, 300.0, 884.0, false),
            2_490.0
        );
        // Cupertino `_revealInPage`: minimal move into the viewport.
        assert_eq!(reveal_offset_y(400.0, 420.0, 0.0, 299.0, 884.0, true), 0.0);
        assert_eq!(
            reveal_offset_y(125.5, 145.5, 410.0, 299.0, 884.0, true),
            236.5
        );
        assert_eq!(
            reveal_offset_y(800.0, 900.0, 100.0, 299.0, 884.0, true),
            116.0
        );
    }

    #[test]
    fn clamped_page_offset_mirrors_flutter_jump_clamp() {
        // `_applyScrollY(1080)` with a measured max of 410 lands at 410.
        assert_eq!(clamped_page_offset(1_080.0, 410.0, true), 410.0);
        // In-range and negative requests clamp to the legal range.
        assert_eq!(clamped_page_offset(236.5, 410.0, true), 236.5);
        assert_eq!(clamped_page_offset(-5.0, 410.0, true), 0.0);
        // Unmeasured extents keep the raw request (floored at 0) so the
        // next poll can clamp against the real extent.
        assert_eq!(clamped_page_offset(1_080.0, 0.0, false), 1_080.0);
        assert_eq!(clamped_page_offset(-5.0, 0.0, false), 0.0);
    }
}

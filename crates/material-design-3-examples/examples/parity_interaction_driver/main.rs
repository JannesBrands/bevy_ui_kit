//! In-process pointer replay driver for the Bevy Material Design 3 gallery.
//!
//! The driver loads JSON scenarios (by default the bundled sample in
//! `examples/parity_driver/scenarios`) and replays their pointer gestures
//! inside a real Bevy gallery app.
//!
//! Instead of moving the OS cursor it writes genuine Bevy window events
//! (`CursorMoved`, `MouseButtonInput`, `MouseWheel`), so the normal
//! `bevy_picking` / `bevy_ui_widgets` pipeline resolves the interaction and the
//! Material Design 3 components emit their usual ECS events.
//!
//! For every interaction phase the driver renders the gallery into the
//! `<out>/<scenario>/frames/bevy_<phase>.png` directory/name scheme and
//! records every observed callback, semantic event and
//! interaction-state transition in `<out>/<scenario>/bevy_callbacks.json`
//! (plus a JSON-lines mirror that can be passed as `--bevy-log`).
//!
//! The default output directory is `logs/parity/interaction/bevy` under the
//! workspace root (covered by the `logs/` gitignore entry).
//!
//! Usage:
//!
//! ```text
//! cargo run -p material-design-3-examples --example parity_interaction_driver -- \
//!     --out-dir logs/parity/interaction/bevy \
//!     --category cupertino
//! ```
//!
//! No `--scenarios-dir` is needed for the bundled sample: the default is
//! the absolute `examples/parity_driver/scenarios` directory inside this
//! crate (resolved from the manifest dir, so it works from the workspace
//! root), whose `sample.json` declares the `cupertino` suite/category.
//!
//! The gallery is used as a normal dependency on the
//! `material_design_3_examples` library crate (`src/gallery.rs`), so the
//! replay always exercises the exact same layout as the `gallery` example
//! binary. No UI code is duplicated or modified.
//!
//! The Flutter counterpart of this driver is vendored at
//! `tools/md3_gallery_flutter/test/parity_interaction_driver_test.dart`
//! (see `tools/README.md`); both drivers consume the shared scenarios in
//! `tools/parity_interaction/scenarios/`.
//!
//! Module layout: `scenario` (JSON parsing), `replay` (micro-op queue and
//! drive loop), `capture` (screenshot polling), `target`/`target_entity`
//! (target resolution, including `ParityKey`), `replay_ops` (phase to
//! micro-op translation), `observers`, and `trackers`.

#![allow(
    clippy::assigning_clones,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::doc_markdown,
    clippy::filter_map_bool_then,
    clippy::if_not_else,
    clippy::items_after_statements,
    clippy::manual_is_variant_and,
    clippy::map_unwrap_or,
    clippy::needless_collect,
    clippy::option_if_let_else,
    clippy::option_option,
    clippy::print_stderr,
    clippy::print_stdout,
    clippy::question_mark,
    clippy::redundant_clone,
    clippy::redundant_closure_for_method_calls,
    clippy::redundant_pub_crate,
    clippy::similar_names,
    clippy::str_to_string,
    clippy::struct_excessive_bools,
    clippy::suboptimal_flops,
    clippy::too_many_lines,
    clippy::trivially_copy_pass_by_ref,
    clippy::unnecessary_map_or,
    clippy::unwrap_used,
    clippy::used_underscore_binding,
    clippy::useless_conversion,
    clippy::vec_init_then_push,
    clippy::wildcard_imports,
    reason = "this is the parity-replay driver binary: the allow-listed lints fire on replay/scenario plumbing (stdout/stderr logging, JSON scenario handling, capture polling), not on library API"
)]

use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::prelude::*;

use bevy_ui_foundation::AppReactiveUiExt;
use bevy_ui_material::{Md3MaterialTapTargetSize, Md3Plugin, Md3Theme, Md3VisualDensity};

#[allow(
    dead_code,
    reason = "only its unit tests (in this module) call the helpers in driver builds"
)]
mod build_helpers;
mod capture;
mod observers;
mod replay;
mod replay_ops;
mod replay_reset;
mod scenario;
mod snapshot;
mod target;
mod target_entity;
mod trackers;

use material_design_3_examples::gallery::{
    GalleryLayout, GestureDemo, MotionDemo, SEEDS, VirtualDemoStats, assets_dir,
    rebuild_preview_on_scheme_change, register_gallery_systems, sync_page_scroll_extents,
};
use observers::{register_cupertino_observers, register_observers};
use replay::{CallbackLog, ReplayState, drive_replay};
use replay_reset::{populate_reset_preview, reset_gallery_when_requested};
use scenario::{DRIVER_HEIGHT, DRIVER_WIDTH, DriverOptions, ScenarioPlan, load_scenarios};
use trackers::{
    InteractionTracker, ScrollOffsetTracker, SemanticTracker, track_interaction_states,
    track_scroll_offsets, track_semantic_states,
};

/// Builds the replay app: the gallery's own plugins and systems plus the
/// driver's replay state, trackers and callback observers.
fn build_driver_app(options: DriverOptions, scenarios: Vec<ScenarioPlan>) -> App {
    let window = Window {
        title: "Material Design 3 + Base Widgets — Gallery (parity replay)".to_owned(),
        resolution: bevy::window::WindowResolution::new(DRIVER_WIDTH as u32, DRIVER_HEIGHT as u32)
            .with_scale_factor_override(1.0),
        resizable: false,
        ..default()
    };

    let mut app = App::new();
    // Shared with the gallery binary (`material_design_3_examples::gallery::register_gallery_systems`):
    // startup plus the 14 update systems, in the gallery's original order.
    register_gallery_systems(
        app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(window),
                ..default()
            })
            .set(AssetPlugin {
                file_path: assets_dir().display().to_string(),
                ..default()
            }),
    )
    .add_plugins(Md3Plugin)
    // The unified gallery renders both design systems, so the driver adds
    // the Cupertino plugin even for Material runs; its systems are inert
    // without Cupertino entities.
    .add_plugins(bevy_ui_cupertino::CupertinoPlugin)
    .insert_resource({
        let mut theme = Md3Theme::default();
        theme.set_seed_color(SEEDS[0]);
        theme.set_reduced_motion(true);
        // The Flutter baselines were recorded on the test platform, which
        // uses standard density; on desktop the theme default is compact
        // and would shrink every button and pill row by 8 dp.
        theme.set_visual_density(Md3VisualDensity::STANDARD);
        // The same platform default applies to the tap target: padded
        // there, shrink-wrapped on desktop, which makes every padded
        // footprint 8 dp shorter than in the baselines.
        theme.set_material_tap_target_size(Md3MaterialTapTargetSize::Padded);
        theme
    })
    .insert_resource(options.family)
    .init_resource::<GalleryLayout>()
    .init_resource::<VirtualDemoStats>()
    .init_resource::<MotionDemo>()
    .init_resource::<GestureDemo>()
    .register_reactive_resource::<VirtualDemoStats>()
    .register_reactive_resource::<MotionDemo>()
    .register_reactive_resource::<GestureDemo>(),
    );

    app.insert_resource(ReplayState::new(options, scenarios))
        .insert_resource(snapshot::SnapshotCollector::default())
        .insert_resource(CallbackLog::default())
        .insert_resource(InteractionTracker::default())
        .insert_resource(ScrollOffsetTracker::default())
        .insert_resource(SemanticTracker::default())
        // The reset despawns and respawns the whole gallery. It runs in
        // `First` so its command batch is applied before any `Update`
        // system can queue commands against the entities it replaces.
        .add_systems(First, reset_gallery_when_requested)
        // Ordered after the scheme-change rebuild so its spawns have
        // applied when populate checks for existing preview children.
        .add_systems(
            Update,
            populate_reset_preview.after(rebuild_preview_on_scheme_change),
        )
        // Same guarantee as in `register_gallery_systems`, for the
        // driver's populate step: reactive closures must only run against
        // entities the populate just spawned, never ones it despawned.
        .configure_sets(
            Update,
            bevy_ui_foundation::ReactiveSyncSet.after(populate_reset_preview),
        )
        .add_systems(
            Update,
            drive_replay
                .after(populate_reset_preview)
                .after(rebuild_preview_on_scheme_change)
                .after(sync_page_scroll_extents),
        )
        // Semantic transitions run before the interaction-state tracker
        // so a tooltip hiding on pointer exit still precedes the leave
        // `onHover(false)` (the scenario expectation order).
        .add_systems(
            Update,
            track_semantic_states
                .after(drive_replay)
                .before(track_interaction_states),
        )
        .add_systems(Update, track_interaction_states.after(drive_replay))
        .add_systems(Update, track_scroll_offsets.after(drive_replay))
        // Phase snapshots collect after the trackers so same-frame
        // tracker events are part of the phase's callback group.
        .add_systems(
            Update,
            snapshot::collect_phase_snapshot
                .after(track_semantic_states)
                .after(track_interaction_states)
                .after(track_scroll_offsets),
        );
    register_observers(&mut app);
    register_cupertino_observers(&mut app);
    app
}

/// Parses the driver options, loads the scenario plans and runs the replay.
///
/// Prints the option help when parsing fails, and returns an error exit when
/// scenario entries could not be loaded or no scenario matched the filters.
fn parity_main() -> AppExit {
    let options = match DriverOptions::parse() {
        Ok(options) => options,
        Err(error) => {
            if !error.is_empty() {
                eprintln!("{error}");
            }
            println!(
                "parity_interaction_driver — in-process Bevy pointer replay\n\
                 \n\
                 Options:\n\
                   --scenarios-dir DIR   scenario JSON directory (default examples/parity_driver/scenarios)\n\
                   --out-dir DIR         output directory (default logs/parity/interaction/bevy)\n\
                   --category CAT        repeatable/comma separated category, section or suite filter\n\
                   --widget ID           repeatable/comma separated scenario id filter\n\
                   --family FAMILY       gallery family when a scenario names none: base, material (default) or cupertino\n\
                   --strict-scenarios    fail on any scenario entry that fails to load (the default behaviour)\n\
                   --help                show this help"
            );
            return if error.is_empty() {
                AppExit::Success
            } else {
                AppExit::error()
            };
        }
    };
    let loaded = load_scenarios(&options);
    if !loaded.errors.is_empty() {
        eprintln!(
            "{} {} skipped: {}",
            loaded.errors.len(),
            if loaded.errors.len() == 1 {
                "scenario entry"
            } else {
                "scenario entries"
            },
            loaded.errors.join("; ")
        );
        return AppExit::error();
    }
    let scenarios = loaded.scenarios;
    if scenarios.is_empty() {
        eprintln!(
            "no scenarios loaded from {} (categories: {:?}, widgets: {:?})\n\
             The driver defaults to the bundled sample scenarios in \
             examples/parity_driver/scenarios. Pass --scenarios-dir <DIR> to \
             load scenario JSON files (non-underscore-prefixed *.json) \
             from another directory, and check that the directory exists \
             and contains scenarios matching the --category/--widget filters.",
            options.scenarios_dir.display(),
            options.categories,
            options.widgets
        );
        return AppExit::error();
    }
    println!(
        "[parity-driver] {} scenario(s), out {}, strict_scenarios={}",
        scenarios.len(),
        options.out_dir.display(),
        options.strict_scenarios
    );
    let mut app = build_driver_app(options, scenarios);
    app.run()
}

/// Entry point: delegates to `parity_main` and returns its `AppExit`.
fn main() -> AppExit {
    parity_main()
}

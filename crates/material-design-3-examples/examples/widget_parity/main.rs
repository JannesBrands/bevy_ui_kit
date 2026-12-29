//! Kit side of the widget-parity test: replays the stock-widget cases
//! of `tools/widget_parity/cases.json` in a real Bevy window and writes
//! `<out>/<case>/<shot>.png` at pixel ratio 2, next to the Flutter
//! reference images.
//!
//! ```text
//! widget_parity [--cases <file>] --out <dir> [--case <id>]...
//! ```

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::redundant_pub_crate,
    clippy::print_stderr,
    clippy::print_stdout,
    reason = "the replay driver is a terminal tool (stdout progress, stderr errors); it converts canvas pixels to logical floats, and its modules are private so pub(crate) reads as redundant to clippy"
)]

mod capture;
mod cases;
mod cupertino_widgets;
mod driver;
mod input;
mod widgets;

use std::path::PathBuf;
use std::time::Duration;

use bevy::asset::{AssetPlugin, Handle};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::text::Font;
use bevy::time::TimeUpdateStrategy;
use bevy::window::{WindowPlugin, WindowResolution};

use bevy_ui_cupertino::{
    CupertinoBrightness, CupertinoFontRegistry, CupertinoIconFontOverride, CupertinoPlugin,
    CupertinoThemeData,
};
use bevy_ui_material::{
    BASELINE_SEED, Md3IconFontOverride, Md3MaterialTapTargetSize, Md3Plugin, Md3RippleSparkleSeed,
    Md3TargetPlatform, Md3TextFontOverride, Md3Theme, Md3VisualDensity, SPARKLE_CONSTANT_SEED,
    ThemeMode,
};

use bevy_ui_material::core::a11y::Md3FocusRing;

use cases::{CaseSpec, DesignSystem, Variant, parse_cases};

/// What one app run can render.
type Profile = (DesignSystem, Variant);

/// Font handles the driver polls and the control-text case spawns.
#[derive(Resource, Debug, Clone)]
pub(crate) struct FontHandles {
    /// The embedded Inter variable font the Flutter side also loads.
    pub(crate) inter: Handle<Font>,
    /// Material Symbols, for any icon a default widget paints.
    pub(crate) icons: Handle<Font>,
    /// `CupertinoIcons`, for any Cupertino icon a default widget paints.
    pub(crate) cupertino_icons: Handle<Font>,
}

/// Parsed command line.
struct Cli {
    cases_path: PathBuf,
    out_dir: PathBuf,
    case_filter: Vec<String>,
}

const USAGE: &str = "usage: widget_parity [--cases <file>] --out <dir> [--case <id>]...";

/// Repository root derived from this crate's manifest dir
/// (`crates/material-design-3-examples` → repo root).
fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .map_or_else(|| PathBuf::from("."), std::path::Path::to_path_buf)
}

/// Parses the command line. `Err(None)` means `--help` was asked for.
fn parse_cli() -> Result<Cli, Option<String>> {
    let mut cases_path: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut case_filter: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let (name, inline_value) = match arg.split_once('=') {
            Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
            None => (arg, None),
        };
        let mut take_value = |flag: &str| -> Result<String, Option<String>> {
            if let Some(value) = inline_value.clone() {
                return Ok(value);
            }
            args.next()
                .ok_or_else(|| Some(format!("{flag} needs a value\n{USAGE}")))
        };
        match name.as_str() {
            "-h" | "--help" => return Err(None),
            "--cases" => cases_path = Some(PathBuf::from(take_value("--cases")?)),
            "--out" => out_dir = Some(PathBuf::from(take_value("--out")?)),
            "--case" => case_filter.push(take_value("--case")?),
            other => return Err(Some(format!("unknown argument {other:?}\n{USAGE}"))),
        }
    }
    let Some(out_dir) = out_dir else {
        return Err(Some(format!("--out <dir> is required\n{USAGE}")));
    };
    Ok(Cli {
        cases_path: cases_path
            .unwrap_or_else(|| workspace_root().join("tools/widget_parity/cases.json")),
        out_dir,
        case_filter,
    })
}

/// Filters the parsed cases, failing on unknown `--case` ids.
fn select_cases(all: Vec<CaseSpec>, filter: &[String]) -> Result<Vec<CaseSpec>, String> {
    if filter.is_empty() {
        return Ok(all);
    }
    for wanted in filter {
        if !all.iter().any(|case| &case.id == wanted) {
            return Err(format!(
                "unknown case id {wanted:?} (known: {})",
                all.iter()
                    .map(|case| case.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    Ok(all
        .into_iter()
        .filter(|case| filter.iter().any(|wanted| wanted == &case.id))
        .collect())
}

/// Builds the replay app for one design system and appearance: one
/// fixed window sized for the largest canvas of that pixel ratio in
/// the whole case file
/// (not just the selected cases), that system's plugin and default
/// theme (Material at Android density with padded tap targets;
/// Cupertino in light appearance), animations on, and the Inter
/// font. The window geometry must not depend on `--case` selection,
/// or a case rendered alone can rasterize a text glyph a
/// least-significant bit differently from the same case in a full
/// run.
///
/// Each system runs in its own app (see `main`): the two plugins
/// share the foundation layer, so running them in one app would let
/// either system's pictures depend on the other's presence.
fn build_app(
    cases: Vec<CaseSpec>,
    out_dir: PathBuf,
    window_cases: &[CaseSpec],
    (system, variant): Profile,
) -> App {
    let dpr = variant.dpr;
    let same_ratio = || {
        window_cases
            .iter()
            .filter(move |case| case.variant.dpr == dpr)
    };
    let max_width = same_ratio().map(|case| case.width).max().unwrap_or(1);
    let max_height = same_ratio().map(|case| case.height).max().unwrap_or(1);
    let window = Window {
        title: "widget_parity".to_owned(),
        resolution: WindowResolution::new(max_width * dpr, max_height * dpr)
            .with_scale_factor_override(dpr as f32),
        resizable: false,
        present_mode: bevy::window::PresentMode::AutoNoVsync,
        ..default()
    };
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(window),
                ..default()
            })
            .set(RenderPlugin {
                synchronous_pipeline_compilation: true,
                ..default()
            })
            .set(AssetPlugin {
                file_path: workspace_root().join("assets").display().to_string(),
                ..default()
            }),
    )
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
    .add_systems(Last, driver::drive);

    let (inter, icons, cupertino_icons) = {
        let asset_server = app.world().resource::<AssetServer>().clone();
        (
            asset_server.load("fonts/Inter-Variable.ttf"),
            asset_server.load("fonts/MaterialSymbolsRounded.ttf"),
            asset_server.load("fonts/CupertinoIcons.ttf"),
        )
    };
    match system {
        DesignSystem::Material => {
            let mut theme = Md3Theme::default();
            // The Flutter side records with an explicit
            // `colorSchemeSeed`, so the kit side sets the same seed
            // explicitly: setting it selects the generated scheme
            // (primary `#65558F`) the reference images were recorded
            // with, instead of the kit's unset-seed baseline
            // constants. Animations stay on (the default).
            // A `"theme": "baseline"` case keeps the unset seed.
            if !variant.baseline {
                theme.set_seed_color(BASELINE_SEED);
            }
            theme.set_mode(if variant.dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            });
            // The Flutter baselines were recorded on Android: standard
            // density and padded (48 dp) tap targets, unlike the
            // desktop-compact theme default.
            theme.platform = Some(Md3TargetPlatform::Android);
            theme.set_visual_density(Md3VisualDensity::STANDARD);
            theme.set_material_tap_target_size(Md3MaterialTapTargetSize::Padded);
            app.add_plugins(Md3Plugin)
                .insert_resource(theme)
                .add_systems(PostUpdate, constant_sparkle_seed);
            app.world_mut()
                .insert_resource(Md3TextFontOverride::new(inter.clone()));
            app.world_mut()
                .insert_resource(Md3IconFontOverride::new(icons.clone()));
        }
        DesignSystem::Cupertino => {
            // The Flutter side records the default Cupertino theme
            // (brightness unset, following the light test platform)
            // on iOS; mirror both: leave `brightness` at `None` so
            // raw-brightness-keyed paints (the pressed overlays) see
            // the same unset field Flutter sees, and pin the target
            // platform to iOS so mobile tap targets apply on this
            // desktop host. Cupertino's default text styles name
            // `CupertinoSystemText` /
            // `CupertinoSystemDisplay`; register the same Inter file
            // the Flutter side loads under those names.
            let mut theme = CupertinoThemeData::default()
                .with_platform(bevy_ui_cupertino::CupertinoTargetPlatform::Ios);
            if variant.dark {
                theme = theme.with_brightness(CupertinoBrightness::Dark);
            }
            app.add_plugins(CupertinoPlugin)
                .insert_resource(theme)
                .insert_resource(
                    CupertinoFontRegistry::new().with_system_fonts(inter.clone(), inter.clone()),
                )
                .insert_resource(CupertinoIconFontOverride(cupertino_icons.clone()));
        }
    }
    if variant.no_ring {
        app.add_systems(PostUpdate, hide_focus_ring);
    }
    app.world_mut().insert_resource(FontHandles {
        inter,
        icons,
        cupertino_icons,
    });
    app.world_mut().spawn(Camera2d);
    app.insert_resource(driver::DriverState::new(cases, out_dir));
    app
}

/// Flutter tests draw every `InkSparkle` with one seed (`ink_sparkle.dart`,
/// `FLUTTER_TEST`); the kit seeds each press from the entity, so the
/// speckles of a press picture would not match the reference.
fn constant_sparkle_seed(
    mut seeds: Query<&mut Md3RippleSparkleSeed, Changed<Md3RippleSparkleSeed>>,
) {
    for mut seed in &mut seeds {
        if seed.0.to_bits() != SPARKLE_CONSTANT_SEED.to_bits() {
            seed.0 = SPARKLE_CONSTANT_SEED;
        }
    }
}

/// Gives every focus ring of a `"focus_ring": false` case no width.
fn hide_focus_ring(mut rings: Query<&mut Md3FocusRing, Changed<Md3FocusRing>>) {
    for mut ring in &mut rings {
        if ring.width_dp > 0.0 {
            ring.width_dp = 0.0;
        }
    }
}

/// Entry point: parse, validate, then run the replay app.
fn main() -> AppExit {
    let cli = match parse_cli() {
        Ok(cli) => cli,
        Err(None) => {
            println!(
                "{USAGE}\n\nReplays tools/widget_parity/cases.json and writes <out>/<case>/<shot>.png."
            );
            return AppExit::Success;
        }
        Err(Some(error)) => {
            eprintln!("widget_parity: {error}");
            return AppExit::error();
        }
    };
    let text = match std::fs::read_to_string(&cli.cases_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!(
                "widget_parity: cannot read {}: {error}",
                cli.cases_path.display()
            );
            return AppExit::error();
        }
    };
    let all = match parse_cases(&text) {
        Ok(cases) => cases,
        Err(error) => {
            eprintln!("widget_parity: {}: {error}", cli.cases_path.display());
            return AppExit::error();
        }
    };
    let window_cases = all.clone();
    let selected = match select_cases(all, &cli.case_filter) {
        Ok(cases) => cases,
        Err(error) => {
            eprintln!("widget_parity: {error}");
            return AppExit::error();
        }
    };
    if selected.is_empty() {
        eprintln!("widget_parity: no cases selected");
        return AppExit::error();
    }
    // One app run per design system and appearance (see `build_app`):
    // a run that mixes them re-invokes this binary once per profile
    // behind the same command line, so `lane.sh parity` and CI need
    // no change. `WIDGET_PARITY_PROFILE` marks the child run's.
    let profiles = profiles(&selected);
    let child = std::env::var("WIDGET_PARITY_PROFILE").ok();
    if let Some(name) = &child {
        let Some(&profile) = profiles
            .iter()
            .find(|profile| &profile_name(**profile) == name)
        else {
            eprintln!("widget_parity: no cases selected for profile {name:?}");
            return AppExit::error();
        };
        let cases = selected
            .into_iter()
            .filter(|case| (case.system, case.variant) == profile)
            .collect();
        return build_app(cases, cli.out_dir, &window_cases, profile).run();
    }
    if let [profile] = profiles[..] {
        return build_app(selected, cli.out_dir, &window_cases, profile).run();
    }
    run_per_profile(&cli, &selected, &profiles)
}

/// The profiles of the selected cases, Material and the default
/// appearance first.
fn profiles(cases: &[CaseSpec]) -> Vec<Profile> {
    let mut profiles: Vec<Profile> = Vec::new();
    for case in cases {
        if !profiles.contains(&(case.system, case.variant)) {
            profiles.push((case.system, case.variant));
        }
    }
    profiles.sort_by_key(|&(system, variant)| {
        (
            system != DesignSystem::Material,
            variant != Variant::default(),
            variant,
        )
    });
    profiles
}

/// `<system>/<brightness>/<theme>/<dpr>`.
fn profile_name((system, variant): Profile) -> String {
    format!("{}/{}", system.name(), variant.name())
}

/// Re-invokes this binary once per profile and reports whether every
/// run succeeded.
fn run_per_profile(cli: &Cli, selected: &[CaseSpec], profiles: &[Profile]) -> AppExit {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(error) => {
            eprintln!("widget_parity: cannot locate this binary: {error}");
            return AppExit::error();
        }
    };
    let mut failed = false;
    for &profile in profiles {
        let name = profile_name(profile);
        let mut command = std::process::Command::new(&exe);
        command
            .arg("--cases")
            .arg(&cli.cases_path)
            .arg("--out")
            .arg(&cli.out_dir)
            .env("WIDGET_PARITY_PROFILE", &name);
        for case in selected
            .iter()
            .filter(|case| (case.system, case.variant) == profile)
        {
            command.arg("--case").arg(&case.id);
        }
        match command.status() {
            Ok(status) if status.success() => {}
            Ok(status) => {
                eprintln!("widget_parity: {name} run failed ({status})");
                failed = true;
            }
            Err(error) => {
                eprintln!("widget_parity: cannot run {name} child: {error}");
                failed = true;
            }
        }
    }
    if failed {
        AppExit::error()
    } else {
        AppExit::Success
    }
}

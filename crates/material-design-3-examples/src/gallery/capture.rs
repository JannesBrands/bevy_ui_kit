//! Offscreen capture mode (`--capture-dir <path>`) and window setup.

use super::*;

// ---------------------------------------------------------------------------
// Offscreen capture mode (`--capture-dir <path>`)
// ---------------------------------------------------------------------------

/// Fixed window width of a capture run, in logical pixels.
const CAPTURE_WIDTH: u32 = 1280;

/// Fixed window height of a capture run, in logical pixels.
const CAPTURE_HEIGHT: u32 = 900;

/// Logical width of the interactive window.
///
/// Matches the Flutter gallery's GTK default
/// (`gtk_window_set_default_size(window, 1280, 720)` in the Flutter
/// gallery's GTK runner), which GTK interprets in logical pixels.
///
/// The interactive branch pins `scale_factor_override` to 1.0 (like the
/// capture branch), so Bevy's effective window scale factor is 1.0 at
/// every display scale — the same integer scale GTK3 reports. These
/// numbers therefore stay the logical window size
/// (`physical / scale_factor`) instead of depending on the backend
/// tracking a fractional Wayland scale into a smaller logical window
/// (pinned by the `tests` module at the end of this file).
///
/// The previous unpinned physical 1680x1180 opened a far larger logical
/// window than Flutter's — taller than a 1080p screen at scale 1.0.
pub(super) const INTERACTIVE_WINDOW_WIDTH: u32 = 1280;

/// Logical height of the interactive window (see [`INTERACTIVE_WINDOW_WIDTH`]).
pub(super) const INTERACTIVE_WINDOW_HEIGHT: u32 = 720;

/// Frames a preset renders before its screenshot is requested, so the theme
/// sync, the preview rebuild, and the text layout have all settled.
///
/// Text nodes (placeholders, counters, labels) can take a few more frames than
/// the layout pass, so the margin is generous: a shorter settle time produced
/// captures with missing placeholder text.
const CAPTURE_SETTLE_FRAMES: u32 = 16;

/// Frames granted to the asynchronous screenshot write before advancing.
const CAPTURE_WRITE_FRAMES: u32 = 4;

/// Page content height kept beyond a preset's scroll offset, so clamping to the
/// measured extents never shortens a requested scroll position.
const CAPTURE_SCROLL_SLACK: f32 = 900.0;

/// One screenshot preset: output file name plus the state it is rendered with.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CapturePreset {
    /// File name written into the capture directory.
    file_name: &'static str,
    /// Appearance applied while this preset renders.
    mode: ThemeMode,
    /// Contrast level applied while this preset renders.
    contrast: ContrastLevel,
    /// Preview width preset applied while this preset renders.
    breakpoint: Breakpoint,
    /// Vertical page scroll offset applied while this preset renders.
    scroll_y: f32,
}

/// Ordered presets captured by a `--capture-dir` run.
const CAPTURE_PRESETS: [CapturePreset; 8] = [
    CapturePreset {
        file_name: "bevy_light_desktop.png",
        mode: ThemeMode::Light,
        contrast: ContrastLevel::Standard,
        breakpoint: Breakpoint::Desktop,
        scroll_y: 0.0,
    },
    CapturePreset {
        file_name: "bevy_dark_desktop.png",
        mode: ThemeMode::Dark,
        contrast: ContrastLevel::Standard,
        breakpoint: Breakpoint::Desktop,
        scroll_y: 0.0,
    },
    CapturePreset {
        file_name: "bevy_high_contrast_dark.png",
        mode: ThemeMode::Dark,
        contrast: ContrastLevel::High,
        breakpoint: Breakpoint::Desktop,
        scroll_y: 0.0,
    },
    CapturePreset {
        file_name: "bevy_mobile_420.png",
        mode: ThemeMode::Dark,
        contrast: ContrastLevel::Standard,
        breakpoint: Breakpoint::Mobile,
        scroll_y: 0.0,
    },
    CapturePreset {
        file_name: "bevy_md3_components_light.png",
        mode: ThemeMode::Light,
        contrast: ContrastLevel::Standard,
        breakpoint: Breakpoint::Desktop,
        scroll_y: 620.0,
    },
    CapturePreset {
        file_name: "bevy_md3_components_dark.png",
        mode: ThemeMode::Dark,
        contrast: ContrastLevel::Standard,
        breakpoint: Breakpoint::Desktop,
        scroll_y: 620.0,
    },
    CapturePreset {
        file_name: "bevy_md3_controls_light.png",
        mode: ThemeMode::Light,
        contrast: ContrastLevel::Standard,
        breakpoint: Breakpoint::Desktop,
        scroll_y: 1120.0,
    },
    CapturePreset {
        file_name: "bevy_md3_controls_dark.png",
        mode: ThemeMode::Dark,
        contrast: ContrastLevel::Standard,
        breakpoint: Breakpoint::Desktop,
        scroll_y: 1120.0,
    },
];

/// Output file name for one capture preset under the active family.
///
/// Cupertino preset captures keep the material presets intact by writing
/// `bevy_cupertino_<preset>.png` next to the material `bevy_<preset>.png`
/// files (mirroring the Flutter reference preset names).
fn preset_file_name(preset: &CapturePreset, family: GalleryFamily) -> String {
    if family == GalleryFamily::Cupertino {
        let base = preset
            .file_name
            .strip_prefix("bevy_")
            .unwrap_or(preset.file_name);
        format!("bevy_cupertino_{base}")
    } else {
        preset.file_name.to_string()
    }
}

/// Phase of a single capture preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptureStage {
    /// Applying the preset and waiting for the layout to settle.
    Settle,
    /// Screenshot requested, waiting for the asynchronous write to finish.
    AwaitSave,
}

/// Drives the non-interactive `--capture-dir` preset sequence.
#[derive(Resource, Debug)]
pub(super) struct CaptureSession {
    /// Directory the preset PNGs are written to.
    output_dir: PathBuf,
    /// Index of the preset currently being captured in [`CAPTURE_PRESETS`].
    preset_index: usize,
    /// Current phase of the active preset.
    stage: CaptureStage,
    /// Frames spent in the current phase.
    frames: u32,
}

impl CaptureSession {
    /// Starts at the first preset and writes into `output_dir`.
    pub(super) const fn new(output_dir: PathBuf) -> Self {
        Self {
            output_dir,
            preset_index: 0,
            stage: CaptureStage::Settle,
            frames: 0,
        }
    }
}

/// Reads `--capture-dir <path>` (or `--capture-dir=<path>`) from the process
/// arguments, if present.
pub(super) fn capture_dir_from_args() -> Option<PathBuf> {
    arg_value("--capture-dir")
}

/// Design-system family passed via `--family <base|material|cupertino>`
/// (case-insensitive), defaulting to the full Material page.
pub(super) fn family_from_args() -> GalleryFamily {
    arg_value("--family")
        .and_then(|value| GalleryFamily::from_cli(&value.to_string_lossy()))
        .unwrap_or_default()
}

/// Section title passed via `--section <title>`: only that component section
/// is shown (used for per-section parity captures against the Flutter gallery).
fn section_filter_cli() -> Option<String> {
    static FILTER: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    FILTER
        .get_or_init(|| arg_value("--section").map(|p| p.to_string_lossy().into_owned()))
        .clone()
}

/// Per-scenario section-filter override for the parity interaction driver.
///
/// The outer `None` means "no override, consult the `--section` CLI value";
/// `Some(inner)` pins the filter to `inner` (`None` inner = explicitly show
/// every section) until the driver replaces it. The interactive gallery and
/// the capture mode never set an override, so their behaviour is unchanged.
static SECTION_FILTER_OVERRIDE: std::sync::Mutex<Option<Option<String>>> =
    std::sync::Mutex::new(None);

/// Pins the section filter used by subsequent preview spawns (driver only).
pub fn set_section_filter_override(filter: Option<String>) {
    if let Ok(mut guard) = SECTION_FILTER_OVERRIDE.lock() {
        *guard = Some(filter);
    }
}

/// Effective section filter: the driver override when set, else `--section`.
pub(super) fn section_filter() -> Option<String> {
    if let Ok(guard) = SECTION_FILTER_OVERRIDE.lock()
        && guard.is_some()
    {
        return guard.clone().unwrap();
    }
    section_filter_cli()
}

/// Vertical page scroll offset passed via `--scroll <px>`: overrides the preset
/// offset so a tall section can be captured in several windows.
fn section_scroll() -> Option<f32> {
    static SCROLL: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *SCROLL.get_or_init(|| {
        arg_value("--scroll").and_then(|value| value.to_string_lossy().parse::<f32>().ok())
    })
}

/// Reads `--name <value>` or `--name=<value>` from the process arguments.
fn arg_value(name: &str) -> Option<PathBuf> {
    let prefix = format!("{name}=");
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if let Some(path) = arg.strip_prefix(prefix.as_str()) {
            return Some(PathBuf::from(path));
        }
        if arg == name {
            return args.next().map(PathBuf::from);
        }
    }
    None
}

/// Applies each preset, waits for layout and theme sync, requests a screenshot,
/// and exits successfully after the final write.
pub(super) fn run_capture_session(
    mut session: ResMut<CaptureSession>,
    mut theme: ResMut<Md3Theme>,
    mut layout: ResMut<GalleryLayout>,
    mut scrollers: Query<(&mut ScrollViewState, &mut ScrollPosition), With<PageScroller>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    windows: Query<&Window>,
) {
    if session.frames == 5
        && let Ok(w) = windows.single()
    {
        info!(
            "capture window logical {}x{} physical {}x{} scale {}",
            w.width(),
            w.height(),
            w.physical_width(),
            w.physical_height(),
            w.scale_factor()
        );
    }
    let limit = if section_filter().is_some() {
        1
    } else {
        CAPTURE_PRESETS.len()
    };
    let Some(preset) = CAPTURE_PRESETS
        .get(session.preset_index)
        .copied()
        .filter(|_| session.preset_index < limit)
    else {
        exit.write(AppExit::Success);
        return;
    };
    let file_name = preset_file_name(&preset, family_from_args());

    match session.stage {
        CaptureStage::Settle => {
            if session.frames == 0 {
                theme.mode = preset.mode;
                theme.contrast = preset.contrast;
                // Stable output: no spinning orb and springs snap in place.
                theme.reduced_motion = true;
                layout.breakpoint = preset.breakpoint;
            }
            // Every settle frame reapplies the offset: the extents are measured
            // asynchronously, so the requested offset must survive re-clamping
            // until the screenshot is requested.
            let scroll_y = section_scroll().unwrap_or(preset.scroll_y);
            apply_preset_scroll(scroll_y, section_filter().is_none(), &mut scrollers);
            session.frames += 1;
            if session.frames >= CAPTURE_SETTLE_FRAMES {
                let path = session.output_dir.join(&file_name);
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path));
                session.stage = CaptureStage::AwaitSave;
                session.frames = 0;
            }
        }
        CaptureStage::AwaitSave => {
            session.frames += 1;
            // Section captures exit right after the single preset, so wait
            // for the asynchronous PNG write instead of a fixed frame count.
            let written = section_filter().is_none()
                || session.output_dir.join(&file_name).exists()
                || session.frames >= 600;
            if session.frames >= CAPTURE_WRITE_FRAMES && written {
                session.preset_index += 1;
                session.stage = CaptureStage::Settle;
                session.frames = 0;
                if session.preset_index >= limit {
                    exit.write(AppExit::Success);
                }
            }
        }
    }
}

/// Logs the interactive window geometry once the initial scale-factor and
/// resize events have been applied (frame 5, mirroring the capture branch's
/// diagnostic line in [`run_capture_session`]), so a logical-size
/// discrepancy against the Flutter gallery can be read from the startup log.
pub(super) fn log_interactive_window_geometry(
    mut frame: Local<u32>,
    mut logged: Local<bool>,
    windows: Query<&Window>,
) {
    *frame += 1;
    if *logged || *frame < 5 {
        return;
    }
    if let Ok(w) = windows.single() {
        *logged = true;
        info!(
            "interactive window logical {}x{} physical {}x{} scale {} base_scale {} override {:?}",
            w.width(),
            w.height(),
            w.physical_width(),
            w.physical_height(),
            w.scale_factor(),
            w.resolution.base_scale_factor(),
            w.resolution.scale_factor_override()
        );
    }
}

/// Scrolls the page to `scroll_y`, growing the content extent when the measured
/// layout is not tall enough yet.
///
/// `grow_extent` is only used by the full-page presets: section captures must
/// clamp at the real content end so their windows line up with the Flutter
/// gallery's scroll view.
fn apply_preset_scroll(
    scroll_y: f32,
    grow_extent: bool,
    scrollers: &mut Query<(&mut ScrollViewState, &mut ScrollPosition), With<PageScroller>>,
) {
    let target_y = scroll_y.max(0.0);
    let required_extent = target_y + CAPTURE_SCROLL_SLACK;
    for (mut state, mut position) in scrollers.iter_mut() {
        if grow_extent && state.content_extent.y < required_extent {
            state.content_extent.y = required_extent;
        }
        state.offset.y = target_y;
        position.0 = state.offset;
    }
}

/// Builds the primary window for a gallery run: a fixed, scale-pinned
/// 1280x900 window for capture runs, or the interactive 1280x720 window
/// (see [`INTERACTIVE_WINDOW_WIDTH`]).
pub(super) fn gallery_window(capture: bool) -> Window {
    if capture {
        Window {
            title: "Material Design 3 + Base Widgets — Gallery".to_owned(),
            // Pin the scale factor so the freshly captured PNG is exactly
            // 1280 x 900 pixels regardless of the desktop's DPI setting.
            resolution: bevy::window::WindowResolution::new(CAPTURE_WIDTH, CAPTURE_HEIGHT)
                .with_scale_factor_override(1.0),
            resizable: false,
            ..default()
        }
    } else {
        Window {
            title: "Material Design 3 + Base Widgets — Gallery".to_owned(),
            // Pin the scale factor to 1.0 (the GTK integer scale), like the
            // capture branch, so the logical window stays 1280x720 at any
            // display scale instead of shrinking when the Wayland backend
            // reports a fractional scale (see INTERACTIVE_WINDOW_WIDTH).
            resolution: bevy::window::WindowResolution::new(
                INTERACTIVE_WINDOW_WIDTH,
                INTERACTIVE_WINDOW_HEIGHT,
            )
            .with_scale_factor_override(1.0),
            present_mode: bevy::window::PresentMode::AutoNoVsync,
            ..default()
        }
    }
}

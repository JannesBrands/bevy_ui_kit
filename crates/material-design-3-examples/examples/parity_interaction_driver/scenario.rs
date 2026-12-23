//! Scenario CLI options and JSON scenario parsing.
//!
//! Scenario files are JSON documents: either a single scenario object, a
//! `{ "suite": "...", "scenarios": [ ... ] }` object, or an array of
//! scenario objects.
//!
//! Each scenario carries an `id`/`widget`/`name`, a `category`/`section`,
//! optional `family`, `section_title`, `breakpoint_px`, `scroll_y`,
//! `reduced_motion`, a scenario-level `target`, and a `phases` (or
//! `steps`/`interactions`/`sequence`) array.
//!
//! Each phase carries an `action` (click, hover, drag, wheel, key_press,
//! wait, ...), an optional `target` (`{"key": "cupertino.button"}`,
//! `{"text": "..."}`, coordinates, ...), timing fields (`step_ms`,
//! `duration_ms`, `hold_ms`, `delay_ms`, `settle_ms`), and capture flags.
//!
//! See `examples/parity_driver/scenarios/sample.json` for a minimal example.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use material_design_3_examples::gallery::{GalleryFamily, workspace_root};

/// Fixed viewport used by every shipped interaction scenario.
pub(crate) const DRIVER_WIDTH: f32 = 1280.0;
/// Fixed viewport height used by every shipped interaction scenario.
pub(crate) const DRIVER_HEIGHT: f32 = 900.0;

/// Number of settle frames granted before the first phase of a scenario.
pub(crate) const RESET_SETTLE_SECS: f32 = 0.55;
// -----------------------------------------------------------------------
// CLI and scenario model
// -----------------------------------------------------------------------

/// Command-line options for the interaction driver.
#[derive(Debug, Clone)]
pub(crate) struct DriverOptions {
    pub(crate) scenarios_dir: PathBuf,
    pub(crate) out_dir: PathBuf,
    pub(crate) categories: Vec<String>,
    pub(crate) widgets: Vec<String>,
    /// Design-system family rendered by the replay gallery.
    pub(crate) family: GalleryFamily,
    /// Whether `--family` was passed explicitly. An explicit flag wins
    /// over the suite-derived family for scenarios without a `family`
    /// field; the built-in default (Material) does not.
    pub(crate) family_explicit: bool,
    /// Whether `--strict-scenarios` was passed. Scenario load errors fail
    /// the driver by default (see [`load_scenarios`]); the flag is accepted
    /// for symmetry/future leniency and currently selects the same strict
    /// behaviour explicitly.
    pub(crate) strict_scenarios: bool,
}

impl DriverOptions {
    /// Parses the driver options from the process arguments.
    ///
    /// Returns an empty error string for `--help`, and an error message
    /// for an unknown flag or a flag without a value.
    pub(crate) fn parse() -> Result<Self, String> {
        let repo_root = workspace_root();
        let mut options = Self {
            scenarios_dir: Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("examples/parity_driver/scenarios"),
            out_dir: repo_root.join("logs/parity/interaction/bevy"),
            categories: Vec::new(),
            widgets: Vec::new(),
            family: GalleryFamily::default(),
            family_explicit: false,
            strict_scenarios: false,
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let (name, inline) = match arg.split_once('=') {
                Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
                None => (arg.clone(), None),
            };
            let mut value = || -> Result<String, String> {
                inline
                    .clone()
                    .or_else(|| args.next())
                    .ok_or_else(|| format!("{name} needs a value"))
            };
            match name.as_str() {
                "--scenarios-dir" | "--scenario-dir" => {
                    options.scenarios_dir = PathBuf::from(value()?);
                }
                "--out-dir" | "--out" => options.out_dir = PathBuf::from(value()?),
                "--category" | "--categories" => {
                    options
                        .categories
                        .extend(split_filters(&value()?).into_iter());
                }
                "--widget" | "--scenario" | "--widgets" => {
                    options.widgets.extend(split_filters(&value()?).into_iter());
                }
                "--family" => {
                    let raw = value()?;
                    options.family = GalleryFamily::from_cli(&raw).ok_or_else(|| {
                        format!("unknown family {raw}; expected base, material or cupertino")
                    })?;
                    options.family_explicit = true;
                }
                "--strict-scenarios" => {
                    options.strict_scenarios = true;
                }
                "--help" | "-h" => {
                    return Err(String::new());
                }
                other => {
                    return Err(format!(
                        "unknown argument {other}; expected \
                         --scenarios-dir, --out-dir, --category, --widget, --family \
                         or --strict-scenarios"
                    ));
                }
            }
        }
        Ok(options)
    }
}

/// Splits a comma-separated filter list into trimmed lower-case entries.
fn split_filters(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| part.to_lowercase())
        .collect()
}

/// One parsed scenario, ready to replay.
#[derive(Debug, Clone)]
pub(crate) struct ScenarioPlan {
    pub(crate) id: String,
    pub(crate) slug: String,
    pub(crate) category: String,
    /// Raw gallery section title (`section_title`, else `section`, else
    /// `None`); surfaced as `section` in `snapshot.json`.
    pub(crate) section: Option<String>,
    pub(crate) suite: String,
    pub(crate) path: PathBuf,
    /// Design-system family for this scenario (JSON `family` field, else
    /// an explicit `--family` flag, else the suite mapping), mirroring
    /// the Flutter driver's per-scenario `initialFamily`.
    pub(crate) family: GalleryFamily,
    /// Gallery section filter for this scenario (Flutter
    /// `_sectionFilterFor` mapping), applied while the preview spawns.
    pub(crate) section_filter: Option<String>,
    /// Exact preview-width override in logical pixels (`breakpoint_px`
    /// scenario key, else 620 for the Cupertino suite like the Flutter
    /// driver). `None` keeps the breakpoint preset width.
    pub(crate) breakpoint_px: Option<f32>,
    /// Synchronized viewport scroll offset: logical pixels from the top of
    /// the filtered section content. `0.0` keeps the legacy behaviour.
    pub(crate) scroll_y: f32,
    /// Effective reduced-motion preference: the suite default overridden
    /// per scenario, mirroring the Flutter driver (`reduced_motion`
    /// scenario key, then suite key, then `true`). The two timed
    /// mid-animation scenarios set this to `false` so the capture lands
    /// mid-slide instead of at the settled end state.
    pub(crate) reduced_motion: bool,
    pub(crate) reveal: Option<Value>,
    pub(crate) target: Option<Value>,
    pub(crate) phases: Vec<PhasePlan>,
}

/// One parsed phase of a scenario.
#[derive(Debug, Clone)]
pub(crate) struct PhasePlan {
    pub(crate) id: String,
    pub(crate) slug: String,
    pub(crate) action: Action,
    pub(crate) target: Option<Value>,
    pub(crate) to: Option<Value>,
    pub(crate) move_by: Option<Value>,
    pub(crate) start: Option<Value>,
    pub(crate) steps: usize,
    pub(crate) step_ms: f32,
    pub(crate) duration_ms: f32,
    pub(crate) hold_ms: f32,
    pub(crate) delay_ms: f32,
    pub(crate) settle_ms: f32,
    pub(crate) capture: bool,
    /// Tri-state, mirroring the Flutter driver's per-action reads:
    /// `None` when the scenario omits the key. Click captures the
    /// pressed frame only on `Some(true)`; long-press captures the held
    /// frame unless `Some(false)`.
    pub(crate) capture_before_release: Option<bool>,
    /// `timed: true` phases capture a mid-animation frame: the exact
    /// `settle_ms` is honoured with no 350 ms floor and no extra waits.
    pub(crate) timed: bool,
    /// Number of individual wheel events to emit (Flutter loops
    /// `notches` × `PointerScrollEvent`); defaults to 1.
    pub(crate) notches: usize,
    pub(crate) delta: f32,
    /// Text typed by a `key_press` phase, one entry per simulated key.
    pub(crate) keys: Vec<String>,
    /// Fractional anchor inside the target rect (`phase['anchor']`),
    /// mirroring the Flutter driver's `_phasePoint` fractions.
    pub(crate) anchor: Option<Value>,
    /// Callback names declared by the phase's `expect` entries
    /// (`expect[].callback`), retained so the snapshot collector can
    /// filter the phase's recorded callbacks to the declared contract.
    pub(crate) expect_callbacks: Vec<String>,
    /// Whether the phase declares any `expect` entries at all. The
    /// Flutter snapshot derives its callbacks from expectations, so a
    /// phase with expects but no callback entries snapshots to an empty
    /// callback list on that side; the Bevy collector mirrors that.
    pub(crate) has_expects: bool,
}

/// Interaction action performed by a phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Idle,
    Hover,
    Move,
    MoveAway,
    Press,
    Release,
    Click,
    DoubleClick,
    LongPress,
    Drag,
    Wheel,
    KeyPress,
    Wait,
    Capture,
    None,
}

/// Maps a phase action name to an [`Action`].
///
/// Names are normalised first, so aliases like `tap`, `long_press` or
/// `press_and_move` all resolve; an unrecognised name falls back to
/// substring matching and finally [`Action::None`].
fn action_from_name(name: &str) -> Action {
    let key = normalise_name(name);
    match key.as_str() {
        "idle" | "reset" => Action::Idle,
        "hover" | "enter" => Action::Hover,
        "move" | "mousemove" | "pointer_move" => Action::Move,
        "move_away" | "leave" | "exit" => Action::MoveAway,
        "press" | "pressed" | "pressdown" | "press_down" | "down" | "mousedown" => Action::Press,
        "release" | "released" | "up" | "mouseup" => Action::Release,
        "click" | "tap" => Action::Click,
        "doubleclick" | "double_click" | "doubletap" | "double_tap" => Action::DoubleClick,
        "longpress" | "long_press" | "hold" => Action::LongPress,
        "drag" | "press_and_move" | "swipe" => Action::Drag,
        "wheel" | "scroll" | "wheel_scroll" | "scroll_wheel" => Action::Wheel,
        "key_press" | "keypress" | "keys" | "type" | "type_text" => Action::KeyPress,
        "wait" | "sleep" | "delay" => Action::Wait,
        "capture" | "screenshot" => Action::Capture,
        "none" => Action::None,
        _ => {
            if key.contains("long") && key.contains("press") {
                Action::LongPress
            } else if key.contains("double") && (key.contains("click") || key.contains("tap")) {
                Action::DoubleClick
            } else if key.contains("release") {
                Action::Release
            } else if key.contains("drag") {
                Action::Drag
            } else if key.contains("hover") {
                Action::Hover
            } else if key.contains("wheel") || key.contains("scroll") {
                Action::Wheel
            } else if key.contains("key") && key.contains("press") {
                Action::KeyPress
            } else if key.contains("idle") {
                Action::Idle
            } else if key.contains("capture") {
                Action::Capture
            } else {
                Action::None
            }
        }
    }
}

/// Like [`action_from_name`], but `None` for an unrecognised name (the
/// explicit `"none"` action still maps to `Some(Action::None)`), so the
/// loader can record an error entry instead of silently idling.
fn action_from_name_opt(name: &str) -> Option<Action> {
    match action_from_name(name) {
        Action::None if normalise_name(name) != "none" => None,
        action => Some(action),
    }
}

/// Lower-cases a name and collapses runs of non-alphanumeric characters
/// into single underscores.
fn normalise_name(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    let mut last_separator = true;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            result.push(ch.to_ascii_lowercase());
            last_separator = false;
        } else if !last_separator {
            result.push('_');
            last_separator = true;
        }
    }
    result.trim_matches('_').to_owned()
}

/// Mirrors the Flutter driver's slug helper, so frame names line up.
pub(crate) fn slug(value: &str) -> String {
    let normalised = normalise_name(value);
    if normalised.is_empty() {
        "scenario".to_owned()
    } else {
        normalised
    }
}

/// Converts a JSON timing value to seconds.
///
/// Numbers are milliseconds; strings may carry an `ms` or `s` suffix.
/// Missing or unparsable values use `default_ms`.
fn seconds_from_ms(value: Option<&Value>, default_ms: f32) -> f32 {
    let Some(value) = value else {
        return default_ms / 1000.0;
    };
    if let Some(number) = value.as_f64() {
        return (number.max(0.0) as f32) / 1000.0;
    }
    if let Some(text) = value.as_str() {
        let text = text.trim().to_lowercase();
        if let Some(number) = first_number(&text) {
            return if text.ends_with("ms") || !text.ends_with('s') {
                number.max(0.0) / 1000.0
            } else {
                number.max(0.0)
            };
        }
    }
    default_ms / 1000.0
}

/// Parses the first number found in `text`.
fn first_number(text: &str) -> Option<f32> {
    let mut start = None;
    for (index, ch) in text.char_indices() {
        let is_number_char = ch.is_ascii_digit() || ch == '-' || ch == '+' || ch == '.';
        if start.is_none() && is_number_char {
            start = Some(index);
        } else if !is_number_char
            && let Some(start_index) = start.take()
            && let Ok(value) = text[start_index..index].parse::<f32>()
        {
            return Some(value);
        }
    }
    start.and_then(|start_index| text[start_index..].parse::<f32>().ok())
}

/// Reads a JSON value as `f32`, falling back to `default`.
pub(crate) fn value_f32(value: Option<&Value>, default: f32) -> f32 {
    value
        .and_then(|value| {
            value
                .as_f64()
                .map(|number| number as f32)
                .or_else(|| value.as_str().and_then(first_number))
        })
        .unwrap_or(default)
}

/// Reads a JSON value as `usize`, falling back to `default`.
pub(crate) fn value_usize(value: Option<&Value>, default: usize) -> usize {
    value
        .and_then(|value| {
            value
                .as_u64()
                .map(|number| number as usize)
                .or_else(|| value.as_str().and_then(|text| text.parse::<usize>().ok()))
        })
        .unwrap_or(default)
}

/// Reads a JSON boolean, falling back to `default`.
pub(crate) fn value_bool(value: Option<&Value>, default: bool) -> bool {
    value.and_then(Value::as_bool).unwrap_or(default)
}

/// Gallery section filter for one scenario, mirroring the Flutter
/// driver's `_sectionFilterFor`: the primitive catalog is only mounted
/// without a filter, the Actions/Containment suites collapse onto their
/// single Bevy section, and every other suite filters by its exact
/// section title.
fn section_filter_for(suite: &str, section: Option<String>) -> Option<String> {
    if suite == "base_primitives" {
        return None;
    }
    let section = section?;
    if section.is_empty() {
        return None;
    }
    match suite {
        "actions" => Some("Actions".to_owned()),
        "containment" => Some("Containment".to_owned()),
        _ => Some(section),
    }
}

/// Design-system family for one scenario: the JSON `family` field wins,
/// then an explicit `--family` flag, then the suite mapping (Cupertino
/// suite → Cupertino, everything else → Material). The Flutter driver
/// likewise mounts Material for every non-Cupertino suite, including
/// `base_primitives` (whose scenarios target the catalog that the
/// Material page also hosts), so no suite maps to Base here.
fn scenario_family(
    options: &DriverOptions,
    suite: &str,
    object: &serde_json::Map<String, Value>,
) -> GalleryFamily {
    if let Some(family) = object
        .get("family")
        .and_then(Value::as_str)
        .and_then(GalleryFamily::from_cli)
    {
        return family;
    }
    if options.family_explicit {
        return options.family;
    }
    if suite == "cupertino" {
        GalleryFamily::Cupertino
    } else {
        GalleryFamily::Material
    }
}

/// Outcome of [`load_scenarios`]: the scenarios that loaded plus one
/// human-readable message per entry that failed to load (unreadable or
/// unparsable file, non-object scenario/phase entry, unknown action,
/// unknown JSON `family`, or a scenario with no usable phases). The
/// driver fails (non-zero exit) whenever `errors` is non-empty, so a
/// typo'd scenario can never silently shrink the run.
#[derive(Debug, Default)]
pub(crate) struct LoadedScenarios {
    pub(crate) scenarios: Vec<ScenarioPlan>,
    pub(crate) errors: Vec<String>,
}

/// Loads and parses every scenario file in the configured directory.
///
/// Returns the scenarios that survived the category/widget filters plus
/// one error message per skipped entry (see [`LoadedScenarios`]).
pub(crate) fn load_scenarios(options: &DriverOptions) -> LoadedScenarios {
    let mut errors: Vec<String> = Vec::new();
    let mut files: Vec<PathBuf> = match fs::read_dir(&options.scenarios_dir) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
                    && path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| !name.starts_with('_'))
            })
            .collect(),
        Err(error) => {
            errors.push(format!(
                "cannot read scenario directory {}: {error}",
                options.scenarios_dir.display()
            ));
            return LoadedScenarios {
                scenarios: Vec::new(),
                errors,
            };
        }
    };
    files.sort();

    let mut scenarios = Vec::new();
    for file in files {
        let text = match fs::read_to_string(&file) {
            Ok(text) => text,
            Err(error) => {
                errors.push(format!("cannot read {}: {error}", file.display()));
                continue;
            }
        };
        let root: Value = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(error) => {
                errors.push(format!("cannot parse {}: {error}", file.display()));
                continue;
            }
        };
        let suite = root
            .get("suite")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| {
                file.file_stem()
                    .and_then(|stem| stem.to_str())
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "uncategorized".to_owned());
        // Suite-level reduced-motion default (Flutter: scenario key,
        // then suite key, then `true`).
        let suite_reduced_motion = value_bool(root.get("reduced_motion"), true);
        let entries: Vec<&Value> =
            if let Some(list) = root.get("scenarios").and_then(Value::as_array) {
                list.iter().collect()
            } else if let Some(list) = root.as_array() {
                list.iter().collect()
            } else {
                vec![&root]
            };
        for (index, entry) in entries.into_iter().enumerate() {
            let Some(object) = entry.as_object() else {
                errors.push(format!(
                    "{}: scenario entry {} is not an object, skipped",
                    file.display(),
                    index + 1
                ));
                continue;
            };
            let id = object
                .get("id")
                .or_else(|| object.get("widget"))
                .or_else(|| object.get("name"))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    if index == 0 {
                        file.file_stem()
                            .and_then(|stem| stem.to_str())
                            .unwrap_or("scenario")
                            .to_owned()
                    } else {
                        format!(
                            "{}_{}",
                            file.file_stem()
                                .and_then(|stem| stem.to_str())
                                .unwrap_or("scenario"),
                            index + 1
                        )
                    }
                });
            let category = object
                .get("category")
                .or_else(|| object.get("section"))
                .or_else(|| object.get("group"))
                .or_else(|| object.get("area"))
                .or_else(|| object.get("kind"))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| suite.clone());
            if !matches_filters(&id, &options.widgets)
                || !category_matches(&category, &suite, &options.categories)
            {
                continue;
            }
            let reveal = object
                .get("setup")
                .and_then(|setup| setup.get("reveal"))
                .cloned();
            // `scroll_y` is shared with the Flutter driver. Missing values
            // default to 0 so older scenario files keep replaying from the
            // top of the page.
            let scroll_y = value_f32(object.get("scroll_y"), 0.0).max(0.0);
            // An explicitly-set JSON `family` must be a recognised name
            // (mirrors the CLI `--family` error); silently falling through
            // to the suite mapping would mask a typo'd scenario.
            if let Some(raw_family) = object.get("family")
                && raw_family
                    .as_str()
                    .and_then(GalleryFamily::from_cli)
                    .is_none()
            {
                errors.push(format!(
                    "{}: scenario {id:?} has unknown family {raw_family}; \
                     expected base, material or cupertino, skipped",
                    file.display()
                ));
                continue;
            }
            let family = scenario_family(options, &suite, object);
            let section_filter = section_filter_for(
                &suite,
                object
                    .get("section_title")
                    .or_else(|| object.get("section"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            );
            let breakpoint_px = object
                .get("breakpoint_px")
                .and_then(Value::as_f64)
                .map(|value| value as f32)
                .or_else(|| (suite == "cupertino").then_some(620.0));
            let reduced_motion = value_bool(object.get("reduced_motion"), suite_reduced_motion);
            let target = object
                .get("target")
                .or_else(|| object.get("point"))
                .or_else(|| object.get("position"))
                .cloned()
                .or_else(|| {
                    object
                        .get("interaction")
                        .and_then(|interaction| {
                            interaction
                                .get("target")
                                .or_else(|| interaction.get("point"))
                                .or_else(|| interaction.get("position"))
                        })
                        .cloned()
                });
            let phase_values: Vec<&Value> = object
                .get("phases")
                .or_else(|| object.get("steps"))
                .or_else(|| object.get("interactions"))
                .or_else(|| object.get("sequence"))
                .and_then(Value::as_array)
                .map(|list| list.iter().collect())
                .unwrap_or_default();
            let mut phases = Vec::new();
            let mut phase_error = false;
            for (phase_index, phase_value) in phase_values.into_iter().enumerate() {
                let Some(phase_object) = phase_value.as_object() else {
                    errors.push(format!(
                        "{}: scenario {id:?} phase {} is not an object, skipped",
                        file.display(),
                        phase_index + 1
                    ));
                    phase_error = true;
                    continue;
                };
                let phase_id = phase_object
                    .get("id")
                    .or_else(|| phase_object.get("name"))
                    .or_else(|| phase_object.get("phase"))
                    .or_else(|| phase_object.get("label"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("phase_{}", phase_index + 1));
                let action_name = phase_object
                    .get("action")
                    .or_else(|| phase_object.get("event"))
                    .or_else(|| phase_object.get("type"))
                    .and_then(Value::as_str)
                    .unwrap_or(&phase_id);
                let Some(action) =
                    action_from_name_opt(action_name).or_else(|| action_from_name_opt(&phase_id))
                else {
                    errors.push(format!(
                        "{}: scenario {id:?} phase {phase_id:?} has unknown \
                         action {action_name:?}, skipped",
                        file.display()
                    ));
                    phase_error = true;
                    continue;
                };
                let phase_target = phase_object
                    .get("target")
                    .or_else(|| phase_object.get("point"))
                    .or_else(|| phase_object.get("position"))
                    .or_else(|| {
                        phase_object.get("gesture").and_then(|gesture| {
                            gesture
                                .get("target")
                                .or_else(|| gesture.get("point"))
                                .or_else(|| gesture.get("position"))
                        })
                    })
                    .cloned();
                let get_phase = |key: &str| -> Option<Value> {
                    phase_object.get(key).cloned().or_else(|| {
                        phase_object
                            .get("gesture")
                            .and_then(|gesture| gesture.get(key))
                            .cloned()
                    })
                };
                let steps = value_usize(
                    get_phase("steps")
                        .as_ref()
                        .or_else(|| phase_object.get("step_count")),
                    0,
                );
                let step_value =
                    get_phase("step_ms").or_else(|| phase_object.get("step_delay_ms").cloned());
                let step_ms = seconds_from_ms(step_value.as_ref(), 0.0);
                let duration_value = get_phase("duration_ms").or_else(|| get_phase("duration"));
                let duration_ms = seconds_from_ms(duration_value.as_ref(), 0.0);
                let hold_value = get_phase("hold_ms").or_else(|| get_phase("hold"));
                let hold_ms = seconds_from_ms(hold_value.as_ref(), 0.0);
                let delay_value = get_phase("delay_ms")
                    .or_else(|| get_phase("delay"))
                    .or_else(|| get_phase("press_ms"));
                let delay_ms = seconds_from_ms(delay_value.as_ref(), 0.0);
                let settle_value = get_phase("settle_ms").or_else(|| get_phase("settle"));
                let settle_ms = seconds_from_ms(settle_value.as_ref(), 0.0);
                let capture = value_bool(
                    phase_object
                        .get("capture")
                        .or_else(|| phase_object.get("screenshot")),
                    true,
                );
                let capture_before_release =
                    get_phase("capture_before_release").and_then(|value| value.as_bool());
                let timed = value_bool(get_phase("timed").as_ref(), false);
                let notches = value_usize(
                    get_phase("notches")
                        .as_ref()
                        .or_else(|| phase_object.get("wheel_notches")),
                    1,
                )
                .max(1);
                let delta = wheel_delta(phase_object);
                let keys = phase_object
                    .get("keys")
                    .and_then(Value::as_array)
                    .map(|list| {
                        list.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let expect_entries = get_phase("expect")
                    .and_then(|value| value.as_array().cloned())
                    .unwrap_or_default();
                let has_expects = !expect_entries.is_empty();
                let expect_callbacks = expect_entries
                    .iter()
                    .filter_map(|entry| {
                        entry
                            .get("callback")
                            .or_else(|| entry.get("event"))
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    })
                    .collect();
                phases.push(PhasePlan {
                    slug: slug(&phase_id),
                    id: phase_id,
                    action,
                    target: phase_target,
                    anchor: get_phase("anchor"),
                    to: get_phase("to")
                        .or_else(|| get_phase("end"))
                        .or_else(|| get_phase("drag_to"))
                        .or_else(|| get_phase("destination")),
                    move_by: get_phase("move_by").or_else(|| get_phase("moveBy")),
                    start: get_phase("start"),
                    steps,
                    step_ms,
                    duration_ms,
                    hold_ms,
                    delay_ms,
                    settle_ms,
                    capture,
                    capture_before_release,
                    timed,
                    notches,
                    delta,
                    keys,
                    expect_callbacks,
                    has_expects,
                });
            }
            if phases.is_empty() {
                if !phase_error {
                    errors.push(format!(
                        "{}: scenario {id:?} has no phases, skipped",
                        file.display()
                    ));
                }
                continue;
            }
            let section = object
                .get("section_title")
                .or_else(|| object.get("section"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            scenarios.push(ScenarioPlan {
                slug: slug(&id),
                id,
                category,
                section,
                suite: suite.clone(),
                path: file.clone(),
                family,
                section_filter,
                breakpoint_px,
                scroll_y,
                reduced_motion,
                reveal,
                target,
                phases,
            });
        }
    }
    LoadedScenarios { scenarios, errors }
}

/// Whether `value` matches any filter, case-insensitively.
///
/// An empty filter list matches everything.
fn matches_filters(value: &str, filters: &[String]) -> bool {
    if filters.is_empty() {
        return true;
    }
    let value = value.to_lowercase();
    filters
        .iter()
        .any(|filter| value == *filter || value.contains(filter))
}

/// Whether a scenario category passes the category filters.
///
/// The suite name also counts as a match, and an empty filter list
/// accepts everything.
fn category_matches(category: &str, suite: &str, filters: &[String]) -> bool {
    filters.is_empty() || matches_filters(category, filters) || matches_filters(suite, filters)
}

/// Reads a wheel phase's scroll delta in logical pixels.
///
/// Accepts a number, a `[x, y]` pair, an object with `y`/`dy`/`delta`/
/// `amount`/`ticks`, or a numeric string; a line/notch unit is scaled to
/// the 53 px notch the Flutter driver sends.
fn wheel_delta(phase: &serde_json::Map<String, Value>) -> f32 {
    let Some(value) = phase
        .get("delta")
        .or_else(|| phase.get("scroll_delta"))
        .or_else(|| phase.get("wheel_delta"))
        .or_else(|| phase.get("ticks"))
    else {
        return 0.0;
    };
    if let Some(number) = value.as_f64() {
        return number as f32;
    }
    if let Some(list) = value.as_array()
        && let Some(y) = list.get(1).and_then(Value::as_f64)
    {
        return y as f32;
    }
    if let Some(object) = value.as_object() {
        let amount = object
            .get("y")
            .or_else(|| object.get("dy"))
            .or_else(|| object.get("delta"))
            .or_else(|| object.get("amount"))
            .or_else(|| object.get("ticks"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as f32;
        let unit = object
            .get("unit")
            .or_else(|| object.get("space"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        // Scenario wheel deltas are logical pixels, exactly like the
        // Flutter driver's `PointerScrollEvent` scrollDelta (positive =
        // down). Only an explicit line/notch unit scales up to the
        // 53 px notch the Flutter driver sends by default.
        return if matches!(unit.as_str(), "line" | "lines" | "notch" | "notches") {
            amount * 53.0
        } else {
            amount
        };
    }
    value.as_str().and_then(first_number).unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::{Action, action_from_name, seconds_from_ms, slug};
    use serde_json::json;

    #[test]
    fn slug_normalises_names_like_flutter() {
        assert_eq!(
            slug("Cupertino Button (Primary)!"),
            "cupertino_button_primary"
        );
        assert_eq!(slug("hover"), "hover");
        assert_eq!(slug("  --Already_Slug--  "), "already_slug");
        assert_eq!(slug(""), "scenario");
        assert_eq!(slug("!!!"), "scenario");
    }

    #[test]
    fn seconds_from_ms_parses_numbers_and_unit_strings() {
        assert_eq!(seconds_from_ms(Some(&json!(250)), 0.0), 0.25);
        assert_eq!(seconds_from_ms(Some(&json!("250ms")), 0.0), 0.25);
        assert_eq!(seconds_from_ms(Some(&json!("2s")), 0.0), 2.0);
        assert_eq!(seconds_from_ms(Some(&json!(-5)), 100.0), 0.0);
        assert_eq!(seconds_from_ms(None, 100.0), 0.1);
        assert_eq!(seconds_from_ms(Some(&json!(true)), 100.0), 0.1);
    }

    #[test]
    fn action_from_name_maps_known_names_and_rejects_unknown() {
        assert_eq!(action_from_name("click"), Action::Click);
        assert_eq!(action_from_name("Tap"), Action::Click);
        assert_eq!(action_from_name("long_press"), Action::LongPress);
        assert_eq!(action_from_name("doubleTap"), Action::DoubleClick);
        assert_eq!(action_from_name("press_and_move"), Action::Drag);
        assert_eq!(action_from_name("key_press"), Action::KeyPress);
        assert_eq!(action_from_name("wait"), Action::Wait);
        assert_eq!(action_from_name("none"), Action::None);
        assert_eq!(action_from_name("definitely_not_an_action"), Action::None);
    }
}

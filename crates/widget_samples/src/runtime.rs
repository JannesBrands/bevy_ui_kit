//! Shared sample runtime: query parsing, Bevy app setup, context, error pages.

use bevy::app::{App, AppExit, PluginGroup};
use bevy::asset::AssetId;
use bevy::prelude::*;
use bevy::text::Font;
use bevy::window::WindowResolution;

/// Parsed sample host options from the URL query (WASM) or CLI arguments.
#[derive(Resource, Debug, Clone)]
pub struct SampleEnv {
    /// Selected sample route, e.g. `foundation-row`. `None` shows the index.
    pub sample: Option<String>,
    /// Requested appearance override (`theme=dark|light`), if any.
    pub theme: Option<String>,
    /// Whether reduced motion was requested through the query string.
    pub reduced_motion: bool,
}

impl Default for SampleEnv {
    fn default() -> Self {
        Self {
            sample: None,
            theme: None,
            reduced_motion: false,
        }
    }
}

/// Borrowed context passed to every sample spawn function.
pub struct SampleContext<'a, 'w, 's> {
    /// Command queue for spawning UI into the sample root.
    pub commands: &'a mut Commands<'w, 's>,
    /// Root entity of the active sample (a full-viewport node).
    pub parent: Entity,
    /// Host options for this sample run.
    pub env: &'a SampleEnv,
    /// Active Material 3 theme snapshot (material family builds only).
    #[cfg(feature = "runtime-material")]
    pub md3_theme: &'a bevy_ui_material::Md3Theme,
    /// Active Cupertino theme snapshot (cupertino family builds only).
    #[cfg(feature = "runtime-cupertino")]
    pub cupertino_theme: &'a bevy_ui_cupertino::CupertinoThemeData,
}

/// Parses native `--sample` / `--theme` arguments for desktop runs.
///
/// Both `--flag=value` and `--flag value` forms are supported, mirroring
/// [`parse_query`].
#[must_use]
pub fn parse_cli_args(args: &[String]) -> SampleEnv {
    let mut env = SampleEnv::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(flag, value)| (flag, Some(value)));
        let target = match flag {
            "--sample" => &mut env.sample,
            "--theme" => &mut env.theme,
            _ => continue,
        };
        let value = inline.or_else(|| args.next().map(String::as_str));
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            *target = Some(value.to_owned());
        }
    }
    env.theme = env.theme.map(|theme| theme.to_lowercase());
    env
}

/// Pins the requested appearance (`dark` / `light`) onto the installed
/// theme resources in `world`.
///
/// The match is case-insensitive. Material pins its explicit theme mode
/// and Cupertino its brightness override, so platform-brightness syncs
/// (window theme changes, media-query flips) cannot overwrite the pin
/// afterwards.
///
/// Unknown values (including `system`) and a missing value keep the
/// plugins' defaults untouched.
pub fn apply_sample_theme(world: &mut World, theme: Option<&str>) {
    let Some(theme) = theme else {
        return;
    };
    let theme = theme.trim();
    let is_dark = if theme.eq_ignore_ascii_case("dark") {
        true
    } else if theme.eq_ignore_ascii_case("light") {
        false
    } else {
        return;
    };
    #[cfg(feature = "runtime-material")]
    if let Some(mut md3) = world.get_resource_mut::<bevy_ui_material::Md3Theme>() {
        md3.set_mode(if is_dark {
            bevy_ui_material::ThemeMode::Dark
        } else {
            bevy_ui_material::ThemeMode::Light
        });
    }
    #[cfg(feature = "runtime-cupertino")]
    if let Some(mut cupertino) = world.get_resource_mut::<bevy_ui_cupertino::CupertinoThemeData>() {
        cupertino.brightness = Some(if is_dark {
            bevy_ui_cupertino::CupertinoBrightness::Dark
        } else {
            bevy_ui_cupertino::CupertinoBrightness::Light
        });
    }
}

/// Parses a URL query string such as `?sample=foundation-row&theme=dark`.
#[must_use]
pub fn parse_query(query: &str) -> SampleEnv {
    let mut env = SampleEnv::default();
    for pair in query.trim_start_matches('?').split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let value = value.replace("%2D", "-").replace("%2d", "-");
        match key {
            "sample" if !value.is_empty() => env.sample = Some(value),
            "theme" if !value.is_empty() => env.theme = Some(value.to_lowercase()),
            "motion" => env.reduced_motion = value != "full",
            _ => {}
        }
    }
    env
}

/// Reads the page query string on `wasm32` targets, or an empty string
/// if no window is available.
#[cfg(target_arch = "wasm32")]
fn host_query() -> String {
    web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default()
}

/// Builds the sample options from the page query string on `wasm32` targets.
#[cfg(target_arch = "wasm32")]
fn host_env() -> SampleEnv {
    parse_query(&host_query())
}

/// Builds sample options from command-line arguments, with a
/// `WIDGET_SAMPLE` fallback.
#[cfg(not(target_arch = "wasm32"))]
fn host_env() -> SampleEnv {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut env = parse_cli_args(&args);
    if env.sample.is_none()
        && let Ok(sample) = std::env::var("WIDGET_SAMPLE")
        && !sample.is_empty()
    {
        env.sample = Some(sample);
    }
    env
}

/// Creates the primary window for the samples app at 960 by 640 pixels on
/// the `#bevy` canvas.
fn host_window() -> Window {
    Window {
        title: "bevy_ui_kit — Widget Samples".to_owned(),
        resolution: WindowResolution::new(960, 640),
        canvas: Some("#bevy".to_owned()),
        fit_canvas_to_parent: true,
        ..default()
    }
}

/// Builds and runs the sample app.
#[must_use]
pub fn run() -> AppExit {
    let env = host_env();
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(host_window()),
                ..default()
            })
            .set(AssetPlugin {
                file_path: "assets".to_owned(),
                ..default()
            }),
    )
    .add_plugins(bevy_ui_foundation::UiFoundationPlugin);

    #[cfg(feature = "runtime-material")]
    app.add_plugins(bevy_ui_material::Md3Plugin);

    #[cfg(feature = "runtime-cupertino")]
    app.add_plugins(bevy_ui_cupertino::CupertinoPlugin);

    // Bevy's bundled default font is an ASCII-only Fira Mono subset. Replace
    // the default asset with the bundled Inter face so Unicode punctuation
    // (·, —, →, …) and accented text render instead of missing-glyph boxes;
    // the family font resources installed in `setup` cover icon glyphs too.
    let _ = app.world_mut().resource_mut::<Assets<Font>>().insert(
        AssetId::default(),
        Font::from_bytes(include_bytes!("../../../assets/fonts/Inter-Variable.ttf").to_vec()),
    );

    // Embed the Cupertino icon font the same way: an AssetServer-loaded
    // `fonts/CupertinoIcons.ttf` handle is only usable once the async
    // load finishes (and never resolves when the binary runs without an
    // `assets/` root), which left every Cupertino glyph on the ambient
    // font — fallback boxes — for the first frames / in captures.
    #[cfg(feature = "runtime-cupertino")]
    {
        let cupertino_icons = app
            .world_mut()
            .resource_mut::<Assets<Font>>()
            .add(Font::from_bytes(
                include_bytes!("../../../assets/fonts/CupertinoIcons.ttf").to_vec(),
            ));
        app.insert_resource(bevy_ui_cupertino::CupertinoIconFontOverride(
            cupertino_icons,
        ));
    }

    // Pin the requested appearance before the first frame so the
    // theme snapshot handed to the sample in `setup` is already right.
    apply_sample_theme(app.world_mut(), env.theme.as_deref());

    app.insert_resource(env.clone()).add_systems(Startup, setup);
    app.run()
}

/// Runs the `Startup` system: installs fonts, spawns the camera and
/// root node.
///
/// Then it shows the selected sample, the index page when no sample is
/// selected, or an error page for an unknown sample.
fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut ui_icons: ResMut<bevy_ui_foundation::UiIconRegistry>,
    env: Res<SampleEnv>,
    #[cfg(feature = "runtime-material")] md3: Option<Res<bevy_ui_material::Md3Theme>>,
    #[cfg(feature = "runtime-cupertino")] cupertino: Option<
        Res<bevy_ui_cupertino::CupertinoThemeData>,
    >,
) {
    let inter = asset_server.load::<Font>("fonts/Inter-Variable.ttf");
    ui_icons.set_font(inter.clone());

    #[cfg(feature = "runtime-material")]
    {
        let material_icons = asset_server.load::<Font>("fonts/MaterialSymbolsRounded.ttf");
        commands.insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter.clone()));
        commands.insert_resource(bevy_ui_material::Md3IconFontOverride::new(material_icons));
        commands.insert_resource(bevy_ui_material::Md3IconRegistry::with_default_assets());
        commands.insert_resource(bevy_ui_material::Md3FontRegistry::with_default_assets(
            &asset_server,
        ));
    }

    #[cfg(feature = "runtime-cupertino")]
    {
        // `CupertinoIconFontOverride` points at the embedded font
        // inserted in `run()` — no async AssetServer load here, so the
        // override handle is loaded from the first frame on.
        commands.insert_resource(
            bevy_ui_cupertino::CupertinoFontRegistry::new()
                .with_system_fonts(inter.clone(), inter.clone()),
        );
    }

    commands.spawn(Camera2d);
    let root = commands
        .spawn(Node {
            width: Val::Vw(100.0),
            height: Val::Vh(100.0),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .id();

    #[cfg(feature = "runtime-material")]
    let md3_theme = md3.as_deref();
    #[cfg(feature = "runtime-cupertino")]
    let cupertino_theme = cupertino.as_deref();

    #[cfg(feature = "runtime-material")]
    if md3_theme.is_none() {
        crate::ui::spawn_message_page(
            &mut commands,
            root,
            "Theme unavailable",
            "The Material design-system plugin did not initialise `Md3Theme`.",
        );
        return;
    }
    #[cfg(feature = "runtime-cupertino")]
    if cupertino_theme.is_none() {
        crate::ui::spawn_message_page(
            &mut commands,
            root,
            "Theme unavailable",
            "The Cupertino design-system plugin did not initialise `CupertinoThemeData`.",
        );
        return;
    }

    let Some(sample) = env.sample.as_deref() else {
        crate::ui::spawn_index_page(&mut commands, root, &env);
        return;
    };

    let spawned = {
        #[cfg(any(feature = "runtime-material", feature = "runtime-cupertino"))]
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            #[cfg(feature = "runtime-material")]
            md3_theme: {
                let Some(theme) = md3_theme else {
                    return;
                };
                theme
            },
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: {
                let Some(theme) = cupertino_theme else {
                    return;
                };
                theme
            },
        };
        #[cfg(not(any(feature = "runtime-material", feature = "runtime-cupertino")))]
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
        };
        crate::samples::spawn(sample, &mut cx)
    };

    if !spawned {
        let title = format!("Unknown sample: {sample}");
        let body = format!(
            "No sample with this route is included in this family binary. Open the samples index at /samples/ to find the right family and route."
        );
        crate::ui::spawn_message_page(&mut commands, root, &title, &body);
    }
}

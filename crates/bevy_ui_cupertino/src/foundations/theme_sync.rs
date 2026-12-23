//! Platform-appearance materialisation and primary-colour convergence
//! for [`CupertinoThemeData`].
//!
//! Flutter resolves the effective appearance as "theme override or
//! platform" (`CupertinoThemeData.brightnessOf` →
//! `MediaQuery.platformBrightnessOf`, `cupertino/theme.dart:90-94`,
//! `cupertino/app.dart:659`).
//!
//! The theme's `brightness` is nullable (default `null`,
//! `cupertino/theme.dart:22-35`), so the platform value fills in.
//!
//! ECS has no `BuildContext` for that lookup, and
//! [`CupertinoThemeData::resolved_brightness`] is a `const fn` without
//! world access.
//!
//! So [`sync_cupertino_brightness_from_window_system`] materialises
//! the platform value into the theme's private `platform_brightness`
//! cache instead: the primary window's initial `window_theme`, then
//! every [`WindowThemeChanged`] message.
//!
//! A host-fed [`MediaQueryData`] brightness seeds the cache until a
//! window source has spoken (the headless/host-seeded path: the
//! foundation resource preserves host-fed platform flags and never
//! writes them itself).
//!
//! Only the cache is written, and only on divergence, so a pinned
//! [`CupertinoThemeData::brightness_override`] is never disturbed and
//! idle frames stay write-free. Headless without a window or a media
//! seed, the cache stays light (Flutter's `MediaQueryData` default,
//! `widgets/media_query.dart:223`) and the system is a no-op.
//!
//! High contrast follows the host-flag contract instead: Bevy/winit
//! expose no accessibility-contrast API, so there is no OS source to
//! sync from.
//!
//! The same system converges [`CupertinoThemeData::high_contrast`]
//! with [`MediaQueryData::high_contrast`] when that resource exists:
//! whichever side changed since the previous frame wins, and the theme
//! wins a same-frame tie (the interface-level/reduced-motion rule).
//!
//! A host may feed the flag from OS accessibility settings through
//! either entry point.
//!
//! There is deliberately no bold-text field: Flutter's Cupertino text
//! styles all carry explicit weights
//! (`cupertino/text_theme.dart:19-123`), so `MediaQuery.boldText`
//! (`widgets/media_query.dart:235`) has no Cupertino consumer to
//! overlay. The foundation keeps the flag for its own `UiText` path.
//!
//! The text scale converges the same way (CUP-03): the theme's
//! effective factor mirrors into [`MediaQueryData::text_scaler`] as
//! `Linear(factor)` while no host value is driven there (the theme
//! wins a same-frame tie, like brightness/contrast).
//!
//! A host-driven media scaler wins instead, its resolved factor
//! mirrored back into [`CupertinoThemeData::text_scale`] so theme-side
//! readers stay coherent.
//!
//! The font syncs then read through the one resolved factor
//! (`components::shared::resolved_theme_text_scale`): a driven
//! (non-identity) media scaler first, the theme factor as the
//! fallback, never two competing writers on the same `TextFont`.
//!
//! [`sync_cupertino_primary_cascade_system`] closes the remaining
//! builder bypass: Flutter derives the action text styles from
//! `primaryColor` on every read (`cupertino/theme.dart:255-259`), but
//! a host that assigns the public `primary_color` field directly
//! (e.g. through `ResMut`) bypasses
//! [`CupertinoThemeData::with_primary_color`].
//!
//! The convergence system remembers the previous frame's primary and
//! action colours and re-derives exactly the styles whose colour is
//! *derived* (WP-28-1, CUP-F04 provenance on
//! [`CupertinoTextThemeData`](super::text_theme::CupertinoTextThemeData)):
//!
//! * an explicit style keeps its colour even when it equals the old
//!   primary;
//! * a colourless derived style is filled from the primary;
//! * a colour edited directly between frames is recognised as explicit
//!   and marks its provenance accordingly.

use bevy::app::{App, Plugin};
use bevy::ecs::message::MessageReader;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Local, Query, ResMut};
use bevy::window::{PrimaryWindow, Window, WindowTheme, WindowThemeChanged};
use bevy_ui_foundation::{MediaQueryData, TextScaler};

use super::colors::{CupertinoBrightness, CupertinoDynamicColor};
use super::theme::CupertinoThemeData;

/// Maps Bevy's [`WindowTheme`] onto [`CupertinoBrightness`].
const fn brightness_from_window_theme(theme: WindowTheme) -> CupertinoBrightness {
    match theme {
        WindowTheme::Light => CupertinoBrightness::Light,
        WindowTheme::Dark => CupertinoBrightness::Dark,
    }
}

/// Maps the foundation's platform brightness onto
/// [`CupertinoBrightness`].
const fn brightness_from_platform(
    theme: bevy_ui_foundation::PlatformBrightness,
) -> CupertinoBrightness {
    if theme.is_dark() {
        CupertinoBrightness::Dark
    } else {
        CupertinoBrightness::Light
    }
}

/// Pure core of the high-contrast convergence.
///
/// Mirrors `converged_interface_level` in [`super::theme`]: `previous`
/// is the `(theme, media)` pair after the last call (always
/// converged), so whichever side diverged from it since is the host's
/// change and wins; when both diverged, the theme side wins.
const fn converged_flag(theme_flag: bool, media_flag: bool, previous: (bool, bool)) -> bool {
    if theme_flag != previous.0 {
        theme_flag
    } else if media_flag != previous.1 {
        media_flag
    } else {
        theme_flag
    }
}

/// Maintains the cached platform brightness and the high-contrast and
/// text-scale convergence of [`CupertinoThemeData`].
///
/// The platform cache (see the module docs) is written only on
/// divergence. Once a window source (the initial `window_theme` or a
/// [`WindowThemeChanged`] message) has provided a value it drives the
/// cache alone, and a host-fed [`MediaQueryData`] brightness is only a
/// pre-window seed.
///
/// The high-contrast pair converges through `converged_flag` whenever
/// the media resource exists. Without one the theme field stays a
/// plain manual host flag and the previous pair is left untouched, so
/// a resource inserted later still converges against the last
/// mutually-known state.
///
/// The text-scale pair converges with the same winner rules (see the
/// module docs): the previous `(theme factor, media scaler)` pair is
/// tracked so the sync's own writes are never mistaken for host
/// changes, and idle frames write nothing on either side.
///
/// Registered (chained ahead of the colour sync) by
/// [`super::theme::CupertinoThemePlugin`]. The historical name is kept
/// because existing hosts reference it through
/// `foundations::theme::sync_cupertino_brightness_from_window_system`.
pub fn sync_cupertino_brightness_from_window_system(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut messages: MessageReader<WindowThemeChanged>,
    mut theme: ResMut<CupertinoThemeData>,
    mut media: Option<ResMut<MediaQueryData>>,
    mut initialized: Local<bool>,
    mut window_drives: Local<bool>,
    mut previous_contrast: Local<(bool, bool)>,
    mut previous_text_scale: Local<Option<(f32, TextScaler)>>,
) {
    let mut window_brightness: Option<CupertinoBrightness> = None;
    if !*initialized
        && let Some(window) = windows.iter().next()
        && let Some(window_theme) = window.window_theme
    {
        window_brightness = Some(brightness_from_window_theme(window_theme));
        *initialized = true;
    }
    for change in messages.read() {
        window_brightness = Some(brightness_from_window_theme(change.theme));
    }
    if window_brightness.is_some() {
        *window_drives = true;
    }
    let platform = window_brightness.or_else(|| {
        if *window_drives {
            None
        } else {
            media
                .as_deref()
                .map(|data| brightness_from_platform(data.platform_brightness))
        }
    });
    if let Some(platform) = platform
        && theme.platform_brightness != platform
    {
        theme.platform_brightness = platform;
    }

    // Read through the shared reference: `as_deref_mut` alone marks the
    // resource as changed.
    if let Some(data) = media.as_deref() {
        let converged = converged_flag(theme.high_contrast, data.high_contrast, *previous_contrast);
        *previous_contrast = (converged, converged);

        // Text-scale convergence (CUP-03, the MD3 media-query
        // projection pattern): the theme factor mirrors into the
        // media scaler while no host value is driven there; a
        // driven media scaler wins and mirrors its resolved factor
        // back into the theme. The theme wins a same-frame tie;
        // on the first frame a seeded non-identity media scaler
        // against a default theme factor is honoured as the host
        // value it is. Writes land only on divergence and the
        // previous pair always stores the converged state, so the
        // sync's own writes never re-trigger it.
        let theme_factor = theme.effective_text_scale();
        let media_scaler = data.text_scaler.sanitized();
        let driven = |scaler: &TextScaler| scaler.resolve_factor(1.0);
        let (winner_scaler, winner_factor) = match &*previous_text_scale {
            None => {
                if media_scaler != TextScaler::linear(1.0)
                    && theme_factor.to_bits() == 1.0_f32.to_bits()
                {
                    let factor = driven(&media_scaler);
                    (media_scaler, factor)
                } else {
                    (TextScaler::linear(theme_factor), theme_factor)
                }
            }
            Some((previous_theme, previous_media)) => {
                if theme_factor.to_bits() != previous_theme.to_bits() {
                    (TextScaler::linear(theme_factor), theme_factor)
                } else if media_scaler != *previous_media {
                    let factor = driven(&media_scaler);
                    (media_scaler, factor)
                } else {
                    (previous_media.clone(), *previous_theme)
                }
            }
        };
        let media_write = data.high_contrast != converged || data.text_scaler != winner_scaler;
        if theme.high_contrast != converged {
            theme.high_contrast = converged;
        }
        if theme.effective_text_scale().to_bits() != winner_factor.to_bits() {
            theme.text_scale = winner_factor;
        }
        if media_write && let Some(data) = media.as_deref_mut() {
            if data.high_contrast != converged {
                data.high_contrast = converged;
            }
            if data.text_scaler != winner_scaler {
                data.text_scaler = winner_scaler.clone();
            }
        }
        *previous_text_scale = Some((winner_factor, winner_scaler));
    }
}

/// One action style's cascade inputs, read without mutating the
/// resource (WP-28-1, CUP-F04).
///
/// Holds the current binding inputs plus the derived flag, so the
/// decision pass runs on plain values and idle frames never touch
/// `ResMut` mutably.
#[derive(Clone, Copy)]
struct ActionColorSlot {
    color: Option<CupertinoDynamicColor>,
    has_foreground: bool,
    derived: bool,
}

/// What the cascade does with one action style's colour.
#[derive(Clone, Copy, PartialEq)]
enum ActionColorWrite {
    /// Keep the current colour untouched.
    Keep,
    /// Store the carried colour (always the current primary).
    Write(CupertinoDynamicColor),
}

/// Decides one action style's cascade outcome (pure core of
/// [`sync_cupertino_primary_cascade_system`]).
///
/// Returns `(write, derived_after)`: `write` is the colour to store
/// when it differs from the current one.
///
/// A colour edited directly between frames (changed while the primary
/// stayed put) marks the style explicit, except a clear to `None`,
/// which re-enters derivation and is refilled from the primary.
///
/// On a primary change a derived style follows; a diverged colour
/// written in the same frame as the primary change is taken as an
/// explicit edit and kept. An explicit style never moves.
fn cascaded_action_color(
    slot: ActionColorSlot,
    previous_color: Option<CupertinoDynamicColor>,
    previous_primary: CupertinoDynamicColor,
    primary: CupertinoDynamicColor,
    primary_changed: bool,
) -> (ActionColorWrite, bool) {
    let mut derived = if slot.color != previous_color && !primary_changed {
        slot.color.is_none()
    } else {
        slot.derived
    };
    if slot.has_foreground || !derived {
        return (ActionColorWrite::Keep, derived);
    }
    if primary_changed {
        return (
            match slot.color {
                Some(color) if color == primary => ActionColorWrite::Keep,
                Some(color) if color == previous_primary => ActionColorWrite::Write(primary),
                Some(_) => {
                    derived = false;
                    ActionColorWrite::Keep
                }
                None => ActionColorWrite::Write(primary),
            },
            derived,
        );
    }
    if slot.color.is_none() {
        return (ActionColorWrite::Write(primary), derived);
    }
    (ActionColorWrite::Keep, derived)
}

/// Converges directly-mutated `primary_color` onto the derived action
/// styles (see the module docs).
///
/// The tracker remembers the primary and the three action colours
/// after the last call, its own writes included, so they are never
/// mistaken for host edits.
///
/// Derived styles follow a primary change and colourless derived
/// styles are filled from the current primary. Explicit styles
/// (including one whose colour equals the previous primary) are kept,
/// and a direct colour edit between frames flips its style to explicit
/// in the stored provenance. Idle frames write nothing.
///
/// Registered (chained after the interface-level sync, ahead of the
/// platform cache and the colour sync) by
/// [`super::theme::CupertinoThemePlugin`].
pub fn sync_cupertino_primary_cascade_system(
    mut theme: ResMut<CupertinoThemeData>,
    mut previous: Local<Option<(CupertinoDynamicColor, [Option<CupertinoDynamicColor>; 3])>>,
) {
    let read_slots = |theme: &CupertinoThemeData| {
        let text_theme = &theme.text_theme;
        [
            ActionColorSlot {
                color: text_theme.action.color,
                has_foreground: text_theme.action.foreground.is_some(),
                derived: text_theme.action_color_derived,
            },
            ActionColorSlot {
                color: text_theme.action_small.color,
                has_foreground: text_theme.action_small.foreground.is_some(),
                derived: text_theme.action_small_color_derived,
            },
            ActionColorSlot {
                color: text_theme.nav_action.color,
                has_foreground: text_theme.nav_action.foreground.is_some(),
                derived: text_theme.nav_action_color_derived,
            },
        ]
    };
    let primary = theme.primary_color;
    let slots = read_slots(&theme);
    let Some((previous_primary, previous_colors)) = *previous else {
        // First frame after registration: prime the tracker with the
        // colours the host built the theme with (the builder cascade
        // already ran for those), never rewrite on sight.
        *previous = Some((primary, slots.map(|slot| slot.color)));
        return;
    };
    let primary_changed = primary != previous_primary;
    let mut writes = [ActionColorWrite::Keep; 3];
    let mut derived_after = [false; 3];
    for (index, slot) in slots.iter().enumerate() {
        let (write, derived) = cascaded_action_color(
            *slot,
            previous_colors[index],
            previous_primary,
            primary,
            primary_changed,
        );
        writes[index] = write;
        derived_after[index] = derived;
    }
    let flags_changed = derived_after
        .iter()
        .enumerate()
        .any(|(index, derived)| *derived != slots[index].derived);
    if !primary_changed
        && !flags_changed
        && writes.iter().all(|write| *write == ActionColorWrite::Keep)
    {
        // Keep the tracker fresh even when an explicit colour was
        // re-edited (no provenance flip, no write): the snapshot is
        // local state, so this never dirties the resource.
        *previous = Some((primary, slots.map(|slot| slot.color)));
        return;
    }
    let text_theme = &mut theme.text_theme;
    if primary_changed {
        text_theme.stored_primary_color = Some(primary);
    }
    for (index, write) in writes.iter().enumerate() {
        let (style, flag) = match index {
            0 => (&mut text_theme.action, &mut text_theme.action_color_derived),
            1 => (
                &mut text_theme.action_small,
                &mut text_theme.action_small_color_derived,
            ),
            _ => (
                &mut text_theme.nav_action,
                &mut text_theme.nav_action_color_derived,
            ),
        };
        if let ActionColorWrite::Write(color) = write {
            style.color = Some(*color);
        }
        *flag = derived_after[index];
    }
    *previous = Some((
        primary,
        [
            text_theme.action.color,
            text_theme.action_small.color,
            text_theme.nav_action.color,
        ],
    ));
}

/// Marker resource making [`CupertinoAppearanceSyncPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoAppearanceSyncRegistered;

/// Legacy no-op shim for the former opt-in appearance sync.
///
/// Platform-brightness following is now part of
/// [`super::theme::CupertinoThemePlugin`] (the default theme follows
/// the primary window, Flutter's `brightnessOf` semantics), so this
/// plugin registers no system of its own: adding it alongside the
/// theme plugin (the historical host shape) cannot double-register the
/// sync.
///
/// It only registers the [`WindowThemeChanged`] message type (a no-op
/// when the window plugin or the theme plugin already did) and is
/// idempotent. Hosts that drove appearance manually keep working: pin
/// [`CupertinoThemeData::brightness`] through `with_brightness` and
/// the platform cache never reaches resolution.
#[derive(Default)]
pub struct CupertinoAppearanceSyncPlugin;

impl Plugin for CupertinoAppearanceSyncPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<CupertinoAppearanceSyncRegistered>()
        {
            return;
        }
        app.add_message::<WindowThemeChanged>()
            .init_resource::<CupertinoAppearanceSyncRegistered>();
    }
}

#[cfg(test)]
mod tests {
    use bevy::app::App;
    use bevy::color::Color;
    use bevy::ecs::change_detection::DetectChanges;
    use bevy::ecs::entity::Entity;
    use bevy::ui::BackgroundColor;
    use bevy::window::{PrimaryWindow, Window, WindowTheme, WindowThemeChanged};
    use bevy_ui_foundation::{MediaQueryData, PlatformBrightness};

    use super::super::colors::{CupertinoBrightness, CupertinoColors};
    use super::super::theme::{CupertinoBgColor, CupertinoThemeData, CupertinoThemePlugin};

    fn background_of(app: &App, entity: Entity) -> Option<Color> {
        app.world()
            .entity(entity)
            .get::<BackgroundColor>()
            .map(|background| background.0)
    }

    fn theme_of(app: &App) -> CupertinoThemeData {
        app.world().resource::<CupertinoThemeData>().clone()
    }

    fn theme_tick(app: &mut App) -> u32 {
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .last_changed()
            .get()
    }

    #[test]
    fn default_theme_follows_the_dark_window_without_any_opt_in() {
        // Flutter `cupertino/theme.dart:90-94` (`brightnessOf` →
        // `platformBrightnessOf`) and `cupertino/app.dart:659`: a
        // default theme tracks the platform appearance by default.
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.world_mut().spawn((
            Window {
                window_theme: Some(WindowTheme::Dark),
                ..Window::default()
            },
            PrimaryWindow,
        ));
        let binding = app
            .world_mut()
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BLUE),
                BackgroundColor(Color::NONE),
            ))
            .id();

        app.update();

        let theme = theme_of(&app);
        assert_eq!(theme.brightness_override(), None);
        assert_eq!(theme.resolved_brightness(), CupertinoBrightness::Dark);
        // `systemBlue` dark is 10, 132, 255 (`cupertino/colors.dart`).
        assert_eq!(
            background_of(&app, binding),
            Some(Color::srgb_u8(10, 132, 255))
        );
    }

    #[test]
    fn none_override_follows_every_window_theme_change() {
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let binding = app
            .world_mut()
            .spawn((
                CupertinoBgColor(CupertinoColors::SYSTEM_BLUE),
                BackgroundColor(Color::NONE),
            ))
            .id();
        app.update();
        assert_eq!(
            background_of(&app, binding),
            Some(Color::srgb_u8(0, 122, 255))
        );

        app.world_mut().write_message(WindowThemeChanged {
            window,
            theme: WindowTheme::Dark,
        });
        app.update();
        assert_eq!(
            theme_of(&app).resolved_brightness(),
            CupertinoBrightness::Dark
        );
        assert_eq!(
            background_of(&app, binding),
            Some(Color::srgb_u8(10, 132, 255))
        );

        app.world_mut().write_message(WindowThemeChanged {
            window,
            theme: WindowTheme::Light,
        });
        app.update();
        assert_eq!(
            theme_of(&app).resolved_brightness(),
            CupertinoBrightness::Light
        );
        assert_eq!(
            background_of(&app, binding),
            Some(Color::srgb_u8(0, 122, 255))
        );
    }

    #[test]
    fn pinned_override_ignores_window_theme_changes() {
        // Flutter uses the theme brightness only as an override over
        // the platform value (`cupertino/theme.dart:90-94`).
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .brightness = Some(CupertinoBrightness::Light);
        let window = app
            .world_mut()
            .spawn((
                Window {
                    window_theme: Some(WindowTheme::Dark),
                    ..Window::default()
                },
                PrimaryWindow,
            ))
            .id();
        app.update();
        app.world_mut().write_message(WindowThemeChanged {
            window,
            theme: WindowTheme::Dark,
        });
        app.update();

        let theme = theme_of(&app);
        assert_eq!(
            theme.brightness_override(),
            Some(CupertinoBrightness::Light)
        );
        assert_eq!(theme.resolved_brightness(), CupertinoBrightness::Light);

        // Clearing the pin returns to platform following.
        let mut theme = theme.with_brightness_override(None);
        assert_eq!(theme.brightness_override(), None);
        theme = theme.follow_platform_brightness();
        assert_eq!(theme.brightness_override(), None);
    }

    #[test]
    fn platform_sync_is_a_headless_noop_without_window_or_media_seed() {
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.update();
        let theme = theme_of(&app);
        assert_eq!(theme.brightness_override(), None);
        assert_eq!(theme.resolved_brightness(), CupertinoBrightness::Light);
    }

    #[test]
    fn media_query_brightness_seeds_the_cache_until_a_window_speaks() {
        // Headless hosts seed the foundation media query instead of a
        // window (CUP-01): the seeded dark platform brightness
        // reaches resolution, and a real window source outranks it
        // from its first value on.
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.insert_resource(
            MediaQueryData::default().with_platform_brightness(PlatformBrightness::Dark),
        );
        app.update();
        assert_eq!(
            theme_of(&app).resolved_brightness(),
            CupertinoBrightness::Dark
        );

        app.world_mut().spawn((
            Window {
                window_theme: Some(WindowTheme::Light),
                ..Window::default()
            },
            PrimaryWindow,
        ));
        app.update();
        assert_eq!(
            theme_of(&app).resolved_brightness(),
            CupertinoBrightness::Light,
            "the window source drives the cache once it has spoken"
        );

        // The media seed no longer overrides the window-driven cache.
        app.world_mut()
            .resource_mut::<MediaQueryData>()
            .platform_brightness = PlatformBrightness::Dark;
        app.update();
        assert_eq!(
            theme_of(&app).resolved_brightness(),
            CupertinoBrightness::Light
        );
    }

    #[test]
    fn high_contrast_converges_between_theme_and_media_query() {
        // CUP-02 contrast half: whichever side a host feeds wins;
        // both directions converge without a write loop.
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.insert_resource(MediaQueryData::default().with_high_contrast(true));
        app.update();
        assert!(theme_of(&app).high_contrast, "media seed reaches the theme");
        assert!(app.world().resource::<MediaQueryData>().high_contrast);

        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .high_contrast = false;
        app.update();
        assert!(!theme_of(&app).high_contrast, "theme change wins back");
        assert!(!app.world().resource::<MediaQueryData>().high_contrast);

        app.world_mut()
            .resource_mut::<MediaQueryData>()
            .high_contrast = true;
        app.update();
        assert!(theme_of(&app).high_contrast, "media change wins again");

        let tick = theme_tick(&mut app);
        for _ in 0..3 {
            app.update();
        }
        assert!(theme_of(&app).high_contrast);
        assert_eq!(tick, theme_tick(&mut app), "idle frames write nothing");
    }

    #[test]
    fn theme_and_shim_plugins_register_the_sync_once() {
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.add_plugins(super::CupertinoAppearanceSyncPlugin);
        app.add_plugins(super::CupertinoAppearanceSyncPlugin);
        app.add_plugins(CupertinoThemePlugin);
        app.world_mut().spawn((
            Window {
                window_theme: Some(WindowTheme::Dark),
                ..Window::default()
            },
            PrimaryWindow,
        ));
        app.update();
        assert_eq!(
            theme_of(&app).resolved_brightness(),
            CupertinoBrightness::Dark
        );

        let tick = theme_tick(&mut app);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(
            tick,
            theme_tick(&mut app),
            "a single sync leaves idle frames write-free"
        );
    }

    #[test]
    fn direct_primary_mutation_cascades_to_derived_action_styles() {
        // Flutter `cupertino/theme.dart:255-259` derives the action
        // styles from `primaryColor` on every read; a direct field
        // mutation (the `ResMut` host pattern) must converge the
        // same way the `with_primary_color` builder does.
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.update(); // prime the cascade tracker at the default primary

        {
            let mut theme = app.world_mut().resource_mut::<CupertinoThemeData>();
            // Customised before the primary change: must survive.
            theme.text_theme.action.color = Some(CupertinoColors::SYSTEM_GREEN);
            theme.primary_color = CupertinoColors::SYSTEM_RED;
        }
        app.update();

        let theme = theme_of(&app);
        assert_eq!(theme.primary_color, CupertinoColors::SYSTEM_RED);
        assert_eq!(
            theme.text_theme.action.color,
            Some(CupertinoColors::SYSTEM_GREEN),
            "a customised action colour is not re-derived"
        );
        assert_eq!(
            theme.text_theme.action_small.color,
            Some(CupertinoColors::SYSTEM_RED)
        );
        assert_eq!(
            theme.text_theme.nav_action.color,
            Some(CupertinoColors::SYSTEM_RED)
        );

        // The builder path stays regression-free on top of the sync.
        let built = theme.with_primary_color(CupertinoColors::SYSTEM_BLUE);
        assert_eq!(
            built.text_theme.action_small.color,
            Some(CupertinoColors::SYSTEM_BLUE)
        );
        assert_eq!(
            built.text_theme.action.color,
            Some(CupertinoColors::SYSTEM_GREEN),
            "the customised style still survives the builder cascade"
        );

        // A second direct mutation follows the chain from the new
        // primary, and idle frames afterwards write nothing.
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .primary_color = CupertinoColors::SYSTEM_GREEN;
        app.update();
        let theme = theme_of(&app);
        assert_eq!(
            theme.text_theme.action_small.color,
            Some(CupertinoColors::SYSTEM_GREEN)
        );
        assert_eq!(
            theme.text_theme.action.color,
            Some(CupertinoColors::SYSTEM_GREEN)
        );
        let tick = theme_tick(&mut app);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(tick, theme_tick(&mut app), "idle frames write nothing");
    }

    #[test]
    fn explicit_action_colour_equal_to_old_primary_survives_direct_mutation() {
        // CUP-F04 regression (runtime half): a style installed
        // explicit through the builders keeps its colour on a
        // direct `primary_color` mutation even when it equals the
        // old primary — the former equality heuristic dragged it.
        use super::super::text_theme::{CupertinoTextStyle, CupertinoTextThemeData};

        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.update(); // prime the tracker at the default primary

        let explicit = CupertinoThemeData::default().with_text_theme(
            CupertinoTextThemeData::default().with_action(
                CupertinoTextStyle::new(17.0, CupertinoTextStyle::WEIGHT_REGULAR, -0.41)
                    .with_color(CupertinoColors::ACTIVE_BLUE),
            ),
        );
        *app.world_mut().resource_mut::<CupertinoThemeData>() = explicit;
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .primary_color = CupertinoColors::SYSTEM_RED;
        app.update();

        let theme = theme_of(&app);
        assert_eq!(
            theme.text_theme.action.color,
            Some(CupertinoColors::ACTIVE_BLUE),
            "explicit colour equal to the old primary is verbatim"
        );
        assert_eq!(
            theme.text_theme.action_small.color,
            Some(CupertinoColors::SYSTEM_RED),
            "the derived styles follow the direct mutation"
        );
    }

    #[test]
    fn direct_colour_edit_marks_explicit_and_colourless_derives() {
        // CUP-F04: a colour assigned directly between frames is
        // recognised as an explicit edit (provenance flips, later
        // primary changes leave it), while a directly cleared
        // colour re-enters derivation and is refilled from the
        // current primary without any primary change.
        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.update(); // prime

        {
            let mut theme = app.world_mut().resource_mut::<CupertinoThemeData>();
            theme.text_theme.action_small.color = Some(CupertinoColors::SYSTEM_GREEN);
            theme.text_theme.nav_action.color = None;
        }
        app.update();

        let theme = theme_of(&app);
        assert_eq!(
            theme.text_theme.action_small.color,
            Some(CupertinoColors::SYSTEM_GREEN),
            "the direct edit stands"
        );
        assert!(
            !theme.text_theme.action_small_color_is_derived(),
            "the direct edit flipped the provenance to explicit"
        );
        assert_eq!(
            theme.text_theme.nav_action.color,
            Some(CupertinoColors::ACTIVE_BLUE),
            "the cleared colour derives from the current primary"
        );

        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .primary_color = CupertinoColors::SYSTEM_RED;
        app.update();
        let theme = theme_of(&app);
        assert_eq!(
            theme.text_theme.action_small.color,
            Some(CupertinoColors::SYSTEM_GREEN),
            "explicit survives the later primary change"
        );
        assert_eq!(
            theme.text_theme.nav_action.color,
            Some(CupertinoColors::SYSTEM_RED)
        );
        assert_eq!(
            theme.text_theme.action.color,
            Some(CupertinoColors::SYSTEM_RED)
        );
    }

    #[test]
    fn theme_text_scale_projects_to_and_from_the_media_query() {
        // CUP-03: the theme factor mirrors into
        // `MediaQueryData.text_scaler` while no host value is
        // driven there; a driven media scaler wins and mirrors its
        // resolved factor back into the theme; a later theme edit
        // wins again. Idle frames write nothing on either side.
        use bevy_ui_foundation::TextScaler;

        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.insert_resource(MediaQueryData::default());
        app.update(); // prime the projection at the identity pair

        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .text_scale = 2.0;
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().text_scaler,
            TextScaler::linear(2.0),
            "the theme drives the media scaler"
        );

        app.world_mut().resource_mut::<MediaQueryData>().text_scaler = TextScaler::linear(2.5);
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().text_scaler,
            TextScaler::linear(2.5),
            "the driven media value is kept"
        );
        assert_eq!(
            theme_of(&app).effective_text_scale(),
            2.5,
            "the driven factor mirrors back into the theme"
        );

        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .text_scale = 1.25;
        app.update();
        assert_eq!(
            app.world().resource::<MediaQueryData>().text_scaler,
            TextScaler::linear(1.25),
            "a later theme edit wins again"
        );

        let tick = theme_tick(&mut app);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(tick, theme_tick(&mut app), "idle frames write nothing");
    }

    #[test]
    fn seeded_media_scaler_is_honoured_against_a_default_theme() {
        // First frame: a host-seeded non-identity media scaler
        // against an untouched (1.0) theme factor is the driven
        // value, not noise — it mirrors into the theme instead of
        // being overwritten by the theme default. When both sides
        // are seeded, the theme wins the tie.
        use bevy_ui_foundation::TextScaler;

        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.insert_resource(MediaQueryData::default().with_text_scaler(TextScaler::linear(2.0)));
        app.update();
        assert_eq!(theme_of(&app).effective_text_scale(), 2.0);
        assert_eq!(
            app.world().resource::<MediaQueryData>().text_scaler,
            TextScaler::linear(2.0)
        );

        let mut app = App::new();
        app.add_plugins(CupertinoThemePlugin);
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .text_scale = 1.5;
        app.insert_resource(MediaQueryData::default().with_text_scaler(TextScaler::linear(2.0)));
        app.update();
        assert_eq!(
            theme_of(&app).effective_text_scale(),
            1.5,
            "theme wins the tie"
        );
        assert_eq!(
            app.world().resource::<MediaQueryData>().text_scaler,
            TextScaler::linear(1.5)
        );
    }
}

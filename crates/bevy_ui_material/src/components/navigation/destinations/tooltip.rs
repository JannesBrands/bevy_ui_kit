//! Lazy MD3 tooltip for navigation-bar destinations.
//!
//! Flutter wraps every bar destination in a `Tooltip`
//! (`navigation_bar.dart:619-620`, message `tooltip ?? label`) configured by
//! `_NavigationBarDestinationTooltip` (`navigation_bar.dart:1076-1083`):
//! `verticalOffset: 42`, `excludeFromSemantics: true`, `preferBelow: false`,
//! with the stock `Tooltip` timing (hover delay `0`, long-press trigger,
//! `1500 ms` touch show duration, `100 ms` mouse-exit delay and haptic
//! feedback on a press-triggered show; `tooltip.dart:429-434,623-634` and
//! `widgets/raw_tooltip.dart:249-254,736-767`). The navigation rail and
//! drawer destinations have no such wrapper in Flutter, so they never carry
//! the runtime installed here.
//!
//! The painted surface is the shared [`Md3Tooltip`] spawn, created lazily on
//! the first hover or qualifying long press and despawned once its exit fade
//! has drained, so a destination at rest carries only this runtime component
//! and no tooltip entity.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, ParamSet, Query, Res};
use bevy::picking::events::PointerPress;
use bevy::picking::hover::{Hovered, PickingInteraction};
use bevy::prelude::PointerButton;
use bevy::time::Time;
use bevy_ui_foundation::GesturePointerKind;

use crate::components::communication::{Md3Tooltip, Md3TooltipState};
use crate::core::interaction::Md3InteractionState;
use crate::foundations::theme::Md3Theme;

/// Vertical offset of a navigation-bar destination tooltip in dp,
/// measured from the destination centre (Flutter's
/// `_NavigationBarDestinationTooltip`, `navigation_bar.dart:1079`).
pub(crate) const NAVIGATION_BAR_TOOLTIP_VERTICAL_OFFSET_DP: f32 = 42.0;

/// Per-destination state driving the lazy bar tooltip.
///
/// Installed at spawn only on bar destinations whose effective tooltip
/// text (`tooltip ?? label`) is non-empty; an empty text installs nothing,
/// matching Flutter's early return for an empty message
/// (`tooltip.dart:545-547`).
#[derive(Component, Debug, Clone, PartialEq)]
pub(crate) struct Md3NavigationBarTooltip {
    /// Effective tooltip text, resolved at spawn.
    pub(crate) text: String,
    /// Whether the current press belongs to a long-press-capable pointer
    /// family (touch, stylus or unknown; never the mouse, whose presses
    /// `RawTooltip` excludes from its long-press recognizer,
    /// `widgets/raw_tooltip.dart:674-690`). Seeded by the `PointerPress`
    /// observer; defaults to capable because Flutter's `unknown` kind is
    /// accepted by the recognizer too.
    pub(crate) touch_family: bool,
    /// Seconds the current capable press has been held.
    pub(crate) pressed_secs: f32,
    /// Whether the current press already crossed the long-press threshold:
    /// the release that follows must not select the destination, because
    /// Flutter's long-press recognizer wins the gesture arena over the
    /// destination's tap (`widgets/raw_tooltip.dart:754-760`).
    pub(crate) long_pressed: bool,
    /// The lazily spawned shared tooltip surface, while it exists.
    pub(crate) surface: Option<Entity>,
}

impl Md3NavigationBarTooltip {
    /// Creates the runtime for one destination's effective tooltip text.
    pub(crate) const fn new(text: String) -> Self {
        Self {
            text,
            touch_family: true,
            pressed_secs: 0.0,
            long_pressed: false,
            surface: None,
        }
    }
}

/// Records the pointer kind of each press on a bar destination and resets
/// its long-press accumulator (Flutter's long-press recognizer accepts
/// touch/stylus/unknown pointers only, `widgets/raw_tooltip.dart:674-690`).
pub(crate) fn on_navigation_bar_tooltip_pointer_press(
    press: On<PointerPress>,
    mut tooltips: Query<&mut Md3NavigationBarTooltip>,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    let Ok(mut runtime) = tooltips.get_mut(press.entity) else {
        return;
    };
    let touch_family = !GesturePointerKind::from_pointer_id(press.pointer.id).is_precise();
    if runtime.touch_family != touch_family || runtime.pressed_secs != 0.0 || runtime.long_pressed {
        runtime.touch_family = touch_family;
        runtime.pressed_secs = 0.0;
        runtime.long_pressed = false;
    }
}

/// Spawns the shared plain tooltip surface for one destination and returns
/// its entity. The surface anchors to the destination root (Flutter's
/// tooltip target is the whole destination) and is excluded from semantics
/// (`navigation_bar.dart:1080`), so screen readers keep reading the
/// destination's own label and description instead of the tooltip text a
/// second time.
fn spawn_bar_tooltip(
    commands: &mut Commands,
    item: Entity,
    text: &str,
    theme: &Md3Theme,
) -> Entity {
    Md3Tooltip::plain(text.to_owned())
        .prefer_below(false)
        .with_vertical_offset(NAVIGATION_BAR_TOOLTIP_VERTICAL_OFFSET_DP)
        .exclude_from_semantics(true)
        .with_hover_delay(0.0)
        .with_long_press_delay(0.5)
        .spawn(commands, item, theme)
}

/// Seeds a freshly spawned long-press surface so the shared drive shows it
/// on its next pass instead of re-waiting the long-press delay it already
/// waited out here.
fn seed_long_press_elapsed(commands: &mut Commands, surface: Entity) {
    commands.queue(move |world: &mut bevy::ecs::world::World| {
        if let Some(mut state) = world.get_mut::<Md3TooltipState>(surface) {
            state.long_press_elapsed_secs = state.long_press_delay_secs;
        }
    });
}

/// Drives the lazy bar tooltips: spawns the shared surface on hover
/// (immediate, Flutter's zero `waitDuration`) or after a capable pointer
/// holds for [`Md3TooltipState::long_press_delay_secs`] (Flutter's
/// `kLongPressTimeout`, 500 ms), and despawns it once the shared runtime
/// has faded it out and the pointer has left.
///
/// The pass reads immutably first and only writes a runtime whose next
/// value differs, so settled destinations cause no change ticks and no
/// tooltip entity exists while none is shown.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive two-pass drive over hover, long-press and despawn decisions"
)]
pub(crate) fn sync_navigation_bar_tooltips_system(
    mut commands: Commands,
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut items: ParamSet<(
        Query<(
            Entity,
            &Md3NavigationBarTooltip,
            Option<&PickingInteraction>,
            Option<&Md3InteractionState>,
            Option<&Hovered>,
        )>,
        Query<&mut Md3NavigationBarTooltip>,
    )>,
    states: Query<&Md3TooltipState>,
) {
    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());
    let fallback_theme = Md3Theme::default();
    let theme = theme.as_deref().unwrap_or(&fallback_theme);
    let mut updates: Vec<(Entity, Md3NavigationBarTooltip)> = Vec::new();
    for (entity, runtime, picking, interaction, hovered_marker) in &items.p0() {
        let hovered = hovered_marker.is_some_and(Hovered::get)
            || picking.is_some_and(|picking| !matches!(picking, PickingInteraction::None))
            || interaction.is_some_and(|state| state.hovered || state.pressed);
        let pressed = picking.is_some_and(|picking| matches!(picking, PickingInteraction::Pressed))
            || interaction.is_some_and(|state| state.pressed);
        let mut next = runtime.clone();

        if let Some(surface) = runtime.surface {
            match states.get(surface) {
                Ok(state) if !state.is_visible() && state.fade == 0.0 && !hovered && !pressed => {
                    commands.entity(surface).despawn();
                    next.surface = None;
                }
                Err(_) => next.surface = None,
                _ => {}
            }
        }

        if pressed {
            if runtime.touch_family && !next.long_pressed {
                if delta_secs.is_finite() && delta_secs > 0.0 {
                    next.pressed_secs += delta_secs;
                }
                if next.pressed_secs >= 0.5 {
                    next.long_pressed = true;
                    if next.surface.is_none() {
                        let surface = spawn_bar_tooltip(&mut commands, entity, &next.text, theme);
                        seed_long_press_elapsed(&mut commands, surface);
                        next.surface = Some(surface);
                    }
                }
            }
        } else {
            if next.pressed_secs != 0.0 || next.long_pressed {
                next.pressed_secs = 0.0;
                next.long_pressed = false;
            }
            if hovered && next.surface.is_none() {
                let surface = spawn_bar_tooltip(&mut commands, entity, &next.text, theme);
                next.surface = Some(surface);
            }
        }

        if next != *runtime {
            updates.push((entity, next));
        }
    }
    for (entity, next) in updates {
        if let Ok(mut runtime) = items.p1().get_mut(entity)
            && *runtime != next
        {
            *runtime = next;
        }
    }
}

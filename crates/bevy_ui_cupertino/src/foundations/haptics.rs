//! Host haptic-feedback hook.
//!
//! Bevy/Winit exposes no haptic (vibration) API, so Cupertino widgets cannot
//! fire `HapticFeedback` the way Flutter does. Instead they emit this
//! [`EntityEvent`] and the host decides whether to vibrate, play a sound, or
//! ignore the request.
//!
//! Emission happens at exactly the places Flutter calls `HapticFeedback`:
//! `cupertino/switch.dart:661`, `slider.dart:259-267`, `picker.dart:268-276`,
//! `context_menu.dart:398-399`, `dialog.dart:1642,2151`, `refresh.dart:504`,
//! `scrollbar.dart:198,214`, and `menu_anchor.dart:2504-2521`.
//!
//! Emission is deliberately sparse: a picker or slider only emits on an
//! index/velocity edge (see the call sites), never per frame, so a host
//! observer can safely map every event to a physical tick.

use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;

/// Kind of haptic feedback a Cupertino widget requests.
///
/// Mirrors the four `HapticFeedback` entry points Flutter's Cupertino suite
/// uses: `lightImpact` (switch), `selectionClick` (slider/picker/dialog),
/// `mediumImpact` (slider edge at speed, refresh, scrollbar), and
/// `heavyImpact` (context menu, opt-in).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CupertinoHapticKind {
    /// `HapticFeedback.lightImpact` (switch toggle).
    Light,
    /// `HapticFeedback.selectionClick` (picker index change, slider edge,
    /// dialog action press, menu swipe-enter).
    #[default]
    Selection,
    /// `HapticFeedback.mediumImpact` (fast slider edge arrival, refresh
    /// trigger, scrollbar thumb press).
    Medium,
    /// `HapticFeedback.heavyImpact` (context-menu open, opt-in per menu).
    Heavy,
}

/// A Cupertino widget asks the host for haptic feedback on `entity`.
///
/// Hosts observe it like any other [`EntityEvent`] and map
/// [`Self::kind`] to vibration/sound (or drop it on platforms without
/// haptics). Widgets emit it only at Flutter's documented sites.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoHapticRequested {
    /// Entity that requested the feedback (the widget or its root).
    pub entity: Entity,
    /// Which impact was requested.
    pub kind: CupertinoHapticKind,
}

impl CupertinoHapticRequested {
    /// Builds a request for `entity` with `kind`.
    #[must_use]
    pub const fn new(entity: Entity, kind: CupertinoHapticKind) -> Self {
        Self { entity, kind }
    }
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "inline test asserts on the event sink that must exist"
)]
mod tests {
    use super::{CupertinoHapticKind, CupertinoHapticRequested};
    use bevy::app::App;
    use bevy::ecs::observer::On;
    use bevy::prelude::MinimalPlugins;
    use std::sync::{Arc, Mutex};

    #[test]
    fn haptic_request_dispatches_kind_and_entity() {
        // Flutter fires these impacts from widget code with no platform
        // haptic API in Bevy, so the ECS event is the host hook: an
        // observer on the requesting entity receives exactly the kind the
        // widget asked for.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let seen: Arc<Mutex<Vec<CupertinoHapticKind>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let entity = {
            let mut commands = app.world_mut().commands();
            let entity = commands.spawn_empty().id();
            commands
                .entity(entity)
                .observe(move |event: On<CupertinoHapticRequested>| {
                    sink.lock().expect("haptic sink").push(event.kind);
                });
            entity
        };
        app.world_mut().flush();
        for kind in [
            CupertinoHapticKind::Light,
            CupertinoHapticKind::Selection,
            CupertinoHapticKind::Medium,
            CupertinoHapticKind::Heavy,
        ] {
            app.world_mut()
                .trigger(CupertinoHapticRequested::new(entity, kind));
        }
        app.update();
        assert_eq!(
            *seen.lock().expect("haptic sink"),
            [
                CupertinoHapticKind::Light,
                CupertinoHapticKind::Selection,
                CupertinoHapticKind::Medium,
                CupertinoHapticKind::Heavy,
            ]
        );
        assert_eq!(
            CupertinoHapticRequested::new(entity, CupertinoHapticKind::Light).entity,
            entity
        );
        assert_eq!(
            CupertinoHapticKind::default(),
            CupertinoHapticKind::Selection
        );
    }
}

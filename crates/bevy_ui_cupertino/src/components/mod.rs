//! Cupertino component widgets.
//!
//! Grouped like the Flutter `cupertino` library: actions, selection,
//! navigation, containment, pickers, text inputs and feedback.
//!
//! ## Plugin contract
//!
//! Every keyboard-focusable Cupertino surface carries a `TabIndex`.
//!
//! [`CupertinoPlugin`](crate::CupertinoPlugin) registers Bevy's
//! `TabNavigationPlugin`, `DirectionalNavigationPlugin`,
//! `InputDispatchPlugin` (when `InputPlugin` is present) and
//! `ButtonPlugin` guarded itself — in `build` and again in `finish`, so
//! the registration order against `DefaultPlugins` does not matter.
//!
//! It adds the full `bevy_ui_widgets` subset in a full app (`UiPlugin`,
//! picking and window present), exactly like the Md3 bundle.
//!
//! Hosts only supply the window/renderer/input stack (`DefaultPlugins` or its
//! equivalents); no widget or navigation plugin is a host duty.
//!
//! Headless `MinimalPlugins` hosts keep the headless-safe subset the group
//! plugins register.

pub mod actions;
pub mod containment;
pub mod content;
pub mod feedback;
pub mod navigation;
pub mod pickers;
pub mod selection;
pub(crate) mod shared;
pub mod text_inputs;

use bevy::app::{App, Plugin};
use bevy::ecs::resource::Resource;

/// Marker resource making [`CupertinoComponentsPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoComponentsRegistered;

/// Registers every Cupertino component widget.
///
/// Idempotent like the group plugins it mounts: a second add is a no-op
/// (guarded by `CupertinoComponentsRegistered`, `is_unique` disabled so
/// the marker — not Bevy's unique-plugin panic — decides).
#[derive(Default)]
pub struct CupertinoComponentsPlugin;

impl Plugin for CupertinoComponentsPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<CupertinoComponentsRegistered>()
        {
            return;
        }
        app.add_plugins((
            actions::CupertinoActionsPlugin,
            containment::CupertinoContainmentPlugin,
            feedback::CupertinoFeedbackPlugin,
            navigation::CupertinoNavigationPlugin,
            pickers::CupertinoPickersPlugin,
            selection::CupertinoSelectionPlugin,
            text_inputs::CupertinoTextInputsPlugin,
        ))
        .init_resource::<CupertinoComponentsRegistered>();
    }
}

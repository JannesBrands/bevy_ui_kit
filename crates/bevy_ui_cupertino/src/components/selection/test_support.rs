//! Shared helpers for selection widget unit tests.

use crate::CupertinoSelectionPlugin;
use crate::foundations::CupertinoFoundationsPlugin;
use bevy::app::App;
use bevy::prelude::MinimalPlugins;

/// Headless app with the selection plugin and its foundations.
pub(super) fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoSelectionPlugin);
    app
}

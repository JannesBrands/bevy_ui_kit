//! Binary entry point for the interactive widget samples.

use bevy::app::AppExit;

/// Starts the samples app via `widget_samples::runtime::run` and returns its exit code.
fn main() -> AppExit {
    widget_samples::runtime::run()
}

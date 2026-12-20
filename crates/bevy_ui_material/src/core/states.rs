//! Zero-sized interaction state markers shared by every MD3 backend.
//!
//! The markers are always defined in the core crate. Backend adapters may map
//! them onto their own state traits.

use bevy::prelude::Component;

/// Marker for a widget whose primary pointer or key is currently held down.
///
/// Mirrors `bevy_ui_widgets`'s pressed concept so effects and backends can
/// react without depending on a specific backend's interaction type.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3Pressed;

/// Marker for a widget that owns keyboard focus and shows a focus ring.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3Focused;

/// Marker for a widget that ignores activation and renders reduced opacity.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3Disabled;

/// Marker for a widget in its active, checked, or toggled visual state.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3Selected;

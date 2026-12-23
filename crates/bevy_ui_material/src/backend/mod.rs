//! Layout backend adapters.
//!
//! Core layout types in [`crate::core::layout`] are intentionally
//! backend-neutral.
//!
//! An adapter implements [`Md3LayoutBackend`] to teach a concrete
//! UI stack how to consume
//! [`crate::core::layout::Md3LayoutSpec`], write back
//! [`crate::core::layout::Md3MeasuredSize`], and bridge pointer
//! interaction into
//! [`crate::core::interaction::Md3InteractionState`].

use bevy::app::App;

pub(crate) mod bevy_ui;

/// Contract for a concrete layout backend adapter.
///
/// Implementors are expected to register the systems that
/// * translate [`crate::core::layout::Md3LayoutSpec`] into native layout components before the
///   backend computes layout,
/// * sync the resolved dimensions into [`crate::core::layout::Md3MeasuredSize`] after layout, and
/// * mirror native hover/press state into
///   [`crate::core::interaction::Md3InteractionState`] while honouring the `disabled` flag.
pub trait Md3LayoutBackend {
    /// Stable, human-readable identifier used in diagnostics and bootstrap checks.
    ///
    /// Defaults to the generic Material Design 3 identifier; adapters are encouraged to override
    /// it with their concrete backend name.
    const NAME: &'static str = "md3";

    /// Registers this backend's systems and required plugins with `app`.
    fn register(&self, app: &mut App);
}

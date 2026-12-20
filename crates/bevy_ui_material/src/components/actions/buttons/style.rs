//! Historical home of [`Md3ButtonStyle`].
//!
//! The type moved to
//! [`crate::foundations::button_style`] in WP-24-6 so the button
//! component themes in `foundations::component_themes_buttons` can
//! wrap it without a foundations→components dependency; this module
//! re-exports it so `super::style::Md3ButtonStyle` and the public
//! `components::actions::buttons::Md3ButtonStyle` paths keep working
//! unchanged.

pub use crate::foundations::button_style::Md3ButtonStyle;

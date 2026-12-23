//! Font-family name resolution (WP-26-5, CUP-F01 rest).
//!
//! Flutter's `TextStyle.fontFamily` is a *name*
//! (`painting/text_style.dart:574-581`); the Cupertino defaults name
//! `CupertinoSystemText` / `CupertinoSystemDisplay`
//! (`cupertino/text_theme.dart:19-26,81-88`).
//!
//! Bevy renders from `Handle<Font>`s, so a name becomes a glyph source
//! only when the host loads the matching font and registers its handle
//! here.
//!
//! This registry is that name→handle table. Resolution order:
//!
//! 1. a [`CupertinoTextStyle`]'s explicit handle
//!    ([`CupertinoTextStyle::font_family`]),
//! 2. the registry entry for its
//!    [`CupertinoTextStyle::font_family_name`],
//! 3. Bevy's ambient font.
//!
//! That is the same precedence the styled spawn and the font syncs
//! apply (see [`CupertinoTextStyle::font_source_with_registry`]).

use std::collections::HashMap;

use bevy::asset::Handle;
use bevy::ecs::resource::Resource;
use bevy::text::{Font, FontSource};

use super::text_theme::{
    CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY, CUPERTINO_SYSTEM_TEXT_FONT_FAMILY, CupertinoTextStyle,
};

/// Host-registered `fontFamily` name → font handle table (WP-26-5,
/// CUP-F01).
///
/// Insert as a resource (directly or via
/// [`crate::CupertinoFoundationsPlugin`]-hosted apps' startup code).
/// An absent resource is treated as an empty registry, so hosts that
/// attach handles to styles directly
/// ([`CupertinoTextStyle::with_font_family`]) keep working unchanged.
///
/// The two Flutter system-family names have a convenience
/// registration ([`Self::with_system_fonts`]).
#[derive(Resource, Debug, Default, Clone)]
pub struct CupertinoFontRegistry {
    by_name: HashMap<String, Handle<Font>>,
}

impl CupertinoFontRegistry {
    /// Creates an empty registry (no name resolves).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the registry with `handle` registered under `name`
    /// (fluent form of [`Self::register`], replacing any previous
    /// entry for the name).
    #[must_use]
    pub fn with_font(mut self, name: impl Into<String>, handle: Handle<Font>) -> Self {
        self.register(name, handle);
        self
    }

    /// Returns the registry with the two Flutter system families
    /// registered: `CupertinoSystemText` → `text_font` and
    /// `CupertinoSystemDisplay` → `display_font`
    /// (`cupertino/text_theme.dart:19-26,81-88`).
    #[must_use]
    pub fn with_system_fonts(self, text_font: Handle<Font>, display_font: Handle<Font>) -> Self {
        self.with_font(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY, text_font)
            .with_font(CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY, display_font)
    }

    /// Registers `handle` under `name`, returning the replaced
    /// handle when the name was already registered.
    pub fn register(
        &mut self,
        name: impl Into<String>,
        handle: Handle<Font>,
    ) -> Option<Handle<Font>> {
        self.by_name.insert(name.into(), handle)
    }

    /// Registers both Flutter system families (see
    /// [`Self::with_system_fonts`]) in place.
    pub fn register_system_fonts(&mut self, text_font: Handle<Font>, display_font: Handle<Font>) {
        self.register(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY, text_font);
        self.register(CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY, display_font);
    }

    /// The handle registered under `name`, cloned, when present.
    #[must_use]
    pub fn font_for_name(&self, name: &str) -> Option<Handle<Font>> {
        self.by_name.get(name).cloned()
    }

    /// The handle `style`'s font-family *name* resolves to, when it
    /// names a family and that family is registered. An explicit
    /// style handle is not consulted here — it wins earlier, in
    /// [`CupertinoTextStyle::font_source_with_registry`].
    #[must_use]
    pub fn font_for_style(&self, style: &CupertinoTextStyle) -> Option<Handle<Font>> {
        style
            .font_family_name
            .and_then(|name| self.font_for_name(name))
    }

    /// The number of registered family names.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_name.len()
    }

    /// Whether no family name is registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_name.is_empty()
    }
}

impl CupertinoTextStyle {
    /// The Bevy font source for this style with registry resolution
    /// (WP-26-5, CUP-F01).
    ///
    /// Uses the explicit [`Self::font_family`] handle when set, else the
    /// `registry` entry for [`Self::font_family_name`] when a registry is
    /// supplied and the name is registered, else the ambient default
    /// ([`FontSource::default`], byte-identical to [`Self::font_source`]).
    #[must_use]
    pub fn font_source_with_registry(
        &self,
        registry: Option<&CupertinoFontRegistry>,
    ) -> FontSource {
        if let Some(handle) = &self.font_family {
            return FontSource::Handle(handle.clone());
        }
        registry
            .and_then(|registry| registry.font_for_style(self))
            .map_or_else(FontSource::default, FontSource::Handle)
    }
}

#[cfg(test)]
mod tests {
    use bevy::asset::Handle;
    use bevy::text::{Font, FontSource};

    use super::CupertinoFontRegistry;
    use crate::foundations::text_theme::{
        CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY, CUPERTINO_SYSTEM_TEXT_FONT_FAMILY, CupertinoTextStyle,
    };

    #[test]
    fn registry_resolves_system_family_names_and_explicit_handles_win() {
        // WP-26-5/CUP-F01: Flutter's defaults name
        // `CupertinoSystemText` (< 20 pt) and
        // `CupertinoSystemDisplay` (≥ 20 pt)
        // (`cupertino/text_theme.dart:19-26,81-88`) but carry no
        // loadable handle; the registry is the host's name→handle
        // wiring, and an explicit style handle still wins over it.
        let text_handle: Handle<Font> = Handle::default();
        let display_handle: Handle<Font> = Handle::default();
        let explicit_handle: Handle<Font> = Handle::default();
        let registry = CupertinoFontRegistry::new()
            .with_system_fonts(text_handle.clone(), display_handle.clone());
        assert_eq!(registry.len(), 2);
        assert!(!registry.is_empty());
        assert_eq!(
            registry.font_for_name(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY),
            Some(text_handle.clone())
        );
        assert_eq!(
            registry.font_for_name("CupertinoSystemDisplay"),
            Some(display_handle)
        );
        assert_eq!(
            CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY,
            "CupertinoSystemDisplay"
        );

        let default_style = CupertinoTextStyle::default();
        assert_eq!(
            default_style.font_source_with_registry(Some(&registry)),
            FontSource::Handle(text_handle.clone()),
            "the default style's family name resolves through the registry"
        );
        assert_eq!(
            default_style.font_source_with_registry(None),
            FontSource::default(),
            "without a registry the ambient font stands (pre-WP-26-5 behaviour)"
        );

        let explicit = CupertinoTextStyle::default().with_font_family(explicit_handle.clone());
        assert_eq!(
            explicit.font_source_with_registry(Some(&registry)),
            FontSource::Handle(explicit_handle),
            "an explicit handle wins over the registry entry"
        );

        let mut replacing = CupertinoFontRegistry::new();
        assert_eq!(
            replacing.register("CupertinoSystemText", text_handle.clone()),
            None
        );
        let other: Handle<Font> = Handle::default();
        assert_eq!(
            replacing.register("CupertinoSystemText", other.clone()),
            Some(text_handle)
        );
        assert_eq!(
            replacing.font_for_name("CupertinoSystemText"),
            Some(other),
            "re-registering replaces the previous handle"
        );
        assert_eq!(replacing.font_for_name("no_such_family"), None);
    }
}

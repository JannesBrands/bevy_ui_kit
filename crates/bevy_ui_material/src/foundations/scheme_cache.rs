//! Shared colour-scheme cache: the cache key, the app-wide
//! [`Md3SchemeCache`] resource, and the resolution helpers systems
//! read schemes through.
//!
//! Split out of `theme` (WP-28-1, LOC limit); `theme` re-exports
//! every item at its historical path, so callers are unchanged.
//! The key itself is built by `Md3Theme::scheme_cache_key` in
//! `theme` (it reads the theme's generation inputs); this module
//! owns only the key type, its storage, and the lookup helpers.

use bevy::ecs::resource::Resource;

use crate::foundations::color::{Md3ColorScheme, SchemeVariant};
use crate::foundations::theme::Md3Theme;

/// Identifies a generated colour scheme so it can be cached across frames.
///
/// Visibility note: crate-private. Public systems resolve schemes through
/// the public [`Md3SchemeCache`] resource (`Option<ResMut<Md3SchemeCache>>`)
/// or a fresh [`Md3Theme::color_scheme`] computation instead of exposing a
/// per-system `Local<SchemeCache>`, so neither this key nor [`SchemeCache`]
/// needs to appear in any public signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SchemeCacheKey {
    /// Resolved dark appearance.
    pub(crate) is_dark: bool,
    /// Effective continuous contrast level, quantised to `1e-4`
    /// steps and stored as bit pattern (see
    /// `contrast_value_cache_bits`): the preset enum and an explicit
    /// `contrast_value` landing on the same level share one key.
    pub(crate) contrast_value_bits: u32,
    /// Scheme variant.
    pub(crate) variant: SchemeVariant,
    /// Seed colour channels quantised to 8-bit steps (alpha excluded: the
    /// solver ignores it).
    pub(crate) seed: [u8; 3],
    /// Fingerprint of the per-role colour overrides, so adding, replacing,
    /// or clearing an override invalidates the cached scheme instead of
    /// serving the stale seed-generated one.
    pub(crate) overrides: u64,
    /// Quantised theme-wide surface-tint override (`None` = the
    /// primary fallback), so setting/changing/clearing it
    /// invalidates the cached scheme (WP-28-1/MAT-07).
    pub(crate) surface_tint: Option<[u8; 4]>,
}

/// Backing store for a cached colour scheme: the last generated scheme
/// together with the key that produced it.
///
/// Crate-private: it backs [`Md3SchemeCache`] and the crate-internal
/// [`cached_color_scheme`] helper only.
///
/// Systems resolve schemes through `Option<ResMut<Md3SchemeCache>>` (see
/// [`resolve_scheme`]) so the 43-role scheme is generated once per theme
/// change instead of once per system, and no public system signature names
/// this type.
pub(crate) type SchemeCache = Option<(SchemeCacheKey, Md3ColorScheme)>;

/// Shared, app-wide cache for the generated colour scheme.
///
/// Registered by `Md3CorePlugin`/`Md3A11yPlugin`; the theme-sync, elevation,
/// focus-ring, ripple, shape-morph, button, and text-field systems read the
/// scheme from here so a theme change regenerates the 43-role scheme exactly
/// once. Systems take it as `Option<ResMut<Md3SchemeCache>>`: when the
/// resource is absent (standalone registration without the core/a11y plugin)
/// they compute a fresh scheme per call via `resolve_scheme` instead of
/// panicking.
#[derive(Resource, Debug, Clone, Default)]
#[non_exhaustive]
pub struct Md3SchemeCache {
    cached: SchemeCache,
}

impl Md3SchemeCache {
    /// Creates an empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the scheme for `theme`, regenerating it only when the
    /// quantised seed, contrast, variant, colour overrides, surface
    /// tint, or resolved appearance changed.
    #[must_use]
    pub fn scheme(&mut self, theme: &Md3Theme) -> Md3ColorScheme {
        cached_color_scheme(theme, &mut self.cached)
    }

    /// Returns the currently cached scheme, if one has been generated.
    #[must_use]
    pub fn cached_scheme(&self) -> Option<Md3ColorScheme> {
        self.cached.map(|(_, scheme)| scheme)
    }

    /// Drops the cached scheme so the next request regenerates it.
    pub const fn invalidate(&mut self) {
        self.cached = None;
    }
}

/// Resolves the scheme for `theme` through the shared [`Md3SchemeCache`]
/// resource when present, falling back to a caller-provided cache cell.
///
/// Crate-internal building block behind [`resolve_scheme`]; the cell is what
/// lets a caller that already owns per-system cache storage reuse it.
pub(crate) fn cached_scheme_with(
    theme: &Md3Theme,
    shared: Option<&mut Md3SchemeCache>,
    local: &mut SchemeCache,
) -> Md3ColorScheme {
    shared.map_or_else(
        || cached_color_scheme(theme, local),
        |cache| cache.scheme(theme),
    )
}

/// Resolves the scheme for `theme` through the shared [`Md3SchemeCache`]
/// cache when present, computing a fresh scheme otherwise.
///
/// This is the Local-free resolution path for public systems: they take the
/// cache as `Option<ResMut<Md3SchemeCache>>`, so standalone registration
/// without `Md3CorePlugin`/`Md3A11yPlugin` (no resource) still works — it
/// just regenerates the scheme per call instead of reusing a cached one.
pub(crate) fn resolve_scheme(
    theme: &Md3Theme,
    shared: Option<&mut Md3SchemeCache>,
) -> Md3ColorScheme {
    let mut scheme_cache = None;
    cached_scheme_with(theme, shared, &mut scheme_cache)
}

/// Returns the cached scheme for `theme`, regenerating it only when the seed,
/// contrast, variant, colour overrides, surface tint, or resolved appearance changed.
#[must_use]
pub(crate) fn cached_color_scheme(theme: &Md3Theme, cache: &mut SchemeCache) -> Md3ColorScheme {
    let key = theme.scheme_cache_key();
    if let Some((cached_key, scheme)) = *cache
        && cached_key == key
    {
        return scheme;
    }
    let scheme = theme.color_scheme();
    *cache = Some((key, scheme));
    scheme
}

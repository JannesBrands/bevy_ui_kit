//! Shared colour-scheme cache: the cache key, the app-wide
//! [`Md3SchemeCache`] resource, and the resolution helpers systems
//! read schemes through.
//!
//! Split out of `theme` (WP-28-1, LOC limit); `theme` re-exports
//! every item at its historical path, so callers are unchanged.
//! This module owns the key type, its storage, the lookup helpers,
//! and `Md3Theme::scheme_cache_key`, which reads the theme's
//! generation inputs.

use std::borrow::Cow;

use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::Res;

use crate::effects::ripple::Md3SplashFactory;
use crate::foundations::color::{
    Md3ColorScheme, SchemeVariant, color_overrides_fingerprint, contrast_value_cache_bits,
    quantise_channel_u8,
};
use crate::foundations::theme::{Md3InkColors, Md3Theme};
use crate::foundations::theme_scope::{ScopedThemeQueries, nearest_theme_scope_ref};
use bevy::color::Color;

/// Identifies a generated colour scheme so it can be cached across frames.
///
/// Visibility note: the fields stay crate-private even though the
/// type is public (idle-skip fingerprints in public system
/// signatures carry it by value). Public systems resolve schemes
/// through the public [`Md3SchemeCache`] resource
/// (`Option<ResMut<Md3SchemeCache>>`) or a fresh
/// [`Md3Theme::color_scheme`] computation instead of exposing a
/// per-system `Local<SchemeCache>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemeCacheKey {
    /// Resolved dark appearance.
    pub(crate) is_dark: bool,
    /// Whether the theme selects Flutter's fixed baseline constants
    /// rather than a seed-generated scheme
    /// (`Md3Theme::uses_baseline_scheme`): an unset-inputs theme and an
    /// explicitly seeded one share every effective generation input yet
    /// resolve to different schemes, so this bit must invalidate.
    pub(crate) baseline: bool,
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
impl Md3Theme {
    /// Returns the cache key that identifies the generated colour scheme.
    ///
    /// The seed is quantised to 8-bit channels (alpha dropped) because the
    /// HCT solver consumes the seed through the same 8-bit grid: sub-8-bit
    /// seed changes produce byte-identical schemes and must not regenerate.
    pub(crate) fn scheme_cache_key(&self) -> SchemeCacheKey {
        let srgba = self.effective_seed_color().to_srgba();
        SchemeCacheKey {
            is_dark: self.is_dark(),
            // An unset-inputs theme and an explicitly seeded one quantise
            // to the same effective inputs (baseline seed, TonalSpot,
            // standard contrast) yet resolve to different schemes, so
            // the baseline selection is part of the key.
            baseline: self.uses_baseline_scheme(),
            contrast_value_bits: contrast_value_cache_bits(self.effective_contrast_value()),
            variant: self.effective_variant(),
            seed: [
                quantise_channel_u8(srgba.red),
                quantise_channel_u8(srgba.green),
                quantise_channel_u8(srgba.blue),
            ],
            overrides: color_overrides_fingerprint(&self.color_overrides),
            surface_tint: self.surface_tint.map(|tint| {
                let srgba = tint.to_srgba();
                [
                    quantise_channel_u8(srgba.red),
                    quantise_channel_u8(srgba.green),
                    quantise_channel_u8(srgba.blue),
                    quantise_channel_u8(srgba.alpha),
                ]
            }),
        }
    }
}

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
    /// Number of [`Md3SchemeCache::scheme`] calls (each builds a cache
    /// key). Test-only: lets perf tests count scheme resolutions
    /// structurally instead of timing them.
    #[cfg(test)]
    pub(crate) key_builds: u64,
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
        #[cfg(test)]
        {
            self.key_builds += 1;
        }
        cached_color_scheme(theme, &mut self.cached)
    }

    /// Total scheme-cache lookups served (tests only; see the field).
    #[cfg(test)]
    pub(crate) const fn key_builds_for_test(&self) -> u64 {
        self.key_builds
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

/// Per-pass memo for [`resolve_scheme`]: within one system run, the
/// scheme of a theme is resolved at most once instead of once per
/// entity and branch.
///
/// Borrowed themes (the global resource, and — when the resolver
/// borrows them — transitional/scope themes) memoise on the storage
/// pointer, which is stable for the whole pass because the world
/// owns the storage: a hit costs one pointer comparison and never
/// builds a cache key (no override hashing). Owned themes (clones
/// the resolver allocates per entity) would let the allocator reuse
/// a freed address for a different theme, so they memoise on the
/// scheme cache key instead, computed once per distinct theme.
#[derive(Debug, Default)]
pub(crate) struct SchemeMemo {
    borrowed_ptr: usize,
    borrowed_scheme: Option<Md3ColorScheme>,
    entries: Vec<(SchemeCacheKey, Md3ColorScheme)>,
}

impl SchemeMemo {
    /// Creates an empty memo (one per system run).
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Returns the scheme for `theme`, resolving it through
    /// `shared` at most once per distinct theme in this pass.
    #[allow(
        clippy::ptr_arg,
        reason = "the Cow distinction (borrowed storage vs owned clone) is exactly what the memo keys on; a plain &Md3Theme cannot express it"
    )]
    pub(crate) fn scheme(
        &mut self,
        theme: &Cow<'_, Md3Theme>,
        shared: Option<&mut Md3SchemeCache>,
    ) -> Md3ColorScheme {
        match theme {
            Cow::Borrowed(inner) => {
                let ptr = std::ptr::from_ref(*inner) as usize;
                if self.borrowed_ptr == ptr
                    && let Some(scheme) = self.borrowed_scheme
                {
                    return scheme;
                }
                let scheme = resolve_scheme(inner, shared);
                self.borrowed_ptr = ptr;
                self.borrowed_scheme = Some(scheme);
                scheme
            }
            Cow::Owned(inner) => {
                let key = inner.scheme_cache_key();
                if let Some(&(_, scheme)) = self.entries.iter().find(|(seen, _)| *seen == key) {
                    return scheme;
                }
                let scheme = resolve_scheme(inner, shared);
                self.entries.push((key, scheme));
                scheme
            }
        }
    }
}

/// Cheap fingerprint of the theme an entity resolves to.
///
/// For idle-skip snapshots in per-frame systems: sampling it never
/// builds a scheme cache key for the global/transitional sources
/// (their resource change ticks stand in for the whole value —
/// every mutation bumps the tick), and samples only the
/// scheme-relevant fields for a `ThemeScope` theme (whose tick is
/// not reachable through a query in Bevy 0.20).
///
/// Precedence mirrors `ScopedThemeQueries::effective_cow`:
/// nearest scope, then an active transitional theme, then the
/// global resource.
#[derive(Debug, Clone, PartialEq)]
pub enum ThemeFingerprint {
    /// No theme source at all.
    None,
    /// The global [`Md3Theme`] resource, by its added/changed ticks.
    Global {
        /// Added tick of the resource.
        added: u32,
        /// Last-changed tick of the resource.
        changed: u32,
    },
    /// The published transitional theme, by its resource ticks.
    Transitional {
        /// Added tick of the resource.
        added: u32,
        /// Last-changed tick of the resource.
        changed: u32,
    },
    /// The nearest `ThemeScope` theme, sampled by value.
    Scope {
        /// Entity carrying the winning scope.
        entity: Entity,
        /// Scheme cache key of the scoped theme.
        key: SchemeCacheKey,
        /// Resolved ink colours of the scoped theme.
        ink: Md3InkColors,
        /// Raw hover/focus overrides: whether they are set decides the
        /// state-layer alphas, even when the resolved ink is equal.
        hover_focus: [Option<Color>; 2],
        /// Splash-factory override of the scoped theme.
        splash_factory: Option<Md3SplashFactory>,
        /// Reduced-motion flag of the scoped theme.
        reduced_motion: bool,
    },
}

impl ThemeFingerprint {
    /// Samples the effective-theme source of `entity`.
    pub(crate) fn sample(
        entity: Entity,
        scoped: &ScopedThemeQueries<'_, '_>,
        global: Option<&Res<Md3Theme>>,
    ) -> Self {
        if !scoped.scopes.is_empty()
            && let Some((scope_entity, theme)) =
                nearest_theme_scope_ref(entity, &scoped.scopes, &scoped.parents)
        {
            return Self::Scope {
                entity: scope_entity,
                key: theme.scheme_cache_key(),
                ink: theme.ink_colors(),
                hover_focus: [theme.hover_color, theme.focus_color],
                splash_factory: theme.splash_factory,
                reduced_motion: theme.reduced_motion,
            };
        }
        if let Some(transitional) = scoped.transitional.as_ref()
            && transitional.is_active()
        {
            return Self::Transitional {
                added: transitional.added().get(),
                changed: transitional.last_changed().get(),
            };
        }
        global.map_or(Self::None, |theme| Self::Global {
            added: theme.added().get(),
            changed: theme.last_changed().get(),
        })
    }
}

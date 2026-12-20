//! Locale resolution and subtree localization selection (WP-28-1,
//! CUP-F09).
//!
//! Flutter resolves the localization for a subtree through the
//! `Localizations` widget tree: the delegate chain picks a supported
//! locale for the requested one (`_CupertinoLocalizationsDelegate`,
//! `cupertino/localizations.dart:359-362` — the default delegate
//! supports only `en`), and the nearest enclosing `Localizations`
//! governs every descendant. The ECS equivalents here are:
//!
//! * [`CupertinoLocalizationsDelegate`] — the default delegate's
//!   surface (`is_supported` / `load` / `supported_locales`), plus
//!   [`resolve_cupertino_locale`], the host-side supported-locale
//!   resolution the `Localizations` widget performs (exact tag
//!   match first, then the first supported locale with the same
//!   language subtag, else `None`).
//! * [`CupertinoLocalizationOverrides`] — a locale-keyed catalogue
//!   of [`CupertinoLocalizations`] (CUPF-05) with nearest-locale
//!   resolution (exact tag, then language-only, then same language,
//!   else the English defaults), consulted by the runtime syncs
//!   against the theme locale between the nearest scope and the
//!   global resource.
//! * [`CupertinoLocalizationScope`] — a [`CupertinoLocalizations`]
//!   snapshot component on an ancestor, the subtree form of the
//!   global resource, resolved by [`scoped_localizations`] (the
//!   `Localizations.of(context)` walk, bounded like every scope
//!   walk here). The modal-label sync, tab-bar hints, text/search
//!   field placeholder and clear labels, selection-toolbar words,
//!   expansion hints, and both picker families' live labels and
//!   semantics resolve through it. Only spawn-shaped layout data
//!   (such as the date picker's `date_order` column order) stays a
//!   builder snapshot, as with every ECS snapshot.

use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Added, Changed, Or};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Local, Query, Res, SystemParam};
use bevy_ui_foundation::date::Locale;

use std::collections::BTreeMap;

use super::localization::CupertinoLocalizations;
use super::theme::CupertinoThemeData;

/// The default Cupertino localizations delegate (Flutter's
/// `_CupertinoLocalizationsDelegate`, `cupertino/localizations.dart:359-362`).
///
/// The default implementation supports only English
/// (`locale.languageCode == 'en'`); hosts with more languages
/// resolve their own catalogue through
/// [`resolve_cupertino_locale`] and insert resource/scope values
/// directly.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoLocalizationsDelegate;

impl CupertinoLocalizationsDelegate {
    /// Whether the default delegate supports `locale` (Flutter:
    /// `locale.languageCode == 'en'`).
    #[must_use]
    pub fn is_supported(locale: &Locale) -> bool {
        locale.language() == "en"
    }

    /// The locales the default delegate supports: just English.
    #[must_use]
    pub fn supported_locales() -> Vec<Locale> {
        vec![Locale::default()]
    }

    /// Loads the localizations for `locale`, or `None` when the
    /// delegate does not support it (Flutter's `load` never fails
    /// for a supported locale; the ECS form keeps the refusal
    /// audible instead of silently substituting English).
    #[must_use]
    pub fn load(locale: &Locale) -> Option<CupertinoLocalizations> {
        Self::is_supported(locale).then(CupertinoLocalizations::default)
    }

    /// Whether `locale` is supported by the default delegate **or**
    /// by a host-supplied [`CupertinoLocalizationOverrides`] catalogue
    /// entry (exact or same-language match, CUPF-05).
    #[must_use]
    pub fn is_supported_with(
        locale: &Locale,
        overrides: Option<&CupertinoLocalizationOverrides>,
    ) -> bool {
        Self::is_supported(locale)
            || overrides.is_some_and(|catalogue| catalogue.get(locale).is_some())
    }

    /// The locales the default delegate supports, plus every
    /// catalogue locale (deduplicated, English first).
    #[must_use]
    pub fn supported_locales_with(
        overrides: Option<&CupertinoLocalizationOverrides>,
    ) -> Vec<Locale> {
        let mut locales = Self::supported_locales();
        if let Some(catalogue) = overrides {
            for locale in catalogue.supported_locales() {
                if !locales.contains(&locale) {
                    locales.push(locale);
                }
            }
        }
        locales
    }

    /// Loads the localizations for `locale` through the catalogue
    /// first (nearest-locale match), then the default delegate:
    /// `Some` for catalogue entries and supported (`en*`) locales,
    /// `None` otherwise.
    #[must_use]
    pub fn load_with(
        locale: &Locale,
        overrides: Option<&CupertinoLocalizationOverrides>,
    ) -> Option<CupertinoLocalizations> {
        overrides
            .and_then(|catalogue| catalogue.get(locale))
            .map_or_else(
                || Self::load(locale),
                |localizations| Some(localizations.clone()),
            )
    }
}

/// Locale-keyed localizations catalogue (CUPF-05): the multi-locale
/// companion to the single global [`CupertinoLocalizations`] resource.
///
/// Flutter apps resolve a different `CupertinoLocalizations` per
/// locale through their delegate chain; the ECS form keeps one
/// catalogue keyed by [`Locale`] and resolves the nearest entry:
/// exact tag first, then a language-only entry, then any entry
/// with the same language subtag (deterministic tag order). When
/// nothing matches, resolution falls back to the English defaults.
///
/// Resolution is wired in two places:
///
/// * [`CupertinoLocalizationsDelegate::load_with`] /
///   `CupertinoLocalizations::for_locale_with` load a catalogue
///   entry on demand (the host then inserts it as the global
///   resource or a [`CupertinoLocalizationScope`] snapshot).
/// * Runtime syncs consult the catalogue against the theme locale
///   between the nearest scope snapshot and the global resource
///   (see `CupertinoLocalizationInputs::resolve` and the modal-label
///   sync), so inserting this resource alone localizes a subtree
///   whose theme locale matches an entry.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct CupertinoLocalizationOverrides {
    /// Entries keyed by canonical locale tag; the `BTreeMap` order
    /// makes the same-language fallback deterministic (a
    /// language-only tag such as `"de"` sorts before `"de-DE"`).
    by_tag: BTreeMap<String, (Locale, CupertinoLocalizations)>,
}

impl CupertinoLocalizationOverrides {
    /// Creates an empty catalogue (resolves everything to the
    /// English defaults).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the catalogue with `localizations` registered for
    /// `locale`, replacing any previous entry for that tag.
    #[must_use]
    pub fn with_locale(mut self, locale: Locale, localizations: CupertinoLocalizations) -> Self {
        self.insert(locale, localizations);
        self
    }

    /// Registers `localizations` for `locale`, returning the
    /// replaced entry for the exact tag, if any.
    pub fn insert(
        &mut self,
        locale: Locale,
        localizations: CupertinoLocalizations,
    ) -> Option<CupertinoLocalizations> {
        self.by_tag
            .insert(locale.as_str().to_owned(), (locale, localizations))
            .map(|(_locale, replaced)| replaced)
    }

    /// The nearest catalogue entry for `locale`: exact tag, else a
    /// language-only entry, else the first entry (in tag order)
    /// sharing the language subtag; `None` when nothing matches.
    #[must_use]
    pub fn get(&self, locale: &Locale) -> Option<&CupertinoLocalizations> {
        if let Some((_tag, localizations)) = self.by_tag.get(locale.as_str()) {
            return Some(localizations);
        }
        self.by_tag
            .values()
            .find(|(candidate, _localizations)| candidate.language() == locale.language())
            .map(|(_candidate, localizations)| localizations)
    }

    /// The localizations for `locale`: the nearest catalogue entry
    /// (see [`Self::get`]), or the English defaults when the
    /// catalogue has no match.
    #[must_use]
    pub fn resolve(&self, locale: &Locale) -> CupertinoLocalizations {
        self.get(locale).cloned().unwrap_or_default()
    }

    /// Whether the catalogue holds a nearest match for `locale`
    /// (exact or same-language).
    #[must_use]
    pub fn contains(&self, locale: &Locale) -> bool {
        self.get(locale).is_some()
    }

    /// Every registered locale, in canonical tag order.
    #[must_use]
    pub fn supported_locales(&self) -> Vec<Locale> {
        self.by_tag
            .values()
            .map(|(locale, _localizations)| locale.clone())
            .collect()
    }

    /// Number of registered locales.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_tag.len()
    }

    /// Whether the catalogue holds no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_tag.is_empty()
    }
}

/// Resolves `requested` against `supported` the way Flutter's
/// `Localizations` widget does.
///
/// An exact tag match wins, else the first supported locale with
/// the same language subtag, else `None` (the host's cue to fall
/// back or supply its own delegate).
#[must_use]
pub fn resolve_cupertino_locale(requested: &Locale, supported: &[Locale]) -> Option<Locale> {
    if let Some(exact) = supported.iter().find(|locale| *locale == requested) {
        return Some(exact.clone());
    }
    supported
        .iter()
        .find(|locale| locale.language() == requested.language())
        .cloned()
}

/// A subtree's localizations snapshot (the ECS form of an enclosing
/// Flutter `Localizations` widget carrying a `CupertinoLocalizations`).
///
/// Nearest-scope-wins over the global [`CupertinoLocalizations`]
/// resource, resolved by [`scoped_localizations`] (bounded walk,
/// self first — a scoped root's own labels resolve under its
/// scope, like [`CupertinoThemeScope`](super::colors::CupertinoThemeScope)).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct CupertinoLocalizationScope(pub CupertinoLocalizations);

impl CupertinoLocalizationScope {
    /// Wraps `localizations` as a subtree scope snapshot.
    #[must_use]
    pub const fn new(localizations: CupertinoLocalizations) -> Self {
        Self(localizations)
    }

    /// Snapshots the catalogue resolution for `locale` (nearest
    /// entry, else the English defaults — CUPF-05) as a subtree
    /// scope, so a scoped subtree localizes without the host
    /// resolving the entry by hand.
    #[must_use]
    pub fn for_locale(locale: &Locale, overrides: &CupertinoLocalizationOverrides) -> Self {
        Self(overrides.resolve(locale))
    }
}

/// The nearest [`CupertinoLocalizationScope`] entity at or above
/// `entity` (bounded walk, self first), or `None`.
#[must_use]
pub fn nearest_localization_scope_entity(
    entity: Entity,
    scopes: &Query<&CupertinoLocalizationScope>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    let mut current = entity;
    for _ in 0..bevy_ui_foundation::MAX_ANCESTOR_WALK {
        if scopes.get(current).is_ok() {
            return Some(current);
        }
        match parents.get(current) {
            Ok(parent) => current = parent.parent(),
            Err(_) => return None,
        }
    }
    None
}

/// The nearest scope's localizations for `entity`, if any.
#[must_use]
pub fn scope_localizations(
    entity: Entity,
    scopes: &Query<&CupertinoLocalizationScope>,
    parents: &Query<&ChildOf>,
) -> Option<CupertinoLocalizations> {
    nearest_localization_scope_entity(entity, scopes, parents)
        .and_then(|scope_entity| scopes.get(scope_entity).ok())
        .map(|scope| scope.0.clone())
}

/// The effective localizations for `entity`.
///
/// The nearest scope snapshot when one is in reach, else `global`
/// cloned (Flutter's `CupertinoLocalizations.of(context)` with
/// the resource as the root delegate's value).
#[must_use]
pub fn scoped_localizations(
    entity: Entity,
    global: &CupertinoLocalizations,
    scopes: &Query<&CupertinoLocalizationScope>,
    parents: &Query<&ChildOf>,
) -> CupertinoLocalizations {
    scope_localizations(entity, scopes, parents).unwrap_or_else(|| global.clone())
}

/// Shared system-parameter bundle resolving a subtree's effective
/// [`CupertinoLocalizations`] without cloning on every read.
///
/// Mirrors Flutter's `CupertinoLocalizations.of(context)`: the nearest
/// [`CupertinoLocalizationScope`] ancestor wins, else the global
/// resource, else the English defaults. [`Self::changed`] reports
/// resource, scope, scope-removal, or reparent changes so systems with
/// internal caches can re-derive on the next frame; [`Self::resolve`]
/// borrows the effective value for a given entity.
#[derive(SystemParam)]
pub(crate) struct CupertinoLocalizationInputs<'w, 's> {
    localizations: Option<Res<'w, CupertinoLocalizations>>,
    overrides: Option<Res<'w, CupertinoLocalizationOverrides>>,
    theme: Option<Res<'w, CupertinoThemeData>>,
    scopes: Query<'w, 's, &'static CupertinoLocalizationScope>,
    scopes_changed: Query<'w, 's, (), Changed<CupertinoLocalizationScope>>,
    parents: Query<'w, 's, &'static ChildOf>,
    removed_scopes: RemovedComponents<'w, 's, CupertinoLocalizationScope>,
    reparented: Query<'w, 's, (), Or<(Added<ChildOf>, Changed<ChildOf>)>>,
    default_localizations: Local<'s, CupertinoLocalizations>,
    previous_presence: Local<'s, Option<bool>>,
}

impl CupertinoLocalizationInputs<'_, '_> {
    /// Drains the scope-removal store and reports whether the global
    /// resource, its presence, any localization scope, or a hierarchy
    /// parent relation changed since the previous run.
    pub(crate) fn changed(&mut self) -> bool {
        let first_run = self.previous_presence.is_none();
        let present = self.localizations.is_some();
        let presence_changed =
            (*self.previous_presence).is_some_and(|previous| previous != present);
        *self.previous_presence = Some(present);
        let resource_changed = self
            .localizations
            .as_ref()
            .is_some_and(DetectChanges::is_changed);
        let overrides_changed = self
            .overrides
            .as_ref()
            .is_some_and(DetectChanges::is_changed);
        let theme_changed = self.theme.as_ref().is_some_and(DetectChanges::is_changed);
        let scopes_changed = self.scopes_changed.iter().next().is_some();
        let removed = self.removed_scopes.read().count() > 0;
        let reparented = self.reparented.iter().next().is_some();
        first_run
            || resource_changed
            || overrides_changed
            || theme_changed
            || presence_changed
            || scopes_changed
            || removed
            || reparented
    }

    /// The effective localizations for `entity`: nearest localization
    /// scope at or above it, else the [`CupertinoLocalizationOverrides`]
    /// catalogue entry nearest the theme locale (CUPF-05), else the
    /// global resource, else the English defaults (Flutter's enclosing
    /// `Localizations` lookup). The catalogue only wins on a nearest
    /// match, so a host's global resource still stands for locales
    /// the catalogue does not cover.
    pub(crate) fn resolve(&self, entity: Entity) -> &CupertinoLocalizations {
        if let Some(scoped) = nearest_localization_scope_entity(entity, &self.scopes, &self.parents)
            .and_then(|scope_entity| self.scopes.get(scope_entity).ok())
        {
            return &scoped.0;
        }
        if let (Some(catalogue), Some(theme)) = (self.overrides.as_deref(), self.theme.as_deref())
            && let Some(localizations) = catalogue.get(&theme.locale)
        {
            return localizations;
        }
        self.localizations
            .as_deref()
            .unwrap_or(&self.default_localizations)
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "assertions on just-parsed fixture locales and entities"
    )]

    use bevy::app::{App, Update};
    use bevy::ecs::component::Component;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::system::Query;
    use bevy::prelude::MinimalPlugins;
    use bevy_ui_foundation::date::Locale;

    use super::{
        CupertinoLocalizationScope, CupertinoLocalizationsDelegate, resolve_cupertino_locale,
        scoped_localizations,
    };
    use crate::foundations::localization::CupertinoLocalizations;

    fn locale(tag: &str) -> Locale {
        Locale::parse(tag).unwrap_or_default()
    }

    /// Scratch cell the probe system writes the resolved label into.
    #[derive(Component)]
    struct ProbeLabel(String);

    fn probe_system(
        global: bevy::ecs::system::Res<CupertinoLocalizations>,
        scopes: Query<&CupertinoLocalizationScope>,
        parents: Query<&ChildOf>,
        mut probes: Query<(bevy::ecs::entity::Entity, &mut ProbeLabel)>,
    ) {
        for (entity, mut probe) in &mut probes {
            probe.0 = scoped_localizations(entity, &global, &scopes, &parents).clear_button_label;
        }
    }

    #[test]
    fn delegate_supports_only_english_like_flutter() {
        // `_CupertinoLocalizationsDelegate.isSupported`:
        // `locale.languageCode == 'en'` (`localizations.dart:361`).
        assert!(CupertinoLocalizationsDelegate::is_supported(&locale("en")));
        assert!(CupertinoLocalizationsDelegate::is_supported(&locale(
            "en-US"
        )));
        assert!(CupertinoLocalizationsDelegate::is_supported(&locale(
            "en-GB"
        )));
        assert!(!CupertinoLocalizationsDelegate::is_supported(&locale(
            "de-DE"
        )));
        assert_eq!(
            CupertinoLocalizationsDelegate::supported_locales(),
            vec![Locale::default()]
        );
        assert_eq!(
            CupertinoLocalizationsDelegate::load(&locale("en-US")),
            Some(CupertinoLocalizations::default())
        );
        assert_eq!(CupertinoLocalizationsDelegate::load(&locale("fr-FR")), None);
        assert_eq!(
            CupertinoLocalizations::for_locale(&locale("en-GB")),
            Some(CupertinoLocalizations::default())
        );
    }

    #[test]
    fn resolution_prefers_exact_then_language_then_none() {
        let supported = vec![locale("en-US"), locale("de-DE"), locale("fr")];
        assert_eq!(
            resolve_cupertino_locale(&locale("de-DE"), &supported),
            Some(locale("de-DE")),
            "exact tag wins"
        );
        assert_eq!(
            resolve_cupertino_locale(&locale("de-AT"), &supported),
            Some(locale("de-DE")),
            "same language falls to the first supported match"
        );
        assert_eq!(
            resolve_cupertino_locale(&locale("en-GB"), &supported),
            Some(locale("en-US"))
        );
        assert_eq!(resolve_cupertino_locale(&locale("es-ES"), &supported), None);
        assert_eq!(resolve_cupertino_locale(&locale("en"), &[]), None);
    }

    #[test]
    fn scoped_localizations_nearest_scope_wins_over_global() {
        // Flutter: the nearest enclosing `Localizations` governs
        // the subtree; outside any scope the root (global resource)
        // value stands.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(CupertinoLocalizations::default().with_clear_button_label("Global"))
            .add_systems(Update, probe_system);
        let outer = app
            .world_mut()
            .spawn(CupertinoLocalizationScope::new(
                CupertinoLocalizations::default().with_clear_button_label("Outer"),
            ))
            .id();
        let inner = app
            .world_mut()
            .spawn((
                CupertinoLocalizationScope::new(
                    CupertinoLocalizations::default().with_clear_button_label("Inner"),
                ),
                ChildOf(outer),
                ProbeLabel(String::new()),
            ))
            .id();
        let leaf = app
            .world_mut()
            .spawn((ChildOf(inner), ProbeLabel(String::new())))
            .id();
        let plain = app.world_mut().spawn(ProbeLabel(String::new())).id();
        app.update();

        let label = |entity: bevy::ecs::entity::Entity| {
            app.world()
                .get::<ProbeLabel>(entity)
                .expect("probe entity")
                .0
                .clone()
        };
        assert_eq!(label(inner), "Inner", "a scoped root resolves under itself");
        assert_eq!(label(leaf), "Inner", "the nearest scope wins");
        assert_eq!(
            label(plain),
            "Global",
            "no scope: the global resource stands"
        );
    }
}

//! Change gate for the typography sync (issue #251).
//!
//! Bundles the changed/removed sets of every component the
//! typography resolution reads into one `SystemParam`, so the
//! system's parameter tuple stays within Bevy's arity.

use std::collections::HashSet;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Query, SystemParam};
use bevy_ui_foundation::{BaseTextColor, EffectiveOpacity, MediaQueryDataComponent, TextScaler};

use crate::components::actions::Md3ButtonIcon;
use crate::core::assets::Md3ButtonIcon as Md3CoreButtonIcon;
use crate::foundations::text_theme::{Md3DefaultTextStyle, ThemeTypographyPatch};
use crate::foundations::theme::ThemeTextColor;
use crate::foundations::theme_scope::ThemeScope;
use crate::foundations::typography::{
    Md3AppliedTextColor, Md3TextColorExplicit, ThemeTextScaleClamp, ThemeTypography,
    ThemeTypographyStyle,
};

/// Collects the entities whose `C` changed or was removed this frame
/// into `into` (mirrors the colour sync's collector in `theme.rs`, but
/// folds into one set shared by every input component so the common
/// idle case allocates nothing).
fn collect_changed_or_removed<C: Component>(
    changed: &Query<Entity, Changed<C>>,
    removed: &mut RemovedComponents<C>,
    into: &mut HashSet<Entity>,
) {
    into.extend(changed.iter());
    into.extend(removed.read());
}

/// Presence of the optional resources
/// [`sync_theme_typography_system`](crate::foundations::typography::sync_theme_typography_system)
/// reads, as of the previous run, packed as bits.
///
/// Removing a resource marks nothing as changed (the `Option<Res>`
/// simply becomes `None`), so the gate compares presence against the
/// previous run to catch removals and re-insertions of the media
/// query, font registry, font override, and transitional theme.
#[doc(hidden)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TypographyResourcePresence {
    bits: u8,
}

impl TypographyResourcePresence {
    /// Bit for the `MediaQueryData` resource.
    pub(crate) const MEDIA: u8 = 1 << 0;
    /// Bit for the `Md3FontRegistry` resource.
    pub(crate) const FONT_REGISTRY: u8 = 1 << 1;
    /// Bit for the `Md3TextFontOverride` resource.
    pub(crate) const FONT_OVERRIDE: u8 = 1 << 2;
    /// Bit for the `Md3TransitionalTheme` resource.
    pub(crate) const TRANSITIONAL_THEME: u8 = 1 << 3;
    /// Marks that at least one run has been observed.
    const INITIALIZED: u8 = 1 << 4;

    /// Records the current presence bits and returns whether they
    /// flipped since the previous run (the first run counts as flipped).
    pub(crate) const fn observe(&mut self, present: u8) -> bool {
        let now = present | Self::INITIALIZED;
        let flipped = self.bits != now;
        self.bits = now;
        flipped
    }
}

/// The change gate and read queries of
/// [`sync_theme_typography_system`](crate::foundations::typography::sync_theme_typography_system):
/// the read queries the resolution walks, the changed/removed sets of
/// every input component (ancestor-or-self bindings and hierarchy
/// links, plus the self-only slot-colour markers and icon exclusions).
#[doc(hidden)]
#[derive(SystemParam)]
pub struct TypographyChangeGate<'w, 's> {
    /// Read query: token bindings.
    pub(crate) typographies: Query<'w, 's, &'static ThemeTypography>,
    /// Read query: legacy custom styles.
    pub(crate) custom_styles: Query<'w, 's, &'static ThemeTypographyStyle>,
    /// Read query: patch layers.
    pub(crate) patches: Query<'w, 's, &'static ThemeTypographyPatch>,
    /// Read query: ambient default styles.
    pub(crate) defaults: Query<'w, 's, &'static Md3DefaultTextStyle>,
    /// Read query: text-scale clamps.
    pub(crate) text_scale_clamps: Query<'w, 's, &'static ThemeTextScaleClamp>,
    /// Read query: foundation text scalers.
    pub(crate) text_scalers: Query<'w, 's, &'static TextScaler>,
    /// Read query: theme scopes.
    pub(crate) scopes: Query<'w, 's, &'static ThemeScope>,
    /// Read query: hosted media queries.
    pub(crate) media_components: Query<'w, 's, &'static MediaQueryDataComponent>,
    /// Read query: parent links.
    pub(crate) parents: Query<'w, 's, &'static ChildOf>,
    changed_parents: Query<'w, 's, Entity, Changed<ChildOf>>,
    removed_parents: RemovedComponents<'w, 's, ChildOf>,
    changed_scopes: Query<'w, 's, Entity, Changed<ThemeScope>>,
    removed_scopes: RemovedComponents<'w, 's, ThemeScope>,
    changed_typographies: Query<'w, 's, Entity, Changed<ThemeTypography>>,
    removed_typographies: RemovedComponents<'w, 's, ThemeTypography>,
    changed_custom_styles: Query<'w, 's, Entity, Changed<ThemeTypographyStyle>>,
    removed_custom_styles: RemovedComponents<'w, 's, ThemeTypographyStyle>,
    changed_defaults: Query<'w, 's, Entity, Changed<Md3DefaultTextStyle>>,
    removed_defaults: RemovedComponents<'w, 's, Md3DefaultTextStyle>,
    changed_patches: Query<'w, 's, Entity, Changed<ThemeTypographyPatch>>,
    removed_patches: RemovedComponents<'w, 's, ThemeTypographyPatch>,
    changed_clamps: Query<'w, 's, Entity, Changed<ThemeTextScaleClamp>>,
    removed_clamps: RemovedComponents<'w, 's, ThemeTextScaleClamp>,
    changed_scalers: Query<'w, 's, Entity, Changed<TextScaler>>,
    removed_scalers: RemovedComponents<'w, 's, TextScaler>,
    changed_media_components: Query<'w, 's, Entity, Changed<MediaQueryDataComponent>>,
    removed_media_components: RemovedComponents<'w, 's, MediaQueryDataComponent>,
    changed_text_colors: Query<'w, 's, Entity, Changed<ThemeTextColor>>,
    removed_text_colors: RemovedComponents<'w, 's, ThemeTextColor>,
    changed_explicit_colors: Query<'w, 's, Entity, Changed<Md3TextColorExplicit>>,
    removed_explicit_colors: RemovedComponents<'w, 's, Md3TextColorExplicit>,
    // No `Changed<Md3AppliedTextColor>` query: it would conflict with
    // the texts query's `&mut Md3AppliedTextColor`; the loop's
    // `Mut::is_changed` covers changed/added, this covers removed.
    removed_applied_colors: RemovedComponents<'w, 's, Md3AppliedTextColor>,
    changed_opacities: Query<'w, 's, Entity, Changed<EffectiveOpacity>>,
    removed_opacities: RemovedComponents<'w, 's, EffectiveOpacity>,
    changed_base_text_colors: Query<'w, 's, Entity, Changed<BaseTextColor>>,
    removed_base_text_colors: RemovedComponents<'w, 's, BaseTextColor>,
    removed_button_icons: RemovedComponents<'w, 's, Md3ButtonIcon>,
    removed_core_button_icons: RemovedComponents<'w, 's, Md3CoreButtonIcon>,
}

impl TypographyChangeGate<'_, '_> {
    /// Drains every changed/removed set into the ancestor-or-self set
    /// (bindings, hierarchy links, theme scopes) and the self-only set
    /// (slot-colour ownership, dimming capture, icon exclusions).
    /// Removed events must be read every run even when nothing else
    /// changed, or they expire unseen.
    pub(crate) fn collect(&mut self) -> (HashSet<Entity>, HashSet<Entity>) {
        let mut ancestor: HashSet<Entity> = HashSet::new();
        collect_changed_or_removed(
            &self.changed_parents,
            &mut self.removed_parents,
            &mut ancestor,
        );
        collect_changed_or_removed(
            &self.changed_scopes,
            &mut self.removed_scopes,
            &mut ancestor,
        );
        collect_changed_or_removed(
            &self.changed_typographies,
            &mut self.removed_typographies,
            &mut ancestor,
        );
        collect_changed_or_removed(
            &self.changed_custom_styles,
            &mut self.removed_custom_styles,
            &mut ancestor,
        );
        collect_changed_or_removed(
            &self.changed_defaults,
            &mut self.removed_defaults,
            &mut ancestor,
        );
        collect_changed_or_removed(
            &self.changed_patches,
            &mut self.removed_patches,
            &mut ancestor,
        );
        collect_changed_or_removed(
            &self.changed_clamps,
            &mut self.removed_clamps,
            &mut ancestor,
        );
        collect_changed_or_removed(
            &self.changed_scalers,
            &mut self.removed_scalers,
            &mut ancestor,
        );
        collect_changed_or_removed(
            &self.changed_media_components,
            &mut self.removed_media_components,
            &mut ancestor,
        );
        let mut own: HashSet<Entity> = HashSet::new();
        collect_changed_or_removed(
            &self.changed_text_colors,
            &mut self.removed_text_colors,
            &mut own,
        );
        collect_changed_or_removed(
            &self.changed_explicit_colors,
            &mut self.removed_explicit_colors,
            &mut own,
        );
        own.extend(self.removed_applied_colors.read());
        collect_changed_or_removed(
            &self.changed_opacities,
            &mut self.removed_opacities,
            &mut own,
        );
        collect_changed_or_removed(
            &self.changed_base_text_colors,
            &mut self.removed_base_text_colors,
            &mut own,
        );
        own.extend(self.removed_button_icons.read());
        own.extend(self.removed_core_button_icons.read());
        (ancestor, own)
    }
}

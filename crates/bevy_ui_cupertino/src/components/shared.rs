//! Shared spawn helpers for Cupertino component subtrees.
//!
//! [`spawn_text`] and [`spawn_icon_text`] are the canonical text and icon
//! node spawns that formerly lived in the navigation, selection, and
//! containment helpers. The styled spawns and the font/decoration
//! projection helpers live here too.
//!
//! Icon spawns apply the theme's [`CupertinoThemeData::icon_theme`],
//! following Flutter's `size ?? iconTheme.size ?? fallback` precedence
//! (WP-28-1, CUP-F06): opacity is baked into the colour binding,
//! variable-font axes and the `apply_text_scaling` gate apply, and every
//! spawn stamps a live [`CupertinoIconThemeBinding`] so later theme edits
//! re-apply (WP-5, C-07/F-02; see [`crate::foundations::icon_theme`]). The
//! `*_themed` variants take no explicit colour. Colour precedence is the
//! explicit spawn colour, then `icon_theme.color`, then the primary colour.
//!
//! [`spawn_text`] keeps the dominant containment signature (content, size,
//! weight, dynamic colour, theme) and its exact component bundle. Callers
//! that previously relied on the navigation/selection copies' centred
//! `TextLayout` insert `TextLayout::justify(Justify::Center)` after
//! spawning, so every call site keeps its previous components.
//!
//! [`spawn_text_styled`] is the style-driven sibling (WP-8, C-10):
//! size/weight/tracking/colour come from the [`CupertinoTextStyle`] itself,
//! and its font handle, line-height ratio, and decoration project onto
//! `TextFont.font`, `LineHeight::RelativeToFont`, and
//! `Underline`/`Strikethrough`.
//!
//! WP-26-5 (CUP-F01 rest): every style-bound label spawn rides the styled
//! path (`spawn_text_styled_with_size` / `spawn_text_styled_with_size_and_color`
//! for caller-derived sizes and widget-owned colours), and the font syncs
//! re-project the whole effective style plus the media-query text overrides
//! ([`project_text_font`], [`sync_text_style_decorations`]). The scalar
//! [`spawn_text`] remains only for glyph spawns without a bound style
//! (checkbox/radio/menu checkmarks).

/// Returns `true` when reduced motion is in effect: the Cupertino theme flag
/// OR the foundation motion config.
///
/// This is the single rule every component step system reads (mirroring the
/// bidirectional sync in `crate::sync_cupertino_motion_system`): either side
/// may drive the preference, so a host that only sets
/// [`UiMotionConfig::reduced_motion`] still snaps Cupertino animations, and
/// vice versa.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) fn reduced_motion(
    theme: Option<&CupertinoThemeData>,
    motion: Option<&UiMotionConfig>,
) -> bool {
    theme.is_some_and(|theme| theme.reduced_motion)
        || motion.is_some_and(|motion| motion.reduced_motion)
}

use std::ops::DerefMut;

use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor, CupertinoThemeScope};
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::icons::{CupertinoIcon, CupertinoIconGlyph, CupertinoIconThemeBinding};
use crate::foundations::scope::{
    nearest_theme_scope_entity, scoped_direction, scoped_icon_theme, scoped_reduced_motion_or,
    scoped_text_theme, scoped_theme,
};
use crate::foundations::text_theme::CupertinoTextThemeData;
use crate::foundations::theme::{
    CupertinoIconColor, CupertinoIconThemeData, CupertinoTextColor, CupertinoTextDirection,
    CupertinoTextStyle, CupertinoThemeData,
};
use bevy::color::Color;
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut, Mut};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Commands, Local, Query, Res, SystemParam};
use bevy::picking::Pickable;
use bevy::text::{
    FontSize, FontVariations, FontWeight, LetterSpacing, LineHeight, Strikethrough,
    StrikethroughColor, TextBackgroundColor, TextColor, TextFont, Underline, UnderlineColor,
};
use bevy::ui::widget::Text;
use bevy::ui::{FlexDirection, Node, UiRect, Val};
use bevy_ui_foundation::{
    FALLBACK_GLYPH as FOUNDATION_FALLBACK_GLYPH, MediaQueryData, TextScaler, UiIconMarker,
    UiMotionConfig, UiProportionalLeading, nearest_text_scaler,
};

/// Resolves a horizontal flex direction against the writing direction.
///
/// This is the spawn-side half of the foundation flex resolver
/// (`bevy_ui_foundation::layout::apply_flex_text_direction`, private):
/// a `Row` spawned under RTL lays its children out right-to-left
/// (`RowReverse`), mirroring Flutter's `Flex(textDirection:)` resolution
/// (`rendering/flex.dart`). Runtime direction changes are not promised:
/// the direction is read once, at spawn.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) const fn rtl_row_direction(direction: CupertinoTextDirection) -> FlexDirection {
    if direction.is_rtl() {
        FlexDirection::RowReverse
    } else {
        FlexDirection::Row
    }
}

/// Mirrors the horizontal edges of `rect` when the writing direction is
/// RTL, resolving Flutter-style start/end insets (physical `left` becomes
/// the logical end) to `bevy_ui` physical edges at spawn.
///
/// LTR rects pass through unchanged, so LTR hosts keep byte-identical
/// padding; symmetric rects (equal left/right) are unaffected in both
/// directions.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) const fn mirror_ui_rect(rect: UiRect, direction: CupertinoTextDirection) -> UiRect {
    if direction.is_rtl() {
        UiRect {
            left: rect.right,
            right: rect.left,
            top: rect.top,
            bottom: rect.bottom,
        }
    } else {
        rect
    }
}

/// Navigation-bar/tab-bar font size derivation (WP-16 + C44): the
/// effective text scale is clamped to `1.0..=1.235` before applying,
/// mirroring Flutter's nav-bar `TextScaler.clamp` (nav content never
/// shrinks below the authored size and never grows past +23.5%).
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) const fn nav_scaled_style_size(
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
) -> f32 {
    let scale = theme.effective_text_scale().clamp(1.0, 1.235);
    if style.font_size.is_finite() {
        (style.font_size * scale).max(0.0)
    } else {
        0.0
    }
}

/// Writes `size` into `font` only when it differs; returns whether a
/// write happened (WP-16 change-gated font sync).
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) fn write_font_size_if_changed(font: &mut TextFont, size: f32) -> bool {
    if font.font_size == FontSize::Px(size) {
        false
    } else {
        font.font_size = FontSize::Px(size);
        true
    }
}

/// Scales an authored base `font_size` by a resolved text-scale
/// `factor` (the unit every WP-3 font sync derives its size from):
/// a finite base passes through (`base * factor`, floored at `0.0`),
/// a non-finite base collapses to `0.0`, so no corrupt style can
/// spawn negative- or `NaN`-point text. Mirrors Flutter's
/// `TextScaler.scale(fontSize)` (`painting/text_scaler.dart:41-45`).
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) const fn scaled_size_for_factor(base_size: f32, factor: f32) -> f32 {
    if base_size.is_finite() {
        (base_size * factor).max(0.0)
    } else {
        0.0
    }
}

/// Resolves the effective text scale factor for `entity` (WP-2 core, C-02;
/// WP-3 rollout, C-03/CUP-03).
///
/// The inherited factor is:
/// - the nearest [`CupertinoThemeScope`] snapshot's `effective_text_scale()`
///   when a scope is in reach, else the global theme factor. The scope walk
///   starts at the entity itself (a scoped root's own text resolves under its
///   scope), follows `ChildOf` for at most
///   `bevy_ui_foundation::MAX_ANCESTOR_WALK` steps, and mirrors the colour
///   sync's bounded walk.
/// - then the driven foundation media-query scaler (`media`, Flutter's
///   `MediaQueryData.textScaler`, `widgets/media_query.dart:222`), scoped or
///   not (CUP-T01). Flutter's nested `CupertinoTheme` carries no text-scale
///   field (`cupertino/theme.dart:179-197`), so the `MediaQuery` scaler flows
///   into every subtree independently. Replacing shapes (`Linear`,
///   `NoScaling`) ignore the inherited factor; pass-through clamps narrow it
///   (the scope factor stays the base they clamp). An identity media scaler
///   (`Linear(1.0)`, the foundation default) counts as not driven, so the
///   inherited factor stands and theme-only hosts keep scaling exactly as
///   before (the theme/media projection in `foundations::theme_sync`
///   converges the two sources whenever the theme plugin runs).
/// - then the nearest foundation [`TextScaler`] at or above the entity (via
///   [`nearest_text_scaler`], the MD3 typography pattern): `Linear`/
///   `NoScaling` replace the factor, a pass-through clamp narrows it
///   (Flutter's replace-the-`MediaQuery` nesting,
///   `painting/text_scaler.dart:20-45` and `widgets/media_query.dart`
///   `textScaler`).
///
/// With no scaler in reach the inherited factor itself is the result, so a
/// scoped subtree and a plain subtree both degrade to the previous global
/// behaviour.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) fn resolved_theme_text_scale(
    entity: Entity,
    theme: &CupertinoThemeData,
    theme_scopes: &Query<&CupertinoThemeScope>,
    scalers: &Query<&TextScaler>,
    parents: &Query<&ChildOf>,
    media: Option<&MediaQueryData>,
) -> f32 {
    let mut inherited = if let Some(scope_entity) =
        nearest_theme_scope_entity(entity, theme_scopes, parents)
        && let Ok(scope) = theme_scopes.get(scope_entity)
    {
        scope.0.effective_text_scale()
    } else {
        theme.effective_text_scale()
    };
    // CUP-T01: the driven media-query scaler applies under a theme
    // scope too — the scope factor is only the inherited base it
    // resolves against (pass-through clamps narrow it,
    // `Linear`/`NoScaling` replace it), exactly like the global
    // theme factor outside any scope. The identity default is the
    // bare `Linear(1.0)` projection shape; an explicit `NoScaling`
    // keeps its replacing shape even though Flutter equality treats
    // it as `Linear(1.0)`.
    if let Some(media) = media {
        let scaler = media.text_scaler.sanitized();
        if !is_linear_scaler_at(&scaler, 1.0) {
            inherited = scaler.resolve_factor(inherited);
        }
    }
    nearest_text_scaler(entity, scalers, parents)
        .map_or(inherited, |scaler| scaler.resolve_factor(inherited))
}

/// Whether `scaler` is the bare linear shape at `factor` (not an equal
/// `NoScaling` alias): used to recognise the theme/media identity
/// projection echo while keeping an explicit `NoScaling` replacing.
const fn is_linear_scaler_at(scaler: &TextScaler, factor: f32) -> bool {
    matches!(scaler, TextScaler::Linear(value) if value.to_bits() == factor.to_bits())
}

/// Returns `true` when any text-scale input changed since the last
/// run (WP-2 core, C-02/C-03): the theme resource changed, the
/// foundation [`MediaQueryData`] resource changed
/// (`media_changed`, CUP-03), a [`TextScaler`] was added or
/// changed, a [`CupertinoThemeScope`] changed (`scopes_changed`,
/// computed by the caller from its scope query — the caller folds
/// scope removals into `removed_count` the same way), or any
/// scaler/scope was removed (`removed_count > 0`, drained by the
/// caller from `RemovedComponents` like the colour sync does).
/// Font syncs gate on this so idle frames stay write-free while a
/// Dynamic Type change, a subtree scaler edit, or a scope edit
/// re-sizes text on the next frame. The `scalers_changed` /
/// `scopes_changed` booleans come from `Changed` filter queries
/// (which cover adds as well as edits); resolution reads plain
/// `&TextScaler` via [`nearest_text_scaler`].
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "the four independent dirty flags are the cohesive gate inputs (WP-2 helper contract)"
)]
pub(crate) const fn text_scale_inputs_dirty(
    theme_changed: bool,
    scalers_changed: bool,
    scopes_changed: bool,
    media_changed: bool,
    removed_count: usize,
) -> bool {
    theme_changed || scalers_changed || scopes_changed || media_changed || removed_count > 0
}

/// The grouped text-scale inputs every WP-3 font sync consumes
/// (C-02/C-03, CUP-03).
///
/// It bundles:
/// - the foundation media-query resource;
/// - the `Changed` filter queries and the plain read queries for subtree
///   [`TextScaler`]s and [`CupertinoThemeScope`]s;
/// - the `ChildOf` walk query;
/// - the removal drains.
///
/// Grouping keeps the cohesive step systems (whose parameter lists are
/// already near Bevy's 16-parameter limit) at one extra parameter.
///
/// Call [`Self::dirty`] exactly once per system run, before any early
/// return: it drains the `RemovedComponents` stores so removals never
/// accumulate past the frame they happened in, and it settles this frame's
/// theme-vs-media decision for [`Self::factor`] (see [`Self::dirty`]).
#[derive(SystemParam)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible input bundle shared across component groups"
)]
pub(crate) struct TextScaleInputs<'w, 's> {
    media: Option<Res<'w, MediaQueryData>>,
    // WP-26-5/CUP-F01: bundled (not a separate system parameter) so
    // syncs already at Bevy's parameter limit can still resolve
    // family names through the registry.
    registry: Option<Res<'w, CupertinoFontRegistry>>,
    scalers_changed: Query<'w, 's, (), Changed<TextScaler>>,
    scalers: Query<'w, 's, &'static TextScaler>,
    scopes_changed: Query<'w, 's, (), Changed<CupertinoThemeScope>>,
    scopes: Query<'w, 's, &'static CupertinoThemeScope>,
    parents: Query<'w, 's, &'static ChildOf>,
    removed_scalers: RemovedComponents<'w, 's, TextScaler>,
    removed_scopes: RemovedComponents<'w, 's, CupertinoThemeScope>,
    previous_theme_factor: Local<'s, Option<f32>>,
    media_wins: Local<'s, Option<bool>>,
}

impl TextScaleInputs<'_, '_> {
    /// Drains the removal stores, settles the theme-vs-media decision for
    /// this frame, and returns `true` when any text-scale input changed since
    /// the last run (see [`text_scale_inputs_dirty`]).
    ///
    /// `theme_changed` is the caller's `Res<CupertinoThemeData>::is_changed()`
    /// snapshot and `theme_factor` its effective scale (`None` without a theme
    /// resource). Must be called exactly once per run, before [`Self::factor`].
    ///
    /// The media decision keeps same-frame convergence order-independent. The
    /// theme/media projection (`foundations::theme_sync`) mirrors an edited
    /// theme factor into the media scaler, but font syncs may run before it in
    /// the same frame and would otherwise read the stale pre-edit scaler. So:
    /// - a theme-factor edit wins the frame it lands on (the projection's own
    ///   tie rule);
    /// - an unchanged theme factor lets a driven (non-identity) media scaler
    ///   stand, covering media edits and the converged state alike;
    /// - on the first frame a seeded media scaler is honoured only against a
    ///   default (`1.0`) theme factor, mirroring the projection's first-frame
    ///   rule.
    ///
    /// Unrelated theme edits (colours, brightness) leave the factor equal, so
    /// a driven media scaler never flickers out.
    pub(crate) fn dirty(&mut self, theme_changed: bool, theme_factor: Option<f32>) -> bool {
        let scalers_changed = self.scalers_changed.iter().next().is_some();
        let scopes_changed = self.scopes_changed.iter().next().is_some();
        let removed_count =
            self.removed_scalers.read().count() + self.removed_scopes.read().count();
        let media_changed = self.media.as_ref().is_some_and(DetectChanges::is_changed);

        let media_driven = self
            .media
            .as_deref()
            .is_some_and(|media| !is_linear_scaler_at(&media.text_scaler.sanitized(), 1.0));
        let media_wins = if !media_driven {
            false
        } else if let Some(previous) = *self.previous_theme_factor {
            theme_factor.is_some_and(|factor| factor.to_bits() == previous.to_bits())
        } else {
            theme_factor.is_some_and(|factor| factor.to_bits() == 1.0_f32.to_bits())
        };
        if let Some(factor) = theme_factor {
            *self.previous_theme_factor = Some(factor);
        }
        *self.media_wins = Some(media_wins);

        text_scale_inputs_dirty(
            theme_changed,
            scalers_changed,
            scopes_changed,
            media_changed,
            removed_count,
        )
    }

    /// Whether a [`CupertinoThemeScope`] is in reach of `entity`
    /// (bounded ancestor walk, mirroring [`resolved_theme_text_scale`]).
    fn entity_has_theme_scope(&self, entity: Entity) -> bool {
        nearest_theme_scope_entity(entity, &self.scopes, &self.parents).is_some()
    }

    /// The effective text theme for `entity` (WP-24-7, CUP-F02): the
    /// nearest scope snapshot's `text_theme` when one is in reach, else
    /// `theme`'s — the style source every font sync re-derives its base
    /// size/weight/tracking from, scoped exactly like the factor.
    pub(crate) fn text_theme_for(
        &self,
        entity: Entity,
        theme: &CupertinoThemeData,
    ) -> CupertinoTextThemeData {
        scoped_text_theme(entity, theme, &self.scopes, &self.parents)
    }

    /// The effective icon theme for `entity` (WP-24-7, CUP-F02): the
    /// nearest scope snapshot's `icon_theme` when one is in reach, else
    /// `theme`'s.
    pub(crate) fn icon_theme_for(
        &self,
        entity: Entity,
        theme: &CupertinoThemeData,
    ) -> CupertinoIconThemeData {
        scoped_icon_theme(entity, theme, &self.scopes, &self.parents)
    }

    /// The effective writing direction for `entity` (WP-24-7, CUP-F02):
    /// the nearest scope snapshot's `direction` when one is in reach,
    /// else `theme`'s.
    pub(crate) fn direction_for(
        &self,
        entity: Entity,
        theme: &CupertinoThemeData,
    ) -> CupertinoTextDirection {
        scoped_direction(entity, theme, &self.scopes, &self.parents)
    }

    /// The effective theme snapshot for `entity` (WP-26-5, CUP-F02):
    /// the nearest scope snapshot cloned, else `theme` — the
    /// `CupertinoTheme.of` source for colour re-derivations that must
    /// respect scoped primary/brightness (button foregrounds, nav
    /// title bindings).
    pub(crate) fn theme_for(
        &self,
        entity: Entity,
        theme: &CupertinoThemeData,
    ) -> CupertinoThemeData {
        scoped_theme(entity, theme, &self.scopes, &self.parents)
    }

    /// Whether reduced motion is in effect for `entity` (WP-26-5,
    /// CUP-F02 rest): the nearest scope snapshot's `reduced_motion`
    /// when one governs the entity (else `theme`'s), OR-ed with the
    /// foundation motion config — the scoped reading of
    /// [`reduced_motion`], so a scoped subtree snaps on its own
    /// snapshot's preference.
    pub(crate) fn reduced_motion_for(
        &self,
        entity: Entity,
        theme: Option<&CupertinoThemeData>,
        motion: Option<&UiMotionConfig>,
    ) -> bool {
        let scoped = scoped_reduced_motion_or(
            entity,
            theme.is_some_and(|theme| theme.reduced_motion),
            &self.scopes,
            &self.parents,
        );
        scoped || motion.is_some_and(|motion| motion.reduced_motion)
    }

    /// The foundation media-query resource, when present (WP-26-5,
    /// CUP-F05): the source of the text overrides below. Unlike the
    /// text *scaler*, the overrides are not part of the theme/media
    /// convergence tie-break — Flutter applies them from the nearest
    /// `MediaQuery` to every `Text` regardless
    /// (`widgets/text.dart:731-750`).
    pub(crate) fn media(&self) -> Option<&MediaQueryData> {
        self.media.as_deref()
    }

    /// The font-family registry resource, when present (WP-26-5,
    /// CUP-F01): name→handle resolution for
    /// [`project_text_font`] from syncs that cannot take another
    /// system parameter.
    pub(crate) fn registry(&self) -> Option<&CupertinoFontRegistry> {
        self.registry.as_deref()
    }

    /// Whether the media query requests bold text (`boldText`,
    /// WP-26-5/CUP-F05; Flutter merges `FontWeight.bold` over every
    /// text style, `widgets/text.dart:731-733`).
    pub(crate) fn bold_text(&self) -> bool {
        self.media().is_some_and(|media| media.bold_text)
    }

    /// The sanitised media-query letter-spacing override, when set
    /// (WP-26-5/CUP-F05; `letterSpacingOverride` replaces the style
    /// tracking, `widgets/text.dart:738-750`).
    pub(crate) fn letter_spacing_override(&self) -> Option<f32> {
        self.media().and_then(sanitised_letter_spacing_override)
    }

    /// The sanitised media-query line-height scale-factor override,
    /// when set (WP-26-5/CUP-F05; `lineHeightScaleFactorOverride`
    /// replaces the style height as a font-size ratio,
    /// `widgets/text.dart:737-750`).
    pub(crate) fn line_height_override(&self) -> Option<f32> {
        self.media().and_then(sanitised_line_height_override)
    }

    /// Resolves the effective text-scale factor for `entity` under `theme`
    /// (see [`resolved_theme_text_scale`]).
    ///
    /// The order is: the scope snapshot (else the global theme factor), then
    /// the media-query scaler when this frame's [`Self::dirty`] decision
    /// awarded it (including under a scope, which only supplies the inherited
    /// base, CUP-T01), then the nearest subtree [`TextScaler`].
    ///
    /// One tie-break keeps the converged projection from defeating the scope:
    /// when the awarded media scaler is exactly
    /// `Linear(theme.effective_text_scale())`, it is indistinguishable from
    /// the theme/media projection's echo of the global theme factor
    /// (`foundations::theme_sync`), so a scoped subtree keeps its snapshot
    /// factor instead. A host-driven scaler that differs from that echo (any
    /// pass-through clamp or custom shape, or a `Linear` at another factor
    /// while no projection has converged the pair) still resolves against the
    /// scope factor as above.
    pub(crate) fn factor(&self, entity: Entity, theme: &CupertinoThemeData) -> f32 {
        let media = if self.media_wins.unwrap_or(false) {
            self.media.as_deref()
        } else {
            None
        };
        let media = match media {
            Some(media)
                if is_linear_scaler_at(
                    &media.text_scaler.sanitized(),
                    theme.effective_text_scale(),
                ) && self.entity_has_theme_scope(entity) =>
            {
                None
            }
            other => other,
        };
        resolved_theme_text_scale(
            entity,
            theme,
            &self.scopes,
            &self.scalers,
            &self.parents,
            media,
        )
    }
}

/// Sanitises a media-query line-height override read (direct field
/// writes may be corrupt): finite and `>= 0.0` passes (WP-26-5,
/// CUP-F05; the foundation `UiText` rule, `display/default_text_style.rs`).
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) const fn sanitised_line_height_override(media: &MediaQueryData) -> Option<f32> {
    match media.line_height_scale_factor_override {
        Some(factor) if factor.is_finite() && factor >= 0.0 => Some(factor),
        _ => None,
    }
}

/// Sanitises a media-query letter-spacing override read: finite
/// passes (negative spacing is legitimate; WP-26-5, CUP-F05).
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) const fn sanitised_letter_spacing_override(media: &MediaQueryData) -> Option<f32> {
    match media.letter_spacing_override {
        Some(spacing) if spacing.is_finite() => Some(spacing),
        _ => None,
    }
}

/// The effective style a widget renders `style` with (WP-26-5,
/// CUP-F01 rest): `style.merged_over(theme.text_theme.text)` —
/// Flutter's `DefaultTextStyle` merge, where `CupertinoApp` installs
/// `textTheme.textStyle` as the ambient style
/// (`cupertino/app.dart:597`) and a widget style with `inherit`
/// fills its unset fields from it (`widgets/text.dart:727-730`).
/// The nine theme defaults carry `inherit: false` and pass through
/// unchanged; this is the product consumer of
/// [`CupertinoTextStyle::merged_over`].
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) fn effective_text_style(
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
) -> CupertinoTextStyle {
    style.merged_over(&theme.text_theme.text)
}

/// The dynamic colour a styled label binds (WP-26-5, CUP-F01):
/// the effective style's foreground-over-colour resolution, falling
/// back to `CupertinoColors::LABEL` for a colourless style (the
/// `style_color` fallback the navigation helpers use).
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) const fn style_binding_color(style: &CupertinoTextStyle) -> CupertinoDynamicColor {
    match style.resolved_binding_color() {
        Some(color) => color,
        None => CupertinoColors::LABEL,
    }
}

/// Projects a text style onto a live [`TextFont`] (WP-26-5, CUP-F01/F02/F05).
///
/// It writes:
/// - the font source: explicit handle, else the `registry` entry for the
///   style's family name, else ambient;
/// - the weight: media-query `boldText` wins (Flutter merges
///   `FontWeight.bold` over every style, `widgets/text.dart:731-733`), else
///   an explicit `weight_override` for state-owned weights such as the
///   sliding-segmented highlight, else the style's weight;
/// - the slant (`fontStyle`), the OpenType features, and the variable-font
///   axes.
///
/// Returns whether any field changed, so change-gated syncs stay write-free
/// on idle style values. The size is *not* touched: callers own their scale
/// derivation (nav clamp, damped large title, fixed action sizes).
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) fn project_text_font(
    mut font: impl DerefMut<Target = TextFont>,
    style: &CupertinoTextStyle,
    bold_text: bool,
    registry: Option<&CupertinoFontRegistry>,
    weight_override: Option<FontWeight>,
) -> bool {
    let weight = if bold_text {
        FontWeight::BOLD
    } else {
        weight_override.unwrap_or(FontWeight(style.font_weight))
    };
    let expected = TextFont {
        font: style.font_source_with_registry(registry),
        font_size: font.font_size,
        weight,
        width: font.width,
        style: style.font_style.unwrap_or_default(),
        font_smoothing: font.font_smoothing,
        font_features: style.font_features.clone().unwrap_or_default(),
        font_variations: style.resolved_font_variations(),
    };
    let changed = *font != expected;
    if changed {
        *font = expected;
    }
    changed
}

/// Writes `tracking` onto a label, inserting [`LetterSpacing`] when the
/// label has none yet. An equal value is not written.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) fn write_letter_spacing(
    commands: &mut Commands,
    entity: Entity,
    spacing: Option<&mut Mut<LetterSpacing>>,
    tracking: LetterSpacing,
) {
    match spacing {
        Some(spacing) => {
            spacing.set_if_neq(tracking);
        }
        None => {
            commands.entity(entity).try_insert(tracking);
        }
    }
}

/// The letter tracking a styled label renders with (WP-26-5,
/// CUP-F05): the media-query `letterSpacingOverride` when set
/// (Flutter replaces the style tracking,
/// `widgets/media_query.dart:870-877`), else the style's tracking.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) const fn effective_letter_spacing(
    style: &CupertinoTextStyle,
    letter_spacing_override: Option<f32>,
) -> f32 {
    match letter_spacing_override {
        Some(spacing) if spacing.is_finite() => spacing,
        _ => style.letter_spacing,
    }
}

/// The line height a styled label renders with (WP-26-5, CUP-F05):
/// the media-query `lineHeightScaleFactorOverride` as a
/// font-relative ratio when set (Flutter overrides every text
/// height, `widgets/media_query.dart:862-863`), else the style's
/// ratio, else Bevy's default.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) const fn effective_line_height(
    style: &CupertinoTextStyle,
    line_height_override: Option<f32>,
) -> LineHeight {
    match line_height_override {
        Some(factor) if factor.is_finite() && factor >= 0.0 => LineHeight::RelativeToFont(factor),
        _ => match style.resolved_line_height() {
            Some(line_height) => line_height,
            None => LineHeight::RelativeToFont(1.2),
        },
    }
}

/// Writes a dynamic colour binding and its resolved paint
/// (WP-26-5, CUP-F01/F02): returns whether either changed. Callers
/// pass the binding colour re-derived from the *effective* (scoped)
/// theme/style — never a spawn-time copy — so a scoped colour edit
/// repaints live labels.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) fn project_text_color(
    binding: &mut CupertinoTextColor,
    text_color: &mut TextColor,
    dynamic: CupertinoDynamicColor,
    theme: &CupertinoThemeData,
) -> bool {
    let resolved = theme.resolved_color(&dynamic);
    let changed = binding.0 != dynamic || text_color.0 != resolved;
    binding.0 = dynamic;
    text_color.0 = resolved;
    changed
}

/// Reconciles a label's decoration components with `style`
/// (WP-26-5, CUP-F01/F02 runtime half of
/// [`apply_text_style_decorations`]): inserts `line_height` (the
/// caller-resolved media-override-over-style ratio), the
/// `Underline`/`Strikethrough` components the decoration names
/// (removing the ones it no longer names), their colours when the
/// style carries a decoration colour, and the background colour.
/// Queued as commands because presence itself changes; font syncs
/// call it only on their gated passes.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) fn sync_text_style_decorations(
    commands: &mut Commands,
    entity: Entity,
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
    line_height: LineHeight,
) {
    let mut styled = commands.entity(entity);
    styled.try_insert(line_height);
    // A style carrying its own line-height ratio distributes that
    // height proportionally in Flutter (the engine default when no
    // `leadingDistribution` is set; Cupertino's explicit-height
    // styles — dialog title/content, menu styles — set none), so
    // the label rides the foundation proportional-leading shift
    // (issue #345). The media-query override above preserves the
    // style's distribution, hence the marker follows the style's
    // own ratio, not the resolved value.
    if style.resolved_line_height().is_some() {
        styled.try_insert(UiProportionalLeading);
    } else {
        styled.try_remove::<UiProportionalLeading>();
    }
    if style.decoration.is_underline() {
        styled.try_insert(Underline);
    } else {
        styled.try_remove::<Underline>();
    }
    if style.decoration.is_strikethrough() {
        styled.try_insert(Strikethrough);
    } else {
        styled.try_remove::<Strikethrough>();
    }
    if let Some(color) = style.resolved_decoration_color(theme) {
        styled.try_insert((UnderlineColor(color), StrikethroughColor(color)));
    } else {
        styled.try_remove::<UnderlineColor>();
        styled.try_remove::<StrikethroughColor>();
    }
    if let Some(background) = style.resolved_background_color(theme) {
        styled.try_insert(TextBackgroundColor(background));
    } else {
        styled.try_remove::<TextBackgroundColor>();
    }
}

/// Spawns a text node with a semantic colour binding.
pub(super) fn spawn_text(
    commands: &mut Commands,
    parent: Entity,
    content: &str,
    font_size: f32,
    weight: FontWeight,
    color: CupertinoDynamicColor,
    theme: &CupertinoThemeData,
) -> Entity {
    commands
        .spawn((
            Text::new(content),
            TextFont {
                font_size: FontSize::Px(font_size),
                weight,
                ..TextFont::default()
            },
            CupertinoTextColor(color),
            TextColor(theme.resolved_color(&color)),
            Node {
                flex_shrink: 0.0,
                ..Node::default()
            },
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id()
}

/// Applies a spawned text node's [`CupertinoTextStyle`] decorations (WP-8,
/// C-10; WP-24-7, CUP-F01).
///
/// It inserts:
/// - `LineHeight::RelativeToFont` when the style carries a valid ratio;
/// - the `Underline`/`Strikethrough` components its decoration names;
/// - their `UnderlineColor`/`StrikethroughColor` when a decoration colour is
///   set (resolved against `theme`, inserted independently of the stroke
///   like the foundation `UiText` decorations);
/// - `TextBackgroundColor` when a background colour is set.
///
/// A default style inserts nothing, so existing spawns keep their exact
/// component set. Shared by [`spawn_text_styled`] and the button label
/// spawn; the runtime font syncs reconcile the same components through
/// [`sync_text_style_decorations`] (WP-26-5), so a live style edit reaches
/// already-spawned labels instead of only new spawns.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) fn apply_text_style_decorations(
    commands: &mut Commands,
    entity: Entity,
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
) {
    let mut styled = commands.entity(entity);
    if let Some(line_height) = style.resolved_line_height() {
        styled.insert(line_height);
        // Explicit-height Cupertino styles are proportional in
        // Flutter (see `sync_text_style_decorations`); mark the
        // label for the foundation baseline shift (issue #345).
        styled.insert(UiProportionalLeading);
    }
    if style.decoration.is_underline() {
        styled.insert(Underline);
    }
    if style.decoration.is_strikethrough() {
        styled.insert(Strikethrough);
    }
    if let Some(color) = style.resolved_decoration_color(theme) {
        styled.insert((UnderlineColor(color), StrikethroughColor(color)));
    }
    if let Some(background) = style.resolved_background_color(theme) {
        styled.insert(TextBackgroundColor(background));
    }
}

/// Spawns a text node styled entirely by a [`CupertinoTextStyle`] (WP-8,
/// C-10; WP-24-7, CUP-F01, the standard style-driven spawn).
///
/// The style-driven sibling of [`spawn_text`]:
/// - the size derives from the style at the theme's effective text scale
///   (`theme.scaled_style_size`, Flutter's `textScaler.scale(fontSize)`,
///   `painting/text_scaler.dart:41-45`);
/// - the weight and letter tracking ride along;
/// - the colour binding is the style's resolved binding colour (foreground
///   paint over plain colour, falling back to `CupertinoColors::LABEL`, the
///   `style_color` fallback the navigation helpers already use for a
///   colourless style);
/// - the font handle, slant, OpenType features, and variable-font axes
///   project onto `TextFont.font` (a `FontSource::Handle`), `TextFont.style`,
///   `TextFont.font_features`, and `TextFont.font_variations`;
/// - the line-height ratio, decoration, decoration colours, and background
///   colour land as components via [`apply_text_style_decorations`].
///
/// A default style therefore spawns with the ambient font, Bevy's default
/// line height, and no decoration components: the scalar form plus its
/// `LetterSpacing`. Carried-but-unprojected fields (`wordSpacing`, `shadows`,
/// decoration style/thickness, see the `foundations::text_theme` module docs)
/// stay on the style value the caller holds.
pub(super) fn spawn_text_styled(
    commands: &mut Commands,
    parent: Entity,
    content: &str,
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
) -> Entity {
    let effective = effective_text_style(style, theme);
    spawn_text_styled_core(
        commands,
        parent,
        content,
        &effective,
        theme,
        theme.scaled_style_size(&effective),
        style_binding_color(&effective),
    )
}

/// Spawns a styled text node at a caller-derived size (WP-26-5, CUP-F01
/// adoption).
///
/// It has the [`spawn_text_styled`] facets, with the size taken verbatim:
/// the nav-clamp (`1.0..=1.235`), damped large-title, no-scaling, and
/// fixed-product sizes callers already derive. The colour binding comes from
/// `color`, so widget-owned colours such as secondary-label subtitles or the
/// destructive red keep their precedence, while slant, features, variations,
/// tracking, decorations, and the font handle ride the effective style.
/// Weight overrides ride a cloned style with `font_weight` adjusted by the
/// caller.
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) fn spawn_text_styled_with_size_and_color(
    commands: &mut Commands,
    parent: Entity,
    content: &str,
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
    font_size_px: f32,
    color: CupertinoDynamicColor,
) -> Entity {
    let effective = effective_text_style(style, theme);
    spawn_text_styled_core(
        commands,
        parent,
        content,
        &effective,
        theme,
        font_size_px,
        color,
    )
}

/// Spawns a styled text node at a caller-derived size with the
/// colour binding taken from the style (WP-26-5, CUP-F01 adoption
/// for the nav-clamped/damped spawns; see
/// [`spawn_text_styled_with_size_and_color`] for the colour-override
/// sibling).
#[allow(
    clippy::redundant_pub_crate,
    reason = "crate-visible helper shared across component groups"
)]
pub(crate) fn spawn_text_styled_with_size(
    commands: &mut Commands,
    parent: Entity,
    content: &str,
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
    font_size_px: f32,
) -> Entity {
    let effective = effective_text_style(style, theme);
    let color = style_binding_color(&effective);
    spawn_text_styled_core(
        commands,
        parent,
        content,
        &effective,
        theme,
        font_size_px,
        color,
    )
}

/// Shared core of the styled spawns: every facet comes from the
/// already-effective `style` (see [`effective_text_style`]); the
/// size and binding colour are the wrappers' resolved inputs.
fn spawn_text_styled_core(
    commands: &mut Commands,
    parent: Entity,
    content: &str,
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
    font_size_px: f32,
    color: CupertinoDynamicColor,
) -> Entity {
    let entity = commands
        .spawn((
            Text::new(content),
            TextFont {
                font: style.font_source(),
                font_size: FontSize::Px(font_size_px),
                weight: FontWeight(style.font_weight),
                style: style.font_style.unwrap_or_default(),
                font_features: style.font_features.clone().unwrap_or_default(),
                font_variations: style.resolved_font_variations(),
                ..TextFont::default()
            },
            LetterSpacing::Px(style.letter_spacing),
            CupertinoTextColor(color),
            TextColor(theme.resolved_color(&color)),
            Node {
                flex_shrink: 0.0,
                // Flutter clamps a paragraph to the height its parent
                // offers and paints from the top of the clamped box;
                // the 100% cap reproduces that under a centred,
                // height-constrained parent instead of centring the
                // overflowing natural line box.
                max_height: Val::Percent(100.0),
                ..Node::default()
            },
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id();
    apply_text_style_decorations(commands, entity, style, theme);
    entity
}

/// Spawn-time inputs shared by every icon-glyph spawn in this module,
/// resolved from the caller's size plus the theme's
/// [`CupertinoThemeData::icon_theme`] (WP-5, C-07/F-02; precedence
/// WP-28-1/CUP-F06).
struct IconGlyphStyle {
    /// Effective glyph size after Flutter's `size ?? iconTheme.size
    /// ?? fallback` resolution and the `apply_text_scaling` gate.
    font_size: f32,
    /// Variable-font axes from the icon theme (empty by default).
    font_variations: FontVariations,
    /// Colour carried by the runtime `CupertinoIconColor` binding:
    /// the explicit spawn colour when given, else the icon-theme
    /// colour, else the theme primary — with the icon-theme opacity
    /// baked in quadrant-wise.
    binding_color: CupertinoDynamicColor,
    /// The binding colour resolved against `theme` for the first frame.
    text_color: Color,
}

/// Resolves one [`IconGlyphStyle`] from an optional explicit size
/// and colour: size precedence is explicit size, then
/// `icon_theme.size`, then caller fallback
/// (`widgets/icon.dart:271`); colour precedence is explicit spawn
/// colour, then `icon_theme.color`, then theme primary
/// (Flutter's implied `IconTheme(primaryColor)`,
/// `cupertino/theme.dart:124-130`). The default (empty) icon theme
/// reproduces the caller's size and colour exactly.
fn resolve_icon_glyph_style(
    caller_size: f32,
    explicit_size: Option<f32>,
    explicit_color: Option<CupertinoDynamicColor>,
    theme: &CupertinoThemeData,
) -> IconGlyphStyle {
    let icon_theme = &theme.icon_theme;
    let dynamic = explicit_color.unwrap_or_else(|| icon_theme.color_or_primary(theme));
    let binding_color = icon_theme.dimmed_color(dynamic);
    IconGlyphStyle {
        font_size: icon_theme.resolved_size_with_explicit(explicit_size, caller_size, theme),
        font_variations: icon_theme.font_variations(),
        text_color: theme.resolved_color(&binding_color),
        binding_color,
    }
}

/// Shared core of [`spawn_icon_text`] and [`spawn_icon_text_themed`].
#[allow(
    clippy::too_many_arguments,
    reason = "one icon spawn: parent/icon/size inputs plus explicit size/colour options and the theme snapshot"
)]
fn spawn_typed_icon_glyph(
    commands: &mut Commands,
    parent: Entity,
    icon: CupertinoIcon,
    caller_size: f32,
    explicit_size: Option<f32>,
    explicit_color: Option<CupertinoDynamicColor>,
    theme: &CupertinoThemeData,
) -> Entity {
    let style = resolve_icon_glyph_style(caller_size, explicit_size, explicit_color, theme);
    commands
        .spawn((
            Text::new(icon.glyph()),
            TextFont {
                font_size: FontSize::Px(style.font_size),
                font_variations: style.font_variations,
                ..TextFont::default()
            },
            CupertinoIconGlyph(icon),
            CupertinoIconThemeBinding::new(explicit_size, caller_size, explicit_color),
            CupertinoIconColor(style.binding_color),
            TextColor(style.text_color),
            Node {
                flex_shrink: 0.0,
                ..Node::default()
            },
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a Cupertino icon glyph with a semantic icon-colour binding.
///
/// The explicit `color` always owns the binding and the explicit
/// `font_size` always wins over `icon_theme.size` (Flutter's
/// `size ?? iconTheme.size`, WP-28-1/CUP-F06); the theme's
/// `icon_theme` still applies opacity dimming, variable-font axes,
/// and the text-scaling gate. With the default empty icon theme
/// the spawn is identical to the pre-theme form, and the stamped
/// [`CupertinoIconThemeBinding`] keeps later theme edits live.
pub(super) fn spawn_icon_text(
    commands: &mut Commands,
    parent: Entity,
    icon: CupertinoIcon,
    font_size: f32,
    color: CupertinoDynamicColor,
    theme: &CupertinoThemeData,
) -> Entity {
    spawn_typed_icon_glyph(
        commands,
        parent,
        icon,
        font_size,
        Some(font_size),
        Some(color),
        theme,
    )
}

/// Spawns a Cupertino icon glyph themed entirely from `theme` (WP-5):
/// no explicit colour or size, so the binding resolves
/// `icon_theme.color` when set and the theme's primary colour
/// otherwise (Flutter's implied `IconTheme(primaryColor)`,
/// `cupertino/theme.dart:124-130`), and the size resolves
/// `icon_theme.size` over the caller's fallback size, with axes,
/// opacity, and text-scaling applied as in [`spawn_icon_text`].
#[allow(
    dead_code,
    reason = "theme-driven spawn surface (WP-5): widgets pass explicit colours today, so the themed path is exercised by unit tests until a widget adopts it"
)]
pub(super) fn spawn_icon_text_themed(
    commands: &mut Commands,
    parent: Entity,
    icon: CupertinoIcon,
    font_size: f32,
    theme: &CupertinoThemeData,
) -> Entity {
    spawn_typed_icon_glyph(commands, parent, icon, font_size, None, None, theme)
}

/// Shared core of [`spawn_named_icon_text`] and
/// [`spawn_named_icon_text_themed`].
#[allow(
    clippy::too_many_arguments,
    reason = "one named icon spawn: parent/name/size inputs plus explicit size/colour options and the theme snapshot"
)]
fn spawn_named_icon_glyph(
    commands: &mut Commands,
    parent: Entity,
    name: &str,
    caller_size: f32,
    explicit_size: Option<f32>,
    explicit_color: Option<CupertinoDynamicColor>,
    theme: &CupertinoThemeData,
) -> Entity {
    let glyph = CupertinoIcon::glyph_for_name(name).unwrap_or(FOUNDATION_FALLBACK_GLYPH);
    let style = resolve_icon_glyph_style(caller_size, explicit_size, explicit_color, theme);
    commands
        .spawn((
            Text::new(glyph),
            TextFont {
                font_size: FontSize::Px(style.font_size),
                font_variations: style.font_variations,
                ..TextFont::default()
            },
            UiIconMarker {
                name: name.to_owned(),
            },
            CupertinoIconThemeBinding::new(explicit_size, caller_size, explicit_color),
            CupertinoIconColor(style.binding_color),
            TextColor(style.text_color),
            Node {
                flex_shrink: 0.0,
                ..Node::default()
            },
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a Cupertino icon glyph by catalog name with a semantic icon-colour
/// binding (WP-4/C-04).
///
/// The name resolves through the generated catalog
/// ([`CupertinoIcon::glyph_for_name`], Flutter field names such as
/// `"umbrella_fill"` plus the curated legacy names) and is carried on the
/// entity as a foundation [`UiIconMarker`], so the shared `UiIconRegistry`
/// remains the runtime source for the glyph. Unknown names spawn with the
/// foundation fallback glyph.
///
/// Unlike the typed [`spawn_icon_text`] path, the named path is **not**
/// mirrored under RTL at runtime: the host selects the direction-specific
/// name explicitly (for example `"left_chevron"` vs. `"right_chevron"`). The
/// theme's `icon_theme` applies exactly as in [`spawn_icon_text`] (explicit
/// `color` and size own their precedence; opacity, axes, and the scaling gate
/// come from the theme).
pub(super) fn spawn_named_icon_text(
    commands: &mut Commands,
    parent: Entity,
    name: &str,
    font_size: f32,
    color: CupertinoDynamicColor,
    theme: &CupertinoThemeData,
) -> Entity {
    spawn_named_icon_glyph(
        commands,
        parent,
        name,
        font_size,
        Some(font_size),
        Some(color),
        theme,
    )
}

/// Spawns a catalog-named icon glyph themed entirely from `theme`
/// (WP-5): the named counterpart of [`spawn_icon_text_themed`], for
/// hosts driving icons by catalog name with no per-spawn colour.
#[allow(
    dead_code,
    reason = "theme-driven spawn surface (WP-5): widgets pass explicit colours today, so the themed path is exercised by unit tests until a widget adopts it"
)]
pub(super) fn spawn_named_icon_text_themed(
    commands: &mut Commands,
    parent: Entity,
    name: &str,
    font_size: f32,
    theme: &CupertinoThemeData,
) -> Entity {
    spawn_named_icon_glyph(commands, parent, name, font_size, None, None, theme)
}

#[cfg(test)]
mod tests {
    use bevy::app::{App, Update};
    use bevy::ecs::change_detection::{DetectChanges, Ref};
    use bevy::ecs::component::Component;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::lifecycle::RemovedComponents;
    use bevy::ecs::query::{Changed, With};
    use bevy::ecs::resource::Resource;
    use bevy::ecs::system::{Query, Res, ResMut};
    use bevy_ui_foundation::{MediaQueryData, TextScaler};

    use super::{TextScaleInputs, resolved_theme_text_scale, text_scale_inputs_dirty};
    use crate::foundations::colors::CupertinoThemeScope;
    use crate::foundations::text_scaler::CupertinoTextScaler;
    use crate::foundations::theme::CupertinoThemeData;

    /// Marker for entities whose resolved scale the probe system records.
    #[derive(Component)]
    struct ScaleProbe;

    /// Scratch cell the probe system writes the resolved factor into.
    #[derive(Component)]
    struct ResolvedScale(f32);

    /// Scratch cell recording the scoped text/icon/direction axes a
    /// probe resolves for its entity (WP-24-7, CUP-F02).
    #[derive(Component)]
    struct ScopedAxes {
        action_size: f32,
        icon_size: f32,
        rtl: bool,
    }

    fn probe_scoped_axes_system(
        theme: Res<CupertinoThemeData>,
        mut inputs: TextScaleInputs<'_, '_>,
        mut probes: Query<(Entity, &mut ScopedAxes), With<ScaleProbe>>,
    ) {
        let _ = inputs.dirty(theme.is_changed(), Some(theme.effective_text_scale()));
        for (entity, mut axes) in &mut probes {
            axes.action_size = inputs.text_theme_for(entity, &theme).action.font_size;
            axes.icon_size = inputs
                .icon_theme_for(entity, &theme)
                .size
                .unwrap_or(f32::NAN);
            axes.rtl = inputs.direction_for(entity, &theme).is_rtl();
        }
    }

    fn probe_scale_system(
        theme: Res<CupertinoThemeData>,
        media: Option<Res<MediaQueryData>>,
        theme_scopes: Query<&CupertinoThemeScope>,
        scalers: Query<&TextScaler>,
        parents: Query<&ChildOf>,
        mut probes: Query<(Entity, &mut ResolvedScale), With<ScaleProbe>>,
    ) {
        for (entity, mut resolved) in &mut probes {
            resolved.0 = resolved_theme_text_scale(
                entity,
                &theme,
                &theme_scopes,
                &scalers,
                &parents,
                media.as_deref(),
            );
        }
    }

    fn resolved_scale(app: &App, entity: Entity) -> f32 {
        app.world()
            .get::<ResolvedScale>(entity)
            .map_or(f32::NAN, |resolved| resolved.0)
    }

    #[test]
    fn resolved_theme_text_scale_covers_subtree_scalers_and_theme_scopes() {
        // Flutter `widgets/media_query.dart` (`textScaler` from the
        // view) + `painting/text_scaler.dart:20-45`: a subtree scaler
        // replaces the inherited (global/theme) factor — `noScaling`
        // (`:32`) restores 1.0, a clamp (`:62-75`) narrows it — and a
        // `CupertinoTheme` subtree snapshot supplies the inherited
        // factor its descendants resolve against instead of the
        // global resource.
        let mut app = App::new();
        app.insert_resource(CupertinoThemeData::default().with_text_scale(2.0))
            .add_systems(Update, probe_scale_system);
        let world = app.world_mut();

        let plain = world.spawn((ScaleProbe, ResolvedScale(0.0))).id();

        let no_scaling_parent = world.spawn(TextScaler::no_scaling()).id();
        let held = world
            .spawn((ScaleProbe, ResolvedScale(0.0), ChildOf(no_scaling_parent)))
            .id();

        // Nav-bar clamp shape (`cupertino/nav_bar.dart` clamps the
        // ambient scaler to `1.0..=1.235`): the parent carries the
        // converted legacy `Clamped` scaler.
        let clamped_parent = world
            .spawn(TextScaler::from(CupertinoTextScaler::Clamped {
                min: 1.0,
                max: 1.235,
            }))
            .id();
        let clamped = world
            .spawn((ScaleProbe, ResolvedScale(0.0), ChildOf(clamped_parent)))
            .id();

        // Theme-scope snapshot (1.5) is the inherited factor; the
        // global 2.0 must not leak in.
        let scope_parent = world
            .spawn(CupertinoThemeScope::new(
                CupertinoThemeData::default().with_text_scale(1.5),
            ))
            .id();
        let scoped = world
            .spawn((ScaleProbe, ResolvedScale(0.0), ChildOf(scope_parent)))
            .id();
        let self_scoped = world
            .spawn((
                ScaleProbe,
                ResolvedScale(0.0),
                CupertinoThemeScope::new(CupertinoThemeData::default().with_text_scale(1.5)),
            ))
            .id();

        // A `noScaling` scaler below the scope still replaces the
        // scope's inherited factor.
        let scoped_no_scaling_parent = world
            .spawn((TextScaler::no_scaling(), ChildOf(scope_parent)))
            .id();
        let scoped_held = world
            .spawn((
                ScaleProbe,
                ResolvedScale(0.0),
                ChildOf(scoped_no_scaling_parent),
            ))
            .id();

        // A low scope snapshot (0.8) feeds the clamp *inner*: the
        // floor 1.0 wins, where the global 2.0 would have capped at
        // 1.235 instead — proving the snapshot is the inherited
        // factor the scaler resolves against.
        let low_scope_parent = world
            .spawn(CupertinoThemeScope::new(
                CupertinoThemeData::default().with_text_scale(0.8),
            ))
            .id();
        let low_clamped_parent = world
            .spawn((
                TextScaler::from(CupertinoTextScaler::Clamped {
                    min: 1.0,
                    max: 1.235,
                }),
                ChildOf(low_scope_parent),
            ))
            .id();
        let low_clamped = world
            .spawn((ScaleProbe, ResolvedScale(0.0), ChildOf(low_clamped_parent)))
            .id();

        app.update();

        assert_eq!(resolved_scale(&app, plain), 2.0);
        assert_eq!(resolved_scale(&app, held), 1.0);
        assert_eq!(resolved_scale(&app, clamped), 1.235);
        assert_eq!(resolved_scale(&app, scoped), 1.5);
        assert_eq!(resolved_scale(&app, self_scoped), 1.5);
        assert_eq!(resolved_scale(&app, scoped_held), 1.0);
        assert_eq!(resolved_scale(&app, low_clamped), 1.0);
    }

    /// Records one `text_scale_inputs_dirty` verdict per run.
    #[derive(Resource, Default)]
    struct DirtyProbe {
        values: Vec<bool>,
    }

    fn probe_dirty_system(
        theme: Res<CupertinoThemeData>,
        media: Option<Res<MediaQueryData>>,
        scalers: Query<(), Changed<TextScaler>>,
        theme_scopes: Query<Ref<CupertinoThemeScope>>,
        mut removed_scalers: RemovedComponents<TextScaler>,
        mut removed_theme_scopes: RemovedComponents<CupertinoThemeScope>,
        mut probe: ResMut<DirtyProbe>,
    ) {
        let scopes_changed = theme_scopes
            .iter()
            .any(|scope| scope.is_added() || scope.is_changed());
        let scalers_changed = scalers.iter().next().is_some();
        let removed_count = removed_scalers.read().count() + removed_theme_scopes.read().count();
        let media_changed = media.as_ref().is_some_and(Res::is_changed);
        probe.values.push(text_scale_inputs_dirty(
            theme.is_changed(),
            scalers_changed,
            scopes_changed,
            media_changed,
            removed_count,
        ));
    }

    #[test]
    fn text_scale_inputs_dirty_tracks_theme_scaler_and_scope_edits() {
        // The WP-3 font-sync gate: every input edit (theme change,
        // scaler add/change/remove, scope add/change/remove) dues
        // exactly the next run; idle runs stay clean.
        let mut app = App::new();
        app.insert_resource(CupertinoThemeData::default())
            .init_resource::<DirtyProbe>()
            .add_systems(Update, probe_dirty_system);
        // Warm up (first run sees the fresh theme resource as
        // changed), then start recording from a settled state.
        app.update();
        app.world_mut().resource_mut::<DirtyProbe>().values.clear();

        app.update();
        let scaler_parent = app.world_mut().spawn(TextScaler::linear(2.0)).id();
        app.update();
        app.update();
        if let Some(mut scaler) = app.world_mut().get_mut::<TextScaler>(scaler_parent) {
            *scaler = TextScaler::linear(3.0);
        }
        app.update();
        app.update();
        app.world_mut()
            .entity_mut(scaler_parent)
            .remove::<TextScaler>();
        app.update();
        app.update();

        let scope_parent = app.world_mut().spawn(()).id();
        app.world_mut()
            .entity_mut(scope_parent)
            .insert(CupertinoThemeScope::new(
                CupertinoThemeData::default().with_text_scale(1.5),
            ));
        app.update();
        app.update();
        if let Some(mut scope) = app.world_mut().get_mut::<CupertinoThemeScope>(scope_parent) {
            scope.0.text_scale = 0.9;
        }
        app.update();
        app.update();
        app.world_mut()
            .entity_mut(scope_parent)
            .remove::<CupertinoThemeScope>();
        app.update();
        app.update();

        // A bare theme edit dues the gate on its own.
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .text_scale = 1.25;
        app.update();
        app.update();

        // A media-query insert dues the gate on its own (CUP-03).
        app.insert_resource(MediaQueryData::default());
        app.update();
        app.update();

        let expected = vec![
            false, true, false, true, false, true, false, true, false, true, false, true, false,
            true, false, true, false,
        ];
        assert_eq!(app.world().resource::<DirtyProbe>().values, expected);
    }

    #[test]
    fn spawn_named_icon_text_resolves_catalog_names() {
        // WP-4/C-04: the named spawn resolves generated-catalog names
        // beyond the typed subset (`umbrella_fill`, `U+F889` in
        // Flutter `icons.dart`) and the curated legacy names (`edit`),
        // carries the name as a foundation `UiIconMarker`, and falls
        // back to the foundation fallback glyph for unknown names.
        use bevy::ui::widget::Text;
        use bevy_ui_foundation::{FALLBACK_GLYPH, UiIconMarker};

        use super::spawn_named_icon_text;
        use crate::foundations::colors::CupertinoColors;
        use crate::foundations::icons::CupertinoIcon;

        let mut app = App::new();
        let theme = CupertinoThemeData::default();
        let (known, legacy, unknown) = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn_empty().id();
            let known = spawn_named_icon_text(
                &mut commands,
                parent,
                "umbrella_fill",
                20.0,
                CupertinoColors::LABEL,
                &theme,
            );
            let legacy = spawn_named_icon_text(
                &mut commands,
                parent,
                "edit",
                20.0,
                CupertinoColors::LABEL,
                &theme,
            );
            let unknown = spawn_named_icon_text(
                &mut commands,
                parent,
                "definitely_not_a_cupertino_icon",
                20.0,
                CupertinoColors::LABEL,
                &theme,
            );
            (known, legacy, unknown)
        };
        app.world_mut().flush();

        let text_of = |entity: Entity| {
            app.world()
                .get::<Text>(entity)
                .map_or_else(String::new, |text| text.0.clone())
        };
        assert_eq!(text_of(known), "\u{f889}");
        assert_eq!(text_of(legacy), CupertinoIcon::Edit.glyph());
        assert_eq!(text_of(unknown), FALLBACK_GLYPH);
        assert!(
            app.world()
                .get::<UiIconMarker>(known)
                .is_some_and(|marker| marker.name == "umbrella_fill")
        );
    }

    #[test]
    fn spawn_icon_text_default_theme_matches_the_legacy_spawn() {
        // WP-5/C-07 acceptance (default null-change): with the empty
        // default icon theme, the spawn carries the caller's size and
        // colour exactly as before `CupertinoIconThemeData` existed —
        // no font variations, no dimming.
        use bevy::text::{FontSize, FontVariations, TextFont};

        use super::spawn_icon_text;
        use crate::foundations::colors::CupertinoColors;
        use crate::foundations::icons::CupertinoIcon;
        use crate::foundations::theme::{CupertinoIconColor, CupertinoThemeData};

        let mut app = App::new();
        let theme = CupertinoThemeData::default();
        let icon = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn_empty().id();
            spawn_icon_text(
                &mut commands,
                parent,
                CupertinoIcon::Plus,
                20.0,
                CupertinoColors::LABEL,
                &theme,
            )
        };
        app.world_mut().flush();

        assert_eq!(
            app.world().get::<TextFont>(icon).map(|f| f.font_size),
            Some(FontSize::Px(20.0))
        );
        assert_eq!(
            app.world()
                .get::<TextFont>(icon)
                .map(|f| f.font_variations.clone()),
            Some(FontVariations::default())
        );
        assert_eq!(
            app.world().get::<CupertinoIconColor>(icon).map(|c| c.0),
            Some(CupertinoColors::LABEL)
        );
        assert_eq!(
            app.world().get::<bevy::text::TextColor>(icon).map(|c| c.0),
            Some(theme.resolved_color(&CupertinoColors::LABEL))
        );
    }

    #[test]
    fn spawn_icon_text_applies_icon_theme_with_explicit_colour_precedence() {
        // WP-5/CUP-07 + WP-28-1/CUP-F06: at theme scale 2.0, an icon
        // theme with size 18, opacity 0.5, and FILL/wght axes does
        // NOT override the explicit caller size (Flutter
        // `size ?? iconTheme.size`, `widgets/icon.dart:267-274`),
        // bakes the opacity into the binding colour quadrant-wise,
        // and still loses the colour to the explicit spawn colour
        // (precedence: explicit > `icon_theme.color` > primary,
        // `cupertino/theme.dart:124-130`).
        use bevy::text::{FontSize, FontVariationTag, FontVariations, TextFont};

        use super::spawn_icon_text;
        use crate::foundations::colors::CupertinoColors;
        use crate::foundations::icon_theme::CupertinoIconThemeData;
        use crate::foundations::icons::{CupertinoIcon, CupertinoIconThemeBinding};
        use crate::foundations::theme::{CupertinoIconColor, CupertinoThemeData};

        let mut app = App::new();
        let theme = CupertinoThemeData::default()
            .with_text_scale(2.0)
            .with_icon_theme(
                CupertinoIconThemeData::default()
                    .with_size(18.0)
                    .with_opacity(0.5)
                    .with_color(CupertinoColors::SYSTEM_RED)
                    .with_fill(1.0)
                    .with_weight(700.0),
            );
        let icon = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn_empty().id();
            spawn_icon_text(
                &mut commands,
                parent,
                CupertinoIcon::Plus,
                20.0,
                CupertinoColors::LABEL,
                &theme,
            )
        };
        app.world_mut().flush();

        assert_eq!(
            app.world().get::<TextFont>(icon).map(|f| f.font_size),
            Some(FontSize::Px(20.0)),
            "the explicit caller size wins over icon_theme.size (CUP-F06)"
        );
        assert!(
            app.world().get::<CupertinoIconThemeBinding>(icon).is_some(),
            "the spawn carries the live binding"
        );
        assert_eq!(
            app.world()
                .get::<TextFont>(icon)
                .map(|f| f.font_variations.clone()),
            Some(
                FontVariations::builder()
                    .set(FontVariationTag::new(b"FILL"), 1.0)
                    .set(FontVariationTag::WEIGHT, 700.0)
                    .build()
            ),
            "set axes land on TextFont.font_variations"
        );
        let dimmed = CupertinoColors::LABEL.scaled_alpha(0.5);
        assert_eq!(
            app.world().get::<CupertinoIconColor>(icon).map(|c| c.0),
            Some(dimmed),
            "explicit colour wins over icon_theme.color, opacity baked in"
        );
        assert_eq!(
            app.world().get::<bevy::text::TextColor>(icon).map(|c| c.0),
            Some(theme.resolved_color(&dimmed))
        );
    }

    #[test]
    fn spawn_icon_text_themed_falls_back_and_scales_by_theme_gate() {
        // WP-5: the themed helpers take no explicit colour, so the
        // binding falls back icon-theme colour -> primary; the named
        // themed path shares the same resolution. And
        // `applyTextScaling` (Flutter `widgets/icon.dart:267-274`)
        // multiplies the caller size by the theme scale only when set.
        use bevy::text::{FontSize, TextFont};

        use super::{spawn_icon_text, spawn_icon_text_themed, spawn_named_icon_text_themed};
        use crate::foundations::colors::CupertinoColors;
        use crate::foundations::icon_theme::CupertinoIconThemeData;
        use crate::foundations::icons::CupertinoIcon;
        use crate::foundations::theme::{CupertinoIconColor, CupertinoThemeData};

        let mut app = App::new();
        let plain_theme = CupertinoThemeData::default();
        let red_theme = CupertinoThemeData::default().with_icon_theme(
            CupertinoIconThemeData::default().with_color(CupertinoColors::SYSTEM_RED),
        );
        let scaling_theme = CupertinoThemeData::default()
            .with_text_scale(2.0)
            .with_icon_theme(CupertinoIconThemeData::default().with_apply_text_scaling(true));
        let held_theme = CupertinoThemeData::default()
            .with_text_scale(2.0)
            .with_icon_theme(CupertinoIconThemeData::default().with_size(12.0));

        let (primary_fallback, red_fallback, named_fallback, scaled, held, explicit) = {
            let mut commands = app.world_mut().commands();
            let p = commands.spawn_empty().id();
            (
                spawn_icon_text_themed(&mut commands, p, CupertinoIcon::Plus, 20.0, &plain_theme),
                spawn_icon_text_themed(&mut commands, p, CupertinoIcon::Plus, 20.0, &red_theme),
                spawn_named_icon_text_themed(&mut commands, p, "umbrella_fill", 20.0, &held_theme),
                spawn_icon_text(
                    &mut commands,
                    p,
                    CupertinoIcon::Plus,
                    20.0,
                    CupertinoColors::LABEL,
                    &scaling_theme,
                ),
                spawn_icon_text(
                    &mut commands,
                    p,
                    CupertinoIcon::Plus,
                    20.0,
                    CupertinoColors::LABEL,
                    &held_theme,
                ),
                spawn_icon_text(
                    &mut commands,
                    p,
                    CupertinoIcon::Plus,
                    20.0,
                    CupertinoColors::LABEL,
                    &red_theme,
                ),
            )
        };
        app.world_mut().flush();

        let binding = |entity: Entity| app.world().get::<CupertinoIconColor>(entity).map(|c| c.0);
        let font_px = |entity: Entity| {
            app.world()
                .get::<TextFont>(entity)
                .map(|font| font.font_size)
        };
        assert_eq!(
            binding(primary_fallback),
            Some(CupertinoColors::ACTIVE_BLUE),
            "no icon-theme colour falls back to the primary (theme.dart:124-130)"
        );
        assert_eq!(binding(red_fallback), Some(CupertinoColors::SYSTEM_RED));
        assert_eq!(
            binding(named_fallback),
            Some(CupertinoColors::ACTIVE_BLUE),
            "named themed path shares the primary fallback"
        );
        assert_eq!(font_px(named_fallback), Some(FontSize::Px(12.0)));
        assert_eq!(
            binding(explicit),
            Some(CupertinoColors::LABEL),
            "explicit spawn colour still wins in the themed theme"
        );
        assert_eq!(
            font_px(scaled),
            Some(FontSize::Px(40.0)),
            "applyTextScaling=true multiplies 20 by the theme scale 2.0"
        );
        assert_eq!(
            font_px(held),
            Some(FontSize::Px(20.0)),
            "the explicit spawn size wins over the theme size (CUP-F06), unscaled by default"
        );
    }

    #[test]
    fn spawn_text_styled_projects_font_line_height_and_decoration() {
        // WP-8/C-10 acceptance: a styled spawn carries the style's font
        // handle on `TextFont.font` (Flutter's `fontFamily`,
        // `cupertino/text_theme.dart:19-26`), its ratio as
        // `LineHeight::RelativeToFont` (`TextStyle.height`), and its
        // decoration as Bevy `Underline`/`Strikethrough` components;
        // the size is the style's base at the theme scale. A default
        // style keeps the ambient font and gains no extra components.
        use bevy::asset::Handle;
        use bevy::text::{
            Font, FontSize, FontSource, LetterSpacing, LineHeight, Strikethrough, TextFont,
            Underline,
        };
        use bevy::ui::widget::Text;
        use bevy_ui_foundation::UiProportionalLeading;

        use super::spawn_text_styled;
        use crate::foundations::colors::CupertinoColors;
        use crate::foundations::text_theme::CupertinoTextDecoration;
        use crate::foundations::theme::{CupertinoTextStyle, CupertinoThemeData};

        let mut app = App::new();
        let theme = CupertinoThemeData::default().with_text_scale(2.0);
        let handle: Handle<Font> = Handle::default();
        let styled_style = CupertinoTextStyle::new(17.0, 600, -0.41)
            .with_font_family(handle.clone())
            .with_line_height(1.5)
            .with_decoration(CupertinoTextDecoration::Both);
        let (styled, plain) = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn_empty().id();
            (
                spawn_text_styled(&mut commands, parent, "Styled", &styled_style, &theme),
                spawn_text_styled(
                    &mut commands,
                    parent,
                    "Plain",
                    &CupertinoTextStyle::default(),
                    &theme,
                ),
            )
        };
        app.world_mut().flush();

        assert_eq!(
            app.world().get::<Text>(styled).map(|text| text.0.as_str()),
            Some("Styled")
        );
        assert_eq!(
            app.world()
                .get::<TextFont>(styled)
                .map(|font| font.font.clone()),
            Some(FontSource::Handle(handle))
        );
        assert_eq!(
            app.world()
                .get::<TextFont>(styled)
                .map(|font| font.font_size),
            Some(FontSize::Px(34.0)),
            "17 at theme scale 2.0"
        );
        assert_eq!(
            app.world().get::<LetterSpacing>(styled).copied(),
            Some(LetterSpacing::Px(-0.41))
        );
        assert_eq!(
            app.world().get::<LineHeight>(styled).copied(),
            Some(LineHeight::RelativeToFont(1.5))
        );
        assert!(app.world().get::<Underline>(styled).is_some());
        assert!(app.world().get::<Strikethrough>(styled).is_some());
        // An explicit-height style is proportional in Flutter
        // (issue #345): only the styled label carries the marker.
        assert!(
            app.world().get::<UiProportionalLeading>(styled).is_some(),
            "explicit-ratio style must mark proportional leading"
        );
        assert!(
            app.world().get::<UiProportionalLeading>(plain).is_none(),
            "height-less default style stays even"
        );

        assert_eq!(
            app.world()
                .get::<TextFont>(plain)
                .map(|font| font.font.clone()),
            Some(FontSource::default())
        );
        // No style ratio attached: Bevy's required-component default
        // line height stands (`Text` requires `LineHeight`, default
        // `RelativeToFont(1.2)`).
        assert_eq!(
            app.world().get::<LineHeight>(plain).copied(),
            Some(LineHeight::default())
        );
        assert!(app.world().get::<Underline>(plain).is_none());
        assert!(app.world().get::<Strikethrough>(plain).is_none());
        // The colourless default style binds the label fallback colour.
        assert_eq!(
            app.world()
                .get::<crate::foundations::theme::CupertinoTextColor>(plain)
                .map(|binding| binding.0),
            Some(CupertinoColors::LABEL)
        );
    }

    #[test]
    fn spawn_text_styled_projects_slant_features_variations_and_colours() {
        // WP-24-7/CUP-F01: the remaining core fields project at spawn —
        // `fontStyle` onto `TextFont.style`, `fontFeatures` onto
        // `TextFont.font_features`, `fontVariations` onto
        // `TextFont.font_variations`, `backgroundColor` onto
        // `TextBackgroundColor`, and `decorationColor` onto both stroke
        // colours (Flutter `painting/text_style.dart:632,558,735,820-845`).
        // A default style projects none of them (upright face, empty
        // features/variations, no background/colour components).
        use bevy::text::{
            FontFeatureTag, FontFeatures, FontStyle, FontVariationTag, FontVariations,
            StrikethroughColor, TextBackgroundColor, TextFont, UnderlineColor,
        };

        use super::spawn_text_styled;
        use crate::foundations::colors::CupertinoColors;
        use crate::foundations::text_theme::CupertinoTextDecoration;
        use crate::foundations::theme::{CupertinoTextStyle, CupertinoThemeData};

        let mut app = App::new();
        let theme = CupertinoThemeData::default();
        let features = FontFeatures::builder()
            .enable(FontFeatureTag::TABULAR_FIGURES)
            .build();
        let variations = FontVariations::builder()
            .set(FontVariationTag::WEIGHT, 700.0)
            .build();
        let styled_style = CupertinoTextStyle::new(17.0, 400, -0.41)
            .with_decoration(CupertinoTextDecoration::Both)
            .with_font_style(FontStyle::Italic)
            .with_font_features(features.clone())
            .with_font_variations(variations.clone())
            .with_background_color(CupertinoColors::SYSTEM_BLUE)
            .with_decoration_color(CupertinoColors::SYSTEM_RED);
        let (styled, plain) = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn_empty().id();
            (
                spawn_text_styled(&mut commands, parent, "Styled", &styled_style, &theme),
                spawn_text_styled(
                    &mut commands,
                    parent,
                    "Plain",
                    &CupertinoTextStyle::default(),
                    &theme,
                ),
            )
        };
        app.world_mut().flush();

        assert_eq!(
            app.world().get::<TextFont>(styled).map(|font| font.style),
            Some(FontStyle::Italic),
            "fontStyle projects onto TextFont.style"
        );
        assert_eq!(
            app.world()
                .get::<TextFont>(styled)
                .map(|font| font.font_features.clone()),
            Some(features)
        );
        assert_eq!(
            app.world()
                .get::<TextFont>(styled)
                .map(|font| font.font_variations.clone()),
            Some(variations)
        );
        assert_eq!(
            app.world().get::<TextBackgroundColor>(styled).copied(),
            Some(TextBackgroundColor(
                theme.resolved_color(&CupertinoColors::SYSTEM_BLUE)
            )),
            "backgroundColor projects"
        );
        let decoration = theme.resolved_color(&CupertinoColors::SYSTEM_RED);
        assert_eq!(
            app.world().get::<UnderlineColor>(styled).copied(),
            Some(UnderlineColor(decoration)),
            "decorationColor projects to both strokes"
        );
        assert_eq!(
            app.world().get::<StrikethroughColor>(styled).copied(),
            Some(StrikethroughColor(decoration))
        );

        assert_eq!(
            app.world().get::<TextFont>(plain).map(|font| font.style),
            Some(FontStyle::Normal)
        );
        assert_eq!(
            app.world()
                .get::<TextFont>(plain)
                .map(|font| font.font_variations.clone()),
            Some(FontVariations::default())
        );
        assert!(app.world().get::<TextBackgroundColor>(plain).is_none());
        assert!(app.world().get::<UnderlineColor>(plain).is_none());
    }

    #[test]
    fn resolved_scale_media_query_drives_only_when_not_identity() {
        // CUP-03 + CUP-T01: a driven foundation media-query scaler
        // (Flutter `MediaQueryData.textScaler`,
        // `media_query.dart:222`) resolves against the inherited
        // factor — the scope snapshot's under a scope (a nested
        // `CupertinoTheme` carries no text-scale field,
        // `cupertino/theme.dart:179-197`, so the `MediaQuery`
        // scaler flows in regardless; its `Linear` shape replaces
        // the scope factor). The identity default (`Linear(1.0)`)
        // is treated as not driven, so the inherited factor
        // stands. A subtree `noScaling` scaler still replaces both.
        fn media_app(media: MediaQueryData) -> App {
            let mut app = App::new();
            app.insert_resource(CupertinoThemeData::default().with_text_scale(2.0))
                .insert_resource(media)
                .add_systems(Update, probe_scale_system);
            app
        }

        // Driven Linear media scaler replaces the theme factor.
        let mut app =
            media_app(MediaQueryData::default().with_text_scaler(TextScaler::linear(3.0)));
        let plain = app.world_mut().spawn((ScaleProbe, ResolvedScale(0.0))).id();
        let no_scaling_parent = app.world_mut().spawn(TextScaler::no_scaling()).id();
        let held = app
            .world_mut()
            .spawn((ScaleProbe, ResolvedScale(0.0), ChildOf(no_scaling_parent)))
            .id();
        let scope_parent = app
            .world_mut()
            .spawn(CupertinoThemeScope::new(
                CupertinoThemeData::default().with_text_scale(1.5),
            ))
            .id();
        let scoped = app
            .world_mut()
            .spawn((ScaleProbe, ResolvedScale(0.0), ChildOf(scope_parent)))
            .id();
        app.update();
        assert_eq!(resolved_scale(&app, plain), 3.0, "driven media scaler wins");
        assert_eq!(
            resolved_scale(&app, held),
            1.0,
            "subtree noScaling replaces it"
        );
        assert_eq!(
            resolved_scale(&app, scoped),
            3.0,
            "the driven media `Linear(3.0)` replaces the scope factor (CUP-T01)"
        );

        // Identity media default: the theme factor stands.
        let mut app = media_app(MediaQueryData::default());
        let plain = app.world_mut().spawn((ScaleProbe, ResolvedScale(0.0))).id();
        app.update();
        assert_eq!(resolved_scale(&app, plain), 2.0, "theme factor stands");

        // A pass-through media clamp narrows the theme factor
        // (Flutter `TextScaler.clamp`, `text_scaler.dart:62-75`).
        let mut app = media_app(MediaQueryData::default().with_text_scaler(TextScaler::from(
            CupertinoTextScaler::Clamped {
                min: 1.0,
                max: 1.235,
            },
        )));
        let plain = app.world_mut().spawn((ScaleProbe, ResolvedScale(0.0))).id();
        app.update();
        assert_eq!(
            resolved_scale(&app, plain),
            1.235,
            "media clamp narrows theme"
        );
    }

    #[test]
    fn resolved_scale_media_query_applies_under_theme_scopes() {
        // CUP-T01: Flutter's `CupertinoThemeData` has no text-scale
        // field (`cupertino/theme.dart:179-197`), so the
        // `MediaQueryData.textScaler` (`widgets/media_query.dart:222`,
        // read via `MediaQuery.textScalerOf(context).scale(...)`,
        // `widgets/icon.dart:271-273`) flows into scoped subtrees
        // too. The scope's `text_scale` is only the inherited base:
        // pass-through clamps narrow it, `Custom` maps it, and
        // replacing shapes (`Linear`/`NoScaling`) ignore it — and a
        // nearer subtree `TextScaler` still replaces the result.
        fn double_factor(factor: f32) -> f32 {
            factor * 2.0
        }

        fn spawn_scoped(app: &mut App, scale: f32) -> Entity {
            let scope = app
                .world_mut()
                .spawn(CupertinoThemeScope::new(
                    CupertinoThemeData::default().with_text_scale(scale),
                ))
                .id();
            app.world_mut()
                .spawn((ScaleProbe, ResolvedScale(0.0), ChildOf(scope)))
                .id()
        }

        fn scoped_media_app(media: MediaQueryData) -> App {
            let mut app = App::new();
            app.insert_resource(CupertinoThemeData::default().with_text_scale(2.0))
                .insert_resource(media)
                .add_systems(Update, probe_scale_system);
            app
        }

        // Pass-through media clamp: the scope factor is the base the
        // clamp narrows (`painting/text_scaler.dart:62-75`).
        let mut app = scoped_media_app(MediaQueryData::default().with_text_scaler(
            TextScaler::from(CupertinoTextScaler::Clamped {
                min: 1.0,
                max: 1.235,
            }),
        ));
        let low = spawn_scoped(&mut app, 0.8);
        let mid = spawn_scoped(&mut app, 1.1);
        let high = spawn_scoped(&mut app, 2.0);
        app.update();
        assert_eq!(resolved_scale(&app, low), 1.0, "clamp floor lifts 0.8");
        assert_eq!(resolved_scale(&app, mid), 1.1, "in-bound scope passes");
        assert_eq!(resolved_scale(&app, high), 1.235, "clamp cap narrows 2.0");

        // `noScaling` media scaler replaces the scope factor
        // (`painting/text_scaler.dart:32`).
        let mut app =
            scoped_media_app(MediaQueryData::default().with_text_scaler(TextScaler::no_scaling()));
        let scoped = spawn_scoped(&mut app, 1.5);
        app.update();
        assert_eq!(resolved_scale(&app, scoped), 1.0);

        // Identity media default: not driven, the scope factor stands.
        let mut app = scoped_media_app(MediaQueryData::default());
        let scoped = spawn_scoped(&mut app, 1.5);
        app.update();
        assert_eq!(resolved_scale(&app, scoped), 1.5);

        // A `Custom` media scaler maps the scope factor through its
        // function (`painting/text_scaler.dart:34-45`).
        let mut app = scoped_media_app(
            MediaQueryData::default().with_text_scaler(TextScaler::custom(double_factor)),
        );
        let scoped = spawn_scoped(&mut app, 1.5);
        app.update();
        assert_eq!(resolved_scale(&app, scoped), 3.0);

        // A nearer subtree scaler still replaces media + scope.
        let mut app =
            scoped_media_app(MediaQueryData::default().with_text_scaler(TextScaler::linear(3.0)));
        let scope = app
            .world_mut()
            .spawn(CupertinoThemeScope::new(
                CupertinoThemeData::default().with_text_scale(1.5),
            ))
            .id();
        let held_parent = app
            .world_mut()
            .spawn((TextScaler::no_scaling(), ChildOf(scope)))
            .id();
        let held = app
            .world_mut()
            .spawn((ScaleProbe, ResolvedScale(0.0), ChildOf(held_parent)))
            .id();
        app.update();
        assert_eq!(
            resolved_scale(&app, held),
            1.0,
            "subtree noScaling replaces media and scope alike"
        );
    }

    #[test]
    fn scale_inputs_media_decision_tracks_theme_edits() {
        // CUP-03 order independence: a theme-factor edit wins the
        // frame it lands on even though the media scaler still
        // holds the previous factor (the theme/media projection in
        // `foundations::theme_sync` mirrors it later in the frame,
        // and font syncs may run first). A later media edit drives
        // again, and an unrelated theme edit (factor unchanged)
        // never flickers a driven media scaler out.
        fn probe_inputs_system(
            theme: Res<CupertinoThemeData>,
            mut inputs: TextScaleInputs<'_, '_>,
            mut probes: Query<(Entity, &mut ResolvedScale), With<ScaleProbe>>,
        ) {
            let _ = inputs.dirty(theme.is_changed(), Some(theme.effective_text_scale()));
            for (entity, mut resolved) in &mut probes {
                resolved.0 = inputs.factor(entity, &theme);
            }
        }

        let mut app = App::new();
        app.insert_resource(CupertinoThemeData::default())
            .insert_resource(MediaQueryData::default().with_text_scaler(TextScaler::linear(3.0)))
            .add_systems(Update, probe_inputs_system);
        let plain = app.world_mut().spawn((ScaleProbe, ResolvedScale(0.0))).id();
        let scope_parent = app
            .world_mut()
            .spawn(CupertinoThemeScope::new(
                CupertinoThemeData::default().with_text_scale(1.5),
            ))
            .id();
        let scoped = app
            .world_mut()
            .spawn((ScaleProbe, ResolvedScale(0.0), ChildOf(scope_parent)))
            .id();

        // First frame: seeded media scaler against the default
        // theme factor is honoured (the projection's rule) — also
        // under a theme scope, whose factor the media `Linear`
        // replaces (CUP-T01).
        app.update();
        assert_eq!(resolved_scale(&app, plain), 3.0);
        assert_eq!(resolved_scale(&app, scoped), 3.0);

        // Theme-factor edit: the theme wins this frame; the stale
        // media scaler (still 3.0) must not leak through.
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .text_scale = 2.0;
        app.update();
        assert_eq!(
            resolved_scale(&app, plain),
            2.0,
            "theme edit wins its frame"
        );
        assert_eq!(
            resolved_scale(&app, scoped),
            1.5,
            "the scope factor stands while media loses its frame"
        );

        // Media edit with the theme factor steady: media drives.
        app.world_mut().resource_mut::<MediaQueryData>().text_scaler = TextScaler::linear(4.0);
        app.update();
        assert_eq!(resolved_scale(&app, plain), 4.0, "media edit drives again");
        assert_eq!(resolved_scale(&app, scoped), 4.0);

        // Unrelated theme edit (same factor rewritten): the driven
        // media scaler stands.
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .text_scale = 2.0;
        app.update();
        assert_eq!(
            resolved_scale(&app, plain),
            4.0,
            "no flicker on unrelated edits"
        );
        assert_eq!(resolved_scale(&app, scoped), 4.0);
    }

    #[test]
    fn scale_inputs_resolve_scoped_text_icon_and_direction() {
        // WP-24-7/CUP-F02: `text_theme`, `icon_theme`, and `direction`
        // resolve through the nearest `CupertinoThemeScope` snapshot
        // (Flutter's `CupertinoTheme.of` full-theme lookup,
        // `cupertino/theme.dart:69-73`), falling back to the global
        // theme outside any scope — the same walk the scale factor
        // already used.
        use crate::foundations::icon_theme::CupertinoIconThemeData;
        use crate::foundations::text_theme::CupertinoTextThemeData;
        use crate::foundations::theme::{CupertinoTextDirection, CupertinoTextStyle};

        let mut app = App::new();
        app.insert_resource(
            CupertinoThemeData::default()
                .with_icon_theme(CupertinoIconThemeData::default().with_size(24.0)),
        )
        .add_systems(Update, probe_scoped_axes_system);

        let axes = || ScopedAxes {
            action_size: 0.0,
            icon_size: 0.0,
            rtl: false,
        };
        let plain = app.world_mut().spawn((ScaleProbe, axes())).id();
        let scope_parent = app
            .world_mut()
            .spawn(CupertinoThemeScope::new(
                CupertinoThemeData::default()
                    .with_direction(CupertinoTextDirection::Rtl)
                    .with_icon_theme(CupertinoIconThemeData::default().with_size(30.0))
                    .with_text_theme(CupertinoTextThemeData::default().with_action(
                        CupertinoTextStyle::new(20.0, CupertinoTextStyle::WEIGHT_REGULAR, -0.41),
                    )),
            ))
            .id();
        let scoped = app
            .world_mut()
            .spawn((ScaleProbe, axes(), ChildOf(scope_parent)))
            .id();

        app.update();

        let axes_of = |entity: Entity| {
            app.world()
                .get::<ScopedAxes>(entity)
                .map(|axes| (axes.action_size, axes.icon_size, axes.rtl))
        };
        assert_eq!(axes_of(plain), Some((17.0, 24.0, false)), "global axes");
        assert_eq!(
            axes_of(scoped),
            Some((20.0, 30.0, true)),
            "scope snapshot axes win"
        );
    }
}

//! Ancestor default text style for `UiText` (Flutter's
//! `DefaultTextStyle`, `widgets/text.dart:55-192`) plus the live sync
//! that resolves it — together with the media-query text overrides
//! (`boldText` and the spacing overrides, `widgets/text.dart:731-750`)
//! — onto `UiText`-owned entities.
//!
//! Flutter builds a `Text`'s effective style as
//! `defaultStyle.merge(style)`, then merges a bold weight when the
//! platform requests bold text, then applies the media-query spacing
//! overrides on top (`widgets/text.dart:726-750`). The Bevy equivalent
//! is split into three layers here:
//!
//! * [`UiDefaultTextStyle`] — the ancestor-hosted component. Every
//!   field is optional; a host inserts it on any ancestor entity (or
//!   spawns the [`DefaultTextStyle`] builder, which inserts it on its
//!   own node). Resolution is per field: the nearest ancestor that
//!   sets a field wins for that field (Flutter's
//!   `DefaultTextStyle.merge` chain, `widgets/text.dart:111-138`), so
//!   nested styles compose instead of shadowing wholesale.
//! * [`UiTextBaseStyle`] — the per-text authored base recorded by
//!   `UiText` at spawn. A field set through a `UiText` builder is
//!   *explicit* and outranks every ancestor default; a field the
//!   builder never touched is unset and inherits. Direct field writes
//!   on `UiText` after `new()` count as explicit whenever they differ
//!   from the `UiText` default (the documented residual limit: writing
//!   the default value itself directly is indistinguishable from
//!   leaving the field untouched — the builder pins it).
//! * [`sync_ui_text_style_system`] — the change-driven sync (registered
//!   by `UiFoundationPlugin` in `UiSystems::Prepare`, immediately
//!   before the text-scaler sync). It re-derives each owned entity's
//!   Bevy text components from base + nearest ancestor default +
//!   media-query overrides, so ancestor/media changes land with no
//!   respawn.
//!
//! Ownership: only entities carrying [`UiTextBaseStyle`] are driven —
//! exactly the `UiText`-spawned roots and spans. Design-system token
//! text (Md3 typography, Cupertino themes) spawns plain `TextFont`s
//! without the marker and keeps its own sync as the single writer
//! there; do not bind both syncs to the same entity. Inside an
//! `AnimatedDefaultTextStyle` subtree this sync stands down entirely:
//! the animated host is the single writer there (its documented
//! override semantics), mirroring Flutter's nested-`DefaultTextStyle`
//! shadowing (`widgets/text.dart:55,189-192`).
//!
//! Precedence per field, highest first: media-query spacing overrides
//! and `boldText` (Flutter applies them last, `widgets/text.dart:731-
//! 750`) > explicit `UiText` builder value > nearest
//! [`UiDefaultTextStyle`] ancestor > `UiText`/Bevy defaults (14 px,
//! white, normal weight). The font size resolves into
//! [`UiTextBaseFontSize`] (the pre-scaler base), so the scaler sync
//! and `AnimatedDefaultTextStyle` keep their existing ownership of
//! the rendered size.
//!
//! The widget-level layout fields (`align`/`soft_wrap`/`overflow`/
//! `max_lines`/`text_width_basis`, Flutter's `Text` properties falling
//! back to `DefaultTextStyle`, `widgets/text.dart:63-73,140-177,
//! 766-804`) resolve through the same per-field chain — the explicit
//! base wins over the ancestor default, which wins over the Flutter
//! defaults (`start`, wrap on, `clip`, unlimited, `parent`) — and
//! the sync writes them onto the root's [`TextLayout`]
//! (`justify`/`linebreak`) plus a [`UiTextLimits`]
//! registration when the resolved limits require one (a registration
//! whose limits a live ancestor change makes unnecessary is
//! downgraded to the unlimited/`clip` no-op instead of removed, so
//! the limits system still runs once to restore any truncated
//! original). `TextStyle.inherit`
//! ([`UiTextBaseStyle::inherit`], default `true`) gates only
//! the *style* merge above (`painting/text_style.dart:516-537`,
//! `widgets/text.dart:727-730`): with `inherit = false` unset style
//! fields fall back to the `UiText` defaults while the layout
//! fallbacks and the media overrides still apply, exactly as in
//! Flutter.

use super::dim_color;
use super::non_negative;
use super::opacity::{BaseTextColor, UiOpacity, effective_opacity_of};
use super::text::{UiTextAlign, UiTextWidthBasis};
use super::text_direction::{UiDirectionality, nearest_ui_directionality};
use super::text_limits::{UiTextLimits, UiTextOverflow};
use super::text_scaler_sync::UiTextBaseFontSize;
use crate::core::{AnyUiElement, IntoUiElement, MAX_ANCESTOR_WALK, ParentElement, Styled, UiStyle};
use crate::layout::TextDirection;
use crate::media_query::{MediaQueryData, MediaQueryDataComponent, nearest_media_query};
use crate::motion::AnimatedDefaultTextStyleState;
use crate::motion::helpers::{attach_local_opacity, spawn_children};
use bevy::color::Color;
use bevy::ecs::change_detection::{DetectChanges as _, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::text::{
    FontFeatures, FontStyle, FontVariations, FontWeight, FontWidth, LetterSpacing, LineBreak,
    LineHeight, TextBackgroundColor, TextColor, TextFont, TextLayout,
};

/// Default fill/size fallbacks, mirroring `UiText`'s own defaults
/// (Flutter `painting/text_style.dart:530-532`: white, 14 px).
const DEFAULT_COLOR: Color = Color::WHITE;
const DEFAULT_FONT_SIZE: f32 = super::text::DEFAULT_TEXT_FONT_SIZE;

/// Ancestor default text style (Flutter's `DefaultTextStyle.style`,
/// `widgets/text.dart:55,140-141`).
///
/// Every field is optional: `None` means "this ancestor does not
/// speak for the field" and resolution falls through to the next
/// ancestor (or the `UiText` defaults). Insert via the
/// [`DefaultTextStyle`] builder or directly:
/// `commands.spawn(UiDefaultTextStyle::new().color(...))` as a parent,
/// or `commands.entity(ancestor).insert(...)`.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct UiDefaultTextStyle {
    /// Default fill colour (`TextStyle.color`).
    pub color: Option<Color>,
    /// Default font size in logical pixels, pre-scaler
    /// (`TextStyle.fontSize`).
    pub font_size: Option<f32>,
    /// Default font weight (`TextStyle.fontWeight`).
    pub font_weight: Option<FontWeight>,
    /// Default font slant (`TextStyle.fontStyle`).
    pub font_style: Option<FontStyle>,
    /// Default OpenType features (`TextStyle.fontFeatures`).
    pub font_features: Option<FontFeatures>,
    /// Default variable-font variation axes (`TextStyle.fontVariations`).
    pub font_variations: Option<FontVariations>,
    /// Default font width (`TextFont.width` in Bevy; Flutter has no
    /// direct counterpart, carried for parley-backed designs).
    pub font_width: Option<FontWidth>,
    /// Default text background colour (`TextStyle.backgroundColor`,
    /// `painting/text_style.dart:485,558`).
    pub background_color: Option<Color>,
    /// Default line height (`TextStyle.height`).
    pub line_height: Option<LineHeight>,
    /// Default letter spacing in logical pixels
    /// (`TextStyle.letterSpacing`).
    pub letter_spacing: Option<f32>,
    /// Default locale tag (`TextStyle.locale` /
    /// `Text.locale`, `widgets/text.dart:623-632`). Metadata only —
    /// Bevy 0.20 `TextFont` exposes no locale to Parley shaping, so
    /// this never fakes a shaping effect; hosts may read the resolved
    /// [`UiTextLocale`] to order their font-fallback families.
    pub locale: Option<String>,
    /// Default horizontal alignment (`Text.textAlign` /
    /// `DefaultTextStyle.textAlign`, `widgets/text.dart:63,140-177`).
    pub align: Option<UiTextAlign>,
    /// Default soft-wrap flag (`Text.softWrap` /
    /// `DefaultTextStyle.softWrap`).
    pub soft_wrap: Option<bool>,
    /// Default overflow policy (`Text.overflow` /
    /// `DefaultTextStyle.overflow`).
    pub overflow: Option<UiTextOverflow>,
    /// Default line limit (`Text.maxLines` /
    /// `DefaultTextStyle.maxLines`); `None` defers to the next
    /// ancestor (or unlimited), mirroring Flutter where a null
    /// `maxLines` can never mask an ancestor's non-null one.
    pub max_lines: Option<usize>,
    /// Default width measuring basis (`Text.textWidthBasis` /
    /// `DefaultTextStyle.textWidthBasis`).
    pub text_width_basis: Option<UiTextWidthBasis>,
}

impl UiDefaultTextStyle {
    /// Creates an empty default style (no field speaks).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            color: None,
            font_size: None,
            font_weight: None,
            font_style: None,
            font_features: None,
            font_variations: None,
            font_width: None,
            background_color: None,
            line_height: None,
            letter_spacing: None,
            locale: None,
            align: None,
            soft_wrap: None,
            overflow: None,
            max_lines: None,
            text_width_basis: None,
        }
    }

    /// Sets the default fill colour.
    #[must_use]
    pub const fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the default font size (logical pixels, pre-scaler).
    #[must_use]
    pub const fn font_size(mut self, font_size: f32) -> Self {
        self.font_size = Some(non_negative(font_size));
        self
    }

    /// Sets the default font weight.
    #[must_use]
    pub const fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = Some(weight);
        self
    }

    /// Sets the default font slant.
    #[must_use]
    pub const fn font_style(mut self, style: FontStyle) -> Self {
        self.font_style = Some(style);
        self
    }

    /// Sets the default OpenType features.
    #[must_use]
    pub fn font_features(mut self, features: FontFeatures) -> Self {
        self.font_features = Some(features);
        self
    }

    /// Sets the default variable-font variation axes.
    #[must_use]
    pub fn font_variations(mut self, variations: FontVariations) -> Self {
        self.font_variations = Some(variations);
        self
    }

    /// Sets the default font width.
    #[must_use]
    pub const fn font_width(mut self, width: FontWidth) -> Self {
        self.font_width = Some(width);
        self
    }

    /// Sets the default text background colour.
    #[must_use]
    pub const fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Sets the default line height.
    #[must_use]
    pub const fn line_height(mut self, line_height: LineHeight) -> Self {
        self.line_height = Some(line_height);
        self
    }

    /// Sets the default letter spacing (logical pixels; non-finite
    /// values are ignored, mirroring `UiText::letter_spacing`).
    #[must_use]
    pub const fn letter_spacing(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.letter_spacing = Some(px);
        }
        self
    }

    /// Sets the default locale tag (metadata — see [`Self::locale`]).
    #[must_use]
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = Some(locale.into());
        self
    }

    /// Sets the default horizontal alignment (`TextAlign`).
    #[must_use]
    pub const fn align(mut self, align: UiTextAlign) -> Self {
        self.align = Some(align);
        self
    }

    /// Sets the default soft-wrap flag (`Text.softWrap`).
    #[must_use]
    pub const fn soft_wrap(mut self, soft_wrap: bool) -> Self {
        self.soft_wrap = Some(soft_wrap);
        self
    }

    /// Sets the default overflow policy (`Text.overflow`).
    #[must_use]
    pub const fn overflow(mut self, overflow: UiTextOverflow) -> Self {
        self.overflow = Some(overflow);
        self
    }

    /// Sets the default line limit (`Text.maxLines`, clamped to
    /// `>= 1` like Flutter's assert, `widgets/text.dart:71-73`).
    #[must_use]
    pub fn max_lines(mut self, max_lines: usize) -> Self {
        self.max_lines = Some(max_lines.max(1));
        self
    }

    /// Sets the default width measuring basis (`Text.textWidthBasis`).
    #[must_use]
    pub const fn text_width_basis(mut self, basis: UiTextWidthBasis) -> Self {
        self.text_width_basis = Some(basis);
        self
    }

    /// Fills every still-`None` field of `self` from `other`
    /// (per-field nearest-wins for the ancestor walk).
    pub(crate) fn fill_missing_from(&mut self, other: &Self) {
        if self.color.is_none() {
            self.color = other.color;
        }
        if self.font_size.is_none() {
            self.font_size = other.font_size;
        }
        if self.font_weight.is_none() {
            self.font_weight = other.font_weight;
        }
        if self.font_style.is_none() {
            self.font_style = other.font_style;
        }
        if self.font_features.is_none() {
            self.font_features.clone_from(&other.font_features);
        }
        if self.font_variations.is_none() {
            self.font_variations.clone_from(&other.font_variations);
        }
        if self.font_width.is_none() {
            self.font_width = other.font_width;
        }
        if self.background_color.is_none() {
            self.background_color = other.background_color;
        }
        if self.line_height.is_none() {
            self.line_height = other.line_height;
        }
        if self.letter_spacing.is_none() {
            self.letter_spacing = other.letter_spacing;
        }
        if self.locale.is_none() {
            self.locale.clone_from(&other.locale);
        }
        if self.align.is_none() {
            self.align = other.align;
        }
        if self.soft_wrap.is_none() {
            self.soft_wrap = other.soft_wrap;
        }
        if self.overflow.is_none() {
            self.overflow = other.overflow;
        }
        if self.max_lines.is_none() {
            self.max_lines = other.max_lines;
        }
        if self.text_width_basis.is_none() {
            self.text_width_basis = other.text_width_basis;
        }
    }
}

/// Resolved locale tag carried on a `UiText` node (Flutter's
/// `Text.locale` / `TextStyle.locale`, `widgets/text.dart:623-632`,
/// `painting/text_style.dart:494`).
///
/// Metadata only: Bevy 0.20 exposes no Parley locale in `TextFont`, so
/// no shaping effect is claimed. Hosts and design themes may read it
/// to order their `FontSource` fallback families for the subtree.
/// Present only when a locale actually resolved (explicit `UiText`
/// locale or an inherited default); absent means "no locale spoken".
#[derive(Component, Debug, Clone, PartialEq, Eq, Hash)]
pub struct UiTextLocale {
    locale: String,
}

impl UiTextLocale {
    /// Creates a locale marker for `locale`.
    #[must_use]
    pub fn new(locale: impl Into<String>) -> Self {
        Self {
            locale: locale.into(),
        }
    }

    /// Returns the locale tag (for example `"en-US"` or `"de-DE"`).
    #[must_use]
    pub fn locale(&self) -> &str {
        &self.locale
    }
}

/// Authored base style recorded on every `UiText`-spawned root and
/// span at spawn — the ownership marker for
/// [`sync_ui_text_style_system`], analogous to [`UiTextBaseFontSize`]
/// for the scaler sync.
///
/// Each `Option` field is the *explicit* authored value: `Some` when
/// the corresponding `UiText` builder ran (or the span/root fallback
/// chain supplied one), `None` when the field is unset and may
/// inherit from a [`UiDefaultTextStyle`] ancestor. `font_size` here is
/// only the explicitness record; the pre-scaler base size itself
/// lives in [`UiTextBaseFontSize`] and is re-derived by the sync.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct UiTextBaseStyle {
    /// Explicit fill colour, if the builder set one.
    pub color: Option<Color>,
    /// Explicit font size (pre-scaler), if the builder set one.
    pub font_size: Option<f32>,
    /// Explicit font weight, if authored.
    pub font_weight: Option<FontWeight>,
    /// Explicit font slant, if authored.
    pub font_style: Option<FontStyle>,
    /// Explicit OpenType features, if authored.
    pub font_features: Option<FontFeatures>,
    /// Explicit variable-font variations, if authored.
    pub font_variations: Option<FontVariations>,
    /// Explicit font width, if authored.
    pub font_width: Option<FontWidth>,
    /// Explicit text background colour, if authored.
    pub background_color: Option<Color>,
    /// Explicit line height, if authored.
    pub line_height: Option<LineHeight>,
    /// Explicit letter spacing (logical pixels), if authored.
    pub letter_spacing: Option<f32>,
    /// Explicit locale tag, if authored.
    pub locale: Option<String>,
    /// Explicit horizontal alignment (`TextAlign`), if authored —
    /// `None` inherits the ancestor default alignment. Resolved
    /// against the effective direction by the sync.
    pub align: Option<UiTextAlign>,
    /// Explicit soft-wrap flag (`Text.softWrap`), if authored —
    /// `None` inherits.
    pub soft_wrap: Option<bool>,
    /// Explicit overflow policy (`Text.overflow`), if authored —
    /// `None` inherits.
    pub overflow: Option<UiTextOverflow>,
    /// Explicit line limit (`Text.maxLines`), if authored — `None`
    /// inherits (Flutter: a null `Text.maxLines` defers to the
    /// ambient `DefaultTextStyle.maxLines`, `widgets/text.dart:666-
    /// 677,766-804`).
    pub max_lines: Option<usize>,
    /// Explicit width measuring basis (`Text.textWidthBasis`), if
    /// authored — `None` inherits.
    pub text_width_basis: Option<UiTextWidthBasis>,
    /// Whether the *style* fields merge with the ancestor default
    /// (`TextStyle.inherit`, `painting/text_style.dart:516-537`,
    /// default `true`). `false` skips the ancestor-style merge for
    /// every style field (media overrides still apply last); the
    /// widget-level layout fields above still inherit, as in Flutter
    /// (`widgets/text.dart:727-730,766-804`).
    pub inherit: bool,
    /// Explicit `UiText::direction`, if the builder set one; wins over
    /// every ancestor direction.
    pub direction: Option<TextDirection>,
    /// Ambient `Directionality` captured at spawn (the spawn-time
    /// fallback below a runtime [`UiDirectionality`]
    /// ancestor; see the module docs), if any.
    pub spawn_direction: Option<TextDirection>,
}

/// Internal marker suppressing the limits registration of
/// [`sync_ui_text_style_system`] for one entity: the entity's
/// sections are owned by another writer that rewrites the same
/// `Text` string (the selectable-text paint sync), so a live
/// ancestor/default change must not re-register [`UiTextLimits`] on
/// it (the style and alignment/line-break resolution still apply).
/// Inserted by `UiSelectableText` at spawn, alongside stripping any
/// spawn-time limits.
///
/// `#[doc(hidden)] pub` only because the public
/// [`sync_ui_text_style_system`] signature names the type (in its
/// query); hosts must not insert it directly.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub struct UiTextLimitsSuppressed;

impl Default for UiTextBaseStyle {
    /// An entirely unset base (every field inherits).
    fn default() -> Self {
        Self {
            color: None,
            font_size: None,
            font_weight: None,
            font_style: None,
            font_features: None,
            font_variations: None,
            font_width: None,
            background_color: None,
            line_height: None,
            letter_spacing: None,
            locale: None,
            align: None,
            soft_wrap: None,
            overflow: None,
            max_lines: None,
            text_width_basis: None,
            inherit: true,
            direction: None,
            spawn_direction: None,
        }
    }
}

/// Finds the merged [`UiDefaultTextStyle`] at or above `entity`.
///
/// Walking `ChildOf` upwards, each field takes the nearest ancestor
/// that sets it (per-field nearest-wins, the `DefaultTextStyle.merge`
/// chain). Returns `None` when no ancestor carries the component.
#[must_use]
pub fn nearest_ui_default_text_style(
    entity: Entity,
    defaults: &Query<&UiDefaultTextStyle>,
    parents: &Query<&ChildOf>,
) -> Option<UiDefaultTextStyle> {
    let mut merged = UiDefaultTextStyle::new();
    let mut found = false;
    let mut current = Some(entity);
    for _ in 0..=MAX_ANCESTOR_WALK {
        // `break`, not `?`: reaching the root must return the merged
        // style gathered so far, not discard it.
        let Some(node) = current else {
            break;
        };
        if let Ok(value) = defaults.get(node) {
            merged.fill_missing_from(value);
            found = true;
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    found.then_some(merged)
}

/// The fully resolved style one owned entity should render with.
#[derive(Debug, Clone, PartialEq)]
struct EffectiveUiTextStyle {
    color: Color,
    /// Pre-scaler base size (written into [`UiTextBaseFontSize`]).
    font_size: f32,
    weight: FontWeight,
    style: FontStyle,
    features: FontFeatures,
    variations: FontVariations,
    width: FontWidth,
    background_color: Option<Color>,
    line_height: LineHeight,
    letter_spacing: f32,
    locale: Option<String>,
    align: UiTextAlign,
    soft_wrap: bool,
    overflow: UiTextOverflow,
    max_lines: Option<usize>,
    text_width_basis: UiTextWidthBasis,
}

/// Sanitises a media-query line-height override read (direct field
/// writes may be corrupt): finite and `>= 0.0` passes.
const fn media_line_height_override(media: &MediaQueryData) -> Option<f32> {
    match media.line_height_scale_factor_override {
        Some(factor) if factor.is_finite() && factor >= 0.0 => Some(factor),
        _ => None,
    }
}

/// Sanitises a media-query letter-spacing override read: finite
/// passes (negatives are legitimate spacing).
const fn media_letter_spacing_override(media: &MediaQueryData) -> Option<f32> {
    match media.letter_spacing_override {
        Some(spacing) if spacing.is_finite() => Some(spacing),
        _ => None,
    }
}

/// Resolves the effective style for one owned entity: media overrides
/// and `boldText` last (Flutter `widgets/text.dart:731-750`), then the
/// explicit base, then the merged ancestor default, then defaults.
///
/// `TextStyle.inherit = false` ([`UiTextBaseStyle::inherit`]) drops
/// the ancestor from the *style* fields only (`widgets/text.dart:
/// 727-730`); the media overrides still merge over the result
/// regardless (`widgets/text.dart:731-750` + the `style` field docs),
/// and the widget-level layout fields resolve from the ancestor
/// exactly as Flutter's `Text` fallbacks do (`widgets/text.dart:
/// 766-804`).
fn resolve_effective_style(
    base: &UiTextBaseStyle,
    ancestor: Option<&UiDefaultTextStyle>,
    media: Option<&MediaQueryData>,
) -> EffectiveUiTextStyle {
    // The style-merge ancestor: absent when inherit is false.
    let style_ancestor = if base.inherit { ancestor } else { None };
    let weight = if media.is_some_and(|media| media.bold_text) {
        // Flutter merges a bold weight over everything when the OS
        // requests bold text (`widgets/text.dart:731-733`). This
        // applies regardless of `inherit` (`painting/text_style.dart`
        // `style` field docs).
        FontWeight::BOLD
    } else {
        base.font_weight
            .or_else(|| style_ancestor.and_then(|style| style.font_weight))
            .unwrap_or_default()
    };
    let line_height = media
        .and_then(media_line_height_override)
        .map(LineHeight::RelativeToFont)
        .or_else(|| {
            base.line_height
                .or_else(|| style_ancestor.and_then(|style| style.line_height))
        })
        .unwrap_or_default();
    let letter_spacing = media
        .and_then(media_letter_spacing_override)
        .or_else(|| {
            base.letter_spacing
                .or_else(|| style_ancestor.and_then(|style| style.letter_spacing))
        })
        .unwrap_or(0.0);
    EffectiveUiTextStyle {
        color: base
            .color
            .or_else(|| style_ancestor.and_then(|style| style.color))
            .unwrap_or(DEFAULT_COLOR),
        font_size: sanitized_base_size(
            base.font_size
                .or_else(|| style_ancestor.and_then(|style| style.font_size))
                .unwrap_or(DEFAULT_FONT_SIZE),
        ),
        weight,
        style: base
            .font_style
            .or_else(|| style_ancestor.and_then(|style| style.font_style))
            .unwrap_or_default(),
        features: base
            .font_features
            .clone()
            .or_else(|| style_ancestor.and_then(|style| style.font_features.clone()))
            .unwrap_or_default(),
        variations: base
            .font_variations
            .clone()
            .or_else(|| style_ancestor.and_then(|style| style.font_variations.clone()))
            .unwrap_or_default(),
        width: base
            .font_width
            .or_else(|| style_ancestor.and_then(|style| style.font_width))
            .unwrap_or_default(),
        background_color: base
            .background_color
            .or_else(|| style_ancestor.and_then(|style| style.background_color)),
        line_height,
        letter_spacing,
        locale: base
            .locale
            .clone()
            .or_else(|| style_ancestor.and_then(|style| style.locale.clone())),
        // Layout fields are `Text` widget properties, not style
        // fields: they fall back to the ancestor default regardless
        // of `inherit` (`widgets/text.dart:766-804`).
        align: base
            .align
            .or_else(|| ancestor.and_then(|style| style.align))
            .unwrap_or_default(),
        soft_wrap: base
            .soft_wrap
            .or_else(|| ancestor.and_then(|style| style.soft_wrap))
            .unwrap_or(true),
        overflow: base
            .overflow
            .or_else(|| ancestor.and_then(|style| style.overflow))
            .unwrap_or_default(),
        max_lines: base
            .max_lines
            .or_else(|| ancestor.and_then(|style| style.max_lines)),
        text_width_basis: base
            .text_width_basis
            .or_else(|| ancestor.and_then(|style| style.text_width_basis))
            .unwrap_or_default(),
    }
}

/// Sanitises a resolved base size: finite and `>= 0.0` passes,
/// anything else falls back to the default size.
fn sanitized_base_size(font_size: f32) -> f32 {
    if font_size.is_finite() && font_size >= 0.0 {
        font_size
    } else {
        DEFAULT_FONT_SIZE
    }
}

/// Whether an [`AnimatedDefaultTextStyleState`] sits at or above
/// `entity` (its subtree is owned by the animated step system).
fn has_animated_ancestor(
    entity: Entity,
    animated_styles: &Query<&AnimatedDefaultTextStyleState>,
    parents: &Query<&ChildOf>,
) -> bool {
    let mut current = Some(entity);
    for _ in 0..=MAX_ANCESTOR_WALK {
        let Some(node) = current else {
            return false;
        };
        if animated_styles.get(node).is_ok() {
            return true;
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    false
}

/// Re-derives every [`UiTextBaseStyle`] entity's components.
///
/// Inputs per entity: its authored base, the nearest
/// [`UiDefaultTextStyle`] ancestor, the nearest [`UiDirectionality`]
/// ancestor, and the media-query text overrides — from the nearest
/// hosted [`MediaQueryDataComponent`] when one shadows the subtree
/// (WP-24-3/ADAPT-01), else the [`MediaQueryData`] resource.
///
/// Registered by `UiFoundationPlugin` in `UiSystems::Prepare`
/// immediately before `sync_ui_text_scaler_system`, so an inherited
/// font size lands in the same frame's shaping. The write is
/// change-driven: an entity is only re-derived when its base, any
/// ancestor default/direction, the [`MediaQueryData`] resource or
/// any hosted component, or its parent changed. The pre-scaler size is written into
/// [`UiTextBaseFontSize`] only on base/default/parent changes (never
/// on a bare media change), so an `AnimatedDefaultTextStyle` driving
/// the base mid-animation is not fought by unrelated media writes.
/// Entities without the base marker are never queried.
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system parameters are injected by position; grouping them would invent a throwaway config type"
)]
pub fn sync_ui_text_style_system(
    mut commands: Commands,
    changed_defaults: Query<(), Changed<UiDefaultTextStyle>>,
    mut removed_defaults: RemovedComponents<UiDefaultTextStyle>,
    changed_directions: Query<(), Changed<UiDirectionality>>,
    mut removed_directions: RemovedComponents<UiDirectionality>,
    media: Option<Res<MediaQueryData>>,
    media_components: Query<&MediaQueryDataComponent>,
    changed_media_components: Query<(), Changed<MediaQueryDataComponent>>,
    parents: Query<&ChildOf>,
    changed_parents: Query<(), Changed<ChildOf>>,
    opacities: Query<&UiOpacity>,
    default_styles: Query<&UiDefaultTextStyle>,
    directionals: Query<&UiDirectionality>,
    animated_styles: Query<&AnimatedDefaultTextStyleState>,
    mut texts: Query<(
        Entity,
        Ref<UiTextBaseStyle>,
        &mut TextFont,
        &mut TextColor,
        Option<&mut BaseTextColor>,
        Option<&mut UiTextBaseFontSize>,
        Option<&mut LineHeight>,
        Option<&mut LetterSpacing>,
        Option<&mut TextBackgroundColor>,
        Option<&UiTextLocale>,
        Option<&mut TextLayout>,
        Option<&UiTextLimits>,
        Option<&UiTextLimitsSuppressed>,
        Option<&mut UiTextWidthBasis>,
    )>,
) {
    let default_changed =
        changed_defaults.iter().next().is_some() || removed_defaults.read().count() > 0;
    let direction_changed =
        changed_directions.iter().next().is_some() || removed_directions.read().count() > 0;
    let media_changed = media.as_ref().is_some_and(Res::is_changed)
        || changed_media_components.iter().next().is_some();
    let media_ref = media.as_deref();
    for (
        entity,
        base,
        mut font,
        mut text_color,
        mut base_text_color,
        mut base_font_size,
        mut line_height,
        mut letter_spacing,
        mut background,
        locale_marker,
        mut text_layout,
        limits,
        limits_suppressed,
        mut width_basis,
    ) in &mut texts
    {
        let parent_changed = changed_parents.get(entity).is_ok();
        if !base.is_changed()
            && !default_changed
            && !direction_changed
            && !media_changed
            && !parent_changed
        {
            continue;
        }
        // An animated host ancestor owns this subtree's style (see the
        // module ownership docs): the animated step already wrote the
        // rendered values this frame, and re-deriving here would fight
        // it — most visibly over the shared pre-scaler base size.
        if has_animated_ancestor(entity, &animated_styles, &parents) {
            continue;
        }
        let ancestor = nearest_ui_default_text_style(entity, &default_styles, &parents);
        // ADAPT-01: the nearest hosted media query shadows the
        // resource for this subtree's overrides (bold/spacing).
        let nearest_media = nearest_media_query(entity, &media_components, &parents);
        let effective_media = nearest_media.as_ref().or(media_ref);
        let effective = resolve_effective_style(base.as_ref(), ancestor.as_ref(), effective_media);
        // The pre-scaler size belongs to the base/default layers (and
        // to `AnimatedDefaultTextStyle` while it runs): a bare media
        // or direction change must not re-derive it.
        let size_may_move = base.is_changed() || default_changed || parent_changed;
        let direction = base
            .direction
            .or_else(|| nearest_ui_directionality(entity, &directionals, &parents))
            .or(base.spawn_direction);
        // The live opacity chain, not the cached `EffectiveOpacity`, so the
        // dimmed colour is correct even before propagation runs this frame.
        let opacity = effective_opacity_of(entity, &parents, &opacities);
        apply_effective_style(
            &mut commands,
            entity,
            &mut font,
            &mut text_color,
            base_text_color.as_deref_mut(),
            base_font_size.as_deref_mut(),
            line_height.as_deref_mut(),
            letter_spacing.as_deref_mut(),
            background.as_deref_mut(),
            locale_marker,
            text_layout.as_deref_mut(),
            limits,
            limits_suppressed.is_some(),
            width_basis.as_deref_mut(),
            &effective,
            opacity,
            size_may_move,
            direction,
        );
    }
}

/// Writes one entity's resolved style onto its Bevy text components
/// (extracted from the sync system so the system body stays within
/// the line budget). `size_may_move` gates the pre-scaler base write;
/// `direction` is the already-resolved effective direction for the
/// root layout, `None` for spans (they carry no `TextLayout`).
#[expect(
    clippy::too_many_arguments,
    reason = "the apply step needs every owned component slot plus the resolved values; grouping them would invent a throwaway config type for one call site"
)]
fn apply_effective_style(
    commands: &mut Commands,
    entity: Entity,
    font: &mut TextFont,
    text_color: &mut TextColor,
    base_text_color: Option<&mut BaseTextColor>,
    base_font_size: Option<&mut UiTextBaseFontSize>,
    line_height: Option<&mut LineHeight>,
    letter_spacing: Option<&mut LetterSpacing>,
    background: Option<&mut TextBackgroundColor>,
    locale_marker: Option<&UiTextLocale>,
    text_layout: Option<&mut TextLayout>,
    limits: Option<&UiTextLimits>,
    limits_suppressed: bool,
    width_basis: Option<&mut UiTextWidthBasis>,
    effective: &EffectiveUiTextStyle,
    opacity: f32,
    size_may_move: bool,
    direction: Option<TextDirection>,
) {
    if font.weight != effective.weight {
        font.weight = effective.weight;
    }
    if font.style != effective.style {
        font.style = effective.style;
    }
    if font.font_features != effective.features {
        font.font_features = effective.features.clone();
    }
    if font.font_variations != effective.variations {
        font.font_variations = effective.variations.clone();
    }
    if font.width != effective.width {
        font.width = effective.width;
    }
    apply_text_color(
        commands,
        entity,
        text_color,
        base_text_color,
        effective.color,
        opacity,
    );
    // The pre-scaler size belongs to the base/default layers (and
    // to `AnimatedDefaultTextStyle` while it runs): a bare media
    // or direction change must not re-derive it.
    if size_may_move
        && let Some(base_size) = base_font_size
        && base_size.font_size.to_bits() != effective.font_size.to_bits()
    {
        base_size.font_size = effective.font_size;
    }
    match line_height {
        Some(line_height) => {
            if *line_height != effective.line_height {
                *line_height = effective.line_height;
            }
        }
        None => {
            commands.entity(entity).insert(effective.line_height);
        }
    }
    let expected_spacing = LetterSpacing::Px(effective.letter_spacing);
    match letter_spacing {
        Some(letter_spacing) => {
            if *letter_spacing != expected_spacing {
                *letter_spacing = expected_spacing;
            }
        }
        None => {
            commands.entity(entity).insert(expected_spacing);
        }
    }
    match (effective.background_color, background) {
        (Some(color), Some(background)) => {
            if background.0 != color {
                background.0 = color;
            }
        }
        (Some(color), None) => {
            commands.entity(entity).insert(TextBackgroundColor(color));
        }
        (None, Some(_)) => {
            commands.entity(entity).remove::<TextBackgroundColor>();
        }
        (None, None) => {}
    }
    match (&effective.locale, locale_marker) {
        (Some(locale), Some(marker)) => {
            if marker.locale() != locale {
                commands
                    .entity(entity)
                    .insert(UiTextLocale::new(locale.clone()));
            }
        }
        (Some(locale), None) => {
            commands
                .entity(entity)
                .insert(UiTextLocale::new(locale.clone()));
        }
        (None, Some(_)) => {
            commands.entity(entity).remove::<UiTextLocale>();
        }
        (None, None) => {}
    }
    // Widget-level layout fields land on the root only (spans carry
    // no `TextLayout`); see `apply_effective_layout`.
    if let Some(layout) = text_layout {
        apply_effective_layout(
            commands,
            entity,
            layout,
            limits,
            limits_suppressed,
            width_basis,
            effective,
            direction,
        );
    }
}

/// Writes the authored text colour and its opacity-dimmed render value.
///
/// [`propagate_opacity_system`](super::propagate_opacity_system) dims
/// `TextColor` from the authored `BaseTextColor`; writing the undimmed
/// style colour here would undo the ancestor opacity for a frame, or
/// permanently when the media query is marked changed every frame. Both
/// writers therefore agree on the same split: the authored colour is the
/// base and the rendered colour is that base dimmed by the live opacity
/// chain. Without an existing capture a base is only inserted when
/// opacity actually applies.
fn apply_text_color(
    commands: &mut Commands,
    entity: Entity,
    text_color: &mut TextColor,
    base_text_color: Option<&mut BaseTextColor>,
    authored: Color,
    opacity: f32,
) {
    let dimmed = dim_color(authored, opacity);
    if text_color.0 != dimmed {
        text_color.0 = dimmed;
    }
    match base_text_color {
        Some(base) => {
            if base.0 != authored {
                base.0 = authored;
            }
        }
        None if opacity < 1.0 => {
            commands.entity(entity).try_insert(BaseTextColor(authored));
        }
        None => {}
    }
}

/// Writes the resolved widget-level layout fields onto a root's
/// [`TextLayout`] (extracted from [`apply_effective_style`] so that
/// body stays within the line budget): the resolved alignment and
/// wrap mode write the native layout, the resolved limits register
/// the existing [`UiTextLimits`] component when the limits system
/// must act (same predicate as `UiText` spawn), and the resolved
/// width basis is recorded on the root.
fn apply_effective_layout(
    commands: &mut Commands,
    entity: Entity,
    layout: &mut TextLayout,
    limits: Option<&UiTextLimits>,
    limits_suppressed: bool,
    width_basis: Option<&mut UiTextWidthBasis>,
    effective: &EffectiveUiTextStyle,
    direction: Option<TextDirection>,
) {
    let justify = effective.align.to_justify_with_direction(direction);
    if layout.justify != justify {
        layout.justify = justify;
    }
    // `maxLines == 1` forces no-wrap shaping, exactly as at spawn
    // (`widgets/text.dart:407-424` shaping note in `UiText`).
    let line_break = if effective.soft_wrap && effective.max_lines != Some(1) {
        LineBreak::WordBoundary
    } else {
        LineBreak::NoWrap
    };
    if layout.linebreak != line_break {
        layout.linebreak = line_break;
    }
    // A suppressed entity (selectable-text paint owns its sections)
    // never gains a limits registration from a live re-derivation:
    // skip the registration reconciliation entirely (including the
    // no-op downgrade below, which would itself register).
    let desired_limits = (effective.max_lines.is_some()
        || effective.overflow != UiTextOverflow::Clip
        || line_break == LineBreak::NoWrap)
        .then_some(UiTextLimits {
            max_lines: effective.max_lines,
            overflow: effective.overflow,
        });
    if !limits_suppressed {
        match (desired_limits, limits) {
            (Some(desired), Some(current)) => {
                if *current != desired {
                    commands.entity(entity).insert(desired);
                }
            }
            (Some(desired), None) => {
                commands.entity(entity).insert(desired);
            }
            (None, Some(current)) => {
                // The resolved limits no longer need enforcement, but a
                // previously registered (and possibly truncating) limits
                // component must not simply vanish: the limits system only
                // acts on registered entities, so removing it would leave
                // truncated text unrestored. Downgrade it to the no-op
                // unlimited/`clip` registration instead — the limits
                // change makes that system restore the authored originals
                // and re-evaluate (which then fits). Entities that never
                // needed limits keep having none (the `(None, None)` arm).
                let noop = UiTextLimits {
                    max_lines: None,
                    overflow: UiTextOverflow::Clip,
                };
                if *current != noop {
                    commands.entity(entity).insert(noop);
                }
            }
            (None, None) => {}
        }
    }
    match width_basis {
        Some(basis) => {
            if *basis != effective.text_width_basis {
                *basis = effective.text_width_basis;
            }
        }
        None => {
            commands.entity(entity).insert(effective.text_width_basis);
        }
    }
}

/// Default-text-style container mirroring Flutter's `DefaultTextStyle`
/// (`widgets/text.dart:55-73`): a node carrying [`UiDefaultTextStyle`]
/// for its subtree.
///
/// Unlike Flutter's inherited widget it owns a real node (like its
/// animated sibling [`AnimatedDefaultTextStyle`](crate::motion::AnimatedDefaultTextStyle)
/// and the scaler/typography ancestors), because Bevy ancestors are
/// entities: the component sits on this node and
/// [`sync_ui_text_style_system`] resolves it for every descendant.
/// Nested containers compose per field (nearest wins per property).
pub struct DefaultTextStyle {
    default_style: UiDefaultTextStyle,
    style: UiStyle,
    children: Vec<AnyUiElement>,
}

impl DefaultTextStyle {
    /// Creates a container establishing `style` for its children.
    #[must_use]
    pub fn new(style: UiDefaultTextStyle) -> Self {
        Self {
            default_style: style,
            style: UiStyle::default(),
            children: Vec::new(),
        }
    }

    /// Returns the default style this container establishes.
    #[must_use]
    pub const fn default_style(&self) -> &UiDefaultTextStyle {
        &self.default_style
    }
}

impl Styled for DefaultTextStyle {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for DefaultTextStyle {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for DefaultTextStyle {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            default_style,
            style,
            children,
        } = self;
        let entity = style.spawn_node_entity(commands, parent);
        commands.entity(entity).insert(default_style);
        attach_local_opacity(commands, entity, &style);
        spawn_children(children, commands, entity);
        entity
    }
}

#[cfg(test)]
mod tests {
    use super::super::text::{UiTextAlign, UiTextWidthBasis};
    use super::super::text_limits::UiTextOverflow;
    use super::{UiDefaultTextStyle, UiTextBaseStyle, resolve_effective_style};
    use crate::media_query::MediaQueryData;
    use bevy::color::Color;
    use bevy::text::{FontWeight, FontWidth, LineHeight};

    #[test]
    fn explicit_base_wins_over_ancestor_and_media_bold_wins_over_both() {
        // Flutter `widgets/text.dart:726-733`: merged style first
        // (explicit child properties win), then a bold merge when the
        // platform requests bold text.
        let blue = Color::srgb(0.0, 0.0, 1.0);
        let base = UiTextBaseStyle {
            color: Some(blue),
            font_weight: Some(FontWeight::LIGHT),
            ..UiTextBaseStyle::default()
        };
        let ancestor = UiDefaultTextStyle::new()
            .color(Color::srgb(1.0, 0.0, 0.0))
            .font_weight(FontWeight::BOLD)
            .font_size(20.0);
        let plain = resolve_effective_style(&base, Some(&ancestor), None);
        assert_eq!(plain.color, blue, "explicit colour wins");
        assert_eq!(plain.weight, FontWeight::LIGHT, "explicit weight wins");
        assert_eq!(plain.font_size, 20.0, "unset size inherits");

        let bold_media = MediaQueryData::default().with_bold_text(true);
        let bold = resolve_effective_style(&base, Some(&ancestor), Some(&bold_media));
        assert_eq!(bold.weight, FontWeight::BOLD, "boldText forces bold");
    }

    #[test]
    fn media_spacing_overrides_replace_base_and_ancestor() {
        // Flutter `widgets/text.dart:737-750`: the spacing overrides
        // merge over the effective (already inherited) style.
        let base = UiTextBaseStyle {
            line_height: Some(LineHeight::RelativeToFont(1.1)),
            letter_spacing: Some(1.0),
            ..UiTextBaseStyle::default()
        };
        let ancestor = UiDefaultTextStyle::new()
            .line_height(LineHeight::RelativeToFont(1.3))
            .letter_spacing(2.0);
        let media = MediaQueryData::default()
            .with_line_height_scale_factor_override(Some(1.6))
            .with_letter_spacing_override(Some(-0.5));
        let effective = resolve_effective_style(&base, Some(&ancestor), Some(&media));
        assert_eq!(effective.line_height, LineHeight::RelativeToFont(1.6));
        assert_eq!(effective.letter_spacing, -0.5);

        // Without overrides the explicit base still wins.
        let plain = resolve_effective_style(&base, Some(&ancestor), None);
        assert_eq!(plain.line_height, LineHeight::RelativeToFont(1.1));
        assert_eq!(plain.letter_spacing, 1.0);
    }

    #[test]
    fn unset_fields_fall_back_to_ui_text_defaults() {
        // Flutter `painting/text_style.dart:530-532`: white, 14px.
        let effective = resolve_effective_style(&UiTextBaseStyle::default(), None, None);
        assert_eq!(effective.color, Color::WHITE);
        assert_eq!(effective.font_size, 14.0);
        assert_eq!(effective.weight, FontWeight::NORMAL);
        assert_eq!(effective.width, FontWidth::NORMAL);
        assert_eq!(effective.background_color, None);
        assert_eq!(effective.locale, None);
        // Flutter defaults for the widget-level layout fields
        // (`widgets/text.dart:63-73`): start, wrap on, clip, unlimited,
        // parent width basis.
        assert_eq!(effective.align, UiTextAlign::Start);
        assert!(effective.soft_wrap);
        assert_eq!(effective.overflow, UiTextOverflow::Clip);
        assert_eq!(effective.max_lines, None);
        assert_eq!(effective.text_width_basis, UiTextWidthBasis::Parent);
    }

    #[test]
    fn ancestor_layout_fields_fill_unset_base_and_explicit_base_wins() {
        // Flutter `widgets/text.dart:766-804`: `textAlign ?? default.
        // textAlign ?? start`, `softWrap ?? default.softWrap`,
        // `overflow ?? default.overflow`, `maxLines ?? default.
        // maxLines`, `textWidthBasis ?? default.textWidthBasis`.
        let ancestor = UiDefaultTextStyle::new()
            .align(UiTextAlign::Center)
            .soft_wrap(false)
            .overflow(UiTextOverflow::Ellipsis)
            .max_lines(2)
            .text_width_basis(UiTextWidthBasis::LongestLine);
        let inherited = resolve_effective_style(&UiTextBaseStyle::default(), Some(&ancestor), None);
        assert_eq!(inherited.align, UiTextAlign::Center);
        assert!(!inherited.soft_wrap);
        assert_eq!(inherited.overflow, UiTextOverflow::Ellipsis);
        assert_eq!(inherited.max_lines, Some(2));
        assert_eq!(inherited.text_width_basis, UiTextWidthBasis::LongestLine);

        let base = UiTextBaseStyle {
            align: Some(UiTextAlign::End),
            soft_wrap: Some(true),
            overflow: Some(UiTextOverflow::Fade),
            max_lines: Some(3),
            text_width_basis: Some(UiTextWidthBasis::Parent),
            ..UiTextBaseStyle::default()
        };
        let explicit = resolve_effective_style(&base, Some(&ancestor), None);
        assert_eq!(explicit.align, UiTextAlign::End, "explicit align wins");
        assert!(explicit.soft_wrap, "explicit softWrap wins");
        assert_eq!(explicit.overflow, UiTextOverflow::Fade);
        assert_eq!(explicit.max_lines, Some(3));
        assert_eq!(
            explicit.text_width_basis,
            UiTextWidthBasis::Parent,
            "explicit parent basis wins over the ancestor's longestLine"
        );
    }

    #[test]
    fn inherit_false_skips_ancestor_style_but_not_layout_or_media() {
        // Flutter `painting/text_style.dart:516-537` + `widgets/text.
        // dart:727-750`: with `inherit == false` the style is not
        // merged with the default style, but `boldText`/spacing
        // overrides still merge over it, and the widget-level layout
        // fallbacks (`widgets/text.dart:766-804`) still read the
        // ancestor default.
        let red = Color::srgb(1.0, 0.0, 0.0);
        let ancestor = UiDefaultTextStyle::new()
            .color(red)
            .font_size(20.0)
            .font_weight(FontWeight::BOLD)
            .letter_spacing(2.0)
            .align(UiTextAlign::Center)
            .overflow(UiTextOverflow::Ellipsis)
            .max_lines(2);
        let base = UiTextBaseStyle {
            inherit: false,
            ..UiTextBaseStyle::default()
        };
        let plain = resolve_effective_style(&base, Some(&ancestor), None);
        assert_eq!(plain.color, Color::WHITE, "ancestor colour skipped");
        assert_eq!(plain.font_size, 14.0, "ancestor size skipped");
        assert_eq!(plain.weight, FontWeight::NORMAL, "ancestor weight skipped");
        assert_eq!(plain.letter_spacing, 0.0, "ancestor spacing skipped");
        assert_eq!(plain.align, UiTextAlign::Center, "layout still inherits");
        assert_eq!(plain.overflow, UiTextOverflow::Ellipsis);
        assert_eq!(plain.max_lines, Some(2));

        // Media overrides merge over the unmerged style regardless.
        let media = MediaQueryData::default()
            .with_bold_text(true)
            .with_letter_spacing_override(Some(-0.5))
            .with_line_height_scale_factor_override(Some(1.6));
        let overridden = resolve_effective_style(&base, Some(&ancestor), Some(&media));
        assert_eq!(
            overridden.weight,
            FontWeight::BOLD,
            "boldText still applies"
        );
        assert_eq!(overridden.letter_spacing, -0.5);
        assert_eq!(overridden.line_height, LineHeight::RelativeToFont(1.6));
        assert_eq!(
            overridden.color,
            Color::WHITE,
            "media does not revive ancestor"
        );
    }
}

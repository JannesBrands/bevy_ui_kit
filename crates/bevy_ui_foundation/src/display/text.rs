//! `UiText` and its alignment type (overflow/limits live in
//! `display::text_limits`, rich spans in `display::text_rich`).

use super::default_text_style::{UiTextBaseStyle, UiTextLocale};
use super::non_negative;
use super::text_limits::{UiTextLimits, UiTextOverflow};
use super::text_rich::{UiTextSpan, spawn_ui_text_spans};
use super::text_scaler::TextScaler;
use super::text_scaler_sync::UiTextBaseFontSize;
use crate::a11y::SemanticsProperties;
use crate::core::{IntoUiElement, Styled, UiStyle};
use crate::layout::{Directionality, TextDirection};
use crate::motion::IgnoreAnimatedTextStyle;
use crate::motion::helpers::attach_local_opacity;
use accesskit::Role;
use bevy::asset::Handle;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::picking::Pickable;
use bevy::text::{
    Font, FontFeatures, FontSize, FontSource, FontStyle, FontVariations, FontWeight, FontWidth,
    Justify, LetterSpacing, LineBreak, LineHeight, Strikethrough, StrikethroughColor,
    TextBackgroundColor, TextColor, TextFont, TextLayout, Underline, UnderlineColor,
};
use bevy::ui::widget::Text;
use bevy_a11y::AccessibilityNode;

/// Flutter's `kDefaultFontSize`, used by [`UiText`] when no size is authored.
pub const DEFAULT_TEXT_FONT_SIZE: f32 = 14.0;

/// Horizontal text alignment, mirroring Flutter's `TextAlign`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum UiTextAlign {
    /// Align to the leading edge (`TextAlign.start`, the Flutter default).
    #[default]
    Start,
    /// Align to the trailing edge (`TextAlign.end`).
    End,
    /// Align to the physical left edge (`TextAlign.left`).
    Left,
    /// Align to the physical right edge (`TextAlign.right`).
    Right,
    /// Center each line (`TextAlign.center`).
    Center,
    /// Stretch words to both edges (`TextAlign.justify`).
    Justify,
}

/// Marks a text whose font belongs to the system that assigned it, for
/// example a glyph of an icon font. App-wide font overrides skip it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct UiPinnedTextFont;

/// How the width of a text block is measured (Flutter's
/// `TextWidthBasis`, `painting/text_painter.dart:153-163`).
///
/// Carried as a resolved component on `UiText` roots (see [`UiText::text_width_basis`]). Bevy
/// 0.20/Parley has no intrinsic width-basis knob, so the resolved basis is recorded honestly
/// without claiming intrinsic-sizing effect, like the pre-existing measurement in
/// `display::text_layout_metrics`.
///
/// Applying the longest-line advance as the node width remains the documented follow-up
/// (re-audit TXT-09).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum UiTextWidthBasis {
    /// Multiline text takes the full width given by the parent;
    /// single-line text takes only the width it needs
    /// (`TextWidthBasis.parent`, the Flutter default).
    #[default]
    Parent,
    /// The width is exactly enough to contain the longest line
    /// (`TextWidthBasis.longestLine`).
    LongestLine,
}

impl UiTextAlign {
    /// Maps this alignment onto Bevy/Parley's [`Justify`].
    #[must_use]
    pub const fn to_justify(self) -> Justify {
        match self {
            Self::Start => Justify::Start,
            Self::End => Justify::End,
            Self::Left => Justify::Left,
            Self::Right => Justify::Right,
            Self::Center => Justify::Center,
            Self::Justify => Justify::Justified,
        }
    }

    /// Maps this alignment onto [`Justify`], resolving logical start/end against `direction`.
    ///
    /// The logical [`UiTextAlign::Start`]/[`UiTextAlign::End`] resolve the way Flutter resolves
    /// `TextAlign.start`/`end` against the ambient text direction (`widgets/text.dart` ›
    /// `textDirection`).
    ///
    /// Under [`TextDirection::Rtl`] start is the physical right edge and end the physical left.
    /// Physical alignments and `None` (no direction supplied, the historical behaviour) pass
    /// through unchanged.
    #[must_use]
    pub const fn to_justify_with_direction(self, direction: Option<TextDirection>) -> Justify {
        match (self, direction) {
            (Self::Start, Some(TextDirection::Rtl)) => Justify::Right,
            (Self::End, Some(TextDirection::Rtl)) => Justify::Left,
            _ => self.to_justify(),
        }
    }
}

/// Returns `factor` when it is a usable text scale, else the neutral `1.0`.
///
/// Delegates to the central foundation rule
/// ([`sanitize_text_scale_factor`](super::sanitize_text_scale_factor)): finite and `>= 0.0`
/// passes, including `0.0`, which Flutter allows (`TextScaler.linear(0)`, `text_scaler.dart:79`)
/// and which scales the text to zero.
///
/// Non-finite or negative factors collapse to `1.0`. There is no range clamp.
const fn sanitized_text_scale(factor: f32) -> f32 {
    super::sanitize_text_scale_factor(factor)
}

/// Text primitive mirroring Flutter's `Text` widget.
///
/// Styles resolve in layers (see `display::default_text_style`): an explicit builder value wins,
/// then the nearest [`UiDefaultTextStyle`](super::UiDefaultTextStyle) ancestor fills unset fields
/// per property, with the media-query `boldText`/spacing overrides applied last.
///
/// The whole chain is live through
/// [`sync_ui_text_style_system`](super::sync_ui_text_style_system), with no respawn.
///
/// Builder calls are tracked as explicit ([`UiTextBaseStyle`](super::UiTextBaseStyle)); direct
/// field writes after [`UiText::new`] are likewise preserved as explicit whenever they differ
/// from the `UiText` default.
///
/// Writing the default value itself directly is indistinguishable from leaving the field
/// untouched, so use the builder to pin it explicitly.
///
/// Layout fields (`align`, `soft_wrap`, `overflow`, `max_lines`, `text_width_basis`) inherit from
/// the ancestor default exactly like Flutter's `Text` widget properties fall back to
/// `DefaultTextStyle` (`widgets/text.dart:766-804`).
///
/// [`Self::inherit`] gates only the *style* merge (`painting/text_style.dart:516-537`,
/// `widgets/text.dart:727-730`), never those widget-level fallbacks.
///
/// Documented gaps (Flutter `widgets/text.dart` fields Bevy 0.20/Parley cannot express and this
/// kit deliberately does not fake):
///
/// - No `StrutStyle` type or per-line strut height (F07 verdict: the uniform block [`LineHeight`]
///   is the available approximation), no hyphenation, no intrinsic `textWidthBasis.longestLine`
///   sizing and no `textHeightBehavior` (T28).
/// - The resolved width basis is carried on the root (see [`UiTextWidthBasis`]); an auto-sized
///   text node sizes to its full lines, which is exactly Flutter's default `textWidthBasis.parent`
///   (`widgets/text.dart:70,703-704`).
/// - No custom ellipsis string (the marker is always `…`).
/// - Word spacing, `decorationStyle`/`decorationThickness`, `textBaseline` and
///   `leadingDistribution` have no Bevy 0.20 components, so they are not fields either (the
///   media-query `wordSpacingOverride` is stored on `MediaQueryData` only).
/// - Font-family fallback lists ride on [`FontSource::Family`]/CSS lists through direct
///   `TextFont` edits.
/// - `locale` is metadata only (see [`UiTextLocale`](super::UiTextLocale)): Bevy 0.20 exposes no
///   Parley locale, so no shaping effect is claimed.
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the bool fields are Flutter `Text`/`TextStyle` surface parity (softWrap, underline, strikethrough, inherit) plus WP-4/WP-19-1 explicitness/opt-out tracking; grouping them would break the pub-field builder surface"
)]
pub struct UiText {
    /// Rendered string content.
    pub text: String,
    /// Font size in logical pixels.
    pub font_size: f32,
    /// Text fill color.
    pub color: Color,
    /// Optional explicit font face; falls back to Bevy's default font.
    pub font: Option<Handle<Font>>,
    /// Horizontal alignment (`TextAlign`, default `start`).
    pub align: UiTextAlign,
    /// Whether soft wrapping is enabled (`Text.softWrap`, default `true`).
    pub soft_wrap: bool,
    /// Overflow policy (`Text.overflow`, default `clip`); enforced by
    /// [`apply_ui_text_limits_system`](super::text_limits::apply_ui_text_limits_system)
    /// once the limits are recorded on spawn.
    pub overflow: UiTextOverflow,
    /// Maximum number of lines (`Text.maxLines`, default unlimited); enforced
    /// by [`apply_ui_text_limits_system`](super::text_limits::apply_ui_text_limits_system).
    pub max_lines: Option<usize>,
    /// Width measuring basis (`Text.textWidthBasis`, default [`UiTextWidthBasis::Parent`]).
    ///
    /// Inherits from the ancestor default when neither the builder nor a non-default direct
    /// write set it. The style sync resolves it onto the root as a [`UiTextWidthBasis`]
    /// component (see the enum docs for the documented intrinsic-sizing gap).
    pub text_width_basis: UiTextWidthBasis,
    /// Whether this text's style merges with the nearest ancestor default style
    /// (`TextStyle.inherit`, `painting/text_style.dart:516-537`, default `true`).
    ///
    /// With `false` the style sync skips the ancestor-style merge: unset style fields fall back
    /// to the `UiText` defaults (white, 14 px, normal weight).
    ///
    /// The media-query `boldText`/spacing overrides still apply last
    /// (`widgets/text.dart:727-750`), and the widget-level layout fallbacks (`align`, `soft_wrap`,
    /// `overflow`, `max_lines`, `text_width_basis`) still resolve from the ancestor default
    /// exactly as in Flutter (`widgets/text.dart:766-804`).
    pub inherit: bool,
    /// Optional line height (`TextStyle.height`).
    pub line_height: Option<LineHeight>,
    /// Optional letter spacing in logical pixels (`TextStyle.letterSpacing`).
    pub letter_spacing: Option<f32>,
    /// Optional font weight (`TextStyle.fontWeight`).
    pub font_weight: Option<FontWeight>,
    /// Optional font slant (`TextStyle.fontStyle`).
    pub font_style: Option<FontStyle>,
    /// Optional `OpenType` features (`TextStyle.fontFeatures`).
    pub font_features: Option<FontFeatures>,
    /// Whether the text is underlined (`TextDecoration.underline`).
    pub underline: bool,
    /// Optional underline color (`TextStyle.decorationColor`).
    pub underline_color: Option<Color>,
    /// Whether the text is struck through (`TextDecoration.lineThrough`).
    pub strikethrough: bool,
    /// Optional strikethrough color (`TextStyle.decorationColor`).
    pub strikethrough_color: Option<Color>,
    /// Widget-local linear text scaler (`Text.textScaler` linear factor, default `1.0`);
    /// non-finite or negative values sanitize to `1.0` at spawn, `0.0` is legal and scales to
    /// zero.
    ///
    /// When the sanitised factor is not `1.0`, spawn inserts it as a [`TextScaler::Linear`]
    /// component on the text entity, where it *replaces* any ancestor scaler for this text and its
    /// spans, like Flutter's `Text.textScaler` (`widgets/text.dart:755-760`).
    ///
    /// At exactly `1.0` nothing is inserted and the nearest ancestor scaler (or the identity)
    /// applies.
    ///
    /// The factor itself is read at spawn (a changed builder factor needs a respawn), but the
    /// inserted component and any ancestor scaler are live: editing them re-sizes the text
    /// through the scaler sync with no respawn (see [`UiTextBaseFontSize`]).
    ///
    /// Only applies while [`Self::text_scaler`] is `None`: when both are set (builder chaining or
    /// direct field writes), the explicit scaler wins at spawn.
    pub text_scale: f32,
    /// Widget-local text scaler (`Text.textScaler` full form, `widgets/text.dart:755-760`); `None`
    /// (the default) leaves the legacy linear [`Self::text_scale`] factor in charge.
    ///
    /// When set, spawn sanitises and inserts the scaler as a [`TextScaler`] component on the text
    /// entity, always, even when it resolves to `1.0`.
    ///
    /// `NoScaling` (and an explicit `Linear(1.0)`) therefore deliberately shadows every ancestor
    /// scaler and the media-query global for this text and its spans, exactly like Flutter's
    /// per-widget `textScaler` replacing the ambient `MediaQuery` scaler.
    ///
    /// The spawn-time font size is the base times `resolve_factor(1.0)`; the scaler sync then
    /// resolves the component against the media-query global live, with no respawn.
    pub text_scaler: Option<TextScaler>,
    /// Optional base text direction (`Text.textDirection`).
    ///
    /// It resolves the logical [`UiTextAlign::Start`]/[`UiTextAlign::End`] alignments at spawn via
    /// [`UiTextAlign::to_justify_with_direction`].
    ///
    /// When `None`, spawn falls back to the ambient `Directionality` scope
    /// ([`Directionality::current`], Flutter's `Directionality.of` default,
    /// `widgets/basic.dart:202-204`; `widgets/text.dart:620-621`), and the style sync further
    /// honors a runtime [`UiDirectionality`](super::UiDirectionality) ancestor (see the precedence
    /// in `display::text_direction`).
    ///
    /// Only when no direction exists anywhere does the historical physical mapping apply.
    pub direction: Option<TextDirection>,
    /// Optional text background color (`TextStyle.backgroundColor`,
    /// `painting/text_style.dart:485,558`), passed through to Bevy's
    /// [`TextBackgroundColor`] at spawn. `None` (the default) paints no
    /// background.
    pub background_color: Option<Color>,
    /// Optional font width (`TextFont.width`), passed through at spawn.
    pub font_width: Option<FontWidth>,
    /// Optional locale tag (`Text.locale`, `widgets/text.dart:623-632`),
    /// carried as [`UiTextLocale`](super::UiTextLocale) metadata on the
    /// text node. Bevy 0.20/Parley exposes no locale shaping here, so
    /// this asserts no shaping effect; hosts may read it to order font
    /// fallbacks.
    pub locale: Option<String>,
    /// Whether an enclosing `AnimatedDefaultTextStyle` must leave this
    /// text alone (spawn inserts
    /// [`IgnoreAnimatedTextStyle`](crate::motion::IgnoreAnimatedTextStyle)).
    /// Default `false`: the animated host keeps its documented override
    /// semantics for this text.
    pub ignore_animated_text_style: bool,
    /// Optional variable-font variation axes (`TextStyle.fontVariations`)
    /// passed through to [`TextFont::font_variations`] at spawn.
    pub font_variations: Option<FontVariations>,
    /// Styled runs appended after [`Self::text`] as Bevy
    /// [`TextSpan`](bevy::text::TextSpan) children (`Text.rich`),
    /// empty by default.
    pub spans: Vec<UiTextSpan>,
    /// Optional accessible name (`Text.semanticsLabel`).
    ///
    /// When set (and non-empty) spawn attaches `SemanticsProperties` (role [`Role::Label`]) and
    /// its synced [`AccessibilityNode`], so screen readers announce it instead of the glyphs.
    ///
    /// There is deliberately no `semanticsIdentifier`: the ECS entity is the node identity. The
    /// limits-truncated original is *not* auto-labelled (the properties sync owns the node label);
    /// hosts that want it read
    /// [`UiTextTruncationState::original`](super::text_limits::UiTextTruncationState::original).
    pub semantics_label: Option<String>,
    /// Layout and visual style applied to the underlying [`bevy::ui::Node`].
    pub style: UiStyle,
    /// Whether [`Self::size`] ran. Private explicitness tracking for
    /// the default-style inheritance (see the struct docs).
    explicit_font_size: bool,
    /// Whether [`Self::color`] ran (same tracking as above).
    explicit_color: bool,
    /// Whether [`Self::align`] ran (same tracking as above).
    explicit_align: bool,
    /// Whether [`Self::soft_wrap`]/[`Self::no_wrap`] ran.
    explicit_soft_wrap: bool,
    /// Whether [`Self::overflow`] ran.
    explicit_overflow: bool,
    /// Whether [`Self::text_width_basis`] ran.
    explicit_text_width_basis: bool,
}

impl UiText {
    /// Creates a text primitive with Flutter's default 14 px font size and white color.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            font_size: DEFAULT_TEXT_FONT_SIZE,
            color: Color::WHITE,
            font: None,
            align: UiTextAlign::Start,
            soft_wrap: true,
            overflow: UiTextOverflow::Clip,
            max_lines: None,
            text_width_basis: UiTextWidthBasis::Parent,
            inherit: true,
            line_height: None,
            letter_spacing: None,
            font_weight: None,
            font_style: None,
            font_features: None,
            underline: false,
            underline_color: None,
            strikethrough: false,
            strikethrough_color: None,
            text_scale: 1.0,
            text_scaler: None,
            direction: None,
            background_color: None,
            font_width: None,
            locale: None,
            ignore_animated_text_style: false,
            font_variations: None,
            spans: Vec::new(),
            semantics_label: None,
            style: UiStyle::default(),
            explicit_font_size: false,
            explicit_color: false,
            explicit_align: false,
            explicit_soft_wrap: false,
            explicit_overflow: false,
            explicit_text_width_basis: false,
        }
    }

    /// Sets the font size in logical pixels. Negative values become `0.0`.
    ///
    /// Marks the size explicit for the default-style inheritance (see the
    /// struct docs).
    #[must_use]
    pub const fn size(mut self, font_size: f32) -> Self {
        self.font_size = non_negative(font_size);
        self.explicit_font_size = true;
        self
    }

    /// Sets the text fill color. Marks the color explicit for the
    /// default-style inheritance (see the struct docs).
    #[must_use]
    pub const fn color(mut self, color: Color) -> Self {
        self.color = color;
        self.explicit_color = true;
        self
    }

    /// Sets an explicit font face.
    #[must_use]
    pub fn font(mut self, font: Handle<Font>) -> Self {
        self.font = Some(font);
        self
    }

    /// Sets the horizontal alignment (`TextAlign`). Marks the alignment
    /// explicit for the default-style inheritance (see the struct docs).
    #[must_use]
    pub const fn align(mut self, align: UiTextAlign) -> Self {
        self.align = align;
        self.explicit_align = true;
        self
    }

    /// Enables or disables soft wrapping (`Text.softWrap`). Marks the
    /// flag explicit for the default-style inheritance.
    #[must_use]
    pub const fn soft_wrap(mut self, soft_wrap: bool) -> Self {
        self.soft_wrap = soft_wrap;
        self.explicit_soft_wrap = true;
        self
    }

    /// Disables soft wrapping, breaking only at explicit newlines
    /// (`TextOverflow.visible`-style rows).
    #[must_use]
    pub const fn no_wrap(mut self) -> Self {
        self.soft_wrap = false;
        self.explicit_soft_wrap = true;
        self
    }

    /// Sets the overflow policy (`Text.overflow`). Marks the policy
    /// explicit for the default-style inheritance.
    #[must_use]
    pub const fn overflow(mut self, overflow: UiTextOverflow) -> Self {
        self.overflow = overflow;
        self.explicit_overflow = true;
        self
    }

    /// Sets the width measuring basis (`Text.textWidthBasis`). Marks
    /// the basis explicit for the default-style inheritance.
    #[must_use]
    pub const fn text_width_basis(mut self, basis: UiTextWidthBasis) -> Self {
        self.text_width_basis = basis;
        self.explicit_text_width_basis = true;
        self
    }

    /// Sets whether the style merges with the ancestor default style
    /// (`TextStyle.inherit`, `painting/text_style.dart:516-537`); see
    /// [`Self::inherit`]. The builder form exists so the flag can be
    /// chained fluently; a direct `inherit = false` field write at
    /// spawn is honoured identically.
    #[must_use]
    pub const fn inherit(mut self, inherit: bool) -> Self {
        self.inherit = inherit;
        self
    }

    /// Clamps the rendered text to `max_lines` lines (`Text.maxLines`, must be `>= 1`).
    #[must_use]
    pub fn max_lines(mut self, max_lines: usize) -> Self {
        self.max_lines = Some(max_lines.max(1));
        self
    }

    /// Sets a line height relative to the font size (`TextStyle.height`).
    ///
    /// Exactly `0.0` is allowed (Flutter asserts only against `NaN` for
    /// `height`, `painting/text_style.dart`): it requests zero-height
    /// lines. Negative and non-finite factors are ignored.
    #[must_use]
    pub fn line_height(mut self, factor: f32) -> Self {
        if factor.is_finite() && factor >= 0.0 {
            self.line_height = Some(LineHeight::RelativeToFont(factor));
        }
        self
    }

    /// Sets an absolute line height in logical pixels.
    #[must_use]
    pub fn line_height_px(mut self, px: f32) -> Self {
        if px.is_finite() && px >= 0.0 {
            self.line_height = Some(LineHeight::Px(px));
        }
        self
    }

    /// Sets letter spacing in logical pixels (`TextStyle.letterSpacing`).
    ///
    /// Non-finite values are ignored.
    #[must_use]
    pub const fn letter_spacing(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.letter_spacing = Some(px);
        }
        self
    }

    /// Sets the font weight (`TextStyle.fontWeight`).
    #[must_use]
    pub const fn weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = Some(weight);
        self
    }

    /// Sets the font slant (`TextStyle.fontStyle`).
    #[must_use]
    pub const fn font_style(mut self, style: FontStyle) -> Self {
        self.font_style = Some(style);
        self
    }

    /// Sets `OpenType` features (`TextStyle.fontFeatures`).
    #[must_use]
    pub fn font_features(mut self, features: FontFeatures) -> Self {
        self.font_features = Some(features);
        self
    }

    /// Draws an underline, optionally in `color` (`TextDecoration.underline`).
    #[must_use]
    pub const fn underline(mut self, color: Option<Color>) -> Self {
        self.underline = true;
        self.underline_color = color;
        self
    }

    /// Draws a strikethrough, optionally in `color` (`TextDecoration.lineThrough`).
    #[must_use]
    pub const fn strikethrough(mut self, color: Option<Color>) -> Self {
        self.strikethrough = true;
        self.strikethrough_color = color;
        self
    }

    /// Sets the widget-local linear scaler factor (`Text.textScaler`
    /// linear factor); non-finite or negative factors sanitize to
    /// `1.0`, `0.0` scales to zero. Applies only while no explicit
    /// [`Self::text_scaler`] is set. See [`Self::text_scale`].
    #[must_use]
    pub const fn text_scale(mut self, factor: f32) -> Self {
        self.text_scale = sanitized_text_scale(factor);
        self
    }

    /// Sets the widget-local text scaler (`Text.textScaler` full form,
    /// `widgets/text.dart:755-760`): spawn inserts it as a [`TextScaler`] component on the text
    /// entity, where it *replaces* any ancestor scaler and the media-query global for this text and
    /// its spans.
    ///
    /// That includes `NoScaling`, which therefore ignores the global factor. When set, it takes
    /// precedence over the legacy [`Self::text_scale`] factor regardless of builder order. See
    /// [`Self::text_scaler`].
    #[must_use]
    pub fn text_scaler(mut self, scaler: TextScaler) -> Self {
        self.text_scaler = Some(scaler.sanitized());
        self
    }

    /// Sets the base text direction (`Text.textDirection`); logical
    /// start/end alignment resolves against it at spawn. See
    /// [`Self::direction`].
    #[must_use]
    #[allow(
        clippy::same_name_method,
        reason = "pre-existing inherent text-direction setter; it shadows the Styled inline-direction setter by design"
    )]
    pub const fn direction(mut self, direction: Option<TextDirection>) -> Self {
        self.direction = direction;
        self
    }

    /// Sets the variable-font variation axes (`TextStyle.fontVariations`),
    /// passed through to [`TextFont::font_variations`] at spawn.
    #[must_use]
    pub fn font_variations(mut self, variations: FontVariations) -> Self {
        self.font_variations = Some(variations);
        self
    }

    /// Sets the text background color (`TextStyle.backgroundColor`),
    /// passed through to [`TextBackgroundColor`] at spawn.
    #[must_use]
    pub const fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Sets the font width, passed through to [`TextFont::width`] at
    /// spawn.
    #[must_use]
    pub const fn font_width(mut self, width: FontWidth) -> Self {
        self.font_width = Some(width);
        self
    }

    /// Sets the locale tag (`Text.locale`) as
    /// [`UiTextLocale`](super::UiTextLocale) metadata; see
    /// [`Self::locale`]. An empty tag is stored verbatim — hosts
    /// validate tags before relying on them.
    #[must_use]
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = Some(locale.into());
        self
    }

    /// Opts this text out of an enclosing `AnimatedDefaultTextStyle`
    /// (spawn inserts
    /// [`IgnoreAnimatedTextStyle`](crate::motion::IgnoreAnimatedTextStyle));
    /// see [`Self::ignore_animated_text_style`].
    #[must_use]
    pub const fn ignore_animated_text_style(mut self, ignore: bool) -> Self {
        self.ignore_animated_text_style = ignore;
        self
    }

    /// Replaces the styled runs appended after [`Self::text`] (`Text.rich`
    /// spans, recursively nestable via [`UiTextSpan::children`]); see
    /// [`UiTextSpan`]. Limits enforcement covers spanned blocks
    /// section by section (see `display::text_limits`).
    #[must_use]
    pub fn spans(mut self, spans: impl IntoIterator<Item = UiTextSpan>) -> Self {
        self.spans = spans.into_iter().collect();
        self
    }

    /// Sets the accessible name (`Text.semanticsLabel`); see
    /// [`Self::semantics_label`].
    #[must_use]
    pub fn semantics_label(mut self, label: impl Into<String>) -> Self {
        self.semantics_label = Some(label.into());
        self
    }
}

/// Spawns a single-section text entity from raw Bevy text components.
///
/// This is the low-level sibling of [`UiText::spawn_into`]: where `UiText` carries the full
/// Flutter-style builder surface (spans, scalers, limits, semantics), `spawn_text` is for
/// design-system spawners that already resolved their typography and colour binding and only need
/// the canonical entity shape.
///
/// That shape is [`Text`] + `font` + [`TextColor`] + the caller's theme binding component +
/// [`Pickable::IGNORE`] (plus `ChildOf(parent)` when `parent` is `Some`).
///
/// The binding component is carried opaquely: `B` is whatever theme-binding component the host
/// design system uses (MD3's `ThemeTextColor(SemanticToken)`, Cupertino's
/// `CupertinoTextColor(CupertinoDynamicColor)`, or any other `Component`), and `resolve_color`
/// maps it to the initial [`TextColor`] painted at spawn.
///
/// Runtime re-resolution stays with the design system's own sync system, exactly as today.
///
/// # Examples (adoption sketches, not compiled)
///
/// ```ignore
/// // MD3: binding is ThemeTextColor, resolver reads the scheme.
/// let token = SemanticToken::OnSurface;
/// spawn_text(commands, Some(parent), label, font, ThemeTextColor::new(token),
///     |binding| theme.color_scheme().color(binding.0));
/// // Cupertino: binding is CupertinoTextColor, resolver reads the theme.
/// spawn_text(commands, Some(parent), label, font, CupertinoTextColor(color),
///     |binding| theme.resolve(binding.0));
/// ```
pub fn spawn_text<B, R>(
    commands: &mut Commands,
    parent: Option<Entity>,
    text: impl Into<String>,
    font: TextFont,
    binding: B,
    resolve_color: R,
) -> Entity
where
    B: Component,
    R: FnOnce(&B) -> Color,
{
    let color = resolve_color(&binding);
    let mut entity_commands = commands.spawn((
        Text::new(text.into()),
        font,
        TextColor(color),
        binding,
        Pickable::IGNORE,
    ));
    if let Some(parent) = parent {
        entity_commands.insert(ChildOf(parent));
    }
    entity_commands.id()
}

impl Styled for UiText {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl IntoUiElement for UiText {
    #[allow(
        clippy::too_many_lines,
        reason = "spawn composition root: destructure, scale/direction resolution, then delegation to the span/decoration/limits insert helpers; splitting further would pass the whole destructured style through a throwaway config struct"
    )]
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            text,
            font_size,
            color,
            font,
            align,
            soft_wrap,
            overflow,
            max_lines,
            text_width_basis,
            inherit,
            line_height,
            letter_spacing,
            font_weight,
            font_style,
            font_features,
            underline,
            underline_color,
            strikethrough,
            strikethrough_color,
            text_scale,
            text_scaler,
            direction,
            background_color,
            font_width,
            locale,
            ignore_animated_text_style,
            font_variations,
            spans,
            semantics_label,
            style,
            explicit_font_size,
            explicit_color,
            explicit_align,
            explicit_soft_wrap,
            explicit_overflow,
            explicit_text_width_basis,
        } = self;

        let entity = style.spawn_node_entity(commands, parent);
        // Flutter `widgets/text.dart:670-671`: "If this is 1, text
        // will not wrap" — `maxLines: 1` forces no-wrap shaping even
        // with `softWrap` enabled, so the single line's intrinsics
        // are right from the first layout instead of being wrapped
        // first and string-rewritten afterwards.
        let linebreak = if soft_wrap && max_lines != Some(1) {
            LineBreak::WordBoundary
        } else {
            LineBreak::NoWrap
        };
        // The authored size is the unscaled base the scaler sync
        // re-derives from; the widget-local scaler rides a component
        // inserted below (Flutter `Text.textScaler` replace
        // semantics), so the spawn-time size is `base * factor`
        // exactly as before. An explicit `text_scaler` wins over
        // the legacy linear factor when both are field-written;
        // direct writes are sanitized here too.
        let scale = sanitized_text_scale(text_scale);
        let local_scaler = text_scaler.map(|scaler| scaler.sanitized());
        let spawn_factor = local_scaler
            .as_ref()
            .map_or(scale, |scaler| scaler.resolve_factor(1.0));
        let base_font_size = non_negative(font_size);
        // Ambient `Directionality` (Flutter's default text direction,
        // `widgets/text.dart:620-621,766-768`): an explicit direction
        // wins, the spawn scope fills in, and `None` keeps the
        // historical physical mapping until the style sync resolves a
        // runtime `UiDirectionality` ancestor.
        let ambient_direction = Directionality::current();
        let resolved_direction = direction.or(ambient_direction);
        // The authored base the style sync re-derives from: builder-set
        // fields are explicit (`Some`), everything else inherits. A
        // direct field write after `new()` that differs from the
        // `UiText` default counts as explicit too (see the struct
        // docs), so `let mut t = UiText::new(..); t.align = Center;`
        // keeps its alignment against an ancestor default. The
        // spawn-time components below paint the authored values; the
        // first sync pass applies any ancestor default/media override.
        let base_style = UiTextBaseStyle {
            color: (explicit_color || color != Color::WHITE).then_some(color),
            font_size: (explicit_font_size
                || base_font_size.to_bits() != DEFAULT_TEXT_FONT_SIZE.to_bits())
            .then_some(base_font_size),
            font_weight,
            font_style,
            font_features: font_features.clone(),
            font_variations: font_variations.clone(),
            font_width,
            background_color,
            line_height,
            letter_spacing,
            locale: locale.clone(),
            align: (explicit_align || align != UiTextAlign::Start).then_some(align),
            soft_wrap: (explicit_soft_wrap || !soft_wrap).then_some(soft_wrap),
            overflow: (explicit_overflow || overflow != UiTextOverflow::Clip).then_some(overflow),
            max_lines,
            text_width_basis: (explicit_text_width_basis
                || text_width_basis != UiTextWidthBasis::Parent)
                .then_some(text_width_basis),
            inherit,
            direction,
            spawn_direction: ambient_direction,
        };
        let mut text_font = TextFont {
            font: font.map_or_default(FontSource::from),
            font_size: FontSize::Px(base_font_size * spawn_factor),
            ..TextFont::default()
        };
        if let Some(weight) = font_weight {
            text_font.weight = weight;
        }
        if let Some(style) = font_style {
            text_font.style = style;
        }
        if let Some(features) = font_features {
            text_font.font_features = features;
        }
        if let Some(variations) = font_variations {
            text_font.font_variations = variations;
        }
        if let Some(width) = font_width {
            text_font.width = width;
        }
        commands.entity(entity).insert((
            Text::new(text),
            text_font.clone(),
            UiTextBaseFontSize::new(base_font_size),
            base_style.clone(),
            TextColor(color),
            TextLayout::new(
                align.to_justify_with_direction(resolved_direction),
                linebreak,
            ),
        ));
        // The spawn-time width basis paints the authored explicit
        // value; the style sync re-derives the resolved basis
        // (ancestor/default) on its first pass.
        if let Some(basis) = base_style.text_width_basis {
            commands.entity(entity).insert(basis);
        }
        insert_ui_text_local_scaler(commands, entity, local_scaler, scale);
        spawn_ui_text_spans(
            commands,
            entity,
            &text_font,
            color,
            spawn_factor,
            base_font_size,
            &base_style,
            spans,
        );
        insert_ui_text_decorations(
            commands,
            entity,
            line_height,
            letter_spacing,
            underline,
            underline_color,
            strikethrough,
            strikethrough_color,
            background_color,
            locale,
            ignore_animated_text_style,
        );
        // `Clip`+`NoWrap` registers too: a no-wrap line wider than
        // the content box overflows by width alone (no `max_lines`
        // needed), and clip is exactly the policy that must cut it.
        // `max_lines == Some(1)` already registers via `is_some()`
        // and now also shapes `NoWrap` above.
        insert_ui_text_limits_and_semantics(
            commands,
            entity,
            (max_lines.is_some()
                || overflow != UiTextOverflow::Clip
                || linebreak == LineBreak::NoWrap)
                .then_some(UiTextLimits {
                    max_lines,
                    overflow,
                }),
            semantics_label,
        );
        attach_local_opacity(commands, entity, &style);
        entity
    }
}

/// Inserts the widget-local [`TextScaler`] for a spawned `UiText`.
///
/// Kept out of `spawn_into` so the spawn body stays within the line budget. The inserted scaler
/// becomes the nearest at-or-above scaler for the root and its spans.
///
/// An explicit `text_scaler` always inserts (even when it resolves to `1.0`: `NoScaling` must
/// shadow the ambient scalers). The legacy linear factor inserts only when non-neutral, so at
/// exactly `1.0` an ancestor scaler (or the media-query global) applies.
///
/// Bit comparison: the sanitised factor passes through unchanged, so only an authored/sanitised
/// exact `1.0` is neutral.
fn insert_ui_text_local_scaler(
    commands: &mut Commands,
    entity: Entity,
    local_scaler: Option<TextScaler>,
    scale: f32,
) {
    if let Some(scaler) = local_scaler {
        commands.entity(entity).insert(scaler);
    } else if scale.to_bits() != 1.0_f32.to_bits() {
        commands.entity(entity).insert(TextScaler::linear(scale));
    }
}

/// Inserts the optional decoration components (line height, letter
/// spacing, underline/strikethrough and their colors, background
/// color, locale metadata, animated-style opt-out) for a spawned
/// `UiText` (kept out of `spawn_into` so the spawn body stays within
/// the line budget).
#[expect(
    clippy::too_many_arguments,
    reason = "each decoration toggle/color is an independent optional component insert; grouping them would invent a throwaway config type for one call site"
)]
fn insert_ui_text_decorations(
    commands: &mut Commands,
    entity: Entity,
    line_height: Option<LineHeight>,
    letter_spacing: Option<f32>,
    underline: bool,
    underline_color: Option<Color>,
    strikethrough: bool,
    strikethrough_color: Option<Color>,
    background_color: Option<Color>,
    locale: Option<String>,
    ignore_animated_text_style: bool,
) {
    if let Some(line_height) = line_height {
        commands.entity(entity).insert(line_height);
    }
    if let Some(px) = letter_spacing {
        commands.entity(entity).insert(LetterSpacing::Px(px));
    }
    if underline {
        commands.entity(entity).insert(Underline);
    }
    if let Some(color) = underline_color {
        commands.entity(entity).insert(UnderlineColor(color));
    }
    if strikethrough {
        commands.entity(entity).insert(Strikethrough);
    }
    if let Some(color) = strikethrough_color {
        commands.entity(entity).insert(StrikethroughColor(color));
    }
    if let Some(color) = background_color {
        commands.entity(entity).insert(TextBackgroundColor(color));
    }
    if let Some(locale) = locale {
        commands.entity(entity).insert(UiTextLocale::new(locale));
    }
    if ignore_animated_text_style {
        commands.entity(entity).insert(IgnoreAnimatedTextStyle);
    }
}

/// Inserts the optional [`UiTextLimits`] record and semantics label
/// components for a spawned `UiText` (kept out of `spawn_into` so the
/// spawn body stays within the line budget).
fn insert_ui_text_limits_and_semantics(
    commands: &mut Commands,
    entity: Entity,
    limits: Option<UiTextLimits>,
    semantics_label: Option<String>,
) {
    if let Some(limits) = limits {
        commands.entity(entity).insert(limits);
    }
    if let Some(label) = semantics_label.filter(|label| !label.is_empty()) {
        let properties = SemanticsProperties::new(Role::Label).label(label);
        let node = properties.to_accesskit_node();
        commands
            .entity(entity)
            .insert((properties, AccessibilityNode(node)));
    }
}

#[cfg(test)]
mod tests {
    use super::super::text_limits::{UiTextLimits, UiTextOverflow};
    use super::{UiTextAlign, sanitized_text_scale, spawn_text};
    use crate::layout::TextDirection;
    use bevy::text::Justify;

    #[test]
    fn text_scale_sanitizes_non_finite_and_negative_factors_but_allows_zero() {
        // Flutter `TextScaler.linear(0)` is legal (`text_scaler.dart:79`):
        // `0.0` scales to zero instead of collapsing to `1.0`; only
        // non-finite or negative factors degrade to the neutral `1.0`.
        assert_eq!(sanitized_text_scale(1.0), 1.0);
        assert_eq!(sanitized_text_scale(2.5), 2.5);
        assert_eq!(sanitized_text_scale(0.0), 0.0);
        assert_eq!(sanitized_text_scale(-2.0), 1.0);
        assert_eq!(sanitized_text_scale(f32::NAN), 1.0);
        assert_eq!(sanitized_text_scale(f32::INFINITY), 1.0);
    }

    #[test]
    fn start_and_end_resolve_against_rtl_direction_only() {
        let rtl = Some(TextDirection::Rtl);
        let ltr = Some(TextDirection::Ltr);
        assert_eq!(
            UiTextAlign::Start.to_justify_with_direction(rtl),
            Justify::Right
        );
        assert_eq!(
            UiTextAlign::End.to_justify_with_direction(rtl),
            Justify::Left
        );
        assert_eq!(
            UiTextAlign::Start.to_justify_with_direction(ltr),
            Justify::Start
        );
        assert_eq!(
            UiTextAlign::End.to_justify_with_direction(ltr),
            Justify::End
        );
        assert_eq!(
            UiTextAlign::Start.to_justify_with_direction(None),
            Justify::Start
        );
        // Physical alignments never flip.
        assert_eq!(
            UiTextAlign::Left.to_justify_with_direction(rtl),
            Justify::Left
        );
        assert_eq!(
            UiTextAlign::Right.to_justify_with_direction(rtl),
            Justify::Right
        );
        assert_eq!(
            UiTextAlign::Center.to_justify_with_direction(rtl),
            Justify::Center
        );
    }
    #[test]
    fn spawn_text_inserts_text_font_color_binding_and_pickable_ignore() {
        use bevy::color::Color;
        use bevy::ecs::hierarchy::ChildOf;
        use bevy::picking::Pickable;
        use bevy::text::{FontSize, TextColor, TextFont};

        // Characterization test for the generic spawn helper: the
        // binding component (here a `UiTextLimits` stand-in for a
        // design-system colour binding) is inserted verbatim, the
        // resolver closure supplies the initial `TextColor`, and the
        // text is not pickable.
        let mut app = bevy::app::App::new();
        let parent = app.world_mut().spawn_empty().id();
        let font = TextFont {
            font_size: FontSize::Px(20.0),
            ..TextFont::default()
        };
        let binding = UiTextLimits {
            max_lines: Some(2),
            overflow: UiTextOverflow::Ellipsis,
        };
        let entity = {
            let mut commands = app.world_mut().commands();
            spawn_text(
                &mut commands,
                Some(parent),
                "hello",
                font,
                binding,
                |limits| {
                    if limits.max_lines == Some(2) {
                        Color::srgb(1.0, 0.0, 0.0)
                    } else {
                        Color::srgb(0.0, 0.0, 1.0)
                    }
                },
            )
        };
        app.world_mut().flush();

        let world = app.world();
        assert_eq!(
            world
                .get::<bevy::ui::widget::Text>(entity)
                .map(|text| text.0.clone()),
            Some("hello".to_owned())
        );
        assert!(
            matches!(
                world.get::<TextFont>(entity).map(|font| font.font_size),
                Some(FontSize::Px(px)) if (px - 20.0).abs() < 1.0e-4
            ),
            "font size carried through"
        );
        assert!(
            world
                .get::<TextColor>(entity)
                .is_some_and(|color| color.0.to_srgba().red > 0.99),
            "resolver colour painted"
        );
        assert_eq!(world.get::<UiTextLimits>(entity), Some(&binding));
        assert!(
            world
                .get::<Pickable>(entity)
                .is_some_and(|pickable| !pickable.is_hoverable),
            "text does not pick"
        );
        assert_eq!(
            world.get::<ChildOf>(entity).map(ChildOf::parent),
            Some(parent)
        );
    }
}

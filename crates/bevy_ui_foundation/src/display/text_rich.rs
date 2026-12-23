//! Recursive `Text.rich` spans for [`UiText`](super::UiText)
//! (Flutter `painting/text_span.dart:79-112`: a span's `text`
//! precedes its `children`, each child a full styled span).
//!
//! Spans spawn as Bevy [`TextSpan`] entities in a hierarchy mirroring
//! the authored tree, so Bevy's own span walk shapes them depth-first
//! exactly like the flat form.
//!
//! Every property inherits per property: a span (or child span)
//! overrides only the fields it sets, the rest flows from its parent
//! span, then the `UiText` base, then the recorded [`UiTextBaseStyle`]
//! chain drives the live style sync.

use super::default_text_style::UiTextBaseStyle;
use super::non_negative;
use super::text_scaler_sync::UiTextBaseFontSize;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::picking::Pickable;
use bevy::text::{
    FontFeatures, FontSize, FontStyle, FontVariations, FontWeight, FontWidth, LetterSpacing,
    LineHeight, TextBackgroundColor, TextColor, TextFont, TextSpan,
};

/// One styled run inside a [`UiText`](super::UiText), mirroring a
/// Flutter `TextSpan` (`widgets/text.dart` › `Text.rich`,
/// `painting/text_span.dart:79-112`).
///
/// Every property is optional: at spawn a span inherits the base
/// style per property (fill color, font size after
/// `UiText::text_scale`, font weight, width, slant, features,
/// variations, line height, letter spacing, background color) from
/// its parent span — or the [`UiText`](super::UiText) base for
/// top-level spans — and overrides only the properties it sets.
///
/// The recorded span base style ([`UiTextBaseStyle`]) chains span →
/// parent span → root → ancestor default for the live style sync.
///
/// Spans are spawned as Bevy [`TextSpan`] children (recursively, via
/// [`UiTextSpan::children`]) of the text entity, in order, after the
/// base `UiText::text` string; a span's own `text` precedes its
/// children, as in Flutter.
///
/// Multi-section limits enforcement rewrites these sections per
/// [`UiTextLimits`](super::UiTextLimits).
///
/// Recognizers (`painting/text_span.dart:79-93`, `mouseCursor`,
/// `onEnter`/`onExit`) are deliberately not carried: Bevy 0.20 span
/// picking has no foundation callback surface yet, and spans stay
/// `Pickable::IGNORE` like the flat form always was.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiTextSpan {
    /// The span's string content (painted before its `children`).
    pub text: String,
    /// Optional fill color overriding the inherited color.
    pub color: Option<Color>,
    /// Optional font size in logical pixels overriding the inherited
    /// size (still multiplied by the widget-local scaler —
    /// `text_scaler` or legacy `text_scale` — at spawn).
    pub font_size: Option<f32>,
    /// Optional font weight overriding the inherited weight.
    pub font_weight: Option<FontWeight>,
    /// Optional font width overriding the inherited width.
    pub font_width: Option<FontWidth>,
    /// Optional text background color overriding the inherited
    /// background.
    pub background_color: Option<Color>,
    /// Optional font slant overriding the inherited slant.
    pub font_style: Option<FontStyle>,
    /// Optional OpenType features overriding the inherited features.
    pub font_features: Option<FontFeatures>,
    /// Optional variable-font variations overriding the inherited
    /// variations.
    pub font_variations: Option<FontVariations>,
    /// Optional line height overriding the inherited line height.
    pub line_height: Option<LineHeight>,
    /// Optional letter spacing (logical pixels) overriding the
    /// inherited letter spacing.
    pub letter_spacing: Option<f32>,
    /// Nested spans painted after this span's own `text`
    /// (`TextSpan.children`, `painting/text_span.dart:100-104`),
    /// empty by default.
    pub children: Vec<Self>,
}

impl UiTextSpan {
    /// Creates a span inheriting every property from its parent span
    /// (the [`UiText`](super::UiText) base for top-level spans).
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            color: None,
            font_size: None,
            font_weight: None,
            font_width: None,
            background_color: None,
            font_style: None,
            font_features: None,
            font_variations: None,
            line_height: None,
            letter_spacing: None,
            children: Vec::new(),
        }
    }

    /// Overrides the fill color for this span.
    #[must_use]
    pub const fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Overrides the font size (logical pixels) for this span.
    #[must_use]
    pub const fn size(mut self, font_size: f32) -> Self {
        self.font_size = Some(non_negative(font_size));
        self
    }

    /// Overrides the font weight for this span.
    #[must_use]
    pub const fn weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = Some(weight);
        self
    }

    /// Overrides the font width for this span.
    #[must_use]
    pub const fn font_width(mut self, width: FontWidth) -> Self {
        self.font_width = Some(width);
        self
    }

    /// Overrides the text background color for this span.
    #[must_use]
    pub const fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Overrides the font slant for this span.
    #[must_use]
    pub const fn font_style(mut self, style: FontStyle) -> Self {
        self.font_style = Some(style);
        self
    }

    /// Overrides the OpenType features for this span.
    #[must_use]
    pub fn font_features(mut self, features: FontFeatures) -> Self {
        self.font_features = Some(features);
        self
    }

    /// Overrides the variable-font variations for this span.
    #[must_use]
    pub fn font_variations(mut self, variations: FontVariations) -> Self {
        self.font_variations = Some(variations);
        self
    }

    /// Overrides the line height for this span (`TextStyle.height`).
    #[must_use]
    pub const fn line_height(mut self, line_height: LineHeight) -> Self {
        self.line_height = Some(line_height);
        self
    }

    /// Overrides the letter spacing (logical pixels) for this span;
    /// non-finite values are ignored, mirroring `UiText`.
    #[must_use]
    pub const fn letter_spacing(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.letter_spacing = Some(px);
        }
        self
    }

    /// Replaces the nested spans painted after this span's own text
    /// (`TextSpan.children`); see [`UiTextSpan::children`].
    #[must_use]
    pub fn children(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        self.children = children.into_iter().collect();
        self
    }

    /// Appends one nested span after this span's text (and after any
    /// previously added children).
    #[must_use]
    pub fn child(mut self, child: Self) -> Self {
        self.children.push(child);
        self
    }
}

impl From<&str> for UiTextSpan {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<String> for UiTextSpan {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

/// Spawns `spans` as Bevy [`TextSpan`] children of `entity`, in
/// order, recursing into each span's [`UiTextSpan::children`].
///
/// Each span inherits the base `TextFont` (already scaled by the
/// widget-local scaler) and fill color per property, mirroring the
/// Cupertino paint precedent; every span also carries
/// [`UiTextBaseFontSize`] with its unscaled base (its own size or the
/// inherited one), so the scaler sync re-sizes spans live through
/// the ancestor walk (the root's own scaler, when inserted, is the
/// nearest for its children), and a [`UiTextBaseStyle`] chaining
/// span → root explicitness, so the default-style sync resolves
/// spans with the same precedence as the root (locale stays
/// root-only: it is text-node metadata, not a span property). Child
/// spans inherit from their parent span the same way, so nesting
/// changes hierarchy, never the effective style.
#[expect(
    clippy::too_many_arguments,
    reason = "the span spawn needs the effective base font/color, the spawn scale and base size, and the root base style plus the entity and span list; grouping them would invent a throwaway config type for one call site"
)]
pub(super) fn spawn_ui_text_spans(
    commands: &mut Commands,
    entity: Entity,
    base_font: &TextFont,
    color: Color,
    scale: f32,
    base_font_size: f32,
    root_base: &UiTextBaseStyle,
    spans: Vec<UiTextSpan>,
) {
    for span in spans {
        spawn_ui_text_span(
            commands,
            entity,
            span,
            base_font,
            color,
            scale,
            base_font_size,
            root_base,
        );
    }
}

/// Spawns one span under `parent_entity` and recurses into its
/// children with this span's effective style as their inheritance
/// base.
#[expect(
    clippy::too_many_arguments,
    reason = "the recursive spawn needs the parent entity, the effective parent font/color/scale/base size, and the parent base style; grouping them would invent a throwaway config type for one call site"
)]
fn spawn_ui_text_span(
    commands: &mut Commands,
    parent_entity: Entity,
    span: UiTextSpan,
    parent_font: &TextFont,
    parent_color: Color,
    scale: f32,
    parent_base_size: f32,
    parent_base: &UiTextBaseStyle,
) {
    let UiTextSpan {
        text,
        color,
        font_size,
        font_weight,
        font_width,
        background_color,
        font_style,
        font_features,
        font_variations,
        line_height,
        letter_spacing,
        children,
    } = span;
    let mut span_font = parent_font.clone();
    if let Some(size) = font_size {
        span_font.font_size = FontSize::Px(size * scale);
    }
    if let Some(weight) = font_weight {
        span_font.weight = weight;
    }
    if let Some(width) = font_width {
        span_font.width = width;
    }
    if let Some(style) = font_style {
        span_font.style = style;
    }
    if let Some(features) = &font_features {
        span_font.font_features = features.clone();
    }
    if let Some(variations) = &font_variations {
        span_font.font_variations = variations.clone();
    }
    let effective_size = font_size.unwrap_or(parent_base_size);
    let span_base_style = UiTextBaseStyle {
        color: color.or(parent_base.color),
        font_size: font_size.or(parent_base.font_size),
        font_weight: font_weight.or(parent_base.font_weight),
        font_style: font_style.or(parent_base.font_style),
        font_features: font_features.or_else(|| parent_base.font_features.clone()),
        font_variations: font_variations.or_else(|| parent_base.font_variations.clone()),
        font_width: font_width.or(parent_base.font_width),
        background_color: background_color.or(parent_base.background_color),
        line_height: line_height.or(parent_base.line_height),
        letter_spacing: letter_spacing.or(parent_base.letter_spacing),
        locale: None,
        align: parent_base.align,
        soft_wrap: parent_base.soft_wrap,
        overflow: parent_base.overflow,
        max_lines: parent_base.max_lines,
        text_width_basis: parent_base.text_width_basis,
        inherit: parent_base.inherit,
        direction: parent_base.direction,
        spawn_direction: parent_base.spawn_direction,
    };
    let effective_color = color.unwrap_or(parent_color);
    let mut span_commands = commands.spawn((
        TextSpan::new(text),
        span_font.clone(),
        UiTextBaseFontSize::new(effective_size),
        span_base_style.clone(),
        TextColor(effective_color),
        ChildOf(parent_entity),
        Pickable::IGNORE,
    ));
    if let Some(height) = span_base_style.line_height {
        span_commands.insert(height);
    }
    if let Some(px) = span_base_style.letter_spacing {
        span_commands.insert(LetterSpacing::Px(px));
    }
    if let Some(background) = span_base_style.background_color {
        span_commands.insert(TextBackgroundColor(background));
    }
    let span_entity = span_commands.id();
    for child in children {
        spawn_ui_text_span(
            commands,
            span_entity,
            child,
            &span_font,
            effective_color,
            scale,
            effective_size,
            &span_base_style,
        );
    }
}

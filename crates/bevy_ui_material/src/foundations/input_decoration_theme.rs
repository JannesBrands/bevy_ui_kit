//! Complete `InputDecorationThemeData` (WP-27-1 / MAT-01-Rest).
//!
//! Flutter's `InputDecorationThemeData` (`input_decorator.dart:4899-5376`)
//! carries 38 fields: eight text styles, the per-state border slots
//! (`border`, `enabledBorder`, `disabledBorder`, `focusedBorder`,
//! `errorBorder`, `focusedErrorBorder`) plus the underline/outline
//! `BorderSide` slots (`activeIndicatorBorder`, `outlineBorder`), the
//! filled/fill colours, the focus/hover blend colours, the icon colours
//! and icon constraints, `contentPadding`, `isDense`, `isCollapsed`,
//! `alignLabelWithHint`, the floating-label behaviour/alignment, the
//! helper/hint/error max-lines and hint fade duration, `constraints`,
//! and `visualDensity`. This module is the Bevy-portable value form:
//!
//! * per-state borders become [`Md3InputBorderSpec`]s — a border *kind*
//!   ([`Md3InputBorder`]), an optional token colour, a `BorderSide`
//!   width, and corner geometry — instead of Flutter's `InputBorder`
//!   objects, which map onto the text field's `Node` border rect/radius;
//! * text styles become sparse [`PartialTypeStyle`] patches; an
//!   explicit `PartialTypeStyle.color` wins over the slot's role
//!   token in the text-field spawn and visual sync (md-inputs
//!   WP-29-1/MAT-12/MAT-24 — including `error_style.color` in the caret
//!   error chain), while unset colours keep the `ThemeTextColor`
//!   bindings. Bevy has no slot for
//!   `helperMaxLines`/`hintMaxLines`/`errorMaxLines` truncation or the
//!   hint fade duration in the text layout, so those fields are carried
//!   for merge/lerp fidelity while the painted layout stays owned by
//!   the text-field builders (documented per field below);
//! * `BoxConstraints` becomes [`Md3InputDecorationConstraints`] (four
//!   optional dp bounds — the only bounds a `Node` can carry);
//! * the non-nullable Flutter booleans (`isDense`, `filled`, …) become
//!   `Option<bool>` so they merge like every other field here
//!   (builder-over-theme `filled_from_opt`); Flutter's own
//!   `InputDecorationThemeData.merge` cannot override those fields
//!   (`input_decorator.dart:5464-5466`), a deliberate, documented
//!   deviation that keeps one merge rule for the whole type.
//!
//! The type lives at foundation level (the text-field border/behaviour
//! enums moved down with it) so `Md3Theme` can carry it as
//! `inputDecorationTheme` (`theme_data.dart:1005`). The WP-24-5 subset
//! type name [`Md3InputBorderThemeData`] remains as an alias, and the
//! former `Md3Theme::input_border_theme` field stays as a legacy
//! subset slot merged *under* the canonical field (see
//! `Md3Theme::effective_input_decoration_theme`).

use std::time::Duration;

use bevy::color::Color;
use bevy::ecs::resource::Resource;
use bevy::ui::UiRect;

use super::color::SemanticToken;
use super::component_theme_lerp::Md3ComponentThemeLerp;
use super::shape::ShapeSpec;
use super::state_property::Md3StateProperty;
use super::text_theme::PartialTypeStyle;
use super::visual_density::Md3VisualDensity;

/// Border type of a text field, independent of `filled` (WP-4/T1;
/// moved to the foundation layer in WP-27-1 so the input-decoration
/// theme can name it).
///
/// Mirrors Flutter's `InputBorder` values that the crate paints:
/// `UnderlineInputBorder`, `OutlineInputBorder`, and `InputBorder.none`
/// (`input_border.dart:42-47,606-632`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3InputBorder {
    /// Bottom indicator only (the filled-field default).
    #[default]
    Underline,
    /// Complete outline (the outlined-field default).
    #[allow(
        clippy::doc_markdown,
        reason = "the variant name is the literal Flutter OutlineInputBorder slot name; backticking the single word reads worse in the variant list"
    )]
    Outline,
    /// No border side at all.
    None,
}

impl Md3InputBorder {
    /// Returns `true` for [`Self::Outline`].
    #[must_use]
    pub const fn is_outline(self) -> bool {
        matches!(self, Self::Outline)
    }

    /// Returns `true` for [`Self::None`].
    #[must_use]
    pub const fn is_none(self) -> bool {
        matches!(self, Self::None)
    }
}

/// When the floating label is drawn above the value (WP-4/T3; moved to
/// the foundation layer in WP-27-1).
///
/// Mirrors Flutter's `FloatingLabelBehavior`
/// (`input_decorator.dart:507-512`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3FloatingLabelBehavior {
    /// Floats while focused or non-empty (Flutter default).
    #[default]
    Auto,
    /// Always floats, even blurred and empty or disabled.
    Always,
    /// Never floats; the label stays inline.
    Never,
}

/// Horizontal alignment of the floating label (Flutter
/// `FloatingLabelAlignment`, `input_decorator.dart:528-562`): a
/// normalised factor in `-1.0..=1.0` with the `start` (`-1.0`) and
/// `center` (`0.0`) presets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Md3FloatingLabelAlignment {
    /// Alignment factor clamped onto `-1.0..=1.0` (non-finite counts as
    /// `0.0`, the center).
    pub x: f32,
}

impl Md3FloatingLabelAlignment {
    /// Flutter `FloatingLabelAlignment.start` (`-1.0`).
    pub const START: Self = Self { x: -1.0 };
    /// Flutter `FloatingLabelAlignment.center` (`0.0`).
    pub const CENTER: Self = Self { x: 0.0 };

    /// Creates an alignment, clamping `x` onto `-1.0..=1.0`.
    #[must_use]
    pub const fn new(x: f32) -> Self {
        Self {
            x: if !x.is_finite() {
                0.0
            } else if x < -1.0 {
                -1.0
            } else if x > 1.0 {
                1.0
            } else {
                x
            },
        }
    }

    /// Returns a repaired copy (direct field writes are tolerated).
    #[must_use]
    pub const fn sanitised(self) -> Self {
        Self::new(self.x)
    }

    /// Returns `true` at the start preset (`x == -1.0`).
    #[must_use]
    pub const fn is_start(self) -> bool {
        self.sanitised().x.to_bits() == (-1.0f32).to_bits()
    }

    /// Returns `true` at the center preset (`x == 0.0`).
    #[must_use]
    pub const fn is_center(self) -> bool {
        self.sanitised().x.to_bits() == 0.0f32.to_bits()
    }
}

/// One Flutter `InputBorder`/`BorderSide` slot in Bevy-portable form.
///
/// Every field is optional so a spec can override only the parts it
/// names (Flutter's `BorderSide.copyWith` semantics); unset parts
/// fall back to the builder's state defaults.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3InputBorderSpec {
    /// Border kind (`UnderlineInputBorder`/`OutlineInputBorder`/none).
    pub kind: Option<Md3InputBorder>,
    /// Border colour role (the `BorderSide.color` half).
    pub color: Option<SemanticToken>,
    /// Border side width in dp (the `BorderSide.width` half; Flutter's
    /// implicit width is `1.0`).
    pub width_dp: Option<f32>,
    /// Corner geometry (the outline radius source).
    pub shape: Option<ShapeSpec>,
}

impl Md3InputBorderSpec {
    /// Creates an empty spec (overrides nothing).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            kind: None,
            color: None,
            width_dp: None,
            shape: None,
        }
    }

    /// Returns this spec with the border kind set.
    #[must_use]
    pub const fn with_kind(mut self, kind: Md3InputBorder) -> Self {
        self.kind = Some(kind);
        self
    }

    /// Returns this spec with the border colour role set.
    #[must_use]
    pub const fn with_color(mut self, color: SemanticToken) -> Self {
        self.color = Some(color);
        self
    }

    /// Returns this spec with the border side width set (dp).
    #[must_use]
    pub const fn with_width_dp(mut self, width_dp: f32) -> Self {
        self.width_dp = Some(width_dp);
        self
    }

    /// Returns this spec with the corner geometry set.
    #[must_use]
    pub const fn with_shape(mut self, shape: ShapeSpec) -> Self {
        self.shape = Some(shape);
        self
    }

    /// Returns the sanitised side width, or `fallback` when unset or
    /// invalid (negative/non-finite repairs to the fallback).
    #[must_use]
    pub const fn width_dp_or(self, fallback: f32) -> f32 {
        match self.width_dp {
            Some(width) if width.is_finite() && width >= 0.0 => width,
            _ => fallback,
        }
    }

    /// Returns this spec with `None` fields filled from `fallback`
    /// (per-field builder-over-theme composition).
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.kind.is_none() {
                self.kind = fallback.kind;
            }
            if self.color.is_none() {
                self.color = fallback.color;
            }
            if self.width_dp.is_none() {
                self.width_dp = fallback.width_dp;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
        }
        self
    }
}

/// Repairs a pair of bounds: negative and non-finite values drop to
/// `None`, and a maximum below the minimum rises to it.
pub(super) const fn sanitised_bounds(
    min: Option<f32>,
    max: Option<f32>,
) -> (Option<f32>, Option<f32>) {
    /// Keeps a bound only when it is finite and not negative.
    const fn bound(value: Option<f32>) -> Option<f32> {
        match value {
            Some(value) if value.is_finite() && value >= 0.0 => Some(value),
            _ => None,
        }
    }
    let (min, max) = (bound(min), bound(max));
    match (min, max) {
        (Some(low), Some(high)) if high < low => (min, min),
        _ => (min, max),
    }
}

/// The four optional dp bounds of a Flutter `BoxConstraints` slot
/// (`InputDecorationThemeData.constraints`, the prefix/suffix icon
/// constraints) that a `Node` can carry.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3InputDecorationConstraints {
    /// Minimum width in dp.
    pub min_width_dp: Option<f32>,
    /// Maximum width in dp.
    pub max_width_dp: Option<f32>,
    /// Minimum height in dp.
    pub min_height_dp: Option<f32>,
    /// Maximum height in dp.
    pub max_height_dp: Option<f32>,
}

impl Md3InputDecorationConstraints {
    /// Creates empty constraints (no bounds).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            min_width_dp: None,
            max_width_dp: None,
            min_height_dp: None,
            max_height_dp: None,
        }
    }

    /// Returns a repaired copy: negative/non-finite bounds drop to
    /// `None`, and an inverted min/max pair repairs to the min bound.
    #[must_use]
    pub const fn sanitised(self) -> Self {
        let (min_width_dp, max_width_dp) = sanitised_bounds(self.min_width_dp, self.max_width_dp);
        let (min_height_dp, max_height_dp) =
            sanitised_bounds(self.min_height_dp, self.max_height_dp);
        Self {
            min_width_dp,
            max_width_dp,
            min_height_dp,
            max_height_dp,
        }
    }

    /// Returns this constraints value with `None` fields filled from
    /// `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.min_width_dp.is_none() {
                self.min_width_dp = fallback.min_width_dp;
            }
            if self.max_width_dp.is_none() {
                self.max_width_dp = fallback.max_width_dp;
            }
            if self.min_height_dp.is_none() {
                self.min_height_dp = fallback.min_height_dp;
            }
            if self.max_height_dp.is_none() {
                self.max_height_dp = fallback.max_height_dp;
            }
        }
        self
    }
}

/// Complete input-decoration theme (`InputDecorationThemeData`,
/// `input_decorator.dart:4899-5376`, WP-27-1/MAT-01-Rest).
///
/// Carried by
/// [`Md3Theme::input_decoration_theme`](super::theme::Md3Theme::input_decoration_theme);
/// the standalone resource of the same type is read by the text-field
/// visual sync and wins per field over the theme field there. A
/// text-style patch's explicit `color` overrides the slot's role token
/// (and `error_style.color` also feeds the caret error chain, md-inputs
/// WP-29-1/MAT-12/MAT-24); unset colours keep the `ThemeTextColor`
/// bindings. The fields Bevy's layout cannot honour yet — the three
/// max-lines slots, `hint_fade_duration`, and the generic `icon_color`
/// (the builder has no leading-icon slot) — are modelled for
/// merge/lerp fidelity and documented as not yet painted, never
/// silently dropped from the value.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3InputDecorationThemeData {
    /// Label text style (`labelStyle`).
    pub label_style: Option<PartialTypeStyle>,
    /// Floating label text style (`floatingLabelStyle`).
    pub floating_label_style: Option<PartialTypeStyle>,
    /// Helper text style (`helperStyle`).
    pub helper_style: Option<PartialTypeStyle>,
    /// Maximum helper lines (`helperMaxLines`); modelled, the painted
    /// supporting row owns its height in this crate.
    pub helper_max_lines: Option<usize>,
    /// Hint text style (`hintStyle`).
    pub hint_style: Option<PartialTypeStyle>,
    /// Hint fade duration (`hintFadeDuration`); modelled, the hint
    /// cross-fade keeps the crate's transition duration.
    pub hint_fade_duration: Option<Duration>,
    /// Maximum hint lines (`hintMaxLines`); modelled (see
    /// [`Self::helper_max_lines`]).
    pub hint_max_lines: Option<usize>,
    /// Error text style (`errorStyle`).
    pub error_style: Option<PartialTypeStyle>,
    /// Maximum error lines (`errorMaxLines`); modelled (see
    /// [`Self::helper_max_lines`]).
    pub error_max_lines: Option<usize>,
    /// Floating-label behaviour (`floatingLabelBehavior`).
    pub floating_label_behavior: Option<Md3FloatingLabelBehavior>,
    /// Floating-label alignment (`floatingLabelAlignment`).
    pub floating_label_alignment: Option<Md3FloatingLabelAlignment>,
    /// Dense form metrics (`isDense`).
    pub is_dense: Option<bool>,
    /// Content padding (`contentPadding`).
    pub content_padding: Option<UiRect>,
    /// Collapsed decoration (`isCollapsed`).
    pub is_collapsed: Option<bool>,
    /// Leading-icon colour role (`iconColor`); modelled — the builder's
    /// affix slots read the prefix/suffix colours below.
    pub icon_color: Option<Md3StateProperty<SemanticToken>>,
    /// Prefix text style (`prefixStyle`).
    pub prefix_style: Option<PartialTypeStyle>,
    /// Prefix icon/text colour (`prefixIconColor`).
    pub prefix_icon_color: Option<Md3StateProperty<SemanticToken>>,
    /// Prefix icon bounds (`prefixIconConstraints`; Flutter default
    /// minimum `48x48`).
    pub prefix_icon_constraints: Option<Md3InputDecorationConstraints>,
    /// Suffix text style (`suffixStyle`).
    pub suffix_style: Option<PartialTypeStyle>,
    /// Suffix icon/text colour (`suffixIconColor`).
    pub suffix_icon_color: Option<Md3StateProperty<SemanticToken>>,
    /// Suffix icon bounds (`suffixIconConstraints`; Flutter default
    /// minimum `48x48`).
    pub suffix_icon_constraints: Option<Md3InputDecorationConstraints>,
    /// Counter text style (`counterStyle`).
    pub counter_style: Option<PartialTypeStyle>,
    /// Filled container (`filled`).
    pub filled: Option<bool>,
    /// Fill colour (`fillColor`).
    pub fill_color: Option<Md3StateProperty<SemanticToken>>,
    /// Underline indicator side (`activeIndicatorBorder`).
    pub active_indicator_border: Option<Md3InputBorderSpec>,
    /// Outline side (`outlineBorder`).
    pub outline_border: Option<Md3InputBorderSpec>,
    /// Focus blend colour (`focusColor`); modelled — the filled
    /// container's focus blend is owned by the fill runtime.
    pub focus_color: Option<Color>,
    /// Hover blend colour (`hoverColor`); modelled — the hover layer
    /// keeps its runtime tint.
    pub hover_color: Option<Color>,
    /// Border while blurred with an error (`errorBorder`).
    pub error_border: Option<Md3InputBorderSpec>,
    /// Border while focused without an error (`focusedBorder`).
    pub focused_border: Option<Md3InputBorderSpec>,
    /// Border while focused with an error (`focusedErrorBorder`).
    pub focused_error_border: Option<Md3InputBorderSpec>,
    /// Border while disabled without an error (`disabledBorder`).
    pub disabled_border: Option<Md3InputBorderSpec>,
    /// Border while enabled and blurred without an error
    /// (`enabledBorder`).
    pub enabled_border: Option<Md3InputBorderSpec>,
    /// Generic border (`border`), the fallback when the state slot is
    /// unset.
    pub border: Option<Md3InputBorderSpec>,
    /// Align the label with the hint (`alignLabelWithHint`); modelled —
    /// the label float layout is builder-owned.
    pub align_label_with_hint: Option<bool>,
    /// Decoration bounds (`constraints`).
    pub constraints: Option<Md3InputDecorationConstraints>,
    /// Decoration density (`visualDensity`); adjusts the vertical
    /// content padding when set (Flutter `input_decorator.dart:5354-5376`:
    /// compact lowers the vertical padding by 8 dp).
    pub visual_density: Option<Md3VisualDensity>,
    /// Legacy subset slot (WP-24-5): per-state border colour resolved
    /// under a state spec's colour, over the M3 state defaults.
    pub border_color: Option<Md3StateProperty<SemanticToken>>,
    /// Legacy subset slot (WP-24-5): outline corner geometry; only the
    /// top-left radius is portable to the text field's uniform outline
    /// radius.
    pub shape: Option<ShapeSpec>,
}

/// WP-24-5 name of [`Md3InputDecorationThemeData`], kept as an alias so
/// existing `Md3InputBorderThemeData` paths keep compiling; the type now
/// carries the complete Flutter field set.
pub type Md3InputBorderThemeData = Md3InputDecorationThemeData;

impl Md3InputDecorationThemeData {
    /// Creates an empty theme (every field unset).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns this theme with `None` fields filled from `fallback`
    /// (Flutter `InputDecorationThemeData.merge`,
    /// `input_decorator.dart:5471-5508`; text-style patches merge
    /// field-wise through [`PartialTypeStyle::merge_over`]).
    #[must_use]
    pub fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            self.label_style = merge_style(self.label_style, fallback.label_style.as_ref());
            self.floating_label_style = merge_style(
                self.floating_label_style,
                fallback.floating_label_style.as_ref(),
            );
            self.helper_style = merge_style(self.helper_style, fallback.helper_style.as_ref());
            self.hint_style = merge_style(self.hint_style, fallback.hint_style.as_ref());
            self.error_style = merge_style(self.error_style, fallback.error_style.as_ref());
            self.prefix_style = merge_style(self.prefix_style, fallback.prefix_style.as_ref());
            self.suffix_style = merge_style(self.suffix_style, fallback.suffix_style.as_ref());
            self.counter_style = merge_style(self.counter_style, fallback.counter_style.as_ref());
            if self.helper_max_lines.is_none() {
                self.helper_max_lines = fallback.helper_max_lines;
            }
            if self.hint_fade_duration.is_none() {
                self.hint_fade_duration = fallback.hint_fade_duration;
            }
            if self.hint_max_lines.is_none() {
                self.hint_max_lines = fallback.hint_max_lines;
            }
            if self.error_max_lines.is_none() {
                self.error_max_lines = fallback.error_max_lines;
            }
            if self.floating_label_behavior.is_none() {
                self.floating_label_behavior = fallback.floating_label_behavior;
            }
            if self.floating_label_alignment.is_none() {
                self.floating_label_alignment = fallback.floating_label_alignment;
            }
            if self.is_dense.is_none() {
                self.is_dense = fallback.is_dense;
            }
            if self.content_padding.is_none() {
                self.content_padding = fallback.content_padding;
            }
            if self.is_collapsed.is_none() {
                self.is_collapsed = fallback.is_collapsed;
            }
            if self.icon_color.is_none() {
                self.icon_color.clone_from(&fallback.icon_color);
            }
            if self.prefix_icon_color.is_none() {
                self.prefix_icon_color
                    .clone_from(&fallback.prefix_icon_color);
            }
            self.prefix_icon_constraints = merge_constraints(
                self.prefix_icon_constraints,
                fallback.prefix_icon_constraints.as_ref(),
            );
            if self.suffix_icon_color.is_none() {
                self.suffix_icon_color
                    .clone_from(&fallback.suffix_icon_color);
            }
            self.suffix_icon_constraints = merge_constraints(
                self.suffix_icon_constraints,
                fallback.suffix_icon_constraints.as_ref(),
            );
            if self.filled.is_none() {
                self.filled = fallback.filled;
            }
            if self.fill_color.is_none() {
                self.fill_color.clone_from(&fallback.fill_color);
            }
            self.active_indicator_border = merge_spec(
                self.active_indicator_border,
                fallback.active_indicator_border.as_ref(),
            );
            self.outline_border = merge_spec(self.outline_border, fallback.outline_border.as_ref());
            if self.focus_color.is_none() {
                self.focus_color = fallback.focus_color;
            }
            if self.hover_color.is_none() {
                self.hover_color = fallback.hover_color;
            }
            self.error_border = merge_spec(self.error_border, fallback.error_border.as_ref());
            self.focused_border = merge_spec(self.focused_border, fallback.focused_border.as_ref());
            self.focused_error_border = merge_spec(
                self.focused_error_border,
                fallback.focused_error_border.as_ref(),
            );
            self.disabled_border =
                merge_spec(self.disabled_border, fallback.disabled_border.as_ref());
            self.enabled_border = merge_spec(self.enabled_border, fallback.enabled_border.as_ref());
            self.border = merge_spec(self.border, fallback.border.as_ref());
            if self.align_label_with_hint.is_none() {
                self.align_label_with_hint = fallback.align_label_with_hint;
            }
            self.constraints = merge_constraints(self.constraints, fallback.constraints.as_ref());
            if self.visual_density.is_none() {
                self.visual_density = fallback.visual_density;
            }
            if self.border_color.is_none() {
                self.border_color.clone_from(&fallback.border_color);
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
        }
        self
    }

    /// Resolves the border spec for one decoration state, following
    /// Flutter's selection (`input_decorator.dart:2358-2365`):
    /// disabled picks `errorBorder`/`disabledBorder`, focused picks
    /// `focusedErrorBorder`/`focusedBorder`, everything else picks
    /// `errorBorder`/`enabledBorder`; an unset state slot falls back
    /// to the generic [`Self::border`], and `None` when neither is set
    /// (the builder's M3 default border then governs).
    #[must_use]
    pub const fn border_for(
        &self,
        disabled: bool,
        focused: bool,
        error: bool,
    ) -> Option<&Md3InputBorderSpec> {
        let slot = if disabled {
            if error {
                &self.error_border
            } else {
                &self.disabled_border
            }
        } else if focused {
            if error {
                &self.focused_error_border
            } else {
                &self.focused_border
            }
        } else if error {
            &self.error_border
        } else {
            &self.enabled_border
        };
        if slot.is_some() {
            slot.as_ref()
        } else {
            self.border.as_ref()
        }
    }
}

/// Field-wise style merge for [`Md3InputDecorationThemeData::filled_from_opt`].
fn merge_style(
    own: Option<PartialTypeStyle>,
    fallback: Option<&PartialTypeStyle>,
) -> Option<PartialTypeStyle> {
    match (own, fallback) {
        (Some(own), Some(below)) => Some(own.merge_over(below.clone())),
        (None, Some(below)) => Some(below.clone()),
        (own, None) => own,
    }
}

/// Field-wise border-spec merge for `filled_from_opt`.
const fn merge_spec(
    own: Option<Md3InputBorderSpec>,
    fallback: Option<&Md3InputBorderSpec>,
) -> Option<Md3InputBorderSpec> {
    match (own, fallback) {
        (Some(spec), Some(below)) => Some(spec.filled_from_opt(Some(below))),
        (Some(spec), None) => Some(spec),
        (None, Some(below)) => Some(*below),
        (None, None) => None,
    }
}

/// Field-wise constraints merge for `filled_from_opt`.
const fn merge_constraints(
    own: Option<Md3InputDecorationConstraints>,
    fallback: Option<&Md3InputDecorationConstraints>,
) -> Option<Md3InputDecorationConstraints> {
    match (own, fallback) {
        (Some(value), Some(below)) => Some(value.filled_from_opt(Some(below))),
        (Some(value), None) => Some(value),
        (None, Some(below)) => Some(*below),
        (None, None) => None,
    }
}

impl Md3ComponentThemeLerp for Md3InputDecorationThemeData {
    #[allow(
        clippy::too_many_lines,
        reason = "one field-wise blend entry per Flutter field; splitting would scatter the 1:1 field correspondence"
    )]
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        use super::component_theme_lerp::{opt_blend, opt_color, opt_discrete, opt_f32, opt_shape};
        // Text-style patches blend field-wise (Flutter
        // `TextStyle.lerp` inside `InputDecorationThemeData.lerp`);
        // border specs blend their continuous parts.
        let style = |a: Option<PartialTypeStyle>, b: Option<PartialTypeStyle>| {
            opt_blend(a, b, t, PartialTypeStyle::lerp)
        };
        let spec = |a: Option<Md3InputBorderSpec>, b: Option<Md3InputBorderSpec>| {
            opt_blend(a, b, t, |a, b, t| Md3InputBorderSpec {
                kind: opt_discrete(a.kind, b.kind, t),
                color: opt_discrete(a.color, b.color, t),
                width_dp: opt_f32(a.width_dp, b.width_dp, t),
                shape: opt_shape(a.shape, b.shape, t),
            })
        };
        let constraints = |a: Option<Md3InputDecorationConstraints>,
                           b: Option<Md3InputDecorationConstraints>| {
            opt_blend(a, b, t, |a, b, t| Md3InputDecorationConstraints {
                min_width_dp: opt_f32(a.min_width_dp, b.min_width_dp, t),
                max_width_dp: opt_f32(a.max_width_dp, b.max_width_dp, t),
                min_height_dp: opt_f32(a.min_height_dp, b.min_height_dp, t),
                max_height_dp: opt_f32(a.max_height_dp, b.max_height_dp, t),
            })
        };
        Self {
            label_style: style(self.label_style, other.label_style),
            floating_label_style: style(self.floating_label_style, other.floating_label_style),
            helper_style: style(self.helper_style, other.helper_style),
            helper_max_lines: opt_discrete(self.helper_max_lines, other.helper_max_lines, t),
            hint_style: style(self.hint_style, other.hint_style),
            hint_fade_duration: opt_blend(
                self.hint_fade_duration,
                other.hint_fade_duration,
                t,
                |a, b, t| {
                    let secs = bevy_ui_foundation::numeric::lerp(
                        a.as_secs_f32(),
                        b.as_secs_f32(),
                        t.clamp(0.0, 1.0),
                    );
                    if secs.is_finite() {
                        Duration::from_secs_f32(secs.max(0.0))
                    } else {
                        a
                    }
                },
            ),
            hint_max_lines: opt_discrete(self.hint_max_lines, other.hint_max_lines, t),
            error_style: style(self.error_style, other.error_style),
            error_max_lines: opt_discrete(self.error_max_lines, other.error_max_lines, t),
            floating_label_behavior: opt_discrete(
                self.floating_label_behavior,
                other.floating_label_behavior,
                t,
            ),
            floating_label_alignment: opt_blend(
                self.floating_label_alignment,
                other.floating_label_alignment,
                t,
                |a, b, t| {
                    Md3FloatingLabelAlignment::new(bevy_ui_foundation::numeric::lerp(
                        a.sanitised().x,
                        b.sanitised().x,
                        t.clamp(0.0, 1.0),
                    ))
                },
            ),
            is_dense: opt_discrete(self.is_dense, other.is_dense, t),
            content_padding: opt_discrete(self.content_padding, other.content_padding, t),
            is_collapsed: opt_discrete(self.is_collapsed, other.is_collapsed, t),
            icon_color: opt_discrete(self.icon_color, other.icon_color, t),
            prefix_style: style(self.prefix_style, other.prefix_style),
            prefix_icon_color: opt_discrete(self.prefix_icon_color, other.prefix_icon_color, t),
            prefix_icon_constraints: constraints(
                self.prefix_icon_constraints,
                other.prefix_icon_constraints,
            ),
            suffix_style: style(self.suffix_style, other.suffix_style),
            suffix_icon_color: opt_discrete(self.suffix_icon_color, other.suffix_icon_color, t),
            suffix_icon_constraints: constraints(
                self.suffix_icon_constraints,
                other.suffix_icon_constraints,
            ),
            counter_style: style(self.counter_style, other.counter_style),
            filled: opt_discrete(self.filled, other.filled, t),
            fill_color: opt_discrete(self.fill_color, other.fill_color, t),
            active_indicator_border: spec(
                self.active_indicator_border,
                other.active_indicator_border,
            ),
            outline_border: spec(self.outline_border, other.outline_border),
            focus_color: opt_color(self.focus_color, other.focus_color, t),
            hover_color: opt_color(self.hover_color, other.hover_color, t),
            error_border: spec(self.error_border, other.error_border),
            focused_border: spec(self.focused_border, other.focused_border),
            focused_error_border: spec(self.focused_error_border, other.focused_error_border),
            disabled_border: spec(self.disabled_border, other.disabled_border),
            enabled_border: spec(self.enabled_border, other.enabled_border),
            border: spec(self.border, other.border),
            align_label_with_hint: opt_discrete(
                self.align_label_with_hint,
                other.align_label_with_hint,
                t,
            ),
            constraints: constraints(self.constraints, other.constraints),
            visual_density: opt_blend(self.visual_density, other.visual_density, t, |a, b, t| {
                a.lerp(b, t)
            }),
            border_color: opt_discrete(self.border_color, other.border_color, t),
            shape: opt_shape(self.shape, other.shape, t),
        }
    }
}

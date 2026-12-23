//! Apple HIG text styles (`cupertino/text_theme.dart`).
//!
//! The single text style ([`CupertinoTextStyle`]) and the nine-style
//! theme ([`CupertinoTextThemeData`]) widgets bind their label sizes,
//! weights, tracking, and colours from. Split out of `theme.rs`
//! (which re-exports both types, so the historical
//! `foundations::theme::…` paths keep resolving to the same types).
//!
//! Besides size/weight/tracking/colour (WP-8, C-10) a style also carries
//! an optional host-loaded font ([`CupertinoTextStyle::font_family`]), an
//! optional line-height ratio ([`CupertinoTextStyle::line_height`], Flutter's
//! `TextStyle.height`), and a text decoration
//! ([`CupertinoTextStyle::decoration`], Flutter's `TextDecoration`). The
//! shared spawn helpers project them onto Bevy's `TextFont.font`,
//! `LineHeight::RelativeToFont`, and the `Underline`/`Strikethrough`
//! components.
//!
//! Flutter's default styles name their fonts
//! `CupertinoSystemText`/`CupertinoSystemDisplay`
//! (`cupertino/text_theme.dart:19-26,81-88`), which are font-family *names*,
//! not loadable handles. So every default style here carries the name
//! ([`CUPERTINO_SYSTEM_TEXT_FONT_FAMILY`] /
//! [`CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY`], CUP-F01) while its handle
//! stays `None` (the ambient host font), and a host that wants the system
//! font loads a handle itself and attaches it with
//! [`CupertinoTextStyle::with_font_family`].
//!
//! Flutter's `TextDecoration.overline` has no Bevy equivalent (Bevy text
//! has no overline component), so [`CupertinoTextDecoration`] deliberately
//! has no overline variant and that part of a Flutter style is dropped,
//! documented here rather than faked.
//!
//! The remaining Flutter `TextStyle` core fields (WP-24-7, CUP-F01) ride
//! along the same way:
//!
//! - `inherit` merge participation, and the font-family name;
//! - `fontStyle`, projected onto `TextFont.style`;
//! - `wordSpacing`;
//! - `backgroundColor`, projected onto `TextBackgroundColor`;
//! - `foreground`, the paint colour, winning over `color` on resolution
//!   exactly like Flutter's merge favour;
//! - `decorationColor`, projected onto `UnderlineColor`/`StrikethroughColor`;
//! - `decorationStyle` and `decorationThickness`;
//! - `shadows`;
//! - `fontFeatures`, projected onto `TextFont.font_features`;
//! - `fontVariations`, projected onto `TextFont.font_variations`.
//!
//! Bevy text has no word-spacing, shadow, or decoration-style/thickness
//! component, so those four fields are carried (and resolved through their
//! `resolved_*` readers) but deliberately not projected. They are documented
//! here rather than silently dropped, so a host porting a Flutter style
//! loses nothing it cannot inspect.
//!
//! WP-31/CUPF-03, stated explicitly: `word_spacing`, `decoration_style`,
//! `decoration_thickness`, and `shadows` are **data-only**. Bevy Ui 0.20 /
//! Parley text layout exposes no word-spacing, decoration-style/thickness,
//! or text-shadow properties to project them onto, so no spawn reads them
//! and they never change painted text. They stay on the style (and resolve
//! through their `resolved_*` readers) purely so a ported Flutter style
//! round-trips losslessly for hosts/custom painters until Bevy/Parley grows
//! those properties.
//!
//! Primary-colour provenance (WP-28-1, CUP-F04): Flutter derives the
//! action styles from `primaryColor` only when the style itself was
//! not specified (`cupertino/theme.dart:255-259`,
//! `cupertino/text_theme.dart:196-228`); an explicitly supplied style
//! is kept verbatim even when its colour happens to equal the old
//! primary.
//!
//! This port materialises the nine styles, so it tracks the
//! derivation per action style instead: [`CupertinoTextThemeData`]
//! stores the primary its derived colours came from plus one
//! derived/explicit flag per action style.
//!
//! A derived style follows every primary change, including a
//! colourless (`None`) one, whose colour is filled from the stored
//! primary. An explicit style (installed through the `with_action*`
//! builders or the `with_*_color` builders, whose colour or foreground
//! is set) is never re-derived.
//!
//! Direct field edits of `action.color` bypass the builders; the
//! runtime cascade in `super::theme_sync` recognises them between
//! frames and marks them explicit.

use bevy::asset::Handle;
use bevy::color::Color;
use bevy::text::{Font, FontFeatures, FontSource, FontStyle, FontVariations, LineHeight};
use bevy_ui_foundation::numeric::finite_or;

use super::colors::{CupertinoColors, CupertinoDynamicColor};
use super::theme::CupertinoThemeData;

/// Flutter's small-text system font-family name (`CupertinoSystemText`).
///
/// A font-family *name*, not a loadable handle
/// (`cupertino/text_theme.dart:19-26` - see the module docs). Every default
/// style below 20 pt carries it.
pub const CUPERTINO_SYSTEM_TEXT_FONT_FAMILY: &str = "CupertinoSystemText";

/// Flutter's large-text system font-family name (`CupertinoSystemDisplay`).
///
/// A font-family *name*, not a loadable handle
/// (`cupertino/text_theme.dart:81-88` - see the module docs). The
/// large-title and picker defaults (20 pt and above) carry it.
pub const CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY: &str = "CupertinoSystemDisplay";

/// Text decoration of a [`CupertinoTextStyle`], mirroring the presence
/// bits of Flutter's `TextDecoration` (`painting/text_style.dart:731-732`,
/// `dart:ui`): no decoration, an underline, a strikethrough, or both.
///
/// Presence only, deliberately: Bevy has `Underline`/`Strikethrough`
/// components but no overline component, so Flutter's `overline` has no
/// variant here.
///
/// The decoration colour rides [`CupertinoTextStyle::decoration_color`]
/// (projected onto `UnderlineColor`/`StrikethroughColor`), while the stroke
/// style/thickness family is carried but not projected (see the module
/// docs).
///
/// The default is [`Self::None`], matching Flutter's default styles
/// (`decoration: TextDecoration.none`, `cupertino/text_theme.dart:19-26`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoTextDecoration {
    /// No decoration (Flutter's `TextDecoration.none`, the default).
    #[default]
    None,
    /// Underlined text (Flutter's `TextDecoration.underline`).
    Underline,
    /// Struck-through text (Flutter's `TextDecoration.lineThrough`).
    Strikethrough,
    /// Underlined and struck-through text (Flutter's
    /// `TextDecoration.combine([underline, lineThrough])`).
    Both,
}

impl CupertinoTextDecoration {
    /// Every decoration in declaration order.
    pub const ALL: [Self; 4] = [Self::None, Self::Underline, Self::Strikethrough, Self::Both];

    /// Returns `true` when the decoration includes an underline.
    #[must_use]
    pub const fn is_underline(self) -> bool {
        matches!(self, Self::Underline | Self::Both)
    }

    /// Returns `true` when the decoration includes a strikethrough.
    #[must_use]
    pub const fn is_strikethrough(self) -> bool {
        matches!(self, Self::Strikethrough | Self::Both)
    }
}

/// Stroke pattern of a text decoration (Flutter's `TextDecorationStyle`).
///
/// Solid, double, dotted, dashed, or wavy (`painting/text_style.dart:738`).
///
/// Carried on [`CupertinoTextStyle`] but not projected: Bevy's
/// `Underline`/`Strikethrough` components are plain strokes with no style
/// axis (see the module docs).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoTextDecorationStyle {
    /// A solid stroke (Flutter's `TextDecorationStyle.solid`, the default).
    #[default]
    Solid,
    /// A double stroke (`TextDecorationStyle.double`).
    Double,
    /// A dotted stroke (`TextDecorationStyle.dotted`).
    Dotted,
    /// A dashed stroke (`TextDecorationStyle.dashed`).
    Dashed,
    /// A wavy stroke (`TextDecorationStyle.wavy`).
    Wavy,
}

impl CupertinoTextDecorationStyle {
    /// Every decoration style in declaration order.
    pub const ALL: [Self; 5] = [
        Self::Solid,
        Self::Double,
        Self::Dotted,
        Self::Dashed,
        Self::Wavy,
    ];
}

/// One text shadow (Flutter's `Shadow`).
///
/// A dynamic colour, an offset in logical pixels, and a blur radius
/// (`painting/text_style.dart:798-805`).
///
/// Carried on [`CupertinoTextStyle::shadows`] but not projected: Bevy text
/// has no shadow component (see the module docs).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CupertinoTextShadow {
    /// Shadow colour (dynamic until a theme resolves it).
    pub color: CupertinoDynamicColor,
    /// Horizontal offset in logical pixels.
    pub offset_x: f32,
    /// Vertical offset in logical pixels.
    pub offset_y: f32,
    /// Blur radius in logical pixels; negative/non-finite reads repair
    /// to `0.0` ([`Self::resolved_blur_radius`]).
    pub blur_radius: f32,
}

impl CupertinoTextShadow {
    /// Creates a shadow with the given colour, offsets, and blur radius
    /// (non-finite offsets collapse to `0.0`, an invalid blur radius to
    /// `0.0` — the crate's repair-on-write policy).
    #[must_use]
    pub const fn new(
        color: CupertinoDynamicColor,
        offset_x: f32,
        offset_y: f32,
        blur_radius: f32,
    ) -> Self {
        Self {
            color,
            offset_x: finite_or(offset_x, 0.0),
            offset_y: finite_or(offset_y, 0.0),
            blur_radius: if blur_radius.is_finite() && blur_radius >= 0.0 {
                blur_radius
            } else {
                0.0
            },
        }
    }

    /// The blur radius with direct-assignment repair applied (finite
    /// and `>= 0.0` passes through, anything else reads as `0.0`).
    #[must_use]
    pub const fn resolved_blur_radius(&self) -> f32 {
        if self.blur_radius.is_finite() && self.blur_radius >= 0.0 {
            self.blur_radius
        } else {
            0.0
        }
    }
}

/// A single Apple HIG text style.
///
/// Sizes and tracking mirror Flutter's `cupertino/text_theme.dart`. The colour
/// stays dynamic until a widget resolves it against the active
/// [`CupertinoThemeData`], so text keeps following light/dark and contrast
/// switches.
///
/// The font, line-height ratio, and decoration (WP-8, C-10) ride along as
/// spawn-time projections onto Bevy text components. All three default to
/// "absent" (`None`/`None`/`None`), so the nine default styles keep
/// rendering in the ambient host font exactly as before.
///
/// The remaining Flutter `TextStyle` core fields (WP-24-7, CUP-F01) -
/// `inherit`, the font-family name, `fontStyle`, `wordSpacing`,
/// `backgroundColor`, `foreground`, the decoration colour/style/thickness
/// family, `shadows`, `fontFeatures`, and `fontVariations` - are carried the
/// same way; see the module docs for which ones Bevy can project and which
/// are carried-but-unprojected.
#[derive(Debug, Clone, PartialEq)]
pub struct CupertinoTextStyle {
    /// Font size in logical pixels.
    pub font_size: f32,
    /// Font weight in CSS/`FontWeight` units (`400` regular, `600` semibold,
    /// `700` bold).
    pub font_weight: u16,
    /// Letter spacing in logical pixels.
    pub letter_spacing: f32,
    /// Optional dynamic colour; `None` inherits the widget's foreground.
    pub color: Option<CupertinoDynamicColor>,
    /// Optional host-loaded font, projected onto `TextFont.font` as a
    /// [`FontSource::Handle`] at spawn (WP-8, C-10).
    ///
    /// `None` (the default, and every default style) leaves Bevy's ambient
    /// font in place: Flutter's `CupertinoSystemText`/
    /// `CupertinoSystemDisplay` are font-family names
    /// (`cupertino/text_theme.dart:19-26,81-88`), not loadable handles, so
    /// the host loads its system-font handle itself and attaches it here
    /// with [`Self::with_font_family`].
    pub font_family: Option<Handle<Font>>,
    /// Optional line-height ratio (a multiple of the font size, Flutter's
    /// `TextStyle.height`, `painting/text_style.dart:669`), projected onto
    /// `LineHeight::RelativeToFont` at spawn (WP-8, C-10).
    ///
    /// `0.0` is legal (zero-height lines; Flutter asserts only against
    /// `NaN`). `None` (the default) applies no style ratio, leaving
    /// Bevy's required-component default line height in place on the
    /// spawned `Text`. Reads through [`Self::resolved_line_height`]
    /// repair a directly-assigned corrupt ratio to `None`.
    pub line_height: Option<f32>,
    /// Text decoration presence (Flutter's `TextDecoration`), projected
    /// onto Bevy's `Underline`/`Strikethrough` components at spawn
    /// (WP-8, C-10). Defaults to [`CupertinoTextDecoration::None`].
    pub decoration: CupertinoTextDecoration,
    /// Whether this style may inherit unspecified fields from another
    /// style in a merge (Flutter's `TextStyle.inherit`,
    /// `painting/text_style.dart:516-537`; read through
    /// [`Self::merged_over`]). Flutter's `TextStyle` constructor defaults
    /// it to `true`, while every Cupertino default style sets `false`
    /// (`cupertino/text_theme.dart:19-26` and siblings) — mirrored here:
    /// [`Self::new`] carries `true`, the nine defaults and
    /// [`Self::default`] carry `false`.
    pub inherit: bool,
    /// Optional font-family *name* (Flutter's `TextStyle.fontFamily`,
    /// `painting/text_style.dart:574-581`), distinct from the loadable
    /// [`Self::font_family`] handle above. The default styles carry
    /// [`CUPERTINO_SYSTEM_TEXT_FONT_FAMILY`] (< 20 pt) or
    /// [`CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY`] (≥ 20 pt) exactly like
    /// Flutter (`cupertino/text_theme.dart:19-123`); hosts resolve a name
    /// to a handle themselves. `None` (a bare [`Self::new`]) names no
    /// family.
    pub font_family_name: Option<&'static str>,
    /// Optional slant (Flutter's `TextStyle.fontStyle`,
    /// `painting/text_style.dart:631-632`), projected onto
    /// `TextFont.style` at spawn. `None` (the default) leaves the
    /// upright face in place.
    pub font_style: Option<FontStyle>,
    /// Optional extra space between words in logical pixels (Flutter's
    /// `TextStyle.wordSpacing`, `painting/text_style.dart:638-641`).
    /// Carried but not projected: Bevy text has no word-spacing
    /// component (see the module docs). Reads repair a corrupt value to
    /// `None` via [`Self::resolved_word_spacing`].
    pub word_spacing: Option<f32>,
    /// Optional dynamic background colour behind the glyphs (Flutter's
    /// `TextStyle.backgroundColor`, `painting/text_style.dart:549-558`),
    /// projected onto `TextBackgroundColor` at spawn. `None` (the
    /// default) paints no background.
    pub background_color: Option<CupertinoDynamicColor>,
    /// Optional foreground paint colour (Flutter's `TextStyle.foreground`,
    /// `painting/text_style.dart:697-710`): the colour-only reading of
    /// the paint. When set it wins over [`Self::color`] on resolution,
    /// exactly like Flutter's merge favour (`painting/text_style.dart:544-546,1072-1073`).
    /// `None` (the default) resolves through [`Self::color`].
    pub foreground: Option<CupertinoDynamicColor>,
    /// Optional decoration colour (Flutter's `TextStyle.decorationColor`,
    /// `painting/text_style.dart:734-735`), projected onto
    /// `UnderlineColor`/`StrikethroughColor` when the decoration names
    /// the matching stroke. `None` (the default) paints decorations in
    /// the text colour.
    pub decoration_color: Option<CupertinoDynamicColor>,
    /// Optional decoration stroke pattern (Flutter's
    /// `TextDecorationStyle`, `painting/text_style.dart:737-738`).
    /// Carried but not projected (see the module docs).
    pub decoration_style: Option<CupertinoTextDecorationStyle>,
    /// Optional decoration stroke thickness multiplier (Flutter's
    /// `TextStyle.decorationThickness`, `painting/text_style.dart:740-783`).
    /// Carried but not projected (see the module docs); corrupt values
    /// read as `None` via [`Self::resolved_decoration_thickness`].
    pub decoration_thickness: Option<f32>,
    /// Text shadows in paint order (Flutter's `TextStyle.shadows`,
    /// `painting/text_style.dart:798-805`). Carried but not projected:
    /// Bevy text has no shadow component (see the module docs). Empty
    /// (the default) casts none.
    pub shadows: Vec<CupertinoTextShadow>,
    /// Optional OpenType features (Flutter's `TextStyle.fontFeatures`,
    /// `painting/text_style.dart:807-820`), projected onto
    /// `TextFont.font_features` at spawn. `None` (the default) applies
    /// no features.
    pub font_features: Option<FontFeatures>,
    /// Optional variable-font variation axes (Flutter's
    /// `TextStyle.fontVariations`, `painting/text_style.dart:822-845`),
    /// projected onto `TextFont.font_variations` at spawn. `None` (the
    /// default) leaves the font's own axes untouched.
    pub font_variations: Option<FontVariations>,
}

impl CupertinoTextStyle {
    /// Thin font weight (`100`), mirroring Flutter's `FontWeight.w100`.
    pub const WEIGHT_THIN: u16 = 100;
    /// Extra-light font weight (`200`), mirroring Flutter's `FontWeight.w200`.
    pub const WEIGHT_EXTRA_LIGHT: u16 = 200;
    /// Light font weight (`300`), mirroring Flutter's `FontWeight.w300`.
    pub const WEIGHT_LIGHT: u16 = 300;
    /// Regular font weight (`400`), mirroring Flutter's `FontWeight.w400`.
    pub const WEIGHT_REGULAR: u16 = 400;
    /// Medium font weight (`500`), mirroring Flutter's `FontWeight.w500`.
    pub const WEIGHT_MEDIUM: u16 = 500;
    /// Semibold font weight (`600`), mirroring Flutter's `FontWeight.w600`.
    pub const WEIGHT_SEMIBOLD: u16 = 600;
    /// Bold font weight (`700`), mirroring Flutter's `FontWeight.w700`.
    pub const WEIGHT_BOLD: u16 = 700;
    /// Extra-bold font weight (`800`), mirroring Flutter's `FontWeight.w800`.
    pub const WEIGHT_EXTRA_BOLD: u16 = 800;
    /// Black font weight (`900`), mirroring Flutter's `FontWeight.w900`.
    pub const WEIGHT_BLACK: u16 = 900;

    /// Creates a colourless text style.
    ///
    /// `font_weight` is a CSS/`FontWeight` axis value; the named
    /// [`Self::WEIGHT_THIN`]..=[`Self::WEIGHT_BLACK`] constants cover the
    /// Flutter `w100`..`w900` scale. Out-of-range weights are asserted in
    /// debug builds (Flutter likewise asserts on invalid text-style values).
    /// Every optional field starts absent (`None`/empty) and `inherit`
    /// starts `true`, mirroring Flutter's `TextStyle` constructor defaults
    /// (`painting/text_style.dart:485-537`).
    #[must_use]
    pub const fn new(font_size: f32, font_weight: u16, letter_spacing: f32) -> Self {
        debug_assert!(
            font_weight >= 100 && font_weight <= 900,
            "font weight must be within 100..=900"
        );
        Self {
            font_size,
            font_weight,
            letter_spacing,
            color: None,
            font_family: None,
            line_height: None,
            decoration: CupertinoTextDecoration::None,
            inherit: true,
            font_family_name: None,
            font_style: None,
            word_spacing: None,
            background_color: None,
            foreground: None,
            decoration_color: None,
            decoration_style: None,
            decoration_thickness: None,
            shadows: Vec::new(),
            font_features: None,
            font_variations: None,
        }
    }

    /// Returns the style with a dynamic colour attached.
    #[must_use]
    pub const fn with_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.color = Some(color);
        self
    }

    /// Returns the style with a host-loaded font attached (WP-8, C-10).
    ///
    /// At spawn the handle lands on `TextFont.font` as
    /// [`FontSource::Handle`]; the Flutter defaults' font-family names
    /// (`CupertinoSystemText`/`CupertinoSystemDisplay`,
    /// `cupertino/text_theme.dart:19-26,81-88`) cannot be loaded from a
    /// name, so hosts attach their own system-font handle here. Not
    /// `const` (like the `CupertinoTextThemeData` style builders):
    /// assigning drops any previously attached handle, and `Handle`
    /// drop cannot run in a constant context.
    #[must_use]
    pub fn with_font_family(mut self, font_family: Handle<Font>) -> Self {
        self.font_family = Some(font_family);
        self
    }

    /// Returns the style with a line-height ratio attached (WP-8, C-10).
    ///
    /// The ratio is a multiple of the font size (Flutter's
    /// `TextStyle.height`); `0.0` is legal. A negative or non-finite
    /// ratio clears the field back to `None` (the font's own metrics),
    /// following the foundation `UiText::line_height` policy
    /// (`display/text.rs`): Flutter asserts only against `NaN`
    /// (`painting/text_style.dart:514`), and corrupt ratios never reach
    /// a `LineHeight` component.
    #[must_use]
    pub const fn with_line_height(mut self, line_height: f32) -> Self {
        self.line_height = if line_height.is_finite() && line_height >= 0.0 {
            Some(line_height)
        } else {
            None
        };
        self
    }

    /// Returns the style with a text decoration attached (WP-8, C-10).
    #[must_use]
    pub const fn with_decoration(mut self, decoration: CupertinoTextDecoration) -> Self {
        self.decoration = decoration;
        self
    }

    /// Returns the style with merge participation set (WP-24-7, CUP-F01;
    /// Flutter's `TextStyle.inherit`, `painting/text_style.dart:537`).
    /// With `false`, [`Self::merged_over`] returns this style unchanged.
    #[must_use]
    pub const fn with_inherit(mut self, inherit: bool) -> Self {
        self.inherit = inherit;
        self
    }

    /// Returns the style with a font-family *name* attached (WP-24-7,
    /// CUP-F01; Flutter's `TextStyle.fontFamily`). The name is carried
    /// metadata (see [`Self::font_family_name`]); attaching a loadable
    /// handle is [`Self::with_font_family`]'s job.
    #[must_use]
    pub const fn with_font_family_name(mut self, name: &'static str) -> Self {
        self.font_family_name = Some(name);
        self
    }

    /// Returns the style with a slant attached (WP-24-7, CUP-F01;
    /// Flutter's `TextStyle.fontStyle`), projected onto `TextFont.style`
    /// at spawn.
    #[must_use]
    pub const fn with_font_style(mut self, font_style: FontStyle) -> Self {
        self.font_style = Some(font_style);
        self
    }

    /// Returns the style with a word spacing attached (WP-24-7, CUP-F01;
    /// Flutter's `TextStyle.wordSpacing`). A non-finite value clears the
    /// field back to `None` (the repair-on-write policy the line-height
    /// builder applies).
    #[must_use]
    pub const fn with_word_spacing(mut self, word_spacing: f32) -> Self {
        self.word_spacing = if word_spacing.is_finite() {
            Some(word_spacing)
        } else {
            None
        };
        self
    }

    /// Returns the style with a dynamic background colour attached
    /// (WP-24-7, CUP-F01; Flutter's `TextStyle.backgroundColor`),
    /// projected onto `TextBackgroundColor` at spawn.
    #[must_use]
    pub const fn with_background_color(mut self, background_color: CupertinoDynamicColor) -> Self {
        self.background_color = Some(background_color);
        self
    }

    /// Returns the style with a foreground paint colour attached
    /// (WP-24-7, CUP-F01; Flutter's `TextStyle.foreground`). The
    /// foreground wins over [`Self::with_color`] on resolution.
    #[must_use]
    pub const fn with_foreground(mut self, foreground: CupertinoDynamicColor) -> Self {
        self.foreground = Some(foreground);
        self
    }

    /// Returns the style with a decoration colour attached (WP-24-7,
    /// CUP-F01; Flutter's `TextStyle.decorationColor`), projected onto
    /// `UnderlineColor`/`StrikethroughColor` at spawn.
    #[must_use]
    pub const fn with_decoration_color(mut self, decoration_color: CupertinoDynamicColor) -> Self {
        self.decoration_color = Some(decoration_color);
        self
    }

    /// Returns the style with a decoration stroke pattern attached
    /// (WP-24-7, CUP-F01; Flutter's `TextDecorationStyle`). Carried but
    /// not projected (see the module docs).
    #[must_use]
    pub const fn with_decoration_style(
        mut self,
        decoration_style: CupertinoTextDecorationStyle,
    ) -> Self {
        self.decoration_style = Some(decoration_style);
        self
    }

    /// Returns the style with a decoration thickness multiplier attached
    /// (WP-24-7, CUP-F01; Flutter's `TextStyle.decorationThickness`).
    /// A negative or non-finite value clears the field back to `None`.
    /// Carried but not projected (see the module docs).
    #[must_use]
    pub const fn with_decoration_thickness(mut self, thickness: f32) -> Self {
        self.decoration_thickness = if thickness.is_finite() && thickness >= 0.0 {
            Some(thickness)
        } else {
            None
        };
        self
    }

    /// Returns the style with a shadow appended (WP-24-7, CUP-F01;
    /// Flutter's `TextStyle.shadows`, painted in list order). Shadows
    /// are carried but not projected (see the module docs).
    #[must_use]
    pub fn with_shadow(mut self, shadow: CupertinoTextShadow) -> Self {
        self.shadows.push(shadow);
        self
    }

    /// Returns the style with its shadow list replaced (WP-24-7,
    /// CUP-F01; Flutter's `TextStyle.shadows`).
    #[must_use]
    pub fn with_shadows(mut self, shadows: Vec<CupertinoTextShadow>) -> Self {
        self.shadows = shadows;
        self
    }

    /// Returns the style with OpenType features attached (WP-24-7,
    /// CUP-F01; Flutter's `TextStyle.fontFeatures`), projected onto
    /// `TextFont.font_features` at spawn.
    #[must_use]
    pub fn with_font_features(mut self, font_features: FontFeatures) -> Self {
        self.font_features = Some(font_features);
        self
    }

    /// Returns the style with variable-font axes attached (WP-24-7,
    /// CUP-F01; Flutter's `TextStyle.fontVariations`), projected onto
    /// `TextFont.font_variations` at spawn.
    #[must_use]
    pub fn with_font_variations(mut self, font_variations: FontVariations) -> Self {
        self.font_variations = Some(font_variations);
        self
    }

    /// The Bevy font source for this style: the attached handle when set,
    /// otherwise the ambient default (`FontSource::default()`), so a
    /// style without [`Self::with_font_family`] spawns byte-identically
    /// to the pre-WP-8 form.
    #[must_use]
    pub fn font_source(&self) -> FontSource {
        self.font_family
            .as_ref()
            .map_or_else(FontSource::default, |handle| {
                FontSource::Handle(handle.clone())
            })
    }

    /// The Bevy line height for this style, when set and valid.
    ///
    /// Repairs a directly-assigned corrupt ratio (negative or
    /// non-finite) to `None` on read, like the theme's effective-read
    /// policy for `text_scale`; `None` applies no style line height at
    /// spawn (Bevy's required-component default stands).
    #[must_use]
    pub const fn resolved_line_height(&self) -> Option<LineHeight> {
        match self.line_height {
            Some(ratio) if ratio.is_finite() && ratio >= 0.0 => {
                Some(LineHeight::RelativeToFont(ratio))
            }
            _ => None,
        }
    }

    /// The dynamic colour a spawn binds: the foreground paint when set,
    /// else the plain colour (Flutter's foreground favour,
    /// `painting/text_style.dart:544-546`).
    #[must_use]
    pub const fn resolved_binding_color(&self) -> Option<CupertinoDynamicColor> {
        match &self.foreground {
            Some(foreground) => Some(*foreground),
            None => self.color,
        }
    }

    /// Resolves the optional colour against `theme`: the foreground paint
    /// when set, else the plain colour, else `None` (widget foreground).
    #[must_use]
    pub const fn resolved_color(&self, theme: &CupertinoThemeData) -> Option<Color> {
        match &self.resolved_binding_color() {
            Some(color) => Some(theme.resolved_color(color)),
            None => None,
        }
    }

    /// Resolves the optional background colour against `theme`
    /// (WP-24-7, CUP-F01).
    #[must_use]
    pub const fn resolved_background_color(&self, theme: &CupertinoThemeData) -> Option<Color> {
        match &self.background_color {
            Some(color) => Some(theme.resolved_color(color)),
            None => None,
        }
    }

    /// Resolves the optional decoration colour against `theme`
    /// (WP-24-7, CUP-F01).
    #[must_use]
    pub const fn resolved_decoration_color(&self, theme: &CupertinoThemeData) -> Option<Color> {
        match &self.decoration_color {
            Some(color) => Some(theme.resolved_color(color)),
            None => None,
        }
    }

    /// The word spacing with direct-assignment repair applied (a finite
    /// value passes through, anything else reads as `None`; WP-24-7,
    /// CUP-F01).
    #[must_use]
    pub const fn resolved_word_spacing(&self) -> Option<f32> {
        match self.word_spacing {
            Some(spacing) if spacing.is_finite() => Some(spacing),
            _ => None,
        }
    }

    /// The decoration thickness with direct-assignment repair applied
    /// (finite and `>= 0.0` passes through, anything else reads as
    /// `None`; WP-24-7, CUP-F01).
    #[must_use]
    pub const fn resolved_decoration_thickness(&self) -> Option<f32> {
        match self.decoration_thickness {
            Some(thickness) if thickness.is_finite() && thickness >= 0.0 => Some(thickness),
            _ => None,
        }
    }

    /// The Bevy `FontVariations` for this style: the attached axes, or
    /// the empty default when unset (WP-24-7, CUP-F01).
    #[must_use]
    pub fn resolved_font_variations(&self) -> FontVariations {
        self.font_variations.clone().unwrap_or_default()
    }

    /// Layers this style over `fallback`, mirroring Flutter's
    /// `TextStyle.merge` (`painting/text_style.dart:1057-1078`, read as
    /// `fallback.merge(self)`; WP-24-7, CUP-F01):
    ///
    /// * with [`Self::inherit`] `false`, this style is returned
    ///   unchanged — nothing is filled from the fallback;
    /// * otherwise every optional field this style leaves unset
    ///   inherits the fallback's value, and set fields win. The three
    ///   always-authored scalars (size, weight, tracking) always come
    ///   from this style: unlike Flutter they are non-optional here, so
    ///   "unset" is indistinguishable from an authored value and the
    ///   field doc names the limitation. An empty shadow list inherits
    ///   the fallback's, and a `None` decoration inherits the fallback's
    ///   (likewise indistinguishable from an explicit
    ///   `TextDecoration.none`).
    #[must_use]
    pub fn merged_over(&self, fallback: &Self) -> Self {
        if !self.inherit {
            return self.clone();
        }
        Self {
            font_size: self.font_size,
            font_weight: self.font_weight,
            letter_spacing: self.letter_spacing,
            color: self.color.or(fallback.color),
            font_family: self
                .font_family
                .clone()
                .or_else(|| fallback.font_family.clone()),
            line_height: self.line_height.or(fallback.line_height),
            decoration: if self.decoration == CupertinoTextDecoration::None {
                fallback.decoration
            } else {
                self.decoration
            },
            inherit: true,
            font_family_name: self.font_family_name.or(fallback.font_family_name),
            font_style: self.font_style.or(fallback.font_style),
            word_spacing: self.word_spacing.or(fallback.word_spacing),
            background_color: self.background_color.or(fallback.background_color),
            foreground: self.foreground.or(fallback.foreground),
            decoration_color: self.decoration_color.or(fallback.decoration_color),
            decoration_style: self.decoration_style.or(fallback.decoration_style),
            decoration_thickness: self.decoration_thickness.or(fallback.decoration_thickness),
            shadows: if self.shadows.is_empty() {
                fallback.shadows.clone()
            } else {
                self.shadows.clone()
            },
            font_features: self
                .font_features
                .clone()
                .or_else(|| fallback.font_features.clone()),
            font_variations: self
                .font_variations
                .clone()
                .or_else(|| fallback.font_variations.clone()),
        }
    }
}

impl Default for CupertinoTextStyle {
    /// Mirrors Flutter's default text style (`cupertino/text_theme.dart:19-26`:
    /// `inherit: false`, `CupertinoSystemText`, 17 pt, regular weight,
    /// `-0.41` letter spacing, no colour of its own).
    fn default() -> Self {
        Self::new(17.0, Self::WEIGHT_REGULAR, -0.41)
            .with_inherit(false)
            .with_font_family_name(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY)
    }
}

/// Apple HIG text theme used by Cupertino widgets.
///
/// The nine styles are the ones Flutter exposes through
/// `CupertinoTextThemeData`: navigation titles (standard and large), bar
/// actions (regular, small, and navigation-bar), tab labels, date/time
/// pickers, wheel pickers, and body text. The three action styles derive
/// their colour from the theme's primary colour; see
/// [`CupertinoTextThemeData::default_with_primary`].
///
/// Sealed (`#[non_exhaustive]`): build by customising
/// [`CupertinoTextThemeData::default()`] through the `with_*` builders
/// instead of a struct literal, so styles can be added without breaking
/// hosts. The fields stay public for reading and in-place adjustment.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct CupertinoTextThemeData {
    /// Title in a standard navigation bar (17 pt, semibold).
    pub nav_title: CupertinoTextStyle,
    /// Title in a sliver navigation bar (34 pt, bold).
    pub nav_large_title: CupertinoTextStyle,
    /// Interactive text in a button without background (17 pt).
    pub action: CupertinoTextStyle,
    /// Interactive text in a small button (15 pt, `-0.23` tracking).
    ///
    /// Mirrors Flutter's `actionSmallTextStyle`
    /// (`cupertino/text_theme.dart:49-56`); its colour derives from the
    /// primary colour like [`Self::action`].
    pub action_small: CupertinoTextStyle,
    /// Interactive text in a navigation bar (17 pt, `-0.41` tracking).
    ///
    /// Mirrors Flutter's `navActionTextStyle`, which delegates to the
    /// action style (`cupertino/text_theme.dart:422-423`); its colour
    /// derives from the primary colour like [`Self::action`].
    pub nav_action: CupertinoTextStyle,
    /// Unselected tab label (10 pt, medium).
    pub tab_label: CupertinoTextStyle,
    /// Text inside a date/time picker (21 pt).
    pub date_time_picker: CupertinoTextStyle,
    /// Text inside a wheel picker (21 pt).
    pub picker: CupertinoTextStyle,
    /// General body text (17 pt).
    pub text: CupertinoTextStyle,
    /// The primary colour the derived action colours were last
    /// materialised from (WP-28-1, CUP-F04; Flutter's
    /// `CupertinoTextThemeData._primaryColor`,
    /// `cupertino/text_theme.dart:139-147,166`): the cascade source
    /// for derived action styles, filled into a colourless derived
    /// style on the next primary change. `None` only before the
    /// first materialisation (no public constructor leaves it unset:
    /// [`Self::default_with_primary`] always stores one). Read it
    /// through [`Self::stored_primary_color`], steer it through
    /// [`Self::with_primary_color`].
    pub(crate) stored_primary_color: Option<CupertinoDynamicColor>,
    /// Whether [`Self::action`]'s colour is derived from
    /// [`Self::stored_primary_color`] (true for the defaults, false
    /// once a coloured/foreground style is installed through
    /// [`Self::with_action`]; CUP-F04 provenance — see the module
    /// docs). Read it through [`Self::action_color_is_derived`].
    pub(crate) action_color_derived: bool,
    /// Whether [`Self::action_small`]'s colour is derived (see
    /// [`Self::action_color_derived`]).
    pub(crate) action_small_color_derived: bool,
    /// Whether [`Self::nav_action`]'s colour is derived (see
    /// [`Self::action_color_derived`]).
    pub(crate) nav_action_color_derived: bool,
}

/// Whether an installed action style's binding colour is derived
/// from the primary (WP-28-1, CUP-F04): only a style with neither a
/// plain colour nor a foreground paint derives — a foreground is
/// the explicit paint (Flutter's `foreground` favour,
/// `painting/text_style.dart:697-710`), so it is kept verbatim.
const fn style_is_derived(style: &CupertinoTextStyle) -> bool {
    style.color.is_none() && style.foreground.is_none()
}

/// Fills a derived action style's colour from `primary` when one is
/// stored (WP-28-1, CUP-F04; Flutter's default action styles carry
/// the primary, `cupertino/text_theme.dart:418-423`). Explicit
/// styles and the no-stored-primary case pass through untouched.
const fn fill_derived_action_color(
    mut style: CupertinoTextStyle,
    derived: bool,
    primary: Option<CupertinoDynamicColor>,
) -> CupertinoTextStyle {
    if derived && let Some(primary) = primary {
        style.color = Some(primary);
    }
    style
}

/// Opaque label colour: black in light appearance, white in dark appearance.
const fn label_color() -> CupertinoDynamicColor {
    CupertinoDynamicColor::with_dark(Color::BLACK, Color::WHITE)
}

/// De-emphasised grey for unselected tab labels.
const fn inactive_gray_color() -> CupertinoDynamicColor {
    CupertinoDynamicColor::with_dark(
        Color::srgb_u8(0x99, 0x99, 0x99),
        Color::srgb_u8(0x75, 0x75, 0x75),
    )
}

impl Default for CupertinoTextThemeData {
    /// Returns the default theme with the action styles derived from
    /// `CupertinoColors::ACTIVE_BLUE`.
    fn default() -> Self {
        Self::default_with_primary(CupertinoColors::ACTIVE_BLUE)
    }
}

impl CupertinoTextThemeData {
    /// Returns the default text theme with the action styles derived from
    /// `primary`.
    ///
    /// Mirrors Flutter's `CupertinoTextThemeData(primaryColor: ...)`
    /// (`cupertino/text_theme.dart:139-147`): the `action`, `action_small`,
    /// and `nav_action` styles take `primary` as their colour (Flutter's
    /// `_TextThemeDefaultsBuilder`, `text_theme.dart:418-423`), while every
    /// other style keeps its Apple HIG default.
    #[must_use]
    pub const fn default_with_primary(primary: CupertinoDynamicColor) -> Self {
        // Flutter's defaults all carry `inherit: false` and a system
        // font-family name (`CupertinoSystemText` below 20 pt,
        // `CupertinoSystemDisplay` at 20 pt and above —
        // `cupertino/text_theme.dart:19-123`); the names ride
        // `font_family_name` while the loadable handle stays `None`
        // (WP-24-7, CUP-F01 — see the module docs).
        Self {
            nav_title: CupertinoTextStyle::new(17.0, CupertinoTextStyle::WEIGHT_SEMIBOLD, -0.41)
                .with_color(label_color())
                .with_inherit(false)
                .with_font_family_name(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY),
            nav_large_title: CupertinoTextStyle::new(34.0, CupertinoTextStyle::WEIGHT_BOLD, 0.38)
                .with_color(label_color())
                .with_inherit(false)
                .with_font_family_name(CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY),
            action: CupertinoTextStyle::new(17.0, CupertinoTextStyle::WEIGHT_REGULAR, -0.41)
                .with_color(primary)
                .with_inherit(false)
                .with_font_family_name(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY),
            action_small: CupertinoTextStyle::new(15.0, CupertinoTextStyle::WEIGHT_REGULAR, -0.23)
                .with_color(primary)
                .with_inherit(false)
                .with_font_family_name(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY),
            nav_action: CupertinoTextStyle::new(17.0, CupertinoTextStyle::WEIGHT_REGULAR, -0.41)
                .with_color(primary)
                .with_inherit(false)
                .with_font_family_name(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY),
            tab_label: CupertinoTextStyle::new(10.0, CupertinoTextStyle::WEIGHT_MEDIUM, -0.24)
                .with_color(inactive_gray_color())
                .with_inherit(false)
                .with_font_family_name(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY),
            date_time_picker: CupertinoTextStyle::new(
                21.0,
                CupertinoTextStyle::WEIGHT_REGULAR,
                0.4,
            )
            .with_color(label_color())
            .with_inherit(false)
            .with_font_family_name(CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY),
            picker: CupertinoTextStyle::new(21.0, CupertinoTextStyle::WEIGHT_REGULAR, -0.6)
                .with_color(label_color())
                .with_inherit(false)
                .with_font_family_name(CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY),
            text: CupertinoTextStyle::new(17.0, CupertinoTextStyle::WEIGHT_REGULAR, -0.41)
                .with_color(label_color())
                .with_inherit(false)
                .with_font_family_name(CUPERTINO_SYSTEM_TEXT_FONT_FAMILY),
            stored_primary_color: Some(primary),
            action_color_derived: true,
            action_small_color_derived: true,
            nav_action_color_derived: true,
        }
    }

    /// The primary colour the derived action colours were last
    /// materialised from (see the `stored_primary_color` field docs;
    /// `None` only before any materialisation).
    #[must_use]
    pub const fn stored_primary_color(&self) -> Option<CupertinoDynamicColor> {
        self.stored_primary_color
    }

    /// Whether [`Self::action`]'s colour derives from the primary
    /// (WP-28-1, CUP-F04): derived styles follow
    /// [`Self::with_primary_color`], explicit ones never do.
    #[must_use]
    pub const fn action_color_is_derived(&self) -> bool {
        self.action_color_derived
    }

    /// Whether [`Self::action_small`]'s colour derives from the
    /// primary (see [`Self::action_color_is_derived`]).
    #[must_use]
    pub const fn action_small_color_is_derived(&self) -> bool {
        self.action_small_color_derived
    }

    /// Whether [`Self::nav_action`]'s colour derives from the
    /// primary (see [`Self::action_color_is_derived`]).
    #[must_use]
    pub const fn nav_action_color_is_derived(&self) -> bool {
        self.nav_action_color_derived
    }

    /// Returns the text theme with `primary` as the new derivation
    /// source: every derived action style (including a colourless
    /// one) takes `primary` as its colour, explicit action styles
    /// keep theirs verbatim — even when it equals the previous
    /// primary (WP-28-1, CUP-F04; Flutter derives only the
    /// unspecified styles, `cupertino/text_theme.dart:196-228`).
    #[must_use]
    pub const fn with_primary_color(mut self, primary: CupertinoDynamicColor) -> Self {
        self.cascade_primary_color(primary);
        self
    }

    /// Re-derives the derived action colours onto `primary` and
    /// records it as the stored derivation source (see
    /// [`Self::with_primary_color`]). Crate-internal: the theme-level
    /// builder and the runtime cascade system drive it.
    pub(crate) const fn cascade_primary_color(&mut self, primary: CupertinoDynamicColor) {
        self.stored_primary_color = Some(primary);
        if self.action_color_derived && self.action.foreground.is_none() {
            self.action.color = Some(primary);
        }
        if self.action_small_color_derived && self.action_small.foreground.is_none() {
            self.action_small.color = Some(primary);
        }
        if self.nav_action_color_derived && self.nav_action.foreground.is_none() {
            self.nav_action.color = Some(primary);
        }
    }

    /// Installs the action style's colour as *explicit* (WP-28-1,
    /// CUP-F04): it survives every later primary cascade verbatim,
    /// even when equal to the primary it replaces the derivation
    /// from. The rest of the style is untouched.
    #[must_use]
    pub const fn with_action_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.action.color = Some(color);
        self.action_color_derived = false;
        self
    }

    /// Installs the small-action style's colour as *explicit* (see
    /// [`Self::with_action_color`]).
    #[must_use]
    pub const fn with_action_small_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.action_small.color = Some(color);
        self.action_small_color_derived = false;
        self
    }

    /// Installs the nav-action style's colour as *explicit* (see
    /// [`Self::with_action_color`]).
    #[must_use]
    pub const fn with_nav_action_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.nav_action.color = Some(color);
        self.nav_action_color_derived = false;
        self
    }

    /// Returns the theme with the navigation-title style replaced.
    #[must_use]
    pub fn with_nav_title(mut self, style: CupertinoTextStyle) -> Self {
        self.nav_title = style;
        self
    }

    /// Returns the theme with the large-navigation-title style replaced.
    #[must_use]
    pub fn with_nav_large_title(mut self, style: CupertinoTextStyle) -> Self {
        self.nav_large_title = style;
        self
    }

    /// Returns the theme with the bar-action style replaced.
    ///
    /// Provenance (WP-28-1, CUP-F04): a style carrying a colour or a
    /// foreground paint is *explicit* and survives primary cascades
    /// verbatim; a colourless style (no `color`, no `foreground`)
    /// is *derived* — its colour is filled from the stored primary
    /// now and follows every later primary change.
    #[must_use]
    pub fn with_action(mut self, style: CupertinoTextStyle) -> Self {
        let derived = style_is_derived(&style);
        self.action_color_derived = derived;
        self.action = fill_derived_action_color(style, derived, self.stored_primary_color);
        self
    }

    /// Returns the theme with the small-button action style replaced
    /// (provenance as in [`Self::with_action`]).
    #[must_use]
    pub fn with_action_small(mut self, style: CupertinoTextStyle) -> Self {
        let derived = style_is_derived(&style);
        self.action_small_color_derived = derived;
        self.action_small = fill_derived_action_color(style, derived, self.stored_primary_color);
        self
    }

    /// Returns the theme with the navigation-bar action style
    /// replaced (provenance as in [`Self::with_action`]).
    #[must_use]
    pub fn with_nav_action(mut self, style: CupertinoTextStyle) -> Self {
        let derived = style_is_derived(&style);
        self.nav_action_color_derived = derived;
        self.nav_action = fill_derived_action_color(style, derived, self.stored_primary_color);
        self
    }

    /// Returns the theme with the tab-label style replaced.
    #[must_use]
    pub fn with_tab_label(mut self, style: CupertinoTextStyle) -> Self {
        self.tab_label = style;
        self
    }

    /// Returns the theme with the date/time-picker style replaced.
    #[must_use]
    pub fn with_date_time_picker(mut self, style: CupertinoTextStyle) -> Self {
        self.date_time_picker = style;
        self
    }

    /// Returns the theme with the wheel-picker style replaced.
    #[must_use]
    pub fn with_picker(mut self, style: CupertinoTextStyle) -> Self {
        self.picker = style;
        self
    }

    /// Returns the theme with the body-text style replaced.
    #[must_use]
    pub fn with_text(mut self, style: CupertinoTextStyle) -> Self {
        self.text = style;
        self
    }
}

#[cfg(test)]
mod tests {
    use bevy::asset::Handle;
    use bevy::text::{Font, FontSource, LineHeight};

    use super::{CupertinoTextDecoration, CupertinoTextStyle, CupertinoTextThemeData};

    #[test]
    fn new_and_default_carry_no_font_line_height_or_decoration() {
        // WP-8/C-10 acceptance (default null-change): `new()`/`Default`
        // initialise `None`/`None`/`None`, so every default style keeps
        // the ambient host font. Flutter's defaults name
        // `CupertinoSystemText`/`CupertinoSystemDisplay`
        // (`cupertino/text_theme.dart:19-26,81-88`) — names, not loadable
        // handles — and `decoration: TextDecoration.none` (`:19-26`).
        // WP-24-7/CUP-F01 pins the merge/family axes on top: bare `new()`
        // mirrors Flutter's `TextStyle` constructor (`inherit: true`, no
        // family name), while `Default` mirrors `_kDefaultTextStyle`
        // (`inherit: false`, `CupertinoSystemText`).
        let built = CupertinoTextStyle::new(17.0, 400, -0.41);
        assert!(built.inherit, "Flutter TextStyle defaults inherit=true");
        assert_eq!(built.font_family_name, None);
        assert_eq!(built.font_style, None);
        assert_eq!(built.word_spacing, None);
        assert_eq!(built.background_color, None);
        assert_eq!(built.foreground, None);
        assert_eq!(built.decoration_color, None);
        assert_eq!(built.decoration_style, None);
        assert_eq!(built.decoration_thickness, None);
        assert_eq!(built.shadows.len(), 0);
        assert_eq!(built.font_features, None);
        assert_eq!(built.font_variations, None);

        let style = CupertinoTextStyle::default();
        assert!(!style.inherit, "cupertino defaults carry inherit=false");
        assert_eq!(style.font_family_name, Some("CupertinoSystemText"));
        assert_eq!(style.font_family, None);
        assert_eq!(style.line_height, None);
        assert_eq!(style.decoration, CupertinoTextDecoration::None);
        assert_eq!(style.font_source(), FontSource::default());
        assert_eq!(style.resolved_line_height(), None);

        // The nine-theme-default family/inherit table (CUP-F01):
        // `CupertinoSystemText` below 20 pt, `CupertinoSystemDisplay`
        // at/above it, `inherit: false` everywhere
        // (`cupertino/text_theme.dart:19-123`).
        let theme = CupertinoTextThemeData::default();
        let table = [
            (&theme.nav_title, "CupertinoSystemText"),
            (&theme.nav_large_title, "CupertinoSystemDisplay"),
            (&theme.action, "CupertinoSystemText"),
            (&theme.action_small, "CupertinoSystemText"),
            (&theme.nav_action, "CupertinoSystemText"),
            (&theme.tab_label, "CupertinoSystemText"),
            (&theme.date_time_picker, "CupertinoSystemDisplay"),
            (&theme.picker, "CupertinoSystemDisplay"),
            (&theme.text, "CupertinoSystemText"),
        ];
        for (default_style, family) in table {
            assert_eq!(default_style.font_family, None);
            assert_eq!(default_style.line_height, None);
            assert_eq!(default_style.decoration, CupertinoTextDecoration::None);
            assert!(
                !default_style.inherit,
                "all cupertino defaults inherit=false"
            );
            assert_eq!(default_style.font_family_name, Some(family));
        }
        assert_eq!(
            super::CUPERTINO_SYSTEM_TEXT_FONT_FAMILY,
            "CupertinoSystemText",
            "the named constant is Flutter's exact family string"
        );
        assert_eq!(
            super::CUPERTINO_SYSTEM_DISPLAY_FONT_FAMILY,
            "CupertinoSystemDisplay"
        );
    }

    #[test]
    fn builders_attach_font_line_height_and_decoration() {
        // WP-8/C-10: the fluent builders carry the three new fields;
        // the font resolves to a `FontSource::Handle` and the ratio to
        // `LineHeight::RelativeToFont` (Flutter's `TextStyle.height`,
        // `painting/text_style.dart:669`).
        let handle: Handle<Font> = Handle::default();
        let style = CupertinoTextStyle::new(17.0, 400, -0.41)
            .with_font_family(handle.clone())
            .with_line_height(1.25)
            .with_decoration(CupertinoTextDecoration::Underline);
        assert_eq!(style.font_family, Some(handle.clone()));
        assert_eq!(style.font_source(), FontSource::Handle(handle));
        assert_eq!(style.line_height, Some(1.25));
        assert_eq!(
            style.resolved_line_height(),
            Some(LineHeight::RelativeToFont(1.25))
        );
        assert_eq!(style.decoration, CupertinoTextDecoration::Underline);
        // Untouched fields keep their `new()` values.
        assert_eq!(style.font_size.to_bits(), 17.0_f32.to_bits());
        assert_eq!(style.color, None);
    }

    #[test]
    fn line_height_builder_and_resolved_read_reject_corrupt_ratios() {
        // Flutter asserts only against `NaN` for `height`
        // (`painting/text_style.dart:514`); the foundation `UiText`
        // policy additionally drops negative/non-finite ratios. The
        // builder clears them to `None`, and a direct field assignment
        // is repaired on read by `resolved_line_height`. `0.0` stays
        // legal (zero-height lines).
        for corrupt in [-1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let style = CupertinoTextStyle::default().with_line_height(corrupt);
            assert_eq!(style.line_height, None, "builder({corrupt}) must clear");
            assert_eq!(style.resolved_line_height(), None);
        }
        let zero = CupertinoTextStyle::default().with_line_height(0.0);
        assert_eq!(zero.line_height, Some(0.0));
        assert_eq!(
            zero.resolved_line_height(),
            Some(LineHeight::RelativeToFont(0.0))
        );

        for corrupt in [f32::NAN, -2.0] {
            let direct = CupertinoTextStyle {
                line_height: Some(corrupt),
                ..CupertinoTextStyle::default()
            };
            assert_eq!(direct.resolved_line_height(), None);
        }
        let direct = CupertinoTextStyle {
            line_height: Some(2.0),
            ..CupertinoTextStyle::default()
        };
        assert_eq!(
            direct.resolved_line_height(),
            Some(LineHeight::RelativeToFont(2.0))
        );
    }

    #[test]
    fn decoration_membership_matches_the_flutter_presence_bits() {
        // Flutter `TextDecoration` presence bits (`dart:ui`, carried by
        // `TextStyle.decoration`, `painting/text_style.dart:731-732`):
        // `none` (the default), `underline`, `lineThrough`, and their
        // combination. `overline` has no Bevy component and therefore
        // no variant (see the module docs).
        assert_eq!(
            CupertinoTextDecoration::default(),
            CupertinoTextDecoration::None
        );
        let cases = [
            (CupertinoTextDecoration::None, false, false),
            (CupertinoTextDecoration::Underline, true, false),
            (CupertinoTextDecoration::Strikethrough, false, true),
            (CupertinoTextDecoration::Both, true, true),
        ];
        for (decoration, underline, strikethrough) in cases {
            assert_eq!(decoration.is_underline(), underline, "{decoration:?}");
            assert_eq!(
                decoration.is_strikethrough(),
                strikethrough,
                "{decoration:?}"
            );
            assert!(CupertinoTextDecoration::ALL.contains(&decoration));
        }
    }

    #[test]
    fn core_field_builders_and_resolved_reads() {
        // WP-24-7/CUP-F01: every Flutter `TextStyle` core field the
        // audit named (`painting/text_style.dart:537 inherit`, `:632
        // fontStyle`, `:641 wordSpacing`, `:558 backgroundColor`, `:710
        // foreground`, `:735-783 decoration*`, `:805 shadows`, `:820-845
        // fontFeatures/fontVariations`) attaches through its builder and
        // reads back through the matching `resolved_*` repair.
        use bevy::text::{
            FontFeatureTag, FontFeatures, FontStyle, FontVariationTag, FontVariations,
        };

        use super::{CupertinoTextDecorationStyle, CupertinoTextShadow};
        use crate::foundations::colors::CupertinoColors;
        use crate::foundations::theme::CupertinoThemeData;

        let shadow = CupertinoTextShadow::new(CupertinoColors::SYSTEM_RED, 1.0, -2.0, 3.0);
        assert_eq!(shadow.resolved_blur_radius().to_bits(), 3.0_f32.to_bits());
        let corrupt_shadow =
            CupertinoTextShadow::new(CupertinoColors::SYSTEM_RED, f32::NAN, 0.0, -1.0);
        assert_eq!(corrupt_shadow.offset_x.to_bits(), 0.0_f32.to_bits());
        assert_eq!(
            corrupt_shadow.resolved_blur_radius().to_bits(),
            0.0_f32.to_bits()
        );

        let features = FontFeatures::builder()
            .enable(FontFeatureTag::STANDARD_LIGATURES)
            .build();
        let variations = FontVariations::builder()
            .set(FontVariationTag::WEIGHT, 700.0)
            .build();
        let style = CupertinoTextStyle::new(17.0, 400, -0.41)
            .with_inherit(false)
            .with_font_family_name("CupertinoSystemText")
            .with_font_style(FontStyle::Italic)
            .with_word_spacing(2.5)
            .with_background_color(CupertinoColors::SYSTEM_BLUE)
            .with_foreground(CupertinoColors::SYSTEM_RED)
            .with_color(CupertinoColors::SYSTEM_GREEN)
            .with_decoration(CupertinoTextDecoration::Underline)
            .with_decoration_color(CupertinoColors::SYSTEM_RED)
            .with_decoration_style(CupertinoTextDecorationStyle::Wavy)
            .with_decoration_thickness(2.0)
            .with_shadow(shadow)
            .with_font_features(features.clone())
            .with_font_variations(variations.clone());
        assert!(!style.inherit);
        assert_eq!(style.font_family_name, Some("CupertinoSystemText"));
        assert_eq!(style.font_style, Some(FontStyle::Italic));
        assert_eq!(style.resolved_word_spacing(), Some(2.5));
        assert_eq!(style.shadows, vec![shadow]);
        assert_eq!(style.font_features, Some(features));
        assert_eq!(style.resolved_font_variations(), variations);
        assert_eq!(
            style.decoration_style,
            Some(CupertinoTextDecorationStyle::Wavy)
        );
        assert_eq!(style.resolved_decoration_thickness(), Some(2.0));
        assert_eq!(
            CupertinoTextDecorationStyle::default(),
            CupertinoTextDecorationStyle::Solid
        );
        assert_eq!(CupertinoTextDecorationStyle::ALL.len(), 5);

        // Resolution: the foreground paint wins over the plain colour
        // (Flutter's merge favour), background and decoration colours
        // resolve against the same theme quadrants.
        let dark = CupertinoThemeData::default()
            .with_brightness(crate::foundations::colors::CupertinoBrightness::Dark);
        assert_eq!(
            style.resolved_binding_color(),
            Some(CupertinoColors::SYSTEM_RED)
        );
        assert_eq!(
            style.resolved_color(&dark),
            Some(dark.resolved_color(&CupertinoColors::SYSTEM_RED)),
            "foreground wins over color"
        );
        assert_ne!(
            style.resolved_color(&dark),
            Some(dark.resolved_color(&CupertinoColors::SYSTEM_GREEN))
        );
        assert_eq!(
            style.resolved_background_color(&dark),
            Some(dark.resolved_color(&CupertinoColors::SYSTEM_BLUE))
        );
        assert_eq!(
            style.resolved_decoration_color(&dark),
            Some(dark.resolved_color(&CupertinoColors::SYSTEM_RED))
        );

        // Corrupt values never survive the builders or the reads.
        let corrupt = CupertinoTextStyle::default()
            .with_word_spacing(f32::NAN)
            .with_decoration_thickness(-1.0);
        assert_eq!(corrupt.word_spacing, None);
        assert_eq!(corrupt.resolved_word_spacing(), None);
        assert_eq!(corrupt.decoration_thickness, None);
        assert_eq!(corrupt.resolved_decoration_thickness(), None);
        let direct = CupertinoTextStyle {
            word_spacing: Some(f32::INFINITY),
            decoration_thickness: Some(-2.0),
            ..CupertinoTextStyle::default()
        };
        assert_eq!(direct.resolved_word_spacing(), None);
        assert_eq!(direct.resolved_decoration_thickness(), None);
        // Negative word spacing is legal Flutter (words closer).
        assert_eq!(
            CupertinoTextStyle::default()
                .with_word_spacing(-1.5)
                .resolved_word_spacing(),
            Some(-1.5)
        );
    }

    #[test]
    fn merged_over_follows_flutter_merge_semantics() {
        // WP-24-7/CUP-F01: `merged_over(fallback)` mirrors Flutter's
        // `fallback.merge(self)` (`painting/text_style.dart:1078-1090`):
        // an inheriting style fills its unset fields from the fallback,
        // a non-inheriting one (`inherit: false`, every cupertino
        // default) returns unchanged.
        use super::CupertinoTextShadow;
        use crate::foundations::colors::CupertinoColors;

        let shadow = CupertinoTextShadow::new(CupertinoColors::SYSTEM_RED, 0.0, 1.0, 2.0);
        let fallback = CupertinoTextStyle::new(21.0, 700, 0.4)
            .with_color(CupertinoColors::SYSTEM_BLUE)
            .with_background_color(CupertinoColors::SYSTEM_RED)
            .with_word_spacing(2.0)
            .with_shadow(shadow);
        let over = CupertinoTextStyle::new(17.0, 400, -0.41)
            .with_foreground(CupertinoColors::SYSTEM_GREEN);
        let merged = over.merged_over(&fallback);
        assert!(merged.inherit, "the merge result inherits (other.inherit)");
        assert_eq!(
            merged.font_size.to_bits(),
            17.0_f32.to_bits(),
            "authored scalars stay"
        );
        assert_eq!(
            merged.color,
            Some(CupertinoColors::SYSTEM_BLUE),
            "unset inherits"
        );
        assert_eq!(
            merged.foreground,
            Some(CupertinoColors::SYSTEM_GREEN),
            "set wins"
        );
        assert_eq!(
            merged.background_color,
            Some(CupertinoColors::SYSTEM_RED),
            "unset inherits"
        );
        assert_eq!(merged.word_spacing, Some(2.0));
        assert_eq!(merged.shadows, vec![shadow], "empty list inherits");

        let sealed = over.with_inherit(false);
        assert_eq!(
            sealed.merged_over(&fallback),
            sealed,
            "inherit=false returns the style unchanged"
        );
    }
}

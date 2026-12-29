//! Cupertino text-input constants and small geometry helpers.
//!
//! Logical-pixel sizes, colours, and timing values for text fields, search
//! fields, the selection toolbar, the magnifier, and the caret, each traced
//! to its Flutter source where possible, plus the [`hairline_width_dp`] and
//! [`ios_caret_opacity_at`] helpers.

use super::{Color, CupertinoDynamicColor};
use bevy::color::Alpha;

// ---------------------------------------------------------------------------
// Geometry and colour constants
// ---------------------------------------------------------------------------

/// Corner radius of a standard Cupertino text field, in logical pixels
/// (`text_field.dart`, `_kDefaultRoundedBorderDecoration`).
pub const TEXT_FIELD_BORDER_RADIUS_DP: f32 = 5.0;

/// Inner padding of a text field, in logical pixels (Flutter's
/// `EdgeInsets.all(7.0)` default).
pub const TEXT_FIELD_PADDING_DP: f32 = 7.0;

/// Default minimum height of a text field, in logical pixels.
///
/// Flutter's default rounded-border decoration sets no minimum height
/// (`text_field.dart`, `_kDefaultRoundedBorderDecoration`): the field sizes
/// to its content (one body line plus the 7 dp padding). The former
/// invented 34 dp floor is gone (C57); hosts that want a taller field set
/// `min_height`/`min_lines` explicitly.
pub const TEXT_FIELD_MIN_HEIGHT_DP: f32 = 0.0;

/// Default border width of a text field, in logical pixels.
///
/// Flutter's `_kDefaultRoundedBorderSide` is `width: 0.0`
/// (`text_field.dart:36-42`), which paints as a hairline of one
/// physical pixel — the visual sync resolves the authored zero at
/// the surface node's scale factor. Hosts that want an explicit
/// stroke set the owner builder's `border_width` above zero.
pub const TEXT_FIELD_BORDER_WIDTH_DP: f32 = 0.0;

/// Line-height factor used to size `min_lines` surfaces and the default
/// caret height from a font size (Flutter sizes the caret to the line
/// height when `cursorHeight` is null, `text_field.dart:717-718`).
pub const TEXT_FIELD_LINE_HEIGHT_FACTOR: f32 = 1.2;

/// Minimum leading box of a text-field prefix, in logical pixels.
///
/// Flutter's demo prefix is a 24 dp `Icon`; reserving the same box for short
/// glyph prefixes keeps the editable text at the same x as the reference.
pub const TEXT_FIELD_PREFIX_BOX_DP: f32 = 24.0;

/// Font size of the value and placeholder text, in logical pixels (Apple HIG
/// body text).
pub const TEXT_FIELD_FONT_SIZE_DP: f32 = 17.0;

/// Corner radius of a [`crate::components::text_inputs::CupertinoSearchTextField`], in logical pixels
/// (`search_field.dart`, `_kDefaultBorderRadius`).
pub const SEARCH_FIELD_BORDER_RADIUS_DP: f32 = 9.0;

/// Nominal height of a [`crate::components::text_inputs::CupertinoSearchTextField`]
/// at the default text scale, in logical pixels.
///
/// Flutter's search field has no fixed height (C60): it is the taller of the
/// 20 dp item plus 8 dp vertical padding (36) and the 17 pt body line plus
/// 8 dp vertical padding (37), which lands on 37 at scale 1.0. The constant
/// is kept for host reference; the spawned root now sizes to its content
/// (`Val::Auto`) so larger text scales grow the field instead of clipping.
pub const SEARCH_FIELD_HEIGHT_DP: f32 = 37.0;

/// Largest scaled prefix-icon size of a search field before the icon is
/// hidden while focused, in logical pixels (`_kMaxPrefixIconSize`,
/// `search_field.dart:28`).
pub const SEARCH_FIELD_MAX_PREFIX_ICON_SIZE_DP: f32 = 30.0;

/// Horizontal padding of the search text, in logical pixels
/// (`CupertinoSearchTextField.padding` horizontal).
pub const SEARCH_FIELD_PADDING_X_DP: f32 = 5.5;

/// Vertical padding inside a search field, in logical pixels.
pub const SEARCH_FIELD_PADDING_Y_DP: f32 = 8.0;

/// Left inset of the search icon, in logical pixels
/// (`CupertinoSearchTextField.prefixInsets` left).
pub const SEARCH_FIELD_PREFIX_INSET_DP: f32 = 6.0;

/// Right inset of the clear icon, in logical pixels
/// (`CupertinoSearchTextField.suffixInsets` right).
pub const SEARCH_FIELD_SUFFIX_INSET_DP: f32 = 5.0;

/// Size of the search and clear icons of a search field, in logical pixels
/// (`CupertinoSearchTextField.itemSize`).
pub const SEARCH_FIELD_ICON_SIZE_DP: f32 = 20.0;

/// Horizontal padding around the clear button of a text field, in logical
/// pixels (`text_field.dart`, `_buildClearButton`).
pub const TEXT_FIELD_CLEAR_BUTTON_PADDING_DP: f32 = 6.0;

/// Icon size of the text field clear button, in logical pixels
/// (`text_field.dart`, `_buildClearButton`).
pub const TEXT_FIELD_CLEAR_ICON_SIZE_DP: f32 = 18.0;

/// Font size of the toolbar action labels, in logical pixels
/// (`_kToolbarButtonFontStyle`).
pub const TEXT_SELECTION_TOOLBAR_FONT_SIZE_DP: f32 = 15.0;

/// Letter spacing of the toolbar action labels (-0.15 dp).
///
/// Mirrors `_kToolbarButtonFontStyle.letterSpacing`
/// (`cupertino/text_selection_toolbar_button.dart:17-22`); the desktop
/// toolbar button carries the same value
/// (`cupertino/desktop_text_selection_toolbar_button.dart:15-19`).
pub const TEXT_SELECTION_TOOLBAR_LETTER_SPACING_DP: f32 = -0.15;

/// Horizontal padding of a toolbar action button, in logical pixels.
///
/// Flutter's `_kToolbarButtonPadding` is
/// `EdgeInsets.symmetric(vertical: 18, horizontal: 16)`
/// (`text_selection_toolbar_button.dart`).
pub const TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_X_DP: f32 = 16.0;

/// Vertical padding of a toolbar action button, in logical pixels
/// (`_kToolbarButtonPadding`; C63). The button height derives from this
/// padding plus the label line, it is not a fixed 44 dp.
pub const TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_Y_DP: f32 = 18.0;

/// Minimum distance from the selection toolbar to every viewport edge, in
/// logical pixels (`kToolbarScreenPadding`, `text_selection_toolbar.dart`).
pub const TEXT_SELECTION_TOOLBAR_SCREEN_PADDING_DP: f32 = 8.0;

/// Height of the toolbar's pointer arrow, in logical pixels
/// (`_kToolbarArrowSize` height).
pub const TEXT_SELECTION_TOOLBAR_ARROW_HEIGHT_DP: f32 = 7.0;

/// Corner radius of the text selection toolbar, in logical pixels
/// (`text_selection_toolbar.dart`, `_kToolbarBorderRadius`).
pub const TEXT_SELECTION_TOOLBAR_RADIUS_DP: f32 = 8.0;

/// Vertical gap between the selection rect and the toolbar, in logical pixels
/// (`_kToolbarContentDistance`).
pub const TEXT_SELECTION_TOOLBAR_ANCHOR_GAP_DP: f32 = 8.0;

/// Default height of one toolbar action button, in logical pixels.
///
/// Derived from Flutter's button padding (`vertical: 18`) plus the 15 pt
/// label line at [`TEXT_FIELD_LINE_HEIGHT_FACTOR`] (18 + 18 + 18 = 54);
/// the toolbar builder derives its height from its padding fields the
/// same way, so this constant is the default instance of that derivation
/// rather than an independent fixed height (C63).
pub const TEXT_SELECTION_TOOLBAR_BUTTON_HEIGHT_DP: f32 = 54.0;

/// Exact-solves a translucent theme-default colour against a
/// backdrop dynamic colour, quadrant by quadrant.
///
/// The linear blend then lands on Flutter's sRGB blend there
/// (placeholder and search-field fills/texts over their surfaces).
#[must_use]
pub fn solved_exact_on_backdrop(
    color: &CupertinoDynamicColor,
    backdrop: &CupertinoDynamicColor,
) -> CupertinoDynamicColor {
    color.solved_against_backdrop(backdrop, |fg, bg, _brightness| {
        if fg.alpha() >= 1.0 {
            fg
        } else {
            bevy_ui_foundation::srgb_exact_color(fg, bg, fg.alpha())
        }
    })
}

/// Alpha-matched solve for an explicit host colour.
///
/// The RGB stays as authored and only the alpha is re-derived
/// against the backdrop so the blend lands on Flutter's sRGB
/// result there.
#[must_use]
pub fn solved_alpha_on_backdrop(
    color: &CupertinoDynamicColor,
    backdrop: &CupertinoDynamicColor,
) -> CupertinoDynamicColor {
    color.solved_against_backdrop(backdrop, |fg, bg, _brightness| {
        if fg.alpha() >= 1.0 {
            fg
        } else {
            fg.with_alpha(bevy_ui_foundation::srgb_matched_alpha(fg, bg, fg.alpha()))
        }
    })
}

/// Hairline border of an unfocused text field: `0x33000000` light,
/// `0x33FFFFFF` dark (`_kDefaultRoundedBorderSide`).
pub const TEXT_FIELD_BORDER_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0x00, 0x00, 0x00, 0x33),
    Color::srgba_u8(0xFF, 0xFF, 0xFF, 0x33),
);

/// Default text-field background: white in light appearance, black in dark
/// (`_kDefaultRoundedBorderDecoration`).
pub const TEXT_FIELD_BACKGROUND_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(Color::WHITE, Color::BLACK);

/// Disabled text-field background (`_kDisabledBackground`).
pub const TEXT_FIELD_DISABLED_BACKGROUND_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(
        Color::srgb_u8(0xFA, 0xFA, 0xFA),
        Color::srgb_u8(0x05, 0x05, 0x05),
    );

/// Tint of the clear (x-mark) button (`_kClearButtonColor`).
pub const CLEAR_BUTTON_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0x00, 0x00, 0x00, 0x33),
    Color::srgba_u8(0xFF, 0xFF, 0xFF, 0x33),
);

/// Toolbar background measured from an iOS 16 screenshot
/// (`_kToolbarBackgroundColor`).
pub const TEXT_SELECTION_TOOLBAR_BACKGROUND_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(
        Color::srgb_u8(0xF6, 0xF6, 0xF6),
        Color::srgb_u8(0x22, 0x22, 0x22),
    );

/// Toolbar divider colour (`_kToolbarDividerColor`).
pub const TEXT_SELECTION_TOOLBAR_DIVIDER_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(
        Color::srgb_u8(0xD6, 0xD6, 0xD6),
        Color::srgb_u8(0x42, 0x42, 0x42),
    );

/// Toolbar label colour (`_kToolbarTextColor`).
pub const TEXT_SELECTION_TOOLBAR_TEXT_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(Color::BLACK, Color::WHITE);

/// Toolbar button background while pressed
/// (`_kToolbarPressedColor`, `text_selection_toolbar_button.dart`).
pub const TEXT_SELECTION_TOOLBAR_PRESSED_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(
        Color::srgba_u8(0x00, 0x00, 0x00, 0x10),
        Color::srgba_u8(0xFF, 0xFF, 0xFF, 0x10),
    );

/// Minimum padding from every screen edge to the desktop selection
/// toolbar (`_kToolbarScreenPadding`, 8 dp,
/// `cupertino/desktop_text_selection_toolbar.dart:19`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_SCREEN_PADDING_DP: f32 = 8.0;

/// Width of the desktop (macOS-style) selection toolbar in logical
/// pixels (`_kToolbarWidth`, 222 dp,
/// `cupertino/desktop_text_selection_toolbar.dart:25`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_WIDTH_DP: f32 = 222.0;

/// Corner radius of the desktop selection toolbar in logical pixels
/// (`_kToolbarBorderRadius`, 8 dp,
/// `cupertino/desktop_text_selection_toolbar.dart:26`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_RADIUS_DP: f32 = 8.0;

/// Panel padding of the desktop selection toolbar in logical pixels
/// (`_kToolbarPadding`, `EdgeInsets.all(6.0)`,
/// `cupertino/desktop_text_selection_toolbar.dart:27`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_PADDING_DP: f32 = 6.0;

/// Backdrop blur sigma of the desktop selection toolbar in logical
/// pixels (`_kToolbarBlurSigma`, 20,
/// `cupertino/desktop_text_selection_toolbar.dart:24`), composed
/// under the saturation boost below.
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_BLUR_SIGMA: f32 = 20.0;

/// Saturation boost of the desktop selection toolbar backdrop
/// (`_kToolbarSaturationBoost`, 3,
/// `cupertino/desktop_text_selection_toolbar.dart:23`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_SATURATION_BOOST: f32 = 3.0;

/// Font size of a desktop toolbar button label in logical pixels
/// (`_kToolbarButtonFontStyle`, 14 pt,
/// `cupertino/desktop_text_selection_toolbar_button.dart:15-19`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_FONT_SIZE_DP: f32 = 14.0;

/// Horizontal padding of a desktop toolbar button in logical pixels
/// (`_kToolbarButtonPadding` left/right 8 dp,
/// `cupertino/desktop_text_selection_toolbar_button.dart:22`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_X_DP: f32 = 8.0;

/// Top padding of a desktop toolbar button in logical pixels
/// (`_kToolbarButtonPadding` top 2 dp,
/// `cupertino/desktop_text_selection_toolbar_button.dart:22`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_TOP_DP: f32 = 2.0;

/// Bottom padding of a desktop toolbar button in logical pixels
/// (`_kToolbarButtonPadding` bottom 5 dp,
/// `cupertino/desktop_text_selection_toolbar_button.dart:22`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_BOTTOM_DP: f32 = 5.0;

/// Corner radius of a desktop toolbar button in logical pixels
/// (`BorderRadius.all(Radius.circular(4.0))`,
/// `cupertino/desktop_text_selection_toolbar_button.dart:93-96`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_RADIUS_DP: f32 = 4.0;

/// Opacity of a desktop toolbar button while pressed
/// (`pressedOpacity: 0.7`,
/// `cupertino/desktop_text_selection_toolbar_button.dart:99`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PRESSED_OPACITY: f32 = 0.7;

/// Desktop toolbar background (`_kToolbarBackgroundColor`,
/// `0xB2FFFFFF` light / `0xB2303030` dark,
/// `cupertino/desktop_text_selection_toolbar.dart:43-46`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_BACKGROUND_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(
        Color::srgba_u8(0xFF, 0xFF, 0xFF, 0xB2),
        Color::srgba_u8(0x30, 0x30, 0x30, 0xB2),
    );

/// Desktop toolbar border colour (`_kToolbarBorderColor`,
/// `0xFFB8B8B8` light / `0xFF5B5B5B` dark,
/// `cupertino/desktop_text_selection_toolbar.dart:39-42`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_BORDER_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(
        Color::srgb_u8(0xB8, 0xB8, 0xB8),
        Color::srgb_u8(0x5B, 0x5B, 0x5B),
    );

/// Desktop toolbar shadow colour (`_kToolbarShadow`, alpha 60 black,
/// `cupertino/desktop_text_selection_toolbar.dart:28-37`).
pub const TEXT_SELECTION_DESKTOP_TOOLBAR_SHADOW_COLOR: Color = Color::srgba_u8(0, 0, 0, 60);

/// Alpha of the painted text-selection highlight while the field is
/// focused: the selected span's *background* is the theme's primary
/// colour at this alpha, behind the span's unchanged label text.
///
/// Flutter resolves `selectionColor` as `primaryColor.withOpacity(0.2)`
/// and passes it to the editable text only while focused
/// (`text_field.dart:1550-1555,1597`, C57); the renderer paints it as
/// the background rect behind the selected glyphs. The Cupertino
/// visual sync therefore stamps the colour on the selected span's
/// `TextBackgroundColor` (CUP-19) instead of tinting its foreground:
/// selected text stays full-strength label colour over the highlight,
/// and an unfocused field paints no highlight at all.
pub const TEXT_SELECTION_HIGHLIGHT_ALPHA: f32 = 0.2;

/// Width of the Cupertino text magnifier loupe in logical pixels
/// (`kDefaultSize`, `cupertino/magnifier.dart:310`).
pub const TEXT_MAGNIFIER_WIDTH_DP: f32 = 80.0;

/// Height of the Cupertino text magnifier loupe in logical pixels
/// (`kDefaultSize`, `cupertino/magnifier.dart:310`).
pub const TEXT_MAGNIFIER_HEIGHT_DP: f32 = 47.5;

/// Horizontal elliptical corner radius of the magnifier loupe.
///
/// `Radius.elliptical(60, 50)` (`cupertino/magnifier.dart:249`):
/// wider than half the 80 dp width, so the loupe shape is the full
/// ellipse the radius pair describes.
pub const TEXT_MAGNIFIER_ELLIPSE_RADIUS_X_DP: f32 = 60.0;

/// Vertical elliptical corner radius of the magnifier loupe in
/// logical pixels (`Radius.elliptical(60, 50)`,
/// `cupertino/magnifier.dart:249`).
pub const TEXT_MAGNIFIER_ELLIPSE_RADIUS_Y_DP: f32 = 50.0;

/// Vertical drag resistance of the text magnifier.
///
/// Flutter `dragResistance`, default `10.0`
/// (`cupertino/magnifier.dart:44`): a gesture `k` below the caret
/// line centre moves the lens only `k / dragResistance` down
/// (`magnifier.dart:165-170`).
pub const TEXT_MAGNIFIER_DRAG_RESISTANCE: f32 = 10.0;

/// Hide-below distance of the magnifier, in logical pixels.
///
/// Flutter `hideBelowThreshold`, default `48.0`
/// (`cupertino/magnifier.dart:45,149-156`): while the gesture is
/// more than this far below the caret line centre, the loupe
/// fades out.
pub const TEXT_MAGNIFIER_HIDE_BELOW_THRESHOLD_DP: f32 = 48.0;

/// Horizontal screen-edge padding of the magnifier, in logical px.
///
/// Flutter `horizontalScreenEdgePadding`, default `10.0`
/// (`cupertino/magnifier.dart:46`): no part of the loupe exists past
/// this inset from either screen edge (`magnifier.dart:181-195`).
pub const TEXT_MAGNIFIER_HORIZONTAL_EDGE_PADDING_DP: f32 = 10.0;

/// Magnifier focal-point offset, in logical pixels.
///
/// Flutter `kMagnifierAboveFocalPoint = -26`
/// (`cupertino/magnifier.dart:304`): negative, so the focal point
/// sits below the loupe centre and the lens floats above the
/// finger.
pub const TEXT_MAGNIFIER_ABOVE_FOCAL_POINT_DP: f32 = -26.0;

/// Border width of the magnifier loupe in logical pixels (Flutter
/// `borderSide` width `2.0`, `cupertino/magnifier.dart:260`; the
/// text-field wiring paints it in the theme primary colour,
/// `magnifier.dart:215`).
pub const TEXT_MAGNIFIER_BORDER_WIDTH_DP: f32 = 2.0;

/// Magnifier drag-follow animation duration, in seconds.
///
/// `_kDragAnimationDuration`, 45 ms
/// (`cupertino/magnifier.dart:82,207-211`): the loupe glides to
/// each new drag position over this window with the `easeOut`
/// animation curve (`magnifier.dart:42`).
pub const TEXT_MAGNIFIER_DRAG_ANIMATION_SECS: f32 = 0.045;

/// Magnifier show/hide animation duration, in seconds.
///
/// `_kInOutAnimationDuration`, 150 ms
/// (`cupertino/magnifier.dart:317`): a translation plus fade
/// driven by the `easeOut` curve (`magnifier.dart:50-51,110-114`).
pub const TEXT_MAGNIFIER_IN_OUT_ANIMATION_SECS: f32 = 0.150;

/// Radius of a Cupertino selection handle's ball, in logical pixels.
///
/// `_kSelectionHandleRadius = 6` (`cupertino/text_selection.dart:19`);
/// extracted from the iOS 12 design resources.
pub const TEXT_SELECTION_HANDLE_RADIUS_DP: f32 = 6.0;

/// Overlap of a selection handle's stem with its ball, in logical pixels.
///
/// `_kSelectionHandleOverlap = 1.5` (`cupertino/text_selection.dart:17`):
/// the stem starts this far above the ball's bottom edge so the two
/// shapes merge into one teardrop instead of leaving a seam.
pub const TEXT_SELECTION_HANDLE_OVERLAP_DP: f32 = 1.5;

/// Half the stem width of a selection handle, in logical pixels.
///
/// `halfStrokeWidth = 1.0` in `_CupertinoTextSelectionHandlePainter.paint`
/// (`cupertino/text_selection.dart:33`): the stem is a 2 dp rect
/// centred under the ball.
pub const TEXT_SELECTION_HANDLE_HALF_STROKE_DP: f32 = 1.0;

/// Duration of one iOS caret blink cycle in seconds (`_DiscreteKeyFrameSimulation.iOSBlinkingCaret`, 1 s).
pub const CARET_BLINK_CYCLE_SECS: f32 = 1.0;

/// Width of the text caret in logical pixels (Flutter's default cursor width).
pub const CARET_WIDTH_DP: f32 = 2.0;

/// Nominal caret height in logical pixels (17 pt body line at
/// [`TEXT_FIELD_LINE_HEIGHT_FACTOR`], rounded).
///
/// Flutter's `cursorHeight` defaults to null = the line height
/// (`text_field.dart:717-718`); the caret paint derives the height from
/// the value text's laid-out line height when available and only falls
/// back to this nominal value before the first layout (C58). Kept for
/// hosts that read the default off the constant.
pub const CARET_HEIGHT_DP: f32 = 20.0;

/// Extra height of the iOS caret prototype over the preferred line
/// height, in logical pixels (`_computeCaretPrototype` adds 2 on
/// iOS/macOS, `rendering/editable.dart:2318`).
pub const CARET_HEIGHT_BONUS_DP: f32 = 2.0;

/// Fade/size transition of the text selection toolbar in seconds
/// (`_kToolbarTransitionDuration`, 125 ms).
pub const TEXT_SELECTION_TOOLBAR_TRANSITION_SECS: f32 = 0.125;

/// Scale the selection toolbar shows at: `1.0`.
///
/// Flutter's toolbar entry is a fade plus `AnimatedSize`
/// (`text_selection_toolbar.dart`), with no scale animation; the former
/// invented 0.8 grow-in is removed (C63). The constant stays for hosts
/// that read the entry scale off the toolbar state.
pub const TEXT_SELECTION_TOOLBAR_ENTRY_SCALE: f32 = 1.0;

/// Hairline width in logical pixels for a node whose
/// `inverse_scale_factor` (1 / UI scale) is `inverse_scale_factor`.
///
/// Mirrors Flutter's `1.0 / devicePixelRatio` divider width
/// (`text_selection_toolbar.dart`, the C50 method): at a UI scale of 2 the
/// hairline is 0.5 logical px, clamped to the `[0.5, 1.0]` window so a
/// degenerate factor never erases or thickens the line. A non-finite or
/// non-positive factor falls back to the 1.0 logical px line.
#[must_use]
pub fn hairline_width_dp(inverse_scale_factor: f32) -> f32 {
    if inverse_scale_factor.is_finite() && inverse_scale_factor > 0.0 {
        inverse_scale_factor.clamp(0.5, 1.0)
    } else {
        1.0
    }
}

/// iOS caret opacity at `phase_secs` within the 1 s blink cycle.
///
/// From Flutter's exact `_KeyFrame.iOSBlinkingCaretKeyFrames` (`UIKit`
/// values): opaque for half the cycle, fading out 0.5-0.65, hidden
/// 0.65-0.85, fading back in 0.85-1.0, linearly interpolated between
/// keyframes.
#[must_use]
pub fn ios_caret_opacity_at(phase_secs: f32) -> f32 {
    const KEYFRAMES: [(f32, f32); 11] = [
        (0.0, 1.0),
        (0.5, 1.0),
        (0.5375, 0.75),
        (0.575, 0.5),
        (0.6125, 0.25),
        (0.65, 0.0),
        (0.85, 0.0),
        (0.8875, 0.25),
        (0.925, 0.5),
        (0.9625, 0.75),
        (1.0, 1.0),
    ];
    if !phase_secs.is_finite() {
        return 1.0;
    }
    let t = phase_secs.rem_euclid(CARET_BLINK_CYCLE_SECS);
    for window in KEYFRAMES.windows(2) {
        let (t0, v0) = window[0];
        let (t1, v1) = window[1];
        if t >= t0 && t <= t1 {
            if t1 <= t0 {
                return v1;
            }
            let blend = (t - t0) / (t1 - t0);
            return f32::mul_add(v1 - v0, blend, v0);
        }
    }
    1.0
}

//! Cylindrical paint projection of the wheel drum (WP-3/C26/C27).
//!
//! Flutter paints each row through
//! `MatrixUtils.createCylindricalProjectionTransform` (radius =
//! `height * diameterRatio / 2`, angle from the row's fractional position,
//! perspective `0.003`, `rendering/list_wheel_viewport.dart:866-882,926-963`).
//!
//! Bevy's `UiTransform` has rotation/scale/translation but no perspective
//! axis, so this module applies the simplified model the plan sanctions
//! (C27 UMSETZEN-VEREINFACHT): the row centre travels to `sin(angle) *
//! radius` instead of the linear `distance * extent`.
//!
//! The row scales non-uniformly (`cos(angle)` vertically, the perspective
//! `w`-divide horizontally), and the magnifier zoom applies to the centred
//! row when enabled. A true perspective matrix remains the documented
//! approximation boundary (F10).
//!
//! The off-axis origin (C26) follows Flutter's
//! `_centerOriginTransform`/`_magnifyTransform`: the projection and
//! magnifier centre sits at `width * (0.5 - offAxisFraction)`
//! (`list_wheel_viewport.dart:1021-1047`).
//!
//! `UiTransform` scales a node about its own centre, so a full-width row
//! scaled by `s` about that origin needs the translation
//! `(origin - width / 2) * (1 - s)`.

use super::{
    CupertinoTimerColumn, CupertinoWheelState, TIMER_COLUMN_WIDTH_DP, TIMER_PICKER_COLUMN_PAD_DP,
    TIMER_PICKER_LABEL_PAD_DP, estimate_picker_text_width, f32_to_i64, usize_to_f32,
};
use crate::foundations::localization::CupertinoLocalizations;
use bevy::math::Vec2;
use bevy::prelude::Color;
use bevy_ui_foundation::color_blend::srgb_matched_color;
use bevy_ui_foundation::numeric::positive_or;

/// Largest visible cylinder angle (`_maxVisibleRadian`,
/// `list_wheel_viewport.dart:563-568`): `asin(1 / diameterRatio)`,
/// clipped at `π/2` for diameter ratios below 1.
#[must_use]
pub(super) fn max_visible_radian(diameter_ratio: f32) -> f32 {
    let diameter = diameter_ratio.max(0.001);
    if diameter < 1.0 {
        core::f32::consts::FRAC_PI_2
    } else {
        (1.0 / diameter).asin()
    }
}

/// Cylinder angle of a row `distance_items` slots from the centre
/// (`angle = (fractionalY - 0.5) * 2 * maxAngle / squeeze` with
/// `fractionalY - 0.5 = distance * extent / drum_height`,
/// `list_wheel_viewport.dart:867-869`; positive distances sit below
/// the centre).
#[must_use]
pub(super) fn cylinder_angle(
    distance_items: f32,
    drum_height: f32,
    item_extent: f32,
    diameter_ratio: f32,
    squeeze: f32,
) -> f32 {
    let height = drum_height.max(1.0);
    let fraction = distance_items * item_extent / height;
    2.0 * fraction * max_visible_radian(diameter_ratio) / squeeze.max(0.001)
}

/// Centre offset in pixels of a row under the cylindrical projection
/// (`list_wheel_viewport.dart:866-889`): the child centre rides the
/// cylinder at `radius * sin(angle)` and the perspective `w`-divide
/// (`painting/matrix_utils.dart` `createCylindricalProjectionTransform`,
/// `w = 1 + perspective * radius * (1 - cos(angle))` at the centre)
/// shrinks that travel, so the screen offset is their quotient.
#[must_use]
pub(super) fn cylindrical_center_offset_px(
    distance_items: f32,
    drum_height: f32,
    item_extent: f32,
    diameter_ratio: f32,
    squeeze: f32,
    perspective: f32,
) -> f32 {
    let radius = drum_height.max(1.0) * diameter_ratio.max(0.001) / 2.0;
    let angle = cylinder_angle(
        distance_items,
        drum_height,
        item_extent,
        diameter_ratio,
        squeeze,
    );
    let w = perspective
        .max(0.0)
        .mul_add(radius * (1.0 - angle.cos()), 1.0);
    angle.sin().mul_add(radius, 0.0) / w.max(f32::EPSILON)
}

/// Non-uniform paint scales of a row at `distance_items` from the centre:
/// the `w`-divide `1 / (1 + perspective * radius * (1 - cos(angle)))`
/// horizontally — exactly `1` at the centre for every perspective
/// (Flutter pre-scales its matrix the same way,
/// `painting/matrix_utils.dart:577-580`) — and vertically the screen
/// derivative of the projected centre across the row height,
/// `cos(angle) / w - perspective * radius * sin²(angle) / w²`: the
/// perspective denominator itself grows toward the row edge nearer
/// the centre, flattening off-centre rows further than `cos` alone.
/// The configured zoom magnifies the centred row when the magnifier
/// split path is active (Flutter paints that copy uniformly scaled
/// and clipped to the centre band whenever `useMagnifier ||
/// overAndUnderCenterOpacity < 1`, `_magnifyTransform` applying the
/// magnification regardless of `useMagnifier`;
/// `list_wheel_viewport.dart:888,1021-1047` — the whole-row zoom is
/// the documented approximation boundary for builder rows and for
/// the originals the band copies replace).
#[must_use]
pub(super) fn row_scales(
    distance_items: f32,
    drum_height: f32,
    item_extent: f32,
    diameter_ratio: f32,
    squeeze: f32,
    perspective: f32,
    split_at_band: bool,
    magnification: f32,
) -> Vec2 {
    let angle = cylinder_angle(
        distance_items,
        drum_height,
        item_extent,
        diameter_ratio,
        squeeze,
    );
    let radius = drum_height.max(1.0) * diameter_ratio.max(0.001) / 2.0;
    let persp = perspective.max(0.0);
    let w = persp.mul_add(radius * (1.0 - angle.cos()), 1.0);
    let scale_x = 1.0 / w.max(f32::EPSILON);
    let sin = angle.sin();
    let scale_y = (angle.cos() / w.max(f32::EPSILON)
        - persp.mul_add(radius * sin * sin, 0.0) / (w * w).max(f32::EPSILON))
    .max(0.0);
    let mut scale = Vec2::new(scale_x, scale_y);
    if split_at_band && distance_items.abs() < 0.5 {
        scale *= magnification;
    }
    scale
}

/// Drum-edge culling of a pool row's opacity: a row paints while its
/// cylinder angle stays within the front half of the drum
/// (`|angle| <= π/2`, `list_wheel_viewport.dart` `_paintTransformedChild`)
/// and culls to opacity `0` past the limb, where Flutter stops painting
/// the backside. Rows near the limb paint squashed and are clipped by
/// the drum bounds like Flutter's viewport clip — never hidden whole
/// for merely crossing an edge.
///
/// Visible rows keep `base_opacity` verbatim (centre `1.0`, neighbours
/// [`OVER_AND_UNDER_CENTER_OPACITY`]).
#[must_use]
pub(super) fn drum_edge_opacity(
    base_opacity: f32,
    distance_items: f32,
    drum_height: f32,
    item_extent: f32,
    diameter_ratio: f32,
    squeeze: f32,
) -> f32 {
    if base_opacity <= 0.0 {
        return base_opacity;
    }
    let angle = cylinder_angle(
        distance_items,
        drum_height,
        item_extent,
        diameter_ratio,
        squeeze,
    );
    if angle.abs() <= core::f32::consts::FRAC_PI_2 {
        base_opacity
    } else {
        0.0
    }
}

/// Painted colour of a wheel row at `opacity` over the picker
/// backdrop: Flutter dims off-centre rows with an sRGB opacity layer
/// (`list_wheel_viewport.dart` `pushOpacity`, alpha
/// [`OVER_AND_UNDER_CENTER_OPACITY`]), while Bevy blends glyph
/// coverage in linear space, where the same alpha over a light
/// backdrop barely darkens. The alpha is re-solved against the
/// backdrop (`bevy_ui_foundation::color_blend`) so the linear blend
/// lands on Flutter's sRGB blend; the row's own alpha (host colours)
/// folds into the nominal alpha. Opaque rows paint `base` verbatim.
#[must_use]
pub(super) fn dimmed_row_color(base: Color, backdrop: Color, opacity: f32) -> Color {
    if opacity >= 1.0 {
        return base;
    }
    let nominal = opacity.clamp(0.0, 1.0) * base.to_srgba().alpha;
    srgb_matched_color(base, backdrop, nominal)
}

/// Painted fill of the default selection overlay: Flutter paints
/// the translucent `tertiarySystemFill` over the scaffold in sRGB
/// space, while Bevy blends the translucent colour in linear space
/// (nearly invisible over a light scaffold). The bar also lies
/// over the centred row's label ink, so the fill is solved against
/// BOTH backdrops (scaffold and ink colour) with one shared alpha
/// (`srgb_matched_color_two_backdrops`): within a couple of byte
/// levels at each end instead of byte-exact on the scaffold with
/// blue-tinted glyph cores under the bar.
#[must_use]
pub(super) fn overlay_fill_color(resolved: Color, backdrop: Color, ink: Color) -> Color {
    bevy_ui_foundation::color_blend::srgb_matched_color_two_backdrops(
        resolved,
        backdrop,
        ink,
        resolved.to_srgba().alpha,
    )
}

/// Centre offset (logical px from the drum centre) of a row inside
/// the magnifier band: Flutter paints the band portion through
/// `_magnifyTransform` (`list_wheel_viewport.dart:1021-1047`), which
/// scales the WHOLE untransformed layout about the drum centre —
/// so the row's linear distance from the centre is multiplied by
/// the magnification, not just its glyphs.
#[must_use]
pub(super) fn magnified_center_offset_px(
    distance_items: f32,
    item_extent: f32,
    magnification: f32,
) -> f32 {
    distance_items * item_extent * magnification
}

/// Where a row falls relative to the magnifier band, judged exactly
/// like Flutter's `_paintChildWithMagnifier`
/// (`list_wheel_viewport.dart:917-983`): on the row's untransformed
/// (linear) top `t`, a row is in the centre when
/// `t >= band_top - extent * magnification && t <= band_bottom`
/// (inclusive bounds, magnified extent), and its cylindrical part
/// clips to the top half when `t <= band_top`, else the bottom half.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BandRowKind {
    /// Not in the centre: the original paints whole, cylindrically.
    Outside,
    /// In the centre with its top at or above the band's top edge:
    /// magnified copy inside the band, cylindrical copy clipped
    /// above the band.
    InCenterTop,
    /// In the centre with its top below the band's top edge:
    /// magnified copy inside the band, cylindrical copy clipped
    /// below the band.
    InCenterBottom,
}

/// Classifies the row at signed `distance_items` from the centre
/// against the magnifier band of a `drum_height` drum, mirroring
/// Flutter's inequalities above.
#[must_use]
pub(super) fn band_row_kind(
    distance_items: f32,
    drum_height: f32,
    item_extent: f32,
    magnification: f32,
) -> BandRowKind {
    let centre = drum_height / 2.0;
    let magnified_extent = item_extent * magnification.max(0.0);
    let band_top = centre - magnified_extent / 2.0;
    let band_bottom = centre + magnified_extent / 2.0;
    let top = distance_items.mul_add(item_extent, centre) - item_extent / 2.0;
    let in_center = top >= band_top - magnified_extent && top <= band_bottom;
    if !in_center {
        BandRowKind::Outside
    } else if top <= band_top {
        BandRowKind::InCenterTop
    } else {
        BandRowKind::InCenterBottom
    }
}

/// Whether an inCenter row's cylindrical part is visible outside
/// the band (so it needs an outside copy): the top clip shows the
/// span above `band_top` (visible iff the row top is above it —
/// a row starting exactly at the edge, like the centred row at
/// magnification 1, has no visible outside part), the bottom clip
/// the span below `band_bottom`.
#[must_use]
pub(super) fn band_row_needs_outside_copy(
    kind: BandRowKind,
    distance_items: f32,
    drum_height: f32,
    item_extent: f32,
    magnification: f32,
) -> bool {
    let centre = drum_height / 2.0;
    let half_band = item_extent * magnification.max(0.0) / 2.0;
    let top = distance_items.mul_add(item_extent, centre) - item_extent / 2.0;
    match kind {
        BandRowKind::InCenterTop => top < centre - half_band,
        BandRowKind::InCenterBottom => top + item_extent > centre + half_band,
        BandRowKind::Outside => false,
    }
}

/// One pool row's data for its magnifier-band copy (and, for centre
/// rows at an edge, its clipped cylindrical outside copy):
/// collected by the paint sync whenever the split path is active
/// (also at rest, where Flutter clips neighbours identically) and
/// applied to the pre-spawned copy slots. Text rows only — builder
/// subtrees cannot be copied and keep whole-row painting.
#[derive(Debug, Clone)]
pub(super) struct BandCopyData {
    /// Painted label (the row's current text).
    pub label: String,
    /// Base colour binding before opacity (validity already applied).
    pub base: super::CupertinoDynamicColor,
    /// Row font to mirror onto the copy.
    pub font: bevy::text::TextFont,
    /// Row letter spacing to mirror (`None` leaves the copy's own).
    pub letter_spacing: Option<bevy::text::LetterSpacing>,
    /// Row text justification to mirror (date columns justify
    /// per-column; the copy spawns centred).
    pub justify: bevy::text::Justify,
    /// Signed slot distance from the centre, in items.
    pub distance: f32,
    /// Timer content shift of the source row (0 for other wheels).
    pub content_shift: f32,
    /// Off-axis factor of the source row's column/projection.
    pub off_axis_factor: f32,
    /// Row-node padding (alignment + vertical centring) to mirror.
    pub padding: bevy::ui::UiRect,
    /// Cylindrical paint scale of the source row (outside copies).
    pub scale_xy: Vec2,
    /// Cylindrical `UiTransform` X translation of the source row.
    pub translation_x: f32,
    /// Cylindrical screen-space top of the source row (drum coords).
    pub screen_top_cyl: f32,
}

/// Horizontal placement of one date column's row text inside its
/// column slot (Flutter's per-item `Align` + `Padding` wrappers,
/// `date_picker.dart` column builders), already mirrored for RTL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DateColumnTextAlignment {
    /// Justify right with a 12 dp pad on the right (middle columns of
    /// every mode, non-last columns of date-and-time/time).
    RightPad,
    /// Justify left with a 12 dp pad on the left (the last column of
    /// date-and-time/time: the AM/PM column).
    LeftPad,
    /// Justify left inside a `content + 12` box pinned to the slot's
    /// end side (the first column of date/month-year: the month
    /// column in `mdy`): pad on the start side absorbs the slack.
    FirstBox,
    /// Justify right inside a `content + 12` box pinned to the slot's
    /// start side (the last column of date/month-year): pad on the
    /// end side absorbs the slack.
    LastBox,
}

impl DateColumnTextAlignment {
    /// Text justification inside the row box.
    #[must_use]
    pub(super) const fn justify(self) -> bevy::text::Justify {
        match self {
            Self::RightPad | Self::LastBox => bevy::text::Justify::Right,
            Self::LeftPad | Self::FirstBox => bevy::text::Justify::Left,
        }
    }

    /// `(left, right)` row padding in logical pixels for a column
    /// `width_px` wide whose measured content is `content_width_px`.
    #[must_use]
    pub(super) fn padding_px(self, width_px: f32, content_width_px: f32) -> (f32, f32) {
        let pad = super::DATE_PICKER_COLUMN_PAD_DP;
        match self {
            Self::RightPad => (0.0, pad),
            Self::LeftPad => (pad, 0.0),
            Self::FirstBox => ((width_px - (content_width_px + pad)).max(0.0), 0.0),
            Self::LastBox => (0.0, (width_px - (content_width_px + pad)).max(0.0)),
        }
    }

    /// The same placement mirrored for an RTL picker (Flutter swaps
    /// its `alignCenterLeft`/`alignCenterRight` and flips paddings).
    #[must_use]
    pub(super) const fn mirrored(self) -> Self {
        match self {
            Self::RightPad => Self::LeftPad,
            Self::LeftPad => Self::RightPad,
            Self::FirstBox => Self::LastBox,
            Self::LastBox => Self::FirstBox,
        }
    }
}

/// Text alignment of the date column at `position` of `column_count`
/// (LTR logical; mirror with [`DateColumnTextAlignment::mirrored`]
/// for RTL). Date-and-time/time right-align every column but the
/// last (`alignCenterLeft`); date/month-year left-align the first
/// column's box, right-align the last column's box (both
/// `content + 12` wide), and right-align middle columns at the
/// slot's 12 dp pad (`date_picker.dart` builders).
#[must_use]
pub(super) const fn date_column_text_alignment(
    mode: super::CupertinoDatePickerMode,
    position: usize,
    column_count: usize,
) -> DateColumnTextAlignment {
    use super::CupertinoDatePickerMode;
    let last = column_count == 0 || position + 1 == column_count;
    match mode {
        CupertinoDatePickerMode::DateAndTime | CupertinoDatePickerMode::Time => {
            if last {
                DateColumnTextAlignment::LeftPad
            } else {
                DateColumnTextAlignment::RightPad
            }
        }
        CupertinoDatePickerMode::Date | CupertinoDatePickerMode::MonthYear => {
            if position == 0 {
                DateColumnTextAlignment::FirstBox
            } else if last {
                DateColumnTextAlignment::LastBox
            } else {
                DateColumnTextAlignment::RightPad
            }
        }
    }
}

/// Laid-out single-line height of a row's text in logical pixels
/// (the text block's physical height over its visual lines, scaled
/// by the node's inverse scale factor), or `None` before the first
/// text layout. Flutter centres date/timer items in their extent
/// with an `Align` (`date_picker.dart` item builders), while Bevy
/// lays a text node's line box at the top of its fixed-height box —
/// the paint sync pads the row top by half the slack so the line
/// box lands centred like Flutter's.
#[must_use]
pub(super) fn row_line_height_px(
    layout: &bevy::text::TextLayoutInfo,
    inverse_scale_factor: f32,
) -> Option<f32> {
    if layout.size.y <= 0.0 || layout.glyphs.is_empty() {
        return None;
    }
    let max_line = layout.glyphs.iter().map(|glyph| glyph.line_index).max()?;
    let lines = usize_to_f32(usize::try_from(max_line).unwrap_or(usize::MAX)).max(1.0);
    let inverse = positive_or(inverse_scale_factor, 1.0);
    let height = layout.size.y / lines * inverse;
    height.is_finite().then_some(height)
}

/// Advance-width estimate including letter tracking:
/// [`estimate_picker_text_width`] plus `letter_spacing` per
/// character (Flutter's `TextPainter` intrinsic widths include the
/// style's tracking; the bare estimate does not).
#[must_use]
pub(super) fn estimated_picker_width_px(text: &str, font_size_px: f32, letter_spacing: f32) -> f32 {
    letter_spacing.mul_add(
        usize_to_f32(text.chars().count()),
        estimate_picker_text_width(text, font_size_px),
    )
}

/// Widest painted number of a timer column at `font_size_px` (the
/// magnified picker size): the two-digit rows dominate, and the
/// unit label clears the widest of them (audit P03-2). A wheel
/// without materialized labels (lazy/hand-built) falls back to the
/// two-digit `"00"` measure. The widest laid-out row measured so
/// far (`measured_ratio` × font size, recorded by the paint sync)
/// competes with the estimate — Flutter measures the widest number
/// with `TextPainter`, pooled rows converge on the same value.
#[must_use]
pub(super) fn timer_number_width_px(
    state: &CupertinoWheelState,
    font_size_px: f32,
    measured_ratio: f32,
    letter_spacing: f32,
) -> f32 {
    let estimated = if state.labels().is_empty() {
        estimated_picker_width_px("00", font_size_px, letter_spacing)
    } else {
        state
            .labels()
            .iter()
            .map(|label| estimated_picker_width_px(label, font_size_px, letter_spacing))
            .fold(0.0_f32, f32::max)
    };
    estimated.max(measured_ratio * font_size_px)
}

/// Minimum horizontal padding of a timer column's outer edge
/// (`_kTimerPickerMinHorizontalPadding`, `date_picker.dart:45`).
const TIMER_PICKER_MIN_HORIZONTAL_PAD_DP: f32 = 30.0;

/// Effective column width for the timer group layout: the measured
/// width, or the intrinsic column width before layout.
const fn timer_column_reference_width(column_width_px: f32) -> f32 {
    positive_or(column_width_px, TIMER_COLUMN_WIDTH_DP)
}

/// Horizontal layout of a timer column in column-local dp: the
/// number and its unit label form one group, placed as in Flutter
/// (`date_picker.dart:2771-2920`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct TimerColumnLayout {
    /// Shift of the widest number from the centre of the column.
    pub number_shift_px: f32,
    /// Width of the widest number.
    pub number_width_px: f32,
    /// Left edge of the unit label in percent of the column width.
    pub label_left_percent: f32,
    /// Off-axis fraction of the wheel (`_calculateOffAxisFraction`,
    /// `date_picker.dart:2732-2740`).
    pub off_axis_factor: f32,
}

impl TimerColumnLayout {
    /// Layout of column `position` of `column_count` equally wide columns.
    ///
    /// In `hms` the hour group starts `30` dp from the start edge, the
    /// minute group is centred and the second group ends `30` dp before the
    /// end edge. With two columns the groups sit at the outer half padding,
    /// but at least `30` dp from the edge.
    #[must_use]
    pub(super) fn new(
        column_width_px: f32,
        number_width_px: f32,
        label_width_px: f32,
        position: usize,
        column_count: usize,
    ) -> Self {
        let width = timer_column_reference_width(column_width_px);
        let number = positive_or(number_width_px, 0.0);
        let label_offset = number + TIMER_PICKER_LABEL_PAD_DP;
        let content = label_offset + positive_or(label_width_px, 0.0);
        let outer_pad =
            (width - content - TIMER_PICKER_COLUMN_PAD_DP).max(TIMER_PICKER_MIN_HORIZONTAL_PAD_DP);
        let start = match (column_count, position) {
            (3, 0) => TIMER_PICKER_MIN_HORIZONTAL_PAD_DP,
            (3, 2) => (width - content - TIMER_PICKER_MIN_HORIZONTAL_PAD_DP).max(0.0),
            (2, 0) => outer_pad,
            (2, 1) => width - outer_pad - content,
            _ => (width - content) / 2.0,
        };
        let centre = start + number / 2.0;
        let total_width = width * usize_to_f32(column_count.max(1));
        Self {
            number_shift_px: centre - width / 2.0,
            number_width_px: number,
            label_left_percent: 100.0 * (start + label_offset) / width,
            off_axis_factor: width.mul_add(usize_to_f32(position), centre) / total_width
                - centre / width,
        }
    }

    /// Shift of the row painting `number` from the centre of the column.
    /// Numbers end at the same edge, next to the unit label
    /// (`_buildPickerNumberLabel`, `date_picker.dart:2499-2516`).
    #[must_use]
    pub(super) fn row_shift_px(&self, number: &str, font_size_px: f32, letter_spacing: f32) -> f32 {
        let missing =
            self.number_width_px - estimated_picker_width_px(number, font_size_px, letter_spacing);
        self.number_shift_px + missing.max(0.0) / 2.0
    }
}

/// Widest timer unit word of `column` in `localizations`, measured at the
/// magnified picker size.
///
/// Flutter measures the label widths with the magnified text style even
/// though the word paints at 17 pt (`date_picker.dart:2402,2431-2439`), so
/// the group padding keeps that slack. The hour column considers both its
/// singular and plural words. The widest laid-out unit word measured
/// so far (`measured_ratio` × font size, recorded by the paint sync
/// from the unit label node at its 17 pt paint size) competes with
/// the estimate.
#[must_use]
pub(super) fn timer_label_width_px(
    localizations: &CupertinoLocalizations,
    column: CupertinoTimerColumn,
    font_size_px: f32,
    measured_ratio: f32,
    letter_spacing: f32,
) -> f32 {
    let estimated = match column {
        CupertinoTimerColumn::Hour => estimated_picker_width_px(
            &localizations.timer_hour_label_singular,
            font_size_px,
            letter_spacing,
        )
        .max(estimated_picker_width_px(
            &localizations.timer_hour_label_plural,
            font_size_px,
            letter_spacing,
        )),
        CupertinoTimerColumn::Minute => estimated_picker_width_px(
            &localizations.timer_minute_label,
            font_size_px,
            letter_spacing,
        ),
        CupertinoTimerColumn::Second => estimated_picker_width_px(
            &localizations.timer_second_label,
            font_size_px,
            letter_spacing,
        ),
    };
    estimated.max(measured_ratio * font_size_px)
}

/// `UiTransform` X translation of a full-width row whose content sits
/// `content_shift_px` from the row centre and is scaled about the
/// projection origin (see module docs). Both positions are relative to
/// the row centre, the pivot of `UiTransform`.
#[must_use]
pub(super) const fn row_translation_x(
    width_px: f32,
    off_axis_factor: f32,
    scale_x: f32,
    content_shift_px: f32,
) -> f32 {
    let origin = -off_axis_factor * width_px;
    (origin - content_shift_px).mul_add(1.0 - scale_x, content_shift_px)
}

impl CupertinoWheelState {
    /// Target domain index for a pointer tap at viewport-local `local_y`.
    ///
    /// Inverts the cylindrical projection (`item_center_y`) when layout is
    /// available: solve the projected centre travel
    /// `radius * sin(angle) / (1 + perspective * radius * (1 - cos(angle)))`
    /// for the row distance `d` (Newton steps from the sine-only
    /// estimate), then round the fractional position `offset + d` to
    /// the nearest row. Use [`Self::linear_tap_index_for_local_y`] only for
    /// the layout-free headless fallback.
    #[must_use]
    pub fn tap_index_for_local_y(&self, local_y: f32) -> i64 {
        let height = self.drum_height();
        let extent = self.item_extent;
        let radius = (height.max(1.0) * self.diameter_ratio().max(0.001)) / 2.0;
        let travel = local_y - height / 2.0;
        let scaled = (travel / radius.max(f32::EPSILON)).clamp(-1.0, 1.0);
        let mut angle = scaled.asin();
        let persp = self.perspective().max(0.0);
        for _ in 0..4 {
            let w = persp.mul_add(radius * (1.0 - angle.cos()), 1.0);
            let value = angle.sin().mul_add(radius, 0.0) / w.max(f32::EPSILON);
            let derivative = radius.mul_add(angle.cos() / w.max(f32::EPSILON), 0.0)
                - persp.mul_add(radius * radius * angle.sin() * angle.sin(), 0.0)
                    / (w * w).max(f32::EPSILON);
            if derivative.abs() <= f32::EPSILON {
                break;
            }
            angle += (travel - value) / derivative;
        }
        let max_radian = max_visible_radian(self.diameter_ratio());
        let per_item = 2.0 * (extent / height.max(1.0)) * max_radian / self.squeeze().max(0.001);
        let distance = if per_item.abs() > f32::EPSILON {
            angle / per_item
        } else {
            travel / extent
        };
        let index = self.relative_offset_items() + distance;
        self.domain_index_for_float(index)
    }

    /// Layout-free linear tap target (the historical behaviour): treat
    /// the row list as evenly spaced rows of `item_extent`.
    #[must_use]
    pub fn linear_tap_index_for_local_y(&self, local_y: f32) -> i64 {
        let index =
            self.relative_offset_items() + (local_y - self.drum_height() / 2.0) / self.item_extent;
        self.domain_index_for_float(index)
    }

    /// Maps a pivot-relative fractional item position (which may be
    /// negative or wrapped) to the clamped/wrapped domain index.
    fn domain_index_for_float(&self, relative_index: f32) -> i64 {
        let count = self.item_count;
        if count == 0 {
            return 0;
        }
        let rounded = relative_index.round();
        if self.looping {
            let count_f32 = usize_to_f32(count);
            let wrapped = rounded.rem_euclid(count_f32);
            self.index_offset().saturating_add(f32_to_i64(wrapped))
        } else {
            let domain = self.index_offset().saturating_add(f32_to_i64(rounded));
            let max = i64::try_from(count - 1).unwrap_or(i64::MAX);
            domain.clamp(0, max)
        }
    }

    /// Screen-space centre `y` of item `index` inside the drum under
    /// the cylindrical projection, in logical pixels (linear centre
    /// plus the projected travel of `wheel_paint`).
    #[must_use]
    pub fn item_center_y(&self, index: usize) -> f32 {
        let signed = self.signed_distance_to_offset(index);
        self.drum_height() / 2.0
            + cylindrical_center_offset_px(
                signed,
                self.drum_height(),
                self.item_extent,
                self.diameter_ratio(),
                self.squeeze(),
                self.perspective(),
            )
    }

    /// Signed slot distance of `index` from the representative fractional
    /// offset (negative above the centre, positive below; looping indices
    /// take the wrapped representative nearest the offset).
    ///
    /// Computed pivot-relative (CUP-04): at a domain index millions of rows
    /// out, an `f32` domain fraction would quantize the sub-item part this
    /// distance lives on.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        reason = "the pivot-relative delta is a small row count near the pivot; far-domain queries stay exact for every representable picker domain (< 2^24 rows)"
    )]
    pub(super) fn signed_distance_to_offset(&self, index: usize) -> f32 {
        let relative = i64::try_from(index)
            .unwrap_or(i64::MAX)
            .saturating_sub(self.index_offset());
        let delta = relative as f32 - self.relative_offset_items();
        if self.looping && self.item_count > 0 {
            let count = usize_to_f32(self.item_count);
            let wrapped = delta.rem_euclid(count);
            if wrapped > count / 2.0 {
                wrapped - count
            } else {
                wrapped
            }
        } else {
            delta
        }
    }

    /// Absolute (or circular) distance from `index` to the current
    /// representative offset, in item units.
    #[must_use]
    pub(super) fn distance_to_offset(&self, index: usize) -> f32 {
        self.signed_distance_to_offset(index).abs()
    }

    /// Opacity of item `index`: `1.0` for the centred row and
    /// [`Self::over_and_under_center_opacity`] for every other row
    /// (Flutter's magnifier/dim split,
    /// `list_wheel_viewport.dart:917-983`, approximated by the
    /// historical `< 0.5` centre band).
    #[must_use]
    pub fn item_opacity(&self, index: usize) -> f32 {
        if self.item_count == 0 {
            return 0.0;
        }
        if self.distance_to_offset(index) < 0.5 {
            1.0
        } else {
            self.over_and_under_center_opacity()
        }
    }

    /// Non-uniform paint scale `(x, y)` of item `index` (see
    /// `row_scales`); `Vec2::ZERO` for an empty wheel.
    #[must_use]
    pub fn item_scale_xy(&self, index: usize) -> Vec2 {
        if self.item_count == 0 {
            return Vec2::ZERO;
        }
        row_scales(
            self.signed_distance_to_offset(index),
            self.drum_height(),
            self.item_extent,
            self.diameter_ratio(),
            self.squeeze(),
            self.perspective(),
            self.splits_at_band(),
            self.magnification(),
        )
    }

    /// Vertical paint scale of item `index` (the historical uniform
    /// scale accessor, now the Y component of [`Self::item_scale_xy`]).
    #[must_use]
    pub fn item_scale(&self, index: usize) -> f32 {
        self.item_scale_xy(index).y
    }

    /// Vertical position of the selection overlay inside the drum.
    #[must_use]
    pub fn selection_overlay_top(&self) -> f32 {
        ((self.drum_height() - self.item_extent) / 2.0).max(0.0)
    }

    /// Top offset of the item column for the current offset in the
    /// pre-scroll layout maths (kept for existing callers/tests):
    /// the centred item slot spans `drum_height / 2`; the column is
    /// shifted so the row under the selection bar is the one at the
    /// representative offset.
    #[must_use]
    pub fn column_offset_px(&self) -> f32 {
        (self.offset_items() + 0.5).mul_add(-self.item_extent, self.drum_height() / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BandRowKind, DateColumnTextAlignment, band_row_kind, band_row_needs_outside_copy,
        cylindrical_center_offset_px, date_column_text_alignment, dimmed_row_color,
        drum_edge_opacity, magnified_center_offset_px, row_scales,
    };
    use crate::components::pickers::{CupertinoDatePickerMode, OVER_AND_UNDER_CENTER_OPACITY};
    use bevy::color::Color;

    /// The magnifier band scales the row's whole distance from the
    /// centre (Flutter `_magnifyTransform`), not just its glyphs:
    /// at distance 0.3 items the band centre sits 0.3*32*1.119 px
    /// out, beyond the cylindrical travel (~9.4 px).
    #[test]
    fn magnified_offset_multiplies_the_centre_distance() {
        let offset = magnified_center_offset_px(0.3, 32.0, 1.119);
        assert!((offset - 10.7424).abs() < 0.001, "offset {offset}");
        assert_eq!(magnified_center_offset_px(0.0, 32.0, 1.119), 0.0);
        assert_eq!(magnified_center_offset_px(-0.5, 32.0, 2.0), -32.0);
    }

    #[test]
    fn band_row_kind_mirrors_flutters_in_center_inequalities() {
        // m=1.119, extent 32, drum 216: E=35.808, band
        // [90.096, 125.904], row top = 92 + 32d. Flutter
        // (`list_wheel_viewport.dart:937-949`): inCenter iff
        // top >= band_top - E (54.288) && top <= band_bottom;
        // cylindrical clip is the top half iff top <= band_top.
        assert_eq!(
            band_row_kind(0.0, 216.0, 32.0, 1.119),
            BandRowKind::InCenterBottom
        );
        assert_eq!(
            band_row_kind(0.05, 216.0, 32.0, 1.119),
            BandRowKind::InCenterBottom
        );
        assert_eq!(
            band_row_kind(0.6, 216.0, 32.0, 1.119),
            BandRowKind::InCenterBottom
        );
        assert_eq!(
            band_row_kind(-0.6, 216.0, 32.0, 1.119),
            BandRowKind::InCenterTop
        );
        // Rest neighbours count as inCenter too (point: at an exact
        // offset their cylindrical parts clip to the halves).
        assert_eq!(
            band_row_kind(-1.0, 216.0, 32.0, 1.119),
            BandRowKind::InCenterTop
        );
        assert_eq!(
            band_row_kind(1.0, 216.0, 32.0, 1.119),
            BandRowKind::InCenterBottom
        );
        assert_eq!(band_row_kind(2.0, 216.0, 32.0, 1.119), BandRowKind::Outside);
        assert_eq!(
            band_row_kind(-2.0, 216.0, 32.0, 1.119),
            BandRowKind::Outside
        );
        // Bounds are inclusive (m=1.0: band [92, 124], top = 92+32d):
        // top == band_top - E, top == band_top, top == band_bottom.
        assert_eq!(
            band_row_kind(-1.0, 216.0, 32.0, 1.0),
            BandRowKind::InCenterTop
        );
        assert_eq!(
            band_row_kind(0.0, 216.0, 32.0, 1.0),
            BandRowKind::InCenterTop
        );
        assert_eq!(
            band_row_kind(1.0, 216.0, 32.0, 1.0),
            BandRowKind::InCenterBottom
        );
        assert_eq!(
            band_row_kind(-1.03125, 216.0, 32.0, 1.0),
            BandRowKind::Outside
        );
        assert_eq!(
            band_row_kind(1.03125, 216.0, 32.0, 1.0),
            BandRowKind::Outside
        );
    }

    #[test]
    fn band_outside_copy_only_for_rows_extending_past_the_edge() {
        // m=1.0, drum 216: band [92, 124], top = 92 + 32d. The
        // centred row starts exactly at the top edge (no visible
        // part above) and ends exactly at the bottom edge.
        assert!(!band_row_needs_outside_copy(
            BandRowKind::InCenterTop,
            0.0,
            216.0,
            32.0,
            1.0
        ));
        assert!(band_row_needs_outside_copy(
            BandRowKind::InCenterTop,
            -1.0,
            216.0,
            32.0,
            1.0
        ));
        assert!(!band_row_needs_outside_copy(
            BandRowKind::InCenterBottom,
            0.0,
            216.0,
            32.0,
            1.0
        ));
        assert!(band_row_needs_outside_copy(
            BandRowKind::InCenterBottom,
            1.0,
            216.0,
            32.0,
            1.0
        ));
        assert!(!band_row_needs_outside_copy(
            BandRowKind::Outside,
            -1.0,
            216.0,
            32.0,
            1.0
        ));
    }

    /// Centre travel under the perspective `w`-divide
    /// (`r sin(θ) / (1 + p r (1 − cos θ))`, θ per item
    /// `2·(32/216)·asin(1/1.07)/1.45` for the plain picker): the
    /// sine-only travel (77.9 at distance 3) is shrunk by the divide.
    #[test]
    fn centre_offset_includes_perspective_divide() {
        for (distance, expected) in [(1.0, 27.92), (2.0, 52.55), (3.0, 71.44), (4.0, 83.43)] {
            let offset = cylindrical_center_offset_px(distance, 216.0, 32.0, 1.07, 1.45, 0.003);
            assert!(
                (offset - expected).abs() < 0.05,
                "distance {distance}: offset {offset} vs {expected}"
            );
        }
    }

    #[test]
    fn row_scales_include_perspective_flattening() {
        let (scale_x, scale_y) = (
            row_scales(3.0, 216.0, 32.0, 1.07, 1.45, 0.003, false, 1.0).x,
            row_scales(3.0, 216.0, 32.0, 1.07, 1.45, 0.003, false, 1.0).y,
        );
        assert!((scale_x - 0.9169).abs() < 0.001, "scale_x {scale_x}");
        assert!((scale_y - 0.5446).abs() < 0.001, "scale_y {scale_y}");
        // The centre row is unscaled at any perspective.
        assert_eq!(
            row_scales(0.0, 216.0, 32.0, 1.07, 1.45, 0.25, false, 1.0),
            bevy::math::Vec2::ONE
        );
    }

    /// Rows paint out to the cylinder limb (angle π/2 at distance
    /// ≈6.4 items for the default picker) and cull past it.
    #[test]
    fn edge_rows_paint_until_the_limb() {
        let visible =
            drum_edge_opacity(OVER_AND_UNDER_CENTER_OPACITY, 4.0, 216.0, 32.0, 1.07, 1.45);
        assert_eq!(visible.to_bits(), OVER_AND_UNDER_CENTER_OPACITY.to_bits());
        let culled = drum_edge_opacity(OVER_AND_UNDER_CENTER_OPACITY, 8.0, 216.0, 32.0, 1.07, 1.45);
        assert_eq!(culled, 0.0);
    }

    #[test]
    fn dimmed_colour_matches_srgb_opacity_layer() {
        let base = Color::srgb(0.1, 0.1, 0.1);
        let backdrop = Color::WHITE;
        let dimmed = dimmed_row_color(base, backdrop, OVER_AND_UNDER_CENTER_OPACITY).to_srgba();
        // The solve keeps the foreground RGB and raises the alpha so
        // Bevy's linear blend over white lands on Flutter's sRGB
        // blend (0.447 of near-black over white = 0.598 grey).
        let expected = OVER_AND_UNDER_CENTER_OPACITY.mul_add(0.1 - 1.0, 1.0);
        let blended_linear = dimmed
            .alpha
            .mul_add(base.to_linear().red, 1.0 - dimmed.alpha);
        let blended = Color::LinearRgba(bevy::color::LinearRgba::new(
            blended_linear,
            blended_linear,
            blended_linear,
            1.0,
        ))
        .to_srgba()
        .red;
        assert!(
            (blended - expected).abs() < 0.02,
            "linear blend {blended} vs sRGB blend {expected} (alpha {})",
            dimmed.alpha
        );
        assert_eq!(dimmed_row_color(base, backdrop, 1.0), base);
    }

    #[test]
    fn date_column_alignment_by_mode_and_position() {
        use CupertinoDatePickerMode::{Date, DateAndTime, MonthYear, Time};
        // Date-and-time/time: last column left-padded, others right.
        assert_eq!(
            date_column_text_alignment(DateAndTime, 0, 4),
            DateColumnTextAlignment::RightPad
        );
        assert_eq!(
            date_column_text_alignment(DateAndTime, 3, 4),
            DateColumnTextAlignment::LeftPad
        );
        assert_eq!(
            date_column_text_alignment(Time, 2, 3),
            DateColumnTextAlignment::LeftPad
        );
        // Date/month-year: first box left, middle right-pad, last box right.
        assert_eq!(
            date_column_text_alignment(Date, 0, 3),
            DateColumnTextAlignment::FirstBox
        );
        assert_eq!(
            date_column_text_alignment(Date, 1, 3),
            DateColumnTextAlignment::RightPad
        );
        assert_eq!(
            date_column_text_alignment(Date, 2, 3),
            DateColumnTextAlignment::LastBox
        );
        assert_eq!(
            date_column_text_alignment(MonthYear, 1, 2),
            DateColumnTextAlignment::LastBox
        );
        assert_eq!(
            DateColumnTextAlignment::FirstBox.padding_px(200.0, 100.0),
            (88.0, 0.0)
        );
        assert_eq!(
            DateColumnTextAlignment::RightPad.mirrored(),
            DateColumnTextAlignment::LeftPad
        );
    }
}

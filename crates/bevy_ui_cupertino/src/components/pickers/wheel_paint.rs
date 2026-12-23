//! Cylindrical paint projection of the wheel drum (WP-3/C26/C27).
//!
//! Flutter paints each row through
//! `MatrixUtils.createCylindricalProjectionTransform` (radius =
//! `height * diameterRatio / 2`, angle from the row's fractional
//! position, perspective `0.003`,
//! `rendering/list_wheel_viewport.dart:866-882,926-963`). Bevy's
//! `UiTransform` has rotation/scale/translation but no perspective
//! axis, so this module applies the simplified model the plan
//! sanctions (C27 UMSETZEN-VEREINFACHT): the row centre travels to
//! `sin(angle) * radius` instead of the linear `distance * extent`,
//! the row scales non-uniformly (`cos(angle)` vertically, the
//! perspective `w`-divide horizontally), and the magnifier zoom
//! applies to the centred row when enabled. A true perspective
//! matrix remains the documented approximation boundary (F10).
//!
//! The off-axis origin (C26) follows Flutter's
//! `_centerOriginTransform`/`_magnifyTransform`: the projection and
//! magnifier centre sits at `width * (0.5 - offAxisFraction)`
//! (`list_wheel_viewport.dart:1021-1047`). `UiTransform` scales a
//! node about its own centre, so a full-width row scaled by `s` about
//! that origin needs the translation `(origin - width / 2) * (1 - s)`.

use super::{
    CupertinoTimerColumn, CupertinoWheelState, OVER_AND_UNDER_CENTER_OPACITY,
    TIMER_COLUMN_WIDTH_DP, TIMER_PICKER_COLUMN_PAD_DP, TIMER_PICKER_LABEL_PAD_DP,
    estimate_picker_text_width, f32_to_i64, usize_to_f32, widest_picker_text_width,
};
use crate::foundations::localization::CupertinoLocalizations;
use bevy::math::Vec2;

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
/// (`angle = -(fractionalY - 0.5) * 2 * maxAngle / squeeze` with
/// `fractionalY - 0.5 = distance * extent / drum_height`,
/// `list_wheel_viewport.dart:867-869`; sign kept so positive
/// distances sit below the centre).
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

/// Centre offset in pixels of a row under the cylindrical projection:
/// `sin(angle) * radius` with `radius = drum_height * diameterRatio / 2`
/// (`list_wheel_viewport.dart:878-882`).
#[must_use]
pub(super) fn cylindrical_center_offset_px(
    distance_items: f32,
    drum_height: f32,
    item_extent: f32,
    diameter_ratio: f32,
    squeeze: f32,
) -> f32 {
    let radius = drum_height.max(1.0) * diameter_ratio.max(0.001) / 2.0;
    let angle = cylinder_angle(
        distance_items,
        drum_height,
        item_extent,
        diameter_ratio,
        squeeze,
    );
    angle.sin() * radius
}

/// Non-uniform paint scales of a row at `distance_items` from the
/// centre: `(perspective_scale, cos(angle) * perspective_scale)`,
/// magnified by the configured zoom for the centred row when the
/// magnifier is on. `perspective_scale` is the simplified `w`-divide
/// `1 / (1 + perspective * radius * (1 - cos(angle)))` — exactly `1`
/// at the centre for every perspective (Flutter pre-scales its
/// matrix the same way, `painting/matrix_utils.dart:577-580`).
#[must_use]
pub(super) fn row_scales(
    distance_items: f32,
    drum_height: f32,
    item_extent: f32,
    diameter_ratio: f32,
    squeeze: f32,
    perspective: f32,
    use_magnifier: bool,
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
    let depth = radius * (1.0 - angle.cos());
    let perspective_scale = 1.0 / perspective.max(0.0).mul_add(depth, 1.0);
    let mut scale = Vec2::new(perspective_scale, angle.cos().max(0.0) * perspective_scale);
    if use_magnifier && distance_items.abs() < 0.5 {
        scale *= magnification;
    }
    scale
}

/// Whether a pool row spanning `screen_top..screen_top + item_extent`
/// (drum-relative pixels, the unscaled row box the paint sync
/// positions) lies fully inside the drum: never sliced by either
/// drum edge and never painted wholly outside it (audit
/// P01-1/P02-1/P03-1). The 1 dp tolerance mirrors the audit
/// expectation: sub-pixel overshoot counts as inside, any real
/// crossing does not.
#[must_use]
pub(super) fn row_fully_inside_drum(screen_top: f32, item_extent: f32, drum_height: f32) -> bool {
    if !screen_top.is_finite() || !item_extent.is_finite() || !drum_height.is_finite() {
        return false;
    }
    let screen_bottom = screen_top + item_extent;
    let crosses_top = screen_top < -1.0 && screen_bottom > 1.0;
    let crosses_bottom = screen_top < drum_height - 1.0 && screen_bottom > drum_height + 1.0;
    let fully_outside = screen_bottom <= 1.0 || screen_top >= drum_height - 1.0;
    !crosses_top && !crosses_bottom && !fully_outside
}

/// Drum-edge culling of a pool row's opacity (audit
/// P01-1/P02-1/P03-1): a row whose cylindrical screen span crosses
/// or leaves the drum paints at opacity `0` instead of being sliced
/// by the drum edge — rows enter the drum whole, never half-cut.
/// The centred band (`|distance| < 0.5`, the row under the
/// selection bar) always keeps its base opacity, so a drum shorter
/// than one item extent still shows its selection. Fully-inside
/// rows keep `base_opacity` verbatim (centre `1.0`, neighbours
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
    if base_opacity <= 0.0 || distance_items.abs() < 0.5 {
        return base_opacity;
    }
    let screen_top = drum_height / 2.0
        + cylindrical_center_offset_px(
            distance_items,
            drum_height,
            item_extent,
            diameter_ratio,
            squeeze,
        )
        - item_extent / 2.0;
    if row_fully_inside_drum(screen_top, item_extent, drum_height) {
        base_opacity
    } else {
        0.0
    }
}

/// Widest painted number of a timer column at `font_size_px` (the
/// magnified picker size): the two-digit rows dominate, and the
/// unit label clears the widest of them (audit P03-2). A wheel
/// without materialized labels (lazy/hand-built) falls back to the
/// two-digit `"00"` measure.
#[must_use]
pub(super) fn timer_number_width_px(state: &CupertinoWheelState, font_size_px: f32) -> f32 {
    if state.labels().is_empty() {
        widest_picker_text_width(&["00".to_owned()], font_size_px)
    } else {
        widest_picker_text_width(state.labels(), font_size_px)
    }
}

/// Minimum horizontal padding of a timer column's outer edge
/// (`_kTimerPickerMinHorizontalPadding`, `date_picker.dart:45`).
const TIMER_PICKER_MIN_HORIZONTAL_PAD_DP: f32 = 30.0;

/// Effective column width for the timer group layout: the measured
/// width, or the intrinsic column width before layout.
fn timer_column_reference_width(column_width_px: f32) -> f32 {
    if column_width_px.is_finite() && column_width_px > 0.0 {
        column_width_px
    } else {
        TIMER_COLUMN_WIDTH_DP
    }
}

/// Sanitized measured width: invalid values read as `0.0`.
fn timer_measured_width(width_px: f32) -> f32 {
    if width_px.is_finite() && width_px > 0.0 {
        width_px
    } else {
        0.0
    }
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
    /// Layout of column `position` of `column_count` equally wide
    /// columns. In `hms` the hour group starts `30` dp from the start
    /// edge, the minute group is centred and the second group ends
    /// `30` dp before the end edge. With two columns the groups sit at
    /// the outer half padding, but at least `30` dp from the edge.
    #[must_use]
    pub(super) fn new(
        column_width_px: f32,
        number_width_px: f32,
        label_width_px: f32,
        position: usize,
        column_count: usize,
    ) -> Self {
        let width = timer_column_reference_width(column_width_px);
        let number = timer_measured_width(number_width_px);
        let label_offset = number + TIMER_PICKER_LABEL_PAD_DP;
        let content = label_offset + timer_measured_width(label_width_px);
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
    pub(super) fn row_shift_px(&self, number: &str, font_size_px: f32) -> f32 {
        let missing = self.number_width_px - estimate_picker_text_width(number, font_size_px);
        self.number_shift_px + missing.max(0.0) / 2.0
    }
}

/// Widest timer unit word of `column` in `localizations`, measured
/// at the magnified picker size — Flutter measures the label
/// widths with the magnified text style even though the word
/// paints at 17 pt (`date_picker.dart:2402,2431-2439`), so the
/// group padding keeps that slack. The hour column considers
/// both its singular and plural words.
#[must_use]
pub(super) fn timer_label_width_px(
    localizations: &CupertinoLocalizations,
    column: CupertinoTimerColumn,
    font_size_px: f32,
) -> f32 {
    match column {
        CupertinoTimerColumn::Hour => {
            estimate_picker_text_width(&localizations.timer_hour_label_singular, font_size_px).max(
                estimate_picker_text_width(&localizations.timer_hour_label_plural, font_size_px),
            )
        }
        CupertinoTimerColumn::Minute => {
            estimate_picker_text_width(&localizations.timer_minute_label, font_size_px)
        }
        CupertinoTimerColumn::Second => {
            estimate_picker_text_width(&localizations.timer_second_label, font_size_px)
        }
    }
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
    /// Target domain index for a pointer tap at viewport-local `local_y`,
    /// inverting the cylindrical projection (`item_center_y`) when layout
    /// is available: solve `sin(angle(d)) * radius = local_y - height/2`
    /// for the row distance `d`, then round the fractional position
    /// `offset + d` to the nearest row. Use [`Self::linear_tap_index_for_local_y`]
    /// only for the layout-free headless fallback.
    #[must_use]
    pub fn tap_index_for_local_y(&self, local_y: f32) -> i64 {
        let height = self.drum_height();
        let extent = self.item_extent;
        let radius = (height.max(1.0) * self.diameter_ratio().max(0.001)) / 2.0;
        let scaled = ((local_y - height / 2.0) / radius.max(f32::EPSILON)).clamp(-1.0, 1.0);
        let angle = scaled.asin();
        let max_radian = max_visible_radian(self.diameter_ratio());
        let per_item = 2.0 * (extent / height.max(1.0)) * max_radian / self.squeeze().max(0.001);
        let distance = if per_item.abs() > f32::EPSILON {
            angle / per_item
        } else {
            (local_y - height / 2.0) / extent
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
    /// plus the `sin(angle) * radius` travel of `wheel_paint`).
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
            )
    }

    /// Signed slot distance of `index` from the representative
    /// fractional offset (negative above the centre, positive
    /// below; looping indices take the wrapped representative
    /// nearest the offset). Computed pivot-relative (CUP-04): at a
    /// domain index millions of rows out, an `f32` domain fraction
    /// would quantize the sub-item part this distance lives on.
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
    /// [`OVER_AND_UNDER_CENTER_OPACITY`] for every other row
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
            OVER_AND_UNDER_CENTER_OPACITY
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
            self.use_magnifier(),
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

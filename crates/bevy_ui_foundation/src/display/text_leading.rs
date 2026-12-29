//! Proportional leading distribution for text lines (issue #345).
//!
//! Flutter splits a line's extra height between ascent and descent in
//! the ratio of the font metrics when a style sets a `height`
//! multiplier without a `leadingDistribution`
//! (`TextLeadingDistribution.proportional`, the engine default;
//! `painting/text_style.dart:180-194`): the alphabetic baseline then
//! divides the line box proportionally to ascent and descent.
//! Bevy/Parley instead halves the leading above and below the glyphs
//! (`parley-0.11.1/src/layout/line_break.rs`, both the quantized and
//! unquantized branches), so proportional text sits too high by
//! `leading * (ascent / (ascent + descent) - 1/2)` — growing with font
//! size and multiplier (Inter 17 pt at height 1.3: baseline 17.23 dp
//! half-split against 17.69 dp proportional).
//!
//! Material 3 theme styles are the exception: every style in
//! Flutter's `englishLike`/`dense`/`tall` 2021 text themes sets
//! `leadingDistribution: TextLeadingDistribution.even`
//! (`material/typography.dart:2097-2134`), which is exactly the half
//! split Parley already applies, so Material text must not move.
//! Cupertino styles that carry an explicit height (dialog title and
//! content, menu dynamic-type styles) set no distribution and stay
//! proportional.
//!
//! [`UiProportionalLeading`] marks the proportional texts. The
//! design-system style projections attach it where Flutter's style
//! is proportional (today: Cupertino styles carrying an explicit
//! line-height ratio); [`apply_proportional_leading_system`] then
//! shifts each visual line's glyphs, run geometry (bounds and
//! decoration positions), inline boxes, and Bevy's cursor/selection/
//! preedit rects by the line's proportional delta. The delta is read
//! from the shaped [`ComputedTextBlock`] line metrics, so it scales
//! with the laid-out font size (text scale, `UiScale`, and device
//! pixel ratio are already folded into those metrics by Bevy's
//! layout) and follows fallback-font runs through the line's
//! aggregated ascent/descent. No layout pass is added: the system
//! only rewrites the finished layout positions, through
//! `bypass_change_detection` (the same pattern as
//! [`align_unwrapped_text_system`](super::text_align::align_unwrapped_text_system)),
//! so at rest it neither runs nor writes.
//!
//! Caret and selection painting in the text fields reads the shaped
//! lines through [`TextLayoutMetrics::aligned_to`](super::text_layout_metrics::TextLayoutMetrics::aligned_to),
//! which now matches the painted run tops, so editable proportional
//! text moves its caret, selection, and glyph-based hit testing
//! together with the glyphs.

use bevy::ecs::change_detection::{DetectChangesMut, Mut};
use bevy::ecs::query::{Changed, Or, With};
use bevy::ecs::system::Query;
use bevy::math::Rect;
use bevy::prelude::Component;
use bevy::text::{ComputedTextBlock, EditableText, TextLayoutInfo};
use bevy::ui::widget::Text;

/// Marks a text with proportional leading distribution.
///
/// The marked style distributes its line height proportionally to
/// the font's ascent and descent — Flutter's
/// `TextLeadingDistribution.proportional`, the default when a style
/// sets a height multiplier without a distribution. Absence is the
/// even split (Flutter's `TextLeadingDistribution.even`, which every
/// Material 3 theme style selects): Bevy/Parley's native
/// half-and-half leading already matches it, so unmarked text is
/// left untouched. Design-system style projections attach this
/// marker where Flutter's resolved style is proportional; hosts
/// porting such a style attach it directly.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UiProportionalLeading;

/// The vertical shift that moves one shaped line's baseline from
/// Parley's half split to Flutter's proportional split, in layout
/// coordinates, snapped to a whole physical pixel.
///
/// `ascent`, `descent`, and `line_height` are the shaped line's
/// [`LineMetrics`](parley::layout::LineMetrics) values, which
/// already carry the text scale, `UiScale`, and device pixel
/// ratio, so one layout unit is one physical pixel at any DPR.
/// The unrounded shift is the proportional baseline offset within
/// the line box minus the baseline offset Parley's quantized
/// leading produced (`ascent.round() + floor(leading / 2)` on the
/// rounded metrics; Bevy shapes with `quantize: true`). That
/// difference is rounded to the nearest whole pixel: a fractional
/// shift lands the glyph quads between texels and the atlas
/// filtering greys and blurs the stems (measured on the Cupertino
/// dialog: dark-core title pixels 1037 against Flutter's 1640),
/// while a whole-pixel shift keeps the shaped texel alignment
/// and puts the baseline on the whole pixel nearest Flutter's.
/// Non-finite or degenerate metrics (no ascent+descent) shift by
/// zero.
#[must_use]
pub fn proportional_leading_delta(ascent: f32, descent: f32, line_height: f32) -> f32 {
    if !ascent.is_finite() || !descent.is_finite() || !line_height.is_finite() {
        return 0.0;
    }
    let metrics_height = ascent + descent;
    if metrics_height <= 0.0 {
        return 0.0;
    }
    // Flutter proportional: the baseline divides the line box in the
    // ratio ascent:descent (`text_style.dart:186-189`).
    let leading = line_height - metrics_height;
    let proportional_offset = leading.mul_add(ascent / metrics_height, ascent);
    // Parley's quantized half split, mirrored from
    // `line_break.rs` (`quantize` branch): rounded ascent/descent,
    // then `floor(leading * 0.5)` above the baseline.
    let rounded_ascent = ascent.round();
    let rounded_descent = descent.round();
    let rounded_leading = line_height - (rounded_ascent + rounded_descent);
    let half_offset = rounded_ascent + (rounded_leading * 0.5).floor();
    let delta = proportional_offset - half_offset;
    // Snap to the whole physical pixel nearest the proportional
    // baseline (layout units are physical pixels, see above).
    let snapped = delta.round();
    if snapped.is_finite() { snapped } else { 0.0 }
}

/// One shaped line's proportional shift, in layout coordinates.
struct LineShift {
    /// Unshifted `block_min_coord` (the line's top in the layout).
    top: f32,
    /// Unshifted `block_max_coord` (the line's bottom).
    bottom: f32,
    /// The proportional delta for this line.
    delta: f32,
}

impl LineShift {
    /// The shift of the line whose unshifted block contains `y`, or
    /// of the nearest line when `y` falls in a gap (descender overhang
    /// past a clamped leading, cursor rects on empty lines). `None`
    /// without any shaped line.
    fn for_y(shifts: &[Self], mut y: f32) -> Option<f32> {
        if !y.is_finite() {
            y = 0.0;
        }
        let mut best: Option<(f32, f32)> = None;
        for shift in shifts {
            let distance = if y < shift.top {
                shift.top - y
            } else if y > shift.bottom {
                y - shift.bottom
            } else {
                0.0
            };
            if best.is_none_or(|(known, _)| distance < known) {
                best = Some((distance, shift.delta));
            }
        }
        best.map(|(_, delta)| delta)
    }
}

/// Shifts proportional text lines to Flutter's proportional baseline.
///
/// Runs in `UiSystems::PostLayout` after Bevy's `text_system` and
/// `update_editable_text_layout` (which both write the finished
/// layout), and only for entities whose layout changed since the
/// last run: the writes go through `bypass_change_detection`, so the
/// shift itself never re-triggers the system and idle frames write
/// nothing. Line metrics come from the same shaped
/// [`ComputedTextBlock`] Bevy just laid out, so no extra shaping or
/// layout pass happens.
pub fn apply_proportional_leading_system(
    mut texts: Query<
        (&ComputedTextBlock, &mut TextLayoutInfo),
        (
            With<UiProportionalLeading>,
            Or<(With<Text>, With<EditableText>)>,
            Or<(
                Changed<TextLayoutInfo>,
                Changed<ComputedTextBlock>,
                Changed<UiProportionalLeading>,
            )>,
        ),
    >,
) {
    for (block, info) in &mut texts {
        let shifts: Vec<LineShift> = block
            .buffer()
            .lines()
            .map(|line| {
                let metrics = line.metrics();
                LineShift {
                    top: metrics.block_min_coord,
                    bottom: metrics.block_max_coord,
                    delta: proportional_leading_delta(
                        metrics.ascent,
                        metrics.descent,
                        metrics.line_height,
                    ),
                }
            })
            .collect();
        if shifts.iter().all(|shift| shift.delta == 0.0) {
            continue;
        }
        shift_layout(info, &shifts);
    }
}

/// Moves every y-bearing entry of `info` by its line's delta.
///
/// Glyphs carry their visual `line_index`; run bounds, inline boxes,
/// and the cursor/selection/preedit rects are matched to lines by
/// their unshifted y (decided before any entry moves, so a large
/// delta cannot drift an entry onto a neighbouring line).
fn shift_layout(mut info: Mut<TextLayoutInfo>, shifts: &[LineShift]) {
    let info = info.bypass_change_detection();
    for glyph in &mut info.glyphs {
        let index = glyph.line_index as usize;
        if let Some(shift) = shifts.get(index)
            && shift.delta != 0.0
        {
            glyph.position.y += shift.delta;
        }
    }
    for run in &mut info.run_geometry {
        if let Some(delta) = LineShift::for_y(shifts, run.bounds.min.y) {
            run.bounds.min.y += delta;
            run.bounds.max.y += delta;
            run.strikethrough_y += delta;
            run.underline_y += delta;
        }
    }
    for (_, _, rect) in &mut info.inline_boxes {
        shift_rect(rect, shifts);
    }
    if let Some((_, rect)) = &mut info.cursor {
        shift_rect(rect, shifts);
    }
    for rect in &mut info.selection_rects {
        shift_rect(rect, shifts);
    }
    for rect in &mut info.preedit_underline_rects {
        shift_rect(rect, shifts);
    }
}

/// Moves one rect by the delta of the line its top sits on.
fn shift_rect(rect: &mut Rect, shifts: &[LineShift]) {
    if let Some(delta) = LineShift::for_y(shifts, rect.min.y) {
        rect.min.y += delta;
        rect.max.y += delta;
    }
}

#[cfg(test)]
mod tests {
    use super::proportional_leading_delta;

    /// Inter at 17 pt, height 1.3 (Cupertino dialog title): the
    /// issue's numbers. Ascent/descent from the font's `hhea` table
    /// scaled to 17 pt; the proportional baseline is 17.69 dp.
    const INTER_17_ASCENT: f32 = 1984.0 / 2048.0 * 17.0;
    const INTER_17_DESCENT: f32 = 494.0 / 2048.0 * 17.0;

    #[test]
    fn inter_dialog_title_delta_snaps_to_whole_physical_pixel() {
        let line_height = 17.0 * 1.3;
        let delta = proportional_leading_delta(INTER_17_ASCENT, INTER_17_DESCENT, line_height);
        // Parley's quantized half split at 1x scale: rounded ascent
        // 16 + floor((22.1 - 20) / 2) = 17.0. The unrounded
        // correction to Flutter's baseline (17.69) is 0.69 px, which
        // snaps to one whole physical pixel at 18.0 — within half a
        // pixel of Flutter, with the glyph texels still aligned.
        // A fractional 0.69 shift was measured to grey the dialog
        // title stems, so an exact fractional landing must fail
        // here.
        let half_baseline = 17.0;
        let proportional_baseline =
            line_height * INTER_17_ASCENT / (INTER_17_ASCENT + INTER_17_DESCENT);
        assert_eq!(delta, 1.0, "delta {delta}");
        assert_eq!(delta.fract(), 0.0);
        assert!(
            (half_baseline + delta - proportional_baseline).abs() <= 0.5,
            "shifted baseline {} vs proportional {}",
            half_baseline + delta,
            proportional_baseline
        );
    }

    #[test]
    fn snapped_delta_is_whole_pixels_at_every_scale() {
        // The unrounded shift grows with scale (DPR / UiScale fold
        // into the metrics, modulo Parley's per-scale quantization
        // of the half split); the snapped shift is the nearest
        // whole pixel at each scale, staying within half a
        // physical pixel of the unrounded proportional baseline.
        // Raw shifts: 0.69 px at 1x, 1.39 px at 2x, 2.07 px at 3x,
        // 1.78 px at 4x.
        let at = |scale: f32| {
            proportional_leading_delta(
                INTER_17_ASCENT * scale,
                INTER_17_DESCENT * scale,
                17.0 * 1.3 * scale,
            )
        };
        assert_eq!(at(1.0), 1.0);
        assert_eq!(at(2.0), 1.0);
        assert_eq!(at(3.0), 2.0);
        assert_eq!(at(4.0), 2.0);
        for scale in [1.0_f32, 2.0, 3.0, 4.0] {
            assert_eq!(at(scale).fract(), 0.0, "scale {scale}");
        }

        // A line height equal to the font's own metrics height has
        // no leading to redistribute: the remaining quantization
        // remainder (0.47 px) snaps to no shift.
        let metrics_height = INTER_17_ASCENT + INTER_17_DESCENT;
        let tight = proportional_leading_delta(INTER_17_ASCENT, INTER_17_DESCENT, metrics_height);
        assert_eq!(tight, 0.0, "tight delta {tight}");

        // Negative leading (height below the metrics height) shifts
        // up by the proportional share of the shortfall, snapped:
        // raw -1.19 px at height 16.
        let short = proportional_leading_delta(INTER_17_ASCENT, INTER_17_DESCENT, 16.0);
        assert_eq!(short, -1.0, "short delta {short}");
    }

    #[test]
    fn degenerate_metrics_shift_by_zero() {
        assert_eq!(proportional_leading_delta(0.0, 0.0, 20.0), 0.0);
        assert_eq!(proportional_leading_delta(10.0, -20.0, 20.0), 0.0);
        assert_eq!(proportional_leading_delta(f32::NAN, 4.0, 20.0), 0.0);
        assert_eq!(proportional_leading_delta(16.0, 4.0, f32::INFINITY), 0.0);
        assert_eq!(proportional_leading_delta(16.0, 4.0, f32::NAN), 0.0);
    }
}

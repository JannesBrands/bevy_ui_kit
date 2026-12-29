//! Segmented-button state, builder, and label measurement.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::prelude::Color;
use bevy_ui_foundation::numeric::non_negative_or;

use crate::core::assets::Md3IconId;
use crate::foundations::theme::Md3Theme;
use crate::foundations::typography::TypeScaleToken;

use crate::components::actions::buttons::{
    MIN_ACTION_TARGET_DP, Md3TapTargetSize, ensure_action_sync_runtime,
};

use super::segmented_group_spawn::spawn_segmented_group;
use super::segmented_style::{Md3ExpandedInsets, Md3SegmentedStyle};

/// Selection mode of a [`SegmentedButton`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SegmentedButtonState {
    /// Exactly zero or one segment is selected.
    #[default]
    Single,
    /// Any number of segments may be selected.
    Multi,
}

impl Md3SegmentedButtonState {
    /// Every selection mode in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Single, Self::Multi];

    /// Returns `true` for [`Self::Multi`].
    #[must_use]
    pub const fn is_multi(self) -> bool {
        matches!(self, Self::Multi)
    }
}

/// Layout axis of a [`SegmentedButton`], mirroring Flutter's `Axis`
/// `direction` parameter (`segmented_button.dart:141-148`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SegmentedDirection {
    /// Segments are laid out left-to-right (`Axis.horizontal`).
    #[default]
    Horizontal,
    /// Segments are stacked top-to-bottom (`Axis.vertical`).
    Vertical,
}

impl Md3SegmentedDirection {
    /// Every direction in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Horizontal, Self::Vertical];

    /// Returns `true` for [`Self::Vertical`].
    #[must_use]
    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::Vertical)
    }
}

/// Total painted height of the segmented-button pill, including its 1 dp outline.
pub const SEGMENTED_BUTTON_VISUAL_HEIGHT_DP: f32 = 40.0;

/// Minimum hit target of a segmented button, in logical pixels.
pub const SEGMENTED_BUTTON_TOUCH_TARGET_DP: f32 = MIN_ACTION_TARGET_DP;

/// Minimum width of one segment, in logical pixels.
///
/// Flutter's segment style chain ends at the `TextButton` default
/// `minimumSize` of `64x40` (`segmented_button.dart:531-549` discards the
/// segmented theme minimum, `text_button.dart:554-555`), so even a
/// one-character label gets a 64 dp segment.
pub const SEGMENTED_MIN_WIDTH_DP: f32 = 64.0;

/// Edge length of a segment icon in logical pixels.
pub(super) const SEGMENTED_ICON_DP: f32 = 18.0;

/// Fallback Inter advance of a glyph outside the measured table, in em.
///
/// The crate renders material text without a font-metric service in headless
/// runs, so glyphs that are not part of the measured `labelLarge` table use
/// this deterministic average advance.
pub(super) const SEGMENTED_LABEL_ADVANCE_EM: f32 = 0.54;

/// Fallback advance of a wide (CJK/fullwidth/emoji) glyph outside the measured
/// table, in em. Wide scripts paint at roughly one full em per glyph, so the
/// narrower Latin average would under-measure the label and clip segments.
pub(super) const SEGMENTED_WIDE_LABEL_ADVANCE_EM: f32 = 1.0;

/// Returns `true` for characters rendered at full em width in
/// `labelLarge`: Hangul Jamo and syllables, CJK radicals/ideographs, kana,
/// fullwidth forms, and pictographs.
pub(super) const fn segmented_is_wide_char(ch: char) -> bool {
    let cp = ch as u32;
    matches!(cp,
        0x1100..=0x115F
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE6F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1F9FF
        | 0x20000..=0x3FFFD)
}

/// Returns the fallback advance (em) of a glyph the Inter table lacks.
///
/// Combining marks (U+0300–U+036F), variation selectors (U+FE00–U+FE0F),
/// and the zero-width joiner advance by nothing: they compose with the
/// preceding glyph instead of taking layout room.
pub(super) const fn segmented_fallback_advance_em(ch: char) -> f32 {
    let cp = ch as u32;
    if matches!(cp, 0x0300..=0x036F | 0xFE00..=0xFE0F) || cp == 0x200D {
        0.0
    } else if segmented_is_wide_char(ch) {
        SEGMENTED_WIDE_LABEL_ADVANCE_EM
    } else {
        SEGMENTED_LABEL_ADVANCE_EM
    }
}

/// M3 `labelLarge` tracking, in logical pixels.
///
/// Flutter's 2021 typography resolves `letterSpacing: 0.1` for `labelLarge`
/// (`typography.dart` › `englishLike2021`), which the intrinsic wrapper width
/// includes once per label glyph.
const SEGMENTED_LABEL_TRACKING_DP: f32 = 0.1;

/// Advance width of one Inter glyph at the 14 sp `labelLarge` size, in dp.
///
/// Flutter measures the real `TextPainter` intrinsic width, so a single
/// average advance cannot match every label: `"Month"` needs 0.61 em while
/// `"Favourite"` needs 0.50 em.
///
/// The gallery renders `assets/fonts/Inter-Variable.ttf`, so the crate mirrors
/// that font's own advances instead of guessing. Fractions are in dp at 14 px;
/// callers scale them with the theme's text scale.
#[allow(
    clippy::match_same_arms,
    reason = "accented Latin letters intentionally mirror their base-letter advance arms"
)]
pub(super) const fn inter_label_advance_dp(ch: char) -> Option<f32> {
    Some(match ch {
        ' ' => 3.94,
        'a' => 7.86,
        'b' | 'd' | 'p' | 'q' => 8.57,
        'c' => 8.00,
        'e' => 8.16,
        'f' => 5.18,
        'g' => 8.59,
        'h' | 'u' => 8.28,
        'i' | 'j' | 'l' => 3.39,
        'k' => 7.68,
        'm' => 12.26,
        'n' => 8.27,
        'o' => 8.39,
        'r' => 5.27,
        's' => 7.39,
        't' => 4.58,
        'v' | 'y' => 7.87,
        'w' => 11.46,
        'x' => 7.64,
        'z' => 7.73,
        'A' | 'V' => 9.66,
        'B' => 9.16,
        'C' => 10.23,
        'D' => 10.10,
        'E' => 8.41,
        'F' => 8.26,
        'G' => 10.45,
        'H' => 10.40,
        'I' => 3.76,
        'J' => 7.99,
        'K' => 9.41,
        'L' | '7' => 7.92,
        'M' => 12.65,
        'N' => 10.55,
        'O' | 'Q' => 10.71,
        'P' => 8.94,
        'R' => 9.01,
        'S' => 8.98,
        'T' | '4' => 9.04,
        'U' => 10.98,
        'W' => 13.79,
        'X' => 9.55,
        'Y' => 9.50,
        'Z' => 8.80,
        '0' => 8.83,
        '1' => 5.69,
        '2' => 8.54,
        '3' => 8.65,
        '5' => 8.31,
        '6' | '9' => 8.68,
        '8' => 8.66,
        '.' | ',' | ':' => 4.03,
        ';' => 4.22,
        '-' => 6.44,
        '_' => 6.38,
        '/' => 5.04,
        '(' | ')' | '[' | ']' => 5.11,
        '&' => 9.02,
        '+' => 9.26,
        '%' => 13.75,
        '#' => 8.87,
        // Latin-1 / Latin Extended-A letters: Inter advances match the
        // base letter (the accent composes inside the same advance).
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 7.86,
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 8.00,
        'ď' | 'đ' | 'ð' => 8.57,
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 8.16,
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'ł' => 3.39,
        'ñ' | 'ń' | 'ņ' | 'ň' => 8.27,
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => 8.39,
        'ŕ' | 'ŗ' | 'ř' => 5.27,
        'ś' | 'ŝ' | 'ş' | 'š' => 7.39,
        'ß' => 8.27,
        'ţ' | 'ť' | 'ŧ' => 4.58,
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 8.28,
        'ý' | 'ÿ' | 'ŷ' => 7.87,
        'ź' | 'ż' | 'ž' => 7.73,
        'æ' | 'œ' => 11.46,
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'Ă' | 'Ą' => 9.66,
        'Ç' | 'Ć' | 'Ĉ' | 'Ċ' | 'Č' => 10.23,
        'Ď' | 'Đ' | 'Ð' => 10.10,
        'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' => 8.41,
        'Ì' | 'Í' | 'Î' | 'Ï' | 'Ĩ' | 'Ī' | 'Ĭ' | 'Į' | 'İ' | 'Ł' => 3.76,
        'Ñ' | 'Ń' | 'Ņ' | 'Ň' => 10.55,
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' | 'Ŏ' | 'Ő' => 10.71,
        'Ŕ' | 'Ŗ' | 'Ř' => 9.01,
        'Ś' | 'Ŝ' | 'Ş' | 'Š' => 8.98,
        'Ŧ' => 9.04,
        'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ũ' | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' => 10.98,
        'Ý' | 'Ÿ' | 'Ŷ' => 9.50,
        'Ź' | 'Ż' | 'Ž' => 8.80,
        'Æ' | 'Œ' => 13.79,
        _ => return None,
    })
}

/// Width of one `labelLarge` label at `label_size` dp.
///
/// Measured against the Inter table at spawn time (the crate's
/// theme-snapshot semantics): a later text-scale change does not
/// re-measure already-spawned segments. Zero-advance glyphs (combining
/// marks, variation selectors) add neither advance nor tracking.
pub(super) fn segmented_label_width(label: &str, label_size: f32) -> f32 {
    let mut width = 0.0;
    for ch in label.chars() {
        let advance = inter_label_advance_dp(ch)
            .unwrap_or_else(|| segmented_fallback_advance_em(ch) * SEGMENTED_LABEL_BASE_DP);
        if advance > 0.0 {
            width += advance + SEGMENTED_LABEL_TRACKING_DP;
        }
    }
    width * label_size / SEGMENTED_LABEL_BASE_DP
}

/// Size the measured Inter advances were read at, in logical pixels.
const SEGMENTED_LABEL_BASE_DP: f32 = 14.0;

/// Returns `true` when the segment's single leading slot is occupied in the
/// given selection state.
///
/// Flutter knows exactly one leading slot per segment: a selected segment
/// shows the selected icon (the checkmark by default) *instead of* the
/// segment icon (`segmented_button.dart:562-566`), an unselected segment
/// shows its icon, and a label-only segment shows nothing until selected
/// (`buttonFor`, `:584-607`).
pub(super) const fn segment_slot_shown(
    has_icon: bool,
    show_checkmark: bool,
    selected: bool,
) -> bool {
    if selected {
        show_checkmark || has_icon
    } else {
        has_icon
    }
}

/// Returns the default horizontal content padding `(start, end)` of one
/// segment at text `scale` (dp), before the RTL mirror.
///
/// A segment whose leading slot is shown ([`segment_slot_shown`]) follows the
/// icon-segment padding Flutter substitutes for its segments
/// (`segmented_button.dart:584-594`: `scaledPadding(EdgeInsetsDirectional
///.fromSTEB(12, 8, 16, 8), symmetric(horizontal: 4), …)`), so at scale 1 the
/// end padding is 16 dp, not 12 dp; both sides lerp to 4 dp by scale 2.
/// A label-only segment keeps the plain `TextButton` padding, symmetric
/// 12 → 8 → 4 (`text_button.dart` › `_scaledPadding`).
pub(super) const fn segmented_content_padding_dp(slot_shown: bool, scale: f32) -> (f32, f32) {
    use crate::components::actions::buttons::scaled_stage_dp;
    if slot_shown {
        (
            scaled_stage_dp(12.0, 4.0, 4.0, scale),
            scaled_stage_dp(16.0, 4.0, 4.0, scale),
        )
    } else {
        let side = scaled_stage_dp(12.0, 8.0, 4.0, scale);
        (side, side)
    }
}

/// Returns the padding adjustment `[left, right, top, bottom]` (dp) that
/// keeps a segment's content box where the old full-width leading divider
/// put it.
///
/// Flutter centres the 1 dp divider stroke on the boundary
/// (`strokeAlign: 0.0`), so each segment paints a 0.5 dp border half per
/// boundary side instead of the kit's earlier 1 dp leading border. Bevy
/// borders eat into the padding box, so without compensation the content
/// would shift by a quarter dp per boundary. Adding 0.5 dp to the padding
/// on a side whose border shrank from 1 dp to 0.5 dp, and removing 0.5 dp
/// on a side that gained a trailing 0.5 dp border, leaves
/// border + padding — and therefore the content box — unchanged. Sides
/// are clamped at zero by the caller.
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "vertical/rtl orientation and first/last position are independent inputs to the adjustment"
)]
pub(super) const fn divider_padding_adjustment(
    vertical: bool,
    rtl: bool,
    first: bool,
    last: bool,
) -> [f32; 4] {
    let leading = if first { 0.0 } else { 0.5 };
    let trailing = if last { 0.0 } else { -0.5 };
    if vertical {
        [0.0, 0.0, leading, trailing]
    } else if rtl {
        [trailing, leading, 0.0, 0.0]
    } else {
        [leading, trailing, 0.0, 0.0]
    }
}

/// Returns the equal interior width every segment of a horizontal group
/// receives, in dp.
///
/// Flutter measures the maximum intrinsic width over all children with
/// `child.getMaxIntrinsicWidth(double.infinity)` and then lays every child out
/// with that same tight width (`segmented_button.dart` ›
/// `_calculateHorizontalChildSize`, `performLayout`), clamped to
/// `constraints.maxWidth / childCount` when the parent is narrower. The clamp
/// is layout's job in the kit (the group root's `max_width` plus shrinking
/// segments, see `segmented_group_spawn.rs`); this measurement returns the
/// unclamped intrinsic child width.
///
/// The components are the per-state inner padding
/// ([`segmented_content_padding_dp`]: 12/16 dp with the leading slot shown,
/// 12/12 dp for a label-only segment), the 14 sp label, and — only in states
/// where the leading slot is occupied — the 18 dp glyph plus 8 dp gap
/// ([`segment_slot_shown`]); a label-only unselected segment reserves no
/// slot. The floor is the 64 dp `TextButton` minimum
/// ([`SEGMENTED_MIN_WIDTH_DP`]).
///
/// Flutter paints the 1 dp group outline and the dividers *over* the child
/// boxes (`_RenderSegmentedButton.paint`), so its painted group width is
/// `len × childWidth`. The kit paints the outline outside the segment boxes
/// (the pill plus root padding add exactly 2 dp), so the returned interior
/// width is `childWidth − 2/len` and the painted totals match.
///
/// Widths are measured at spawn and re-measured on every selection change:
/// Flutter rebuilds its segments on a selection change, the segment gaining
/// the checkmark grows its intrinsic width, and the whole group re-lays out
/// (`segmented_button.dart:559-607,950-971`). The kit's in-place repaint
/// resizes the segment and group nodes to the same value
/// (`apply_segmented_selection`).
pub(super) fn segmented_segment_width(
    theme: &Md3Theme,
    segments: &[Md3Segment],
    show_checkmark: bool,
    style: Md3SegmentedStyle,
) -> f32 {
    segmented_segment_width_at(
        segments,
        show_checkmark,
        style,
        theme.scaled_sp(style.label_token().style().size_sp),
        theme.effective_text_scale(),
        theme.visual_density.min_size_delta_x_dp(),
    )
}

/// [`segmented_segment_width`] over primitive metrics instead of a theme.
///
/// The selection repaint re-measures with the metrics the group was
/// spawned under (the layout snapshot's text scale and density) until the
/// runtime theme baseline is adopted, mirroring the spawn-time snapshot
/// semantics of every other measured size in the group.
#[allow(
    clippy::too_many_arguments,
    reason = "the measurement inputs are the independent theme-snapshot metrics"
)]
pub(super) fn segmented_segment_width_at(
    segments: &[Md3Segment],
    show_checkmark: bool,
    style: Md3SegmentedStyle,
    label_size_dp: f32,
    scale: f32,
    density_delta_x_dp: f32,
) -> f32 {
    let label_size = label_size_dp;
    // Segment padding follows the scaled `TextButton` stages (12 → 8 → 4,
    // `text_button.dart:441-448`) unless the style pins its own
    // padding (WP-24-6), and the icon gap lerps 8 → 4
    // (`segmented_button.dart:584-607`); compact density lowers the floor.
    let gap_dp = crate::components::actions::buttons::scaled_icon_gap_dp(scale);
    let floor = (SEGMENTED_MIN_WIDTH_DP + density_delta_x_dp).max(0.0);
    let mut width = floor;
    for segment in segments {
        let label_width = segment
            .label
            .as_ref()
            .map_or(0.0, |label| segmented_label_width(label, label_size));
        let slot_shown =
            segment_slot_shown(segment.icon.is_some(), show_checkmark, segment.selected);
        let horizontal_padding_dp = style.padding_dp.map_or_else(
            || {
                let (start, end) = segmented_content_padding_dp(slot_shown, scale);
                start + end
            },
            |padding| {
                let sanitised = |side: f32| non_negative_or(side, 0.0);
                sanitised(padding[0]) + sanitised(padding[2])
            },
        );
        let mut intrinsic = horizontal_padding_dp + label_width;
        if slot_shown {
            intrinsic += style.icon_size() + gap_dp;
        }
        width = width.max(intrinsic);
    }
    let len = crate::usize_to_f32(segments.len().max(1));
    width - 2.0 / len
}

/// Lines `label` takes when soft-wrapped into `available_dp` at
/// `label_size_dp`, breaking long words by character like Flutter's
/// `Text` (`segmented_button.dart:601-607`: the segment label sits in a
/// `Flexible`, so it wraps inside a parent-clamped segment instead of
/// overflowing the group).
pub(super) fn segmented_label_line_count(
    label: &str,
    label_size_dp: f32,
    available_dp: f32,
) -> usize {
    if label.is_empty() {
        return 1;
    }
    if available_dp.is_nan() || available_dp <= 0.0 {
        return label.chars().count().max(1);
    }
    // The widest segment fits its label by construction (its intrinsic
    // width is label + padding + slot), so an exact fit must not wrap
    // on float dust.
    let available_dp = available_dp + 0.05;
    let space_dp = segmented_label_width(" ", label_size_dp);
    let mut lines = 1usize;
    let mut current_dp = 0.0f32;
    for word in label.split(' ') {
        let word_dp = segmented_label_width(word, label_size_dp);
        let separator_dp = if current_dp > 0.0 { space_dp } else { 0.0 };
        if current_dp + separator_dp + word_dp <= available_dp {
            current_dp += separator_dp + word_dp;
            continue;
        }
        if word_dp <= available_dp {
            lines += 1;
            current_dp = word_dp;
            continue;
        }
        // The word alone exceeds the line: break it by character.
        for ch in word.chars() {
            let ch_dp = segmented_label_width(&ch.to_string(), label_size_dp);
            if current_dp > 0.0 && current_dp + ch_dp > available_dp {
                lines += 1;
                current_dp = ch_dp;
            } else {
                current_dp += ch_dp;
            }
        }
    }
    lines
}

/// Downward content shift of every segment when the group's tallest
/// child, measured at the clamped segment width, outgrows the tap
/// height.
///
/// Flutter lays every segment out under tight constraints of the
/// uniform child size (`segmented_button.dart:950-971,1061-1083`): when
/// a clamped label wraps onto two lines the child height grows past
/// the height the group itself is clamped to, the group box keeps the
/// clamped height, and each segment's contents centre inside the
/// taller child box — so every segment's contents sit
/// `(childHeight − groupHeight) / 2` below the painted pill's centre.
/// The kit's group box is the fixed tap height (`visual_height_dp + 8`
/// for padded targets), so the shift is half the excess over it.
/// `segment_width_dp` is the kit interior width the labels actually
/// wrap within (the painted total is that width times the segment
/// count, plus the outline the pill carries).
#[allow(
    clippy::too_many_arguments,
    reason = "the measurement inputs are the independent theme-snapshot metrics"
)]
pub(super) fn segmented_content_shift_dp(
    segments: &[Md3Segment],
    show_checkmark: bool,
    style: Md3SegmentedStyle,
    label_size_dp: f32,
    text_scale: f32,
    segment_width_dp: f32,
    visual_height_dp: f32,
) -> f32 {
    let gap_dp = crate::components::actions::buttons::scaled_icon_gap_dp(text_scale);
    let type_style = style.label_token().style();
    let line_height_dp = if type_style.line_height_sp.is_finite() && text_scale.is_finite() {
        type_style.line_height_sp * text_scale
    } else {
        0.0
    };
    let (padding_top_dp, padding_bottom_dp) = style.padding_dp.map_or((8.0, 8.0), |padding| {
        (
            non_negative_or(padding[1], 8.0),
            non_negative_or(padding[3], 8.0),
        )
    });
    let mut child_height_dp = 0.0f32;
    for segment in segments {
        let slot_shown =
            segment_slot_shown(segment.icon.is_some(), show_checkmark, segment.selected);
        let horizontal_padding_dp = style.padding_dp.map_or_else(
            || {
                let (start, end) = segmented_content_padding_dp(slot_shown, text_scale);
                start + end
            },
            |padding| non_negative_or(padding[0], 0.0) + non_negative_or(padding[2], 0.0),
        );
        let slot_dp = if slot_shown {
            style.icon_size() + gap_dp
        } else {
            0.0
        };
        // Flutter wraps in the full child width; the kit interior
        // segment trails it by the pill outline share `2/len`.
        let outline_share_dp = 2.0 / crate::usize_to_f32(segments.len().max(1));
        let available_dp = segment_width_dp + outline_share_dp - horizontal_padding_dp - slot_dp;
        let label_height_dp = segment.label.as_ref().map_or(0.0, |label| {
            crate::usize_to_f32(segmented_label_line_count(
                label,
                label_size_dp,
                available_dp,
            )) * line_height_dp
        });
        let icon_height_dp = if slot_shown { style.icon_size() } else { 0.0 };
        let content_height_dp =
            padding_top_dp + padding_bottom_dp + label_height_dp.max(icon_height_dp);
        child_height_dp = child_height_dp.max(content_height_dp);
    }
    let tap_height_dp = visual_height_dp + 8.0;
    ((child_height_dp - tap_height_dp) / 2.0).max(0.0)
}

/// Per-segment layout inputs shared by the group spawn.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "internal spawn options mirror independent group properties"
)]
pub(super) struct SegmentLayout {
    /// Whether the group stacks segments vertically.
    pub vertical: bool,
    /// Whether segments share the available main-axis size equally.
    pub expanded: bool,
    /// Whether this segment's leading divider is enabled (either neighbour
    /// enabled keeps it painted in the enabled outline role).
    pub divider_enabled: bool,
    /// Whether this segment's trailing divider (the boundary with the
    /// next segment) is enabled, in the same either-neighbour sense.
    pub trailing_divider_enabled: bool,
    /// Whether the group shrink-wraps its tap target (no 48 dp padding).
    pub shrink_wrap: bool,
    /// Painted bar height (40 dp standard, 32 dp compact).
    pub visual_height_dp: f32,
    /// Whether the group lays out right-to-left.
    pub rtl: bool,
    /// Whether segments form a mutually exclusive selection group
    /// (single-select mode).
    pub mutually_exclusive: bool,
    /// Downward content shift when a clamped label wraps and the child
    /// height outgrows the tap height (see
    /// [`segmented_content_shift_dp`]); `0` outside that case.
    pub content_shift_dp: f32,
    /// Flat group colour overrides (WP-8 `Md3SegmentedStyle`).
    pub style: Md3SegmentedStyle,
}

/// Configuration of one segment.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Md3Segment {
    /// Visible label.
    pub label: Option<String>,
    /// Leading icon.
    pub icon: Option<Md3IconId>,
    /// Initial selected state.
    pub selected: bool,
    /// Whether this segment ignores activation.
    pub disabled: bool,
    /// Hover/long-press tooltip (`segmented_button.dart:627-629`).
    pub tooltip: Option<String>,
    /// Stable host value (`ButtonSegment.value`, `segmented_button.dart:30-56`).
    ///
    /// `None` resolves to the segment's index at spawn, so index-based
    /// hosts keep working; resolved values must be unique within the group
    /// (a `debug_assert` at spawn mirrors Flutter's `Set<T>` selection —
    /// duplicate values would make two segments indistinguishable choices).
    pub value: Option<u64>,
}

/// Resolves the stable host value of the segment at `index`: its explicit
/// [`Md3Segment::value`] or, when unset, the index itself (the crate's
/// index-as-value fallback for hosts that never assigned values).
pub(super) fn resolved_segment_value(segment: &Md3Segment, index: usize) -> u64 {
    segment
        .value
        .unwrap_or_else(|| u64::try_from(index).unwrap_or(u64::MAX))
}

/// Resolves every segment's stable host value in declaration order.
pub(super) fn segment_values(segments: &[Md3Segment]) -> Vec<u64> {
    segments
        .iter()
        .enumerate()
        .map(|(index, segment)| resolved_segment_value(segment, index))
        .collect()
}

/// Asserts (in debug builds) that resolved segment values are unique,
/// mirroring the spawn invariants the builder already enforces
/// (`segmented_button.dart:146-148`).
pub(super) fn debug_assert_unique_segment_values(segments: &[Md3Segment]) {
    let mut values = segment_values(segments);
    values.sort_unstable();
    debug_assert!(
        values.windows(2).all(|pair| pair[0] != pair[1]),
        "segment values must be unique within a segmented button"
    );
}

/// Clamps a selection to `len` segments: drops out-of-range indices,
/// sorts and deduplicates, and truncates to one entry in single-select
/// mode. Used for the builder's initial selection and to preserve the
/// selection (clamped) across a dynamic-set respawn.
pub(super) fn clamp_segment_selection(selected: &[usize], len: usize, multi: bool) -> Vec<usize> {
    let mut clamped: Vec<usize> = selected
        .iter()
        .copied()
        .filter(|index| *index < len)
        .collect();
    clamped.sort_unstable();
    clamped.dedup();
    if !multi {
        clamped.truncate(1);
    }
    clamped
}

/// One spawned segment of a [`SegmentedButton`].
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3SegmentItem {
    /// Zero-based index inside the group.
    pub index: usize,
    /// Stable host value (`ButtonSegment.value`): the segment's explicit
    /// value, or its index when the host never set one. Resolved once at
    /// spawn (and at every dynamic-set respawn).
    pub value: u64,
    /// Visible label.
    pub label: Option<String>,
    /// Hover/long-press tooltip mirrored from the seed segment; kept so
    /// the `Changed` sync can tell a tooltip mutation (structural) from a
    /// selection-only change (fast-path repaint).
    pub tooltip: Option<String>,
    /// Leading icon.
    pub icon: Option<Md3IconId>,
    /// Current selected state.
    pub selected: bool,
    /// Whether this segment ignores activation.
    pub disabled: bool,
    /// The decorative inner surface child.
    pub surface: Entity,
    /// Optional checkmark child.
    pub checkmark: Option<Entity>,
    /// Optional label text child.
    pub label_entity: Option<Entity>,
    /// Optional leading icon child.
    ///
    /// Flutter has a single leading slot per segment, so this points at the
    /// same entity as [`Self::checkmark`] whenever the slot is occupied; the
    /// glyph on show is the segment icon while unselected and the selected
    /// icon (or checkmark) while selected.
    pub icon_entity: Option<Entity>,
    /// Glyph shown on selected segments (`SegmentedButton.selectedIcon`).
    pub selected_icon: Option<Md3IconId>,
    /// Whether selection shows the checkmark in the leading slot.
    pub show_checkmark: bool,
}

/// A single- or multi-select segmented button.
///
/// The component is the host-owned spec after spawn: `selected` changes
/// repaint in place (fast path), while mutating `segments`, `show_checkmark`,
/// or `selected_icon` makes the `Changed` sync respawn the segment subtree
/// under this same root, preserving the (clamped) selection.
///
/// Any layout field (`expanded`, `expanded_insets`, `direction`,
/// `tap_target_size`, `style`, `mode`) triggers the same respawn. Host-added
/// children under the root are not preserved across such a respawn: the root's
/// children (pill plus segment subtrees) are owned by the group.
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public component mirrors Flutter's independent SegmentedButton parameters (disabled/emptySelectionAllowed/expanded/showSelectedIcon)"
)]
pub struct SegmentedButton {
    /// Single- or multi-select behaviour.
    pub mode: Md3SegmentedButtonState,
    /// Selected indices in ascending order.
    pub selected: Vec<usize>,
    /// Spawned segment entities in declaration order.
    pub items: Vec<Entity>,
    /// Whether every segment ignores activation.
    pub disabled: bool,
    /// Whether tapping the only selected segment clears the selection.
    pub empty_selection_allowed: bool,
    /// Layout axis of the group.
    pub direction: Md3SegmentedDirection,
    /// Whether segments share the available width equally instead of sizing
    /// to their intrinsic widths.
    pub expanded: bool,
    /// Tap-target footprint mode (`MaterialTapTargetSize`); `None`
    /// resolves against the theme's `materialTapTargetSize` at spawn.
    pub tap_target_size: Option<Md3TapTargetSize>,
    /// The segment seeds this group was spawned from, in declaration
    /// order (Flutter `segments`).
    ///
    /// Mutating this list (add, remove, or change a
    /// label/icon/disabled/tooltip/value) respawns the group under the same
    /// root with the selection clamped to the new length; the `selected` seed
    /// flags inside are spawn-time only — after spawn, `selected` above is the
    /// live selection.
    pub segments: Vec<Md3Segment>,
    /// Whether selection shows the checkmark in the leading slot
    /// (Flutter `showSelectedIcon`, default `true`).
    pub show_checkmark: bool,
    /// Glyph shown on selected segments (`selectedIcon`); `None` is the
    /// checkmark.
    pub selected_icon: Option<Md3IconId>,
    /// Expansion insets (Flutter `expandedInsets`): `Some` — even zero —
    /// expands the group to the parent size with the insets as padding
    /// around the pill. `None` keeps the intrinsic size (unless the
    /// legacy `expanded` flag is set).
    pub expanded_insets: Option<Md3ExpandedInsets>,
    /// Flat group colour overrides (`SegmentedButton.styleFrom` subset).
    pub style: Md3SegmentedStyle,
}

impl SegmentedButton {
    /// Returns `true` when the group expands to the parent size: the
    /// legacy `expanded` flag is set, or `expanded_insets` is present
    /// (`segmented_button.dart:701`, `isExpanded: expandedInsets != null`).
    #[must_use]
    pub const fn is_effectively_expanded(&self) -> bool {
        self.expanded || self.expanded_insets.is_some()
    }
}

/// Fluent builder for [`SegmentedButton`].
///
/// The builder writes straight into [`Self::spec`], including the segment
/// list, so the spawned component carries the seeds a later dynamic-set
/// mutation (add/remove/change segments on the component) respawns from.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3SegmentedButton {
    /// The component produced by the builder.
    pub spec: SegmentedButton,
    theme_data: Option<crate::foundations::component_themes_buttons::Md3SegmentedButtonThemeData>,
}

impl Md3SegmentedButton {
    /// Starts an empty segmented button with the given selection mode.
    #[must_use]
    pub const fn new(mode: Md3SegmentedButtonState) -> Self {
        Self {
            spec: SegmentedButton {
                mode,
                selected: Vec::new(),
                items: Vec::new(),
                disabled: false,
                empty_selection_allowed: false,
                direction: Md3SegmentedDirection::Horizontal,
                expanded: false,
                tap_target_size: None,
                segments: Vec::new(),
                show_checkmark: true,
                selected_icon: None,
                expanded_insets: None,
                style: Md3SegmentedStyle::new(),
            },
            theme_data: None,
        }
    }

    /// Adds a text-only segment.
    #[must_use]
    pub fn segment(mut self, label: impl Into<String>) -> Self {
        self.spec.segments.push(Md3Segment {
            label: Some(label.into()),
            ..Md3Segment::default()
        });
        self
    }

    /// Adds a segment with an icon and a label.
    #[must_use]
    pub fn segment_with_icon(mut self, icon: Md3IconId, label: impl Into<String>) -> Self {
        self.spec.segments.push(Md3Segment {
            label: Some(label.into()),
            icon: Some(icon),
            ..Md3Segment::default()
        });
        self
    }

    /// Adds an icon-only segment.
    #[must_use]
    pub fn segment_icon(mut self, icon: Md3IconId) -> Self {
        self.spec.segments.push(Md3Segment {
            icon: Some(icon),
            ..Md3Segment::default()
        });
        self
    }

    /// Marks the most recently added segment as selected.
    #[must_use]
    pub fn segment_selected(mut self, selected: bool) -> Self {
        if let Some(segment) = self.spec.segments.last_mut() {
            segment.selected = selected;
        }
        self
    }

    /// Marks the most recently added segment as disabled.
    #[must_use]
    pub fn segment_disabled(mut self, disabled: bool) -> Self {
        if let Some(segment) = self.spec.segments.last_mut() {
            segment.disabled = disabled;
        }
        self
    }

    /// Sets the hover/long-press tooltip of the most recently added segment.
    ///
    /// Mirrors the per-segment `tooltip` (`segmented_button.dart:627-629`).
    #[must_use]
    pub fn segment_tooltip(mut self, tooltip: impl Into<String>) -> Self {
        if let Some(segment) = self.spec.segments.last_mut() {
            segment.tooltip = Some(tooltip.into());
        }
        self
    }

    /// Sets the stable host value of the most recently added segment.
    ///
    /// Mirrors `ButtonSegment.value` (`segmented_button.dart:30-56`): the
    /// selection events carry it (see
    /// [`Md3SegmentSelectionChanged`](crate::core::events::Md3SegmentSelectionChanged))
    /// instead of only the segment index. Unset segments resolve to their
    /// index; resolved values must be unique within the group
    /// (`debug_assert` at spawn).
    #[must_use]
    pub fn segment_value(mut self, value: u64) -> Self {
        if let Some(segment) = self.spec.segments.last_mut() {
            segment.value = Some(value);
        }
        self
    }

    /// Sets the layout axis of the group (`Axis.horizontal`/`vertical`).
    #[must_use]
    pub const fn direction(mut self, direction: Md3SegmentedDirection) -> Self {
        self.spec.direction = direction;
        self
    }

    /// Shares the available width (or height, when vertical) equally between
    /// segments instead of sizing the group to its intrinsic widths.
    ///
    /// Flutter distributes the tight parent size over the segments
    /// (`segmented_button.dart` › `_calculateHorizontalChildSize`) whenever
    /// the group is expanded; the host controls the available space through
    /// its parent layout.
    ///
    /// This flag is the crate's legacy spelling — the Flutter spelling is
    /// [`Self::expanded_insets`], and either one (or both) expands the group
    /// (see [`SegmentedButton::is_effectively_expanded`]). Expanded segments
    /// clamp below the 48 dp tap target in a narrower parent, like Flutter's
    /// `min(childWidth, maxWidth / childCount)`.
    #[must_use]
    pub const fn expanded(mut self, expanded: bool) -> Self {
        self.spec.expanded = expanded;
        self
    }

    /// Sets the expansion insets (Flutter `expandedInsets`,
    /// `segmented_button.dart:141,211-216`): the group expands to fill its
    /// parent (`isExpanded`, `:701`) and the insets pad the pill on every
    /// side (`Padding` at `:693`). Even [`Md3ExpandedInsets::ZERO`] expands.
    #[must_use]
    pub const fn expanded_insets(mut self, insets: Md3ExpandedInsets) -> Self {
        self.spec.expanded_insets = Some(insets);
        self
    }

    /// Sets the flat group colour overrides (`SegmentedButton.styleFrom`
    /// subset; see [`Md3SegmentedStyle`]).
    #[must_use]
    pub const fn style(mut self, style: Md3SegmentedStyle) -> Self {
        self.spec.style = style;
        self
    }

    /// Overrides the fill painted on selected segments (Flutter
    /// `selectedBackgroundColor`).
    #[must_use]
    pub const fn selected_container_color(mut self, color: Color) -> Self {
        self.spec.style.selected_container_color = Some(color);
        self
    }

    /// Overrides the label/icon colour of selected segments (Flutter
    /// `selectedForegroundColor`).
    #[must_use]
    pub const fn selected_content_color(mut self, color: Color) -> Self {
        self.spec.style.selected_content_color = Some(color);
        self
    }

    /// Overrides the label/icon colour of unselected segments (Flutter
    /// `foregroundColor`).
    #[must_use]
    pub const fn unselected_content_color(mut self, color: Color) -> Self {
        self.spec.style.unselected_content_color = Some(color);
        self
    }

    /// Overrides the group outline and segment divider colour (Flutter
    /// `side` colour). Disabled paintings keep the 12 % tint.
    #[must_use]
    pub const fn border_color(mut self, color: Color) -> Self {
        self.spec.style.border_color = Some(color);
        self
    }

    /// Overrides the fill painted on unselected segments (Flutter
    /// `ButtonStyle.backgroundColor` resolved unselected, WP-24-6).
    #[must_use]
    pub const fn unselected_container_color(mut self, color: Color) -> Self {
        self.spec.style.unselected_container_color = Some(color);
        self
    }

    /// Overrides the leading-slot glyph edge length in logical
    /// pixels (Flutter `ButtonStyle.iconSize`, WP-24-6).
    #[must_use]
    pub const fn icon_size_dp(mut self, size_dp: f32) -> Self {
        self.spec.style.icon_size_dp = Some(size_dp);
        self
    }

    /// Overrides the label type scale (Flutter
    /// `ButtonStyle.textStyle`, WP-24-6).
    #[must_use]
    pub const fn text_style(mut self, token: TypeScaleToken) -> Self {
        self.spec.style.text_style = Some(token);
        self
    }

    /// Overrides the segment content padding
    /// `[start, top, end, bottom]` in logical pixels (Flutter
    /// `ButtonStyle.padding`, WP-24-6).
    #[must_use]
    pub const fn padding_dp(mut self, padding: [f32; 4]) -> Self {
        self.spec.style.padding_dp = Some(padding);
        self
    }

    /// Sets whether segment activation requests platform feedback
    /// (Flutter `ButtonStyle.enableFeedback`, WP-25-5/B16): `false`
    /// suppresses the foundation `FeedbackRequested` trigger on
    /// activation and long press for every segment of the group.
    #[must_use]
    pub const fn enable_feedback(mut self, enable_feedback: bool) -> Self {
        self.spec.style.enable_feedback = Some(enable_feedback);
        self
    }

    /// Sets the explicit mouse cursor (`ButtonStyle.mouseCursor`,
    /// `segmented_button.dart:542`) for every segment of the group; unset
    /// keeps the adaptive clickable default.
    #[must_use]
    pub const fn mouse_cursor(mut self, cursor: bevy_ui_foundation::MouseCursor) -> Self {
        self.spec.style.mouse_cursor =
            Some(crate::foundations::state_property::Md3StateProperty::constant(cursor));
        self
    }

    /// Sets the segmented-button component-theme overrides
    /// (`SegmentedButtonThemeData`, WP-24-6/B02): its style fills
    /// the flat segment style slots under the widget setters above,
    /// over `Md3Theme.segmented_button_theme`.
    #[must_use]
    pub fn theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_buttons::Md3SegmentedButtonThemeData,
    ) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets the tap-target footprint mode (`MaterialTapTargetSize`); with
    /// [`Md3TapTargetSize::ShrinkWrap`] the group footprint is the painted
    /// 40 dp bar instead of the padded 48 dp box. Unset, the theme's
    /// `materialTapTargetSize` resolves at spawn.
    #[must_use]
    pub const fn tap_target_size(mut self, tap_target_size: Md3TapTargetSize) -> Self {
        self.spec.tap_target_size = Some(tap_target_size);
        self
    }

    /// Sets the selected indices explicitly.
    #[must_use]
    pub fn selected(mut self, indices: impl IntoIterator<Item = usize>) -> Self {
        self.spec.selected = indices.into_iter().collect();
        self
    }

    /// Shows or hides the selected checkmark.
    #[must_use]
    pub const fn checkmark(mut self, show: bool) -> Self {
        self.spec.show_checkmark = show;
        self
    }

    /// Overrides the glyph shown on selected segments.
    ///
    /// Mirrors Flutter's `SegmentedButton.selectedIcon`; the default is
    /// `Icons.check`.
    #[must_use]
    pub fn selected_icon(mut self, icon: Md3IconId) -> Self {
        self.spec.selected_icon = Some(icon);
        self
    }

    /// Sets the disabled state for the whole group.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.spec.disabled = disabled;
        self
    }

    /// Allows tapping the only selected segment to clear the selection.
    #[must_use]
    pub const fn empty_selection_allowed(mut self, allowed: bool) -> Self {
        self.spec.empty_selection_allowed = allowed;
        self
    }

    /// Spawns the segmented button under `parent` and returns the container.
    #[must_use]
    pub fn spawn(
        mut self,
        commands: &mut Commands<'_, '_>,
        parent: Entity,
        theme: &Md3Theme,
    ) -> Entity {
        let mode = self.spec.mode;
        let len = self.spec.segments.len();
        // Flutter's constructor asserts mirror the spawn invariants
        // (`segmented_button.dart:146-148`): at least one segment, a
        // single-select button selects at most one segment, and resolved
        // segment values are unique.
        debug_assert!(len >= 1, "SegmentedButton needs at least one segment");
        debug_assert!(
            mode.is_multi()
                || self.spec.selected.len() <= 1
                    && self
                        .spec
                        .segments
                        .iter()
                        .filter(|segment| segment.selected)
                        .count()
                        <= 1,
            "single-select SegmentedButton selects at most one segment"
        );
        debug_assert_unique_segment_values(&self.spec.segments);
        // WP-24-6/B02: widget style > builder theme > `Md3Theme`
        // field > M3 defaults. The resolved flat style and selected
        // icon land on the spec so the `Changed` rebuild reuses them.
        let effective_theme = self
            .theme_data
            .take()
            .unwrap_or_default()
            .filled_from_opt(theme.segmented_button_theme.as_ref());
        if let Some(button_style) = effective_theme.style {
            self.spec.style = self.spec.style.filled_from_button_style(&button_style);
        }
        if self.spec.selected_icon.is_none() {
            self.spec.selected_icon = effective_theme.selected_icon;
        }
        ensure_action_sync_runtime(commands);

        let mut selected = self.spec.selected.clone();
        for (index, segment) in self.spec.segments.iter().enumerate() {
            if segment.selected {
                selected.push(index);
            }
        }
        self.spec.selected = clamp_segment_selection(&selected, len, mode.is_multi());
        self.spec.items.clear();
        spawn_segmented_group(commands, parent, theme, self.spec)
    }
}

#[cfg(test)]
mod wrap_tests {
    use super::{
        Md3Segment, Md3SegmentedStyle, segmented_content_shift_dp, segmented_label_line_count,
    };

    #[test]
    fn clamped_week_label_wraps_by_character() {
        // At the parent-clamped segment width the selected segment's
        // content box is ~28.7 dp wide (`segmented_button.dart:950-971`):
        // "Week" (38.2 dp measured) breaks mid-word onto two lines.
        assert_eq!(segmented_label_line_count("Week", 14.0, 28.7), 2);
        assert_eq!(segmented_label_line_count("Week", 14.0, 40.0), 1);
        assert_eq!(segmented_label_line_count("Day", 14.0, 28.7), 1);
        assert_eq!(segmented_label_line_count("Two words", 14.0, 45.0), 2);
        assert_eq!(segmented_label_line_count("", 14.0, 28.7), 1);
    }

    #[test]
    fn wrapped_child_height_shifts_contents_four_dp() {
        // Day/Week/Month at the clamped 82.7 dp child width: Week wraps
        // to two 20 dp lines + 16 dp vertical padding = 56 dp child
        // height against the 48 dp tap height, shifting contents 4 dp
        // (`segmented_button.dart:950-971,1061-1083`).
        let segments = vec![
            Md3Segment {
                label: Some("Day".to_owned()),
                ..Md3Segment::default()
            },
            Md3Segment {
                label: Some("Week".to_owned()),
                selected: true,
                ..Md3Segment::default()
            },
            Md3Segment {
                label: Some("Month".to_owned()),
                ..Md3Segment::default()
            },
        ];
        let shift = segmented_content_shift_dp(
            &segments,
            true,
            Md3SegmentedStyle::default(),
            14.0,
            1.0,
            82.0,
            40.0,
        );
        assert!((shift - 4.0).abs() < 0.01, "shift {shift}");

        // No wrap at the natural width: no shift.
        let unshifted = segmented_content_shift_dp(
            &segments,
            true,
            Md3SegmentedStyle::default(),
            14.0,
            1.0,
            200.0,
            40.0,
        );
        assert_eq!(unshifted, 0.0);
    }
}

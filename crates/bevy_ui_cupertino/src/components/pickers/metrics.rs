//! Shared sizes, text width estimates and enums of the Cupertino pickers.

use bevy_ui_foundation::numeric::positive_or;

// ── Metrics ───────────────────────────────────────────────────────────────

/// Default height of one wheel item in logical pixels (`_kItemExtent` in
/// Flutter's `date_picker.dart`).
pub const DEFAULT_ITEM_EXTENT: f32 = 32.0;

/// Default number of item slots in a wheel drum.
///
/// Seven slots keep the selected row centred with three neighbours above and
/// below it, matching the visible density of the iOS picker. The count is
/// always normalized to an odd number.
pub const DEFAULT_VISIBLE_ITEMS: u32 = 7;

/// Extra wheel slots materialized on each side of the visible drum by the
/// slot-pool virtualization in `wheel.rs`/`picker.rs`.
///
/// The pool spans `max(visible_items, ceil(drum_height / item_extent))`
/// slots plus this buffer on *each* side (so the default 7-visible drum
/// materializes 11 rows instead of one entity per label — 733 for the
/// unbounded date column, times three copies when looping).
///
/// One buffer slot covers the row that peeks into the drum at a fractional
/// offset; the second keeps a spare neighbour painted through a recycle
/// step.
pub(super) const WHEEL_POOL_BUFFER_SLOTS: usize = 2;

/// Opacity of every wheel row that is not the centred selection
/// (`_kOverAndUnderCenterOpacity` in `picker.dart`).
pub const OVER_AND_UNDER_CENTER_OPACITY: f32 = 0.447;

/// Diameter ratio of the wheel cylinder (`_kDefaultDiameterRatio` in
/// `picker.dart`); the largest visible angle is `asin(1 / diameterRatio)`.
pub const WHEEL_DIAMETER_RATIO: f32 = 1.07;

/// Squeeze of a plain `CupertinoPicker` (`_kSqueeze` in `picker.dart`).
pub const PICKER_SQUEEZE: f32 = 1.45;

/// Squeeze of the date and timer pickers (`_kSqueeze` in `date_picker.dart`).
pub const DATE_TIME_PICKER_SQUEEZE: f32 = 1.25;

/// Magnification of the date and timer pickers (`_kMagnification` in
/// `date_picker.dart`, `2.35 / 2.1`); a plain picker magnifies by `1.0`.
pub const DATE_TIME_PICKER_MAGNIFICATION: f32 = 2.35 / 2.1;

/// Font-size magnification of timer-picker rows over the picker text style.
///
/// `_kTimerPickerMagnification = 34 / 32` in `date_picker.dart:38`,
/// applied by `_textStyleFrom` at `:2721-2727`: the default 21 pt picker
/// style paints timer rows at 22.31 pt.
///
/// Date/timer builds run under `MediaQuery.withNoTextScaling`
/// (`date_picker.dart:1318,1761,2104,2941`), so this factor is fixed and
/// never multiplied by the ambient text scale (re-audit C-05).
pub const TIMER_PICKER_FONT_MAGNIFICATION: f32 = 34.0 / 32.0;

/// Settle tolerance velocity of the exact-landing friction phase.
///
/// In logical pixels per second (`Tolerance.for_dpr(1.0).velocity` =
/// `1 / 0.050` at DPR 1.0, `widgets/scroll_physics.dart:462-468`): the
/// foundation `FrictionSimulation.through` end velocity Flutter's
/// `FixedExtentScrollPhysics` passes (`list_wheel_scroll_view.dart:569`).
pub const WHEEL_SETTLE_TOLERANCE_VELOCITY_PX_PER_SEC: f32 = 20.0;

/// Content-width weights of the date-picker columns.
///
/// In logical-pixel equivalents of Flutter's measured column widths
/// (`date_picker.dart` intrinsic widths + `_kDatePickerPadSize` 12 per
/// column): wide month names and the medium date label dominate, the
/// `:` separator is thin. Column shares are proportional to these
/// weights inside the picker width (Bevy has no measured-text layout
/// at spawn).
pub const DATE_COLUMN_MONTH_WIDTH_DP: f32 = 120.0;
/// Content-width weight of the day-of-month column.
pub const DATE_COLUMN_DAY_WIDTH_DP: f32 = 48.0;
/// Content-width weight of the year column.
pub const DATE_COLUMN_YEAR_WIDTH_DP: f32 = 72.0;
/// Content-width weight of the medium date column.
pub const DATE_COLUMN_DATE_WIDTH_DP: f32 = 160.0;
/// Content-width weight of the hour column.
pub const DATE_COLUMN_HOUR_WIDTH_DP: f32 = 64.0;
/// Content-width weight of the minute column.
pub const DATE_COLUMN_MINUTE_WIDTH_DP: f32 = 64.0;
/// Content-width weight of the AM/PM day-period column.
pub const DATE_COLUMN_DAY_PERIOD_WIDTH_DP: f32 = 56.0;
/// Content-width weight of the `:` separator column.
pub const DATE_COLUMN_SEPARATOR_WIDTH_DP: f32 = 16.0;

/// Content-width weight of one timer-picker column
/// (`_kTimerPickerColumnIntrinsicWidth` 106 + two 4 dp half paddings).
///
/// Retained as the pre-layout fallback when no positive font size is
/// available for measurement (CUP-03).
pub const TIMER_COLUMN_WIDTH_DP: f32 = 114.0;

/// Per-side horizontal padding of one date/time picker column.
///
/// (`_kDatePickerPadSize` 12, `date_picker.dart:27`): every measured
/// column width carries `2 × DATE_PICKER_COLUMN_PAD_DP` of padding
/// inside the picker's layout delegate (`date_picker.dart:93-157`).
pub const DATE_PICKER_COLUMN_PAD_DP: f32 = 12.0;

/// Per-side half-column padding of one timer-picker column
/// (`_kTimerPickerHalfColumnPadding` 4, `date_picker.dart:47`).
pub const TIMER_PICKER_COLUMN_PAD_DP: f32 = 4.0;

/// Gap between a timer picker's centred number and its unit label
/// (`_kTimerPickerLabelPadSize` 6, `date_picker.dart:50`).
pub const TIMER_PICKER_LABEL_PAD_DP: f32 = 6.0;

/// Font size of a timer picker's unit labels in logical pixels
/// (`_kTimerPickerLabelFontSize` 17, `date_picker.dart:51`).
pub const TIMER_PICKER_LABEL_FONT_SIZE_DP: f32 = 17.0;

/// Deterministic advance-width estimate of `text` at `font_size_dp`
/// in logical pixels (CUP-03).
///
/// Bevy cannot shape text at spawn, so the picker column measurement uses
/// a per-character advance model (the same spawn-time strategy as the
/// segmented controls' `approximate_label_intrinsic_width`).
///
/// ASCII letters and digits advance by per-character fractions of
/// the font size (the metrics of the system sans the Cupertino text
/// styles name: wide `W`/`M`/`m`/`w`, narrow `i`/`l`/`1`/`t`), spaces
/// and punctuation are narrower, and every other character
/// (accented, Cyrillic, …) takes a wide advance so longer localized
/// labels measure wider. Letter spacing is not included (callers
/// measuring laid-out rows get it from the layout itself).
///
/// Invalid font sizes yield `0.0`.
#[must_use]
pub fn estimate_picker_text_width(text: &str, font_size_dp: f32) -> f32 {
    if !font_size_dp.is_finite() || font_size_dp <= 0.0 {
        return 0.0;
    }
    let units: f32 = text
        .chars()
        .map(|character| match character {
            ' ' => 0.28,
            ':' | '.' | ',' | '\'' | '’' => 0.32,
            '0' | 'Z' => 0.63,
            '1' => 0.41,
            '2' | 'b' | 'd' | 'g' | 'p' | 'q' => 0.61,
            '3' | '6' | '8' | '9' => 0.62,
            '4' | 'B' | 'T' => 0.65,
            '5' | 'F' | 'h' | 'n' | 'u' => 0.59,
            '7' | 'J' | 'L' | 'c' => 0.57,
            'a' | 'v' | 'y' => 0.56,
            'e' => 0.58,
            'f' => 0.37,
            'i' | 'j' | 'l' => 0.24,
            'k' | 'x' | 'z' => 0.55,
            'm' => 0.88,
            'o' | 'E' => 0.60,
            'r' => 0.38,
            's' => 0.53,
            't' => 0.33,
            'w' => 0.82,
            'A' | 'V' => 0.69,
            'C' => 0.73,
            'D' => 0.72,
            'G' | 'N' => 0.75,
            'H' | 'U' => 0.74,
            'I' => 0.27,
            'K' => 0.67,
            'M' => 0.90,
            'O' | 'Q' => 0.76,
            'P' | 'R' | 'S' => 0.64,
            'W' => 0.99,
            'X' | 'Y' => 0.68,
            _ => 0.66,
        })
        .sum();
    units * font_size_dp
}

/// Widest estimated advance width (logical pixels) over `texts` at
/// `font_size_dp`.
///
/// This is the measured content width of one picker column before its
/// per-column padding (CUP-03, Flutter's
/// `TextPainter.computeMaxIntrinsicWidth` maximum over the column's
/// longest localized labels, `date_picker.dart:614-627`). An empty slice
/// or an invalid font size yields `0.0`.
#[must_use]
pub fn widest_picker_text_width(texts: &[String], font_size_dp: f32) -> f32 {
    texts
        .iter()
        .map(|text| estimate_picker_text_width(text, font_size_dp))
        .fold(0.0, f32::max)
}

/// Lays out measured picker column content widths inside
/// `available_width_dp`.
///
/// Mirrors Flutter's `_DatePickerLayoutDelegate`
/// (`date_picker.dart:110-150`): each column is its content width plus
/// `2 × pad_dp`, and when the padded columns leave room to spare the
/// remaining width is split equally between the first and the last
/// column (a single column takes the whole width). Columns never shrink
/// below `0`; an invalid available width returns the padded widths
/// unchanged.
#[must_use]
pub fn distribute_picker_column_widths(
    content_widths: &[f32],
    available_width_dp: f32,
    pad_dp: f32,
) -> Vec<f32> {
    let pad = positive_or(pad_dp, 0.0);
    let mut widths: Vec<f32> = content_widths
        .iter()
        .map(|width| {
            let content = if width.is_finite() && *width > 0.0 {
                *width
            } else {
                0.0
            };
            pad.mul_add(2.0, content)
        })
        .collect();
    if widths.is_empty() || !available_width_dp.is_finite() || available_width_dp <= 0.0 {
        return widths;
    }
    if widths.len() == 1 {
        widths[0] = available_width_dp;
        return widths;
    }
    let total: f32 = widths.iter().sum();
    let extra = (available_width_dp - total) / 2.0;
    widths[0] = (widths[0] + extra).max(0.0);
    let last = widths.len() - 1;
    widths[last] = (widths[last] + extra).max(0.0);
    widths
}

/// Horizontal margin of the selection overlay in logical pixels.
pub const SELECTION_OVERLAY_HORIZONTAL_MARGIN: f32 = 9.0;

/// Corner radius of the selection overlay in logical pixels.
pub const SELECTION_OVERLAY_RADIUS: f32 = 8.0;

/// Reference width of a date picker in logical pixels (`_kPickerWidth`).
pub const DATE_PICKER_WIDTH: f32 = 320.0;

/// Reference height of a date or timer picker in logical pixels
/// (`_kPickerHeight`).
pub const DATE_PICKER_HEIGHT: f32 = 216.0;

/// Reference width of the three-column timer picker.
///
/// Flutter pads each column to `_kTimerPickerColumnIntrinsicWidth` (106) plus
/// two half-column paddings (4 each): `3 * (106 + 8) = 342` in `hms` mode.
pub const TIMER_PICKER_HMS_WIDTH: f32 = 342.0;

/// Legacy half-width of the medium date column's `±3660` days window
/// around the initial date (WP-12 C29).
///
/// CUP-14 removed that window from the column itself: the medium column
/// now spans only `[minimum, maximum]` (or the full representable range
/// when unbounded), with labels generated lazily per pool slot like
/// Flutter's builder (`date_picker.dart:877-898`).
///
/// The constant survives as the predicate settle-scan bound in
/// `date_logic.rs` and for source compatibility; it no longer caps any
/// column.
pub const DATE_COLUMN_UNBOUNDED_DAYS: i64 = 3660;

/// Exponential friction applied to wheel momentum, in `1/s`.
///
/// Retained for source compatibility (WP-3): the wheel's projection now
/// runs through the foundation `FixedExtentSnap`, which projects with
/// the iOS parent-ballistic friction drag `0.135`
/// (`FrictionSimulation.final_x`, Flutter
/// `widgets/list_wheel_scroll_view.dart:517-529`) instead of this older
/// local decay.
///
/// Kept so existing hosts reading the constant keep compiling; it no
/// longer drives wheel motion.
pub const WHEEL_MOMENTUM_FRICTION: f32 = 8.0;

/// Default perspective of the simplified cylindrical paint projection.
///
/// Flutter `RenderListWheelViewport.defaultPerspective = 0.003`
/// (`rendering/list_wheel_viewport.dart:193`): the `w`-divide strength
/// of `MatrixUtils.createCylindricalProjectionTransform`. Bevy's
/// `UiTransform` has no true perspective axis, so WP-3 applies it as a
/// parameter of the simplified projection (see `wheel_paint.rs`).
pub const WHEEL_PERSPECTIVE: f32 = 0.003;

/// Mass of Flutter's default scroll spring (`ScrollPhysics.spring`:
/// `SpringDescription.withDampingRatio(mass: 0.5, stiffness: 100, ratio: 1.1)`),
/// used for the wheel settle phase.
pub const WHEEL_SPRING_MASS: f32 = 0.5;

/// Stiffness of Flutter's default scroll spring (see [`WHEEL_SPRING_MASS`]).
pub const WHEEL_SPRING_STIFFNESS: f32 = 100.0;

/// Damping of Flutter's default scroll spring: `ratio * 2 * sqrt(k * m)` with
/// ratio `1.1`, i.e. `1.1 * 2 * sqrt(100 * 0.5)`.
pub const WHEEL_SPRING_DAMPING: f32 = 15.556_349;

/// Effective stiffness handed to the unit-mass spring integrator
/// (`k / m = 100 / 0.5`).
pub const WHEEL_SPRING_EFFECTIVE_STIFFNESS: f32 = WHEEL_SPRING_STIFFNESS / WHEEL_SPRING_MASS;

/// Effective damping handed to the unit-mass spring integrator
/// (`c / m = 15.556349 / 0.5`).
pub const WHEEL_SPRING_EFFECTIVE_DAMPING: f32 = WHEEL_SPRING_DAMPING / WHEEL_SPRING_MASS;

/// Ballistic velocity (items/s) at which the wheel hands over from the
/// friction phase to the spring settle phase.
pub const WHEEL_SPRING_HANDOFF_VELOCITY: f32 = 1.0;

/// Duration of the tap-to-item scroll animation in seconds
/// (`_kCupertinoPickerTapToScrollDuration`, `cupertino/picker.dart`).
pub const WHEEL_TAP_TO_ITEM_DURATION_SECS: f32 = 0.300;

/// Duration of a programmatic date/time column scroll in seconds
/// (`date_picker.dart` `animateToItem(... duration: 200 ms)`).
pub const DATE_COLUMN_SCROLL_DURATION_SECS: f32 = 0.200;

/// Duration of the AM/PM (meridiem) column scroll in seconds
/// (`date_picker.dart` `animateToItem(... duration: 300 ms, curve: easeOut)`).
pub const MERIDIEM_SCROLL_DURATION_SECS: f32 = 0.300;

/// When a wheel reports a selection change (`picker.dart:191-199`,
/// `ChangeReportingBehavior`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CupertinoChangeReportingBehavior {
    /// Report every index change as the wheel crosses it (Flutter's
    /// default `onScrollUpdate`; the historical Bevy behaviour).
    #[default]
    OnScrollUpdate,
    /// Report only once, when the wheel settles (Flutter's
    /// `onScrollEnd`).
    OnScrollEnd,
}

/// Motion phase of a `CupertinoWheelState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CupertinoWheelMotionPhase {
    /// At rest on an item (or held mid-drag by the pointer).
    #[default]
    Idle,
    /// Exponential-friction ballistic flight toward the projected landing.
    Ballistic,
    /// Foundation friction simulation landing exactly on the settling
    /// item (Flutter scenario 5: settling item != current item).
    FrictionSettle,
    /// Damped-spring settle onto the projected nearest item.
    SpringSettle,
    /// Timed (tap-to-item / programmatic column) scroll.
    TimedScroll,
}

/// Velocity magnitude below which wheel momentum is considered settled, in
/// items per second.
pub const WHEEL_STOP_VELOCITY: f32 = 0.05;

/// Release velocity below which a drag snaps instead of flinging, in items per
/// second.
pub const WHEEL_MIN_FLING_VELOCITY: f32 = 0.2;

/// Upper bound for a recorded pointer velocity, in logical pixels per second.
pub const WHEEL_MAX_VELOCITY_PX_PER_SEC: f32 = 6_000.0;

/// Longest timestep integrated by [`CupertinoWheelState::tick`], in seconds.
pub(super) const WHEEL_MAX_DT_SECS: f32 = 0.1;

/// Maximum countdown duration of a timer picker (`23:59:59`), in seconds.
pub const MAX_TIMER_DURATION_SECS: u32 = 86_399;

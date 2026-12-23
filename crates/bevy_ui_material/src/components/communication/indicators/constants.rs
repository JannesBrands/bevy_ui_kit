//! Status indicators: badges, progress, and loading.

use std::f32::consts::TAU;

use crate::foundations::color::SemanticToken;
use crate::foundations::shape::MorphShapeId;

/// Maximum number of user-visible characters in a truncated badge label.
///
/// The limit includes the trailing `+` of an overflowing count such as
/// `999+`. It only applies to the count path and to
/// [`truncate_badge_label`](super::truncate_badge_label); a large badge label
/// created with `Md3Badge::large` is shown verbatim, like Flutter's arbitrary
/// label widget (`badge.dart:159-162`).
pub const MAX_BADGE_LABEL_CHARS: usize = 4;

/// Diameter of a small dot badge in device-independent pixels.
pub const SMALL_BADGE_DIAMETER_DP: f32 = 6.0;

/// Minimum edge length of a large badge in device-independent pixels.
pub const LARGE_BADGE_SIZE_DP: f32 = 16.0;

/// Horizontal and vertical offset of a large badge from the top-end corner.
pub(super) const LARGE_BADGE_OFFSET_DP: f32 = 4.0;

/// Vertical offset compensation of Flutter's `_RenderBadge`.
///
/// `Badge.build` adds `const Offset(0, 8)` to the configured offset before the
/// render object subtracts half the label height, keeping the pre-PR-146853
/// placement stable.
pub(super) const BADGE_OFFSET_Y_COMPENSATION_DP: f32 = 8.0;

/// Default `maxCount` of a count badge.
///
/// Counts above this value render as `999+`, matching Flutter's
/// `Badge.count` default.
pub const DEFAULT_BADGE_MAX_COUNT: u32 = 999;

/// Diameter of a circular progress indicator in device-independent pixels
/// under Flutter's 2023 style.
///
/// Flutter's 2023 defaults use a `36 × 36 dp` box for both determinate and
/// indeterminate rings (`progress_indicator.dart:1552`).
pub const CIRCULAR_PROGRESS_SIZE_DP: f32 = 36.0;

/// Diameter of a circular progress indicator in device-independent pixels
/// under Flutter's post-2023 (2024) style.
///
/// The 2024 defaults raise the ring box to `40 × 40 dp`
/// (`progress_indicator.dart:1599-1602`); selecting the post-2023 style
/// derives this size unless a host sets an explicit diameter.
pub const CIRCULAR_PROGRESS_SIZE_2024_DP: f32 = 40.0;

/// Circular track padding of the post-2023 style in device-independent
/// pixels.
///
/// Flutter wraps the post-2023 ring box in `EdgeInsets.all(4.0)`
/// (`circularTrackPadding`, `progress_indicator.dart:1608`), so the painted
/// ring box stays 40 dp inside a 48 dp footprint. The 2023 style paints no
/// padding.
pub const CIRCULAR_TRACK_PADDING_2024_DP: f32 = 4.0;

/// Default linear track corner radius of the post-2023 style in
/// device-independent pixels.
///
/// The 2024 defaults round the 4 dp linear track by `4.0 / 2`
/// (`progress_indicator.dart:1627`); the 2023 style has no border radius
/// (`null`, drawn as a plain rectangle).
pub const LINEAR_TRACK_RADIUS_2024_DP: f32 = 2.0;

/// Value fraction at which the linear track gap is fully ramped in.
///
/// Flutter ramps the gap linearly over the first 1 % of the value
/// (`_kTrackGapRampDownThreshold`, `progress_indicator.dart:30,256-260`).
pub const TRACK_GAP_RAMP_THRESHOLD: f32 = 0.01;

/// Stroke width of a circular progress indicator in device-independent pixels.
pub const CIRCULAR_PROGRESS_STROKE_DP: f32 = 4.0;

/// Default height of a progress indicator track in device-independent pixels.
pub const DEFAULT_TRACK_HEIGHT_DP: f32 = 4.0;

/// Smallest accepted progress track height in device-independent pixels.
pub const MIN_TRACK_HEIGHT_DP: f32 = 1.0;

/// Former largest accepted progress track height in device-independent pixels.
///
/// Deprecated: Flutter only asserts a positive `minHeight` and imposes no
/// upper bound (`progress_indicator.dart:433-438`), so track heights above
/// 24 dp are now accepted as-is. The constant stays for API compatibility;
/// new code should not clamp against it.
pub const MAX_TRACK_HEIGHT_DP: f32 = 24.0;

/// Default track gap of the post-2023 progress indicators in `dp`.
///
/// Flutter's M3 (2024) defaults use a `4.0` gap for both the linear track
/// gap and the circular track gap (`progress_indicator.dart:1605,1636`); the
/// 2023 style disables the gap entirely.
pub const DEFAULT_TRACK_GAP_DP: f32 = 4.0;

/// Duration of one full indeterminate linear progress cycle in seconds.
///
/// The linear variant uses Material's `_kIndeterminateLinearDuration` of
/// `1800 ms` (`progress_indicator.dart:23`). The circular variant uses its own
/// [`CIRCULAR_INDETERMINATE_DURATION_SECS`] cycle.
pub const INDETERMINATE_DURATION_SECS: f32 = 1.8;

/// Duration of one full indeterminate circular cycle in seconds.
///
/// Flutter composes the circular animation from three `SawTooth` curves over
/// `_kIndeterminateCircularDuration = 1333 * 2222 ms`
/// (`progress_indicator.dart:26`): the head and tail sweeps repeat every
/// `1333 ms`, the arc offset every `1333 ms`, and the rotation every
/// `2222 ms`.
///
/// The head grows over the first half of this cycle and the tail catches up
/// over the second half, while the arc keeps rotating.
pub const CIRCULAR_INDETERMINATE_DURATION_SECS: f32 = 1.333;

/// Duration of one full clockwise rotation of the indeterminate arc in seconds.
///
/// This is `_kIndeterminateCircularDuration / _rotationCount`
/// (`1333 * 2222 ms / 1333 = 2222 ms`), matching Flutter's
/// `_rotationTween` (`progress_indicator.dart:1067`).
pub const CIRCULAR_INDETERMINATE_ROTATION_SECS: f32 =
    CIRCULAR_INDETERMINATE_DURATION_SECS * 2222.0 / 1333.0;

/// Duration of one full wavy-track phase cycle in seconds.
pub const WAVE_DURATION_SECS: f32 = 1.8;

/// Default wavelength of the Expressive wavy track in `dp`.
pub const WAVE_WAVELENGTH_DP: f32 = 24.0;

/// Default diameter of one wavy-track dot in `dp`.
pub const WAVE_DOT_DIAMETER_DP: f32 = 4.0;

/// Duration of one full indeterminate wavy fill sweep in seconds.
///
/// The Flutter gallery reference runs one `1800 ms` controller cycle
/// for the wave phase and maps it onto the fill with
/// `(controller * 1800 / 1400) % 1.0`, so inside each controller cycle the
/// active portion sweeps `0.0..1.0` over the first `1400 ms` and restarts
/// (linear sawtooth, no reverse), repeating with the `1800 ms` cycle.
pub const WAVE_INDETERMINATE_FILL_DURATION_SECS: f32 = 1.4;

/// Diameter of the thicker wavy head dot in `dp`.
///
/// The Flutter gallery reference paints `4 dp` track dots with a `5 × 5 dp`
/// circle centred on the sine path at the current value.
pub const WAVE_HEAD_DOT_DIAMETER_DP: f32 = 5.0;

/// The four-colour cycle of an indeterminate circular indicator.
///
/// The M3 Expressive "four-colour" spinner walks the active arc through
/// `primary → primary-container → tertiary → tertiary-container`. It applies
/// only to the circular, indeterminate, flat variant; the crate treats the
/// flag as a no-op for every other combination, matching the reference
/// implementation.
pub const FOUR_COLOR_TOKENS: [SemanticToken; 4] = [
    SemanticToken::Primary,
    SemanticToken::PrimaryContainer,
    SemanticToken::Tertiary,
    SemanticToken::TertiaryContainer,
];

/// Revolution period of the Expressive loading orb in seconds.
///
/// Flutter has no SDK loading-indicator widget to copy (the Expressive loader
/// is an internal Material component), so the orb rotation aligns with
/// the circular indeterminate revolution the crate already reproduces
/// exactly: one full turn per [`CIRCULAR_INDETERMINATE_ROTATION_SECS`]
/// (`2222 ms`, `_kIndeterminateCircularDuration / _rotationCount`).
///
/// The `450 ms` shape-morph step (`SHAPE_MORPH_DURATION_SECS` in
/// `crate::effects::shape_morph`) is unchanged; only the continuous orb
/// rotation adopts the circular period, replacing the previously invented
/// `2.5 rad/s`. The gallery preview in `examples/gallery.rs` still hardcodes
/// `2.5 rad/s` and is outside this change's edit scope.
pub const LOADING_ORB_ROTATION_PERIOD_SECS: f32 = CIRCULAR_INDETERMINATE_ROTATION_SECS;

/// Angular speed of the Expressive loading orb in radians per second:
/// one revolution per [`LOADING_ORB_ROTATION_PERIOD_SECS`].
pub const LOADING_ORB_ROTATION_SPEED_RAD_PER_SEC: f32 = TAU / LOADING_ORB_ROTATION_PERIOD_SECS;

/// Outer diameter of the painted loading orb in device-independent pixels.
///
/// The Flutter gallery specimen lays the SDK ring out on a `24.5 dp` box with a
/// `3.5 dp` centred stroke so the outermost edge spans `28 dp`.
pub const LOADING_ORB_SIZE_DP: f32 = 28.0;

/// Stroke width of the painted loading orb in device-independent pixels
/// (`_LoadingArc._stroke`).
pub const LOADING_ORB_STROKE_DP: f32 = 3.5;

/// Centreline radius of the loading orb in device-independent pixels:
/// `(28 - 3.5) / 2`, matching the tick layout of the circular progress ring.
pub const LOADING_ORB_CENTRELINE_RADIUS_DP: f32 =
    (LOADING_ORB_SIZE_DP - LOADING_ORB_STROKE_DP) * 0.5;

/// Cycle of shapes used by an active loading indicator.
///
/// The morph retargets to the next entry every time the current morph
/// completes, which produces the continuous Expressive shape rotation.
pub const LOADING_SHAPE_CYCLE: [MorphShapeId; 3] = [
    MorphShapeId::Circle,
    MorphShapeId::Cookie6Sided,
    MorphShapeId::Clover4Leaf,
];

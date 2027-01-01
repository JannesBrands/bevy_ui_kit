//! Shared constants and dialog scaffolding for the date and time pickers.

use super::date_state::{Md3DatePickerMode, Md3DatePickerSelection};
use super::time_state::Md3TimePickerMode;
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::events::Md3Date;
use crate::core::interaction::Md3InteractionState;
use crate::core::states::Md3Disabled;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::component_themes_more::Md3TimePickerThemeData;
use crate::foundations::motion::sample_cubic;
use crate::foundations::state_layer::{StateLayerTokens, disabled_color};
use crate::foundations::theme::{Md3Theme, ThemeTextColor};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy::ecs::change_detection::Mut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::EntityEvent;
use bevy::prelude::{Color, TextColor};
use bevy::text::{Justify, TextLayout};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, FlexDirection, InteractionDisabled, JustifyContent,
    Node, UiRect, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_foundation::numeric::positive_or;

/// Number of cells in the six-week date picker grid.
pub const DATE_PICKER_GRID_CELLS: usize = 42;

/// Number of years on one year-grid page: the grid, the paging
/// chevrons, and the decade bounds all step by this one page size.
pub(super) const DATE_PICKER_YEAR_PAGE_YEARS: i32 = 10;

/// Width of a date picker surface in logical pixels.
///
/// 368 dp leaves 342 dp of content, which is what Flutter's `CalendarDatePicker`
/// needs to lay out its seven day columns next to the 12 dp surface padding.
pub const DATE_PICKER_WIDTH_DP: f32 = 368.0;

/// Edge length of one selectable day circle in logical pixels.
///
/// Flutter's calendar grid uses 42 dp rows in landscape (`_dayPickerRowHeightM2`)
/// and clips the selection circle to the row height, so the circle is 42 dp even
/// though a column is 46.57 dp wide.
pub const DATE_PICKER_CELL_DP: f32 = 42.0;

/// Height of the calendar header row in logical pixels
/// (`_subHeaderHeight` in Flutter's `calendar_date_picker.dart`).
pub(super) const DATE_PICKER_HEADER_DP: f32 = 52.0;

/// Height of one calendar grid row in logical pixels (`_dayPickerRowHeightM2`
/// for the landscape gallery viewport).
pub(super) const DATE_PICKER_ROW_DP: f32 = 42.0;

/// Horizontal padding of the calendar grid in logical pixels.
///
/// Flutter uses 8 dp in landscape (`_monthPickerHorizontalPaddingOther`); the
/// reference capture viewport is 1280x900, so the calendar renders landscape.
pub(super) const DATE_PICKER_GRID_PAD_DP: f32 = 8.0;

/// Width of one calendar column as a percentage of the grid width.
///
/// Seven columns fill the 326 dp grid that remains inside the 342 dp calendar
/// area, so a column is 46.5714 dp wide like Flutter's `GridView` tiles.
pub(super) const DATE_PICKER_COLUMN_PERCENT: f32 = 100.0 / 7.0;

/// Side length of the square icon buttons in the calendar header.
pub(super) const DATE_PICKER_NAV_DP: f32 = 48.0;

/// Edge length of the header icons in logical pixels.
pub(super) const DATE_PICKER_ICON_DP: f32 = 24.0;

/// Emitted when a date or time picker's `Cancel` action restores the last
/// confirmed value.
///
/// Flutter's `showDatePicker`/`showTimePicker` return `null` on cancel and the
/// host keeps its previous value. The crate's pickers are embedded surfaces
/// with live state, so `Cancel` snaps back to the snapshot taken at spawn or by
/// the last `OK` (`date_picker.dart` `DatePickerDialog`, `time_picker.dart`
/// `TimePickerDialog`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3PickerCancelled {
    /// The picker whose pending value was discarded.
    pub entity: Entity,
}

/// Emitted when a day tap (or a valid typed commit) changes a date picker's
/// pending selection.
///
/// Mirrors Flutter's `CalendarDatePicker.onDateChanged`
/// (`calendar_date_picker.dart` `_handleDayChanged`), which fires on every
/// day tap in docked and dialog-internal calendars alike. This is the
/// *pending-change* signal: it fires immediately, before any confirmation.
/// The confirmed result is still reported separately through
/// [`Md3DatePicked`](crate::core::events::Md3DatePicked) when the `OK`
/// action confirms the pending selection (the Bevy equivalent of the
/// `showDatePicker` future completing), and `Cancel` restores the last
/// confirmed snapshot without emitting this event.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3DateChanged {
    /// The date picker whose selection changed.
    pub entity: Entity,
    /// The new pending start date (or the single date for single-date pickers).
    pub start: Md3Date,
    /// The new pending range end, if the picker holds a range.
    pub end: Option<Md3Date>,
}

/// Content container of a spawned date picker (md-inputs WP-10/DP3):
/// wraps the subtree that rebuilds when the presentation changes
/// (mode, input toggle, year grid). The recorded key is the last
/// spawned presentation; the frame sync compares it against the live
/// state and respawns the content on mismatch.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DatePickerContent {
    /// Owning date picker entity.
    pub(super) owner: Entity,
    /// Mode the current content was spawned for.
    pub(super) mode: Md3DatePickerMode,
    /// Whether the input presentation was active at spawn.
    pub(super) input_active: bool,
    /// Whether the year grid was showing at spawn.
    pub(super) show_years: bool,
    /// Decade page of the year grid at spawn (chevron paging in year
    /// mode changes only this key and must still rebuild the grid).
    pub(super) decade: i32,
}

/// Last confirmed date selection, restored by `Cancel`.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub(super) struct Md3DatePickerCommitted {
    pub(super) selection: Md3DatePickerSelection,
    pub(super) visible_year: i32,
    pub(super) visible_month: u8,
}

/// `Cancel` action of a spawned date picker.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3DateCancel {
    pub(super) picker: Entity,
}

/// Last confirmed time, restored by `Cancel`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimePickerCommitted {
    pub(super) hour: u8,
    pub(super) minute: u8,
    /// Whether a value was set at the last confirmation (WP-11/TP4
    /// empty-initial restore).
    pub(super) value_set: bool,
}

/// Content container of a spawned time picker (md-inputs WP-11/TP2):
/// wraps the mode-dependent body (dial vs. input, portrait vs.
/// landscape) that rebuilds on presentation changes. The recorded
/// key mirrors the last spawned presentation.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimePickerContent {
    /// Owning time picker entity.
    pub(super) owner: Entity,
    /// Whether the input presentation was spawned.
    pub(super) input_active: bool,
    /// Whether the landscape dialog layout was spawned.
    pub(super) landscape: bool,
}

/// `Cancel` action of a spawned time picker.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TimeCancel {
    pub(super) picker: Entity,
}

/// Material Icons glyph of the previous-month chevron.
pub(super) const CHEVRON_LEFT_GLYPH: &str = "\u{E5CB}";

/// Material Icons glyph of the next-month chevron.
pub(super) const CHEVRON_RIGHT_GLYPH: &str = "\u{E5CC}";

/// Material Icons glyph of the year-toggle caret.
pub(super) const ARROW_DROP_DOWN_GLYPH: &str = "\u{E5C5}";

/// Diameter of the circular time-picker dial in logical pixels.
pub(super) const TIME_DIAL_DIAMETER_DP: f32 = 256.0;

/// Radius on which the outer hour digits of the dial are placed.
pub(super) const TIME_DIAL_RADIUS_DP: f32 = 100.0;

/// Radius of the inner ring used by the 24-hour dial: the outer label
/// radius minus Flutter's `_kTimePickerInnerDialOffset` (28) from the
/// 100 dp outer ring (`time_picker.dart:1043-1049`), landing at 72 dp.
pub(super) const TIME_DIAL_INNER_RADIUS_DP: f32 = 72.0;

/// Radius threshold that separates the outer and inner 24-hour rings.
///
/// The M3 double ring places `00..=11` outside and `12..=23` inside; a click
/// closer to the centre than the midpoint of both rings (86 dp) picks the
/// inner hour.
pub(super) const TIME_DIAL_INNER_THRESHOLD_DP: f32 =
    f32::midpoint(TIME_DIAL_RADIUS_DP, TIME_DIAL_INNER_RADIUS_DP);

/// Width of the radial hand drawn from the dial centre to the active value
/// (`handWidth` is `Size(2, infinity).width`, `time_picker.dart:3743`).
pub(super) const TIME_DIAL_HAND_WIDTH_DP: f32 = 2.0;

/// Minute markers shown on the minute dial, in minutes.
pub(super) const TIME_DIAL_MINUTE_STEP: u8 = 5;

/// Edge length of one dial digit node: Flutter's painter draws the
/// selected marker with `dotRadius` 24 dp (`time_picker.dart`
/// `_TimePickerDefaultsM3`, `Size.square(48) / 2`), so the circle is
/// 48 dp across in the portrait dial as well (md-inputs WP-9/TP3).
pub(super) const TIME_DIAL_DIGIT_DP: f32 = 48.0;

/// Diameter of the dot in the middle of the dial.
pub(super) const TIME_DIAL_CENTER_DOT_DP: f32 = 8.0;

/// Duration of the picker dialog size animation.
///
/// Flutter wraps both dialogs in an `AnimatedContainer` with
/// `_dialogSizeAnimationDuration = 200 ms` on `Curves.easeIn`
/// (`date_picker.dart:51,756-760`; `time_picker.dart:43,2694-2695`).
pub(super) const PICKER_CONTAINER_SECS: f32 = 0.2;

/// Duration of one month page slide in the calendar.
///
/// Flutter pages months with `_monthScrollDuration = 200 ms` on
/// `Curves.ease` (`calendar_date_picker.dart:29,748-765`;
/// `date_picker.dart:1947`).
pub(super) const MONTH_SLIDE_SECS: f32 = 0.2;

/// Duration of the time dial hand animation between stops.
///
/// Flutter tweens the dial angle and radius over `_kDialAnimateDuration =
/// 200 ms` on `standardEasing` (`time_picker.dart:44,1162-1171`), where
/// `standardEasing` is `Curves.fastOutSlowIn` (`material/curves.dart:22`).
pub(super) const DIAL_HAND_SECS: f32 = 0.2;

/// Flutter `Curves.easeIn` (`curves.dart:1527`).
pub(super) const FLUTTER_EASE_IN: [f32; 4] = [0.42, 0.0, 1.0, 1.0];

// Flutter `Curves.ease` (`curves.dart:1520`) and `Curves.fastOutSlowIn`
// (`standardEasing`, `curves.dart:1865`) are sampled via the canonical
// foundation `EasingCurve::Ease` / `EasingCurve::FastOutSlowIn` (points:
// `crate::foundations::motion::EASE` / `FAST_OUT_SLOW_IN`) at the call
// sites in `date_visuals` / `time_visuals`.

/// Settled height of the calendar presentation of a date picker in logical
/// pixels (padding + header + weekday row + six week rows + actions).
pub(super) const DATE_PICKER_CALENDAR_HEIGHT_DP: f32 = 440.0;

/// Settled height of the text-input presentation of a date picker.
pub(super) const DATE_PICKER_INPUT_HEIGHT_DP: f32 = 320.0;

/// Settled height of the dial presentation of a time picker in logical
/// pixels (padding + headline + 256 dp dial + actions).
pub(super) const TIME_PICKER_DIAL_HEIGHT_DP: f32 = 392.0;

/// Settled height of the input/scroll presentation of a time picker.
pub(super) const TIME_PICKER_INPUT_HEIGHT_DP: f32 = 256.0;

/// Width of the landscape time-picker dialog content in logical pixels
/// (`_kTimePickerLandscapeSize.width`, `time_picker.dart:2409`).
pub(super) const TIME_DIALOG_WIDTH_DP: f32 = 524.0;

/// Height of the landscape time-picker dialog content in logical pixels
/// (`_kTimePickerLandscapeSize.height`, `time_picker.dart:2409`).
pub(super) const TIME_DIALOG_HEIGHT_DP: f32 = 342.0;

/// Width of the landscape dial header column in logical pixels
/// (`_kTimePickerHeaderLandscapeWidth`, `time_picker.dart:48`).
pub(super) const TIME_DIALOG_HEADER_WIDTH_DP: f32 = 216.0;

/// Start padding before the landscape dial in logical pixels
/// (`EdgeInsetsDirectional.only(start: 64)` for landscape dials,
/// `time_picker.dart:3028`).
pub(super) const TIME_DIALOG_DIAL_PADDING_START_DP: f32 = 64.0;

/// Edge length of the landscape dial box in logical pixels: the 256 dp dial
/// (`dialSize`, `time_picker.dart:3737`) constrained by the 308 dp dial area
/// (`524 - 216`) minus its 64 dp start padding.
pub(super) const TIME_DIALOG_DIAL_DP: f32 = 244.0;

/// Radius on which the landscape dial labels sit in logical pixels: the dial
/// radius minus `_kTimePickerDialPadding` 28 (`time_picker.dart:51,1043-1044`).
pub(super) const TIME_DIALOG_DIAL_RADIUS_DP: f32 = 94.0;

/// Radius of the landscape dial's inner 24-hour ring in logical pixels: the
/// label radius minus `_kTimePickerInnerDialOffset` 28
/// (`time_picker.dart:49,1049`).
pub(super) const TIME_DIALOG_DIAL_INNER_RADIUS_DP: f32 = 66.0;

/// Diameter of the selected landscape dial marker in logical pixels
/// (`dotRadius` is `48 / 2`, `time_picker.dart:3748`).
pub(super) const TIME_DIALOG_DIGIT_DP: f32 = 48.0;

/// Width of the landscape dial hand in logical pixels (`handWidth` is
/// `Size(2, infinity).width`, `time_picker.dart:3743`).
pub(super) const TIME_DIALOG_HAND_WIDTH_DP: f32 = 2.0;

/// Height of one landscape hour/minute field in logical pixels
/// (md-inputs WP-11/TP4 landscape tile height 72; the portrait dial
/// and input tiles are 80 tall).
pub(super) const TIME_DIALOG_FIELD_HEIGHT_DP: f32 = 72.0;

/// Width of the landscape `HH`/`MM` separator column in logical pixels
/// (24 dp beside the 216 dp header fields, `time_picker.dart:524-530`).
pub(super) const TIME_DIALOG_SEPARATOR_WIDTH_DP: f32 = 24.0;

/// Height of the landscape day-period segment buttons in logical pixels
/// (`dayPeriodLandscapeSize` is `Size(216, 38)`, `time_picker.dart:3682`).
pub(super) const TIME_DIALOG_PERIOD_HEIGHT_DP: f32 = 38.0;

/// Height of the landscape day-period row in logical pixels: the 38 dp
/// buttons padded to the 48 dp minimum interactive dimension
/// (`time_picker.dart:714-718`).
pub(super) const TIME_DIALOG_PERIOD_ROW_DP: f32 = 48.0;

/// Vertical gap between the landscape fields row and the day-period row in
/// logical pixels: `max(0, 16 - minInteractiveVerticalPadding / 2)` with a
/// 10 dp padding adjustment (`time_picker.dart:337`).
pub(super) const TIME_DIALOG_HEADER_GAP_DP: f32 = 11.0;

/// Horizontal travel of one month page slide in logical pixels: the day
/// grid width inside the 368 dp date-picker surface.
pub(super) const DATE_GRID_PAGE_WIDTH_DP: f32 = 328.0;

/// Returns the settled container height for a time-picker mode,
/// scaled by `text_scale` (the caller-clamped time-dialog factor,
/// md-inputs WP-11/T19): the height animation targets grow with the
/// dialog surface instead of snapping back to the unscaled heights.
pub(super) const fn time_picker_mode_height(mode: Md3TimePickerMode, text_scale: f32) -> f32 {
    let base = match mode {
        Md3TimePickerMode::Dial | Md3TimePickerMode::Scroll | Md3TimePickerMode::DialOnly => {
            TIME_PICKER_DIAL_HEIGHT_DP
        }
        Md3TimePickerMode::Input | Md3TimePickerMode::InputOnly => TIME_PICKER_INPUT_HEIGHT_DP,
    };
    base * positive_or(text_scale, 1.0)
}

/// Orientation of a picker dialog surface (md-inputs WP-9/X4).
///
/// Resolved at spawn from the viewport size (width greater than height
/// is landscape) unless the builder overrides it. [`Self::Unknown`]
/// means no usable viewport snapshot exists (headless hosts, zero
/// sizes): spawns then keep the legacy measures so existing gallery
/// snapshots stay stable.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3PickerDialogOrientation {
    /// Tall surface (height at least the width).
    Portrait,
    /// Wide surface (width greater than the height).
    Landscape,
    /// No viewport snapshot; legacy measures apply.
    #[default]
    Unknown,
}

impl Md3PickerDialogOrientation {
    /// Resolves the orientation for a viewport size in logical pixels.
    ///
    /// Zero, negative, or non-finite dimensions stay
    /// [`Self::Unknown`]; otherwise width greater than height is
    /// landscape and everything else is portrait.
    #[must_use]
    pub fn from_viewport(viewport: Option<(f32, f32)>) -> Self {
        match viewport {
            Some((width, height))
                if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 =>
            {
                if width > height {
                    Self::Landscape
                } else {
                    Self::Portrait
                }
            }
            _ => Self::Unknown,
        }
    }

    /// Returns `true` for the landscape dialog geometry.
    #[must_use]
    pub const fn is_landscape(self) -> bool {
        matches!(self, Self::Landscape)
    }
}

/// Legacy date-dialog size used when no orientation is known: the
/// long-standing 368 dp surface width with the calendar/input heights.
const DATE_DIALOG_LEGACY_SIZE_DP: (f32, f32) =
    (DATE_PICKER_WIDTH_DP, DATE_PICKER_CALENDAR_HEIGHT_DP);
/// Legacy time-dialog size used when no orientation is known.
const TIME_DIALOG_LEGACY_SIZE_DP: (f32, f32) = (328.0, TIME_PICKER_DIAL_HEIGHT_DP);

/// Maximum text-scale factor for single-date dialogs (`_kMaxTextScaleFactor`
/// in Flutter's `date_picker.dart:60`): 3.0 on mobile phones.
pub(super) const DATE_DIALOG_MAX_TEXT_SCALE: f32 = 3.0;
/// Maximum text-scale factor for date-range dialogs
/// (`_kMaxRangeTextScaleFactor`, `date_picker.dart:63`): 1.3.
pub(super) const DATE_RANGE_DIALOG_MAX_TEXT_SCALE: f32 = 1.3;
/// Maximum text-scale factor for the time-picker dialog height
/// (`time_picker.dart:2541-2543`, clamped at 1.1).
pub(super) const TIME_DIALOG_MAX_TEXT_SCALE: f32 = 1.1;

/// Fallback surface for a range calendar dialog when no viewport snapshot
/// exists (md-inputs WP-10/DP3 legacy 720×560). Flutter's range calendar is
/// full-screen (`MediaQuery.sizeOf`, `date_picker.dart:1666`), so the
/// fallback only stands in for the unknown screen size and is not scaled:
/// the surface size is screen-driven, not text-driven.
const DATE_RANGE_CALENDAR_FALLBACK_DP: (f32, f32) = (720.0, 560.0);

/// Which Flutter dialog surface a date geometry request describes
/// (md-inputs WP-11/T21): single-date dialog, full-screen range calendar,
/// or range input dialog with its fixed table sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Md3DateDialogKind {
    /// Single-date dialog (or a docked range surface, which keeps the
    /// legacy inline measures).
    Single,
    /// Modal range picker in its calendar presentation: fills the
    /// viewport with zero inset (`date_picker.dart:1666-1667`).
    RangeCalendar,
    /// Modal range picker in its input presentation: 328×270 portrait /
    /// 496×164 landscape (`date_picker.dart:50,1740-1742`).
    RangeInput,
}

impl Md3DateDialogKind {
    /// Derives the dialog kind from a picker's mode, selection, and
    /// active presentation. Only modal range pickers get a range kind;
    /// everything else (including docked ranges) stays [`Self::Single`]
    /// so the legacy inline measures apply unchanged.
    #[must_use]
    pub(super) const fn from_selection(
        mode: Md3DatePickerMode,
        selection: Md3DatePickerSelection,
        input_active: bool,
    ) -> Self {
        let is_range = matches!(selection, Md3DatePickerSelection::Range(..));
        if is_range && mode.is_modal() {
            if input_active {
                Self::RangeInput
            } else {
                Self::RangeCalendar
            }
        } else {
            Self::Single
        }
    }

    /// Returns `true` for either range dialog kind.
    #[must_use]
    pub(super) const fn is_range(self) -> bool {
        matches!(self, Self::RangeCalendar | Self::RangeInput)
    }
}

/// Returns the caller-clamped text scale for a date dialog of `kind`
/// (md-inputs WP-11/T19): single-date dialogs allow up to
/// [`DATE_DIALOG_MAX_TEXT_SCALE`] (3.0, `date_picker.dart:737-742`),
/// range dialogs only [`DATE_RANGE_DIALOG_MAX_TEXT_SCALE`] (1.3,
/// `date_picker.dart:63,1769`).
#[must_use]
pub(super) const fn date_dialog_text_scale(theme: &Md3Theme, kind: Md3DateDialogKind) -> f32 {
    if kind.is_range() {
        theme.clamped_text_scale(DATE_RANGE_DIALOG_MAX_TEXT_SCALE)
    } else {
        theme.clamped_text_scale(DATE_DIALOG_MAX_TEXT_SCALE)
    }
}

/// Returns the caller-clamped text scale for a time dialog
/// (md-inputs WP-11/T19): at most [`TIME_DIALOG_MAX_TEXT_SCALE`] (1.1,
/// `time_picker.dart:2541-2543`), applied to the dialog height only.
#[must_use]
pub(super) const fn time_dialog_text_scale(theme: &Md3Theme) -> f32 {
    theme.clamped_text_scale(TIME_DIALOG_MAX_TEXT_SCALE)
}

/// Clamps a dialog size to a usable viewport, axis by axis.
///
/// A missing or degenerate viewport (`None`, zero, negative, or
/// non-finite) leaves the table size untouched; a real viewport caps
/// each axis so the dialog always fits on screen.
const fn clamp_dialog_size(size: (f32, f32), viewport: Option<(f32, f32)>) -> (f32, f32) {
    let (width, height) = size;
    match viewport {
        Some((viewport_width, viewport_height))
            if viewport_width.is_finite()
                && viewport_height.is_finite()
                && viewport_width > 0.0
                && viewport_height > 0.0 =>
        {
            (
                if width < viewport_width {
                    width
                } else {
                    viewport_width
                },
                if height < viewport_height {
                    height
                } else {
                    viewport_height
                },
            )
        }
        _ => size,
    }
}

/// Returns the date-picker dialog size for
/// `mode`/`input_active`/`orientation`/`kind`
/// (md-inputs WP-9/X4 geometry, WP-11/T19 text-scale growth and
/// WP-11/T21 range surfaces), optionally clamped to `viewport`.
///
/// `input_active` is the live presentation (WP-23-14/MAT-07):
/// Flutter's `_dialogSize` switches on `isCalendar` derived from the
/// current entry mode (`date_picker.dart:543-558`), so a toggleable
/// picker takes the calendar table while showing the calendar and
/// the input table while showing the inputs, in either toggleable
/// presentation mode.
///
/// `text_scale` is the caller-clamped factor (see
/// [`date_dialog_text_scale`]); it is sanitized here so a degenerate
/// scale cannot shrink or corrupt the surface. Scaling happens once,
/// before the viewport clamp, on both axes — mirroring Flutter's
/// `dialogSize * textScaleFactor` (`date_picker.dart:737-742`). The
/// docked inline surface is not a dialog and stays unscaled.
///
/// Flutter tables (`date_picker.dart` dialog sizes): modal calendar
/// 360×568 portrait / 496×346 landscape; modal input 328×270 /
/// 496×160; range input 328×270 / 496×164; range calendar fills the
/// viewport (`MediaQuery.sizeOf`, zero inset, `:1666-1667`) and only
/// falls back to the legacy 720×560 without a viewport snapshot.
///
/// [`Md3PickerDialogOrientation::Unknown`] single pickers keep the
/// legacy 368 dp surface widths (440 dp calendar / 320 dp input
/// heights) so headless spawns without a viewport snapshot render
/// exactly as before at scale 1.0.
#[must_use]
pub(super) const fn date_dialog_geometry(
    mode: Md3DatePickerMode,
    input_active: bool,
    orientation: Md3PickerDialogOrientation,
    viewport: Option<(f32, f32)>,
    text_scale: f32,
    kind: Md3DateDialogKind,
) -> (f32, f32) {
    // Range calendar dialogs are full-screen surfaces: the size is the
    // viewport itself, independent of the text-scale factor.
    if matches!(kind, Md3DateDialogKind::RangeCalendar) {
        return match viewport {
            Some((width, height))
                if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 =>
            {
                (width, height)
            }
            _ => DATE_RANGE_CALENDAR_FALLBACK_DP,
        };
    }
    let scale = positive_or(text_scale, 1.0);
    // The docked picker is an inline surface sized by its parent in
    // Flutter, not a dialog: keep the legacy measures unscaled.
    let effective_scale = if matches!(mode, Md3DatePickerMode::Docked) {
        1.0
    } else {
        scale
    };
    let size = match kind {
        Md3DateDialogKind::RangeCalendar => DATE_RANGE_CALENDAR_FALLBACK_DP,
        Md3DateDialogKind::RangeInput => match orientation {
            Md3PickerDialogOrientation::Portrait | Md3PickerDialogOrientation::Unknown => {
                (328.0, 270.0)
            }
            Md3PickerDialogOrientation::Landscape => (496.0, 164.0),
        },
        Md3DateDialogKind::Single => match orientation {
            Md3PickerDialogOrientation::Unknown => {
                if input_active {
                    (DATE_PICKER_WIDTH_DP, DATE_PICKER_INPUT_HEIGHT_DP)
                } else {
                    DATE_DIALOG_LEGACY_SIZE_DP
                }
            }
            Md3PickerDialogOrientation::Portrait => {
                if input_active {
                    (328.0, 270.0)
                } else if matches!(mode, Md3DatePickerMode::Docked) {
                    DATE_DIALOG_LEGACY_SIZE_DP
                } else {
                    (360.0, 568.0)
                }
            }
            Md3PickerDialogOrientation::Landscape => {
                if input_active {
                    (496.0, 160.0)
                } else if matches!(mode, Md3DatePickerMode::Docked) {
                    DATE_DIALOG_LEGACY_SIZE_DP
                } else {
                    (496.0, 346.0)
                }
            }
        },
    };
    let scaled = (size.0 * effective_scale, size.1 * effective_scale);
    clamp_dialog_size(scaled, viewport)
}

/// Returns the time-picker dialog size for `mode`/`orientation`
/// (md-inputs WP-9/X4 geometry, WP-11/T19 text-scale growth),
/// optionally clamped to `viewport`.
///
/// `text_scale` is the caller-clamped factor (see
/// [`time_dialog_text_scale`], at most 1.1, `time_picker.dart:2541-2543`
/// and `:2581`): only the height grows, the width stays at the table
/// value — the crate keeps the landscape content width structural
/// (524 dp header-plus-dial row). Scaling happens once, before the
/// viewport clamp.
///
/// Flutter table (`time_picker.dart` dialog sizes): portrait dial
/// 310×468, portrait input 312×252, landscape 524×342 (the
/// `_kTimePickerLandscapeSize` content). The scroll presentation
/// shares the dial size. [`Md3PickerDialogOrientation::Unknown`]
/// keeps the legacy inline sizes.
#[must_use]
pub(super) const fn time_dialog_geometry(
    mode: Md3TimePickerMode,
    orientation: Md3PickerDialogOrientation,
    viewport: Option<(f32, f32)>,
    text_scale: f32,
) -> (f32, f32) {
    let scale = positive_or(text_scale, 1.0);
    let size = match orientation {
        Md3PickerDialogOrientation::Unknown => match mode {
            Md3TimePickerMode::Input | Md3TimePickerMode::InputOnly => {
                (328.0, TIME_PICKER_INPUT_HEIGHT_DP)
            }
            Md3TimePickerMode::Dial | Md3TimePickerMode::Scroll | Md3TimePickerMode::DialOnly => {
                TIME_DIALOG_LEGACY_SIZE_DP
            }
        },
        Md3PickerDialogOrientation::Portrait => match mode {
            Md3TimePickerMode::Input | Md3TimePickerMode::InputOnly => (312.0, 252.0),
            Md3TimePickerMode::Dial | Md3TimePickerMode::Scroll | Md3TimePickerMode::DialOnly => {
                (310.0, 468.0)
            }
        },
        Md3PickerDialogOrientation::Landscape => (TIME_DIALOG_WIDTH_DP, TIME_DIALOG_HEIGHT_DP),
    };
    clamp_dialog_size((size.0, size.1 * scale), viewport)
}

/// Returns the day-circle diameter for a grid row height: Flutter
/// pads each portrait day cell by 4 dp (`calendar_date_picker.dart`
/// `_Day` portrait padding), so the 48 dp row paints a 40 dp circle;
/// the 42 dp landscape/legacy row fills its circle.
#[must_use]
pub(super) const fn date_day_cell_dp(row_dp: f32) -> f32 {
    if row_dp > DATE_PICKER_ROW_DP {
        40.0
    } else {
        DATE_PICKER_CELL_DP
    }
}

/// Returns the painted portrait input-dialog content size: Flutter
/// sizes the input `AnimatedContainer` to its content (280 dp wide
/// for 12-hour formats — the 312 dp table minus the day-period
/// column and separator inset — 248 dp for 24-hour, and the 216 dp
/// minimum height), not the full 312x252 constraint box
/// (`time_picker.dart` `_dialogSize` input branches,
/// `_kTimePickerInputMinimumHeight`).
#[must_use]
pub(super) const fn time_input_painted_content_size(use_24h: bool) -> (f32, f32) {
    (if use_24h { 248.0 } else { 280.0 }, 216.0)
}

/// Returns the calendar grid row height for a dialog orientation:
/// 48 dp in portrait, the legacy 42 dp otherwise (Flutter switches
/// `_dayPickerRowHeight` with the landscape dialog).
#[must_use]
pub(super) const fn date_grid_row_dp(orientation: Md3PickerDialogOrientation) -> f32 {
    match orientation {
        Md3PickerDialogOrientation::Portrait => 48.0,
        Md3PickerDialogOrientation::Landscape | Md3PickerDialogOrientation::Unknown => {
            DATE_PICKER_ROW_DP
        }
    }
}

/// Returns the horizontal calendar grid padding for a dialog
/// orientation: 12 dp in portrait, the legacy 8 dp otherwise.
#[must_use]
pub(super) const fn date_grid_pad_dp(orientation: Md3PickerDialogOrientation) -> f32 {
    match orientation {
        Md3PickerDialogOrientation::Portrait => 12.0,
        Md3PickerDialogOrientation::Landscape | Md3PickerDialogOrientation::Unknown => {
            DATE_PICKER_GRID_PAD_DP
        }
    }
}

/// Shared container-size animation state of the date and time pickers,
/// mirroring Flutter's dialog `AnimatedContainer`
/// (`date_picker.dart:756-760`, `time_picker.dart:2694-2695`).
#[derive(Debug, Clone, Copy)]
pub(super) struct PickerContainerAnim<Mode> {
    /// Mode the container last settled (or is animating) towards.
    pub(super) last_mode: Mode,
    /// Currently painted height in logical pixels.
    pub(super) height_dp: f32,
    /// Height at the last mode change.
    pub(super) from_height_dp: f32,
    /// Height the animation is heading towards.
    pub(super) to_height_dp: f32,
    /// Currently painted width in logical pixels (modal surfaces
    /// animate their width with the height, like Flutter's
    /// `AnimatedContainer` sizing the whole dialog).
    pub(super) width_dp: f32,
    /// Width at the last mode change.
    pub(super) from_width_dp: f32,
    /// Width the animation is heading towards.
    pub(super) to_width_dp: f32,
    /// Seconds elapsed since the last mode change.
    pub(super) elapsed: f32,
    /// Whether the animation is still in flight.
    pub(super) active: bool,
    /// Whether the settled size stays an explicit fixed size (modal
    /// dialogs, whose Flutter size is a fixed table entry) instead
    /// of returning to auto (inline surfaces).
    pub(super) fixed_at_rest: bool,
    /// Flutter's time-picker `AnimatedContainer` animates only its
    /// width and its `maxHeight` constraint (`time_picker.dart`
    /// `_kDialogSizeAnimationDuration`, `Curves.easeIn`): switching
    /// to the input form swaps the content instantly, so the box
    /// height jumps straight to the (shorter) input content height,
    /// while returning to the dial animates `maxHeight` up from the
    /// input size (252dp) to the dial size. The date picker instead
    /// animates an explicit width *and* height
    /// (`date_picker.dart:756-760`), so its height always eases.
    pub(super) jump_height_on_shrink: bool,
    /// Floor the height animation starts from when growing under
    /// [`Self::jump_height_on_shrink`] (the input dialog size, 252dp
    /// for the time picker; 0 = no floor).
    pub(super) min_animated_height_dp: f32,
}

impl<Mode: Copy + PartialEq> PickerContainerAnim<Mode> {
    /// Creates a settled animation at `height_dp` x `width_dp` for
    /// `mode`.
    pub(super) const fn new(
        last_mode: Mode,
        height_dp: f32,
        width_dp: f32,
        fixed_at_rest: bool,
        jump_height_on_shrink: bool,
        min_animated_height_dp: f32,
    ) -> Self {
        Self {
            last_mode,
            height_dp,
            from_height_dp: height_dp,
            to_height_dp: height_dp,
            width_dp,
            from_width_dp: width_dp,
            to_width_dp: width_dp,
            elapsed: 0.0,
            active: false,
            fixed_at_rest,
            jump_height_on_shrink,
            min_animated_height_dp,
        }
    }

    /// Retargets the animation when `mode` differs from the last mode.
    pub(super) fn retarget_if_changed(&mut self, mode: Mode, to_height_dp: f32, to_width_dp: f32) {
        if self.last_mode != mode {
            self.last_mode = mode;
            self.from_height_dp = self.height_dp;
            if self.jump_height_on_shrink && to_height_dp > self.height_dp {
                // Growing back to the dial: Flutter's animated
                // `maxHeight` starts at the input dialog size, so
                // the painted height snaps up to that floor first.
                self.from_height_dp = self.min_animated_height_dp.max(self.height_dp);
                self.height_dp = self.from_height_dp;
            }
            self.to_height_dp = to_height_dp;
            self.from_width_dp = self.width_dp;
            self.to_width_dp = to_width_dp;
            self.elapsed = 0.0;
            self.active = true;
        }
    }

    /// Advances the animation by one frame, painting `node`'s size: a
    /// mode switch runs the 200 ms `Curves.easeIn` container
    /// animation, Reduced Motion (or a non-finite delta) snaps to the
    /// target, and the settled size returns to auto unless the
    /// surface is a fixed-size modal dialog.
    pub(super) fn advance(&mut self, node: &mut Mut<'_, Node>, dt_secs: f32, reduced_motion: bool) {
        if !self.active {
            return;
        }
        if reduced_motion || !dt_secs.is_finite() {
            self.settle(node);
            return;
        }
        self.elapsed += dt_secs.max(0.0);
        let t = (self.elapsed / PICKER_CONTAINER_SECS).clamp(0.0, 1.0);
        if t >= 1.0 {
            self.settle(node);
        } else {
            let eased = sample_cubic(FLUTTER_EASE_IN, t);
            self.height_dp =
                if self.jump_height_on_shrink && self.to_height_dp < self.from_height_dp {
                    // Shrinking to the input form: the content swapped
                    // instantly, so the box takes the input height at
                    // once (only the width keeps easing).
                    self.to_height_dp
                } else {
                    f32::mul_add(
                        self.to_height_dp - self.from_height_dp,
                        eased,
                        self.from_height_dp,
                    )
                };
            node.height = Val::Px(self.height_dp);
            if self.fixed_at_rest {
                self.width_dp = f32::mul_add(
                    self.to_width_dp - self.from_width_dp,
                    eased,
                    self.from_width_dp,
                );
                node.width = Val::Px(self.width_dp);
            }
        }
    }

    /// Lands the animation on its target size.
    fn settle(&mut self, node: &mut Mut<'_, Node>) {
        self.height_dp = self.to_height_dp;
        self.width_dp = self.to_width_dp;
        self.active = false;
        if self.fixed_at_rest {
            node.height = Val::Px(self.to_height_dp);
            node.width = Val::Px(self.to_width_dp);
        } else {
            node.height = Val::Auto;
        }
    }
}

/// Container size animation of a date picker, mirroring Flutter's dialog
/// `AnimatedContainer` (`date_picker.dart:756-760`). Keyed by
/// `(mode, input_active)` (WP-23-14/MAT-07): Flutter sizes the dialog
/// from the live entry mode (`_dialogSize` switches on `isCalendar`,
/// `date_picker.dart:543-558`), so a calendar <-> input toggle inside
/// one presentation mode retargets the height animation too.
#[derive(Component, Debug, Clone, Copy)]
pub(super) struct Md3DateContainerTransition {
    /// Shared container animation state.
    pub(super) anim: PickerContainerAnim<(Md3DatePickerMode, bool)>,
}

/// Container size animation of a time picker, mirroring Flutter's dialog
/// `AnimatedContainer` (`time_picker.dart:2694-2695`).
#[derive(Component, Debug, Clone, Copy)]
pub(super) struct Md3TimeContainerTransition {
    /// Shared container animation state.
    pub(super) anim: PickerContainerAnim<Md3TimePickerMode>,
}

/// Month page slide of a calendar grid, mirroring the 200 ms `Curves.ease`
/// page animation (`calendar_date_picker.dart:748-765`).
#[derive(Component, Debug, Clone, Copy)]
pub(super) struct Md3DatePageSlide {
    /// Horizontal offset in logical pixels the incoming page starts from.
    pub(super) from_offset_dp: f32,
    /// Seconds elapsed since the page change.
    pub(super) elapsed: f32,
    /// Whether the slide is still in flight.
    pub(super) active: bool,
}

/// Dial hand animation between stops, mirroring the 200 ms
/// `standardEasing` theta/radius tweens (`time_picker.dart:1162-1171`).
#[derive(Component, Debug, Clone, Copy)]
pub(super) struct Md3TimeDialHandAnimation {
    /// Hand angle at the last retarget.
    pub(super) from_angle: f32,
    /// Hand angle the animation is heading towards.
    pub(super) to_angle: f32,
    /// Hand length at the last retarget.
    pub(super) from_length: f32,
    /// Hand length the animation is heading towards.
    pub(super) to_length: f32,
    /// Outer label radius the lengths were captured against, so
    /// the hand follows the dial layout when a container
    /// animation shrinks the dial mid-tween.
    pub(super) base_radius_dp: f32,
    /// Seconds elapsed since the last retarget.
    pub(super) elapsed: f32,
    /// Whether the animation is still in flight.
    pub(super) active: bool,
}

/// Interpolates from `from` to `to` along the shortest circular arc.
pub(super) fn angle_lerp(from: f32, to: f32, t: f32) -> f32 {
    let mut delta = (to - from).rem_euclid(core::f32::consts::TAU);
    if delta > core::f32::consts::PI {
        delta -= core::f32::consts::TAU;
    }
    delta.mul_add(t, from)
}

/// Spawns a centered Material Design 3 text child.
///
/// Thin wrapper over the canonical containment text spawner: picker labels
/// additionally centre their text and ignore picking. The spawner closure
/// runs synchronously (`EntityCommands::with_children`), so the spawned
/// entity is known before the extra components are queued.
pub(super) fn spawn_picker_text(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    text: impl Into<String>,
    color: SemanticToken,
    type_token: TypeScaleToken,
) -> Entity {
    let mut entity = None;
    commands.entity(parent).with_children(|spawner| {
        entity = Some(crate::components::containment::spawn_text(
            spawner, theme, text, color, type_token,
        ));
    });
    let entity = entity.unwrap_or_else(|| commands.spawn_empty().id());
    // Letter tracking rides the token explicitly: the typography
    // sync owns it at runtime, but picker labels spawned mid-frame
    // (toggles, rebuilds) must carry it from the first layout.
    let tracking = type_token.style().tracking_sp;
    commands.entity(entity).insert((
        TextLayout::justify(Justify::Center),
        bevy::text::LetterSpacing::Px(theme.scaled_sp(tracking)),
        Pickable::IGNORE,
    ));
    entity
}

/// Spawns a full-width, centered horizontal row.
pub(super) fn spawn_picker_row(commands: &mut Commands, parent: Entity, gap_dp: f32) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(gap_dp),
                ..Node::default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Returns the disabled content colour (`onSurface` at 38 %, solved
/// so Bevy's linear blend equals Flutter's sRGB blend).
pub(super) fn picker_disabled_content(scheme: &Md3ColorScheme) -> Color {
    disabled_color(scheme, StateLayerTokens::DISABLED_CONTENT)
}

/// Returns the disabled container colour (`onSurface` at 12 %, solved
/// like [`picker_disabled_content`]).
pub(super) fn picker_disabled_container(scheme: &Md3ColorScheme) -> Color {
    disabled_color(scheme, StateLayerTokens::DISABLED_CONTAINER)
}

/// Resolves the `(fill, label)` roles of one day-period segment half
/// from the picker theme: the selected half paints the selected
/// day-period background with its label, the unselected half paints
/// `day_period_background_color` (transparent when unset) with its
/// label. Each label falls back to `period_badge_text_color` before
/// its M3 default (`onTertiaryContainer` selected, `onSurfaceVariant`
/// unselected). Spawn and the runtime sync share this resolution so
/// tapping between halves keeps the themed colours.
pub(super) fn period_segment_colors(
    theme: &Md3TimePickerThemeData,
    selected: bool,
) -> (Option<SemanticToken>, SemanticToken) {
    if selected {
        (
            Some(theme.selected_day_period_background()),
            theme
                .selected_day_period_text_color
                .or(theme.period_badge_text_color)
                .unwrap_or(SemanticToken::OnTertiaryContainer),
        )
    } else {
        (
            theme.day_period_background_color,
            theme
                .day_period_text_color
                .or(theme.period_badge_text_color)
                .unwrap_or(SemanticToken::OnSurfaceVariant),
        )
    }
}

/// Marks a picker action label text (Cancel/OK), so the owning
/// picker's sync can re-solve its disabled tint on a theme change.
#[derive(bevy::ecs::component::Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3PickerActionLabel;

/// Spawns one `Cancel` or `OK` text button.
pub(super) fn spawn_picker_action(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    label: &str,
    disabled: bool,
    // WP-31/THEME-03: the picker theme's cancel/confirm foreground
    // role (default `primary` at the call sites).
    foreground: SemanticToken,
) -> Entity {
    let scheme = theme.color_scheme();
    let mut a11y = Md3A11yMeta::new(Md3A11yRole::Button).with_label(label);
    if disabled {
        a11y = a11y.with_disabled();
    }
    let color = if disabled {
        picker_disabled_content(&scheme)
    } else {
        scheme.color(foreground)
    };
    let root = commands
        .spawn((
            bevy_ui_foundation::TapSlopGuard,
            UiWidgetButton,
            PickingInteraction::default(),
            (TabIndex(0), Md3FocusRing::new()),
            Md3InteractionState {
                disabled,
                ..Md3InteractionState::new()
            },
            a11y,
            Node {
                min_width: Val::Px(64.0),
                min_height: Val::Px(40.0),
                padding: UiRect::horizontal(Val::Px(12.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(Val::Px(20.0)),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            ThemeTypography::new(TypeScaleToken::LabelLarge),
            ChildOf(parent),
        ))
        .id();
    if disabled {
        commands
            .entity(root)
            .insert((InteractionDisabled, Md3Disabled));
    } else {
        commands
            .entity(root)
            .insert(ThemeTextColor::new(foreground));
    }
    let text = spawn_picker_text(
        commands,
        root,
        theme,
        label,
        if disabled {
            SemanticToken::OnSurface
        } else {
            foreground
        },
        TypeScaleToken::LabelLarge,
    );
    commands.entity(text).insert(Md3PickerActionLabel);
    if disabled {
        commands
            .entity(text)
            .remove::<ThemeTextColor>()
            .insert(TextColor(color));
    }
    root
}

/// Spawns the right-aligned action row shared by both pickers.
///
/// Returns the `(Cancel, OK)` action entities. The picker builders attach their
/// confirm observer to the `OK` action.
#[allow(
    clippy::too_many_arguments,
    reason = "cohesive action-row spawn: parent/theme/state plus both labels and foreground roles"
)]
pub(super) fn spawn_picker_actions(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    disabled: bool,
    horizontal_padding_dp: f32,
    top_margin_dp: f32,
    cancel_label: &str,
    confirm_label: &str,
    cancel_foreground: SemanticToken,
    confirm_foreground: SemanticToken,
) -> (Entity, Entity) {
    let row = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                // The actions band is 52dp tall with the 40dp buttons
                // centred in it (Flutter's actions constraint).
                min_height: Val::Px(52.0),
                margin: UiRect::top(Val::Px(top_margin_dp.max(0.0))),
                padding: UiRect::horizontal(Val::Px(horizontal_padding_dp.max(0.0))),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::End,
                column_gap: Val::Px(8.0),
                ..Node::default()
            },
            ChildOf(parent),
        ))
        .id();
    let cancel = spawn_picker_action(
        commands,
        row,
        theme,
        cancel_label,
        disabled,
        cancel_foreground,
    );
    let ok = spawn_picker_action(
        commands,
        row,
        theme,
        confirm_label,
        disabled,
        confirm_foreground,
    );
    (cancel, ok)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::float_cmp,
        reason = "geometry table values are exact binary scalings of the Flutter constants"
    )]
    use super::{
        Md3DateDialogKind, Md3PickerDialogOrientation, date_dialog_geometry,
        date_dialog_text_scale, date_grid_pad_dp, date_grid_row_dp, period_segment_colors,
        time_dialog_geometry, time_dialog_text_scale,
    };
    use crate::components::selection::pickers::date_state::Md3DatePickerMode;
    use crate::components::selection::pickers::time_state::Md3TimePickerMode;
    use crate::foundations::color::SemanticToken;
    use crate::foundations::component_themes_more::Md3TimePickerThemeData;
    use crate::foundations::theme::Md3Theme;

    /// Shorthand for a single-date dialog geometry request at scale 1.0,
    /// with the input presentation derived from the mode's implied
    /// entry mode (the pre-WP-23-14 calling convention).
    const fn single_geometry(
        mode: Md3DatePickerMode,
        orientation: Md3PickerDialogOrientation,
        viewport: Option<(f32, f32)>,
    ) -> (f32, f32) {
        let input_active = matches!(
            mode,
            Md3DatePickerMode::ModalInput | Md3DatePickerMode::InputOnly
        );
        date_dialog_geometry(
            mode,
            input_active,
            orientation,
            viewport,
            1.0,
            Md3DateDialogKind::Single,
        )
    }

    /// Single-date geometry at an explicit live presentation
    /// (WP-23-14/MAT-07): the same mode takes the calendar table
    /// while `input_active` is false and the input table while true.
    const fn presentation_geometry(
        mode: Md3DatePickerMode,
        input_active: bool,
        orientation: Md3PickerDialogOrientation,
    ) -> (f32, f32) {
        date_dialog_geometry(
            mode,
            input_active,
            orientation,
            None,
            1.0,
            Md3DateDialogKind::Single,
        )
    }

    #[test]
    fn dialog_geometry_follows_the_flutter_tables() {
        use Md3PickerDialogOrientation::{Landscape, Portrait, Unknown};
        // Date: modal calendar and modal input per orientation.
        assert_eq!(
            single_geometry(Md3DatePickerMode::Modal, Portrait, None),
            (360.0, 568.0)
        );
        assert_eq!(
            single_geometry(Md3DatePickerMode::Modal, Landscape, None),
            (496.0, 346.0)
        );
        assert_eq!(
            single_geometry(Md3DatePickerMode::ModalInput, Portrait, None),
            (328.0, 270.0)
        );
        assert_eq!(
            single_geometry(Md3DatePickerMode::ModalInput, Landscape, None),
            (496.0, 160.0)
        );
        // WP-23-14/MAT-07: the dialog size follows the live entry
        // mode (`date_picker.dart:543-558`), so the same toggleable
        // presentation takes the calendar table in the calendar
        // presentation and the input table in the input one.
        assert_eq!(
            presentation_geometry(Md3DatePickerMode::Modal, true, Portrait),
            (328.0, 270.0)
        );
        assert_eq!(
            presentation_geometry(Md3DatePickerMode::Modal, true, Landscape),
            (496.0, 160.0)
        );
        assert_eq!(
            presentation_geometry(Md3DatePickerMode::ModalInput, false, Portrait),
            (360.0, 568.0)
        );
        assert_eq!(
            presentation_geometry(Md3DatePickerMode::ModalInput, false, Landscape),
            (496.0, 346.0)
        );
        assert_eq!(
            presentation_geometry(Md3DatePickerMode::ModalInput, false, Unknown),
            (368.0, 440.0)
        );
        assert_eq!(
            presentation_geometry(Md3DatePickerMode::Modal, true, Unknown),
            (368.0, 320.0)
        );
        // Time: portrait dial/input and the landscape content size.
        assert_eq!(
            time_dialog_geometry(Md3TimePickerMode::Dial, Portrait, None, 1.0),
            (310.0, 468.0)
        );
        assert_eq!(
            time_dialog_geometry(Md3TimePickerMode::Input, Portrait, None, 1.0),
            (312.0, 252.0)
        );
        assert_eq!(
            time_dialog_geometry(Md3TimePickerMode::Dial, Landscape, None, 1.0),
            (524.0, 342.0)
        );
        // Unknown orientation (and docked date pickers) keep the legacy
        // measures so headless spawns stay byte-stable.
        assert_eq!(
            single_geometry(Md3DatePickerMode::Modal, Unknown, None),
            (368.0, 440.0)
        );
        assert_eq!(
            single_geometry(Md3DatePickerMode::Docked, Portrait, None),
            (368.0, 440.0)
        );
        assert_eq!(
            time_dialog_geometry(Md3TimePickerMode::Dial, Unknown, None, 1.0),
            (328.0, 392.0)
        );
    }

    #[test]
    fn dialog_geometry_scales_with_text_scale_once_then_clamps() {
        use Md3PickerDialogOrientation::Portrait;
        // WP-11/T19 (Flutter `date_picker.dart:742`): scale 2.0 doubles
        // both axes of the single-date portrait dialog.
        assert_eq!(
            date_dialog_geometry(
                Md3DatePickerMode::Modal,
                false,
                Portrait,
                None,
                2.0,
                Md3DateDialogKind::Single,
            ),
            (720.0, 1136.0)
        );
        // The docked inline surface is not a dialog and stays unscaled.
        assert_eq!(
            date_dialog_geometry(
                Md3DatePickerMode::Docked,
                false,
                Portrait,
                None,
                2.0,
                Md3DateDialogKind::Single,
            ),
            (368.0, 440.0)
        );
        // Degenerate scales fall back to unscaled instead of corrupting
        // the surface.
        for degenerate in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                date_dialog_geometry(
                    Md3DatePickerMode::Modal,
                    false,
                    Portrait,
                    None,
                    degenerate,
                    Md3DateDialogKind::Single,
                ),
                (360.0, 568.0),
                "degenerate scale {degenerate} ignored"
            );
        }
        // Viewport clamp applies after scaling: 568 * 2 capped at 900.
        assert_eq!(
            date_dialog_geometry(
                Md3DatePickerMode::Modal,
                false,
                Portrait,
                Some((800.0, 900.0)),
                2.0,
                Md3DateDialogKind::Single,
            ),
            (720.0, 900.0)
        );
    }

    #[test]
    fn range_dialog_geometry_follows_the_flutter_surfaces() {
        use Md3PickerDialogOrientation::{Landscape, Portrait};
        // Range input table (`date_picker.dart:1740-1742`): portrait
        // 328×270 and landscape 496×164 at scale 1.0, scaled by the
        // caller-clamped 1.3 factor.
        assert_eq!(
            date_dialog_geometry(
                Md3DatePickerMode::InputOnly,
                true,
                Portrait,
                None,
                1.0,
                Md3DateDialogKind::RangeInput,
            ),
            (328.0, 270.0)
        );
        assert_eq!(
            date_dialog_geometry(
                Md3DatePickerMode::InputOnly,
                true,
                Landscape,
                None,
                1.0,
                Md3DateDialogKind::RangeInput,
            ),
            (496.0, 164.0)
        );
        assert_eq!(
            date_dialog_geometry(
                Md3DatePickerMode::InputOnly,
                true,
                Portrait,
                None,
                1.3,
                Md3DateDialogKind::RangeInput,
            ),
            (328.0 * 1.3, 270.0 * 1.3)
        );
        // Range calendar fills the viewport exactly (inset 0,
        // `date_picker.dart:1666`), regardless of scale; without a
        // viewport snapshot the legacy 720×560 fallback stands in.
        assert_eq!(
            date_dialog_geometry(
                Md3DatePickerMode::CalendarOnly,
                false,
                Portrait,
                Some((1100.0, 750.0)),
                1.3,
                Md3DateDialogKind::RangeCalendar,
            ),
            (1100.0, 750.0)
        );
        assert_eq!(
            date_dialog_geometry(
                Md3DatePickerMode::CalendarOnly,
                false,
                Landscape,
                None,
                1.3,
                Md3DateDialogKind::RangeCalendar,
            ),
            (720.0, 560.0)
        );
        // Time dialogs scale height only (`time_picker.dart:2581`),
        // clamped by the caller at 1.1: width untouched, height grown.
        assert_eq!(
            time_dialog_geometry(Md3TimePickerMode::Dial, Portrait, None, 1.1),
            (310.0, 468.0 * 1.1)
        );
        assert_eq!(
            time_dialog_geometry(Md3TimePickerMode::Dial, Landscape, None, 1.1),
            (524.0, 342.0 * 1.1)
        );
    }

    #[test]
    fn dialog_text_scale_clamps_per_dialog_kind() {
        // WP-11/T19 clamp selection: theme scale 2.0 stays under the
        // single-date 3.0 cap, is capped at 1.3 for ranges and at 1.1
        // for the time dialog (Flutter `date_picker.dart:60,63`;
        // `time_picker.dart:2542`).
        let mut theme = Md3Theme::default();
        theme.set_text_scale(2.0);
        assert_eq!(
            date_dialog_text_scale(&theme, Md3DateDialogKind::Single),
            2.0
        );
        assert_eq!(
            date_dialog_text_scale(&theme, Md3DateDialogKind::RangeInput),
            1.3
        );
        assert_eq!(
            date_dialog_text_scale(&theme, Md3DateDialogKind::RangeCalendar),
            1.3
        );
        assert_eq!(time_dialog_text_scale(&theme), 1.1);
        let mut oversized = Md3Theme::default();
        oversized.set_text_scale(9.0);
        assert_eq!(
            date_dialog_text_scale(&oversized, Md3DateDialogKind::Single),
            3.0,
            "single-date dialog capped at Flutter's 3.0"
        );
    }

    #[test]
    fn dialog_geometry_clamps_to_a_real_viewport_only() {
        use Md3PickerDialogOrientation::Portrait;
        assert_eq!(
            single_geometry(Md3DatePickerMode::Modal, Portrait, Some((320.0, 500.0))),
            (320.0, 500.0)
        );
        // A generous viewport never grows the dialog.
        assert_eq!(
            single_geometry(Md3DatePickerMode::Modal, Portrait, Some((1200.0, 900.0))),
            (360.0, 568.0)
        );
        // Degenerate viewports are ignored.
        assert_eq!(
            single_geometry(Md3DatePickerMode::Modal, Portrait, Some((0.0, 0.0))),
            (360.0, 568.0)
        );
        assert_eq!(
            Md3PickerDialogOrientation::from_viewport(Some((800.0, 400.0))),
            Md3PickerDialogOrientation::Landscape
        );
        assert_eq!(
            Md3PickerDialogOrientation::from_viewport(Some((400.0, 800.0))),
            Portrait
        );
        assert_eq!(
            Md3PickerDialogOrientation::from_viewport(None),
            Md3PickerDialogOrientation::Unknown
        );
        assert_eq!(
            Md3PickerDialogOrientation::from_viewport(Some((0.0, 800.0))),
            Md3PickerDialogOrientation::Unknown
        );
    }

    #[test]
    fn date_grid_metrics_follow_orientation() {
        use Md3PickerDialogOrientation::{Landscape, Portrait, Unknown};
        assert_eq!(date_grid_row_dp(Portrait), 48.0);
        assert_eq!(date_grid_row_dp(Landscape), 42.0);
        assert_eq!(date_grid_row_dp(Unknown), 42.0);
        assert_eq!(date_grid_pad_dp(Portrait), 12.0);
        assert_eq!(date_grid_pad_dp(Landscape), 8.0);
        assert_eq!(date_grid_pad_dp(Unknown), 8.0);
    }

    #[test]
    fn period_segment_colors_defaults_fallback_and_specific_wins() {
        let default = Md3TimePickerThemeData::default();
        assert_eq!(
            period_segment_colors(&default, true),
            (
                Some(SemanticToken::TertiaryContainer),
                SemanticToken::OnTertiaryContainer
            )
        );
        assert_eq!(
            period_segment_colors(&default, false),
            (None, SemanticToken::OnSurfaceVariant),
            "unset unselected fill stays transparent"
        );

        // The badge label role is the fallback for either half; the
        // unselected fill role paints only the unselected half.
        let fallback = Md3TimePickerThemeData {
            day_period_background_color: Some(SemanticToken::Error),
            period_badge_text_color: Some(SemanticToken::OnError),
            ..Md3TimePickerThemeData::default()
        };
        assert_eq!(
            period_segment_colors(&fallback, true),
            (
                Some(SemanticToken::TertiaryContainer),
                SemanticToken::OnError
            )
        );
        assert_eq!(
            period_segment_colors(&fallback, false),
            (Some(SemanticToken::Error), SemanticToken::OnError)
        );

        // Specific per-half text roles win over the badge fallback.
        let specific = Md3TimePickerThemeData {
            day_period_text_color: Some(SemanticToken::Secondary),
            selected_day_period_text_color: Some(SemanticToken::Tertiary),
            period_badge_text_color: Some(SemanticToken::OnError),
            ..Md3TimePickerThemeData::default()
        };
        assert_eq!(
            period_segment_colors(&specific, true).1,
            SemanticToken::Tertiary
        );
        assert_eq!(
            period_segment_colors(&specific, false).1,
            SemanticToken::Secondary
        );
    }
}

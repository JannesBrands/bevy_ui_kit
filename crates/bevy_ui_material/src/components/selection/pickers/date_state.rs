//! Date-picker presentation modes and runtime state.

use super::common::{
    DATE_PICKER_GRID_CELLS, DATE_PICKER_YEAR_PAGE_YEARS, Md3PickerDialogOrientation,
};
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::events::{Md3Date, Md3DatePicked};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy_ui_foundation::date::{
    Locale, MonthWidth, Weekday, WeekdayWidth, civil_date, first_weekday_of_locale,
    format_date_medium, format_month_name, format_weekday, parse_date_compact,
};

/// Presentation mode of a Material Design 3 date picker.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3DatePickerMode {
    /// Inline docked picker (calendar only, no dialog actions).
    #[default]
    Docked,
    /// Modal picker with confirm/cancel actions.
    ///
    /// This is Flutter's `showDatePicker`/`DatePickerDialog`
    /// presentation (WP-23-14, MAT-07): it starts in the calendar
    /// presentation (`initialEntryMode: DatePickerEntryMode.calendar`,
    /// `date_picker.dart:202,318`) and its header toggle switches to
    /// the text-input presentation and back.
    ///
    /// Use [`Md3DatePickerEntryMode::Input`] via `initial_entry_mode`
    /// to start in the input presentation instead.
    Modal,
    /// Modal picker that starts in text-input presentation.
    ///
    /// Its header toggle switches between input and calendar
    /// (md-inputs WP-10/DP3; the older field-plus-calendar layout is
    /// the [`Self::CalendarOnly`] presentation plus an input field).
    /// Retained as the legacy shorthand for [`Self::Modal`] with
    /// [`Md3DatePickerEntryMode::Input`].
    ModalInput,
    /// Modal calendar picker without an input toggle (WP-10/DP3):
    /// the fixed calendar presentation.
    CalendarOnly,
    /// Modal input-only picker without a calendar toggle (WP-10/DP3).
    InputOnly,
}

impl Md3DatePickerMode {
    /// Returns `true` when the picker is presented as a modal surface.
    #[must_use]
    pub const fn is_modal(self) -> bool {
        matches!(
            self,
            Self::Modal | Self::ModalInput | Self::CalendarOnly | Self::InputOnly
        )
    }

    /// Returns `true` when this presentation family may carry the
    /// header calendar/input toggle: both toggleable modal families
    /// ([`Self::Modal`] and [`Self::ModalInput`], WP-23-14/MAT-07).
    /// The live decision also honors the entry mode — see
    /// [`Md3DatePickerState::has_input_toggle`].
    #[must_use]
    pub const fn has_input_toggle(self) -> bool {
        matches!(self, Self::Modal | Self::ModalInput)
    }

    /// Returns the [`Md3DatePickerEntryMode`] this presentation mode
    /// implies when no explicit initial entry mode was chosen
    /// (WP-23-14/MAT-07): [`Self::Modal`] implies the Flutter default
    /// [`Md3DatePickerEntryMode::Calendar`]
    /// (`date_picker.dart:202,318`), [`Self::ModalInput`] the legacy
    /// input-first start.
    #[must_use]
    pub const fn implied_entry_mode(self) -> Md3DatePickerEntryMode {
        match self {
            Self::ModalInput => Md3DatePickerEntryMode::Input,
            Self::CalendarOnly | Self::Docked => Md3DatePickerEntryMode::CalendarOnly,
            Self::InputOnly => Md3DatePickerEntryMode::InputOnly,
            Self::Modal => Md3DatePickerEntryMode::Calendar,
        }
    }
}

/// Initial calendar/input entry mode of a date picker, mirroring
/// Flutter's `DatePickerEntryMode` (`material/date.dart:403-424`,
/// `date_picker.dart:202,318`).
///
/// Flutter's default is [`Self::Calendar`]: the dialog opens on the
/// calendar grid and the header toggle switches to the text-input
/// presentation (and back), except for the `Only` variants which fix
/// the presentation.
///
/// The entry mode is deliberately separate from the presentation
/// [`Md3DatePickerMode`]: `Modal` + `EntryMode::Input` and
/// `ModalInput` + `EntryMode::Calendar` are both reachable
/// (WP-23-14, MAT-07).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3DatePickerEntryMode {
    /// Starts on the calendar grid; the header toggle switches to
    /// the text-input presentation (Flutter's default,
    /// `date_picker.dart:202`).
    #[default]
    Calendar,
    /// Starts on the text-input presentation; the header toggle
    /// switches back to the calendar grid.
    Input,
    /// Calendar grid only; no toggle is offered.
    CalendarOnly,
    /// Text input only; no toggle is offered.
    InputOnly,
}

impl Md3DatePickerEntryMode {
    /// Returns `true` when this entry mode starts (or fixes) the
    /// picker in the text-input presentation.
    #[must_use]
    pub const fn is_input(self) -> bool {
        matches!(self, Self::Input | Self::InputOnly)
    }

    /// Returns `true` when the header toggle may switch between the
    /// calendar and input presentations.
    #[must_use]
    pub const fn allows_toggle(self) -> bool {
        matches!(self, Self::Calendar | Self::Input)
    }
}

/// Selected date or date range of a date picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3DatePickerSelection {
    /// A single selected date.
    Single(Md3Date),
    /// A range with a start date and an optional end date.
    Range(Md3Date, Option<Md3Date>),
}

impl Md3DatePickerSelection {
    /// Returns the start or single date.
    #[must_use]
    pub const fn start(self) -> Md3Date {
        match self {
            Self::Single(date) | Self::Range(date, _) => date,
        }
    }

    /// Returns the optional range end.
    #[must_use]
    pub const fn end(self) -> Option<Md3Date> {
        match self {
            Self::Single(_) => None,
            Self::Range(_, end) => end,
        }
    }
}

/// Range-aware selectable-day predicate (md-inputs WP-11/T22):
/// Flutter's `SelectableDayForRangePredicate(day, selectedStartDay,
/// selectedEndDay)` (`date_picker.dart:1061-1065`).
///
/// The predicate receives the candidate `day` plus the picker's
/// current pending selection: `selected_start` is the current start
/// (or single) date and `selected_end` the current range end (`None`
/// while a range is incomplete and for single-date pickers).
///
/// That context expresses rules a plain day predicate cannot — e.g.
/// the hostel rule from Flutter's docs (`date_picker.dart:1055-1057`):
/// once a start is chosen, no end date may be picked after the next
/// non-selectable day.
pub type Md3SelectableRangePredicate = fn(Md3Date, Option<Md3Date>, Option<Md3Date>) -> bool;

/// Compares two optional predicate pointers by code address (the
/// manual `PartialEq` below cannot derive: function-pointer equality
/// is not guaranteed unique across instantiations, so the derived
/// impl would be misleading — same handling as the slider state).
fn predicate_eq(a: Option<fn(Md3Date) -> bool>, b: Option<fn(Md3Date) -> bool>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(left), Some(right)) => core::ptr::fn_addr_eq(left, right),
        _ => false,
    }
}

/// Compares two optional range predicates by code address (see
/// `predicate_eq`).
fn range_predicate_eq(
    a: Option<Md3SelectableRangePredicate>,
    b: Option<Md3SelectableRangePredicate>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(left), Some(right)) => core::ptr::fn_addr_eq(left, right),
        _ => false,
    }
}

/// Runtime state of a Material Design 3 date picker.
///
/// `PartialEq` compares every field, with the predicate pointers
/// compared by code address (`predicate_eq`) because derived
/// function-pointer equality is meaningless; `Eq` is retained because
/// that comparison stays reflexive for instantiated pointers.
#[derive(Component, Debug, Clone, Eq)]
pub struct Md3DatePickerState {
    /// Presentation mode.
    pub mode: Md3DatePickerMode,
    /// Initial calendar/input entry mode (WP-23-14/MAT-07), mirroring
    /// Flutter's `initialEntryMode` (`date_picker.dart:202,318`,
    /// default [`Md3DatePickerEntryMode::Calendar`]).
    ///
    /// Honored for the toggleable modal families
    /// ([`Md3DatePickerMode::Modal`] /
    /// [`Md3DatePickerMode::ModalInput`]); the fixed modes (`Docked`,
    /// `CalendarOnly`, `InputOnly`) override it — see
    /// [`Self::effective_entry_mode`]. Set it through
    /// [`Self::with_initial_entry_mode`] so `show_input` follows.
    pub initial_entry_mode: Md3DatePickerEntryMode,
    /// Current selection.
    pub selection: Md3DatePickerSelection,
    /// Year of the visible calendar page.
    pub visible_year: i32,
    /// Month of the visible calendar page in `1..=12`.
    pub visible_month: u8,
    /// Optional inclusive minimum date (`firstDate` in Flutter,
    /// `date_picker.dart:366`). `None` leaves the lower bound open
    /// (inline/docked pickers); modal pickers built through
    /// `show_date_picker` always set both bounds, and a configured
    /// pair is validated at spawn (WP-23-14/MAT-08).
    pub min_date: Option<Md3Date>,
    /// Optional inclusive maximum date (`lastDate` in Flutter,
    /// `date_picker.dart:369`). See [`Self::min_date`].
    pub max_date: Option<Md3Date>,
    /// Dates that are rendered but cannot be selected.
    pub disabled_dates: Vec<Md3Date>,
    /// Optional extra predicate a date must satisfy to be selectable
    /// (md-inputs WP-9/DP2).
    ///
    /// It is combined with the bounds and the `disabled_dates`
    /// denylist: a date is enabled only when it is inside
    /// [`Self::min_date`]..=[`Self::max_date`], not denylisted, and
    /// this predicate (when set) accepts it. Flutter's
    /// `selectableDayPredicate` is the model; hosts commonly pass a
    /// weekdays-only check.
    pub selectable_day: Option<fn(Md3Date) -> bool>,
    /// Optional range-endpoint predicate (WP-9/DP2, context-aware
    /// since md-inputs WP-11/T22), applied in addition to
    /// [`Self::selectable_day`] whenever it is set. Hosts set it on
    /// range pickers to restrict which dates may bound a range given
    /// the current pending start/end selection (see
    /// [`Md3SelectableRangePredicate`]); single-date pickers leave it
    /// unset.
    pub selectable_range: Option<Md3SelectableRangePredicate>,
    /// Dialog orientation snapshot (WP-9/X4): resolved at spawn from
    /// the viewport or the builder override; `Unknown` keeps the
    /// legacy measures.
    pub dialog_orientation: Md3PickerDialogOrientation,
    /// Whether the text-input presentation is active (WP-10/DP3).
    ///
    /// This is the live toggle state of the toggleable modal families
    /// ([`Md3DatePickerMode::Modal`] /
    /// [`Md3DatePickerMode::ModalInput`], WP-23-14/MAT-07): seeded
    /// from [`Self::initial_entry_mode`] and flipped by the header
    /// toggle; the content rebuilds on change. Fixed presentations
    /// ignore it (see [`Self::input_active`]).
    pub show_input: bool,
    /// Optional help text above the headline (WP-10/DP3); dialog
    /// check defaults to the localized "Select date" label.
    pub help_text: Option<String>,
    /// Whether the year grid replaces the day grid (WP-10/DP3):
    /// toggled from the header year button, cleared by picking a
    /// year or switching to the input presentation.
    pub show_years: bool,
    /// Error text for input that does not parse at all (WP-10/DP5);
    /// `None` falls back to the localized invalid-date label.
    pub error_format_text: Option<String>,
    /// Error text for parsed-but-unselectable input (WP-10/DP5);
    /// `None` falls back to the localized invalid-date label.
    pub error_invalid_text: Option<String>,
    /// Whether an empty input commit is accepted (WP-10/DP5): clears
    /// a range end / leaves a single selection untouched instead of
    /// latching a format error.
    pub accept_empty_date: bool,
    /// Optional current date highlighted with an outline.
    ///
    /// Flutter's `CalendarDatePicker.currentDate` defaults to `DateTime.now()`;
    /// the crate takes it from the caller so the picker stays clock-free.
    pub today: Option<Md3Date>,
    /// Locale governing the calendar week start and weekday/month
    /// labels. Defaults to English.
    ///
    /// [`Md3DatePicker::spawn`](super::date_builder::Md3DatePicker::spawn)
    /// snapshots it from the active
    /// [`Md3Theme`](crate::foundations::theme::Md3Theme) and the frame
    /// sync rewrites it live on theme-locale changes.
    pub locale: Locale,
}

impl PartialEq for Md3DatePickerState {
    fn eq(&self, other: &Self) -> bool {
        self.mode == other.mode
            && self.initial_entry_mode == other.initial_entry_mode
            && self.selection == other.selection
            && self.visible_year == other.visible_year
            && self.visible_month == other.visible_month
            && self.min_date == other.min_date
            && self.max_date == other.max_date
            && self.disabled_dates == other.disabled_dates
            && predicate_eq(self.selectable_day, other.selectable_day)
            && range_predicate_eq(self.selectable_range, other.selectable_range)
            && self.dialog_orientation == other.dialog_orientation
            && self.show_input == other.show_input
            && self.help_text == other.help_text
            && self.show_years == other.show_years
            && self.error_format_text == other.error_format_text
            && self.error_invalid_text == other.error_invalid_text
            && self.accept_empty_date == other.accept_empty_date
            && self.today == other.today
            && self.locale == other.locale
    }
}

impl Default for Md3DatePickerState {
    fn default() -> Self {
        Self::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 1, 1))
    }
}

impl Md3DatePickerState {
    /// Creates a single-date picker.
    #[must_use]
    pub fn new_single(mode: Md3DatePickerMode, date: Md3Date) -> Self {
        let initial_entry_mode = mode.implied_entry_mode();
        Self {
            mode,
            initial_entry_mode,
            selection: Md3DatePickerSelection::Single(date),
            visible_year: date.year,
            visible_month: date.month,
            min_date: None,
            max_date: None,
            disabled_dates: Vec::new(),
            selectable_day: None,
            selectable_range: None,
            dialog_orientation: Md3PickerDialogOrientation::Unknown,
            show_input: initial_entry_mode.is_input(),
            help_text: None,
            show_years: false,
            error_format_text: None,
            error_invalid_text: None,
            accept_empty_date: false,
            today: None,
            locale: Locale::default(),
        }
    }

    /// Creates a date-range picker.
    #[must_use]
    pub fn new_range(mode: Md3DatePickerMode, start: Md3Date, end: Option<Md3Date>) -> Self {
        let initial_entry_mode = mode.implied_entry_mode();
        Self {
            mode,
            initial_entry_mode,
            selection: Md3DatePickerSelection::Range(start, end),
            visible_year: start.year,
            visible_month: start.month,
            min_date: None,
            max_date: None,
            disabled_dates: Vec::new(),
            selectable_day: None,
            selectable_range: None,
            dialog_orientation: Md3PickerDialogOrientation::Unknown,
            show_input: initial_entry_mode.is_input(),
            help_text: None,
            show_years: false,
            error_format_text: None,
            error_invalid_text: None,
            accept_empty_date: false,
            today: None,
            locale: Locale::default(),
        }
    }

    /// Sets the inclusive minimum date.
    #[must_use]
    pub const fn with_min_date(mut self, date: Md3Date) -> Self {
        self.min_date = Some(date);
        self
    }

    /// Sets the inclusive maximum date.
    #[must_use]
    pub const fn with_max_date(mut self, date: Md3Date) -> Self {
        self.max_date = Some(date);
        self
    }

    /// Sets both inclusive bounds at once (`firstDate`/`lastDate`
    /// in Flutter, `date_picker.dart:366-369`; WP-23-14/MAT-08).
    ///
    /// Setting the pair atomically keeps the ordered-bounds
    /// invariant checkable: [`Self::seed_is_valid`] requires
    /// `first_date <= last_date`, and the builder spawn
    /// debug-asserts it like Flutter's constructor asserts
    /// (`date_picker.dart:341-349`).
    #[must_use]
    pub const fn with_bounds(mut self, first_date: Md3Date, last_date: Md3Date) -> Self {
        self.min_date = Some(first_date);
        self.max_date = Some(last_date);
        self
    }

    /// Sets the initial calendar/input entry mode (WP-23-14/MAT-07;
    /// Flutter's `initialEntryMode`, `date_picker.dart:202,318`)
    /// and seeds the live toggle state from it. Honored for the
    /// toggleable modal families; fixed modes override it (see
    /// [`Self::effective_entry_mode`]).
    #[must_use]
    pub const fn with_initial_entry_mode(mut self, entry_mode: Md3DatePickerEntryMode) -> Self {
        self.initial_entry_mode = entry_mode;
        self.show_input = entry_mode.is_input();
        self
    }

    /// Adds a date that cannot be selected.
    #[must_use]
    pub fn with_disabled_date(mut self, date: Md3Date) -> Self {
        self.disabled_dates.push(date);
        self
    }

    /// Sets the extra selectable-day predicate (see
    /// [`Self::selectable_day`]).
    #[must_use]
    pub const fn with_selectable_day(mut self, predicate: fn(Md3Date) -> bool) -> Self {
        self.selectable_day = Some(predicate);
        self
    }

    /// Sets the range-endpoint predicate (see
    /// [`Self::selectable_range`]).
    #[must_use]
    pub const fn with_selectable_range(mut self, predicate: Md3SelectableRangePredicate) -> Self {
        self.selectable_range = Some(predicate);
        self
    }

    /// Sets the dialog orientation snapshot directly (see
    /// [`Self::dialog_orientation`]). Spawned pickers normally resolve
    /// this from the viewport or the builder override instead.
    #[must_use]
    pub const fn with_dialog_orientation(
        mut self,
        orientation: Md3PickerDialogOrientation,
    ) -> Self {
        self.dialog_orientation = orientation;
        self
    }

    /// Sets the help text above the headline (see [`Self::help_text`]).
    #[must_use]
    pub fn with_help_text(mut self, text: impl Into<String>) -> Self {
        self.help_text = Some(text.into());
        self
    }

    /// Sets the format-error override text (see
    /// [`Self::error_format_text`]).
    #[must_use]
    pub fn with_error_format_text(mut self, text: impl Into<String>) -> Self {
        self.error_format_text = Some(text.into());
        self
    }

    /// Sets the invalid-date error override text (see
    /// [`Self::error_invalid_text`]).
    #[must_use]
    pub fn with_error_invalid_text(mut self, text: impl Into<String>) -> Self {
        self.error_invalid_text = Some(text.into());
        self
    }

    /// Sets whether an empty input commit is accepted (see
    /// [`Self::accept_empty_date`]).
    #[must_use]
    pub const fn with_accept_empty_date(mut self, accept: bool) -> Self {
        self.accept_empty_date = accept;
        self
    }

    /// Returns the entry mode that actually governs this picker
    /// (WP-23-14/MAT-07): the fixed presentations (`Docked` inline
    /// calendar, [`Md3DatePickerMode::CalendarOnly`],
    /// [`Md3DatePickerMode::InputOnly`]) override
    /// [`Self::initial_entry_mode`]; the toggleable modal families
    /// honor it verbatim, including its `Only` variants.
    #[must_use]
    pub const fn effective_entry_mode(&self) -> Md3DatePickerEntryMode {
        match self.mode {
            Md3DatePickerMode::Docked | Md3DatePickerMode::CalendarOnly => {
                Md3DatePickerEntryMode::CalendarOnly
            }
            Md3DatePickerMode::InputOnly => Md3DatePickerEntryMode::InputOnly,
            Md3DatePickerMode::Modal | Md3DatePickerMode::ModalInput => self.initial_entry_mode,
        }
    }

    /// Returns `true` when the header carries the calendar/input
    /// toggle: modal pickers whose effective entry mode allows
    /// toggling (WP-23-14/MAT-07; Flutter's `calendarOnly`/
    /// `inputOnly` modes offer no switch,
    /// `date_picker.dart:521-533`).
    #[must_use]
    pub const fn has_input_toggle(&self) -> bool {
        self.mode.is_modal() && self.effective_entry_mode().allows_toggle()
    }

    /// Returns `true` when the text-input presentation is active.
    ///
    /// Always for the fixed input presentation, never for the fixed
    /// calendar presentations, and toggle-driven ([`Self::show_input`])
    /// for the toggleable modal families — both
    /// [`Md3DatePickerMode::Modal`] (Flutter's default, starting from
    /// [`Md3DatePickerEntryMode::Calendar`]) and
    /// [`Md3DatePickerMode::ModalInput`] (WP-23-14/MAT-07).
    #[must_use]
    pub const fn input_active(&self) -> bool {
        match self.effective_entry_mode() {
            Md3DatePickerEntryMode::InputOnly => true,
            Md3DatePickerEntryMode::CalendarOnly => false,
            Md3DatePickerEntryMode::Calendar | Md3DatePickerEntryMode::Input => self.show_input,
        }
    }

    /// Returns `true` when the configured bounds and the seeded
    /// selection satisfy Flutter's date-picker constructor asserts.
    ///
    /// Mirrors WP-23-14/MAT-08, `date_picker.dart:341-349` and the
    /// range counterpart in `showDateRangePicker`:
    ///
    /// - `lastDate` is on or after `firstDate`;
    /// - the initial (start) date lies inside the bounds;
    /// - a range end lies inside the bounds and not before the start;
    /// - every seeded endpoint passes [`Self::is_date_enabled`]
    ///   (bounds, denylist, and the selectable-day / selectable-range
    ///   predicates — Flutter's `selectableDayPredicate(initialDate)`
    ///   assert).
    ///
    /// Unset bounds stay open, so unbounded inline pickers validate
    /// trivially.
    #[must_use]
    pub fn seed_is_valid(&self) -> bool {
        if let (Some(first), Some(last)) = (self.min_date, self.max_date)
            && date_key(last) < date_key(first)
        {
            return false;
        }
        let start = self.selection.start();
        if !self.is_date_enabled(start) {
            return false;
        }
        self.selection
            .end()
            .is_none_or(|end| date_key(end) >= date_key(start) && self.is_date_enabled(end))
    }

    /// Debug-asserts [`Self::seed_is_valid`], mirroring Flutter's
    /// constructor asserts (`date_picker.dart:341-349`). Called by
    /// the builder spawn so an out-of-bounds or unselectable seed
    /// fails loudly in debug builds instead of being silently
    /// clamped into the visible page.
    pub(crate) fn debug_assert_valid_seed(&self) {
        debug_assert!(
            self.seed_is_valid(),
            "Md3DatePicker seed must satisfy its bounds (firstDate <= lastDate and \
             firstDate <= initial <= lastDate) and selectable predicates \
             (date_picker.dart:341-349); got min_date={:?}, max_date={:?}, selection={:?}",
            self.min_date,
            self.max_date,
            self.selection,
        );
    }

    /// Returns `true` when the confirm action must stay disabled:
    /// range pickers need both endpoints (WP-10/DP3 range gating).
    #[must_use]
    pub const fn range_incomplete(&self) -> bool {
        matches!(self.selection, Md3DatePickerSelection::Range(_, None))
    }

    /// Returns the first year of the decade page containing
    /// `visible_year` (year-grid paging unit, WP-10/DP3).
    #[must_use]
    pub const fn decade_start(&self) -> i32 {
        self.visible_year - self.visible_year.rem_euclid(DATE_PICKER_YEAR_PAGE_YEARS)
    }

    /// Returns `true` when the year-grid chevrons may page one decade
    /// backwards inside the bounds: an earlier selectable year must
    /// exist before this page starts.
    #[must_use]
    pub fn can_previous_decade(&self) -> bool {
        self.min_date
            .is_none_or(|min| self.decade_start() > min.year)
    }

    /// Returns `true` when the year-grid chevrons may page one decade
    /// forwards inside the bounds: a later selectable year must exist
    /// at or after the next page starts.
    #[must_use]
    pub fn can_next_decade(&self) -> bool {
        self.max_date.is_none_or(|max| {
            self.decade_start()
                .saturating_add(DATE_PICKER_YEAR_PAGE_YEARS)
                <= max.year
        })
    }

    /// Sets the current date that is outlined in the calendar.
    ///
    /// Mirrors `CalendarDatePicker.currentDate`; today's outline is skipped
    /// when the day is also selected.
    #[must_use]
    pub const fn with_today(mut self, date: Md3Date) -> Self {
        self.today = Some(date);
        self
    }

    /// Sets the locale used for the week start and weekday/month labels.
    ///
    /// Spawning a picker through
    /// [`Md3DatePicker::spawn`](super::date_builder::Md3DatePicker::spawn)
    /// replaces this with the theme locale (kept live afterwards by the
    /// frame sync), so set the theme locale for spawned pickers and this
    /// value for state-only calendar grids.
    #[must_use]
    pub fn with_locale(mut self, locale: Locale) -> Self {
        self.locale = locale;
        self
    }

    /// Clamps the visible calendar page into the configured bounds
    /// (md-inputs WP-9/DP2): months before [`Self::min_date`] or after
    /// [`Self::max_date`] are pulled back to the bound's month, so the
    /// painted page always intersects the selectable range.
    pub fn clamp_visible_to_bounds(&mut self) {
        self.visible_month = self.visible_month.clamp(1, 12);
        if let Some(min) = self.min_date
            && (self.visible_year, self.visible_month) < (min.year, min.month)
        {
            self.visible_year = min.year;
            self.visible_month = min.month;
        }
        if let Some(max) = self.max_date
            && (self.visible_year, self.visible_month) > (max.year, max.month)
        {
            self.visible_year = max.year;
            self.visible_month = max.month;
        }
    }

    /// Sets the visible calendar month (clamped to the bounds).
    pub fn show_month(&mut self, year: i32, month: u8) {
        self.visible_year = year;
        self.visible_month = month.clamp(1, 12);
        self.clamp_visible_to_bounds();
    }

    /// Moves the visible calendar page one month backwards, stopping
    /// at the minimum bound's month.
    pub fn previous_month(&mut self) {
        if self.visible_month <= 1 {
            self.visible_year = self.visible_year.saturating_sub(1);
            self.visible_month = 12;
        } else {
            self.visible_month -= 1;
        }
        self.clamp_visible_to_bounds();
    }

    /// Moves the visible calendar page one month forwards, stopping
    /// at the maximum bound's month.
    pub fn next_month(&mut self) {
        if self.visible_month >= 12 {
            self.visible_year = self.visible_year.saturating_add(1);
            self.visible_month = 1;
        } else {
            self.visible_month += 1;
        }
        self.clamp_visible_to_bounds();
    }

    /// Returns `true` when paging one month backwards stays inside the
    /// configured bounds.
    ///
    /// Flutter disables the previous-month button at its `firstDate`; the crate
    /// derives the same limit from [`Self::min_date`].
    #[must_use]
    pub fn can_previous_month(&self) -> bool {
        self.min_date
            .is_none_or(|min| (self.visible_year, self.visible_month) > (min.year, min.month))
    }

    /// Returns `true` when paging one month forwards stays inside the
    /// configured bounds.
    #[must_use]
    pub fn can_next_month(&self) -> bool {
        self.max_date
            .is_none_or(|max| (self.visible_year, self.visible_month) < (max.year, max.month))
    }

    /// Returns `true` when `date` satisfies every configured constraint.
    ///
    /// That covers the minimum, maximum, and disabled date constraints,
    /// plus the optional `selectable_day` / `selectable_range`
    /// predicates (md-inputs WP-9/DP2). The range predicate (WP-11/T22)
    /// additionally receives the current pending selection
    /// (`Some(start)`, `end`) exactly like Flutter's `_isDaySelectable`
    /// (`date_picker.dart:1590-1598`).
    #[must_use]
    pub fn is_date_enabled(&self, date: Md3Date) -> bool {
        if let Some(min) = self.min_date
            && date_key(date) < date_key(min)
        {
            return false;
        }
        if let Some(max) = self.max_date
            && date_key(date) > date_key(max)
        {
            return false;
        }
        if self
            .disabled_dates
            .iter()
            .any(|disabled| date_key(*disabled) == date_key(date))
        {
            return false;
        }
        if let Some(predicate) = self.selectable_day
            && !predicate(date)
        {
            return false;
        }
        if let Some(predicate) = self.selectable_range
            && !predicate(date, Some(self.selection.start()), self.selection.end())
        {
            return false;
        }
        true
    }

    /// Selects `date` when it satisfies the constraints.
    ///
    /// Single-date pickers replace the current date. Range pickers set the
    /// start date on the first pick and the end date on the second pick; a
    /// pick before the current start swaps the two dates. A third pick starts a
    /// new range.
    ///
    /// Returns `true` when the selection changed.
    ///
    /// Only dates on the visible calendar page are selectable. Flutter leaves
    /// adjacent-month cells blank, so a tap on one cannot change the selection
    /// or the displayed month.
    #[must_use]
    pub fn select(&mut self, date: Md3Date) -> bool {
        if date.year != self.visible_year || date.month != self.visible_month {
            return false;
        }
        if !self.is_date_enabled(date) {
            return false;
        }

        match &mut self.selection {
            Md3DatePickerSelection::Single(current) => {
                if date_key(*current) == date_key(date) {
                    return false;
                }
                *current = date;
            }
            Md3DatePickerSelection::Range(start, end) => match end {
                None if date_key(date) < date_key(*start) => {
                    *end = Some(*start);
                    *start = date;
                }
                None => {
                    *end = Some(date);
                }
                Some(_) => {
                    *start = date;
                    *end = None;
                }
            },
        }
        true
    }

    /// Builds the semantic pick event.
    #[must_use]
    pub const fn picked_event(&self, entity: Entity) -> Md3DatePicked {
        Md3DatePicked {
            entity,
            start: self.selection.start(),
            end: self.selection.end(),
        }
    }

    /// Returns the six-week calendar grid for the visible month.
    ///
    /// Leading and trailing cells that belong to adjacent months are `None`.
    /// The grid always contains [`DATE_PICKER_GRID_CELLS`] entries. The first
    /// column is the first weekday of [`Self::locale`], so Sunday-start
    /// locales (such as `en-US` and the default `en`) produce the legacy
    /// Sunday-first grid while Monday-start locales shift every week by one.
    #[must_use]
    pub fn calendar_grid(&self) -> Vec<Option<Md3Date>> {
        let first = Md3Date::new(self.visible_year, self.visible_month, 1);
        let week_start = weekday_sunday0(first_weekday_of_locale(&self.locale));
        let leading = usize::from((weekday(first) + 7 - week_start) % 7);
        let days = Md3Date::days_in_month(first.year, first.month);
        Vec::from_fn(DATE_PICKER_GRID_CELLS, |index| {
            let day = index
                .checked_sub(leading)
                .and_then(|offset| offset.checked_add(1))?;
            let day = u8::try_from(day).ok()?;
            (day <= days).then_some(Md3Date::new(first.year, first.month, day))
        })
    }

    /// Returns the localized narrow weekday labels in column order
    /// (md-inputs WP-9/DP4: single initials such as `S`/`M`).
    ///
    /// Column `0` is the first weekday of [`Self::locale`], matching
    /// [`Self::calendar_grid`]. Each label is derived by formatting a real
    /// date with that weekday: `2023-01-01` was a Sunday, so day
    /// `1 + sunday0` of January 2023 carries the wanted weekday.
    #[must_use]
    pub fn weekday_labels(&self) -> [String; 7] {
        let first = weekday_sunday0(first_weekday_of_locale(&self.locale));
        core::array::from_fn(|column| {
            let offset = u8::try_from(column).unwrap_or_default();
            let sunday0 = (first + offset) % 7;
            let date = Md3Date::new(2023, 1, 1 + sunday0);
            date.to_civil_jiff().map_or_else(String::new, |civil| {
                format_weekday(civil, &self.locale, WeekdayWidth::Narrow)
            })
        })
    }

    /// Returns the weekday labels in *visual* column order for the
    /// given layout direction (md-inputs WP-13/X3): under RTL the
    /// columns mirror, so the label sequence reverses.
    #[must_use]
    pub fn weekday_labels_visual(&self, rtl: bool) -> [String; 7] {
        let labels = self.weekday_labels();
        if rtl {
            core::array::from_fn(|index| labels[6 - index].clone())
        } else {
            labels
        }
    }

    /// Returns the localized wide month name of the visible calendar page
    /// (for example `August`).
    ///
    /// The painted picker header shows this name next to the year; the
    /// editable date input keeps its ISO `yyyy-mm-dd` contract.
    #[must_use]
    pub fn month_name(&self) -> String {
        format_month_name(
            self.visible_year,
            self.visible_month,
            &self.locale,
            MonthWidth::Wide,
        )
    }

    /// Returns the number of selectable days in the visible month.
    #[must_use]
    pub fn enabled_day_count(&self) -> usize {
        self.calendar_grid()
            .into_iter()
            .flatten()
            .filter(|date| self.is_date_enabled(*date))
            .count()
    }

    /// Returns `true` when `date` lies strictly between the two range
    /// endpoints.
    ///
    /// The interior band is painted with `secondaryContainer`, while the two
    /// endpoints keep the `primary` selection circles
    /// (`calendar_date_picker.dart` range selection).
    #[must_use]
    pub fn is_in_range(&self, date: Md3Date) -> bool {
        let Some(end) = self.selection.end() else {
            return false;
        };
        let start = self.selection.start();
        let (low, high) = if date_key(start) <= date_key(end) {
            (start, end)
        } else {
            (end, start)
        };
        date_key(low) < date_key(date) && date_key(date) < date_key(high)
    }
}

/// English month names accepted as a fallback in every locale,
/// pre-lowercased (`parse_named_date_text` matches against the
/// lowercased input, PERF-MD3-02): storing the lowercase forms as
/// `&'static str` keeps the English fallback allocation-free instead
/// of `to_owned()` + `to_lowercase()` per name and per parse.
const EN_MONTH_NAMES_WIDE_LOWER: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
/// Abbreviated English month names, pre-lowercased for the same
/// allocation-free fallback as `EN_MONTH_NAMES_WIDE_LOWER`.
const EN_MONTH_NAMES_ABBREVIATED_LOWER: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// Parses a typed date for the input presentation.
///
/// Accepted shapes (all validated against the real civil calendar, so
/// `2026-02-30` is rejected rather than clamped), in the order tried
/// (md-inputs WP-10/DP5):
///
/// 1. the locale's compact short form (`8/31/26`, `31.08.26`) via the
///    foundation [`parse_date_compact`], whose field order is derived
///    from ICU probe formatting;
/// 2. locale numeric forms: ISO `YYYY-MM-DD` (single-digit month/day
///    tolerated), then day-first (`DD/MM/YYYY` and friends) for the
///    common day-first locales (see `numeric_date_is_day_first`) or
///    `MM/DD/YYYY` otherwise, with `-`, `/`, or `.` separators (the
///    swapped reading is tried when the locale reading is not a real
///    date);
/// 3. a month name plus day and year in any order, e.g. `Aug 31, 2026`
///    or `31. August 2026` — locale month names (wide and abbreviated)
///    and English month names are matched case-insensitively on word
///    boundaries, longest match wins.
///
/// ISO keeps working as a documented Bevy extension in last position
/// (Flutter's localized parser is the model for layers 1–3); the
/// numeric layer already covers ISO spellings, so the order only
/// decides genuinely ambiguous inputs.
pub(super) fn parse_date_text(text: &str, locale: &Locale) -> Option<Md3Date> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    parse_date_compact(text, locale)
        .map(Md3Date::from_jiff)
        .or_else(|| parse_numeric_date_text(text, locale))
        .or_else(|| parse_named_date_text(text, locale))
}

/// Builds a validated date from components, or `None` when invalid.
fn validated_date(year: i32, month: u8, day: u8) -> Option<Md3Date> {
    civil_date(year, month, day).map(|_| Md3Date { year, month, day })
}

/// Returns `true` when numeric dates in `locale` read day-first.
///
/// Common day-first locales by CLDR frequency — a deliberately
/// non-exhaustive list, not a full CLDR table:
///
/// - the European day-first languages (`de`, `fr`, `es`, `it`, `nl`,
///   `pt`, `da`, `sv`, `pl`, `cs`, `sk`, `fi`, `nb`, `nn`, `hr`, `sl`,
///   `et`, `lv`, `lt`, `ro`, `el`) plus `tr`, `id`, and `vi`;
/// - the day-first English regions `en-GB`/`en-AU`/`en-NZ`/`en-IE`.
///
/// Everything else (default `en-US`, `fil`/`tl` for the Philippines,
/// `zh`, `ja`, …) stays month-first. The swapped reading is still
/// tried when the locale reading is not a real date, so this choice
/// only decides genuinely ambiguous inputs such as `05/06/2026`.
pub(super) fn numeric_date_is_day_first(locale: &Locale) -> bool {
    if locale.language() == "en" {
        // Region subtag is the second `-`-separated component.
        return matches!(
            locale.as_str().split('-').nth(1),
            Some("GB" | "AU" | "NZ" | "IE")
        );
    }
    matches!(
        locale.language(),
        "de" | "fr"
            | "es"
            | "it"
            | "nl"
            | "pt"
            | "da"
            | "sv"
            | "pl"
            | "cs"
            | "sk"
            | "fi"
            | "nb"
            | "nn"
            | "hr"
            | "sl"
            | "et"
            | "lv"
            | "lt"
            | "ro"
            | "el"
            | "tr"
            | "id"
            | "vi"
    )
}

/// Parses the numeric (`YYYY-MM-DD` / `DD.MM.YYYY` / `MM/DD/YYYY`) shapes.
fn parse_numeric_date_text(text: &str, locale: &Locale) -> Option<Md3Date> {
    let parts: Vec<&str> = text.split(['-', '/', '.']).collect();
    if parts.len() != 3
        || parts
            .iter()
            .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let numbers: Option<Vec<i64>> = parts.iter().map(|part| part.parse().ok()).collect();
    let numbers = numbers?;
    let to_u8 = |value: i64| u8::try_from(value).ok();
    if parts[0].len() == 4 {
        let (year, month, day) = (numbers[0], to_u8(numbers[1])?, to_u8(numbers[2])?);
        let year = i32::try_from(year).ok()?;
        return validated_date(year, month, day);
    }
    if parts[2].len() != 4 {
        return None;
    }
    let year = i32::try_from(numbers[2]).ok()?;
    let (first, second) = (to_u8(numbers[0])?, to_u8(numbers[1])?);
    // Locale reading first (day-first locales: day.month.year,
    // otherwise month/day), then the swapped reading when the first is
    // not a real date.
    let (month_first, day_first) = if numeric_date_is_day_first(locale) {
        (second, first)
    } else {
        (first, second)
    };
    validated_date(year, month_first, day_first)
        .or_else(|| validated_date(year, day_first, month_first))
}

/// Records the longest boundary-delimited `needle` match in `lower`
/// into `best` (`(byte length, byte start, month)`, PERF-MD3-02): a
/// match counts only when the neighbouring characters (if any) are
/// not alphabetic, and only a strictly longer match replaces the
/// incumbent, so equal-length ties keep the earliest candidate in
/// iteration order.
fn record_month_match(best: &mut Option<(usize, usize, u8)>, lower: &str, needle: &str, month: u8) {
    if needle.is_empty() {
        return;
    }
    for (start, _) in lower.match_indices(needle) {
        let before_ok = lower[..start]
            .chars()
            .next_back()
            .is_none_or(|ch| !ch.is_alphabetic());
        let after = lower.get(start + needle.len()..);
        let after_ok = after
            .and_then(|rest| rest.chars().next())
            .is_none_or(|ch| !ch.is_alphabetic());
        if before_ok && after_ok && best.is_none_or(|(len, _, _)| needle.len() > len) {
            *best = Some((needle.len(), start, month));
        }
    }
}

/// Parses the month-name shapes (`Aug 31, 2026`, `31. August 2026`).
fn parse_named_date_text(text: &str, locale: &Locale) -> Option<Md3Date> {
    let lower = text.to_lowercase();
    // Longest boundary-delimited month-name match wins. The English
    // fallback names are pre-lowercased `&'static str`s (no allocation);
    // only the localized names are formatted and lowercased, once per
    // name and parse (PERF-MD3-02). Iteration order (localized wide,
    // localized abbreviated, English wide, English abbreviated, month
    // ascending) decides equal-length ties exactly as before.
    let mut best: Option<(usize, usize, u8)> = None;
    for month in 1..=12_u8 {
        let index = usize::from(month - 1);
        let localized_wide =
            format_month_name(2000, month, locale, MonthWidth::Wide).to_lowercase();
        record_month_match(&mut best, &lower, &localized_wide, month);
        let localized_abbreviated =
            format_month_name(2000, month, locale, MonthWidth::Abbreviated).to_lowercase();
        record_month_match(&mut best, &lower, &localized_abbreviated, month);
        record_month_match(&mut best, &lower, EN_MONTH_NAMES_WIDE_LOWER[index], month);
        record_month_match(
            &mut best,
            &lower,
            EN_MONTH_NAMES_ABBREVIATED_LOWER[index],
            month,
        );
    }
    let (name_len, name_start, month) = best?;
    // `name_start`/`name_len` are byte offsets into `lower`; slicing the
    // original `text` with them panics (or cuts mid-character) whenever
    // `to_lowercase()` changed a byte length (e.g. 'İ' -> "i\u{0307}").
    let rest = format!(
        "{}{}",
        &lower[..name_start],
        &lower[name_start + name_len..]
    );
    let mut numbers: Vec<(usize, i64)> = Vec::new();
    let mut current = String::new();
    for ch in rest.chars() {
        if ch.is_ascii_digit() {
            current.push(ch);
        } else if !current.is_empty() {
            numbers.push((current.len(), current.parse().ok()?));
            current.clear();
        }
    }
    if !current.is_empty() {
        numbers.push((current.len(), current.parse().ok()?));
    }
    if numbers.len() != 2 {
        return None;
    }
    let (year, day) = if numbers[0].0 == 4 {
        (
            i32::try_from(numbers[0].1).ok()?,
            u8::try_from(numbers[1].1).ok()?,
        )
    } else if numbers[1].0 == 4 {
        (
            i32::try_from(numbers[1].1).ok()?,
            u8::try_from(numbers[0].1).ok()?,
        )
    } else {
        return None;
    };
    validated_date(year, month, day)
}

/// Returns the Sunday-first index of a `jiff` weekday.
const fn weekday_sunday0(day: Weekday) -> u8 {
    match day {
        Weekday::Sunday => 0,
        Weekday::Monday => 1,
        Weekday::Tuesday => 2,
        Weekday::Wednesday => 3,
        Weekday::Thursday => 4,
        Weekday::Friday => 5,
        Weekday::Saturday => 6,
    }
}

/// Returns the day-of-week index of `date`, where `0` is Sunday and `6` is
/// Saturday.
///
/// Delegates to [`Md3Date::weekday`], which is backed by the foundation
/// `jiff` civil calendar.
#[must_use]
pub fn weekday(date: Md3Date) -> u8 {
    date.weekday()
}

/// Comparable integer key for date ordering.
pub(super) fn date_key(date: Md3Date) -> i64 {
    i64::from(date.year) * 10_000 + i64::from(date.month) * 100 + i64::from(date.day)
}

/// Returns `true` when `date` is an endpoint of the current selection.
pub(super) fn is_selected_date(state: &Md3DatePickerState, date: Md3Date) -> bool {
    let key = date_key(date);
    date_key(state.selection.start()) == key
        || state
            .selection
            .end()
            .is_some_and(|end| date_key(end) == key)
}

/// Returns `date` shifted by `days` calendar days (negative moves
/// backwards), or `None` when the result leaves the supported range.
///
/// Used by grid arrow navigation (md-inputs WP-9/DP4), where callers
/// only pass ±1/±7; the loop stays bounded by the civil range checks
/// in [`Md3Date::days_in_month`] arithmetic below.
#[must_use]
pub(super) fn shift_date(date: Md3Date, days: i32) -> Option<Md3Date> {
    let Md3Date {
        mut year,
        mut month,
        mut day,
    } = date;
    let step = days.signum();
    for _ in 0..days.unsigned_abs() {
        if step > 0 {
            day += 1;
            if day > Md3Date::days_in_month(year, month) {
                day = 1;
                month += 1;
                if month > 12 {
                    month = 1;
                    year = year.checked_add(1)?;
                }
            }
        } else if step < 0 {
            if day <= 1 {
                month -= 1;
                if month == 0 {
                    month = 12;
                    year = year.checked_sub(1)?;
                }
                day = Md3Date::days_in_month(year, month);
            } else {
                day -= 1;
            }
        }
    }
    Some(Md3Date { year, month, day })
}

/// Formats the dialog headline of the pending selection
/// (md-inputs WP-10/DP3): Flutter's `formatMediumDate` of the start
/// (or single) date — abbreviated weekday, abbreviated month and
/// day, no year (`Fri, May 17`) — and for ranges `start – end` with
/// the end empty while the range is incomplete, mirroring Flutter's
/// range dialog headline.
#[must_use]
pub(super) fn date_headline(state: &Md3DatePickerState) -> String {
    let start = date_headline_label(state.selection.start(), &state.locale);
    match state.selection {
        Md3DatePickerSelection::Single(_) => start,
        Md3DatePickerSelection::Range(_, end) => end.map_or_else(
            || format!("{start} \u{2013} "),
            |end| {
                format!(
                    "{start} \u{2013} {}",
                    date_headline_label(end, &state.locale)
                )
            },
        ),
    }
}

/// Formats one headline endpoint the way Flutter's
/// `MaterialLocalizations.formatMediumDate` does (`EEE, MMMd` in
/// `en_US`, e.g. `Fri, May 17`): abbreviated weekday plus abbreviated
/// month and day, without the year. Dates the civil calendar cannot
/// represent fall back to the medium semantics label.
fn date_headline_label(date: Md3Date, locale: &Locale) -> String {
    date.to_civil_jiff().map_or_else(
        || date_label(date, locale),
        |civil| {
            format!(
                "{}, {} {}",
                format_weekday(civil, locale, WeekdayWidth::Abbreviated),
                format_month_name(date.year, date.month, locale, MonthWidth::Abbreviated),
                date.day
            )
        },
    )
}

/// Formats the accessible label of one calendar day in `locale`'s
/// medium date style (`format_date_medium`, e.g. `Aug 31, 2026` /
/// `31.08.2026`), falling back to ISO for dates the civil calendar
/// cannot represent. The visible day number stays ASCII digits
/// (Flutter behaviour); only this screen-reader label is localized.
pub(super) fn date_label(date: Md3Date, locale: &Locale) -> String {
    date.to_civil_jiff().map_or_else(
        || {
            let Md3Date { year, month, day } = date;
            format!("{year:04}-{month:02}-{day:02}")
        },
        |civil| format_date_medium(civil, locale),
    )
}

/// Formats the three-part semantics label of one calendar day
/// (md-inputs WP-9/DP4): `<weekday>, <medium date>` plus the localized
/// today marker when `date` is [`Md3DatePickerState::today`], e.g.
/// `Monday, Aug 31, 2026, Today`. Selection state travels in the
/// accessibility node's selected flag, not the label.
pub(super) fn date_semantics_label(state: &Md3DatePickerState, date: Md3Date) -> String {
    let medium = date_label(date, &state.locale);
    // Out-of-range years cannot format a weekday; the medium ISO date
    // alone remains (same fallback as `date_label`).
    let mut label = date.to_civil_jiff().map_or_else(
        || medium.clone(),
        |civil| {
            format!(
                "{}, {medium}",
                format_weekday(civil, &state.locale, WeekdayWidth::Wide)
            )
        },
    );
    if state
        .today
        .is_some_and(|today| date_key(today) == date_key(date))
    {
        label.push_str(", ");
        label.push_str(md3_builtin_label(&state.locale, Md3BuiltInLabel::Today));
    }
    label
}

#[cfg(test)]
mod tests {
    use super::{
        Md3DatePickerEntryMode, Md3DatePickerMode, Md3DatePickerState, parse_date_text,
        parse_named_date_text,
    };
    use crate::core::events::Md3Date;
    use bevy_ui_foundation::date::Locale;

    fn locale(tag: &str) -> Locale {
        Locale::parse(tag).unwrap_or_default()
    }

    #[test]
    fn date_text_parses_iso_and_locale_shapes() {
        let en = Locale::default();
        assert_eq!(
            parse_date_text("2026-08-31", &en),
            Some(Md3Date {
                year: 2026,
                month: 8,
                day: 31
            })
        );
        assert_eq!(
            parse_date_text("Aug 31, 2026", &en),
            Some(Md3Date {
                year: 2026,
                month: 8,
                day: 31
            })
        );
        assert_eq!(
            parse_date_text("08/31/2026", &en),
            Some(Md3Date {
                year: 2026,
                month: 8,
                day: 31
            })
        );
        assert_eq!(
            parse_date_text("31.08.2026", &locale("de-DE")),
            Some(Md3Date {
                year: 2026,
                month: 8,
                day: 31
            })
        );
        // Ambiguous numeric dates follow the locale reading: fr-FR and
        // en-GB are day-first, en-US stays month-first.
        assert_eq!(
            parse_date_text("05/06/2026", &locale("fr-FR")),
            Some(Md3Date {
                year: 2026,
                month: 6,
                day: 5
            })
        );
        assert_eq!(
            parse_date_text("05/06/2026", &locale("en-GB")),
            Some(Md3Date {
                year: 2026,
                month: 6,
                day: 5
            })
        );
        assert_eq!(
            parse_date_text("05/06/2026", &en),
            Some(Md3Date {
                year: 2026,
                month: 5,
                day: 6
            })
        );
        assert_eq!(
            parse_date_text("31. August 2026", &locale("de-DE")),
            Some(Md3Date {
                year: 2026,
                month: 8,
                day: 31
            })
        );
    }

    #[test]
    fn parse_named_date_text_does_not_panic_when_to_lowercase_expands_bytes() {
        // 'İ' (2 bytes) lowercases to "i\u{0307}" (3 bytes), shifting the
        // month-name byte offsets found in the lowercased text; those
        // offsets must slice the lowercased string, not the original.
        let en = Locale::default();
        assert_eq!(
            parse_named_date_text("İ Aug 31, 2026", &en),
            Some(Md3Date {
                year: 2026,
                month: 8,
                day: 31
            })
        );
        // A multi-byte non-alphabetic character right after the month
        // made the stale offsets cut mid-character in the original text.
        assert_eq!(
            parse_named_date_text("İ Aug—31, 2026", &en),
            Some(Md3Date {
                year: 2026,
                month: 8,
                day: 31
            })
        );
    }

    #[test]
    fn parse_named_date_text_keeps_longest_match_and_boundaries() {
        // PERF-MD3-02 (static English names): the wide English name
        // still wins over its abbreviation on the boundary rule, the
        // English fallback still applies in a non-English locale, and
        // alphabetic neighbours still reject a candidate outright.
        let en = Locale::default();
        assert_eq!(
            parse_named_date_text("August 31, 2026", &en),
            Some(Md3Date {
                year: 2026,
                month: 8,
                day: 31
            })
        );
        assert_eq!(
            parse_named_date_text("September 5, 2026", &locale("fr-FR")),
            Some(Md3Date {
                year: 2026,
                month: 9,
                day: 5
            })
        );
        assert_eq!(parse_named_date_text("Augx 31, 2026", &en), None);
        assert_eq!(parse_named_date_text("xAug 31, 2026", &en), None);
    }

    #[test]
    fn date_text_rejects_invalid_dates() {
        let en = Locale::default();
        assert_eq!(parse_date_text("2026-02-30", &en), None);
        assert_eq!(parse_date_text("2026-13-01", &en), None);
        assert_eq!(parse_date_text("2023-02-29", &en), None);
        assert_eq!(parse_date_text("hello", &en), None);
        assert_eq!(parse_date_text("", &en), None);
        assert_eq!(
            parse_date_text("2024-02-29", &en),
            Some(Md3Date {
                year: 2024,
                month: 2,
                day: 29
            })
        );
    }

    fn weekdays_only(date: Md3Date) -> bool {
        // Sunday0 index: 0 = Sunday, 6 = Saturday.
        !matches!(super::weekday(date), 0 | 6)
    }

    /// Hostel rule (md-inputs WP-11/T22; Flutter docs example,
    /// `date_picker.dart:1055-1057`): 2026-08-15 is a blocked night the
    /// host knows statically, so from a 2026-08-10 start no end date
    /// after the gap may be chosen.
    fn no_end_after_gap(day: Md3Date, start: Option<Md3Date>, _end: Option<Md3Date>) -> bool {
        let blocked = Md3Date::new(2026, 8, 15);
        !(start.is_some_and(|start| {
            super::date_key(start) == super::date_key(Md3Date::new(2026, 8, 10))
        }) && super::date_key(day) > super::date_key(blocked))
    }

    /// Rejects candidates after the already-pending end, proving the
    /// predicate receives the current end as well as the start.
    fn not_after_selected_end(day: Md3Date, _start: Option<Md3Date>, end: Option<Md3Date>) -> bool {
        end.is_none_or(|end| super::date_key(day) <= super::date_key(end))
    }

    #[test]
    fn range_predicate_receives_selection_and_rejects_end_after_gap() {
        let start = Md3Date::new(2026, 8, 10);
        let before_gap = Md3Date::new(2026, 8, 14);
        let after_gap = Md3Date::new(2026, 8, 16);
        let mut state = Md3DatePickerState::new_range(Md3DatePickerMode::Modal, start, None)
            .with_selectable_range(no_end_after_gap);
        assert!(state.is_date_enabled(before_gap), "end before the gap");
        assert!(
            !state.is_date_enabled(after_gap),
            "end after the blocked 2026-08-15 rejected from a 2026-08-10 start"
        );
        // select() goes through the same context-aware check.
        assert!(!state.select(after_gap), "past-gap pick refused");
        assert!(state.select(before_gap), "in-gap pick accepted");
        assert_eq!(state.selection.end(), Some(before_gap));
        // The rule is start-relative: from a later start the same day
        // is selectable again.
        let later = Md3DatePickerState::new_range(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 8, 20),
            None,
        )
        .with_selectable_range(no_end_after_gap);
        assert!(later.is_date_enabled(Md3Date::new(2026, 8, 21)));
        // The pending end is fed too: with Aug 20 already the end, a
        // candidate after it is rejected.
        let completed = Md3DatePickerState::new_range(
            Md3DatePickerMode::Modal,
            start,
            Some(Md3Date::new(2026, 8, 20)),
        )
        .with_selectable_range(not_after_selected_end);
        assert!(completed.is_date_enabled(Md3Date::new(2026, 8, 19)));
        assert!(
            !completed.is_date_enabled(Md3Date::new(2026, 8, 21)),
            "candidate after the pending end rejected"
        );
    }

    #[test]
    fn selectable_predicates_gate_dates_alongside_the_denylist() {
        let monday = Md3Date::new(2026, 8, 31);
        let saturday = Md3Date::new(2026, 8, 29);
        let state = Md3DatePickerState::new_single(Md3DatePickerMode::Modal, monday)
            .with_selectable_day(weekdays_only)
            .with_disabled_date(Md3Date::new(2026, 9, 1));
        assert!(state.is_date_enabled(monday));
        assert!(
            !state.is_date_enabled(saturday),
            "weekend rejected by predicate"
        );
        assert!(
            !state.is_date_enabled(Md3Date::new(2026, 9, 1)),
            "denylisted Tuesday rejected"
        );
        // Bounds still win over a permissive predicate.
        let bounded = state.with_min_date(Md3Date::new(2026, 8, 31));
        assert!(!bounded.is_date_enabled(Md3Date::new(2026, 8, 28)));
    }

    #[test]
    fn visible_page_clamps_to_bounds() {
        let mut state =
            Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 6, 15))
                .with_min_date(Md3Date::new(2026, 3, 10))
                .with_max_date(Md3Date::new(2026, 9, 20));
        state.show_month(2026, 1);
        assert_eq!((state.visible_year, state.visible_month), (2026, 3));
        state.show_month(2027, 5);
        assert_eq!((state.visible_year, state.visible_month), (2026, 9));
        state.previous_month();
        assert_eq!((state.visible_year, state.visible_month), (2026, 8));
        for _ in 0..12 {
            state.previous_month();
        }
        assert_eq!(
            (state.visible_year, state.visible_month),
            (2026, 3),
            "paging stops at the minimum month"
        );
    }

    #[test]
    fn headline_uses_medium_date_without_year() {
        // Flutter's dialog headline is `formatMediumDate`:
        // abbreviated weekday + abbreviated month/day, no year.
        let single =
            Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2024, 5, 17));
        assert_eq!(super::date_headline(&single), "Fri, May 17");
        let range = Md3DatePickerState::new_range(
            Md3DatePickerMode::Modal,
            Md3Date::new(2024, 5, 17),
            Some(Md3Date::new(2024, 5, 22)),
        );
        assert_eq!(
            super::date_headline(&range),
            "Fri, May 17 \u{2013} Wed, May 22"
        );
        let incomplete = Md3DatePickerState::new_range(
            Md3DatePickerMode::Modal,
            Md3Date::new(2024, 5, 17),
            None,
        );
        assert_eq!(super::date_headline(&incomplete), "Fri, May 17 \u{2013} ");
    }

    #[test]
    fn semantics_label_is_three_part_with_today_suffix() {
        let today = Md3Date::new(2026, 8, 31); // a Monday
        let state =
            Md3DatePickerState::new_single(Md3DatePickerMode::Modal, today).with_today(today);
        assert_eq!(
            super::date_semantics_label(&state, today),
            "Monday, Aug 31, 2026, Today"
        );
        assert_eq!(
            super::date_semantics_label(&state, Md3Date::new(2026, 9, 1)),
            "Tuesday, Sep 1, 2026"
        );
    }

    #[test]
    fn shift_date_crosses_months_years_and_leap_day() {
        assert_eq!(
            super::shift_date(Md3Date::new(2024, 2, 28), 1),
            Some(Md3Date::new(2024, 2, 29))
        );
        assert_eq!(
            super::shift_date(Md3Date::new(2024, 3, 1), -1),
            Some(Md3Date::new(2024, 2, 29))
        );
        assert_eq!(
            super::shift_date(Md3Date::new(2026, 1, 1), -1),
            Some(Md3Date::new(2025, 12, 31))
        );
        assert_eq!(
            super::shift_date(Md3Date::new(2026, 8, 31), 7),
            Some(Md3Date::new(2026, 9, 7))
        );
        assert_eq!(
            super::shift_date(Md3Date::new(2026, 8, 31), 0),
            Some(Md3Date::new(2026, 8, 31))
        );
    }

    #[test]
    fn selecting_the_same_single_date_is_a_noop() {
        let mut state =
            Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 1, 15));
        assert!(!state.select(Md3Date::new(2026, 1, 15)));
        assert!(state.select(Md3Date::new(2026, 1, 20)));
        assert_eq!(state.selection.start(), Md3Date::new(2026, 1, 20));
    }

    /// WP-23-14/MAT-07: `Modal` is Flutter's default presentation —
    /// calendar entry mode with the header toggle — while the
    /// legacy `ModalInput` shorthand keeps its input-first start.
    /// The `Only` modes and the docked picker never toggle.
    #[test]
    fn entry_mode_defaults_follow_flutter_and_legacy_modes() {
        let date = Md3Date::new(2026, 8, 31);
        let modal = Md3DatePickerState::new_single(Md3DatePickerMode::Modal, date);
        assert_eq!(modal.initial_entry_mode, Md3DatePickerEntryMode::Calendar);
        assert!(!modal.input_active(), "Flutter default starts calendar");
        assert!(modal.has_input_toggle(), "Modal toggles like Flutter");
        assert!(Md3DatePickerMode::Modal.has_input_toggle());

        let modal_input = Md3DatePickerState::new_single(Md3DatePickerMode::ModalInput, date);
        assert_eq!(
            modal_input.initial_entry_mode,
            Md3DatePickerEntryMode::Input
        );
        assert!(modal_input.input_active(), "legacy input-first start");
        assert!(modal_input.has_input_toggle());

        for (mode, input) in [
            (Md3DatePickerMode::CalendarOnly, false),
            (Md3DatePickerMode::InputOnly, true),
            (Md3DatePickerMode::Docked, false),
        ] {
            let state = Md3DatePickerState::new_single(mode, date);
            assert_eq!(state.input_active(), input, "{mode:?} fixed presentation");
            assert!(!state.has_input_toggle(), "{mode:?} never toggles");
        }
    }

    /// WP-23-14/MAT-07: the entry mode is separate from the
    /// presentation mode, so `Modal` can start in input (and
    /// `ModalInput` in calendar), the live toggle state follows an
    /// explicit entry mode, and the `Only` entry modes fix the
    /// presentation inside a toggleable family.
    #[test]
    fn initial_entry_mode_is_separate_from_the_presentation_mode() {
        let date = Md3Date::new(2026, 8, 31);
        let input_first = Md3DatePickerState::new_single(Md3DatePickerMode::Modal, date)
            .with_initial_entry_mode(Md3DatePickerEntryMode::Input);
        assert_eq!(input_first.mode, Md3DatePickerMode::Modal);
        assert!(input_first.input_active());
        assert!(input_first.has_input_toggle());

        let calendar_first = Md3DatePickerState::new_single(Md3DatePickerMode::ModalInput, date)
            .with_initial_entry_mode(Md3DatePickerEntryMode::Calendar);
        assert!(!calendar_first.input_active());
        assert!(calendar_first.has_input_toggle());

        let fixed_calendar = Md3DatePickerState::new_single(Md3DatePickerMode::Modal, date)
            .with_initial_entry_mode(Md3DatePickerEntryMode::CalendarOnly);
        assert!(!fixed_calendar.input_active());
        assert!(
            !fixed_calendar.has_input_toggle(),
            "CalendarOnly entry mode removes the toggle"
        );

        let fixed_input = Md3DatePickerState::new_single(Md3DatePickerMode::Modal, date)
            .with_initial_entry_mode(Md3DatePickerEntryMode::InputOnly);
        assert!(fixed_input.input_active());
        assert!(!fixed_input.has_input_toggle());

        // The fixed presentation modes override the entry mode.
        let docked = Md3DatePickerState::new_single(Md3DatePickerMode::Docked, date)
            .with_initial_entry_mode(Md3DatePickerEntryMode::Input);
        assert!(
            !docked.input_active(),
            "docked inline picker stays a calendar"
        );
    }

    /// WP-23-14/MAT-08: `seed_is_valid` mirrors Flutter's
    /// constructor asserts (`date_picker.dart:341-349`): ordered
    /// bounds, the seed inside them, and the selectable predicate
    /// accepting the seed.
    #[test]
    fn seed_is_valid_mirrors_the_flutter_constructor_asserts() {
        let first = Md3Date::new(2026, 1, 10);
        let last = Md3Date::new(2026, 12, 20);
        let inside =
            Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 6, 15))
                .with_bounds(first, last);
        assert!(inside.seed_is_valid(), "seed inside ordered bounds");

        let reversed =
            Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 6, 15))
                .with_bounds(last, first);
        assert!(!reversed.seed_is_valid(), "lastDate before firstDate");

        let before =
            Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 1, 9))
                .with_bounds(first, last);
        assert!(!before.seed_is_valid(), "initialDate before firstDate");

        let after =
            Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 12, 21))
                .with_bounds(first, last);
        assert!(!after.seed_is_valid(), "initialDate after lastDate");

        // Boundary seeds are allowed, like Flutter's equality cases.
        for seed in [first, last] {
            let edge = Md3DatePickerState::new_single(Md3DatePickerMode::Modal, seed)
                .with_bounds(first, last);
            assert!(edge.seed_is_valid(), "boundary seed {seed:?}");
        }

        // The selectable-day predicate must accept the seed
        // (2026-08-29 is a Saturday, rejected by `weekdays_only`).
        let saturday =
            Md3DatePickerState::new_single(Md3DatePickerMode::Modal, Md3Date::new(2026, 8, 29))
                .with_bounds(first, last)
                .with_selectable_day(weekdays_only);
        assert!(!saturday.seed_is_valid(), "predicate rejects the seed");

        // Unbounded seeds validate (inline pickers stay open).
        let unbounded =
            Md3DatePickerState::new_single(Md3DatePickerMode::Docked, Md3Date::new(2026, 8, 29));
        assert!(unbounded.seed_is_valid());

        // Range seeds: the end must lie inside the bounds and not
        // precede the start.
        let range_ok = Md3DatePickerState::new_range(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 6, 1),
            Some(Md3Date::new(2026, 6, 20)),
        )
        .with_bounds(first, last);
        assert!(range_ok.seed_is_valid());
        let range_swapped = Md3DatePickerState::new_range(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 6, 20),
            Some(Md3Date::new(2026, 6, 1)),
        )
        .with_bounds(first, last);
        assert!(!range_swapped.seed_is_valid(), "end before start");
        let range_outside = Md3DatePickerState::new_range(
            Md3DatePickerMode::Modal,
            Md3Date::new(2026, 6, 1),
            Some(Md3Date::new(2027, 1, 5)),
        )
        .with_bounds(first, last);
        assert!(!range_outside.seed_is_valid(), "end after lastDate");
    }
}

#[cfg(test)]
mod property_tests {
    use super::{parse_date_text, parse_named_date_text};
    use crate::core::events::Md3Date;
    use bevy_ui_foundation::date::{Locale, MonthWidth, format_month_name};
    use proptest::prelude::*;

    const LOCALE_TAGS: [&str; 9] = [
        "en", "en-GB", "de-DE", "fr-FR", "es-ES", "tr-TR", "ja-JP", "zh-CN", "ar-EG",
    ];

    fn locale_at(index: usize) -> Locale {
        Locale::parse(LOCALE_TAGS[index]).unwrap_or_default()
    }

    fn unicode_tokens() -> impl Strategy<Value = &'static str> {
        prop::sample::select(vec![
            "a",
            "Z",
            "0",
            "9",
            " ",
            ".",
            ",",
            "/",
            "-",
            "é",
            "e\u{301}",
            "İ",
            "ı",
            "ß",
            "ẞ",
            "中",
            "🙂",
            "👨‍👩‍👧‍👦",
            "\r\n",
            "\n",
            "\r",
            "\u{0}",
            "—",
            "Aug",
            "August",
            "2026",
            "31",
        ])
    }

    fn any_unicode_text() -> impl Strategy<Value = String> {
        prop_oneof![
            any::<String>(),
            prop::collection::vec(unicode_tokens(), 0..24).prop_map(|parts| parts.concat()),
        ]
    }

    fn affix_tokens() -> impl Strategy<Value = &'static str> {
        prop::sample::select(vec![
            "İ",
            "ı",
            "ß",
            "ẞ",
            "é",
            "e\u{301}",
            "中",
            "🙂",
            "👨‍👩‍👧‍👦",
            "\r\n",
            "\n",
            "\r",
            "\u{0}",
            "—",
            " ",
            ".",
            ",",
            "\u{200D}",
            "\u{FE0F}",
            "\u{301}",
            "x",
        ])
    }

    fn any_affix() -> impl Strategy<Value = String> {
        prop::collection::vec(affix_tokens(), 0..12).prop_map(|parts| parts.concat())
    }

    fn valid_date_parts() -> impl Strategy<Value = (i32, u8, u8)> {
        (1000_i32..=9999, 1_u8..=12).prop_flat_map(|(year, month)| {
            let days = Md3Date::days_in_month(year, month);
            (Just(year), Just(month), 1_u8..=days)
        })
    }

    fn is_valid_date(date: Md3Date) -> bool {
        (1..=12).contains(&date.month)
            && (1..=Md3Date::days_in_month(date.year, date.month)).contains(&date.day)
    }

    proptest! {
        #[test]
        fn parse_named_date_text_survives_arbitrary_unicode(
            text in any_unicode_text(),
            locale_index in 0..LOCALE_TAGS.len(),
        ) {
            let locale = locale_at(locale_index);
            let tag = locale.as_str();
            if let Some(date) = parse_named_date_text(&text, &locale) {
                prop_assert!(
                    is_valid_date(date),
                    "text={text:?} locale={tag} date={date:?}"
                );
            }
        }

        #[test]
        fn parse_date_text_survives_arbitrary_unicode(
            text in any_unicode_text(),
            locale_index in 0..LOCALE_TAGS.len(),
        ) {
            let locale = locale_at(locale_index);
            let tag = locale.as_str();
            if let Some(date) = parse_date_text(&text, &locale) {
                prop_assert!(
                    is_valid_date(date),
                    "text={text:?} locale={tag} date={date:?}"
                );
            }
        }

        #[test]
        fn parse_named_date_text_parses_english_names_around_affixes(
            prefix in any_affix(),
            suffix in any_affix(),
            (year, month, day) in valid_date_parts(),
            abbreviated in any::<bool>(),
        ) {
            let locale = Locale::default();
            let width = if abbreviated {
                MonthWidth::Abbreviated
            } else {
                MonthWidth::Wide
            };
            let name = format_month_name(2000, month, &locale, width);
            let text = format!("{prefix} {name} {day}, {year} {suffix}");
            let expected = Md3Date { year, month, day };
            prop_assert_eq!(parse_named_date_text(&text, &locale), Some(expected), "text={:?}", text);
        }

        #[test]
        fn parse_named_date_text_parses_localized_month_names(
            locale_index in 0..LOCALE_TAGS.len(),
            (year, month, day) in valid_date_parts(),
            abbreviated in any::<bool>(),
        ) {
            let locale = locale_at(locale_index);
            let tag = locale.as_str();
            let width = if abbreviated {
                MonthWidth::Abbreviated
            } else {
                MonthWidth::Wide
            };
            let name = format_month_name(2000, month, &locale, width);
            let text = format!("{name} {day}, {year}");
            let expected = Md3Date { year, month, day };
            prop_assert_eq!(parse_named_date_text(&text, &locale), Some(expected), "locale={} text={:?}", tag, text);
        }
    }
}

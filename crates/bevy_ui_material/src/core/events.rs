//! Semantic [`EntityEvent`]s emitted by Material Design 3 widgets.
//!
//! Consumers observe these events on the emitting entity instead of polling
//! input systems. Every event carries the widget `entity` as its observer
//! target, so `On<Md3Toggled>` handlers only fire for the widget they watch.
//!
//! ```ignore
//! commands
//!     .spawn_empty()
//!     .observe(|event: On<Md3Toggled>| {
//!         info!("selected = {}", event.selected);
//!     });
//! ```

use bevy::prelude::{Entity, EntityEvent};
use bevy_ui_foundation::EasingCurve;
use bevy_ui_foundation::date::{self as foundation_date, Date as CivilDate};

/// Re-export of Bevy's standard activation notification.
///
/// Used by buttons, icon buttons, FABs, FAB menu items, chips, list items,
/// menu items, and snackbar actions. Observing this type keeps MD3 consumers
/// compatible with plain `bevy_ui_widgets` widgets.
pub use bevy::ui_widgets::{Activate, MenuEvent, RequestClose, ValueChange};

/// Payload of [`Md3CheckboxChanged`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3CheckboxValue {
    /// The checkbox is not checked.
    #[default]
    Unchecked,
    /// The checkbox is checked.
    Checked,
    /// The checkbox is in its mixed state.
    Indeterminate,
}

impl Md3CheckboxValue {
    /// Returns `true` only for [`Self::Checked`].
    #[must_use]
    pub const fn is_checked(self) -> bool {
        matches!(self, Self::Checked)
    }

    /// Returns the value produced by one user activation.
    ///
    /// `Unchecked` and `Indeterminate` both transition to `Checked`;
    /// `Checked` returns to `Unchecked`.
    #[must_use]
    pub const fn next_value(self) -> Self {
        match self {
            Self::Unchecked | Self::Indeterminate => Self::Checked,
            Self::Checked => Self::Unchecked,
        }
    }
}

/// Emitted when a toggle button, filter chip, or switch flips its state.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3Toggled {
    /// The widget whose state changed.
    pub entity: Entity,
    /// The new selected/checked state.
    pub selected: bool,
}

/// Emitted when a tri-state checkbox changes.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3CheckboxChanged {
    /// The checkbox entity.
    pub entity: Entity,
    /// The new checkbox value.
    pub state: Md3CheckboxValue,
}

/// Emitted when a single-selection widget picks a different index.
///
/// Used by segmented buttons, radio groups, navigation bars/rails/drawers,
/// tabs, lists, and carousels.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SelectionChanged {
    /// The widget that owns the selection.
    pub entity: Entity,
    /// The newly selected index.
    pub index: usize,
}

/// Emitted every time a tab strip tab is activated by a tap/semantic
/// activation, including a re-tap of the already-selected tab
/// (Flutter `TabBar.onTap`, `material/tabs.dart:1362`).
///
/// Unlike [`Md3SelectionChanged`], which stays change-only, hosts can
/// observe this event to react to repeated taps (e.g. scroll the selected
/// tab back to centre).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TabTapped {
    /// The tab strip that owns the tapped tab.
    pub entity: Entity,
    /// The tapped tab index.
    pub index: usize,
}

/// Emitted when a multi-selection widget changes its selected set.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct Md3MultiSelectionChanged {
    /// The widget that owns the selection.
    pub entity: Entity,
    /// The complete set of selected indices after the change.
    pub indices: Vec<usize>,
}

/// Emitted when a segmented button's selection changes, carrying both the
/// selected indices and their stable host values.
///
/// Mirrors Flutter's `onSelectionChanged(Set<T>)`
/// (`segmented_button.dart:184-191`): the `values` are the
/// `ButtonSegment.value`s of the selected segments (host-assigned via
/// [`Md3SegmentedButton::segment_value`](crate::components::actions::Md3SegmentedButton::segment_value),
/// or the segment index when unset).
///
/// `indices` is the same set in declaration order for hosts that think in
/// positions. Fires in both single- and multi-select modes, after the legacy
/// [`Md3SelectionChanged`]/[`Md3MultiSelectionChanged`] event for the same
/// activation; those two keep firing unchanged for compatibility.
///
/// Like them, it never fires for programmatic `Changed<SegmentedButton>`
/// mutations: the activation observer owns every selection event.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct Md3SegmentSelectionChanged {
    /// The segmented-button root that owns the selection.
    pub entity: Entity,
    /// The complete set of selected indices after the change, ascending.
    pub indices: Vec<usize>,
    /// The `ButtonSegment.value` of each entry in `indices`, in the same
    /// order.
    pub values: Vec<u64>,
}

/// Emitted while a slider value changes and once when the interaction ends.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct Md3SliderChanged {
    /// The slider entity.
    pub entity: Entity,
    /// The current value of the active handle.
    pub value: f32,
    /// The upper value for range sliders, or `None` for single-value sliders.
    pub range_end: Option<f32>,
    /// `true` when the user finished the interaction (pointer release or
    /// keyboard commit), `false` for intermediate drag updates.
    pub committed: bool,
}

/// Emitted whenever the text of a text field or search box changes.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct Md3TextChanged {
    /// The text input entity.
    pub entity: Entity,
    /// The complete text value after the edit.
    pub value: String,
}

/// Emitted when the user submits the text of a text field or search box.
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct Md3TextSubmitted {
    /// The text input entity.
    pub entity: Entity,
    /// The submitted text value.
    pub value: String,
}

/// Calendar date in the proleptic Gregorian calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3Date {
    /// Astronomical year number (for example `2026`).
    pub year: i32,
    /// Month in `1..=12`.
    pub month: u8,
    /// Day of month in `1..=31`, bounded by [`Self::days_in_month`].
    pub day: u8,
}

impl Md3Date {
    /// Creates a date, clamping `month` to `1..=12` and `day` to the number of
    /// days in the resulting month.
    #[must_use]
    pub fn new(year: i32, month: u8, day: u8) -> Self {
        let month = month.clamp(1, 12);
        let day = day.clamp(1, Self::days_in_month(year, month));
        foundation_date::civil_date(year, month, day)
            .map_or(Self { year, month, day }, Self::from_jiff)
    }

    /// Returns the number of days in `month` for the given `year`.
    ///
    /// Out-of-range month numbers return `31` so that callers cannot observe a
    /// zero-length month.
    #[must_use]
    pub const fn days_in_month(year: i32, month: u8) -> u8 {
        match foundation_date::days_in_month(year, month) {
            Some(days) => days,
            None => 31,
        }
    }

    /// Returns `true` if `year` is a leap year in the Gregorian calendar.
    #[must_use]
    pub const fn is_leap_year(year: i32) -> bool {
        foundation_date::is_leap_year(year)
    }

    /// Returns the day-of-week index of this date, where `0` is Sunday and
    /// `6` is Saturday.
    #[must_use]
    pub fn weekday(self) -> u8 {
        self.to_civil_jiff().map_or_else(
            || self.weekday_out_of_jiff_range(),
            foundation_date::weekday_sunday0,
        )
    }

    /// Converts this date to a `jiff` civil date.
    ///
    /// Returns `None` when the components do not form a `jiff`-representable
    /// date (invalid month/day, or a year outside `-9999..=9999`); such
    /// values remain constructible through [`Self::new`] for out-of-range
    /// years.
    #[must_use]
    pub(crate) fn to_civil_jiff(self) -> Option<CivilDate> {
        foundation_date::civil_date(self.year, self.month, self.day)
    }

    /// Builds an `Md3Date` from a `jiff` civil date.
    #[must_use]
    pub(crate) fn from_jiff(date: CivilDate) -> Self {
        Self {
            year: i32::from(date.year()),
            // `jiff` months and days are always in `1..=12` / `1..=31`, so
            // these conversions cannot fail; the fallbacks only keep the
            // conversion total.
            month: u8::try_from(date.month()).unwrap_or(1),
            day: u8::try_from(date.day()).unwrap_or(1),
        }
    }

    /// Weekday for dates `jiff` cannot represent (years outside
    /// `-9999..=9999`, or components only reachable by direct field writes).
    ///
    /// Uses the same proleptic Gregorian days-from-civil arithmetic so the
    /// result stays correct for every `i32` year [`Self::new`] accepts.
    fn weekday_out_of_jiff_range(self) -> u8 {
        let year = if self.month <= 2 {
            i64::from(self.year) - 1
        } else {
            i64::from(self.year)
        };
        let era = if year >= 0 { year } else { year - 399 } / 400;
        let year_of_era = year - era * 400;
        let month_prime = if self.month > 2 {
            i64::from(self.month) - 3
        } else {
            i64::from(self.month) + 9
        };
        let day_of_year = (153 * month_prime + 2) / 5 + i64::from(self.day) - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        let days = era * 146_097 + day_of_era - 719_468;
        // Epoch day 0 (1970-01-01) was a Thursday (Sunday0 = 4). The
        // `rem_euclid` bounds the result to `0..=6`.
        let weekday = (days + 4).rem_euclid(7);
        crate::i64_to_u8(weekday)
    }
}

/// Emitted when a date picker confirms a selection.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3DatePicked {
    /// The date picker entity.
    pub entity: Entity,
    /// The picked start date (or the single date for single-date pickers).
    pub start: Md3Date,
    /// The picked end date for range pickers.
    pub end: Option<Md3Date>,
}

/// Emitted when a time picker confirms a selection.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TimePicked {
    /// The time picker entity.
    pub entity: Entity,
    /// Hour in `0..=23`.
    pub hour: u8,
    /// Minute in `0..=59`.
    pub minute: u8,
}

/// Reason a dismissible surface was closed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DismissReason {
    /// The user pressed the Escape key.
    Escape,
    /// The user activated the modal scrim outside the surface.
    OutsideClick,
    /// The user swiped the surface away.
    Swipe,
    /// The platform reported a back navigation request.
    Back,
    /// A component action (for example a dialog button) closed the surface.
    Action,
    /// Application code closed the surface without user input.
    #[default]
    Programmatic,
}

/// Emitted when a dialog, sheet, menu, snackbar, or tooltip is dismissed.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3Dismissed {
    /// The dismissed surface entity.
    pub entity: Entity,
    /// Why the surface was dismissed.
    pub reason: DismissReason,
}

/// Emitted when a menu surface transitions from closed to open.
///
/// Mirrors Flutter's `PopupMenuButton.onOpened` (`popup_menu.dart:1691`)
/// and `SubmenuButton.onOpen` (`menu_anchor.dart:1781`): fires exactly once
/// per closed→open transition, including programmatic opens through
/// [`Md3MenuState::open`](crate::components::selection::Md3MenuState::open).
///
/// A menu spawned already open does not announce itself (its
/// `announced_open` latch starts set), matching a route that is on screen
/// before any observer could attach.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3MenuOpened {
    /// The menu surface entity.
    pub entity: Entity,
}

/// Emitted when a search view opens (md-inputs WP-26-9/MAT-20;
/// Flutter `SearchAnchor` view `onOpen` / route push,
/// `search_anchor.dart:180-181`).
///
/// Fires once per closed→open transition on the search root, including
/// programmatic opens through
/// [`Md3SearchState::set_expanded`](crate::components::text_inputs::Md3SearchState::set_expanded)
/// or `open_view`.
///
/// A search spawned already expanded does not announce itself (its panel is
/// on screen before any observer could attach).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SearchViewOpened {
    /// The search surface entity.
    pub entity: Entity,
}

/// Emitted when a search view begins closing (md-inputs
/// WP-26-9/MAT-20; Flutter `SearchAnchor` view `onClose` / route
/// pop, `search_anchor.dart:180`).
///
/// Fires once per open→closed transition on the search root; the
/// panel then plays its close transition and despawns.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SearchViewClosed {
    /// The search surface entity.
    pub entity: Entity,
}

/// Emitted when a menu surface closes without a selection.
///
/// Mirrors Flutter's `PopupMenuButton.onCanceled` (`popup_menu.dart:1369-1381`):
/// fired when the menu is dismissed by toggle, Escape, outside tap, or
/// focus loss instead of an item activation. A selection close (which
/// reports [`DismissReason::Action`] through [`Md3Dismissed`]) never
/// emits this event.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3MenuCancelled {
    /// The menu surface entity.
    pub entity: Entity,
}

/// Emitted when a carousel's active (leading) item changes.
///
/// Mirrors Flutter's `CarouselView.onIndexChanged`
/// (`carousel.dart:462-488`): `_CarouselViewState._handleScroll` reports the
/// truncated leading item whenever it changes (`carousel.dart:574-586`),
/// whether the change came from a drag, a settle, a tap, keyboard paging, or a
/// programmatic `CarouselController.animateToItem` flight.
///
/// The crate mutates its logical `active_index` at those same moments
/// (mid-drag as soon as a full pitch is crossed, on settle, on tap/key, and
/// when a controller request lands), so the event fires exactly on those
/// edges and never for the initial spawn position.
///
/// `index` is the new leading/active index in `0..item_count` (wrapped
/// modulo the item count for infinite carousels).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3CarouselIndexChanged {
    /// The carousel entity.
    pub entity: Entity,
    /// The new leading (active) item index.
    pub index: usize,
}

/// Emitted when a carousel item is tapped (WP-27-2/F28).
///
/// The ECS delivery of Flutter's `CarouselView.onTap`
/// (`carousel.dart:428-438`): the item's `Activate` observer fires this event
/// with the tapped item's logical `index`.
///
/// The index is wrapped modulo the item count for infinite carousels (the
/// same index the item button was spawned with), and the item is then paged
/// into the active slot as before.
///
/// It fires for every tap — including a tap on the already-active item and,
/// with `enableSplash: false` (`carousel.dart:637-651`), through the
/// gesture-only path — so hosts observe the event instead of passing a
/// callback closure the builder could not store.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3CarouselItemTapped {
    /// The carousel entity.
    pub entity: Entity,
    /// The tapped item index.
    pub index: usize,
}

/// Programmatic `animateToItem` request for a carousel.
///
/// Mirrors Flutter's `CarouselController.animateToItem`
/// (`carousel.dart:1958-1983`): scrolls so `index` becomes the leading item
/// — for weighted carousels, so it occupies the primary (maximum-weight)
/// slot.
///
/// Defaults to 300 ms with `Curves.ease` (`carousel.dart:1960-1961`); a
/// `duration_secs` of `0.0` jumps instantly (`jumpToItem` equivalent).
///
/// The carousel root observes this event (installed at spawn, like its drag
/// observers), so hosts trigger it with
/// `commands.trigger(Md3CarouselAnimateToItem::new(carousel, index))` or
/// through the `Md3CarouselController` helpers — no plugin-side registration
/// is required.
///
/// Requests for an index outside the item range clamp to the nearest item,
/// as in Flutter (`carousel.dart:1967-1973`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct Md3CarouselAnimateToItem {
    /// The carousel entity to move.
    pub entity: Entity,
    /// Target item index (clamped into the item range on delivery).
    pub index: usize,
    /// Animation duration in seconds; `0.0` jumps.
    pub duration_secs: f32,
    /// Animation easing curve.
    pub curve: EasingCurve,
}

impl Md3CarouselAnimateToItem {
    /// Creates an `animateToItem` request with Flutter's defaults
    /// (300 ms, `Curves.ease` points `0.25, 0.1, 0.25, 1.0`).
    #[must_use]
    pub const fn new(entity: Entity, index: usize) -> Self {
        Self {
            entity,
            index,
            duration_secs: 0.300,
            curve: EasingCurve::Cubic([0.25, 0.1, 0.25, 1.0]),
        }
    }

    /// Creates an instant (`jumpToItem`) request.
    #[must_use]
    pub const fn jump(entity: Entity, index: usize) -> Self {
        Self {
            entity,
            index,
            duration_secs: 0.0,
            curve: EasingCurve::Cubic([0.25, 0.1, 0.25, 1.0]),
        }
    }

    /// Sets the animation duration in seconds (`0.0` jumps).
    #[must_use]
    pub const fn with_duration_secs(mut self, duration_secs: f32) -> Self {
        self.duration_secs = duration_secs;
        self
    }

    /// Sets the animation easing curve.
    #[must_use]
    pub const fn with_curve(mut self, curve: EasingCurve) -> Self {
        self.curve = curve;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::Md3Date;

    #[test]
    fn weekday_matches_known_calendar_dates() {
        assert_eq!(Md3Date::new(2023, 1, 1).weekday(), 0, "Sunday");
        assert_eq!(Md3Date::new(2024, 2, 1).weekday(), 4, "Thursday");
        assert_eq!(Md3Date::new(1970, 1, 1).weekday(), 4, "epoch Thursday");
        assert_eq!(Md3Date::new(2000, 1, 1).weekday(), 6, "Saturday");
        assert_eq!(Md3Date::new(2024, 6, 15).weekday(), 6, "Saturday");
        assert_eq!(
            Md3Date::new(10_000, 1, 1).weekday(),
            6,
            "proleptic fallback outside the jiff year range"
        );
    }

    #[test]
    fn month_lengths_and_leap_years_follow_gregorian_rules() {
        assert!(Md3Date::is_leap_year(2024));
        assert!(!Md3Date::is_leap_year(1900));
        assert!(Md3Date::is_leap_year(2000));
        assert_eq!(Md3Date::days_in_month(2024, 2), 29);
        assert_eq!(Md3Date::days_in_month(2023, 2), 28);
        assert_eq!(Md3Date::days_in_month(2024, 4), 30);
        assert_eq!(Md3Date::days_in_month(2024, 13), 31);
        assert_eq!(Md3Date::new(2023, 2, 29), Md3Date::new(2023, 2, 28));
        assert_eq!(Md3Date::new(2024, 2, 29).day, 29);
    }

    #[test]
    fn jiff_conversion_round_trips_representable_dates() {
        let date = Md3Date::new(2024, 2, 29);
        assert_eq!(date.to_civil_jiff().map(Md3Date::from_jiff), Some(date));
        assert!(Md3Date::new(10_000, 1, 1).to_civil_jiff().is_none());
        let invalid = Md3Date {
            year: 2024,
            month: 13,
            day: 1,
        };
        assert!(invalid.to_civil_jiff().is_none());
    }
}

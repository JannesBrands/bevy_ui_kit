//! Time-picker presentation modes and runtime state.

use super::common::{
    Md3PickerDialogOrientation, TIME_DIAL_INNER_THRESHOLD_DP, TIME_DIAL_MINUTE_STEP,
};
use crate::core::events::Md3TimePicked;
use crate::{f32_to_i32, i32_to_u8};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;

/// Presentation mode of a Material Design 3 time picker.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TimePickerMode {
    /// Circular dial picker, toggleable to [`Self::Input`] from the
    /// header toggle (md-inputs WP-11/TP2).
    #[default]
    Dial,
    /// Keyboard or text input picker, toggleable to [`Self::Dial`].
    Input,
    /// Expressive scroll picker.
    ///
    /// Deprecated alias: spawns the same dial presentation as
    /// [`Self::Dial`] (WP-11: Scroll maps to Dial; removal in a
    /// follow-up release). Kept functional for existing hosts.
    Scroll,
    /// Dial picker without an input toggle (WP-11/TP2).
    DialOnly,
    /// Input picker without a dial toggle (WP-11/TP2).
    InputOnly,
}

impl Md3TimePickerMode {
    /// Returns `true` when the header toggle may switch between the
    /// dial and input presentations (WP-11/TP2).
    #[must_use]
    pub const fn is_toggleable(self) -> bool {
        matches!(self, Self::Dial | Self::Input)
    }

    /// Returns `true` when this mode presents the text inputs.
    #[must_use]
    pub const fn is_input(self) -> bool {
        matches!(self, Self::Input | Self::InputOnly)
    }
}

/// Hour-cycle preference of a time picker (md-inputs WP-11/TP2).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3HourFormat {
    /// 12-hour clock with an AM/PM day period.
    #[default]
    TwelveHour,
    /// 24-hour clock without a day period.
    TwentyFourHour,
}

impl Md3HourFormat {
    /// Returns `true` for the 24-hour cycle.
    #[must_use]
    pub const fn is_24h(self) -> bool {
        matches!(self, Self::TwentyFourHour)
    }
}

/// Layout axis of a Material Design 3 time picker.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TimePickerOrientation {
    /// Labels and fields run from left to right.
    #[default]
    Horizontal,
    /// Labels and fields run from top to bottom.
    Vertical,
}

/// Active half of a dial time picker.
///
/// Flutter's M3 dial starts on the hour ring and swaps to the minute ring when
/// the hour field is confirmed. Clicking the `HH` or `MM` headline field in
/// this crate switches the ring explicitly.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TimePickerField {
    /// Hour ring (`1..=12` or `0..=23`).
    #[default]
    Hour,
    /// Minute ring (`00..=55` markers).
    Minute,
}

impl Md3TimePickerField {
    /// Returns the other dial field.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Hour => Self::Minute,
            Self::Minute => Self::Hour,
        }
    }

    /// Returns `true` for [`Self::Hour`].
    #[must_use]
    pub const fn is_hour(self) -> bool {
        matches!(self, Self::Hour)
    }

    /// Text of `value` in this field: minutes always have two digits, hours
    /// only in 24-hour mode (`MaterialLocalizations.formatHour`).
    #[must_use]
    pub(super) fn format_value(self, value: impl Into<u16>, use_24h: bool) -> String {
        let value = value.into();
        if self.is_hour() && !use_24h {
            value.to_string()
        } else {
            format!("{value:02}")
        }
    }
}

/// Runtime state of a Material Design 3 time picker.
///
/// `hour` always uses the 24-hour representation (`0..=23`) even when
/// `use_24h` is `false`; the 12-hour presentation is derived through
/// [`Self::display_hour`]. `minute` is always in `0..=59`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "hour cycle, disabled, value-set latch and modal presentation mirror independent Flutter options (WP-22-7)"
)]
pub struct Md3TimePickerState {
    /// Presentation mode.
    pub mode: Md3TimePickerMode,
    /// Layout axis.
    pub orientation: Md3TimePickerOrientation,
    /// Active hour or minute ring of a dial picker.
    pub active_field: Md3TimePickerField,
    /// Hour in `0..=23`.
    pub hour: u8,
    /// Minute in `0..=59`.
    pub minute: u8,
    /// Whether the picker displays 24-hour time.
    pub use_24h: bool,
    /// Whether the picker ignores user input.
    pub disabled: bool,
    /// Initial time seed (md-inputs WP-11/TP4): `Some((hour, minute))`
    /// mirrors `hour`/`minute`; `None` starts with empty fields and
    /// no preselected dial value until the user picks one
    /// (`value_set` flips on the first pick).
    pub empty_initial_time: Option<(u8, u8)>,
    /// Whether a value has been picked/committed yet. Starts
    /// `empty_initial_time.is_some()`; the visuals paint empty
    /// fields and no active dial marker while `false`.
    pub value_set: bool,
    /// Dialog orientation snapshot (md-inputs WP-9/X4): `Landscape`
    /// selects the landscape dialog content; `Unknown` keeps the
    /// legacy inline measures. Resolved at spawn from the builder
    /// override or the viewport context.
    pub dialog_orientation: Md3PickerDialogOrientation,
    /// Whether the picker is presented modally (WP-22-7, F-09): the
    /// spawn-time presentation only — `true` composes the content
    /// surface into an `Md3Dialog` wrapper (scrim, focus trap,
    /// barrier/Escape dismissal), `false` (the default) leaves the
    /// naked inline surface. Entry-mode toggles never change it.
    pub modal: bool,
}

impl Default for Md3TimePickerState {
    fn default() -> Self {
        Self::new(0, 0, false)
    }
}

impl Md3TimePickerState {
    /// Creates a picker with validated hour and minute values.
    #[must_use]
    pub fn new(hour: u8, minute: u8, use_24h: bool) -> Self {
        Self {
            mode: Md3TimePickerMode::Dial,
            orientation: Md3TimePickerOrientation::Horizontal,
            active_field: Md3TimePickerField::Hour,
            hour: hour.min(23),
            minute: minute.min(59),
            use_24h,
            disabled: false,
            dialog_orientation: Md3PickerDialogOrientation::Unknown,
            modal: false,
            empty_initial_time: Some((hour.min(23), minute.min(59))),
            value_set: true,
        }
    }

    /// Sets the presentation mode.
    #[must_use]
    pub const fn with_mode(mut self, mode: Md3TimePickerMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets the layout axis.
    #[must_use]
    pub const fn with_orientation(mut self, orientation: Md3TimePickerOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Disables user input.
    #[must_use]
    pub const fn with_disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Sets the empty-initial seed (see [`Self::empty_initial_time`]):
    /// `None` starts with empty fields and no dial selection.
    #[must_use]
    pub const fn with_empty_initial_time(mut self, time: Option<(u8, u8)>) -> Self {
        if let Some((hour, minute)) = time {
            let hour = if hour > 23 { 23 } else { hour };
            let minute = if minute > 59 { 59 } else { minute };
            self.hour = hour;
            self.minute = minute;
            self.empty_initial_time = Some((hour, minute));
            self.value_set = true;
        } else {
            self.empty_initial_time = None;
            self.value_set = false;
        }
        self
    }

    /// Returns the hour-cycle preference.
    #[must_use]
    pub const fn hour_format(self) -> Md3HourFormat {
        if self.use_24h {
            Md3HourFormat::TwentyFourHour
        } else {
            Md3HourFormat::TwelveHour
        }
    }

    /// Sets the hour-cycle preference.
    pub const fn set_hour_format(&mut self, format: Md3HourFormat) {
        self.use_24h = format.is_24h();
    }

    /// Returns `true` when the text-input presentation is active.
    #[must_use]
    pub const fn input_active(&self) -> bool {
        self.mode.is_input()
    }

    /// Returns `true` when the picker is presented modally (see
    /// [`Self::modal`]).
    #[must_use]
    pub const fn is_modal(self) -> bool {
        self.modal
    }

    /// Sets the modal presentation (see [`Self::modal`]): the spawn
    /// composes the content surface into an `Md3Dialog` wrapper.
    #[must_use]
    pub const fn with_modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    /// Returns a copy with the given dial ring active.
    #[must_use]
    pub const fn with_field(mut self, field: Md3TimePickerField) -> Self {
        self.active_field = field;
        self
    }

    /// Sets the active dial ring and returns it.
    pub const fn set_field(&mut self, field: Md3TimePickerField) -> Md3TimePickerField {
        if !self.disabled {
            self.active_field = field;
        }
        self.active_field
    }

    /// Switches between the hour and minute ring.
    pub const fn toggle_field(&mut self) -> Md3TimePickerField {
        if !self.disabled {
            self.active_field = self.active_field.toggled();
        }
        self.active_field
    }

    /// Flips the 12-hour day period and returns the new hour (`0..=23`).
    ///
    /// 24-hour pickers have no day period and keep their hour.
    pub const fn toggle_period(&mut self) -> u8 {
        if !self.disabled && !self.use_24h {
            self.hour = if self.hour >= 12 {
                self.hour - 12
            } else {
                self.hour + 12
            };
        }
        self.hour
    }

    /// Picks the active hour or minute from a dial point relative to the centre.
    ///
    /// `dx`/`dy` are logical pixels from the dial centre, with `dy` pointing
    /// down as in screen space. A point at the 3 o'clock position therefore has
    /// a positive `dx` and `dy == 0.0`.
    ///
    /// The hour ring uses the 12 clock positions (plus the inner ring for
    /// 24-hour pickers); the minute ring maps the angle to `0..=59` and, for a
    /// tap, rounds to the nearest five-minute marker like Flutter's
    /// `_handleTapUp(roundMinutes: true)`.
    ///
    /// Returns `true` when the value changed.
    pub fn pick_dial_point(&mut self, dx: f32, dy: f32, round_to_five: bool) -> bool {
        if self.disabled || !dx.is_finite() || !dy.is_finite() || (dx == 0.0 && dy == 0.0) {
            return false;
        }
        self.value_set = true;
        let fraction = (dx.atan2(-dy) / core::f32::consts::TAU).rem_euclid(1.0);

        if self.active_field.is_hour() {
            // Both the 12-hour and the M3 double 24-hour rings use the twelve
            // clock positions; the 24-hour inner ring adds twelve.
            let clock = i32_to_u8(f32_to_i32((fraction * 12.0).round()).rem_euclid(12));
            let hour = if self.use_24h {
                let radius = dx.hypot(dy);
                if radius < TIME_DIAL_INNER_THRESHOLD_DP {
                    clock.saturating_add(12)
                } else {
                    clock
                }
            } else {
                let pm = self.is_pm();
                match clock {
                    0 | 12 if pm => 12,
                    0 | 12 => 0,
                    value if pm => value.saturating_add(12),
                    value => value,
                }
            };
            let previous = self.hour;
            self.hour = hour.min(23);
            previous != self.hour
        } else {
            let mut minute = f32_to_i32((fraction * 60.0).round());
            if round_to_five {
                minute = ((minute + 2) / i32::from(TIME_DIAL_MINUTE_STEP))
                    * i32::from(TIME_DIAL_MINUTE_STEP);
            }
            let minute = i32_to_u8(minute.rem_euclid(60));
            let previous = self.minute;
            self.minute = minute;
            previous != self.minute
        }
    }

    /// Sets the hour and clamps it into `0..=23`.
    #[must_use]
    pub fn set_hour(&mut self, hour: u8) -> u8 {
        self.hour = hour.min(23);
        self.value_set = true;
        self.hour
    }

    /// Sets the minute and clamps it into `0..=59`.
    #[must_use]
    pub fn set_minute(&mut self, minute: u8) -> u8 {
        self.minute = minute.min(59);
        self.value_set = true;
        self.minute
    }

    /// Advances the hour by one, wrapping from `23` to `0`.
    #[must_use]
    pub const fn increment_hour(&mut self) -> u8 {
        self.hour = (self.hour + 1) % 24;
        self.value_set = true;
        self.hour
    }

    /// Moves the hour back by one, wrapping from `0` to `23`.
    #[must_use]
    pub const fn decrement_hour(&mut self) -> u8 {
        self.hour = if self.hour == 0 { 23 } else { self.hour - 1 };
        self.value_set = true;
        self.hour
    }

    /// Advances the minute by one, wrapping from `59` to `0`.
    #[must_use]
    pub const fn increment_minute(&mut self) -> u8 {
        self.minute = (self.minute + 1) % 60;
        self.value_set = true;
        self.minute
    }

    /// Moves the minute back by one, wrapping from `0` to `59`.
    #[must_use]
    pub const fn decrement_minute(&mut self) -> u8 {
        self.minute = if self.minute == 0 {
            59
        } else {
            self.minute - 1
        };
        self.value_set = true;
        self.minute
    }

    /// Returns `true` for afternoon and evening hours.
    #[must_use]
    pub const fn is_pm(self) -> bool {
        self.hour >= 12
    }

    /// Returns the value of `field` as displayed in the active mode.
    #[must_use]
    pub(super) const fn display_value(self, field: Md3TimePickerField) -> u8 {
        match field {
            Md3TimePickerField::Hour => self.display_hour(),
            Md3TimePickerField::Minute => self.minute,
        }
    }

    /// Returns the displayed text of `field`.
    #[must_use]
    pub(super) fn display_text(self, field: Md3TimePickerField) -> String {
        field.format_value(self.display_value(field), self.use_24h)
    }

    /// Returns the `H : MM` readout of the dial headline.
    #[must_use]
    pub(super) fn headline_label(self) -> String {
        format!(
            "{} : {}",
            self.display_text(Md3TimePickerField::Hour),
            self.display_text(Md3TimePickerField::Minute)
        )
    }

    /// Returns the hour as displayed in the active 12-hour or 24-hour mode.
    #[must_use]
    pub const fn display_hour(self) -> u8 {
        if self.use_24h {
            self.hour
        } else if self.hour.is_multiple_of(12) {
            12
        } else {
            self.hour % 12
        }
    }

    /// Returns the hour hand angle in radians on the 12-hour dial.
    #[must_use]
    pub fn hour_dial_angle(self) -> f32 {
        let hour = f32::from(self.hour % 12);
        hour / 12.0 * core::f32::consts::TAU
    }

    /// Returns the minute hand angle in radians on the dial.
    #[must_use]
    pub fn minute_dial_angle(self) -> f32 {
        f32::from(self.minute) / 60.0 * core::f32::consts::TAU
    }

    /// Builds the semantic time-picked event.
    #[must_use]
    pub const fn picked_event(self, entity: Entity) -> Md3TimePicked {
        Md3TimePicked {
            entity,
            hour: self.hour,
            minute: self.minute,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Md3TimePickerState;

    #[test]
    fn with_empty_initial_time_some_updates_hour_minute_and_value_set() {
        let state = Md3TimePickerState::new(0, 0, false).with_empty_initial_time(Some((14, 30)));
        assert_eq!(state.hour, 14);
        assert_eq!(state.minute, 30);
        assert_eq!(state.empty_initial_time, Some((14, 30)));
        assert!(state.value_set);
    }

    #[test]
    fn with_empty_initial_time_clamps_out_of_range() {
        let state = Md3TimePickerState::new(0, 0, false).with_empty_initial_time(Some((99, 99)));
        assert_eq!(state.hour, 23);
        assert_eq!(state.minute, 59);
        assert_eq!(state.empty_initial_time, Some((23, 59)));
        assert!(state.value_set);
    }

    #[test]
    fn with_empty_initial_time_none_clears_empty_initial_time_and_value_set() {
        let state = Md3TimePickerState::new(9, 15, false).with_empty_initial_time(None);
        assert_eq!(state.empty_initial_time, None);
        assert!(!state.value_set);
    }
}

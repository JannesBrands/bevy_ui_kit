use bevy_ui_foundation::Alignment;

use super::{
    AlignItems, BackgroundColor, ChildOf, Color, Commands, Component,
    CupertinoChangeReportingBehavior, CupertinoThemeData, CupertinoTimerChanged,
    CupertinoWheelKind, DATE_PICKER_HEIGHT, DATE_PICKER_WIDTH, DEFAULT_ITEM_EXTENT, Entity,
    MAX_TIMER_DURATION_SECS, Node, PickerColumnParams, TIMER_COLUMN_WIDTH_DP,
    TIMER_PICKER_COLUMN_PAD_DP, TIMER_PICKER_FONT_MAGNIFICATION, TIMER_PICKER_HMS_WIDTH, Val,
    distribute_picker_column_widths, spawn_picker_column, usize_to_f32, wheel_pickable,
};
use crate::foundations::colors::CupertinoDynamicColor;
use crate::foundations::localization::CupertinoLocalizations;
use crate::foundations::theme::CupertinoBgColor;

/// Unit word painted beside a timer wheel's centred row and used in
/// its semantics labels (Flutter `timerPickerHourLabel` /
/// `MinuteLabel` / `SecondLabel` defaults). `value` is the row index
/// (only the hour singular/plural split reads it).
pub(super) const fn timer_unit_word(column: CupertinoTimerColumn, value: usize) -> &'static str {
    match column {
        CupertinoTimerColumn::Hour if value == 1 => "hour",
        CupertinoTimerColumn::Hour => "hours",
        CupertinoTimerColumn::Minute => "min.",
        CupertinoTimerColumn::Second => "sec.",
    }
}

// ── Timer picker ────────────────────────────────────────────────────────

/// Display mode of a [`CupertinoTimerPicker`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CupertinoTimerPickerMode {
    /// Hours and minutes.
    Hm,
    /// Minutes and seconds.
    Ms,
    /// Hours, minutes, and seconds (the default).
    #[default]
    Hms,
}

/// One wheel column of a [`CupertinoTimerPicker`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoTimerColumn {
    /// Hours (`0..=23`).
    Hour,
    /// Minutes (`0..=59`).
    Minute,
    /// Seconds (`0..=59`).
    Second,
}

/// Selection state of a [`CupertinoTimerPicker`].
#[derive(Component, Debug, Clone, PartialEq)]
pub struct CupertinoTimerPickerState {
    pub(super) mode: CupertinoTimerPickerMode,
    pub(super) hour: u32,
    pub(super) minute: u32,
    pub(super) second: u32,
    pub(super) minute_interval: u32,
    second_interval: u32,
    pub(super) enabled: bool,
    pub(super) item_extent: f32,
    pub(super) change_reporting_behavior: CupertinoChangeReportingBehavior,
    // Localized unit-word snapshot (WP-28-1, CUP-F09): the spawn
    // and semantics paths read these instead of the hardcoded
    // English words; the paint sync re-resolves live from the
    // effective localizations. Defaults are Flutter's English
    // (`timerPickerHourLabel`/`MinuteLabel`/`SecondLabel`).
    pub(super) timer_hour_label_singular: String,
    pub(super) timer_hour_label_plural: String,
    pub(super) timer_minute_label: String,
    pub(super) timer_second_label: String,
}

impl CupertinoTimerPickerState {
    /// Creates a timer picker state from a countdown duration in seconds.
    ///
    /// Durations above `23:59:59` and below zero (impossible for `u32`) are
    /// clamped to [`MAX_TIMER_DURATION_SECS`].
    #[must_use]
    pub fn new(mode: CupertinoTimerPickerMode, duration_secs: u32) -> Self {
        let secs = duration_secs.min(MAX_TIMER_DURATION_SECS);
        Self {
            mode,
            hour: secs / 3_600,
            minute: (secs / 60) % 60,
            second: secs % 60,
            minute_interval: 1,
            second_interval: 1,
            enabled: true,
            item_extent: DEFAULT_ITEM_EXTENT,
            change_reporting_behavior: CupertinoChangeReportingBehavior::OnScrollUpdate,
            timer_hour_label_singular: "hour".to_owned(),
            timer_hour_label_plural: "hours".to_owned(),
            timer_minute_label: "min.".to_owned(),
            timer_second_label: "sec.".to_owned(),
        }
    }

    /// Snapshots the timer unit words (Flutter
    /// `timerPickerHourLabel`/`MinuteLabel`/`SecondLabel`,
    /// WP-28-1/CUP-F09): the spawn-time painted word and the
    /// column semantics labels read this snapshot.
    #[must_use]
    pub fn with_timer_unit_labels(
        mut self,
        hour_singular: impl Into<String>,
        hour_plural: impl Into<String>,
        minute: impl Into<String>,
        second: impl Into<String>,
    ) -> Self {
        self.timer_hour_label_singular = hour_singular.into();
        self.timer_hour_label_plural = hour_plural.into();
        self.timer_minute_label = minute.into();
        self.timer_second_label = second.into();
        self
    }

    /// Snapshots the timer unit words from a localization value
    /// (the date picker's `.localizations(...)` spawn pattern).
    #[must_use]
    pub fn with_localizations(mut self, localizations: &CupertinoLocalizations) -> Self {
        self.timer_hour_label_singular
            .clone_from(&localizations.timer_hour_label_singular);
        self.timer_hour_label_plural
            .clone_from(&localizations.timer_hour_label_plural);
        self.timer_minute_label
            .clone_from(&localizations.timer_minute_label);
        self.timer_second_label
            .clone_from(&localizations.timer_second_label);
        self
    }

    /// The snapshot unit word for `column` at row `value` (only the
    /// hour singular/plural split reads `value`).
    #[must_use]
    pub fn unit_word(&self, column: CupertinoTimerColumn, value: usize) -> &str {
        match column {
            CupertinoTimerColumn::Hour if value == 1 => &self.timer_hour_label_singular,
            CupertinoTimerColumn::Hour => &self.timer_hour_label_plural,
            CupertinoTimerColumn::Minute => &self.timer_minute_label,
            CupertinoTimerColumn::Second => &self.timer_second_label,
        }
    }

    /// Sets the minute granularity; non-factors of 60 fall back to `1`
    /// (asserted in debug builds, `date_picker.dart:317-321` — C35).
    #[must_use]
    pub const fn with_minute_interval(mut self, minute_interval: u32) -> Self {
        debug_assert!(
            minute_interval > 0 && 60 % minute_interval == 0,
            "minuteInterval must be a positive divisor of 60"
        );
        if minute_interval > 0 && 60 % minute_interval == 0 {
            self.minute_interval = minute_interval;
        }
        self
    }

    /// Sets the second granularity; non-factors of 60 fall back to `1`
    /// (asserted in debug builds, as for minutes — C35).
    #[must_use]
    pub const fn with_second_interval(mut self, second_interval: u32) -> Self {
        debug_assert!(
            second_interval > 0 && 60 % second_interval == 0,
            "secondInterval must be a positive divisor of 60"
        );
        if second_interval > 0 && 60 % second_interval == 0 {
            self.second_interval = second_interval;
        }
        self
    }

    /// Enables or disables the picker.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets the uniform row extent threaded to every column wheel
    /// (Flutter `itemExtent`, default 32).
    #[must_use]
    pub fn with_item_extent(mut self, item_extent: f32) -> Self {
        debug_assert!(
            item_extent > 0.0 && item_extent.is_finite(),
            "itemExtent must be > 0 (picker.dart:98-101)"
        );
        if item_extent.is_finite() && item_extent > 0.0 {
            self.item_extent = item_extent;
        }
        self
    }

    /// Uniform row extent of the column wheels.
    #[must_use]
    pub const fn item_extent(&self) -> f32 {
        self.item_extent
    }

    /// Sets when column changes are reported (Flutter
    /// `changeReportingBehavior`).
    #[must_use]
    pub const fn with_change_reporting_behavior(
        mut self,
        behavior: CupertinoChangeReportingBehavior,
    ) -> Self {
        self.change_reporting_behavior = behavior;
        self
    }

    /// When column changes are reported.
    #[must_use]
    pub const fn change_reporting_behavior(&self) -> CupertinoChangeReportingBehavior {
        self.change_reporting_behavior
    }

    /// Display mode.
    #[must_use]
    pub const fn mode(&self) -> CupertinoTimerPickerMode {
        self.mode
    }

    /// Selected hours (`0..=23`).
    #[must_use]
    pub const fn hour(&self) -> u32 {
        self.hour
    }

    /// Selected minutes (`0..=59`).
    #[must_use]
    pub const fn minute(&self) -> u32 {
        self.minute
    }

    /// Selected seconds (`0..=59`).
    #[must_use]
    pub const fn second(&self) -> u32 {
        self.second
    }

    /// Minute granularity.
    #[must_use]
    pub const fn minute_interval(&self) -> u32 {
        self.minute_interval
    }

    /// Second granularity.
    #[must_use]
    pub const fn second_interval(&self) -> u32 {
        self.second_interval
    }

    /// Whether the picker accepts input.
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Screen-reader labels of every row of `column` (WP-12 C33):
    /// Flutter's timer semantics concatenate the value and its unit
    /// word (`"2hours"`, `"5min."`, `"5sec."`), read from the
    /// snapshot unit words (WP-28-1, CUP-F09).
    #[must_use]
    pub fn column_semantics_labels(&self, column: CupertinoTimerColumn) -> Vec<String> {
        let count = self.column_item_count(column);
        Vec::from_fn(count, |index| {
            let value = match column {
                CupertinoTimerColumn::Hour => u32::try_from(index).unwrap_or_default(),
                CupertinoTimerColumn::Minute => {
                    u32::try_from(index).unwrap_or_default() * self.minute_interval
                }
                CupertinoTimerColumn::Second => {
                    u32::try_from(index).unwrap_or_default() * self.second_interval
                }
            };
            format!("{}{}", value, self.unit_word(column, index))
        })
    }

    /// Screen-reader labels of every row of `column` in an
    /// explicit localization value (WP-28-1, CUP-F09): the live
    /// paint/semantics sync passes the effective (scoped or
    /// global) localizations so runtime edits announce localized
    /// timer words without re-spawning. A `None` label method
    /// falls back to the snapshot word.
    #[must_use]
    pub fn column_semantics_labels_with_localizations(
        &self,
        column: CupertinoTimerColumn,
        localizations: &CupertinoLocalizations,
    ) -> Vec<String> {
        let count = self.column_item_count(column);
        Vec::from_fn(count, |index| {
            let value = match column {
                CupertinoTimerColumn::Hour => u32::try_from(index).unwrap_or_default(),
                CupertinoTimerColumn::Minute => {
                    u32::try_from(index).unwrap_or_default() * self.minute_interval
                }
                CupertinoTimerColumn::Second => {
                    u32::try_from(index).unwrap_or_default() * self.second_interval
                }
            };
            let word = match column {
                CupertinoTimerColumn::Hour => localizations
                    .timer_picker_hour_label(value)
                    .unwrap_or_else(|| self.unit_word(column, index).to_owned()),
                CupertinoTimerColumn::Minute => localizations
                    .timer_picker_minute_label(value)
                    .unwrap_or_else(|| self.unit_word(column, index).to_owned()),
                CupertinoTimerColumn::Second => localizations
                    .timer_picker_second_label(value)
                    .unwrap_or_else(|| self.unit_word(column, index).to_owned()),
            };
            format!("{value}{word}")
        })
    }

    /// Reported countdown duration in seconds.
    ///
    /// Only the fields of the active mode contribute: `hm` reports hours and
    /// minutes, `ms` reports minutes and seconds, `hms` reports all three.
    /// The reported value is the truncated (mode-filtered) duration
    /// Flutter reports, never the untruncated stored fields (C35).
    #[must_use]
    pub const fn duration_secs(&self) -> u32 {
        match self.mode {
            CupertinoTimerPickerMode::Hm => self.hour * 3_600 + self.minute * 60,
            CupertinoTimerPickerMode::Ms => self.minute * 60 + self.second,
            CupertinoTimerPickerMode::Hms => self.hour * 3_600 + self.minute * 60 + self.second,
        }
    }

    /// Builds the semantic change event for `entity`.
    #[must_use]
    pub const fn changed_event(&self, entity: Entity) -> CupertinoTimerChanged {
        CupertinoTimerChanged {
            entity,
            duration_secs: self.duration_secs(),
        }
    }

    /// Wheel columns shown by the current mode.
    #[must_use]
    pub fn columns(&self) -> Vec<CupertinoTimerColumn> {
        match self.mode {
            CupertinoTimerPickerMode::Hm => {
                vec![CupertinoTimerColumn::Hour, CupertinoTimerColumn::Minute]
            }
            CupertinoTimerPickerMode::Ms => {
                vec![CupertinoTimerColumn::Minute, CupertinoTimerColumn::Second]
            }
            CupertinoTimerPickerMode::Hms => vec![
                CupertinoTimerColumn::Hour,
                CupertinoTimerColumn::Minute,
                CupertinoTimerColumn::Second,
            ],
        }
    }

    /// Number of rows of `column`.
    #[must_use]
    pub fn column_item_count(&self, column: CupertinoTimerColumn) -> usize {
        match column {
            CupertinoTimerColumn::Hour => 24,
            CupertinoTimerColumn::Minute => (60 / self.minute_interval.max(1)) as usize,
            CupertinoTimerColumn::Second => (60 / self.second_interval.max(1)) as usize,
        }
    }

    /// Labels of every row of `column`.
    #[must_use]
    pub fn column_labels(&self, column: CupertinoTimerColumn) -> Vec<String> {
        let count = self.column_item_count(column);
        match column {
            CupertinoTimerColumn::Hour => Vec::from_fn(count, |hour| format!("{hour:02}")),
            CupertinoTimerColumn::Minute => Vec::from_fn(count, |index| {
                format!(
                    "{:02}",
                    u32::try_from(index).unwrap_or_default() * self.minute_interval
                )
            }),
            CupertinoTimerColumn::Second => Vec::from_fn(count, |index| {
                format!(
                    "{:02}",
                    u32::try_from(index).unwrap_or_default() * self.second_interval
                )
            }),
        }
    }

    /// Measured content width (logical pixels, before the per-column
    /// `2 × 4` dp padding) of `column` (CUP-03).
    ///
    /// Mirrors Flutter's timer measurement (`date_picker.dart:
    /// 2400-2460`): the widest number at the magnified picker style
    /// size (`picker_font_size_dp`, already multiplied by
    /// [`super::TIMER_PICKER_FONT_MAGNIFICATION`] at spawn), plus
    /// the 6 dp label pad, plus the widest localized unit word at
    /// the fixed 17 pt label size (the hour column considers both
    /// its singular and plural words). An invalid font size falls
    /// back to [`TIMER_COLUMN_WIDTH_DP`] minus its padding.
    #[must_use]
    pub fn measured_column_content_width(
        &self,
        column: CupertinoTimerColumn,
        picker_font_size_dp: f32,
    ) -> f32 {
        let number_width =
            super::widest_picker_text_width(&self.column_labels(column), picker_font_size_dp);
        let unit_candidates: Vec<String> = match column {
            CupertinoTimerColumn::Hour => vec![
                self.unit_word(column, 1).to_owned(),
                self.unit_word(column, 0).to_owned(),
            ],
            CupertinoTimerColumn::Minute | CupertinoTimerColumn::Second => {
                vec![self.unit_word(column, 0).to_owned()]
            }
        };
        let unit_width = super::widest_picker_text_width(
            &unit_candidates,
            super::TIMER_PICKER_LABEL_FONT_SIZE_DP,
        );
        let measured = number_width + super::TIMER_PICKER_LABEL_PAD_DP + unit_width;
        if measured > super::TIMER_PICKER_LABEL_PAD_DP && measured.is_finite() {
            measured
        } else {
            (-2.0_f32)
                .mul_add(TIMER_PICKER_COLUMN_PAD_DP, TIMER_COLUMN_WIDTH_DP)
                .max(0.0)
        }
    }

    /// Row index currently selected in `column`.
    #[must_use]
    pub fn selected_index(&self, column: CupertinoTimerColumn) -> Option<usize> {
        let count = self.column_item_count(column);
        if count == 0 {
            return None;
        }
        let index = match column {
            CupertinoTimerColumn::Hour => self.hour as usize,
            CupertinoTimerColumn::Minute => (self.minute / self.minute_interval.max(1)) as usize,
            CupertinoTimerColumn::Second => (self.second / self.second_interval.max(1)) as usize,
        };
        Some(index.min(count - 1))
    }

    /// Selects row `index` of `column`, returning the new duration when it
    /// changed.
    pub fn set_column_index(&mut self, column: CupertinoTimerColumn, index: usize) -> Option<u32> {
        if !self.enabled {
            return None;
        }
        let count = self.column_item_count(column);
        if count == 0 {
            return None;
        }
        let index = u32::try_from(index.min(count - 1)).unwrap_or_default();
        let changed = match column {
            CupertinoTimerColumn::Hour => {
                let value = index.min(23);
                let changed = value != self.hour;
                self.hour = value;
                changed
            }
            CupertinoTimerColumn::Minute => {
                let value = (index * self.minute_interval).min(59);
                let changed = value != self.minute;
                self.minute = value;
                changed
            }
            CupertinoTimerColumn::Second => {
                let value = (index * self.second_interval).min(59);
                let changed = value != self.second;
                self.second = value;
                changed
            }
        };
        changed.then(|| self.duration_secs())
    }

    /// Moves `column` by `delta` rows (wrapping like the iOS wheels).
    pub fn adjust_column(&mut self, column: CupertinoTimerColumn, delta: i32) -> Option<u32> {
        let count = i64::try_from(self.column_item_count(column)).unwrap_or(i64::MAX);
        if count == 0 {
            return None;
        }
        let current = i64::try_from(self.selected_index(column).unwrap_or(0)).unwrap_or(i64::MAX);
        let next = (current + i64::from(delta)).rem_euclid(count);
        self.set_column_index(column, usize::try_from(next).unwrap_or_default())
    }

    /// Sets the whole duration, decomposed into hours, minutes, and seconds.
    pub fn set_duration_secs(&mut self, duration_secs: u32) -> Option<u32> {
        if !self.enabled {
            return None;
        }
        let secs = duration_secs.min(MAX_TIMER_DURATION_SECS);
        let before = self.duration_secs();
        self.hour = secs / 3_600;
        self.minute = (secs / 60) % 60;
        self.second = secs % 60;
        let after = self.duration_secs();
        if before == after { None } else { Some(after) }
    }

    /// Enables or disables the picker.
    pub const fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
}

/// iOS-style countdown timer picker.
///
/// ```ignore
/// let picker = CupertinoTimerPicker::new(CupertinoTimerPickerMode::Hms, 3_661)
///     .spawn(&mut commands, parent, &theme);
/// ```
pub struct CupertinoTimerPicker {
    pub(super) state: CupertinoTimerPickerState,
    width: Option<f32>,
    height: Option<f32>,
    fill_parent: bool,
    alignment: Alignment,
    background_color: Option<CupertinoDynamicColor>,
    selection_overlay_builder: Option<std::sync::Arc<super::CupertinoSelectionOverlayBuilder>>,
}

impl CupertinoTimerPicker {
    /// Creates a timer picker for `mode` at `initial_duration_secs`.
    ///
    /// The initial duration is frozen at the first spawn (Flutter
    /// ignores `initialDuration` changes after the first build); the
    /// spawned state remains the programmatic API.
    #[must_use]
    pub fn new(mode: CupertinoTimerPickerMode, initial_duration_secs: u32) -> Self {
        Self {
            state: CupertinoTimerPickerState::new(mode, initial_duration_secs),
            width: None,
            height: None,
            fill_parent: false,
            alignment: Alignment::Center,
            background_color: None,
            selection_overlay_builder: None,
        }
    }

    /// Overrides the picker width in logical pixels (default: the
    /// mode's reference width).
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = Some(width);
        }
        self
    }

    /// Overrides the picker height in logical pixels (default
    /// [`DATE_PICKER_HEIGHT`]).
    #[must_use]
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.height = Some(height);
        }
        self
    }

    /// Sizes the picker content to its parent (`100%` width and
    /// height) instead of the intrinsic timer box. Retained for
    /// source compatibility: CUP-03 gave the timer picker
    /// Flutter's `Align` root (`date_picker.dart:2948`), which
    /// always fills the parent — this flag now only decides
    /// whether the aligned content box fills too or keeps its
    /// intrinsic (but parent-capped) size.
    #[must_use]
    pub const fn fill_parent(mut self, fill_parent: bool) -> Self {
        self.fill_parent = fill_parent;
        self
    }

    /// Aligns the intrinsic timer box inside the parent-filling
    /// root (Flutter `alignment`, default `Alignment.center`,
    /// `date_picker.dart:2205,2948`): continuous factors snap to
    /// the nearest discrete `JustifyContent`/`AlignItems` pair,
    /// exactly like the foundation `Alignment` mapping.
    #[must_use]
    pub const fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Paints the picker root with `color` (Flutter
    /// `backgroundColor`); unset keeps the transparent default.
    #[must_use]
    pub const fn background_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Sets the uniform row extent threaded to every column wheel.
    #[must_use]
    pub fn item_extent(mut self, item_extent: f32) -> Self {
        self.state = self.state.with_item_extent(item_extent);
        self
    }

    /// Sets when column changes are reported (Flutter
    /// `changeReportingBehavior`).
    #[must_use]
    pub fn change_reporting_behavior(mut self, behavior: CupertinoChangeReportingBehavior) -> Self {
        self.state = self.state.with_change_reporting_behavior(behavior);
        self
    }

    /// Sets the minute granularity.
    #[must_use]
    pub fn minute_interval(mut self, minute_interval: u32) -> Self {
        self.state = self.state.with_minute_interval(minute_interval);
        self
    }

    /// Sets the second granularity.
    #[must_use]
    pub fn second_interval(mut self, second_interval: u32) -> Self {
        self.state = self.state.with_second_interval(second_interval);
        self
    }

    /// Enables or disables the picker.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.state = self.state.enabled(enabled);
        self
    }

    /// Snapshots a localization value's timer unit words into the
    /// spawn (WP-28-1, CUP-F09 — the date picker's snapshot
    /// pattern; spawning cannot read the resource, so hosts pass
    /// the value they inserted for the sync systems).
    #[must_use]
    pub fn localizations(mut self, localizations: &CupertinoLocalizations) -> Self {
        self.state = self.state.with_localizations(localizations);
        self
    }

    /// Snapshots custom timer unit words into the spawn (see
    /// [`Self::localizations`]).
    #[must_use]
    pub fn with_timer_unit_labels(
        mut self,
        hour_singular: impl Into<String>,
        hour_plural: impl Into<String>,
        minute: impl Into<String>,
        second: impl Into<String>,
    ) -> Self {
        self.state = self
            .state
            .with_timer_unit_labels(hour_singular, hour_plural, minute, second);
        self
    }

    /// Borrows the configured state.
    #[must_use]
    pub const fn state(&self) -> &CupertinoTimerPickerState {
        &self.state
    }

    /// Spawns the multi-column picker under `parent` and returns its root.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the aligned content box and its measured columns"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let width = self.width.unwrap_or_else(|| {
            if self.state.mode() == CupertinoTimerPickerMode::Hms {
                TIMER_PICKER_HMS_WIDTH
            } else {
                DATE_PICKER_WIDTH
            }
        });
        let height = self.height.unwrap_or(DATE_PICKER_HEIGHT);
        let root = commands.spawn_empty().id();
        let background = self
            .background_color
            .map_or(Color::NONE, |color| theme.resolved_color(&color));
        // CUP-03: Flutter wraps the timer in
        // `Align(alignment: widget.alignment, child: SizedBox(...))`
        // (`date_picker.dart:2921-2948`): the root fills the parent
        // and aligns the intrinsic content box, whose width the
        // `LayoutBuilder` caps at the parent width. The root here
        // is that `Align` (row flex: justify = horizontal,
        // align-items = vertical); the content box below mirrors
        // the `SizedBox` with `max_width/max_height: Percent(100)`
        // caps instead of the reference measures.
        commands.entity(root).insert((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: self.alignment.justify_content(),
                align_items: self.alignment.align_items(),
                ..Node::default()
            },
            BackgroundColor(background),
            wheel_pickable(self.state.is_enabled()),
            self.state.clone(),
            ChildOf(parent),
        ));
        if let Some(color) = self.background_color {
            commands.entity(root).insert(CupertinoBgColor(color));
        }

        let content = commands
            .spawn((
                Node {
                    width: if self.fill_parent {
                        Val::Percent(100.0)
                    } else {
                        Val::Px(width)
                    },
                    height: if self.fill_parent {
                        Val::Percent(100.0)
                    } else {
                        Val::Px(height)
                    },
                    max_width: if self.fill_parent {
                        Val::Auto
                    } else {
                        Val::Percent(100.0)
                    },
                    max_height: if self.fill_parent {
                        Val::Auto
                    } else {
                        Val::Percent(100.0)
                    },
                    // RTL spawn: column order mirrors (same textDirection
                    // resolution as the date picker row).
                    flex_direction: crate::components::shared::rtl_row_direction(theme.direction),
                    align_items: AlignItems::Center,
                    ..Node::default()
                },
                ChildOf(root),
            ))
            .id();

        let columns = self.state.columns();
        let column_count = columns.len();
        // CUP-03: column widths are measured from the widest number
        // (at the magnified picker style size) plus the localized
        // unit word, plus `2 × 4` dp of half-column padding; any
        // remaining explicit width splits between the first and
        // last columns, like the date picker's layout delegate.
        let picker_font_size = theme.text_theme.picker.font_size * TIMER_PICKER_FONT_MAGNIFICATION;
        let content_widths: Vec<f32> = columns
            .iter()
            .map(|column| {
                self.state
                    .measured_column_content_width(*column, picker_font_size)
            })
            .collect();
        let padded_total: f32 = content_widths
            .iter()
            .map(|width| TIMER_PICKER_COLUMN_PAD_DP.mul_add(2.0, *width))
            .sum();
        let available_width = if self.fill_parent {
            padded_total
        } else {
            width
        };
        let column_widths_px = distribute_picker_column_widths(
            &content_widths,
            available_width,
            TIMER_PICKER_COLUMN_PAD_DP,
        );
        for (position, column) in columns.into_iter().enumerate() {
            let width_px = column_widths_px.get(position).copied().unwrap_or(0.0);
            let share_percent = if available_width > 0.0 {
                100.0 * width_px / available_width
            } else {
                100.0 / usize_to_f32(column_count)
            };
            spawn_timer_column(
                commands,
                content,
                root,
                theme,
                &self.state,
                column,
                position,
                column_count,
                height,
                share_percent,
                if self.fill_parent {
                    None
                } else {
                    Some(width_px)
                },
                self.selection_overlay_builder.clone(),
            );
        }
        root
    }
}

/// Spawns one column wheel of a timer picker.
#[allow(
    clippy::too_many_arguments,
    reason = "column spawn mirrors the timer picker spawn fields one for one"
)]
fn spawn_timer_column(
    commands: &mut Commands,
    root: Entity,
    owner: Entity,
    theme: &CupertinoThemeData,
    state: &CupertinoTimerPickerState,
    column: CupertinoTimerColumn,
    position: usize,
    column_count: usize,
    height: f32,
    width_share_percent: f32,
    width_hint_px: Option<f32>,
    selection_overlay_builder: Option<std::sync::Arc<super::CupertinoSelectionOverlayBuilder>>,
) {
    let labels = state.column_labels(column);
    spawn_picker_column(
        commands,
        root,
        theme,
        &labels,
        state.selected_index(column).unwrap_or(0),
        !matches!(column, CupertinoTimerColumn::Hour),
        state.is_enabled(),
        height,
        position,
        column_count,
        CupertinoWheelKind::TimerColumn(column),
        Some(column),
        PickerColumnParams {
            item_extent: state.item_extent(),
            width_share_percent,
            change_reporting_behavior: state.change_reporting_behavior(),
            semantics_labels: state.column_semantics_labels(column),
            // The spawn-frame painted unit word comes from the
            // snapshot too (WP-28-1/CUP-F09; the paint sync keeps
            // it live from the effective localizations).
            timer_unit_word: Some(
                state
                    .unit_word(column, state.selected_index(column).unwrap_or(0))
                    .to_owned(),
            ),
            // Flutter timer off-axis rule (`date_picker.dart:1708`):
            // `(i - 1) * 0.3 * textDirectionFactor`.
            off_axis_factor: (usize_to_f32(position) - 1.0)
                * 0.3
                * if theme.direction.is_rtl() { -1.0 } else { 1.0 },
            width_hint_px,
            selection_overlay_builder,
            // The columns parent under the alignment content box
            // (CUP-03) but keep reporting to the state root.
            target_owner: Some(owner),
            ..PickerColumnParams::new()
        },
    );
}

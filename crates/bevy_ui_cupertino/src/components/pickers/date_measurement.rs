//! Measured date-picker column widths (CUP-03, split out of
//! `date_picker.rs` for the LOC budget): the longest-localized-label
//! sampling behind [`CupertinoDatePickerState::measured_column_content_width`].

use bevy_ui_foundation::date::civil_date;

use crate::foundations::localization::default_localizations;

use super::date_picker::{CupertinoDateColumn, CupertinoDatePickerMode, CupertinoDatePickerState};
use super::{CupertinoDateTime, widest_picker_text_width};

impl CupertinoDatePickerState {
    /// Measured content width (logical pixels, before the per-column
    /// `2 × 12` dp padding) of `column` at `font_size_dp` (CUP-03).
    ///
    /// The candidates are the column's longest localized labels,
    /// sampled exactly like Flutter's `_getColumnWidth`
    /// (`date_picker.dart:546-606`): all twelve wide month names,
    /// days `1..=31` (plus the weekday forms when `showDayOfWeek`
    /// is on), the year endpoints, the medium date of the 25th of
    /// every month (plus the today label the medium column can
    /// paint), every hour/minute label, both day-period labels,
    /// and `:`. Widths come from
    /// [`super::widest_picker_text_width`] at `font_size_dp`; an
    /// invalid font size falls back to the
    /// [`Self::column_width_weight`] constant minus its padding.
    /// Spawning passes the unscaled picker style size (Flutter
    /// wraps the date/time builds in `withNoTextScaling`,
    /// `date_picker.dart:1318`); hosts measuring for a scaled
    /// style pass the scaled size explicitly.
    #[must_use]
    pub fn measured_column_content_width(
        &self,
        column: CupertinoDateColumn,
        font_size_dp: f32,
    ) -> f32 {
        let candidates: Vec<String> = match column {
            CupertinoDateColumn::Month => (0..12)
                .map(|index| self.column_label_at(column, index))
                .collect(),
            CupertinoDateColumn::Day => {
                let mut labels: Vec<String> = (0..31)
                    .map(|index| self.column_label_at(column, index))
                    .collect();
                if self.show_day_of_week && self.mode == CupertinoDatePickerMode::Date {
                    let localizations = default_localizations();
                    for weekday in 1..=7 {
                        labels.push(localizations.date_picker_day_of_month_with_locale(
                            31,
                            Some(weekday),
                            &self.locale,
                        ));
                    }
                }
                labels
            }
            CupertinoDateColumn::Year => {
                let count = self.column_item_count(column);
                vec![
                    self.column_label_at(column, 0),
                    self.column_label_at(column, count.saturating_sub(1)),
                ]
            }
            CupertinoDateColumn::Date => {
                let mut labels = vec![self.today_label.clone()];
                for month in 1..=12_u32 {
                    let date = CupertinoDateTime::new(2018, month, 25, 0, 0, 0);
                    let month_byte = u8::try_from(month).unwrap_or(1);
                    let label = civil_date(2018, month_byte, 25).map_or_else(
                        || date.medium_date_label_with_locale(&self.locale),
                        |civil| {
                            default_localizations()
                                .date_picker_medium_date_with_locale(&civil, &self.locale)
                        },
                    );
                    labels.push(label);
                }
                labels
            }
            CupertinoDateColumn::Hour => (0..24)
                .map(|index| self.column_label_at(column, index))
                .collect(),
            CupertinoDateColumn::Minute => (0..self.column_item_count(column))
                .map(|index| self.column_label_at(column, index))
                .collect(),
            CupertinoDateColumn::DayPeriod => {
                vec![self.am_label.clone(), self.pm_label.clone()]
            }
            CupertinoDateColumn::TimeSeparator => vec![":".to_owned()],
        };
        let measured = widest_picker_text_width(&candidates, font_size_dp);
        if measured > 0.0 && measured.is_finite() {
            measured
        } else {
            (-2.0_f32)
                .mul_add(
                    super::DATE_PICKER_COLUMN_PAD_DP,
                    self.column_width_weight(column),
                )
                .max(0.0)
        }
    }
}

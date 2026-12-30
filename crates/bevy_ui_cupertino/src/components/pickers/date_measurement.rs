//! Measured date-picker column widths (CUP-03, split out of
//! `date_picker.rs` for the LOC budget): the longest-localized-label
//! sampling behind [`CupertinoDatePickerState::measured_column_content_width`].

use bevy_ui_foundation::date::civil_date;

use crate::foundations::localization::default_localizations;

use super::date_picker::{CupertinoDateColumn, CupertinoDatePickerMode, CupertinoDatePickerState};
use super::{CupertinoDateTime, usize_to_f32, widest_picker_text_width};

impl CupertinoDatePickerState {
    /// Records a laid-out row width (logical px at `font_size_dp`)
    /// into the monotonic measured cache behind
    /// [`Self::measured_column_content_width`]; returns `true` when
    /// the cache grew. The paint sync feeds pooled rows' text
    /// layout widths here so column slots converge on Flutter's
    /// `TextPainter` measurements as labels pool.
    pub(super) fn record_measured_content_width(
        &mut self,
        column: CupertinoDateColumn,
        width_px: f32,
        font_size_dp: f32,
    ) -> bool {
        if !(width_px > 0.0
            && width_px.is_finite()
            && font_size_dp > 0.0
            && font_size_dp.is_finite())
        {
            return false;
        }
        let slot = &mut self.measured_content_ratios[column as usize];
        let ratio = width_px / font_size_dp;
        if ratio > *slot {
            *slot = ratio;
            true
        } else {
            false
        }
    }

    /// Cached measured content width of `column` at `font_size_dp`
    /// (the widest pooled row seen so far), `0.0` before any row of
    /// the column was laid out.
    #[must_use]
    pub(super) fn cached_measured_content_width(
        &self,
        column: CupertinoDateColumn,
        font_size_dp: f32,
    ) -> f32 {
        self.measured_content_ratios[column as usize] * font_size_dp
    }

    /// Measured content width (logical pixels, before the per-column
    /// `2 × 12` dp padding) of `column` at `font_size_dp` (CUP-03).
    ///
    /// The widest laid-out row measured so far competes with the
    /// estimate below (the wider wins, except for the year column,
    /// whose Flutter width comes from one sampled year). The
    /// candidates are the column's longest
    /// localized labels, sampled exactly like Flutter's
    /// `_getColumnWidth` (`date_picker.dart:546-606`): all twelve
    /// wide month names, days `1..=31` (plus the weekday forms when
    /// `showDayOfWeek` is on), the year endpoints, the medium date
    /// of the 25th of every month (plus the today label the medium
    /// column can paint), every hour/minute label, both day-period
    /// labels, and `:`. Widths come from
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
        // The laid-out cache can only see pooled labels; Flutter
        // measures its sampled candidates (`_getColumnWidth`), some
        // of which never pool at the current selection (the medium
        // column's September 25th-of-the-month labels). Take the wider of the two —
        // except the year column, whose Flutter width comes from
        // the single sampled year above, so pooled later years
        // (wider digits) must not widen its slot.
        let cached = if column == CupertinoDateColumn::Year {
            0.0
        } else {
            self.cached_measured_content_width(column, font_size_dp)
        };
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
            // Flutter samples only `datePickerYear(2018)` for the
            // year column (`date_picker.dart:596-597`), so its slot
            // tracks that one representative year, not the widest
            // pooled year.
            CupertinoDateColumn::Year => vec!["2018".to_owned()],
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
            // Flutter samples `datePickerHour(0..24)` — the plain
            // 24-hour labels — even in 12-hour mode
            // (`date_picker.dart:574-577`), so the hour slot tracks
            // two-digit 24-hour labels, not the widest 12-hour one.
            CupertinoDateColumn::Hour => (0..24).map(|index| index.to_string()).collect(),
            CupertinoDateColumn::Minute => (0..self.column_item_count(column))
                .map(|index| self.column_label_at(column, index))
                .collect(),
            CupertinoDateColumn::DayPeriod => {
                vec![self.am_label.clone(), self.pm_label.clone()]
            }
            CupertinoDateColumn::TimeSeparator => vec![":".to_owned()],
        };
        // Flutter's `TextPainter` measurement includes the
        // date-time picker style's letter spacing (0.4 dp per
        // character by default); the advance estimate does not, so
        // add the default tracking back per candidate.
        let estimated = if font_size_dp > 0.0 && font_size_dp.is_finite() {
            candidates
                .iter()
                .map(|text| {
                    0.4_f32.mul_add(
                        usize_to_f32(text.chars().count()),
                        widest_picker_text_width(std::slice::from_ref(text), font_size_dp),
                    )
                })
                .fold(0.0_f32, f32::max)
        } else {
            0.0
        };
        let measured = if estimated > 0.0 && estimated.is_finite() {
            estimated.max(cached)
        } else {
            cached
        };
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

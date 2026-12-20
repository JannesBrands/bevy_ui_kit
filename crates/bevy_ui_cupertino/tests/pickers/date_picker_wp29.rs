//! WP-29-1 (CUP-F09 rest) date-picker label tests, split out of
//! `date_picker.rs` to keep both files under the LOC limit.

use bevy_ui_cupertino::components::pickers::{
    CupertinoDateColumn, CupertinoDatePickerMode, CupertinoDatePickerState, CupertinoDateTime,
};
use bevy_ui_cupertino::foundation::date::Locale;

#[test]
fn date_picker_medium_column_uses_flutter_mmmed_token() {
    // CUP-F09: Flutter's `datePickerMediumDate` (`localizations.dart:460-464`)
    // is MMMEd with no comma and a day padded right to two columns
    // ("Sat Aug 31", "Sat Sep 7 "), replacing the comma-shaped legacy
    // label and the ICU medium pattern in the visible Date column.
    let aug = CupertinoDateTime::new(2024, 8, 31, 0, 0, 0);
    let sep = CupertinoDateTime::new(2024, 9, 7, 0, 0, 0);
    let en = CupertinoDatePickerState::new(CupertinoDatePickerMode::DateAndTime, aug)
        .with_minimum(aug)
        .with_maximum(aug);
    assert_eq!(
        en.column_labels(CupertinoDateColumn::Date),
        vec!["Sat Aug 31"]
    );
    let sep_en = CupertinoDatePickerState::new(CupertinoDatePickerMode::DateAndTime, sep)
        .with_minimum(sep)
        .with_maximum(sep);
    assert_eq!(
        sep_en.column_labels(CupertinoDateColumn::Date),
        vec!["Sat Sep 7 "]
    );
    let sep_de = CupertinoDatePickerState::new(CupertinoDatePickerMode::DateAndTime, sep)
        .with_locale(Locale::parse("de-DE").expect("de-DE locale"))
        .with_minimum(sep)
        .with_maximum(sep);
    assert_eq!(
        sep_de.column_labels(CupertinoDateColumn::Date),
        vec!["Sa Sep 7 "]
    );
}

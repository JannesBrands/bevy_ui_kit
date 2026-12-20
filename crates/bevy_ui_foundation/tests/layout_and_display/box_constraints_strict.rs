//! LAYOUT-04: opt-in strict `BoxConstraints` validity matching
//! Flutter's `debugAssertIsValid` (rendering/box.dart:565-599) while
//! the normalizing constructor stays unchanged.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::doc_markdown
)]

use bevy_ui_foundation::layout::BoxConstraints;

#[test]
fn try_new_accepts_valid_and_infinite_constraints() {
    assert_eq!(
        BoxConstraints::try_new(10.0, 100.0, 20.0, 200.0),
        Some(BoxConstraints {
            min_width: 10.0,
            max_width: 100.0,
            min_height: 20.0,
            max_height: 200.0,
        })
    );
    let unbounded = BoxConstraints::try_new(0.0, f32::INFINITY, 0.0, f32::INFINITY).unwrap();
    assert!(unbounded.is_strictly_valid());
    assert!(
        BoxConstraints::try_new(5.0, 5.0, 5.0, 5.0)
            .unwrap()
            .is_strictly_valid()
    );
}

#[test]
fn try_new_rejects_inverted_negative_and_nan_like_flutter_debug_assert() {
    // Inverted axes: Flutter's debugAssertIsValid throws
    // "BoxConstraints has non-normalized width/height constraints".
    assert_eq!(BoxConstraints::try_new(100.0, 90.0, 0.0, 50.0), None);
    assert_eq!(BoxConstraints::try_new(0.0, 50.0, 60.0, 50.0), None);
    // Negative minimum: Flutter "has a negative minimum width/height".
    assert_eq!(BoxConstraints::try_new(-1.0, 50.0, 0.0, 50.0), None);
    assert_eq!(BoxConstraints::try_new(0.0, 50.0, -1.0, 50.0), None);
    // NaN in any field: Flutter "has a NaN value".
    assert_eq!(BoxConstraints::try_new(f32::NAN, 50.0, 0.0, 50.0), None);
    assert_eq!(BoxConstraints::try_new(0.0, f32::NAN, 0.0, 50.0), None);
    assert_eq!(BoxConstraints::try_new(0.0, 50.0, f32::NAN, 50.0), None);
    assert_eq!(BoxConstraints::try_new(0.0, 50.0, 0.0, f32::NAN), None);
    // Negative maximum is both negative and inverted.
    assert_eq!(BoxConstraints::try_new(0.0, -5.0, 0.0, 50.0), None);
}

#[test]
fn normalizing_constructor_stays_compatible_and_strict_check_is_opt_in() {
    // Internal callers rely on `new` normalizing min > max to the
    // tight minimum instead of failing (documented deviation).
    let normalized = BoxConstraints::new(100.0, 90.0, 20.0, 10.0);
    assert_eq!(normalized.min_width, 100.0);
    assert_eq!(normalized.max_width, 100.0);
    assert_eq!(normalized.min_height, 20.0);
    assert_eq!(normalized.max_height, 20.0);
    assert!(normalized.is_strictly_valid());

    // Hand-built literal with inverted bounds is not strictly valid
    // while `is_normalized` remains the operation-level check.
    let hand_built = BoxConstraints {
        min_width: 100.0,
        max_width: 90.0,
        min_height: 0.0,
        max_height: 50.0,
    };
    assert!(!hand_built.is_strictly_valid());
    assert!(!hand_built.is_normalized());
    assert!(hand_built.normalize().is_strictly_valid());
}

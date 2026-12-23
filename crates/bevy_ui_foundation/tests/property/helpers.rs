//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use proptest::prelude::*;

/// Indices that reliably include the boundaries and saturation cases.
pub(crate) fn any_index() -> impl Strategy<Value = usize> {
    prop_oneof![
        Just(0usize),
        Just(1usize),
        Just(usize::MAX),
        any::<usize>(),
        0usize..=64,
    ]
}

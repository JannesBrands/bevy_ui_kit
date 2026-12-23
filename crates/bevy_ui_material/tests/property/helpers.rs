//! Helper functions that several modules of this test binary use.

#![allow(clippy::expect_used, reason = "test code")]

use proptest::prelude::*;

pub(crate) fn any_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::NAN),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(f32::MIN),
        Just(f32::MAX),
        Just(f32::MIN_POSITIVE),
        Just(-f32::MIN_POSITIVE),
        Just(f32::from_bits(1)),
        Just(-f32::from_bits(1)),
        Just(f32::from_bits(0x007f_ffff)),
        -1.0e12_f32..1.0e12_f32,
        -1.0_f32..1.0_f32,
    ]
}

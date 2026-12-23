//! RTL value mirroring for [`CupertinoSlider`](super::CupertinoSlider).
//!
//! Bevy's slider widget is left-to-right: a rightward drag and
//! `ArrowRight` increase its `SliderValue`, `Home` jumps to the native
//! range start, and `End` to the native range end (verified against
//! `bevy_ui_widgets` 0.20.1 `slider.rs`).
//!
//! Flutter's Cupertino slider paints the thumb at the mirrored travel
//! position in RTL (`visualPosition = 1 - value`,
//! `cupertino/slider.dart:488-498`) and mirrors drag deltas
//! (`slider.dart:515-518`).
//!
//! Instead of standing Bevy's widget down in RTL (the former runtime
//! direction gate, which made the `Slider` component's presence depend
//! on the theme), the logical Cupertino value and the native
//! `SliderValue` are kept as mirror images: translating between the
//! two spaces is the involution below, applied only at the two
//! boundaries — native→logical in the `ValueChange<f32>` observer and
//! logical→native when a value is written into `SliderValue` (spawn,
//! the programmatic sync, and the Cupertino apply path).
//!
//! Drags and `ArrowLeft`/`ArrowRight` then map correctly in both
//! directions with no direction-specific input code. `Home`/`End` remain
//! Bevy's native track ends, so in RTL `Home` lands on the logical
//! maximum and `End` on the logical minimum (the visual track start/end).

/// Mirrors `value` in `[min, max]`: the identity in LTR, and
/// `min + max - value` in RTL. The translation is an involution — the
/// same function maps logical→native and native→logical — endpoints
/// swap in RTL and the midpoint is fixed.
pub(super) const fn mirror_value(value: f32, min: f32, max: f32, rtl: bool) -> f32 {
    if rtl { min + max - value } else { value }
}

#[cfg(test)]
mod tests {
    use super::mirror_value;

    #[test]
    fn ltr_is_the_identity() {
        assert_eq!(mirror_value(0.0, 0.0, 100.0, false), 0.0);
        assert_eq!(mirror_value(30.0, 0.0, 100.0, false), 30.0);
        assert_eq!(mirror_value(100.0, 0.0, 100.0, false), 100.0);
    }

    #[test]
    fn rtl_mirrors_around_the_midpoint() {
        // Flutter reference: in RTL the visual position is
        // `1 - value` (`cupertino/slider.dart:489`), i.e. endpoints
        // swap and the midpoint stays fixed, for any range.
        assert_eq!(mirror_value(0.0, 0.0, 100.0, true), 100.0);
        assert_eq!(mirror_value(30.0, 0.0, 100.0, true), 70.0);
        assert_eq!(mirror_value(50.0, 0.0, 100.0, true), 50.0);
        assert_eq!(mirror_value(100.0, 0.0, 100.0, true), 0.0);
        assert_eq!(mirror_value(30.0, 10.0, 110.0, true), 90.0);
        // Involution: mirroring twice restores the value, both ways.
        let mirrored = mirror_value(30.0, 0.0, 100.0, true);
        assert_eq!(mirror_value(mirrored, 0.0, 100.0, true), 30.0);
    }
}

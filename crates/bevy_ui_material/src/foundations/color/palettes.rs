//! Scheme variants, tonal palettes, and temperature cache.

use std::sync::{Arc, Mutex, OnceLock};

use crate::foundations::hct::{HctColor, TonalPalette};
use crate::{f32_to_usize, i32_to_f32, isize_to_usize, usize_to_f32, usize_to_isize};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// A Material Design 3 scheme variant.
///
/// The variant decides how the seed color is spread across the primary,
/// secondary, tertiary, and neutral palettes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum SchemeVariant {
    /// Calm, brand-faithful palette with a complementary tertiary.
    #[default]
    TonalSpot,
    /// Nearly neutral palette with only a hint of the seed hue.
    Neutral,
    /// High-chroma palette derived from the seed hue.
    Vibrant,
    /// Playful palette with a strongly rotated primary hue.
    Expressive,
    /// Closest to the seed color, keeping its chroma where possible.
    Fidelity,
    /// Achromatic palette; every role is a gray.
    Monochrome,
    /// Source color as `primaryContainer` with an analogous tertiary.
    Content,
    /// Playful palette whose neutral roles carry no chroma.
    Rainbow,
    /// Playful palette that rotates the source hue by `-50` degrees.
    FruitSalad,
}

impl SchemeVariant {
    /// Every variant in stable declaration order.
    pub const ALL: [Self; 9] = [
        Self::TonalSpot,
        Self::Neutral,
        Self::Vibrant,
        Self::Expressive,
        Self::Fidelity,
        Self::Monochrome,
        Self::Content,
        Self::Rainbow,
        Self::FruitSalad,
    ];

    /// Builds the five tonal palettes for this variant from a seed color.
    pub(super) fn palettes(self, seed: &HctColor) -> Palettes {
        let hue = seed.hue;
        match self {
            Self::TonalSpot => Palettes {
                primary: TonalPalette::new(hue, 36.0),
                secondary: TonalPalette::new(hue, 16.0),
                tertiary: TonalPalette::new(hue + 60.0, 24.0),
                neutral: TonalPalette::new(hue, 6.0),
                neutral_variant: TonalPalette::new(hue, 8.0),
            },
            Self::Neutral => Palettes {
                primary: TonalPalette::new(hue, 12.0),
                secondary: TonalPalette::new(hue, 8.0),
                tertiary: TonalPalette::new(hue, 16.0),
                neutral: TonalPalette::new(hue, 2.0),
                neutral_variant: TonalPalette::new(hue, 2.0),
            },
            Self::Vibrant => Palettes {
                primary: TonalPalette::new(hue, 200.0),
                secondary: TonalPalette::new(
                    rotated_hue(hue, &VIBRANT_HUES, &VIBRANT_SECONDARY_ROTATIONS),
                    24.0,
                ),
                tertiary: TonalPalette::new(
                    rotated_hue(hue, &VIBRANT_HUES, &VIBRANT_TERTIARY_ROTATIONS),
                    32.0,
                ),
                neutral: TonalPalette::new(hue, 10.0),
                neutral_variant: TonalPalette::new(hue, 12.0),
            },
            Self::Expressive => Palettes {
                primary: TonalPalette::new(hue + 240.0, 40.0),
                secondary: TonalPalette::new(
                    rotated_hue(hue, &EXPRESSIVE_HUES, &EXPRESSIVE_SECONDARY_ROTATIONS),
                    24.0,
                ),
                tertiary: TonalPalette::new(
                    rotated_hue(hue, &EXPRESSIVE_HUES, &EXPRESSIVE_TERTIARY_ROTATIONS),
                    32.0,
                ),
                neutral: TonalPalette::new(hue + 15.0, 8.0),
                neutral_variant: TonalPalette::new(hue + 15.0, 12.0),
            },
            Self::Content => {
                let cache = TemperatureCache::new(*seed);
                let tertiary =
                    fix_if_disliked(cache.analogous(3, 6).last().copied().unwrap_or(*seed));
                content_palettes(*seed, tertiary)
            }
            Self::Fidelity => {
                let tertiary = fix_if_disliked(TemperatureCache::new(*seed).complement());
                content_palettes(*seed, tertiary)
            }
            Self::Rainbow => Palettes {
                primary: TonalPalette::new(hue, 48.0),
                secondary: TonalPalette::new(hue, 16.0),
                tertiary: TonalPalette::new(hue + 60.0, 24.0),
                neutral: TonalPalette::new(hue, 0.0),
                neutral_variant: TonalPalette::new(hue, 0.0),
            },
            Self::FruitSalad => Palettes {
                primary: TonalPalette::new(hue - 50.0, 48.0),
                secondary: TonalPalette::new(hue - 50.0, 36.0),
                tertiary: TonalPalette::new(hue, 36.0),
                neutral: TonalPalette::new(hue, 10.0),
                neutral_variant: TonalPalette::new(hue, 16.0),
            },
            Self::Monochrome => Palettes {
                primary: TonalPalette::new(hue, 0.0),
                secondary: TonalPalette::new(hue, 0.0),
                tertiary: TonalPalette::new(hue, 0.0),
                neutral: TonalPalette::new(hue, 0.0),
                neutral_variant: TonalPalette::new(hue, 0.0),
            },
        }
    }
}

/// Hue breakpoints for the rotated palettes of [`SchemeVariant::Vibrant`].
pub(super) const VIBRANT_HUES: [f32; 9] =
    [0.0, 41.0, 61.0, 101.0, 131.0, 181.0, 251.0, 301.0, 360.0];

/// Secondary hue rotations of [`SchemeVariant::Vibrant`] for [`VIBRANT_HUES`].
pub(super) const VIBRANT_SECONDARY_ROTATIONS: [f32; 9] =
    [18.0, 15.0, 10.0, 12.0, 15.0, 18.0, 15.0, 12.0, 12.0];

/// Tertiary hue rotations of [`SchemeVariant::Vibrant`] for [`VIBRANT_HUES`].
const VIBRANT_TERTIARY_ROTATIONS: [f32; 9] = [35.0, 30.0, 20.0, 25.0, 30.0, 35.0, 30.0, 25.0, 25.0];

/// Hue breakpoints for the rotated palettes of [`SchemeVariant::Expressive`].
const EXPRESSIVE_HUES: [f32; 9] = [0.0, 21.0, 51.0, 121.0, 151.0, 191.0, 271.0, 321.0, 360.0];

/// Secondary hue rotations of [`SchemeVariant::Expressive`] for [`EXPRESSIVE_HUES`].
const EXPRESSIVE_SECONDARY_ROTATIONS: [f32; 9] =
    [45.0, 95.0, 45.0, 20.0, 45.0, 90.0, 45.0, 45.0, 45.0];

/// Tertiary hue rotations of [`SchemeVariant::Expressive`] for [`EXPRESSIVE_HUES`].
const EXPRESSIVE_TERTIARY_ROTATIONS: [f32; 9] =
    [120.0, 120.0, 20.0, 45.0, 20.0, 15.0, 20.0, 120.0, 120.0];

/// Rotates `source_hue` by the rotation whose breakpoint interval contains it.
///
/// Mirrors `DynamicScheme.getRotatedHue` / upstream `getPiecewiseValue`
/// from `material_color_utilities` (used by Flutter's `SchemeVibrant` /
/// `SchemeExpressive`, `material/color_scheme.dart`).
///
/// Intervals are lower-inclusive — `[hues[index], hues[index + 1])` — so a
/// seed hue exactly on a breakpoint (0, 41, 61, …) takes that interval's
/// rotation instead of falling through unrotated. Hues outside every
/// interval (at or above the final breakpoint) fall through unrotated.
pub(super) fn rotated_hue(source_hue: f32, hues: &[f32], rotations: &[f32]) -> f32 {
    if rotations.len() == 1 {
        return (source_hue + rotations[0]).rem_euclid(360.0);
    }
    for index in 0..hues.len().saturating_sub(1) {
        if hues[index] <= source_hue && source_hue < hues[index + 1] {
            return (source_hue + rotations[index]).rem_euclid(360.0);
        }
    }
    source_hue
}

/// Builds the palettes shared by [`SchemeVariant::Content`] and
/// [`SchemeVariant::Fidelity`].
///
/// Both variants keep the source hue and chroma for the primary palette,
/// soften the secondary chroma, and use a `TemperatureCache`-derived tertiary.
fn content_palettes(seed: HctColor, tertiary: HctColor) -> Palettes {
    Palettes {
        primary: TonalPalette::new(seed.hue, seed.chroma),
        secondary: TonalPalette::new(seed.hue, (seed.chroma - 32.0).max(seed.chroma * 0.5)),
        tertiary: TonalPalette::new(tertiary.hue, tertiary.chroma),
        neutral: TonalPalette::new(seed.hue, seed.chroma / 8.0),
        neutral_variant: TonalPalette::new(seed.hue, seed.chroma / 8.0 + 4.0),
    }
}

/// Returns `true` when `angle` lies on the clockwise arc from `a` to `b`.
const fn is_between(angle: f32, a: f32, b: f32) -> bool {
    if a < b {
        a <= angle && angle <= b
    } else {
        a <= angle || angle <= b
    }
}

/// Resolves a hue/chroma/tone request to the in-gamut `HCT` color upstream
/// would store.
///
/// Upstream constructs these hues through `Hct.from`, which gamut-maps the
/// request before it is used as a palette source; the candidate solver does
/// the same, so this is the stored (gamut-mapped) triple, not the request.
pub(super) fn gamut_mapped_hct(hue: f32, chroma: f32, tone: f32) -> HctColor {
    // `to_color` already materialises the exact 8-bit `sRGB` bytes the
    // solver stores, and `HctColor::from_color` re-quantises through the
    // same 8-bit grid, so an extra manual quantisation round-trip would be
    // the identity.
    HctColor::from_color(HctColor::new(hue, chroma, tone).to_color())
}

/// Returns the warm/cool factor of `color` on Ou, Woodcock and Wright's scale.
///
/// Mirrors `TemperatureCache.rawTemperature`: negative values are cool,
/// positive values warm.
fn raw_temperature(color: HctColor) -> f32 {
    let [_, a, b] = color.lab();
    let hue = b.atan2(a).to_degrees().rem_euclid(360.0);
    let chroma = a.hypot(b);
    f32::mul_add(
        0.02 * chroma.powf(1.07),
        (hue - 50.0).rem_euclid(360.0).to_radians().cos(),
        -0.5,
    )
}

/// Lightens a disliked dark yellow-green to `T70`.
///
/// Mirrors upstream `fixIfDisliked`: a disliked color (rounded hue in
/// `90..=111`, rounded chroma above `16`, rounded tone below `65`) is
/// rebuilt through the gamut-mapping solver at `T70`, so the returned
/// hue/chroma/tone are the stored in-gamut triple at that tone; other
/// colors are returned unchanged.
pub(super) fn fix_if_disliked(hct: HctColor) -> HctColor {
    let hue = hct.hue.round();
    let chroma = hct.chroma.round();
    let tone = hct.tone.round();
    if (90.0..=111.0).contains(&hue) && chroma > 16.0 && tone < 65.0 {
        gamut_mapped_hct(hct.hue, hct.chroma, 70.0)
    } else {
        hct
    }
}

/// Returns the temperature stored at `index`, or the input's for index `361`.
fn temp_at(index: usize, temps_by_hue: &[f32], input_temp: f32) -> f32 {
    temps_by_hue.get(index).copied().unwrap_or(input_temp)
}

/// Maximum number of memoised [`TemperatureCache`] entries retained.
///
/// Scheme generation is normally driven by a single seed color, so a small
/// bound is ample. Entries are kept in most-recently-used order and the
/// least-recently-used entry is evicted past the bound.
///
/// An alternating pair of seeds therefore never pays a full rebuild the way
/// the previous clear-everything policy did.
const MAX_CACHED_TEMPERATURE_CACHES: usize = 16;

/// Exact identity of a [`TemperatureCache`] input, by component bit patterns.
///
/// Keying on the raw `f32` bits (rather than the values) makes `0.0` vs
/// `-0.0` and distinct-but-equal-looking floats behave exactly as their
/// inputs do downstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct TemperatureCacheKey {
    /// Bit pattern of the input hue.
    hue: u32,
    /// Bit pattern of the input chroma.
    chroma: u32,
    /// Bit pattern of the input tone.
    tone: u32,
}

impl TemperatureCacheKey {
    /// Builds the key for `input`.
    const fn from_input(input: HctColor) -> Self {
        Self {
            hue: input.hue.to_bits(),
            chroma: input.chroma.to_bits(),
            tone: input.tone.to_bits(),
        }
    }
}

/// Memoised [`TemperatureCache`] builds, keyed by [`TemperatureCacheKey`].
///
/// Building a cache gamut-maps 361 hues through the full `HCT` solver, which
/// dominates `Content`/`Fidelity` scheme generation, yet the result is a pure
/// function of the seed's exact `hue`/`chroma`/`tone`.
///
/// `TemperatureCache::new` is only called from [`SchemeVariant::palettes`],
/// deep inside `Md3ColorScheme::from_seed`, whose public signature has no
/// place to thread a cache through without breaking it (or adding new
/// public API).
///
/// The memo therefore lives here instead: a process-wide list behind a
/// [`Mutex`] that hands out [`Arc`] handles to the built cache (the previous
/// deep clone of the three ~361-entry vectors per hit is gone).
///
/// The list is kept in most-recently-used order (hits move their entry to
/// the back) and evicts the least-recently-used entry past
/// [`MAX_CACHED_TEMPERATURE_CACHES`] instead of clearing everything. A
/// poisoned lock simply skips memoisation and rebuilds, which keeps the
/// fallback semantics identical.
static TEMPERATURE_CACHES: OnceLock<Mutex<Vec<(TemperatureCacheKey, Arc<TemperatureCache>)>>> =
    OnceLock::new();

/// Returns the memoised cache for `key`, if one has been built, marking it
/// most-recently-used.
fn cached_temperature_cache(key: TemperatureCacheKey) -> Option<Arc<TemperatureCache>> {
    let caches = TEMPERATURE_CACHES.get_or_init(|| Mutex::new(Vec::new()));
    let mut guard = caches.lock().ok()?;
    let position = guard
        .iter()
        .position(|(cached_key, _)| *cached_key == key)?;
    let entry = guard.remove(position);
    let cache = Arc::clone(&entry.1);
    guard.push(entry);
    drop(guard);
    Some(cache)
}

/// Stores `cache` under `key`, evicting least-recently-used entries past
/// the memo bound.
fn store_temperature_cache(key: TemperatureCacheKey, cache: Arc<TemperatureCache>) {
    let caches = TEMPERATURE_CACHES.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut guard) = caches.lock() {
        if let Some(position) = guard.iter().position(|(cached_key, _)| *cached_key == key) {
            guard.remove(position);
        }
        guard.push((key, cache));
        while guard.len() > MAX_CACHED_TEMPERATURE_CACHES {
            guard.remove(0);
        }
    }
}

/// Lazily-built cache of `HCT` hues sorted by perceived colour temperature.
///
/// A direct port of `material_color_utilities`' `TemperatureCache`, used by
/// the `Content` and `Fidelity` scheme variants to pick an analogous or
/// complementary tertiary palette.
#[derive(Clone)]
struct TemperatureCache {
    /// Source color.
    input: HctColor,
    /// Gamut-mapped hues `0..=360` sharing the input's chroma and tone.
    hcts_by_hue: Vec<HctColor>,
    /// Raw temperatures of [`Self::hcts_by_hue`].
    temps_by_hue: Vec<f32>,
    /// Raw temperature of [`Self::input`].
    input_temp: f32,
    /// Indices into the hue list (plus `361` for the input), coldest first.
    by_temp: Vec<usize>,
}

impl TemperatureCache {
    /// Builds the cache for `input`, reusing a memoised build for the same
    /// exact input when one is available.
    fn new(input: HctColor) -> Arc<Self> {
        let key = TemperatureCacheKey::from_input(input);
        if let Some(cached) = cached_temperature_cache(key) {
            return cached;
        }
        let built = Arc::new(Self::build(input));
        store_temperature_cache(key, Arc::clone(&built));
        built
    }

    /// Builds the cache for `input` from scratch.
    fn build(input: HctColor) -> Self {
        let hcts_by_hue = (0..=360)
            .map(|hue| gamut_mapped_hct(i32_to_f32(hue), input.chroma, input.tone))
            .collect::<Vec<_>>();
        let temps_by_hue = hcts_by_hue
            .iter()
            .map(|hct| raw_temperature(*hct))
            .collect::<Vec<_>>();
        let input_temp = raw_temperature(input);
        let mut by_temp = (0..=361).collect::<Vec<_>>();
        by_temp.sort_by(|first, second| {
            temp_at(*first, &temps_by_hue, input_temp).total_cmp(&temp_at(
                *second,
                &temps_by_hue,
                input_temp,
            ))
        });
        Self {
            input,
            hcts_by_hue,
            temps_by_hue,
            input_temp,
            by_temp,
        }
    }

    /// Returns the raw temperature at `index` (`361` is the input).
    fn temp(&self, index: usize) -> f32 {
        temp_at(index, &self.temps_by_hue, self.input_temp)
    }

    /// Returns the index of the coldest entry.
    fn coldest_index(&self) -> usize {
        self.by_temp.first().copied().unwrap_or(0)
    }

    /// Returns the index of the warmest entry.
    fn warmest_index(&self) -> usize {
        self.by_temp.last().copied().unwrap_or(0)
    }

    /// Returns the temperature of `index` relative to the coldest and warmest.
    fn relative_temperature(&self, index: usize) -> f32 {
        self.relative_temp(self.temp(index))
    }

    /// Returns the relative temperature of the input color.
    fn input_relative_temperature(&self) -> f32 {
        self.relative_temp(self.input_temp)
    }

    /// Normalises `temp` onto the coldest..warmest range (`0.5` when flat).
    fn relative_temp(&self, temp: f32) -> f32 {
        let coldest = self.temp(self.coldest_index());
        let range = self.temp(self.warmest_index()) - coldest;
        if range == 0.0 {
            0.5
        } else {
            (temp - coldest) / range
        }
    }

    /// Returns `count` colors with equidistant temperature, input included.
    ///
    /// Mirrors `TemperatureCache.analogous`, including the hue walk that
    /// accumulates temperature deltas until each division is covered.
    fn analogous(&self, count: usize, divisions: usize) -> Vec<HctColor> {
        if count == 0 || divisions == 0 {
            return vec![self.input];
        }
        let start_hue = f32_to_usize(self.input.hue.round());
        let start_hct = self.hcts_by_hue[start_hue];
        let mut last_temp = self.relative_temperature(start_hue);
        let mut all_colors = vec![start_hct];

        let mut absolute_total_temp_delta = 0.0;
        for step in 0..360 {
            let hue = (start_hue + step) % 360;
            let temp = self.relative_temperature(hue);
            absolute_total_temp_delta += (temp - last_temp).abs();
            last_temp = temp;
        }

        let temp_step = absolute_total_temp_delta / usize_to_f32(divisions);
        let mut total_temp_delta = 0.0;
        last_temp = self.relative_temperature(start_hue);
        let mut hue_addend = 1;
        while all_colors.len() < divisions {
            let hue = (start_hue + hue_addend) % 360;
            let hct = self.hcts_by_hue[hue];
            let temp = self.relative_temperature(hue);
            total_temp_delta += (temp - last_temp).abs();

            let mut desired_total_temp_delta = usize_to_f32(all_colors.len()) * temp_step;
            let mut index_satisfied = total_temp_delta >= desired_total_temp_delta;
            let mut index_addend = 1;
            while index_satisfied && all_colors.len() < divisions {
                all_colors.push(hct);
                desired_total_temp_delta =
                    usize_to_f32(all_colors.len() + index_addend) * temp_step;
                index_satisfied = total_temp_delta >= desired_total_temp_delta;
                index_addend += 1;
            }
            last_temp = temp;
            hue_addend += 1;
            if hue_addend > 360 {
                while all_colors.len() < divisions {
                    all_colors.push(hct);
                }
                break;
            }
        }

        let mut answers = vec![self.input];
        let increase_hue_count = (count - 1) / 2;
        for step in 1..=increase_hue_count {
            let mut index = usize_to_isize(all_colors.len()) - usize_to_isize(step);
            while index < 0 {
                index += usize_to_isize(all_colors.len());
            }
            answers.insert(0, all_colors[isize_to_usize(index) % all_colors.len()]);
        }
        let decrease_hue_count = count - increase_hue_count - 1;
        for step in 1..=decrease_hue_count {
            answers.push(all_colors[step % all_colors.len()]);
        }
        answers
    }

    /// Returns the color across the color wheel from the input.
    ///
    /// Mirrors `TemperatureCache.complement`: the hue with the inverse relative
    /// temperature is selected from the arc between the coldest and warmest
    /// hues.
    fn complement(&self) -> HctColor {
        let coldest_index = self.coldest_index();
        let warmest_index = self.warmest_index();
        let coldest_hue = self
            .hcts_by_hue
            .get(coldest_index)
            .copied()
            .unwrap_or(self.input)
            .hue;
        let coldest_temp = self.temp(coldest_index);
        let warmest_hue = self
            .hcts_by_hue
            .get(warmest_index)
            .copied()
            .unwrap_or(self.input)
            .hue;
        let warmest_temp = self.temp(warmest_index);
        let range = warmest_temp - coldest_temp;
        let start_hue_is_coldest_to_warmest = is_between(self.input.hue, coldest_hue, warmest_hue);
        let start_hue = if start_hue_is_coldest_to_warmest {
            warmest_hue
        } else {
            coldest_hue
        };
        let end_hue = if start_hue_is_coldest_to_warmest {
            coldest_hue
        } else {
            warmest_hue
        };
        let mut smallest_error = 1000.0;
        let mut answer = self.hcts_by_hue[f32_to_usize(self.input.hue.round())];
        if range <= 0.0 {
            return answer;
        }
        let complement_relative_temp = 1.0 - self.input_relative_temperature();
        for hue_addend in 0..=360usize {
            let hue = (start_hue + usize_to_f32(hue_addend)).rem_euclid(360.0);
            let index = f32_to_usize(hue.round());
            let relative_temp = (self.temps_by_hue[index] - coldest_temp) / range;
            let error = (complement_relative_temp - relative_temp).abs();
            if is_between(hue, start_hue, end_hue) && error < smallest_error {
                smallest_error = error;
                answer = self.hcts_by_hue[index];
            }
        }
        answer
    }
}

/// The five tonal palettes a scheme is built from.
pub(super) struct Palettes {
    /// Primary accent palette.
    pub(super) primary: TonalPalette,
    /// Secondary accent palette.
    pub(super) secondary: TonalPalette,
    /// Tertiary accent palette.
    pub(super) tertiary: TonalPalette,
    /// Neutral surface palette.
    pub(super) neutral: TonalPalette,
    /// Slightly tinted palette for variants and outlines.
    pub(super) neutral_variant: TonalPalette,
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::color::Color;

    #[test]
    fn rotated_hue_applies_the_interval_rotation_at_exact_breakpoints() {
        // Upstream `getPiecewiseValue` uses lower-inclusive intervals
        // (`lower <= hue < upper`): a seed exactly on a Vibrant or
        // Expressive breakpoint rotates by that interval's amount
        // instead of falling through unrotated (F14).
        let tables: [(&[f32], &[f32]); 4] = [
            (&VIBRANT_HUES, &VIBRANT_SECONDARY_ROTATIONS),
            (&VIBRANT_HUES, &VIBRANT_TERTIARY_ROTATIONS),
            (&EXPRESSIVE_HUES, &EXPRESSIVE_SECONDARY_ROTATIONS),
            (&EXPRESSIVE_HUES, &EXPRESSIVE_TERTIARY_ROTATIONS),
        ];
        for (hues, rotations) in tables {
            for index in 0..hues.len() - 1 {
                let hue = hues[index];
                assert_eq!(
                    rotated_hue(hue, hues, rotations),
                    (hue + rotations[index]).rem_euclid(360.0),
                    "breakpoint {hue} must take rotation {}",
                    rotations[index]
                );
            }
            // Just below a breakpoint the previous interval still owns
            // the hue, and the final breakpoint itself (360) owns no
            // interval, so it falls through unrotated.
            let interior = hues[1] - 1.0;
            assert_eq!(
                rotated_hue(interior, hues, rotations),
                (interior + rotations[0]).rem_euclid(360.0)
            );
            assert_eq!(rotated_hue(360.0, hues, rotations), 360.0);
        }
    }

    #[test]
    fn temperature_cache_is_memoised_by_exact_input() {
        let input = HctColor::from_color(Color::srgb_u8(0x38, 0x8E, 0x3C));
        let key = TemperatureCacheKey::from_input(input);

        let first = TemperatureCache::new(input);
        // The build is stored under the exact input key...
        assert!(cached_temperature_cache(key).is_some());

        // ...and a repeated request is served from the memo with identical
        // selections, so scheme generation stays bit-for-bit stable.
        let second = TemperatureCache::new(input);
        assert_eq!(first.analogous(3, 6), second.analogous(3, 6));
        assert_eq!(first.complement(), second.complement());
        assert_eq!(
            first.relative_temperature(0),
            second.relative_temperature(0)
        );

        // A different exact input (here: tone one step up) misses the memo
        // entry for `input` and builds its own.
        let other = HctColor::new(input.hue, input.chroma, input.tone + 1.0);
        let other_key = TemperatureCacheKey::from_input(other);
        assert_ne!(other_key, key);
        let _ = TemperatureCache::new(other);
        assert!(cached_temperature_cache(other_key).is_some());
    }
}

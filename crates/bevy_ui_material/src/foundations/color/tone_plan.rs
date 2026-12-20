//! Dynamic tone plan resolution.
//!
//! Implements the upstream `Spec2021` tone logic (the tables in
//! `material-colors`' `ColorSpec2021`, itself a port of
//! `material_color_utilities`) inside the repository's single scheme path:
//! nominal tones per role family, `ContrastCurve` requirements against
//! `highestSurface` (dark: `surfaceBright`, light: `surfaceDim`), the
//! `ToneDeltaPair` constraints between container and fill roles, and the
//! two-background solver for the fixed roles. The candidate
//! `DynamicScheme` is *not* adopted; only its `Spec2021` nominal-tone
//! tables and fidelity helpers are mirrored here.
//!
//! Three families diverge from the shared accent geometry and are handled
//! per family:
//!
//! * `Monochrome` overrides the nominal tones of primary, secondary,
//!   tertiary, and every fixed family (including their on-roles).
//! * `Content`/`Fidelity` (upstream `isFidelity`) take the primary
//!   container tone from the seed tone, walk the secondary container tone
//!   to the tone that best supports the secondary palette's chroma
//!   (`_findDesiredChromaByTone`), and take the tertiary container tone
//!   from the tertiary palette at the seed tone after `fixIfDisliked`;
//!   their on-container nominals are `foregroundTone(rawContainer, 4.5)`.
//!   Error keeps the standard tones in these variants.
//! * Every other variant shares the standard nominal geometry across the
//!   accent families.

use super::contrast::{
    ACCENT_CONTAINER_CONTRAST, ACCENT_MAIN_CONTRAST, FIXED_CONTRAST, INVERSE_ON_SURFACE_CONTRAST,
    INVERSE_PRIMARY_CONTRAST, ON_ACCENT_CONTRAST, ON_CONTAINER_CONTRAST, ON_SURFACE_CONTRAST,
    ON_SURFACE_VARIANT_CONTRAST, OUTLINE_CONTRAST, OUTLINE_VARIANT_CONTRAST,
    SURFACE_BRIGHT_DARK_CONTRAST, SURFACE_CONTAINER_DARK_CONTRAST,
    SURFACE_CONTAINER_HIGH_DARK_CONTRAST, SURFACE_CONTAINER_HIGH_LIGHT_CONTRAST,
    SURFACE_CONTAINER_HIGHEST_DARK_CONTRAST, SURFACE_CONTAINER_HIGHEST_LIGHT_CONTRAST,
    SURFACE_CONTAINER_LIGHT_CONTRAST, SURFACE_CONTAINER_LOW_DARK_CONTRAST,
    SURFACE_CONTAINER_LOW_LIGHT_CONTRAST, SURFACE_CONTAINER_LOWEST_DARK_CONTRAST,
    SURFACE_DIM_LIGHT_CONTRAST, foreground_tone, resolve_tone_against, resolve_tone_against_two,
    resolve_tone_pair,
};
use super::palettes::{Palettes, SchemeVariant, fix_if_disliked, gamut_mapped_hct};
use super::roles::sanitize_contrast_value;
use crate::foundations::hct::TonalPalette;

/// Resolved tones for one accent family (fill, on-fill, container, on-container).
#[derive(Debug, Clone, Copy)]
pub(super) struct AccentTones {
    /// Accent fill tone.
    pub(super) main: f32,
    /// Foreground tone on accent fills.
    pub(super) on: f32,
    /// Accent container fill tone.
    pub(super) container: f32,
    /// Foreground tone on accent containers.
    pub(super) on_container: f32,
}

/// Resolved tones for one fixed accent family.
#[derive(Debug, Clone, Copy)]
pub(super) struct FixedTones {
    /// Fixed accent fill tone.
    pub(super) fixed: f32,
    /// Dimmed fixed accent fill tone.
    pub(super) fixed_dim: f32,
    /// Foreground tone on fixed accents.
    pub(super) on_fixed: f32,
    /// Lower-emphasis foreground tone on fixed accents.
    pub(super) on_fixed_variant: f32,
}

/// Resolved tones for one appearance, contrast level, and variant.
pub(super) struct TonePlan {
    /// Primary accent family tones.
    pub(super) primary_accent: AccentTones,
    /// Secondary accent family tones.
    pub(super) secondary_accent: AccentTones,
    /// Tertiary accent family tones.
    pub(super) tertiary_accent: AccentTones,
    /// Error accent family tones.
    pub(super) error_accent: AccentTones,
    /// Primary fixed family tones.
    pub(super) primary_fixed_tones: FixedTones,
    /// Secondary fixed family tones.
    pub(super) secondary_fixed_tones: FixedTones,
    /// Tertiary fixed family tones.
    pub(super) tertiary_fixed_tones: FixedTones,
    /// Base surface tone.
    pub(super) surface: f32,
    /// High-emphasis foreground tone on surfaces.
    pub(super) on_surface: f32,
    /// Muted foreground tone on surfaces.
    pub(super) on_surface_variant: f32,
    /// Five surface container tiers from `Lowest` to `Highest`.
    pub(super) containers: [f32; 5],
    /// Outline tone.
    pub(super) outline: f32,
    /// Decorative outline variant tone.
    pub(super) outline_variant: f32,
    /// Dimmed surface tone.
    pub(super) surface_dim: f32,
    /// Brightened surface tone.
    pub(super) surface_bright: f32,
    /// Inverted surface tone.
    pub(super) inverse_surface: f32,
    /// Foreground tone on inverted surfaces.
    pub(super) inverse_on_surface: f32,
    /// Accent tone on inverted surfaces.
    pub(super) inverse_primary: f32,
}

/// Variant facts the per-family nominal tables branch on.
struct VariantContext {
    /// Whether the scheme is dark.
    is_dark: bool,
    /// Whether the variant is `Monochrome`.
    is_monochrome: bool,
    /// Whether the variant is `Content` or `Fidelity` (upstream `isFidelity`).
    is_fidelity: bool,
    /// Tone of the seed color.
    seed_tone: f32,
    /// Secondary palette, consulted only by the fidelity secondary walk.
    secondary_palette: Option<TonalPalette>,
    /// Tertiary palette, consulted only by the fidelity tertiary container.
    tertiary_palette: Option<TonalPalette>,
}

impl TonePlan {
    /// Resolves the tone plan for `variant` following upstream `Spec2021`.
    ///
    /// `seed_tone` is the seed color's tone and `palettes` are the scheme's
    /// tonal palettes; both are consulted only by the `Content`/`Fidelity`
    /// container nominals. `Monochrome` overrides are applied per family,
    /// including the fixed families. Every other variant keeps the shared
    /// standard accent geometry, so its output is unchanged.
    #[must_use]
    pub(super) fn for_variant(
        is_dark: bool,
        contrast: f32,
        variant: SchemeVariant,
        seed_tone: f32,
        palettes: &Palettes,
    ) -> Self {
        let contrast = sanitize_contrast_value(contrast);
        let (surface, surface_dim, surface_bright, containers) =
            Self::surface_tones(is_dark, contrast);
        let highest_surface = if is_dark { surface_bright } else { surface_dim };
        let expansion_direction = if is_dark { 1.0 } else { -1.0 };
        let context = VariantContext {
            is_dark,
            is_monochrome: matches!(variant, SchemeVariant::Monochrome),
            is_fidelity: matches!(variant, SchemeVariant::Content | SchemeVariant::Fidelity),
            seed_tone,
            secondary_palette: Some(palettes.secondary),
            tertiary_palette: Some(palettes.tertiary),
        };

        let primary_accent =
            primary_accent(&context, highest_surface, expansion_direction, contrast);
        let secondary_accent =
            secondary_accent(&context, highest_surface, expansion_direction, contrast);
        let tertiary_accent =
            tertiary_accent(&context, highest_surface, expansion_direction, contrast);
        let error_accent = error_accent(&context, highest_surface, expansion_direction, contrast);
        let primary_fixed_tones =
            primary_fixed(&context, highest_surface, expansion_direction, contrast);
        let secondary_fixed_tones =
            secondary_fixed(&context, highest_surface, expansion_direction, contrast);
        let tertiary_fixed_tones =
            tertiary_fixed(&context, highest_surface, expansion_direction, contrast);
        let (inverse_surface, inverse_on_surface, inverse_primary) =
            Self::inverse_tones(contrast, is_dark);
        let (on_surface, on_surface_variant, outline, outline_variant) =
            Self::neutral_foreground_tones(highest_surface, contrast, is_dark);

        Self {
            primary_accent,
            secondary_accent,
            tertiary_accent,
            error_accent,
            primary_fixed_tones,
            secondary_fixed_tones,
            tertiary_fixed_tones,
            surface,
            on_surface,
            on_surface_variant,
            containers,
            outline,
            outline_variant,
            surface_dim,
            surface_bright,
            inverse_surface,
            inverse_on_surface,
            inverse_primary,
        }
    }

    /// Resolves the neutral surface ladder, including `SurfaceDim`/`Bright`.
    fn surface_tones(is_dark: bool, contrast: f32) -> (f32, f32, f32, [f32; 5]) {
        let surface = if is_dark { 6.0 } else { 98.0 };
        let surface_dim = if is_dark {
            6.0
        } else {
            SURFACE_DIM_LIGHT_CONTRAST.at_value(contrast)
        };
        let surface_bright = if is_dark {
            SURFACE_BRIGHT_DARK_CONTRAST.at_value(contrast)
        } else {
            98.0
        };
        let containers = if is_dark {
            [
                SURFACE_CONTAINER_LOWEST_DARK_CONTRAST.at_value(contrast),
                SURFACE_CONTAINER_LOW_DARK_CONTRAST.at_value(contrast),
                SURFACE_CONTAINER_DARK_CONTRAST.at_value(contrast),
                SURFACE_CONTAINER_HIGH_DARK_CONTRAST.at_value(contrast),
                SURFACE_CONTAINER_HIGHEST_DARK_CONTRAST.at_value(contrast),
            ]
        } else {
            [
                100.0,
                SURFACE_CONTAINER_LOW_LIGHT_CONTRAST.at_value(contrast),
                SURFACE_CONTAINER_LIGHT_CONTRAST.at_value(contrast),
                SURFACE_CONTAINER_HIGH_LIGHT_CONTRAST.at_value(contrast),
                SURFACE_CONTAINER_HIGHEST_LIGHT_CONTRAST.at_value(contrast),
            ]
        };
        (surface, surface_dim, surface_bright, containers)
    }

    /// Resolves the inverse surface family.
    fn inverse_tones(contrast: f32, is_dark: bool) -> (f32, f32, f32) {
        let inverse_surface = if is_dark { 90.0 } else { 20.0 };
        let inverse_on_surface = resolve_tone_against(
            inverse_surface,
            if is_dark { 20.0 } else { 95.0 },
            INVERSE_ON_SURFACE_CONTRAST,
            contrast,
            false,
        );
        let inverse_primary = resolve_tone_against(
            inverse_surface,
            if is_dark { 40.0 } else { 80.0 },
            INVERSE_PRIMARY_CONTRAST,
            contrast,
            false,
        );
        (inverse_surface, inverse_on_surface, inverse_primary)
    }

    /// Resolves `OnSurface`, `OnSurfaceVariant`, `Outline`, and `OutlineVariant`.
    fn neutral_foreground_tones(
        highest_surface: f32,
        contrast: f32,
        is_dark: bool,
    ) -> (f32, f32, f32, f32) {
        let on_surface = resolve_tone_against(
            highest_surface,
            if is_dark { 90.0 } else { 10.0 },
            ON_SURFACE_CONTRAST,
            contrast,
            false,
        );
        let on_surface_variant = resolve_tone_against(
            highest_surface,
            if is_dark { 80.0 } else { 30.0 },
            ON_SURFACE_VARIANT_CONTRAST,
            contrast,
            false,
        );
        let outline = resolve_tone_against(
            highest_surface,
            if is_dark { 60.0 } else { 50.0 },
            OUTLINE_CONTRAST,
            contrast,
            false,
        );
        let outline_variant = resolve_tone_against(
            highest_surface,
            if is_dark { 30.0 } else { 80.0 },
            OUTLINE_VARIANT_CONTRAST,
            contrast,
            false,
        );
        (on_surface, on_surface_variant, outline, outline_variant)
    }
}

/// Resolves one accent family from its nominal tones.
///
/// The container is the nearer role and the fill the farther one with a
/// delta of `10`, mirroring upstream's container `ToneDeltaPair` at
/// `Spec2021`; the on-roles are then resolved against the resolved fill
/// and container tones.
#[allow(
    clippy::too_many_arguments,
    reason = "the four nominal tones mirror the upstream Spec2021 accent family table row; grouping them would obscure that mapping"
)]
fn accent_tones(
    highest_surface: f32,
    expansion_direction: f32,
    contrast: f32,
    main_nominal: f32,
    container_nominal: f32,
    on_nominal: f32,
    on_container_nominal: f32,
) -> AccentTones {
    let (container, main) = resolve_tone_pair(
        highest_surface,
        container_nominal,
        ACCENT_CONTAINER_CONTRAST,
        main_nominal,
        ACCENT_MAIN_CONTRAST,
        10.0,
        expansion_direction,
        false,
        contrast,
    );
    let on = resolve_tone_against(main, on_nominal, ON_ACCENT_CONTRAST, contrast, false);
    let on_container = resolve_tone_against(
        container,
        on_container_nominal,
        ON_CONTAINER_CONTRAST,
        contrast,
        false,
    );
    AccentTones {
        main,
        on,
        container,
        on_container,
    }
}

/// Resolves one fixed family from its nominal tones.
///
/// Fixed roles use a `lighter` polarity, which makes the fixed fill the
/// nearer role in light appearance and the dimmed fill the nearer role in
/// dark appearance.
#[allow(
    clippy::too_many_arguments,
    reason = "the four nominal tones mirror the upstream Spec2021 fixed family table row; grouping them would obscure that mapping"
)]
fn fixed_tones(
    highest_surface: f32,
    expansion_direction: f32,
    contrast: f32,
    is_dark: bool,
    fixed_nominal: f32,
    fixed_dim_nominal: f32,
    on_fixed_nominal: f32,
    on_fixed_variant_nominal: f32,
) -> FixedTones {
    let (fixed, fixed_dim) = if is_dark {
        let (nearer, farther) = resolve_tone_pair(
            highest_surface,
            fixed_dim_nominal,
            FIXED_CONTRAST,
            fixed_nominal,
            FIXED_CONTRAST,
            10.0,
            expansion_direction,
            true,
            contrast,
        );
        (farther, nearer)
    } else {
        resolve_tone_pair(
            highest_surface,
            fixed_nominal,
            FIXED_CONTRAST,
            fixed_dim_nominal,
            FIXED_CONTRAST,
            10.0,
            expansion_direction,
            true,
            contrast,
        )
    };
    let on_fixed = resolve_tone_against_two(
        fixed_dim,
        fixed,
        on_fixed_nominal,
        ON_ACCENT_CONTRAST,
        contrast,
    );
    let on_fixed_variant = resolve_tone_against_two(
        fixed_dim,
        fixed,
        on_fixed_variant_nominal,
        ON_CONTAINER_CONTRAST,
        contrast,
    );
    FixedTones {
        fixed,
        fixed_dim,
        on_fixed,
        on_fixed_variant,
    }
}

/// Primary nominals: fidelity containers take the seed tone, monochrome
/// inverts the fill/container/on tones.
fn primary_accent(
    context: &VariantContext,
    highest_surface: f32,
    expansion_direction: f32,
    contrast: f32,
) -> AccentTones {
    let is_dark = context.is_dark;
    let main_nominal = match (context.is_monochrome, is_dark) {
        (true, true) => 100.0,
        (true, false) => 0.0,
        (false, true) => 80.0,
        (false, false) => 40.0,
    };
    let container_nominal = if context.is_fidelity {
        context.seed_tone
    } else if context.is_monochrome {
        if is_dark { 85.0 } else { 25.0 }
    } else if is_dark {
        30.0
    } else {
        90.0
    };
    let on_nominal = match (context.is_monochrome, is_dark) {
        (true, true) => 10.0,
        (true, false) => 90.0,
        (false, true) => 20.0,
        (false, false) => 100.0,
    };
    let on_container_nominal = if context.is_fidelity {
        foreground_tone(container_nominal, 4.5)
    } else if context.is_monochrome {
        if is_dark { 0.0 } else { 100.0 }
    } else if is_dark {
        90.0
    } else {
        30.0
    };
    accent_tones(
        highest_surface,
        expansion_direction,
        contrast,
        main_nominal,
        container_nominal,
        on_nominal,
        on_container_nominal,
    )
}

/// Secondary nominals: fidelity containers walk to the best-chroma tone,
/// monochrome shifts the light container and both on-tones in dark.
fn secondary_accent(
    context: &VariantContext,
    highest_surface: f32,
    expansion_direction: f32,
    contrast: f32,
) -> AccentTones {
    let is_dark = context.is_dark;
    let main_nominal = if is_dark { 80.0 } else { 40.0 };
    let initial_container = if is_dark { 30.0 } else { 90.0 };
    let container_nominal = if context.is_monochrome {
        if is_dark { 30.0 } else { 85.0 }
    } else if !context.is_fidelity {
        initial_container
    } else {
        context
            .secondary_palette
            .map_or(initial_container, |palette| {
                find_desired_chroma_by_tone(
                    palette.hue,
                    palette.chroma,
                    initial_container,
                    !is_dark,
                )
            })
    };
    let on_nominal = match (context.is_monochrome, is_dark) {
        (true, true) => 10.0,
        (false, true) => 20.0,
        (_, false) => 100.0,
    };
    let on_container_nominal = if context.is_monochrome {
        if is_dark { 90.0 } else { 10.0 }
    } else if !context.is_fidelity {
        if is_dark { 90.0 } else { 30.0 }
    } else {
        foreground_tone(container_nominal, 4.5)
    };
    accent_tones(
        highest_surface,
        expansion_direction,
        contrast,
        main_nominal,
        container_nominal,
        on_nominal,
        on_container_nominal,
    )
}

/// Tertiary nominals: fidelity containers take the tertiary palette's
/// tone at the seed tone (after `fixIfDisliked`), monochrome fills at
/// `T90`/`T25` with containers at `T60`/`T49`.
fn tertiary_accent(
    context: &VariantContext,
    highest_surface: f32,
    expansion_direction: f32,
    contrast: f32,
) -> AccentTones {
    let is_dark = context.is_dark;
    let main_nominal = match (context.is_monochrome, is_dark) {
        (true, true) => 90.0,
        (true, false) => 25.0,
        (false, true) => 80.0,
        (false, false) => 40.0,
    };
    let initial_container = if is_dark { 30.0 } else { 90.0 };
    let container_nominal = if context.is_monochrome {
        if is_dark { 60.0 } else { 49.0 }
    } else if !context.is_fidelity {
        initial_container
    } else {
        context
            .tertiary_palette
            .map_or(initial_container, |palette| {
                fix_if_disliked(gamut_mapped_hct(
                    palette.hue,
                    palette.chroma,
                    context.seed_tone,
                ))
                .tone
            })
    };
    let on_nominal = match (context.is_monochrome, is_dark) {
        (true, true) => 10.0,
        (true, false) => 90.0,
        (false, true) => 20.0,
        (false, false) => 100.0,
    };
    let on_container_nominal = if context.is_monochrome {
        if is_dark { 0.0 } else { 100.0 }
    } else if !context.is_fidelity {
        if is_dark { 90.0 } else { 30.0 }
    } else {
        foreground_tone(container_nominal, 4.5)
    };
    accent_tones(
        highest_surface,
        expansion_direction,
        contrast,
        main_nominal,
        container_nominal,
        on_nominal,
        on_container_nominal,
    )
}

/// Error nominals: standard in every variant, except the monochrome
/// light on-container tone.
fn error_accent(
    context: &VariantContext,
    highest_surface: f32,
    expansion_direction: f32,
    contrast: f32,
) -> AccentTones {
    let is_dark = context.is_dark;
    let on_container_nominal = match (context.is_monochrome, is_dark) {
        (_, true) => 90.0,
        (true, false) => 10.0,
        (false, false) => 30.0,
    };
    accent_tones(
        highest_surface,
        expansion_direction,
        contrast,
        if is_dark { 80.0 } else { 40.0 },
        if is_dark { 30.0 } else { 90.0 },
        if is_dark { 20.0 } else { 100.0 },
        on_container_nominal,
    )
}

/// Primary fixed nominals; monochrome sits at `T40`/`T30`.
fn primary_fixed(
    context: &VariantContext,
    highest_surface: f32,
    expansion_direction: f32,
    contrast: f32,
) -> FixedTones {
    let monochrome = context.is_monochrome;
    fixed_tones(
        highest_surface,
        expansion_direction,
        contrast,
        context.is_dark,
        if monochrome { 40.0 } else { 90.0 },
        if monochrome { 30.0 } else { 80.0 },
        if monochrome { 100.0 } else { 10.0 },
        if monochrome { 90.0 } else { 30.0 },
    )
}

/// Secondary fixed nominals; monochrome sits at `T80`/`T70` and its
/// on-variant at `T25`.
fn secondary_fixed(
    context: &VariantContext,
    highest_surface: f32,
    expansion_direction: f32,
    contrast: f32,
) -> FixedTones {
    let monochrome = context.is_monochrome;
    fixed_tones(
        highest_surface,
        expansion_direction,
        contrast,
        context.is_dark,
        if monochrome { 80.0 } else { 90.0 },
        if monochrome { 70.0 } else { 80.0 },
        10.0,
        if monochrome { 25.0 } else { 30.0 },
    )
}

/// Tertiary fixed nominals; monochrome mirrors the primary fixed tones.
fn tertiary_fixed(
    context: &VariantContext,
    highest_surface: f32,
    expansion_direction: f32,
    contrast: f32,
) -> FixedTones {
    let monochrome = context.is_monochrome;
    fixed_tones(
        highest_surface,
        expansion_direction,
        contrast,
        context.is_dark,
        if monochrome { 40.0 } else { 90.0 },
        if monochrome { 30.0 } else { 80.0 },
        if monochrome { 100.0 } else { 10.0 },
        if monochrome { 90.0 } else { 30.0 },
    )
}

/// Walks from `tone` towards the chroma peak for the closest gamut-mapped
/// chroma to `chroma`, mirroring upstream `findDesiredChromaByTone`.
///
/// `by_decreasing_tone` walks down from light tones and up from dark
/// ones. The walk stops at the peak, within `0.4` of the requested
/// chroma, or at the edge of the tone range; the out-of-range stop only
/// guards termination and is unreachable for the `T90`/`T30` starting
/// tones upstream uses, whose peaks lie inside the range.
fn find_desired_chroma_by_tone(hue: f32, chroma: f32, tone: f32, by_decreasing_tone: bool) -> f32 {
    let mut answer = tone;
    let mut closest = gamut_mapped_hct(hue, chroma, tone);
    if closest.chroma < chroma {
        let mut chroma_peak = closest.chroma;
        loop {
            if closest.chroma >= chroma {
                break;
            }
            answer += if by_decreasing_tone { -1.0 } else { 1.0 };
            if !(0.0..=100.0).contains(&answer) {
                answer = answer.clamp(0.0, 100.0);
                break;
            }
            let potential = gamut_mapped_hct(hue, chroma, answer);
            if chroma_peak > potential.chroma {
                break;
            }
            if (potential.chroma - chroma).abs() < 0.4 {
                break;
            }
            let potential_delta = (potential.chroma - chroma).abs();
            let current_delta = (closest.chroma - chroma).abs();
            if potential_delta < current_delta {
                closest = potential;
            }
            chroma_peak = chroma_peak.max(potential.chroma);
        }
    }
    answer
}

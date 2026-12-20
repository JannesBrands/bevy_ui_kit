//! Backdrop-filter specification for UI surfaces (Flutter
//! `BackdropFilter`).
//!
//! Flutter paints a backdrop filter by sampling everything drawn
//! *behind* the surface, applying an optional blur and/or colour
//! matrix, and compositing the result under the surface's own
//! (usually translucent) fill, clipped to the surface bounds
//! (`ClipRect` for bars, a rounded clip for popups/dialogs).
//!
//! `bevy_ui` 0.20 has no equivalent pass: `bevy_ui_render` draws UI
//! nodes back-to-front from extracted quads and exposes no scene
//! texture to `UiMaterial` shaders, so a `UiMaterial` fragment can
//! only tint its own quad — there is no backdrop to sample. (The
//! only blur in the renderer is the analytic box-shadow falloff,
//! which is not a backdrop filter.)
//!
//! This module therefore defines the *specification* such a pass
//! consumes: [`UiBackdropFilter`] carries the exact parameters
//! Flutter would paint with (blur sigma, colour matrix, enabled
//! flag) and design systems stamp it on the surface entity at spawn
//! (see `bevy_ui_cupertino`'s popup/dialog/action-sheet/navigation-bar
//! surfaces). A host with a real backdrop pass — a custom render
//! graph node sampling the captured frame, or a future `bevy_ui`
//! backdrop feature — reads the component and paints it; hosts
//! without one keep the translucent fill as the documented
//! fallback. The spec is deliberately *not* faked with CPU-side
//! blurred stand-ins: nothing here alters what stock `bevy_ui`
//! paints, so an unconsumed spec is visually inert rather than a
//! fake frosted-glass effect.

use bevy::ecs::component::Component;

/// Identity 4x5 colour matrix (no colour filtering).
pub const IDENTITY_COLOR_MATRIX: [f32; 20] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    0.0,
];

/// Backdrop-filter parameters for one UI surface (Flutter
/// `BackdropFilter` + `ImageFilter`).
///
/// Stamped on the surface entity by the design system that owns the
/// surface. `bevy_ui` itself does not consume it (see the module
/// docs for the missing backdrop pass); hosts with such a pass read
/// it directly. The painted region is the host node's own rect,
/// clipped by its `BorderRadius` — the equivalent of Flutter's
/// `ClipRect`/`ClipRRect` around the filter.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct UiBackdropFilter {
    /// Gaussian blur sigma in logical pixels (`ImageFilter.blur`
    /// `sigmaX`/`sigmaY`). `0.0` paints no blur.
    pub sigma_dp: f32,
    /// 4x5 row-major colour matrix applied to the backdrop before
    /// (Flutter composes) or instead of the blur; identity means no
    /// colour filtering.
    pub color_matrix: [f32; 20],
    /// Master enable flag, already folded with the surface's own
    /// conditions by the stamping design system (for example
    /// "background alpha below opaque and the blur opt-in holds").
    pub enabled: bool,
}

/// Clamps a blur sigma to a finite, non-negative value.
const fn sanitize_sigma(sigma_dp: f32) -> f32 {
    if sigma_dp.is_finite() {
        sigma_dp.max(0.0)
    } else {
        0.0
    }
}

impl UiBackdropFilter {
    /// Creates a specification from raw parameters, sanitising the
    /// sigma to a finite, non-negative value.
    #[must_use]
    pub const fn new(sigma_dp: f32, color_matrix: [f32; 20], enabled: bool) -> Self {
        Self {
            sigma_dp: sanitize_sigma(sigma_dp),
            color_matrix,
            enabled,
        }
    }

    /// Creates a blur-only specification (identity colour matrix),
    /// mirroring a bare Flutter `ImageFilter.blur(sigmaX:, sigmaY:)`.
    #[must_use]
    pub const fn blur_only(sigma_dp: f32) -> Self {
        Self {
            sigma_dp: sanitize_sigma(sigma_dp),
            color_matrix: IDENTITY_COLOR_MATRIX,
            enabled: true,
        }
    }

    /// Whether a host backdrop pass would actually paint anything
    /// for this specification.
    ///
    /// Mirrors Flutter's filter construction: a `0.0` sigma with an
    /// identity matrix composes to no filter at all, and a disabled
    /// filter (`BackdropFilter.enabled == false`, or a bar whose
    /// background is fully opaque) paints the backdrop untouched.
    #[must_use]
    pub fn paints(&self) -> bool {
        self.enabled
            && (self.sigma_dp > 0.0
                || self
                    .color_matrix
                    .iter()
                    .zip(IDENTITY_COLOR_MATRIX.iter())
                    .any(|(actual, identity)| actual.to_bits() != identity.to_bits()))
    }
}

#[cfg(test)]
mod tests {
    use super::{IDENTITY_COLOR_MATRIX, UiBackdropFilter};

    #[test]
    fn blur_only_sanitises_sigma_and_uses_identity_matrix() {
        let filter = UiBackdropFilter::blur_only(10.0);
        assert_eq!(filter.sigma_dp.to_bits(), 10.0f32.to_bits());
        for (actual, expected) in filter.color_matrix.iter().zip(IDENTITY_COLOR_MATRIX.iter()) {
            assert_eq!(actual.to_bits(), expected.to_bits());
        }
        assert!(filter.enabled);
        assert!(filter.paints());

        assert_eq!(UiBackdropFilter::blur_only(-3.0).sigma_dp, 0.0);
        assert_eq!(UiBackdropFilter::blur_only(f32::NAN).sigma_dp, 0.0);
        assert_eq!(UiBackdropFilter::blur_only(f32::INFINITY).sigma_dp, 0.0);
        assert!(!UiBackdropFilter::blur_only(0.0).paints());
    }

    #[test]
    fn paints_requires_enabled_and_a_non_trivial_filter() {
        let mut matrix = IDENTITY_COLOR_MATRIX;
        matrix[0] = 1.74;
        let saturated = UiBackdropFilter::new(0.0, matrix, true);
        assert!(saturated.paints(), "saturation alone still paints");
        assert!(
            !UiBackdropFilter::new(0.0, matrix, false).paints(),
            "disabled never paints"
        );
        assert!(
            !UiBackdropFilter::new(0.0, IDENTITY_COLOR_MATRIX, true).paints(),
            "zero sigma + identity matrix is no filter"
        );
        assert!(
            UiBackdropFilter::new(30.0, IDENTITY_COLOR_MATRIX, true).paints(),
            "popup-sized blur paints"
        );
    }
}

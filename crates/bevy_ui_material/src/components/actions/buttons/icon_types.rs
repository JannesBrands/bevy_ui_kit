//! Icon-button vocabulary: the emphasis variant and width-tier enums with
//! their palette and geometry resolvers.

use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::ElevationLevel;

use super::types::{MIN_ACTION_TARGET_DP, Md3ButtonSize};

/// Optional size constraints of an icon button (`IconButton.constraints`,
/// `icon_button.dart:535-553`).
///
/// Flutter maps the constraint minima to the style's `minimumSize` and
/// the maxima to `maximumSize` (`icon_button.dart:721-726`), so the
/// painted surface grows/shrinks between them instead of always painting
/// the tier's `minimumSize`.
///
/// Each bound is optional: a `None` bound keeps the behaviour without the
/// constraints field (the tier size for the minima, unbounded for the
/// maxima). Bounds are logical pixels; non-finite values are treated as
/// unset and negative values clamp to `0.0` at spawn, and a maximum below
/// its minimum is raised to the minimum, mirroring `BoxConstraints`
/// sanity.
///
/// Specifying constraints below the 48 dp tap target does not shrink the
/// padded footprint: `materialTapTargetSize.padded` still reserves the
/// 48 dp target around the smaller painted surface (see
/// [`IconButton`](super::IconButton)).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Md3IconButtonConstraints {
    /// Minimum painted width in logical pixels (`constraints.minWidth`).
    pub min_width_dp: Option<f32>,
    /// Minimum painted height in logical pixels (`constraints.minHeight`).
    pub min_height_dp: Option<f32>,
    /// Maximum painted width in logical pixels (`constraints.maxWidth`);
    /// `None` (or a non-finite value) is unbounded, like
    /// `BoxConstraints.maxWidth = double.infinity`.
    pub max_width_dp: Option<f32>,
    /// Maximum painted height in logical pixels (`constraints.maxHeight`).
    pub max_height_dp: Option<f32>,
}

impl Md3IconButtonConstraints {
    /// Creates constraints with only the minima set (Flutter's common
    /// case: a button smaller or larger than the tier default).
    #[must_use]
    pub const fn new(min_width_dp: f32, min_height_dp: f32) -> Self {
        Self {
            min_width_dp: Some(min_width_dp),
            min_height_dp: Some(min_height_dp),
            max_width_dp: None,
            max_height_dp: None,
        }
    }

    /// Sets the minimum painted width in logical pixels.
    #[must_use]
    pub const fn with_min_width_dp(mut self, min_width_dp: f32) -> Self {
        self.min_width_dp = Some(min_width_dp);
        self
    }

    /// Sets the minimum painted height in logical pixels.
    #[must_use]
    pub const fn with_min_height_dp(mut self, min_height_dp: f32) -> Self {
        self.min_height_dp = Some(min_height_dp);
        self
    }

    /// Sets the maximum painted width in logical pixels.
    #[must_use]
    pub const fn with_max_width_dp(mut self, max_width_dp: f32) -> Self {
        self.max_width_dp = Some(max_width_dp);
        self
    }

    /// Sets the maximum painted height in logical pixels.
    #[must_use]
    pub const fn with_max_height_dp(mut self, max_height_dp: f32) -> Self {
        self.max_height_dp = Some(max_height_dp);
        self
    }

    /// Returns the sanitised `(min, max)` pair of one axis: non-finite
    /// bounds are unset, negative bounds clamp to `0.0`, and a maximum
    /// below the minimum is raised to the minimum.
    #[must_use]
    pub const fn axis_bounds(
        min_dp: Option<f32>,
        max_dp: Option<f32>,
    ) -> (Option<f32>, Option<f32>) {
        /// Sanitises one optional bound: finite values clamp to at least
        /// `0.0`, while missing or non-finite values are unset.
        const fn bound(value: Option<f32>) -> Option<f32> {
            match value {
                Some(value) if value.is_finite() => Some(value.max(0.0)),
                _ => None,
            }
        }
        let min = bound(min_dp);
        let mut max = bound(max_dp);
        if let (Some(max_value), Some(min_value)) = (max, min)
            && max_value < min_value
        {
            max = Some(min_value);
        }
        (min, max)
    }
}

/// Visual emphasis of a Material Design 3 icon button.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3IconButtonVariant {
    /// Transparent icon button for low emphasis.
    #[default]
    Standard,
    /// Primary-filled icon button.
    Filled,
    /// Secondary-container icon button.
    Tonal,
    /// Transparent icon button with an outline.
    Outlined,
}

impl Md3IconButtonVariant {
    /// Every variant in stable declaration order.
    pub const ALL: [Self; 4] = [Self::Standard, Self::Filled, Self::Tonal, Self::Outlined];

    /// Returns the container role, or `None` for transparent variants.
    #[must_use]
    pub const fn container_token(self) -> Option<SemanticToken> {
        match self {
            Self::Standard | Self::Outlined => None,
            Self::Filled => Some(SemanticToken::Primary),
            Self::Tonal => Some(SemanticToken::SecondaryContainer),
        }
    }

    /// Returns the foreground role.
    #[must_use]
    pub const fn content_token(self) -> SemanticToken {
        match self {
            Self::Standard | Self::Outlined => SemanticToken::OnSurfaceVariant,
            Self::Filled => SemanticToken::OnPrimary,
            Self::Tonal => SemanticToken::OnSecondaryContainer,
        }
    }

    /// Returns the outline role, or `None` when the variant has no outline.
    #[must_use]
    pub const fn border_token(self) -> Option<SemanticToken> {
        match self {
            Self::Outlined => Some(SemanticToken::Outline),
            Self::Standard | Self::Filled | Self::Tonal => None,
        }
    }

    /// Returns the state-layer and ripple role.
    #[must_use]
    pub const fn state_layer_token(self) -> SemanticToken {
        self.content_token()
    }

    /// Returns the resting elevation.
    #[must_use]
    pub const fn elevation(self) -> ElevationLevel {
        ElevationLevel::Level0
    }

    /// Returns `true` when the variant paints a surface at its framework
    /// `minimumSize` (filled and tonal containers, the outlined border).
    ///
    /// Flutter's M3 icon-button defaults give every variant the same
    /// `minimumSize` (`icon_button_defaults_m3.g.dart` › `_IconButtonDefaultsM3`:
    /// `Size(40, 40)`), but the standard variant's surface is transparent,
    /// so only the glyph and the padded 48 dp tap target are visible.
    ///
    /// Its box stays hit-target sized (see
    /// `IconButton::effective_painted_height_dp`).
    #[must_use]
    pub const fn has_painted_surface(self) -> bool {
        !matches!(self, Self::Standard)
    }
}

/// Width tier of an icon button.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3IconButtonWidth {
    /// Compact width, `40 dp` before the touch-target clamp.
    Narrow,
    /// Standard width, `48 dp`.
    #[default]
    Default,
    /// Wide width, `56 dp`.
    Wide,
}

impl Md3IconButtonWidth {
    /// Every width in ascending order.
    pub const ALL: [Self; 3] = [Self::Narrow, Self::Default, Self::Wide];

    /// Returns the requested width in logical pixels.
    #[must_use]
    pub const fn width_dp(self) -> f32 {
        match self {
            Self::Narrow => 40.0,
            Self::Default => 48.0,
            Self::Wide => 56.0,
        }
    }

    /// Returns the width clamped to the minimum touch target.
    #[must_use]
    pub const fn hit_width_dp(self) -> f32 {
        if self.width_dp() < MIN_ACTION_TARGET_DP {
            MIN_ACTION_TARGET_DP
        } else {
            self.width_dp()
        }
    }

    /// Returns the painted width of a filled, tonal, or outlined icon
    /// button of tier `size`, in logical pixels.
    ///
    /// This is the expressive `minimumSize` width per size and width
    /// variant (`icon_button_defaults_m3e.g.dart` › `minimumSize`, the same
    /// table in the filled, tonal, and outlined defaults): XS `28/32/40`,
    /// Small `32/40/52`, Medium `48/56/72`, Large `64/96/128`, and XL
    /// `104/136/184` dp for narrow/standard/wide. The standard width is
    /// therefore square at every tier.
    ///
    /// [`Md3ButtonSize::Baseline`] has no expressive counterpart — the M3
    /// baseline defaults paint `40x40`
    /// (`icon_button_defaults_m3.g.dart` › `minimumSize`) — so it reuses
    /// the Small row.
    #[must_use]
    pub const fn painted_width_dp(self, size: Md3ButtonSize) -> f32 {
        match (size, self) {
            (Md3ButtonSize::Xs, Self::Narrow) => 28.0,
            (Md3ButtonSize::Xs, Self::Default)
            | (Md3ButtonSize::Small | Md3ButtonSize::Baseline, Self::Narrow) => 32.0,
            (Md3ButtonSize::Xs, Self::Wide)
            | (Md3ButtonSize::Small | Md3ButtonSize::Baseline, Self::Default) => 40.0,
            (Md3ButtonSize::Small | Md3ButtonSize::Baseline, Self::Wide) => 52.0,
            (Md3ButtonSize::Medium, Self::Narrow) => 48.0,
            (Md3ButtonSize::Medium, Self::Default) => 56.0,
            (Md3ButtonSize::Medium, Self::Wide) => 72.0,
            (Md3ButtonSize::Large, Self::Narrow) => 64.0,
            (Md3ButtonSize::Large, Self::Default) => 96.0,
            (Md3ButtonSize::Large, Self::Wide) => 128.0,
            (Md3ButtonSize::Xl, Self::Narrow) => 104.0,
            (Md3ButtonSize::Xl, Self::Default) => 136.0,
            (Md3ButtonSize::Xl, Self::Wide) => 184.0,
        }
    }
}

//! Shared button vocabulary: variants, size tiers, shapes, and the
//! [`ToggleState`] selection model used by common and icon buttons.

use bevy::ecs::component::Component;

use crate::core::a11y::{MIN_TOUCH_TARGET_DP, Md3A11yToggled};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::ElevationLevel;
use crate::foundations::shape::MorphShapeId;
use crate::foundations::typography::TypeScaleToken;

/// Smallest allowed width or height of an action hit target.
pub const MIN_ACTION_TARGET_DP: f32 = MIN_TOUCH_TARGET_DP;

/// Visual emphasis of a Material Design 3 common button.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ButtonVariant {
    /// Surface-filled button with a shadow.
    Elevated,
    /// Brand-filled button for the highest emphasis.
    #[default]
    Filled,
    /// Secondary-container button for medium emphasis.
    Tonal,
    /// Transparent button with an outline.
    Outlined,
    /// Transparent button without an outline.
    Text,
}

impl Md3ButtonVariant {
    /// Every variant in stable declaration order.
    pub const ALL: [Self; 5] = [
        Self::Elevated,
        Self::Filled,
        Self::Tonal,
        Self::Outlined,
        Self::Text,
    ];

    /// Returns the container role, or `None` for transparent variants.
    #[must_use]
    pub const fn container_token(self) -> Option<SemanticToken> {
        match self {
            Self::Elevated => Some(SemanticToken::SurfaceContainerLow),
            Self::Filled => Some(SemanticToken::Primary),
            Self::Tonal => Some(SemanticToken::SecondaryContainer),
            Self::Outlined | Self::Text => None,
        }
    }

    /// Returns the foreground role used for the label and icon.
    #[must_use]
    pub const fn content_token(self) -> SemanticToken {
        match self {
            Self::Elevated | Self::Outlined | Self::Text => SemanticToken::Primary,
            Self::Filled => SemanticToken::OnPrimary,
            Self::Tonal => SemanticToken::OnSecondaryContainer,
        }
    }

    /// Returns the outline role, or `None` when the variant has no outline.
    #[must_use]
    pub const fn border_token(self) -> Option<SemanticToken> {
        match self {
            Self::Outlined => Some(SemanticToken::Outline),
            Self::Elevated | Self::Filled | Self::Tonal | Self::Text => None,
        }
    }

    /// Returns the role used for the interactive state layer and ripple.
    #[must_use]
    pub const fn state_layer_token(self) -> SemanticToken {
        match self {
            Self::Filled => SemanticToken::OnPrimary,
            Self::Tonal => SemanticToken::OnSecondaryContainer,
            Self::Elevated | Self::Outlined | Self::Text => SemanticToken::Primary,
        }
    }

    /// Returns the resting elevation of the variant.
    #[must_use]
    pub const fn elevation(self) -> ElevationLevel {
        match self {
            Self::Elevated => ElevationLevel::Level1,
            Self::Filled | Self::Tonal | Self::Outlined | Self::Text => ElevationLevel::Level0,
        }
    }

    /// Returns the elevation the variant rises to while hovered.
    ///
    /// Flutter's M3 defaults raise every contained button by one level on
    /// hover: `ElevatedButton` `1 → 3 dp` and the filled/tonal buttons
    /// `0 → 1 dp`. Outlined and text buttons stay flat
    /// (`elevated_button.dart` › `_ElevatedButtonDefaultsM3.elevation`,
    /// `filled_button.dart` › `_FilledButtonDefaultsM3.elevation`,
    /// `filled_button.dart` › `_FilledTonalButtonDefaultsM3.elevation`).
    #[must_use]
    pub const fn hover_elevation(self) -> Option<ElevationLevel> {
        match self {
            Self::Elevated => Some(ElevationLevel::Level2),
            Self::Filled | Self::Tonal => Some(ElevationLevel::Level1),
            Self::Outlined | Self::Text => None,
        }
    }

    /// Returns `true` when the variant paints an opaque container.
    #[must_use]
    pub const fn is_contained(self) -> bool {
        self.container_token().is_some()
    }

    /// Returns the Flutter M3 baseline content padding as
    /// `[start, top, end, bottom]` in logical pixels.
    ///
    /// `TextButton` pads `12` horizontally and `8` vertically
    /// (`text_button.dart:441-448`); its icon form pads `12/8/16/8`
    /// (`text_button.dart:413-420`). `Elevated`, `Filled`, `Tonal`, and
    /// `Outlined` pad `24` horizontally with no vertical padding
    /// (`elevated_button.dart:428-434`, `filled_button.dart:447-452`,
    /// `outlined_button.dart:384-389`), and their icon forms pad `16` on the
    /// icon side and `24` on the far side. An end-aligned icon mirrors the
    /// horizontal pair.
    #[must_use]
    pub const fn baseline_padding_dp(self, has_icon: bool, icon_at_end: bool) -> [f32; 4] {
        match self {
            Self::Text if !has_icon => [12.0, 8.0, 12.0, 8.0],
            Self::Text if icon_at_end => [16.0, 8.0, 12.0, 8.0],
            Self::Text => [12.0, 8.0, 16.0, 8.0],
            _ if !has_icon => [24.0, 0.0, 24.0, 0.0],
            _ if icon_at_end => [24.0, 0.0, 16.0, 0.0],
            _ => [16.0, 0.0, 24.0, 0.0],
        }
    }

    /// Returns the baseline padding at text `scale`, following Flutter's
    /// `ButtonStyleButton.scaledPadding` stages
    /// (`button_style_button.dart:294-306`): the 1x table up to scale `1`,
    /// a lerp to the 2x table between `1` and `2`, a lerp to the 3x table
    /// between `2` and `3`, and the 3x table beyond. The tables are the
    /// per-variant `_scaledPadding` geometries (`text_button.dart:441-448,
    /// 413-420`; `elevated_button.dart:459-469,428-442`).
    #[must_use]
    pub const fn scaled_baseline_padding_dp(
        self,
        has_icon: bool,
        icon_at_end: bool,
        scale: f32,
    ) -> [f32; 4] {
        let (g1, g2, g3) = match self {
            Self::Text if !has_icon => (
                [12.0, 8.0, 12.0, 8.0],
                [8.0, 0.0, 8.0, 0.0],
                [4.0, 0.0, 4.0, 0.0],
            ),
            Self::Text if icon_at_end => (
                [16.0, 8.0, 12.0, 8.0],
                [4.0, 0.0, 4.0, 0.0],
                [4.0, 0.0, 4.0, 0.0],
            ),
            Self::Text => (
                [12.0, 8.0, 16.0, 8.0],
                [4.0, 0.0, 4.0, 0.0],
                [4.0, 0.0, 4.0, 0.0],
            ),
            _ if !has_icon => (
                [24.0, 0.0, 24.0, 0.0],
                [12.0, 0.0, 12.0, 0.0],
                [6.0, 0.0, 6.0, 0.0],
            ),
            _ if icon_at_end => (
                [24.0, 0.0, 16.0, 0.0],
                [12.0, 0.0, 8.0, 0.0],
                [6.0, 0.0, 4.0, 0.0],
            ),
            _ => (
                [16.0, 0.0, 24.0, 0.0],
                [8.0, 0.0, 12.0, 0.0],
                [4.0, 0.0, 6.0, 0.0],
            ),
        };
        if scale <= 1.0 {
            g1
        } else if scale < 2.0 {
            lerp4(g1, g2, scale - 1.0)
        } else if scale < 3.0 {
            lerp4(g2, g3, scale - 2.0)
        } else {
            g3
        }
    }
}

/// Size tier of a Material Design 3 button.
///
/// The expressive tiers (`Xs`, `Small`, `Medium`, `Large`, `Xl`) are
/// crate-local opt-in presets following the 32/40/56/96/136 dp scale; they
/// have no counterpart in Flutter's `lib/src/material` defaults and must not
/// be mistaken for framework defaults. The framework default is
/// [`Self::Baseline`] (`#[default]`, matching Flutter's `64x40` minimumSize).
/// The expressive tiers follow the 32/40/56/96/136 dp scale, while
/// [`Self::Baseline`] models the Flutter Material 3 baseline (`40 dp` visual
/// height, `64 dp` minimum width). The *painted* height is always
/// [`Self::height_dp`]: Flutter resolves `ButtonStyle.minimumSize` into the
/// constraints of the painted `Material`
/// (`elevated_button_defaults_m3.g.dart` › `_ElevatedButtonDefaultsM3`:
/// `Size(64, 40)`; `elevated_button_defaults_m3e.g.dart` › `minimumSize`:
/// `64x32 / 64x40 / 64x56 / 64x96 / 64x136`), and only then pads the tap
/// area to the 48 dp minimum outside that surface (`button_style_button.dart`
/// › `_InputPadding`, `kMinInteractiveDimension`). [`Self::hit_target_dp`]
/// therefore describes the layout footprint — at least
/// [`MIN_ACTION_TARGET_DP`] — never a taller painted box.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ButtonSize {
    /// Extra small, `32 dp` visual height (non-framework expressive preset).
    Xs,
    /// Small, `40 dp` visual height (non-framework expressive preset).
    Small,
    /// Material 3 baseline: `40 dp` visual height and a `64 dp` minimum width.
    ///
    /// This tier mirrors the Flutter `ButtonStyle` defaults used by the
    /// filled, elevated, outlined, and text buttons. It is the enum default,
    /// matching Flutter's framework-default button size.
    #[default]
    Baseline,
    /// Medium, `56 dp` visual height (non-framework expressive preset).
    Medium,
    /// Large, `96 dp` visual height (non-framework expressive preset).
    Large,
    /// Extra large, `136 dp` visual height (non-framework expressive preset).
    Xl,
}

impl Md3ButtonSize {
    /// Every size in stable declaration order.
    pub const ALL: [Self; 6] = [
        Self::Xs,
        Self::Small,
        Self::Baseline,
        Self::Medium,
        Self::Large,
        Self::Xl,
    ];

    /// Returns the visible container height in logical pixels.
    #[must_use]
    pub const fn height_dp(self) -> f32 {
        match self {
            Self::Xs => 32.0,
            Self::Small | Self::Baseline => 40.0,
            Self::Medium => 56.0,
            Self::Large => 96.0,
            Self::Xl => 136.0,
        }
    }

    /// Returns the tap-target footprint, never below [`MIN_ACTION_TARGET_DP`].
    ///
    /// This is Flutter's padded tap target (`button_style_button.dart` ›
    /// `_InputPadding`): the layout box around the painted surface, not the
    /// painted height itself. Common buttons paint at
    /// [`Self::height_dp`] inside an outer footprint node floored at
    /// this footprint with the painted surface centred in it (see
    /// `action_node` in the footprint module). Filled, tonal, and
    /// outlined icon buttons do the
    /// same (their painted surface is the tier's `minimumSize`, see
    /// `IconButton::effective_painted_height_dp`); only the transparent
    /// standard icon button, which paints no surface, sizes its whole box
    /// to this value.
    #[must_use]
    pub const fn hit_target_dp(self) -> f32 {
        if self.height_dp() < MIN_ACTION_TARGET_DP {
            MIN_ACTION_TARGET_DP
        } else {
            self.height_dp()
        }
    }

    /// Returns the symmetric horizontal content padding in logical pixels.
    ///
    /// The values come from the Material 3 Expressive button defaults
    /// (`material_ui` › `elevated_button_defaults_m3e.g.dart` › `padding`):
    /// `12 / 16 / 24 / 24 / 48 / 64` dp for XS–XL. [`Self::Baseline`] keeps
    /// the Flutter Material 3 baseline padding of `24` dp
    /// (`elevated_button.dart` › `_scaledPadding`).
    #[must_use]
    pub const fn horizontal_padding_dp(self) -> f32 {
        match self {
            Self::Xs => 12.0,
            Self::Small => 16.0,
            Self::Baseline | Self::Medium => 24.0,
            Self::Large => 48.0,
            Self::Xl => 64.0,
        }
    }

    /// Returns the leading icon edge length in logical pixels.
    ///
    /// Expressive buttons use `20 / 20 / 24 / 32 / 40` dp
    /// (`elevated_button_defaults_m3e.g.dart` › `iconSize`); the Flutter
    /// Material 3 baseline uses `18` dp (`elevated_button.dart` ›
    /// `_ElevatedButtonDefaultsM3.iconSize`).
    #[must_use]
    pub const fn icon_size_dp(self) -> f32 {
        match self {
            Self::Xs | Self::Small => 20.0,
            Self::Baseline => 18.0,
            Self::Medium => 24.0,
            Self::Large => 32.0,
            Self::Xl => 40.0,
        }
    }

    /// Returns the edge length of an icon-button glyph.
    ///
    /// Icon buttons use their own expressive scale (`20 / 24 / 24 / 32 / 40`
    /// dp), which differs from the common-button icon size for the small
    /// tiers (`icon_button_defaults_m3e.g.dart` › `iconSize`). The baseline
    /// icon button renders a `24` dp glyph
    /// (`icon_button.dart` › `_IconButtonDefaultsM3.iconSize`).
    #[must_use]
    pub const fn icon_button_icon_size_dp(self) -> f32 {
        match self {
            Self::Xs => 20.0,
            Self::Small | Self::Baseline | Self::Medium => 24.0,
            Self::Large => 32.0,
            Self::Xl => 40.0,
        }
    }

    /// Returns the gap between the leading icon and the label.
    ///
    /// Expressive defaults: `4 / 8 / 8 / 8 / 12 / 16` dp for XS–XL
    /// (`elevated_button_defaults_m3e.g.dart` › `iconLabelSpace`). The
    /// Flutter baseline uses `8` dp (`text_button.dart` › `spacing: 8`).
    #[must_use]
    pub const fn icon_label_gap_dp(self) -> f32 {
        match self {
            Self::Xs => 4.0,
            Self::Small | Self::Baseline | Self::Medium => 8.0,
            Self::Large => 12.0,
            Self::Xl => 16.0,
        }
    }

    /// Returns the corner radius used by square variants.
    ///
    /// Expressive defaults: `8 / 8 / 12 / 12 / 16 / 16` dp for XS–XL
    /// (`elevated_button_defaults_m3e.g.dart` › `shape`).
    #[must_use]
    pub const fn square_corner_dp(self) -> f32 {
        match self {
            Self::Xs | Self::Small => 8.0,
            Self::Baseline | Self::Medium => 12.0,
            Self::Large | Self::Xl => 16.0,
        }
    }

    /// Returns the square corner radius associated with the expressive press
    /// token.
    ///
    /// Flutter's `ButtonStyle.shape` resolves independently of
    /// `WidgetState.pressed`: `_FilledButtonDefaultsM3.shape` returns a
    /// constant `StadiumBorder()` and the elevated/outlined/text defaults do
    /// the same (`material_ui` › `filled_button_defaults_m3.g.dart`). A press
    /// therefore never changes the outline, so the default builders do not
    /// apply this token; it remains for callers that explicitly want the
    /// square resting radius.
    #[must_use]
    #[deprecated(
        note = "no caller paints a pressed corner from this value; pressed shape resolves independently of WidgetState.pressed"
    )]
    pub const fn pressed_corner_dp(self) -> f32 {
        self.square_corner_dp()
    }

    /// Returns `true` when selecting an expressive toggle changes the outline.
    ///
    /// Expressive tiers morph a selected round toggle onto the selected
    /// radius; the Flutter M3 baseline keeps its stadium when selected too
    /// (`elevated_button.dart` › `_ElevatedButtonDefaultsM3.shape`).
    #[must_use]
    pub const fn selection_morphs_shape(self) -> bool {
        !matches!(self, Self::Baseline)
    }

    /// Returns the corner radius of a *selected* round toggle button.
    ///
    /// Expressive selected round buttons use `12 / 12 / 16 / 28 / 28` dp
    /// (`elevated_button_defaults_m3e.g.dart` › `shape`,
    /// `WidgetState.selected`).
    #[must_use]
    pub const fn selected_round_corner_dp(self) -> f32 {
        match self {
            Self::Xs | Self::Small => 12.0,
            Self::Baseline | Self::Medium => 16.0,
            Self::Large | Self::Xl => 28.0,
        }
    }

    /// Returns the typography token of the button label.
    ///
    /// Expressive defaults: `labelLarge / labelLarge / titleMedium /
    /// headlineSmall / headlineLarge` for XS–XL
    /// (`elevated_button_defaults_m3e.g.dart` › `textStyle`). The Flutter
    /// baseline uses `labelLarge` (`elevated_button.dart` ›
    /// `_ElevatedButtonDefaultsM3.textStyle`).
    #[must_use]
    pub const fn label_token(self) -> TypeScaleToken {
        match self {
            Self::Xs | Self::Small | Self::Baseline => TypeScaleToken::LabelLarge,
            Self::Medium => TypeScaleToken::TitleMedium,
            Self::Large => TypeScaleToken::HeadlineSmall,
            Self::Xl => TypeScaleToken::HeadlineLarge,
        }
    }
}

/// Corner treatment of a button.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3ButtonShape {
    /// Fully rounded, pill-shaped corners.
    #[default]
    Round,
    /// Square corners whose radius scales with the button size.
    Square,
}

impl Md3ButtonShape {
    /// Every shape in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Round, Self::Square];

    /// Returns the corner radius for `size`, in logical pixels.
    ///
    /// Rounded shapes use half the *painted* height ([`Md3ButtonSize::height_dp`]),
    /// which produces a stadium for common buttons: Flutter's `StadiumBorder`
    /// resolves against the painted `Material` size (40 dp tall baseline
    /// buttons get a 20 dp radius, not half of the 48 dp tap target).
    #[must_use]
    pub const fn corner_radius_dp(self, size: Md3ButtonSize) -> f32 {
        match self {
            Self::Round => size.height_dp() * 0.5,
            Self::Square => size.square_corner_dp(),
        }
    }

    /// Returns the per-corner radii as `[top-left, top-right, bottom-right,
    /// bottom-left]`.
    #[must_use]
    pub const fn corner_radii_dp(self, size: Md3ButtonSize) -> [f32; 4] {
        [self.corner_radius_dp(size); 4]
    }

    /// Returns the corner radius of an icon button of `size`, in logical
    /// pixels.
    ///
    /// This is half the *hit-target* box ([`Md3ButtonSize::hit_target_dp`]):
    /// the radius a round icon button takes when it paints its whole hit
    /// box — the transparent standard variant, and Flutter's gallery
    /// `_iconButtonStyle` fixed-size box (`actions.dart` › `_iconButtonStyle`:
    /// `fixedSize: Size(48, iconHeight)`, radius `iconHeight / 2`). The
    /// framework-default filled, tonal, and outlined icon buttons instead
    /// round against their painted `minimumSize` height
    /// (`IconButton::effective_corner_radii_dp`); this helper keeps the
    /// hit-box semantics its existing callers pin.
    #[must_use]
    pub const fn icon_button_corner_radius_dp(self, size: Md3ButtonSize) -> f32 {
        match self {
            Self::Round => size.hit_target_dp() * 0.5,
            Self::Square => size.square_corner_dp(),
        }
    }

    /// Returns the per-corner icon-button radii as `[top-left, top-right,
    /// bottom-right, bottom-left]`.
    #[must_use]
    pub const fn icon_button_corner_radii_dp(self, size: Md3ButtonSize) -> [f32; 4] {
        [self.icon_button_corner_radius_dp(size); 4]
    }

    /// Returns the expressive shape used for the resting morph state.
    #[must_use]
    pub const fn morph_shape(self) -> MorphShapeId {
        match self {
            Self::Round => MorphShapeId::Pill,
            Self::Square => MorphShapeId::Square,
        }
    }
}

/// Placement of the optional leading icon relative to the button label.
///
/// Mirrors Flutter's `IconAlignment` (`button_style.dart`) and the
/// `iconAlignment` constructor parameter shared by `ElevatedButton`,
/// `FilledButton`, `OutlinedButton`, and `TextButton`. The Flutter default is
/// [`Self::Start`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3IconAlignment {
    /// Icon before the label (left in LTR).
    #[default]
    Start,
    /// Icon after the label (right in LTR).
    End,
}

impl Md3IconAlignment {
    /// Every alignment in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Start, Self::End];

    /// Returns `true` for [`Self::End`].
    #[must_use]
    pub const fn is_end(self) -> bool {
        matches!(self, Self::End)
    }
}

/// Toggle behaviour and selection state of a common or icon button.
///
/// Replaces the former `toggle: bool` + `selected: bool` pair, which allowed
/// the meaningless combination of a frozen `selected: true` on a button that
/// cannot toggle: selection now only exists on a toggleable button.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ToggleState {
    /// Activation does not toggle any selection state.
    #[default]
    NotToggleable,
    /// Activation flips the `selected` flag.
    Toggleable {
        /// Current selected state.
        selected: bool,
    },
}

impl ToggleState {
    /// Returns `true` when activation toggles the selection state.
    #[must_use]
    pub const fn is_toggleable(self) -> bool {
        matches!(self, Self::Toggleable { .. })
    }

    /// Returns `true` when a toggleable button is currently selected.
    #[must_use]
    pub const fn is_selected(self) -> bool {
        matches!(self, Self::Toggleable { selected: true })
    }

    /// Returns the state with `selected` applied.
    ///
    /// A toggleable button keeps its toggleability. A non-toggleable button
    /// stays non-toggleable for `selected: false`, while `selected: true`
    /// promotes it to toggleable — the enum deliberately has no frozen
    /// "selected but not toggleable" state.
    #[must_use]
    pub const fn with_selected(self, selected: bool) -> Self {
        match self {
            Self::Toggleable { .. } => Self::Toggleable { selected },
            Self::NotToggleable if selected => Self::Toggleable { selected: true },
            Self::NotToggleable => Self::NotToggleable,
        }
    }

    /// Returns the accessibility toggle state: `Some(True/False)` for a
    /// toggleable button, `None` (property omitted) otherwise.
    #[must_use]
    pub const fn a11y_toggled(self) -> Option<Md3A11yToggled> {
        match self {
            Self::Toggleable { selected: true } => Some(Md3A11yToggled::True),
            Self::Toggleable { selected: false } => Some(Md3A11yToggled::False),
            Self::NotToggleable => None,
        }
    }

    /// Returns the state with the selection flipped (a non-toggleable button
    /// is returned unchanged).
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Toggleable { selected } => Self::Toggleable {
                selected: !selected,
            },
            Self::NotToggleable => Self::NotToggleable,
        }
    }
}

/// How much the layout footprint of an action grows beyond its painted
/// surface to reach the 48 dp minimum tap target.
///
/// Mirrors Flutter's `MaterialTapTargetSize` (`button_style_button.dart` ›
/// `_InputPadding`): [`Self::Padded`] centres the painted surface in a
/// footprint of at least [`MIN_ACTION_TARGET_DP`] (density-adjusted for
/// the widgets whose defaults read the theme density, fixed at 48 dp for
/// the `VisualDensity.standard` defaults — see
/// `buttons::footprint`) via the outer footprint node's minimum extents,
/// while [`Self::ShrinkWrap`] makes the footprint exactly the painted
/// size (inset `0`) for dense surfaces such as dialog actions and list
/// tiles. Spec fields carry this as an `Option`: `None` resolves against
/// the theme's `materialTapTargetSize` at spawn, exactly like Flutter's
/// `tapTargetSize ?? theme.materialTapTargetSize`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TapTargetSize {
    /// Footprint padded to at least 48 dp (Flutter `padded`).
    #[default]
    Padded,
    /// Footprint equals the painted size (Flutter `shrinkWrap`).
    ShrinkWrap,
}

impl Md3TapTargetSize {
    /// Every variant in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Padded, Self::ShrinkWrap];

    /// Returns `true` for [`Self::ShrinkWrap`].
    #[must_use]
    pub const fn is_shrink_wrap(self) -> bool {
        matches!(self, Self::ShrinkWrap)
    }

    /// Returns the minimum layout footprint this target enforces: 48 dp
    /// while padded, `0` (no minimum) while shrink-wrapped.
    #[must_use]
    pub const fn footprint_min_dp(self) -> f32 {
        match self {
            Self::Padded => MIN_ACTION_TARGET_DP,
            Self::ShrinkWrap => 0.0,
        }
    }
}

/// Component-wise lerp of a `[start, top, end, bottom]` padding quadruple.
const fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        (b[0] - a[0]).mul_add(t, a[0]),
        (b[1] - a[1]).mul_add(t, a[1]),
        (b[2] - a[2]).mul_add(t, a[2]),
        (b[3] - a[3]).mul_add(t, a[3]),
    ]
}

/// Interpolates a scalar geometry value through Flutter's
/// `scaledPadding` stages (`button_style_button.dart:294-306`): `v1` up to
/// scale `1`, lerp to `v2` between `1` and `2`, lerp to `v3` between `2`
/// and `3`, then `v3`.
#[must_use]
pub const fn scaled_stage_dp(v1: f32, v2: f32, v3: f32, scale: f32) -> f32 {
    if scale <= 1.0 {
        v1
    } else if scale < 2.0 {
        (v2 - v1).mul_add(scale - 1.0, v1)
    } else if scale < 3.0 {
        (v3 - v2).mul_add(scale - 2.0, v2)
    } else {
        v3
    }
}

/// Returns the baseline icon-to-label gap at text `scale`: Flutter lerps
/// the `8` dp spacing to `4` dp between scale `1` and `2` and holds it
/// (`elevated_button.dart:488-498`).
#[must_use]
pub const fn scaled_icon_gap_dp(scale: f32) -> f32 {
    let t = if scale <= 1.0 {
        0.0
    } else if scale >= 2.0 {
        1.0
    } else {
        scale - 1.0
    };
    (4.0f32 - 8.0).mul_add(t, 8.0)
}

/// Per-corner radii of an action surface in its resting, pressed, and selected
/// states.
///
/// Material buttons keep their outline while pressed: Flutter resolves
/// `ButtonStyle.shape` without consulting `WidgetState.pressed`, so a stadium
/// stays a stadium and a rounded rectangle keeps its corners. The default
/// builders therefore store the resting radii in [`Self::pressed`] as well;
/// the field remains for hosts that explicitly want a custom press outline.
/// Selection still morphs expressive round buttons onto their selected radius,
/// and selection takes precedence over the press state.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3ActionShape {
    /// Corner radii at rest, `[top-left, top-right, bottom-right, bottom-left]`.
    pub resting: [f32; 4],
    /// Corner radii while the pointer or key holds the surface.
    pub pressed: [f32; 4],
    /// Corner radii while a toggle surface is selected.
    pub selected: [f32; 4],
}

impl Md3ActionShape {
    /// Creates a shape set from the three radii arrays.
    #[must_use]
    pub const fn new(resting: [f32; 4], pressed: [f32; 4], selected: [f32; 4]) -> Self {
        Self {
            resting,
            pressed,
            selected,
        }
    }

    /// Returns the radii for the current `pressed`/`selected` flags.
    ///
    /// Selection wins over press so a pressed selected toggle keeps its
    /// selected outline. For the default buttons [`Self::pressed`] equals
    /// [`Self::resting`], which keeps the shape stable while the pointer is
    /// held down, exactly like Flutter's state-independent `shape` property.
    #[must_use]
    pub const fn radii(self, pressed: bool, selected: bool) -> [f32; 4] {
        if selected {
            self.selected
        } else if pressed {
            self.pressed
        } else {
            self.resting
        }
    }
}

/// Hover elevation binding for a flat-by-default contained surface.
///
/// `Md3BaseElevation` deliberately never raises a level-0 surface on hover, but
/// Flutter's filled and tonal buttons rise from `0` to `1` dp. This component
/// carries that explicit hover target and is advanced by
/// `sync_action_hover_elevations_system`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3HoverElevation {
    /// Resting elevation.
    pub resting: ElevationLevel,
    /// Elevation while hovered and not pressed.
    pub hovered: ElevationLevel,
}

impl Md3HoverElevation {
    /// Creates a hover elevation binding.
    #[must_use]
    pub const fn new(resting: ElevationLevel, hovered: ElevationLevel) -> Self {
        Self { resting, hovered }
    }

    /// Returns the target level for the current interaction state.
    #[must_use]
    pub const fn target(self, hovered: bool, pressed: bool, disabled: bool) -> ElevationLevel {
        if disabled || pressed || !hovered {
            self.resting
        } else {
            self.hovered
        }
    }
}

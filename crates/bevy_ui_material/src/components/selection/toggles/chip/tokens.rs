//! Chip framework token matrix: kind × elevated × selected × disabled
//! background, border, content, and checkmark paints shared by spawn and
//! repaint (`_FilterChipDefaultsM3`, `_ChoiceChipDefaultsM3`,
//! `_InputChipDefaultsM3`, `_ActionChipDefaultsM3`).

use super::super::common::disabled_container_color;
use super::Md3ChipKind;
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_property::{Md3StateProperty, resolve_state_property};
use bevy::color::Color;

/// Paint of one chip slot (background or border) in the framework matrix.
///
/// `None` in Flutter's generated defaults resolves to *transparent*, which
/// the crate paints as [`Color::NONE`] without a theme binding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ChipPaint {
    /// No paint (Flutter `null`): transparent.
    Transparent,
    /// Opaque semantic role.
    Token(SemanticToken),
    /// `onSurface` at 12 % (the disabled container/outline tint).
    DisabledTint,
    /// Concrete resolved colour (`ChipThemeData.disabledColor` /
    /// `selectedColor`), painted directly without a theme binding.
    Direct(Color),
}

/// The full kind × elevated × selected × disabled token row of a chip.
///
/// Derived once from the four Flutter defaults classes
/// (`_FilterChipDefaultsM3`, `_ChoiceChipDefaultsM3`,
/// `_InputChipDefaultsM3`, `_ActionChipDefaultsM3`); spawn and repaint both
/// consume this row so they can never diverge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ChipVisualTokens {
    /// Background paint.
    pub(super) background: ChipPaint,
    /// Border paint.
    pub(super) border: ChipPaint,
    /// Label/content role (disabled callers substitute the 38 % tint).
    pub(super) content: SemanticToken,
    /// Checkmark role.
    pub(super) checkmark: SemanticToken,
}

/// Returns the framework token row for a chip state.
///
/// Background (`filter_chip.dart:341-361`, `input_chip.dart:299-311`,
/// `action_chip.dart:296-306`):
///
/// - Flat unselected: transparent.
/// - Elevated unselected: `surfaceContainerLow`.
/// - Selected: `secondaryContainer`.
/// - Disabled selected: the 12 % tint.
/// - Disabled flat unselected: transparent.
/// - Disabled elevated: the 12 % tint.
///
/// The border side (`filter_chip.dart:386-390`,
/// `input_chip.dart:334-338`) is `outlineVariant` only for a flat unselected
/// chip (12 % tint when disabled) and transparent otherwise.
pub(super) const fn chip_visual_tokens(
    kind: Md3ChipKind,
    elevated: bool,
    selected: bool,
    disabled: bool,
) -> ChipVisualTokens {
    let is_action = matches!(kind, Md3ChipKind::Assist | Md3ChipKind::Plain);
    let is_input = matches!(kind, Md3ChipKind::Input);
    // Input chips have no elevated variant in Flutter (`_InputChipDefaultsM3`
    // always resolves elevation 0).
    let elevated = elevated && !is_input;
    let selectable_selected = selected && !is_action;
    let background = if disabled {
        if selectable_selected || elevated {
            ChipPaint::DisabledTint
        } else {
            ChipPaint::Transparent
        }
    } else if selectable_selected {
        ChipPaint::Token(SemanticToken::SecondaryContainer)
    } else if elevated {
        ChipPaint::Token(SemanticToken::SurfaceContainerLow)
    } else {
        ChipPaint::Transparent
    };
    let border = if selectable_selected || elevated {
        ChipPaint::Transparent
    } else if disabled {
        ChipPaint::DisabledTint
    } else {
        ChipPaint::Token(SemanticToken::OutlineVariant)
    };
    ChipVisualTokens {
        background,
        border,
        content: if selectable_selected {
            SemanticToken::OnSecondaryContainer
        } else if matches!(kind, Md3ChipKind::Assist) {
            // `_ActionChipDefaultsM3.labelStyle` stays `onSurface`; the
            // plain chip (`_ChipDefaultsM3.labelStyle`) uses
            // `onSurfaceVariant` like filter/choice/input chips.
            SemanticToken::OnSurface
        } else {
            SemanticToken::OnSurfaceVariant
        },
        checkmark: if disabled {
            SemanticToken::OnSurface
        } else if is_input {
            if selectable_selected {
                SemanticToken::Primary
            } else {
                SemanticToken::OnSurfaceVariant
            }
        } else if selectable_selected {
            SemanticToken::OnSecondaryContainer
        } else {
            SemanticToken::Primary
        },
    }
}

/// Resolves a [`ChipPaint`] to a concrete colour for `scheme`.
pub(super) fn chip_paint_color(
    paint: ChipPaint,
    scheme: &crate::foundations::color::Md3ColorScheme,
) -> Color {
    match paint {
        ChipPaint::Transparent => Color::NONE,
        ChipPaint::Token(token) => scheme.color(token),
        ChipPaint::DisabledTint => disabled_container_color(scheme),
        ChipPaint::Direct(color) => color,
    }
}

/// Returns the theme-binding role of a [`ChipPaint`], if it has one.
pub(super) const fn chip_paint_token(paint: ChipPaint) -> Option<SemanticToken> {
    match paint {
        ChipPaint::Token(token) => Some(token),
        ChipPaint::Transparent | ChipPaint::DisabledTint | ChipPaint::Direct(_) => None,
    }
}

/// Resolves the painted chip background with widget and theme overrides.
///
/// The widget background property wins, then the concrete theme
/// `selectedColor`/`disabledColor` slots (`_IndividualOverrides`,
/// `chip.dart:1520-1542`), then the theme background property, then the
/// framework row.
///
/// Disabled chips still ignore both background properties: the M3 disabled
/// tint stays unless a concrete disabled/selected theme colour says
/// otherwise.
pub(super) fn resolve_chip_background(
    framework: ChipPaint,
    widget_background: Option<&Md3StateProperty<SemanticToken>>,
    theme_background: Option<&Md3StateProperty<SemanticToken>>,
    theme_selected_color: Option<Color>,
    theme_disabled_color: Option<Color>,
    state: Md3InteractionState,
) -> ChipPaint {
    if state.disabled {
        if state.selected
            && let Some(color) = theme_selected_color
        {
            return ChipPaint::Direct(color);
        }
        if let Some(color) = theme_disabled_color {
            return ChipPaint::Direct(color);
        }
        return framework;
    }
    if let Some(token) = resolve_state_property(widget_background, None, state) {
        return ChipPaint::Token(*token);
    }
    if state.selected
        && let Some(color) = theme_selected_color
    {
        return ChipPaint::Direct(color);
    }
    if let Some(token) = resolve_state_property(None, theme_background, state) {
        return ChipPaint::Token(*token);
    }
    framework
}

/// Returns the chip label padding at text `scale`: Flutter lerps
/// `labelPadding` from 8 dp to 4 dp between scale `1` and `2` and holds it
/// beyond (`chip.dart` `_ChipDefaultsM3.labelPadding`).
pub(super) const fn chip_label_padding_dp(scale: f32) -> f32 {
    let t = if scale <= 1.0 {
        0.0
    } else if scale >= 2.0 {
        1.0
    } else {
        scale - 1.0
    };
    (4.0f32 - 8.0).mul_add(t, 8.0)
}

/// Returns `true` when the chip shows its leading checkmark.
///
/// This is the single formula shared by spawn and repaint (B32). A selected
/// filter, choice, or input chip shows the checkmark, as does any chip whose
/// leading slot is a checkmark (`chip.dart:1876-1888`; the checkmark replaces
/// the avatar/leading slot).
///
/// The host `show_checkmark` override (Flutter `showCheckmark`, resolved
/// widget ?? theme ?? defaults in `chip.dart:1363-1364`) only gates the
/// formula:
///
/// - `Some(false)` suppresses the checkmark, so the avatar/leading icon stays
///   mounted (`chip.dart:1808`, `isDrawingCheckmark`).
/// - `Some(true)` still requires the selection animation to have run, exactly
///   as in Flutter, where the checkmark stays dismissed on an unselected chip.
pub(super) const fn chip_show_checkmark(
    kind: Md3ChipKind,
    leading_is_checkmark: bool,
    selected: bool,
    show_checkmark: Option<bool>,
) -> bool {
    let allowed = match show_checkmark {
        Some(value) => value,
        None => true,
    };
    allowed
        && selected
        && (leading_is_checkmark
            || matches!(
                kind,
                Md3ChipKind::Filter | Md3ChipKind::Choice | Md3ChipKind::Input
            ))
}

#[cfg(test)]
mod tests {
    use super::{ChipPaint, chip_paint_token, chip_show_checkmark, chip_visual_tokens};
    use crate::components::selection::Md3ChipKind;
    use crate::foundations::color::SemanticToken;

    const KINDS: [Md3ChipKind; 6] = [
        Md3ChipKind::Assist,
        Md3ChipKind::Filter,
        Md3ChipKind::Choice,
        Md3ChipKind::Input,
        Md3ChipKind::Suggestion,
        Md3ChipKind::Plain,
    ];

    /// WP-5/Z-19: the public parametrized helpers mirror the framework
    /// paint matrix for every kind × elevated × selected × disabled row.
    #[test]
    fn token_helpers_match_the_framework_matrix() {
        for kind in KINDS {
            for elevated in [false, true] {
                for selected in [false, true] {
                    for disabled in [false, true] {
                        let row = chip_visual_tokens(kind, elevated, selected, disabled);
                        assert_eq!(
                            kind.background_token_for(elevated, selected, disabled),
                            chip_paint_token(row.background),
                            "background {kind:?} elevated={elevated} \
                             selected={selected} disabled={disabled}"
                        );
                        assert_eq!(
                            kind.border_token_for(elevated, selected, disabled),
                            chip_paint_token(row.border),
                            "border {kind:?} elevated={elevated} \
                             selected={selected} disabled={disabled}"
                        );
                    }
                }
            }
        }
    }

    /// WP-5/Z-19 spot rows pinned to the Flutter defaults classes
    /// (`filter_chip.dart:341-390`, `input_chip.dart:299-338`): flat
    /// unselected paints no background and keeps the `outlineVariant`
    /// side; selected paints `secondaryContainer` with no side; elevated
    /// unselected paints `surfaceContainerLow`; input chips ignore the
    /// elevated tier; assist/plain chips are never selectable.
    #[test]
    fn token_helpers_match_flutter_spot_rows() {
        let filter = Md3ChipKind::Filter;
        assert_eq!(filter.background_token_for(false, false, false), None);
        assert_eq!(
            filter.border_token_for(false, false, false),
            Some(SemanticToken::OutlineVariant)
        );
        assert_eq!(
            filter.background_token_for(false, true, false),
            Some(SemanticToken::SecondaryContainer)
        );
        assert_eq!(filter.border_token_for(false, true, false), None);
        assert_eq!(
            filter.background_token_for(true, false, false),
            Some(SemanticToken::SurfaceContainerLow)
        );
        assert_eq!(filter.border_token_for(true, false, false), None);
        // Disabled rows resolve to the 12 % tint, which carries no theme
        // token binding (`ChipPaint::DisabledTint` -> `None`).
        assert_eq!(filter.background_token_for(false, false, true), None);
        assert_eq!(filter.border_token_for(false, false, true), None);
        assert_eq!(filter.background_token_for(false, true, true), None);

        let input = Md3ChipKind::Input;
        assert_eq!(input.background_token_for(false, false, false), None);
        assert_eq!(
            input.background_token_for(true, false, false),
            None,
            "input chips have no elevated variant"
        );
        assert_eq!(
            input.background_token_for(true, true, false),
            Some(SemanticToken::SecondaryContainer)
        );

        for kind in [Md3ChipKind::Assist, Md3ChipKind::Plain] {
            assert_eq!(
                kind.background_token_for(false, true, false),
                None,
                "{kind:?} selected is not selectable"
            );
            assert_eq!(
                kind.border_token_for(false, true, false),
                Some(SemanticToken::OutlineVariant)
            );
        }
        // `ChipPaint` stays the internal matrix currency behind the helpers.
        assert_eq!(
            chip_visual_tokens(filter, false, false, false).background,
            ChipPaint::Transparent
        );
    }

    /// WP-5/Z-11: `showCheckmark=false` suppresses the checkmark (the
    /// avatar stays); no override keeps the selection-gated formula, so an
    /// explicit `true` on an unselected chip still draws nothing.
    #[test]
    fn show_checkmark_override_only_gates_the_formula() {
        for kind in [Md3ChipKind::Filter, Md3ChipKind::Choice, Md3ChipKind::Input] {
            assert!(chip_show_checkmark(kind, false, true, None));
            assert!(!chip_show_checkmark(kind, false, true, Some(false)));
            assert!(!chip_show_checkmark(kind, false, false, None));
            assert!(!chip_show_checkmark(kind, false, false, Some(true)));
        }
        // An explicit checkmark leading slot follows the same gate.
        assert!(chip_show_checkmark(Md3ChipKind::Assist, true, true, None));
        assert!(!chip_show_checkmark(
            Md3ChipKind::Assist,
            true,
            true,
            Some(false)
        ));
        assert!(!chip_show_checkmark(
            Md3ChipKind::Assist,
            false,
            true,
            Some(true)
        ));
        assert!(!chip_show_checkmark(
            Md3ChipKind::Plain,
            false,
            true,
            Some(true)
        ));
    }
}

//! Material Design 3 state-layer opacity tokens and priority resolution.
//!
//! A state layer is a translucent foreground overlay tinted with the widget's
//! `on*` color. Material Design 3 shows at most one state layer at a time;
//! [`StateLayerTokens::opacity_for`] applies the official precedence.
//!
//! The precedence follows Flutter's `ButtonStyle` resolution order
//! (pressed → hovered → focused, `elevated_button.dart:551-560`): a hovered
//! layer (`0.08`) therefore wins over the focused layer (`0.10`) when the
//! pointer rests on a focused widget.
//!
//! The dragged layer (`0.16`) outranks pressed, matching Flutter's
//! `WidgetState.dragged` (`widget_state.dart:187-191`).

use crate::core::interaction::Md3InteractionState;

/// State-layer opacity while a pointer hovers the widget.
pub const HOVER_OPACITY: f32 = 0.08;
/// State-layer opacity while the widget owns keyboard focus.
pub const FOCUS_OPACITY: f32 = 0.10;
/// State-layer opacity while the widget is pressed.
pub const PRESSED_OPACITY: f32 = 0.10;
/// State-layer opacity while the widget is dragged.
pub const DRAGGED_OPACITY: f32 = 0.16;
/// Content opacity of a disabled widget.
pub const DISABLED_CONTENT_OPACITY: f32 = 0.38;
/// Container opacity of a disabled widget.
pub const DISABLED_CONTAINER_OPACITY: f32 = 0.12;

/// Per-surface state-layer alphas fed into [`StateLayerTokens::resolve`].
///
/// The resolver owns the *order* (disabled > dragged > pressed > hovered >
/// focused); callers supply only the *values* their surface kind paints.
/// M3 buttons/FAB use [`Self::M3`] (`0.08`/`0.10`/`0.16`/`0.10`).
///
/// Plain Flutter `InkWell` surfaces use their fade component's hover/focus
/// targets (`0.04`/`0.12` from `ThemeData.hoverColor`/`focusColor`,
/// `theme_data.dart:467-468`) with the pressed/dragged tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StateLayerAlphas {
    /// Alpha while the widget is dragged.
    pub dragged: f32,
    /// Alpha while the widget is pressed.
    pub pressed: f32,
    /// Alpha while the widget is hovered.
    pub hovered: f32,
    /// Alpha while the widget owns keyboard focus.
    pub focused: f32,
}

impl StateLayerAlphas {
    /// The Material Design 3 button/FAB alphas (`0.16`/`0.10`/`0.08`/`0.10`).
    pub const M3: Self = Self {
        dragged: DRAGGED_OPACITY,
        pressed: PRESSED_OPACITY,
        hovered: HOVER_OPACITY,
        focused: FOCUS_OPACITY,
    };

    /// Creates per-surface alphas in priority order: dragged, pressed,
    /// hovered, focused.
    #[must_use]
    pub const fn new(dragged: f32, pressed: f32, hovered: f32, focused: f32) -> Self {
        Self {
            dragged,
            pressed,
            hovered,
            focused,
        }
    }
}

/// Namespace for the Material Design 3 state-layer opacity tokens.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StateLayerTokens;

impl StateLayerTokens {
    /// Hover opacity, `0.08`.
    pub const HOVER: f32 = HOVER_OPACITY;
    /// Focus opacity, `0.10`.
    pub const FOCUS: f32 = FOCUS_OPACITY;
    /// Pressed opacity, `0.10`.
    pub const PRESSED: f32 = PRESSED_OPACITY;
    /// Dragged opacity, `0.16`.
    pub const DRAGGED: f32 = DRAGGED_OPACITY;
    /// Disabled content opacity, `0.38`.
    pub const DISABLED_CONTENT: f32 = DISABLED_CONTENT_OPACITY;
    /// Disabled container opacity, `0.12`.
    pub const DISABLED_CONTAINER: f32 = DISABLED_CONTAINER_OPACITY;

    /// Creates the (zero-sized) token helper.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Resolves the single active state layer for `state` from per-surface
    /// `alphas`.
    ///
    /// This is the one priority definition every paint path delegates to:
    /// disabled (`0.0`, content/container opacity applies instead), then
    /// dragged, pressed, hovered, focused, and finally enabled (`0.0`).
    ///
    /// It mirrors Flutter's `ButtonStyle` overlay resolution
    /// (`elevated_button.dart:548-560`: pressed → hovered → focused, so a
    /// hovered+focused widget paints the hover alpha).
    #[must_use]
    pub const fn resolve(state: &Md3InteractionState, alphas: StateLayerAlphas) -> f32 {
        if state.disabled {
            0.0
        } else if state.dragged {
            alphas.dragged
        } else if state.pressed {
            alphas.pressed
        } else if state.hovered {
            alphas.hovered
        } else if state.focused {
            alphas.focused
        } else {
            0.0
        }
    }

    /// Resolves the M3 button/FAB state layer for `state`.
    ///
    /// Priority: disabled (`0.0`, content/container opacity applies instead),
    /// then dragged (`0.16`), pressed (`0.10`), hovered (`0.08`), focused
    /// (`0.10`), and finally enabled (`0.0`); delegates to [`Self::resolve`]
    /// with [`StateLayerAlphas::M3`].
    #[must_use]
    pub const fn opacity_for(state: &Md3InteractionState) -> f32 {
        Self::resolve(state, StateLayerAlphas::M3)
    }
}

#[cfg(test)]
mod tests {
    use super::{StateLayerAlphas, StateLayerTokens};
    use crate::core::interaction::Md3InteractionState;

    #[test]
    fn token_values_match_m3() {
        assert_eq!(StateLayerTokens::HOVER.to_bits(), 0.08f32.to_bits());
        assert_eq!(StateLayerTokens::FOCUS.to_bits(), 0.10f32.to_bits());
        assert_eq!(StateLayerTokens::PRESSED.to_bits(), 0.10f32.to_bits());
        assert_eq!(StateLayerTokens::DRAGGED.to_bits(), 0.16f32.to_bits());
        assert_eq!(
            StateLayerTokens::DISABLED_CONTENT.to_bits(),
            0.38f32.to_bits()
        );
        assert_eq!(
            StateLayerTokens::DISABLED_CONTAINER.to_bits(),
            0.12f32.to_bits()
        );
    }

    #[test]
    fn priority_prefers_disabled_then_dragged_then_pressed() {
        let mut state = Md3InteractionState {
            hovered: true,
            focused: true,
            pressed: true,
            dragged: true,
            ..Md3InteractionState::default()
        };
        assert_eq!(StateLayerTokens::opacity_for(&state), 0.16);

        state.dragged = false;
        assert_eq!(StateLayerTokens::opacity_for(&state), 0.10);

        state.disabled = true;
        assert_eq!(StateLayerTokens::opacity_for(&state), 0.0);
    }

    #[test]
    fn hover_is_the_lowest_interactive_layer() {
        let state = Md3InteractionState {
            hovered: true,
            ..Md3InteractionState::default()
        };
        assert_eq!(StateLayerTokens::opacity_for(&state), 0.08);
    }

    #[test]
    fn resolve_pins_the_full_priority_matrix_over_all_32_combinations() {
        // Distinct per-surface alphas prove `resolve` dispatches on the
        // single-source priority (disabled > dragged > pressed > hovered >
        // focused, Flutter `elevated_button.dart:548-560`) and returns the
        // caller's values, never baked-in M3 constants.
        let alphas = StateLayerAlphas::new(0.41, 0.31, 0.21, 0.11);
        for bits in 0_u32..32 {
            let state = Md3InteractionState {
                disabled: bits & 0b1_0000 != 0,
                dragged: bits & 0b1000 != 0,
                pressed: bits & 0b0100 != 0,
                hovered: bits & 0b0010 != 0,
                focused: bits & 0b0001 != 0,
                ..Md3InteractionState::default()
            };
            let expected = if state.disabled {
                0.0
            } else if state.dragged {
                alphas.dragged
            } else if state.pressed {
                alphas.pressed
            } else if state.hovered {
                alphas.hovered
            } else if state.focused {
                alphas.focused
            } else {
                0.0
            };
            assert_eq!(
                StateLayerTokens::resolve(&state, alphas).to_bits(),
                expected.to_bits(),
                "combination {bits:05b}"
            );
            // The M3 façade resolves the same combination through `M3`.
            assert_eq!(
                StateLayerTokens::opacity_for(&state).to_bits(),
                StateLayerTokens::resolve(&state, StateLayerAlphas::M3).to_bits(),
                "M3 façade disagrees for combination {bits:05b}"
            );
        }
    }

    #[test]
    fn hover_beats_focus_following_flutter_priority() {
        // Flutter resolves pressed → hovered → focused
        // (`elevated_button.dart:551-560`): a hovered+focused widget paints
        // the 0.08 hover layer, not the 0.10 focus layer.
        let state = Md3InteractionState {
            hovered: true,
            focused: true,
            ..Md3InteractionState::default()
        };
        assert_eq!(StateLayerTokens::opacity_for(&state), 0.08);
    }
}

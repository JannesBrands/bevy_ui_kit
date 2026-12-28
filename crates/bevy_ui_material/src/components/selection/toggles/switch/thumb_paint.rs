//! Switch thumb paint resolvers (md-inputs WP-26-2 split from
//! `switch/mod.rs` for the line limit): the default thumb token per
//! interaction state and the thumb icon/colour at an animated
//! transition progress, mirroring Flutter's `_SwitchDefaultsM3`
//! resolvers and `_SwitchPainter` icon pick.

use super::super::common::{CLOSE_GLYPH, SWITCH_CHECK_GLYPH, TOGGLE_REACTION_RADIUS_DP};
use crate::core::assets::Md3IconId;
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::state_layer::{StateLayerTokens, disabled_color, srgb_matched_alpha};
use bevy::color::{Alpha, Color, Mix};
use bevy::ui::{UiRect, Val};

/// Returns the glyph and icon id of a switch thumb at `checked`.
pub(in crate::components::selection) const fn switch_thumb_icon(
    checked: bool,
) -> (&'static str, Md3IconId) {
    if checked {
        (SWITCH_CHECK_GLYPH, Md3IconId::Check)
    } else {
        (CLOSE_GLYPH, Md3IconId::Close)
    }
}

/// Resolves the M3 thumb-icon colour for the current state.
///
/// `_SwitchConfigM3.iconColor` (`switch_defaults_m3.g.dart:158-188`):
/// selected uses `onPrimaryContainer`, unselected `surfaceContainerHighest`.
/// Disabled uses `onSurface` at 38 % when checked, and
/// `surfaceContainerHighest` at 38 % when unchecked.
pub(in crate::components::selection) fn switch_icon_color(
    scheme: &Md3ColorScheme,
    checked: bool,
    disabled: bool,
) -> Color {
    if disabled {
        if checked {
            disabled_color(scheme, StateLayerTokens::DISABLED_CONTENT)
        } else {
            let fg = scheme.color(SemanticToken::SurfaceContainerHighest);
            fg.with_alpha(srgb_matched_alpha(
                fg,
                scheme.surface,
                StateLayerTokens::DISABLED_CONTENT,
            ))
        }
    } else if checked {
        scheme.color(SemanticToken::OnPrimaryContainer)
    } else {
        scheme.color(SemanticToken::SurfaceContainerHighest)
    }
}

/// Resolves the M3 default thumb token for `checked` under the live
/// interaction (WP-26-2/MAT-16, `_SwitchDefaultsM3.thumbColor` in
/// `switch_defaults_m3.g.dart`).
///
/// The first matching branch wins:
///
/// * disabled: selected `surface`, unselected `onSurface` (both dimmed by the
///   caller's disabled branch),
/// * pressed/hovered/focused: selected `primaryContainer`, unselected
///   `onSurfaceVariant`,
/// * resting: selected `onPrimary`, unselected `outline`.
#[must_use]
pub(in crate::components::selection) const fn switch_default_thumb_token(
    checked: bool,
    interaction: Md3InteractionState,
) -> SemanticToken {
    let reacted = interaction.pressed || interaction.hovered || interaction.focused;
    if interaction.disabled {
        if checked {
            SemanticToken::Surface
        } else {
            SemanticToken::OnSurface
        }
    } else if checked {
        if reacted {
            SemanticToken::PrimaryContainer
        } else {
            SemanticToken::OnPrimary
        }
    } else if reacted {
        SemanticToken::OnSurfaceVariant
    } else {
        SemanticToken::Outline
    }
}

/// Returns the thumb icon at eased transition `progress` (WP-26-2):
/// Flutter's painter picks by the animated position, not the target
/// value (`final Icon? thumbIcon = currentValue < 0.5 ? inactiveIcon
/// : activeIcon`, `switch.dart` in `_SwitchPainter.paint`).
#[must_use]
pub(in crate::components::selection) const fn switch_thumb_icon_for_progress(
    progress: f32,
) -> (&'static str, Md3IconId) {
    switch_thumb_icon(progress >= 0.5)
}

/// Returns the thumb icon colour at eased transition `progress`:
/// Flutter lerps the inactive/active icon colours by the position
/// (`Color.lerp(inactiveIconColor, activeIconColor, currentValue)`,
/// `_SwitchPainter._paintThumbWith`).
pub(in crate::components::selection) fn switch_icon_color_at_progress(
    scheme: &Md3ColorScheme,
    progress: f32,
    disabled: bool,
) -> Color {
    switch_icon_color(scheme, false, disabled).mix(
        &switch_icon_color(scheme, true, disabled),
        progress.clamp(0.0, 1.0),
    )
}

/// Off-state thumb diameter in logical pixels.
///
/// The track is 32 dp tall with a 2 dp outline on each side, leaving a 28 dp
/// content box. Flutter renders a 24 dp thumb when the switch is on and a
/// 16 dp thumb when it is off (`switch_defaults_m3.g.dart:203-215`).
pub(in crate::components::selection) const SWITCH_THUMB_OFF_DP: f32 = 16.0;

/// On-state thumb diameter in logical pixels.
pub(in crate::components::selection) const SWITCH_THUMB_ON_DP: f32 = 24.0;

/// Left inset of an off-state thumb measured from the track's outer edge.
///
/// Flutter's `_computeThumbPaintOffset` (`switch.dart:1716-1730`) seats the
/// thumb centre on the track radius: `trackRadius - thumbRadius = 16 - 8 =
/// 8` dp from the track edge (the vertical centring happens against the
/// same radius, which is why the off centre sits at 16 dp).
pub(in crate::components::selection) const SWITCH_THUMB_OFF_INSET_DP: f32 =
    SWITCH_TRACK_HEIGHT_DP / 2.0 - SWITCH_THUMB_OFF_DP / 2.0;

/// Left inset of an on-state thumb measured from the track's outer edge.
///
/// The on centre sits one track radius in from the right edge
/// (`trackWidth - trackRadius = 36` dp), so a 24 dp thumb starts at
/// `52 - 16 - 12 = 24` dp (`switch.dart:1716-1730`, 300 ms travel).
pub(in crate::components::selection) const SWITCH_THUMB_ON_INSET_DP: f32 =
    SWITCH_TRACK_WIDTH_DP - SWITCH_TRACK_HEIGHT_DP / 2.0 - SWITCH_THUMB_ON_DP / 2.0;

/// Left inset of an off-state thumb that carries a state icon, measured
/// from the track's outer edge.
///
/// With `thumbIcon`, Flutter resolves `thumbRadiusWithIcon` (12 dp) for
/// both states (`switch_defaults_m3.g.dart:143-220`), so the 24 dp thumb
/// centre again sits on the track radius: `16 - 12 = 4` dp from the edge.
pub(in crate::components::selection) const SWITCH_THUMB_ICON_INSET_DP: f32 =
    SWITCH_TRACK_HEIGHT_DP / 2.0 - SWITCH_THUMB_ON_DP / 2.0;

/// Width of the switch content box that precedes the 2 dp borders.
pub(in crate::components::selection) const SWITCH_THUMB_TRACK_CONTENT_DP: f32 = 48.0;

/// Width of the switch track in logical pixels (`trackWidth = 52.0`,
/// `switch_defaults_m3.g.dart:215`).
pub(in crate::components::selection) const SWITCH_TRACK_WIDTH_DP: f32 = 52.0;

/// Width of the padded tap-target wrapper in logical pixels (WP-3/S1).
///
/// Flutter's padded switch box is 60 dp wide (`switch.dart:602-614`:
/// track 52 + 4 dp horizontal padding each side); shrink-wrap keeps
/// the width and only collapses the height to 40 dp.
pub(in crate::components::selection) const SWITCH_ROOT_WIDTH_DP: f32 = 60.0;

/// Left offset of the painted track inside the 60 dp wrapper.
pub(in crate::components::selection) const SWITCH_TRACK_LEFT_DP: f32 =
    (SWITCH_ROOT_WIDTH_DP - SWITCH_TRACK_WIDTH_DP) / 2.0;

/// Pressed thumb size of the transitional rectangle (WP-3/S3,
/// simplified from Flutter's 34×22 `TweenSequence`, `switch.dart:1570`).
pub(in crate::components::selection) const SWITCH_THUMB_PRESSED_WIDTH_DP: f32 = 34.0;
pub(in crate::components::selection) const SWITCH_THUMB_PRESSED_HEIGHT_DP: f32 = 22.0;

/// Height of the switch track in logical pixels (`trackHeight = 32.0`,
/// `switch_defaults_m3.g.dart:213`).
pub(in crate::components::selection) const SWITCH_TRACK_HEIGHT_DP: f32 = 32.0;

/// Returns the thumb diameter at eased transition `progress` in `0.0..=1.0`.
///
/// A thumb that carries a state icon keeps the 24 dp icon size in both
/// positions (`thumbRadiusWithIcon`, `switch_defaults_m3.g.dart:143-220`);
/// without icons it grows from 16 dp to 24 dp as Flutter does
/// (`switch_defaults_m3.g.dart:203-215`).
pub(in crate::components::selection) fn switch_thumb_diameter(
    progress: f32,
    show_icons: bool,
) -> f32 {
    if show_icons {
        return SWITCH_THUMB_ON_DP;
    }
    // The progress is deliberately not clamped: the M3 position curve is
    // `Curves.easeOutBack` (`switch.dart:800`), which overshoots past `1.0`
    // (to about `1.09`), and Flutter paints that overshoot directly.
    (SWITCH_THUMB_ON_DP - SWITCH_THUMB_OFF_DP).mul_add(progress, SWITCH_THUMB_OFF_DP)
}

/// Returns the `(width, height)` of the transitional thumb rectangle
/// at eased `progress`/`press` (WP-3/S3 simplified): resting thumbs
/// are square, pressed thumbs interpolate toward 34×22.
pub(in crate::components::selection) fn switch_pressed_size(
    progress: f32,
    show_icons: bool,
    press: f32,
) -> (f32, f32) {
    let resting = switch_thumb_diameter(progress, show_icons);
    if show_icons {
        return (resting, resting);
    }
    let press = press.clamp(0.0, 1.0);
    (
        (SWITCH_THUMB_PRESSED_WIDTH_DP - resting).mul_add(press, resting),
        (SWITCH_THUMB_PRESSED_HEIGHT_DP - resting).mul_add(press, resting),
    )
}

/// Returns the thumb margins at eased transition `progress` in `0.0..=1.0`.
///
/// The horizontal travel lives in `margin.left` while the track keeps
/// `justify_content: FlexStart`; that lets the transition system animate both
/// the thumb size and its position along the track instead of snapping to the
/// end alignment on the first frame.
pub(in crate::components::selection) fn switch_thumb_margin(
    progress: f32,
    show_icons: bool,
    rtl: bool,
) -> UiRect {
    // Unclamped on purpose: the `easeOutBack` overshoot carries the thumb
    // past its resting inset before settling (`switch.dart:800`).
    let diameter = switch_thumb_diameter(progress, show_icons);
    let vertical = (28.0 - diameter) / 2.0;
    let off_inset = if show_icons {
        SWITCH_THUMB_ICON_INSET_DP
    } else {
        SWITCH_THUMB_OFF_INSET_DP
    };
    // WP-3/S1: insets are measured from the track's left border, which
    // sits `SWITCH_TRACK_LEFT_DP` inside the 60 dp wrapper root.
    let inset = (SWITCH_THUMB_ON_INSET_DP - off_inset).mul_add(progress, off_inset);
    // WP-13/X3: under RTL the travel mirrors — the inset is measured
    // from the track's right border instead, so checked sits at the
    // leading (right) edge. The root stays physical; only the margin
    // flips sides.
    let left = if rtl {
        SWITCH_TRACK_LEFT_DP + SWITCH_TRACK_WIDTH_DP - inset - diameter
    } else {
        SWITCH_TRACK_LEFT_DP + inset
    };
    UiRect {
        left: Val::Px(left),
        top: Val::Px(vertical),
        bottom: Val::Px(vertical),
        right: Val::Px(vertical),
    }
}

/// Returns the thumb margins for the current press reaction.
///
/// Flutter keeps the thumb centre fixed and grows it to 28 dp while pressed, so
/// the pressed margin is derived from the resting centre instead of snapping to
/// the track edge. `press` is the eased 100 ms reaction progress, so at
/// `press == 0.0` this returns exactly the resting margin.
pub(in crate::components::selection) fn switch_thumb_margin_for(
    progress: f32,
    show_icons: bool,
    press: f32,
    rtl: bool,
) -> UiRect {
    let resting = switch_thumb_margin(progress, show_icons, rtl);
    let resting_diameter = switch_thumb_diameter(progress, show_icons);
    let (pressed_width, pressed_height) = switch_pressed_size(progress, show_icons, press);
    let left = match resting.left {
        Val::Px(left) => left,
        _ => 0.0,
    };
    let center = left + resting_diameter / 2.0;
    let pressed_left = (center - pressed_width / 2.0).clamp(
        SWITCH_TRACK_LEFT_DP,
        SWITCH_TRACK_LEFT_DP + (SWITCH_THUMB_TRACK_CONTENT_DP - pressed_width).max(0.0),
    );
    let vertical = (28.0 - pressed_height) / 2.0;
    UiRect {
        left: Val::Px(pressed_left),
        top: Val::Px(vertical),
        bottom: Val::Px(vertical),
        right: Val::Px(vertical),
    }
}

/// Returns the reaction disc's `left` offset for a thumb at eased
/// `progress`, measured from the root's left edge.
///
/// Flutter centres the radial reaction on the thumb centre
/// (`switch.dart` `radialReactionOrigin`, thumb paint offset plus half
/// the thumb size), so the Ø40 dp disc follows the thumb travel; the
/// centre is the resting centre for the current margins/diameter pair.
pub(in crate::components::selection) fn switch_disc_left(margin: UiRect, diameter: f32) -> f32 {
    let left = match margin.left {
        Val::Px(left) => left,
        _ => 0.0,
    };
    left + diameter / 2.0 - TOGGLE_REACTION_RADIUS_DP
}

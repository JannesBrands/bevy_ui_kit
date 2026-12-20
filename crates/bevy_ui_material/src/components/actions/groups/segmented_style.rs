//! Segmented-button expansion insets and flat group style overrides.
//!
//! The types here mirror the two Flutter inputs WP-8 adds to
//! `SegmentedButton`: `expandedInsets` (`segmented_button.dart:141,211-216`,
//! applied as `Padding` around the render widget at `:693` with
//! `isExpanded: expandedInsets != null` at `:701`) and the colour subset of
//! `SegmentedButton.styleFrom` / `ButtonStyle` that the M3 defaults resolve
//! per segment state (`:282-356`, defaults at `:1100-1220`). Both stay flat
//! `Copy` spec data — no `WidgetStateProperty` resolvers — matching the
//! crate's `Md3ButtonStyle` convention.

use bevy::color::Alpha;
use bevy::prelude::{Color, UiRect, Val};

use crate::core::interaction::Md3InteractionState;
use crate::foundations::button_style::Md3ButtonStyle;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::state_layer::DISABLED_CONTAINER_OPACITY;
use crate::foundations::state_property::Md3StateProperty;
use crate::foundations::typography::TypeScaleToken;

/// Per-side expansion insets of an expanded segmented button, in logical
/// pixels (Flutter `expandedInsets`, `segmented_button.dart:211-216`).
///
/// `Some` insets — even [`Self::ZERO`] — make the group expanded: the root
/// takes the parent's size and the segments divide it equally
/// (`_RenderSegmentedButton._calculateHorizontalChildSize` with
/// `_isExpanded`, `segmented_button.dart:950-970`). The insets are the
/// padding between the root edge and the painted pill, applied on top of
/// the 1 dp group-outline inset, exactly like Flutter's `Padding` wrapper
/// around the render widget (`:693`). Each value is the inset on *both*
/// sides of its axis (Flutter `EdgeInsets.symmetric` semantics); asymmetric
/// Flutter insets have no counterpart here.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3ExpandedInsets {
    /// Inset on each horizontal side (left and right), in logical pixels.
    pub horizontal_dp: f32,
    /// Inset on each vertical side (top and bottom), in logical pixels.
    pub vertical_dp: f32,
}

impl Md3ExpandedInsets {
    /// Zero insets on every side (Flutter `EdgeInsets.zero`): expanded,
    /// but with no extra padding around the pill.
    pub const ZERO: Self = Self {
        horizontal_dp: 0.0,
        vertical_dp: 0.0,
    };

    /// Creates insets with separate horizontal and vertical per-side values.
    #[must_use]
    pub const fn new(horizontal_dp: f32, vertical_dp: f32) -> Self {
        Self {
            horizontal_dp,
            vertical_dp,
        }
    }

    /// Creates the same inset on all four sides (Flutter `EdgeInsets.all`).
    #[must_use]
    pub const fn all(value: f32) -> Self {
        Self {
            horizontal_dp: value,
            vertical_dp: value,
        }
    }

    /// Returns the insets with non-finite or negative sides clamped to
    /// `0.0`: a `Padding` widget cannot deflate constraints below zero, so
    /// spawn sanitises instead of propagating layout poison.
    #[must_use]
    pub const fn sanitized(self) -> Self {
        Self {
            horizontal_dp: sanitize_inset(self.horizontal_dp),
            vertical_dp: sanitize_inset(self.vertical_dp),
        }
    }

    /// Root padding for an expanded group: the 1 dp group-outline inset on
    /// the main axis plus these insets on every side.
    pub(super) fn root_padding(self, vertical: bool) -> UiRect {
        let insets = self.sanitized();
        if vertical {
            UiRect::new(
                Val::Px(insets.horizontal_dp),
                Val::Px(insets.horizontal_dp),
                Val::Px(insets.vertical_dp + 1.0),
                Val::Px(insets.vertical_dp + 1.0),
            )
        } else {
            UiRect::new(
                Val::Px(insets.horizontal_dp + 1.0),
                Val::Px(insets.horizontal_dp + 1.0),
                Val::Px(insets.vertical_dp),
                Val::Px(insets.vertical_dp),
            )
        }
    }
}

/// Clamps one inset side at `0.0`; non-finite values become `0.0`.
const fn sanitize_inset(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Flat style overrides for a segmented group (Flutter
/// `SegmentedButton.styleFrom` colour parameters, `segmented_button.dart:282-356`,
/// plus the `enableFeedback` gate of WP-25-5).
///
/// Every field is `None` by default, which keeps the M3 default palette:
/// selected segments paint `secondaryContainer` with `onSecondaryContainer`
/// content, unselected segments are transparent with `onSurface` content,
/// and the group outline plus dividers use `outline` (`_SegmentedButtonDefaultsM3`,
/// `:1100-1220`). A `Some` colour is a spawn-time snapshot like every other
/// explicit colour in this crate: it replaces the theme-token mirror on the
/// surfaces it paints, so later theme changes do not rewrite it. The
/// disabled paintings (12 % container / 38 % content tints, transparent
/// disabled fill) are never overridden.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Md3SegmentedStyle {
    /// Fill of a selected segment (Flutter `selectedBackgroundColor`).
    pub selected_container_color: Option<Color>,
    /// Fill of an unselected segment (Flutter `ButtonStyle.backgroundColor`
    /// resolved unselected; `None` keeps the transparent M3 default,
    /// WP-24-6).
    pub unselected_container_color: Option<Color>,
    /// Label/icon colour of a selected segment
    /// (Flutter `selectedForegroundColor`).
    pub selected_content_color: Option<Color>,
    /// Label/icon colour of an unselected segment
    /// (Flutter `foregroundColor`).
    pub unselected_content_color: Option<Color>,
    /// Group outline and segment dividers (Flutter `side` colour).
    pub border_color: Option<Color>,
    /// Leading-slot glyph edge length in logical pixels
    /// (`ButtonStyle.iconSize`, WP-24-6); `None` keeps the 18 dp
    /// default, non-finite/negative values fall back at spawn.
    pub icon_size_dp: Option<f32>,
    /// Label type scale (`ButtonStyle.textStyle`, WP-24-6); `None`
    /// keeps `labelLarge`.
    pub text_style: Option<TypeScaleToken>,
    /// Segment content padding `[start, top, end, bottom]` in
    /// logical pixels (`ButtonStyle.padding`, WP-24-6); `None`
    /// keeps the scaled `TextButton` stages.
    pub padding_dp: Option<[f32; 4]>,
    /// Activation feedback gate (`ButtonStyle.enableFeedback`,
    /// WP-25-5/B16): `Some(false)` suppresses the foundation
    /// `FeedbackRequested` trigger on segment activation and long
    /// press; `None` keeps Flutter's enabled default. Flutter
    /// carries the style value into every segment
    /// (`segmented_button.dart:546`), so one group-level field
    /// covers the whole group.
    pub enable_feedback: Option<bool>,
    /// Per-state mouse cursor (`ButtonStyle.mouseCursor`,
    /// `segmented_button.dart:542`): published as an
    /// [`Md3MouseCursor`](crate::core::interaction::Md3MouseCursor) on every
    /// segment cell so the backend resolves it before the adaptive
    /// clickable default.
    pub mouse_cursor: Option<Md3StateProperty<bevy_ui_foundation::MouseCursor>>,
}

impl Md3SegmentedStyle {
    /// Creates an empty style (all M3 defaults).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            selected_container_color: None,
            unselected_container_color: None,
            selected_content_color: None,
            unselected_content_color: None,
            border_color: None,
            icon_size_dp: None,
            text_style: None,
            padding_dp: None,
            enable_feedback: None,
            mouse_cursor: None,
        }
    }

    /// Returns `true` when no override is set (pure M3 defaults).
    #[must_use]
    pub const fn is_default(self) -> bool {
        self.selected_container_color.is_none()
            && self.unselected_container_color.is_none()
            && self.selected_content_color.is_none()
            && self.unselected_content_color.is_none()
            && self.border_color.is_none()
            && self.icon_size_dp.is_none()
            && self.text_style.is_none()
            && self.padding_dp.is_none()
            && self.enable_feedback.is_none()
            && self.mouse_cursor.is_none()
    }

    /// Sanitised icon edge length: the override when finite and
    /// non-negative, else the 18 dp segmented default.
    #[must_use]
    pub const fn icon_size(self) -> f32 {
        match self.icon_size_dp {
            Some(size) if size.is_finite() && size >= 0.0 => size,
            _ => super::segmented::SEGMENTED_ICON_DP,
        }
    }

    /// Label type scale: the override, else `labelLarge`.
    #[must_use]
    pub const fn label_token(self) -> TypeScaleToken {
        match self.text_style {
            Some(token) => token,
            None => TypeScaleToken::LabelLarge,
        }
    }

    /// Fills still-unset slots from a `ButtonStyle` (WP-24-6/B02's
    /// segmented-theme mapping): background/foreground resolve per
    /// selection state (a constant property therefore paints both
    /// states, exactly like Flutter's merged style resolver —
    /// `segmented_button.dart` defaults at `:1100-1220`), the side
    /// colour fills the border, and padding/icon-size/text-style
    /// fill the geometry slots. Explicit widget style fields win.
    #[must_use]
    pub fn filled_from_button_style(self, style: &Md3ButtonStyle) -> Self {
        // `spawn_state` is crate-private to the button style; the
        // segmented states resolve directly here.
        let selected_state = Md3InteractionState {
            selected: true,
            ..Md3InteractionState::new()
        };
        let unselected_state = Md3InteractionState::new();
        Self {
            selected_container_color: self
                .selected_container_color
                .or_else(|| style.background_for(selected_state)),
            unselected_container_color: self
                .unselected_container_color
                .or_else(|| style.background_for(unselected_state)),
            selected_content_color: self
                .selected_content_color
                .or_else(|| style.foreground_for(selected_state)),
            unselected_content_color: self
                .unselected_content_color
                .or_else(|| style.foreground_for(unselected_state)),
            // WP-31/BTN-02: the per-state side resolves at the
            // unselected state (legacy flat colour is its fallback).
            border_color: self
                .border_color
                .or_else(|| style.side_color_for(unselected_state)),
            icon_size_dp: self
                .icon_size_dp
                .or_else(|| style.icon_size_for(unselected_state)),
            text_style: self
                .text_style
                .or_else(|| style.text_style_for(unselected_state)),
            padding_dp: self
                .padding_dp
                .or_else(|| style.padding_for(unselected_state)),
            enable_feedback: self.enable_feedback.or(style.enable_feedback),
            mouse_cursor: self.mouse_cursor.or(style.mouse_cursor),
        }
    }

    /// Resolved fill of a segment in the given selection state: the
    /// selected override, else `secondaryContainer` while selected and
    /// transparent while unselected.
    pub(super) fn selected_container(&self, scheme: &Md3ColorScheme) -> Color {
        self.selected_container_color
            .unwrap_or_else(|| scheme.color(SemanticToken::SecondaryContainer))
    }

    /// The explicit container override for a selection state, when
    /// the host set one (WP-24-6: unselected segments paint their
    /// override instead of staying transparent).
    pub(super) const fn container_override(&self, selected: bool) -> Option<Color> {
        if selected {
            self.selected_container_color
        } else {
            self.unselected_container_color
        }
    }

    /// Resolved content colour for a selection state: the per-state
    /// override, else the M3 `onSecondaryContainer`/`onSurface` role.
    pub(super) fn content_color(&self, scheme: &Md3ColorScheme, selected: bool) -> Color {
        self.content_override(selected).unwrap_or_else(|| {
            scheme.color(if selected {
                SemanticToken::OnSecondaryContainer
            } else {
                SemanticToken::OnSurface
            })
        })
    }

    /// The explicit content override for a selection state, if set.
    pub(super) const fn content_override(&self, selected: bool) -> Option<Color> {
        if selected {
            self.selected_content_color
        } else {
            self.unselected_content_color
        }
    }

    /// Resolved enabled border colour: the explicit override, else the M3
    /// `outline` role.
    pub(super) fn enabled_border(&self, scheme: &Md3ColorScheme) -> Color {
        self.border_color
            .unwrap_or_else(|| scheme.color(SemanticToken::Outline))
    }

    /// Resolved border colour for the group outline: the enabled role
    /// normally, the disabled `onSurface` 12 % tint for a disabled group.
    pub(super) fn group_border(&self, scheme: &Md3ColorScheme, disabled: bool) -> Color {
        if disabled {
            scheme.on_surface.with_alpha(DISABLED_CONTAINER_OPACITY)
        } else {
            self.enabled_border(scheme)
        }
    }

    /// Returns `true` when the host border override paints the enabled
    /// outline (and therefore suppresses the `outline` theme mirror).
    #[must_use]
    pub const fn has_explicit_border(self) -> bool {
        self.border_color.is_some()
    }
}

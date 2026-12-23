//! Text-field variant/filled and decoration-metric setters (split from
//! `text_field.rs` for the line limit, WP-24-5/WP-29-1).

use bevy::color::Color;
use bevy::ui::UiRect;

use super::{Md3TextField, Md3TextFieldVariant};

impl Md3TextField {
    /// Selects the filled or outlined container style.
    #[must_use]
    pub const fn variant(mut self, variant: Md3TextFieldVariant) -> Self {
        self.state.variant = variant;
        self
    }

    /// Sets the independent `filled` flag (WP-4/T1), overriding the
    /// variant-derived value.
    #[must_use]
    pub const fn filled(mut self, filled: bool) -> Self {
        self.state.filled_override = Some(filled);
        self
    }

    /// Uses the dense decoration metrics (WP-4/T2).
    #[must_use]
    pub const fn is_dense(mut self, dense: bool) -> Self {
        self.is_dense = dense;
        self
    }

    /// Collapses the decoration padding and minimum height (WP-4/T2).
    #[must_use]
    pub const fn is_collapsed(mut self, collapsed: bool) -> Self {
        self.is_collapsed = collapsed;
        self
    }

    /// Overrides the content padding table (WP-4/T2).
    #[must_use]
    pub const fn content_padding(mut self, padding: UiRect) -> Self {
        self.content_padding = Some(padding);
        self
    }

    /// Sets the shell minimum width in logical pixels (WP-4/T2).
    #[must_use]
    pub const fn min_width(mut self, width_dp: f32) -> Self {
        if width_dp.is_finite() && width_dp >= 0.0 {
            self.min_width_dp = Some(width_dp);
        }
        self
    }

    /// Sets the shell maximum width in logical pixels (WP-4/T2).
    #[must_use]
    pub const fn max_width(mut self, width_dp: f32) -> Self {
        if width_dp.is_finite() && width_dp >= 0.0 {
            self.max_width_dp = Some(width_dp);
        }
        self
    }

    /// Sets the caret width in device-independent pixels.
    ///
    /// Flutter's `TextField.cursorWidth` defaults to `2.0`; non-finite or
    /// negative values keep the default.
    #[must_use]
    pub const fn cursor_width(mut self, width_dp: f32) -> Self {
        if width_dp.is_finite() && width_dp >= 0.0 {
            self.cursor_width_dp = width_dp;
        }
        self
    }

    /// Sets the caret corner radius in device-independent pixels.
    ///
    /// Flutter derives `cursorRadius` from the caret width by default; the
    /// crate paints a `1 dp` rounded rule.
    #[must_use]
    pub const fn cursor_radius(mut self, radius_dp: f32) -> Self {
        if radius_dp.is_finite() && radius_dp >= 0.0 {
            self.cursor_radius_dp = radius_dp;
        }
        self
    }

    /// Overrides the caret colour.
    ///
    /// Without an override the caret paints
    /// [`crate::foundations::color::SemanticToken::Primary`]. An
    /// explicit colour detaches the caret from the theme binding so the
    /// override survives the colour sync.
    #[must_use]
    pub const fn cursor_color(mut self, color: Color) -> Self {
        self.state.cursor_color = Some(color);
        self
    }
}

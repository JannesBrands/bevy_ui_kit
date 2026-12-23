//! Switch builder colour/theme setters (WP-24-5 split from
//! `switch.rs` for the line limit).

use super::Md3Switch;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_property::{Md3StateProperty, Md3SwitchThemeData};

impl Md3Switch {
    /// Sets the track colour per interaction state (WP-2).
    ///
    /// Mirrors Flutter's `Switch.trackColor` `WidgetStateProperty`
    /// (`switch.dart:961-1073`); resolved once at spawn.
    #[must_use]
    pub const fn track_color(mut self, track_color: Md3StateProperty<SemanticToken>) -> Self {
        self.track_color = Some(track_color);
        self
    }

    /// Sets the thumb colour per interaction state (WP-2).
    #[must_use]
    pub const fn thumb_color(mut self, thumb_color: Md3StateProperty<SemanticToken>) -> Self {
        self.thumb_color = Some(thumb_color);
        self
    }

    /// Sets the thumb shadow elevation in dp (WP-27-1/MAT-16).
    ///
    /// Mirrors Flutter's internal `_SwitchConfig.thumbShadow`
    /// (`switch.dart:2373`), resolved at spawn over the theme slot below the
    /// widget parameter. `0.0` paints no shadow and is the M3 default;
    /// non-finite or negative input keeps the current value.
    #[must_use]
    pub fn thumb_shadow_elevation_dp(mut self, elevation_dp: f32) -> Self {
        if elevation_dp.is_finite() && elevation_dp >= 0.0 {
            self.thumb_shadow_elevation_dp = Some(elevation_dp);
        }
        self
    }

    /// Sets the track outline width in logical pixels.
    ///
    /// Mirrors `Switch.trackOutlineWidth`; the M3 default is 2 dp and a checked
    /// switch paints a transparent outline (`switch_defaults_m3.g.dart`).
    #[must_use]
    pub fn outline_width(mut self, width_dp: f32) -> Self {
        if width_dp.is_finite() && width_dp >= 0.0 {
            self.outline_width_dp = Some(width_dp);
        }
        self
    }

    /// Sets the component-theme overrides (`SwitchThemeData`,
    /// WP-24-5) resolved under the widget `track_color`/
    /// `thumb_color`/`outline_width` parameters and over
    /// `Md3Theme::switch_theme`, per interaction state.
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3SwitchThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }
    /// Sets the accessible label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

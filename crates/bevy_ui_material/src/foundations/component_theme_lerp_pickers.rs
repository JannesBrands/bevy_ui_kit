//! Picker/slider/component `ThemeData.lerp` counterparts split out
//! of `component_theme_lerp.rs` for the loc limit (WP-31).
//!
//! Covers the date/time picker themes (WP-31/THEME-03), the
//! action-icon theme (WP-31/THEME-01), and the slider theme. The
//! continuous/discrete split rules live in the parent module's docs.

use super::component_theme_lerp::{
    Md3ComponentThemeLerp, opt_color, opt_discrete, opt_elevation, opt_f32, opt_shape,
    opt_state_token,
};
use super::component_themes_more::{Md3DatePickerThemeData, Md3TimePickerThemeData};
use super::state_property::Md3SliderThemeData;
use super::theme::Md3ActionIconThemeData;

impl Md3ComponentThemeLerp for Md3SliderThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        Self {
            track_height_dp: opt_f32(self.track_height_dp, other.track_height_dp, t),
            thumb_size_dp: opt_discrete(self.thumb_size_dp, other.thumb_size_dp, t),
            min_thumb_separation_dp: opt_f32(
                self.min_thumb_separation_dp,
                other.min_thumb_separation_dp,
                t,
            ),
            track_gap_dp: opt_f32(self.track_gap_dp, other.track_gap_dp, t),
            thumb_shape: opt_shape(self.thumb_shape, other.thumb_shape, t),
            track_shape: opt_shape(self.track_shape, other.track_shape, t),
            tick_mark_shape: opt_shape(self.tick_mark_shape, other.tick_mark_shape, t),
            overlay_shape: opt_shape(self.overlay_shape, other.overlay_shape, t),
            value_indicator_shape: opt_shape(
                self.value_indicator_shape,
                other.value_indicator_shape,
                t,
            ),
            range_thumb_shape: opt_shape(self.range_thumb_shape, other.range_thumb_shape, t),
            range_track_shape: opt_shape(self.range_track_shape, other.range_track_shape, t),
            range_tick_mark_shape: opt_shape(
                self.range_tick_mark_shape,
                other.range_tick_mark_shape,
                t,
            ),
            range_value_indicator_shape: opt_shape(
                self.range_value_indicator_shape,
                other.range_value_indicator_shape,
                t,
            ),
            active_track_color: opt_state_token(
                self.active_track_color,
                other.active_track_color,
                t,
            ),
            inactive_track_color: opt_state_token(
                self.inactive_track_color,
                other.inactive_track_color,
                t,
            ),
            secondary_active_track_color: opt_state_token(
                self.secondary_active_track_color,
                other.secondary_active_track_color,
                t,
            ),
            disabled_active_track_color: opt_state_token(
                self.disabled_active_track_color,
                other.disabled_active_track_color,
                t,
            ),
            disabled_secondary_active_track_color: opt_state_token(
                self.disabled_secondary_active_track_color,
                other.disabled_secondary_active_track_color,
                t,
            ),
            disabled_inactive_track_color: opt_state_token(
                self.disabled_inactive_track_color,
                other.disabled_inactive_track_color,
                t,
            ),
            active_tick_mark_color: opt_state_token(
                self.active_tick_mark_color,
                other.active_tick_mark_color,
                t,
            ),
            inactive_tick_mark_color: opt_state_token(
                self.inactive_tick_mark_color,
                other.inactive_tick_mark_color,
                t,
            ),
            disabled_active_tick_mark_color: opt_state_token(
                self.disabled_active_tick_mark_color,
                other.disabled_active_tick_mark_color,
                t,
            ),
            disabled_inactive_tick_mark_color: opt_state_token(
                self.disabled_inactive_tick_mark_color,
                other.disabled_inactive_tick_mark_color,
                t,
            ),
            thumb_color: opt_state_token(self.thumb_color, other.thumb_color, t),
            disabled_thumb_color: opt_state_token(
                self.disabled_thumb_color,
                other.disabled_thumb_color,
                t,
            ),
            overlay_color: opt_state_token(self.overlay_color, other.overlay_color, t),
            value_indicator_color: opt_state_token(
                self.value_indicator_color,
                other.value_indicator_color,
                t,
            ),
            value_indicator_stroke_color: opt_state_token(
                self.value_indicator_stroke_color,
                other.value_indicator_stroke_color,
                t,
            ),
            padding: opt_discrete(self.padding, other.padding, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3DatePickerThemeData {
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive field-by-field picker theme lerp (one slot per field)"
    )]
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        // WP-31/THEME-03: token/style slots flip at the midpoint,
        // concrete colours/doubles/shapes blend (the module rule).
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            shape: opt_shape(self.shape, other.shape, t),
            shadow_color: opt_color(self.shadow_color, other.shadow_color, t),
            surface_tint_color: opt_color(self.surface_tint_color, other.surface_tint_color, t),
            header_background_color: opt_discrete(
                self.header_background_color,
                other.header_background_color,
                t,
            ),
            header_foreground_color: opt_discrete(
                self.header_foreground_color,
                other.header_foreground_color,
                t,
            ),
            sub_header_foreground_color: opt_discrete(
                self.sub_header_foreground_color,
                other.sub_header_foreground_color,
                t,
            ),
            header_headline_style: opt_discrete(
                self.header_headline_style,
                other.header_headline_style,
                t,
            ),
            header_help_style: opt_discrete(self.header_help_style, other.header_help_style, t),
            weekday_style: opt_discrete(self.weekday_style, other.weekday_style, t),
            weekday_foreground_color: opt_discrete(
                self.weekday_foreground_color,
                other.weekday_foreground_color,
                t,
            ),
            day_style: opt_discrete(self.day_style, other.day_style, t),
            day_foreground_color: opt_discrete(
                self.day_foreground_color,
                other.day_foreground_color,
                t,
            ),
            day_background_color: opt_discrete(
                self.day_background_color,
                other.day_background_color,
                t,
            ),
            selected_day_background_color: opt_discrete(
                self.selected_day_background_color,
                other.selected_day_background_color,
                t,
            ),
            selected_day_foreground_color: opt_discrete(
                self.selected_day_foreground_color,
                other.selected_day_foreground_color,
                t,
            ),
            today_foreground_color: opt_discrete(
                self.today_foreground_color,
                other.today_foreground_color,
                t,
            ),
            today_background_color: opt_discrete(
                self.today_background_color,
                other.today_background_color,
                t,
            ),
            today_border_color: opt_discrete(self.today_border_color, other.today_border_color, t),
            today_border_width_dp: opt_f32(
                self.today_border_width_dp,
                other.today_border_width_dp,
                t,
            ),
            range_selection_background_color: opt_discrete(
                self.range_selection_background_color,
                other.range_selection_background_color,
                t,
            ),
            range_selection_foreground_color: opt_discrete(
                self.range_selection_foreground_color,
                other.range_selection_foreground_color,
                t,
            ),
            disabled_day_foreground_color: opt_discrete(
                self.disabled_day_foreground_color,
                other.disabled_day_foreground_color,
                t,
            ),
            year_style: opt_discrete(self.year_style, other.year_style, t),
            year_foreground_color: opt_discrete(
                self.year_foreground_color,
                other.year_foreground_color,
                t,
            ),
            selected_year_foreground_color: opt_discrete(
                self.selected_year_foreground_color,
                other.selected_year_foreground_color,
                t,
            ),
            divider_color: opt_discrete(self.divider_color, other.divider_color, t),
            cancel_button_foreground_color: opt_discrete(
                self.cancel_button_foreground_color,
                other.cancel_button_foreground_color,
                t,
            ),
            confirm_button_foreground_color: opt_discrete(
                self.confirm_button_foreground_color,
                other.confirm_button_foreground_color,
                t,
            ),
        }
    }
}

impl Md3ComponentThemeLerp for Md3ActionIconThemeData {
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        // WP-31/THEME-01: icon ids are discrete (Flutter's builders
        // flip at the midpoint in `ThemeData.lerp`).
        Self {
            back_icon: opt_discrete(self.back_icon, other.back_icon, t),
            close_icon: opt_discrete(self.close_icon, other.close_icon, t),
            drawer_icon: opt_discrete(self.drawer_icon, other.drawer_icon, t),
            end_drawer_icon: opt_discrete(self.end_drawer_icon, other.end_drawer_icon, t),
        }
    }
}

impl Md3ComponentThemeLerp for Md3TimePickerThemeData {
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive field-by-field picker theme lerp (one slot per field)"
    )]
    fn lerp_theme(self, other: Self, t: f32) -> Self {
        // WP-31/THEME-03: token/style slots flip at the midpoint,
        // concrete colours/shapes blend (the module rule).
        Self {
            background_color: opt_discrete(self.background_color, other.background_color, t),
            elevation: opt_elevation(self.elevation, other.elevation, t),
            shape: opt_shape(self.shape, other.shape, t),
            shadow_color: opt_color(self.shadow_color, other.shadow_color, t),
            surface_tint_color: opt_color(self.surface_tint_color, other.surface_tint_color, t),
            help_text_foreground_color: opt_discrete(
                self.help_text_foreground_color,
                other.help_text_foreground_color,
                t,
            ),
            help_text_style: opt_discrete(self.help_text_style, other.help_text_style, t),
            dial_background_color: opt_discrete(
                self.dial_background_color,
                other.dial_background_color,
                t,
            ),
            dial_hand_color: opt_discrete(self.dial_hand_color, other.dial_hand_color, t),
            dial_text_color: opt_discrete(self.dial_text_color, other.dial_text_color, t),
            selected_dial_text_color: opt_discrete(
                self.selected_dial_text_color,
                other.selected_dial_text_color,
                t,
            ),
            selected_dial_background_color: opt_discrete(
                self.selected_dial_background_color,
                other.selected_dial_background_color,
                t,
            ),
            dial_text_style: opt_discrete(self.dial_text_style, other.dial_text_style, t),
            hour_minute_background_color: opt_discrete(
                self.hour_minute_background_color,
                other.hour_minute_background_color,
                t,
            ),
            hour_minute_inactive_background_color: opt_discrete(
                self.hour_minute_inactive_background_color,
                other.hour_minute_inactive_background_color,
                t,
            ),
            hour_minute_selected_text_color: opt_discrete(
                self.hour_minute_selected_text_color,
                other.hour_minute_selected_text_color,
                t,
            ),
            hour_minute_text_color: opt_discrete(
                self.hour_minute_text_color,
                other.hour_minute_text_color,
                t,
            ),
            hour_minute_text_style: opt_discrete(
                self.hour_minute_text_style,
                other.hour_minute_text_style,
                t,
            ),
            hour_minute_shape: opt_shape(self.hour_minute_shape, other.hour_minute_shape, t),
            day_period_background_color: opt_discrete(
                self.day_period_background_color,
                other.day_period_background_color,
                t,
            ),
            selected_day_period_background_color: opt_discrete(
                self.selected_day_period_background_color,
                other.selected_day_period_background_color,
                t,
            ),
            day_period_text_color: opt_discrete(
                self.day_period_text_color,
                other.day_period_text_color,
                t,
            ),
            selected_day_period_text_color: opt_discrete(
                self.selected_day_period_text_color,
                other.selected_day_period_text_color,
                t,
            ),
            period_badge_text_color: opt_discrete(
                self.period_badge_text_color,
                other.period_badge_text_color,
                t,
            ),
            day_period_shape: opt_shape(self.day_period_shape, other.day_period_shape, t),
            entry_mode_icon_color: opt_discrete(
                self.entry_mode_icon_color,
                other.entry_mode_icon_color,
                t,
            ),
            time_selector_separator_color: opt_discrete(
                self.time_selector_separator_color,
                other.time_selector_separator_color,
                t,
            ),
            time_selector_separator_style: opt_discrete(
                self.time_selector_separator_style,
                other.time_selector_separator_style,
                t,
            ),
            input_background_color: opt_discrete(
                self.input_background_color,
                other.input_background_color,
                t,
            ),
            input_text_color: opt_discrete(self.input_text_color, other.input_text_color, t),
            cancel_button_foreground_color: opt_discrete(
                self.cancel_button_foreground_color,
                other.cancel_button_foreground_color,
                t,
            ),
            confirm_button_foreground_color: opt_discrete(
                self.confirm_button_foreground_color,
                other.confirm_button_foreground_color,
                t,
            ),
        }
    }
}

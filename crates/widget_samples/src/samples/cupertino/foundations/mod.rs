//! Cupertino Foundations category samples (CUP-F01..F10).

use crate::runtime::SampleContext;

mod backdrop_filters;
mod colors_dynamic;
mod common;
mod focus_halo;
mod font_tokens;
mod haptics;
mod icons_theme;
mod interface_level;
mod localization;
mod text_theme_scaler;
mod theme_appearance;

/// Dispatches `route` to the matching foundations sample, if any.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "cupertino-theme-appearance" => {
            theme_appearance::spawn(cx);
            true
        }
        "cupertino-colors-dynamiccolor" => {
            colors_dynamic::spawn(cx);
            true
        }
        "cupertino-text-theme-text-scaler" => {
            text_theme_scaler::spawn(cx);
            true
        }
        "cupertino-icons-icon-theme" => {
            icons_theme::spawn(cx);
            true
        }
        "cupertino-interface-level" => {
            interface_level::spawn(cx);
            true
        }
        "cupertino-focus-halo" => {
            focus_halo::spawn(cx);
            true
        }
        "cupertino-localizations" => {
            localization::spawn(cx);
            true
        }
        "cupertino-backdrop-filters" => {
            backdrop_filters::spawn(cx);
            true
        }
        "cupertino-haptics" => {
            haptics::spawn(cx);
            true
        }
        "cupertino-font-registry-design-tokens" => {
            font_tokens::spawn(cx);
            true
        }
        _ => false,
    }
}

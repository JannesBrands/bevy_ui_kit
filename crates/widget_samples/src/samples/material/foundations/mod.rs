//! Material Design 3 Foundations, Effects & Adaptive sample routes
//! (MD3-F01 through MD3-F26).

mod accessibility;
mod adaptive;
mod adaptive_panes;
mod component_themes;
mod density_viewport;
mod direction_icons;
mod effects;
mod helpers;
mod input_theme;
mod selection_comm_themes;
mod shape_elevation_motion;
mod theme;
mod theme_scope_transition;
mod typography;

use crate::runtime::SampleContext;

/// Spawns the Material foundations sample for `route`.
///
/// Returns `false` when `route` is not a Material foundations route, so the
/// caller can try another sample group.
pub fn spawn(route: &str, cx: &mut SampleContext<'_, '_, '_>) -> bool {
    match route {
        "material-theme-seed" => theme::spawn_theme_seed(cx),
        "material-color-system-hct-roles" => theme::spawn_color_system(cx),
        "material-contrast-accessible-pairs" => theme::spawn_contrast_pairs(cx),
        "material-typography-scale" => typography::spawn_typography_scale(cx),
        "material-custom-typography-text-scale" => typography::spawn_custom_typography(cx),
        "material-shape-scale-shape-morph" => shape_elevation_motion::spawn_shape_scale(cx),
        "material-elevation-shadows" => shape_elevation_motion::spawn_elevation_shadows(cx),
        "material-motion-tokens" => shape_elevation_motion::spawn_motion_tokens(cx),
        "material-state-layers-interaction-states" => effects::spawn_state_layers(cx),
        "material-ripple-splash-highlights" => effects::spawn_ripple_highlights(cx),
        "material-themescope" => theme_scope_transition::spawn_theme_scope(cx),
        "material-theme-transitions-component-theme-lerp" => {
            theme_scope_transition::spawn_theme_transitions(cx);
        }
        "material-component-themes-actions" => component_themes::spawn_component_themes_actions(cx),
        "material-component-themes-surfaces-navigation" => {
            component_themes::spawn_component_themes_surfaces(cx);
        }
        "material-component-themes-selection-communication" => {
            selection_comm_themes::spawn_component_themes_selection_comm(cx);
        }
        "material-input-decoration-theme" => input_theme::spawn_input_decoration_theme(cx),
        "material-visual-density-touch-targets" => density_viewport::spawn_visual_density(cx),
        "material-breakpoints-viewport-context" => density_viewport::spawn_breakpoints(cx),
        "material-safe-area-mediaquery-projection" => density_viewport::spawn_safe_area(cx),
        "material-direction-locale-rtl" => direction_icons::spawn_direction_locale(cx),
        "material-icons-material-symbols" => direction_icons::spawn_icons_symbols(cx),
        "material-material-accessibility" => accessibility::spawn_material_accessibility(cx),
        "material-adaptive-navigation-scaffold" => adaptive::spawn_adaptive_navigation(cx),
        "material-list-detail-scaffold" => adaptive::spawn_list_detail(cx),
        "material-supporting-pane-scaffold" => adaptive_panes::spawn_supporting_pane(cx),
        "material-feed-scaffold" => adaptive_panes::spawn_feed(cx),
        _ => return false,
    }
    true
}

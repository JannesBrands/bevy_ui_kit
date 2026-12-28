//! ThemeScope and theme transition/component lerp samples (MD3-F11, F12).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::components::actions::{Md3ButtonVariant, Md3CommonButton};
use bevy_ui_material::components::communication::Md3ProgressIndicator;
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::state_property::Md3StateProperty;
use bevy_ui_material::{
    ElevationLevel, Md3CardThemeData, Md3Theme, Md3ThemeTransition, SemanticToken, ShapeSpec,
    ThemeBackgroundColor, ThemeElevation, ThemeMode, ThemeScope, lerp_component_theme,
};

use super::helpers;
use super::theme::SEEDS;
use crate::runtime::SampleContext;

/// MD3-F11: ThemeScope.
pub(super) fn spawn_theme_scope(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "ThemeScope",
        "Nested ThemeScope components shadow the global theme for their subtree; mutate a scope and only its descendants re-resolve.",
    );
    let status = helpers::status(
        cx,
        page,
        "Toggle the outer or nested scope appearance and seed to see only that subtree repaint.",
    );

    let global = helpers::section(cx, page, "Global theme (outside scopes)");
    let global_panel = helpers::bound_panel(cx, global, SemanticToken::SurfaceContainerLow, 12.0);
    helpers::bound_text(
        cx,
        global_panel,
        "This panel resolves the global Md3Theme resource.",
        13.0,
        SemanticToken::OnSurface,
    );
    let global_row = helpers::row(cx, global_panel);
    for token in [
        SemanticToken::Primary,
        SemanticToken::SecondaryContainer,
        SemanticToken::Tertiary,
    ] {
        helpers::bound_swatch(cx, global_row, 90.0, 24.0, token);
    }

    let outer_theme = Md3Theme::default()
        .with_mode(ThemeMode::Dark)
        .with_seed_color(Color::srgb_u8(0x00, 0x60, 0xAC));
    let outer_scheme = outer_theme.color_scheme();
    let scope_section = helpers::section(cx, page, "Scoped panels");
    let outer = cx
        .commands
        .spawn((
            ThemeScope::new(outer_theme.clone()),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(8.0),
                padding: UiRect::all(Val::Px(14.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(outer_scheme.surface),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            ChildOf(scope_section),
        ))
        .id();
    helpers::bound_text(
        cx,
        outer,
        "Outer scope: dark + ocean seed",
        14.0,
        SemanticToken::OnSurface,
    );
    let outer_row = helpers::row(cx, outer);
    for token in [
        SemanticToken::Primary,
        SemanticToken::SecondaryContainer,
        SemanticToken::Tertiary,
    ] {
        helpers::bound_swatch(cx, outer_row, 90.0, 24.0, token);
    }
    let _ = Md3CommonButton::new("Scoped action")
        .variant(Md3ButtonVariant::Filled)
        .minimum_height_dp(40.0)
        .spawn(cx.commands, outer, &outer_theme);
    let _ =
        Md3ProgressIndicator::linear()
            .determinate(0.65)
            .spawn(cx.commands, outer, &outer_theme);

    let nested_theme = Md3Theme::default()
        .with_mode(ThemeMode::Light)
        .with_seed_color(Color::srgb_u8(0xB3, 0x26, 0x4A));
    let nested_scheme = nested_theme.color_scheme();
    let nested = cx
        .commands
        .spawn((
            ThemeScope::new(nested_theme.clone()),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(12.0)),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(nested_scheme.surface),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            ChildOf(outer),
        ))
        .id();
    helpers::bound_text(
        cx,
        nested,
        "Nested scope: light + rose seed (nearest scope wins)",
        13.0,
        SemanticToken::OnSurface,
    );
    let nested_row = helpers::row(cx, nested);
    for token in [
        SemanticToken::Primary,
        SemanticToken::SecondaryContainer,
        SemanticToken::Tertiary,
    ] {
        helpers::bound_swatch(cx, nested_row, 90.0, 24.0, token);
    }
    let _ = Md3CommonButton::new("Nested action")
        .variant(Md3ButtonVariant::Tonal)
        .minimum_height_dp(40.0)
        .spawn(cx.commands, nested, &nested_theme);

    let controls = helpers::section(cx, page, "Scope controls");
    let row = helpers::row(cx, controls);
    let toggle_outer = helpers::action_button(cx, row, "Toggle outer appearance");
    cx.commands.entity(toggle_outer).observe(
        move |_: On<Activate>, mut scopes: Query<&mut ThemeScope>, mut texts: Query<&mut Text>| {
            if let Ok(mut scope) = scopes.get_mut(outer) {
                let mode = if scope.0.is_dark() {
                    ThemeMode::Light
                } else {
                    ThemeMode::Dark
                };
                scope.0.set_mode(mode);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Outer scope appearance: {mode:?}"),
                );
            }
        },
    );
    let seed_outer = helpers::action_button(cx, row, "Cycle outer seed");
    cx.commands.entity(seed_outer).observe(
        move |_: On<Activate>, mut scopes: Query<&mut ThemeScope>, mut texts: Query<&mut Text>| {
            if let Ok(mut scope) = scopes.get_mut(outer) {
                let index = SEEDS
                    .iter()
                    .position(|(_, seed)| *seed == scope.0.effective_seed_color())
                    .map_or(0, |index| (index + 1) % SEEDS.len());
                scope.0.set_seed_color(SEEDS[index].1);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Outer scope seed: {}", SEEDS[index].0),
                );
            }
        },
    );
    let toggle_nested = helpers::action_button(cx, row, "Toggle nested appearance");
    cx.commands.entity(toggle_nested).observe(
        move |_: On<Activate>, mut scopes: Query<&mut ThemeScope>, mut texts: Query<&mut Text>| {
            if let Ok(mut scope) = scopes.get_mut(nested) {
                let mode = if scope.0.is_dark() {
                    ThemeMode::Light
                } else {
                    ThemeMode::Dark
                };
                scope.0.set_mode(mode);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Nested scope appearance: {mode:?}"),
                );
            }
        },
    );
    let seed_nested = helpers::action_button(cx, row, "Cycle nested seed");
    cx.commands.entity(seed_nested).observe(
        move |_: On<Activate>, mut scopes: Query<&mut ThemeScope>, mut texts: Query<&mut Text>| {
            if let Ok(mut scope) = scopes.get_mut(nested) {
                let index = SEEDS
                    .iter()
                    .position(|(_, seed)| *seed == scope.0.effective_seed_color())
                    .map_or(0, |index| (index + 1) % SEEDS.len());
                scope.0.set_seed_color(SEEDS[index].1);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Nested scope seed: {}", SEEDS[index].0),
                );
            }
        },
    );
    let global_seed = helpers::action_button(cx, row, "Cycle global seed");
    cx.commands.entity(global_seed).observe(
        move |_: On<Activate>, mut theme: ResMut<Md3Theme>, mut texts: Query<&mut Text>| {
            let index = SEEDS
                .iter()
                .position(|(_, seed)| *seed == theme.effective_seed_color())
                .map_or(0, |index| (index + 1) % SEEDS.len());
            theme.set_seed_color(SEEDS[index].1);
            helpers::update_status(
                &mut texts,
                status,
                format!("Global seed: {} (scopes unchanged)", SEEDS[index].0),
            );
        },
    );
}

/// MD3-F12: Theme Transitions & Component Theme Lerp.
pub(super) fn spawn_theme_transitions(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Theme Transitions & Component Theme Lerp",
        "Play an animated Md3ThemeTransition, adjust its duration, and scrub a component-theme lerp between two card themes.",
    );
    let status = helpers::status(
        cx,
        page,
        "Trigger a theme switch to blend colours, typography, and elevation over the chosen duration.",
    );

    let preview_section = helpers::section(cx, page, "Animated theme preview");
    let preview_panel = helpers::bound_panel(
        cx,
        preview_section,
        SemanticToken::SurfaceContainerLow,
        14.0,
    );
    helpers::bound_text(
        cx,
        preview_panel,
        "This panel is bound to semantic tokens and follows the transitional theme.",
        14.0,
        SemanticToken::OnSurface,
    );
    let preview_row = helpers::row(cx, preview_panel);
    for token in [
        SemanticToken::Primary,
        SemanticToken::Secondary,
        SemanticToken::Tertiary,
        SemanticToken::Error,
    ] {
        helpers::bound_swatch(cx, preview_row, 84.0, 28.0, token);
    }

    let controls = helpers::section(cx, page, "Transition controls");
    let row = helpers::row(cx, controls);
    let toggle = helpers::action_button(cx, row, "Animate light / dark");
    cx.commands.entity(toggle).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut transition: ResMut<Md3ThemeTransition>,
              demo: Query<&TransitionDemo>,
              mut texts: Query<&mut Text>| {
            let duration = demo.iter().next().map_or(0.6, |demo| demo.duration);
            let from = theme.clone();
            let target = from.clone().with_mode(if from.is_dark() {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            });
            // `between_themes_with_duration` keeps the reduced-motion snap
            // (`.with_duration_secs` afterwards would override it back).
            let built = Md3ThemeTransition::between_themes_with_duration(&from, &target, duration);
            let effective_duration = built.duration_secs();
            *transition = built;
            *theme = target;
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Transitioning {:?} → {:?} over {effective_duration:.2}s (reduced motion: {})",
                    if from.is_dark() { "Dark" } else { "Light" },
                    if theme.is_dark() { "Dark" } else { "Light" },
                    theme.reduced_motion
                ),
            );
        },
    );
    let duration_button = helpers::action_button(cx, row, "Cycle duration");
    cx.commands.entity(duration_button).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut TransitionDemo>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut demo) = demos.single_mut() {
                demo.duration = match demo.duration {
                    d if d < 0.3 => 0.6,
                    d if d < 0.9 => 1.2,
                    _ => 0.2,
                };
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Transition duration: {:.1}s", demo.duration),
                );
            }
        },
    );
    let motion = helpers::action_button(cx, row, "Toggle reduced motion");
    cx.commands.entity(motion).observe(
        move |_: On<Activate>, mut theme: ResMut<Md3Theme>, mut texts: Query<&mut Text>| {
            let next = !theme.reduced_motion;
            theme.set_reduced_motion(next);
            helpers::update_status(
                &mut texts,
                status,
                format!("Reduced motion: {next} (theme-built transitions snap to 0s)"),
            );
        },
    );

    let lerp_section = helpers::section(cx, page, "Component theme lerp (Md3CardThemeData)");
    let lerp_row = helpers::row(cx, lerp_section);
    let preview_box = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(190.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(84.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(cx.md3_theme.color_scheme().secondary_container),
            ThemeElevation::new(ElevationLevel::Level1),
            ChildOf(lerp_row),
        ))
        .id();
    let box_label = helpers::spawn_text(
        cx,
        preview_box,
        "lerp_component_theme",
        13.0,
        cx.md3_theme.color_scheme().on_secondary_container,
    );
    // Shrink-wrapped column beside the preview box (a full-width column
    // would wrap underneath it inside this row).
    let lerp_controls = cx
        .commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(8.0),
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(lerp_row),
        ))
        .id();
    let lerp_readout = helpers::spawn_text(
        cx,
        lerp_controls,
        component_lerp_summary(cx.md3_theme, 0.0),
        12.0,
        cx.md3_theme.color_scheme().on_surface_variant,
    );
    let scrub = helpers::action_button(cx, lerp_controls, "Scrub lerp t");
    cx.commands.entity(scrub).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut TransitionDemo>,
              theme: Res<Md3Theme>,
              mut nodes: Query<&mut Node>,
              mut backgrounds: Query<&mut BackgroundColor>,
              mut elevations: Query<&mut ThemeElevation>,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.lerp_t = match demo.lerp_t {
                t if t < 0.1 => 0.25,
                t if t < 0.4 => 0.5,
                t if t < 0.6 => 0.75,
                t if t < 0.9 => 1.0,
                _ => 0.0,
            };
            let (blended, summary) = component_lerp_state(&theme, demo.lerp_t);
            if let Ok(mut node) = nodes.get_mut(demo.preview_box) {
                if let Some(shape) = blended.shape {
                    node.border_radius = BorderRadius::px(
                        shape.top_left,
                        shape.top_right,
                        shape.bottom_right,
                        shape.bottom_left,
                    );
                }
            }
            if let Ok(mut bg) = backgrounds.get_mut(demo.preview_box) {
                let token = blended
                    .color
                    .as_ref()
                    .and_then(|property| property.resolve(Md3InteractionState::new()))
                    .copied()
                    .unwrap_or(SemanticToken::SecondaryContainer);
                bg.0 = theme.color_scheme().color(token);
            }
            if let Ok(mut elevation) = elevations.get_mut(demo.preview_box) {
                *elevation = if let Some(dp) = blended.elevation_dp {
                    ThemeElevation::at_dp(dp)
                } else if let Some(level) = blended.elevation {
                    ThemeElevation::new(level)
                } else {
                    ThemeElevation::new(ElevationLevel::Level1)
                };
            }
            if let Ok(mut label) = texts.get_mut(box_label) {
                label.0 = format!("t = {:.2}", demo.lerp_t);
            }
            helpers::update_status(&mut texts, lerp_readout, summary);
            helpers::update_status(
                &mut texts,
                status,
                format!("Component theme lerp t = {:.2}", demo.lerp_t),
            );
        },
    );
    let theme_lerp_button = helpers::action_button(cx, lerp_controls, "Scrub Md3Theme::lerp");
    cx.commands.entity(theme_lerp_button).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut TransitionDemo>,
              theme: Res<Md3Theme>,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.theme_t = (demo.theme_t + 0.25).rem_euclid(1.25);
            if demo.theme_t > 1.0 {
                demo.theme_t = 0.0;
            }
            let from = Md3Theme::default()
                .with_mode(ThemeMode::Light)
                .with_seed_color(SEEDS[0].1);
            let to = Md3Theme::default()
                .with_mode(ThemeMode::Dark)
                .with_seed_color(SEEDS[2].1);
            let blended = from.lerp(to, demo.theme_t);
            let scheme = blended.color_scheme();
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Md3Theme::lerp t={:.2}: {:?} · seed {} · primary {}",
                    demo.theme_t,
                    blended.resolved(),
                    helpers::hex(blended.effective_seed_color()),
                    helpers::hex(scheme.primary)
                ),
            );
            let _ = &theme;
        },
    );
    cx.commands.entity(page).insert(TransitionDemo {
        duration: 0.6,
        lerp_t: 0.0,
        theme_t: 0.0,
        preview_box,
    });
}

/// State for the transition and lerp demos: durations, lerp positions, and the preview.
#[derive(Component)]
struct TransitionDemo {
    duration: f32,
    lerp_t: f32,
    theme_t: f32,
    preview_box: Entity,
}

/// Returns the two card themes that the component lerp blends between.
fn component_card_themes() -> (Md3CardThemeData, Md3CardThemeData) {
    let from = Md3CardThemeData {
        color: Some(Md3StateProperty::constant(
            SemanticToken::SecondaryContainer,
        )),
        elevation: Some(ElevationLevel::Level1),
        shape: Some(ShapeSpec::symmetrical(8.0)),
        ..Md3CardThemeData::default()
    };
    let to = Md3CardThemeData {
        color: Some(Md3StateProperty::constant(SemanticToken::TertiaryContainer)),
        elevation: Some(ElevationLevel::Level4),
        shape: Some(ShapeSpec::symmetrical(28.0)),
        ..Md3CardThemeData::default()
    };
    (from, to)
}

/// Blends the card themes at `t` and returns the result with its summary text.
fn component_lerp_state(theme: &Md3Theme, t: f32) -> (Md3CardThemeData, String) {
    let (from, to) = component_card_themes();
    let blended = lerp_component_theme(Some(from), Some(to), t).unwrap_or_default();
    let summary = component_lerp_summary(theme, t);
    (blended, summary)
}

/// Describes a lerp step: elevation, radius, colour role, and resolved colour.
fn component_lerp_summary(theme: &Md3Theme, t: f32) -> String {
    let (from, to) = component_card_themes();
    let blended = lerp_component_theme(Some(from), Some(to), t).unwrap_or_default();
    let shape = blended.shape.map_or(0.0, |shape| shape.top_left);
    let token = blended
        .color
        .as_ref()
        .and_then(|property| property.resolve(Md3InteractionState::new()))
        .copied()
        .unwrap_or(SemanticToken::SecondaryContainer);
    format!(
        "t={:.2} · elevation {:?} ({} dp) · radius {:.1} dp · {} {}",
        t,
        blended.elevation.unwrap_or(ElevationLevel::Level0),
        blended
            .elevation_dp
            .unwrap_or_else(|| blended.elevation.unwrap_or(ElevationLevel::Level0).dp()),
        shape,
        token_name(token),
        helpers::hex(theme.color_scheme().color(token)),
    )
}

/// Returns a short display name for the colour roles used by the lerp demo.
fn token_name(token: SemanticToken) -> &'static str {
    match token {
        SemanticToken::SecondaryContainer => "SecondaryContainer",
        SemanticToken::TertiaryContainer => "TertiaryContainer",
        _ => "Role",
    }
}

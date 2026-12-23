//! Typography scale and custom typography samples (MD3-F04, F05).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::foundations::text_theme::Md3TextTheme;
use bevy_ui_material::{
    Md3Theme, PartialTypeStyle, SemanticToken, ThemeBackgroundColor, ThemeMode, ThemeTextColor,
    ThemeTextScaleClamp, ThemeTypography, ThemeTypographyPatch, TypeScaleToken,
};

use super::helpers;
use crate::runtime::SampleContext;

/// Tags a metric line with its type token so the text can be refreshed.
#[derive(Component)]
struct ScaleMetricLabel(TypeScaleToken);

/// Formats a token's size, line height, and weight at the current text scale.
fn scale_metric_text(theme: &Md3Theme, token: TypeScaleToken) -> String {
    let style = token.style();
    let scale = theme.effective_text_scale();
    // The token name already sits on the line above; repeating it here made
    // the metric line wrap mid-word inside the cards.
    format!(
        "{:.1}/{:.1} sp · w{}",
        style.size_sp * scale,
        style.line_height_sp * scale,
        style.weight
    )
}

/// Rewrites every scale metric label after the text scale changes.
fn refresh_scale_labels<F: bevy::ecs::query::QueryFilter>(
    theme: &Md3Theme,
    labels: &mut Query<(&ScaleMetricLabel, &mut Text), F>,
) {
    for (label, mut text) in labels.iter_mut() {
        text.0 = scale_metric_text(theme, label.0);
    }
}

/// Summarises appearance and the current text scale.
fn scale_summary(theme: &Md3Theme) -> String {
    format!(
        "{} · text scale {:.2}×",
        if theme.is_dark() { "Dark" } else { "Light" },
        theme.effective_text_scale(),
    )
}

/// MD3-F04: Typography Scale.
pub(super) fn spawn_typography_scale(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Typography Scale",
        "All 30 baseline and emphasized type tokens resolve through ThemeTypography and follow the active text scale and appearance.",
    );
    let status = helpers::status(
        cx,
        page,
        "Adjust the text scale or toggle appearance; bound samples reflow and repaint live.",
    );
    let readout = helpers::spawn_text(
        cx,
        page,
        scale_summary(cx.md3_theme),
        12.0,
        cx.md3_theme.color_scheme().on_surface_variant,
    );

    let controls = helpers::section(cx, page, "Scale and appearance controls");
    let row = helpers::row(cx, controls);
    for scale in [0.75_f32, 1.0, 1.5, 2.0] {
        let button = helpers::action_button(cx, row, &format!("Scale {scale:.2}×"));
        cx.commands.entity(button).observe(
            move |_: On<Activate>,
                  mut theme: ResMut<Md3Theme>,
                  mut texts: Query<&mut Text, Without<ScaleMetricLabel>>,
                  mut labels: Query<(&ScaleMetricLabel, &mut Text), Without<ScaleReadout>>| {
                theme.set_text_scale(scale);
                refresh_scale_labels(&theme, &mut labels);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Global text scale: {scale:.2}×"),
                );
                helpers::update_status(&mut texts, readout, scale_summary(&theme));
            },
        );
    }
    let appearance = helpers::action_button(cx, row, "Toggle light / dark");
    cx.commands.entity(appearance).observe(
        move |_: On<Activate>, mut theme: ResMut<Md3Theme>, mut texts: Query<&mut Text>| {
            let mode = if theme.is_dark() {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            };
            theme.set_mode(mode);
            helpers::update_status(&mut texts, status, format!("Appearance: {mode:?}"));
            helpers::update_status(&mut texts, readout, scale_summary(&theme));
        },
    );
    cx.commands.entity(readout).insert(ScaleReadout);

    let preview = helpers::section(
        cx,
        page,
        "Live type scale samples (bound to ThemeTextColor)",
    );
    let panel = helpers::bound_panel(cx, preview, SemanticToken::SurfaceContainerLow, 14.0);
    let theme = cx.md3_theme;
    for token in [
        TypeScaleToken::DisplaySmall,
        TypeScaleToken::DisplaySmallEmphasized,
        TypeScaleToken::HeadlineSmall,
        TypeScaleToken::HeadlineSmallEmphasized,
        TypeScaleToken::TitleLarge,
        TypeScaleToken::TitleLargeEmphasized,
        TypeScaleToken::BodyLarge,
        TypeScaleToken::BodyLargeEmphasized,
        TypeScaleToken::LabelLarge,
        TypeScaleToken::LabelLargeEmphasized,
    ] {
        let sample = match token {
            TypeScaleToken::DisplaySmall | TypeScaleToken::DisplaySmallEmphasized => {
                "Display — Weekly report"
            }
            TypeScaleToken::HeadlineSmall | TypeScaleToken::HeadlineSmallEmphasized => {
                "Headline — Material rhythm"
            }
            TypeScaleToken::TitleLarge | TypeScaleToken::TitleLargeEmphasized => {
                "Title — Design tokens"
            }
            TypeScaleToken::BodyLarge | TypeScaleToken::BodyLargeEmphasized => {
                "Body — The quick brown fox jumps over the lazy dog."
            }
            _ => "Label — ACTION",
        };
        cx.commands.spawn((
            Text::new(format!("{token:?}: {sample}")),
            TextFont::default(),
            TextColor(theme.color_scheme().on_surface),
            ThemeTextColor::new(SemanticToken::OnSurface),
            ThemeTypography::new(token),
            ChildOf(panel),
        ));
    }

    let table = helpers::section(cx, page, "All 30 TypeScaleToken metrics");
    let grid = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(4.0),
                ..default()
            },
            ChildOf(table),
        ))
        .id();
    for token in TypeScaleToken::ALL {
        let item = cx
            .commands
            .spawn((
                Node {
                    max_width: Val::Percent(100.0),
                    width: Val::Percent(23.5),
                    min_width: Val::Px(160.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(1.0),
                    padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(theme.color_scheme().surface_container),
                ThemeBackgroundColor::new(SemanticToken::SurfaceContainer),
                ChildOf(grid),
            ))
            .id();
        helpers::bound_text(
            cx,
            item,
            format!("{token:?}"),
            11.0,
            SemanticToken::OnSurface,
        );
        let label = helpers::bound_text(
            cx,
            item,
            scale_metric_text(theme, token),
            10.0,
            SemanticToken::OnSurfaceVariant,
        );
        cx.commands.entity(label).insert(ScaleMetricLabel(token));
    }
    helpers::caption(
        cx,
        table,
        "Emphasized tokens share size and line height with their baseline twins but raise font weight.",
    );
}

/// Marks the readout text that shows the current text scale.
#[derive(Component)]
struct ScaleReadout;

/// Editable typography state for the custom sample plus the entities it updates.
#[derive(Component)]
struct CustomTypeDemo {
    size: f32,
    weight: u16,
    tracking: f32,
    line_height: f32,
    italic: bool,
    family_index: usize,
    clamp_mode: u8,
    clamped_host: Entity,
    readout: Entity,
}

/// Builds the `BodyLarge` slot patch from the demo's current values.
fn custom_patch(demo: &CustomTypeDemo) -> PartialTypeStyle {
    PartialTypeStyle::new()
        .with_size_sp(demo.size)
        .with_weight(demo.weight)
        .with_tracking_sp(demo.tracking)
        .with_line_height_sp(demo.line_height)
        .with_italic(demo.italic)
}

/// Installs the demo's slot patch and font-family choice on the theme.
fn apply_custom_text_theme(theme: &mut Md3Theme, demo: &CustomTypeDemo) {
    theme.text_theme =
        Some(Md3TextTheme::new().with_slot(TypeScaleToken::BodyLarge, custom_patch(demo)));
    match demo.family_index % 3 {
        0 => {
            theme.font_family = None;
            theme.font_family_fallback.clear();
        }
        1 => {
            theme.font_family = Some("Roboto".to_owned());
            theme.font_family_fallback = vec!["Noto Sans".to_owned()];
        }
        _ => {
            theme.font_family = Some("Noto Sans".to_owned());
            theme.font_family_fallback = vec!["Roboto".to_owned()];
        }
    }
}

/// Describes the resolved `BodyLarge` style, family, scale, and clamp mode.
fn custom_summary(theme: &Md3Theme, demo: &CustomTypeDemo) -> String {
    let resolved = theme.resolved_text_style(TypeScaleToken::BodyLarge);
    let family = theme
        .font_family
        .clone()
        .unwrap_or_else(|| "role default".to_owned());
    let clamp = match demo.clamp_mode % 3 {
        1 => "clamp 0.5–1.0×",
        2 => "no scaling",
        _ => "unclamped",
    };
    format!(
        "BodyLarge patch: {:.0}sp / lh {:.0}sp / tracking {:+.1}sp / w{} / italic {} · family {family} · scale {:.2}× · {clamp}",
        resolved.size_sp,
        resolved.line_height_sp,
        resolved.tracking_sp,
        resolved.weight,
        demo.italic,
        theme.effective_text_scale(),
    )
}

/// MD3-F05: Custom Typography & Text Scale.
pub(super) fn spawn_custom_typography(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Custom Typography & Text Scale",
        "Edit a sparse BodyLarge slot patch, switch family intent, and compare global text scaling with a clamped subtree.",
    );
    let status = helpers::status(
        cx,
        page,
        "Adjust the slot patch and global text scale; the clamped subtree holds its size.",
    );
    // The clamp subtree spawns active below (clamp_mode 1), so the initial
    // readout must use the same summary format as after the first click.
    let initial_demo = CustomTypeDemo {
        size: 16.0,
        weight: 400,
        tracking: 0.0,
        line_height: 24.0,
        italic: false,
        family_index: 0,
        clamp_mode: 1,
        clamped_host: Entity::PLACEHOLDER,
        readout: Entity::PLACEHOLDER,
    };
    let readout = helpers::spawn_text(
        cx,
        page,
        custom_summary(cx.md3_theme, &initial_demo),
        12.0,
        cx.md3_theme.color_scheme().on_surface_variant,
    );

    let preview = helpers::section(cx, page, "Patch and clamp previews");
    let preview_row = helpers::top_aligned_row(cx, preview);
    let global_cell = helpers::cell(cx, preview_row, 46.0);
    helpers::caption(cx, global_cell, "Global scale (no subtree clamp)");
    let global_panel =
        helpers::bound_panel(cx, global_cell, SemanticToken::SurfaceContainerLow, 12.0);
    cx.commands.spawn((
        Text::new(
            "BodyLarge with the edited slot patch — the quick brown fox jumps over the lazy dog.",
        ),
        TextFont::default(),
        TextColor(cx.md3_theme.color_scheme().on_surface),
        ThemeTextColor::new(SemanticToken::OnSurface),
        ThemeTypography::new(TypeScaleToken::BodyLarge),
        ChildOf(global_panel),
    ));
    let patch_host = helpers::bound_panel(cx, global_cell, SemanticToken::SurfaceContainer, 10.0);
    cx.commands
        .entity(patch_host)
        .insert(ThemeTypographyPatch::new(
            PartialTypeStyle::new().with_tracking_sp(2.0),
        ));
    cx.commands.spawn((
        Text::new("Ancestor ThemeTypographyPatch adds +2sp tracking over the slot."),
        TextFont::default(),
        TextColor(cx.md3_theme.color_scheme().on_surface),
        ThemeTextColor::new(SemanticToken::OnSurface),
        ThemeTypography::new(TypeScaleToken::BodyLarge),
        ChildOf(patch_host),
    ));

    let clamp_cell = helpers::cell(cx, preview_row, 46.0);
    helpers::caption(cx, clamp_cell, "Subtree clamp (ThemeTextScaleClamp)");
    let clamped_host =
        helpers::bound_panel(cx, clamp_cell, SemanticToken::SurfaceContainerLow, 12.0);
    cx.commands.spawn((
        Text::new("BodyLarge inside a clamped subtree — fixed-format HUD text."),
        TextFont::default(),
        TextColor(cx.md3_theme.color_scheme().on_surface),
        ThemeTextColor::new(SemanticToken::OnSurface),
        ThemeTypography::new(TypeScaleToken::BodyLarge),
        ChildOf(clamped_host),
    ));
    cx.commands
        .entity(clamped_host)
        .insert(ThemeTextScaleClamp::new(0.5, 1.0));

    let controls = helpers::section(cx, page, "Typography controls");
    let row = helpers::row(cx, controls);
    let demo_entity = page;

    let weight = helpers::action_button(cx, row, "Cycle weight");
    cx.commands.entity(weight).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut CustomTypeDemo>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut demo) = demos.get_mut(demo_entity) {
                demo.weight = match demo.weight {
                    w if w < 500 => 600,
                    w if w < 700 => 800,
                    _ => 400,
                };
                apply_custom_text_theme(&mut theme, &demo);
                let summary = custom_summary(&theme, &demo);
                helpers::update_status(&mut texts, readout, summary.clone());
                helpers::update_status(&mut texts, status, format!("Weight: {}", demo.weight));
            }
        },
    );
    let size = helpers::action_button(cx, row, "Cycle size");
    cx.commands.entity(size).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut CustomTypeDemo>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut demo) = demos.get_mut(demo_entity) {
                demo.size = match demo.size {
                    s if s < 18.0 => 20.0,
                    s if s < 22.0 => 24.0,
                    s if s < 26.0 => 28.0,
                    _ => 16.0,
                };
                apply_custom_text_theme(&mut theme, &demo);
                helpers::update_status(&mut texts, readout, custom_summary(&theme, &demo));
                helpers::update_status(&mut texts, status, format!("Size: {:.0}sp", demo.size));
            }
        },
    );
    let italic = helpers::action_button(cx, row, "Toggle italic");
    cx.commands.entity(italic).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut CustomTypeDemo>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut demo) = demos.get_mut(demo_entity) {
                demo.italic = !demo.italic;
                apply_custom_text_theme(&mut theme, &demo);
                helpers::update_status(&mut texts, readout, custom_summary(&theme, &demo));
                helpers::update_status(&mut texts, status, format!("Italic: {}", demo.italic));
            }
        },
    );
    let tracking = helpers::action_button(cx, row, "Cycle tracking");
    cx.commands.entity(tracking).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut CustomTypeDemo>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut demo) = demos.get_mut(demo_entity) {
                demo.tracking = match demo.tracking {
                    t if t < -0.25 => 0.0,
                    t if t < 0.25 => 0.5,
                    t if t < 0.75 => 1.0,
                    _ => -0.5,
                };
                apply_custom_text_theme(&mut theme, &demo);
                helpers::update_status(&mut texts, readout, custom_summary(&theme, &demo));
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Tracking: {:+.1}sp", demo.tracking),
                );
            }
        },
    );
    let line_height = helpers::action_button(cx, row, "Cycle line height");
    cx.commands.entity(line_height).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut CustomTypeDemo>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut demo) = demos.get_mut(demo_entity) {
                demo.line_height = match demo.line_height {
                    l if l < 22.0 => 24.0,
                    l if l < 26.0 => 28.0,
                    l if l < 30.0 => 32.0,
                    _ => 20.0,
                };
                apply_custom_text_theme(&mut theme, &demo);
                helpers::update_status(&mut texts, readout, custom_summary(&theme, &demo));
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Line height: {:.0}sp", demo.line_height),
                );
            }
        },
    );
    let family = helpers::action_button(cx, row, "Cycle family / fallback");
    cx.commands.entity(family).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut CustomTypeDemo>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut demo) = demos.get_mut(demo_entity) {
                demo.family_index = (demo.family_index + 1) % 3;
                apply_custom_text_theme(&mut theme, &demo);
                helpers::update_status(&mut texts, readout, custom_summary(&theme, &demo));
                helpers::update_status(
                    &mut texts,
                    status,
                    format!(
                        "Family: {}",
                        theme.font_family.as_deref().unwrap_or("role default")
                    ),
                );
            }
        },
    );
    let scale = helpers::action_button(cx, row, "Cycle global text scale");
    cx.commands.entity(scale).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              demos: Query<&CustomTypeDemo>,
              mut texts: Query<&mut Text>| {
            let next = match theme.effective_text_scale() {
                s if s < 0.9 => 1.0,
                s if s < 1.25 => 1.5,
                s if s < 1.75 => 2.0,
                _ => 0.75,
            };
            theme.set_text_scale(next);
            let summary = demos.get(demo_entity).map_or_else(
                |_| format!("Global text scale {next:.2}×"),
                |demo| custom_summary(&theme, &demo),
            );
            helpers::update_status(&mut texts, readout, summary);
            helpers::update_status(&mut texts, status, format!("Global text scale: {next:.2}×"));
        },
    );
    let clamp = helpers::action_button(cx, row, "Cycle clamp mode");
    cx.commands.entity(clamp).observe(
        move |_: On<Activate>,
              mut commands: Commands,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut CustomTypeDemo>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut demo) = demos.get_mut(demo_entity) {
                demo.clamp_mode = (demo.clamp_mode + 1) % 3;
                let host = demo.clamped_host;
                match demo.clamp_mode {
                    0 => {
                        commands.entity(host).remove::<ThemeTextScaleClamp>();
                    }
                    1 => {
                        commands
                            .entity(host)
                            .insert(ThemeTextScaleClamp::new(0.5, 1.0));
                    }
                    _ => {
                        commands
                            .entity(host)
                            .insert(ThemeTextScaleClamp::no_scaling());
                    }
                }
                let label = match demo.clamp_mode {
                    0 => "off (global scale)",
                    1 => "clamped 0.5–1.0×",
                    _ => "no scaling",
                };
                helpers::update_status(&mut texts, readout, custom_summary(&theme, &demo));
                helpers::update_status(&mut texts, status, format!("Subtree clamp: {label}"));
            }
        },
    );

    cx.commands.entity(page).insert(CustomTypeDemo {
        size: 16.0,
        weight: 400,
        tracking: 0.0,
        line_height: 24.0,
        italic: false,
        family_index: 0,
        clamp_mode: 1,
        clamped_host,
        readout,
    });
    helpers::caption(
        cx,
        controls,
        "Precedence: token style → Md3TextTheme slot → ancestor ThemeTypographyPatch → ThemeTypographyStyle.",
    );
}

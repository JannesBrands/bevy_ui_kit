//! `CUP-F03`: Text Theme & Text Scaler (`cupertino-text-theme-text-scaler`).

use bevy::prelude::*;
use bevy::text::{
    FontSize, FontStyle, FontWeight, LetterSpacing, LineHeight, Strikethrough, StrikethroughColor,
    TextBackgroundColor, TextFont, Underline, UnderlineColor,
};
use bevy_ui_cupertino::{
    CupertinoButton, CupertinoButtonSize, CupertinoColors, CupertinoSegmentedChanged,
    CupertinoSegmentedControl, CupertinoSlider, CupertinoSliderChanged, CupertinoTextColor,
    CupertinoTextDecoration, CupertinoTextScaler, CupertinoTextShadow, CupertinoTextStyle,
    CupertinoThemeData,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_column, spawn_row, spawn_text, spawn_text_weighted,
};

/// Marks the status text so scale observers can find and refresh it.
#[derive(Component)]
struct ScaleStatus;

/// Holds the base scale and scaling mode shared by the demo observers.
#[derive(Component, Clone, Copy)]
struct ScaleDemoState {
    /// Base factor from the slider, before the mode is applied.
    base: f32,
    /// Mode index: `0` linear, `1` clamped, `2` no scaling.
    mode: u32,
}

/// Records a specimen's unscaled size so scaling can recompute it.
#[derive(Component, Clone, Copy)]
struct ScaledSample {
    /// Unscaled font size in points.
    base_size: f32,
}

/// Builds the sample page with live scale controls and style specimens.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "Text Theme & Text Scaler",
        "The nine Apple HIG text styles and CupertinoTextScaler update with the live text-scale factor.",
    );
    let theme = cx.cupertino_theme;
    let initial_base = theme.effective_text_scale();

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Live CupertinoTextScaler controls",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let status = spawn_text(
        cx,
        controls,
        scale_status_text(0, initial_base, compute_factor(0, initial_base)),
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(status).insert(ScaleStatus);
    cx.commands.entity(controls).insert(ScaleDemoState {
        base: initial_base,
        mode: 0,
    });

    let slider_row = spawn_row(cx, controls, 10.0);
    spawn_caption(cx, slider_row, "Base scale (0.8x - 1.6x)");
    let slider = CupertinoSlider::new(initial_base)
        .range(0.8, 1.6)
        .divisions(16)
        .label("Text scale")
        .spawn(cx.commands, slider_row, cx.cupertino_theme);
    cx.commands.entity(slider).observe(on_scale_slider_changed);

    let mode_row = spawn_row(cx, controls, 10.0);
    let segmented = CupertinoSegmentedControl::new(
        // Short segment labels: the long "Clamped 0.9-1.2" wrapped inside
        // the classic control's intrinsic basis; the range stays in the
        // status readout ("Clamped { min: 0.9, max: 1.2 }").
        [(0_u32, "Linear"), (1, "Clamped"), (2, "No scaling")],
        Some(0),
    )
    .spawn(cx.commands, mode_row, cx.cupertino_theme);
    cx.commands.entity(segmented).observe(on_scale_mode_changed);
    let button = CupertinoButton::filled("Live-scale action")
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, mode_row, cx.cupertino_theme);
    let _ = button;
    spawn_caption(
        cx,
        controls,
        "Built-in Cupertino buttons and fields re-derive their labels from the bound theme styles; the specimens below update from the same factor.",
    );

    let styles_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        styles_card,
        "CupertinoTextThemeData styles",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let grid = spawn_row(cx, styles_card, 8.0);
    let styles: [(&str, &CupertinoTextStyle); 9] = [
        ("nav_title", &theme.text_theme.nav_title),
        ("nav_large_title", &theme.text_theme.nav_large_title),
        ("action", &theme.text_theme.action),
        ("action_small", &theme.text_theme.action_small),
        ("nav_action", &theme.text_theme.nav_action),
        ("tab_label", &theme.text_theme.tab_label),
        ("date_time_picker", &theme.text_theme.date_time_picker),
        ("picker", &theme.text_theme.picker),
        ("text", &theme.text_theme.text),
    ];
    for (name, style) in styles {
        let item = spawn_column(cx, grid, 2.0);
        cx.commands
            .entity(item)
            .entry::<Node>()
            .and_modify(|mut node| node.width = Val::Px(280.0));
        spawn_caption(
            cx,
            item,
            format!(
                "{name} · {} pt / w{} / {} tracking",
                style.font_size, style.font_weight, style.letter_spacing
            ),
        );
        spawn_style_sample(cx, item, "The quick brown fox", style, theme, true);
    }

    let decorations = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        decorations,
        "Decorations, background, and shadow metadata",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let row = spawn_row(cx, decorations, 18.0);
    let underline = theme
        .text_theme
        .text
        .clone()
        .with_decoration(CupertinoTextDecoration::Underline)
        .with_decoration_color(CupertinoColors::SYSTEM_BLUE)
        .with_font_style(FontStyle::Italic);
    spawn_style_sample(cx, row, "Underlined italic", &underline, theme, false);
    let struck = theme
        .text_theme
        .action
        .clone()
        .with_decoration(CupertinoTextDecoration::Strikethrough)
        .with_decoration_color(CupertinoColors::SYSTEM_RED);
    spawn_style_sample(cx, row, "Struck-through action", &struck, theme, false);
    let shadow = CupertinoTextShadow::new(CupertinoColors::SYSTEM_BLUE, 0.0, 1.0, 3.0);
    let shadow_style = theme.text_theme.nav_title.clone().with_shadow(shadow);
    spawn_caption(
        cx,
        row,
        format!(
            "Shadow metadata: {} entry (x 0, y 1, blur 3); Bevy text paints no shadow.",
            shadow_style.shadows.len()
        ),
    );
}

/// Resolves the factor for `mode` at `base` through `CupertinoTextScaler`.
fn compute_factor(mode: u32, base: f32) -> f32 {
    match mode {
        1 => CupertinoTextScaler::Clamped { min: 0.9, max: 1.2 }.resolve(base),
        2 => CupertinoTextScaler::NoScaling.resolve(base),
        _ => CupertinoTextScaler::Linear(base).resolve(base),
    }
}

/// Returns the display name for a scaling `mode` index.
fn mode_name(mode: u32) -> &'static str {
    match mode {
        1 => "Clamped { min: 0.9, max: 1.2 }",
        2 => "NoScaling",
        _ => "Linear",
    }
}

/// Formats the status line for `mode`, `base`, and the resolved `factor`.
fn scale_status_text(mode: u32, base: f32, factor: f32) -> String {
    format!(
        "Base: {base:.2}x · CupertinoTextScaler::{} · Resolved factor: {factor:.2}x · theme.text_scale",
        mode_name(mode)
    )
}

/// Spawns one styled text specimen, optionally tracking it for rescaling.
fn spawn_style_sample(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    content: &str,
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
    scaled: bool,
) -> Entity {
    let binding = style
        .resolved_binding_color()
        .unwrap_or(CupertinoColors::LABEL);
    let entity = cx
        .commands
        .spawn((
            Text::new(content),
            TextFont {
                font_size: FontSize::Px(theme.scaled_style_size(style)),
                weight: FontWeight(style.font_weight),
                style: style.font_style.unwrap_or_default(),
                font_features: style.font_features.clone().unwrap_or_default(),
                font_variations: style.resolved_font_variations(),
                ..default()
            },
            TextColor(theme.resolved_color(&binding)),
            CupertinoTextColor(binding),
            LetterSpacing::Px(style.letter_spacing),
            Node {
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    if let Some(line_height) = style.resolved_line_height() {
        cx.commands.entity(entity).insert(line_height);
    }
    if style.decoration.is_underline() {
        cx.commands.entity(entity).insert(Underline);
    }
    if style.decoration.is_strikethrough() {
        cx.commands.entity(entity).insert(Strikethrough);
    }
    if let Some(color) = style.resolved_decoration_color(theme) {
        cx.commands
            .entity(entity)
            .insert((UnderlineColor(color), StrikethroughColor(color)));
    }
    if let Some(background) = style.resolved_background_color(theme) {
        cx.commands
            .entity(entity)
            .insert(TextBackgroundColor(background));
    }
    if scaled {
        cx.commands.entity(entity).insert(ScaledSample {
            base_size: style.font_size,
        });
    }
    entity
}

/// Writes the resolved factor to `theme` and resizes every tracked specimen.
fn apply_scale(
    mode: u32,
    base: f32,
    theme: &mut CupertinoThemeData,
    fonts: &mut Query<(&ScaledSample, &mut TextFont)>,
    status: &mut Query<&mut Text, With<ScaleStatus>>,
) {
    let factor = compute_factor(mode, base);
    theme.text_scale = factor;
    for (sample, mut font) in fonts.iter_mut() {
        font.font_size = FontSize::Px(theme.scaled_font_size(sample.base_size));
    }
    for mut text in status.iter_mut() {
        text.0 = scale_status_text(mode, base, factor);
    }
}

/// Stores the slider value as the base scale and reapplies scaling.
fn on_scale_slider_changed(
    changed: On<CupertinoSliderChanged>,
    mut theme: ResMut<CupertinoThemeData>,
    mut states: Query<&mut ScaleDemoState>,
    mut fonts: Query<(&ScaledSample, &mut TextFont)>,
    mut status: Query<&mut Text, With<ScaleStatus>>,
) {
    for mut state in states.iter_mut() {
        state.base = changed.value;
        apply_scale(state.mode, state.base, &mut theme, &mut fonts, &mut status);
    }
}

/// Stores the selected mode and reapplies scaling at the current base.
fn on_scale_mode_changed(
    changed: On<CupertinoSegmentedChanged>,
    mut theme: ResMut<CupertinoThemeData>,
    mut states: Query<&mut ScaleDemoState>,
    mut fonts: Query<(&ScaledSample, &mut TextFont)>,
    mut status: Query<&mut Text, With<ScaleStatus>>,
) {
    for mut state in states.iter_mut() {
        state.mode = changed.value;
        apply_scale(state.mode, state.base, &mut theme, &mut fonts, &mut status);
    }
}

//! Theme, color, contrast, scope, and transition samples
//! (MD3-F01, F02, F03, F11, F12).

use bevy::color::Alpha;
use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy::ui::RepeatedGridTrack;
use bevy_ui_material::components::actions::{Md3ButtonVariant, Md3CommonButton};
use bevy_ui_material::components::communication::Md3ProgressIndicator;
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::hct::{HctColor, TonalPalette, contrast_ratio};
use bevy_ui_material::foundations::state_property::Md3StateProperty;
use bevy_ui_material::{
    ContrastLevel, ElevationLevel, Md3CardThemeData, Md3ColorScheme, Md3Theme, Md3ThemeTransition,
    SchemeVariant, SemanticToken, ShapeSpec, TEXT_CONTRAST_PAIRS, ThemeBackgroundColor,
    ThemeElevation, ThemeMode, ThemeScope, ThemeTextColor, UI_CONTRAST_PAIRS, lerp_component_theme,
};

use super::helpers;
use crate::runtime::SampleContext;

pub(super) const SEEDS: [(&str, Color); 4] = [
    ("Baseline", Color::srgb_u8(0x67, 0x50, 0xA4)),
    ("Brand", Color::srgb_u8(0x38, 0x8E, 0x3C)),
    ("Ocean", Color::srgb_u8(0x00, 0x60, 0xAC)),
    ("Rose", Color::srgb_u8(0xB3, 0x26, 0x4A)),
];

/// Builds the one-line theme readout: appearance, variant, contrast, seed, and primary.
fn theme_summary(theme: &Md3Theme) -> String {
    let scheme = theme.color_scheme();
    format!(
        "{} · {:?} · {:?} contrast ({:.2}) · seed {} · primary {}",
        if theme.is_dark() { "Dark" } else { "Light" },
        theme.effective_variant(),
        theme.effective_contrast(),
        theme.effective_contrast_value(),
        helpers::hex(theme.effective_seed_color()),
        helpers::hex(scheme.primary),
    )
}

/// MD3-F01: Theme & Seed.
pub(super) fn spawn_theme_seed(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Theme & Seed",
        "Mutate Md3Theme live: pick a seed, switch appearance, and cycle variants and contrast while bound previews repaint.",
    );
    let status = helpers::status(
        cx,
        page,
        "Pick a seed swatch or toggle appearance; bound previews repaint without respawning.",
    );
    let readout = helpers::spawn_text(
        cx,
        page,
        theme_summary(cx.md3_theme),
        12.0,
        cx.md3_theme.color_scheme().on_surface_variant,
    );

    let controls = helpers::section(cx, page, "Live theme controls");
    let row = helpers::row(cx, controls);
    for (name, seed) in SEEDS {
        let button = helpers::action_button(cx, row, name);
        cx.commands.entity(button).observe(
            move |_: On<Activate>, mut theme: ResMut<Md3Theme>, mut texts: Query<&mut Text>| {
                theme.set_seed_color(seed);
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Seed set to {name} ({})", helpers::hex(seed)),
                );
                helpers::update_status(&mut texts, readout, theme_summary(&theme));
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
            helpers::update_status(&mut texts, readout, theme_summary(&theme));
        },
    );
    let variant = helpers::action_button(cx, row, "Cycle variant");
    cx.commands.entity(variant).observe(
        move |_: On<Activate>, mut theme: ResMut<Md3Theme>, mut texts: Query<&mut Text>| {
            let index = SchemeVariant::ALL
                .iter()
                .position(|candidate| *candidate == theme.effective_variant())
                .map_or(0, |index| (index + 1) % SchemeVariant::ALL.len());
            let next = SchemeVariant::ALL[index];
            theme.set_variant(next);
            helpers::update_status(&mut texts, status, format!("Variant: {next:?}"));
            helpers::update_status(&mut texts, readout, theme_summary(&theme));
        },
    );
    let contrast = helpers::action_button(cx, row, "Cycle contrast");
    cx.commands.entity(contrast).observe(
        move |_: On<Activate>, mut theme: ResMut<Md3Theme>, mut texts: Query<&mut Text>| {
            let index = ContrastLevel::ALL
                .iter()
                .position(|candidate| *candidate == theme.effective_contrast())
                .map_or(0, |index| (index + 1) % ContrastLevel::ALL.len());
            let next = ContrastLevel::ALL[index];
            theme.set_contrast(next);
            helpers::update_status(&mut texts, status, format!("Contrast level: {next:?}"));
            helpers::update_status(&mut texts, readout, theme_summary(&theme));
        },
    );

    let preview = helpers::section(cx, page, "Live token preview");
    let panel = helpers::bound_panel(cx, preview, SemanticToken::Surface, 16.0);
    helpers::bound_text(
        cx,
        panel,
        "Surface / OnSurface follow the active Md3Theme",
        16.0,
        SemanticToken::OnSurface,
    );
    let swatches = helpers::row(cx, panel);
    for token in [
        SemanticToken::Primary,
        SemanticToken::OnPrimary,
        SemanticToken::SecondaryContainer,
        SemanticToken::Tertiary,
        SemanticToken::Error,
        SemanticToken::SurfaceContainerHigh,
        SemanticToken::Outline,
    ] {
        let item = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(140.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: Val::Px(8.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                ChildOf(swatches),
            ))
            .id();
        helpers::bound_swatch(cx, item, 110.0, 30.0, token);
        helpers::bound_text(
            cx,
            item,
            format!("{token:?}"),
            11.0,
            SemanticToken::OnSurfaceVariant,
        );
    }
    helpers::caption(
        cx,
        preview,
        "Bound entities carry ThemeBackgroundColor / ThemeTextColor and update through sync_theme_colors_system.",
    );
}

/// MD3-F02: Color System, HCT & Roles.
pub(super) fn spawn_color_system(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Color System, HCT & Roles",
        "Inspect HCT seed coordinates, tonal palette ramps, scheme variants, role swatches, and per-role overrides.",
    );
    let status = helpers::status(
        cx,
        page,
        "Cycle the seed, variant, or appearance and watch every role swatch update live.",
    );
    let readout = helpers::spawn_text(
        cx,
        page,
        hct_summary(cx.md3_theme),
        12.0,
        cx.md3_theme.color_scheme().on_surface_variant,
    );

    let controls = helpers::section(cx, page, "HCT & variant controls");
    let row = helpers::row(cx, controls);

    let appearance = helpers::action_button(cx, row, "Toggle appearance");
    cx.commands.entity(appearance).observe(
        move |_: On<Activate>, mut theme: ResMut<Md3Theme>, mut texts: Query<&mut Text>| {
            let mode = if theme.is_dark() {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            };
            theme.set_mode(mode);
            helpers::update_status(&mut texts, status, format!("Appearance: {mode:?}"));
            helpers::update_status(&mut texts, readout, hct_summary(&theme));
        },
    );
    let variant = helpers::action_button(cx, row, "Cycle variant");
    cx.commands.entity(variant).observe(
        move |_: On<Activate>, mut theme: ResMut<Md3Theme>, mut texts: Query<&mut Text>| {
            let index = SchemeVariant::ALL
                .iter()
                .position(|candidate| *candidate == theme.effective_variant())
                .map_or(0, |index| (index + 1) % SchemeVariant::ALL.len());
            let next = SchemeVariant::ALL[index];
            theme.set_variant(next);
            helpers::update_status(&mut texts, status, format!("Variant: {next:?}"));
            helpers::update_status(&mut texts, readout, hct_summary(&theme));
        },
    );
    let override_button = helpers::action_button(cx, row, "Toggle primary override");
    cx.commands.entity(override_button).observe(
        move |_: On<Activate>, mut theme: ResMut<Md3Theme>, mut texts: Query<&mut Text>| {
            let overridden = theme
                .color_overrides
                .iter()
                .any(|(token, _)| *token == SemanticToken::Primary);
            if overridden {
                theme
                    .color_overrides
                    .retain(|(token, _)| *token != SemanticToken::Primary);
                helpers::update_status(&mut texts, status, "Primary override cleared");
            } else {
                let accent = theme.color_scheme().tertiary;
                theme.color_overrides.push((SemanticToken::Primary, accent));
                helpers::update_status(&mut texts, status, "Primary override pinned to tertiary");
            }
            helpers::update_status(&mut texts, readout, hct_summary(&theme));
        },
    );

    let ramps_section = helpers::section(cx, page, "Tonal palette ramps (tones 0–100)");
    let ramp_host = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..default()
            },
            ChildOf(ramps_section),
        ))
        .id();
    let seed_host = ramp_host;
    let seed_button = helpers::action_button(cx, row, "Cycle seed swatch");
    cx.commands.entity(seed_button).observe(
        move |_: On<Activate>,
              mut commands: Commands,
              mut theme: ResMut<Md3Theme>,
              mut texts: Query<&mut Text>,
              children: Query<&Children>| {
            let index = SEEDS
                .iter()
                .position(|(_, seed)| *seed == theme.effective_seed_color())
                .map_or(0, |index| (index + 1) % SEEDS.len());
            theme.set_seed_color(SEEDS[index].1);
            rebuild_ramps(&mut commands, &children, seed_host, &theme);
            helpers::update_status(&mut texts, status, format!("Seed: {}", SEEDS[index].0));
            helpers::update_status(&mut texts, readout, hct_summary(&theme));
        },
    );
    let theme = cx.md3_theme;
    cx.commands.entity(ramp_host).with_children(|spawner| {
        spawn_ramps_in(spawner, theme);
    });

    let roles = helpers::section(cx, page, "Resolved semantic roles (bound live)");
    let role_row = helpers::row(cx, roles);
    for token in [
        SemanticToken::Primary,
        SemanticToken::OnPrimary,
        SemanticToken::PrimaryContainer,
        SemanticToken::OnPrimaryContainer,
        SemanticToken::Secondary,
        SemanticToken::SecondaryContainer,
        SemanticToken::Tertiary,
        SemanticToken::TertiaryContainer,
        SemanticToken::Error,
        SemanticToken::ErrorContainer,
        SemanticToken::Surface,
        SemanticToken::OnSurface,
        SemanticToken::OnSurfaceVariant,
        SemanticToken::SurfaceContainerLow,
        SemanticToken::SurfaceContainer,
        SemanticToken::SurfaceContainerHigh,
        SemanticToken::SurfaceContainerHighest,
        SemanticToken::Outline,
        SemanticToken::OutlineVariant,
        SemanticToken::InverseSurface,
        SemanticToken::InverseOnSurface,
        SemanticToken::SurfaceDim,
        SemanticToken::SurfaceBright,
    ] {
        let item = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(168.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                ChildOf(role_row),
            ))
            .id();
        helpers::bound_swatch(cx, item, 160.0, 24.0, token);
        helpers::caption(cx, item, format!("{token:?}"));
    }
    helpers::caption(
        cx,
        roles,
        format!(
            "Md3ColorScheme exposes {} seed-derived roles; Scrim and Shadow are optional overrides.",
            SemanticToken::ALL.len()
        ),
    );
}

/// Formats the seed's HCT coordinates with the current scheme state and override flag.
fn hct_summary(theme: &Md3Theme) -> String {
    let hct = HctColor::from_color(theme.effective_seed_color());
    let overridden = theme
        .color_overrides
        .iter()
        .any(|(token, _)| *token == SemanticToken::Primary);
    format!(
        "HCT hue {:.1}° · chroma {:.1} · tone {:.1} · {} · {:?} · primary {} · override {}",
        hct.hue,
        hct.chroma,
        hct.tone,
        if theme.is_dark() { "Dark" } else { "Light" },
        theme.effective_variant(),
        helpers::hex(theme.color_scheme().primary),
        if overridden { "on" } else { "off" }
    )
}

/// Despawns a ramp host's children and respawns the tonal ramps for the new seed.
fn rebuild_ramps(
    commands: &mut Commands,
    children: &Query<&Children>,
    host: Entity,
    theme: &Md3Theme,
) {
    if let Ok(kids) = children.get(host) {
        for child in kids {
            commands.entity(*child).despawn();
        }
    }
    let theme = theme.clone();
    commands.entity(host).with_children(|spawner| {
        spawn_ramps_in(spawner, &theme);
    });
}

/// Spawns one row per tonal palette with swatches for tones 0 through 100.
fn spawn_ramps_in(spawner: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    let hct = HctColor::from_color(theme.effective_seed_color());
    let palettes = [
        ("Primary", TonalPalette::new(hct.hue, 36.0)),
        ("Secondary", TonalPalette::new(hct.hue, 16.0)),
        ("Tertiary", TonalPalette::new(hct.hue + 60.0, 24.0)),
        ("Neutral", TonalPalette::new(hct.hue, 6.0)),
        ("Error", TonalPalette::new(25.0, 84.0)),
    ];
    for (name, palette) in palettes {
        spawner
            .spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(4.0),
                row_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|row_spawner| {
                row_spawner.spawn((
                    Text::new(name),
                    TextFont {
                        font_size: FontSize::Px(theme.scaled_sp(11.0)),
                        ..default()
                    },
                    TextColor(theme.color_scheme().on_surface_variant),
                    Node {
                        width: Val::Px(64.0),
                        max_width: Val::Percent(100.0),
                        ..default()
                    },
                ));
                for tone in (0..=100).step_by(10) {
                    row_spawner.spawn((
                        Node {
                            width: Val::Px(28.0),
                            max_width: Val::Percent(100.0),
                            height: Val::Px(18.0),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(palette.tone(tone as u8)),
                        BorderColor::all(theme.color_scheme().outline_variant),
                    ));
                }
            });
    }
}

/// MD3-F03: Contrast & Accessible Pairs.
pub(super) fn spawn_contrast_pairs(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Contrast & Accessible Pairs",
        "Measure every required text and UI contrast pair against the active contrast level, seed, and variant.",
    );
    let status = helpers::status(
        cx,
        page,
        "Cycle contrast levels or nudge the continuous contrast; every ratio updates live.",
    );
    let readout = helpers::spawn_text(
        cx,
        page,
        contrast_summary(cx.md3_theme),
        12.0,
        cx.md3_theme.color_scheme().on_surface_variant,
    );

    let controls = helpers::section(cx, page, "Contrast controls");
    let row = helpers::row(cx, controls);
    let cycle = helpers::action_button(cx, row, "Cycle contrast level");
    cx.commands.entity(cycle).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut texts: Query<&mut Text, Without<ContrastPairLabel>>,
              mut pairs: Query<(&ContrastPairLabel, &mut Text), Without<ContrastReadout>>| {
            let index = ContrastLevel::ALL
                .iter()
                .position(|candidate| *candidate == theme.effective_contrast())
                .map_or(0, |index| (index + 1) % ContrastLevel::ALL.len());
            let next = ContrastLevel::ALL[index];
            theme.set_contrast(next);
            refresh_pairs(&theme, &mut pairs);
            helpers::update_status(&mut texts, status, format!("Contrast level: {next:?}"));
            helpers::update_status(&mut texts, readout, contrast_summary(&theme));
        },
    );
    let lower = helpers::action_button(cx, row, "Continuous -0.25");
    cx.commands.entity(lower).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut texts: Query<&mut Text, Without<ContrastPairLabel>>,
              mut pairs: Query<(&ContrastPairLabel, &mut Text), Without<ContrastReadout>>| {
            let next = (theme.effective_contrast_value() - 0.25).clamp(-1.0, 1.0);
            theme.set_contrast_value(Some(next));
            refresh_pairs(&theme, &mut pairs);
            helpers::update_status(
                &mut texts,
                status,
                format!("Continuous contrast: {next:.2}"),
            );
            helpers::update_status(&mut texts, readout, contrast_summary(&theme));
        },
    );
    let higher = helpers::action_button(cx, row, "Continuous +0.25");
    cx.commands.entity(higher).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut texts: Query<&mut Text, Without<ContrastPairLabel>>,
              mut pairs: Query<(&ContrastPairLabel, &mut Text), Without<ContrastReadout>>| {
            let next = (theme.effective_contrast_value() + 0.25).clamp(-1.0, 1.0);
            theme.set_contrast_value(Some(next));
            refresh_pairs(&theme, &mut pairs);
            helpers::update_status(
                &mut texts,
                status,
                format!("Continuous contrast: {next:.2}"),
            );
            helpers::update_status(&mut texts, readout, contrast_summary(&theme));
        },
    );
    let seed = helpers::action_button(cx, row, "Next seed");
    cx.commands.entity(seed).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut texts: Query<&mut Text, Without<ContrastPairLabel>>,
              mut pairs: Query<(&ContrastPairLabel, &mut Text), Without<ContrastReadout>>| {
            let index = SEEDS
                .iter()
                .position(|(_, candidate)| *candidate == theme.effective_seed_color())
                .map_or(0, |index| (index + 1) % SEEDS.len());
            theme.set_seed_color(SEEDS[index].1);
            refresh_pairs(&theme, &mut pairs);
            helpers::update_status(&mut texts, status, format!("Seed: {}", SEEDS[index].0));
            helpers::update_status(&mut texts, readout, contrast_summary(&theme));
        },
    );
    let variant = helpers::action_button(cx, row, "Cycle variant");
    cx.commands.entity(variant).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut texts: Query<&mut Text, Without<ContrastPairLabel>>,
              mut pairs: Query<(&ContrastPairLabel, &mut Text), Without<ContrastReadout>>| {
            let index = SchemeVariant::ALL
                .iter()
                .position(|candidate| *candidate == theme.effective_variant())
                .map_or(0, |index| (index + 1) % SchemeVariant::ALL.len());
            let next = SchemeVariant::ALL[index];
            theme.set_variant(next);
            refresh_pairs(&theme, &mut pairs);
            helpers::update_status(&mut texts, status, format!("Variant: {next:?}"));
            helpers::update_status(&mut texts, readout, contrast_summary(&theme));
        },
    );
    cx.commands.entity(readout).insert(ContrastReadout);

    let pairs_section = helpers::section(cx, page, "Required contrast pairs");
    let grid = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(16.0),
                row_gap: Val::Px(2.0),
                ..default()
            },
            ChildOf(pairs_section),
        ))
        .id();
    let pair_column = |cx: &mut SampleContext<'_, '_, '_>| {
        cx.commands
            .spawn((
                Node {
                    width: Val::Percent(49.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: Val::Px(8.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                ChildOf(grid),
            ))
            .id()
    };
    let col_a = pair_column(cx);
    let col_b = pair_column(cx);
    for (index, (bg, fg)) in TEXT_CONTRAST_PAIRS.into_iter().enumerate() {
        let parent = if index % 2 == 0 { col_a } else { col_b };
        spawn_pair_row(cx, parent, bg, fg, false);
    }
    for (index, (bg, fg)) in UI_CONTRAST_PAIRS.into_iter().enumerate() {
        let parent = if index % 2 == 0 { col_a } else { col_b };
        spawn_pair_row(cx, parent, bg, fg, true);
    }
    helpers::caption(
        cx,
        pairs_section,
        "Ratios use WCAG 2.1 relative luminance; explicit role overrides bypass these guarantees.",
    );
}

/// Marks the summary text that reports the current contrast targets.
#[derive(Component)]
struct ContrastReadout;

/// Identifies a contrast pair row so its ratio text can be recomputed.
#[derive(Component, Clone, Copy)]
struct ContrastPairLabel {
    bg: SemanticToken,
    fg: SemanticToken,
    ui: bool,
}

/// Summarises appearance, contrast level, text and UI targets, and the current seed.
fn contrast_summary(theme: &Md3Theme) -> String {
    let level = ContrastLevel::from_contrast_level(theme.effective_contrast_value());
    format!(
        "{} · contrast {:?} (continuous {:.2}) · text target {:.1}:1 · UI target {:.1}:1 · seed {}",
        if theme.is_dark() { "Dark" } else { "Light" },
        theme.effective_contrast(),
        theme.effective_contrast_value(),
        level.min_text_ratio(),
        level.min_ui_ratio(),
        helpers::hex(theme.effective_seed_color()),
    )
}

/// Formats one pair's measured contrast ratio and whether it meets the level's target.
fn pair_ratio_text(theme: &Md3Theme, bg: SemanticToken, fg: SemanticToken, ui: bool) -> String {
    let scheme = theme.color_scheme();
    let ratio = contrast_ratio(scheme.color(bg), scheme.color(fg));
    let level = ContrastLevel::from_contrast_level(theme.effective_contrast_value());
    let target = if ui {
        level.min_ui_ratio()
    } else {
        level.min_text_ratio()
    };
    format!(
        "{bg:?} / {fg:?}: {ratio:.2}:1 {} ({target:.1})",
        if ratio + 0.01 >= target {
            "PASS"
        } else {
            "LOW"
        }
    )
}

/// Recomputes every contrast pair label against the current theme.
fn refresh_pairs<F: bevy::ecs::query::QueryFilter>(
    theme: &Md3Theme,
    pairs: &mut Query<(&ContrastPairLabel, &mut Text), F>,
) {
    for (pair, mut text) in pairs.iter_mut() {
        text.0 = pair_ratio_text(theme, pair.bg, pair.fg, pair.ui);
    }
}

/// Spawns a preview swatch and a ratio label for one background/foreground pair.
fn spawn_pair_row(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    bg: SemanticToken,
    fg: SemanticToken,
    ui: bool,
) {
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    let row = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(420.0),
                max_width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(4.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let preview = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(42.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(20.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(scheme.color(bg)),
            BorderColor::all(scheme.outline_variant),
            ThemeBackgroundColor::new(bg),
            ChildOf(row),
        ))
        .id();
    cx.commands.spawn((
        Text::new("Aa"),
        TextFont {
            font_size: FontSize::Px(11.0),
            ..default()
        },
        TextColor(scheme.color(fg)),
        ThemeTextColor::new(fg),
        ChildOf(preview),
    ));
    let label = cx
        .commands
        .spawn((
            Text::new(pair_ratio_text(theme, bg, fg, ui)),
            TextFont {
                font_size: FontSize::Px(11.0),
                ..default()
            },
            TextColor(scheme.on_surface),
            ContrastPairLabel { bg, fg, ui },
            ChildOf(row),
        ))
        .id();
    let _ = label;
}

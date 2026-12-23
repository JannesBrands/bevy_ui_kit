//! Direction/locale/RTL and Material Symbols icon samples (MD3-F20, F21).

use bevy::asset::AssetServer;
use bevy::color::Alpha;
use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy::text::{FontSize, FontVariationTag, FontVariations, FontWeight};
use bevy_ui_foundation::date::{
    Locale, WeekdayWidth, civil_date, first_weekday_of_locale, format_date_medium, format_weekday,
};
use bevy_ui_material::core::a11y::{
    Md3LogicalEdge, Md3PhysicalEdge, mirror_alignment, mirror_edge_insets,
    resolve_horizontal_direction, resolve_logical_edge,
};
use bevy_ui_material::core::assets::{
    Md3IconFontOverride, Md3IconGlyph, Md3IconId, Md3IconRegistry, Md3IconResolution,
};
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::core::layout::{Md3Align, Md3EdgeInsets};
use bevy_ui_material::{
    LayoutDirection, Md3ButtonIcon, Md3IconThemeData, Md3Theme, SemanticToken, ShapeSpec,
    material_symbol_glyph,
};

use super::helpers;
use crate::runtime::SampleContext;

/// Entities and locale cursor for the direction preview on the page.
#[derive(Component)]
struct DirectionDemo {
    readout: Entity,
    preview_row: Entity,
    corner_box: Entity,
    locale_index: usize,
}

const LOCALES: [&str; 5] = ["en-US", "ar-EG", "he-IL", "de-DE", "ja-JP"];

/// Builds the readout text for direction, locale heuristic, logical edges, and date.
fn direction_summary(theme: &Md3Theme) -> String {
    let direction = theme.direction;
    let locale = &theme.locale;
    let locale_rtl = locale.direction().is_rtl();
    let edges = Md3EdgeInsets::new(8.0, 16.0, 8.0, 4.0);
    let mirrored = mirror_edge_insets(edges, direction);
    let start_edge = resolve_logical_edge(Md3LogicalEdge::Start, direction);
    let end_edge = resolve_logical_edge(Md3LogicalEdge::End, direction);
    let start_align = mirror_alignment(Md3Align::Start, direction);
    let date_text = civil_date(2026, 8, 31).map_or_else(
        || "2026-08-31".to_owned(),
        |date| {
            format!(
                "{} ({}) · week starts {}",
                format_date_medium(date, locale),
                format_weekday(date, locale, WeekdayWidth::Wide),
                format!("{:?}", first_weekday_of_locale(locale))
            )
        },
    );
    format!(
        "direction {:?} (sign {:+.0}) · locale {} (heuristic {}) · Start→{:?} End→{:?} · align {:?} · insets L/R {:.0}/{:.0} → {:.0}/{:.0} · {date_text}",
        direction,
        theme.direction_sign(),
        locale.as_str(),
        if locale_rtl { "RTL" } else { "LTR" },
        start_edge,
        end_edge,
        start_align,
        edges.left,
        edges.right,
        mirrored.left,
        mirrored.right,
    )
}

/// Repaints the readout, row order, and corner radii for the current direction.
fn refresh_direction_preview(
    theme: &Md3Theme,
    demo: &DirectionDemo,
    texts: &mut Query<&mut Text>,
    nodes: &mut Query<&mut Node>,
) {
    helpers::update_status(texts, demo.readout, direction_summary(theme));
    let rtl = theme.direction.is_rtl();
    if let Ok(mut row) = nodes.get_mut(demo.preview_row) {
        row.flex_direction = if rtl {
            FlexDirection::RowReverse
        } else {
            FlexDirection::Row
        };
    }
    if let Ok(mut box_node) = nodes.get_mut(demo.corner_box) {
        let spec = ShapeSpec::corners([4.0, 8.0, 12.0, 16.0]).resolve(theme.direction);
        let radii = spec.radii();
        box_node.border_radius = BorderRadius::px(radii[0], radii[1], radii[2], radii[3]);
    }
}

/// MD3-F20: Direction, Locale & RTL.
pub(super) fn spawn_direction_locale(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Direction, Locale & RTL",
        "Toggle LTR/RTL and switch locales to compare logical edge resolution, mirrored alignment, asymmetric shapes, dates, and week start.",
    );
    let status = helpers::status(
        cx,
        page,
        "Toggle direction, cycle locales, or sync direction from the locale heuristic.",
    );
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    let readout = helpers::spawn_text(
        cx,
        page,
        direction_summary(theme),
        12.0,
        scheme.on_surface_variant,
    );

    let preview = helpers::section(cx, page, "Logical Start / End preview");
    let preview_row = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                column_gap: Val::Px(10.0),
                ..default()
            },
            ChildOf(preview),
        ))
        .id();
    for (label, token, on_token) in [
        ("Start", SemanticToken::Primary, SemanticToken::OnPrimary),
        (
            "Middle",
            SemanticToken::SecondaryContainer,
            SemanticToken::OnSecondaryContainer,
        ),
        ("End", SemanticToken::Tertiary, SemanticToken::OnTertiary),
    ] {
        let chip = cx
            .commands
            .spawn((
                Node {
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(scheme.color(token)),
                bevy_ui_material::ThemeBackgroundColor::new(token),
                ChildOf(preview_row),
            ))
            .id();
        helpers::bound_text(cx, chip, label, 12.0, on_token);
    }
    let corner_box = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(120.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(64.0),
                padding: UiRect::all(Val::Px(8.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::px(4.0, 8.0, 12.0, 16.0),
                ..default()
            },
            BackgroundColor(scheme.tertiary_container),
            ChildOf(preview),
        ))
        .id();
    helpers::spawn_text(
        cx,
        corner_box,
        "corners [4, 8, 12, 16]",
        10.0,
        scheme.on_tertiary_container,
    );

    let demo = DirectionDemo {
        readout,
        preview_row,
        corner_box,
        locale_index: 0,
    };
    let controls = helpers::section(cx, page, "Direction & locale controls");
    let row = helpers::row(cx, controls);
    let toggle = helpers::action_button(cx, row, "Toggle LTR / RTL");
    cx.commands.entity(toggle).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              demos: Query<&DirectionDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let next = if theme.direction.is_rtl() {
                LayoutDirection::Ltr
            } else {
                LayoutDirection::Rtl
            };
            theme.set_direction(next);
            if let Ok(demo) = demos.single() {
                refresh_direction_preview(&theme, demo, &mut texts, &mut nodes);
            }
            helpers::update_status(
                &mut texts,
                status,
                format!("Theme direction: {:?}", theme.direction),
            );
        },
    );
    let locale = helpers::action_button(cx, row, "Cycle locale");
    cx.commands.entity(locale).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut DirectionDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.locale_index = (demo.locale_index + 1) % LOCALES.len();
            let tag = LOCALES[demo.locale_index];
            theme.set_locale(Locale::parse(tag).unwrap_or_default());
            refresh_direction_preview(&theme, &demo, &mut texts, &mut nodes);
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Locale: {} · heuristic {}",
                    theme.locale.as_str(),
                    if theme.locale.direction().is_rtl() {
                        "RTL"
                    } else {
                        "LTR"
                    }
                ),
            );
        },
    );
    let sync = helpers::action_button(cx, row, "Sync direction from locale");
    cx.commands.entity(sync).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              demos: Query<&DirectionDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            let rtl = theme.locale.direction().is_rtl();
            theme.set_direction(if rtl {
                LayoutDirection::Rtl
            } else {
                LayoutDirection::Ltr
            });
            if let Ok(demo) = demos.single() {
                refresh_direction_preview(&theme, demo, &mut texts, &mut nodes);
            }
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Direction synced to locale {} → {:?}",
                    theme.locale.as_str(),
                    theme.direction
                ),
            );
        },
    );
    let clear = helpers::action_button(cx, row, "Reset LTR + en-US");
    cx.commands.entity(clear).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              demos: Query<&DirectionDemo>,
              mut texts: Query<&mut Text>,
              mut nodes: Query<&mut Node>| {
            theme.set_direction(LayoutDirection::Ltr);
            theme.set_locale(Locale::parse("en-US").unwrap_or_default());
            if let Ok(demo) = demos.single() {
                refresh_direction_preview(&theme, demo, &mut texts, &mut nodes);
            }
            helpers::update_status(&mut texts, status, "Reset to LTR + en-US");
        },
    );
    helpers::caption(
        cx,
        controls,
        "Locale::direction() is a heuristic and is not wired into theme.direction; hosts decide whether a locale flips layout.",
    );
    let _ = (
        resolve_horizontal_direction(theme),
        Md3PhysicalEdge::Left,
        mirror_alignment(Md3Align::Start, LayoutDirection::Rtl),
    );
    cx.commands.entity(page).insert(demo);
}

/// Marks a Material Symbols glyph text entity.
#[derive(Component)]
struct IconGlyph;

/// Keeps the icon id that a resolution label describes.
#[derive(Component)]
struct IconResolutionLabel(Md3IconId);

/// Icon variable-font axes and the readout entity for the icon sample.
#[derive(Component)]
struct IconDemo {
    size: f32,
    fill: f32,
    weight: f32,
    grade: f32,
    optical_size: f32,
    opacity: f32,
    readout: Entity,
}

const ICONS: [Md3IconId; 18] = [
    Md3IconId::Menu,
    Md3IconId::Search,
    Md3IconId::Home,
    Md3IconId::Settings,
    Md3IconId::Person,
    Md3IconId::Favorite,
    Md3IconId::Star,
    Md3IconId::Info,
    Md3IconId::Warning,
    Md3IconId::CalendarToday,
    Md3IconId::Schedule,
    Md3IconId::Add,
    Md3IconId::Edit,
    Md3IconId::Delete,
    Md3IconId::Share,
    Md3IconId::Check,
    Md3IconId::Close,
    Md3IconId::ChevronRight,
];

/// Formats the current icon axes, opacity, and glyph-map entry count.
fn icon_theme_summary(demo: &IconDemo, registry: &Md3IconRegistry) -> String {
    format!(
        "size {:.0} dp · fill {:.1} · weight {:.0} · grade {:.0} · optical {:.0} dp · opacity {:.2} · registry {} entries",
        demo.size,
        demo.fill,
        demo.weight,
        demo.grade,
        demo.optical_size,
        demo.opacity,
        registry.len()
    )
}

/// Pushes the demo's axes and opacity into `Md3Theme::icon_theme`.
fn apply_icon_theme(theme: &mut Md3Theme, demo: &IconDemo) {
    theme.icon_theme = Some(Md3IconThemeData {
        color: Some(SemanticToken::OnSurface),
        size_dp: Some(demo.size),
        fill: Some(demo.fill),
        weight: Some(demo.weight),
        grade: Some(demo.grade),
        optical_size_dp: Some(demo.optical_size),
        opacity: Some(demo.opacity),
        apply_text_scaling: Some(false),
    });
}

/// Describes how the registry resolves an icon: glyph, fallback, or missing.
fn resolution_text(registry: &Md3IconRegistry, icon: &Md3IconId) -> String {
    match registry.resolve(icon) {
        Md3IconResolution::Glyph(glyph) => match glyph {
            Md3IconGlyph::Font(codepoint) => format!("Glyph U+{:04X}", *codepoint as u32),
            Md3IconGlyph::Texture(_) => "Texture".to_owned(),
            _ => "Glyph".to_owned(),
        },
        Md3IconResolution::Geometric(fallback) => format!("Geometric {fallback:?}"),
        Md3IconResolution::Missing => "Missing".to_owned(),
        _ => "Unknown".to_owned(),
    }
}

/// Rewrites every resolution label after the glyph map changes.
fn refresh_resolution_labels(
    registry: &Md3IconRegistry,
    labels: &mut Query<(&IconResolutionLabel, &mut Text)>,
) {
    for (label, mut text) in labels.iter_mut() {
        text.0 = resolution_text(registry, &label.0);
    }
}

/// Applies size, weight, variations, and opacity to every glyph.
fn refresh_icon_visuals(
    theme: &Md3Theme,
    demo: &IconDemo,
    fonts: &mut Query<&mut TextFont, With<IconGlyph>>,
    colors: &mut Query<&mut TextColor, With<IconGlyph>>,
) {
    let color = theme
        .color_scheme()
        .on_surface
        .with_alpha(demo.opacity.clamp(0.0, 1.0));
    for mut font in fonts.iter_mut() {
        font.font_size = FontSize::Px(theme.scaled_sp(demo.size));
        font.weight = FontWeight(demo.weight.clamp(1.0, 1000.0) as u16);
        font.font_variations = FontVariations::builder()
            .set(FontVariationTag::new(b"FILL"), demo.fill)
            .set(FontVariationTag::new(b"GRDE"), demo.grade)
            .set(FontVariationTag::new(b"opsz"), demo.optical_size)
            .build();
    }
    for mut text_color in colors.iter_mut() {
        text_color.0 = color;
    }
}

/// Loads the Material Symbols font and installs a default glyph map if empty.
fn install_icon_assets(commands: &mut Commands) {
    commands.queue(|world: &mut World| {
        let font = world
            .get_resource::<AssetServer>()
            .map(|server| server.load::<Font>("fonts/MaterialSymbolsRounded.ttf"));
        if let Some(handle) = font {
            world.insert_resource(Md3IconFontOverride::new(handle));
        }
        if let Some(mut registry) = world.get_resource_mut::<Md3IconRegistry>() {
            if registry.is_empty() {
                *registry = Md3IconRegistry::with_default_assets();
            }
        } else {
            world.insert_resource(Md3IconRegistry::with_default_assets());
        }
    });
}

/// MD3-F21: Icons & Material Symbols.
pub(super) fn spawn_icons_symbols(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Icons & Material Symbols",
        "Browse Md3IconId glyphs, inspect glyph versus geometric-fallback resolution, and vary icon theme size, weight, and opacity; fill, grade, and optical size update the theme and glyph font variations.",
    );
    let status = helpers::status(
        cx,
        page,
        "Adjust icon axes, clear or load the default glyph map, and register a custom glyph.",
    );
    install_icon_assets(cx.commands);
    let theme = cx.md3_theme;
    let scheme = theme.color_scheme();
    let readout = helpers::spawn_text(
        cx,
        page,
        "size 24 dp · fill 0.0 · weight 400 · grade 0 · optical 48 dp · opacity 1.00",
        12.0,
        scheme.on_surface_variant,
    );

    let grid_section = helpers::section(cx, page, "Material Symbols grid");
    let grid = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(grid_section),
        ))
        .id();
    let mut icons = ICONS.to_vec();
    icons.push(Md3IconId::custom("rocket"));
    let initial_registry = Md3IconRegistry::with_default_assets();
    for icon in icons {
        let cell = cx
            .commands
            .spawn((
                Node {
                    width: Val::Px(92.0),
                    max_width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(2.0),
                    padding: UiRect::all(Val::Px(6.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(scheme.surface_container),
                ChildOf(grid),
            ))
            .id();
        let glyph_entity = cx
            .commands
            .spawn((
                Text::new(material_symbol_glyph(&icon)),
                TextFont {
                    font_size: FontSize::Px(theme.scaled_sp(24.0)),
                    ..default()
                },
                TextColor(scheme.on_surface),
                Md3ButtonIcon { icon: icon.clone() },
                IconGlyph,
                ChildOf(cell),
            ))
            .id();
        let _ = glyph_entity;
        helpers::caption(cx, cell, icon.name());
        let resolution = cx
            .commands
            .spawn((
                Text::new(resolution_text(&initial_registry, &icon)),
                TextFont {
                    font_size: FontSize::Px(9.0),
                    ..default()
                },
                TextColor(scheme.on_surface_variant),
                IconResolutionLabel(icon),
                ChildOf(cell),
            ))
            .id();
        let _ = resolution;
    }

    let demo = IconDemo {
        size: 24.0,
        fill: 0.0,
        weight: 400.0,
        grade: 0.0,
        optical_size: 48.0,
        opacity: 1.0,
        readout,
    };
    let controls = helpers::section(cx, page, "Icon theme and registry controls");
    let row = helpers::row(cx, controls);
    let size = helpers::action_button(cx, row, "Cycle icon size");
    cx.commands.entity(size).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut IconDemo>,
              registry: Res<Md3IconRegistry>,
              mut fonts: Query<&mut TextFont, With<IconGlyph>>,
              mut colors: Query<&mut TextColor, With<IconGlyph>>,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.size = match demo.size {
                s if s < 22.0 => 24.0,
                s if s < 28.0 => 32.0,
                s if s < 36.0 => 40.0,
                _ => 20.0,
            };
            apply_icon_theme(&mut theme, &demo);
            refresh_icon_visuals(&theme, &demo, &mut fonts, &mut colors);
            helpers::update_status(
                &mut texts,
                demo.readout,
                icon_theme_summary(&demo, &registry),
            );
            helpers::update_status(
                &mut texts,
                status,
                format!("Icon size: {:.0} dp", demo.size),
            );
        },
    );
    let fill = helpers::action_button(cx, row, "Toggle fill axis");
    cx.commands.entity(fill).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut IconDemo>,
              registry: Res<Md3IconRegistry>,
              mut fonts: Query<&mut TextFont, With<IconGlyph>>,
              mut colors: Query<&mut TextColor, With<IconGlyph>>,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.fill = if demo.fill > 0.5 { 0.0 } else { 1.0 };
            apply_icon_theme(&mut theme, &demo);
            refresh_icon_visuals(&theme, &demo, &mut fonts, &mut colors);
            helpers::update_status(
                &mut texts,
                demo.readout,
                icon_theme_summary(&demo, &registry),
            );
            helpers::update_status(&mut texts, status, format!("Icon fill: {:.1}", demo.fill));
        },
    );
    let weight = helpers::action_button(cx, row, "Cycle weight axis");
    cx.commands.entity(weight).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut IconDemo>,
              registry: Res<Md3IconRegistry>,
              mut fonts: Query<&mut TextFont, With<IconGlyph>>,
              mut colors: Query<&mut TextColor, With<IconGlyph>>,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.weight = match demo.weight {
                w if w < 350.0 => 400.0,
                w if w < 500.0 => 600.0,
                w if w < 650.0 => 700.0,
                _ => 300.0,
            };
            apply_icon_theme(&mut theme, &demo);
            refresh_icon_visuals(&theme, &demo, &mut fonts, &mut colors);
            helpers::update_status(
                &mut texts,
                demo.readout,
                icon_theme_summary(&demo, &registry),
            );
            helpers::update_status(
                &mut texts,
                status,
                format!("Icon weight: {:.0}", demo.weight),
            );
        },
    );
    let grade = helpers::action_button(cx, row, "Cycle grade axis");
    cx.commands.entity(grade).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut IconDemo>,
              registry: Res<Md3IconRegistry>,
              mut fonts: Query<&mut TextFont, With<IconGlyph>>,
              mut colors: Query<&mut TextColor, With<IconGlyph>>,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.grade = match demo.grade {
                g if g < -10.0 => 0.0,
                g if g < 100.0 => 200.0,
                _ => -25.0,
            };
            apply_icon_theme(&mut theme, &demo);
            refresh_icon_visuals(&theme, &demo, &mut fonts, &mut colors);
            helpers::update_status(
                &mut texts,
                demo.readout,
                icon_theme_summary(&demo, &registry),
            );
            helpers::update_status(&mut texts, status, format!("Icon grade: {:.0}", demo.grade));
        },
    );
    let optical = helpers::action_button(cx, row, "Cycle optical size");
    cx.commands.entity(optical).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut IconDemo>,
              registry: Res<Md3IconRegistry>,
              mut fonts: Query<&mut TextFont, With<IconGlyph>>,
              mut colors: Query<&mut TextColor, With<IconGlyph>>,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.optical_size = match demo.optical_size {
                o if o < 30.0 => 40.0,
                o if o < 44.0 => 48.0,
                o if o < 56.0 => 64.0,
                _ => 24.0,
            };
            apply_icon_theme(&mut theme, &demo);
            refresh_icon_visuals(&theme, &demo, &mut fonts, &mut colors);
            helpers::update_status(
                &mut texts,
                demo.readout,
                icon_theme_summary(&demo, &registry),
            );
            helpers::update_status(
                &mut texts,
                status,
                format!("Icon optical size: {:.0} dp", demo.optical_size),
            );
        },
    );
    let opacity = helpers::action_button(cx, row, "Cycle opacity");
    cx.commands.entity(opacity).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut IconDemo>,
              registry: Res<Md3IconRegistry>,
              mut fonts: Query<&mut TextFont, With<IconGlyph>>,
              mut colors: Query<&mut TextColor, With<IconGlyph>>,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.opacity = match demo.opacity {
                o if o > 0.9 => 0.75,
                o if o > 0.6 => 0.5,
                _ => 1.0,
            };
            apply_icon_theme(&mut theme, &demo);
            refresh_icon_visuals(&theme, &demo, &mut fonts, &mut colors);
            helpers::update_status(
                &mut texts,
                demo.readout,
                icon_theme_summary(&demo, &registry),
            );
            helpers::update_status(
                &mut texts,
                status,
                format!("Icon opacity: {:.2}", demo.opacity),
            );
        },
    );

    let registry_row = helpers::row(cx, controls);
    let default_map = helpers::action_button(cx, registry_row, "Load default glyph map");
    cx.commands.entity(default_map).observe(
        move |_: On<Activate>,
              mut registry: ResMut<Md3IconRegistry>,
              demos: Query<&IconDemo>,
              mut texts: Query<&mut Text, Without<IconResolutionLabel>>,
              mut labels: Query<(&IconResolutionLabel, &mut Text)>| {
            *registry = Md3IconRegistry::with_default_assets();
            refresh_resolution_labels(&registry, &mut labels);
            if let Ok(demo) = demos.single() {
                helpers::update_status(
                    &mut texts,
                    demo.readout,
                    icon_theme_summary(demo, &registry),
                );
            }
            helpers::update_status(
                &mut texts,
                status,
                format!("Loaded default glyph map ({} entries)", registry.len()),
            );
        },
    );
    let clear_map = helpers::action_button(cx, registry_row, "Clear glyph registry");
    cx.commands.entity(clear_map).observe(
        move |_: On<Activate>,
              mut registry: ResMut<Md3IconRegistry>,
              demos: Query<&IconDemo>,
              mut texts: Query<&mut Text, Without<IconResolutionLabel>>,
              mut labels: Query<(&IconResolutionLabel, &mut Text)>| {
            *registry = Md3IconRegistry::new();
            refresh_resolution_labels(&registry, &mut labels);
            if let Ok(demo) = demos.single() {
                helpers::update_status(
                    &mut texts,
                    demo.readout,
                    icon_theme_summary(demo, &registry),
                );
            }
            helpers::update_status(
                &mut texts,
                status,
                "Registry cleared: essential marks resolve to geometric fallbacks, others are Missing",
            );
        },
    );
    let custom_glyph = helpers::action_button(cx, registry_row, "Register custom rocket glyph");
    cx.commands.entity(custom_glyph).observe(
        move |_: On<Activate>,
              mut registry: ResMut<Md3IconRegistry>,
              demos: Query<&IconDemo>,
              mut texts: Query<&mut Text, Without<IconResolutionLabel>>,
              mut labels: Query<(&IconResolutionLabel, &mut Text)>| {
            let codepoint = material_symbol_glyph(&Md3IconId::Star)
                .chars()
                .next()
                .unwrap_or('\u{2022}');
            registry.insert_glyph(Md3IconId::custom("rocket"), codepoint);
            refresh_resolution_labels(&registry, &mut labels);
            if let Ok(demo) = demos.single() {
                helpers::update_status(
                    &mut texts,
                    demo.readout,
                    icon_theme_summary(demo, &registry),
                );
            }
            helpers::update_status(
                &mut texts,
                status,
                "Registered custom \"rocket\" glyph (star codepoint)",
            );
        },
    );
    helpers::caption(
        cx,
        controls,
        "Named icons resolve to Material Symbols glyphs; essential marks have geometric fallbacks; unknown custom names are Missing until registered.",
    );
    // Update the resolution labels once after the first frame has installed
    // the default registry.
    cx.commands.queue(|world: &mut World| {
        if let Some(mut registry) = world.get_resource_mut::<Md3IconRegistry>() {
            if registry.is_empty() {
                *registry = Md3IconRegistry::with_default_assets();
            }
        }
    });
    cx.commands.entity(page).insert(demo);
}

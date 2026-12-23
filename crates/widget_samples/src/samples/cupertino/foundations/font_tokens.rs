//! `CUP-F10`: Font Registry & Design Tokens (`cupertino-font-registry-design-tokens`).

use bevy::asset::AssetServer;
use bevy::ecs::world::World;
use bevy::prelude::*;
use bevy::text::{Font, FontSource, TextFont};
use bevy_ui_cupertino::{
    CUPERTINO_BUTTON_BORDER_RADIUS_DP, CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP,
    CUPERTINO_BUTTON_DEFAULT_ICON_SIZE_DP, CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP,
    CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP, CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP,
    CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP,
    CUPERTINO_BUTTON_MIN_SIZE_DP, CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP,
    CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP,
    CUPERTINO_BUTTON_TINTED_OPACITY_DARK, CUPERTINO_BUTTON_TINTED_OPACITY_LIGHT,
    CUPERTINO_FOCUS_HALO_WIDTH_DP, CUPERTINO_MIN_INTERACTIVE_DIMENSION_DP, CupertinoActivated,
    CupertinoColors, CupertinoFontRegistry, CupertinoTextStyle,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    small_button, spawn_caption, spawn_card, spawn_row, spawn_text, spawn_text_weighted, wrap_text,
};

/// Marks the status text reporting the preview font and registry size.
#[derive(Component)]
struct FontRegistryStatus;

/// Marks the pangram text whose font changes with the selected choice.
#[derive(Component)]
struct FontSwitchSample;

/// Stores which preview font a switcher button selects.
#[derive(Component, Clone, Copy)]
struct FontChoice(u32);

/// Builds the `CUP-F10` page for the font registry and design tokens.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "Font Registry & Design Tokens",
        "Resolve font-family names through CupertinoFontRegistry and review the Apple HIG geometry tokens.",
    );
    install_font_handles(cx.commands);

    let switcher = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        switcher,
        "CupertinoFontRegistry font switcher",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        switcher,
        "CupertinoTextStyle defaults name CupertinoSystemText / CupertinoSystemDisplay; the registry maps names to loaded font handles. Inter-Variable, NotoSans-Regular, and NotoSans-Bold are registered on startup.",
    );
    let sample = spawn_text(
        cx,
        switcher,
        "The quick brown fox jumps over the lazy dog — 0123456789",
        19.0,
        CupertinoColors::LABEL,
    );
    cx.commands.entity(sample).insert(FontSwitchSample);
    let buttons = spawn_row(cx, switcher, 8.0);
    for (index, label) in [
        (0_u32, "Ambient default"),
        (1, "Inter"),
        (2, "Noto Sans"),
        (3, "Noto Sans Bold"),
    ] {
        let button = small_button(cx, buttons, label);
        cx.commands
            .entity(button)
            .insert(FontChoice(index))
            .observe(on_font_choice);
    }
    let status = spawn_text(
        cx,
        switcher,
        "Preview font: ambient Bevy default (no registry handle)",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(status).insert(FontRegistryStatus);
    wrap_text(cx, status);

    let tokens = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        tokens,
        "Apple HIG design tokens (foundations::constants)",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let grid = spawn_row(cx, tokens, 3.0);
    let token_table = [
        (
            "CUPERTINO_MIN_INTERACTIVE_DIMENSION_DP",
            CUPERTINO_MIN_INTERACTIVE_DIMENSION_DP,
        ),
        (
            "CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP",
            CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP,
        ),
        (
            "CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP",
            CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP,
        ),
        (
            "CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP",
            CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP,
        ),
        (
            "CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP",
            CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP,
        ),
        (
            "CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP",
            CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP,
        ),
        (
            "CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP",
            CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP,
        ),
        (
            "CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP",
            CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP,
        ),
        (
            "CUPERTINO_BUTTON_BORDER_RADIUS_DP",
            CUPERTINO_BUTTON_BORDER_RADIUS_DP,
        ),
        (
            "CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP",
            CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP,
        ),
        (
            "CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP",
            CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP,
        ),
        ("CUPERTINO_BUTTON_MIN_SIZE_DP", CUPERTINO_BUTTON_MIN_SIZE_DP),
        (
            "CUPERTINO_BUTTON_DEFAULT_ICON_SIZE_DP",
            CUPERTINO_BUTTON_DEFAULT_ICON_SIZE_DP,
        ),
        (
            "CUPERTINO_BUTTON_TINTED_OPACITY_LIGHT",
            CUPERTINO_BUTTON_TINTED_OPACITY_LIGHT,
        ),
        (
            "CUPERTINO_BUTTON_TINTED_OPACITY_DARK",
            CUPERTINO_BUTTON_TINTED_OPACITY_DARK,
        ),
        (
            "CUPERTINO_FOCUS_HALO_WIDTH_DP",
            CUPERTINO_FOCUS_HALO_WIDTH_DP,
        ),
    ];
    for (name, value) in token_table {
        let item = spawn_text(
            cx,
            grid,
            format!("{name} = {value}"),
            12.0,
            CupertinoColors::LABEL,
        );
        cx.commands
            .entity(item)
            .entry::<Node>()
            .and_modify(|mut node| node.width = Val::Px(430.0));
    }
    spawn_caption(
        cx,
        tokens,
        "The same constants feed CupertinoButton geometry, tinted alpha, and the focus halo width; system font family names are \"CupertinoSystemText\" and \"CupertinoSystemDisplay\".",
    );
}

/// Loads the bundled fonts and registers their family names.
fn install_font_handles(commands: &mut Commands) {
    commands.queue(|world: &mut World| {
        let (inter, noto, bold) = {
            let Some(server) = world.get_resource::<AssetServer>() else {
                return;
            };
            (
                server.load::<Font>("fonts/Inter-Variable.ttf"),
                server.load::<Font>("fonts/NotoSans-Regular.ttf"),
                server.load::<Font>("fonts/NotoSans-Bold.ttf"),
            )
        };
        if let Some(mut registry) = world.get_resource_mut::<CupertinoFontRegistry>() {
            registry.register_system_fonts(inter.clone(), bold.clone());
            registry.register("Inter", inter);
            registry.register("Noto Sans", noto);
            registry.register("Noto Sans Bold", bold);
        }
    });
}

/// Applies the chosen font to the sample text and updates the status.
fn on_font_choice(
    event: On<CupertinoActivated>,
    choices: Query<&FontChoice>,
    registry: Res<CupertinoFontRegistry>,
    mut samples: Query<&mut TextFont, With<FontSwitchSample>>,
    mut status: Query<&mut Text, With<FontRegistryStatus>>,
) {
    let choice = choices.get(event.entity).map_or(0, |choice| choice.0);
    let label = match choice {
        1 => "Inter",
        2 => "Noto Sans",
        3 => "Noto Sans Bold",
        _ => "Ambient default",
    };
    let source = if choice == 0 {
        FontSource::default()
    } else {
        CupertinoTextStyle::new(17.0, 400, 0.0)
            .with_font_family_name(label)
            .font_source_with_registry(Some(&*registry))
    };
    for mut font in samples.iter_mut() {
        font.font = source.clone();
    }
    let message = if choice == 0 {
        format!(
            "Preview font: ambient Bevy default · CupertinoFontRegistry holds {} family names",
            registry.len()
        )
    } else {
        format!(
            "Preview font: {label} · resolved via CupertinoTextStyle::font_source_with_registry · CupertinoFontRegistry holds {} family names",
            registry.len()
        )
    };
    for mut text in status.iter_mut() {
        text.0 = message.clone();
    }
}

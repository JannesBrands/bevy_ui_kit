//! Component theme samples for actions, surfaces/navigation, and
//! selection/communication (MD3-F13, F14, F15).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::components::actions::{
    Md3ButtonShape, Md3ButtonSize, Md3ButtonVariant, Md3CommonButton, Md3ExtendedFab, Md3Fab,
    Md3FabColor, Md3FabSize, Md3IconButton, Md3IconButtonVariant, Md3SegmentedButton,
    Md3SegmentedButtonState, Md3ToggleButtons,
};
use bevy_ui_material::components::communication::{
    Md3Badge, Md3Banner, Md3BannerActionPressed, Md3ProgressIndicator, Md3ProgressKind, Md3Snackbar,
};
use bevy_ui_material::components::containment::{
    Md3Card, Md3CardVariant, Md3Dialog, Md3DialogAction, Md3DialogActionActivated,
};
use bevy_ui_material::components::navigation::{
    Md3AppBar, Md3NavigationBar, Md3NavigationDestination, Md3NavigationRail,
};
use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3Chip, Md3ChipKind, Md3Menu, Md3MenuItem, Md3Slider, Md3Switch,
};
use bevy_ui_material::core::events::{
    Activate, Md3CheckboxChanged, Md3Dismissed, Md3MultiSelectionChanged,
    Md3SegmentSelectionChanged, Md3SliderChanged, Md3Toggled,
};
use bevy_ui_material::foundations::state_property::{
    Md3CheckboxThemeData, Md3StateProperty, Md3SwitchThemeData,
};
use bevy_ui_material::{
    ElevationLevel, Md3AppBarThemeData, Md3BadgeThemeData, Md3BannerThemeData, Md3ButtonStyle,
    Md3CardThemeData, Md3ChipThemeData, Md3DialogThemeData, Md3DividerThemeData,
    Md3ElevatedButtonThemeData, Md3FilledButtonThemeData, Md3FloatingActionButtonThemeData,
    Md3IconButtonThemeData, Md3IconId, Md3MenuThemeData, Md3NavigationBarThemeData,
    Md3NavigationRailThemeData, Md3OutlinedButtonThemeData, Md3ProgressIndicatorThemeData,
    Md3SegmentedButtonThemeData, Md3SnackBarThemeData, Md3TextButtonThemeData, Md3Theme,
    Md3ToggleButtonsThemeData, SemanticToken, ShapeSpec,
};

use super::helpers;
use crate::runtime::SampleContext;

/// Despawns every child of `host` so a themed widget can be respawned in its place.
pub(super) fn clear_children(commands: &mut Commands, children: &Query<&Children>, host: Entity) {
    if let Ok(kids) = children.get(host) {
        for child in kids {
            commands.entity(*child).despawn();
        }
    }
}

// ---------------------------------------------------------------------------
// MD3-F13: Component Themes: Actions
// ---------------------------------------------------------------------------

/// Tracks the global-theme and builder-override toggles plus the widget hosts of the
/// actions sample.
#[derive(Component)]
struct ActionThemeDemo {
    global_on: bool,
    override_on: bool,
    buttons_host: Entity,
    icons_host: Entity,
    groups_host: Entity,
}

/// Writes the button-family theme fields on `Md3Theme`, or clears them when `on` is false.
fn apply_action_theme(theme: &mut Md3Theme, on: bool) {
    if !on {
        theme.filled_button_theme = None;
        theme.elevated_button_theme = None;
        theme.outlined_button_theme = None;
        theme.text_button_theme = None;
        theme.icon_button_theme = None;
        theme.floating_action_button_theme = None;
        theme.segmented_button_theme = None;
        theme.toggle_buttons_theme = None;
        return;
    }
    let scheme = theme.color_scheme();
    theme.filled_button_theme = Some(Md3FilledButtonThemeData {
        style: Some(
            Md3ButtonStyle::empty()
                .background_color(scheme.tertiary)
                .foreground_color(scheme.on_tertiary),
        ),
    });
    theme.elevated_button_theme = Some(Md3ElevatedButtonThemeData {
        style: Some(
            Md3ButtonStyle::empty()
                .background_color(scheme.secondary_container)
                .foreground_color(scheme.on_secondary_container)
                .elevation(ElevationLevel::Level3),
        ),
    });
    theme.outlined_button_theme = Some(Md3OutlinedButtonThemeData {
        style: Some(
            Md3ButtonStyle::empty()
                .foreground_color(scheme.tertiary)
                .side_color(scheme.tertiary)
                .side_width_dp(2.0),
        ),
    });
    theme.text_button_theme = Some(Md3TextButtonThemeData {
        style: Some(Md3ButtonStyle::empty().foreground_color(scheme.tertiary)),
    });
    theme.icon_button_theme = Some(Md3IconButtonThemeData {
        style: Some(
            Md3ButtonStyle::empty()
                .foreground_color(scheme.tertiary)
                .background_color(scheme.tertiary_container),
        ),
    });
    theme.floating_action_button_theme = Some(Md3FloatingActionButtonThemeData {
        background_color: Some(Md3StateProperty::constant(SemanticToken::Tertiary)),
        foreground_color: Some(Md3StateProperty::constant(SemanticToken::OnTertiary)),
        elevation: Some(ElevationLevel::Level2),
        shape: Some(ShapeSpec::symmetrical(20.0)),
        ..Md3FloatingActionButtonThemeData::default()
    });
    theme.segmented_button_theme = Some(Md3SegmentedButtonThemeData {
        style: Some(
            Md3ButtonStyle::empty()
                .background_color(scheme.secondary_container)
                .foreground_color(scheme.on_secondary_container),
        ),
        selected_icon: Some(Md3IconId::Star),
    });
    theme.toggle_buttons_theme = Some(Md3ToggleButtonsThemeData {
        fill_color: Some(scheme.tertiary_container),
        selected_color: Some(scheme.on_tertiary_container),
        color: Some(scheme.on_surface),
        selected_border_color: Some(scheme.tertiary),
        border_color: Some(scheme.outline),
        border_radius_dp: Some(12.0),
        ..Md3ToggleButtonsThemeData::default()
    });
}

/// Clears and respawns the action widgets using the current theme and override state.
fn rebuild_action_hosts(
    commands: &mut Commands,
    theme: &Md3Theme,
    children: &Query<&Children>,
    demo: &ActionThemeDemo,
    status: Entity,
) {
    let scheme = theme.color_scheme();
    clear_children(commands, children, demo.buttons_host);
    let height = Md3ButtonSize::Small.hit_target_dp();
    let mut filled = Md3CommonButton::new("Filled")
        .variant(Md3ButtonVariant::Filled)
        .minimum_height_dp(height);
    let mut elevated = Md3CommonButton::new("Elevated")
        .variant(Md3ButtonVariant::Elevated)
        .minimum_height_dp(height);
    let mut outlined = Md3CommonButton::new("Outlined")
        .variant(Md3ButtonVariant::Outlined)
        .minimum_height_dp(height);
    let mut text = Md3CommonButton::new("Text")
        .variant(Md3ButtonVariant::Text)
        .minimum_height_dp(height);
    if demo.override_on {
        filled = filled.filled_theme_data(Md3FilledButtonThemeData {
            style: Some(
                Md3ButtonStyle::empty()
                    .background_color(scheme.secondary)
                    .foreground_color(scheme.on_secondary),
            ),
        });
        elevated = elevated.elevated_theme_data(Md3ElevatedButtonThemeData {
            style: Some(
                Md3ButtonStyle::empty()
                    .background_color(scheme.secondary_container)
                    .foreground_color(scheme.on_secondary_container)
                    .elevation(ElevationLevel::Level1),
            ),
        });
        outlined = outlined.outlined_theme_data(Md3OutlinedButtonThemeData {
            style: Some(
                Md3ButtonStyle::empty()
                    .foreground_color(scheme.secondary)
                    .side_color(scheme.secondary)
                    .side_width_dp(2.0),
            ),
        });
        text = text.text_theme_data(Md3TextButtonThemeData {
            style: Some(Md3ButtonStyle::empty().foreground_color(scheme.secondary)),
        });
    }
    let _ = filled.spawn(commands, demo.buttons_host, theme);
    let _ = elevated.spawn(commands, demo.buttons_host, theme);
    let _ = outlined.spawn(commands, demo.buttons_host, theme);
    let _ = text.spawn(commands, demo.buttons_host, theme);
    let _ = Md3CommonButton::new("Tonal")
        .variant(Md3ButtonVariant::Tonal)
        .minimum_height_dp(height)
        .spawn(commands, demo.buttons_host, theme);
    let _ = Md3CommonButton::new("Disabled")
        .variant(Md3ButtonVariant::Filled)
        .disabled(true)
        .minimum_height_dp(height)
        .spawn(commands, demo.buttons_host, theme);

    clear_children(commands, children, demo.icons_host);
    let mut icon = Md3IconButton::new(Md3IconId::Favorite)
        .variant(Md3IconButtonVariant::Filled)
        .size(Md3ButtonSize::Medium)
        .painted_height_dp(40.0)
        .painted_width_dp(40.0)
        .padding_dp(0.0)
        .label("Favorite")
        .tooltip("Favorite");
    if demo.override_on {
        icon = icon.theme_data(Md3IconButtonThemeData {
            style: Some(
                Md3ButtonStyle::empty()
                    .foreground_color(scheme.on_secondary)
                    .background_color(scheme.secondary),
            ),
        });
    }
    let _ = icon.spawn(commands, demo.icons_host, theme);
    let _ = Md3IconButton::new(Md3IconId::CheckBoxOutlineBlank)
        .selected_icon(Md3IconId::CheckBox)
        .variant(Md3IconButtonVariant::Tonal)
        .size(Md3ButtonSize::Medium)
        .painted_height_dp(40.0)
        .painted_width_dp(40.0)
        .padding_dp(0.0)
        .toggle(true)
        .label("Toggle")
        .tooltip("Toggle")
        .spawn(commands, demo.icons_host, theme);
    let mut fab = Md3Fab::new(Md3IconId::Add)
        .size(Md3FabSize::Standard)
        .label("Create")
        .tooltip("Create");
    if demo.override_on {
        fab = fab.theme_data(Md3FloatingActionButtonThemeData {
            background_color: Some(Md3StateProperty::constant(SemanticToken::Secondary)),
            foreground_color: Some(Md3StateProperty::constant(SemanticToken::OnSecondary)),
            shape: Some(ShapeSpec::symmetrical(12.0)),
            ..Md3FloatingActionButtonThemeData::default()
        });
    }
    let _ = fab.spawn(commands, demo.icons_host, theme);
    let mut extended = Md3ExtendedFab::new(Md3IconId::Edit, "Compose")
        .size(bevy_ui_material::components::actions::Md3ExtendedFabSize::Small);
    if demo.override_on {
        extended = extended.theme_data(Md3FloatingActionButtonThemeData {
            background_color: Some(Md3StateProperty::constant(
                SemanticToken::SecondaryContainer,
            )),
            foreground_color: Some(Md3StateProperty::constant(
                SemanticToken::OnSecondaryContainer,
            )),
            ..Md3FloatingActionButtonThemeData::default()
        });
    }
    let _ = extended.spawn(commands, demo.icons_host, theme);
    let _ = Md3Fab::new(Md3IconId::Delete)
        .color(Md3FabColor::Surface)
        .disabled(true)
        .label("Disabled FAB")
        .tooltip("Disabled FAB")
        .spawn(commands, demo.icons_host, theme);

    clear_children(commands, children, demo.groups_host);
    let mut segmented = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
        .segment("Day")
        .segment("Week")
        .segment_selected(true)
        .segment("Month")
        .selected([1])
        .selected_icon(Md3IconId::Check);
    if demo.override_on {
        segmented = segmented
            .selected_container_color(scheme.secondary)
            .selected_content_color(scheme.on_secondary);
    }
    let segmented_entity = segmented.spawn(commands, demo.groups_host, theme);
    commands.entity(segmented_entity).observe(
        move |event: On<Md3SegmentSelectionChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Segmented selection: {:?}", event.indices),
            );
        },
    );
    let mut toggles = Md3ToggleButtons::new()
        .item("Bold")
        .item_selected(true)
        .item("Italic")
        .item("Underline");
    if demo.override_on {
        toggles = toggles.theme_data(Md3ToggleButtonsThemeData {
            fill_color: Some(scheme.secondary_container),
            selected_color: Some(scheme.on_secondary_container),
            selected_border_color: Some(scheme.secondary),
            border_radius_dp: Some(8.0),
            ..Md3ToggleButtonsThemeData::default()
        });
    }
    let toggle_entity = toggles.spawn(commands, demo.groups_host, theme);
    commands.entity(toggle_entity).observe(
        move |event: On<Md3MultiSelectionChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Toggle buttons selected: {:?}", event.indices),
            );
        },
    );
}

/// MD3-F13: Component Themes: Actions.
pub(super) fn spawn_component_themes_actions(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Component Themes: Actions",
        "Toggle global button-family themes and a builder-level override across filled, tonal, elevated, outlined, text, icon, FAB, segmented, and toggle buttons.",
    );
    let status = helpers::status(
        cx,
        page,
        "Toggle the global theme or builder override; selection and toggle widgets stay interactive.",
    );

    let buttons_section = helpers::section(cx, page, "Common buttons");
    let buttons_host = helpers::row(cx, buttons_section);
    let icons_section = helpers::section(cx, page, "Icon buttons and FABs");
    let icons_host = helpers::row(cx, icons_section);
    let groups_section = helpers::section(cx, page, "Segmented and toggle buttons");
    let groups_host = helpers::row(cx, groups_section);
    let demo = ActionThemeDemo {
        global_on: false,
        override_on: false,
        buttons_host,
        icons_host,
        groups_host,
    };
    let theme = cx.md3_theme;
    populate_action_hosts(cx, &demo, status, theme);

    let controls = helpers::section(cx, page, "Theme controls");
    let row = helpers::row(cx, controls);
    let global = helpers::action_button(cx, row, "Toggle global action themes");
    cx.commands.entity(global).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut ActionThemeDemo>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.global_on = !demo.global_on;
            apply_action_theme(&mut theme, demo.global_on);
            rebuild_action_hosts(&mut commands, &theme, &children, &demo, status);
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Global action themes: {}",
                    if demo.global_on { "on" } else { "off" }
                ),
            );
        },
    );
    let override_button = helpers::action_button(cx, row, "Toggle builder override");
    cx.commands.entity(override_button).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut ActionThemeDemo>,
              theme: Res<Md3Theme>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.override_on = !demo.override_on;
            rebuild_action_hosts(&mut commands, &theme, &children, &demo, status);
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Builder-level override: {} (wins over global theme field)",
                    if demo.override_on { "on" } else { "off" }
                ),
            );
        },
    );
    helpers::caption(
        cx,
        controls,
        "Resolution: widget spec/style → builder theme_data → Md3Theme field → M3 defaults.",
    );
    cx.commands.entity(page).insert(demo);
}

/// Spawns the initial action widgets into the demo hosts, which are empty at this point.
fn populate_action_hosts(
    cx: &mut SampleContext<'_, '_, '_>,
    demo: &ActionThemeDemo,
    status: Entity,
    theme: &Md3Theme,
) {
    let scheme = theme.color_scheme();
    let height = Md3ButtonSize::Small.hit_target_dp();
    let _ = Md3CommonButton::new("Filled")
        .variant(Md3ButtonVariant::Filled)
        .minimum_height_dp(height)
        .spawn(cx.commands, demo.buttons_host, theme);
    let _ = Md3CommonButton::new("Tonal")
        .variant(Md3ButtonVariant::Tonal)
        .minimum_height_dp(height)
        .spawn(cx.commands, demo.buttons_host, theme);
    let _ = Md3CommonButton::new("Elevated")
        .variant(Md3ButtonVariant::Elevated)
        .minimum_height_dp(height)
        .spawn(cx.commands, demo.buttons_host, theme);
    let _ = Md3CommonButton::new("Outlined")
        .variant(Md3ButtonVariant::Outlined)
        .minimum_height_dp(height)
        .spawn(cx.commands, demo.buttons_host, theme);
    let _ = Md3CommonButton::new("Text")
        .variant(Md3ButtonVariant::Text)
        .minimum_height_dp(height)
        .spawn(cx.commands, demo.buttons_host, theme);
    let _ = Md3CommonButton::new("Disabled")
        .variant(Md3ButtonVariant::Filled)
        .disabled(true)
        .minimum_height_dp(height)
        .spawn(cx.commands, demo.buttons_host, theme);

    let _ = Md3IconButton::new(Md3IconId::Favorite)
        .variant(Md3IconButtonVariant::Filled)
        .size(Md3ButtonSize::Medium)
        .painted_height_dp(40.0)
        .painted_width_dp(40.0)
        .padding_dp(0.0)
        .label("Favorite")
        .tooltip("Favorite")
        .spawn(cx.commands, demo.icons_host, theme);
    let _ = Md3IconButton::new(Md3IconId::CheckBoxOutlineBlank)
        .selected_icon(Md3IconId::CheckBox)
        .variant(Md3IconButtonVariant::Tonal)
        .size(Md3ButtonSize::Medium)
        .painted_height_dp(40.0)
        .painted_width_dp(40.0)
        .padding_dp(0.0)
        .toggle(true)
        .label("Toggle")
        .tooltip("Toggle")
        .spawn(cx.commands, demo.icons_host, theme);
    let _ = Md3Fab::new(Md3IconId::Add)
        .size(Md3FabSize::Standard)
        .label("Create")
        .tooltip("Create")
        .spawn(cx.commands, demo.icons_host, theme);
    let _ = Md3ExtendedFab::new(Md3IconId::Edit, "Compose")
        .size(bevy_ui_material::components::actions::Md3ExtendedFabSize::Small)
        .spawn(cx.commands, demo.icons_host, theme);
    let _ = Md3Fab::new(Md3IconId::Delete)
        .color(Md3FabColor::Surface)
        .disabled(true)
        .label("Disabled FAB")
        .tooltip("Disabled FAB")
        .spawn(cx.commands, demo.icons_host, theme);

    let segmented = Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
        .segment("Day")
        .segment("Week")
        .segment_selected(true)
        .segment("Month")
        .selected([1])
        .selected_icon(Md3IconId::Check)
        .spawn(cx.commands, demo.groups_host, theme);
    cx.commands.entity(segmented).observe(
        move |event: On<Md3SegmentSelectionChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Segmented selection: {:?}", event.indices),
            );
        },
    );
    let toggle = Md3ToggleButtons::new()
        .item("Bold")
        .item_selected(true)
        .item("Italic")
        .item("Underline")
        .spawn(cx.commands, demo.groups_host, theme);
    cx.commands.entity(toggle).observe(
        move |event: On<Md3MultiSelectionChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Toggle buttons selected: {:?}", event.indices),
            );
        },
    );
    let _ = scheme;
}

// ---------------------------------------------------------------------------
// MD3-F14: Component Themes: Surfaces & Navigation
// ---------------------------------------------------------------------------

/// Tracks the global-theme and builder-override toggles, the surface and navigation widget
/// hosts, and the live dialog entity.
#[derive(Component)]
struct SurfaceThemeDemo {
    global_on: bool,
    override_on: bool,
    appbar_host: Entity,
    card_host: Entity,
    nav_host: Entity,
    rail_host: Entity,
    menu_host: Entity,
    dialog_stage: Entity,
    dialog: Entity,
}

/// Writes the app bar, card, dialog, navigation, menu, and divider theme fields, or clears
/// them when `on` is false.
fn apply_surface_theme(theme: &mut Md3Theme, on: bool) {
    if !on {
        theme.app_bar_theme = None;
        theme.card_theme = None;
        theme.dialog_theme = None;
        theme.navigation_bar_theme = None;
        theme.navigation_rail_theme = None;
        theme.menu_theme = None;
        theme.divider_theme = None;
        return;
    }
    let scheme = theme.color_scheme();
    theme.app_bar_theme = Some(Md3AppBarThemeData {
        background_color: Some(Md3StateProperty::constant(
            SemanticToken::SecondaryContainer,
        )),
        foreground_color: Some(Md3StateProperty::constant(
            SemanticToken::OnSecondaryContainer,
        )),
        elevation: Some(ElevationLevel::Level2),
        ..Md3AppBarThemeData::default()
    });
    theme.card_theme = Some(Md3CardThemeData {
        color: Some(Md3StateProperty::constant(
            SemanticToken::SurfaceContainerHighest,
        )),
        elevation: Some(ElevationLevel::Level2),
        shape: Some(ShapeSpec::symmetrical(20.0)),
        ..Md3CardThemeData::default()
    });
    theme.dialog_theme = Some(Md3DialogThemeData {
        background_color: Some(Md3StateProperty::constant(SemanticToken::TertiaryContainer)),
        elevation: Some(ElevationLevel::Level3),
        shape: Some(ShapeSpec::symmetrical(24.0)),
        ..Md3DialogThemeData::default()
    });
    theme.navigation_bar_theme = Some(Md3NavigationBarThemeData {
        background_color: Some(Md3StateProperty::constant(
            SemanticToken::SecondaryContainer,
        )),
        indicator_color: Some(Md3StateProperty::constant(SemanticToken::TertiaryContainer)),
        height_dp: Some(72.0),
        ..Md3NavigationBarThemeData::default()
    });
    theme.navigation_rail_theme = Some(Md3NavigationRailThemeData {
        background_color: Some(SemanticToken::SurfaceContainerHigh),
        indicator_color: Some(SemanticToken::TertiaryContainer),
        elevation: Some(ElevationLevel::Level1),
        ..Md3NavigationRailThemeData::default()
    });
    theme.menu_theme = Some(Md3MenuThemeData {
        background_color: Some(Md3StateProperty::constant(
            SemanticToken::SurfaceContainerHigh,
        )),
        elevation: Some(ElevationLevel::Level3),
        shape: Some(ShapeSpec::symmetrical(16.0)),
        ..Md3MenuThemeData::default()
    });
    theme.divider_theme = Some(Md3DividerThemeData {
        color: Some(SemanticToken::Tertiary),
        thickness_dp: Some(2.0),
        ..Md3DividerThemeData::default()
    });
    let _ = scheme;
}

/// Returns the Home, Search, and Settings destinations shared by the bar and rail previews.
fn destinations() -> Vec<Md3NavigationDestination> {
    vec![
        Md3NavigationDestination::new(0, "Home", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Search", Md3IconId::Search),
        Md3NavigationDestination::new(2, "Settings", Md3IconId::Settings),
    ]
}

/// Clears and respawns the surface and navigation widgets, returning the newly spawned
/// dialog entity so the caller can keep it for later opening.
fn rebuild_surfaces(
    commands: &mut Commands,
    theme: &Md3Theme,
    children: &Query<&Children>,
    demo: &SurfaceThemeDemo,
    status: Entity,
) -> Entity {
    let scheme = theme.color_scheme();
    clear_children(commands, children, demo.appbar_host);
    let mut appbar = Md3AppBar::new("Workspace").subtitle("Surface & navigation theme preview");
    if demo.override_on {
        appbar = appbar.theme_data(Md3AppBarThemeData {
            background_color: Some(Md3StateProperty::constant(SemanticToken::TertiaryContainer)),
            foreground_color: Some(Md3StateProperty::constant(
                SemanticToken::OnTertiaryContainer,
            )),
            elevation: Some(ElevationLevel::Level3),
            ..Md3AppBarThemeData::default()
        });
    }
    commands.entity(demo.appbar_host).with_children(|spawner| {
        let _ = appbar.spawn(spawner, theme);
    });

    clear_children(commands, children, demo.card_host);
    let mut card = Md3Card::<()>::new()
        .variant(Md3CardVariant::Elevated)
        .title("Themed card")
        .supporting_text("Widget > builder theme_data > Md3Theme.card_theme > M3 default.");
    if demo.override_on {
        card = card.theme_data(Md3CardThemeData {
            color: Some(Md3StateProperty::constant(SemanticToken::TertiaryContainer)),
            elevation: Some(ElevationLevel::Level4),
            shape: Some(ShapeSpec::symmetrical(28.0)),
            ..Md3CardThemeData::default()
        });
    }
    commands.entity(demo.card_host).with_children(|spawner| {
        let _ = card.spawn(spawner, theme);
    });

    clear_children(commands, children, demo.nav_host);
    let mut bar = Md3NavigationBar::new(destinations()).selected_index(1);
    if demo.override_on {
        bar = bar.theme_data(Md3NavigationBarThemeData {
            background_color: Some(Md3StateProperty::constant(SemanticToken::TertiaryContainer)),
            indicator_color: Some(Md3StateProperty::constant(
                SemanticToken::SecondaryContainer,
            )),
            height_dp: Some(68.0),
            ..Md3NavigationBarThemeData::default()
        });
    }
    let mut bar_entity = Entity::PLACEHOLDER;
    commands.entity(demo.nav_host).with_children(|spawner| {
        bar_entity = bar.spawn(spawner, theme);
    });
    commands.entity(bar_entity).observe(
        move |event: On<Md3SegmentSelectionChanged>, mut texts: Query<&mut Text>| {
            let _ = event;
            helpers::update_status(&mut texts, status, "Navigation bar selection changed");
        },
    );
    // Navigation bars emit Md3SelectionChanged; observe the standard event too.
    commands.entity(bar_entity).observe(
        move |event: On<bevy_ui_material::core::events::Md3SelectionChanged>,
              mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Navigation bar selected index {}", event.index),
            );
        },
    );

    clear_children(commands, children, demo.rail_host);
    let mut rail = Md3NavigationRail::new(destinations())
        .selected_index(0)
        .expanded(true);
    if demo.override_on {
        rail = rail.theme_data(Md3NavigationRailThemeData {
            background_color: Some(SemanticToken::TertiaryContainer),
            indicator_color: Some(SemanticToken::SecondaryContainer),
            elevation: Some(ElevationLevel::Level2),
            ..Md3NavigationRailThemeData::default()
        });
    }
    let mut rail_entity = Entity::PLACEHOLDER;
    commands.entity(demo.rail_host).with_children(|spawner| {
        rail_entity = rail.spawn(spawner, theme);
    });
    commands.entity(rail_entity).observe(
        move |event: On<bevy_ui_material::core::events::Md3SelectionChanged>,
              mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Navigation rail selected index {}", event.index),
            );
        },
    );

    clear_children(commands, children, demo.menu_host);
    let mut menu = Md3Menu::new().opened().items([
        Md3MenuItem::new("new", "New window").leading_icon("home"),
        Md3MenuItem::new("open", "Open").shortcut("Ctrl+O"),
        Md3MenuItem::new("delete", "Delete").disabled(),
    ]);
    if demo.override_on {
        menu = menu.theme_data(Md3MenuThemeData {
            background_color: Some(Md3StateProperty::constant(SemanticToken::TertiaryContainer)),
            elevation: Some(ElevationLevel::Level4),
            shape: Some(ShapeSpec::symmetrical(24.0)),
            ..Md3MenuThemeData::default()
        });
    }
    let _ = menu.spawn(commands, demo.menu_host, theme);

    clear_children(commands, children, demo.dialog_stage);
    let mut dialog_builder = Md3Dialog::new()
        .open(false)
        .title("Themed dialog")
        .supporting_text("Surface tier, elevation, shape, and fill resolve from dialog_theme.")
        .actions([
            Md3DialogAction::new("Cancel"),
            Md3DialogAction::new("Confirm").variant(Md3ButtonVariant::Filled),
        ]);
    if demo.override_on {
        dialog_builder = dialog_builder.theme_data(Md3DialogThemeData {
            background_color: Some(Md3StateProperty::constant(SemanticToken::TertiaryContainer)),
            elevation: Some(ElevationLevel::Level5),
            shape: Some(ShapeSpec::symmetrical(28.0)),
            ..Md3DialogThemeData::default()
        });
    }
    let mut dialog = Entity::PLACEHOLDER;
    commands.entity(demo.dialog_stage).with_children(|spawner| {
        dialog = dialog_builder.spawn(spawner, theme);
    });
    commands.entity(dialog).observe(
        move |event: On<Md3DialogActionActivated>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Dialog action: {}", event.label),
            );
        },
    );
    commands.entity(dialog).observe(
        move |event: On<Md3Dismissed>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Dialog dismissed ({:?})", event.reason),
            );
        },
    );
    let _ = scheme;
    dialog
}

/// MD3-F14: Component Themes: Surfaces & Navigation.
pub(super) fn spawn_component_themes_surfaces(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Component Themes: Surfaces & Navigation",
        "Theme app bars, cards, dialogs, menus, navigation bars, and rails globally or per builder, then open the dialog and change selections.",
    );
    let status = helpers::status(
        cx,
        page,
        "Toggle global theme fields or the builder override; select destinations and open the dialog.",
    );
    let theme = cx.md3_theme;

    let appbar_section = helpers::section(cx, page, "App bar");
    let appbar_host = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(appbar_section),
        ))
        .id();
    let card_section = helpers::section(cx, page, "Card and menu");
    let card_row = helpers::row(cx, card_section);
    let card_host = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(48.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(card_row),
        ))
        .id();
    let menu_host = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(48.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(card_row),
        ))
        .id();
    let nav_section = helpers::section(cx, page, "Navigation");
    let nav_row = helpers::row(cx, nav_section);
    let nav_host = cx
        .commands
        .spawn((
            Node {
                max_width: Val::Percent(100.0),
                width: Val::Percent(56.0),
                min_width: Val::Px(160.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(nav_row),
        ))
        .id();
    let rail_host = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(236.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(190.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(nav_row),
        ))
        .id();
    let dialog_section = helpers::section(cx, page, "Dialog");
    let dialog_controls = helpers::row(cx, dialog_section);
    let dialog_stage = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                ..default()
            },
            ChildOf(dialog_section),
        ))
        .id();
    let _ = dialog_stage;

    let mut demo = SurfaceThemeDemo {
        global_on: false,
        override_on: false,
        appbar_host,
        card_host,
        nav_host,
        rail_host,
        menu_host,
        dialog_stage,
        dialog: Entity::PLACEHOLDER,
    };
    // Populate initial widgets through a queued world query for children.
    let initial_dialog = {
        // Initial spawn does not need clearing, but reuse rebuild with an
        // empty-children helper via explicit population below.
        let mut appbar_entity = Entity::PLACEHOLDER;
        cx.commands.entity(appbar_host).with_children(|spawner| {
            appbar_entity = Md3AppBar::new("Workspace")
                .subtitle("Surface & navigation theme preview")
                .spawn(spawner, theme);
        });
        let _ = appbar_entity;
        cx.commands.entity(card_host).with_children(|spawner| {
            let _ = Md3Card::<()>::new()
                .variant(Md3CardVariant::Elevated)
                .title("Themed card")
                .supporting_text("Widget > builder theme_data > Md3Theme.card_theme > M3 default.")
                .spawn(spawner, theme);
        });
        let mut bar_entity = Entity::PLACEHOLDER;
        cx.commands.entity(nav_host).with_children(|spawner| {
            bar_entity = Md3NavigationBar::new(destinations())
                .selected_index(1)
                .spawn(spawner, theme);
        });
        cx.commands.entity(bar_entity).observe(
            move |event: On<bevy_ui_material::core::events::Md3SelectionChanged>,
                  mut texts: Query<&mut Text>| {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Navigation bar selected index {}", event.index),
                );
            },
        );
        let mut rail_entity = Entity::PLACEHOLDER;
        cx.commands.entity(rail_host).with_children(|spawner| {
            rail_entity = Md3NavigationRail::new(destinations())
                .selected_index(0)
                .expanded(true)
                .spawn(spawner, theme);
        });
        cx.commands.entity(rail_entity).observe(
            move |event: On<bevy_ui_material::core::events::Md3SelectionChanged>,
                  mut texts: Query<&mut Text>| {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Navigation rail selected index {}", event.index),
                );
            },
        );
        let _ = Md3Menu::new()
            .opened()
            .items([
                Md3MenuItem::new("new", "New window").leading_icon("home"),
                Md3MenuItem::new("open", "Open").shortcut("Ctrl+O"),
                Md3MenuItem::new("delete", "Delete").disabled(),
            ])
            .spawn(cx.commands, menu_host, theme);
        let mut dialog = Entity::PLACEHOLDER;
        cx.commands.entity(dialog_stage).with_children(|spawner| {
            dialog = Md3Dialog::new()
                .open(false)
                .title("Themed dialog")
                .supporting_text(
                    "Surface tier, elevation, shape, and fill resolve from dialog_theme.",
                )
                .actions([
                    Md3DialogAction::new("Cancel"),
                    Md3DialogAction::new("Confirm").variant(Md3ButtonVariant::Filled),
                ])
                .spawn(spawner, theme);
        });
        cx.commands.entity(dialog).observe(
            move |event: On<Md3DialogActionActivated>, mut texts: Query<&mut Text>| {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Dialog action: {}", event.label),
                );
            },
        );
        cx.commands.entity(dialog).observe(
            move |event: On<Md3Dismissed>, mut texts: Query<&mut Text>| {
                helpers::update_status(
                    &mut texts,
                    status,
                    format!("Dialog dismissed ({:?})", event.reason),
                );
            },
        );
        dialog
    };
    demo.dialog = initial_dialog;
    let open = helpers::action_button(cx, dialog_controls, "Open themed dialog");
    cx.commands.entity(open).observe(
        move |_: On<Activate>,
              demos: Query<&SurfaceThemeDemo>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            if let Ok(demo) = demos.single() {
                bevy_ui_material::components::containment::open_dialog(&mut commands, demo.dialog);
                helpers::update_status(&mut texts, status, "Opening themed dialog");
            }
        },
    );

    let controls = helpers::section(cx, page, "Theme controls");
    let row = helpers::row(cx, controls);
    let global = helpers::action_button(cx, row, "Toggle global surface/navigation themes");
    cx.commands.entity(global).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut SurfaceThemeDemo>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.global_on = !demo.global_on;
            apply_surface_theme(&mut theme, demo.global_on);
            let dialog = rebuild_surfaces(&mut commands, &theme, &children, &demo, status);
            demo.dialog = dialog;
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Global surface/navigation themes: {}",
                    if demo.global_on { "on" } else { "off" }
                ),
            );
        },
    );
    let override_button = helpers::action_button(cx, row, "Toggle builder override");
    cx.commands.entity(override_button).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut SurfaceThemeDemo>,
              theme: Res<Md3Theme>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.override_on = !demo.override_on;
            let dialog = rebuild_surfaces(&mut commands, &theme, &children, &demo, status);
            demo.dialog = dialog;
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Builder override: {}",
                    if demo.override_on { "on" } else { "off" }
                ),
            );
        },
    );
    cx.commands.entity(page).insert(demo);
}

//! Selection and communication component theme sample (MD3-F15).

use bevy::ecs::observer::On;
use bevy::ecs::system::Query;
use bevy::prelude::*;
use bevy_ui_material::components::communication::{
    Md3Badge, Md3Banner, Md3BannerActionPressed, Md3ProgressIndicator, Md3ProgressKind, Md3Snackbar,
};
use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3Chip, Md3ChipKind, Md3Slider, Md3Switch,
};
use bevy_ui_material::core::events::{Activate, Md3CheckboxChanged, Md3SliderChanged, Md3Toggled};
use bevy_ui_material::foundations::state_property::{
    Md3CheckboxThemeData, Md3SliderThemeData, Md3StateProperty, Md3SwitchThemeData,
};
use bevy_ui_material::{
    ElevationLevel, Md3BadgeThemeData, Md3BannerThemeData, Md3ChipThemeData,
    Md3ProgressIndicatorThemeData, Md3SnackBarThemeData, Md3Theme, SemanticToken, ShapeSpec,
};

use super::component_themes::clear_children;
use super::helpers;
use crate::runtime::SampleContext;

// ---------------------------------------------------------------------------
// MD3-F15: Component Themes: Selection & Communication
// ---------------------------------------------------------------------------

/// Theme toggles and host entities for the selection/communication sample.
#[derive(Component)]
struct SelectionThemeDemo {
    global_selection_on: bool,
    global_comm_on: bool,
    override_on: bool,
    selection_host: Entity,
    comm_host: Entity,
    banner_host: Entity,
    badge_anchor: Entity,
}

/// Sets or clears the global checkbox, switch, slider, and chip themes.
fn apply_selection_theme(theme: &mut Md3Theme, on: bool) {
    if !on {
        theme.checkbox_theme = None;
        theme.switch_theme = None;
        theme.slider_theme = None;
        theme.chip_theme = None;
        return;
    }
    let scheme = theme.color_scheme();
    theme.checkbox_theme = Some(Md3CheckboxThemeData {
        fill_color: Some(Md3StateProperty::constant(SemanticToken::Tertiary)),
        check_color: Some(Md3StateProperty::constant(SemanticToken::OnTertiary)),
        shape: Some(ShapeSpec::symmetrical(4.0)),
        ..Md3CheckboxThemeData::default()
    });
    theme.switch_theme = Some(Md3SwitchThemeData {
        track_color: Some(Md3StateProperty::constant(SemanticToken::Tertiary)),
        thumb_color: Some(Md3StateProperty::constant(SemanticToken::OnTertiary)),
        ..Md3SwitchThemeData::default()
    });
    theme.slider_theme = Some(
        bevy_ui_material::foundations::state_property::Md3SliderThemeData {
            track_height_dp: Some(10.0),
            thumb_size_dp: Some([26.0, 26.0]),
            active_track_color: Some(Md3StateProperty::constant(SemanticToken::Tertiary)),
            thumb_color: Some(Md3StateProperty::constant(SemanticToken::Tertiary)),
            ..Default::default()
        },
    );
    theme.chip_theme = Some(Md3ChipThemeData {
        background_color: Some(Md3StateProperty::constant(SemanticToken::TertiaryContainer)),
        shape: Some(ShapeSpec::symmetrical(12.0)),
        ..Md3ChipThemeData::default()
    });
    let _ = scheme;
}

/// Sets or clears the global badge, banner, progress, and snackbar themes.
fn apply_comm_theme(theme: &mut Md3Theme, on: bool) {
    if !on {
        theme.badge_theme = None;
        theme.banner_theme = None;
        theme.progress_indicator_theme = None;
        theme.snack_bar_theme = None;
        return;
    }
    theme.badge_theme = Some(Md3BadgeThemeData {
        background_color: Some(SemanticToken::Tertiary),
        text_color: Some(SemanticToken::OnTertiary),
        padding_dp: Some(8.0),
    });
    theme.banner_theme = Some(Md3BannerThemeData {
        background_color: Some(SemanticToken::TertiaryContainer),
        divider_color: Some(SemanticToken::Tertiary),
        elevation: Some(ElevationLevel::Level2),
        ..Md3BannerThemeData::default()
    });
    theme.progress_indicator_theme = Some(Md3ProgressIndicatorThemeData {
        color: Some(SemanticToken::Tertiary),
        track_color: Some(SemanticToken::SecondaryContainer),
        stop_color: Some(SemanticToken::Tertiary),
    });
    theme.snack_bar_theme = Some(Md3SnackBarThemeData {
        background_color: Some(SemanticToken::Tertiary),
        shape_radius_dp: Some(20.0),
        elevation: Some(ElevationLevel::Level3),
    });
}

/// Rebuilds all themed widgets in their host nodes with the current theme.
fn rebuild_selection_hosts(
    commands: &mut Commands,
    theme: &Md3Theme,
    children: &Query<&Children>,
    demo: &SelectionThemeDemo,
    status: Entity,
) {
    let scheme = theme.color_scheme();
    clear_children(commands, children, demo.selection_host);
    let mut checkbox = Md3Checkbox::checked().label("Remember me");
    if demo.override_on {
        checkbox = checkbox.theme_data(Md3CheckboxThemeData {
            fill_color: Some(Md3StateProperty::constant(SemanticToken::Secondary)),
            check_color: Some(Md3StateProperty::constant(SemanticToken::OnSecondary)),
            shape: Some(ShapeSpec::symmetrical(2.0)),
            ..Md3CheckboxThemeData::default()
        });
    }
    let checkbox_entity = checkbox.spawn(commands, demo.selection_host, theme);
    commands.entity(checkbox_entity).observe(
        move |event: On<Md3CheckboxChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, format!("Checkbox: {:?}", event.state));
        },
    );
    let _ = Md3Checkbox::new()
        .label("Unchecked")
        .spawn(commands, demo.selection_host, theme);
    let _ = Md3Checkbox::indeterminate()
        .tristate(true)
        .label("Tri-state")
        .spawn(commands, demo.selection_host, theme);
    let mut switch = Md3Switch::new(true)
        .with_icons()
        .semantic_label("Notifications");
    if demo.override_on {
        switch = switch.theme_data(Md3SwitchThemeData {
            track_color: Some(Md3StateProperty::constant(SemanticToken::Secondary)),
            thumb_color: Some(Md3StateProperty::constant(SemanticToken::OnSecondary)),
            ..Md3SwitchThemeData::default()
        });
    }
    let switch_entity = switch.spawn(commands, demo.selection_host, theme);
    commands.entity(switch_entity).observe(
        move |event: On<Md3Toggled>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Switch: {}", if event.selected { "on" } else { "off" }),
            );
        },
    );
    let mut slider = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(40.0)
        .label("Volume");
    if demo.override_on {
        slider = slider.theme_data(
            bevy_ui_material::foundations::state_property::Md3SliderThemeData {
                active_track_color: Some(Md3StateProperty::constant(SemanticToken::Secondary)),
                thumb_color: Some(Md3StateProperty::constant(SemanticToken::Secondary)),
                track_height_dp: Some(8.0),
                ..Default::default()
            },
        );
    }
    let slider_entity = slider.spawn(commands, demo.selection_host, theme);
    commands.entity(slider_entity).observe(
        move |event: On<Md3SliderChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, format!("Slider: {:.0}", event.value));
        },
    );
    let mut chip = Md3Chip::new("Filter", Md3ChipKind::Filter).selected(true);
    if demo.override_on {
        chip = chip.theme_data(Md3ChipThemeData {
            background_color: Some(Md3StateProperty::constant(
                SemanticToken::SecondaryContainer,
            )),
            shape: Some(ShapeSpec::symmetrical(8.0)),
            ..Md3ChipThemeData::default()
        });
    }
    let chip_entity = chip.spawn(commands, demo.selection_host, theme);
    commands.entity(chip_entity).observe(
        move |event: On<Md3Toggled>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Filter chip: {}",
                    if event.selected {
                        "selected"
                    } else {
                        "unselected"
                    }
                ),
            );
        },
    );
    let _ = Md3Chip::new("Assist", Md3ChipKind::Assist)
        .leading_icon("edit")
        .spawn(commands, demo.selection_host, theme);

    clear_children(commands, children, demo.banner_host);
    let mut banner = Md3Banner::new("Storage almost full").with_action("Manage");
    if demo.override_on {
        banner = banner.theme_data(Md3BannerThemeData {
            background_color: Some(SemanticToken::SecondaryContainer),
            divider_color: Some(SemanticToken::Secondary),
            elevation: Some(ElevationLevel::Level1),
            ..Md3BannerThemeData::default()
        });
    }
    let banner_entity = banner.spawn(commands, demo.banner_host, theme);
    commands.entity(banner_entity).observe(
        move |event: On<Md3BannerActionPressed>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Banner action: {}", event.label),
            );
        },
    );

    clear_children(commands, children, demo.badge_anchor);
    let anchor = demo.badge_anchor;
    commands.spawn((
        Text::new("Inbox"),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(11.0)),
            ..default()
        },
        TextColor(theme.color_scheme().on_surface_variant),
        ChildOf(anchor),
    ));
    let mut badge = Md3Badge::count(7);
    if demo.override_on {
        badge = badge.theme_data(Md3BadgeThemeData {
            background_color: Some(SemanticToken::Secondary),
            text_color: Some(SemanticToken::OnSecondary),
            padding_dp: Some(10.0),
        });
    }
    let _ = badge.spawn(commands, anchor, theme);

    clear_children(commands, children, demo.comm_host);
    let mut progress = Md3ProgressIndicator::linear()
        .determinate(0.45)
        .with_track_height(8.0)
        .with_end_stop();
    if demo.override_on {
        progress = progress.theme_data(Md3ProgressIndicatorThemeData {
            color: Some(SemanticToken::Secondary),
            track_color: Some(SemanticToken::TertiaryContainer),
            stop_color: Some(SemanticToken::Secondary),
        });
    }
    let _ = progress.spawn(commands, demo.comm_host, theme);
    let _ = Md3ProgressIndicator::circular()
        .indeterminate()
        .with_size(44.0)
        .spawn(commands, demo.comm_host, theme);
    let _ = scheme;
}

/// MD3-F15: Component Themes: Selection & Communication.
pub(super) fn spawn_component_themes_selection_comm(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::material_page(
        cx,
        "Component Themes: Selection & Communication",
        "Theme checkboxes, switches, sliders, chips, badges, banners, progress indicators, and snackbars; toggle global themes and builder overrides.",
    );
    let status = helpers::status(
        cx,
        page,
        "Interact with the controls, toggle component themes, and show a themed snackbar.",
    );
    let theme = cx.md3_theme;

    let selection_section = helpers::section(cx, page, "Selection controls");
    let selection_host = helpers::row(cx, selection_section);
    let comm_section = helpers::section(cx, page, "Communication widgets");
    let comm_row = helpers::row(cx, comm_section);
    let badge_anchor = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(56.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(56.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(16.0)),
                ..default()
            },
            BackgroundColor(theme.color_scheme().surface_container_high),
            ChildOf(comm_row),
        ))
        .id();
    helpers::spawn_text(
        cx,
        badge_anchor,
        "Inbox",
        11.0,
        theme.color_scheme().on_surface_variant,
    );
    let banner_host = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(comm_section),
        ))
        .id();
    let comm_host = cx
        .commands
        .spawn((
            Node {
                width: Val::Px(260.0),
                max_width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                row_gap: Val::Px(8.0),
                ..default()
            },
            ChildOf(comm_row),
        ))
        .id();

    // Populate initial widgets directly.
    let checkbox_entity =
        Md3Checkbox::checked()
            .label("Remember me")
            .spawn(cx.commands, selection_host, theme);
    cx.commands.entity(checkbox_entity).observe(
        move |event: On<Md3CheckboxChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, format!("Checkbox: {:?}", event.state));
        },
    );
    let _ = Md3Checkbox::new()
        .label("Unchecked")
        .spawn(cx.commands, selection_host, theme);
    let _ = Md3Checkbox::indeterminate()
        .tristate(true)
        .label("Tri-state")
        .spawn(cx.commands, selection_host, theme);
    let switch_entity = Md3Switch::new(true)
        .with_icons()
        .semantic_label("Notifications")
        .spawn(cx.commands, selection_host, theme);
    cx.commands.entity(switch_entity).observe(
        move |event: On<Md3Toggled>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Switch: {}", if event.selected { "on" } else { "off" }),
            );
        },
    );
    let slider_entity = Md3Slider::new()
        .bounds(0.0, 100.0)
        .value(40.0)
        .label("Volume")
        .spawn(cx.commands, selection_host, theme);
    cx.commands.entity(slider_entity).observe(
        move |event: On<Md3SliderChanged>, mut texts: Query<&mut Text>| {
            helpers::update_status(&mut texts, status, format!("Slider: {:.0}", event.value));
        },
    );
    let chip_entity = Md3Chip::new("Filter", Md3ChipKind::Filter)
        .selected(true)
        .spawn(cx.commands, selection_host, theme);
    cx.commands.entity(chip_entity).observe(
        move |event: On<Md3Toggled>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Filter chip: {}",
                    if event.selected {
                        "selected"
                    } else {
                        "unselected"
                    }
                ),
            );
        },
    );
    let _ = Md3Badge::count(7).spawn(cx.commands, badge_anchor, theme);
    let _ = Md3ProgressIndicator::linear()
        .determinate(0.45)
        .with_track_height(8.0)
        .with_end_stop()
        .spawn(cx.commands, comm_host, theme);
    let _ = Md3ProgressIndicator::circular()
        .indeterminate()
        .with_size(44.0)
        .spawn(cx.commands, comm_host, theme);
    let banner_entity = Md3Banner::new("Storage almost full")
        .with_action("Manage")
        .spawn(cx.commands, banner_host, theme);
    cx.commands.entity(banner_entity).observe(
        move |event: On<Md3BannerActionPressed>, mut texts: Query<&mut Text>| {
            helpers::update_status(
                &mut texts,
                status,
                format!("Banner action: {}", event.label),
            );
        },
    );

    let controls = helpers::section(cx, page, "Component theme controls");
    let row = helpers::row(cx, controls);
    let global_selection = helpers::action_button(cx, row, "Toggle global selection themes");
    cx.commands.entity(global_selection).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut SelectionThemeDemo>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.global_selection_on = !demo.global_selection_on;
            apply_selection_theme(&mut theme, demo.global_selection_on);
            rebuild_selection_hosts(&mut commands, &theme, &children, &demo, status);
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Global selection themes: {}",
                    if demo.global_selection_on {
                        "on"
                    } else {
                        "off"
                    }
                ),
            );
        },
    );
    let global_comm = helpers::action_button(cx, row, "Toggle global communication themes");
    cx.commands.entity(global_comm).observe(
        move |_: On<Activate>,
              mut theme: ResMut<Md3Theme>,
              mut demos: Query<&mut SelectionThemeDemo>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.global_comm_on = !demo.global_comm_on;
            apply_comm_theme(&mut theme, demo.global_comm_on);
            rebuild_selection_hosts(&mut commands, &theme, &children, &demo, status);
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Global communication themes: {}",
                    if demo.global_comm_on { "on" } else { "off" }
                ),
            );
        },
    );
    let override_button = helpers::action_button(cx, row, "Toggle builder override");
    cx.commands.entity(override_button).observe(
        move |_: On<Activate>,
              mut demos: Query<&mut SelectionThemeDemo>,
              theme: Res<Md3Theme>,
              children: Query<&Children>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(mut demo) = demos.single_mut() else {
                return;
            };
            demo.override_on = !demo.override_on;
            rebuild_selection_hosts(&mut commands, &theme, &children, &demo, status);
            helpers::update_status(
                &mut texts,
                status,
                format!(
                    "Builder overrides: {}",
                    if demo.override_on { "on" } else { "off" }
                ),
            );
        },
    );
    let snackbar = helpers::action_button(cx, row, "Show themed snackbar");
    cx.commands.entity(snackbar).observe(
        move |_: On<Activate>,
              demos: Query<&SelectionThemeDemo>,
              theme: Res<Md3Theme>,
              mut commands: Commands,
              mut texts: Query<&mut Text>| {
            let Ok(demo) = demos.single() else {
                return;
            };
            let mut builder = Md3Snackbar::new("Draft saved")
                .floating()
                .with_action("Undo")
                .with_close_icon()
                .with_duration(4.0);
            if demo.override_on {
                builder = builder.theme_data(Md3SnackBarThemeData {
                    background_color: Some(SemanticToken::Secondary),
                    shape_radius_dp: Some(12.0),
                    elevation: Some(ElevationLevel::Level2),
                });
            }
            let _ = builder.spawn(&mut commands, demo.comm_host, &theme);
            helpers::update_status(&mut texts, status, "Showing themed snackbar");
        },
    );
    let advance = helpers::action_button(cx, row, "Advance progress 10%");
    cx.commands.entity(advance).observe(
        move |_: On<Activate>,
              mut states: Query<
            &mut bevy_ui_material::components::communication::Md3ProgressState,
        >,
              mut texts: Query<&mut Text>| {
            for mut state in &mut states {
                if let Md3ProgressKind::Determinate(value) = state.kind {
                    let next = (value + 0.1).min(1.0);
                    state.kind = Md3ProgressKind::Determinate(next);
                }
            }
            helpers::update_status(&mut texts, status, "Progress advanced");
        },
    );
    helpers::caption(
        cx,
        controls,
        "Theme fields are read at spawn (or per frame for input decoration); builder theme_data overrides the field per slot.",
    );
    // Move the demo into the ECS after the initial widgets are spawned.
    cx.commands.entity(page).insert(SelectionThemeDemo {
        global_selection_on: false,
        global_comm_on: false,
        override_on: false,
        selection_host,
        comm_host,
        banner_host,
        badge_anchor,
    });
}

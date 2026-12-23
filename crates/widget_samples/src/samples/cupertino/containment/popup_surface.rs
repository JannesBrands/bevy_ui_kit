//! `CUP-X04`: `CupertinoPopupSurface` (`cupertino-cupertinopopupsurface`).

use bevy::prelude::*;
use bevy::ui::{BorderRadius, Overflow, PositionType};
use bevy_ui_cupertino::components::containment::{
    CupertinoPopupSurface, DIALOG_SURFACE_COLOR, TRANSPARENT_FILL,
};
use bevy_ui_cupertino::{
    CupertinoBgColor, CupertinoBrightness, CupertinoColors, CupertinoPopupSurfaceRoot,
    CupertinoSegmentedChanged, CupertinoSegmentedControl, CupertinoSlider, CupertinoSliderChanged,
    CupertinoSwitch, CupertinoSwitchChanged, CupertinoThemeData, cupertino_popup_backdrop_filter,
};
use bevy_ui_foundation::UiBackdropFilter;

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_dark_log_panel, spawn_node, spawn_row, spawn_text,
    spawn_text_weighted,
};

/// Stores the painted fill choice, blur sigma, and corner radius for the
/// live surface.
#[derive(Component, Clone, Copy)]
struct PopupDemoState {
    painted: bool,
    blur_sigma: f32,
    radius: f32,
}

/// Identifies which popup surface control produced a change event.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum PopupControl {
    Paint,
    Blur,
    Radius,
}

/// Marks the switch that flips the global appearance between light and dark.
#[derive(Component)]
struct PopupBrightnessControl;

/// Marks the live popup surface rebuilt from the demo controls.
#[derive(Component)]
struct PopupDemoSurface;

/// Marks the status line that describes the current popup surface spec.
#[derive(Component)]
struct PopupDemoStatus;

/// Builds the `CUP-X04` page with a live popup surface and static builder
/// variants.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoPopupSurface",
        "Compose translucent popup surfaces over a patterned stage, tune blur and corner radius, toggle the painted fill, and compare backdrop saturation specs.",
    );
    let theme = cx.cupertino_theme;
    let initial_state = PopupDemoState {
        painted: true,
        blur_sigma: 30.0,
        radius: 13.0,
    };

    let controls = spawn_card(cx, page);
    cx.commands.entity(controls).insert(initial_state);
    spawn_text_weighted(
        cx,
        controls,
        "Live popup surface controls",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "CupertinoPopupSurface stamps an elevated interface-level scope and a 30 dp popup backdrop filter (blur plus a brightness-selected saturation matrix). The spawn-time fill is the translucent dialog surface or transparent for the unpainted clip variant; the fill stays bound to CupertinoBgColor.",
    );

    let mode_row = spawn_row(cx, controls, 14.0);
    let painted =
        CupertinoSegmentedControl::new([(0_u32, "Painted fill"), (1, "Unpainted clip")], Some(0))
            .spawn(cx.commands, mode_row, theme);
    cx.commands
        .entity(painted)
        .insert(PopupControl::Paint)
        .observe(on_paint_changed);
    spawn_text(
        cx,
        mode_row,
        "Dark appearance",
        12.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let dark = matches!(theme.resolved_brightness(), CupertinoBrightness::Dark);
    let dark_switch = CupertinoSwitch::new(dark).spawn(cx.commands, mode_row, theme);
    cx.commands
        .entity(dark_switch)
        .insert(PopupBrightnessControl)
        .observe(on_brightness_changed);

    let blur_row = spawn_row(cx, controls, 10.0);
    spawn_caption(cx, blur_row, "Blur sigma 0-60 dp (12 divisions)");
    let blur = CupertinoSlider::new(30.0)
        .range(0.0, 60.0)
        .divisions(12)
        .width(260.0)
        .label("Popup blur sigma")
        .spawn(cx.commands, blur_row, theme);
    cx.commands
        .entity(blur)
        .insert(PopupControl::Blur)
        .observe(on_blur_changed);

    let radius_row = spawn_row(cx, controls, 10.0);
    spawn_caption(cx, radius_row, "Corner radius 0-30 dp (15 divisions)");
    let radius = CupertinoSlider::new(13.0)
        .range(0.0, 30.0)
        .divisions(15)
        .width(260.0)
        .label("Popup corner radius")
        .spawn(cx.commands, radius_row, theme);
    cx.commands
        .entity(radius)
        .insert(PopupControl::Radius)
        .observe(on_radius_changed);

    let status = spawn_dark_log_panel(cx, controls, format_status(&initial_state, theme));
    cx.commands.entity(status).insert(PopupDemoStatus);

    let stage_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        stage_card,
        "Interactive surface over a striped backdrop",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let stage = spawn_node(
        cx,
        stage_card,
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(156.0),
            position_type: PositionType::Relative,
            overflow: Overflow::clip(),
            border_radius: BorderRadius::all(Val::Px(12.0)),
            ..default()
        },
    );
    let stripes = spawn_node(
        cx,
        stage,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            ..default()
        },
    );
    for color in [
        CupertinoColors::SYSTEM_PINK,
        CupertinoColors::SYSTEM_ORANGE,
        CupertinoColors::SYSTEM_YELLOW,
        CupertinoColors::SYSTEM_GREEN,
        CupertinoColors::SYSTEM_TEAL,
        CupertinoColors::SYSTEM_BLUE,
        CupertinoColors::SYSTEM_PURPLE,
    ] {
        cx.commands.spawn((
            Node {
                height: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                ..default()
            },
            BackgroundColor(theme.resolved_color(&color)),
            ChildOf(stripes),
        ));
    }
    let overlay = spawn_node(
        cx,
        stage,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
    );
    let surface = CupertinoPopupSurface::new().spawn(cx.commands, overlay, theme);
    cx.commands.entity(surface).insert(PopupDemoSurface);
    cx.commands
        .entity(surface)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Px(228.0);
            node.height = Val::Px(88.0);
            node.align_items = AlignItems::Center;
            node.justify_content = JustifyContent::Center;
        });
    spawn_text(cx, surface, "Popup surface", 17.0, CupertinoColors::LABEL);
    spawn_caption(
        cx,
        stage_card,
        "bevy_ui 0.20 paints no backdrop pass, so stock rendering shows the translucent fill; the UiBackdropFilter spec is updated live for a host backdrop pass.",
    );

    let variants = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        variants,
        "Builder variants",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let variant_row = spawn_row(cx, variants, 12.0);
    for (label, builder, stage_color, label_color) in [
        (
            "Default · 13 dp",
            CupertinoPopupSurface::new(),
            CupertinoColors::SYSTEM_TEAL,
            CupertinoColors::LABEL,
        ),
        (
            // The unpainted surface is transparent over the dark indigo
            // stage, so a dark label would be unreadable there (X04-F2);
            // use a light label for this variant only.
            "Unpainted clip",
            CupertinoPopupSurface::unpainted(),
            CupertinoColors::SYSTEM_INDIGO,
            CupertinoColors::WHITE,
        ),
        (
            "Blur 0 · radius 24",
            CupertinoPopupSurface::new().blur_sigma(0.0).radius(24.0),
            CupertinoColors::SYSTEM_PINK,
            CupertinoColors::LABEL,
        ),
    ] {
        let cell = spawn_node(
            cx,
            variant_row,
            Node {
                width: Val::Px(190.0),
                max_width: Val::Percent(100.0),
                height: Val::Px(76.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(Val::Px(10.0)),
                overflow: Overflow::clip(),
                ..default()
            },
        );
        cx.commands
            .entity(cell)
            .insert(BackgroundColor(theme.resolved_color(&stage_color)));
        let surface = builder.spawn(cx.commands, cell, theme);
        cx.commands
            .entity(surface)
            .entry::<Node>()
            .and_modify(|mut node| {
                node.width = Val::Px(156.0);
                node.height = Val::Px(48.0);
                node.align_items = AlignItems::Center;
                node.justify_content = JustifyContent::Center;
            });
        spawn_text(cx, surface, label, 12.0, label_color);
    }
}

/// Formats the current fill, blur, radius, and saturation choice as status text.
fn format_status(state: &PopupDemoState, theme: &CupertinoThemeData) -> String {
    let fill = if state.painted {
        "painted translucent fill"
    } else {
        "unpainted clip"
    };
    let matrix = match theme.resolved_brightness() {
        CupertinoBrightness::Dark => "dark saturation matrix",
        _ => "light saturation matrix",
    };
    format!(
        "Spec: blur {:.0} dp · radius {:.0} dp · {fill} · {matrix}",
        state.blur_sigma, state.radius
    )
}

/// Applies the demo state to the live surface node and refreshes the status text.
#[allow(
    clippy::too_many_arguments,
    reason = "observer applies popup state to the surface and status"
)]
fn apply_popup_demo(
    state: PopupDemoState,
    theme: &CupertinoThemeData,
    surfaces: &mut Query<
        (
            &mut Node,
            &mut BackgroundColor,
            &mut CupertinoBgColor,
            &mut CupertinoPopupSurfaceRoot,
            &mut UiBackdropFilter,
        ),
        With<PopupDemoSurface>,
    >,
    statuses: &mut Query<&mut Text, With<PopupDemoStatus>>,
) {
    let fill = if state.painted {
        DIALOG_SURFACE_COLOR
    } else {
        TRANSPARENT_FILL
    };
    for (mut node, mut background, mut binding, mut marker, mut filter) in surfaces.iter_mut() {
        node.border_radius = BorderRadius::all(Val::Px(state.radius));
        background.0 = theme.resolved_color(&fill);
        binding.0 = fill;
        marker.blur_sigma = state.blur_sigma;
        marker.surface_painted = state.painted;
        *filter = cupertino_popup_backdrop_filter(theme.brightness, state.blur_sigma);
    }
    for mut text in statuses.iter_mut() {
        text.0 = format_status(&state, theme);
    }
}

/// Switches the live surface fill mode from the segmented control selection.
fn on_paint_changed(
    changed: On<CupertinoSegmentedChanged>,
    controls: Query<&PopupControl>,
    mut states: Query<&mut PopupDemoState>,
    theme: Res<CupertinoThemeData>,
    mut surfaces: Query<
        (
            &mut Node,
            &mut BackgroundColor,
            &mut CupertinoBgColor,
            &mut CupertinoPopupSurfaceRoot,
            &mut UiBackdropFilter,
        ),
        With<PopupDemoSurface>,
    >,
    mut statuses: Query<&mut Text, With<PopupDemoStatus>>,
) {
    if controls.get(changed.entity) != Ok(&PopupControl::Paint) {
        return;
    }
    let mut snapshot = None;
    for mut state in &mut states {
        state.painted = changed.value == 0;
        snapshot = Some(*state);
    }
    if let Some(state) = snapshot {
        apply_popup_demo(state, &theme, &mut surfaces, &mut statuses);
    }
}

/// Updates the live surface blur sigma from the slider value.
fn on_blur_changed(
    changed: On<CupertinoSliderChanged>,
    controls: Query<&PopupControl>,
    mut states: Query<&mut PopupDemoState>,
    theme: Res<CupertinoThemeData>,
    mut surfaces: Query<
        (
            &mut Node,
            &mut BackgroundColor,
            &mut CupertinoBgColor,
            &mut CupertinoPopupSurfaceRoot,
            &mut UiBackdropFilter,
        ),
        With<PopupDemoSurface>,
    >,
    mut statuses: Query<&mut Text, With<PopupDemoStatus>>,
) {
    if controls.get(changed.entity) != Ok(&PopupControl::Blur) {
        return;
    }
    let mut snapshot = None;
    for mut state in &mut states {
        state.blur_sigma = changed.value;
        snapshot = Some(*state);
    }
    if let Some(state) = snapshot {
        apply_popup_demo(state, &theme, &mut surfaces, &mut statuses);
    }
}

/// Updates the live surface corner radius from the slider value.
fn on_radius_changed(
    changed: On<CupertinoSliderChanged>,
    controls: Query<&PopupControl>,
    mut states: Query<&mut PopupDemoState>,
    theme: Res<CupertinoThemeData>,
    mut surfaces: Query<
        (
            &mut Node,
            &mut BackgroundColor,
            &mut CupertinoBgColor,
            &mut CupertinoPopupSurfaceRoot,
            &mut UiBackdropFilter,
        ),
        With<PopupDemoSurface>,
    >,
    mut statuses: Query<&mut Text, With<PopupDemoStatus>>,
) {
    if controls.get(changed.entity) != Ok(&PopupControl::Radius) {
        return;
    }
    let mut snapshot = None;
    for mut state in &mut states {
        state.radius = changed.value;
        snapshot = Some(*state);
    }
    if let Some(state) = snapshot {
        apply_popup_demo(state, &theme, &mut surfaces, &mut statuses);
    }
}

/// Flips the global theme brightness and reapplies the demo state to the surface.
fn on_brightness_changed(
    changed: On<CupertinoSwitchChanged>,
    switches: Query<&PopupBrightnessControl>,
    states: Query<&PopupDemoState>,
    mut theme: ResMut<CupertinoThemeData>,
    mut surfaces: Query<
        (
            &mut Node,
            &mut BackgroundColor,
            &mut CupertinoBgColor,
            &mut CupertinoPopupSurfaceRoot,
            &mut UiBackdropFilter,
        ),
        With<PopupDemoSurface>,
    >,
    mut statuses: Query<&mut Text, With<PopupDemoStatus>>,
) {
    if switches.get(changed.entity).is_err() {
        return;
    }
    theme.brightness = Some(if changed.value {
        CupertinoBrightness::Dark
    } else {
        CupertinoBrightness::Light
    });
    if let Some(state) = states.iter().next().copied() {
        apply_popup_demo(state, &theme, &mut surfaces, &mut statuses);
    }
}

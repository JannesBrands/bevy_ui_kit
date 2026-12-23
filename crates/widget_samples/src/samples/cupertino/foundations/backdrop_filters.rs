//! `CUP-F08`: Backdrop Filters (`cupertino-backdrop-filters`).

use bevy::color::Alpha;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, CornerRadius, Overflow, PositionType};
use bevy_ui_cupertino::{
    CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP, CupertinoActivated, CupertinoBrightness,
    CupertinoButton, CupertinoButtonSize, CupertinoColors, CupertinoSegmentedChanged,
    CupertinoSegmentedControl, CupertinoSlider, CupertinoSliderChanged, CupertinoSwitch,
    CupertinoSwitchChanged, CupertinoThemeData, cupertino_bar_backdrop_filter,
    cupertino_popup_backdrop_filter,
};
use bevy_ui_foundation::UiBackdropFilter;

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_row, spawn_text, spawn_text_weighted, wrap_text,
};

/// Marks the text that displays the current backdrop filter specification.
#[derive(Component)]
struct BackdropSpecLabel;

/// Marks the overlay that carries the current backdrop filter and fallback fill.
#[derive(Component)]
struct BackdropPreview;

/// Marks the centred label drawn over the backdrop preview overlay.
#[derive(Component)]
struct BackdropPreviewText;

/// Holds the preset, blur opt-in, and bar alpha chosen in the controls.
#[derive(Component, Clone, Copy)]
struct BackdropDemoState {
    preset: u32,
    blur_enabled: bool,
    bar_alpha: f32,
}

/// Builds the `CUP-F08` page for inspecting bar and popup backdrop filters.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "Backdrop Filters",
        "Inspect Cupertino bar and popup backdrop specifications with their blur and saturation matrices.",
    );
    let theme = cx.cupertino_theme;
    let state = BackdropDemoState {
        preset: 0,
        blur_enabled: true,
        bar_alpha: 0.94,
    };

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Backdrop filter controls",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let spec = spawn_text(
        cx,
        controls,
        backdrop_spec_text(theme, &state),
        12.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(spec).insert(BackdropSpecLabel);
    wrap_text(cx, spec);
    cx.commands.entity(controls).insert(state);

    let preset_row = spawn_row(cx, controls, 10.0);
    let segmented =
        CupertinoSegmentedControl::new([(0_u32, "Navigation bar"), (1, "Popup surface")], Some(0))
            .spawn(cx.commands, preset_row, cx.cupertino_theme);
    cx.commands
        .entity(segmented)
        .observe(on_backdrop_preset_changed);
    let blur_switch = CupertinoSwitch::checked().spawn(cx.commands, preset_row, cx.cupertino_theme);
    cx.commands.entity(blur_switch).observe(on_bar_blur_switch);
    spawn_caption(
        cx,
        preset_row,
        "Bar blur opt-in (enableBackgroundFilterBlur)",
    );

    let tuning_row = spawn_row(cx, controls, 10.0);
    let appearance = CupertinoButton::tinted("Toggle Appearance")
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, tuning_row, cx.cupertino_theme);
    cx.commands
        .entity(appearance)
        .observe(on_backdrop_brightness);
    spawn_caption(cx, tuning_row, "Bar alpha (opaque disables the blur gate)");
    let alpha = CupertinoSlider::new(state.bar_alpha)
        .range(0.4, 1.0)
        .divisions(12)
        .width(200.0)
        .label("Bar background alpha")
        .spawn(cx.commands, tuning_row, cx.cupertino_theme);
    cx.commands.entity(alpha).observe(on_bar_alpha_changed);
    spawn_caption(
        cx,
        controls,
        "cupertino_bar_backdrop_filter uses sigma 10 dp + identity matrix; cupertino_popup_backdrop_filter uses sigma 30 dp + a brightness-selected saturation matrix. bevy_ui 0.20 paints no backdrop pass, so the translucent fill below is the documented fallback.",
    );

    let preview_card = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        preview_card,
        "Backdrop preview",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let stage = cx
        .commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(132.0),
                position_type: PositionType::Relative,
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            ChildOf(preview_card),
        ))
        .id();
    let stripes = cx
        .commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                ..default()
            },
            ChildOf(stage),
        ))
        .id();
    // The outer stripes carry the stage radius on their outer corners so
    // no saturated square corners poke past the rounded overlay.
    let corner = CornerRadius::circular(Val::Px(12.0));
    for (index, color) in [
        CupertinoColors::SYSTEM_PINK,
        CupertinoColors::SYSTEM_ORANGE,
        CupertinoColors::SYSTEM_YELLOW,
        CupertinoColors::SYSTEM_GREEN,
        CupertinoColors::SYSTEM_TEAL,
        CupertinoColors::SYSTEM_BLUE,
        CupertinoColors::SYSTEM_PURPLE,
    ]
    .into_iter()
    .enumerate()
    {
        let border_radius = if index == 0 {
            BorderRadius {
                top_left: corner,
                bottom_left: corner,
                ..default()
            }
        } else if index == 6 {
            BorderRadius {
                top_right: corner,
                bottom_right: corner,
                ..default()
            }
        } else {
            BorderRadius::default()
        };
        cx.commands.spawn((
            Node {
                height: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                border_radius,
                ..default()
            },
            BackgroundColor(theme.resolved_color(&color)),
            ChildOf(stripes),
        ));
    }
    let (initial_filter, initial_fill) = compute_backdrop(theme, &state);
    let overlay = cx
        .commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(initial_fill),
            initial_filter,
            BackdropPreview,
            ChildOf(stage),
        ))
        .id();
    cx.commands.spawn((
        Text::new("UiBackdropFilter spec stamped · translucent fallback fill"),
        TextFont {
            font_size: FontSize::Px(15.0),
            weight: FontWeight(600),
            ..default()
        },
        TextColor(preview_text_color(theme)),
        BackdropPreviewText,
        Node::default(),
        Pickable::IGNORE,
        ChildOf(overlay),
    ));
}

/// Text colour readable on the translucent fallback fill: the theme
/// `LABEL` role (dark on light fills, light on dark fills). Fixed white
/// was white-on-white on the near-white light fill.
fn preview_text_color(theme: &CupertinoThemeData) -> Color {
    theme.resolved_color(&CupertinoColors::LABEL)
}

/// Computes the filter and translucent fallback fill for the current state.
fn compute_backdrop(
    theme: &CupertinoThemeData,
    state: &BackdropDemoState,
) -> (UiBackdropFilter, Color) {
    let dark = matches!(theme.resolved_brightness(), CupertinoBrightness::Dark);
    if state.preset == 1 {
        let filter = cupertino_popup_backdrop_filter(
            theme.brightness,
            CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP,
        );
        let fill = if dark {
            Color::srgba(0.14, 0.14, 0.16, 0.72)
        } else {
            Color::srgba(0.97, 0.97, 0.99, 0.72)
        };
        (filter, fill)
    } else {
        let filter = cupertino_bar_backdrop_filter(state.blur_enabled, state.bar_alpha);
        let fill = theme
            .resolved_bar_background_color()
            .with_alpha(state.bar_alpha);
        (filter, fill)
    }
}

/// Formats the active preset, source call, and filter values for display.
fn backdrop_spec_text(theme: &CupertinoThemeData, state: &BackdropDemoState) -> String {
    let (filter, _) = compute_backdrop(theme, state);
    let preset = if state.preset == 1 {
        "Popup surface"
    } else {
        "Navigation bar"
    };
    let source = if state.preset == 1 {
        format!(
            "cupertino_popup_backdrop_filter({:?}, {:.0} dp)",
            theme.brightness, CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP
        )
    } else {
        format!(
            "cupertino_bar_backdrop_filter({}, {:.2})",
            state.blur_enabled, state.bar_alpha
        )
    };
    format!(
        "{preset} · {source} · sigma: {:.1} dp · enabled: {} · paints(): {} · matrix[0]: {:.2}",
        filter.sigma_dp,
        filter.enabled,
        filter.paints(),
        filter.color_matrix[0]
    )
}

/// Applies the computed filter, fill, and labels to the preview entities.
fn apply_backdrop(
    theme: &CupertinoThemeData,
    state: &BackdropDemoState,
    preview: &mut Query<(&mut UiBackdropFilter, &mut BackgroundColor), With<BackdropPreview>>,
    labels: &mut Query<&mut Text, With<BackdropSpecLabel>>,
    preview_text: &mut Query<&mut TextColor, With<BackdropPreviewText>>,
) {
    let (filter, fill) = compute_backdrop(theme, state);
    for (mut spec, mut background) in preview.iter_mut() {
        *spec = filter;
        background.0 = fill;
    }
    let text_color = TextColor(preview_text_color(theme));
    for mut color in preview_text.iter_mut() {
        *color = text_color;
    }
    let label = backdrop_spec_text(theme, state);
    for mut text in labels.iter_mut() {
        text.0 = label.clone();
    }
}

/// Stores the selected preset and reapplies the backdrop preview.
fn on_backdrop_preset_changed(
    changed: On<CupertinoSegmentedChanged>,
    theme: Res<CupertinoThemeData>,
    mut states: Query<&mut BackdropDemoState>,
    mut preview: Query<(&mut UiBackdropFilter, &mut BackgroundColor), With<BackdropPreview>>,
    mut labels: Query<&mut Text, With<BackdropSpecLabel>>,
    mut preview_text: Query<&mut TextColor, With<BackdropPreviewText>>,
) {
    for mut state in states.iter_mut() {
        state.preset = changed.value;
        apply_backdrop(&theme, &state, &mut preview, &mut labels, &mut preview_text);
    }
}

/// Stores the bar blur opt-in and reapplies the backdrop preview.
fn on_bar_blur_switch(
    changed: On<CupertinoSwitchChanged>,
    theme: Res<CupertinoThemeData>,
    mut states: Query<&mut BackdropDemoState>,
    mut preview: Query<(&mut UiBackdropFilter, &mut BackgroundColor), With<BackdropPreview>>,
    mut labels: Query<&mut Text, With<BackdropSpecLabel>>,
    mut preview_text: Query<&mut TextColor, With<BackdropPreviewText>>,
) {
    for mut state in states.iter_mut() {
        state.blur_enabled = changed.value;
        apply_backdrop(&theme, &state, &mut preview, &mut labels, &mut preview_text);
    }
}

/// Stores the bar alpha from the slider and reapplies the preview.
fn on_bar_alpha_changed(
    changed: On<CupertinoSliderChanged>,
    theme: Res<CupertinoThemeData>,
    mut states: Query<&mut BackdropDemoState>,
    mut preview: Query<(&mut UiBackdropFilter, &mut BackgroundColor), With<BackdropPreview>>,
    mut labels: Query<&mut Text, With<BackdropSpecLabel>>,
    mut preview_text: Query<&mut TextColor, With<BackdropPreviewText>>,
) {
    for mut state in states.iter_mut() {
        state.bar_alpha = changed.value;
        apply_backdrop(&theme, &state, &mut preview, &mut labels, &mut preview_text);
    }
}

/// Flips the theme brightness and reapplies the backdrop preview.
fn on_backdrop_brightness(
    _: On<CupertinoActivated>,
    mut theme: ResMut<CupertinoThemeData>,
    mut states: Query<&mut BackdropDemoState>,
    mut preview: Query<(&mut UiBackdropFilter, &mut BackgroundColor), With<BackdropPreview>>,
    mut labels: Query<&mut Text, With<BackdropSpecLabel>>,
    mut preview_text: Query<&mut TextColor, With<BackdropPreviewText>>,
) {
    theme.brightness = Some(
        if matches!(theme.resolved_brightness(), CupertinoBrightness::Dark) {
            CupertinoBrightness::Light
        } else {
            CupertinoBrightness::Dark
        },
    );
    for state in states.iter() {
        apply_backdrop(&theme, &state, &mut preview, &mut labels, &mut preview_text);
    }
}

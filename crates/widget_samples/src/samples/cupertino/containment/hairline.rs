//! `CUP-X10`: `CupertinoHairline` (`cupertino-cupertinohairline`).

use bevy::prelude::*;
use bevy::text::{FontSize, LetterSpacing};
use bevy::ui::{AlignSelf, BorderRadius, UiRect};
use bevy_ui_cupertino::components::containment::hairline_thickness_dp;
use bevy_ui_cupertino::{
    CupertinoBgColor, CupertinoBrightness, CupertinoColors, CupertinoHairline,
    CupertinoListSection, CupertinoListTile, CupertinoSegmentedChanged, CupertinoSegmentedControl,
    CupertinoSlider, CupertinoSliderChanged, CupertinoSwitch, CupertinoSwitchChanged,
    CupertinoTextColor, CupertinoThemeData, CupertinoThemeScope,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    spawn_caption, spawn_card, spawn_dark_log_panel, spawn_node, spawn_row, spawn_scroll_body,
    spawn_text, spawn_text_weighted,
};

/// Stores the demo hairline mode and leading inset shared by the two
/// preview panels.
#[derive(Component, Clone, Copy)]
struct HairlineDemoState {
    physical: bool,
    inset: f32,
}

impl Default for HairlineDemoState {
    fn default() -> Self {
        Self {
            physical: true,
            inset: 20.0,
        }
    }
}

/// Identifies which hairline control produced a change event.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum HairlineControl {
    Mode,
    Inset,
}

/// Marks the status line that describes the current hairline settings.
#[derive(Component)]
struct HairlineStatus;

/// Marks the custom hairline nodes rebuilt when the demo controls change.
#[derive(Component)]
struct DemoHairline;

/// Marks the switch that flips the global appearance between light and dark.
#[derive(Component)]
struct DarkAppearanceSwitch;

/// Builds the `CUP-X10` page comparing hairline modes on light and dark panels.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoHairline",
        "Compare physical-pixel and fixed-dp hairlines over light and dark surfaces, adjust the leading inset, toggle appearance, and review automatic section hairlines.",
    );
    let body = spawn_scroll_body(cx, page);
    let theme = cx.cupertino_theme;
    let state = HairlineDemoState::default();

    let controls = spawn_card(cx, body);
    cx.commands.entity(controls).insert(state);
    spawn_text_weighted(
        cx,
        controls,
        "Hairline controls",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "List and form dividers are authored at 1 dp with physical_pixel: true and rescaled by inverse_scale_factor so they stay one physical pixel (about 0.333 dp at DPR 3). Fixed-dp hairlines keep their authored thickness, and all separator colors bind through CupertinoBgColor.",
    );
    let mode_row = spawn_row(cx, controls, 12.0);
    let mode =
        CupertinoSegmentedControl::new([(0_u32, "Physical pixel"), (1, "Fixed dp")], Some(0))
            .spawn(cx.commands, mode_row, theme);
    cx.commands
        .entity(mode)
        .insert(HairlineControl::Mode)
        .observe(on_mode_changed);
    spawn_text(
        cx,
        mode_row,
        "Dark appearance (global)",
        12.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let is_dark = matches!(theme.resolved_brightness(), CupertinoBrightness::Dark);
    let dark = CupertinoSwitch::new(is_dark).spawn(cx.commands, mode_row, theme);
    cx.commands
        .entity(dark)
        .insert(DarkAppearanceSwitch)
        .observe(on_dark_changed);

    let inset_row = spawn_row(cx, controls, 10.0);
    spawn_caption(cx, inset_row, "Leading inset 0-80 dp (16 divisions)");
    let inset = CupertinoSlider::new(state.inset)
        .range(0.0, 80.0)
        .divisions(16)
        .width(260.0)
        .label("Leading inset")
        .spawn(cx.commands, inset_row, theme);
    cx.commands
        .entity(inset)
        .insert(HairlineControl::Inset)
        .observe(on_inset_changed);

    let status = spawn_dark_log_panel(cx, controls, format_status(state, theme));
    cx.commands.entity(status).insert(HairlineStatus);

    let panels = spawn_row(cx, body, 12.0);
    let light_snapshot = theme
        .clone()
        .with_brightness(CupertinoBrightness::Light)
        .with_high_contrast(false);
    let light_panel = spawn_panel(
        cx,
        panels,
        "Light surface · system grouped background",
        &light_snapshot,
        CupertinoColors::SYSTEM_GROUPED_BACKGROUND,
    );
    spawn_custom_hairline(cx, light_panel, &light_snapshot, state);
    spawn_caption(
        cx,
        light_panel,
        "Separator binding resolves in the light quadrant.",
    );

    let dark_snapshot = theme
        .clone()
        .with_brightness(CupertinoBrightness::Dark)
        .with_high_contrast(false);
    let dark_panel = spawn_panel(
        cx,
        panels,
        "Dark surface · secondary grouped background",
        &dark_snapshot,
        CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND,
    );
    spawn_custom_hairline(cx, dark_panel, &dark_snapshot, state);
    spawn_caption(
        cx,
        dark_panel,
        "Separator binding resolves in the dark quadrant.",
    );

    let _section = CupertinoListSection::inset_grouped()
        .header("Automatic section hairlines")
        .footer("Rows here are real CupertinoListTile children of a section; the header divider, row separators, and borders spawn as CupertinoHairline nodes bound to the separator token.")
        .row(CupertinoListTile::notched("First row").additional_info("1"))
        .row(CupertinoListTile::notched("Second row").additional_info("2"))
        .row(CupertinoListTile::notched("Third row").additional_info("3"))
        .spawn(cx.commands, body, theme);
}

/// Spawns a themed preview panel with a title, used for the light and dark
/// hairline quadrants.
fn spawn_panel(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    title: &str,
    snapshot: &CupertinoThemeData,
    background: bevy_ui_cupertino::CupertinoDynamicColor,
) -> Entity {
    let panel = spawn_node(
        cx,
        parent,
        Node {
            width: Val::Px(410.0),
            max_width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            row_gap: Val::Px(8.0),
            padding: UiRect::all(Val::Px(12.0)),
            border_radius: BorderRadius::all(Val::Px(10.0)),
            ..default()
        },
    );
    cx.commands.entity(panel).insert((
        CupertinoThemeScope::new(snapshot.clone()),
        CupertinoBgColor(background),
        BackgroundColor(snapshot.resolved_color(&background)),
    ));
    cx.commands.spawn((
        Text::new(title),
        TextFont {
            font_size: FontSize::Px(snapshot.scaled_font_size(13.0)),
            ..default()
        },
        TextColor(snapshot.resolved_color(&CupertinoColors::LABEL)),
        CupertinoTextColor(CupertinoColors::LABEL),
        LetterSpacing::Px(snapshot.text_theme.text.letter_spacing),
        ChildOf(panel),
    ));
    panel
}

/// Spawns one custom hairline with the current mode and inset into a
/// preview panel.
fn spawn_custom_hairline(
    cx: &mut SampleContext<'_, '_, '_>,
    parent: Entity,
    theme: &CupertinoThemeData,
    state: HairlineDemoState,
) {
    let thickness = 1.0_f32;
    let rendered = hairline_thickness_dp(thickness, state.physical, 1.0);
    cx.commands.spawn((
        CupertinoHairline {
            inset_start_dp: state.inset,
            full_width: false,
            thickness_dp: thickness,
            physical_pixel: state.physical,
        },
        DemoHairline,
        Node {
            width: Val::Auto,
            align_self: AlignSelf::Stretch,
            height: Val::Px(rendered),
            margin: UiRect::left(Val::Px(state.inset)),
            flex_shrink: 0.0,
            ..default()
        },
        CupertinoBgColor(CupertinoColors::SEPARATOR),
        BackgroundColor(theme.resolved_color(&CupertinoColors::SEPARATOR)),
        Pickable::IGNORE,
        ChildOf(parent),
    ));
}

/// Formats the current hairline mode, inset, and appearance as status panel text.
fn format_status(state: HairlineDemoState, theme: &CupertinoThemeData) -> String {
    let rendered = hairline_thickness_dp(1.0, state.physical, 1.0);
    let mode = if state.physical {
        "physical pixel"
    } else {
        "fixed dp"
    };
    let appearance = match theme.resolved_brightness() {
        CupertinoBrightness::Dark => "dark",
        _ => "light",
    };
    format!(
        "Hairline: {mode} · authored 1.0 dp → {rendered:.2} dp at DPR 1 · leading inset {:.0} dp · global appearance {appearance}",
        state.inset
    )
}

/// Applies the demo state to every custom hairline node and refreshes the
/// status text.
fn apply_hairline_demo(
    state: HairlineDemoState,
    theme: &CupertinoThemeData,
    hairlines: &mut Query<(&mut CupertinoHairline, &mut Node), With<DemoHairline>>,
    statuses: &mut Query<&mut Text, With<HairlineStatus>>,
) {
    let rendered = hairline_thickness_dp(1.0, state.physical, 1.0);
    for (mut hairline, mut node) in hairlines.iter_mut() {
        hairline.inset_start_dp = state.inset;
        hairline.full_width = false;
        hairline.thickness_dp = 1.0;
        hairline.physical_pixel = state.physical;
        node.height = Val::Px(rendered);
        node.margin = UiRect::left(Val::Px(state.inset));
    }
    for mut text in statuses.iter_mut() {
        text.0 = format_status(state, theme);
    }
}

/// Updates the hairline mode from the segmented control and reapplies the
/// demo state.
fn on_mode_changed(
    changed: On<CupertinoSegmentedChanged>,
    controls: Query<&HairlineControl>,
    mut states: Query<&mut HairlineDemoState>,
    theme: Res<CupertinoThemeData>,
    mut hairlines: Query<(&mut CupertinoHairline, &mut Node), With<DemoHairline>>,
    mut statuses: Query<&mut Text, With<HairlineStatus>>,
) {
    if controls.get(changed.entity) != Ok(&HairlineControl::Mode) {
        return;
    }
    let mut snapshot = None;
    for mut state in &mut states {
        state.physical = changed.value == 0;
        snapshot = Some(*state);
    }
    if let Some(state) = snapshot {
        apply_hairline_demo(state, &theme, &mut hairlines, &mut statuses);
    }
}

/// Updates the leading inset from the slider and reapplies the demo state.
fn on_inset_changed(
    changed: On<CupertinoSliderChanged>,
    controls: Query<&HairlineControl>,
    mut states: Query<&mut HairlineDemoState>,
    theme: Res<CupertinoThemeData>,
    mut hairlines: Query<(&mut CupertinoHairline, &mut Node), With<DemoHairline>>,
    mut statuses: Query<&mut Text, With<HairlineStatus>>,
) {
    if controls.get(changed.entity) != Ok(&HairlineControl::Inset) {
        return;
    }
    let mut snapshot = None;
    for mut state in &mut states {
        state.inset = changed.value.clamp(0.0, 200.0);
        snapshot = Some(*state);
    }
    if let Some(state) = snapshot {
        apply_hairline_demo(state, &theme, &mut hairlines, &mut statuses);
    }
}

/// Flips the global theme brightness from the switch and reapplies the demo state.
fn on_dark_changed(
    changed: On<CupertinoSwitchChanged>,
    switches: Query<&DarkAppearanceSwitch>,
    states: Query<&HairlineDemoState>,
    mut theme: ResMut<CupertinoThemeData>,
    mut hairlines: Query<(&mut CupertinoHairline, &mut Node), With<DemoHairline>>,
    mut statuses: Query<&mut Text, With<HairlineStatus>>,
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
        apply_hairline_demo(state, &theme, &mut hairlines, &mut statuses);
    }
}

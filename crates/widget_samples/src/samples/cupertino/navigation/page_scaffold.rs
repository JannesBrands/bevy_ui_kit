//! `CUP-N03`: CupertinoPageScaffold (`cupertino-cupertinopagescaffold`).

use bevy::ecs::world::World;
use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoBgColor, CupertinoButton, CupertinoButtonSize, CupertinoColors,
    CupertinoNavigationBar, CupertinoPageScaffold, CupertinoStatusBarTap, CupertinoSwitchChanged,
    CupertinoThemeData,
};
use bevy_ui_foundation::{PrimaryScrollView, SafeAreaInsets, ViewInsets};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    SampleStatus, on_off, spawn_caption, spawn_card, spawn_row, spawn_scroll_body,
    spawn_scroll_raw, spawn_stage, spawn_status_panel, spawn_text_raw, spawn_text_weighted,
    spawn_toggle,
};

const TOP_SAFE_AREA_DP: f32 = 44.0;
const KEYBOARD_INSET_DP: f32 = 120.0;

/// Which scaffold setting a configure-card switch controls.
#[derive(Clone, Copy)]
enum ScaffoldToggleKind {
    ShowBar,
    OpaqueBar,
    Overlay,
    Resize,
    TopInset,
    KeyboardInset,
}

/// Marks a switch with the `ScaffoldToggleKind` setting it changes.
#[derive(Component)]
struct ScaffoldToggle(ScaffoldToggleKind);

/// Holds the preview's current switch settings and the scaffold entity they built.
#[derive(Component, Clone, Copy)]
struct ScaffoldConfig {
    show_bar: bool,
    opaque_bar: bool,
    overlay: bool,
    resize: bool,
    top_inset: bool,
    keyboard_inset: bool,
    scaffold: Option<Entity>,
}

/// Builds the scaffold demo with switches for the bar, insets, and keyboard resizing.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoPageScaffold",
        "A page container with a scaffold background, optional overlaid navigation bar, simulated safe-area and keyboard insets, and a status-bar tap that scrolls primary content back to the top.",
    );
    cx.commands.queue(|world: &mut World| {
        world.insert_resource(SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0));
        world.insert_resource(ViewInsets::new(0.0, 0.0, 0.0, 0.0));
    });

    let body = spawn_scroll_body(cx, page);
    let controls = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        controls,
        "Configure the scaffold",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "In the default overlay mode an opaque bar pads the content by its height, while the translucent bar lets content run underneath. Safe area and keyboard insets are simulated by writing the foundation SafeAreaInsets and ViewInsets resources.",
    );

    let switches = spawn_row(cx, controls, 18.0);
    for (label, value, kind) in [
        ("Navigation bar", true, ScaffoldToggleKind::ShowBar),
        ("Opaque bar", false, ScaffoldToggleKind::OpaqueBar),
        ("Overlay bar", true, ScaffoldToggleKind::Overlay),
        ("Resize for keyboard", true, ScaffoldToggleKind::Resize),
        ("Top safe area (44 dp)", false, ScaffoldToggleKind::TopInset),
        (
            "Keyboard inset (120 dp)",
            false,
            ScaffoldToggleKind::KeyboardInset,
        ),
    ] {
        let switch = spawn_toggle(cx, switches, label, value);
        cx.commands
            .entity(switch)
            .insert(ScaffoldToggle(kind))
            .observe(on_toggle_changed);
    }

    let actions = spawn_row(cx, controls, 8.0);
    let status_tap = CupertinoButton::tinted("Emit status-bar tap")
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, actions, cx.cupertino_theme);
    cx.commands
        .entity(status_tap)
        .observe(on_status_bar_tap_button);

    let preview_card = spawn_card(cx, body);
    spawn_text_weighted(
        cx,
        preview_card,
        "Live preview · CupertinoPageScaffold",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let stage = spawn_stage(cx, preview_card, 340.0);
    let initial = ScaffoldConfig {
        show_bar: true,
        opaque_bar: false,
        overlay: true,
        resize: true,
        top_inset: false,
        keyboard_inset: false,
        scaffold: None,
    };
    let scaffold = spawn_scaffold_preview(cx.commands, cx.cupertino_theme, stage, initial);
    let mut config = initial;
    config.scaffold = Some(scaffold);
    let status = SampleStatus::new(format_status(&config));
    cx.commands.entity(stage).insert(config);
    spawn_status_panel(cx, controls, status);
    spawn_caption(
        cx,
        preview_card,
        "The content area holds a primary ScrollView with a coloured top banner so overlay padding, scroll-under, and bottom inset changes are visible. Emit a status-bar tap after scrolling to animate the primary view back to offset zero.",
    );
}

/// Formats the status headline from the bar state and the inset values in `dp`.
fn format_status(config: &ScaffoldConfig) -> String {
    let bar = if !config.show_bar {
        "off"
    } else if config.opaque_bar {
        "on (opaque)"
    } else {
        "on (translucent)"
    };
    format!(
        "Bar: {bar} · Overlay: {} · Resize for keyboard: {} · Safe area top: {:.0} dp · Keyboard inset: {:.0} dp",
        on_off(config.overlay),
        on_off(config.resize),
        if config.top_inset {
            TOP_SAFE_AREA_DP
        } else {
            0.0
        },
        if config.keyboard_inset {
            KEYBOARD_INSET_DP
        } else {
            0.0
        }
    )
}

/// Spawns a scrollable scaffold preview shaped by `config` and returns the scaffold entity.
fn spawn_scaffold_preview(
    commands: &mut Commands,
    theme: &CupertinoThemeData,
    host: Entity,
    config: ScaffoldConfig,
) -> Entity {
    let (scroll, body) = spawn_scroll_raw(commands, None, 0.0);
    commands.entity(scroll).insert(PrimaryScrollView);
    let banner_color = CupertinoColors::SYSTEM_TEAL;
    let banner = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(72.0),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                padding: UiRect {
                    left: Val::Px(16.0),
                    right: Val::Px(16.0),
                    ..default()
                },
                ..default()
            },
            CupertinoBgColor(banner_color),
            BackgroundColor(theme.resolved_color(&banner_color)),
            ChildOf(body),
        ))
        .id();
    let _ = spawn_text_raw(
        commands,
        banner,
        theme,
        "Content top · scroll-under banner",
        16.0,
        600,
        CupertinoColors::WHITE,
    );
    for index in 1..=14 {
        let row = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(36.0),
                    flex_shrink: 0.0,
                    align_items: AlignItems::Center,
                    padding: UiRect {
                        left: Val::Px(16.0),
                        right: Val::Px(16.0),
                        ..default()
                    },
                    ..default()
                },
                ChildOf(body),
            ))
            .id();
        let _ = spawn_text_raw(
            commands,
            row,
            theme,
            format!("Page row {index}"),
            14.0,
            400,
            CupertinoColors::LABEL,
        );
    }

    let mut scaffold = CupertinoPageScaffold::new()
        .child(scroll)
        .overlay_navigation_bar(config.overlay)
        .resize_to_avoid_bottom_inset(config.resize);
    if config.show_bar {
        let mut bar = CupertinoNavigationBar::new("Scaffold")
            .back_button(false)
            .automatic_background_visibility(false);
        if config.opaque_bar {
            bar = bar.background(CupertinoColors::SYSTEM_BACKGROUND);
        }
        scaffold = scaffold.navigation_bar(bar);
    }
    scaffold.spawn(commands, host, theme)
}

/// Despawns the old preview scaffold, rebuilds it from `config`, and refreshes the status.
fn rebuild_scaffold(
    commands: &mut Commands,
    theme: &CupertinoThemeData,
    host: Entity,
    config: &mut ScaffoldConfig,
    statuses: &mut Query<(&mut SampleStatus, &mut Text)>,
) {
    if let Some(old) = config.scaffold.take() {
        commands.entity(old).despawn();
    }
    config.scaffold = Some(spawn_scaffold_preview(commands, theme, host, *config));
    for (mut status, mut text) in statuses.iter_mut() {
        status.headline = format_status(config);
        text.0 = status.render();
    }
}

/// Applies a switch change to the inset resources and rebuilds the scaffold preview.
fn on_toggle_changed(
    changed: On<CupertinoSwitchChanged>,
    toggles: Query<&ScaffoldToggle>,
    mut configs: Query<(Entity, &mut ScaffoldConfig)>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
    mut commands: Commands,
    theme: Res<CupertinoThemeData>,
    mut safe_area: Option<ResMut<SafeAreaInsets>>,
    mut view_insets: Option<ResMut<ViewInsets>>,
) {
    let Ok(toggle) = toggles.get(changed.entity) else {
        return;
    };
    match toggle.0 {
        ScaffoldToggleKind::TopInset => {
            if let Some(insets) = safe_area.as_deref_mut() {
                insets.top = if changed.value { TOP_SAFE_AREA_DP } else { 0.0 };
            }
        }
        ScaffoldToggleKind::KeyboardInset => {
            if let Some(insets) = view_insets.as_deref_mut() {
                insets.bottom = if changed.value {
                    KEYBOARD_INSET_DP
                } else {
                    0.0
                };
            }
        }
        _ => {}
    }
    for (host, mut config) in &mut configs {
        match toggle.0 {
            ScaffoldToggleKind::ShowBar => config.show_bar = changed.value,
            ScaffoldToggleKind::OpaqueBar => config.opaque_bar = changed.value,
            ScaffoldToggleKind::Overlay => config.overlay = changed.value,
            ScaffoldToggleKind::Resize => config.resize = changed.value,
            ScaffoldToggleKind::TopInset => config.top_inset = changed.value,
            ScaffoldToggleKind::KeyboardInset => config.keyboard_inset = changed.value,
        }
        rebuild_scaffold(&mut commands, &theme, host, &mut config, &mut statuses);
    }
}

/// Emits a `CupertinoStatusBarTap` scoped to the preview scaffold, then logs it.
fn on_status_bar_tap_button(
    _activated: On<CupertinoActivated>,
    configs: Query<&ScaffoldConfig>,
    mut statuses: Query<(&mut SampleStatus, &mut Text)>,
    mut commands: Commands,
) {
    let Some(config) = configs.iter().next() else {
        return;
    };
    let Some(scaffold) = config.scaffold else {
        return;
    };
    commands.trigger(CupertinoStatusBarTap { entity: scaffold });
    for (mut status, mut text) in &mut statuses {
        status.record("CupertinoStatusBarTap emitted · scoped ScrollToTop");
        text.0 = status.render();
    }
}

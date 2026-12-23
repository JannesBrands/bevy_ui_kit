//! `CUP-F06`: Focus Halo (`cupertino-focus-halo`).

use bevy::input_focus::InputFocusVisible;
use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy_ui_cupertino::{
    CUPERTINO_FOCUS_COLOR_LIGHTNESS, CUPERTINO_FOCUS_COLOR_OPACITY,
    CUPERTINO_FOCUS_COLOR_SATURATION, CUPERTINO_FOCUS_HALO_WIDTH_DP, CupertinoActivated,
    CupertinoButton, CupertinoButtonFocusChanged, CupertinoButtonSize, CupertinoColors,
    CupertinoFocusHaloColor, CupertinoFocusHaloGeometry, CupertinoFocusHaloPolicy, CupertinoSwitch,
    CupertinoSwitchChanged, CupertinoThemeData, cupertino_focus_halo_color,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{spawn_caption, spawn_card, spawn_row, spawn_text, spawn_text_weighted};

/// Marks the status text reporting which button holds keyboard focus.
#[derive(Component)]
struct FocusDemoStatus;

/// Marks the status text reporting the most recent button activation.
#[derive(Component)]
struct FocusActivationStatus;

/// Marks the status text reporting the focus halo policy setting.
#[derive(Component)]
struct FocusPolicyStatus;

/// Builds the `CUP-F06` page demonstrating keyboard-only focus halos.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "Focus Halo",
        "Keyboard focus paints the Cupertino focus halo; pointer presses suppress it.",
    );
    let theme = cx.cupertino_theme;

    let controls = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        controls,
        "Tab through the buttons to paint the keyboard-only halo",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    spawn_caption(
        cx,
        controls,
        "Each control below is a real CupertinoButton with CupertinoFocusHalo. Clicking suppresses the halo for pointer focus; press Tab (or arrow keys) to traverse keyboard focus.",
    );
    let row = spawn_row(cx, controls, 10.0);
    let default_halo = CupertinoButton::new("Default halo")
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, row, cx.cupertino_theme);
    let exact = CupertinoButton::tinted("Exact focus color")
        .size(CupertinoButtonSize::Small)
        .focus_color(CupertinoColors::SYSTEM_RED)
        .spawn(cx.commands, row, cx.cupertino_theme);
    let geometry = CupertinoButton::new("Custom geometry")
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, row, cx.cupertino_theme);
    cx.commands
        .entity(geometry)
        .insert(CupertinoFocusHaloGeometry::new(5.0, 2.0));
    let basis = CupertinoButton::filled("Purple halo basis")
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, row, cx.cupertino_theme);
    cx.commands
        .entity(basis)
        .insert(CupertinoFocusHaloColor(CupertinoColors::SYSTEM_PURPLE));

    for button in [default_halo, exact, geometry, basis] {
        cx.commands
            .entity(button)
            .observe(on_button_focus)
            .observe(on_button_activated);
    }

    let status = spawn_text(
        cx,
        controls,
        "Focus: none yet - press Tab to begin",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(status).insert(FocusDemoStatus);
    let activation = spawn_text(
        cx,
        controls,
        "Activation: none yet",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(activation).insert(FocusActivationStatus);

    let policy_row = spawn_row(cx, controls, 10.0);
    spawn_text(
        cx,
        policy_row,
        "Keyboard focus highlights (CupertinoFocusHaloPolicy)",
        13.0,
        CupertinoColors::LABEL,
    );
    let policy_switch =
        CupertinoSwitch::checked().spawn(cx.commands, policy_row, cx.cupertino_theme);
    cx.commands.entity(policy_switch).observe(on_policy_switch);
    let policy_status = spawn_text(
        cx,
        controls,
        "Policy: keyboard highlights enabled · pointer_focus: false",
        13.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    cx.commands.entity(policy_status).insert(FocusPolicyStatus);

    let tokens = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        tokens,
        "Halo colour and geometry tokens",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let token_row = spawn_row(cx, tokens, 12.0);
    let derived = cupertino_focus_halo_color(theme.resolved_color(&CupertinoColors::ACTIVE_BLUE));
    cx.commands.spawn((
        Node {
            width: Val::Px(120.0),
            max_width: Val::Percent(100.0),
            height: Val::Px(28.0),
            border_radius: BorderRadius::all(Val::Px(7.0)),
            ..default()
        },
        BackgroundColor(derived),
        ChildOf(token_row),
    ));
    spawn_caption(
        cx,
        token_row,
        format!(
            "Ring width: {CUPERTINO_FOCUS_HALO_WIDTH_DP} dp · HSL lightness: {CUPERTINO_FOCUS_COLOR_LIGHTNESS} · saturation: {CUPERTINO_FOCUS_COLOR_SATURATION} · opacity: {CUPERTINO_FOCUS_COLOR_OPACITY}"
        ),
    );
    spawn_caption(
        cx,
        tokens,
        "The default halo derives from fixed CupertinoColors::ACTIVE_BLUE; CupertinoFocusHaloColor overrides the basis and CupertinoFocusHaloExactColor paints focusColor verbatim. Geometry above uses width 5.0 dp at offset 2.0 dp.",
    );
}

/// Updates the focus status when a demo button gains or loses focus.
fn on_button_focus(
    changed: On<CupertinoButtonFocusChanged>,
    buttons: Query<&CupertinoButton>,
    mut status: Query<&mut Text, With<FocusDemoStatus>>,
) {
    let label = buttons
        .get(changed.entity)
        .map_or("button", |button| button.label.as_str());
    let message = if changed.focused {
        format!("Keyboard focus gained: {label}")
    } else {
        format!("Focus left: {label}")
    };
    for mut text in status.iter_mut() {
        text.0 = message.clone();
    }
}

/// Records the label of the activated demo button in the status text.
fn on_button_activated(
    event: On<CupertinoActivated>,
    buttons: Query<&CupertinoButton>,
    mut status: Query<&mut Text, With<FocusActivationStatus>>,
) {
    let label = buttons
        .get(event.entity)
        .map_or("button", |button| button.label.as_str());
    for mut text in status.iter_mut() {
        text.0 = format!("Activated: {label} (CupertinoActivated)");
    }
}

/// Applies the halo policy switch to pointer focus and visible-focus state.
fn on_policy_switch(
    changed: On<CupertinoSwitchChanged>,
    mut policy: ResMut<CupertinoFocusHaloPolicy>,
    mut focus_visible: Option<ResMut<InputFocusVisible>>,
    mut status: Query<&mut Text, With<FocusPolicyStatus>>,
) {
    policy.pointer_focus = !changed.value;
    // Persistent suppression (CUP-F06): while the switch is off, Tab
    // traversal must not resurrect halos — the shared clear system
    // would otherwise clear `pointer_focus` as soon as
    // `InputFocusVisible` flips back on.
    policy.suppressed = !changed.value;
    if let Some(visible) = focus_visible.as_deref_mut() {
        visible.0 = changed.value;
    }
    for mut text in status.iter_mut() {
        text.0 = if changed.value {
            "Policy: keyboard highlights enabled · pointer_focus: false".to_owned()
        } else {
            "Policy: pointer highlight suppression · pointer_focus: true".to_owned()
        };
    }
}

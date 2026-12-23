//! `CUP-A01`: `CupertinoButton` (`cupertino-cupertinobutton`).

use bevy::prelude::*;
use bevy_ui_cupertino::components::actions::{
    CUPERTINO_BUTTON_PRESS_FADE_SECS, CUPERTINO_BUTTON_PRESSED_OPACITY,
    CUPERTINO_BUTTON_RELEASE_FADE_SECS,
};
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoButton, CupertinoButtonFocusChanged, CupertinoButtonLongPress,
    CupertinoButtonSize, CupertinoColors, CupertinoIcon,
};

use crate::runtime::SampleContext;
use crate::ui::cupertino_page;

use super::common::{
    ensure_icon_font, spawn_caption, spawn_card, spawn_row, spawn_text, spawn_text_weighted,
};

/// Holds the activation count for the live events log in this sample.
#[derive(Component)]
struct ButtonActionLog {
    count: u32,
}

/// Marks the text line that reports the latest `CupertinoButtonLongPress` event.
#[derive(Component)]
struct ButtonLongPressStatus;

/// Marks the text line that reports the latest keyboard focus change for a button.
#[derive(Component)]
struct ButtonFocusStatus;

/// Builds the `CUP-A01` page covering button variants, sizes, states, and
/// live event logs.
pub(super) fn spawn(cx: &mut SampleContext<'_, '_, '_>) {
    let page = cupertino_page(
        cx,
        "CupertinoButton",
        "Plain, tinted, and filled buttons across sizes, states, icons, press fade, long press, and focus.",
    );
    ensure_icon_font(cx);

    let variants = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        variants,
        "Variants: Plain · Tinted · Filled",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let variant_row = spawn_row(cx, variants, 10.0);
    let plain = CupertinoButton::new("Plain").spawn(cx.commands, variant_row, cx.cupertino_theme);
    let tinted =
        CupertinoButton::tinted("Tinted").spawn(cx.commands, variant_row, cx.cupertino_theme);
    let filled =
        CupertinoButton::filled("Filled").spawn(cx.commands, variant_row, cx.cupertino_theme);
    for button in [plain, tinted, filled] {
        cx.commands
            .entity(button)
            .observe(on_button_action)
            .observe(on_button_focus);
    }
    spawn_caption(
        cx,
        variants,
        "Plain paints no container and uses the primary foreground; tinted uses primary fill at 12% light / 26% dark; filled uses primary fill with the contrasting label.",
    );

    let sizes = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        sizes,
        "Sizes and icon content",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let size_row = spawn_row(cx, sizes, 8.0);
    let small = CupertinoButton::new("Small")
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, size_row, cx.cupertino_theme);
    let medium = CupertinoButton::filled("Medium")
        .size(CupertinoButtonSize::Medium)
        .spawn(cx.commands, size_row, cx.cupertino_theme);
    let large = CupertinoButton::tinted("Large")
        .size(CupertinoButtonSize::Large)
        .spawn(cx.commands, size_row, cx.cupertino_theme);
    let with_icon = CupertinoButton::filled("Add item")
        .icon(CupertinoIcon::Plus)
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, size_row, cx.cupertino_theme);
    let share = CupertinoButton::tinted("Share")
        .icon(CupertinoIcon::Share)
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, size_row, cx.cupertino_theme);
    for button in [small, medium, large, with_icon, share] {
        cx.commands
            .entity(button)
            .observe(on_button_action)
            .observe(on_button_focus);
    }
    spawn_caption(
        cx,
        sizes,
        "Small: 12x6 padding, 28 dp minimum, actionSmall 15 pt text · Medium: 15x10 padding, 32 dp minimum · Large: 20x16 padding, 44 dp minimum, 12 dp radius. Leading icons default to 20 pt.",
    );

    let states = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        states,
        "States and press feedback",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let state_row = spawn_row(cx, states, 8.0);
    let _ = CupertinoButton::new("Disabled plain")
        .disabled(true)
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, state_row, cx.cupertino_theme);
    let _ = CupertinoButton::tinted("Disabled tinted")
        .disabled(true)
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, state_row, cx.cupertino_theme);
    let _ = CupertinoButton::filled("Disabled filled")
        .disabled(true)
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, state_row, cx.cupertino_theme);
    let custom_fade = CupertinoButton::new("Custom fade 0.25")
        .pressed_opacity(Some(0.25))
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, state_row, cx.cupertino_theme);
    let long_press = CupertinoButton::filled("Hold for long press")
        .on_long_press(true)
        .size(CupertinoButtonSize::Small)
        .spawn(cx.commands, state_row, cx.cupertino_theme);
    cx.commands
        .entity(custom_fade)
        .observe(on_button_action)
        .observe(on_button_focus);
    cx.commands
        .entity(long_press)
        .observe(on_button_long_press)
        .observe(on_button_action)
        .observe(on_button_focus);
    spawn_caption(
        cx,
        states,
        format!(
            "Press fades to {} opacity over {:.0} ms and releases over {:.0} ms; disabled buttons reject pointer, keyboard, and semantic input. The long-press button emits CupertinoButtonLongPress and suppresses tap activation.",
            CUPERTINO_BUTTON_PRESSED_OPACITY,
            CUPERTINO_BUTTON_PRESS_FADE_SECS * 1000.0,
            CUPERTINO_BUTTON_RELEASE_FADE_SECS * 1000.0
        ),
    );

    let events = spawn_card(cx, page);
    spawn_text_weighted(
        cx,
        events,
        "Live button events and keyboard focus",
        14.0,
        600,
        CupertinoColors::LABEL,
    );
    let activation_log = spawn_text(
        cx,
        events,
        "Activations: 0 · last: none yet (CupertinoActivated)",
        13.0,
        CupertinoColors::LABEL,
    );
    cx.commands
        .entity(activation_log)
        .insert(ButtonActionLog { count: 0 });
    let long_press_status = spawn_text(
        cx,
        events,
        "CupertinoButtonLongPress: none yet",
        13.0,
        CupertinoColors::LABEL,
    );
    cx.commands
        .entity(long_press_status)
        .insert(ButtonLongPressStatus);
    let focus_status = spawn_text(
        cx,
        events,
        "Focus: none yet - press Tab to traverse buttons",
        13.0,
        CupertinoColors::LABEL,
    );
    cx.commands.entity(focus_status).insert(ButtonFocusStatus);
    spawn_caption(
        cx,
        events,
        "Buttons carry TabIndex(0) and a CupertinoFocusHalo; keyboard traversal paints the halo and emits CupertinoButtonFocusChanged, while a pointer press suppresses it until the next keyboard step.",
    );
}

/// Updates the activation log text whenever a sampled button fires
/// `CupertinoActivated`.
fn on_button_action(
    event: On<CupertinoActivated>,
    buttons: Query<&CupertinoButton>,
    mut logs: Query<(&mut ButtonActionLog, &mut Text)>,
) {
    let label = buttons
        .get(event.entity)
        .map_or("button", |button| button.label.as_str());
    for (mut log, mut text) in logs.iter_mut() {
        log.count = log.count.saturating_add(1);
        text.0 = format!(
            "Activations: {} · last: {label} (CupertinoActivated)",
            log.count
        );
    }
}

/// Updates the long-press status text when a sampled button fires
/// `CupertinoButtonLongPress`.
fn on_button_long_press(
    event: On<CupertinoButtonLongPress>,
    buttons: Query<&CupertinoButton>,
    mut status: Query<&mut Text, With<ButtonLongPressStatus>>,
) {
    let label = buttons
        .get(event.entity)
        .map_or("button", |button| button.label.as_str());
    for mut text in status.iter_mut() {
        text.0 = format!("CupertinoButtonLongPress received from {label}");
    }
}

/// Updates the focus status text when a sampled button fires
/// `CupertinoButtonFocusChanged`.
fn on_button_focus(
    changed: On<CupertinoButtonFocusChanged>,
    buttons: Query<&CupertinoButton>,
    mut status: Query<&mut Text, With<ButtonFocusStatus>>,
) {
    let label = buttons
        .get(changed.entity)
        .map_or("button", |button| button.label.as_str());
    let message = if changed.focused {
        format!("Focus gained: {label} (keyboard traversal)")
    } else {
        format!("Focus left: {label}")
    };
    for mut text in status.iter_mut() {
        text.0 = message.clone();
    }
}

//! FocusSurface, focus traversal/FocusKeyHandler, Shortcuts, and Actions samples.

use bevy::ecs::observer::On;
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::{FocusGained, FocusLost, FocusedInput};
use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent, UiRect, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    ActionInvoked, Actions, FocusOrderKey, GestureActivated, InvokeOutcome, KeyEventResult,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Renders the `FocusSurface` sample: three cards with autofocus, traversal
/// skipping, and focus styling.
pub(super) fn sample_focussurface(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "FocusSurface",
        "Click a card or press Tab / Shift-Tab; FocusSurface binds each string ID to a focusable entity.",
    );
    let holder = panel(cx, page, 390.0, 210.0);
    caption(
        cx,
        holder,
        "Alpha autofocuses · Beta is skipped by Tab but clickable",
    );
    let row = Row::new()
        .spacing(10.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let status_label = status(
        cx,
        holder,
        "Focus starts on Alpha; click a card or press Tab / Shift-Tab.",
    );

    for (id, label, autofocus, skip) in [
        ("surface-alpha", "Alpha", true, false),
        ("surface-beta", "Beta (skip)", false, true),
        ("surface-gamma", "Gamma", false, false),
    ] {
        let card = FocusSurface::new(id)
            .autofocus(autofocus)
            .skip_traversal(skip)
            .w_px(108.0)
            .h_px(76.0)
            .rounded(10.0)
            .bg(PANEL_LIGHT)
            .border(1.0, BORDER)
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center)
            .child(UiText::new(label).size(13.0).color(WHITE))
            .spawn_into(cx.commands, Some(row));
        let message = if skip {
            format!("Focused {label} — skip_traversal: clickable, skipped by Tab.")
        } else {
            format!("Focused {label} — click or Tab / Shift-Tab between cards.")
        };
        cx.commands.entity(card).observe(
            move |_: On<FocusGained>,
                  mut colors: Query<&mut BackgroundColor>,
                  mut nodes: Query<&mut Node>,
                  mut borders: Query<&mut BorderColor>,
                  mut texts: Query<&mut Text>| {
                if let Ok(mut color) = colors.get_mut(card) {
                    color.0 = ACCENT;
                }
                if let Ok(mut node) = nodes.get_mut(card) {
                    node.border = UiRect::all(Val::Px(2.0));
                }
                if let Ok(mut border) = borders.get_mut(card) {
                    *border = BorderColor::all(WHITE);
                }
                set_text(&mut texts, status_label, message.clone());
            },
        );
        cx.commands.entity(card).observe(
            move |_: On<FocusLost>,
                  mut colors: Query<&mut BackgroundColor>,
                  mut nodes: Query<&mut Node>,
                  mut borders: Query<&mut BorderColor>| {
                if let Ok(mut color) = colors.get_mut(card) {
                    color.0 = PANEL_LIGHT;
                }
                if let Ok(mut node) = nodes.get_mut(card) {
                    node.border = UiRect::all(Val::Px(1.0));
                }
                if let Ok(mut border) = borders.get_mut(card) {
                    *border = BorderColor::all(BORDER);
                }
            },
        );
    }
}

/// Renders the focus traversal sample: ordered cards with a `FocusKeyHandler`
/// that consumes H.
pub(super) fn sample_focus_traversal(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Focus Traversal & FocusKeyHandler",
        "Tab / Shift-Tab walks the ordered FocusSurface cards; pressing H is handled by the focused FocusKeyHandler.",
    );
    let holder = panel(cx, page, 410.0, 230.0);
    let row = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let status_label = status(
        cx,
        holder,
        "Focus starts on card 1. Press H for FocusKeyHandler, Tab / Shift-Tab to traverse.",
    );
    for (index, label) in ["One", "Two", "Three", "Four"].into_iter().enumerate() {
        let card = FocusSurface::new(format!("focus-tour-{index}"))
            .autofocus(index == 0)
            .order_key(FocusOrderKey::numeric(index as f64))
            .w_px(82.0)
            .h_px(72.0)
            .rounded(10.0)
            .bg(PANEL_LIGHT)
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center)
            .child(UiText::new(label).size(13.0).color(WHITE))
            .spawn_into(cx.commands, Some(row));
        cx.commands
            .entity(card)
            .insert(FocusKeyHandler::new(|_, event| {
                if event.state == ButtonState::Pressed && event.key_code == KeyCode::KeyH {
                    KeyEventResult::Handled
                } else {
                    KeyEventResult::Ignored
                }
            }));
        cx.commands.entity(card).observe(
            move |_: On<FocusGained>,
                  mut colors: Query<&mut BackgroundColor>,
                  mut texts: Query<&mut Text>| {
                if let Ok(mut color) = colors.get_mut(card) {
                    color.0 = ACCENT;
                }
                set_text(
                    &mut texts,
                    status_label,
                    format!("Focused card {label} (#{index}) — press H or Tab / Shift-Tab."),
                );
            },
        );
        cx.commands.entity(card).observe(
            move |_: On<FocusLost>, mut colors: Query<&mut BackgroundColor>| {
                if let Ok(mut color) = colors.get_mut(card) {
                    color.0 = PANEL_LIGHT;
                }
            },
        );
        cx.commands.entity(card).observe(
            move |event: On<FocusedInput<KeyboardInput>>, mut texts: Query<&mut Text>| {
                if event.input.state == ButtonState::Pressed
                    && event.input.key_code == KeyCode::KeyH
                {
                    set_text(
                        &mut texts,
                        status_label,
                        format!(
                            "FocusKeyHandler on card {label} returned KeyEventResult::Handled for H."
                        ),
                    );
                }
            },
        );
    }
}

/// Resource holding the counter value driven by the shortcut bindings.
#[derive(Resource)]
struct ShortcutDemo {
    value: i32,
}

/// Renders the `Shortcuts` sample, binding K, J, and Shift+R to actions on a
/// focused card.
pub(super) fn sample_shortcuts(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Shortcuts",
        "Focus the card, then press K (increment), J (decrement), or Shift+R (reset); ShortcutMap resolves the chord.",
    );
    cx.commands.insert_resource(ShortcutDemo { value: 0 });
    let holder = panel(cx, page, 380.0, 240.0);
    let status_label = status(
        cx,
        holder,
        "Focused surface ready — press K, J, or Shift+R. · value 0.",
    );
    let shortcuts = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyK), "increment")
        .bind(KeyChord::new(KeyCode::KeyJ), "decrement")
        .bind(KeyChord::new(KeyCode::KeyR).shift(), "reset")
        .action("increment", |_, _| {})
        .action("decrement", |_, _| {})
        .action("reset", |_, _| {})
        .w_full()
        .spawn_into(cx.commands, Some(holder));
    let card = FocusSurface::new("shortcut-focus")
        .autofocus(true)
        .w_full()
        .h_px(76.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("Shortcut surface · K / J / Shift+R")
                .size(13.0)
                .color(WHITE),
        )
        .spawn_into(cx.commands, Some(shortcuts));
    caption(
        cx,
        holder,
        "K = increment · J = decrement · Shift+R = reset",
    );

    cx.commands.entity(shortcuts).observe(
        move |event: On<ActionInvoked>,
              mut demo: ResMut<ShortcutDemo>,
              mut texts: Query<&mut Text>| {
            match event.intent.as_str() {
                "increment" => demo.value += 1,
                "decrement" => demo.value -= 1,
                "reset" => demo.value = 0,
                _ => {}
            }
            set_text(
                &mut texts,
                status_label,
                format!("Shortcut '{}' → value {}.", event.intent, demo.value),
            );
        },
    );
    cx.commands.entity(card).observe(
        move |_: On<FocusGained>,
              demo: Res<ShortcutDemo>,
              mut colors: Query<&mut BackgroundColor>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut color) = colors.get_mut(card) {
                color.0 = ACCENT;
            }
            set_text(
                &mut texts,
                status_label,
                format!(
                    "Shortcut surface focused — press K, J, or Shift+R. · value {}.",
                    demo.value
                ),
            );
        },
    );
    cx.commands.entity(card).observe(
        move |_: On<FocusLost>, mut colors: Query<&mut BackgroundColor>| {
            if let Ok(mut color) = colors.get_mut(card) {
                color.0 = PANEL_LIGHT;
            }
        },
    );
}

/// Resource holding the action counter and whether the `Actions` map is
/// enabled.
#[derive(Resource)]
struct ActionDemo {
    count: i32,
    enabled: bool,
}

/// Renders the `Actions` sample with buttons that invoke intents and a toggle
/// for enabling the map.
pub(super) fn sample_actions(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Actions",
        "Buttons invoke intents on an Actions map; ActionInvoked reports each handler run, and disabling the map returns FoundDisabled.",
    );
    cx.commands.insert_resource(ActionDemo {
        count: 0,
        enabled: true,
    });
    let holder = panel(cx, page, 390.0, 250.0);
    let status_label = status(cx, holder, "Actions enabled · count = 0.");
    let actions_entity = cx
        .commands
        .spawn(
            Actions::new()
                .action("increment", |_, _| {})
                .action("decrement", |_, _| {})
                .action("reset", |_, _| {}),
        )
        .id();
    let row = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let increment = button(cx, row, "Increment +");
    let decrement = button(cx, row, "Decrement -");
    let reset = button(cx, row, "Reset");
    let toggle = button(cx, holder, "Toggle actions enabled");

    cx.commands.entity(actions_entity).observe(
        move |event: On<ActionInvoked>,
              mut demo: ResMut<ActionDemo>,
              mut texts: Query<&mut Text>| {
            match event.intent.as_str() {
                "increment" => demo.count += 1,
                "decrement" => demo.count -= 1,
                "reset" => demo.count = 0,
                _ => {}
            }
            set_text(
                &mut texts,
                status_label,
                format!(
                    "Action '{}' invoked → count {} (actions {}).",
                    event.intent,
                    demo.count,
                    if demo.enabled { "enabled" } else { "disabled" }
                ),
            );
        },
    );
    for (button_entity, intent) in [
        (increment, "increment"),
        (decrement, "decrement"),
        (reset, "reset"),
    ] {
        cx.commands.entity(button_entity).observe(
            move |_: On<GestureActivated>,
                  actions_q: Query<&Actions>,
                  mut commands: Commands,
                  mut texts: Query<&mut Text>| {
                if let Ok(actions) = actions_q.get(actions_entity) {
                    match actions.invoke(intent, actions_entity, &mut commands) {
                        InvokeOutcome::Invoked | InvokeOutcome::InvokedNotConsumed => {}
                        InvokeOutcome::FoundDisabled => set_text(
                            &mut texts,
                            status_label,
                            format!("{intent}: FoundDisabled — Actions map is disabled."),
                        ),
                        InvokeOutcome::NotFound => {
                            set_text(&mut texts, status_label, format!("{intent}: NotFound."))
                        }
                    }
                }
            },
        );
    }
    cx.commands.entity(toggle).observe(
        move |_: On<GestureActivated>,
              mut actions_q: Query<&mut Actions>,
              mut demo: ResMut<ActionDemo>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut actions) = actions_q.get_mut(actions_entity) {
                actions.enabled = !actions.enabled;
                demo.enabled = actions.enabled;
                set_text(
                    &mut texts,
                    status_label,
                    if actions.enabled {
                        "Actions enabled — button invocations dispatch handlers."
                    } else {
                        "Actions disabled — button invocations return FoundDisabled."
                    },
                );
            }
        },
    );
}

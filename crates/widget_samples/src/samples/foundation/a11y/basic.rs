//! FND-A01 Semantics sample.

use bevy::a11y::AccessibilityNode;
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, BorderRadius, JustifyContent, UiRect};
use bevy::ui_widgets::{Activate, Button as UiButton};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    GestureActivated, SemanticsDecrement, SemanticsIncrement, SemanticsSetValue,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Spawns the `Semantics` sample page.
pub(super) fn sample_semantics(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Semantics",
        "SemanticsProperties describe roles, labels, values, hints and actions; Inspect reads the live properties and AccessibilityNode tree entries.",
    );
    enable_semantics_sync(cx.commands);
    let holder = panel(cx, page, 560.0, 470.0);
    let status_label = caption(
        cx,
        holder,
        "Use the action buttons to mutate properties; press Inspect semantics tree to read them.",
    );

    let annotation = Semantics::new(
        SemanticsProperties::default()
            .label("Storage card")
            .description("Annotated container")
            .value("42% used")
            .hint("Action hint text"),
    )
    .container(true)
    .fluid_w(500.0)
    .padding_xy(10.0, 8.0)
    .rounded(8.0)
    .bg(PANEL_LIGHT)
    .child(
        UiText::new("Annotated card · 42% used")
            .size(13.0)
            .color(TEXT),
    )
    .spawn_into(cx.commands, Some(holder));

    let slider = Semantics::new(
        SemanticsProperties::slider("Volume", 40.0, 0.0, 100.0)
            .description("Range control with Increment/Decrement actions"),
    )
    .container(true)
    .fluid_w(500.0)
    .padding_xy(10.0, 8.0)
    .rounded(8.0)
    .bg(PANEL_LIGHT)
    .spawn_into(cx.commands, Some(holder));
    let slider_visual = UiText::new("Volume: 40")
        .size(13.0)
        .color(TEXT)
        .spawn_into(cx.commands, Some(slider));

    let text_field = Semantics::new(
        SemanticsProperties::text_field("Display name")
            .value("Ada")
            .description("Text input with a SetValue action"),
    )
    .container(true)
    .fluid_w(500.0)
    .padding_xy(10.0, 8.0)
    .rounded(8.0)
    .bg(PANEL_LIGHT)
    .spawn_into(cx.commands, Some(holder));
    let text_visual = UiText::new("Display name: Ada")
        .size(13.0)
        .color(TEXT)
        .spawn_into(cx.commands, Some(text_field));

    let native_button = cx
        .commands
        .spawn((
            UiButton,
            Node {
                padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(ACCENT),
            AccessibleLabel::new("Native Button (role=Button)"),
            ChildOf(holder),
        ))
        .id();
    UiText::new("Native Button (role=Button)")
        .size(13.0)
        .color(Color::WHITE)
        .spawn_into(cx.commands, Some(native_button));

    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let inc_btn = button(cx, controls, "Increment action");
    let dec_btn = button(cx, controls, "Decrement action");
    let set_btn = button(cx, controls, "Set value action");
    let inspect_btn = button(cx, controls, "Inspect semantics tree");
    let readout = UiText::new("Press Inspect semantics tree to read properties and nodes.")
        .size(11.5)
        .color(MUTED)
        .spawn_into(cx.commands, Some(holder));

    wire_slider_actions(
        cx.commands,
        slider,
        slider_visual,
        status_label,
        inc_btn,
        dec_btn,
    );
    cx.commands
        .entity(set_btn)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            commands.trigger(SemanticsSetValue {
                entity: text_field,
                numeric_value: None,
                text_value: Some("Grace Hopper".to_owned()),
            });
        });
    cx.commands.entity(text_field).observe(
        move |event: On<SemanticsSetValue>,
              mut props: Query<&mut SemanticsProperties>,
              mut texts: Query<&mut Text>| {
            let value = event
                .text_value
                .clone()
                .unwrap_or_else(|| "Grace Hopper".to_owned());
            if let Ok(mut properties) = props.get_mut(text_field) {
                properties.value = Some(value.clone());
            }
            set_text(&mut texts, text_visual, format!("Display name: {value}"));
            set_text(
                &mut texts,
                status_label,
                format!("SemanticsSetValue action -> value \"{value}\"."),
            );
        },
    );
    cx.commands.entity(native_button).observe(
        move |_: On<Activate>, mut texts: Query<&mut Text>| {
            set_text(
                &mut texts,
                status_label,
                "Native Button activated; its Bevy node carries role=Button and a child-derived label.",
            );
        },
    );
    cx.commands.entity(inspect_btn).observe(
        move |_: On<GestureActivated>,
              props: Query<&SemanticsProperties>,
              nodes: Query<&AccessibilityNode>,
              mut texts: Query<&mut Text>| {
            let targets = [
                ("annotation", annotation),
                ("slider", slider),
                ("text field", text_field),
                ("button", native_button),
            ];
            let mut lines = Vec::new();
            for (name, entity) in targets {
                if let Ok(properties) = props.get(entity) {
                    lines.push(format!(
                        "{name}: role={:?} label={:?} value={:?} desc={:?} hint={:?} disabled={:?}",
                        properties.effective_role(),
                        properties.label,
                        properties.value,
                        properties.description,
                        properties.hint,
                        properties.disabled
                    ));
                } else {
                    lines.push(format!("{name}: properties=(none, Bevy widget role)"));
                }
                if let Ok(node) = nodes.get(entity) {
                    lines.push(format!(
                        "  node: role={:?} label={:?} live={:?} hidden={}",
                        node.0.role(),
                        node.0.label(),
                        node.0.live(),
                        node.0.is_hidden()
                    ));
                }
            }
            set_text(&mut texts, readout, lines.join("\n"));
        },
    );
}

/// Observes the slider's actions and wires the increment/decrement buttons.
fn wire_slider_actions(
    commands: &mut Commands,
    slider: Entity,
    slider_visual: Entity,
    status_label: Entity,
    inc_btn: Entity,
    dec_btn: Entity,
) {
    commands.entity(slider).observe(
        move |_: On<SemanticsIncrement>,
              mut props: Query<&mut SemanticsProperties>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut properties) = props.get_mut(slider) {
                let value = (properties.numeric_value.unwrap_or(0.0) + 10.0).clamp(0.0, 100.0);
                properties.numeric_value = Some(value);
                properties.value = Some(format!("{value:.0}"));
                set_text(&mut texts, slider_visual, format!("Volume: {value:.0}"));
                set_text(
                    &mut texts,
                    status_label,
                    format!("SemanticsIncrement action -> Volume {value:.0}."),
                );
            }
        },
    );
    commands.entity(slider).observe(
        move |_: On<SemanticsDecrement>,
              mut props: Query<&mut SemanticsProperties>,
              mut texts: Query<&mut Text>| {
            if let Ok(mut properties) = props.get_mut(slider) {
                let value = (properties.numeric_value.unwrap_or(0.0) - 10.0).clamp(0.0, 100.0);
                properties.numeric_value = Some(value);
                properties.value = Some(format!("{value:.0}"));
                set_text(&mut texts, slider_visual, format!("Volume: {value:.0}"));
                set_text(
                    &mut texts,
                    status_label,
                    format!("SemanticsDecrement action -> Volume {value:.0}."),
                );
            }
        },
    );
    commands
        .entity(inc_btn)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            commands.trigger(SemanticsIncrement {
                entity: slider,
                value: None,
            });
        });
    commands
        .entity(dec_btn)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            commands.trigger(SemanticsDecrement {
                entity: slider,
                value: None,
            });
        });
}

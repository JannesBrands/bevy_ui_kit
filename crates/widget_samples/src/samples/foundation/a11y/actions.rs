//! FND-A05 Announcements & Semantics Actions sample.

use bevy::ecs::observer::On;
use bevy::ecs::schedule::Schedules;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    AnnounceOverride, AutovalidateMode, FormFieldState, GestureActivated,
    SEMANTICS_ACTION_LONG_PRESS_ID, SemanticsCustomAction, SemanticsDecrement, SemanticsIncrement,
    SemanticsSetValue, announce,
};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Marks the hidden form field whose validator supplies the live politeness template.
#[derive(Component)]
struct LiveTemplate;

/// Caches the live override read from the hidden template field.
#[derive(Resource, Default)]
struct LiveTemplateOverride(Option<AnnounceOverride>);

/// Supplies the live-region override text while the template field is empty.
fn template_validator(field: &FormFieldState) -> Option<String> {
    if field.value.is_empty() {
        Some("Live template announcement".to_owned())
    } else {
        None
    }
}

/// Focuses then blurs the hidden template field so its live override is published once.
fn prepare_live_template_system(
    mut focus: ResMut<InputFocus>,
    mut step: Local<u8>,
    templates: Query<Entity, With<LiveTemplate>>,
    overrides: Query<&AnnounceOverride, With<LiveTemplate>>,
    mut stored: ResMut<LiveTemplateOverride>,
) {
    if *step == 0 {
        if let Some(entity) = templates.iter().next() {
            focus.set(entity, FocusCause::Auto);
            *step = 1;
        }
    } else if *step == 1 {
        focus.clear();
        *step = 2;
    }
    if stored.0.is_none() {
        if let Some(announce_override) = overrides.iter().next() {
            stored.0 = Some(announce_override.clone());
        }
    }
}

/// Sample state for the action log, slider value, and text value.
#[derive(Resource)]
struct ActionDemo {
    slider: f64,
    text: String,
    log: Vec<String>,
}

impl Default for ActionDemo {
    fn default() -> Self {
        Self {
            slider: 40.0,
            text: "Ada".to_owned(),
            log: Vec::new(),
        }
    }
}

impl ActionDemo {
    /// Adds a line to the log, keeping only the four most recent entries.
    fn push(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
        if self.log.len() > 4 {
            self.log.remove(0);
        }
    }

    /// Renders the log, or a waiting message when nothing has happened yet.
    fn log_text(&self) -> String {
        if self.log.is_empty() {
            "Event log: waiting for an action or announcement.".to_owned()
        } else {
            format!("Event log:\n{}", self.log.join("\n"))
        }
    }
}

/// Spawns the announcements and semantics actions sample page.
pub(super) fn sample_announcements_actions(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "Announcements & Semantics Actions",
        "Trigger live-region announcements and semantics actions; observers log every dispatch and update the target properties.",
    );
    enable_semantics_sync(cx.commands);
    cx.commands.insert_resource(ActionDemo::default());
    cx.commands.insert_resource(LiveTemplateOverride::default());
    cx.commands.spawn((
        Node {
            display: Display::None,
            ..default()
        },
        FormFieldState::new("__a11y_live_template", "")
            .with_value("")
            .autovalidate_mode(Some(AutovalidateMode::OnUnfocus))
            .validator(template_validator),
        LiveTemplate,
    ));
    cx.commands.queue(|world: &mut World| {
        world
            .resource_mut::<Schedules>()
            .add_systems(Update, prepare_live_template_system);
    });

    let holder = panel(cx, page, 540.0, 430.0);
    let status_label = caption(
        cx,
        holder,
        "Announcements use announce() with the live politeness captured from a blurred form field.",
    );
    let announce_target =
        UiText::new("Live region target · announcements update this node's label + live")
            .size(12.0)
            .color(MUTED)
            .spawn_into(cx.commands, Some(holder));
    cx.commands.entity(announce_target).insert(
        SemanticsProperties::default()
            .label("Live region target")
            .container(true),
    );
    let announce_row = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let announce_status = button(cx, announce_row, "Announce status");
    let announce_alert = button(cx, announce_row, "Announce alert");

    let slider = Semantics::new(
        SemanticsProperties::slider("Volume", 40.0, 0.0, 100.0)
            .description("Increment/Decrement/SetValue plus a long-press custom action")
            .long_press_action(),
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
            .description("Text input role with SetValue action"),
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

    let action_row = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let inc_action = button(cx, action_row, "Increment");
    let dec_action = button(cx, action_row, "Decrement");
    let set_action = button(cx, action_row, "Set value");
    let custom_action = button(cx, action_row, "Long-press");
    let log_label = UiText::new("Event log: waiting for an action or announcement.")
        .size(11.5)
        .color(MUTED)
        .spawn_into(cx.commands, Some(holder));

    wire_announcements(
        cx.commands,
        announce_status,
        announce_alert,
        announce_target,
        log_label,
    );
    wire_target_observers(
        cx.commands,
        slider,
        slider_visual,
        text_field,
        text_visual,
        status_label,
        log_label,
    );
    wire_action_triggers(
        cx.commands,
        inc_action,
        dec_action,
        set_action,
        custom_action,
        slider,
        text_field,
    );
}

/// Wires the announcement buttons to `announce()` on the live target.
fn wire_announcements(
    commands: &mut Commands,
    announce_status: Entity,
    announce_alert: Entity,
    announce_target: Entity,
    log_label: Entity,
) {
    for (button_entity, message) in [
        (announce_status, "Profile saved successfully."),
        (announce_alert, "Connection lost — retry now."),
    ] {
        commands.entity(button_entity).observe(
            move |_: On<GestureActivated>,
                  mut commands: Commands,
                  template: Res<LiveTemplateOverride>,
                  mut demo: ResMut<ActionDemo>,
                  mut texts: Query<&mut Text>| {
                if let Some(template_override) = &template.0 {
                    let live = template_override.live;
                    announce(&mut commands, announce_target, message, live);
                    demo.push(format!(
                        "announce(\"{message}\") -> AccessibilityNode label + live override"
                    ));
                    set_text(
                        &mut texts,
                        announce_target,
                        format!("Last announcement: {message}"),
                    );
                } else {
                    demo.push("announce: live template is still initializing".to_owned());
                }
                set_text(&mut texts, log_label, demo.log_text());
            },
        );
    }
}

/// Observes the slider and text field so semantics actions update their visuals.
fn wire_target_observers(
    commands: &mut Commands,
    slider: Entity,
    slider_visual: Entity,
    text_field: Entity,
    text_visual: Entity,
    status_label: Entity,
    log_label: Entity,
) {
    commands.entity(slider).observe(
        move |_: On<SemanticsIncrement>,
              mut demo: ResMut<ActionDemo>,
              mut props: Query<&mut SemanticsProperties>,
              mut texts: Query<&mut Text>| {
            let mut value = demo.slider;
            if let Ok(mut properties) = props.get_mut(slider) {
                value = (properties.numeric_value.unwrap_or(value) + 5.0).clamp(0.0, 100.0);
                properties.numeric_value = Some(value);
                properties.value = Some(format!("{value:.0}"));
            }
            demo.slider = value;
            demo.push(format!("SemanticsIncrement -> Volume {value:.0}"));
            set_text(&mut texts, slider_visual, format!("Volume: {value:.0}"));
            set_text(
                &mut texts,
                status_label,
                "SemanticsIncrement handled by observer.".to_owned(),
            );
            set_text(&mut texts, log_label, demo.log_text());
        },
    );
    commands.entity(slider).observe(
        move |_: On<SemanticsDecrement>,
              mut demo: ResMut<ActionDemo>,
              mut props: Query<&mut SemanticsProperties>,
              mut texts: Query<&mut Text>| {
            let mut value = demo.slider;
            if let Ok(mut properties) = props.get_mut(slider) {
                value = (properties.numeric_value.unwrap_or(value) - 5.0).clamp(0.0, 100.0);
                properties.numeric_value = Some(value);
                properties.value = Some(format!("{value:.0}"));
            }
            demo.slider = value;
            demo.push(format!("SemanticsDecrement -> Volume {value:.0}"));
            set_text(&mut texts, slider_visual, format!("Volume: {value:.0}"));
            set_text(
                &mut texts,
                status_label,
                "SemanticsDecrement handled by observer.".to_owned(),
            );
            set_text(&mut texts, log_label, demo.log_text());
        },
    );
    commands.entity(slider).observe(
        move |event: On<SemanticsCustomAction>,
              mut demo: ResMut<ActionDemo>,
              mut texts: Query<&mut Text>| {
            let kind = if event.action_id == SEMANTICS_ACTION_LONG_PRESS_ID {
                "long-press preset"
            } else {
                "custom"
            };
            demo.push(format!(
                "SemanticsCustomAction(id={}, {kind})",
                event.action_id
            ));
            set_text(&mut texts, log_label, demo.log_text());
        },
    );
    commands.entity(text_field).observe(
        move |event: On<SemanticsSetValue>,
              mut demo: ResMut<ActionDemo>,
              mut props: Query<&mut SemanticsProperties>,
              mut texts: Query<&mut Text>| {
            let mut value = event
                .text_value
                .clone()
                .or_else(|| event.numeric_value.map(|value| format!("{value:.0}")))
                .unwrap_or_default();
            if value.is_empty() {
                value = demo.text.clone();
            }
            if let Ok(mut properties) = props.get_mut(text_field) {
                properties.value = Some(value.clone());
            }
            demo.text = value.clone();
            demo.push(format!("SemanticsSetValue -> value \"{value}\""));
            set_text(&mut texts, text_visual, format!("Display name: {value}"));
            set_text(&mut texts, log_label, demo.log_text());
        },
    );
}

/// Wires the action buttons to trigger semantics events on their targets.
fn wire_action_triggers(
    commands: &mut Commands,
    inc_action: Entity,
    dec_action: Entity,
    set_action: Entity,
    custom_action: Entity,
    slider: Entity,
    text_field: Entity,
) {
    commands
        .entity(inc_action)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            commands.trigger(SemanticsIncrement {
                entity: slider,
                value: None,
            });
        });
    commands
        .entity(dec_action)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            commands.trigger(SemanticsDecrement {
                entity: slider,
                value: None,
            });
        });
    commands
        .entity(set_action)
        .observe(move |_: On<GestureActivated>, mut commands: Commands| {
            commands.trigger(SemanticsSetValue {
                entity: text_field,
                numeric_value: None,
                text_value: Some("Grace Hopper".to_owned()),
            });
        });
    commands.entity(custom_action).observe(
        move |_: On<GestureActivated>, mut commands: Commands| {
            commands.trigger(SemanticsCustomAction {
                entity: slider,
                action_id: SEMANTICS_ACTION_LONG_PRESS_ID,
            });
        },
    );
}

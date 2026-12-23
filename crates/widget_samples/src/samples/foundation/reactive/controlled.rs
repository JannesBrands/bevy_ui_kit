//! FND-R08 ControlledSync sample.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{GestureActivated, reconcile};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Sample-local mirror of both sides: the native value, the own value, and the last outcome text.
#[derive(Component)]
struct ControlledDemo {
    native: i32,
    own: i32,
    outcome: String,
}

/// Formats a `ControlledOutcome` as a short line naming which side won.
fn outcome_text(outcome: &ControlledOutcome<i32>) -> String {
    match outcome {
        ControlledOutcome::Native(value) => format!("Native leads -> own := {value}"),
        ControlledOutcome::Own(value) => format!("Own leads -> native := {value}"),
        ControlledOutcome::Unchanged(value) => format!("Unchanged · consensus = {value}"),
    }
}

/// Spawns the `ControlledSync` sample: four buttons move one or both sides, and `reconcile`
/// writes the winning value back to the other side.
pub(super) fn sample_controlledsync(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ControlledSync",
        "A controlled-native bridge marker stores the last agreed value; reconcile() lets the native side lead and writes the winner to the other side.",
    );
    let holder = panel(cx, page, 440.0, 320.0);
    let readout = caption(
        cx,
        holder,
        "Native value vs own state value · solve with Native +1, Own +1, or Both +1.",
    );
    let cards = Row::new()
        .spacing(10.0)
        .align_items(AlignItems::Center)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let native_card = Column::new()
        .w_px(160.0)
        .padding(10.0)
        .gap(4.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .main_axis_size(MainAxisSize::Min)
        .spawn_into(cx.commands, Some(cards));
    caption(cx, native_card, "Native widget value");
    let native_value = UiText::new("0")
        .size(26.0)
        .color(ACCENT)
        .spawn_into(cx.commands, Some(native_card));
    let own_card = Column::new()
        .w_px(160.0)
        .padding(10.0)
        .gap(4.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .main_axis_size(MainAxisSize::Min)
        .spawn_into(cx.commands, Some(cards));
    caption(cx, own_card, "Own state value");
    let own_value = UiText::new("0")
        .size(26.0)
        .color(ACCENT2)
        .spawn_into(cx.commands, Some(own_card));
    let agreed = caption(cx, holder, "ControlledSync last agreed: 0");
    let status = UiText::new("No reconciliation yet.")
        .size(13.0)
        .color(ACCENT3)
        .spawn_into(cx.commands, Some(holder));
    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let native_btn = button(cx, controls, "Native +1");
    let own_btn = button(cx, controls, "Own +1");
    let both_btn = button(cx, controls, "Both +1");
    let reset_btn = button(cx, controls, "Reset");

    cx.commands.entity(holder).insert((
        ControlledDemo {
            native: 0,
            own: 0,
            outcome: "No reconciliation yet.".to_owned(),
        },
        ControlledSync::adopted(0_i32),
    ));

    /// Copies the current demo values and the last agreed value into the readouts.
    fn refresh(
        demo: &ControlledDemo,
        sync: &ControlledSync<i32>,
        texts: &mut Query<&mut Text>,
        native_value: Entity,
        own_value: Entity,
        agreed: Entity,
        status: Entity,
    ) {
        set_text(texts, native_value, demo.native.to_string());
        set_text(texts, own_value, demo.own.to_string());
        let agreed_value = sync.last_agreed().copied().unwrap_or_default();
        set_text(
            texts,
            agreed,
            format!("ControlledSync last agreed: {agreed_value}"),
        );
        set_text(texts, status, demo.outcome.clone());
    }

    cx.commands.entity(native_btn).observe(
        move |_: On<GestureActivated>,
              mut roots: Query<(&mut ControlledDemo, &mut ControlledSync<i32>)>,
              mut texts: Query<&mut Text>| {
            if let Ok((mut demo, mut sync)) = roots.get_mut(holder) {
                demo.native += 1;
                let outcome = reconcile(Some(&demo.native), &demo.own, &mut sync);
                if let ControlledOutcome::Native(value) = &outcome {
                    demo.own = *value;
                }
                demo.outcome = format!("Native action: {}", outcome_text(&outcome));
                refresh(
                    &demo,
                    &sync,
                    &mut texts,
                    native_value,
                    own_value,
                    agreed,
                    status,
                );
            }
        },
    );
    cx.commands.entity(own_btn).observe(
        move |_: On<GestureActivated>,
              mut roots: Query<(&mut ControlledDemo, &mut ControlledSync<i32>)>,
              mut texts: Query<&mut Text>| {
            if let Ok((mut demo, mut sync)) = roots.get_mut(holder) {
                demo.own += 1;
                let outcome = reconcile(Some(&demo.native), &demo.own, &mut sync);
                if let ControlledOutcome::Own(value) = &outcome {
                    demo.native = *value;
                }
                demo.outcome = format!("Own action: {}", outcome_text(&outcome));
                refresh(
                    &demo,
                    &sync,
                    &mut texts,
                    native_value,
                    own_value,
                    agreed,
                    status,
                );
            }
        },
    );
    cx.commands.entity(both_btn).observe(
        move |_: On<GestureActivated>,
              mut roots: Query<(&mut ControlledDemo, &mut ControlledSync<i32>)>,
              mut texts: Query<&mut Text>| {
            if let Ok((mut demo, mut sync)) = roots.get_mut(holder) {
                demo.native += 1;
                demo.own += 1;
                let outcome = reconcile(Some(&demo.native), &demo.own, &mut sync);
                demo.outcome = format!("Both moved: {}", outcome_text(&outcome));
                refresh(
                    &demo,
                    &sync,
                    &mut texts,
                    native_value,
                    own_value,
                    agreed,
                    status,
                );
            }
        },
    );
    cx.commands.entity(reset_btn).observe(
        move |_: On<GestureActivated>,
              mut roots: Query<(&mut ControlledDemo, &mut ControlledSync<i32>)>,
              mut texts: Query<&mut Text>| {
            if let Ok((mut demo, mut sync)) = roots.get_mut(holder) {
                demo.native = 0;
                demo.own = 0;
                sync.adopt(0);
                demo.outcome = "Reset · both sides 0.".to_owned();
                refresh(
                    &demo,
                    &sync,
                    &mut texts,
                    native_value,
                    own_value,
                    agreed,
                    status,
                );
            }
        },
    );
}

//! FND-R01 ValueNotifier and FND-R02 ReactiveText samples.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{GestureActivated, ValueNotifier};

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Spawns the `ValueNotifier` sample: buttons write through the equality-gated notifier and log
/// whether a change was notified.
pub(super) fn sample_valuenotifier(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ValueNotifier",
        "Equality-gated notifier: values change only on a real difference; same-value writes skip the change tick.",
    );
    insert_notifier(cx, BoundCount { count: 0 });
    let holder = panel(cx, page, 380.0, 220.0);
    let readout = UiText::new("bound value: pending")
        .size(22.0)
        .color(TEXT)
        .spawn_into(cx.commands, Some(holder));
    cx.commands
        .entity(readout)
        .insert(ReactiveText::<ValueNotifier<BoundCount>>::new(|notifier| {
            format!("Count: {}", notifier.get().count)
        }));
    let log = caption(cx, holder, "Click Increment, then try Set same value.");
    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let inc = button(cx, controls, "Increment");
    let same = button(cx, controls, "Set same value");
    let reset = button(cx, controls, "Reset");

    cx.commands.entity(inc).observe(
        move |_: On<GestureActivated>,
              mut notifier: ResMut<ValueNotifier<BoundCount>>,
              mut texts: Query<&mut Text>| {
            let next = BoundCount {
                count: notifier.get().count + 1,
            };
            let notified = ValueNotifier::set(&mut notifier, next);
            let count = notifier.get().count;
            set_text(
                &mut texts,
                log,
                format!("set(count = {count}) -> notified={notified}"),
            );
        },
    );
    cx.commands.entity(same).observe(
        move |_: On<GestureActivated>,
              mut notifier: ResMut<ValueNotifier<BoundCount>>,
              mut texts: Query<&mut Text>| {
            let current = notifier.get().clone();
            let value = current.count;
            let notified = ValueNotifier::set(&mut notifier, current);
            set_text(
                &mut texts,
                log,
                format!("set(count = {value}) -> notified={notified}; no tick bump"),
            );
        },
    );
    cx.commands.entity(reset).observe(
        move |_: On<GestureActivated>,
              mut notifier: ResMut<ValueNotifier<BoundCount>>,
              mut texts: Query<&mut Text>| {
            let notified = ValueNotifier::set(&mut notifier, BoundCount { count: 0 });
            set_text(
                &mut texts,
                log,
                format!("reset -> notified={notified}; count = 0"),
            );
        },
    );
}

/// Sample-local text source: a title and a count projected by three `ReactiveText` bindings.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
struct ReactiveTextState {
    title: String,
    count: i32,
}

/// Spawns the `ReactiveText` sample: three bindings project one resource as count, doubled count,
/// and parity text.
pub(super) fn sample_reactivetext(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ReactiveText",
        "Three text entities bind to one resource; observers mutate it and the change-gated sync updates each projection.",
    );
    cx.commands.insert_resource(ReactiveTextState {
        title: "Status".to_owned(),
        count: 1,
    });
    register_reactive::<ReactiveTextState>(cx.commands);
    let holder = panel(cx, page, 380.0, 250.0);
    let primary = UiText::new("binding pending...")
        .size(22.0)
        .color(TEXT)
        .spawn_into(cx.commands, Some(holder));
    cx.commands
        .entity(primary)
        .insert(ReactiveText::<ReactiveTextState>::new(|state| {
            format!("Count: {}", state.count)
        }));
    let doubled = UiText::new("...")
        .size(14.0)
        .color(ACCENT3)
        .spawn_into(cx.commands, Some(holder));
    cx.commands
        .entity(doubled)
        .insert(ReactiveText::<ReactiveTextState>::new(|state| {
            format!("Doubled: {}", state.count * 2)
        }));
    let parity = UiText::new("...")
        .size(14.0)
        .color(MUTED)
        .spawn_into(cx.commands, Some(holder));
    cx.commands
        .entity(parity)
        .insert(ReactiveText::<ReactiveTextState>::new(|state| {
            let parity = if state.count % 2 == 0 { "even" } else { "odd" };
            format!(
                "Parity: {parity} · title: {} · sign: {}",
                state.title,
                if state.count < 0 {
                    "negative"
                } else {
                    "non-negative"
                }
            )
        }));
    let log = caption(
        cx,
        holder,
        "Buttons mutate the resource via ResMut; ReactiveText projects the new value.",
    );
    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let plus = button(cx, controls, "+1");
    let minus = button(cx, controls, "-1");
    let reset = button(cx, controls, "Reset");

    cx.commands.entity(plus).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<ReactiveTextState>,
              mut texts: Query<&mut Text>| {
            state.count += 1;
            let count = state.count;
            set_text(
                &mut texts,
                log,
                format!("Resource changed: count = {count}"),
            );
        },
    );
    cx.commands.entity(minus).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<ReactiveTextState>,
              mut texts: Query<&mut Text>| {
            state.count -= 1;
            let count = state.count;
            set_text(
                &mut texts,
                log,
                format!("Resource changed: count = {count}"),
            );
        },
    );
    cx.commands.entity(reset).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<ReactiveTextState>,
              mut texts: Query<&mut Text>| {
            state.count = 0;
            set_text(&mut texts, log, "Resource reset: count = 0");
        },
    );
}

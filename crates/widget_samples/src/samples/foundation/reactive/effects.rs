//! FND-R03 ReactiveBuilder and FND-R04 ReactiveEffect samples.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent};
use bevy_ui_foundation::GestureActivated;
use bevy_ui_foundation::prelude::*;

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Sample-local builder state: which card variant to show and whether the builder keeps the
/// previous child.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
struct BuilderState {
    variant: u8,
    frozen: bool,
}

/// Spawns the `ReactiveBuilder` sample: cycling variants rebuilds the child while the Keep
/// toggle preserves it.
pub(super) fn sample_reactivebuilder(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ReactiveBuilder",
        "The binding returns ReactiveOutput::Spawn to rebuild a child, or Keep to preserve the previous child untouched.",
    );
    cx.commands.insert_resource(BuilderState {
        variant: 0,
        frozen: false,
    });
    register_reactive::<BuilderState>(cx.commands);
    let holder = panel(cx, page, 380.0, 250.0);
    let root = Column::new()
        .fluid_w(340.0)
        .h_px(86.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    cx.commands
        .entity(root)
        .insert(ReactiveBuilder::<BuilderState>::new(|state, _previous| {
            if state.frozen {
                return ReactiveOutput::Keep;
            }
            let (label, color, text_color) = match state.variant % 3 {
                0 => ("Variant 0 · Spawn blue card", ACCENT, Color::WHITE),
                1 => ("Variant 1 · Spawn amber card", ACCENT2, ON_ACCENT2),
                _ => ("Variant 2 · Spawn green card", ACCENT3, Color::WHITE),
            };
            ReactiveOutput::spawn(
                Container::new()
                    .w_full()
                    .h_full()
                    .rounded(10.0)
                    .bg(color)
                    .align_items(AlignItems::Center)
                    .justify_content(JustifyContent::Center)
                    .child(UiText::new(label).size(14.0).color(text_color)),
            )
        }));
    let status_label = caption(cx, holder, "Builder output: variant 0 (not frozen).");
    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let cycle = button(cx, controls, "Cycle variant");
    let freeze = button(cx, controls, "Toggle Keep");

    cx.commands.entity(cycle).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<BuilderState>,
              mut texts: Query<&mut Text>| {
            state.variant = (state.variant + 1) % 3;
            let action = if state.frozen {
                "ReactiveOutput::Keep preserved the previous child"
            } else {
                "ReactiveOutput::Spawn rebuilt the child"
            };
            let variant = state.variant;
            set_text(
                &mut texts,
                status_label,
                format!("Variant {variant}: {action}."),
            );
        },
    );
    cx.commands.entity(freeze).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<BuilderState>,
              mut texts: Query<&mut Text>| {
            state.frozen = !state.frozen;
            let message = if state.frozen {
                "Keep enabled: next builder pass returns ReactiveOutput::Keep."
            } else {
                "Keep disabled: next pass returns ReactiveOutput::Spawn."
            };
            set_text(&mut texts, status_label, message);
        },
    );
}

/// Sample-local effect state: how many tiles to draw and whether they are highlighted.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
struct EffectState {
    items: u8,
    highlight: bool,
}

/// Spawns the `ReactiveEffect` sample: the rebuild callback respawns the tile subtree and counts
/// each run.
pub(super) fn sample_reactiveeffect(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ReactiveEffect",
        "A rebuild callback receives the resource, Commands, and its entity, then respawns the subtree on each change.",
    );
    cx.commands.insert_resource(EffectState {
        items: 2,
        highlight: false,
    });
    register_reactive::<EffectState>(cx.commands);
    let holder = panel(cx, page, 380.0, 280.0);
    let rebuilt = caption(
        cx,
        holder,
        "Effect rebuilds are counted each time the callback runs.",
    );
    let effect_root = Column::new()
        .fluid_w(340.0)
        .gap(8.0)
        .main_axis_size(MainAxisSize::Min)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(cx.commands, Some(holder));
    let rebuilds = Arc::new(AtomicU32::new(0));
    let run_counter = Arc::clone(&rebuilds);
    cx.commands
        .entity(effect_root)
        .insert(ReactiveEffect::<EffectState>::new(
            move |state, commands, entity| {
                let run = run_counter.fetch_add(1, Ordering::Relaxed) + 1;
                commands.entity(entity).despawn_children();
                let tiles = Row::new()
                    .spacing(6.0)
                    .wrap_row()
                    .spawn_into(commands, Some(entity));
                for index in 0..state.items {
                    let color = if state.highlight { ACCENT2 } else { ACCENT };
                    let text_color = if state.highlight {
                        ON_ACCENT2
                    } else {
                        Color::WHITE
                    };
                    Container::new()
                        .w_px(40.0)
                        .h_px(40.0)
                        .rounded(8.0)
                        .bg(color)
                        .align_items(AlignItems::Center)
                        .justify_content(JustifyContent::Center)
                        .child(
                            UiText::new(format!("{}", index + 1))
                                .size(13.0)
                                .color(text_color),
                        )
                        .spawn_into(commands, Some(tiles));
                }
                UiText::new(format!(
                    "Effect rebuild #{run} · {} item(s){}",
                    state.items,
                    if state.highlight {
                        " · highlighted"
                    } else {
                        ""
                    }
                ))
                .size(12.0)
                .color(MUTED)
                .spawn_into(commands, Some(entity));
            },
        ));
    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let add = button(cx, controls, "Add item");
    let remove = button(cx, controls, "Remove item");
    let highlight = button(cx, controls, "Toggle highlight");

    cx.commands.entity(add).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<EffectState>,
              mut texts: Query<&mut Text>| {
            state.items = (state.items + 1).min(6);
            set_text(
                &mut texts,
                rebuilt,
                format!("Add item -> {} item(s).", state.items),
            );
        },
    );
    cx.commands.entity(remove).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<EffectState>,
              mut texts: Query<&mut Text>| {
            state.items = state.items.saturating_sub(1);
            set_text(
                &mut texts,
                rebuilt,
                format!("Remove item -> {} item(s).", state.items),
            );
        },
    );
    cx.commands.entity(highlight).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<EffectState>,
              mut texts: Query<&mut Text>| {
            state.highlight = !state.highlight;
            set_text(
                &mut texts,
                rebuilt,
                if state.highlight {
                    "Toggle highlight -> on."
                } else {
                    "Toggle highlight -> off."
                },
            );
        },
    );
}

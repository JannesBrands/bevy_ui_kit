//! FND-R05 ReactiveVisible, FND-R06 ReactiveProgress, and FND-R07 KeyedList samples.

use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy::ui::{AlignItems, JustifyContent};
use bevy_ui_foundation::GestureActivated;
use bevy_ui_foundation::prelude::*;

use super::common::*;
use crate::runtime::SampleContext;
use crate::ui::Fluid;

/// Sample-local visibility flags, one per `ReactiveVisible` child.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
struct VisibilityState {
    show_alpha: bool,
    show_beta: bool,
}

/// Spawns the `ReactiveVisible` sample: two children whose visibility follows one field each of
/// `VisibilityState`, plus buttons that toggle them.
pub(super) fn sample_reactivevisible(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ReactiveVisible",
        "Each child carries a ReactiveVisible predicate bound to one resource; false sets Node.display to None.",
    );
    cx.commands.insert_resource(VisibilityState {
        show_alpha: true,
        show_beta: true,
    });
    register_reactive::<VisibilityState>(cx.commands);
    let holder = panel(cx, page, 380.0, 250.0);
    let alpha = Container::new()
        .fluid_w(340.0)
        .h_px(48.0)
        .rounded(8.0)
        .bg(ACCENT)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("Alpha — show_alpha predicate")
                .size(13.0)
                .color(Color::WHITE),
        )
        .spawn_into(cx.commands, Some(holder));
    cx.commands
        .entity(alpha)
        .insert(ReactiveVisible::<VisibilityState>::new(|state| {
            state.show_alpha
        }));
    let beta = Container::new()
        .fluid_w(340.0)
        .h_px(48.0)
        .rounded(8.0)
        .bg(ACCENT2)
        .align_items(AlignItems::Center)
        .justify_content(JustifyContent::Center)
        .child(
            UiText::new("Beta — show_beta predicate")
                .size(13.0)
                .color(ON_ACCENT2),
        )
        .spawn_into(cx.commands, Some(holder));
    cx.commands
        .entity(beta)
        .insert(ReactiveVisible::<VisibilityState>::new(|state| {
            state.show_beta
        }));
    let log = caption(
        cx,
        holder,
        "Toggle a predicate and watch its node leave layout.",
    );
    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let toggle_alpha = button(cx, controls, "Toggle Alpha");
    let toggle_beta = button(cx, controls, "Toggle Beta");

    cx.commands.entity(toggle_alpha).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<VisibilityState>,
              mut texts: Query<&mut Text>| {
            state.show_alpha = !state.show_alpha;
            set_text(
                &mut texts,
                log,
                format!(
                    "show_alpha = {} (Display::None when false).",
                    state.show_alpha
                ),
            );
        },
    );
    cx.commands.entity(toggle_beta).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<VisibilityState>,
              mut texts: Query<&mut Text>| {
            state.show_beta = !state.show_beta;
            set_text(
                &mut texts,
                log,
                format!(
                    "show_beta = {} (Display::None when false).",
                    state.show_beta
                ),
            );
        },
    );
}

/// Sample-local progress fraction in 0..=1, shared by the bar and the readout.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
struct ProgressState {
    progress: f32,
}

/// Formats `value` clamped to 0..=1 as a whole-percent readout label.
fn progress_readout_label(value: f32) -> String {
    format!("Progress: {:.0}%", value.clamp(0.0, 1.0) * 100.0)
}

/// Publishes the current fraction on the readout's ProgressIndicator
/// semantics (numeric value + label), mirroring the visible text.
fn publish_progress_semantics(
    semantics: &mut Query<&mut SemanticsProperties>,
    readout: Entity,
    value: f32,
) {
    if let Ok(mut props) = semantics.get_mut(readout) {
        props.numeric_value = Some(f64::from(value.clamp(0.0, 1.0)));
        props.label = Some(progress_readout_label(value));
    }
}

/// Spawns the `ReactiveProgress` sample: a clamped fraction drives the fill width while the
/// `+25%`, `-25%`, and `Reset` buttons mutate the resource.
pub(super) fn sample_reactiveprogress(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "ReactiveProgress",
        "ReactiveProgress clamps a computed fraction to 0..=1 and writes it as the fill node's percentage width.",
    );
    cx.commands.insert_resource(ProgressState { progress: 0.4 });
    register_reactive::<ProgressState>(cx.commands);
    let holder = panel(cx, page, 380.0, 240.0);
    let readout = UiText::new("Progress: pending")
        .size(20.0)
        .color(TEXT)
        .spawn_into(cx.commands, Some(holder));
    cx.commands.entity(readout).insert((
        ReactiveText::<ProgressState>::new(|state| {
            format!("Progress: {:.0}%", state.progress.clamp(0.0, 1.0) * 100.0)
        }),
        SemanticsProperties::progress_indicator(progress_readout_label(0.4), 0.4, 0.0, 1.0),
    ));
    let track = Container::new()
        .fluid_w(340.0)
        .h_px(20.0)
        .rounded(10.0)
        .bg(PANEL_LIGHT)
        .spawn_into(cx.commands, Some(holder));
    let fill = Container::new()
        .w_full()
        .h_full()
        .rounded(10.0)
        .bg(ACCENT3)
        .spawn_into(cx.commands, Some(track));
    cx.commands
        .entity(fill)
        .insert(ReactiveProgress::<ProgressState>::new(|state| {
            state.progress
        }));
    let log = caption(
        cx,
        holder,
        "Step the resource by ±25%; progress clamps at 0% and 100%.",
    );
    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let plus = button(cx, controls, "+25%");
    let minus = button(cx, controls, "-25%");
    let reset = button(cx, controls, "Reset");

    cx.commands.entity(plus).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<ProgressState>,
              mut texts: Query<&mut Text>,
              mut semantics: Query<&mut SemanticsProperties>| {
            state.progress = (state.progress + 0.25).clamp(0.0, 1.0);
            publish_progress_semantics(&mut semantics, readout, state.progress);
            let percent = state.progress * 100.0;
            set_text(&mut texts, log, format!("+25% -> {percent:.0}%"));
        },
    );
    cx.commands.entity(minus).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<ProgressState>,
              mut texts: Query<&mut Text>,
              mut semantics: Query<&mut SemanticsProperties>| {
            state.progress = (state.progress - 0.25).clamp(0.0, 1.0);
            publish_progress_semantics(&mut semantics, readout, state.progress);
            let percent = state.progress * 100.0;
            set_text(&mut texts, log, format!("-25% -> {percent:.0}%"));
        },
    );
    cx.commands.entity(reset).observe(
        move |_: On<GestureActivated>,
              mut state: ResMut<ProgressState>,
              mut texts: Query<&mut Text>,
              mut semantics: Query<&mut SemanticsProperties>| {
            state.progress = 0.0;
            publish_progress_semantics(&mut semantics, readout, state.progress);
            set_text(&mut texts, log, "Reset -> 0%");
        },
    );
}

/// Sample-local keyed list state: the entries plus the next id to hand out.
#[derive(Resource)]
struct KeyedState {
    items: Vec<KeyedEntry>,
    next_id: u32,
}

/// One keyed row: a stable id, a display label, and a done flag.
#[derive(Clone)]
struct KeyedEntry {
    id: u32,
    label: String,
    done: bool,
}

/// Renders an entry as `#id · label [done|open]` for the row text.
fn keyed_label(entry: &KeyedEntry) -> String {
    let mark = if entry.done { "[done]" } else { "[open]" };
    format!("#{} · {} {mark}", entry.id, entry.label)
}

/// Renders the current key order and row count for the summary caption.
fn keyed_summary(state: &KeyedState) -> String {
    let order = state
        .items
        .iter()
        .map(|entry| entry.id.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    format!("Keys in order: [{order}] · {} row(s).", state.items.len())
}

/// Spawns the `KeyedList` sample: add, remove, reverse, and toggle rows by stable key so
/// surviving rows update in place.
pub(super) fn sample_keyedlist(cx: &mut SampleContext<'_, '_, '_>) {
    let page = crate::ui::foundation_page(
        cx,
        "KeyedList",
        "Rows are reconciled by stable key: add, remove, reorder, and refresh surviving rows in place.",
    );
    cx.commands.insert_resource(KeyedState {
        items: vec![
            KeyedEntry {
                id: 1,
                label: "Alpha".to_owned(),
                done: false,
            },
            KeyedEntry {
                id: 2,
                label: "Beta".to_owned(),
                done: true,
            },
        ],
        next_id: 3,
    });
    register_keyed_list::<u32, KeyedState>(cx.commands);
    let holder = panel(cx, page, 420.0, 320.0);
    let summary = caption(cx, holder, "Keys in order: [1, 2] · 2 row(s).");
    let list = Column::new()
        .fluid_w(380.0)
        .spacing(6.0)
        .main_axis_size(MainAxisSize::Min)
        .spawn_into(cx.commands, Some(holder));
    cx.commands.entity(list).insert(
        KeyedList::<u32, KeyedState>::new(
            |state| state.items.iter().map(|entry| entry.id).collect(),
            |key, state, commands, parent| {
                let entry = state.items.iter().find(|entry| entry.id == *key);
                let text = entry.map_or_else(|| format!("#{key}"), keyed_label);
                Container::new()
                    .w_full()
                    .padding_xy(10.0, 8.0)
                    .rounded(8.0)
                    .bg(PANEL_LIGHT)
                    .child(UiText::new(text).size(13.0).color(TEXT))
                    .spawn_into(commands, Some(parent))
            },
        )
        .with_update_item(|key, state, commands, entity| {
            commands.entity(entity).despawn_children();
            let text = state
                .items
                .iter()
                .find(|entry| entry.id == *key)
                .map_or_else(|| format!("#{key}"), keyed_label);
            UiText::new(text)
                .size(13.0)
                .color(TEXT)
                .spawn_into(commands, Some(entity));
        }),
    );
    let controls = Row::new()
        .spacing(8.0)
        .wrap_row()
        .spawn_into(cx.commands, Some(holder));
    let add = button(cx, controls, "Add");
    let remove = button(cx, controls, "Remove last");
    let reverse = button(cx, controls, "Reverse");
    let toggle = button(cx, controls, "Toggle first");

    let actions: [(Entity, fn(&mut KeyedState)); 4] = [
        (add, |state| {
            let id = state.next_id;
            state.next_id += 1;
            state.items.push(KeyedEntry {
                id,
                label: format!("Item {id}"),
                done: false,
            });
        }),
        (remove, |state| {
            state.items.pop();
        }),
        (reverse, |state| {
            state.items.reverse();
        }),
        (toggle, |state| {
            if let Some(first) = state.items.first_mut() {
                first.done = !first.done;
            }
        }),
    ];
    for (entity, action) in actions {
        cx.commands.entity(entity).observe(
            move |_: On<GestureActivated>,
                  mut state: ResMut<KeyedState>,
                  mut texts: Query<&mut Text>| {
                action(&mut state);
                set_text(&mut texts, summary, keyed_summary(&state));
            },
        );
    }
}

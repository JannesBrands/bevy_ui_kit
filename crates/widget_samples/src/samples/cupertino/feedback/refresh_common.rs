//! Shared pull-to-refresh wiring for the two Cupertino refresh samples.

use bevy::picking::events::PointerDragEnd;
use bevy::prelude::*;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoColors, CupertinoRefreshControlState, CupertinoRefreshTriggered,
    CupertinoSliverRefreshControl, CupertinoThemeData,
};
use bevy_ui_foundation::{
    AnyUiElement, IntoUiElement, ParentElement, ScrollAxis, ScrollPhysics, ScrollView, UiText,
};

use crate::runtime::SampleContext;

use super::common::small_button;

#[derive(Component)]
pub(super) struct RefreshPhaseLabel;

#[derive(Component)]
pub(super) struct RefreshTriggerLog {
    pub triggers: u32,
}

#[derive(Component)]
struct RefreshAutoComplete(f32);

#[derive(Component)]
struct RefreshCompleteButton;

#[derive(Resource)]
struct RefreshDemoSystemsRegistered;

#[derive(Clone, Copy)]
pub(super) struct RefreshSpec {
    pub trigger: f32,
    pub extent: f32,
    pub radius: f32,
}

pub(super) fn register_refresh_systems(cx: &mut SampleContext<'_, '_, '_>) {
    let _ = cx.commands.add_observer(on_refresh_triggered);
    cx.commands.queue(|world: &mut World| {
        if world.contains_resource::<RefreshDemoSystemsRegistered>() {
            return;
        }
        world.insert_resource(RefreshDemoSystemsRegistered);
        if let Some(mut schedules) = world.get_resource_mut::<Schedules>() {
            schedules.add_systems(Update, advance_refresh_demo_system);
        }
    });
}

pub(super) fn spawn_complete_button(cx: &mut SampleContext<'_, '_, '_>, parent: Entity) -> Entity {
    let button = small_button(cx, parent, "Complete Refresh");
    cx.commands
        .entity(button)
        .insert(RefreshCompleteButton)
        .observe(on_complete_refresh);
    button
}

pub(super) fn spawn_refresh_list(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
    spec: RefreshSpec,
    rows: usize,
) -> (Entity, Entity) {
    let row_theme = theme.clone();
    let list = ScrollView::new(ScrollAxis::Vertical)
        .physics(ScrollPhysics::Bouncing)
        .always_scrollable(true)
        .show_scrollbar(false)
        .child(AnyUiElement::from_fn(move |commands, parent| {
            let Some(parent) = parent else {
                return Entity::PLACEHOLDER;
            };
            let column = commands
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        ..default()
                    },
                    ChildOf(parent),
                ))
                .id();
            for index in 0..rows {
                let row = commands
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(34.0),
                            flex_shrink: 0.0,
                            align_items: AlignItems::Center,
                            padding: UiRect::horizontal(Val::Px(14.0)),
                            ..default()
                        },
                        ChildOf(column),
                    ))
                    .id();
                let _ = UiText::new(format!("Refresh row {:02}", index + 1))
                    .size(row_theme.scaled_font_size(13.0))
                    .color(row_theme.resolved_color(&CupertinoColors::LABEL))
                    .spawn_into(commands, Some(row));
            }
            column
        }))
        .spawn_into(commands, Some(parent));
    commands
        .entity(list)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Percent(100.0);
            node.height = Val::Px(204.0);
            node.flex_shrink = 0.0;
        });

    let control = CupertinoSliverRefreshControl::new()
        .trigger_distance(spec.trigger)
        .indicator_extent(spec.extent)
        .radius(spec.radius)
        .scroll_entity(list)
        .spawn(commands, list, theme);
    commands.entity(list).observe(
        move |_: On<PointerDragEnd>,
              mut states: Query<&mut CupertinoRefreshControlState>,
              mut commands: Commands| {
            if let Ok(mut state) = states.get_mut(control) {
                state.release();
                if state.mode.is_refreshing() {
                    commands.entity(control).insert(RefreshAutoComplete(1.6));
                }
            }
        },
    );
    (list, control)
}

fn on_refresh_triggered(
    _event: On<CupertinoRefreshTriggered>,
    mut logs: Query<(&mut RefreshTriggerLog, &mut Text)>,
) {
    for (mut log, mut text) in &mut logs {
        log.triggers = log.triggers.saturating_add(1);
        text.0 = format!(
            "Refresh log: {} trigger(s) · last CupertinoRefreshTriggered crossed the threshold (medium haptic requested)",
            log.triggers
        );
    }
}

fn on_complete_refresh(
    event: On<CupertinoActivated>,
    buttons: Query<&RefreshCompleteButton>,
    mut controls: Query<&mut CupertinoRefreshControlState>,
) {
    if buttons.get(event.entity).is_err() {
        return;
    }
    for mut state in &mut controls {
        if state.mode.is_refreshing() {
            state.complete();
        }
    }
}

fn advance_refresh_demo_system(
    time: Option<Res<Time>>,
    mut controls: Query<(
        Entity,
        &mut CupertinoRefreshControlState,
        Option<&mut RefreshAutoComplete>,
    )>,
    mut labels: Query<&mut Text, With<RefreshPhaseLabel>>,
    mut commands: Commands,
) {
    let dt = time.map_or(0.0, |time| time.delta_secs());
    for (entity, mut state, timer) in &mut controls {
        if let Some(mut timer) = timer {
            if state.mode.is_refreshing() {
                timer.0 -= dt;
                if timer.0 <= 0.0 {
                    state.complete();
                    commands.entity(entity).remove::<RefreshAutoComplete>();
                }
            } else if !state.mode.is_armed() {
                commands.entity(entity).remove::<RefreshAutoComplete>();
            }
        }
        let phase = format!(
            "Phase: {} · pulled {:.0}/{:.0} dp · {:.0}% · armed: {}",
            state.mode.name(),
            state.pulled_extent.max(0.0),
            state.trigger_distance,
            state.progress() * 100.0,
            state.armed
        );
        for mut text in &mut labels {
            text.0.clone_from(&phase);
        }
    }
}

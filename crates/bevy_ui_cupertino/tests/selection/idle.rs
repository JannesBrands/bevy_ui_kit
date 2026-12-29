//! Idle-cost regression (BRIEF "Idle cost"): settled switch,
//! checkbox and radio controls must not mark their state or any
//! painted component as changed on idle frames, or every consumer
//! re-runs layout/paint work for nothing.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::Last;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::prelude::{BackgroundColor, BorderColor, Text};
use bevy::ui::{Node, UiTransform};
use bevy_ui_cupertino::components::selection::{
    CupertinoCheckbox, CupertinoCheckboxState, CupertinoRadio, CupertinoRadioState,
    CupertinoSwitch, CupertinoSwitchState,
};
use bevy_ui_cupertino::foundations::theme::{CupertinoBgColor, CupertinoBorderColor};
use std::time::Duration;

use super::common::{selection_test_app, spawn_widget, tick};

/// Control roots whose subtrees the probe watches.
#[derive(Resource)]
struct IdleRoots(Vec<Entity>);

/// Names of components changed anywhere under the watched roots in
/// the frame just run.
#[derive(Resource, Default)]
struct IdleChanges(Vec<&'static str>);

fn under_roots(entity: Entity, roots: &[Entity], parents: &Query<&ChildOf>) -> bool {
    let mut current = entity;
    loop {
        if roots.contains(&current) {
            return true;
        }
        let Ok(parent) = parents.get(current) else {
            return false;
        };
        current = parent.0;
    }
}

#[allow(clippy::too_many_arguments)]
fn probe_idle_changes(
    switches: Query<Entity, Changed<CupertinoSwitchState>>,
    checkboxes: Query<Entity, Changed<CupertinoCheckboxState>>,
    radios: Query<Entity, Changed<CupertinoRadioState>>,
    nodes: Query<Entity, Changed<Node>>,
    backgrounds: Query<Entity, Changed<BackgroundColor>>,
    bg_bindings: Query<Entity, Changed<CupertinoBgColor>>,
    borders: Query<Entity, Changed<BorderColor>>,
    border_bindings: Query<Entity, Changed<CupertinoBorderColor>>,
    transforms: Query<Entity, Changed<UiTransform>>,
    texts: Query<Entity, Changed<Text>>,
    parents: Query<&ChildOf>,
    roots: Res<IdleRoots>,
    mut changes: ResMut<IdleChanges>,
) {
    // An entity counts only when it is a watched root or a
    // descendant of one.
    let any_under_roots = |entities: Vec<Entity>| {
        entities
            .iter()
            .any(|entity| under_roots(*entity, &roots.0, &parents))
    };
    let mut names: Vec<&'static str> = Vec::new();
    for (name, entities) in [
        ("CupertinoSwitchState", switches.iter().collect::<Vec<_>>()),
        (
            "CupertinoCheckboxState",
            checkboxes.iter().collect::<Vec<_>>(),
        ),
        ("CupertinoRadioState", radios.iter().collect::<Vec<_>>()),
        ("Node", nodes.iter().collect::<Vec<_>>()),
        ("BackgroundColor", backgrounds.iter().collect::<Vec<_>>()),
        ("CupertinoBgColor", bg_bindings.iter().collect::<Vec<_>>()),
        ("BorderColor", borders.iter().collect::<Vec<_>>()),
        (
            "CupertinoBorderColor",
            border_bindings.iter().collect::<Vec<_>>(),
        ),
        ("UiTransform", transforms.iter().collect::<Vec<_>>()),
        ("Text", texts.iter().collect::<Vec<_>>()),
    ] {
        if any_under_roots(entities) {
            names.push(name);
        }
    }
    changes.0 = names;
}

#[test]
fn settled_selection_controls_do_not_mark_changes_on_idle_frames() {
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::checked().spawn(commands, parent, theme)
    });
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoRadio::new(0)
            .selected(true)
            .spawn(commands, parent, theme)
    });
    app.world_mut()
        .insert_resource(IdleRoots(vec![switch, checkbox, radio]));
    app.world_mut().insert_resource(IdleChanges::default());
    app.add_systems(Last, probe_idle_changes);

    // Let spawn-time writes settle.
    for _ in 0..4 {
        app.update();
    }
    for frame in 0..5 {
        tick(&mut app, Duration::from_millis(10));
        let changes = app.world().resource::<IdleChanges>().0.clone();
        assert!(
            changes.is_empty(),
            "idle frame {frame} marked changes: {changes:?}"
        );
    }
}

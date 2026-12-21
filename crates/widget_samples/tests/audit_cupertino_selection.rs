//! Regression tests for the Cupertino selection sample audit (batch 29):
//! CUP-S01 checkbox, CUP-S02 radio, CUP-S05 segmented samples.
//!
//! Each test spawns the real sample scene headlessly (`MinimalPlugins` plus
//! the foundation/Cupertino plugins, frozen clock) and asserts on the
//! spawned ECS tree: group selection state, label colours, rows, and the
//! segmented readout mapping. No window, renderer, or asset server needed.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used, clippy::panic)]

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoRadioGroupState, CupertinoRadioState, CupertinoSegmentedChanged,
    CupertinoSegmentedControlState,
};
use bevy_ui_cupertino::{
    CupertinoColors, CupertinoDynamicColor, CupertinoTextColor, CupertinoThemeData,
};

use widget_samples::runtime::{SampleContext, SampleEnv};

/// Builds a headless app and spawns one sample route into it.
fn spawn_sample(route: &str) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.insert_resource(Assets::<Mesh>::default());
    app.insert_resource(Assets::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>::default());
    app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
    app.add_plugins(bevy_ui_cupertino::CupertinoFoundationsPlugin);
    app.add_plugins(bevy_ui_cupertino::CupertinoSelectionPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    // Prime every system once against the empty world.
    app.update();

    let theme = app.world().resource::<CupertinoThemeData>().clone();
    #[cfg(feature = "runtime-material")]
    let md3_theme = bevy_ui_material::Md3Theme::default();
    let env = SampleEnv::default();
    let mut commands = app.world_mut().commands();
    let root = commands.spawn(Node::default()).id();
    {
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            #[cfg(feature = "runtime-material")]
            md3_theme: &md3_theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &theme,
        };
        assert!(
            widget_samples::samples::spawn(route, &mut cx),
            "sample route {route} must spawn"
        );
    }
    app.world_mut().flush();
    // Let the group/paint sync systems settle against the spawned tree.
    app.update();
    app.update();
    app
}

/// Finds the (single) `Text` entity whose content equals `content`.
fn text_entity(app: &mut App, content: &str) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Text)>();
    let world = &*world;
    query
        .iter(world)
        .find_map(|(entity, text)| (text.0 == content).then_some(entity))
        .unwrap_or_else(|| panic!("text entity {content:?} not found"))
}

/// All `Text` contents in the world.
fn all_texts(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut query = world.query::<&Text>();
    let world = &*world;
    query.iter(world).map(|text| text.0.clone()).collect()
}

/// The `ChildOf` parent of `entity`.
fn parent_of(app: &App, entity: Entity) -> Entity {
    app.world().entity(entity).get::<ChildOf>().map_or_else(
        || panic!("entity {entity:?} has no parent"),
        |child_of| child_of.0,
    )
}

/// The `CupertinoTextColor` of a text entity.
fn text_color(app: &App, entity: Entity) -> CupertinoDynamicColor {
    app.world()
        .entity(entity)
        .get::<CupertinoTextColor>()
        .expect("label text colour")
        .0
}

/// B1 (High): the checkmark group's seeded selection must match a member
/// value. The sample seeds `Some(1)` while its members carry 10/20/30 and
/// marks value 20 ("Medium") `selected(true)`; the first group sync then
/// adopts value 1, deselects Medium, and paints no checkmark at all.
#[test]
fn b1_checkmark_group_medium_stays_selected() {
    let mut app = spawn_sample("cupertino-cupertinoradio-group");

    let medium = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &CupertinoRadioState)>();
        let world = &*world;
        query
            .iter(world)
            .find_map(|(entity, state)| {
                (state.value == 20 && state.use_checkmark_style).then_some(entity)
            })
            .expect("checkmark radio with value 20")
    };
    let medium_state = app
        .world()
        .entity(medium)
        .get::<CupertinoRadioState>()
        .expect("radio state");
    assert!(
        medium_state.selected,
        "Medium (value 20) is marked selected(true) in the sample and must stay selected after sync"
    );

    // Its checkmark glyph paints the tick.
    let glyph = {
        let children = app
            .world()
            .entity(medium)
            .get::<Children>()
            .expect("radio children");
        children
            .iter()
            .find(|child| {
                app.world()
                    .entity(*child)
                    .get::<CupertinoControlPart>()
                    .is_some_and(|part| *part == CupertinoControlPart::RadioGlyph)
            })
            .expect("radio glyph part")
    };
    assert_eq!(
        app.world()
            .entity(glyph)
            .get::<Text>()
            .expect("glyph text")
            .0,
        "\u{2713}",
        "selected checkmark radio must paint the checkmark glyph"
    );

    // And the owning group state agrees on value 20.
    let has_group_20 = {
        let world = app.world_mut();
        let mut groups = world.query::<&CupertinoRadioGroupState>();
        let world = &*world;
        groups
            .iter(world)
            .any(|group| group.selected_value == Some(20))
    };
    assert!(
        has_group_20,
        "a group owner must hold selected_value Some(20)"
    );
}

/// B3 (Low): the disabled "Freight" radio's sample label must be dimmed
/// (secondary label), not painted in full-strength `LABEL` like the
/// enabled options.
#[test]
fn b3_disabled_radio_label_is_dimmed() {
    let mut app = spawn_sample("cupertino-cupertinoradio-group");
    let freight = text_entity(&mut app, "Freight (disabled)");
    assert_eq!(
        text_color(&app, freight),
        CupertinoColors::SECONDARY_LABEL,
        "disabled radio label must use the secondary label colour"
    );
    let standard = text_entity(&mut app, "Standard");
    assert_eq!(text_color(&app, standard), CupertinoColors::LABEL);
}

/// B4 (Low, sample part): disabled checkbox labels must be dimmed to the
/// secondary label colour so they match the faded disabled boxes.
#[test]
fn b4_disabled_checkbox_labels_are_dimmed() {
    let mut app = spawn_sample("cupertino-cupertinocheckbox");
    for name in ["Disabled checked", "Disabled unchecked"] {
        let label = text_entity(&mut app, name);
        assert_eq!(
            text_color(&app, label),
            CupertinoColors::SECONDARY_LABEL,
            "{name} label must use the secondary label colour"
        );
    }
    let checked = text_entity(&mut app, "Checked");
    assert_eq!(
        text_color(&app, checked),
        CupertinoColors::LABEL,
        "enabled checkbox label stays in the primary label colour"
    );
}

/// B5 (Low): the six state checkboxes must not strand the sixth item in a
/// 5+1 wrap. The sample arranges them as two balanced rows of three.
#[test]
fn b5_checkbox_states_form_two_balanced_rows() {
    let mut app = spawn_sample("cupertino-cupertinocheckbox");
    // text -> item node -> row node
    let row_of = |app: &mut App, name: &str| {
        let text = text_entity(app, name);
        parent_of(app, parent_of(app, text))
    };
    let first_row = row_of(&mut app, "Checked");
    assert_eq!(row_of(&mut app, "Unchecked"), first_row);
    assert_eq!(row_of(&mut app, "Tri-state"), first_row);
    let second_row = row_of(&mut app, "Indeterminate");
    assert_ne!(
        second_row, first_row,
        "the second three states must sit in their own row, not wrap as 5+1"
    );
    assert_eq!(row_of(&mut app, "Disabled checked"), second_row);
    assert_eq!(row_of(&mut app, "Disabled unchecked"), second_row);
}

/// B6 (Low): the purple variants use the maximum radius (7 dp on a 14 dp
/// box), which renders as circles. Because radius is part of what the
/// card demonstrates, the labels must name the round shape explicitly.
#[test]
fn b6_purple_checkbox_labels_name_the_round_shape() {
    let mut app = spawn_sample("cupertino-cupertinocheckbox");
    let texts = all_texts(&mut app);
    for prefix in ["Purple fill", "Purple outline"] {
        let label = texts
            .iter()
            .find(|text| text.starts_with(prefix))
            .unwrap_or_else(|| panic!("label starting {prefix:?} not found in {texts:?}"));
        assert!(
            label.contains("round"),
            "{label:?} must disclose the round (max-radius) shape"
        );
    }
}

/// B9 (Low): the segmented readout helper must map the emitted segment
/// *value* through the control's value list, not use the value as a
/// label index. With values [10, 20, 30] the readout for value 20 must
/// show the second label; the index shortcut shows the fallback.
#[test]
fn b9_segmented_readout_maps_value_through_segment_list() {
    let mut app = spawn_sample("cupertino-cupertinosegmentedcontrol");
    let readout = text_entity(&mut app, "One/Two/Three: One (value 0)");

    // Every classic control whose values are [0, 1, 2]: swap in sparse
    // application values, then report value 20 through the event.
    let mut roots = Vec::new();
    {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &mut CupertinoSegmentedControlState)>();
        for (entity, mut state) in query.iter_mut(world) {
            if state.values == [0, 1, 2] {
                state.values = vec![10, 20, 30];
                roots.push(entity);
            }
        }
    }
    assert!(!roots.is_empty(), "expected [0,1,2] segmented controls");
    for root in roots {
        app.world_mut().trigger(CupertinoSegmentedChanged {
            entity: root,
            value: 20,
        });
    }
    app.update();

    let text = app
        .world()
        .entity(readout)
        .get::<Text>()
        .expect("readout text")
        .0
        .clone();
    assert_eq!(
        text, "One/Two/Three: Two (value 20)",
        "readout must resolve value 20 to the second segment label"
    );
}

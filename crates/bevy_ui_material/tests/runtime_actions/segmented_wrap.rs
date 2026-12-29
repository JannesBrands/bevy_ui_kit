//! Segmented wrapped-label shift (extracted from
//! `segmented_and_groups.rs` for the per-file size limit).

use super::super::click_pointer;
use super::SegmentedRig;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::{Node, Val};

use bevy_ui_material::components::actions::{
    Md3SegmentItem, Md3SegmentedButton, Md3SegmentedButtonState, SegmentedButton,
};

/// Flutter lays segments out at a uniform child width clamped to the
/// parent (`segmented_button.dart:950-971`): once the selected "Week"
/// segment's label wraps onto two lines at the clamped width, the
/// 56 dp child height centres every segment's contents ~4 dp lower
/// inside the 48 dp group box, and the icon-row label aligns start
/// while label-only segments centre.
#[test]
fn segmented_wrapped_label_shifts_contents_and_aligns_start() {
    use bevy::text::{Justify, TextLayout};
    use bevy::ui::ComputedNode;

    let SegmentedRig {
        mut app,
        parent,
        theme,
    } = SegmentedRig::spawn();
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .segment("Month")
            .selected([0])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let items = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("segmented button")
        .items
        .clone();
    let surface_of = |app: &App, item: Entity| {
        app.world()
            .get::<Md3SegmentItem>(item)
            .expect("segment item")
            .surface
    };
    let padding_of = |app: &App, item: Entity| {
        let surface = surface_of(app, item);
        app.world()
            .get::<Node>(surface)
            .expect("segment surface")
            .padding
    };
    // Resting (Day selected, nothing wraps): centred contents.
    assert_eq!(padding_of(&app, items[1]).top, Val::Px(4.0));
    assert_eq!(padding_of(&app, items[1]).bottom, Val::Px(4.0));

    click_pointer(&mut app, items[1]);
    app.update();

    // Seed the laid-out (parent-clamped) surface widths the headless
    // rig has no layout for: 82 dp segments, where "Week" wraps.
    for item in &items {
        let surface = surface_of(&app, *item);
        app.world_mut().entity_mut(surface).insert(ComputedNode {
            size: bevy::prelude::Vec2::new(82.0, 38.0),
            ..ComputedNode::default()
        });
    }
    app.update();

    // Week selected: its label wraps at the clamped width, so the
    // surface padding moves 4 dp from bottom to top on every segment.
    for item in &items {
        let padding = padding_of(&app, *item);
        assert_eq!(padding.top, Val::Px(8.0), "shifted top padding");
        assert_eq!(padding.bottom, Val::Px(0.0), "shifted bottom padding");
    }
    let label_of = |app: &App, item: Entity| {
        app.world()
            .get::<Md3SegmentItem>(item)
            .expect("segment item")
            .label_entity
            .expect("label entity")
    };
    let week_justify = app
        .world()
        .get::<TextLayout>(label_of(&app, items[1]))
        .expect("week label layout")
        .justify;
    assert_eq!(week_justify, Justify::Left, "icon-row label aligns start");
    let day_justify = app
        .world()
        .get::<TextLayout>(label_of(&app, items[0]))
        .expect("day label layout")
        .justify;
    assert_eq!(day_justify, Justify::Center, "label-only segment centres");

    // Deselecting back to Day unwraps and restores the centred rows.
    click_pointer(&mut app, items[0]);
    app.update();
    assert_eq!(padding_of(&app, items[1]).top, Val::Px(4.0));
    assert_eq!(padding_of(&app, items[1]).bottom, Val::Px(4.0));
}

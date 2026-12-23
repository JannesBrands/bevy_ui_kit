//! Regression tests for issue #203: views, display feature sub-screens, and
//! flows must not mark components as changed if nothing changes.

#[allow(dead_code, clippy::redundant_pub_crate)]
#[path = "common/mod.rs"]
mod common;
use common::{children_of, spawn_root, test_app};

use bevy::app::{App, Last};
use bevy::camera::visibility::Visibility;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::math::Vec2;
use bevy::window::{PrimaryWindow, Window};
use bevy_ui_foundation::layout::{
    DisplayFeatureSubScreen, Flow, FlowChildPaint, FlowDelegate, SizedBox, View,
};
use bevy_ui_foundation::{MediaQueryDataComponent, ParentElement};

/// Entities the last frame marked as changed.
#[derive(Resource, Default)]
struct Marked(Vec<Entity>);

/// Records every changed `T` of one frame.
fn record<T: Component>(changed: Query<Entity, Changed<T>>, mut marked: ResMut<Marked>) {
    marked.0 = changed.iter().collect();
}

/// Lets the app settle and returns the entities whose `T` an idle frame marks.
fn marked_when_idle<T: Component>(app: &mut App) -> Vec<Entity> {
    app.init_resource::<Marked>().add_systems(Last, record::<T>);
    for _ in 0..6 {
        app.update();
    }
    app.world().resource::<Marked>().0.clone()
}

#[test]
fn idle_views_do_not_mark_their_media_query() {
    let mut app = test_app();
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let view = spawn_root(&mut app, View::new(window).child(SizedBox::new()));
    let sub_screen = spawn_root(&mut app, DisplayFeatureSubScreen::new());
    let marked = marked_when_idle::<MediaQueryDataComponent>(&mut app);
    for root in [view, sub_screen] {
        assert!(
            app.world().get::<MediaQueryDataComponent>(root).is_some(),
            "the media query is published"
        );
    }
    assert_eq!(marked, []);
}

#[test]
fn idle_flows_do_not_mark_the_visibility_of_skipped_children() {
    let mut app = test_app();
    let delegate = FlowDelegate::new(|context| {
        context.paint_child(0, FlowChildPaint::new(Vec2::ZERO));
    });
    let flow = spawn_root(
        &mut app,
        Flow::new(delegate)
            .child(SizedBox::new())
            .child(SizedBox::new()),
    );
    let marked = marked_when_idle::<Visibility>(&mut app);
    let skipped = children_of(&app, flow)[1];
    assert_eq!(
        app.world().get::<Visibility>(skipped),
        Some(&Visibility::Hidden)
    );
    assert_eq!(marked, []);
}

//! #390 carousel drag-start behaviour tests, split from `carousel`
//! for the per-file loc limit.

use super::carousel::carousel_surface;
use super::common::{children_of, hit_data, spawn_ui_frame, test_app_with_step};
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Vec2;
use bevy_ui_material::components::containment::{Md3Carousel, Md3CarouselLayout, Md3CarouselState};
use std::time::Duration;

#[test]
fn carousel_drag_on_item_discards_pending_at_acceptance() {
    // #390: a drag starting on a tappable item surface competes with
    // the item's tap paging, so ten 8 px touch steps apply only the
    // post-acceptance increments (56 px), like Flutter's contested
    // scroll drags.
    let mut app = test_app_with_step(Duration::from_millis(10));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .snap(true)
            .spawn(parent, theme)
    });
    let slot = children_of(&app, carousel)
        .into_iter()
        .next()
        .expect("carousel item");
    let surface = carousel_surface(&app, slot);
    let pointer = bevy::picking::events::Pointer::new(
        bevy::picking::pointer::PointerId::Touch(3),
        bevy::picking::pointer::Location {
            target: bevy::camera::NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(200.0, 100.0),
        },
    );
    app.world_mut().trigger(PointerDragStart {
        entity: surface,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    let mut travelled = 0.0;
    for _ in 0..10 {
        travelled -= 8.0;
        app.world_mut().trigger(PointerDrag {
            entity: surface,
            pointer: pointer.clone(),
            button: PointerButton::Primary,
            distance: Vec2::new(travelled, 0.0),
            delta: Vec2::new(-8.0, 0.0),
        });
        app.update();
    }
    assert_eq!(
        app.world()
            .get::<Md3CarouselState>(carousel)
            .expect("carousel state")
            .scroll_offset,
        56.0,
        "contested carousel drag discards pending travel at acceptance (#390)"
    );
    app.world_mut().trigger(PointerDragEnd {
        entity: surface,
        pointer,
        button: PointerButton::Primary,
        distance: Vec2::new(-80.0, 0.0),
    });
    app.update();
}

#[test]
fn carousel_drag_on_root_applies_full_travel() {
    // A drag starting on the carousel root itself (no item surface
    // on the path) is uncontested: ten 8 px touch steps apply the
    // full 80 px from the first sample.
    let mut app = test_app_with_step(Duration::from_millis(10));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .snap(true)
            .spawn(parent, theme)
    });
    let pointer = bevy::picking::events::Pointer::new(
        bevy::picking::pointer::PointerId::Touch(4),
        bevy::picking::pointer::Location {
            target: bevy::camera::NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(200.0, 100.0),
        },
    );
    app.world_mut().trigger(PointerDragStart {
        entity: carousel,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    let mut travelled = 0.0;
    for _ in 0..10 {
        travelled -= 8.0;
        app.world_mut().trigger(PointerDrag {
            entity: carousel,
            pointer: pointer.clone(),
            button: PointerButton::Primary,
            distance: Vec2::new(travelled, 0.0),
            delta: Vec2::new(-8.0, 0.0),
        });
        app.update();
    }
    assert_eq!(
        app.world()
            .get::<Md3CarouselState>(carousel)
            .expect("carousel state")
            .scroll_offset,
        80.0,
        "uncontested carousel drag applies the full travel (#390)"
    );
    app.world_mut().trigger(PointerDragEnd {
        entity: carousel,
        pointer,
        button: PointerButton::Primary,
        distance: Vec2::new(-80.0, 0.0),
    });
    app.update();
}

#[test]
fn carousel_drag_in_item_gap_applies_full_travel() {
    // Flutter measurement (#390 follow-up): a press in the gap
    // between two CarouselView items hits no `InkWell` (each item's
    // `Material` is inset by 4 dp padding), so the drag is
    // uncontested and a single 80 dp move applies 80. The kit
    // carousel spells the same geometry the same way: slot wrappers
    // are `Pickable::IGNORE` and each surface `Button` carries the
    // padding ring as margin, so a press in the gap never lands on
    // a surface — it reaches the carousel root observers along the
    // slot→root path, which bears no competitor. This triggers on
    // the slot wrapper (the gap's geometry) rather than the root
    // entity to cover that path.
    let mut app = test_app_with_step(Duration::from_millis(10));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .snap(true)
            .spawn(parent, theme)
    });
    let slot = children_of(&app, carousel)
        .into_iter()
        .next()
        .expect("carousel item slot");
    assert!(
        app.world()
            .get::<bevy::picking::Pickable>(slot)
            .is_some_and(|pickable| *pickable == bevy::picking::Pickable::IGNORE),
        "slot wrappers never pick: the padding ring belongs to no surface"
    );
    let pointer = bevy::picking::events::Pointer::new(
        bevy::picking::pointer::PointerId::Touch(5),
        bevy::picking::pointer::Location {
            target: bevy::camera::NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(200.0, 100.0),
        },
    );
    app.world_mut().trigger(PointerDragStart {
        entity: slot,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    let mut travelled = 0.0;
    for _ in 0..10 {
        travelled -= 8.0;
        app.world_mut().trigger(PointerDrag {
            entity: slot,
            pointer: pointer.clone(),
            button: PointerButton::Primary,
            distance: Vec2::new(travelled, 0.0),
            delta: Vec2::new(-8.0, 0.0),
        });
        app.update();
    }
    assert_eq!(
        app.world()
            .get::<Md3CarouselState>(carousel)
            .expect("carousel state")
            .scroll_offset,
        80.0,
        "a drag starting in the gap between items is uncontested (#390)"
    );
    app.world_mut().trigger(PointerDragEnd {
        entity: slot,
        pointer,
        button: PointerButton::Primary,
        distance: Vec2::new(-80.0, 0.0),
    });
    app.update();
}

#[test]
fn carousel_contested_release_without_snap_settles_at_applied_travel() {
    // #396 follow-up: with snapping off (Flutter's `itemSnapping`
    // default), a contested drag settles where it was applied (56),
    // not at the raw press-relative distance (80) the release event
    // carries. The release recomputation must subtract the
    // acceptance distance like the drag itself.
    let mut app = test_app_with_step(Duration::from_millis(10));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .snap(false)
            .spawn(parent, theme)
    });
    let slot = children_of(&app, carousel)
        .into_iter()
        .next()
        .expect("carousel item");
    let surface = carousel_surface(&app, slot);
    let pointer = bevy::picking::events::Pointer::new(
        bevy::picking::pointer::PointerId::Touch(6),
        bevy::picking::pointer::Location {
            target: bevy::camera::NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(200.0, 100.0),
        },
    );
    app.world_mut().trigger(PointerDragStart {
        entity: surface,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    let mut travelled = 0.0;
    for _ in 0..10 {
        travelled -= 8.0;
        app.world_mut().trigger(PointerDrag {
            entity: surface,
            pointer: pointer.clone(),
            button: PointerButton::Primary,
            distance: Vec2::new(travelled, 0.0),
            delta: Vec2::new(-8.0, 0.0),
        });
        app.update();
    }
    app.world_mut().trigger(PointerDragEnd {
        entity: surface,
        pointer,
        button: PointerButton::Primary,
        distance: Vec2::new(-80.0, 0.0),
    });
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3CarouselState>(carousel)
            .expect("carousel state")
            .scroll_offset,
        56.0,
        "release settles at the contested-applied travel, not the raw distance"
    );
}

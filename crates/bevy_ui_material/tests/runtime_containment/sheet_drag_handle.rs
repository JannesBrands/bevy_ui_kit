use super::common::{
    children_of, hit_data, pointer, scrim_for, sheet_state, spawn_ui_frame, test_app_with_step,
};
use super::{advance_until_hidden, dismiss_log, display_of, observe_dismissed};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{Node, Vec2};
use bevy::ui::{Display, Val};
use bevy_ui_material::components::containment::{
    BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP, BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP, Md3BottomSheet,
    Md3SheetDetent, Md3SheetDragHandle, Md3SheetSizing, SHEET_DETENT_DISTANCE_DP,
    SHEET_DISMISS_DISTANCE_DP, dismiss_sheet,
};
use bevy_ui_material::core::events::DismissReason;
use std::time::Duration;

/// Drives a complete sheet swipe on `target`.
fn swipe_sheet(app: &mut App, target: Entity, total: Vec2) {
    app.world_mut().trigger(PointerDragStart {
        entity: target,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: target,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: total,
        delta: total,
    });
    app.update();
    app.world_mut().trigger(PointerDragEnd {
        entity: target,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: total,
    });
    app.update();
}

#[test]
fn sheet_drag_handle_is_decorative_and_drags_drive_the_state() {
    // WP-6 (N-30): the pill stays a `Pickable::IGNORE` decoration inside a
    // 48 dp button wrapper; drags on the pill bubble to the surface
    // observer. The handle is opt-in now (Flutter default off).
    //
    // A 100 ms manual step keeps the derived velocity below the dismissal
    // threshold; explicit fraction sizing keeps the 50 % sheet extent this
    // test exercises independent of the content-sized Flutter default.
    let mut app = test_app_with_step(Duration::from_millis(100));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .sizing(Md3SheetSizing::Fraction(0.5))
            .drag_handle(true)
            .title("Handle")
            .spawn(parent, theme)
    });
    let wrapper = children_of(&app, sheet)[0];
    assert_eq!(
        app.world()
            .get::<Node>(wrapper)
            .expect("wrapper node")
            .height,
        Val::Px(48.0),
        "handle wrapper is the 48 dp minimum touch target"
    );
    let handle = children_of(&app, wrapper)[0];
    assert!(app.world().get::<Md3SheetDragHandle>(handle).is_some());
    let handle_node = app.world().get::<Node>(handle).expect("handle node");
    assert_eq!(
        handle_node.width,
        Val::Px(BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP)
    );
    assert_eq!(
        handle_node.height,
        Val::Px(BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP)
    );
    assert_eq!(
        app.world().get::<Pickable>(handle),
        Some(&Pickable::IGNORE),
        "the handle itself is not a picking target"
    );

    // A 30 dp drag updates the live offset without dismissing.
    let dismissals = observe_dismissed(&mut app, sheet);
    app.world_mut().trigger(PointerDragStart {
        entity: handle,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: handle,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 30.0),
        delta: Vec2::new(0.0, 30.0),
    });
    app.update();
    assert_eq!(sheet_state(&app, sheet).drag_offset, 30.0);
    assert_eq!(
        app.world().get::<Node>(sheet).expect("sheet node").bottom,
        Val::Px(-30.0),
        "the surface follows the pointer while the drag is live"
    );
    app.world_mut().trigger(PointerDragEnd {
        entity: handle,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 30.0),
    });
    app.update();
    let state = sheet_state(&app, sheet);
    assert_eq!(state.drag_offset, 0.0);
    assert_eq!(state.detent, Md3SheetDetent::Collapsed);
    assert_eq!(display_of(&app, sheet), Display::Flex);
    assert_eq!(
        app.world().get::<Node>(sheet).expect("sheet node").bottom,
        Val::ZERO,
        "the docked edge is restored on release"
    );
    assert!(dismiss_log(&dismissals).is_empty());

    // Dragging inward does not expand a Flutter BottomSheet.
    app.world_mut().trigger(PointerDragStart {
        entity: handle,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: handle,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, -(SHEET_DETENT_DISTANCE_DP + 16.0)),
        delta: Vec2::new(0.0, -(SHEET_DETENT_DISTANCE_DP + 16.0)),
    });
    app.update();
    app.world_mut().trigger(PointerDragEnd {
        entity: handle,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, -(SHEET_DETENT_DISTANCE_DP + 16.0)),
    });
    app.update();
    assert_eq!(sheet_state(&app, sheet).detent, Md3SheetDetent::Collapsed);
    assert_eq!(display_of(&app, sheet), Display::Flex);

    // Dragging outward below the dismiss threshold settles back open
    // without dismissing.
    app.world_mut()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_secs(1),
        ));
    app.update();
    swipe_sheet(
        &mut app,
        sheet,
        Vec2::new(0.0, SHEET_DETENT_DISTANCE_DP + 16.0),
    );
    assert_eq!(sheet_state(&app, sheet).detent, Md3SheetDetent::Collapsed);
    assert!(dismiss_log(&dismissals).is_empty());

    // Past the dismiss threshold the surface hides and emits the event.
    swipe_sheet(
        &mut app,
        sheet,
        Vec2::new(0.0, SHEET_DISMISS_DISTANCE_DP + 10.0),
    );
    assert_eq!(sheet_state(&app, sheet).detent, Md3SheetDetent::Hidden);
    assert!(advance_until_hidden(&mut app, sheet, 40));
    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::Swipe]);
}

#[test]
fn dismiss_sheet_closes_the_surface_and_scrim() {
    // `dismiss_sheet` is a full dismissal helper now: the sheet surface
    // observer moves the detent to `Hidden`, hides the node, and lets the scrim
    // run its exit fade.
    let mut app = test_app_with_step(Duration::from_millis(16));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Program")
            .spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, sheet);
    let dismissals = observe_dismissed(&mut app, sheet);
    {
        let mut commands = app.world_mut().commands();
        dismiss_sheet(&mut commands, sheet, DismissReason::Action);
    }
    app.update();

    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::Action]);
    let state = sheet_state(&app, sheet);
    assert_eq!(state.detent, Md3SheetDetent::Hidden);
    assert!(!state.is_open());
    assert!(
        advance_until_hidden(&mut app, sheet, 40),
        "the sheet fades out before it collapses to Display::None"
    );
    assert!(advance_until_hidden(&mut app, scrim, 40));
}

use super::common::{
    activate, children_of, hit_data, pointer, scrim_for, sheet_state, spawn_ui, spawn_ui_frame,
    test_app_with_step,
};
use super::{advance_until_hidden, dismiss_log, display_of, observe_dismissed, visibility_of};
use bevy::app::App;
use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::picking::events::{PointerClick, PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Vec2;
use bevy::ui::Display;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::ModalDialogBarrier;
use bevy_ui_material::components::containment::{
    Md3BottomSheet, Md3SheetDetent, Md3SheetDragHandle, Md3SheetMode, Md3SideSheet,
    Md3SwipeToDismiss, SHEET_DISMISS_DISTANCE_DP,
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
fn bottom_sheet_scrim_dismisses_modal_sheets_and_respects_dismissible() {
    // M3 modal bottom sheets are backed by a scrim; tapping it closes the
    // sheet. The crate mirrors the dialog path: `Activate` and direct
    // `PointerClick` both map to `DismissReason::OutsideClick`, and the sheet
    // moves to `Md3SheetDetent::Hidden` (`sheets_carousel.rs:877-960`).
    let mut app = test_app_with_step(Duration::from_millis(16));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Settings")
            .spawn(parent, theme)
    });
    let clicked = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Click")
            .spawn(parent, theme)
    });
    let locked = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .dismissible(false)
            .title("Disabled")
            .spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, sheet);
    let clicked_scrim = scrim_for(&mut app, clicked);
    let locked_scrim = scrim_for(&mut app, locked);
    let dismissals = observe_dismissed(&mut app, sheet);
    let clicked_dismissals = observe_dismissed(&mut app, clicked);
    let locked_dismissals = observe_dismissed(&mut app, locked);

    let state = sheet_state(&app, sheet);
    assert_eq!(state.mode, Md3SheetMode::Modal);
    assert_eq!(state.detent, Md3SheetDetent::Collapsed);
    assert!(state.is_open());
    assert_eq!(display_of(&app, sheet), Display::Flex);
    assert_eq!(visibility_of(&app, sheet), Visibility::Visible);
    assert!(app.world().get::<ModalDialogBarrier>(scrim).is_some());

    activate(&mut app, scrim);
    let state = sheet_state(&app, sheet);
    assert_eq!(state.detent, Md3SheetDetent::Hidden);
    assert!(!state.is_open());
    assert!(
        advance_until_hidden(&mut app, sheet, 40),
        "the sheet fades out before collapsing to Display::None"
    );
    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::OutsideClick]);
    assert!(advance_until_hidden(&mut app, scrim, 40));

    // Direct pointer click path on the scrim.
    app.world_mut().trigger(PointerClick {
        entity: clicked_scrim,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    app.update();
    assert_eq!(sheet_state(&app, clicked).detent, Md3SheetDetent::Hidden);
    assert_eq!(
        dismiss_log(&clicked_dismissals),
        vec![DismissReason::OutsideClick]
    );

    // Non-dismissible sheets stay open.
    activate(&mut app, locked_scrim);
    assert_eq!(sheet_state(&app, locked).detent, Md3SheetDetent::Collapsed);
    assert!(dismiss_log(&locked_dismissals).is_empty());

    // A sheet built with `detent(Hidden)` keeps the layout bridge from
    // re-showing it: WP-29-1/F-12 keeps `Node::display` runtime-owned, and the
    // `Visibility::Hidden` guard keeps the surface out of extraction and
    // picking, and the scrim (no `Md3LayoutSpec`) stays at `Display::None`.
    let hidden = spawn_ui(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .detent(Md3SheetDetent::Hidden)
            .title("Hidden")
            .spawn(parent, theme)
    });
    let hidden_scrim = scrim_for(&mut app, hidden);
    assert_eq!(sheet_state(&app, hidden).detent, Md3SheetDetent::Hidden);
    assert_eq!(display_of(&app, hidden), Display::None);
    assert_eq!(visibility_of(&app, hidden), Visibility::Hidden);
    assert_eq!(display_of(&app, hidden_scrim), Display::None);
    app.update();
    assert_eq!(
        visibility_of(&app, hidden),
        Visibility::Hidden,
        "a Hidden-detent sheet is not re-shown by the layout bridge"
    );
    assert_eq!(display_of(&app, hidden_scrim), Display::None);

    // The same guard protects a standard (non-modal) Hidden sheet, where there
    // is no scrim to hide the surface.
    let hidden_standard = spawn_ui(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .detent(Md3SheetDetent::Hidden)
            .title("Standard")
            .spawn(parent, theme)
    });
    assert_eq!(visibility_of(&app, hidden_standard), Visibility::Hidden);
    app.update();
    assert_eq!(
        visibility_of(&app, hidden_standard),
        Visibility::Hidden,
        "a non-modal Hidden sheet stays hidden"
    );
}

/// Regression (parity F4 containment): `on_md3_sheet_dismissed` assumed
/// the surface's parent is always a modal scrim. A standard sheet sits
/// directly in its host layout parent (the gallery stage), and under
/// Reduced Motion the dismissal collapsed that parent to `Display::None`,
/// removing the whole stage (and shifting every stage below it up).
#[test]
fn standard_sheet_dismissal_leaves_host_parent_display_alone() {
    let mut app = test_app_with_step(Duration::from_millis(16));
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Standard").spawn(parent, theme)
    });
    let host = app
        .world()
        .get::<ChildOf>(sheet)
        .expect("standard sheet has a host parent")
        .parent();
    assert_eq!(display_of(&app, host), Display::Flex);

    swipe_sheet(
        &mut app,
        sheet,
        Vec2::new(0.0, SHEET_DISMISS_DISTANCE_DP + 20.0),
    );
    assert_eq!(sheet_state(&app, sheet).detent, Md3SheetDetent::Hidden);
    assert_eq!(display_of(&app, sheet), Display::None);
    assert_eq!(
        display_of(&app, host),
        Display::Flex,
        "dismissing a standard sheet must not collapse its host layout parent"
    );
}

#[test]
fn side_sheet_scrim_dismisses_and_swipe_drags_dismiss_horizontally() {
    // M3 side sheets are dismissed by scrim tap or a horizontal drag toward the
    // docked edge. The builder now installs the same `Md3SwipeToDismiss`
    // configuration as bottom sheets and accepts an optional drag handle, but
    // the handle stays off by default so the static gallery rendering is
    // unchanged.
    let mut app = test_app_with_step(Duration::from_millis(16));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .modal()
            .title("Filter")
            .spawn(parent, theme)
    });
    let handle_sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .drag_handle(true)
            .title("With handle")
            .spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, sheet);
    let dismissals = observe_dismissed(&mut app, sheet);

    let state = sheet_state(&app, sheet);
    assert_eq!(state.detent, Md3SheetDetent::Expanded);
    let gesture = *app
        .world()
        .get::<Md3SwipeToDismiss>(sheet)
        .expect("side sheets expose swipe-to-dismiss");
    assert!(gesture.enabled);
    assert!(
        children_of(&app, sheet)
            .into_iter()
            .all(|child| app.world().get::<Md3SheetDragHandle>(child).is_none()),
        "the drag handle is opt-in to keep the static rendering unchanged"
    );
    // WP-6: the pill lives inside the wrapper button. A leading sheet
    // carries its handle strip at the interior (trailing) edge, so find
    // the wrapper by its pill instead of assuming it leads the row.
    let handle_wrapper = children_of(&app, handle_sheet)
        .into_iter()
        .find(|child| {
            children_of(&app, *child)
                .iter()
                .any(|grandchild| app.world().get::<Md3SheetDragHandle>(*grandchild).is_some())
        })
        .expect("handle wrapper");
    assert!(
        children_of(&app, handle_wrapper)
            .into_iter()
            .any(|child| app.world().get::<Md3SheetDragHandle>(child).is_some()),
        "drag_handle(true) adds the optional side handle"
    );

    // Dragging the leading side sheet leftwards is outward travel and
    // dismisses it once the distance threshold is crossed.
    let swipe = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .modal()
            .title("Swipe")
            .spawn(parent, theme)
    });
    let swipe_dismissals = observe_dismissed(&mut app, swipe);
    swipe_sheet(
        &mut app,
        swipe,
        Vec2::new(-(SHEET_DISMISS_DISTANCE_DP + 20.0), 0.0),
    );
    assert_eq!(sheet_state(&app, swipe).detent, Md3SheetDetent::Hidden);
    assert!(advance_until_hidden(&mut app, swipe, 40));
    assert_eq!(dismiss_log(&swipe_dismissals), vec![DismissReason::Swipe]);

    activate(&mut app, scrim);
    let state = sheet_state(&app, sheet);
    assert_eq!(state.detent, Md3SheetDetent::Hidden);
    assert!(advance_until_hidden(&mut app, sheet, 40));
    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::OutsideClick]);
}

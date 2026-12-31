use super::common::{scrim_for, sheet_state, spawn_ui_frame, test_app_with_step};
use super::{advance_until_hidden, display_of, visibility_of};
use bevy::camera::visibility::Visibility;
use bevy::prelude::Node;
use bevy::ui::{Display, Val};
use bevy_ui_foundation::UiOpacity;
use bevy_ui_material::components::containment::sheets_carousel::open_sheet;
use bevy_ui_material::components::containment::{
    Md3BottomSheet, Md3SheetDetent, Md3SheetSizing, Md3SheetState, Md3SideSheet, dismiss_sheet,
};
use bevy_ui_material::core::events::DismissReason;
use std::time::Duration;

#[test]
fn open_sheet_restores_the_open_detent_and_plays_the_entry_transition() {
    // The gallery's "Open …" fallback calls `open_sheet`, the inverse of
    // `dismiss_sheet`. It returns the detent to the builder's open resting
    // state (open bottom sheet, expanded side sheet), resets the live drag
    // translation, and restarts the entry slide from the hidden position
    // (Flutter `_controller.forward(from: 0)` in
    // `lib/sections/containment.dart`).
    let mut app = test_app_with_step(Duration::from_millis(16));

    let bottom = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Reopen")
            .spawn(parent, theme)
    });
    let scrim = scrim_for(&mut app, bottom);
    {
        let mut commands = app.world_mut().commands();
        dismiss_sheet(&mut commands, bottom, DismissReason::Action);
    }
    assert!(advance_until_hidden(&mut app, bottom, 40));
    assert!(advance_until_hidden(&mut app, scrim, 40));
    assert_eq!(display_of(&app, bottom), Display::None);
    assert_eq!(display_of(&app, scrim), Display::None);

    {
        let mut commands = app.world_mut().commands();
        open_sheet(&mut commands, bottom);
    }
    app.update();
    let state = sheet_state(&app, bottom);
    assert!(state.is_open());
    assert_eq!(state.detent, Md3SheetDetent::Collapsed);
    assert_eq!(state.drag_offset, 0.0);
    assert_eq!(display_of(&app, bottom), Display::Flex);
    assert_eq!(visibility_of(&app, bottom), Visibility::Visible);
    assert_eq!(display_of(&app, scrim), Display::Flex);
    assert_eq!(
        app.world().get::<Node>(bottom).expect("sheet node").height,
        Val::Auto,
        "the default content-sized sheet stays auto height after reopening"
    );

    // The entry transition restarts the slide from the hidden position;
    // the surface itself stays opaque throughout (Flutter never fades
    // the sheet, only its barrier).
    let opacity_after_open = app
        .world()
        .get::<UiOpacity>(bottom)
        .expect("sheet opacity")
        .0;
    app.update();
    app.update();
    let opacity_later = app
        .world()
        .get::<UiOpacity>(bottom)
        .expect("sheet opacity")
        .0;
    assert_eq!(
        (opacity_after_open, opacity_later),
        (1.0, 1.0),
        "the surface slides back in at full opacity: {opacity_after_open} -> {opacity_later}"
    );

    // Opening an already open sheet leaves it untouched.
    {
        let mut commands = app.world_mut().commands();
        open_sheet(&mut commands, bottom);
    }
    app.update();
    assert_eq!(sheet_state(&app, bottom).detent, Md3SheetDetent::Collapsed);

    // Side sheets return to their expanded resting state.
    let side = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .modal()
            .width(150.0)
            .title("Page")
            .spawn(parent, theme)
    });
    let side_scrim = scrim_for(&mut app, side);
    {
        let mut commands = app.world_mut().commands();
        dismiss_sheet(&mut commands, side, DismissReason::Escape);
    }
    assert!(advance_until_hidden(&mut app, side, 40));
    assert!(advance_until_hidden(&mut app, side_scrim, 40));
    {
        let mut commands = app.world_mut().commands();
        open_sheet(&mut commands, side);
    }
    app.update();
    let state = sheet_state(&app, side);
    assert!(state.is_open());
    assert_eq!(state.detent, Md3SheetDetent::Expanded);
    assert_eq!(display_of(&app, side), Display::Flex);
    assert_eq!(display_of(&app, side_scrim), Display::Flex);
}

#[test]
fn open_sheet_restores_the_detent_the_sheet_was_dismissed_from() {
    // Flutter's sheet/drawer animation controller is driven back to its
    // previous value when a closed sheet reopens; the crate remembers the
    // resting detent at dismissal instead of always resetting to the builder
    // default. A sheet dismissed from `Expanded` therefore reopens expanded.
    let mut app = test_app_with_step(Duration::from_millis(16));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .sizing(Md3SheetSizing::Fraction(0.5))
            .title("Bookmarked")
            .spawn(parent, theme)
    });
    // Simulate a sheet that was expanded (drag, host state) before closing.
    app.world_mut()
        .get_mut::<Md3SheetState>(sheet)
        .expect("sheet state")
        .detent = Md3SheetDetent::Expanded;
    {
        let mut commands = app.world_mut().commands();
        dismiss_sheet(&mut commands, sheet, DismissReason::Escape);
    }
    assert!(advance_until_hidden(&mut app, sheet, 40));
    {
        let mut commands = app.world_mut().commands();
        open_sheet(&mut commands, sheet);
    }
    app.update();
    let state = sheet_state(&app, sheet);
    assert_eq!(state.detent, Md3SheetDetent::Expanded);
    assert_eq!(
        app.world().get::<Node>(sheet).expect("sheet node").height,
        Val::Percent(100.0),
        "the restored detent drives the surface height"
    );
}

//! md-nav WP-6 acceptance tests: content sizing + 9/16 cap, detent
//! fraction snapping, unified fling rule, handle-button dismissal, and
//! constraint builders. Flutter refs inline (`bottom_sheet.dart`).

use super::common::{
    children_of, hit_data, pointer, sheet_state, spawn_ui_frame, test_app, test_app_with_step,
};
use super::{dismiss_log, observe_dismissed};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{Node, Vec2};
use bevy::ui::{Overflow, Val};
use bevy::ui_widgets::Activate;

use bevy_ui_material::components::containment::{
    Md3BottomSheet, Md3SheetDetent, Md3SheetSizing, Md3SwipeToDismiss,
};
use bevy_ui_material::core::events::DismissReason;
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use std::time::Duration;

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

fn node(app: &App, entity: Entity) -> Node {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .clone()
}

#[test]
fn wp6_content_sizing_spawns_auto_height_with_nine_sixteenth_cap() {
    // WP-6 (N-29): content-sized modal sheets are auto height capped at
    // 9/16 of the parent (`bottom_sheet.dart` modal route ratio).
    let mut app = test_app();
    let content = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(200.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .sizing(Md3SheetSizing::Content)
            .content(content)
            .spawn(parent, theme)
    });
    let sheet_node = node(&app, sheet);
    assert_eq!(
        sheet_node.height,
        Val::Auto,
        "content-driven height, not 50%"
    );
    assert_eq!(sheet_node.max_height, Val::Percent(56.25), "9/16 cap");
    assert!(
        children_of(&app, sheet).contains(&content),
        "content entity is mounted in the sheet"
    );

    // Scroll-controlled lifts the modal cap.
    let mut app = test_app();
    let content = app.world_mut().spawn(Node::default()).id();
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .sizing(Md3SheetSizing::Content)
            .scroll_controlled(true)
            .content(content)
            .spawn(parent, theme)
    });
    assert_eq!(node(&app, sheet).max_height, Val::Auto);
}

#[test]
fn bottom_sheet_defaults_to_content_sizing_with_modal_nine_sixteenth_cap() {
    let mut app = test_app();

    // Flutter's BottomSheet wraps its builder content; it is not a fixed
    // 50 % detent, and a persistent/standard sheet has no 9/16 route cap.
    let standard = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Standard").spawn(parent, theme)
    });
    let standard_node = node(&app, standard);
    assert_eq!(standard_node.height, Val::Auto);
    assert_eq!(standard_node.max_height, Val::Auto);

    // ModalBottomSheetRoute constrains its child to 9/16 of the parent
    // unless isScrollControlled is true.
    let modal = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Modal")
            .spawn(parent, theme)
    });
    let modal_node = node(&app, modal);
    assert_eq!(modal_node.height, Val::Auto);
    assert_eq!(modal_node.max_height, Val::Percent(56.25));

    let scroll_controlled = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .scroll_controlled(true)
            .title("Scroll controlled")
            .spawn(parent, theme)
    });
    let scroll_node = node(&app, scroll_controlled);
    assert_eq!(scroll_node.height, Val::Auto);
    assert_eq!(scroll_node.max_height, Val::Auto);

    // The explicit fraction sizing extension still respects the modal cap;
    // scroll_controlled lifts it, while a standard sheet is not capped.
    let modal_fraction = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .sizing(Md3SheetSizing::Fraction(1.0))
            .title("Modal fraction")
            .spawn(parent, theme)
    });
    let modal_fraction_node = node(&app, modal_fraction);
    assert_eq!(modal_fraction_node.height, Val::Percent(100.0));
    assert_eq!(modal_fraction_node.max_height, Val::Percent(56.25));

    let modal_fraction_scroll = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .sizing(Md3SheetSizing::Fraction(1.0))
            .scroll_controlled(true)
            .title("Modal fraction scroll")
            .spawn(parent, theme)
    });
    assert_eq!(node(&app, modal_fraction_scroll).max_height, Val::Auto);

    let standard_fraction = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .sizing(Md3SheetSizing::Fraction(1.0))
            .title("Standard fraction")
            .spawn(parent, theme)
    });
    assert_eq!(node(&app, standard_fraction).max_height, Val::Auto);
}

#[test]
fn bottom_sheet_drag_never_expands_upward() {
    let mut app = test_app_with_step(Duration::from_millis(100));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Drag").spawn(parent, theme)
    });

    // Flutter's BottomSheet clamps the animation value to 0..1: an upward
    // drag is ignored and releasing it settles back to the open state.
    swipe_sheet(&mut app, sheet, Vec2::new(0.0, -160.0));
    let state = sheet_state(&app, sheet);
    assert_eq!(
        state.detent,
        Md3SheetDetent::Collapsed,
        "upward drag must not expand a bottom sheet"
    );
    assert_eq!(state.drag_offset, 0.0);
    let sheet_node = node(&app, sheet);
    assert_eq!(sheet_node.height, Val::Auto);
    assert_eq!(sheet_node.bottom, Val::ZERO);
}

#[test]
fn bottom_sheet_dismiss_threshold_is_half_the_sheet_height() {
    // Flutter's `_kCloseProgressThreshold = 0.5`: an 80 dp sheet dismisses
    // after 40 dp of downward travel; there is no additional 48 dp floor.
    let gesture = Md3SwipeToDismiss::new();
    assert_eq!(gesture.min_distance_dp, 0.0);
    assert!(gesture.should_dismiss_for_height(40.0, 0.0, 80.0));
    assert!(!gesture.should_dismiss_for_height(39.0, 0.0, 80.0));
}

#[test]
fn wp6_detent_fractions_snap_on_drag_end() {
    // WP-6 (F-07): fractions [0.3, 0.6, 1.0]; an 80 dp outward drag from
    // Expanded (fallback extent 160 => current fraction 0.5) snaps to
    // the nearest point, 0.6, at low velocity.
    let mut app = test_app_with_step(Duration::from_secs(1));
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .detent(Md3SheetDetent::Expanded)
            .sizing(Md3SheetSizing::Fraction(1.0))
            .detent_fractions(&[0.3, 0.6, 1.0])
            .spawn(parent, theme)
    });
    swipe_sheet(&mut app, sheet, Vec2::new(0.0, 80.0));
    let state = sheet_state(&app, sheet);
    assert!(
        (state.fraction - 0.6).abs() < 0.01,
        "snapped to 0.6, got {}",
        state.fraction
    );
    match node(&app, sheet).height {
        Val::Percent(percent) => {
            assert!(
                (percent - 60.0).abs() < 0.01,
                "height at 60%, got {percent}"
            );
        }
        other => panic!("expected percent height, got {other:?}"),
    }
}

#[test]
fn wp6_unified_fling_rule_dismisses_from_collapsed() {
    // WP-6 (N-32): outward fling >= 700 dp/s dismisses from Collapsed;
    // below the 0.5-extent threshold without a fling the sheet stays.
    let mut state = bevy_ui_material::components::containment::Md3SheetState::new(
        bevy_ui_material::components::containment::Md3SheetKind::Bottom,
        bevy_ui_material::components::containment::Md3SheetMode::Standard,
    );
    state.set_sheet_height(400.0);
    let gesture = Md3SwipeToDismiss::new();
    assert_eq!(gesture.velocity_threshold_dp_s, 700.0);

    state.apply_drag(100.0); // < 0.5 * 400
    assert_eq!(state.settle_with_detents(&gesture, 0.0, 100.0), None);
    assert_eq!(state.detent, Md3SheetDetent::Collapsed);

    state.apply_drag(10.0);
    assert_eq!(
        state.settle_with_detents(&gesture, 800.0, 10.0),
        Some(DismissReason::Swipe),
        "800 dp/s outward fling dismisses"
    );
    assert_eq!(state.detent, Md3SheetDetent::Hidden);
}

#[test]
fn wp6_handle_tap_emits_dismissed() {
    let mut app = test_app();
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .drag_handle(true)
            .title("Handle tap")
            .spawn(parent, theme)
    });
    let wrapper = children_of(&app, sheet)[0];
    assert_eq!(node(&app, wrapper).height, Val::Px(48.0));
    let dismissals = observe_dismissed(&mut app, sheet);
    app.world_mut().trigger(Activate { entity: wrapper });
    app.update();
    assert_eq!(sheet_state(&app, sheet).detent, Md3SheetDetent::Hidden);
    assert_eq!(dismiss_log(&dismissals), vec![DismissReason::Action]);
}

#[test]
fn wp6_handle_defaults_off_and_constraints_apply() {
    let mut app = test_app();
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Plain").spawn(parent, theme)
    });
    // WP-6 (N-30): no handle by default (Flutter behaviour).
    assert!(
        children_of(&app, sheet)
            .iter()
            .all(|child| node(&app, *child).height != Val::Px(48.0)),
        "no 48 dp handle wrapper by default"
    );
    // Default width cap 640 (Flutter constraint).
    assert_eq!(node(&app, sheet).max_width, Val::Px(640.0));
    // Default tonal: no ThemeElevation attached.
    assert!(app.world().entity(sheet).get::<ThemeElevation>().is_none());

    let mut app = test_app();
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .max_width_dp(480.0)
            .clip(false)
            .elevation(ElevationLevel::Level2)
            .barrier_alpha(0.54)
            .enable_drag(false)
            .spawn(parent, theme)
    });
    let sheet_node = node(&app, sheet);
    assert_eq!(sheet_node.max_width, Val::Px(480.0));
    assert_eq!(sheet_node.overflow, Overflow::visible());
    assert_eq!(
        app.world()
            .entity(sheet)
            .get::<ThemeElevation>()
            .expect("explicit elevation")
            .level,
        ElevationLevel::Level2
    );
    let gesture = app
        .world()
        .entity(sheet)
        .get::<Md3SwipeToDismiss>()
        .expect("gesture");
    assert!(
        !gesture.enabled,
        "enable_drag(false) disables swipe dismissal"
    );
}

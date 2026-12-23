//! Wave 28 / WP-28-1 CUP-37 tests: sliding-tap dividers hide only when
//! adjacent to the pressed/slid target, Selection haptics fire only on a
//! slide-target change (never on direct press), and drag end re-hit-tests
//! the final pointer position instead of falling back to a remembered
//! press target.

#![allow(clippy::module_name_repetitions)]

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd, PointerPress, PointerRelease};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::{BackgroundColor, ComputedNode, UiGlobalTransform};

use bevy_ui_cupertino::components::containment::{
    ACTION_SHEET_BACKGROUND_COLOR, ACTION_SHEET_DIVIDER_COLOR, CupertinoActionSheet,
    CupertinoActionSheetAction, CupertinoActionSheetActionButton, CupertinoActionSheetActions,
    CupertinoAlertDialog, CupertinoDialogAction, CupertinoDialogActionActivated,
    CupertinoDialogActionButton, CupertinoDialogActionDivider, CupertinoDialogActions,
    CupertinoHairline, DIALOG_SURFACE_COLOR,
};
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{children_of, containment_test_app, find_descendant_with, hit_data};
use super::spawn_in_root;

fn pointer_at(position: bevy::math::Vec2) -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position,
        },
    )
}

fn press_entity(app: &mut App, entity: Entity, position: bevy::math::Vec2) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer_at(position),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
}

fn release_entity(app: &mut App, entity: Entity, position: bevy::math::Vec2) {
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer_at(position),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
}

fn drag_entity(app: &mut App, entity: Entity, position: bevy::math::Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: pointer_at(position),
        button: PointerButton::Primary,
        distance: position,
        delta: position,
    });
    app.update();
}

fn drag_end_entity(app: &mut App, entity: Entity, position: bevy::math::Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: pointer_at(position),
        button: PointerButton::Primary,
        distance: position,
    });
    app.update();
}

fn fake_action_layout(app: &mut App, actions: &[Entity], width: f32, height: f32, vertical: bool) {
    for (index, action) in actions.iter().enumerate() {
        let position = if vertical {
            bevy::math::Vec2::new(width * 0.5, height * (index as f32 + 0.5))
        } else {
            bevy::math::Vec2::new(width * (index as f32 + 0.5), height * 0.5)
        };
        app.world_mut().entity_mut(*action).insert((
            ComputedNode {
                size: bevy::math::Vec2::new(width, height),
                inverse_scale_factor: 1.0,
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_xy(position.x, position.y),
        ));
    }
}

fn theme(app: &App) -> CupertinoThemeData {
    app.world().resource::<CupertinoThemeData>().clone()
}

fn background(app: &App, entity: Entity) -> bevy::color::Color {
    app.world()
        .entity(entity)
        .get::<BackgroundColor>()
        .expect("background colour")
        .0
}

#[derive(bevy::ecs::resource::Resource, Default)]
struct ActivatedLog(Vec<Entity>);

fn record_activated(
    event: On<CupertinoDialogActionActivated>,
    mut log: Option<bevy::ecs::system::ResMut<ActivatedLog>>,
) {
    if let Some(log) = log.as_mut() {
        log.0.push(event.entity);
    }
}

#[derive(bevy::ecs::resource::Resource, Default)]
struct HapticLog(Vec<(Entity, CupertinoHapticKind)>);

fn record_haptic(
    event: On<CupertinoHapticRequested>,
    mut log: Option<bevy::ecs::system::ResMut<HapticLog>>,
) {
    if let Some(log) = log.as_mut() {
        log.0.push((event.entity, event.kind));
    }
}

fn spawn_four_action_dialog(app: &mut App) -> (Entity, Entity, Vec<Entity>, Vec<Entity>) {
    let surface = spawn_in_root(app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .action(CupertinoDialogAction::new("One"))
            .action(CupertinoDialogAction::new("Two"))
            .action(CupertinoDialogAction::new("Three"))
            .action(CupertinoDialogAction::new("Four"))
            .inline_preview(true)
            .spawn(commands, parent, theme)
    });
    let container = find_descendant_with::<CupertinoDialogActions>(app, surface)
        .expect("dialog actions container");
    let children = children_of(app, container);
    let actions: Vec<Entity> = children
        .iter()
        .copied()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<CupertinoDialogActionButton>()
                .is_some()
        })
        .collect();
    let dividers: Vec<Entity> = children
        .iter()
        .copied()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<CupertinoDialogActionDivider>()
                .is_some()
        })
        .collect();
    assert_eq!(actions.len(), 4);
    assert_eq!(dividers.len(), 3);
    (surface, container, actions, dividers)
}

#[test]
fn dialog_press_and_slide_hide_only_adjacent_dividers() {
    let mut app = containment_test_app();
    app.world_mut().init_resource::<ActivatedLog>();
    app.world_mut().add_observer(record_activated);
    let (_surface, container, actions, dividers) = spawn_four_action_dialog(&mut app);
    fake_action_layout(&mut app, &actions, 200.0, 40.0, true);
    let theme = theme(&app);

    // Direct press on action index 1 hides the dividers before and
    // after it (indices 0 and 1), not the non-adjacent divider 2.
    press_entity(&mut app, actions[1], bevy::math::Vec2::new(100.0, 60.0));
    assert_eq!(
        background(&app, dividers[0]),
        theme.resolved_color(&DIALOG_SURFACE_COLOR)
    );
    assert_eq!(
        background(&app, dividers[1]),
        theme.resolved_color(&DIALOG_SURFACE_COLOR)
    );
    assert_eq!(
        background(&app, dividers[2]),
        theme.resolved_color(&CupertinoColors::SEPARATOR),
        "the non-adjacent divider stays visible"
    );
    release_entity(&mut app, actions[1], bevy::math::Vec2::new(100.0, 60.0));
    for divider in &dividers {
        assert_eq!(
            background(&app, *divider),
            theme.resolved_color(&CupertinoColors::SEPARATOR)
        );
    }

    // Sliding onto action index 2 moves the divider hiding to its
    // neighbours (dividers 1 and 2) and restores divider 0.
    drag_entity(&mut app, container, bevy::math::Vec2::new(100.0, 100.0));
    assert_eq!(
        background(&app, dividers[0]),
        theme.resolved_color(&CupertinoColors::SEPARATOR)
    );
    assert_eq!(
        background(&app, dividers[1]),
        theme.resolved_color(&DIALOG_SURFACE_COLOR)
    );
    assert_eq!(
        background(&app, dividers[2]),
        theme.resolved_color(&DIALOG_SURFACE_COLOR)
    );

    // Ending over action index 1 activates it and restores every divider.
    drag_end_entity(&mut app, container, bevy::math::Vec2::new(100.0, 60.0));
    assert_eq!(
        app.world().resource::<ActivatedLog>().0.as_slice(),
        [actions[1]]
    );
    for divider in &dividers {
        assert_eq!(
            background(&app, *divider),
            theme.resolved_color(&CupertinoColors::SEPARATOR)
        );
    }
    for action in &actions {
        assert_eq!(background(&app, *action), bevy::color::Color::NONE);
    }
}

#[test]
fn sliding_tap_end_rehit_tests_and_has_no_remembered_fallback() {
    let mut app = containment_test_app();
    app.world_mut().init_resource::<ActivatedLog>();
    app.world_mut().add_observer(record_activated);
    let surface = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .action(CupertinoDialogAction::new("One"))
            .action(CupertinoDialogAction::new("Two"))
            .inline_preview(true)
            .spawn(commands, parent, theme)
    });
    let container = find_descendant_with::<CupertinoDialogActions>(&app, surface).expect("actions");
    let children = children_of(&app, container);
    let actions: Vec<Entity> = children
        .iter()
        .copied()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<CupertinoDialogActionButton>()
                .is_some()
        })
        .collect();
    let divider = children
        .iter()
        .copied()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<CupertinoDialogActionDivider>()
                .is_some()
        })
        .expect("divider");
    assert_eq!(actions.len(), 2);
    fake_action_layout(&mut app, &actions, 100.0, 20.0, false);
    let theme = theme(&app);

    drag_entity(&mut app, container, bevy::math::Vec2::new(160.0, 10.0));
    assert_eq!(
        background(&app, actions[1]),
        theme.resolved_color(
            &bevy_ui_cupertino::components::containment::DIALOG_ACTION_PRESSED_COLOR
        )
    );
    assert_eq!(
        background(&app, divider),
        theme.resolved_color(&DIALOG_SURFACE_COLOR)
    );

    // Releasing outside every action rect must not confirm the
    // remembered press target (Flutter re-hit-tests the end position).
    drag_end_entity(&mut app, container, bevy::math::Vec2::new(400.0, 10.0));
    assert_eq!(
        app.world().resource::<ActivatedLog>().0.len(),
        0,
        "no remembered-target activation on an outside drag end"
    );
    assert_eq!(background(&app, actions[1]), bevy::color::Color::NONE);
    assert_eq!(
        background(&app, divider),
        theme.resolved_color(&CupertinoColors::SEPARATOR)
    );
}

#[test]
fn slide_haptics_fire_only_on_target_change_not_on_press() {
    let mut app = containment_test_app();
    app.world_mut().init_resource::<HapticLog>();
    app.world_mut().add_observer(record_haptic);
    let surface = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .action(CupertinoDialogAction::new("One"))
            .action(CupertinoDialogAction::new("Two"))
            .inline_preview(true)
            .spawn(commands, parent, theme)
    });
    let container = find_descendant_with::<CupertinoDialogActions>(&app, surface).expect("actions");
    let actions: Vec<Entity> = children_of(&app, container)
        .into_iter()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<CupertinoDialogActionButton>()
                .is_some()
        })
        .collect();
    assert_eq!(actions.len(), 2);
    fake_action_layout(&mut app, &actions, 100.0, 20.0, false);
    let log = |app: &App| app.world().resource::<HapticLog>().0.clone();

    // A direct press never ticks Selection (Flutter's `didEnter` with
    // `fromPointerDown: true`).
    press_entity(&mut app, actions[0], bevy::math::Vec2::new(60.0, 10.0));
    assert_eq!(log(&app).len(), 0);
    release_entity(&mut app, actions[0], bevy::math::Vec2::new(60.0, 10.0));
    assert_eq!(log(&app).len(), 0);

    // Re-press + drag within the same action is still not a target change.
    press_entity(&mut app, actions[0], bevy::math::Vec2::new(60.0, 10.0));
    drag_entity(&mut app, container, bevy::math::Vec2::new(60.0, 10.0));
    assert_eq!(log(&app).len(), 0);

    // First slide onto the other action ticks Selection once.
    drag_entity(&mut app, container, bevy::math::Vec2::new(160.0, 10.0));
    assert_eq!(log(&app), [(actions[1], CupertinoHapticKind::Selection)]);
    // Repeating the same target does not tick again.
    drag_entity(&mut app, container, bevy::math::Vec2::new(160.0, 10.0));
    assert_eq!(log(&app).len(), 1);
    // Leaving every action is not an enter target -> no tick.
    drag_entity(&mut app, container, bevy::math::Vec2::new(400.0, 10.0));
    assert_eq!(log(&app).len(), 1);
    // Sliding back onto an action ticks again.
    drag_entity(&mut app, container, bevy::math::Vec2::new(60.0, 10.0));
    assert_eq!(log(&app).len(), 2);
    assert_eq!(log(&app)[1], (actions[0], CupertinoHapticKind::Selection));
}

#[test]
fn action_sheet_press_and_slide_hide_only_adjacent_action_dividers() {
    let mut app = containment_test_app();
    app.world_mut().init_resource::<ActivatedLog>();
    app.world_mut().add_observer(record_activated);
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoActionSheet::new()
            .title("Choose")
            .action(CupertinoActionSheetAction::new("One"))
            .action(CupertinoActionSheetAction::new("Two"))
            .action(CupertinoActionSheetAction::new("Three"))
            .inline_preview(true)
            .spawn(commands, parent, theme)
    });
    let column = find_descendant_with::<CupertinoActionSheetActions>(&app, root)
        .expect("action sheet actions column");
    let children = children_of(&app, column);
    let actions: Vec<Entity> = children
        .iter()
        .copied()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<CupertinoActionSheetActionButton>()
                .is_some()
        })
        .collect();
    let action_dividers: Vec<Entity> = children
        .iter()
        .copied()
        .filter(|entity| {
            app.world()
                .entity(*entity)
                .get::<CupertinoHairline>()
                .is_some()
        })
        .collect();
    assert_eq!(actions.len(), 3);
    assert_eq!(action_dividers.len(), 2);
    let content_divider = super::common::descendants_with::<CupertinoHairline>(&app, root)
        .into_iter()
        .find(|entity| !children.contains(entity))
        .expect("content/actions section divider");
    let theme = theme(&app);
    let normal_divider = theme.resolved_color(&ACTION_SHEET_DIVIDER_COLOR);
    let hidden_divider = theme.resolved_color(&ACTION_SHEET_BACKGROUND_COLOR);
    let content_before = background(&app, content_divider);

    press_entity(&mut app, actions[0], bevy::math::Vec2::new(10.0, 10.0));
    assert_eq!(background(&app, action_dividers[0]), hidden_divider);
    assert_eq!(
        background(&app, action_dividers[1]),
        normal_divider,
        "non-adjacent sheet divider stays visible"
    );
    assert_eq!(
        background(&app, content_divider),
        content_before,
        "the content-section divider never hides"
    );
    release_entity(&mut app, actions[0], bevy::math::Vec2::new(10.0, 10.0));
    assert_eq!(background(&app, action_dividers[0]), normal_divider);
    assert_eq!(background(&app, action_dividers[1]), normal_divider);

    press_entity(&mut app, actions[1], bevy::math::Vec2::new(10.0, 10.0));
    assert_eq!(background(&app, action_dividers[0]), hidden_divider);
    assert_eq!(background(&app, action_dividers[1]), hidden_divider);
    assert_eq!(background(&app, content_divider), content_before);
    release_entity(&mut app, actions[1], bevy::math::Vec2::new(10.0, 10.0));

    // Sliding onto the middle action (fake vertical layout) hides both
    // adjacent dividers and confirms on release.
    fake_action_layout(&mut app, &actions, 200.0, 60.0, true);
    drag_entity(&mut app, column, bevy::math::Vec2::new(100.0, 90.0));
    assert_eq!(
        background(&app, actions[1]),
        theme.resolved_color(
            &bevy_ui_cupertino::components::containment::ACTION_SHEET_ACTION_PRESSED_COLOR
        )
    );
    assert_eq!(background(&app, action_dividers[0]), hidden_divider);
    assert_eq!(background(&app, action_dividers[1]), hidden_divider);
    assert_eq!(background(&app, content_divider), content_before);
    drag_end_entity(&mut app, column, bevy::math::Vec2::new(100.0, 90.0));
    assert_eq!(
        app.world().resource::<ActivatedLog>().0.as_slice(),
        [actions[1]]
    );
    assert_eq!(background(&app, action_dividers[0]), normal_divider);
    assert_eq!(background(&app, action_dividers[1]), normal_divider);
    assert_eq!(background(&app, actions[1]), bevy::color::Color::NONE);
}

#[test]
fn modal_action_slide_with_ui_scale() {
    let mut app = containment_test_app();
    app.world_mut().insert_resource(bevy::ui::UiScale(2.0));
    app.world_mut().init_resource::<ActivatedLog>();
    app.world_mut().add_observer(record_activated);
    let (_surface, container, actions, _dividers) = spawn_four_action_dialog(&mut app);
    // Stamp the four 200x40 dp actions as a UiScale(2.0) layout pass
    // leaves them: physical size and centres times two, factor halved.
    for (index, action) in actions.iter().enumerate() {
        let centre_dp = bevy::math::Vec2::new(100.0, 40.0 * (index as f32 + 0.5));
        app.world_mut().entity_mut(*action).insert((
            ComputedNode {
                size: bevy::math::Vec2::new(400.0, 80.0),
                inverse_scale_factor: 0.5,
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_xy(centre_dp.x * 2.0, centre_dp.y * 2.0),
        ));
    }
    let theme = theme(&app);

    // Sliding to the window position of action index 2's centre
    // (dp (100, 100)) paints it pressed.
    drag_entity(&mut app, container, bevy::math::Vec2::new(200.0, 200.0));
    assert_eq!(
        background(&app, actions[2]),
        theme.resolved_color(
            &bevy_ui_cupertino::components::containment::DIALOG_ACTION_PRESSED_COLOR
        )
    );

    // Ending over action index 1 (dp (100, 60)) activates it.
    drag_end_entity(&mut app, container, bevy::math::Vec2::new(200.0, 120.0));
    assert_eq!(
        app.world().resource::<ActivatedLog>().0.as_slice(),
        [actions[1]]
    );
}

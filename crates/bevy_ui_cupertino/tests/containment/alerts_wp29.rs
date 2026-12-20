//! Wave 29 / WP-29-1 CUP-101 tests: a cancelled pointer restores the
//! pressed modal-action fill, the adjacent dividers, and the container's
//! `sliding_pressed` marker without activating the action, mirroring
//! Flutter's `_SlidingTapGestureRecognizer._onCancel` (`didLeave` on all
//! current targets, never `didConfirm`).

#![allow(clippy::module_name_repetitions)]

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::picking::events::{Pointer, PointerCancel, PointerDrag, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::{BackgroundColor, ComputedNode, UiGlobalTransform};

use bevy_ui_cupertino::components::containment::{
    ACTION_SHEET_ACTION_PRESSED_COLOR, ACTION_SHEET_BACKGROUND_COLOR,
    ACTION_SHEET_CANCEL_PRESSED_COLOR, ACTION_SHEET_DIVIDER_COLOR, CupertinoActionSheet,
    CupertinoActionSheetAction, CupertinoActionSheetActionButton, CupertinoActionSheetActions,
    CupertinoActionSheetCancel, CupertinoAlertDialog, CupertinoDialogAction,
    CupertinoDialogActionActivated, CupertinoDialogActionButton, CupertinoDialogActions,
    DIALOG_ACTION_PRESSED_COLOR, DIALOG_SURFACE_COLOR,
};
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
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

fn cancel_entity(app: &mut App, entity: Entity, position: bevy::math::Vec2) {
    app.world_mut().trigger(PointerCancel {
        entity,
        pointer: pointer_at(position),
        hit: hit_data(),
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

fn spawn_two_action_dialog(app: &mut App) -> (Entity, Vec<Entity>, Vec<Entity>) {
    let surface = spawn_in_root(app, |commands, parent, theme| {
        CupertinoAlertDialog::new()
            .title("Title")
            .action(CupertinoDialogAction::new("One"))
            .action(CupertinoDialogAction::new("Two"))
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
                .get::<bevy_ui_cupertino::components::containment::CupertinoDialogActionDivider>()
                .is_some()
        })
        .collect();
    assert_eq!(actions.len(), 2);
    assert_eq!(dividers.len(), 1);
    (container, actions, dividers)
}

#[test]
fn dialog_pointer_cancel_restores_press_and_drag_without_activation() {
    let mut app = containment_test_app();
    app.world_mut().init_resource::<ActivatedLog>();
    app.world_mut().add_observer(record_activated);
    let (container, actions, dividers) = spawn_two_action_dialog(&mut app);
    fake_action_layout(&mut app, &actions, 100.0, 20.0, false);
    let theme = theme(&app);
    let normal_divider = theme.resolved_color(&CupertinoColors::SEPARATOR);
    let hidden_divider = theme.resolved_color(&DIALOG_SURFACE_COLOR);

    // Direct press then PointerCancel: fill and divider restore, marker
    // clears, and no action is activated.
    press_entity(&mut app, actions[0], bevy::math::Vec2::new(60.0, 10.0));
    assert_eq!(
        background(&app, actions[0]),
        theme.resolved_color(&DIALOG_ACTION_PRESSED_COLOR)
    );
    assert_eq!(background(&app, dividers[0]), hidden_divider);
    cancel_entity(&mut app, actions[0], bevy::math::Vec2::new(60.0, 10.0));
    assert_eq!(background(&app, actions[0]), bevy::color::Color::NONE);
    assert_eq!(background(&app, dividers[0]), normal_divider);
    assert_eq!(
        app.world()
            .entity(container)
            .get::<CupertinoDialogActions>()
            .expect("dialog actions")
            .sliding_pressed,
        None
    );
    assert_eq!(
        app.world().resource::<ActivatedLog>().0,
        Vec::<Entity>::new(),
        "cancelling never activates an action"
    );

    // Sliding onto the second action then PointerCancel on the container:
    // the slider-painted fill and divider restore without activation.
    drag_entity(&mut app, container, bevy::math::Vec2::new(160.0, 10.0));
    assert_eq!(
        background(&app, actions[1]),
        theme.resolved_color(&DIALOG_ACTION_PRESSED_COLOR)
    );
    assert_eq!(background(&app, dividers[0]), hidden_divider);
    cancel_entity(&mut app, container, bevy::math::Vec2::new(160.0, 10.0));
    assert_eq!(background(&app, actions[1]), bevy::color::Color::NONE);
    assert_eq!(background(&app, dividers[0]), normal_divider);
    assert_eq!(
        app.world()
            .entity(container)
            .get::<CupertinoDialogActions>()
            .expect("dialog actions")
            .sliding_pressed,
        None
    );
    assert_eq!(
        app.world().resource::<ActivatedLog>().0,
        Vec::<Entity>::new(),
        "cancelling never activates an action"
    );
}

#[test]
fn action_sheet_pointer_cancel_restores_actions_and_cancel_card() {
    let mut app = containment_test_app();
    app.world_mut().init_resource::<ActivatedLog>();
    app.world_mut().add_observer(record_activated);
    let root = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoActionSheet::new()
            .title("Choose")
            .action(CupertinoActionSheetAction::new("One"))
            .action(CupertinoActionSheetAction::new("Two"))
            .cancel(CupertinoActionSheetAction::new("Cancel"))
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
                .get::<bevy_ui_cupertino::components::containment::CupertinoHairline>()
                .is_some()
        })
        .collect();
    assert_eq!(actions.len(), 2);
    assert_eq!(action_dividers.len(), 1);
    let theme = theme(&app);
    let normal_divider = theme.resolved_color(&ACTION_SHEET_DIVIDER_COLOR);
    let hidden_divider = theme.resolved_color(&ACTION_SHEET_BACKGROUND_COLOR);

    press_entity(&mut app, actions[0], bevy::math::Vec2::new(10.0, 10.0));
    assert_eq!(
        background(&app, actions[0]),
        theme.resolved_color(&ACTION_SHEET_ACTION_PRESSED_COLOR)
    );
    assert_eq!(background(&app, action_dividers[0]), hidden_divider);
    cancel_entity(&mut app, actions[0], bevy::math::Vec2::new(10.0, 10.0));
    assert_eq!(background(&app, actions[0]), bevy::color::Color::NONE);
    assert_eq!(background(&app, action_dividers[0]), normal_divider);
    assert_eq!(
        app.world()
            .entity(column)
            .get::<CupertinoActionSheetActions>()
            .expect("actions column")
            .sliding_pressed,
        None
    );

    fake_action_layout(&mut app, &actions, 100.0, 40.0, true);
    drag_entity(&mut app, column, bevy::math::Vec2::new(50.0, 60.0));
    assert_eq!(
        background(&app, actions[1]),
        theme.resolved_color(&ACTION_SHEET_ACTION_PRESSED_COLOR)
    );
    assert_eq!(background(&app, action_dividers[0]), hidden_divider);
    cancel_entity(&mut app, column, bevy::math::Vec2::new(50.0, 60.0));
    assert_eq!(background(&app, actions[1]), bevy::color::Color::NONE);
    assert_eq!(background(&app, action_dividers[0]), normal_divider);

    // The separated Cancel card is its own slide container: cancel its
    // pressed fill too, using the distinct cancel pressed colour.
    let cancel_card = find_descendant_with::<CupertinoActionSheetCancel>(&app, root)
        .expect("action sheet cancel card");
    let cancel_button = children_of(&app, cancel_card)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<CupertinoActionSheetActionButton>()
                .is_some_and(|button| button.is_cancel)
        })
        .expect("cancel action button");
    press_entity(&mut app, cancel_button, bevy::math::Vec2::new(10.0, 10.0));
    assert_eq!(
        background(&app, cancel_button),
        theme.resolved_color(&ACTION_SHEET_CANCEL_PRESSED_COLOR)
    );
    cancel_entity(&mut app, cancel_button, bevy::math::Vec2::new(10.0, 10.0));
    assert_eq!(background(&app, cancel_button), bevy::color::Color::NONE);
    assert_eq!(
        app.world()
            .entity(cancel_card)
            .get::<CupertinoActionSheetCancel>()
            .expect("cancel card")
            .sliding_pressed,
        None
    );
    assert_eq!(
        app.world().resource::<ActivatedLog>().0,
        Vec::<Entity>::new(),
        "cancelling never activates an action"
    );
}

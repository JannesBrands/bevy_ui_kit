use super::common::{activate, current_theme, spawn_parent, test_app};
use super::{EventCounter, assert_min_target, assert_painted_height_with_tap_target_footprint};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::prelude::{Node, Val};
use std::sync::{Arc, Mutex};

use bevy::ui::PositionType;
use bevy_ui_material::components::actions::{
    ButtonGroup, CommonButton, IconButton, Md3ButtonGroup, Md3ButtonGroupState, Md3ButtonShape,
    Md3ButtonSize, Md3ButtonVariant, Md3CommonButton, Md3IconButton, Md3SegmentItem,
    Md3SegmentedButton, Md3SegmentedButtonState, Md3SplitButton, Md3SplitButtonState,
    SEGMENTED_BUTTON_VISUAL_HEIGHT_DP, SegmentedButton, SplitButton,
};

use bevy_ui_material::core::a11y::MIN_TOUCH_TARGET_DP;
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::events::{Md3MultiSelectionChanged, Md3SelectionChanged};

use bevy_ui_material::core::states::Md3Selected;

/// Records single-selection indices.
fn observe_single_selection(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<usize>>> {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&observed);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3SelectionChanged>| {
            sink.lock().expect("selection lock").push(event.index);
        });
    observed
}

/// Records multi-selection index sets.
fn observe_multi_selection(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<Vec<usize>>>> {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&observed);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3MultiSelectionChanged>| {
            sink.lock()
                .expect("selection lock")
                .push(event.indices.clone());
        });
    observed
}

/// Returns the 40 dp outline pill child of a segmented group: the group
/// root is the 48 dp touch target, and the single outline rides the
/// absolute pill child centred inside it.
fn outline_pill(app: &App, segmented: Entity) -> Entity {
    let items = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .expect("segmented button")
        .items
        .clone();
    app.world()
        .get::<Children>(segmented)
        .expect("group children")
        .iter()
        .copied()
        .find(|child| !items.contains(child))
        .expect("outline pill child")
}

#[test]
fn button_groups_connect_their_corner_radii() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let connected = {
        let mut commands = app.world_mut().commands();
        Md3ButtonGroup::new(Md3ButtonGroupState::Connected)
            .size(Md3ButtonSize::Small)
            .button(Md3CommonButton::new("One"))
            .button(Md3CommonButton::new("Two"))
            .icon_button(Md3IconButton::new(Md3IconId::MoreVert))
            .spawn(&mut commands, parent, &theme)
    };
    let standard = {
        let mut commands = app.world_mut().commands();
        Md3ButtonGroup::new(Md3ButtonGroupState::Standard)
            .size(Md3ButtonSize::Small)
            .button(Md3CommonButton::new("One"))
            .button(Md3CommonButton::new("Two"))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let group = app.world().entity(connected).get::<ButtonGroup>().unwrap();
    assert_eq!(group.items.len(), 3);
    assert_eq!(group.state, Md3ButtonGroupState::Connected);

    let root_node = app.world().entity(connected).get::<Node>().unwrap();
    assert_eq!(root_node.column_gap, Val::Px(2.0));
    let standard_node = app.world().entity(standard).get::<Node>().unwrap();
    assert_eq!(standard_node.column_gap, Val::Px(8.0));

    // The two common buttons paint at the Small tier height (40 dp) with a
    // 48 dp tap-target footprint; the icon button's box is the full 48 dp
    // target itself.
    for item in &group.items[..2] {
        assert_painted_height_with_tap_target_footprint(
            &app,
            *item,
            Md3ButtonSize::Small.height_dp(),
        );
    }
    assert_min_target(&app, group.items[2], MIN_TOUCH_TARGET_DP);

    let first_ripple = app
        .world()
        .entity(group.items[0])
        .get::<bevy_ui_material::Md3RippleState>()
        .expect("ripple state");
    // Common buttons round against the painted 40 dp height (20 dp radius);
    // the trailing standard icon button rounds against its painted 40 dp
    // surface too (20 dp, not the 48 dp hit box).
    let radius = Md3ButtonShape::Round.corner_radius_dp(Md3ButtonSize::Small);
    assert_eq!(radius, 20.0);
    assert_eq!(
        first_ripple.corner_radii_array(),
        [radius, 0.0, 0.0, radius]
    );

    let middle_ripple = app
        .world()
        .entity(group.items[1])
        .get::<bevy_ui_material::Md3RippleState>()
        .expect("ripple state");
    assert_eq!(middle_ripple.corner_radii_array(), [0.0; 4]);

    let last_ripple = app
        .world()
        .entity(group.items[2])
        .get::<bevy_ui_material::Md3RippleState>()
        .expect("ripple state");
    let icon_radius = Md3ButtonSize::Small.height_dp() * 0.5;
    assert_eq!(icon_radius, 20.0);
    assert_eq!(
        last_ripple.corner_radii_array(),
        [0.0, icon_radius, icon_radius, 0.0]
    );
}

#[test]
fn split_button_toggles_its_menu_state() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let split = {
        let mut commands = app.world_mut().commands();
        Md3SplitButton::new("Send")
            .variant(Md3ButtonVariant::Tonal)
            .size(Md3ButtonSize::Medium)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = app.world().entity(split).get::<SplitButton>().unwrap();
    let trigger = spec.trigger;
    let primary = spec.primary;
    assert_eq!(spec.variant, Md3ButtonVariant::Tonal);
    assert!(app.world().entity(trigger).get::<IconButton>().is_some());
    assert!(app.world().entity(primary).get::<CommonButton>().is_some());

    // The trigger mirrors the Dart split style's explicit fixed size
    // (`Size(48, hitHeight)`, `actions.dart` › `_SplitButton.triggerStyle`):
    // at Medium it paints the full 56 dp hit height at 48 dp wide (radius
    // 28 on the right corners), not the framework icon-button surface.
    let trigger_node = super::common::node(&app, trigger);
    assert_eq!(trigger_node.width, Val::Px(48.0));
    assert_eq!(trigger_node.min_height, Val::Px(56.0));
    let trigger_radii = app
        .world()
        .entity(trigger)
        .get::<bevy_ui_material::Md3RippleState>()
        .expect("trigger ripple state")
        .corner_radii_array();
    assert_eq!(trigger_radii, [0.0, 28.0, 28.0, 0.0]);

    let activated = EventCounter::new();
    activated.observe_activated(&mut app, primary);
    activate(&mut app, primary);
    assert_eq!(activated.get(), 1);

    let toggled = EventCounter::new();
    toggled.observe_toggled(&mut app, split);
    activate(&mut app, trigger);
    assert_eq!(toggled.get(), 1);
    assert!(
        app.world()
            .entity(split)
            .get::<Md3SplitButtonState>()
            .unwrap()
            .menu_open
    );

    activate(&mut app, trigger);
    assert_eq!(toggled.get(), 2);
    assert!(
        !app.world()
            .entity(split)
            .get::<Md3SplitButtonState>()
            .unwrap()
            .menu_open
    );
}

#[test]
fn disabled_split_button_ignores_its_menu_trigger() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let split = {
        let mut commands = app.world_mut().commands();
        Md3SplitButton::new("Send")
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let trigger = app
        .world()
        .entity(split)
        .get::<SplitButton>()
        .unwrap()
        .trigger;

    let toggled = EventCounter::new();
    toggled.observe_toggled(&mut app, split);
    activate(&mut app, trigger);
    assert_eq!(toggled.get(), 0);
    assert!(
        !app.world()
            .entity(split)
            .get::<Md3SplitButtonState>()
            .unwrap()
            .menu_open
    );
}

#[test]
fn segmented_button_single_selection_emits_selection_changed() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .segment("Month")
            .selected([0])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let group = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .unwrap();
    assert_eq!(group.selected, vec![0]);
    assert_eq!(group.items.len(), 3);
    let second = group.items[1];
    let first = group.items[0];

    // M3/Flutter draw one 1 dp outline around the group and lay every segment
    // out with the same maximum intrinsic width
    // (`segmented_button.dart` › `_SegmentedButtonRenderWidget`); the 48 dp
    // target and 40 dp visible surface stay unchanged.
    let group_node = app
        .world()
        .entity(segmented)
        .get::<Node>()
        .expect("group node");
    assert_eq!(
        group_node.height,
        Val::Px(48.0),
        "the group root is the 48 dp touch target"
    );
    let pill_node = app
        .world()
        .entity(outline_pill(&app, segmented))
        .get::<Node>()
        .expect("outline pill node");
    assert_eq!(pill_node.border.top, Val::Px(1.0));
    assert_eq!(pill_node.height, Val::Px(SEGMENTED_BUTTON_VISUAL_HEIGHT_DP));
    let widths: Vec<Val> = group
        .items
        .iter()
        .map(|item| {
            app.world()
                .entity(*item)
                .get::<Node>()
                .expect("segment node")
                .width
        })
        .collect();
    assert!(
        widths.windows(2).all(|pair| pair[0] == pair[1]),
        "segments share one width: {widths:?}"
    );

    // The wash clip region is the 38 dp inner surface (the stadium's
    // inner path deflated by the 1 dp outline), so the outer radius fed
    // to the fill, the paint surface and the ripple uniforms is 19 dp on
    // the outer corners only — never on the touch-target root, whose
    // material used to paint the whole 48 dp box over the border.
    let expected_radii: [[f32; 4]; 3] = [
        [19.0, 0.0, 0.0, 19.0],
        [0.0, 0.0, 0.0, 0.0],
        [0.0, 19.0, 19.0, 0.0],
    ];
    for (index, item) in group.items.iter().enumerate() {
        assert_min_target(&app, *item, MIN_TOUCH_TARGET_DP);
        let item_spec = app.world().entity(*item).get::<Md3SegmentItem>().unwrap();
        let surface = app.world().entity(item_spec.surface).get::<Node>().unwrap();
        assert_eq!(
            surface.height,
            Val::Px(SEGMENTED_BUTTON_VISUAL_HEIGHT_DP - 2.0),
            "segments fill the 38 dp inner area of the 40 dp pill"
        );
        let radii = expected_radii[index];
        assert_eq!(surface.border_radius.top_left.x, Val::Px(radii[0]));
        assert_eq!(surface.border_radius.top_right.x, Val::Px(radii[1]));
        assert_eq!(surface.border_radius.bottom_right.x, Val::Px(radii[2]));
        assert_eq!(surface.border_radius.bottom_left.x, Val::Px(radii[3]));

        let ripple = app
            .world()
            .entity(*item)
            .get::<bevy_ui_material::Md3RippleState>()
            .expect("segment ripple state");
        assert_eq!(
            ripple.corner_radii_array(),
            radii,
            "segment {index} ripple uniforms carry the inner radii"
        );
        assert_eq!(ripple.base_alpha, 0.0, "the surface fill owns the base");

        let paint_target = app
            .world()
            .entity(*item)
            .get::<bevy_ui_material::effects::ripple::Md3RipplePaintTarget>()
            .expect("segment paint target");
        let paint_surface = paint_target.0;
        assert_ne!(paint_surface, *item, "the wash must not paint on the root");
        assert_eq!(
            app.world()
                .entity(paint_surface)
                .get::<ChildOf>()
                .expect("paint surface parent")
                .parent(),
            item_spec.surface,
            "the paint surface lives inside the bordered segment surface"
        );
        let paint_node = app
            .world()
            .entity(paint_surface)
            .get::<Node>()
            .expect("paint surface node");
        assert_eq!(paint_node.position_type, PositionType::Absolute);
        assert_eq!(paint_node.left, Val::Px(0.0));
        assert_eq!(paint_node.top, Val::Px(0.0));
        assert_eq!(paint_node.width, Val::Percent(100.0));
        assert_eq!(paint_node.height, Val::Percent(100.0));
        assert_eq!(paint_node.border_radius.top_left.x, Val::Px(radii[0]));
        assert_eq!(paint_node.border_radius.top_right.x, Val::Px(radii[1]));
        assert_eq!(paint_node.border_radius.bottom_right.x, Val::Px(radii[2]));
        assert_eq!(paint_node.border_radius.bottom_left.x, Val::Px(radii[3]));
    }

    let observed = observe_single_selection(&mut app, segmented);
    activate(&mut app, second);

    let group = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .unwrap();
    assert_eq!(group.selected, vec![1]);
    assert_eq!(*observed.lock().unwrap(), vec![1]);
    assert!(app.world().entity(second).get::<Md3Selected>().is_some());
    assert!(app.world().entity(first).get::<Md3Selected>().is_none());

    let checkmark = app
        .world()
        .entity(second)
        .get::<Md3SegmentItem>()
        .unwrap()
        .checkmark
        .expect("checkmark child");
    assert_eq!(
        app.world().entity(checkmark).get::<Node>().unwrap().display,
        bevy::ui::Display::Flex
    );

    activate(&mut app, second);
    assert_eq!(observed.lock().unwrap().len(), 1, "no event without change");
}

#[test]
fn segmented_inner_radii_and_paint_surface_cover_lone_and_multi_groups() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    // A lone segment is a full pill (all four inner corners round); a
    // multi-select group rounds exactly like the single-select one
    // because both modes share `spawn_segment`.
    let lone = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Only")
            .selected([0])
            .spawn(&mut commands, parent, &theme)
    };
    let multi = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Multi)
            .segment("A")
            .segment("B")
            .segment("C")
            .selected([1])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let cases: [(Entity, Vec<[f32; 4]>); 2] = [
        (lone, vec![[19.0, 19.0, 19.0, 19.0]]),
        (
            multi,
            vec![
                [19.0, 0.0, 0.0, 19.0],
                [0.0, 0.0, 0.0, 0.0],
                [0.0, 19.0, 19.0, 0.0],
            ],
        ),
    ];
    for (segmented, expected) in cases {
        let group = app
            .world()
            .entity(segmented)
            .get::<SegmentedButton>()
            .unwrap();
        assert_eq!(group.items.len(), expected.len());
        // The 1 dp group outline rides the 40 dp pill child centred in
        // the 48 dp touch-target root (painted under the segments' inset
        // surfaces, never over the wash).
        let group_node = app.world().entity(segmented).get::<Node>().unwrap();
        assert_eq!(group_node.height, Val::Px(48.0));
        let pill_node = app
            .world()
            .entity(outline_pill(&app, segmented))
            .get::<Node>()
            .unwrap();
        assert_eq!(pill_node.border, bevy::ui::UiRect::all(Val::Px(1.0)));
        assert_eq!(pill_node.border_radius.top_left.x, Val::Px(20.0));
        assert_eq!(pill_node.height, Val::Px(SEGMENTED_BUTTON_VISUAL_HEIGHT_DP));

        for (item, radii) in group.items.iter().zip(expected.iter()) {
            let ripple = app
                .world()
                .entity(*item)
                .get::<bevy_ui_material::Md3RippleState>()
                .expect("segment ripple state");
            assert_eq!(ripple.corner_radii_array(), *radii);
            let item_spec = app.world().entity(*item).get::<Md3SegmentItem>().unwrap();
            let paint_target = app
                .world()
                .entity(*item)
                .get::<bevy_ui_material::effects::ripple::Md3RipplePaintTarget>()
                .expect("segment paint target");
            assert_eq!(
                app.world()
                    .entity(paint_target.0)
                    .get::<ChildOf>()
                    .expect("paint surface parent")
                    .parent(),
                item_spec.surface
            );
            let paint_node = app
                .world()
                .entity(paint_target.0)
                .get::<Node>()
                .expect("paint surface node");
            assert_eq!(paint_node.width, Val::Percent(100.0));
            assert_eq!(paint_node.height, Val::Percent(100.0));
            assert_eq!(paint_node.border_radius.top_left.x, Val::Px(radii[0]));
            assert_eq!(paint_node.border_radius.bottom_right.x, Val::Px(radii[2]));
        }
    }
}

#[test]
fn segmented_button_multi_selection_emits_index_sets() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Multi)
            .segment("A")
            .segment("B")
            .segment("C")
            .selected([0])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let items = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .unwrap()
        .items
        .clone();

    let observed = observe_multi_selection(&mut app, segmented);
    activate(&mut app, items[2]);
    assert_eq!(
        app.world()
            .entity(segmented)
            .get::<SegmentedButton>()
            .unwrap()
            .selected,
        vec![0, 2]
    );
    assert_eq!(*observed.lock().unwrap(), vec![vec![0, 2]]);

    activate(&mut app, items[0]);
    assert_eq!(
        app.world()
            .entity(segmented)
            .get::<SegmentedButton>()
            .unwrap()
            .selected,
        vec![2]
    );
    assert_eq!(*observed.lock().unwrap(), vec![vec![0, 2], vec![2]]);
}

#[test]
fn disabled_segmented_button_ignores_selection() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("A")
            .segment("B")
            .selected([0])
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let second = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .unwrap()
        .items[1];

    let observed = observe_single_selection(&mut app, segmented);
    activate(&mut app, second);

    assert_eq!(
        app.world()
            .entity(segmented)
            .get::<SegmentedButton>()
            .unwrap()
            .selected,
        vec![0]
    );
    assert!(observed.lock().unwrap().is_empty());
}

/// Smoke: `md_connected_button_group` and `md_segmented_button` spawn
/// their root components with the requested children.
#[test]
fn md_group_wrappers_spawn_root_state() {
    use bevy_ui_material::components::actions::{md_connected_button_group, md_segmented_button};

    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);

    let group = {
        let mut commands = app.world_mut().commands();
        md_connected_button_group(
            &mut commands,
            parent,
            &theme,
            [Md3CommonButton::new("One"), Md3CommonButton::new("Two")],
        )
    };
    let segmented = {
        let mut commands = app.world_mut().commands();
        md_segmented_button(
            &mut commands,
            parent,
            &theme,
            ["Day".to_owned(), "Week".to_owned()],
        )
    };
    app.update();

    let spec = app
        .world()
        .entity(group)
        .get::<ButtonGroup>()
        .expect("md_connected_button_group root component");
    assert_eq!(spec.state, Md3ButtonGroupState::Connected);
    assert_eq!(spec.items.len(), 2);

    let control = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .expect("md_segmented_button root component");
    assert_eq!(control.mode, Md3SegmentedButtonState::Single);
    assert_eq!(control.items.len(), 2);
}

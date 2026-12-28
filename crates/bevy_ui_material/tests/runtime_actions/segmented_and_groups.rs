use super::common::{
    activate, assert_close, current_theme, interaction, observe_selection, painted_of, ripple,
    root, test_app, tick,
};
use super::helpers::observe_multi;

use super::{click_pointer, hover, observe_activate, observe_toggled};

use std::sync::atomic::Ordering;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input_focus::tab_navigation::TabIndex;
use std::time::Duration;

use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{BackgroundColor, Node, Val};

use bevy::text::TextColor;

use bevy::ui::{InteractionDisabled, UiRect};

use bevy_ui_material::components::actions::{
    ButtonGroup, Md3ButtonGroup, Md3ButtonGroupState, Md3ButtonVariant, Md3CommonButton,
    Md3SegmentItem, Md3SegmentedButton, Md3SegmentedButtonState, Md3SplitButton,
    Md3SplitButtonState, SegmentedButton, SplitButton,
};

use bevy_ui_material::core::a11y::Md3FocusRing;

use bevy_ui_material::core::states::{Md3Disabled, Md3Selected};
use bevy_ui_material::effects::{HOVER_STATE_ALPHA, Md3ActionPaletteTransition};

use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};

use bevy_ui_material::{Md3Theme, SemanticToken};

#[test]
fn button_group_children_toggle_and_group_disable_gates_pointer_input() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let group = {
        let mut commands = app.world_mut().commands();
        Md3ButtonGroup::new(Md3ButtonGroupState::Connected)
            .button(Md3CommonButton::new("A").toggle(false))
            .button(Md3CommonButton::new("B").toggle(false))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let items = app
        .world()
        .entity(group)
        .get::<ButtonGroup>()
        .expect("button group")
        .items
        .clone();
    assert_eq!(items.len(), 2);

    let first_toggles = observe_toggled(&mut app, items[0]);
    let second_toggles = observe_toggled(&mut app, items[1]);

    // Connected groups keep every child pressable; each toggle is independent,
    // matching a multi-select M3 toggle button group.
    click_pointer(&mut app, items[0]);
    assert_eq!(*first_toggles.lock().expect("toggle log"), vec![true]);
    assert!(second_toggles.lock().expect("toggle log").is_empty());
    assert!(app.world().entity(items[0]).get::<Md3Selected>().is_some());

    click_pointer(&mut app, items[1]);
    assert_eq!(*second_toggles.lock().expect("toggle log"), vec![true]);
    assert!(app.world().entity(items[1]).get::<Md3Selected>().is_some());

    // Disabling the group disables every child
    // (`groups.rs:203-235`), so neither selection nor activation can happen.
    let disabled_group = {
        let mut commands = app.world_mut().commands();
        Md3ButtonGroup::new(Md3ButtonGroupState::Standard)
            .disabled(true)
            .button(Md3CommonButton::new("C").toggle(false))
            .button(Md3CommonButton::new("D").toggle(false))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let disabled_items = app
        .world()
        .entity(disabled_group)
        .get::<ButtonGroup>()
        .expect("disabled group")
        .items
        .clone();
    assert!(
        app.world()
            .entity(disabled_group)
            .get::<Md3Disabled>()
            .is_some()
    );
    for item in &disabled_items {
        assert!(app.world().entity(*item).get::<Md3Disabled>().is_some());
        assert!(
            app.world()
                .entity(*item)
                .get::<InteractionDisabled>()
                .is_some()
        );
    }

    let disabled_activations = observe_activate(&mut app, disabled_items[0]);
    let disabled_toggles = observe_toggled(&mut app, disabled_items[0]);
    click_pointer(&mut app, disabled_items[0]);
    assert_eq!(
        disabled_activations.load(Ordering::SeqCst),
        0,
        "the pointer path is blocked by InteractionDisabled"
    );

    // A directly triggered `Activate` is still observed (the caller raised it),
    // but the group child rejects the state change because it is disabled.
    activate(&mut app, disabled_items[0]);
    assert!(disabled_toggles.lock().expect("toggle log").is_empty());
    assert!(
        app.world()
            .entity(disabled_items[0])
            .get::<Md3Selected>()
            .is_none()
    );
}

/// Shared setup for the segmented-button phase tests below: an app with a
/// root parent and the current theme, plus a builder for the single-select
/// fixture (Day/Week/Month, first segment selected) that the pointer
/// selection phase used to inherit from the geometry checks.
struct SegmentedRig {
    app: App,
    parent: Entity,
    theme: Md3Theme,
}

impl SegmentedRig {
    fn spawn() -> Self {
        let mut app = test_app();
        let parent = root(&mut app);
        let theme = current_theme(&app);
        Self { app, parent, theme }
    }

    fn spawn_single(&mut self) -> (Entity, Vec<Entity>) {
        let theme = self.theme.clone();
        let single = {
            let mut commands = self.app.world_mut().commands();
            Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
                .segment("Day")
                .segment("Week")
                .segment("Month")
                .selected([0])
                .spawn(&mut commands, self.parent, &theme)
        };
        self.app.update();
        let items = self
            .app
            .world()
            .entity(single)
            .get::<SegmentedButton>()
            .expect("segmented button")
            .items
            .clone();
        (single, items)
    }
}

#[test]
fn segmented_single_group_geometry_is_a_40dp_pill_with_48dp_touch_targets() {
    let SegmentedRig {
        mut app,
        parent,
        theme,
    } = SegmentedRig::spawn();
    // Single-select: exactly one segment is active; clicking the active
    // segment is a no-op unless `empty_selection_allowed` is set
    // (`groups.rs:950-968`, M3 segmented buttons).
    let single = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
            .segment("Month")
            .selected([0])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let single_items = app
        .world()
        .entity(single)
        .get::<SegmentedButton>()
        .expect("segmented button")
        .items
        .clone();
    assert_eq!(single_items.len(), 3);

    // C1: the outline wraps one 40 dp pill centred in the 48 dp touch
    // target that owns the group root (Flutter's padded tap target).
    let group_node = app
        .world()
        .entity(single)
        .get::<Node>()
        .expect("segmented group node");
    assert_eq!(group_node.height, Val::Px(48.0));
    assert_eq!(group_node.border, UiRect::ZERO);
    let pill = app
        .world()
        .get::<bevy::ecs::hierarchy::Children>(single)
        .expect("group children")
        .iter()
        .copied()
        .find(|child| !single_items.contains(child))
        .expect("outline pill child");
    let pill_node = app
        .world()
        .entity(pill)
        .get::<Node>()
        .expect("outline pill node");
    assert_eq!(pill_node.height, Val::Px(40.0));
    assert_eq!(pill_node.border, UiRect::all(Val::Px(1.0)));
    for item in &single_items {
        let node = app
            .world()
            .entity(*item)
            .get::<Node>()
            .expect("segment node");
        assert_eq!(
            node.height,
            Val::Px(48.0),
            "segments keep the 48 dp touch target"
        );
        assert_eq!(
            node.margin.top,
            Val::Px(-4.0),
            "the touch target overflows the 40 dp pill vertically"
        );
        assert!(
            app.world().get::<TabIndex>(*item).is_some(),
            "segments are Tab-reachable (R2)"
        );
        assert!(
            app.world().get::<Md3FocusRing>(*item).is_some(),
            "segments paint the M3 focus ring (R2)"
        );
        assert!(
            app.world().get::<PickingInteraction>(*item).is_some(),
            "segments expose the picking interaction state"
        );
    }
}

#[test]
fn segmented_selection_snaps_container_and_lerps_content_linearly() {
    let mut rig = SegmentedRig::spawn();
    let (single, single_items) = rig.spawn_single();
    let SegmentedRig { mut app, .. } = rig;
    let selections = observe_selection(&mut app, single);
    click_pointer(&mut app, single_items[2]);
    assert_eq!(
        app.world()
            .entity(single)
            .get::<SegmentedButton>()
            .expect("segmented button")
            .selected,
        vec![2]
    );
    assert_eq!(*selections.lock().expect("selection log"), vec![2]);
    assert!(
        app.world()
            .entity(single_items[2])
            .get::<Md3Selected>()
            .is_some()
    );
    assert!(
        app.world()
            .entity(single_items[0])
            .get::<Md3Selected>()
            .is_none()
    );

    // Flutter switches the segment background instantly ("Material
    // implicitly animates its elevation but not its color",
    // `button_style_button.dart:507-510`): right after the click (no time
    // has passed) the newly selected surface already paints the selected
    // container and the deselected one is already transparent, and the
    // running palette transition carries no container lerp at all. Only
    // the content rolls through the 200 ms `kThemeChangeDuration`:
    // mid-flight the label colour is strictly between the unselected and
    // selected roles, exactly halfway at 100 ms (the `AnimatedTheme` lerp
    // is linear), and it lands on the target role once settled.
    let scheme = current_theme(&app).color_scheme();
    let surface_of = |app: &App, item: Entity| {
        app.world()
            .entity(item)
            .get::<Md3SegmentItem>()
            .expect("segment item")
            .surface
    };
    let selected_surface = surface_of(&app, single_items[2]);
    assert_eq!(
        app.world()
            .entity(selected_surface)
            .get::<BackgroundColor>()
            .expect("selected surface fill")
            .0,
        scheme.color(SemanticToken::SecondaryContainer),
        "selected container snaps on at the click"
    );
    let deselected_surface = surface_of(&app, single_items[0]);
    assert_eq!(
        app.world()
            .entity(deselected_surface)
            .get::<BackgroundColor>()
            .expect("deselected surface fill")
            .0,
        bevy::color::Color::NONE,
        "deselected container snaps off at the click"
    );
    let transition = app
        .world()
        .entity(single_items[2])
        .get::<Md3ActionPaletteTransition>()
        .expect("selection palette transition");
    assert!(
        transition.linear_progress,
        "segmented content lerp runs linearly"
    );
    assert_eq!(
        transition.from_container, transition.to_container,
        "no container lerp runs for a segmented selection change"
    );
    let mid_label_entity = app
        .world()
        .entity(single_items[2])
        .get::<Md3SegmentItem>()
        .expect("selected segment")
        .label_entity
        .expect("selected label");
    tick(&mut app, Duration::from_millis(100));
    let mid_color = app
        .world()
        .entity(mid_label_entity)
        .get::<TextColor>()
        .expect("mid-flight label color")
        .0
        .to_srgba();
    let from_role = scheme.color(SemanticToken::OnSurface).to_srgba();
    let to_role = scheme.color(SemanticToken::OnSecondaryContainer).to_srgba();
    assert!(
        mid_color != from_role && mid_color != to_role,
        "segment palette is mid-lerp at 100 ms: {mid_color:?}"
    );
    // The lerp is linear: at half the 200 ms duration every channel sits
    // at the endpoints' midpoint (the fastOutSlowIn palette easing used
    // elsewhere would already be ~77 % of the way there).
    let channels = [
        (mid_color.red, from_role.red, to_role.red),
        (mid_color.green, from_role.green, to_role.green),
        (mid_color.blue, from_role.blue, to_role.blue),
    ];
    for (mid, from, to) in channels {
        let midpoint = f32::midpoint(from, to);
        assert!(
            (mid - midpoint).abs() < 0.01,
            "segment label channel {mid} is at the linear midpoint {midpoint} \
             between {from} and {to}: {mid_color:?}"
        );
    }
    tick(&mut app, Duration::from_millis(100));
    let selected_label = app
        .world()
        .entity(single_items[2])
        .get::<Md3SegmentItem>()
        .expect("selected segment")
        .label_entity
        .expect("selected label");
    assert_eq!(
        app.world()
            .entity(selected_label)
            .get::<TextColor>()
            .expect("selected label color")
            .0,
        scheme.color(SemanticToken::OnSecondaryContainer)
    );
    let unselected_label = app
        .world()
        .entity(single_items[0])
        .get::<Md3SegmentItem>()
        .expect("unselected segment")
        .label_entity
        .expect("unselected label");
    assert_eq!(
        app.world()
            .entity(unselected_label)
            .get::<TextColor>()
            .expect("unselected label color")
            .0,
        scheme.color(SemanticToken::OnSurface)
    );

    // The checkmark mirrors the selection (`groups.rs:1006-1014`).
    let surface = app
        .world()
        .entity(single_items[2])
        .get::<Md3SegmentItem>()
        .expect("segment item")
        .checkmark
        .expect("checkmark");
    assert_eq!(
        app.world()
            .entity(surface)
            .get::<Node>()
            .expect("checkmark node")
            .display,
        bevy::ui::Display::Flex
    );

    // Re-clicking the active segment does not re-emit
    // (`root.selected == [index]` and `empty_selection_allowed == false`).
    click_pointer(&mut app, single_items[2]);
    assert_eq!(selections.lock().expect("selection log").len(), 1);
}

/// Flutter re-measures on every selection change: the segment gaining the
/// checkmark switches to the 12/16 dp icon-segment padding and grows its
/// intrinsic width, so the uniform segment width (and with it the group)
/// follows (`segmented_button.dart:559-607,950-971`). The painted group
/// width is `len × childWidth`: the kit's interior segment width is the
/// Flutter child width minus its 2/len share of the outside outline.
#[test]
fn segmented_selection_remeasures_group_width_and_slot_padding() {
    let mut rig = SegmentedRig::spawn();
    let (single, single_items) = rig.spawn_single();
    let SegmentedRig { mut app, .. } = rig;

    let node_width =
        |app: &App, entity: Entity| match app.world().get::<Node>(entity).expect("node").width {
            Val::Px(width) => width,
            other => panic!("expected an explicit px width, got {other:?}"),
        };
    let surface_padding_right = |app: &App, item: Entity| {
        let surface = app
            .world()
            .entity(item)
            .get::<Md3SegmentItem>()
            .expect("segment item")
            .surface;
        match app
            .world()
            .get::<Node>(surface)
            .expect("surface node")
            .padding
            .right
        {
            Val::Px(padding) => padding,
            other => panic!("expected px padding, got {other:?}"),
        }
    };
    // Inter `labelLarge` advances plus 0.1 dp tracking per glyph:
    // "Day" = 10.10 + 7.86 + 7.87 + 0.3, "Week" = 13.79 + 8.16 + 8.16 + 7.68 + 0.4.
    let day_label = 26.13;
    let week_label = 38.19;
    // Selected segment: 12 + 16 padding + 18 icon + 8 gap + label.
    let day_selected_child = 28.0 + 26.0 + day_label;
    let week_selected_child = 28.0 + 26.0 + week_label;

    let initial_width = node_width(&app, single_items[0]);
    assert!(
        (initial_width - (day_selected_child - 2.0 / 3.0)).abs() < 0.01,
        "initial interior segment width {initial_width} from the Day-selected intrinsic"
    );
    assert!(
        day_selected_child
            .mul_add(-3.0, node_width(&app, single))
            .abs()
            < 0.01,
        "initial painted group width is len x child width"
    );
    assert_eq!(surface_padding_right(&app, single_items[0]), 16.0);
    assert_eq!(surface_padding_right(&app, single_items[1]), 12.0);

    click_pointer(&mut app, single_items[1]);

    let reselected_width = node_width(&app, single_items[1]);
    assert!(
        (reselected_width - (week_selected_child - 2.0 / 3.0)).abs() < 0.01,
        "segment width re-measures to the Week-selected intrinsic: {reselected_width}"
    );
    assert!(
        single_items
            .iter()
            .all(|item| (node_width(&app, *item) - reselected_width).abs() < 0.01),
        "every segment keeps the one uniform width after the switch"
    );
    assert!(
        week_selected_child
            .mul_add(-3.0, node_width(&app, single))
            .abs()
            < 0.01,
        "group width grows to len x the Week-selected child width"
    );
    assert_eq!(surface_padding_right(&app, single_items[1]), 16.0);
    assert_eq!(
        surface_padding_right(&app, single_items[0]),
        12.0,
        "the deselected segment drops the 16 dp icon end padding"
    );
}

#[test]
fn segmented_multi_selection_toggles_and_disabled_segments_ignore_pointer() {
    let SegmentedRig {
        mut app,
        parent,
        theme,
    } = SegmentedRig::spawn();
    // Multi-select: activation toggles each segment independently and emits
    // the complete set (`Md3MultiSelectionChanged`, `groups.rs:1027-1032`).
    let multi = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Multi)
            .segment("Day")
            .segment("Week")
            .segment("Month")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let multi_items = app
        .world()
        .entity(multi)
        .get::<SegmentedButton>()
        .expect("multi segmented")
        .items
        .clone();
    let multi_events = observe_multi(&mut app, multi);

    click_pointer(&mut app, multi_items[1]);
    assert_eq!(*multi_events.lock().expect("multi log"), vec![vec![1]]);
    click_pointer(&mut app, multi_items[2]);
    assert_eq!(
        *multi_events.lock().expect("multi log"),
        vec![vec![1], vec![1, 2]]
    );
    click_pointer(&mut app, multi_items[1]);
    assert_eq!(
        *multi_events.lock().expect("multi log"),
        vec![vec![1], vec![1, 2], vec![2]]
    );
    assert_eq!(
        app.world()
            .entity(multi)
            .get::<SegmentedButton>()
            .expect("multi segmented")
            .selected,
        vec![2]
    );

    // Disabled segments ignore the pointer path entirely
    // (`groups.rs:751-755` inserts `InteractionDisabled`).
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("A")
            .segment("B")
            .segment_disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let disabled_item = app
        .world()
        .entity(disabled)
        .get::<SegmentedButton>()
        .expect("disabled segmented")
        .items[1];
    let disabled_activations = observe_activate(&mut app, disabled_item);
    click_pointer(&mut app, disabled_item);
    assert_eq!(disabled_activations.load(Ordering::SeqCst), 0);
    assert_eq!(
        app.world()
            .entity(disabled)
            .get::<SegmentedButton>()
            .expect("disabled segmented")
            .selected,
        [] as [usize; 0]
    );
}

#[test]
fn segmented_hover_feeds_the_state_layer_on_the_inner_paint_surface() {
    // The segment root keeps the interaction/fade state (48 dp touch
    // target), but its ripple material paints on the 38 dp surface's
    // inner paint child (`Md3RipplePaintTarget`), so the 8 % hover wash
    // is clipped inside the 1 dp group outline instead of covering the
    // touch-target overflow. The state must still fade on the root.
    let mut app = test_app();
    let parent = root(&mut app);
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

    let items = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .expect("segmented button")
        .items
        .clone();
    assert_eq!(items.len(), 3);

    let expected_radii: [[f32; 4]; 3] = [
        [19.0, 0.0, 0.0, 19.0],
        [0.0, 0.0, 0.0, 0.0],
        [0.0, 19.0, 19.0, 0.0],
    ];
    for (item, radii) in items.iter().zip(expected_radii.iter()) {
        assert_eq!(ripple(&app, *item).corner_radii_array(), *radii);
        let paint_target = app
            .world()
            .get::<bevy_ui_material::effects::ripple::Md3RipplePaintTarget>(*item)
            .expect("segment paint target");
        let surface = app
            .world()
            .get::<Md3SegmentItem>(*item)
            .expect("segment item")
            .surface;
        assert_ne!(paint_target.0, *item);
        assert_eq!(
            app.world()
                .get::<bevy::ecs::hierarchy::ChildOf>(paint_target.0)
                .expect("paint surface parent")
                .parent(),
            surface,
            "the wash paints inside the bordered segment surface"
        );
        let paint_node = app
            .world()
            .get::<Node>(paint_target.0)
            .expect("paint surface node");
        assert_eq!(paint_node.width, Val::Percent(100.0));
        assert_eq!(paint_node.height, Val::Percent(100.0));
    }

    // Hovering the unselected middle segment fades its `onSurface`
    // state layer on the root state (the material uniforms are fed to
    // the paint surface from there).
    hover(&mut app, items[1], true);
    assert!(interaction(&app, items[1]).hovered);
    assert_eq!(
        ripple(&app, items[1]).state_layer_token,
        SemanticToken::OnSurface
    );
    tick(&mut app, Duration::from_millis(50));
    assert_close(
        ripple(&app, items[1]).state_alpha,
        HOVER_STATE_ALPHA,
        1.0e-5,
        "segment hover wash reaches the M3 8 % token",
    );
    hover(&mut app, items[1], false);
    tick(&mut app, Duration::from_millis(50));
    assert_close(
        ripple(&app, items[1]).state_alpha,
        0.0,
        1.0e-5,
        "segment hover wash fades back out",
    );
}

#[test]
fn split_button_halves_stay_distinct_under_pointer_input() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let split = {
        let mut commands = app.world_mut().commands();
        Md3SplitButton::new("Send")
            .variant(Md3ButtonVariant::Tonal)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let (primary, trigger) = {
        let spec = app
            .world()
            .entity(split)
            .get::<SplitButton>()
            .expect("split button");
        (spec.primary, spec.trigger)
    };
    let primary_activations = observe_activate(&mut app, primary);
    let toggles = observe_toggled(&mut app, split);

    // Primary half: normal activation, menu state untouched
    // (`groups.rs:357-365`).
    click_pointer(&mut app, primary);
    assert_eq!(primary_activations.load(Ordering::SeqCst), 1);
    assert!(toggles.lock().expect("toggle log").is_empty());
    assert!(
        !app.world()
            .entity(split)
            .get::<Md3SplitButtonState>()
            .expect("split state")
            .menu_open
    );

    // Trigger half: toggles the anchored menu and emits `Md3Toggled`
    // (`groups.rs:395-422`), so an open menu closes again on the next click.
    click_pointer(&mut app, trigger);
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true]);
    assert!(
        app.world()
            .entity(split)
            .get::<Md3SplitButtonState>()
            .expect("split state")
            .menu_open
    );
    assert_eq!(primary_activations.load(Ordering::SeqCst), 1);

    click_pointer(&mut app, trigger);
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true, false]);
    assert!(
        !app.world()
            .entity(split)
            .get::<Md3SplitButtonState>()
            .expect("split state")
            .menu_open
    );

    // A disabled split button blocks both halves (`groups.rs:318-323,388-390`).
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3SplitButton::new("Send")
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let (disabled_primary, disabled_trigger) = {
        let spec = app
            .world()
            .entity(disabled)
            .get::<SplitButton>()
            .expect("disabled split");
        (spec.primary, spec.trigger)
    };
    let disabled_activations = observe_activate(&mut app, disabled_trigger);
    let disabled_toggles = observe_toggled(&mut app, disabled);
    click_pointer(&mut app, disabled_trigger);
    click_pointer(&mut app, disabled_primary);
    assert_eq!(disabled_activations.load(Ordering::SeqCst), 0);
    assert!(disabled_toggles.lock().expect("toggle log").is_empty());
    assert!(
        !app.world()
            .entity(disabled)
            .get::<Md3SplitButtonState>()
            .expect("disabled split state")
            .menu_open
    );

    // H2: elevation lives on the elevated primary half, never on the 2 dp-gap
    // container; the transparent trigger stays flat.
    let raised = {
        let mut commands = app.world_mut().commands();
        Md3SplitButton::new("Lift")
            .variant(Md3ButtonVariant::Elevated)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(
        app.world().get::<ThemeElevation>(raised).is_none(),
        "the split container carries no elevation"
    );
    let raised_spec = app
        .world()
        .entity(raised)
        .get::<SplitButton>()
        .expect("raised split");
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(painted_of(&app, raised_spec.primary))
            .expect("primary elevation"),
        &ThemeElevation::new(ElevationLevel::Level1)
    );
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(painted_of(&app, raised_spec.trigger))
            .expect("trigger elevation"),
        &ThemeElevation::new(ElevationLevel::Level0)
    );
}

/// The primary half pins its Flutter intrinsic (unhinted) width
/// instead of the hinted auto width, so a row of split buttons does
/// not drift a pixel wider per button (see `split_primary_width_dp`).
/// Since md-buttons WP-2 the pin lives on the painted inner surface:
/// the pickable root is the tap-target footprint and keeps `Auto`
/// width (it hugs the painted box), so asserting the old root width
/// would pass while the painted surface stayed at its wider hinted
/// auto width.
#[test]
fn split_button_primary_pins_intrinsic_width() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    for (label, expected) in [("Split", 81.73), ("Disabled", 114.49), ("Medium", 109.76)] {
        let split = {
            let mut commands = app.world_mut().commands();
            Md3SplitButton::new(label).spawn(&mut commands, parent, &theme)
        };
        app.update();
        let primary = app
            .world()
            .entity(split)
            .get::<SplitButton>()
            .expect("split button")
            .primary;
        let painted = painted_of(&app, primary);
        assert_ne!(painted, primary, "primary has a painted inner surface");
        let width = app
            .world()
            .entity(painted)
            .get::<Node>()
            .expect("painted primary node")
            .width;
        let Val::Px(width) = width else {
            panic!("painted primary width must be pinned to px, got {width:?}");
        };
        assert!(
            (width - expected).abs() <= 0.15,
            "{label}: expected intrinsic width {expected}, got {width}"
        );
        let root_width = app
            .world()
            .entity(primary)
            .get::<Node>()
            .expect("primary root node")
            .width;
        assert_eq!(
            root_width,
            Val::Auto,
            "the footprint root hugs the painted width instead of carrying the pin"
        );
    }
}

/// WP-2: one leading slot per segment — a selected icon segment shows only
/// the checkmark, and both item fields point at the slot entity.
#[test]
fn segmented_icon_segment_shows_only_checkmark_when_selected() {
    use bevy_ui_material::core::assets::{Md3ButtonIcon, Md3IconId};

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment_with_icon(Md3IconId::Favorite, "Favourites")
            .segment_with_icon(Md3IconId::Star, "Starred")
            .selected([0])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let items = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("group")
        .items
        .clone();
    let item = app
        .world()
        .entity(items[0])
        .get::<Md3SegmentItem>()
        .expect("item");
    assert_eq!(
        item.icon_entity, item.checkmark,
        "one leading slot entity backs both fields"
    );
    let slot = item.checkmark.expect("slot");
    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(slot)
            .expect("slot icon")
            .icon,
        Md3IconId::Check,
        "a selected icon segment shows the checkmark, not its icon"
    );
    let other = app
        .world()
        .entity(items[1])
        .get::<Md3SegmentItem>()
        .expect("item");
    let other_slot = other.checkmark.expect("slot");
    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(other_slot)
            .expect("slot icon")
            .icon,
        Md3IconId::Star,
        "an unselected segment shows its own icon in the slot"
    );

    // Activating the second segment swaps the glyphs.
    activate(&mut app, items[1]);
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3ButtonIcon>(other_slot)
            .expect("slot")
            .icon,
        Md3IconId::Check
    );
    assert_eq!(
        app.world().get::<Md3ButtonIcon>(slot).expect("slot").icon,
        Md3IconId::Favorite
    );
}

/// WP-2: a label-only group floors each segment at the 64 dp `TextButton`
/// minimum, with no reserved slot width while unselected. The interior
/// segment width is 64 dp minus the segment's 2/len share of the outside
/// group outline (Flutter paints the outline over the child boxes), so
/// the painted group still measures len × 64 dp.
#[test]
fn segmented_short_labels_floor_at_64dp() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("A")
            .segment("B")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let items = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("group")
        .items
        .clone();
    for item in items {
        assert_eq!(
            app.world().get::<Node>(item).expect("node").width,
            Val::Px(63.0)
        );
    }
}

/// WP-2: vertical groups stack segments with top dividers.
#[test]
fn segmented_vertical_group_stacks_with_top_dividers() {
    use bevy::prelude::FlexDirection;
    use bevy_ui_material::components::actions::Md3SegmentedDirection;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .direction(Md3SegmentedDirection::Vertical)
            .segment("Day")
            .segment("Week")
            .segment("Month")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(
        app.world()
            .get::<Node>(group)
            .expect("group node")
            .flex_direction,
        FlexDirection::Column
    );
    let items = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("group")
        .items
        .clone();
    let surfaces: Vec<Entity> = items
        .iter()
        .map(|item| {
            app.world()
                .entity(*item)
                .get::<Md3SegmentItem>()
                .expect("item")
                .surface
        })
        .collect();
    assert_eq!(
        app.world().get::<Node>(surfaces[0]).expect("node").border,
        UiRect::ZERO
    );
    assert_eq!(
        app.world()
            .get::<Node>(surfaces[1])
            .expect("node")
            .border
            .top,
        Val::Px(1.0)
    );
    // First segment rounds its top corners only.
    let first_radii = app
        .world()
        .get::<Node>(surfaces[0])
        .expect("node")
        .border_radius;
    assert_eq!(first_radii.top_left.x, Val::Px(19.0));
    assert_eq!(first_radii.bottom_left.x, Val::Px(0.0));
}

/// WP-2: expanded segments grow equally from a zero basis.
#[test]
fn segmented_expanded_segments_grow_from_zero_basis() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .expanded(true)
            .segment("Day")
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let items = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("group")
        .items
        .clone();
    for item in items {
        let node = app.world().get::<Node>(item).expect("node");
        assert_eq!(node.flex_grow, 1.0);
        assert_eq!(node.flex_basis, Val::Px(0.0));
        assert_eq!(node.width, Val::Auto);
    }
}

/// WP-2: a divider keeps the enabled outline while either neighbour is
/// enabled and drops to the disabled tint only between two disabled
/// segments.
#[test]
fn segmented_divider_follows_neighbour_states() {
    use bevy_ui_material::foundations::theme::ThemeBorderColor;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("A")
            .segment("B")
            .segment_disabled(true)
            .segment("C")
            .segment_disabled(true)
            .segment("D")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let items = app
        .world()
        .entity(group)
        .get::<SegmentedButton>()
        .expect("group")
        .items
        .clone();
    let surface_of = |app: &App, item: Entity| {
        app.world()
            .entity(item)
            .get::<Md3SegmentItem>()
            .expect("item")
            .surface
    };
    // Divider before "B" (index 1, disabled; left neighbour enabled) keeps
    // the enabled outline binding.
    assert_eq!(
        app.world()
            .get::<ThemeBorderColor>(surface_of(&app, items[1]))
            .map(|binding| binding.0),
        Some(SemanticToken::Outline)
    );
    // Divider before "C" sits between two disabled segments: disabled tint,
    // no enabled binding.
    assert!(
        app.world()
            .get::<ThemeBorderColor>(surface_of(&app, items[2]))
            .is_none()
    );
    // Divider before "D" (enabled) keeps the enabled outline.
    assert_eq!(
        app.world()
            .get::<ThemeBorderColor>(surface_of(&app, items[3]))
            .map(|binding| binding.0),
        Some(SemanticToken::Outline)
    );
    // Disabled selected fill is transparent in Flutter: no container token
    // anywhere on the disabled segments' surfaces.
    for item in [items[1], items[2]] {
        assert!(
            app.world()
                .get::<bevy_ui_material::foundations::theme::ThemeBackgroundColor>(surface_of(
                    &app, item
                ))
                .is_none()
        );
    }
}

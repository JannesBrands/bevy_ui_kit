use super::common::{activate, assert_px, current_theme, node, spawn_parent, test_app};

use super::{assert_radii, count_toggled, total};

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::prelude::Val;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::ui::BorderColor;

use bevy_ui_material::components::actions::{
    ButtonGroup, CommonButton, IconButton, Md3ButtonGroup, Md3ButtonGroupState, Md3ButtonShape,
    Md3ButtonSize, Md3ButtonVariant, Md3CommonButton, Md3SegmentItem, Md3SegmentedButton,
    Md3SegmentedButtonState, Md3SplitButton, Md3SplitButtonState, SEGMENTED_BUTTON_TOUCH_TARGET_DP,
    SEGMENTED_BUTTON_VISUAL_HEIGHT_DP, SegmentedButton, SplitButton,
};

use bevy_ui_material::core::a11y::MIN_TOUCH_TARGET_DP;

use bevy_ui_material::core::events::Md3MultiSelectionChanged;

use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::core::states::Md3Selected;
use bevy_ui_material::foundations::state_layer::srgb_matched_alpha;

use bevy_ui_material::foundations::theme::ThemeBorderColor;

use bevy_ui_material::{Md3RippleState, SemanticToken};
/// Returns the selected indices of a segmented button.
fn selected_indices(app: &App, segmented: Entity) -> Vec<usize> {
    app.world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .expect("segmented button")
        .selected
        .clone()
}

/// Returns the 40 dp outline pill child of a segmented group (the root is
/// the 48 dp touch target; the single outline rides the pill centred in
/// it, matching Flutter's painted 40 dp bar inside the 48 dp target).
fn outline_pill(app: &App, segmented: Entity) -> Entity {
    let items = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .expect("segmented button")
        .items
        .clone();
    app.world()
        .get::<bevy::ecs::hierarchy::Children>(segmented)
        .expect("group children")
        .iter()
        .copied()
        .find(|child| !items.contains(child))
        .expect("outline pill child")
}

/// Returns the leading-slot display of a segment item (`Display::Flex`
/// while the slot is occupied, `Display::None` while it is empty).
fn checkmark_visibility(app: &App, item: Entity) -> bevy::ui::Display {
    let checkmark = app
        .world()
        .entity(item)
        .get::<Md3SegmentItem>()
        .expect("segment item")
        .checkmark
        .expect("checkmark");
    app.world()
        .entity(checkmark)
        .get::<bevy::prelude::Node>()
        .expect("checkmark node")
        .display
}

#[test]
/// Ports `test/segmented_button_test.dart` › `SegmentedButton supports exclusive choice by default`.
fn segmented_single_selection_is_exclusive() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("1")
            .segment("2")
            .segment("3")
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
    activate(&mut app, items[2]);

    let spec = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .expect("segmented button");
    assert_eq!(spec.selected, vec![2]);
    assert!(app.world().entity(items[2]).get::<Md3Selected>().is_some());
    assert!(app.world().entity(items[0]).get::<Md3Selected>().is_none());
}

#[test]
/// Ports `test/segmented_button_test.dart` › `SegmentedButton allows for empty selection`.
fn segmented_empty_selection_allowed_deselects() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("1")
            .segment("2")
            .selected([0])
            .empty_selection_allowed(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let item = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .expect("segmented button")
        .items[0];
    activate(&mut app, item);

    assert_eq!(selected_indices(&app, segmented), [] as [usize; 0]);
}

#[test]
/// Ports `test/segmented_button_test.dart` › `SegmentedButton supports multiple selected segments`.
fn segmented_multi_selection_toggles() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Multi)
            .segment("1")
            .segment("2")
            .segment("3")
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
    let count = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&count);
    app.world_mut()
        .entity_mut(segmented)
        .observe(move |_: On<Md3MultiSelectionChanged>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });

    activate(&mut app, items[2]);
    assert_eq!(selected_indices(&app, segmented), vec![0, 2]);
    activate(&mut app, items[0]);
    assert_eq!(selected_indices(&app, segmented), vec![2]);
    assert_eq!(total(&count), 2);
}

#[test]
/// Ports `test/segmented_button_test.dart` ›
/// `Min button hit target height is 48.0 and min (painted) button height is 40`.
fn segmented_visual_height_and_hit_target() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment("Week")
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
    for item in &items {
        assert_px(node(&app, *item).height, 48.0);
        let spec = app
            .world()
            .entity(*item)
            .get::<Md3SegmentItem>()
            .expect("segment item");
        let surface = node(&app, spec.surface);
        // The group pill is 40 dp; each segment fill is the 38 dp inner
        // area so the 1 dp group outline stays visible.
        assert_px(surface.height, 38.0);
        assert_px(surface.padding.top, 4.0);
    }
    assert!((SEGMENTED_BUTTON_VISUAL_HEIGHT_DP - 40.0).abs() < 1e-3);
    assert!((SEGMENTED_BUTTON_TOUCH_TARGET_DP - MIN_TOUCH_TARGET_DP).abs() < 1e-3);
}

#[test]
/// Ports the single-outline/equal-width layout of
/// `test/segmented_button_test.dart` and `_SegmentedButtonRenderWidget`.
///
/// Flutter paints one border around the whole group and a divider between
/// neighbouring segments (`segmented_button.dart` › `paint`), and lays every
/// segment out with the maximum intrinsic child width
/// (`_calculateHorizontalChildSize`). The 12 dp inner padding, 18 dp icon +
/// 8 dp gap and reserved 18 dp checkmark + 8 dp gap feed that width.
fn segmented_group_outline_and_equal_widths_match_m3() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let (segmented, disabled) = {
        let mut commands = app.world_mut().commands();
        (
            Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
                .segment("Day")
                .segment("Week")
                .segment("Month")
                .selected([0])
                .spawn(&mut commands, parent, &theme),
            Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
                .segment("A")
                .segment("B")
                .disabled(true)
                .spawn(&mut commands, parent, &theme),
        )
    };
    app.update();

    // One 1 dp outline with a 20 dp stadium radius around the whole group,
    // painted on the 40 dp pill centred in the 48 dp touch-target root.
    let group_node = node(&app, segmented);
    assert_px(group_node.height, 48.0);
    assert_px(group_node.border.left, 0.0);
    let pill = outline_pill(&app, segmented);
    let pill_node = node(&app, pill);
    assert_px(pill_node.border.left, 1.0);
    assert_px(pill_node.border.top, 1.0);
    assert_px(pill_node.border.right, 1.0);
    assert_px(pill_node.border.bottom, 1.0);
    assert_px(pill_node.height, SEGMENTED_BUTTON_VISUAL_HEIGHT_DP);
    for radius in [
        pill_node.border_radius.top_left,
        pill_node.border_radius.top_right,
        pill_node.border_radius.bottom_right,
        pill_node.border_radius.bottom_left,
    ] {
        assert_eq!(radius, Val::Px(20.0).into());
    }
    assert_eq!(
        app.world().get::<ThemeBorderColor>(pill),
        Some(&ThemeBorderColor::new(SemanticToken::Outline))
    );
    assert_eq!(
        app.world().get::<BorderColor>(pill),
        Some(&BorderColor::all(scheme.color(SemanticToken::Outline)))
    );

    let items = app
        .world()
        .entity(segmented)
        .get::<SegmentedButton>()
        .expect("segmented button")
        .items
        .clone();
    let widths: Vec<f32> = items
        .iter()
        .map(|item| match node(&app, *item).width {
            Val::Px(width) => width,
            other => panic!("segment width must be explicit, got {other:?}"),
        })
        .collect();
    assert!(
        widths
            .windows(2)
            .all(|pair| (pair[0] - pair[1]).abs() < 1e-3),
        "all segments share the maximum intrinsic width: {widths:?}"
    );
    assert!(widths[0] >= 48.0);

    for (index, item) in items.iter().copied().enumerate() {
        let root = node(&app, item);
        assert_px(root.height, 48.0);
        assert_px(root.width, widths[0]);
        let spec = app
            .world()
            .entity(item)
            .get::<Md3SegmentItem>()
            .expect("segment item");
        let surface = node(&app, spec.surface);
        // The group pill is 40 dp; each segment fill is the 38 dp inner
        // area so the 1 dp group outline stays visible.
        assert_px(surface.height, 38.0);
        // The group owns the outline; dividers are centred on the segment
        // boundaries (Flutter `strokeAlign: 0.0`), so each segment paints
        // the 0.5 dp half on its boundary sides only.
        if index == 0 {
            assert_px(surface.border.left, 0.0);
        } else {
            assert_px(surface.border.left, 0.5);
        }
        assert_px(surface.border.top, 0.0);
        if index + 1 == items.len() {
            assert_px(surface.border.right, 0.0);
        } else {
            assert_px(surface.border.right, 0.5);
        }
        assert_px(surface.border.bottom, 0.0);
        assert_eq!(
            app.world().get::<ThemeBorderColor>(spec.surface),
            Some(&ThemeBorderColor::new(SemanticToken::Outline))
        );
    }

    // A disabled group switches the single outline to `onSurface` at 12 %
    // without a theme mirror that could restore the opaque outline.
    let disabled_pill = outline_pill(&app, disabled);
    let disabled_node = node(&app, disabled_pill);
    assert_px(disabled_node.border.left, 1.0);
    assert!(
        app.world().get::<ThemeBorderColor>(disabled_pill).is_none(),
        "disabled group outline must stay on the resolved 12 % tint"
    );
    let disabled_border = app
        .world()
        .get::<BorderColor>(disabled_pill)
        .expect("disabled group border")
        .top;
    assert!(
        (disabled_border.alpha() - srgb_matched_alpha(scheme.on_surface, scheme.surface, 0.12))
            .abs()
            < 1e-3
    );
    assert_eq!(
        disabled_border.to_srgba().red,
        scheme.on_surface.to_srgba().red
    );
}

#[test]
/// Ports `test/segmented_button_test.dart` › `SegmentedButton shows checkboxes for selected segments`.
fn segmented_checkmark_follows_selection() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("1")
            .segment("2")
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
    assert_eq!(
        checkmark_visibility(&app, items[0]),
        bevy::ui::Display::Flex
    );

    activate(&mut app, items[1]);
    assert_eq!(
        checkmark_visibility(&app, items[1]),
        bevy::ui::Display::Flex
    );
    assert_eq!(
        checkmark_visibility(&app, items[0]),
        bevy::ui::Display::None
    );
}

#[test]
/// Ports `test/toggle_buttons_test.dart` › `Properly draws borders based on state`
/// through the connected `ButtonGroup` corner treatment.
fn connected_button_group_flattens_inner_corners() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3ButtonGroup::new(Md3ButtonGroupState::Connected)
            .size(Md3ButtonSize::Small)
            .button(Md3CommonButton::new("One"))
            .button(Md3CommonButton::new("Two"))
            .button(Md3CommonButton::new("Three"))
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
    assert_px(node(&app, group).column_gap, 2.0);
    let radius = Md3ButtonShape::Round.corner_radius_dp(Md3ButtonSize::Small);
    let first = app
        .world()
        .entity(items[0])
        .get::<Md3RippleState>()
        .expect("ripple");
    assert_radii(first.corner_radii_array(), [radius, 0.0, 0.0, radius]);
    let middle = app
        .world()
        .entity(items[1])
        .get::<Md3RippleState>()
        .expect("ripple");
    assert_radii(middle.corner_radii_array(), [0.0; 4]);
    let last = app
        .world()
        .entity(items[2])
        .get::<Md3RippleState>()
        .expect("ripple");
    assert_radii(last.corner_radii_array(), [0.0, radius, radius, 0.0]);
}

#[test]
/// Ports `test/toggle_buttons_test.dart` › `Initial toggle state is reflected`
/// and `onPressed is triggered on button tap`.
fn toggle_button_group_updates_selected_state() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let group = {
        let mut commands = app.world_mut().commands();
        Md3ButtonGroup::new(Md3ButtonGroupState::Standard)
            .button(Md3CommonButton::new("A").toggle(false))
            .button(Md3CommonButton::new("B").toggle(true))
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
    assert!(app.world().entity(items[1]).get::<Md3Selected>().is_some());
    let toggled = count_toggled(&mut app, items[0]);
    activate(&mut app, items[0]);

    assert_eq!(total(&toggled), 1);
    let first = app
        .world()
        .entity(items[0])
        .get::<CommonButton>()
        .expect("common button");
    assert!(first.is_selected());
    let interaction = app
        .world()
        .entity(items[0])
        .get::<Md3InteractionState>()
        .expect("interaction");
    assert!(interaction.selected);
}

#[test]
/// Ports `test/elevated_button_test.dart` ›
/// `ElevatedButton onPressed and onLongPress callbacks are distinctly recognized`
/// (menu half of the split button).
fn split_button_trigger_toggles_menu_state() {
    let mut app = test_app();
    let parent = spawn_parent(&mut app);
    let theme = current_theme(&app);
    let split = {
        let mut commands = app.world_mut().commands();
        Md3SplitButton::new("Send")
            .variant(Md3ButtonVariant::Tonal)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = app
        .world()
        .entity(split)
        .get::<SplitButton>()
        .expect("split button");
    assert_eq!(spec.variant, Md3ButtonVariant::Tonal);
    let trigger = spec.trigger;
    let primary = spec.primary;
    assert!(app.world().entity(trigger).get::<IconButton>().is_some());
    assert!(app.world().entity(primary).get::<CommonButton>().is_some());

    let toggled = count_toggled(&mut app, split);
    activate(&mut app, trigger);
    assert_eq!(total(&toggled), 1);
    assert!(
        app.world()
            .entity(split)
            .get::<Md3SplitButtonState>()
            .expect("split state")
            .menu_open
    );
}

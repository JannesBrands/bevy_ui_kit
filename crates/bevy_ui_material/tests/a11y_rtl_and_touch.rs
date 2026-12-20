//! Headless integration tests for accessibility, RTL mirroring, text scaling,
//! Reduced Motion, and mobile touch/`IME` input.
//!
//! Everything runs on `MinimalPlugins` plus [`Md3Plugin`] and
//! [`Md3A11yPlugin`] without a renderer, window, asset server, or GPU.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
// `deprecated`: the IME routing test deliberately exercises the
// Md3ImeState host shim until its planned 0.2.0 removal (WP-5/T17).
#![allow(clippy::expect_used, clippy::float_cmp_const, deprecated)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::{
    find_text, press_keys, spawn_tree_with_theme, spawn_widget_frame, test_app_with_a11y,
};

use accesskit::{Action, Invalid, Role};
use bevy::app::App;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::directional_navigation::DirectionalNavigationMap;
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::CompassOctant;
use bevy::math::Vec2;
use bevy_a11y::AccessibilityNode;

use bevy_ui_material::core::a11y::{
    FOCUS_RING_WIDTH_DP, MIN_TOUCH_TARGET_DP, Md3A11yMeta, Md3A11yRole, Md3FocusRing,
    Md3FocusRingPolicy, Md3FocusTraversal, Md3ImeEdit, Md3ImeRoute, Md3KeyboardAction,
    Md3KeyboardActivated, Md3KeyboardDismissed, Md3LogicalEdge, Md3PhysicalEdge, Md3SwipeAxis,
    Md3TouchOutcome, Md3TouchThresholds, apply_ime_edit, classify_touch_gesture,
    effective_font_size_px, effective_line_height_px, effective_motion_duration_secs,
    enforce_min_touch_target, min_touch_target_deficit, mirror_alignment, mirror_edge_insets,
    resolve_horizontal_direction, resolve_keyboard_action, resolve_logical_edge, route_ime_edit,
    swipe_dismiss_progress,
};
use bevy_ui_material::core::interaction::{Md3ImeState, Md3InteractionState, Md3TouchGestureState};
use bevy_ui_material::core::layout::{
    Md3Align, Md3Direction, Md3EdgeInsets, Md3LayoutSpec, Md3SizeMode,
};
use bevy_ui_material::foundations::motion::DurationToken;
use bevy_ui_material::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};
use bevy_ui_material::{LayoutDirection, Md3Focused, Md3Theme};

/// Spawns one `TabIndex` stop under a `TabGroup`.
fn spawn_tab_stop(
    app: &mut App,
    group: bevy::ecs::entity::Entity,
    index: i32,
) -> bevy::ecs::entity::Entity {
    app.world_mut()
        .spawn((
            Md3FocusRing::default(),
            Md3InteractionState::new(),
            TabIndex(index),
            ChildOf(group),
        ))
        .id()
}

/// Counts the keyboard events observed by the widget observers.
#[derive(Resource, Default)]
struct KeyboardEvents {
    /// Number of [`Md3KeyboardActivated`] events.
    activated: usize,
    /// Number of [`Md3KeyboardDismissed`] events.
    dismissed: usize,
}

#[test]
fn accesskit_sync_maps_role_labels_and_state() {
    let mut app = test_app_with_a11y();

    let checkbox = app
        .world_mut()
        .spawn((
            Md3A11yMeta::new(Md3A11yRole::Checkbox)
                .with_label("Enable four-wheel drive")
                .with_description("Uses the front axle clutch"),
            Md3InteractionState::new(),
        ))
        .id();

    let disabled_slider = app
        .world_mut()
        .spawn((
            Md3A11yMeta::new(Md3A11yRole::Slider).with_label("Working depth"),
            Md3InteractionState {
                disabled: true,
                error: true,
                ..Md3InteractionState::new()
            },
        ))
        .id();

    let selected_tab = app
        .world_mut()
        .spawn((
            Md3A11yMeta::new(Md3A11yRole::Tab).with_label("Documents"),
            Md3InteractionState {
                selected: true,
                ..Md3InteractionState::new()
            },
        ))
        .id();

    let expanded_menu = app
        .world_mut()
        .spawn(Md3A11yMeta::new(Md3A11yRole::MenuItem).with_expanded(true))
        .id();

    let decoration = app
        .world_mut()
        .spawn(Md3A11yMeta::new(Md3A11yRole::Generic))
        .id();

    app.update();

    let node = app
        .world()
        .get::<AccessibilityNode>(checkbox)
        .expect("node");
    assert_eq!(node.0.role(), Role::CheckBox);
    assert_eq!(node.0.label(), Some("Enable four-wheel drive"));
    assert_eq!(node.0.description(), Some("Uses the front axle clutch"));
    assert!(!node.0.is_disabled());
    assert_ne!(node.0.is_selected(), Some(true));
    assert!(node.0.supports_action(Action::Click));
    assert!(node.0.supports_action(Action::Focus));

    let slider = app
        .world()
        .get::<AccessibilityNode>(disabled_slider)
        .expect("node");
    assert_eq!(slider.0.role(), Role::Slider);
    assert!(slider.0.is_disabled());
    assert_eq!(slider.0.invalid(), Some(Invalid::True));
    assert!(!slider.0.supports_action(Action::Click));

    let tab = app
        .world()
        .get::<AccessibilityNode>(selected_tab)
        .expect("node");
    assert_eq!(tab.0.role(), Role::Tab);
    assert_eq!(tab.0.is_selected(), Some(true));

    let menu = app
        .world()
        .get::<AccessibilityNode>(expanded_menu)
        .expect("node");
    assert_eq!(menu.0.role(), Role::MenuItem);
    assert_eq!(menu.0.is_expanded(), Some(true));

    let generic = app
        .world()
        .get::<AccessibilityNode>(decoration)
        .expect("node");
    assert_eq!(generic.0.role(), Role::GenericContainer);
    assert!(!generic.0.supports_action(Action::Click));

    // A second frame must not detach or duplicate the inserted nodes.
    app.update();
    assert!(app.world().get::<AccessibilityNode>(checkbox).is_some());
}

#[test]
fn interactive_controls_enforce_the_48dp_touch_target() {
    let mut app = test_app_with_a11y();
    // Pin the standard/padded theme explicitly: the desktop theme default
    // is compact + shrink-wrap (WP-3), which intentionally enforces no
    // minimum — this test pins the Flutter standard-density behaviour.
    let mut theme = Md3Theme::default();
    theme.visual_density = Md3VisualDensity::STANDARD;
    theme.material_tap_target_size = Md3MaterialTapTargetSize::Padded;
    app.insert_resource(theme);

    let undersized_button = app
        .world_mut()
        .spawn((
            Md3LayoutSpec::default()
                .with_width(Md3SizeMode::Fixed(32.0))
                .with_height(Md3SizeMode::Fixed(24.0)),
            Md3A11yMeta::new(Md3A11yRole::Button),
        ))
        .id();

    let decorated_container = app
        .world_mut()
        .spawn((
            Md3LayoutSpec::default().with_width(Md3SizeMode::Fixed(32.0)),
            Md3A11yMeta::new(Md3A11yRole::Generic),
        ))
        .id();

    let generous_switch = app
        .world_mut()
        .spawn((
            Md3LayoutSpec::default()
                .with_width(Md3SizeMode::Fixed(64.0))
                .with_height(Md3SizeMode::Fixed(64.0)),
            Md3A11yMeta::new(Md3A11yRole::Switch),
        ))
        .id();

    app.update();

    let button_spec = *app
        .world()
        .get::<Md3LayoutSpec>(undersized_button)
        .expect("layout spec");
    assert_eq!(
        button_spec.width,
        Md3SizeMode::Fixed(MIN_TOUCH_TARGET_DP),
        "fixed widths below 48 dp are promoted"
    );
    assert_eq!(button_spec.height, Md3SizeMode::Fixed(MIN_TOUCH_TARGET_DP));
    assert_eq!(button_spec.min_width, Some(MIN_TOUCH_TARGET_DP));
    assert_eq!(button_spec.min_height, Some(MIN_TOUCH_TARGET_DP));

    let container_spec = *app
        .world()
        .get::<Md3LayoutSpec>(decorated_container)
        .expect("layout spec");
    assert_eq!(container_spec.width, Md3SizeMode::Fixed(32.0));
    assert_eq!(container_spec.min_width, None);
    assert_eq!(container_spec.min_height, None);

    let switch_spec = *app
        .world()
        .get::<Md3LayoutSpec>(generous_switch)
        .expect("layout spec");
    assert_eq!(switch_spec.width, Md3SizeMode::Fixed(64.0));
    assert_eq!(switch_spec.min_width, Some(MIN_TOUCH_TARGET_DP));

    // The pure helper is idempotent.
    let mut spec = Md3LayoutSpec::default();
    assert!(enforce_min_touch_target(&mut spec));
    assert_eq!(spec.min_width, Some(MIN_TOUCH_TARGET_DP));
    assert!(!enforce_min_touch_target(&mut spec));

    assert_eq!(
        min_touch_target_deficit(Vec2::new(40.0, 60.0)),
        Some(Vec2::new(8.0, 0.0))
    );
    assert_eq!(min_touch_target_deficit(Vec2::new(48.0, 48.0)), None);
    assert!(Md3A11yMeta::meets_min_touch_target(48.0, 48.0));
    assert!(!Md3A11yMeta::meets_min_touch_target(47.9, 48.0));
}

#[test]
fn touch_target_enforcement_follows_theme_density_and_tap_target_size() {
    // WP-3: the enforcement system reads Md3Theme — compact+padded
    // enforces 40 dp (48 - 2*4, theme_data.dart:3225/3307), shrink-wrap
    // enforces no minimum at all (theme_data.dart:407-409).
    let mut app = test_app_with_a11y();
    let mut theme = Md3Theme::default();
    theme.visual_density = Md3VisualDensity::COMPACT;
    theme.material_tap_target_size = Md3MaterialTapTargetSize::Padded;
    app.insert_resource(theme);

    let compact_button = app
        .world_mut()
        .spawn((
            Md3LayoutSpec::default().with_width(Md3SizeMode::Fixed(32.0)),
            Md3A11yMeta::new(Md3A11yRole::Button),
        ))
        .id();
    app.update();
    let spec = *app
        .world()
        .get::<Md3LayoutSpec>(compact_button)
        .expect("layout spec");
    assert_eq!(spec.width, Md3SizeMode::Fixed(40.0));
    assert_eq!(spec.min_width, Some(40.0));
    assert_eq!(spec.min_height, Some(40.0));

    // Shrink-wrap: a fresh undersized control stays untouched.
    let mut theme = Md3Theme::default();
    theme.visual_density = Md3VisualDensity::STANDARD;
    theme.material_tap_target_size = Md3MaterialTapTargetSize::ShrinkWrap;
    app.insert_resource(theme);
    let shrink_wrapped = app
        .world_mut()
        .spawn((
            Md3LayoutSpec::default().with_width(Md3SizeMode::Fixed(32.0)),
            Md3A11yMeta::new(Md3A11yRole::Button),
        ))
        .id();
    app.update();
    let spec = *app
        .world()
        .get::<Md3LayoutSpec>(shrink_wrapped)
        .expect("layout spec");
    assert_eq!(spec.width, Md3SizeMode::Fixed(32.0));
    assert_eq!(spec.min_width, None);
    assert_eq!(spec.min_height, None);
}

#[test]
fn keyboard_traversal_moves_focus_and_paints_the_ring() {
    let mut app = test_app_with_a11y();
    app.init_resource::<KeyboardEvents>();
    app.add_observer(
        |_event: On<Md3KeyboardActivated>, mut events: ResMut<KeyboardEvents>| {
            events.activated += 1;
        },
    );
    app.add_observer(
        |_event: On<Md3KeyboardDismissed>, mut events: ResMut<KeyboardEvents>| {
            events.dismissed += 1;
        },
    );

    // Order comes from the Bevy TabGroup/TabIndex hierarchy (the consolidated
    // path), not from Md3FocusTraversal's explicit list.
    let group = app.world_mut().spawn(TabGroup::new(0)).id();
    let first = spawn_tab_stop(&mut app, group, 0);
    let second = spawn_tab_stop(&mut app, group, 1);
    let third = spawn_tab_stop(&mut app, group, 2);

    // Arrow keys delegate to Bevy's directional map (looping south edges).
    app.world_mut()
        .resource_mut::<DirectionalNavigationMap>()
        .add_looping_edges(&[first, second, third], CompassOctant::South);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(second, FocusCause::Navigated);
    app.update();

    assert!(
        app.world()
            .get::<Md3FocusRing>(second)
            .expect("ring")
            .is_visible(),
        "the focused control shows its ring"
    );
    assert_eq!(
        app.world()
            .get::<Md3FocusRing>(second)
            .expect("ring")
            .width_dp,
        FOCUS_RING_WIDTH_DP
    );
    assert!(
        app.world()
            .get::<Md3InteractionState>(second)
            .expect("state")
            .focused
    );

    press_keys(&mut app, &[KeyCode::Tab]);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(third));
    assert!(
        app.world()
            .get::<Md3FocusRing>(third)
            .expect("ring")
            .is_visible()
    );
    assert!(
        !app.world()
            .get::<Md3FocusRing>(second)
            .expect("ring")
            .is_visible()
    );

    press_keys(&mut app, &[KeyCode::Tab]);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(first),
        "Tab wraps from the last entry to the first"
    );

    press_keys(&mut app, &[KeyCode::ShiftLeft, KeyCode::Tab]);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(third),
        "Shift+Tab walks backwards and wraps"
    );

    press_keys(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.world().resource::<KeyboardEvents>().activated, 1);

    press_keys(&mut app, &[KeyCode::Space]);
    assert_eq!(app.world().resource::<KeyboardEvents>().activated, 2);

    press_keys(&mut app, &[KeyCode::Escape]);
    assert_eq!(app.world().resource::<KeyboardEvents>().dismissed, 1);

    // Arrow keys traverse the group via the directional map while enabled.
    press_keys(&mut app, &[KeyCode::ArrowDown]);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(first));

    // Disabling group navigation leaves arrow keys to the widget.
    app.world_mut()
        .resource_mut::<Md3FocusTraversal>()
        .set_group_navigation(false);
    press_keys(&mut app, &[KeyCode::ArrowRight]);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(first),
        "a widget-owned arrow key does not move focus"
    );
}

#[test]
fn keyboard_action_resolution_handles_rtl_arrows_and_dismissal() {
    assert_eq!(
        resolve_keyboard_action(KeyCode::Tab, false, false),
        Md3KeyboardAction::FocusNext
    );
    assert_eq!(
        resolve_keyboard_action(KeyCode::Tab, true, false),
        Md3KeyboardAction::FocusPrevious
    );
    assert_eq!(
        resolve_keyboard_action(KeyCode::ArrowDown, false, false),
        Md3KeyboardAction::MoveNext
    );
    assert_eq!(
        resolve_keyboard_action(KeyCode::ArrowRight, false, false),
        Md3KeyboardAction::MoveNext
    );
    assert_eq!(
        resolve_keyboard_action(KeyCode::ArrowRight, false, true),
        Md3KeyboardAction::MovePrevious,
        "horizontal arrows follow the reading direction"
    );
    assert_eq!(
        resolve_keyboard_action(KeyCode::ArrowLeft, false, true),
        Md3KeyboardAction::MoveNext
    );
    assert_eq!(
        resolve_keyboard_action(KeyCode::Enter, false, false),
        Md3KeyboardAction::Activate
    );
    assert_eq!(
        resolve_keyboard_action(KeyCode::Escape, false, false),
        Md3KeyboardAction::Dismiss
    );
    assert_eq!(
        resolve_keyboard_action(KeyCode::KeyA, false, false),
        Md3KeyboardAction::None
    );

    // The marker always counts as focused, even without an `InputFocus` entry.
    let mut app = test_app_with_a11y();
    let marked = app
        .world_mut()
        .spawn((Md3FocusRing::default(), Md3Focused))
        .id();
    app.update();
    assert!(
        app.world()
            .get::<Md3FocusRing>(marked)
            .expect("ring")
            .is_visible()
    );

    let disabled = app
        .world_mut()
        .spawn((
            Md3FocusRing::default(),
            Md3Focused,
            Md3InteractionState {
                disabled: true,
                ..Md3InteractionState::new()
            },
        ))
        .id();
    app.update();
    assert!(
        !app.world()
            .get::<Md3FocusRing>(disabled)
            .expect("ring")
            .is_visible(),
        "disabled controls never show a focus ring"
    );
}

#[test]
fn pointer_focus_suppresses_the_ring_until_keyboard_navigation() {
    let mut app = test_app_with_a11y();
    let group = app.world_mut().spawn(TabGroup::new(0)).id();
    let control = spawn_tab_stop(&mut app, group, 0);

    // The production path is `PointerFocusPlugin`/`PointerPress`, which the
    // a11y plugin mirrors into `Md3FocusRingPolicy`. Pointer focus still sets
    // `InputFocus` and the interaction state, but never paints the ring.
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(control, FocusCause::Pressed);
    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = true;
    app.update();

    assert!(
        app.world()
            .get::<Md3InteractionState>(control)
            .expect("state")
            .focused,
        "pointer focus still owns keyboard focus"
    );
    assert!(
        !app.world()
            .get::<Md3FocusRing>(control)
            .expect("ring")
            .is_visible(),
        "pointer focus never paints the focus ring"
    );

    // `Tab` switches Flutter back to `FocusHighlightMode.traditional`.
    press_keys(&mut app, &[KeyCode::Tab]);
    assert!(
        app.world()
            .get::<Md3FocusRing>(control)
            .expect("ring")
            .is_visible(),
        "keyboard traversal restores the ring"
    );
    assert!(
        !app.world().resource::<Md3FocusRingPolicy>().pointer_focus,
        "keyboard traversal clears the pointer suppression"
    );
}

#[test]
fn rtl_theme_mirrors_insets_alignment_and_slots() {
    let mut app = test_app_with_a11y();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;

    let mut theme = Md3Theme::default();
    theme.set_direction(LayoutDirection::Rtl);
    let rtl = resolve_horizontal_direction(&theme);
    assert_eq!(rtl, LayoutDirection::Rtl);
    assert!(rtl.is_rtl());
    assert_eq!(rtl.mirror_factor(), -1.0);
    assert_eq!(rtl.mirror_x(12.0), -12.0);
    assert_eq!(
        resolve_horizontal_direction(app.world().resource::<Md3Theme>()),
        rtl,
        "the resource direction drives the resolved direction"
    );

    let insets = Md3EdgeInsets::new(4.0, 8.0, 4.0, 24.0);
    assert_eq!(
        mirror_edge_insets(insets, rtl),
        Md3EdgeInsets::new(4.0, 24.0, 4.0, 8.0),
        "left and right insets swap"
    );
    assert_eq!(mirror_alignment(Md3Align::Start, rtl), Md3Align::End);
    assert_eq!(mirror_alignment(Md3Align::End, rtl), Md3Align::Start);
    assert_eq!(mirror_alignment(Md3Align::Center, rtl), Md3Align::Center);
    assert_eq!(
        resolve_logical_edge(Md3LogicalEdge::Start, rtl),
        Md3PhysicalEdge::Right
    );
    assert_eq!(
        resolve_logical_edge(Md3LogicalEdge::End, rtl),
        Md3PhysicalEdge::Left
    );

    let ltr = LayoutDirection::Ltr;
    assert_eq!(ltr.mirror_factor(), 1.0);
    assert_eq!(ltr.mirror_x(12.0), 12.0);
    assert_eq!(mirror_edge_insets(insets, ltr), insets);
    assert_eq!(mirror_alignment(Md3Align::Start, ltr), Md3Align::Start);
    assert_eq!(
        resolve_logical_edge(Md3LogicalEdge::Start, ltr),
        Md3PhysicalEdge::Left
    );
}

#[test]
fn two_hundred_percent_text_scaling_doubles_sizes() {
    let mut app = test_app_with_a11y();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_text_scale(2.0);

    let theme = app.world().resource::<Md3Theme>();
    assert!((effective_font_size_px(14.0, theme) - 28.0).abs() < f32::EPSILON);
    assert!((effective_font_size_px(22.0, theme) - 44.0).abs() < f32::EPSILON);
    assert!((effective_line_height_px(14.0, 1.5, theme) - 42.0).abs() < f32::EPSILON);
    assert!((effective_line_height_px(14.0, f32::NAN, theme) - 28.0).abs() < f32::EPSILON);

    // The global factor is sanitised, not clamped (Flutter's platform
    // scaler is unbounded); fixed surfaces clamp per subtree instead.
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_text_scale(10.0);
    let clamped = app.world().resource::<Md3Theme>();
    assert!((effective_font_size_px(10.0, clamped) - 100.0).abs() < f32::EPSILON);
}

#[test]
fn reduced_motion_scales_choreographed_durations() {
    let normal = Md3Theme::default();
    assert!(
        (effective_motion_duration_secs(DurationToken::Medium2, &normal)
            - DurationToken::Medium2.as_secs_f32())
        .abs()
            < f32::EPSILON
    );

    let mut reduced = Md3Theme::default();
    reduced.set_reduced_motion(true);
    let collapsed = effective_motion_duration_secs(DurationToken::ExtraLong4, &reduced);
    assert!(
        DurationToken::ExtraLong4
            .as_secs_f32()
            .mul_add(-0.05, collapsed)
            .abs()
            < f32::EPSILON,
        "Reduced Motion scales every duration to 5% instead of zero"
    );
    assert!(collapsed > 0.0 && collapsed < DurationToken::ExtraLong4.as_secs_f32());
}

#[test]
fn touch_gestures_recognise_tap_long_press_swipe_and_pull() {
    let thresholds = Md3TouchThresholds::default();

    let mut tap = Md3TouchGestureState::default();
    tap.begin(Vec2::new(10.0, 10.0));
    tap.update(Vec2::new(12.0, 11.0), 0.1);
    assert_eq!(
        classify_touch_gesture(&tap, Md3SwipeAxis::Vertical, &thresholds),
        Md3TouchOutcome::Tap
    );

    let mut long_press = Md3TouchGestureState::default();
    long_press.begin(Vec2::new(10.0, 10.0));
    long_press.update(Vec2::new(10.0, 10.0), thresholds.long_press_secs + 0.1);
    assert_eq!(
        classify_touch_gesture(&long_press, Md3SwipeAxis::Vertical, &thresholds),
        Md3TouchOutcome::LongPress
    );

    let mut swipe = Md3TouchGestureState::default();
    swipe.begin(Vec2::new(200.0, 400.0));
    swipe.update(Vec2::new(80.0, 400.0), 0.2);
    let progress = swipe_dismiss_progress(&swipe, Md3SwipeAxis::Horizontal, &thresholds);
    assert!((progress - 1.0).abs() < f32::EPSILON);
    assert_eq!(
        classify_touch_gesture(&swipe, Md3SwipeAxis::Horizontal, &thresholds),
        Md3TouchOutcome::SwipeToDismiss
    );

    let mut pull = Md3TouchGestureState::default();
    pull.begin(Vec2::new(100.0, 20.0));
    pull.update(Vec2::new(100.0, 100.0), 0.2);
    assert_eq!(
        classify_touch_gesture(&pull, Md3SwipeAxis::Vertical, &thresholds),
        Md3TouchOutcome::PullToRefresh
    );
    assert!(
        swipe_dismiss_progress(&pull, Md3SwipeAxis::Vertical, &thresholds) < 1.0,
        "a short pull is not yet a dismissal"
    );

    // A downward sheet swipe past the dismiss threshold dismisses instead of
    // arming a refresh.
    let mut sheet = Md3TouchGestureState::default();
    sheet.begin(Vec2::new(120.0, 300.0));
    sheet.update(Vec2::new(120.0, 420.0), 0.2);
    assert_eq!(
        classify_touch_gesture(&sheet, Md3SwipeAxis::Vertical, &thresholds),
        Md3TouchOutcome::SwipeToDismiss
    );

    assert_eq!(
        classify_touch_gesture(
            &Md3TouchGestureState::default(),
            Md3SwipeAxis::Vertical,
            &thresholds
        ),
        Md3TouchOutcome::Idle
    );
}

#[test]
fn ime_preedit_and_commit_are_routed() {
    let mut ime = Md3ImeState::default();

    let preedit = Md3ImeEdit::preedit("text", Some((4, 4)));
    assert_eq!(route_ime_edit(&preedit), Md3ImeRoute::Preedit);
    assert_eq!(apply_ime_edit(&mut ime, &preedit), Md3ImeRoute::Preedit);
    assert_eq!(ime.preedit, "text");
    assert_eq!(ime.cursor_range, Some((4, 4)));
    assert!(ime.is_composing());

    let commit = Md3ImeEdit::commit("document");
    assert_eq!(route_ime_edit(&commit), Md3ImeRoute::Commit);
    assert_eq!(apply_ime_edit(&mut ime, &commit), Md3ImeRoute::Commit);
    assert_eq!(ime.preedit, "");
    assert_eq!(ime.take_commit(), "document");
    assert!(!ime.is_composing());

    let cancelled = Md3ImeEdit::cancel();
    assert_eq!(route_ime_edit(&cancelled), Md3ImeRoute::Cancel);
    assert_eq!(apply_ime_edit(&mut ime, &cancelled), Md3ImeRoute::Cancel);

    let empty = Md3ImeEdit::default();
    assert!(empty.is_empty());
    assert_eq!(apply_ime_edit(&mut ime, &empty), Md3ImeRoute::Ignore);
}

/// Foundation contract (Wave 5): `bevy_ui_foundation`'s
/// `handle_accessibility_action_requests` (registered by
/// `UiFoundationPlugin`, which `Md3Plugin` bundles) translates an
/// AccessKit `Click` action request into an `Activate` event, so an
/// MD3 checkbox toggles exactly once per request.
#[test]
fn accessibility_click_request_toggles_md3_checkbox_exactly_once() {
    use accesskit::{ActionRequest as AccessKitRequest, NodeId, TreeId};
    use bevy_ui_material::components::selection::{
        Md3Checkbox, Md3CheckboxState, Md3CheckboxValue,
    };

    let mut app = test_app_with_a11y();
    let checkbox = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3Checkbox::new().spawn(commands, parent, theme)
    });
    let is_checked = |app: &App| {
        app.world()
            .get::<Md3CheckboxState>(checkbox)
            .expect("checkbox state")
            .value
            == Md3CheckboxValue::Checked
    };
    assert!(!is_checked(&app), "spawned unchecked");

    let written = app
        .world_mut()
        .write_message(bevy::a11y::ActionRequest(AccessKitRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(checkbox.to_bits()),
            data: None,
        }));
    assert!(written.is_some(), "ActionRequest message buffer registered");
    app.update();
    assert!(is_checked(&app), "Click request toggled the checkbox on");

    // The request is consumed once: a bare frame must not toggle back.
    app.update();
    assert!(is_checked(&app), "no second toggle without a new request");
}

/// RTL list tiles mirror their slots and padding (`list_tile.dart:1668-1685`
/// mirrored positions, `:1819` start 16 / end 24): the row reverses so
/// the leading slot packs against the right (start) edge, the physical
/// paddings swap sides, and the headline hugs the start edge.
#[test]
fn rtl_list_tiles_mirror_slot_order_padding_and_text() {
    use bevy::ecs::entity::Entity;
    use bevy::text::{Justify, TextLayout};
    use bevy::ui::{FlexDirection, Node, Val};
    use bevy_ui_material::components::containment::Md3ListItem;
    use bevy_ui_material::components::selection::Md3CheckboxListTile;

    let mut app = test_app_with_a11y();
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_direction(LayoutDirection::Rtl);

    let mut item = Entity::PLACEHOLDER;
    spawn_tree_with_theme(&mut app, |parent, theme| {
        item = Md3ListItem::<()>::new()
            .headline("Title")
            .leading("L")
            .trailing("T")
            .spawn(parent, theme);
    });

    let node = app.world().get::<Node>(item).expect("item node");
    assert_eq!(node.flex_direction, FlexDirection::RowReverse);
    assert_eq!(
        node.padding.left,
        Val::Px(24.0),
        "the end padding lands on the physical left in RTL"
    );
    assert_eq!(
        node.padding.right,
        Val::Px(16.0),
        "the start padding lands on the physical right in RTL"
    );

    let spec = app.world().get::<Md3LayoutSpec>(item).expect("layout spec");
    assert_eq!(spec.direction, Md3Direction::RowReverse);
    assert_eq!(spec.padding.left, 24.0);
    assert_eq!(spec.padding.right, 16.0);

    // Spawn order is unchanged (leading first); RowReverse packs that
    // first child against the right edge, mirroring Flutter's positions.
    let leading_slot = *app
        .world()
        .get::<bevy::ecs::hierarchy::Children>(item)
        .expect("item children")
        .iter()
        .next()
        .expect("leading slot");
    assert!(
        find_text(&app, leading_slot, "L").is_some(),
        "the first slot still holds the leading content"
    );
    let headline = find_text(&app, item, "Title").expect("headline text");
    let layout = app
        .world()
        .get::<TextLayout>(headline)
        .expect("text layout");
    assert_eq!(layout.justify, Justify::Right);

    // Selection tiles mirror the same way.
    let tile = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3CheckboxListTile::new("Remember").spawn(commands, parent, theme)
    });
    let row_node = app.world().get::<Node>(tile).expect("tile row node");
    assert_eq!(row_node.flex_direction, FlexDirection::RowReverse);
    assert_eq!(row_node.padding.left, Val::Px(24.0));
    assert_eq!(row_node.padding.right, Val::Px(16.0));
}

//! WP-7 tests (found-scroll-sliver WP-7: F-06 ensureVisible + a11y
//! scroll node/bridge, F-07 keyboard scrolling). All scroll-side:
//! the `ActionRequest` dispatch in `crate::a11y` is untouched — the
//! bridge consumes its `SemanticsScrollIntoView` events.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::excessive_precision,
    clippy::suboptimal_flops,
    clippy::doc_markdown,
    clippy::field_reassign_with_default,
    clippy::items_after_statements,
    clippy::explicit_iter_loop,
    clippy::too_many_lines,
    clippy::redundant_clone,
    clippy::assert_is_empty
)]

use accesskit::{Role, ScrollHint};
use bevy::a11y::AccessibilityNode;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::InputFocus;
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, Node, PositionType, UiGlobalTransform, Val};
use bevy_ui_foundation::Styled;
use bevy_ui_foundation::a11y::SemanticsScrollIntoView;
use bevy_ui_foundation::motion::{EasingCurve, UiMotionConfig};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    EnsureVisible, EnsureVisibleAlignmentPolicy, KeyboardIncrementCalculator, KeyboardScrollExempt,
    ScrollConfig, ScrollIncrementDetails, ScrollIncrementType, ScrollPhysics, ScrollPlatform,
    ScrollViewKeyboardDismissBehavior,
};

use super::{trigger_drag, trigger_drag_start};
use bevy_ui_foundation::{ScrollContentWrapper, ScrollViewState};

use super::common::{scroll_test_app, test_app_with_ui, tick};

fn offset_y(app: &App, root: Entity) -> f32 {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
        .y
}

/// Sized root (300×200) with a 300×50 target absolutely placed at
/// content y=500, in a laid-out app.
fn sized_app_with_target() -> (App, Entity, Entity) {
    let mut app = test_app_with_ui();
    let root = {
        let mut view =
            ScrollView::vertical().extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0));
        view.style_mut().width = Val::Px(300.0);
        view.style_mut().height = Val::Px(200.0);
        let mut commands = app.world_mut().commands();
        let entity = view.spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    app.update();

    let wrapper = {
        let mut wrappers = app
            .world_mut()
            .query_filtered::<(Entity, &ChildOf), With<ScrollContentWrapper>>();
        wrappers
            .iter(app.world())
            .find_map(|(entity, child_of)| (child_of.parent() == root).then_some(entity))
            .expect("content wrapper")
    };
    let target = app
        .world_mut()
        .commands()
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(500.0),
                left: Val::Px(0.0),
                width: Val::Px(300.0),
                height: Val::Px(50.0),
                ..Node::default()
            },
            ChildOf(wrapper),
        ))
        .id();
    app.world_mut().flush();
    app.update();
    (app, root, target)
}

fn finish_animation(app: &mut App) {
    tick(app, 0.06);
    tick(app, 0.06);
}

#[test]
fn ensure_visible_alignments_place_target_rect() {
    // Flutter `ensureVisible` alignment (`scroll_position.dart:816-882`):
    // rect starts at content 500, size 50, viewport 200.
    for (alignment, expected) in [(0.0_f32, 500.0_f32), (0.5, 425.0), (1.0, 350.0)] {
        let (mut app, root, target) = sized_app_with_target();
        app.world_mut()
            .entity_mut(target)
            .insert(EnsureVisible::new(0.0, alignment));
        // First tick applies the request (the ensure system runs
        // after the scroll sync pass); the second advances halfway.
        tick(&mut app, 0.05);
        tick(&mut app, 0.05);
        let midway = offset_y(&app, root);
        assert!(
            midway > 0.0 && midway < expected,
            "alignment {alignment} animates (100ms), midway {midway}"
        );
        finish_animation(&mut app);
        assert!(
            (offset_y(&app, root) - expected).abs() < 1e-3,
            "alignment {alignment} lands at {expected}, got {}",
            offset_y(&app, root)
        );
        assert!(
            app.world().entity(target).get::<EnsureVisible>().is_none(),
            "request consumed"
        );
    }
}

#[test]
fn semantics_scroll_into_view_hint_bridges_to_ensure_visible() {
    // The a11y bridge (scroll-side): a `SemanticsScrollIntoView`
    // event targeted at the descendant reaches the root observer and
    // becomes an ensure-visible with the hint's alignment
    // (`TopEdge` → alignment_y 0 → offset 500).
    let (mut app, root, target) = sized_app_with_target();
    app.world_mut().commands().trigger(SemanticsScrollIntoView {
        entity: target,
        hint: Some(ScrollHint::TopEdge),
    });
    app.world_mut().flush();
    assert!(
        app.world().entity(target).get::<EnsureVisible>().is_some(),
        "global observer translated the event into a request"
    );
    finish_animation(&mut app);
    tick(&mut app, 0.06);
    assert!(
        (offset_y(&app, root) - 500.0).abs() < 1e-3,
        "hint alignment scrolls the target to the top, got {}",
        offset_y(&app, root)
    );
}

#[test]
fn ensure_visible_reduced_motion_snaps() {
    let (mut app, root, target) = sized_app_with_target();
    app.insert_resource(UiMotionConfig::new(true));
    app.world_mut()
        .entity_mut(target)
        .insert(EnsureVisible::centered());
    tick(&mut app, 0.016);
    tick(&mut app, 0.016);
    assert!(
        (offset_y(&app, root) - 425.0).abs() < 1e-3,
        "reduced motion snaps to the centered position, got {}",
        offset_y(&app, root)
    );
}

fn press_key(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear_just_pressed(key);
    finish_animation(app);
}

fn keyboard_app(focused: impl Fn(&mut App, Entity) -> Entity) -> (App, Entity) {
    let mut app = scroll_test_app();
    app.world_mut()
        .insert_resource(ButtonInput::<KeyCode>::default());
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let focus_target = focused(&mut app, root);
    app.world_mut()
        .insert_resource(InputFocus::from_entity(focus_target));
    (app, root)
}

#[test]
fn keyboard_arrows_page_home_end_scroll_focused_root() {
    // F-07 (`scrollable_helpers.dart:386-517`): line 50px, page 80% of
    // the 200px viewport (160px), Home/End to the extents.
    let (mut app, root) = keyboard_app(|_, root| root);

    press_key(&mut app, KeyCode::ArrowDown);
    assert!((offset_y(&app, root) - 50.0).abs() < 1e-3, "ArrowDown +50");

    press_key(&mut app, KeyCode::PageDown);
    assert!((offset_y(&app, root) - 210.0).abs() < 1e-3, "PageDown +160");

    press_key(&mut app, KeyCode::ArrowUp);
    assert!((offset_y(&app, root) - 160.0).abs() < 1e-3, "ArrowUp -50");

    press_key(&mut app, KeyCode::Home);
    assert!((offset_y(&app, root)).abs() < 1e-3, "Home to start");

    press_key(&mut app, KeyCode::End);
    assert!(
        (offset_y(&app, root) - 800.0).abs() < 1e-3,
        "End to max extent 1000-200"
    );
}

#[test]
fn keyboard_exempt_focused_child_keeps_its_keys() {
    // A text-field-like exempt subtree keeps arrow keys: focus inside
    // it must not scroll the ancestor view.
    let (mut app, root) = keyboard_app(|app, root| {
        app.world_mut()
            .commands()
            .spawn((KeyboardScrollExempt, ChildOf(root)))
            .id()
    });
    app.world_mut().flush();
    press_key(&mut app, KeyCode::ArrowDown);
    assert_eq!(offset_y(&app, root), 0.0, "exempt focus never scrolls");
}

#[test]
fn keyboard_without_focus_inside_root_does_not_scroll() {
    let mut app = scroll_test_app();
    app.world_mut()
        .insert_resource(ButtonInput::<KeyCode>::default());
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    // No InputFocus entity at all: keys are not stolen globally.
    press_key(&mut app, KeyCode::ArrowDown);
    assert_eq!(offset_y(&app, root), 0.0);
}

// ---------------------------------------------------------------------------
// WP-5 (found-scroll-sliver SCROLL-09/FEHL-09, re-audit S-09/S-10):
// shouldAcceptUserOffset gate, platform arrow modifiers, axis-matched
// directional increments, the increment calculator hook, the primary
// fallback, and keyboard dismissal on drag.
// ---------------------------------------------------------------------------

fn offset_x(app: &App, root: Entity) -> f32 {
    app.world()
        .entity(root)
        .get::<ScrollViewState>()
        .unwrap()
        .offset
        .x
}

fn press_chord(app: &mut App, modifier: KeyCode, trigger: KeyCode) {
    // Reset first: a plain `press` of an already-held trigger key
    // would not re-raise `just_pressed`. Clear the edge after the
    // frame (like `press_key`) so follow-up ticks cannot re-fire.
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(modifier);
        keys.press(trigger);
    }
    app.update();
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.clear_just_pressed(trigger);
        keys.clear_just_pressed(modifier);
        keys.release(modifier);
    }
    finish_animation(app);
}

/// Spawns `view` in a keyboard-ready app with focus on its root.
fn keyboard_view_app(view: ScrollView) -> (App, Entity) {
    let mut app = scroll_test_app();
    app.world_mut()
        .insert_resource(ButtonInput::<KeyCode>::default());
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = view.spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .insert_resource(InputFocus::from_entity(root));
    (app, root)
}

fn vertical_keyboard_view() -> ScrollView {
    ScrollView::vertical().extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
}

#[test]
fn keyboard_never_scrollable_and_fits_content_views_do_not_move() {
    // SCROLL-09: `shouldAcceptUserOffset` gates keyboard scrolling
    // (`scrollable_helpers.dart:503-507`). NeverScrollable refuses
    // every intent, including the Home/End extension.
    let (mut app, root) =
        keyboard_view_app(vertical_keyboard_view().physics(ScrollPhysics::NeverScrollable));
    for key in [
        KeyCode::ArrowDown,
        KeyCode::PageDown,
        KeyCode::End,
        KeyCode::ArrowUp,
    ] {
        press_key(&mut app, key);
        assert_eq!(offset_y(&app, root), 0.0, "NeverScrollable ignores {key:?}");
    }

    // Measured fits-content (max offset 0 at pixels 0): refused too.
    let fits = || ScrollView::vertical().extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 200.0));
    let (mut app, root) = keyboard_view_app(fits());
    press_key(&mut app, KeyCode::ArrowDown);
    assert_eq!(offset_y(&app, root), 0.0, "fits-content refuses arrows");
    press_key(&mut app, KeyCode::PageDown);
    assert_eq!(offset_y(&app, root), 0.0, "fits-content refuses pages");

    // Always-scrollable fits-content accepts again (Flutter's
    // AlwaysScrollable `shouldAcceptUserOffset`). Acceptance is
    // observable through the increment calculator: the gate runs
    // before the step is sized, so a refused view never calls it
    // (the resting offset itself settles back to 0 under clamping
    // either way, since the legal range is a single point).
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let calls = Arc::new(AtomicUsize::new(0));
    let counting = |calls: Arc<AtomicUsize>| {
        move |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            50.0
        }
    };
    let (mut app, _root) =
        keyboard_view_app(fits().keyboard_increment_calculator(counting(Arc::clone(&calls))));
    press_key(&mut app, KeyCode::ArrowDown);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        0,
        "fits-content gate refuses before sizing the step"
    );
    let (mut app, _root) = keyboard_view_app(
        fits()
            .always_scrollable(true)
            .keyboard_increment_calculator(counting(Arc::clone(&calls))),
    );
    press_key(&mut app, KeyCode::ArrowDown);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "always-scrollable fits-content accepts and sizes the step"
    );
}

#[test]
fn keyboard_page_and_cross_axis_intents_need_matching_axis() {
    // `getDirectionalIncrement` zeroes axis-mismatched intents
    // (`scrollable_helpers.dart:452-460`): PageDown on a horizontal
    // (or ArrowDown cross-axis) view does nothing.
    let (mut app, root) = keyboard_view_app(
        ScrollView::horizontal().extents(Vec2::new(200.0, 300.0), Vec2::new(1_000.0, 300.0)),
    );
    press_key(&mut app, KeyCode::PageDown);
    assert_eq!(offset_x(&app, root), 0.0, "PageDown ignored horizontally");
    press_key(&mut app, KeyCode::ArrowDown);
    assert_eq!(offset_x(&app, root), 0.0, "ArrowDown ignored horizontally");
    press_key(&mut app, KeyCode::ArrowRight);
    assert!(
        (offset_x(&app, root) - 50.0).abs() < 1e-3,
        "ArrowRight steps +50x, got {}",
        offset_x(&app, root)
    );
    press_key(&mut app, KeyCode::PageDown);
    assert!(
        (offset_x(&app, root) - 50.0).abs() < 1e-3,
        "PageDown still ignored after moving, got {}",
        offset_x(&app, root)
    );
}

#[test]
fn keyboard_arrows_require_the_platform_modifier() {
    // S-09 / WP-5: Flutter desktop shortcuts (`app.dart:1294-1313`)
    // bind arrows to Ctrl+arrows (Windows here), plain arrows to
    // focus traversal; PageUp/PageDown stay plain. macOS uses Meta
    // (`app.dart:1367-1395`).
    let (mut app, root) = keyboard_view_app(
        vertical_keyboard_view().scroll_config(ScrollConfig::platform(ScrollPlatform::Windows)),
    );
    press_key(&mut app, KeyCode::ArrowDown);
    assert_eq!(offset_y(&app, root), 0.0, "plain ArrowDown is traversal");
    press_chord(&mut app, KeyCode::ControlLeft, KeyCode::ArrowDown);
    assert!(
        (offset_y(&app, root) - 50.0).abs() < 1e-3,
        "Ctrl+ArrowDown scrolls +50, got {}",
        offset_y(&app, root)
    );
    press_key(&mut app, KeyCode::PageDown);
    assert!(
        (offset_y(&app, root) - 210.0).abs() < 1e-3,
        "plain PageDown scrolls +160 (no modifier), got {}",
        offset_y(&app, root)
    );
    press_key(&mut app, KeyCode::Home);
    assert!(
        (offset_y(&app, root) - 210.0).abs() < 1e-3,
        "plain Home does not scroll on Windows"
    );
    press_chord(&mut app, KeyCode::ControlLeft, KeyCode::Home);
    assert_eq!(offset_y(&app, root), 0.0, "Ctrl+Home goes to start");

    let (mut app, root) = keyboard_view_app(
        vertical_keyboard_view().scroll_config(ScrollConfig::platform(ScrollPlatform::MacOs)),
    );
    press_chord(&mut app, KeyCode::ControlLeft, KeyCode::ArrowDown);
    assert_eq!(offset_y(&app, root), 0.0, "Ctrl is not the macOS modifier");
    press_chord(&mut app, KeyCode::SuperRight, KeyCode::ArrowDown);
    assert!(
        (offset_y(&app, root) - 50.0).abs() < 1e-3,
        "Meta+ArrowDown scrolls on macOS, got {}",
        offset_y(&app, root)
    );
}

#[test]
fn keyboard_increment_calculator_overrides_step_sizes() {
    // SCROLL-09: `Scrollable.incrementCalculator` replaces the
    // 50 px / 80 % defaults (`scrollable_helpers.dart:439-450`).
    let (mut app, root) =
        keyboard_view_app(vertical_keyboard_view().keyboard_increment_calculator(
            |details: ScrollIncrementDetails| match details.increment_type {
                ScrollIncrementType::Line => 25.0,
                ScrollIncrementType::Page => 0.5 * details.metrics.viewport.y,
                _ => 0.0,
            },
        ));
    press_key(&mut app, KeyCode::ArrowDown);
    assert!(
        (offset_y(&app, root) - 25.0).abs() < 1e-3,
        "calculator line step 25, got {}",
        offset_y(&app, root)
    );
    press_key(&mut app, KeyCode::PageDown);
    assert!(
        (offset_y(&app, root) - 125.0).abs() < 1e-3,
        "calculator page step is 50% of the 200px viewport, got {}",
        offset_y(&app, root)
    );

    // The component also works when inserted on the live root.
    let (mut app, root) = keyboard_view_app(vertical_keyboard_view());
    app.world_mut()
        .entity_mut(root)
        .insert(KeyboardIncrementCalculator::new(|_| 10.0));
    press_key(&mut app, KeyCode::ArrowDown);
    assert!(
        (offset_y(&app, root) - 10.0).abs() < 1e-3,
        "live-inserted calculator steps 10, got {}",
        offset_y(&app, root)
    );
}

#[test]
fn keyboard_primary_fallback_without_focused_scroll_root() {
    // S-10: with no scroll root enclosing the focus, the
    // PrimaryScrollController fallback drives its single view
    // (`scrollable_helpers.dart:419-421,464-497`).
    let (mut app, root) = keyboard_view_app(vertical_keyboard_view());
    app.world_mut().insert_resource(InputFocus::default());
    app.world_mut()
        .insert_resource(PrimaryScrollController::entity(root));
    press_key(&mut app, KeyCode::ArrowDown);
    assert!(
        (offset_y(&app, root) - 50.0).abs() < 1e-3,
        "primary fallback scrolls without focus, got {}",
        offset_y(&app, root)
    );

    // Focus on an unrelated entity: still the primary fallback.
    let (mut app, root) = keyboard_view_app(vertical_keyboard_view());
    let outside = app.world_mut().spawn_empty().id();
    app.world_mut()
        .insert_resource(InputFocus::from_entity(outside));
    app.world_mut()
        .insert_resource(PrimaryScrollController::entity(root));
    press_key(&mut app, KeyCode::ArrowDown);
    assert!(
        (offset_y(&app, root) - 50.0).abs() < 1e-3,
        "focus outside any root falls back to primary, got {}",
        offset_y(&app, root)
    );

    // Exempt focus owns the keys even against the primary fallback.
    let (mut app, root) = keyboard_view_app(vertical_keyboard_view());
    let exempt = app.world_mut().spawn(KeyboardScrollExempt).id();
    app.world_mut()
        .insert_resource(InputFocus::from_entity(exempt));
    app.world_mut()
        .insert_resource(PrimaryScrollController::entity(root));
    press_key(&mut app, KeyCode::ArrowDown);
    assert_eq!(
        offset_y(&app, root),
        0.0,
        "exempt focus blocks the fallback"
    );
}

#[test]
fn keyboard_primary_fallback_requires_exactly_one_client() {
    // Flutter asserts a single attached position for the primary
    // ScrollAction; more than one client means no scroll at all.
    let mut app = scroll_test_app();
    app.world_mut()
        .insert_resource(ButtonInput::<KeyCode>::default());
    let spawn = |app: &mut App| {
        let mut commands = app.world_mut().commands();
        let entity = vertical_keyboard_view()
            .controller("wp5-shared")
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let first = spawn(&mut app);
    let second = spawn(&mut app);
    app.world_mut()
        .insert_resource(PrimaryScrollController::controller("wp5-shared"));
    app.update();
    app.update();
    press_key(&mut app, KeyCode::ArrowDown);
    assert_eq!(
        offset_y(&app, first),
        0.0,
        "multi-client primary: first stays"
    );
    assert_eq!(
        offset_y(&app, second),
        0.0,
        "multi-client primary: second stays"
    );

    // A focused root always wins over the primary target.
    let (mut app, focused_root) = keyboard_view_app(vertical_keyboard_view());
    let mut commands = app.world_mut().commands();
    let primary_root = vertical_keyboard_view().spawn_into(&mut commands, None);
    app.world_mut().flush();
    app.world_mut()
        .insert_resource(PrimaryScrollController::entity(primary_root));
    press_key(&mut app, KeyCode::ArrowDown);
    assert!(
        (offset_y(&app, focused_root) - 50.0).abs() < 1e-3,
        "focused root scrolls, got {}",
        offset_y(&app, focused_root)
    );
    assert_eq!(offset_y(&app, primary_root), 0.0, "primary untouched");
}

#[test]
fn keyboard_primary_fallback_uses_nearest_ancestor_component() {
    // WP-24-8/SCROLL-04: Flutter's `ScrollAction.invoke` resolves
    // `PrimaryScrollController.maybeOf(context)`
    // (`primary_scroll_controller.dart:145-152`,
    // `scrollable_helpers.dart:465-497`) — the nearest ancestor
    // primary shadows the app-wide one.
    let mut app = scroll_test_app();
    app.world_mut()
        .insert_resource(ButtonInput::<KeyCode>::default());
    let spawn_root = |app: &mut App| {
        let mut commands = app.world_mut().commands();
        let entity = vertical_keyboard_view().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let pane_root = spawn_root(&mut app);
    let global_root = spawn_root(&mut app);
    let pane = app
        .world_mut()
        .spawn(PrimaryScrollControllerComponent::entity(pane_root))
        .id();
    let focused = {
        let mut commands = app.world_mut().commands();
        let entity = commands.spawn(ChildOf(pane)).id();
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .insert_resource(InputFocus::from_entity(focused));
    app.world_mut()
        .insert_resource(PrimaryScrollController::entity(global_root));
    press_key(&mut app, KeyCode::ArrowDown);
    assert!(
        (offset_y(&app, pane_root) - 50.0).abs() < 1e-3,
        "nearest ancestor primary drives its view, got {}",
        offset_y(&app, pane_root)
    );
    assert_eq!(offset_y(&app, global_root), 0.0, "global primary shadowed");

    // A nearer pane wins over the farther one.
    let inner_root = spawn_root(&mut app);
    let inner = app
        .world_mut()
        .spawn((
            PrimaryScrollControllerComponent::entity(inner_root),
            ChildOf(pane),
        ))
        .id();
    let focused_inner = {
        let mut commands = app.world_mut().commands();
        let entity = commands.spawn(ChildOf(inner)).id();
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .insert_resource(InputFocus::from_entity(focused_inner));
    // `press_key` only clears `just_pressed`; release the held key so
    // the second press registers as a fresh edge.
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::ArrowDown);
    press_key(&mut app, KeyCode::ArrowDown);
    assert!(
        (offset_y(&app, inner_root) - 50.0).abs() < 1e-3,
        "inner ancestor primary wins, got {}",
        offset_y(&app, inner_root)
    );
    assert!(
        (offset_y(&app, pane_root) - 50.0).abs() < 1e-3,
        "outer primary not driven again, got {}",
        offset_y(&app, pane_root)
    );

    // An empty ancestor primary (Flutter's `.none` analogue) shadows
    // the global resource wholesale: no fallthrough, no scroll.
    let (mut app, global_root) = keyboard_view_app(vertical_keyboard_view());
    let pane = app
        .world_mut()
        .spawn(PrimaryScrollControllerComponent::new(
            PrimaryScrollController::new(),
        ))
        .id();
    let focused = {
        let mut commands = app.world_mut().commands();
        let entity = commands.spawn(ChildOf(pane)).id();
        app.world_mut().flush();
        entity
    };
    app.world_mut()
        .insert_resource(InputFocus::from_entity(focused));
    app.world_mut()
        .insert_resource(PrimaryScrollController::entity(global_root));
    press_key(&mut app, KeyCode::ArrowDown);
    assert_eq!(
        offset_y(&app, global_root),
        0.0,
        "empty ancestor primary blocks the global fallback"
    );
}

fn drag_starts_scrolling(app: &mut App, root: Entity) {
    trigger_drag_start(app, root);
    // Mouse slop is 1 px: a 30 px travel breaks it and applies.
    trigger_drag(app, root, Vec2::new(0.0, -30.0), Vec2::new(0.0, -30.0));
}

#[test]
fn keyboard_dismiss_on_drag_clears_input_focus_only() {
    // FEHL-09: `onDrag` dismisses the keyboard when a drag starts
    // scrolling (`scroll_view.dart:550-560`); `manual` (default)
    // never touches focus. Only the Bevy `InputFocus` authority is
    // written.
    let (mut app, root) = keyboard_view_app(
        vertical_keyboard_view()
            .keyboard_dismiss_behavior(ScrollViewKeyboardDismissBehavior::OnDrag),
    );
    assert_eq!(
        app.world()
            .entity(root)
            .get::<ScrollConfig>()
            .unwrap()
            .keyboard_dismiss_behavior,
        ScrollViewKeyboardDismissBehavior::OnDrag,
        "builder stamps the dismiss behavior onto the config"
    );
    drag_starts_scrolling(&mut app, root);
    assert!(
        app.world().resource::<InputFocus>().get().is_none(),
        "OnDrag clears InputFocus at scroll start"
    );

    let (mut app, root) = keyboard_view_app(
        vertical_keyboard_view().scroll_config(
            ScrollConfig::default()
                .with_keyboard_dismiss_behavior(ScrollViewKeyboardDismissBehavior::Manual),
        ),
    );
    drag_starts_scrolling(&mut app, root);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(root),
        "Manual keeps InputFocus"
    );

    // Exempt focus (a text field inside the view) is respected.
    let (mut app, root) = keyboard_view_app(
        vertical_keyboard_view()
            .keyboard_dismiss_behavior(ScrollViewKeyboardDismissBehavior::OnDrag),
    );
    let field = app
        .world_mut()
        .commands()
        .spawn((KeyboardScrollExempt, ChildOf(root)))
        .id();
    app.world_mut().flush();
    app.world_mut()
        .insert_resource(InputFocus::from_entity(field));
    drag_starts_scrolling(&mut app, root);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(field),
        "exempt focus is never dismissed by a drag"
    );
}

#[test]
fn scroll_root_accessibility_node_mirrors_offset_and_extents() {
    // F-06: the root carries a ScrollView-role AccessKit node whose
    // scroll_y/min/max mirror the state.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    let node = app.world().entity(root).get::<AccessibilityNode>().unwrap();
    assert_eq!(node.0.role(), Role::ScrollView);
    assert_eq!(node.0.scroll_y(), Some(0.0));
    assert_eq!(node.0.scroll_y_max(), Some(800.0));

    let _ = app
        .world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .unwrap()
        .jump_to(Vec2::new(0.0, 120.0));
    app.update();
    let node = app.world().entity(root).get::<AccessibilityNode>().unwrap();
    assert_eq!(
        node.0.scroll_y(),
        Some(120.0),
        "offset mirrors to AccessKit"
    );
}

/// Outer 300×200 viewport / 1000px content with an inner 300×200
/// viewport / 1000px content absolutely placed at outer-content
/// y=400, and a 300×50 target at inner-content y=500. Both roots
/// start at offset 0.
fn nested_app_with_target() -> (App, Entity, Entity, Entity) {
    let mut app = test_app_with_ui();
    let outer = {
        let mut view =
            ScrollView::vertical().extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0));
        view.style_mut().width = Val::Px(300.0);
        view.style_mut().height = Val::Px(200.0);
        let mut commands = app.world_mut().commands();
        let entity = view.spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    app.update();
    let outer_wrapper = {
        let mut wrappers = app
            .world_mut()
            .query_filtered::<(Entity, &ChildOf), With<ScrollContentWrapper>>();
        wrappers
            .iter(app.world())
            .find_map(|(entity, child_of)| (child_of.parent() == outer).then_some(entity))
            .expect("outer content wrapper")
    };
    let inner = {
        let mut view =
            ScrollView::vertical().extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 1_000.0));
        view.style_mut().width = Val::Px(300.0);
        view.style_mut().height = Val::Px(200.0);
        view.style_mut().position_type = PositionType::Absolute;
        view.style_mut().top = Val::Px(400.0);
        view.style_mut().left = Val::Px(0.0);
        let mut commands = app.world_mut().commands();
        let entity = view.spawn_into(&mut commands, Some(outer_wrapper));
        app.world_mut().flush();
        entity
    };
    app.update();
    app.update();
    let inner_wrapper = {
        let mut wrappers = app
            .world_mut()
            .query_filtered::<(Entity, &ChildOf), With<ScrollContentWrapper>>();
        wrappers
            .iter(app.world())
            .find_map(|(entity, child_of)| (child_of.parent() == inner).then_some(entity))
            .expect("inner content wrapper")
    };
    let target = app
        .world_mut()
        .commands()
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(500.0),
                left: Val::Px(0.0),
                width: Val::Px(300.0),
                height: Val::Px(50.0),
                ..Node::default()
            },
            ChildOf(inner_wrapper),
        ))
        .id();
    app.world_mut().flush();
    app.update();
    app.update();
    (app, outer, inner, target)
}

#[test]
fn ensure_visible_drives_the_whole_ancestor_chain() {
    // WP-6/SCROLL-10: Flutter's `Scrollable.ensureVisible` walks
    // every enclosing scrollable (`scrollable.dart:509-524`).
    // Explicit alignment 0: the inner root lands at its rect
    // start (500) and the outer root at the inner viewport's
    // start in outer content (400) — the position where the
    // inner-revealed target sits at the outer viewport's top.
    // (Resolving the outer root against the pre-scroll painted
    // position would land it at the target's painted start, 900,
    // clamped to the 800 max — the intersection propagation in
    // `ensure_visible.rs` exists to avoid exactly that.)
    let (mut app, outer, inner, target) = nested_app_with_target();
    app.world_mut()
        .entity_mut(target)
        .insert(EnsureVisible::flutter_default());
    tick(&mut app, 0.016);
    assert!(
        (offset_y(&app, inner) - 500.0).abs() < 1e-3,
        "inner root reveals its rect start, got {}",
        offset_y(&app, inner)
    );
    assert!(
        (offset_y(&app, outer) - 400.0).abs() < 1e-3,
        "outer root follows the revealed rect, got {}",
        offset_y(&app, outer)
    );
    assert!(
        app.world().entity(target).get::<EnsureVisible>().is_none(),
        "request consumed after the whole chain ran"
    );
}

#[test]
fn ensure_visible_zero_duration_jumps_without_animating() {
    // WP-6: `flutter_default()` carries Flutter's zero duration
    // (`scroll_position.dart:876-879` ⇒ `jumpTo`) — the offset is
    // final after the single frame that applies the request,
    // while a custom 300 ms duration is still at the start after
    // that frame and only lands once its time passes.
    let (mut app, root, target) = sized_app_with_target();
    app.world_mut()
        .entity_mut(target)
        .insert(EnsureVisible::new(0.0, 0.0).duration_secs(0.3));
    tick(&mut app, 0.016);
    assert_eq!(
        offset_y(&app, root),
        0.0,
        "300 ms request has not landed after one frame"
    );
    tick(&mut app, 0.16);
    tick(&mut app, 0.16);
    assert!(
        (offset_y(&app, root) - 500.0).abs() < 1e-3,
        "300 ms request lands at alignment 0 (500), got {}",
        offset_y(&app, root)
    );

    let (mut app, root, target) = sized_app_with_target();
    app.world_mut()
        .entity_mut(target)
        .insert(EnsureVisible::flutter_default());
    tick(&mut app, 0.016);
    assert!(
        (offset_y(&app, root) - 500.0).abs() < 1e-3,
        "zero-duration default jumps in the applying frame, got {}",
        offset_y(&app, root)
    );
}

#[test]
fn ensure_visible_scales_global_deltas_by_the_inverse_scale_factor() {
    // SCROLL-11 at DPR 2: after layout at DPR 1, double the
    // physical sizes/centres of root and target and halve the
    // inverse scale factor — exactly what a DPR-2 layout pass
    // reports (600×400 physical root, 0.5 inverse). The logical
    // geometry is unchanged (rect at content 500), so alignment 0
    // must still land at 500; the pre-fix unscaled delta landed
    // at 925, clamped to the 800 max.
    let (mut app, root, target) = sized_app_with_target();
    for entity in [root, target] {
        let translation = app
            .world()
            .entity(entity)
            .get::<UiGlobalTransform>()
            .unwrap()
            .translation
            * 2.0;
        let mut entity_mut = app.world_mut().entity_mut(entity);
        let mut computed = entity_mut.get_mut::<ComputedNode>().unwrap();
        computed.size *= 2.0;
        computed.inverse_scale_factor = 0.5;
        entity_mut.insert(UiGlobalTransform::from_translation(translation));
    }
    app.world_mut()
        .entity_mut(target)
        .insert(EnsureVisible::new(0.0, 0.0).duration_secs(0.0));
    tick(&mut app, 0.016);
    assert!(
        (offset_y(&app, root) - 500.0).abs() < 1e-3,
        "DPR-2 delta halves to the logical 500, got {}",
        offset_y(&app, root)
    );
}

#[test]
fn ensure_visible_keep_visible_policies_scroll_one_direction_only() {
    // S-15 / Flutter `scroll_position.dart:844-870` on the
    // standard geometry (rect 500..550, viewport 200): start
    // policy never scrolls forward, end policy never scrolls
    // back.
    for (policy, initial, expected) in [
        (EnsureVisibleAlignmentPolicy::KeepVisibleAtStart, 0.0, 0.0),
        (
            EnsureVisibleAlignmentPolicy::KeepVisibleAtStart,
            600.0,
            500.0,
        ),
        (EnsureVisibleAlignmentPolicy::KeepVisibleAtEnd, 0.0, 350.0),
        (EnsureVisibleAlignmentPolicy::KeepVisibleAtEnd, 600.0, 600.0),
    ] {
        let (mut app, root, target) = sized_app_with_target();
        if initial != 0.0 {
            // Match the wrapper's laid-out height to the pinned
            // 1000px content (as the axis-direction ensure-visible
            // test does): Bevy's layout clamps the painted
            // `ScrollPosition` against the real content bottom,
            // which would otherwise paint the 600 offset at the
            // 350 the absolute target alone gives it.
            let wrapper = {
                let mut wrappers = app
                    .world_mut()
                    .query_filtered::<(Entity, &ChildOf), With<ScrollContentWrapper>>();
                wrappers
                    .iter(app.world())
                    .find_map(|(entity, child_of)| (child_of.parent() == root).then_some(entity))
                    .expect("content wrapper")
            };
            app.world_mut()
                .entity_mut(wrapper)
                .get_mut::<Node>()
                .unwrap()
                .height = Val::Px(1_000.0);
            app.world_mut()
                .entity_mut(root)
                .get_mut::<ScrollViewState>()
                .unwrap()
                .offset = Vec2::new(0.0, initial);
            app.update();
            app.update();
        }
        app.world_mut().entity_mut(target).insert(
            EnsureVisible::new(0.0, 0.0)
                .alignment_policy(policy)
                .duration_secs(0.0),
        );
        tick(&mut app, 0.016);
        assert!(
            (offset_y(&app, root) - expected).abs() < 1e-3,
            "{policy:?} from {initial} lands at {expected}, got {}",
            offset_y(&app, root)
        );
    }
}

#[test]
fn ensure_visible_target_rect_reveals_only_the_named_fraction() {
    // S-15: revealing the target's bottom half (origin y 0.5,
    // size y 0.5 of the 500..550 rect, i.e. 525..550) at
    // alignment 0 lands at 525, not at the whole-target 500.
    let (mut app, root, target) = sized_app_with_target();
    app.world_mut().entity_mut(target).insert(
        EnsureVisible::new(0.0, 0.0)
            .duration_secs(0.0)
            .target_rect(Vec2::new(0.0, 0.5), Vec2::new(1.0, 0.5)),
    );
    tick(&mut app, 0.016);
    assert!(
        (offset_y(&app, root) - 525.0).abs() < 1e-3,
        "sub-rect start 525, got {}",
        offset_y(&app, root)
    );
    // The builder's curve/duration plumbing is covered by the
    // timing test above; assert the stored curve rides along.
    assert_eq!(
        EnsureVisible::new(0.0, 0.0)
            .curve(EasingCurve::Linear)
            .curve,
        EasingCurve::Linear
    );
}

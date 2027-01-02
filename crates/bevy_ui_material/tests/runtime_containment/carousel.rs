use super::common::{
    children_of, close_enough, hit_data, keyboard_input, pointer, spawn_ui_frame, test_app,
    test_app_with_keyboard, test_app_with_step,
};

use super::{click_pointer, settle_frames, translation_percent};

use bevy::app::App;
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};

use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};

use bevy::picking::pointer::PointerButton;
use bevy::prelude::Vec2;

use bevy::ui::{FlexDirection, Node, Overflow, Val};
use bevy::ui_widgets::Button;
use bevy_ui_foundation::{ScrollAxis, ScrollViewState};

use bevy_ui_material::components::containment::sheets_carousel::CAROUSEL_ANIMATE_TO_ITEM_SECS;

use bevy_ui_material::components::containment::{
    Md3Carousel, Md3CarouselItemIndex, Md3CarouselLayout, Md3CarouselState,
};

use bevy_ui_material::core::a11y::Md3FocusRing;

use bevy_ui_material::{Md3InteractionState, Md3RippleState, Md3StateLayerFade};

/// Returns the rendered carousel offset from the foundation scroll state.
///
/// WP-2/A-16: the rendered offset lives on `ScrollViewState` (driven by
/// the page animations); `Md3ScrollViewport` is only the host-desired
/// input and is no longer mirrored to the rendered position, so tests
/// read the live state here.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the carousel_wp21_2 sibling test module in this test crate"
)]
pub(crate) fn carousel_rendered_offset(app: &App, carousel: Entity) -> f32 {
    app.world()
        .get::<ScrollViewState>(carousel)
        .expect("carousel scroll view state")
        .offset
        .x
}

/// Surface button inside one item slot (WP-28-1/F38: the slot
/// wrapper carries the index and the extent; the painted,
/// focusable, tappable surface is its only child).
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the carousel_wp21_2 sibling test module in this test crate"
)]
pub(crate) fn carousel_surface(app: &App, slot: Entity) -> Entity {
    children_of(app, slot)[0]
}

/// Surface buttons of every indexed item slot, in child order
/// (spacers carry no index and drop out).
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the carousel_wp21_2 sibling test module in this test crate"
)]
pub(crate) fn carousel_surfaces(app: &App, carousel: Entity) -> Vec<Entity> {
    children_of(app, carousel)
        .into_iter()
        .filter(|child| app.world().get::<Md3CarouselItemIndex>(*child).is_some())
        .map(|slot| carousel_surface(app, slot))
        .collect()
}

#[test]
fn carousel_gap_keeps_paging_and_extent_aligned() {
    // A gapped carousel steps by `extent + gap`; `max_scroll` must include the
    // gaps so the last item is reachable.
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .gap(8.0)
            .active_index(2)
            .spawn(parent, theme)
    });
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(state.gap_dp, 8.0);
    assert_eq!(state.item_pitch(1_000.0), 408.0);
    assert_eq!(state.content_width(1_000.0), 2_032.0);
    assert_eq!(state.max_scroll(1_000.0), 1_032.0);
    assert_eq!(state.offset_for_index(2, 1_000.0), 816.0);
    // The spawn path starts at the active item instead of always at zero.
    assert_eq!(state.scroll_offset, state.offset_for_index(2, 360.0));
    assert_eq!(
        app.world()
            .get::<bevy_ui_material::Md3ScrollViewport>(carousel)
            .expect("carousel viewport")
            .offset,
        Vec2::new(state.scroll_offset, 0.0)
    );

    // Snapping lands on the item pitch, not the bare extent. The
    // spawn now defaults to Flutter's `itemSnapping=false`, so this
    // snap-path assertion opts in explicitly.
    let mut snapped = state;
    snapped.snap = true;
    snapped.scroll_offset = 900.0;
    snapped.snap_to_nearest(1_000.0);
    assert_eq!(snapped.scroll_offset, 816.0);
}

#[test]
fn carousel_set_active_clamps_to_item_bounds_and_snaps_offsets() {
    // `set_active` clamps the index to `item_count - 1` and resolves the scroll
    // offset with `offset_for_index`, clamped to the legal scroll range
    // (`sheets_carousel.rs:1164-1196`). The spawn path clamps too
    // (`sheets_carousel.rs:1315-1322`). M3 carousels page between items.
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .gap(8.0)
            .items(5)
            .active_index(9)
            .spawn(parent, theme)
    });
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(state.active_index, 4, "spawn clamps the initial index");
    assert_eq!(state.item_count, 5);
    assert!(
        !state.snap,
        "Flutter itemSnapping=false is the default (carousel.dart:142)"
    );

    let mut state = state;
    // MultiBrowse items are 40 % of the viewport (`sheets_carousel.rs:1044-1051`).
    assert_eq!(state.item_extent(1_000.0), 400.0);
    // 5 items of 400 dp plus the 4 default 8 dp gaps.
    assert_eq!(state.max_scroll(1_000.0), 1_032.0);

    state.set_active(2, 1_000.0);
    assert_eq!(state.active_index, 2);
    assert_eq!(state.scroll_offset, 816.0);

    state.set_active(usize::MAX, 1_000.0);
    assert_eq!(state.active_index, 4);
    assert_eq!(state.scroll_offset, 1_032.0, "clamped to max_scroll");

    state.set_active(0, 1_000.0);
    assert_eq!(state.active_index, 0);
    assert_eq!(state.scroll_offset, 0.0);

    // The state round-trips through the ECS component.
    app.world_mut().entity_mut(carousel).insert(state);
    let stored = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(stored.active_index, 0);
    assert_eq!(stored.scroll_offset, 0.0);

    // An empty carousel now clamps `set_active` to 0 instead of accepting an
    // out-of-range index.
    let empty = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .gap(8.0)
            .items(0)
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world()
            .get::<Md3CarouselState>(empty)
            .expect("carousel state")
            .active_index,
        0
    );
    let mut empty_state = *app
        .world()
        .get::<Md3CarouselState>(empty)
        .expect("carousel state");
    empty_state.set_active(3, 1_000.0);
    assert_eq!(empty_state.active_index, 0);
    assert_eq!(empty_state.scroll_offset, 0.0);
}

#[test]
fn carousel_snapping_clamping_and_centered_layout_follow_the_state_machine() {
    // `snap_to_nearest` rounds to the closest item boundary and clamps to the
    // legal range; `clamp_scroll` enforces `0..=max_scroll`; disabling `snap`
    // turns snapping into a no-op (`sheets_carousel.rs:1198-1216`). The
    // centre-aligned hero reserves a leading half-gap so item 0 starts at 0 and
    // item 1 starts at `extent - leading` (`sheets_carousel.rs:1171-1186`).
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::FullScreen)
            .gap(8.0)
            .items(5)
            .spawn(parent, theme)
    });
    let mut state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");

    // FullScreen items are one viewport wide; "next"/"previous" is expressed
    // with `set_active` because the crate exposes no dedicated paging method.
    state.set_active(1, 720.0);
    assert_eq!(state.active_index, 1);
    assert_eq!(state.scroll_offset, 728.0);
    state.set_active(2, 720.0);
    assert_eq!(state.active_index, 2);
    assert_eq!(state.scroll_offset, 1_456.0);

    let multi = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse).gap(8.0)
            .items(5)
            // Snap-path assertions below opt in (Flutter default off).
            .snap(true)
            .spawn(parent, theme)
    });
    let mut snap_state = *app
        .world()
        .get::<Md3CarouselState>(multi)
        .expect("carousel state");
    snap_state.scroll_offset = 250.0;
    snap_state.snap_to_nearest(1_000.0);
    assert_eq!(
        snap_state.scroll_offset, 408.0,
        "rounds to the nearest item pitch"
    );

    snap_state.scroll_offset = 900.0;
    snap_state.snap_to_nearest(1_000.0);
    assert_eq!(snap_state.scroll_offset, 816.0);

    snap_state.scroll_offset = 9_999.0;
    snap_state.snap_to_nearest(1_000.0);
    assert_eq!(snap_state.scroll_offset, 1_032.0, "clamped to max_scroll");

    snap_state.scroll_offset = -25.0;
    snap_state.clamp_scroll(1_000.0);
    assert_eq!(snap_state.scroll_offset, 0.0);

    snap_state.scroll_offset = 250.0;
    snap_state.snap = false;
    snap_state.snap_to_nearest(1_000.0);
    assert_eq!(
        snap_state.scroll_offset, 250.0,
        "snap=false leaves the offset"
    );

    let centered = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::CenterAlignedHero)
            .gap(8.0)
            .items(3)
            .spawn(parent, theme)
    });
    let centered_state = *app
        .world()
        .get::<Md3CarouselState>(centered)
        .expect("carousel state");
    assert_eq!(centered_state.offset_for_index(0, 1_000.0), 0.0);
    assert_eq!(centered_state.offset_for_index(1, 1_000.0), 558.0);
    // A centred item has no shift; at scroll 0 item 1's centre is one full
    // pitch (708 dp = 700 dp extent + 8 dp gap) plus half an extent away from
    // the viewport origin, so the shift is (500 - 1058) * 0.2.
    let mut centered_scrolled = centered_state;
    centered_scrolled.scroll_offset = centered_scrolled.offset_for_index(1, 1_000.0);
    assert_eq!(centered_scrolled.parallax_shift(1, 1_000.0), 0.0);
    assert!(
        close_enough(centered_state.parallax_shift(1, 1_000.0), -111.6, 1e-3),
        "(viewport_center - item_center) * 0.2 at scroll 0, got {}",
        centered_state.parallax_shift(1, 1_000.0)
    );
    // MultiBrowse disables parallax entirely (`sheets_carousel.rs:1068-1083`).
    assert_eq!(snap_state.parallax_shift(1, 1_000.0), 0.0);
}

#[test]
fn carousel_drags_move_state_and_scroll_viewport_together() {
    // `Md3Carousel::spawn` inserts an `Md3ScrollViewport` whose content width
    // is `items * extent + gaps` (`sheets_carousel.rs:1331-1362`). The state
    // hook and the pointer observers keep the state machine and the viewport
    // in sync instead of letting them drift. A 100 ms manual
    // step keeps the single-event drag velocity (260 dp / 0.1 s = 2600 dp/s)
    // in the fling-bias range used below.
    let mut app = test_app_with_step(Duration::from_millis(100));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse).gap(8.0)
            .items(5)
            // The release below asserts the Flutter snap settle, so
            // this spawn opts into snapping (default is off).
            .snap(true)
            .spawn(parent, theme)
    });
    let viewport = *app
        .world()
        .get::<bevy_ui_material::Md3ScrollViewport>(carousel)
        .expect("carousel scroll viewport");
    assert_eq!(viewport.offset, Vec2::ZERO);
    // 5 * (40 % of 360 dp) + 4 * 8 dp gap = 752 dp
    // (`sheets_carousel.rs:1331-1334`).
    assert_eq!(viewport.content_size.x, 752.0);

    // Assigning a new state (the host pattern) mirrors its scroll offset into
    // the viewport through the component hook.
    let mut state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    state.set_active(2, 360.0);
    assert_eq!(state.active_index, 2);
    assert_eq!(state.scroll_offset, 304.0);
    app.world_mut().entity_mut(carousel).insert(state);
    app.update();
    assert_eq!(
        app.world()
            .get::<bevy_ui_material::Md3ScrollViewport>(carousel)
            .expect("carousel scroll viewport")
            .offset,
        Vec2::new(304.0, 0.0),
        "the state hook moves the scroll viewport"
    );

    // A pointer drag on an item bubbles to the carousel and updates both
    // layers; releasing past half a page commits to the next page (with the
    // fling bias) and animates to the snap target instead of jumping.
    let item = children_of(&app, carousel)
        .into_iter()
        .next()
        .expect("carousel item");
    assert!(
        app.world()
            .get::<Button>(carousel_surface(&app, item))
            .is_some(),
        "the surface button lives inside the slot wrapper"
    );
    // Go back to item 0 first so the drag can page forward.
    state.set_active(0, 360.0);
    app.world_mut().entity_mut(carousel).insert(state);
    app.update();
    app.world_mut().trigger(PointerDragStart {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-200.0, 0.0),
        delta: Vec2::new(-200.0, 0.0),
    });
    app.update();
    assert_eq!(
        app.world()
            .get::<Md3CarouselState>(carousel)
            .expect("carousel state")
            .scroll_offset,
        200.0,
        "drag moves the state"
    );
    assert_eq!(
        app.world()
            .get::<Md3CarouselState>(carousel)
            .expect("carousel state")
            .active_index,
        1,
        "the leading item (one full 152 dp pitch crossed) becomes active mid-drag"
    );
    assert_eq!(
        app.world()
            .get::<bevy_ui_material::Md3ScrollViewport>(carousel)
            .expect("carousel scroll viewport")
            .offset,
        Vec2::new(200.0, 0.0),
        "drag moves the viewport in the same step"
    );

    // Release at 200 dp (1.32 pitches) with a fast forward fling: the
    // item-unit snap of Flutter's `CarouselScrollPhysics._getTargetPixels`
    // (`carousel.dart`, Flutter reference) rounds 1.32 + 0.5 bias to
    // item 2 (304 dp), and the rendered offset animates there instead
    // of jumping.
    app.world_mut().trigger(PointerDragEnd {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-200.0, 0.0),
    });
    app.update();
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(
        state.scroll_offset, 304.0,
        "released offset targets the snap page"
    );
    assert_eq!(state.active_index, 2, "the snapped-to item becomes active");
    let rendered = carousel_rendered_offset(&app, carousel);
    assert!(
        rendered > 200.0 && rendered < 304.0,
        "the rendered offset animates towards the target, got {rendered}"
    );
    assert!(
        app.world()
            .get::<ScrollViewState>(carousel)
            .expect("carousel scroll view")
            .animation_target()
            == Some(Vec2::new(304.0, 0.0)),
        "the settle runs as a timed scroll animation"
    );
    let mut settled = false;
    for _ in 0..20 {
        app.update();
        if carousel_rendered_offset(&app, carousel) == 304.0 {
            settled = true;
            break;
        }
    }
    assert!(settled, "the rendered offset reaches the snap target");

    // Remaining gap: a viewport offset written directly (backend wheel
    // scroll) moves the rendered scroll state but still cannot move
    // `active_index`; that direction needs a system outside this module.
    // The test pins the boundary explicitly.
    app.world_mut()
        .get_mut::<bevy_ui_material::Md3ScrollViewport>(carousel)
        .expect("carousel scroll viewport")
        .offset = Vec2::new(144.0, 0.0);
    app.update();
    assert_eq!(
        app.world()
            .get::<bevy::ui::ScrollPosition>(carousel)
            .expect("carousel scroll position")
            .0,
        Vec2::new(144.0, 0.0),
        "WP-2: the host-desired viewport input projects into ScrollPosition"
    );
    assert_eq!(
        app.world()
            .get::<Md3CarouselState>(carousel)
            .expect("carousel state")
            .active_index,
        2,
        "viewport -> active_index still requires a registered system (reported)"
    );
    assert!(
        app.world()
            .entity(carousel)
            .get::<bevy::ui_widgets::ScrollArea>()
            .is_none(),
        "WP-2/A-01: the carousel root never carries the stock ScrollArea"
    );
}

/// Runs one horizontal item drag of `distance_x` dp (negative = leftwards)
/// on a fresh five-item `MultiBrowse` carousel at the nominal 360 dp viewport
/// and returns the settled logical state. The spawn opts into snapping
/// (Flutter's default is off) because callers assert snap targets.
fn drag_settles_to(distance_x: f32) -> Md3CarouselState {
    let mut app = test_app_with_step(Duration::from_millis(100));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .gap(8.0)
            .items(5)
            .snap(true)
            .spawn(parent, theme)
    });
    app.update();
    let item = children_of(&app, carousel)
        .into_iter()
        .next()
        .expect("carousel item");
    app.world_mut().trigger(PointerDragStart {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(distance_x, 0.0),
        delta: Vec2::new(distance_x, 0.0),
    });
    app.update();
    app.world_mut().trigger(PointerDragEnd {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(distance_x, 0.0),
    });
    app.update();
    *app.world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state")
}

#[test]
fn carousel_quarter_viewport_drag_snaps_by_item_units() {
    // Parity scenario `carousel_drag_snaps`: Flutter's
    // `CarouselScrollPhysics._getTargetPixels` (`carousel.dart` in the
    // Flutter reference, lines 1505-1531) rounds the released offset in
    // **item** units, not viewport pages. At the nominal 360 dp width
    // the multi-browse pitch is 152 dp, so a quarter-viewport drag
    // (90 dp = 0.59 pitch) rounds forward to item 1 — with the 100 ms
    // step's fling velocity (900 dp/s) adding Flutter's half-item bias
    // (0.59 + 0.5 = 1.09 -> 1). A majority drag (270 dp = 1.78 pitches,
    // +0.5 bias = 2.28) settles on item 2.
    let quarter = drag_settles_to(-90.0);
    assert_eq!(
        quarter.active_index, 1,
        "quarter-viewport drag advances one item (0.59 pitch rounds to 1)"
    );
    assert_eq!(quarter.scroll_offset, 152.0);

    let majority = drag_settles_to(-270.0);
    assert_eq!(majority.active_index, 2, "majority drag advances two items");
    assert_eq!(
        majority.scroll_offset, 304.0,
        "settles on item 2 (two 152 dp pitches at the nominal width)"
    );
}

/// The active index follows the leading item **during** the drag, before
/// any release settle: Flutter's `_CarouselViewState._handleScroll`
/// fires `onIndexChanged` whenever `_CarouselPosition.leadingItem`
/// changes (`carousel.dart` in the Flutter reference, `_handleScroll`
/// lines 574-586 and the `leadingItem` getter lines 1710-1728, which
/// truncates `pixels / itemExtent`), so a drag crossing one full pitch
/// reports the new leading item while the pointer is still down.
#[test]
fn carousel_leading_index_crosses_before_release_settle() {
    let mut app = test_app_with_step(Duration::from_millis(100));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .spawn(parent, theme)
    });
    app.update();
    let item = children_of(&app, carousel)
        .into_iter()
        .next()
        .expect("carousel item");
    app.world_mut().trigger(PointerDragStart {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // 160 dp at the nominal width is past one full 152 dp pitch but far
    // from settled: no `PointerDragEnd` has fired yet.
    app.world_mut().trigger(PointerDrag {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-160.0, 0.0),
        delta: Vec2::new(-160.0, 0.0),
    });
    app.update();
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(
        state.active_index, 1,
        "leading item crossed a full pitch before release (Flutter onIndexChanged timing)"
    );
    assert_eq!(
        state.scroll_offset, 160.0,
        "still at the dragged offset, not yet snapped to the item boundary"
    );
    assert_eq!(
        state.leading_index(360.0),
        1,
        "leading_index truncates pixels/pitch like Flutter leadingItem"
    );
}

/// WP-7 default (M10): with Flutter's `itemSnapping=false` default a
/// released drag settles at the released offset instead of snapping to
/// an item boundary (`carousel.dart:142`; snap settle is opt-in, see
/// `drag_settles_to`).
#[test]
fn carousel_default_drag_settles_at_released_offset_without_snapping() {
    let mut app = test_app_with_step(Duration::from_millis(100));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .spawn(parent, theme)
    });
    app.update();
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert!(!state.snap, "spawned carousel defaults to snap=false");

    let item = children_of(&app, carousel)
        .into_iter()
        .next()
        .expect("carousel item");
    app.world_mut().trigger(PointerDragStart {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-90.0, 0.0),
        delta: Vec2::new(-90.0, 0.0),
    });
    app.update();
    app.world_mut().trigger(PointerDragEnd {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-90.0, 0.0),
    });
    app.update();

    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(
        state.scroll_offset, 90.0,
        "snap=false settles at the released offset (90 dp into the 152 dp pitch)"
    );
    assert_eq!(
        state.active_index, 1,
        "free settle reports the nearest boundary item (90/152 rounds to 1)"
    );
}

#[test]
fn carousel_items_are_focusable_and_tapping_pages_the_carousel() {
    // M4/M3: every carousel item is a Material `InkWell` in Flutter, so it
    // catches focus, fades a state layer, and tapping it animates the carousel
    // to that item (M3).
    let mut app = test_app_with_step(Duration::from_millis(16));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .spawn(parent, theme)
    });
    // Surfaces carry focus, ripple, and the roving tab stop.
    let items = carousel_surfaces(&app, carousel);
    assert_eq!(items.len(), 5);
    // Roving tabindex: exactly one item (the active page) is a tab stop.
    let tab_stops: Vec<Entity> = items
        .iter()
        .copied()
        .filter(|item| app.world().get::<TabIndex>(*item).is_some())
        .collect();
    assert_eq!(
        tab_stops,
        vec![items[0]],
        "only the active item is a tab stop"
    );
    for item in &items {
        assert!(app.world().get::<Md3FocusRing>(*item).is_some());
        assert!(app.world().get::<Md3RippleState>(*item).is_some());
        assert!(app.world().get::<Md3StateLayerFade>(*item).is_some());
        assert!(
            app.world().get::<Md3InteractionState>(*item).is_some(),
            "items expose hover/focus/pressed state"
        );
    }

    click_pointer(&mut app, items[2]);
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(state.active_index, 2);
    assert_eq!(state.scroll_offset, state.offset_for_index(2, 360.0));
    // The tap starts a 300 ms `Curves.ease` page animation: the logical
    // target is immediate, the rendered offset is still travelling.
    let rendered = carousel_rendered_offset(&app, carousel);
    assert!(
        rendered > 0.0 && rendered < state.scroll_offset,
        "the rendered offset animates towards item 2, got {rendered}"
    );
    assert_eq!(
        app.world()
            .get::<ScrollViewState>(carousel)
            .expect("carousel scroll view")
            .animation_target(),
        Some(Vec2::new(state.scroll_offset, 0.0))
    );
    settle_frames(&mut app, 30);
    assert_eq!(
        carousel_rendered_offset(&app, carousel),
        state.scroll_offset,
        "the rendered offset settles on the tapped item"
    );
}

#[test]
fn carousel_parallax_shifts_items_and_settles_with_the_page() {
    // Hero layouts carry a parallax amount (`carousel.dart`); the crate's
    // `parallax_shift` must reach the items as a fractional offset instead
    // of being dead code, and it must follow the page to its target shift.
    assert_eq!(CAROUSEL_ANIMATE_TO_ITEM_SECS, 0.300);
    let mut app = test_app_with_step(Duration::from_millis(16));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::Hero)
            .items(3)
            .spawn(parent, theme)
    });
    let items = children_of(&app, carousel);
    assert_eq!(items.len(), 3);
    // At scroll 0, item 1's centre sits 287 dp right of centre:
    // shift = (180 - (314 + 153)) * 0.15 = -43.05 dp of a 306 dp extent.
    let spawn_shift = translation_percent(&app, items[1]).x;
    assert!(
        spawn_shift < -10.0 && spawn_shift > -20.0,
        "item 1 starts parallax-shifted towards centre, got {spawn_shift}% of its extent"
    );

    let surface2 = carousel_surface(&app, items[2]);
    click_pointer(&mut app, surface2);
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(state.active_index, 2);
    // At the target offset (574 dp) item 1 shifts the opposite way by the
    // same amount; its spring settles there while the page animates.
    settle_frames(&mut app, 90);
    let settled_shift = translation_percent(&app, items[1]).x;
    assert!(
        settled_shift > 10.0 && settled_shift < 20.0,
        "item 1 parallax follows the page to the mirrored shift, got {settled_shift}%"
    );
    assert_eq!(
        carousel_rendered_offset(&app, carousel),
        state.scroll_offset,
        "the rendered offset settles on the tapped hero item"
    );
}

/// Arrow keys on the focused carousel item page the carousel and move both
/// keyboard focus and the single roving tab stop to the new page: the
/// focused item's `FocusedInput` bubbles to the carousel observer, which
/// activates the adjacent page and re-seats `TabIndex(0)` there.
#[test]
fn carousel_arrow_keys_page_and_move_tab_stop() {
    let mut app = test_app_with_keyboard();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .spawn(parent, theme)
    });
    let items = carousel_surfaces(&app, carousel);
    assert_eq!(items.len(), 5);
    let tab_stops = |app: &App| -> Vec<Entity> {
        items
            .iter()
            .copied()
            .filter(|item| app.world().get::<TabIndex>(*item).is_some())
            .collect()
    };
    assert_eq!(tab_stops(&app), vec![items[0]], "item 0 starts as the stop");

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(items[0], FocusCause::Navigated);
    let press_arrow = |app: &mut App, key_code: KeyCode, logical: Key, focused: Entity| {
        app.world_mut().trigger(FocusedInput::new(
            focused,
            keyboard_input(key_code, logical),
            Entity::PLACEHOLDER,
        ));
        app.update();
    };

    // ArrowRight on item 0 pages to item 1: state, focus, and stop move.
    press_arrow(&mut app, KeyCode::ArrowRight, Key::ArrowRight, items[0]);
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(state.active_index, 1, "ArrowRight pages forward");
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[1]),
        "focus follows the page"
    );
    assert_eq!(
        tab_stops(&app),
        vec![items[1]],
        "the roving tab stop follows the page"
    );

    // ArrowRight again from the newly focused item pages once more.
    press_arrow(&mut app, KeyCode::ArrowRight, Key::ArrowRight, items[1]);
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(state.active_index, 2);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(items[2]));
    assert_eq!(tab_stops(&app), vec![items[2]]);

    // ArrowLeft pages back and re-seats focus and the stop.
    press_arrow(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft, items[2]);
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(state.active_index, 1, "ArrowLeft pages back");
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(items[1]));
    assert_eq!(tab_stops(&app), vec![items[1]]);
}

// ===========================================================================
// Wave 6: expansion tiles, data tables, and steppers
// ===========================================================================

/// Point 15 regression: fixed/flex item widths resolve once against the
/// nominal 360 dp viewport at spawn, but must re-resolve when layout
/// publishes a real viewport width (the `Md3ScrollViewport.viewport_size`
/// source drag handling already resolves against). Flex weights
/// [1, 1] over 720 dp with an 8 dp gap give (720 - 8) / 2 = 356 dp items,
/// not the nominal (360 - 8) / 2 = 176 dp.
#[test]
fn carousel_flex_widths_re_resolve_on_viewport_change() {
    use bevy::prelude::Node;

    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(2)
            .gap(8.0)
            .flex_weights(&[1, 1])
            .spawn(parent, theme)
    });

    let first_width = |app: &App| {
        let items = children_of(app, carousel);
        app.world().get::<Node>(items[0]).expect("item node").width
    };
    assert_eq!(
        first_width(&app),
        Val::Px(176.0),
        "spawn resolves against the nominal 360 dp viewport"
    );

    // Layout publishes the real measured width; the next frames re-resolve.
    app.world_mut()
        .get_mut::<bevy_ui_material::Md3ScrollViewport>(carousel)
        .expect("carousel viewport")
        .viewport_size = Vec2::new(720.0, 240.0);
    app.update();
    app.update();
    assert_eq!(
        first_width(&app),
        Val::Px(356.0),
        "widths re-resolve against the measured 720 dp viewport"
    );
}

/// Logical indices of the materialized carousel rows, in child order
/// (spacers carry no index and drop out).
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the carousel_wp21_2 sibling test module in this test crate"
)]
pub(crate) fn carousel_row_indices(app: &App, carousel: Entity) -> Vec<usize> {
    children_of(app, carousel)
        .into_iter()
        .filter_map(|child| app.world().get::<Md3CarouselItemIndex>(child))
        .map(|index| index.0)
        .collect()
}

/// WP-8 (M11): a vertical carousel (`scrollDirection: Axis.vertical`,
/// Flutter `carousel.dart:145`) lays out in a column and its drags
/// project onto Y, moving `offset.y` only.
#[test]
fn carousel_vertical_axis_drags_move_offset_y() {
    let mut app = test_app_with_step(Duration::from_millis(100));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .axis(ScrollAxis::Vertical)
            .spawn(parent, theme)
    });
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert!(state.is_vertical());
    assert_eq!(state.effective_axis(), ScrollAxis::Vertical);
    let root = app.world().get::<Node>(carousel).expect("carousel node");
    assert_eq!(root.flex_direction, FlexDirection::Column);
    assert_eq!(root.overflow, Overflow::scroll_y());
    let item_node = app
        .world()
        .get::<Node>(children_of(&app, carousel)[0])
        .expect("item node");
    assert_eq!(
        item_node.height,
        Val::Percent(40.0),
        "extent on the main (Y) axis"
    );
    assert_eq!(item_node.width, Val::Percent(100.0), "cross axis fills");

    let item = children_of(&app, carousel)
        .into_iter()
        .next()
        .expect("carousel item");
    app.world_mut().trigger(PointerDragStart {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, -160.0),
        delta: Vec2::new(0.0, -160.0),
    });
    app.update();
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(
        state.scroll_offset, 160.0,
        "vertical drag moves the logical offset"
    );
    assert_eq!(state.active_index, 1, "one 152 dp pitch crossed");
    assert_eq!(
        app.world()
            .get::<bevy_ui_material::Md3ScrollViewport>(carousel)
            .expect("carousel scroll viewport")
            .offset,
        Vec2::new(0.0, 160.0),
        "the viewport offset is projected onto Y"
    );
    let scroll = app
        .world()
        .get::<ScrollViewState>(carousel)
        .expect("carousel scroll view");
    assert_eq!(scroll.axis, ScrollAxis::Vertical);
    assert_eq!(scroll.offset, Vec2::new(0.0, 160.0));
}

/// WP-8 (M11): an infinite carousel wraps its offset modulo the item
/// cycle mid-drag (Flutter `infinite`, `carousel.dart:149`; wrapped
/// item build at `:602-605`).
#[test]
fn carousel_infinite_drag_wraps_offset_modulo_cycle() {
    let mut app = test_app_with_step(Duration::from_millis(100));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .gap(8.0)
            .items(3)
            .infinite(true)
            .active_index(2)
            .spawn(parent, theme)
    });
    app.update();
    let item = children_of(&app, carousel)
        .into_iter()
        .next()
        .expect("carousel item");
    app.world_mut().trigger(PointerDragStart {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Start offset is item 2 at 2 * 152 dp = 304 dp; the cycle is
    // 448 dp of content + 8 dp wrap gap = 456 dp. Scrolling 200 dp
    // forward lands at 504 dp raw, wrapping to 48 dp (item 0).
    app.world_mut().trigger(PointerDrag {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(-200.0, 0.0),
        delta: Vec2::new(-200.0, 0.0),
    });
    app.update();
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert!(state.infinite);
    assert_eq!(
        state.scroll_offset, 48.0,
        "offset wrapped modulo the 456 dp cycle"
    );
    assert_eq!(state.active_index, 0, "leading item wrapped back to item 0");
}

/// WP-8 (M11): `reverse` (Flutter `carousel.dart:146`) packs items
/// from the trailing edge and flips the drag sign.
#[test]
fn carousel_reverse_flips_drag_sign_and_packing() {
    let mut app = test_app_with_step(Duration::from_millis(100));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(5)
            .reverse(true)
            .spawn(parent, theme)
    });
    let root = app.world().get::<Node>(carousel).expect("carousel node");
    assert_eq!(root.flex_direction, FlexDirection::RowReverse);

    let item = children_of(&app, carousel)
        .into_iter()
        .next()
        .expect("carousel item");
    app.world_mut().trigger(PointerDragStart {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // A rightward finger drag normally scrolls back; reversed, it
    // advances the logical offset by the same 100 dp.
    app.world_mut().trigger(PointerDrag {
        entity: item,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(100.0, 0.0),
        delta: Vec2::new(100.0, 0.0),
    });
    app.update();
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert!(state.reverse);
    assert_eq!(
        state.scroll_offset, 100.0,
        "reverse flips the drag projection"
    );
}

/// WP-8 (M11/FE-Carousel lazy): lazy spawning materializes only the
/// ±2 window around the active item (with spacers preserving the
/// scroll extent) and respawns when paging moves the window —
/// Flutter's lazy `itemBuilder` constructors (`carousel.dart:244-324`).
#[test]
fn carousel_lazy_spawns_only_the_window_and_respawns_on_page() {
    let mut app = test_app_with_step(Duration::from_millis(16));
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(10)
            .lazy(true)
            .active_index(5)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        carousel_row_indices(&app, carousel),
        vec![3, 4, 5, 6, 7],
        "only the ±2 window around item 5 is materialized"
    );
    // Leading + trailing spacers flank the window (7 children total),
    // keeping the logical content extent at the full 10 items.
    assert_eq!(children_of(&app, carousel).len(), 7);
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert!(state.lazy);

    // Tapping item 7 pages there; the window follows.
    let item7 = children_of(&app, carousel)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Md3CarouselItemIndex>(*child)
                .is_some_and(|index| index.0 == 7)
        })
        .expect("window item 7");
    let item7_surface = carousel_surface(&app, item7);
    click_pointer(&mut app, item7_surface);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        carousel_row_indices(&app, carousel),
        vec![5, 6, 7, 8, 9],
        "the window respawned around the new active item"
    );
    assert_eq!(
        children_of(&app, carousel).len(),
        6,
        "only the leading spacer remains"
    );
}

#[test]
fn carousel_lazy_cache_extent_items_configures_window_radius() {
    // SURF-05: the lazy window radius is per-builder configurable.
    let mut app = test_app_with_step(Duration::from_millis(16));
    let widened = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(10)
            .lazy(true)
            .cache_extent_items(4)
            .active_index(5)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        carousel_row_indices(&app, widened),
        vec![1, 2, 3, 4, 5, 6, 7, 8, 9],
        "cache_extent_items(4) materializes four items per side"
    );
    // Leading spacer for item 0 remains; no trailing spacer.
    assert_eq!(children_of(&app, widened).len(), 10);

    let narrow = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(10)
            .lazy(true)
            .with_cache_extent_items(0)
            .active_index(5)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(carousel_row_indices(&app, narrow), vec![5]);
    assert_eq!(
        children_of(&app, narrow).len(),
        3,
        "only the active row plus its leading/trailing spacers"
    );
}

/// WP-8 (M11): `shrinkExtent` (Flutter `carousel.dart:143`) compresses
/// the leading item towards the shrink floor and grows the entering
/// item with the scroll progress at runtime.
#[test]
fn carousel_shrink_extent_compresses_leading_item_at_runtime() {
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .gap(8.0)
            .items(5)
            .shrink_extent(100.0)
            .spawn(parent, theme)
    });
    // Scroll 200 dp into the 152 dp pitch: item 1 leads, 48 dp
    // off-screen, so it compresses from 144 dp towards the 100 dp
    // floor (144 - 48 = 96 -> floored at 100). Item 4 is entering
    // and grows from the floor by the same progress fraction.
    let mut state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    state.scroll_offset = 200.0;
    app.world_mut().entity_mut(carousel).insert(state);
    app.update();
    app.update();

    let items = children_of(&app, carousel);
    let width_of =
        |app: &App, item: Entity| app.world().get::<Node>(item).expect("item node").width;
    assert_eq!(
        width_of(&app, items[0]),
        Val::Px(144.0),
        "scrolled-off item keeps base extent"
    );
    assert_eq!(
        width_of(&app, items[1]),
        Val::Px(100.0),
        "leading item floored at shrinkExtent"
    );
    let entering = width_of(&app, items[4]);
    assert!(
        close_enough(
            match entering {
                Val::Px(width) => width,
                other => panic!("entering item carries an absolute width, got {other:?}"),
            },
            100.0 + (48.0 / 152.0) * 44.0,
            1e-3
        ),
        "entering item grows with progress, got {entering:?}"
    );
}

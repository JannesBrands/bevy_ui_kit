//! Context menu gestures tests, split from `actions`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use std::time::Duration;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::picking::backend::HitData;
use bevy::picking::events::{
    Pointer, PointerClick, PointerDrag, PointerDragEnd, PointerDragStart, PointerMove,
};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::{Val, Vec2};
use bevy::ui::{ComputedNode, Node, PositionType, UiGlobalTransform, UiTransform};

use bevy_ui_cupertino::components::actions::{
    CUPERTINO_CONTEXT_MENU_DRAG_RETURN_SECS, CUPERTINO_CONTEXT_MENU_FLING_PRE_PHASE_SECS,
    CUPERTINO_CONTEXT_MENU_PREVIEW_ACCEPT_SECS, CUPERTINO_CONTEXT_MENU_PREVIEW_SECS,
    CUPERTINO_CONTEXT_MENU_TOTAL_SECS, CupertinoContextMenu, CupertinoContextMenuAction,
    CupertinoContextMenuPhase,
};
use bevy_ui_cupertino::foundation::{GestureLongPressed, OverlayPortal, SafeAreaInsets, UiOpacity};

use super::common::{actions_test_app, assert_close, menu_state, root, tick};
use super::{observe_activations, open_menu_fully, spawn_menu, tap_down, tap_up};

/// Builds a headless pointer for direct picking-event injection.
fn test_pointer() -> Pointer {
    test_pointer_at(Vec2::new(8.0, 8.0))
}

/// Builds a headless pointer at `position`.
fn test_pointer_at(position: Vec2) -> Pointer {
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

/// Builds a minimal hit description for direct picking-event injection.
fn test_hit() -> HitData {
    HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
}

/// Drives a swipe pan on the open menu portal: start, one cumulative move,
/// and (when `end`) the release.
fn swipe_portal(app: &mut App, portal: Entity, distance: Vec2, end: bool) {
    // The drag observer samples velocity as per-frame delta / frame delta
    // (Bevy caps frame delta at 250 ms), so simulate the pan as sixteen
    // small moves at 100 ms intervals — one cumulative event would read
    // as a fling regardless of the intended speed.
    app.world_mut().trigger(PointerDragStart {
        entity: portal,
        pointer: test_pointer(),
        button: PointerButton::Primary,
        hit: test_hit(),
    });
    for step in 1..=16 {
        tick(app, Duration::from_millis(100));
        app.world_mut().trigger(PointerDrag {
            entity: portal,
            pointer: test_pointer(),
            button: PointerButton::Primary,
            distance: distance * (step as f32 / 16.0),
            delta: distance / 16.0,
        });
    }
    if end {
        app.world_mut().trigger(PointerDragEnd {
            entity: portal,
            pointer: test_pointer(),
            button: PointerButton::Primary,
            distance,
        });
    }
    app.update();
}

#[test]
fn preview_grows_during_hold_before_long_press_and_reverses_on_early_release() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("File")]).preview("File"),
    );
    app.update();
    let portal = menu_state(&app, menu).portal;

    // Tap-down alone (no GestureLongPressed yet) starts Flutter's decoy:
    // after the 133 ms begin pause, 200 ms into the hold the preview
    // scale is already past 1.0 (easeOutSine local 0.1 ≈ 1.0226), well
    // before the 500 ms long-press timeout and the 800 ms preview end.
    tap_down(&mut app, menu);
    tick(&mut app, Duration::from_millis(200));
    {
        let state = menu_state(&app, menu);
        assert!(state.preview_hold, "tap-down arms the preview hold");
        assert_eq!(state.phase(), CupertinoContextMenuPhase::Preview);
        let scale = state.child_scale();
        assert!(
            scale > 1.0,
            "preview scale grows mid-hold before the long press fires: {scale}"
        );
        assert!(
            (scale - 1.0226).abs() < 0.002,
            "same preview curve as the staged timeline at 200 ms: {scale}"
        );
        assert!(
            !app.world()
                .get::<OverlayPortal>(portal)
                .expect("portal")
                .open,
            "the modal portal is not shown during the hold preview"
        );
    }

    // Releasing before the acceptance midpoint reverses the preview
    // smoothly along the existing close curves instead of opening.
    tap_up(&mut app, menu);
    app.update();
    {
        let state = menu_state(&app, menu);
        assert!(!state.preview_hold, "release ends the hold");
        assert!(state.closing, "early release reverses the preview");
    }
    tick(&mut app, Duration::from_millis(200));
    // Drain the arming epsilon the timeline starts from.
    tick(&mut app, Duration::from_millis(1));
    assert_eq!(
        menu_state(&app, menu).phase(),
        CupertinoContextMenuPhase::Closed,
        "reversed preview ends closed"
    );
    assert_close(
        menu_state(&app, menu).child_scale(),
        1.0,
        1e-5,
        "scale restored",
    );
    assert!(
        !app.world()
            .get::<OverlayPortal>(portal)
            .expect("portal")
            .open,
        "the portal never opened"
    );
}

#[test]
fn preview_hold_cancels_when_the_press_drags_past_slop() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("File")]).preview("File"),
    );
    app.update();

    tap_down(&mut app, menu);
    tick(&mut app, Duration::from_millis(100));
    assert!(menu_state(&app, menu).preview_hold);

    // Dragging the held press 100 dp away (past the 18 dp touch slop)
    // rejects the tap recognizer, so the preview reverses like an early
    // release instead of opening.
    app.world_mut().trigger(PointerMove {
        entity: menu,
        pointer: test_pointer_at(Vec2::new(100.0, 0.0)),
        hit: test_hit(),
        delta: Vec2::new(100.0, 0.0),
    });
    app.update();
    let state = menu_state(&app, menu);
    assert!(!state.preview_hold, "slop drag ends the hold");
    assert!(state.closing, "slop drag reverses the preview");

    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        menu_state(&app, menu).phase(),
        CupertinoContextMenuPhase::Closed,
        "cancelled preview ends closed"
    );
}

#[test]
fn preview_hold_past_midpoint_opens_even_after_release() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Action")]).preview("File"),
    );
    app.update();
    let portal = menu_state(&app, menu).portal;

    // Hold past Flutter's acceptance midpoint (400 ms of the 800 ms
    // preview), then release without any long press firing.
    tap_down(&mut app, menu);
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::from_millis(100));
    assert!(
        menu_state(&app, menu).timeline > CUPERTINO_CONTEXT_MENU_PREVIEW_ACCEPT_SECS,
        "past the acceptance midpoint"
    );
    assert!(
        menu_state(&app, menu).timeline < CUPERTINO_CONTEXT_MENU_PREVIEW_SECS,
        "still in the preview phase"
    );
    tap_up(&mut app, menu);
    app.update();
    assert!(
        !menu_state(&app, menu).closing,
        "release after acceptance does not reverse"
    );

    // The decoy finishes the preview, the step system shows the portal at
    // the popup phase, and the menu ends fully open at the usual scale.
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::from_millis(100));
    assert!(
        app.world()
            .get::<OverlayPortal>(portal)
            .expect("portal")
            .open,
        "portal shown when the popup phase begins"
    );
    tick(&mut app, Duration::from_millis(200));
    tick(&mut app, Duration::from_millis(200));
    let state = menu_state(&app, menu);
    assert_eq!(state.phase(), CupertinoContextMenuPhase::Open);
    assert_close(
        state.child_scale(),
        1.15,
        1e-5,
        "final opened scale unchanged",
    );
}

#[test]
fn small_swipe_springs_back_home() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Action")]).preview("File"),
    );
    app.update();
    open_menu_fully(&mut app, menu);
    let portal = menu_state(&app, menu).portal;

    // A 40 dp downward drag against the 800 dp headless reference height
    // scales the child to 0.95 (above the 0.9 sheet threshold): the preview
    // element is translated and scaled by the drag, the anchor is not.
    swipe_portal(&mut app, portal, Vec2::new(0.0, 40.0), false);
    {
        let state = menu_state(&app, menu);
        assert!(state.is_dragging(), "pan in progress");
        assert_close(state.drag_offset.y, 40.0, 1e-5, "drag translation");
        assert_close(state.drag_scale, 0.95, 1e-5, "drag child scale");
        let preview = state.preview.expect("preview element");
        let transform = app
            .world()
            .get::<UiTransform>(preview)
            .expect("preview transform");
        assert!(
            1.15f32.mul_add(-0.95, transform.scale.x).abs() < 1e-4,
            "painted preview scale includes the drag: {}",
            transform.scale.x
        );
        let anchor_transform = app
            .world()
            .get::<UiTransform>(menu)
            .expect("anchor transform");
        assert_eq!(
            anchor_transform.scale,
            Vec2::ONE,
            "anchor surface must not be scaled"
        );
    }

    // Releasing a small drag springs back home (600 ms) without closing.
    app.world_mut().trigger(PointerDragEnd {
        entity: portal,
        pointer: test_pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 40.0),
    });
    app.update();
    {
        let state = menu_state(&app, menu);
        assert!(!state.closing, "small swipe does not dismiss");
        assert!(!state.is_dragging(), "pan ended");
    }
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(200));
    }
    let state = menu_state(&app, menu);
    assert_eq!(state.drag_offset, Vec2::ZERO, "sprung back home");
    assert_close(state.drag_scale, 1.0, 1e-5, "drag scale restored");
    assert!(state.is_fully_open(), "menu still open after the return");
    assert!(
        app.world()
            .get::<OverlayPortal>(portal)
            .expect("portal")
            .open,
        "portal stayed open"
    );
}

#[test]
fn swipe_down_past_threshold_dismisses_with_reverse_close() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Action")]).preview("File"),
    );
    app.update();
    open_menu_fully(&mut app, menu);
    let portal = menu_state(&app, menu).portal;
    let activations = observe_activations(&mut app);

    // 200 dp down against the 800 dp reference = scale 0.75 clamped to
    // Flutter's 0.8 minimum: past the sheet threshold the sheet fades out.
    swipe_portal(&mut app, portal, Vec2::new(0.0, 200.0), false);
    tick(&mut app, Duration::from_millis(100));
    {
        let state = menu_state(&app, menu);
        assert_close(state.drag_scale, 0.8, 1e-5, "drag scale at the minimum");
        assert_close(state.sheet_drag_factor, 0.0, 1e-5, "sheet faded out");
        let sheet = state.sheet;
        assert_close(
            app.world()
                .get::<UiOpacity>(sheet)
                .expect("sheet opacity")
                .0,
            0.0,
            1e-5,
            "painted sheet opacity",
        );
    }

    // Releasing dismisses along the existing reverse close animation.
    app.world_mut().trigger(PointerDragEnd {
        entity: portal,
        pointer: test_pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 200.0),
    });
    app.update();
    // The release flings: Flutter plays the 64 ms pre-phase (+100 dy)
    // before dismissing (`cupertino/context_menu.dart:1135`).
    tick(&mut app, Duration::from_millis(100));
    {
        let state = menu_state(&app, menu);
        assert!(state.closing, "swipe-down starts the reverse close");
        assert!(
            app.world()
                .get::<OverlayPortal>(portal)
                .expect("portal")
                .open,
            "portal stays mounted during the close animation"
        );
    }
    assert!(
        activations.lock().expect("activation log").is_empty(),
        "swipe dismiss emits no activation"
    );

    for _ in 0..12 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        menu_state(&app, menu).phase(),
        CupertinoContextMenuPhase::Closed,
        "swipe-down ends closed after the close animation"
    );
    assert!(
        !app.world()
            .get::<OverlayPortal>(portal)
            .expect("portal")
            .open,
        "portal hidden once closed"
    );
}

#[test]
fn drag_thresholds_and_flings_match_flutter_static_route() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Action")]),
    );
    app.update();
    let mut state = menu_state(&app, menu);
    state.timeline = CUPERTINO_CONTEXT_MENU_TOTAL_SECS;

    // Damping: horizontal saturates at ±20 dp, upward is damped by /20,
    // downward is undamped (Flutter `_setDragOffset`).
    assert!(state.begin_drag());
    assert!(state.drag_update(Vec2::new(400.0, -400.0), 800.0));
    assert_close(state.drag_offset.x, 20.0, 1e-5, "horizontal clamp");
    assert_close(state.drag_offset.y, -20.0, 1e-5, "upward damping");
    assert_close(state.drag_scale, 0.975, 1e-5, "upward scale");

    // Downward fling dismisses even from a small drag, after the
    // 64 ms / +100 dy pre-phase (Flutter `_onPanEnd` fling branch).
    assert!(state.drag_update(Vec2::new(0.0, 40.0), 800.0));
    assert!(state.drag_end(60.0), "downward fling dismisses");
    assert!(state.drag.is_flinging(), "fling pre-phase runs first");
    assert!(!state.closing, "not closing during the pre-phase");
    assert!(state.advance_drag_fling(CUPERTINO_CONTEXT_MENU_FLING_PRE_PHASE_SECS, false));
    assert!(state.closing, "pre-phase completion starts the close");

    // Upward fling returns home after its pre-phase, without closing.
    state.timeline = CUPERTINO_CONTEXT_MENU_TOTAL_SECS;
    state.closing = false;
    assert!(state.begin_drag());
    assert!(state.drag_update(Vec2::new(0.0, 40.0), 800.0));
    assert!(!state.drag_end(-60.0), "upward fling returns");
    assert!(
        state.drag.is_flinging(),
        "upward fling pre-phase runs first"
    );
    assert!(state.advance_drag_fling(CUPERTINO_CONTEXT_MENU_FLING_PRE_PHASE_SECS, false));
    assert!(!state.closing);
    assert_eq!(state.drag_offset, Vec2::ZERO);

    // The sheet threshold is exclusive at 0.9: exactly 0.9 fades the sheet.
    assert!(state.begin_drag());
    assert!(state.drag_update(Vec2::new(0.0, 80.0), 800.0));
    assert_close(state.drag_scale, 0.9, 1e-5, "sheet threshold scale");
    assert!(state.advance_drag_sheet(0.1, false));
    assert_close(
        state.sheet_drag_factor,
        0.0,
        1e-5,
        "sheet faded at threshold",
    );
    assert!(!state.drag_end(0.0), "0.9 alone does not dismiss");
    assert!(state.advance_drag_return(CUPERTINO_CONTEXT_MENU_DRAG_RETURN_SECS, false));
    assert!(state.advance_drag_sheet(CUPERTINO_CONTEXT_MENU_DRAG_RETURN_SECS, false));
    assert_close(state.sheet_drag_factor, 1.0, 1e-5, "sheet faded back in");

    // A closed menu cannot start a drag.
    state.timeline = 0.0;
    assert!(!state.begin_drag(), "drag requires the fully open menu");
}

#[test]
fn background_scrim_tap_dismisses_with_reverse_close() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Action")]),
    );
    app.update();
    open_menu_fully(&mut app, menu);
    let portal = menu_state(&app, menu).portal;
    let activations = observe_activations(&mut app);

    // Flutter's route is barrier-dismissible: a click on the portal root
    // (the scrim, not the sheet) pops it, here converted to the reverse
    // close animation like Escape.
    app.world_mut().trigger(PointerClick {
        entity: portal,
        pointer: test_pointer(),
        button: PointerButton::Primary,
        hit: test_hit(),
        duration: Duration::ZERO,
        count: 1,
    });
    app.update();
    assert!(
        activations.lock().expect("activation log").is_empty(),
        "background dismiss emits no activation"
    );
    assert!(
        menu_state(&app, menu).closing,
        "scrim tap starts reverse close"
    );

    for _ in 0..12 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        menu_state(&app, menu).phase(),
        CupertinoContextMenuPhase::Closed,
        "background tap ends closed"
    );
    assert!(
        !app.world()
            .get::<OverlayPortal>(portal)
            .expect("portal")
            .open,
        "portal hidden once closed"
    );
}

#[test]
fn sheet_slides_from_anchor_edge_during_popup() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Action")]).preview("File"),
    );
    app.update();
    let sheet = menu_state(&app, menu).sheet;
    let portal = menu_state(&app, menu).portal;
    // Fake a 400x800 portrait screen, an anchor centred at (200, 200)
    // sized 100x100, and a 250x100 sheet. Flutter's final sheet rect
    // (`_ContextMenuAlignedChildrenDelegate`) centres the sheet below
    // the preview at centre (200, 270); its rect tween begins with the
    // sheet top at the child's bottom edge (`_getSheetRectBegin`
    // portrait-centre, centre y = 300).
    app.world_mut().entity_mut(portal).insert((
        ComputedNode {
            size: Vec2::new(400.0, 800.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(200.0, 400.0),
    ));
    app.world_mut().entity_mut(menu).insert((
        ComputedNode {
            size: Vec2::new(100.0, 100.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(200.0, 200.0),
    ));
    app.world_mut().entity_mut(sheet).insert((
        ComputedNode {
            size: Vec2::new(250.0, 100.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(200.0, 400.0),
    ));
    app.update();

    app.world_mut().trigger(GestureLongPressed { entity: menu });
    app.update();
    for _ in 0..4 {
        tick(&mut app, Duration::from_millis(200));
    }
    // ~84 ms into the 335 ms popup (progress ~0.25): easeOutBack(0.25)
    // is ~0.85, so most of the 30 dp slide (begin centre 300 -> final
    // centre 270) is done but a few dp remain. The sheet node itself
    // is absolutely positioned: its `top` is the final top edge (220)
    // plus the remaining slide.
    tick(&mut app, Duration::from_millis(84));
    {
        let node = app.world().get::<Node>(sheet).expect("sheet node");
        assert_eq!(node.position_type, PositionType::Absolute);
        let painted_top = match node.top {
            Val::Px(y) => y,
            other => panic!("sheet slide painted in px, got {other:?}"),
        };
        assert!(
            painted_top > 220.0 && painted_top < 250.0,
            "sheet still slid toward the begin rect mid-popup: top {painted_top}"
        );
        assert_eq!(node.left, Val::Px(75.0), "centred final left edge");
        let slide = menu_state(&app, menu).sheet_slide_offset;
        assert!(slide.y > 0.0 && slide.y < 30.0, "slide offset: {slide}");
        assert_eq!(slide.x, 0.0, "centred portrait has no horizontal slide");
    }
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(100));
    }
    // Settled: the absolute node sits on the final rect and the scale
    // pivot compensation vanishes at full scale.
    let node = app.world().get::<Node>(sheet).expect("sheet node");
    assert_eq!(node.left, Val::Px(75.0));
    assert_eq!(node.top, Val::Px(220.0));
    let transform = app
        .world()
        .get::<UiTransform>(sheet)
        .expect("sheet transform");
    assert_eq!(
        transform.translation.y,
        Val::Px(0.0),
        "slide settles at the final rect once the popup completes"
    );
}

#[test]
fn drag_return_elastic_overshoots_past_home() {
    // CUP-01: the spring-back home runs Flutter's `_moveCurvedAnimation`
    // (`Curves.elasticIn`, `cupertino/context_menu.dart:1279`) over the
    // 600 ms `_kMoveControllerDuration` (`:1091`) while the controller
    // reverses 1 -> 0. At 120 ms (controller value 0.8) elasticIn is
    // -0.25 (`animation/curves.dart:1350`, period 0.4), so a 40 dp
    // drag offsets to -10 dp past home — the former local curve
    // (`2^(-10t-10)`) collapsed the offset to ~0 here instead.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Action")]).preview("File"),
    );
    app.update();
    let mut state = menu_state(&app, menu);
    state.timeline = CUPERTINO_CONTEXT_MENU_TOTAL_SECS;
    assert!(state.begin_drag());
    assert!(state.drag_update(Vec2::new(0.0, 40.0), 800.0));
    assert!(!state.drag_end(0.0), "small swipe does not dismiss");
    assert!(state.is_drag_returning());
    assert!(state.advance_drag_return(0.12, false));
    assert_close(
        state.drag_offset.y,
        -10.0,
        1e-4,
        "elasticIn(0.8) = -0.25 overshoot past home",
    );
    assert!(state.advance_drag_return(CUPERTINO_CONTEXT_MENU_DRAG_RETURN_SECS, false));
    assert_close(state.drag_offset.y, 0.0, 1e-5, "settles home");
    assert_close(state.drag_scale, 1.0, 1e-5, "scale restored");
}

#[test]
fn sheet_placement_clamps_into_safe_area_from_the_first_frame() {
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let menu = spawn_menu(
        &mut app,
        parent,
        CupertinoContextMenu::new([CupertinoContextMenuAction::new("Action")]).preview("File"),
    );
    app.update();
    let (sheet, portal) = {
        let state = menu_state(&app, menu);
        (state.sheet, state.portal)
    };
    // 400x800 portrait screen with a 50 dp right safe-area inset; the
    // anchor hugs the right edge (centre x = 320, right location).
    app.world_mut().entity_mut(portal).insert((
        ComputedNode {
            size: Vec2::new(400.0, 800.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(200.0, 400.0),
    ));
    app.world_mut().entity_mut(menu).insert((
        ComputedNode {
            size: Vec2::new(156.0, 84.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(320.0, 300.0),
    ));
    app.world_mut().entity_mut(sheet).insert((
        ComputedNode {
            size: Vec2::new(250.0, 86.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(200.0, 400.0),
    ));
    app.world_mut()
        .insert_resource(SafeAreaInsets::new(0.0, 50.0, 0.0, 0.0));

    // First frame after opening: the sheet already sits at its popup
    // begin rect (top-left (148, 342): flush under the child's
    // bottom-right corner, `_getSheetRectBegin` portrait-right)
    // instead of one frame at a flex-centred position.
    app.world_mut().trigger(GestureLongPressed { entity: menu });
    app.update();
    let node = app.world().get::<Node>(sheet).expect("sheet node");
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(
        node.left,
        Val::Px(148.0),
        "first-frame begin-rect left edge"
    );
    assert_eq!(node.top, Val::Px(342.0), "first-frame begin-rect top edge");

    // Fully open, the sheet settles on its final rect (top-left
    // (80, 320)) with its right edge inside the safe bounds minus the
    // 20 dp delegate padding (330 <= 350 - 20).
    open_menu_fully(&mut app, menu);
    let node = app.world().get::<Node>(sheet).expect("sheet node");
    assert_eq!(
        node.left,
        Val::Px(80.0),
        "safe-area-clamped final left edge"
    );
    assert_eq!(node.top, Val::Px(320.0), "safe-area-clamped final top edge");
}

//! Overlay positioning tests, split from `input_and_gestures`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use std::time::Duration;

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::math::Vec2;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{
    AlignItems, ComputedNode, ComputedStackIndex, FlexDirection, Node, PositionType,
    UiGlobalTransform, UiRect, Val,
};
use bevy::ui_widgets::popover::{Popover, PopoverPlugin};
use bevy_ui_foundation::OverlayPortal;
use bevy_ui_foundation::input::{
    AnchorAlign, AnchorSide, OverlayAnchorPlacement, OverlayOpenPosition, OverlayPortalController,
    anchored_position, anchored_position_at, anchored_position_flipped,
    anchored_position_in_viewport,
};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{SelectableTextState, UiSelectableText};

use super::common::{assert_point_close, test_app_with_ui};

// ── Anchored overlay portals ───────────────────────────────────────────────

#[test]
fn anchored_position_places_portal_on_each_side() {
    let anchor = bevy::math::Rect::from_center_size(Vec2::new(100.0, 100.0), Vec2::new(40.0, 20.0));
    let size = Vec2::new(60.0, 30.0);

    assert_eq!(
        anchored_position(anchor, size, OverlayAnchorPlacement::below_start()),
        Vec2::new(80.0, 110.0)
    );
    assert_eq!(
        anchored_position(
            anchor,
            size,
            OverlayAnchorPlacement::new()
                .side(AnchorSide::Below)
                .align(AnchorAlign::End)
        ),
        Vec2::new(60.0, 110.0)
    );
    assert_eq!(
        anchored_position(
            anchor,
            size,
            OverlayAnchorPlacement::new()
                .side(AnchorSide::Below)
                .align(AnchorAlign::Center)
        ),
        Vec2::new(70.0, 110.0)
    );
    assert_eq!(
        anchored_position(
            anchor,
            size,
            OverlayAnchorPlacement::new().side(AnchorSide::Above)
        ),
        Vec2::new(80.0, 60.0)
    );
    assert_eq!(
        anchored_position(
            anchor,
            size,
            OverlayAnchorPlacement::new()
                .side(AnchorSide::Right)
                .align(AnchorAlign::Center)
        ),
        Vec2::new(120.0, 85.0)
    );
    assert_eq!(
        anchored_position(
            anchor,
            size,
            OverlayAnchorPlacement::new()
                .side(AnchorSide::Left)
                .align(AnchorAlign::End)
                .offset(Vec2::new(-2.0, 4.0))
        ),
        Vec2::new(18.0, 84.0)
    );
}

#[test]
fn anchored_position_clamps_portal_into_viewport() {
    let viewport = bevy::math::Rect::new(0.0, 0.0, 200.0, 100.0);
    let size = Vec2::new(60.0, 30.0);

    // Below-start from an anchor near the bottom-right corner: both axes are
    // shifted back by their overhang, like Flutter's toolbar layout delegate.
    let anchor = bevy::math::Rect::from_center_size(Vec2::new(190.0, 90.0), Vec2::new(20.0, 10.0));
    assert_eq!(
        anchored_position_in_viewport(
            anchor,
            size,
            OverlayAnchorPlacement::below_start(),
            viewport
        ),
        Vec2::new(140.0, 70.0)
    );

    // Above from an anchor at the top-left corner: the child is pushed to the
    // viewport origin.
    let anchor = bevy::math::Rect::from_center_size(Vec2::new(10.0, 10.0), Vec2::new(20.0, 10.0));
    assert_eq!(
        anchored_position_in_viewport(
            anchor,
            size,
            OverlayAnchorPlacement::new().side(AnchorSide::Above),
            viewport
        ),
        Vec2::new(0.0, 0.0)
    );

    // Point anchors behave like Flutter's local Offset anchors.
    assert_eq!(
        anchored_position_at(
            Vec2::new(50.0, 60.0),
            Vec2::new(20.0, 10.0),
            OverlayAnchorPlacement::new().side(AnchorSide::Below)
        ),
        Vec2::new(50.0, 60.0)
    );
    assert_eq!(
        anchored_position_at(
            Vec2::new(50.0, 60.0),
            Vec2::new(20.0, 10.0),
            OverlayAnchorPlacement::new().side(AnchorSide::Above)
        ),
        Vec2::new(50.0, 50.0)
    );
}

// ── Flip-to-fit positioning (Flutter `positionDependentBox`) ───────────────

#[test]
fn anchored_position_flipped_flips_below_to_above_at_bottom_edge() {
    // Source: `painting/geometry.dart:42-72` — below does not fit
    // (`target + verticalOffset + childHeight > size.height - margin`), so
    // the tooltip flips above the target, centred on it.
    let viewport = bevy::math::Rect::new(0.0, 0.0, 800.0, 600.0);
    let anchor = bevy::math::Rect::from_center_size(Vec2::new(400.0, 570.0), Vec2::new(40.0, 20.0));
    let placement = OverlayAnchorPlacement::new()
        .side(AnchorSide::Below)
        .align(AnchorAlign::Center)
        .offset(Vec2::new(0.0, 24.0));
    // Below would be (370, 604) and overflows; flipped above it is
    // anchor.min.y (560) - gap (24) - height (30) = 506, centred at x=370.
    assert_eq!(
        anchored_position_flipped(anchor, Vec2::new(60.0, 30.0), placement, viewport, 10.0),
        Vec2::new(370.0, 506.0)
    );
}

#[test]
fn anchored_position_flipped_keeps_preferred_side_when_it_fits() {
    let viewport = bevy::math::Rect::new(0.0, 0.0, 800.0, 600.0);
    let anchor = bevy::math::Rect::from_center_size(Vec2::new(400.0, 300.0), Vec2::new(40.0, 20.0));
    let placement = OverlayAnchorPlacement::new()
        .side(AnchorSide::Below)
        .align(AnchorAlign::Center)
        .offset(Vec2::new(0.0, 24.0));
    assert_eq!(
        anchored_position_flipped(anchor, Vec2::new(60.0, 30.0), placement, viewport, 10.0),
        Vec2::new(370.0, 334.0),
        "interior below placement is unflipped and unclamped"
    );
}

#[test]
fn anchored_position_flipped_flips_above_to_below_at_top_edge() {
    let viewport = bevy::math::Rect::new(0.0, 0.0, 800.0, 600.0);
    let anchor = bevy::math::Rect::from_center_size(Vec2::new(400.0, 30.0), Vec2::new(40.0, 20.0));
    let placement = OverlayAnchorPlacement::new()
        .side(AnchorSide::Above)
        .align(AnchorAlign::Center)
        .offset(Vec2::new(0.0, -24.0));
    // Above would be y=20-24-30=-34 (above the margin); flipped below it is
    // anchor.max.y (40) + gap (24) = 64.
    assert_eq!(
        anchored_position_flipped(anchor, Vec2::new(60.0, 30.0), placement, viewport, 10.0),
        Vec2::new(370.0, 64.0)
    );
}

#[test]
fn anchored_position_flipped_flips_right_to_left_at_right_edge() {
    let viewport = bevy::math::Rect::new(0.0, 0.0, 800.0, 600.0);
    let anchor = bevy::math::Rect::from_center_size(Vec2::new(780.0, 300.0), Vec2::new(40.0, 20.0));
    let placement = OverlayAnchorPlacement::new()
        .side(AnchorSide::Right)
        .align(AnchorAlign::Center)
        .offset(Vec2::new(5.0, 0.0));
    // Right would start at 805 and overflow the 790 inner edge; flipped
    // left it ends 5 dp before the anchor: 760 - 60 - 5 = 695.
    assert_eq!(
        anchored_position_flipped(anchor, Vec2::new(60.0, 30.0), placement, viewport, 10.0),
        Vec2::new(695.0, 285.0)
    );
}

#[test]
fn anchored_position_flipped_clamps_centred_child_to_margin_at_edge() {
    // Flutter centres on the target then clamps into
    // `[margin, flexibleSpace - margin]` (`geometry.dart:66-70`).
    let viewport = bevy::math::Rect::new(0.0, 0.0, 200.0, 100.0);
    let anchor = bevy::math::Rect::from_center_size(Vec2::new(10.0, 50.0), Vec2::new(20.0, 20.0));
    let placement = OverlayAnchorPlacement::new()
        .side(AnchorSide::Below)
        .align(AnchorAlign::Center);
    // Centered x would be 10-30=-20; clamped to the 10 dp margin.
    assert_eq!(
        anchored_position_flipped(anchor, Vec2::new(60.0, 30.0), placement, viewport, 10.0),
        Vec2::new(10.0, 60.0)
    );
}

#[test]
fn anchored_position_flipped_keeps_preferred_side_and_clamps_when_neither_fits() {
    // A child taller than the viewport fits on neither side: the preferred
    // side wins and the viewport shift clamps it (bottom-aligned inside).
    let viewport = bevy::math::Rect::new(0.0, 0.0, 800.0, 100.0);
    let anchor = bevy::math::Rect::from_center_size(Vec2::new(400.0, 50.0), Vec2::new(40.0, 20.0));
    let placement = OverlayAnchorPlacement::new()
        .side(AnchorSide::Below)
        .align(AnchorAlign::Center);
    assert_eq!(
        anchored_position_flipped(anchor, Vec2::new(60.0, 200.0), placement, viewport, 0.0),
        Vec2::new(370.0, -100.0)
    );
}

#[test]
fn flip_to_fit_portal_flips_above_anchor_at_bottom_edge_without_popover() {
    // Runtime half of the pure oracle above: a child-of-anchor portal with
    // `.flip_to_fit(10.0)` never delegates to Bevy's popover placement and
    // lands flipped above its anchor at the bottom edge of an 800x600 root.
    let mut app = test_app_with_ui();
    let portal = {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                ..Default::default()
            })
            .id();
        let anchor = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(380.0),
                    top: Val::Px(560.0),
                    width: Val::Px(40.0),
                    height: Val::Px(20.0),
                    ..Default::default()
                },
                ChildOf(root),
            ))
            .id();
        let portal = OverlayPortalBuilder::new()
            .anchor(anchor)
            .anchor_placement(
                OverlayAnchorPlacement::new()
                    .side(AnchorSide::Below)
                    .align(AnchorAlign::Center)
                    .offset(Vec2::new(0.0, 24.0)),
            )
            .flip_to_fit(10.0)
            .w_px(60.0)
            .h_px(30.0)
            .spawn_into(&mut commands, Some(anchor));
        app.world_mut().flush();
        portal
    };

    for _ in 0..6 {
        app.update();
    }
    assert!(
        app.world().entity(portal).get::<Popover>().is_none(),
        "flip-to-fit portals keep foundation positioning"
    );
    assert_point_close(
        laid_out_rect(&app, portal).min,
        Vec2::new(370.0, 506.0),
        1.0,
        "flipped-above portal rect",
    );
}

// ── Bevy popover delegation: laid-out equivalence matrix ───────────────────
//
// Each case spawns the portal as a child of its anchor (Bevy's
// parent-relative popover shape) under a real `UiPlugin` layout plus
// `UiFoundationPlugin` (which registers `PopoverPlugin`), then compares the
// laid-out portal rect against the pure foundation oracle
// `anchored_position_in_viewport` over the 800x600 root:
//
// * interior placements and main-axis offsets: Bevy placement == oracle
//   (the `Popover` stays attached);
// * cross-axis offsets: not expressible in `PopoverPlacement`, no `Popover`
//   is spawned and the foundation fallback lands on the oracle;
// * placements overhanging the root (edges, corners, oversized portals):
//   Bevy alone would leave the portal partially off-screen (it never
//   shifts), so the foundation converts the portal to its clamp math —
//   the `Popover` is removed and the laid-out rect still equals the
//   oracle, which the unclamped `anchored_position` does not.

/// Laid-out logical rect of an entity (global centre minus half size).
fn laid_out_rect(app: &App, entity: Entity) -> bevy::math::Rect {
    let entity_ref = app.world().entity(entity);
    let computed = entity_ref.get::<ComputedNode>().unwrap();
    let inverse = computed.inverse_scale_factor;
    let centre = entity_ref.get::<UiGlobalTransform>().unwrap().translation * inverse;
    bevy::math::Rect::from_center_size(centre, computed.size() * inverse)
}

/// One matrix case: spawn `placement` under an anchor of `anchor_size` at
/// `anchor_min` in an 800x600 root, settle the layout, and return
/// `(laid_out_portal_min, carries_popover)`.
fn popover_matrix_case(
    anchor_min: Vec2,
    anchor_size: Vec2,
    portal_size: Vec2,
    placement: OverlayAnchorPlacement,
) -> (Vec2, bool) {
    let mut app = test_app_with_ui();
    assert!(
        app.is_plugin_added::<PopoverPlugin>(),
        "UiFoundationPlugin registers Bevy's PopoverPlugin"
    );

    let portal = {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                ..Default::default()
            })
            .id();
        let anchor = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(anchor_min.x),
                    top: Val::Px(anchor_min.y),
                    width: Val::Px(anchor_size.x),
                    height: Val::Px(anchor_size.y),
                    ..Default::default()
                },
                ChildOf(root),
            ))
            .id();
        let portal = OverlayPortalBuilder::new()
            .anchor(anchor)
            .anchor_placement(placement)
            .w_px(portal_size.x)
            .h_px(portal_size.y)
            .spawn_into(&mut commands, Some(anchor));
        app.world_mut().flush();
        portal
    };

    for _ in 0..6 {
        app.update();
    }
    let laid_out = laid_out_rect(&app, portal);
    let carries_popover = app.world().entity(portal).get::<Popover>().is_some();
    (laid_out.min, carries_popover)
}

#[test]
fn bevy_popover_placement_matches_foundation_oracle_across_matrix() {
    let viewport = bevy::math::Rect::new(0.0, 0.0, 800.0, 600.0);
    let interior_min = Vec2::new(380.0, 290.0);
    let interior_size = Vec2::new(40.0, 20.0);
    let portal_size = Vec2::new(60.0, 30.0);
    // (name, anchor_min, anchor_size, portal_size, placement, keeps_popover)
    let mut cases: Vec<(&str, Vec2, Vec2, Vec2, OverlayAnchorPlacement, bool)> = Vec::new();
    for side in [
        AnchorSide::Below,
        AnchorSide::Above,
        AnchorSide::Left,
        AnchorSide::Right,
    ] {
        for align in [AnchorAlign::Start, AnchorAlign::Center, AnchorAlign::End] {
            cases.push((
                "interior side x align",
                interior_min,
                interior_size,
                portal_size,
                OverlayAnchorPlacement::new().side(side).align(align),
                true,
            ));
        }
    }
    // Main-axis offsets map onto Bevy's scalar gap.
    for (side, offset) in [
        (AnchorSide::Below, Vec2::new(0.0, 8.0)),
        (AnchorSide::Above, Vec2::new(0.0, -6.0)),
        (AnchorSide::Right, Vec2::new(5.0, 0.0)),
        (AnchorSide::Left, Vec2::new(-5.0, 0.0)),
    ] {
        cases.push((
            "interior main-axis offset",
            interior_min,
            interior_size,
            portal_size,
            OverlayAnchorPlacement::new().side(side).offset(offset),
            true,
        ));
    }
    // Cross-axis offsets are inexpressible in PopoverPlacement: the spawn
    // carries no Popover and the foundation fallback positions the portal.
    for (side, offset) in [
        (AnchorSide::Below, Vec2::new(7.0, 3.0)),
        (AnchorSide::Left, Vec2::new(3.0, 7.0)),
    ] {
        cases.push((
            "cross-axis offset stays foundation-positioned",
            interior_min,
            interior_size,
            portal_size,
            OverlayAnchorPlacement::new().side(side).offset(offset),
            false,
        ));
    }
    // Overhanging placements: Bevy alone would leave these partially
    // off-screen; the hybrid conversion to the foundation clamp makes the
    // laid-out rect match `anchored_position_in_viewport` exactly.
    cases.push((
        "below start near bottom-right corner",
        Vec2::new(730.0, 540.0),
        Vec2::new(40.0, 20.0),
        Vec2::new(120.0, 80.0),
        OverlayAnchorPlacement::below_start(),
        false,
    ));
    cases.push((
        "above start at top-left corner",
        Vec2::new(0.0, 0.0),
        Vec2::new(20.0, 10.0),
        Vec2::new(60.0, 30.0),
        OverlayAnchorPlacement::new().side(AnchorSide::Above),
        false,
    ));
    cases.push((
        "right center at right edge",
        Vec2::new(750.0, 290.0),
        Vec2::new(40.0, 20.0),
        portal_size,
        OverlayAnchorPlacement::new()
            .side(AnchorSide::Right)
            .align(AnchorAlign::Center),
        false,
    ));
    cases.push((
        "above end at left edge",
        Vec2::new(0.0, 290.0),
        Vec2::new(40.0, 20.0),
        portal_size,
        OverlayAnchorPlacement::new()
            .side(AnchorSide::Above)
            .align(AnchorAlign::End),
        false,
    ));
    cases.push((
        "oversized portal in both axes",
        interior_min,
        interior_size,
        Vec2::new(900.0, 700.0),
        OverlayAnchorPlacement::new()
            .side(AnchorSide::Below)
            .align(AnchorAlign::Center),
        false,
    ));
    cases.push((
        "oversized portal width only",
        interior_min,
        interior_size,
        Vec2::new(900.0, 30.0),
        OverlayAnchorPlacement::below_start(),
        false,
    ));

    for (name, anchor_min, anchor_size, size, placement, keeps_popover) in cases {
        let anchor_rect = bevy::math::Rect::new(
            anchor_min.x,
            anchor_min.y,
            anchor_min.x + anchor_size.x,
            anchor_min.y + anchor_size.y,
        );
        let oracle = anchored_position_in_viewport(anchor_rect, size, placement, viewport);
        let unclamped = anchored_position(anchor_rect, size, placement);
        let (laid_out_min, carries_popover) =
            popover_matrix_case(anchor_min, anchor_size, size, placement);
        assert_point_close(laid_out_min, oracle, 1.0, name);
        assert_eq!(
            carries_popover, keeps_popover,
            "{name}: Popover attachment (placement {placement:?})"
        );
        if keeps_popover {
            // Interior placements agree with the unclamped oracle too,
            // proving Bevy (not the fallback) produced the rect.
            assert_point_close(laid_out_min, unclamped, 1.0, name);
        }
    }
}

#[test]
fn explicit_open_position_converts_delegated_portal_to_fallback() {
    let mut app = test_app_with_ui();

    let (anchor_min, portal) = {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                ..Default::default()
            })
            .id();
        let anchor = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(380.0),
                    top: Val::Px(290.0),
                    width: Val::Px(40.0),
                    height: Val::Px(20.0),
                    ..Default::default()
                },
                ChildOf(root),
            ))
            .id();
        let portal = OverlayPortalBuilder::new()
            .anchor(anchor)
            .anchor_placement(OverlayAnchorPlacement::below_start())
            .w_px(60.0)
            .h_px(30.0)
            .spawn_into(&mut commands, Some(anchor));
        app.world_mut().flush();
        (Vec2::new(380.0, 290.0), portal)
    };
    for _ in 0..4 {
        app.update();
    }
    assert!(
        app.world().entity(portal).get::<Popover>().is_some(),
        "interior child-of-anchor portal delegates to Bevy"
    );
    assert_point_close(
        laid_out_rect(&app, portal).min,
        anchor_min + Vec2::new(0.0, 20.0),
        1.0,
        "delegated below-start rect",
    );

    // MenuController.open(position: ...) overrides the delegated placement:
    // the positioning system removes the Popover and the foundation math
    // places the portal at the explicit position.
    {
        let mut query = app
            .world_mut()
            .query::<(&mut OverlayPortal, &mut OverlayOpenPosition)>();
        let (mut portal_state, mut position) = query.get_mut(app.world_mut(), portal).unwrap();
        OverlayPortalController::new(&mut portal_state, &mut position)
            .show_at(Vec2::new(10.0, 15.0));
    }
    for _ in 0..4 {
        app.update();
    }
    assert!(
        app.world().entity(portal).get::<Popover>().is_none(),
        "explicit position converts the portal to foundation positioning"
    );
    assert_point_close(
        laid_out_rect(&app, portal).min,
        Vec2::new(10.0, 15.0),
        1.0,
        "explicit-position rect",
    );
}

#[test]
fn delegated_shape_without_foundation_plugin_keeps_foundation_positioning() {
    use bevy::asset::AssetApp as _;

    // No UiFoundationPlugin and no PopoverPlugin: only the interaction
    // primitives are registered, so the presence marker is absent and the
    // foundation math positions even child-of-anchor portals.
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        bevy::input::InputPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
    ));
    app.init_asset::<bevy::image::Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
    let _ = app.register_interaction_primitives();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<bevy::time::Time<bevy::time::Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update();
    assert!(
        !app.is_plugin_added::<PopoverPlugin>(),
        "no PopoverPlugin in this app"
    );

    let placement = OverlayAnchorPlacement::new()
        .side(AnchorSide::Right)
        .align(AnchorAlign::Center)
        .offset(Vec2::new(4.0, 0.0));
    let anchor_rect = bevy::math::Rect::new(380.0, 290.0, 420.0, 310.0);
    let portal = {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                ..Default::default()
            })
            .id();
        let anchor = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(380.0),
                    top: Val::Px(290.0),
                    width: Val::Px(40.0),
                    height: Val::Px(20.0),
                    ..Default::default()
                },
                ChildOf(root),
            ))
            .id();
        let portal = OverlayPortalBuilder::new()
            .anchor(anchor)
            .anchor_placement(placement)
            .w_px(60.0)
            .h_px(30.0)
            .spawn_into(&mut commands, Some(anchor));
        app.world_mut().flush();
        portal
    };

    for _ in 0..6 {
        app.update();
    }
    assert!(
        app.world().entity(portal).get::<Popover>().is_some(),
        "the builder still spawns the Popover component"
    );
    assert_point_close(
        laid_out_rect(&app, portal).min,
        anchored_position_in_viewport(
            anchor_rect,
            Vec2::new(60.0, 30.0),
            placement,
            bevy::math::Rect::new(0.0, 0.0, 800.0, 600.0),
        ),
        1.0,
        "foundation fallback rect without the plugin",
    );
}

#[test]
fn portal_position_stays_put_without_anchor_motion_and_follows_anchor_moves() {
    // Foundation path (portal parented to the root, not to its anchor):
    // the fingerprint cache must keep the written position value-identical
    // across idle frames and must not skip the recompute once the anchor's
    // laid-out rect moves.
    let mut app = test_app_with_ui();
    let (anchor, portal) = {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                ..Default::default()
            })
            .id();
        let anchor = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(100.0),
                    top: Val::Px(100.0),
                    width: Val::Px(40.0),
                    height: Val::Px(20.0),
                    ..Default::default()
                },
                ChildOf(root),
            ))
            .id();
        let portal = OverlayPortalBuilder::new()
            .anchor(anchor)
            .anchor_placement(OverlayAnchorPlacement::below_start())
            .w_px(60.0)
            .h_px(30.0)
            .spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        (anchor, portal)
    };
    let left_top = |app: &App| {
        let node = app.world().entity(portal).get::<Node>().unwrap();
        (node.left, node.top)
    };

    for _ in 0..6 {
        app.update();
    }
    // Below-start of a 40x20 anchor at (100, 100) inside the 800x600 root.
    let settled = left_top(&app);
    assert_eq!(settled, (Val::Px(100.0), Val::Px(120.0)));
    assert_eq!(
        app.world()
            .entity(portal)
            .get::<Node>()
            .unwrap()
            .position_type,
        PositionType::Absolute
    );

    // Idle frames with an unmoved anchor keep the exact same written
    // position (the cache-hit path).
    for _ in 0..3 {
        app.update();
        assert_eq!(left_top(&app), settled);
    }

    // Moving the anchor's laid-out rect (via its `Node` offsets, resolved
    // by the next layout pass) must move the portal with it.
    app.world_mut().get_mut::<Node>(anchor).unwrap().left = Val::Px(200.0);
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(left_top(&app), (Val::Px(200.0), Val::Px(120.0)));
    assert_ne!(left_top(&app), settled);
}

/// The toolbar of a selectable text does not cover the text, also if the
/// text is at the top of its parent. It is painted over what comes later.
#[test]
fn selectable_text_toolbars_do_not_cover_the_text() {
    for (space, above) in [(200.0, true), (0.0, false)] {
        let mut app = test_app_with_ui();
        let _ = app.register_interaction_primitives();
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                padding: UiRect::top(Val::Px(space)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                ..Default::default()
            })
            .id();
        let card = commands
            .spawn((
                Node {
                    width: Val::Px(400.0),
                    height: Val::Px(150.0),
                    flex_direction: FlexDirection::Column,
                    ..Default::default()
                },
                ChildOf(root),
            ))
            .id();
        let next = commands
            .spawn((
                Node {
                    width: Val::Px(400.0),
                    height: Val::Px(150.0),
                    ..Default::default()
                },
                ChildOf(root),
            ))
            .id();
        let text = UiSelectableText::new("hello world")
            .selection_toolbar(true)
            .spawn_into(&mut commands, Some(card));
        app.world_mut().flush();
        app.world_mut().get_mut::<Node>(text).unwrap().height = Val::Px(20.0);
        app.update();
        app.world_mut()
            .get_mut::<SelectableTextState>(text)
            .unwrap()
            .select_all();
        for _ in 0..5 {
            app.update();
        }
        let portal = app
            .world_mut()
            .query::<(Entity, &OverlayPortal)>()
            .single(app.world())
            .map(|(entity, portal)| portal.open.then_some(entity))
            .unwrap()
            .expect("open");
        let (text, toolbar) = (laid_out_rect(&app, text), laid_out_rect(&app, portal));
        assert!(toolbar.height() > 30.0, "the toolbar has a size");
        let gap = if above {
            text.min.y - toolbar.max.y
        } else {
            toolbar.min.y - text.max.y
        };
        assert!(
            (gap - 8.0).abs() < 1.5,
            "space {space}: toolbar {toolbar:?} next to the text {text:?}"
        );
        let stack = |entity: Entity| {
            app.world()
                .get::<ComputedStackIndex>(entity)
                .map(|index| index.0)
        };
        assert!(stack(portal) > stack(next), "space {space}: paint order");
    }
}

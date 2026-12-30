//! md-nav WP-12 acceptance tests (NAV-14, NAV-15, plus re-audit
//! NAV-08/09/10/11 in the same files): custom tabs, icon margin,
//! indicator padding, strip/label padding, per-tab heights, the
//! indicator-bottom framework default, the dropped fixed-tab minimum
//! width, and physics-driven strip dragging (clamping, bouncing
//! overscroll with spring-back, never-scrollable, `dragStartBehavior`,
//! wheel-then-drag on one offset). Flutter refs inline (`tabs.dart`).

use super::common::shared::node;
use super::common::{pointer, spawn_ui, test_app_with_keyboard, tick};
use super::{indicator_of, label_node, subtree, tab_items};

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerDrag, PointerDragEnd};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;
use bevy::ui::{ScrollPosition, UiRect, Val};
use bevy::ui_widgets::Activate;

use bevy_ui_foundation::{ScrollConfig, ScrollViewState};
use bevy_ui_material::components::navigation::destinations::Md3TabSpec;
use bevy_ui_material::components::navigation::{
    DragStartBehavior, Md3NavigationIcon, Md3TabItem, Md3Tabs, Md3TabsState, Md3TabsStyle,
    Md3TabsVariant, ScrollPhysics,
};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::layout::Md3ScrollViewport;

/// Tab slot entities of `strip`, ordered by tab index.
fn strip_items(app: &mut bevy::app::App, strip: Entity) -> Vec<Entity> {
    let mut items: Vec<(Entity, usize)> = tab_items(app)
        .into_iter()
        .filter(|(entity, _)| {
            // Slots sit under the strip directly (fixed) or under
            // its scrollable content wrapper.
            let mut cur = *entity;
            loop {
                let Some(parent) = app.world().get::<ChildOf>(cur).map(ChildOf::parent) else {
                    return false;
                };
                if parent == strip {
                    return true;
                }
                cur = parent;
            }
        })
        .collect();
    items.sort_by_key(|(_, index)| *index);
    items.into_iter().map(|(entity, _)| entity).collect()
}

#[test]
fn wp12_style_resolvers_match_flutter_defaults() {
    // Flutter defaults: `indicatorPadding` zero (`tabs.dart:1021`),
    // label padding 16 (`constants.dart:54`), M3 primary icon margin
    // bottom 2 (`tabs.dart:2872`), secondary 10 by the WP-12 plan,
    // clamping physics (`tabs.dart:2146-2155`), `dragStartBehavior`
    // start (`tabs.dart:1031`).
    let unset = Md3TabsStyle::default();
    assert_eq!(unset.resolved_indicator_bottom(), 0.0);
    assert_eq!(unset.resolved_indicator_padding_x_dp(), 0.0);
    assert_eq!(
        unset.resolved_icon_margin_dp(Md3TabsVariant::Primary),
        2.0,
        "primary margin (`TAB_ICON_MARGIN_PRIMARY_DP`, tabs.dart:2872)"
    );
    assert_eq!(
        unset.resolved_icon_margin_dp(Md3TabsVariant::Secondary),
        10.0,
        "secondary margin (`TAB_ICON_MARGIN_SECONDARY_DP`, WP-12 plan)"
    );
    assert_eq!(
        unset.resolved_label_padding_dp(),
        16.0,
        "label padding (`TAB_LABEL_PADDING_DP`, constants.dart:54)"
    );
    assert_eq!(unset.resolved_min_width_dp(true), 0.0);
    assert_eq!(unset.resolved_min_width_dp(false), 0.0);
    assert_eq!(unset.resolved_padding_horizontal_dp(), 0.0);
    assert_eq!(unset.resolved_scroll_physics(), ScrollPhysics::Clamping);
    assert_eq!(
        unset.resolved_drag_start_behavior(),
        DragStartBehavior::Start
    );

    // Explicit values win; fixed strips still resolve a zero minimum
    // (`Expanded` slots, `tabs.dart:2109-2111`).
    let configured = Md3TabsStyle {
        indicator_bottom_dp: Some(12.0),
        indicator_padding_x_dp: Some(3.0),
        icon_margin_dp: Some(6.0),
        label_padding_dp: Some(24.0),
        min_width_dp: Some(120.0),
        padding_horizontal_dp: Some(20.0),
        scroll_physics: Some(ScrollPhysics::Bouncing),
        drag_start_behavior: Some(DragStartBehavior::Down),
        ..Default::default()
    };
    assert_eq!(configured.resolved_indicator_bottom(), 12.0);
    assert_eq!(configured.resolved_indicator_padding_x_dp(), 3.0);
    assert_eq!(
        configured.resolved_icon_margin_dp(Md3TabsVariant::Primary),
        6.0
    );
    assert_eq!(
        configured.resolved_icon_margin_dp(Md3TabsVariant::Secondary),
        6.0
    );
    assert_eq!(configured.resolved_label_padding_dp(), 24.0);
    assert_eq!(configured.resolved_min_width_dp(true), 120.0);
    assert_eq!(configured.resolved_min_width_dp(false), 0.0);
    assert_eq!(configured.resolved_padding_horizontal_dp(), 20.0);
    assert_eq!(
        configured.resolved_scroll_physics(),
        ScrollPhysics::Bouncing
    );
    assert_eq!(
        configured.resolved_drag_start_behavior(),
        DragStartBehavior::Down
    );
}

#[test]
fn wp12_spawn_geometry_honours_paddings_and_icon_margin() {
    let mut app = test_app_with_keyboard();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([
            Md3TabSpec::icon_label(Md3IconId::Home, "A"),
            Md3TabSpec::icon_label(Md3IconId::Star, "B"),
        ])
        .variant(Md3TabsVariant::Secondary)
        .scrollable(true)
        .label_padding_dp(24.0)
        .min_width_dp(120.0)
        .indicator_padding_x_dp(4.0)
        .padding_horizontal_dp(20.0)
        .spawn(parent, theme)
    });
    app.update();

    // Strip padding lands on the root node (`TabBar.padding`).
    let root_node = node(&app, strip);
    assert_eq!(root_node.padding.left, Val::Px(20.0));
    assert_eq!(root_node.padding.right, Val::Px(20.0));

    let items = strip_items(&mut app, strip);
    let slot = node(&app, items[0]);
    // Scrollable builder minimum + label padding on the tab slot.
    assert_eq!(slot.min_width, Val::Px(120.0));
    assert_eq!(slot.padding, UiRect::horizontal(Val::Px(24.0)));

    // Icon bottom margin: secondary default is 10 dp (WP-12 plan), here
    // the strip default applies (no explicit `icon_margin_dp`).
    let icon = subtree(&app, items[0])
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3NavigationIcon>()
                .is_some()
        })
        .expect("tab icon");
    assert_eq!(node(&app, icon).margin.bottom, Val::Px(10.0));

    // Secondary indicator (tab size) spans the slot deflated only by
    // the 4 dp indicator padding; the 24 dp label padding does not
    // inset it (`material/tabs.dart:610-629`).
    let indicator = indicator_of(&app, items[0]).expect("secondary indicator");
    let indicator_node = node(&app, indicator);
    assert_eq!(indicator_node.left, Val::Px(4.0));
    assert_eq!(indicator_node.right, Val::Px(4.0));
    assert_eq!(indicator_node.bottom, Val::Px(0.0));

    // Explicit strip icon margin wins over the variant default.
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([Md3TabSpec::icon_label(Md3IconId::Home, "A")])
            .icon_margin_dp(6.0)
            .spawn(parent, theme)
    });
    app.update();
    let items = strip_items(&mut app, strip);
    let icon = subtree(&app, items[0])
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3NavigationIcon>()
                .is_some()
        })
        .expect("tab icon");
    assert_eq!(node(&app, icon).margin.bottom, Val::Px(6.0));
}

#[test]
fn wp12_primary_indicator_padding_shrinks_the_spawned_bar() {
    let mut app = test_app_with_keyboard();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"])
            .indicator_padding_x_dp(3.0)
            .spawn(parent, theme)
    });
    app.update();
    let items = strip_items(&mut app, strip);
    let indicator = indicator_of(&app, items[0]).expect("primary indicator");
    let indicator_node = node(&app, indicator);
    // The centred 24 dp fallback bar deflates by 3 dp on both sides.
    // Bottom is -3: the pill-half node shifted down by its radius
    // (painted bottom edge at the strip bottom, see `tab_custom`).
    assert_eq!(indicator_node.width, Val::Px(18.0));
    assert_eq!(indicator_node.margin.left, Val::Px(-9.0));
    assert_eq!(indicator_node.bottom, Val::Px(-3.0));
}

#[test]
fn wp12_per_tab_height_feeds_the_strip_maximum() {
    // `TabBar.preferredSize` is the maximum tab height plus the raw
    // layout weight (`tabs.dart:1509-1516`): a 64 dp tab beside a 46 dp
    // tab makes a 66 dp strip; a single icon-and-label tab makes 74 dp.
    let mut app = test_app_with_keyboard();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([
            Md3TabSpec::label("A").height_dp(64.0),
            Md3TabSpec::label("B"),
        ])
        .spawn(parent, theme)
    });
    app.update();
    assert_eq!(node(&app, strip).height, Val::Px(66.0));
    assert_eq!(
        Md3TabSpec::label("A").height_dp(64.0).explicit_height_dp(),
        Some(64.0)
    );

    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([
            Md3TabSpec::icon_label(Md3IconId::Home, "A"),
            Md3TabSpec::label("B"),
        ])
        .spawn(parent, theme)
    });
    app.update();
    assert_eq!(node(&app, strip).height, Val::Px(74.0));
}

#[test]
fn wp12_custom_tab_is_reparented_and_selectable() {
    let mut app = test_app_with_keyboard();
    let custom = app
        .world_mut()
        .spawn((
            Node {
                width: Val::Px(36.0),
                height: Val::Px(36.0),
                ..Default::default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([Md3TabSpec::label("A"), Md3TabSpec::custom(custom)])
            .spawn(parent, theme)
    });
    app.update();

    let items = strip_items(&mut app, strip);
    assert_eq!(items.len(), 2);
    let item = app
        .world()
        .entity(items[1])
        .get::<Md3TabItem>()
        .expect("custom tab item");
    assert_eq!(item.custom, Some(custom));
    assert_eq!(item.label, "Tab 2 of 2");

    // The host entity now lives under the custom tab's content slot.
    let mut ancestor = Some(custom);
    let mut found = false;
    while let Some(entity) = ancestor {
        if entity == items[1] {
            found = true;
            break;
        }
        ancestor = app.world().get::<ChildOf>(entity).map(ChildOf::parent);
    }
    assert!(found, "custom entity is nested under its tab slot");
    assert!(
        label_node(&app, items[1]).is_none(),
        "a custom tab spawns no visible text label"
    );

    // Semantic activation selects it through the normal tab observer.
    app.world_mut().trigger(Activate { entity: items[1] });
    app.update();
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Md3TabsState>()
            .expect("tabs state")
            .selected_index,
        1
    );
}

/// Spawns a scrollable strip and declares the logical extents the
/// existing scrollable-tab tests drive by hand (900 dp content in a
/// 300 dp viewport, so the legal offset range is `0..=600`).
fn scrollable_strip(app: &mut bevy::app::App, physics: ScrollPhysics) -> Entity {
    let strip = spawn_ui(app, |parent, theme| {
        Md3Tabs::new(["One", "Two", "Three", "Four"])
            .variant(Md3TabsVariant::Secondary)
            .scrollable(true)
            .scroll_physics(physics)
            .spawn(parent, theme)
    });
    app.update();
    let mut viewport = app
        .world_mut()
        .get_mut::<Md3ScrollViewport>(strip)
        .expect("viewport");
    viewport.content_size = bevy::math::Vec2::new(900.0, 48.0);
    viewport.viewport_size = bevy::math::Vec2::new(300.0, 48.0);
    viewport.offset = bevy::math::Vec2::ZERO;
    app.update();
    strip
}

fn drag_strip(app: &mut bevy::app::App, strip: Entity, distance_x: f32, delta_x: f32) {
    app.world_mut().trigger(PointerDrag {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(distance_x, 0.0),
        delta: bevy::math::Vec2::new(delta_x, 0.0),
    });
    app.update();
}

/// Touch variant of [`drag_strip`]: the touch hit slop is 18 dp where
/// the shared mouse pointer's precise slop is ~1 dp.
fn drag_strip_touch(app: &mut bevy::app::App, strip: Entity, distance_x: f32, delta_x: f32) {
    let mut touch = pointer();
    touch.id = bevy::picking::pointer::PointerId::Touch(1);
    app.world_mut().trigger(PointerDrag {
        entity: strip,
        pointer: touch,
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(distance_x, 0.0),
        delta: bevy::math::Vec2::new(delta_x, 0.0),
    });
    app.update();
}

fn viewport_offset_x(app: &bevy::app::App, strip: Entity) -> f32 {
    app.world()
        .entity(strip)
        .get::<Md3ScrollViewport>()
        .expect("viewport")
        .offset
        .x
}

#[test]
fn wp12_bouncing_drag_overshoots_and_springs_back_on_release() {
    let mut app = test_app_with_keyboard();
    let strip = scrollable_strip(&mut app, ScrollPhysics::Bouncing);

    // The builder physics materialized onto config, state, and the
    // viewport bounce flag (`TabBar.physics`, `tabs.dart:2146-2155`).
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<ScrollConfig>()
            .expect("config")
            .physics,
        ScrollPhysics::Bouncing
    );
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<ScrollViewState>()
            .expect("state")
            .physics,
        ScrollPhysics::Bouncing
    );
    assert!(
        app.world()
            .entity(strip)
            .get::<Md3ScrollViewport>()
            .expect("viewport")
            .bounce
    );

    // Finger right from offset 0 rubber-bands past the leading edge
    // (`BouncingScrollPhysics.applyPhysicsToUserOffset`,
    // `widgets/scroll_physics.dart`). The first sample is the
    // pre-acceptance travel `DragStartBehavior.start` discards
    // (`gestures/monodrag.dart:801-812`); the second applies.
    drag_strip(&mut app, strip, 300.0, 300.0);
    drag_strip(&mut app, strip, 600.0, 300.0);
    let overshot = viewport_offset_x(&app, strip);
    assert!(
        overshot < 0.0,
        "bouncing drag sits past the leading edge, got {overshot}"
    );

    // Release starts the foundation spring back to the edge (0).
    app.world_mut().trigger(PointerDragEnd {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(300.0, 0.0),
    });
    app.update();
    tick(&mut app, Duration::from_millis(100));
    let mid = viewport_offset_x(&app, strip);
    assert!(
        mid > overshot && mid < 0.0,
        "spring-back travels from {overshot} towards 0, got {mid}"
    );

    let mut settled = false;
    for _ in 0..20 {
        tick(&mut app, Duration::from_millis(100));
        if viewport_offset_x(&app, strip) == 0.0 {
            settled = true;
            break;
        }
    }
    assert!(
        settled,
        "spring-back settles exactly on the edge within 2 s"
    );
}

#[test]
fn wp12_never_scrollable_drag_rejects_and_clamping_drag_clamps() {
    let mut app = test_app_with_keyboard();
    let strip = scrollable_strip(&mut app, ScrollPhysics::NeverScrollable);
    drag_strip(&mut app, strip, -200.0, -200.0);
    assert_eq!(
        viewport_offset_x(&app, strip),
        0.0,
        "never-scrollable never moves"
    );

    let strip = scrollable_strip(&mut app, ScrollPhysics::Clamping);
    drag_strip(&mut app, strip, 200.0, 200.0);
    assert_eq!(
        viewport_offset_x(&app, strip),
        0.0,
        "clamping rejects past-edge travel"
    );
    drag_strip(&mut app, strip, -1000.0, -1000.0);
    assert_eq!(
        viewport_offset_x(&app, strip),
        600.0,
        "clamps at max offset 900 - 300"
    );
}

#[test]
fn wp12_wheel_offset_is_the_drag_base() {
    // Wheel input lands on the foundation state/`ScrollPosition`
    // (`ScrollViewState::scroll_by`, the wheel path); a following drag
    // continues from that live offset instead of a stale viewport copy
    // (`tabs.dart:2146-2155` single scrollable, WP-12 NAV-15).
    let mut app = test_app_with_keyboard();
    let strip = scrollable_strip(&mut app, ScrollPhysics::Clamping);
    {
        let mut state = app
            .world_mut()
            .get_mut::<ScrollViewState>(strip)
            .expect("scroll state");
        state.offset.x = 100.0;
    }
    app.world_mut()
        .entity_mut(strip)
        .insert(ScrollPosition(bevy::math::Vec2::new(100.0, 0.0)));
    app.update();

    // First sample crosses the slop and is discarded under the default
    // `DragStartBehavior.start`; the incremental sample applies.
    drag_strip(&mut app, strip, -60.0, -60.0);
    drag_strip(&mut app, strip, -120.0, -60.0);
    assert_eq!(
        viewport_offset_x(&app, strip),
        160.0,
        "drag continues from the wheel offset 100 by its own 60 dp"
    );
}

#[test]
fn wp12_drag_start_behavior_down_replays_total_travel_once() {
    // `TabBar.dragStartBehavior` (`tabs.dart:1031`): `down` starts at the
    // down position, so the first event replays the total distance;
    // `start` (default) debits the pre-acceptance travel.
    let mut app = test_app_with_keyboard();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["One", "Two", "Three", "Four"])
            .scrollable(true)
            .drag_start_behavior(DragStartBehavior::Down)
            .spawn(parent, theme)
    });
    app.update();
    {
        let mut viewport = app
            .world_mut()
            .get_mut::<Md3ScrollViewport>(strip)
            .expect("viewport");
        viewport.content_size = bevy::math::Vec2::new(900.0, 48.0);
        viewport.viewport_size = bevy::math::Vec2::new(300.0, 48.0);
    }
    app.update();

    // First event: total travel 50 dp, incremental delta only 10 dp.
    drag_strip(&mut app, strip, -50.0, -10.0);
    assert_eq!(viewport_offset_x(&app, strip), 50.0);
    // Later events in the same gesture use incremental deltas only.
    drag_strip(&mut app, strip, -70.0, -20.0);
    assert_eq!(viewport_offset_x(&app, strip), 70.0);

    app.world_mut().trigger(PointerDragEnd {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-70.0, 0.0),
    });
    app.update();
    // A fresh gesture replays its total travel again.
    drag_strip(&mut app, strip, -30.0, -5.0);
    assert_eq!(viewport_offset_x(&app, strip), 100.0);
}

#[test]
fn wp12_drag_start_behavior_start_discards_pre_acceptance_travel() {
    // Flutter's default `DragStartBehavior.start`
    // (`TabBar.dragStartBehavior`, `material/tabs.dart:1031`): the drag
    // recognizer accumulates travel while the gesture is possible and
    // `_checkDrag` discards the pending offset on acceptance
    // (`gestures/monodrag.dart:801-812`). Bevy's first `PointerDrag`
    // delta is that pending travel (measured from the press), so the
    // strip must apply nothing until the slop break, nothing on the
    // breaking sample, and incremental deltas afterwards.
    let mut app = test_app_with_keyboard();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["One", "Two", "Three", "Four"])
            .scrollable(true)
            .spawn(parent, theme)
    });
    app.update();
    {
        let mut viewport = app
            .world_mut()
            .get_mut::<Md3ScrollViewport>(strip)
            .expect("viewport");
        viewport.content_size = bevy::math::Vec2::new(900.0, 48.0);
        viewport.viewport_size = bevy::math::Vec2::new(300.0, 48.0);
    }
    app.update();
    assert_eq!(viewport_offset_x(&app, strip), 0.0);

    // Sub-slop travel applies nothing (touch hit slop 18 dp).
    drag_strip_touch(&mut app, strip, -10.0, -10.0);
    assert_eq!(viewport_offset_x(&app, strip), 0.0);
    // The breaking sample's pending travel is discarded.
    drag_strip_touch(&mut app, strip, -40.0, -30.0);
    assert_eq!(
        viewport_offset_x(&app, strip),
        0.0,
        "start discards the pre-acceptance travel"
    );
    // Later samples apply their incremental deltas only.
    drag_strip_touch(&mut app, strip, -100.0, -60.0);
    assert_eq!(viewport_offset_x(&app, strip), 60.0);
    drag_strip_touch(&mut app, strip, -160.0, -60.0);
    assert_eq!(viewport_offset_x(&app, strip), 120.0);
}

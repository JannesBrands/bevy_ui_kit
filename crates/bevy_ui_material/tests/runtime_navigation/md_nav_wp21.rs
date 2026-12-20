//! md-nav WP-21-1 acceptance tests (NAV-01 + NAV-02):
//! the default drawer reveal is Flutter's
//! `Align(widthFactor: _controller.value)` allocation
//! (`material/drawer.dart:721-730`, `:642-645`) — the panel `Node`
//! allocates `progress × width_dp` (304 dp default, `drawer.dart:61`)
//! at identity transform, so content re-lays out in the factored
//! width instead of sliding (`Translation`) or painting squeezed
//! (`Squeeze`, WP-15). The modal drawer scrim defaults to Flutter's
//! `Colors.black54` (0.54, `drawer.dart:694`); the M3 scrim token
//! (0.32) remains an explicit opt-in. Settle, fling, and edge-drag
//! geometry stay mode-agnostic (finger travel maps to progress over
//! the configured width, `drawer.dart:663-679,742-745`).

use super::common::{
    current_theme, destinations, pointer, scrims, spawn_ui, test_app_with_keyboard,
    test_app_with_ui, tick,
};
use super::finish_drawer_settle;

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::math::Vec2;
use bevy::picking::events::{PointerDrag, PointerDragEnd};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;
use bevy::ui::{
    BackgroundColor, Display, FlexDirection, JustifyContent, UiGlobalTransform, UiTransform, Val,
};

use bevy_ui_material::components::containment::{BOTTOM_SHEET_BARRIER_ALPHA, MODAL_SCRIM_ALPHA};
use bevy_ui_material::components::navigation::{
    Md3NavigationDrawer, Md3NavigationDrawerEdgeStrip, Md3NavigationDrawerPlacement,
    Md3NavigationDrawerScrimStyle, Md3NavigationDrawerVariant, Md3NavigationScrim,
    Md3NavigationState, NAVIGATION_DRAWER_SCRIM_OPACITY, NAVIGATION_SCRIM_OPACITY,
};

/// The drawer's painted transform.
fn transform(app: &bevy::app::App, drawer: Entity) -> UiTransform {
    *app.world()
        .entity(drawer)
        .get::<UiTransform>()
        .expect("drawer transform")
}

/// Allocated panel width in dp (`Node.width`, the widthFactor slot).
fn allocated_width(app: &bevy::app::App, drawer: Entity) -> f32 {
    match app
        .world()
        .entity(drawer)
        .get::<Node>()
        .expect("drawer node")
        .width
    {
        Val::Px(w) => w,
        other => panic!("panel width in pixels, got {other:?}"),
    }
}

/// Fires one primary-button drag event on `entity` and runs a frame.
fn drag(app: &mut bevy::app::App, entity: Entity, delta: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: delta,
        delta,
    });
    app.update();
}

/// Releases a drag on `entity` and settles the drawer transition.
fn release_and_settle(app: &mut bevy::app::App, entity: Entity, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance,
    });
    finish_drawer_settle(app);
}

/// Returns the closed drawer's edge-drag strip.
fn edge_strip(app: &mut bevy::app::App) -> Entity {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<Md3NavigationDrawerEdgeStrip>>();
    query.iter(world).next().expect("edge strip")
}

/// Returns the scrim fill alpha of `drawer`'s modal scrim.
fn scrim_alpha(app: &mut bevy::app::App, drawer: Entity) -> f32 {
    let scrim = scrims(app)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3NavigationScrim>()
                .is_some_and(|scrim| scrim.owner == drawer)
        })
        .expect("modal scrim");
    app.world()
        .entity(scrim)
        .get::<BackgroundColor>()
        .expect("scrim fill")
        .0
        .to_srgba()
        .alpha
}

#[test]
fn wp21_default_width_factor_at_half_drag_allocates_half_width() {
    // No `reveal_mode` call: NAV-01 makes the widthFactor allocation
    // the default (Flutter `drawer.dart:725`).
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .spawn(parent, theme)
    });
    app.update();

    // Closed widthFactor: zero allocation, identity transform (no
    // slide offset, no squeeze scale), hidden by display.
    assert_eq!(
        allocated_width(&app, drawer),
        0.0,
        "closed panel allocates 0 dp"
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .max_width,
        Val::Px(0.0)
    );
    let closed = transform(&app, drawer);
    assert_eq!(
        closed.translation.x,
        Val::Px(0.0),
        "widthFactor never slides"
    );
    assert_eq!(closed.scale.x, 1.0, "widthFactor never distorts");
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .display,
        Display::None
    );

    // Drag the panel 152 dp right: progress 152/304 = 0.5 allocates
    // exactly half of Flutter's 304 dp (`drawer.dart:61,725`) on the
    // `Node`, with the transform still at identity.
    drag(&mut app, drawer, Vec2::new(152.0, 0.0));
    let halved_width = allocated_width(&app, drawer);
    assert!(
        (halved_width - 152.0).abs() < 1e-3,
        "half progress allocates 152 dp, got {halved_width}"
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .max_width,
        Val::Px(152.0),
        "max_width tracks the factored allocation"
    );
    let halved = transform(&app, drawer);
    assert_eq!(
        halved.translation.x,
        Val::Px(0.0),
        "the widthFactor panel never slides"
    );
    assert_eq!(halved.scale.x, 1.0, "the widthFactor panel never scales");
    assert_eq!(halved.scale.y, 1.0);
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .display,
        Display::Flex,
        "the panel mounts as soon as the drag reveals it"
    );

    // Release settles open to the full allocation both modes share.
    release_and_settle(&mut app, drawer, Vec2::new(152.0, 0.0));
    assert_eq!(allocated_width(&app, drawer), 304.0);
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open
    );
}

#[test]
fn wp21_width_factor_settle_allocates_between_the_ends_and_reopens_mid_close() {
    // The 246 ms settle (`drawer.dart:68`) drives the allocation in
    // both directions; a reopen mid-close continues from the current
    // allocation instead of restarting at an end.
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(allocated_width(&app, drawer), 304.0);

    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(false);
    tick(&mut app, Duration::from_millis(100));
    let closing = allocated_width(&app, drawer);
    assert!(
        closing > 0.0 && closing < 304.0,
        "mid-close allocation is part-way, got {closing}"
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("closing drawer node")
            .display,
        Display::Flex,
        "mid-close the panel is still mounted"
    );

    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(true);
    tick(&mut app, Duration::from_millis(100));
    let reopening = allocated_width(&app, drawer);
    assert!(
        reopening > closing && reopening < 304.0,
        "reopening continues mid-flight, got {reopening} after {closing}"
    );

    finish_drawer_settle(&mut app);
    assert_eq!(allocated_width(&app, drawer), 304.0);

    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(false);
    finish_drawer_settle(&mut app);
    assert_eq!(allocated_width(&app, drawer), 0.0);
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("closed drawer node")
            .display,
        Display::None,
        "the panel hides only when the allocation reaches zero"
    );
}

#[test]
fn wp21_width_factor_edge_strip_drag_allocates_with_the_finger() {
    // Edge-drag geometry is mode-agnostic (WP-15): finger travel maps
    // to progress over the configured width (`drawer.dart:663-679`);
    // only the painting differs — here the allocation itself.
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .spawn(parent, theme)
    });
    app.update();
    let strip = edge_strip(&mut app);

    drag(&mut app, strip, Vec2::new(152.0, 0.0));
    let halved_width = allocated_width(&app, drawer);
    assert!(
        (halved_width - 152.0).abs() < 1e-3,
        "the strip drag allocates half width with the finger, got {halved_width}"
    );
    let halved = transform(&app, drawer);
    assert_eq!(halved.translation.x, Val::Px(0.0));
    assert_eq!(halved.scale.x, 1.0);

    // Release flings the allocation open like the slide settles.
    app.world_mut().trigger(PointerDragEnd {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(152.0, 0.0),
    });
    finish_drawer_settle(&mut app);
    assert_eq!(allocated_width(&app, drawer), 304.0);
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open
    );
}

#[test]
fn wp21_width_factor_allocates_fraction_of_a_custom_width() {
    // `Drawer.width` (`drawer.dart:276`) scales the allocation: half
    // progress of a 240 dp drawer allocates 120 dp.
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .width_dp(240.0)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(allocated_width(&app, drawer), 0.0);

    drag(&mut app, drawer, Vec2::new(120.0, 0.0));
    let halved_width = allocated_width(&app, drawer);
    assert!(
        (halved_width - 120.0).abs() < 1e-3,
        "half progress of 240 dp allocates 120 dp, got {halved_width}"
    );
}

/// Spawns an open default-mode drawer in a real-layout slot anchored
/// at `justify` and returns `(app, drawer)`.
fn real_layout_drawer(
    placement: Md3NavigationDrawerPlacement,
    justify: JustifyContent,
) -> (bevy::app::App, Entity) {
    let mut app = test_app_with_ui();
    let theme = current_theme(&app);
    let mut drawer = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                flex_direction: FlexDirection::Row,
                justify_content: justify,
                ..Default::default()
            })
            .id();
        commands.entity(root).with_children(|parent| {
            drawer = Md3NavigationDrawer::new(destinations(3))
                .variant(Md3NavigationDrawerVariant::Modal)
                .placement(placement)
                .open(true)
                .spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    app.update();
    app.update();
    (app, drawer)
}

/// Painted `(left, right)` span of the drawer in real layout.
///
/// Bevy's `UiGlobalTransform` affine pivots on the node's centre, so
/// the geometric edges are the local `(±width/2, −height/2)` corners
/// (the WP-15 squeeze test's pivot-relative span is not used here).
fn painted_span(app: &bevy::app::App, drawer: Entity) -> (f32, f32) {
    let world = app.world();
    let affine = world
        .get::<UiGlobalTransform>(drawer)
        .expect("drawer global transform")
        .affine();
    let size = world
        .entity(drawer)
        .get::<bevy::ui::ComputedNode>()
        .expect("drawer computed node")
        .size();
    (
        affine
            .transform_point2(Vec2::new(-size.x / 2.0, -size.y / 2.0))
            .x,
        affine
            .transform_point2(Vec2::new(size.x / 2.0, -size.y / 2.0))
            .x,
    )
}

#[test]
fn wp21_width_factor_visual_bounds_relayout_at_the_docked_edges_in_real_layout() {
    // End-docked (FlexEnd host, the Bevy analogue of Flutter's outer
    // `Align` at `centerEnd`, `drawer.dart:642-645`): closing must
    // keep the right visual edge glued to the slot's right edge while
    // the allocated (ComputedNode) width itself shrinks — content
    // re-lays out instead of scaling (Squeeze) or translating with a
    // constant 304 dp layout width (Translation).
    let (mut app, drawer) =
        real_layout_drawer(Md3NavigationDrawerPlacement::End, JustifyContent::FlexEnd);
    let (open_left, open_right) = painted_span(&app, drawer);
    let open_width = open_right - open_left;
    assert!(
        (open_width - 304.0).abs() < 1.0,
        "the open panel paints at full width, got {open_width}"
    );

    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(false);
    tick(&mut app, Duration::from_millis(100));
    app.update();
    let (mid_left, mid_right) = painted_span(&app, drawer);
    let mid_width = mid_right - mid_left;
    assert!(
        (mid_right - open_right).abs() < 1.0,
        "the right edge stays anchored while closing: open right {open_right}, mid {mid_right}"
    );
    assert!(
        mid_left > open_left + 1.0 && mid_width < open_width - 1.0,
        "the factored span is narrower and inset from the left: {mid_left}..{mid_right}"
    );
    // Re-layout proof: the computed width itself shrank and the
    // transform stayed at identity (no squeeze scale, no slide).
    let computed_width = app
        .world()
        .entity(drawer)
        .get::<bevy::ui::ComputedNode>()
        .expect("drawer computed node")
        .size()
        .x;
    assert!(
        computed_width < 303.0 && computed_width > 0.0,
        "mid-close the layout width itself shrank, got {computed_width}"
    );
    let mid_transform = transform(&app, drawer);
    assert_eq!(
        mid_transform.scale.x, 1.0,
        "widthFactor relayouts instead of scaling"
    );
    assert_eq!(mid_transform.translation.x, Val::Px(0.0));

    // Start-docked (FlexStart host): the left edge stays anchored and
    // the right edge travels left as the allocation shrinks.
    let (mut app, drawer) = real_layout_drawer(
        Md3NavigationDrawerPlacement::Start,
        JustifyContent::FlexStart,
    );
    let (open_left, open_right) = painted_span(&app, drawer);
    app.world_mut()
        .entity_mut(drawer)
        .get_mut::<Md3NavigationState>()
        .expect("drawer state")
        .set_drawer_open(false);
    tick(&mut app, Duration::from_millis(100));
    app.update();
    let (mid_left, mid_right) = painted_span(&app, drawer);
    assert!(
        (mid_left - open_left).abs() < 1.0,
        "the left edge stays anchored while closing: open left {open_left}, mid {mid_left}"
    );
    assert!(
        mid_right < open_right - 1.0 && mid_right > mid_left,
        "the factored span shrinks from the docked edge: {mid_left}..{mid_right}"
    );
}

#[test]
fn wp21_drawer_scrim_defaults_to_black54() {
    // NAV-02 constants: drawer/bottom-sheet routes default to
    // `Colors.black54` (0.54); the M3 scrim token stays at 0.32.
    // (`to_bits` equality: exact constant values, no float compare.)
    assert_eq!(NAVIGATION_DRAWER_SCRIM_OPACITY.to_bits(), 0.54f32.to_bits());
    assert_eq!(NAVIGATION_SCRIM_OPACITY.to_bits(), 0.32f32.to_bits());
    assert_eq!(BOTTOM_SHEET_BARRIER_ALPHA.to_bits(), 0.54f32.to_bits());
    assert_eq!(MODAL_SCRIM_ALPHA.to_bits(), 0.32f32.to_bits());
    assert_eq!(
        Md3NavigationDrawerScrimStyle::default().alpha.to_bits(),
        NAVIGATION_DRAWER_SCRIM_OPACITY.to_bits(),
        "the style default is the black54 route default"
    );

    // Spawned-open modal drawer: the scrim paints black at 0.54
    // (`drawer.dart:694-698`, progress 1 multiplies nothing away).
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .spawn(parent, theme)
    });
    app.update();
    let alpha = scrim_alpha(&mut app, drawer);
    assert!(
        (alpha - 0.54).abs() < 1e-4,
        "the default modal drawer scrim is Colors.black54, got {alpha}"
    );

    // Runtime-opened drawer: the scrim spawned by the surface sync
    // reuses the configured (default black54) style after settling.
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .spawn(parent, theme)
    });
    app.update();
    app.world_mut()
        .entity_mut(drawer)
        .insert(Md3NavigationState::new(0).with_drawer_open(true));
    finish_drawer_settle(&mut app);
    let alpha = scrim_alpha(&mut app, drawer);
    assert!(
        (alpha - 0.54).abs() < 1e-3,
        "the runtime-spawned scrim settles at black54, got {alpha}"
    );

    // Explicit token opt-in still wins: `.scrim_alpha(0.32)` paints
    // the M3 scrim token instead of the route default.
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(true)
            .scrim_alpha(NAVIGATION_SCRIM_OPACITY)
            .spawn(parent, theme)
    });
    app.update();
    let alpha = scrim_alpha(&mut app, drawer);
    assert!(
        (alpha - 0.32).abs() < 1e-4,
        "an explicit scrim_alpha(0.32) keeps the M3 token, got {alpha}"
    );
}

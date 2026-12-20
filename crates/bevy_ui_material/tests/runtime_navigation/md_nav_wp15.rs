//! md-nav WP-15 acceptance tests (NAV-13, `UMSETZEN-VEREINFACHT`):
//! the opt-in drawer squeeze reveal mirrors Flutter's
//! `Align(widthFactor: _controller.value)` (`material/drawer.dart:721-730`)
//! as `UiTransform.scale.x = progress` at constant layout width, while
//! the opt-in translation slide stays snapshot-identical. Since md-nav
//! WP-21-1 (NAV-01) the default reveal is the width-factor allocation
//! itself (see `md_nav_wp21`); drag and fling geometry are
//! mode-agnostic (finger travel maps to progress over the configured
//! drawer width, `drawer.dart:61,663-679,742-745`).

use super::common::{
    current_theme, destinations, pointer, spawn_ui, test_app_with_keyboard, test_app_with_ui, tick,
};
use super::finish_drawer_settle;

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::math::Vec2;
use bevy::picking::events::{PointerDrag, PointerDragEnd};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;
use bevy::ui::{Display, FlexDirection, JustifyContent, UiGlobalTransform, UiTransform, Val};

use bevy_ui_material::components::navigation::{
    Md3NavigationDrawer, Md3NavigationDrawerEdgeStrip, Md3NavigationDrawerPlacement,
    Md3NavigationDrawerRevealMode, Md3NavigationDrawerVariant, Md3NavigationState,
};
use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};

/// The drawer's painted transform.
fn transform(app: &bevy::app::App, drawer: Entity) -> UiTransform {
    *app.world()
        .entity(drawer)
        .get::<UiTransform>()
        .expect("drawer transform")
}

/// Horizontal pixel translation of the drawer panel.
fn translation_x(app: &bevy::app::App, drawer: Entity) -> f32 {
    match transform(app, drawer).translation.x {
        Val::Px(x) => x,
        other => panic!("translation in pixels, got {other:?}"),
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

#[test]
fn wp15_reveal_mode_defaults_to_width_factor() {
    // NAV-01 verdict (md-nav WP-21-1, superseding the WP-15
    // `UMSETZEN-VEREINFACHT` default): Flutter's width-factor
    // allocation is the default reveal; Translation and Squeeze are
    // opt-ins. The mode predicates stay mutually exclusive.
    assert_eq!(
        Md3NavigationDrawerRevealMode::default(),
        Md3NavigationDrawerRevealMode::WidthFactor
    );
    assert_eq!(
        Md3NavigationDrawerRevealMode::ALL,
        [
            Md3NavigationDrawerRevealMode::WidthFactor,
            Md3NavigationDrawerRevealMode::Translation,
            Md3NavigationDrawerRevealMode::Squeeze
        ]
    );
    assert!(Md3NavigationDrawerRevealMode::WidthFactor.is_width_factor());
    assert!(!Md3NavigationDrawerRevealMode::WidthFactor.is_squeeze());
    assert!(!Md3NavigationDrawerRevealMode::WidthFactor.is_translation());
    assert!(!Md3NavigationDrawerRevealMode::Translation.is_squeeze());
    assert!(Md3NavigationDrawerRevealMode::Translation.is_translation());
    assert!(Md3NavigationDrawerRevealMode::Squeeze.is_squeeze());
}

#[test]
fn wp15_squeeze_at_half_progress_scales_without_translation() {
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .reveal_mode(Md3NavigationDrawerRevealMode::Squeeze)
            .spawn(parent, theme)
    });
    app.update();

    // Closed squeeze: fully scaled away at the docked (left) edge — no
    // translation, and the layout width stays at Flutter's 304 dp
    // (`drawer.dart:61`).
    let closed = transform(&app, drawer);
    assert_eq!(closed.scale.x, 0.0, "closed squeeze scales to zero width");
    assert_eq!(closed.translation.x, Val::Px(0.0));
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .width,
        Val::Px(304.0),
        "the panel width stays constant in squeeze mode"
    );

    // Drag the panel 152 dp right: progress 152/304 = 0.5, held by the
    // drag. Flutter's width-factor reveal (`drawer.dart:725`) occupies
    // half the width from the docked edge; the squeeze paints exactly
    // that as scale.x with zero slide translation.
    drag(&mut app, drawer, Vec2::new(152.0, 0.0));
    let halved = transform(&app, drawer);
    assert!(
        (halved.scale.x - 0.5).abs() < 1e-4,
        "half progress scales the panel to 0.5, got {}",
        halved.scale.x
    );
    assert_eq!(halved.scale.y, 1.0);
    assert_eq!(
        halved.translation.x,
        Val::Px(0.0),
        "the squeeze never slides the panel"
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .width,
        Val::Px(304.0),
        "layout width is constant while the painted width squeezes"
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .display,
        Display::Flex,
        "the panel mounts as soon as the drag reveals it"
    );

    // The fling/settle path is mode-agnostic: releasing settles open
    // to the identity transform both modes share.
    release_and_settle(&mut app, drawer, Vec2::new(152.0, 0.0));
    let open = transform(&app, drawer);
    assert_eq!(open.scale.x, 1.0);
    assert_eq!(open.translation.x, Val::Px(0.0));
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open
    );
}

#[test]
fn wp15_translation_mode_keeps_the_existing_slide_snapshot() {
    // Explicit Translation opt-in (the WP-21-1 default is WidthFactor):
    // the pre-WP-15 slide must be bit-identical (closed rests one
    // width off the edge, half drag halves the remaining offset,
    // scale stays untouched at 1, layout width stays 304).
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .reveal_mode(Md3NavigationDrawerRevealMode::Translation)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(translation_x(&app, drawer), -304.0);
    assert_eq!(transform(&app, drawer).scale.x, 1.0);

    drag(&mut app, drawer, Vec2::new(152.0, 0.0));
    let halved = transform(&app, drawer);
    assert!(
        (translation_x(&app, drawer) - (-152.0)).abs() < 2.0,
        "the slide keeps its snapshot geometry, got {}",
        translation_x(&app, drawer)
    );
    assert_eq!(halved.scale.x, 1.0, "translation mode never scales");

    release_and_settle(&mut app, drawer, Vec2::new(152.0, 0.0));
    assert_eq!(translation_x(&app, drawer), 0.0);
    assert_eq!(transform(&app, drawer).scale.x, 1.0);
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open
    );
}

#[test]
fn wp15_squeeze_edge_strip_drag_tracks_the_finger_and_flings_open() {
    // WP-15 step 3: edge-drag geometry is unchanged — finger travel
    // still maps to progress over the drawer width (`drawer.dart:663-679`);
    // only the painting of that progress differs.
    let mut app = test_app_with_keyboard();
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .reveal_mode(Md3NavigationDrawerRevealMode::Squeeze)
            .spawn(parent, theme)
    });
    app.update();
    let strip = edge_strip(&mut app);

    drag(&mut app, strip, Vec2::new(152.0, 0.0));
    let halved = transform(&app, drawer);
    assert!(
        (halved.scale.x - 0.5).abs() < 1e-4,
        "the strip drag squeezes the panel with the finger, got {}",
        halved.scale.x
    );
    assert_eq!(halved.translation.x, Val::Px(0.0));

    // Release flings the squeeze open exactly like the slide settles.
    app.world_mut().trigger(PointerDragEnd {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(152.0, 0.0),
    });
    tick(&mut app, Duration::from_millis(100));
    let settling = transform(&app, drawer).scale.x;
    assert!(
        settling > 0.5 && settling < 1.0,
        "the fling continues the squeeze, got {settling}"
    );
    finish_drawer_settle(&mut app);
    let open = transform(&app, drawer);
    assert_eq!(open.scale.x, 1.0);
    assert_eq!(open.translation.x, Val::Px(0.0));
    assert!(
        app.world()
            .entity(drawer)
            .get::<Md3NavigationState>()
            .expect("drawer state")
            .drawer_open
    );
}

#[test]
fn wp15_squeeze_anchors_the_right_edge_in_rtl_with_custom_width() {
    // RTL start docks right (`drawer.dart:642-645` inner alignment):
    // Bevy scales about the top-left corner, so the squeeze shifts by
    // the remaining width to keep the panel's outer edge on the
    // docked edge. A custom 240 dp width halves to a 120 dp shift.
    let mut app = test_app_with_keyboard();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .variant(Md3NavigationDrawerVariant::Modal)
            .open(false)
            .width_dp(240.0)
            .reveal_mode(Md3NavigationDrawerRevealMode::Squeeze)
            .spawn(parent, theme)
    });
    app.update();
    let closed = transform(&app, drawer);
    assert_eq!(closed.scale.x, 0.0);
    assert_eq!(
        closed.translation.x,
        Val::Px(240.0),
        "closed right-docked squeeze rests on the right edge"
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .width,
        Val::Px(240.0)
    );

    // Leftwards RTL drag of 120 dp over the 240 dp width -> progress
    // 0.5 (the established RTL strip-drag direction).
    drag(&mut app, drawer, Vec2::new(-120.0, 0.0));
    let halved = transform(&app, drawer);
    assert!(
        (halved.scale.x - 0.5).abs() < 1e-4,
        "half progress scales to 0.5, got {}",
        halved.scale.x
    );
    assert_eq!(
        halved.translation.x,
        Val::Px(120.0),
        "the remaining width anchors the squeezed panel at the right edge"
    );
    assert_eq!(
        app.world()
            .entity(drawer)
            .get::<Node>()
            .expect("drawer node")
            .width,
        Val::Px(240.0),
        "layout width stays at the configured 240 dp"
    );
}

#[test]
fn wp15_squeeze_visual_bounds_anchor_right_in_real_layout() {
    // Real Taffy layout (`test_app_with_ui`): an end-docked squeeze
    // closing from open must keep its right visual edge glued to the
    // slot's right edge while the left edge travels right — the
    // width-factor reveal (`drawer.dart:721-730`), not a slide.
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
                justify_content: JustifyContent::FlexEnd,
                ..Default::default()
            })
            .id();
        commands.entity(root).with_children(|parent| {
            drawer = Md3NavigationDrawer::new(destinations(3))
                .variant(Md3NavigationDrawerVariant::Modal)
                .placement(Md3NavigationDrawerPlacement::End)
                .reveal_mode(Md3NavigationDrawerRevealMode::Squeeze)
                .open(true)
                .spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    app.update();
    app.update();

    let span = |app: &bevy::app::App| {
        let world = app.world();
        let affine = world
            .get::<UiGlobalTransform>(drawer)
            .expect("drawer global transform")
            .affine();
        let width = world
            .entity(drawer)
            .get::<bevy::ui::ComputedNode>()
            .expect("drawer computed node")
            .size()
            .x;
        (
            affine.transform_point2(Vec2::ZERO).x,
            affine.transform_point2(Vec2::new(width, 0.0)).x,
        )
    };
    let (open_left, open_right) = span(&app);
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
    let (mid_left, mid_right) = span(&app);
    let mid_width = mid_right - mid_left;
    assert!(
        (mid_right - open_right).abs() < 1.0,
        "the right edge stays anchored while closing: open right {open_right}, mid {mid_right}"
    );
    assert!(
        mid_left > open_left + 1.0 && mid_width < open_width - 1.0,
        "the squeezed span is narrower and inset from the left: {mid_left}..{mid_right}"
    );
}

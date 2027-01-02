use super::common::{children_of, close_enough, spawn_tree, test_app};

use bevy::ecs::entity::Entity;

use bevy::ui::{BorderRadius, FlexDirection, Node, Overflow, Val};
use bevy_ui_foundation::ScrollAxis;

use bevy_ui_material::components::containment::{
    CAROUSEL_ANIMATE_TO_ITEM_CURVE_POINTS, CAROUSEL_ITEM_RADIUS_DP, Md3Carousel, Md3CarouselLayout,
    Md3CarouselState,
};

use bevy_ui_material::{Md3ScrollViewport, Md3Theme};

/// Compares two optional aspect ratios with tolerance.
fn approx_ratio(actual: Option<f32>, expected: Option<f32>) -> bool {
    match (actual, expected) {
        (Some(actual), Some(expected)) => close_enough(actual, expected, 1e-3),
        (None, None) => true,
        _ => false,
    }
}

/// Ports `CarouselView defaults` and `CarouselView layout (Uncontained
/// layout)` from `test/carousel_test.dart`.
#[test]
fn carousel_layout_metrics_match_m3() {
    let table = [
        (Md3CarouselLayout::MultiBrowse, 40.0, false, 0.0, None),
        (Md3CarouselLayout::Uncontained, 80.0, false, 0.0, None),
        (
            Md3CarouselLayout::UncontainedMultiAspectRatio,
            70.0,
            false,
            0.0,
            Some(16.0 / 9.0),
        ),
        (Md3CarouselLayout::Hero, 85.0, false, 0.15, None),
        (Md3CarouselLayout::CenterAlignedHero, 70.0, true, 0.2, None),
        (Md3CarouselLayout::FullScreen, 100.0, false, 0.0, None),
    ];
    for (layout, width, centered, parallax, ratio) in table {
        assert!(close_enough(layout.item_width_percent(), width, 1e-3));
        assert_eq!(layout.aligns_center(), centered);
        assert!(close_enough(layout.parallax_amount(), parallax, 1e-3));
        assert_eq!(layout.supports_parallax(), parallax > 0.0);
        assert_eq!(layout.shows_peek(), layout != Md3CarouselLayout::FullScreen);
        assert!(approx_ratio(layout.aspect_ratio(), ratio));
    }

    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut carousels = Vec::new();
    let _root = spawn_tree(&mut app, |parent| {
        for layout in Md3CarouselLayout::ALL {
            carousels.push(Md3Carousel::new(layout).items(4).spawn(parent, &theme));
        }
    });
    for (entity, layout) in carousels.iter().copied().zip(Md3CarouselLayout::ALL) {
        let state = *app
            .world()
            .get::<Md3CarouselState>(entity)
            .expect("carousel state");
        assert_eq!(state.layout, layout);
        assert_eq!(state.item_count, 4);
        assert!(close_enough(state.parallax, layout.parallax_amount(), 1e-3));

        let items = children_of(&app, entity);
        assert_eq!(items.len(), 4);
        // WP-28-1/F38: the slot carries the extent percentage; the
        // surface inside it carries the shape radius.
        let node = app.world().get::<Node>(items[0]).expect("item node");
        assert_eq!(node.width, Val::Percent(layout.item_width_percent()));
        let surface = children_of(&app, items[0])[0];
        let surface_node = app.world().get::<Node>(surface).expect("surface node");
        // Flutter item shape radius 28 dp (`carousel.dart:345-347`).
        assert_eq!(surface_node.border_radius, BorderRadius::all(Val::Px(28.0)));
    }
}

/// Ports `CarouselView respects itemSnapping` from `test/carousel_test.dart`,
/// asserting the snap/active-index state machine on `Md3CarouselState`.
#[test]
fn carousel_snap_and_active_index() {
    // This test exercises the snapping state machine, so it opts in
    // explicitly: Flutter's `itemSnapping` defaults to `false`
    // (`carousel.dart:142`).
    let mut state = Md3CarouselState::new(Md3CarouselLayout::MultiBrowse).with_snap(true);
    state.item_count = 5;
    assert!(close_enough(state.item_extent(1_000.0), 400.0, 1e-3));
    assert!(close_enough(state.max_scroll(1_000.0), 1_000.0, 1e-3));

    state.set_active(2, 1_000.0);
    assert_eq!(state.active_index, 2);
    assert!(close_enough(state.scroll_offset, 800.0, 1e-3));

    state.scroll_offset = 610.0;
    state.snap_to_nearest(1_000.0);
    assert!(close_enough(state.scroll_offset, 800.0, 1e-3));

    state.set_active(99, 1_000.0);
    assert_eq!(state.active_index, 4);
    assert!(close_enough(state.scroll_offset, 1_000.0, 1e-3));

    let mut free = state.with_snap(false);
    free.scroll_offset = 610.0;
    free.snap_to_nearest(1_000.0);
    assert!(close_enough(free.scroll_offset, 610.0, 1e-3));

    let mut centered = Md3CarouselState::new(Md3CarouselLayout::CenterAlignedHero);
    centered.item_count = 5;
    assert!(close_enough(
        centered.offset_for_index(2, 1_000.0),
        1_250.0,
        1e-3
    ));
}

/// Ports `CarouselView layout (Uncontained layout)` from
/// `test/carousel_test.dart`, where the scroll extent includes the gap
/// between adjacent items.
#[test]
fn carousel_flutter_extent_includes_gaps() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut carousel = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        carousel = Md3Carousel::new(Md3CarouselLayout::Uncontained)
            .items(3)
            .item_extent(100.0)
            .gap(8.0)
            .spawn(parent, &theme);
    });

    let viewport = app
        .world()
        .get::<Md3ScrollViewport>(carousel)
        .expect("scroll viewport");
    assert!(
        close_enough(viewport.content_size.x, 316.0, 1e-3),
        "3 x 100 dp items plus 2 x 8 dp gaps, got {}",
        viewport.content_size.x
    );

    // WP-7: a fixed `itemExtent` (Flutter `carousel.dart:150`) also
    // wins over the preset percentage at spawn — item nodes carry
    // absolute widths instead of `Val::Percent`.
    let items = children_of(&app, carousel);
    assert_eq!(items.len(), 3);
    for item in items {
        let node = app.world().get::<Node>(item).expect("item node");
        assert_eq!(node.width, Val::Px(100.0));
    }
}

/// WP-7 defaults parity (M10/F13): Flutter `CarouselView` defaults are
/// radius 28 (`carousel.dart:345-347,611-620`), `itemSnapping=false`
/// (`carousel.dart:142`), and `animateToItem` over 300 ms with
/// `Curves.ease` = `Cubic(0.25, 0.1, 0.25, 1.0)`
/// (`carousel.dart:1960-1961`, `curves.dart:1520`).
#[test]
fn carousel_defaults_match_flutter() {
    assert!(close_enough(CAROUSEL_ITEM_RADIUS_DP, 28.0, 1e-3));
    for (actual, expected) in CAROUSEL_ANIMATE_TO_ITEM_CURVE_POINTS
        .iter()
        .zip([0.25, 0.1, 0.25, 1.0])
    {
        assert!(close_enough(*actual, expected, 1e-6));
    }
    let state = Md3CarouselState::new(Md3CarouselLayout::MultiBrowse);
    assert!(!state.snap, "Flutter itemSnapping=false default");

    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut carousel = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        carousel = Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(2)
            .spawn(parent, &theme);
    });
    let spawned = app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert!(!spawned.snap, "builder snap default follows Flutter");
}

/// WP-7 flex sizing: `flexWeights` (Flutter `carousel.dart:216,448-457`)
/// resolves spawn-time item widths proportionally at the nominal
/// 360 dp viewport. With an 8 dp gap one visible cycle of
/// [1, 6, 1] shares 360 - 2*8 = 344 dp as 43 / 258 / 43 in the static
/// proportions. WP-21-2 applies the dynamic morphing on top: with
/// `consumeMaxWeight` (default) item 0 starts in the maximum slot
/// (258 dp, `carousel.dart:191-198`), item 1 takes the trailing
/// small slot (43 dp), and item 2 has not entered the window yet
/// (0 dp, the virtual leading extent fills the rest).
#[test]
fn carousel_flex_weights_resolve_spawn_widths() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut carousel = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        carousel = Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(3)
            .gap(8.0)
            .flex_weights(&[1, 6, 1])
            .spawn(parent, &theme);
    });

    let items = children_of(&app, carousel);
    assert_eq!(items.len(), 3);
    // Morphing at scroll 0 with consumeMaxWeight: item 0 expanded
    // (258), item 1 small (43), item 2 not entered (0).
    let expected = [258.0, 43.0, 0.0];
    for (item, expected_width) in items.into_iter().zip(expected) {
        let node = app.world().get::<Node>(item).expect("item node");
        match node.width {
            Val::Px(width) => assert!(
                close_enough(width, expected_width, 1e-3),
                "flex width {width} != expected {expected_width}"
            ),
            other => panic!("flex items carry absolute widths, got {other:?}"),
        }
    }

    // The state machine resolves the same extents at any viewport:
    // at 800 dp with 8 dp gaps one cycle shares 784 dp as 98/588/98.
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert!(close_enough(state.item_extent_at(0, 800.0), 98.0, 1e-3));
    assert!(close_enough(state.item_extent_at(1, 800.0), 588.0, 1e-3));
    assert!(close_enough(state.item_extent_at(2, 800.0), 98.0, 1e-3));
    assert!(close_enough(state.content_width(800.0), 800.0, 1e-3));
}

/// WP-8 feature defaults parity (M11): Flutter `CarouselView`
/// defaults are `shrinkExtent = 0.0`, `scrollDirection =
/// Axis.horizontal`, `reverse = false`, `infinite = false`
/// (`carousel.dart:142-149`), and the lazy constructors are opt-in
/// (`carousel.dart:244-263`). A vertical spawn lays out in a column
/// with a Y-scroll overflow on the root node.
#[test]
fn carousel_wp8_feature_defaults_match_flutter() {
    let state = Md3CarouselState::new(Md3CarouselLayout::MultiBrowse);
    assert!(!state.infinite, "Flutter infinite=false default");
    assert_eq!(
        state.axis,
        ScrollAxis::Horizontal,
        "Flutter scrollDirection=horizontal"
    );
    assert!(!state.reverse, "Flutter reverse=false default");
    assert!(
        close_enough(state.shrink_extent_dp, 0.0, 1e-6),
        "Flutter shrinkExtent=0.0"
    );
    assert!(!state.lazy, "eager children are the default constructor");

    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut vertical = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        vertical = Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(3)
            .axis(ScrollAxis::Vertical)
            .spawn(parent, &theme);
    });
    let spawned = app
        .world()
        .get::<Md3CarouselState>(vertical)
        .expect("carousel state");
    assert_eq!(spawned.axis, ScrollAxis::Vertical);
    assert!(!spawned.infinite && !spawned.reverse && !spawned.lazy);
    assert!(close_enough(spawned.shrink_extent_dp, 0.0, 1e-6));
    let node = app.world().get::<Node>(vertical).expect("carousel node");
    assert_eq!(node.flex_direction, FlexDirection::Column);
    assert_eq!(node.overflow, Overflow::scroll_y());
}

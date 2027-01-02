//! md-surfaces WP-28-1 acceptance tests (F38 P1 hotfix + F28 rest).
//!
//! * F38: the WP-27-2 item `padding` (default 4 dp) used to land as
//!   a `margin` on the surface itself — outside its border box — so
//!   every laid-out footprint grew by `left + right` dp while the
//!   scroll math kept pitching by `extent + gap`
//!   (`carousel.dart:655-664` keeps the `Padding` *inside* the
//!   extent). The slot wrapper (margin-free, extent-sized) with
//!   the surface inset by its margin inside it restores the
//!   identity: footprint = extent, pitch = extent + gap, and the
//!   snap/active/lazy-spacer targets line up with the laid-out row.
//! * F28 rest: default item fill `surface`
//!   (`carousel.dart:610-612`), shape-clip occluders on clipping
//!   items, and `overlayColor` resolved per interaction state
//!   (`WidgetStateProperty`, `carousel.dart:619-633`).

use super::carousel::{carousel_row_indices, carousel_surface};
use super::click_pointer;
use super::common::{children_of, close_enough, current_theme, spawn_ui_frame, test_app};

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::ui::{Overflow, UiRect, Val};
use bevy_ui_foundation::ClipCornerOccluder;

use bevy_ui_material::components::containment::{
    CAROUSEL_ITEM_PADDING_DP, Md3Carousel, Md3CarouselItemClipBehavior, Md3CarouselItemIndex,
    Md3CarouselItemOverlay, Md3CarouselLayout, Md3CarouselState,
};
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::component_themes_more::Md3CarouselThemeData;
use bevy_ui_material::{Md3ResolvedStateTint, Md3StateLayerFade, SemanticToken};

fn node_of(app: &App, entity: Entity) -> &Node {
    app.world().get::<Node>(entity).expect("entity node")
}

/// Direct-child slots of `carousel` carrying an item index, in order.
fn slots_of(app: &App, carousel: Entity) -> Vec<Entity> {
    children_of(app, carousel)
        .into_iter()
        .filter(|child| app.world().get::<Md3CarouselItemIndex>(*child).is_some())
        .collect()
}

fn px_of(value: Val) -> f32 {
    match value {
        Val::Px(value) => value,
        other => panic!("expected a px extent, got {other:?}"),
    }
}

/// The main-axis room a node takes in the row: a squeezed edge item
/// keeps its slot, with margins where it no longer paints.
fn footprint_of(node: &Node) -> f32 {
    px_of(node.width) + px_of(node.margin.left) + px_of(node.margin.right)
}

#[test]
fn carousel_default_padding_stays_inside_the_extent_footprint() {
    // Flutter: fixed `itemExtent` 100 dp with `Gap` 8 dp and the
    // default 4 dp item padding (`carousel.dart:150,329-334,655-664`):
    // the laid-out pitch is 108 dp — padding insets the surface
    // inside the extent, it does not widen the footprint.
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(10)
            .item_extent(100.0)
            .gap(8.0)
            .spawn(parent, theme)
    });

    let slots = slots_of(&app, carousel);
    assert_eq!(slots.len(), 10);
    assert_eq!(
        px_of(node_of(&app, slots[3]).width),
        60.0,
        "the last visible item takes the viewport's remainder"
    );
    let mut width_sum = 0.0;
    for slot in &slots {
        let slot_node = node_of(&app, *slot);
        assert_eq!(
            footprint_of(slot_node),
            100.0,
            "the slot keeps the bare extent in the row"
        );
        width_sum += footprint_of(slot_node);

        let surface = carousel_surface(&app, *slot);
        let surface_node = node_of(&app, surface);
        assert_eq!(
            surface_node.margin,
            UiRect::all(Val::Px(CAROUSEL_ITEM_PADDING_DP)),
            "the 4 dp default padding insets the surface inside the slot"
        );
        assert!(
            close_enough(surface_node.flex_grow, 1.0, 1e-3),
            "surface grows to fill the slot minus its margin"
        );
        assert_eq!(surface_node.flex_basis, Val::Px(0.0));
    }

    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    // Pitch / content / snap targets are computed from the extent
    // alone (Flutter `carousel.dart:588,701` pitch = extent + gap):
    // padding must not leak into any of them.
    assert!(close_enough(state.item_pitch(360.0), 108.0, 1e-3));
    assert!(close_enough(
        state.content_width(360.0),
        width_sum + 9.0 * 8.0,
        1e-3
    ));
    assert!(close_enough(state.offset_for_index(3, 360.0), 324.0, 1e-3));
    assert!(close_enough(state.offset_for_index(9, 360.0), 712.0, 1e-3));
}

#[test]
fn carousel_custom_padding_and_preset_slots_keep_the_footprint() {
    // A host `padding` of 10 dp insets the surface further but the
    // slot footprint (and therefore every pitch) is unchanged; the
    // preset percentage slots behave the same way.
    let mut app = test_app();
    let padded = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .gap(8.0)
            .items(3)
            .item_extent(120.0)
            .padding_dp(10.0)
            .spawn(parent, theme)
    });
    let slot = slots_of(&app, padded)[0];
    assert_eq!(px_of(node_of(&app, slot).width), 120.0);
    assert_eq!(
        node_of(&app, carousel_surface(&app, slot)).margin,
        UiRect::all(Val::Px(10.0)),
        "custom padding lands on the surface margin inside the slot"
    );

    let preset = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .gap(8.0)
            .items(5)
            .spawn(parent, theme)
    });
    let slot = slots_of(&app, preset)[0];
    let slot_node = node_of(&app, slot);
    assert_eq!(
        slot_node.width,
        Val::Percent(40.0),
        "preset slot keeps the MultiBrowse 40 % extent"
    );
    assert_eq!(slot_node.margin, UiRect::all(Val::Px(0.0)));
    assert_eq!(
        node_of(&app, carousel_surface(&app, slot)).margin,
        UiRect::all(Val::Px(CAROUSEL_ITEM_PADDING_DP))
    );
    let state = *app
        .world()
        .get::<Md3CarouselState>(preset)
        .expect("carousel state");
    assert!(close_enough(state.item_pitch(1_000.0), 408.0, 1e-3));
    assert!(close_enough(
        state.offset_for_index(1, 1_000.0),
        408.0,
        1e-3
    ));
}

#[test]
fn carousel_vertical_slot_extent_and_surface_margin() {
    // Vertical carousels (`scrollDirection: Axis.vertical`,
    // `carousel.dart:145`) carry the extent on height; the padding
    // ring still sits inside the slot on both axes.
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(3)
            .item_extent(100.0)
            .axis(bevy_ui_foundation::ScrollAxis::Vertical)
            .spawn(parent, theme)
    });
    let slot = slots_of(&app, carousel)[0];
    let slot_node = node_of(&app, slot);
    assert_eq!(
        px_of(slot_node.height),
        100.0,
        "extent on the main (Y) axis"
    );
    assert_eq!(slot_node.width, Val::Percent(100.0), "cross axis fills");
    assert_eq!(slot_node.margin, UiRect::all(Val::Px(0.0)));
    assert_eq!(
        node_of(&app, carousel_surface(&app, slot)).margin,
        UiRect::all(Val::Px(CAROUSEL_ITEM_PADDING_DP))
    );
}

#[test]
fn carousel_tap_snap_target_matches_the_slot_pitch() {
    // Tapping item 3 must land the logical scroll offset exactly
    // on the third slot boundary (3 pitches of 108 dp = 324 dp) —
    // the pre-F38 margin drift put the painted row 24 dp past the
    // snap target by item 3.
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(10)
            .item_extent(100.0)
            .gap(8.0)
            .snap(true)
            .spawn(parent, theme)
    });
    app.update();
    let slots = slots_of(&app, carousel);
    let surface3 = carousel_surface(&app, slots[3]);
    click_pointer(&mut app, surface3);
    app.update();
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert_eq!(state.active_index, 3);
    assert!(
        close_enough(state.scroll_offset, 324.0, 1e-3),
        "tap lands on the slot pitch boundary, got {}",
        state.scroll_offset
    );
    assert!(close_enough(
        state.scroll_offset,
        state.offset_for_index(3, 360.0),
        1e-3
    ));
}

#[test]
fn carousel_lazy_spacers_keep_the_full_extent_footprint() {
    // Lazy window ±2 around item 5: spacers replace the unspawned
    // items at pitch size so slots + spacers + gaps sum to the
    // logical content width (10 × 100 + 9 × 8 = 1072 dp) — the
    // same identity the eager row satisfies.
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(10)
            .item_extent(100.0)
            .gap(8.0)
            .lazy(true)
            .active_index(5)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(carousel_row_indices(&app, carousel), vec![3, 4, 5, 6, 7]);

    let children = children_of(&app, carousel);
    assert_eq!(
        children.len(),
        7,
        "leading spacer + window + trailing spacer"
    );
    assert_eq!(
        px_of(node_of(&app, children[0]).width),
        316.0,
        "leading spacer: 3 pitches minus the shared gap"
    );
    assert_eq!(
        px_of(node_of(&app, children[6]).width),
        208.0,
        "trailing spacer: items 8 and 9 plus their gap"
    );
    let footprint: f32 = children
        .iter()
        .map(|child| footprint_of(node_of(&app, *child)))
        .sum::<f32>()
        + 6.0 * 8.0;
    let state = *app
        .world()
        .get::<Md3CarouselState>(carousel)
        .expect("carousel state");
    assert!(
        close_enough(footprint, state.content_width(360.0), 1e-3),
        "lazy row footprint equals the logical content width"
    );
    assert!(close_enough(state.content_width(360.0), 1_072.0, 1e-3));

    // Respawning around item 7 recomputes the same identities
    // through the shared spawn path.
    let slot7 = slots_of(&app, carousel)
        .into_iter()
        .find(|slot| {
            app.world()
                .get::<Md3CarouselItemIndex>(*slot)
                .is_some_and(|index| index.0 == 7)
        })
        .expect("window item 7");
    let surface7 = carousel_surface(&app, slot7);
    click_pointer(&mut app, surface7);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(carousel_row_indices(&app, carousel), vec![5, 6, 7, 8, 9]);
    let children = children_of(&app, carousel);
    assert_eq!(children.len(), 6, "only the leading spacer remains");
    assert_eq!(
        px_of(node_of(&app, children[0]).width),
        532.0,
        "leading spacer after respawn: 5 pitches minus the shared gap"
    );
    let footprint: f32 = children
        .iter()
        .map(|child| footprint_of(node_of(&app, *child)))
        .sum::<f32>()
        + 5.0 * 8.0;
    assert!(close_enough(footprint, 1_072.0, 1e-3));
}

/// Shape-clip occluders painted on one item surface, in spawn order.
fn occluders_of(app: &App, surface: Entity) -> Vec<(f32, bevy::color::LinearRgba)> {
    children_of(app, surface)
        .into_iter()
        .filter_map(|child| {
            app.world()
                .get::<ClipCornerOccluder>(child)
                .map(|occluder| (occluder.radius_px, occluder.color))
        })
        .collect()
}

#[test]
fn carousel_item_shape_clip_spawns_occluders_with_backdrop() {
    // Flutter `itemClipBehavior: Clip.antiAlias` clips item content
    // to the item shape (`carousel.dart:618-621`); the backend
    // bound is the rectangular clip plus foundation corner
    // occluders (WP-28-1/F28-rest), over the scheme `surface`
    // backdrop by default.
    let mut app = test_app();
    let theme = current_theme(&app);
    let backdrop = theme.color_scheme().color(SemanticToken::Surface);
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(2)
            .spawn(parent, theme)
    });
    app.update();
    let surface = carousel_surface(&app, slots_of(&app, carousel)[0]);
    let occluders = occluders_of(&app, surface);
    assert_eq!(occluders.len(), 4, "one occluder per rounded corner");
    for (radius, color) in &occluders {
        assert!(
            close_enough(*radius, 28.0, 1e-3),
            "default 28 dp shape radius"
        );
        assert_eq!(*color, backdrop.to_linear(), "default surface backdrop");
    }

    // Per-corner shape radii reach the occluders in
    // [top-left, top-right, bottom-right, bottom-left] order, and
    // an explicit backdrop colour wins.
    let custom_backdrop = Color::srgb(0.9, 0.2, 0.1);
    let cornered = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(1)
            .shape(bevy_ui_material::foundations::shape::ShapeSpec::corners([
                4.0, 8.0, 12.0, 16.0,
            ]))
            .clip_backdrop_color(custom_backdrop)
            .spawn(parent, theme)
    });
    app.update();
    let surface = carousel_surface(&app, slots_of(&app, cornered)[0]);
    let occluders = occluders_of(&app, surface);
    let radii: Vec<f32> = occluders.iter().map(|(radius, _)| *radius).collect();
    assert_eq!(radii, vec![4.0, 8.0, 12.0, 16.0]);
    assert!(
        occluders
            .iter()
            .all(|(_, color)| *color == custom_backdrop.to_linear()),
        "host backdrop colour paints outside the arcs"
    );

    // `Clip.none` leaves content unclipped: visible overflow and
    // no occluders.
    let visible = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(1)
            .item_clip_behavior(Md3CarouselItemClipBehavior::Visible)
            .spawn(parent, theme)
    });
    app.update();
    let surface = carousel_surface(&app, slots_of(&app, visible)[0]);
    assert_eq!(node_of(&app, surface).overflow, Overflow::visible());
    assert!(
        occluders_of(&app, surface).is_empty(),
        "Clip.none spawns no shape occluders"
    );
}

#[test]
fn carousel_overlay_color_resolves_per_state() {
    // Flutter `overlayColor` is a `WidgetStateProperty<Color?>`
    // (`carousel.dart:364,619-633`): pressed, hovered, and focused
    // items can each paint a different tint over the resting M3
    // alphas (0.10 / 0.08 / 0.10).
    let pressed = Color::srgb(0.9, 0.1, 0.1);
    let hovered = Color::srgb(0.1, 0.9, 0.1);
    let focused = Color::srgb(0.1, 0.1, 0.9);
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(2)
            .overlay_colors(Md3CarouselItemOverlay::per_state(
                Some(pressed),
                Some(hovered),
                Some(focused),
            ))
            .spawn(parent, theme)
    });
    let surface = carousel_surface(&app, slots_of(&app, carousel)[0]);
    let fade = app
        .world()
        .get::<Md3StateLayerFade>(surface)
        .expect("item fade");
    assert_eq!(fade.pressed_tint, Some(pressed));
    assert_eq!(fade.hover_tint, Some(hovered));
    assert_eq!(fade.focus_tint, Some(focused));
    assert!(close_enough(fade.pressed_alpha, 0.10, 1e-3));
    assert!(close_enough(fade.hover_alpha, 0.08, 1e-3));
    assert!(close_enough(fade.focus_alpha, 0.10, 1e-3));

    let resolve =
        |state: Md3InteractionState| fade.resolve_state_tint(&state, SemanticToken::OnSurface);
    let pressed_state = Md3InteractionState {
        pressed: true,
        ..Md3InteractionState::new()
    };
    assert_eq!(
        resolve(pressed_state),
        Md3ResolvedStateTint::Color(pressed),
        "pressed resolves the pressed tint"
    );
    let dragged_state = Md3InteractionState {
        dragged: true,
        ..Md3InteractionState::new()
    };
    assert_eq!(
        resolve(dragged_state),
        Md3ResolvedStateTint::Color(pressed),
        "dragged reuses the pressed tint"
    );
    let hovered_state = Md3InteractionState {
        hovered: true,
        ..Md3InteractionState::new()
    };
    assert_eq!(
        resolve(hovered_state),
        Md3ResolvedStateTint::Color(hovered),
        "hovered resolves the hovered tint"
    );
    let focused_state = Md3InteractionState {
        focused: true,
        ..Md3InteractionState::new()
    };
    assert_eq!(
        resolve(focused_state),
        Md3ResolvedStateTint::Color(focused),
        "focused resolves the focused tint"
    );
}

#[test]
fn carousel_overlay_theme_slots_fill_and_builder_wins_per_state() {
    // Theme-data per-state slots fill the states the builder does
    // not set; a builder slot wins over its theme counterpart.
    let theme_pressed = Color::srgb(0.2, 0.1, 0.1);
    let theme_hovered = Color::srgb(0.1, 0.2, 0.1);
    let builder_hovered = Color::srgb(0.3, 0.9, 0.3);
    let builder_focused = Color::srgb(0.3, 0.3, 0.9);
    let mut app = test_app();
    let carousel = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Carousel::new(Md3CarouselLayout::MultiBrowse)
            .items(2)
            .hovered_overlay_color(builder_hovered)
            .focused_overlay_color(builder_focused)
            .theme_data(Md3CarouselThemeData {
                pressed_overlay_color: Some(theme_pressed),
                hovered_overlay_color: Some(theme_hovered),
                ..Md3CarouselThemeData::default()
            })
            .spawn(parent, theme)
    });
    let surface = carousel_surface(&app, slots_of(&app, carousel)[0]);
    let fade = app
        .world()
        .get::<Md3StateLayerFade>(surface)
        .expect("item fade");
    assert_eq!(
        fade.pressed_tint,
        Some(theme_pressed),
        "theme fills pressed"
    );
    assert_eq!(
        fade.hover_tint,
        Some(builder_hovered),
        "builder wins hovered"
    );
    assert_eq!(
        fade.focus_tint,
        Some(builder_focused),
        "builder sets focused"
    );
}

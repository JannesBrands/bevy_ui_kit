//! Scrollbar appearance tests, split from `scroll_and_virtual`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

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

use bevy::app::App;
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::math::Vec2;
use bevy::ui::{
    BackgroundColor, ComputedStackIndex, FlexDirection, GlobalZIndex, IgnoreScroll, Node,
    OverrideClip, PositionType, ScrollPosition, Val, ZIndex,
};
use bevy::ui_widgets::ScrollbarDragState;
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    MATERIAL_SCROLLBAR_MIN_THUMB_DP, RAW_SCROLLBAR_MIN_THUMB_DP, ScrollbarVisibility,
};

use super::common::{scroll_test_app, test_app_with_ui, tick};
use super::{hover, scrollbar_nodes, send_wheel, spawn_vertical_view, unhover, visibility};

#[test]
fn raw_scrollbar_default_colours_and_track_branch_endpoint() {
    // Primitive defaults are Flutter's design-agnostic RawScrollbar values:
    // thumb `0x66BCBCBC` (188 @ 0.4), hover resolves to the same color (no
    // hover darkening, no alpha bump), track fully transparent.
    let vis = ScrollbarVisibility::default();
    let expected_idle = Color::srgba(188.0 / 255.0, 188.0 / 255.0, 188.0 / 255.0, 102.0 / 255.0);
    assert_eq!(vis.thumb_color, expected_idle);
    assert!(
        (vis.thumb_color.alpha() - 0.4).abs() < 1e-6,
        "idle alpha is 0x66 / 255 = 0.4, got {}",
        vis.thumb_color.alpha()
    );
    assert_eq!(
        vis.resolved_hover_thumb_color(),
        vis.thumb_color,
        "RawScrollbar has no separate hover color"
    );
    assert_eq!(vis.track_color.alpha(), 0.0, "painter-default track");
    assert_eq!(vis.painted_thumb_color(), vis.thumb_color);

    // Dyadic colors keep the lerp endpoints bit-exact at t = 0 / 1.
    let idle = Color::srgba(0.125, 0.25, 0.375, 0.5);
    let hover_color = Color::srgba(0.5, 0.625, 0.75, 0.75);
    let drag = Color::srgba(0.875, 0.625, 0.25, 0.875);
    let mut configured =
        ScrollbarVisibility::new(ScrollAxis::Vertical, ScrollbarVisibilityMode::Auto)
            .with_colors(idle, Color::srgba(0.0, 0.0, 0.0, 0.25))
            .with_hover_thumb_color(hover_color)
            .with_drag_thumb_color(drag);
    assert_eq!(configured.painted_thumb_color(), idle);
    configured.dragged = true;
    assert_eq!(
        configured.painted_thumb_color(),
        drag,
        "the dragged branch wins over idle/hover/track resolution"
    );
    let tracked =
        ScrollbarVisibility::new(ScrollAxis::Vertical, ScrollbarVisibilityMode::ThumbAndTrack)
            .with_colors(idle, Color::srgba(0.0, 0.0, 0.0, 0.25))
            .with_hover_thumb_color(hover_color);
    assert!(!tracked.hovered);
    assert_eq!(
        tracked.painted_thumb_color(),
        hover_color,
        "visible track: hover endpoint even unhovered (Flutter _thumbColor)"
    );
}

#[test]
fn scrollbar_drag_color_paints_while_thumb_is_dragged() {
    // The bars loop reads the native thumb's `ScrollbarDragState`; while
    // dragging, the painted thumb switches to the configured drag color
    // immediately (Flutter `WidgetState.dragged` branch).
    let mut app = scroll_test_app();
    let idle = Color::srgba(0.875, 0.125, 0.125, 1.0);
    let hover_color = Color::srgba(0.125, 0.875, 0.125, 1.0);
    let drag = Color::srgba(0.125, 0.125, 0.875, 1.0);
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .thumb_visibility(true)
            .scrollbar_colors(idle, Color::srgba(0.0, 0.0, 1.0, 1.0))
            .scrollbar_hover_color(hover_color)
            .scrollbar_drag_color(drag)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (_track, thumb) = scrollbar_nodes(&mut app, root);

    let thumb_bg = |app: &App| {
        app.world()
            .entity(thumb)
            .get::<BackgroundColor>()
            .unwrap()
            .0
    };
    assert_eq!(
        thumb_bg(&app),
        idle,
        "pinned thumb starts at the idle color"
    );

    let mut drag_state = ScrollbarDragState::default();
    drag_state.dragging = true;
    app.world_mut().entity_mut(thumb).insert(drag_state);
    tick(&mut app, 0.016);
    assert_eq!(thumb_bg(&app), drag, "dragging paints the drag color");

    let mut drag_state = ScrollbarDragState::default();
    drag_state.dragging = false;
    app.world_mut().entity_mut(thumb).insert(drag_state);
    tick(&mut app, 0.016);
    assert_eq!(
        thumb_bg(&app),
        idle,
        "releasing the drag returns to the idle color (no hover progressed)"
    );
}

#[test]
fn scrollbar_thumb_subtree_contains_no_icon_glyph() {
    // Flutter's `ScrollbarPainter` paints only a rounded-rect thumb (and an
    // optional track rect) — no icon, grip, arrow, text, or image glyph is
    // ever painted on the thumb (`widgets/scrollbar.dart`, `_paintScrollbar`).
    // Pin the same contract for the Bevy thumb subtree: the thumb node plus
    // descendants, none of which may carry glyph/text/image/icon content.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .thumb_visibility(true)
            .track_visibility(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    app.update();

    let (_track, thumb) = scrollbar_nodes(&mut app, root);

    fn assert_no_glyph(app: &App, entity: Entity) {
        let world = app.world().entity(entity);
        assert!(
            !world.contains::<bevy::ui::widget::Text>(),
            "thumb subtree must not contain a Text glyph (entity {entity:?})"
        );
        assert!(
            !world.contains::<bevy::ui::widget::ImageNode>(),
            "thumb subtree must not contain an ImageNode (entity {entity:?})"
        );
        assert!(
            !world.contains::<bevy_ui_foundation::UiIconMarker>(),
            "thumb subtree must not contain a UiIcon glyph (entity {entity:?})"
        );
        if let Some(children) = app.world().entity(entity).get::<Children>() {
            for child in children.iter() {
                assert_no_glyph(app, *child);
            }
        }
    }

    assert_no_glyph(&app, thumb);
    assert!(
        app.world()
            .entity(thumb)
            .get::<Children>()
            .is_none_or(|children| children.is_empty()),
        "the thumb must be childless: a plain rounded-rect node"
    );
}

#[test]
fn scrollbar_track_spans_the_viewport_and_is_pinned_against_scrolling() {
    let mut app = scroll_test_app();
    let root = spawn_vertical_view(
        &mut app,
        Vec2::new(300.0, 200.0),
        Vec2::new(300.0, 800.0),
        true,
    );
    let (track, _thumb) = scrollbar_nodes(&mut app, root);

    let node = app.world().entity(track).get::<Node>().unwrap();
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.top, Val::Px(0.0));
    assert_eq!(node.right, Val::Px(0.0));
    // WP-9/S-19: the built-in bar's default thickness is the raw 6 dp.
    assert_eq!(node.width, Val::Px(6.0));
    assert_eq!(
        node.height,
        Val::Percent(100.0),
        "the track must span the visible viewport, not the scroll content"
    );
    assert!(
        app.world().entity(track).contains::<IgnoreScroll>(),
        "the track must ignore the parent scroll offset"
    );

    let horizontal = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::horizontal()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(1_200.0, 200.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (horizontal_track, _) = scrollbar_nodes(&mut app, horizontal);
    let node = app.world().entity(horizontal_track).get::<Node>().unwrap();
    assert_eq!(node.left, Val::Px(0.0));
    assert_eq!(node.bottom, Val::Px(0.0));
    assert_eq!(node.height, Val::Px(6.0));
    assert_eq!(node.width, Val::Percent(100.0));
}

#[test]
fn scrollbar_stays_in_the_local_stacking_context_and_never_escapes_clipping() {
    let mut app = scroll_test_app();
    let outer = spawn_vertical_view(
        &mut app,
        Vec2::new(400.0, 600.0),
        Vec2::new(400.0, 2_000.0),
        true,
    );
    let inner = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(200.0, 100.0), Vec2::new(200.0, 500.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, Some(outer));
        app.world_mut().flush();
        entity
    };
    let (outer_track, _) = scrollbar_nodes(&mut app, outer);
    let (inner_track, inner_thumb) = scrollbar_nodes(&mut app, inner);

    for entity in [outer_track, inner_track, inner_thumb] {
        assert!(
            !app.world().entity(entity).contains::<GlobalZIndex>(),
            "scrollbars must never use GlobalZIndex: it lifts them above app bars and headers"
        );
        assert!(
            !app.world().entity(entity).contains::<OverrideClip>(),
            "scrollbars must inherit their ScrollView's clip rect"
        );
    }

    // The track is an ordinary child of its own scroll view, and a nested
    // scrollbar therefore sits inside the outer scroll view's clipping subtree.
    let inner_parent = app
        .world()
        .entity(inner_track)
        .get::<ChildOf>()
        .unwrap()
        .parent();
    assert_eq!(inner_parent, inner);
    let inner_view_parent = app.world().entity(inner).get::<ChildOf>().unwrap().parent();
    assert_eq!(inner_view_parent, outer);

    // A *local* z-index keeps the bar above this view's content, but it must
    // stay local: a `GlobalZIndex` would escape the scroll view entirely.
    let local_z = app.world().entity(outer_track).get::<ZIndex>().copied();
    assert!(
        local_z.is_some_and(|z| z.0 > 0),
        "the track should paint above its own scroll content"
    );
    assert_eq!(
        app.world().entity(inner_thumb).get::<ZIndex>(),
        Some(&ZIndex(0)),
        "the native thumb keeps Bevy's neutral local z-index"
    );
}

#[test]
fn scrollbar_stacks_above_content_but_below_sticky_header_sibling() {
    // Mirrors the gallery root: a `Column` whose first child is the sticky
    // header chrome and whose second child is the page `ScrollView`
    // (Flutter gallery: `Column[_ControlBar, Expanded(SingleChildScrollView)]`;
    // Bevy gallery `setup` spawns `spawn_header` before `spawn_page_scroller`
    // under the same root).
    //
    // Bevy's `ui_stack_system` (`bevy_ui-0.20.1/src/stack.rs`) walks the
    // tree pre-order, sorting each level's children by local `ZIndex`, and
    // numbers the result into `ComputedStackIndex`. The track's local
    // `ZIndex(1000)` therefore only places the bar after this view's content
    // — the scroller subtree as a whole still paints after the earlier
    // header sibling. Marking the header `ZIndex(1)` (the gallery's
    // sticky-chrome contract) instead reorders the root's children and puts
    // the whole header subtree above the bar, without any `GlobalZIndex`.
    let mut app = test_app_with_ui();

    let mut commands = app.world_mut().commands();
    let root = commands
        .spawn(Node {
            width: Val::Px(400.0),
            height: Val::Px(300.0),
            flex_direction: FlexDirection::Column,
            ..Default::default()
        })
        .id();
    let header = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(40.0),
                ..Default::default()
            },
            BackgroundColor(Color::srgb(1.0, 1.0, 1.0)),
            ChildOf(root),
        ))
        .id();
    let header_child = commands.spawn((Node::default(), ChildOf(header))).id();
    let scroller = ScrollView::vertical()
        .extents(Vec2::new(400.0, 260.0), Vec2::new(400.0, 800.0))
        .show_scrollbar(true)
        .spawn_into(&mut commands, Some(root));
    // Content spawned *after* the bar on purpose: insertion order must not
    // bury the bar under content appended later (the local `ZIndex` on the
    // track is what keeps it on top).
    let content = commands
        .spawn((
            Node {
                height: Val::Px(50.0),
                ..Default::default()
            },
            ChildOf(scroller),
        ))
        .id();
    app.world_mut().flush();

    let (track, thumb) = scrollbar_nodes(&mut app, scroller);
    let stack_of = |app: &App, entity: Entity| {
        app.world()
            .entity(entity)
            .get::<ComputedStackIndex>()
            .expect("ui_stack_system must have assigned a stack index")
            .0
    };

    app.update();
    app.update();

    let content_stack = stack_of(&app, content);
    let track_stack = stack_of(&app, track);
    let thumb_stack = stack_of(&app, thumb);
    let header_stack = stack_of(&app, header);

    assert!(
        content_stack < track_stack,
        "the track must paint above its own scroll content \
         (content={content_stack}, track={track_stack})"
    );
    assert_eq!(
        app.world().entity(track).get::<ZIndex>(),
        Some(&ZIndex(1_000)),
        "the track carries the local stacking index that lifts it over content"
    );
    assert!(
        track_stack < thumb_stack,
        "the thumb paints above its track (track={track_stack}, thumb={thumb_stack})"
    );
    assert!(
        thumb_stack > header_stack,
        "without sticky marking the earlier header sibling paints below the \
         later scroller subtree — this is the gallery bug \
         (thumb={thumb_stack}, header={header_stack})"
    );

    // Sticky chrome contract (gallery header): a local `ZIndex` above the
    // scroller's at their common ancestor reorders the root's children.
    app.world_mut().entity_mut(header).insert(ZIndex(1));
    app.update();
    app.update();

    let content_stack = stack_of(&app, content);
    let track_stack = stack_of(&app, track);
    let thumb_stack = stack_of(&app, thumb);
    let header_stack = stack_of(&app, header);
    let header_child_stack = stack_of(&app, header_child);

    assert!(
        content_stack < track_stack && track_stack < thumb_stack,
        "the bar must stay above its own content \
         (content={content_stack}, track={track_stack}, thumb={thumb_stack})"
    );
    assert!(
        thumb_stack < header_stack,
        "the sticky header must paint above the scrollbar \
         (thumb={thumb_stack}, header={header_stack})"
    );
    assert!(
        thumb_stack < header_child_stack,
        "the whole header subtree stays above the scrollbar \
         (thumb={thumb_stack}, header_child={header_child_stack})"
    );
    assert_eq!(
        header_child_stack,
        header_stack + 1,
        "header children follow the header contiguously in the stack"
    );
    for entity in [track, thumb] {
        assert!(
            !app.world().entity(entity).contains::<GlobalZIndex>(),
            "the fix must stay subtree-local: no GlobalZIndex on the bar"
        );
    }
}

#[test]
fn virtual_list_scrollbar_obeys_the_same_visibility_contract() {
    let mut app = scroll_test_app();
    let list = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::new(1_000, 48.0, 480.0, |index, commands, parent| {
            UiText::new(format!("Row {index}")).spawn_into(commands, Some(parent))
        })
        .show_scrollbar(true)
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, _thumb) = scrollbar_nodes(&mut app, list);

    tick(&mut app, 0.5);
    assert_eq!(visibility(&app, track).opacity, 0.0);

    send_wheel(&mut app, -3.0);
    tick(&mut app, 0.3);
    assert_eq!(visibility(&app, track).opacity, 1.0);

    tick(&mut app, 0.6);
    tick(&mut app, 0.3);
    assert_eq!(visibility(&app, track).opacity, 0.0);
}

#[test]
fn hover_color_lerps_over_200ms_without_track_thickness() {
    // Flutter Material animates only the thumb color over 200 ms
    // (`_hoverAnimationController` + `Color.lerp`). The thickness resolves
    // instantly from the widget states, but the thick hover value applies
    // **only with a visible track** (`_thickness`,
    // `material_ui/scrollbar.dart:326-338`) — this view has none, so strip
    // hover keeps the resting 6 px here (the with-track instant switch is
    // pinned by `hover_thickness_grows_instantly_only_with_visible_track`).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .show_scrollbar(true)
            .scrollbar_thickness(6.0, 10.0)
            // Distinct hover endpoint so the lerp is observable: the
            // primitive default now resolves hover == idle (188 @ 0.4).
            .scrollbar_hover_color(Color::srgba(0.45, 0.45, 0.45, 1.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, _thumb) = scrollbar_nodes(&mut app, root);
    assert!((visibility(&app, track).thickness - 6.0).abs() < 1e-3);
    assert_eq!(
        app.world().entity(track).get::<Node>().unwrap().width,
        Val::Px(6.0)
    );

    hover(&mut app, root);
    tick(&mut app, 0.016);
    let first = visibility(&app, track);
    assert!(
        (first.thickness - 6.0).abs() < 1e-3,
        "without a visible track the thickness stays at the resting value, got {}",
        first.thickness
    );
    assert!(
        first.hover_color_progress > 0.0 && first.hover_color_progress < 0.25,
        "the color lerp is only just starting, got {}",
        first.hover_color_progress
    );
    assert_eq!(
        app.world().entity(track).get::<Node>().unwrap().width,
        Val::Px(6.0),
        "the track node follows the (unchanged) thickness"
    );

    // Half-way through the 200 ms color lerp the painted color sits between
    // the idle color (188 @ alpha 0.4, the RawScrollbar default) and the
    // configured hover color (grey 0.45 @ alpha 1.0).
    tick(&mut app, 0.084);
    let mid = visibility(&app, track);
    assert!(
        (mid.hover_color_progress - 0.5).abs() < 1e-2,
        "half the color lerp after 100 ms, got {}",
        mid.hover_color_progress
    );
    let painted_alpha = mid.painted_thumb_color().alpha();
    assert!(
        (painted_alpha - 0.7).abs() < 0.01,
        "painted alpha mid-lerp ≈ lerp(0.4, 1.0, 0.5) = 0.7, got {painted_alpha}"
    );

    tick(&mut app, 0.1);
    assert!((visibility(&app, track).hover_color_progress - 1.0).abs() < 1e-3);

    unhover(&mut app, root);
    tick(&mut app, 0.016);
    let left = visibility(&app, track);
    assert!(
        (left.thickness - 6.0).abs() < 1e-3,
        "thickness snaps back instantly on unhover, got {}",
        left.thickness
    );
    assert!(left.hover_color_progress < 1.0, "the color lerps back");
    tick(&mut app, 0.2);
    assert!((visibility(&app, track).thickness - 6.0).abs() < 1e-3);
}

#[test]
fn scrollbar_colors_and_min_thumb_length_are_configurable() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 200.0), Vec2::new(300.0, 800.0))
            .show_scrollbar(true)
            .scrollbar_colors(Color::srgb(1.0, 0.0, 0.0), Color::srgb(0.0, 0.0, 1.0))
            .scrollbar_min_thumb_length(24.0)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let (track, thumb) = scrollbar_nodes(&mut app, root);

    // WP-9/S-21: the built-in bar carries no native `Scrollbar`
    // widget anymore; the configured min thumb lives on the
    // visibility state the sync pass paints from.
    let state = visibility(&app, track);
    assert!((state.min_thumb_length_px - 24.0).abs() < 1e-3);
    assert_eq!(state.thumb_color, Color::srgb(1.0, 0.0, 0.0));
    assert_eq!(state.track_color, Color::srgb(0.0, 0.0, 1.0));

    // The configured thumb color reaches the painted thumb once faded in.
    hover(&mut app, root);
    tick(&mut app, 0.3);
    assert_eq!(
        app.world()
            .entity(thumb)
            .get::<BackgroundColor>()
            .unwrap()
            .0,
        Color::srgb(1.0, 0.0, 0.0)
    );
}

#[test]
fn scrollbar_min_thumb_constants_split_raw_and_material() {
    assert_eq!(RAW_SCROLLBAR_MIN_THUMB_DP, 18.0);
    assert_eq!(MATERIAL_SCROLLBAR_MIN_THUMB_DP, 48.0);

    // The built-in overlay keeps the Material default (48) for compatibility;
    // the RawScrollbar default (18) is one call away.
    let material = ScrollbarVisibility::default();
    assert_eq!(
        material.min_thumb_length_px,
        MATERIAL_SCROLLBAR_MIN_THUMB_DP
    );
    let raw = ScrollbarVisibility::new_raw(ScrollAxis::Vertical, ScrollbarVisibilityMode::Auto);
    assert_eq!(raw.min_thumb_length_px, RAW_SCROLLBAR_MIN_THUMB_DP);
    let configured = material.with_min_thumb_length(RAW_SCROLLBAR_MIN_THUMB_DP);
    assert_eq!(configured.min_thumb_length_px, RAW_SCROLLBAR_MIN_THUMB_DP);
}

#[test]
fn scrollbar_thumb_drag_position_is_adopted_with_staged_mapping() {
    // Staged parity (`scrollbar_thumb_drag_scrubs`): dragging the thumb of
    // a 90 px viewport over 208 px of content by 10 px moves the offset by
    // 10 * 208 / 90 = 23.111 px on both backends (Flutter's
    // `getTrackToScroll` and the native thumb drag agree there). The sync
    // pass adopts the native thumb drag's `ScrollPosition` write into the
    // state at exactly that offset.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(300.0, 90.0), Vec2::new(300.0, 208.0))
            .thumb_visibility(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    // Native thumb drag writes ScrollPosition = origin + travel * content/track.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollPosition>()
        .unwrap()
        .0 = Vec2::new(0.0, 23.111_111);
    app.update();

    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 23.111_111).abs() < 1e-3,
        "thumb drag adopts the staged 23.111 px offset, got {}",
        state.offset.y
    );
    let (fraction, normalized) = state.thumb_fraction_and_offset();
    assert!(
        (fraction - 90.0 / 208.0).abs() < 1e-3,
        "thumb fraction is viewport/content, got {fraction}"
    );
    assert!(
        (normalized - 23.111_111 / 118.0).abs() < 1e-3,
        "thumb normalized offset is offset/range, got {normalized}"
    );
}

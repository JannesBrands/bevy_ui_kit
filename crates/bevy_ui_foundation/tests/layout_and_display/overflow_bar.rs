//! Overflow bar tests, split from `layout_and_display`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use bevy::math::Vec2;
use bevy::ui::{
    AlignItems, AlignSelf, ComputedNode, FlexDirection, JustifyContent, Node, UiRect, Val,
};
use bevy_ui_foundation::layout::{
    MainAxisAlignment, OverflowBar, OverflowBarAlignment, TextDirection,
};
use bevy_ui_foundation::prelude::*;

use bevy_ui_foundation::layout::OverflowBarNode;

use super::common::{
    assert_close, children_of, component_of, computed_size, global_centre, node, test_app,
    test_app_with_ui,
};

#[test]
fn overflow_bar_switches_between_row_and_column_from_computed_widths() {
    let mut app = test_app();
    app.add_systems(
        bevy::app::Update,
        bevy_ui_foundation::layout::update_overflow_bars_system,
    );

    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(100.0),
            ..Node::default()
        })
        .id();
    app.world_mut().flush();

    let mut commands = app.world_mut().commands();
    let bar = OverflowBar::new()
        .spacing(8.0)
        .overflow_spacing(6.0)
        .overflow_alignment(OverflowBarAlignment::End)
        .child(Container::new().w_px(60.0))
        .child(Container::new().w_px(60.0))
        .spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();

    let children = children_of(&app, bar);
    assert_eq!(children.len(), 2);
    // Flutter's probe layout never shrinks OverflowBar children
    // (`overflow_bar.dart:501,507-515`): builder children are pinned at spawn
    // so Taffy measures their intrinsic widths instead of squeezing them into
    // the row width (which would make the row always "fit").
    for child in &children {
        assert_eq!(node(&app, *child).flex_shrink, 0.0);
    }
    app.world_mut()
        .entity_mut(parent)
        .get_mut::<ComputedNode>()
        .unwrap()
        .size = Vec2::new(100.0, 40.0);
    for child in &children {
        app.world_mut()
            .entity_mut(*child)
            .get_mut::<ComputedNode>()
            .unwrap()
            .size = Vec2::new(60.0, 24.0);
    }

    app.update();
    let overflow_node = node(&app, bar);
    assert_eq!(overflow_node.flex_direction, FlexDirection::Column);
    assert_eq!(overflow_node.align_items, AlignItems::FlexEnd);
    assert_eq!(overflow_node.align_self, AlignSelf::Stretch);
    assert_eq!(overflow_node.row_gap, Val::Px(6.0));
    assert_eq!(overflow_node.column_gap, Val::Px(0.0));

    // A wider parent fits both children plus the configured spacing, so the bar
    // returns to its horizontal layout. The style width follows the faked
    // computed size (WP-2 availability is reconstructed from styles first).
    app.world_mut()
        .entity_mut(parent)
        .get_mut::<Node>()
        .unwrap()
        .width = Val::Px(200.0);
    app.world_mut()
        .entity_mut(parent)
        .get_mut::<ComputedNode>()
        .unwrap()
        .size = Vec2::new(200.0, 40.0);
    app.update();
    let row_node = node(&app, bar);
    assert_eq!(row_node.flex_direction, FlexDirection::Row);
    assert_eq!(row_node.align_items, AlignItems::Center);
    assert_eq!(row_node.align_self, AlignSelf::Auto);
    assert_eq!(row_node.column_gap, Val::Px(8.0));
    assert_eq!(row_node.row_gap, Val::Px(0.0));

    // Flutter measures against the parent's *content* width, not its border
    // box: a 300 px parent with 60 px horizontal padding only offers 180 px, so
    // two 90 px children plus 8 px spacing overflow even though they would fit
    // into the 300 px border box.
    for child in &children {
        app.world_mut()
            .entity_mut(*child)
            .get_mut::<ComputedNode>()
            .unwrap()
            .size = Vec2::new(90.0, 24.0);
    }
    {
        let mut parent_entity = app.world_mut().entity_mut(parent);
        let mut parent_node = parent_entity.get_mut::<ComputedNode>().unwrap();
        parent_node.size = Vec2::new(300.0, 40.0);
        parent_node.padding = bevy::ui::prelude::BorderRect::axes(60.0, 0.0);
    }
    {
        // Keep the style consistent with the faked measurement (WP-2):
        // the reconstructed interval deflates the same 120px of padding.
        let mut parent_entity = app.world_mut().entity_mut(parent);
        let mut parent_style = parent_entity.get_mut::<Node>().unwrap();
        parent_style.width = Val::Px(300.0);
        parent_style.padding = UiRect::px(60.0, 60.0, 0.0, 0.0);
    }
    app.update();
    let padded_node = node(&app, bar);
    assert_eq!(padded_node.flex_direction, FlexDirection::Column);

    // Removing the padding exposes the full 300 px again and the same children
    // fit on one line (style padding removed in sync, as above).
    app.world_mut()
        .entity_mut(parent)
        .get_mut::<ComputedNode>()
        .unwrap()
        .padding = bevy::ui::prelude::BorderRect::ZERO;
    app.world_mut()
        .entity_mut(parent)
        .get_mut::<Node>()
        .unwrap()
        .padding = UiRect::ZERO;
    app.update();
    assert_eq!(node(&app, bar).flex_direction, FlexDirection::Row);

    // The sync re-pins a child whose shrink was reset (e.g. an imperatively
    // attached child): the write is change-gated but the pin is unconditional.
    app.world_mut()
        .entity_mut(children[0])
        .get_mut::<Node>()
        .unwrap()
        .flex_shrink = 1.0;
    app.update();
    assert_eq!(node(&app, children[0]).flex_shrink, 0.0);
    assert_eq!(node(&app, bar).flex_direction, FlexDirection::Row);

    // A definite bar width caps the available space (Flutter compares against
    // the constraints the bar itself received, `overflow_bar.dart:517`): the
    // same 188 px of children fit the 300 px parent but overflow a 100 px bar.
    app.world_mut()
        .entity_mut(bar)
        .get_mut::<Node>()
        .unwrap()
        .width = Val::Px(100.0);
    app.update();
    assert_eq!(node(&app, bar).flex_direction, FlexDirection::Column);
    app.world_mut()
        .entity_mut(bar)
        .get_mut::<Node>()
        .unwrap()
        .width = Val::Auto;
    app.update();
    assert_eq!(node(&app, bar).flex_direction, FlexDirection::Row);
}

#[test]
fn overflow_bar_resolves_alignment_against_text_direction() {
    let mut app = test_app();
    app.add_systems(
        bevy::app::Update,
        bevy_ui_foundation::layout::update_overflow_bars_system,
    );

    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(100.0),
            ..Node::default()
        })
        .id();
    app.world_mut().flush();

    let mut commands = app.world_mut().commands();
    let bar = OverflowBar::new()
        .alignment(MainAxisAlignment::Start)
        .text_direction(TextDirection::Rtl)
        .overflow_alignment(OverflowBarAlignment::End)
        .child(Container::new().w_px(60.0))
        .child(Container::new().w_px(60.0))
        .spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();

    // The row lays out from the right under RTL; start alignment stays at the
    // main-axis start (the right edge).
    let row_node = node(&app, bar);
    assert_eq!(row_node.flex_direction, FlexDirection::RowReverse);
    assert_eq!(row_node.justify_content, JustifyContent::FlexStart);

    let children = children_of(&app, bar);
    app.world_mut()
        .entity_mut(parent)
        .get_mut::<ComputedNode>()
        .unwrap()
        .size = Vec2::new(100.0, 40.0);
    for child in &children {
        app.world_mut()
            .entity_mut(*child)
            .get_mut::<ComputedNode>()
            .unwrap()
            .size = Vec2::new(60.0, 24.0);
    }
    app.update();

    // The overflow column mirrors End to the left edge as well.
    let overflow_node = node(&app, bar);
    assert_eq!(overflow_node.flex_direction, FlexDirection::Column);
    assert_eq!(overflow_node.align_items, AlignItems::FlexStart);
}

#[test]
fn overflow_bar_that_fits_stays_horizontal_with_spacing_real_layout() {
    // Real Taffy layout (not faked ComputedNodes): 3 x 80 px children plus
    // 2 x 8 px spacing = 256 px in a 300 px column parent. Flutter keeps the
    // horizontal layout (`overflow_bar.dart:535-580`): the bar shrink-wraps to
    // the actual width, children sit at y = 0 with `spacing` between them.
    let mut app = test_app_with_ui();

    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn(Node {
            width: Val::Px(300.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..Default::default()
        })
        .id();
    let bar = OverflowBar::new()
        .spacing(8.0)
        .overflow_spacing(4.0)
        .child(Container::new().w_px(80.0).h_px(24.0))
        .child(Container::new().w_px(80.0).h_px(24.0))
        .child(Container::new().w_px(80.0).h_px(24.0))
        .spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();

    for _ in 0..4 {
        app.update();
    }

    assert_eq!(node(&app, bar).flex_direction, FlexDirection::Row);
    assert_eq!(node(&app, bar).column_gap, Val::Px(8.0));
    let bar_size = computed_size(&app, bar);
    assert_close(bar_size.x, 256.0, 1.0, "fits bar width (3*80 + 2*8)");
    assert_close(bar_size.y, 24.0, 1.0, "fits bar height");

    let children = children_of(&app, bar);
    assert_eq!(children.len(), 3);
    let bar_centre = global_centre(&app, bar);
    let centres: Vec<Vec2> = children
        .iter()
        .map(|child| global_centre(&app, *child))
        .collect();
    for (index, child) in children.iter().enumerate() {
        assert_close(computed_size(&app, *child).x, 80.0, 1.0, "child width");
        assert_close(computed_size(&app, *child).y, 24.0, 1.0, "child height");
        // All three centres share the bar's centre line (cross-axis centred).
        assert_close(centres[index].y - bar_centre.y, 0.0, 1.0, "child y offset");
        if index > 0 {
            // Adjacent centres are one child width plus the spacing apart.
            assert_close(
                centres[index].x - centres[index - 1].x,
                88.0,
                1.0,
                "child x step (80 + 8 spacing)",
            );
        }
    }
}

#[test]
fn overflow_bar_overflows_to_vertical_stack_and_recovers_real_layout() {
    // Real Taffy layout: 3 x 120 px children plus 2 x 8 px spacing = 376 px
    // in a 200 px column parent (`AlignItems::FlexStart`, like the gallery
    // card's `CrossAxisAlignment.start`). Flutter switches to the vertical
    // layout (`overflow_bar.dart:517-534`): the bar takes the full available
    // width, children stack with `overflowSpacing` between them, and each
    // child keeps the width it was laid out with under loosened constraints
    // (120 px here - loose, not stretched to 200 px; `overflow_bar.dart:501`).
    // Without the crate's shrink pin Taffy would squeeze the row's children
    // to ~(200 - 16) / 3 px each, the measured sum would always fit, and this
    // test would observe a squeezed row instead of the stack.
    let mut app = test_app_with_ui();

    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn(Node {
            width: Val::Px(200.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..Default::default()
        })
        .id();
    let bar = OverflowBar::new()
        .spacing(8.0)
        .overflow_spacing(4.0)
        .child(Container::new().w_px(120.0).h_px(24.0))
        .child(Container::new().w_px(120.0).h_px(24.0))
        .child(Container::new().w_px(120.0).h_px(24.0))
        .spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();

    // Layout (PostUpdate) and the flip (Update) need a few frames to converge.
    for _ in 0..4 {
        app.update();
    }

    let overflow_node = node(&app, bar);
    assert_eq!(overflow_node.flex_direction, FlexDirection::Column);
    assert_eq!(overflow_node.row_gap, Val::Px(4.0));
    assert_eq!(overflow_node.column_gap, Val::Px(0.0));

    let bar_size = computed_size(&app, bar);
    assert_close(
        bar_size.x,
        200.0,
        1.0,
        "overflow bar width (full available)",
    );
    assert_close(bar_size.y, 80.0, 1.0, "overflow bar height (3*24 + 2*4)");

    let children = children_of(&app, bar);
    assert_eq!(children.len(), 3);
    let bar_centre = global_centre(&app, bar);
    let centres: Vec<Vec2> = children
        .iter()
        .map(|child| global_centre(&app, *child))
        .collect();
    for (index, child) in children.iter().enumerate() {
        // Loose sizing: the child keeps its authored 120 px width. A shrink
        // pin failure would show up here as ~61 px squeezed widths.
        assert_close(
            computed_size(&app, *child).x,
            120.0,
            1.0,
            "stacked child width",
        );
        assert_close(
            computed_size(&app, *child).y,
            24.0,
            1.0,
            "stacked child height",
        );
        assert_eq!(node(&app, *child).flex_shrink, 0.0);
        // Start alignment (Flutter's default): every child hugs the left edge,
        // so all centres share the same x, offset -40 from the bar centre.
        assert_close(
            centres[index].x - bar_centre.x,
            -40.0,
            1.0,
            "stacked child x offset (left-aligned)",
        );
        if index > 0 {
            // Stacked centres are one child height plus the overflow spacing
            // apart, in child order (down direction).
            assert_close(
                (centres[index].y - centres[index - 1].y).abs(),
                28.0,
                1.0,
                "stacked child y step (24 + 4 overflow spacing)",
            );
        }
    }
    assert!(
        (centres[0].y - centres[1].y) * (centres[1].y - centres[2].y) > 0.0,
        "stacked children keep document order top-to-bottom: {centres:?}"
    );

    // Widening the parent back past 376 px restores the horizontal row.
    app.world_mut()
        .entity_mut(parent)
        .get_mut::<Node>()
        .unwrap()
        .width = Val::Px(400.0);
    for _ in 0..4 {
        app.update();
    }

    assert_eq!(node(&app, bar).flex_direction, FlexDirection::Row);
    let bar_size = computed_size(&app, bar);
    assert_close(bar_size.x, 376.0, 1.0, "restored row width (3*120 + 2*8)");
    assert_close(bar_size.y, 24.0, 1.0, "restored row height");
    let centres: Vec<Vec2> = children
        .iter()
        .map(|child| global_centre(&app, *child))
        .collect();
    let bar_centre = global_centre(&app, bar);
    for (index, child) in children.iter().enumerate() {
        assert_close(
            computed_size(&app, *child).x,
            120.0,
            1.0,
            "restored child width",
        );
        assert_close(
            centres[index].y - bar_centre.y,
            0.0,
            1.0,
            "restored child y offset",
        );
        if index > 0 {
            assert_close(
                centres[index].x - centres[index - 1].x,
                128.0,
                1.0,
                "restored child x step (120 + 8 spacing)",
            );
        }
    }
}

#[test]
fn overflow_bar_borderline_sum_flips_with_exact_delta_and_restores_auto_width() {
    // Flutter compares exactly (`actualWidth > constraints.maxWidth`,
    // `overflow_bar.dart:517`): a sum of 200.3 in a 200px parent flips
    // even though the old `+0.5` tolerance called it a fit (WP-11/C19).
    // The flip also upgrades the bar's `auto` width to the full
    // available width, and the return flip restores `auto`
    // (`Size(constraints.maxWidth, …)`, `overflow_bar.dart:534`).
    let mut app = test_app();
    app.add_systems(
        bevy::app::Update,
        bevy_ui_foundation::layout::update_overflow_bars_system,
    );

    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(200.0),
            ..Node::default()
        })
        .id();
    app.world_mut().flush();

    let mut commands = app.world_mut().commands();
    let bar = OverflowBar::new()
        .child(Container::new().w_px(60.0))
        .child(Container::new().w_px(60.0))
        .spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();

    let children = children_of(&app, bar);
    app.world_mut()
        .entity_mut(parent)
        .get_mut::<ComputedNode>()
        .unwrap()
        .size = Vec2::new(200.0, 40.0);
    let set_child_widths = |app: &mut bevy::app::App, width: f32| {
        for child in &children {
            app.world_mut()
                .entity_mut(*child)
                .get_mut::<ComputedNode>()
                .unwrap()
                .size = Vec2::new(width, 24.0);
        }
    };

    // Exactly full: 100 + 100 = 200 fits (Flutter's `>` is strict).
    set_child_widths(&mut app, 100.0);
    app.update();
    assert_eq!(node(&app, bar).flex_direction, FlexDirection::Row);
    assert_eq!(node(&app, bar).width, Val::Auto);

    // 0.3px over: flips, and the vertical bar takes the full width.
    set_child_widths(&mut app, 100.15);
    app.update();
    assert_eq!(node(&app, bar).flex_direction, FlexDirection::Column);
    assert_eq!(node(&app, bar).width, Val::Percent(100.0));
    assert!(
        component_of::<OverflowBarNode>(&app, bar).width_is_runtime_fill,
        "the 100% width is recorded as a runtime fill"
    );

    // Fitting again restores the horizontal layout and the `auto` width.
    set_child_widths(&mut app, 90.0);
    app.update();
    assert_eq!(node(&app, bar).flex_direction, FlexDirection::Row);
    assert_eq!(node(&app, bar).width, Val::Auto);
    assert!(
        !component_of::<OverflowBarNode>(&app, bar).width_is_runtime_fill,
        "the return flip clears the runtime-fill flag"
    );
}

#[test]
fn overflow_bar_fit_sum_includes_child_margins() {
    // Flutter sums the laid-out child sizes (`overflow_bar.dart:507-515`),
    // which include the margin a child carries inside its render size.
    // In Bevy the margin sits outside the child's border box, so the
    // measured sum must add it back (WP-11/C19, re-audit C07): two
    // 90px children with 10px margins on both sides need 220px, not 180px.
    let mut app = test_app();
    app.add_systems(
        bevy::app::Update,
        bevy_ui_foundation::layout::update_overflow_bars_system,
    );

    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(200.0),
            ..Node::default()
        })
        .id();
    app.world_mut().flush();

    let mut commands = app.world_mut().commands();
    let bar = OverflowBar::new()
        .child(Container::new().w_px(90.0))
        .child(Container::new().w_px(90.0))
        .spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();

    let children = children_of(&app, bar);
    app.world_mut()
        .entity_mut(parent)
        .get_mut::<ComputedNode>()
        .unwrap()
        .size = Vec2::new(200.0, 40.0);
    for child in &children {
        app.world_mut()
            .entity_mut(*child)
            .get_mut::<ComputedNode>()
            .unwrap()
            .size = Vec2::new(90.0, 24.0);
    }
    app.update();
    assert_eq!(
        node(&app, bar).flex_direction,
        FlexDirection::Row,
        "180px of border boxes fit the 200px parent"
    );

    for child in &children {
        app.world_mut()
            .entity_mut(*child)
            .get_mut::<Node>()
            .unwrap()
            .margin = UiRect::px(10.0, 10.0, 0.0, 0.0);
    }
    app.update();
    assert_eq!(
        node(&app, bar).flex_direction,
        FlexDirection::Column,
        "220px including margins overflow the 200px parent"
    );
}

#[test]
fn overflow_bar_host_min_width_raises_available_and_is_never_rewritten() {
    // A definite host `min_width` raises the effective maximum
    // (Flutter's `normalize`: maximum rises to minimum,
    // `rendering/box.dart`): 150px of children fit a 100px parent
    // whose bar carries `min_width: 200`, and the host value survives
    // the sync — it is clamped against, never deleted (re-audit C07).
    let mut app = test_app();
    app.add_systems(
        bevy::app::Update,
        bevy_ui_foundation::layout::update_overflow_bars_system,
    );

    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(100.0),
            ..Node::default()
        })
        .id();
    app.world_mut().flush();

    let mut commands = app.world_mut().commands();
    let bar = OverflowBar::new()
        .child(Container::new().w_px(75.0))
        .child(Container::new().w_px(75.0))
        .spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();

    let children = children_of(&app, bar);
    app.world_mut()
        .entity_mut(parent)
        .get_mut::<ComputedNode>()
        .unwrap()
        .size = Vec2::new(100.0, 40.0);
    for child in &children {
        app.world_mut()
            .entity_mut(*child)
            .get_mut::<ComputedNode>()
            .unwrap()
            .size = Vec2::new(75.0, 24.0);
    }
    app.world_mut()
        .entity_mut(bar)
        .get_mut::<Node>()
        .unwrap()
        .min_width = Val::Px(200.0);
    app.update();

    assert_eq!(
        node(&app, bar).flex_direction,
        FlexDirection::Row,
        "150px fits the raised 200px effective maximum"
    );
    assert_eq!(
        node(&app, bar).min_width,
        Val::Px(200.0),
        "the host minimum is preserved, not pinned away"
    );
}

#[test]
fn overflow_bar_overflow_column_centres_children_across_full_width_real_layout() {
    // Real Taffy layout in a *row* parent: `align_self: Stretch` on
    // the bar cannot widen it there (it stretches the cross axis), so
    // only the runtime `100%` width fill makes the vertical column
    // span the available width — which `Center` overflow alignment
    // needs (`overflow_bar.dart:525-534`, WP-11/C19).
    let mut app = test_app_with_ui();

    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn(Node {
            width: Val::Px(200.0),
            height: Val::Px(600.0),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::FlexStart,
            ..Default::default()
        })
        .id();
    let bar = OverflowBar::new()
        .spacing(8.0)
        .overflow_spacing(4.0)
        .overflow_alignment(OverflowBarAlignment::Center)
        .child(Container::new().w_px(120.0).h_px(24.0))
        .child(Container::new().w_px(120.0).h_px(24.0))
        .child(Container::new().w_px(120.0).h_px(24.0))
        .spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();

    for _ in 0..5 {
        app.update();
    }

    let bar_node = node(&app, bar);
    assert_eq!(bar_node.flex_direction, FlexDirection::Column);
    assert_eq!(bar_node.width, Val::Percent(100.0));
    assert_close(
        computed_size(&app, bar).x,
        200.0,
        1.0,
        "overflow column spans the full available width",
    );

    let children = children_of(&app, bar);
    let bar_centre = global_centre(&app, bar);
    for child in &children {
        assert_close(
            computed_size(&app, *child).x,
            120.0,
            1.0,
            "stacked child width (loose, not stretched)",
        );
        assert_close(
            global_centre(&app, *child).x - bar_centre.x,
            0.0,
            1.0,
            "centred child shares the bar centre x",
        );
    }
}

#[test]
fn overflow_bar_live_directionality_syncs_horizontal_and_overflow_columns() {
    let mut app = test_app_with_ui();

    // Flutter reads `textDirection ?? Directionality.of(context)`
    // (`overflow_bar.dart:195-218`): an ancestor change reaches an
    // existing bar's row direction and vertical overflow alignment.
    let narrow_host = app
        .world_mut()
        .spawn((
            Node {
                width: Val::Px(200.0),
                height: Val::Px(400.0),
                flex_direction: FlexDirection::Column,
                ..Node::default()
            },
            UiDirectionality::ltr(),
        ))
        .id();
    let wide_host = app
        .world_mut()
        .spawn((
            Node {
                width: Val::Px(400.0),
                height: Val::Px(400.0),
                flex_direction: FlexDirection::Column,
                ..Node::default()
            },
            UiDirectionality::ltr(),
        ))
        .id();

    let mut commands = app.world_mut().commands();
    let vertical_bar = OverflowBar::new()
        .spacing(8.0)
        .overflow_spacing(4.0)
        .overflow_alignment(OverflowBarAlignment::End)
        .child(Container::new().w_px(120.0).h_px(24.0))
        .child(Container::new().w_px(120.0).h_px(24.0))
        .spawn_into(&mut commands, Some(narrow_host));
    let horizontal_bar = OverflowBar::new()
        .spacing(8.0)
        .overflow_alignment(OverflowBarAlignment::End)
        .child(Container::new().w_px(120.0).h_px(24.0))
        .child(Container::new().w_px(120.0).h_px(24.0))
        .spawn_into(&mut commands, Some(wide_host));
    let explicit_ltr_bar = OverflowBar::new()
        .spacing(8.0)
        .text_direction(TextDirection::Ltr)
        .overflow_alignment(OverflowBarAlignment::End)
        .child(Container::new().w_px(120.0).h_px(24.0))
        .child(Container::new().w_px(120.0).h_px(24.0))
        .spawn_into(&mut commands, Some(wide_host));
    drop(commands);
    app.world_mut().flush();

    for _ in 0..5 {
        app.update();
    }
    let vertical_node = node(&app, vertical_bar);
    assert_eq!(vertical_node.flex_direction, FlexDirection::Column);
    assert_eq!(
        vertical_node.align_items,
        AlignItems::FlexEnd,
        "LTR overflow End aligns to the right edge"
    );
    assert_eq!(
        node(&app, horizontal_bar).flex_direction,
        FlexDirection::Row
    );
    assert_eq!(node(&app, horizontal_bar).align_items, AlignItems::Center);
    assert_eq!(
        node(&app, explicit_ltr_bar).flex_direction,
        FlexDirection::Row
    );

    for host in [narrow_host, wide_host] {
        app.world_mut()
            .get_mut::<UiDirectionality>(host)
            .unwrap()
            .direction = TextDirection::Rtl;
    }
    for _ in 0..5 {
        app.update();
    }

    // RTL mirrors OverflowBarAlignment End to the leading (left) edge
    // (`overflow_bar.dart:525-528`) and reverses the horizontal row.
    let vertical_node = node(&app, vertical_bar);
    assert_eq!(vertical_node.flex_direction, FlexDirection::Column);
    assert_eq!(
        vertical_node.align_items,
        AlignItems::FlexStart,
        "RTL overflow End aligns to the left edge"
    );
    let horizontal_node = node(&app, horizontal_bar);
    assert_eq!(horizontal_node.flex_direction, FlexDirection::RowReverse);
    assert_eq!(horizontal_node.align_items, AlignItems::Center);
    assert_eq!(
        component_of::<OverflowBarNode>(&app, horizontal_bar).text_direction,
        TextDirection::Rtl
    );
    // Explicit `text_direction(Ltr)` wins over the runtime ancestor.
    assert_eq!(
        node(&app, explicit_ltr_bar).flex_direction,
        FlexDirection::Row
    );
    assert_eq!(
        component_of::<OverflowBarNode>(&app, explicit_ltr_bar).text_direction,
        TextDirection::Ltr
    );

    app.world_mut()
        .get_mut::<UiDirectionality>(wide_host)
        .unwrap()
        .direction = TextDirection::Ltr;
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(
        node(&app, horizontal_bar).flex_direction,
        FlexDirection::Row
    );
    assert_eq!(
        component_of::<OverflowBarNode>(&app, horizontal_bar).text_direction,
        TextDirection::Ltr
    );
}

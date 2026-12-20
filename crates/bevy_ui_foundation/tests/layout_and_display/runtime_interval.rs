//! Incoming-interval reconstruction (WP-2, C03).
//!
//! Flutter references are the `rendering/flex.dart` /
//! `rendering/stack.dart` / `rendering/shifted_box.dart` /
//! `widgets/overflow_bar.dart` sources noted per test. The runtime
//! systems run in `Update` against the previous frame's layout, so
//! every assertion updates the app until the runtime write and the
//! following layout pass have settled. Each case puts a shrink-wrapping
//! ancestor between a definite parent and the effect under test: the
//! pre-WP-2 measured-parent path sized against that ancestor's content
//! (itself derived from the child), while the reconstructed interval
//! carries the definite maximum above it.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::panic
)]

use std::sync::{Arc, Mutex};

use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::text::{EmSize, RemSize};
use bevy::ui::{AlignItems, BoxSizing, FlexDirection, Node, UiRect, Val};
use bevy_ui_foundation::layout::{
    BoxConstraints, ConstrainedBox, Expanded, Flexible, FractionallySizedBox, Grid, LayoutBuilder,
    LimitedBox, MainAxisAlignment, OverflowBar, Row, SizedBox, StackFit,
};
use bevy_ui_foundation::prelude::*;

use super::common::{
    assert_close, children_of, computed_size, global_centre, node, spawn_root, test_app_with_ui,
};

fn only_child(app: &bevy::app::App, parent: Entity) -> Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

fn settle(app: &mut bevy::app::App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

#[test]
fn column_max_through_auto_card_fills_the_definite_interval() {
    let mut app = test_app_with_ui();

    // `MainAxisSize.max` under a finite maximum fills it
    // (`rendering/flex.dart:1290` › `idealMainSize`). The auto card
    // between the 600px parent and the column shrink-wraps to the
    // column's content (100px), so the old measured-parent fill
    // stopped at 100px; the interval through the card still carries
    // the parent's 600px maximum.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Container::new().child(
                    Column::new()
                        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                        .child(Container::new().size_px(50.0, 50.0))
                        .child(Container::new().size_px(50.0, 50.0)),
                ),
            ),
    );
    let card = only_child(&app, root);
    let column = only_child(&app, card);

    app.update();
    app.update();
    app.update();

    assert_close(computed_size(&app, column).y, 600.0, 1.0, "column height");
    assert_close(computed_size(&app, card).y, 600.0, 1.0, "card height");
    let children = children_of(&app, column);
    assert_eq!(children.len(), 2);
    let spread = global_centre(&app, children[1]).y - global_centre(&app, children[0]).y;
    assert_close(spread, 550.0, 2.0, "spaceBetween child spread");
}

#[test]
fn fractional_through_auto_padding_uses_the_deflated_interval() {
    let mut app = test_app_with_ui();

    // `RenderFractionallySizedOverflowBox` (`rendering/shifted_box.dart`
    // › `performLayout`; `:1182` constrains the child size): under a
    // finite incoming maximum the child is tight at `factor * max`.
    // Through auto padding the incoming maximum is the definite
    // parent's 800x600 deflated by the 10px padding on each side, so
    // the half-size box is 390x290 — not the shrunken padding content
    // the measured-parent path used.
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Padding::new(10.0)
                    .child(FractionallySizedBox::uniform(0.5).child(Container::new())),
            ),
    );
    let padding = only_child(&app, root);
    let outer = only_child(&app, padding);
    let inner = only_child(&app, outer);

    app.update();
    app.update();
    app.update();
    app.update();

    let inner_size = computed_size(&app, inner);
    assert_close(inner_size.x, 390.0, 1.0, "fractional inner width");
    assert_close(inner_size.y, 290.0, 1.0, "fractional inner height");
    let outer_size = computed_size(&app, outer);
    assert_close(outer_size.x, 390.0, 1.0, "fractional outer width");
    assert_close(outer_size.y, 290.0, 1.0, "fractional outer height");
}

#[test]
fn layout_builder_receives_reconstructed_minima() {
    let mut app = test_app_with_ui();

    // Flutter's `LayoutBuilder` receives the real incoming
    // `BoxConstraints` (`widgets/layout_builder.dart`): a card bounded
    // by `minWidth: 150` inside a definite 400x300 parent hands the
    // builder `150..=400` wide (the constrained-box enforce), not the
    // old always-loose `0..=measured`.
    let captured: Arc<Mutex<Option<BoxConstraints>>> = Arc::new(Mutex::new(None));
    let captured_in_builder = Arc::clone(&captured);
    let mut card = Container::new();
    card.style_mut().min_width = Val::Px(150.0);
    let card = card.child(LayoutBuilder::new(move |constraints, _root, _commands| {
        *captured_in_builder.lock().expect("capture lock") = Some(*constraints);
    }));
    let _root = spawn_root(&mut app, Container::new().size_px(400.0, 300.0).child(card));

    app.update();
    app.update();
    app.update();

    let constraints = captured
        .lock()
        .expect("capture lock")
        .expect("layout builder ran");
    assert_close(constraints.min_width, 150.0, 0.01, "builder min width");
    assert_close(constraints.max_width, 400.0, 0.01, "builder max width");
    assert_close(constraints.min_height, 0.0, 0.01, "builder min height");
    assert_close(constraints.max_height, 300.0, 0.01, "builder max height");
}

#[test]
fn content_box_and_margins_price_the_builder_interval() {
    // WP-25-8/F-10: the pure fold prices an ancestor's `box_sizing`
    // and margins, so the builder inside a `ContentBox` 800x400 box
    // with 30px of padding/border per axis receives a tight
    // 800x400 content interval (its authored content size, not
    // 770x370), and the builder inside a margined `auto` card
    // receives the definite 1000px maximum deflated by the card's
    // 40px of horizontal margins — exactly the interval Flutter's
    // `LayoutBuilder` would be handed (`widgets/layout_builder.dart`).
    let mut app = test_app_with_ui();

    let captured_content: Arc<Mutex<Option<BoxConstraints>>> = Arc::new(Mutex::new(None));
    let captured_in_content = Arc::clone(&captured_content);
    let mut content_box = Container::new().size_px(800.0, 400.0);
    {
        let style = content_box.style_mut();
        style.box_sizing = BoxSizing::ContentBox;
        style.padding = UiRect::px(10.0, 10.0, 10.0, 10.0);
        style.border = UiRect::px(5.0, 5.0, 5.0, 5.0);
        style.margin = UiRect::px(20.0, 20.0, 0.0, 0.0);
    }
    let card = content_box.child(LayoutBuilder::new(move |constraints, _root, _commands| {
        *captured_in_content.lock().expect("capture lock") = Some(*constraints);
    }));
    let _root = spawn_root(
        &mut app,
        Container::new()
            .size_px(1000.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(card),
    );

    let captured_margin: Arc<Mutex<Option<BoxConstraints>>> = Arc::new(Mutex::new(None));
    let captured_in_margin = Arc::clone(&captured_margin);
    let mut margined = Container::new();
    margined.style_mut().margin = UiRect::px(20.0, 20.0, 0.0, 0.0);
    let margined_card = margined.child(LayoutBuilder::new(move |constraints, _root, _commands| {
        *captured_in_margin.lock().expect("capture lock") = Some(*constraints);
    }));
    let _margined_root = spawn_root(
        &mut app,
        Container::new()
            .size_px(1000.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(margined_card),
    );

    app.update();
    app.update();
    app.update();

    let content = captured_content
        .lock()
        .expect("capture lock")
        .expect("content-box builder ran");
    assert_close(content.min_width, 800.0, 0.01, "content-box min width");
    assert_close(content.max_width, 800.0, 0.01, "content-box max width");
    assert_close(content.min_height, 400.0, 0.01, "content-box min height");
    assert_close(content.max_height, 400.0, 0.01, "content-box max height");

    let margined = captured_margin
        .lock()
        .expect("capture lock")
        .expect("margined builder ran");
    assert_close(margined.min_width, 0.0, 0.01, "margined min width");
    assert_close(margined.max_width, 960.0, 0.01, "margined max width");
    assert_close(margined.min_height, 0.0, 0.01, "margined min height");
    assert_close(margined.max_height, 600.0, 0.01, "margined max height");
}

#[test]
fn stack_expand_through_auto_card_takes_the_interval_biggest() {
    let mut app = test_app_with_ui();

    // `_computeSize` (`rendering/stack.dart:631`): a stack with
    // `StackFit.expand` takes the biggest size the incoming
    // constraints allow. Through the auto card that maximum is still
    // the definite parent's 300x200, not the card's measured content
    // (which derives from the stack itself).
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(300.0, 200.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Container::new().child(Stack::new().fit(StackFit::Expand).child(Container::new())),
            ),
    );
    let card = only_child(&app, root);
    let stack = only_child(&app, card);
    let child = only_child(&app, stack);

    app.update();
    app.update();
    app.update();
    app.update();

    let stack_size = computed_size(&app, stack);
    assert_close(stack_size.x, 300.0, 1.0, "expand stack width");
    assert_close(stack_size.y, 200.0, 1.0, "expand stack height");
    let child_size = computed_size(&app, child);
    assert_close(child_size.x, 300.0, 1.0, "expand child width");
    assert_close(child_size.y, 200.0, 1.0, "expand child height");
}

#[test]
fn overflow_bar_availability_uses_the_interval_through_an_auto_card() {
    // Real Taffy layout: 3 x 120 px children plus 2 x 8 px spacing =
    // 376 px. The truncating parent is 300 px wide, but the auto card
    // between parent and bar shrink-wraps to the bar's row width
    // (376 px), so the old measured-parent availability always "fit".
    // Flutter compares the row sum against the incoming maximum
    // (`overflow_bar.dart:517`): 376 > 300 flips to the column.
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
    let card = Container::new()
        .child(
            OverflowBar::new()
                .spacing(8.0)
                .overflow_spacing(4.0)
                .child(Container::new().size_px(120.0, 24.0))
                .child(Container::new().size_px(120.0, 24.0))
                .child(Container::new().size_px(120.0, 24.0)),
        )
        .spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();

    let bar = only_child(&app, card);

    for _ in 0..4 {
        app.update();
    }

    let bar_node = node(&app, bar);
    assert_eq!(bar_node.flex_direction, FlexDirection::Column);
    assert_eq!(bar_node.row_gap, Val::Px(4.0));
}

#[test]
fn tight_flex_allocation_enforces_constrained_box_inside_expanded() {
    // C-02 (re-audit-3): Flutter hands a tight flex child the allocation
    // as tight constraints (`rendering/flex.dart:893-924`
    // `_constraintsForFlexChild`), and `RenderConstrainedBox` enforces its
    // additional constraints into the incoming interval
    // (`rendering/box.dart:222-229`, `rendering/proxy_box.dart`: the
    // additional constraints are enforced into the incoming ones). An
    // 800px `Row` therefore caps a `maxWidth: 1000` box inside `Expanded`
    // at the 800px allocation — the interval break at the flex main axis
    // must not leave the enforce unbounded.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Row::new().child(
                    Expanded::new().child(
                        ConstrainedBox::new(BoxConstraints::new(0.0, 1000.0, 0.0, f32::INFINITY))
                            .child(Container::new().size_px(1000.0, 20.0)),
                    ),
                ),
            ),
    );
    let row = only_child(&app, root);
    let wrapper = only_child(&app, row);
    let outer = only_child(&app, wrapper);
    let inner = only_child(&app, outer);
    let child = only_child(&app, inner);

    settle(&mut app, 5);

    assert_close(
        computed_size(&app, child).x,
        800.0,
        1.0,
        "constrained child clamped to the Expanded allocation",
    );
    assert_eq!(node(&app, inner).max_width, Val::Px(800.0));
    assert_eq!(node(&app, outer).max_width, Val::Px(800.0));
}

#[test]
fn tight_flex_allocation_neutralises_limited_box_inside_expanded() {
    // C-02: `RenderLimitedBox._limitConstraints`
    // (`rendering/proxy_box.dart:398-409`) caps only an unbounded axis;
    // a tight flex allocation is bounded, so `LimitedBox(maxWidth: 100)`
    // inside `Expanded` in an 800px row must not cap the box at 100.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(Row::new().child(Expanded::new().child(
                LimitedBox::new(100.0, 100.0).child(Container::new().size_px(300.0, 20.0)),
            ))),
    );
    let row = only_child(&app, root);
    let wrapper = only_child(&app, row);
    let limited = only_child(&app, wrapper);

    settle(&mut app, 5);

    assert_eq!(node(&app, limited).max_width, Val::Auto);
    assert_close(
        computed_size(&app, limited).x,
        800.0,
        1.0,
        "limited box fills its tight allocation uncapped",
    );
}

#[test]
fn tight_flex_allocation_enforces_sized_box_inside_expanded() {
    // C-02: `SizedBox` is `BoxConstraints.tightFor` enforced into the
    // incoming interval (`widgets/basic.dart`,
    // `rendering/proxy_box.dart` › `RenderConstrainedBox`): a 1000px box
    // inside `Expanded` in an 800px row is 800, and its explicit child
    // loses against the enforced extent.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(Row::new().child(Expanded::new().child(
                SizedBox::from_size(1000.0, 20.0).child(Container::new().size_px(200.0, 20.0)),
            ))),
    );
    let row = only_child(&app, root);
    let wrapper = only_child(&app, row);
    let sized = only_child(&app, wrapper);
    let child = only_child(&app, sized);

    settle(&mut app, 5);

    assert_close(
        computed_size(&app, sized).x,
        800.0,
        1.0,
        "sized box clamped to the Expanded allocation",
    );
    assert_close(
        computed_size(&app, child).x,
        800.0,
        1.0,
        "sized child tightened to the allocation",
    );
}

#[test]
fn loose_flex_allocation_caps_constrained_box_with_sibling() {
    // C-02: a loose flex child gets `min 0 / max allocation`
    // (`rendering/flex.dart:900-903`: tight ⇒ min = allocation, loose ⇒
    // min = 0, max = allocation). With a 200px non-flex sibling in an
    // 800px row the loose allocation is 600, so an 800px child inside a
    // `maxWidth: 1000` box clamps to 600 (enforce, `rendering/box.dart:222-229`).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Row::new()
                    .child(Container::new().size_px(200.0, 20.0))
                    .child(
                        Flexible::new(1.0).child(
                            ConstrainedBox::new(BoxConstraints::new(
                                0.0,
                                1000.0,
                                0.0,
                                f32::INFINITY,
                            ))
                            .child(Container::new().size_px(800.0, 20.0)),
                        ),
                    ),
            ),
    );
    let row = only_child(&app, root);
    let wrapper = children_of(&app, row)[1];
    let outer = only_child(&app, wrapper);
    let inner = only_child(&app, outer);
    let child = only_child(&app, inner);

    settle(&mut app, 6);

    assert_close(
        computed_size(&app, child).x,
        600.0,
        1.0,
        "constrained child clamped to the loose allocation",
    );
    assert_eq!(node(&app, inner).max_width, Val::Px(600.0));
}

#[test]
fn tight_flex_allocation_follows_constrained_box_above_expanded() {
    // C-L01 (WP-24-2): the measured-allocation overlay must qualify the
    // flex container through the `ConstrainedBox` pass-through pair
    // *above* the `Expanded` wrapper, exactly like the pass below it
    // (`rendering/flex.dart:893-924`: a tight child gets
    // `min == max ==` its share of the *column's* height). The column is
    // 600px tall with a 100px sibling, so the tight allocation on the
    // height axis is 500px: the inner `maxHeight: 1000` box below the
    // wrapper enforces to 500px on the height (never to a width-priced
    // overflow), and its 1000px leaf computes at 500px tall.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Column::new()
                    .child(Container::new().size_px(10.0, 100.0))
                    .child(
                        ConstrainedBox::new(BoxConstraints::new(0.0, 1000.0, 0.0, 1000.0)).child(
                            Expanded::new().child(
                                ConstrainedBox::new(BoxConstraints::new(0.0, 1000.0, 0.0, 1000.0))
                                    .child(Container::new().size_px(1000.0, 1000.0)),
                            ),
                        ),
                    ),
            ),
    );
    let column = only_child(&app, root);
    let outer_above = children_of(&app, column)[1];
    let inner_above = only_child(&app, outer_above);
    let wrapper = only_child(&app, inner_above);
    let outer_below = only_child(&app, wrapper);
    let inner_below = only_child(&app, outer_below);
    let child = only_child(&app, inner_below);

    settle(&mut app, 6);

    assert_eq!(node(&app, inner_below).max_height, Val::Px(500.0));
    assert_close(
        computed_size(&app, child).y,
        500.0,
        1.0,
        "constrained child clamped to the column allocation through the pass-through pair",
    );
}

#[test]
fn loose_flex_allocation_sizes_fractional_box_without_decay() {
    // C-02 + fractional sizing (`rendering/shifted_box.dart`: the child
    // gets tight `factor * max`): a loose `Flexible` in an 800px row has
    // allocation maximum 800, so a 0.5 fractional box settles at 400 and
    // stays there — the loose allocation must come from the flex
    // container, not the shrink-wrapped wrapper size (which would decay
    // the factor 800 → 400 → 200 … every frame).
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new()
            .size_px(800.0, 600.0)
            .align_items(AlignItems::FlexStart)
            .child(
                Row::new().child(
                    Flexible::new(1.0)
                        .child(FractionallySizedBox::uniform(0.5).child(Container::new())),
                ),
            ),
    );
    let row = only_child(&app, root);
    let wrapper = only_child(&app, row);
    let outer = only_child(&app, wrapper);

    settle(&mut app, 6);

    assert_close(
        computed_size(&app, outer).x,
        400.0,
        1.0,
        "fractional outer is half the loose allocation",
    );
}

#[test]
fn grid_track_allocation_enforces_constrained_box_in_a_cell() {
    // C-02 (grid cell): Flutter's grid delegate hands every tile tight
    // constraints at the tile size (`rendering/sliver_grid.dart:513-514`
    // › `childCrossAxisExtent`), so a `maxWidth: 1000` box in a 400px
    // track of an 800px two-column grid enforces to 400.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new().size_px(800.0, 600.0).child(
            Grid::new(2)
                .w_full()
                .child(
                    ConstrainedBox::new(BoxConstraints::new(0.0, 1000.0, 0.0, f32::INFINITY))
                        .child(Container::new().size_px(600.0, 20.0)),
                )
                .child(Container::new().size_px(10.0, 10.0)),
        ),
    );
    let grid = only_child(&app, root);
    let outer = children_of(&app, grid)[0];
    let inner = only_child(&app, outer);
    let child = only_child(&app, inner);

    settle(&mut app, 6);

    assert_close(
        computed_size(&app, child).x,
        400.0,
        1.0,
        "constrained child clamped to the grid track",
    );
    assert_eq!(node(&app, inner).max_width, Val::Px(400.0));
}

#[test]
fn grid_track_allocation_neutralises_limited_box_in_a_cell() {
    // C-02 (grid cell): a grid track is a bounded axis, so
    // `LimitedBox(maxWidth: 100)` (`rendering/proxy_box.dart:398-409`
    // caps only unbounded axes) must not cap a tile in a 400px track.
    let mut app = test_app_with_ui();
    let root = spawn_root(
        &mut app,
        Container::new().size_px(800.0, 600.0).child(
            Grid::new(2)
                .w_full()
                .child(LimitedBox::new(100.0, 100.0).child(Container::new().size_px(300.0, 20.0)))
                .child(Container::new().size_px(10.0, 10.0)),
        ),
    );
    let grid = only_child(&app, root);
    let limited = children_of(&app, grid)[0];

    settle(&mut app, 6);

    assert_eq!(node(&app, limited).max_width, Val::Auto);
    assert_close(
        computed_size(&app, limited).x,
        400.0,
        1.0,
        "limited box fills its grid track uncapped",
    );
}

#[test]
fn viewport_units_price_the_interval_through_a_shrinking_card() {
    // WP-28-1/C-L13: `Val::Vw(50)` / `Val::Vh(25)` ancestors resolve
    // against the logical viewport (`MediaQueryData.size` here, 800x600)
    // to a definite 400x150 interval. Through the auto card the
    // LayoutBuilder receives that maximum instead of the previous
    // UNKNOWN fallback. The test asserts the reconstructed constraints
    // directly because the headless app's camera target has zero size
    // (Bevy's own `Val::Vw` layout would resolve to zero there).
    let mut app = test_app_with_ui();
    app.world_mut().resource_mut::<MediaQueryData>().size = Vec2::new(800.0, 600.0);
    let captured: Arc<Mutex<Option<BoxConstraints>>> = Arc::new(Mutex::new(None));
    let captured_in_builder = Arc::clone(&captured);

    let _root = spawn_root(
        &mut app,
        Container::new()
            .width(Val::Vw(50.0))
            .height(Val::Vh(25.0))
            .child(Container::new().child(LayoutBuilder::new(
                move |constraints, _root, _commands| {
                    *captured_in_builder.lock().expect("capture lock") = Some(*constraints);
                },
            ))),
    );

    settle(&mut app, 4);

    let constraints = captured
        .lock()
        .expect("capture lock")
        .expect("layout builder ran");
    assert_close(
        constraints.max_width,
        400.0,
        0.01,
        "50vw of the 800px logical viewport",
    );
    assert_close(
        constraints.max_height,
        150.0,
        0.01,
        "25vh of the 600px logical viewport",
    );
}

#[test]
fn em_and_rem_units_price_the_interval_through_a_shrinking_card() {
    // WP-28-1/C-L13: `Val::Em(10)` resolves against the ancestor's
    // EmSize component (8 logical px -> 80) and `Val::Rem(5)` against
    // the RemSize resource (12 logical px -> 60), matching Bevy's
    // layout conversion for the same nodes.
    let mut app = test_app_with_ui();
    app.insert_resource(RemSize(12.0));
    let em_captured: Arc<Mutex<Option<BoxConstraints>>> = Arc::new(Mutex::new(None));
    let em_capture = Arc::clone(&em_captured);
    let em_parent = app
        .world_mut()
        .spawn((
            Node {
                width: Val::Em(10.0),
                height: Val::Em(5.0),
                ..Node::default()
            },
            EmSize(8.0),
        ))
        .id();
    let mut commands = app.world_mut().commands();
    let _ = Container::new()
        .child(LayoutBuilder::new(move |constraints, _root, _commands| {
            *em_capture.lock().expect("capture lock") = Some(*constraints);
        }))
        .spawn_into(&mut commands, Some(em_parent));
    drop(commands);
    app.world_mut().flush();

    let rem_captured: Arc<Mutex<Option<BoxConstraints>>> = Arc::new(Mutex::new(None));
    let rem_capture = Arc::clone(&rem_captured);
    let rem_parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Rem(10.0),
            height: Val::Rem(5.0),
            ..Node::default()
        })
        .id();
    let mut commands = app.world_mut().commands();
    let _ = Container::new()
        .child(LayoutBuilder::new(move |constraints, _root, _commands| {
            *rem_capture.lock().expect("capture lock") = Some(*constraints);
        }))
        .spawn_into(&mut commands, Some(rem_parent));
    drop(commands);
    app.world_mut().flush();

    settle(&mut app, 4);

    let em = em_captured
        .lock()
        .expect("capture lock")
        .expect("em layout builder ran");
    assert_close(em.max_width, 80.0, 0.01, "10em at 8px em size");
    assert_close(em.max_height, 40.0, 0.01, "5em at 8px em size");
    let rem = rem_captured
        .lock()
        .expect("capture lock")
        .expect("rem layout builder ran");
    assert_close(rem.max_width, 120.0, 0.01, "10rem at 12px rem size");
    assert_close(rem.max_height, 60.0, 0.01, "5rem at 12px rem size");
}

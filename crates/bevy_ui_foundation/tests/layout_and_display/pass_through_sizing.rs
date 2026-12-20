//! Single-child pass-through sizing tests (WP-2).
//!
//! Flutter references are the `widgets/basic.dart` / `rendering/*` sources
//! noted per test; Bevy percentages resolve against the parent node, so the
//! static spawn fill asserts `Percent(100)` on the child root.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::drop_non_drop,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ui::{Node, Val};
use bevy_ui_foundation::layout::BoxConstraints;
use bevy_ui_foundation::prelude::*;

use super::common::{children_of, node, spawn_root, test_app};

fn only_child(app: &bevy::app::App, parent: Entity) -> Entity {
    let children = children_of(app, parent);
    assert_eq!(children.len(), 1, "expected exactly one child");
    children[0]
}

#[test]
fn sized_box_fills_auto_child_on_concrete_axes_only() {
    let mut app = test_app();

    // Flutter `SizedBox` is `BoxConstraints.tightFor(width, height)`
    // (`widgets/basic.dart` › `SizedBox._additionalConstraints`), so a
    // 200x200 box hands its child tight 200x200: an auto child fills.
    let sized = spawn_root(
        &mut app,
        SizedBox::from_size(200.0, 200.0).child(Container::new()),
    );
    let child = node(&app, only_child(&app, sized));
    assert_eq!(child.width, Val::Percent(100.0));
    assert_eq!(child.height, Val::Percent(100.0));

    // `tightFor` is partial: only the concrete width tightens the child.
    // (The naked child container additionally takes WP-7/C24's
    // childless fill on the unset height axis.)
    let partial = spawn_root(
        &mut app,
        SizedBox::new()
            .width(Val::Px(120.0))
            .child(Container::new()),
    );
    let partial_child = node(&app, only_child(&app, partial));
    assert_eq!(partial_child.width, Val::Percent(100.0));
    assert_eq!(partial_child.height, Val::Percent(100.0));

    // A percentage extent is concrete too (`SizedBox.expand`).
    let expanded = spawn_root(&mut app, SizedBox::expand().child(Container::new()));
    let expanded_child = node(&app, only_child(&app, expanded));
    assert_eq!(expanded_child.width, Val::Percent(100.0));
    assert_eq!(expanded_child.height, Val::Percent(100.0));

    // An unset axis passes through unchanged (WP-7/C24: the naked
    // child container's own childless fill still applies on both).
    let unset = spawn_root(&mut app, SizedBox::new().child(Container::new()));
    let unset_child = node(&app, only_child(&app, unset));
    assert_eq!(unset_child.width, Val::Percent(100.0));
    assert_eq!(unset_child.height, Val::Percent(100.0));

    // An explicit child size keeps its extent field, but the tight-fit
    // stamp (min = max = 100% of the box) makes it lose against the box
    // size at layout time — Flutter's tight child constraints
    // (WP-6/C06); the runtime pass rewrites the stamp in pixels.
    let explicit = spawn_root(
        &mut app,
        SizedBox::from_size(200.0, 200.0).child(Container::new().size_px(10.0, 20.0)),
    );
    let explicit_child = node(&app, only_child(&app, explicit));
    assert_eq!(explicit_child.width, Val::Px(10.0));
    assert_eq!(explicit_child.height, Val::Px(20.0));
    assert_eq!(explicit_child.min_width, Val::Percent(100.0));
    assert_eq!(explicit_child.max_width, Val::Percent(100.0));
    assert_eq!(explicit_child.min_height, Val::Percent(100.0));
    assert_eq!(explicit_child.max_height, Val::Percent(100.0));

    // An absolutely positioned child root keeps its own sizing (the
    // fractional-box spawn pattern only fills relative roots).
    let positioned = spawn_root(
        &mut app,
        SizedBox::from_size(200.0, 200.0).child(Positioned::new().child(Container::new())),
    );
    let positioned_child = node(&app, only_child(&app, positioned));
    assert_eq!(positioned_child.width, Val::Auto);
    assert_eq!(positioned_child.height, Val::Auto);
}

#[test]
fn constrained_box_tight_axes_get_inner_pass_through_node() {
    let mut app = test_app();

    // Flutter `RenderConstrainedBox` lays its child out with the enforced
    // constraints (`rendering/proxy_box.dart` › `performLayout`). Any
    // deviating authored bound now gets an inner pass-through node with
    // the same bounds (WP-6/C05), and each deviating bound is stamped
    // onto the child root.
    let tight = spawn_root(
        &mut app,
        ConstrainedBox::new(BoxConstraints::tight(180.0, 40.0)).child(Container::new()),
    );
    let inner = only_child(&app, tight);
    let inner_node = node(&app, inner);
    assert_eq!(inner_node.min_width, Val::Px(180.0));
    assert_eq!(inner_node.max_width, Val::Px(180.0));
    assert_eq!(inner_node.min_height, Val::Px(40.0));
    assert_eq!(inner_node.max_height, Val::Px(40.0));
    let child = node(&app, only_child(&app, inner));
    assert_eq!(child.width, Val::Percent(100.0));
    assert_eq!(child.height, Val::Percent(100.0));
    assert_eq!(child.min_width, Val::Px(180.0));
    assert_eq!(child.max_width, Val::Px(180.0));
    assert_eq!(child.min_height, Val::Px(40.0));
    assert_eq!(child.max_height, Val::Px(40.0));

    // A mixed box tightens only the tight axis; the loose (default)
    // axis carries the style's default bounds on the inner node and
    // stays unstamped on the child.
    let mixed = spawn_root(
        &mut app,
        ConstrainedBox::new(BoxConstraints::tight_for(Some(64.0), None)).child(Container::new()),
    );
    let mixed_inner = only_child(&app, mixed);
    let mixed_inner_node = node(&app, mixed_inner);
    assert_eq!(mixed_inner_node.min_width, Val::Px(64.0));
    assert_eq!(mixed_inner_node.max_width, Val::Px(64.0));
    assert_eq!(mixed_inner_node.min_height, Val::Px(0.0));
    assert_eq!(mixed_inner_node.max_height, Val::Auto);
    let mixed_child = node(&app, only_child(&app, mixed_inner));
    assert_eq!(mixed_child.width, Val::Percent(100.0));
    // WP-7/C24: the naked child container fills the unset height axis
    // via the childless-container branch.
    assert_eq!(mixed_child.height, Val::Percent(100.0));
    assert_eq!(mixed_child.min_width, Val::Px(64.0));
    assert_eq!(mixed_child.max_width, Val::Px(64.0));
    assert_eq!(mixed_child.min_height, Val::Auto);
    assert_eq!(mixed_child.max_height, Val::Auto);

    // Loose maxima deviate from the default interval too, so the loose
    // box gets an inner node and the maxima stamps land on the child.
    let loose = spawn_root(
        &mut app,
        ConstrainedBox::new(BoxConstraints::loose(120.0, 80.0)).child(Container::new()),
    );
    let loose_inner = only_child(&app, loose);
    let loose_inner_node = node(&app, loose_inner);
    assert_eq!(loose_inner_node.min_width, Val::Px(0.0));
    assert_eq!(loose_inner_node.max_width, Val::Px(120.0));
    assert_eq!(loose_inner_node.min_height, Val::Px(0.0));
    assert_eq!(loose_inner_node.max_height, Val::Px(80.0));
    let loose_child = node(&app, only_child(&app, loose_inner));
    // WP-7/C24: the naked child container fills both axes itself; only
    // the maxima stamps above come from the constrained box.
    assert_eq!(loose_child.width, Val::Percent(100.0));
    assert_eq!(loose_child.height, Val::Percent(100.0));
    assert_eq!(loose_child.min_width, Val::Auto);
    assert_eq!(loose_child.max_width, Val::Px(120.0));
    assert_eq!(loose_child.min_height, Val::Auto);
    assert_eq!(loose_child.max_height, Val::Px(80.0));

    // `expand` (tight at infinity) deviates as well: the inner node
    // carries the `100%` minima and the child is stamped with them.
    let expand = spawn_root(
        &mut app,
        ConstrainedBox::new(BoxConstraints::expand()).child(Container::new()),
    );
    let expand_inner = only_child(&app, expand);
    let expand_inner_node = node(&app, expand_inner);
    assert_eq!(expand_inner_node.min_width, Val::Percent(100.0));
    assert_eq!(expand_inner_node.max_width, Val::Auto);
    assert_eq!(expand_inner_node.min_height, Val::Percent(100.0));
    assert_eq!(expand_inner_node.max_height, Val::Auto);
    let expand_child = node(&app, only_child(&app, expand_inner));
    assert_eq!(expand_child.min_width, Val::Percent(100.0));
    assert_eq!(expand_child.min_height, Val::Percent(100.0));
    assert_eq!(expand_child.max_width, Val::Auto);
    assert_eq!(expand_child.max_height, Val::Auto);
}

#[test]
fn container_fill_follows_alignment_and_decorated_empty_rules() {
    let mut app = test_app();

    // Flutter `Container.build` (`widgets/container.dart`): a childless
    // container wraps `LimitedBox(0)` around `ConstrainedBox.expand`, so in
    // a bounded parent a colored empty container fills it.
    let colored = spawn_root(&mut app, Container::new().color(Color::WHITE));
    let colored_node = node(&app, colored);
    assert_eq!(colored_node.width, Val::Percent(100.0));
    assert_eq!(colored_node.height, Val::Percent(100.0));

    // A radius alone is decoration too.
    let rounded = spawn_root(&mut app, Container::new().rounded(4.0));
    let rounded_node = node(&app, rounded);
    assert_eq!(rounded_node.width, Val::Percent(100.0));
    assert_eq!(rounded_node.height, Val::Percent(100.0));

    // WP-7/C24: the childless branch is decoration-independent — a
    // naked empty container expands exactly like a decorated one
    // (`widgets/container.dart:390-395`); hosts that used it as a
    // zero-sized spacer migrate to `SizedBox::shrink`.
    let naked = spawn_root(&mut app, Container::new());
    let naked_node = node(&app, naked);
    assert_eq!(naked_node.width, Val::Percent(100.0));
    assert_eq!(naked_node.height, Val::Percent(100.0));

    // With an alignment Flutter wraps the child in `Align`, which expands
    // to the bounded parent.
    let aligned = spawn_root(
        &mut app,
        Container::new()
            .alignment(Alignment::Center)
            .child(Container::new().size_px(10.0, 10.0)),
    );
    let aligned_node = node(&app, aligned);
    assert_eq!(aligned_node.width, Val::Percent(100.0));
    assert_eq!(aligned_node.height, Val::Percent(100.0));

    // A decorated container with a child (and no alignment) shrink-wraps
    // the child in Flutter instead of filling the parent.
    let decorated = spawn_root(
        &mut app,
        Container::new()
            .bg(Color::WHITE)
            .child(Container::new().size_px(10.0, 10.0)),
    );
    let decorated_node = node(&app, decorated);
    assert_eq!(decorated_node.width, Val::Auto);
    assert_eq!(decorated_node.height, Val::Auto);

    // An explicit size wins over the alignment fill in either builder order.
    let before = spawn_root(
        &mut app,
        Container::new().w_px(50.0).alignment(Alignment::CenterLeft),
    );
    let before_node = node(&app, before);
    assert_eq!(before_node.width, Val::Px(50.0));
    assert_eq!(before_node.height, Val::Percent(100.0));

    let after = spawn_root(
        &mut app,
        Container::new().alignment(Alignment::CenterLeft).w_px(50.0),
    );
    let after_node = node(&app, after);
    assert_eq!(after_node.width, Val::Px(50.0));
    assert_eq!(after_node.height, Val::Percent(100.0));

    let sized_height = spawn_root(
        &mut app,
        Container::new().alignment(Alignment::Center).h_px(30.0),
    );
    let sized_height_node = node(&app, sized_height);
    assert_eq!(sized_height_node.width, Val::Percent(100.0));
    assert_eq!(sized_height_node.height, Val::Px(30.0));
}

#[test]
fn decorated_container_fill_releases_when_children_attach_after_spawn() {
    // Regression: hosts spawn a decorated container first and attach
    // children afterwards (the gallery header pattern). At spawn the
    // container is still childless, so the empty-decorated branch fills
    // both axes to 100%; once a child appears Flutter shrink-wraps the
    // container instead, and the runtime release must return the filled
    // axes to `auto` -- otherwise a 100%-height header pushes the page
    // scroller below the window and every widget under it off-screen.
    let mut app = test_app();
    let container = spawn_root(&mut app, Container::new().color(Color::WHITE));
    assert_eq!(node(&app, container).width, Val::Percent(100.0));
    assert_eq!(node(&app, container).height, Val::Percent(100.0));

    // A genuinely childless container keeps the expansion across frames.
    app.update();
    assert_eq!(node(&app, container).width, Val::Percent(100.0));
    assert_eq!(node(&app, container).height, Val::Percent(100.0));

    {
        let mut commands = app.world_mut().commands();
        commands.spawn((Node::default(), ChildOf(container)));
        drop(commands);
        app.world_mut().flush();
    }
    app.update();
    let released = node(&app, container);
    assert_eq!(released.width, Val::Auto);
    assert_eq!(released.height, Val::Auto);
}

#[test]
fn aspect_ratio_fills_auto_child_on_both_axes() {
    let mut app = test_app();

    // Flutter `RenderAspectRatio.performLayout` hands the child
    // `BoxConstraints.tight(size)` (`rendering/proxy_box.dart`), so an auto
    // child fills the ratio box on both axes.
    let ratio = spawn_root(&mut app, AspectRatio::new(2.0).child(Container::new()));
    assert_eq!(node(&app, ratio).aspect_ratio, Some(2.0));
    let child = node(&app, only_child(&app, ratio));
    assert_eq!(child.width, Val::Percent(100.0));
    assert_eq!(child.height, Val::Percent(100.0));

    // An explicit child size keeps its extent fields, but the tight
    // stamps (min = max = 100%) make it lose against the ratio size —
    // Flutter hands the child `tight(size)` (WP-6/C07).
    let explicit = spawn_root(
        &mut app,
        AspectRatio::new(2.0).child(Container::new().size_px(10.0, 20.0)),
    );
    let explicit_child = node(&app, only_child(&app, explicit));
    assert_eq!(explicit_child.width, Val::Px(10.0));
    assert_eq!(explicit_child.height, Val::Px(20.0));
    assert_eq!(explicit_child.min_width, Val::Percent(100.0));
    assert_eq!(explicit_child.max_width, Val::Percent(100.0));
    assert_eq!(explicit_child.min_height, Val::Percent(100.0));
    assert_eq!(explicit_child.max_height, Val::Percent(100.0));
}

#[test]
fn expanded_and_flexible_children_follow_their_fit_at_runtime() {
    let mut app = test_app();

    // WP-5 replaced the WP-2 static both-axes spawn fill with the
    // direction-aware runtime system: Flutter `Expanded` is a tight
    // `Flexible` (`widgets/basic.dart` › `Expanded`) and the flex renderer
    // hands tight constraints to tight children
    // (`rendering/flex.dart` › `_constraintsForFlexChild`). These roots
    // have no flex parent, so the runtime fallback fills/caps both axes;
    // the Row/Column main-axis-only cases live in `runtime_flex_stack`.
    let expanded = spawn_root(&mut app, Expanded::new().child(Container::new()));
    let loose = spawn_root(&mut app, Flexible::new(2.0).child(Container::new()));
    let tight = spawn_root(
        &mut app,
        Flexible::with_fit(1.0, FlexFit::Tight).child(Container::new()),
    );
    let changed = spawn_root(
        &mut app,
        Flexible::new(1.0)
            .fit(FlexFit::Tight)
            .child(Container::new()),
    );
    let explicit = spawn_root(
        &mut app,
        Expanded::new().child(Container::new().size_px(10.0, 20.0)),
    );

    // The runtime system runs in Update (no layout plugin needed here).
    app.update();
    app.update();

    let expanded_child = node(&app, only_child(&app, expanded));
    assert_eq!(expanded_child.width, Val::Percent(100.0));
    assert_eq!(expanded_child.height, Val::Percent(100.0));

    // A loose `Flexible` may be at most as large as its allocation
    // (`widgets/basic.dart` › `Flexible.fit`): cap the auto maxima instead
    // of filling the size axes.
    let loose_child = node(&app, only_child(&app, loose));
    // WP-7/C24: the naked child container takes the childless fill on
    // both axes at spawn (the loose cap still lands on `max_*`).
    assert_eq!(loose_child.width, Val::Percent(100.0));
    assert_eq!(loose_child.height, Val::Percent(100.0));
    assert_eq!(loose_child.max_width, Val::Percent(100.0));
    assert_eq!(loose_child.max_height, Val::Percent(100.0));

    // A tight `Flexible` fills like `Expanded`, whether the fit was set at
    // construction or through the `fit` builder.
    let tight_child = node(&app, only_child(&app, tight));
    assert_eq!(tight_child.width, Val::Percent(100.0));
    assert_eq!(tight_child.height, Val::Percent(100.0));

    let changed_child = node(&app, only_child(&app, changed));
    assert_eq!(changed_child.width, Val::Percent(100.0));
    assert_eq!(changed_child.height, Val::Percent(100.0));

    // Explicit child sizes are never overwritten by either fit.
    let explicit_child = node(&app, only_child(&app, explicit));
    assert_eq!(explicit_child.width, Val::Px(10.0));
    assert_eq!(explicit_child.height, Val::Px(20.0));
}

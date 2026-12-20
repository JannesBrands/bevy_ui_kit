//! Sizing and visibility tests, split from `layout_and_display`.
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

use bevy::ecs::hierarchy::ChildOf;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::ui::{
    AlignContent, AlignItems, AlignSelf, Display, FlexDirection, JustifyContent, Node, UiRect, Val,
};
use bevy_a11y::AccessibilityNode;
use bevy_ui_foundation::layout::{
    Axis, BoxConstraints, ConstrainedBox, CrossAxisAlignment, DisplayFeature, DisplayFeatureState,
    DisplayFeatureSubScreenNode, DisplayFeatureType, DisplayRect, FocusExcluded,
    FractionallySizedBox, LimitedBox, MainAxisAlignment, Offstage, OverflowBox, OverflowBoxFit,
    SafeAreaBase, TickerModeNode, Visibility,
};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{MediaQueryData, SafeAreaNode};

use super::common::{assert_close, children_of, node, spawn_root, test_app, test_app_with_ui};

fn laid_out_rect(app: &bevy::app::App, entity: bevy::ecs::entity::Entity) -> bevy::math::Rect {
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    let entity_ref = app.world().entity(entity);
    let computed = entity_ref.get::<ComputedNode>().expect("computed node");
    let inverse = computed.inverse_scale_factor;
    let centre = entity_ref
        .get::<UiGlobalTransform>()
        .expect("global transform")
        .translation
        * inverse;
    bevy::math::Rect::from_center_size(centre, computed.size() * inverse)
}

#[test]
fn safe_area_non_pixel_padding_keeps_inset_layout_through_delta_layer() {
    // ADAPT-30: a Percent author padding survives on the owner node and the
    // 10 dp safe-area inset rides a synthetic child layer, so layout applies
    // both (25 % of 200 = 50 + 10 = 60).
    let mut app = test_app_with_ui();
    app.world_mut()
        .resource_mut::<SafeAreaInsets>()
        .set(0.0, 0.0, 0.0, 10.0);
    let root = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(200.0),
            height: Val::Px(100.0),
            flex_direction: FlexDirection::Column,
            ..Node::default()
        })
        .id();
    let owner = app
        .world_mut()
        .spawn((
            ChildOf(root),
            SafeAreaNode::new(),
            Node {
                width: Val::Px(200.0),
                height: Val::Px(100.0),
                padding: UiRect::new(Val::Percent(25.0), Val::ZERO, Val::ZERO, Val::ZERO),
                ..Node::default()
            },
        ))
        .id();
    let child = app
        .world_mut()
        .spawn((
            ChildOf(owner),
            Node {
                width: Val::Px(20.0),
                height: Val::Px(20.0),
                ..Node::default()
            },
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        app.world()
            .get::<Node>(owner)
            .expect("owner node")
            .padding
            .left,
        Val::Percent(25.0),
        "the authored percent basis stays verbatim on the owner"
    );
    let layer = children_of(&app, owner)[0];
    assert!(
        app.world()
            .get::<bevy_ui_foundation::PaddingDeltaLayer>(layer)
            .is_some(),
        "a synthetic delta layer carries the dp inset"
    );
    assert_eq!(
        app.world()
            .get::<Node>(layer)
            .expect("layer node")
            .padding
            .left,
        Val::Px(10.0)
    );
    let rect = laid_out_rect(&app, child);
    assert_close(rect.min.x, 60.0, 1.5, "percent 50 + inset 10");
}

#[test]
fn display_feature_non_pixel_padding_keeps_sub_screen_offset_layout() {
    // ADAPT-30: a styled Percent padding on DisplayFeatureSubScreen must
    // not drop the 410 dp sub-screen offset. Owner keeps 10 % (80 dp of the
    // 800 dp root), the delta layer carries 410 dp, content starts at 490.
    let mut app = test_app_with_ui();
    let hinge = DisplayFeature::new(
        DisplayRect::new(390.0, 0.0, 410.0, 600.0),
        DisplayFeatureType::Hinge,
        DisplayFeatureState::Unknown,
    );
    app.insert_resource(
        MediaQueryData::new(Vec2::new(800.0, 600.0), 1.0).with_display_features(vec![hinge]),
    );
    let root = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(800.0),
            height: Val::Px(600.0),
            flex_direction: FlexDirection::Column,
            ..Node::default()
        })
        .id();
    let author = UiRect::new(Val::Percent(10.0), Val::ZERO, Val::ZERO, Val::ZERO);
    let wrapper = app
        .world_mut()
        .spawn((
            ChildOf(root),
            DisplayFeatureSubScreenNode::new().with_anchor_point(Vec2::new(600.0, 300.0)),
            Node {
                width: Val::Px(800.0),
                height: Val::Px(600.0),
                padding: author,
                ..Node::default()
            },
        ))
        .id();
    if let Some(mut node) = app
        .world_mut()
        .get_mut::<DisplayFeatureSubScreenNode>(wrapper)
    {
        node.author_padding = author;
    }
    let child = app
        .world_mut()
        .spawn((
            ChildOf(wrapper),
            Node {
                width: Val::Px(20.0),
                height: Val::Px(20.0),
                ..Node::default()
            },
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        app.world()
            .get::<Node>(wrapper)
            .expect("wrapper node")
            .padding
            .left,
        Val::Percent(10.0)
    );
    let layer = children_of(&app, wrapper)[0];
    assert!(
        app.world()
            .get::<bevy_ui_foundation::PaddingDeltaLayer>(layer)
            .is_some(),
        "the wrapper carries the sub-screen offset on its delta layer"
    );
    assert_eq!(
        app.world()
            .get::<Node>(layer)
            .expect("layer node")
            .padding
            .left,
        Val::Px(410.0)
    );
    let rect = laid_out_rect(&app, child);
    assert_close(rect.min.x, 490.0, 1.5, "percent 80 + offset 410");
}

#[test]
fn sized_box_supports_children_and_expand_shrink() {
    let mut app = test_app();

    let expanded = spawn_root(&mut app, SizedBox::expand().child(UiText::new("content")));
    let expanded_node = node(&app, expanded);
    assert_eq!(expanded_node.width, Val::Percent(100.0));
    assert_eq!(expanded_node.height, Val::Percent(100.0));
    let children = children_of(&app, expanded);
    assert_eq!(children.len(), 1);
    assert_eq!(
        app.world()
            .entity(children[0])
            .get::<ChildOf>()
            .unwrap()
            .parent(),
        expanded
    );

    let shrink = spawn_root(&mut app, SizedBox::new().shrink());
    assert_eq!(node(&app, shrink).width, Val::Px(0.0));
    assert_eq!(node(&app, shrink).height, Val::Px(0.0));
    assert!(children_of(&app, shrink).is_empty());

    let square = spawn_root(&mut app, SizedBox::new().square(48.0));
    assert_eq!(node(&app, square).width, Val::Px(48.0));
    assert_eq!(node(&app, square).height, Val::Px(48.0));

    let from_size = spawn_root(&mut app, SizedBox::from_size(-8.0, 24.0));
    assert_eq!(node(&app, from_size).width, Val::Px(0.0));
    assert_eq!(node(&app, from_size).height, Val::Px(24.0));
}

#[test]
fn constrained_limited_and_fractionally_sized_boxes_map_flutter_constraints() {
    let mut app = test_app();

    let tight = spawn_root(
        &mut app,
        ConstrainedBox::new(BoxConstraints::tight(120.0, 80.0)),
    );
    let tight_node = node(&app, tight);
    assert_eq!(tight_node.min_width, Val::Px(120.0));
    assert_eq!(tight_node.max_width, Val::Px(120.0));
    assert_eq!(tight_node.min_height, Val::Px(80.0));
    assert_eq!(tight_node.max_height, Val::Px(80.0));

    let expand = spawn_root(&mut app, ConstrainedBox::new(BoxConstraints::expand()));
    let expand_node = node(&app, expand);
    assert_eq!(expand_node.min_width, Val::Percent(100.0));
    assert_eq!(expand_node.min_height, Val::Percent(100.0));
    assert_eq!(expand_node.max_width, Val::Auto);
    assert_eq!(expand_node.max_height, Val::Auto);

    let loose = spawn_root(
        &mut app,
        ConstrainedBox::new(BoxConstraints::tight_for(Some(64.0), None)),
    );
    let loose_node = node(&app, loose);
    assert_eq!(loose_node.min_width, Val::Px(64.0));
    assert_eq!(loose_node.max_width, Val::Px(64.0));
    assert_eq!(loose_node.min_height, Val::Px(0.0));
    assert_eq!(loose_node.max_height, Val::Auto);

    let limited = spawn_root(&mut app, LimitedBox::new(300.0, 200.0));
    let limited_node = node(&app, limited);
    assert_eq!(limited_node.max_width, Val::Px(300.0));
    assert_eq!(limited_node.max_height, Val::Px(200.0));
    assert_eq!(limited_node.min_width, Val::Auto);

    // Flutter's `RenderFractionallySizedOverflowBox` gives its *child* the
    // tight fractional extent and sizes itself to the child
    // (`size = constraints.constrain(child.size)`), so the outer box now
    // spawns `auto` on fractional axes and shrink-wraps the inner node
    // (WP-6; the pixel sizing against a definite parent is covered by
    // `runtime_sizing`). The alignment positions that child.
    let fraction = spawn_root(
        &mut app,
        FractionallySizedBox::uniform(0.5)
            .alignment(Alignment::BottomRight)
            .child(UiText::new("half")),
    );
    let fraction_node = node(&app, fraction);
    assert_eq!(fraction_node.width, Val::Auto);
    assert_eq!(fraction_node.height, Val::Auto);
    // WP-7/C02: discrete alignments map to physical `End`, not the
    // flex-relative `FlexEnd` a reversed direction could flip.
    assert_eq!(fraction_node.align_items, AlignItems::End);
    assert_eq!(fraction_node.justify_content, JustifyContent::End);
    let inner = children_of(&app, fraction);
    assert_eq!(inner.len(), 1);
    let inner_node = node(&app, inner[0]);
    assert_eq!(inner_node.width, Val::Percent(50.0));
    assert_eq!(inner_node.height, Val::Percent(50.0));
    let child = children_of(&app, inner[0]);
    assert_eq!(child.len(), 1);
    // Flutter gives the child tight constraints: an intrinsically sized child
    // still fills the fractional box.
    assert_eq!(node(&app, child[0]).width, Val::Percent(100.0));
    assert_eq!(node(&app, child[0]).height, Val::Percent(100.0));

    // Only a fractional axis is runtime-sized; the other axis passes the
    // constraint through (Flutter `_getInnerConstraints`). Both outer
    // axes spawn `auto` (the pass-through axis passes through unchanged).
    let clamped = spawn_root(&mut app, FractionallySizedBox::new().width_factor(-2.0));
    assert_eq!(node(&app, clamped).width, Val::Auto);
    assert_eq!(node(&app, clamped).height, Val::Auto);
    let clamped_inner = children_of(&app, clamped);
    assert_eq!(node(&app, clamped_inner[0]).width, Val::Percent(0.0));
    assert_eq!(node(&app, clamped_inner[0]).height, Val::Percent(100.0));

    // WP-7 rebuild: bounds live on the inner node (flex-shrink pinned),
    // the outer node is sized by `fit` and carries the alignment.
    let overflow = spawn_root(
        &mut app,
        OverflowBox::new()
            .min_width(400.0)
            .max_width(f32::INFINITY)
            .alignment(Alignment::TopLeft),
    );
    let overflow_node = node(&app, overflow);
    assert_eq!(overflow_node.min_width, Val::Auto);
    assert_eq!(overflow_node.max_width, Val::Auto);
    // WP-7/C02: physical `Start`, not flex-relative `FlexStart`.
    assert_eq!(overflow_node.align_items, AlignItems::Start);
    assert_eq!(overflow_node.overflow, bevy::ui::Overflow::visible());
    let inner = children_of(&app, overflow);
    assert_eq!(inner.len(), 1);
    let inner_node = node(&app, inner[0]);
    assert_eq!(inner_node.min_width, Val::Px(400.0));
    assert_eq!(inner_node.max_width, Val::Auto);
    assert_eq!(inner_node.flex_shrink, 0.0);
}

#[test]
fn offstage_and_visibility_match_flutter_hiding_modes() {
    let mut app = test_app();

    // Offstage defaults to `offstage: true`: the subtree is removed from
    // layout (inner `Display::None` wrapper) while the root stays a
    // zero-size layout participant, so flex spacing around it still
    // applies — exactly like Flutter's `RenderOffstage`, whose size is the
    // constraints' smallest but which still occupies a flex slot.
    let offstage = spawn_root(&mut app, Offstage::new().child(UiText::new("offstage")));
    assert_eq!(node(&app, offstage).display, Display::Flex);
    let offstage_children = children_of(&app, offstage);
    assert_eq!(offstage_children.len(), 1);
    assert_eq!(
        node(&app, offstage_children[0]).display,
        Display::None,
        "the hidden subtree lives under a Display::None wrapper"
    );
    assert_eq!(children_of(&app, offstage_children[0]).len(), 1);

    let onstage = spawn_root(
        &mut app,
        Offstage::new()
            .offstage(false)
            .child(UiText::new("onstage")),
    );
    assert_eq!(node(&app, onstage).display, Display::Flex);

    // Default Visibility replaces the hidden child with a zero-sized box and
    // does not keep it in the tree.
    let replaced = spawn_root(&mut app, Visibility::new(false).child(UiText::new("gone")));
    assert_eq!(node(&app, replaced).width, Val::Px(0.0));
    assert_eq!(node(&app, replaced).height, Val::Px(0.0));
    assert!(children_of(&app, replaced).is_empty());

    // maintainState keeps the subtree but drops it from layout (Offstage
    // path): root stays a zero-size flex participant, subtree under a
    // `Display::None` wrapper.
    let maintained = spawn_root(
        &mut app,
        Visibility::new(false)
            .maintain_state(true)
            .child(UiText::new("maintained")),
    );
    assert_eq!(node(&app, maintained).display, Display::Flex);
    let maintained_children = children_of(&app, maintained);
    assert_eq!(maintained_children.len(), 1);
    assert_eq!(node(&app, maintained_children[0]).display, Display::None);
    assert_eq!(children_of(&app, maintained_children[0]).len(), 1);

    // maintainSize keeps the layout slot, hides through transparency, and
    // disables picking.
    let sized = spawn_root(
        &mut app,
        Visibility::new(false)
            .maintain_state(true)
            .maintain_animation(true)
            .maintain_size(true)
            .child(UiText::new("sized")),
    );
    assert_eq!(node(&app, sized).display, Display::Flex);
    assert_eq!(app.world().entity(sized).get::<UiOpacity>().unwrap().0, 0.0);
    assert_eq!(
        app.world().entity(sized).get::<Pickable>(),
        Some(&Pickable::IGNORE)
    );
    assert_eq!(children_of(&app, sized).len(), 1);

    // maintainInteractivity keeps pointer picking alive while transparent.
    let interactive = spawn_root(
        &mut app,
        Visibility::new(false)
            .maintain_state(true)
            .maintain_animation(true)
            .maintain_size(true)
            .maintain_interactivity(true)
            .child(UiText::new("interactive")),
    );
    assert!(app.world().entity(interactive).get::<Pickable>().is_none());
    assert_eq!(
        app.world()
            .entity(interactive)
            .get::<UiOpacity>()
            .unwrap()
            .0,
        0.0
    );

    // `Visibility.maintain` retains every aspect.
    let maintain = spawn_root(
        &mut app,
        Visibility::maintain()
            .visible(false)
            .child(UiText::new("maintain")),
    );
    assert_eq!(node(&app, maintain).display, Display::Flex);
    assert_eq!(
        app.world().entity(maintain).get::<UiOpacity>().unwrap().0,
        0.0
    );
    assert_eq!(children_of(&app, maintain).len(), 1);
}

#[test]
fn wrap_uses_start_alignment_and_separate_spacings() {
    let mut app = test_app();

    let wrap = spawn_root(
        &mut app,
        Wrap::new()
            .spacing(8.0)
            .run_spacing(4.0)
            .run_alignment(MainAxisAlignment::SpaceBetween),
    );
    let wrap_node = node(&app, wrap);
    assert_eq!(wrap_node.flex_wrap, bevy::ui::FlexWrap::Wrap);
    assert_eq!(wrap_node.align_items, AlignItems::FlexStart);
    assert_eq!(wrap_node.justify_content, JustifyContent::FlexStart);
    assert_eq!(wrap_node.align_content, AlignContent::SpaceBetween);
    assert_eq!(wrap_node.column_gap, Val::Px(8.0));
    assert_eq!(wrap_node.row_gap, Val::Px(4.0));
}

#[test]
fn safe_area_minimum_wins_over_smaller_platform_insets() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<SafeAreaInsets>()
        .set(10.0, 10.0, 10.0, 10.0);

    let root = spawn_root(
        &mut app,
        SafeArea::new()
            .minimum(SafeAreaInsets::all(20.0))
            .child(UiText::new("safe")),
    );
    app.update();
    let safe_node = node(&app, root);
    assert_eq!(safe_node.padding.top, Val::Px(20.0));
    assert_eq!(safe_node.padding.right, Val::Px(20.0));
    assert_eq!(safe_node.padding.bottom, Val::Px(20.0));
    assert_eq!(safe_node.padding.left, Val::Px(20.0));

    let larger = spawn_root(
        &mut app,
        SafeArea::new()
            .left(false)
            .minimum(SafeAreaInsets::all(4.0)),
    );
    app.update();
    let larger_node = node(&app, larger);
    assert_eq!(larger_node.padding.top, Val::Px(10.0));
    // Flutter `SafeArea` applies `max(enabled ? padding : 0, minimum)`
    // per edge (`safe_area.dart:117-122`), so the disabled left edge
    // still receives its 4 dp minimum.
    assert_eq!(larger_node.padding.left, Val::Px(4.0));
}

#[test]
fn safe_area_builder_adds_insets_to_style_padding() {
    // The builder captures its style padding as the `SafeAreaBase`
    // author basis at spawn, so the synced padding is author + inset
    // (7 + 10) on every edge — Flutter composes the `SafeArea` wrapper
    // padding around the child's own padding (`safe_area.dart:121-127`)
    // instead of replacing it.
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<SafeAreaInsets>()
        .set(10.0, 10.0, 10.0, 10.0);

    let root = spawn_root(&mut app, SafeArea::new().padding(7.0));
    app.update();

    let safe_node = node(&app, root);
    assert_eq!(safe_node.padding.top, Val::Px(17.0));
    assert_eq!(safe_node.padding.right, Val::Px(17.0));
    assert_eq!(safe_node.padding.bottom, Val::Px(17.0));
    assert_eq!(safe_node.padding.left, Val::Px(17.0));
    let base = app
        .world()
        .entity(root)
        .get::<SafeAreaBase>()
        .expect("builder captures the style padding as author basis");
    assert_eq!(base.padding, UiRect::all(Val::Px(7.0)));

    // Clearing the insets returns to the pure author padding.
    app.world_mut()
        .resource_mut::<SafeAreaInsets>()
        .set(0.0, 0.0, 0.0, 0.0);
    app.update();
    assert_eq!(node(&app, root).padding, UiRect::all(Val::Px(7.0)));
}

#[test]
fn wrap_direction_swaps_main_and_run_spacing() {
    let mut app = test_app();

    let horizontal = spawn_root(&mut app, Wrap::new().spacing(8.0).run_spacing(4.0));
    let horizontal_node = node(&app, horizontal);
    assert_eq!(horizontal_node.flex_direction, FlexDirection::Row);
    assert_eq!(horizontal_node.flex_wrap, bevy::ui::FlexWrap::Wrap);
    assert_eq!(horizontal_node.column_gap, Val::Px(8.0));
    assert_eq!(horizontal_node.row_gap, Val::Px(4.0));

    // Direction may be set after the spacings; the gaps follow the final axis.
    let vertical = spawn_root(
        &mut app,
        Wrap::new()
            .spacing(8.0)
            .run_spacing(4.0)
            .direction(Axis::Vertical),
    );
    let vertical_node = node(&app, vertical);
    assert_eq!(vertical_node.flex_direction, FlexDirection::Column);
    assert_eq!(vertical_node.row_gap, Val::Px(8.0));
    assert_eq!(vertical_node.column_gap, Val::Px(4.0));

    let aligned = spawn_root(
        &mut app,
        Wrap::new()
            .direction(Axis::Vertical)
            .alignment(MainAxisAlignment::Center)
            .run_alignment(MainAxisAlignment::SpaceBetween)
            .cross_alignment(CrossAxisAlignment::End),
    );
    let aligned_node = node(&app, aligned);
    assert_eq!(aligned_node.justify_content, JustifyContent::Center);
    assert_eq!(aligned_node.align_content, AlignContent::SpaceBetween);
    assert_eq!(aligned_node.align_items, AlignItems::FlexEnd);
}

#[test]
fn overflow_box_fit_selects_max_or_child_sizing() {
    let mut app = test_app();

    // WP-7 rebuild: `Max` fills the parent box on auto axes, the
    // former grow+stretch expression of the same intent is gone.
    let max = spawn_root(&mut app, OverflowBox::new());
    assert_eq!(node(&app, max).width, Val::Percent(100.0));
    assert_eq!(node(&app, max).height, Val::Percent(100.0));
    assert_eq!(node(&app, max).flex_grow, 0.0);
    assert_eq!(node(&app, max).align_self, AlignSelf::Auto);

    let child_sized = spawn_root(
        &mut app,
        OverflowBox::new().fit(OverflowBoxFit::DeferToChild),
    );
    assert_eq!(node(&app, child_sized).width, Val::Auto);
    assert_eq!(node(&app, child_sized).height, Val::Auto);
    assert_eq!(node(&app, child_sized).flex_grow, 0.0);
    assert_eq!(node(&app, child_sized).align_self, AlignSelf::Auto);
}

#[test]
fn visibility_replacement_and_semantics_follow_flutter_flags() {
    let mut app = test_app();

    let replaced = spawn_root(
        &mut app,
        Visibility::new(false)
            .replacement(Container::new().size_px(30.0, 10.0))
            .child(UiText::new("hidden")),
    );
    // Flutter swaps the whole widget for `replacement`; no visibility wrapper
    // and no hidden child remain.
    assert_eq!(node(&app, replaced).width, Val::Px(30.0));
    assert_eq!(node(&app, replaced).height, Val::Px(10.0));
    assert!(children_of(&app, replaced).is_empty());

    // The default replacement is a zero-sized box without semantics.
    let hidden = spawn_root(
        &mut app,
        Visibility::new(false).child(UiText::new("hidden")),
    );
    assert!(children_of(&app, hidden).is_empty());
    assert!(
        app.world()
            .entity(hidden)
            .get::<AccessibilityNode>()
            .is_none()
    );

    // maintainSemantics keeps the hidden-but-laid-out subtree in the a11y tree.
    let semantics = spawn_root(
        &mut app,
        Visibility::new(false)
            .maintain_state(true)
            .maintain_animation(true)
            .maintain_size(true)
            .maintain_semantics(true)
            .child(UiText::new("semantics")),
    );
    assert_eq!(children_of(&app, semantics).len(), 1);
    assert!(
        app.world()
            .entity(semantics)
            .get::<AccessibilityNode>()
            .is_none()
    );

    // Without it, the hidden subtree is marked hidden for AccessKit.
    let no_semantics = spawn_root(
        &mut app,
        Visibility::new(false)
            .maintain_state(true)
            .maintain_animation(true)
            .maintain_size(true)
            .child(UiText::new("no semantics")),
    );
    assert!(
        app.world()
            .entity(no_semantics)
            .get::<AccessibilityNode>()
            .is_some_and(|node| node.is_hidden())
    );
}

#[test]
fn visibility_hidden_subtree_stamps_focus_and_ticker_markers() {
    // WP-21-3/C-06: hidden without focusability -> `FocusExcluded` on
    // the root; state-only path without animation -> `TickerModeNode`.
    let mut app = test_app();

    let hidden = spawn_root(
        &mut app,
        Visibility::new(false)
            .maintain_state(true)
            .child(UiText::new("hidden")),
    );
    assert!(
        app.world().entity(hidden).contains::<FocusExcluded>(),
        "Flutter excludes hidden subtrees from focus by default"
    );
    assert_eq!(
        app.world().entity(hidden).get::<TickerModeNode>(),
        Some(&TickerModeNode { enabled: false }),
        "the state-only path carries TickerMode(enabled: visible)"
    );

    // Visible state-only wrapper: ticker enabled, no focus exclusion.
    let shown = spawn_root(
        &mut app,
        Visibility::new(true)
            .maintain_state(true)
            .child(UiText::new("shown")),
    );
    assert_eq!(
        app.world().entity(shown).get::<TickerModeNode>(),
        Some(&TickerModeNode { enabled: true })
    );
    assert!(!app.world().entity(shown).contains::<FocusExcluded>());

    // maintainAnimation removes the ticker wrap; maintainFocusability
    // removes the focus exclusion.
    let animated = spawn_root(
        &mut app,
        Visibility::new(false)
            .maintain_state(true)
            .maintain_animation(true)
            .maintain_focusability(true)
            .child(UiText::new("animated")),
    );
    assert!(
        app.world()
            .entity(animated)
            .get::<TickerModeNode>()
            .is_none()
    );
    assert!(!app.world().entity(animated).contains::<FocusExcluded>());

    // maintainSize without interactivity hides the whole subtree from
    // picking through Bevy visibility (descendants included), while
    // maintainInteractivity keeps it pickable (transparent only).
    let sized = spawn_root(
        &mut app,
        Visibility::new(false)
            .maintain_state(true)
            .maintain_animation(true)
            .maintain_size(true)
            .child(UiText::new("sized")),
    );
    assert_eq!(
        app.world()
            .entity(sized)
            .get::<bevy::camera::visibility::Visibility>(),
        Some(&bevy::camera::visibility::Visibility::Hidden)
    );
    assert!(app.world().entity(sized).get::<TickerModeNode>().is_none());

    let interactive = spawn_root(
        &mut app,
        Visibility::new(false)
            .maintain_state(true)
            .maintain_animation(true)
            .maintain_size(true)
            .maintain_interactivity(true)
            .child(UiText::new("interactive")),
    );
    assert_ne!(
        app.world()
            .entity(interactive)
            .get::<bevy::camera::visibility::Visibility>(),
        Some(&bevy::camera::visibility::Visibility::Hidden),
        "maintainInteractivity keeps the hidden subtree pickable"
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "Cannot maintain size if animations are not maintained")]
fn visibility_maintain_size_without_animation_asserts_in_debug() {
    let mut app = test_app();
    let _ = spawn_root(
        &mut app,
        Visibility::new(false)
            .maintain_size(true)
            .child(UiText::new("bad")),
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "Cannot maintain semantics if size is not maintained")]
fn visibility_maintain_semantics_without_size_asserts_in_debug() {
    let mut app = test_app();
    let _ = spawn_root(
        &mut app,
        Visibility::new(false)
            .maintain_state(true)
            .maintain_semantics(true)
            .child(UiText::new("bad")),
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "Cannot maintain focusability if the state is not also maintained")]
fn visibility_maintain_focusability_without_state_asserts_in_debug() {
    let mut app = test_app();
    let _ = spawn_root(
        &mut app,
        Visibility::new(false)
            .maintain_focusability(true)
            .child(UiText::new("bad")),
    );
}

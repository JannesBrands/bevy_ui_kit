//! md-nav WP-4 acceptance tests: destination validation asserts, Rail
//! trailing/group/scrollable structure, layout-dependent disabled
//! colours, and the label-token icon shift. Flutter refs inline.

use super::common::{activate, children_of, spawn_ui, test_app, tick};
use super::{destinations, navigation_items, subtree};

use std::time::Duration;

use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::text::TextColor;
use bevy::ui::{JustifyContent, UiTransform, Val};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationDestination, Md3NavigationIcon, Md3NavigationLabelBehavior,
    Md3NavigationRail, Md3NavigationRailGroup, Md3NavigationState,
};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::layout::Md3ScrollViewport;
use bevy_ui_material::foundations::theme::Md3Theme;
use bevy_ui_material::foundations::typography::TypeScaleToken;

fn node(app: &bevy::app::App, entity: Entity) -> Node {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .clone()
}

fn custom(count: usize) -> Vec<Md3NavigationDestination> {
    (0..count)
        .map(|i| {
            Md3NavigationDestination::new(
                u32::try_from(i).expect("fits"),
                format!("D{i}"),
                Md3IconId::Home,
            )
        })
        .collect()
}

#[test]
#[should_panic(expected = "supports")]
fn wp4_bar_rejects_zero_destinations_in_debug() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(0)).spawn(parent, theme)
    });
}

#[test]
#[should_panic(expected = "supports")]
fn wp4_bar_rejects_one_destination_in_debug() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(1)).spawn(parent, theme)
    });
}

#[test]
#[should_panic(expected = "supports")]
fn wp4_bar_rejects_hundred_destinations_in_debug() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(100)).spawn(parent, theme)
    });
}

#[test]
#[should_panic(expected = "min_extended_width")]
fn wp4_rail_rejects_inverted_widths_in_debug() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .min_width(200.0)
            .min_extended_width(100.0)
            .spawn(parent, theme)
    });
}

#[test]
#[should_panic(expected = "selected_index")]
fn wp4_rail_rejects_out_of_range_selected_index_in_debug() {
    let mut app = test_app();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .selected_index(5)
            .spawn(parent, theme)
    });
}

#[test]
fn wp4_trailing_default_stays_in_group_and_bottom_flag_pins_it() {
    // WP-4 (N-13): Flutter `trailingAtBottom` defaults to false
    // (`navigation_rail.dart:113`).
    let mut app = test_app();
    let trailing = app.world_mut().spawn(Node::default()).id();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .trailing(trailing)
            .spawn(parent, theme)
    });
    app.update();
    assert_ne!(
        node(&app, trailing).margin.top,
        Val::Auto,
        "default trailing carries no auto top margin"
    );
    // WP-26-6/NAV-01: the trailing widget stays in the destination
    // group — last child of the inner group inside the alignment
    // wrapper (Flutter `mainGroup`, `navigation_rail.dart:539`).
    let wrapper = group_wrapper(&app, rail);
    let inner = children_of(&app, wrapper)[1];
    assert_eq!(
        children_of(&app, inner).last(),
        Some(&trailing),
        "default trailing sits right after the destinations in the group"
    );

    let mut app = test_app();
    let trailing = app.world_mut().spawn(Node::default()).id();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .trailing(trailing)
            .trailing_at_bottom(true)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(node(&app, trailing).margin.top, Val::Auto);
    assert_eq!(children_of(&app, rail).last(), Some(&trailing));
}

#[test]
fn wp4_leading_at_top_false_places_fab_after_group() {
    let mut app = test_app();
    let fab = app.world_mut().spawn(Node::default()).id();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .fab(fab)
            .leading_at_top(false)
            .spawn(parent, theme)
    });
    app.update();
    // WP-26-6/NAV-01: with `leadingAtTop: false` the leading widget
    // is the first child of the aligned main group (Flutter
    // `navigation_rail.dart:504-507`), inside the wrapper.
    let wrapper = group_wrapper(&app, rail);
    let inner = children_of(&app, wrapper)[1];
    assert_eq!(
        children_of(&app, inner).first(),
        Some(&fab),
        "leading first in the group when leadingAtTop is false"
    );

    let mut app = test_app();
    let fab = app.world_mut().spawn(Node::default()).id();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .fab(fab)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        children_of(&app, rail).first(),
        Some(&fab),
        "leading first at the default leadingAtTop=true"
    );
}

/// Finds the `Md3NavigationRailGroup` wrapper of a non-scrollable
/// rail (WP-26-6/NAV-01).
fn group_wrapper(app: &bevy::app::App, rail: Entity) -> Entity {
    subtree(app, rail)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3NavigationRailGroup>()
                .is_some()
        })
        .expect("rail group wrapper")
}

/// The `(top, bottom)` spacer `flex_grow` pair of a rail wrapper.
fn group_spacers(app: &bevy::app::App, rail: Entity) -> (f32, f32) {
    let wrapper = group_wrapper(app, rail);
    let kids = children_of(app, wrapper);
    assert_eq!(kids.len(), 3, "spacer, inner group, spacer");
    (node(app, kids[0]).flex_grow, node(app, kids[2]).flex_grow)
}

#[test]
fn wp4_group_alignment_maps_to_column_justification() {
    // WP-26-6/NAV-01 supersedes the bucket mapping: the root never
    // distributes (`FlexStart` always) and the continuous value
    // rides on the spacer pair `(a + 1) : (1 - a)` (Flutter
    // `Alignment(0, groupAlignment)`, `navigation_rail.dart:566`).
    let mut app = test_app();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .group_alignment(0.0)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(node(&app, rail).justify_content, JustifyContent::FlexStart);
    assert_eq!(group_spacers(&app, rail), (1.0, 1.0));

    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .group_alignment(1.0)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(node(&app, rail).justify_content, JustifyContent::FlexStart);
    assert_eq!(group_spacers(&app, rail), (2.0, 0.0));

    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3)).spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        node(&app, rail).justify_content,
        JustifyContent::FlexStart,
        "default groupAlignment -1 start-aligns"
    );
    assert_eq!(group_spacers(&app, rail), (0.0, 2.0));
}

#[test]
fn wp4_scrollable_rail_wraps_group_and_stays_selectable() {
    let mut app = test_app();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(custom(10))
            .scrollable(true)
            .spawn(parent, theme)
    });
    app.update();
    app.update();
    let viewport = subtree(&app, rail)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3ScrollViewport>()
                .is_some()
        })
        .expect("scroll wrapper viewport");
    assert!(viewport != rail, "viewport is the wrapper, not the root");

    let items = navigation_items(&mut app);
    assert_eq!(items.len(), 10);
    // Activation repaints through descendant search (items nest below
    // the wrapper).
    activate(&mut app, items[7].0);
    app.update();
    let state = app
        .world()
        .entity(rail)
        .get::<Md3NavigationState>()
        .expect("rail state");
    assert_eq!(state.selected_index, 7);
}

fn disabled_icon_color(app: &bevy::app::App, item: Entity) -> bevy::color::Color {
    let icon = subtree(app, item)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3NavigationIcon>()
                .is_some()
        })
        .expect("icon");
    app.world()
        .entity(icon)
        .get::<TextColor>()
        .expect("icon colour")
        .0
}

#[test]
fn wp4_disabled_rail_uses_on_surface_bar_uses_on_surface_variant() {
    // WP-4 (N-38): rail disabled role is `onSurface` at 38 %
    // (`navigation_rail.dart:716-726`); the bar keeps `onSurfaceVariant`.
    let scheme_probe = test_app();
    let scheme = scheme_probe.world().resource::<Md3Theme>().color_scheme();

    let mut app = test_app();
    let mut dests = custom(3);
    dests[1] = dests[1].clone().disabled(true);
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(dests).spawn(parent, theme)
    });
    app.update();
    let _ = rail;
    // WP-26-6/NAV-01: items nest below the group wrapper; resolve
    // them through the item marker instead of direct children.
    let items = navigation_items(&mut app);
    assert_eq!(
        disabled_icon_color(&app, items[1].0),
        scheme.color(SemanticToken::OnSurface).with_alpha(0.38)
    );

    let mut app = test_app();
    let mut dests = custom(3);
    dests[1] = dests[1].clone().disabled(true);
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(dests).spawn(parent, theme)
    });
    app.update();
    let items = children_of(&app, bar);
    assert_eq!(
        disabled_icon_color(&app, items[1]),
        scheme
            .color(SemanticToken::OnSurfaceVariant)
            .with_alpha(0.38)
    );
}

/// Returns `(selected, unselected)` pill shifts of a bar with
/// `label_style`: after selecting destination 2, item 2 is fully shown and
/// item 0 is fully hidden.
fn icon_shift_y(label_style: TypeScaleToken) -> (f32, f32) {
    let mut app = super::common::test_app_with_keyboard();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .label_behavior(Md3NavigationLabelBehavior::OnlyShowSelected)
            .label_style(label_style)
            .spawn(parent, theme)
    });
    app.update();
    let items = children_of(&app, bar);
    activate(&mut app, items[2]);
    for _ in 0..6 {
        tick(&mut app, Duration::from_millis(100));
    }
    let shift_y = |item: Entity| {
        let pill = super::indicator_of(&app, item).expect("indicator pill");
        match app
            .world()
            .entity(pill)
            .get::<UiTransform>()
            .map(|transform| transform.translation.y)
        {
            Some(Val::Px(y)) => y,
            other => panic!("expected px shift, got {other:?}"),
        }
    };
    (shift_y(items[2]), shift_y(items[0]))
}

#[test]
fn wp4_icon_shift_follows_the_navigation_layout_delegate() {
    // Flutter's `_NavigationDestinationLayoutDelegate`
    // (`navigation_bar.dart:1124-1160`) centres the icon alone at
    // animation 0 and the icon+label group at 1. The flex group already
    // reserves the label, so the hiding pill moves down by half the label
    // extent: (line height + 4 dp label gap) / 2. LabelMedium is 16 dp,
    // LabelLarge 20 dp, so 10 dp vs 12 dp.
    for label_style in [TypeScaleToken::LabelMedium, TypeScaleToken::LabelLarge] {
        let (selected, unselected) = icon_shift_y(label_style);
        assert_eq!(selected, 0.0, "{label_style:?}: shown group needs no shift");
        let expected = f32::midpoint(label_style.style().line_height_sp, 4.0);
        assert!(
            (unselected - expected).abs() < 0.01,
            "{label_style:?}: hidden pill shifts down by half the label extent, got {unselected}, want {expected}"
        );
    }
    let (_, medium) = icon_shift_y(TypeScaleToken::LabelMedium);
    let (_, large) = icon_shift_y(TypeScaleToken::LabelLarge);
    assert!(
        large > medium,
        "larger line height shifts further down: {large} vs {medium}"
    );
}

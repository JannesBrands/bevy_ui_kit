//! Parity regression tests for the navigation bar/rail widget-parity cases
//! (Flutter `navigation_bar.dart` / `navigation_rail.dart`):
//!
//! * the bar pill keeps Flutter's 0.4→1.0 emphasized scale over the 500 ms
//!   controller (`NavigationIndicator`, `navigation_bar.dart:845-858`);
//! * an uninvolved bar destination never drifts while a sibling pill
//!   animates (Flutter `Expanded` slots are tight equal shares, so the
//!   animated pill width cannot feed back into layout);
//! * a collapsed rail destination pitches 44 dp (6 + 32 + 6 in
//!   `_RailDestination`, `navigation_rail.dart:740-768`) on the full 80 dp
//!   `minWidth`, below Flutter's 8 dp top spacer;
//! * a destination `selected_icon` paints the filled Material Symbols
//!   design (`FILL 1`), like `IconButton.selectedIcon`.

use super::common::shared::icon_fill_variations;
use super::common::{activate, children_of, spawn_ui, test_app_with_keyboard, tick};
use super::{destinations, indicator_of, navigation_items, subtree};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::text::TextFont;
use bevy::ui::Val;
use std::time::Duration;

use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationDestination, Md3NavigationIcon, Md3NavigationRail,
    Md3NavigationRailGroup,
};
use bevy_ui_material::core::assets::Md3IconId;

fn px(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        other => panic!("expected a pixel value, got {other:?}"),
    }
}

fn node_of(app: &App, entity: Entity) -> Node {
    app.world().get::<Node>(entity).expect("node").clone()
}

fn icon_of(app: &App, item: Entity) -> Entity {
    subtree(app, item)
        .into_iter()
        .find(|entity| app.world().get::<Md3NavigationIcon>(*entity).is_some())
        .expect("destination icon")
}

fn tick_ms(app: &mut App, ms: u64) {
    // The parity driver advances virtual time in 10 ms frames.
    let mut left = ms;
    while left > 0 {
        let step = left.min(10);
        tick(app, Duration::from_millis(step));
        left -= step;
    }
}

#[test]
fn bar_pill_width_matches_flutter_scale_at_100_and_250_ms() {
    // Flutter `NavigationIndicator` (`navigation_bar.dart:845-858`): the
    // scale jumps to 40 % and then tweens to 100 % along
    // `easeInOutCubicEmphasized` over the 500 ms `animationDuration`
    // (`navigation_bar.dart:308`). At 100 ms the raw controller value is
    // 0.2, `easeInOutCubicEmphasized(0.2) ~= 0.636`, so the 64 dp pill
    // paints ~= 50 dp wide; at 250 ms (value 0.5, eased ~= 0.951) it
    // paints ~= 62 dp. A full-width pill at either point is the parity
    // failure this pins.
    let mut app = test_app_with_keyboard();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(vec![
            Md3NavigationDestination::new(0, "Home", Md3IconId::Home)
                .selected_icon(Md3IconId::Home),
            Md3NavigationDestination::new(1, "Search", Md3IconId::Search),
            Md3NavigationDestination::new(2, "Favorites", Md3IconId::Favorite)
                .selected_icon(Md3IconId::Favorite),
        ])
        .selected_index(0)
        .spawn(parent, theme)
    });
    app.update();
    let items = navigation_items(&mut app);
    let favorites_pill = indicator_of(&app, items[2].0).expect("favorites pill");

    activate(&mut app, items[2].0);
    tick_ms(&mut app, 100);
    let at_100 = px(node_of(&app, favorites_pill).width);
    assert!(
        (at_100 - 50.0).abs() < 2.0,
        "pill at 100 ms: expected ~50 dp (scale 0.78 of 64), got {at_100}"
    );

    tick_ms(&mut app, 150);
    let at_250 = px(node_of(&app, favorites_pill).width);
    assert!(
        (at_250 - 62.0).abs() < 2.0,
        "pill at 250 ms: expected ~62 dp (scale 0.97 of 64), got {at_250}"
    );
    let _ = bar;
}

#[test]
fn bar_items_keep_equal_shares_while_a_sibling_pill_animates() {
    // Flutter lays bar destinations out as `Expanded` children
    // (`navigation_bar.dart:301-329`): tight equal thirds whose widths do
    // not depend on the animated pill (a paint-time `Transform` scale in
    // Flutter, `navigation_bar.dart:851-856`). The kit must therefore not
    // let the pill's layout width feed the flex basis of a growing item:
    // a zero flex basis (plus a zero minimum width) makes every share
    // exactly one third regardless of the in-flight pill widths, so the
    // uninvolved middle destination stays put.
    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .selected_index(0)
            .spawn(parent, theme)
    });
    app.update();

    let items = navigation_items(&mut app);
    assert_eq!(items.len(), 3);
    for (entity, index) in &items {
        let node = node_of(&app, *entity);
        assert_eq!(
            node.flex_basis,
            Val::Percent(0.0),
            "bar item {index} must grow from a zero basis (Flutter Expanded)"
        );
        assert_eq!(
            px(node.min_width),
            0.0,
            "bar item {index} minimum width must not follow content width"
        );
    }
}

#[test]
fn collapsed_rail_destination_geometry_matches_flutter() {
    // Flutter `_RailDestination` with `labelType: none`
    // (`navigation_rail.dart:740-768`): a 6 dp spacer, the 32 dp-high
    // indicator centred in a `minWidth` (80 dp, `:1240`) wide slot, and a
    // 6 dp spacer — a 44 dp pitch with the icon centred 40 dp from the
    // rail's left edge. The rail column starts below an 8 dp spacer
    // (`_verticalSpacer`, `:1179`, applied at `:561`), and destinations
    // stack without extra group spacing (all spacing lives inside the
    // destination).
    let mut app = test_app_with_keyboard();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .selected_index(0)
            .spawn(parent, theme)
    });
    app.update();

    let root = node_of(&app, rail);
    assert_eq!(
        px(root.padding.top),
        8.0,
        "rail top spacer (`_verticalSpacer`)"
    );
    assert_eq!(px(root.padding.left), 0.0, "rail inline padding");
    assert_eq!(root.width, Val::Px(80.0), "collapsed rail width");

    let group = subtree(&app, rail)
        .into_iter()
        .find(|entity| app.world().get::<Md3NavigationRailGroup>(*entity).is_some())
        .expect("rail group wrapper");
    assert_eq!(
        node_of(&app, group).row_gap,
        Val::ZERO,
        "destinations stack gap-free; spacing lives inside each destination"
    );

    let items = navigation_items(&mut app);
    assert_eq!(items.len(), 3);
    for (entity, index) in &items {
        let node = node_of(&app, *entity);
        assert_eq!(
            node.width,
            Val::Px(80.0),
            "collapsed destination {index} spans the full minWidth"
        );
        assert_eq!(
            px(node.min_height),
            44.0,
            "collapsed destination {index} pitch is 6 + 32 + 6 dp"
        );
    }
}

#[test]
fn destination_selected_icon_paints_the_filled_design() {
    // Flutter swaps `selectedIcon` (the filled Material Icons codepoint,
    // e.g. `Icons.home`) for `icon` (`Icons.home_outlined`) while the
    // destination is selected (`navigation_bar.dart:450-478`). Material
    // Symbols carries both designs in one codepoint, so the filled
    // design is the `FILL 1` variation — the same rule `IconButton`
    // applies to its `selectedIcon` (`shows_filled_selected_icon`).
    // Selection alone (no `selected_icon`) must not fill the glyph.
    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(vec![
            Md3NavigationDestination::new(0, "Home", Md3IconId::Home)
                .selected_icon(Md3IconId::Home),
            Md3NavigationDestination::new(1, "Search", Md3IconId::Search),
            Md3NavigationDestination::new(2, "Favorites", Md3IconId::Favorite)
                .selected_icon(Md3IconId::Favorite),
        ])
        .selected_index(0)
        .spawn(parent, theme)
    });
    app.update();

    let items = navigation_items(&mut app);
    let fill = |app: &App, item: Entity| {
        app.world()
            .get::<TextFont>(icon_of(app, item))
            .expect("icon font")
            .font_variations
            .clone()
    };
    assert_eq!(
        fill(&app, items[0].0),
        icon_fill_variations(true),
        "selected destination with a selected_icon paints filled"
    );
    assert_eq!(
        fill(&app, items[2].0),
        icon_fill_variations(false),
        "unselected destination paints the outline design"
    );

    activate(&mut app, items[2].0);
    assert_eq!(
        fill(&app, items[2].0),
        icon_fill_variations(true),
        "activation swaps to the filled selected design"
    );
    assert_eq!(
        fill(&app, items[0].0),
        icon_fill_variations(false),
        "deselection restores the outline design"
    );
    assert_eq!(
        fill(&app, items[1].0),
        icon_fill_variations(false),
        "a destination without selected_icon never fills on selection"
    );
    let _ = children_of(&app, items[0].0);
}

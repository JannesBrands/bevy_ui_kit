//! Deterministic runtime interaction tests for the Material Design 3
//! *navigation* widgets: [`Md3NavigationBar`], [`Md3NavigationRail`],
//! [`Md3NavigationDrawer`], [`Md3Tabs`], [`Md3AppBar`], and [`Md3Toolbar`],
//! plus the shared keyboard traversal system (`handle_md3_keyboard_traversal_system`).
//!
//! The suite runs on `MinimalPlugins` plus [`Md3Plugin`] without a renderer,
//! window, or asset server. Interactions follow the production ECS paths:
//!
//! * selection goes through the per-item `Activate` observer in the
//!   navigation destinations (bar/rail/drawer and tabs),
//! * tabs additionally adopt the native `TabPlugin` contract by reacting to
//!   `ValueChange<Option<Entity>>`,
//! * keyboard focus is moved by `handle_md3_keyboard_traversal_system` from
//!   `ButtonInput<KeyCode>`.
//!
//! Time never comes from the wall clock: the app installs
//! `TimeUpdateStrategy::ManualDuration(Duration::ZERO)` and [`tick`] advances
//! exactly one explicit step per frame, so every "animation" assertion is a
//! frame-step assertion and repeats in any test order.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::assert_is_empty,
    clippy::cast_possible_truncation,
    clippy::expect_used,
    clippy::manual_assert_eq,
    clippy::panic,
    clippy::suboptimal_flops,
    clippy::too_many_lines,
    clippy::unnecessary_map_or
)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::shared::{focus, selected_indicator_count};
use common::{
    children_of, destinations, indicator_left_px, indicator_of, navigation_items,
    observe_dismissed, observe_selection, scrims, tab_items, tick,
};

use bevy::app::App;
use std::time::Duration;

use bevy::ecs::entity::Entity;

use bevy::prelude::Text;

use bevy::ui_widgets::ValueChange;

use bevy_ui_material::components::navigation::{Md3NavigationIcon, Md3NavigationItem};

/// Advances the tab indicator animation past its 300 ms
/// (`kTabScrollDuration`) in sub-clamp steps.
fn finish_tab_indicator(app: &mut App) {
    // Generous settle budget: depending on frame scheduling a tick can
    // be consumed before the retarget lands, so a fixed 3-tick budget
    // sat exactly on the fade duration and flaked under load.
    // Ticking a settled indicator is a no-op.
    for _ in 0..10 {
        tick(app, Duration::from_millis(100));
    }
}

/// Advances past the drawer settle (critically damped spring with
/// stiffness 500: the snap conditions need roughly 450 ms, plus the
/// selection controller's 500 ms after its first-tick skip).
fn finish_drawer_settle(app: &mut App) {
    for _ in 0..8 {
        tick(app, Duration::from_millis(100));
    }
}

/// Collects the navigation items owned by `owner`, including items
/// nested below a scroll wrapper (md-nav WP-3: drawer destinations
/// always live in the scroll viewport wrapper, like scrollable-rail
/// destinations already did).
fn items_of(app: &App, owner: Entity) -> Vec<(Entity, usize)> {
    let mut items: Vec<(Entity, usize)> = subtree(app, owner)
        .into_iter()
        .filter_map(|entity| {
            app.world()
                .entity(entity)
                .get::<Md3NavigationItem>()
                .map(|item| (entity, item.index))
        })
        .collect();
    items.sort_by_key(|(_, index)| *index);
    items
}

/// Returns the first text node whose content is `text`.
fn text_entity(app: &mut App, text: &str) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Text)>();
    query
        .iter(world)
        .find_map(|(entity, value)| (value.0 == text).then_some(entity))
        .unwrap_or_else(|| panic!("text node {text:?}"))
}

/// Returns the destination label node of `item`.
///
/// Tab labels sit under the slot's content child (the shrink-wrapped tab
/// semantics), so the search walks the slot's direct children first and
/// then one level deeper.
fn label_node(app: &App, item: Entity) -> Option<Entity> {
    let is_label = |child: Entity| {
        app.world()
            .entity(child)
            .get::<Md3NavigationIcon>()
            .is_none()
            && app.world().entity(child).get::<Text>().is_some()
    };
    let direct = children_of(app, item);
    direct
        .iter()
        .copied()
        .find(|child| is_label(*child))
        .or_else(|| {
            direct
                .iter()
                .flat_map(|child| children_of(app, *child))
                .find(|child| is_label(*child))
        })
}

/// Collects `root` and all its descendants.
fn subtree(app: &App, root: Entity) -> Vec<Entity> {
    let mut entities = vec![root];
    let mut index = 0;
    while index < entities.len() {
        for child in children_of(app, entities[index]) {
            entities.push(child);
        }
        index += 1;
    }
    entities
}

/// Triggers a native tab-list selection request and runs one frame.
fn select_tab(app: &mut App, tabs: Entity, item: Entity) {
    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: tabs,
        value: Some(item),
        is_final: true,
    });
    app.update();
}

#[path = "runtime_navigation/app_bar.rs"]
mod app_bar;
#[path = "runtime_navigation/app_bar_auto_leading.rs"]
mod app_bar_auto_leading;
#[path = "runtime_navigation/app_bar_center_title.rs"]
mod app_bar_center_title;
#[path = "runtime_navigation/app_bar_collapse_idle.rs"]
mod app_bar_collapse_idle;
#[path = "runtime_navigation/drag_slop.rs"]
mod drag_slop;
#[path = "runtime_navigation/drawer_drag.rs"]
mod drawer_drag;
#[path = "runtime_navigation/drawer_robustness.rs"]
mod drawer_robustness;
#[path = "runtime_navigation/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "runtime_navigation/keyboard_traversal.rs"]
mod keyboard_traversal;
#[path = "runtime_navigation/md_nav_wp10.rs"]
mod md_nav_wp10;
#[path = "runtime_navigation/md_nav_wp11.rs"]
mod md_nav_wp11;
#[path = "runtime_navigation/md_nav_wp12.rs"]
mod md_nav_wp12;
#[path = "runtime_navigation/md_nav_wp13.rs"]
mod md_nav_wp13;
#[path = "runtime_navigation/md_nav_wp15.rs"]
mod md_nav_wp15;
#[path = "runtime_navigation/md_nav_wp2.rs"]
mod md_nav_wp2;
#[path = "runtime_navigation/md_nav_wp21.rs"]
mod md_nav_wp21;
#[path = "runtime_navigation/md_nav_wp25.rs"]
mod md_nav_wp25;
#[path = "runtime_navigation/md_nav_wp26.rs"]
mod md_nav_wp26;
#[path = "runtime_navigation/md_nav_wp29.rs"]
mod md_nav_wp29;
#[path = "runtime_navigation/md_nav_wp3.rs"]
mod md_nav_wp3;
#[path = "runtime_navigation/md_nav_wp31.rs"]
mod md_nav_wp31;
#[path = "runtime_navigation/md_nav_wp4.rs"]
mod md_nav_wp4;
#[path = "runtime_navigation/md_nav_wp5.rs"]
mod md_nav_wp5;
#[path = "runtime_navigation/md_nav_wp7.rs"]
mod md_nav_wp7;
#[path = "runtime_navigation/md_nav_wp8.rs"]
mod md_nav_wp8;
#[path = "runtime_navigation/nav_bar_tooltip.rs"]
mod nav_bar_tooltip;
#[path = "runtime_navigation/nav_parity_h.rs"]
mod nav_parity_h;
#[path = "runtime_navigation/navigation_bar.rs"]
mod navigation_bar;
#[path = "runtime_navigation/navigation_drawer.rs"]
mod navigation_drawer;
#[path = "runtime_navigation/navigation_rail.rs"]
mod navigation_rail;
#[path = "runtime_navigation/pill_idle.rs"]
mod pill_idle;
#[path = "runtime_navigation/press_deadline.rs"]
mod press_deadline;
#[path = "runtime_navigation/safe_area.rs"]
mod safe_area;
#[path = "runtime_navigation/tab_bar_view.rs"]
mod tab_bar_view;
#[path = "runtime_navigation/tab_geometry.rs"]
mod tab_geometry;
#[path = "runtime_navigation/tab_indicator_animation.rs"]
mod tab_indicator_animation;
#[path = "runtime_navigation/tabs.rs"]
mod tabs;
#[path = "runtime_navigation/tabs_indicator_defaults.rs"]
mod tabs_indicator_defaults;
#[path = "runtime_navigation/tabs_keyboard.rs"]
mod tabs_keyboard;
#[path = "runtime_navigation/tabs_order.rs"]
mod tabs_order;
#[path = "runtime_navigation/tabs_touch.rs"]
mod tabs_touch;
#[path = "runtime_navigation/tap_slop.rs"]
#[allow(
    clippy::redundant_pub_crate,
    reason = "helpers shared with tap_slop_scroll"
)]
mod tap_slop;
#[path = "runtime_navigation/tap_slop_coverage.rs"]
mod tap_slop_coverage;
#[path = "runtime_navigation/tap_slop_scroll.rs"]
mod tap_slop_scroll;
#[path = "runtime_navigation/tap_slop_switch.rs"]
mod tap_slop_switch;
#[path = "runtime_navigation/toolbar.rs"]
mod toolbar;
#[path = "runtime_navigation/tooltips.rs"]
mod tooltips;

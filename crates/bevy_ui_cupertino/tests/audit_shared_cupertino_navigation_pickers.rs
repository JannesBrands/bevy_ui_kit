//! Shared-fix regression tests for the cupertino navigation/pickers
//! handoff (28-15): icon-only tabs must carry a screen-reader label
//! even when no visible label is painted.
//!
//! The fallback derivation (icon name when the host provides no
//! label at all) is pinned here; the handoff test
//! `audit28_icon_only_tabs_carry_a_semantics_label` pins the
//! non-empty invariant itself.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::float_cmp)]

use bevy::ecs::entity::Entity;
use bevy::prelude::*;

use bevy_ui_cupertino::components::navigation::{
    CupertinoTabItem, CupertinoTabItemLabel, CupertinoTabItemMarker,
};
use bevy_ui_cupertino::foundation::SemanticsProperties;
use bevy_ui_cupertino::{CupertinoIcon, CupertinoTabBar};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use common::{descendants_with, navigation_test_app, spawn_widget};

fn tab_labels(app: &mut App) -> Vec<(usize, Option<String>)> {
    let mut labels = Vec::new();
    let mut query = app
        .world_mut()
        .query::<(&CupertinoTabItemMarker, Option<&SemanticsProperties>)>();
    for (marker, props) in query.iter(app.world()) {
        labels.push((marker.index, props.and_then(|p| p.label.clone())));
    }
    labels.sort_by_key(|(index, _)| *index);
    labels
}

/// Finding 28-15 (fallback): an icon-only tab with no label of any
/// kind derives its screen-reader label from the icon identity
/// (`home` -> "Home", `map` -> "Map"), so it is never unnamed.
#[test]
fn audit_shared_icon_only_tab_label_falls_back_to_icon_name() {
    let mut app = navigation_test_app();
    let _: Entity = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::icon_only(CupertinoIcon::Home),
            CupertinoTabItem::icon_only(CupertinoIcon::Map),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();

    assert_eq!(
        tab_labels(&mut app),
        vec![(0, Some("Home".to_owned())), (1, Some("Map".to_owned())),],
        "icon-only tabs without any label must derive their semantics \
         label from the icon name (audit 28-15)"
    );
}

/// Finding 28-15 (explicit label): `.semantic_label(..)` names an
/// icon-only tab for assistive technology WITHOUT spawning the
/// visible label text.
#[test]
fn audit_shared_icon_only_tab_explicit_semantic_label_without_visible_text() {
    let mut app = navigation_test_app();
    let bar: Entity = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::icon_only(CupertinoIcon::Home).semantic_label("Home"),
            CupertinoTabItem::icon_only(CupertinoIcon::Bell).semantic_label("Alerts"),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();

    assert_eq!(
        tab_labels(&mut app),
        vec![(0, Some("Home".to_owned())), (1, Some("Alerts".to_owned())),],
        "an explicit semantic_label must ride on the tab semantics \
         (audit 28-15)"
    );
    assert!(
        descendants_with::<CupertinoTabItemLabel>(&app, bar).is_empty(),
        "icon-only tabs must not spawn visible label text (audit 28-15)"
    );
}

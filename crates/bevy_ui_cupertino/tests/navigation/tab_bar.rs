//! Tab bar tests, split from `navigation`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use accesskit::Role;
use bevy::app::App;
use bevy::asset::{Assets, Handle};
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::text::{Font, FontSize, FontSource, TextColor, TextFont};
use bevy::ui::{InteractionDisabled, Node, Selected, Val};
use bevy::ui_widgets::{
    Activate, Button as BevyButton, ControlOrientation, SelectedTab, Tab, TabActivation, TabList,
};
use bevy_a11y::AccessibilityNode;

use bevy_ui_cupertino::components::navigation::{
    CupertinoNavigationPlugin, CupertinoTabBar, CupertinoTabBarHairline, CupertinoTabBarState,
    CupertinoTabItem, CupertinoTabItemEntityIcon, CupertinoTabItemIcon, CupertinoTabItemLabel,
    HAIRLINE_DP, TAB_BAR_HEIGHT_DP,
};
use bevy_ui_cupertino::foundations::CupertinoFoundationsPlugin;
use bevy_ui_cupertino::foundations::colors::{CupertinoBrightness, CupertinoColors};
use bevy_ui_cupertino::foundations::font_registry::CupertinoFontRegistry;
use bevy_ui_cupertino::foundations::icons::{CupertinoIcon, CupertinoIconGlyph};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{bevy_driven_app, navigation_test_app, single, spawn_widget};
use super::{TabEvents, click_tab, tab_item, track_tab_events};

/// Returns `(index, resolved colour)` for every tab bar icon, sorted by index.
fn tab_icon_colors(app: &mut App) -> Vec<(usize, Color)> {
    let world = app.world_mut();
    let mut query = world.query::<(&CupertinoTabItemIcon, &TextColor)>();
    let mut colors: Vec<(usize, Color)> = query
        .iter(world)
        .map(|(icon, color)| (icon.index, color.0))
        .collect();
    colors.sort_by_key(|(index, _)| *index);
    colors
}

/// Returns the glyph currently shown by the tab icon at `index`.
fn tab_icon_glyph(app: &mut App, index: usize) -> CupertinoIcon {
    let world = app.world_mut();
    let mut query = world.query::<(&CupertinoTabItemIcon, &CupertinoIconGlyph)>();
    query
        .iter(world)
        .find_map(|(icon, glyph)| (icon.index == index).then_some(glyph.0))
        .expect("tab icon")
}

#[test]
fn tab_bar_labels_bind_registry_font_when_spawned_after_startup() {
    // `navigation_test_app` already ran one update (consuming the
    // startup theme change), so only the Added gate in the label
    // font sync can bind the registered font to a bar spawned now.
    let mut app = navigation_test_app();
    app.world_mut().init_resource::<Assets<Font>>();
    let handle: Handle<Font> =
        app.world_mut()
            .resource_mut::<Assets<Font>>()
            .add(Font::from_bytes(
                include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec(),
            ));
    app.insert_resource(
        CupertinoFontRegistry::new().with_system_fonts(handle.clone(), handle.clone()),
    );
    // Settle any startup/registry echo through the theme sync so no
    // scale input is pending when the bar spawns.
    for _ in 0..6 {
        app.update();
    }
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Home"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();
    app.update();
    let mut query = app
        .world_mut()
        .query_filtered::<&TextFont, With<CupertinoTabItemLabel>>();
    let fonts: Vec<FontSource> = query
        .iter(app.world())
        .map(|font| font.font.clone())
        .collect();
    assert_eq!(fonts.len(), 2);
    assert!(
        fonts
            .iter()
            .all(|font| font == &FontSource::Handle(handle.clone())),
        "every tab label binds the registry font: {fonts:?}"
    );
    // The medium weight reaches the font (Flutter's
    // `tabLabelTextStyle` is w500): the remaining thinness in the
    // parity pictures is renderer coverage, not a lost weight.
    let weights: Vec<bevy::text::FontWeight> =
        query.iter(app.world()).map(|font| font.weight).collect();
    assert!(
        weights
            .iter()
            .all(|weight| *weight == bevy::text::FontWeight::MEDIUM),
        "every tab label carries weight 500: {weights:?}"
    );
    let _ = bar;
}

#[test]
fn tab_bar_is_50_dp_with_top_hairline_and_initial_tint() {
    let mut app = navigation_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ])
        .spawn(commands, parent, theme)
    });

    let node = app.world().entity(bar).get::<Node>().expect("tab bar node");
    // `min_height`, not `height`: the safe-area bottom padding grows
    // the total bar height past the inset-free 50 dp (WP-6).
    assert_eq!(node.min_height, Val::Px(TAB_BAR_HEIGHT_DP));

    let state = *app
        .world()
        .entity(bar)
        .get::<CupertinoTabBarState>()
        .expect("tab bar state");
    assert_eq!(state.current_index, 0);
    assert_eq!(state.item_count, 2);
    assert!(!state.disabled);

    let hairline = single::<CupertinoTabBarHairline>(&mut app);
    assert_eq!(
        app.world()
            .entity(hairline)
            .get::<Node>()
            .expect("hairline node")
            .height,
        Val::Px(HAIRLINE_DP)
    );

    let theme = app.world().resource::<CupertinoThemeData>().clone();
    assert_eq!(
        tab_icon_colors(&mut app),
        vec![
            (0, theme.resolved_primary_color()),
            (1, theme.resolved_color(&CupertinoColors::INACTIVE_GRAY)),
        ]
    );
}

#[test]
fn tab_activation_switches_index_emits_event_and_retints() {
    // Click path: needs the driven app (a registered `Window` type for
    // Bevy's pointer-event traversal; see `bevy_driven_app`).
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoNavigationPlugin);
    });
    track_tab_events(&mut app);
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More")
                .active_icon(CupertinoIcon::Person),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();

    let item = tab_item(&mut app, 1);
    click_tab(&mut app, item);

    let state = *app
        .world()
        .entity(bar)
        .get::<CupertinoTabBarState>()
        .expect("updated state");
    assert_eq!(state.current_index, 1);
    assert_eq!(app.world().resource::<TabEvents>().changes, vec![(bar, 1)]);

    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let colors = tab_icon_colors(&mut app);
    assert_eq!(
        colors[0].1,
        theme.resolved_color(&CupertinoColors::INACTIVE_GRAY)
    );
    assert_eq!(colors[1].1, theme.resolved_primary_color());

    // The active icon variant replaces the normal glyph.
    assert_eq!(tab_icon_glyph(&mut app, 1), CupertinoIcon::Person);

    // Re-activating the current tab does not emit again (Bevy does not even
    // propose a selection change for the selected tab).
    click_tab(&mut app, item);
    assert_eq!(app.world().resource::<TabEvents>().changes.len(), 1);
}

#[test]
fn tab_bar_spawns_bevy_tab_list_and_tabs_without_buttons() {
    let mut app = navigation_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ])
        .current_index(1)
        .spawn(commands, parent, theme)
    });
    app.update();

    let list = app
        .world()
        .entity(bar)
        .get::<TabList>()
        .expect("tab list on the bar root");
    assert_eq!(list.orientation, ControlOrientation::Horizontal);
    assert_eq!(list.activation, TabActivation::Manual);
    // Exactly one accessibility node per entity: the auto-added `TabList`
    // role on the root replaces any Cupertino-side node.
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<AccessibilityNode>()
            .map(|node| node.role()),
        Some(Role::TabList)
    );

    let first = tab_item(&mut app, 0);
    let second = tab_item(&mut app, 1);
    assert_eq!(
        app.world().entity(bar).get::<SelectedTab>(),
        Some(&SelectedTab(Some(second)))
    );
    for item in [first, second] {
        assert!(app.world().entity(item).contains::<Tab>());
        assert!(app.world().entity(item).contains::<bevy::ui::Selectable>());
        // No `Button`: its click observer would stop propagation to the
        // list and its `Button` role would fight the `Tab` role.
        assert!(!app.world().entity(item).contains::<BevyButton>());
        assert_eq!(
            app.world()
                .entity(item)
                .get::<AccessibilityNode>()
                .map(|node| node.role()),
            Some(Role::Tab)
        );
    }
    // The derived `Selected` marker mirrors the initial selection.
    assert!(!app.world().entity(first).contains::<Selected>());
    assert!(app.world().entity(second).contains::<Selected>());
}

#[test]
fn tab_bar_selection_syncs_bidirectionally_with_selected_tab() {
    let mut app = navigation_test_app();
    track_tab_events(&mut app);
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
            CupertinoTabItem::new(CupertinoIcon::Person, "Profile"),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();

    // Host writes the Cupertino state directly: `SelectedTab` follows, the
    // derived marker and tint follow, and no event fires (exactly like a
    // programmatic write behaved before the migration).
    {
        let world = app.world_mut();
        let mut entity = world.entity_mut(bar);
        let mut state = entity
            .get_mut::<CupertinoTabBarState>()
            .expect("tab bar state");
        state.current_index = 2;
    }
    app.update();
    let third = tab_item(&mut app, 2);
    assert_eq!(
        app.world().entity(bar).get::<SelectedTab>(),
        Some(&SelectedTab(Some(third)))
    );
    assert!(app.world().entity(third).contains::<Selected>());
    assert_eq!(
        app.world().resource::<TabEvents>().changes,
        Vec::<(Entity, usize)>::new()
    );

    // Host writes `SelectedTab` directly: the Cupertino state follows and
    // the change emits exactly once (the path the scaffold listens to).
    let first = tab_item(&mut app, 0);
    app.world_mut()
        .entity_mut(bar)
        .insert(SelectedTab(Some(first)));
    app.world_mut().flush();
    app.update();
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<CupertinoTabBarState>()
            .expect("tab bar state")
            .current_index,
        0
    );
    assert_eq!(app.world().resource::<TabEvents>().changes, vec![(bar, 0)]);
}

#[test]
fn tab_bar_both_sides_moving_to_same_tab_emits_nothing() {
    let mut app = navigation_test_app();
    track_tab_events(&mut app);
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
            CupertinoTabItem::new(CupertinoIcon::Person, "Profile"),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();

    // Own programmatic write and a native `SelectedTab` write in the
    // same frame agree: the selection follows exactly once, no event.
    let third = tab_item(&mut app, 2);
    {
        let world = app.world_mut();
        let mut entity = world.entity_mut(bar);
        let mut state = entity
            .get_mut::<CupertinoTabBarState>()
            .expect("tab bar state");
        state.current_index = 2;
    }
    app.world_mut()
        .entity_mut(bar)
        .insert(SelectedTab(Some(third)));
    app.world_mut().flush();
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<CupertinoTabBarState>()
            .expect("tab bar state")
            .current_index,
        2
    );
    assert_eq!(
        app.world().entity(bar).get::<SelectedTab>(),
        Some(&SelectedTab(Some(third)))
    );
    assert_eq!(
        app.world().resource::<TabEvents>().changes,
        Vec::<(Entity, usize)>::new()
    );
}

#[test]
fn legacy_activate_fallback_is_gated_by_tab_list_presence() {
    let mut app = navigation_test_app();
    track_tab_events(&mut app);
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();
    let item = tab_item(&mut app, 1);

    // With `TabList` present the legacy `Activate` observer stands down:
    // Bevy owns activation (this is what prevents double-applying).
    app.world_mut().trigger(Activate { entity: item });
    app.world_mut().flush();
    app.update();
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<CupertinoTabBarState>()
            .expect("tab bar state")
            .current_index,
        0
    );
    assert_eq!(
        app.world().resource::<TabEvents>().changes,
        Vec::<(Entity, usize)>::new()
    );

    // Removing `TabList` (pure-state/headless fallback, the slider
    // precedent for removing `SliderValue`) revives the legacy path
    // unchanged, and keeps `SelectedTab` in agreement.
    app.world_mut().entity_mut(bar).remove::<TabList>();
    app.world_mut().flush();
    app.world_mut().trigger(Activate { entity: item });
    app.world_mut().flush();
    app.update();
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<CupertinoTabBarState>()
            .expect("tab bar state")
            .current_index,
        1
    );
    assert_eq!(app.world().resource::<TabEvents>().changes, vec![(bar, 1)]);
    assert_eq!(
        app.world().entity(bar).get::<SelectedTab>(),
        Some(&SelectedTab(Some(item)))
    );
}

#[test]
fn disabled_tab_bar_ignores_activation() {
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoNavigationPlugin);
    });
    track_tab_events(&mut app);
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ])
        .disabled()
        .spawn(commands, parent, theme)
    });
    app.update();

    let item = tab_item(&mut app, 1);
    assert!(
        app.world()
            .entity(item)
            .get::<InteractionDisabled>()
            .is_some()
    );
    click_tab(&mut app, item);

    let state = *app
        .world()
        .entity(bar)
        .get::<CupertinoTabBarState>()
        .expect("state");
    assert_eq!(state.current_index, 0);
    assert_eq!(
        app.world().resource::<TabEvents>().changes,
        Vec::<(Entity, usize)>::new()
    );

    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let colors = tab_icon_colors(&mut app);
    assert_eq!(colors[0].1, theme.resolved_primary_color());
    assert_eq!(
        colors[1].1,
        theme.resolved_color(&CupertinoColors::INACTIVE_GRAY)
    );
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "currentIndex must be within the tab items")]
fn tab_bar_clamps_out_of_range_index_and_supports_icon_only_items() {
    let mut app = navigation_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::icon_only(CupertinoIcon::Home),
            CupertinoTabItem::icon_only(CupertinoIcon::Settings),
        ])
        .current_index(9)
        .spawn(commands, parent, theme)
    });

    let state = *app
        .world()
        .entity(bar)
        .get::<CupertinoTabBarState>()
        .expect("state");
    assert_eq!(state.current_index, 1);

    let world = app.world_mut();
    let mut labels = world.query::<&CupertinoTabItemLabel>();
    assert_eq!(labels.iter(world).count(), 0);
}

#[test]
fn navigation_plugin_is_idempotent() {
    let mut app = navigation_test_app();
    app.add_plugins(CupertinoNavigationPlugin);
    app.update();

    // A second registration must not duplicate systems or resources.
    assert!(app.world().contains_resource::<CupertinoThemeData>());
}

#[test]
fn tab_bar_tint_follows_runtime_theme_changes() {
    let mut app = navigation_test_app();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    app.update();

    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let colors = tab_icon_colors(&mut app);
    assert_eq!(colors[0].1, theme.resolved_primary_color());
    assert_eq!(colors[0].1, CupertinoColors::SYSTEM_BLUE.dark_color);
}

#[test]
fn tab_items_split_the_bar_equally() {
    let mut app = navigation_test_app();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ])
        .spawn(commands, parent, theme)
    });

    // Flutter wraps every tab in `Expanded`: equal flex growth from a zero
    // basis, independent of the icon/label content width.
    for index in 0..2 {
        let item = tab_item(&mut app, index);
        let node = app.world().entity(item).get::<Node>().expect("tab item");
        assert!((node.flex_grow - 1.0).abs() <= f32::EPSILON);
        assert_eq!(node.flex_basis, Val::Px(0.0));
    }
}

#[test]
fn tab_nodes_carry_their_item_labels() {
    let mut app = navigation_test_app();
    let _bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();

    let second = tab_item(&mut app, 1);
    let node = app
        .world()
        .get::<AccessibilityNode>(second)
        .expect("tab accessibility node");
    assert_eq!(node.role(), Role::Tab);
    assert_eq!(node.label(), Some("More"));
}

#[test]
fn tab_bar_border_width_entity_icon_slot_and_label_scale() {
    let mut app = navigation_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 2.0;
    let custom_icon = app.world_mut().spawn_empty().id();
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Home").icon_entity(custom_icon),
            CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
        ])
        .border_width(2.0)
        .spawn(commands, parent, theme)
    });

    // Border thickness override paints the hairline node.
    let hairline = single::<CupertinoTabBarHairline>(&mut app);
    assert_eq!(
        app.world().get::<Node>(hairline).unwrap().height,
        Val::Px(2.0)
    );

    // The entity icon replaced the glyph in the first item's slot.
    let marker = app
        .world()
        .get::<CupertinoTabItemEntityIcon>(custom_icon)
        .expect("entity icon marker");
    assert_eq!(marker.index, 0);

    // Standalone tab labels scale with the full ambient factor
    // (10 * 2.0 = 20): Flutter's tab bar applies no nav-bar clamp
    // (`cupertino/bottom_tab_bar.dart:179-182`); only inside a tab
    // scaffold does NoScaling pin them (WP-12/C-22).
    let label = {
        let mut query = app.world_mut().query::<(Entity, &CupertinoTabItemLabel)>();
        query
            .iter(app.world())
            .next()
            .map(|(entity, _)| entity)
            .expect("a tab label")
    };
    assert_eq!(
        app.world().get::<TextFont>(label).unwrap().font_size,
        FontSize::Px(20.0)
    );
    let _ = app.world().entity(custom_icon).get::<ChildOf>();
}

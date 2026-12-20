//! md-nav WP-31 (NAV-01) navigation/Tab theme completeness tests.
//!
//! Flutter references inline: `NavigationBarThemeData`
//! (`navigation_bar_theme.dart:42-98`), `NavigationRailThemeData`
//! (`navigation_rail_theme.dart:43-106`), `NavigationDrawerThemeData`
//! (`navigation_drawer_theme.dart:45-93`), `TabBarThemeData`
//! (`tab_bar_theme.dart:340-429`). Each test parks newly modelled
//! theme slots on a builder/`Md3Theme` carrier and asserts they land
//! on the spawned widget's style components and nodes.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::unwrap_used
)]

use super::common::{destinations, observe_selection, spawn_ui, tab_items, test_app};
use super::subtree;

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::prelude::{Node, Text};
use bevy::ui::{BackgroundColor, BorderRadius, Val};

use std::sync::{Arc, Mutex};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationBarStyle, Md3NavigationDrawer, Md3NavigationIcon,
    Md3NavigationIndicator, Md3NavigationIndicatorStyle, Md3NavigationItem,
    Md3NavigationLabelBehavior, Md3NavigationRail, Md3NavigationRailStyle, Md3TabDivider,
    Md3TabIndicatorSize, Md3TabItem, Md3Tabs, Md3TabsStyle,
};
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::foundations::component_themes::{
    Md3NavigationBarThemeData, Md3TabBarThemeData,
};
use bevy_ui_material::foundations::component_themes_more::{
    Md3NavigationDrawerThemeData, Md3NavigationRailThemeData,
};
use bevy_ui_material::foundations::elevation::{ThemeElevation, ThemeShadowColor};
use bevy_ui_material::foundations::shape::ShapeSpec;
use bevy_ui_material::foundations::state_property::Md3StateProperty;
use bevy_ui_material::foundations::theme::{Md3Theme, ThemeTextColor};
use bevy_ui_material::foundations::typography::{ThemeTypography, TypeScaleToken};

fn item_of(app: &App, root: Entity, index: usize) -> Entity {
    subtree(app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3NavigationItem>(*entity)
                .is_some_and(|item| item.index == index)
        })
        .expect("navigation item")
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

fn label_of(app: &App, item: Entity, text: &str) -> Entity {
    subtree(app, item)
        .into_iter()
        .find(|entity| {
            app.world().get::<Md3NavigationIcon>(*entity).is_none()
                && app
                    .world()
                    .get::<Text>(*entity)
                    .is_some_and(|label| label.0 == text)
        })
        .expect("destination label")
}

#[test]
fn wp31_navigation_bar_theme_fields_flow_to_spawned_bar() {
    let mut app = test_app();
    let bar = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationBar::new(destinations(3))
            .selected_index(0)
            .theme_data(Md3NavigationBarThemeData {
                elevation_dp: Some(6.0),
                shadow_color: Some(Color::BLACK),
                indicator_shape: Some(ShapeSpec::symmetrical(4.0)),
                label_behavior: Some(Md3NavigationLabelBehavior::OnlyShowSelected),
                label_padding_dp: Some(9.0),
                icon_theme_color: Some(Md3StateProperty::constant(SemanticToken::Error)),
                label_color: Some(Md3StateProperty::constant(SemanticToken::Tertiary)),
                ..Md3NavigationBarThemeData::default()
            })
            .spawn(parent, theme)
    });

    // Resolved slots ride on the bar style component.
    let style = app
        .world()
        .get::<Md3NavigationBarStyle>(bar)
        .expect("bar style");
    assert_eq!(style.elevation_dp, Some(6.0));
    assert_eq!(style.shadow_color, Some(Color::BLACK));
    assert_eq!(
        style.indicator_shape,
        Some(ShapeSpec::symmetrical(4.0)),
        "NavigationBarThemeData.indicatorShape lands on the bar style"
    );
    assert_eq!(style.label_padding_dp, Some(9.0));
    assert_eq!(style.selected_icon_color, Some(SemanticToken::Error));
    assert_eq!(style.selected_label_color, Some(SemanticToken::Tertiary));
    assert_eq!(
        app.world().get::<Md3NavigationLabelBehavior>(bar),
        Some(&Md3NavigationLabelBehavior::OnlyShowSelected),
        "NavigationBarThemeData.labelBehavior lands on the bar root"
    );

    // Continuous elevation + shadow colour take effect at spawn.
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(bar)
            .expect("bar elevation")
            .dp(),
        6.0
    );
    assert_eq!(
        app.world()
            .get::<ThemeShadowColor>(bar)
            .expect("bar shadow colour")
            .0,
        Color::BLACK
    );

    // Selected destination: pill radius, icon/label colours, and the
    // themed label top padding all paint from the theme slots.
    let item = item_of(&app, bar, 0);
    let pill = subtree(&app, item)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3NavigationIndicator>(*entity)
                .is_some_and(|indicator| indicator.selected)
        })
        .expect("selected indicator pill");
    assert_eq!(
        node_of(&app, pill).border_radius,
        BorderRadius::all(Val::Px(4.0)),
        "indicatorShape radius lands on the pill node"
    );
    assert_eq!(
        app.world()
            .get::<ThemeTextColor>(icon_of(&app, item))
            .expect("icon colour binding")
            .0,
        SemanticToken::Error
    );
    let label = label_of(&app, item, "Destination 0");
    assert_eq!(
        app.world()
            .get::<ThemeTextColor>(label)
            .expect("label colour binding")
            .0,
        SemanticToken::Tertiary
    );
    assert_eq!(
        node_of(&app, label).padding.top,
        Val::Px(9.0),
        "labelPadding lands on the destination label node"
    );
}

#[test]
fn wp31_navigation_rail_theme_fields_flow_to_spawned_rail() {
    let mut app = test_app();
    let rail = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationRail::new(destinations(3))
            .selected_index(0)
            .theme_data(Md3NavigationRailThemeData {
                elevation_dp: Some(4.0),
                indicator_shape: Some(ShapeSpec::symmetrical(2.0)),
                selected_label_text_style: Some(TypeScaleToken::LabelLarge),
                unselected_label_text_style: Some(TypeScaleToken::LabelSmall),
                selected_icon_theme_color: Some(SemanticToken::Tertiary),
                unselected_icon_theme_color: Some(SemanticToken::Error),
                min_width_dp: Some(96.0),
                min_extended_width_dp: Some(288.0),
                ..Md3NavigationRailThemeData::default()
            })
            .spawn(parent, theme)
    });

    let style = app
        .world()
        .get::<Md3NavigationRailStyle>(rail)
        .expect("rail style");
    assert_eq!(style.min_width_dp, 96.0);
    assert_eq!(style.min_extended_width_dp, 288.0);
    assert_eq!(style.elevation_dp, Some(4.0));
    assert_eq!(style.selected_label_style, Some(TypeScaleToken::LabelLarge));
    assert_eq!(
        style.unselected_label_style,
        Some(TypeScaleToken::LabelSmall)
    );
    assert_eq!(style.selected_icon_color, Some(SemanticToken::Tertiary));
    assert_eq!(style.unselected_icon_color, Some(SemanticToken::Error));
    assert_eq!(
        node_of(&app, rail).width,
        Val::Px(96.0),
        "minWidth lands on the collapsed rail node"
    );
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(rail)
            .expect("rail elevation")
            .dp(),
        4.0,
        "continuous themed elevation overrides the discrete level"
    );

    // Per-state label scales and the indicator shape paint the
    // destinations themselves.
    let selected = item_of(&app, rail, 0);
    let selected_label = label_of(&app, selected, "Destination 0");
    assert_eq!(
        app.world()
            .get::<ThemeTypography>(selected_label)
            .expect("selected label typography")
            .0,
        TypeScaleToken::LabelLarge
    );
    let unselected = item_of(&app, rail, 1);
    let unselected_label = label_of(&app, unselected, "Destination 1");
    assert_eq!(
        app.world()
            .get::<ThemeTypography>(unselected_label)
            .expect("unselected label typography")
            .0,
        TypeScaleToken::LabelSmall
    );
    let pill = subtree(&app, selected)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3NavigationIndicator>(*entity)
                .is_some_and(|indicator| indicator.selected)
        })
        .expect("selected rail indicator pill");
    assert_eq!(
        node_of(&app, pill).border_radius,
        BorderRadius::all(Val::Px(2.0))
    );
    assert_eq!(
        app.world()
            .get::<Md3NavigationIndicatorStyle>(pill)
            .expect("indicator style")
            .shape,
        Some(ShapeSpec::symmetrical(2.0))
    );
}

#[test]
fn wp31_navigation_drawer_theme_fields_flow_via_md3_theme() {
    let mut app = test_app();
    {
        let mut theme = app.world().resource::<Md3Theme>().clone();
        theme.navigation_drawer_theme = Some(Md3NavigationDrawerThemeData {
            tile_height_dp: Some(48.0),
            elevation_dp: Some(3.0),
            shadow_color: Some(Color::BLACK),
            indicator_color: Some(SemanticToken::Tertiary),
            indicator_shape: Some(ShapeSpec::symmetrical(6.0)),
            label_text_style: Some(TypeScaleToken::BodyMedium),
            icon_theme_color: Some(Md3StateProperty::constant(SemanticToken::Error)),
            ..Md3NavigationDrawerThemeData::default()
        });
        app.insert_resource(theme);
    }
    let drawer = spawn_ui(&mut app, |parent, theme| {
        Md3NavigationDrawer::new(destinations(3))
            .selected_index(0)
            .spawn(parent, theme)
    });

    assert_eq!(
        app.world()
            .get::<ThemeElevation>(drawer)
            .expect("drawer elevation")
            .dp(),
        3.0,
        "NavigationDrawerThemeData.elevation (continuous) binds at spawn"
    );
    assert_eq!(
        app.world()
            .get::<ThemeShadowColor>(drawer)
            .expect("drawer shadow colour")
            .0,
        Color::BLACK
    );

    let item = item_of(&app, drawer, 0);
    assert_eq!(
        node_of(&app, item).min_height,
        Val::Px(48.0),
        "tileHeight lands on the drawer destination row"
    );
    assert_eq!(
        node_of(&app, item).border_radius,
        BorderRadius::all(Val::Px(6.0)),
        "indicatorShape lands on the drawer row pill"
    );
    assert_eq!(
        app.world()
            .get::<Md3NavigationIndicatorStyle>(item)
            .expect("drawer indicator style")
            .token,
        SemanticToken::Tertiary,
        "indicatorColor lands on the drawer indicator style"
    );
    assert_eq!(
        app.world()
            .get::<ThemeTextColor>(icon_of(&app, item))
            .expect("drawer icon colour")
            .0,
        SemanticToken::Error
    );
    let label = label_of(&app, item, "Destination 0");
    assert_eq!(
        app.world()
            .get::<ThemeTypography>(label)
            .expect("drawer label typography")
            .0,
        TypeScaleToken::BodyMedium,
        "labelTextStyle lands on the drawer label"
    );
}

#[test]
fn wp31_tab_bar_theme_fields_flow_to_spawned_strip() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["One", "Two"])
            .selected_index(0)
            .theme_data(Md3TabBarThemeData {
                indicator_color: Some(Md3StateProperty::constant(SemanticToken::Tertiary)),
                indicator_size: Some(Md3TabIndicatorSize::Tab),
                divider_height_dp: Some(4.0),
                label_padding_dp: Some(24.0),
                label_style: Some(TypeScaleToken::LabelLarge),
                overlay_color: Some(Color::BLACK),
                splash_border_radius_dp: Some(3.0),
                ..Md3TabBarThemeData::default()
            })
            .spawn(parent, theme)
    });

    let style = app.world().get::<Md3TabsStyle>(strip).expect("tab style");
    assert_eq!(style.indicator_color, Some(SemanticToken::Tertiary));
    assert_eq!(style.indicator_size, Some(Md3TabIndicatorSize::Tab));
    assert_eq!(style.divider_height_dp, 4.0);
    assert_eq!(style.label_padding_dp, Some(24.0));
    assert_eq!(style.label_style, Some(TypeScaleToken::LabelLarge));
    assert_eq!(style.overlay_color, Some(Color::BLACK));
    assert_eq!(style.splash_border_radius_dp, Some(3.0));

    // The divider paints at the themed height.
    let divider = subtree(&app, strip)
        .into_iter()
        .find(|entity| app.world().get::<Md3TabDivider>(*entity).is_some())
        .expect("tab divider");
    assert_eq!(node_of(&app, divider).height, Val::Px(4.0));

    // The first tab slot carries the splash radius, the selected
    // indicator paints the themed fill, and the selected label uses
    // the themed type scale.
    let first_tab = subtree(&app, strip)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3TabItem>(*entity)
                .is_some_and(|tab| tab.index == 0)
        })
        .expect("first tab");
    assert_eq!(
        node_of(&app, first_tab).border_radius,
        BorderRadius::all(Val::Px(3.0)),
        "splashBorderRadius lands on the tab slot"
    );
    let indicator = subtree(&app, first_tab)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3NavigationIndicator>(*entity)
                .is_some_and(|indicator| indicator.selected)
        })
        .expect("selected tab indicator");
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(indicator)
            .expect("indicator fill")
            .0,
        scheme.color(SemanticToken::Tertiary),
        "indicatorColor paints the selected tab indicator"
    );
    let label = label_of(&app, first_tab, "One");
    assert_eq!(
        app.world()
            .get::<ThemeTypography>(label)
            .expect("tab label typography")
            .0,
        TypeScaleToken::LabelLarge,
        "labelStyle lands on the selected tab label"
    );
}

#[test]
fn wp31_tab_tapped_fires_again_on_selected_tab_while_selection_stays_change_only() {
    let mut app = test_app();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["One", "Two"]).spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let selections = observe_selection(&mut app, tabs);
    let tap_log: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));
    let tap_sink = Arc::clone(&tap_log);
    app.world_mut()
        .entity_mut(tabs)
        .observe(move |event: On<bevy_ui_material::Md3TabTapped>| {
            tap_sink.lock().expect("tap log").push(event.index);
        });

    // Re-tapping the already-selected tab reports the tap but not a
    // selection change (Flutter `TabBar.onTap`, `tabs.dart:1362`).
    app.world_mut().trigger(Activate { entity: items[0].0 });
    app.update();
    assert!(selections.lock().expect("selection log").is_empty());
    assert_eq!(*tap_log.lock().expect("tap log"), vec![0]);

    // Selecting another tab emits both; tapping it again emits only the tap.
    app.world_mut().trigger(Activate { entity: items[1].0 });
    app.update();
    app.world_mut().trigger(Activate { entity: items[1].0 });
    app.update();
    assert_eq!(*selections.lock().expect("selection log"), vec![1]);
    assert_eq!(*tap_log.lock().expect("tap log"), vec![0, 1, 1]);
}

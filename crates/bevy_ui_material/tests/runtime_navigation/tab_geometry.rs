use super::common::{spawn_ui, test_app_with_keyboard, tick};

use super::{
    finish_tab_indicator, indicator_left_px, indicator_of, label_node, select_tab, tab_items,
};

use std::time::Duration;

use bevy::ecs::hierarchy::ChildOf;

use bevy::prelude::Node;
use bevy::text::{FontWeight, TextFont};

use bevy::ui::{BorderRadius, ComputedNode, PositionType, UiGlobalTransform, Val};

use bevy_ui_material::components::navigation::{Md3Tabs, Md3TabsVariant};

use bevy_ui_material::core::assets::Md3IconId;

use bevy_ui_material::foundations::theme::{LayoutDirection, Md3Theme};

use bevy_ui_material::foundations::typography::TypeScaleToken;

#[test]
fn tabs_indicator_geometry_matches_the_flutter_gallery() {
    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects"]).spawn(parent, theme)
    });
    app.update();

    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[0].0).expect("primary indicator");
    let label = label_node(&app, items[0].0).expect("tab label");
    let node = app
        .world()
        .entity(indicator)
        .get::<Node>()
        .expect("indicator");
    // Without a measured label the bar is the centred 24 dp fallback,
    // painted as the top half of a 3 dp-radius pill (see
    // `tab_custom::spawn_tab`): Flutter's painted shape is a 3 dp bar
    // with 3 dp top corners (`material/tabs.dart:1625-1635`).
    assert_eq!(node.width, Val::Px(24.0));
    assert_eq!(node.height, Val::Px(6.0));
    assert_eq!(node.border_radius, BorderRadius::px(3.0, 3.0, 3.0, 3.0));
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.left, Val::Percent(50.0));
    // Stock Flutter default (`indicatorPadding: EdgeInsets.zero`,
    // `material/tabs.dart:1021`): the bar sits on the strip's bottom
    // edge. The 12 dp inset is the Flutter *gallery's* explicit
    // `indicatorPadding`, not the framework default (md-nav WP-12,
    // re-audit NAV-09).
    assert_eq!(node.bottom, Val::Px(-3.0));
    assert_eq!(node.margin.left, Val::Px(-12.0));

    // Primary indicators have the label size by default
    // (`_TabsPrimaryDefaultsM3`), so a new measurement resizes the bar.
    app.world_mut()
        .entity_mut(label)
        .get_mut::<ComputedNode>()
        .expect("label layout node")
        .size = bevy::math::Vec2::new(70.0, 16.0);
    app.update();
    let node = app
        .world()
        .entity(indicator)
        .get::<Node>()
        .expect("indicator");
    assert_eq!(node.width, Val::Px(70.0));
    assert_eq!(node.margin.left, Val::Px(-35.0));

    // Secondary tabs keep `TabBarIndicatorSize.tab`: a 2 dp line over
    // the whole slot (deflated only by `indicatorPadding`, 0 here),
    // also painted above the strip (`material/tabs.dart:610-629`).
    let secondary = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"])
            .variant(Md3TabsVariant::Secondary)
            .spawn(parent, theme)
    });
    app.update();
    let secondary_items = tab_items(&mut app)
        .into_iter()
        .filter(|(entity, _)| {
            app.world()
                .get::<ChildOf>(*entity)
                .is_some_and(|parent| parent.parent() == secondary)
        })
        .collect::<Vec<_>>();
    let secondary_indicator =
        indicator_of(&app, secondary_items[0].0).expect("secondary indicator");
    let node = app
        .world()
        .entity(secondary_indicator)
        .get::<Node>()
        .expect("secondary indicator");
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.left, Val::Px(0.0));
    assert_eq!(node.right, Val::Px(0.0));
    // Framework default bottom `0` (see the primary assertion above).
    assert_eq!(node.bottom, Val::Px(0.0));
    assert_eq!(node.height, Val::Px(2.0));
    assert_eq!(node.width, Val::Auto);
}

#[test]
fn tab_labels_spawn_at_the_title_small_w500_weight() {
    // Flutter's default `TabBar` label style is `titleSmall` (w500). The
    // label must carry that weight from spawn — before any
    // `sync_theme_typography_system` pass rewrites it — so it is never
    // measured or painted at Bevy's regular (400) default. Asserted here
    // right after the spawn flush, without an `app.update()`.
    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects"]).spawn(parent, theme)
    });

    let items = tab_items(&mut app);
    let label = label_node(&app, items[0].0).expect("tab label");
    let font = app
        .world()
        .entity(label)
        .get::<TextFont>()
        .expect("tab label font");
    assert_eq!(font.weight, FontWeight(500));
    assert_eq!(
        font.weight,
        TypeScaleToken::TitleSmall.style().font_weight()
    );
}

#[test]
fn tabs_icon_only_draw_label_and_tab_indicators_like_flutter() {
    // Stock Flutter has no icon exception in `_getIndicator`
    // (`material/tabs.dart:1588-1647`): primary defaults to label size
    // (`:2798`), where the `Tab` widget is its 24 dp icon (`:610-618`,
    // `:199-214`); secondary defaults to tab size (`:2877`).
    use bevy_ui_material::components::navigation::Md3TabIndicatorSize;
    use bevy_ui_material::components::navigation::destinations::Md3TabSpec;

    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([
            Md3TabSpec::icon(Md3IconId::Home),
            Md3TabSpec::icon(Md3IconId::Star),
        ])
        .spawn(parent, theme)
    });
    app.update();

    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[0].0).expect("primary icon indicator");
    let node = app
        .world()
        .entity(indicator)
        .get::<Node>()
        .expect("primary icon indicator node");
    assert_eq!(node.width, Val::Px(24.0), "label size = the 24 dp icon");
    assert_eq!(node.height, Val::Px(6.0));
    assert_eq!(node.border_radius, BorderRadius::px(3.0, 3.0, 3.0, 3.0));
    assert_eq!(node.left, Val::Percent(50.0));
    assert_eq!(node.margin.left, Val::Px(-12.0));
    assert_eq!(node.bottom, Val::Px(-3.0));
    assert_eq!(
        app.world()
            .entity(indicator)
            .get::<bevy::ui::BackgroundColor>()
            .expect("selected icon indicator fill")
            .0,
        scheme.primary
    );
    let other = indicator_of(&app, items[1].0).expect("unselected icon indicator");
    assert_eq!(
        app.world()
            .entity(other)
            .get::<bevy::ui::BackgroundColor>()
            .expect("unselected icon indicator fill")
            .0,
        bevy::color::Color::NONE
    );

    // The indicator animates between icon tabs like between text tabs:
    // it starts on the outgoing tab's side and settles centred on the new
    // tab at the icon width.
    select_tab(&mut app, tabs, items[1].0);
    let mut start_left = None;
    for _ in 0..3 {
        app.update();
        start_left = indicator_left_px(
            &app,
            indicator_of(&app, items[1].0).expect("icon indicator"),
        );
        if start_left.is_some() {
            break;
        }
    }
    assert!(
        start_left.expect("sliding icon indicator") < 0.0,
        "the bar starts on the outgoing icon tab"
    );
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    let settled = indicator_of(&app, items[1].0).expect("settled icon indicator");
    let node = app
        .world()
        .entity(settled)
        .get::<Node>()
        .expect("settled icon indicator node");
    assert_eq!(node.left, Val::Percent(50.0));
    assert_eq!(node.width, Val::Px(24.0));

    // Secondary defaults to tab size: the 2 dp line over the whole
    // slot, square corners (`material/tabs.dart:2877`, `:610-629`).
    let secondary = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([
            Md3TabSpec::icon(Md3IconId::Home),
            Md3TabSpec::icon(Md3IconId::Star),
        ])
        .variant(Md3TabsVariant::Secondary)
        .spawn(parent, theme)
    });
    app.update();
    let secondary_items = tab_items(&mut app)
        .into_iter()
        .filter(|(entity, _)| {
            app.world()
                .get::<ChildOf>(*entity)
                .is_some_and(|parent| parent.parent() == secondary)
        })
        .collect::<Vec<_>>();
    let secondary_indicator =
        indicator_of(&app, secondary_items[0].0).expect("secondary icon indicator");
    let node = app
        .world()
        .entity(secondary_indicator)
        .get::<Node>()
        .expect("secondary icon indicator node");
    assert_eq!(node.left, Val::Px(0.0));
    assert_eq!(node.right, Val::Px(0.0));
    assert_eq!(node.width, Val::Auto);
    assert_eq!(node.height, Val::Px(2.0));
    assert_eq!(node.bottom, Val::Px(0.0));
    assert_eq!(
        app.world()
            .entity(secondary_indicator)
            .get::<bevy::ui::BackgroundColor>()
            .expect("selected secondary icon fill")
            .0,
        scheme.primary
    );

    // Explicit label size on a secondary icon strip narrows the line to
    // the icon width instead of the tab width.
    let secondary_label = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([
            Md3TabSpec::icon(Md3IconId::Home),
            Md3TabSpec::icon(Md3IconId::Star),
        ])
        .variant(Md3TabsVariant::Secondary)
        .indicator_size(Md3TabIndicatorSize::Label)
        .spawn(parent, theme)
    });
    app.update();
    app.update();
    let label_items = tab_items(&mut app)
        .into_iter()
        .filter(|(entity, _)| {
            app.world()
                .get::<ChildOf>(*entity)
                .is_some_and(|parent| parent.parent() == secondary_label)
        })
        .collect::<Vec<_>>();
    let label_indicator =
        indicator_of(&app, label_items[0].0).expect("secondary label-size icon indicator");
    let node = app
        .world()
        .entity(label_indicator)
        .get::<Node>()
        .expect("secondary label-size icon indicator node");
    assert_eq!(node.width, Val::Px(24.0), "label size = the 24 dp icon");
    assert_eq!(node.right, Val::Auto);
}

#[test]
fn tabs_icon_and_label_indicator_sits_on_the_strip_bottom_by_default() {
    use bevy_ui_material::components::navigation::destinations::Md3TabSpec;

    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([
            Md3TabSpec::icon_label(Md3IconId::Home, "Overview"),
            Md3TabSpec::icon_label(Md3IconId::Star, "Projects"),
        ])
        .spawn(parent, theme)
    });
    app.update();

    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[0].0).expect("icon-label indicator");
    let node = app
        .world()
        .entity(indicator)
        .get::<Node>()
        .expect("indicator");
    assert_eq!(node.position_type, PositionType::Absolute);
    // The gallery's 8 dp icon-and-label inset is explicit there; the
    // stock framework default is `0` (md-nav WP-12, re-audit NAV-09).
    assert_eq!(node.bottom, Val::Px(-3.0));
    assert_eq!(node.height, Val::Px(6.0));
    assert_eq!(node.width, Val::Px(24.0));
}

#[test]
fn tab_geometry_uses_measured_offsets_and_rtl_mirroring() {
    // Measured offsets: gaps between tabs are honoured instead of summed
    // widths, so the from-rect lands on the *measured* outgoing centre.
    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"]).spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    for ((entity, _), (width, left)) in
        items
            .iter()
            .zip([(120.0_f32, 110.0_f32), (200.0, 230.0), (80.0, 500.0)])
    {
        app.world_mut()
            .entity_mut(*entity)
            .get_mut::<ComputedNode>()
            .expect("tab layout node")
            .size = bevy::math::Vec2::new(width, 48.0);
        app.world_mut()
            .entity_mut(*entity)
            .insert(UiGlobalTransform::from_translation(bevy::math::Vec2::new(
                // The translation of a node is its center.
                left + width / 2.0,
                0.0,
            )));
    }
    app.world_mut()
        .entity_mut(tabs)
        .insert(UiGlobalTransform::from_translation(bevy::math::Vec2::new(
            100.0, 0.0,
        )));
    app.update();
    let indicator = indicator_of(&app, items[2].0).expect("tab 2 indicator");
    select_tab(&mut app, tabs, items[2].0);
    // Tab 0's measured centre is 10 + 60 = 70; tab 2's measured left is 400
    // (relative), so the bar starts at −330 dp — not the summed-width −260.
    assert_eq!(
        indicator_left_px(&app, indicator),
        Some(-330.0),
        "the slide starts from the measured outgoing rect"
    );

    // RTL: tab 0 sits at the right edge, so its centre relative to tab 2
    // (left edge) is mirrored to +225 dp with the 90 dp fallback widths.
    let mut app = test_app_with_keyboard();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"]).spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[2].0).expect("tab 2 indicator");
    select_tab(&mut app, tabs, items[2].0);
    assert_eq!(
        indicator_left_px(&app, indicator),
        Some(225.0),
        "RTL mirroring puts the outgoing centre to the right"
    );
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        app.world()
            .entity(indicator)
            .get::<Node>()
            .expect("settled indicator")
            .left,
        Val::Percent(50.0),
        "the RTL slide settles on the tab centre"
    );
}

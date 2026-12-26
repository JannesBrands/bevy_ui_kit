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
    // Without a measured label the bar is the centred 24 dp fallback with
    // 3 dp top corners.
    assert_eq!(node.width, Val::Px(24.0));
    assert_eq!(node.height, Val::Px(3.0));
    assert_eq!(node.border_radius, BorderRadius::px(3.0, 3.0, 0.0, 0.0));
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.left, Val::Percent(50.0));
    // Stock Flutter default (`indicatorPadding: EdgeInsets.zero`,
    // `material/tabs.dart:1021`): the bar sits on the strip's bottom
    // edge. The 12 dp inset is the Flutter *gallery's* explicit
    // `indicatorPadding`, not the framework default (md-nav WP-12,
    // re-audit NAV-09).
    assert_eq!(node.bottom, Val::Px(0.0));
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

    // Secondary tabs keep `TabBarIndicatorSize.tab`: a 2 dp line inset by the
    // tab's 16 dp content padding, also painted above the strip.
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
    assert_eq!(node.left, Val::Px(16.0));
    assert_eq!(node.right, Val::Px(16.0));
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
fn tabs_icon_only_strips_paint_no_active_indicator() {
    use bevy_ui_material::components::navigation::destinations::Md3TabSpec;

    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([
            Md3TabSpec::icon(Md3IconId::Home),
            Md3TabSpec::icon(Md3IconId::Star),
        ])
        .spawn(parent, theme)
    });
    app.update();

    let item = tab_items(&mut app)
        .into_iter()
        .find(|(entity, _)| {
            app.world()
                .get::<ChildOf>(*entity)
                .is_some_and(|parent| parent.parent() == tabs)
        })
        .expect("icon-only tab")
        .0;
    assert!(
        indicator_of(&app, item).is_none(),
        "the gallery's icon-only tabs use `BoxDecoration()` and paint no bar"
    );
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
    assert_eq!(node.bottom, Val::Px(0.0));
    assert_eq!(node.height, Val::Px(3.0));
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

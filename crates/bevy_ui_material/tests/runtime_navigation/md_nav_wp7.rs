//! md-nav WP-7 acceptance tests: indicator weight/bottom parameters,
//! label-size widths, divider, alignment modes, fractional pager
//! positioning, and label overflow. Flutter refs inline (`tabs.dart`).

use super::common::shared::{laid_out_rect, node};
use super::common::{
    children_of, install_test_font, spawn_ui, test_app_with_keyboard, test_app_with_ui, tick,
};
use super::helpers::fabricate;
use super::{finish_tab_indicator, indicator_of, label_node, select_tab, subtree, tab_items};

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::picking::Pickable;
use bevy::text::TextColor;
use bevy::ui::{ComputedStackIndex, IgnoreScroll, Overflow, PositionType, Val};

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::destinations::Md3TabSpec;
use bevy_ui_material::components::navigation::{
    Md3TabAlignment, Md3TabDivider, Md3TabIndicatorAnimation, Md3TabIndicatorSize, Md3Tabs,
    Md3TabsState, Md3TabsVariant,
};
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::foundations::theme::ThemeBackgroundColor;

#[test]
fn wp7_strip_height_is_content_plus_raw_indicator_weight() {
    // Flutter `TabBar.preferredSize` = tab content height + *raw*
    // `indicatorWeight` (default 2): 46 + 2 = 48 for text tabs regardless
    // of variant (`material/tabs.dart:30`, `:1020`, `:1516`). The painted
    // primary bar (3 dp) is a separate effective value and must not be
    // added on top of the already-inclusive 48.
    let mut app = test_app_with_keyboard();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"]).spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        node(&app, strip).height,
        Val::Px(48.0),
        "46 + raw 2 (primary)"
    );

    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"])
            .variant(Md3TabsVariant::Secondary)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        node(&app, strip).height,
        Val::Px(48.0),
        "46 + raw 2 (secondary)"
    );

    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"])
            .indicator_weight_dp(5.0)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(node(&app, strip).height, Val::Px(51.0), "46 + configured 5");

    // Icon-and-label content is 72 dp (`_kTextAndIconTabHeight`), so the
    // default strip is 74, while the Flutter gallery's explicit
    // `Tab(height: 48/72)` + `indicatorWeight: 0` nets 48/72.
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([
            Md3TabSpec::icon_label(Md3IconId::Home, "A"),
            Md3TabSpec::icon_label(Md3IconId::Star, "B"),
        ])
        .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        node(&app, strip).height,
        Val::Px(74.0),
        "72 + raw 2 default"
    );

    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"])
            .tab_height_dp(48.0)
            .indicator_weight_dp(0.0)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        node(&app, strip).height,
        Val::Px(48.0),
        "gallery Tab(height: 48) + weight 0"
    );

    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([
            Md3TabSpec::icon_label(Md3IconId::Home, "A"),
            Md3TabSpec::icon_label(Md3IconId::Star, "B"),
        ])
        .tab_height_dp(72.0)
        .indicator_weight_dp(0.0)
        .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        node(&app, strip).height,
        Val::Px(72.0),
        "gallery Tab(height: 72) + weight 0"
    );
}

#[test]
fn wp7_zero_raw_weight_keeps_painted_variant_bar() {
    // Flutter gallery strips pass `indicatorWeight: 0` with a custom
    // indicator: the layout contribution is 0, but the painted primary
    // bar stays 3 dp (`navigation.dart` `_PrimaryTabIndicatorPainter`).
    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"])
            .indicator_weight_dp(0.0)
            .spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[0].0).expect("indicator");
    // Painted 3 dp bar with 3 dp top corners; node is the pill half
    // (height `weight + radius` = 6, see `tab_custom::spawn_tab`).
    assert_eq!(node(&app, indicator).height, Val::Px(6.0));
}

#[test]
fn wp7_indicator_weight_and_bottom_are_parametrised() {
    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"])
            .indicator_weight_dp(5.0)
            .indicator_bottom_dp(4.0)
            .spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[0].0).expect("indicator");
    let indicator_node = node(&app, indicator);
    assert_eq!(indicator_node.height, Val::Px(5.0));
    assert_eq!(indicator_node.bottom, Val::Px(4.0));
}

#[test]
fn wp7_divider_is_bottom_outline_variant_line() {
    let mut app = test_app_with_keyboard();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"]).spawn(parent, theme)
    });
    app.update();
    let divider = subtree(&app, strip)
        .into_iter()
        .find(|entity| app.world().entity(*entity).get::<Md3TabDivider>().is_some())
        .expect("divider");
    let divider_node = node(&app, divider);
    assert_eq!(divider_node.height, Val::Px(1.0));
    assert_eq!(divider_node.bottom, Val::Px(0.0));
    assert_eq!(divider_node.position_type, PositionType::Absolute);
    assert_eq!(
        app.world()
            .entity(divider)
            .get::<ThemeBackgroundColor>()
            .expect("divider token")
            .0,
        SemanticToken::OutlineVariant
    );

    // Scrollable: divider is the last child of the strip root.
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C", "D"])
            .scrollable(true)
            .spawn(parent, theme)
    });
    app.update();
    let last = *children_of(&app, strip).last().expect("last child");
    assert!(
        app.world().entity(last).get::<Md3TabDivider>().is_some(),
        "divider spawned last in scrollable strips"
    );
    assert!(
        app.world()
            .get::<IgnoreScroll>(last)
            .is_some_and(|ignore| ignore.x),
        "the divider stays in place while the tabs scroll"
    );

    // Height 0 removes it.
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"])
            .divider_height_dp(0.0)
            .spawn(parent, theme)
    });
    app.update();
    assert!(
        subtree(&app, strip).iter().all(|entity| app
            .world()
            .entity(*entity)
            .get::<Md3TabDivider>()
            .is_none())
    );
}

/// `Tab` centres its content in 46 dp (72 dp with icon and label) and the
/// strip adds only the indicator weight below (`material/tabs.dart` ›
/// `Tab.build`, `TabBar.build`).
#[test]
fn tab_labels_sit_where_flutter_puts_them() {
    for (spec, expected) in [
        (Md3TabSpec::label("A"), 23.0),
        // 24 dp icon, 2 dp margin and 20 dp label, centred in 72 dp.
        (Md3TabSpec::icon_label(Md3IconId::Home, "A"), 49.0),
    ] {
        let mut app = test_app_with_ui();
        install_test_font(&mut app);
        // An icon only has a size with a font. Which one the glyph comes from
        // does not matter for the layout.
        let font = app
            .world()
            .resource::<bevy_ui_material::Md3TextFontOverride>()
            .0
            .clone();
        app.insert_resource(bevy_ui_material::Md3IconFontOverride::new(font));
        let strip = spawn_ui(&mut app, |parent, theme| {
            Md3Tabs::from_specs([spec]).spawn(parent, theme)
        });
        for _ in 0..4 {
            app.update();
        }
        let tab = tab_items(&mut app)[0].0;
        let label = laid_out_rect(&app, label_node(&app, tab).expect("label"));
        let centre = label.center().y - laid_out_rect(&app, strip).min.y;
        assert!(
            (centre - expected).abs() <= 0.5,
            "label centre at {centre} dp, expected {expected}"
        );
    }
}

/// Flutter paints the divider first and the indicator over it
/// (`material/tabs.dart` › `_IndicatorPainter.paint`).
#[test]
fn the_indicator_covers_the_divider() {
    let mut app = test_app_with_ui();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"]).spawn(parent, theme)
    });
    app.update();
    app.update();
    let first_tab = tab_items(&mut app)[0].0;
    let stack = |entity: Entity| {
        app.world()
            .get::<ComputedStackIndex>(entity)
            .expect("layout")
            .0
    };
    let divider = subtree(&app, strip)
        .into_iter()
        .find(|entity| app.world().get::<Md3TabDivider>(*entity).is_some())
        .expect("divider");
    let indicator = indicator_of(&app, first_tab).expect("indicator");
    assert!(stack(strip) < stack(divider));
    assert!(stack(divider) < stack(indicator));
}

/// First content-row child of a strip: the spacer or first tab,
/// descending through the scrollable content wrapper when present.
fn first_content_child(app: &bevy::app::App, strip: Entity) -> Entity {
    let first = children_of(app, strip)[0];
    if app
        .world()
        .entity(first)
        .contains::<bevy_ui_material::components::navigation::Md3TabItem>()
    {
        first
    } else {
        children_of(app, first)[0]
    }
}

#[test]
fn wp7_start_offset_spacer_and_center_alignment() {
    let mut app = test_app_with_keyboard();
    // Scrollable default: StartOffset spacer of exactly 52 dp first.
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"])
            .scrollable(true)
            .spawn(parent, theme)
    });
    app.update();
    let first = first_content_child(&app, strip);
    assert_eq!(
        node(&app, first).width,
        Val::Px(52.0),
        "Flutter startOffset 52 dp"
    );
    let items = tab_items(&mut app);
    assert_ne!(first, items[0].0);

    // Explicit Fill removes the spacer.
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"])
            .scrollable(true)
            .tab_alignment(Md3TabAlignment::Fill)
            .spawn(parent, theme)
    });
    app.update();
    let first = first_content_child(&app, strip);
    assert!(
        app.world()
            .entity(first)
            .get::<bevy_ui_material::components::navigation::Md3TabItem>()
            .is_some(),
        "Fill alignment places the first tab at the strip start (no spacer)"
    );

    // Explicit Start (Flutter `TabAlignment.start`, the Md3 gallery's
    // scrollable choice) also places the first tab at the strip start:
    // no 52 dp spacer, unlike the StartOffset default.
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"])
            .scrollable(true)
            .tab_alignment(Md3TabAlignment::Start)
            .spawn(parent, theme)
    });
    app.update();
    let first = first_content_child(&app, strip);
    assert!(
        app.world()
            .entity(first)
            .get::<bevy_ui_material::components::navigation::Md3TabItem>()
            .is_some(),
        "Start alignment places the first tab at the strip start (no spacer)"
    );

    // Center: fixed strip justifies center and tabs shrink-wrap.
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"])
            .tab_alignment(Md3TabAlignment::Center)
            .spawn(parent, theme)
    });
    app.update();
    assert_eq!(
        node(&app, strip).justify_content,
        bevy::ui::JustifyContent::Center
    );
    let last_tab = children_of(&app, strip)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<bevy_ui_material::components::navigation::Md3TabItem>()
                .is_some()
        })
        .expect("tab in strip");
    assert_eq!(node(&app, last_tab).flex_grow, 0.0);
}

#[test]
fn wp7_label_size_indicator_uses_measured_label_widths() {
    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "Longlabel"])
            .indicator_size(Md3TabIndicatorSize::Label)
            .spawn(parent, theme)
    });
    app.update();
    fabricate(&mut app, tabs, &[200.0, 200.0], &[30.0, 80.0]);
    app.update();

    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[1].0).expect("indicator");
    select_tab(&mut app, tabs, items[1].0);
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        node(&app, indicator).width,
        Val::Px(80.0),
        "long label settles at its measured width"
    );

    select_tab(&mut app, tabs, items[0].0);
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    let short_indicator = indicator_of(&app, items[0].0).expect("indicator");
    assert_eq!(
        node(&app, short_indicator).width,
        Val::Px(30.0),
        "short label settles narrower"
    );
}

#[test]
fn wp7_fractional_value_places_indicator_between_tabs() {
    let mut app = test_app_with_keyboard();
    // Explicit tab size keeps the linear effect this test pins, with
    // the bar spanning the whole 120 dp tab slot (`material/tabs.dart:610-629`);
    // the unset primary default is label size + elastic (md-nav WP-1).
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"])
            .indicator_size(Md3TabIndicatorSize::Tab)
            .spawn(parent, theme)
    });
    app.update();
    fabricate(&mut app, tabs, &[120.0, 120.0, 120.0], &[40.0, 40.0, 40.0]);
    app.update();

    app.world_mut()
        .entity_mut(tabs)
        .get_mut::<Md3TabsState>()
        .expect("tabs state")
        .fractional_value = Some(1.5);
    app.update();
    app.update();

    let items = tab_items(&mut app);
    // Rounded tab (2) carries the selected indicator, centred between
    // tabs 1 and 2: slide geometry places its left at the host origin.
    let indicator = indicator_of(&app, items[2].0).expect("indicator");
    let indicator_node = node(&app, indicator);
    assert_eq!(indicator_node.width, Val::Px(120.0));
    assert_eq!(
        indicator_node.left,
        Val::Px(0.0),
        "midway between tabs 1 and 2"
    );

    // Labels 1 and 2 blend to the same colour at the midpoint.
    let scheme = app
        .world()
        .resource::<bevy_ui_material::Md3Theme>()
        .color_scheme();
    let color_of = |app: &bevy::app::App, item: Entity| {
        let label = label_node(app, item).expect("label");
        app.world()
            .entity(label)
            .get::<TextColor>()
            .expect("label colour")
            .0
    };
    let c1 = color_of(&app, items[1].0);
    let c2 = color_of(&app, items[2].0);
    let c0 = color_of(&app, items[0].0);
    assert_eq!(c1, c2, "adjacent labels blend equally at 1.5");
    assert_ne!(c1, c0);
    assert_ne!(c1, scheme.primary);

    // select() clears the fractional value.
    let mut entity_mut = app.world_mut().entity_mut(tabs);
    let mut state = entity_mut.get_mut::<Md3TabsState>().expect("state");
    // Index 0 is already selected, so select reports no change — but it
    // still clears the fractional pager value.
    let _ = state.select(0);
    assert_eq!(state.fractional_value, None);
}

#[test]
fn wp7_fractional_elastic_stretches_between_tabs() {
    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"])
            .indicator_animation(Md3TabIndicatorAnimation::Elastic)
            .spawn(parent, theme)
    });
    app.update();
    fabricate(&mut app, tabs, &[120.0, 120.0, 120.0], &[40.0, 40.0, 40.0]);
    app.update();
    app.world_mut()
        .entity_mut(tabs)
        .get_mut::<Md3TabsState>()
        .expect("tabs state")
        .fractional_value = Some(1.25);
    app.update();
    app.update();
    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[1].0).expect("indicator");
    // Elastic at 0.25 stretches well past the resting 24 dp width.
    match node(&app, indicator).width {
        Val::Px(width) => assert!(width > 40.0, "elastic stretch, got {width}"),
        other => panic!("expected px width, got {other:?}"),
    }
    let _ = Overflow::clip();
}

/// A tap-initiated elastic jump over two tabs stretches directly
/// between the endpoint rects (`_IndicatorPainter._applyElasticEffect`,
/// `indexIsChanging` branch), never piecewise through the middle tab:
/// at 100 ms of the 300 ms `Curves.ease` the progress is
/// `ease(1/3) = 0.5759`, so with 40 dp labels on 120 dp tabs the
/// 0 -> 2 indicator spans from `40 + 240*accelerate(0.5759)` to
/// `80 + 240*decelerate(0.5759)` (about 137 dp wide), where the
/// piecewise path would only cover about 61 dp around the middle tab.
#[test]
fn elastic_tap_stretches_directly_over_two_tabs() {
    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"]).spawn(parent, theme)
    });
    app.update();
    fabricate(&mut app, tabs, &[120.0, 120.0, 120.0], &[40.0, 40.0, 40.0]);
    app.update();
    app.update();

    // The slot must not clip its indicator child: Flutter paints the
    // indicator on the whole strip, so mid-slide it escapes the
    // destination slot. The content child clips long labels instead.
    let items = tab_items(&mut app);
    assert_eq!(
        node(&app, items[2].0).overflow,
        Overflow::visible(),
        "the destination slot does not clip the sliding indicator"
    );
    let content = children_of(&app, items[2].0)[0];
    assert_eq!(
        node(&app, content).overflow,
        Overflow::clip(),
        "the content child clips long labels at the slot inner edge"
    );
    // A pickable label would block the slot's hover at glyph pixels
    // (nodes without `Pickable` block lower entities), starving the
    // slot's hover state layer of real mouse hover.
    let label = label_node(&app, items[2].0).expect("label");
    assert_eq!(
        app.world().entity(label).get::<Pickable>(),
        Some(&Pickable::IGNORE),
        "the label text does not block the slot's picking"
    );

    select_tab(&mut app, tabs, items[2].0);
    app.update();
    tick(&mut app, Duration::from_millis(100));
    let indicator = indicator_of(&app, items[2].0).expect("indicator");
    let inode = node(&app, indicator);
    match inode.width {
        Val::Px(width) => assert!(
            (width - 137.0).abs() < 2.0,
            "forward two-tab stretch at 100 ms, got {width}"
        ),
        other => panic!("expected px width, got {other:?}"),
    }
    match inode.left {
        Val::Px(left) => assert!(
            (left + 40.0).abs() < 2.0,
            "indicator centre sits 40 dp left of the destination tab, got {left}"
        ),
        other => panic!("expected px left, got {other:?}"),
    }

    // Backward over two tabs mirrors the edges.
    finish_tab_indicator(&mut app);
    select_tab(&mut app, tabs, items[0].0);
    app.update();
    tick(&mut app, Duration::from_millis(100));
    let indicator = indicator_of(&app, items[0].0).expect("indicator");
    let inode = node(&app, indicator);
    match inode.width {
        Val::Px(width) => assert!(
            (width - 137.0).abs() < 2.0,
            "backward two-tab stretch at 100 ms, got {width}"
        ),
        other => panic!("expected px width, got {other:?}"),
    }
    match inode.left {
        Val::Px(left) => assert!(
            (left - 160.0).abs() < 2.0,
            "indicator centre sits 160 dp right of the first tab, got {left}"
        ),
        other => panic!("expected px left, got {other:?}"),
    }
}

/// The indicator of the first tab has the width of its label from the start,
/// not only after a selection (`material/tabs.dart` › `_IndicatorPainter`
/// measures on every layout).
#[test]
fn the_resting_indicator_takes_the_label_width_after_layout() {
    let mut app = test_app_with_ui();
    install_test_font(&mut app);
    let _ = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Longer", "B"]).spawn(parent, theme)
    });
    for _ in 0..4 {
        app.update();
    }
    let tab = tab_items(&mut app)[0].0;
    let label = laid_out_rect(&app, label_node(&app, tab).expect("label"));
    let indicator = laid_out_rect(&app, indicator_of(&app, tab).expect("indicator"));
    assert!(label.width() > 40.0, "the label is measured");
    assert!(
        (indicator.width() - label.width()).abs() <= 1.0,
        "indicator {} dp, label {} dp",
        indicator.width(),
        label.width()
    );
}

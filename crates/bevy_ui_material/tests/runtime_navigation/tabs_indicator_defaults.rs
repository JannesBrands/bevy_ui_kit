//! md-nav WP-1 acceptance tests (NAV-01/NAV-02): Flutter's primary tab
//! defaults — label indicator size with elastic animation and a painted
//! weight of `max(configured, 3)`, rounded top corners only for
//! label-size primary indicators — plus the explicit tab-size migration
//! path. Flutter refs inline (`material/tabs.dart`).

use super::common::{spawn_ui, test_app_with_keyboard, tick};
use super::{finish_tab_indicator, indicator_of, label_node, select_tab, tab_items};

use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::ui::{BorderRadius, ComputedNode, UiGlobalTransform, Val};

use bevy_ui_material::components::navigation::{
    Md3TabIndicatorAnimation, Md3TabIndicatorSize, Md3Tabs, Md3TabsStyle, Md3TabsVariant,
};

fn style(
    size: Option<Md3TabIndicatorSize>,
    weight_dp: Option<f32>,
    animation: Option<Md3TabIndicatorAnimation>,
) -> Md3TabsStyle {
    Md3TabsStyle {
        indicator_size: size,
        indicator_weight_dp: weight_dp,
        indicator_animation: animation,
        ..Default::default()
    }
}

#[test]
fn wp1_resolved_indicator_size_matrix() {
    // Flutter defaults: primary `indicatorSize: label`
    // (`_TabsPrimaryDefaultsM3`, `material/tabs.dart:2798`), secondary
    // `indicatorSize: tab` (`_TabsSecondaryDefaultsM3`, `:2877`).
    // An explicit size wins for both variants.
    let unset = style(None, None, None);
    assert_eq!(
        unset.resolved_indicator_size(Md3TabsVariant::Primary),
        Md3TabIndicatorSize::Label
    );
    assert_eq!(
        unset.resolved_indicator_size(Md3TabsVariant::Secondary),
        Md3TabIndicatorSize::Tab
    );
    for variant in Md3TabsVariant::ALL {
        for size in Md3TabIndicatorSize::ALL {
            assert_eq!(
                style(Some(size), None, None).resolved_indicator_size(variant),
                size,
                "explicit size wins for {variant:?}"
            );
        }
    }
}

#[test]
fn wp1_resolved_indicator_animation_matrix() {
    // Flutter's size-based default (`material/tabs.dart:1706-1709`):
    // label → elastic, tab → linear. With no explicit size the variant
    // default size decides, so unset primary animates elastically and
    // unset secondary linearly. An explicit animation wins over size.
    let unset = style(None, None, None);
    assert_eq!(
        unset.resolved_indicator_animation(Md3TabsVariant::Primary),
        Md3TabIndicatorAnimation::Elastic
    );
    assert_eq!(
        unset.resolved_indicator_animation(Md3TabsVariant::Secondary),
        Md3TabIndicatorAnimation::Linear
    );
    for variant in Md3TabsVariant::ALL {
        assert_eq!(
            style(Some(Md3TabIndicatorSize::Label), None, None)
                .resolved_indicator_animation(variant),
            Md3TabIndicatorAnimation::Elastic,
            "label size is elastic for {variant:?}"
        );
        assert_eq!(
            style(Some(Md3TabIndicatorSize::Tab), None, None).resolved_indicator_animation(variant),
            Md3TabIndicatorAnimation::Linear,
            "tab size is linear for {variant:?}"
        );
        for animation in Md3TabIndicatorAnimation::ALL {
            assert_eq!(
                style(None, None, Some(animation)).resolved_indicator_animation(variant),
                animation,
                "explicit animation wins for {variant:?}"
            );
            assert_eq!(
                style(Some(Md3TabIndicatorSize::Tab), None, Some(animation))
                    .resolved_indicator_animation(variant),
                animation,
                "explicit animation beats tab size for {variant:?}"
            );
        }
    }
}

#[test]
fn wp1_resolved_indicator_weight_matrix() {
    // Flutter: painted weight = `max(indicatorWeight, default)` with the
    // raw weight defaulting to 2 (`material/tabs.dart:1020`, `:1619-1624`);
    // the default is 3 for label-size primary and 2 otherwise
    // (`:2862-2867`, `:2941`). Unset weight therefore paints 3 for
    // default primary strips (label size), not the old variant height.
    let cases: [(
        Md3TabsVariant,
        Option<Md3TabIndicatorSize>,
        Option<f32>,
        f32,
    ); 12] = [
        (Md3TabsVariant::Primary, None, None, 3.0),
        (Md3TabsVariant::Primary, None, Some(0.0), 3.0),
        (Md3TabsVariant::Primary, None, Some(1.0), 3.0),
        (Md3TabsVariant::Primary, None, Some(5.0), 5.0),
        (
            Md3TabsVariant::Primary,
            Some(Md3TabIndicatorSize::Tab),
            None,
            2.0,
        ),
        (
            Md3TabsVariant::Primary,
            Some(Md3TabIndicatorSize::Tab),
            Some(0.0),
            2.0,
        ),
        (
            Md3TabsVariant::Primary,
            Some(Md3TabIndicatorSize::Tab),
            Some(1.0),
            2.0,
        ),
        (
            Md3TabsVariant::Primary,
            Some(Md3TabIndicatorSize::Tab),
            Some(5.0),
            5.0,
        ),
        (
            Md3TabsVariant::Primary,
            Some(Md3TabIndicatorSize::Label),
            None,
            3.0,
        ),
        (Md3TabsVariant::Secondary, None, None, 2.0),
        (Md3TabsVariant::Secondary, None, Some(0.0), 2.0),
        (
            Md3TabsVariant::Secondary,
            Some(Md3TabIndicatorSize::Label),
            Some(5.0),
            5.0,
        ),
    ];
    for (variant, size, weight, expected) in cases {
        assert_eq!(
            style(size, weight, None).resolved_indicator_weight(variant),
            expected,
            "{variant:?} size {size:?} raw weight {weight:?}"
        );
    }
}

#[test]
fn wp1_resolved_indicator_radius_matrix() {
    // Only label-size primary indicators round their top corners, with
    // the effective painted weight as radius
    // (`material/tabs.dart:1625-1635`). Secondary label size and every
    // tab-size geometry stay square.
    let unset = style(None, None, None);
    assert_eq!(
        unset.resolved_indicator_radius_dp(Md3TabsVariant::Primary),
        3.0
    );
    assert_eq!(
        unset.resolved_indicator_radius_dp(Md3TabsVariant::Secondary),
        0.0
    );
    assert_eq!(
        style(Some(Md3TabIndicatorSize::Label), Some(5.0), None)
            .resolved_indicator_radius_dp(Md3TabsVariant::Primary),
        5.0,
        "radius follows the effective weight"
    );
    assert_eq!(
        style(Some(Md3TabIndicatorSize::Label), None, None)
            .resolved_indicator_radius_dp(Md3TabsVariant::Secondary),
        0.0
    );
    assert_eq!(
        style(Some(Md3TabIndicatorSize::Tab), None, None)
            .resolved_indicator_radius_dp(Md3TabsVariant::Primary),
        0.0
    );
}

/// Fabricates measured tab/label sizes like the WP-7 geometry tests.
fn fabricate(app: &mut bevy::app::App, tabs: Entity, tab_widths: &[f32], label_widths: &[f32]) {
    let items = tab_items(app);
    let mut x = 100.0;
    for (position, (entity, _)) in items.iter().enumerate() {
        app.world_mut()
            .entity_mut(*entity)
            .get_mut::<ComputedNode>()
            .expect("tab layout node")
            .size = bevy::math::Vec2::new(tab_widths[position], 48.0);
        app.world_mut()
            .entity_mut(*entity)
            .insert(UiGlobalTransform::from_translation(bevy::math::Vec2::new(
                x, 0.0,
            )));
        x += tab_widths[position];
        if let Some(label) = label_node(app, *entity) {
            app.world_mut()
                .entity_mut(label)
                .get_mut::<ComputedNode>()
                .expect("label layout node")
                .size = bevy::math::Vec2::new(label_widths[position], 16.0);
        }
    }
    app.world_mut()
        .entity_mut(tabs)
        .insert(UiGlobalTransform::from_translation(bevy::math::Vec2::new(
            100.0, 0.0,
        )));
}

fn node(app: &bevy::app::App, entity: Entity) -> Node {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .clone()
}

#[test]
fn wp1_default_primary_indicator_takes_measured_label_width() {
    // NAV-01 integration: a default (no explicit size) primary strip
    // must not cap the indicator at the old 24 dp bar — a long label
    // gets a label-width indicator at the 3 dp label weight with
    // rounded top corners (`material/tabs.dart:610-618`, `:1625-1635`,
    // `:2798`, `:2862-2867`).
    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "Longlabel"]).spawn(parent, theme)
    });
    app.update();
    fabricate(&mut app, tabs, &[200.0, 200.0], &[12.0, 80.0]);
    app.update();

    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[1].0).expect("indicator");
    select_tab(&mut app, tabs, items[1].0);
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    let settled = node(&app, indicator);
    assert_eq!(
        settled.width,
        Val::Px(80.0),
        "long label settles at its measured width, not 24 dp"
    );
    assert_eq!(settled.height, Val::Px(3.0));
    assert_eq!(settled.border_radius, BorderRadius::px(3.0, 3.0, 0.0, 0.0));

    // The short label trims below 24 dp: the 24 dp figure is only the
    // unmeasured-label fallback, not a floor for measured labels.
    select_tab(&mut app, tabs, items[0].0);
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    let short_indicator = indicator_of(&app, items[0].0).expect("indicator");
    assert_eq!(node(&app, short_indicator).width, Val::Px(12.0));
}

#[test]
fn wp1_explicit_tab_size_restores_centred_24dp_primary_bar() {
    // Migration path (NAV-01/02): explicit tab size restores the centred
    // 24 dp bar, now at Flutter's tab-size weight of 2 dp and square
    // corners (`material/tabs.dart:1625-1635`, `:2862-2867`).
    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "Longlabel"])
            .indicator_size(Md3TabIndicatorSize::Tab)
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
    let settled = node(&app, indicator);
    assert_eq!(settled.width, Val::Px(24.0));
    assert_eq!(settled.height, Val::Px(2.0));
    assert_eq!(settled.border_radius, BorderRadius::px(0.0, 0.0, 0.0, 0.0));
}

#[test]
fn wp1_spawn_geometry_follows_resolved_weight_and_radius() {
    // At spawn the label is unmeasured, so every primary geometry starts
    // at the 24 dp fallback width; height and corner radius already
    // follow the resolved (variant, size, raw weight) matrix. A raw
    // weight of 0 (the gallery's layout value) still paints the
    // effective default.
    let mut app = test_app_with_keyboard();
    let cases: [(Md3TabsVariant, Option<f32>, f32, f32); 3] = [
        // (variant, raw weight, painted height, top radius)
        (Md3TabsVariant::Primary, None, 3.0, 3.0),
        (Md3TabsVariant::Primary, Some(0.0), 3.0, 3.0),
        (Md3TabsVariant::Primary, Some(5.0), 5.0, 5.0),
    ];
    for (variant, weight, expected_height, expected_radius) in cases {
        let strip = spawn_ui(&mut app, |parent, theme| {
            let mut builder = Md3Tabs::new(["A", "B"]).variant(variant);
            if let Some(weight) = weight {
                builder = builder.indicator_weight_dp(weight);
            }
            builder.spawn(parent, theme)
        });
        app.update();
        let items: Vec<_> = tab_items(&mut app)
            .into_iter()
            .filter(|(entity, _)| {
                app.world()
                    .get::<bevy::ecs::hierarchy::ChildOf>(*entity)
                    .is_some_and(|parent| parent.parent() == strip)
            })
            .collect();
        let indicator = indicator_of(&app, items[0].0).expect("indicator");
        let spawned = node(&app, indicator);
        assert_eq!(spawned.height, Val::Px(expected_height));
        assert_eq!(
            spawned.border_radius,
            BorderRadius::px(expected_radius, expected_radius, 0.0, 0.0)
        );
    }

    // Secondary default is unchanged: tab-width line inset by 16 dp,
    // 2 dp thick, square corners.
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B"])
            .variant(Md3TabsVariant::Secondary)
            .spawn(parent, theme)
    });
    app.update();
    let items: Vec<_> = tab_items(&mut app)
        .into_iter()
        .filter(|(entity, _)| {
            app.world()
                .get::<bevy::ecs::hierarchy::ChildOf>(*entity)
                .is_some_and(|parent| parent.parent() == strip)
        })
        .collect();
    let indicator = indicator_of(&app, items[0].0).expect("secondary indicator");
    let spawned = node(&app, indicator);
    assert_eq!(spawned.left, Val::Px(16.0));
    assert_eq!(spawned.right, Val::Px(16.0));
    assert_eq!(spawned.width, Val::Auto);
    assert_eq!(spawned.height, Val::Px(2.0));
    // Square corners: the layout pass normalises a zero radius to
    // `Px(0)` horizontally, so compare the x radii.
    assert_eq!(spawned.border_radius.top_left.x, Val::Px(0.0));
    assert_eq!(spawned.border_radius.top_right.x, Val::Px(0.0));
}

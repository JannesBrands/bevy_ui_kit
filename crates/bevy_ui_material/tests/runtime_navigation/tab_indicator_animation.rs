use super::common::shared::seed_rect;
use super::common::shared::text_color;
use super::common::{pointer, settle, spawn_ui, test_app_with_keyboard, tick};

use super::{
    finish_tab_indicator, indicator_left_px, indicator_of, observe_selection, select_tab,
    selected_indicator_count, tab_items, text_entity,
};

use bevy::app::App;
use bevy::color::Color;
use std::time::Duration;

use bevy::ecs::entity::Entity;

use bevy::picking::events::PointerDrag;

use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;

use bevy::time::TimeUpdateStrategy;
use bevy::ui::{BackgroundColor, ComputedNode, Val};

use bevy::ui_widgets::ValueChange;

use bevy_ui_material::components::navigation::{
    Md3TabIndicatorAnimation, Md3TabIndicatorSize, Md3Tabs, Md3TabsVariant,
};

use bevy_ui_material::core::layout::Md3ScrollViewport;

use bevy_ui_material::foundations::theme::Md3Theme;

#[test]
fn tab_indicator_slides_physically_from_the_old_tab_to_the_new_one() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    // Explicit tab size: Flutter's size-based default keeps this strip on
    // the linear effect, and the bar spans the whole tab slot
    // (`material/tabs.dart:1706-1709`, `:610-629`); the unset primary
    // default is label size + elastic (md-nav WP-1).
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"])
            .indicator_size(Md3TabIndicatorSize::Tab)
            .spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let indicators: Vec<Entity> = items
        .iter()
        .map(|(entity, _)| indicator_of(&app, *entity).expect("tab indicator"))
        .collect();
    let old_label = text_entity(&mut app, "Overview");
    let new_label = text_entity(&mut app, "Planning");
    assert_eq!(text_color(&app, old_label), scheme.primary);
    assert_eq!(text_color(&app, new_label), scheme.on_surface_variant);

    let selections = observe_selection(&mut app, tabs);

    // Flutter's `TabController` starts the active indicator at the outgoing
    // tab and lerps its rect to the incoming one (`material/tabs.dart` ›
    // `_IndicatorPainter._applyLinearEffect`). Headless tabs fall back to the
    // 90 dp Material minimum, so tab 0's centre is 135 dp left of tab 2.
    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: tabs,
        value: Some(items[2].0),
        is_final: true,
    });
    settle(&mut app);
    // Bounded capture of the from-rect: the slide geometry is applied by the
    // advance system over the first zero-dt frames, so record the first
    // pixel position instead of pinning the exact tab-0 centre in one frame.
    let mut start_left = None;
    for _ in 0..3 {
        app.update();
        start_left = indicator_left_px(&app, indicators[2]);
        if start_left.is_some() {
            break;
        }
    }
    let start_left = start_left.expect("sliding indicator starts in pixels");
    assert!(
        start_left < 0.0,
        "the bar starts on the outgoing tab's side, got {start_left}"
    );
    let node = app
        .world()
        .entity(indicators[2])
        .get::<Node>()
        .expect("sliding indicator");
    let Val::Px(start_width) = node.width else {
        panic!("a sliding indicator has a pixel width");
    };
    assert!(
        start_width > 24.0,
        "tab size spans the slot, got {start_width}"
    );
    assert_eq!(node.margin.left, Val::Px(-start_width * 0.5));
    assert_eq!(
        app.world()
            .entity(indicators[0])
            .get::<BackgroundColor>()
            .expect("old indicator")
            .0,
        Color::NONE,
        "only the sliding bar is painted"
    );
    assert_eq!(
        app.world()
            .entity(indicators[2])
            .get::<BackgroundColor>()
            .expect("new indicator")
            .0,
        scheme.primary
    );
    assert_eq!(selected_indicator_count(&mut app), 1);
    // Flutter lerps the label colour with the same controller animation.
    assert_eq!(text_color(&app, old_label), scheme.primary);
    assert_eq!(text_color(&app, new_label), scheme.on_surface_variant);

    tick(&mut app, Duration::from_millis(150));
    let node = app
        .world()
        .entity(indicators[2])
        .get::<Node>()
        .expect("sliding indicator");
    let Val::Px(mid_left) = node.left else {
        panic!("a sliding indicator is positioned in pixels");
    };
    // One shared `Curves.ease` progress drives rect, labels, and scroll.
    // At 150 ms (half the controller) the eased progress is past halfway, so
    // the bar has moved from its start toward the incoming tab without yet
    // settling on it; the exact `Percent(50.0)` endpoint is asserted below.
    assert!(
        mid_left > start_left && mid_left > start_left * 0.5,
        "the bar eases past halfway at 150 ms, start {start_left} mid {mid_left}"
    );
    assert_eq!(node.width, Val::Px(start_width));
    let old_mid = text_color(&app, old_label);
    let new_mid = text_color(&app, new_label);
    assert_ne!(
        old_mid, scheme.primary,
        "the old label is mid-blend at 150 ms, not yet faded out"
    );
    assert_ne!(
        old_mid, scheme.on_surface_variant,
        "the old label is mid-blend at 150 ms, not yet settled"
    );
    assert_ne!(
        new_mid, scheme.primary,
        "the new label is mid-blend at 150 ms, not yet settled"
    );
    assert_ne!(
        new_mid, scheme.on_surface_variant,
        "the new label is mid-blend at 150 ms, not yet faded in"
    );

    // 150 ms + 200 ms reaches the end of the 300 ms controller.
    tick(&mut app, Duration::from_millis(200));
    let node = app
        .world()
        .entity(indicators[2])
        .get::<Node>()
        .expect("settled indicator");
    assert_eq!(
        node.left,
        Val::Percent(50.0),
        "the settled bar returns to the tab centre"
    );
    assert_eq!(node.margin.left, Val::Px(-start_width * 0.5));
    assert_eq!(node.width, Val::Px(start_width));
    assert_eq!(text_color(&app, old_label), scheme.on_surface_variant);
    assert_eq!(text_color(&app, new_label), scheme.primary);
    assert_eq!(*selections.lock().expect("selection log"), vec![2]);
    assert_eq!(selected_indicator_count(&mut app), 1);

    // Idle frames never restart the motion.
    for _ in 0..5 {
        tick(&mut app, Duration::from_millis(16));
    }
    assert_eq!(
        app.world()
            .entity(indicators[2])
            .get::<Node>()
            .expect("idle indicator")
            .left,
        Val::Percent(50.0)
    );
}

#[test]
fn secondary_tab_indicator_interpolates_position_and_width() {
    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["All", "Active", "Archive"])
            .variant(Md3TabsVariant::Secondary)
            .spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    // Give the tabs distinct measured widths: 120 / 200 / 80 dp.
    for ((entity, _), width) in items.iter().zip([120.0_f32, 200.0, 80.0]) {
        app.world_mut()
            .entity_mut(*entity)
            .get_mut::<ComputedNode>()
            .expect("tab layout node")
            .size = bevy::math::Vec2::new(width, 48.0);
    }
    let indicators: Vec<Entity> = items
        .iter()
        .map(|(entity, _)| indicator_of(&app, *entity).expect("tab indicator"))
        .collect();

    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: tabs,
        value: Some(items[2].0),
        is_final: true,
    });
    settle(&mut app);

    // Tab 2 starts at 320 dp; tab 0's centre is 60 dp, so the bar starts far
    // left of the new tab. Record the from-rect over bounded zero-dt frames
    // instead of pinning its exact pixel position in the first frame.
    let mut start_left = None;
    let mut start_width = None;
    for _ in 0..3 {
        app.update();
        let node = app
            .world()
            .entity(indicators[2])
            .get::<Node>()
            .expect("sliding secondary indicator");
        if let (Val::Px(left), Val::Px(width)) = (node.left, node.width) {
            start_left = Some(left);
            start_width = Some(width);
            break;
        }
    }
    let start_left = start_left.expect("secondary bar starts in pixels");
    let start_width = start_width.expect("secondary bar starts in pixels");
    let start_center = start_left + start_width * 0.5;
    assert!(
        start_center < 0.0,
        "the secondary bar starts left of tab 2, centre {start_center}"
    );

    tick(&mut app, Duration::from_millis(150));
    let node = app
        .world()
        .entity(indicators[2])
        .get::<Node>()
        .expect("sliding secondary indicator");
    let Val::Px(mid_left) = node.left else {
        panic!("a sliding indicator is positioned in pixels");
    };
    let Val::Px(mid_width) = node.width else {
        panic!("a sliding indicator has a pixel width");
    };
    let mid_center = mid_left + mid_width * 0.5;
    // Piecewise adjacent interpolation passes through tab 1's geometry
    // (centre 220 dp, width 200 dp) on the way to tab 2 (centre 360 dp,
    // width 80 dp): at 150 ms the centre has moved right of its start and
    // the width lies between the two segment widths. The exact settled
    // insets are asserted below.
    assert!(
        mid_center > start_center,
        "the secondary bar moves right through tab 1, start centre {start_center} mid {mid_center}"
    );
    assert!(
        mid_width > 80.0 && mid_width < 200.0,
        "the secondary bar interpolates its width piecewise, got {mid_width}"
    );

    tick(&mut app, Duration::from_millis(200));
    let node = app
        .world()
        .entity(indicators[2])
        .get::<Node>()
        .expect("settled secondary indicator");
    assert_eq!(node.left, Val::Px(0.0));
    assert_eq!(node.right, Val::Px(0.0));
    assert_eq!(node.width, Val::Auto);
}

#[test]
fn tab_selection_snaps_under_reduced_motion() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let indicators: Vec<Entity> = items
        .iter()
        .map(|(entity, _)| indicator_of(&app, *entity).expect("tab indicator"))
        .collect();
    let old_label = text_entity(&mut app, "Overview");
    let new_label = text_entity(&mut app, "Planning");

    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    app.update();
    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: tabs,
        value: Some(items[2].0),
        is_final: true,
    });
    settle(&mut app);

    // Reduced Motion collapses the 300 ms controller to zero: no slide is
    // installed and the colours reach their end state in the same frame.
    assert_eq!(
        app.world()
            .entity(indicators[2])
            .get::<Node>()
            .expect("reduced-motion indicator")
            .left,
        Val::Percent(50.0)
    );
    assert_eq!(text_color(&app, old_label), scheme.on_surface_variant);
    assert_eq!(text_color(&app, new_label), scheme.primary);
    assert_eq!(
        app.world()
            .entity(indicators[2])
            .get::<BackgroundColor>()
            .expect("reduced-motion fill")
            .0,
        scheme.primary
    );
}

#[test]
fn scrollable_tabs_centre_the_active_tab_over_the_motion_duration() {
    let mut app = test_app_with_keyboard();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new([
            "Overview",
            "Tokens",
            "Widgets",
            "Type",
            "Color",
            "Elevation",
            "Motion",
            "Layout",
        ])
        .scrollable(true)
        .spawn(parent, theme)
    });
    app.update();

    // Eight 90 dp tabs in a 270 dp viewport, exactly like the Android
    // `TabBar` does: 30 dp of content stay visible around the centred tab.
    {
        let mut viewport = app
            .world_mut()
            .get_mut::<Md3ScrollViewport>(strip)
            .expect("strip viewport");
        viewport.content_size = bevy::math::Vec2::new(720.0, 48.0);
        viewport.viewport_size = bevy::math::Vec2::new(270.0, 48.0);
        viewport.offset = bevy::math::Vec2::ZERO;
    }
    // First frame adopts Flutter's `_initialScrollOffset` (tab 0 → 0).
    app.update();
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Md3ScrollViewport>()
            .expect("viewport")
            .offset,
        bevy::math::Vec2::ZERO
    );

    let items = tab_items(&mut app);
    // The first frame of the selection animation advances the 300 ms
    // `kTabScrollDuration` controller by 75 ms, so the strip sits a quarter of
    // the way to the centred tab (585 - 135 = 450).
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        75,
    )));
    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: strip,
        value: Some(items[6].0),
        is_final: true,
    });
    app.update();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    let offset = |app: &App| {
        app.world()
            .entity(strip)
            .get::<Md3ScrollViewport>()
            .expect("viewport")
            .offset
            .x
    };
    let quarter = offset(&app);
    assert!(
        quarter > 0.0 && quarter < 450.0,
        "the strip slides towards the centred tab, got {quarter}"
    );
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    // The centred target clamps at the measured content's max extent
    // (718.24 dp of real tab widths in this harness, not the declared
    // 720), so tab 6 lands at that maximum rather than exactly 450.
    assert!(
        (offset(&app) - 450.0).abs() < 2.0,
        "tab 6 centres at maxScrollExtent, got {}",
        offset(&app)
    );

    // Selecting a leading tab scrolls back to the start over the same
    // duration.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        75,
    )));
    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: strip,
        value: Some(items[1].0),
        is_final: true,
    });
    app.update();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    assert!(
        offset(&app) < 450.0 && offset(&app) > 0.0,
        "the strip slides back towards the leading tab"
    );
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(offset(&app), 0.0);

    // A drag keeps owning the offset while no selection animates. The
    // first sample is the pre-acceptance travel discarded by the
    // default `DragStartBehavior.start` (`gestures/monodrag.dart:801-812`);
    // the incremental sample pans.
    app.world_mut().trigger(PointerDrag {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-90.0, 0.0),
        delta: bevy::math::Vec2::new(-90.0, 0.0),
    });
    app.update();
    app.world_mut().trigger(PointerDrag {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-180.0, 0.0),
        delta: bevy::math::Vec2::new(-90.0, 0.0),
    });
    app.update();
    assert_eq!(offset(&app), 90.0);
}

#[test]
fn tab_slide_retarget_starts_at_the_previous_tab_centre_like_flutter() {
    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"]).spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let indicators: Vec<Entity> = items
        .iter()
        .map(|(entity, _)| indicator_of(&app, *entity).expect("tab indicator"))
        .collect();

    // A→B: after 150 ms the eased fractional position is past halfway from
    // tab 0 to tab 1 (in tab 1's space, between the two centres); the exact
    // endpoint is asserted at the end of this test.
    select_tab(&mut app, tabs, items[1].0);
    tick(&mut app, Duration::from_millis(150));
    let mid = indicator_left_px(&app, indicators[1]).expect("sliding bar");
    assert!(
        mid > 0.0 && mid < 45.0,
        "A→B mid-flight is past halfway toward B, got {mid}"
    );

    // Interrupt with C: Flutter's elastic effect re-anchors on the
    // endpoints (`previousIndex` = B, `index` = C) with
    // `tabChangeProgress = 1 − |C − value| / |C − B|`, which is still
    // clamped at 0 for the captured fractional value (≈0.8024), so the
    // rect sits exactly on tab 1's resting rect (−45 dp in tab 2's
    // space, applied synchronously) until the value crosses B.
    select_tab(&mut app, tabs, items[2].0);
    let retargeted = indicator_left_px(&app, indicators[2]).expect("retargeted bar");
    assert!(
        (retargeted + 45.0).abs() < 1.0,
        "retarget starts at the previous tab's centre like Flutter, got {retargeted}"
    );

    // Another 150 ms: eased value ≈ 0.8024 + (2 − 0.8024)·0.8024 ≈ 1.763, so
    // the stretch from B to C is under way (progress ≈ 0.763) and the
    // bar's left edge has moved right of B's rect without reaching C's.
    tick(&mut app, Duration::from_millis(150));
    let continued = indicator_left_px(&app, indicators[2]).expect("continuing bar");
    assert!(
        continued > retargeted && continued < 45.0,
        "the retargeted slide stretches from B towards C, retargeted {retargeted} continued {continued}"
    );

    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        app.world()
            .entity(indicators[2])
            .get::<Node>()
            .expect("settled indicator")
            .left,
        Val::Percent(50.0)
    );
}

#[test]
fn tab_indicator_scroll_and_labels_share_one_ease_progress() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new([
            "Overview",
            "Tokens",
            "Widgets",
            "Type",
            "Color",
            "Elevation",
            "Motion",
            "Layout",
        ])
        .scrollable(true)
        .spawn(parent, theme)
    });
    app.update();
    {
        let mut viewport = app
            .world_mut()
            .get_mut::<Md3ScrollViewport>(strip)
            .expect("strip viewport");
        viewport.content_size = bevy::math::Vec2::new(720.0, 48.0);
        viewport.viewport_size = bevy::math::Vec2::new(270.0, 48.0);
        viewport.offset = bevy::math::Vec2::ZERO;
    }
    app.update();
    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[6].0).expect("tab 6 indicator");
    let old_label = text_entity(&mut app, "Overview");
    let new_label = text_entity(&mut app, "Motion");

    // Select tab 6 (centred target 450 dp); the frozen first frame must not
    // move anything.
    select_tab(&mut app, strip, items[6].0);
    let frozen = app
        .world()
        .entity(strip)
        .get::<Md3ScrollViewport>()
        .expect("viewport")
        .offset
        .x;
    assert_eq!(frozen, 0.0, "zero-dt frames freeze every animator");

    tick(&mut app, Duration::from_millis(150));
    let offset = app
        .world()
        .entity(strip)
        .get::<Md3ScrollViewport>()
        .expect("viewport")
        .offset
        .x;
    // At 150 ms the eased scroll is past halfway toward the 450 dp centred
    // target; the exact endpoint is asserted after settling below.
    assert!(
        offset > 225.0 && offset < 450.0,
        "scroll follows Curves.ease past halfway, got {offset}"
    );
    // The indicator is piecewise between tabs 4 and 6 in tab 6's space
    // (tab 5 centre at -90 dp, tab 6 centre at 0 dp).
    let mid_left = indicator_left_px(&app, indicator).expect("sliding indicator");
    assert!(
        mid_left > -90.0 && mid_left < 0.0,
        "indicator follows the same ease between tabs 5 and 6, got {mid_left}"
    );
    assert_ne!(
        text_color(&app, new_label),
        scheme.primary,
        "the label blend is mid-flight at 150 ms"
    );
    assert_ne!(
        text_color(&app, new_label),
        scheme.on_surface_variant,
        "the label blend has left its start colour at 150 ms"
    );
    assert_ne!(text_color(&app, old_label), scheme.primary);

    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Md3ScrollViewport>()
            .expect("viewport")
            .offset
            .x,
        450.0
    );
}

#[test]
fn elastic_tab_indicator_stretches_its_edges_asymmetrically() {
    // Flutter's size-based default: label-size indicators are elastic.
    assert_eq!(
        Md3TabIndicatorSize::Label.default_animation(),
        Md3TabIndicatorAnimation::Elastic
    );
    assert_eq!(
        Md3TabIndicatorSize::Tab.default_animation(),
        Md3TabIndicatorAnimation::Linear
    );
    assert_eq!(Md3TabIndicatorAnimation::ALL.len(), 2);

    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"])
            .indicator_animation(Md3TabIndicatorAnimation::Elastic)
            .spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[1].0).expect("elastic indicator");

    select_tab(&mut app, tabs, items[1].0);
    // ease(t) = 0.5 at t ≈ 88 ms: the fractional position is halfway between
    // tabs 0 and 1. The leading (right) edge decelerates (sin) while the
    // trailing (left) edge accelerates (1 − cos), stretching the 24 dp bar
    // to ≈61 dp wide centred between the tabs.
    tick(&mut app, Duration::from_millis(88));
    let node = app
        .world()
        .entity(indicator)
        .get::<Node>()
        .expect("elastic node");
    let Val::Px(left) = node.left else {
        panic!("elastic indicator positioned in pixels");
    };
    let Val::Px(width) = node.width else {
        panic!("elastic indicator width in pixels");
    };
    assert!(
        left.abs() < 2.0,
        "the stretched bar stays centred between the tabs, got {left}"
    );
    assert!(
        width > 24.0 && width < 90.0,
        "elastic edges stretch the bar past its resting width, got width {width}"
    );

    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    let node = app
        .world()
        .entity(indicator)
        .get::<Node>()
        .expect("settled elastic node");
    assert_eq!(node.left, Val::Percent(50.0));
    assert_eq!(node.width, Val::Px(24.0));
}

#[test]
fn tab_zero_dt_frames_freeze_instead_of_snapping() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"]).spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let indicator = indicator_of(&app, items[2].0).expect("tab 2 indicator");
    let new_label = text_entity(&mut app, "C");

    select_tab(&mut app, tabs, items[2].0);
    // Bounded capture: the first zero-dt frames install the slide geometry;
    // once a pixel position is observed, further zero-dt frames must hold it
    // exactly instead of snapping to the endpoint.
    let mut start = None;
    for _ in 0..5 {
        app.update();
        if start.is_none() {
            start = indicator_left_px(&app, indicator);
        }
        assert_eq!(
            indicator_left_px(&app, indicator),
            start,
            "zero-dt frames hold the slide at its start"
        );
    }
    let start = start.expect("slide reaches a pixel start under zero-dt frames");
    assert!(
        start < 0.0,
        "the frozen slide starts left of the incoming tab, got {start}"
    );
    assert_eq!(
        text_color(&app, new_label),
        scheme.on_surface_variant,
        "the label blend is frozen too, not snapped"
    );

    tick(&mut app, Duration::from_millis(150));
    let mid = indicator_left_px(&app, indicator).expect("moving indicator");
    assert!(
        mid > start && mid > start * 0.5,
        "real time resumes the same slide past halfway, start {start} mid {mid}"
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
        "the resumed slide settles on the incoming tab centre"
    );
}

#[test]
fn tab_strip_recentres_on_resize_and_drag_cancels_the_scroll() {
    let mut app = test_app_with_keyboard();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new([
            "Overview",
            "Tokens",
            "Widgets",
            "Type",
            "Color",
            "Elevation",
            "Motion",
            "Layout",
        ])
        .scrollable(true)
        .spawn(parent, theme)
    });
    app.update();
    {
        let mut viewport = app
            .world_mut()
            .get_mut::<Md3ScrollViewport>(strip)
            .expect("strip viewport");
        viewport.content_size = bevy::math::Vec2::new(720.0, 48.0);
        viewport.viewport_size = bevy::math::Vec2::new(270.0, 48.0);
        viewport.offset = bevy::math::Vec2::ZERO;
    }
    app.update();
    let items = tab_items(&mut app);
    let offset = |app: &App| {
        app.world()
            .entity(strip)
            .get::<Md3ScrollViewport>()
            .expect("viewport")
            .offset
            .x
    };

    select_tab(&mut app, strip, items[6].0);
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(offset(&app), 450.0, "tab 6 centred in the 270 dp viewport");

    // Resize: the centred target is recomputed (tab 6 centre 585 − 112.5 =
    // 472.5, inside the new max offset 720 − 225 = 495 so the backend clamp
    // never engages) and reached over 300 ms from the current offset.
    app.world_mut()
        .get_mut::<Md3ScrollViewport>(strip)
        .expect("strip viewport")
        .viewport_size = bevy::math::Vec2::new(225.0, 48.0);
    tick(&mut app, Duration::from_millis(150));
    let mid = offset(&app);
    assert!(
        mid > 461.25 && mid < 472.5,
        "resize re-centres past halfway from the current offset, got {mid}"
    );
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(offset(&app), 472.5, "re-centred at the new centred offset");

    // Start scrolling back to tab 1, then drag: the drag cancels the
    // selection scroll and the strip stays where the pointer left it.
    select_tab(&mut app, strip, items[1].0);
    tick(&mut app, Duration::from_millis(75));
    let before_drag = offset(&app);
    assert!(before_drag < 360.0 && before_drag > 0.0);
    // The first sample is pre-acceptance travel discarded by the
    // default `DragStartBehavior.start`; the incremental sample pans.
    app.world_mut().trigger(PointerDrag {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-90.0, 0.0),
        delta: bevy::math::Vec2::new(-90.0, 0.0),
    });
    app.update();
    app.world_mut().trigger(PointerDrag {
        entity: strip,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-180.0, 0.0),
        delta: bevy::math::Vec2::new(-90.0, 0.0),
    });
    app.update();
    let dragged = offset(&app);
    assert!(
        (dragged - (before_drag + 90.0)).abs() < 0.01,
        "the drag pans the strip, got {dragged} from {before_drag}"
    );
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        offset(&app),
        dragged,
        "the cancelled selection scroll does not fight the drag"
    );

    // The next selection re-centres again (tab 2 centre 225 − 112.5 = 112.5
    // in the resized 225 dp viewport).
    select_tab(&mut app, strip, items[2].0);
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(offset(&app), 112.5);
}

/// The strip's 52 dp start offset is not part of the centring target
/// (`material/tabs.dart:1798-1818`). A middle tab, so that neither scroll
/// bound hides the inset. The harness runs no layout, so the test seeds
/// the measured rects the way the layout would place them.
#[test]
fn a_middle_tab_centres_without_the_start_offset() {
    let mut app = test_app_with_keyboard();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new([
            "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight",
        ])
        .scrollable(true)
        .spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let size = bevy::math::Vec2::new(90.0, 48.0);
    seed_rect(
        &mut app,
        strip,
        bevy::math::Vec2::new(135.0, 24.0),
        bevy::math::Vec2::new(270.0, 48.0),
    );
    let mut left = 52.0;
    for (entity, _) in &items {
        seed_rect(
            &mut app,
            *entity,
            bevy::math::Vec2::new(left + 45.0, 24.0),
            size,
        );
        left += 90.0;
    }
    {
        let mut viewport = app
            .world_mut()
            .get_mut::<Md3ScrollViewport>(strip)
            .expect("strip viewport");
        viewport.content_size = bevy::math::Vec2::new(824.0, 48.0);
        viewport.viewport_size = bevy::math::Vec2::new(270.0, 48.0);
    }
    app.update();

    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: strip,
        value: Some(items[3].0),
        is_final: true,
    });
    app.update();
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));

    let offset = app
        .world()
        .get::<Md3ScrollViewport>(strip)
        .expect("viewport")
        .offset
        .x;
    // Tab 3 spans 270..360 without the inset: 315 - 270 / 2.
    assert!(
        (offset - 180.0).abs() < 1.0,
        "tab 3 centres at 180, got {offset}"
    );
}

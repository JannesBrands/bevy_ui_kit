//! md-inputs WP-9 acceptance tests (`plans/md-inputs.md` WP-9):
//! slider visual defaults — secondary-track repaint (T14/MAT-10),
//! pressed-handle narrowing and 2024 tick colours (T15).

use super::common::{
    a11y_meta, background_token, children_of, current_theme, root, slider_state, test_app,
};

use bevy::app::App;
use bevy::color::Alpha;
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, Display, Val};

use bevy_ui_material::ValueChange;
use bevy_ui_material::components::selection::{Md3Slider, Md3SliderGeneration, Md3SliderState};
use bevy_ui_material::core::interaction::Md3InteractionState;
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::shape::ShapeSpec;
use bevy_ui_material::foundations::theme::Md3Theme;

/// WP-9/T14 + MAT-10: the secondary segment repaints with the value —
/// it follows the thumb, hides once the thumb passes the secondary
/// value, and reappears (respanned) when the value drops back below.
#[test]
fn secondary_track_repaints_across_the_value() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .secondary_track_value(50.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let secondary = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Percent(22.5))
        })
        .expect("secondary segment at spawn");
    let node_of = |app: &App| {
        app.world()
            .get::<Node>(secondary)
            .cloned()
            .expect("secondary node")
    };

    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 60.0,
        is_final: false,
    });
    app.update();
    assert_eq!(
        node_of(&app).display,
        Display::None,
        "segment hides once the value passes the secondary value"
    );

    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 30.0,
        is_final: false,
    });
    app.update();
    let node = node_of(&app);
    assert_eq!(node.display, Display::Flex);
    assert_eq!(node.width, Val::Percent(15.0), "respanned 30%..50%");
    assert_eq!(node.left, Val::Percent(35.0));
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(secondary)
            .expect("secondary background")
            .0,
        scheme.primary.with_alpha(0.54),
        "repainted in the enabled secondary colour"
    );
}

/// WP-9/T15: the 2024 handle narrows to 2 dp along the track while
/// pressed (and recentres its margin), and returns to 4 dp at rest.
#[test]
fn pressed_2024_handle_narrows_to_two_dp() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.2)
            .generation(Md3SliderGeneration::M2024)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let handle = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(4.0) && node.height == Val::Px(44.0))
        })
        .expect("2024 handle at rest");
    let handle_node = |app: &App| {
        app.world()
            .get::<Node>(handle)
            .cloned()
            .expect("handle node")
    };
    assert_eq!(handle_node(&app).margin.left, Val::Px(-2.0));

    app.world_mut()
        .get_mut::<Md3InteractionState>(slider)
        .expect("interaction state")
        .pressed = true;
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 0.5,
        is_final: false,
    });
    app.update();
    assert_eq!(
        handle_node(&app).width,
        Val::Px(2.0),
        "pressed handle is 2 dp"
    );
    assert_eq!(
        handle_node(&app).margin.left,
        Val::Px(-1.0),
        "the narrowed handle stays centred on its anchor"
    );

    app.world_mut()
        .get_mut::<Md3InteractionState>(slider)
        .expect("interaction state")
        .pressed = false;
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 0.6,
        is_final: true,
    });
    app.update();
    assert_eq!(
        handle_node(&app).width,
        Val::Px(4.0),
        "resting handle is 4 dp"
    );
    assert_eq!(handle_node(&app).margin.left, Val::Px(-2.0));
}

/// WP-9/T15: 2024 ticks paint at full opacity (`onPrimary` inside the
/// active span, `onSecondaryContainer` outside), unlike the 2023
/// 38 % roles.
#[test]
fn ticks_2024_paint_at_full_opacity() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(50.0)
            .steps(Some(4))
            .generation(Md3SliderGeneration::M2024)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let tick_at = |left: Val| {
        children_of(&app, slider)
            .into_iter()
            .find(|child| {
                app.world()
                    .get::<Node>(*child)
                    .is_some_and(|node| node.width == Val::Px(4.0) && node.left == left)
            })
            .expect("tick dot")
    };
    // Logical tick fractions 0.25 / 1.0 paint inset-mapped at
    // 31.25 % / 87.5 % of the nominal 192 dp box.
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(tick_at(Val::Percent(31.25)))
            .expect("active tick background")
            .0,
        scheme.on_primary,
        "active 2024 tick is opaque onPrimary"
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(tick_at(Val::Percent(87.5)))
            .expect("inactive tick background")
            .0,
        scheme.on_secondary_container,
        "inactive 2024 tick is opaque onSecondaryContainer"
    );
}

/// WP-30-2: 2024 ticks use `RoundSliderTickMarkShape(tickMarkRadius: 2)`
/// (4 dp dots), not a quarter of the 16 dp track; a continuous 2024
/// slider paints the 4 dp trailing stop indicator and hides it at max.
#[test]
fn wp30_2024_ticks_and_trailing_stop_indicator() {
    let mut app = test_app();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let continuous = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .generation(Md3SliderGeneration::M2024)
            .spawn(&mut commands, parent, &theme)
    };
    let discrete = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .steps(Some(4))
            .generation(Md3SliderGeneration::M2024)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let stop = children_of(&app, continuous)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(4.0) && node.height == Val::Px(4.0))
        })
        .expect("continuous 2024 trailing stop indicator");
    // 16 dp track: right offset = trackHeight/2 - radius (6 dp) past
    // the 24 dp track inset from the box edge.
    assert_eq!(
        app.world().get::<Node>(stop).expect("stop node").right,
        Val::Px(30.0),
        "16 dp track: right offset = inset + trackHeight/2 - radius"
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(stop)
            .expect("stop paint")
            .0,
        scheme.primary,
        "stop indicator paints the active track colour"
    );
    assert_eq!(background_token(&app, stop), Some(SemanticToken::Primary));

    app.world_mut().trigger(ValueChange::<f32> {
        source: continuous,
        value: 1.0,
        is_final: true,
    });
    app.update();
    assert_eq!(
        app.world().get::<Node>(stop).expect("stop node").display,
        Display::None,
        "stop indicator hides once the thumb reaches it"
    );

    let ticks: Vec<Node> = children_of(&app, discrete)
        .into_iter()
        .filter_map(|child| app.world().get::<Node>(child).cloned())
        .filter(|node| node.width == Val::Px(4.0) && node.left != Val::Px(0.0))
        .collect();
    assert!(!ticks.is_empty(), "2024 ticks are 4 dp; found {ticks:?}");
}

/// WP-30-2: default slider semantics announce the normalised percent
/// and its increment/decrement neighbours, matching `SliderSemantics`.
#[test]
fn wp30_slider_semantics_default_percent_and_neighbours() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(40.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let meta = a11y_meta(&app, slider);
    assert_eq!(meta.value_text.as_deref(), Some("40%"));
    assert_eq!(meta.increased_value.as_deref(), Some("45%"));
    assert_eq!(meta.decreased_value.as_deref(), Some("35%"));
}

/// WP-30-2: range sliders resolve the range shape slots
/// (`rangeThumbShape`, `rangeTickMarkShape`, `rangeValueIndicatorShape`)
/// and trackGap defaults/overrides surface on the state.
#[test]
fn wp30_range_shape_slots_and_track_gap() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let flat = ShapeSpec::symmetrical(0.0);
    let range = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .generation(Md3SliderGeneration::M2024)
            .track_gap(3.0)
            .range_thumb_shape(flat)
            .range_track_shape(flat)
            .range_tick_mark_shape(flat)
            .range_value_indicator_shape(flat)
            .steps(Some(4))
            .spawn(&mut commands, parent, &theme)
    };
    let default_modern = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .generation(Md3SliderGeneration::M2024)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let state = slider_state(&app, range);
    assert_eq!(state.thumb_shape, Some(flat));
    assert_eq!(state.track_shape, Some(flat));
    assert_eq!(state.tick_mark_shape, Some(flat));
    assert_eq!(state.value_indicator_shape, Some(flat));
    assert_eq!(state.track_gap_dp(), 3.0);
    assert_eq!(slider_state(&app, default_modern).track_gap_dp(), 6.0);
}

fn percent_of(value: Val) -> f32 {
    match value {
        Val::Percent(percent) => percent,
        other => panic!("expected percent, got {other:?}"),
    }
}

/// MAT-01: the 2024 gapped track paints the active/inactive segments around
/// the thumb (6 dp default gap) and shrinks the gap by half the handle's
/// resting-to-pressed width delta while the handle is active.
#[test]
fn wp31_2024_track_gap_paints_and_shrinks_when_pressed() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .length(192.0)
            .value(0.5)
            .generation(Md3SliderGeneration::M2024)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let kids = children_of(&app, slider);
    let active = kids
        .iter()
        .copied()
        .find(|child| {
            app.world().get::<Node>(*child).is_some_and(|node| {
                node.height == Val::Px(16.0) && matches!(node.width, Val::Percent(_))
            }) && background_token(&app, *child) == Some(SemanticToken::Primary)
        })
        .expect("2024 active track");
    let inactive = kids
        .iter()
        .copied()
        .find(|child| background_token(&app, *child) == Some(SemanticToken::SecondaryContainer))
        .expect("2024 inactive track");

    let active_node = app.world().get::<Node>(active).expect("active node");
    let rough = |value: f32, expected: f32| (value - expected).abs() < 0.01;
    // Gap 6 dp over the 144 dp inset track (192 - 2*24) = 0.041667
    // logical: active 0..0.45833, inactive 0.54167..1. Painted through
    // the inset (start 12.5 %, scale 75 % at the nominal 192 dp).
    assert!(rough(percent_of(active_node.left), 12.5));
    assert!(rough(percent_of(active_node.width), 34.375));
    let inactive_node = app.world().get::<Node>(inactive).expect("inactive node");
    assert!(rough(percent_of(inactive_node.left), 53.125));
    assert!(rough(percent_of(inactive_node.width), 34.375));

    // Pressed handle width 4 dp -> 2 dp: gap 6 - (4 - 2)/2 = 5 dp
    // (5/144 logical), painted likewise.
    app.world_mut()
        .get_mut::<Md3InteractionState>(slider)
        .expect("interaction")
        .pressed = true;
    app.update();
    let active_node = app.world().get::<Node>(active).expect("active node");
    let inactive_node = app.world().get::<Node>(inactive).expect("inactive node");
    assert!(rough(percent_of(active_node.width), 34.8958));
    assert!(rough(percent_of(inactive_node.left), 52.6042));
    assert!(rough(percent_of(inactive_node.width), 34.8958));
}

/// MAT-01/MAT-02: a 2024 range slider paints the gap around both thumbs and
/// owns two stop indicators whose visibility follows the lower/upper values.
#[test]
fn wp31_2024_range_gaps_and_two_stop_indicators() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::range()
            .length(192.0)
            .bounds(0.0, 1.0)
            .value(0.25)
            .range_end(0.75)
            .generation(Md3SliderGeneration::M2024)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let kids = children_of(&app, slider);
    let inactive_color = |child: &bevy::ecs::entity::Entity| {
        background_token(&app, *child) == Some(SemanticToken::SecondaryContainer)
    };
    let inactive_nodes: Vec<Node> = kids
        .iter()
        .copied()
        .filter(|child| inactive_color(child))
        .map(|child| app.world().get::<Node>(child).expect("inactive").clone())
        .collect();
    assert_eq!(
        inactive_nodes.len(),
        2,
        "gapped range has two inactive segments"
    );
    let active = kids
        .iter()
        .copied()
        .find(|child| background_token(&app, *child) == Some(SemanticToken::Primary))
        .expect("active track");
    let active_node = app.world().get::<Node>(active).expect("active node");
    let rough = |value: f32, expected: f32| (value - expected).abs() < 0.01;
    // Gap 6/144 (inset track) = .041667 logical: leading 0..0.20833,
    // active 0.29167..0.70833, trailing 0.79167..1; painted through the
    // inset (start 12.5 %, scale 75 %).
    assert!(rough(percent_of(active_node.left), 34.375));
    assert!(rough(percent_of(active_node.width), 31.25));
    assert!(
        inactive_nodes.iter().any(|node| {
            rough(percent_of(node.left), 12.5) && rough(percent_of(node.width), 15.625)
        }),
        "leading inactive before the lower thumb: {inactive_nodes:?}"
    );
    assert!(
        inactive_nodes.iter().any(|node| {
            rough(percent_of(node.left), 71.875) && rough(percent_of(node.width), 15.625)
        }),
        "trailing inactive past the upper thumb: {inactive_nodes:?}"
    );

    let stop_dots: Vec<bevy::ecs::entity::Entity> = kids
        .iter()
        .copied()
        .filter(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(4.0) && node.height == Val::Px(4.0))
        })
        .collect();
    assert_eq!(
        stop_dots.len(),
        2,
        "range has leading and trailing stop dots"
    );
    let leading = stop_dots
        .iter()
        .copied()
        .find(|child| app.world().get::<Node>(*child).expect("dot").left == Val::Px(30.0))
        .expect("leading stop dot");
    let trailing = stop_dots
        .iter()
        .copied()
        .find(|child| app.world().get::<Node>(*child).expect("dot").right == Val::Px(30.0))
        .expect("trailing stop dot");
    assert_eq!(
        app.world().get::<Node>(leading).expect("dot").display,
        Display::Flex
    );
    assert_eq!(
        app.world().get::<Node>(trailing).expect("dot").display,
        Display::Flex
    );

    // Upper thumb reaches the end: only the trailing dot hides.
    app.world_mut()
        .get_mut::<Md3SliderState>(slider)
        .expect("state")
        .range_end = 1.0;
    app.update();
    assert_eq!(
        app.world().get::<Node>(leading).expect("dot").display,
        Display::Flex
    );
    assert_eq!(
        app.world().get::<Node>(trailing).expect("dot").display,
        Display::None
    );

    // Lower thumb reaches the start while the upper stays mid-track: only
    // the leading dot hides and the trailing dot returns.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3SliderState>(slider)
            .expect("state");
        state.value = 0.0;
        state.range_end = 0.5;
    }
    app.update();
    assert_eq!(
        app.world().get::<Node>(leading).expect("dot").display,
        Display::None
    );
    assert_eq!(
        app.world().get::<Node>(trailing).expect("dot").display,
        Display::Flex
    );
}

//! md-inputs WP-6 acceptance tests (`plans/md-inputs.md` WP-6).

use super::common::{background_token, children_of, current_theme, root, slider_state, test_app};

use bevy::color::Alpha;
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, Display, Val};

use bevy_ui_material::components::selection::{
    Md3ShowValueIndicator, Md3Slider, Md3SliderGeneration,
};
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_layer::disabled_color;

fn px(app: &bevy::app::App, entity: bevy::ecs::entity::Entity, v: Val) -> f32 {
    let _ = (app, entity);
    match v {
        Val::Px(px) => px,
        other => panic!("expected px, got {other:?}"),
    }
}

/// WP-6/SL1+SL2: generation geometry at spawn and percent root.
#[test]
fn generation_geometry_and_percent_root() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let modern = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .generation(Md3SliderGeneration::M2024)
            .spawn(&mut commands, parent, &theme)
    };
    let classic = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new().spawn(&mut commands, parent, &theme)
    };
    let sized = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .length(300.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Default root: Percent(100) width with the 192 dp minimum
    // fallback (Flutter unbounded preference 144 + 48, T28).
    let root_node = app.world().get::<Node>(classic).expect("root node");
    assert_eq!(root_node.width, Val::Percent(100.0));
    assert_eq!(root_node.min_width, Val::Px(192.0));
    let sized_node = app.world().get::<Node>(sized).expect("sized root");
    assert_eq!(sized_node.width, Val::Px(300.0));

    // Children: inactive track, active track, overlay, handle(s).
    let modern_kids = children_of(&app, modern);
    let modern_handle = app
        .world()
        .get::<Node>(*modern_kids.last().expect("handle"))
        .expect("handle node");
    assert_eq!(
        px(&app, modern, modern_handle.width),
        4.0,
        "2024 handle is 4 dp wide"
    );
    assert_eq!(
        px(&app, modern, modern_handle.height),
        44.0,
        "2024 handle is 44 dp tall"
    );
    let classic_kids = children_of(&app, classic);
    let classic_handle = app
        .world()
        .get::<Node>(*classic_kids.last().expect("handle"))
        .expect("handle node");
    assert_eq!(
        px(&app, classic, classic_handle.width),
        20.0,
        "2023 round thumb Ø20"
    );
    let classic_active = app
        .world()
        .get::<Node>(classic_kids[1])
        .expect("active track");
    assert_eq!(
        px(&app, classic, classic_active.height),
        6.0,
        "2023 active track is trackHeight + additionalActiveTrackHeight (4 + 2) dp"
    );
    let classic_inactive = app
        .world()
        .get::<Node>(classic_kids[0])
        .expect("inactive track");
    assert_eq!(
        px(&app, classic, classic_inactive.height),
        4.0,
        "2023 inactive track is the 4 dp trackHeight"
    );
    let modern_active = app
        .world()
        .get::<Node>(modern_kids[1])
        .expect("active track");
    assert_eq!(
        px(&app, modern, modern_active.height),
        16.0,
        "2024 track is 16 dp"
    );
}

/// WP-6/SL5 core: min==max spawns disabled; off-step initial value
/// paints snapped while the state stays raw.
#[test]
fn degenerate_range_disabled_and_snapped_paint() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let degenerate = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(5.0, 5.0)
            .value(5.0)
            .spawn(&mut commands, parent, &theme)
    };
    let discrete = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .steps(Some(4))
            .value(30.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert!(
        slider_state(&app, degenerate).disabled,
        "min == max spawns disabled"
    );
    assert_eq!(slider_state(&app, discrete).value, 30.0, "state stays raw");
    let kids = children_of(&app, discrete);
    let handle = app
        .world()
        .get::<Node>(*kids.last().expect("handle"))
        .expect("handle");
    // Logical 25 % paints inset-mapped at 12.5 + 0.25 * 75 = 31.25 %.
    assert_eq!(
        handle.left,
        Val::Percent(31.25),
        "paint snaps 30 to the nearest stop (25%)"
    );
}

/// WP-6/SL5: secondary track segment spans value -> secondary.
#[test]
fn secondary_track_segment_spans_value_to_secondary() {
    let mut app = test_app();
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
    let widths: Vec<Val> = children_of(&app, slider)
        .iter()
        .map(|child| app.world().get::<Node>(*child).expect("node").width)
        .collect();
    // Logical span 30 % paints at 30 * 0.75 = 22.5 % through the inset.
    assert!(
        widths.contains(&Val::Percent(22.5)),
        "secondary segment spans 20%..50% (30%), widths: {widths:?}"
    );
    // T14: the segment paints `primary` at 54 %
    // (`secondaryActiveTrackColor`, `slider.dart:2194`); WP-10 binds it
    // to the theme token at the same 54% alpha so theme changes repaint
    // it translucently, never opaque.
    let scheme = theme.color_scheme();
    let secondary = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Percent(22.5))
        })
        .expect("secondary segment");
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(secondary)
            .expect("secondary background")
            .0,
        scheme.primary.with_alpha(0.54)
    );
    assert_eq!(
        background_token(&app, secondary),
        Some(SemanticToken::Primary)
    );
}

/// WP-9/T14: with the value past the secondary value no segment paints
/// (logically `secondary > value` is required, checked before RTL
/// mirroring); the disabled colour is generation-dependent.
#[test]
fn secondary_hidden_past_value_and_disabled_color_per_generation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();

    let spawn = |app: &mut bevy::app::App, generation: Md3SliderGeneration, disabled: bool| {
        let mut commands = app.world_mut().commands();
        let mut builder = Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(20.0)
            .secondary_track_value(50.0)
            .generation(generation);
        if disabled {
            builder = builder.disabled();
        }
        builder.spawn(&mut commands, parent, &theme)
    };
    let hidden = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .value(80.0)
            .secondary_track_value(50.0)
            .spawn(&mut commands, parent, &theme)
    };
    let disabled_2023 = spawn(&mut app, Md3SliderGeneration::M2023, true);
    let disabled_2024 = spawn(&mut app, Md3SliderGeneration::M2024, true);
    app.update();

    let secondary_of = |slider: bevy::ecs::entity::Entity, width: Val| {
        children_of(&app, slider)
            .into_iter()
            .find(|child| {
                app.world()
                    .get::<Node>(*child)
                    .is_some_and(|node| node.width == width)
            })
            .expect("secondary segment")
    };
    // Value 80 past secondary 50: the segment node exists for repaint
    // but paints nothing (zero span, hidden).
    let hidden_node = secondary_of(hidden, Val::Percent(0.0));
    assert_eq!(
        app.world().get::<Node>(hidden_node).expect("node").display,
        Display::None,
        "no secondary segment paints while value > secondary"
    );
    for (slider, alpha) in [(disabled_2023, 0.12_f32), (disabled_2024, 0.38_f32)] {
        let secondary = secondary_of(slider, Val::Percent(22.5));
        assert_eq!(
            app.world()
                .get::<BackgroundColor>(secondary)
                .expect("secondary background")
                .0,
            disabled_color(&scheme, alpha),
            "disabled secondary alpha is generation-dependent (solved)"
        );
    }
}

/// WP-9/T15: the enabled inactive track token follows the generation
/// (2024 `secondaryContainer`, 2023 `surfaceContainerHighest`).
#[test]
fn inactive_track_token_per_generation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let modern = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .generation(Md3SliderGeneration::M2024)
            .spawn(&mut commands, parent, &theme)
    };
    let classic = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new().spawn(&mut commands, parent, &theme)
    };
    app.update();

    let inactive = |slider: bevy::ecs::entity::Entity| children_of(&app, slider)[0];
    assert_eq!(
        background_token(&app, inactive(modern)),
        Some(SemanticToken::SecondaryContainer)
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(inactive(modern))
            .expect("inactive background")
            .0,
        scheme.secondary_container
    );
    assert_eq!(
        background_token(&app, inactive(classic)),
        Some(SemanticToken::SurfaceContainerHighest)
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(inactive(classic))
            .expect("inactive background")
            .0,
        scheme.surface_container_highest
    );
}

/// WP-6/SL4: dynamic String label reaches the bubble; Never hides it.
#[test]
fn dynamic_label_and_never_indicator() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dynamic = format!("{} units", 42);
    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .value(0.42)
            .show_value_indicator(Md3ShowValueIndicator::AlwaysVisible)
            .value_label_text(dynamic)
            .spawn(&mut commands, parent, &theme)
    };
    let never = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .show_value_indicator(Md3ShowValueIndicator::Never)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let texts: Vec<String> = super::descendants(&app, slider)
        .iter()
        .filter_map(|entity| app.world().get::<bevy::ui::widget::Text>(*entity))
        .map(|text| text.0.clone())
        .collect();
    assert!(
        texts.iter().any(|text| text == "42 units"),
        "bubble shows the dynamic String label, got {texts:?}"
    );
    assert_eq!(
        slider_state(&app, slider).label_text.as_deref(),
        Some("42 units")
    );
    assert_eq!(
        slider_state(&app, never).label_text,
        None,
        "Never policy stores no label"
    );
}

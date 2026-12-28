//! Issue #51: slider track nodes must not be rewritten on idle frames.
//!
//! A `Last`-schedule probe counts `Changed<Node>` over every descendant
//! of the spawned sliders on each frame. After all animations have
//! settled the count must be zero, while each real change (value,
//! direction, size, disabled fade, tap animation) must still repaint
//! in the same frame(s) it did before the guard existed.

use super::common::{
    assert_percent, children_of, current_theme, root, slider_state, test_app, test_app_with_ui,
    tick, tick_n,
};
use super::descendants;

use std::time::Duration;

use bevy::app::{App, Last};
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, Val};

use bevy_ui_material::LayoutDirection;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::ValueChange;
use bevy_ui_material::components::selection::{
    Md3Slider, Md3SliderGeneration, Md3SliderOrientation, Md3SliderState,
};
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::state_layer::{srgb_blended_color, srgb_matched_color_to};
use bevy_ui_material::foundations::state_property::Md3StateProperty;

/// Probe state: the descendant entities under observation and the
/// `Changed<Node>` entities the `Last` probe saw on its latest frame.
#[derive(Resource, Default)]
struct ChangedNodes {
    targets: Vec<Entity>,
    changed: Vec<Entity>,
}

/// `Last`-schedule probe mirroring the issue's measurement: record the
/// observed entities whose `Node` was marked changed since the last
/// frame.
fn count_changed_nodes(mut probe: ResMut<ChangedNodes>, changed: Query<Entity, Changed<Node>>) {
    probe.changed.clear();
    for entity in &changed {
        if probe.targets.contains(&entity) {
            probe.changed.push(entity);
        }
    }
}

fn install_probe(app: &mut App) {
    app.init_resource::<ChangedNodes>();
    app.add_systems(Last, count_changed_nodes);
}

fn watch(app: &mut App, sliders: &[Entity]) {
    let mut targets = Vec::new();
    for slider in sliders {
        targets.extend(descendants(app, *slider));
    }
    app.world_mut().resource_mut::<ChangedNodes>().targets = targets;
}

fn changed_on_last_frame(app: &App) -> Vec<Entity> {
    app.world().resource::<ChangedNodes>().changed.clone()
}

fn spawn_slider(app: &mut App, parent: Entity, slider: Md3Slider) -> Entity {
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    slider.spawn(&mut commands, parent, &theme)
}

/// Spawns the gallery-shaped variants covered by the issue: horizontal,
/// vertical, centred, discrete, range, and a 2024 slider carrying a
/// live style property (which keeps the advance loop running).
fn spawn_variants(app: &mut App) -> Vec<Entity> {
    let parent = root(app);
    vec![
        spawn_slider(
            app,
            parent,
            Md3Slider::new()
                .bounds(0.0, 1.0)
                .value(0.4)
                .generation(Md3SliderGeneration::M2024),
        ),
        spawn_slider(
            app,
            parent,
            Md3Slider::new()
                .bounds(0.0, 1.0)
                .value(0.4)
                .generation(Md3SliderGeneration::M2024)
                .orientation(Md3SliderOrientation::Vertical),
        ),
        spawn_slider(
            app,
            parent,
            Md3Slider::centered()
                .bounds(-1.0, 1.0)
                .value(0.35)
                .generation(Md3SliderGeneration::M2024),
        ),
        spawn_slider(
            app,
            parent,
            Md3Slider::new()
                .bounds(0.0, 1.0)
                .value(0.5)
                .steps(Some(4))
                .generation(Md3SliderGeneration::M2024),
        ),
        spawn_slider(
            app,
            parent,
            Md3Slider::range()
                .bounds(0.0, 1.0)
                .value(0.2)
                .range_end(0.6)
                .generation(Md3SliderGeneration::M2024),
        ),
        spawn_slider(
            app,
            parent,
            Md3Slider::new()
                .bounds(0.0, 1.0)
                .value(0.3)
                .generation(Md3SliderGeneration::M2024)
                .active_track_color(Md3StateProperty::constant(SemanticToken::Primary)),
        ),
        spawn_slider(
            app,
            parent,
            Md3Slider::new().bounds(0.0, 1.0).value(0.55).disabled(),
        ),
    ]
}

#[test]
fn slider_nodes_are_not_rewritten_on_idle_frames() {
    let mut app = test_app();
    install_probe(&mut app);
    let sliders = spawn_variants(&mut app);
    app.update();
    watch(&mut app, &sliders);

    // Let every animation (enable fade, overlay reaction, bubble pop,
    // tap runs) run to completion: ~1.5 s of 16 ms frames.
    tick_n(&mut app, Duration::from_millis(16), 90);

    for frame in 0..3 {
        app.update();
        let changed = changed_on_last_frame(&app);
        assert!(
            changed.is_empty(),
            "idle frame {frame} rewrote slider descendant nodes: {changed:?}"
        );
    }

    // An advancing-clock idle frame must stay clean too: systems that
    // run per frame regardless of delta may not re-mark the tracks.
    tick(&mut app, Duration::from_millis(16));
    let changed = changed_on_last_frame(&app);
    assert!(
        changed.is_empty(),
        "advancing idle frame rewrote slider descendant nodes: {changed:?}"
    );
}

#[test]
fn slider_value_and_direction_changes_still_repaint_the_same_frame() {
    let mut app = test_app();
    let parent = root(&mut app);
    let slider = spawn_slider(
        &mut app,
        parent,
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.25)
            .generation(Md3SliderGeneration::M2024),
    );
    app.update();
    tick_n(&mut app, Duration::from_millis(16), 20);

    // Spawn order: inactive rail first, active segment second.
    let children = children_of(&app, slider);
    let inactive = children[0];
    let active = children[1];
    let node = |app: &App, entity: Entity| app.world().get::<Node>(entity).expect("node").clone();
    // 2024 gap over the 144 dp inset track (192 - 2*24): 6/144 logical;
    // painted through the inset (12.5 % start, 75 % scale).
    assert_percent(node(&app, active).width, 15.625);
    assert_percent(node(&app, inactive).left, 34.375);

    // A committed value change repaints both segments after one frame.
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 0.75,
        is_final: true,
    });
    app.update();
    assert_eq!(slider_state(&app, slider).value, 0.75);
    assert_percent(node(&app, active).width, 53.125);
    assert_percent(node(&app, inactive).left, 71.875);

    // Flipping the theme direction mirrors the segments the same frame.
    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_direction(LayoutDirection::Rtl);
    app.update();
    assert_percent(node(&app, active).left, 34.375);
    assert_percent(node(&app, active).width, 53.125);
    assert_percent(node(&app, inactive).left, 12.5);
}

#[test]
fn slider_size_change_still_repaints_track_segments() {
    let mut app = test_app_with_ui();
    install_probe(&mut app);
    let parent = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(960.0),
            height: Val::Px(120.0),
            ..Default::default()
        })
        .id();
    let slider = spawn_slider(
        &mut app,
        parent,
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.5)
            .length(240.0)
            .generation(Md3SliderGeneration::M2024),
    );
    app.update();
    app.update();
    let children = children_of(&app, slider);
    let active = children[1];
    let node = |app: &App| app.world().get::<Node>(active).expect("node").clone();
    // Gap 6 dp over the 192 dp inset track (240 - 2*24): logical
    // active width 0.46875 painted at 192/240 scale = 37.5 %.
    assert_percent(node(&app).width, 37.5);

    // Doubling the laid-out length halves the gap fraction; the
    // repaint follows within the layout frame plus the next sync.
    // Inset track 432 dp: logical 0.486111 at 432/480 scale = 43.75 %.
    app.world_mut()
        .get_mut::<Node>(slider)
        .expect("slider root node")
        .width = Val::Px(480.0);
    app.update();
    app.update();
    assert_percent(node(&app).width, 43.75);

    watch(&mut app, &[slider]);
    tick_n(&mut app, Duration::from_millis(16), 20);
    app.update();
    let changed = changed_on_last_frame(&app);
    assert!(
        changed.is_empty(),
        "settled resized slider rewrote nodes: {changed:?}"
    );
}

#[test]
fn slider_discrete_tap_animation_progress_still_paints() {
    let mut app = test_app();
    install_probe(&mut app);
    let parent = root(&mut app);
    let slider = spawn_slider(
        &mut app,
        parent,
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.0)
            .steps(Some(4))
            .generation(Md3SliderGeneration::M2024),
    );
    app.update();
    watch(&mut app, &[slider]);
    tick_n(&mut app, Duration::from_millis(16), 20);
    app.update();
    assert!(
        changed_on_last_frame(&app).is_empty(),
        "settled discrete slider rewrote nodes before the tap"
    );

    let thumb = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world().get::<Node>(*child).is_some_and(|node| {
                matches!(node.width, Val::Px(4.0 | 2.0)) && node.height == Val::Px(44.0)
            })
        })
        .expect("primary thumb");
    let thumb_left = |app: &App| app.world().get::<Node>(thumb).expect("thumb node").left;
    assert_percent(thumb_left(&app), 12.5);

    // A non-final tap payload starts the 75 ms / distance run; the
    // painted thumb departs from the old stop on the following ticks
    // and lands exactly on the new stop.
    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 1.0,
        is_final: false,
    });
    app.update();
    tick(&mut app, Duration::from_millis(37));
    let mid = thumb_left(&app);
    let Val::Percent(mid_pct) = mid else {
        panic!("expected percent thumb left, got {mid:?}");
    };
    assert!(
        mid_pct > 1.0 && mid_pct < 99.0,
        "thumb is mid tap animation, got {mid_pct} %"
    );
    tick_n(&mut app, Duration::from_millis(16), 30);
    assert_percent(thumb_left(&app), 87.5);

    app.update();
    let changed = changed_on_last_frame(&app);
    assert!(
        changed.is_empty(),
        "finished tap animation kept rewriting nodes: {changed:?}"
    );
}

#[test]
fn slider_disable_fade_still_paints_and_then_settles() {
    let mut app = test_app();
    install_probe(&mut app);
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();
    let slider = spawn_slider(
        &mut app,
        parent,
        Md3Slider::new()
            .bounds(0.0, 1.0)
            .value(0.5)
            .generation(Md3SliderGeneration::M2024),
    );
    app.update();
    watch(&mut app, &[slider]);
    tick_n(&mut app, Duration::from_millis(16), 20);

    let children = children_of(&app, slider);
    let active = children[1];
    let track_color = |app: &App| {
        app.world()
            .get::<BackgroundColor>(active)
            .expect("active background")
            .0
    };
    assert_eq!(track_color(&app), scheme.primary);

    app.world_mut()
        .get_mut::<Md3SliderState>(slider)
        .expect("slider state")
        .disabled = true;
    tick(&mut app, Duration::from_millis(37));
    let mid = track_color(&app).to_srgba();
    let solved_alpha = srgb_matched_color_to(
        scheme.on_surface,
        srgb_blended_color(scheme.on_surface, scheme.surface, 0.12),
        srgb_blended_color(scheme.on_surface, scheme.surface, 0.38),
        0.38,
    )
    .to_srgba()
    .alpha;
    assert!(
        (mid.alpha - (1.0 + solved_alpha) / 2.0).abs() < 0.08,
        "mid-fade alpha mixes toward the solved disabled alpha ({solved_alpha}), got {}",
        mid.alpha
    );
    tick_n(&mut app, Duration::from_millis(16), 10);
    let settled = track_color(&app).to_srgba();
    let disabled = scheme.on_surface.to_srgba();
    assert!(
        (settled.alpha - solved_alpha).abs() < 0.01
            && (settled.red - disabled.red).abs() < 0.02
            && (settled.green - disabled.green).abs() < 0.02
            && (settled.blue - disabled.blue).abs() < 0.02,
        "settled fade is the disabled colour, got {settled:?}"
    );

    app.update();
    let changed = changed_on_last_frame(&app);
    assert!(
        changed.is_empty(),
        "settled disable fade kept rewriting nodes: {changed:?}"
    );
}

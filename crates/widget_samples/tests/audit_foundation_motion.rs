//! Audit regression tests for the foundation motion samples
//! (FND-M01..M28, batches 11-13).
//!
//! Each test spawns the real sample route headlessly, activates its
//! buttons through `GestureActivated`, and asserts the behaviour the
//! sample's own status line / docs promise. Run with foundation only:
//! `cargo test -p widget_samples --no-default-features --features family-foundation --test audit_foundation_motion`
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![cfg(not(any(feature = "runtime-material", feature = "runtime-cupertino")))]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::MinimalPlugins;
use bevy::app::App;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{AlignItems, BackgroundColor, ComputedNode, JustifyContent, Node, Val};
use bevy_ecs::system::RunSystemOnce;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    AnimatedBoxState, AnimatedPaddingState, AnimatedSizeState, AnimatedTransformState,
    AnimationControllerState, GestureActivated, HeroState, InkWellMarker,
};
use widget_samples::runtime::{SampleContext, SampleEnv};

const PANEL_LIGHT: Color = Color::srgb(0.17, 0.20, 0.28);

fn minimal_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, UiFoundationPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    app
}

/// App with Bevy's real `UiPlugin` layout (mirrors the foundation
/// test harness) for routes whose bug is layout-mediated.
fn ui_app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        bevy::input::InputPlugin,
        PickingPlugin,
        InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        UiFoundationPlugin,
    ));
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update(); // prime against the empty world
    app
}

fn spawn_sample(app: &mut App, route: &str) {
    let env = SampleEnv::default();
    {
        let mut commands = app.world_mut().commands();
        let root = commands
            .spawn(Node {
                width: Val::Px(960.0),
                height: Val::Px(1200.0),
                ..default()
            })
            .id();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
        };
        assert!(
            widget_samples::samples::foundation::motion::spawn(route, &mut cx),
            "route {route} must spawn"
        );
    }
    app.world_mut().flush();
}

fn texts(app: &mut App) -> Vec<(Entity, String)> {
    let out: Arc<Mutex<Vec<(Entity, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let cloned = out.clone();
    let _ = app
        .world_mut()
        .run_system_once(move |query: Query<(Entity, &Text)>| {
            *cloned.lock().unwrap() = query
                .iter()
                .map(|(entity, text)| (entity, text.0.clone()))
                .collect();
        });
    out.lock().unwrap().clone()
}

fn entities_with<T: Component>(app: &mut App) -> Vec<Entity> {
    let out: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let cloned = out.clone();
    let _ = app
        .world_mut()
        .run_system_once(move |query: Query<Entity, With<T>>| {
            *cloned.lock().unwrap() = query.iter().collect();
        });
    out.lock().unwrap().clone()
}

fn descendants(app: &App, entity: Entity) -> Vec<Entity> {
    let mut result = Vec::new();
    let mut stack = vec![entity];
    while let Some(current) = stack.pop() {
        if let Some(children) = app.world().get::<Children>(current) {
            for child in children.iter() {
                result.push(child);
                stack.push(child);
            }
        }
    }
    result
}

fn click_button(app: &mut App, label: &str) {
    let all_texts = texts(app);
    let text_by_entity: std::collections::HashMap<Entity, String> =
        all_texts.iter().cloned().collect();
    let buttons = entities_with::<InkWellMarker>(app);
    let button = buttons
        .iter()
        .find(|button| {
            descendants(app, **button)
                .iter()
                .filter_map(|entity| text_by_entity.get(entity))
                .any(|text| text == label)
        })
        .unwrap_or_else(|| panic!("button {label:?} not found among {buttons:?}"));
    let mut commands = app.world_mut().commands();
    commands.trigger(GestureActivated { entity: *button });
    app.world_mut().flush();
}

fn run_frames(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn any_text_contains(app: &mut App, needle: &str) -> bool {
    texts(app).iter().any(|(_, text)| text.contains(needle))
}

fn luminance(color: Color) -> f32 {
    let c = color.to_srgba();
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.red) + 0.7152 * linear(c.green) + 0.0722 * linear(c.blue)
}

fn contrast(a: Color, b: Color) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// FND-M01 batch 11: after timed-expand + driver switch, the next
/// toggle must spring from the rendered pose instead of snapping.
#[test]
fn animated_box_spring_switch_does_not_snap() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-animatedbox");
    let widget = entities_with::<AnimatedBoxState>(&mut app)[0];

    click_button(&mut app, "Toggle target");
    run_frames(&mut app, 7);
    let expanded = app
        .world()
        .entity(widget)
        .get::<AnimatedBoxState>()
        .unwrap()
        .width_value()
        .unwrap_or(-1.0);
    assert!(
        (expanded - 250.0).abs() < 2.0,
        "timed expand must settle at 250px, got {expanded}"
    );

    click_button(&mut app, "Switch timed / spring");
    click_button(&mut app, "Toggle target");
    let after = app
        .world()
        .entity(widget)
        .get::<AnimatedBoxState>()
        .unwrap()
        .width_value()
        .unwrap_or(-1.0);
    assert!(
        after > 200.0,
        "spring toggle snapped to {after}px; it must start from the rendered 250px pose"
    );
}

/// FND-M01 batch 11 (low): springs never emit completion, so the
/// spring status must say so instead of implying a pending completion.
#[test]
fn animated_box_spring_status_notes_no_completion_event() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-animatedbox");
    click_button(&mut app, "Switch timed / spring");
    assert!(
        texts(&mut app)
            .iter()
            .any(|(_, text)| text.to_lowercase().contains("no completion")),
        "spring status must note that no completion event fires, got {:?}",
        texts(&mut app)
    );
}

/// FND-M03 batch 11: padding must visibly move the child (anchored at
/// the start corner, not centred), and the box must still fit the
/// child at 48px insets.
#[test]
fn animated_padding_child_anchored_top_start_and_fits() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-animatedpadding");
    let widget = entities_with::<AnimatedPaddingState>(&mut app)[0];
    let node = app.world().entity(widget).get::<Node>().unwrap();
    assert_eq!(
        node.align_items,
        AlignItems::Start,
        "centred child makes symmetric padding invisible"
    );
    assert_eq!(node.justify_content, JustifyContent::Start);
    let height = match node.height {
        Val::Px(v) => v,
        other => panic!("expected fixed height, got {other:?}"),
    };
    assert!(
        height >= 84.0 + 2.0 * 48.0,
        "170px-tall box cannot fit the 84px child at 48px insets; height {height}"
    );
}

/// FND-M07 batch 11: the label must span two lines so the line-height
/// tween (1.2 <-> 1.4) is actually visible.
#[test]
fn animated_default_text_style_label_is_multiline() {
    let mut app = minimal_app();
    spawn_sample(
        &mut app,
        "foundation-animateddefaulttextstyle-animatedtextstyle",
    );
    assert!(
        texts(&mut app)
            .iter()
            .any(|(_, text)| { text.contains('\n') && text.contains("AnimatedDefaultTextStyle") }),
        "single-line label cannot show a line-height tween, got {:?}",
        texts(&mut app)
    );
}

/// FND-M08 batch 11: the fourth Rotate click must continue forward
/// (+90 deg to 1.00 turn), not retarget backwards to 0.00.
#[test]
fn animated_rotation_fourth_click_continues_forward() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-animatedrotation");
    let widget = entities_with::<AnimatedTransformState>(&mut app)[0];
    for _ in 0..4 {
        click_button(&mut app, "Rotate +90°");
    }
    let target = app
        .world()
        .entity(widget)
        .get::<AnimatedTransformState>()
        .unwrap()
        .turns_timed
        .as_ref()
        .map(|curve| curve.to);
    assert_eq!(
        target,
        Some(1.0),
        "fourth quarter turn must target 1.00 turns (continuing forward), got {target:?}"
    );
}

/// FND-M11 batch 12 (sample side): with real layout the measured
/// child keeps its authored 150x84 instead of being flex-shrunk into
/// a transient 0px container.
#[test]
fn animated_size_child_keeps_authored_size() {
    let mut app = ui_app();
    spawn_sample(&mut app, "foundation-animatedsize");
    run_frames(&mut app, 10);
    let widget = entities_with::<AnimatedSizeState>(&mut app)[0];
    let child = app.world().entity(widget).get::<Children>().unwrap()[0];
    let size = app
        .world()
        .entity(child)
        .get::<ComputedNode>()
        .unwrap()
        .size();
    assert!(
        (size.x - 150.0).abs() < 2.0 && (size.y - 84.0).abs() < 2.0,
        "child must measure 150x84, got {size:?}"
    );
    let node = app.world().entity(widget).get::<Node>().unwrap();
    assert_eq!(node.width, Val::Px(150.0));
    assert_eq!(node.height, Val::Px(84.0));
}

/// FND-M15 batch 12: colour/size must live on the hero's child
/// container (the part the default shuttle flies), not on the hero
/// entity itself.
#[test]
fn hero_coloured_container_is_the_flying_child() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-hero");
    let heroes = entities_with::<HeroState>(&mut app);
    assert_eq!(heroes.len(), 2);
    let mut backgrounds = Vec::new();
    for hero in heroes {
        let hero_bg = app
            .world()
            .entity(hero)
            .get::<BackgroundColor>()
            .map(|bg| bg.0);
        assert!(
            hero_bg.is_none_or(|color| color.to_srgba().alpha < 0.01),
            "hero entity itself must not carry the coloured fill, got {hero_bg:?}"
        );
        let child = app.world().entity(hero).get::<Children>().unwrap()[0];
        let bg = app
            .world()
            .entity(child)
            .get::<BackgroundColor>()
            .unwrap_or_else(|| panic!("hero child {child:?} must carry the coloured fill"))
            .0;
        backgrounds.push(bg);
    }
    assert!(backgrounds.contains(&Color::srgb(0.36, 0.56, 0.96)));
    assert!(backgrounds.contains(&Color::srgb(0.92, 0.55, 0.30)));
}

/// FND-M19 batch 12: after Repeat x2 (0 -> 1 -> 0) the proxy bar must
/// end empty like the controller, not stuck at full width.
#[test]
fn animation_controller_repeat_proxy_returns_to_empty() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-animationcontroller");
    let controller = entities_with::<AnimationControllerState>(&mut app)[0];
    let proxy = entities_with::<AnimatedBoxState>(&mut app)[0];

    click_button(&mut app, "Repeat ×2");
    run_frames(&mut app, 24);

    let value = app
        .world()
        .entity(controller)
        .get::<AnimationControllerState>()
        .unwrap()
        .value();
    assert!(
        value.abs() < 0.05,
        "controller must end dismissed, got {value}"
    );
    let width = app
        .world()
        .entity(proxy)
        .get::<AnimatedBoxState>()
        .unwrap()
        .width_value()
        .unwrap_or(-1.0);
    assert!(
        (width - 42.0).abs() < 3.0,
        "proxy must return to its empty 42px width after the reverse repeat leg, got {width}"
    );
}

/// FND-M19 batch 12: Reverse from a partial value must take the
/// proportional time (value x duration), on proxy and controller alike.
#[test]
fn animation_controller_reverse_proxy_duration_is_proportional() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-animationcontroller");
    let controller = entities_with::<AnimationControllerState>(&mut app)[0];
    let proxy = entities_with::<AnimatedBoxState>(&mut app)[0];

    click_button(&mut app, "Forward");
    run_frames(&mut app, 6); // ~0.6s of 1.2s -> value ~0.5
    let value = app
        .world()
        .entity(controller)
        .get::<AnimationControllerState>()
        .unwrap()
        .value();
    assert!(
        (0.35..0.65).contains(&value),
        "expected a partial controller value, got {value}"
    );

    click_button(&mut app, "Reverse");
    let duration = app
        .world()
        .entity(proxy)
        .get::<AnimatedBoxState>()
        .unwrap()
        .width_timed
        .as_ref()
        .map(|curve| curve.duration_secs)
        .unwrap_or(-1.0);
    assert!(
        (duration - 1.2 * value).abs() < 0.2,
        "reverse proxy duration {duration} must be proportional to value {value} (not a full 1.2s)"
    );
}

/// FND-M19 batch 12: Fling is a spring simulation, so the proxy must
/// be spring-driven too, not a fixed 0.5s timed tween.
#[test]
fn animation_controller_fling_proxy_uses_spring() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-animationcontroller");
    let proxy = entities_with::<AnimatedBoxState>(&mut app)[0];
    click_button(&mut app, "Fling");
    let driver = app
        .world()
        .entity(proxy)
        .get::<AnimatedBoxState>()
        .unwrap()
        .driver;
    assert!(
        driver.is_spring(),
        "fling proxy must use a spring driver, got {driver:?}"
    );
}

/// Batch 13 S1: the preview stage must fill the panel width instead
/// of leaving a dead strip on the right.
#[test]
fn stage_fills_panel_width() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-fadetransition");
    let out: Arc<Mutex<Vec<(Entity, Val)>>> = Arc::new(Mutex::new(Vec::new()));
    let cloned = out.clone();
    let _ =
        app.world_mut()
            .run_system_once(move |query: Query<(Entity, &Node, &BackgroundColor)>| {
                *cloned.lock().unwrap() = query
                    .iter()
                    .filter(|(_, _, bg)| bg.0 == PANEL_LIGHT)
                    .map(|(entity, node, _)| (entity, node.width))
                    .collect();
            });
    let stages = out.lock().unwrap().clone();
    assert!(
        stages
            .iter()
            .any(|(_, width)| *width == Val::Percent(100.0)),
        "stage must be full panel width, got {stages:?}"
    );
}

/// Batch 13 S2: sample buttons must keep the 48dp minimum touch
/// target instead of shrink-wrapping below it.
#[test]
fn buttons_meet_min_touch_target() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-fadetransition");
    let buttons = entities_with::<InkWellMarker>(&mut app);
    assert!(!buttons.is_empty());
    for button in buttons {
        let node = app.world().entity(button).get::<Node>().unwrap();
        let min_height_ok = matches!(node.min_height, Val::Px(v) if v >= 48.0);
        assert!(
            min_height_ok,
            "button {button:?} min_height must be >=48dp, got {:?}",
            node.min_height
        );
    }
}

/// Batch 13 S4 (sample side): sample buttons must be tab stops.
#[test]
fn buttons_are_tab_stops() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-fadetransition");
    let buttons = entities_with::<InkWellMarker>(&mut app);
    assert!(!buttons.is_empty());
    for button in buttons {
        assert_eq!(
            app.world()
                .get::<bevy::input_focus::tab_navigation::TabIndex>(button),
            Some(&bevy::input_focus::tab_navigation::TabIndex(0)),
            "sample button {button:?} must carry TabIndex(0)"
        );
    }
}

/// Batch 13 S3: tile labels on accent fills must reach WCAG AA
/// contrast (>= 4.5:1) against their tile colour.
#[test]
fn tile_text_contrast_on_accent() {
    for route in [
        "foundation-animatedbox",
        "foundation-animatedscale",
        "foundation-animatedslide",
        "foundation-animatedtransformstate-transform-interpolation",
    ] {
        let mut app = minimal_app();
        spawn_sample(&mut app, route);
        run_frames(&mut app, 2);
        let mut checked = 0_usize;
        for (text_entity, _) in texts(&mut app) {
            let Some(text_color) = app.world().entity(text_entity).get::<TextColor>() else {
                continue;
            };
            let Some(parent) = app
                .world()
                .entity(text_entity)
                .get::<ChildOf>()
                .map(|child_of| child_of.0)
            else {
                continue;
            };
            let Some(bg) = app.world().get::<BackgroundColor>(parent) else {
                continue;
            };
            let ratio = contrast(text_color.0, bg.0);
            checked += 1;
            assert!(
                ratio >= 4.5,
                "{route}: text {:?} on {:?} contrast {ratio:.2} < 4.5",
                text_color.0,
                bg.0
            );
        }
        assert!(checked > 0, "{route}: no tile text pair found");
    }
}

/// Batch 13 S5: a completion message must not erase the last values
/// from the single status line.
#[test]
fn completion_preserves_status_values() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-fadetransition");
    click_button(&mut app, "Fade out (handle 0.15)");
    run_frames(&mut app, 8);
    let preserved = texts(&mut app)
        .iter()
        .any(|(_, text)| text.contains("handle 0.15") && text.to_lowercase().contains("complete"));
    assert!(
        preserved,
        "status line must keep the last value next to the completion note, got {:?}",
        texts(&mut app)
    );
}

/// FND-M20 batch 13: the UI must say the controller-bound handle has
/// no visible tile (no host stepper is registered).
#[test]
fn controller_bound_handle_labelled_not_visualized() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-animationvalue-explicit-handles");
    assert!(
        any_text_contains(&mut app, "not visualized"),
        "heading/intro must disclose that the bound handle is not visualized, got {:?}",
        texts(&mut app)
    );
}

/// FND-M25 batch 13: the curved handle tile must be labelled as the
/// static 0.80 tile it is.
#[test]
fn curved_handle_labelled_static() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-easingcurve-curvedanimation");
    assert!(
        texts(&mut app)
            .iter()
            .any(|(_, text)| text.contains("static") && text.contains("0.80")),
        "curved tile must be labelled static at 0.80, got {:?}",
        texts(&mut app)
    );
}

/// FND-M26 batch 13: the first Probe click must show the first
/// sample time t=0.05.
#[test]
fn probe_first_click_shows_t_0_05() {
    let mut app = minimal_app();
    spawn_sample(&mut app, "foundation-springs-simulations");
    click_button(&mut app, "Probe SpringSimulation");
    assert!(
        any_text_contains(&mut app, "t=0.05"),
        "first probe click must show t=0.05, got {:?}",
        texts(&mut app)
    );
}

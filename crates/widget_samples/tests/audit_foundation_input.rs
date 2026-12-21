//! Audit regression tests for the foundation Input samples (batches 07/08,
//! FND-I02..I16). Each test spawns the real sample route headlessly and
//! asserts the expectation from the audit report / docs. Tests that need a
//! shared-code change outside the sample directories stay red on purpose
//! and are listed as handoffs in the fix report.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![cfg(feature = "cat-foundation-input")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use bevy::app::App;
use bevy::ecs::event::{EntityEvent, Event};
use bevy::ecs::hierarchy::ChildOf;
use bevy::input_focus::{FocusCause, FocusGained, FocusLost};
use bevy::prelude::*;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::{AlignItems, JustifyContent, Val};
use bevy_ui_foundation::{
    ActionInvoked, DismissibleState, FlexContainerNode, GestureActivated, GestureDragUpdated,
    MainAxisSize, MouseRegionEntered, MouseRegionHovered, OverlayHost, OverlayPortal,
};
use std::time::Duration;

use widget_samples::runtime::{SampleContext, SampleEnv};

fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
    app.insert_resource(Assets::<Mesh>::default());
    app.insert_resource(Assets::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>::default());
    #[cfg(feature = "runtime-material")]
    app.add_plugins(bevy_ui_material::Md3Plugin);
    #[cfg(feature = "runtime-cupertino")]
    app.add_plugins(bevy_ui_cupertino::CupertinoPlugin);
    app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app
}

fn spawn_sample(app: &mut App, route: &str) {
    let env = SampleEnv::default();
    #[cfg(feature = "runtime-material")]
    let md3_theme = app.world().resource::<bevy_ui_material::Md3Theme>().clone();
    #[cfg(feature = "runtime-cupertino")]
    let cupertino_theme = app
        .world()
        .resource::<bevy_ui_cupertino::CupertinoThemeData>()
        .clone();
    {
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(960.0),
                height: Val::Px(1200.0),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .id();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent,
            env: &env,
            #[cfg(feature = "runtime-material")]
            md3_theme: &md3_theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &cupertino_theme,
        };
        assert!(
            widget_samples::samples::foundation::input::spawn(route, &mut cx),
            "sample route {route} should spawn"
        );
    }
    app.world_mut().flush();
    app.update();
}

fn all_texts(app: &mut App) -> Vec<String> {
    let mut query = app.world_mut().query::<&Text>();
    query.iter(app.world()).map(|t| t.0.clone()).collect()
}

fn text_entity(app: &mut App, exact: &str) -> Entity {
    let mut query = app.world_mut().query::<(Entity, &Text)>();
    let found = query
        .iter(app.world())
        .find(|(_, t)| t.0 == exact)
        .map(|(e, _)| e);
    found.unwrap_or_else(|| panic!("text {exact:?} should exist; texts: {:?}", all_texts(app)))
}

fn parent_of(app: &App, entity: Entity) -> Entity {
    app.world()
        .get::<ChildOf>(entity)
        .map_or(Entity::PLACEHOLDER, |c| c.parent())
}

/// Entity hosting a text label (button/card/row surface).
fn surface_of_label(app: &mut App, label: &str) -> Entity {
    let text = text_entity(app, label);
    parent_of(app, text)
}

fn trigger<E>(app: &mut App, event: E)
where
    E: EntityEvent + Event,
    for<'a> <E as Event>::Trigger<'a>: Default,
{
    app.world_mut().trigger(event);
    app.world_mut().flush();
    app.update();
}

fn contrast_ratio(a: Color, b: Color) -> f32 {
    fn luminance(color: Color) -> f32 {
        let c = color.to_srgba();
        let lin = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.red) + 0.7152 * lin(c.green) + 0.0722 * lin(c.blue)
    }
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn label_contrast(app: &mut App, label: &str) -> f32 {
    let text_ent = text_entity(app, label);
    let fg = app
        .world()
        .get::<TextColor>(text_ent)
        .map_or(Color::WHITE, |c| c.0);
    let surface = parent_of(app, text_ent);
    let bg = app
        .world()
        .get::<BackgroundColor>(surface)
        .map(|c| c.0)
        .unwrap_or_else(|| panic!("surface of {label:?} should have a background"));
    contrast_ratio(bg, fg)
}

/// FND-I07 (High): the guarded PopScope dialog must shrink-wrap its content
/// (`MainAxisSize::Min`) instead of stretching over the full portal height.
#[test]
fn popscope_dialog_shrink_wraps() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-popscope");
    let dialog = surface_of_label(&mut app, "Guarded modal");
    let flex = app
        .world()
        .get::<FlexContainerNode>(dialog)
        .expect("dialog should be a flex container");
    assert_eq!(
        flex.main_axis_size,
        MainAxisSize::Min,
        "dialog Column must opt out of MainAxisSize::Max fill"
    );
    let node = app.world().get::<Node>(dialog).expect("dialog node");
    assert_eq!(node.height, Val::Auto);
}

/// FND-I05 (Medium): the OverlayPortal root acts as the scrim, so it must
/// cover the demo area for outside clicks to dismiss. With the shared
/// `fullscreen_scrim` builder option the root is the 100% x 100% scrim and
/// the 220px card is an inner anchored panel portal, so the root is
/// identified by its fullscreen size instead of query order.
#[test]
fn overlayportal_root_is_fullscreen_scrim() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-overlayportal");
    let mut query = app.world_mut().query::<(Entity, &OverlayPortal, &Node)>();
    let portals: Vec<_> = query
        .iter(app.world())
        .map(|(entity, portal, node)| (entity, portal.open, node.width, node.height))
        .collect();
    let scrims: Vec<_> = portals
        .iter()
        .filter(|(_, _, width, height)| {
            *width == Val::Percent(100.0) && *height == Val::Percent(100.0)
        })
        .collect();
    assert_eq!(
        scrims.len(),
        1,
        "exactly one fullscreen scrim portal root expected, got {portals:?}"
    );
    let (_, _, width, height) = scrims[0];
    assert_eq!(
        *width,
        Val::Percent(100.0),
        "portal root (the scrim) should span the full width"
    );
    assert_eq!(
        *height,
        Val::Percent(100.0),
        "portal root (the scrim) should span the full height"
    );
}

/// FND-I06 (Medium): "Bring A to front" must not mount A on its own when
/// nothing is mounted yet.
#[test]
fn overlayhost_bring_to_front_empty_is_noop() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-overlayhost-overlayentry");
    let front = surface_of_label(&mut app, "Bring A to front");
    trigger(&mut app, GestureActivated { entity: front });
    let mut hosts = app.world_mut().query::<&OverlayHost>();
    let host = hosts.iter(app.world()).next().expect("host");
    assert!(
        host.entries().is_empty(),
        "bring-to-front on an empty host must not mount anything"
    );
    assert!(
        all_texts(&mut app)
            .iter()
            .any(|t| t.contains("not mounted")),
        "status should report A is not mounted; texts: {:?}",
        all_texts(&mut app)
    );
}

/// FND-I06 (Medium): "Remove B" must not claim success when B never mounted.
#[test]
fn overlayhost_remove_b_empty_is_noop() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-overlayhost-overlayentry");
    let remove_b = surface_of_label(&mut app, "Remove B");
    trigger(&mut app, GestureActivated { entity: remove_b });
    assert!(
        all_texts(&mut app)
            .iter()
            .any(|t| t.contains("not mounted")),
        "status should report B is not mounted; texts: {:?}",
        all_texts(&mut app)
    );
    assert!(
        !all_texts(&mut app).iter().any(|t| t.contains("Removed B")),
        "empty host must not report a removal; texts: {:?}",
        all_texts(&mut app)
    );
}

/// FND-I06 (Medium): "Remove A" must report the missed removal on an empty
/// host instead of the false-negative "Removed A.".
#[test]
fn overlayhost_remove_a_empty_is_noop() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-overlayhost-overlayentry");
    let remove_a = surface_of_label(&mut app, "Remove A");
    trigger(&mut app, GestureActivated { entity: remove_a });
    assert!(
        all_texts(&mut app)
            .iter()
            .any(|t| t.contains("not mounted")),
        "status should report A is not mounted; texts: {:?}",
        all_texts(&mut app)
    );
    assert!(
        !all_texts(&mut app)
            .iter()
            .any(|t| t.starts_with("Removed A.")),
        "empty host must not report a removal; texts: {:?}",
        all_texts(&mut app)
    );
}

/// FND-I02 (Low): the initial InkWell state readout uses the same format
/// (including "state layer 0.00") as the dynamic reports.
#[test]
fn inkwell_initial_state_text_matches_dynamic_format() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-inkwell");
    assert!(
        all_texts(&mut app)
            .iter()
            .any(|t| t == "Hovered: false · Pressed: false · state layer 0.00"),
        "initial state text should include the state layer; texts: {:?}",
        all_texts(&mut app)
    );
}

/// FND-I03 (Low): after enter + hover, the status still carries the cursor
/// information promised for the entered state.
#[test]
fn mouseregion_hover_keeps_cursor_info() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-mouseregion");
    let region = surface_of_label(&mut app, "Hover me — pointer cursor");
    trigger(&mut app, MouseRegionEntered { entity: region });
    trigger(
        &mut app,
        MouseRegionHovered {
            entity: region,
            position: Vec2::new(10.0, 20.0),
        },
    );
    let texts = all_texts(&mut app);
    assert!(
        texts
            .iter()
            .any(|t| t.contains("pointing hand") && t.contains("(10, 20)")),
        "hover status should keep cursor info and coords; texts: {texts:?}"
    );
}

/// FND-I04 (Low): the EndToStart sample must expose its leave-behind via
/// the secondary background slot (Flutter semantics), keeping a primary
/// background as the API requires one.
#[test]
fn dismissible_end_to_start_uses_secondary_background() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-dismissible");
    let mut query = app.world_mut().query::<&DismissibleState>();
    let state = query
        .iter(app.world())
        .next()
        .expect("dismissible row state should exist");
    assert!(
        state.background.is_some(),
        "primary background slot must be set (secondary requires it)"
    );
    assert!(
        state.secondary_background.is_some(),
        "EndToStart drags expose the secondary background slot"
    );
}

/// FND-I08 (Low): a focused FocusSurface card differs by more than color —
/// it carries a visible border ring.
#[test]
fn focussurface_focus_shows_border_ring() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-focussurface");
    let card = surface_of_label(&mut app, "Alpha");
    trigger(
        &mut app,
        FocusGained {
            entity: card,
            cause: FocusCause::Navigated,
        },
    );
    let node = app.world().get::<Node>(card).expect("card node");
    assert_eq!(
        node.border.top,
        Val::Px(2.0),
        "focused card should gain a 2px border ring"
    );
    let border = app.world().get::<BorderColor>(card).expect("border color");
    assert_eq!(border.top, Color::srgb(0.96, 0.97, 1.0));
    trigger(&mut app, FocusLost { entity: card });
    let node = app.world().get::<Node>(card).expect("card node");
    assert_eq!(
        node.border.top,
        Val::Px(1.0),
        "blur restores the base border"
    );
}

/// Batch 07/08 Q1 (Low): buttons built through the input samples' shared
/// `button()` helper centre their label vertically/horizontally instead of
/// pinning it to the top of the 48dp touch target.
#[test]
fn shared_buttons_centre_their_label() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-overlayportal");
    let button = surface_of_label(&mut app, "Open menu");
    let node = app.world().get::<Node>(button).expect("button node");
    assert_eq!(node.align_items, AlignItems::Center);
    assert_eq!(node.justify_content, JustifyContent::Center);
}

/// Batch 08 Q3 (Low): white labels on the ACCENT / PURPLE / ACCENT2 demo
/// surfaces meet the 4.5:1 contrast minimum for small text.
#[test]
fn accent_surfaces_meet_contrast_minimum() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-mouseregion");
    let accent = label_contrast(&mut app, "Hover me — pointer cursor");
    assert!(
        accent >= 4.5,
        "white on ACCENT should be >= 4.5:1, got {accent:.2}"
    );

    let mut app = test_app();
    spawn_sample(&mut app, "foundation-leaderlink-followerlink");
    let purple = label_contrast(&mut app, "Drag leader");
    assert!(
        purple >= 4.5,
        "white on PURPLE should be >= 4.5:1, got {purple:.2}"
    );
    let accent2 = label_contrast(&mut app, "Follower");
    assert!(
        accent2 >= 4.5,
        "white on ACCENT2 should be >= 4.5:1, got {accent2:.2}"
    );
}

/// FND-I10 (Low): the Shortcuts status line shows the current value
/// initially and preserves it across refocus.
#[test]
fn shortcuts_status_always_shows_value() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-shortcuts");
    assert!(
        all_texts(&mut app).iter().any(|t| t.contains("value 0")),
        "initial status should show value 0; texts: {:?}",
        all_texts(&mut app)
    );
    let card = surface_of_label(&mut app, "Shortcut surface · K / J / Shift+R");
    let shortcuts = parent_of(&mut app, card);
    trigger(
        &mut app,
        ActionInvoked {
            entity: shortcuts,
            intent: "increment".to_owned(),
        },
    );
    assert!(
        all_texts(&mut app).iter().any(|t| t.contains("value 1")),
        "status should show value 1 after increment; texts: {:?}",
        all_texts(&mut app)
    );
    trigger(
        &mut app,
        FocusGained {
            entity: card,
            cause: FocusCause::Navigated,
        },
    );
    assert!(
        all_texts(&mut app).iter().any(|t| t.contains("value 1")),
        "refocus must preserve value 1; texts: {:?}",
        all_texts(&mut app)
    );
}

/// Batch 08 Q4 (partial, Low): toggling feedback off keeps the request
/// count visible in the status line instead of dropping it.
#[test]
fn feedback_toggle_keeps_count_visible() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-feedbackrequested");
    let toggle = surface_of_label(&mut app, "Toggle feedback on / off");
    trigger(&mut app, GestureActivated { entity: toggle });
    assert!(
        all_texts(&mut app).iter().any(|t| t.contains("count = 0")),
        "toggle status should keep the count; texts: {:?}",
        all_texts(&mut app)
    );
}

/// FND-I15 (Medium): dragging the leader to the bottom edge keeps the
/// follower (leader centre + 18 offset + 32 height) inside the 200px stage.
#[test]
fn leaderlink_follower_stays_inside_stage_at_bottom_edge() {
    let mut app = test_app();
    spawn_sample(&mut app, "foundation-leaderlink-followerlink");
    let mut query = app.world_mut().query::<(Entity, &Node)>();
    let leader = query
        .iter(app.world())
        .find(|(_, node)| matches!(node.top, Val::Px(24.0)) && matches!(node.left, Val::Px(24.0)))
        .map(|(e, _)| e)
        .expect("leader entity should exist at (24, 24)");
    trigger(
        &mut app,
        GestureDragUpdated {
            entity: leader,
            global_position: Vec2::ZERO,
            local_position: Vec2::ZERO,
            delta: Vec2::new(0.0, 1000.0),
            source_timestamp_secs: 0.0,
        },
    );
    let node = app.world().get::<Node>(leader).expect("leader node");
    let top = match node.top {
        Val::Px(v) => v,
        other => panic!("leader top should be px, got {other:?}"),
    };
    let follower_bottom = top + 22.0 + 18.0 + 32.0;
    assert!(
        follower_bottom <= 200.0,
        "follower bottom {follower_bottom} must stay inside the 200px stage (leader top {top})"
    );
}

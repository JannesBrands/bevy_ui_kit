//! Audit regression tests for Batch 19 (Material Communication samples
//! MD3-C01..MD3-C09). Each test names the audit finding it pins. Tests spawn
//! the real samples headlessly (real `UiPlugin` layout, foundation opacity
//! propagation, `Md3Plugin`) with a manually stepped clock.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    missing_docs
)]

use std::time::Duration;

use bevy::app::App;
use bevy::asset::AssetApp as _;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::*;
use bevy::time::{Time, TimeUpdateStrategy, Virtual};
use bevy::ui::ComputedNode;
use bevy::ui_widgets::Button as UiWidgetButton;
#[cfg(feature = "runtime-cupertino")]
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_foundation::UiFoundationPlugin;
use bevy_ui_foundation::display::{EffectiveOpacity, UiOpacity};
use bevy_ui_material::Md3ActionPaintedSurface;
use bevy_ui_material::Md3Plugin;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::communication::{
    Md3SnackbarEntry, Md3SnackbarQueue, Md3SnackbarTransition, Md3TooltipState, Md3TooltipSurface,
};
use bevy_ui_material::core::events::Activate;
use widget_samples::runtime::{SampleContext, SampleEnv};

/// Builds a headless app mirroring `widget_samples::runtime::run` plugin-wise
/// (foundation + material + real UI layout) and spawns the sample `route`
/// under a fixed 960x1200 root. The clock is frozen at zero duration.
fn sample_app(route: &str) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::camera::visibility::VisibilityPlugin,
        AssetPlugin::default(),
        bevy::input::InputPlugin,
        PickingPlugin,
        InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        UiFoundationPlugin,
        Md3Plugin,
    ));
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.init_asset::<Mesh>();
    app.init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    // Real fonts, installed like the sample runtime, so text measurements
    // match the rendered sample (Inter rather than the ASCII fallback).
    {
        use bevy::asset::AssetId;
        use bevy::text::Font;
        let _ = app.world_mut().resource_mut::<Assets<Font>>().insert(
            AssetId::default(),
            Font::from_bytes(include_bytes!("../../../assets/fonts/Inter-Variable.ttf").to_vec()),
        );
        let inter = app
            .world_mut()
            .resource_mut::<Assets<Font>>()
            .add(Font::from_bytes(
                include_bytes!("../../../assets/fonts/Inter-Variable.ttf").to_vec(),
            ));
        app.world_mut()
            .insert_resource(bevy_ui_material::Md3TextFontOverride::new(inter));
    }
    app.update();

    let theme = app.world().resource::<Md3Theme>().clone();
    #[cfg(feature = "runtime-cupertino")]
    let cupertino = CupertinoThemeData::default();
    let env = SampleEnv::default();
    let mut commands = app.world_mut().commands();
    let root = commands
        .spawn(Node {
            width: Val::Px(960.0),
            height: Val::Px(1200.0),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .id();
    let spawned = widget_samples::samples::material::communication::spawn(
        route,
        &mut SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            md3_theme: &theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &cupertino,
        },
    );
    assert!(spawned, "sample route {route} should spawn");
    app.world_mut().flush();
    // A few zero-delta frames so layout/opacity propagation settle.
    for _ in 0..3 {
        app.update();
    }
    app
}

/// Advances the manual clock by `secs` for exactly one frame.
fn pump(app: &mut App, secs: f32) {
    app.world_mut()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            secs.max(0.0),
        )));
    app.update();
    app.world_mut()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
}

/// First entity whose `Text` equals `needle` exactly.
fn find_text(app: &mut App, needle: &str) -> Entity {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Text)>();
    query
        .iter(world)
        .find_map(|(entity, text)| (text.0 == needle).then_some(entity))
        .unwrap_or_else(|| panic!("text {needle:?} not found"))
}

/// All text entities whose content contains `needle`.
fn find_texts_containing(app: &mut App, needle: &str) -> Vec<(Entity, String)> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Text)>();
    query
        .iter(world)
        .filter_map(|(entity, text)| text.0.contains(needle).then_some((entity, text.0.clone())))
        .collect()
}

/// Walks `ChildOf` ancestors from `entity` (excluding itself), nearest first.
fn ancestors(app: &App, entity: Entity) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut cursor = entity;
    for _ in 0..32 {
        let Some(parent) = app.world().get::<ChildOf>(cursor).map(ChildOf::parent) else {
            break;
        };
        out.push(parent);
        cursor = parent;
    }
    out
}

/// Laid-out size in logical pixels.
fn computed_size(app: &App, entity: Entity) -> Vec2 {
    app.world()
        .get::<ComputedNode>(entity)
        .map_or(Vec2::ZERO, |computed| {
            computed.size() * computed.inverse_scale_factor
        })
}

fn button_root_for_label(app: &mut App, label: &str) -> Entity {
    let text_entity = find_text(app, label);
    if let Some(root) = ancestors(app, text_entity)
        .into_iter()
        .find(|a| app.world().get::<Md3ActionPaintedSurface>(*a).is_some())
    {
        return root;
    }
    // Fallback: nearest ancestor carrying a UiWidgetButton.
    ancestors(app, text_entity)
        .into_iter()
        .find(|a| app.world().get::<UiWidgetButton>(*a).is_some())
        .unwrap_or_else(|| panic!("button root for {label:?} not found"))
}

fn button_painted_for_label(app: &mut App, label: &str) -> Entity {
    let root = button_root_for_label(app, label);
    app.world()
        .get::<Md3ActionPaintedSurface>(root)
        .map_or(root, |marker| marker.painted)
}

/// Triggers the semantic `Activate` event on `entity` and runs one frame.
fn activate(app: &mut App, entity: Entity) {
    app.world_mut().trigger(Activate { entity });
    app.update();
}

/// Finds a snackbar surface by entry message.
fn snackbar_surface(app: &mut App, message: &str) -> Option<Entity> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Md3SnackbarEntry)>();
    query
        .iter(world)
        .find_map(|(entity, entry)| (entry.message == message).then_some(entity))
}

/// Audit A: sample action buttons must stay single-line with uniform height.
/// The longest control label of each route is laid out under a 960px root;
/// its label text must not wrap (height of one 14sp line) and the painted
/// button must not grow past the single-line painted height.
#[test]
fn audit_a_sample_action_buttons_stay_single_line() {
    let cases: &[(&str, &[&str])] = &[
        ("material-md3badge", &["Add message", "Toggle dot"]),
        (
            "material-md3banner",
            &["Dismiss first banner", "Restore first banner"],
        ),
        ("material-md3circleavatar", &["Switch profile"]),
        (
            "material-md3progressindicator",
            &["Advance 10%", "Toggle indeterminate"],
        ),
        ("material-md3loadingindicator", &["Pause all", "Resume all"]),
        (
            "material-md3refreshindicator",
            &["Pull 50%", "Arm pull", "Cancel pull"],
        ),
        (
            "material-md3snackbar",
            &["Fixed + action", "Floating + action + close"],
        ),
        (
            "material-md3snackbarqueue",
            &["Advance timer 5 s", "Dismiss current"],
        ),
        ("material-md3tooltip", &["Dismiss all tooltips"]),
    ];
    for (route, labels) in cases {
        let mut app = sample_app(route);
        for label in *labels {
            let text_entity = find_text(&mut app, label);
            let text_size = computed_size(&app, text_entity);
            let painted = button_painted_for_label(&mut app, label);
            let painted_size = computed_size(&app, painted);
            eprintln!("A {route} {label:?}: text={text_size:?} painted={painted_size:?}");
            assert!(
                text_size.y <= 24.0,
                "A: {route} button {label:?} label wraps to multiple lines \
                 (text height {:.1}px > one 14sp line)",
                text_size.y
            );
            assert!(
                painted_size.y <= 56.0,
                "A: {route} button {label:?} painted height {:.1}px exceeds \
                 single-line height (row mates will sit at uneven heights)",
                painted_size.y
            );
        }
    }
}

/// Audit C01-1: badge variant captions must be single-line. The two long
/// captions wrapped in 72px columns in the audit screenshot.
#[test]
fn audit_c01_badge_captions_stay_single_line() {
    let mut app = sample_app("material-md3badge");
    for caption in ["Overflow 999+", "Custom colour", "Count 12"] {
        let entity = find_text(&mut app, caption);
        let size = computed_size(&app, entity);
        eprintln!("C01 {caption:?}: {size:?}");
        assert!(
            size.y <= 20.0,
            "C01-1: caption {caption:?} wraps (height {:.1}px) in its badge column",
            size.y
        );
    }
}

/// Audit C04-1: after toggling to indeterminate, the interactive section
/// heading and caption must follow the mode instead of staying statically
/// "determinate".
#[test]
fn audit_c04_heading_follows_indeterminate_toggle() {
    let mut app = sample_app("material-md3progressindicator");
    let toggle = button_root_for_label(&mut app, "Toggle indeterminate");
    activate(&mut app, toggle);

    let headings = find_texts_containing(&mut app, "Interactive");
    eprintln!("C04 headings after toggle: {headings:?}");
    assert!(
        headings
            .iter()
            .any(|(_, text)| text == "Interactive indeterminate linear"),
        "C04-1: heading must switch to indeterminate wording, got {headings:?}"
    );
    let captions = find_texts_containing(&mut app, "Animated linear progress bar");
    eprintln!("C04 captions after toggle: {captions:?}");
    assert!(
        captions
            .iter()
            .any(|(_, text)| text.contains("indeterminate")),
        "C04-1: caption must switch to indeterminate wording, got {captions:?}"
    );

    // Toggling back restores determinate wording.
    activate(&mut app, toggle);
    let headings = find_texts_containing(&mut app, "Interactive");
    assert!(
        headings
            .iter()
            .any(|(_, text)| text == "Interactive determinate linear"),
        "C04-1: heading must switch back to determinate wording, got {headings:?}"
    );
}

/// Shared visibility expectation for a shown snackbar surface (C07-1/C08-1):
/// entrance complete, local + effective opacity 1, opaque background,
/// laid-out height of a real bar.
fn assert_snackbar_visible(app: &App, surface: Entity, what: &str) {
    let transition = app
        .world()
        .get::<Md3SnackbarTransition>(surface)
        .copied()
        .expect("snackbar transition");
    let local = app.world().get::<UiOpacity>(surface).map_or(-1.0, |o| o.0);
    let effective = app
        .world()
        .get::<EffectiveOpacity>(surface)
        .map_or(-1.0, |o| o.0);
    let bg_alpha = app
        .world()
        .get::<BackgroundColor>(surface)
        .map_or(-1.0, |c| c.0.alpha());
    let size = computed_size(app, surface);
    eprintln!(
        "{what}: enter={:.3} local_opacity={local} effective={effective} bg_alpha={bg_alpha} size={size:?} node_height={:?}",
        transition.enter,
        app.world().get::<Node>(surface).map(|n| n.height)
    );
    assert!(
        transition.enter >= 0.999,
        "{what}: entrance must be complete, enter={}",
        transition.enter
    );
    assert!(
        local >= 0.99,
        "{what}: UiOpacity must reach 1 after entrance, got {local}"
    );
    assert!(
        effective >= 0.99,
        "{what}: EffectiveOpacity must reach 1 after entrance, got {effective}"
    );
    assert!(
        bg_alpha >= 0.99,
        "{what}: surface BackgroundColor must be opaque after entrance, alpha={bg_alpha}"
    );
    assert!(
        size.y >= 40.0,
        "{what}: surface must lay out at bar height (>=40px), got {:.1}",
        size.y
    );
}

/// Audit C07-1: the initially shown floating snackbar (status pill claims
/// "Snackbar shown: Message archived") must actually be visible.
#[test]
fn audit_c07_shown_snackbar_is_visible() {
    let mut app = sample_app("material-md3snackbar");
    for _ in 0..10 {
        pump(&mut app, 0.1);
    }
    pump(&mut app, 0.0);
    let surface = snackbar_surface(&mut app, "Message archived")
        .expect("C07-1: initial snackbar surface must exist");
    assert_snackbar_visible(&app, surface, "C07-1");
}

/// Audit C08-1: the queue front bar (status pill claims
/// "Queue front #0 shown: Draft saved") must actually be visible.
#[test]
fn audit_c08_queue_front_is_visible() {
    let mut app = sample_app("material-md3snackbarqueue");
    for _ in 0..10 {
        pump(&mut app, 0.1);
    }
    pump(&mut app, 0.0);
    let surface =
        snackbar_surface(&mut app, "Draft saved").expect("C08-1: queue front surface must exist");
    assert_snackbar_visible(&app, surface, "C08-1");
}

/// Audit C07-2: a standalone close-only snackbar (persist=false, default
/// 4s duration) must expire on its own after its visible duration, like
/// the queue resource does for queued entries.
#[test]
fn audit_c07_standalone_close_only_snackbar_expires() {
    let mut app = sample_app("material-md3snackbar");
    let trigger = button_root_for_label(&mut app, "Fixed + close");
    activate(&mut app, trigger);
    let surface = snackbar_surface(&mut app, "Connection restored")
        .expect("C07-2: Fixed + close surface must spawn");
    // Entrance (0.25s) plus the 4s visible duration, then exit (0.25s).
    for _ in 0..20 {
        pump(&mut app, 0.5);
    }
    pump(&mut app, 0.0);
    let still_there = app.world().get::<Md3SnackbarEntry>(surface).is_some();
    let exiting = app
        .world()
        .get::<Md3SnackbarTransition>(surface)
        .is_some_and(|t| t.exiting);
    let status = find_texts_containing(&mut app, "Dismissed");
    eprintln!("C07-2 after >10s: surface_alive={still_there} exiting={exiting} status={status:?}");
    assert!(
        !still_there || exiting || !status.is_empty(),
        "C07-2: non-persistent standalone snackbar must expire after its \
         duration (surface must despawn or begin exit)"
    );
}

/// Audit C08-2 (evidence for the doc-only clarification): the queue demo
/// drives a *local* queue instance — the plugin resource stays empty and
/// the front entry only advances via the manual "Advance timer 5 s"
/// button, never by wall-clock timer expiry.
#[test]
fn audit_c08_demo_uses_manual_timer_mechanics() {
    let mut app = sample_app("material-md3snackbarqueue");
    for _ in 0..10 {
        pump(&mut app, 0.1);
    }
    // 6 more seconds of real pump time: the standalone front bar expires
    // after its 4 s duration and the local FIFO advances to the next entry.
    for _ in 0..12 {
        pump(&mut app, 0.5);
    }
    let resource_len = app.world().resource::<Md3SnackbarQueue>().len();
    assert_eq!(
        resource_len, 0,
        "C08-2 evidence: demo front lives in a local queue, plugin resource stays empty"
    );
    assert!(
        snackbar_surface(&mut app, "Draft saved").is_none(),
        "C08-2: the first standalone front bar must auto-expire after 4 s"
    );
    assert!(
        snackbar_surface(&mut app, "Changes synced").is_some(),
        "C08-2: after the first auto-expiry the local FIFO must show the next entry"
    );

    // Manual advance still expires the current (second) entry and clears the
    // local FIFO.
    let advance = button_root_for_label(&mut app, "Advance timer 5 s");
    activate(&mut app, advance);
    pump(&mut app, 1.0);
    assert!(
        snackbar_surface(&mut app, "Changes synced").is_none(),
        "C08-2: manual Advance timer 5 s must dismiss the current entry"
    );
}

/// Audit C09-1: the rich tooltip card for "Rich with actions" must lay out
/// at a width that keeps its supporting text on one line (no three-line
/// squeeze into ~150px), and be fully opaque once shown.
#[test]
fn audit_c09_rich_tooltip_card_has_readable_width() {
    let mut app = sample_app("material-md3tooltip");
    let text_entity = find_text(&mut app, "Rich with actions");
    let trigger = ancestors(&app, text_entity)
        .into_iter()
        .find(|a| app.world().get::<UiWidgetButton>(*a).is_some())
        .expect("rich-actions trigger");
    app.world_mut()
        .entity_mut(trigger)
        .insert(PickingInteraction::Hovered);
    // Hover delay 0.3s + fade-in, in small steps.
    for _ in 0..10 {
        pump(&mut app, 0.1);
    }
    pump(&mut app, 0.0);

    let (surface, visible) = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Md3TooltipState)>();
        query
            .iter(world)
            .find_map(|(entity, state)| {
                (state.supporting_text() == "Both action links are real buttons.")
                    .then_some((entity, state.is_visible()))
            })
            .expect("C09-1: rich actions tooltip state")
    };
    let _ = app.world().get::<Md3TooltipSurface>(surface);
    let size = computed_size(&app, surface);
    let supporting = find_text(&mut app, "Both action links are real buttons.");
    let supporting_size = computed_size(&app, supporting);
    let opacity = app.world().get::<UiOpacity>(surface).map_or(-1.0, |o| o.0);
    eprintln!(
        "C09-1: visible={visible} card={size:?} supporting={supporting_size:?} opacity={opacity}"
    );
    assert!(visible, "C09-1: rich tooltip must show on hover");
    assert!(
        supporting_size.y <= 24.0,
        "C09-1: supporting text must stay on one line (height {:.1}px), card width {:.1}px",
        supporting_size.y,
        size.x
    );
    assert!(
        size.x >= 250.0,
        "C09-1: rich card must lay out near its text width (>=250px), got {:.1}px",
        size.x
    );
    assert!(
        opacity >= 0.99,
        "C09-1: shown rich card must be opaque, UiOpacity={opacity}"
    );
}

/// Audit C09-1 follow-up: the rich tooltip card must size to its content
/// rather than keeping the 440 px audit workaround, which was much wider
/// than the text and overflowed narrow viewports.
#[test]
fn audit_c09_rich_tooltip_card_is_not_oversized() {
    let mut app = sample_app("material-md3tooltip");
    let text_entity = find_text(&mut app, "Rich with actions");
    let trigger = ancestors(&app, text_entity)
        .into_iter()
        .find(|a| app.world().get::<UiWidgetButton>(*a).is_some())
        .expect("rich-actions trigger");
    app.world_mut()
        .entity_mut(trigger)
        .insert(PickingInteraction::Hovered);
    for _ in 0..10 {
        pump(&mut app, 0.1);
    }
    let surface = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Md3TooltipState)>();
        query
            .iter(world)
            .find_map(|(entity, state)| {
                (state.supporting_text() == "Both action links are real buttons.").then_some(entity)
            })
            .expect("rich-actions tooltip surface")
    };
    let size = computed_size(&app, surface);
    assert!(
        size.x <= 320.0,
        "C09: rich tooltip card must fit its content and a 320px viewport, got {:.1}px wide",
        size.x
    );
}

/// Audit C09-1 follow-up: the rich tooltip action links must be reachable
/// from the trigger. Moving the pointer from the trigger to the card crosses
/// the 24 dp gap; the surface must resume while the pointer is over it, and
/// clicking an action link must dismiss the tooltip with the Action reason.
#[test]
fn audit_c09_rich_tooltip_action_link_is_reachable_from_trigger() {
    let mut app = sample_app("material-md3tooltip");
    let trigger_text = find_text(&mut app, "Rich with actions");
    let trigger = ancestors(&app, trigger_text)
        .into_iter()
        .find(|a| app.world().get::<UiWidgetButton>(*a).is_some())
        .expect("rich-actions trigger");
    let surface = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Md3TooltipState)>();
        query
            .iter(world)
            .find_map(|(entity, state)| {
                (state.supporting_text() == "Both action links are real buttons.").then_some(entity)
            })
            .expect("rich-actions tooltip surface")
    };
    let action_text = find_text(&mut app, "Learn more");
    let action_button = ancestors(&app, action_text)
        .into_iter()
        .find(|a| app.world().get::<UiWidgetButton>(*a).is_some())
        .expect("rich-actions Learn more button");

    app.world_mut()
        .entity_mut(trigger)
        .insert(PickingInteraction::Hovered);
    for _ in 0..5 {
        pump(&mut app, 0.1);
    }
    assert!(
        app.world()
            .get::<Md3TooltipState>(surface)
            .is_some_and(Md3TooltipState::is_visible),
        "C09: hovering the trigger shows the rich tooltip"
    );

    // One frame with the pointer in the gap between trigger and card.
    app.world_mut()
        .entity_mut(trigger)
        .insert(PickingInteraction::None);
    pump(&mut app, 0.016);
    // The pointer reaches the tooltip card. (The widget-level test covers
    // the action button blocking the surface hit and Bevy's Hovered marker
    // keeping the surface hovered in that case.)
    app.world_mut()
        .entity_mut(surface)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.016);
    assert!(
        app.world()
            .get::<Md3TooltipState>(surface)
            .is_some_and(Md3TooltipState::is_visible),
        "C09: the rich tooltip stays visible when the pointer moves onto its action"
    );

    app.world_mut().trigger(Activate {
        entity: action_button,
    });
    pump(&mut app, 0.0);
    assert!(
        app.world()
            .get::<Md3TooltipState>(surface)
            .is_some_and(|state| !state.is_visible()),
        "C09: activating Learn more dismisses the rich tooltip"
    );
    assert!(
        find_texts_containing(&mut app, "Action tooltip dismissed (Action)").len() == 1,
        "C09: status pill reports the action dismissal; texts: {:?}",
        find_texts_containing(&mut app, "tooltip")
    );
}

/// Audit C09 interaction: Dismiss all tooltips clears the visible surface,
/// reports the status, and latches the hovered trigger until the pointer
/// leaves and re-enters.
#[test]
fn audit_c09_dismiss_all_button_clears_tooltips() {
    use bevy_ui_material::components::actions::buttons::CommonButton;

    let mut app = sample_app("material-md3tooltip");
    let trigger_text = find_text(&mut app, "Rich");
    let trigger = ancestors(&app, trigger_text)
        .into_iter()
        .find(|a| app.world().get::<UiWidgetButton>(*a).is_some())
        .expect("Rich trigger");
    let surface = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Md3TooltipState)>();
        query
            .iter(world)
            .find_map(|(entity, state)| {
                (state.supporting_text() == "Supporting text with more detail.").then_some(entity)
            })
            .expect("Rich tooltip surface")
    };
    let dismiss_text = find_text(&mut app, "Dismiss all tooltips");
    let dismiss = ancestors(&app, dismiss_text)
        .into_iter()
        .find(|a| app.world().get::<CommonButton>(*a).is_some())
        .expect("Dismiss all tooltips button");

    app.world_mut()
        .entity_mut(trigger)
        .insert(PickingInteraction::Hovered);
    for _ in 0..4 {
        pump(&mut app, 0.1);
    }
    assert!(
        app.world()
            .get::<Md3TooltipState>(surface)
            .is_some_and(Md3TooltipState::is_visible),
        "C09: hovering Rich shows its tooltip"
    );

    app.world_mut().trigger(Activate { entity: dismiss });
    pump(&mut app, 0.0);
    assert!(
        app.world()
            .get::<Md3TooltipState>(surface)
            .is_some_and(|state| !state.is_visible()),
        "C09: Dismiss all tooltips hides the visible tooltip"
    );
    assert!(
        find_texts_containing(&mut app, "All visible tooltips dismissed").len() == 1,
        "C09: status reports the global dismissal"
    );

    // The still-hovered trigger stays latched until the pointer leaves.
    pump(&mut app, 0.4);
    assert!(
        app.world()
            .get::<Md3TooltipState>(surface)
            .is_some_and(|state| !state.is_visible()),
        "C09: dismissed tooltip does not re-show while the pointer stays"
    );
    app.world_mut()
        .entity_mut(trigger)
        .insert(PickingInteraction::None);
    pump(&mut app, 0.0);
    app.world_mut()
        .entity_mut(trigger)
        .insert(PickingInteraction::Hovered);
    pump(&mut app, 0.4);
    assert!(
        app.world()
            .get::<Md3TooltipState>(surface)
            .is_some_and(Md3TooltipState::is_visible),
        "C09: leaving and re-entering shows the tooltip again"
    );
}

/// Audit C09-2 (not-reproduced probe): all four tooltip triggers are built
/// identically; their label text colors must be identical at rest.
#[test]
fn audit_c09_trigger_text_colors_are_uniform() {
    let mut app = sample_app("material-md3tooltip");
    let expected = app
        .world()
        .resource::<Md3Theme>()
        .color_scheme()
        .on_secondary_container;
    for label in ["Plain", "Rich", "Rich without title", "Rich with actions"] {
        let entity = find_text(&mut app, label);
        let color = app
            .world()
            .get::<TextColor>(entity)
            .map(|c| c.0)
            .unwrap_or_else(|| panic!("trigger {label:?} has no TextColor"));
        eprintln!("C09-2 {label:?} textcolor={color:?} expected={expected:?}");
        assert_eq!(
            color, expected,
            "C09-2: trigger {label:?} rest text colour must be on_secondary_container"
        );
    }
}

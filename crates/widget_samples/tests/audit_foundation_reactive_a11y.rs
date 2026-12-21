//! Audit regression tests for batch 14 (foundation Reactive + A11y samples).
//!
//! Each test spawns the real sample route headlessly (MinimalPlugins +
//! UiFoundationPlugin) and asserts the expectation from the audit report.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::doc_markdown,
    clippy::expect_used,
    clippy::map_unwrap_or,
    clippy::missing_const_for_fn,
    clippy::panic,
    clippy::suboptimal_flops,
    clippy::too_many_lines,
    clippy::unwrap_used
)]

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::text::TextColor;
use bevy_ui_foundation::prelude::{SemanticsProperties, UiFoundationPlugin};
use bevy_ui_foundation::{ExcludeSemanticsNode, GestureActivated, InkWellMarker};
use widget_samples::runtime::{SampleContext, SampleEnv};

fn spawn_sample(route: &str) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, UiFoundationPlugin));
    app.insert_resource(SampleEnv::default());
    let parent = app.world_mut().spawn(Node::default()).id();
    let env = SampleEnv::default();
    #[cfg(feature = "runtime-material")]
    let md3_theme = bevy_ui_material::Md3Theme::default();
    #[cfg(feature = "runtime-cupertino")]
    let cupertino_theme = bevy_ui_cupertino::CupertinoThemeData::default();
    {
        let mut commands = app.world_mut().commands();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent,
            env: &env,
            #[cfg(feature = "runtime-material")]
            md3_theme: &md3_theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &cupertino_theme,
        };
        let spawned = widget_samples::samples::spawn(route, &mut cx);
        assert!(spawned, "route {route} did not spawn");
    }
    app.world_mut().flush();
    app.update();
    app.update();
    app
}

fn texts(world: &mut World) -> Vec<(Entity, String)> {
    let mut query = world.query::<(Entity, &Text)>();
    query
        .iter(world)
        .map(|(entity, text)| (entity, text.0.clone()))
        .collect()
}

fn text_of_child(world: &mut World, parent: Entity) -> Option<String> {
    let mut query = world.query::<(&ChildOf, &Text)>();
    let mut found = None;
    for (child_of, text) in query.iter(world) {
        if child_of.0 == parent {
            found = Some(text.0.clone());
            break;
        }
    }
    found
}

/// Every InkWell demo button must carry button semantics (role + label
/// matching its visible text) and a sequential tab stop, so it is reachable
/// by assistive technology and keyboard (Q-01).
fn assert_buttons_have_semantics_and_tabindex(app: &mut App, route: &str) {
    let world = app.world_mut();
    let button_entities: Vec<Entity> = {
        let mut query = world.query_filtered::<Entity, With<InkWellMarker>>();
        query.iter(world).collect()
    };
    let mut buttons = 0usize;
    for entity in button_entities {
        buttons += 1;
        let label = text_of_child(world, entity)
            .unwrap_or_else(|| panic!("{route}: InkWell button {entity:?} has no text child"));
        let tab_index = world.get::<TabIndex>(entity);
        let props = world.get::<SemanticsProperties>(entity);
        let node = world.get::<bevy::a11y::AccessibilityNode>(entity);
        assert!(
            matches!(tab_index, Some(TabIndex(index)) if *index >= 0),
            "{route}: button {label:?} must have TabIndex >= 0, got {tab_index:?}"
        );
        let props = props
            .unwrap_or_else(|| panic!("{route}: button {label:?} must carry SemanticsProperties"));
        assert_eq!(
            format!("{:?}", props.effective_role()),
            "Button",
            "{route}: button {label:?} must have Button role"
        );
        assert_eq!(
            props.label.as_deref(),
            Some(label.as_str()),
            "{route}: button semantics label must match visible text"
        );
        let node = node
            .unwrap_or_else(|| panic!("{route}: button {label:?} must carry an AccessibilityNode"));
        assert_eq!(
            format!("{:?}", node.0.role()),
            "Button",
            "{route}: button {label:?} AccessibilityNode role must be Button"
        );
        assert_eq!(
            node.0.label(),
            Some(label.as_str()),
            "{route}: button AccessibilityNode label must match visible text"
        );
    }
    assert!(buttons > 0, "{route}: expected at least one InkWell button");
}

#[test]
fn q01_reactive_buttons_have_button_semantics_and_tabindex() {
    let mut app = spawn_sample("foundation-valuenotifier");
    assert_buttons_have_semantics_and_tabindex(&mut app, "foundation-valuenotifier");
}

#[test]
fn q01_a11y_buttons_have_button_semantics_and_tabindex() {
    let mut app = spawn_sample("foundation-excludesemantics");
    assert_buttons_have_semantics_and_tabindex(&mut app, "foundation-excludesemantics");
}

/// FND-R04: the ReactiveEffect rebuild line must be a left-aligned child of
/// the effect column (cross-axis Start), not centered like the shrinking
/// text node is by the Column default.
#[test]
fn fnd_r04_rebuild_text_parent_aligns_start() {
    let mut app = spawn_sample("foundation-reactiveeffect");
    let world = app.world_mut();
    let all = texts(world);
    let rebuild = all
        .iter()
        .find(|(_, text)| text.starts_with("Effect rebuild #"))
        .unwrap_or_else(|| panic!("rebuild text not spawned; texts: {all:?}"));
    let parent = world
        .get::<ChildOf>(rebuild.0)
        .map(|child_of| child_of.0)
        .expect("rebuild text must have a parent");
    let node = world
        .get::<Node>(parent)
        .expect("effect root must have a Node");
    assert_eq!(
        node.align_items,
        AlignItems::FlexStart,
        "effect column must left-align the rebuild text (AlignItems::FlexStart), got {:?}",
        node.align_items
    );
}

fn relative_luminance(color: Color) -> f64 {
    let srgba = color.to_srgba();
    let linear = |channel: f32| {
        let channel = f64::from(channel);
        if channel <= 0.03928 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(srgba.red) + 0.7152 * linear(srgba.green) + 0.0722 * linear(srgba.blue)
}

fn contrast_ratio(foreground: Color, background: Color) -> f64 {
    let (fg, bg) = (
        relative_luminance(foreground),
        relative_luminance(background),
    );
    let (lighter, darker) = if fg >= bg { (fg, bg) } else { (bg, fg) };
    (lighter + 0.05) / (darker + 0.05)
}

/// FND-R05: the Beta card label (13px text on ACCENT2) must reach WCAG AA
/// contrast (>= 4.5:1) for small text.
#[test]
fn fnd_r05_beta_label_meets_aa_contrast() {
    let mut app = spawn_sample("foundation-reactivevisible");
    let world = app.world_mut();
    let all = texts(world);
    let (beta_text_entity, _) = all
        .iter()
        .find(|(_, text)| text == "Beta — show_beta predicate")
        .unwrap_or_else(|| panic!("Beta label not spawned; texts: {all:?}"));
    let beta_text_entity = *beta_text_entity;
    let foreground = world
        .get::<TextColor>(beta_text_entity)
        .map(|text_color| text_color.0)
        .expect("Beta label must have a TextColor");
    let card = world
        .get::<ChildOf>(beta_text_entity)
        .map(|child_of| child_of.0)
        .expect("Beta label must have a card parent");
    let background = world
        .get::<BackgroundColor>(card)
        .map(|color| color.0)
        .expect("Beta card must have a BackgroundColor");
    let ratio = contrast_ratio(foreground, background);
    assert!(
        ratio >= 4.5,
        "Beta label contrast {ratio:.2}:1 must be >= 4.5:1 (fg {foreground:?} on bg {background:?})"
    );
}

/// FND-R06: the ReactiveProgress sample must publish ProgressIndicator
/// semantics with a numeric range tracking the resource (initial 0.4).
#[test]
fn fnd_r06_progress_publishes_progress_indicator_semantics() {
    let mut app = spawn_sample("foundation-reactiveprogress");
    let found = {
        let world = app.world_mut();
        let mut query = world.query::<&SemanticsProperties>();
        query
            .iter(world)
            .filter(|props| format!("{:?}", props.effective_role()) == "ProgressIndicator")
            .map(|props| (props.numeric_value, props.numeric_min, props.numeric_max))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        found.len(),
        1,
        "exactly one ProgressIndicator semantics node expected, got {found:?}"
    );
    let (value, min, max) = found[0];
    let (value, min, max) = (
        value.expect("progress semantics must carry a numeric value"),
        min.expect("progress semantics must carry a numeric min"),
        max.expect("progress semantics must carry a numeric max"),
    );
    assert!(
        (min - 0.0).abs() < f64::EPSILON && (max - 1.0).abs() < f64::EPSILON,
        "progress range must be 0..=1, got {min}..={max}"
    );
    assert!(
        (value - 0.4).abs() < 0.001,
        "initial progress value must be 0.4, got {value}"
    );

    // Press "+25%" once: the published value must follow the resource to 0.65.
    let world = app.world_mut();
    let all = texts(world);
    let plus_button = {
        let mut query = world.query::<(&ChildOf, &Text)>();
        let mut owner = None;
        for (child_of, text) in query.iter(world) {
            if text.0 == "+25%" {
                owner = Some(child_of.0);
            }
        }
        owner.expect("+25% button text must exist")
    };
    let _ = all;
    world.trigger(GestureActivated {
        entity: plus_button,
    });
    app.update();
    app.update();
    let world = app.world_mut();
    let mut query = world.query::<&SemanticsProperties>();
    let after = query
        .iter(world)
        .filter(|props| format!("{:?}", props.effective_role()) == "ProgressIndicator")
        .map(|props| props.numeric_value)
        .collect::<Vec<_>>();
    assert_eq!(
        after.len(),
        1,
        "progress semantics lost after +25%: {after:?}"
    );
    let after_value = after[0].expect("progress value after +25%");
    assert!(
        (after_value - 0.65).abs() < 0.001,
        "progress value after +25% must be 0.65, got {after_value}"
    );
}

/// Smoke check: every route in this batch still spawns headlessly after
/// the shared `button()` helper gained semantics/tab stops.
#[test]
fn all_batch14_routes_spawn() {
    for route in [
        "foundation-valuenotifier",
        "foundation-reactivetext",
        "foundation-reactivebuilder",
        "foundation-reactiveeffect",
        "foundation-reactivevisible",
        "foundation-reactiveprogress",
        "foundation-keyedlist",
        "foundation-controlledsync",
        "foundation-semantics",
        "foundation-mergesemantics",
        "foundation-excludesemantics",
        "foundation-blocksemantics",
        "foundation-announcements-semantics-actions",
    ] {
        let mut app = spawn_sample(route);
        let world = app.world_mut();
        let mut query = world.query::<&Text>();
        assert!(
            query.iter(world).next().is_some(),
            "{route}: expected spawned text entities"
        );
    }
}

/// FND-A03: while the sample starts with excluding(false), no visible text
/// may claim the subtree is already excluded.
#[test]
fn fnd_a03_initial_labels_do_not_claim_exclusion() {
    let mut app = spawn_sample("foundation-excludesemantics");
    let world = app.world_mut();
    let mut query = world.query::<&ExcludeSemanticsNode>();
    let excluding = query
        .iter(world)
        .map(|node| node.excluding)
        .collect::<Vec<_>>();
    assert_eq!(
        excluding,
        vec![false],
        "sample must start with excluding(false) per its docs"
    );
    for (_, text) in texts(world) {
        assert!(
            !text.contains("Excluded subtree"),
            "initial label must not claim exclusion while excluding=false, got: {text:?}"
        );
        assert!(
            !text.contains("even while the subtree is excluded"),
            "initial caption must not claim exclusion while excluding=false, got: {text:?}"
        );
    }
}

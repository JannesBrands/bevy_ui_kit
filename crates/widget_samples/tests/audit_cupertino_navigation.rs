//! Audit regression tests for Batch 28 (Cupertino navigation samples).
//!
//! Spawns the real samples headlessly through the public sample dispatch
//! and checks the sample-local findings that were confirmed-not-fixed in
//! the first pass: icon-only button semantics labels (28-02/28-04), the
//! searchable sliver stage height clipping "Message 13" (28-05),
//! centered captions under centered titles (28-07/28-11/28-12), and the
//! push/pop disabled state tracking the presented page (28-08).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used, clippy::panic, clippy::float_cmp)]

use std::time::Duration;

use bevy::app::App;
use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::text::{Font, Justify, TextLayout};
use bevy::time::TimeUpdateStrategy;
use bevy::ui::InteractionDisabled;
use bevy_ui_cupertino::{
    CupertinoActivated, CupertinoBgColor, CupertinoButton, CupertinoColors, CupertinoIcon,
    CupertinoTextColor, CupertinoThemeData, CupertinoWidgetContent,
};
use bevy_ui_foundation::SemanticsProperties;
use widget_samples::runtime::{SampleContext, SampleEnv};

fn mount_sample(app: &mut App, route: &str) {
    let root = app.world_mut().spawn(Node::default()).id();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    #[cfg(feature = "runtime-material")]
    let md3_theme = app.world().resource::<bevy_ui_material::Md3Theme>().clone();
    let env = SampleEnv::default();
    {
        let mut commands = app.world_mut().commands();
        let mut cx = SampleContext {
            commands: &mut commands,
            parent: root,
            env: &env,
            #[cfg(feature = "runtime-material")]
            md3_theme: &md3_theme,
            #[cfg(feature = "runtime-cupertino")]
            cupertino_theme: &theme,
        };
        let spawned = widget_samples::samples::spawn(route, &mut cx);
        assert!(spawned, "route {route} must spawn");
    }
    app.world_mut().flush();
}

fn sample_app(route: &str) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(AssetPlugin::default());
    app.init_asset::<Font>();
    app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
    #[cfg(feature = "runtime-material")]
    app.add_plugins(bevy_ui_material::Md3Plugin);
    #[cfg(feature = "runtime-cupertino")]
    app.add_plugins(bevy_ui_cupertino::CupertinoPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    mount_sample(&mut app, route);
    app
}

fn texts(app: &mut App) -> Vec<(Entity, String)> {
    let mut query = app.world_mut().query::<(Entity, &Text)>();
    query
        .iter(app.world())
        .map(|(entity, text)| (entity, text.0.clone()))
        .collect()
}

fn parent_of(app: &App, entity: Entity) -> Option<Entity> {
    app.world().get::<ChildOf>(entity).map(|child| child.0)
}

/// Finds the `CupertinoButton` root whose visible label child reads
/// exactly `label`.
fn button_by_visible_label(app: &mut App, label: &str) -> Entity {
    for (entity, text) in texts(app) {
        if text != label {
            continue;
        }
        if let Some(parent) = parent_of(&app, entity)
            && app.world().get::<CupertinoButton>(parent).is_some()
        {
            return parent;
        }
    }
    panic!("28: no CupertinoButton with visible label {label:?}");
}

/// Collects `(icon, semantics label)` for every icon-content button.
fn icon_button_labels(app: &mut App) -> Vec<(CupertinoIcon, Option<String>)> {
    let mut query = app
        .world_mut()
        .query::<(&CupertinoButton, Option<&SemanticsProperties>)>();
    let mut found = Vec::new();
    for (button, props) in query.iter(app.world()) {
        if let Some(CupertinoWidgetContent::Icon(icon)) = button.content {
            found.push((icon, props.and_then(|p| p.label.clone())));
        }
    }
    found
}

fn assert_icon_labels(app: &mut App, expected: &[&str], context: &str) {
    let found = icon_button_labels(app);
    let labels: Vec<String> = found
        .iter()
        .filter_map(|(_, label)| label.clone())
        .collect();
    for want in expected {
        assert!(
            labels.iter().any(|label| label == want),
            "{context}: icon button {want:?} must carry semantics label {want:?}, found {found:?}"
        );
    }
    for (icon, label) in &found {
        assert!(
            label.as_deref().is_some_and(|label| !label.is_empty()),
            "{context}: icon button {icon:?} has empty/missing semantics label (got {label:?})"
        );
    }
}

/// 28-02: the navigation-bar sample's icon-only trailing buttons (and
/// the custom leading icon) must carry non-empty semantics labels.
#[test]
fn audit28_02_navigation_bar_icon_buttons_have_semantics_labels() {
    let mut app = sample_app("cupertino-cupertinonavigationbar");
    app.update();
    assert_icon_labels(&mut app, &["Share", "More"], "28-02 initial");

    // Switch the leading affordance to the custom icon; the bell must
    // surface as "Custom leading icon" too, and Share/More must survive
    // the bar rebuild.
    let custom = button_by_visible_label(&mut app, "Custom");
    app.world_mut()
        .trigger(CupertinoActivated { entity: custom });
    app.update();
    app.world_mut().flush();
    assert_icon_labels(
        &mut app,
        &["Share", "More", "Custom leading icon"],
        "28-02 custom leading",
    );
}

/// 28-04: the sliver navigation-bar sample's icon-only buttons must
/// carry the labels the sample already uses for its action logging.
#[test]
fn audit28_04_sliver_icon_buttons_have_semantics_labels() {
    let mut app = sample_app("cupertino-cupertinoslivernavigationbar");
    app.update();
    assert_icon_labels(
        &mut app,
        &["Profile", "Compose", "Account", "New message"],
        "28-04",
    );
}

/// 28-05: the searchable sliver stage must fit its 140 dp bar plus the
/// three 32 dp message rows (236 dp) instead of clipping "Message 13".
#[test]
fn audit28_05_searchable_stage_fits_message_13() {
    let mut app = sample_app("cupertino-cupertinoslivernavigationbar");
    let mut stage_heights = Vec::new();
    for (entity, text) in texts(&mut app) {
        if text != "Message 13" {
            continue;
        }
        // Searchable preview: the row is a direct child of the stage.
        // (In the expanded preview the rows sit inside a scroll body,
        // whose own height is not a fixed px stage height.)
        let Some(row) = parent_of(&app, entity) else {
            continue;
        };
        let Some(stage) = parent_of(&app, row) else {
            continue;
        };
        if let Some(node) = app.world().get::<Node>(stage)
            && matches!(node.height, Val::Px(_))
        {
            stage_heights.push((stage, node.height));
        }
    }
    assert_eq!(
        stage_heights.len(),
        1,
        "28-05: expected exactly one direct-child stage for Message 13, found {stage_heights:?}"
    );
    let (stage, height) = stage_heights[0];
    let Val::Px(px) = height else {
        panic!("28-05: stage {stage:?} height must be px, got {height:?}");
    };
    assert!(
        px >= 236.0,
        "28-05: searchable stage height {px} must fit bar + 3 rows (>= 236)"
    );
}

fn caption_justify(app: &mut App, prefix: &str, context: &str) -> Justify {
    let entity = texts(app)
        .into_iter()
        .find(|(_, text)| text.starts_with(prefix))
        .map(|(entity, _)| entity)
        .unwrap_or_else(|| panic!("{context}: no caption starting with {prefix:?}"));
    app.world()
        .get::<TextLayout>(entity)
        .map_or(Justify::Left, |layout| layout.justify)
}

/// 28-07: in the page-transition sample the captions under the centered
/// titles ("Root page" / pushed page) must be centered themselves.
#[test]
fn audit28_07_page_transition_captions_are_centered() {
    let mut app = sample_app("cupertino-cupertinopagetransition");
    app.update();
    assert_eq!(
        caption_justify(&mut app, "Outgoing page", "28-07 base"),
        Justify::Center,
        "28-07: base-page caption must be center-justified"
    );

    let push = button_by_visible_label(&mut app, "Push page");
    app.world_mut().trigger(CupertinoActivated { entity: push });
    app.update();
    app.world_mut().flush();
    assert_eq!(
        caption_justify(&mut app, "Incoming page", "28-07 incoming"),
        Justify::Center,
        "28-07: incoming-page caption must be center-justified"
    );
}

/// 28-11: the dialog-route sample's home caption under the centered
/// "Home page" title must be centered.
#[test]
fn audit28_11_dialog_route_caption_is_centered() {
    let mut app = sample_app("cupertino-cupertinodialogroute");
    app.update();
    assert_eq!(
        caption_justify(
            &mut app,
            "The navigator's initial page stays beneath",
            "28-11"
        ),
        Justify::Center,
        "28-11: dialog-route caption must be center-justified"
    );
}

/// 28-12: the modal-popup-route sample's home caption under the
/// centered "Home page" title must be centered.
#[test]
fn audit28_12_modal_popup_route_caption_is_centered() {
    let mut app = sample_app("cupertino-cupertinomodalpopuproute");
    app.update();
    assert_eq!(
        caption_justify(&mut app, "Open the modal popup route to slide", "28-12"),
        Justify::Center,
        "28-12: modal-popup-route caption must be center-justified"
    );
}

fn label_child(app: &App, button: Entity) -> Entity {
    let children = app
        .world()
        .get::<Children>(button)
        .expect("28-08: button must have children");
    children
        .iter()
        .find(|child| app.world().get::<Text>(*child).is_some())
        .expect("28-08: button must have a text label child")
}

/// Asserts the *real* disabled effect of a push/pop button: the spec
/// flag (which gates activation in the shared button observers), the
/// semantics disabled flag, `InteractionDisabled`, and the resolved
/// colour bindings all agree with `expected_disabled` for `variant`.
fn assert_transition_button_disabled(
    app: &App,
    button: Entity,
    expected_disabled: bool,
    variant: &str,
    context: &str,
) {
    let spec = app
        .world()
        .get::<CupertinoButton>(button)
        .unwrap_or_else(|| panic!("{context}: {variant} button missing CupertinoButton"));
    assert_eq!(
        spec.disabled, expected_disabled,
        "{context}: {variant} button spec disabled must be {expected_disabled}"
    );

    let semantics_disabled = app
        .world()
        .get::<SemanticsProperties>(button)
        .and_then(|props| props.disabled);
    if expected_disabled {
        assert_eq!(
            semantics_disabled,
            Some(true),
            "{context}: {variant} semantics must publish disabled"
        );
    } else {
        assert!(
            semantics_disabled != Some(true),
            "{context}: {variant} semantics must not publish disabled when enabled"
        );
    }

    let interaction_disabled = app.world().get::<InteractionDisabled>(button).is_some();
    assert_eq!(
        interaction_disabled, expected_disabled,
        "{context}: {variant} InteractionDisabled must be {expected_disabled}"
    );

    let theme = app.world().resource::<CupertinoThemeData>();
    let bg = app
        .world()
        .get::<CupertinoBgColor>(button)
        .map(|binding| binding.0);
    if expected_disabled {
        // The disabled fill's alpha is scaffold-solved in
        // `resolved_background`, so the binding carries the solved
        // colour; derive the expectation from the public API under
        // the same theme instead of the raw disabled colour.
        let mut disabled_spec = spec.clone();
        disabled_spec.disabled = true;
        assert_eq!(
            bg,
            disabled_spec.resolved_background(theme),
            "{context}: {variant} disabled background binding must be the resolved disabled colour"
        );
    } else if variant == "push" {
        assert_eq!(
            bg,
            Some(theme.primary_color),
            "{context}: enabled filled push background must be the primary colour"
        );
    } else {
        assert_eq!(
            bg,
            spec.resolved_background(theme),
            "{context}: enabled tinted pop background must be the resolved tinted colour (got {bg:?})"
        );
    }

    let child = label_child(app, button);
    let fg = app
        .world()
        .get::<CupertinoTextColor>(child)
        .map(|binding| binding.0);
    if expected_disabled {
        // Disabled foreground is Flutter's (maintainer decision to
        // follow Flutter over the former readable-grey deviation):
        // filled pushes keep the contrasting colour; tinted pops
        // use tertiaryLabel solved against the disabled fill
        // composited over the scaffold.
        if variant == "push" {
            assert_eq!(
                fg,
                Some(theme.primary_contrasting_color),
                "{context}: {variant} disabled foreground must be the contrasting colour"
            );
        } else {
            use bevy::color::Alpha as _;
            let backdrop = spec.disabled_color.solved_against_backdrop(
                &theme.scaffold_background_color,
                |fill_q, bg_q, _| {
                    bevy_ui_foundation::srgb_blended_color(fill_q, bg_q, fill_q.alpha())
                },
            );
            let expected = CupertinoColors::TERTIARY_LABEL.solved_against_backdrop(
                &backdrop,
                |fg_q, bg_q, _| {
                    fg_q.with_alpha(bevy_ui_foundation::srgb_matched_alpha(
                        fg_q,
                        bg_q,
                        fg_q.alpha(),
                    ))
                },
            );
            assert_eq!(
                fg,
                Some(expected),
                "{context}: {variant} disabled foreground must be solved tertiaryLabel"
            );
        }
    } else if variant == "push" {
        // Enabled filled buttons keep the contrasting foreground.
        assert_eq!(
            fg,
            Some(theme.primary_contrasting_color),
            "{context}: push foreground must stay the contrasting colour"
        );
    } else {
        assert_eq!(
            fg,
            Some(theme.primary_color),
            "{context}: enabled tinted pop foreground must be the primary colour"
        );
    }
    let resolved_fg = app.world().get::<TextColor>(child).map(|color| color.0);
    if let Some(foreground) = fg {
        let theme = app.world().resource::<CupertinoThemeData>();
        assert_eq!(
            resolved_fg,
            Some(theme.resolved_color(&foreground)),
            "{context}: {variant} resolved label colour must follow its binding"
        );
    }
}

/// 28-08: Push/Pop must reflect the presented state — Pop starts
/// disabled, Push disables while a page is presented, and both flip
/// back once the pop transition has finished.
#[test]
fn audit28_08_page_transition_push_pop_disabled_state() {
    let mut app = sample_app("cupertino-cupertinopagetransition");
    app.update();
    let push = button_by_visible_label(&mut app, "Push page");
    let pop = button_by_visible_label(&mut app, "Pop page");

    assert_transition_button_disabled(&app, push, false, "push", "28-08 initial");
    assert_transition_button_disabled(&app, pop, true, "pop", "28-08 initial");

    app.world_mut().trigger(CupertinoActivated { entity: push });
    app.update();
    app.world_mut().flush();
    assert_transition_button_disabled(&app, push, true, "push", "28-08 after push");
    assert_transition_button_disabled(&app, pop, false, "pop", "28-08 after push");

    app.world_mut().trigger(CupertinoActivated { entity: pop });
    for _ in 0..60 {
        app.update();
        let push_disabled = app
            .world()
            .get::<CupertinoButton>(push)
            .is_some_and(|button| button.disabled);
        if !push_disabled {
            break;
        }
    }
    // Let the shared button sync re-project the runtime `disabled`
    // mutation onto the colour bindings one frame later.
    app.update();
    app.world_mut().flush();
    assert_transition_button_disabled(&app, push, false, "push", "28-08 after pop finish");
    assert_transition_button_disabled(&app, pop, true, "pop", "28-08 after pop finish");
}

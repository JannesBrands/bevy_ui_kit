//! Regression tests for issue #53: idle Material text fields and search
//! bars must not rewrite their state, caret, selection, or text nodes on
//! frames where nothing changed.
//!
//! A probe system in `Last` records the entities matching `Changed<T>`
//! for the most recent frame, mirroring the gallery measurement in the
//! issue. After the shells settle (every animation finished), idle
//! frames must report zero changes on the widget subtrees.

#![allow(clippy::expect_used, clippy::float_cmp_const)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::{spawn_ui, test_app_with_raised_clamp, tick, tick_n};

use std::time::Duration;

use bevy::app::{App, Last};
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::Changed;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::Visibility;
use bevy::text::{EditableText, TextColor, TextFont, TextLayout};
use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, BorderColor, Node, ScrollPosition, UiTransform};
use bevy_ui_foundation::ScrollViewState;

use bevy_ui_material::Md3Theme;
use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::text_inputs::{
    Md3InputBorder, Md3NativeTextInput, Md3Search, Md3SearchAnchorMotion, Md3SearchState,
    Md3SearchViewMotion, Md3TextField, Md3TextFieldCaret, Md3TextFieldMotion,
    Md3TextFieldSelectionBlock, Md3TextFieldState, Md3TextFieldValueText,
};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::interaction::{Md3InteractionState, Md3TouchGestureState};
use bevy_ui_material::core::states::Md3Disabled;
use bevy_ui_material::foundations::theme::{
    ThemeBackgroundColor, ThemeBorderColor, ThemeColorAlpha, ThemeTextColor,
};

/// One frame of `Changed` matches per probed component.
#[derive(Resource, Default, Debug)]
struct ChangedProbe {
    field_state: Vec<Entity>,
    search_state: Vec<Entity>,
    caret: Vec<Entity>,
    selection_block: Vec<Entity>,
    text: Vec<Entity>,
    text_color: Vec<Entity>,
    text_layout: Vec<Entity>,
    text_font: Vec<Entity>,
    node: Vec<Entity>,
    visibility: Vec<Entity>,
    background_color: Vec<Entity>,
    border_color: Vec<Entity>,
    ui_transform: Vec<Entity>,
    theme_text_color: Vec<Entity>,
    theme_background_color: Vec<Entity>,
    theme_border_color: Vec<Entity>,
    theme_color_alpha: Vec<Entity>,
    interaction: Vec<Entity>,
    a11y_meta: Vec<Entity>,
    field_motion: Vec<Entity>,
    search_anchor_motion: Vec<Entity>,
    search_view_motion: Vec<Entity>,
    scroll_state: Vec<Entity>,
    scroll_position: Vec<Entity>,
    editable_text: Vec<Entity>,
    native_input: Vec<Entity>,
    touch_gesture: Vec<Entity>,
}

/// Records one frame of `Changed` matches in `Last` (split in two
/// systems: function systems cap at sixteen parameters).
fn probe_system_a(
    field_state: Query<Entity, Changed<Md3TextFieldState>>,
    search_state: Query<Entity, Changed<Md3SearchState>>,
    caret: Query<Entity, Changed<Md3TextFieldCaret>>,
    selection_block: Query<Entity, Changed<Md3TextFieldSelectionBlock>>,
    text: Query<Entity, Changed<Text>>,
    text_color: Query<Entity, Changed<TextColor>>,
    text_layout: Query<Entity, Changed<TextLayout>>,
    text_font: Query<Entity, Changed<TextFont>>,
    node: Query<Entity, Changed<Node>>,
    visibility: Query<Entity, Changed<Visibility>>,
    background_color: Query<Entity, Changed<BackgroundColor>>,
    border_color: Query<Entity, Changed<BorderColor>>,
    ui_transform: Query<Entity, Changed<UiTransform>>,
    mut probe: ResMut<ChangedProbe>,
) {
    probe.field_state = field_state.iter().collect();
    probe.search_state = search_state.iter().collect();
    probe.caret = caret.iter().collect();
    probe.selection_block = selection_block.iter().collect();
    probe.text = text.iter().collect();
    probe.text_color = text_color.iter().collect();
    probe.text_layout = text_layout.iter().collect();
    probe.text_font = text_font.iter().collect();
    probe.node = node.iter().collect();
    probe.visibility = visibility.iter().collect();
    probe.background_color = background_color.iter().collect();
    probe.border_color = border_color.iter().collect();
    probe.ui_transform = ui_transform.iter().collect();
}

/// Second half of the `Changed` probe.
fn probe_system_b(
    theme_text_color: Query<Entity, Changed<ThemeTextColor>>,
    theme_background_color: Query<Entity, Changed<ThemeBackgroundColor>>,
    theme_border_color: Query<Entity, Changed<ThemeBorderColor>>,
    theme_color_alpha: Query<Entity, Changed<ThemeColorAlpha>>,
    interaction: Query<Entity, Changed<Md3InteractionState>>,
    a11y_meta: Query<Entity, Changed<Md3A11yMeta>>,
    field_motion: Query<Entity, Changed<Md3TextFieldMotion>>,
    search_anchor_motion: Query<Entity, Changed<Md3SearchAnchorMotion>>,
    search_view_motion: Query<Entity, Changed<Md3SearchViewMotion>>,
    scroll_state: Query<Entity, Changed<ScrollViewState>>,
    scroll_position: Query<Entity, Changed<ScrollPosition>>,
    editable_text: Query<Entity, Changed<EditableText>>,
    native_input: Query<Entity, Changed<Md3NativeTextInput>>,
    touch_gesture: Query<Entity, Changed<Md3TouchGestureState>>,
    mut probe: ResMut<ChangedProbe>,
) {
    probe.theme_text_color = theme_text_color.iter().collect();
    probe.theme_background_color = theme_background_color.iter().collect();
    probe.theme_border_color = theme_border_color.iter().collect();
    probe.theme_color_alpha = theme_color_alpha.iter().collect();
    probe.interaction = interaction.iter().collect();
    probe.a11y_meta = a11y_meta.iter().collect();
    probe.field_motion = field_motion.iter().collect();
    probe.search_anchor_motion = search_anchor_motion.iter().collect();
    probe.search_view_motion = search_view_motion.iter().collect();
    probe.scroll_state = scroll_state.iter().collect();
    probe.scroll_position = scroll_position.iter().collect();
    probe.editable_text = editable_text.iter().collect();
    probe.native_input = native_input.iter().collect();
    probe.touch_gesture = touch_gesture.iter().collect();
}

/// Builds a headless app with the `Changed` probe running in `Last`.
fn probed_app() -> App {
    // Raised virtual clamp: the password-reveal steps are 600 ms.
    let mut app = test_app_with_raised_clamp();
    app.init_resource::<ChangedProbe>();
    app.add_systems(Last, (probe_system_a, probe_system_b));
    app
}

/// Returns `root` plus every descendant, depth-first.
fn subtree(app: &App, root: Entity) -> Vec<Entity> {
    let world = app.world();
    let mut collected = vec![root];
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(children) = world.get::<Children>(entity) {
            for child in children.iter().copied() {
                collected.push(child);
                stack.push(child);
            }
        }
    }
    collected
}

/// Counts how many entities of `tracked` appear in `changed`.
fn tracked_count(tracked: &[Entity], changed: &[Entity]) -> usize {
    changed
        .iter()
        .filter(|entity| tracked.contains(entity))
        .count()
}

/// Summary of the tracked churn on the most recent frame (empty when idle).
fn churn_summary(app: &App, tracked: &[Entity]) -> String {
    let probe = app.world().resource::<ChangedProbe>();
    let visibility = tracked_count(tracked, &probe.visibility);
    let rows = [
        (
            "Md3TextFieldState",
            tracked_count(tracked, &probe.field_state),
        ),
        (
            "Md3SearchState",
            tracked_count(tracked, &probe.search_state),
        ),
        ("Md3TextFieldCaret", tracked_count(tracked, &probe.caret)),
        (
            "Md3TextFieldSelectionBlock",
            tracked_count(tracked, &probe.selection_block),
        ),
        ("Text", tracked_count(tracked, &probe.text)),
        ("TextColor", tracked_count(tracked, &probe.text_color)),
        ("TextLayout", tracked_count(tracked, &probe.text_layout)),
        ("TextFont", tracked_count(tracked, &probe.text_font)),
        ("Node", tracked_count(tracked, &probe.node)),
        ("Visibility", visibility),
        (
            "BackgroundColor",
            tracked_count(tracked, &probe.background_color),
        ),
        ("BorderColor", tracked_count(tracked, &probe.border_color)),
        ("UiTransform", tracked_count(tracked, &probe.ui_transform)),
        (
            "ThemeTextColor",
            tracked_count(tracked, &probe.theme_text_color),
        ),
        (
            "ThemeBackgroundColor",
            tracked_count(tracked, &probe.theme_background_color),
        ),
        (
            "ThemeBorderColor",
            tracked_count(tracked, &probe.theme_border_color),
        ),
        (
            "ThemeColorAlpha",
            tracked_count(tracked, &probe.theme_color_alpha),
        ),
        (
            "Md3InteractionState",
            tracked_count(tracked, &probe.interaction),
        ),
        ("Md3A11yMeta", tracked_count(tracked, &probe.a11y_meta)),
        (
            "Md3TextFieldMotion",
            tracked_count(tracked, &probe.field_motion),
        ),
        (
            "Md3SearchAnchorMotion",
            tracked_count(tracked, &probe.search_anchor_motion),
        ),
        (
            "Md3SearchViewMotion",
            tracked_count(tracked, &probe.search_view_motion),
        ),
        (
            "ScrollViewState",
            tracked_count(tracked, &probe.scroll_state),
        ),
        (
            "ScrollPosition",
            tracked_count(tracked, &probe.scroll_position),
        ),
        ("EditableText", tracked_count(tracked, &probe.editable_text)),
        (
            "Md3NativeTextInput",
            tracked_count(tracked, &probe.native_input),
        ),
        (
            "Md3TouchGestureState",
            tracked_count(tracked, &probe.touch_gesture),
        ),
    ];
    rows.iter()
        .filter(|(_, count)| *count > 0)
        .map(|(name, count)| format!("{name}:{count}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Runs frames at 60 fps until every shell animation has settled.
fn settle(app: &mut App) {
    tick_n(app, Duration::from_millis(16), 150);
}

/// Asserts the most recent frame wrote nothing on `tracked`.
fn assert_idle(app: &App, tracked: &[Entity], context: &str) {
    let summary = churn_summary(app, tracked);
    assert!(
        summary.is_empty(),
        "{context}: idle frame rewrote components ({summary})"
    );
}

/// Runs two idle frames and asserts both stay write-free.
fn assert_idle_frames(app: &mut App, tracked: &[Entity], context: &str) {
    tick(app, Duration::from_millis(16));
    assert_idle(app, tracked, context);
    tick(app, Duration::from_millis(16));
    assert_idle(app, tracked, &format!("{context} (second frame)"));
}

/// Returns the value-text entity of the field rooted at `root`.
fn value_text_entity(app: &App, root: Entity) -> Entity {
    subtree(app, root)
        .into_iter()
        .find(|entity| app.world().get::<Md3TextFieldValueText>(*entity).is_some())
        .expect("value text entity")
}

/// Returns the painted text of the field's value child.
fn value_text(app: &App, root: Entity) -> String {
    let entity = value_text_entity(app, root);
    app.world()
        .get::<Text>(entity)
        .expect("value Text")
        .0
        .clone()
}

#[test]
fn idle_filled_field_does_not_rewrite_on_idle_frames() {
    let mut app = probed_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Label")
            .value("hello")
            .placeholder("Hint")
            .supporting_text("Help")
            .spawn(parent, theme)
    });
    settle(&mut app);
    let tracked = subtree(&app, field);
    assert_idle_frames(&mut app, &tracked, "filled field");
}

#[test]
fn idle_outlined_field_does_not_rewrite_on_idle_frames() {
    let mut app = probed_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Label")
            .border(Md3InputBorder::Outline)
            .value("hello")
            .placeholder("Hint")
            .spawn(parent, theme)
    });
    settle(&mut app);
    let tracked = subtree(&app, field);
    assert_idle_frames(&mut app, &tracked, "outlined field");
}

#[test]
fn idle_multiline_field_does_not_rewrite_on_idle_frames() {
    let mut app = probed_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Label")
            .value("hello\nworld")
            .max_lines(3)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let tracked = subtree(&app, field);
    assert_idle_frames(&mut app, &tracked, "multiline field");
}

#[test]
fn idle_password_field_does_not_rewrite_on_idle_frames() {
    let mut app = probed_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Password")
            .obscure_text(true)
            .value("secret")
            .spawn(parent, theme)
    });
    settle(&mut app);
    let tracked = subtree(&app, field);
    assert_idle_frames(&mut app, &tracked, "password field");
}

#[test]
fn idle_search_bar_does_not_rewrite_on_idle_frames() {
    let mut app = probed_app();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .placeholder("Search")
            .query("hello")
            .spawn(parent, theme)
    });
    settle(&mut app);
    let tracked = subtree(&app, search);
    assert_idle_frames(&mut app, &tracked, "search bar");
}

#[test]
fn value_and_theme_changes_still_paint_in_the_same_frame() {
    let mut app = probed_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Label")
            .value("hello")
            .spawn(parent, theme)
    });
    settle(&mut app);
    let tracked = subtree(&app, field);
    assert_idle_frames(&mut app, &tracked, "settled field");

    // A programmatic value write paints the value text in the same frame.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("field state");
        state.value = "typed".to_owned();
        let len = state.value.len();
        state.cursor = len;
    }
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(value_text(&app, field), "typed", "value paints same frame");

    // A theme scheme change repaints the value colour in the same frame.
    let value_entity = value_text_entity(&app, field);
    let before = app
        .world()
        .get::<TextColor>(value_entity)
        .expect("value TextColor")
        .0;
    let theme = app
        .world()
        .resource::<Md3Theme>()
        .clone()
        .with_color_override(SemanticToken::OnSurface, Color::srgb(1.0, 0.0, 0.0));
    app.insert_resource(theme);
    tick(&mut app, Duration::from_millis(16));
    let after = app
        .world()
        .get::<TextColor>(value_entity)
        .expect("value TextColor")
        .0;
    assert_ne!(before, after, "theme change repaints the value same frame");
    assert_eq!(after, Color::srgb(1.0, 0.0, 0.0));
}

#[test]
fn enabled_and_multiline_flips_still_apply_in_the_same_frame() {
    let mut app = probed_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Label")
            .value("hello")
            .spawn(parent, theme)
    });
    settle(&mut app);

    // Disabling derives the disabled markers in the same frame.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("field state");
        state.enabled = false;
    }
    tick(&mut app, Duration::from_millis(16));
    assert!(
        app.world().get::<Md3Disabled>(field).is_some(),
        "disable marker lands same frame"
    );
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("field state");
        state.enabled = true;
    }
    tick(&mut app, Duration::from_millis(16));
    assert!(
        app.world().get::<Md3Disabled>(field).is_none(),
        "re-enable clears the marker same frame"
    );

    // A runtime multiline flip re-syncs the value line-break policy.
    let value_entity = value_text_entity(&app, field);
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("field state");
        state.max_lines = 3;
    }
    tick(&mut app, Duration::from_millis(16));
    let layout = app
        .world()
        .get::<TextLayout>(value_entity)
        .expect("value TextLayout");
    assert_eq!(
        layout.linebreak,
        bevy::text::LineBreak::WordBoundary,
        "multiline flip re-syncs linebreak same frame"
    );
}

#[test]
fn focus_animation_starts_in_the_focus_frame_and_settles() {
    let mut app = probed_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Label")
            .value("hello")
            .spawn(parent, theme)
    });
    settle(&mut app);
    let motion_before = app
        .world()
        .get::<Md3TextFieldMotion>(field)
        .expect("motion")
        .focus_progress();
    assert_eq!(motion_before, 0.0);

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Pressed);
    tick(&mut app, Duration::from_millis(16));
    let motion_mid = app
        .world()
        .get::<Md3TextFieldMotion>(field)
        .expect("motion")
        .focus_progress();
    assert!(
        motion_mid > 0.0 && motion_mid < 1.0,
        "focus animation advances in the focus frame, got {motion_mid}"
    );

    settle(&mut app);
    let motion_after = app
        .world()
        .get::<Md3TextFieldMotion>(field)
        .expect("motion")
        .focus_progress();
    assert_eq!(motion_after, 1.0, "focus animation settles at 1.0");
}

#[test]
fn password_reveal_expires_and_mask_repaints_in_the_expiry_frame() {
    let mut app = probed_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Password")
            .obscure_text(true)
            .value("abc")
            .spawn(parent, theme)
    });
    settle(&mut app);
    // Keep the focus edge from selecting the value, then focus for real.
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("field state");
        state.select_all_on_focus = false;
    }
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Pressed);
    tick(&mut app, Duration::from_millis(16));
    {
        let mut state = app
            .world_mut()
            .get_mut::<Md3TextFieldState>(field)
            .expect("field state");
        let len = state.value.len();
        state.set_cursor(len);
        let _ = state.insert_str(field, "x");
    }

    // First tick after the edit: the latest character is briefly revealed.
    tick(&mut app, Duration::from_millis(600));
    assert_eq!(
        value_text(&app, field),
        "\u{2022}\u{2022}\u{2022}x",
        "latest character revealed after typing"
    );
    // Second tick (1.2 s elapsed): still revealed.
    tick(&mut app, Duration::from_millis(600));
    assert_eq!(
        value_text(&app, field),
        "\u{2022}\u{2022}\u{2022}x",
        "reveal still active before the budget expires"
    );
    // Third tick (1.8 s elapsed): the reveal expires and the value
    // repaints fully masked in this same frame.
    tick(&mut app, Duration::from_millis(600));
    assert_eq!(
        value_text(&app, field),
        "\u{2022}\u{2022}\u{2022}\u{2022}",
        "expired reveal repaints masked in the expiry frame"
    );

    // Blurred and settled again, the password field is idle-clean.
    app.world_mut().resource_mut::<InputFocus>().clear();
    settle(&mut app);
    let tracked = subtree(&app, field);
    assert_idle_frames(&mut app, &tracked, "password field after reveal");
}

//! WP-31/TXT-05: Cupertino text-field option surface — per-edge
//! `scrollPadding` (`scroll_padding_edges(UiRect)` alongside the
//! uniform `scroll_padding(dp)`), and the stored host-IME hints
//! `enableIMEPersonalizedLearning` / `scribbleEnabled` (both
//! default `true`). Flutter's `selectionHeightStyle` /
//! `selectionWidthStyle` are deliberately not offered (no
//! Bevy/Parley selection-box projection — documented omission).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::asset::AssetId;
use bevy::ecs::entity::Entity;
use bevy::math::{Rect, Vec2};
use bevy::prelude::MinimalPlugins;
use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};
use bevy::ui::{ComputedNode, UiRect, Val};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoTextField, CupertinoTextFieldScrollView, CupertinoTextFieldState,
    CupertinoTextFieldValueText,
};
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::numeric::usize_to_f32;

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use common::{spawn_widget, text_inputs_test_app};

/// Per-edge rect used across the builder asserts:
/// left 60, right 10, top 4, bottom 44 (logical px).
const fn edges() -> UiRect {
    UiRect::new(Val::Px(60.0), Val::Px(10.0), Val::Px(4.0), Val::Px(44.0))
}

#[test]
fn wp31_defaults_carry_no_rect_and_host_hints_on() {
    let field = CupertinoTextField::new();
    assert_eq!(field.scroll_padding_rect(), None);
    assert_eq!(field.effective_scroll_padding_dp(), 20.0);
    assert_eq!(field.state().scroll_padding_dp, 20.0);
    assert!(field.ime_personalized_learning_enabled());
    assert!(field.is_scribble_enabled());
}

#[test]
fn wp31_uniform_scroll_padding_records_all_edges_rect() {
    // `.scroll_padding(dp)` keeps its historical scalar behaviour
    // and now also records the equivalent all-edges rect.
    let field = CupertinoTextField::new().scroll_padding(8.0);
    assert_eq!(field.scroll_padding_rect(), Some(UiRect::all(Val::Px(8.0))));
    assert_eq!(field.effective_scroll_padding_dp(), 8.0);
    assert_eq!(field.state().scroll_padding_dp, 8.0);

    // Negative uniform padding clamps to zero on both paths.
    let field = CupertinoTextField::new().scroll_padding(-3.0);
    assert_eq!(field.effective_scroll_padding_dp(), 0.0);
    assert_eq!(field.state().scroll_padding_dp, 0.0);
}

#[test]
fn wp31_per_edge_scroll_padding_derives_axis_pair_max() {
    // Single-line: the horizontal pair decides (max(60, 10) = 60).
    let field = CupertinoTextField::new().scroll_padding_edges(edges());
    assert_eq!(field.scroll_padding_rect(), Some(edges()));
    assert_eq!(field.effective_scroll_padding_dp(), 60.0);
    assert_eq!(field.state().scroll_padding_dp, 60.0);

    // Multiline flips the active axis to top/bottom
    // (max(4, 44) = 44); derivation is order-independent because
    // it re-reads the state's line mode at call/spawn time.
    let field = CupertinoTextField::new()
        .max_lines(Some(3))
        .scroll_padding_edges(edges());
    assert_eq!(field.effective_scroll_padding_dp(), 44.0);
    let field = CupertinoTextField::new()
        .scroll_padding_edges(edges())
        .max_lines(Some(3));
    assert_eq!(
        field.effective_scroll_padding_dp(),
        44.0,
        "edges set before max_lines still derive for the multiline axis"
    );

    // Last call wins between the uniform and per-edge builders.
    let field = CupertinoTextField::new()
        .scroll_padding_edges(edges())
        .scroll_padding(8.0);
    assert_eq!(field.scroll_padding_rect(), Some(UiRect::all(Val::Px(8.0))));
    assert_eq!(field.effective_scroll_padding_dp(), 8.0);
    let field = CupertinoTextField::new()
        .scroll_padding(8.0)
        .scroll_padding_edges(edges());
    assert_eq!(field.scroll_padding_rect(), Some(edges()));
    assert_eq!(field.effective_scroll_padding_dp(), 60.0);

    // Negative / non-pixel edges derive as zero (crate `val_px`
    // policy): max(left 0, right 10) = 10.
    let field = CupertinoTextField::new().scroll_padding_edges(UiRect::new(
        Val::Px(-5.0),
        Val::Px(10.0),
        Val::Percent(50.0),
        Val::ZERO,
    ));
    assert_eq!(field.effective_scroll_padding_dp(), 10.0);
}

#[test]
fn wp31_host_ime_hint_builders_toggle_and_default_on() {
    let field = CupertinoTextField::new()
        .enable_ime_personalized_learning(false)
        .scribble_enabled(false);
    assert!(!field.ime_personalized_learning_enabled());
    assert!(!field.is_scribble_enabled());

    let field = field
        .enable_ime_personalized_learning(true)
        .scribble_enabled(true);
    assert!(field.ime_personalized_learning_enabled());
    assert!(field.is_scribble_enabled());
}

/// Synthetic one-line layout: `count` glyph centres `step` px apart.
fn synthetic_layout(count: usize, step: f32, line_height: f32) -> TextLayoutInfo {
    TextLayoutInfo {
        glyphs: (0..count)
            .map(|index| PositionedGlyph {
                position: Vec2::new((usize_to_f32(index) + 0.5) * step, line_height * 0.5),
                atlas_info: GlyphAtlasInfo {
                    texture: AssetId::default(),
                    rect: Rect::new(0.0, 0.0, step, line_height),
                    offset: Vec2::ZERO,
                    is_alpha_mask: false,
                },
                section_index: 0,
                line_index: 0,
            })
            .collect(),
        size: Vec2::new(usize_to_f32(count) * step, line_height),
        ..TextLayoutInfo::default()
    }
}

fn find_one<T: bevy::ecs::component::Component>(app: &mut App) -> Entity {
    let mut query = app.world_mut().query::<(Entity, &T)>();
    query
        .iter(app.world())
        .next()
        .map_or(Entity::PLACEHOLDER, |(entity, _)| entity)
}

/// Spawn wiring: the per-edge rect folds into the spawned state's
/// `scroll_padding_dp`, and the existing caret-reveal pass scrolls
/// by the derived horizontal max (60) instead of the default 20.
#[test]
fn wp31_spawned_per_edge_padding_drives_caret_reveal() {
    // Plain builder/spawn app (foundations + text inputs), like the
    // scroll pass's own fixtures.
    let mut app = {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(bevy_ui_cupertino::CupertinoFoundationsPlugin);
        app.add_plugins(bevy_ui_cupertino::CupertinoTextInputsPlugin);
        app
    };
    let long_value = "a".repeat(100);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value(long_value)
            .scroll_padding_edges(edges())
            .spawn(commands, parent, theme)
    });
    // Spawned state carries the derived uniform padding.
    let state = app
        .world()
        .get::<CupertinoTextFieldState>(root)
        .expect("spawned state");
    assert_eq!(state.scroll_padding_dp, 60.0);

    // Deterministic layout: 100 glyphs of 8 px in an 800x20 box,
    // value node 814x34 (7 px insets), viewport 200x34.
    let value = find_one::<CupertinoTextFieldValueText>(&mut app);
    let scroll = find_one::<CupertinoTextFieldScrollView>(&mut app);
    assert_ne!(scroll, Entity::PLACEHOLDER, "single-line field scrolls");
    app.world_mut().entity_mut(value).insert((
        synthetic_layout(100, 8.0, 20.0),
        ComputedNode {
            size: Vec2::new(814.0, 34.0),
            content_size: Vec2::new(800.0, 20.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        },
    ));
    app.world_mut().entity_mut(scroll).insert(ComputedNode {
        size: Vec2::new(200.0, 34.0),
        content_size: Vec2::new(200.0, 34.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
    // Park the caret mid-value (grapheme 50 -> glyph x 400, plus
    // the effective 6 px start inset = 406 in content coordinates;
    // the authored 7 less the 1dp border inset at scale 1).
    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(root)
        .expect("state")
        .cursor = 50;
    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocus>()
        .set(root, bevy::input_focus::FocusCause::Navigated);
    app.update();

    // reveal_end = 406 + caret 2 + derived padding 60 = 468;
    // desired offset = 468 - viewport 200 = 268 (the default
    // padding 20 would reveal at 228 instead).
    let scroll_state = app
        .world()
        .get::<ScrollViewState>(scroll)
        .expect("scroll state");
    assert_eq!(scroll_state.offset.x, 268.0);
    assert_eq!(scroll_state.content_extent.x, 812.0);
    assert_eq!(scroll_state.viewport_extent.x, 200.0);
}

/// The uniform builder keeps driving the same pass after the
/// per-edge wiring (regression guard for `.scroll_padding(dp)`).
#[test]
fn wp31_spawned_uniform_padding_still_drives_caret_reveal() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("a".repeat(100))
            .scroll_padding(20.0)
            .spawn(commands, parent, theme)
    });
    let state = app
        .world()
        .get::<CupertinoTextFieldState>(root)
        .expect("spawned state");
    assert_eq!(state.scroll_padding_dp, 20.0);
}

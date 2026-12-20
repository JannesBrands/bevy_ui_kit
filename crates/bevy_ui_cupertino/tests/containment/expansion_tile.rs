//! Expansion tile tests, split from `containment`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use std::sync::{Arc, Mutex};

use bevy::ecs::observer::On;
use bevy::math::{Rot2, Vec2};
use bevy::text::{FontSize, FontWeight, TextFont};
use bevy::ui::{ComputedNode, Display, Node, UiTransform, Val};
use bevy::ui_widgets::Button;

use bevy_ui_cupertino::components::containment::{
    CupertinoExpansionChanged, CupertinoExpansionTile, CupertinoExpansionTileBody,
    CupertinoExpansionTileChevron, CupertinoExpansionTileHeader, CupertinoExpansionTileParts,
    CupertinoExpansionTileState, CupertinoExpansionTileText, CupertinoExpansionTileTransitionMode,
    EXPANSION_TILE_CHEVRON_TURNS, EXPANSION_TILE_DURATION_MS, EXPANSION_TILE_HEADER_HEIGHT_DP,
};
use bevy_ui_cupertino::foundation::UiOpacity;

use super::common::{containment_test_app, descendants_with, tick};
use super::{activate, spawn_in_root};

/// Collects every event of type `$event` triggered on `$target`.
macro_rules! collect_events {
    ($app:ident, $target:expr, $event:ty) => {{
        let sink: Arc<Mutex<Vec<$event>>> = Arc::new(Mutex::new(Vec::new()));
        let handle = Arc::clone(&sink);
        $app.world_mut()
            .entity_mut($target)
            .observe(move |event: On<$event>| {
                handle.lock().unwrap().push((*event).clone());
            });
        sink
    }};
}

// ---------------------------------------------------------------------------
// Expansion tiles
// ---------------------------------------------------------------------------

#[test]
fn expansion_tile_toggles_and_emits() {
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoExpansionTile::new("Details")
            .child("Hidden row")
            .spawn(commands, parent, theme)
    });
    let header = app
        .world()
        .get::<CupertinoExpansionTileParts>(tile)
        .unwrap()
        .header;
    assert!(app.world().get::<Button>(header).is_some());
    assert_eq!(
        app.world().get::<Node>(header).unwrap().min_height,
        Val::Px(EXPANSION_TILE_HEADER_HEIGHT_DP)
    );
    let events = collect_events!(app, tile, CupertinoExpansionChanged);

    activate(&mut app, header);
    assert!(
        app.world()
            .get::<CupertinoExpansionTileState>(tile)
            .unwrap()
            .expanded
    );
    {
        let events = events.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert!(events[0].expanded);
        assert_eq!(events[0].entity, tile);
    }

    activate(&mut app, header);
    assert!(
        !app.world()
            .get::<CupertinoExpansionTileState>(tile)
            .unwrap()
            .expanded
    );
    assert_eq!(events.lock().unwrap().len(), 2);
}

#[test]
fn expansion_tile_animation_state() {
    let mut state = CupertinoExpansionTileState::new(false);
    assert_eq!(state.height_factor(), 0.0);
    assert_eq!(state.chevron_turns(), 0.0);

    state.set_expanded(true);
    assert!(state.is_animating());
    assert!(state.advance(EXPANSION_TILE_DURATION_MS as f32 / 2000.0, false));
    let half = state.height_factor();
    assert!(half > 0.0);
    assert!(half < 1.0);
    assert!(state.chevron_turns() > 0.0);
    assert!(state.chevron_turns() < EXPANSION_TILE_CHEVRON_TURNS);

    let _ = state.advance(1.0, false);
    assert_eq!(state.height_factor(), 1.0);
    assert_eq!(state.chevron_turns(), EXPANSION_TILE_CHEVRON_TURNS);
    assert!(!state.is_animating());

    // Reduced Motion snaps in the first step.
    let mut reduced = CupertinoExpansionTileState::new(false);
    reduced.set_expanded(true);
    let _ = reduced.advance(0.0, true);
    assert_eq!(reduced.height_factor(), 1.0);
    assert_eq!(reduced.chevron_turns(), EXPANSION_TILE_CHEVRON_TURNS);
}

#[test]
fn expansion_tile_body_visibility() {
    let mut app = containment_test_app();
    let collapsed = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoExpansionTile::new("Closed")
            .child("Row")
            .spawn(commands, parent, theme)
    });
    let expanded = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoExpansionTile::new("Open")
            .child("Row")
            .initially_expanded(true)
            .spawn(commands, parent, theme)
    });

    let collapsed_parts = *app
        .world()
        .get::<CupertinoExpansionTileParts>(collapsed)
        .unwrap();
    let expanded_parts = *app
        .world()
        .get::<CupertinoExpansionTileParts>(expanded)
        .unwrap();
    // WP-11/C51: a collapsed tile with no measured height yet sits
    // in the zero-height measuring state (the inner content node
    // still lays out, Flutter's `Align(heightFactor: 0)`), so the
    // first expand animates from a known height instead of popping.
    assert_eq!(
        app.world()
            .get::<Node>(collapsed_parts.body)
            .unwrap()
            .display,
        Display::Flex
    );
    assert_eq!(
        app.world()
            .get::<Node>(collapsed_parts.body)
            .unwrap()
            .height,
        Val::Px(0.0)
    );
    assert!(
        app.world()
            .get::<bevy_ui_cupertino::CupertinoExpansionTileContent>(collapsed_parts.content)
            .is_some(),
        "inner full-height content node exists"
    );
    assert_eq!(
        app.world()
            .get::<Node>(expanded_parts.body)
            .unwrap()
            .display,
        Display::Flex
    );
    assert!(
        app.world()
            .get::<CupertinoExpansionTileBody>(expanded_parts.body)
            .is_some()
    );
    assert!(
        app.world()
            .get::<CupertinoExpansionTileHeader>(expanded_parts.header)
            .is_some()
    );
    assert!(
        app.world()
            .get::<CupertinoExpansionTileChevron>(expanded_parts.chevron)
            .is_some()
    );
    assert_ne!(
        app.world()
            .get::<UiTransform>(expanded_parts.chevron)
            .unwrap()
            .rotation,
        Rot2::IDENTITY
    );
    assert_eq!(
        descendants_with::<CupertinoExpansionTileText>(&app, expanded).len(),
        1
    );
}

#[test]
fn expansion_tile_default_fade_mode_fades_extended_body() {
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoExpansionTile::new("Details")
            .child("Row")
            .spawn(commands, parent, theme)
    });
    let parts = *app
        .world()
        .get::<CupertinoExpansionTileParts>(tile)
        .unwrap();
    assert_eq!(
        app.world()
            .get::<CupertinoExpansionTileState>(tile)
            .unwrap()
            .transition_mode,
        CupertinoExpansionTileTransitionMode::Fade
    );
    assert_eq!(
        app.world().get::<Node>(parts.body).unwrap().display,
        Display::Flex,
        "collapsed measuring state (WP-11/C51)"
    );

    activate(&mut app, parts.header);
    tick(&mut app, std::time::Duration::from_millis(125));

    let body_node = app.world().get::<Node>(parts.body).unwrap();
    assert_eq!(body_node.display, Display::Flex);
    assert_eq!(
        body_node.height,
        Val::Auto,
        "unmeasured fallback stays auto in the headless harness"
    );
    let opacity = app.world().get::<UiOpacity>(parts.body).unwrap();
    assert!((opacity.0 - 0.5).abs() < 0.06, "opacity {}", opacity.0);

    // Clip mode keeps the body opaque while its height animates.
    let mut clip = CupertinoExpansionTileState::with_transition_mode(
        false,
        EXPANSION_TILE_DURATION_MS,
        CupertinoExpansionTileTransitionMode::Clip,
    );
    clip.set_expanded(true);
    let _ = clip.advance(0.125, false);
    assert_eq!(clip.body_opacity(), 1.0);
}

#[test]
fn chevron_sits_in_square_box_at_w900() {
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoExpansionTile::new("Title")
            .child("Body")
            .spawn(commands, parent, theme)
    });
    let parts = app
        .world()
        .get::<CupertinoExpansionTileParts>(tile)
        .unwrap();
    let chevron = parts.chevron;
    let node = app.world().get::<Node>(chevron).unwrap();
    // Square sized by the ambient text font size (17 dp default).
    assert_eq!(node.width, Val::Px(17.0));
    assert_eq!(node.height, Val::Px(17.0));
    // The icon inside is 15 pt at w900.
    let icon = app
        .world()
        .get::<bevy::ecs::hierarchy::Children>(chevron)
        .unwrap()
        .iter()
        .copied()
        .next()
        .expect("chevron icon");
    let font = app.world().get::<TextFont>(icon).unwrap();
    assert_eq!(font.font_size, FontSize::Px(15.0));
    assert_eq!(font.weight, FontWeight(900));
}

#[test]
fn clip_mode_measures_body_height_after_layout() {
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoExpansionTile::new("Title")
            .initially_expanded(true)
            .transition_mode(CupertinoExpansionTileTransitionMode::Clip)
            .child("Body")
            .spawn(commands, parent, theme)
    });
    let parts = *app
        .world()
        .get::<CupertinoExpansionTileParts>(tile)
        .unwrap();
    let body = parts.body;
    // Simulate a layout pass measuring the inner content node at
    // 120 dp full height (the wrapper may be clipped — WP-11/C51).
    app.world_mut()
        .entity_mut(parts.content)
        .insert(ComputedNode {
            size: Vec2::new(300.0, 120.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        });
    app.update();
    assert_eq!(
        app.world()
            .get::<CupertinoExpansionTileState>(tile)
            .unwrap()
            .content_height_dp,
        120.0,
        "expanded clip body height is measured post-layout"
    );

    // Collapsing now animates an explicit pixel height.
    app.world_mut()
        .get_mut::<CupertinoExpansionTileState>(tile)
        .unwrap()
        .set_expanded(false);
    tick(&mut app, std::time::Duration::from_millis(125));
    let height = app.world().get::<Node>(body).unwrap().height;
    assert!(
        matches!(height, Val::Px(value) if value > 1.0 && value < 119.0),
        "mid-collapse height should be an animated Px between 0 and 120, got {height:?}"
    );
}

#[test]
fn expansion_tile_structure_mirrors_flutter_header_and_body() {
    // Flutter's `CupertinoExpansionTile` (`cupertino/expansion_tile.dart:74,176-191`)
    // is a tappable `CupertinoListTile` header (title + rotating chevron)
    // over the child body; the widget is a legitimate framework primitive
    // the gallery demos on both sides (`cupertino.dart:537` in the vendored
    // Flutter gallery, `cupertino_extra.rs:236` in the Bevy gallery), so the
    // Bevy entity shape mirrors it: state + parts on the root, a `Button`
    // header carrying title + chevron, and body text rows under the body.
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoExpansionTile::new("Advanced")
            .children(["Expanded content stays inside the section."])
            .spawn(commands, parent, theme)
    });
    let parts = *app
        .world()
        .get::<CupertinoExpansionTileParts>(tile)
        .unwrap();
    assert!(
        app.world()
            .get::<CupertinoExpansionTileState>(tile)
            .is_some()
    );
    assert!(
        app.world()
            .get::<CupertinoExpansionTileHeader>(parts.header)
            .is_some_and(|header| header.tile == tile),
        "header points back at the tile root"
    );
    assert!(app.world().get::<Button>(parts.header).is_some());
    let chevron_in_header = app
        .world()
        .get::<bevy::ecs::hierarchy::Children>(parts.header)
        .unwrap()
        .iter()
        .copied()
        .any(|child| child == parts.chevron);
    assert!(chevron_in_header, "chevron rides inside the header");
    assert!(
        app.world()
            .get::<CupertinoExpansionTileChevron>(parts.chevron)
            .is_some()
    );
    assert!(
        app.world()
            .get::<CupertinoExpansionTileBody>(parts.body)
            .is_some()
    );
    let rows = descendants_with::<CupertinoExpansionTileText>(&app, parts.body);
    assert_eq!(rows.len(), 1, "one body text row per configured child");
    assert_eq!(
        app.world()
            .get::<CupertinoExpansionTileText>(rows[0])
            .unwrap()
            .index,
        0
    );
}

#[test]
fn fade_mode_height_animates_in_flow_with_raw_linear_opacity() {
    // Re-audit C-14 / WP-11/C51: fade mode animates the in-flow
    // height (`fraction × contentHeight`, clipped) like clip mode;
    // only the opacity differs, and it follows the *raw* linear
    // controller value (Flutter `FadeTransition` over the uncurved
    // animation), not the eased height factor.
    let mut app = containment_test_app();
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoExpansionTile::new("Details")
            .child("Row")
            .content_height(120.0)
            .spawn(commands, parent, theme)
    });
    let parts = *app
        .world()
        .get::<CupertinoExpansionTileParts>(tile)
        .unwrap();

    activate(&mut app, parts.header);
    // Quarter of the 250 ms duration: raw = 0.25, eased ≈ 0.13.
    tick(&mut app, std::time::Duration::from_millis(63));

    let body_node = app.world().get::<Node>(parts.body).unwrap();
    assert_eq!(
        body_node.overflow,
        bevy::ui::Overflow::clip(),
        "fade mode clips like clip mode now"
    );
    assert!(
        matches!(body_node.height, Val::Px(height) if height > 4.0 && height < 29.0),
        "eased height at quarter progress should be well below the raw 30 dp, got {:?}",
        body_node.height
    );
    let opacity = app.world().get::<UiOpacity>(parts.body).unwrap();
    assert!(
        (opacity.0 - 0.25).abs() < 0.04,
        "fade opacity follows the raw linear value ~0.25, got {}",
        opacity.0
    );
}

#[test]
fn expansion_body_entity_and_controller_methods() {
    // WP-11/C51: the body accepts a pre-spawned entity subtree
    // (Flutter's arbitrary `child`), and the state component is
    // the programmatic controller (`expand`/`collapse`).
    let mut app = containment_test_app();
    let mut body_entity: Option<bevy::ecs::entity::Entity> = None;
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        let entity = commands.spawn(Node::default()).id();
        body_entity = Some(entity);
        CupertinoExpansionTile::new("Details")
            .body_entity(entity)
            .spawn(commands, parent, theme)
    });
    let parts = *app
        .world()
        .get::<CupertinoExpansionTileParts>(tile)
        .unwrap();
    let body_entity = body_entity.expect("body entity spawned");
    assert_eq!(
        app.world()
            .get::<bevy::ecs::hierarchy::ChildOf>(body_entity)
            .unwrap()
            .parent(),
        parts.content,
        "body entity rides inside the inner content node"
    );
    assert_eq!(
        descendants_with::<CupertinoExpansionTileText>(&app, tile),
        Vec::<bevy::ecs::entity::Entity>::new()
    );

    // Controller spellings on the state component.
    app.world_mut()
        .get_mut::<CupertinoExpansionTileState>(tile)
        .unwrap()
        .expand();
    assert!(
        app.world()
            .get::<CupertinoExpansionTileState>(tile)
            .unwrap()
            .expanded
    );
    app.world_mut()
        .get_mut::<CupertinoExpansionTileState>(tile)
        .unwrap()
        .collapse();
    assert!(
        !app.world()
            .get::<CupertinoExpansionTileState>(tile)
            .unwrap()
            .expanded
    );
}

#[test]
fn expansion_rtl_header_reverses_and_mirrors_chevron() {
    // WP-11/C49 + WP-4/C-05 (CUP-06): the header is a list-tile row, so
    // in RTL it lays out reversed with mirrored padding. The chevron
    // is Flutter's thin `right_chevron` (`expansion_tile.dart:151`):
    // its glyph flips to `left_chevron` at runtime via the icon sync,
    // with no negative-scale mirror transform on the rotating wrapper.
    use bevy::ui::FlexDirection;
    use bevy::ui::widget::Text;
    use bevy_ui_cupertino::foundations::icons::{CupertinoIcon, CupertinoIconGlyph};
    use bevy_ui_cupertino::foundations::theme::{CupertinoTextDirection, CupertinoThemeData};

    let mut app = containment_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .direction = CupertinoTextDirection::Rtl;
    let tile = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoExpansionTile::new("Details")
            .child("Row")
            .spawn(commands, parent, theme)
    });
    let parts = *app
        .world()
        .get::<CupertinoExpansionTileParts>(tile)
        .unwrap();
    let header_node = app.world().get::<Node>(parts.header).unwrap();
    assert_eq!(header_node.flex_direction, FlexDirection::RowReverse);
    assert_eq!(header_node.padding.left, Val::Px(14.0));
    assert_eq!(header_node.padding.right, Val::Px(20.0));
    let chevron_transform = app.world().get::<UiTransform>(parts.chevron).unwrap();
    assert_eq!(chevron_transform.scale.x, 1.0);
    let chevron_icon = descendants_with::<CupertinoIconGlyph>(&app, parts.chevron)
        .into_iter()
        .next()
        .unwrap();
    assert_eq!(
        app.world()
            .get::<CupertinoIconGlyph>(chevron_icon)
            .unwrap()
            .0,
        CupertinoIcon::RightChevron
    );
    app.update();
    assert_eq!(
        app.world().get::<Text>(chevron_icon).unwrap().0,
        CupertinoIcon::LeftChevron.glyph()
    );
    let chevron_transform = app.world().get::<UiTransform>(parts.chevron).unwrap();
    assert_eq!(chevron_transform.scale.x, 1.0);
}

#[test]
fn expansion_header_hint_comes_from_localizations_resource() {
    // WP-7: the step system composes the header semantics hint from
    // `CupertinoLocalizations` (Flutter
    // `cupertino/expansion_tile.dart:179-181`): collapsed reads
    // `expandedHint` + collapsed tap hint, expanded reads
    // `collapsedHint` + expanded tap hint.
    use bevy_ui_cupertino::foundation::SemanticsProperties;
    use bevy_ui_cupertino::foundations::CupertinoLocalizations;

    let mut app = containment_test_app();
    app.insert_resource(CupertinoLocalizations::default().with_expansion_tile_hints(
        "tap-to-collapse",
        "tap-to-expand",
        "C",
        "D",
        "StateE",
        "StateF",
    ));
    let collapsed = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoExpansionTile::new("Closed")
            .child("Row")
            .spawn(commands, parent, theme)
    });
    let expanded = spawn_in_root(&mut app, |commands, parent, theme| {
        CupertinoExpansionTile::new("Open")
            .initially_expanded(true)
            .child("Row")
            .spawn(commands, parent, theme)
    });
    app.update();
    let collapsed_header = app
        .world()
        .get::<CupertinoExpansionTileParts>(collapsed)
        .unwrap()
        .header;
    let expanded_header = app
        .world()
        .get::<CupertinoExpansionTileParts>(expanded)
        .unwrap()
        .header;
    assert_eq!(
        app.world()
            .get::<SemanticsProperties>(collapsed_header)
            .unwrap()
            .hint
            .as_deref(),
        Some("StateE\n tap-to-expand")
    );
    assert_eq!(
        app.world()
            .get::<SemanticsProperties>(expanded_header)
            .unwrap()
            .hint
            .as_deref(),
        Some("StateF\n tap-to-collapse")
    );
}

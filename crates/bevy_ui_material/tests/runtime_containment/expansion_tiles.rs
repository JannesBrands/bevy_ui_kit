use super::common::{
    children_of, close_enough, color_close, current_theme, spawn_ui_frame, test_app_containment,
    test_app_with_ui, tick,
};

use super::{click_pointer, display_of};

use std::assert_matches;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input_focus::tab_navigation::TabIndex;

use bevy::prelude::Node;

use bevy::text::TextColor;
use bevy::ui::{BorderColor, Display, InteractionDisabled, UiRect, UiTransform, Val};

use bevy_ui_foundation::{AnimatedPaddingState, TickerModeNode};

use bevy_ui_material::components::containment::{
    EXPANSION_PANEL_EXPANDED_HEADER_PADDING_SIDE_DP, EXPANSION_PANEL_HEADER_MIN_HEIGHT_DP,
    EXPANSION_TILE_DURATION_MS, EXPANSION_TILE_ICON_TURNS, Md3ExpansionChanged, Md3ExpansionPanel,
    Md3ExpansionPanelGroup, Md3ExpansionPanelList, Md3ExpansionPanelWrapper, Md3ExpansionTile,
    Md3ExpansionTileBody, Md3ExpansionTileIcon, Md3ExpansionTileParts, Md3ExpansionTileState,
    expansion_panel_header_padding_dp,
};

use bevy_ui_material::core::states::Md3Disabled;

use bevy_ui_material::{ElevationLevel, Md3RippleState, Md3Theme, SemanticToken, ThemeElevation};

/// Returns `true` when two angles agree modulo a full turn.
///
/// `Rot2` normalizes into `(-π, π]`, so a half turn reads back as `-π` even
/// though it was constructed from `+π`.
fn angle_near(actual: f32, expected: f32) -> bool {
    let delta = (actual - expected).rem_euclid(std::f32::consts::TAU);
    delta.min(std::f32::consts::TAU - delta) < 1e-3
}

#[test]
fn expansion_tile_animates_body_height_and_chevron() {
    // Flutter's `ExpansionTile` expands over 200 ms with `Curves.easeIn`,
    // rotates `Icons.expand_more` by half a turn, and tweens icon/text colours
    // on the same curve (`expansion_tile.dart:27, 283-292, 814-900`).
    let mut app = test_app_containment(Duration::from_millis(50));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .subtitle("Tap to expand")
            .child("First row")
            .content_height(80.0)
            .spawn(parent, theme)
    });

    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts");
    let state = *app
        .world()
        .get::<Md3ExpansionTileState>(tile)
        .expect("expansion state");
    assert!(!state.is_expanded());
    assert_eq!(state.height_factor(), 0.0);
    assert!(close_enough(
        state.duration_secs,
        EXPANSION_TILE_DURATION_MS as f32 / 1000.0,
        1e-3
    ));
    assert_eq!(display_of(&app, parts.body), Display::None);
    assert!(
        app.world()
            .get::<Md3ExpansionTileBody>(parts.body)
            .is_some()
    );
    assert!(
        app.world()
            .get::<Md3ExpansionTileIcon>(parts.icon.expect("chevron"))
            .is_some()
    );

    let header_node = app
        .world()
        .get::<Node>(parts.header)
        .expect("expansion header");
    // This tile carries a subtitle, so the two-line ListTile tier applies:
    // 72 dp instead of the one-line 56 dp (F50, `list_tile.dart:1497-1499`).
    assert_eq!(
        header_node.min_height,
        Val::Px(
            bevy_ui_material::components::containment::EXPANSION_TILE_SUBTITLE_HEADER_HEIGHT_DP
        ),
        "a subtitle header keeps Flutter's 72 dp minimum height"
    );
    assert_eq!(header_node.padding, UiRect::axes(Val::Px(16.0), Val::ZERO));
    // Flutter's header is transparent: the ripple only paints the ink state
    // layer, never an opaque `surface` base.
    let ripple = app
        .world()
        .get::<Md3RippleState>(parts.header)
        .expect("header ripple");
    assert!((ripple.base_alpha - 0.0).abs() < 1e-6);
    assert_eq!(ripple.corner_radii_px, bevy::math::Vec4::ZERO);

    click_pointer(&mut app, parts.header);
    let state = *app
        .world()
        .get::<Md3ExpansionTileState>(tile)
        .expect("expansion state");
    assert!(state.is_expanded());
    assert_eq!(display_of(&app, parts.body), Display::Flex);
    let mid = state.height_factor();
    assert!(mid > 0.0 && mid < 1.0, "mid-flight factor was {mid}");
    let body_height = app.world().get::<Node>(parts.body).expect("body").height;
    assert_matches!(
        body_height,
        Val::Px(height) if height > 0.0 && height < 80.0,
        "the body follows the eased factor, got {body_height:?}"
    );

    for _ in 0..6 {
        app.update();
    }
    let state = *app
        .world()
        .get::<Md3ExpansionTileState>(tile)
        .expect("expansion state");
    assert_eq!(state.height_factor(), 1.0);
    assert!(!state.is_animating());
    assert_eq!(
        app.world().get::<Node>(parts.body).expect("body").height,
        Val::Auto,
        "a fully expanded body returns to intrinsic height"
    );
    let icon = parts.icon.expect("chevron");
    let rotation = app
        .world()
        .get::<UiTransform>(icon)
        .expect("icon transform")
        .rotation
        .as_radians();
    assert!(angle_near(
        rotation,
        std::f32::consts::TAU * EXPANSION_TILE_ICON_TURNS
    ));
    let scheme = current_theme(&app).color_scheme();
    assert!(color_close(
        app.world().get::<TextColor>(icon).expect("icon colour").0,
        scheme.color(SemanticToken::Primary)
    ));
    let border = app
        .world()
        .get::<BorderColor>(tile)
        .expect("expanded border");
    assert!(color_close(
        border.top,
        scheme.color(SemanticToken::Outline)
    ));
    // The tile shape carries top/bottom borders only (no side borders), so
    // a collapsed tile stacks 56 dp header + 1 + 1 dp borders = 58 dp.
    let tile_node = app.world().get::<Node>(tile).expect("tile node");
    assert_eq!(tile_node.border.top, Val::Px(1.0));
    assert_eq!(tile_node.border.bottom, Val::Px(1.0));
    assert_eq!(tile_node.border.left, Val::ZERO);
    assert_eq!(tile_node.border.right, Val::ZERO);

    // Collapsing runs the same transition backwards and hides the body.
    click_pointer(&mut app, parts.header);
    assert!(
        !app.world()
            .get::<Md3ExpansionTileState>(tile)
            .expect("expansion state")
            .is_expanded()
    );
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(display_of(&app, parts.body), Display::None);
    assert_eq!(
        app.world().get::<Node>(parts.body).expect("body").height,
        Val::Px(0.0)
    );
    let rotation = app
        .world()
        .get::<UiTransform>(icon)
        .expect("icon transform")
        .rotation
        .as_radians();
    assert!(close_enough(rotation, 0.0, 1e-3));
}

#[test]
fn expansion_tile_reduced_motion_snaps_to_the_end_state() {
    // `MediaQuery.disableAnimations` collapses the transition: the height
    // factor and the chevron reach their end value in the first frame.
    let mut app = test_app_containment(Duration::from_millis(16));
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Now")
            .child("Content")
            .content_height(64.0)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts");

    click_pointer(&mut app, parts.header);
    let state = *app
        .world()
        .get::<Md3ExpansionTileState>(tile)
        .expect("expansion state");
    assert!(state.is_expanded());
    assert_eq!(state.height_factor(), 1.0);
    assert!(!state.is_animating());
    assert_eq!(display_of(&app, parts.body), Display::Flex);
    assert_eq!(
        app.world().get::<Node>(parts.body).expect("body").height,
        Val::Auto
    );
    assert!(angle_near(
        app.world()
            .get::<UiTransform>(parts.icon.expect("chevron"))
            .expect("icon transform")
            .rotation
            .as_radians(),
        std::f32::consts::TAU * EXPANSION_TILE_ICON_TURNS
    ));

    // ... and collapses without an intermediate frame as well.
    click_pointer(&mut app, parts.header);
    assert_eq!(display_of(&app, parts.body), Display::None);
    assert_eq!(
        app.world()
            .get::<Md3ExpansionTileState>(tile)
            .expect("expansion state")
            .height_factor(),
        0.0
    );
}

#[test]
fn expansion_tile_disabled_and_event_contract() {
    // A disabled tile keeps `ListTile(enabled: false)` semantics: no pointer
    // activation, but the state machine stays available
    // (`expansion_tile.dart:958-962`).
    let mut app = test_app_containment(Duration::from_millis(16));
    let disabled = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Disabled")
            .child("Hidden")
            .disabled(true)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(disabled)
        .expect("expansion parts");
    assert!(app.world().get::<Md3Disabled>(disabled).is_some());
    assert!(
        app.world()
            .get::<InteractionDisabled>(parts.header)
            .is_some()
    );
    assert!(
        app.world().get::<TabIndex>(parts.header).is_none(),
        "disabled headers stay out of the tab ring"
    );
    click_pointer(&mut app, parts.header);
    assert!(
        !app.world()
            .get::<Md3ExpansionTileState>(disabled)
            .expect("expansion state")
            .is_expanded()
    );

    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .child("Row")
            .content_height(48.0)
            .spawn(parent, theme)
    });
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    app.world_mut()
        .entity_mut(tile)
        .observe(move |event: On<Md3ExpansionChanged>| {
            sink.lock().expect("expansion log").push(event.expanded);
        });
    let header = app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts")
        .header;
    click_pointer(&mut app, header);
    click_pointer(&mut app, header);
    assert_eq!(
        *log.lock().expect("expansion log"),
        vec![true, false],
        "every toggle emits `Md3ExpansionChanged`"
    );
}

#[test]
fn expansion_panel_list_enforces_radio_single_open() {
    // `ExpansionPanelList.radio` keeps at most one panel open and inserts a
    // `MaterialGap` around the expanded panel (`expansion_panel.dart:185-230,
    // 370-400`).
    let mut app = test_app_containment(Duration::from_millis(16));
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .radio(true)
            .panel(
                Md3ExpansionPanel::new("Shipping")
                    .row("Main Street 1")
                    .expanded(true),
            )
            .panel(Md3ExpansionPanel::new("Payment").row("Card"))
            .spawn(parent, theme)
    });

    let group = app
        .world()
        .get::<Md3ExpansionPanelGroup>(list)
        .expect("panel group");
    assert!(group.radio);
    assert_eq!(
        app.world().get::<ThemeElevation>(list),
        Some(&ThemeElevation::new(ElevationLevel::Level2))
    );

    let children = children_of(&app, list);
    assert_eq!(
        children.len(),
        3,
        "two panel wrappers and one material gap around the expanded panel"
    );
    let wrappers: Vec<Entity> = children
        .iter()
        .copied()
        .filter(|entity| {
            app.world()
                .get::<Md3ExpansionPanelWrapper>(*entity)
                .is_some()
        })
        .collect();
    assert_eq!(wrappers.len(), 2);
    let tiles: Vec<Entity> = wrappers
        .iter()
        .map(|wrapper| children_of(&app, *wrapper)[0])
        .collect();
    assert_eq!(tiles.len(), 2);
    assert!(
        app.world()
            .get::<Md3ExpansionTileState>(tiles[0])
            .expect("first panel")
            .is_expanded()
    );
    assert!(
        !app.world()
            .get::<Md3ExpansionTileState>(tiles[1])
            .expect("second panel")
            .is_expanded()
    );

    // Panels default to `canTapOnHeader = false`
    // (`expansion_panel.dart:83`), so the second panel opens through its
    // expand icon, not its header.
    let second_icon = app
        .world()
        .get::<Md3ExpansionTileParts>(tiles[1])
        .expect("second panel parts")
        .icon
        .expect("second panel icon");
    click_pointer(&mut app, second_icon);
    assert!(
        app.world()
            .get::<Md3ExpansionTileState>(tiles[1])
            .expect("second panel")
            .is_expanded()
    );
    assert!(
        !app.world()
            .get::<Md3ExpansionTileState>(tiles[0])
            .expect("first panel")
            .is_expanded(),
        "opening one panel collapses its siblings"
    );
    // The radio close retargets the sibling wrapper padding back to 0
    // even though the sibling emits no toggle event of its own, while
    // the opened panel's wrapper targets the expanded padding
    // (`expansion_panel.dart:425-428`).
    let first_padding = app
        .world()
        .get::<AnimatedPaddingState>(wrappers[0])
        .expect("first wrapper padding");
    assert_eq!(
        first_padding
            .top_timed
            .expect("first wrapper timed top padding")
            .to,
        0.0,
        "radio-closed sibling loses its expanded header padding"
    );
    let second_padding = app
        .world()
        .get::<AnimatedPaddingState>(wrappers[1])
        .expect("second wrapper padding");
    assert_eq!(
        second_padding
            .top_timed
            .expect("second wrapper timed top padding")
            .to,
        EXPANSION_PANEL_EXPANDED_HEADER_PADDING_SIDE_DP,
        "opened panel gains the expanded header padding"
    );
}

/// Smoke: `md_expansion_tile` and `md_expansion_panel_list` spawn their
/// root state/marker.
#[test]
fn md_expansion_wrappers_spawn_root_state() {
    use bevy_ui_material::components::containment::{md_expansion_panel_list, md_expansion_tile};

    let mut app = test_app_containment(Duration::ZERO);
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        md_expansion_tile(parent, theme, "Shipping")
    });
    let list = spawn_ui_frame(&mut app, md_expansion_panel_list);
    app.update();

    let state = app
        .world()
        .entity(tile)
        .get::<Md3ExpansionTileState>()
        .expect("md_expansion_tile root state");
    assert!(!state.expanded, "tiles spawn collapsed by default");
    let group = app
        .world()
        .entity(list)
        .get::<Md3ExpansionPanelGroup>()
        .expect("md_expansion_panel_list root marker");
    assert!(!group.radio, "the default panel list is not radio");
}

#[test]
fn expansion_header_height_follows_subtitle_and_dense_tiers() {
    // F50: ListTile tiers 56/72 (dense 48/64) by subtitle presence.
    use bevy_ui_material::components::containment::expansion_header_height_dp;

    assert_eq!(expansion_header_height_dp(false, false), 56.0);
    assert_eq!(expansion_header_height_dp(false, true), 72.0);
    assert_eq!(expansion_header_height_dp(true, false), 48.0);
    assert_eq!(expansion_header_height_dp(true, true), 64.0);

    let mut app = test_app_containment(Duration::ZERO);
    let dense_subtitle = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("T")
            .dense(true)
            .subtitle("S")
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(dense_subtitle)
        .expect("parts");
    assert_eq!(
        app.world()
            .get::<Node>(parts.header)
            .expect("header")
            .min_height,
        Val::Px(64.0)
    );

    // An explicit `min_tile_height` above the tier raises the header.
    let raised = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("T")
            .min_tile_height(80.0)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(raised)
        .expect("parts");
    assert_eq!(
        app.world()
            .get::<Node>(parts.header)
            .expect("header")
            .min_height,
        Val::Px(80.0)
    );

    // Regression (parity F4 containment): an explicit `min_tile_height`
    // replaces the tier instead of only raising it (Flutter
    // `_targetTileHeight = _minTileHeight ?? _defaultTileHeight`,
    // `list_tile.dart:1503`). The Flutter gallery pins every header to
    // the one-line 56 dp row even with a subtitle packed into the title
    // column (`minTileHeight: _headerHeight`, `containment.dart:1715`),
    // so a subtitle tile pinned at 56 must not jump to the 72 dp tier.
    let pinned = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("T")
            .subtitle("S")
            .min_tile_height(56.0)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(pinned)
        .expect("parts");
    assert_eq!(
        app.world()
            .get::<Node>(parts.header)
            .expect("header")
            .min_height,
        Val::Px(56.0),
        "an explicit min_tile_height replaces the subtitle tier (list_tile.dart:1503)"
    );
}

#[test]
fn expansion_body_is_centered_shrink_wrapped_with_zero_default_gap() {
    // F51: Flutter centers the expanded body (`Align(center)` +
    // CrossAxisAlignment.center, no invented gap).
    use bevy::ui::{AlignItems, AlignSelf};

    let mut app = test_app_containment(Duration::ZERO);
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("T")
            .child("Row")
            .initially_expanded(true)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("parts");
    let body = app.world().get::<Node>(parts.body).expect("body node");
    assert_eq!(body.align_self, AlignSelf::Center);
    let content = app
        .world()
        .get::<Node>(parts.content)
        .expect("content node");
    assert_eq!(content.align_items, AlignItems::Center);
    assert_eq!(content.width, Val::Auto);
    assert_eq!(content.row_gap, Val::Px(0.0));
}

#[test]
fn expansion_can_tap_on_header_false_toggles_only_via_icon() {
    // F55: with can_tap_on_header off, header activation is ignored and
    // the chevron button toggles instead.
    let mut app = test_app_containment(Duration::from_millis(16));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("T")
            .child("Row")
            .can_tap_on_header(false)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("parts");

    click_pointer(&mut app, parts.header);
    assert!(
        !app.world()
            .get::<Md3ExpansionTileState>(tile)
            .expect("state")
            .is_expanded(),
        "header tap ignored when can_tap_on_header is false"
    );

    click_pointer(&mut app, parts.icon.expect("icon"));
    assert!(
        app.world()
            .get::<Md3ExpansionTileState>(tile)
            .expect("state")
            .is_expanded(),
        "icon tap toggles when can_tap_on_header is false"
    );
}

#[test]
fn expansion_maintain_state_false_rebuilds_body_rows() {
    // F52: maintain_state=false discards tile-owned body rows after
    // collapse and rebuilds them on the next expansion.
    let mut app = test_app_containment(Duration::from_millis(16));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("T")
            .child("Row one")
            .child("Row two")
            .maintain_state(false)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("parts");
    assert_eq!(
        children_of(&app, parts.content).len(),
        0,
        "a collapsed maintain_state=false tile spawns no body rows yet"
    );

    click_pointer(&mut app, parts.header);
    assert_eq!(
        children_of(&app, parts.content).len(),
        2,
        "expand rebuilds rows"
    );

    for _ in 0..20 {
        app.update();
    }
    click_pointer(&mut app, parts.header);
    for _ in 0..20 {
        app.update();
    }
    assert!(
        !app.world()
            .get::<Md3ExpansionTileState>(tile)
            .expect("state")
            .is_expanded()
    );
    assert_eq!(
        children_of(&app, parts.content).len(),
        0,
        "settled collapse discards body rows under maintain_state=false"
    );
}

#[test]
fn expansion_panel_gap_tracks_neighbour_expansion() {
    // F54: the MaterialGap follows its neighbouring panels' states.
    use bevy_ui_material::components::containment::Md3ExpansionPanelGap;

    let mut app = test_app_containment(Duration::from_millis(16));
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .panel(Md3ExpansionPanel::new("One").row("A"))
            .panel(Md3ExpansionPanel::new("Two").row("B"))
            .spawn(parent, theme)
    });
    let children = children_of(&app, list);
    assert_eq!(children.len(), 3, "gap node is always spawned");
    let gap = children[1];
    assert!(app.world().get::<Md3ExpansionPanelGap>(gap).is_some());
    // Collapsed, the gap node carries just the 1 dp inter-panel
    // divider (the sync system opens it to the full gap on expand).
    assert_eq!(
        app.world().get::<Node>(gap).expect("gap").height,
        Val::Px(1.0)
    );

    // The first panel sits inside its wrapper; with the panel default
    // `canTapOnHeader = false` (`expansion_panel.dart:83`) it toggles
    // through its expand icon.
    let first_tile = children_of(&app, children[0])[0];
    let first_icon = app
        .world()
        .get::<Md3ExpansionTileParts>(first_tile)
        .expect("first parts")
        .icon
        .expect("first icon");
    click_pointer(&mut app, first_icon);
    app.update();
    assert_eq!(
        app.world().get::<Node>(gap).expect("gap").height,
        Val::Px(16.0),
        "expanding a neighbour shows the 16 dp gap"
    );

    click_pointer(&mut app, first_icon);
    app.update();
    assert_eq!(
        app.world().get::<Node>(gap).expect("gap").height,
        Val::Px(1.0),
        "collapsing both neighbours hides the gap to the divider"
    );
}

#[test]
fn expansion_panel_list_passes_curve_duration_and_colors_to_tiles() {
    // F55/M10/M11: panel-list animation duration, expand-icon colour, and
    // divider colour reach the tiles; motion is fastOutSlowIn both ways.
    use bevy_ui_foundation::EasingCurve;
    use bevy_ui_material::components::containment::Md3ExpansionTileStyle;

    let mut app = test_app_containment(Duration::ZERO);
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .animation_duration_ms(400)
            .expand_icon_color(SemanticToken::Primary)
            .divider_color(SemanticToken::Outline)
            .panel(Md3ExpansionPanel::new("One").row("A"))
            .spawn(parent, theme)
    });
    let wrapper = children_of(&app, list)[0];
    assert!(
        app.world()
            .get::<Md3ExpansionPanelWrapper>(wrapper)
            .is_some(),
        "the panel tile sits inside its header wrapper"
    );
    let tile = children_of(&app, wrapper)[0];
    let state = app
        .world()
        .get::<Md3ExpansionTileState>(tile)
        .expect("tile state");
    assert!((state.duration_secs - 0.4).abs() < 1e-6);
    assert_eq!(state.expand_curve, EasingCurve::FastOutSlowIn);
    assert_eq!(state.collapse_curve, EasingCurve::FastOutSlowIn);
    let style = app
        .world()
        .get::<Md3ExpansionTileStyle>(tile)
        .expect("tile style");
    assert_eq!(style.icon_color, SemanticToken::Primary);
    assert_eq!(style.border_color, SemanticToken::Outline);
}

#[test]
fn expansion_panel_defaults_to_icon_only_toggle_and_opt_in_header_tap() {
    // Flutter `ExpansionPanel.canTapOnHeader` defaults to `false`
    // (`expansion_panel.dart:83`): tapping the header does nothing and
    // only the expand icon toggles — unlike a standalone
    // `ExpansionTile`, whose default is `true`
    // (`expansion_tile.dart:148`). The panel builder keeps the header
    // tap as an explicit opt-in.
    assert!(
        !Md3ExpansionPanel::new("Panel").can_tap_on_header,
        "Md3ExpansionPanel::new defaults can_tap_on_header to false (expansion_panel.dart:83)"
    );

    let mut app = test_app_containment(Duration::from_millis(16));
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .panel(Md3ExpansionPanel::new("Default").row("A"))
            .panel(
                Md3ExpansionPanel::new("OptIn")
                    .row("B")
                    .can_tap_on_header(true),
            )
            .spawn(parent, theme)
    });
    let wrappers: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3ExpansionPanelWrapper>(*entity)
                .is_some()
        })
        .collect();
    assert_eq!(wrappers.len(), 2);
    let default_tile = children_of(&app, wrappers[0])[0];
    let default_parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(default_tile)
        .expect("default panel parts");
    let opt_in_tile = children_of(&app, wrappers[1])[0];
    let opt_in_parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(opt_in_tile)
        .expect("opt-in panel parts");

    click_pointer(&mut app, default_parts.header);
    assert!(
        !app.world()
            .get::<Md3ExpansionTileState>(default_tile)
            .expect("default panel state")
            .is_expanded(),
        "header tap is ignored under the panel default"
    );

    click_pointer(&mut app, default_parts.icon.expect("default panel icon"));
    assert!(
        app.world()
            .get::<Md3ExpansionTileState>(default_tile)
            .expect("default panel state")
            .is_expanded(),
        "the expand icon toggles under the panel default"
    );

    click_pointer(&mut app, opt_in_parts.header);
    assert!(
        app.world()
            .get::<Md3ExpansionTileState>(opt_in_tile)
            .expect("opt-in panel state")
            .is_expanded(),
        "explicit can_tap_on_header(true) keeps the header tap working"
    );
}

#[test]
fn expansion_panel_wrapper_header_metrics_and_expanded_padding_targets() {
    // Flutter panel headers: collapsed height floor
    // `_kPanelHeaderCollapsedHeight = kMinInteractiveDimension` (48 dp,
    // `expansion_panel.dart:19`) and, while expanded, an animated margin
    // from `_kPanelHeaderExpandedDefaultPadding` —
    // `EdgeInsets.symmetric(vertical: 64 - 48)`, i.e. 16 dp above and
    // 16 dp below the header (`expansion_panel.dart:20-22, 425-428`).
    use bevy_ui_foundation::EasingCurve;

    assert_eq!(EXPANSION_PANEL_HEADER_MIN_HEIGHT_DP, 48.0);
    assert_eq!(EXPANSION_PANEL_EXPANDED_HEADER_PADDING_SIDE_DP, 16.0);
    assert_eq!(expansion_panel_header_padding_dp(true), 16.0);
    assert_eq!(expansion_panel_header_padding_dp(false), 0.0);

    let mut app = test_app_containment(Duration::from_millis(16));
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .animation_duration_ms(400)
            .panel(Md3ExpansionPanel::new("Open").row("A").expanded(true))
            .panel(Md3ExpansionPanel::new("Shut").row("B"))
            .spawn(parent, theme)
    });
    let wrappers: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3ExpansionPanelWrapper>(*entity)
                .is_some()
        })
        .collect();
    assert_eq!(wrappers.len(), 2);
    for wrapper in &wrappers {
        assert_eq!(
            app.world()
                .get::<Node>(*wrapper)
                .expect("wrapper node")
                .min_height,
            Val::Px(EXPANSION_PANEL_HEADER_MIN_HEIGHT_DP),
            "every panel wrapper carries the 48 dp header minimum (expansion_panel.dart:19)"
        );
    }

    // Initially settled padding follows the initial expanded state.
    let open_padding = app
        .world()
        .get::<AnimatedPaddingState>(wrappers[0])
        .expect("open wrapper padding");
    assert_eq!(open_padding.padding_value().top, Val::Px(16.0));
    // The margin's bottom component sits between header and body, not
    // below the tile: the wrapper bottom stays zero while expanded.
    assert_eq!(open_padding.padding_value().bottom, Val::ZERO);
    assert_eq!(open_padding.padding_value().left, Val::Px(0.0));
    let shut_padding = app
        .world()
        .get::<AnimatedPaddingState>(wrappers[1])
        .expect("shut wrapper padding");
    assert_eq!(
        shut_padding.padding_value(),
        UiRect::new(Val::Px(0.0), Val::Px(0.0), Val::Px(0.0), Val::Px(0.0)),
        "a collapsed panel starts without expanded header padding"
    );

    // Expanding retargets the wrapper padding on the tile's clock:
    // 400 ms `fastOutSlowIn` towards 8 dp top/bottom (`expansion_panel.dart:425-428`
    // takes the duration from `ExpansionPanelList.animationDuration`).
    let shut_tile = children_of(&app, wrappers[1])[0];
    let shut_icon = app
        .world()
        .get::<Md3ExpansionTileParts>(shut_tile)
        .expect("shut panel parts")
        .icon
        .expect("shut panel icon");
    click_pointer(&mut app, shut_icon);
    let retargeted = app
        .world()
        .get::<AnimatedPaddingState>(wrappers[1])
        .expect("shut wrapper padding");
    let top = retargeted.top_timed.expect("timed top padding");
    assert_eq!(top.to, EXPANSION_PANEL_EXPANDED_HEADER_PADDING_SIDE_DP);
    assert_eq!(
        retargeted.bottom_timed.expect("timed bottom padding").to,
        0.0,
        "the wrapper bottom stays zero; the body carries the margin bottom"
    );
    assert_eq!(retargeted.left_timed.expect("timed left padding").to, 0.0);
    assert_eq!(top.full_duration_secs, 0.4);
    assert_eq!(top.curve, EasingCurve::FastOutSlowIn);

    // Collapsing retargets back to zero on the same clock.
    click_pointer(&mut app, shut_icon);
    let collapsed = app
        .world()
        .get::<AnimatedPaddingState>(wrappers[1])
        .expect("shut wrapper padding");
    assert_eq!(
        collapsed.top_timed.expect("timed top padding").to,
        0.0,
        "collapsing removes the expanded header padding"
    );
    assert_eq!(
        collapsed.bottom_timed.expect("timed bottom padding").to,
        0.0
    );
}

#[test]
fn expansion_header_hint_follows_expanded_state() {
    // F53: the header description carries the localised state hint
    // ("Collapsed" while collapsed, "Expanded" while expanded).
    use bevy_ui_material::core::a11y::Md3A11yMeta;

    let mut app = test_app_containment(Duration::from_millis(16));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("T").child("Row").spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("parts");
    let description = |app: &bevy::app::App| {
        app.world()
            .get::<Md3A11yMeta>(parts.header)
            .expect("header a11y")
            .description
            .clone()
    };
    assert_eq!(description(&app).as_deref(), Some("Collapsed"));

    click_pointer(&mut app, parts.header);
    app.update();
    assert_eq!(description(&app).as_deref(), Some("Expanded"));
}

#[test]
fn expansion_tile_muted_accrual_jumps_on_resume() {
    // WP-27-3/C-L16 (ANIM-15): expanding under a disabled
    // `TickerMode` gate accrues the 200 ms factor without writing
    // the body (it stays collapsed); re-enabling paints the
    // wall-clock settled state (flex, full height) the same frame.
    let mut app = test_app_containment(Duration::from_millis(50));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .child("First row")
            .content_height(80.0)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts");
    assert_eq!(display_of(&app, parts.body), Display::None);

    app.world_mut()
        .entity_mut(tile)
        .insert(TickerModeNode { enabled: false });
    app.world_mut()
        .get_mut::<Md3ExpansionTileState>(tile)
        .expect("expansion state")
        .set_expanded(true);
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(
        display_of(&app, parts.body),
        Display::None,
        "no body write while the tile is muted"
    );

    app.world_mut()
        .entity_mut(tile)
        .insert(TickerModeNode { enabled: true });
    app.update();
    assert_eq!(
        display_of(&app, parts.body),
        Display::Flex,
        "resume paints the accumulated expansion"
    );
    assert_eq!(
        app.world().get::<Node>(parts.body).expect("body").height,
        Val::Auto,
        "the accrued 200 ms run settles fully expanded on resume"
    );
}

/// Panel tiles carry no top/bottom borders of their own — the list
/// draws the inter-panel divider in the closed gap instead
/// (`expansion_panel.dart:486-490`), and paints no divider while a
/// `MaterialGap` is open around an expanded panel.
#[test]
fn expansion_panel_tiles_have_no_borders_and_gap_paints_divider() {
    use bevy_ui_material::components::containment::{Md3ExpansionPanelGap, Md3ExpansionTileConfig};

    let mut app = test_app_containment(Duration::from_millis(16));
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .panel(Md3ExpansionPanel::new("One").row("A"))
            .panel(Md3ExpansionPanel::new("Two").row("B"))
            .spawn(parent, theme)
    });
    app.update();

    // Every panel tile opts out of the standalone tile borders.
    let wrappers: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3ExpansionPanelWrapper>(*entity)
                .is_some()
        })
        .collect();
    assert_eq!(wrappers.len(), 2);
    for wrapper in &wrappers {
        let tile = children_of(&app, *wrapper)[0];
        let config = app
            .world()
            .get::<Md3ExpansionTileConfig>(tile)
            .expect("panel tile config");
        assert!(!config.show_borders, "panel tiles draw no tile borders");
        assert_eq!(
            app.world().get::<Node>(tile).expect("tile node").border,
            UiRect::ZERO
        );
    }

    // The closed gap between the panels paints the 1 dp divider.
    let gap = children_of(&app, list)
        .into_iter()
        .find(|entity| app.world().get::<Md3ExpansionPanelGap>(*entity).is_some())
        .expect("panel gap");
    assert_eq!(
        app.world().get::<Node>(gap).expect("gap node").height,
        Val::Px(1.0)
    );
    let divider = children_of(&app, gap)[0];
    assert_eq!(
        app.world()
            .get::<Node>(divider)
            .expect("divider node")
            .height,
        Val::Px(1.0)
    );
}

/// The expansion header is a plain `InkWell` surface: hovering it
/// must advance the stacked hover channel and publish a non-zero
/// state-layer alpha to its ripple material (Flutter
/// `ThemeData.hoverColor` at 4 %, `theme_data.dart:468`), and a
/// held press must advance the pressed channel on the 200 ms
/// highlight clock (`ink_well.dart:994-1002`).
#[test]
fn expansion_header_hover_and_press_advance_stacked_channels() {
    use bevy_ui_material::Md3StackedHighlights;
    use bevy_ui_material::core::interaction::Md3InteractionState;

    let mut app = test_app_containment(Duration::from_millis(10));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .child("First row")
            .content_height(80.0)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts");
    let header = parts.header;

    // Hover: settle the hover channel.
    app.world_mut()
        .get_mut::<Md3InteractionState>(header)
        .expect("header interaction state")
        .hovered = true;
    for _ in 0..10 {
        app.update();
    }
    let stacked = app
        .world()
        .get::<Md3StackedHighlights>(header)
        .expect("header stacked highlights");
    assert!(
        (stacked.hover.progress() - 1.0).abs() < 0.01,
        "hover channel should settle at 1.0, got {}",
        stacked.hover.progress()
    );
    let ripple = app
        .world()
        .get::<Md3RippleState>(header)
        .expect("header ripple state");
    assert!(
        ripple.state_alpha > 0.03,
        "hover state alpha should be published to the ripple state, got {}",
        ripple.state_alpha
    );

    // Held press: after 100 ms (10 x 10 ms) the pressed channel is
    // halfway through its 200 ms fade.
    app.world_mut()
        .get_mut::<Md3InteractionState>(header)
        .expect("header interaction state")
        .pressed = true;
    for _ in 0..10 {
        app.update();
    }
    let stacked = app
        .world()
        .get::<Md3StackedHighlights>(header)
        .expect("header stacked highlights");
    assert!(
        (stacked.pressed.progress() - 0.5).abs() < 0.06,
        "pressed channel at 100 ms should be ~0.5, got {}",
        stacked.pressed.progress()
    );
}

/// Mid-flight the clipped body shows the centre slice of the full
/// content (Flutter `ClipRect` + `Align(heightFactor:)` under
/// `Alignment.center`, `expansible.dart:474-475`), not its top: the
/// content node is offset by half the hidden height, reaching zero
/// offset when fully expanded.
#[test]
fn expansion_body_mid_flight_is_centre_aligned() {
    let mut app = test_app_containment(Duration::from_millis(50));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .child("First row")
            .content_height(80.0)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts");
    click_pointer(&mut app, parts.header);
    let state = *app
        .world()
        .get::<Md3ExpansionTileState>(tile)
        .expect("expansion state");
    let factor = state.height_factor();
    assert!(
        factor > 0.0 && factor < 1.0,
        "mid-flight factor was {factor}"
    );
    let offset = app
        .world()
        .get::<UiTransform>(parts.content)
        .expect("content transform")
        .translation
        .y;
    let expected = -(1.0 - factor) * 80.0 * 0.5;
    assert!(
        matches!(offset, Val::Px(value) if (value - expected).abs() < 0.01),
        "centre-aligned offset should be {expected}, got {offset:?}"
    );
    for _ in 0..6 {
        app.update();
    }
    let offset = app
        .world()
        .get::<UiTransform>(parts.content)
        .expect("content transform")
        .translation
        .y;
    assert_eq!(offset, Val::ZERO, "settled expansion has no offset");
}

/// Panel bodies crossfade (`AnimatedCrossFade` second child:
/// `Interval(0.4, 1.0, fastOutSlowIn)` opacity on the controller,
/// `expansion_panel.dart:460-470`): shortly after opening, the
/// body is still (mostly) transparent even though its height has
/// started growing; settled, it is fully opaque.
#[test]
fn expansion_panel_body_fades_in_on_the_crossfade_clock() {
    let mut app = test_app_containment(Duration::from_millis(50));
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .panel(Md3ExpansionPanel::new("Shipping").row("Main Street 1"))
            .panel(Md3ExpansionPanel::new("Payment").row("Card"))
            .spawn(parent, theme)
    });
    let wrappers: Vec<Entity> = children_of(&app, list)
        .into_iter()
        .filter(|entity| {
            app.world()
                .get::<Md3ExpansionPanelWrapper>(*entity)
                .is_some()
        })
        .collect();
    let tile = children_of(&app, wrappers[0])[0];
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("first panel parts");
    let icon = parts.icon.expect("first panel icon");
    click_pointer(&mut app, icon);
    let opacity = app
        .world()
        .get::<bevy_ui_foundation::display::UiOpacity>(parts.content)
        .map_or(1.0, |opacity| opacity.0);
    assert!(
        opacity < 0.5,
        "panel body should still be fading in shortly after opening, got opacity {opacity}"
    );
    for _ in 0..8 {
        app.update();
    }
    let opacity = app
        .world()
        .get::<bevy_ui_foundation::display::UiOpacity>(parts.content)
        .expect("panel content opacity after fade-in")
        .0;
    assert!(
        (opacity - 1.0).abs() < 0.01,
        "settled panel body should be opaque, got {opacity}"
    );
}

/// Same hover path through the real picking interaction sync
/// (`UiPlugin` harness): setting `PickingInteraction::Hovered` on
/// the header must mirror into `Md3InteractionState.hovered` and
/// publish the hover state alpha.
#[test]
fn expansion_header_picking_hover_publishes_state_alpha() {
    use bevy::picking::hover::PickingInteraction;
    use bevy_ui_material::core::interaction::Md3InteractionState;

    let mut app = test_app_with_ui();
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .child("First row")
            .content_height(80.0)
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts");
    let header = parts.header;
    // The label column inside the header must not block the
    // header's picking: a blocking layout node over the tap target
    // keeps the header out of the hover map, so hover/press state
    // never mirrors into `Md3InteractionState`.
    let label_pickable = app
        .world()
        .get::<bevy::picking::Pickable>(parts.header_label)
        .expect("header label pickable");
    assert_eq!(
        *label_pickable,
        bevy::picking::Pickable::IGNORE,
        "header label container must not block header picking"
    );
    app.world_mut()
        .entity_mut(header)
        .insert(PickingInteraction::Hovered);
    for _ in 0..10 {
        tick(&mut app, Duration::from_millis(10));
    }
    let state = app
        .world()
        .get::<Md3InteractionState>(header)
        .expect("header interaction state");
    assert!(
        state.hovered,
        "picking hover must mirror into Md3InteractionState"
    );
    let ripple = app
        .world()
        .get::<Md3RippleState>(header)
        .expect("header ripple state");
    assert!(
        ripple.state_alpha > 0.03,
        "hover state alpha should be published, got {}",
        ripple.state_alpha
    );
}

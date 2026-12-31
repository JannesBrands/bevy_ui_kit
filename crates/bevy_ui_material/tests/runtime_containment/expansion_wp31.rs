//! Wave-31 parity tests (SURF-01/SURF-02): expansion-tile host entity
//! slots, panel highlight colour and expanded-header padding, and
//! dialog semantic label / barrier hint plus simple-dialog surface
//! overrides.

use super::common::{
    background_token, children_of, current_theme, spawn_ui_frame, test_app_containment,
    test_app_with_step,
};
use super::{click_pointer, settle_frames};

use std::time::Duration;

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, UiRect, Val};

use bevy_ui_foundation::AnimatedPaddingState;

use bevy_ui_material::components::containment::{
    Md3Dialog, Md3DialogAction, Md3DialogSemantics, Md3ExpansionPanel,
    Md3ExpansionPanelHeaderPadding, Md3ExpansionPanelList, Md3ExpansionPanelWrapper,
    Md3ExpansionTile, Md3ExpansionTileParts, Md3ExpansionTileState, Md3SimpleDialog,
    Md3SimpleDialogOption,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
use bevy_ui_material::core::layout::Md3EdgeInsets;
use bevy_ui_material::effects::{Md3StackedHighlights, Md3StateLayerFade};
use bevy_ui_material::foundations::shape::{ShapeSpec, ThemeShape};
use bevy_ui_material::{ElevationLevel, SemanticToken, ThemeElevation};

/// Spawns an orphan host slot entity (the pre-spawned subtree a host
/// would hand to `leading_entity` / `trailing_entity`).
fn orphan_slot(app: &mut App) -> Entity {
    app.world_mut()
        .spawn(Node {
            width: Val::Px(12.0),
            height: Val::Px(12.0),
            ..Node::default()
        })
        .id()
}

/// Returns the parent recorded by `entity`'s `ChildOf`.
fn parent_of(app: &App, entity: Entity) -> Entity {
    app.world()
        .get::<ChildOf>(entity)
        .expect("slot entity has a parent")
        .parent()
}

#[test]
fn expansion_tile_entity_slots_reparent_first_and_last_and_survive_toggles() {
    // SURF-01: Flutter's `ExpansionTile.leading`/`trailing` are arbitrary
    // widgets (`expansion_tile.dart:169,222`); the entity slots reparent
    // host subtrees into the header row and win over the string slots
    // and the chevron, so icon painting (keyed on `parts.icon`) cannot
    // overwrite them.
    let mut app = test_app_containment(Duration::from_millis(50));
    let old_parent = app.world_mut().spawn(Node::default()).id();
    let leading = orphan_slot(&mut app);
    let trailing = orphan_slot(&mut app);
    {
        let mut commands = app.world_mut().commands();
        commands.entity(old_parent).insert_children(0, &[leading]);
    }
    app.world_mut().flush();
    assert_eq!(
        children_of(&app, old_parent),
        vec![leading],
        "precondition: leading starts under the old parent"
    );

    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .leading("string leading must lose")
            .trailing_glyph("glyph must lose")
            .leading_entity(leading)
            .trailing_entity(trailing)
            .child("First row")
            .spawn(parent, theme)
    });

    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts");
    assert_eq!(parts.leading_entity, Some(leading));
    assert_eq!(parts.trailing_entity, Some(trailing));
    assert_eq!(
        parts.icon, None,
        "entity slots suppress the chevron, so no icon painting touches them"
    );
    assert_eq!(parent_of(&app, leading), parts.header);
    assert_eq!(parent_of(&app, trailing), parts.header);
    assert!(
        !children_of(&app, old_parent).contains(&leading),
        "reparenting detaches the previous parent"
    );
    let header_children = children_of(&app, parts.header);
    assert_eq!(
        header_children.first(),
        Some(&leading),
        "leading slot first"
    );
    assert_eq!(
        header_children.last(),
        Some(&trailing),
        "trailing slot last"
    );
    assert!(
        header_children.contains(&parts.header_label),
        "the label column stays between the slots"
    );

    // Expand then collapse: header-builder rebuilds and the frame
    // system only touch the label column / chevron, never the slots.
    click_pointer(&mut app, parts.header);
    settle_frames(&mut app, 6);
    assert!(
        app.world()
            .get::<Md3ExpansionTileState>(tile)
            .expect("state")
            .is_expanded()
    );
    click_pointer(&mut app, parts.header);
    settle_frames(&mut app, 6);
    assert!(
        app.world().get::<Node>(leading).is_some(),
        "leading slot survives a full expand/collapse cycle"
    );
    assert_eq!(parent_of(&app, leading), parts.header);
    assert_eq!(parent_of(&app, trailing), parts.header);
    // Ripple splash discs may append after the trailing slot on click,
    // so assert the slot subsequence order instead of absolute ends.
    let header_children = children_of(&app, parts.header);
    let position = |entity: Entity| {
        header_children
            .iter()
            .position(|child| *child == entity)
            .expect("slot child present")
    };
    assert!(position(leading) < position(parts.header_label));
    assert!(position(parts.header_label) < position(trailing));
}

#[test]
fn expansion_tile_leading_entity_replaces_leading_chevron() {
    // With `icon_leading` (Flutter `controlAffinity: leading`) the
    // leading widget replaces the rotating arrow
    // (`expansion_tile.dart:657`): no chevron/trailing icon is spawned.
    let mut app = test_app_containment(Duration::from_millis(50));
    let leading = orphan_slot(&mut app);
    let trailing = orphan_slot(&mut app);
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .icon_leading(true)
            .leading_entity(leading)
            .trailing_entity(trailing)
            .child("Row")
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts");
    assert_eq!(parts.icon, None, "no chevron in either position");
    let header_children = children_of(&app, parts.header);
    assert_eq!(header_children.first(), Some(&leading));
    assert_eq!(header_children.last(), Some(&trailing));
    assert_eq!(
        header_children.len(),
        3,
        "leading entity, label column, trailing entity"
    );
}

#[test]
fn expansion_tile_string_slots_unchanged_when_entities_unset() {
    // Regression guard: without entity slots the historical behaviour
    // is exact — chevron icon present, string parts recorded as None.
    let mut app = test_app_containment(Duration::from_millis(50));
    let tile = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionTile::new("Details")
            .leading("L")
            .trailing_glyph("T")
            .child("Row")
            .spawn(parent, theme)
    });
    let parts = *app
        .world()
        .get::<Md3ExpansionTileParts>(tile)
        .expect("expansion parts");
    assert_eq!(parts.leading_entity, None);
    assert_eq!(parts.trailing_entity, None);
    assert!(parts.icon.is_some(), "trailing glyph chevron still spawns");
    assert_eq!(children_of(&app, parts.header).len(), 3);
}

#[test]
fn expansion_panel_highlight_color_tints_header_pressed_channels() {
    // SURF-01: `ExpansionPanel.highlightColor` (`expansion_panel.dart:86`)
    // binds onto the header's pressed tint channels at spawn.
    let highlight = Color::srgb(0.25, 0.5, 0.75);
    let mut app = test_app_containment(Duration::from_millis(16));
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .panel(
                Md3ExpansionPanel::new("Tinted")
                    .row("A")
                    .highlight_color(highlight),
            )
            .panel(Md3ExpansionPanel::new("Plain").row("B"))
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

    let tinted_tile = children_of(&app, wrappers[0])[0];
    let tinted_header = app
        .world()
        .get::<Md3ExpansionTileParts>(tinted_tile)
        .expect("tinted parts")
        .header;
    assert_eq!(
        app.world()
            .get::<Md3StateLayerFade>(tinted_header)
            .expect("header fade")
            .pressed_tint,
        Some(highlight),
        "state-layer pressed tint carries the highlight colour"
    );
    assert_eq!(
        app.world()
            .get::<Md3StackedHighlights>(tinted_header)
            .expect("header stacked highlights")
            .pressed_tint,
        Some(highlight),
        "stacked pressed highlight carries the highlight colour"
    );

    let plain_tile = children_of(&app, wrappers[1])[0];
    let plain_header = app
        .world()
        .get::<Md3ExpansionTileParts>(plain_tile)
        .expect("plain parts")
        .header;
    assert_eq!(
        app.world()
            .get::<Md3StateLayerFade>(plain_header)
            .expect("plain header fade")
            .pressed_tint,
        None,
        "unset highlight keeps the default pressed tint"
    );
}

#[test]
fn expansion_panel_list_expanded_header_padding_is_configurable() {
    // SURF-01: `ExpansionPanelList.expandedHeaderPadding`
    // (`expansion_panel.dart:193,264,428`) replaces the default
    // 16 dp top/bottom, at spawn and on every toggle retarget.
    let custom = Md3EdgeInsets::new(20.0, 4.0, 12.0, 6.0);
    let mut app = test_app_containment(Duration::from_millis(16));
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .expanded_header_padding(custom)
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

    let carrier = app
        .world()
        .get::<Md3ExpansionPanelHeaderPadding>(wrappers[0])
        .expect("wrapper padding carrier");
    assert_eq!(carrier.expanded, custom);
    let open = app
        .world()
        .get::<AnimatedPaddingState>(wrappers[0])
        .expect("open wrapper padding");
    assert_eq!(open.padding_value().top, Val::Px(20.0));
    // The margin's bottom component sits between header and body:
    // the wrapper bottom stays zero and the tile body carries it as
    // top padding (Flutter's AnimatedContainer margin wraps the
    // header only, expansion_panel.dart:425-428).
    assert_eq!(open.padding_value().bottom, Val::ZERO);
    assert_eq!(open.padding_value().left, Val::Px(6.0));
    assert_eq!(open.padding_value().right, Val::Px(4.0));
    assert_eq!(
        app.world()
            .get::<Node>(wrappers[0])
            .expect("open wrapper node")
            .padding,
        UiRect::new(Val::Px(6.0), Val::Px(4.0), Val::Px(20.0), Val::ZERO)
    );
    let open_tile = children_of(&app, wrappers[0])[0];
    let open_body = app
        .world()
        .get::<Md3ExpansionTileParts>(open_tile)
        .expect("open tile parts")
        .content;
    assert_eq!(
        app.world()
            .get::<Node>(open_body)
            .expect("open body node")
            .padding
            .top,
        Val::Px(12.0),
        "the configured bottom margin becomes the body top padding"
    );

    // Expanding the shut panel retargets to the configured padding,
    // not the Flutter default.
    let shut_tile = children_of(&app, wrappers[1])[0];
    let shut_icon = app
        .world()
        .get::<Md3ExpansionTileParts>(shut_tile)
        .expect("shut parts")
        .icon
        .expect("shut icon");
    click_pointer(&mut app, shut_icon);
    let retargeted = app
        .world()
        .get::<AnimatedPaddingState>(wrappers[1])
        .expect("shut wrapper padding");
    assert_eq!(retargeted.top_timed.expect("timed top").to, 20.0);
    assert_eq!(retargeted.bottom_timed.expect("timed bottom").to, 0.0);
    assert_eq!(retargeted.left_timed.expect("timed left").to, 6.0);
    assert_eq!(retargeted.right_timed.expect("timed right").to, 4.0);
}

#[test]
fn expansion_panel_list_expanded_header_padding_dp_splits_vertical_total() {
    // The dp convenience splits the total evenly top/bottom (Flutter's
    // default is 16 dp per side, expansion_panel.dart:20-22).
    let mut app = test_app_containment(Duration::from_millis(16));
    let list = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ExpansionPanelList::new()
            .expanded_header_padding_dp(32.0)
            .panel(Md3ExpansionPanel::new("Open").row("A").expanded(true))
            .spawn(parent, theme)
    });
    let wrapper = children_of(&app, list)[0];
    let padding = app
        .world()
        .get::<AnimatedPaddingState>(wrapper)
        .expect("wrapper padding");
    assert_eq!(padding.padding_value().top, Val::Px(16.0));
    assert_eq!(padding.padding_value().bottom, Val::ZERO);
    assert_eq!(padding.padding_value().left, Val::Px(0.0));
}

#[test]
fn dialog_semantic_label_overrides_content_label_and_carries_barrier_hint() {
    // SURF-02: `AlertDialog.semanticLabel` (`dialog.dart:447,738`)
    // overrides the content-derived surface label; the barrier on-tap
    // hint rides the surface semantics (meta description mirror).
    let mut app = test_app_with_step(Duration::from_millis(16));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Title derived label")
            .actions([Md3DialogAction::new("OK")])
            .semantic_label("Explicit label")
            .barrier_on_tap_hint("Tap outside to dismiss")
            .spawn(parent, theme)
    });
    let meta = app.world().get::<Md3A11yMeta>(dialog).expect("dialog meta");
    assert_eq!(meta.label.as_deref(), Some("Explicit label"));
    assert_eq!(meta.description.as_deref(), Some("Tap outside to dismiss"));
    assert_eq!(
        meta.role,
        Md3A11yRole::AlertDialog,
        "actions keep the alert-dialog role under an explicit label"
    );
    let semantics = app
        .world()
        .get::<Md3DialogSemantics>(dialog)
        .expect("dialog semantics carrier");
    assert_eq!(semantics.semantic_label.as_deref(), Some("Explicit label"));
    assert_eq!(
        semantics.barrier_on_tap_hint.as_deref(),
        Some("Tap outside to dismiss")
    );

    // Unset: the historical content-derived label stands, no hint.
    let plain = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Derived only").spawn(parent, theme)
    });
    let meta = app.world().get::<Md3A11yMeta>(plain).expect("plain meta");
    assert_eq!(meta.label.as_deref(), Some("Derived only"));
    assert_eq!(meta.description, None);
    assert_eq!(meta.role, Md3A11yRole::Dialog);
    assert!(
        app.world().get::<Md3DialogSemantics>(plain).is_none(),
        "unset semantics keep the historical component set"
    );
}

#[test]
fn simple_dialog_wrapper_overrides_forward_to_dialog_surface() {
    // SURF-02: `Md3SimpleDialog` exposes background/elevation/shape/
    // semantic-label (and barrier hint) directly, forwarded to the
    // underlying `Md3Dialog` spawn (`dialog.dart:1177,1258,1272-1274`).
    let mut app = test_app_with_step(Duration::from_millis(16));
    let surface = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SimpleDialog::new()
            .title("Pick one")
            .options([Md3SimpleDialogOption::new("a", "Alpha")])
            .background_color(SemanticToken::Primary)
            .elevation(ElevationLevel::Level5)
            .shape(ShapeSpec::symmetrical(4.0))
            .semantic_label("Chooser label")
            .barrier_on_tap_hint("Dismiss hint")
            .spawn(parent, theme)
    });

    assert_eq!(
        background_token(&app, surface),
        Some(SemanticToken::Primary)
    );
    let expected_fill = current_theme(&app)
        .color_scheme()
        .color(SemanticToken::Primary);
    // The entry fade drives the fill alpha from 0, so compare RGB.
    let actual_fill = app
        .world()
        .get::<BackgroundColor>(surface)
        .expect("surface fill")
        .0
        .to_srgba();
    let expected_fill = expected_fill.to_srgba();
    assert_eq!(actual_fill.red, expected_fill.red);
    assert_eq!(actual_fill.green, expected_fill.green);
    assert_eq!(actual_fill.blue, expected_fill.blue);
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(surface)
            .expect("surface elevation")
            .dp(),
        ElevationLevel::Level5.dp()
    );
    assert_eq!(
        app.world()
            .get::<ThemeShape>(surface)
            .expect("surface shape")
            .0
            .radii(),
        [4.0, 4.0, 4.0, 4.0]
    );
    let meta = app
        .world()
        .get::<Md3A11yMeta>(surface)
        .expect("simple dialog meta");
    assert_eq!(meta.label.as_deref(), Some("Chooser label"));
    assert_eq!(meta.description.as_deref(), Some("Dismiss hint"));
}

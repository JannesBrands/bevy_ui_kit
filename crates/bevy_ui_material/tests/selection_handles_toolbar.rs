//! WP-11/M02 integration tests: opt-in foundation selection handles
//! and the portal-anchored selection toolbar on [`Md3TextField`].
//!
//! Flutter shows selection handles at the selection endpoints and a
//! toolbar anchored to the selection (`widgets/text_selection.dart:
//! 553-590,1239-1362`); WP-3/T24's policy matrix
//! (`editable_text.dart:960-981`) forbids copy/cut on obscured fields.
//! Both surfaces stay opt-in (default off), so existing fields keep
//! their current behaviour.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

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
use common::{pointer_at, spawn_ui, test_app};

use bevy::app::App;
use bevy::asset::AssetId;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::{Rect, Vec2};
use bevy::picking::events::PointerDrag;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Visibility;
use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};
use bevy::ui::{ComputedNode, Node, UiGlobalTransform, Val};

use bevy_ui_foundation::{OverlayPortal, SelectionHandle, SelectionHandleSide};

use bevy_ui_material::components::text_inputs::{
    MD3_SELECTION_TOOLBAR_ANCHOR_GAP_DP, Md3AnchoredSelectionToolbar, Md3TextField,
    Md3TextFieldState, Md3TextFieldValueText, Md3TextSelectionAction,
    Md3TextSelectionToolbarButton,
};

/// Returns every descendant of `root` (excluding `root` itself).
fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let world = app.world();
    let mut collected = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        let Some(children) = world.entity(entity).get::<Children>() else {
            continue;
        };
        for child in children.iter().copied() {
            collected.push(child);
            stack.push(child);
        }
    }
    collected
}

/// Returns every descendant of `root` carrying `T`.
fn descendants_with<T: Component>(app: &App, root: Entity) -> Vec<Entity> {
    descendants(app, root)
        .into_iter()
        .filter(|entity| app.world().entity(*entity).contains::<T>())
        .collect()
}

/// Returns the anchored-toolbar portal entity of `field`.
fn anchored_portal(app: &App, field: Entity) -> Entity {
    descendants_with::<Md3AnchoredSelectionToolbar>(app, field)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3AnchoredSelectionToolbar>()
                .is_some_and(|link| link.owner == field)
        })
        .expect("anchored toolbar portal spawned")
}

/// Returns the toolbar button actions under `portal`.
fn toolbar_actions(app: &App, portal: Entity) -> Vec<Md3TextSelectionAction> {
    descendants_with::<Md3TextSelectionToolbarButton>(app, portal)
        .iter()
        .filter_map(|entity| {
            app.world()
                .entity(*entity)
                .get::<Md3TextSelectionToolbarButton>()
                .map(|button| button.action)
        })
        .collect()
}

// WP-11/M02 (Flutter `widgets/text_selection.dart:553-590`): handles
// spawn only when the builder opt-in is set, and both endpoints
// carry the field as owner.
#[test]
fn selection_handles_are_opt_in_and_carry_the_field_as_owner() {
    let mut app = test_app();
    let plain = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello")
            .spawn(parent, theme)
    });
    app.update();
    assert!(
        descendants_with::<SelectionHandle>(&app, plain).is_empty(),
        "no handles without the opt-in"
    );

    let opted = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello")
            .selection_handles(true)
            .spawn(parent, theme)
    });
    app.update();
    let handles = descendants_with::<SelectionHandle>(&app, opted);
    assert_eq!(
        handles.len(),
        2,
        "start and end handles spawn with the opt-in"
    );
    let sides: Vec<SelectionHandleSide> = handles
        .iter()
        .map(|entity| {
            app.world()
                .entity(*entity)
                .get::<SelectionHandle>()
                .expect("handle")
                .side
        })
        .collect();
    assert!(
        sides.contains(&SelectionHandleSide::Start),
        "start handle spawned"
    );
    assert!(
        sides.contains(&SelectionHandleSide::End),
        "end handle spawned"
    );
    for entity in &handles {
        let handle = app
            .world()
            .entity(*entity)
            .get::<SelectionHandle>()
            .expect("handle");
        assert_eq!(handle.owner, opted, "handles point at the field root");
    }
}

// WP-11/M02: the anchored toolbar spawns above the value text,
// opens while the field carries a selection, and closes when the
// selection collapses (Flutter `text_selection.dart:1239-1362`).
#[test]
fn anchored_toolbar_opens_with_the_selection() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello world")
            .selection_toolbar(true)
            .spawn(parent, theme)
    });
    app.update();
    let portal = anchored_portal(&app, field);
    let placement = app
        .world()
        .entity(portal)
        .get::<OverlayPortal>()
        .expect("portal component")
        .anchor_placement
        .expect("anchored placement");
    assert_eq!(placement.offset.y, -MD3_SELECTION_TOOLBAR_ANCHOR_GAP_DP);
    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open,
        "the toolbar starts closed without a selection"
    );
    let actions = toolbar_actions(&app, portal);
    assert!(
        actions.contains(&Md3TextSelectionAction::Copy),
        "an editable field's toolbar offers Copy, got {actions:?}"
    );

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Pressed);
    app.update();
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_selection_grapheme(0, 5);
    app.update();
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open,
        "the toolbar opens with an active selection while focused"
    );

    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .selection = None;
    app.update();
    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open,
        "the toolbar closes when the selection collapses"
    );
}

// WP-11/M02 + WP-3/T24 (Flutter `editable_text.dart:960-981`): an
// obscured (but writable) field still selects, so its toolbar opens;
// the spawn-time policy filter removes Copy/Cut, leaving Paste and
// Select-all.
#[test]
fn masked_field_toolbar_has_no_copy_or_cut() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .value("secret")
            .obscure_text(true)
            .selection_toolbar(true)
            .spawn(parent, theme)
    });
    app.update();
    let portal = anchored_portal(&app, field);
    let actions = toolbar_actions(&app, portal);
    assert!(
        !actions.contains(&Md3TextSelectionAction::Copy),
        "masked toolbar must not offer Copy, got {actions:?}"
    );
    assert!(
        !actions.contains(&Md3TextSelectionAction::Cut),
        "masked toolbar must not offer Cut, got {actions:?}"
    );

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Pressed);
    app.update();
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_selection_grapheme(0, 3);
    app.update();
    assert!(
        app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open,
        "a focused writable obscured field selects, so its (reduced) toolbar opens"
    );
}

// WP-11/M02 + WP-3/T24 (Flutter `editable_text.dart:960,2164`): a
// read-only obscured field refuses selection entirely — the toolbar
// spawns with no actions and never opens.
#[test]
fn readonly_masked_field_toolbar_is_empty_and_stays_closed() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Code")
            .value("secret")
            .obscure_text(true)
            .read_only(true)
            .selection_toolbar(true)
            .spawn(parent, theme)
    });
    app.update();
    let portal = anchored_portal(&app, field);
    assert!(
        toolbar_actions(&app, portal).is_empty(),
        "read-only + obscured leaves the default ToolbarOptions empty"
    );

    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_selection_grapheme(0, 3);
    app.update();
    assert!(
        !app.world()
            .entity(portal)
            .get::<OverlayPortal>()
            .expect("portal")
            .open,
        "read-only + obscured refuses selection, so the toolbar stays closed"
    );
}

/// Inserts the synthetic 11-glyph line layout (centres at
/// 5/15/.../105 in a 110x20 box) on the field's value entity, the
/// WP-6 pointer fixture shape.
fn insert_line_layout(app: &mut App, field: Entity) {
    let value = descendants_with::<Md3TextFieldValueText>(app, field)
        .into_iter()
        .next()
        .expect("value entity");
    let layout = TextLayoutInfo {
        scale_factor: 1.0,
        glyphs: [
            5.0_f32, 15.0, 25.0, 35.0, 45.0, 55.0, 65.0, 75.0, 85.0, 95.0, 105.0,
        ]
        .into_iter()
        .map(|x| PositionedGlyph {
            position: Vec2::new(x, 10.0),
            atlas_info: GlyphAtlasInfo {
                texture: AssetId::default(),
                rect: Rect::new(0.0, 0.0, 10.0, 20.0),
                offset: Vec2::ZERO,
                is_alpha_mask: false,
            },
            section_index: 0,
            line_index: 0,
        })
        .collect(),
        size: Vec2::new(110.0, 20.0),
        ..TextLayoutInfo::default()
    };
    let computed = ComputedNode {
        size: Vec2::new(110.0, 20.0),
        content_size: Vec2::new(110.0, 20.0),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    };
    app.world_mut().entity_mut(value).insert((
        layout,
        computed,
        UiGlobalTransform::from_translation(Vec2::new(55.0, 10.0)),
    ));
}

/// Returns the handle entity for `side` under `field`.
fn handle_for_side(app: &App, field: Entity, side: SelectionHandleSide) -> Entity {
    descendants_with::<SelectionHandle>(app, field)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<SelectionHandle>()
                .is_some_and(|handle| handle.side == side)
        })
        .expect("handle spawned")
}

/// Triggers a headless `PointerDrag` on `entity` at window `position`.
fn drag(app: &mut App, entity: Entity, position: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: pointer_at(position),
        button: PointerButton::Primary,
        distance: Vec2::ZERO,
        delta: Vec2::ZERO,
    });
}

// WP-11/M02 (Flutter `widgets/text_selection.dart:2958-2970`):
// dragging a handle moves only its endpoint of the field selection
// (headless path, WP-6 glyph hit mapping).
#[test]
fn handle_drag_moves_only_its_endpoint() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello world")
            .selection_handles(true)
            .spawn(parent, theme)
    });
    app.update();
    insert_line_layout(&mut app, field);
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_selection_grapheme(2, 6);

    let end_handle = handle_for_side(&app, field, SelectionHandleSide::End);
    drag(&mut app, end_handle, Vec2::new(85.0, 10.0));
    assert_eq!(
        app.world()
            .entity(field)
            .get::<Md3TextFieldState>()
            .expect("state")
            .selection_grapheme_range(),
        Some((2, 8)),
        "the end handle extends the selection to the pointer grapheme"
    );

    let start_handle = handle_for_side(&app, field, SelectionHandleSide::Start);
    drag(&mut app, start_handle, Vec2::new(35.0, 10.0));
    assert_eq!(
        app.world()
            .entity(field)
            .get::<Md3TextFieldState>()
            .expect("state")
            .selection_grapheme_range(),
        Some((3, 8)),
        "the start handle re-anchors the selection at the pointer grapheme"
    );
}

// WP-11/M02 paint (Flutter `widgets/text_selection.dart:553-590`):
// while the field is focused with a selection, the caret paint pass
// shows the handles centred on their endpoints' glyph boundaries.
#[test]
fn handles_show_at_the_endpoints_while_focused_with_a_selection() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello world")
            .selection_handles(true)
            .spawn(parent, theme)
    });
    app.update();
    insert_line_layout(&mut app, field);
    // WP-28-1: focus first, then select — the Flutter desktop
    // `selectAllOnFocus` default would otherwise replace the
    // preset selection on the focus edge.
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(field, FocusCause::Pressed);
    app.update();
    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .set_selection_grapheme(2, 6);
    app.update();
    app.update();

    let left_of = |side: SelectionHandleSide| {
        let handle = handle_for_side(&app, field, side);
        assert_eq!(
            app.world().entity(handle).get::<Visibility>(),
            Some(&Visibility::Inherited),
            "handles show while focused with a selection"
        );
        match app.world().entity(handle).get::<Node>().expect("node").left {
            Val::Px(px) => px,
            other => panic!("expected px left, got {other:?}"),
        }
    };
    // Grapheme boundaries 2 and 6 sit at x=20 and x=60 in the fixture;
    // the 14px knobs centre on them.
    assert!((left_of(SelectionHandleSide::Start) - 13.0).abs() < 1.0);
    assert!((left_of(SelectionHandleSide::End) - 53.0).abs() < 1.0);

    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    app.update();
    for side in [SelectionHandleSide::Start, SelectionHandleSide::End] {
        let handle = handle_for_side(&app, field, side);
        assert_eq!(
            app.world().entity(handle).get::<Visibility>(),
            Some(&Visibility::Hidden),
            "handles hide again without focus"
        );
    }
}

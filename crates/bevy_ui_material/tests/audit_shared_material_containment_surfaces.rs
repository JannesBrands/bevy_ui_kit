//! Shared regression tests for the Material containment surfaces audit
//! (H1–H4 in `fix_reports/material_containment.md` +
//! `closed_dialog_installs_no_modal_barrier` from
//! `fix_reports/material_foundations.md`).
//!
//! The widget_samples audit suite pins the spawn-time halves; these tests
//! pin the lifecycle halves the handoff implied but did not cover:
//! reopening a dialog spawned closed must (re)install the modal
//! registration, dismissing must drop it again, the sheet-handle focus
//! ring must actually light on the pill when the (unchanged) 48 dp
//! wrapper Tab stop is focused, and the expressive/segmented separated
//! surface must hold without repainting baseline segmented tiles off
//! `Surface` (the Flutter-parity expectation pinned by
//! `flutter_parity_containment::lists`).
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(
    clippy::doc_markdown,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    clippy::too_many_lines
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
use common::{children_of, scrim_for, spawn_ui_frame, test_app_with_ui};

use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::{BackgroundColor, Entity, Node, Text, Val};
use bevy::ui::FlexDirection;
use bevy::ui_widgets::{Activate, ModalDialog, ModalDialogBarrier};

use bevy_ui_material::components::containment::{
    Md3BottomSheet, Md3Dialog, Md3DialogAction, Md3ListItem, Md3ListItemKind, Md3ListItemLines,
    Md3ListItemStyle, Md3SheetDetent, Md3SheetDragHandle, Md3SheetState, Md3SideSheet, dismiss,
    open_dialog,
};
use bevy_ui_material::core::a11y::Md3FocusRing;
use bevy_ui_material::core::events::DismissReason;
use bevy_ui_material::foundations::color::SemanticToken;
use bevy_ui_material::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy_ui_material::foundations::typography::ThemeTypography;
use bevy_ui_material::foundations::typography::TypeScaleToken;

fn barrier_count(app: &mut bevy::app::App) -> usize {
    let world = app.world_mut();
    let mut barriers = world.query::<&ModalDialogBarrier>();
    barriers.iter(world).count()
}

fn subtree_texts(app: &bevy::app::App, root: Entity) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(text) = app.world().get::<Text>(entity) {
            out.push(text.0.clone());
        }
        if let Some(children) = app.world().get::<Children>(entity) {
            stack.extend(children.iter());
        }
    }
    out
}

/// H1 lifecycle: a dialog spawned closed registers no modal trap and no
/// barrier; `open_dialog` installs both, `dismiss` drops both again.
#[test]
fn closed_dialog_registers_modal_only_while_open() {
    let mut app = test_app_with_ui();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .open(false)
            .title("Lifecycle dialog")
            .actions([Md3DialogAction::new("Cancel")])
            .spawn(parent, theme)
    });
    assert!(
        app.world().get::<ModalDialog>(dialog).is_none(),
        "closed dialog must not carry ModalDialog"
    );
    assert!(
        app.world().get::<TabGroup>(dialog).is_none_or(|g| !g.modal),
        "closed dialog must not carry a modal TabGroup"
    );
    assert_eq!(
        barrier_count(&mut app),
        0,
        "closed dialog must not install a ModalDialogBarrier"
    );

    {
        let mut commands = app.world_mut().commands();
        open_dialog(&mut commands, dialog);
    }
    app.update();
    app.update();
    assert!(
        app.world().get::<ModalDialog>(dialog).is_some(),
        "reopened dialog carries ModalDialog again"
    );
    assert!(
        app.world()
            .get::<TabGroup>(dialog)
            .is_some_and(|group| group.modal),
        "reopened dialog carries a modal TabGroup again"
    );
    let scrim = scrim_for(&mut app, dialog);
    assert!(
        app.world().get::<ModalDialogBarrier>(scrim).is_some(),
        "reopened dialog reinstalls the barrier on its scrim"
    );

    {
        let mut commands = app.world_mut().commands();
        dismiss(&mut commands, dialog, DismissReason::Programmatic);
    }
    app.update();
    app.update();
    assert!(
        app.world().get::<ModalDialog>(dialog).is_none(),
        "dismissed dialog drops ModalDialog"
    );
    assert!(
        app.world().get::<TabGroup>(dialog).is_none_or(|g| !g.modal),
        "dismissed dialog drops the modal TabGroup"
    );
    assert!(
        app.world().get::<ModalDialogBarrier>(scrim).is_none(),
        "dismissed dialog drops the barrier"
    );
}

/// H1 despawn edge: a dialog spawned closed, reopened, and then
/// despawned while still open must not leave a stale entry in Bevy's
/// floating-dialog stack (its `sync_dialog_z` would write
/// `GlobalZIndex` onto the dead entity and panic the frame).
#[test]
fn closed_then_opened_dialog_despawns_cleanly() {
    let mut app = test_app_with_ui();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .open(false)
            .title("Ephemeral dialog")
            .spawn(parent, theme)
    });
    {
        let mut commands = app.world_mut().commands();
        open_dialog(&mut commands, dialog);
    }
    app.update();
    app.update();
    assert!(
        app.world().get::<ModalDialog>(dialog).is_some(),
        "reopened dialog is modal before despawn"
    );
    app.world_mut().despawn(dialog);
    app.update();
    app.update();
}

/// H2 lifecycle: the ring sits on the pill, the 48 dp wrapper keeps the
/// Tab stop, and focusing the wrapper lights the pill ring.
#[test]
fn sheet_handle_ring_lights_on_pill_when_wrapper_focused() {
    let mut app = test_app_with_ui();
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .title("Handle ring")
            .detent(Md3SheetDetent::Collapsed)
            .drag_handle(true)
            .modal()
            .spawn(parent, theme)
    });
    let pill = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Md3SheetDragHandle)>();
        let world = &*world;
        query.iter(world).next().expect("handle pill").0
    };
    let wrapper = app.world().get::<ChildOf>(pill).expect("pill parent").0;
    assert!(
        app.world().get::<Md3FocusRing>(wrapper).is_none(),
        "focus ring must not sit on the full-width wrapper"
    );
    assert!(
        app.world().get::<Md3FocusRing>(pill).is_some(),
        "focus ring belongs on the compact pill"
    );
    assert_eq!(
        app.world()
            .get::<Node>(wrapper)
            .expect("wrapper node")
            .height,
        Val::Px(48.0),
        "the 48 dp hit area stays on the wrapper"
    );
    assert!(
        app.world()
            .get::<bevy::input_focus::tab_navigation::TabIndex>(wrapper)
            .is_some(),
        "the wrapper keeps its Tab stop"
    );

    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(wrapper, FocusCause::Navigated);
    // The mirror + ring sync may need a frame to settle; two advances
    // keep the expectation deterministic without depending on ordering.
    app.update();
    app.update();
    assert!(
        app.world()
            .get::<Md3FocusRing>(pill)
            .is_some_and(Md3FocusRing::is_visible),
        "focusing the wrapper lights the pill's compact ring"
    );

    // Keyboard activation of the focused wrapper still dismisses.
    app.world_mut().trigger(Activate { entity: wrapper });
    app.update();
    assert_eq!(
        app.world().get::<Md3SheetState>(sheet).map(|s| s.detent),
        Some(Md3SheetDetent::Hidden),
        "activating the handle wrapper dismisses the sheet"
    );
}

/// H3 structure: the side-sheet surface is a Row whose handle strip sits at
/// the interior (non-docked) edge — after the Column content wrapper for a
/// leading sheet, before it for a trailing sheet (Flutter gallery
/// `_ContainmentDragHandle` alignment, `containment.dart:1179-1188`).
#[test]
fn side_sheet_surface_is_row_with_column_content() {
    fn handle_wrapper_of(app: &bevy::app::App, sheet: Entity) -> Entity {
        children_of(app, sheet)
            .into_iter()
            .find(|child| {
                children_of(app, *child)
                    .iter()
                    .any(|grandchild| app.world().get::<Md3SheetDragHandle>(*grandchild).is_some())
            })
            .expect("handle wrapper")
    }

    for trailing in [false, true] {
        let mut app = test_app_with_ui();
        let sheet = spawn_ui_frame(&mut app, |parent, theme| {
            let mut builder = Md3SideSheet::new()
                .title("Side sheet")
                .width(180.0)
                .drag_handle(true)
                .standard();
            if trailing {
                builder = builder.trailing();
            }
            builder.spawn(parent, theme)
        });
        let node = app.world().get::<Node>(sheet).expect("side sheet node");
        assert_eq!(node.flex_direction, FlexDirection::Row);
        let children = children_of(&app, sheet);
        // The first two children are the content column and the handle
        // wrapper (order depends on the docked edge); any later children
        // are the shape-clip occluders the side sheet's default clipping
        // spawns on the surface.
        assert!(
            children.len() >= 2,
            "row needs a handle wrapper and a content column, got {children:?}"
        );
        let (column, wrapper) = if trailing {
            (children[1], children[0])
        } else {
            (children[0], children[1])
        };
        assert_eq!(
            wrapper,
            handle_wrapper_of(&app, sheet),
            "trailing={trailing}: handle strip must sit at the interior edge"
        );
        let column_node = app
            .world()
            .get::<Node>(column)
            .expect("content column node");
        assert_eq!(column_node.flex_direction, FlexDirection::Column);
        assert!(
            subtree_texts(&app, column)
                .iter()
                .any(|t| t == "Side sheet"),
            "trailing={trailing}: the title lives inside the content column"
        );
    }
}

/// Side sheets expose the same closure-content spawn path as bottom sheets
/// (the shared sheet surface runs closure content inside the content
/// column); the pre-spawned `.content(entity)` slot stays available beside
/// it.
#[test]
fn side_sheet_spawn_with_content_mounts_closure_content() {
    let mut app = test_app_with_ui();
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3SideSheet::new()
            .title("Closure sheet")
            .width(180.0)
            .drag_handle(true)
            .spawn_with_content(parent, theme, |content, _sheet| {
                content.spawn(Text::new("Closure content"));
            })
    });
    let texts = subtree_texts(&app, sheet);
    assert!(
        texts.iter().any(|t| t == "Closure sheet"),
        "title stays mounted beside closure content, got {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "Closure content"),
        "closure content mounts inside the side sheet, got {texts:?}"
    );
}

/// H4 split: baseline segmented keeps the Flutter-parity `Surface`
/// paint, while expressive segmented paints the separated container
/// token with emphasized type and wider slot spacing.
#[test]
fn expressive_segmented_paints_separated_surface_baseline_keeps_surface() {
    let mut app = test_app_with_ui();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();

    let baseline = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::<()>::new()
            .kind(Md3ListItemKind::Segmented)
            .lines(Md3ListItemLines::TwoLine)
            .headline("Baseline segmented")
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world().get::<BackgroundColor>(baseline).map(|bg| bg.0),
        Some(scheme.color(SemanticToken::Surface)),
        "baseline segmented tiles keep the Flutter Surface paint"
    );

    let expressive = spawn_ui_frame(&mut app, |parent, theme| {
        Md3ListItem::<()>::new()
            .style(Md3ListItemStyle::Expressive)
            .kind(Md3ListItemKind::Segmented)
            .lines(Md3ListItemLines::TwoLine)
            .headline("Expressive segmented")
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world()
            .get::<ThemeBackgroundColor>(expressive)
            .map(|bg| bg.0),
        Some(SemanticToken::SurfaceContainerLow),
        "expressive segmented tiles bind the separated container token"
    );
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(expressive)
            .map(|bg| bg.0),
        Some(scheme.color(SemanticToken::SurfaceContainerLow)),
        "expressive segmented tiles paint the separated container colour"
    );

    let baseline_gap = app
        .world()
        .get::<Node>(baseline)
        .map(|node| node.column_gap)
        .expect("baseline gap");
    let expressive_gap = app
        .world()
        .get::<Node>(expressive)
        .map(|node| node.column_gap)
        .expect("expressive gap");
    match (baseline_gap, expressive_gap) {
        (Val::Px(base), Val::Px(exp)) => assert!(
            exp > base,
            "expressive style widens slot spacing ({exp} > {base})"
        ),
        other => panic!("expected pixel gaps, got {other:?}"),
    }

    let headline = {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Text)>();
        let world = &*world;
        query
            .iter(world)
            .find(|(_, text)| text.0 == "Expressive segmented")
            .map(|(entity, _)| entity)
            .expect("expressive headline text")
    };
    assert_eq!(
        app.world().get::<ThemeTypography>(headline).map(|t| t.0),
        Some(TypeScaleToken::BodyLargeEmphasized),
        "expressive headline uses the emphasized type token"
    );
}

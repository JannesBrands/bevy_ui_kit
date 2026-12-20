//! md-surfaces WP-26-1 acceptance tests (F03/F30/F32/F36).
//!
//! * F03: `Md3Card::spawn_with_content` is the generic-child path
//!   behind Flutter's `Card(child:)` (`card.dart:90`) — the surface
//!   carries no inner padding/gap by default, while the
//!   string-convenience `spawn` keeps its 16 dp / 12 dp layout.
//! * F30: builder `elevation_dp` setters bind continuous heights
//!   (2/4/10 dp) exactly, resolved through Flutter's
//!   `kElevationToShadow` interpolation — never snapped to a rung.
//! * F32: bottom-sheet direct setters + completed
//!   `Md3BottomSheetThemeData` (shadow/tint/drag-handle/elevation-dp).
//! * F36: imperative `show_dialog` / `show_modal_bottom_sheet`
//!   routes complete exactly once, with `barrier_label` on the scrim
//!   and `anchor_point` narrowing to the closest display sub-screen.

use super::common::{current_theme, root, scrim_for, spawn_ui_frame, test_app};
use super::subtree;

use std::sync::Mutex;

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::math::Vec2;
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, BorderRadius, BoxShadow, UiRect, Val};
use bevy_ui_foundation::{DisplayFeatureSubScreenNode, MediaQueryDataComponent};

use bevy_ui_material::components::containment::surfaces::Md3DialogInsetPadding;
use bevy_ui_material::components::containment::{
    Md3BottomSheet, Md3Card, Md3Dialog, Md3DialogAction, Md3DialogActionActivated, Md3DialogState,
    Md3SheetDragHandle, Md3SheetRouteOutcome, show_dialog, show_dialog_with_content,
    show_modal_bottom_sheet,
};
use bevy_ui_material::core::a11y::Md3A11yMeta;
use bevy_ui_material::core::events::{DismissReason, Md3Dismissed};
use bevy_ui_material::core::layout::Md3EdgeInsets;
use bevy_ui_material::foundations::elevation::apply_surface_tint;
use bevy_ui_material::{
    DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect, ElevationLevel,
    Md3BottomSheetThemeData, Md3DialogRouteOutcome, Md3Menu, Md3ViewportContext, SemanticToken,
    ThemeBackgroundColor, ThemeElevation, ThemeShadowColor,
};

// ---------------------------------------------------------------------------
// F03: card generic child
// ---------------------------------------------------------------------------

#[test]
fn card_spawn_with_content_has_no_inner_padding() {
    // Flutter `Card(child:)` (`card.dart:90,253-267`): the `Material`
    // surface wraps the child bare — no inner padding, no gap. The
    // crate's generic path mirrors that; the string convenience
    // `spawn` keeps its historical 16 dp / 12 dp layout.
    let mut app = test_app();
    let generic = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new().spawn_with_content(parent, theme, |content, _card| {
            content.spawn(Node::default());
        })
    });
    let node = app.world().get::<Node>(generic).expect("card node");
    assert_eq!(
        node.padding,
        UiRect::ZERO,
        "generic child gets no inner padding"
    );
    assert_eq!(node.row_gap, Val::Px(0.0), "generic child gets no gap");
    assert_eq!(
        subtree(&app, generic).len(),
        2,
        "the content closure child is mounted inside the card"
    );

    // An explicit padding/gap call still wins on the generic path.
    let padded = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new()
            .padding(Md3EdgeInsets::all(8.0))
            .gap(4.0)
            .spawn_with_content(parent, theme, |content, _card| {
                content.spawn(Node::default());
            })
    });
    let node = app.world().get::<Node>(padded).expect("card node");
    assert_eq!(node.padding, UiRect::all(Val::Px(8.0)));
    assert_eq!(node.row_gap, Val::Px(4.0));

    // The string-convenience path is unchanged.
    let convenience = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new().title("Title").spawn(parent, theme)
    });
    let node = app.world().get::<Node>(convenience).expect("card node");
    assert_eq!(node.padding, UiRect::all(Val::Px(16.0)));
    assert_eq!(node.row_gap, Val::Px(12.0));
}

// ---------------------------------------------------------------------------
// F30: continuous elevation doubles
// ---------------------------------------------------------------------------

#[test]
fn elevation_dp_setters_bind_the_exact_height() {
    // Flutter `elevation` is a free double (`card.dart:185`,
    // `dialog.dart`, `popup_menu.dart:1813-1838`): 2/10 dp paint the
    // exact `kElevationToShadow` interpolation at that height.
    let mut app = test_app();
    let theme = current_theme(&app);
    let shadow_role = theme.color_scheme().color(SemanticToken::Shadow);

    let card = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Card::<()>::new().elevation_dp(2.0).spawn(parent, theme)
    });
    let binding = app
        .world()
        .get::<ThemeElevation>(card)
        .expect("card elevation");
    assert_eq!(binding.dp(), 2.0, "2 dp binds exactly, not the 3 dp rung");
    assert!(binding.is_continuous());
    let shadow = app.world().get::<BoxShadow>(card).expect("card shadow");
    assert_eq!(
        *shadow,
        ElevationLevel::box_shadow_at_dp(2.0, shadow_role),
        "the painted shadow is Flutter's exact 2 dp anchor"
    );
    assert_ne!(
        *shadow,
        ElevationLevel::Level2.box_shadow(shadow_role),
        "2 dp must not collapse onto the Level2 (3 dp) shadow"
    );

    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .elevation_dp(10.0)
            .shadow_color(Color::BLACK)
            .spawn(parent, theme)
    });
    let binding = app
        .world()
        .get::<ThemeElevation>(dialog)
        .expect("dialog elevation");
    assert_eq!(
        binding.dp(),
        10.0,
        "10 dp binds exactly, not the 12 dp rung"
    );
    let shadow = app.world().get::<BoxShadow>(dialog).expect("dialog shadow");
    // The dialog's entry fade dims the shadow alpha through the
    // foundation opacity system (UiOpacity starts at 0), so compare
    // the painted geometry: 10 dp interpolates the 9..12 dp anchors
    // and must not collapse onto the 12 dp anchor.
    let geometry = |shadow: &BoxShadow| {
        shadow
            .0
            .iter()
            .map(|layer| {
                let px = |value: &Val| match value {
                    Val::Px(px) => *px,
                    other => panic!("expected pixel geometry, got {other:?}"),
                };
                (
                    px(&layer.y_offset),
                    px(&layer.spread_radius),
                    px(&layer.blur_radius),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        geometry(shadow),
        geometry(&ElevationLevel::box_shadow_at_dp(10.0, Color::BLACK)),
        "10 dp interpolates the 9..12 dp anchors"
    );
    assert_ne!(
        geometry(shadow),
        geometry(&ElevationLevel::box_shadow_at_dp(12.0, Color::BLACK)),
        "10 dp must not collapse onto the 12 dp anchor"
    );

    // The menu builder's `elevation_dp` no longer quantises either.
    let parent = root(&mut app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .elevation_dp(4.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let binding = app
        .world()
        .get::<ThemeElevation>(menu)
        .expect("menu elevation");
    assert_eq!(binding.dp(), 4.0, "menu 4 dp binds exactly, not Level2/3");
    let shadow = app.world().get::<BoxShadow>(menu).expect("menu shadow");
    assert_eq!(*shadow, ElevationLevel::box_shadow_at_dp(4.0, shadow_role));
}

// ---------------------------------------------------------------------------
// F32: bottom-sheet fields
// ---------------------------------------------------------------------------

#[test]
fn bottom_sheet_direct_setters_paint_every_field() {
    // Flutter `BottomSheet` fields (`bottom_sheet.dart:88-206`):
    // background/shadow/tint/shape/drag-handle colour+size and the
    // continuous elevation double all resolve through the builders.
    let mut app = test_app();
    let fill = Color::srgb(0.9, 0.1, 0.1);
    let tint = Color::srgb(0.1, 0.2, 0.9);
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .background_color(fill)
            .surface_tint_color(tint)
            .shadow_color(Color::srgb(0.0, 0.0, 1.0))
            .elevation_dp(4.0)
            .shape(bevy_ui_material::ShapeSpec::symmetrical(9.0))
            .drag_handle(true)
            .drag_handle_color(Color::srgb(1.0, 0.0, 1.0))
            .drag_handle_size(40.0, 6.0)
            .spawn(parent, theme)
    });

    let elevation = app
        .world()
        .get::<ThemeElevation>(sheet)
        .expect("sheet elevation");
    assert_eq!(elevation.dp(), 4.0, "4 dp binds continuously");
    assert_eq!(
        app.world()
            .get::<ThemeShadowColor>(sheet)
            .map(|c| c.color()),
        Some(Color::srgb(0.0, 0.0, 1.0)),
        "shadowColor rides the ThemeShadowColor channel"
    );
    let shadow = app.world().get::<BoxShadow>(sheet).expect("sheet shadow");
    assert_eq!(
        *shadow,
        ElevationLevel::box_shadow_at_dp(4.0, Color::srgb(0.0, 0.0, 1.0))
    );

    let node = app.world().get::<Node>(sheet).expect("sheet node");
    assert_eq!(
        node.border_radius,
        BorderRadius::all(Val::Px(9.0)),
        "shape setter wins"
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(sheet).map(|bg| bg.0),
        Some(apply_surface_tint(fill, Some(tint), 4.0)),
        "surfaceTintColor composites over the concrete fill at 4 dp"
    );
    assert!(
        app.world().get::<ThemeBackgroundColor>(sheet).is_none(),
        "a concrete+tinted fill is a snapshot: no token binding repaints it"
    );

    let handle = subtree(&app, sheet)
        .into_iter()
        .find(|entity| app.world().get::<Md3SheetDragHandle>(*entity).is_some())
        .expect("drag handle pill");
    let pill = app.world().get::<Node>(handle).expect("pill node");
    assert_eq!(pill.width, Val::Px(40.0), "dragHandleSize width");
    assert_eq!(pill.height, Val::Px(6.0), "dragHandleSize height");
    assert_eq!(
        app.world().get::<BackgroundColor>(handle).map(|bg| bg.0),
        Some(Color::srgb(1.0, 0.0, 1.0)),
        "dragHandleColor paints the pill"
    );
}

#[test]
fn bottom_sheet_theme_data_fills_the_new_fields() {
    // `BottomSheetThemeData` completed in WP-26-1/F32
    // (`bottom_sheet_theme.dart:34-109`): shadow/tint/drag-handle and
    // the elevation double resolve under the builder parameters.
    let mut app = test_app();
    let mut theme = current_theme(&app);
    theme.bottom_sheet_theme = Some(Md3BottomSheetThemeData {
        shadow_color: Some(Color::srgb(0.0, 0.5, 0.0)),
        elevation_dp: Some(6.0),
        show_drag_handle: Some(true),
        drag_handle_color: Some(Color::srgb(0.0, 1.0, 1.0)),
        drag_handle_size: Some((48.0, 8.0)),
        ..Md3BottomSheetThemeData::default()
    });
    let sheet = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let mut sheet = Entity::PLACEHOLDER;
        commands.entity(parent).with_children(|child| {
            sheet = Md3BottomSheet::new().spawn(child, &theme);
        });
        sheet
    };
    app.update();

    let elevation = app
        .world()
        .get::<ThemeElevation>(sheet)
        .expect("sheet elevation");
    assert_eq!(
        elevation.dp(),
        6.0,
        "theme elevation double wins when builder is unset"
    );
    assert_eq!(
        app.world()
            .get::<ThemeShadowColor>(sheet)
            .map(|c| c.color()),
        Some(Color::srgb(0.0, 0.5, 0.0))
    );
    let handle = subtree(&app, sheet)
        .into_iter()
        .find(|entity| app.world().get::<Md3SheetDragHandle>(*entity).is_some())
        .expect("theme showDragHandle shows the pill");
    let pill = app.world().get::<Node>(handle).expect("pill node");
    assert_eq!((pill.width, pill.height), (Val::Px(48.0), Val::Px(8.0)));
    assert_eq!(
        app.world().get::<BackgroundColor>(handle).map(|bg| bg.0),
        Some(Color::srgb(0.0, 1.0, 1.0))
    );
}

// ---------------------------------------------------------------------------
// F36: imperative routes
// ---------------------------------------------------------------------------

/// Completion sink of the dialog-action route test.
static DIALOG_ACTION_LOG: Mutex<Vec<Option<Md3DialogRouteOutcome>>> = Mutex::new(Vec::new());
fn record_dialog_action(value: Option<Md3DialogRouteOutcome>) {
    DIALOG_ACTION_LOG
        .lock()
        .expect("dialog action log")
        .push(value);
}

/// Completion sink of the dialog-barrier route test.
static DIALOG_BARRIER_LOG: Mutex<Vec<Option<Md3DialogRouteOutcome>>> = Mutex::new(Vec::new());
fn record_dialog_barrier(value: Option<Md3DialogRouteOutcome>) {
    DIALOG_BARRIER_LOG
        .lock()
        .expect("dialog barrier log")
        .push(value);
}

/// Completion sink of the sheet-action route test.
static SHEET_ACTION_LOG: Mutex<Vec<Option<Md3SheetRouteOutcome>>> = Mutex::new(Vec::new());
fn record_sheet_action(value: Option<Md3SheetRouteOutcome>) {
    SHEET_ACTION_LOG
        .lock()
        .expect("sheet action log")
        .push(value);
}

/// Completion sink of the sheet-barrier route test.
static SHEET_BARRIER_LOG: Mutex<Vec<Option<Md3SheetRouteOutcome>>> = Mutex::new(Vec::new());
fn record_sheet_barrier(value: Option<Md3SheetRouteOutcome>) {
    SHEET_BARRIER_LOG
        .lock()
        .expect("sheet barrier log")
        .push(value);
}

#[test]
fn show_dialog_completes_exactly_once_with_the_action() {
    // Flutter `showDialog` (`dialog.dart:1621`): the route future
    // completes once with the popped value — here the activated
    // action's id/label — and never again.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let mut content_slot = None;
    let dialog = {
        let mut commands = app.world_mut().commands();
        show_dialog_with_content(
            &mut commands,
            parent,
            &theme,
            Md3Dialog::new().title("Title").actions([
                Md3DialogAction::new("OK").id("ok"),
                Md3DialogAction::new("Cancel").id("cancel"),
            ]),
            record_dialog_action,
            |content, _surface| {
                content_slot = Some(content.spawn(Node::default()).id());
            },
        )
    };
    app.update();
    assert!(
        app.world().get::<Md3DialogState>(dialog).is_some(),
        "the route spawns the stock modal dialog"
    );
    let content_entity = content_slot.expect("content closure ran");
    assert!(
        subtree(&app, dialog).contains(&content_entity),
        "builder content mounts inside the dialog surface"
    );

    // The action observer's two events, in production order.
    app.world_mut().trigger(Md3DialogActionActivated {
        entity: dialog,
        action_id: Some("ok".to_owned()),
        label: "OK".to_owned(),
    });
    app.world_mut().trigger(Md3Dismissed {
        entity: dialog,
        reason: DismissReason::Programmatic,
    });
    // A second dismissal must not complete the route again.
    app.world_mut().trigger(Md3Dismissed {
        entity: dialog,
        reason: DismissReason::Programmatic,
    });

    let log = DIALOG_ACTION_LOG.lock().expect("dialog action log").clone();
    assert_eq!(log.len(), 1, "the route completes exactly once");
    let outcome = log[0].clone().expect("an action pop carries a value");
    assert_eq!(outcome.action_id.as_deref(), Some("ok"));
    assert_eq!(outcome.label.as_deref(), Some("OK"));
    assert_eq!(outcome.reason, DismissReason::Programmatic);
}

#[test]
fn show_dialog_barrier_dismissal_completes_with_none_once() {
    // Barrier tap / Escape pop with `null` in Flutter
    // (`dialog.dart:1654-1658` barrier path): the callback receives
    // `None`, exactly once.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dialog = {
        let mut commands = app.world_mut().commands();
        show_dialog(
            &mut commands,
            parent,
            &theme,
            Md3Dialog::new().title("Title"),
            record_dialog_barrier,
        )
    };
    app.update();

    app.world_mut().trigger(Md3Dismissed {
        entity: dialog,
        reason: DismissReason::OutsideClick,
    });
    app.world_mut().trigger(Md3Dismissed {
        entity: dialog,
        reason: DismissReason::Escape,
    });

    let log = DIALOG_BARRIER_LOG
        .lock()
        .expect("dialog barrier log")
        .clone();
    assert_eq!(log, vec![None], "one null completion, never two");
}

#[test]
fn show_modal_bottom_sheet_completes_exactly_once() {
    // Flutter `showModalBottomSheet` (`bottom_sheet.dart:1286`): an
    // action pop completes the future once with the outcome.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let sheet = {
        let mut commands = app.world_mut().commands();
        show_modal_bottom_sheet(
            &mut commands,
            parent,
            &theme,
            Md3BottomSheet::new().title("Sheet"),
            record_sheet_action,
        )
    };
    app.update();
    assert!(
        app.world().get::<Md3DialogState>(sheet).is_none(),
        "the sheet surface is not a dialog surface"
    );

    app.world_mut().trigger(Md3Dismissed {
        entity: sheet,
        reason: DismissReason::Action,
    });
    app.world_mut().trigger(Md3Dismissed {
        entity: sheet,
        reason: DismissReason::Action,
    });

    let log = SHEET_ACTION_LOG.lock().expect("sheet action log").clone();
    assert_eq!(log.len(), 1, "the sheet route completes exactly once");
    assert_eq!(
        log[0],
        Some(Md3SheetRouteOutcome {
            reason: DismissReason::Action
        })
    );
}

#[test]
fn show_modal_bottom_sheet_barrier_completes_with_none_once() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let sheet = {
        let mut commands = app.world_mut().commands();
        show_modal_bottom_sheet(
            &mut commands,
            parent,
            &theme,
            Md3BottomSheet::new().title("Sheet"),
            record_sheet_barrier,
        )
    };
    app.update();

    app.world_mut().trigger(Md3Dismissed {
        entity: sheet,
        reason: DismissReason::OutsideClick,
    });
    app.world_mut().trigger(Md3Dismissed {
        entity: sheet,
        reason: DismissReason::Swipe,
    });

    let log = SHEET_BARRIER_LOG.lock().expect("sheet barrier log").clone();
    assert_eq!(log, vec![None], "one null completion, never two");
}

#[test]
fn dialog_barrier_label_reaches_the_scrim_and_anchor_narrows_insets() {
    // `barrierLabel` (`dialog.dart:1628`) is the barrier's semantics
    // label; `anchorPoint` (`dialog.dart:1630`) selects the display
    // sub-screen the route occupies.
    let mut app = test_app();
    let hinge = DisplayFeature::new(
        DisplayRect::new(790.0, 0.0, 810.0, 800.0),
        DisplayFeatureType::Hinge,
        DisplayFeatureState::Unknown,
    );
    app.world_mut()
        .insert_resource(Md3ViewportContext::new(1600.0, 800.0).with_display_features(vec![hinge]));
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Title")
            .barrier_label("Route barrier")
            .anchor_point(Vec2::new(1200.0, 400.0))
            .spawn(parent, theme)
    });

    let scrim = scrim_for(&mut app, dialog);
    assert_eq!(
        app.world()
            .get::<Md3A11yMeta>(scrim)
            .and_then(|meta| meta.label.as_deref()),
        Some("Route barrier"),
        "barrierLabel replaces the scrim semantics label"
    );

    // ADAPT-29: the route content sits under the Foundation
    // DisplayFeatureSubScreen wrapper, whose padding places it in the
    // right sub-screen (810) and whose published child media query
    // carries the avoided cuts. The dialog inset only adds the reduced
    // child media query (none here), so it stays at the authored base.
    let wrapper = app
        .world()
        .get::<ChildOf>(dialog)
        .expect("dialog has a route wrapper parent")
        .parent();
    let route_node = app
        .world()
        .get::<DisplayFeatureSubScreenNode>(wrapper)
        .expect("route wrapper carries DisplayFeatureSubScreenNode");
    assert_eq!(route_node.anchor_point, Some(Vec2::new(1200.0, 400.0)));
    assert_eq!(
        app.world()
            .get::<Node>(wrapper)
            .map(|node| node.padding.left),
        Some(Val::Px(810.0)),
        "wrapper padding positions the dialog in the right sub-screen"
    );
    let child_media = app
        .world()
        .get::<MediaQueryDataComponent>(wrapper)
        .expect("route wrapper publishes child media query");
    assert_eq!(child_media.0.size, Vec2::new(1600.0, 800.0));
    assert!(
        child_media.0.display_features.is_empty(),
        "splitting hinge removed from the child media query"
    );

    let inset = app
        .world()
        .get::<Md3DialogInsetPadding>(dialog)
        .expect("dialog inset padding");
    assert_eq!(
        inset.target,
        Md3EdgeInsets::new(24.0, 40.0, 24.0, 40.0),
        "no sub-screen origin folded into the dialog inset"
    );
}

//! md-surfaces WP-27-3 acceptance tests (F31/F33/F34/F36-Rest/F37).
//!
//! * F31: `Md3BottomSheet::spawn_with_content` is the builder-closure
//!   path behind Flutter's required `BottomSheet(builder:)`
//!   (`bottom_sheet.dart:99,120`), mounted inside the sheet surface;
//!   the pre-spawned `.content(entity)` convenience stays.
//! * F33: `Md3BottomSheetClipBehavior` defaults to `Visible`
//!   (Flutter's `Clip.none`, `bottom_sheet.dart:363`); the clipping
//!   variants keep the rectangular overflow bound and paint
//!   foundation shape-clip occluders along the 28 dp top arc.
//! * F34: full constraint edges (`min_width`/`min_height`/
//!   `max_height`, `constraints(...)`) land on the surface `Node`
//!   and its `Md3LayoutSpec`; the 640 dp M3 width cap stands.
//! * F36-Rest: `traversal_edge_behavior` rides the surface `TabGroup`
//!   scope and publishes into the foundation focus scope; route
//!   outcomes arrive through typed channels exactly once; a sheet
//!   `anchor_point` narrows the docked geometry to its sub-screen.
//! * F37: `Md3SheetDragStarted` / `Md3SheetDragEnded { is_closing }`
//!   fire from the sheet's drag observers (Flutter's
//!   `onDragStart`/`onDragEnd`, `bottom_sheet.dart:90-91,275,320`).

use super::common::{current_theme, hit_data, pointer, root, scrim_for, spawn_ui_frame, test_app};
use super::helpers::swipe_sheet;
use super::subtree;

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::math::Vec2;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;
use bevy::ui::{Overflow, UiRect, Val};
use bevy_ui_foundation::{
    ClipCornerOccluder, DisplayFeatureSubScreenNode, FocusScopeState, MediaQueryDataComponent,
};

use bevy_ui_material::components::containment::BOTTOM_SHEET_TOP_RADIUS_DP;
use bevy_ui_material::components::containment::{
    BOTTOM_SHEET_BARRIER_ALPHA, Md3BottomSheet, Md3BottomSheetClipBehavior, Md3Dialog,
    Md3DialogAction, Md3DialogActionActivated, Md3SheetAnchorPoint, Md3SheetDragEnded,
    Md3SheetDragStarted, Md3TraversalEdgeBehavior, SHEET_DISMISS_DISTANCE_DP,
    TraversalEdgeBehavior, show_dialog_with_outcome_and_content, show_dialog_with_outcome_channel,
    show_modal_bottom_sheet_with_content, show_modal_bottom_sheet_with_outcome_and_content,
    show_modal_bottom_sheet_with_outcome_channel,
};
use bevy_ui_material::core::events::{DismissReason, Md3Dismissed};
use bevy_ui_material::core::layout::{Md3LayoutSpec, Md3Overflow};
use bevy_ui_material::{
    DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect, Md3BottomSheetThemeData,
    Md3SheetRouteOutcome, Md3ViewportContext, SemanticToken,
};

fn node_of(app: &App, entity: Entity) -> Node {
    app.world()
        .get::<Node>(entity)
        .expect("entity node")
        .clone()
}

fn spec_of(app: &App, entity: Entity) -> Md3LayoutSpec {
    *app.world()
        .get::<Md3LayoutSpec>(entity)
        .expect("layout spec")
}

fn corner_occluders(app: &App, surface: Entity) -> Vec<Entity> {
    subtree(app, surface)
        .into_iter()
        .filter(|entity| app.world().entity(*entity).contains::<ClipCornerOccluder>())
        .collect()
}

fn radii_of(app: &App, occluders: &[Entity]) -> Vec<f32> {
    let mut radii: Vec<f32> = occluders
        .iter()
        .map(|entity| {
            app.world()
                .get::<ClipCornerOccluder>(*entity)
                .expect("occluder")
                .radius_px
        })
        .collect();
    radii.sort_by(|a, b| a.partial_cmp(b).expect("finite radius"));
    radii
}

// ---------------------------------------------------------------------------
// F31: bottom-sheet content closure
// ---------------------------------------------------------------------------

#[test]
fn bottom_sheet_spawn_with_content_mounts_inside_the_surface() {
    // Flutter `BottomSheet(builder:)` (`bottom_sheet.dart:99`): the
    // required builder child lands inside the sheet `Material`.
    let mut app = test_app();
    let mut content_slot = None;
    let mut surface_slot = None;
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Sheet").spawn_with_content(
            parent,
            theme,
            |content, surface| {
                surface_slot = Some(surface);
                content_slot = Some(content.spawn(Node::default()).id());
            },
        )
    });
    let content_entity = content_slot.expect("content closure ran");
    assert_eq!(surface_slot, Some(sheet), "closure receives the surface");
    assert!(
        subtree(&app, sheet).contains(&content_entity),
        "builder content mounts inside the sheet surface"
    );

    // The pre-spawned `.content(entity)` convenience stays mounted,
    // after the closure content, when both are set.
    let theme = current_theme(&app);
    let mut commands = app.world_mut().commands();
    let pre_spawned = commands.spawn(Node::default()).id();
    let parent = commands.spawn(Node::default()).id();
    let both = {
        let mut slot = Entity::PLACEHOLDER;
        commands.entity(parent).with_children(|child| {
            slot = Md3BottomSheet::new()
                .content(pre_spawned)
                .spawn_with_content(child, &theme, |content, _surface| {
                    content.spawn(Node::default());
                });
        });
        slot
    };
    app.update();
    let members = subtree(&app, both);
    assert!(
        members.contains(&pre_spawned),
        "the .content(entity) convenience still mounts"
    );
    assert!(members.len() > 2, "closure content mounts alongside it");
}

#[test]
fn sheet_route_with_content_closure_mounts_and_completes() {
    // `showModalBottomSheet(builder:)` (WP-27-3/F31): the route's
    // content variant runs the closure inside the modal surface and
    // keeps the exactly-once completion contract.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let mut content_slot = None;
    let sheet = {
        let mut commands = app.world_mut().commands();
        show_modal_bottom_sheet_with_content(
            &mut commands,
            parent,
            &theme,
            Md3BottomSheet::new().title("Sheet"),
            |_| {},
            |content, _surface| {
                content_slot = Some(content.spawn(Node::default()).id());
            },
        )
    };
    app.update();
    let content_entity = content_slot.expect("route content closure ran");
    assert!(
        subtree(&app, sheet).contains(&content_entity),
        "route builder content mounts inside the sheet surface"
    );
    app.world_mut().trigger(Md3Dismissed {
        entity: sheet,
        reason: DismissReason::Action,
    });
}

// ---------------------------------------------------------------------------
// F33: sheet clip behaviour / form clip
// ---------------------------------------------------------------------------

#[test]
fn bottom_sheet_clip_defaults_visible_and_clipping_variants_cut_the_arc() {
    // Flutter: `clipBehavior = widget ?? theme ?? Clip.none`
    // (`bottom_sheet.dart:363`) — the default lets content paint
    // outside; the clipping variants bound the node and cut the
    // 28 dp top corners along the arc with occluders.
    let mut app = test_app();
    let theme = current_theme(&app);
    let surface_fill = theme.color_scheme().color(SemanticToken::Surface);

    let visible = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Visible").spawn(parent, theme)
    });
    assert_eq!(
        node_of(&app, visible).overflow,
        Overflow::visible(),
        "Clip.none is the default"
    );
    assert_eq!(spec_of(&app, visible).overflow, Md3Overflow::Visible);
    assert!(
        corner_occluders(&app, visible).is_empty(),
        "no form clip at the default"
    );

    for behavior in [
        Md3BottomSheetClipBehavior::HardEdge,
        Md3BottomSheetClipBehavior::AntiAlias,
    ] {
        assert!(behavior.clips(), "{behavior:?} clips to the shape");
        let clipped = spawn_ui_frame(&mut app, |parent, theme| {
            Md3BottomSheet::new()
                .clip_behavior(behavior)
                .title("Clipped")
                .spawn(parent, theme)
        });
        assert_eq!(node_of(&app, clipped).overflow, Overflow::clip());
        assert_eq!(spec_of(&app, clipped).overflow, Md3Overflow::Clip);
        let occluders = corner_occluders(&app, clipped);
        assert_eq!(
            occluders.len(),
            2,
            "{behavior:?} cuts the two 28 dp top corners"
        );
        assert_eq!(
            radii_of(&app, &occluders),
            vec![BOTTOM_SHEET_TOP_RADIUS_DP, BOTTOM_SHEET_TOP_RADIUS_DP],
            "one occluder per rounded top corner at the sheet radius"
        );
        for entity in &occluders {
            let occluder = app
                .world()
                .get::<ClipCornerOccluder>(*entity)
                .expect("occluder");
            assert_eq!(
                occluder.color,
                surface_fill.to_linear(),
                "a standard sheet cuts against the scheme surface fill"
            );
        }
    }

    // The legacy boolean setter maps onto the enum.
    let legacy_off = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .clip(false)
            .title("LegacyOff")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, legacy_off).overflow, Overflow::visible());
    let legacy_on = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .clip(true)
            .title("LegacyOn")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, legacy_on).overflow, Overflow::clip());
    assert_eq!(corner_occluders(&app, legacy_on).len(), 2);
}

#[test]
fn modal_sheet_clip_cuts_against_the_scrim_and_theme_fills_clip() {
    // A modal sheet rests directly on its scrim, so the corner cut
    // paints the scrim colour at the barrier alpha (the dialog
    // precedent); `BottomSheetThemeData.clipBehavior` resolves under
    // the widget parameter.
    let mut app = test_app();
    let theme = current_theme(&app);
    let clip_scheme = theme.color_scheme();
    let scrim = clip_scheme.color(SemanticToken::Scrim).with_alpha(
        bevy_ui_material::foundations::state_layer::srgb_matched_alpha(
            clip_scheme.color(SemanticToken::Scrim),
            clip_scheme.surface,
            BOTTOM_SHEET_BARRIER_ALPHA,
        ),
    );

    let modal = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .clip_behavior(Md3BottomSheetClipBehavior::HardEdge)
            .title("Modal")
            .spawn(parent, theme)
    });
    let occluders = corner_occluders(&app, modal);
    assert_eq!(occluders.len(), 2);
    for entity in &occluders {
        assert_eq!(
            app.world()
                .get::<ClipCornerOccluder>(*entity)
                .expect("occluder")
                .color,
            scrim.to_linear(),
            "modal corner cuts paint the barrier colour"
        );
    }

    // Theme fills the unset widget slot; an explicit widget
    // `Visible` still wins over a clipping theme.
    let themed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .theme_data(Md3BottomSheetThemeData {
                clip_behavior: Some(Md3BottomSheetClipBehavior::AntiAlias),
                ..Md3BottomSheetThemeData::default()
            })
            .title("Themed")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, themed).overflow, Overflow::clip());
    assert_eq!(corner_occluders(&app, themed).len(), 2);

    let widget_wins = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .theme_data(Md3BottomSheetThemeData {
                clip_behavior: Some(Md3BottomSheetClipBehavior::AntiAlias),
                ..Md3BottomSheetThemeData::default()
            })
            .clip_behavior(Md3BottomSheetClipBehavior::Visible)
            .title("Widget")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, widget_wins).overflow, Overflow::visible());
    assert!(corner_occluders(&app, widget_wins).is_empty());
}

#[test]
fn modal_sheet_scrim_and_clip_resolve_on_theme_switch() {
    // The settled sheet scrim alpha is solved against the scheme
    // surface, so a light/dark switch re-solves it — and the clip
    // occluders derived from it — to match a fresh spawn.
    use bevy::ui::BackgroundColor;
    use bevy_ui_material::Md3Theme;
    use bevy_ui_material::foundations::theme::ThemeMode;

    let settled_alpha = |app: &App| {
        let scheme = current_theme(app).color_scheme();
        bevy_ui_material::foundations::state_layer::srgb_matched_alpha(
            scheme.color(SemanticToken::Scrim),
            scheme.surface,
            BOTTOM_SHEET_BARRIER_ALPHA,
        )
    };
    let occluder_colors = |app: &App, sheet: Entity| {
        corner_occluders(app, sheet)
            .iter()
            .map(|entity| {
                app.world()
                    .get::<ClipCornerOccluder>(*entity)
                    .expect("occluder")
                    .color
            })
            .collect::<Vec<_>>()
    };

    for from_dark in [false, true] {
        let mut app = test_app();
        app.world_mut().resource_mut::<Md3Theme>().mode = if from_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        let sheet = spawn_ui_frame(&mut app, |parent, theme| {
            Md3BottomSheet::new()
                .modal()
                .clip_behavior(Md3BottomSheetClipBehavior::HardEdge)
                .title("Modal")
                .spawn(parent, theme)
        });
        app.update();
        let scrim = scrim_for(&mut app, sheet);
        let alpha_of = |app: &App| {
            app.world()
                .get::<BackgroundColor>(scrim)
                .expect("sheet scrim colour")
                .0
                .alpha()
        };
        assert!(
            (alpha_of(&app) - settled_alpha(&app)).abs() < 1e-4,
            "spawn solves against the {from_dark} scheme"
        );

        app.world_mut().resource_mut::<Md3Theme>().mode = if from_dark {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        app.update();
        app.update();
        assert!(
            (alpha_of(&app) - settled_alpha(&app)).abs() < 1e-4,
            "open sheet re-solves after the switch, got {}, want {}",
            alpha_of(&app),
            settled_alpha(&app)
        );

        let fresh = spawn_ui_frame(&mut app, |parent, theme| {
            Md3BottomSheet::new()
                .modal()
                .clip_behavior(Md3BottomSheetClipBehavior::HardEdge)
                .title("Fresh")
                .spawn(parent, theme)
        });
        app.update();
        assert_eq!(
            occluder_colors(&app, sheet),
            occluder_colors(&app, fresh),
            "switched clip backdrop matches a fresh spawn in the new theme"
        );
        let fresh_scrim = scrim_for(&mut app, fresh);
        let fresh_alpha = app
            .world()
            .get::<BackgroundColor>(fresh_scrim)
            .expect("fresh scrim colour")
            .0
            .alpha();
        assert!(
            (alpha_of(&app) - fresh_alpha).abs() < 1e-4,
            "switched scrim matches a fresh spawn in the new theme"
        );
    }
}

// ---------------------------------------------------------------------------
// F34: full sheet constraints
// ---------------------------------------------------------------------------

#[test]
fn bottom_sheet_constraints_land_on_node_and_layout_spec() {
    // Flutter `BottomSheet.constraints` (`bottom_sheet.dart:97,353-354,414-418`):
    // the M3 default is `BoxConstraints(maxWidth: 640)`; explicit
    // min/max edges write through to the surface node and spec.
    let mut app = test_app();

    let plain = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Plain").spawn(parent, theme)
    });
    let node = node_of(&app, plain);
    assert_eq!(node.max_width, Val::Px(640.0), "M3 default width cap");
    assert_eq!(node.min_width, Val::Auto);
    assert_eq!(node.min_height, Val::Auto);
    assert_eq!(node.max_height, Val::Auto);
    let spec = spec_of(&app, plain);
    assert_eq!(spec.max_width, Some(640.0));
    assert_eq!(spec.min_width, None);
    assert_eq!(spec.min_height, None);
    assert_eq!(spec.max_height, None);

    let constrained = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .min_width_dp(200.0)
            .min_height_dp(120.0)
            .max_width_dp(500.0)
            .max_height_dp(300.0)
            .title("Constrained")
            .spawn(parent, theme)
    });
    let node = node_of(&app, constrained);
    assert_eq!(node.min_width, Val::Px(200.0));
    assert_eq!(node.min_height, Val::Px(120.0));
    assert_eq!(node.max_width, Val::Px(500.0));
    assert_eq!(
        node.max_height,
        Val::Px(300.0),
        "the dp cap wins over the internal fraction caps"
    );
    let spec = spec_of(&app, constrained);
    assert_eq!(spec.min_width, Some(200.0));
    assert_eq!(spec.min_height, Some(120.0));
    assert_eq!(spec.max_width, Some(500.0));
    assert_eq!(spec.max_height, Some(300.0));

    // `constraints(BoxConstraints)` decomposes onto the same slots.
    let boxed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .constraints(bevy_ui_foundation::BoxConstraints::new(
                180.0, 520.0, 90.0, 260.0,
            ))
            .title("Boxed")
            .spawn(parent, theme)
    });
    let node = node_of(&app, boxed);
    assert_eq!(node.min_width, Val::Px(180.0));
    assert_eq!(node.min_height, Val::Px(90.0));
    assert_eq!(node.max_width, Val::Px(520.0));
    assert_eq!(node.max_height, Val::Px(260.0));

    // Sanitisation: non-finite edges drop, negative edges clamp to
    // 0, and a floor above its cap clamps down to the cap.
    let sanitised = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .min_width_dp(900.0)
            .min_height_dp(-5.0)
            .max_height_dp(f32::NAN)
            .title("Sanitised")
            .spawn(parent, theme)
    });
    let node = node_of(&app, sanitised);
    assert_eq!(
        node.min_width,
        Val::Px(640.0),
        "the width floor clamps to the 640 cap"
    );
    assert_eq!(node.min_height, Val::Px(0.0), "negative floors clamp to 0");
    assert_eq!(node.max_height, Val::Auto, "NaN caps drop");
}

#[test]
fn bottom_sheet_theme_constraints_fill_under_the_widget() {
    // `BottomSheetThemeData.constraints` (`bottom_sheet_theme.dart:105-109`)
    // resolves under the builder parameters.
    let mut app = test_app();
    let themed = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .theme_data(Md3BottomSheetThemeData {
                min_width_dp: Some(240.0),
                max_width_dp: Some(480.0),
                max_height_dp: Some(320.0),
                ..Md3BottomSheetThemeData::default()
            })
            .title("Themed")
            .spawn(parent, theme)
    });
    let node = node_of(&app, themed);
    assert_eq!(node.min_width, Val::Px(240.0));
    assert_eq!(node.max_width, Val::Px(480.0));
    assert_eq!(node.max_height, Val::Px(320.0));

    let widget_wins = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .theme_data(Md3BottomSheetThemeData {
                max_width_dp: Some(480.0),
                ..Md3BottomSheetThemeData::default()
            })
            .max_width_dp(600.0)
            .title("Widget")
            .spawn(parent, theme)
    });
    assert_eq!(node_of(&app, widget_wins).max_width, Val::Px(600.0));
}

// ---------------------------------------------------------------------------
// F36-Rest: traversal edge behaviour + typed outcome channels + anchor
// ---------------------------------------------------------------------------

#[test]
fn traversal_edge_behavior_rides_the_surface_and_publishes_to_the_scope() {
    // `showDialog(traversalEdgeBehavior:)` (`dialog.dart:1631`) and the
    // Bevy-extension sheet override (Flutter's `showModalBottomSheet`
    // has no such parameter, `bottom_sheet.dart:1286-1333`; its route
    // defaults to Navigator's `parentScope`): the behaviour rides the
    // modal surface and publishes into the foundation focus scope
    // (whose terminal-step dispatch owns every non-`closedLoop` edge).
    let mut app = test_app();
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::ClosedLoop,
        "Flutter's default stands before any route"
    );

    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Stops")
            .traversal_edge_behavior(TraversalEdgeBehavior::Stop)
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world()
            .get::<Md3TraversalEdgeBehavior>(dialog)
            .map(|carrier| carrier.0),
        Some(TraversalEdgeBehavior::Stop)
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::Stop,
        "the carrier publishes into the scope"
    );
    app.world_mut().despawn(dialog);
    app.update();
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::ClosedLoop,
        "the last carrier leaving restores closedLoop"
    );

    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Leaves")
            .traversal_edge_behavior(TraversalEdgeBehavior::Leave)
            .spawn(parent, theme)
    });
    assert_eq!(
        app.world()
            .get::<Md3TraversalEdgeBehavior>(sheet)
            .map(|carrier| carrier.0),
        Some(TraversalEdgeBehavior::Leave)
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().edge_behavior,
        TraversalEdgeBehavior::Leave
    );
}

#[test]
fn dialog_outcome_channel_completes_exactly_once() {
    // The typed channel is the Bevy-native `Future<T?>`: action pop
    // delivers the value once, barrier dismissal delivers `null`
    // once, and a second dismissal changes nothing.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (dialog, mut receiver) = {
        let mut commands = app.world_mut().commands();
        show_dialog_with_outcome_channel(
            &mut commands,
            parent,
            &theme,
            Md3Dialog::new().title("Title").actions([
                Md3DialogAction::new("OK").id("ok"),
                Md3DialogAction::new("Cancel").id("cancel"),
            ]),
        )
    };
    app.update();
    assert_eq!(receiver.try_take(), None, "pending before any pop");

    app.world_mut().trigger(Md3DialogActionActivated {
        entity: dialog,
        action_id: Some("ok".to_owned()),
        label: "OK".to_owned(),
    });
    app.world_mut().trigger(Md3Dismissed {
        entity: dialog,
        reason: DismissReason::Programmatic,
    });
    let outcome = receiver
        .try_take()
        .expect("the route completed")
        .expect("an action pop carries a value");
    assert_eq!(outcome.action_id.as_deref(), Some("ok"));
    assert_eq!(outcome.label.as_deref(), Some("OK"));
    assert_eq!(outcome.reason, DismissReason::Programmatic);
    assert_eq!(receiver.try_take(), None, "drained after one completion");

    app.world_mut().trigger(Md3Dismissed {
        entity: dialog,
        reason: DismissReason::Escape,
    });
    assert_eq!(
        receiver.try_take(),
        None,
        "a second dismissal cannot complete the route again"
    );

    // Barrier dismissal completes with `null`, exactly once — through
    // the content+channel variant here.
    let (second, mut second_receiver) = {
        let mut commands = app.world_mut().commands();
        show_dialog_with_outcome_and_content(
            &mut commands,
            parent,
            &theme,
            Md3Dialog::new().title("Second"),
            |content, _surface| {
                content.spawn(Node::default());
            },
        )
    };
    app.update();
    app.world_mut().trigger(Md3Dismissed {
        entity: second,
        reason: DismissReason::OutsideClick,
    });
    assert_eq!(second_receiver.try_take(), Some(None));
    app.world_mut().trigger(Md3Dismissed {
        entity: second,
        reason: DismissReason::Escape,
    });
    assert_eq!(second_receiver.try_take(), None);
}

#[test]
fn sheet_outcome_channels_complete_exactly_once() {
    // Same contract on the sheet route, including the content
    // variant (WP-27-3/F31+F36).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let mut content_slot = None;
    let (sheet, mut receiver) = {
        let mut commands = app.world_mut().commands();
        show_modal_bottom_sheet_with_outcome_and_content(
            &mut commands,
            parent,
            &theme,
            Md3BottomSheet::new().title("Sheet"),
            |content, _surface| {
                content_slot = Some(content.spawn(Node::default()).id());
            },
        )
    };
    app.update();
    let content_entity = content_slot.expect("channel content closure ran");
    assert!(subtree(&app, sheet).contains(&content_entity));
    assert_eq!(receiver.try_take(), None, "pending before any pop");

    app.world_mut().trigger(Md3Dismissed {
        entity: sheet,
        reason: DismissReason::Action,
    });
    assert_eq!(
        receiver.try_take(),
        Some(Some(Md3SheetRouteOutcome {
            reason: DismissReason::Action
        }))
    );
    app.world_mut().trigger(Md3Dismissed {
        entity: sheet,
        reason: DismissReason::Action,
    });
    assert_eq!(receiver.try_take(), None, "exactly one completion");

    let (second, mut second_receiver) = {
        let mut commands = app.world_mut().commands();
        show_modal_bottom_sheet_with_outcome_channel(
            &mut commands,
            parent,
            &theme,
            Md3BottomSheet::new().title("Second"),
        )
    };
    app.update();
    app.world_mut().trigger(Md3Dismissed {
        entity: second,
        reason: DismissReason::Swipe,
    });
    assert_eq!(second_receiver.try_take(), Some(None), "swipe pops null");
}

#[test]
fn sheet_anchor_point_narrows_the_docked_geometry() {
    // `showModalBottomSheet(anchorPoint:)` (`bottom_sheet.dart:1305`):
    // Flutter wraps the modal sheet route in a `DisplayFeatureSubScreen`
    // (ADAPT-29), so the route wrapper's padding positions the sheet in
    // the sub-screen closest to the anchor and its published child media
    // query carries the avoided cuts; the surface node keeps its own
    // docked geometry.
    let mut app = test_app();
    let hinge = DisplayFeature::new(
        DisplayRect::new(790.0, 0.0, 810.0, 800.0),
        DisplayFeatureType::Hinge,
        DisplayFeatureState::Unknown,
    );
    app.world_mut()
        .insert_resource(Md3ViewportContext::new(1600.0, 800.0).with_display_features(vec![hinge]));

    let right_pane = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Right")
            .anchor_point(Vec2::new(1200.0, 400.0))
            .spawn(parent, theme)
    });
    let wrapper = app
        .world()
        .get::<ChildOf>(right_pane)
        .expect("sheet has route wrapper parent")
        .parent();
    let route_node = app
        .world()
        .get::<DisplayFeatureSubScreenNode>(wrapper)
        .expect("wrapper carries DisplayFeatureSubScreenNode");
    assert_eq!(route_node.anchor_point, Some(Vec2::new(1200.0, 400.0)));
    assert_eq!(
        app.world()
            .get::<Node>(wrapper)
            .map(|node| node.padding.left),
        Some(Val::Px(810.0)),
        "the right sub-screen starts at the hinge's far edge"
    );
    let child_media = app
        .world()
        .get::<MediaQueryDataComponent>(wrapper)
        .expect("child media query published");
    assert_eq!(child_media.0.size, Vec2::new(1600.0, 800.0));
    assert!(child_media.0.display_features.is_empty());
    let node = node_of(&app, right_pane);
    assert_eq!(node.left, Val::ZERO);
    assert_eq!(node.right, Val::ZERO);
    assert_eq!(
        app.world()
            .get::<Md3SheetAnchorPoint>(right_pane)
            .map(|anchor| anchor.point),
        Some(Vec2::new(1200.0, 400.0)),
        "the marker component still rides the surface"
    );

    let left_pane = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .max_width_dp(900.0)
            .title("Left")
            .anchor_point(Vec2::new(400.0, 400.0))
            .spawn(parent, theme)
    });
    let wrapper = app
        .world()
        .get::<ChildOf>(left_pane)
        .expect("sheet has route wrapper parent")
        .parent();
    assert_eq!(
        app.world().get::<Node>(wrapper).map(|node| node.padding),
        Some(UiRect::new(Val::ZERO, Val::Px(810.0), Val::ZERO, Val::ZERO)),
        "the window remainder past the left sub-screen pads the right edge"
    );
    let node = node_of(&app, left_pane);
    assert_eq!(
        node.max_width,
        Val::Px(900.0),
        "the authored width cap stays; the padded wrapper bounds it"
    );

    // Without an anchor the theme direction fallback (LTR -> top-left
    // sub-screen) still chooses the left pane: the wrapper pads away
    // the right remainder exactly like Flutter's DisplayFeatureSubScreen.
    let plain = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Plain")
            .spawn(parent, theme)
    });
    let wrapper = app
        .world()
        .get::<ChildOf>(plain)
        .expect("plain sheet has route wrapper parent")
        .parent();
    assert_eq!(
        app.world().get::<Node>(wrapper).map(|node| node.padding),
        Some(UiRect::new(Val::ZERO, Val::Px(810.0), Val::ZERO, Val::ZERO))
    );
    let route_node = app
        .world()
        .get::<DisplayFeatureSubScreenNode>(wrapper)
        .expect("plain wrapper carries DisplayFeatureSubScreenNode");
    assert_eq!(route_node.anchor_point, None);
    let node = node_of(&app, plain);
    assert_eq!(node.left, Val::ZERO);
    assert_eq!(node.max_width, Val::Px(640.0));
}

// ---------------------------------------------------------------------------
// F37: typed sheet drag events
// ---------------------------------------------------------------------------

/// Observes `Md3SheetDragStarted` on `entity`, recording each firing.
fn observe_drag_started(app: &mut App, entity: Entity) -> Arc<Mutex<usize>> {
    let count = Arc::new(Mutex::new(0_usize));
    let sink = Arc::clone(&count);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |_: On<Md3SheetDragStarted>| {
            *sink.lock().expect("drag start log") += 1;
        });
    count
}

/// Observes `Md3SheetDragEnded` on `entity`, recording `is_closing`.
fn observe_drag_ended(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<bool>>> {
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Md3SheetDragEnded>| {
            sink.lock().expect("drag end log").push(event.is_closing);
        });
    log
}

#[test]
fn sheet_drag_events_report_start_and_close_outcome() {
    // Flutter `onDragStart` / `onDragEnd(details, isClosing:)`
    // (`bottom_sheet.dart:275,320`): a settle-back drag reports
    // `is_closing: false`, a dismissing swipe `true` — exactly once
    // per gesture.
    let mut app = test_app();
    let settled_sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Settles").spawn(parent, theme)
    });
    let starts = observe_drag_started(&mut app, settled_sheet);
    let ends = observe_drag_ended(&mut app, settled_sheet);
    swipe_sheet(&mut app, settled_sheet, Vec2::new(0.0, 10.0));
    assert_eq!(
        *starts.lock().expect("drag start log"),
        1,
        "one drag start per gesture"
    );
    assert_eq!(
        *ends.lock().expect("drag end log"),
        vec![false],
        "a settle-back drag does not close"
    );

    let closing_sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new().title("Closes").spawn(parent, theme)
    });
    let starts = observe_drag_started(&mut app, closing_sheet);
    let ends = observe_drag_ended(&mut app, closing_sheet);
    swipe_sheet(
        &mut app,
        closing_sheet,
        Vec2::new(0.0, SHEET_DISMISS_DISTANCE_DP + 10.0),
    );
    assert_eq!(*starts.lock().expect("drag start log"), 1);
    assert_eq!(
        *ends.lock().expect("drag end log"),
        vec![true],
        "a swipe past the dismiss threshold reports isClosing"
    );

    // A stray second drag-end (no active gesture) settles nothing
    // and reports nothing.
    app.world_mut().trigger(PointerDragEnd {
        entity: closing_sheet,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, SHEET_DISMISS_DISTANCE_DP + 10.0),
    });
    app.update();
    assert_eq!(
        ends.lock().expect("drag end log").len(),
        1,
        "the tracker gate keeps settlement (and its event) exactly once"
    );
}

#[test]
fn sheet_drag_events_fire_for_button_started_drags() {
    // The containment fallback settles drags that started on sheet
    // content (the stock `Button` consumes their `PointerDragEnd`
    // below the sheet); the typed event fires from that path too.
    let mut app = test_app();
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .drag_handle(true)
            .title("Button drag")
            .spawn(parent, theme)
    });
    // The drag-handle wrapper button is the gesture's pickable target.
    let handle_button = subtree(&app, sheet)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .contains::<bevy::ui_widgets::Button>()
        })
        .expect("drag handle button");
    let ends = observe_drag_ended(&mut app, sheet);
    let outward = Vec2::new(0.0, 10.0);
    app.world_mut().trigger(PointerDragStart {
        entity: handle_button,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    // Acceptance segment past the 18dp slop (see helpers::swipe_sheet).
    app.world_mut().trigger(PointerDrag {
        entity: handle_button,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 19.0),
        delta: Vec2::new(0.0, 19.0),
    });
    app.world_mut().trigger(PointerDrag {
        entity: handle_button,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: outward,
        delta: outward,
    });
    app.update();
    app.world_mut().trigger(PointerDragEnd {
        entity: handle_button,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: outward,
    });
    app.update();
    assert_eq!(
        *ends.lock().expect("drag end log"),
        vec![false],
        "the fallback path reports the settle exactly once"
    );
}

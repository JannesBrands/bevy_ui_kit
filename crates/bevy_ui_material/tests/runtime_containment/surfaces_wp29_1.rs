//! md-surfaces WP-29-1 acceptance tests (F39/F36-(c)).
//!
//! * F39: `content_padding` without custom content spawns no empty
//!   padding wrapper in the scrollable or full-screen paths (Flutter's
//!   `AlertDialog` pads only an existing `contentWidget`,
//!   `material/dialog.dart:856-878`), so string content keeps a single
//!   bottom inset; the full-screen padded custom-content wrapper stays
//!   flexible like Flutter's `Flexible(child: contentWidget)`
//!   (`dialog.dart:917-920`) so tall content shrinks.
//! * F36-(c): modal bottom sheets follow Flutter's route semantics —
//!   `showModalBottomSheet` has no `traversalEdgeBehavior` parameter
//!   (`bottom_sheet.dart:1286-1333`), its route inherits
//!   `Navigator.routeTraversalEdgeBehavior` (`routes.dart:1120-1134`),
//!   default `parentScope` (`navigator.dart:1278,1606`); the builder
//!   setter is a documented Bevy extension for modal sheets only, and
//!   dialogs keep their `closedLoop` default (`dialog.dart:1551-1553,1665`).

use super::common::{current_theme, spawn_ui_frame, test_app, test_app_with_ui};
use super::subtree;

use bevy::app::App;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::Node;
use bevy::ui::{ComputedNode, FlexDirection, UiRect, Val};
use bevy_ui_foundation::FocusScopeState;

use bevy_ui_material::components::containment::sheets_carousel::open_sheet;
use bevy_ui_material::components::containment::{
    Md3BottomSheet, Md3Dialog, Md3SheetDetent, Md3TraversalEdgeBehavior, TraversalEdgeBehavior,
};
use bevy_ui_material::core::events::{DismissReason, Md3Dismissed};
use bevy_ui_material::core::layout::Md3EdgeInsets;

const fn insets(top: f32, right: f32, bottom: f32, left: f32) -> Md3EdgeInsets {
    Md3EdgeInsets::new(top, right, bottom, left)
}

const fn rect(top: f32, right: f32, bottom: f32, left: f32) -> UiRect {
    UiRect::new(Val::Px(left), Val::Px(right), Val::Px(top), Val::Px(bottom))
}

fn padded_nodes(app: &App, root: Entity) -> Vec<(Entity, UiRect)> {
    subtree(app, root)
        .into_iter()
        .filter_map(|entity| {
            let node = app.world().get::<Node>(entity)?;
            (node.padding != UiRect::ZERO).then_some((entity, node.padding))
        })
        .collect()
}

fn carrier(app: &App, entity: Entity) -> Option<TraversalEdgeBehavior> {
    app.world()
        .get::<Md3TraversalEdgeBehavior>(entity)
        .map(|carrier| carrier.0)
}

fn scope_edge(app: &App) -> TraversalEdgeBehavior {
    app.world().resource::<FocusScopeState>().edge_behavior
}

#[derive(Component)]
struct TallContent;

fn find_tall_content(app: &App, root: Entity) -> Entity {
    subtree(app, root)
        .into_iter()
        .find(|entity| app.world().entity(*entity).contains::<TallContent>())
        .expect("tall custom content entity")
}

// ---------------------------------------------------------------------------
// F39: content padding wrapper only around mounted custom content
// ---------------------------------------------------------------------------

#[test]
fn dialog_content_padding_string_content_has_no_phantom_wrapper() {
    // Flutter builds its `Padding` only when `content != null`
    // (`dialog.dart:856-878`). A string supporting section already carries
    // `effectiveContentPadding` (16/24/40/24 verbatim at text scale 1.0),
    // so the scrollable and full-screen paths must not add a second empty
    // padded wrapper (which would double the 40 dp bottom inset to 80 dp).
    let mut app = test_app();
    let cases = [
        ("basic", false, false),
        ("basic scrollable", true, false),
        ("full-screen", false, true),
        ("full-screen scrollable", true, true),
    ];
    for (name, scrollable, fullscreen) in cases {
        let dialog = spawn_ui_frame(&mut app, |parent, theme| {
            let mut builder = Md3Dialog::new()
                .title("Title")
                .supporting_text("Supporting")
                .content_padding(insets(16.0, 24.0, 40.0, 24.0))
                .scrollable(scrollable);
            if fullscreen {
                builder = builder.full_screen();
            }
            builder.spawn(parent, theme)
        });

        let padded = padded_nodes(&app, dialog);
        assert_eq!(
            padded.len(),
            2,
            "{name}: only the title and supporting wrappers carry padding, got {padded:?}"
        );
        assert!(
            padded
                .iter()
                .any(|(_, padding)| *padding == rect(16.0, 24.0, 40.0, 24.0)),
            "{name}: the supporting wrapper carries the content_padding override"
        );
        let bottom_sum: f32 = padded
            .iter()
            .map(|(_, padding)| match padding.bottom {
                Val::Px(px) => px,
                other => panic!("{name}: expected px bottom padding, got {other:?}"),
            })
            .sum();
        assert!(
            (bottom_sum - 40.0).abs() < 1e-4,
            "{name}: content bottom padding must land once (40 dp), got {bottom_sum} dp"
        );
        assert!(
            padded
                .iter()
                .all(|(entity, _)| subtree(&app, *entity).len() > 1),
            "{name}: no empty padding wrapper may exist"
        );
    }
}

#[test]
fn dialog_fullscreen_custom_content_padding_wrapper_is_flexible() {
    // Flutter's `AlertDialog` wraps `contentWidget` in
    // `Flexible(child: Padding(child: content))` (`dialog.dart:856-878,
    // 917-920`). The full-screen path keeps the same padded wrapper when
    // `content_padding` is set, and it must stay shrinkable so tall custom
    // content fits the 100 %-height surface instead of overflowing it.
    let mut app = test_app();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .full_screen()
            .content_padding(insets(16.0, 24.0, 40.0, 24.0))
            .spawn_with_content(parent, theme, |content, _| {
                content.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(1000.0),
                        ..Node::default()
                    },
                    TallContent,
                ));
            })
    });
    let custom = find_tall_content(&app, dialog);
    let wrapper = app
        .world()
        .get::<ChildOf>(custom)
        .expect("custom content parent")
        .parent();
    let wrapper_node = app
        .world()
        .get::<Node>(wrapper)
        .expect("wrapper node")
        .clone();
    assert_eq!(
        wrapper_node.padding,
        rect(16.0, 24.0, 40.0, 24.0),
        "full-screen custom content keeps the content_padding wrapper"
    );
    assert!(
        (wrapper_node.flex_shrink - 1.0).abs() < 1e-6 && wrapper_node.min_height == Val::Px(0.0),
        "full-screen padded wrapper stays flexible (Flutter Flexible child)"
    );

    // Real Taffy layout: a 320x240 host with a 1000 dp tall custom child.
    // The wrapper shrinks to the 240 dp route height so the child is
    // bounded by the dialog instead of rendering at its 1000 dp request.
    let mut layout = test_app_with_ui();
    let theme = current_theme(&layout);
    let mut laid_out_dialog = Entity::PLACEHOLDER;
    let mut laid_out_custom = Entity::PLACEHOLDER;
    {
        let mut commands = layout.world_mut().commands();
        commands
            .spawn(Node {
                width: Val::Px(320.0),
                height: Val::Px(240.0),
                flex_direction: FlexDirection::Column,
                ..Node::default()
            })
            .with_children(|parent| {
                laid_out_dialog = Md3Dialog::new()
                    .full_screen()
                    .content_padding(insets(16.0, 24.0, 40.0, 24.0))
                    .spawn_with_content(parent, &theme, |content, _| {
                        laid_out_custom = content
                            .spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(1000.0),
                                    ..Node::default()
                                },
                                TallContent,
                            ))
                            .id();
                    });
            });
    }
    layout.world_mut().flush();
    for _ in 0..3 {
        layout.update();
    }
    let laid_out_wrapper = layout
        .world()
        .get::<ChildOf>(laid_out_custom)
        .expect("layout custom content parent")
        .parent();
    let size_of = |entity: Entity| {
        let computed = layout
            .world()
            .get::<ComputedNode>(entity)
            .expect("laid out node");
        computed.size() * computed.inverse_scale_factor
    };
    let surface_size = size_of(laid_out_dialog);
    let wrapper_size = size_of(laid_out_wrapper);
    let content_size = size_of(laid_out_custom);
    assert!(
        surface_size.y <= 241.0,
        "full-screen surface fits the 240 dp host, got {}",
        surface_size.y
    );
    assert!(
        wrapper_size.y <= 241.0,
        "padded full-screen wrapper shrinks inside the 240 dp surface, got {}",
        wrapper_size.y
    );
    assert!(
        content_size.y <= 201.0,
        "tall custom content shrinks to the wrapper's 184 dp content box, got {}",
        content_size.y
    );
}

// ---------------------------------------------------------------------------
// F36-(c): sheet traversal policy default, scope, and extension support
// ---------------------------------------------------------------------------

#[test]
fn sheet_traversal_policy_matches_flutter_route_defaults_and_extension() {
    let mut app = test_app();
    assert_eq!(scope_edge(&app), TraversalEdgeBehavior::ClosedLoop);

    // A standard sheet is not a route: even the Bevy-extension setter
    // publishes no traversal policy.
    let standard = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .title("Standard")
            .traversal_edge_behavior(TraversalEdgeBehavior::Stop)
            .spawn(parent, theme)
    });
    assert!(
        carrier(&app, standard).is_none(),
        "standard sheets publish no route traversal policy"
    );
    assert_eq!(scope_edge(&app), TraversalEdgeBehavior::ClosedLoop);

    // Modal sheet default: `showModalBottomSheet` has no
    // `traversalEdgeBehavior` parameter (`bottom_sheet.dart:1286-1333`),
    // so the route inherits `Navigator.routeTraversalEdgeBehavior`
    // (`routes.dart:1120-1134`), default `parentScope`
    // (`navigator.dart:1278,1606`).
    let modal_default = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Default")
            .spawn(parent, theme)
    });
    assert_eq!(
        carrier(&app, modal_default),
        Some(TraversalEdgeBehavior::ParentScope),
        "modal sheet routes default to Flutter's parentScope route policy"
    );
    assert_eq!(scope_edge(&app), TraversalEdgeBehavior::ParentScope);

    // Dialog default is Flutter's `closedLoop` (`dialog.dart:1551-1553,
    // 1665`), and it stacks above the underlying modal sheet.
    let dialog_default = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Dialog").spawn(parent, theme)
    });
    assert_eq!(
        carrier(&app, dialog_default),
        Some(TraversalEdgeBehavior::ClosedLoop),
        "dialog routes default to Flutter's closedLoop policy"
    );
    assert_eq!(
        scope_edge(&app),
        TraversalEdgeBehavior::ClosedLoop,
        "the top dialog route wins over the underlying sheet"
    );
    app.world_mut().trigger(Md3Dismissed {
        entity: dialog_default,
        reason: DismissReason::OutsideClick,
    });
    app.update();
    assert!(carrier(&app, dialog_default).is_none());
    assert_eq!(
        scope_edge(&app),
        TraversalEdgeBehavior::ParentScope,
        "dismissing the dialog restores the sheet route's parentScope"
    );

    // The sheet builder setter is supported as a Bevy extension and wins
    // over the route default while the modal sheet is open.
    let modal_override = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Override")
            .traversal_edge_behavior(TraversalEdgeBehavior::Stop)
            .spawn(parent, theme)
    });
    assert_eq!(
        carrier(&app, modal_override),
        Some(TraversalEdgeBehavior::Stop)
    );
    assert_eq!(scope_edge(&app), TraversalEdgeBehavior::Stop);
    app.world_mut().trigger(Md3Dismissed {
        entity: modal_override,
        reason: DismissReason::Swipe,
    });
    app.update();
    assert!(carrier(&app, modal_override).is_none());
    assert_eq!(
        scope_edge(&app),
        TraversalEdgeBehavior::ParentScope,
        "dismissing the override restores the underlying sheet route default"
    );

    app.world_mut().trigger(Md3Dismissed {
        entity: modal_default,
        reason: DismissReason::Programmatic,
    });
    app.update();
    assert!(carrier(&app, modal_default).is_none());
    assert_eq!(
        scope_edge(&app),
        TraversalEdgeBehavior::ClosedLoop,
        "the last route ending restores the base focus scope default"
    );

    // A modal sheet spawned hidden publishes no carrier until it opens,
    // then restores its resolved `parentScope` policy.
    let hidden = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .detent(Md3SheetDetent::Hidden)
            .title("Hidden")
            .spawn(parent, theme)
    });
    assert!(carrier(&app, hidden).is_none());
    assert_eq!(scope_edge(&app), TraversalEdgeBehavior::ClosedLoop);
    {
        let mut commands = app.world_mut().commands();
        open_sheet(&mut commands, hidden);
    }
    app.update();
    app.update();
    assert_eq!(
        carrier(&app, hidden),
        Some(TraversalEdgeBehavior::ParentScope),
        "opening the modal sheet restores its resolved route policy"
    );
    assert_eq!(scope_edge(&app), TraversalEdgeBehavior::ParentScope);
    app.world_mut().trigger(Md3Dismissed {
        entity: hidden,
        reason: DismissReason::Action,
    });
    app.update();
    assert!(carrier(&app, hidden).is_none());
    assert_eq!(scope_edge(&app), TraversalEdgeBehavior::ClosedLoop);
}

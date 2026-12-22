//! md-surfaces WP-30-1 acceptance tests (F40, F41, ADAPT-30, ADAPT-31).
//!
//! * F40: modal bottom/side sheets are in-flow children of the route's
//!   `DisplayFeatureSubScreen` wrapper, so the wrapper's sub-screen padding
//!   bounds their real Taffy layout box instead of an absolute child
//!   ignoring the padding.
//! * F41: the route wrapper ignores picking (`Pickable::IGNORE`) so an
//!   empty barrier hit falls through to the scrim; a bubbled click on the
//!   wrapper is still accepted as an outside click.
//! * ADAPT-30: non-pixel author padding keeps the safe-area inset through
//!   the synthetic padding delta layer while the owner's `Node.padding`
//!   stays verbatim.
//! * ADAPT-31: the dialog and sheet surfaces publish a consumed child
//!   media query so nested `SafeAreaNode` content does not double-pad.

use super::common::{
    assert_close, children_of, current_theme, hit_data, observe_dismissed, pointer, scrim_for,
    spawn_ui_frame, test_app, test_app_with_ui,
};

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::Node;
use bevy::ui::{ComputedNode, UiGlobalTransform, UiRect, Val};
use bevy_ui_foundation::{MediaQueryDataComponent, PaddingDeltaLayer, SafeAreaNode};

use bevy_ui_material::components::containment::surfaces::Md3DialogInsetPadding;
use bevy_ui_material::components::containment::{
    Md3BottomSheet, Md3Dialog, Md3DialogState, Md3SheetSizing, Md3SideSheet,
};
use bevy_ui_material::core::events::DismissReason;
use bevy_ui_material::core::layout::Md3EdgeInsets;
use bevy_ui_material::foundations::breakpoints::SafeAreaInsets;
use bevy_ui_material::foundations::safe_area_sync::Md3SafeAreaPolicy;
use bevy_ui_material::{
    DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect, Md3ViewportContext,
};
use std::time::Duration;

const fn vertical_hinge() -> DisplayFeature {
    DisplayFeature::new(
        DisplayRect::new(790.0, 0.0, 810.0, 800.0),
        DisplayFeatureType::Hinge,
        DisplayFeatureState::Unknown,
    )
}

fn laid_out_rect(app: &bevy::app::App, entity: Entity) -> bevy::math::Rect {
    let entity_ref = app.world().entity(entity);
    let computed = entity_ref.get::<ComputedNode>().expect("computed node");
    let inverse = computed.inverse_scale_factor;
    let centre = entity_ref
        .get::<UiGlobalTransform>()
        .expect("global transform")
        .translation
        * inverse;
    bevy::math::Rect::from_center_size(centre, computed.size() * inverse)
}

#[test]
fn route_wrapper_ignores_picking_and_accepts_bubbled_barrier_click() {
    // F41: the full-view DisplayFeatureSubScreen wrapper must not shadow
    // the scrim in UI picking, and a click whose original target is the
    // legitimate barrier wrapper still dismisses the modal.
    let mut app = test_app();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Barrier").spawn(parent, theme)
    });
    let wrapper = app
        .world()
        .get::<ChildOf>(dialog)
        .expect("dialog route wrapper parent")
        .parent();
    let scrim = scrim_for(&mut app, dialog);
    assert_eq!(
        app.world().get::<Pickable>(wrapper),
        Some(&Pickable::IGNORE),
        "the route wrapper is transparent to picking"
    );
    let scrim_pickable = app.world().get::<Pickable>(scrim).expect("scrim pickable");
    assert!(scrim_pickable.should_block_lower && scrim_pickable.is_hoverable);

    let dismissals = observe_dismissed(&mut app, dialog);
    app.world_mut().trigger(PointerClick {
        entity: wrapper,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    app.update();
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open
    );
    assert_eq!(
        super::dismiss_log(&dismissals),
        vec![DismissReason::OutsideClick]
    );
}

#[test]
fn modal_sheets_are_bounded_by_the_display_feature_sub_screen_layout() {
    // F40 real Taffy layout: with a 1600 dp wide vertical hinge and a
    // right-pane anchor, the wrapper pads 810 dp left; the in-flow modal
    // bottom/side sheets resolve inside the 790 dp sub-screen.
    let mut app = test_app_with_ui();
    app.world_mut().insert_resource(
        Md3ViewportContext::new(1600.0, 800.0).with_display_features(vec![vertical_hinge()]),
    );
    let theme = current_theme(&app);
    let root = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(1600.0),
            height: Val::Px(800.0),
            ..Node::default()
        })
        .id();
    let mut bottom = Entity::PLACEHOLDER;
    let mut leading = Entity::PLACEHOLDER;
    let mut trailing = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands.entity(root).with_children(|parent| {
            bottom = Md3BottomSheet::new()
                .modal()
                .sizing(Md3SheetSizing::Fraction(0.5))
                .title("Bottom")
                .anchor_point(Vec2::new(1200.0, 400.0))
                .spawn(parent, &theme);
            // Side sheets have no route anchor; the LTR fallback picks
            // the left sub-screen (0..790), so the trailing sheet's right
            // edge must stop at the hinge, not the 1600 dp view edge.
            leading = Md3SideSheet::new().modal().leading().spawn(parent, &theme);
            trailing = Md3SideSheet::new().modal().trailing().spawn(parent, &theme);
        });
    }
    app.world_mut().flush();
    for _ in 0..4 {
        app.update();
    }

    let wrapper = app
        .world()
        .get::<ChildOf>(bottom)
        .expect("bottom sheet route wrapper parent")
        .parent();
    assert_eq!(
        app.world()
            .get::<Node>(wrapper)
            .expect("wrapper node")
            .padding
            .left,
        Val::Px(810.0)
    );
    assert_eq!(
        app.world().get::<Pickable>(wrapper),
        Some(&Pickable::IGNORE),
        "sheet route wrappers are transparent to picking as well"
    );
    // The 640 dp capped sheet centres in the 790 dp sub-screen
    // (`Align(alignment: Alignment.bottomCenter)`), so it starts 75 dp in:
    // 810 + (790 - 640) / 2 = 885. It used to stick to the sub-screen's
    // leading edge; Flutter centres a sheet narrower than its parent.
    assert_sheet_geometry(&app, bottom, 885.0, 640.0, 400.0);
    assert_sheet_geometry(&app, leading, 0.0, 304.0, 800.0);
    // Trailing side sheet docks to the right edge of the left sub-screen
    // (790), not the full 1600 dp window or its hinge gap.
    let trailing_rect = laid_out_rect(&app, trailing);
    assert_close(trailing_rect.max.x, 790.0, 1.5, "trailing right edge");
    assert_close(trailing_rect.width(), 304.0, 1.5, "trailing width");
    assert_close(trailing_rect.min.x, 486.0, 1.5, "trailing left edge");
    let bottom_rect = laid_out_rect(&app, bottom);
    assert_close(bottom_rect.max.y, 800.0, 1.5, "bottom docks to the edge");
    assert_close(
        bottom_rect.height(),
        400.0,
        1.5,
        "collapsed fraction of the sub-screen",
    );
    assert!(bottom_rect.max.x <= 1600.0 + 1.5);
}

fn assert_sheet_geometry(app: &bevy::app::App, sheet: Entity, min_x: f32, width: f32, height: f32) {
    let rect = laid_out_rect(app, sheet);
    assert_close(rect.min.x, min_x, 1.5, "sheet starts in the sub-screen");
    assert_close(rect.width(), width, 1.5, "sheet width");
    assert_close(rect.height(), height, 1.5, "sheet height");
}

#[test]
fn md3_safe_area_policy_keeps_non_pixel_padding_inset_in_layout() {
    // ADAPT-30: a Percent padding owner with a maintained safe-area edge
    // keeps the percent basis and folds the 20 dp inset through the delta
    // layer, so the child lands at 20 % (40) + 20 = 60? Parent width 200,
    // top padding 10 % of width = 20, plus inset 20 = 40.
    let mut app = test_app_with_ui();
    app.world_mut().insert_resource(
        Md3ViewportContext::new(200.0, 100.0)
            .with_safe_area(SafeAreaInsets::new(20.0, 0.0, 0.0, 0.0)),
    );
    let root = app
        .world_mut()
        .spawn(Node {
            width: Val::Px(200.0),
            height: Val::Px(100.0),
            ..Node::default()
        })
        .id();
    let owner = app
        .world_mut()
        .spawn((
            ChildOf(root),
            Md3SafeAreaPolicy::new().maintain_top(true),
            Node {
                width: Val::Px(200.0),
                height: Val::Px(100.0),
                padding: UiRect::new(Val::ZERO, Val::ZERO, Val::Percent(10.0), Val::ZERO),
                ..Node::default()
            },
        ))
        .id();
    let child = app
        .world_mut()
        .spawn((
            ChildOf(owner),
            Node {
                width: Val::Px(20.0),
                height: Val::Px(20.0),
                ..Node::default()
            },
        ))
        .id();
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(
        app.world()
            .get::<Node>(owner)
            .expect("owner node")
            .padding
            .top,
        Val::Percent(10.0)
    );
    let layer = children_of(&app, owner)[0];
    assert!(app.world().get::<PaddingDeltaLayer>(layer).is_some());
    assert_eq!(
        app.world()
            .get::<Node>(layer)
            .expect("layer node")
            .padding
            .top,
        Val::Px(20.0)
    );
    assert_close(
        laid_out_rect(&app, child).min.y,
        40.0,
        1.5,
        "percent 20 + inset 20",
    );
}

#[test]
fn dialog_route_consumes_safe_area_and_view_insets_for_content() {
    // ADAPT-31: the dialog surface publishes the child query after the
    // route SafeArea/removeViewInsets consumption, so a nested
    // SafeAreaNode adds no system insets a second time.
    let mut app = test_app();
    app.world_mut().insert_resource(
        Md3ViewportContext::new(1600.0, 800.0)
            .with_view_padding(SafeAreaInsets::new(47.0, 10.0, 34.0, 10.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0)),
    );
    let mut safe_child = Entity::PLACEHOLDER;
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Consumed")
            .spawn_with_content(parent, theme, |content, _dialog| {
                safe_child = content.spawn((SafeAreaNode::new(), Node::default())).id();
            })
    });
    for _ in 0..4 {
        app.update();
    }
    let surface_media = app
        .world()
        .get::<MediaQueryDataComponent>(dialog)
        .expect("dialog surface publishes consumed child media query");
    assert!(surface_media.0.padding().is_zero());
    assert!(surface_media.0.view_padding.is_zero());
    assert!(surface_media.0.view_insets.is_zero());
    assert_eq!(surface_media.0.size, Vec2::new(1600.0, 800.0));

    let safe_node = app
        .world()
        .get::<Node>(safe_child)
        .expect("nested safe area node");
    assert_eq!(
        safe_node.padding,
        UiRect::ZERO,
        "nested SafeAreaNode does not double-apply consumed insets"
    );
    let inset = app
        .world()
        .get::<Md3DialogInsetPadding>(dialog)
        .expect("dialog inset state");
    assert_eq!(
        inset.target,
        Md3EdgeInsets::new(71.0, 50.0, 324.0, 50.0),
        "base 24/40 + child padding 47/10/0/10 + viewInsets 300 bottom"
    );
}

#[test]
fn sheet_route_consumes_top_and_policy_edges_for_content() {
    // ADAPT-31: a default modal sheet removes top padding from its child
    // media query (Flutter `removePadding(removeTop: true)`), and
    // `useSafeArea(true)` additionally removes the bottom edge consumed
    // by the sheet's Md3SafeAreaPolicy while the policy still folds the
    // ambient wrapper inset once.
    let mut app = test_app();
    app.world_mut().insert_resource(
        Md3ViewportContext::new(1600.0, 800.0)
            .with_view_padding(SafeAreaInsets::new(47.0, 10.0, 34.0, 10.0))
            .with_display_features(vec![vertical_hinge()]),
    );
    let mut safe_child = Entity::PLACEHOLDER;
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .title("Default")
            .anchor_point(Vec2::new(1200.0, 400.0))
            .spawn_with_content(parent, theme, |content, _sheet| {
                safe_child = content.spawn((SafeAreaNode::new(), Node::default())).id();
            })
    });
    for _ in 0..4 {
        app.update();
    }
    let sheet_media = app
        .world()
        .get::<MediaQueryDataComponent>(sheet)
        .expect("sheet publishes consumed child media query");
    assert_eq!(sheet_media.0.padding().top, 0.0);
    assert_eq!(sheet_media.0.padding().right, 10.0);
    assert_eq!(sheet_media.0.padding().bottom, 34.0);
    assert_eq!(sheet_media.0.padding().left, 0.0);
    let safe_node = app
        .world()
        .get::<Node>(safe_child)
        .expect("nested safe area node");
    assert_eq!(safe_node.padding.top, Val::ZERO);
    assert_eq!(safe_node.padding.right, Val::Px(10.0));
    assert_eq!(safe_node.padding.bottom, Val::Px(34.0));
    assert_eq!(safe_node.padding.left, Val::ZERO);

    let safe_sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .use_safe_area(true)
            .title("Safe")
            .anchor_point(Vec2::new(1200.0, 400.0))
            .spawn(parent, theme)
    });
    for _ in 0..4 {
        app.update();
    }
    let safe_media = app
        .world()
        .get::<MediaQueryDataComponent>(safe_sheet)
        .expect("safe sheet publishes consumed child media query");
    assert_eq!(safe_media.0.padding().top, 0.0);
    assert_eq!(safe_media.0.padding().bottom, 0.0);
    assert_eq!(safe_media.0.padding().right, 10.0);
    assert_eq!(
        app.world()
            .get::<Node>(safe_sheet)
            .expect("sheet node")
            .padding
            .bottom,
        Val::Px(46.0),
        "base 12 + wrapper bottom safe area 34 folded once"
    );
}

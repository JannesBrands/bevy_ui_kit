use super::common::{children_of, close_enough, scrim_for, spawn_tree, test_app, tick_n};

use bevy::app::App;
use std::time::Duration;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::picking::Pickable;

use bevy::ui::{BorderRadius, Display, Node, PositionType, UiRect, Val};

use bevy_ui_material::components::containment::{
    BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP, BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP,
    BOTTOM_SHEET_TOP_RADIUS_DP, Md3BottomSheet, Md3ModalScrim, Md3SheetDetent, Md3SheetDragHandle,
    Md3SheetKind, Md3SheetMode, Md3SheetState, Md3SideSheet, SIDE_SHEET_MODAL_RADIUS_DP,
};

use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};
use bevy_ui_material::core::events::{Activate, DismissReason, Md3Dismissed};

use bevy_ui_material::foundation::display::BaseBackgroundColor;
use bevy_ui_material::{Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeElevation, ThemeShape};

/// Last dismissal reason observed on a sheet.
#[derive(Resource, Default)]
struct LastDismissReason(Option<DismissReason>);

/// Returns `true` when at least one entity carries `C`.
fn has_component<C: Component>(app: &mut App) -> bool {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<C>>();
    let world = &*world;
    query.iter(world).next().is_some()
}

/// Ports `Material3 - BottomSheet uses fallback values` from
/// `test/bottom_sheet_test.dart`.
#[test]
fn bottom_sheet_defaults_match_flutter() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut sheet = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        sheet = Md3BottomSheet::new().spawn(parent, &theme);
    });

    let state = *app
        .world()
        .get::<Md3SheetState>(sheet)
        .expect("sheet state");
    assert_eq!(state.kind, Md3SheetKind::Bottom);
    assert_eq!(state.mode, Md3SheetMode::Standard);
    assert_eq!(state.detent, Md3SheetDetent::Collapsed);

    let node = app.world().get::<Node>(sheet).expect("sheet node");
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.left, Val::ZERO);
    assert_eq!(node.right, Val::ZERO);
    assert_eq!(node.bottom, Val::ZERO);
    // Flutter's BottomSheet wraps its content; the crate's default is
    // content-sized too (the 50 % detent is the explicit Fraction extension).
    assert_eq!(node.height, Val::Auto);
    assert_eq!(node.max_height, Val::Auto);

    let shape = app.world().get::<ThemeShape>(sheet).expect("sheet shape");
    assert!(close_enough(
        shape.0.top_left,
        BOTTOM_SHEET_TOP_RADIUS_DP,
        1e-3
    ));
    assert!(close_enough(
        shape.0.top_right,
        BOTTOM_SHEET_TOP_RADIUS_DP,
        1e-3
    ));
    assert!(close_enough(shape.0.bottom_right, 0.0, 1e-3));
    assert!(close_enough(shape.0.bottom_left, 0.0, 1e-3));
    // Bottom sheets are tonal-only in M3 and carry no elevation/shadow.
    assert!(app.world().get::<ThemeElevation>(sheet).is_none());
    assert!(app.world().get::<bevy::ui::BoxShadow>(sheet).is_none());

    let a11y = app.world().get::<Md3A11yMeta>(sheet).expect("sheet a11y");
    assert_eq!(a11y.role, Md3A11yRole::Generic);
    assert_eq!(a11y.label.as_deref(), Some("Bottom sheet"));
    assert!(!has_component::<Md3ModalScrim>(&mut app));
}

/// Ports `Material3 - Modal BottomSheet with drag handle has semantics` from
/// `test/bottom_sheet_test.dart`, covering the 32 x 4 dp handle geometry.
#[test]
fn bottom_sheet_drag_handle_matches_flutter() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let mut sheet = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        // WP-6 (N-30): the handle is opt-in (Flutter default off).
        sheet = Md3BottomSheet::new()
            .drag_handle(true)
            .spawn(parent, &theme);
    });

    // The pill sits inside the 48 dp button wrapper (WP-6).
    let wrapper = children_of(&app, sheet)[0];
    assert_eq!(
        app.world()
            .get::<Node>(wrapper)
            .expect("wrapper node")
            .height,
        Val::Px(48.0)
    );
    let handle = children_of(&app, wrapper)[0];
    assert!(app.world().get::<Md3SheetDragHandle>(handle).is_some());
    let node = app.world().get::<Node>(handle).expect("handle node");
    assert_eq!(node.width, Val::Px(BOTTOM_SHEET_DRAG_HANDLE_WIDTH_DP));
    assert_eq!(node.height, Val::Px(BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP));
    assert_eq!(
        node.border_radius,
        BorderRadius::all(Val::Px(BOTTOM_SHEET_DRAG_HANDLE_HEIGHT_DP / 2.0))
    );
    assert_eq!(node.margin, UiRect::ZERO);
    // The sheet enters at opacity 0, so the rendered colour is dimmed on the
    // spawn frame; assert the authored base colour that the opacity layer
    // captured.
    assert_eq!(
        app.world()
            .get::<BaseBackgroundColor>(handle)
            .map(|color| color.0),
        Some(scheme.color(SemanticToken::OnSurfaceVariant))
    );
    assert_eq!(app.world().get::<Pickable>(handle), Some(&Pickable::IGNORE));
}

/// Ports `Tapping outside a modal BottomSheet should dismiss it by default`
/// from `test/bottom_sheet_test.dart`.
#[test]
fn bottom_sheet_scrim_dismisses_modal() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut sheet = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        sheet = Md3BottomSheet::new().modal().spawn(parent, &theme);
    });
    app.init_resource::<LastDismissReason>();
    app.world_mut().entity_mut(sheet).observe(
        |event: On<Md3Dismissed>, mut last: ResMut<LastDismissReason>| {
            last.0 = Some(event.reason);
        },
    );

    let scrim = scrim_for(&mut app, sheet);
    app.world_mut().trigger(Activate { entity: scrim });
    app.update();

    let state = *app
        .world()
        .get::<Md3SheetState>(sheet)
        .expect("sheet state");
    assert_eq!(state.detent, Md3SheetDetent::Hidden);
    assert_eq!(
        app.world().resource::<LastDismissReason>().0,
        Some(DismissReason::OutsideClick)
    );
    tick_n(&mut app, Duration::from_millis(100), 4);
    assert_eq!(
        app.world().get::<Node>(sheet).expect("sheet node").display,
        Display::None
    );
}

/// Ports `Material3 - BottomSheet uses fallback values` from
/// `test/bottom_sheet_test.dart`, where the sheet is `surfaceContainerLow`.
#[test]
fn bottom_sheet_flutter_surface_container_low() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let scheme = theme.color_scheme();
    let mut sheet = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        sheet = Md3BottomSheet::new().spawn(parent, &theme);
    });

    assert_eq!(
        app.world().get::<ThemeBackgroundColor>(sheet),
        Some(&ThemeBackgroundColor::new(
            SemanticToken::SurfaceContainerLow
        ))
    );
    assert_eq!(
        app.world()
            .get::<BaseBackgroundColor>(sheet)
            .map(|color| color.0),
        Some(scheme.color(SemanticToken::SurfaceContainerLow)),
        "the sheet authors the M3 surface-container-low fill before the enter fade"
    );
}

/// Ports `Material3 - Default constraints are max width 640` from
/// `test/bottom_sheet_test.dart`.
#[test]
fn bottom_sheet_flutter_max_width_is_640() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut sheet = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        sheet = Md3BottomSheet::new().spawn(parent, &theme);
    });

    let node = app.world().get::<Node>(sheet).expect("sheet node");
    assert_eq!(node.max_width, Val::Px(640.0));
}

/// Ports the M3 `Drawer` geometry from `test/drawer_test.dart`, mirrored by
/// `Md3SideSheet`: RTL flips the docked edge and the modal interior corners
/// keep their 16 dp radius.
#[test]
fn side_sheet_rtl_mirrors_like_flutter_drawer() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut sheet = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        sheet = Md3SideSheet::new().modal().rtl(true).spawn(parent, &theme);
    });

    let node = app.world().get::<Node>(sheet).expect("sheet node");
    assert_eq!(node.left, Val::Auto);
    assert_eq!(node.right, Val::ZERO);
    assert_eq!(node.width, Val::Px(304.0));
    assert_eq!(node.top, Val::ZERO);
    assert_eq!(node.bottom, Val::ZERO);

    let shape = app.world().get::<ThemeShape>(sheet).expect("sheet shape");
    assert!(close_enough(
        shape.0.top_left,
        SIDE_SHEET_MODAL_RADIUS_DP,
        1e-3
    ));
    assert!(close_enough(shape.0.top_right, 0.0, 1e-3));
    assert!(close_enough(shape.0.bottom_right, 0.0, 1e-3));
    assert!(close_enough(
        shape.0.bottom_left,
        SIDE_SHEET_MODAL_RADIUS_DP,
        1e-3
    ));

    let state = *app
        .world()
        .get::<Md3SheetState>(sheet)
        .expect("sheet state");
    assert_eq!(state.kind, Md3SheetKind::Side);
    assert_eq!(state.mode, Md3SheetMode::Modal);
    assert_eq!(state.detent, Md3SheetDetent::Expanded);
}

/// Ports the modal `Drawer` scrim dismissal from `test/drawer_test.dart`.
#[test]
fn side_sheet_scrim_dismisses_modal() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut sheet = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        sheet = Md3SideSheet::new().modal().spawn(parent, &theme);
    });

    let scrim = scrim_for(&mut app, sheet);
    app.world_mut().trigger(Activate { entity: scrim });
    app.update();

    let state = *app
        .world()
        .get::<Md3SheetState>(sheet)
        .expect("sheet state");
    assert_eq!(state.detent, Md3SheetDetent::Hidden);
    tick_n(&mut app, Duration::from_millis(100), 4);
    assert_eq!(
        app.world().get::<Node>(sheet).expect("sheet node").display,
        Display::None
    );
}

/// Ports the M3 `Drawer` default width (`_kWidth = 304.0`) from
/// `test/drawer_test.dart`.
#[test]
fn side_sheet_flutter_width_is_304() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut sheet = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        sheet = Md3SideSheet::new().spawn(parent, &theme);
    });

    let node = app.world().get::<Node>(sheet).expect("sheet node");
    assert_eq!(node.width, Val::Px(304.0));
}

/// Ports the M3 `Drawer` shape from `test/drawer_test.dart`: both modal and
/// standard drawers round the interior edge with 16 dp.
#[test]
fn side_sheet_standard_flutter_rounded_corners() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut sheet = Entity::PLACEHOLDER;
    let _root = spawn_tree(&mut app, |parent| {
        sheet = Md3SideSheet::new().spawn(parent, &theme);
    });

    let shape = app.world().get::<ThemeShape>(sheet).expect("sheet shape");
    assert!(close_enough(shape.0.top_left, 0.0, 1e-3));
    assert!(
        close_enough(shape.0.top_right, 16.0, 1e-3),
        "Flutter Drawer rounds the interior edge even when non-modal"
    );
}

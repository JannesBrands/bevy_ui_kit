//! md-adaptive-responsive WP-29-1 acceptance tests (ADAPT-12/28/29).
//!
//! * ADAPT-29: dialog and sheet routes sit under the Foundation
//!   `DisplayFeatureSubScreen` wrapper, whose padding places the route
//!   content in the selected sub-screen and whose published child
//!   `MediaQueryDataComponent` carries the `remove_display_features`
//!   reduction that feeds the dialog/sheet safe-area insets. Without an
//!   explicit anchor the wrapper follows the theme direction (LTR
//!   top-left, RTL top-right); a runtime theme flip repads in place.

use super::common::{current_theme, spawn_ui_frame, test_app};

use bevy::ecs::hierarchy::ChildOf;
use bevy::math::Vec2;
use bevy::prelude::Node;
use bevy::ui::Val;
use bevy_ui_foundation::{
    DisplayFeatureSubScreenNode, MediaQueryDataComponent, TextDirection, UiDirectionality,
};

use bevy_ui_material::components::containment::surfaces::Md3DialogInsetPadding;
use bevy_ui_material::components::containment::{Md3BottomSheet, Md3Dialog};
use bevy_ui_material::core::layout::Md3EdgeInsets;
use bevy_ui_material::foundations::breakpoints::SafeAreaInsets;
use bevy_ui_material::foundations::theme::LayoutDirection;
use bevy_ui_material::{
    DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect, Md3Theme,
    Md3ViewportContext,
};

const fn vertical_hinge() -> DisplayFeature {
    DisplayFeature::new(
        DisplayRect::new(790.0, 0.0, 810.0, 800.0),
        DisplayFeatureType::Hinge,
        DisplayFeatureState::Unknown,
    )
}

fn wrapper_of(
    app: &bevy::app::App,
    surface: bevy::ecs::entity::Entity,
) -> bevy::ecs::entity::Entity {
    app.world()
        .get::<ChildOf>(surface)
        .expect("route surface has a wrapper parent")
        .parent()
}

#[test]
fn dialog_route_follows_theme_direction_and_repads_on_runtime_flip() {
    let mut app = test_app();
    app.world_mut().insert_resource(
        Md3ViewportContext::new(1600.0, 800.0).with_display_features(vec![vertical_hinge()]),
    );
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new().title("Fallback").spawn(parent, theme)
    });
    let wrapper = wrapper_of(&app, dialog);
    let route = app
        .world()
        .get::<DisplayFeatureSubScreenNode>(wrapper)
        .expect("DisplayFeatureSubScreenNode");
    assert_eq!(route.direction, Some(TextDirection::Ltr));
    assert_eq!(
        app.world()
            .get::<UiDirectionality>(wrapper)
            .map(|d| d.direction),
        Some(TextDirection::Ltr)
    );
    assert_eq!(
        app.world().get::<Node>(wrapper).map(|node| node.padding),
        Some(bevy::ui::UiRect::new(
            Val::ZERO,
            Val::Px(810.0),
            Val::ZERO,
            Val::ZERO
        )),
        "LTR fallback picks the top-left sub-screen (right pad 810)"
    );

    // Runtime theme flip: the wrapper repads in place to the top-right
    // sub-screen without respawning the dialog.
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    app.update();
    assert!(
        app.world().get::<ChildOf>(dialog).map(ChildOf::parent) == Some(wrapper),
        "wrapper entity survives the direction flip"
    );
    let route = app
        .world()
        .get::<DisplayFeatureSubScreenNode>(wrapper)
        .expect("DisplayFeatureSubScreenNode");
    assert_eq!(route.last_direction, Some(TextDirection::Rtl));
    assert_eq!(
        app.world()
            .get::<UiDirectionality>(wrapper)
            .map(|d| d.direction),
        Some(TextDirection::Rtl)
    );
    assert_eq!(
        app.world().get::<Node>(wrapper).map(|node| node.padding),
        Some(bevy::ui::UiRect::new(
            Val::Px(810.0),
            Val::ZERO,
            Val::ZERO,
            Val::ZERO
        )),
        "RTL fallback picks the top-right sub-screen (left pad 810)"
    );
}

#[test]
fn dialog_route_publishes_reduced_child_media_query_for_insets() {
    let mut app = test_app();
    app.world_mut().insert_resource(
        Md3ViewportContext::new(1600.0, 800.0)
            .with_safe_area(SafeAreaInsets::new(47.0, 10.0, 34.0, 10.0))
            .with_display_features(vec![vertical_hinge()]),
    );
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .title("Right")
            .anchor_point(Vec2::new(1200.0, 400.0))
            .spawn(parent, theme)
    });
    let wrapper = wrapper_of(&app, dialog);
    let child = app
        .world()
        .get::<MediaQueryDataComponent>(wrapper)
        .expect("published child media query");
    assert_eq!(child.0.size, Vec2::new(1600.0, 800.0));
    assert!(child.0.display_features.is_empty());
    // Right sub-screen cuts the left edge's safe-area padding to zero.
    assert_eq!(child.0.padding().left, 0.0);
    assert_eq!(child.0.padding().top, 47.0);
    assert_eq!(child.0.padding().right, 10.0);
    assert_eq!(child.0.padding().bottom, 34.0);

    let inset = app
        .world()
        .get::<Md3DialogInsetPadding>(dialog)
        .expect("dialog inset padding");
    assert_eq!(
        inset.target,
        Md3EdgeInsets::new(71.0, 50.0, 58.0, 40.0),
        "base (24/40/24/40) + reduced child padding (47/10/34/0)"
    );
}

#[test]
fn sheet_route_reduced_media_query_feeds_the_safe_area_policy() {
    let mut app = test_app();
    // Horizontal half-opened fold splits the view into top/bottom
    // sub-screens at y=400; the top anchor selects the top pane and the
    // wrapper's bottom padding avoids the cut.
    let fold = DisplayFeature::new(
        DisplayRect::new(0.0, 400.0, 800.0, 400.0),
        DisplayFeatureType::Fold,
        DisplayFeatureState::PostureHalfOpened,
    );
    app.world_mut().insert_resource(
        Md3ViewportContext::new(800.0, 800.0)
            .with_safe_area(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0))
            .with_display_features(vec![fold]),
    );
    let sheet = spawn_ui_frame(&mut app, |parent, theme| {
        Md3BottomSheet::new()
            .modal()
            .use_safe_area(true)
            .anchor_point(Vec2::new(400.0, 100.0))
            .title("Top")
            .spawn(parent, theme)
    });
    let wrapper = wrapper_of(&app, sheet);
    assert_eq!(
        app.world()
            .get::<Node>(wrapper)
            .map(|node| node.padding.bottom),
        Some(Val::Px(400.0)),
        "wrapper pads away the bottom sub-screen"
    );
    let child = app
        .world()
        .get::<MediaQueryDataComponent>(wrapper)
        .expect("published child media query");
    assert_eq!(
        child.0.padding().bottom,
        0.0,
        "bottom safe-area padding is cut by the avoided 400 dp band"
    );
    let node = app.world().get::<Node>(sheet).expect("sheet node");
    assert_eq!(
        node.padding.bottom,
        Val::Px(12.0),
        "the sheet safe-area policy folds the reduced child padding (no 34)"
    );

    // Sanity: the theme still holds the default LTR direction and the
    // wrapper captured it for the anchor-less fallback contract.
    let theme = current_theme(&app);
    assert_eq!(theme.direction, LayoutDirection::Ltr);
}

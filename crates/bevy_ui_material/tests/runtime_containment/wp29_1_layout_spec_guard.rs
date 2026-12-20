//! WP-29-1/F-12 acceptance tests: the `Md3LayoutSpec` apply guard keeps
//! runtime-owned `Node` fields (`display`, `padding`, `overflow`) intact
//! across spec updates while an explicit spec change still wins.
//!
//! Flutter's dialog/animation layer owns the surface visibility and
//! runtime layout overrides (`dialog.dart:267-269,285-300`); the spec
//! bridge must not rewrite `display` back to `Flex` or clobber a
//! runtime-adjusted padding/overflow on an unrelated spec write.

use super::common::{spawn_ui_frame, test_app};

use bevy::ui::{Display, Node, Overflow, UiRect, Val};

use bevy_ui_material::Md3Plugin;
use bevy_ui_material::components::containment::Md3Dialog;
use bevy_ui_material::core::layout::{Md3EdgeInsets, Md3LayoutSpec, Md3SizeMode};

const fn rect(top: f32, right: f32, bottom: f32, left: f32) -> UiRect {
    UiRect::new(Val::Px(left), Val::Px(right), Val::Px(top), Val::Px(bottom))
}

#[test]
fn layout_spec_apply_preserves_runtime_display_padding_and_overflow() {
    let mut app = test_app();
    assert!(app.is_plugin_added::<Md3Plugin>());
    let runtime_padding = rect(10.0, 20.0, 30.0, 40.0);
    let entity = app
        .world_mut()
        .spawn((
            Md3LayoutSpec::default(),
            Node {
                display: Display::None,
                padding: runtime_padding,
                overflow: Overflow::clip(),
                ..Node::default()
            },
        ))
        .id();
    app.update();
    let node = app.world().get::<Node>(entity).expect("node");
    assert_eq!(
        node.display,
        Display::None,
        "the apply never writes Node::display back to Flex"
    );
    assert_eq!(node.padding, runtime_padding, "runtime padding survives");
    assert_eq!(node.overflow, Overflow::clip(), "runtime overflow survives");

    // An unrelated spec update (gap only) keeps all three runtime fields.
    app.world_mut()
        .get_mut::<Md3LayoutSpec>(entity)
        .expect("spec")
        .gap_dp = 8.0;
    app.update();
    let node = app.world().get::<Node>(entity).expect("node");
    assert_eq!(node.display, Display::None);
    assert_eq!(node.padding, runtime_padding);
    assert_eq!(node.overflow, Overflow::clip());
    assert_eq!(node.row_gap, Val::Px(8.0), "the changed spec field applies");

    // An explicit spec padding change wins over the runtime padding, while
    // display and the still-unrelated runtime overflow stay protected.
    app.world_mut()
        .get_mut::<Md3LayoutSpec>(entity)
        .expect("spec")
        .padding = Md3EdgeInsets::all(5.0);
    app.update();
    let node = app.world().get::<Node>(entity).expect("node");
    assert_eq!(node.padding, rect(5.0, 5.0, 5.0, 5.0));
    assert_eq!(node.display, Display::None);
    assert_eq!(node.overflow, Overflow::clip());

    // An explicit spec overflow change likewise wins, display stays runtime.
    app.world_mut()
        .get_mut::<Md3LayoutSpec>(entity)
        .expect("spec")
        .overflow = bevy_ui_material::core::layout::Md3Overflow::ScrollY;
    app.update();
    let node = app.world().get::<Node>(entity).expect("node");
    assert_eq!(node.overflow, Overflow::scroll_y());
    assert_eq!(node.display, Display::None);

    // A runtime mutation after the last apply is preserved across another
    // unrelated spec update.
    let later_padding = rect(1.0, 2.0, 3.0, 4.0);
    {
        let mut node = app.world_mut().get_mut::<Node>(entity).expect("node");
        node.padding = later_padding;
        node.overflow = Overflow::visible();
    }
    app.world_mut()
        .get_mut::<Md3LayoutSpec>(entity)
        .expect("spec")
        .width = Md3SizeMode::Fixed(320.0);
    app.update();
    let node = app.world().get::<Node>(entity).expect("node");
    assert_eq!(node.width, Val::Px(320.0));
    assert_eq!(node.padding, later_padding);
    assert_eq!(node.overflow, Overflow::visible());
    assert_eq!(node.display, Display::None);
}

#[test]
fn closed_dialog_keeps_display_none_across_layout_spec_updates() {
    let mut app = test_app();
    let dialog = spawn_ui_frame(&mut app, |parent, theme| {
        Md3Dialog::new()
            .open(false)
            .title("Hidden")
            .spawn(parent, theme)
    });
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .get::<Node>(dialog)
            .expect("dialog node")
            .display,
        Display::None,
        "a dialog spawned closed stays Display::None after the layout bridge"
    );

    app.world_mut()
        .get_mut::<Md3LayoutSpec>(dialog)
        .expect("dialog spec")
        .width = Md3SizeMode::Fixed(320.0);
    app.update();
    let node = app.world().get::<Node>(dialog).expect("dialog node");
    assert_eq!(node.width, Val::Px(320.0), "spec width applies");
    assert_eq!(
        node.display,
        Display::None,
        "the spec update cannot make the hidden dialog visible"
    );
}

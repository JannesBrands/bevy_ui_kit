//! Toggle parity regressions: real-picking hover delivery, the 40 dp
//! radial reaction disc, switch thumb insets and the full-bleed
//! selected track fill (split from `checkbox_and_switch.rs` for the
//! line limit).

use super::common::{children_of, current_theme, interaction, root, test_app, tick};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::{Node, Vec2};
use bevy::ui::Val;

use bevy_ui_material::Md3RippleState;
use bevy_ui_material::components::selection::{Md3Checkbox, Md3RadioButton, Md3Switch};

/// Builds the real-picking harness (window, camera, mouse pointer) the
/// same way `runtime_navigation::tabs_touch` does: `PointerInputPlugin`
/// plus the window-event stores, so a `CursorMoved` message travels the
/// genuine `bevy_picking` backend instead of a hand-set
/// `PickingInteraction`.
fn picking_app() -> (App, Entity) {
    use bevy::picking::pointer::PointerId;
    use bevy::window::WindowEvent;

    let mut app = super::common::test_app_with_ui();
    app.add_message::<WindowEvent>();
    app.add_message::<bevy::window::CursorMoved>();
    app.add_plugins(bevy::picking::input::PointerInputPlugin);
    app.world_mut().spawn(PointerId::Mouse);
    let window = app
        .world_mut()
        .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow))
        .id();
    app.world_mut().spawn((
        bevy::camera::Camera::default(),
        bevy::camera::RenderTarget::Window(bevy::window::WindowRef::Primary),
        bevy::prelude::UiPickingCamera,
    ));
    (app, window)
}

/// Settles layout, moves the mouse to `entity`'s centre through the real
/// picking pipeline, and asserts the hover mirror lands on the root.
fn assert_mouse_hover_lands(app: &mut App, window: Entity, entity: Entity) {
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    use bevy::window::WindowEvent;

    let rect_of = |app: &App| {
        let world = app.world();
        let computed = world.get::<ComputedNode>(entity).expect("laid out");
        let size = computed.size() * computed.inverse_scale_factor();
        let centre = world
            .get::<UiGlobalTransform>(entity)
            .expect("global transform")
            .to_scale_angle_translation()
            .2
            * computed.inverse_scale_factor();
        (centre, size)
    };
    let (mut centre, mut size) = rect_of(app);
    for _ in 0..30 {
        app.update();
        let next = rect_of(app);
        if next == (centre, size) && size.x > 0.0 {
            break;
        }
        (centre, size) = next;
    }
    assert!(size.x > 0.0 && size.y > 0.0, "control laid out at {size:?}");

    let moved = bevy::window::CursorMoved {
        window,
        position: centre,
        delta: Some(Vec2::ZERO),
    };
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
        .write(WindowEvent::CursorMoved(moved.clone()));
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<bevy::window::CursorMoved>>()
        .write(moved);
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(
        app.world().entity(entity).get::<PickingInteraction>(),
        Some(&PickingInteraction::Hovered),
        "the picking backend hovers the toggle root at its centre"
    );
    assert!(
        interaction(app, entity).hovered,
        "the mirrored Md3InteractionState hovers the toggle root"
    );
    tick(app, Duration::from_millis(60));
    let ripple = app
        .world()
        .entity(entity)
        .get::<Md3RippleState>()
        .expect("toggle ripple state");
    assert!(
        (ripple.state_alpha - 0.08).abs() < 0.01,
        "the hover state layer settles at 8 %, got {}",
        ripple.state_alpha
    );
}

/// Hover over the centre of a checkbox (its indicator box) must reach the
/// root through the real picking pipeline: the indicator is hit-ignored,
/// so `PickingInteraction::Hovered` lands on the root instead of stopping
/// at the child (a replay showed pixel-identical rest/hover
/// pictures because the child took the hover).
#[test]
fn real_mouse_hover_reaches_checkbox_root_over_indicator() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_mouse_hover_lands(&mut app, window, checkbox);
}

/// Same real-picking hover for the radio ring/dot centre.
#[test]
fn real_mouse_hover_reaches_radio_root_over_ring() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let radio = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0).spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_mouse_hover_lands(&mut app, window, radio);
}

/// Same real-picking hover for the switch (pointer over thumb/track).
#[test]
fn real_mouse_hover_reaches_switch_root_over_track() {
    let (mut app, window) = picking_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_mouse_hover_lands(&mut app, window, switch);
}

/// Flutter seats both switch thumb centres on the track radius
/// (`_computeThumbPaintOffset`, `switch.dart:1716-1730`): the off thumb
/// (Ø16) starts 8 dp from the track edge and the on thumb (Ø24) starts
/// 24 dp from it. With the track 4 dp inside the 60 dp root the thumb
/// margins are 12 dp (off) and 28 dp (on).
#[test]
fn switch_thumb_insets_match_flutter_track_radius() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let off = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    let on = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let off_thumb = children_of(&app, off)[2];
    let on_thumb = children_of(&app, on)[2];
    assert_eq!(
        app.world()
            .get::<Node>(off_thumb)
            .expect("off thumb")
            .margin
            .left,
        Val::Px(12.0),
        "off thumb inset is track radius minus thumb radius (16 - 8) past the 4 dp track offset"
    );
    assert_eq!(
        app.world()
            .get::<Node>(on_thumb)
            .expect("on thumb")
            .margin
            .left,
        Val::Px(28.0),
        "on thumb inset is track width minus track radius minus thumb radius (52 - 16 - 12) past the track offset"
    );
}

/// The selected switch outline is transparent, so the track node must
/// take zero border width: Bevy fills the background only inside the
/// border box, and Flutter fills the whole 52x32 `RRect`
/// (`_paintTrackWith`, `switch.dart:1732-1767`). The unselected track
/// keeps its 2 dp outline (the stroke covers the ring Flutter paints
/// over the fill).
#[test]
fn switch_selected_track_fills_full_track_without_border() {
    use bevy::ui::UiRect;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let off = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    let on = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let off_track = children_of(&app, off)[0];
    let on_track = children_of(&app, on)[0];
    for (label, track) in [("off", off_track), ("on", on_track)] {
        let node = app.world().get::<Node>(track).expect("track node");
        assert_eq!(node.width, Val::Px(52.0), "{label} track width");
        assert_eq!(node.height, Val::Px(32.0), "{label} track height");
    }
    assert_eq!(
        app.world().get::<Node>(on_track).expect("on track").border,
        UiRect::ZERO,
        "selected track: transparent outline takes no border width, full-bleed fill"
    );
    // The 2 dp outline lives on the outline sibling over the fill
    // (children: track, outline, thumb, disc).
    let off_outline = children_of(&app, off)[1];
    let on_outline = children_of(&app, on)[1];
    assert_eq!(
        app.world()
            .get::<Node>(off_outline)
            .expect("off outline")
            .border,
        UiRect::all(Val::Px(2.0)),
        "unselected track keeps the 2 dp outline"
    );
    // The selected outline keeps the constant 2 dp stroke width
    // (`trackOutlineWidth` is 2.0 in both states) with a transparent
    // colour, so it paints nothing over the full-bleed fill.
    assert_eq!(
        app.world()
            .get::<Node>(on_outline)
            .expect("on outline")
            .border,
        UiRect::all(Val::Px(2.0)),
        "selected outline keeps the constant 2 dp stroke width"
    );
    assert_eq!(
        app.world()
            .get::<bevy::ui::BorderColor>(on_outline)
            .expect("on outline colour"),
        &bevy::ui::BorderColor::all(bevy::color::Color::NONE),
        "selected outline colour is transparent"
    );
}

/// The filled disabled checkbox has a transparent outline: same pattern
/// as the switch track, so its indicator takes zero border width and the
/// fill spans the full 18 dp box instead of clipping to 14 dp.
#[test]
fn checkbox_disabled_filled_box_takes_no_border_width() {
    use bevy::ui::UiRect;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::checked()
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let indicator = children_of(&app, checkbox)[0];
    assert_eq!(
        app.world()
            .get::<Node>(indicator)
            .expect("indicator node")
            .border,
        UiRect::ZERO,
        "filled disabled box: transparent outline takes no border width"
    );
}

/// The switch disc floats over the track and the surface around
/// it, so it names the track as its ripple backdrop rect: the
/// shader then blends the hover ink over the track colour inside
/// the track rect instead of assuming the surface everywhere
/// (which tinted the selected primary track with a visible
/// off-colour circle). Checkbox/radio discs sit behind their
/// indicators over the plain surface and need no rect.
#[test]
fn switch_disc_names_track_as_ripple_backdrop_rect() {
    use bevy_ui_material::effects::ripple::{Md3RippleBackdropRect, Md3RipplePaintTarget};

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true).spawn(&mut commands, parent, &theme)
    };
    app.update();

    let track = children_of(&app, switch)[0];
    let disc = app
        .world()
        .entity(switch)
        .get::<Md3RipplePaintTarget>()
        .expect("switch paint target")
        .0;
    let backdrop = app
        .world()
        .entity(disc)
        .get::<Md3RippleBackdropRect>()
        .expect("disc backdrop rect");
    assert_eq!(
        backdrop.source, track,
        "the disc backdrop source is the switch track"
    );
}

/// All three toggles paint their hover/press reaction as Flutter's
/// Ø40 dp radial disc (`paintRadialReaction` at splash radius 20,
/// `toggleable.dart`): the root ripple carries 20 dp corner radii and
/// paints through a 40 dp disc child, not over the whole tap target.
#[test]
fn toggle_reaction_disc_is_40dp_paint_target() {
    use bevy::math::Vec4;
    use bevy_ui_material::effects::ripple::Md3RipplePaintTarget;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    let radio = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0).spawn(&mut commands, parent, &theme)
    };
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();

    for (label, entity) in [("checkbox", checkbox), ("radio", radio), ("switch", switch)] {
        let ripple = app
            .world()
            .entity(entity)
            .get::<Md3RippleState>()
            .unwrap_or_else(|| panic!("{label} ripple state"));
        assert_eq!(
            ripple.corner_radii_px,
            Vec4::splat(20.0),
            "{label}: ripple corner radii are the 20 dp reaction radius"
        );
        let disc = app
            .world()
            .entity(entity)
            .get::<Md3RipplePaintTarget>()
            .unwrap_or_else(|| panic!("{label} paint target"))
            .0;
        let disc_node = app
            .world()
            .entity(disc)
            .get::<Node>()
            .unwrap_or_else(|| panic!("{label} disc node"));
        assert_eq!(disc_node.width, Val::Px(40.0), "{label} disc width");
        assert_eq!(disc_node.height, Val::Px(40.0), "{label} disc height");
    }
}

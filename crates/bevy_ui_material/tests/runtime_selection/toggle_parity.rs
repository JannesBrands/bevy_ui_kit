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
use bevy_ui_material::foundations::theme::Md3Theme;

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
    // The hover disc is at full radius once the 50 ms hover fade
    // settles (Flutter paints the hover colour disc at splash
    // radius while hovered, `toggleable.dart:645-650`), and the
    // root carries no ripple state any more.
    let disc_full = children_of(app, entity).iter().copied().any(|child| {
        matches!(
            app.world().get::<Node>(child).map(|node| node.width),
            Some(Val::Px(width)) if (width - 40.0).abs() < 1e-3
        )
    });
    assert!(disc_full, "hover disc at full 40 dp width");
    assert!(
        app.world().entity(entity).get::<Md3RippleState>().is_none(),
        "toggle roots carry no ripple state"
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
fn switch_disc_is_plain_painted_without_ripple_backdrop() {
    // The disc is painted by the reaction system as a plain node
    // (sRGB-matched over the scheme surface); it no longer carries
    // a ripple backdrop rect or paint target.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(true).spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Children: track, outline, thumb, disc.
    let disc = children_of(&app, switch)[3];
    assert!(
        app.world()
            .entity(switch)
            .get::<bevy_ui_material::effects::ripple::Md3RipplePaintTarget>()
            .is_none(),
        "the switch root has no ripple paint target"
    );
    assert!(
        app.world()
            .entity(disc)
            .get::<bevy_ui_material::effects::ripple::Md3RippleBackdropRect>()
            .is_none(),
        "the disc has no ripple backdrop rect"
    );
    assert!(
        app.world().entity(switch).get::<Md3RippleState>().is_none(),
        "the switch root carries no ripple state"
    );
}

/// All three toggles paint their hover/press reaction as Flutter's
/// Ø40 dp radial disc (`paintRadialReaction` at splash radius 20,
/// `toggleable.dart`): the root ripple carries 20 dp corner radii and
/// paints through a 40 dp disc child, not over the whole tap target.
#[test]
fn toggle_reaction_disc_is_a_plain_40dp_node() {
    // All three toggles paint Flutter's Ø40 dp radial disc
    // (`paintRadialReaction` at splash radius 20,
    // `toggleable.dart`) as a plain node owned by the reaction
    // system: dismissed (width 0) at rest, full 40 dp while hovered.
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

    // Disc child indices: checkbox (indicator, plate, disc),
    // radio (ring, disc), switch (track, outline, thumb, disc).
    for (label, disc) in [
        ("checkbox", children_of(&app, checkbox)[2]),
        ("radio", children_of(&app, radio)[1]),
        ("switch", children_of(&app, switch)[3]),
    ] {
        let node = app.world().entity(disc).get::<Node>().expect("disc node");
        assert_eq!(node.width, Val::Px(0.0), "{label} dismissed disc width");
        assert_eq!(node.height, Val::Px(0.0), "{label} dismissed disc height");
    }

    for entity in [checkbox, radio, switch] {
        app.world_mut()
            .get_mut::<bevy_ui_material::core::interaction::Md3InteractionState>(entity)
            .expect("interaction state")
            .hovered = true;
    }
    tick(&mut app, Duration::from_millis(60));
    for (label, disc) in [
        ("checkbox", children_of(&app, checkbox)[2]),
        ("radio", children_of(&app, radio)[1]),
        ("switch", children_of(&app, switch)[3]),
    ] {
        let node = app.world().entity(disc).get::<Node>().expect("disc node");
        assert_eq!(node.width, Val::Px(40.0), "{label} hover disc width");
        assert_eq!(node.height, Val::Px(40.0), "{label} hover disc height");
    }
}

/// Small helpers for the reaction-disc scenario tests below: the
/// disc is the checkbox root's third child (indicator, plate, disc)
/// and the switch root's fourth (track, outline, thumb, disc).
fn disc_width(app: &App, disc: Entity) -> f32 {
    match app.world().get::<Node>(disc).expect("disc node").width {
        Val::Px(width) => width,
        other => panic!("expected px disc width, got {other:?}"),
    }
}

fn set_interaction(app: &mut App, entity: Entity, pressed: bool, hovered: bool, focused: bool) {
    let mut state = app
        .world_mut()
        .get_mut::<bevy_ui_material::core::interaction::Md3InteractionState>(entity)
        .expect("interaction state");
    state.pressed = pressed;
    state.hovered = hovered;
    state.focused = focused;
}

#[test]
fn checkbox_quick_tap_never_shows_the_reaction_disc() {
    // Released before the 100 ms tap deadline: onTapDown and the
    // release fire together and the reaction value stays 0.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let disc = children_of(&app, checkbox)[2];

    set_interaction(&mut app, checkbox, true, false, false);
    tick(&mut app, Duration::from_millis(50));
    set_interaction(&mut app, checkbox, false, false, false);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(disc_width(&app, disc), 0.0);
}

#[test]
fn checkbox_touch_press_without_hover_grows_after_the_deadline() {
    // Touch (no hover): the disc radius comes from the reaction
    // alone — nothing through the deadline, full at +100 ms more.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let disc = children_of(&app, checkbox)[2];

    set_interaction(&mut app, checkbox, true, false, false);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        disc_width(&app, disc),
        0.0,
        "still dismissed at the deadline"
    );
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        disc_width(&app, disc),
        40.0,
        "full radius once the reaction completes"
    );
}

#[test]
fn checkbox_keyboard_activation_shows_no_press_disc_but_focus_does() {
    // Keyboard activation carries no pointer press, so the reaction
    // stays dismissed; the focus fade still paints its disc.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let disc = children_of(&app, checkbox)[2];

    super::common::activate(&mut app, checkbox);
    tick(&mut app, Duration::from_millis(200));
    assert_eq!(
        disc_width(&app, disc),
        0.0,
        "no press disc from the keyboard"
    );

    // Focus through the real focus resource (the interaction
    // mirror is recomputed from it every frame).
    if !app
        .world()
        .contains_resource::<bevy::input_focus::InputFocus>()
    {
        app.world_mut()
            .insert_resource(bevy::input_focus::InputFocus::default());
    }
    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocus>()
        .set(checkbox, bevy::input_focus::FocusCause::Navigated);
    tick(&mut app, Duration::from_millis(60));
    assert_eq!(
        disc_width(&app, disc),
        40.0,
        "focus disc at full radius after its fade"
    );
}

#[test]
fn disabled_checkbox_disc_stays_dismissed() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new()
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let disc = children_of(&app, checkbox)[2];

    set_interaction(&mut app, checkbox, true, true, true);
    tick(&mut app, Duration::from_millis(300));
    assert_eq!(disc_width(&app, disc), 0.0);
}

#[test]
fn checkbox_list_tile_control_disc_reacts() {
    use bevy_ui_material::components::selection::{Md3CheckboxListTile, Md3CheckboxState};

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let row = {
        let mut commands = app.world_mut().commands();
        Md3CheckboxListTile::new("Notifications").spawn(&mut commands, parent, &theme)
    };
    app.update();
    let control = super::descendants(&app, row)
        .into_iter()
        .find(|entity| app.world().get::<Md3CheckboxState>(*entity).is_some())
        .expect("checkbox control in tile");
    let disc = children_of(&app, control)[2];

    set_interaction(&mut app, control, true, false, false);
    for _ in 0..20 {
        tick(&mut app, Duration::from_millis(10));
    }
    assert_eq!(disc_width(&app, disc), 40.0);
}

#[test]
fn switch_disc_follows_the_thumb_centre() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let thumb = children_of(&app, switch)[2];
    let disc = children_of(&app, switch)[3];

    set_interaction(&mut app, switch, true, false, false);
    for _ in 0..20 {
        tick(&mut app, Duration::from_millis(10));
    }
    assert_eq!(disc_width(&app, disc), 40.0);

    let thumb_node = app.world().get::<Node>(thumb).expect("thumb node");
    let margin_left = match thumb_node.margin.left {
        Val::Px(value) => value,
        other => panic!("expected px margin, got {other:?}"),
    };
    let thumb_h = match thumb_node.height {
        Val::Px(value) => value,
        other => panic!("expected px height, got {other:?}"),
    };
    let disc_node = app.world().get::<Node>(disc).expect("disc node");
    let disc_left = match disc_node.left {
        Val::Px(value) => value,
        other => panic!("expected px left, got {other:?}"),
    };
    // Flutter origin x: thumb paint offset + thumb height / 2
    // (`switch.dart:1666-1669`); at full radius the disc left is
    // centre - 20.
    let centre = margin_left + thumb_h / 2.0;
    assert!(
        (disc_left + 20.0 - centre).abs() < 1e-3,
        "disc centre {centre} dp, disc left {disc_left} dp"
    );
}

#[test]
fn reduced_motion_snaps_the_reaction_disc() {
    let mut app = test_app();
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let disc = children_of(&app, checkbox)[2];

    set_interaction(&mut app, checkbox, true, false, false);
    tick(&mut app, Duration::from_millis(1));
    assert_eq!(
        disc_width(&app, disc),
        40.0,
        "no deadline or growth under reduced motion"
    );
}

#[test]
fn hovered_disc_repaints_on_theme_switch() {
    // A settled hovered disc is idle, but a light/dark theme switch
    // must repaint it at the new scheme's sRGB result.
    use bevy::color::Alpha as _;
    use bevy::picking::hover::PickingInteraction;
    use bevy_ui_material::foundations::state_layer::srgb_matched_color;
    use bevy_ui_material::foundations::theme::ThemeMode;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    app.update();
    let disc = children_of(&app, checkbox)[2];
    let disc_color = |app: &App| {
        app.world()
            .get::<bevy::ui::BackgroundColor>(disc)
            .expect("disc background")
            .0
    };
    let close = |a: bevy::color::Color, b: bevy::color::Color| {
        let a = a.to_srgba();
        let b = b.to_srgba();
        (a.red - b.red).abs() < 1e-4
            && (a.green - b.green).abs() < 1e-4
            && (a.blue - b.blue).abs() < 1e-4
            && (a.alpha - b.alpha).abs() < 1e-4
    };

    app.world_mut()
        .entity_mut(checkbox)
        .insert(PickingInteraction::Hovered);
    for _ in 0..10 {
        tick(&mut app, Duration::from_millis(10));
    }
    let light_scheme = current_theme(&app).color_scheme();
    let light = disc_color(&app);
    assert!(close(
        light,
        srgb_matched_color(
            light_scheme
                .color(bevy_ui_material::SemanticToken::OnSurface)
                .with_alpha(0.08),
            light_scheme.surface,
            0.08
        )
    ));

    app.world_mut().resource_mut::<Md3Theme>().mode = ThemeMode::Dark;
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(10));
    }
    let dark_scheme = current_theme(&app).color_scheme();
    let dark = disc_color(&app);
    assert!(
        close(
            dark,
            srgb_matched_color(
                dark_scheme
                    .color(bevy_ui_material::SemanticToken::OnSurface)
                    .with_alpha(0.08),
                dark_scheme.surface,
                0.08
            )
        ),
        "hovered disc repaints at the dark scheme result"
    );
    assert!(
        !close(dark, light),
        "the disc colour actually changed with the theme"
    );
}

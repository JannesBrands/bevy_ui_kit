//! Focus-halo geometry/basis tests (cupertino-components WP-21-4,
//! CUP-21): the halo carrier is the widget's visual part (switch
//! track, checkbox indicator, radio ring) with Flutter's per-widget
//! ring geometry and active-colour basis — not a 3.5 outline on the
//! radius-0 root with a fixed `activeBlue` basis. Slider inner and
//! menu items paint no halo at all, like Flutter.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::input_focus::{FocusCause, InputFocus, InputFocusVisible};
use bevy::ui::{Outline, Val};

use bevy_ui_cupertino::components::selection::{
    CupertinoCheckbox, CupertinoControlPart, CupertinoMenuAnchor, CupertinoMenuOwner,
    CupertinoRadio, CupertinoSlider, CupertinoSwitch,
};
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::{
    CupertinoFocusHalo, CupertinoFocusHaloColor, CupertinoFocusHaloExactColor,
    CupertinoFocusHaloGeometry, cupertino_focus_halo_color,
};

use super::child_with;
use super::common::{selection_test_app, spawn_widget, theme};
use super::slider::slider_inner;

/// Puts keyboard focus on `entity` and paints one frame.
fn focus_and_paint(app: &mut bevy::app::App, entity: bevy::ecs::entity::Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
    app.world_mut().resource_mut::<InputFocusVisible>().0 = true;
    app.update();
}

#[test]
fn switch_halo_paints_on_the_track_with_the_active_colour_basis() {
    // Flutter strokes the track rect inflated by 1.75 at 3.5 width
    // (`switch.dart:1291-1298`), basis = `activeColor` through the
    // shared HSL transform (`switch.dart:775-782`); the default
    // active colour is `systemGreen`, not `activeBlue`.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    });
    app.update();
    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    assert!(
        app.world()
            .entity(switch)
            .get::<CupertinoFocusHalo>()
            .is_none(),
        "the root never carries the halo"
    );
    assert_eq!(
        app.world()
            .entity(track)
            .get::<CupertinoFocusHaloGeometry>(),
        Some(&CupertinoFocusHaloGeometry::new(3.5, 0.0))
    );
    assert_eq!(
        app.world().entity(track).get::<CupertinoFocusHaloColor>(),
        Some(&CupertinoFocusHaloColor(CupertinoColors::SYSTEM_GREEN))
    );
    assert!(
        app.world()
            .entity(track)
            .get::<CupertinoFocusHaloExactColor>()
            .is_none()
    );

    focus_and_paint(&mut app, switch);
    let expected =
        cupertino_focus_halo_color(theme(&app).resolved_color(&CupertinoColors::SYSTEM_GREEN));
    assert_ne!(
        expected,
        cupertino_focus_halo_color(theme(&app).resolved_color(&CupertinoColors::ACTIVE_BLUE)),
        "the basis is the active track colour, not activeBlue"
    );
    assert_eq!(
        app.world().entity(track).get::<Outline>().copied(),
        Some(Outline::new(Val::Px(3.5), Val::Px(0.0), expected))
    );
}

#[test]
fn switch_explicit_focus_color_paints_verbatim_on_the_track() {
    // Flutter's explicit `focusColor` wins verbatim over the HSL
    // derivation (`switch.dart:775-776`) at the same track geometry.
    let mut app = selection_test_app();
    let switch = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(false)
            .focus_color(CupertinoColors::SYSTEM_RED)
            .spawn(commands, parent, theme)
    });
    app.update();
    let track = child_with(&app, switch, CupertinoControlPart::SwitchTrack);
    assert_eq!(
        app.world()
            .entity(track)
            .get::<CupertinoFocusHaloExactColor>(),
        Some(&CupertinoFocusHaloExactColor(CupertinoColors::SYSTEM_RED))
    );
    assert!(
        app.world()
            .entity(track)
            .get::<CupertinoFocusHaloColor>()
            .is_none()
    );

    focus_and_paint(&mut app, switch);
    let verbatim = theme(&app).resolved_color(&CupertinoColors::SYSTEM_RED);
    assert_eq!(
        app.world().entity(track).get::<Outline>().copied(),
        Some(Outline::new(Val::Px(3.5), Val::Px(0.0), verbatim))
    );
}

#[test]
fn checkbox_halo_paints_on_the_indicator_with_inflated_box_geometry() {
    // Flutter strokes the box inflated by 1 at 3.5 width
    // (`checkbox.dart:656-663`) — band [-0.75, 2.75] at the shape
    // radius — with the effective active colour as basis
    // (`checkbox.dart:422-430`).
    let mut app = selection_test_app();
    let checkbox = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoCheckbox::unchecked()
            .active_color(CupertinoColors::SYSTEM_RED)
            .spawn(commands, parent, theme)
    });
    app.update();
    let indicator = child_with(&app, checkbox, CupertinoControlPart::CheckboxIndicator);
    assert_eq!(
        app.world()
            .entity(indicator)
            .get::<CupertinoFocusHaloGeometry>(),
        Some(&CupertinoFocusHaloGeometry::new(3.5, -0.75))
    );
    assert_eq!(
        app.world()
            .entity(indicator)
            .get::<CupertinoFocusHaloColor>(),
        Some(&CupertinoFocusHaloColor(CupertinoColors::SYSTEM_RED))
    );

    focus_and_paint(&mut app, checkbox);
    let expected =
        cupertino_focus_halo_color(theme(&app).resolved_color(&CupertinoColors::SYSTEM_RED));
    assert_eq!(
        app.world().entity(indicator).get::<Outline>().copied(),
        Some(Outline::new(Val::Px(3.5), Val::Px(-0.75), expected))
    );
}

#[test]
fn radio_halo_paints_on_the_ring_at_three_point_zero_width() {
    // Flutter strokes the focus circle at `_kOuterRadius +
    // _kFocusOutlineStrokeWidth / 2` with width 3.0
    // (`radio.dart:53,600-606`) — band [r, r+3] — basis = effective
    // active colour (`radio.dart:404-412`).
    let mut app = selection_test_app();
    let radio = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoRadio::new(7)
            .active_color(CupertinoColors::SYSTEM_RED)
            .spawn(commands, parent, theme)
    });
    app.update();
    app.update();
    let ring = child_with(&app, radio, CupertinoControlPart::RadioRing);
    assert_eq!(
        app.world().entity(ring).get::<CupertinoFocusHaloGeometry>(),
        Some(&CupertinoFocusHaloGeometry::new(3.0, 0.0))
    );
    assert_eq!(
        app.world().entity(ring).get::<CupertinoFocusHaloColor>(),
        Some(&CupertinoFocusHaloColor(CupertinoColors::SYSTEM_RED))
    );

    focus_and_paint(&mut app, radio);
    let expected =
        cupertino_focus_halo_color(theme(&app).resolved_color(&CupertinoColors::SYSTEM_RED));
    assert_eq!(
        app.world().entity(ring).get::<Outline>().copied(),
        Some(Outline::new(Val::Px(3.0), Val::Px(0.0), expected))
    );
}

#[test]
fn slider_inner_and_menu_items_carry_no_focus_halo() {
    // CUP-21: Flutter's slider paints no focus highlight and menu
    // items paint no keyboard ring; only the menu trigger (the host
    // child widget) keeps its halo.
    let mut app = selection_test_app();
    let slider = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlider::new(0.5).spawn(commands, parent, theme)
    });
    let menu_root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoMenuAnchor::new("Actions")
            .item("Copy")
            .item("Paste")
            .spawn(commands, parent, theme)
    });
    app.update();

    let inner = slider_inner(&app, slider);
    assert!(
        app.world()
            .entity(inner)
            .get::<CupertinoFocusHalo>()
            .is_none(),
        "slider inner carries no halo"
    );
    assert!(
        app.world()
            .entity(inner)
            .get::<CupertinoFocusHaloGeometry>()
            .is_none()
    );

    let mut query = app.world_mut().query::<(
        bevy::ecs::entity::Entity,
        &CupertinoControlPart,
        &CupertinoMenuOwner,
        Option<&CupertinoFocusHalo>,
    )>();
    let found = query
        .iter(app.world())
        .filter(|(_, _, owner, _)| owner.0 == menu_root)
        .map(|(entity, part, _, halo)| (*part, halo.is_some(), entity))
        .collect::<Vec<_>>();
    assert!(!found.is_empty(), "menu parts spawned");
    for (part, has_halo, entity) in &found {
        match part {
            CupertinoControlPart::MenuItem(_) => {
                assert!(!has_halo, "menu item {entity:?} carries no halo");
            }
            CupertinoControlPart::MenuTrigger => {
                assert!(*has_halo, "the menu trigger keeps its halo");
            }
            _ => {}
        }
    }
}

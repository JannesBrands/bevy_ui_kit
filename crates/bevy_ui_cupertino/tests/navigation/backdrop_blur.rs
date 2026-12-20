//! Backdrop-filter spec tests (cupertino-components WP-21-4,
//! CUP-20): navigation and tab bars stamp the foundation
//! `UiBackdropFilter` spec (sigma 10, blur-only) with Flutter's
//! enable gates — translucent background only, and for the nav bar
//! only while `enableBackgroundFilterBlur` holds
//! (`nav_bar.dart:252-255`, `bottom_tab_bar.dart:139-143,198-203`).
//! Stock `bevy_ui` paints no backdrop pass, so the spec is the
//! consumable contract and the alpha fill stays the fallback.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy_ui_foundation::UiBackdropFilter;

use bevy_ui_cupertino::components::navigation::{
    CupertinoNavBarBackdropBlur, CupertinoNavigationBar, CupertinoTabBar, CupertinoTabItem,
};
use bevy_ui_cupertino::foundations::backdrop::cupertino_bar_backdrop_filter;
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;

use super::common::{navigation_test_app, spawn_widget};

fn tab_bar() -> CupertinoTabBar {
    CupertinoTabBar::new([
        CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
        CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
    ])
}

#[test]
fn nav_bar_stamps_an_enabled_blur_spec_for_its_translucent_fill() {
    let mut app = navigation_test_app();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Settings").spawn(commands, parent, theme)
    });
    let spec = app
        .world()
        .entity(bar)
        .get::<UiBackdropFilter>()
        .copied()
        .expect("nav bar backdrop spec");
    assert_eq!(
        spec,
        cupertino_bar_backdrop_filter(true, spec_alpha(&app, bar))
    );
    assert!(spec.enabled && spec.paints());
    assert_eq!(spec.sigma_dp.to_bits(), 10.0f32.to_bits());
    // The legacy component mirrors the same parameters.
    let blur = app
        .world()
        .entity(bar)
        .get::<CupertinoNavBarBackdropBlur>()
        .copied()
        .expect("nav bar backdrop parameters");
    assert_eq!(blur.sigma_dp.to_bits(), spec.sigma_dp.to_bits());
    assert_eq!(blur.enabled, spec.enabled);
}

fn spec_alpha(app: &bevy::app::App, bar: bevy::ecs::entity::Entity) -> f32 {
    use bevy::color::Alpha as _;
    app.world()
        .entity(bar)
        .get::<bevy::ui::BackgroundColor>()
        .expect("bar fill")
        .0
        .alpha()
}

#[test]
fn nav_bar_blur_spec_turns_off_for_opaque_fill_and_opt_out() {
    let mut app = navigation_test_app();
    let opaque = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Opaque")
            .background(CupertinoColors::BLACK)
            .spawn(commands, parent, theme)
    });
    let opted_out = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoNavigationBar::new("Opted out")
            .enable_background_filter_blur(false)
            .spawn(commands, parent, theme)
    });
    for entity in [opaque, opted_out] {
        let spec = app
            .world()
            .entity(entity)
            .get::<UiBackdropFilter>()
            .copied()
            .expect("nav bar backdrop spec");
        assert!(
            !spec.enabled && !spec.paints(),
            "gate closed for {entity:?}"
        );
        assert_eq!(spec.sigma_dp.to_bits(), 10.0f32.to_bits());
    }
}

#[test]
fn tab_bar_stamps_the_blur_spec_only_when_not_opaque() {
    let mut app = navigation_test_app();
    let translucent = spawn_widget(&mut app, |commands, parent, theme| {
        tab_bar().spawn(commands, parent, theme)
    });
    let opaque = spawn_widget(&mut app, |commands, parent, theme| {
        tab_bar()
            .background(CupertinoColors::WHITE)
            .spawn(commands, parent, theme)
    });
    let on = app
        .world()
        .entity(translucent)
        .get::<UiBackdropFilter>()
        .copied()
        .expect("tab bar backdrop spec");
    assert!(on.enabled && on.paints());
    assert_eq!(on.sigma_dp.to_bits(), 10.0f32.to_bits());

    let off = app
        .world()
        .entity(opaque)
        .get::<UiBackdropFilter>()
        .copied()
        .expect("tab bar backdrop spec");
    assert!(!off.enabled && !off.paints());
}

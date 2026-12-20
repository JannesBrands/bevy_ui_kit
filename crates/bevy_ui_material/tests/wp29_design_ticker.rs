//! WP-29-1 ANIM-15 design-rest: MD3 menu transition obeys the
//! `TickerGate` muted-accrual contract.
//!
//! Flutter reference: `widgets/ticker_provider.dart:42-44,601-604` and
//! `scheduler/ticker.dart:62-64,104-105,134-136` (time still elapses
//! while muted; callbacks and paints wait until unmuted).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use std::time::Duration;

use bevy::ui::Display;
use bevy_ui_foundation::TickerModeNode;

use bevy_ui_material::components::selection::{Md3Menu, Md3MenuItem, Md3MenuState};

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use common::{node, observe_menu_opened, spawn_widget, test_app, tick};

#[test]
fn md3_menu_accrues_muted_and_jumps_on_resume() {
    let mut app = test_app();
    let menu = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Menu::new()
            .items([
                Md3MenuItem::new("first", "First"),
                Md3MenuItem::new("second", "Second"),
            ])
            .spawn(commands, parent, theme)
    });
    app.update();
    let opened = observe_menu_opened(&mut app, menu);
    assert_eq!(node(&app, menu).display, Display::None);

    app.world_mut()
        .entity_mut(menu)
        .insert(TickerModeNode { enabled: false });
    app.world_mut()
        .get_mut::<Md3MenuState>(menu)
        .unwrap()
        .open();
    for _ in 0..3 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        node(&app, menu).display,
        Display::None,
        "no menu display write while muted"
    );
    assert!(
        opened.lock().unwrap().is_empty(),
        "the open callback/event waits for resume"
    );

    app.world_mut()
        .entity_mut(menu)
        .insert(TickerModeNode { enabled: true });
    tick(&mut app, Duration::ZERO);
    let node = node(&app, menu);
    assert_eq!(
        node.display,
        Display::Flex,
        "the resume frame paints the accumulated open transition"
    );
    assert!(
        matches!(node.height, bevy::ui::Val::Px(height) if height > 0.0),
        "the resumed 300 ms of a 500 ms open is mid-flight, got {:?}",
        node.height
    );
    assert_eq!(
        opened.lock().unwrap().as_slice(),
        &[menu],
        "the deferred open event fires once on the resume frame"
    );
}

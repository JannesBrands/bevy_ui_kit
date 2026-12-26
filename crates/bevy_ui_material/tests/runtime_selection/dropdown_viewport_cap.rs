//! Issue #263: dropdown panels taller than the window must cap to
//! the viewport and scroll, for both `Md3DropdownMenu` and
//! `Md3DropdownButton`, including after a later window resize.

use super::common::{current_theme, menu_state, root, test_app, tick};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::prelude::Node;
use bevy::ui::{Overflow, ScrollPosition, Val};
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_material::components::selection::{
    Md3DropdownButton, Md3DropdownButtonState, Md3DropdownMenu, Md3DropdownMenuState, Md3Menu,
    Md3MenuItem, Md3MenuState,
};
use bevy_ui_material::{Md3ScrollViewport, Md3ViewportContext};

/// Issue #263 reproduction (`Md3DropdownMenu`): a 400 dp window and
/// twenty 48 dp entries. The automatic viewport cap must reach the
/// panel node and both scroll extents (the old spawn-time queue only
/// wrote the state, leaving `max_height: Auto` and
/// `viewport == content`), and a later window resize must re-resolve
/// it. Flutter's `DropdownMenu` bounds the panel by the full overlay
/// height (`dropdown_menu.dart:1215-1234`, `menu_anchor.dart:3407-3411`),
/// so the cap is 400 dp here, not 400 - 96.
#[test]
fn dropdown_menu_viewport_cap_applies_scrolls_and_tracks_resize() {
    let mut app = test_app();
    app.insert_resource(Md3ViewportContext::new(400.0, 400.0));
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items((0..20).map(|i| Md3MenuItem::new("a", format!("Item {i}"))))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let panel = app
        .world()
        .get::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .menu;
    assert_eq!(
        menu_state(&app, panel).max_height,
        Some(400.0),
        "the sync resolves the automatic cap into the state"
    );
    let node = app.world().get::<Node>(panel).expect("panel node");
    assert_eq!(node.max_height, Val::Px(400.0), "the cap reaches the node");
    assert_eq!(node.overflow, Overflow::scroll_y());
    let scroll = app.world().get::<ScrollViewState>(panel).expect("scroll");
    assert_eq!(scroll.content_extent.y, 960.0, "twenty 48 dp rows");
    assert_eq!(
        scroll.viewport_extent.y, 400.0,
        "the cap reaches the scroll view"
    );
    assert!(
        scroll.content_extent.y - scroll.viewport_extent.y > 0.0,
        "there is a scroll range"
    );
    let viewport = app
        .world()
        .get::<Md3ScrollViewport>(panel)
        .expect("md3 viewport");
    assert_eq!(viewport.content_size.y, 960.0);
    assert_eq!(viewport.viewport_size.y, 400.0);
    assert_eq!(viewport.max_offset().y, 560.0);

    // Settled open, the panel keeps the cap (height returns to Auto
    // under the node cap and the content scrolls inside it).
    app.world_mut()
        .get_mut::<Md3MenuState>(panel)
        .expect("menu state")
        .open();
    for _ in 0..6 {
        tick(&mut app, Duration::from_millis(125));
    }
    let node = app.world().get::<Node>(panel).expect("panel node");
    assert_eq!(node.height, Val::Auto, "settled open height is automatic");
    assert_eq!(node.max_height, Val::Px(400.0));

    // A later resize re-resolves the cap. Growing the window shrinks
    // the scrollable range, so an offset parked at the old end clamps
    // into the new range; shrinking again leaves a legal offset alone.
    app.world_mut()
        .get_mut::<ScrollViewState>(panel)
        .expect("scroll")
        .offset
        .y = 560.0;
    app.world_mut()
        .get_mut::<ScrollPosition>(panel)
        .expect("scroll position")
        .0
        .y = 560.0;
    app.insert_resource(Md3ViewportContext::new(400.0, 800.0));
    app.update();
    assert_eq!(menu_state(&app, panel).max_height, Some(800.0));
    assert_eq!(
        app.world()
            .get::<Node>(panel)
            .expect("panel node")
            .max_height,
        Val::Px(800.0),
        "growing the window grows the cap"
    );
    assert_eq!(
        app.world()
            .get::<ScrollViewState>(panel)
            .expect("scroll")
            .viewport_extent
            .y,
        800.0
    );
    assert_eq!(
        app.world()
            .get::<ScrollViewState>(panel)
            .expect("scroll")
            .offset
            .y,
        160.0,
        "the offset clamps to content - viewport (960 - 800)"
    );
    app.insert_resource(Md3ViewportContext::new(400.0, 300.0));
    app.update();
    assert_eq!(menu_state(&app, panel).max_height, Some(300.0));
    assert_eq!(
        app.world()
            .get::<Node>(panel)
            .expect("panel node")
            .max_height,
        Val::Px(300.0),
        "shrinking the window shrinks the cap"
    );
    let scroll = app.world().get::<ScrollViewState>(panel).expect("scroll");
    assert_eq!(scroll.viewport_extent.y, 300.0);
    assert_eq!(
        scroll.offset.y, 160.0,
        "a legal offset survives the shrink unchanged"
    );
}

/// Issue #263 (`Md3DropdownButton`): Flutter caps the panel at the
/// view height minus two menu-item heights (`dropdown.dart:409-416`),
/// further bounded by an explicit `menuMaxHeight`
/// (`dropdown.dart:578-581`). The selected row must be scrolled into
/// the capped panel on open instead of sitting below the fold.
#[test]
fn dropdown_button_viewport_cap_and_selected_scroll_track_resize() {
    let mut app = test_app();
    app.insert_resource(Md3ViewportContext::new(400.0, 400.0));
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButton::new()
            .items((0..20).map(|i| format!("Item {i}")))
            .selected_index(15)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let panel = app
        .world()
        .get::<Md3DropdownButtonState>(dropdown)
        .expect("dropdown button state")
        .menu;
    assert_eq!(
        menu_state(&app, panel).max_height,
        Some(304.0),
        "400 - 2 * 48 (dropdown.dart:409)"
    );
    assert_eq!(
        app.world()
            .get::<Node>(panel)
            .expect("panel node")
            .max_height,
        Val::Px(304.0)
    );
    let scroll = app.world().get::<ScrollViewState>(panel).expect("scroll");
    assert_eq!(scroll.viewport_extent.y, 304.0);
    assert_eq!(scroll.content_extent.y, 960.0);

    // Opening scrolls the preselected row (index 15) into view: its
    // bottom edge lands at the inner viewport bottom.
    app.world_mut()
        .get_mut::<Md3MenuState>(panel)
        .expect("menu state")
        .open();
    app.update();
    let position = app
        .world()
        .get::<ScrollPosition>(panel)
        .expect("scroll pos");
    assert_eq!(
        position.0.y, 480.0,
        "minimal scroll: 16 * 48 - (304 - 16 padding)"
    );

    // Resizing re-resolves the 96 dp-margin cap.
    app.insert_resource(Md3ViewportContext::new(400.0, 600.0));
    app.update();
    assert_eq!(menu_state(&app, panel).max_height, Some(504.0));
    assert_eq!(
        app.world()
            .get::<Node>(panel)
            .expect("panel node")
            .max_height,
        Val::Px(504.0)
    );
}

/// Explicit caps bound the result from above in both widgets (the
/// smaller of explicit and viewport-derived wins, Flutter
/// `dropdown.dart:410-412` / `dropdown_menu.dart:1215-1219`), and a
/// host write to a plain menu's `max_height` is adopted by the sync.
#[test]
fn dropdown_explicit_caps_and_host_max_height_write_apply() {
    let mut app = test_app();
    app.insert_resource(Md3ViewportContext::new(400.0, 400.0));
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let items20 = || (0..20).map(|i| Md3MenuItem::new("a", format!("Item {i}")));

    let menu_capped = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .menu_height(200.0)
            .items(items20())
            .spawn(&mut commands, parent, &theme)
    };
    let button_over = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButton::new()
            .items((0..20).map(|i| format!("Item {i}")))
            .menu_max_height(500.0)
            .spawn(&mut commands, parent, &theme)
    };
    let button_under = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButton::new()
            .items((0..20).map(|i| format!("Item {i}")))
            .menu_max_height(200.0)
            .spawn(&mut commands, parent, &theme)
    };
    let plain = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .items(items20().take(5))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let panel_of = |app: &App, dropdown: Entity| {
        app.world()
            .get::<Md3DropdownMenuState>(dropdown)
            .map_or_else(
                || {
                    app.world()
                        .get::<Md3DropdownButtonState>(dropdown)
                        .expect("dropdown state")
                        .menu
                },
                |state| state.menu,
            )
    };
    for (dropdown, expected) in [
        (menu_capped, 200.0),
        (button_over, 304.0),
        (button_under, 200.0),
    ] {
        let panel = panel_of(&app, dropdown);
        assert_eq!(menu_state(&app, panel).max_height, Some(expected));
        assert_eq!(
            app.world()
                .get::<Node>(panel)
                .expect("panel node")
                .max_height,
            Val::Px(expected)
        );
        assert_eq!(
            app.world()
                .get::<ScrollViewState>(panel)
                .expect("scroll")
                .viewport_extent
                .y,
            expected
        );
    }

    // Plain menu: no viewport margin, the node starts uncapped; a
    // host write to the public state field applies on the next frame.
    assert_eq!(
        app.world()
            .get::<Node>(plain)
            .expect("panel node")
            .max_height,
        Val::Auto
    );
    app.world_mut()
        .get_mut::<Md3MenuState>(plain)
        .expect("menu state")
        .max_height = Some(112.0);
    app.update();
    assert_eq!(
        app.world()
            .get::<Node>(plain)
            .expect("panel node")
            .max_height,
        Val::Px(112.0)
    );
    assert_eq!(
        app.world()
            .get::<ScrollViewState>(plain)
            .expect("scroll")
            .viewport_extent
            .y,
        112.0
    );
}

//! WP-12 (`md-surfaces`): `PopupMenuButton` panel options
//! (elevation/shape/menuPadding), `initialValue` highlight + scroll,
//! `popup_menu.dart` over/under positioning, opened/cancelled events,
//! the custom-child trigger, and `MenuBar`/`SubmenuButton`.

use super::common::shared::seed_rect;
use super::common::{
    children_of, click_pointer, current_theme, has_text, hit_data, observe_dismissed,
    observe_menu_cancelled, observe_menu_opened, pointer, root, test_app,
};

use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::picking::events::PointerOver;
use bevy::prelude::{BackgroundColor, Node, Text, Vec2};
use bevy::ui::{BorderRadius, FlexDirection, UiRect, Val};

use bevy_ui_foundation::OverlayPortal;
use bevy_ui_material::MenuItem as UiMenuItem;
use bevy_ui_material::components::selection::{
    Md3Menu, Md3MenuBar, Md3MenuBarSection, Md3MenuBarState, Md3MenuItem, Md3MenuKind,
    Md3PopupMenuButton, Md3PopupMenuPosition, Md3SubmenuButton,
};
use bevy_ui_material::core::events::{Activate, DismissReason};
use bevy_ui_material::core::states::Md3Disabled;
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::foundations::shape::{ShapeSpec, ThemeShape};

#[test]
fn popup_menu_button_panel_options_reach_the_surface() {
    // WP-12/M15: `elevation` (8 dp, `popup_menu.dart:965`), `shape`
    // (`popup_menu.dart:969`) and `menuPadding`
    // (`popup_menu.dart:970`) pass through to the panel's
    // `ThemeElevation`/`ThemeShape`/`Node`.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (_button, menu) = {
        let mut commands = app.world_mut().commands();
        Md3PopupMenuButton::new()
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
            ])
            .elevation_dp(8.0)
            .shape(ShapeSpec::symmetrical(12.0))
            .menu_padding(UiRect::all(Val::Px(4.0)))
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();

    assert_eq!(
        app.world()
            .get::<ThemeElevation>(menu)
            .map(|level| level.level),
        Some(ElevationLevel::Level4),
        "8 dp elevation quantises to Level4"
    );
    assert_eq!(
        app.world().get::<ThemeShape>(menu).map(|shape| shape.0),
        Some(ShapeSpec::symmetrical(12.0)),
        "the shape override binds ThemeShape on the panel"
    );
    let node = app.world().get::<Node>(menu).expect("menu node");
    assert_eq!(node.padding, UiRect::all(Val::Px(4.0)));
    assert_eq!(node.border_radius, BorderRadius::all(Val::Px(12.0)));

    // Unset options keep the M3 defaults (Level2 = 3 dp,
    // `_PopupMenuDefaultsM3`, `popup_menu.dart:1839`) and no shape.
    let (_plain_button, plain_menu) = {
        let mut commands = app.world_mut().commands();
        Md3PopupMenuButton::new()
            .item(Md3MenuItem::new("a", "Alpha"))
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(plain_menu)
            .map(|level| level.level),
        Some(ElevationLevel::Level2)
    );
    assert!(app.world().get::<ThemeShape>(plain_menu).is_none());
}

#[test]
fn popup_menu_position_over_is_default_under_hangs_below() {
    // Re-audit M8 / WP-12: Flutter's default `PopupMenuPosition.over`
    // (`popup_menu_theme.dart:102-106`) aligns the panel top with the
    // button top; `under` adds the button height
    // (`popup_menu.dart:1656-1667`). The portal placement offset
    // carries the difference: over shifts the below-anchor placement
    // up by the anchor height (40 dp here).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let spawn_popup = |app: &mut bevy::app::App,
                       theme: &bevy_ui_material::foundations::theme::Md3Theme,
                       position: Option<Md3PopupMenuPosition>| {
        let mut builder = Md3PopupMenuButton::new().items([
            Md3MenuItem::new("a", "Alpha"),
            Md3MenuItem::new("b", "Beta"),
        ]);
        if let Some(position) = position {
            builder = builder.position(position);
        }
        let mut commands = app.world_mut().commands();
        builder.spawn(&mut commands, parent, theme)
    };

    let (over_button, over_menu) = spawn_popup(&mut app, &theme, None);
    let (under_button, under_menu) =
        spawn_popup(&mut app, &theme, Some(Md3PopupMenuPosition::Under));
    app.world_mut().flush();
    // Buttons 48x40 dp; the over shift must equal the anchor height.
    seed_rect(
        &mut app,
        over_button,
        Vec2::new(200.0, 140.0),
        Vec2::new(48.0, 40.0),
    );
    seed_rect(
        &mut app,
        under_button,
        Vec2::new(300.0, 140.0),
        Vec2::new(48.0, 40.0),
    );

    app.world_mut().trigger(Activate {
        entity: over_button,
    });
    app.world_mut().trigger(Activate {
        entity: under_button,
    });
    app.update();
    app.update();

    let over_offset = app
        .world()
        .get::<OverlayPortal>(over_menu)
        .and_then(|portal| portal.anchor_placement)
        .expect("over portal placement")
        .offset;
    assert_eq!(over_offset.y, -40.0, "over shifts up by the button height");
    let under_offset = app
        .world()
        .get::<OverlayPortal>(under_menu)
        .and_then(|portal| portal.anchor_placement)
        .expect("under portal placement")
        .offset;
    assert_eq!(
        under_offset.y, 0.0,
        "under keeps the below-anchor placement"
    );

    // The state default matches Flutter's theme default.
    assert_eq!(
        bevy_ui_material::components::selection::Md3MenuState::new().popup_position,
        Md3PopupMenuPosition::Over
    );
}

#[test]
fn menu_opened_and_cancelled_events_fire_once_per_transition() {
    // WP-12/M15: `onOpened`/`onCanceled` (`popup_menu.dart:1360-1381`)
    // as ECS events — exactly once per transition, and a selection
    // close (DismissReason::Action) never reports a cancel.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (button, menu) = {
        let mut commands = app.world_mut().commands();
        Md3PopupMenuButton::new()
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    let opened = observe_menu_opened(&mut app, menu);
    let cancelled = observe_menu_cancelled(&mut app, menu);
    let dismissed = observe_dismissed(&mut app, menu);

    app.world_mut().trigger(Activate { entity: button });
    app.update();
    assert_eq!(*opened.lock().expect("opened log"), vec![menu]);
    assert!(cancelled.lock().expect("cancelled log").is_empty());
    // A second idle frame must not re-announce the same open run.
    app.update();
    assert_eq!(opened.lock().expect("opened log").len(), 1);

    // Toggle-close: cancelled + programmatic dismissal, once.
    app.world_mut().trigger(Activate { entity: button });
    app.update();
    assert_eq!(*cancelled.lock().expect("cancelled log"), vec![menu]);
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Programmatic]
    );

    // Reopen, then select: Action dismissal, no second cancel.
    app.world_mut().trigger(Activate { entity: button });
    app.update();
    assert_eq!(opened.lock().expect("opened log").len(), 2);
    let row = children_of(&app, menu)
        .into_iter()
        .find(|child| app.world().get::<UiMenuItem>(*child).is_some())
        .expect("first row");
    click_pointer(&mut app, row);
    app.update();
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Programmatic, DismissReason::Action]
    );
    assert_eq!(
        cancelled.lock().expect("cancelled log").len(),
        1,
        "a selection close is not a cancel"
    );
}

#[test]
fn initial_value_highlights_and_scrolls_selected_row_into_view() {
    // WP-12/M15 + re-audit M8: `initialValue` (`popup_menu.dart:964`)
    // highlights its row and `Scrollable.ensureVisible` scrolls it
    // into view on open (`popup_menu.dart:992-995`). Five 48 dp rows
    // in a 144 dp panel: inner viewport 128 dp (144 - 2x8 padding),
    // row 4 spans 192..240, so the minimal scroll is 240-128 = 112 dp.
    let mut app = test_app();
    let parent = root(&mut app);
    let trigger = {
        let mut commands = app.world_mut().commands();
        commands
            .spawn((Node::default(), bevy::ecs::hierarchy::ChildOf(parent)))
            .id()
    };
    app.world_mut().flush();
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .kind(Md3MenuKind::PopupMenu)
            .dropdown(trigger)
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
                Md3MenuItem::new("c", "Gamma"),
                Md3MenuItem::new("d", "Delta"),
                Md3MenuItem::new("e", "Epsilon"),
            ])
            .max_height(144.0)
            .initial_value_index(4)
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    assert_eq!(
        app.world()
            .get::<bevy::ui::ScrollPosition>(menu)
            .expect("scroll")
            .0
            .y,
        0.0,
        "a closed menu starts unscrolled"
    );

    app.world_mut()
        .get_mut::<bevy_ui_material::components::selection::Md3MenuState>(menu)
        .expect("menu state")
        .open();
    app.update();

    assert_eq!(
        app.world()
            .get::<bevy::ui::ScrollPosition>(menu)
            .expect("scroll")
            .0
            .y,
        112.0,
        "ensureVisible scrolls the initial row's bottom into the viewport"
    );
    let rows: Vec<Entity> = children_of(&app, menu)
        .into_iter()
        .filter(|child| app.world().get::<UiMenuItem>(*child).is_some())
        .collect();
    assert_eq!(rows.len(), 5);
    let highlighted = app
        .world()
        .get::<BackgroundColor>(rows[4])
        .expect("row background")
        .0
        .alpha();
    // The 12 % fill is sRGB-matched over the panel surface: solved
    // against `surfaceContainer` its linear-blend alpha lands above
    // the nominal 0.12 so the painted bytes equal Flutter's blend.
    let scheme = theme.color_scheme();
    let expected = bevy_ui_material::foundations::state_layer::srgb_matched_color(
        scheme.on_surface,
        scheme.surface_container,
        0.12,
    )
    .alpha();
    assert!(
        (highlighted - expected).abs() < 1e-6,
        "the initial row paints the sRGB-matched 12% fill (alpha {expected}), got {highlighted}"
    );
}

#[test]
fn popup_menu_button_custom_child_toggles_and_empty_items_never_open() {
    // WP-12: `spawn_with_child` is the ECS `PopupMenuButton.child`
    // path (`popup_menu.dart:1330`); an itemless button never opens
    // (`showButtonMenu` guard, `popup_menu.dart:1694`).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (button, menu) = {
        let mut commands = app.world_mut().commands();
        Md3PopupMenuButton::new()
            .items([Md3MenuItem::new("a", "Alpha")])
            .spawn_with_child(&mut commands, parent, &theme, |parent| {
                parent.spawn((Text::new("Custom trigger"), Node::default()));
            })
    };
    app.world_mut().flush();
    assert!(
        has_text(&app, button, "Custom trigger"),
        "the closure content lives inside the trigger"
    );
    app.world_mut().trigger(Activate { entity: button });
    app.update();
    assert!(
        app.world()
            .get::<bevy_ui_material::components::selection::Md3MenuState>(menu)
            .expect("menu state")
            .is_open(),
        "the custom-child trigger toggles its menu"
    );

    let (empty_button, empty_menu) = {
        let mut commands = app.world_mut().commands();
        Md3PopupMenuButton::new().spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    app.world_mut().trigger(Activate {
        entity: empty_button,
    });
    app.update();
    assert!(
        !app.world()
            .get::<bevy_ui_material::components::selection::Md3MenuState>(empty_menu)
            .expect("empty menu state")
            .is_open(),
        "an itemless popup button does not open an empty panel"
    );
}

#[test]
fn menu_bar_sections_toggle_independently_and_hover_switches() {
    // WP-12/FE-MenuBar + re-audit M1: sections toggle independently,
    // opening one closes the sibling, and hovering a sibling while
    // open switches (the `MenuBar` sibling hover gate,
    // `menu_anchor.dart:1275-1280`). Hover with nothing open opens
    // nothing; an empty section's trigger is disabled.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (bar, pairs) = {
        let mut commands = app.world_mut().commands();
        Md3MenuBar::new()
            .labeled_section(
                "File",
                [
                    Md3MenuItem::new("new", "New"),
                    Md3MenuItem::new("open", "Open"),
                ],
            )
            .labeled_section("Edit", [Md3MenuItem::new("undo", "Undo")])
            .section(Md3MenuBarSection::new("Help"))
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    assert_eq!(pairs.len(), 3);
    assert_eq!(
        app.world()
            .get::<Node>(bar)
            .expect("bar node")
            .flex_direction,
        FlexDirection::Row,
        "section triggers lay out in a horizontal row"
    );
    let (file_trigger, file_menu) = pairs[0];
    let (edit_trigger, edit_menu) = pairs[1];
    let (help_trigger, help_menu) = pairs[2];
    let is_open = |app: &bevy::app::App, menu: Entity| {
        app.world()
            .get::<bevy_ui_material::components::selection::Md3MenuState>(menu)
            .expect("menu state")
            .is_open()
    };
    let open_section = |app: &bevy::app::App| {
        app.world()
            .get::<Md3MenuBarState>(bar)
            .expect("bar state")
            .open_section
    };
    let file_cancelled = observe_menu_cancelled(&mut app, file_menu);

    // Hover with nothing open opens nothing.
    app.world_mut().trigger(PointerOver {
        entity: file_trigger,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    assert!(!is_open(&app, file_menu));
    assert_eq!(open_section(&app), None);

    // Activate File: opens File only.
    app.world_mut().trigger(Activate {
        entity: file_trigger,
    });
    app.update();
    assert!(is_open(&app, file_menu));
    assert!(!is_open(&app, edit_menu));
    assert_eq!(open_section(&app), Some(0));

    // Hover Edit while File is open: switches, File cancels once.
    app.world_mut().trigger(PointerOver {
        entity: edit_trigger,
        pointer: pointer(),
        hit: hit_data(),
    });
    app.update();
    assert!(!is_open(&app, file_menu), "the sibling panel closes");
    assert!(is_open(&app, edit_menu), "the hovered sibling opens");
    assert_eq!(open_section(&app), Some(1));
    assert_eq!(*file_cancelled.lock().expect("cancel log"), vec![file_menu]);

    // Toggle Edit closed; bar state clears.
    app.world_mut().trigger(Activate {
        entity: edit_trigger,
    });
    app.update();
    assert!(!is_open(&app, edit_menu));
    assert_eq!(open_section(&app), None);

    // The empty Help section is disabled and never opens.
    assert!(app.world().get::<Md3Disabled>(help_trigger).is_some());
    app.world_mut().trigger(Activate {
        entity: help_trigger,
    });
    app.update();
    assert!(!is_open(&app, help_menu));
    assert_eq!(open_section(&app), None);
}

#[test]
fn submenu_button_standalone_toggles_and_empty_is_disabled() {
    // WP-12: `Md3SubmenuButton` is the standalone composite
    // (`menu_anchor.dart:1750-1790`); empty panels disable the
    // trigger (`menu_anchor.dart:1887`).
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let (trigger, menu) = {
        let mut commands = app.world_mut().commands();
        Md3SubmenuButton::new("Share")
            .items([Md3MenuItem::new("link", "Copy link")])
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    assert!(has_text(&app, trigger, "Share"));
    let cancelled = observe_menu_cancelled(&mut app, menu);

    app.world_mut().trigger(Activate { entity: trigger });
    app.update();
    assert!(
        app.world()
            .get::<bevy_ui_material::components::selection::Md3MenuState>(menu)
            .expect("menu state")
            .is_open()
    );
    app.world_mut().trigger(Activate { entity: trigger });
    app.update();
    assert!(
        !app.world()
            .get::<bevy_ui_material::components::selection::Md3MenuState>(menu)
            .expect("menu state")
            .is_open()
    );
    assert_eq!(*cancelled.lock().expect("cancel log"), vec![menu]);

    let (empty_trigger, empty_menu) = {
        let mut commands = app.world_mut().commands();
        Md3SubmenuButton::new("Empty").spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    assert!(app.world().get::<Md3Disabled>(empty_trigger).is_some());
    app.world_mut().trigger(Activate {
        entity: empty_trigger,
    });
    app.update();
    assert!(
        !app.world()
            .get::<bevy_ui_material::components::selection::Md3MenuState>(empty_menu)
            .expect("empty menu state")
            .is_open()
    );
}

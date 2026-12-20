use super::common::{
    assert_close, children_of, current_theme, node, painted_of, root, test_app, tick,
};

use super::{
    click_pointer, custom_child, hover, observe_activate, observe_toggled, press_pointer,
    release_pointer, shadow_y,
};

use std::sync::atomic::Ordering;

use std::time::Duration;

use bevy::prelude::Val;

/// Returns the layout `Display` of `entity`'s root node (menu members and
/// the collapsed extended-FAB label leave layout with `Display::None`,
/// re-audit B03 — read on the entity itself, never the painted surface).
fn display_of(app: &bevy::app::App, entity: bevy::ecs::entity::Entity) -> bevy::ui::Display {
    app.world()
        .entity(entity)
        .get::<bevy::prelude::Node>()
        .expect("node")
        .display
}

use bevy::ui::{BoxShadow, UiRect};

use bevy_ui_material::components::actions::{
    ExtendedFab, FabMenu, IconButton, Md3ButtonIcon, Md3ButtonSize, Md3ExtendedFab, Md3Fab,
    Md3FabMenu, Md3FabMenuState,
};

use bevy_ui_material::core::assets::Md3IconId;

use bevy_ui_material::effects::HOVER_ELEVATION_TRANSITION_SECS;

use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};

#[test]
fn fab_menu_opens_and_closes_through_pointer_activation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let menu = {
        let mut commands = app.world_mut().commands();
        Md3FabMenu::new()
            .action(Md3IconId::Edit, "Edit")
            .action(Md3IconId::Delete, "Delete")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let (trigger, close, actions) = {
        let spec = app.world().entity(menu).get::<FabMenu>().expect("fab menu");
        (
            spec.trigger,
            spec.close.expect("close"),
            spec.actions.clone(),
        )
    };
    assert_eq!(actions.len(), 2);
    // Flutter's `_FabMenu` close button is the default medium icon button, so
    // the maintained four-slot column is 260 dp tall like the reference.
    assert_eq!(
        app.world()
            .entity(close)
            .get::<IconButton>()
            .expect("close spec")
            .size,
        Md3ButtonSize::Medium
    );
    let toggles = observe_toggled(&mut app, menu);

    // Closed menu: only the trigger is displayed; the other slots leave
    // layout with `Display::None` (re-audit B03, `set_displayed` in
    // `fab.rs`).
    assert_eq!(display_of(&app, trigger), bevy::ui::Display::Flex);
    assert_eq!(display_of(&app, close), bevy::ui::Display::None);
    for action in &actions {
        assert_eq!(display_of(&app, *action), bevy::ui::Display::None);
    }

    // Trigger activation opens the menu and swaps trigger/action visibility
    // (`apply_fab_menu_open`, `fab.rs:749-776`, observer `fab.rs:778-807`).
    click_pointer(&mut app, trigger);
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true]);
    assert!(
        app.world()
            .entity(menu)
            .get::<Md3FabMenuState>()
            .expect("menu state")
            .open
    );
    assert_eq!(display_of(&app, trigger), bevy::ui::Display::None);
    assert_eq!(display_of(&app, close), bevy::ui::Display::Flex);
    for action in &actions {
        assert_eq!(display_of(&app, *action), bevy::ui::Display::Flex);
    }

    // Activating an action closes the menu (`fab.rs:838-865`).
    click_pointer(&mut app, actions[0]);
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true, false]);
    assert!(
        !app.world()
            .entity(menu)
            .get::<Md3FabMenuState>()
            .expect("menu state")
            .open
    );
    assert_eq!(display_of(&app, actions[0]), bevy::ui::Display::None);

    // Re-open and close through the dedicated close button.
    click_pointer(&mut app, trigger);
    click_pointer(&mut app, close);
    assert_eq!(
        *toggles.lock().expect("toggle log"),
        vec![true, false, true, false]
    );
    assert!(
        !app.world()
            .entity(menu)
            .get::<Md3FabMenuState>()
            .expect("menu state")
            .open
    );

    // A disabled menu never opens, not even through the trigger
    // (`ButtonPlugin` gate plus `menu.disabled`, `fab.rs:797-799`).
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3FabMenu::new()
            .disabled(true)
            .action(Md3IconId::Edit, "Edit")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let disabled_trigger = app
        .world()
        .entity(disabled)
        .get::<FabMenu>()
        .expect("disabled menu")
        .trigger;
    let disabled_toggles = observe_toggled(&mut app, disabled);
    let disabled_activations = observe_activate(&mut app, disabled_trigger);
    click_pointer(&mut app, disabled_trigger);
    assert_eq!(disabled_activations.load(Ordering::SeqCst), 0);
    assert!(disabled_toggles.lock().expect("toggle log").is_empty());
    assert!(
        !app.world()
            .entity(disabled)
            .get::<Md3FabMenuState>()
            .expect("disabled menu state")
            .open
    );
}

#[test]
fn extended_fab_collapses_and_expands_on_activation() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let fab = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Task")
            .collapsible(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let label = app
        .world()
        .entity(fab)
        .get::<ExtendedFab>()
        .expect("extended fab")
        .label_entity;
    let toggles = observe_toggled(&mut app, fab);

    // Expanded by default: `Val::Auto` width, visible label
    // (`fab.rs:461-466,488-492`).
    assert_eq!(node(&app, fab).width, Val::Auto);
    assert_eq!(display_of(&app, label), bevy::ui::Display::Flex);

    // Activation collapses to an icon-only square and hides the label
    // (`on_extended_fab_activate`, `fab.rs:498-532`).
    click_pointer(&mut app, fab);
    let collapsed = app
        .world()
        .entity(fab)
        .get::<ExtendedFab>()
        .expect("extended fab");
    assert!(!collapsed.expanded);
    assert_eq!(*toggles.lock().expect("toggle log"), vec![false]);
    assert_eq!(node(&app, fab).width, Val::Px(collapsed.size.height_dp()));
    assert_eq!(node(&app, fab).padding, UiRect::ZERO);
    assert_eq!(display_of(&app, label), bevy::ui::Display::None);

    // A second activation expands it again.
    click_pointer(&mut app, fab);
    assert!(
        app.world()
            .entity(fab)
            .get::<ExtendedFab>()
            .expect("extended fab")
            .expanded
    );
    assert_eq!(*toggles.lock().expect("toggle log"), vec![false, true]);
    assert_eq!(node(&app, fab).width, Val::Auto);
    assert_eq!(display_of(&app, label), bevy::ui::Display::Flex);

    // Non-collapsible extended FABs keep the label on activation.
    let fixed = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Fixed").spawn(&mut commands, parent, &theme)
    };
    app.update();
    let fixed_toggles = observe_toggled(&mut app, fixed);
    click_pointer(&mut app, fixed);
    assert!(
        app.world()
            .entity(fixed)
            .get::<ExtendedFab>()
            .expect("fixed fab")
            .expanded
    );
    assert!(fixed_toggles.lock().expect("toggle log").is_empty());
}

#[test]
fn fab_accepts_an_arbitrary_child_entity() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let custom = custom_child(&mut app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .child(custom)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(children_of(&app, painted_of(&app, fab)), vec![custom]);
    assert!(app.world().get::<Md3ButtonIcon>(custom).is_none());
}

#[test]
fn fab_pressed_elevation_tweens_to_the_highlight_level() {
    // M3 FAB `highlightElevation` is 6 dp (`floating_action_button.dart`):
    // a lowered FAB (1 dp resting) rises to level 3 while pressed, tweened
    // over 200 ms like every other `Material` elevation change.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .lowered(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_eq!(
        *app.world()
            .entity(painted_of(&app, fab))
            .get::<ThemeElevation>()
            .expect("resting elevation"),
        ThemeElevation::new(ElevationLevel::Level1)
    );
    // Flutter's 1 dp umbra layer sits at y=2 (spread −1, blur 1).
    assert_close(shadow_y(&app, fab), 2.0, 1.0e-5, "lowered resting shadow");

    press_pointer(&mut app, fab);
    assert_eq!(
        *app.world()
            .entity(painted_of(&app, fab))
            .get::<ThemeElevation>()
            .expect("pressed elevation"),
        ThemeElevation::new(ElevationLevel::Level3),
        "pressed targets the 6 dp highlight elevation"
    );
    tick(&mut app, Duration::from_millis(100));
    // Half-way through the 200 ms tween the eased elevation is ≈4.9 dp,
    // bracketed by Flutter's 4 dp and 6 dp anchors (`kElevationToShadow`):
    // the umbra offset travels y=2 (4 dp) → y=3 (6 dp) and its blur
    // travels 4 (4 dp) → 5 (6 dp), so both read mid-tween here.
    let mid_y = shadow_y(&app, fab);
    assert!(
        mid_y > 2.0 && mid_y < 3.0,
        "mid-tween umbra offset interpolates the 4→6 dp anchors: {mid_y}"
    );
    let shadow = app
        .world()
        .get::<BoxShadow>(painted_of(&app, fab))
        .expect("pressed shadow");
    let Val::Px(mid_blur) = shadow.0[0].blur_radius else {
        panic!("shadow blur is not in pixels");
    };
    assert!(
        mid_blur > 4.0 && mid_blur < 5.0,
        "pressed shadow blur is mid-tween at 100 ms: {mid_blur}"
    );
    tick(&mut app, Duration::from_millis(100));
    // Flutter's 6 dp umbra layer also sits at y=3 (spread −1, blur 5).
    assert_close(shadow_y(&app, fab), 3.0, 1.0e-5, "highlight shadow at 6 dp");

    // Releasing while still hovering lands on the hover elevation (3 dp),
    // and leaving the widget restores the lowered resting elevation.
    release_pointer(&mut app, fab);
    tick(
        &mut app,
        Duration::from_secs_f32(HOVER_ELEVATION_TRANSITION_SECS),
    );
    assert_eq!(
        *app.world()
            .entity(painted_of(&app, fab))
            .get::<ThemeElevation>()
            .expect("hover elevation"),
        ThemeElevation::new(ElevationLevel::Level2)
    );
    // Flutter's 3 dp umbra layer sits at y=3 (spread −2, blur 1).
    assert_close(shadow_y(&app, fab), 3.0, 1.0e-5, "hover shadow at 3 dp");
    hover(&mut app, fab, false);
    tick(
        &mut app,
        Duration::from_secs_f32(HOVER_ELEVATION_TRANSITION_SECS),
    );
    assert_close(shadow_y(&app, fab), 2.0, 1.0e-5, "resting shadow restored");
}

/// A closed fab menu keeps its action items out of the tab ring, and a
/// full open→close cycle also removes the close button's stop.
///
/// The close button's spawn-time stop is covered separately by
/// `fab_menu_close_button_not_tab_stop_when_closed_at_spawn`.
#[test]
fn fab_menu_closed_items_not_focusable() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3FabMenu::new()
            .action(Md3IconId::Edit, "Edit")
            .action(Md3IconId::Delete, "Delete")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let (trigger, close, actions) = {
        let spec = app.world().entity(menu).get::<FabMenu>().expect("fab menu");
        (
            spec.trigger,
            spec.close.expect("close"),
            spec.actions.clone(),
        )
    };
    let has_tab_stop = |app: &bevy::app::App, entity: bevy::ecs::entity::Entity| {
        app.world()
            .get::<bevy::input_focus::tab_navigation::TabIndex>(entity)
            .is_some()
    };

    for action in &actions {
        assert!(
            !has_tab_stop(&app, *action),
            "closed menu actions are not tab stops"
        );
    }
    assert!(
        has_tab_stop(&app, trigger),
        "the trigger is the closed menu's tab stop"
    );

    // Open: actions and close join the ring, the trigger leaves it.
    click_pointer(&mut app, trigger);
    assert!(
        app.world()
            .entity(menu)
            .get::<Md3FabMenuState>()
            .expect("menu state")
            .open
    );
    for action in &actions {
        assert!(
            has_tab_stop(&app, *action),
            "open menu actions join the tab ring"
        );
    }
    assert!(has_tab_stop(&app, close), "open close button is a tab stop");

    // Close again: every menu item leaves the ring.
    click_pointer(&mut app, close);
    assert!(
        !app.world()
            .entity(menu)
            .get::<Md3FabMenuState>()
            .expect("menu state")
            .open
    );
    for action in &actions {
        assert!(
            !has_tab_stop(&app, *action),
            "re-closed menu actions leave the tab ring"
        );
    }
    assert!(
        !has_tab_stop(&app, close),
        "the re-closed menu's close button leaves the tab ring"
    );
    assert!(has_tab_stop(&app, trigger), "the trigger is a stop again");
}

/// A menu spawned closed must not leave its (hidden) close button in the
/// tab ring: the close button is an ordinary icon button at spawn, so the
/// spawn path has to strip the tab stop the icon-button repaint installs,
/// exactly as it already does for the action items.
#[test]
fn fab_menu_close_button_not_tab_stop_when_closed_at_spawn() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3FabMenu::new()
            .action(Md3IconId::Edit, "Edit")
            .action(Md3IconId::Delete, "Delete")
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();

    let (trigger, close) = {
        let spec = app.world().entity(menu).get::<FabMenu>().expect("fab menu");
        (spec.trigger, spec.close.expect("close"))
    };
    assert!(
        app.world()
            .get::<bevy::input_focus::tab_navigation::TabIndex>(trigger)
            .is_some(),
        "the trigger is the closed menu's tab stop"
    );
    assert!(
        app.world()
            .get::<bevy::input_focus::tab_navigation::TabIndex>(close)
            .is_none(),
        "the close button of a menu spawned closed carries no TabIndex"
    );
}

/// Flutter paints a disabled FAB exactly like an enabled one — only ink and
/// focus are withheld (`floating_action_button.dart:518-522,779-813`).
#[test]
fn disabled_fab_paints_enabled_colours() {
    use bevy_ui_material::foundations::color::SemanticToken;
    use bevy_ui_material::foundations::theme::ThemeBackgroundColor;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(
        app.world()
            .entity(painted_of(&app, fab))
            .get::<ThemeBackgroundColor>()
            .map(|binding| binding.0),
        Some(SemanticToken::PrimaryContainer),
        "a disabled FAB keeps its enabled container role"
    );
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(painted_of(&app, fab))
            .map(|level| level.level),
        Some(ElevationLevel::Level3),
        "a disabled FAB keeps its level-3 elevation binding"
    );
}

/// The framework button size is the enum default (`64x40` minimumSize).
#[test]
fn button_size_default_is_baseline() {
    assert_eq!(Md3ButtonSize::default(), Md3ButtonSize::Baseline);
}

/// WP-5: an RTL extended FAB swaps its start padding to the right edge
/// (`floating_action_button.dart:831` directional padding).
#[test]
fn rtl_extended_fab_swaps_start_padding() {
    use bevy_ui_material::LayoutDirection;

    let mut app = test_app();
    let parent = root(&mut app);
    let mut theme = current_theme(&app);
    theme.direction = LayoutDirection::Rtl;
    app.world_mut().insert_resource(theme.clone());
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create").spawn(&mut commands, parent, &theme)
    };
    app.update();

    let node = node(&app, fab);
    assert_eq!(
        node.flex_direction,
        bevy::prelude::FlexDirection::RowReverse
    );
    assert_eq!(node.padding.right, Val::Px(16.0));
    assert_eq!(node.padding.left, Val::Px(20.0));
}

/// WP-8: only collapsible extended FABs expose toggle semantics.
#[test]
fn extended_fab_toggle_meta_only_when_collapsible() {
    use bevy_ui_material::core::a11y::Md3A11yMeta;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let plain = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create").spawn(&mut commands, parent, &theme)
    };
    let collapsible = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::new(Md3IconId::Add, "Create")
            .collapsible(true)
            .expanded(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let plain_meta = app.world().get::<Md3A11yMeta>(plain).expect("meta");
    assert!(!plain_meta.selected);
    assert!(plain_meta.toggled.is_none());
    let collapsible_meta = app.world().get::<Md3A11yMeta>(collapsible).expect("meta");
    assert!(collapsible_meta.selected);
    assert!(collapsible_meta.toggled.is_some());
}

/// WP-10: per-state elevation overrides land on the resting binding, the
/// pressed binding, the hover binding, and the disabled colour row.
///
/// Since WP-3 every override resolves through the one `Md3BaseElevation`
/// binding (hover included); the legacy exclusive `Md3HoverElevation`
/// channel is no longer attached to a FAB.
#[test]
fn fab_elevation_overrides_apply_per_state() {
    use bevy_ui_material::components::actions::Md3HoverElevation;
    use bevy_ui_material::effects::state_layer::Md3BaseElevation;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let styled = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .elevation(ElevationLevel::Level2)
            .pressed_elevation(ElevationLevel::Level4)
            .spawn(&mut commands, parent, &theme)
    };
    let hovered = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .hover_elevation(ElevationLevel::Level4)
            .spawn(&mut commands, parent, &theme)
    };
    let disabled_styled = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .disabled_elevation(ElevationLevel::Level1)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert_eq!(
        app.world()
            .get::<ThemeElevation>(painted_of(&app, styled))
            .expect("elevation")
            .level,
        ElevationLevel::Level2
    );
    assert_eq!(
        app.world()
            .get::<Md3BaseElevation>(styled)
            .expect("base elevation")
            .pressed,
        Some(ElevationLevel::Level4)
    );
    let hover_binding = app
        .world()
        .get::<Md3BaseElevation>(hovered)
        .expect("hover elevation binding");
    assert_eq!(hover_binding.hover, Some(ElevationLevel::Level4));
    assert_eq!(
        hover_binding.pressed,
        Some(ElevationLevel::Level3),
        "an explicit hover level keeps the 6 dp pressed default"
    );
    assert_eq!(
        hover_binding.focused,
        Some(ElevationLevel::Level3),
        "and the 6 dp focused default"
    );
    assert!(
        app.world().get::<Md3HoverElevation>(hovered).is_none(),
        "the FAB no longer uses the exclusive hover channel"
    );
    assert_eq!(
        app.world()
            .get::<ThemeElevation>(painted_of(&app, disabled_styled))
            .expect("elevation")
            .level,
        ElevationLevel::Level1,
        "the disabled elevation override replaces the resting level"
    );
}

/// WP-3 / re-audit A05: with `hoverElevation` set explicitly, pressed
/// still wins over hovered (the legacy hover channel dropped the pressed
/// level), focused alone paints its level, and a spec mutation through
/// the `Changed` sync keeps every per-state level.
#[test]
fn fab_explicit_hover_elevation_keeps_pressed_focused_and_disabled_levels() {
    use bevy::input_focus::{FocusCause, InputFocus};
    use bevy_ui_material::components::actions::Fab;
    use bevy_ui_material::effects::state_layer::Md3BaseElevation;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .elevation(ElevationLevel::Level1)
            .hover_elevation(ElevationLevel::Level4)
            .pressed_elevation(ElevationLevel::Level3)
            .focused_elevation(ElevationLevel::Level2)
            .disabled_elevation(ElevationLevel::Level1)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let binding = app
        .world()
        .get::<Md3BaseElevation>(fab)
        .expect("base elevation binding");
    assert_eq!(binding.level, ElevationLevel::Level1);
    assert_eq!(binding.hover, Some(ElevationLevel::Level4));
    assert_eq!(binding.pressed, Some(ElevationLevel::Level3));
    assert_eq!(binding.focused, Some(ElevationLevel::Level2));
    assert_eq!(binding.disabled, Some(ElevationLevel::Level1));

    let painted_level = |app: &bevy::app::App| {
        app.world()
            .get::<ThemeElevation>(painted_of(app, fab))
            .expect("painted elevation")
            .level
    };

    // Hovered alone paints the explicit hover level (8 dp).
    hover(&mut app, fab, true);
    assert_eq!(painted_level(&app), ElevationLevel::Level4);

    // Pressed while hovered paints the pressed level (6 dp), not hover.
    press_pointer(&mut app, fab);
    tick(
        &mut app,
        Duration::from_secs_f32(HOVER_ELEVATION_TRANSITION_SECS),
    );
    assert_eq!(
        painted_level(&app),
        ElevationLevel::Level3,
        "pressed wins over the explicit hover level"
    );
    release_pointer(&mut app, fab);

    // Focused alone (no hover, no press) paints the focused level.
    hover(&mut app, fab, false);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(fab, FocusCause::Navigated);
    tick(&mut app, Duration::ZERO);
    assert_eq!(painted_level(&app), ElevationLevel::Level2);

    // A programmatic disabled mutation repaints through the sync: the
    // binding keeps its per-state levels and the painted elevation drops
    // to the disabled level.
    app.world_mut()
        .entity_mut(fab)
        .get_mut::<Fab>()
        .expect("fab spec")
        .disabled = true;
    tick(&mut app, Duration::ZERO);
    let binding = app
        .world()
        .get::<Md3BaseElevation>(fab)
        .expect("base elevation binding after sync");
    assert_eq!(binding.pressed, Some(ElevationLevel::Level3));
    assert_eq!(binding.focused, Some(ElevationLevel::Level2));
    assert_eq!(binding.hover, Some(ElevationLevel::Level4));
    assert_eq!(painted_level(&app), ElevationLevel::Level1);
}

/// WP-10: a label-only extended FAB spawns no icon entity and pads its
/// start edge by 20 dp.
#[test]
fn label_only_extended_fab_has_no_icon_and_wide_start_padding() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3ExtendedFab::text_only("Create").spawn(&mut commands, parent, &theme)
    };
    app.update();

    let spec = app.world().get::<ExtendedFab>(fab).expect("spec");
    assert!(spec.icon.is_none());
    let node = node(&app, fab);
    assert_eq!(node.padding.left, Val::Px(20.0));
    assert_eq!(node.padding.right, Val::Px(20.0));
    let has_glyph = {
        let mut stack = vec![fab];
        let mut found = false;
        while let Some(entity) = stack.pop() {
            if app.world().get::<Md3ButtonIcon>(entity).is_some() {
                found = true;
                break;
            }
            if let Some(children) = app.world().get::<bevy::prelude::Children>(entity) {
                stack.extend(children.iter().copied());
            }
        }
        found
    };
    assert!(!has_glyph, "label-only extended FAB paints no icon glyph");
}

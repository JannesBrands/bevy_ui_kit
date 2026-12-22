use super::common::{
    a11y_meta, activate, children_of, current_theme, has_text, menu_state, observe_dismissed, root,
    test_app, tick,
};

use super::{click_pointer, descendants, observe_activate, observe_selection, press_pointer};

use std::assert_matches;
use std::sync::atomic::Ordering;

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use std::time::Duration;

use bevy::prelude::{Node, Text, Vec2};
use bevy::text::TextColor;

use bevy::ui::{
    BackgroundColor, Display, InteractionDisabled, PositionType, Pressed, UiTransform, Val,
};

use bevy_ui_material::components::selection::{
    Md3DropdownMenu, Md3DropdownMenuState, Md3Menu, Md3MenuAnchor, Md3MenuItem, Md3MenuState,
};

use bevy_ui_material::core::a11y::Md3KeyboardDismissed;

use bevy_ui_material::core::assets::{Md3IconId, material_symbol_glyph};
use bevy_ui_material::core::events::{DismissReason, Md3TextChanged};

use bevy_ui_material::core::states::Md3Disabled;

use bevy_ui_material::{Md3ScrollViewport, MenuItem, MenuPopup};

#[test]
fn menu_spawn_open_close_and_visibility_snapshot() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let open = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .items([
                Md3MenuItem::new("edit", "Edit"),
                Md3MenuItem::new("delete", "Delete").disabled(),
            ])
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    let closed = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(Md3MenuItem::new("open", "Open"))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // `MenuPlugin` provides the native popup widget; the crate's builder only
    // spawns `MenuPopup` and the item rows (`sliders_menus.rs:1225-1328`).
    assert_matches!(app.world().entity(open).get::<MenuPopup>(), Some(_));
    assert_eq!(
        app.world().get::<Node>(open).expect("menu node").display,
        Display::Flex
    );
    assert_eq!(
        app.world().get::<Node>(closed).expect("menu node").display,
        Display::None
    );

    let rows: Vec<Entity> = children_of(&app, open)
        .into_iter()
        .filter(|child| app.world().get::<MenuItem>(*child).is_some())
        .collect();
    assert_eq!(rows.len(), 2);
    assert!(
        app.world()
            .entity(rows[0])
            .get::<InteractionDisabled>()
            .is_none(),
        "the enabled row accepts input"
    );
    assert!(
        app.world()
            .entity(rows[1])
            .get::<InteractionDisabled>()
            .is_some()
    );
    assert_matches!(app.world().entity(rows[1]).get::<Md3Disabled>(), Some(_));
    assert!(a11y_meta(&app, rows[1]).disabled);
    assert_eq!(a11y_meta(&app, rows[0]).label.as_deref(), Some("Edit"));

    // `Md3MenuState::open` is mirrored into `Node::display` by
    // `sync_menu_display_system`, so a close through the state hides the popup
    // (`sliders_menus.rs` `sync_menu_display_system`).
    app.world_mut()
        .get_mut::<Md3MenuState>(open)
        .expect("menu state")
        .close();
    app.update();
    let state = menu_state(&app, open);
    assert!(!state.is_open());
    // Closing runs the 150 ms reverse (`menu_anchor.dart:95`): the surface
    // stays mounted while it shrinks and unmounts at the settle.
    assert_eq!(
        app.world().get::<Node>(open).expect("menu node").display,
        Display::Flex,
        "a state close keeps the surface mounted during the closing run"
    );
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(
        app.world().get::<Node>(open).expect("menu node").display,
        Display::None,
        "a settled close unmounts the surface"
    );

    // Reopening the state entry restores the popup in the same way.
    app.world_mut()
        .get_mut::<Md3MenuState>(open)
        .expect("menu state")
        .open();
    app.update();
    assert_eq!(
        app.world().get::<Node>(open).expect("menu node").display,
        Display::Flex
    );
}

#[test]
fn dropdown_menu_panel_overlays_instead_of_flowing() {
    // Flutter's `MenuAnchor` paints the dropdown popup in an overlay below
    // the field (`dropdown_menu.dart:1316`), so opening it never grows the
    // dropdown root. The panel is absolutely positioned; inline
    // (`Parent`-anchored) menu previews stay in flow like the gallery's.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Alpha")
            .items([
                Md3MenuItem::new("a", "Alpha"),
                Md3MenuItem::new("b", "Beta"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    let inline = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(Md3MenuItem::new("a", "Alpha"))
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let panel = app
        .world()
        .get::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .menu;
    assert_eq!(
        app.world()
            .get::<Node>(panel)
            .expect("panel node")
            .position_type,
        PositionType::Absolute,
        "the dropdown popup overlays its anchor"
    );
    assert_eq!(
        app.world()
            .get::<Node>(inline)
            .expect("inline node")
            .position_type,
        PositionType::Relative,
        "inline menu previews stay in flow"
    );
}

#[test]
fn menu_item_click_activates_once_and_dismisses() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .items([
                Md3MenuItem::new("edit", "Edit"),
                Md3MenuItem::new("delete", "Delete").disabled(),
            ])
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let rows: Vec<Entity> = children_of(&app, menu)
        .into_iter()
        .filter(|child| app.world().get::<MenuItem>(*child).is_some())
        .collect();
    let (enabled, disabled) = (rows[0], rows[1]);

    let activations = observe_activate(&mut app, enabled);
    let dismissals = observe_dismissed(&mut app, menu);
    let selections = observe_selection(&mut app, menu);

    // Pressing a row sets `Pressed`; the disabled row ignores the press
    // (`bevy_ui_widgets-0.20.1/src/menu.rs:365-389`).
    press_pointer(&mut app, enabled);
    assert_matches!(app.world().entity(enabled).get::<Pressed>(), Some(_));
    press_pointer(&mut app, disabled);
    assert_matches!(app.world().entity(disabled).get::<Pressed>(), None);

    click_pointer(&mut app, enabled);
    assert_matches!(app.world().entity(enabled).get::<Pressed>(), None);
    assert_eq!(
        activations.load(Ordering::SeqCst),
        1,
        "a row carries only the `MenuItem` widget, so one click activates it once"
    );

    click_pointer(&mut app, disabled);
    assert_eq!(
        activations.load(Ordering::SeqCst),
        1,
        "the disabled row emits no activation"
    );

    // `menu_item_on_pointer_click` triggers `MenuEvent { CloseAll }`
    // (`menu.rs:351-360`); the crate observer records the selected entry,
    // closes the surface, mirrors `display`, and emits `Md3Dismissed`.
    let state = menu_state(&app, menu);
    assert!(!state.is_open());
    assert_eq!(state.selected_index, Some(0));
    assert_eq!(
        state.selected_item().map(|item| item.id.as_str()),
        Some("edit")
    );
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::Action]
    );
    assert_eq!(*selections.lock().expect("selection log"), vec![0]);
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").display,
        Display::Flex,
        "the dismissed surface stays mounted through its closing run"
    );
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").display,
        Display::None,
        "the settled closing run unmounts the surface"
    );
}

#[test]
fn menu_state_methods_open_submenu_dismiss() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(Md3MenuItem::new("open", "Open"))
            .item(Md3MenuItem::new("recent", "Recent").disabled())
            .item(Md3MenuItem::new("settings", "Settings"))
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let mut state = menu_state(&app, menu);
    assert!(!state.is_open());
    state.open_at(Md3MenuAnchor::Entity(menu));
    assert!(state.is_open());
    assert!(state.anchor.is_dropdown());
    assert!(state.push_submenu(0));
    assert_eq!(state.active_submenu(), Some(0));
    // Disabled entries cannot open a submenu (`sliders_menus.rs:1049-1066`).
    assert!(!state.push_submenu(1));
    assert_eq!(state.submenu_depth(), 1);
    assert_eq!(state.pop_submenu(), Some(0));

    state.selected_index = Some(2);
    assert_eq!(
        state.selected_item().map(|item| item.id.as_str()),
        Some("settings")
    );

    let dismissed = state.dismiss(menu, DismissReason::Escape);
    assert_eq!(dismissed.reason, DismissReason::Escape);
    assert!(!state.is_open());
    assert_eq!(state.submenu_depth(), 0);

    // `dismissed_event` builds the payload without touching the state
    // (`sliders_menus.rs:1093-1097`).
    state.open_at(Md3MenuAnchor::Cursor(Vec2::new(4.0, 9.0)));
    assert!(state.anchor.is_context_menu());
    let event = Md3MenuState::dismissed_event(menu, DismissReason::OutsideClick);
    assert_eq!(event.reason, DismissReason::OutsideClick);
    assert!(state.is_open());

    // A disabled menu rejects submenu navigation entirely.
    let disabled = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(Md3MenuItem::new("open", "Open"))
            .disabled()
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(
        app.world()
            .entity(disabled)
            .get::<InteractionDisabled>()
            .is_some()
    );
    assert_matches!(app.world().entity(disabled).get::<Md3Disabled>(), Some(_));
    let mut state = menu_state(&app, disabled);
    assert!(!state.push_submenu(0));
    assert_eq!(state.submenu_depth(), 0);
}

// ---------------------------------------------------------------------------
// Date picker
// ---------------------------------------------------------------------------

#[test]
fn menu_escape_closes_the_surface_and_reports_the_reason() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(Md3MenuItem::new("first", "First"))
            .item(Md3MenuItem::new("second", "Second"))
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert!(menu_state(&app, menu).open);

    let dismissals = observe_dismissed(&mut app, menu);
    let row = children_of(&app, menu)[0];
    app.world_mut()
        .trigger(Md3KeyboardDismissed { entity: row });
    app.update();

    assert!(!menu_state(&app, menu).open, "Escape closes the menu");
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::Escape]
    );
    // The surface stays mounted for the 150 ms closing run
    // (`menu_anchor.dart:95`) and only unmounts once it settles.
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").display,
        Display::Flex,
        "the closing surface stays mounted mid-close"
    );
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").display,
        Display::None,
        "the display sync mirrors the settled closed state"
    );
}

#[test]
fn menu_items_render_leading_trailing_shortcut_and_submenu_icons() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .items([
                Md3MenuItem::new("open", "Open")
                    .leading_icon("home")
                    .trailing_icon("edit")
                    .shortcut("Ctrl+O"),
                Md3MenuItem::new("more", "More").submenu(),
            ])
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let rows: Vec<Entity> = children_of(&app, menu)
        .into_iter()
        .filter(|child| app.world().get::<MenuItem>(*child).is_some())
        .collect();
    assert_eq!(rows.len(), 2);

    assert!(has_text(
        &app,
        rows[0],
        material_symbol_glyph(&Md3IconId::Custom("home".to_owned()))
    ));
    assert!(has_text(&app, rows[0], "Ctrl+O"));
    assert!(has_text(
        &app,
        rows[0],
        material_symbol_glyph(&Md3IconId::Custom("edit".to_owned()))
    ));
    assert!(
        has_text(
            &app,
            rows[1],
            material_symbol_glyph(&Md3IconId::ChevronRight)
        ),
        "submenu entries paint the chevron_right affordance"
    );
}

#[test]
fn dropdown_menu_opens_selects_and_writes_the_label_back() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Select")
            .items([
                Md3MenuItem::new("new", "New"),
                Md3MenuItem::new("open", "Open"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let trigger = children_of(&app, dropdown)
        .into_iter()
        .find(|child| app.world().get::<MenuPopup>(*child).is_none())
        .expect("dropdown trigger");
    let menu = children_of(&app, dropdown)
        .into_iter()
        .find(|child| app.world().get::<MenuPopup>(*child).is_some())
        .expect("dropdown menu");
    assert!(has_text(&app, trigger, "Select"));
    // WP-8/DD2+SE3: the caret is a separate Activate button sibling of
    // the text field, not a glyph inside the trigger subtree.
    let caret = descendants(&app, dropdown)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Text>(*entity)
                .is_some_and(|text| text.0 == "\u{E5C5}")
        })
        .expect("dropdown caret button");
    assert!(has_text(&app, dropdown, "\u{E5C5}"), "closed caret");

    activate(&mut app, caret);
    assert!(menu_state(&app, menu).is_open());
    assert!(
        app.world()
            .get::<Md3DropdownMenuState>(dropdown)
            .expect("dropdown state")
            .open
    );
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").display,
        Display::Flex
    );
    // The caret rotates with the menu's 500 ms opening controller instead of
    // swapping glyphs: settled open it has turned a half revolution and the
    // drop-down glyph itself is unchanged. (The click that opened the menu
    // already consumed part of the run, so tick past the full 500 ms.)
    for _ in 0..6 {
        tick(&mut app, Duration::from_millis(125));
    }
    let rotation = app
        .world()
        .get::<UiTransform>(caret)
        .expect("caret transform")
        .rotation
        .as_radians();
    assert!(
        (rotation.abs() - core::f32::consts::PI).abs() < 0.01,
        "the settled-open caret is rotated 180 degrees, got {rotation}"
    );

    let row = children_of(&app, menu)
        .into_iter()
        .find(|child| app.world().get::<MenuItem>(*child).is_some())
        .expect("first dropdown entry");
    let selections = observe_selection(&mut app, menu);
    click_pointer(&mut app, row);
    let state = app
        .world()
        .get::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .clone();
    assert_eq!(state.selected_index, Some(0));
    // WP-8/DD2: `label` stays the floating label; the value is `text`.
    assert_eq!(state.text, "New");
    assert_eq!(state.label, "Select");
    assert!(!state.open, "selecting an entry closes the menu");
    assert_eq!(*selections.lock().expect("selection log"), vec![0]);
    assert!(has_text(&app, trigger, "New"));
    assert!(
        has_text(&app, dropdown, "\u{E5C5}"),
        "caret resets when closed"
    );
    // The caret rotation unwinds with the 150 ms closing run.
    tick(&mut app, Duration::from_millis(75));
    tick(&mut app, Duration::from_millis(75));
    let rotation = app
        .world()
        .get::<UiTransform>(caret)
        .expect("caret transform")
        .rotation
        .as_radians();
    assert!(
        rotation.abs() < 0.01,
        "the settled-closed caret is back at zero rotation, got {rotation}"
    );
}

// ---------------------------------------------------------------------------
// Per-control transition curves (T057/T058)
// ---------------------------------------------------------------------------

#[test]
fn menu_open_close_transition_shapes_height_opacity_and_item_fades() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .items([
                Md3MenuItem::new("first", "First"),
                Md3MenuItem::new("second", "Second"),
                Md3MenuItem::new("third", "Third"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Full height: 16 dp padding + three 48 dp rows, no gaps.
    const FULL_HEIGHT_DP: f32 = 160.0;
    let height_dp = |app: &App| match app.world().get::<Node>(menu).expect("menu node").height {
        Val::Px(height) => height,
        other => panic!("expected px height, got {other:?}"),
    };
    let surface_alpha = |app: &App| {
        app.world()
            .get::<BackgroundColor>(menu)
            .expect("menu background")
            .0
            .alpha()
    };
    let rows: Vec<Entity> = children_of(&app, menu)
        .into_iter()
        .filter(|child| app.world().get::<MenuItem>(*child).is_some())
        .collect();
    assert_eq!(rows.len(), 3);
    let label_alpha = |app: &App, row: Entity| {
        let label = children_of(app, row)[0];
        app.world()
            .get::<TextColor>(label)
            .expect("label color")
            .0
            .alpha()
    };

    app.world_mut()
        .get_mut::<Md3MenuState>(menu)
        .expect("menu state")
        .open();
    app.update();
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").display,
        Display::Flex,
        "opening mounts the surface immediately"
    );

    // 25 ms into the 500 ms opening (`menu_anchor.dart:92`): the controller
    // is at 0.05, panel opacity (`Interval(0, 0.1)`) is halfway, the height
    // curve `Cubic(.3, 0, 0, 1)` has barely moved, and only the first item's
    // stagger slice has started.
    tick(&mut app, Duration::from_millis(25));
    let alpha = surface_alpha(&app);
    assert!(
        (alpha - 0.5).abs() < 0.03,
        "panel opacity is halfway at 25 ms, got {alpha}"
    );
    assert!(
        height_dp(&app) < 5.0,
        "the height curve starts slow, got {} dp",
        height_dp(&app)
    );
    let first = label_alpha(&app, rows[0]);
    assert!(
        (first - 0.1).abs() < 0.03,
        "the first item is 10% faded in, got {first}"
    );
    assert!(
        label_alpha(&app, rows[2]).abs() < f32::EPSILON,
        "the last item has not started fading yet"
    );

    // 250 ms in: height at `Cubic(.3, 0, 0, 1)(0.5) = 0.8704` of full, panel
    // fully opaque, first item done, last item still waiting.
    tick(&mut app, Duration::from_millis(225));
    let height = height_dp(&app);
    assert!(
        (130.0..150.0).contains(&height),
        "height is ~139 dp at the opening midpoint, got {height}"
    );
    assert!((surface_alpha(&app) - 1.0).abs() < f32::EPSILON);
    assert!((label_alpha(&app, rows[0]) - 1.0).abs() < f32::EPSILON);
    assert!(label_alpha(&app, rows[2]).abs() < f32::EPSILON);

    tick(&mut app, Duration::from_millis(250));
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").height,
        Val::Auto,
        "the settled open menu returns to its natural height"
    );

    // Closing runs 150 ms on the flipped emphasized-accelerate tween: at
    // its midpoint the panel is at ~90% height and still mounted.
    app.world_mut()
        .get_mut::<Md3MenuState>(menu)
        .expect("menu state")
        .close();
    app.update();
    tick(&mut app, Duration::from_millis(75));
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").display,
        Display::Flex,
        "the surface stays mounted during the closing run"
    );
    let closing_height = height_dp(&app);
    assert!(
        closing_height > FULL_HEIGHT_DP * 0.8 && closing_height < FULL_HEIGHT_DP,
        "closing height is ~144 dp at the midpoint, got {closing_height}"
    );
    tick(&mut app, Duration::from_millis(75));
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").display,
        Display::None,
        "the settled close unmounts the surface"
    );
    assert_eq!(
        app.world().get::<Node>(menu).expect("menu node").height,
        Val::Auto
    );
}

#[test]
fn dropdown_hint_helper_error_and_menu_height() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let hint = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Label")
            .hint_text("Choose")
            .items([Md3MenuItem::new("a", "A")])
            .spawn(&mut commands, parent, &theme)
    };
    let error = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Label")
            .helper_text("Help")
            .error_text("Error")
            .items([Md3MenuItem::new("a", "A")])
            .spawn(&mut commands, parent, &theme)
    };
    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .items([
                Md3MenuItem::new("a", "A"),
                Md3MenuItem::new("b", "B"),
                Md3MenuItem::new("c", "C"),
            ])
            .max_height(100.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let trigger = children_of(&app, hint)
        .into_iter()
        .find(|child| app.world().get::<MenuPopup>(*child).is_none())
        .expect("dropdown trigger");
    assert!(
        has_text(&app, trigger, "Choose"),
        "hintText fills the empty trigger"
    );
    assert!(has_text(&app, error, "Error"));
    assert!(
        !has_text(&app, error, "Help"),
        "errorText replaces helperText"
    );

    let node = app.world().get::<Node>(menu).expect("menu node");
    assert_eq!(node.max_height, Val::Px(100.0));
    let viewport = app
        .world()
        .get::<Md3ScrollViewport>(menu)
        .expect("menu viewport");
    assert_eq!(viewport.viewport_size.y, 100.0);
}

/// The dropdown trigger's prefix-icon slot mirrors the selected entry's
/// `leading_icon`: selecting an entry with an icon shows and paints the
/// slot; selecting an entry without one hides it again at runtime.
#[test]
fn dropdown_prefix_icon_updates_with_selection() {
    use bevy::ui::Display as UiDisplay;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Select")
            .items([
                Md3MenuItem::new("with-icon", "Alpha").leading_icon("home"),
                Md3MenuItem::new("plain", "Beta"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let trigger = children_of(&app, dropdown)
        .into_iter()
        .find(|child| app.world().get::<MenuPopup>(*child).is_none())
        .expect("dropdown trigger");
    let menu = children_of(&app, dropdown)
        .into_iter()
        .find(|child| app.world().get::<MenuPopup>(*child).is_some())
        .expect("dropdown menu");

    // WP-8/DD2: the prefix slot is the text field's prefix affix entity
    // (spawned because an entry carries an icon; hidden while blurred).
    let prefix_slot = descendants(&app, trigger)
        .into_iter()
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<bevy_ui_material::components::text_inputs::Md3TextFieldPrefixText>()
                .is_some()
        })
        .expect("dropdown prefix slot");
    let caret = descendants(&app, dropdown)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Text>(*entity)
                .is_some_and(|text| text.0 == "\u{E5C5}")
        })
        .expect("dropdown caret button");
    let slot_display = |app: &App| {
        app.world()
            .get::<Node>(prefix_slot)
            .expect("prefix slot node")
            .display
    };
    let home_glyph = material_symbol_glyph(&Md3IconId::Custom("home".to_owned()));
    assert_eq!(
        slot_display(&app),
        UiDisplay::None,
        "no selection yet: the prefix slot is hidden"
    );

    let select_row = |app: &mut App, row_index: usize| {
        activate(app, caret);
        let row = children_of(app, menu)
            .into_iter()
            .filter(|child| app.world().get::<MenuItem>(*child).is_some())
            .nth(row_index)
            .expect("menu row");
        click_pointer(app, row);
    };

    // Select the entry with a leading icon: the slot shows its glyph.
    select_row(&mut app, 0);
    assert_eq!(slot_display(&app), UiDisplay::Flex, "the slot appears");
    // WP-8/DD2: the glyph text lives on the prefix affix entity itself.
    assert_eq!(
        app.world()
            .get::<Text>(prefix_slot)
            .expect("prefix glyph text")
            .0,
        home_glyph,
        "the slot paints the selected entry's icon"
    );
    assert!(has_text(&app, trigger, "Alpha"));

    // Select the icon-less entry: the slot hides again (no stale glyph).
    select_row(&mut app, 1);
    assert_eq!(
        slot_display(&app),
        UiDisplay::None,
        "selecting an icon-less entry hides the prefix slot at runtime"
    );
    assert!(has_text(&app, trigger, "Beta"));
}

/// Smoke: `md_menu` and `md_dropdown_menu` spawn their root states.
#[test]
fn md_menu_wrappers_spawn_root_state() {
    use bevy_ui_material::components::selection::{md_dropdown_menu, md_menu};

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let menu = {
        let mut commands = app.world_mut().commands();
        md_menu(&mut commands, parent, &theme)
    };
    let dropdown = {
        let mut commands = app.world_mut().commands();
        md_dropdown_menu(&mut commands, parent, &theme, "Pick one")
    };
    app.update();

    assert!(
        app.world().entity(menu).get::<Md3MenuState>().is_some(),
        "md_menu root state"
    );
    let state = app
        .world()
        .entity(dropdown)
        .get::<Md3DropdownMenuState>()
        .expect("md_dropdown_menu root state");
    assert_eq!(state.label, "Pick one");
    assert_eq!(state.selected_index, None);
}

/// Flipping `Md3DropdownMenuState::disabled` at runtime mirrors onto the
/// trigger: disabling removes its `TabIndex(0)` stop (and focus ring) and
/// restores the spawn-time disabled markers, re-enabling brings the stop
/// back. The frame sync keys off the state the spawn path recorded.
#[test]
fn dropdown_disabled_flip_removes_trigger_tab_stop_and_restores_on_enable() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Select")
            .items([
                Md3MenuItem::new("new", "New"),
                Md3MenuItem::new("open", "Open"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let trigger = children_of(&app, dropdown)
        .into_iter()
        .find(|child| app.world().get::<MenuPopup>(*child).is_none())
        .expect("dropdown trigger");
    let tab_index_of = |app: &App, entity: Entity| {
        app.world()
            .get::<bevy::input_focus::tab_navigation::TabIndex>(entity)
            .map(|tab| tab.0)
    };
    assert_eq!(
        tab_index_of(&app, trigger),
        Some(0),
        "the enabled trigger is a tab stop"
    );

    app.world_mut()
        .get_mut::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .disabled = true;
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        tab_index_of(&app, trigger),
        None,
        "disabling removes the trigger tab stop"
    );
    assert!(
        app.world().get::<Md3Disabled>(trigger).is_some()
            && app.world().get::<InteractionDisabled>(trigger).is_some(),
        "disabling restores the trigger's disabled markers"
    );

    app.world_mut()
        .get_mut::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .disabled = false;
    tick(&mut app, Duration::ZERO);
    tick(&mut app, Duration::ZERO);
    assert_eq!(
        tab_index_of(&app, trigger),
        Some(0),
        "re-enabling restores the trigger tab stop"
    );
    assert!(
        app.world().get::<Md3Disabled>(trigger).is_none()
            && app.world().get::<InteractionDisabled>(trigger).is_none(),
        "re-enabling clears the trigger's disabled markers"
    );
}

/// Regression (Bug 4): with duplicate labels the filter remap must mark
/// the selected entry by index, not by first label match. Items
/// `Apple`/`Banana`/`Apple`: selecting the third row (index 2) and then
/// filtering to `App` (filtered indices `[0, 2]`) must mark filtered
/// position 1 — label equality used to mark position 0.
#[test]
fn dropdown_filter_remaps_selection_by_index_with_duplicate_labels() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([
                Md3MenuItem::new("apple-1", "Apple"),
                Md3MenuItem::new("banana", "Banana"),
                Md3MenuItem::new("apple-2", "Apple"),
            ])
            .enable_filter(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let caret = descendants(&app, dropdown)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Text>(*entity)
                .is_some_and(|text| text.0 == "\u{E5C5}")
        })
        .expect("dropdown caret button");
    let menu = children_of(&app, dropdown)
        .into_iter()
        .find(|child| app.world().get::<MenuPopup>(*child).is_some())
        .expect("dropdown menu");
    activate(&mut app, caret);

    let rows: Vec<_> = children_of(&app, menu)
        .into_iter()
        .filter(|child| app.world().get::<MenuItem>(*child).is_some())
        .collect();
    assert_eq!(rows.len(), 3);
    click_pointer(&mut app, rows[2]);
    let field = app
        .world()
        .get::<Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .field;
    assert_eq!(
        app.world()
            .get::<Md3DropdownMenuState>(dropdown)
            .expect("dropdown state")
            .selected_index,
        Some(2),
        "the third (duplicate-label) row is selected"
    );

    // Filtering to "App" keeps indices [0, 2]; the menu's selected row
    // must follow the index remap, not the first "Apple" label.
    app.world_mut().trigger(Md3TextChanged {
        entity: field,
        value: "App".to_owned(),
    });
    app.update();

    let menu_state = menu_state(&app, menu);
    assert_eq!(menu_state.items.len(), 2, "both Apples survive the filter");
    assert_eq!(
        menu_state.selected_index,
        Some(1),
        "the selected filtered row is the second Apple (index 2), not the first label match"
    );
}

/// Issue #21: a disabled dropdown's arrow is dimmed (`onSurface` at 38 %)
/// and keeps an explicit `disabled_color` instead of the opaque
/// `onSurfaceVariant` theme binding.
#[test]
fn disabled_dropdown_arrow_is_dimmed_and_respects_disabled_color() {
    use bevy::color::Alpha;

    use bevy_ui_material::components::selection::Md3DropdownButton;
    use bevy_ui_material::components::selection::sliders_menus::Md3DropdownArrow;
    use bevy_ui_material::foundations::state_layer::StateLayerTokens;
    use bevy_ui_material::foundations::theme::ThemeTextColor;

    fn descendant_with<T: bevy::ecs::component::Component>(
        app: &App,
        root: Entity,
    ) -> Option<Entity> {
        let mut pending = vec![root];
        while let Some(entity) = pending.pop() {
            if app.world().get::<T>(entity).is_some() {
                return Some(entity);
            }
            if let Some(children) = app.world().get::<bevy::ecs::hierarchy::Children>(entity) {
                pending.extend(children.iter());
            }
        }
        None
    }

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let scheme = theme.color_scheme();

    let plain = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Plain")
            .disabled()
            .items([Md3MenuItem::new("a", "A")])
            .spawn(&mut commands, parent, &theme)
    };
    let themed_color = bevy::color::Color::srgb(0.2, 0.4, 0.6);
    let themed = {
        let mut commands = app.world_mut().commands();
        let mut builder = Md3DropdownMenu::new("Themed")
            .disabled()
            .items([Md3MenuItem::new("a", "A")]);
        builder = builder.theme_data(bevy_ui_material::Md3DropdownMenuThemeData {
            disabled_color: Some(themed_color),
            ..bevy_ui_material::Md3DropdownMenuThemeData::default()
        });
        builder.spawn(&mut commands, parent, &theme)
    };
    let button = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButton::new()
            .items(["A"])
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let plain_arrow = descendant_with::<Md3DropdownArrow>(&app, plain).expect("menu arrow");
    let plain_color = app
        .world()
        .get::<TextColor>(plain_arrow)
        .expect("arrow color")
        .0;
    assert_eq!(
        plain_color,
        scheme
            .color(bevy_ui_material::SemanticToken::OnSurface)
            .with_alpha(StateLayerTokens::DISABLED_CONTENT),
        "disabled menu arrow paints onSurface at 38 %"
    );
    assert!(
        app.world().get::<ThemeTextColor>(plain_arrow).is_none(),
        "no theme binding may overwrite the dimmed disabled colour"
    );

    let themed_arrow = descendant_with::<Md3DropdownArrow>(&app, themed).expect("themed arrow");
    assert_eq!(
        app.world()
            .get::<TextColor>(themed_arrow)
            .expect("themed arrow color")
            .0,
        themed_color,
        "explicit disabled_color wins"
    );
    assert!(app.world().get::<ThemeTextColor>(themed_arrow).is_none());

    // The dropdown-button caret is a private marker; locate it as the arrow
    // glyph text under the button.
    let button_arrow = {
        let mut pending = vec![button];
        let mut found = None;
        while let Some(entity) = pending.pop() {
            if let Some(text) = app.world().get::<Text>(entity)
                && text.0 == "\u{E5C5}"
            {
                found = Some(entity);
                break;
            }
            if let Some(children) = app.world().get::<bevy::ecs::hierarchy::Children>(entity) {
                pending.extend(children.iter());
            }
        }
        found.expect("button arrow")
    };
    let button_color = app
        .world()
        .get::<TextColor>(button_arrow)
        .expect("button arrow color")
        .0;
    assert_eq!(
        button_color,
        scheme
            .color(bevy_ui_material::SemanticToken::OnSurface)
            .with_alpha(StateLayerTokens::DISABLED_CONTENT),
        "disabled dropdown-button arrow paints onSurface at 38 %"
    );
    assert!(app.world().get::<ThemeTextColor>(button_arrow).is_none());
}

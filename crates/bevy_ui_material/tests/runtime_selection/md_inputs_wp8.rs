//! md-inputs WP-8 acceptance tests (`plans/md-inputs.md` WP-8).

use super::common::{activate, children_of, current_theme, root, test_app};
use super::{click_pointer, descendants, observe_selection};

use std::sync::{Arc, Mutex};

use bevy::color::Color;
use bevy::ecs::observer::On;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::Text;
use bevy::ui::{BackgroundColor, Node, Val};
use bevy::ui_widgets::MenuItem;
use bevy_ui_foundation::{SemanticsCollapse, SemanticsExpand};

use bevy_ui_material::components::selection::{
    Md3DropdownButton, Md3DropdownButtonSelected, Md3DropdownButtonState, Md3DropdownMenu,
    Md3MenuItem, Md3MenuState,
};
use bevy_ui_material::components::text_inputs::Md3TextFieldState;
use bevy_ui_material::core::a11y::Md3A11yMeta;

fn menu_rows(
    app: &bevy::app::App,
    menu: bevy::ecs::entity::Entity,
) -> Vec<bevy::ecs::entity::Entity> {
    children_of(app, menu)
        .into_iter()
        .filter(|child| app.world().get::<MenuItem>(*child).is_some())
        .collect()
}

/// WP-8/DD1: classic dropdown button opens, selects, emits, refocuses.
#[test]
fn dropdown_button_selects_and_emits() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButton::new()
            .items(["One", "Two"])
            .selected_index(1)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let state = app
        .world()
        .get::<Md3DropdownButtonState>(dropdown)
        .expect("button state")
        .clone();
    assert_eq!(state.selected_index, Some(1));
    let trigger = children_of(&app, dropdown)
        .into_iter()
        .find(|child| app.world().get::<TabIndex>(*child).is_some())
        .expect("trigger tab stop");
    assert!(
        descendants(&app, trigger).iter().any(|entity| {
            app.world()
                .get::<Text>(*entity)
                .is_some_and(|text| text.0 == "Two")
        }),
        "trigger shows the selected entry"
    );
    let menu = state.menu;
    assert!(
        app.world()
            .get::<Md3MenuState>(menu)
            .is_some_and(|m| !m.is_open())
    );

    let selected: Arc<Mutex<Vec<(usize, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&selected);
    app.world_mut()
        .entity_mut(dropdown)
        .observe(move |event: On<Md3DropdownButtonSelected>| {
            sink.lock()
                .expect("selected log")
                .push((event.index, event.text.clone()));
        });

    activate(&mut app, trigger);
    assert!(
        app.world()
            .get::<Md3MenuState>(menu)
            .is_some_and(Md3MenuState::is_open),
        "trigger activation opens the menu"
    );
    let row = menu_rows(&app, menu)[0];
    click_pointer(&mut app, row);
    let state = app
        .world()
        .get::<Md3DropdownButtonState>(dropdown)
        .expect("button state");
    assert_eq!(state.selected_index, Some(0));
    assert_eq!(
        *selected.lock().expect("selected log"),
        vec![(0, "One".to_owned())]
    );
}

/// WP-8/SE3: the dropdown-menu caret is its own tab stop button.
#[test]
fn dropdown_menu_caret_is_tab_stop() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Select")
            .items([Md3MenuItem::new("a", "Alpha")])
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
        .expect("caret button");
    assert!(
        app.world().get::<TabIndex>(caret).is_some(),
        "caret is a separate tab stop"
    );
    activate(&mut app, caret);
    let menu = app
        .world()
        .get::<bevy_ui_material::components::selection::Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .menu;
    assert!(
        app.world()
            .get::<Md3MenuState>(menu)
            .is_some_and(Md3MenuState::is_open),
        "caret activation opens the menu"
    );
}

/// WP-8/DD2 + md-inputs WP-8/T08: typing *filters* the menu items
/// only with `enable_filter(true)` (Flutter default is off,
/// `dropdown_menu.dart:204`); the default contains filter narrows.
#[test]
fn dropdown_menu_filter_narrows_items() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([
                Md3MenuItem::new("apple", "Apple"),
                Md3MenuItem::new("banana", "Banana"),
                Md3MenuItem::new("cherry", "Cherry"),
            ])
            .enable_filter(true)
            .enable_search(false)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let (field, menu) = {
        let state = app
            .world()
            .get::<bevy_ui_material::components::selection::Md3DropdownMenuState>(dropdown)
            .expect("dropdown state");
        (state.field, state.menu)
    };
    let changed = app
        .world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .insert_str(field, "an");
    if let Some(changed) = changed {
        app.world_mut().trigger(changed);
    }
    app.update();
    let menu_state = app.world().get::<Md3MenuState>(menu).expect("menu state");
    let labels: Vec<&str> = menu_state
        .items
        .iter()
        .map(|item| item.label.as_str())
        .collect();
    assert_eq!(labels, vec!["Banana"], "contains-filter keeps Banana only");
    assert_eq!(
        menu_state.highlighted_index, None,
        "filter-only mode carries no search highlight"
    );
    let _ = observe_selection(&mut app, menu);
}

/// Types `text` into a spawned dropdown-menu field and returns the
/// menu entity, mirroring `dropdown_menu_filter_narrows_items`.
fn type_into_dropdown(app: &mut bevy::app::App, dropdown: bevy::ecs::entity::Entity, text: &str) {
    let field = app
        .world()
        .get::<bevy_ui_material::components::selection::Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .field;
    let changed = app
        .world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("field state")
        .insert_str(field, text);
    if let Some(changed) = changed {
        app.world_mut().trigger(changed);
    }
    app.update();
}

fn menu_of(app: &bevy::app::App, dropdown: bevy::ecs::entity::Entity) -> bevy::ecs::entity::Entity {
    app.world()
        .get::<bevy_ui_material::components::selection::Md3DropdownMenuState>(dropdown)
        .expect("dropdown state")
        .menu
}

/// md-inputs WP-8/T08: with the Flutter defaults (filter off, search
/// on — `dropdown_menu.dart:204-205`) typing highlights the first
/// match without narrowing the list (`dropdown_menu.dart:888-899`
/// default search, `:1162-1184` highlight build).
#[test]
fn dropdown_menu_default_search_highlights_without_narrowing() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([
                Md3MenuItem::new("apple", "Apple"),
                Md3MenuItem::new("banana", "Banana"),
                Md3MenuItem::new("cherry", "Cherry"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let menu = menu_of(&app, dropdown);

    type_into_dropdown(&mut app, dropdown, "an");

    let menu_state = app.world().get::<Md3MenuState>(menu).expect("menu state");
    assert_eq!(
        menu_state.items.len(),
        3,
        "search must not narrow the list (Flutter enableFilter defaults off)"
    );
    assert_eq!(
        menu_state.highlighted_index,
        Some(1),
        "default search highlights the first contains match (Banana)"
    );
    assert_eq!(
        menu_state.selected_index, None,
        "a search highlight is not a selection"
    );
    let rows = menu_rows(&app, menu);
    assert_eq!(rows.len(), 3);
    for (index, row) in rows.iter().enumerate() {
        let fill = app
            .world()
            .get::<BackgroundColor>(*row)
            .expect("row fill")
            .0;
        if index == 1 {
            assert_ne!(fill, Color::NONE, "the matched row paints highlighted");
        } else {
            assert_eq!(fill, Color::NONE, "row {index} stays unhighlighted");
        }
    }
}

/// Custom search callback returning full-list index 2 (md-inputs
/// WP-8/T08): row 2 is highlighted, the list stays complete, and an
/// out-of-range index clears the highlight (`SearchCallback`,
/// `dropdown_menu.dart:43-49`).
fn search_cherry(_text: &str, labels: &[String]) -> Option<usize> {
    labels.iter().position(|label| label == "Cherry")
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "fixture must match the search_callback signature returning Option<usize>"
)]
const fn search_out_of_range(_text: &str, _labels: &[String]) -> Option<usize> {
    Some(99)
}

#[test]
fn dropdown_menu_search_callback_index_highlights_row() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([
                Md3MenuItem::new("apple", "Apple"),
                Md3MenuItem::new("banana", "Banana"),
                Md3MenuItem::new("cherry", "Cherry"),
            ])
            .search_callback(search_cherry)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let menu = menu_of(&app, dropdown);

    type_into_dropdown(&mut app, dropdown, "che");

    let menu_state = app.world().get::<Md3MenuState>(menu).expect("menu state");
    assert_eq!(menu_state.items.len(), 3, "the list remains complete");
    assert_eq!(menu_state.highlighted_index, Some(2));
    let rows = menu_rows(&app, menu);
    let fill = app
        .world()
        .get::<BackgroundColor>(rows[2])
        .expect("row fill")
        .0;
    assert_ne!(fill, Color::NONE, "row 2 (Cherry) paints highlighted");

    // An out-of-range callback index must never highlight (or panic).
    let missed = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Fruit")
            .items([Md3MenuItem::new("apple", "Apple")])
            .search_callback(search_out_of_range)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    type_into_dropdown(&mut app, missed, "x");
    let missed_menu = menu_of(&app, missed);
    assert_eq!(
        app.world()
            .get::<Md3MenuState>(missed_menu)
            .expect("menu state")
            .highlighted_index,
        None,
        "an out-of-range search index clears the highlight"
    );
}

/// md-inputs WP-8/T23: `is_dense` shrinks trigger and menu rows to
/// 24 dp (`dropdown.dart:37`, `:1638`); `item_height(None)` sizes to
/// content; sub-minimum heights clamp to the asserted 48 dp minimum
/// (`dropdown.dart:1035`); `item_height(0)` selects auto height.
#[test]
fn dropdown_button_dense_and_item_height_options() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let spawn_button = |app: &mut bevy::app::App, button: Md3DropdownButton| {
        let mut commands = app.world_mut().commands();
        button.spawn(&mut commands, parent, &theme)
    };
    let dense = spawn_button(
        &mut app,
        Md3DropdownButton::new()
            .items(["One", "Two"])
            .is_dense(true),
    );
    let auto = spawn_button(
        &mut app,
        Md3DropdownButton::new()
            .items(["One", "Two"])
            .item_height_option(None),
    );
    let clamped = spawn_button(
        &mut app,
        Md3DropdownButton::new()
            .items(["One", "Two"])
            .item_height(20.0),
    );
    let zero = spawn_button(
        &mut app,
        Md3DropdownButton::new()
            .items(["One", "Two"])
            .item_height(0.0),
    );
    app.update();

    let trigger_of = |app: &bevy::app::App, dropdown: bevy::ecs::entity::Entity| {
        children_of(app, dropdown)
            .into_iter()
            .find(|child| app.world().get::<TabIndex>(*child).is_some())
            .expect("trigger tab stop")
    };

    // Dense: 24 dp everywhere.
    let state = app
        .world()
        .get::<Md3DropdownButtonState>(dense)
        .expect("button state")
        .clone();
    assert!(state.is_dense);
    let trigger = trigger_of(&app, dense);
    assert_eq!(
        app.world()
            .get::<Node>(trigger)
            .expect("trigger node")
            .height,
        Val::Px(24.0),
        "dense trigger is 24 dp"
    );
    let row = menu_rows(&app, state.menu)[0];
    assert_eq!(
        app.world().get::<Node>(row).expect("row node").min_height,
        Val::Px(24.0),
        "dense menu rows are 24 dp"
    );

    // item_height(None): content-sized trigger and rows.
    let state = app
        .world()
        .get::<Md3DropdownButtonState>(auto)
        .expect("button state")
        .clone();
    assert_eq!(state.item_height, None);
    assert!(!state.is_dense);
    let trigger = trigger_of(&app, auto);
    assert_eq!(
        app.world()
            .get::<Node>(trigger)
            .expect("trigger node")
            .height,
        Val::Auto,
        "itemHeight=null sizes the trigger to its content"
    );
    let row = menu_rows(&app, state.menu)[0];
    assert_eq!(
        app.world().get::<Node>(row).expect("row node").min_height,
        Val::Auto,
        "itemHeight=null sizes menu rows to their content"
    );

    // Positive sub-minimum height clamps to Flutter's 48 dp assert floor.
    let state = app
        .world()
        .get::<Md3DropdownButtonState>(clamped)
        .expect("button state")
        .clone();
    assert_eq!(state.item_height, Some(48.0));
    let trigger = trigger_of(&app, clamped);
    assert_eq!(
        app.world()
            .get::<Node>(trigger)
            .expect("trigger node")
            .height,
        Val::Px(48.0)
    );

    // item_height(0) selects auto instead of being ignored (WP-8/T23).
    let state = app
        .world()
        .get::<Md3DropdownButtonState>(zero)
        .expect("button state")
        .clone();
    assert_eq!(state.item_height, None);
    let trigger = trigger_of(&app, zero);
    assert_eq!(
        app.world()
            .get::<Node>(trigger)
            .expect("trigger node")
            .height,
        Val::Auto
    );
}

/// md-inputs WP-8/T24: the dropdown-button trigger's `expanded`
/// semantics follow the menu and advertise exactly one of
/// Expand/Collapse (Flutter `expanded: _isMenuExpanded`,
/// `dropdown.dart:1770`); AT Expand/Collapse drive the menu.
#[test]
fn dropdown_button_expanded_semantics_follow_menu() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownButton::new()
            .items(["One", "Two"])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    app.update();
    let trigger = children_of(&app, dropdown)
        .into_iter()
        .find(|child| app.world().get::<TabIndex>(*child).is_some())
        .expect("trigger tab stop");
    let expanded_of = |app: &bevy::app::App| {
        app.world()
            .get::<Md3A11yMeta>(trigger)
            .expect("trigger meta")
            .expanded
    };
    assert_eq!(expanded_of(&app), Some(false), "closed at spawn");

    activate(&mut app, trigger);
    app.update();
    assert_eq!(expanded_of(&app), Some(true), "activation expands");
    let node = app
        .world()
        .get::<bevy_a11y::AccessibilityNode>(trigger)
        .expect("trigger node published");
    assert_eq!(node.0.is_expanded(), Some(true));
    assert!(
        node.0.supports_action(accesskit::Action::Collapse),
        "an expanded node offers Collapse"
    );
    assert!(
        !node.0.supports_action(accesskit::Action::Expand),
        "an expanded node must not also offer Expand"
    );

    app.world_mut()
        .trigger(SemanticsCollapse { entity: trigger });
    app.update();
    assert_eq!(expanded_of(&app), Some(false), "AT Collapse closes");
    assert!(
        !app.world()
            .get::<Md3DropdownButtonState>(dropdown)
            .expect("button state")
            .open
    );
    app.update();
    let node = app
        .world()
        .get::<bevy_a11y::AccessibilityNode>(trigger)
        .expect("trigger node published");
    assert_eq!(node.0.is_expanded(), Some(false));
    assert!(node.0.supports_action(accesskit::Action::Expand));

    app.world_mut().trigger(SemanticsExpand { entity: trigger });
    app.update();
    assert_eq!(expanded_of(&app), Some(true), "AT Expand reopens");
}

/// md-inputs WP-8/T24: the dropdown-menu caret mirrors `expanded`
/// (Flutter `expanded: _controller.isOpen`,
/// `dropdown_menu.dart:1268`) and AT Collapse closes the menu.
#[test]
fn dropdown_caret_expanded_semantics_follow_menu() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let dropdown = {
        let mut commands = app.world_mut().commands();
        Md3DropdownMenu::new("Select")
            .items([Md3MenuItem::new("a", "Alpha")])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let caret = descendants(&app, dropdown)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Text>(*entity)
                .is_some_and(|text| text.0 == "\u{E5C5}")
                && app.world().get::<TabIndex>(*entity).is_some()
        })
        .expect("caret button");
    let expanded_of = |app: &bevy::app::App| {
        app.world()
            .get::<Md3A11yMeta>(caret)
            .expect("caret meta")
            .expanded
    };
    assert_eq!(expanded_of(&app), Some(false));

    activate(&mut app, caret);
    app.update();
    assert_eq!(expanded_of(&app), Some(true), "opening expands the caret");

    app.world_mut().trigger(SemanticsCollapse { entity: caret });
    app.update();
    assert_eq!(expanded_of(&app), Some(false), "AT Collapse collapses");
    let menu = menu_of(&app, dropdown);
    assert!(
        !app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open()
    );

    app.world_mut().trigger(SemanticsExpand { entity: caret });
    app.update();
    assert_eq!(expanded_of(&app), Some(true), "AT Expand reopens");
    assert!(
        app.world()
            .get::<Md3MenuState>(menu)
            .expect("menu state")
            .is_open()
    );
}

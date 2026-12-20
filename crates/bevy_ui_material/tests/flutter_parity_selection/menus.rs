use super::common::{children_of, current_theme, node, px, root, settle, test_app};

use std::assert_matches;

use bevy::ecs::entity::Entity;

use bevy::ui::Val;

use bevy_ui_material::components::selection::{
    MENU_ITEM_HEIGHT_DP, Md3Menu, Md3MenuAnchor, Md3MenuItem, Md3MenuState,
};

use bevy_ui_material::core::events::DismissReason;

use bevy_ui_material::foundations::theme::ThemeContext;

/// Ports `menu_anchor_test.dart` -> 'open and close works' and 'select works'.
#[test]
fn menu_opens_closes_and_tracks_submenus() {
    let trigger = Entity::PLACEHOLDER;
    let mut state = Md3MenuState::new();
    state.push_item(Md3MenuItem::new("open", "Open"));
    state.push_item(Md3MenuItem::new("recent", "Recent").divider_after());

    assert!(!state.is_open());
    state.open_at(Md3MenuAnchor::Entity(trigger));
    assert!(state.is_open());
    assert!(state.anchor.is_dropdown());
    assert!(state.push_submenu(0));
    assert_eq!(state.submenu_depth(), 1);
    assert_eq!(state.active_submenu(), Some(0));
    assert_eq!(state.pop_submenu(), Some(0));

    let dismissed = state.dismiss(trigger, DismissReason::Escape);
    assert_eq!(dismissed.reason, DismissReason::Escape);
    assert!(!state.is_open());
    assert_eq!(state.submenu_depth(), 0);

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(Md3MenuItem::new("open", "Open"))
            .dropdown(trigger)
            .opened()
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    assert_eq!(
        app.world().entity(entity).get::<ThemeContext>(),
        Some(&ThemeContext::Menu)
    );
    let row = children_of(&app, entity)
        .first()
        .copied()
        .expect("menu item row");
    assert!((px(node(&app, row).min_height) - MENU_ITEM_HEIGHT_DP).abs() < 1e-3);
}

/// Ports `dropdown_menu_test.dart` -> '`DropdownMenu` defaults' and
/// `popup_menu.dart` width constraints.
#[test]
fn menu_width_is_content_bounded() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let entity = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .item(Md3MenuItem::new("open", "Open"))
            .spawn(&mut commands, parent, &theme)
    };
    settle(&mut app);

    assert_matches!(node(&app, entity).width, Val::Auto);
}

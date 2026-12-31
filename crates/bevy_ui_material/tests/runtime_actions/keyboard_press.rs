//! Issue #376: keyboard activation (`Enter`/`Space`) paints the pressed
//! highlight for 100 ms on every ink surface, like Flutter's
//! `InkResponse.activateOnIntent` (`material/ink_well.dart:882-899`).
//! The splash and the pressed flag are asserted on the real spawned
//! widgets; toggleables (checkbox, switch, radio) must stay untouched
//! because Flutter's `ToggleableStateMixin._handleTap`
//! (`widgets/toggleable.dart:242-256`) never starts a reaction.

use super::common::{children_of, current_theme, interaction, root, test_app, tick};

use std::collections::VecDeque;
use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::prelude::Vec2;
use bevy::ui::Pressed;

use bevy_ui_material::Md3InteractionState;
use bevy_ui_material::Md3RippleState;
use bevy_ui_material::components::actions::{
    Md3ButtonVariant, Md3CommonButton, Md3Fab, Md3IconButton, Md3SegmentedButton,
    Md3SegmentedButtonState, Md3ToggleButtons,
};
use bevy_ui_material::components::containment::{
    Md3Card, Md3ExpansionTile, Md3ExpansionTileParts, Md3ListItem,
};
use bevy_ui_material::components::navigation::{Md3NavigationBar, Md3NavigationDestination};
use bevy_ui_material::components::selection::{
    Md3Checkbox, Md3Chip, Md3ChipKind, Md3MenuItem, Md3PopupMenuButton, Md3RadioButton,
    Md3RadioGroupState, Md3Switch,
};
use bevy_ui_material::core::a11y::Md3KeyboardActivated;
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::effects::ripple::Md3RipplePhase;
use bevy_ui_material::foundations::theme::{Md3Theme, ThemeMode};

fn activate_by_keyboard(app: &mut App, entity: Entity) {
    app.world_mut().trigger(Md3KeyboardActivated { entity });
    app.update();
}

/// The shared Flutter contract: pressed raised with a centred splash,
/// held at 50 ms, cleared after the 100 ms activation duration.
fn assert_keyboard_press_cycle(app: &mut App, entity: Entity, label: &str) {
    activate_by_keyboard(app, entity);
    assert!(
        interaction(app, entity).pressed,
        "{label}: keyboard activation raises the pressed highlight"
    );
    let ripple = app
        .world()
        .get::<Md3RippleState>(entity)
        .expect("ink surface ripple");
    assert_ne!(
        ripple.phase,
        Md3RipplePhase::Idle,
        "{label}: keyboard activation starts the splash"
    );
    assert_eq!(
        ripple.ripple_origin,
        Vec2::splat(0.5),
        "{label}: the keyboard splash originates at the centre"
    );
    tick(app, Duration::from_millis(50));
    assert!(
        interaction(app, entity).pressed,
        "{label}: still pressed at 50 ms"
    );
    tick(app, Duration::from_millis(60));
    assert!(
        !interaction(app, entity).pressed,
        "{label}: pressed clears after the 100 ms activation duration"
    );
}

/// First descendant (including `entity` itself, breadth-first) carrying
/// both the ripple runtime and the interaction state.
fn ripple_surface(app: &App, entity: Entity) -> Entity {
    let mut queue = VecDeque::from([entity]);
    while let Some(candidate) = queue.pop_front() {
        let has_ripple = app.world().get::<Md3RippleState>(candidate).is_some();
        let has_interaction = app.world().get::<Md3InteractionState>(candidate).is_some();
        if has_ripple && has_interaction {
            return candidate;
        }
        if let Some(children) = app.world().get::<Children>(candidate) {
            queue.extend(children.iter().copied());
        }
    }
    panic!("no ripple surface at or under {entity:?}");
}

#[test]
fn keyboard_press_paints_on_common_icon_and_fab_buttons() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let filled = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Filled")
            .variant(Md3ButtonVariant::Filled)
            .spawn(&mut commands, parent, &theme)
    };
    let icon = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Star).spawn(&mut commands, parent, &theme)
    };
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add).spawn(&mut commands, parent, &theme)
    };
    app.update();
    assert_keyboard_press_cycle(&mut app, filled, "filled button");
    assert_keyboard_press_cycle(&mut app, icon, "icon button");
    assert_keyboard_press_cycle(&mut app, fab, "fab");
}

#[test]
fn keyboard_press_paints_on_segmented_and_toggle_cells() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let segmented = {
        let mut commands = app.world_mut().commands();
        Md3SegmentedButton::new(Md3SegmentedButtonState::Single)
            .segment("Day")
            .segment_selected(true)
            .segment("Week")
            .spawn(&mut commands, parent, &theme)
    };
    let toggles = {
        let mut commands = app.world_mut().commands();
        Md3ToggleButtons::new()
            .item("Day")
            .item("Week")
            .selected(0, true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let segment = ripple_surface(&app, segmented);
    let cell = ripple_surface(&app, toggles);
    assert_keyboard_press_cycle(&mut app, segment, "segmented segment");
    assert_keyboard_press_cycle(&mut app, cell, "toggle button cell");
}

#[test]
fn keyboard_press_paints_on_chip_list_tile_card_and_expansion_header() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Extras", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    let mut list_item = Entity::PLACEHOLDER;
    let mut card = Entity::PLACEHOLDER;
    let mut header = Entity::PLACEHOLDER;
    app.world_mut()
        .commands()
        .entity(parent)
        .with_children(|parent| {
            list_item = Md3ListItem::<()>::new()
                .headline("Ada Lovelace")
                .spawn(parent, &theme);
            card = Md3Card::<()>::new()
                .interactive(true)
                .title("Clickable")
                .spawn(parent, &theme);
            let tile = Md3ExpansionTile::new("Details")
                .child("Body")
                .spawn(parent, &theme);
            header = tile;
        });
    app.world_mut().flush();
    if let Some(parts) = app.world().get::<Md3ExpansionTileParts>(header) {
        header = parts.header;
    }
    app.update();
    assert_keyboard_press_cycle(&mut app, chip, "chip");
    assert_keyboard_press_cycle(&mut app, list_item, "list tile");
    assert_keyboard_press_cycle(&mut app, card, "interactive card");
    assert_keyboard_press_cycle(&mut app, header, "expansion header");
}

#[test]
fn keyboard_press_paints_on_navigation_destination_and_menu_item() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let bar = {
        let mut commands = app.world_mut().commands();
        let mut bar = Entity::PLACEHOLDER;
        commands.entity(parent).with_children(|parent| {
            bar = Md3NavigationBar::new(vec![
                Md3NavigationDestination::new(0, "Home", Md3IconId::Home),
                Md3NavigationDestination::new(1, "Search", Md3IconId::Search),
                Md3NavigationDestination::new(2, "Favorites", Md3IconId::Favorite),
            ])
            .selected_index(0)
            .spawn(parent, &theme);
        });
        bar
    };
    let (menu_button, menu) = {
        let mut commands = app.world_mut().commands();
        Md3PopupMenuButton::new()
            .items([
                Md3MenuItem::new("one", "One"),
                Md3MenuItem::new("two", "Two"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    let destination = ripple_surface(&app, bar);
    assert_keyboard_press_cycle(&mut app, destination, "navigation destination");

    app.world_mut().trigger(Activate {
        entity: menu_button,
    });
    app.update();
    app.update();
    let row = children_of(&app, menu)
        .into_iter()
        .find(|child| app.world().get::<Md3RippleState>(*child).is_some())
        .expect("popup menu row");
    assert_keyboard_press_cycle(&mut app, row, "menu item");
}

#[test]
fn keyboard_activation_never_presses_toggleables() {
    // Flutter `ToggleableStateMixin._handleTap` toggles the value only:
    // no splash, no reaction disc, no `WidgetState.pressed`.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let checkbox = {
        let mut commands = app.world_mut().commands();
        Md3Checkbox::new().spawn(&mut commands, parent, &theme)
    };
    let switch = {
        let mut commands = app.world_mut().commands();
        Md3Switch::new(false).spawn(&mut commands, parent, &theme)
    };
    let group = app
        .world_mut()
        .spawn((
            bevy::prelude::Node::default(),
            Md3RadioGroupState::new(1),
            bevy::ecs::hierarchy::ChildOf(parent),
        ))
        .id();
    let radio = {
        let mut commands = app.world_mut().commands();
        Md3RadioButton::new(0)
            .group(group)
            .spawn(&mut commands, group, &theme)
    };
    app.update();
    for (entity, label) in [(checkbox, "checkbox"), (switch, "switch"), (radio, "radio")] {
        activate_by_keyboard(&mut app, entity);
        assert!(
            !interaction(&app, entity).pressed,
            "{label}: keyboard activation must not raise pressed (Toggleable)"
        );
        assert!(
            app.world().get::<Md3RippleState>(entity).is_none(),
            "{label}: toggleables carry no ripple surface"
        );
    }
}

#[test]
fn keyboard_press_survives_focus_loss_until_the_deadline_then_clears() {
    // Flutter's `handleFocusUpdate` never touches the pressed
    // highlight: losing focus mid-activation keeps it until the
    // 100 ms timer fires, and the flag never sticks.
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Filled")
            .variant(Md3ButtonVariant::Filled)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    activate_by_keyboard(&mut app, button);
    assert!(interaction(&app, button).pressed);
    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocus>()
        .clear();
    app.update();
    tick(&mut app, Duration::from_millis(50));
    assert!(
        interaction(&app, button).pressed,
        "focus loss does not clear the highlight early (Flutter)"
    );
    tick(&mut app, Duration::from_millis(60));
    assert!(
        !interaction(&app, button).pressed,
        "and it still clears at the deadline after focus loss"
    );
}

#[test]
fn keyboard_press_clears_on_disable_and_survives_a_theme_switch() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Filled")
            .variant(Md3ButtonVariant::Filled)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    // Theme switch mid-press: the highlight keeps painting from the
    // new scheme and still clears at the deadline.
    activate_by_keyboard(&mut app, button);
    app.world_mut().resource_mut::<Md3Theme>().mode = ThemeMode::Dark;
    app.update();
    tick(&mut app, Duration::from_millis(50));
    assert!(
        interaction(&app, button).pressed,
        "theme switch mid-press keeps the highlight until the deadline"
    );
    tick(&mut app, Duration::from_millis(60));
    assert!(!interaction(&app, button).pressed);

    // Disable mid-press: clears without waiting for the deadline.
    activate_by_keyboard(&mut app, button);
    assert!(interaction(&app, button).pressed);
    app.world_mut()
        .get_mut::<Md3InteractionState>(button)
        .expect("button interaction")
        .disabled = true;
    app.update();
    assert!(
        !interaction(&app, button).pressed,
        "disabling clears the keyboard pressed highlight"
    );
}

#[test]
fn keyboard_activation_does_not_raise_chip_press_elevation() {
    // Flutter's RawChip elevation follows `_isTapping` (pointer tap-down
    // only, `chip.dart:1022,1099-1125,1405`): the keyboard pressed
    // highlight must not raise it, a pointer press must.
    use bevy_ui_material::effects::state_layer::Md3BaseElevation;
    use bevy_ui_material::foundations::elevation::ElevationLevel;

    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let chip = {
        let mut commands = app.world_mut().commands();
        Md3Chip::new("Extras", Md3ChipKind::Filter).spawn(&mut commands, parent, &theme)
    };
    app.update();
    let pressed_level = |app: &App| {
        app.world()
            .get::<Md3BaseElevation>(chip)
            .expect("chip base elevation")
            .pressed
    };
    assert_eq!(
        pressed_level(&app),
        Some(ElevationLevel::Level1),
        "spawn arms the pointer press elevation"
    );
    activate_by_keyboard(&mut app, chip);
    app.update();
    assert_eq!(
        pressed_level(&app),
        None,
        "keyboard activation holds the press elevation at rest"
    );
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(
        pressed_level(&app),
        Some(ElevationLevel::Level1),
        "the level is restored when the keyboard timer ends"
    );
}

#[test]
fn keyboard_timer_does_not_end_a_pointer_press_that_started_meanwhile() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);
    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Filled")
            .variant(Md3ButtonVariant::Filled)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();
    activate_by_keyboard(&mut app, button);
    app.world_mut().entity_mut(button).insert(Pressed);
    tick(&mut app, Duration::from_millis(150));
    assert!(
        interaction(&app, button).pressed,
        "the pointer press owns the flag past the keyboard deadline"
    );
    app.world_mut().entity_mut(button).remove::<Pressed>();
}

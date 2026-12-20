use super::common::{current_theme, root, test_app};

use super::{click_pointer, observe_activate, observe_toggled};

use std::sync::atomic::Ordering;

use bevy::ui::{InteractionDisabled, Pressed};
use bevy_ui_material::components::actions::{
    Md3ButtonVariant, Md3CommonButton, Md3Fab, Md3IconButton, Md3SplitButton, Md3SplitButtonState,
    SplitButton,
};

use bevy_ui_material::core::assets::Md3IconId;

use bevy_ui_material::core::states::Md3Disabled;

#[test]
fn common_buttons_emit_activate_across_all_variants() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let mut buttons = Vec::new();
    for variant in Md3ButtonVariant::ALL {
        let entity = {
            let mut commands = app.world_mut().commands();
            Md3CommonButton::new(format!("{variant:?}"))
                .variant(variant)
                .spawn(&mut commands, parent, &theme)
        };
        buttons.push((entity, variant));
    }
    app.update();

    for (entity, variant) in buttons {
        let activates = observe_activate(&mut app, entity);
        click_pointer(&mut app, entity);
        assert_eq!(
            activates.load(Ordering::SeqCst),
            1,
            "{variant:?} must emit Activate through the pointer pipeline"
        );
        assert!(
            app.world().entity(entity).get::<Pressed>().is_none(),
            "the release must clear the pressed state"
        );
    }
}

#[test]
fn icon_button_and_fab_emit_activate() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let icon = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite).spawn(&mut commands, parent, &theme)
    };
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add).spawn(&mut commands, parent, &theme)
    };
    app.update();

    for entity in [icon, fab] {
        let activates = observe_activate(&mut app, entity);
        click_pointer(&mut app, entity);
        assert_eq!(activates.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn disabled_action_buttons_ignore_the_pointer_path() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let button = {
        let mut commands = app.world_mut().commands();
        Md3CommonButton::new("Disabled")
            .variant(Md3ButtonVariant::Filled)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    let icon = {
        let mut commands = app.world_mut().commands();
        Md3IconButton::new(Md3IconId::Favorite)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    let fab = {
        let mut commands = app.world_mut().commands();
        Md3Fab::new(Md3IconId::Add)
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    for entity in [button, icon, fab] {
        assert!(app.world().entity(entity).get::<Md3Disabled>().is_some());
        assert!(
            app.world()
                .entity(entity)
                .get::<InteractionDisabled>()
                .is_some(),
            "disabled widgets block the stock button plugin"
        );
        let activates = observe_activate(&mut app, entity);
        click_pointer(&mut app, entity);
        assert_eq!(activates.load(Ordering::SeqCst), 0);
    }
}

#[test]
fn split_button_primary_click_and_menu_trigger_stay_distinct() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let split = {
        let mut commands = app.world_mut().commands();
        Md3SplitButton::new("Send")
            .variant(Md3ButtonVariant::Tonal)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let (primary, trigger) = {
        let spec = app
            .world()
            .entity(split)
            .get::<SplitButton>()
            .expect("split");
        (spec.primary, spec.trigger)
    };
    let primary_activates = observe_activate(&mut app, primary);
    let toggles = observe_toggled(&mut app, split);

    // The primary half emits an ordinary activation and leaves the menu closed.
    click_pointer(&mut app, primary);
    assert_eq!(primary_activates.load(Ordering::SeqCst), 1);
    assert!(toggles.lock().expect("toggle log").is_empty());
    assert!(
        !app.world()
            .entity(split)
            .get::<Md3SplitButtonState>()
            .expect("split state")
            .menu_open
    );

    // The trigger toggles the menu state and emits a toggle event.
    click_pointer(&mut app, trigger);
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true]);
    assert!(
        app.world()
            .entity(split)
            .get::<Md3SplitButtonState>()
            .expect("split state")
            .menu_open
    );
    assert_eq!(primary_activates.load(Ordering::SeqCst), 1);

    click_pointer(&mut app, trigger);
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true, false]);
    assert!(
        !app.world()
            .entity(split)
            .get::<Md3SplitButtonState>()
            .expect("split state")
            .menu_open
    );
}

#[test]
fn disabled_split_button_ignores_both_clicks() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let split = {
        let mut commands = app.world_mut().commands();
        Md3SplitButton::new("Send")
            .disabled(true)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let (primary, trigger) = {
        let spec = app
            .world()
            .entity(split)
            .get::<SplitButton>()
            .expect("split");
        (spec.primary, spec.trigger)
    };
    let primary_activates = observe_activate(&mut app, primary);
    let toggles = observe_toggled(&mut app, split);

    click_pointer(&mut app, trigger);
    click_pointer(&mut app, primary);

    assert!(toggles.lock().expect("toggle log").is_empty());
    assert_eq!(primary_activates.load(Ordering::SeqCst), 0);
    assert!(
        !app.world()
            .entity(split)
            .get::<Md3SplitButtonState>()
            .expect("split state")
            .menu_open
    );
}

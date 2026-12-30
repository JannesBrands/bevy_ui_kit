//! End-to-end tests for the native `bevy_ui_widgets` integration.
//!
//! Every test runs on `MinimalPlugins` plus [`Md3Plugin`], so no renderer,
//! window, asset server, or native input backend is involved. The tests drive
//! the native widget events (`ValueChange`, `RequestClose`) directly and assert
//! that the Material Design 3 state, accessibility metadata, native mirror
//! components, and semantic events all follow the same contract as a real
//! pointer or keyboard interaction.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
use common::{
    children_of, current_theme, observe_dismissed, observe_selection, observe_toggled, root,
    scrim_for, spawn_ui, test_app,
};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::prelude::Node;
use bevy::text::EditableText;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::{Checked, Display, Val};

use bevy_ui_material::components::Md3TabsState;
use bevy_ui_material::components::containment::{Md3DialogState, Md3SheetState};
use bevy_ui_material::components::navigation::destinations::Md3TabItem;
use bevy_ui_material::components::selection::{
    Md3CheckboxState, Md3MenuItem, Md3RadioGroupState, Md3SliderState, Md3SwitchState,
};
use bevy_ui_material::components::text_inputs::{
    Md3SearchQueryText, Md3TextFieldState, Md3TextFieldValueText,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yToggled};
use bevy_ui_material::core::events::{DismissReason, Md3CheckboxValue};
use bevy_ui_material::{
    Checkbox, Dialog, Md3BottomSheet, Md3Checkbox, Md3Dialog, Md3Menu, Md3RadioButton, Md3Search,
    Md3Slider, Md3Switch, Md3Tabs, Md3TextField, MenuItem, MenuPopup, ModalDialog,
    ModalDialogBarrier, RadioButton, RadioGroup, RequestClose, SelectedTab, Slider, SliderRange,
    SliderStep, SliderValue, TextInput, ValueChange,
};

/// Returns the first descendant of `root` (including `root`) carrying `T`.
fn descendant_with<T: Component>(app: &App, root: Entity) -> Option<Entity> {
    let world = app.world();
    let mut pending = vec![root];
    while let Some(entity) = pending.pop() {
        if world.get::<T>(entity).is_some() {
            return Some(entity);
        }
        if let Some(children) = world.get::<Children>(entity) {
            pending.extend(children.iter().copied());
        }
    }
    None
}

/// Returns `true` when the entity carries a `Checked` marker.
fn is_checked(app: &App, entity: Entity) -> bool {
    app.world().get::<Checked>(entity).is_some()
}

#[test]
fn slider_native_value_change_updates_state_a11y_and_visuals() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .bounds(0.0, 100.0)
            .steps(Some(10))
            .value(20.0)
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    let entity = app.world().entity(slider);
    assert!(entity.contains::<Slider>());
    assert_eq!(entity.get::<SliderValue>().expect("slider value").0, 20.0);
    let range = entity.get::<SliderRange>().expect("slider range");
    assert_eq!((range.start(), range.end()), (0.0, 100.0));
    // WP-7/SL3: the native step is zeroed at spawn so Bevy's keyboard
    // handler cannot fight the Md3 `FocusedInput` observer (the Md3
    // reconciler snaps drag payloads instead).
    assert_eq!(entity.get::<SliderStep>().expect("slider step").0, 0.0);
    // A standard slider's handle is the 20 dp-wide child; the native
    // `SliderThumb` marker rides the invisible measure node (see the
    // slider spawn). At the nominal 192 dp length the value-20 thumb
    // (logical 0.2) paints at the inset-mapped 12.5 + 0.2 * 75 = 27.5 %.
    let thumb = children_of(&app, slider)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<Node>(*child)
                .is_some_and(|node| node.width == Val::Px(20.0))
        })
        .expect("slider thumb");
    let thumb_left = app.world().get::<Node>(thumb).expect("thumb node").left;
    let Val::Percent(initial_left) = thumb_left else {
        panic!("the thumb is positioned with a percentage offset");
    };
    assert!((initial_left - 27.5).abs() < 0.01);

    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 70.0_f32,
        is_final: true,
    });
    app.update();

    let world = app.world();
    assert_eq!(
        world
            .get::<SliderValue>(slider)
            .expect("native slider value")
            .0,
        70.0
    );
    assert_eq!(
        world
            .get::<Md3SliderState>(slider)
            .expect("slider state")
            .value,
        70.0
    );
    assert_eq!(
        world
            .get::<Md3A11yMeta>(slider)
            .expect("slider a11y")
            .numeric_value,
        Some(70.0)
    );
    let thumb_left = world.get::<Node>(thumb).expect("thumb node").left;
    let Val::Percent(updated_left) = thumb_left else {
        panic!("the thumb is positioned with a percentage offset");
    };
    // Logical 0.7 paints inset-mapped at 12.5 + 0.7 * 75 = 65 %.
    assert!(
        (updated_left - 65.0).abs() < 0.01,
        "the primary thumb tracks the new value"
    );
}

#[test]
fn slider_disabled_ignores_native_value_change() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let slider = {
        let mut commands = app.world_mut().commands();
        Md3Slider::new()
            .value(0.5)
            .disabled()
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    app.world_mut().trigger(ValueChange::<f32> {
        source: slider,
        value: 0.9_f32,
        is_final: true,
    });
    app.update();

    let world = app.world();
    assert_eq!(
        world
            .get::<Md3SliderState>(slider)
            .expect("slider state")
            .value,
        0.5,
        "a disabled slider keeps its value"
    );
    assert_eq!(
        world
            .get::<Md3A11yMeta>(slider)
            .expect("slider a11y")
            .numeric_value,
        Some(0.5),
        "the accessibility value stays in sync with the ignored change"
    );
}

#[test]
fn checkbox_and_switch_native_value_change_and_checked_sync() {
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
    app.update();

    assert!(app.world().entity(checkbox).contains::<Checkbox>());
    assert!(app.world().entity(switch).contains::<Checkbox>());
    assert!(!is_checked(&app, checkbox));
    assert!(!is_checked(&app, switch));

    // The MD3 checkbox owns its tri-state cycle, so a native boolean change is
    // interpreted as one user activation.
    app.world_mut()
        .get_mut::<Md3CheckboxState>(checkbox)
        .expect("checkbox state")
        .tristate = true;
    let toggles = observe_toggled(&mut app, switch);

    app.world_mut().trigger(ValueChange::<bool> {
        source: checkbox,
        value: true,
        is_final: true,
    });
    app.update();

    assert!(is_checked(&app, checkbox));
    let world = app.world();
    assert_eq!(
        world
            .get::<Md3CheckboxState>(checkbox)
            .expect("checkbox state")
            .value,
        Md3CheckboxValue::Checked
    );
    assert_eq!(
        world
            .get::<Md3A11yMeta>(checkbox)
            .expect("checkbox a11y")
            .toggled,
        Some(Md3A11yToggled::True)
    );

    app.world_mut().trigger(ValueChange::<bool> {
        source: switch,
        value: true,
        is_final: true,
    });
    app.update();

    assert!(is_checked(&app, switch));
    assert!(
        app.world()
            .get::<Md3SwitchState>(switch)
            .expect("switch state")
            .checked
    );
    assert_eq!(*toggles.lock().expect("toggle log"), vec![true]);
}

#[test]
fn radio_group_native_value_change_updates_checked_and_siblings() {
    let mut app = test_app();
    let theme = current_theme(&app);

    let mut group_state = Md3RadioGroupState::new(3);
    assert!(group_state.select(0));
    let group = app.world_mut().spawn((Node::default(), group_state)).id();

    let mut options = Vec::new();
    for index in 0..3 {
        let option = {
            let mut commands = app.world_mut().commands();
            Md3RadioButton::new(index)
                .selected(index == 0)
                .label(format!("Option {index}"))
                .spawn(&mut commands, group, &theme)
        };
        options.push(option);
    }
    app.update();

    assert!(app.world().entity(group).contains::<RadioGroup>());
    // md-inputs WP-3/T31: labelled options spawn inside a flex label
    // row, so the group's direct children are the rows and each row's
    // first flex child is the native radio control.
    let group_children = children_of(&app, group);
    assert_eq!(group_children.len(), 3);
    for (row, option) in group_children.iter().zip(&options) {
        let control = children_of(&app, *row)
            .first()
            .copied()
            .expect("label row control");
        assert_eq!(control, *option);
        assert!(app.world().entity(control).contains::<RadioButton>());
    }
    assert!(is_checked(&app, options[0]));
    assert!(!is_checked(&app, options[1]));
    assert!(!is_checked(&app, options[2]));

    let selections = observe_selection(&mut app, group);
    app.world_mut().trigger(ValueChange::<Entity> {
        source: group,
        value: options[2],
        is_final: true,
    });
    app.update();

    let world = app.world();
    assert_eq!(
        world
            .get::<Md3RadioGroupState>(group)
            .expect("radio group")
            .selected_index,
        Some(2)
    );
    assert!(!is_checked(&app, options[0]));
    assert!(!is_checked(&app, options[1]));
    assert!(is_checked(&app, options[2]));
    assert_eq!(*selections.lock().expect("selection log"), vec![2]);
}

#[test]
fn tabs_native_tablist_value_change_updates_selection_and_selected_tab() {
    let mut app = test_app();
    let tabs = spawn_ui(&mut app, |children, theme| {
        Md3Tabs::new(["A", "B", "C"]).spawn(children, theme)
    });

    // WP-7: the divider is an extra strip child; tab entities are the
    // ones carrying `Md3TabItem`. Since #350 the strip deliberately
    // carries no Bevy `Tab`/`TabList`: their roving tabindex parks
    // every non-selected tab off the tab order, while Flutter stops
    // on every tab's own `InkWell` focus node. The `SelectedTab`
    // mirror and the host `ValueChange` adoption below stay.
    let tab_entities: Vec<_> = children_of(&app, tabs)
        .into_iter()
        .filter(|entity| app.world().entity(*entity).contains::<Md3TabItem>())
        .collect();
    assert_eq!(tab_entities.len(), 3);
    assert!(
        !app.world()
            .entity(tabs)
            .contains::<bevy_ui_material::TabList>(),
        "no roving TabList on the strip (#350)"
    );
    assert_eq!(
        app.world()
            .get::<SelectedTab>(tabs)
            .expect("selected tab")
            .0,
        Some(tab_entities[0])
    );
    for tab in &tab_entities {
        assert!(
            !app.world().entity(*tab).contains::<bevy_ui_material::Tab>(),
            "no roving Tab widget on a tab slot (#350)"
        );
    }

    let selections = observe_selection(&mut app, tabs);
    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: tabs,
        value: Some(tab_entities[2]),
        is_final: true,
    });
    app.update();

    let world = app.world();
    assert_eq!(
        world
            .get::<Md3TabsState>(tabs)
            .expect("tabs state")
            .selected_index,
        2
    );
    assert_eq!(
        world.get::<SelectedTab>(tabs).expect("selected tab").0,
        Some(tab_entities[2])
    );
    assert_eq!(*selections.lock().expect("selection log"), vec![2]);
}

#[test]
fn dialog_and_modal_sheet_native_request_close_respects_dismissible() {
    let mut app = test_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        16,
    )));

    let dismissible = spawn_ui(&mut app, |children, theme| {
        Md3Dialog::new().spawn(children, theme)
    });
    let non_dismissible = spawn_ui(&mut app, |children, theme| {
        Md3Dialog::new().dismissible(false).spawn(children, theme)
    });
    let sheet = spawn_ui(&mut app, |children, theme| {
        Md3BottomSheet::new().modal().spawn(children, theme)
    });
    app.update();

    let dismissible_scrim = scrim_for(&mut app, dismissible);
    let non_dismissible_scrim = scrim_for(&mut app, non_dismissible);
    let sheet_scrim = scrim_for(&mut app, sheet);

    for surface in [dismissible, non_dismissible] {
        assert!(app.world().entity(surface).contains::<Dialog>());
        assert!(app.world().entity(surface).contains::<ModalDialog>());
    }
    for scrim in [dismissible_scrim, non_dismissible_scrim, sheet_scrim] {
        assert!(app.world().entity(scrim).contains::<ModalDialogBarrier>());
    }

    let dismissals = observe_dismissed(&mut app, dismissible);
    app.world_mut().trigger(RequestClose {
        source: dismissible_scrim,
    });
    app.update();
    // The dialog surface fades out over 150 ms before it collapses.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    for _ in 0..3 {
        app.update();
    }

    let world = app.world();
    assert!(
        !world
            .get::<Md3DialogState>(dismissible)
            .expect("dialog state")
            .open
    );
    assert_eq!(
        world.get::<Node>(dismissible).expect("dialog node").display,
        Display::None
    );
    assert_eq!(
        *dismissals.lock().expect("dismiss log"),
        vec![DismissReason::Escape]
    );

    let blocked_dismissals = observe_dismissed(&mut app, non_dismissible);
    app.world_mut().trigger(RequestClose {
        source: non_dismissible_scrim,
    });
    app.update();

    assert!(
        app.world()
            .get::<Md3DialogState>(non_dismissible)
            .expect("non-dismissible dialog state")
            .open
    );
    assert!(
        blocked_dismissals
            .lock()
            .expect("non-dismissible log")
            .is_empty()
    );

    app.world_mut().trigger(RequestClose {
        source: sheet_scrim,
    });
    app.update();

    let world = app.world();
    assert!(
        world
            .get::<Md3SheetState>(sheet)
            .expect("sheet state")
            .detent
            .is_hidden()
    );
    // The sheet runs the M3 exit fade before it collapses to `Display::None`.
    let mut hidden = false;
    for _ in 0..40 {
        app.update();
        if app.world().get::<Node>(sheet).expect("sheet node").display == Display::None {
            hidden = true;
            break;
        }
    }
    assert!(
        hidden,
        "the sheet fades out before collapsing to Display::None"
    );
}

#[test]
fn menu_spawns_native_menu_popup_and_menu_items() {
    let mut app = test_app();
    let parent = root(&mut app);
    let theme = current_theme(&app);

    let menu = {
        let mut commands = app.world_mut().commands();
        Md3Menu::new()
            .items([
                Md3MenuItem::new("edit", "Edit"),
                Md3MenuItem::new("duplicate", "Duplicate"),
                Md3MenuItem::new("delete", "Delete"),
            ])
            .spawn(&mut commands, parent, &theme)
    };
    app.update();

    assert!(app.world().entity(menu).contains::<MenuPopup>());
    let items = children_of(&app, menu)
        .into_iter()
        .filter(|child| app.world().get::<MenuItem>(*child).is_some())
        .count();
    assert_eq!(items, 3);
}

#[test]
fn text_field_and_search_mirror_native_text_input_and_enforce_max_chars() {
    let mut app = test_app();
    let field = spawn_ui(&mut app, |children, theme| {
        Md3TextField::new("Name")
            .max_chars(5)
            .spawn(children, theme)
    });
    let search = spawn_ui(&mut app, |children, theme| {
        Md3Search::new()
            .placeholder("Search")
            .spawn(children, theme)
    });
    app.update();

    let field_value =
        descendant_with::<Md3TextFieldValueText>(&app, field).expect("field value child");
    let search_query =
        descendant_with::<Md3SearchQueryText>(&app, search).expect("search query child");

    for child in [field_value, search_query] {
        assert!(app.world().entity(child).contains::<TextInput>());
        assert!(app.world().entity(child).contains::<EditableText>());
    }

    let clusters = "🌱🌾🌻🌷🌸🌺";
    app.world_mut()
        .entity_mut(field_value)
        .get_mut::<EditableText>()
        .expect("field editable text")
        .editor_mut()
        .set_text(clusters);
    app.update();

    let world = app.world();
    let state = world
        .get::<Md3TextFieldState>(field)
        .expect("text field state");
    assert_eq!(state.value, "🌱🌾🌻🌷🌸");
    assert_eq!(state.char_count(), 5);
    assert_eq!(
        world
            .get::<EditableText>(field_value)
            .expect("field editable text")
            .value()
            .to_string(),
        state.value,
        "the native buffer mirrors the truncated Material value"
    );
}

//! Native anchored selection toolbar actions.

use super::common::{field_state, settle, spawn_ui};
use super::helpers::attach_font;
use super::md_inputs_wp1_native_sync::native_app;
use super::{find_marked, focus, with_field_state};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input_focus::pointer_focus::PointerFocusPlugin;
use bevy::input_focus::{FocusCause, InputFocus, InputFocusPlugin};
use bevy::math::Vec2;
use bevy::picking::events::{PointerClick, PointerPress};
use bevy::picking::pointer::PointerButton;
use bevy::text::EditableText;
use bevy::ui_widgets::ButtonPlugin;
use bevy_ui_foundation::OverlayPortal;
use bevy_ui_foundation::input::native_text::queue_selection_edits;
use bevy_ui_foundation::test_support::pointer_at;
use bevy_ui_material::components::text_inputs::{
    Md3AnchoredSelectionToolbar, Md3NativeTextInput, Md3TextField, Md3TextFieldTapped,
    Md3TextSelectionAction, Md3TextSelectionActionRequested, Md3TextSelectionToolbarButton,
};
use bevy_ui_material::foundations::typography_aggregate::Md3TargetPlatform;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn setup_app(platform: Md3TargetPlatform) -> App {
    let mut app = native_app();
    if !app.is_plugin_added::<InputFocusPlugin>() {
        app.add_plugins(InputFocusPlugin);
    }
    if !app.is_plugin_added::<PointerFocusPlugin>() {
        app.add_plugins(PointerFocusPlugin);
    }
    if !app.is_plugin_added::<ButtonPlugin>() {
        app.add_plugins(ButtonPlugin);
    }
    app.world_mut()
        .resource_mut::<bevy_ui_material::foundations::theme::Md3Theme>()
        .platform = Some(platform);
    app
}

fn spawn_field(app: &mut App) -> (Entity, Entity) {
    let owner = spawn_ui(app, |parent, theme| {
        Md3TextField::new("Text")
            .value("hello world")
            .min_width(300.0)
            .spawn(parent, theme)
    });
    let editor = find_marked::<Md3NativeTextInput>(app, owner).expect("editor");
    attach_font(app, editor);
    for _ in 0..3 {
        settle(app);
    }
    (owner, editor)
}

fn select_world(app: &mut App, owner: Entity) {
    with_field_state(app, owner, |state| {
        state.set_selection_grapheme(6, 11);
    });
    for _ in 0..2 {
        settle(app);
    }
}

fn toolbar_button(app: &mut App, owner: Entity, action: Md3TextSelectionAction) -> Entity {
    let mut query = app
        .world_mut()
        .query::<(Entity, &Md3TextSelectionToolbarButton)>();
    let mut candidates: Vec<(Entity, Entity)> = query
        .iter(app.world())
        .filter(|(_, button)| button.action == action)
        .map(|(entity, button)| (entity, button.toolbar))
        .collect();
    candidates.sort_by_key(|(entity, _)| entity.index());
    for (entity, toolbar_entity) in candidates {
        // The button stores the row toolbar entity; the anchored portal is an ancestor.
        let mut cur = Some(toolbar_entity);
        let mut found = false;
        while let Some(e) = cur {
            if let Some(link) = app.world().get::<Md3AnchoredSelectionToolbar>(e).copied() {
                found = link.owner == owner;
                break;
            }
            cur = app
                .world()
                .get::<bevy::ecs::hierarchy::ChildOf>(e)
                .map(bevy::ecs::hierarchy::ChildOf::parent);
        }
        if found {
            return entity;
        }
    }
    panic!("missing anchored toolbar button {action:?}");
}

fn press_and_click(app: &mut App, entity: Entity) {
    let position = Vec2::new(10.0, 10.0);
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer_at(position),
        button: PointerButton::Primary,
        hit: super::hit_data(),
        count: 1,
    });
    settle(app);
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: pointer_at(position),
        button: PointerButton::Primary,
        hit: super::hit_data(),
        duration: Duration::from_millis(50),
        count: 1,
    });
    for _ in 0..3 {
        settle(app);
    }
}

fn anchored_portal_open(app: &mut App, owner: Entity) -> bool {
    let mut query = app
        .world_mut()
        .query::<(&Md3AnchoredSelectionToolbar, &OverlayPortal)>();
    query
        .iter(app.world())
        .any(|(link, portal)| link.owner == owner && portal.open)
}

fn assert_select_all(platform: Md3TargetPlatform, expect_open: bool) {
    let mut app = setup_app(platform);
    let (owner, editor) = spawn_field(&mut app);
    focus(&mut app, editor, FocusCause::Navigated);
    select_world(&mut app, owner);
    let button = toolbar_button(&mut app, owner, Md3TextSelectionAction::SelectAll);
    press_and_click(&mut app, button);

    assert_eq!(field_state(&app, owner).value, "hello world");
    assert_eq!(
        field_state(&app, owner).selected_text(),
        Some("hello world")
    );
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(editor));
    assert_eq!(anchored_portal_open(&mut app, owner), expect_open);
}

#[test]
fn anchored_select_all_applies_and_keeps_focus_android() {
    assert_select_all(Md3TargetPlatform::Android, true);
}

#[test]
fn anchored_select_all_applies_and_closes_on_linux() {
    assert_select_all(Md3TargetPlatform::Linux, false);
}

#[test]
fn anchored_copy_uses_clipboard_without_event() {
    let mut app = setup_app(Md3TargetPlatform::Linux);
    app.insert_resource(bevy::clipboard::Clipboard::default());
    let (owner, editor) = spawn_field(&mut app);
    focus(&mut app, editor, FocusCause::Navigated);
    select_world(&mut app, owner);

    let actions: Arc<Mutex<Vec<Md3TextSelectionAction>>> = Arc::new(Mutex::new(Vec::new()));
    let taps: Arc<Mutex<u32>> = Arc::new(Mutex::new(0));
    let sink = Arc::clone(&actions);
    let tap_sink = Arc::clone(&taps);
    app.world_mut()
        .entity_mut(owner)
        .observe(move |event: On<Md3TextSelectionActionRequested>| {
            sink.lock().expect("actions").push(event.action);
        })
        .observe(move |_event: On<Md3TextFieldTapped>| {
            *tap_sink.lock().expect("taps") += 1;
        });

    let button = toolbar_button(&mut app, owner, Md3TextSelectionAction::Copy);
    press_and_click(&mut app, button);

    let mut clipboard = app.world_mut().resource_mut::<bevy::clipboard::Clipboard>();
    let mut read = clipboard.fetch_text();
    let copied = match read.poll_result() {
        Some(Ok(text)) => text,
        _ => String::new(),
    };
    assert_eq!(copied, "world");
    assert_eq!(field_state(&app, owner).selected_text(), Some("world"));
    assert!(!anchored_portal_open(&mut app, owner));
    assert!(actions.lock().expect("actions").is_empty());

    // The next selection of the user opens the toolbar again.
    for (cursor, anchor) in [(2, None), (5, Some(0))] {
        let mut editable = app
            .world_mut()
            .get_mut::<EditableText>(editor)
            .expect("editor");
        queue_selection_edits(&mut editable, cursor, anchor, 11);
        settle(&mut app);
        settle(&mut app);
        assert_eq!(anchored_portal_open(&mut app, owner), anchor.is_some());
    }
    assert_eq!(*taps.lock().expect("taps"), 0);
}

#[test]
fn anchored_copy_collapses_selection_on_android() {
    let mut app = setup_app(Md3TargetPlatform::Android);
    app.insert_resource(bevy::clipboard::Clipboard::default());
    let (owner, editor) = spawn_field(&mut app);
    focus(&mut app, editor, FocusCause::Navigated);
    select_world(&mut app, owner);
    let button = toolbar_button(&mut app, owner, Md3TextSelectionAction::Copy);
    press_and_click(&mut app, button);

    let state = field_state(&app, owner);
    assert_eq!(state.selected_text(), None);
    assert_eq!(state.cursor_grapheme(), 11);
    assert!(!anchored_portal_open(&mut app, owner));
}

#[test]
fn anchored_copy_without_clipboard_emits_toolbar_event_once() {
    // No native text-input plugin, so no clipboard-dependent apply_text_edits system.
    let mut app = super::common::test_app();
    if !app.is_plugin_added::<InputFocusPlugin>() {
        app.add_plugins(InputFocusPlugin);
    }
    if !app.is_plugin_added::<PointerFocusPlugin>() {
        app.add_plugins(PointerFocusPlugin);
    }
    if !app.is_plugin_added::<ButtonPlugin>() {
        app.add_plugins(ButtonPlugin);
    }
    app.world_mut()
        .remove_resource::<bevy::clipboard::Clipboard>();

    let owner = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Text")
            .value("hello world")
            .min_width(300.0)
            .spawn(parent, theme)
    });
    settle(&mut app);
    focus(&mut app, owner, FocusCause::Navigated);
    select_world(&mut app, owner);

    let actions: Arc<Mutex<Vec<Md3TextSelectionAction>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&actions);
    app.world_mut()
        .add_observer(move |event: On<Md3TextSelectionActionRequested>| {
            sink.lock().expect("actions").push(event.action);
        });

    let button = toolbar_button(&mut app, owner, Md3TextSelectionAction::Copy);
    press_and_click(&mut app, button);

    let actions = actions.lock().expect("actions").clone();
    assert_eq!(actions, vec![Md3TextSelectionAction::Copy]);
    assert_eq!(field_state(&app, owner).selected_text(), Some("world"));
}

#[test]
fn anchored_cut_removes_selected_text_with_clipboard() {
    let mut app = setup_app(Md3TargetPlatform::Linux);
    app.insert_resource(bevy::clipboard::Clipboard::default());
    let (owner, editor) = spawn_field(&mut app);
    focus(&mut app, editor, FocusCause::Navigated);
    select_world(&mut app, owner);
    let button = toolbar_button(&mut app, owner, Md3TextSelectionAction::Cut);
    press_and_click(&mut app, button);

    // If the system clipboard write fails, cut_selection_action keeps the
    // selection unchanged; this assert would then show that environment issue.
    assert_eq!(field_state(&app, owner).value, "hello ");
    assert!(!anchored_portal_open(&mut app, owner));
}

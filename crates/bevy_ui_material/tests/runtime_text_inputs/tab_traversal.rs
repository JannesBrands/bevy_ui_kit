//! Issue #351: `Tab`/`Shift+Tab` traversal between two default
//! `Md3TextField`s in a full app (native text pipeline installed, so
//! focus rests on each field's inner native editor, not on the field
//! root carrying the `TabIndex` stop).
//!
//! Keys go through real `KeyboardInput` messages (press frame, release
//! frame) on the primary window — the same channel the winit backend
//! and the parity driver write — never through a direct traversal call.

use super::common::shared::settle_frames;
use super::common::{current_theme, field_state, pin_standard_density_theme, write_key};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::prelude::Node;
use bevy::window::PrimaryWindow;

use bevy::prelude::MinimalPlugins;
use bevy::time::TimeUpdateStrategy;
use bevy_ui_material::Md3Plugin;
use bevy_ui_material::components::text_inputs::{
    Md3NativeTextInput, Md3Search, Md3TextField, Md3TextFieldClearButton,
};

/// A full windowed app like `native_app`, plus the visibility
/// propagation a real `DefaultPlugins` app runs (without it every
/// stop reads hidden and no tab engine can gather it).
fn native_window_app() -> App {
    use bevy::asset::AssetApp as _;

    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        bevy::camera::visibility::VisibilityPlugin,
        bevy::input::InputPlugin,
        bevy::input_focus::InputDispatchPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
        bevy::text::TextPlugin,
        bevy::ui::UiPlugin,
        bevy::ui_widgets::TextInputPlugin,
        Md3Plugin,
    ));
    pin_standard_density_theme(&mut app);
    app.add_message::<bevy::window::Ime>();
    app.world_mut()
        .spawn((bevy::window::Window::default(), PrimaryWindow));
    app.world_mut()
        .resource_mut::<bevy::a11y::AccessibilityRequested>()
        .set(true);
    app.init_asset::<bevy::image::Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
    app.init_asset::<bevy::mesh::Mesh>();
    app.init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(
        std::time::Duration::ZERO,
    ));
    app.world_mut()
        .resource_mut::<bevy::time::Time<bevy::time::Virtual>>()
        .set_max_delta(std::time::Duration::from_secs(60));
    app.finish();
    app.update();
    app
}

/// The primary window entity keys are addressed to.
fn window_entity(app: &mut App) -> Entity {
    let mut query = app
        .world_mut()
        .query_filtered::<Entity, bevy::ecs::query::With<PrimaryWindow>>();
    query.iter(app.world()).next().expect("primary window")
}

/// Writes one real key transition and runs one frame.
fn key_transition(app: &mut App, window: Entity, key_code: KeyCode, state: ButtonState) {
    let logical = match key_code {
        KeyCode::Tab => Key::Tab,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => Key::Shift,
        _ => unreachable!("only Tab/Shift transitions are driven here"),
    };
    write_key(
        app,
        KeyboardInput {
            key_code,
            logical_key: logical,
            state,
            text: None,
            repeat: false,
            window,
        },
    );
    app.update();
}

/// A full key tap: press frame, release frame (the parity driver's
/// press+release shape, split over two frames like a real key).
fn tap_key(app: &mut App, window: Entity, key_code: KeyCode) {
    key_transition(app, window, key_code, ButtonState::Pressed);
    key_transition(app, window, key_code, ButtonState::Released);
    settle_frames(app, 2);
}

/// `Tab` tap, optionally with `Shift` held across the press.
fn tap_tab(app: &mut App, window: Entity, shift: bool) {
    if shift {
        key_transition(app, window, KeyCode::ShiftLeft, ButtonState::Pressed);
    }
    tap_key(app, window, KeyCode::Tab);
    if shift {
        key_transition(app, window, KeyCode::ShiftLeft, ButtonState::Released);
    }
    settle_frames(app, 1);
}

/// Spawns two default text fields under one root node, like the
/// parity cases do.
fn two_fields(app: &mut App) -> (Entity, Entity) {
    let theme = current_theme(app);
    let mut fields = Vec::new();
    {
        let mut commands = app.world_mut().commands();
        commands.spawn(Node::default()).with_children(|parent| {
            fields.push(Md3TextField::new("First").spawn(parent, &theme));
            fields.push(Md3TextField::new("Second").spawn(parent, &theme));
        });
    }
    app.world_mut().flush();
    settle_frames(app, 3);
    (fields[0], fields[1])
}

/// Spawns fields built by `build` under one root node.
fn spawn_fields(
    app: &mut App,
    build: impl Fn(
        &mut Vec<Entity>,
        &mut bevy::ecs::hierarchy::ChildSpawnerCommands<'_>,
        &bevy_ui_material::Md3Theme,
    ),
) -> Vec<Entity> {
    let theme = current_theme(app);
    let mut fields = Vec::new();
    {
        let mut commands = app.world_mut().commands();
        commands.spawn(Node::default()).with_children(|parent| {
            build(&mut fields, parent, &theme);
        });
    }
    app.world_mut().flush();
    settle_frames(app, 3);
    fields
}

/// Which of `fields` currently owns focus (its state flag), if any.
fn focused_field(app: &App, fields: impl IntoIterator<Item = Entity>) -> Option<Entity> {
    fields
        .into_iter()
        .find(|field| field_state(app, *field).focused)
}

#[test]
fn second_tab_moves_focus_to_the_second_field() {
    let mut app = native_window_app();
    let (first, second) = two_fields(&mut app);
    let window = window_entity(&mut app);
    let focused = |app: &App, app_focus: &App| {
        let _ = app_focus;
        focused_field(app, [first, second])
    };

    assert_eq!(focused(&app, &app), None, "no field focused at start");
    tap_tab(&mut app, window, false);
    assert_eq!(
        focused(&app, &app),
        Some(first),
        "first Tab focuses the first field (InputFocus: {:?})",
        app.world().resource::<InputFocus>().get()
    );

    tap_tab(&mut app, window, false);
    assert_eq!(
        focused(&app, &app),
        Some(second),
        "second Tab moves to the second field (InputFocus: {:?})",
        app.world().resource::<InputFocus>().get()
    );

    tap_tab(&mut app, window, false);
    assert_eq!(
        focused(&app, &app),
        Some(first),
        "third Tab wraps to the first field"
    );

    tap_tab(&mut app, window, true);
    assert_eq!(
        focused(&app, &app),
        Some(second),
        "Shift+Tab from the first field wraps back to the second"
    );

    tap_tab(&mut app, window, true);
    assert_eq!(
        focused(&app, &app),
        Some(first),
        "Shift+Tab moves back to the first field"
    );
}

/// A disabled field in between is skipped; a read-only field stays a
/// tab stop (Flutter: `readOnly` fields remain focusable/selectable,
/// `editable_text.dart` focus traversal only skips nodes that cannot
/// request focus, and a disabled `TextField` cannot).
#[test]
fn tab_skips_disabled_field_but_lands_on_read_only_field() {
    let mut app = native_window_app();
    let fields = spawn_fields(&mut app, |fields, parent, theme| {
        fields.push(Md3TextField::new("First").spawn(parent, theme));
        fields.push(
            Md3TextField::new("Disabled")
                .disabled(true)
                .spawn(parent, theme),
        );
        fields.push(
            Md3TextField::new("ReadOnly")
                .value("abc")
                .read_only(true)
                .spawn(parent, theme),
        );
        fields.push(Md3TextField::new("Last").spawn(parent, theme));
    });
    let window = window_entity(&mut app);
    let focused = |app: &App| {
        fields
            .iter()
            .copied()
            .find(|field| field_state(app, *field).focused)
    };

    tap_tab(&mut app, window, false);
    assert_eq!(
        focused(&app),
        Some(fields[0]),
        "Tab reaches the first field"
    );
    tap_tab(&mut app, window, false);
    assert_eq!(
        focused(&app),
        Some(fields[2]),
        "Tab skips the disabled field and lands on the read-only field"
    );
    tap_tab(&mut app, window, false);
    assert_eq!(focused(&app), Some(fields[3]), "Tab reaches the last field");
    tap_tab(&mut app, window, false);
    assert_eq!(
        focused(&app),
        Some(fields[0]),
        "Tab wraps past the end back to the first field (disabled skipped)"
    );
    tap_tab(&mut app, window, true);
    assert_eq!(
        focused(&app),
        Some(fields[3]),
        "Shift+Tab wraps back to the last field"
    );
    tap_tab(&mut app, window, true);
    assert_eq!(
        focused(&app),
        Some(fields[2]),
        "Shift+Tab skips the disabled field backwards too"
    );
}

/// A multiline field does not keep `Tab`: Flutter binds `Tab` to
/// `NextFocusIntent` at the app level (`widgets/app.dart` default
/// shortcuts) and the macOS `insertTab:` selector to the same intent
/// (`default_text_editing_shortcuts.dart`), so `Tab` moves focus and
/// inserts nothing — single-line fields behave the same.
#[test]
fn tab_in_multiline_field_moves_focus_and_inserts_no_tab() {
    let mut app = native_window_app();
    let fields = spawn_fields(&mut app, |fields, parent, theme| {
        fields.push(
            Md3TextField::new("Bio")
                .value("ab")
                .max_lines(3)
                .spawn(parent, theme),
        );
        fields.push(Md3TextField::new("Name").spawn(parent, theme));
    });
    let window = window_entity(&mut app);

    tap_tab(&mut app, window, false);
    assert!(
        field_state(&app, fields[0]).focused,
        "first Tab reaches the multiline field"
    );
    tap_tab(&mut app, window, false);
    assert!(
        field_state(&app, fields[1]).focused,
        "Tab moves out of the multiline field to the next field"
    );
    assert_eq!(
        field_state(&app, fields[0]).value,
        "ab",
        "Tab inserts no tab character and no newline"
    );
}

/// The parity driver writes press and release in one frame; a real
/// key tap in one batch must still traverse exactly once per tap.
#[test]
fn tab_pressed_and_released_in_one_frame_traverses_once_per_tap() {
    let mut app = native_window_app();
    let (first, second) = two_fields(&mut app);
    let window = window_entity(&mut app);

    for expected in [first, second, first] {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            write_key(
                &mut app,
                KeyboardInput {
                    key_code: KeyCode::Tab,
                    logical_key: Key::Tab,
                    state,
                    text: None,
                    repeat: false,
                    window,
                },
            );
        }
        app.update();
        settle_frames(&mut app, 2);
        assert_eq!(
            focused_field(&app, [first, second]),
            Some(expected),
            "one same-frame Tab tap moves exactly one stop"
        );
    }
}

/// A field's clear button is its own tab stop while visible (it is a
/// button: Flutter tab order includes focusable suffix buttons), so
/// `Tab` from the focused field lands on its clear button and the
/// next `Tab` leaves the field entirely.
#[test]
fn tab_from_field_with_value_lands_on_its_clear_button_then_leaves() {
    let mut app = native_window_app();
    let fields = spawn_fields(&mut app, |fields, parent, theme| {
        fields.push(
            Md3TextField::new("First")
                .value("x")
                .clear_button(true)
                .spawn(parent, theme),
        );
        fields.push(Md3TextField::new("Second").spawn(parent, theme));
    });
    let window = window_entity(&mut app);
    let clear = super::find_marked::<Md3TextFieldClearButton>(&app, fields[0])
        .expect("clear button entity");

    tap_tab(&mut app, window, false);
    assert!(
        field_state(&app, fields[0]).focused,
        "first Tab reaches the first field"
    );
    settle_frames(&mut app, 3);
    tap_tab(&mut app, window, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(clear),
        "Tab from the filled field lands on its visible clear button"
    );
    tap_tab(&mut app, window, false);
    assert!(
        field_state(&app, fields[1]).focused,
        "the next Tab leaves the first field for the second"
    );
}

/// The search surface's native editor is a descendant focus too:
/// `Tab` from the search bar moves to the next field.
#[test]
fn tab_from_search_bar_moves_to_the_next_field() {
    let mut app = native_window_app();
    let fields = spawn_fields(&mut app, |fields, parent, theme| {
        fields.push(Md3Search::new().spawn(parent, theme));
        fields.push(Md3TextField::new("Name").spawn(parent, theme));
    });
    let window = window_entity(&mut app);

    tap_tab(&mut app, window, false);
    let search_focused = app
        .world()
        .get::<bevy_ui_material::components::text_inputs::Md3SearchState>(fields[0])
        .is_some_and(|state| state.focused);
    assert!(search_focused, "first Tab reaches the search bar");
    let _native = super::find_marked::<Md3NativeTextInput>(&app, fields[0]);
    tap_tab(&mut app, window, false);
    assert!(
        field_state(&app, fields[1]).focused,
        "Tab moves from the search bar to the next field"
    );
}

/// The stop whose subtree currently holds `InputFocus` (the focus
/// itself or its nearest ancestor among `roots`).
fn focus_within(app: &App, roots: &[Entity]) -> Option<Entity> {
    let world = app.world();
    let focus = world.resource::<InputFocus>().get()?;
    if roots.contains(&focus) {
        return Some(focus);
    }
    let mut current = focus;
    for _ in 0..32 {
        current = world.get::<bevy::ecs::hierarchy::ChildOf>(current)?.0;
        if roots.contains(&current) {
            return Some(current);
        }
    }
    None
}

/// Moves `entity` to the end of its parent's children (children
/// order changes, entity indices do not).
fn move_to_end(app: &mut App, entity: Entity) {
    let parent = app
        .world()
        .get::<bevy::ecs::hierarchy::ChildOf>(entity)
        .expect("field has a parent")
        .0;
    app.world_mut()
        .entity_mut(entity)
        .remove::<bevy::ecs::hierarchy::ChildOf>();
    app.world_mut()
        .entity_mut(entity)
        .insert(bevy::ecs::hierarchy::ChildOf(parent));
    settle_frames(app, 2);
}

/// Review (b): Tab order follows the tree (children) order, not
/// entity/spawn order — three fields reordered in the hierarchy
/// traverse in layout order, Shift+Tab is the exact inverse, and a
/// despawned-then-respawned middle field (whose entity index is
/// reused) keeps its layout position at the end.
#[test]
fn tab_follows_children_order_not_spawn_order_and_survives_respawn() {
    let mut app = native_window_app();
    let fields = spawn_fields(&mut app, |fields, parent, theme| {
        fields.push(Md3TextField::new("A").spawn(parent, theme));
        fields.push(Md3TextField::new("B").spawn(parent, theme));
        fields.push(Md3TextField::new("C").spawn(parent, theme));
    });
    let (a, b, c) = (fields[0], fields[1], fields[2]);
    assert!(
        a.index() < b.index() && b.index() < c.index(),
        "spawn (entity index) order is A, B, C"
    );
    // Children order becomes C, A, B without touching entity indices.
    move_to_end(&mut app, a);
    move_to_end(&mut app, b);
    let window = window_entity(&mut app);
    let focused = |app: &App| focused_field(app, [a, b, c]);

    for expected in [c, a, b, c] {
        tap_tab(&mut app, window, false);
        assert_eq!(
            focused(&app),
            Some(expected),
            "Tab follows children order C, A, B, wrap to C"
        );
    }
    for expected in [b, a, c] {
        tap_tab(&mut app, window, true);
        assert_eq!(
            focused(&app),
            Some(expected),
            "Shift+Tab is the exact inverse"
        );
    }

    // Despawn the middle field (A in layout order) and respawn it:
    // the new field appends at the end of the children, wherever
    // its reused entity index lands.
    app.world_mut().despawn(a);
    settle_frames(&mut app, 2);
    let theme = current_theme(&app);
    let parent = app
        .world()
        .get::<bevy::ecs::hierarchy::ChildOf>(c)
        .expect("parent")
        .0;
    let a2 = {
        let mut commands = app.world_mut().commands();
        let mut spawned = Entity::PLACEHOLDER;
        commands.entity(parent).with_children(|children| {
            spawned = Md3TextField::new("A2").spawn(children, &theme);
        });
        spawned
    };
    app.world_mut().flush();
    settle_frames(&mut app, 3);
    let focused2 = |app: &App| focused_field(app, [a2, b, c]);

    // Focus is on C; layout order is now C, B, A2.
    for expected in [b, a2, c] {
        tap_tab(&mut app, window, false);
        assert_eq!(
            focused2(&app),
            Some(expected),
            "after respawn Tab follows the new layout order C, B, A2"
        );
    }
    tap_tab(&mut app, window, true);
    assert_eq!(
        focused2(&app),
        Some(a2),
        "Shift+Tab inverts the respawned order too"
    );
}

/// Review (c): a mixed button → field → button sequence traverses in
/// tree order in both directions (the field's inner editor focus
/// resolves through the same upstream navigation as the buttons).
#[test]
fn tab_traverses_button_field_button_in_both_directions() {
    let mut app = native_window_app();
    let theme = current_theme(&app);
    let root = app.world_mut().spawn(Node::default()).id();
    let button1 = {
        let mut commands = app.world_mut().commands();
        bevy_ui_material::Md3CommonButton::new("One").spawn(&mut commands, root, &theme)
    };
    let field = {
        let mut commands = app.world_mut().commands();
        let mut spawned = Entity::PLACEHOLDER;
        commands.entity(root).with_children(|children| {
            spawned = Md3TextField::new("Middle").spawn(children, &theme);
        });
        spawned
    };
    let button2 = {
        let mut commands = app.world_mut().commands();
        bevy_ui_material::Md3CommonButton::new("Two").spawn(&mut commands, root, &theme)
    };
    app.world_mut().flush();
    settle_frames(&mut app, 3);
    let stops = [button1, field, button2];
    let window = window_entity(&mut app);

    for expected in [button1, field, button2, button1] {
        tap_tab(&mut app, window, false);
        assert_eq!(
            focus_within(&app, &stops),
            Some(expected),
            "Tab: button, field, button, wrap"
        );
    }
    for expected in [button2, field, button1] {
        tap_tab(&mut app, window, true);
        assert_eq!(
            focus_within(&app, &stops),
            Some(expected),
            "Shift+Tab inverts: button, field, button"
        );
    }
}

/// Review (a): a real open `Md3Dialog` with two text fields traps
/// Tab/Shift+Tab inside the dialog — the field behind it is never
/// reached while the dialog is open.
#[test]
fn tab_stays_inside_open_md3_dialog() {
    let mut app = native_window_app();
    let theme = current_theme(&app);
    let mut inner: Vec<Entity> = Vec::new();
    let mut outside = Entity::PLACEHOLDER;
    let dialog = {
        let mut commands = app.world_mut().commands();
        let root = commands.spawn(Node::default()).id();
        commands.entity(root).with_children(|parent| {
            outside = Md3TextField::new("Outside").spawn(parent, &theme);
        });
        let mut surface = Entity::PLACEHOLDER;
        commands.entity(root).with_children(|parent| {
            surface = bevy_ui_material::Md3Dialog::new()
                .title("Trap")
                .spawn_with_content(parent, &theme, |content, _surface| {
                    inner.push(Md3TextField::new("Inside1").spawn(content, &theme));
                    inner.push(Md3TextField::new("Inside2").spawn(content, &theme));
                });
        });
        surface
    };
    app.world_mut().flush();
    settle_frames(&mut app, 6);
    // Bevy's ModalDialog observer moves focus into the dialog after
    // a 0.1 s delayed command; advance virtual time so it lands.
    for _ in 0..3 {
        super::common::tick(&mut app, std::time::Duration::from_millis(100));
    }
    settle_frames(&mut app, 3);
    assert!(
        app.world()
            .get::<bevy::input_focus::tab_navigation::TabGroup>(dialog)
            .is_some_and(|group| group.modal),
        "the open dialog surface carries the modal TabGroup"
    );
    let stops = [outside, inner[0], inner[1]];
    let window = window_entity(&mut app);

    let mut visited: Vec<Entity> = Vec::new();
    for _ in 0..4 {
        tap_tab(&mut app, window, false);
        let focused = focus_within(&app, &stops).expect("some stop focused after Tab");
        assert_ne!(
            focused, outside,
            "Tab never leaves the open dialog for the field behind it"
        );
        visited.push(focused);
    }
    assert!(
        visited.contains(&inner[0]) && visited.contains(&inner[1]),
        "Tab visits both dialog fields, got {visited:?}"
    );
    assert!(
        visited.windows(2).all(|pair| pair[0] != pair[1]),
        "Tab alternates between the dialog fields, got {visited:?}"
    );
    for _ in 0..2 {
        tap_tab(&mut app, window, true);
        assert_ne!(
            focus_within(&app, &stops),
            Some(outside),
            "Shift+Tab never leaves the open dialog either"
        );
    }
}

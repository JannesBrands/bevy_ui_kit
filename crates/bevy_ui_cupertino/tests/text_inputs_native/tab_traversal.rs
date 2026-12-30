//! Issue #351 (Cupertino mirror): `Tab`/`Shift+Tab` between two
//! default `CupertinoTextField`s in a full app (native text pipeline
//! installed, so focus rests on each field's inner native editor,
//! not on the field root carrying the `TabIndex` stop).
//!
//! Keys go through real `KeyboardInput` messages (press frame,
//! release frame) addressed to the primary window.

use super::{settle, state_of};

use std::time::Duration;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::prelude::{Commands, MinimalPlugins, Node};
use bevy::time::TimeUpdateStrategy;
use bevy::window::PrimaryWindow;
use bevy_ui_cupertino::CupertinoButton;
use bevy_ui_cupertino::CupertinoPlugin;
use bevy_ui_cupertino::components::containment::CupertinoAlertDialog;
use bevy_ui_cupertino::components::text_inputs::{CupertinoClearButtonMode, CupertinoTextField};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

/// Full windowed app: native text pipeline + visibility propagation
/// (a real `DefaultPlugins` app runs both; without visibility every
/// stop reads hidden to the tab gather).
fn full_app() -> App {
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
        bevy_a11y::AccessibilityPlugin,
        CupertinoPlugin,
    ));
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
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<bevy::time::Time<bevy::time::Virtual>>()
        .set_max_delta(Duration::from_secs(60));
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
    super::write_key(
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

/// `Tab` tap (press frame, release frame), optionally with `Shift`
/// held across the press.
fn tap_tab(app: &mut App, window: Entity, shift: bool) {
    if shift {
        key_transition(app, window, KeyCode::ShiftLeft, ButtonState::Pressed);
    }
    key_transition(app, window, KeyCode::Tab, ButtonState::Pressed);
    key_transition(app, window, KeyCode::Tab, ButtonState::Released);
    if shift {
        key_transition(app, window, KeyCode::ShiftLeft, ButtonState::Released);
    }
    settle(app, 2);
}

/// Spawns fields built by `build` under one root node.
fn spawn_fields(
    app: &mut App,
    build: impl Fn(&mut Vec<Entity>, &mut Commands<'_, '_>, Entity, &CupertinoThemeData),
) -> Vec<Entity> {
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut fields = Vec::new();
    {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        build(&mut fields, &mut commands, parent, &theme);
    }
    app.world_mut().flush();
    settle(app, 3);
    fields
}

/// Which of `fields` currently owns focus (its state flag), if any.
fn focused_field(app: &App, fields: &[Entity]) -> Option<Entity> {
    fields
        .iter()
        .copied()
        .find(|field| state_of(app, *field).focused)
}

#[test]
fn second_tab_moves_focus_to_the_second_cupertino_field() {
    let mut app = full_app();
    let fields = spawn_fields(&mut app, |fields, commands, parent, theme| {
        fields.push(CupertinoTextField::new().spawn(commands, parent, theme));
        fields.push(CupertinoTextField::new().spawn(commands, parent, theme));
    });
    let window = window_entity(&mut app);

    assert_eq!(focused_field(&app, &fields), None);
    tap_tab(&mut app, window, false);
    assert_eq!(
        focused_field(&app, &fields),
        Some(fields[0]),
        "first Tab focuses the first field (InputFocus: {:?})",
        app.world().resource::<InputFocus>().get()
    );
    tap_tab(&mut app, window, false);
    assert_eq!(
        focused_field(&app, &fields),
        Some(fields[1]),
        "second Tab moves to the second field (InputFocus: {:?})",
        app.world().resource::<InputFocus>().get()
    );
    tap_tab(&mut app, window, false);
    assert_eq!(
        focused_field(&app, &fields),
        Some(fields[0]),
        "third Tab wraps to the first field"
    );
    tap_tab(&mut app, window, true);
    assert_eq!(
        focused_field(&app, &fields),
        Some(fields[1]),
        "Shift+Tab wraps back to the second field"
    );
}

/// Disabled fields are skipped, read-only fields stay tab stops, a
/// multiline field does not keep `Tab` (Flutter binds it to
/// `NextFocusIntent`), and the clear button is not a stop (Flutter's
/// is a `GestureDetector`, `cupertino/text_field.dart` clear button).
#[test]
fn tab_skips_disabled_lands_on_read_only_and_leaves_multiline() {
    let mut app = full_app();
    let fields = spawn_fields(&mut app, |fields, commands, parent, theme| {
        fields.push(
            CupertinoTextField::new()
                .value("ab")
                .max_lines(None)
                .clear_button_mode(CupertinoClearButtonMode::Always)
                .spawn(commands, parent, theme),
        );
        fields.push(
            CupertinoTextField::new()
                .disabled(true)
                .spawn(commands, parent, theme),
        );
        fields.push(
            CupertinoTextField::new()
                .value("abc")
                .read_only(true)
                .spawn(commands, parent, theme),
        );
        fields.push(CupertinoTextField::new().spawn(commands, parent, theme));
    });
    let window = window_entity(&mut app);

    tap_tab(&mut app, window, false);
    assert_eq!(
        focused_field(&app, &fields),
        Some(fields[0]),
        "first Tab reaches the multiline field"
    );
    tap_tab(&mut app, window, false);
    assert_eq!(
        focused_field(&app, &fields),
        Some(fields[2]),
        "Tab leaves the multiline field (no tab inserted, clear button \
         not a stop) and skips the disabled field onto the read-only one"
    );
    assert_eq!(
        state_of(&app, fields[0]).value,
        "ab",
        "Tab inserted nothing into the multiline field"
    );
    tap_tab(&mut app, window, false);
    assert_eq!(focused_field(&app, &fields), Some(fields[3]));
    tap_tab(&mut app, window, true);
    assert_eq!(
        focused_field(&app, &fields),
        Some(fields[2]),
        "Shift+Tab moves back to the read-only field"
    );
}

/// The stop whose subtree currently holds `InputFocus`.
fn focus_within(app: &App, roots: &[Entity]) -> Option<Entity> {
    let world = app.world();
    let focus = world.resource::<InputFocus>().get()?;
    if roots.contains(&focus) {
        return Some(focus);
    }
    let mut current = focus;
    for _ in 0..32 {
        current = world.get::<ChildOf>(current)?.0;
        if roots.contains(&current) {
            return Some(current);
        }
    }
    None
}

/// Moves `entity` to the end of its parent's children (children
/// order changes, entity indices do not).
fn move_to_end(app: &mut App, entity: Entity) {
    let parent = app.world().get::<ChildOf>(entity).expect("parent").0;
    app.world_mut().entity_mut(entity).remove::<ChildOf>();
    app.world_mut().entity_mut(entity).insert(ChildOf(parent));
    settle(app, 2);
}

/// Advances virtual time so delayed commands (the modal focus move)
/// land, then freezes the clock again.
fn advance_time(app: &mut App, ms: u64) {
    app.world_mut()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            ms,
        )));
    app.update();
    app.world_mut()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
}

/// Review (b): Tab order follows the tree (children) order, not
/// entity/spawn order, inverts exactly under Shift+Tab, and a
/// despawned-then-respawned field keeps its (appended) layout place.
#[test]
fn tab_follows_children_order_not_spawn_order_and_survives_respawn() {
    let mut app = full_app();
    let fields = spawn_fields(&mut app, |fields, commands, parent, theme| {
        fields.push(CupertinoTextField::new().spawn(commands, parent, theme));
        fields.push(CupertinoTextField::new().spawn(commands, parent, theme));
        fields.push(CupertinoTextField::new().spawn(commands, parent, theme));
    });
    let (a, b, c) = (fields[0], fields[1], fields[2]);
    assert!(a.index() < b.index() && b.index() < c.index());
    move_to_end(&mut app, a);
    move_to_end(&mut app, b);
    let window = window_entity(&mut app);

    for expected in [c, a, b, c] {
        tap_tab(&mut app, window, false);
        assert_eq!(
            focused_field(&app, &[a, b, c]),
            Some(expected),
            "Tab follows children order C, A, B, wrap to C"
        );
    }
    for expected in [b, a, c] {
        tap_tab(&mut app, window, true);
        assert_eq!(
            focused_field(&app, &[a, b, c]),
            Some(expected),
            "Shift+Tab is the exact inverse"
        );
    }

    app.world_mut().despawn(a);
    settle(&mut app, 2);
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let parent = app.world().get::<ChildOf>(c).expect("parent").0;
    let a2 = {
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new().spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    settle(&mut app, 3);

    // Focus is on C; layout order is now C, B, A2.
    for expected in [b, a2, c] {
        tap_tab(&mut app, window, false);
        assert_eq!(
            focused_field(&app, &[a2, b, c]),
            Some(expected),
            "after respawn Tab follows the new layout order C, B, A2"
        );
    }
    tap_tab(&mut app, window, true);
    assert_eq!(focused_field(&app, &[a2, b, c]), Some(a2));
}

/// Review (c): button → field → button traverses in tree order in
/// both directions.
#[test]
fn tab_traverses_button_field_button_in_both_directions() {
    let mut app = full_app();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let root = app.world_mut().spawn(Node::default()).id();
    let button1 = {
        let mut commands = app.world_mut().commands();
        CupertinoButton::new("One").spawn(&mut commands, root, &theme)
    };
    let field = {
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new().spawn(&mut commands, root, &theme)
    };
    let button2 = {
        let mut commands = app.world_mut().commands();
        CupertinoButton::new("Two").spawn(&mut commands, root, &theme)
    };
    app.world_mut().flush();
    settle(&mut app, 3);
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
            "Shift+Tab inverts"
        );
    }
}

/// Review (a): a presented `CupertinoAlertDialog` (modal `TabGroup`
/// on its root) with two text fields traps Tab/Shift+Tab inside;
/// the field behind it is never reached.
#[test]
fn tab_stays_inside_presented_cupertino_alert() {
    let mut app = full_app();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let root = app.world_mut().spawn(Node::default()).id();
    let outside = {
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new().spawn(&mut commands, root, &theme)
    };
    let card = {
        let mut commands = app.world_mut().commands();
        CupertinoAlertDialog::new()
            .title("Trap")
            .spawn(&mut commands, root, &theme)
    };
    let inner1 = {
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new().spawn(&mut commands, card, &theme)
    };
    let inner2 = {
        let mut commands = app.world_mut().commands();
        CupertinoTextField::new().spawn(&mut commands, card, &theme)
    };
    app.world_mut().flush();
    settle(&mut app, 6);
    // Bevy's ModalDialog observer focuses the dialog after a 0.1 s
    // delayed command.
    advance_time(&mut app, 150);
    settle(&mut app, 3);
    let stops = [outside, inner1, inner2];
    let window = window_entity(&mut app);

    let mut visited: Vec<Entity> = Vec::new();
    for _ in 0..4 {
        tap_tab(&mut app, window, false);
        let focused = focus_within(&app, &stops).expect("some stop focused after Tab");
        assert_ne!(
            focused, outside,
            "Tab never leaves the presented alert for the field behind it"
        );
        visited.push(focused);
    }
    assert!(
        visited.contains(&inner1) && visited.contains(&inner2),
        "Tab visits both alert fields, got {visited:?}"
    );
    assert!(
        visited.windows(2).all(|pair| pair[0] != pair[1]),
        "Tab alternates between the alert fields, got {visited:?}"
    );
    for _ in 0..2 {
        tap_tab(&mut app, window, true);
        assert_ne!(
            focus_within(&app, &stops),
            Some(outside),
            "Shift+Tab never leaves the presented alert either"
        );
    }
}

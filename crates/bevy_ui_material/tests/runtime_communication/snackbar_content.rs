//! Snackbar WP-14 tests: foreground override, custom content spawn and
//! the exposed action entity. Split from `snackbars.rs` for the LOC limit.

use super::common::{spawn_widget, test_app_with_raised_clamp};
use super::{click_pointer, observe_activate, observe_dismissed, push};

use std::sync::atomic::Ordering;

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::With;
use bevy::picking::Pickable;
use bevy::prelude::{Node, Text, TextColor};

use bevy_ui_material::ThemeTextColor;
use bevy_ui_material::components::communication::{
    DismissReason, Md3Snackbar, Md3SnackbarActionButton, Md3SnackbarEntry, Md3SnackbarQueue,
};

/// Returns the single action button below `snackbar` (marker query).
fn action_button(app: &mut App, _snackbar: Entity) -> Entity {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<Md3SnackbarActionButton>>();
    query.iter(world).next().expect("snackbar action button")
}

/// WP-14/M18: an explicit foreground colour paints the message text and
/// the action label (Flutter `SnackBarAction.textColor`,
/// `material/snack_bar.dart:93,107-118`) and detaches both from their
/// theme bindings, analogously to `with_background_color`. The spawned
/// entry also exposes the action button entity so hosts can observe
/// `Activate` on it themselves.
#[test]
fn snackbar_foreground_override_paints_message_and_action_and_exposes_button() {
    let mut app = test_app_with_raised_clamp();
    let foreground = Color::srgb(0.9, 0.8, 0.2);
    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .with_action("Undo")
            .with_foreground_color(foreground)
            .spawn(commands, parent, theme)
    });

    let entry = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarEntry>()
        .expect("snackbar entry")
        .clone();
    assert_eq!(entry.foreground_color, Some(foreground));
    let button = action_button(&mut app, snackbar);
    assert_eq!(
        entry.action_entity,
        Some(button),
        "the surface entry exposes the spawned action button"
    );

    let content = app
        .world()
        .entity(snackbar)
        .get::<Children>()
        .expect("children")[0];
    let message = app
        .world()
        .entity(content)
        .get::<Children>()
        .expect("content children")
        .iter()
        .find(|child| {
            app.world()
                .get::<Text>(**child)
                .is_some_and(|text| text.0 == "Saved")
        })
        .copied()
        .expect("message text");
    assert_eq!(
        app.world()
            .entity(message)
            .get::<TextColor>()
            .map(|color| color.0),
        Some(foreground),
        "the message paints the foreground override"
    );
    assert!(
        app.world()
            .entity(message)
            .get::<ThemeTextColor>()
            .is_none(),
        "the override detaches the message from its theme binding"
    );

    // The label sits under the painted surface inside the footprint root.
    let action_painted = app
        .world()
        .entity(button)
        .get::<Children>()
        .expect("action children")[0];
    let action_label = app
        .world()
        .entity(action_painted)
        .get::<Children>()
        .expect("painted surface children")[0];
    assert_eq!(
        app.world()
            .entity(action_label)
            .get::<TextColor>()
            .map(|color| color.0),
        Some(foreground),
        "the action label paints the foreground override"
    );
    assert!(
        app.world()
            .entity(action_label)
            .get::<ThemeTextColor>()
            .is_none(),
        "the override detaches the action label from its theme binding"
    );
}

/// WP-14/M18 + FE-SnackbarContent: `spawn_with_content` runs the caller's
/// closure inside the content row instead of the default message node
/// (Flutter's `content` widget, `material/snack_bar.dart:306-310`), while
/// the entry keeps the message string and the action keeps its stock
/// `Activate` -> queue dismissal semantics.
#[test]
fn snackbar_spawn_with_content_replaces_message_and_keeps_action_semantics() {
    let mut app = test_app_with_raised_clamp();
    let listener = app.world_mut().spawn(Node::default()).id();
    let dismissed = observe_dismissed(&mut app, listener);

    let snackbar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3Snackbar::new("Saved")
            .with_action("Undo")
            .for_entity(listener)
            .spawn_with_content(commands, parent, theme, |row| {
                row.spawn((
                    Text::new("Rich content"),
                    TextColor(Color::WHITE),
                    Node {
                        flex_grow: 1.0,
                        ..Node::default()
                    },
                    Pickable::IGNORE,
                ));
            })
    });

    let entry = app
        .world()
        .entity(snackbar)
        .get::<Md3SnackbarEntry>()
        .expect("snackbar entry")
        .clone();
    assert_eq!(
        entry.message, "Saved",
        "the message string stays on the entry for label/queue matching"
    );
    let button = entry.action_entity.expect("action entity exposed");
    assert_eq!(button, action_button(&mut app, snackbar));

    // The closure's child sits directly in the content row; the default
    // message text is not spawned.
    let content = app
        .world()
        .entity(snackbar)
        .get::<Children>()
        .expect("children")[0];
    let row_texts: Vec<String> = app
        .world()
        .entity(content)
        .get::<Children>()
        .expect("content children")
        .iter()
        .filter_map(|child| app.world().get::<Text>(*child).map(|text| text.0.clone()))
        .collect();
    assert_eq!(row_texts, vec![String::from("Rich content")]);

    // Hosts observe `Activate` on the exposed action entity themselves;
    // the internal observer still dismisses the queued entry.
    let activations = observe_activate(&mut app, button);
    let id = push(
        &mut app,
        Md3Snackbar::new("Saved")
            .with_action("Undo")
            .for_entity(listener),
    );
    click_pointer(&mut app, button);
    assert_eq!(activations.load(Ordering::SeqCst), 1, "host sees Activate");
    assert!(
        !app.world().resource::<Md3SnackbarQueue>().contains(id),
        "the queued entry left the queue"
    );
    assert_eq!(
        *dismissed.lock().expect("dismiss log"),
        vec![DismissReason::Action],
        "dismiss semantics are unchanged"
    );
}

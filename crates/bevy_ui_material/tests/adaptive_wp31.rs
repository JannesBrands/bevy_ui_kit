//! ADAPT-01 integration tests: adaptive dialog dispatch, the
//! Material about dialog / about list tile family, and the
//! host-supplied license page.
//!
//! Everything runs headless on the shared `common` harness
//! (`MinimalPlugins` + `Md3Plugin`, frozen clock): builders spawn
//! real `Md3Dialog` surfaces, activation is driven through the
//! stock `Activate` event, and assertions read ECS state.

#![allow(
    clippy::expect_used,
    clippy::float_cmp_const,
    clippy::items_after_statements,
    clippy::too_many_lines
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
use common::{children_of, find_text, has_text, spawn_tree, test_app};

use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::app::App;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::ui::widget::Text;
use bevy::ui_widgets::Button;

use bevy_ui_material::adaptive::{
    Md3AboutDialog, Md3AboutDialogState, Md3AboutListTile, Md3AboutListTileActivated,
    Md3AboutListTileState, Md3AdaptiveDialog, Md3AdaptiveDialogConfig, Md3AdaptiveDialogPlatform,
    Md3LicenseBackRequested, Md3LicenseEntry, Md3LicenseEntryView, Md3LicensePage,
    Md3LicensePageState, show_about_dialog, show_adaptive_about_dialog, show_adaptive_dialog,
    show_license_page,
};
use bevy_ui_material::components::containment::{
    Md3DialogAction, Md3DialogActionActivated, Md3DialogState,
};
use bevy_ui_material::core::events::{Activate, DismissReason, Md3Dismissed};
use bevy_ui_material::{Md3IconId, Md3TargetPlatform, Md3Theme};

/// Counts `Md3LicenseBackRequested` firings (static so the capture-less
/// observer shape stays identical to production wiring).
static BACK_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Finds every entity carrying `C`.
fn find_all<C: Component>(app: &mut App) -> Vec<Entity> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<C>>();
    let world = &*world;
    query.iter(world).collect()
}

/// Walks `ChildOf` ancestors of `entity` (inclusive) to the first
/// entity carrying `C`.
fn ancestor_with<C: Component>(app: &App, entity: Entity) -> Option<Entity> {
    let mut current = Some(entity);
    for _ in 0..64 {
        let entity = current?;
        if app.world().get::<C>(entity).is_some() {
            return Some(entity);
        }
        current = app.world().get::<ChildOf>(entity).map(ChildOf::parent);
    }
    None
}

/// Activates the button whose subtree contains a text leaf equal to
/// `label` (dialog actions and the license back button are common
/// buttons: a `Button` root around painted text).
fn activate_button_labelled(app: &mut App, root: Entity, label: &str) {
    let text = find_text(app, root, label).expect("labelled text should exist");
    let button = ancestor_with::<Button>(app, text).expect("button ancestor should exist");
    app.world_mut().trigger(Activate { entity: button });
    app.update();
}

#[test]
fn adaptive_platform_dispatches_ios_macos_to_cupertino_defaults() {
    use Md3AdaptiveDialogPlatform::{Cupertino, Material};
    assert_eq!(
        Md3AdaptiveDialogPlatform::from_target_platform(Md3TargetPlatform::Ios),
        Cupertino
    );
    assert_eq!(
        Md3AdaptiveDialogPlatform::from_target_platform(Md3TargetPlatform::MacOs),
        Cupertino
    );
    for platform in [
        Md3TargetPlatform::Android,
        Md3TargetPlatform::Fuchsia,
        Md3TargetPlatform::Linux,
        Md3TargetPlatform::Windows,
    ] {
        assert_eq!(
            Md3AdaptiveDialogPlatform::from_target_platform(platform),
            Material
        );
    }
    // Flutter showAdaptiveDialog barrier defaults (dialog.dart:1729,1745).
    assert!(Material.default_barrier_dismissible());
    assert!(!Cupertino.default_barrier_dismissible());
    assert!(Cupertino.is_cupertino() && !Cupertino.is_material());
    assert!(Material.is_material() && !Material.is_cupertino());

    // Theme-derived resolution follows Md3Theme.platform.
    let ios_theme = Md3Theme::default().with_platform(Md3TargetPlatform::Ios);
    let builder = Md3AdaptiveDialog::new();
    let config = builder.resolve(&ios_theme);
    assert_eq!(config.platform, Cupertino);
    assert!(!config.barrier_dismissible);
    assert!(config.host_must_spawn_cupertino);
    assert!(config.wants_cupertino());
    assert!(config.spawns_material_dialog);

    // Explicit preferences win over both theme and defaults.
    let pinned = Md3AdaptiveDialog::new()
        .platform(Material)
        .barrier_dismissible(false);
    let pinned_config = pinned.resolve(&ios_theme);
    assert_eq!(pinned_config.platform, Material);
    assert!(!pinned_config.barrier_dismissible);
    assert!(!pinned_config.host_must_spawn_cupertino);
    assert_eq!(pinned.platform_preference(), Some(Material));
}

#[test]
fn adaptive_dialog_spawns_material_fallback_and_stamps_config() {
    let mut app = test_app();
    let theme = Md3Theme::default().with_platform(Md3TargetPlatform::Ios);
    let mut surface = Entity::PLACEHOLDER;
    let mut resolved = Md3AdaptiveDialogConfig::default();
    let root = {
        let mut commands = app.world_mut().commands();
        let root = commands.spawn(bevy::ui::Node::default()).id();
        commands.entity(root).with_children(|child| {
            let (entity, config) = {
                // `show_adaptive_dialog` needs Commands; drive it
                // through a scoped child spawn instead by using the
                // builder spawn path here and the free function below.
                let builder = Md3AdaptiveDialog::new()
                    .title("Adaptive")
                    .actions([Md3DialogAction::new("OK").id("ok")]);
                let config = builder.resolve(&theme);
                (builder.spawn(child, &theme), config)
            };
            surface = entity;
            resolved = config;
        });
        root
    };
    app.update();
    let _ = root;

    assert!(resolved.host_must_spawn_cupertino);
    let stamped = app
        .world()
        .get::<Md3AdaptiveDialogConfig>(surface)
        .expect("config stamped on surface");
    assert_eq!(*stamped, resolved);
    assert_eq!(stamped.platform, Md3AdaptiveDialogPlatform::Cupertino);
    // Cupertino default barrier gate landed on the dialog state.
    let state = app
        .world()
        .get::<Md3DialogState>(surface)
        .expect("dialog state");
    assert!(state.open);
    assert!(
        !state.barrier_dismissible,
        "Cupertino default is not dismissible"
    );
    assert!(state.escape_dismissible);
    assert!(has_text(&app, surface, "Adaptive"));
    assert!(has_text(&app, surface, "OK"));
}

#[test]
fn show_adaptive_dialog_free_function_returns_surface_and_config() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let (root, surface, config) = {
        let mut commands = app.world_mut().commands();
        let root = commands.spawn(bevy::ui::Node::default()).id();
        let (surface, config) = show_adaptive_dialog(
            &mut commands,
            root,
            &theme,
            Md3AdaptiveDialog::new()
                .title("Route")
                .actions([Md3DialogAction::new("Done")]),
        );
        (root, surface, config)
    };
    app.world_mut().flush();
    app.update();

    assert_eq!(config.platform, Md3AdaptiveDialogPlatform::Material);
    assert!(config.barrier_dismissible);
    assert!(!config.host_must_spawn_cupertino);
    assert!(app.world().get::<Md3DialogState>(surface).is_some());
    assert!(
        find_text(&app, root, "Route").is_some(),
        "dialog surface content is reachable from the host root"
    );
    assert_eq!(
        ancestor_with::<Md3DialogState>(
            &app,
            find_text(&app, root, "Route").expect("route title text")
        ),
        Some(surface)
    );
}

#[test]
fn about_dialog_renders_metadata_and_close_action_dismisses() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dialog = Entity::PLACEHOLDER;
    spawn_tree(&mut app, |parent| {
        dialog = Md3AboutDialog::new()
            .application_name("Widget App")
            .application_version("1.2.3")
            .application_icon(Md3IconId::Info)
            .application_legalese("Copyright (c) 2026 Example")
            .child("Made with Bevy")
            .spawn(parent, &theme);
    });

    let state = app
        .world()
        .get::<Md3AboutDialogState>(dialog)
        .expect("about state stamped");
    assert_eq!(state.application_name.as_deref(), Some("Widget App"));
    assert_eq!(state.application_version.as_deref(), Some("1.2.3"));
    assert_eq!(
        state.application_legalese.as_deref(),
        Some("Copyright (c) 2026 Example")
    );
    assert_eq!(state.adaptive.platform, Md3AdaptiveDialogPlatform::Material);
    assert!(state.adaptive.barrier_dismissible);
    assert!(app.world().get::<Md3DialogState>(dialog).is_some());

    assert!(has_text(&app, dialog, "Widget App"));
    assert!(has_text(&app, dialog, "1.2.3"));
    assert!(has_text(&app, dialog, "Copyright (c) 2026 Example"));
    assert!(has_text(&app, dialog, "Made with Bevy"));
    assert!(has_text(&app, dialog, "Close"));

    #[derive(Resource, Default)]
    struct Seen {
        actions: Vec<Option<String>>,
        dismissed: usize,
    }
    app.init_resource::<Seen>();
    app.world_mut().entity_mut(dialog).observe(
        |event: On<Md3DialogActionActivated>, mut seen: ResMut<Seen>| {
            seen.actions.push(event.action_id.clone());
            assert_eq!(event.label, "Close");
        },
    );
    app.world_mut()
        .entity_mut(dialog)
        .observe(|_: On<Md3Dismissed>, mut seen: ResMut<Seen>| {
            seen.dismissed += 1;
        });

    activate_button_labelled(&mut app, dialog, "Close");

    let seen = app.world().resource::<Seen>();
    assert_eq!(seen.actions, vec![Some("close".to_owned())]);
    assert_eq!(seen.dismissed, 1);
    let state = app
        .world()
        .get::<Md3DialogState>(dialog)
        .expect("dialog state");
    assert!(!state.open, "Close action dismisses the about dialog");
}

#[test]
fn about_dialog_custom_actions_precede_close_and_duplicate_close_suppressed() {
    let mut app = test_app();
    let theme = Md3Theme::default();

    // Custom action + default Close appended after it.
    let builder = Md3AboutDialog::new().application_name("App").action(
        Md3DialogAction::new("Website")
            .id("website")
            .closes_dialog(false),
    );
    assert_eq!(builder.application_name_value(), Some("App"));
    assert_eq!(builder.children_len(), 0);
    let mut first = Entity::PLACEHOLDER;
    spawn_tree(&mut app, |parent| {
        first = builder.spawn(parent, &theme);
    });
    assert!(has_text(&app, first, "Website"));
    assert!(has_text(&app, first, "Close"));

    #[derive(Resource, Default)]
    struct Fired(Vec<String>);
    app.init_resource::<Fired>();
    app.world_mut().entity_mut(first).observe(
        |event: On<Md3DialogActionActivated>, mut fired: ResMut<Fired>| {
            fired.0.push(format!(
                "{}:{}",
                event.action_id.as_deref().unwrap_or("-"),
                event.label
            ));
        },
    );
    activate_button_labelled(&mut app, first, "Website");
    // closes_dialog(false): the dialog stays open for the host.
    assert!(
        app.world()
            .get::<Md3DialogState>(first)
            .expect("dialog state")
            .open
    );
    activate_button_labelled(&mut app, first, "Close");
    assert_eq!(
        app.world().resource::<Fired>().0,
        vec!["website:Website".to_owned(), "close:Close".to_owned()]
    );
    assert!(
        !app.world()
            .get::<Md3DialogState>(first)
            .expect("dialog state")
            .open
    );

    // A host Close action suppresses the duplicated default.
    let mut second = Entity::PLACEHOLDER;
    spawn_tree(&mut app, |parent| {
        second = Md3AboutDialog::new()
            .application_name("App2")
            .actions([Md3DialogAction::new("Close").id("close")])
            .spawn(parent, &theme);
    });
    let close_texts = {
        let mut found = 0_usize;
        let mut stack = vec![second];
        while let Some(entity) = stack.pop() {
            if app
                .world()
                .get::<Text>(entity)
                .is_some_and(|text| text.0 == "Close")
            {
                found += 1;
            }
            stack.extend(children_of(&app, entity));
        }
        found
    };
    assert_eq!(close_texts, 1, "exactly one Close action is rendered");
}

#[test]
fn about_dialog_without_name_falls_back_and_close_can_be_omitted() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dialog = Entity::PLACEHOLDER;
    spawn_tree(&mut app, |parent| {
        dialog = Md3AboutDialog::new()
            .include_close_action(false)
            .spawn(parent, &theme);
    });
    assert!(has_text(&app, dialog, "About"));
    assert!(!has_text(&app, dialog, "Close"));
    assert_eq!(
        app.world()
            .get::<Md3AboutDialogState>(dialog)
            .expect("about state")
            .application_name,
        None
    );
    assert_eq!(Md3AboutDialog::new().display_name(), "About");
    assert_eq!(
        Md3AboutDialog::new().application_name("   ").display_name(),
        "About"
    );
}

#[test]
fn about_dialog_spawn_with_content_and_show_adaptive_variant() {
    let mut app = test_app();
    let theme = Md3Theme::default().with_platform(Md3TargetPlatform::MacOs);
    let mut dialog = Entity::PLACEHOLDER;
    spawn_tree(&mut app, |parent| {
        dialog = Md3AboutDialog::new()
            .application_name("Content App")
            .target_platform(Md3TargetPlatform::MacOs)
            .spawn_with_content(parent, &theme, |content, _dialog| {
                let _ = content.spawn(Text::new("Extra widget"));
            });
    });
    assert!(has_text(&app, dialog, "Content App"));
    assert!(has_text(&app, dialog, "Extra widget"));
    let state = app
        .world()
        .get::<Md3AboutDialogState>(dialog)
        .expect("about state");
    assert_eq!(
        state.adaptive.platform,
        Md3AdaptiveDialogPlatform::Cupertino
    );
    assert!(state.adaptive.host_must_spawn_cupertino);
    assert!(!state.adaptive.barrier_dismissible);

    // Free-function route: show_adaptive_about_dialog resolves the
    // same config and spawns the Material fallback surface.
    let (root, surface, config) = {
        let mut commands = app.world_mut().commands();
        let root = commands.spawn(bevy::ui::Node::default()).id();
        let (surface, config) = show_adaptive_about_dialog(
            &mut commands,
            root,
            &theme,
            Md3AboutDialog::new().application_name("Routed"),
        );
        (root, surface, config)
    };
    app.world_mut().flush();
    app.update();
    assert_eq!(config.platform, Md3AdaptiveDialogPlatform::Cupertino);
    assert!(has_text(&app, surface, "Routed"));

    // show_about_dialog (non-adaptive) spawns under the parent too.
    let plain = {
        let mut commands = app.world_mut().commands();
        show_about_dialog(
            &mut commands,
            root,
            &Md3Theme::default(),
            Md3AboutDialog::new().application_name("Plain"),
        )
    };
    app.world_mut().flush();
    app.update();
    assert!(has_text(&app, plain, "Plain"));
    assert_eq!(
        app.world()
            .get::<Md3AboutDialogState>(plain)
            .expect("about state")
            .application_name
            .as_deref(),
        Some("Plain")
    );
}

#[test]
fn about_list_tile_defaults_opens_dialog_on_activation() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut tile = Entity::PLACEHOLDER;
    spawn_tree(&mut app, |parent| {
        tile = Md3AboutListTile::new()
            .application_name("Widget App")
            .application_version("2.0")
            .application_legalese("Copyright Example")
            .icon(Md3IconId::Info)
            .spawn(parent, &theme);
    });

    let state = app
        .world()
        .get::<Md3AboutListTileState>(tile)
        .expect("tile state");
    assert_eq!(state.application_name.as_deref(), Some("Widget App"));
    assert_eq!(state.application_version.as_deref(), Some("2.0"));
    assert!(!state.dense);
    assert!(state.enabled);
    assert!(has_text(&app, tile, "About Widget App"));
    assert!(has_text(&app, tile, "2.0"));
    assert_eq!(find_all::<Md3AboutDialogState>(&mut app).len(), 0);

    #[derive(Resource, Default)]
    struct TileEvents(Vec<Option<String>>);
    app.init_resource::<TileEvents>();
    let tile_for_observer = tile;
    app.world_mut().entity_mut(tile_for_observer).observe(
        move |event: On<Md3AboutListTileActivated>, mut seen: ResMut<TileEvents>| {
            assert_eq!(event.entity, tile_for_observer);
            seen.0.push(event.application_name.clone());
        },
    );

    app.world_mut().trigger(Activate { entity: tile });
    app.update();

    assert_eq!(
        app.world().resource::<TileEvents>().0,
        vec![Some("Widget App".to_owned())]
    );
    let dialogs = find_all::<Md3AboutDialogState>(&mut app);
    assert_eq!(
        dialogs.len(),
        1,
        "activation spawns exactly one about dialog"
    );
    let dialog = dialogs[0];
    assert!(has_text(&app, dialog, "Widget App"));
    assert!(has_text(&app, dialog, "2.0"));
    assert!(has_text(&app, dialog, "Copyright Example"));
    assert!(app.world().get::<Md3DialogState>(dialog).is_some());
}

#[test]
fn about_list_tile_explicit_title_dense_and_open_on_tap_false() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let builder = Md3AboutListTile::new()
        .title("About this app")
        .application_name("Ignored For Title")
        .dense(true)
        .open_on_tap(false);
    assert_eq!(builder.display_title(), "About this app");
    assert_eq!(
        Md3AboutListTile::new()
            .application_name("Foo")
            .display_title(),
        "About Foo"
    );
    assert_eq!(Md3AboutListTile::new().display_title(), "About");

    let mut tile = Entity::PLACEHOLDER;
    spawn_tree(&mut app, |parent| {
        tile = builder.spawn(parent, &theme);
    });
    let state = app
        .world()
        .get::<Md3AboutListTileState>(tile)
        .expect("tile state");
    assert!(state.dense);
    assert!(has_text(&app, tile, "About this app"));

    #[derive(Resource, Default)]
    struct Count(usize);
    app.init_resource::<Count>();
    app.world_mut().entity_mut(tile).observe(
        |_: On<Md3AboutListTileActivated>, mut count: ResMut<Count>| {
            count.0 += 1;
        },
    );
    app.world_mut().trigger(Activate { entity: tile });
    app.update();

    assert_eq!(app.world().resource::<Count>().0, 1);
    assert_eq!(
        find_all::<Md3AboutDialogState>(&mut app).len(),
        0,
        "open_on_tap(false) leaves routing to the host"
    );
}

#[test]
fn about_list_tile_disabled_never_opens_dialog() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut tile = Entity::PLACEHOLDER;
    spawn_tree(&mut app, |parent| {
        tile = Md3AboutListTile::new()
            .application_name("Disabled App")
            .enabled(false)
            .spawn(parent, &theme);
    });
    assert!(
        !app.world()
            .get::<Md3AboutListTileState>(tile)
            .expect("tile state")
            .enabled
    );

    #[derive(Resource, Default)]
    struct Count(usize);
    app.init_resource::<Count>();
    app.world_mut().entity_mut(tile).observe(
        |_: On<Md3AboutListTileActivated>, mut count: ResMut<Count>| {
            count.0 += 1;
        },
    );
    app.world_mut().trigger(Activate { entity: tile });
    app.update();

    assert_eq!(app.world().resource::<Count>().0, 0);
    assert_eq!(find_all::<Md3AboutDialogState>(&mut app).len(), 0);
}

#[test]
fn about_list_tile_dialog_parent_pins_spawn_root() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let (host_root, tile) = {
        let mut commands = app.world_mut().commands();
        let host_root = commands.spawn(bevy::ui::Node::default()).id();
        let mut tile = Entity::PLACEHOLDER;
        commands.entity(host_root).with_children(|parent| {
            tile = Md3AboutListTile::new()
                .application_name("Pinned")
                .dialog_parent(host_root)
                .spawn(parent, &theme);
        });
        (host_root, tile)
    };
    app.world_mut().flush();
    app.update();
    // Park a different root in the tree: dialog_parent must win.
    app.world_mut().trigger(Activate { entity: tile });
    app.update();

    let dialogs = find_all::<Md3AboutDialogState>(&mut app);
    assert_eq!(dialogs.len(), 1);
    assert_eq!(
        ancestor_with::<Md3DialogState>(&app, dialogs[0]),
        Some(dialogs[0])
    );
    // The dialog surface sits under the pinned host root (via its scrim).
    let mut ancestry = Vec::new();
    let mut current = Some(dialogs[0]);
    while let Some(entity) = current {
        ancestry.push(entity);
        current = app.world().get::<ChildOf>(entity).map(ChildOf::parent);
    }
    assert!(
        ancestry.contains(&host_root),
        "pinned dialog_parent hosts the scrim"
    );
}

#[test]
fn license_page_renders_entries_and_back_action_emits_event() {
    BACK_COUNT.store(0, Ordering::SeqCst);
    let mut app = test_app();
    let theme = Md3Theme::default();
    let page = Md3LicensePage::new()
        .application_name("Widget App")
        .application_version("3.1")
        .application_legalese("Copyright Example")
        .application_icon(Md3IconId::Info)
        .entries([
            Md3LicenseEntry::new("bevy", "MIT License\n\nPermission is hereby granted"),
            Md3LicenseEntry::new("bevy_ui_material", "BSD-style terms"),
        ]);
    assert_eq!(page.entries_len(), 2);
    assert_eq!(page.title_value(), "Licenses");
    assert_eq!(page.resolved_viewport_height_dp(), 360.0);
    assert_eq!(
        Md3LicensePage::new()
            .viewport_height_dp(f32::NAN)
            .resolved_viewport_height_dp(),
        360.0
    );

    let mut root = Entity::PLACEHOLDER;
    spawn_tree(&mut app, |parent| {
        root = page.spawn(parent, &theme);
    });

    let state = app
        .world()
        .get::<Md3LicensePageState>(root)
        .expect("license page state");
    assert_eq!(state.application_name.as_deref(), Some("Widget App"));
    assert_eq!(state.entry_count, 2);
    assert!(!state.back_requested);

    assert!(has_text(&app, root, "Licenses"));
    assert!(has_text(&app, root, "Widget App"));
    assert!(has_text(&app, root, "3.1"));
    assert!(has_text(&app, root, "Copyright Example"));
    assert!(has_text(&app, root, "bevy"));
    assert!(has_text(
        &app,
        root,
        "MIT License\n\nPermission is hereby granted"
    ));
    assert!(has_text(&app, root, "bevy_ui_material"));
    assert!(has_text(&app, root, "BSD-style terms"));

    let views = find_all::<Md3LicenseEntryView>(&mut app);
    assert_eq!(views.len(), 2);
    let names: Vec<String> = {
        let world = app.world();
        views
            .iter()
            .map(|entity| {
                world
                    .get::<Md3LicenseEntryView>(*entity)
                    .expect("entry view")
                    .name
                    .clone()
            })
            .collect()
    };
    assert_eq!(
        names,
        vec!["bevy".to_owned(), "bevy_ui_material".to_owned()]
    );

    app.world_mut()
        .entity_mut(root)
        .observe(|_: On<Md3LicenseBackRequested>| {
            BACK_COUNT.fetch_add(1, Ordering::SeqCst);
        });
    activate_button_labelled(&mut app, root, "Back");

    assert_eq!(BACK_COUNT.load(Ordering::SeqCst), 1);
    assert!(
        app.world()
            .get::<Md3LicensePageState>(root)
            .expect("license page state")
            .back_requested
    );
}

#[test]
fn license_page_empty_entries_and_hidden_back_action() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut root = Entity::PLACEHOLDER;
    spawn_tree(&mut app, |parent| {
        root = Md3LicensePage::new()
            .empty_text("Nothing to show")
            .show_back_action(false)
            .spawn(parent, &theme);
    });
    assert!(has_text(&app, root, "Nothing to show"));
    assert!(!has_text(&app, root, "Back"));
    assert_eq!(find_all::<Md3LicenseEntryView>(&mut app).len(), 0);
    assert_eq!(
        app.world()
            .get::<Md3LicensePageState>(root)
            .expect("license page state")
            .entry_count,
        0
    );
}

#[test]
fn license_page_in_dialog_back_dismisses_dialog() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let mut dialog = Entity::PLACEHOLDER;
    let mut page_root = Entity::PLACEHOLDER;
    spawn_tree(&mut app, |parent| {
        let (surface, root) = Md3LicensePage::new()
            .application_name("Dialog App")
            .entries([Md3LicenseEntry::new("pkg", "License body")])
            .spawn_dialog(parent, &theme);
        dialog = surface;
        page_root = root;
    });

    assert!(app.world().get::<Md3DialogState>(dialog).is_some());
    assert!(
        app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open
    );
    assert!(has_text(&app, dialog, "Dialog App"));
    assert!(has_text(&app, dialog, "pkg"));
    assert!(has_text(&app, dialog, "License body"));
    assert_eq!(
        app.world()
            .get::<Md3LicensePageState>(page_root)
            .expect("page state")
            .entry_count,
        1
    );

    #[derive(Resource, Default)]
    struct Dismissed(usize, Option<DismissReason>);
    app.init_resource::<Dismissed>();
    app.world_mut().entity_mut(dialog).observe(
        |event: On<Md3Dismissed>, mut seen: ResMut<Dismissed>| {
            seen.0 += 1;
            seen.1 = Some(event.reason);
        },
    );

    activate_button_labelled(&mut app, page_root, "Back");

    let seen = app.world().resource::<Dismissed>();
    assert_eq!(seen.0, 1);
    assert_eq!(seen.1, Some(DismissReason::Programmatic));
    assert!(
        !app.world()
            .get::<Md3DialogState>(dialog)
            .expect("dialog state")
            .open
    );
    assert!(
        app.world()
            .get::<Md3LicensePageState>(page_root)
            .expect("page state")
            .back_requested
    );
}

#[test]
fn show_license_page_free_function_spawns_dialog_page() {
    let mut app = test_app();
    let theme = Md3Theme::default();
    let (_root, dialog, page_root) = {
        let mut commands = app.world_mut().commands();
        let root = commands.spawn(bevy::ui::Node::default()).id();
        let (dialog, page_root) = show_license_page(
            &mut commands,
            root,
            &theme,
            Md3LicensePage::new()
                .application_name("Routed App")
                .entry(Md3LicenseEntry::new("only", "Only license")),
        );
        (root, dialog, page_root)
    };
    app.world_mut().flush();
    app.update();

    assert!(app.world().get::<Md3DialogState>(dialog).is_some());
    assert!(has_text(&app, dialog, "Routed App"));
    assert!(has_text(&app, page_root, "Only license"));
    assert_eq!(find_all::<Md3LicenseEntryView>(&mut app).len(), 1);
}

/// Guards the documented builder-state surface used by hosts that
/// read configuration back without spawning.
#[test]
fn builder_state_accessors_report_configuration() {
    let about = Md3AboutDialog::new().child("one").child("two");
    assert_eq!(about.children_len(), 2);
    assert_eq!(about.application_version_value(), None);
    assert_eq!(about.application_legalese_value(), None);

    let tile = Md3AboutListTile::new()
        .application_name("App")
        .application_version("9.9")
        .child("detail");
    let dialog = tile.about_dialog();
    assert_eq!(dialog.application_name_value(), Some("App"));
    assert_eq!(dialog.application_version_value(), Some("9.9"));
    assert_eq!(dialog.children_len(), 1);

    let entry = Md3LicenseEntry::new("name", "text");
    assert_eq!(entry.name, "name");
    assert_eq!(entry.text, "text");

    let page = Md3LicensePage::new().entry(entry);
    assert_eq!(page.entries_len(), 1);

    let config = Md3AdaptiveDialogConfig::for_platform(Md3AdaptiveDialogPlatform::Material);
    assert!(config.barrier_dismissible);
    assert!(!config.wants_cupertino());
}

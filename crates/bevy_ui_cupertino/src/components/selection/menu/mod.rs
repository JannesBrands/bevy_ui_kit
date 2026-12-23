//! Cupertino menu anchor widget: builder, state and layout constants.
//!
//! The `spawn`, `sync`, `observers` and `type_ahead` submodules implement the
//! anchor; this module re-exports their public API.

mod observers;
mod spawn;
mod state;
mod sync;
mod type_ahead;

pub use spawn::CupertinoMenuAnchor;
pub use state::{
    CupertinoMenuAnchorState, CupertinoMenuCheckGlyph, CupertinoMenuOwner, CupertinoMenuSelected,
    MENU_ANCHOR_FORWARD_DAMPING, MENU_ANCHOR_FORWARD_DURATION_SECS, MENU_ANCHOR_FORWARD_STIFFNESS,
    MENU_ANCHOR_REVERSE_DAMPING, MENU_ANCHOR_REVERSE_DURATION_SECS, MENU_ANCHOR_REVERSE_STIFFNESS,
    MENU_ATTACHMENT_OFFSET_DP, MENU_DEFAULT_WIDTH_DP, MENU_FONT_DP, MENU_ITEM_HEIGHT_DP,
    MENU_ITEM_LETTER_SPACING_DP, MENU_ITEM_TEXT_COLOR, MENU_LARGE_TEXT_MIN_NORMALIZED,
    MENU_OVERLAY_PADDING_DP, MENU_PANEL_PADDING_DP, MENU_PANEL_RADIUS_DP,
    MENU_TABLET_WIDTH_THRESHOLD_DP, MENU_TRIGGER_HEIGHT_DP, MENU_TYPE_AHEAD_TIMEOUT_SECS,
    MENU_WIDTH_IOS_ACCESSIBLE_DP, MENU_WIDTH_IPAD_ACCESSIBLE_DP, MENU_WIDTH_IPAD_DP,
    cupertino_menu_large_text_enabled, cupertino_menu_width_dp,
};
pub(super) use sync::{
    step_cupertino_menu_anchor_system, sync_cupertino_menu_anchor_system,
    sync_cupertino_menu_size_system,
};

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "inline tests assert on entities/components that must exist after spawn"
    )]
    use super::super::shared::CupertinoControlPart;
    use super::*;
    use crate::foundation::OverlayPortal;
    use crate::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
    use crate::foundations::theme::CupertinoThemeData;
    use crate::{CupertinoSelectionPlugin, foundations::CupertinoFoundationsPlugin};
    use accesskit::Role;
    use bevy::app::App;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::observer::On;
    use bevy::input::ButtonInput;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use bevy::input_focus::tab_navigation::TabIndex;
    use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
    use bevy::math::Vec2;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerClick, PointerMove, PointerPress};
    use bevy::picking::pointer::{
        Location, PointerAction, PointerButton, PointerId, PointerInput, PointerMap,
    };
    use bevy::prelude::MinimalPlugins;
    use bevy::ui::Node;
    use bevy::ui_widgets::{Activate, MenuAction, MenuEvent};
    use bevy_a11y::AccessibilityNode;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// Headless app with the selection plugin.
    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        // `MinimalPlugins` lacks visibility propagation; without it every
        // row's `InheritedVisibility` stays at its `false` default and
        // native menu focus acquisition can never gather the rows
        // (WP-25-7/F-11; the Md3 harness documents the same requirement).
        // The plugin is pure ECS and headless-safe; its bounds systems
        // only need the two (empty, mesh-free) asset stores a render app
        // registers, inserted directly to keep this harness asset-free.
        app.add_plugins(bevy::camera::visibility::VisibilityPlugin);
        app.insert_resource(bevy::asset::Assets::<bevy::mesh::Mesh>::default());
        app.insert_resource(bevy::asset::Assets::<
            bevy::mesh::skinning::SkinnedMeshInverseBindposes,
        >::default());
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
        app
    }

    /// Spawns a three-item menu and returns (root, trigger, portal, panel, items).
    fn spawn_menu(app: &mut App) -> (Entity, Entity, Entity, Entity, Vec<Entity>) {
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let root = CupertinoMenuAnchor::new("Actions")
            .item("Copy")
            .item("Paste")
            .item("Delete")
            .spawn(&mut commands, parent, &theme);
        app.world_mut().flush();
        // Parts live at different depths now (trigger under the root,
        // scrim/panel/items under the overlay host sibling): collect
        // every part owned by this menu root in one query instead of
        // walking a fixed hierarchy.
        let world = app.world_mut();
        let mut parts_query = world.query::<(Entity, &CupertinoControlPart, &CupertinoMenuOwner)>();
        let world = &*world;
        let owned: Vec<(Entity, CupertinoControlPart)> = parts_query
            .iter(world)
            .filter_map(|(entity, part, owner)| (owner.0 == root).then_some((entity, *part)))
            .collect();
        let find_part = |part: CupertinoControlPart| {
            owned
                .iter()
                .copied()
                .find_map(|(entity, candidate)| (candidate == part).then_some(entity))
                .expect("menu part")
        };
        let trigger = find_part(CupertinoControlPart::MenuTrigger);
        let portal = find_part(CupertinoControlPart::MenuPortal);
        let panel = find_part(CupertinoControlPart::MenuPanel);
        let items = (0..3)
            .map(|index| find_part(CupertinoControlPart::MenuItem(index)))
            .collect();
        (root, trigger, portal, panel, items)
    }

    #[test]
    fn menu_native_composition_semantics_focus_and_arrows() {
        let mut app = test_app();
        let (root, trigger, portal, panel, items) = spawn_menu(&mut app);
        // WP-5/A-07: nodes publish via the foundation sync (a frame).
        app.update();

        // A6 contract (context-menu pattern): the portal DOES dismiss
        // on Escape itself — `dismiss_on_escape: true` lets the
        // foundation portal handler hide it, and the menu step/sync
        // translate that hide into the animated reverse close. There
        // is no Cupertino-owned escape system anymore. The panel
        // carries the menu role.
        assert!(
            app.world()
                .entity(portal)
                .get::<OverlayPortal>()
                .expect("portal")
                .dismiss_on_escape
        );
        assert_eq!(
            app.world()
                .entity(panel)
                .get::<AccessibilityNode>()
                .expect("panel a11y")
                .role(),
            Role::Menu
        );

        app.world_mut().trigger(Activate { entity: trigger });
        // Frames for the sync (tab stops + `Opening` mirror), visibility
        // propagation, and native focus acquisition.
        app.update();
        app.update();
        app.update();
        // WP-25-7/F-11 native composition: the panel is a `MenuPopup`
        // whose focus lifecycle settled on `Open` after acquiring the
        // first row (Flutter `setFirstFocus`, `menu_anchor.dart:668`);
        // every row is a native `UiMenuItem` tab stop the modal group
        // gathers, and the trigger reports expanded.
        assert!(
            app.world()
                .entity(panel)
                .get::<bevy::ui_widgets::MenuPopup>()
                .is_some(),
            "panel carries native MenuPopup"
        );
        assert_eq!(
            app.world()
                .entity(panel)
                .get::<bevy::ui_widgets::MenuFocusState>(),
            Some(&bevy::ui_widgets::MenuFocusState::Open)
        );
        assert_eq!(
            app.world()
                .entity(trigger)
                .get::<AccessibilityNode>()
                .expect("trigger a11y")
                .is_expanded(),
            Some(true)
        );
        for item in &items {
            assert!(
                app.world()
                    .entity(*item)
                    .get::<bevy::ui_widgets::MenuItem>()
                    .is_some(),
                "row carries native UiMenuItem"
            );
            assert_eq!(
                app.world().entity(*item).get::<TabIndex>(),
                Some(&TabIndex(0)),
                "every mounted row is a TabIndex(0) stop for the native gather"
            );
        }
        assert_eq!(focused_entity(&app), Some(items[0]));
        assert_eq!(
            app.world()
                .entity(root)
                .get::<CupertinoMenuAnchorState>()
                .expect("menu state")
                .active_index,
            Some(0)
        );
        assert_eq!(
            app.world()
                .entity(items[0])
                .get::<AccessibilityNode>()
                .expect("item a11y")
                .role(),
            Role::MenuItem
        );
    }

    #[test]
    fn menu_native_arrow_down_moves_focus_and_active_row() {
        // ArrowDown/ArrowUp/Home/End on a focused row: the native
        // popup-hop handler navigates the panel's modal group (the
        // event bubbles row -> panel), and the sync's focus-change
        // mirror repoints `active_index`. No Cupertino arrow path.
        let mut app = test_app();
        let (root, trigger, _portal, _panel, items) = spawn_menu(&mut app);
        open_menu(&mut app, trigger);
        assert_eq!(focused_entity(&app), Some(items[0]));

        send_menu_key(&mut app, items[0], KeyCode::ArrowDown);
        app.update();
        assert_eq!(focused_entity(&app), Some(items[1]));
        assert_eq!(
            app.world()
                .entity(root)
                .get::<CupertinoMenuAnchorState>()
                .expect("menu state")
                .active_index,
            Some(1),
            "the focus-change mirror repoints the active row"
        );

        // Wrapping at both ends and Home/End ride the same native path
        // (Flutter `_kMenuTraversalShortcuts`, `menu_anchor.dart:26-29`).
        send_menu_key(&mut app, items[1], KeyCode::ArrowDown);
        app.update();
        assert_eq!(focused_entity(&app), Some(items[2]));
        send_menu_key(&mut app, items[2], KeyCode::ArrowDown);
        app.update();
        assert_eq!(focused_entity(&app), Some(items[0]), "ArrowDown wraps");
        send_menu_key(&mut app, items[0], KeyCode::ArrowUp);
        app.update();
        assert_eq!(focused_entity(&app), Some(items[2]), "ArrowUp wraps");
        send_menu_key(&mut app, items[2], KeyCode::Home);
        app.update();
        assert_eq!(focused_entity(&app), Some(items[0]));
        send_menu_key(&mut app, items[0], KeyCode::End);
        app.update();
        assert_eq!(focused_entity(&app), Some(items[2]));

        for item in &items {
            assert_eq!(
                app.world().entity(*item).get::<TabIndex>(),
                Some(&TabIndex(0)),
                "tab stops stay all-zero under native navigation"
            );
        }
    }

    /// Sends one pressed character key to a focused menu item the way the
    /// winit layer does: physical code plus logical `Character` text.
    fn send_menu_char(app: &mut App, entity: Entity, ch: &str, key_code: KeyCode) {
        let key = KeyboardInput {
            key_code,
            logical_key: Key::Character(ch.into()),
            state: ButtonState::Pressed,
            text: Some(ch.into()),
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        app.world_mut()
            .trigger(FocusedInput::new(entity, key, Entity::PLACEHOLDER));
    }

    /// Currently focused entity, if the focus resource exists.
    fn focused_entity(app: &App) -> Option<Entity> {
        app.world()
            .get_resource::<InputFocus>()
            .and_then(InputFocus::get)
    }

    #[test]
    fn menu_type_ahead_jumps_by_prefix_and_expires() {
        let mut app = test_app();
        let (root, trigger, _portal, _panel, items) = spawn_menu(&mut app);
        app.world_mut().trigger(Activate { entity: trigger });
        app.update();
        app.update();
        if let Some(mut focus) = app.world_mut().get_resource_mut::<InputFocus>() {
            focus.set(items[0], FocusCause::Navigated);
        }

        // `d` jumps focus + active + roving stop to Delete.
        send_menu_char(&mut app, items[0], "d", KeyCode::KeyD);
        app.update();
        assert_eq!(focused_entity(&app), Some(items[2]));
        assert_eq!(
            app.world()
                .entity(root)
                .get::<CupertinoMenuAnchorState>()
                .expect("menu state")
                .active_index,
            Some(2)
        );
        assert_eq!(
            app.world().entity(items[2]).get::<TabIndex>(),
            Some(&TabIndex(0))
        );

        // `e` extends the prefix to `de`: still Delete (the whole-list
        // wrap lands back on it).
        send_menu_char(&mut app, items[2], "e", KeyCode::KeyE);
        app.update();
        assert_eq!(focused_entity(&app), Some(items[2]));
        assert_eq!(
            app.world()
                .entity(root)
                .get::<CupertinoMenuAnchorState>()
                .expect("menu state")
                .type_ahead_buffer,
            "de"
        );

        // Past the idle timeout the step system discards the buffer, so
        // the next character starts a fresh prefix.
        if let Some(mut state) = app.world_mut().get_mut::<CupertinoMenuAnchorState>(root) {
            state.type_ahead_secs = MENU_TYPE_AHEAD_TIMEOUT_SECS;
        }
        app.update();
        assert!(
            app.world()
                .entity(root)
                .get::<CupertinoMenuAnchorState>()
                .expect("menu state")
                .type_ahead_buffer
                .is_empty(),
            "type-ahead buffer expires after the idle timeout"
        );
        send_menu_char(&mut app, items[2], "p", KeyCode::KeyP);
        app.update();
        assert_eq!(focused_entity(&app), Some(items[1]));

        // Matching is case-insensitive: an upper-case `C` wraps to Copy.
        if let Some(mut state) = app.world_mut().get_mut::<CupertinoMenuAnchorState>(root) {
            state.type_ahead_secs = MENU_TYPE_AHEAD_TIMEOUT_SECS;
        }
        app.update();
        send_menu_char(&mut app, items[1], "C", KeyCode::KeyC);
        app.update();
        assert_eq!(focused_entity(&app), Some(items[0]));
    }

    /// Sends one pressed non-character key to a focused menu item the way
    /// the winit layer does (physical code, unidentified logical key).
    fn send_menu_key(app: &mut App, entity: Entity, key_code: KeyCode) {
        let key = KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        app.world_mut()
            .trigger(FocusedInput::new(entity, key, Entity::PLACEHOLDER));
    }

    /// Records every [`CupertinoMenuSelected`] raised on `entity`.
    fn collect_selected(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<CupertinoMenuSelected>>> {
        let seen: Arc<Mutex<Vec<CupertinoMenuSelected>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let mut commands = app.world_mut().commands();
        commands
            .entity(entity)
            .observe(move |event: On<CupertinoMenuSelected>| {
                sink.lock().expect("selected sink").push(*event.event());
            });
        app.world_mut().flush();
        seen
    }

    /// Opens the spawned menu through its trigger and settles the native
    /// focus acquisition (sync mirror + visibility propagation + acquire).
    fn open_menu(app: &mut App, trigger: Entity) {
        app.world_mut().trigger(Activate { entity: trigger });
        app.update();
        app.update();
        app.update();
    }

    #[test]
    fn menu_escape_via_native_popup_hop_closes_and_restores_trigger_focus() {
        // Flutter `DismissIntent` on Escape closes the menu and focus
        // returns to the anchor child (`menu_anchor.dart:737-743` in the
        // Material twin; the Cupertino anchor restores via its
        // `childFocusNode`). Native path: Escape bubbles from the row
        // to the `MenuPopup`, which sends `CloseAll` then `FocusRoot`.
        let mut app = test_app();
        let (root, trigger, _portal, panel, items) = spawn_menu(&mut app);
        let selected = collect_selected(&mut app, items[1]);
        open_menu(&mut app, trigger);
        assert_eq!(focused_entity(&app), Some(items[0]));

        send_menu_key(&mut app, items[0], KeyCode::Escape);
        app.update();
        app.update();

        let state = app
            .world()
            .entity(root)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state");
        assert!(!state.open, "native Escape closes the menu");
        assert_eq!(
            app.world()
                .entity(panel)
                .get::<bevy::ui_widgets::MenuFocusState>(),
            Some(&bevy::ui_widgets::MenuFocusState::Closed)
        );
        assert_eq!(
            focused_entity(&app),
            Some(trigger),
            "focus returns to the trigger, never dangling in a closed panel"
        );
        assert!(
            selected.lock().expect("selected sink").is_empty(),
            "Escape selects nothing"
        );
    }

    #[test]
    fn menu_enter_on_row_selects_once_and_restores_trigger_focus() {
        // Native Enter sequence on a row: `Activate` (selects + closes
        // through the Cupertino observer), then `FocusRoot`, then
        // `CloseAll` — the bridge must not select a second time.
        let mut app = test_app();
        let (root, trigger, _portal, _panel, items) = spawn_menu(&mut app);
        let selected = collect_selected(&mut app, items[1]);
        open_menu(&mut app, trigger);

        send_menu_key(&mut app, items[0], KeyCode::ArrowDown);
        app.update();
        assert_eq!(focused_entity(&app), Some(items[1]));

        send_menu_key(&mut app, items[1], KeyCode::Enter);
        app.update();
        app.update();

        assert_eq!(
            *selected.lock().expect("selected sink"),
            vec![CupertinoMenuSelected {
                entity: items[1],
                index: 1,
            }],
            "exactly one selection per activation"
        );
        let state = app
            .world()
            .entity(root)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state");
        assert!(!state.open);
        assert_eq!(state.selected_index, Some(1));
        assert_eq!(focused_entity(&app), Some(trigger));
    }

    #[test]
    fn menu_pointer_click_on_row_selects_once_via_native_item() {
        // Native row press/click: `MenuPlugin` tracks `Pressed` on press
        // and sends `Activate` + `FocusRoot` + `CloseAll` on click.
        let mut app = test_app();
        let (root, trigger, _portal, _panel, items) = spawn_menu(&mut app);
        let selected = collect_selected(&mut app, items[2]);
        open_menu(&mut app, trigger);

        let location = Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position: Vec2::new(8.0, 8.0),
        };
        let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
        app.world_mut().trigger(PointerPress {
            entity: items[2],
            pointer: Pointer::new(PointerId::Mouse, location.clone()),
            button: PointerButton::Primary,
            hit: hit.clone(),
            count: 1,
        });
        app.world_mut().flush();
        app.world_mut().trigger(PointerClick {
            entity: items[2],
            pointer: Pointer::new(PointerId::Mouse, location),
            button: PointerButton::Primary,
            hit,
            duration: Duration::from_millis(10),
            count: 1,
        });
        app.world_mut().flush();
        app.update();
        app.update();

        assert_eq!(
            *selected.lock().expect("selected sink"),
            vec![CupertinoMenuSelected {
                entity: items[2],
                index: 2,
            }]
        );
        let state = app
            .world()
            .entity(root)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state");
        assert!(!state.open);
        assert_eq!(state.selected_index, Some(2));
        assert_eq!(focused_entity(&app), Some(trigger));
    }

    #[test]
    fn menu_event_toggle_and_close_all_drive_the_bridge() {
        // Hosts driving the native channel directly (the Md3 bridge
        // contract): `Toggle` opens and acquires the first row,
        // `CloseAll` from the popup closes without a selection.
        let mut app = test_app();
        let (root, _trigger, _portal, panel, items) = spawn_menu(&mut app);
        let selected = collect_selected(&mut app, items[0]);

        app.world_mut().trigger(MenuEvent {
            source: panel,
            action: MenuAction::Toggle,
        });
        app.update();
        app.update();
        app.update();
        assert!(
            app.world()
                .entity(root)
                .get::<CupertinoMenuAnchorState>()
                .expect("menu state")
                .open,
            "Toggle opened the menu"
        );
        assert_eq!(focused_entity(&app), Some(items[0]));

        app.world_mut().trigger(MenuEvent {
            source: panel,
            action: MenuAction::CloseAll,
        });
        app.update();
        assert!(
            !app.world()
                .entity(root)
                .get::<CupertinoMenuAnchorState>()
                .expect("menu state")
                .open,
            "CloseAll closed the menu"
        );
        assert!(selected.lock().expect("selected sink").is_empty());
    }

    /// Records every haptic request raised on `entity` (the menu root).
    fn collect_haptics(
        app: &mut App,
        entity: Entity,
    ) -> Arc<Mutex<Vec<(Entity, CupertinoHapticKind)>>> {
        let seen: Arc<Mutex<Vec<(Entity, CupertinoHapticKind)>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let mut commands = app.world_mut().commands();
        commands
            .entity(entity)
            .observe(move |event: On<CupertinoHapticRequested>| {
                sink.lock()
                    .expect("haptic sink")
                    .push((event.entity, event.kind));
            });
        app.world_mut().flush();
        seen
    }

    /// The recorded `(entity, kind)` haptic requests so far.
    fn haptics_of(
        seen: &Arc<Mutex<Vec<(Entity, CupertinoHapticKind)>>>,
    ) -> Vec<(Entity, CupertinoHapticKind)> {
        seen.lock().expect("haptic sink").clone()
    }

    /// Headless `PointerMove` over `entity` (the picking event a held
    /// or hovering pointer produces when crossing onto an item).
    fn pointer_move_to(app: &mut App, entity: Entity) {
        let location = Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position: Vec2::new(8.0, 8.0),
        };
        app.world_mut().trigger(PointerMove {
            entity,
            pointer: Pointer::new(PointerId::Mouse, location),
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
            delta: Vec2::new(4.0, 0.0),
        });
        app.update();
    }

    /// `active_index` of the menu rooted at `root`.
    fn active_index_of(app: &App, root: Entity) -> Option<usize> {
        app.world()
            .entity(root)
            .get::<CupertinoMenuAnchorState>()
            .expect("menu state")
            .active_index
    }

    #[test]
    fn menu_swipe_enter_ticks_selection_once_per_new_item_while_pressed() {
        // Flutter `_handleSwipeEnter` (`cupertino/menu_anchor.dart:2504-2521`)
        // ticks `selectionClick` when a held pointer enters an item
        // (`_SwipeTarget.onEnter`, `:2593-2596`); plain hover never does.
        let mut app = test_app();
        let (root, trigger, _portal, _panel, items) = spawn_menu(&mut app);
        let seen = collect_haptics(&mut app, root);
        app.world_mut().trigger(Activate { entity: trigger });
        app.update();
        app.update();
        assert_eq!(active_index_of(&app, root), Some(0));

        // No press state is registered at all (headless `None` surfaces):
        // a hover move onto item 1 neither ticks nor activates it.
        pointer_move_to(&mut app, items[1]);
        assert!(haptics_of(&seen).is_empty(), "hover must not tick");
        assert_eq!(active_index_of(&app, root), Some(0));

        // Held primary button: entering item 1 ticks Selection exactly
        // once (on the menu root) and makes it active.
        app.init_resource::<ButtonInput<PointerButton>>();
        app.world_mut()
            .resource_mut::<ButtonInput<PointerButton>>()
            .press(PointerButton::Primary);
        pointer_move_to(&mut app, items[1]);
        assert_eq!(haptics_of(&seen), [(root, CupertinoHapticKind::Selection)]);
        assert_eq!(active_index_of(&app, root), Some(1));

        // Lingering on / re-entering the same item does not tick again.
        pointer_move_to(&mut app, items[1]);
        assert_eq!(haptics_of(&seen).len(), 1);

        // Crossing to the next item ticks once more.
        pointer_move_to(&mut app, items[2]);
        assert_eq!(
            haptics_of(&seen),
            [
                (root, CupertinoHapticKind::Selection),
                (root, CupertinoHapticKind::Selection),
            ]
        );
        assert_eq!(active_index_of(&app, root), Some(2));

        // After release, moves are hover again: no tick, no activation.
        app.world_mut()
            .resource_mut::<ButtonInput<PointerButton>>()
            .release(PointerButton::Primary);
        pointer_move_to(&mut app, items[0]);
        assert_eq!(haptics_of(&seen).len(), 2);
        assert_eq!(active_index_of(&app, root), Some(2));
    }

    #[test]
    fn menu_swipe_enter_is_a_no_op_on_a_closed_menu() {
        let mut app = test_app();
        let (root, _trigger, _portal, _panel, items) = spawn_menu(&mut app);
        let seen = collect_haptics(&mut app, root);
        app.init_resource::<ButtonInput<PointerButton>>();
        app.world_mut()
            .resource_mut::<ButtonInput<PointerButton>>()
            .press(PointerButton::Primary);

        pointer_move_to(&mut app, items[1]);

        assert!(haptics_of(&seen).is_empty(), "closed menu must not tick");
        assert_eq!(active_index_of(&app, root), None);
    }

    #[test]
    fn menu_swipe_enter_ticks_from_picking_press_state() {
        // The picking-native press surface: `PointerInput::receive`
        // (registered by Bevy's picking plugin in real apps) tracks
        // mouse/touch/custom pointers in `PointerPressState`, so a
        // held swipe ticks even when no `ButtonInput` resource exists.
        let mut app = test_app();
        let (root, trigger, _portal, _panel, items) = spawn_menu(&mut app);
        let seen = collect_haptics(&mut app, root);
        app.world_mut().trigger(Activate { entity: trigger });
        app.update();
        app.update();

        app.init_resource::<PointerMap>();
        app.add_message::<PointerInput>();
        app.add_systems(bevy::app::Update, PointerInput::receive);
        {
            let mut commands = app.world_mut().commands();
            // `PointerId` requires `PointerPressState` & friends.
            commands.spawn(PointerId::Mouse);
            app.world_mut().flush();
        }
        let location = Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position: Vec2::new(8.0, 8.0),
        };
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            location,
            PointerAction::Press(PointerButton::Primary),
        ));
        app.update();

        pointer_move_to(&mut app, items[1]);

        assert_eq!(haptics_of(&seen), [(root, CupertinoHapticKind::Selection)]);
        assert_eq!(active_index_of(&app, root), Some(1));
    }
}

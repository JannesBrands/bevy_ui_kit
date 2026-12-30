//! Issue #350: MD3 tab-strip keyboard traversal with real
//! `KeyboardInput` events through a full windowed app (plus the
//! fabricated-geometry scrollable case), exercised against
//! Flutter's per-tab `InkWell` focus model
//! (`material/tabs.dart:2071`, `widgets/app.dart:1274-1291`,
//! `focus_traversal.dart:601-663`).

use super::common::{
    pin_standard_density_theme, press_key_chord, spawn_ui, tab_items, test_app_with_keyboard, tick,
};

use super::helpers::fabricate;
use super::observe_selection;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::prelude::Node;
use bevy::ui::Val;

use bevy_ui_material::components::navigation::{Md3Tabs, Md3TabsState, Md3TabsVariant};
use bevy_ui_material::core::layout::Md3ScrollViewport;
use bevy_ui_material::foundations::theme::Md3Theme;
use std::time::Duration;

/// Full windowed app for the real-`KeyboardInput` traversal tests
/// (#350): input, dispatch, picking and UI plugins plus a primary
/// window spawned before `finish()` (so the startup observers
/// attach), so keys flow through `InputPlugin` and the
/// focused-input dispatch on the window entity, exactly like the
/// parity driver writes them.
fn full_window_app() -> (App, Entity) {
    use bevy::asset::AssetApp as _;
    use bevy::prelude::MinimalPlugins;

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
        bevy_ui_material::Md3Plugin,
    ));
    pin_standard_density_theme(&mut app);
    let window = app
        .world_mut()
        .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow))
        .id();
    app.init_asset::<bevy::image::Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
    app.init_asset::<bevy::mesh::Mesh>();
    app.init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::ZERO,
    ));
    app.world_mut()
        .resource_mut::<bevy::time::Time<bevy::time::Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.finish();
    app.update();
    (app, window)
}

/// One real key transition on the window, then one frame.
fn key_transition(app: &mut App, window: Entity, key_code: KeyCode, state: ButtonState) {
    let logical = match key_code {
        KeyCode::Tab => Key::Tab,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => Key::Shift,
        KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
        KeyCode::Space => Key::Space,
        KeyCode::ArrowLeft => Key::ArrowLeft,
        KeyCode::ArrowRight => Key::ArrowRight,
        KeyCode::ArrowUp => Key::ArrowUp,
        KeyCode::ArrowDown => Key::ArrowDown,
        _ => unreachable!("only traversal keys are driven here"),
    };
    app.world_mut()
        .write_message(KeyboardInput {
            key_code,
            logical_key: logical,
            state,
            text: None,
            repeat: false,
            window,
        })
        .expect("keyboard message buffer");
    app.update();
}

/// A full key tap: press frame, release frame, then two settle frames
/// (the shape issue #351's #350-adjacent traversal tests use).
fn tap_key(app: &mut App, window: Entity, key_code: KeyCode) {
    key_transition(app, window, key_code, ButtonState::Pressed);
    key_transition(app, window, key_code, ButtonState::Released);
    app.update();
    app.update();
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
}

/// Issue #350: Flutter focuses every tab in turn with `Tab` (each tab
/// is an `InkWell` with its own focus node, `material/tabs.dart:2071`;
/// the default shortcuts map `Tab` to `NextFocusIntent`,
/// `widgets/app.dart:1284`) and selects the focused tab on
/// `Enter`/`Space` (`ActivateIntent`, `app.dart:1274-1278`). Focus
/// alone never selects. The kit used Bevy's roving-tabindex tab
/// widget, which parks every non-selected tab at `TabIndex(-1)`, so
/// the second `Tab` left the strip instead of reaching tab 2.
#[test]
fn tab_traverses_every_tab_and_activation_keys_select_the_focused_tab() {
    let (mut app, window) = full_window_app();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
    });
    app.update();
    app.update();
    let items: Vec<Entity> = tab_items(&mut app).into_iter().map(|(e, _)| e).collect();
    assert_eq!(items.len(), 3);
    let selections = observe_selection(&mut app, tabs);

    let focused = |app: &App| app.world().resource::<InputFocus>().get();
    let selected = |app: &App| {
        app.world()
            .entity(tabs)
            .get::<Md3TabsState>()
            .expect("tabs state")
            .selected_index
    };

    tap_tab(&mut app, window, false);
    assert_eq!(focused(&app), Some(items[0]), "first Tab lands on tab 1");
    assert_eq!(selected(&app), 0);

    tap_tab(&mut app, window, false);
    assert_eq!(
        focused(&app),
        Some(items[1]),
        "second Tab moves to tab 2 (Flutter), it does not leave the strip"
    );
    assert_eq!(selected(&app), 0, "focus alone does not select");

    tap_key(&mut app, window, KeyCode::Enter);
    assert_eq!(selected(&app), 1, "Enter selects the focused tab");
    assert_eq!(*selections.lock().expect("selection log"), vec![1]);

    tap_tab(&mut app, window, false);
    assert_eq!(focused(&app), Some(items[2]));
    tap_key(&mut app, window, KeyCode::Space);
    assert_eq!(selected(&app), 2, "Space selects the focused tab");

    // Leaving the bar at its end wraps the root traversal scope, like
    // Flutter's `NextFocusIntent` in the root focus scope.
    tap_tab(&mut app, window, false);
    assert_eq!(focused(&app), Some(items[0]), "Tab past the last tab wraps");

    // Shift+Tab steps backwards through the bar.
    tap_tab(&mut app, window, true);
    assert_eq!(focused(&app), Some(items[2]), "Shift+Tab wraps backwards");
    tap_tab(&mut app, window, true);
    assert_eq!(focused(&app), Some(items[1]));

    // Numpad Enter is an activation key too (`app.dart:1275`).
    tap_key(&mut app, window, KeyCode::NumpadEnter);
    assert_eq!(selected(&app), 1, "NumpadEnter selects the focused tab");
    assert_eq!(
        *selections.lock().expect("selection log"),
        vec![1, 2, 1],
        "exactly one selection change per activation key"
    );
}

/// Spawns tabs in a sized 360 dp root so real layout gives the
/// directional feed and the scrollable strip measurable geometry.
fn spawn_sized_tabs(
    app: &mut App,
    build: impl FnOnce(&mut bevy::ecs::hierarchy::ChildSpawnerCommands<'_>, &Md3Theme) -> Entity,
) -> Entity {
    let theme = app.world().resource::<Md3Theme>().clone();
    let mut tabs = Entity::PLACEHOLDER;
    {
        let mut commands = app.world_mut().commands();
        commands
            .spawn(Node {
                width: Val::Px(360.0),
                height: Val::Px(48.0),
                ..Default::default()
            })
            .with_children(|root| {
                tabs = build(root, &theme);
            });
    }
    app.world_mut().flush();
    tabs
}

/// Issue #350, scrollable strips: Flutter's sequential traversal
/// requests focus with a keep-visible alignment
/// (`focus_traversal.dart:601-634` forward, `:657-663` backward), so
/// tabbing to an offscreen tab scrolls it into view *without*
/// selecting it; the selection centring (`tabs.dart:1830-1834`) only
/// runs once an activation key selects. Geometry is fabricated like
/// the centring test above (900 dp content in a 300 dp viewport,
/// six 150 dp tabs): tab 4 spans 600..750, so the reveal target is
/// 750 - 300 = 450 and the centred target is 675 - 150 = 525.
#[test]
fn tabbing_to_an_offscreen_tab_reveals_it_without_selecting() {
    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new([
            "Overview",
            "Projects",
            "Planning",
            "Milestones",
            "Resources",
            "Reports",
        ])
        .variant(Md3TabsVariant::Secondary)
        .scrollable(true)
        .spawn(parent, theme)
    });
    app.update();
    fabricate(&mut app, tabs, &[150.0; 6], &[80.0; 6]);
    {
        let mut viewport = app
            .world_mut()
            .get_mut::<Md3ScrollViewport>(tabs)
            .expect("viewport");
        viewport.content_size = bevy::math::Vec2::new(900.0, 48.0);
        viewport.viewport_size = bevy::math::Vec2::new(300.0, 48.0);
        viewport.offset = bevy::math::Vec2::ZERO;
    }
    app.update();
    app.update();
    let items: Vec<Entity> = tab_items(&mut app).into_iter().map(|(e, _)| e).collect();
    assert_eq!(items.len(), 6);
    let offset = |app: &App| {
        app.world()
            .entity(tabs)
            .get::<Md3ScrollViewport>()
            .expect("scrollable viewport")
            .offset
            .x
    };
    let selected = |app: &App| {
        app.world()
            .entity(tabs)
            .get::<Md3TabsState>()
            .expect("tabs state")
            .selected_index
    };
    assert_eq!(offset(&app), 0.0, "strip starts unscrolled");

    for (step, want) in items.iter().take(5).enumerate() {
        press_key_chord(&mut app, KeyCode::Tab, false);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(*want),
            "Tab {step} lands on tab {step}"
        );
        assert_eq!(selected(&app), 0, "focus alone never selects (tab {step})");
    }
    let revealed = offset(&app);
    assert_eq!(
        revealed, 450.0,
        "tabbing to tab 4 revealed its right edge (750 - 300)"
    );

    // Selecting the revealed tab centres it, past the reveal offset.
    press_key_chord(&mut app, KeyCode::Enter, false);
    assert_eq!(selected(&app), 4);
    tick(&mut app, Duration::from_millis(400));
    tick(&mut app, Duration::from_millis(400));
    assert_eq!(
        offset(&app),
        525.0,
        "selection centres the tab beyond the reveal offset"
    );

    // Tabbing back to the first tab reveals it at the start edge.
    for _ in 0..4 {
        press_key_chord(&mut app, KeyCode::Tab, true);
    }
    app.update();
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(items[0]));
    assert_eq!(offset(&app), 0.0, "the first tab is revealed at offset 0");
    assert_eq!(
        selected(&app),
        4,
        "revealing backwards still does not select"
    );

    // Pointer-acquired focus never reveals: a tap that focuses an
    // offscreen tab must not pan the strip (Flutter scrolls only
    // for traversal requests). The pointer latch is set the way a
    // real press sets it, then focus moves programmatically.
    app.world_mut()
        .resource_mut::<bevy_ui_material::core::a11y::Md3FocusRingPolicy>()
        .pointer_focus = true;
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(items[5], bevy::input_focus::FocusCause::Navigated);
    app.update();
    assert_eq!(
        offset(&app),
        0.0,
        "pointer focus on an offscreen tab does not reveal it"
    );
}

/// Issue #350, arrow keys: Flutter binds the arrows to directional
/// focus (`app.dart:1286-1291`) — physical geometry, no wrap at the
/// ends, and focus alone never selects. Sequential `Tab` order is
/// logical in RTL too. (RTL *arrow* direction follows the shared
/// Md3 traversal octant mirror in `core/a11y/focus.rs`, which
/// assumes a mirrored row; this strip's row direction is not
/// mirrored by the theme — a pre-existing kit-wide gap outside
/// #350, so the RTL case here pins only Tab order and selection.)
#[test]
fn arrow_keys_move_focus_between_tabs_without_selecting() {
    use bevy_ui_material::foundations::theme::LayoutDirection;

    for rtl in [false, true] {
        let (mut app, window) = full_window_app();
        if rtl {
            app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
        }
        let tabs = spawn_sized_tabs(&mut app, |parent, theme| {
            Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
        });
        for _ in 0..4 {
            app.update();
        }
        let items: Vec<Entity> = tab_items(&mut app).into_iter().map(|(e, _)| e).collect();
        assert_eq!(items.len(), 3);
        let focused = |app: &App| app.world().resource::<InputFocus>().get();
        let selected = |app: &App| {
            app.world()
                .entity(tabs)
                .get::<Md3TabsState>()
                .expect("tabs state")
                .selected_index
        };

        tap_tab(&mut app, window, false);
        assert_eq!(
            focused(&app),
            Some(items[0]),
            "rtl={rtl}: Tab lands on tab 1"
        );
        tap_tab(&mut app, window, false);
        assert_eq!(
            focused(&app),
            Some(items[1]),
            "rtl={rtl}: second Tab lands on tab 2"
        );
        assert_eq!(selected(&app), 0, "rtl={rtl}: focus alone never selects");

        if !rtl {
            tap_key(&mut app, window, KeyCode::ArrowRight);
            assert_eq!(focused(&app), Some(items[2]), "ltr: ArrowRight moves on");
            tap_key(&mut app, window, KeyCode::ArrowRight);
            assert_eq!(
                focused(&app),
                Some(items[2]),
                "ltr: ArrowRight at the edge stays"
            );
            tap_key(&mut app, window, KeyCode::ArrowLeft);
            assert_eq!(focused(&app), Some(items[1]), "ltr: ArrowLeft steps back");
            tap_key(&mut app, window, KeyCode::ArrowDown);
            assert_eq!(
                focused(&app),
                Some(items[1]),
                "ltr: ArrowDown leaves focus in the row (nothing below)"
            );
        }
        assert_eq!(selected(&app), 0, "rtl={rtl}: arrows never select");

        tap_key(&mut app, window, KeyCode::Enter);
        assert_eq!(
            selected(&app),
            1,
            "rtl={rtl}: Enter selects the focused tab"
        );
    }
}

/// Issue #350, disabled tabs: a tab carrying `InteractionDisabled`
/// leaves the tab order (its stop and focus ring park) and can
/// neither receive focus nor be selected; removing the marker
/// restores its stop. Flutter has no disabled `Tab`, but a tab
/// whose `InkWell` tap handler is null cannot request focus
/// (`ink_well.dart:1332`), which is the state the kit models with
/// the disabled marker.
#[test]
fn disabled_tab_is_skipped_by_tab_and_rejoins_when_enabled() {
    let (mut app, window) = full_window_app();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
    });
    app.update();
    app.update();
    let items: Vec<Entity> = tab_items(&mut app).into_iter().map(|(e, _)| e).collect();
    assert_eq!(items.len(), 3);

    app.world_mut()
        .entity_mut(items[1])
        .insert(bevy::ui::InteractionDisabled);
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(items[1])
            .get::<bevy::input_focus::tab_navigation::TabIndex>()
            .is_none(),
        "the disabled tab's stop is parked"
    );

    tap_tab(&mut app, window, false);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(items[0]));
    tap_tab(&mut app, window, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[2]),
        "Tab skips the disabled tab"
    );
    tap_key(&mut app, window, KeyCode::Enter);
    assert_eq!(
        app.world()
            .entity(tabs)
            .get::<Md3TabsState>()
            .expect("tabs state")
            .selected_index,
        2
    );

    app.world_mut()
        .entity_mut(items[1])
        .remove::<bevy::ui::InteractionDisabled>();
    app.update();
    app.update();
    assert_eq!(
        app.world()
            .entity(items[1])
            .get::<bevy::input_focus::tab_navigation::TabIndex>(),
        Some(&bevy::input_focus::tab_navigation::TabIndex(0)),
        "re-enabling hands the stop back"
    );
    tap_tab(&mut app, window, true);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[1]),
        "Shift+Tab reaches the re-enabled tab"
    );
}

/// Issue #350, secondary strips traverse and select exactly like
/// primary ones (Flutter uses the same `InkWell` per tab).
#[test]
fn secondary_tabs_traverse_with_tab_and_select_with_enter() {
    let (mut app, window) = full_window_app();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"])
            .variant(Md3TabsVariant::Secondary)
            .spawn(parent, theme)
    });
    app.update();
    app.update();
    let items: Vec<Entity> = tab_items(&mut app).into_iter().map(|(e, _)| e).collect();

    tap_tab(&mut app, window, false);
    tap_tab(&mut app, window, false);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(items[1]));
    tap_key(&mut app, window, KeyCode::Enter);
    assert_eq!(
        app.world()
            .entity(tabs)
            .get::<Md3TabsState>()
            .expect("tabs state")
            .selected_index,
        1
    );
}

/// Issue #364 review: assistive technology follows keyboard focus
/// to the focused *slot*, so the slot itself must be announced as a
/// named tab with its selected/disabled state — not as an unnamed
/// button (the pre-#350 `Tab` widget put `Role::Tab` + `Selectable`
/// state on the slot; the kit meta rides the content child as a
/// `container: false` annotation that merges upward, so the tab is
/// announced exactly once, on the slot).
#[test]
fn focused_tab_slot_announces_tab_name_selection_and_disabled_state() {
    let (mut app, window) = full_window_app();
    app.world_mut()
        .resource_mut::<bevy_a11y::AccessibilityRequested>()
        .set(true);
    let tabs = spawn_sized_tabs(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
    });
    let settle = |app: &mut App| {
        app.update();
        app.update();
        app.update();
    };
    settle(&mut app);
    let items: Vec<Entity> = tab_items(&mut app).into_iter().map(|(e, _)| e).collect();
    assert_eq!(items.len(), 3);

    let node_of = |app: &App, entity: Entity| {
        app.world()
            .entity(entity)
            .get::<bevy_a11y::AccessibilityNode>()
            .map(|node| node.0.clone())
            .expect("a11y node published after sync")
    };

    tap_tab(&mut app, window, false);
    tap_tab(&mut app, window, false);
    settle(&mut app);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(items[1]));

    let focused = node_of(&app, items[1]);
    assert_eq!(focused.role(), accesskit::Role::Tab, "focused slot role");
    assert_eq!(
        focused.label(),
        Some("Projects Tab 2 of 3"),
        "focused slot name"
    );
    assert_ne!(
        focused.is_selected(),
        Some(true),
        "unselected tab does not publish selected"
    );
    assert!(!focused.is_disabled());

    // No double announcement: the content child's node is hidden by
    // the upward annotation merge into the slot boundary.
    let content = super::common::children_of(&app, items[1])[0];
    let child_node = app
        .world()
        .entity(content)
        .get::<bevy_a11y::AccessibilityNode>();
    assert!(
        child_node.is_none_or(|node| node.0.is_hidden()),
        "content child node must be hidden (merged into the slot)"
    );

    // Selection follows the keyboard.
    tap_key(&mut app, window, KeyCode::Enter);
    settle(&mut app);
    assert_eq!(
        node_of(&app, items[1]).is_selected(),
        Some(true),
        "Enter selects"
    );
    assert_ne!(node_of(&app, items[0]).is_selected(), Some(true));

    // Selection follows activation (the event a click emits).
    app.world_mut()
        .trigger(bevy::ui_widgets::Activate { entity: items[2] });
    settle(&mut app);
    assert_eq!(
        node_of(&app, items[2]).is_selected(),
        Some(true),
        "activation selects"
    );
    assert_ne!(node_of(&app, items[1]).is_selected(), Some(true));

    // Selection follows programmatic state replacement.
    let mut state = *app
        .world()
        .entity(tabs)
        .get::<Md3TabsState>()
        .expect("tabs state");
    assert!(state.select(0));
    app.world_mut().entity_mut(tabs).insert(state);
    settle(&mut app);
    assert_eq!(
        node_of(&app, items[0]).is_selected(),
        Some(true),
        "programmatic selection"
    );
    assert_ne!(node_of(&app, items[2]).is_selected(), Some(true));

    // Disabled is exposed on the slot node.
    app.world_mut()
        .entity_mut(items[0])
        .insert(bevy::ui::InteractionDisabled);
    settle(&mut app);
    assert!(
        node_of(&app, items[0]).is_disabled(),
        "disabled tab publishes disabled"
    );
}

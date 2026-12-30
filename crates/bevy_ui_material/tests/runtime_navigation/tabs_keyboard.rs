//! Issue #350: MD3 tab-strip keyboard traversal with real
//! `KeyboardInput` events through a full windowed app (plus the
//! fabricated-geometry scrollable case), exercised against
//! Flutter's per-tab `InkWell` focus model
//! (`material/tabs.dart:2071`, `widgets/app.dart:1274-1291`,
//! `focus_traversal.dart:601-663`).

use super::common::{press_key_chord, spawn_ui, tab_items, test_app_with_keyboard, tick};

use super::helpers::fabricate;
use super::observe_selection;
use super::tabs_order::{full_window_app, tap_key, tap_tab};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::InputFocus;
use bevy::prelude::Node;
use bevy::ui::Val;

use bevy_ui_material::components::navigation::{Md3Tabs, Md3TabsState, Md3TabsVariant};
use bevy_ui_material::core::layout::Md3ScrollViewport;
use bevy_ui_material::foundations::theme::Md3Theme;
use std::time::Duration;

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

/// Issue #350/#368, arrow keys: Flutter binds the arrows to
/// directional focus (`app.dart:1286-1291`) — *physical* geometry
/// in both reading directions (verified against the recorded RTL
/// parity reference: focus overlay stays on tab 1 after
/// `ArrowRight` from the rightmost tab, moves to tab 2 on
/// `ArrowLeft`). No wrap at the ends; focus alone never selects.
/// Sequential `Tab` order is reading order in RTL too (tab 1 first,
/// now the rightmost slot).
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
        let centers: Vec<f32> = items
            .iter()
            .map(|e| {
                bevy::math::Affine2::from(
                    *app.world()
                        .entity(*e)
                        .get::<bevy::ui::UiGlobalTransform>()
                        .expect("laid out tab"),
                )
                .translation
                .x
            })
            .collect();
        if rtl {
            assert!(
                centers[0] > centers[1] && centers[1] > centers[2],
                "rtl: tab centres descend left-to-right (first tab at the right), got {centers:?}"
            );
        } else {
            assert!(
                centers[0] < centers[1] && centers[1] < centers[2],
                "ltr: tab centres ascend, got {centers:?}"
            );
        }

        tap_tab(&mut app, window, false);
        assert_eq!(
            focused(&app),
            Some(items[0]),
            "rtl={rtl}: Tab lands on tab 1 (reading order)"
        );

        let steps: &[(KeyCode, usize)] = if rtl {
            &[
                (KeyCode::ArrowRight, 0),
                (KeyCode::ArrowLeft, 1),
                (KeyCode::ArrowLeft, 2),
                (KeyCode::ArrowLeft, 2),
                (KeyCode::ArrowRight, 1),
            ]
        } else {
            &[
                (KeyCode::ArrowRight, 1),
                (KeyCode::ArrowRight, 2),
                (KeyCode::ArrowRight, 2),
                (KeyCode::ArrowLeft, 1),
            ]
        };
        for (key, want) in steps {
            tap_key(&mut app, window, *key);
            assert_eq!(
                focused(&app),
                Some(items[*want]),
                "rtl={rtl}: {key:?} lands on tab {want}"
            );
        }
        tap_key(&mut app, window, KeyCode::ArrowDown);
        assert_eq!(
            focused(&app),
            Some(items[1]),
            "rtl={rtl}: ArrowDown leaves focus in the row (nothing below)"
        );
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

/// Issue #368, scrollable RTL: slots spawn in reverse order and
/// offsets are physical (`max - logical`). Fabricated geometry
/// mirrors the LTR reveal test: six 150 dp tabs, 900 dp content in
/// a 300 dp viewport (`max = 600`). Tab 4's logical reveal target
/// is 450 and its centred target 525, so the physical offsets are
/// 150 and 75; tab 0 sits at physical offset 600 (start edge).
#[test]
#[allow(
    clippy::cast_precision_loss,
    reason = "tab index below 6 is exact in f32"
)]
fn rtl_scrollable_tabbing_reveals_and_centres_in_physical_offsets() {
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    use bevy_ui_material::foundations::theme::LayoutDirection;

    let mut app = test_app_with_keyboard();
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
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
    // Descending fabricated globals: tab 0 at the right end.
    let items: Vec<Entity> = tab_items(&mut app).into_iter().map(|(e, _)| e).collect();
    assert_eq!(items.len(), 6);
    for (index, entity) in items.iter().enumerate() {
        app.world_mut()
            .entity_mut(*entity)
            .get_mut::<ComputedNode>()
            .expect("tab layout node")
            .size = bevy::math::Vec2::new(150.0, 48.0);
        let center_x = 100.0 + (5 - index) as f32 * 150.0 + 75.0;
        app.world_mut()
            .entity_mut(*entity)
            .insert(UiGlobalTransform::from_translation(bevy::math::Vec2::new(
                center_x, 0.0,
            )));
        if let Some(label) = super::label_node(&app, *entity) {
            app.world_mut()
                .entity_mut(label)
                .get_mut::<ComputedNode>()
                .expect("label layout node")
                .size = bevy::math::Vec2::new(80.0, 16.0);
        }
    }
    app.world_mut()
        .entity_mut(tabs)
        .insert(UiGlobalTransform::from_translation(bevy::math::Vec2::new(
            100.0, 0.0,
        )));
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
    assert_eq!(
        offset(&app),
        600.0,
        "selected tab 0 starts centred at the physical start edge (max - logical 0)"
    );

    for (step, want) in items.iter().take(5).enumerate() {
        press_key_chord(&mut app, KeyCode::Tab, false);
        assert_eq!(
            app.world().resource::<InputFocus>().get(),
            Some(*want),
            "Tab {step} lands on tab {step} (logical order)"
        );
        assert_eq!(selected(&app), 0, "focus alone never selects (tab {step})");
    }
    assert_eq!(
        offset(&app),
        150.0,
        "tabbing to tab 4 reveals it (physical max - logical 450)"
    );

    press_key_chord(&mut app, KeyCode::Enter, false);
    assert_eq!(selected(&app), 4);
    tick(&mut app, Duration::from_millis(400));
    tick(&mut app, Duration::from_millis(400));
    assert_eq!(
        offset(&app),
        75.0,
        "selection centres tab 4 (physical max - logical 525)"
    );

    for _ in 0..4 {
        press_key_chord(&mut app, KeyCode::Tab, true);
    }
    app.update();
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(items[0]));
    assert_eq!(
        offset(&app),
        600.0,
        "tabbing back to tab 1 reveals it at the physical start edge"
    );
}

/// Issue #368: flipping the theme direction at runtime mirrors a
/// live strip (fixed: flex reversal; scrollable: child-order
/// reversal) without touching LTR behaviour.
#[test]
fn runtime_direction_flip_mirrors_live_strips() {
    use bevy_ui_material::foundations::theme::LayoutDirection;

    let (mut app, window) = full_window_app();
    let tabs = spawn_sized_tabs(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
    });
    for _ in 0..4 {
        app.update();
    }
    let items: Vec<Entity> = tab_items(&mut app).into_iter().map(|(e, _)| e).collect();
    let centers = |app: &App| -> Vec<f32> {
        items
            .iter()
            .map(|e| {
                bevy::math::Affine2::from(
                    *app.world()
                        .entity(*e)
                        .get::<bevy::ui::UiGlobalTransform>()
                        .expect("laid out tab"),
                )
                .translation
                .x
            })
            .collect()
    };
    let before = centers(&app);
    assert!(
        before[0] < before[1] && before[1] < before[2],
        "ltr order {before:?}"
    );

    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
    for _ in 0..5 {
        app.update();
    }
    let after = centers(&app);
    assert!(
        after[0] > after[1] && after[1] > after[2],
        "rtl order after runtime flip {after:?}"
    );

    tap_tab(&mut app, window, false);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[0]),
        "Tab still lands on tab 1 after the flip"
    );
    tap_key(&mut app, window, KeyCode::ArrowLeft);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(items[1]),
        "ArrowLeft moves on after the flip"
    );

    // Flip back: LTR order restored.
    app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Ltr;
    for _ in 0..5 {
        app.update();
    }
    let restored = centers(&app);
    assert!(
        restored[0] < restored[1] && restored[1] < restored[2],
        "ltr order restored {restored:?}"
    );
    let _ = tabs;
}

/// Issue #372 review: `PointerDragEnd` targets the drag-start slot
/// and does not bubble to the strip root, so the accepted-drag latch
/// must reset from an observer on the slot itself. Without it, a
/// second drag's first sample is applied instead of discarded
/// under `DragStartBehavior::start` (the strip overshoots by the
/// first move).
#[test]
fn second_drag_discards_its_first_sample_after_drag_end() {
    use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerPress};
    use bevy::picking::pointer::{PointerButton, PointerId};

    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["One", "Two", "Three", "Four"])
            .scrollable(true)
            .spawn(parent, theme)
    });
    app.update();
    fabricate(&mut app, tabs, &[150.0; 4], &[80.0; 4]);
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
    let slot = tab_items(&mut app)[1].0;
    let mut touch = super::common::pointer();
    touch.id = PointerId::Touch(1);
    let offset = |app: &App| {
        app.world()
            .entity(tabs)
            .get::<Md3ScrollViewport>()
            .expect("viewport")
            .offset
            .x
    };
    let drag = |app: &mut App, distance: f32, delta: f32| {
        app.world_mut().trigger(PointerDrag {
            entity: slot,
            pointer: touch.clone(),
            button: PointerButton::Primary,
            distance: bevy::math::Vec2::new(distance, 0.0),
            delta: bevy::math::Vec2::new(delta, 0.0),
        });
        app.update();
    };

    app.world_mut().trigger(PointerPress {
        entity: slot,
        pointer: touch.clone(),
        button: PointerButton::Primary,
        hit: super::common::hit_data(),
        count: 1,
    });
    app.update();
    drag(&mut app, -60.0, -60.0);
    assert_eq!(
        offset(&app),
        0.0,
        "first drag: pre-acceptance sample discarded"
    );
    drag(&mut app, -120.0, -60.0);
    assert_eq!(offset(&app), 60.0, "first drag: accepted sample applies");
    app.world_mut().trigger(PointerDragEnd {
        entity: slot,
        pointer: touch.clone(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-120.0, 0.0),
    });
    app.update();

    drag(&mut app, -60.0, -60.0);
    assert_eq!(
        offset(&app),
        60.0,
        "second drag: first sample discarded again (latch reset on the slot)"
    );
    drag(&mut app, -120.0, -60.0);
    assert_eq!(offset(&app), 120.0, "second drag: accepted sample applies");
}

/// Issue #372 review: keyboard activation (Enter/Space) starts a
/// centred splash on the tab, like the action buttons
/// (`button_filled_keyboard/enter_50ms` parity shot); before this
/// the tab painted no splash and no pressed highlight on Enter.
#[test]
fn keyboard_activation_starts_a_centred_splash() {
    use bevy_ui_material::Md3RippleState;
    use bevy_ui_material::effects::ripple::Md3RipplePhase;
    use bevy_ui_material::foundations::theme::LayoutDirection;

    for rtl in [false, true] {
        let (mut app, window) = full_window_app();
        if rtl {
            app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
        }
        spawn_sized_tabs(&mut app, |parent, theme| {
            Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
        });
        for _ in 0..4 {
            app.update();
        }
        let items: Vec<Entity> = tab_items(&mut app).into_iter().map(|(e, _)| e).collect();

        tap_tab(&mut app, window, false);
        tap_tab(&mut app, window, false);
        tap_key(&mut app, window, KeyCode::Enter);
        tick(&mut app, Duration::from_millis(50));
        let ripple = app
            .world()
            .entity(items[1])
            .get::<Md3RippleState>()
            .expect("tab ripple");
        assert_ne!(
            ripple.phase,
            Md3RipplePhase::Idle,
            "rtl={rtl}: Enter starts a splash on the activated tab"
        );
        assert!(
            ripple.ripple_progress > 0.0 && ripple.ripple_progress < 1.0,
            "rtl={rtl}: splash mid-flight at 50 ms, progress {}",
            ripple.ripple_progress
        );
        assert_eq!(
            ripple.ripple_origin,
            bevy::math::Vec2::splat(0.5),
            "rtl={rtl}: keyboard splash originates at the tab centre"
        );
        let interaction = app
            .world()
            .entity(items[1])
            .get::<bevy_ui_material::core::interaction::Md3InteractionState>()
            .expect("tab interaction");
        assert!(
            interaction.pressed,
            "rtl={rtl}: keyboard activation raises the pressed highlight"
        );

        tick(&mut app, Duration::from_millis(1000));
        tick(&mut app, Duration::from_millis(1000));
        let settled = app
            .world()
            .entity(items[1])
            .get::<Md3RippleState>()
            .expect("tab ripple");
        assert_eq!(
            settled.phase,
            Md3RipplePhase::Idle,
            "rtl={rtl}: splash settles back to idle"
        );
        let interaction = app
            .world()
            .entity(items[1])
            .get::<bevy_ui_material::core::interaction::Md3InteractionState>()
            .expect("tab interaction");
        assert!(
            !interaction.pressed,
            "rtl={rtl}: pressed highlight clears after the activation duration"
        );
    }
}

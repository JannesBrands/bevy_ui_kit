//! WP-14 (parity-new cupertino-components: C52/C50/C54/F7) integration
//! tests: submitted payload + editing-complete, `textInputAction`
//! traversal, search decoration stability + scroll fade + prefix
//! shrink, disabled tab stops, select-all-on-focus, tap-outside,
//! and the attached scrollbar with wired overscroll minimum.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::color::Alpha;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::Node;
use bevy::ui::{BackgroundColor, Display, Val};
use bevy_ui_cupertino::components::feedback::{
    CupertinoScrollbar, CupertinoScrollbarThumb, CupertinoScrollbarTrack,
    SCROLLBAR_MIN_THUMB_LENGTH_DP,
};
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoEditingComplete, CupertinoSearchScrollLink, CupertinoSearchTextField,
    CupertinoSearchTextFieldIcon, CupertinoSubmitted, CupertinoTapOutside, CupertinoTextField,
    CupertinoTextFieldState, CupertinoTextInputAction,
};
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;
use bevy_ui_foundation::{ScrollbarVisibility, UiOpacity};

use super::common::{
    component_of, single, spawn_widget, text_inputs_test_app, theme as current_theme,
};
use super::{keyboard, write_key};

fn focus(app: &mut App, entity: Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
}

#[test]
fn submitted_carries_value_after_editing_complete() {
    // Flutter `_finalizeEditing` order (`editable_text.dart:3979-4026`):
    // onEditingComplete, then onSubmitted(_value.text). WP-14/C52.
    let mut app = text_inputs_test_app();
    let order: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&order);
    app.add_observer(move |event: On<CupertinoEditingComplete>| {
        sink.lock()
            .expect("order log")
            .push(format!("complete:{}", event.entity.index().index()));
    });
    let sink = Arc::clone(&order);
    app.add_observer(move |event: On<CupertinoSubmitted>| {
        sink.lock().expect("order log").push(format!(
            "submitted:{}={}",
            event.entity.index().index(),
            event.value
        ));
    });
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("hi")
            .spawn(commands, parent, theme)
    });
    focus(&mut app, root);
    write_key(&mut app, keyboard(KeyCode::Enter, Key::Enter));
    app.update();
    let log = order.lock().expect("order log");
    let idx = root.index().index();
    assert_eq!(
        *log,
        vec![format!("complete:{idx}"), format!("submitted:{idx}=hi")],
        "editing-complete fires before the submitted payload"
    );
}

#[test]
fn next_action_traverses_then_submits() {
    // WP-14/C52 acceptance: Next traverses to the next field.
    let mut app = text_inputs_test_app();
    let submitted: Arc<Mutex<Vec<(Entity, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&submitted);
    app.add_observer(move |event: On<CupertinoSubmitted>| {
        sink.lock()
            .expect("submitted log")
            .push((event.entity, event.value.clone()));
    });
    let first = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("a")
            .text_input_action(CupertinoTextInputAction::Next)
            .spawn(commands, parent, theme)
    });
    let second = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("b")
            .spawn(commands, parent, theme)
    });
    focus(&mut app, first);
    write_key(&mut app, keyboard(KeyCode::Enter, Key::Enter));
    app.update();
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(second),
        "Next moves focus to the next tab stop"
    );
    assert_eq!(
        *submitted.lock().expect("submitted log"),
        vec![(first, "a".to_owned())],
        "traversal still submits the value (Flutter _finalizeEditing)"
    );
}

#[test]
fn disabled_field_is_not_a_tab_stop_and_runtime_toggle_syncs() {
    // WP-14/C54: TabIndex follows `enabled`, at spawn and runtime.
    let mut app = text_inputs_test_app();
    let disabled = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .disabled(true)
            .spawn(commands, parent, theme)
    });
    assert!(
        app.world().get::<TabIndex>(disabled).is_none(),
        "a disabled field spawns without a tab stop"
    );
    let enabled = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    assert_eq!(
        app.world().get::<TabIndex>(enabled).copied(),
        Some(TabIndex(0))
    );
    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(enabled)
        .expect("state")
        .disabled = true;
    app.update();
    assert!(
        app.world().get::<TabIndex>(enabled).is_none(),
        "disabling at runtime removes the tab stop"
    );
    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(enabled)
        .expect("state")
        .disabled = false;
    app.update();
    app.update();
    assert_eq!(
        app.world().get::<TabIndex>(enabled).copied(),
        Some(TabIndex(0)),
        "re-enabling restores the tab stop"
    );
}

#[test]
fn select_all_on_focus_selects_the_value() {
    // WP-14/F7 (`selectAllOnFocus`, `text_field.dart:293`).
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new()
            .value("abc")
            .select_all_on_focus(true)
            .spawn(commands, parent, theme)
    });
    focus(&mut app, root);
    app.update();
    app.update();
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.selection_range(), Some((0, 3)));
    assert_eq!(state.selected_text(), "abc");
}

#[test]
fn search_background_is_stable_across_focus_and_disabled() {
    // WP-14/C50: no invented focus tint; disabled keeps the
    // decoration colour (`search_field.dart:525-530`).
    let mut app = text_inputs_test_app();
    let theme = current_theme(&app);
    // WP-14/C50 updated: the translucent tertiary fill is
    // exact-solved against the scaffold at spawn (Flutter's sRGB
    // blend over white lands on 239 grey, not the linear 244).
    let solved_fill = CupertinoColors::TERTIARY_SYSTEM_FILL
        .solved_against_backdrop(&theme.scaffold_background_color, |fg, bg, _brightness| {
            bevy_ui_cupertino::foundation::srgb_exact_color(fg, bg, fg.alpha())
        });
    let expected = theme.resolved_color(&solved_fill);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new().spawn(commands, parent, theme)
    });
    app.update();
    assert_eq!(
        app.world().get::<BackgroundColor>(root).expect("bg").0,
        expected,
        "unfocused search paints the decoration"
    );
    focus(&mut app, root);
    app.update();
    app.update();
    assert_eq!(
        app.world().get::<BackgroundColor>(root).expect("bg").0,
        expected,
        "focused search keeps the decoration (no focus tint)"
    );
    app.world_mut()
        .get_mut::<CupertinoTextFieldState>(root)
        .expect("state")
        .disabled = true;
    app.update();
    app.update();
    assert_eq!(
        app.world().get::<BackgroundColor>(root).expect("bg").0,
        expected,
        "disabled search keeps the decoration colour"
    );
}

#[test]
fn focused_large_prefix_icon_shrinks_instead_of_leaving_layout() {
    // WP-14/C50: scaled icon >= 30 while focused -> size 0
    // (`search_field.dart:534-539`), inset reserved via flex width 0.
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new()
            .item_size(30.0)
            .spawn(commands, parent, theme)
    });
    focus(&mut app, root);
    app.update();
    app.update();
    let mut query = app
        .world_mut()
        .query::<(&CupertinoSearchTextFieldIcon, &Node)>();
    let mut found = None;
    for (icon, node) in query.iter(app.world()) {
        if icon.owner == root && icon.prefix {
            found = Some(node.clone());
        }
    }
    let node = found.expect("prefix icon");
    assert_eq!(
        node.width,
        Val::Px(0.0),
        "prefix icon shrinks to zero width"
    );
    assert_eq!(
        node.display,
        Display::Flex,
        "it stays in layout (inset reserved)"
    );
}

fn press_event(target: Entity) -> PointerPress {
    PointerPress {
        entity: target,
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: bevy::camera::NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position: Vec2::new(10.0, 10.0),
            },
        ),
        button: PointerButton::Primary,
        hit: HitData::new(target, 0.0, None, None),
        count: 1,
    }
}

#[test]
fn tap_outside_emits_for_focused_field_only() {
    // WP-14/C52 `onTapOutside` (`editable_text.dart:5723-5727`).
    let mut app = text_inputs_test_app();
    let hits: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&hits);
    app.add_observer(move |event: On<CupertinoTapOutside>| {
        sink.lock().expect("tap log").push(event.entity);
    });
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTextField::new().spawn(commands, parent, theme)
    });
    let surface =
        single::<bevy_ui_cupertino::components::text_inputs::CupertinoTextFieldSurface>(&mut app);
    let presses = Arc::new(Mutex::new(0));
    let count = Arc::clone(&presses);
    let panel = app
        .world_mut()
        .spawn(Node::default())
        .observe(move |_: On<PointerPress>| *count.lock().expect("presses") += 1)
        .id();
    let outside = app
        .world_mut()
        .spawn((Node::default(), ChildOf(panel)))
        .id();
    focus(&mut app, root);
    app.update();
    app.world_mut().trigger(press_event(outside));
    app.update();
    assert_eq!(
        *presses.lock().expect("presses"),
        1,
        "the press still reaches the parents of the pressed node"
    );
    assert_eq!(
        *hits.lock().expect("tap log"),
        vec![root],
        "a press outside the focused field emits tap-outside once"
    );
    app.world_mut().trigger(press_event(surface));
    app.update();
    assert_eq!(
        hits.lock().expect("tap log").len(),
        1,
        "a press on the field itself does not emit"
    );
}

#[test]
fn bound_scroll_fades_search_chrome() {
    // WP-14/C50: bound scroll offset collapses the field; the
    // prefix fade reaches full transparency (`search_field.dart:478-489`).
    let mut app = text_inputs_test_app();
    let bound = {
        let mut commands = app.world_mut().commands();
        let entity = commands
            .spawn((
                Node::default(),
                bevy_ui_foundation::ScrollViewState::default(),
            ))
            .id();
        app.world_mut().flush();
        entity
    };
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new()
            .scroll_entity(bound)
            .spawn(commands, parent, theme)
    });
    app.update();
    assert_eq!(
        app.world()
            .get::<CupertinoSearchScrollLink>(root)
            .expect("link")
            .fade_extent,
        0.0,
        "no scroll: chrome fully visible"
    );
    app.world_mut()
        .get_mut::<bevy_ui_foundation::ScrollViewState>(bound)
        .expect("scroll state")
        .offset
        .y = 40.0;
    app.update();
    app.update();
    let link = app
        .world()
        .get::<CupertinoSearchScrollLink>(root)
        .expect("link");
    assert_eq!(link.fade_extent, 1.0, "40 dp of collapse fades fully");
    let mut query = app
        .world_mut()
        .query::<(&CupertinoSearchTextFieldIcon, &UiOpacity)>();
    let mut opacity = None;
    for (icon, opacity_component) in query.iter(app.world()) {
        if icon.owner == root && icon.prefix {
            opacity = Some(opacity_component.0);
        }
    }
    assert_eq!(opacity, Some(0.0), "prefix opacity is 1 - fadeExtent");
}

#[test]
fn attached_scrollbar_drives_host_scroll_and_wires_min_overscroll() {
    // WP-14/C54 + WP-23-9/CUP-05: builder attaches to the existing
    // scroll root, track presses cannot page, and `min_overscroll`
    // reaches the painted thumb geometry (Flutter
    // `widgets/scrollbar.dart:422-460`) through the foundation
    // drag-geometry component on the track.
    let mut app = text_inputs_test_app();
    let host = {
        let mut commands = app.world_mut().commands();
        let entity = commands
            .spawn((
                Node::default(),
                bevy::ui::ScrollPosition(Vec2::ZERO),
                bevy_ui_foundation::ScrollViewState::default(),
            ))
            .id();
        app.world_mut().flush();
        entity
    };
    {
        let mut state = app
            .world_mut()
            .get_mut::<bevy_ui_foundation::ScrollViewState>(host)
            .expect("host scroll state");
        state.set_extents(Vec2::new(200.0, 200.0), Vec2::new(200.0, 1000.0));
    }
    let theme = current_theme(&app);
    let _ = theme;
    let parent = {
        let mut commands = app.world_mut().commands();
        commands.spawn(Node::default()).id()
    };
    let attached = {
        let mut commands = app.world_mut().commands();
        CupertinoScrollbar::vertical()
            .scroll_entity(host)
            .min_overscroll(8.0)
            .spawn(&mut commands, parent)
    };
    app.world_mut().flush();
    assert_eq!(attached, host, "attached mode returns the host root");
    let track = {
        let mut query = app.world_mut().query::<(
            Entity,
            &CupertinoScrollbarTrack,
            &Pickable,
            &ScrollbarVisibility,
        )>();
        let world = app.world();
        let mut found = None;
        for (entity, marker, pickable, visibility) in query.iter(world) {
            if marker.owner == host {
                found = Some((
                    entity,
                    *pickable,
                    visibility.min_thumb_length_px,
                    visibility.min_overscroll_length_px,
                ));
            }
        }
        found.expect("attached track")
    };
    assert_eq!(
        track.1,
        Pickable::IGNORE,
        "track presses cannot page (iOS has no track paging)"
    );
    assert_eq!(track.2, SCROLLBAR_MIN_THUMB_LENGTH_DP, "normal floor 36 dp");
    assert_eq!(
        track.3,
        Some(8.0),
        "overscroll floor wired from min_overscroll"
    );
    let thumb = {
        let mut query = app
            .world_mut()
            .query::<(Entity, &CupertinoScrollbarThumb)>();
        let world = app.world();
        let mut found = None;
        for (entity, marker) in query.iter(world) {
            if marker.track == track.0 {
                found = Some(entity);
            }
        }
        found.expect("attached thumb")
    };
    // Overscroll 50 dp of a 200 dp viewport (> 20%): the painted
    // thumb shrinks to the visible inside extent (150/1000 = 15% of
    // the traversable track), floored at the 8 dp overscroll
    // minimum — Flutter `_setThumbExtent`
    // (`widgets/scrollbar.dart:422-460`).
    app.world_mut()
        .get_mut::<bevy_ui_foundation::ScrollViewState>(host)
        .expect("host scroll state")
        .offset
        .y = -50.0;
    app.update();
    let thumb_node = app.world().get::<Node>(thumb).expect("thumb node").clone();
    let Val::Percent(height_pct) = thumb_node.height else {
        panic!(
            "thumb height should be a percent, got {:?}",
            thumb_node.height
        );
    };
    assert!(
        (height_pct - 15.0).abs() < 1e-3,
        "overscroll-painted thumb height {height_pct}% vs 15%"
    );
}

#[test]
fn search_default_action_is_search() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSearchTextField::new().spawn(commands, parent, theme)
    });
    let state = component_of::<CupertinoTextFieldState>(&app, root);
    assert_eq!(state.text_input_action, CupertinoTextInputAction::Search);
    let _ = CupertinoThemeData::default;
}

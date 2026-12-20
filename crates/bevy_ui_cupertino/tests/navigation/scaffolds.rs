//! Scaffolds tests, split from `navigation`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKey};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, Display, Node, Selected, UiRect, Val};
use bevy::ui_widgets::SelectedTab;

use bevy_ui_cupertino::components::navigation::{
    CupertinoContentText, CupertinoNavBarTitle, CupertinoNavigationBar,
    CupertinoNavigationBarMarker, CupertinoNavigationPlugin, CupertinoPageScaffold,
    CupertinoPageScaffoldContent, CupertinoPageScaffoldOverlay, CupertinoStatusBarTap,
    CupertinoTabBar, CupertinoTabBarMarker, CupertinoTabBarState, CupertinoTabChanged,
    CupertinoTabContentArea, CupertinoTabContentMarker, CupertinoTabItem, CupertinoTabScaffold,
    CupertinoTabScaffoldState, CupertinoTabView,
};
use bevy_ui_cupertino::foundations::CupertinoFoundationsPlugin;
use bevy_ui_cupertino::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;
use bevy_ui_cupertino::foundations::theme::{CupertinoBgColor, CupertinoThemeData};

use bevy_ui_cupertino::foundation::{IntoUiElement, ScrollView, ScrollViewState, UiOpacity};

use super::common::{
    bevy_driven_app, children_of, navigation_test_app, single, spawn_widget, text_content, tick,
};
use super::{TabEvents, click_tab, tab_item, track_tab_events};

/// Returns the only tab bar root.
fn tab_bar_entity(app: &mut App) -> Entity {
    single::<CupertinoTabBarMarker>(app)
}

/// Writes one keyboard press message and advances the app (focused-input
/// dispatch routes it to the focused tab in apps built by
/// [`bevy_driven_app`]).
fn press_key(app: &mut App, key_code: KeyCode) {
    app.world_mut()
        .write_message(KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        })
        .expect("InputPlugin registers keyboard messages");
    app.update();
}

/// Returns `(index, display)` for every tab view, sorted by index.
fn tab_content_displays(app: &mut App) -> Vec<(usize, Display)> {
    let world = app.world_mut();
    let mut query = world.query::<(&CupertinoTabContentMarker, &Node)>();
    let mut displays: Vec<(usize, Display)> = query
        .iter(world)
        .map(|(marker, node)| (marker.index, node.display))
        .collect();
    displays.sort_by_key(|(index, _)| *index);
    displays
}

#[test]
fn page_scaffold_stacks_navigation_bar_above_content() {
    let mut app = navigation_test_app();
    let page = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .navigation_bar(CupertinoNavigationBar::new("Page"))
            .content("Content")
            .spawn(commands, parent, theme)
    });
    app.update();

    let theme = app.world().resource::<CupertinoThemeData>().clone();
    assert_eq!(
        app.world()
            .entity(page)
            .get::<CupertinoBgColor>()
            .expect("scaffold background")
            .0,
        theme.scaffold_background_color
    );

    let bar = single::<CupertinoNavigationBarMarker>(&mut app);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<ChildOf>()
            .map(ChildOf::parent),
        Some(page)
    );

    let content = single::<CupertinoContentText>(&mut app);
    assert_eq!(text_content(&app, content), Some("Content".to_owned()));
    let content_area = app
        .world()
        .entity(content)
        .get::<ChildOf>()
        .expect("content parent")
        .parent();
    assert_eq!(
        app.world()
            .entity(content_area)
            .get::<ChildOf>()
            .expect("content area parent")
            .parent(),
        page
    );
    assert_eq!(children_of(&app, page), vec![bar, content_area]);
}

#[test]
fn tab_scaffold_switches_the_visible_tab_view() {
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoNavigationPlugin);
    });
    track_tab_events(&mut app);
    let scaffold = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabScaffold::new(CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
        ]))
        .tab_text("First")
        .tab_text("Second")
        .spawn(commands, parent, theme)
    });
    app.update();

    // Lazy by default (Flutter's `shouldBuildTab` latch): only the
    // initially active tab is spawned.
    assert_eq!(tab_content_displays(&mut app), vec![(0, Display::Flex)]);

    let bar = tab_bar_entity(&mut app);
    let item = tab_item(&mut app, 1);
    click_tab(&mut app, item);

    assert_eq!(
        tab_content_displays(&mut app),
        vec![(0, Display::None), (1, Display::Flex)]
    );
    assert_eq!(
        app.world()
            .entity(scaffold)
            .get::<CupertinoTabScaffoldState>()
            .expect("scaffold state")
            .current_index,
        1
    );
    assert_eq!(app.world().resource::<TabEvents>().changes, vec![(bar, 1)]);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<CupertinoTabBarState>()
            .expect("tab bar state")
            .current_index,
        1
    );
}

#[test]
fn tab_keyboard_arrows_move_focus_and_enter_selects() {
    // Bevy 0.20.1 tab keyboard (manual activation, the Cupertino default):
    // Left/Right move focus with wrap-around, Home/End jump to the ends,
    // and only Enter/Space select the focused tab. Roving `TabIndex`
    // follows focus (0 on the focused tab, -1 elsewhere).
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoNavigationPlugin);
    });
    track_tab_events(&mut app);
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Start"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "More"),
            CupertinoTabItem::new(CupertinoIcon::Person, "Profile"),
        ])
        .spawn(commands, parent, theme)
    });
    app.update();
    let first = tab_item(&mut app, 0);
    let second = tab_item(&mut app, 1);
    let third = tab_item(&mut app, 2);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(first, FocusCause::Navigated);
    app.update();

    // Arrows move focus only: no selection, no event.
    press_key(&mut app, KeyCode::ArrowRight);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(second));
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<CupertinoTabBarState>()
            .expect("tab bar state")
            .current_index,
        0
    );
    assert_eq!(
        app.world().entity(first).get::<TabIndex>(),
        Some(&TabIndex(-1))
    );
    assert_eq!(
        app.world().entity(second).get::<TabIndex>(),
        Some(&TabIndex(0))
    );

    // Wrap-around at both ends, plus Home/End.
    press_key(&mut app, KeyCode::ArrowRight);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(third));
    press_key(&mut app, KeyCode::ArrowRight);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(first));
    press_key(&mut app, KeyCode::ArrowLeft);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(third));
    press_key(&mut app, KeyCode::Home);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(first));
    press_key(&mut app, KeyCode::End);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(third));
    assert_eq!(
        app.world().resource::<TabEvents>().changes,
        Vec::<(Entity, usize)>::new()
    );

    // Enter selects the focused tab: state, `SelectedTab`, derived marker,
    // and exactly one event.
    press_key(&mut app, KeyCode::ArrowLeft);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(second));
    press_key(&mut app, KeyCode::Enter);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<CupertinoTabBarState>()
            .expect("tab bar state")
            .current_index,
        1
    );
    assert_eq!(
        app.world().entity(bar).get::<SelectedTab>(),
        Some(&SelectedTab(Some(second)))
    );
    assert!(app.world().entity(second).contains::<Selected>());
    assert_eq!(app.world().resource::<TabEvents>().changes, vec![(bar, 1)]);

    // Space on the already-selected focused tab does not re-emit.
    press_key(&mut app, KeyCode::Space);
    assert_eq!(app.world().resource::<TabEvents>().changes.len(), 1);
}

#[test]
fn page_scaffold_tints_its_navigation_bar_with_the_scaffold_colour() {
    let mut app = navigation_test_app();
    let page = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .navigation_bar(CupertinoNavigationBar::new("Page"))
            .spawn(commands, parent, theme)
    });

    let scaffold = app
        .world()
        .entity(page)
        .get::<CupertinoBgColor>()
        .expect("scaffold background")
        .0;
    let bar = single::<CupertinoNavigationBarMarker>(&mut app);
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<CupertinoBgColor>()
            .expect("bar background")
            .0,
        scaffold
    );
}

#[test]
fn tab_view_accepts_text_and_entity_content() {
    let mut app = navigation_test_app();
    let extra = app.world_mut().spawn_empty().id();
    let view = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabView::new()
            .child(extra)
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        app.world()
            .entity(extra)
            .get::<ChildOf>()
            .map(ChildOf::parent),
        Some(view)
    );

    let text_view = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabView::new()
            .content("Text content")
            .spawn(commands, parent, theme)
    });
    let text = single::<CupertinoContentText>(&mut app);
    assert_eq!(text_content(&app, text), Some("Text content".to_owned()));
    assert_eq!(
        app.world()
            .entity(text)
            .get::<ChildOf>()
            .map(ChildOf::parent),
        Some(text_view)
    );
}

#[test]
fn overlay_bar_pads_opaque_content_by_measured_height_only() {
    // Opaque bar: content starts padded by the bar height, then by
    // the laid-out ComputedNode height once layout reports in.
    let mut app = navigation_test_app();
    let scaffold = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .navigation_bar(
                CupertinoNavigationBar::new("Title").background(CupertinoColors::SYSTEM_BACKGROUND),
            )
            .overlay_navigation_bar(true)
            .content("Body")
            .spawn(commands, parent, theme)
    });
    let (overlay_bar, overlay_content, overlay_opaque) = {
        let overlay = app
            .world()
            .get::<CupertinoPageScaffoldOverlay>(scaffold)
            .expect("overlay wiring");
        (overlay.bar, overlay.content, overlay.opaque)
    };
    assert!(overlay_opaque);
    let content = single::<CupertinoPageScaffoldContent>(&mut app);
    assert_eq!(overlay_content, content);
    assert_eq!(
        app.world().get::<Node>(content).unwrap().padding.top,
        Val::Px(44.0),
        "spawn-time padding from the bar height"
    );
    app.world_mut()
        .entity_mut(overlay_bar)
        .insert(ComputedNode {
            size: Vec2::new(400.0, 64.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        });
    app.update();
    assert_eq!(
        app.world().get::<Node>(content).unwrap().padding.top,
        Val::Px(64.0),
        "post-layout padding from the measured bar height"
    );

    // Translucent bar: content runs underneath, no padding.
    let mut app = navigation_test_app();
    let scaffold = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .navigation_bar(
                CupertinoNavigationBar::new("Title")
                    .background(CupertinoDynamicColor::new(Color::NONE)),
            )
            .overlay_navigation_bar(true)
            .content("Body")
            .spawn(commands, parent, theme)
    });
    let overlay = app
        .world()
        .get::<CupertinoPageScaffoldOverlay>(scaffold)
        .expect("overlay wiring");
    assert!(!overlay.opaque);
    app.update();
    let content = single::<CupertinoPageScaffoldContent>(&mut app);
    assert_eq!(
        app.world().get::<Node>(content).unwrap().padding,
        UiRect::default()
    );
}

#[test]
fn lazy_tabs_spawn_on_first_activation() {
    let mut app = navigation_test_app();
    let scaffold = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabScaffold::new(CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Home"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
        ]))
        .tab_text("First")
        .tab_text("Second")
        .lazy_tabs(true)
        .spawn(commands, parent, theme)
    });
    // Only the initially active tab is live.
    assert_eq!(tab_content_displays(&mut app), vec![(0, Display::Flex)]);

    let bar = tab_bar_entity(&mut app);
    app.world_mut().trigger(CupertinoTabChanged {
        entity: bar,
        index: 1,
    });
    app.update();
    assert_eq!(
        tab_content_displays(&mut app),
        vec![(0, Display::None), (1, Display::Flex)],
        "second tab spawns on first activation"
    );
    assert_eq!(
        app.world()
            .get::<CupertinoTabScaffoldState>(scaffold)
            .unwrap()
            .current_index,
        1
    );
    assert!(CupertinoPageScaffold::new().avoids_bottom_inset());
    assert!(
        !CupertinoPageScaffold::new()
            .resize_to_avoid_bottom_inset(false)
            .avoids_bottom_inset()
    );
}

#[test]
fn tab_switch_is_instant_without_a_fade() {
    // Flutter's `_TabSwitchingView` swaps Offstage children
    // instantly (`cupertino/tab_scaffold.dart:478-507`); the
    // invented 250 ms fade is gone (WP-12/C56): the newly visible
    // tab shows at full display immediately and carries no opacity
    // animation state.
    let mut app = navigation_test_app();
    let _scaffold = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabScaffold::new(CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Home"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
        ]))
        .tab_text("First")
        .tab_text("Second")
        .spawn(commands, parent, theme)
    });

    let bar = tab_bar_entity(&mut app);
    app.world_mut().trigger(CupertinoTabChanged {
        entity: bar,
        index: 1,
    });
    app.update();
    assert_eq!(
        tab_content_displays(&mut app),
        vec![(0, Display::None), (1, Display::Flex)],
        "the switch is immediate"
    );
    let mut query = app
        .world_mut()
        .query_filtered::<Entity, bevy::ecs::query::With<UiOpacity>>();
    assert_eq!(
        query.iter(app.world()).count(),
        0,
        "no fade opacity rides on tab contents"
    );
}

#[test]
fn page_scaffold_overlays_its_bar_by_default() {
    // Flutter's scaffold stack (`cupertino/page_scaffold.dart:
    // 211-221`) is the default: the bar is absolutely positioned
    // over the content; an opaque bar pads the content, a
    // translucent one lets it run underneath. `layout_in_flow`
    // opts back into the legacy row.
    let mut app = navigation_test_app();
    let scaffold = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .navigation_bar(CupertinoNavigationBar::new("Page"))
            .content("Body")
            .spawn(commands, parent, theme)
    });
    let overlay = app
        .world()
        .get::<CupertinoPageScaffoldOverlay>(scaffold)
        .expect("overlay wiring by default");
    assert!(overlay.opaque, "the scaffold-tinted bar obstructs");
    let content = single::<CupertinoPageScaffoldContent>(&mut app);
    assert_eq!(
        app.world().get::<Node>(content).unwrap().padding.top,
        Val::Px(44.0)
    );
    let bar = single::<CupertinoNavigationBarMarker>(&mut app);
    assert_eq!(
        app.world().get::<Node>(bar).unwrap().position_type,
        bevy::ui::PositionType::Absolute
    );

    // In-flow opt-out: no overlay wiring, bar keeps its row node.
    let mut app = navigation_test_app();
    let scaffold = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .navigation_bar(CupertinoNavigationBar::new("Page"))
            .layout_in_flow(true)
            .content("Body")
            .spawn(commands, parent, theme)
    });
    assert!(
        app.world()
            .get::<CupertinoPageScaffoldOverlay>(scaffold)
            .is_none(),
        "in-flow scaffolds carry no overlay wiring"
    );
    assert!(CupertinoPageScaffold::new().is_overlay_navigation_bar());
    assert!(
        !CupertinoPageScaffold::new()
            .layout_in_flow(true)
            .is_overlay_navigation_bar()
    );
}

#[test]
fn scaffold_bars_spawn_under_no_text_scaling() {
    // At ambient scale 2.0 a standalone nav title grows (clamped to
    // 1.235×) while the same bar inside a page scaffold stays at
    // the authored size (`MediaQuery.withNoTextScaling`,
    // `cupertino/page_scaffold.dart:220`; WP-12/C56).
    let mut app = navigation_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 2.0;
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .navigation_bar(CupertinoNavigationBar::new("Page"))
            .spawn(commands, parent, theme)
    });
    let title = single::<CupertinoNavBarTitle>(&mut app);
    assert_eq!(
        app.world()
            .get::<bevy::text::TextFont>(title)
            .unwrap()
            .font_size,
        bevy::text::FontSize::Px(17.0),
        "scaffold-owned nav title is unscaled"
    );
    let bar = single::<CupertinoNavigationBarMarker>(&mut app);
    assert!(
        app.world()
            .entity(bar)
            .contains::<bevy_ui_cupertino::foundation::TextScaler>(),
        "the bar root carries the no-scaling scaler for live syncs"
    );
    app.update();
    assert_eq!(
        app.world()
            .get::<bevy::text::TextFont>(title)
            .unwrap()
            .font_size,
        bevy::text::FontSize::Px(17.0),
        "live syncs keep the scaffold title unscaled"
    );
}

#[test]
fn scaffold_bottom_inset_pads_content_from_view_insets() {
    // `resizeToAvoidBottomInset` mirrors the foundation `ViewInsets`
    // bottom into the content padding (`cupertino/
    // page_scaffold.dart:153-201`); with the flag off the padding
    // stays zero.
    let mut app = navigation_test_app();
    app.world_mut()
        .insert_resource(bevy_ui_cupertino::foundation::ViewInsets::new(
            0.0, 0.0, 300.0, 0.0,
        ));
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .content("Body")
            .spawn(commands, parent, theme)
    });
    app.update();
    let content = single::<CupertinoPageScaffoldContent>(&mut app);
    assert_eq!(
        app.world().get::<Node>(content).unwrap().padding.bottom,
        Val::Px(300.0)
    );

    let mut app = navigation_test_app();
    app.world_mut()
        .insert_resource(bevy_ui_cupertino::foundation::ViewInsets::new(
            0.0, 0.0, 300.0, 0.0,
        ));
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .resize_to_avoid_bottom_inset(false)
            .content("Body")
            .spawn(commands, parent, theme)
    });
    app.update();
    let content = single::<CupertinoPageScaffoldContent>(&mut app);
    assert_eq!(
        app.world().get::<Node>(content).unwrap().padding.bottom,
        Val::ZERO
    );
}

/// App with the foundation scroll sync registered (the bundle
/// `CupertinoPlugin` adds) plus the navigation plugins, on a frozen
/// zero clock primed against the empty world (WP-16 status-bar tests).
fn status_bar_test_app() -> App {
    let mut app = App::new();
    app.add_plugins(bevy::MinimalPlugins);
    app.add_plugins(bevy_ui_cupertino::foundation::UiFoundationPlugin);
    app.add_plugins(CupertinoFoundationsPlugin);
    app.add_plugins(CupertinoNavigationPlugin);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::ZERO,
    ));
    app.world_mut()
        .resource_mut::<bevy::time::Time<bevy::time::Virtual>>()
        .set_max_delta(std::time::Duration::from_secs(60));
    app.update();
    app
}

/// Spawns a pinned-extent vertical scroll view at offset 400,
/// optionally primary, and returns its root (WP-16 tests).
fn spawn_offset_view(app: &mut App, primary: bool) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = ScrollView::vertical()
        .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
        .offset(Vec2::new(0.0, 400.0))
        .primary(primary)
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    entity
}

fn view_offset_y(app: &App, entity: Entity) -> f32 {
    app.world()
        .get::<ScrollViewState>(entity)
        .map_or(f32::NAN, |state| state.offset.y)
}

#[test]
fn status_bar_tap_scrolls_page_scaffold_primary_view_to_top() {
    // WP-16/C58/F8: the host emits `CupertinoStatusBarTap` on the
    // foreground page scaffold; its primary scroll view animates to
    // offset zero over 500 ms linearToEaseOut (Flutter
    // `handleStatusBarTap`, `cupertino/page_scaffold.dart:114-134`),
    // while a primary view outside the scaffold subtree is unmoved.
    let mut app = status_bar_test_app();
    let inside = spawn_offset_view(&mut app, true);
    let outside = spawn_offset_view(&mut app, true);
    let scaffold = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoPageScaffold::new()
            .content("Body")
            .child(inside)
            .spawn(commands, parent, theme)
    });
    app.update();
    assert_eq!(view_offset_y(&app, inside), 400.0);

    app.world_mut()
        .trigger(CupertinoStatusBarTap { entity: scaffold });
    tick(&mut app, std::time::Duration::from_secs_f32(0.1));
    let midway = view_offset_y(&app, inside);
    assert!(
        midway > 0.0 && midway < 400.0,
        "tap starts the scroll-to-top animation, got {midway}"
    );
    assert_eq!(view_offset_y(&app, outside), 400.0, "outside unmoved");
    for _ in 0..5 {
        tick(&mut app, std::time::Duration::from_secs_f32(0.1));
    }
    assert_eq!(view_offset_y(&app, inside), 0.0, "lands at the top");
    assert_eq!(view_offset_y(&app, outside), 400.0);
}

#[test]
fn status_bar_tap_scrolls_only_the_active_tab_view() {
    // WP-16/C58/F8: on a tab scaffold the tap forwards scoped to the
    // active tab's subtree (Flutter handles it in the foreground
    // page scaffold, `cupertino/page_scaffold.dart:114-134`);
    // inactive tabs keep their scroll offsets.
    let mut app = status_bar_test_app();
    let active_view = spawn_offset_view(&mut app, true);
    let inactive_view = spawn_offset_view(&mut app, true);
    let scaffold = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabScaffold::new(CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Home"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
        ]))
        .tab(CupertinoTabView::new().child(active_view))
        .tab(CupertinoTabView::new().child(inactive_view))
        .lazy_tabs(false)
        .spawn(commands, parent, theme)
    });
    app.update();
    app.world_mut()
        .trigger(CupertinoStatusBarTap { entity: scaffold });
    for _ in 0..6 {
        tick(&mut app, std::time::Duration::from_secs_f32(0.1));
    }
    assert_eq!(view_offset_y(&app, active_view), 0.0, "active tab at top");
    assert_eq!(
        view_offset_y(&app, inactive_view),
        400.0,
        "inactive tab keeps its offset"
    );
}

#[test]
fn tab_scaffold_bottom_inset_pads_content_from_view_insets() {
    // WP-16/C58: `resizeToAvoidBottomInset` mirrors the foundation
    // `ViewInsets` bottom into the tab content padding
    // (`cupertino/tab_scaffold.dart:314-341`); a 300 dp keyboard
    // exceeds the opaque 50 dp tab bar (`TAB_BAR_HEIGHT_DP`), so the
    // content pads by the full inset. With resize off only the
    // opaque bar height pads.
    let mut app = navigation_test_app();
    app.world_mut()
        .insert_resource(bevy_ui_cupertino::foundation::ViewInsets::new(
            0.0, 0.0, 300.0, 0.0,
        ));
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabScaffold::new(CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Home"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
        ]))
        .tab_text("First")
        .tab_text("Second")
        .spawn(commands, parent, theme)
    });
    app.update();
    let content = single::<CupertinoTabContentArea>(&mut app);
    assert_eq!(
        app.world().get::<Node>(content).unwrap().padding.bottom,
        Val::Px(300.0)
    );

    let mut app = navigation_test_app();
    app.world_mut()
        .insert_resource(bevy_ui_cupertino::foundation::ViewInsets::new(
            0.0, 0.0, 300.0, 0.0,
        ));
    spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoTabScaffold::new(CupertinoTabBar::new([
            CupertinoTabItem::new(CupertinoIcon::Home, "Home"),
            CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
        ]))
        .tab_text("First")
        .tab_text("Second")
        .resize_to_avoid_bottom_inset(false)
        .spawn(commands, parent, theme)
    });
    app.update();
    let content = single::<CupertinoTabContentArea>(&mut app);
    assert_eq!(
        app.world().get::<Node>(content).unwrap().padding.bottom,
        Val::ZERO,
        "resize off pads only an opaque bar; the default bar is translucent"
    );
}

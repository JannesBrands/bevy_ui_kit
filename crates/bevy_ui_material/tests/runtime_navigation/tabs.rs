use super::common::{
    hit_data, keyboard_input, pointer, settle, spawn_ui, test_app_with_keyboard, tick,
};

use super::helpers::fabricate;
use super::{
    finish_tab_indicator, focus, indicator_left_px, indicator_of, observe_selection, tab_items,
    text_entity,
};

use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::FocusedInput;
use std::time::Duration;

use bevy::picking::events::{PointerClick, PointerDrag, PointerPress};

use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::Node;

use bevy::ui::{BackgroundColor, ComputedNode, Overflow, ScrollPosition, UiRect, Val};

use bevy::ui_widgets::{ScrollArea, SelectedTab, ValueChange};
use bevy_ui_foundation::ScrollViewState;

use bevy_ui_material::SemanticToken;
use bevy_ui_material::components::navigation::{
    Md3NavigationState, Md3Tabs, Md3TabsState, Md3TabsVariant,
};

use bevy_ui_material::core::layout::Md3ScrollViewport;
use bevy_ui_material::core::states::Md3Selected;

use bevy_ui_material::foundations::theme::{Md3Theme, ThemeTextColor};

#[test]
fn tabs_native_value_change_selects_repaints_and_dedupes_keyboard_activation() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();

    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
    });
    app.update();

    let state = *app
        .world()
        .entity(tabs)
        .get::<Md3TabsState>()
        .expect("tabs state");
    assert_eq!(state.variant, Md3TabsVariant::Primary);
    assert!(!state.scrollable);
    assert_eq!(state.selected_index, 0);

    let items = tab_items(&mut app);
    assert_eq!(items.len(), 3);
    assert_eq!(
        app.world().entity(tabs).get::<SelectedTab>(),
        Some(&SelectedTab(Some(items[0].0))),
        "the builder seeds the native selection (`destinations.rs:1037-1041`)"
    );
    let first_indicator = indicator_of(&app, items[0].0).expect("first indicator");
    let second_indicator = indicator_of(&app, items[1].0).expect("second indicator");
    assert_eq!(
        app.world()
            .entity(second_indicator)
            .get::<BackgroundColor>()
            .expect("unselected indicator")
            .0,
        Color::NONE
    );

    let selections = observe_selection(&mut app, tabs);

    // Native `TabPlugin` contract: a selection request is emitted as
    // `ValueChange<Option<Entity>>` from the list
    // (`bevy_ui_widgets-0.20.1/src/tabs.rs`, `tab_on_key_input`). The crate
    // adopts it in `on_md3_tablist_value_changed` (`destinations.rs:1777-1807`).
    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: tabs,
        value: Some(items[1].0),
        is_final: true,
    });
    app.update();

    let state = *app
        .world()
        .entity(tabs)
        .get::<Md3TabsState>()
        .expect("updated tabs state");
    assert_eq!(state.selected_index, 1);
    assert_eq!(*selections.lock().expect("selection log"), vec![1]);
    assert_eq!(
        app.world().entity(tabs).get::<SelectedTab>(),
        Some(&SelectedTab(Some(items[1].0)))
    );
    assert!(
        app.world()
            .entity(items[1].0)
            .get::<Md3Selected>()
            .is_some()
    );
    assert!(
        app.world()
            .entity(items[0].0)
            .get::<Md3Selected>()
            .is_none()
    );
    finish_tab_indicator(&mut app);
    assert_eq!(
        app.world()
            .entity(second_indicator)
            .get::<BackgroundColor>()
            .expect("selected indicator")
            .0,
        scheme.primary,
        "primary indicator uses the primary role (`destinations.rs:1318-1322`)"
    );
    assert_eq!(
        app.world()
            .entity(first_indicator)
            .get::<BackgroundColor>()
            .expect("cleared indicator")
            .0,
        Color::NONE
    );

    // Re-requesting the active tab is a no-op (`destinations.rs:1795-1797`).
    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: tabs,
        value: Some(items[1].0),
        is_final: true,
    });
    app.update();
    assert_eq!(selections.lock().expect("selection log").len(), 1);

    // Keyboard Enter reaches *both* native paths: `ButtonPlugin` emits
    // `Activate` (`button.rs:39-58`) and `TabPlugin` emits `ValueChange`
    // (`tabs.rs:tab_on_key_input`). Both route into the same `select` guard, so
    // exactly one `Md3SelectionChanged` is emitted.
    focus(&mut app, items[2].0);
    app.world_mut().trigger(FocusedInput::new(
        items[2].0,
        keyboard_input(KeyCode::Enter, Key::Enter),
        Entity::PLACEHOLDER,
    ));
    app.update();

    assert_eq!(
        app.world()
            .entity(tabs)
            .get::<Md3TabsState>()
            .expect("keyboard tabs state")
            .selected_index,
        2
    );
    assert_eq!(*selections.lock().expect("selection log"), vec![1, 2]);
}

#[test]
fn scrollable_tabs_expose_a_clamped_viewport_that_survives_selection() {
    let mut app = test_app_with_keyboard();

    let scrollable = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["One", "Two", "Three", "Four"])
            .variant(Md3TabsVariant::Secondary)
            .scrollable(true)
            .selected_index(0)
            .spawn(parent, theme)
    });
    app.update();

    let node = app
        .world()
        .entity(scrollable)
        .get::<Node>()
        .expect("scrollable tabs node");
    assert_eq!(
        node.overflow,
        Overflow::scroll_x(),
        "scrollable tabs clip and scroll horizontally (`destinations.rs:1008-1012`)"
    );
    assert!(
        app.world()
            .entity(scrollable)
            .get::<Md3ScrollViewport>()
            .is_some(),
        "scrollable tabs insert `Md3ScrollViewport` (`destinations.rs:1019-1021`)"
    );
    assert!(
        app.world().entity(scrollable).get::<ScrollArea>().is_none(),
        "WP-2/A-01: the strip never carries the stock `ScrollArea` wheel path"
    );
    assert!(
        app.world()
            .entity(scrollable)
            .get::<ScrollViewState>()
            .is_some(),
        "WP-2/A-01: the strip scrolls through the foundation bundle"
    );
    assert!(
        app.world()
            .entity(scrollable)
            .get::<ScrollPosition>()
            .is_some(),
        "WP-2/A-01: the strip carries the backend scroll position"
    );

    // Configure the logical extents the backend would normally measure.
    {
        let mut viewport = app
            .world_mut()
            .get_mut::<Md3ScrollViewport>(scrollable)
            .expect("viewport");
        viewport.content_size = bevy::math::Vec2::new(900.0, 48.0);
        viewport.viewport_size = bevy::math::Vec2::new(300.0, 48.0);
        viewport.offset = bevy::math::Vec2::ZERO;
    }
    app.update();

    // A horizontal pointer drag pans the strip (Flutter backs scrollable
    // `TabBar` with a `Scrollable`, `material/tabs.dart:1830-1833`); dragging
    // left increases the offset and clamps at `maxScrollExtent`.
    app.world_mut().trigger(PointerDrag {
        entity: scrollable,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-120.0, 0.0),
        delta: bevy::math::Vec2::new(-120.0, 0.0),
    });
    app.update();
    assert_eq!(
        app.world()
            .entity(scrollable)
            .get::<Md3ScrollViewport>()
            .expect("dragged viewport")
            .offset,
        bevy::math::Vec2::new(120.0, 0.0)
    );

    app.world_mut().trigger(PointerDrag {
        entity: scrollable,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-1000.0, 0.0),
        delta: bevy::math::Vec2::new(-1000.0, 0.0),
    });
    app.update();
    assert_eq!(
        app.world()
            .entity(scrollable)
            .get::<Md3ScrollViewport>()
            .expect("clamped viewport")
            .offset,
        bevy::math::Vec2::new(600.0, 0.0),
        "the drag path clamps at max offset"
    );

    // WP-2/A-16: there is no mirror back into the host-input viewport
    // any more. A backend `ScrollPosition` overshoot stays where the
    // backend put it (live readers read `ScrollPosition` directly);
    // the viewport keeps the drag-written desired offset. (The legal
    // max offset remains content - viewport = 900 - 300 = 600 px,
    // which is what the drag clamp above and the centring below use.)
    app.world_mut()
        .entity_mut(scrollable)
        .insert(ScrollPosition(bevy::math::Vec2::new(1000.0, 0.0)));
    app.update();
    assert_eq!(
        app.world()
            .entity(scrollable)
            .get::<Md3ScrollViewport>()
            .expect("viewport")
            .offset,
        bevy::math::Vec2::new(600.0, 0.0),
        "no mirror writes ScrollPosition back into Md3ScrollViewport"
    );

    // Changing the active tab centres it in the viewport, exactly like
    // Flutter's scrollable `TabBar` (`TabBar._scrollToCurrentIndex`,
    // `material/tabs.dart:1830`): the tab centre (450 + 225/2 = 562.5) minus
    // half the 300 px viewport is 412.5, clamped to `maxScrollExtent` 600.
    let items = tab_items(&mut app);
    app.world_mut().trigger(ValueChange::<Option<Entity>> {
        source: scrollable,
        value: Some(items[2].0),
        is_final: true,
    });
    app.update();
    // The frozen selection frame has not moved yet; the 300 ms scroll then
    // runs from the current offset (600) to the centred target (412.5).
    assert_eq!(
        app.world()
            .entity(scrollable)
            .get::<Md3ScrollViewport>()
            .expect("viewport")
            .offset,
        bevy::math::Vec2::new(600.0, 0.0),
        "a zero-dt frame freezes the selection scroll instead of snapping"
    );
    tick(&mut app, Duration::from_millis(150));
    let mid_offset = app
        .world()
        .entity(scrollable)
        .get::<Md3ScrollViewport>()
        .expect("viewport")
        .offset
        .x;
    // Half-way through the 300 ms scroll `Curves.ease(0.5) ≈ 0.8024`, so the
    // offset has travelled past the midpoint (506.25) toward 412.5 without
    // reaching it; the exact endpoint is asserted after settling below.
    assert!(
        mid_offset > 412.5 && mid_offset < 506.25,
        "the strip scroll passes the midpoint toward the centre, got {mid_offset}"
    );
    finish_tab_indicator(&mut app);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        app.world()
            .entity(scrollable)
            .get::<Md3ScrollViewport>()
            .expect("viewport")
            .offset,
        bevy::math::Vec2::new(412.5, 0.0),
        "a tab selection scrolls the active tab to the viewport centre"
    );

    // Fixed tabs never expose a viewport.
    let fixed = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"]).spawn(parent, theme)
    });
    app.update();
    // WP-7 (N-20): fixed strips clip label overflow at the strip edge.
    assert_eq!(
        app.world()
            .entity(fixed)
            .get::<Node>()
            .expect("fixed tabs node")
            .overflow,
        Overflow::clip()
    );
    assert!(
        app.world()
            .entity(fixed)
            .get::<Md3ScrollViewport>()
            .is_none()
    );
    assert!(app.world().entity(fixed).get::<ScrollArea>().is_none());
}

#[test]
fn scrollable_tab_slots_keep_intrinsic_width_while_fixed_slots_shrink() {
    // A scrollable strip gives each tab its intrinsic width (label plus
    // padding) and scrolls; shrinking slots would clip every label.
    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new([
            "Overview",
            "Tokens",
            "Widgets",
            "Type",
            "Color",
            "Elevation",
            "Motion",
            "Layout",
        ])
        .scrollable(true)
        .spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    assert_eq!(items.len(), 8);
    for (entity, _) in &items {
        assert_eq!(
            app.world()
                .entity(*entity)
                .get::<Node>()
                .expect("tab slot")
                .flex_shrink,
            0.0,
            "scrollable tab slot must not shrink below its intrinsic width"
        );
    }

    // Fixed (Fill) tabs share the strip width, so they must still shrink.
    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Tokens", "Widgets"]).spawn(parent, theme)
    });
    app.update();
    for (entity, _) in tab_items(&mut app) {
        assert_eq!(
            app.world()
                .entity(entity)
                .get::<Node>()
                .expect("tab slot")
                .flex_shrink,
            1.0,
            "fixed tab slot must shrink to share the strip"
        );
    }
}

#[test]
fn scrollable_strip_publishes_measured_extent_so_drag_pans() {
    // No host-declared extents: the measured tab layout must feed the
    // scroll viewport, or the drag clamp pins the strip at offset 0.
    let mut app = test_app_with_keyboard();
    let strip = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["One", "Two", "Three", "Four"])
            .scrollable(true)
            .spawn(parent, theme)
    });
    app.update();
    fabricate(
        &mut app,
        strip,
        &[150.0, 150.0, 150.0, 150.0],
        &[80.0, 80.0, 80.0, 80.0],
    );
    // A label can change later, for example when its font is loaded.
    for width in [580.0, 600.0] {
        app.world_mut()
            .get_mut::<ComputedNode>(strip)
            .expect("strip layout node")
            .content_size
            .x = width;
        app.update();
        assert_eq!(
            app.world()
                .get::<Md3ScrollViewport>(strip)
                .expect("scrollable viewport")
                .content_size
                .x,
            width,
            "the measured content is the scroll extent"
        );
    }

    // A real pointer drag targets the tab slot under the finger; the
    // strip observer must receive it by propagation and walk up to the
    // viewport.
    let slot = tab_items(&mut app)[0].0;
    app.world_mut().trigger(PointerDrag {
        entity: slot,
        pointer: pointer(),
        button: PointerButton::Primary,
        distance: bevy::math::Vec2::new(-120.0, 0.0),
        delta: bevy::math::Vec2::new(-120.0, 0.0),
    });
    app.update();
    assert_eq!(
        app.world()
            .entity(strip)
            .get::<Md3ScrollViewport>()
            .expect("dragged viewport")
            .offset,
        bevy::math::Vec2::new(120.0, 0.0),
        "a horizontal drag pans the strip by the finger travel"
    );
}

/// A tab moves along with the finger that drags the strip, so Bevy still
/// reports a click on release. It must not select the tab; a finger that
/// only trembles within the touch slop must.
#[test]
fn dragging_the_strip_does_not_select_the_tab_under_the_finger() {
    for (travel, selected) in [(-120.0, 0), (-10.0, 1)] {
        let mut app = test_app_with_keyboard();
        let strip = spawn_ui(&mut app, |parent, theme| {
            Md3Tabs::new(["One", "Two", "Three", "Four"])
                .scrollable(true)
                .spawn(parent, theme)
        });
        app.update();
        let slot = tab_items(&mut app)[1].0;
        let mut touch = pointer();
        touch.id = PointerId::Touch(1);

        app.world_mut().trigger(PointerPress {
            entity: slot,
            pointer: touch.clone(),
            button: PointerButton::Primary,
            hit: hit_data(),
            count: 1,
        });
        app.update();
        app.world_mut().trigger(PointerDrag {
            entity: slot,
            pointer: touch.clone(),
            button: PointerButton::Primary,
            distance: bevy::math::Vec2::new(travel, 0.0),
            delta: bevy::math::Vec2::new(travel, 0.0),
        });
        app.update();
        app.world_mut().trigger(PointerClick {
            entity: slot,
            pointer: touch,
            button: PointerButton::Primary,
            hit: hit_data(),
            duration: Duration::from_millis(100),
            count: 1,
        });
        app.update();
        assert_eq!(
            app.world()
                .get::<Md3TabsState>(strip)
                .expect("tabs state")
                .selected_index,
            selected,
            "selection after {travel} dp of travel"
        );
    }
}

#[test]
fn touch_only_hover_paints_no_tab_state_layer() {
    use bevy::app::App;
    use bevy::ecs::entity::EntityHashMap;
    use bevy::picking::backend::HitData;
    use bevy::picking::hover::HoverMap;
    use bevy::picking::pointer::PointerId;
    use bevy_ui_material::core::a11y::Md3FocusRingPolicy;
    use bevy_ui_material::core::interaction::Md3InteractionState;

    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
    });
    app.update();
    let inactive = tab_items(&mut app)[1].0;

    let set_hover_map = |app: &mut App, pointer_id: PointerId| {
        let mut entities = EntityHashMap::default();
        entities.insert(inactive, HitData::new(Entity::PLACEHOLDER, 0.0, None, None));
        let mut hover_map = HoverMap::default();
        hover_map.insert(pointer_id, entities);
        app.world_mut().insert_resource(hover_map);
    };

    // A touch pointer's aggregated hover (the state Bevy leaves behind
    // after the finger lifts, when no `PointerOut` ever arrives) must
    // not paint a hover state layer: Flutter shows no hover for touch.
    set_hover_map(&mut app, PointerId::Touch(3));
    app.world_mut()
        .entity_mut(inactive)
        .insert(PickingInteraction::Hovered);
    app.update();
    app.update();
    assert!(
        !app.world()
            .entity(inactive)
            .get::<Md3InteractionState>()
            .expect("tab interaction state")
            .hovered,
        "touch-only hover does not hover the tab"
    );
    assert_eq!(
        app.world()
            .entity(inactive)
            .get::<BackgroundColor>()
            .expect("tab background")
            .0,
        Color::NONE,
        "no state layer stays painted after a touch"
    );

    // Focus acquired by that tap paints no focused layer either while
    // the pointer-focus policy is active; keyboard focus (policy
    // cleared) paints it again.
    app.world_mut()
        .resource_mut::<bevy::input_focus::InputFocus>()
        .set(inactive, bevy::input_focus::FocusCause::Navigated);
    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = true;
    app.update();
    app.update();
    assert!(
        app.world()
            .entity(inactive)
            .get::<Md3InteractionState>()
            .expect("tab interaction state")
            .focused,
        "the tapped tab holds focus"
    );
    assert_eq!(
        app.world()
            .entity(inactive)
            .get::<BackgroundColor>()
            .expect("tab background")
            .0,
        Color::NONE,
        "pointer-acquired focus paints no focused layer on the tab"
    );
    app.world_mut()
        .resource_mut::<Md3FocusRingPolicy>()
        .pointer_focus = false;
    app.update();
    assert_ne!(
        app.world()
            .entity(inactive)
            .get::<BackgroundColor>()
            .expect("tab background")
            .0,
        Color::NONE,
        "keyboard focus paints the focused layer again"
    );

    // The same aggregated hover from a mouse pointer still paints.
    set_hover_map(&mut app, PointerId::Mouse);
    app.world_mut()
        .entity_mut(inactive)
        .insert(PickingInteraction::Hovered);
    app.update();
    assert!(
        app.world()
            .entity(inactive)
            .get::<Md3InteractionState>()
            .expect("tab interaction state")
            .hovered,
        "mouse hover still hovers the tab"
    );
}

/// The real picking path: a touch pointer entity driven through
/// Bevy's touch input, UI backend hits, press, release, and despawn
/// must leave no hover state layer on the tab it touched.
#[test]
fn real_touch_press_and_release_leaves_no_hover_on_tab() {
    use bevy::app::App;
    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    use bevy::window::WindowEvent;
    use bevy_ui_material::core::interaction::Md3InteractionState;

    let mut app = super::common::test_app_with_ui();
    // No winit plugin headlessly: register the window-event store the
    // picking touch path reads.
    app.add_message::<WindowEvent>();
    app.add_plugins(bevy::picking::input::PointerInputPlugin);
    let window = app
        .world_mut()
        .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow))
        .id();
    // The UI picking backend only hits nodes for a camera whose render
    // target matches the pointer's window.
    app.world_mut().spawn((
        bevy::camera::Camera::default(),
        bevy::camera::RenderTarget::Window(bevy::window::WindowRef::Primary),
        bevy::prelude::UiPickingCamera,
    ));
    // Icon-only tabs: their layout does not depend on text
    // measurement, so the measured centre cannot shift underfoot when
    // an async font load lands late (feature-unified test builds).
    spawn_ui(&mut app, |parent, theme| {
        use bevy_ui_material::components::navigation::destinations::Md3TabSpec;
        use bevy_ui_material::core::assets::Md3IconId;
        Md3Tabs::from_specs([
            Md3TabSpec::icon(Md3IconId::Home),
            Md3TabSpec::icon(Md3IconId::Star),
            Md3TabSpec::icon(Md3IconId::Settings),
        ])
        .spawn(parent, theme)
    });
    let inactive = tab_items(&mut app)[1].0;
    // Let the real layout settle: text measurement can move the tab
    // over the first frames (more under parallel test load), so wait
    // until its rect stops changing before touching it.
    let rect_of = |app: &App| {
        let world = app.world();
        let computed = world.get::<ComputedNode>(inactive).expect("tab laid out");
        let size = computed.size() * computed.inverse_scale_factor();
        let centre = world
            .get::<UiGlobalTransform>(inactive)
            .expect("tab global transform")
            .to_scale_angle_translation()
            .2
            * computed.inverse_scale_factor();
        (centre, size)
    };
    let (mut centre, mut size) = rect_of(&app);
    for _ in 0..30 {
        app.update();
        let next = rect_of(&app);
        if next == (centre, size) && size.x > 0.0 {
            break;
        }
        (centre, size) = next;
    }
    assert!(
        size.x > 0.0 && size.y > 0.0,
        "tab has a laid-out size {size:?}"
    );

    let touch = |app: &mut App, phase: TouchPhase| {
        app.world_mut()
            .resource_mut::<bevy::ecs::message::Messages<WindowEvent>>()
            .write(WindowEvent::TouchInput(TouchInput {
                phase,
                position: centre,
                window,
                force: None,
                id: 42,
            }));
    };

    touch(&mut app, TouchPhase::Started);
    app.update();
    app.update();
    assert_eq!(
        app.world().entity(inactive).get::<PickingInteraction>(),
        Some(&PickingInteraction::Pressed),
        "the touch press reaches the tab through the picking backend"
    );

    // Finger up: Bevy despawns the touch pointer without a
    // `PointerOut`; no hover may survive on the tab.
    touch(&mut app, TouchPhase::Ended);
    for _ in 0..3 {
        app.update();
    }
    assert!(
        !app.world()
            .entity(inactive)
            .get::<Md3InteractionState>()
            .is_some_and(|state| state.hovered || state.pressed),
        "no hover or press survives the touch release"
    );
    assert_eq!(
        app.world()
            .entity(inactive)
            .get::<BackgroundColor>()
            .expect("tab background")
            .0,
        Color::NONE,
        "no state layer stays painted after the real touch"
    );
}

#[test]
fn tab_hover_paints_the_primary_or_on_surface_state_layer_without_a_border() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["Overview", "Projects", "Planning"]).spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let selected = items[0].0;
    let inactive = items[1].0;

    // Flutter's `_TabBarDefaultsM3.overlayColor` paints an 8 % `onSurface`
    // hover layer on inactive tabs; the tab area is the full tab rect and has
    // no border of its own.
    app.world_mut()
        .entity_mut(inactive)
        .insert(PickingInteraction::Hovered);
    app.update();
    assert_eq!(
        app.world()
            .entity(inactive)
            .get::<BackgroundColor>()
            .expect("inactive hover layer")
            .0,
        scheme.on_surface.with_alpha(0.08),
        "inactive tabs hover with 8 % onSurface"
    );
    assert_eq!(
        app.world()
            .entity(inactive)
            .get::<Node>()
            .expect("tab node")
            .border,
        UiRect::ZERO,
        "the hover layer does not add a border"
    );
    assert!(
        app.world()
            .entity(inactive)
            .get::<bevy::ui::Outline>()
            .is_none(),
        "hovering does not paint an outline"
    );

    // The active tab hovers with 8 % `primary` instead.
    app.world_mut()
        .entity_mut(selected)
        .insert(PickingInteraction::Hovered);
    app.update();
    assert_eq!(
        app.world()
            .entity(selected)
            .get::<BackgroundColor>()
            .expect("active hover layer")
            .0,
        scheme.primary.with_alpha(0.08),
        "the active tab hovers with 8 % primary"
    );

    // Leaving the tabs clears the layer again.
    app.world_mut()
        .entity_mut(inactive)
        .insert(PickingInteraction::None);
    app.world_mut()
        .entity_mut(selected)
        .insert(PickingInteraction::None);
    app.update();
    assert_eq!(
        app.world()
            .entity(inactive)
            .get::<BackgroundColor>()
            .expect("cleared inactive layer")
            .0,
        Color::NONE
    );
    assert_eq!(
        app.world()
            .entity(selected)
            .get::<BackgroundColor>()
            .expect("cleared active layer")
            .0,
        Color::NONE
    );
}

#[test]
fn tabs_label_color_overrides_and_secondary_hover_match_flutter() {
    let mut app = test_app_with_keyboard();
    let scheme = app.world().resource::<Md3Theme>().color_scheme();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"])
            .variant(Md3TabsVariant::Secondary)
            .label_color(SemanticToken::Primary)
            .unselected_label_color(SemanticToken::Tertiary)
            .spawn(parent, theme)
    });
    settle(&mut app);

    let a = text_entity(&mut app, "A");
    let b = text_entity(&mut app, "B");
    assert_eq!(
        app.world()
            .entity(a)
            .get::<ThemeTextColor>()
            .expect("selected label token")
            .0,
        SemanticToken::Primary
    );
    assert_eq!(
        app.world()
            .entity(b)
            .get::<ThemeTextColor>()
            .expect("unselected label token")
            .0,
        SemanticToken::Tertiary
    );

    // The secondary TabBar resolves every overlay to `onSurface`; the primary
    // TabBar uses `primary` on the selected tab.
    let items = tab_items(&mut app);
    app.world_mut()
        .entity_mut(items[0].0)
        .insert(PickingInteraction::Hovered);
    app.update();
    assert_eq!(
        app.world()
            .entity(items[0].0)
            .get::<BackgroundColor>()
            .expect("selected secondary hover")
            .0,
        scheme.on_surface.with_alpha(0.08)
    );
    app.world_mut()
        .entity_mut(items[1].0)
        .insert(PickingInteraction::Hovered);
    app.update();
    assert_eq!(
        app.world()
            .entity(items[1].0)
            .get::<BackgroundColor>()
            .expect("inactive secondary hover")
            .0,
        scheme.on_surface.with_alpha(0.08)
    );
}

#[test]
fn programmatic_tabs_state_replacement_syncs_the_indicator() {
    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["A", "B", "C"]).spawn(parent, theme)
    });
    app.update();
    let items = tab_items(&mut app);
    let indicators: Vec<Entity> = items
        .iter()
        .map(|(entity, _)| indicator_of(&app, *entity).expect("tab indicator"))
        .collect();

    // No observer runs for a bare component replacement; the advance system
    // detects it against `Md3TabsVisualSync` and repaints.
    app.world_mut().entity_mut(tabs).insert(Md3TabsState {
        variant: Md3TabsVariant::Primary,
        scrollable: false,
        selected_index: 2,
        count: None,
        fractional_value: None,
    });
    app.update();

    assert!(
        app.world()
            .entity(items[2].0)
            .get::<Md3Selected>()
            .is_some(),
        "the replaced state selects the new tab visually"
    );
    assert_eq!(
        app.world().entity(tabs).get::<SelectedTab>(),
        Some(&SelectedTab(Some(items[2].0)))
    );
    // Bounded capture of the from-rect over zero-dt frames (the advance
    // system installs the slide geometry over the first frames after the
    // replacement, not necessarily in the replacement frame itself).
    let mut start = None;
    for _ in 0..3 {
        app.update();
        start = indicator_left_px(&app, indicators[2]);
        if start.is_some() {
            break;
        }
    }
    let start = start.expect("programmatic slide starts in pixels");
    assert!(
        start < 0.0,
        "the from-rect starts left of the incoming tab, got {start}"
    );
    assert_eq!(
        app.world()
            .entity(indicators[0])
            .get::<BackgroundColor>()
            .expect("old indicator")
            .0,
        Color::NONE
    );

    tick(&mut app, Duration::from_millis(150));
    let mid = indicator_left_px(&app, indicators[2]).expect("sliding bar");
    assert!(
        mid > start && mid > start * 0.5,
        "the programmatic slide eases past halfway, start {start} mid {mid}"
    );
    // Bounded settle: tick until the indicator reaches its exact endpoint,
    // recording the pixel positions on the way. `indicator_left_px` reads
    // `None` once the slide settles onto the percentage endpoint, so
    // leaving the loop through that branch is the settle signal.
    let mut positions = vec![start, mid];
    let mut settled = false;
    for _ in 0..10 {
        tick(&mut app, Duration::from_millis(100));
        if let Some(position) = indicator_left_px(&app, indicators[2]) {
            positions.push(position);
        } else {
            settled = true;
            break;
        }
    }
    assert!(
        settled,
        "the programmatic slide settles on its endpoint within the bounded ticks, got {positions:?}"
    );
    assert!(
        positions.windows(2).all(|pair| pair[1] > pair[0]),
        "the programmatic slide moves monotonically toward the incoming tab, got {positions:?}"
    );
    assert_eq!(
        app.world()
            .entity(indicators[2])
            .get::<Node>()
            .expect("settled indicator")
            .left,
        Val::Percent(50.0)
    );
}

/// Flutter merges each tab's text with the localization `tabLabel`
/// (`Tab $index of $count`, `material_localizations.dart:1172`): labelled
/// tabs read `Overview Tab 1 of 3`, icon-only tabs read `Tab 2 of 3` (the
/// icon name never contributes).
#[test]
fn tabs_accessible_names_carry_flutters_position_suffix() {
    use bevy_ui_material::Md3IconId;
    use bevy_ui_material::components::navigation::destinations::{Md3TabItem, Md3TabSpec};
    use bevy_ui_material::core::a11y::Md3A11yMeta;

    let mut app = test_app_with_keyboard();
    spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::from_specs([
            Md3TabSpec::label("Overview"),
            Md3TabSpec::icon(Md3IconId::Home),
            Md3TabSpec::icon_label(Md3IconId::Star, "Widgets"),
        ])
        .spawn(parent, theme)
    });
    app.update();

    let expected = ["Overview Tab 1 of 3", "Tab 2 of 3", "Widgets Tab 3 of 3"];
    for ((entity, _index), want) in tab_items(&mut app).iter().zip(expected) {
        let item = app
            .world()
            .entity(*entity)
            .get::<Md3TabItem>()
            .expect("tab item");
        assert_eq!(item.label, want);
        // The accessibility meta rides the shrink-wrapped content child
        // (Flutter's tab semantics), not the slot entity.
        let content = app
            .world()
            .entity(*entity)
            .get::<bevy::ecs::hierarchy::Children>()
            .expect("tab slot children")
            .iter()
            .copied()
            .find(|child| {
                app.world()
                    .entity(*child)
                    .get::<Md3A11yMeta>()
                    .is_some_and(|meta| meta.label.as_deref() == Some(want))
            })
            .expect("tab content child");
        let meta = app
            .world()
            .entity(content)
            .get::<Md3A11yMeta>()
            .expect("tab a11y meta");
        assert_eq!(meta.label.as_deref(), Some(want));
    }
}

/// Smoke: `md_tabs` spawns the tabs root state with one item per label.
#[test]
fn md_tabs_wrapper_spawns_root_state() {
    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        bevy_ui_material::components::navigation::md_tabs(parent, theme, ["One", "Two"])
    });
    app.update();
    let state = *app
        .world()
        .entity(tabs)
        .get::<Md3TabsState>()
        .expect("md_tabs root state");
    assert_eq!(state.selected_index, 0);
    assert_eq!(tab_items(&mut app).len(), 2);
    assert_eq!(
        app.world().entity(tabs).get::<SelectedTab>().map(|s| s.0),
        Some(Some(tab_items(&mut app)[0].0))
    );
}

/// Regression (Bug 16): `select()` past the end clamps to the last valid
/// index instead of storing an out-of-range selection no surface can
/// paint. The builder records the item count on the spawned state.
#[test]
fn tabs_select_past_the_end_clamps_to_the_last_tab() {
    let mut app = test_app_with_keyboard();
    let tabs = spawn_ui(&mut app, |parent, theme| {
        Md3Tabs::new(["One", "Two", "Three"]).spawn(parent, theme)
    });
    settle(&mut app);

    let mut state = app
        .world_mut()
        .get_mut::<Md3TabsState>(tabs)
        .expect("tabs state");
    let changed = state.select(99);
    assert!(changed, "clamping to the last tab is a real change");
    assert_eq!(
        state.selected_index, 2,
        "select(99) on a 3-tab strip lands on the last tab"
    );
    assert!(
        !state.select(99),
        "re-selecting past the end stays on the clamped tab"
    );

    // The shared navigation state clamps the same way.
    let mut nav = Md3NavigationState::new(0).with_count(3);
    assert!(nav.select(42));
    assert_eq!(nav.selected_index, 2);
    assert!(!nav.select(42));
}

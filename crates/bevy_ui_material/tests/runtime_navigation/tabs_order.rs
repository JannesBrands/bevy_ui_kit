//! Issue #372 review: Tab gather order around strips and
//! post-drag pressed state (split from `tabs_keyboard.rs` for the
//! LOC limit; helpers shared with that module).

use super::common::{
    pin_standard_density_theme, spawn_ui, tab_items, test_app_with_keyboard, tick,
};
use super::helpers::fabricate;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::prelude::Node;
use bevy::ui::Val;

use bevy_ui_material::components::navigation::Md3Tabs;
use bevy_ui_material::core::layout::Md3ScrollViewport;
use bevy_ui_material::foundations::theme::Md3Theme;
use std::time::Duration;

/// Full windowed app for the real-`KeyboardInput` traversal tests
/// (#350): input, dispatch, picking and UI plugins plus a primary
/// window spawned before `finish()` (so the startup observers
/// attach), so keys flow through `InputPlugin` and the
/// focused-input dispatch on the window entity, exactly like the
/// parity driver writes them.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared between the sibling tabs test modules"
)]
pub(super) fn full_window_app() -> (App, Entity) {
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
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared between the sibling tabs test modules"
)]
pub(super) fn tap_key(app: &mut App, window: Entity, key_code: KeyCode) {
    key_transition(app, window, key_code, ButtonState::Pressed);
    key_transition(app, window, key_code, ButtonState::Released);
    app.update();
    app.update();
}

/// `Tab` tap, optionally with `Shift` held across the press.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared between the sibling tabs test modules"
)]
pub(super) fn tap_tab(app: &mut App, window: Entity, shift: bool) {
    if shift {
        key_transition(app, window, KeyCode::ShiftLeft, ButtonState::Pressed);
    }
    tap_key(app, window, KeyCode::Tab);
    if shift {
        key_transition(app, window, KeyCode::ShiftLeft, ButtonState::Released);
    }
}

/// Issue #372 review: tab stops gather in tree order at
/// `TabIndex(0)` — a strip between two plain stops and a second
/// strip must not interleave with the app's other stops in either
/// direction (per-tab indices sorted the whole group by index and
/// broke exactly this).
#[test]
fn tab_order_interleaves_strips_with_surrounding_stops() {
    use bevy::input_focus::tab_navigation::TabIndex;
    use bevy_ui_material::components::navigation::destinations::Md3TabItem;
    use bevy_ui_material::foundations::theme::LayoutDirection;

    for (rtl, scrollable) in [(false, false), (false, true), (true, false), (true, true)] {
        let (mut app, window) = full_window_app();
        if rtl {
            app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
        }
        let theme = app.world().resource::<Md3Theme>().clone();
        let mut before = Entity::PLACEHOLDER;
        let mut mid = Entity::PLACEHOLDER;
        let root = {
            let mut commands = app.world_mut().commands();
            let root = commands
                .spawn(Node {
                    width: Val::Px(360.0),
                    height: Val::Px(200.0),
                    flex_direction: bevy::ui::FlexDirection::Column,
                    ..Default::default()
                })
                .id();
            commands.entity(root).with_children(|root| {
                let plain = |root: &mut bevy::ecs::hierarchy::ChildSpawnerCommands<'_>| {
                    root.spawn((
                        TabIndex(0),
                        Node {
                            width: Val::Px(24.0),
                            height: Val::Px(24.0),
                            ..Default::default()
                        },
                    ))
                    .id()
                };
                before = plain(root);
                let mut first = Md3Tabs::new(["One", "Two", "Three"]);
                if scrollable {
                    first = first.scrollable(true);
                }
                first.spawn(root, &theme);
                mid = plain(root);
                Md3Tabs::new(["Alpha", "Beta"]).spawn(root, &theme);
            });
            root
        };
        app.world_mut().flush();
        for _ in 0..5 {
            app.update();
        }
        let tab_of = |app: &mut App, label: &str| {
            let mut cur = super::common::find_text(app, root, label).expect("label text");
            loop {
                let parent = app
                    .world()
                    .entity(cur)
                    .get::<bevy::ecs::hierarchy::ChildOf>()
                    .map(bevy::ecs::hierarchy::ChildOf::parent)
                    .expect("ancestor chain");
                if app.world().entity(parent).contains::<Md3TabItem>() {
                    return parent;
                }
                cur = parent;
            }
        };
        let expected = [
            before,
            tab_of(&mut app, "One"),
            tab_of(&mut app, "Two"),
            tab_of(&mut app, "Three"),
            mid,
            tab_of(&mut app, "Alpha"),
            tab_of(&mut app, "Beta"),
        ];
        let focused = |app: &App| app.world().resource::<InputFocus>().get();

        for (step, want) in expected.iter().enumerate() {
            tap_tab(&mut app, window, false);
            assert_eq!(
                focused(&app),
                Some(*want),
                "rtl={rtl} scrollable={scrollable}: Tab {step} visits stops in reading order"
            );
        }
        tap_tab(&mut app, window, false);
        assert_eq!(
            focused(&app),
            Some(before),
            "rtl={rtl} scrollable={scrollable}: Tab wraps to the first stop"
        );
        tap_tab(&mut app, window, true);
        assert_eq!(
            focused(&app),
            Some(expected[6]),
            "rtl={rtl} scrollable={scrollable}: Shift+Tab wraps back to the last stop"
        );
        tap_tab(&mut app, window, true);
        assert_eq!(
            focused(&app),
            Some(expected[5]),
            "rtl={rtl} scrollable={scrollable}: Shift+Tab steps back through the second strip"
        );
    }
}

/// Issue #372 review: a drag against the start edge (no scrolling)
/// must still cancel the press — after release no slot keeps a
/// pressed/hover wash. Exercised toward the edge in both reading
/// directions (RTL: drag left at the start; LTR: drag right).
#[test]
fn edge_drag_leaves_no_pressed_state() {
    use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerPress};
    use bevy::picking::pointer::{PointerButton, PointerId};
    use bevy_ui_material::Md3RippleState;
    use bevy_ui_material::effects::ripple::Md3RipplePhase;
    use bevy_ui_material::foundations::theme::LayoutDirection;

    for rtl in [false, true] {
        let mut app = test_app_with_keyboard();
        if rtl {
            app.world_mut().resource_mut::<Md3Theme>().direction = LayoutDirection::Rtl;
        }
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

        app.world_mut().trigger(PointerPress {
            entity: slot,
            pointer: touch.clone(),
            button: PointerButton::Primary,
            hit: super::common::hit_data(),
            count: 1,
        });
        app.update();
        // Toward the start edge: RTL start is the right (drag left,
        // negative delta), LTR start is the left (drag right).
        let sign = if rtl { -1.0 } else { 1.0 };
        for (distance, delta) in [(60.0, 60.0), (120.0, 60.0)] {
            app.world_mut().trigger(PointerDrag {
                entity: slot,
                pointer: touch.clone(),
                button: PointerButton::Primary,
                distance: bevy::math::Vec2::new(sign * distance, 0.0),
                delta: bevy::math::Vec2::new(sign * delta, 0.0),
            });
            app.update();
        }
        app.world_mut().trigger(PointerDragEnd {
            entity: slot,
            pointer: touch,
            button: PointerButton::Primary,
            distance: bevy::math::Vec2::new(sign * 120.0, 0.0),
        });
        tick(&mut app, Duration::from_millis(1000));
        tick(&mut app, Duration::from_millis(1000));

        for (entity, _) in tab_items(&mut app) {
            let ripple = app
                .world()
                .entity(entity)
                .get::<Md3RippleState>()
                .expect("tab ripple");
            assert_eq!(
                ripple.phase,
                Md3RipplePhase::Idle,
                "rtl={rtl}: no pressed ripple remains after the edge drag"
            );
            assert_eq!(
                ripple.state_alpha, 0.0,
                "rtl={rtl}: no pressed state layer remains after the edge drag"
            );
        }
    }
}

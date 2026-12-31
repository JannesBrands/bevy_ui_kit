//! Deterministic runtime interaction tests for the Material Design 3 *action*
//! widgets: [`Md3CommonButton`] (all five variants), [`Md3IconButton`],
//! [`Md3ButtonGroup`], [`Md3SplitButton`], [`Md3SegmentedButton`], [`Md3Fab`],
//! [`Md3ExtendedFab`], and [`Md3FabMenu`].
//!
//! The suite runs on `MinimalPlugins` plus [`Md3Plugin`] without a renderer,
//! window, or asset server. Pointer input follows the production path:
//! `bevy_picking`'s `PickingInteraction` is mirrored into the backend-neutral
//! [`Md3InteractionState`] by `sync_bevy_ui_interaction_system`, while
//! `bevy_ui_widgets`' button observers turn
//! `PointerPress → PointerClick → PointerRelease` into the `Pressed` marker
//! plus an `Activate` event. Effects are driven by the real `Update` systems
//! of the crate.
//!
//! Time never comes from the wall clock: the app installs
//! `TimeUpdateStrategy::ManualDuration(Duration::ZERO)` and [`tick`] advances
//! exactly one fixed step per frame, so ripple assertions are frame-step based
//! and repeatable in any test order.
//!
//! The suite also covers the interaction bridges that need per-frame time: a
//! held pointer drives [`Md3TouchGestureState`] and raises `Md3LongPress`, hover
//! raises `ThemeElevation` via `Md3BaseElevation`, and the state layer fades
//! through `Md3StateLayerFade` (50 ms hover/focus, 200 ms pressed).

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::default_trait_access,
    clippy::expect_used,
    clippy::panic,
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
use common::{
    click_pointer, current_theme, hit_data, observe_activate, observe_toggled, painted_of, pointer,
    pointer_at, press_pointer,
};

use bevy::app::App;
use bevy::ecs::entity::Entity;

use bevy::picking::events::{PointerMove, PointerRelease};
use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{Color, Node, Text, Val, Vec2};

use bevy::ui::{BackgroundColor, BoxShadow};

use bevy_ui_material::components::actions::{Md3ButtonVariant, Md3CommonButton};

/// Mirrors `bevy_picking` hovering, optionally triggering the pointer pipeline.
///
/// `sync_bevy_ui_interaction_system` buckets `Hovered` into
/// `Md3InteractionState::hovered`.
fn hover(app: &mut App, entity: Entity, hovered: bool) {
    let state = if hovered {
        PickingInteraction::Hovered
    } else {
        PickingInteraction::None
    };
    app.world_mut().entity_mut(entity).insert(state);
    app.update();
}

/// Releases the pointer while it keeps hovering the widget.
fn release_pointer(app: &mut App, entity: Entity) {
    app.world_mut()
        .entity_mut(entity)
        .insert(PickingInteraction::Hovered);
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
}

/// Moves the held pointer to `position` while keeping the press alive.
fn move_pointer(app: &mut App, entity: Entity, position: Vec2) {
    let delta = position - Vec2::new(8.0, 8.0);
    app.world_mut().trigger(PointerMove {
        entity,
        pointer: pointer_at(position),
        hit: hit_data(),
        delta,
    });
    app.update();
}

/// Reads the spot layer's vertical offset in pixels (the second,
/// projected layer of `drawShadow`; the centred ambient layer above
/// it always sits at y=0).
///
/// The elevation shadow paints on the action's painted inner surface
/// (md-buttons WP-2), not on the pickable footprint root.
fn shadow_y(app: &App, entity: Entity) -> f32 {
    let shadow = app
        .world()
        .entity(painted_of(app, entity))
        .get::<BoxShadow>()
        .expect("box shadow");
    let Val::Px(offset) = shadow.0[1].y_offset else {
        panic!("shadow offset is not in pixels");
    };
    offset
}

/// Spawns a filled common button with a label under `parent`.
fn filled_button(app: &mut App, parent: Entity, label: &str) -> Entity {
    let theme = current_theme(app);
    let mut commands = app.world_mut().commands();
    Md3CommonButton::new(label)
        .variant(Md3ButtonVariant::Filled)
        .spawn(&mut commands, parent, &theme)
}

/// Returns the top-left corner radius of a button's painted surface.
fn top_left_radius(app: &App, entity: Entity) -> Val {
    common::node(app, entity).border_radius.top_left.x
}

/// Returns the resolved background colour of an action's painted surface.
fn background_color(app: &App, entity: Entity) -> Color {
    app.world()
        .entity(painted_of(app, entity))
        .get::<BackgroundColor>()
        .expect("background colour")
        .0
}

/// Spawns a standalone custom content entity.
fn custom_child(app: &mut App) -> Entity {
    app.world_mut()
        .spawn((Text::new("Custom"), Node::default()))
        .id()
}

#[path = "runtime_actions/button_styles.rs"]
mod button_styles;
#[path = "runtime_actions/common_buttons.rs"]
mod common_buttons;
#[path = "runtime_actions/fabs.rs"]
mod fabs;
#[path = "runtime_actions/focus_keyboard_and_motion.rs"]
mod focus_keyboard_and_motion;
#[path = "runtime_actions/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "runtime_actions/hover_and_ripple.rs"]
mod hover_and_ripple;
#[path = "runtime_actions/icon_buttons.rs"]
mod icon_buttons;
#[path = "runtime_actions/keyboard_press.rs"]
mod keyboard_press;
#[path = "runtime_actions/segmented_and_groups.rs"]
mod segmented_and_groups;
#[path = "runtime_actions/segmented_density_rtl.rs"]
mod segmented_density_rtl;
#[path = "runtime_actions/toggle_buttons.rs"]
mod toggle_buttons;
#[path = "runtime_actions/wp1_sync.rs"]
mod wp1_sync;
#[path = "runtime_actions/wp25_feedback_markers.rs"]
mod wp25_feedback_markers;
#[path = "runtime_actions/wp28.rs"]
mod wp28;
#[path = "runtime_actions/wp29.rs"]
mod wp29;
#[path = "runtime_actions/wp2_footprint.rs"]
mod wp2_footprint;
#[path = "runtime_actions/wp30.rs"]
mod wp30;
#[path = "runtime_actions/wp4_tap_target_density.rs"]
mod wp4_tap_target_density;
#[path = "runtime_actions/wp6_per_state_tints.rs"]
mod wp6_per_state_tints;
#[path = "runtime_actions/wp8_segmented.rs"]
mod wp8_segmented;

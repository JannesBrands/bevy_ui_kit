//! Deterministic runtime interaction tests for the Material Design 3
//! *containment* components: [`Md3Dialog`] (+ [`Md3ModalScrim`]),
//! [`Md3BottomSheet`], [`Md3SideSheet`], [`Md3Carousel`], [`Md3Card`],
//! [`Md3Divider`], [`Md3List`]/[`Md3ListItem`], [`Md3SwipeToDismiss`], and
//! [`Md3SheetDragHandle`].
//!
//! The suite runs on `MinimalPlugins` plus [`Md3Plugin`] without a renderer,
//! window, asset server, or picking backend. Input is injected through the
//! production paths the crate exposes:
//!
//! * the semantic entity events (`Activate`, `RequestClose`, `Md3Dismissed`),
//! * the stock `bevy_ui_widgets` pointer pipeline
//!   (`PointerPress` → `PointerClick` → `PointerRelease`), and
//! * the propagating picking drag events
//!   (`PointerDragStart` → `PointerDrag` → `PointerDragEnd`).
//!
//! Time never comes from the wall clock. The animation tests install
//! `TimeUpdateStrategy::ManualDuration`, so every `app.update()` advances the
//! clock by an exact step. The containment transitions use the crate's
//! already-registered `step_animated_primitives_system`, which honors
//! `UiMotionConfig::reduced_motion`.
//!
//! Every expectation is annotated with its source: the Material Design 3
//! specification (`https://m3.material.io/components`), the Flutter SDK file,
//! or the crate/`bevy_ui_widgets` API.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::assert_is_empty,
    clippy::cast_precision_loss,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::panic,
    clippy::suboptimal_flops,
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
use common::shared::settle_frames;
use common::{click_pointer, observe_activate, observe_dismissed, press_pointer};

use bevy::app::App;
use bevy::camera::visibility::Visibility;
use std::sync::{Arc, Mutex};

use bevy::color::Alpha;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;

use bevy::prelude::{Node, Vec2};
use bevy::ui::{BackgroundColor, Display, UiTransform, Val};

use bevy_ui_foundation::UiOpacity;

use bevy_ui_material::core::events::DismissReason;

/// Returns the `Display` mode of an entity's UI node.
fn display_of(app: &App, entity: Entity) -> Display {
    app.world()
        .get::<Node>(entity)
        .expect("entity has a UI node")
        .display
}

/// Returns the `Visibility` guard of an entity's UI node.
fn visibility_of(app: &App, entity: Entity) -> Visibility {
    *app.world()
        .get::<Visibility>(entity)
        .expect("entity has a visibility guard")
}

/// Returns the alpha channel of an entity's background colour.
fn background_alpha(app: &App, entity: Entity) -> f32 {
    app.world()
        .get::<BackgroundColor>(entity)
        .expect("background colour")
        .0
        .alpha()
}

/// Advances frames until `entity` collapses to `Display::None`.
///
/// Returns `true` when the entity collapsed within `max_frames`.
fn advance_until_hidden(app: &mut App, entity: Entity, max_frames: usize) -> bool {
    for _ in 0..max_frames {
        app.update();
        if display_of(app, entity) == Display::None {
            return true;
        }
    }
    false
}

/// Returns the local opacity of an entity.
fn ui_opacity(app: &App, entity: Entity) -> f32 {
    app.world()
        .get::<UiOpacity>(entity)
        .expect("entity opacity")
        .0
}

/// Returns the `UiTransform` translation of an entity in percent units
/// (a pixel value is returned as-is; settled sheets read 0 either way).
fn translation_percent(app: &App, entity: Entity) -> Vec2 {
    let translation = app
        .world()
        .get::<UiTransform>(entity)
        .expect("entity transform")
        .translation;
    let percent = |value: Val| match value {
        Val::Percent(percent) => percent,
        Val::Px(px) => px,
        other => panic!("expected percent/px translation, got {other:?}"),
    };
    Vec2::new(percent(translation.x), percent(translation.y))
}

/// Reads the dismissal log.
fn dismiss_log(log: &Arc<Mutex<Vec<DismissReason>>>) -> Vec<DismissReason> {
    log.lock().expect("dismiss log").clone()
}

/// Collects `root` and all of its descendants in breadth-first order.
fn subtree(app: &App, root: Entity) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut queue = std::collections::VecDeque::from([root]);
    while let Some(entity) = queue.pop_front() {
        out.push(entity);
        if let Some(children) = app.world().get::<Children>(entity) {
            queue.extend(children.iter().copied());
        }
    }
    out
}

#[path = "runtime_containment/adaptive_wp29.rs"]
mod adaptive_wp29;
#[path = "runtime_containment/cards_and_dividers.rs"]
mod cards_and_dividers;
#[path = "runtime_containment/carousel.rs"]
mod carousel;
#[path = "runtime_containment/carousel_drag_start.rs"]
mod carousel_drag_start;
#[path = "runtime_containment/carousel_wp21_2.rs"]
mod carousel_wp21_2;
#[path = "runtime_containment/carousel_wp28_1.rs"]
mod carousel_wp28_1;
#[path = "runtime_containment/data_tables.rs"]
mod data_tables;
#[path = "runtime_containment/dialogs.rs"]
mod dialogs;
#[path = "runtime_containment/dialogs_wp3.rs"]
mod dialogs_wp3;
#[path = "runtime_containment/expansion_paint.rs"]
mod expansion_paint;
#[path = "runtime_containment/expansion_tiles.rs"]
mod expansion_tiles;
#[path = "runtime_containment/expansion_wp21.rs"]
mod expansion_wp21;
#[path = "runtime_containment/expansion_wp31.rs"]
mod expansion_wp31;
#[path = "runtime_containment/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "runtime_containment/lists.rs"]
mod lists;
#[path = "runtime_containment/md_nav_wp6.rs"]
mod md_nav_wp6;
#[path = "runtime_containment/sheet_animation.rs"]
mod sheet_animation;
#[path = "runtime_containment/sheet_drag_handle.rs"]
mod sheet_drag_handle;
#[path = "runtime_containment/sheet_gesture_thresholds.rs"]
mod sheet_gesture_thresholds;
#[path = "runtime_containment/sheet_reopen.rs"]
mod sheet_reopen;
#[path = "runtime_containment/sheet_scrim_dismissal.rs"]
mod sheet_scrim_dismissal;
#[path = "runtime_containment/sheets_fade_and_child_drag.rs"]
mod sheets_fade_and_child_drag;
#[path = "runtime_containment/stepper_wp31.rs"]
mod stepper_wp31;
#[path = "runtime_containment/steppers.rs"]
mod steppers;
#[path = "runtime_containment/steppers_paint.rs"]
mod steppers_paint;
#[path = "runtime_containment/steppers_wp25.rs"]
mod steppers_wp25;
#[path = "runtime_containment/steppers_wp29.rs"]
mod steppers_wp29;
#[path = "runtime_containment/surfaces_wp26.rs"]
mod surfaces_wp26;
#[path = "runtime_containment/surfaces_wp27.rs"]
mod surfaces_wp27;
#[path = "runtime_containment/surfaces_wp27_2.rs"]
mod surfaces_wp27_2;
#[path = "runtime_containment/surfaces_wp27_3.rs"]
mod surfaces_wp27_3;
#[path = "runtime_containment/surfaces_wp28_2.rs"]
mod surfaces_wp28_2;
#[path = "runtime_containment/surfaces_wp29_1.rs"]
mod surfaces_wp29_1;
#[path = "runtime_containment/surfaces_wp30_1.rs"]
mod surfaces_wp30_1;
#[path = "runtime_containment/wp29_1_layout_spec_guard.rs"]
mod wp29_1_layout_spec_guard;

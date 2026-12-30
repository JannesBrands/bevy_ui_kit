//! Deterministic runtime interaction tests for the Material Design 3 *selection*
//! components: [`Md3Checkbox`], [`Md3Switch`], [`Md3RadioButton`]/
//! [`Md3RadioGroupState`], [`Md3Chip`], [`Md3Slider`], [`Md3Menu`],
//! [`Md3DatePicker`], and [`Md3TimePicker`].
//!
//! The suite runs on `MinimalPlugins` plus [`Md3Plugin`], without a renderer,
//! window, or asset server. Two activation paths are exercised:
//!
//! * the semantic [`Activate`] entity event, and
//! * the native `bevy_ui_widgets` value pipeline
//!   (`ValueChange<bool>` / `ValueChange<f32>` / `ValueChange<Entity>`) that a
//!   real pointer click, keyboard press, or slider drag emits (the checkbox,
//!   radio, and slider observers of `bevy_ui_widgets`).
//!
//! Pointer input follows the stock button pipeline: `PointerPress` inserts
//! `Pressed`, `PointerClick` emits `Activate`, `PointerRelease` clears
//! `Pressed`. Hover/press flags are mirrored into [`Md3InteractionState`] by
//! `sync_bevy_ui_interaction_system`.
//!
//! Time never comes from the wall clock: the app installs
//! `TimeUpdateStrategy::ManualDuration` and [`tick`] advances exactly one fixed
//! step, so animation assertions are frame-step based and repeatable in any
//! test order. A real pointer *drag* needs `UiPlugin` layout
//! (`ComputedNode`/`UiGlobalTransform` in the slider drag observers), which
//! this headless bundle does not install; slider drags are therefore
//! reproduced through the exact `ValueChange` stream the drag observers emit.
//! The time dial needs absolute pointer geometry instead, so its tests install
//! a fake 256×256 `ComputedNode`/`UiGlobalTransform` on the dial and drive real
//! `PointerClick`/`PointerDrag`/`PointerDragEnd` events. One suite case
//! (`slider_animation::slider_pointer_press_at_computed_position_with_real_layout`)
//! runs on the real-`UiPlugin` harness (`common::test_app_with_ui`) and drives
//! the slider from its Taffy-computed geometry instead.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::assert_is_empty,
    clippy::bool_assert_comparison,
    clippy::expect_used,
    clippy::ignored_unit_patterns,
    clippy::items_after_statements,
    clippy::let_unit_value,
    clippy::manual_midpoint,
    clippy::panic,
    clippy::redundant_pub_crate,
    clippy::similar_names,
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
use common::{click_pointer, observe_activate, observe_selection, observe_toggled, press_pointer};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy_ui_material::core::a11y::Md3A11yMeta;

/// Glyph the crate renders inside a checked checkbox or chip (the check glyph
/// in the selection toggles).
const CHECK_GLYPH: &str = "\u{E5CA}";

/// Returns every descendant of `root` (excluding `root` itself).
fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let world = app.world();
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(entity) = pending.pop() {
        if let Some(children) = world.get::<Children>(entity) {
            for child in children.iter().copied() {
                found.push(child);
                pending.push(child);
            }
        }
    }
    found
}

/// Returns the descendant of `root` whose accessible label is `label`.
fn labeled_descendant(app: &App, root: Entity, label: &str) -> Entity {
    descendants(app, root)
        .into_iter()
        .find(|entity| {
            app.world()
                .get::<Md3A11yMeta>(*entity)
                .and_then(|meta| meta.label.as_deref())
                == Some(label)
        })
        .unwrap_or_else(|| panic!("no descendant of {root:?} labelled {label:?}"))
}

#[path = "runtime_selection/checkbox_and_switch.rs"]
mod checkbox_and_switch;
#[path = "runtime_selection/chips.rs"]
mod chips;
#[path = "runtime_selection/chips_drawer.rs"]
mod chips_drawer;
#[path = "runtime_selection/date_picker_interactions.rs"]
mod date_picker_interactions;
#[path = "runtime_selection/date_pickers.rs"]
mod date_pickers;
#[path = "runtime_selection/date_year_grid.rs"]
mod date_year_grid;
#[path = "runtime_selection/disabled_toggles_theme.rs"]
mod disabled_toggles_theme;
#[path = "runtime_selection/dropdown_viewport_cap.rs"]
mod dropdown_viewport_cap;
#[path = "runtime_selection/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "runtime_selection/md_inputs_wp1.rs"]
mod md_inputs_wp1;
#[path = "runtime_selection/md_inputs_wp10.rs"]
mod md_inputs_wp10;
#[path = "runtime_selection/md_inputs_wp11.rs"]
mod md_inputs_wp11;
#[path = "runtime_selection/md_inputs_wp11_geometry.rs"]
mod md_inputs_wp11_geometry;
#[path = "runtime_selection/md_inputs_wp13.rs"]
mod md_inputs_wp13;
#[path = "runtime_selection/md_inputs_wp2.rs"]
mod md_inputs_wp2;
#[path = "runtime_selection/md_inputs_wp23_12.rs"]
mod md_inputs_wp23_12;
#[path = "runtime_selection/md_inputs_wp23_14.rs"]
mod md_inputs_wp23_14;
#[path = "runtime_selection/md_inputs_wp26_2.rs"]
mod md_inputs_wp26_2;
#[path = "runtime_selection/md_inputs_wp26_9.rs"]
mod md_inputs_wp26_9;
#[path = "runtime_selection/md_inputs_wp27_1.rs"]
mod md_inputs_wp27_1;
#[path = "runtime_selection/md_inputs_wp3.rs"]
mod md_inputs_wp3;
#[path = "runtime_selection/md_inputs_wp6.rs"]
mod md_inputs_wp6;
#[path = "runtime_selection/md_inputs_wp7.rs"]
mod md_inputs_wp7;
#[path = "runtime_selection/md_inputs_wp8.rs"]
mod md_inputs_wp8;
#[path = "runtime_selection/md_inputs_wp9.rs"]
mod md_inputs_wp9;
#[path = "runtime_selection/md_inputs_wp9_slider.rs"]
mod md_inputs_wp9_slider;
#[path = "runtime_selection/menu_bar_popup.rs"]
mod menu_bar_popup;
#[path = "runtime_selection/menu_dividers.rs"]
mod menu_dividers;
#[path = "runtime_selection/menu_keyboard.rs"]
mod menu_keyboard;
#[path = "runtime_selection/menu_parity.rs"]
mod menu_parity;
#[path = "runtime_selection/menu_parity_dropdown.rs"]
mod menu_parity_dropdown;
#[path = "runtime_selection/menus_and_dropdowns.rs"]
mod menus_and_dropdowns;
#[path = "runtime_selection/modal_pickers.rs"]
mod modal_pickers;
#[path = "runtime_selection/radio.rs"]
mod radio;
#[path = "runtime_selection/selection_transitions.rs"]
mod selection_transitions;
#[path = "runtime_selection/slider_animation.rs"]
mod slider_animation;
#[path = "runtime_selection/slider_idle_writes.rs"]
mod slider_idle_writes;
#[path = "runtime_selection/slider_parity.rs"]
mod slider_parity;
#[path = "runtime_selection/slider_range_thumbs.rs"]
mod slider_range_thumbs;
#[path = "runtime_selection/slider_wp10.rs"]
mod slider_wp10;
#[path = "runtime_selection/sliders.rs"]
mod sliders;
#[path = "runtime_selection/time_picker_day_period.rs"]
mod time_picker_day_period;
#[path = "runtime_selection/time_picker_ui_scale.rs"]
mod time_picker_ui_scale;
#[path = "runtime_selection/time_pickers.rs"]
mod time_pickers;
#[path = "runtime_selection/toggle_parity.rs"]
mod toggle_parity;
#[path = "runtime_selection/touch_hover.rs"]
mod touch_hover;
#[path = "runtime_selection/wp28_1_directional.rs"]
mod wp28_1_directional;
#[path = "runtime_selection/wp28_1_submenu_portal.rs"]
mod wp28_1_submenu_portal;
#[path = "runtime_selection/wp29_1_found_text.rs"]
mod wp29_1_found_text;

//! Shared activation-surface spawn for `GestureDetector` / `InkWell`.
//!
//! Split out of `gesture_core` (WP-6 arena work pushed that file past the
//! 1,000-line limit): this module owns the surface configuration and the
//! observer registration, while `gesture_core` keeps the pointer
//! observers and `GestureState`.
//!
//! The surface spawns no native `bevy_ui_widgets::Button` (WP-22-2/F-02):
//! upstream `Button` observers stop event propagation to ancestors on
//! press/release/click, which starved an outer gesture surface of the
//! press before its recognizers could even arm.
//!
//! The effects downstream layers actually consumed from `Button` are
//! reproduced by the `on_surface_*` observers below:
//!
//! - the `Pressed` marker Md3 ripple/highlight observers listen for via
//!   `Add<Pressed>`,
//! - `Activate` from a primary click or Enter/Space.
//!
//! None of those observers calls `propagate(false)`: propagation control
//! stays with the gesture arena alone (the eager-press stop in
//! `on_gesture_pointer_press` and the double-tap drag hold in
//! `on_gesture_pointer_drag`, both in `gesture_core`).

use super::gesture_arena::ArenaMode;
use super::gesture_core::{
    GestureCallbacks, GestureState, HitTestBehavior, MIN_TOUCH_TARGET_DP, on_gesture_activate,
    on_gesture_pointer_cancel, on_gesture_pointer_click, on_gesture_pointer_drag,
    on_gesture_pointer_move, on_gesture_pointer_out, on_gesture_pointer_over,
    on_gesture_pointer_press, on_gesture_pointer_release,
};
use super::widgets::InkWellInteraction;
use crate::a11y::SemanticsProperties;
use crate::core::{AnyUiElement, IntoUiElement, UiStyle};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Has, With};
use bevy::ecs::system::{Commands, Query};
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::FocusedInput;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::events::{
    PointerCancel, PointerClick, PointerDragEnd, PointerPress, PointerRelease,
};
use bevy::picking::pointer::PointerButton;
use bevy::ui::{InteractionDisabled, Pressed, Val};
use bevy::ui_widgets::{Activate, ActivateOnPress};
use std::sync::Arc;

/// Shared surface configuration for [`crate::input::GestureDetector`] and
/// [`crate::input::InkWell`].
pub(super) struct ActivationSurface {
    /// Layout and visual style of the interactive node.
    pub(super) style: UiStyle,
    /// Children spawned inside the interactive node.
    pub(super) children: Vec<AnyUiElement>,
    /// Optional minimum extent applied to both axes.
    pub(super) min_size: Option<f32>,
    /// Gesture callbacks attached to the spawned surface.
    pub(super) callbacks: GestureCallbacks,
    /// Whether hover/pressed interaction state is tracked on the entity.
    pub(super) track_interaction: bool,
    /// Hit-test policy mirrored onto `Pickable`.
    ///
    /// `None` means the author never chose one: the spawn-time default
    /// resolves to [`HitTestBehavior::Translucent`] for a childless surface
    /// (Flutter's `GestureDetector` default without a child,
    /// `gestures/gesture_detector.dart`) and to
    /// [`HitTestBehavior::DeferToChild`] when children exist.
    pub(super) hit_test_behavior: Option<HitTestBehavior>,
    /// Gesture-arena mode for this surface (see [`super::gesture_arena`]).
    pub(super) arena_mode: ArenaMode,
    /// Whether the surface spawns as a sequential tab stop
    /// (`TabIndex(0)`), so keyboard focus can reach it and its
    /// Enter/Space activation path can fire. Only button-like surfaces
    /// (`InkWell`) opt in; a generic `GestureDetector` recognizer
    /// surface is not a tab stop by itself.
    pub(super) tab_stop: bool,
    /// Whether the surface spawns with Button semantics
    /// (`SemanticsProperties` with the `button` flag forced). Owners
    /// that know their visible label overwrite the properties after
    /// spawning; the shared spawn only guarantees the role and the
    /// focus/activation behaviour.
    pub(super) button_semantics: bool,
}

impl ActivationSurface {
    /// Creates a surface with the default style and no minimum extent.
    pub(super) fn new() -> Self {
        Self {
            style: UiStyle::default(),
            children: Vec::new(),
            min_size: None,
            callbacks: GestureCallbacks::default(),
            track_interaction: false,
            hit_test_behavior: None,
            arena_mode: ArenaMode::Exclusive,
            tab_stop: false,
            button_semantics: false,
        }
    }

    /// Sets the optional minimum extent, clamped to [`MIN_TOUCH_TARGET_DP`].
    pub(super) const fn set_min_size(&mut self, px: f32) {
        let px = if px.is_finite() {
            px.max(MIN_TOUCH_TARGET_DP)
        } else {
            MIN_TOUCH_TARGET_DP
        };
        self.min_size = Some(px);
    }

    /// Stores the activation callback.
    pub(super) fn set_on_tap(&mut self, callback: impl Fn(Entity) + Send + Sync + 'static) {
        self.callbacks.on_tap = Some(Arc::new(callback));
    }

    /// Sets the hit-test policy.
    pub(super) const fn set_hit_test_behavior(&mut self, behavior: HitTestBehavior) {
        self.hit_test_behavior = Some(behavior);
    }

    /// Sets the gesture-arena mode.
    pub(super) fn set_arena_mode(&mut self, arena_mode: ArenaMode) {
        self.arena_mode = arena_mode;
    }

    /// Sets whether the surface spawns as a sequential tab stop.
    pub(super) const fn set_tab_stop(&mut self, tab_stop: bool) {
        self.tab_stop = tab_stop;
    }

    /// Sets whether the surface spawns with Button semantics.
    pub(super) const fn set_button_semantics(&mut self, button_semantics: bool) {
        self.button_semantics = button_semantics;
    }

    /// Spawns the node and registers the gesture and activation observers.
    pub(super) fn spawn(
        self,
        commands: &mut Commands,
        parent: Option<Entity>,
        marker: impl Component,
    ) -> Entity {
        let Self {
            mut style,
            children,
            min_size,
            callbacks,
            track_interaction,
            hit_test_behavior,
            arena_mode,
            tab_stop,
            button_semantics,
        } = self;

        if let Some(min) = min_size {
            if style.min_width == Val::Auto {
                style.min_width = Val::Px(min);
            }
            if style.min_height == Val::Auto {
                style.min_height = Val::Px(min);
            }
        }

        let resolved_behavior = match hit_test_behavior {
            Some(behavior) => behavior,
            None if children.is_empty() => HitTestBehavior::Translucent,
            None => HitTestBehavior::DeferToChild,
        };
        let pickable = resolved_behavior.pickable_for_surface_root(&style);
        let root = style.spawn_node_entity(commands, parent);
        commands.entity(root).insert((
            pickable,
            resolved_behavior,
            marker,
            GestureState::default(),
            super::gesture_drag::DragGestureState::default(),
            super::scale_gesture::ScaleGestureState::default(),
            callbacks,
        ));

        if arena_mode != ArenaMode::Exclusive {
            commands.entity(root).insert(arena_mode);
        }

        if tab_stop {
            commands.entity(root).insert(TabIndex(0));
        }

        if button_semantics {
            commands
                .entity(root)
                .insert(SemanticsProperties::default().button(true));
        }

        if track_interaction {
            // No separate ink observers: the gesture observers below
            // update `InkWellInteraction` alongside `GestureState`, so
            // the two hover/pressed views can never diverge (they used
            // to disagree on a pointer-out-while-pressed).
            commands.entity(root).insert(InkWellInteraction::default());
        }

        commands.entity(root).observe(on_gesture_pointer_over);
        commands.entity(root).observe(on_gesture_pointer_out);
        commands.entity(root).observe(on_gesture_activate);
        commands.entity(root).observe(on_gesture_pointer_press);
        commands.entity(root).observe(on_gesture_pointer_move);
        // `PointerDrag` is dispatched to the entity where the press started
        // even after the pointer leaves the surface bounds, where
        // `PointerMove` stops reaching this root. Slop tracking therefore
        // listens to both channels (see `on_gesture_pointer_drag`).
        commands.entity(root).observe(on_gesture_pointer_drag);
        commands.entity(root).observe(on_gesture_pointer_release);
        commands.entity(root).observe(on_gesture_pointer_click);
        commands.entity(root).observe(on_gesture_pointer_cancel);
        // Activation synthesis (WP-22-2/F-02): the `Pressed` marker and
        // the click/keyboard `Activate` a native `Button` used to supply,
        // without ever stopping propagation — the arena observers above
        // (eager press, double-tap hold) own that decision. The click
        // observer registers after `on_gesture_pointer_click` so a
        // double-tap confirmation there has already armed the
        // swallow-next-activate flag when this `Activate` is delivered.
        commands.entity(root).observe(on_surface_pointer_press);
        commands.entity(root).observe(on_surface_pointer_release);
        commands.entity(root).observe(on_surface_pointer_drag_end);
        commands.entity(root).observe(on_surface_pointer_cancel);
        commands.entity(root).observe(on_surface_pointer_click);
        commands.entity(root).observe(on_surface_focused_key);
        // Drag/pan and scale recognizers run as their own observer sets
        // over separate state components, gated on the matching callbacks
        // being registered (Flutter's recognizer-existence rule).
        commands
            .entity(root)
            .observe(super::gesture_drag::on_drag_gesture_pointer_press);
        commands
            .entity(root)
            .observe(super::gesture_drag::on_drag_gesture_drag_start);
        commands
            .entity(root)
            .observe(super::gesture_drag::on_drag_gesture_drag);
        commands
            .entity(root)
            .observe(super::gesture_drag::on_drag_gesture_drag_end);
        commands
            .entity(root)
            .observe(super::gesture_drag::on_drag_gesture_pointer_release);
        commands
            .entity(root)
            .observe(super::gesture_drag::on_drag_gesture_pointer_cancel);
        commands
            .entity(root)
            .observe(super::scale_gesture::on_scale_gesture_pointer_press);
        commands
            .entity(root)
            .observe(super::scale_gesture::on_scale_gesture_drag);
        commands
            .entity(root)
            .observe(super::scale_gesture::on_scale_gesture_pointer_release);
        commands
            .entity(root)
            .observe(super::scale_gesture::on_scale_gesture_pointer_cancel);

        for child in children {
            child.spawn_into(commands, Some(root));
        }

        root
    }
}

/// Marks a primary press with [`Pressed`], mirroring upstream `Button`'s
/// press observer (`bevy_ui_widgets/button.rs`, `button_on_pointer_down`)
/// minus its `propagate(false)`.
///
/// Design-system ripple/highlight observers key off `Add<Pressed>` and must
/// keep working on gesture surfaces, while the event keeps bubbling so
/// ancestor surfaces arm their recognizers too (F-02). A surface carrying
/// [`ActivateOnPress`] additionally activates at press, like upstream menu
/// buttons.
fn on_surface_pointer_press(
    press: On<PointerPress>,
    mut states: Query<(Has<Pressed>, Has<InteractionDisabled>, Has<ActivateOnPress>)>,
    mut commands: Commands,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    if let Ok((pressed, disabled, activate_on_press)) = states.get_mut(press.entity)
        && !disabled
        && !pressed
    {
        commands.entity(press.entity).insert(Pressed);
        if activate_on_press {
            commands.trigger(Activate {
                entity: press.entity,
            });
        }
    }
}

/// Removes [`Pressed`] on a primary release (upstream
/// `button_on_pointer_up` minus the propagation stop). Bevy's picking
/// backend emits `PointerClick` before `PointerRelease`, so the click
/// observer still observes the marker.
fn on_surface_pointer_release(
    release: On<PointerRelease>,
    mut states: Query<(Has<Pressed>, Has<InteractionDisabled>)>,
    mut commands: Commands,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    if let Ok((pressed, disabled)) = states.get_mut(release.entity)
        && !disabled
        && pressed
    {
        commands.entity(release.entity).remove::<Pressed>();
    }
}

/// Removes [`Pressed`] when a primary drag ends (upstream
/// `button_on_pointer_drag_end` minus the propagation stop), so a drag
/// that never delivers a release to this surface cannot leave the
/// marker (and its ripple) stuck on.
fn on_surface_pointer_drag_end(
    drag_end: On<PointerDragEnd>,
    mut states: Query<(Has<Pressed>, Has<InteractionDisabled>)>,
    mut commands: Commands,
) {
    if drag_end.button != PointerButton::Primary {
        return;
    }
    if let Ok((pressed, disabled)) = states.get_mut(drag_end.entity)
        && !disabled
        && pressed
    {
        commands.entity(drag_end.entity).remove::<Pressed>();
    }
}

/// Removes [`Pressed`] on pointer cancel (upstream
/// `button_on_pointer_cancel` minus the propagation stop).
fn on_surface_pointer_cancel(
    cancel: On<PointerCancel>,
    mut states: Query<(Has<Pressed>, Has<InteractionDisabled>)>,
    mut commands: Commands,
) {
    if let Ok((pressed, disabled)) = states.get_mut(cancel.entity)
        && !disabled
        && pressed
    {
        commands.entity(cancel.entity).remove::<Pressed>();
    }
}

/// Emits [`Activate`] for a primary click on a pressed surface
/// (upstream `button_on_pointer_click` minus the propagation stop):
/// the click keeps bubbling so ancestor surfaces see it, and the
/// gesture arena — not this observer — decides which surface's
/// activation counts (`on_gesture_activate` sweeps/rejects).
fn on_surface_pointer_click(
    click: On<PointerClick>,
    mut states: Query<(Has<Pressed>, Has<InteractionDisabled>, Has<ActivateOnPress>)>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    if let Ok((pressed, disabled, activate_on_press)) = states.get_mut(click.entity)
        && pressed
        && !disabled
        && !activate_on_press
    {
        commands.trigger(Activate {
            entity: click.entity,
        });
    }
}

/// Emits [`Activate`] when the focused surface itself receives an
/// Enter/Space press (upstream `button_on_key_event` minus the propagation
/// stop).
///
/// `FocusedInput` bubbles from the focused entity through its ancestors,
/// rewriting `focused_entity` to the current bubble entity at each step;
/// comparing it against `original_event_target()` therefore selects exactly
/// the step where this surface *is* the focused entity.
///
/// An ancestor surface must not fire for a focused descendant, matching
/// upstream's focused-entity query.
fn on_surface_focused_key(
    event: On<FocusedInput<KeyboardInput>>,
    disabled: Query<(), With<InteractionDisabled>>,
    mut commands: Commands,
) {
    let entity = event.focused_entity;
    if event.original_event_target() != entity || disabled.get(entity).is_ok() {
        return;
    }
    let input = &event.input;
    if !input.repeat
        && input.state == ButtonState::Pressed
        && matches!(input.key_code, KeyCode::Enter | KeyCode::Space)
    {
        commands.trigger(Activate { entity });
    }
}

//! `GestureDetector` / `InkWell` widgets and ink interaction state.

use super::gesture_arena::ArenaMode;
use super::gesture_core::{
    ActivationSurface, DragDownDetails, DragEndDetails, DragStartDetails, DragUpdateDetails,
    GestureDetectorMarker, HitTestBehavior, InkWellMarker, LongPressMoveDetails,
    LongPressUpDetails, MIN_TOUCH_TARGET_DP, ScaleEndDetails, ScaleStartDetails,
    ScaleUpdateDetails,
};
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use std::fmt;
use std::sync::Arc;

/// Hover and pressed state tracked on an [`InkWell`] entity.
///
/// The state is maintained by the same pointer observers that maintain
/// [`super::gesture_core::GestureState`] (one observer set writes both
/// views, so hover/pressed can never diverge between them), so
/// design-system layers can paint Material state layers (hover: 8%
/// `onSurface`, pressed: 12%) without re-wiring pointer input.
///
/// `AnimatedContainer`-style feedback can simply watch this component.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct InkWellInteraction {
    /// Whether a pointer is currently over the ink well.
    pub hovered: bool,
    /// Whether the primary pointer button is currently held down on the ink well.
    pub pressed: bool,
}

impl InkWellInteraction {
    /// Returns `true` while a pointer hovers the ink well.
    #[must_use]
    pub const fn is_hovered(&self) -> bool {
        self.hovered
    }

    /// Returns `true` while the primary pointer button is held down.
    #[must_use]
    pub const fn is_pressed(&self) -> bool {
        self.pressed
    }

    /// Material Design 3 state-layer opacity for the current state.
    ///
    /// Returns `0.12` while pressed, `0.08` while hovered, and `0.0` when idle —
    /// the same values Flutter's `InkWell` uses for its overlay colors.
    #[must_use]
    pub const fn state_layer_opacity(&self) -> f32 {
        if self.pressed {
            0.12
        } else if self.hovered {
            0.08
        } else {
            0.0
        }
    }
}

// Hover/pressed observers for this component live in `gesture_core`:
// the single gesture observer set updates `InkWellInteraction` and
// `GestureState` together (a separate ink observer set used to
// diverge from it on pointer-out-while-pressed).

/// Pointer and keyboard gesture surface, modeled on Flutter's
/// `GestureDetector`.
///
/// The spawned entity carries a [`bevy::picking::Pickable`]
/// configuration derived from [`HitTestBehavior`] — but no native
/// `bevy_ui_widgets::Button` (WP-22-2/F-02): an upstream `Button`'s
/// observers stop press/release/click propagation, starving outer
/// gesture surfaces of the press.
///
/// The surface's own observers instead maintain the `bevy::ui::Pressed`
/// marker (design-system ripple and highlight layers key off it) and
/// emit `Activate` for a primary click as well as Enter/Space on the
/// focused surface, which `on_gesture_activate` re-emits as
/// [`crate::input::GestureActivated`] on the same entity after the
/// gesture arena sweeps.
///
/// A bare surface therefore carries no button semantics of its own —
/// hosts that want a button announcement attach
/// `Semantics`/`SemanticProperties` (Role button) themselves, like
/// Flutter's `GestureDetector`, whose semantics come from its child.
///
/// Attach a callback with [`Self::on_tap`], or observe
/// [`crate::input::GestureActivated`] directly:
///
/// ```ignore
/// commands
///     .spawn_empty()
///     .observe(|event: On<GestureActivated>| {
///         info!("tapped {:?}", event.entity);
///     });
/// ```
///
/// Following Flutter, the default hit-test behavior is
/// [`HitTestBehavior::DeferToChild`] when the detector has children: the root
/// itself is [`bevy::picking::Pickable::IGNORE`] and pointer events from
/// children bubble up to it.
///
/// A childless detector instead defaults to
/// [`HitTestBehavior::Translucent`] (Flutter's `GestureDetector` default
/// without a child), so the empty surface still receives taps; an explicit
/// [`Self::hit_test_behavior`] always wins over the spawn-time default. Use
/// [`Self::opaque`] / [`Self::translucent`] to override either way.
///
/// One exception mirrors Flutter's coloured `Container` child: when the
/// detector's own style paints a background (`bg`), the root hit-tests over
/// its whole bounds — padding and edges included — because that painted box
/// is the hit-testable child surface; an unpainted root stays ignored.
///
/// Pointer and keyboard activation therefore goes through the
/// surface's own observers (registered at spawn, with no plugin
/// requirement beyond the interaction primitives for the timer/arm
/// systems).
///
/// [`register_interaction_primitives`](super::AppInteractionUiExt::register_interaction_primitives)
/// (and [`UiFoundationPlugin`](crate::UiFoundationPlugin) through it)
/// still registers Bevy's `ButtonPlugin` guarded itself because hosts'
/// *own* native `Button` spawns need its observers.
pub struct GestureDetector {
    /// Shared interactive surface configuration.
    surface: ActivationSurface,
}

impl GestureDetector {
    /// Creates an empty gesture detector with no layout constraint.
    #[must_use]
    pub fn new() -> Self {
        Self {
            surface: ActivationSurface::new(),
        }
    }

    /// Sets a minimum extent on both axes, clamped to
    /// [`MIN_TOUCH_TARGET_DP`].
    #[must_use]
    pub const fn min_size(mut self, px: f32) -> Self {
        self.surface.set_min_size(px);
        self
    }

    /// Enforces the recommended [`MIN_TOUCH_TARGET_DP`] minimum extent.
    #[must_use]
    pub const fn min_touch_target(mut self) -> Self {
        self.surface.set_min_size(MIN_TOUCH_TARGET_DP);
        self
    }

    /// Registers a callback invoked with the activated entity on every tap.
    #[must_use]
    pub fn on_tap(mut self, callback: impl Fn(Entity) + Send + Sync + 'static) -> Self {
        self.surface.set_on_tap(callback);
        self
    }

    /// Alias for [`Self::on_tap`] for call sites that name the underlying
    /// `Activate` event.
    #[must_use]
    pub fn on_activate(self, callback: impl Fn(Entity) + Send + Sync + 'static) -> Self {
        self.on_tap(callback)
    }
}

/// Builders shared by [`GestureDetector`] and [`InkWell`] for the remaining
/// Flutter `GestureDetector` callbacks.
macro_rules! gesture_callback_methods {
    ($ty:ident) => {
        impl $ty {
            /// Sets the hit-test policy (Flutter's `HitTestBehavior`).
            #[must_use]
            pub const fn hit_test_behavior(mut self, behavior: HitTestBehavior) -> Self {
                self.surface.set_hit_test_behavior(behavior);
                self
            }

            /// Mirrors `HitTestBehavior.opaque`: react over the whole bounds and
            /// block entities below (Flutter's `InkWell` default).
            #[must_use]
            pub const fn opaque(mut self) -> Self {
                self.surface.set_hit_test_behavior(HitTestBehavior::Opaque);
                self
            }

            /// Mirrors `HitTestBehavior.translucent`: react over the whole bounds
            /// while keeping entities below hoverable.
            #[must_use]
            pub const fn translucent(mut self) -> Self {
                self.surface
                    .set_hit_test_behavior(HitTestBehavior::Translucent);
                self
            }

            /// Sets how this surface's recognizers compete in the gesture
            /// arena (see [`crate::input::ArenaMode`]): exclusive by
            /// default, eagerly at press with
            /// [`ArenaMode::EagerWinner`], or as a team with
            /// [`ArenaMode::Team`]. Nested surfaces and same-surface
            /// tap/drag/pan/scale/long-press families resolve to one
            /// winner per pointer.
            #[must_use]
            pub fn arena_mode(mut self, mode: ArenaMode) -> Self {
                self.surface.set_arena_mode(mode);
                self
            }

            /// Invoked when the primary pointer button goes down.
            ///
            /// Deferred like Flutter's tap recognizer: flushed at the
            /// click/release win within slop, at the long-press start, or
            /// after the 100 ms press deadline — not synchronously at press.
            /// Pressed visuals (`InkWellInteraction`) still react at once.
            #[must_use]
            pub fn on_tap_down(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_tap_down = Some(Arc::new(callback));
                self
            }

            /// Invoked when the primary pointer button is released.
            #[must_use]
            pub fn on_tap_up(mut self, callback: impl Fn(Entity) + Send + Sync + 'static) -> Self {
                self.surface.callbacks.on_tap_up = Some(Arc::new(callback));
                self
            }

            /// Invoked when the pointer interaction is cancelled.
            #[must_use]
            pub fn on_tap_cancel(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_tap_cancel = Some(Arc::new(callback));
                self
            }

            /// Invoked on a second consecutive primary click.
            ///
            /// Registering this callback holds the first tap pending for the
            /// double-tap window ([`crate::input::K_DOUBLE_TAP_TIMEOUT_MS`]):
            /// a qualifying second tap suppresses both single activations,
            /// while a timeout flushes the first tap as a single tap.
            #[must_use]
            pub fn on_double_tap(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_double_tap = Some(Arc::new(callback));
                self
            }

            /// Invoked once a stationary press exceeds
            /// [`crate::input::GestureConfig::long_press_timeout_ms`].
            ///
            /// Requires [`crate::input::update_gesture_state_system`] (registered by
            /// [`crate::input::AppInteractionUiExt::register_interaction_primitives`]).
            #[must_use]
            pub fn on_long_press(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_long_press = Some(Arc::new(callback));
                self
            }

            /// Invoked while an accepted long press moves, with the current
            /// position, the displacement since the previous sample, and
            /// Flutter's least-squares `VelocityTracker` velocity
            /// (`onLongPressMoveUpdate`).
            #[must_use]
            pub fn on_long_press_move(
                mut self,
                callback: impl Fn(Entity, LongPressMoveDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_long_press_move = Some(Arc::new(callback));
                self
            }

            /// Invoked when an accepted long press is released
            /// (`onLongPressUp`); replaces the tap-up for that press.
            #[must_use]
            pub fn on_long_press_up(
                mut self,
                callback: impl Fn(Entity, LongPressUpDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_long_press_up = Some(Arc::new(callback));
                self
            }

            /// Invoked when the secondary (right) mouse button clicks.
            #[must_use]
            pub fn on_secondary_tap(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_secondary_tap = Some(Arc::new(callback));
                self
            }

            /// Invoked when the secondary pointer button goes down (deferred
            /// like the primary tap-down: flushed at the click/release win
            /// within slop or after the 100 ms press deadline).
            #[must_use]
            pub fn on_secondary_tap_down(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_secondary_tap_down = Some(Arc::new(callback));
                self
            }

            /// Invoked when the secondary pointer button is released within
            /// slop.
            #[must_use]
            pub fn on_secondary_tap_up(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_secondary_tap_up = Some(Arc::new(callback));
                self
            }

            /// Invoked when a secondary press that already sent its down is
            /// cancelled (travel past the touch slop or pointer cancel).
            #[must_use]
            pub fn on_secondary_tap_cancel(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_secondary_tap_cancel = Some(Arc::new(callback));
                self
            }

            /// Invoked when the tertiary (middle) mouse button clicks.
            #[must_use]
            pub fn on_tertiary_tap(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_tertiary_tap = Some(Arc::new(callback));
                self
            }

            /// Invoked when the tertiary pointer button goes down (deferred
            /// like the primary tap-down).
            #[must_use]
            pub fn on_tertiary_tap_down(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_tertiary_tap_down = Some(Arc::new(callback));
                self
            }

            /// Invoked when the tertiary pointer button is released within
            /// slop.
            #[must_use]
            pub fn on_tertiary_tap_up(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_tertiary_tap_up = Some(Arc::new(callback));
                self
            }

            /// Invoked when a tertiary press that already sent its down is
            /// cancelled (travel past the touch slop or pointer cancel).
            #[must_use]
            pub fn on_tertiary_tap_cancel(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_tertiary_tap_cancel = Some(Arc::new(callback));
                self
            }

            /// Invoked with the pointer position whenever it moves over the
            /// surface (Flutter's `InkWell.onHover`).
            #[must_use]
            pub fn on_hover(
                mut self,
                callback: impl Fn(Entity, Vec2) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_hover = Some(Arc::new(callback));
                self
            }

            /// Invoked synchronously when the primary press is seen by
            /// the generic drag recognizer (`onDragDown`), unlike the
            /// deferred tap-down. Registering any `on_drag_*` callback
            /// activates the recognizer, like Flutter.
            #[must_use]
            pub fn on_drag_down(
                mut self,
                callback: impl Fn(Entity, DragDownDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_drag_down = Some(Arc::new(callback));
                self
            }

            /// Invoked when the generic drag recognizer accepts (travel
            /// past the kind-aware hit slop: touch 18 px / mouse 1 px by
            /// default). Registering any `on_drag_*` callback activates
            /// the recognizer, like Flutter.
            #[must_use]
            pub fn on_drag_start(
                mut self,
                callback: impl Fn(Entity, DragStartDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_drag_start = Some(Arc::new(callback));
                self
            }

            /// Invoked for each move after the drag recognizer accepted,
            /// starting with the move after the accepting one.
            #[must_use]
            pub fn on_drag_update(
                mut self,
                callback: impl Fn(Entity, DragUpdateDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_drag_update = Some(Arc::new(callback));
                self
            }

            /// Invoked when an accepted drag is released, with the
            /// estimated release velocity.
            #[must_use]
            pub fn on_drag_end(
                mut self,
                callback: impl Fn(Entity, DragEndDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_drag_end = Some(Arc::new(callback));
                self
            }

            /// Invoked when the drag is cancelled while still possible:
            /// pointer cancel, release before the hit slop, or arena
            /// loss. An accepted drag ends instead (`onDragEnd`).
            #[must_use]
            pub fn on_drag_cancel(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_drag_cancel = Some(Arc::new(callback));
                self
            }

            /// Invoked synchronously when the primary press is seen by
            /// the pan recognizer (`onPanDown`). Registering any
            /// `on_pan_*` callback activates the pan recognizer, like
            /// Flutter.
            #[must_use]
            pub fn on_pan_down(
                mut self,
                callback: impl Fn(Entity, DragDownDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_pan_down = Some(Arc::new(callback));
                self
            }

            /// Invoked when the pan recognizer accepts (travel past the
            /// kind-aware pan slop: touch 36 px / mouse 2 px by default).
            /// Registering any `on_pan_*` callback activates the pan
            /// recognizer, like Flutter.
            #[must_use]
            pub fn on_pan_start(
                mut self,
                callback: impl Fn(Entity, DragStartDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_pan_start = Some(Arc::new(callback));
                self
            }

            /// Invoked for each move after the pan recognizer accepted,
            /// starting with the move after the accepting one.
            #[must_use]
            pub fn on_pan_update(
                mut self,
                callback: impl Fn(Entity, DragUpdateDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_pan_update = Some(Arc::new(callback));
                self
            }

            /// Invoked when an accepted pan is released, with the
            /// estimated release velocity.
            #[must_use]
            pub fn on_pan_end(
                mut self,
                callback: impl Fn(Entity, DragEndDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_pan_end = Some(Arc::new(callback));
                self
            }

            /// Invoked when the pan is cancelled while still possible:
            /// pointer cancel, release before the pan slop, or arena
            /// loss. An accepted pan ends instead (`onPanEnd`).
            #[must_use]
            pub fn on_pan_cancel(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_pan_cancel = Some(Arc::new(callback));
                self
            }

            /// Invoked synchronously when the primary press is seen by
            /// the horizontal drag recognizer (`onHorizontalDragDown`).
            /// Registering any `on_horizontal_drag_*` callback activates
            /// the recognizer, like Flutter.
            #[must_use]
            pub fn on_horizontal_drag_down(
                mut self,
                callback: impl Fn(Entity, DragDownDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_horizontal_drag_down = Some(Arc::new(callback));
                self
            }

            /// Invoked when the horizontal drag recognizer accepts:
            /// axis-filtered horizontal travel past the hit slop (touch
            /// 18 px / mouse 1 px). Vertical travel alone never accepts
            /// it. Registering any `on_horizontal_drag_*` callback
            /// activates the recognizer, like Flutter.
            #[must_use]
            pub fn on_horizontal_drag_start(
                mut self,
                callback: impl Fn(Entity, DragStartDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_horizontal_drag_start = Some(Arc::new(callback));
                self
            }

            /// Invoked for each move after the horizontal recognizer
            /// accepted, starting with the move after the accepting one,
            /// with axis-filtered deltas (`delta.y == 0`,
            /// `primary_delta == Some(delta.x)`).
            #[must_use]
            pub fn on_horizontal_drag_update(
                mut self,
                callback: impl Fn(Entity, DragUpdateDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_horizontal_drag_update = Some(Arc::new(callback));
                self
            }

            /// Invoked when an accepted horizontal drag is released,
            /// with axis-filtered velocity (`velocity.y == 0`,
            /// `primary_velocity == Some(velocity.x)`).
            #[must_use]
            pub fn on_horizontal_drag_end(
                mut self,
                callback: impl Fn(Entity, DragEndDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_horizontal_drag_end = Some(Arc::new(callback));
                self
            }

            /// Invoked when the horizontal drag is cancelled while
            /// still possible: pointer cancel, release before its axis
            /// slop, or arena loss. An accepted one ends instead.
            #[must_use]
            pub fn on_horizontal_drag_cancel(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_horizontal_drag_cancel = Some(Arc::new(callback));
                self
            }

            /// Invoked synchronously when the primary press is seen by
            /// the vertical drag recognizer (`onVerticalDragDown`).
            /// Registering any `on_vertical_drag_*` callback activates
            /// the recognizer, like Flutter.
            #[must_use]
            pub fn on_vertical_drag_down(
                mut self,
                callback: impl Fn(Entity, DragDownDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_vertical_drag_down = Some(Arc::new(callback));
                self
            }

            /// Invoked when the vertical drag recognizer accepts:
            /// axis-filtered vertical travel past the hit slop (touch
            /// 18 px / mouse 1 px). Horizontal travel alone never
            /// accepts it. Registering any `on_vertical_drag_*`
            /// callback activates the recognizer, like Flutter.
            #[must_use]
            pub fn on_vertical_drag_start(
                mut self,
                callback: impl Fn(Entity, DragStartDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_vertical_drag_start = Some(Arc::new(callback));
                self
            }

            /// Invoked for each move after the vertical recognizer
            /// accepted, starting with the move after the accepting one,
            /// with axis-filtered deltas (`delta.x == 0`,
            /// `primary_delta == Some(delta.y)`).
            #[must_use]
            pub fn on_vertical_drag_update(
                mut self,
                callback: impl Fn(Entity, DragUpdateDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_vertical_drag_update = Some(Arc::new(callback));
                self
            }

            /// Invoked when an accepted vertical drag is released, with
            /// axis-filtered velocity (`velocity.x == 0`,
            /// `primary_velocity == Some(velocity.y)`).
            #[must_use]
            pub fn on_vertical_drag_end(
                mut self,
                callback: impl Fn(Entity, DragEndDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_vertical_drag_end = Some(Arc::new(callback));
                self
            }

            /// Invoked when the vertical drag is cancelled while still
            /// possible: pointer cancel, release before its axis slop,
            /// or arena loss. An accepted one ends instead.
            #[must_use]
            pub fn on_vertical_drag_cancel(
                mut self,
                callback: impl Fn(Entity) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_vertical_drag_cancel = Some(Arc::new(callback));
                self
            }

            /// Invoked when the multi-pointer scale recognizer accepts
            /// (span delta past the scale slop, focal travel past the pan
            /// slop, or a span ratio beyond 1.05). Registering any
            /// `on_scale_*` callback activates the recognizer, like
            /// Flutter.
            #[must_use]
            pub fn on_scale_start(
                mut self,
                callback: impl Fn(Entity, ScaleStartDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_scale_start = Some(Arc::new(callback));
                self
            }

            /// Invoked for each move after the scale recognizer accepted,
            /// including the accepting move itself, with the current
            /// scale/rotation/focal point.
            #[must_use]
            pub fn on_scale_update(
                mut self,
                callback: impl Fn(Entity, ScaleUpdateDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_scale_update = Some(Arc::new(callback));
                self
            }

            /// Invoked when a started scale gesture ends (last pointer
            /// lifted) or reconfigures (a pointer joins/leaves), with the
            /// departing pointer's velocity.
            #[must_use]
            pub fn on_scale_end(
                mut self,
                callback: impl Fn(Entity, ScaleEndDetails) + Send + Sync + 'static,
            ) -> Self {
                self.surface.callbacks.on_scale_end = Some(Arc::new(callback));
                self
            }
        }
    };
}

gesture_callback_methods!(GestureDetector);

impl Default for GestureDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for GestureDetector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GestureDetector")
            .field("style", &self.surface.style)
            .field("min_size", &self.surface.min_size)
            .field("has_tap_handler", &self.surface.callbacks.on_tap.is_some())
            .field("hit_test_behavior", &self.surface.hit_test_behavior)
            .finish_non_exhaustive()
    }
}

impl Styled for GestureDetector {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.surface.style
    }
}

impl ParentElement for GestureDetector {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.surface.children
    }
}

impl IntoUiElement for GestureDetector {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        self.surface.spawn(commands, parent, GestureDetectorMarker)
    }
}

/// Ink-feedback surface, modeled on Flutter's `InkWell`.
///
/// Unlike [`GestureDetector`], an `InkWell` enforces a
/// [`MIN_TOUCH_TARGET_DP`] (48 dp) minimum touch target by default
/// (`MaterialTapTargetSize.padded`) and tracks hover/pressed state in
/// [`InkWellInteraction`]. Layout boxes with explicit `min_width`/`min_height`
/// keep their authored constraints.
pub struct InkWell {
    /// Shared interactive surface configuration.
    surface: ActivationSurface,
}

impl InkWell {
    /// Creates an ink well with the default 48 dp minimum touch target,
    /// [`HitTestBehavior::Opaque`] hit testing (Flutter's `InkResponse`), and
    /// hover/pressed state tracking.
    ///
    /// As a button-like activation surface it also spawns as a sequential
    /// tab stop carrying Button semantics, so keyboard and assistive
    /// technology users can reach and activate it without host wiring.
    /// Owners that know the visible label overwrite the semantics after
    /// spawning (see the sample `button()` helpers).
    #[must_use]
    pub fn new() -> Self {
        let mut surface = ActivationSurface::new();
        surface.set_min_size(MIN_TOUCH_TARGET_DP);
        surface.track_interaction = true;
        surface.set_hit_test_behavior(HitTestBehavior::Opaque);
        surface.set_tab_stop(true);
        surface.set_button_semantics(true);
        Self { surface }
    }

    /// Sets a minimum extent on both axes, clamped to
    /// [`MIN_TOUCH_TARGET_DP`].
    #[must_use]
    pub const fn min_size(mut self, px: f32) -> Self {
        self.surface.set_min_size(px);
        self
    }

    /// Enforces the recommended [`MIN_TOUCH_TARGET_DP`] minimum extent.
    #[must_use]
    pub const fn min_touch_target(mut self) -> Self {
        self.surface.set_min_size(MIN_TOUCH_TARGET_DP);
        self
    }

    /// Opts out of the padded minimum touch target
    /// (`MaterialTapTargetSize.shrinkWrap`).
    ///
    /// This leaves authored `min_width`/`min_height` untouched and is intended for
    /// dense toolbars or icon buttons whose parent already reserves 48 dp.
    #[must_use]
    pub const fn shrink_wrap(mut self) -> Self {
        self.surface.min_size = None;
        self
    }

    /// Registers a callback invoked with the activated entity on every tap.
    #[must_use]
    pub fn on_tap(mut self, callback: impl Fn(Entity) + Send + Sync + 'static) -> Self {
        self.surface.set_on_tap(callback);
        self
    }

    /// Alias for [`Self::on_tap`] for call sites that name the underlying
    /// `Activate` event.
    #[must_use]
    pub fn on_activate(self, callback: impl Fn(Entity) + Send + Sync + 'static) -> Self {
        self.on_tap(callback)
    }
}

impl Default for InkWell {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for InkWell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InkWell")
            .field("style", &self.surface.style)
            .field("min_size", &self.surface.min_size)
            .field("has_tap_handler", &self.surface.callbacks.on_tap.is_some())
            .field("hit_test_behavior", &self.surface.hit_test_behavior)
            .finish_non_exhaustive()
    }
}

gesture_callback_methods!(InkWell);

impl Styled for InkWell {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.surface.style
    }
}

impl ParentElement for InkWell {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.surface.children
    }
}

impl IntoUiElement for InkWell {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        self.surface.spawn(commands, parent, InkWellMarker)
    }
}

#[cfg(test)]
mod tests {
    use super::{InkWell, InkWellInteraction};
    use crate::core::IntoUiElement;
    use crate::input::gesture_core::GestureState;
    use bevy::app::App;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::ecs::entity::Entity;
    use bevy::math::Vec2;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerOut, PointerOver, PointerPress, PointerRelease};
    use bevy::picking::pointer::{Location, PointerButton, PointerId};

    fn pointer() -> Pointer {
        Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 800,
                    height: 600,
                },
                position: Vec2::new(10.0, 10.0),
            },
        )
    }

    fn hit() -> HitData {
        HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
    }

    /// The unified observer set must keep `GestureState` and
    /// `InkWellInteraction` in lockstep through a
    /// pointer-out-while-pressed (the case the old split observer sets
    /// diverged on: ink cleared `pressed`, gesture state kept it).
    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn pointer_out_while_pressed_keeps_both_pressed_views_in_sync() {
        let mut app = App::new();
        app.add_plugins((bevy::MinimalPlugins, crate::UiFoundationPlugin));
        let ink_well = {
            let mut commands = app.world_mut().commands();
            let entity = InkWell::new().spawn_into(&mut commands, None);
            app.world_mut().flush();
            entity
        };

        let views = |app: &App| {
            let world_entity = app.world().entity(ink_well);
            let gesture = *world_entity.get::<GestureState>().expect("gesture state");
            let ink = *world_entity
                .get::<InkWellInteraction>()
                .expect("ink interaction");
            (gesture.hovered, gesture.pressed, ink.hovered, ink.pressed)
        };

        app.world_mut().trigger(PointerOver {
            entity: ink_well,
            pointer: pointer(),
            hit: hit(),
        });
        app.world_mut().trigger(PointerPress {
            entity: ink_well,
            pointer: pointer(),
            button: PointerButton::Primary,
            hit: hit(),
            count: 1,
        });
        assert_eq!(views(&app), (true, true, true, true), "hovered + pressed");

        // Pointer leaves while still holding: hover clears in both
        // views, pressed stays set in both.
        app.world_mut().trigger(PointerOut {
            entity: ink_well,
            pointer: pointer(),
            hit: hit(),
        });
        assert_eq!(
            views(&app),
            (false, true, false, true),
            "out-while-pressed clears hover only, in both views"
        );

        // Re-entering while still holding restores hover in both.
        app.world_mut().trigger(PointerOver {
            entity: ink_well,
            pointer: pointer(),
            hit: hit(),
        });
        assert_eq!(views(&app), (true, true, true, true));

        // Release clears pressed in both, hover remains.
        app.world_mut().trigger(PointerRelease {
            entity: ink_well,
            pointer: pointer(),
            button: PointerButton::Primary,
            hit: hit(),
        });
        assert_eq!(views(&app), (true, false, true, false));

        app.world_mut().trigger(PointerOut {
            entity: ink_well,
            pointer: pointer(),
            hit: hit(),
        });
        assert_eq!(views(&app), (false, false, false, false));
    }

    /// A touch pointer never hovers: after its press ends (the pointer
    /// entity is despawned, so Bevy sends no `PointerOut` for it), no
    /// hover state may survive on the surface it touched. A mouse
    /// pointer hovering the same surface still hovers, and a touch
    /// press in flight keeps the pressed state.
    #[test]
    #[allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "test assertions on spawned ECS state"
    )]
    fn touch_release_leaves_no_hover_but_mouse_still_hovers() {
        use bevy::ecs::entity::EntityHashMap;
        use bevy::picking::hover::{HoverMap, PickingInteraction};

        let mut app = App::new();
        app.add_plugins((bevy::MinimalPlugins, crate::UiFoundationPlugin));
        let ink_well = {
            let mut commands = app.world_mut().commands();
            let entity = InkWell::new().spawn_into(&mut commands, None);
            app.world_mut().flush();
            entity
        };
        let set_hover_map = |app: &mut App, pointer_id: PointerId| {
            let mut entities = EntityHashMap::default();
            entities.insert(ink_well, hit());
            let mut hover_map = HoverMap::default();
            hover_map.insert(pointer_id, entities);
            app.world_mut().insert_resource(hover_map);
        };
        let views = |app: &App| {
            let world_entity = app.world().entity(ink_well);
            let gesture = *world_entity.get::<GestureState>().expect("gesture state");
            let ink = *world_entity
                .get::<InkWellInteraction>()
                .expect("ink interaction");
            let picking = *world_entity
                .get::<PickingInteraction>()
                .expect("picking interaction");
            (gesture.hovered, ink.hovered, picking)
        };

        // Touch-only hover (the state a touch press leaves behind once
        // Bevy aggregates it): every hover view must clear.
        set_hover_map(&mut app, PointerId::Touch(7));
        app.world_mut()
            .entity_mut(ink_well)
            .insert(PickingInteraction::Hovered);
        app.world_mut()
            .get_mut::<GestureState>(ink_well)
            .expect("gesture state")
            .hovered = true;
        app.world_mut()
            .get_mut::<InkWellInteraction>(ink_well)
            .expect("ink interaction")
            .hovered = true;
        app.update();
        app.update();
        assert_eq!(
            views(&app),
            (false, false, PickingInteraction::None),
            "a touch-only hover leaves no hover state behind"
        );

        // A touch press still in flight keeps `Pressed`, but never hovers.
        app.world_mut()
            .entity_mut(ink_well)
            .insert(PickingInteraction::Pressed);
        app.world_mut()
            .get_mut::<GestureState>(ink_well)
            .expect("gesture state")
            .hovered = true;
        app.update();
        assert_eq!(
            views(&app),
            (false, false, PickingInteraction::Pressed),
            "touch press keeps pressed, gains no hover"
        );

        // The same surface under a mouse pointer hovers normally.
        set_hover_map(&mut app, PointerId::Mouse);
        app.world_mut()
            .entity_mut(ink_well)
            .insert(PickingInteraction::Hovered);
        app.world_mut()
            .get_mut::<GestureState>(ink_well)
            .expect("gesture state")
            .hovered = true;
        app.world_mut()
            .get_mut::<InkWellInteraction>(ink_well)
            .expect("ink interaction")
            .hovered = true;
        app.update();
        assert_eq!(
            views(&app),
            (true, true, PickingInteraction::Hovered),
            "mouse hover is unchanged"
        );
    }
}

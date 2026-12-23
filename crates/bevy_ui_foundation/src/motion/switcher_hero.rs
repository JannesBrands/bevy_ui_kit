//! Animated switcher: child-switching container and its layered fade state.

use super::curve::EasingCurve;
use super::helpers::{attach_local_opacity, sanitize_duration};
use super::timed::TimedCurve;
use crate::core::{AnyUiElement, IntoUiElement, Styled, UiStyle};
use crate::display::UiOpacity;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::ui::{AlignContent, AlignItems, Display, GridPlacement, JustifyContent, JustifyItems};

/// Marker on the opacity layers owned by an [`AnimatedSwitcher`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SwitcherLayer;

/// How an [`AnimatedSwitcher`]'s children are laid out while both exist.
///
/// Only the stack arrangement is modelled (Flutter's default
/// `Stack`-based `layoutBuilder`); custom layout builders are not supported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SwitcherLayoutBuilder {
    /// Children stacked on top of each other (Flutter's default builder).
    #[default]
    Stack,
}

/// One outgoing child of an [`AnimatedSwitcher`] fading out.
#[derive(Debug, Clone, PartialEq)]
pub struct SwitcherChild {
    /// Opacity layer entity wrapping the outgoing child.
    pub entity: Entity,
    /// Fade-out transition of the layer.
    ///
    /// For a child whose fade-in was interrupted, `fade` tracks the
    /// *linear progress* of the incoming curve (from its interrupted
    /// progress back to `0.0`), not the opacity — read the rendered
    /// opacity through [`Self::opacity`]. For a settled child it is a
    /// plain opacity fade to `0.0`.
    pub fade: TimedCurve,
    /// In-curve to retrace when this child's fade-in was interrupted
    /// (Flutter's `CurvedAnimation` reversal replays the same curve
    /// backwards); `None` for a plain switch-out fade.
    pub retrace_curve: Option<EasingCurve>,
}

impl SwitcherChild {
    /// Current rendered opacity: the retraced in-curve value at the
    /// fade's linear progress, or the plain fade value.
    #[must_use]
    pub fn opacity(&self) -> f32 {
        self.retrace_curve
            .map_or_else(|| self.fade.value(), |curve| curve.ease(self.fade.value()))
    }
}

/// Multi-child stack state for [`AnimatedSwitcher`].
///
/// Mirrors Flutter's `AnimatedSwitcher`: switching fades the outgoing
/// child out (`reverseDuration`/`switchOutCurve`) while the incoming
/// child fades in (`duration`/`switchInCurve`); outgoing layers are
/// despawned when their fade completes. [`crate::motion::AnimatedPrimitiveCompleted`]
/// fires when the incoming child's fade completes.
#[derive(Component, Debug, Clone)]
pub struct AnimatedSwitcherState {
    /// Host entity the layers are parented to.
    pub host: Entity,
    /// Layer entity of the current (incoming/settled) child, if any.
    pub current_entity: Option<Entity>,
    /// Fade-in transition of the current child.
    pub current_fade: TimedCurve,
    /// Outgoing children still fading out.
    pub outgoing: Vec<SwitcherChild>,
    /// Forward (switch-in) duration in seconds.
    pub duration_secs: f32,
    /// Switch-out duration; `None` reuses the forward duration.
    pub reverse_duration_secs: Option<f32>,
    /// Easing of the incoming child's fade-in.
    pub switch_in_curve: EasingCurve,
    /// Easing of the outgoing child's fade-out.
    pub switch_out_curve: EasingCurve,
    /// Identity key of the current child, as set by
    /// [`Self::switch_to_keyed`] or the builder's `key(...)`; `None` after
    /// an unkeyed switch. Switching to the same key is a no-op.
    pub current_key: Option<String>,
    /// Layout arrangement (currently only [`SwitcherLayoutBuilder::Stack`]).
    pub layout_builder: SwitcherLayoutBuilder,
}

impl AnimatedSwitcherState {
    /// Switches to a new child: the current child (if any) starts fading out
    /// from its rendered opacity, the new child is spawned under a fresh
    /// layer at opacity `0` and fades in. Returns the new layer entity.
    ///
    /// Intended to be called from a system holding both `Commands` and the
    /// state query.
    ///
    /// The outgoing fade's duration is the reverse duration scaled by the
    /// current child's rendered opacity (Flutter's proportional reverse),
    /// and interrupting a fade-in reverses its incoming curve back down
    /// instead of jumping to the outgoing curve (see
    /// [`SwitcherChild::retrace_curve`]).
    ///
    /// An unkeyed switch clears the current identity key; use
    /// [`Self::switch_to_keyed`] to switch by identity instead.
    pub fn switch_to(&mut self, commands: &mut Commands, child: impl IntoUiElement) -> Entity {
        self.current_key = None;
        self.switch_to_inner(commands, child)
    }

    /// Switches to `child` under the identity `key` (Flutter's key-based
    /// child identity): when `key` equals the current child's key this is
    /// a no-op — no layer is spawned and nothing fades — returning `None`.
    ///
    /// Otherwise it behaves exactly like [`Self::switch_to`] (including
    /// clearing nothing: the new key becomes current) and returns the new
    /// layer entity.
    pub fn switch_to_keyed(
        &mut self,
        commands: &mut Commands,
        key: impl Into<String>,
        child: impl IntoUiElement,
    ) -> Option<Entity> {
        let key = key.into();
        if self.current_key.as_deref() == Some(key.as_str()) {
            return None;
        }
        self.current_key = Some(key);
        Some(self.switch_to_inner(commands, child))
    }

    /// Identity key of the current child, if it was set keyed.
    #[must_use]
    pub fn current_key(&self) -> Option<&str> {
        self.current_key.as_deref()
    }

    /// Shared switch implementation; key bookkeeping lives in the callers.
    fn switch_to_inner(&mut self, commands: &mut Commands, child: impl IntoUiElement) -> Entity {
        if let Some(current) = self.current_entity {
            let reverse_full_secs = self.reverse_duration_secs.unwrap_or(self.duration_secs);
            let current_value = self.current_fade.value().clamp(0.0, 1.0);
            let reverse_duration_secs = reverse_full_secs * current_value;
            let (fade, retrace_curve) = if self.current_fade.completed {
                (
                    TimedCurve::new(
                        self.current_fade.value(),
                        0.0,
                        reverse_duration_secs,
                        self.switch_out_curve,
                    ),
                    None,
                )
            } else {
                // Interrupted fade-in: retrace the incoming curve from the
                // interrupted linear progress back to zero, over the
                // proportional reverse duration.
                (
                    TimedCurve::new(
                        self.current_fade.progress(),
                        0.0,
                        reverse_duration_secs,
                        EasingCurve::Linear,
                    ),
                    Some(self.switch_in_curve),
                )
            };
            self.outgoing.push(SwitcherChild {
                entity: current,
                fade,
                retrace_curve,
            });
        }
        let layer = spawn_switcher_layer(commands, self.host, 0.0);
        child.spawn_into(commands, Some(layer));
        self.current_entity = Some(layer);
        self.current_fade = TimedCurve::new(0.0, 1.0, self.duration_secs, self.switch_in_curve);
        layer
    }
}

/// Spawns one switcher layer under `host` in the shared grid cell
/// `(1, 1)`.
///
/// Both layers occupy the same cell of the host's grid container (the
/// cross-fade pattern in `cross_fade_size.rs`), so the implicit track
/// sizes to the largest layer and the smaller layer is centered in it
/// by the host's `align_items`/`justify_items`.
///
/// This is the `Stack` sizing and centering of Flutter's default
/// `layoutBuilder` (`animated_switcher.dart:228-239`).
///
/// In-flow layers (instead of the old absolute `0, 0` nodes) also
/// contribute to the host's auto size, so a switcher in an auto-sized
/// parent no longer collapses to zero.
fn spawn_switcher_layer(commands: &mut Commands, host: Entity, opacity: f32) -> Entity {
    let layer_style = UiStyle {
        grid_row: GridPlacement::start(1),
        grid_column: GridPlacement::start(1),
        flex_shrink: 0.0,
        ..UiStyle::default()
    };
    commands
        .spawn((
            layer_style.to_node(),
            UiOpacity(UiStyle::sanitize_opacity(opacity)),
            SwitcherLayer,
            ChildOf(host),
        ))
        .id()
}

/// Child-switching container mirroring Flutter's `AnimatedSwitcher`
/// (default fade transition). See [`AnimatedSwitcherState::switch_to`] for
/// switching after spawn; the initially supplied child starts settled.
///
/// Layers share one grid cell of the host (Flutter's centered `Stack`
/// default layout builder, `animated_switcher.dart:228-239`), so the
/// host sizes to its largest layer and centers smaller layers on each
/// other instead of collapsing to zero in auto-sized parents.
pub struct AnimatedSwitcher {
    duration_secs: f32,
    reverse_duration_secs: Option<f32>,
    switch_in_curve: EasingCurve,
    switch_out_curve: EasingCurve,
    layout_builder: SwitcherLayoutBuilder,
    initial_child: Option<AnyUiElement>,
    initial_key: Option<String>,
    style: UiStyle,
}

impl AnimatedSwitcher {
    /// Creates a switcher with the given switch-in duration.
    ///
    /// Both switch curves default to [`EasingCurve::Linear`] (Flutter's
    /// `AnimatedSwitcher` defaults).
    #[must_use]
    pub fn new(duration_secs: f32) -> Self {
        Self {
            duration_secs: sanitize_duration(duration_secs),
            reverse_duration_secs: None,
            switch_in_curve: EasingCurve::Linear,
            switch_out_curve: EasingCurve::Linear,
            layout_builder: SwitcherLayoutBuilder::Stack,
            initial_child: None,
            initial_key: None,
            style: UiStyle::default(),
        }
    }

    /// Sets the initial child (`AnimatedSwitcher.child`).
    #[must_use]
    pub fn child(mut self, child: impl IntoUiElement) -> Self {
        self.initial_child = Some(child.into_any());
        self
    }

    /// Sets the identity key of the initial child (Flutter's child `Key`):
    /// a later [`AnimatedSwitcherState::switch_to_keyed`] with the same key
    /// is a no-op. Only recorded when an initial child is present.
    #[must_use]
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.initial_key = Some(key.into());
        self
    }

    /// Overrides the switch-in duration (`AnimatedSwitcher.duration`).
    #[must_use]
    pub const fn duration(mut self, duration_secs: f32) -> Self {
        self.duration_secs = sanitize_duration(duration_secs);
        self
    }

    /// Sets the switch-out duration (`AnimatedSwitcher.reverseDuration`).
    #[must_use]
    pub const fn reverse_duration(mut self, duration_secs: f32) -> Self {
        self.reverse_duration_secs = Some(sanitize_duration(duration_secs));
        self
    }

    /// Sets the incoming child's fade curve (`switchInCurve`).
    #[must_use]
    pub const fn switch_in_curve(mut self, curve: EasingCurve) -> Self {
        self.switch_in_curve = curve;
        self
    }

    /// Sets the outgoing child's fade curve (`switchOutCurve`).
    #[must_use]
    pub const fn switch_out_curve(mut self, curve: EasingCurve) -> Self {
        self.switch_out_curve = curve;
        self
    }

    /// Records the layout builder choice; only
    /// [`SwitcherLayoutBuilder::Stack`] exists, so this is currently a
    /// documentation-only parameter kept for API parity.
    #[must_use]
    pub const fn layout_builder(mut self, layout_builder: SwitcherLayoutBuilder) -> Self {
        self.layout_builder = layout_builder;
        self
    }
}

impl Styled for AnimatedSwitcher {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl IntoUiElement for AnimatedSwitcher {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            duration_secs,
            reverse_duration_secs,
            switch_in_curve,
            switch_out_curve,
            layout_builder,
            initial_child,
            initial_key,
            mut style,
        } = self;
        // Flutter's default layout builder wraps the children in a
        // centered `Stack` (`animated_switcher.dart:228-239`): a grid
        // host whose single cell holds every layer, tracks centered in
        // a fixed-size host and the host sized to the largest layer in
        // an auto-sized parent (the cross-fade pattern). As with
        // `AnimatedCrossFade`, the stack realization owns these fields.
        style.display = Display::Grid;
        style.align_items = AlignItems::Center;
        style.justify_items = JustifyItems::Center;
        style.justify_content = JustifyContent::Center;
        style.align_content = AlignContent::Center;
        let entity = style.spawn_node_entity(commands, parent);
        let has_initial_child = initial_child.is_some();
        let (current_entity, current_fade) = initial_child.map_or_else(
            || (None, TimedCurve::settled_at(1.0)),
            |child| {
                let layer = spawn_switcher_layer(commands, entity, 1.0);
                child.spawn_into(commands, Some(layer));
                (Some(layer), TimedCurve::settled_at(1.0))
            },
        );
        commands.entity(entity).insert(AnimatedSwitcherState {
            host: entity,
            current_entity,
            current_fade,
            outgoing: Vec::new(),
            duration_secs,
            reverse_duration_secs,
            switch_in_curve,
            switch_out_curve,
            current_key: if has_initial_child { initial_key } else { None },
            layout_builder,
        });
        attach_local_opacity(commands, entity, &style);
        entity
    }
}

#[cfg(test)]
mod tests {
    use super::AnimatedSwitcher;
    use crate::motion::curve::EasingCurve;

    #[test]
    fn switcher_defaults_to_linear_curves() {
        let switcher = AnimatedSwitcher::new(0.2);
        assert_eq!(switcher.switch_in_curve, EasingCurve::Linear);
        assert_eq!(switcher.switch_out_curve, EasingCurve::Linear);
    }
}

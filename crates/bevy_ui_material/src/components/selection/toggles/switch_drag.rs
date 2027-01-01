//! Pointer-drag handling of the Md3 switch (md-inputs WP-3/S2).
//!
//! Split out of `switch.rs` for the 1000-line limit: the drag session
//! component, the pure progress mapping, and the two observers.

use super::common::{Md3ToggleReactionDisc, finish_toggle_activation};
use super::switch::{
    Md3SwitchState, Md3SwitchThumb, Md3SwitchThumbIcon, SwitchVisuals, switch_disc_left,
    switch_icon_color_at_progress, switch_thumb_diameter, switch_thumb_icon_for_progress,
    switch_thumb_margin,
};
use super::transition::Md3SelectionTransition;
use crate::core::assets::Md3ButtonIcon;
use crate::foundations::theme::Md3Theme;
use bevy::ecs::component::Component;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::prelude::{Text, TextColor};
use bevy::ui::{BorderRadius, Node, Val};
use bevy_ui_foundation::{ControlledSync, PointerSpace};

/// Horizontal thumb travel between resting centres in logical pixels,
/// used as the drag denominator (WP-3/S2).
pub(super) const SWITCH_DRAG_TRAVEL_DP: f32 = 20.0;

/// Pointer-drag session of a rendered switch (WP-3/S2).
///
/// `start_checked`/`last_progress` drive the thumb-follow mapping;
/// `suppress_next_click` eats the native click that follows a drag
/// release so the commit is not toggled back.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3SwitchDragState {
    pub(super) start_checked: bool,
    pub(super) last_progress: f32,
    pub(super) active: bool,
    pub(super) suppress_next_click: bool,
    /// The drag runs along the thumb's axis. Flutter's horizontal drag
    /// recognizer then takes over the reaction (`switch.dart`,
    /// `_handleDragStart`), so the pressed look outlives the tap slop.
    pub(crate) horizontal: bool,
}

impl Default for Md3SwitchDragState {
    fn default() -> Self {
        Self {
            start_checked: false,
            last_progress: 0.0,
            active: false,
            suppress_next_click: false,
            horizontal: false,
        }
    }
}

/// Pure drag mapping for the switch thumb (WP-3/S2).
///
/// `delta_dp` is the pointer delta in dp; `sign` is
/// [`super::common::direction_sign`] (+1 LTR / -1 RTL). Returns the
/// logical progress and whether releasing now commits to `true`.
/// Flutter commits at progress ≥ 0.5 (`switch.dart:876-879,1077-1082`).
#[must_use]
pub(super) fn switch_drag_progress(start_checked: bool, delta_dp: f32, sign: f32) -> (f32, bool) {
    let start = f32::from(u8::from(start_checked));
    let progress = (start + sign * delta_dp / SWITCH_DRAG_TRAVEL_DP).clamp(0.0, 1.0);
    (progress, progress >= 0.5)
}

/// Follows the pointer horizontally while dragging the switch thumb
/// (WP-3/S2, Flutter `switch.dart:864-897`).
///
/// The first drag event of a press captures the resting checked value;
/// later events map the total distance through
/// [`switch_drag_progress`] (RTL-corrected via
/// [`super::common::direction_sign`]) and snap the transition progress
/// so the thumb tracks the pointer. The release observer commits.
#[allow(
    clippy::too_many_arguments,
    reason = "observer wiring; each query mirrors one switch facet"
)]
pub(super) fn on_switch_pointer_drag(
    mut drag: On<bevy::picking::events::PointerDrag>,
    mut drags: Query<&mut Md3SwitchDragState>,
    states: Query<&Md3SwitchState>,
    mut transitions: Query<&mut Md3SelectionTransition>,
    children: Query<&Children>,
    mut thumbs: Query<&mut Node, With<Md3SwitchThumb>>,
    mut reaction_discs: Query<
        &mut Node,
        (
            With<Md3ToggleReactionDisc>,
            bevy::ecs::query::Without<Md3SwitchThumb>,
        ),
    >,
    mut thumb_icons: Query<
        (&mut Text, &mut Md3ButtonIcon, &mut TextColor),
        With<Md3SwitchThumbIcon>,
    >,
    theme: Option<Res<Md3Theme>>,
    space: PointerSpace,
) {
    let entity = drag.entity;
    let Ok(state) = states.get(entity) else {
        return;
    };
    if state.disabled {
        return;
    }
    drag.propagate(false);
    let sign = theme.as_deref().map_or(1.0, super::common::direction_sign);
    let progress = {
        let Ok(mut drag_state) = drags.get_mut(entity) else {
            return;
        };
        if !drag_state.active {
            drag_state.active = true;
            drag_state.start_checked = state.checked;
            drag_state.last_progress = f32::from(u8::from(state.checked));
        }
        let distance = space.to_dp(drag.distance);
        drag_state.horizontal = distance.x.abs() >= distance.y.abs();
        let (progress, _) = switch_drag_progress(drag_state.start_checked, distance.x, sign);
        drag_state.last_progress = progress;
        progress
    };
    if let Ok(mut transition) = transitions.get_mut(entity) {
        transition.snap_progress(progress);
    }
    // Apply the dragged geometry immediately; the transition system
    // only repaints while a curve is in flight.
    let show_icons = state.show_icons;
    let diameter = switch_thumb_diameter(progress, show_icons);
    let margin = switch_thumb_margin(progress, show_icons, sign < 0.0);
    if let Ok(root_children) = children.get(entity) {
        for child in root_children.iter().copied() {
            if let Ok(mut node) = thumbs.get_mut(child) {
                node.width = Val::Px(diameter);
                node.height = Val::Px(diameter);
                node.border_radius = BorderRadius::all(Val::Px(diameter / 2.0));
                node.margin = margin;
            }
            if let Ok(mut node) = reaction_discs.get_mut(child) {
                node.left = Val::Px(switch_disc_left(margin, diameter));
            }
        }
    }
    // WP-26-2: the icon follows the dragged position (flips at 0.5,
    // like the commit threshold), not the still-uncommitted value.
    if show_icons {
        let (glyph, icon_id) = switch_thumb_icon_for_progress(progress);
        let scheme = theme.as_deref().map(Md3Theme::color_scheme);
        if let Ok(root_children) = children.get(entity) {
            for child in root_children.iter().copied() {
                let Ok(thumb_children) = children.get(child) else {
                    continue;
                };
                for icon_entity in thumb_children.iter().copied() {
                    if let Ok((mut text, mut icon, mut color)) = thumb_icons.get_mut(icon_entity) {
                        glyph.clone_into(&mut text.0);
                        icon.icon = icon_id.clone();
                        if let Some(scheme) = scheme.as_ref() {
                            color.0 = switch_icon_color_at_progress(scheme, progress, false);
                        }
                    }
                }
            }
        }
    }
}

/// Commits a switch drag at the 0.5 threshold (WP-3/S2) and arms the
/// click suppression for the native click that follows the release.
pub(super) fn on_switch_pointer_drag_end(
    drag_end: On<bevy::picking::events::PointerDragEnd>,
    mut switches: Query<(
        &mut Md3SwitchState,
        &mut Md3SwitchDragState,
        &Children,
        Option<&mut ControlledSync<bool>>,
    )>,
    mut visuals: SwitchVisuals,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let entity = drag_end.entity;
    let Ok((mut state, mut drag_state, children, mut sync)) = switches.get_mut(entity) else {
        return;
    };
    if !drag_state.active {
        return;
    }
    drag_state.active = false;
    drag_state.suppress_next_click = true;
    // Single source of truth: a switch disabled mid-drag (the state flag
    // flipped after `PointerDrag` started following the thumb) must not
    // commit on release. Repaint the resting value so the thumb snaps
    // back, eat the trailing click via the suppression above, and emit
    // nothing.
    if state.disabled {
        let scheme = theme.as_deref().map(Md3Theme::color_scheme);
        visuals.apply_visuals(
            entity,
            state.checked,
            state.error,
            state.show_icons,
            state.disabled,
            theme
                .as_deref()
                .is_some_and(|theme| theme.direction.is_rtl()),
            scheme.as_ref(),
            children,
            &mut commands,
        );
        return;
    }
    let committed = drag_state.last_progress >= 0.5;
    let previous = state.checked;
    let checked = state.set_checked(committed);
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    visuals.apply_visuals(
        entity,
        checked,
        state.error,
        state.show_icons,
        state.disabled,
        theme
            .as_deref()
            .is_some_and(|theme| theme.direction.is_rtl()),
        scheme.as_ref(),
        children,
        &mut commands,
    );
    finish_toggle_activation(
        sync.as_deref_mut(),
        checked,
        checked != previous,
        &mut commands,
        |commands| commands.trigger((*state).toggled_event(entity)),
    );
}

#[cfg(test)]
mod tests {
    use super::{SWITCH_DRAG_TRAVEL_DP, switch_drag_progress};

    #[test]
    fn drag_commit_threshold_and_rtl_sign() {
        // Flutter commits at progress >= 0.5 (`switch.dart:876-879`):
        // half the 20 dp travel from off commits on, less snaps back.
        let half = SWITCH_DRAG_TRAVEL_DP / 2.0;
        assert_eq!(switch_drag_progress(false, half, 1.0), (0.5, true));
        assert!(
            !switch_drag_progress(false, half - 1.0, 1.0).1,
            "below half travel snaps back"
        );
        // RTL mirrors the physical delta: dragging left commits on.
        assert_eq!(switch_drag_progress(false, -half, -1.0), (0.5, true));
        assert_eq!(
            switch_drag_progress(true, half, 1.0),
            (1.0, true),
            "progress clamps at the ends"
        );
        assert_eq!(switch_drag_progress(true, half, -1.0), (0.5, true));
    }
}

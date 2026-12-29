//! Shared modal sliding-tap geometry, divider hiding, and pointer
//! observers for the alert dialog actions row and the action sheet's
//! action column / Cancel card.
//!
//! Split from `shared.rs` for the 1,000-line budget (WP-28-1): the
//! press/release fill paints, the enabled-only action rects, the
//! adjacent-divider hidden rule (`cupertino/dialog.dart:1853-1858,
//! 2076-2088`; CUP-37), the slide-target Selection haptic, and the
//! drag-end re-hit-test live here while the shared modal scaffolding
//! (action spec, barrier/dismiss contract, spring state) stays in
//! `shared.rs`.

use super::shared::{
    CupertinoHairline, TRANSPARENT_FILL, divider_paint_color, logical_node_size, theme_color,
};
use crate::foundation::PointerSpace;
use crate::foundations::colors::CupertinoDynamicColor;
use crate::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use crate::foundations::theme::{CupertinoBgColor, CupertinoThemeData};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Vec2;
use bevy::picking::events::{
    PointerCancel, PointerDrag, PointerDragEnd, PointerPress, PointerRelease,
};
use bevy::ui::{BackgroundColor, BorderRadius, ComputedNode, CornerRadius, UiGlobalTransform, Val};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{EasingCurve, SpringScalar};
use std::time::Duration;

const fn non_negative(v: f32) -> f32 {
    if v > 0.0 { v } else { 0.0 }
}

pub(super) const fn pressed_corner_radius(
    top_left: f32,
    top_right: f32,
    bottom_right: f32,
    bottom_left: f32,
) -> BorderRadius {
    BorderRadius {
        top_left: CornerRadius::circular(Val::Px(non_negative(top_left))),
        top_right: CornerRadius::circular(Val::Px(non_negative(top_right))),
        bottom_right: CornerRadius::circular(Val::Px(non_negative(bottom_right))),
        bottom_left: CornerRadius::circular(Val::Px(non_negative(bottom_left))),
    }
}

/// Pressed-fill radius of one modal action in a row/stack: the
/// card clip radius on the corners the fill touches (`first` /
/// `last` at the ends, top only when `top_edge`), square at
/// interior corners. `rtl` mirrors a horizontal row.
#[allow(
    clippy::too_many_arguments,
    reason = "one flag per layout fact the radius needs"
)]
pub(super) const fn modal_pressed_radius(
    index: usize,
    last: usize,
    horizontal: bool,
    rtl: bool,
    top_edge: bool,
    r: f32,
) -> BorderRadius {
    let (first, is_last) = (index == 0, index == last);
    if !horizontal {
        return match (first, is_last) {
            (true, true) => pressed_corner_radius(
                if top_edge { r } else { 0.0 },
                if top_edge { r } else { 0.0 },
                r,
                r,
            ),
            (true, false) => {
                if top_edge {
                    pressed_corner_radius(r, r, 0.0, 0.0)
                } else {
                    BorderRadius::ZERO
                }
            }
            (false, true) => pressed_corner_radius(0.0, 0.0, r, r),
            (false, false) => BorderRadius::ZERO,
        };
    }
    match (first, is_last) {
        (true, true) => pressed_corner_radius(
            if top_edge { r } else { 0.0 },
            if top_edge { r } else { 0.0 },
            r,
            r,
        ),
        (true, false) => {
            if rtl {
                pressed_corner_radius(0.0, if top_edge { r } else { 0.0 }, r, 0.0)
            } else {
                pressed_corner_radius(if top_edge { r } else { 0.0 }, 0.0, 0.0, r)
            }
        }
        (false, true) => {
            if rtl {
                pressed_corner_radius(if top_edge { r } else { 0.0 }, 0.0, 0.0, r)
            } else {
                pressed_corner_radius(0.0, if top_edge { r } else { 0.0 }, r, 0.0)
            }
        }
        (false, false) => BorderRadius::ZERO,
    }
}

/// Marker contract the shared press/release observers need: the
/// `enabled` gate and the pressed fill colour.
pub(super) trait ModalActionMarker: Component {
    /// Whether the action reacts to input.
    fn enabled(&self) -> bool;
    /// Fill painted while the action is pressed.
    const PRESSED_COLOR: CupertinoDynamicColor;

    /// Per-instance pressed fill; defaults to
    /// [`Self::PRESSED_COLOR`]. The action sheet overrides it so the
    /// separated Cancel card paints Flutter's distinct cancel pressed
    /// colour (`0xFFECECEC`/`0xFF494949`, `cupertino/dialog.dart:143-147`)
    /// instead of the main-card pressed fill.
    fn pressed_color(&self) -> CupertinoDynamicColor {
        Self::PRESSED_COLOR
    }
}

/// Colours of a modal action-row divider that hides while an adjacent
/// action is pressed (`_Divider` in Flutter's dialog/action-sheet action
/// lists: `hidden: pressedIndex == actionIndex - 1 || pressedIndex ==
/// actionIndex`, `cupertino/dialog.dart:1853-1858,2076-2088`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ModalActionDividerColors {
    /// Idle separator colour.
    pub(super) normal: CupertinoDynamicColor,
    /// Surface colour painted while an adjacent action is pressed.
    pub(super) hidden: CupertinoDynamicColor,
    /// The painted neighbour surface (flattened opaque dynamic
    /// colour): what the kit line actually blends over.
    pub(super) surface_backdrop: CupertinoDynamicColor,
    /// Flutter's bare backdrop behind the divider strip (the
    /// dimmed/saturated page between the neighbours' own
    /// translucent backgrounds).
    pub(super) backdrop: CupertinoDynamicColor,
}

/// Advances one fixed-duration leg and reports whether progress
/// changed. The spring value carries the eased progress and its
/// velocity reads `0`, so the settled checks (`value` within epsilon
/// of `target` at rest) fire exactly at completion.
#[must_use]
pub(super) fn advance_timed_leg(
    progress_spring: &mut SpringScalar,
    timed_from: f32,
    timed_elapsed_secs: &mut f32,
    duration: Duration,
    dt_secs: f32,
    reduced_motion: bool,
    curve: EasingCurve,
) -> bool {
    let before = progress_spring.value.clamp(0.0, 1.0);
    let target = progress_spring.target;
    if reduced_motion {
        progress_spring.value = target;
        progress_spring.velocity = 0.0;
        *timed_elapsed_secs = duration.as_secs_f32();
        return progress_spring.value.clamp(0.0, 1.0).to_bits() != before.to_bits();
    }
    if dt_secs.is_finite() && dt_secs > 0.0 {
        *timed_elapsed_secs += dt_secs;
    }
    let total = duration.as_secs_f32();
    let local = if total > 0.0 {
        (*timed_elapsed_secs / total).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let eased = curve.ease(local);
    progress_spring.value = (target - timed_from).mul_add(eased, timed_from);
    progress_spring.velocity = 0.0;
    if local >= 1.0 {
        progress_spring.value = target;
    }
    progress_spring.value.clamp(0.0, 1.0).to_bits() != before.to_bits()
}

/// Observer: pressing a modal action paints its pressed fill, records it
/// as the container's sliding-press target, and hides only the dividers
/// adjacent to it (`pressedIndex`, `cupertino/dialog.dart:1853-1858`).
/// The colour comes from the marker's [`ModalActionMarker::PRESSED_COLOR`].
///
/// The selection haptic is deliberately *not* fired here: Flutter's
/// `didEnter` only vibrates when `!fromPointerDown` (a slide entering a
/// new target), never on the initial press (`cupertino/dialog.dart:
/// 1653-1661,2162-2166`; CUP-37). The slide state also ensures a
/// following drag over the same action is not mistaken for a new slide
/// target.
pub(super) fn on_modal_action_pointer_press<M: ModalActionMarker, C: ModalSlideContainer>(
    press: On<PointerPress>,
    actions: Query<&M>,
    parents: Query<&ChildOf>,
    containers: Query<&Children>,
    mut slide_containers: Query<&mut C>,
    dividers: Query<&ModalActionDividerColors>,
    hairlines: Query<&CupertinoHairline>,
    computed_nodes: Query<&ComputedNode>,
    theme: Option<Res<CupertinoThemeData>>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut bindings: Query<&mut CupertinoBgColor>,
) {
    let Ok(action) = actions.get(press.entity) else {
        return;
    };
    if !action.enabled() {
        return;
    }
    let pressed = action.pressed_color();
    let color = theme_color(theme.as_deref(), &pressed);
    if let Ok(mut background) = backgrounds.get_mut(press.entity) {
        background.0 = color;
    }
    if let Ok(mut binding) = bindings.get_mut(press.entity) {
        *binding = CupertinoBgColor(pressed);
    }
    let Some(container) = nearest_modal_slide_container(press.entity, &parents, &slide_containers)
    else {
        return;
    };
    if let Ok(mut marker) = slide_containers.get_mut(container) {
        marker.set_sliding_pressed(Some(press.entity));
    }
    paint_modal_action_dividers(
        container,
        Some(press.entity),
        &containers,
        &actions,
        &dividers,
        &hairlines,
        &computed_nodes,
        theme.as_deref(),
        &mut backgrounds,
        &mut bindings,
    );
}

/// Shared release/cancel restoration for the sliding tap: paints the
/// event action (when one is targeted) back to its idle fill, clears the
/// container's `sliding_pressed` marker, restores any previously painted
/// target, and restores the action-row dividers. It never triggers
/// `Activate`: Flutter's `_onCancel` runs `didLeave` on every current
/// target without `didConfirm` (`cupertino/dialog.dart:983-988`;
/// CUP-101).
#[allow(
    clippy::too_many_arguments,
    reason = "restoration resolution queries for slide container, actions, dividers, and paints"
)]
fn restore_modal_action_pointer<M: ModalActionMarker, C: ModalSlideContainer>(
    entity: Entity,
    action_to_restore: Option<Entity>,
    actions: &Query<&M>,
    parents: &Query<&ChildOf>,
    containers: &Query<&Children>,
    slide_containers: &mut Query<&mut C>,
    dividers: &Query<&ModalActionDividerColors>,
    hairlines: &Query<&CupertinoHairline>,
    computed_nodes: &Query<&ComputedNode>,
    theme: Option<&CupertinoThemeData>,
    backgrounds: &mut Query<&mut BackgroundColor>,
    bindings: &mut Query<&mut CupertinoBgColor>,
) {
    if let Some(action) = action_to_restore {
        paint_modal_action_fill(action, false, actions, theme, backgrounds, bindings);
    }
    let Some(container) = nearest_modal_slide_container(entity, parents, slide_containers) else {
        return;
    };
    let previous = {
        let Ok(mut marker) = slide_containers.get_mut(container) else {
            return;
        };
        let previous = marker.sliding_pressed();
        marker.set_sliding_pressed(None);
        previous
    };
    if let Some(previous) = previous
        && Some(previous) != action_to_restore
    {
        paint_modal_action_fill(previous, false, actions, theme, backgrounds, bindings);
    }
    paint_modal_action_dividers(
        container,
        None,
        containers,
        actions,
        dividers,
        hairlines,
        computed_nodes,
        theme,
        backgrounds,
        bindings,
    );
}

/// Observer: releasing a modal action restores the transparent idle fill,
/// clears the container's sliding-press target and restores the
/// action-row dividers.
pub(super) fn on_modal_action_pointer_release<M: ModalActionMarker, C: ModalSlideContainer>(
    release: On<PointerRelease>,
    actions: Query<&M>,
    parents: Query<&ChildOf>,
    containers: Query<&Children>,
    mut slide_containers: Query<&mut C>,
    dividers: Query<&ModalActionDividerColors>,
    hairlines: Query<&CupertinoHairline>,
    computed_nodes: Query<&ComputedNode>,
    theme: Option<Res<CupertinoThemeData>>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut bindings: Query<&mut CupertinoBgColor>,
) {
    let Ok(action) = actions.get(release.entity) else {
        return;
    };
    if !action.enabled() {
        return;
    }
    restore_modal_action_pointer::<M, C>(
        release.entity,
        Some(release.entity),
        &actions,
        &parents,
        &containers,
        &mut slide_containers,
        &dividers,
        &hairlines,
        &computed_nodes,
        theme.as_deref(),
        &mut backgrounds,
        &mut bindings,
    );
}

/// Observer: a cancelled pointer restores a pressed modal action exactly
/// like release (idle fill, adjacent dividers, cleared `sliding_pressed`)
/// but never activates it (CUP-101; Flutter's `_onCancel` runs `didLeave`
/// on every target without `didConfirm`).
pub(super) fn on_modal_action_pointer_cancel<M: ModalActionMarker, C: ModalSlideContainer>(
    cancel: On<PointerCancel>,
    actions: Query<&M>,
    parents: Query<&ChildOf>,
    containers: Query<&Children>,
    mut slide_containers: Query<&mut C>,
    dividers: Query<&ModalActionDividerColors>,
    hairlines: Query<&CupertinoHairline>,
    computed_nodes: Query<&ComputedNode>,
    theme: Option<Res<CupertinoThemeData>>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut bindings: Query<&mut CupertinoBgColor>,
) {
    let Ok(action) = actions.get(cancel.entity) else {
        return;
    };
    if !action.enabled() {
        return;
    }
    restore_modal_action_pointer::<M, C>(
        cancel.entity,
        Some(cancel.entity),
        &actions,
        &parents,
        &containers,
        &mut slide_containers,
        &dividers,
        &hairlines,
        &computed_nodes,
        theme.as_deref(),
        &mut backgrounds,
        &mut bindings,
    );
}

/// Observer for a `PointerCancel` targeted at an actions container (or
/// bubbling up from an action): clears the container's sliding-press
/// target, restores its fill and the adjacent dividers without activating
/// anything (CUP-101).
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for slide container, actions, dividers, and paints"
)]
pub(super) fn on_modal_actions_pointer_cancel<C: ModalSlideContainer, A: ModalActionMarker>(
    cancel: On<PointerCancel>,
    parents: Query<&ChildOf>,
    containers: Query<&Children>,
    mut slide_containers: Query<&mut C>,
    actions: Query<&A>,
    dividers: Query<&ModalActionDividerColors>,
    hairlines: Query<&CupertinoHairline>,
    computed_nodes: Query<&ComputedNode>,
    theme: Option<Res<CupertinoThemeData>>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut bindings: Query<&mut CupertinoBgColor>,
) {
    restore_modal_action_pointer::<A, C>(
        cancel.entity,
        None,
        &actions,
        &parents,
        &containers,
        &mut slide_containers,
        &dividers,
        &hairlines,
        &computed_nodes,
        theme.as_deref(),
        &mut backgrounds,
        &mut bindings,
    );
}

/// Registers the shared sliding-tap container observers on an actions
/// container or Cancel card: drag highlight, drag-end confirmation, and
/// pointer-cancel restoration (CUP-101).
pub(super) fn observe_modal_slide_container<C: ModalSlideContainer, A: ModalActionMarker>(
    commands: &mut Commands,
    entity: Entity,
) {
    commands
        .entity(entity)
        .observe(on_modal_actions_pointer_drag::<C, A>)
        .observe(on_modal_actions_pointer_drag_end::<C, A>)
        .observe(on_modal_actions_pointer_cancel::<C, A>);
}

/// Slide-target container contract for the shared sliding-tap observers:
/// the alert dialog's actions row and the action sheet's actions column
/// (and the separated Cancel card) each remember the action a
/// sliding-tap drag currently presses, so release can confirm it.
pub(super) trait ModalSlideContainer:
    Component<Mutability = bevy::ecs::component::Mutable>
{
    /// The action currently pressed by a sliding-tap drag, if any.
    fn sliding_pressed(&self) -> Option<Entity>;

    /// Records the action a sliding-tap drag currently presses.
    fn set_sliding_pressed(&mut self, pressed: Option<Entity>);
}

/// Returns the action whose logical rect (`center`, `size`) contains
/// `position`, if any — the hit test behind Flutter's sliding tap
/// (`_SlidingTapGestureRecognizer`, `cupertino/dialog.dart:882-990`).
/// `position` is in dp, the space of the rects; callers convert the
/// window pointer position with `PointerSpace::to_dp` first. The
/// caller passes rects from [`modal_action_rects`], which already
/// excludes disabled actions, so a disabled action can never be the
/// sliding-tap target.
#[must_use]
pub(super) fn modal_action_at_position(
    rects: &[(Entity, Vec2, Vec2)],
    position: Vec2,
) -> Option<Entity> {
    rects.iter().find_map(|(entity, center, size)| {
        let half = *size * 0.5;
        let inside = position.x >= center.x - half.x
            && position.x <= center.x + half.x
            && position.y >= center.y - half.y
            && position.y <= center.y + half.y;
        inside.then_some(*entity)
    })
}

/// Logical rects of every *enabled* action button under `container`.
///
/// Disabled actions are filtered out (their marker stays spawned for
/// painting, but no sliding-tap drag may press or confirm one), which
/// is the single gate both the dialog and the action sheet share.
pub(super) fn modal_action_rects<A: ModalActionMarker>(
    container: Entity,
    containers: &Query<&Children>,
    actions: &Query<&A>,
    nodes: &Query<(&ComputedNode, &UiGlobalTransform)>,
) -> Vec<(Entity, Vec2, Vec2)> {
    let Ok(children) = containers.get(container) else {
        return Vec::new();
    };
    let mut rects = Vec::new();
    for child in children {
        let Ok(action) = actions.get(*child) else {
            continue;
        };
        if !action.enabled() {
            continue;
        }
        let Ok((computed, transform)) = nodes.get(*child) else {
            continue;
        };
        let Some(size) = logical_node_size(computed) else {
            continue;
        };
        let inverse = computed.inverse_scale_factor;
        let inverse = positive_or(inverse, 1.0);
        rects.push((*child, transform.translation * inverse, size));
    }
    rects
}

/// Nearest slide-container ancestor (or self) of `entity`.
fn nearest_modal_slide_container<C: ModalSlideContainer>(
    entity: Entity,
    parents: &Query<&ChildOf>,
    containers: &Query<&mut C>,
) -> Option<Entity> {
    let mut current = Some(entity);
    while let Some(candidate) = current {
        if containers.get(candidate).is_ok() {
            return Some(candidate);
        }
        current = parents.get(candidate).ok().map(ChildOf::parent);
    }
    None
}

/// Repaints one modal action's pressed/idle fill for the sliding tap.
/// The pressed colour comes from the action marker (the action sheet's
/// Cancel card paints its distinct pressed fill); idle is transparent.
fn paint_modal_action_fill<A: ModalActionMarker>(
    action: Entity,
    pressed: bool,
    actions: &Query<&A>,
    theme: Option<&CupertinoThemeData>,
    backgrounds: &mut Query<&mut BackgroundColor>,
    bindings: &mut Query<&mut CupertinoBgColor>,
) {
    let color = if pressed {
        actions
            .get(action)
            .map_or(A::PRESSED_COLOR, ModalActionMarker::pressed_color)
    } else {
        TRANSPARENT_FILL
    };
    let resolved = theme_color(theme, &color);
    if let Ok(mut background) = backgrounds.get_mut(action) {
        background.0 = resolved;
    }
    if let Ok(mut binding) = bindings.get_mut(action) {
        *binding = CupertinoBgColor(color);
    }
}

/// Paints the action-row dividers of `container`: a divider is hidden
/// into its surface colour only when the currently pressed action is
/// one of its direct neighbours, mirroring Flutter's
/// `hidden: pressedIndex == actionIndex - 1 || pressedIndex ==
/// actionIndex` (`cupertino/dialog.dart:1853-1858,2076-2088`). Every
/// other divider is restored to its normal separator colour (CUP-37).
fn paint_modal_action_dividers<A: ModalActionMarker>(
    container: Entity,
    pressed: Option<Entity>,
    containers: &Query<&Children>,
    actions: &Query<&A>,
    dividers: &Query<&ModalActionDividerColors>,
    hairlines: &Query<&CupertinoHairline>,
    computed_nodes: &Query<&ComputedNode>,
    theme: Option<&CupertinoThemeData>,
    backgrounds: &mut Query<&mut BackgroundColor>,
    bindings: &mut Query<&mut CupertinoBgColor>,
) {
    let Ok(children) = containers.get(container) else {
        return;
    };
    let child_list: Vec<Entity> = children.iter().copied().collect();
    for (position, child) in child_list.iter().enumerate() {
        let Ok(colors) = dividers.get(*child) else {
            continue;
        };
        let previous_action = child_list[..position]
            .iter()
            .rev()
            .copied()
            .find(|candidate| actions.get(*candidate).is_ok());
        let next_action = child_list[position + 1..]
            .iter()
            .copied()
            .find(|candidate| actions.get(*candidate).is_ok());
        let hidden = pressed.is_some_and(|pressed| {
            previous_action == Some(pressed) || next_action == Some(pressed)
        });
        let color = if hidden { colors.hidden } else { colors.normal };
        // Idle dividers paint at their antialiased coverage (the
        // 0.3 dp rule raised to one physical pixel), matching the
        // hairline sync's correction for the frames between paints.
        let resolved = if hidden {
            theme_color(theme, &color)
        } else if let Some(theme) = theme {
            let thickness_dp = hairlines
                .get(*child)
                .map_or(1.0, |hairline| hairline.thickness_dp);
            let inverse = computed_nodes
                .get(*child)
                .map_or(1.0, |computed| computed.inverse_scale_factor);
            divider_paint_color(theme, colors, thickness_dp, inverse)
        } else {
            theme_color(theme, &color)
        };
        if let Ok(mut background) = backgrounds.get_mut(*child) {
            background.0 = resolved;
        }
        if let Ok(mut binding) = bindings.get_mut(*child) {
            *binding = CupertinoBgColor(color);
        }
    }
}

/// Observer: dragging over a modal actions container moves the pressed
/// fill to the enabled action under the pointer — Flutter's sliding
/// tap, where the user presses elsewhere and slides onto a button
/// before releasing (`cupertino/dialog.dart:832-835,1002-1027`). The
/// activation itself fires on drag end in
/// [`on_modal_actions_pointer_drag_end`]. Disabled actions are never
/// painted: their rects are excluded by [`modal_action_rects`].
///
/// Entering a new slide target (the target changed and is some enabled
/// action) ticks the Selection haptic, mirroring Flutter's
/// `didEnter(fromPointerDown: false)` (`cupertino/dialog.dart:
/// 1653-1661,2162-2166`); direct presses do not tick it. The action-row
/// dividers adjacent to the target hide just like the pressed action in
/// Flutter's `pressedIndex` model.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for slide container, actions, dividers, and paints"
)]
pub(super) fn on_modal_actions_pointer_drag<C: ModalSlideContainer, A: ModalActionMarker>(
    drag: On<PointerDrag>,
    parents: Query<&ChildOf>,
    containers: Query<&Children>,
    mut slide_containers: Query<&mut C>,
    actions: Query<&A>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    dividers: Query<&ModalActionDividerColors>,
    hairlines: Query<&CupertinoHairline>,
    computed_nodes: Query<&ComputedNode>,
    theme: Option<Res<CupertinoThemeData>>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut bindings: Query<&mut CupertinoBgColor>,
    mut commands: Commands,
    space: PointerSpace,
) {
    let Some(container) = nearest_modal_slide_container(drag.entity, &parents, &slide_containers)
    else {
        return;
    };
    let rects = modal_action_rects(container, &containers, &actions, &nodes);
    let target = modal_action_at_position(&rects, space.to_dp(drag.pointer.position));
    let previous = {
        let Ok(mut marker) = slide_containers.get_mut(container) else {
            return;
        };
        let previous = marker.sliding_pressed();
        marker.set_sliding_pressed(target);
        previous
    };
    if previous != target {
        if let Some(previous) = previous {
            paint_modal_action_fill(
                previous,
                false,
                &actions,
                theme.as_deref(),
                &mut backgrounds,
                &mut bindings,
            );
        }
        if let Some(target) = target {
            paint_modal_action_fill(
                target,
                true,
                &actions,
                theme.as_deref(),
                &mut backgrounds,
                &mut bindings,
            );
            commands.trigger(CupertinoHapticRequested::new(
                target,
                CupertinoHapticKind::Selection,
            ));
        }
        paint_modal_action_dividers(
            container,
            target,
            &containers,
            &actions,
            &dividers,
            &hairlines,
            &computed_nodes,
            theme.as_deref(),
            &mut backgrounds,
            &mut bindings,
        );
    }
}

/// Observer: ending a sliding-tap drag activates the enabled action
/// under the pointer (`didConfirm`, `cupertino/dialog.dart:2280-2283`)
/// and restores its fill and the action-row dividers.
///
/// Activation goes through `bevy_ui_widgets::Activate` only: the
/// containment observer (`super::on_containment_action_activated`)
/// translates it into `CupertinoDialogActionActivated`, so a sliding
/// release produces exactly one semantic activation — never a direct
/// event plus a translated one. The end position is re-hit-tested
/// against the enabled action rects (Flutter's `_onEnd` calls
/// `_updateDrag` at the final pointer position before confirming,
/// `cupertino/dialog.dart:1094-1102`); there is no fallback to a
/// remembered press target. A disabled target cannot be hit because its
/// rect is filtered out.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for slide container, actions, dividers, and paints"
)]
pub(super) fn on_modal_actions_pointer_drag_end<C: ModalSlideContainer, A: ModalActionMarker>(
    end: On<PointerDragEnd>,
    parents: Query<&ChildOf>,
    containers: Query<&Children>,
    mut slide_containers: Query<&mut C>,
    actions: Query<&A>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    dividers: Query<&ModalActionDividerColors>,
    hairlines: Query<&CupertinoHairline>,
    computed_nodes: Query<&ComputedNode>,
    theme: Option<Res<CupertinoThemeData>>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut bindings: Query<&mut CupertinoBgColor>,
    mut commands: Commands,
    space: PointerSpace,
) {
    let Some(container) = nearest_modal_slide_container(end.entity, &parents, &slide_containers)
    else {
        return;
    };
    let rects = modal_action_rects(container, &containers, &actions, &nodes);
    let target = modal_action_at_position(&rects, space.to_dp(end.pointer.position));
    let previous = {
        let Ok(mut marker) = slide_containers.get_mut(container) else {
            return;
        };
        let previous = marker.sliding_pressed();
        marker.set_sliding_pressed(None);
        previous
    };
    if let Some(previous) = previous {
        paint_modal_action_fill(
            previous,
            false,
            &actions,
            theme.as_deref(),
            &mut backgrounds,
            &mut bindings,
        );
    }
    paint_modal_action_dividers(
        container,
        None,
        &containers,
        &actions,
        &dividers,
        &hairlines,
        &computed_nodes,
        theme.as_deref(),
        &mut backgrounds,
        &mut bindings,
    );
    let Some(target) = target else {
        return;
    };
    paint_modal_action_fill(
        target,
        false,
        &actions,
        theme.as_deref(),
        &mut backgrounds,
        &mut bindings,
    );
    commands.trigger(bevy::ui_widgets::Activate { entity: target });
}

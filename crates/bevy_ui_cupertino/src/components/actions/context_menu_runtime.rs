//! Runtime observers and step systems for `CupertinoContextMenu`
//! and button press fades: opening, preview, drag, and placement.

use super::{
    BackgroundColor, BorderRadius, CUPERTINO_CONTEXT_MENU_DRAG_PADDING_DP,
    CUPERTINO_CONTEXT_MENU_PRESSED_COLOR, CUPERTINO_CONTEXT_MENU_PREVIEW_SECS,
    CUPERTINO_CONTEXT_MENU_PREVIEW_SHADOW_ALPHA, CUPERTINO_CONTEXT_MENU_PREVIEW_SHADOW_BLUR_DP,
    CUPERTINO_CONTEXT_MENU_PREVIEW_SHADOW_SPREAD_DP, CUPERTINO_CONTEXT_MENU_REFERENCE_HEIGHT_DP,
    CUPERTINO_CONTEXT_MENU_SCRIM_OPACITY, ChildOf, Children, Color, Commands, ComputedNode,
    ContextMenuActionOwner, ContextMenuPortalOwner, CupertinoActivated, CupertinoButtonState,
    CupertinoContextMenu, CupertinoContextMenuAction, CupertinoContextMenuScaledText,
    CupertinoContextMenuState, CupertinoContextMenuTextKind, CupertinoThemeData, Entity,
    GestureActivated, GestureLongPressed, GestureSecondaryTapped, GestureState,
    GestureTapCancelled, GestureTapDown, GestureTapUp, HashSet, K_TOUCH_SLOP, Node, On,
    OverlayPortal, PointerDrag, PointerDragEnd, PointerDragStart, PointerMove, PositionType, Query,
    Res, Time, UiGlobalTransform, UiMotionConfig, UiOpacity, UiTransform, Val, Val2, Vec2,
    context_menu_barrier_color, ease_in_back, ease_out_back,
};
use crate::CupertinoButton;
use crate::components::shared::{
    TextScaleInputs, effective_letter_spacing, effective_line_height, effective_text_style,
    project_text_color, project_text_font, scaled_size_for_factor, style_binding_color,
    sync_text_style_decorations, write_letter_spacing,
};
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use crate::foundations::scope::{scoped_reduced_motion_or, scoped_theme};
use crate::foundations::theme::{CupertinoBgColor, CupertinoIconColor, CupertinoTextColor};
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut, Mut};
use bevy::ecs::query::{Added, Changed, With, Without};
use bevy::text::{FontWeight, LetterSpacing};
use bevy::ui::BoxShadow;
use bevy_ui_foundation::flutter_box_shadow;
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{PointerSpace, SafeAreaInsets, TickerGate};

/// Writes one field only when it differs, so that a resting menu does
/// not mark the component as changed.
fn write_if_neq<T, U: PartialEq>(target: &mut Mut<T>, field: fn(&mut T) -> &mut U, value: U) {
    target.reborrow().map_unchanged(field).set_if_neq(value);
}

/// Requests the opt-in Heavy haptic tick for a menu open (Flutter
/// `context_menu.dart:398-399`, behind `enableHapticFeedback`).
fn tick_menu_open(commands: &mut Commands, entity: Entity, menu: &CupertinoContextMenu) {
    if menu.enable_haptic_feedback {
        commands.trigger(CupertinoHapticRequested::new(
            entity,
            CupertinoHapticKind::Heavy,
        ));
    }
}

/// Opens the context menu on keyboard/accessibility activation of the
/// anchored (focused) surface: `GestureActivated` is what the gesture
/// detector raises for Enter/Space and semantic activation, so a focused
/// anchor opens exactly like a long press — the timeline starts and the
/// portal shows at the anchor.
pub(super) fn on_context_menu_activated(
    activated: On<GestureActivated>,
    mut menus: Query<(&CupertinoContextMenu, &mut CupertinoContextMenuState)>,
    mut portals: Query<&mut OverlayPortal>,
    mut commands: Commands,
) {
    let Ok((menu, mut state)) = menus.get_mut(activated.entity) else {
        return;
    };
    if menu.disabled {
        return;
    }
    tick_menu_open(&mut commands, activated.entity, menu);
    state.begin_open();
    state.portal_shown = true;
    if let Ok(mut portal) = portals.get_mut(state.portal) {
        portal.show();
    }
}

/// Opens the context menu on a long press.
///
/// In a real hold the preview has already been growing since tap-down
/// ([`on_context_menu_tap_down`]); this keeps the timeline running and shows
/// the portal so an external dismiss during the preview is detected. A
/// long press delivered without a preceding tap-down (headless triggers)
/// starts the timeline here as before.
pub(super) fn on_context_menu_long_press(
    long_press: On<GestureLongPressed>,
    mut menus: Query<(&CupertinoContextMenu, &mut CupertinoContextMenuState)>,
    mut portals: Query<&mut OverlayPortal>,
    mut commands: Commands,
) {
    let Ok((menu, mut state)) = menus.get_mut(long_press.entity) else {
        return;
    };
    if menu.disabled || !menu.trigger.opens_on_long_press() {
        return;
    }
    tick_menu_open(&mut commands, long_press.entity, menu);
    state.begin_open();
    state.portal_shown = true;
    if let Ok(mut portal) = portals.get_mut(state.portal) {
        portal.show();
    }
}

/// Opens the context menu on a secondary (right) click.
pub(super) fn on_context_menu_secondary_click(
    click: On<GestureSecondaryTapped>,
    mut menus: Query<(&CupertinoContextMenu, &mut CupertinoContextMenuState)>,
    mut portals: Query<&mut OverlayPortal>,
    mut commands: Commands,
) {
    let Ok((menu, mut state)) = menus.get_mut(click.entity) else {
        return;
    };
    if menu.disabled || !menu.trigger.opens_on_secondary_click() {
        return;
    }
    tick_menu_open(&mut commands, click.entity, menu);
    state.begin_open();
    state.portal_shown = true;
    if let Ok(mut portal) = portals.get_mut(state.portal) {
        portal.show();
    }
}

/// Starts the preview scale at tap-down, like Flutter's `_onTapDown`
/// forwarding the decoy controller before the recognizer accepts.
pub(super) fn on_context_menu_tap_down(
    down: On<GestureTapDown>,
    mut menus: Query<(&CupertinoContextMenu, &mut CupertinoContextMenuState)>,
) {
    let Ok((menu, mut state)) = menus.get_mut(down.entity) else {
        return;
    };
    if menu.disabled || !menu.trigger.opens_on_long_press() {
        return;
    }
    if state.closing || state.timeline >= CUPERTINO_CONTEXT_MENU_PREVIEW_SECS {
        return;
    }
    state.begin_preview_hold();
}

/// Cancels the preview hold when the held press drags past touch slop
/// (Flutter's tap recognizer rejects the press, disarming the decoy; past
/// the acceptance midpoint [`CupertinoContextMenuState::end_preview_hold`]
/// leaves the opening running).
pub(super) fn on_context_menu_pointer_move(
    moved: On<PointerMove>,
    gestures: Query<&GestureState>,
    mut menus: Query<&mut CupertinoContextMenuState>,
    space: PointerSpace,
) {
    let position = space.to_dp(moved.pointer.position);
    let Ok(mut state) = menus.get_mut(moved.entity) else {
        return;
    };
    if !state.preview_hold {
        return;
    }
    let travel = gestures.get(moved.entity).map_or(0.0, |gesture| {
        space
            .to_dp(Vec2::new(gesture.travel, 0.0))
            .x
            .max(position.distance(space.to_dp(gesture.press_position)))
    });
    if travel > K_TOUCH_SLOP {
        let _ = state.end_preview_hold();
    }
}

/// Reverses the preview on an early release (listener in
/// [`CupertinoContextMenuState::end_preview_hold`]).
pub(super) fn on_context_menu_tap_up(
    up: On<GestureTapUp>,
    mut menus: Query<&mut CupertinoContextMenuState>,
) {
    if let Ok(mut state) = menus.get_mut(up.entity) {
        let _ = state.end_preview_hold();
    }
}

/// Reverses the preview when the press is cancelled.
pub(super) fn on_context_menu_tap_cancelled(
    cancelled: On<GestureTapCancelled>,
    mut menus: Query<&mut CupertinoContextMenuState>,
) {
    if let Ok(mut state) = menus.get_mut(cancelled.entity) {
        let _ = state.end_preview_hold();
    }
}

/// Resolves a portal-subtree entity to the context-menu anchor owning it.
fn context_menu_anchor_for(
    entity: Entity,
    owners: &Query<&ContextMenuPortalOwner>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    let mut current = Some(entity);
    for _ in 0..1024 {
        let entity = current?;
        if let Ok(owner) = owners.get(entity) {
            return Some(owner.anchor);
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    None
}

/// Screen height for drag normalisation: the portal's laid-out height when
/// available, otherwise the documented headless fallback.
fn context_menu_max_drag_distance(nodes: &Query<&ComputedNode>, portal: Entity) -> f32 {
    if let Ok(computed) = nodes.get(portal) {
        let scale = computed.inverse_scale_factor;
        let scale = positive_or(scale, 1.0);
        let height = computed.size().y * scale;
        if height.is_finite() && height > 0.0 {
            return height;
        }
    }
    CUPERTINO_CONTEXT_MENU_REFERENCE_HEIGHT_DP
}

/// Starts a swipe pan on the open menu (`_onPanStart`).
pub(super) fn on_context_menu_drag_start(
    start: On<PointerDragStart>,
    owners: Query<&ContextMenuPortalOwner>,
    parents: Query<&ChildOf>,
    mut menus: Query<&mut CupertinoContextMenuState>,
) {
    let Some(anchor) = context_menu_anchor_for(start.entity, &owners, &parents) else {
        return;
    };
    if let Ok(mut state) = menus.get_mut(anchor) {
        let _ = state.begin_drag();
    }
}

/// Tracks a swipe pan (`_onPanUpdate`, plus the recognizer velocity the
/// fling decision needs).
pub(super) fn on_context_menu_drag(
    drag: On<PointerDrag>,
    time: Option<Res<Time>>,
    owners: Query<&ContextMenuPortalOwner>,
    parents: Query<&ChildOf>,
    mut menus: Query<&mut CupertinoContextMenuState>,
    nodes: Query<&ComputedNode>,
    space: PointerSpace,
) {
    let delta = space.to_dp(drag.delta);
    let distance = space.to_dp(drag.distance);
    let Some(anchor) = context_menu_anchor_for(drag.entity, &owners, &parents) else {
        return;
    };
    let Ok(mut state) = menus.get_mut(anchor) else {
        return;
    };
    if state.is_dragging() {
        let dt = time.as_deref().map_or_default(Time::delta_secs);
        if dt.is_finite() && dt > 0.0 && delta.y.is_finite() {
            let sample = delta.y / dt;
            state.record_drag_velocity(sample);
        }
    }
    let max_distance = context_menu_max_drag_distance(&nodes, state.portal);
    let _ = state.drag_update(distance, max_distance);
}

/// Ends a swipe pan (`_onPanEnd`): dismisses along the reverse timeline or
/// springs back home.
pub(super) fn on_context_menu_drag_end(
    end: On<PointerDragEnd>,
    owners: Query<&ContextMenuPortalOwner>,
    parents: Query<&ChildOf>,
    mut menus: Query<&mut CupertinoContextMenuState>,
) {
    let Some(anchor) = context_menu_anchor_for(end.entity, &owners, &parents) else {
        return;
    };
    if let Ok(mut state) = menus.get_mut(anchor) {
        let velocity_y = state.drag_velocity_y;
        let _ = state.drag_end(velocity_y);
    }
}

/// Emits [`CupertinoActivated`] for the action and starts the reverse close
/// animation (the portal is hidden by the step system once the timeline
/// reaches zero).
pub(super) fn on_context_menu_action_activated(
    activated: On<GestureActivated>,
    actions: Query<(&CupertinoContextMenuAction, &ContextMenuActionOwner)>,
    mut commands: Commands,
) {
    let Ok((action, _owner)) = actions.get(activated.entity) else {
        return;
    };
    if action.disabled {
        return;
    }
    commands.trigger(CupertinoActivated {
        entity: activated.entity,
    });
    // Flutter's CupertinoContextMenuAction tap only invokes onPressed; the
    // route is dismissed by barrier taps / swipe / Escape, not by the
    // action itself (context_menu_action.dart:111 `onTap: widget.onPressed`).
}

/// Paints one action row's pressed fill (or restores the sheet fill)
/// for the tap-down/up observers below.
fn paint_context_menu_action_pressed(
    row: Entity,
    pressed: bool,
    theme: Option<&CupertinoThemeData>,
    backgrounds: &mut Query<&mut BackgroundColor>,
) {
    let color = if pressed {
        theme.map_or(CUPERTINO_CONTEXT_MENU_PRESSED_COLOR.color, |theme| {
            theme.resolved_color(&CUPERTINO_CONTEXT_MENU_PRESSED_COLOR)
        })
    } else {
        Color::NONE
    };
    if let Ok(mut background) = backgrounds.get_mut(row) {
        background.0 = color;
    }
}

/// Observer: tap-down on an enabled action row paints Flutter's
/// pressed row colour (`_kBackgroundColorPressed`,
/// `cupertino/context_menu_action.dart:52-55,68-82`).
pub(super) fn on_context_menu_action_tap_down(
    down: On<GestureTapDown>,
    actions: Query<&CupertinoContextMenuAction>,
    theme: Option<Res<CupertinoThemeData>>,
    mut backgrounds: Query<&mut BackgroundColor>,
) {
    let Ok(action) = actions.get(down.entity) else {
        return;
    };
    if !action.disabled {
        paint_context_menu_action_pressed(down.entity, true, theme.as_deref(), &mut backgrounds);
    }
}

/// Observer: tap-up on an action row restores the idle fill.
pub(super) fn on_context_menu_action_tap_up(
    up: On<GestureTapUp>,
    actions: Query<&CupertinoContextMenuAction>,
    mut backgrounds: Query<&mut BackgroundColor>,
) {
    if actions.get(up.entity).is_ok() {
        paint_context_menu_action_pressed(up.entity, false, None, &mut backgrounds);
    }
}

/// Observer: a cancelled tap on an action row restores the idle fill.
pub(super) fn on_context_menu_action_tap_cancelled(
    cancelled: On<GestureTapCancelled>,
    actions: Query<&CupertinoContextMenuAction>,
    mut backgrounds: Query<&mut BackgroundColor>,
) {
    if actions.get(cancelled.entity).is_ok() {
        paint_context_menu_action_pressed(cancelled.entity, false, None, &mut backgrounds);
    }
}

// ── Systems & plugin ────────────────────────────────────────────────────

/// Advances every button's press/release fade and mirrors it into
/// [`UiOpacity`].
///
/// Without a [`Time`] resource (fully headless hosts) the fade snaps to its
/// target so the state machine always makes progress. Under reduced motion
/// (`CupertinoThemeData::reduced_motion` or [`UiMotionConfig`]) every fade
/// snaps instantly.
pub fn step_cupertino_button_fades_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    mut buttons: Query<(
        Entity,
        &mut CupertinoButtonState,
        Option<&mut UiOpacity>,
        Option<&CupertinoButton>,
        Option<&CupertinoBgColor>,
    )>,
    changed_buttons: Query<(), Changed<CupertinoButton>>,
    button_children: Query<&Children>,
    // Label and icon children are distinct spawn entities carrying
    // exactly one binding kind each (see `button.rs` spawn); the
    // `Without`/`With` pair makes the two `TextColor` accesses
    // provably disjoint (the theme colour sync partitions its
    // text/icon queries the same way).
    mut text_bindings: Query<
        (
            &mut CupertinoTextColor,
            Option<&mut bevy::prelude::TextColor>,
        ),
        Without<CupertinoIconColor>,
    >,
    mut icon_bindings: Query<
        (
            &mut CupertinoIconColor,
            Option<&mut bevy::prelude::TextColor>,
        ),
        With<CupertinoIconColor>,
    >,
    // WP-26-5/CUP-F02: fades and the primary refresh resolve through
    // the nearest scope governing each button.
    scopes: Query<&crate::foundations::colors::CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
    ticker_gate: TickerGate,
) {
    let delta = time
        .as_ref()
        .map_or(f32::INFINITY, |time| time.delta_secs());
    // Label/icon font sizes are owned by
    // `sync_cupertino_button_fonts_system` (WP-3/C-03), which
    // resolves the subtree scale per label; this step no longer
    // writes fonts.
    let theme_changed = theme.as_ref().is_some_and(DetectChanges::is_changed);
    let theme_ref = theme.as_deref();
    for (entity, mut state, opacity, button, bg_binding) in &mut buttons {
        let rm = scoped_reduced_motion_or(
            entity,
            theme.as_deref().is_some_and(|theme| theme.reduced_motion),
            &scopes,
            &parents,
        ) || motion
            .as_deref()
            .is_some_and(|motion| motion.reduced_motion);
        // `TickerMode` gate (WP-27-3/C-L16, WP-29-1/ANIM-15): a muted
        // button accrues its fade clock without opacity or colour
        // writes and jumps to the wall-clock fade on resume.
        if !ticker_gate.allows(entity) {
            state.advance_muted(delta, rm);
            continue;
        }
        if state.advance(delta, rm) {
            // The state machine holds Flutter's sRGB opacity; the
            // rendered UiOpacity is re-solved against the scaffold
            // backdrop (see `solved_fade_opacity`) so the linear
            // blend lands on Flutter's FadeTransition result.
            let rendered_opacity = match (theme_ref, button) {
                (Some(theme), Some(button)) => {
                    let scoped_snapshot = scoped_theme(entity, theme, &scopes, &parents);
                    super::button_solve::solved_fade_opacity(
                        button,
                        &scoped_snapshot,
                        state.opacity,
                    )
                }
                _ => state.opacity,
            };
            if let Some(mut opacity) = opacity {
                opacity.0 = rendered_opacity;
            } else {
                commands
                    .entity(entity)
                    .try_insert(UiOpacity(rendered_opacity));
            }
        }
        // Primary-colour refresh: the button's background/foreground
        // bindings copied the *value* of `theme.primary_color` at
        // spawn, so a runtime primary change must re-derive them
        // from the retained `CupertinoButton` spec (variant +
        // explicit overrides) — the theme colour sync alone only
        // re-resolves the copied value. Theme-change frames only.
        // Also re-project on `Changed<CupertinoButton>`: a runtime
        // mutation of `disabled` (or other retained spec fields) must
        // refresh the copied background/foreground bindings even when
        // the theme itself did not change this frame.
        let button_changed = changed_buttons.contains(entity);
        if (theme_changed || button_changed)
            && let (Some(theme), Some(button)) = (theme_ref, button)
        {
            // WP-26-5/CUP-F02: the refresh derives from the nearest
            // scope snapshot governing this button, not only the
            // global theme.
            let scoped_snapshot = scoped_theme(entity, theme, &scopes, &parents);
            match button.resolved_background(&scoped_snapshot) {
                Some(background) => {
                    let resolved = scoped_snapshot.resolved_color(&background);
                    commands
                        .entity(entity)
                        .try_insert((CupertinoBgColor(background), BackgroundColor(resolved)));
                }
                None if bg_binding.is_some() => {
                    commands
                        .entity(entity)
                        .try_remove::<CupertinoBgColor>()
                        .try_insert(BackgroundColor(Color::NONE));
                }
                None => {}
            }
            let foreground = super::button_solve::solved_foreground(button, &scoped_snapshot);
            let resolved_foreground = scoped_snapshot.resolved_color(&foreground);
            if let Ok(children) = button_children.get(entity) {
                for child in children.iter().copied() {
                    if let Ok((mut binding, mut text_color)) = text_bindings.get_mut(child) {
                        binding.0 = foreground;
                        if let Some(text_color) = text_color.as_deref_mut() {
                            text_color.0 = resolved_foreground;
                        }
                    } else if let Ok((mut binding, mut text_color)) = icon_bindings.get_mut(child) {
                        binding.0 = foreground;
                        if let Some(text_color) = text_color.as_deref_mut() {
                            text_color.0 = resolved_foreground;
                        }
                    }
                }
            }
        }
    }
}

/// Logical `(center, size)` of a laid-out UI node, or `None` without a
/// usable layout pass (headless hosts, zero-size nodes).
fn logical_ui_rect(computed: &ComputedNode, transform: &UiGlobalTransform) -> Option<(Vec2, Vec2)> {
    let scale = computed.inverse_scale_factor;
    let scale = positive_or(scale, 1.0);
    let size = computed.size() * scale;
    let center = transform.translation * scale;
    if size.x.is_finite()
        && size.y.is_finite()
        && center.x.is_finite()
        && center.y.is_finite()
        && size.x > 0.0
        && size.y > 0.0
    {
        Some((center, size))
    } else {
        None
    }
}

/// Where the anchor sits on the screen (`_ContextMenuLocation`,
/// `cupertino/context_menu.dart:86,414-430`): centred when the screen
/// centre divides the child and is within a quarter of its width,
/// otherwise left or right of the screen centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContextMenuLocation {
    /// The child divides the screen centre and its centre is within a
    /// quarter of the child's width of the screen centre.
    Center,
    /// The child is not centred and its centre is at or left of the
    /// screen centre.
    Left,
    /// The child is not centred and its centre is right of the screen
    /// centre.
    Right,
}

/// Resolves the [`ContextMenuLocation`] of a child rect against the
/// full screen width (Flutter's `_contextMenuLocation` reads
/// `MediaQuery.widthOf`, `cupertino/context_menu.dart:414-430`).
fn context_menu_location(
    screen_min_x: f32,
    screen_size: Vec2,
    child_center: Vec2,
    child_size: Vec2,
) -> ContextMenuLocation {
    let screen_center_x = screen_size.x.mul_add(0.5, screen_min_x);
    let child_w = child_size.x.max(0.0);
    let halves = child_w * 0.5;
    let divides_screen_center =
        child_center.x - halves < screen_center_x && child_center.x + halves > screen_center_x;
    if divides_screen_center && (screen_center_x - child_center.x).abs() <= child_w * 0.25 {
        ContextMenuLocation::Center
    } else if child_center.x > screen_center_x {
        ContextMenuLocation::Right
    } else {
        ContextMenuLocation::Left
    }
}

/// Whether the screen counts as landscape (Flutter's `Orientation`:
/// landscape iff width exceeds height,
/// `cupertino/context_menu.dart:856-874` consumes the same split).
const fn context_menu_is_landscape(screen_size: Vec2) -> bool {
    screen_size.x > screen_size.y
}

/// Final sheet centre beside the preview, in absolute screen
/// coordinates, or `None` for degenerate/non-finite geometry.
///
/// Mirrors `_ContextMenuAlignedChildrenDelegate.performLayout`
/// (`cupertino/context_menu.dart:1458-1542`) inside the safe-area
/// bounds.
///
/// Flutter lays the group out in `screenBounds` = screen minus
/// `MediaQuery.padding` (`:1211-1216`) inside a `SafeArea` (`:1308`),
/// so the group clamps between `bounds_min + _kPadding` and the
/// bounds' far edge instead of the raw screen edges.
///
/// In landscape the preview and sheet sit side by side as a group
/// centred in the bounds (sheet after the preview, unless the preview
/// is right of centre, in which case the sheet goes first).
///
/// In portrait the sheet sits below the preview, horizontally aligned
/// by the preview's location (centred on it, or flush with its
/// left/right edge).
///
/// All inputs are layout (untransformed) rects.
fn context_menu_sheet_desired_center(
    screen_min: Vec2,
    screen_size: Vec2,
    safe_area: SafeAreaInsets,
    child_center: Vec2,
    child_size: Vec2,
    sheet_size: Vec2,
) -> Option<Vec2> {
    const PADDING: f32 = CUPERTINO_CONTEXT_MENU_DRAG_PADDING_DP;
    let values = [
        screen_min,
        screen_size,
        child_center,
        child_size,
        sheet_size,
    ];
    if !values
        .iter()
        .all(|value| value.x.is_finite() && value.y.is_finite())
        || screen_size.x <= 0.0
        || screen_size.y <= 0.0
        || sheet_size.x <= 0.0
        || sheet_size.y <= 0.0
    {
        return None;
    }
    let insets = SafeAreaInsets::new(
        safe_area.top,
        safe_area.right,
        safe_area.bottom,
        safe_area.left,
    );
    let bounds_min = Vec2::new(screen_min.x + insets.left, screen_min.y + insets.top);
    let bounds_size = Vec2::new(
        screen_size.x - insets.left - insets.right,
        screen_size.y - insets.top - insets.bottom,
    );
    let child_w = child_size.x.max(0.0);
    let child_h = child_size.y.max(0.0);
    let child_center_rel = child_center - bounds_min;
    let location = context_menu_location(screen_min.x, screen_size, child_center, child_size);
    let desired_rel = if context_menu_is_landscape(screen_size) {
        // Landscape: preview and sheet side by side, group centred.
        let bounds_center = bounds_size * 0.5;
        let total_w = child_w + sheet_size.x + PADDING;
        let group_left = total_w
            .mul_add(-0.5, bounds_center.x)
            .clamp(PADDING, (bounds_size.x - total_w).max(PADDING));
        let total_h = child_h.max(sheet_size.y);
        let group_top = total_h
            .mul_add(-0.5, bounds_center.y)
            .clamp(PADDING, bounds_size.y.max(PADDING));
        let menu_left = if location == ContextMenuLocation::Right {
            group_left
        } else {
            group_left + child_w + PADDING
        };
        Vec2::new(
            sheet_size.x.mul_add(0.5, menu_left),
            sheet_size.y.mul_add(0.5, group_top),
        )
    } else {
        // Portrait: sheet below the preview.
        let total_w = child_w + PADDING;
        let total_h = child_h + sheet_size.y + PADDING;
        let group_left = child_w
            .mul_add(-0.5, child_center_rel.x)
            .clamp(PADDING, (bounds_size.x - total_w).max(PADDING));
        let group_top =
            (child_center_rel.y - child_h).clamp(PADDING, (bounds_size.y - total_h).max(PADDING));
        let second_child_dx = match location {
            ContextMenuLocation::Center => sheet_size.x.mul_add(-0.5, child_w * 0.5),
            ContextMenuLocation::Right => child_w - sheet_size.x,
            ContextMenuLocation::Left => 0.0,
        };
        Vec2::new(
            sheet_size.x.mul_add(0.5, group_left + second_child_dx),
            sheet_size.y.mul_add(0.5, group_top + child_h + PADDING),
        )
    };
    let desired = desired_rel + bounds_min;
    if desired.x.is_finite() && desired.y.is_finite() {
        Some(desired)
    } else {
        None
    }
}

/// Centre of the sheet rect the popup slide starts from (Flutter's
/// `_getSheetRectBegin`, `cupertino/context_menu.dart:850-874`).
///
/// In portrait the sheet's top edge starts at the child's bottom edge
/// (centred on, flush left with, or flush right with the child by
/// location).
///
/// In landscape it starts at the child's top edge.
///
/// The child rect is the original (unscaled) anchor rect, matching
/// Flutter's `childRectOriginal` (`:899-903`).
fn context_menu_sheet_begin_center(
    screen_min: Vec2,
    screen_size: Vec2,
    child_center: Vec2,
    child_size: Vec2,
    sheet_size: Vec2,
) -> Vec2 {
    let location = context_menu_location(screen_min.x, screen_size, child_center, child_size);
    let landscape = context_menu_is_landscape(screen_size);
    let child_left = child_size.x.max(0.0).mul_add(-0.5, child_center.x);
    let child_right = child_size.x.max(0.0).mul_add(0.5, child_center.x);
    let child_bottom = child_size.y.max(0.0).mul_add(0.5, child_center.y);
    let child_top = child_size.y.max(0.0).mul_add(-0.5, child_center.y);
    let (target_x, target_y, dx) = match (landscape, location) {
        (false, ContextMenuLocation::Center) => (child_center.x, child_bottom, sheet_size.x * 0.5),
        (false, ContextMenuLocation::Right) => (child_right, child_bottom, sheet_size.x),
        (false, ContextMenuLocation::Left) => (child_left, child_bottom, 0.0),
        (true, ContextMenuLocation::Center) => (child_center.x, child_top, sheet_size.x * 0.5),
        (true, ContextMenuLocation::Right) => (child_right, child_top, sheet_size.x),
        (true, ContextMenuLocation::Left) => (child_left, child_top, 0.0),
    };
    Vec2::new(
        sheet_size.x.mul_add(0.5, target_x - dx),
        sheet_size.y.mul_add(0.5, target_y),
    )
}

/// Sheet slide translation for the popup phase.
///
/// Flutter's sheet rect
/// tween from `_getSheetRectBegin` to the final rect
/// (`cupertino/context_menu.dart:905-913`), chained with `easeOutBack`
/// opening / `easeInBack` closing (`:786-799`).
///
/// Returns the remaining
/// `begin - final` delta scaled by `1 - eased`, so the sheet starts
/// exactly at its begin rect and settles on the final rect; zero once
/// the popup completes.
fn context_menu_sheet_slide(
    state: &CupertinoContextMenuState,
    screen_min: Vec2,
    screen_size: Vec2,
    child_center: Vec2,
    child_size: Vec2,
    sheet_size: Vec2,
    final_center: Vec2,
) -> Vec2 {
    let popup = state.popup_progress();
    if popup >= 1.0 {
        return Vec2::ZERO;
    }
    let begin_center = context_menu_sheet_begin_center(
        screen_min,
        screen_size,
        child_center,
        child_size,
        sheet_size,
    );
    let delta = begin_center - final_center;
    if !delta.x.is_finite() || !delta.y.is_finite() {
        return Vec2::ZERO;
    }
    let eased = if state.closing {
        ease_in_back(popup)
    } else {
        ease_out_back(popup)
    };
    delta * (1.0 - eased)
}

/// Translation that moves Bevy's centre-pivoted `UiTransform` scale
/// onto the alignment `pivot` returned by
/// [`context_menu_sheet_pivot`].
///
/// Bevy has no transform origin and
/// scales about the node centre, so scaling about a point offset by
/// `(pivot - 0.5) * size` from the centre needs the compensation
/// `(1 - scale) * (pivot - 0.5) * size` (the same top-pivot
/// compensation the covered-sheet scale uses,
/// `components/containment/sheet_state.rs`).
fn context_menu_sheet_pivot_translation(pivot: Vec2, scale: f32, sheet_size: Vec2) -> Vec2 {
    Vec2::new(
        (1.0 - scale) * (pivot.x - 0.5) * sheet_size.x,
        (1.0 - scale) * (pivot.y - 0.5) * sheet_size.y,
    )
}

/// `UiTransform` origin (pivot) of the sheet scale, mirroring
/// `getSheetAlignment` (`cupertino/context_menu.dart:836-847`).
///
/// `topCenter` for a centred portrait preview, `topStart` for a left
/// (or centred landscape) preview and `topEnd` for a right preview,
/// with the directional start/end edges resolved against the theme
/// direction.
///
/// The pivot y is always the sheet's top edge.
fn context_menu_sheet_pivot(
    screen_min: Vec2,
    screen_size: Vec2,
    child_center: Vec2,
    child_size: Vec2,
    rtl: bool,
) -> Vec2 {
    let location = context_menu_location(screen_min.x, screen_size, child_center, child_size);
    let landscape = context_menu_is_landscape(screen_size);
    let start = if rtl { 1.0 } else { 0.0 };
    let end = if rtl { 0.0 } else { 1.0 };
    let x = match location {
        ContextMenuLocation::Center if !landscape => 0.5,
        ContextMenuLocation::Center | ContextMenuLocation::Left => start,
        ContextMenuLocation::Right => end,
    };
    Vec2::new(x, 0.0)
}

/// Advances every context menu's staged timeline.
///
/// Also advances any swipe-drag spring-back / sheet fade, painting the
/// anchor preview scale/radius/shadow, the sheet's absolute
/// `left`/`top` placement (final rect + popup slide + drag), its
/// scale/opacity around the alignment pivot, and the scrim alpha.
///
/// The system runs in `Update` before Bevy's layout pass, so the
/// absolute `left`/`top` writes below land in the same frame's layout
/// (the same ordering the foundation's anchored portal positioning
/// uses).
///
/// The `ComputedNode` rects it reads are the previous frame's
/// final layout, which has settled during the 800 ms preview long
/// before the sheet becomes visible in the popup phase.
///
/// An external dismiss (the overlay escape/scrim systems hiding the portal)
/// is detected and converted into the reverse close animation: the portal
/// is re-shown and only hidden once the timeline reaches zero.
///
/// A preview
/// that has not shown the portal yet (held press, released after the
/// acceptance midpoint) shows it when the popup phase begins, like Flutter
/// pushing the route when the decoy completes.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "cohesive ECS step system for the staged context-menu timeline"
)]
#[allow(
    private_interfaces,
    reason = "the crate-private TextScaleInputs bundle is the WP-3 gate input of this registered system"
)]
pub fn step_cupertino_context_menu_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    safe_area: Option<Res<SafeAreaInsets>>,
    mut menus: Query<(Entity, &mut CupertinoContextMenuState)>,
    mut portals: Query<(
        Entity,
        &mut OverlayPortal,
        &mut BackgroundColor,
        Option<&ContextMenuPortalOwner>,
    )>,
    mut transforms: Query<Option<&mut UiTransform>>,
    mut opacities: Query<Option<&mut UiOpacity>>,
    mut nodes: Query<&mut Node>,
    mut shadows: Query<&mut BoxShadow>,
    layout_nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    mut scaled_texts: Query<(
        Entity,
        &CupertinoContextMenuScaledText,
        &mut bevy::text::TextFont,
        Option<&mut LetterSpacing>,
        Option<&mut CupertinoTextColor>,
        Option<&mut bevy::prelude::TextColor>,
    )>,
    added_texts: Query<(), Added<CupertinoContextMenuScaledText>>,
    registry: Option<Res<CupertinoFontRegistry>>,
    mut scale_inputs: TextScaleInputs<'_, '_>,
    mut commands: Commands,
) {
    let delta = time
        .as_ref()
        .map_or(f32::INFINITY, |time| time.delta_secs());
    // CUP-22 live text scaling: preview and action-row fonts
    // re-derive from their bound base sizes whenever a scale input
    // changed (or a marked text entity was just spawned, the
    // `Added` correction the button font sync uses), resolved at
    // each marker's menu anchor via
    // `TextScaleInputs::factor(anchor, theme)` — the sheet lives in
    // the portal subtree, outside the anchor's ECS ancestry, so the
    // anchor is the entity whose subtree scalers Flutter would
    // resolve against. The marker query writes `TextFont` directly,
    // with no hierarchy assumptions (the preview surface carries no
    // `TextFont`, and the row lookup used to stop at the sheet
    // `ScrollView`'s content wrapper).
    let theme_changed = theme.as_ref().is_some_and(DetectChanges::is_changed);
    let scale_dirty = scale_inputs.dirty(
        theme_changed,
        theme
            .as_deref()
            .map(CupertinoThemeData::effective_text_scale),
    );
    let text_added = added_texts.iter().next().is_some();
    if (scale_dirty || text_added)
        && let Some(theme) = theme.as_deref()
    {
        // WP-26-5 (CUP-F01/F02/F05): the preview projects the whole
        // scoped `text` style (slant/features/variations/font/
        // weight/tracking, decorations, colour) plus the media
        // overrides; action labels/icons carry widget-owned styles,
        // so only the media overrides (`boldText`,
        // `letterSpacingOverride`) project onto them.
        let registry = registry.as_deref();
        let bold_text = scale_inputs.bold_text();
        let letter_override = scale_inputs.letter_spacing_override();
        let line_override = scale_inputs.line_height_override();
        for (entity, binding, mut font, mut spacing, mut text_binding, mut text_color) in
            &mut scaled_texts
        {
            let factor = scale_inputs.factor(binding.anchor, theme);
            let base_size = match binding.kind {
                // WP-24-7/CUP-F02: the preview style resolves through
                // the nearest scope governing the anchor (the sheet
                // lives outside the anchor's ancestry, like the
                // factor above).
                CupertinoContextMenuTextKind::Preview => {
                    scale_inputs
                        .text_theme_for(binding.anchor, theme)
                        .text
                        .font_size
                }
                CupertinoContextMenuTextKind::ActionLabel => 16.0,
                CupertinoContextMenuTextKind::ActionIcon => 21.0,
            };
            crate::components::shared::write_font_size_if_changed(
                &mut font,
                scaled_size_for_factor(base_size, factor),
            );
            match binding.kind {
                CupertinoContextMenuTextKind::Preview => {
                    let scoped_theme = scale_inputs.theme_for(binding.anchor, theme);
                    let style = effective_text_style(&scoped_theme.text_theme.text, &scoped_theme);
                    project_text_font(font.reborrow(), &style, bold_text, registry, None);
                    let tracking =
                        LetterSpacing::Px(effective_letter_spacing(&style, letter_override));
                    write_letter_spacing(&mut commands, entity, spacing.as_mut(), tracking);
                    if let (Some(binding_color), Some(color)) =
                        (text_binding.as_deref_mut(), text_color.as_deref_mut())
                    {
                        project_text_color(
                            binding_color,
                            color,
                            style_binding_color(&style),
                            &scoped_theme,
                        );
                    }
                    let line_height = effective_line_height(&style, line_override);
                    sync_text_style_decorations(
                        &mut commands,
                        entity,
                        &style,
                        &scoped_theme,
                        line_height,
                    );
                }
                CupertinoContextMenuTextKind::ActionLabel
                | CupertinoContextMenuTextKind::ActionIcon => {
                    if bold_text && font.weight != FontWeight::BOLD {
                        font.weight = FontWeight::BOLD;
                    }
                    if let Some(override_spacing) = letter_override {
                        let tracking = LetterSpacing::Px(override_spacing);
                        write_letter_spacing(&mut commands, entity, spacing.as_mut(), tracking);
                    }
                }
            }
        }
    }
    // Sheet scale pivot resolves its directional start/end edges
    // against the direction governing each anchor
    // (`AlignmentDirectional`, `cupertino/context_menu.dart:836-847`;
    // scoped per anchor, WP-26-5/CUP-F02).
    // Anchors alive this frame, for the orphan-portal cleanup below (the
    // portal lives at the window root, outside the anchor's subtree).
    let mut live_anchors: HashSet<Entity> = HashSet::new();
    for (anchor, _) in &mut menus {
        live_anchors.insert(anchor);
    }
    for (anchor, mut state) in &mut menus {
        let portal_open = portals
            .get(state.portal)
            .is_ok_and(|(_, portal, ..)| portal.open);
        if state.portal_shown && !state.closing && !portal_open {
            // Escape/scrim hid the portal underneath us: reverse instead.
            state.begin_close();
            if let Ok((_, mut portal, ..)) = portals.get_mut(state.portal) {
                portal.show();
            }
        }
        let was_mounted = state.is_mounted();
        let was_closing = state.closing;
        // WP-26-5/CUP-F02: reduced motion and the sheet pivot
        // direction resolve through the scope governing this anchor.
        let rm = scale_inputs.reduced_motion_for(anchor, theme.as_deref(), motion.as_deref());
        let rtl = theme
            .as_deref()
            .is_some_and(|root_theme| scale_inputs.direction_for(anchor, root_theme).is_rtl());
        // The advances report whether they wrote something. Calling them
        // through `Mut` would mark a resting menu as changed.
        let advancing = state.bypass_change_detection();
        let mut changed = advancing.advance(delta, rm);
        changed |= advancing.advance_drag_return(delta, rm);
        changed |= advancing.advance_drag_fling(delta, rm);
        changed |= advancing.advance_drag_sheet(delta, rm);
        if changed || advancing.closing != was_closing {
            state.set_changed();
        }
        if !state.closing
            && !state.portal_shown
            && state.timeline >= CUPERTINO_CONTEXT_MENU_PREVIEW_SECS
        {
            // Popup phase begins (decoy completed): show the modal portal.
            if let Ok((_, mut portal, ..)) = portals.get_mut(state.portal) {
                portal.show();
                state.portal_shown = true;
            }
        }
        if !changed && !was_mounted {
            continue;
        }
        // Refresh the safe-area-clamped open scale from layout before
        // painting: Flutter derives `_scaleFactor` from the child
        // rect against the view padding when the menu opens
        // (`_getScaleFactor`, clamped 1.02..=1.15, headless hosts keep
        // the default without a layout pass).
        {
            let early_child_rect = state
                .preview
                .and_then(|preview| layout_nodes.get(preview).ok())
                .and_then(|(computed, transform)| logical_ui_rect(computed, transform))
                .or_else(|| {
                    layout_nodes
                        .get(anchor)
                        .ok()
                        .and_then(|(computed, transform)| logical_ui_rect(computed, transform))
                });
            let early_portal_rect = layout_nodes
                .get(state.portal)
                .ok()
                .and_then(|(computed, transform)| logical_ui_rect(computed, transform));
            if let (Some((child_center, child_size)), Some((_, portal_size))) =
                (early_child_rect, early_portal_rect)
            {
                let open_scale = CupertinoContextMenuState::open_scale_for(
                    child_center - state.drag_offset,
                    child_size,
                    portal_size,
                    safe_area.as_deref().copied().unwrap_or_default(),
                );
                write_if_neq(&mut state, |state| &mut state.open_scale, open_scale);
            }
        }
        // Preview scale x drag scale, translated by the drag offset. The
        // transform lives on the preview element (Flutter scales only the
        // child, never the anchor surface around it — scaling a stretched
        // anchor grew the whole gallery card); without a preview label the
        // anchor itself carries it.
        let child_scale = state.child_scale() * state.drag_scale;
        let drag_translation =
            Val2::new(Val::Px(state.drag_offset.x), Val::Px(state.drag_offset.y));
        let preview_target = state.preview.unwrap_or(anchor);
        if let Ok(Some(mut transform)) = transforms.get_mut(preview_target) {
            write_if_neq(&mut transform, |t| &mut t.scale, Vec2::splat(child_scale));
            write_if_neq(&mut transform, |t| &mut t.translation, drag_translation);
        } else {
            let mut inserted = UiTransform::from_scale(Vec2::splat(child_scale));
            inserted.translation = drag_translation;
            commands.entity(preview_target).try_insert(inserted);
        }
        // Preview surface radius + end shadow, animated instead of
        // painted at full strength from frame 0: the shadow tweens in
        // over the preview phase (`DecorationTween` over
        // `Interval(0, animationOpensAt)`,
        // `cupertino/context_menu.dart:713-720`) and the radius over
        // the popup phase (`12 * animation.value`, `:461`). Builder
        // previews skip both tweens (CUP-23): Flutter's builder path
        // has no default `Container` decoration (`:730-735`), the
        // host subtree owns its corners/shadow.
        if let Some(surface) = state.preview
            && !state.has_custom_preview_builder
        {
            if let Ok(mut node) = nodes.get_mut(surface) {
                write_if_neq(
                    &mut node,
                    |node| &mut node.border_radius,
                    BorderRadius::all(Val::Px(state.preview_radius_dp())),
                );
            }
            let shadow_factor = state.preview_shadow_factor();
            let shadow_style = flutter_box_shadow(
                Color::srgba(
                    0.0,
                    0.0,
                    0.0,
                    CUPERTINO_CONTEXT_MENU_PREVIEW_SHADOW_ALPHA * shadow_factor,
                ),
                Vec2::new(0.0, 0.0),
                CUPERTINO_CONTEXT_MENU_PREVIEW_SHADOW_BLUR_DP * shadow_factor,
                CUPERTINO_CONTEXT_MENU_PREVIEW_SHADOW_SPREAD_DP * shadow_factor,
            );
            match shadows.get_mut(surface) {
                Ok(mut shadow) if shadow.0.first() != Some(&shadow_style) => {
                    match shadow.0.first_mut() {
                        Some(first) => *first = shadow_style,
                        None => shadow.0.push(shadow_style),
                    }
                }
                Ok(_) => {}
                Err(_) => {
                    commands
                        .entity(surface)
                        .try_insert(BoxShadow(vec![shadow_style]));
                }
            }
        }
        // Sheet placement: the final beside-the-preview rect (clamped
        // into the safe-area bounds) written as absolute `left`/`top`,
        // plus the popup slide (begin rect -> final rect) and the drag
        // translation. The `UiTransform` on the sheet then only carries
        // the scale around its alignment pivot — no flex-centred
        // layout position plus transform delta to strip back out.
        let sheet = state.sheet;
        let anchor_rect = layout_nodes
            .get(anchor)
            .ok()
            .and_then(|(computed, transform)| logical_ui_rect(computed, transform));
        let preview_rect = state
            .preview
            .and_then(|preview| layout_nodes.get(preview).ok())
            .and_then(|(computed, transform)| logical_ui_rect(computed, transform));
        let child_rect = preview_rect.or(anchor_rect);
        let sheet_rect = layout_nodes
            .get(sheet)
            .ok()
            .and_then(|(computed, transform)| logical_ui_rect(computed, transform));
        let portal_rect = layout_nodes
            .get(state.portal)
            .ok()
            .and_then(|(computed, transform)| logical_ui_rect(computed, transform));
        // Measured child centres include the preview's drag translation
        // (painted in its `UiTransform`); strip it back out. The sheet
        // size is its unscaled layout size (`ComputedNode` ignores the
        // sheet scale), and the desired centre is computed absolutely,
        // so no previous slide/placement translation compounds here.
        let sheet_scale = state.sheet_scale().max(0.0) * state.sheet_drag_factor;
        let sheet_pivot_translation = match (portal_rect, child_rect, sheet_rect) {
            (
                Some((portal_center, portal_size)),
                Some((child_center, child_size)),
                Some((_, sheet_size)),
            ) => {
                let screen_min = portal_center - portal_size * 0.5;
                let child_layout_center = child_center - state.drag_offset;
                let desired = context_menu_sheet_desired_center(
                    screen_min,
                    portal_size,
                    safe_area.as_deref().copied().unwrap_or_default(),
                    child_layout_center,
                    child_size,
                    sheet_size,
                );
                if let Some(desired) = desired {
                    let placement = desired - (screen_min + portal_size * 0.5);
                    write_if_neq(
                        &mut state,
                        |state| &mut state.sheet_placement_offset,
                        placement,
                    );
                    let slide = context_menu_sheet_slide(
                        &state,
                        screen_min,
                        portal_size,
                        child_layout_center,
                        child_size,
                        sheet_size,
                        desired,
                    );
                    write_if_neq(&mut state, |state| &mut state.sheet_slide_offset, slide);
                    if let Ok(mut node) = nodes.get_mut(sheet) {
                        write_if_neq(
                            &mut node,
                            |node| &mut node.position_type,
                            PositionType::Absolute,
                        );
                        write_if_neq(
                            &mut node,
                            |node| &mut node.left,
                            Val::Px(
                                f32::mul_add(sheet_size.x, -0.5, desired.x)
                                    + slide.x
                                    + state.drag_offset.x,
                            ),
                        );
                        write_if_neq(
                            &mut node,
                            |node| &mut node.top,
                            Val::Px(
                                f32::mul_add(sheet_size.y, -0.5, desired.y)
                                    + slide.y
                                    + state.drag_offset.y,
                            ),
                        );
                    }
                    Some(context_menu_sheet_pivot_translation(
                        context_menu_sheet_pivot(
                            screen_min,
                            portal_size,
                            child_layout_center,
                            child_size,
                            rtl,
                        ),
                        sheet_scale,
                        sheet_size,
                    ))
                } else {
                    None
                }
            }
            _ => None,
        };
        // Bevy scales about the centre (no transform origin), so the
        // sheet translation carries the pivot compensation that moves
        // the scale onto Flutter's alignment pivot.
        let sheet_translation = sheet_pivot_translation.unwrap_or_default();
        if let Ok(Some(mut transform)) = transforms.get_mut(sheet) {
            write_if_neq(&mut transform, |t| &mut t.scale, Vec2::splat(sheet_scale));
            write_if_neq(
                &mut transform,
                |t| &mut t.translation,
                Val2::new(Val::Px(sheet_translation.x), Val::Px(sheet_translation.y)),
            );
        } else {
            let mut inserted = UiTransform::from_scale(Vec2::splat(sheet_scale));
            inserted.translation =
                Val2::new(Val::Px(sheet_translation.x), Val::Px(sheet_translation.y));
            commands.entity(sheet).try_insert(inserted);
        }
        let sheet_opacity = state.sheet_opacity() * state.sheet_drag_factor;
        match opacities.get_mut(sheet) {
            Ok(Some(mut opacity)) => {
                write_if_neq(&mut opacity, |opacity| &mut opacity.0, sheet_opacity);
            }
            Ok(None) => {
                commands.entity(sheet).try_insert(UiOpacity(sheet_opacity));
            }
            Err(_) => {}
        }
        // Scrim fades in with the popup phase only (invisible during the
        // preview, like Flutter's barrier appearing with the route).
        let scrim_alpha = CUPERTINO_CONTEXT_MENU_SCRIM_OPACITY * state.sheet_opacity();
        if let Ok((_, _, mut background, _)) = portals.get_mut(state.portal) {
            write_if_neq(
                &mut background,
                |background| &mut background.0,
                context_menu_barrier_color(scrim_alpha),
            );
        }
        if was_closing
            && !state.is_mounted()
            && let Ok((_, mut portal, ..)) = portals.get_mut(state.portal)
        {
            portal.hide();
        }
    }
    // The portal lives at the window root, outside the anchor's subtree:
    // despawn it once its anchor is gone (gallery section/family rebuild)
    // instead of leaking a hidden — or worse, frozen-open — barrier.
    let mut portal_owners: Vec<(Entity, Option<Entity>)> = Vec::new();
    for (portal_entity, _, _, owner) in &mut portals {
        portal_owners.push((portal_entity, owner.map(|owner| owner.anchor)));
    }
    for (portal_entity, _) in portal_owners.extract_if(
        ..,
        |(_, anchor)| matches!(anchor, Some(anchor) if !live_anchors.contains(anchor)),
    ) {
        commands.entity(portal_entity).despawn();
    }
}

#[cfg(test)]
mod placement_tests {
    use super::{
        ContextMenuLocation, context_menu_location, context_menu_sheet_begin_center,
        context_menu_sheet_desired_center, context_menu_sheet_pivot,
        context_menu_sheet_pivot_translation,
    };
    use bevy::math::Vec2;
    use bevy_ui_foundation::SafeAreaInsets;

    fn desired(
        screen_size: Vec2,
        safe_area: SafeAreaInsets,
        child_center: Vec2,
        child_size: Vec2,
        sheet_size: Vec2,
    ) -> Vec2 {
        // `None` (degenerate geometry) collapses to zero so the
        // exact-centre assertions below fail loudly instead.
        context_menu_sheet_desired_center(
            Vec2::ZERO,
            screen_size,
            safe_area,
            child_center,
            child_size,
            sheet_size,
        )
        .unwrap_or_default()
    }

    /// Landscape (1280x900), preview left of centre: the sheet goes beside
    /// the preview, after it, in the screen-centred group
    /// (`cupertino/context_menu.dart:1514-1542`).
    #[test]
    fn landscape_places_sheet_after_left_preview() {
        let center = desired(
            Vec2::new(1280.0, 900.0),
            SafeAreaInsets::default(),
            Vec2::new(300.0, 450.0),
            Vec2::new(156.0, 84.0),
            Vec2::new(250.0, 86.0),
        );
        assert_eq!(center, Vec2::new(728.0, 450.0));
    }

    /// Landscape, preview right of centre: the sheet goes before it.
    #[test]
    fn landscape_places_sheet_before_right_preview() {
        let center = desired(
            Vec2::new(1280.0, 900.0),
            SafeAreaInsets::default(),
            Vec2::new(980.0, 450.0),
            Vec2::new(156.0, 84.0),
            Vec2::new(250.0, 86.0),
        );
        assert_eq!(center, Vec2::new(552.0, 450.0));
    }

    /// Portrait (400x800), preview centred: the sheet sits below it,
    /// centred on the preview.
    #[test]
    fn portrait_places_sheet_below_centered_preview() {
        let center = desired(
            Vec2::new(400.0, 800.0),
            SafeAreaInsets::default(),
            Vec2::new(200.0, 300.0),
            Vec2::new(156.0, 84.0),
            Vec2::new(250.0, 86.0),
        );
        assert_eq!(center, Vec2::new(200.0, 363.0));
    }

    /// A preview hugging the right edge: the safe-area clamp keeps the
    /// whole sheet inside the safe bounds (right inset 50 on a 400-wide
    /// screen leaves the bounds at x=350; with the 20 dp `_kPadding`
    /// the sheet's right edge lands at 330), where the same geometry
    /// without insets would paint it to x=380.
    #[test]
    fn safe_area_clamp_keeps_sheet_inside_bounds() {
        let insets = SafeAreaInsets::new(0.0, 50.0, 0.0, 0.0);
        let center = desired(
            Vec2::new(400.0, 800.0),
            insets,
            Vec2::new(320.0, 300.0),
            Vec2::new(156.0, 84.0),
            Vec2::new(250.0, 86.0),
        );
        assert_eq!(center, Vec2::new(205.0, 363.0));
        assert!(
            center.x + 125.0 <= 350.0 - 20.0 + 1e-6,
            "sheet right edge inside the safe bounds minus padding: {center}"
        );
        let unclamped = desired(
            Vec2::new(400.0, 800.0),
            SafeAreaInsets::default(),
            Vec2::new(320.0, 300.0),
            Vec2::new(156.0, 84.0),
            Vec2::new(250.0, 86.0),
        );
        assert_eq!(unclamped, Vec2::new(255.0, 363.0));
    }

    /// Degenerate geometry (no layout yet) yields no placement.
    #[test]
    fn degenerate_geometry_yields_none() {
        assert_eq!(
            context_menu_sheet_desired_center(
                Vec2::ZERO,
                Vec2::ZERO,
                SafeAreaInsets::default(),
                Vec2::new(10.0, 10.0),
                Vec2::new(10.0, 10.0),
                Vec2::new(250.0, 86.0),
            ),
            None
        );
    }

    /// Location resolution follows `_contextMenuLocation`
    /// (`cupertino/context_menu.dart:414-430`).
    #[test]
    fn location_follows_screen_center_rule() {
        let screen = Vec2::new(400.0, 800.0);
        assert_eq!(
            context_menu_location(0.0, screen, Vec2::new(200.0, 300.0), Vec2::new(156.0, 84.0)),
            ContextMenuLocation::Center
        );
        assert_eq!(
            context_menu_location(0.0, screen, Vec2::new(320.0, 300.0), Vec2::new(156.0, 84.0)),
            ContextMenuLocation::Right
        );
        assert_eq!(
            context_menu_location(0.0, screen, Vec2::new(80.0, 300.0), Vec2::new(156.0, 84.0)),
            ContextMenuLocation::Left
        );
    }

    /// Slide begin rects follow `_getSheetRectBegin`
    /// (`cupertino/context_menu.dart:850-874`): portrait starts at the
    /// child's bottom edge, landscape at its top edge, horizontally
    /// centred/flush by location.
    #[test]
    fn sheet_begin_center_follows_location_and_orientation() {
        // Portrait, right location: top edge flush with the child's
        // bottom-right corner.
        let begin = context_menu_sheet_begin_center(
            Vec2::ZERO,
            Vec2::new(400.0, 800.0),
            Vec2::new(300.0, 300.0),
            Vec2::new(100.0, 80.0),
            Vec2::new(250.0, 90.0),
        );
        assert_eq!(begin, Vec2::new(225.0, 385.0));
        // Landscape, centred location: top edge at the child's top
        // centre.
        let begin = context_menu_sheet_begin_center(
            Vec2::ZERO,
            Vec2::new(800.0, 400.0),
            Vec2::new(400.0, 200.0),
            Vec2::new(100.0, 80.0),
            Vec2::new(250.0, 90.0),
        );
        assert_eq!(begin, Vec2::new(400.0, 205.0));
    }

    /// Scale pivots follow `getSheetAlignment`
    /// (`cupertino/context_menu.dart:836-847`), resolving
    /// start/end against the text direction.
    #[test]
    fn sheet_pivot_follows_alignment_and_direction() {
        let portrait = Vec2::new(400.0, 800.0);
        let landscape = Vec2::new(800.0, 400.0);
        // Centred portrait: top-centre.
        assert_eq!(
            context_menu_sheet_pivot(
                Vec2::ZERO,
                portrait,
                Vec2::new(200.0, 300.0),
                Vec2::new(156.0, 84.0),
                false
            ),
            Vec2::new(0.5, 0.0)
        );
        // Right preview, LTR: top-end = right edge; RTL flips it left.
        assert_eq!(
            context_menu_sheet_pivot(
                Vec2::ZERO,
                portrait,
                Vec2::new(320.0, 300.0),
                Vec2::new(156.0, 84.0),
                false
            ),
            Vec2::new(1.0, 0.0)
        );
        assert_eq!(
            context_menu_sheet_pivot(
                Vec2::ZERO,
                portrait,
                Vec2::new(320.0, 300.0),
                Vec2::new(156.0, 84.0),
                true
            ),
            Vec2::new(0.0, 0.0)
        );
        // Centred landscape: top-start.
        assert_eq!(
            context_menu_sheet_pivot(
                Vec2::ZERO,
                landscape,
                Vec2::new(400.0, 200.0),
                Vec2::new(100.0, 80.0),
                false
            ),
            Vec2::new(0.0, 0.0)
        );
        // Centre-pivot compensation: at scale 0.5 a top-start pivot on a
        // 250x100 sheet shifts by (1-0.5) * (-0.5) * size on both axes;
        // a centred-x pivot only shifts vertically to the top edge.
        assert_eq!(
            context_menu_sheet_pivot_translation(Vec2::new(0.0, 0.0), 0.5, Vec2::new(250.0, 100.0)),
            Vec2::new(-62.5, -25.0)
        );
        assert_eq!(
            context_menu_sheet_pivot_translation(Vec2::new(0.5, 0.0), 0.5, Vec2::new(250.0, 100.0)),
            Vec2::new(0.0, -25.0)
        );
        // Full scale needs no compensation anywhere.
        assert_eq!(
            context_menu_sheet_pivot_translation(Vec2::new(1.0, 0.0), 1.0, Vec2::new(250.0, 100.0)),
            Vec2::ZERO
        );
    }
}

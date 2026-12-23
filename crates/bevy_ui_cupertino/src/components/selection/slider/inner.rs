//! Inner track entity of [`CupertinoSlider`](super::CupertinoSlider): the
//! spawn tree (padding root, inner track entity carrying Bevy's slider
//! components, track/thumb visuals inside it), the paint helper, and the
//! pointer/value observers that run on the inner entity.

use super::super::shared::{
    CupertinoControlPart, PartVisuals, pointer_local_x, selection_semantics_properties,
    text_direction_scoped,
};
use super::rtl::mirror_value;
use super::{
    CupertinoSlider, CupertinoSliderChangeEnded, CupertinoSliderChangeStarted,
    CupertinoSliderChanged, CupertinoSliderInner, CupertinoSliderState, CupertinoSliderSyncTracker,
    SLIDER_DEFAULT_WIDTH_DP, SLIDER_HEIGHT_DP, SLIDER_PADDING_DP, SLIDER_THUMB_DIAMETER_DP,
    SLIDER_TRACK_HEIGHT_DP, SLIDER_VELOCITY_THRESHOLD_EXTENTS_PER_SEC, sync_slider_accessibility,
};
use crate::foundation::{PointerSpace, SemanticsDecrement, SemanticsIncrement, SemanticsSetValue};
use crate::foundations::colors::CupertinoThemeScope;
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use crate::foundations::theme::{CupertinoBgColor, CupertinoThemeData};
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::FocusedInput;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::events::{
    PointerCancel, PointerDrag, PointerDragStart, PointerPress, PointerRelease,
};
use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::BackgroundColor;
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BorderRadius, BoxShadow, ComputedNode, InteractionDisabled, Node, PositionType,
    ShadowStyle, UiGlobalTransform, UiRect, Val,
};
use bevy::ui_widgets::{
    Button, Slider, SliderOrientation, SliderRange, SliderStep, SliderThumb, SliderValue,
    TrackClick, ValueChange,
};
use bevy_ui_foundation::{ControlledSync, KeyboardScrollExempt};

/// Spawns the slider subtree and returns the root entity.
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of the widget subtree and its observers"
)]
pub(super) fn spawn_slider(
    slider: &CupertinoSlider,
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) -> Entity {
    let mut state = CupertinoSliderState::new(slider.value);
    state.min = slider.min;
    state.max = slider.max;
    state.divisions = slider.divisions;
    state.disabled = slider.disabled;
    // Flutter defaults (`slider.dart:87-88,282-286`): the active track
    // follows the theme primary colour unless `activeColor` is set,
    // and the thumb is white unless `thumbColor` is set.
    state.active_color = slider.active_color.unwrap_or(theme.primary_color);
    state.active_color_from_theme = slider.active_color.is_none();
    state.thumb_color = slider.thumb_color;
    state.width = slider.width.unwrap_or(SLIDER_DEFAULT_WIDTH_DP);
    state.set_value(slider.value);
    // Bevy behavior state: `SliderValue` starts at the native mirror
    // image of the quantized logical value (identical in LTR, mirrored
    // in RTL — see `super::rtl`), `SliderStep` mirrors the Cupertino
    // keyboard step (one division, or 10 % of the range).
    // `SliderPrecision` is deliberately not inserted: Bevy rounds to
    // decimal places, which cannot express division quantization, and
    // continuous Cupertino sliders are unrounded —
    // [`CupertinoSliderState::quantize`] stays authoritative.
    // `TrackClick::Drag` matches the Cupertino thumb-only drag: a press
    // never jumps the value (Bevy's `Drag` mode emits no press value),
    // and the press/drag observers gate track presses that missed the
    // thumb zone (`hit_test_thumb`, Flutter `slider.dart:551-554`).
    // RTL mirrors the painted geometry (`slider.dart:488-498,566-569`):
    // the thumb sits at the mirrored travel position and the active
    // segment fills from the thumb centre to the right track end.
    let rtl_at_spawn = theme.direction.is_rtl();
    let bevy_value = mirror_value(state.value, state.min, state.max, rtl_at_spawn);
    let bevy_step = state.keyboard_step();
    let fraction = state.normalized_value();
    let track = state.track_length();
    let travel = state.thumb_travel();
    let visual = state.visual_fraction(rtl_at_spawn);
    let active_width = fraction.mul_add(travel, SLIDER_THUMB_DIAMETER_DP * 0.5);
    let thumb_left = visual.mul_add(travel, 0.0);
    let active_left = if rtl_at_spawn {
        visual.mul_add(travel, SLIDER_THUMB_DIAMETER_DP * 0.5)
    } else {
        0.0
    };
    let track_top = (SLIDER_HEIGHT_DP - SLIDER_TRACK_HEIGHT_DP) * 0.5;
    let thumb_top = (SLIDER_HEIGHT_DP - SLIDER_THUMB_DIAMETER_DP) * 0.5;

    // Root: state + padding layout. The padding insets the content box
    // by 8 dp on each side; the inner entity at 100% of the content box
    // resolves to exactly the travel rectangle (`width - 16dp`) in both
    // fixed-width and fill-parent layouts.
    // Consensus marker starts at the spawned (quantized) logical value
    // both state copies agree on (the consensus always lives in
    // logical space); the tracker carries paint/drag bookkeeping and
    // the direction the native copy was last mirrored for.
    let controlled_sync = ControlledSync::adopted(state.value);
    let root = commands
        .spawn((
            state,
            // WP-7 follow-up: slider arrow keys stay with the slider
            // while focus is on its inner track entity (foundation
            // keyboard scrolling skips exempt subtrees).
            KeyboardScrollExempt,
            controlled_sync,
            CupertinoSliderSyncTracker {
                painted_width: state.width,
                painted_disabled: state.disabled,
                drag_tracking: false,
                press_on_thumb: false,
                drag_on_thumb: false,
                drag_anchor_raw: 0.0,
                drag_anchor_value: 0.0,
                change_active: false,
                last_drag_update_secs: None,
                drag_fast: false,
                last_rtl: rtl_at_spawn,
            },
            Node {
                width: slider.width.map_or(Val::Percent(100.0), Val::Px),
                height: Val::Px(SLIDER_HEIGHT_DP),
                padding: UiRect::horizontal(Val::Px(SLIDER_PADDING_DP)),
                align_items: AlignItems::Center,
                ..Node::default()
            },
            Pickable::default(),
            PickingInteraction::default(),
            ChildOf(parent),
        ))
        .id();
    // Audit B7 deviation: a disabled slider's active track paints
    // dimmed (see `slider_active_paint_color`) so the state reads
    // from the track itself, unlike Flutter, which paints a disabled
    // slider exactly like an enabled one. No root opacity is applied.

    // Inner track entity: Bevy slider behavior + focus target. Its size
    // is the travel rectangle Cupertino used (`width - 2 * padding`), so
    // Bevy's `width - thumb` travel equals `thumb_travel()` exactly.
    // The semantics properties are spawned explicitly (role `Slider`, the
    // same role Bevy's `Slider` widget requires) so the builder label
    // lands on it regardless of direction; the foundation sync
    // publishes the node from them (WP-5/A-07).
    let mut a11y_node = selection_semantics_properties(
        accesskit::Role::Slider,
        slider.label.as_deref(),
        slider.disabled,
    );
    sync_slider_accessibility(&mut a11y_node, &state, rtl_at_spawn);
    // `Slider` is mounted unconditionally in both directions (stable
    // schema; RTL is a value-space mirror, not a component gate).
    let inner = commands
        .spawn((
            CupertinoSliderInner { root },
            Slider {
                track_click: TrackClick::Drag,
                orientation: SliderOrientation::Horizontal,
            },
            SliderValue(bevy_value),
            SliderRange::new(slider.min, slider.max),
            SliderStep(bevy_step),
            Button,
            a11y_node,
            PickingInteraction::default(),
            Pickable::default(),
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(SLIDER_HEIGHT_DP),
                ..Node::default()
            },
            ChildOf(root),
        ))
        .id();
    // Tab stop only when enabled (runtime flips are synced by the
    // slider sync system in `mod.rs`). No focus halo: Flutter's
    // slider paints none (`slider.dart` has no focus highlight —
    // CUP-21); the keyboard stepping is gated separately (CUP-59).
    if slider.disabled {
        commands.entity(inner).insert(InteractionDisabled);
    } else {
        commands.entity(inner).insert(TabIndex(0));
    }

    commands.spawn((
        CupertinoControlPart::SliderTrack,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(track_top),
            width: Val::Px(track),
            height: Val::Px(SLIDER_TRACK_HEIGHT_DP),
            border_radius: BorderRadius::all(Val::Px(SLIDER_TRACK_HEIGHT_DP * 0.5)),
            ..Node::default()
        },
        BackgroundColor(theme.resolved_color(&CupertinoColors::SYSTEM_FILL)),
        CupertinoBgColor(CupertinoColors::SYSTEM_FILL),
        Pickable::IGNORE,
        ChildOf(inner),
    ));

    commands.spawn((
        CupertinoControlPart::SliderActiveTrack,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(active_left),
            top: Val::Px(track_top),
            width: Val::Px(active_width),
            height: Val::Px(SLIDER_TRACK_HEIGHT_DP),
            border_radius: BorderRadius::all(Val::Px(SLIDER_TRACK_HEIGHT_DP * 0.5)),
            ..Node::default()
        },
        BackgroundColor(theme.resolved_color(&slider_active_paint_color(&state))),
        CupertinoBgColor(slider_active_paint_color(&state)),
        Pickable::IGNORE,
        ChildOf(inner),
    ));

    commands.spawn((
        CupertinoControlPart::SliderThumb,
        // Lets Bevy's slider measure the thumb for its drag geometry.
        SliderThumb,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(thumb_left),
            top: Val::Px(thumb_top),
            width: Val::Px(SLIDER_THUMB_DIAMETER_DP),
            height: Val::Px(SLIDER_THUMB_DIAMETER_DP),
            border_radius: BorderRadius::all(Val::Px(SLIDER_THUMB_DIAMETER_DP * 0.5)),
            ..Node::default()
        },
        BackgroundColor(theme.resolved_color(&state.thumb_color)),
        CupertinoBgColor(state.thumb_color),
        BoxShadow(vec![
            ShadowStyle {
                color: Color::srgba_u8(0, 0, 0, 38),
                x_offset: Val::Px(0.0),
                y_offset: Val::Px(3.0),
                spread_radius: Val::Px(0.0),
                blur_radius: Val::Px(8.0),
            },
            ShadowStyle {
                color: Color::srgba_u8(0, 0, 0, 41),
                x_offset: Val::Px(0.0),
                y_offset: Val::Px(1.0),
                spread_radius: Val::Px(0.0),
                blur_radius: Val::Px(1.0),
            },
            ShadowStyle {
                color: Color::srgba_u8(0, 0, 0, 26),
                x_offset: Val::Px(0.0),
                y_offset: Val::Px(3.0),
                spread_radius: Val::Px(0.0),
                blur_radius: Val::Px(1.0),
            },
        ]),
        Pickable::IGNORE,
        ChildOf(inner),
    ));

    // Pointer fallback + value write-back on the inner entity (the Bevy
    // slider entity; entity observers there run in the same trigger step
    // as Bevy's global observers, so `propagate(false)` by Bevy cannot
    // starve them). The same fallback observers on the root cover presses
    // landing on the padding strips in pure-state fallback mode; in
    // Bevy-owned mode they stand down and the strips are inert. The
    // focused-input observer (inner, plus root for host-placed focus)
    // owns only the vertical/page keys Bevy's slider key map lacks.
    commands
        .entity(inner)
        .observe(on_slider_pointer_press)
        .observe(on_slider_pointer_drag)
        .observe(on_slider_pointer_release)
        .observe(on_slider_pointer_cancel)
        .observe(on_slider_drag_start)
        .observe(on_cupertino_slider_value_change)
        .observe(on_cupertino_slider_focused_input)
        .observe(on_slider_semantics_increment)
        .observe(on_slider_semantics_decrement)
        .observe(on_slider_semantics_set_value);
    commands
        .entity(root)
        .observe(on_slider_pointer_press)
        .observe(on_slider_pointer_drag)
        .observe(on_slider_pointer_release)
        .observe(on_slider_pointer_cancel)
        .observe(on_cupertino_slider_focused_input);
    root
}

/// Paint colour of the active track (audit B7): a disabled slider
/// paints its active track at half alpha so it is visibly distinct
/// from the enabled track at the same value; enabled sliders paint
/// the configured `active_color` unchanged.
fn slider_active_paint_color(state: &CupertinoSliderState) -> CupertinoDynamicColor {
    if state.disabled {
        state.active_color.scaled_alpha(0.5)
    } else {
        state.active_color
    }
}

/// Paints the slider track, active track, and thumb.
///
/// `children` are the *inner track entity's* children (the visuals live
/// inside it, in inner coordinates: the track starts at x = 0). Passing the
/// root's children (single inner entity, not a part) paints nothing.
pub(in crate::components::selection) fn paint_slider(
    children: &Children,
    state: &CupertinoSliderState,
    rtl: bool,
    parts: &mut Query<PartVisuals<'_>>,
) {
    let fraction = state.normalized_display_value();
    let travel = state.thumb_travel();
    // Flutter keeps the thumb centre one radius inside each track end and the
    // active track stops at the thumb centre; in RTL the visual
    // fraction mirrors, so the active segment sits on the right of the
    // thumb centre instead of the left (`slider.dart:488-498,566-597`).
    let visual = if rtl { 1.0 - fraction } else { fraction };
    let thumb_left = visual.mul_add(travel, 0.0);
    let active_width = fraction.mul_add(travel, SLIDER_THUMB_DIAMETER_DP * 0.5);
    let active_left = if rtl {
        visual.mul_add(travel, SLIDER_THUMB_DIAMETER_DP * 0.5)
    } else {
        0.0
    };
    for child in children.iter().copied() {
        let Ok((part, node, _, _, binding, ..)) = parts.get_mut(child) else {
            continue;
        };
        match *part {
            CupertinoControlPart::SliderTrack => {
                if let Some(mut node) = node {
                    node.left = Val::Px(0.0);
                    node.width = Val::Px(state.track_length());
                }
            }
            CupertinoControlPart::SliderActiveTrack => {
                if let Some(mut node) = node {
                    node.left = Val::Px(active_left);
                    node.width = Val::Px(active_width);
                }
                if let Some(mut binding) = binding {
                    binding.0 = slider_active_paint_color(state);
                }
            }
            CupertinoControlPart::SliderThumb => {
                if let Some(mut node) = node {
                    node.left = Val::Px(thumb_left);
                }
                if let Some(mut binding) = binding {
                    binding.0 = state.thumb_color;
                }
            }
            _ => {}
        }
    }
}

/// Resolves the `(root, inner)` pair for an observer target, which may be
/// the inner track entity or the spawn root itself.
pub(super) fn resolve_slider_entities(
    target: Entity,
    markers: &Query<&CupertinoSliderInner>,
    root_children: &Query<&Children>,
) -> Option<(Entity, Entity)> {
    if let Ok(marker) = markers.get(target) {
        return Some((marker.root, target));
    }
    let children = root_children.get(target).ok()?;
    let inner = children
        .iter()
        .copied()
        .find(|child| markers.contains(*child))?;
    Some((target, inner))
}

/// Whether the inner entity currently carries Bevy's `Slider` component.
pub(super) fn inner_has_slider(
    inner: Entity,
    inners: &Query<Option<&Slider>, With<CupertinoSliderInner>>,
) -> bool {
    inners.get(inner).is_ok_and(|slider| slider.is_some())
}

/// Whether Cupertino's own pointer handlers own input for this slider:
/// only in pure-state usage, when Bevy's `Slider` component is absent
/// (removed by the host). With `Slider` present — in both directions —
/// Bevy's press/drag observers own the pointer; RTL is handled by
/// mirroring values at the observer boundary (see `super::rtl`), not
/// by standing the widget down. There is no layout-size dual path.
const fn cupertino_owns_pointer(has_slider: bool) -> bool {
    !has_slider
}

/// Applies a raw value through the Cupertino state, paints, emits
/// [`CupertinoSliderChanged`], and mirrors the quantized value into Bevy's
/// `SliderValue` (on the inner entity) when it changed. Discrete sliders
/// animate the painted thumb (500 ms `fastOutSlowIn`); continuous sliders
/// jump directly. Returns whether the logical value changed.
///
/// Writing `SliderValue` directly (rather than triggering
/// `SetSliderValue`/`ValueChange`) keeps this path free of observer
/// feedback: Bevy's insert observers only update accessibility values.
/// The written value is the logical quantized value mirrored into
/// native space (`min + max − value` in RTL, identity in LTR), so this
/// helper is the logical→native boundary for every apply path
/// (pointer fallback, semantics, focused keys, and the sync system's
/// native-led adoption).
pub(super) fn apply_cupertino_slider_value(
    root: Entity,
    inner: Entity,
    raw_value: f32,
    state: &mut CupertinoSliderState,
    inner_children: Option<&Children>,
    rtl: bool,
    parts: &mut Query<PartVisuals<'_>>,
    commands: &mut Commands,
    fast_drag: bool,
) -> bool {
    let previous = state.value;
    // Feed the raw value, not the snapped one: `set_value` stores it as
    // the unquantized drag origin so following drag deltas keep
    // accumulating across a division boundary instead of restarting from
    // the quantized value.
    let value = if state.divisions.is_some() {
        state.set_value_animated(raw_value)
    } else {
        state.set_value(raw_value)
    };
    if (value - previous).abs() <= f32::EPSILON {
        return false;
    }
    let native = mirror_value(value, state.min, state.max, rtl);
    commands.entity(inner).insert(SliderValue(native));
    if let Some(children) = inner_children {
        paint_slider(children, state, rtl, parts);
    }
    commands.trigger(CupertinoSliderChanged {
        entity: root,
        value,
    });
    // Flutter `slider.dart:259-267`: arriving at either edge ticks —
    // Medium for a fast drag (velocity over 1.0 extents/s), Selection
    // otherwise. Mid-track changes never tick.
    let at_edge =
        (value - state.min).abs() <= f32::EPSILON || (value - state.max).abs() <= f32::EPSILON;
    if at_edge {
        commands.trigger(CupertinoHapticRequested::new(
            root,
            if fast_drag {
                CupertinoHapticKind::Medium
            } else {
                CupertinoHapticKind::Selection
            },
        ));
    }
    true
}

/// Starts a slider drag only when the press lands in the thumb hit
/// zone (Flutter's `hitTestSelf`, `slider.dart:551-554`: within one
/// thumb radius + the 8 dp padding of the thumb centre). A press
/// elsewhere on the track changes nothing and never jumps the value
/// to the pressed position — in both ownership paths:
///
/// - Bevy-owned (with `Slider`, both directions): Bevy's press
///   observer runs on the same entity (`TrackClick::Drag` emits no
///   press value), so this observer only records the hit result in
///   the sync tracker; the drag-start/value-change observers gate the
///   proposals of track-originated drags out of the write-back.
/// - Cupertino fallback (`Slider` removed by the host): this observer
///   owns the press directly and anchors the drag at the current
///   value, exactly like Flutter's `_startInteraction`
///   (`slider.dart:536-543` sets `_currentDragValue = _value`).
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/inner entities"
)]
fn on_slider_pointer_press(
    mut press: On<PointerPress>,
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    markers: Query<&CupertinoSliderInner>,
    root_children: Query<&Children>,
    mut sliders: Query<&mut CupertinoSliderState>,
    mut trackers: Query<&mut CupertinoSliderSyncTracker>,
    inners: Query<Option<&Slider>, With<CupertinoSliderInner>>,
    target_nodes: Query<(Option<&ComputedNode>, Option<&UiGlobalTransform>)>,
    mut commands: Commands,
    space: PointerSpace,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    let Some((root, inner)) = resolve_slider_entities(press.entity, &markers, &root_children)
    else {
        return;
    };
    let rtl = text_direction_scoped(root, theme.as_deref(), &scopes, &parents).is_rtl();
    let elapsed_secs = time.as_deref().map(Time::elapsed_secs);
    let bevy_owned = !cupertino_owns_pointer(inner_has_slider(inner, &inners));
    let position = space.to_dp(press.pointer.position);
    let x = match target_nodes.get(press.entity) {
        Ok((computed, transform)) => pointer_local_x(position, computed, transform),
        Err(_) => position.x,
    };
    // Inner targets are in inner coordinates; translate to the root
    // coordinates `hit_test_thumb` expects.
    let root_x = if press.entity == inner {
        x + SLIDER_PADDING_DP
    } else {
        x
    };
    let Ok(mut state) = sliders.get_mut(root) else {
        return;
    };
    if state.disabled {
        return;
    }
    let hit = state.hit_test_thumb(root_x, rtl);
    if bevy_owned {
        // The padding strips stay inert in the Bevy-owned path
        // (Bevy's drag observers live on the inner entity); only the
        // fallback path honours presses on the root itself.
        let hit = hit && press.entity == inner;
        if let Ok(mut tracker) = trackers.get_mut(root) {
            tracker.press_on_thumb = hit;
            tracker.drag_on_thumb = false;
            tracker.drag_tracking = false;
            if hit {
                seed_slider_drag_velocity(&mut tracker, elapsed_secs);
            }
        }
        if hit {
            state.dragging = true;
            // The drag anchor stays at the unquantized `drag_position`
            // (Flutter's `_currentDragValue = _value`): overwriting it
            // with the quantized `value` would lose the raw offset a
            // discrete drag accumulates from.
            begin_slider_change(root, state.value, &mut trackers, &mut commands);
        }
        // Stops bubbling to the root observer; Bevy's same-entity
        // press observer still runs (same-entity observers are not
        // starved by `propagate(false)`).
        press.propagate(false);
        return;
    }
    if !hit {
        press.propagate(false);
        return;
    }
    state.dragging = true;
    if let Ok(mut tracker) = trackers.get_mut(root) {
        seed_slider_drag_velocity(&mut tracker, elapsed_secs);
    }
    // Anchor stays at the unquantized `drag_position` (see above).
    begin_slider_change(root, state.value, &mut trackers, &mut commands);
    press.propagate(false);
}

/// Seeds the drag-velocity clock at a drag's start (Flutter's
/// `_lastUpdateTimestamp = details.sourceTimeStamp` in
/// `_startInteraction`, `slider.dart:536-543`) and clears any stale
/// fast classification from a previous drag.
const fn seed_slider_drag_velocity(
    tracker: &mut CupertinoSliderSyncTracker,
    elapsed_secs: Option<f32>,
) {
    tracker.last_drag_update_secs = elapsed_secs;
    tracker.drag_fast = false;
}

/// Clears the drag-velocity clock when a drag ends (Flutter's
/// `_lastUpdateTimestamp = null` in `_endInteraction`,
/// `slider.dart:546-550`), so the next drag's first update measures
/// from its own start again instead of the previous drag's end.
const fn clear_slider_drag_velocity(tracker: &mut CupertinoSliderSyncTracker) {
    tracker.last_drag_update_secs = None;
    tracker.drag_fast = false;
}

/// Records one `PointerDrag` update's velocity in the sync tracker
/// and returns its fast classification (CUP-09).
///
/// Mirrors Flutter's `_handleDragUpdate` (`slider.dart:520-531`): the
/// velocity is the update's travel fraction (`|delta| / extent`, in
/// extents) over the time since the previous update (or the drag
/// start), and the drag is fast when it exceeds
/// [`SLIDER_VELOCITY_THRESHOLD_EXTENTS_PER_SEC`] (1.0 extents/s). With
/// no previous timestamp — no drag start seen, or a clock that has
/// not advanced between updates — the update is not fast, exactly as
/// Flutter defaults `isFast` to false without a timestamp pair. The
/// classification is stored on the tracker because the Bevy-owned
/// path applies values through the separate `ValueChange` observer,
/// which consumes it when the value arrives at an edge.
fn record_slider_drag_velocity(
    tracker: &mut CupertinoSliderSyncTracker,
    delta_x: f32,
    travel: f32,
    elapsed_secs: Option<f32>,
) -> bool {
    let fast = match (tracker.last_drag_update_secs, elapsed_secs) {
        (Some(previous), Some(now)) if travel > 0.0 && delta_x.is_finite() => {
            let dt = now - previous;
            dt > 0.0 && (delta_x / travel).abs() / dt > SLIDER_VELOCITY_THRESHOLD_EXTENTS_PER_SEC
        }
        _ => false,
    };
    if let Some(now) = elapsed_secs {
        tracker.last_drag_update_secs = Some(now);
    }
    tracker.drag_fast = fast;
    fast
}

/// Marks a drag interaction active and emits
/// [`CupertinoSliderChangeStarted`] exactly once per drag (Flutter's
/// `onChangeStart`); the press and Bevy drag-start paths both funnel
/// here so a thumb press never double-fires.
fn begin_slider_change(
    root: Entity,
    value: f32,
    trackers: &mut Query<&mut CupertinoSliderSyncTracker>,
    commands: &mut Commands,
) {
    if let Ok(mut tracker) = trackers.get_mut(root)
        && !tracker.change_active
    {
        tracker.change_active = true;
        commands.trigger(CupertinoSliderChangeStarted {
            entity: root,
            value,
        });
    }
}

/// Clears a drag interaction and emits
/// [`CupertinoSliderChangeEnded`] when one was active (Flutter's
/// `onChangeEnd`); release, cancel, and the final Bevy value change
/// funnel here so the end fires exactly once per started drag.
fn end_slider_change(
    root: Entity,
    value: f32,
    trackers: &mut Query<&mut CupertinoSliderSyncTracker>,
    commands: &mut Commands,
) {
    if let Ok(mut tracker) = trackers.get_mut(root)
        && tracker.change_active
    {
        tracker.change_active = false;
        commands.trigger(CupertinoSliderChangeEnded {
            entity: root,
            value,
        });
    }
}

/// Records the drag velocity for the edge tick in both ownership
/// paths (CUP-09), then drags a slider thumb in the fallback path
/// (see `cupertino_owns_pointer`).
///
/// In the Bevy-owned path this observer only records: Bevy's global
/// drag observer (which runs before same-entity observers) already
/// queued the `ValueChange` proposal from this very drag update, and
/// the write-back observer consumes the recorded classification when
/// it applies the proposal. The fallback path consumes the value it
/// just recorded directly. Recording is limited to drags Bevy or
/// Cupertino actually owns — inner-entity drags in the Bevy-owned
/// path, and `dragging` drags in the fallback — so the bubbled root
/// registration of a Bevy-owned drag never double-records one update.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/inner entities"
)]
fn on_slider_pointer_drag(
    mut drag: On<PointerDrag>,
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    markers: Query<&CupertinoSliderInner>,
    root_children: Query<&Children>,
    mut sliders: Query<&mut CupertinoSliderState>,
    mut trackers: Query<&mut CupertinoSliderSyncTracker>,
    inners: Query<Option<&Slider>, With<CupertinoSliderInner>>,
    inner_children_q: Query<&Children, With<CupertinoSliderInner>>,
    mut parts: Query<PartVisuals<'_>>,
    mut commands: Commands,
    space: PointerSpace,
) {
    if drag.button != PointerButton::Primary {
        return;
    }
    let Some((root, inner)) = resolve_slider_entities(drag.entity, &markers, &root_children) else {
        return;
    };
    let rtl = text_direction_scoped(root, theme.as_deref(), &scopes, &parents).is_rtl();
    let bevy_owned = !cupertino_owns_pointer(inner_has_slider(inner, &inners));
    let Ok(mut state) = sliders.get_mut(root) else {
        return;
    };
    if state.disabled {
        return;
    }
    let should_record = if bevy_owned {
        drag.entity == inner
    } else {
        state.dragging
    };
    let delta = space.to_dp(drag.delta);
    let fast_drag = if should_record && let Ok(mut tracker) = trackers.get_mut(root) {
        record_slider_drag_velocity(
            &mut tracker,
            delta.x,
            state.thumb_travel(),
            time.as_deref().map(Time::elapsed_secs),
        )
    } else {
        false
    };
    if bevy_owned {
        return;
    }
    if !state.dragging {
        return;
    }
    let mut delta = delta.x;
    if rtl {
        delta = -delta;
    }
    let length = state.thumb_travel();
    if length <= 0.0 || !delta.is_finite() {
        return;
    }
    let range = state.range();
    let target = (delta / length).mul_add(range, state.drag_position);
    let inner_children = inner_children_q.get(inner).ok();
    let _ = apply_cupertino_slider_value(
        root,
        inner,
        target,
        &mut state,
        inner_children,
        rtl,
        &mut parts,
        &mut commands,
        fast_drag,
    );
    drag.propagate(false);
}

/// Resolves the root state entity for release/cancel observers, whose
/// target may be the inner entity or the root.
fn slider_root_for(target: Entity, markers: &Query<&CupertinoSliderInner>) -> Entity {
    markers.get(target).map_or(target, |marker| marker.root)
}

/// Ends a slider drag.
fn on_slider_pointer_release(
    mut release: On<PointerRelease>,
    markers: Query<&CupertinoSliderInner>,
    mut sliders: Query<&mut CupertinoSliderState>,
    mut syncs: Query<&mut CupertinoSliderSyncTracker>,
    mut commands: Commands,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    let root = slider_root_for(release.entity, &markers);
    if let Ok(mut state) = sliders.get_mut(root) {
        state.dragging = false;
        let value = state.value;
        if let Ok(mut sync) = syncs.get_mut(root) {
            sync.press_on_thumb = false;
            sync.drag_on_thumb = false;
            clear_slider_drag_velocity(&mut sync);
        }
        end_slider_change(root, value, &mut syncs, &mut commands);
        release.propagate(false);
    }
}

/// Cancels a slider drag (also drops the Bevy drag tracker, since Bevy
/// emits no final `ValueChange` on cancel).
fn on_slider_pointer_cancel(
    mut cancel: On<PointerCancel>,
    markers: Query<&CupertinoSliderInner>,
    mut sliders: Query<&mut CupertinoSliderState>,
    mut syncs: Query<&mut CupertinoSliderSyncTracker>,
    mut commands: Commands,
) {
    let root = slider_root_for(cancel.entity, &markers);
    let ended_value = if let Ok(mut state) = sliders.get_mut(root) {
        state.dragging = false;
        Some(state.value)
    } else {
        None
    };
    if let Ok(mut sync) = syncs.get_mut(root) {
        sync.drag_tracking = false;
        sync.press_on_thumb = false;
        sync.drag_on_thumb = false;
        clear_slider_drag_velocity(&mut sync);
    }
    if let Some(value) = ended_value {
        end_slider_change(root, value, &mut syncs, &mut commands);
    }
    cancel.propagate(false);
}

/// Captures the drag anchors for the tracker (see
/// [`CupertinoSliderSyncTracker`](super::CupertinoSliderSyncTracker)). Runs on
/// the inner entity after Bevy's global drag-start observer has recorded
/// its own (quantized, native-space) offset; `SliderValue` has not
/// changed since, so it is the same anchor. The value-change observer
/// mirrors both the anchor and each proposal into logical space before
/// rebasing, which makes this capture direction-agnostic.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/inner entities"
)]
fn on_slider_drag_start(
    start: On<PointerDragStart>,
    time: Option<Res<Time>>,
    markers: Query<&CupertinoSliderInner>,
    inners: Query<(Option<&Slider>, Option<&SliderValue>), With<CupertinoSliderInner>>,
    sliders: Query<&CupertinoSliderState>,
    mut syncs: Query<&mut CupertinoSliderSyncTracker>,
    mut commands: Commands,
) {
    let Ok(marker) = markers.get(start.entity) else {
        return;
    };
    let Ok((slider, value)) = inners.get(start.entity) else {
        return;
    };
    if slider.is_none() {
        return;
    }
    let (Some(value), Ok(state), Ok(mut sync)) =
        (value, sliders.get(marker.root), syncs.get_mut(marker.root))
    else {
        return;
    };
    if state.disabled {
        return;
    }
    sync.drag_tracking = true;
    // Consume the press record: a drag that began off-thumb is gated
    // out of the `ValueChange` write-back (Flutter never adds its
    // drag recognizer for such presses), a thumb drag is rebased.
    sync.drag_on_thumb = sync.press_on_thumb;
    sync.press_on_thumb = false;
    sync.drag_anchor_raw = state.drag_position;
    sync.drag_anchor_value = value.0;
    // Re-seed at the drag start itself (Flutter's `_startInteraction`
    // timestamp), replacing the press-time seed: the first drag
    // update's velocity measures from here.
    seed_slider_drag_velocity(&mut sync, time.as_deref().map(Time::elapsed_secs));
    if sync.drag_on_thumb && !sync.change_active {
        sync.change_active = true;
        commands.trigger(CupertinoSliderChangeStarted {
            entity: marker.root,
            value: state.value,
        });
    }
}

/// Applies Bevy-originated `ValueChange<f32>` proposals (source: the inner
/// entity) to the Cupertino state on the root.
///
/// This is the write-back observer for Bevy's external-state pattern: the
/// `SliderPlugin` observers (drag, focused keyboard,
/// `SetSliderValue`) never mutate `SliderValue` themselves, so this
/// observer quantizes their proposal through Cupertino semantics, paints,
/// emits [`CupertinoSliderChanged`], and inserts the corrected
/// `SliderValue` on the inner entity. It supersedes Bevy's
/// `slider_self_update` helper — registering both would race two
/// uncoordinated `SliderValue` writes (unquantized proposal vs. quantized
/// correction) with observer order deciding the winner, so hosts must not
/// add `slider_self_update` for Cupertino sliders.
///
/// While a Bevy drag is tracked (see `on_slider_drag_start`), proposals
/// are re-based from Bevy's quantized anchor onto the unquantized press
/// anchor, so discrete drags accumulate exactly like the Cupertino
/// fallback. Tracked drags that started off-thumb (see
/// `on_slider_pointer_press`) are dropped here instead: Bevy's own
/// drag state cannot be vetoed from a same-entity observer, so the
/// write-back is the effective gate matching Flutter's thumb-only
/// `hitTestSelf`. `is_final` doubles as the drag lifecycle in
/// Bevy-driven apps: non-final changes (drag moves) mark the slider
/// as dragging, final changes (drag end, keyboard, `SetSliderValue`)
/// clear it and drop the tracker. A tracked drag's recorded velocity
/// classification (CUP-09, see `record_slider_drag_velocity`) selects
/// the edge tick inside the apply helper. Disabled sliders ignore proposals,
/// matching the Cupertino input handlers; Bevy's own observers
/// likewise gate on `InteractionDisabled`.
///
/// Proposals arrive in native value space (Bevy's widget is
/// left-to-right): in RTL the proposal — and, for a tracked drag, the
/// recorded anchor — is mirrored into logical space first
/// (`min + max − x`, see `super::rtl`), then rebased/quantized exactly
/// as in LTR. This is the native→logical boundary; the apply helper
/// mirrors the corrected value back, so `SliderValue` itself is never
/// interpreted as a logical value.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/inner entities"
)]
fn on_cupertino_slider_value_change(
    change: On<ValueChange<f32>>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    markers: Query<&CupertinoSliderInner>,
    mut sliders: Query<&mut CupertinoSliderState>,
    mut syncs: Query<&mut CupertinoSliderSyncTracker>,
    inner_children_q: Query<&Children, With<CupertinoSliderInner>>,
    mut parts: Query<PartVisuals<'_>>,
    mut commands: Commands,
) {
    let source = change.source;
    let (root, inner) = markers
        .get(source)
        .map_or((source, source), |marker| (marker.root, source));
    let Ok(mut state) = sliders.get_mut(root) else {
        return;
    };
    if state.disabled {
        return;
    }
    let rtl = text_direction_scoped(root, theme.as_deref(), &scopes, &parents).is_rtl();
    // Native→logical boundary: mirror the proposal (and, below, the
    // drag anchor) before any Cupertino semantics run.
    let logical_proposal = mirror_value(change.value, state.min, state.max, rtl);
    // Gate track-originated drags (see the doc comment above). The
    // decision is captured before the final-proposal cleanup below
    // clears the tracker, so the last proposal of a gated drag is
    // dropped too and the value never moves.
    let mut gated = false;
    let mut end_change = false;
    let mut drag_fast = false;
    let tracked = syncs.get_mut(root).ok().map(|mut sync| {
        gated = sync.drag_tracking && !sync.drag_on_thumb;
        // CUP-09: the drag observer recorded this update's velocity
        // classification on the tracker; only a tracked drag may
        // tick Medium — keyboard/`SetSliderValue` proposals (no
        // tracked drag) keep Flutter's slow-drag Selection tick.
        // Captured before the final-proposal cleanup below clears
        // the velocity clock.
        drag_fast = sync.drag_tracking && sync.drag_fast;
        let raw = if sync.drag_tracking {
            let mirrored_anchor = mirror_value(sync.drag_anchor_value, state.min, state.max, rtl);
            (logical_proposal - mirrored_anchor).mul_add(1.0, sync.drag_anchor_raw)
        } else {
            logical_proposal
        };
        if change.is_final {
            sync.drag_tracking = false;
            sync.drag_on_thumb = false;
            end_change = sync.change_active;
            sync.change_active = false;
            clear_slider_drag_velocity(&mut sync);
        }
        raw
    });
    if gated {
        state.dragging = false;
        return;
    }
    let raw = tracked.unwrap_or(logical_proposal);
    let inner_children = inner_children_q.get(inner).ok();
    let _ = apply_cupertino_slider_value(
        root,
        inner,
        raw,
        &mut state,
        inner_children,
        rtl,
        &mut parts,
        &mut commands,
        drag_fast,
    );
    state.dragging = !change.is_final;
    if end_change {
        commands.trigger(CupertinoSliderChangeEnded {
            entity: root,
            value: state.value,
        });
    }
}

/// Owns the vertical/page keys Bevy's slider key map does not know
/// (`ArrowUp`/`ArrowDown`, `PageUp`/`PageDown` — verified against
/// `bevy_ui_widgets` 0.20.1, whose focused-input observer handles only
/// `ArrowLeft`/`ArrowRight`/`Home`/`End`). Registered on the inner
/// track entity and on the root (for host-placed root focus, where
/// Bevy's observer cannot act); a handled key calls `propagate(false)`
/// so the root registration never double-steps an inner-focused press.
/// Direction-independent: up/`PageUp` always increase the logical
/// value, down/`PageDown` always decrease it (Flutter's material
/// slider maps up/down to increase/decrease unconditionally,
/// `material/slider.dart:745-750`); a page step is ten keyboard steps
/// (the picker wheel's page convention). Horizontal arrows and
/// Home/End are deliberately not matched here — Bevy owns them in
/// native space and the mirror in the `ValueChange` observer makes
/// them correct in RTL. Held-key repeats step like Bevy's horizontal
/// handling (only the pressed state is gated).
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/inner entities"
)]
fn on_cupertino_slider_focused_input(
    mut input: On<FocusedInput<KeyboardInput>>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    markers: Query<&CupertinoSliderInner>,
    root_children: Query<&Children>,
    mut sliders: Query<&mut CupertinoSliderState>,
    inner_children_q: Query<&Children, With<CupertinoSliderInner>>,
    mut parts: Query<PartVisuals<'_>>,
    mut commands: Commands,
) {
    let focused = input.focused_entity;
    let event = &input.event().input;
    if event.state != ButtonState::Pressed {
        return;
    }
    let key_code = event.key_code;
    let Some((root, inner)) = resolve_slider_entities(focused, &markers, &root_children) else {
        return;
    };
    let Ok(mut state) = sliders.get_mut(root) else {
        return;
    };
    if state.disabled {
        return;
    }
    let step = state.keyboard_step();
    let next = match key_code {
        KeyCode::ArrowUp => state.value + step,
        KeyCode::ArrowDown => state.value - step,
        KeyCode::PageUp => step.mul_add(10.0, state.value),
        KeyCode::PageDown => step.mul_add(-10.0, state.value),
        _ => return,
    };
    input.propagate(false);
    let rtl = text_direction_scoped(root, theme.as_deref(), &scopes, &parents).is_rtl();
    let inner_children = inner_children_q.get(inner).ok();
    // Keyboard stepping a discrete slider animates like a tap (handled
    // inside the apply helper).
    let _ = apply_cupertino_slider_value(
        root,
        inner,
        next,
        &mut state,
        inner_children,
        rtl,
        &mut parts,
        &mut commands,
        false,
    );
}

/// Applies one semantics-driven slider value (from the foundation
/// dispatch's Increment/Decrement/SetValue events, which target the
/// inner track entity carrying the accessibility node).
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/inner entities"
)]
fn apply_slider_semantics_value(
    target: Entity,
    raw_value: f32,
    theme: Option<&CupertinoThemeData>,
    scopes: &Query<&CupertinoThemeScope>,
    parents: &Query<&ChildOf>,
    markers: &Query<&CupertinoSliderInner>,
    root_children: &Query<&Children>,
    mut sliders: Query<&mut CupertinoSliderState>,
    inner_children_q: &Query<&Children, With<CupertinoSliderInner>>,
    mut parts: Query<PartVisuals<'_>>,
    mut commands: Commands,
) {
    let Some((root, inner)) = resolve_slider_entities(target, markers, root_children) else {
        return;
    };
    let Ok(mut state) = sliders.get_mut(root) else {
        return;
    };
    if state.disabled {
        return;
    }
    let inner_children = inner_children_q.get(inner).ok();
    let _ = apply_cupertino_slider_value(
        root,
        inner,
        raw_value,
        &mut state,
        inner_children,
        text_direction_scoped(root, theme, scopes, parents).is_rtl(),
        &mut parts,
        &mut commands,
        false,
    );
}

/// Semantics increment: `+semantic_step` (0.1 of the range, or
/// `1/divisions`), clamped/quantized by the apply path
/// (`slider.dart:622-630`). The optional numeric payload is ignored —
/// the widget owns the step size, per the foundation dispatch contract.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/inner entities"
)]
fn on_slider_semantics_increment(
    event: On<SemanticsIncrement>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    markers: Query<&CupertinoSliderInner>,
    root_children: Query<&Children>,
    sliders: Query<&mut CupertinoSliderState>,
    inner_children_q: Query<&Children, With<CupertinoSliderInner>>,
    parts: Query<PartVisuals<'_>>,
    commands: Commands,
) {
    let Some((root, _)) = resolve_slider_entities(event.entity, &markers, &root_children) else {
        return;
    };
    let Ok(state) = sliders.get(root) else {
        return;
    };
    let raw = state.value + state.semantic_step();
    apply_slider_semantics_value(
        event.entity,
        raw,
        theme.as_deref(),
        &scopes,
        &parents,
        &markers,
        &root_children,
        sliders,
        &inner_children_q,
        parts,
        commands,
    );
}

/// Semantics decrement: `-semantic_step` (see the increment observer).
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/inner entities"
)]
fn on_slider_semantics_decrement(
    event: On<SemanticsDecrement>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    markers: Query<&CupertinoSliderInner>,
    root_children: Query<&Children>,
    sliders: Query<&mut CupertinoSliderState>,
    inner_children_q: Query<&Children, With<CupertinoSliderInner>>,
    parts: Query<PartVisuals<'_>>,
    commands: Commands,
) {
    let Some((root, _)) = resolve_slider_entities(event.entity, &markers, &root_children) else {
        return;
    };
    let Ok(state) = sliders.get(root) else {
        return;
    };
    let raw = state.value - state.semantic_step();
    apply_slider_semantics_value(
        event.entity,
        raw,
        theme.as_deref(),
        &scopes,
        &parents,
        &markers,
        &root_children,
        sliders,
        &inner_children_q,
        parts,
        commands,
    );
}

/// Semantics set-value: the requested numeric value through the same
/// clamp/quantize/paint/emit path as any other programmatic change.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolution queries for root/inner entities"
)]
fn on_slider_semantics_set_value(
    event: On<SemanticsSetValue>,
    theme: Option<Res<CupertinoThemeData>>,
    scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    markers: Query<&CupertinoSliderInner>,
    root_children: Query<&Children>,
    sliders: Query<&mut CupertinoSliderState>,
    inner_children_q: Query<&Children, With<CupertinoSliderInner>>,
    parts: Query<PartVisuals<'_>>,
    commands: Commands,
) {
    let Some(value) = event.numeric_value else {
        return;
    };
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the apply path clamps to the (finite) slider range"
    )]
    let raw = value as f32;
    apply_slider_semantics_value(
        event.entity,
        raw,
        theme.as_deref(),
        &scopes,
        &parents,
        &markers,
        &root_children,
        sliders,
        &inner_children_q,
        parts,
        commands,
    );
}

//! Synchronisation from native `bevy_ui` state back into backend-neutral Core components.

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{Changed, Has, Or, With};
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::math::Vec2;
use bevy::picking::cursor::EntityCursor;
use bevy::picking::hover::{HoverMap, PickingInteraction};
use bevy::ui::{ComputedNode, InteractionDisabled, ScrollPosition};
use bevy::ui_widgets::{
    Button as UiWidgetButton, Checkbox as UiCheckbox, RadioButton as UiRadioButton, Scrollbar,
    SliderThumb,
};
use bevy::window::{CursorIcon, SystemCursorIcon, Window};
use bevy_ui_foundation::{MouseCursor, TapSlopTracker, self_and_ancestors};

use crate::components::actions::Md3ButtonIcon;
use crate::components::selection::{
    Md3CheckboxState, Md3RadioButtonState, Md3SliderState, Md3SwitchState,
};
use crate::components::text_inputs::Md3TextFieldState;
use crate::core::assets::Md3ButtonIcon as Md3CoreButtonIcon;
use crate::core::interaction::{
    Md3InteractionState, Md3MouseCursor, Md3PointerCursor, Md3ReactionHeldByDrag,
};
use crate::core::layout::{Md3LayoutSpec, Md3MeasuredSize, Md3ScrollViewport};
use crate::core::states::Md3Disabled;
use crate::effects::ripple::Md3PressDeadline;
use crate::foundations::theme::MAX_THEME_CONTEXT_DEPTH;

/// Query filter matching every component that can change the interaction flags.
///
/// `Md3InteractionState` is deliberately not part of the filter: systems and
/// host code may set a core flag directly (for example a scripted press or a
/// state-layer test), and the backend must not erase that change on the next
/// frame. Backend input remains authoritative whenever the native interaction
/// components themselves change.
type InteractionChanged = Or<(
    Changed<PickingInteraction>,
    Changed<InteractionDisabled>,
    Changed<Md3MouseCursor>,
    Changed<Md3Disabled>,
    Changed<TapSlopTracker>,
    Changed<Md3PressDeadline>,
)>;

/// Mirrors [`ComputedNode`] dimensions into [`Md3MeasuredSize`].
///
/// Only entities that opted into the Material Design 3 layout
/// system are considered.
///
/// Values are converted from physical pixels to logical pixels
/// with the node's inverse scale factor.
///
/// [`Md3ScrollViewport::viewport_size`] is kept in sync as well,
/// because it is normally derived from the resolved node size.
///
/// Zero-axis semantics are unified across both mirrors:
/// * a zero axis means the node has not been laid out yet
///   (headless apps, the first frame, or a hidden subtree), so the
///   previously resolved axis is preserved instead of being erased,
/// * the previous code preserved viewport extents but wrote raw
///   zeros into `Md3MeasuredSize`, and
/// * a fresh `Md3MeasuredSize` (no prior value) still records the
///   raw layout size.
///
/// The content size is deliberately left untouched: virtualized
/// lists report a logical extent that is larger than the currently
/// materialized children.
#[allow(
    clippy::type_complexity,
    reason = "the query tuple is the four optional mirrors of one entity; a named struct would obscure the per-component optionality"
)]
pub fn sync_bevy_ui_measured_size_system(
    mut commands: Commands,
    mut nodes: Query<
        (
            Entity,
            &ComputedNode,
            Option<&mut Md3MeasuredSize>,
            Option<&mut Md3ScrollViewport>,
        ),
        Or<(
            With<Md3LayoutSpec>,
            With<Md3MeasuredSize>,
            With<Md3ScrollViewport>,
        )>,
    >,
) {
    for (entity, computed, measured, viewport) in &mut nodes {
        let size = computed.size() * computed.inverse_scale_factor;

        if let Some(mut measured) = measured {
            let resolved = resolve_positive_axes(measured.0, size);
            if measured.0 != resolved {
                measured.0 = resolved;
            }
        } else {
            commands.entity(entity).insert(Md3MeasuredSize(size));
        }

        if let Some(mut viewport) = viewport {
            let resolved = resolve_positive_axes(viewport.viewport_size, size);
            if viewport.viewport_size != resolved {
                viewport.viewport_size = resolved;
            }
        }
    }
}

/// Applies the host-desired [`Md3ScrollViewport::offset`] input to
/// `bevy_ui`'s [`ScrollPosition`].
///
/// Since WP-2/A-16 the viewport is a pure *input* component:
/// hosts and Md3's own drivers (tab-strip centring, carousel
/// drags) write the desired offset, and this system projects it
/// into `ScrollPosition`.
///
/// For non-bouncing viewports the projection is clamped; bouncing
/// viewports pass the raw offset through so the backend can
/// rubber-band it.
///
/// There is deliberately no mirror back from `ScrollPosition`
/// into the viewport any more, and no animation/coast skip.
/// The `Changed` filter means this only ever fires on a genuine
/// host/Md3 write.
///
/// The foundation wheel, drag, and ballistic drivers write
/// `ScrollPosition`/`ScrollViewState` directly and never touch
/// the viewport, so a coast is never overwritten by a stale
/// mirrored offset.
///
/// Readers that need the live rendered offset read
/// `ScrollPosition`/`ScrollViewState` at the use site instead of
/// the viewport.
///
/// Runs before layout (and before the foundation scroll sync,
/// which adopts the projected position into `ScrollViewState`) so
/// a programmatic scroll is visible in the same frame.
pub fn apply_bevy_ui_scroll_offset_system(
    mut viewports: Query<(&Md3ScrollViewport, &mut ScrollPosition), Changed<Md3ScrollViewport>>,
) {
    for (viewport, mut scroll) in &mut viewports {
        let target = if viewport.bounce {
            viewport.offset
        } else {
            viewport.clamped_offset()
        };

        if scroll.0 != target {
            scroll.0 = target;
        }
    }
}

/// Queries used by the hover cursor walk and its per-pass active pointer
/// check (MAT-25), bundled to stay within the ECS system parameter limit.
#[derive(bevy::ecs::system::SystemParam)]
pub struct CursorLookups<'w, 's> {
    /// Parent links used to walk from an entity to its ancestors.
    parents: Query<'w, 's, &'static ChildOf>,
    /// Text-field entities checked during the cursor walk.
    text_fields: Query<'w, 's, (), With<Md3TextFieldState>>,
    /// Scrollbar entities; the cursor walk stops at them with the
    /// plain arrow.
    scrollbars: Query<'w, 's, &'static Scrollbar>,
    /// Clickable markers: `UiWidgetButton`, `UiCheckbox`,
    /// `UiRadioButton`, `Md3CheckboxState`, and
    /// `Md3RadioButtonState`.
    clickables: Query<
        'w,
        's,
        (),
        Or<(
            With<UiWidgetButton>,
            With<UiCheckbox>,
            With<UiRadioButton>,
            With<Md3CheckboxState>,
            With<Md3RadioButtonState>,
        )>,
    >,
    /// Remaining clickable markers: `Md3SwitchState`,
    /// `Md3SliderState`, `SliderThumb`, `Md3ButtonIcon`,
    /// `Md3CoreButtonIcon`, and `Md3PointerCursor`.
    clickables_more: Query<
        'w,
        's,
        (),
        Or<(
            With<Md3SwitchState>,
            With<Md3SliderState>,
            With<SliderThumb>,
            // Both the legacy components icon marker and the canonical
            // core marker (plus the generic custom-host cursor marker)
            // until the wave-2 migration folds the legacy type into the
            // core shim.
            With<Md3ButtonIcon>,
            With<Md3CoreButtonIcon>,
            With<Md3PointerCursor>,
        )>,
    >,
    /// Explicit cursor properties set on an entity or ancestor.
    mouse_cursors: Query<'w, 's, &'static Md3MouseCursor>,
    /// Interaction states read for pointer and disabled
    /// propagation during the walk.
    states: Query<'w, 's, &'static Md3InteractionState>,
    /// Entities marked disabled directly, by `Md3Disabled` or
    /// `InteractionDisabled`.
    disabled_entities: Query<'w, 's, (), Or<(With<Md3Disabled>, With<InteractionDisabled>)>>,
    /// Live picking and disabled markers, re-read on every pass.
    active_pointers: Query<
        'w,
        's,
        (
            &'static PickingInteraction,
            Option<&'static InteractionDisabled>,
            Option<&'static Md3Disabled>,
        ),
    >,
}

/// Bridges `bevy_ui` interaction components into [`Md3InteractionState`].
///
/// The pointer-aggregated `PickingInteraction` component is the
/// input source: a pressed pointer also counts as hovered — except
/// an entity only touch pointers cover, which never hovers (Flutter's
/// `MouseTracker` annotates hover only for mouse, trackpad, and
/// stylus pointers): its press still mirrors, its hover does not,
/// neither while the finger is down nor after it lifts. The
/// touch-only check reads the picking [`HoverMap`] through
/// [`bevy_ui_foundation::is_touch_only_hover`]; without a hover map
/// (headless hosts driving `PickingInteraction` by hand) the legacy
/// aggregate reading stands.
///
/// A set `disabled` flag (from [`Md3InteractionState`] or Bevy's
/// `InteractionDisabled` marker) suppresses hover and press,
/// matching the MD3 state-layer precedence.
///
/// The same pass resolves the hovered entity's cursor kind from
/// the components on the entity or its ancestors
/// (`cursor_icon_for`) and publishes it through the canonical
/// owner (WP-27-1/F-27).
///
/// While Bevy's picking `CursorIconPlugin` is registered (the
/// foundation `NativeCursorIconActive` probe, latched by the Md3
/// bundle's guarded registration), it stamps [`EntityCursor`]
/// onto the hovered entity — removing its own stamp when the
/// hover ends.
/// The plugin alone writes the window [`CursorIcon`].
///
/// Without the plugin (headless hosts) it keeps the legacy direct
/// window write, but only when the icon actually changes.
/// Headless apps without a window keep the tracked icon in a
/// `Local` and apply it as soon as a window entity appears.
#[allow(
    clippy::type_complexity,
    reason = "the cursor queries are one-shot marker lookups bundled for the ancestor walk; splitting them would only move the same tuple types around"
)]
pub fn sync_bevy_ui_interaction_system(
    mut commands: Commands,
    mut hovered_entity: Local<Option<Entity>>,
    mut desired_cursor: Local<SystemCursorIcon>,
    mut stamped_cursor: Local<Option<(Entity, SystemCursorIcon)>>,
    cursor_plugin: Option<Res<bevy_ui_foundation::NativeCursorIconActive>>,
    hover_map: Option<Res<HoverMap>>,
    entity_cursors: Query<&EntityCursor>,
    interactions: Query<
        (
            Entity,
            Option<&PickingInteraction>,
            Option<&InteractionDisabled>,
            Option<&Md3Disabled>,
            Option<&Md3InteractionState>,
            Option<&TapSlopTracker>,
            Has<Md3ReactionHeldByDrag>,
            Option<&Md3PressDeadline>,
        ),
        InteractionChanged,
    >,
    windows: Query<(Entity, Option<&CursorIcon>), With<Window>>,
    lookups: CursorLookups,
) {
    for (entity, picking, disabled_marker, md3_disabled, state, tap_slop, held_by_drag, deadline) in
        &interactions
    {
        let Some((pointer_over, pressed)) = interaction_flags(picking) else {
            if *hovered_entity == Some(entity) {
                *hovered_entity = None;
            }
            continue;
        };

        let blocked = disabled_marker.is_some()
            || md3_disabled.is_some()
            || state.is_some_and(|state| state.disabled);
        // A touch-only-covered entity never hovers, press included;
        // a simultaneous hovering pointer keeps its hover.
        let touch_only = hover_map
            .as_deref()
            .is_some_and(|map| bevy_ui_foundation::is_touch_only_hover(map, entity));
        let hovered = pointer_over && !touch_only && !blocked;
        // A tap cancelled past the slop (#386) drops the pressed look
        // at the crossing moment, like Flutter's `onTapCancel`, unless a
        // switch drag takes the reaction over.
        let slop_exceeded = tap_slop.is_some_and(|tracker| tracker.exceeded) && !held_by_drag;
        // A contested press shows nothing before its deadline, and
        // nothing after a competing long press has won it.
        let withheld = deadline.is_some_and(|deadline| deadline.waiting || deadline.lost);
        let pressed = pressed && !blocked && !slop_exceeded && !withheld;

        commands
            .entity(entity)
            .entry::<Md3InteractionState>()
            .or_default()
            .and_modify(move |mut state| {
                if state.hovered != hovered {
                    state.hovered = hovered;
                }
                if state.pressed != pressed {
                    state.pressed = pressed;
                }
            });

        if pointer_over && !touch_only {
            // Keep tracking a blocked pointer-over entity: its cursor
            // property still resolves the disabled slot (MAT-25).
            *hovered_entity = Some(entity);
        } else if *hovered_entity == Some(entity) {
            *hovered_entity = None;
        }
    }

    // Re-resolve the active pointer cursor every pass, not only when the
    // hovered entity's own components changed: ancestor state changes
    // (`focused`/`selected`/`scrolledUnder`/`disabled`), an ancestor
    // `Md3MouseCursor` insert/removal, and scene changes must update the
    // cursor while the pointer rests on the same widget (MAT-25).
    if let Some(entity) = *hovered_entity {
        let cursor_state = lookups.active_pointers.get(entity).ok().and_then(
            |(picking, disabled_marker, md3_disabled)| {
                cursor_state_for_entity(
                    lookups.states.get(entity).ok(),
                    *picking,
                    disabled_marker,
                    md3_disabled,
                )
            },
        );
        if let Some(cursor_state) = cursor_state {
            *desired_cursor = cursor_icon_for(entity, cursor_state, &lookups);
        } else {
            *hovered_entity = None;
            *desired_cursor = SystemCursorIcon::default();
        }
    } else {
        *desired_cursor = SystemCursorIcon::default();
    }

    // Canonical owner (WP-27-1/F-27): while `CursorIconPlugin` is
    // registered, publish the resolved icon as an `EntityCursor`
    // stamp on the hovered entity and let the plugin write the
    // window. The stamp is removed when the hover ends, but only
    // while it still matches the one this pass wrote, so a host stamp
    // on the same entity is never clobbered on removal.
    if cursor_plugin.is_some_and(|probe| probe.0) {
        let desired = hovered_entity.map(|entity| (entity, *desired_cursor));
        if *stamped_cursor != desired {
            if let Some((stamped_entity, stamped_icon)) = stamped_cursor.take()
                && entity_cursors
                    .get(stamped_entity)
                    .is_ok_and(|cursor| *cursor == EntityCursor::System(stamped_icon))
            {
                commands.entity(stamped_entity).remove::<EntityCursor>();
            }
            if let Some((entity, icon)) = desired {
                commands.entity(entity).insert(EntityCursor::System(icon));
                *stamped_cursor = Some((entity, icon));
            }
        }
        return;
    }

    // Apply the tracked icon to every window, writing only on change (and
    // never clobbering a host-installed custom cursor).
    for (window_entity, current) in &windows {
        // `as_system` is `None` for a host-installed custom cursor, which
        // must never be clobbered.
        let needs_write = current.is_none_or(|cursor| {
            cursor
                .as_system()
                .is_some_and(|icon| *icon != *desired_cursor)
        });
        if needs_write {
            commands
                .entity(window_entity)
                .insert(CursorIcon::System(*desired_cursor));
        }
    }
}

/// Resolves the cursor for a hovered entity by walking it and its ancestors.
///
/// An explicit [`Md3MouseCursor`] state property on the widget or
/// an ancestor wins over the marker-derived cursor
/// (MAT-06/MAT-18):
/// * a resolved `MouseCursor::System` icon is used directly,
/// * `MouseCursor::Defer` skips the current entity's markers and
///   continues with the parent, and
/// * an unresolved state (`None`) falls through to the markers
///   below.
///
/// The pointer state (`hovered`/`pressed`/`disabled`) propagates
/// up the ancestor walk so an ancestor cursor property sees the
/// live widget state, including the disabled slot of a
/// pointer-over disabled widget (MAT-25).
///
/// Enabled text fields ([`Md3TextFieldState`]) get the text cursor;
/// disabled text fields keep the default cursor.
///
/// Scrollbars get the plain arrow.
///
/// Flutter's `RawScrollbar.updateMouseCursor` resolves to
/// `SystemMouseCursors.basic` while the pointer is over the
/// painted scrollbar or dragging the thumb, and defers to the
/// ancestor cursor elsewhere
/// (`widgets/scrollbar.dart:2312-2321`).
///
/// Returning `Default` here stops the walk so an ancestor text
/// field cannot leak its I-beam onto the thumb.
///
/// Buttons, checkboxes, radios, switches, sliders, slider thumbs,
/// icon slots, and generic [`Md3PointerCursor`] hosts follow
/// Flutter's adaptive clickable cursor
/// (`WidgetStateMouseCursor.adaptiveClickable`, B15):
/// * click on the web,
/// * basic on non-web platforms, and
/// * always basic while the hovered entity or any ancestor is
///   disabled (`Md3Disabled`, `InteractionDisabled`, or
///   `Md3InteractionState::disabled`).
///
/// Anything else keeps the platform default.
/// The leaf-most match wins, so a thumb reports its own kind
/// instead of its slider's or track's.
fn cursor_icon_for(
    entity: Entity,
    hovered_state: Md3InteractionState,
    lookups: &CursorLookups,
) -> SystemCursorIcon {
    // Disabled-ness is inherited through the ancestor chain: a hovered
    // child of a disabled root must resolve the basic cursor instead of
    // leaking the root's clickable marker as a pointer hand.
    let disabled = hovered_state.disabled
        || self_and_ancestors(entity, &lookups.parents)
            .take(MAX_THEME_CONTEXT_DEPTH)
            .any(|ancestor| {
                lookups.disabled_entities.contains(ancestor)
                    || lookups
                        .states
                        .get(ancestor)
                        .is_ok_and(|state| state.disabled)
            });
    // Shared ancestor walk at the theme-context depth cap (the previous
    // magic literal 64); the cap only guards against a corrupted hierarchy
    // cycle, since real widget trees are a handful of levels deep.
    let mut resolved = None;
    let mut propagated = hovered_state;
    for ancestor in self_and_ancestors(entity, &lookups.parents).take(MAX_THEME_CONTEXT_DEPTH) {
        let mut state = if ancestor == entity {
            hovered_state
        } else {
            let own = lookups.states.get(ancestor).copied().unwrap_or_default();
            Md3InteractionState {
                hovered: own.hovered || propagated.hovered,
                pressed: own.pressed || propagated.pressed,
                disabled: own.disabled
                    || lookups.disabled_entities.contains(ancestor)
                    || propagated.disabled,
                ..own
            }
        };
        if disabled {
            state.disabled = true;
        }
        propagated = state;
        if let Ok(cursor_property) = lookups.mouse_cursors.get(ancestor)
            && let Some(cursor) = cursor_property.resolve(state)
        {
            if cursor == MouseCursor::Defer {
                continue;
            }
            if let Some(icon) = cursor.system() {
                resolved = Some(icon);
                break;
            }
        }
        if lookups.text_fields.contains(ancestor) {
            resolved = Some(if state.disabled {
                SystemCursorIcon::Default
            } else {
                SystemCursorIcon::Text
            });
            break;
        }
        if lookups.scrollbars.get(ancestor).is_ok() {
            // Flutter paints no resize glyph on scrollbars: over the painted
            // track/thumb (hovered or dragged) the cursor is the basic arrow.
            resolved = Some(SystemCursorIcon::Default);
            break;
        }
        if lookups.clickables.contains(ancestor) || lookups.clickables_more.contains(ancestor) {
            resolved = Some(if state.disabled || !cfg!(target_arch = "wasm32") {
                SystemCursorIcon::Default
            } else {
                SystemCursorIcon::Pointer
            });
            break;
        }
    }
    resolved.unwrap_or_default()
}

/// Resolves `layout` onto `previous` axis-by-axis, keeping the previous
/// axis whenever the layout reports zero on it (not laid out yet).
fn resolve_positive_axes(previous: Vec2, layout: Vec2) -> Vec2 {
    Vec2::new(
        if layout.x > 0.0 { layout.x } else { previous.x },
        if layout.y > 0.0 { layout.y } else { previous.y },
    )
}

/// Resolves the effective hover and press flags from the picking interaction.
///
/// Returns `None` when the entity does not participate in the picking
/// system, so state changes that are unrelated to pointer input (for
/// example `selected`) do not clear hover. A pressed pointer also counts
/// as hovered, matching the pointer-aggregated state layer.
const fn interaction_flags(picking: Option<&PickingInteraction>) -> Option<(bool, bool)> {
    let Some(picking) = picking else {
        return None;
    };
    let pressed = matches!(picking, PickingInteraction::Pressed);
    let hovered = matches!(picking, PickingInteraction::Hovered);

    Some((hovered || pressed, pressed))
}

/// Builds the synthetic interaction state the cursor resolver reads for a
/// pointer-over entity: `hovered` is true even when the widget is blocked,
/// and `disabled` is true for [`InteractionDisabled`] or a disabled
/// [`Md3InteractionState`] (MAT-25). Returns `None` when the pointer is not
/// over the entity.
fn cursor_state_for_entity(
    state: Option<&Md3InteractionState>,
    picking: PickingInteraction,
    disabled_marker: Option<&InteractionDisabled>,
    md3_disabled: Option<&Md3Disabled>,
) -> Option<Md3InteractionState> {
    let (pointer_over, pressed) = interaction_flags(Some(&picking))?;
    if !pointer_over {
        return None;
    }
    let mut state = state.copied().unwrap_or_default();
    let blocked = disabled_marker.is_some() || md3_disabled.is_some() || state.disabled;
    state.hovered = true;
    state.pressed = pressed && !blocked;
    state.disabled = blocked;
    Some(state)
}

#[cfg(test)]
mod tests {
    use bevy::app::{App, Update};
    use bevy::math::Vec2;
    use bevy::prelude::MinimalPlugins;
    use bevy::ui::ScrollPosition;

    use super::apply_bevy_ui_scroll_offset_system;
    use crate::core::layout::Md3ScrollViewport;

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "unit-test fixture query must succeed; failure is a test failure"
    )]
    fn ballistic_coast_is_not_capped_by_the_viewport_input() {
        // WP-2/A-01+A-16 reversed test: there is no mirror any more, so
        // a foundation ballistic coast (seeded `scroll_velocity`, live
        // `ScrollPosition`) is never capped back to the host-desired
        // `Md3ScrollViewport::offset`. The viewport does not change
        // during the coast (foundation drivers never write it), so the
        // apply system's `Changed` filter stays silent and the
        // ballistic offset remains exactly where the coast put it.
        // Flutter reference: a ballistic activity owns the position
        // until it settles (`scrollable.dart:968`, `pointerScroll` and
        // drag activities replace each other, never a widget mirror).
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_systems(Update, apply_bevy_ui_scroll_offset_system);

        let mut viewport = Md3ScrollViewport::new(Vec2::new(0.0, 5_000.0), Vec2::new(0.0, 200.0));
        viewport.offset = Vec2::new(0.0, 40.0);
        let entity = app
            .world_mut()
            .spawn((viewport, ScrollPosition(Vec2::new(0.0, 40.0))))
            .id();
        // Settle the spawn-time `Changed` projection.
        app.update();
        assert_eq!(
            app.world()
                .entity(entity)
                .get::<ScrollPosition>()
                .unwrap()
                .0,
            Vec2::new(0.0, 40.0),
            "spawn: the host-desired offset projects into ScrollPosition"
        );

        // A drag fling seeds the foundation coast: state + position
        // advance without any viewport write.
        let mut state = bevy_ui_foundation::ScrollViewState::default();
        state.offset = Vec2::new(0.0, 100.0);
        state.scroll_velocity = Vec2::new(0.0, 500.0);
        app.world_mut().entity_mut(entity).insert(state);
        app.world_mut()
            .entity_mut(entity)
            .get_mut::<ScrollPosition>()
            .unwrap()
            .0 = Vec2::new(0.0, 100.0);
        app.update();
        assert_eq!(
            app.world()
                .entity(entity)
                .get::<ScrollPosition>()
                .unwrap()
                .0,
            Vec2::new(0.0, 100.0),
            "coasting: the ballistic offset remains (no mirror cap, no stale write-back)"
        );
        assert_eq!(
            app.world()
                .entity(entity)
                .get::<Md3ScrollViewport>()
                .unwrap()
                .offset,
            Vec2::new(0.0, 40.0),
            "the host input is untouched by the coast (readers use ScrollPosition)"
        );
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "unit-test fixture query must succeed; failure is a test failure"
    )]
    fn host_viewport_input_applies_without_an_animation_skip() {
        // The old animating/coasting skip is gone with the mirror: a
        // genuine host write to `Md3ScrollViewport::offset` is the
        // desired position (Flutter `ScrollController.jumpTo` forces
        // pixels immediately, `scroll_position_with_single_context.dart:197`),
        // so it lands in the same frame even while a coast velocity is
        // still seeded on the state.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_systems(Update, apply_bevy_ui_scroll_offset_system);

        let mut state = bevy_ui_foundation::ScrollViewState::default();
        state.offset = Vec2::new(0.0, 100.0);
        state.scroll_velocity = Vec2::new(0.0, 500.0);
        let viewport = Md3ScrollViewport::new(Vec2::new(0.0, 5_000.0), Vec2::new(0.0, 200.0));
        let entity = app
            .world_mut()
            .spawn((viewport, ScrollPosition(Vec2::new(0.0, 100.0)), state))
            .id();
        app.update();

        app.world_mut()
            .entity_mut(entity)
            .get_mut::<Md3ScrollViewport>()
            .unwrap()
            .offset = Vec2::new(0.0, 150.0);
        app.update();
        assert_eq!(
            app.world()
                .entity(entity)
                .get::<ScrollPosition>()
                .unwrap()
                .0,
            Vec2::new(0.0, 150.0),
            "a genuine host write applies immediately (no animation skip)"
        );
    }
}

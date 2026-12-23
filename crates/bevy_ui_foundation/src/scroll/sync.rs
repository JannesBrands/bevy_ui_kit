//! Sync system keeping `ScrollViewState`, `ScrollPosition`, and scrollbar overlays in agreement.

use super::config::ScrollConfig;
use super::constants::SCROLL_ACTIVITY_EPSILON_PX;
use super::constants::SCROLLABLE_RANGE_EPSILON_PX;
use super::constants::SCROLLBAR_MIN_INTERACTIVE_SIZE_PX;
use super::constants::SCROLLBAR_THICKNESS_PX;
use super::control::ScrollRestorationStore;
use super::control::ScrollTo;
use super::drag::ScrollDragTracker;
use super::drag::ScrollPanTracker;
use super::fixed_extent::FixedExtentSnap;
use super::multitouch::run_drag_watchdog;
use super::notifications::ScrollDirection;
use super::notifications::ScrollNotification;
use super::notifications::build_notification_depths;
use super::notifications::emit_notifications;
use super::notifications::scale_factor_for_node;
use super::overscroll_indicator::OverscrollIndicator;
use super::overscroll_indicator::OverscrollIndicatorMode;
use super::overscroll_indicator::stretch_paint_for;
use super::page_snap::PageSnap;
use super::physics::ScrollAxis;
use super::physics::ScrollPhysics;
use super::policy::ScrollBallisticOverride;
use super::scrollbar::ScrollViewScrollbarThumb;
use super::scrollbar::ScrollViewScrollbarTrack;
use super::scrollbar::ScrollbarSide;
use super::scrollbar::ScrollbarVisibility;
use super::state::ScrollAnimationCompleted;
use super::state::ScrollViewState;
use super::sync_paint::fix_wrapper_flex;
use super::sync_paint::paint_past_edge_wrapper;
use super::sync_paint::pin_track_geometry;
use super::sync_paint::thumb_state;
use super::view::ScrollContentWrapper;
use crate::motion::UiMotionConfig;
use crate::numeric::finite_or;
use bevy::color::Alpha;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::change_detection::Ref;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::message::MessageReader;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::query::With;
use bevy::ecs::query::Without;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Local;
use bevy::ecs::system::Query;
use bevy::ecs::system::Res;
use bevy::ecs::system::ResMut;
use bevy::input::ButtonInput;
use bevy::input::mouse::MouseButton;
use bevy::input::touch::Touches;
use bevy::math::Vec2;
use bevy::time::Time;
use bevy::ui::BackgroundColor;
use bevy::ui::BorderRadius;
use bevy::ui::ComputedNode;
use bevy::ui::Node;
use bevy::ui::RelativeCursorPosition;
use bevy::ui::ScrollPosition;
use bevy::ui::UiTransform;
use bevy::ui::Val;
use bevy::ui_widgets::ScrollArea;
use bevy::ui_widgets::ScrollbarDragState;
use bevy::ui_widgets::ScrollbarThumb as UiScrollbarThumb;
use std::collections::HashMap;

/// Whether the pointer is over the painted scrollbar, mirroring Flutter's
/// `ScrollbarPainter.hitTestInteractive(position, kind, forHover: true)`
/// (`widgets/scrollbar.dart:740-778`) as used by
/// `_MaterialScrollbarState.handleHover`
/// (`material_ui/scrollbar.dart:407-424`).
///
/// `RelativeCursorPosition.normalized` is centre-origin (`-0.5..=0.5` per
/// axis, Bevy `ui_focus_system`), so it is converted to pixels from the
/// viewport's top-left corner and matched against:
///
/// * the **strip**: within the current thickness of the trailing edge
///   (right for a vertical thumb, bottom for a horizontal one), over the
///   full track length — the only region that counts while the scrollbar is
///   visible, and
/// * while the fade opacity is exactly `0`, the **discovery region**: a
///   circle of radius [`SCROLLBAR_MIN_INTERACTIVE_SIZE_PX`] `/ 2` (`24 px`,
///   `_kMinInteractiveSize`) around the thumb centre, so a hidden scrollbar
///   can be found by hovering near where its thumb sits.
///
///   Flutter builds this region with `Rect.fromCircle` expanded into the
///   track rect; the circle-union-strip reading is what the tests pin here.
///
/// No cursor, a cursor outside the viewport, an unmeasured viewport, or a
/// non-scrollable view never counts as hovering the scrollbar.
fn pointer_over_scrollbar(
    state: &ScrollViewState,
    visibility: &ScrollbarVisibility,
    cursor: Option<&RelativeCursorPosition>,
    scrollable: bool,
) -> bool {
    if !scrollable {
        return false;
    }
    let Some(cursor) = cursor else {
        return false;
    };
    if !cursor.cursor_over {
        return false;
    }
    let Some(normalized) = cursor.normalized else {
        return false;
    };
    let viewport = state.viewport_extent;
    if !viewport.is_finite()
        || viewport.x <= 0.0
        || viewport.y <= 0.0
        || !normalized.is_finite()
        || normalized.x.abs() > 0.501
        || normalized.y.abs() > 0.501
    {
        return false;
    }

    // Centre-origin normalized coordinates -> pixels from the top-left.
    let pos = Vec2::new(
        ((normalized.x + 0.5) * viewport.x).clamp(0.0, viewport.x),
        ((normalized.y + 0.5) * viewport.y).clamp(0.0, viewport.y),
    );

    // The spawned thumb runs vertical unless the axis is horizontal; for
    // `Both` the axis with the larger scroll range drives the thumb,
    // mirroring `thumb_fraction_and_offset`.
    let horizontal_thumb = match visibility.axis {
        ScrollAxis::Horizontal => true,
        ScrollAxis::Vertical => false,
        ScrollAxis::Both => {
            let max_offset = state.finite_max_offset();
            max_offset.x > max_offset.y
        }
    };

    let thickness = if visibility.thickness.is_finite() && visibility.thickness > 0.0 {
        visibility.thickness
    } else if visibility.base_thickness_px.is_finite() && visibility.base_thickness_px > 0.0 {
        visibility.base_thickness_px
    } else {
        SCROLLBAR_THICKNESS_PX
    };

    // WP-9/S-20: the strip pins to the configured side (the leading
    // edge for `ScrollbarSide::Start`) and only spans the padded track
    // length along the main axis.
    let (pad_start, pad_end) = visibility.resolved_track_padding();
    let (main_pos, main_end) = if horizontal_thumb {
        (pos.x, viewport.x)
    } else {
        (pos.y, viewport.y)
    };
    let track_end = (main_end - pad_end).max(pad_start);
    let in_main_range = main_pos >= pad_start && main_pos <= track_end;
    // WP-8/FEHL-06: the cross-axis margin insets the painted strip
    // from its pinned edge, and the hover strip follows the paint.
    let cross_margin = visibility.resolved_cross_axis_margin_px();
    let cross_in = |width: f32| match (horizontal_thumb, visibility.side) {
        (true, ScrollbarSide::End) => {
            pos.y >= viewport.y - cross_margin - width && pos.y <= viewport.y - cross_margin
        }
        (true, ScrollbarSide::Start) => pos.y >= cross_margin && pos.y <= cross_margin + width,
        (false, ScrollbarSide::End) => {
            pos.x >= viewport.x - cross_margin - width && pos.x <= viewport.x - cross_margin
        }
        (false, ScrollbarSide::Start) => pos.x >= cross_margin && pos.x <= cross_margin + width,
    };

    if in_main_range && cross_in(thickness) {
        return true;
    }

    // Transparent-discovery rule: reachable only while fully faded out.
    // Flutter's `hitTestInteractive` expands the track rect to include the
    // `_kMinInteractiveSize` circle around the thumb centre
    // (`Rect.expandToInclude`), which widens the full-length track strip to
    // `thickness / 2 + _kMinInteractiveSize / 2` from the edge — the
    // discovery region is that widened strip at ANY main-axis position,
    // not a circle around the thumb (`widgets/scrollbar.dart:740-778`).
    if !visibility.opacity.is_finite() || visibility.opacity != 0.0 {
        return false;
    }
    let widened = SCROLLBAR_MIN_INTERACTIVE_SIZE_PX.mul_add(0.5, thickness * 0.5);
    in_main_range && cross_in(widened)
}

/// Keeps `bevy_ui`'s [`ScrollPosition`], scrollbar overlays, and page snapping
/// in sync with [`ScrollViewState`].
///
/// When [`ScrollViewState::auto_measure`] is `true` and the node carries a
/// [`ComputedNode`], the viewport and content extents are refreshed from the last
/// layout pass first.
///
/// That makes `ScrollView` scroll and its scrollbar thumb work
/// without any host-side `sync_*_extents` boilerplate, matching Flutter's
/// `Scrollable`, which measures `maxScrollExtent` and `viewportDimension` on every
/// layout pass.
///
/// [`ScrollViewState`] is the source of truth whenever it changed since the previous run (wheel
/// input, programmatic writes), and its clamped offset is written to [`ScrollPosition`].
///
/// Paint-mirrored reversed single-axis views mirror that as `max - offset`
/// (SCROLL-04/WP-3): offsets stay in Flutter pixels space, only the painted
/// position mirrors, and native writes un-mirror on adoption.
///
/// A [`ScrollPosition`] that changed on its own comes from native input,
/// either a dragged
/// [`bevy::ui_widgets::Scrollbar`] or a host write (primitives roots deliberately carry no stock
/// `bevy_ui_widgets::ScrollArea`, whose phase-blind wheel writes would be adopted here
/// and stop a seeded trackpad-pan coast). It is mirrored back into the state, clamped against
/// [`ScrollViewState::max_offset`], without writing on idle frames.
///
/// The one exception is a root that *does* carry the stock `ScrollArea` marker
/// (ARCH-01 guard): its phase-blind stock wheel writes are never adopted as native input.
/// The foundation state stays the single writer and the stock write is overwritten back,
/// so a host that accidentally stacks both consumers scrolls exactly once instead of
/// killing seeded coasts.
///
/// The same pass advances [`ScrollViewState::scroll_velocity`] through the
/// physics policy's ballistic simulation (drag-fling and trackpad-pan
/// momentum; plain wheel input applies its delta directly and never seeds
/// velocity).
///
/// It also finalizes mouse drags whose `PointerDragEnd` was swallowed by an
/// intermediate widget observer (see the watchdog below), and drives the
/// Flutter `RawScrollbar` fade/hover state machine on every
/// [`ScrollViewScrollbarTrack`] ([`ScrollbarVisibility`]).
///
/// It runs the ballistic snap of [`PageSnap`]
/// views and the fixed-extent settle of [`FixedExtentSnap`] views (fed
/// with the velocity captured before momentum is stopped; the
/// fixed-extent policy wins when both are present), triggers
/// [`ScrollAnimationCompleted`] once per finished
/// `animate_to`, consumes queued [`ScrollTo`] requests, emits
/// [`super::notifications::ScrollNotification`] lifecycle messages, and
/// applies/writes scroll restoration
/// ([`super::control::ScrollRestorationStore`], WP-6).
///
/// A [`ScrollConfig`] change re-materializes its flattened physics policy
/// ([`ScrollConfig::effective_physics`]) onto the state before anything
/// else reads the physics (SCROLL-01/WP-1), and a root's
/// [`ScrollBallisticOverride`] component feeds the ballistic spring hook.
/// [`UiMotionConfig::reduced_motion`] snaps or stops all of these instead of
/// animating them.
///
/// All thumbs are sized here: the built-in WP-9 bars are plain
/// [`Node`] thumbs (`paint_thumbs` writes their percent geometry),
/// while host-built native [`UiScrollbarThumb`] thumbs keep their
/// widget-driven sizing and only get color/radius painted here.
#[allow(
    clippy::too_many_lines,
    reason = "per-view orchestration is one pass over the shared queries"
)]
#[allow(
    clippy::implicit_hasher,
    reason = "the Local HashMap is system-private scratch state, not a caller-facing hasher-generic API"
)]
pub fn sync_scroll_views_system(
    time: Option<Res<Time>>,
    motion: Option<Res<UiMotionConfig>>,
    mouse_buttons: Option<Res<ButtonInput<MouseButton>>>,
    touches: Option<Res<Touches>>,
    mut scroll_to_reader: Option<MessageReader<ScrollTo>>,
    mut notifications: Option<MessageWriter<ScrollNotification>>,
    mut restoration_store: Option<ResMut<ScrollRestorationStore>>,
    mut commands: Commands,
    mut views: Query<(
        Entity,
        &mut ScrollViewState,
        &mut ScrollPosition,
        Option<&ComputedNode>,
        Option<&RelativeCursorPosition>,
        Option<&mut PageSnap>,
        Option<&mut FixedExtentSnap>,
        Option<&mut ScrollDragTracker>,
        Option<&mut ScrollPanTracker>,
        Option<Ref<'_, ScrollConfig>>,
        Option<&ScrollBallisticOverride>,
        Option<&OverscrollIndicator>,
    )>,
    parents: Query<&ChildOf>,
    // ARCH-01 adopt guard: roots carrying the stock `ScrollArea` marker
    // never have their `ScrollPosition` writes adopted (see the system
    // docs); a plain `contains` query keeps the views tuple unchanged.
    stock_scroll_areas: Query<(), With<ScrollArea>>,
    // The `Without` pair keeps this `&mut Node` read disjoint from
    // the thumb/track `&mut Node` queries below (B0001): wrappers
    // are never bars.
    mut wrappers: Query<
        (
            Entity,
            &ChildOf,
            Option<&mut UiTransform>,
            Option<&mut Node>,
            Option<&ComputedNode>,
        ),
        (
            With<ScrollContentWrapper>,
            Without<ScrollViewScrollbarTrack>,
            Without<ScrollViewScrollbarThumb>,
        ),
    >,
    mut thumbs: Query<
        (&ChildOf, &mut Node),
        (
            With<ScrollViewScrollbarThumb>,
            Without<ScrollViewScrollbarTrack>,
        ),
    >,
    // `mut` so `paint_thumbs` can read each track's visibility through
    // this same query (a second read-only visibility query would
    // conflict with the mutable one — B0001).
    mut bars: Query<
        (
            &ChildOf,
            &mut ScrollbarVisibility,
            &mut Node,
            &mut BackgroundColor,
            Option<&Children>,
        ),
        (
            With<ScrollViewScrollbarTrack>,
            Without<ScrollViewScrollbarThumb>,
        ),
    >,
    bar_thumbs: Query<
        (
            &mut BackgroundColor,
            Option<&mut UiScrollbarThumb>,
            Option<&ScrollbarDragState>,
        ),
        (
            With<ScrollViewScrollbarThumb>,
            Without<ScrollViewScrollbarTrack>,
        ),
    >,
    // Reused scratch, cleared — not dropped — between frames: `.0` is
    // the wrapper lookup (rebuilt lazily on the first bouncing view,
    // S-01), `.1` the notification depths (WP-7/SCROLL-13, rebuilt
    // before the per-view pass). One bundled `Local` because Bevy caps
    // a system at 16 parameters and this system is already there.
    mut scratch: Local<(HashMap<Entity, Entity>, HashMap<Entity, usize>)>,
) {
    let (wrappers_by_root, notification_depths) = &mut *scratch;
    let now_secs = time.as_deref().map_or_default(Time::elapsed_secs);
    let dt_secs = time.map_or_default(|time| time.delta_secs());
    let reduced_motion = motion.is_some_and(|motion| motion.reduced_motion);

    // Programmatic control (WP-6/F-04): drain queued `ScrollTo`
    // requests before the per-view pass, so a jump/animate issued
    // through `jump_scroll_to`/`animate_scroll_to` lands this frame.
    // A zero/non-finite duration jumps; anything else animates.
    if let Some(reader) = scroll_to_reader.as_mut() {
        for request in reader.read() {
            let request = *request;
            if let Ok((_, mut state, _, _, _, _, _, _, _, _, _, _)) = views.get_mut(request.entity)
            {
                if request.duration_secs.is_finite() && request.duration_secs > 0.0 {
                    state.animate_to(request.target, request.duration_secs, request.curve);
                } else {
                    let _ = state.jump_to(request.target);
                }
            }
        }
    }

    // Notification depths (WP-7/SCROLL-13): each view's depth is the
    // number of scroll roots enclosing it, counted over the parent
    // chain against the full root set — built before the per-view pass
    // (which holds the views query mutably) and only while a
    // notification writer exists to receive the values.
    if notifications.is_some() {
        let roots: Vec<Entity> = views.iter_mut().map(|(entity, ..)| entity).collect();
        build_notification_depths(notification_depths, roots, &parents);
    }

    // Content wrapper per root (S-01) is built lazily below, on the
    // first bouncing view that needs it.
    let mut wrappers_built = false;

    for (
        entity,
        mut state,
        mut scroll,
        computed,
        _,
        mut page_snap,
        mut fixed_extent_snap,
        mut drag_tracker,
        pan_tracker,
        view_config,
        ballistic_override,
        indicator_spec,
    ) in &mut views
    {
        // A config change this frame can flip the axis direction
        // (SCROLL-04/WP-3), which the wrapper-flex fix below must
        // chase even on clamping views.
        let view_config_changed = view_config.as_ref().is_some_and(DetectChanges::is_changed);
        // Snapshot change detection before this system touches the state
        // at all (restoration/config materialization below included):
        // these flags describe external writers only (wheel handler,
        // host `sync_*_extents`, native input). Own writes later in this
        // run either go through equality-gated normal `Mut` writes or
        // through `bypass_change_detection` + `set_changed()` exactly
        // when a semantic snapshot (offset/velocity/extents/tolerance)
        // actually differed — downstream `Changed<ScrollViewState>`
        // observers see real changes this frame, and Bevy's per-system
        // last-run tick keeps own writes from re-reading as external
        // next frame (ARCH-FND-01 ownership convention, see
        // [`ScrollViewState`]).
        let externally_changed = state.is_changed();
        let scroll_changed = scroll.is_changed();
        apply_restoration_and_config(
            &mut state,
            view_config.as_ref(),
            restoration_store.as_ref(),
            page_snap.is_some(),
        );

        // The watchdog only writes on a drag-finalize frame; snapshot
        // the semantic fields so a finalize is visible downstream
        // without marking idle views changed every frame.
        let watchdog_before = activity_snapshot(&state);
        run_drag_watchdog(
            state.bypass_change_detection(),
            drag_tracker.as_deref_mut(),
            mouse_buttons.as_deref(),
            touches.as_deref(),
            now_secs,
            reduced_motion,
        );
        flag_activity_change(&mut state, watchdog_before);
        // While a drag, a press-hold, or a trackpad pan drives this view,
        // ballistic momentum, overscroll settle, and page snapping must
        // not fight the pointer (Flutter's drag/hold activities own the
        // position until they end).
        let drag_holding = drag_tracker
            .as_ref()
            .is_some_and(|tracker| tracker.is_active())
            || pan_tracker
                .as_ref()
                .is_some_and(|tracker| tracker.is_active());
        // Velocity at activity end, captured before momentum is stopped
        // below so `PageSnap` can bias its target page like Flutter.
        let snap_velocity = state.scroll_velocity;

        // Auto-measure only while nobody else drives the extents: an external
        // writer (for example a host-specific `sync_*_extents` system) that ran
        // after our previous pass owns the values for this frame.
        if state.auto_measure
            && !externally_changed
            && let Some(computed) = computed
        {
            // `measure_from_computed` reports extent changes and also
            // refreshes the DPR tolerance; flag a change exactly when
            // either actually moved (an unchanged measurement is not a
            // write downstream observers should chase every frame).
            let tolerance_before = state.tolerance;
            let extents_changed = state
                .bypass_change_detection()
                .measure_from_computed(computed);
            if extents_changed || state.tolerance != tolerance_before {
                state.set_changed();
            }
        }

        let snap_defers = snap_defers_to_parent_ballistics(
            &state,
            page_snap.as_deref(),
            fixed_extent_snap.as_deref(),
            snap_velocity,
        );
        let snap_present = fixed_extent_snap.is_some() || page_snap.is_some();

        advance_scroll_activity(
            &mut state,
            snap_present && !snap_defers,
            drag_holding,
            dt_secs,
            reduced_motion,
            ballistic_override,
        );
        // A finished `animate_to` (including an immediate jump recorded
        // between frames) reports completion exactly once; a clamping
        // boundary abort reports `completed: false` (WP-6/S-17).
        // Gated on a pending completion (ARCH-FND-01): the drain takes
        // `&mut self`, so calling it idle would deref the `Mut` and
        // flag every view changed on every frame.
        if state.completed_animation.is_some()
            && let Some(done) = state.take_animation_completion_full()
        {
            commands.trigger(ScrollAnimationCompleted {
                entity,
                target: done.target,
                completed: done.completed,
            });
        }

        // A view painting past-edge travel through the wrapper owns
        // its offset in the state: the clamped `ScrollPosition` this
        // system wrote last frame must not be re-adopted as native
        // input (it would erase the share the wrapper is painting —
        // bouncing overscroll, S-01, or a legal negative offset,
        // WP-9).
        let painted_past_edge = state.paints_past_edge();
        let mut target = adopted_target(
            &mut state,
            &scroll,
            scroll_changed,
            // Any one of these blocks adoption (see `adopted_target`):
            // an external state write, a painted past-edge share,
            // or the ARCH-01 stock-`ScrollArea` guard.
            externally_changed || painted_past_edge || stock_scroll_areas.contains(entity),
        );

        if !drag_holding && !state.is_animating() && !snap_defers {
            target = snapped_target(
                &state,
                page_snap.as_deref_mut(),
                fixed_extent_snap.as_deref_mut(),
                target,
                snap_velocity,
                dt_secs,
                reduced_motion,
            );
        }
        // Gated (ARCH-FND-01): passing `&mut state` here would deref
        // the `Mut` and flag the view changed every frame, even when
        // the helper writes nothing. Its own guards re-check the
        // boundary conditions.
        if state.physics != ScrollPhysics::Bouncing
            && state.has_measured_extents()
            && state.scroll_velocity != Vec2::ZERO
        {
            drop_boundary_velocity(&mut state, target);
        }
        if state.offset != target {
            state.offset = target;
        }
        // `ScrollPosition` always stays inside the paintable range
        // (S-01/WP-9): Bevy's layout would clamp it anyway, and
        // writing the paint-clamped value explicitly keeps the
        // wrapper's share (below) the only past-edge travel — no
        // double-counting either way. The paint clamp
        // (`0..=max`, `state.paint_clamped_offset`) differs from
        // the legal clamp (`min..=max`) exactly by the legal
        // negative share of a nonzero-minimum view. A paint-mirrored
        // (reversed single-axis) view writes the mirrored
        // paint-clamped value instead (`max - pixels`,
        // SCROLL-04/WP-3) and records it as its own last write so
        // the adoption above never re-reads it as native input.
        let paint_window = state.painted_window_offset(target);
        let paint_target = state.paint_clamped_offset(target);
        let scroll_target = state.mirror_scroll_position(target);
        if scroll.0 != scroll_target {
            scroll.0 = scroll_target;
        }
        if state.paint_mirrored() && state.last_written_scroll_position != scroll_target {
            state.last_written_scroll_position = scroll_target;
        }

        // Wrapper paint runs for bouncing overscroll, for the
        // legal negative share of a nonzero-minimum view (WP-9), for
        // centered sliver views (their pixels-space state maps onto
        // a shifted spacer window whose past-edge share — the blank
        // band — travels through the wrapper), and for
        // stretch-indicator roots (WP-24-9: the same transform
        // carries the stretch scale) — one past-edge painting path.
        let stretch_spec =
            indicator_spec.is_some_and(|spec| spec.mode == OverscrollIndicatorMode::Stretch);
        let needs_wrapper_paint = state.physics == ScrollPhysics::Bouncing
            || state.finite_min_offset().min(Vec2::ZERO) != Vec2::ZERO
            || state.paint_window_shift != Vec2::ZERO
            || stretch_spec;
        if needs_wrapper_paint || view_config_changed {
            if !wrappers_built {
                wrappers_by_root.clear();
                for (wrapper, child_of, _transform, _node, _computed) in &wrappers {
                    wrappers_by_root.entry(child_of.parent()).or_insert(wrapper);
                }
                wrappers_built = true;
            }
            if view_config_changed {
                fix_wrapper_flex(entity, &state, wrappers_by_root, &mut wrappers);
            }
            if needs_wrapper_paint {
                let (stretch_scale, stretch_anchor) = if stretch_spec {
                    stretch_paint_for(&state)
                } else {
                    (Vec2::ONE, Vec2::ZERO)
                };
                paint_past_edge_wrapper(
                    entity,
                    paint_window,
                    paint_target,
                    state.paint_signs(),
                    stretch_scale,
                    stretch_anchor,
                    wrappers_by_root,
                    &mut wrappers,
                    &mut commands,
                );
            }
        }

        // Scroll lifecycle notifications (WP-6/F-05): derive Started/
        // Updated/UserScroll/Overscroll/Ended from the final offset and
        // the tracker-driven activity, and write the restoration entry
        // when the activity ends. Deliberately through bypass with no
        // `set_changed()`: the emit pass only drains sync-owned
        // bookkeeping (`pending_*`, `last_notified_offset`, flags,
        // metrics snapshot, indicator record — see the ownership
        // convention on [`ScrollViewState`]); every semantic change
        // this frame was already flagged by the gated writes above,
        // and marking the drain would read as an external write to
        // the next sync pass (ARCH-FND-01).
        let drag_scrolling = drag_tracker
            .as_ref()
            .is_some_and(|tracker| tracker.is_scrolling());
        let pan_active = pan_tracker
            .as_ref()
            .is_some_and(|tracker| tracker.is_active());
        // User-driven this frame (WP-7/SCROLL-13): a scrolling drag/pan
        // tracker, or a delta applied through `apply_user_offset` /
        // `scroll_by` since the last pass (wheel instant steps, thumb
        // drags, nested hand-offs — recorded as the pending user
        // direction, which `emit_notifications` also drains and ORs).
        // Ballistic, animated, and externally written motion stays
        // `false` here.
        let user_active =
            drag_scrolling || pan_active || state.pending_user_direction != ScrollDirection::Idle;
        let depth = notification_depths.get(&entity).copied().unwrap_or(0);
        let scale_factor = scale_factor_for_node(computed);
        emit_notifications(
            &mut notifications,
            entity,
            state.bypass_change_detection(),
            drag_scrolling || pan_active,
            user_active,
            depth,
            scale_factor,
            restoration_store.as_deref_mut(),
        );
    }

    paint_thumbs(&mut thumbs, &parents, &views, &mut bars);
    paint_scrollbars(
        dt_secs,
        reduced_motion,
        &views,
        bars,
        &mut thumbs,
        bar_thumbs,
    );
}

/// Restoration lookup plus physics-policy materialization for one
/// view.
///
/// Extracted from [`sync_scroll_views_system`]. Runs after the caller's
/// external-change snapshot, so its writes go through normal `Mut` change
/// detection: a restoration jump and a config-driven physics
/// materialization are real changes downstream observers must see this
/// frame (ARCH-FND-01).
fn apply_restoration_and_config(
    state: &mut Mut<ScrollViewState>,
    view_config: Option<&Ref<'_, ScrollConfig>>,
    restoration_store: Option<&ResMut<'_, ScrollRestorationStore>>,
    page_snap_present: bool,
) {
    // Restoration (WP-6/F-15, bucket-scoped by WP-16/SCROLL-08): the
    // first sync pass of a view spawned with a `restoration_id` reads
    // its saved offset back from its bucket (default `""`) before any
    // measurement can clamp it (unmeasured axes keep their initial
    // offset per S-30).
    if !state.restoration_applied && restoration_store.is_some() {
        state.restoration_applied = true;
        // `keep_scroll_offset == false` (WP-4 gate) never reads the
        // store either; the lookup still counts as applied so a later
        // live flip does not resurrect a stale entry mid-life.
        let saved = match (state.restoration_id.as_deref(), restoration_store) {
            (Some(id), Some(store)) if state.keep_scroll_offset => {
                let bucket = state.restoration_bucket.as_deref().unwrap_or("");
                store.saved_offset_bucketed(bucket, id)
            }
            _ => None,
        };
        if let Some(saved_offset) = saved {
            let _ = state.jump_to(saved_offset);
            if state.last_notified_offset != state.offset {
                state.last_notified_offset = state.offset;
            }
        }
    }

    // Physics-policy materialization (SCROLL-01/WP-1): a changed
    // `ScrollConfig` re-flattens onto the state before the watchdog,
    // the ballistic advance, or painting read any physics value this
    // frame; idempotent on the spawn frame. The axis direction
    // mirrors alongside (SCROLL-04/WP-3) so paint/thumb/ensure-visible
    // readers see the same direction the input paths derive from
    // the live config.
    if let Some(config) = view_config
        && config.is_changed()
    {
        let effective = config.effective_physics();
        state.apply_effective_physics(&effective);
        // `PageScrollPhysics.allowImplicitScrolling == false`
        // (`widgets/page_view.dart:639`; S-07/WP-4): materialization
        // just re-derived the flag from the base physics, so a
        // page-snap view without an explicit policy override gets
        // its spawn default back (the spawn-inserted `ScrollConfig`
        // counts as changed on the first pass).
        if page_snap_present
            && !super::view::policy_sets_allow_implicit_scrolling(config.physics_policy.as_ref())
        {
            state.allow_implicit_scrolling = false;
        }
        let axis = state.axis;
        state.axis_direction = config.axis_direction_for(axis);
    }
}

/// Whether a snap policy defers to the parent ballistics this frame.
///
/// Extracted from [`sync_scroll_views_system`]: `PageScrollPhysics`
/// defers when the activity sits at/past an edge moving away from the
/// range (S-16), `FixedExtentSnap` defers identically for its
/// scenarios 1–2, and the fixed-extent policy wins when both are
/// present (the more specific raster).
fn snap_defers_to_parent_ballistics(
    state: &ScrollViewState,
    page_snap: Option<&PageSnap>,
    fixed_extent_snap: Option<&FixedExtentSnap>,
    snap_velocity: Vec2,
) -> bool {
    let max_offset = state.finite_max_offset();
    let (offset_main, max_main, velocity_main) = match state.axis {
        ScrollAxis::Horizontal => (state.offset.x, max_offset.x, snap_velocity.x),
        ScrollAxis::Both if max_offset.x > max_offset.y => {
            (state.offset.x, max_offset.x, snap_velocity.x)
        }
        _ => (state.offset.y, max_offset.y, snap_velocity.y),
    };
    fixed_extent_snap.map_or_else(
        || {
            page_snap.is_some_and(|snap| {
                snap.defers_to_parent_ballistics(offset_main, max_main, velocity_main)
            })
        },
        |snap| snap.defers_to_parent_ballistics(offset_main, max_main, velocity_main),
    )
}

/// Resolves the offset target for one view.
///
/// Extracted from [`sync_scroll_views_system`]: native `ScrollPosition`
/// input owns the position (stopping momentum) unless adoption is
/// blocked.
///
/// Adoption is blocked when the state itself changed externally, a
/// bouncing overscroll is being painted, or the root carries the stock
/// `ScrollArea` marker (ARCH-01 guard: the stock phase-blind wheel
/// consumer must never win over the foundation state on a foundation
/// root). Clamping views clamp the result, bouncing views keep it raw.
fn adopted_target(
    state: &mut Mut<ScrollViewState>,
    scroll: &Mut<ScrollPosition>,
    scroll_changed: bool,
    adoption_blocked: bool,
) -> Vec2 {
    // Paint-mirrored views (SCROLL-04/WP-3): the sync pass's own
    // mirrored write must never be adopted back (the un-mirror
    // would drift with the measured maximum), so a `ScrollPosition`
    // equal to the last written value reads as our own frame, not
    // native input. A genuinely different write un-mirrors into
    // pixels space below.
    let own_write = state.paint_mirrored() && scroll.0 == state.last_written_scroll_position;
    let target = if scroll_changed && !adoption_blocked && !own_write {
        // Native input (scrollbar thumb drag or host `jumpTo`) owns the
        // position; a drag must also stop momentum. Gated on a nonzero
        // velocity so the adoption frame is flagged only when the stop
        // actually writes (ARCH-FND-01).
        if state.scroll_velocity != Vec2::ZERO {
            state.stop_momentum();
        }
        if scroll.0.is_finite() {
            state.unmirror_scroll_position(scroll.0)
        } else {
            state.offset
        }
    } else {
        // `state.offset` already includes this frame's wheel delta and
        // ballistic step, so it wins over a stale `ScrollPosition`.
        state.offset
    };
    // While extents are unmeasured the initial offset must survive instead
    // of being clamped to the zero-sized viewport. A bouncing view may
    // also sit out of range while its spring returns it, so only
    // clamping views are clamped here.
    if state.physics == ScrollPhysics::Bouncing {
        target
    } else {
        state.clamped_offset(target)
    }
}

/// Applies the winning snap policy to `target` (extracted from
/// [`sync_scroll_views_system`]); the fixed-extent policy wins over
/// the page snap when both are present.
fn snapped_target(
    state: &ScrollViewState,
    page_snap: Option<&mut PageSnap>,
    fixed_extent_snap: Option<&mut FixedExtentSnap>,
    target: Vec2,
    snap_velocity: Vec2,
    dt_secs: f32,
    reduced_motion: bool,
) -> Vec2 {
    fixed_extent_snap.map_or_else(
        || {
            page_snap.map_or(target, |snap| {
                apply_page_snap(state, snap, target, snap_velocity, dt_secs, reduced_motion)
            })
        },
        |snap| apply_fixed_extent_snap(state, snap, target, snap_velocity, dt_secs, reduced_motion),
    )
}

/// Semantic snapshot of a view's activity: the fields downstream
/// `Changed<ScrollViewState>` observers care about. Animation-internal
/// progress (elapsed time, pending-overscroll accumulations) is
/// sync-owned bookkeeping and intentionally excluded.
const fn activity_snapshot(state: &ScrollViewState) -> (Vec2, Vec2) {
    (state.offset, state.scroll_velocity)
}

/// Flags `state` changed exactly when its activity snapshot moved
/// across a bypassed step (watchdog finalize, driven animation,
/// ballistic advance — ARCH-FND-01): real motion is visible to
/// downstream observers the same frame, idle steps stay silent.
fn flag_activity_change(state: &mut Mut<ScrollViewState>, before: (Vec2, Vec2)) {
    if before != activity_snapshot(state) {
        state.set_changed();
    }
}

/// Advances the programmatic/ballistic activity owning a view's
/// position (extracted from [`sync_scroll_views_system`]).
fn advance_scroll_activity(
    state: &mut Mut<ScrollViewState>,
    snap_present: bool,
    drag_holding: bool,
    dt_secs: f32,
    reduced_motion: bool,
    ballistic_override: Option<&ScrollBallisticOverride>,
) {
    // A programmatic `animate_to` drive owns the position: step it and
    // suppress momentum/page snapping until it finishes (Flutter's driven
    // activity replaces the ballistic one).
    let animating = state.is_animating();
    if animating {
        let before = activity_snapshot(state);
        let _ = state
            .bypass_change_detection()
            .advance_animation(dt_secs, reduced_motion);
        flag_activity_change(state, before);
    } else if !drag_holding {
        // Continue a drag-fling scroll through the physics policy's
        // ballistic simulation. Snapping (page or fixed-extent) owns
        // the position once it starts, so a snapping view stops its
        // momentum immediately (its velocity was captured above) and
        // lets the snap policy pick the target from it.
        let had_momentum = state.scroll_velocity != Vec2::ZERO;
        // A stationary release out of range (bouncing rubber-band at
        // rest, or a clamping spring-back) has zero velocity but still
        // owns a ballistic simulation in Flutter (`goBallistic(0)`).
        // `jump_to_without_settling` (WP-6/F-16) suppresses the settle
        // until a new activity clears it.
        let needs_settle =
            state.has_measured_extents() && state.out_of_range() && !state.suppress_settle;
        if had_momentum || needs_settle {
            if snap_present {
                if state.scroll_velocity != Vec2::ZERO {
                    state.stop_momentum();
                }
                // Reduced motion snaps a bouncing overscroll straight
                // back into range instead of leaving it stuck (the
                // non-paged path gets the same snap from
                // `advance_momentum`).
                if reduced_motion
                    && state.physics == ScrollPhysics::Bouncing
                    && state.has_measured_extents()
                    && state.out_of_range()
                {
                    let clamped = state
                        .offset
                        .clamp(state.finite_min_offset(), state.finite_max_offset());
                    if state.offset != clamped {
                        state.offset = clamped;
                    }
                }
            } else {
                let before = activity_snapshot(state);
                let _ = state
                    .bypass_change_detection()
                    .advance_momentum_with_ballistic_override(
                        dt_secs,
                        reduced_motion,
                        ballistic_override,
                    );
                flag_activity_change(state, before);
            }
        }
    }
}

/// Steps the ballistic page snap for one view and returns the snapped
/// target offset (extracted from [`sync_scroll_views_system`]).
fn apply_page_snap(
    state: &ScrollViewState,
    page_snap: &mut PageSnap,
    mut target: Vec2,
    snap_velocity: Vec2,
    dt_secs: f32,
    reduced_motion: bool,
) -> Vec2 {
    let max_offset = state.finite_max_offset();
    let (main_axis_is_vertical, offset_main, viewport_main, max_main, velocity_main) =
        match state.axis {
            ScrollAxis::Horizontal => (
                false,
                target.x,
                state.viewport_extent.x,
                max_offset.x,
                snap_velocity.x,
            ),
            ScrollAxis::Vertical => (
                true,
                target.y,
                state.viewport_extent.y,
                max_offset.y,
                snap_velocity.y,
            ),
            ScrollAxis::Both => {
                if max_offset.y >= max_offset.x {
                    (
                        true,
                        target.y,
                        state.viewport_extent.y,
                        max_offset.y,
                        snap_velocity.y,
                    )
                } else {
                    (
                        false,
                        target.x,
                        state.viewport_extent.x,
                        max_offset.x,
                        snap_velocity.x,
                    )
                }
            }
        };
    let next = page_snap.step_with_velocity_and_tolerance(
        dt_secs,
        offset_main,
        viewport_main,
        max_main,
        velocity_main,
        state.tolerance,
        reduced_motion,
    );
    if main_axis_is_vertical {
        target.y = next;
    } else {
        target.x = next;
    }
    target = if state.physics == ScrollPhysics::Bouncing {
        target
    } else {
        state.clamped_offset(target)
    };
    target
}

/// Steps the ballistic fixed-extent snap for one view and returns the
/// snapped target offset (extracted from [`sync_scroll_views_system`],
/// mirroring [`apply_page_snap`]).
fn apply_fixed_extent_snap(
    state: &ScrollViewState,
    snap: &mut FixedExtentSnap,
    mut target: Vec2,
    snap_velocity: Vec2,
    dt_secs: f32,
    reduced_motion: bool,
) -> Vec2 {
    let max_offset = state.finite_max_offset();
    let (main_axis_is_vertical, offset_main, max_main, velocity_main) = match state.axis {
        ScrollAxis::Horizontal => (false, target.x, max_offset.x, snap_velocity.x),
        ScrollAxis::Vertical => (true, target.y, max_offset.y, snap_velocity.y),
        ScrollAxis::Both => {
            if max_offset.y >= max_offset.x {
                (true, target.y, max_offset.y, snap_velocity.y)
            } else {
                (false, target.x, max_offset.x, snap_velocity.x)
            }
        }
    };
    let next = snap.step_with_velocity_and_tolerance(
        dt_secs,
        offset_main,
        max_main,
        velocity_main,
        state.tolerance,
        reduced_motion,
    );
    if main_axis_is_vertical {
        target.y = next;
    } else {
        target.x = next;
    }
    target = if state.physics == ScrollPhysics::Bouncing {
        target
    } else {
        state.clamped_offset(target)
    };
    target
}

/// Drops velocity pushing against a boundary reached by an external
/// write (extracted from [`sync_scroll_views_system`]).
fn drop_boundary_velocity(state: &mut ScrollViewState, target: Vec2) {
    // Drop velocity that pushes against a boundary reached by an external
    // write, so the view does not stay "stuck" after a momentum overshoot.
    // Bouncing views are exempt: their spring simulation owns the
    // velocity while returning from overscroll.
    if state.physics != ScrollPhysics::Bouncing
        && state.has_measured_extents()
        && state.scroll_velocity != Vec2::ZERO
    {
        let min_offset = state.finite_min_offset();
        let max_offset = state.finite_max_offset();
        let mut velocity = state.scroll_velocity;
        if (target.x <= min_offset.x && velocity.x < 0.0)
            || (target.x >= max_offset.x && velocity.x > 0.0)
        {
            velocity.x = 0.0;
        }
        if (target.y <= min_offset.y && velocity.y < 0.0)
            || (target.y >= max_offset.y && velocity.y > 0.0)
        {
            velocity.y = 0.0;
        }
        if velocity != state.scroll_velocity {
            state.scroll_velocity = velocity;
        }
    }
}

/// Converts thumb size/start fractions to percents, sanitizing
/// non-finite fractions to `0.0` first so the second clamp's upper
/// bound (`100.0 - size_pct`) is always finite and in range.
fn clamp_thumb_percent(fraction: f32, start_fraction: f32) -> (f32, f32) {
    let sanitize = |value: f32| finite_or(value, 0.0);
    let size_pct = (sanitize(fraction) * 100.0).clamp(0.0, 100.0);
    let start_pct = (sanitize(start_fraction) * 100.0).clamp(0.0, 100.0 - size_pct);
    (size_pct, start_pct)
}

/// Paints node-based scrollbar thumbs (extracted from
/// [`sync_scroll_views_system`]): since WP-9 the built-in bars are
/// node thumbs too, each reading its own track's axis/padding/min-thumb
/// from the parent track's [`ScrollbarVisibility`].
fn paint_thumbs(
    thumbs: &mut Query<
        (&ChildOf, &mut Node),
        (
            With<ScrollViewScrollbarThumb>,
            Without<ScrollViewScrollbarTrack>,
        ),
    >,
    parents: &Query<&ChildOf>,
    views: &Query<(
        Entity,
        &mut ScrollViewState,
        &mut ScrollPosition,
        Option<&ComputedNode>,
        Option<&RelativeCursorPosition>,
        Option<&mut PageSnap>,
        Option<&mut FixedExtentSnap>,
        Option<&mut ScrollDragTracker>,
        Option<&mut ScrollPanTracker>,
        Option<Ref<'_, ScrollConfig>>,
        Option<&ScrollBallisticOverride>,
        Option<&OverscrollIndicator>,
    )>,
    bars: &mut Query<
        (
            &ChildOf,
            &mut ScrollbarVisibility,
            &mut Node,
            &mut BackgroundColor,
            Option<&Children>,
        ),
        (
            With<ScrollViewScrollbarTrack>,
            Without<ScrollViewScrollbarThumb>,
        ),
    >,
) {
    for (child_of, mut node) in &mut *thumbs {
        // `thumb_state` returns track-relative size and start
        // fractions (WP-8: the main-axis margin inset is folded
        // into the start), so both percents read directly.
        let Some((axis, fraction, start_fraction)) =
            thumb_state(child_of.parent(), parents, views, bars)
        else {
            continue;
        };
        let (size_pct, start_pct) = clamp_thumb_percent(fraction, start_fraction);

        match axis {
            ScrollAxis::Vertical | ScrollAxis::Both => {
                let height = Val::Percent(size_pct);
                let top = Val::Percent(start_pct);
                if node.height != height {
                    node.height = height;
                }
                if node.top != top {
                    node.top = top;
                }
            }
            ScrollAxis::Horizontal => {
                let width = Val::Percent(size_pct);
                let left = Val::Percent(start_pct);
                if node.width != width {
                    node.width = width;
                }
                if node.left != left {
                    node.left = left;
                }
            }
        }
    }
}

/// Drives scrollbar visibility fades and paints tracks/thumbs
/// (extracted from [`sync_scroll_views_system`]).
fn paint_scrollbars(
    dt_secs: f32,
    reduced_motion: bool,
    views: &Query<(
        Entity,
        &mut ScrollViewState,
        &mut ScrollPosition,
        Option<&ComputedNode>,
        Option<&RelativeCursorPosition>,
        Option<&mut PageSnap>,
        Option<&mut FixedExtentSnap>,
        Option<&mut ScrollDragTracker>,
        Option<&mut ScrollPanTracker>,
        Option<Ref<'_, ScrollConfig>>,
        Option<&ScrollBallisticOverride>,
        Option<&OverscrollIndicator>,
    )>,
    mut bars: Query<
        (
            &ChildOf,
            &mut ScrollbarVisibility,
            &mut Node,
            &mut BackgroundColor,
            Option<&Children>,
        ),
        (
            With<ScrollViewScrollbarTrack>,
            Without<ScrollViewScrollbarThumb>,
        ),
    >,
    thumbs: &mut Query<
        (&ChildOf, &mut Node),
        (
            With<ScrollViewScrollbarThumb>,
            Without<ScrollViewScrollbarTrack>,
        ),
    >,
    mut bar_thumbs: Query<
        (
            &mut BackgroundColor,
            Option<&mut UiScrollbarThumb>,
            Option<&ScrollbarDragState>,
        ),
        (
            With<ScrollViewScrollbarThumb>,
            Without<ScrollViewScrollbarTrack>,
        ),
    >,
) {
    // Flutter `RawScrollbar` visibility, hover thickness/color, and painting.
    for (child_of, mut visibility, node, mut background, children) in &mut bars {
        let Ok((_, state, _, _, cursor, _, _, _, _, _, _, _)) = views.get(child_of.parent()) else {
            continue;
        };

        let max_offset = state.finite_max_offset();
        // Scrollable means the legal range has travel (WP-9: a
        // negative minimum alone is travel even at `max == 0`).
        let min_offset = state.finite_min_offset();
        let scrollable = match visibility.axis {
            ScrollAxis::Horizontal => max_offset.x - min_offset.x > SCROLLABLE_RANGE_EPSILON_PX,
            _ => max_offset.y - min_offset.y > SCROLLABLE_RANGE_EPSILON_PX,
        };
        let scrolled = (state.offset - visibility.last_offset).abs().max_element()
            > SCROLL_ACTIVITY_EPSILON_PX;

        // The thumb carries `ScrollbarDragState` while it is dragged
        // (native widget hosts, or the foundation's own WP-9 thumb-drag
        // observers). A drag keeps the bar revealed like Flutter's
        // `handleThumbPressStart` (fade timer cancelled), and the
        // painted color switches to the drag endpoint for the duration.
        let dragged = children.is_some_and(|children| {
            children.iter().any(|child| {
                bar_thumbs
                    .get_mut(*child)
                    .is_ok_and(|(_, _, drag)| drag.is_some_and(|drag| drag.dragging))
            })
        });
        // Hover means *over the painted scrollbar* (strip, plus the
        // transparent-discovery region around the thumb centre), never over
        // the viewport content in general — Flutter's `_hoverIsActive`.
        let hovered = pointer_over_scrollbar(state, &visibility, cursor, scrollable);

        // The fade/hover advance rewrites its fields every call, so
        // run it through bypass and flag the component only when a
        // field actually moved (ARCH-FND-01): a settled bar (fade at
        // target, idle timer capped) must not churn `Changed` on
        // idle frames, while any real animation progress still does.
        let before = *visibility;
        {
            let raw = visibility.bypass_change_detection();
            raw.last_offset = state.offset;
            raw.dragged = dragged;
            raw.advance(
                dt_secs,
                scrolled || dragged,
                hovered,
                scrollable,
                reduced_motion,
            );
        }
        if *visibility != before {
            visibility.set_changed();
        }

        let thickness = visibility.thickness;
        pin_track_geometry(node, &visibility, state);

        let opacity = visibility.eased_opacity();
        let track_alpha = if visibility.mode.track_visibility() {
            visibility.track_color.alpha() * opacity
        } else {
            0.0
        };
        let track_color = visibility.track_color.with_alpha(track_alpha);
        if background.0 != track_color {
            background.0 = track_color;
        }

        let painted = visibility.painted_thumb_color();
        let thumb_color = painted.with_alpha(painted.alpha() * opacity);
        // WP-9/S-19: the configured corner radius (raw bars are square).
        let radius = BorderRadius::all(Val::Px(visibility.resolved_corner_radius_px()));
        if let Some(children) = children {
            for child in children {
                let Ok((mut thumb_background, native_thumb, _)) = bar_thumbs.get_mut(*child) else {
                    continue;
                };
                if thumb_background.0 != thumb_color {
                    thumb_background.0 = thumb_color;
                }
                if let Some(mut native) = native_thumb
                    && native.border_radius != radius
                {
                    native.border_radius = radius;
                }
                // Node thumbs (the built-in WP-9 bars and host custom
                // bars) get the radius and cross-axis thickness here;
                // `paint_thumbs` owns their percent geometry.
                if let Ok((_, mut node)) = thumbs.get_mut(*child) {
                    if node.border_radius != radius {
                        node.border_radius = radius;
                    }
                    if visibility.axis == ScrollAxis::Horizontal {
                        let height = Val::Px(thickness);
                        if node.height != height {
                            node.height = height;
                        }
                    } else {
                        let width = Val::Px(thickness);
                        if node.width != width {
                            node.width = width;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{clamp_thumb_percent, sync_scroll_views_system};
    use crate::scroll::ScrollViewState;
    use bevy::app::{App, Update};
    use bevy::ecs::query::Changed;
    use bevy::ecs::resource::Resource;
    use bevy::ecs::schedule::IntoScheduleConfigs;
    use bevy::ecs::system::{Query, ResMut};
    use bevy::math::Vec2;
    use bevy::time::Time;
    use bevy::ui::ScrollPosition;
    use std::time::Duration;

    /// Per-frame `Changed<ScrollViewState>` observations from a probe
    /// chained after the sync pass (ARCH-FND-01).
    #[derive(Resource, Default)]
    struct ChangedProbe {
        changed_frames: Vec<bool>,
    }

    fn probe_scroll_changes(
        mut probe: ResMut<ChangedProbe>,
        changed: Query<&ScrollViewState, Changed<ScrollViewState>>,
    ) {
        probe.changed_frames.push(changed.iter().next().is_some());
    }

    #[test]
    fn scrollbar_thumb_percentages_survive_nan_inputs() {
        assert_eq!(clamp_thumb_percent(f32::NAN, f32::NAN), (0.0, 0.0));
        assert_eq!(clamp_thumb_percent(f32::NAN, 0.5), (0.0, 50.0));
        assert_eq!(clamp_thumb_percent(0.25, f32::NAN), (25.0, 0.0));
        assert_eq!(clamp_thumb_percent(0.25, 0.5), (25.0, 50.0));
        // The start never pushes the thumb past the track end.
        assert_eq!(clamp_thumb_percent(0.25, 2.0), (25.0, 75.0));
    }

    #[test]
    fn ballistic_motion_marks_scroll_changed_until_settled() {
        // Bare app (no `TimePlugin`): the manual `advance_by` below is
        // the exact `dt` the sync pass reads each frame, so the
        // ballistic step is deterministic.
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.init_resource::<ChangedProbe>();
        app.add_systems(
            Update,
            (sync_scroll_views_system, probe_scroll_changes).chain(),
        );

        let mut state = ScrollViewState {
            auto_measure: false,
            scroll_velocity: Vec2::new(0.0, 600.0),
            ..ScrollViewState::default()
        };
        state.set_extents(Vec2::new(0.0, 100.0), Vec2::new(0.0, 1000.0));
        let root = app
            .world_mut()
            .spawn((state, ScrollPosition(Vec2::ZERO)))
            .id();

        for _ in 0..300 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_millis(16));
            app.update();
            let frames = &app.world().resource::<ChangedProbe>().changed_frames;
            let settled =
                frames.len() >= 2 && !frames[frames.len() - 1] && !frames[frames.len() - 2];
            if settled {
                break;
            }
        }

        let frames = app
            .world()
            .resource::<ChangedProbe>()
            .changed_frames
            .clone();
        assert!(frames.len() >= 2, "probe must observe multiple frames");
        // Frame 0 is the spawn; frame 1 is pure ballistic motion: with
        // the old unconditional bypass the probe stayed silent here,
        // now the activity snapshot gate flags the real movement.
        assert!(
            frames[1],
            "ballistic motion must flag Changed<ScrollViewState>"
        );
        assert!(
            !frames[frames.len() - 1] && !frames[frames.len() - 2],
            "settled views must stay silent on idle frames"
        );
        let view = app.world().get::<ScrollViewState>(root);
        assert!(view.is_some());
        if let Some(view) = view {
            assert!(view.offset.y > 0.0, "the coast must move the offset");
            assert_eq!(view.scroll_velocity, Vec2::ZERO);
        }
    }
}

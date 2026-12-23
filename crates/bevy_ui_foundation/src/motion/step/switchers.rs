//! Step systems for hero flights and animated switchers.

use crate::core::{IntoUiElement, UiStyle};
use crate::display::UiOpacity;
use crate::input::OverlayHost;
use crate::layout::{TickerGate, TickerModeNode};
use crate::motion::animated_box::AnimatedPrimitiveCompleted;
use crate::motion::cross_fade_size::CrossFadeLayer;
use crate::motion::hero::{
    HeroCreateRectTween, HeroFlight, HeroFlightDirection, HeroFlightRequest,
    HeroFlightShuttleBuilder, HeroPlaceholderBuilder, HeroRegistry, HeroState, HeroTag,
};
use crate::motion::opacity_visibility::{AnimatedOpacityState, AnimatedVisibilityState};
use crate::motion::spring::UiMotionConfig;
use crate::motion::switcher_hero::{AnimatedSwitcherState, SwitcherChild};
use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::Without;
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::time::Time;
use bevy::ui::{ComputedNode, Node, PositionType, UiGlobalTransform, Val};
use std::cmp::Ordering;

/// Advances [`HeroState`] values.
pub(crate) fn step_heroes_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut heroes: Query<(Entity, &mut HeroState)>,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state) in &mut heroes {
        if !ticker_gate.allows(entity) {
            state.accrue_muted(dt_secs, reduced_motion, style);
            continue;
        }
        if state.step(dt_secs, reduced_motion, style) {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}

/// Resolves the laid-out `(origin, size)` rect of a hero entity in
/// logical pixels: the `ComputedNode`/`UiGlobalTransform` rect when the
/// hero has been laid out with a non-zero size (the same center-origin
/// convention the overlay positioning code uses), falling back to the
/// hero state's current rect when that carries a size.
fn hero_rect(
    entity: Entity,
    nodes: &Query<(&ComputedNode, &UiGlobalTransform)>,
    states: &Query<&HeroState>,
) -> Option<(Vec2, Vec2)> {
    if let Ok((computed, transform)) = nodes.get(entity) {
        let inverse = computed.inverse_scale_factor;
        let size = computed.size() * inverse;
        if size.x > 0.0 || size.y > 0.0 {
            let center = transform.translation * inverse;
            return Some((center - size * 0.5, size));
        }
    }
    let state = states.get(entity).ok()?;
    let (origin, size) = state.rect();
    (size.x > 0.0 || size.y > 0.0).then_some((origin, size))
}

/// Snapshot of a hero's direct children (empty when childless or gone).
fn hero_child_snapshot(entity: Entity, children: &Query<&Children>) -> Vec<Entity> {
    children
        .get(entity)
        .map_or_else(|_| Vec::new(), |held| held.iter().copied().collect())
}

/// How one hero's content participates in a flight.
struct HeroContentPlan {
    /// Children hidden in place under the hero.
    hidden: Vec<Entity>,
    /// The hero entity itself is hidden (it had no children).
    self_hidden: bool,
    /// Children taken under the shuttle as default-shuttle content.
    shuttle_children: Vec<Entity>,
}

/// Plans a hero's flight content: taken under the shuttle when
/// `take_for_shuttle` and the hero has children (Flutter's default
/// shuttle shows the arrival hero's child, `heroes.dart:144-147`),
/// otherwise hidden in place.
///
/// Hidden in place means every child when the hero has children (the
/// hero's own layout slot stays, so a placeholder can take the content's
/// place), or the hero entity itself when childless.
fn plan_hero_content(content: Vec<Entity>, take_for_shuttle: bool) -> HeroContentPlan {
    if take_for_shuttle && !content.is_empty() {
        return HeroContentPlan {
            hidden: Vec::new(),
            self_hidden: false,
            shuttle_children: content,
        };
    }
    if content.is_empty() {
        return HeroContentPlan {
            hidden: Vec::new(),
            self_hidden: true,
            shuttle_children: Vec::new(),
        };
    }
    HeroContentPlan {
        hidden: content,
        self_hidden: false,
        shuttle_children: Vec::new(),
    }
}

/// Queues the visibility/reparenting effects of a [`HeroContentPlan`]:
/// in-place children and a self-hidden hero become
/// [`Visibility::Hidden`] with their tickers paused.
///
/// The pause is `TickerModeNode { enabled: false }` (WP-23-4/OV-06):
/// Flutter keeps the offstage hero subtree built but stops its tickers
/// while the shuttle flies (`heroes.dart:144-147`-adjacent placeholder
/// handling).
///
/// Shuttle children are reparented under the shuttle entity; their
/// visibility is left untouched, so the default shuttle shows them
/// exactly as the hero did.
fn queue_hero_content_plan(
    commands: &mut Commands,
    entity: Entity,
    shuttle: Entity,
    plan: &HeroContentPlan,
) {
    if plan.self_hidden {
        commands
            .entity(entity)
            .insert((Visibility::Hidden, TickerModeNode { enabled: false }));
    }
    for child in &plan.hidden {
        commands
            .entity(*child)
            .insert((Visibility::Hidden, TickerModeNode { enabled: false }));
    }
    for child in &plan.shuttle_children {
        commands.entity(*child).insert(ChildOf(shuttle));
    }
}

/// Restores content hidden in place by a [`HeroContentPlan`] (visibility
/// inherited again, tickers re-enabled).
fn restore_hero_content(
    commands: &mut Commands,
    entity: Entity,
    hidden: &[Entity],
    self_hidden: bool,
) {
    if self_hidden {
        commands
            .entity(entity)
            .insert((Visibility::Inherited, TickerModeNode { enabled: true }));
    }
    for child in hidden {
        commands
            .entity(*child)
            .insert((Visibility::Inherited, TickerModeNode { enabled: true }));
    }
}

/// Resolves the arc control point for a new flight.
///
/// Precedence mirrors Flutter's `createHeroRectTween` (destination hero's
/// factory first, `heroes.dart:493`): the flight-target hero's
/// [`HeroCreateRectTween`], then the origin hero's, then the legacy
/// builder-supplied [`HeroState::arc_control`] on either hero (target
/// first); `None` (straight lerp) when nothing provides one.
fn resolve_arc_control(
    direction: HeroFlightDirection,
    source: Entity,
    dest: Entity,
    from_rect: (Vec2, Vec2),
    to_rect: (Vec2, Vec2),
    rect_tweens: &Query<&HeroCreateRectTween>,
    states: &Query<&HeroState>,
) -> Option<Vec2> {
    let (target, origin) = match direction {
        HeroFlightDirection::Push => (dest, source),
        HeroFlightDirection::Pop => (source, dest),
    };
    if let Ok(tween) = rect_tweens.get(target) {
        return tween.arc_control(from_rect, to_rect);
    }
    if let Ok(tween) = rect_tweens.get(origin) {
        return tween.arc_control(from_rect, to_rect);
    }
    if let Ok(state) = states.get(target)
        && state.arc_control.is_some()
    {
        return state.arc_control;
    }
    states.get(origin).ok().and_then(|state| state.arc_control)
}

/// Starts or diverts queued [`HeroRegistry`] flights.
///
/// Runs before the motion step chain so a flight requested between
/// frames spawns its shuttle on the next frame and is stepped in that
/// same frame.
///
/// For each pending request the paired heroes' rects are resolved
/// ([`hero_rect`]), the origin hero's content is hidden, the
/// flight-origin hero gains its placeholder (when configured), and the
/// shuttle mounts as a new entry on the overlay host — the request's
/// `overlay_host`, or the registry entity itself when the request does
/// not name one.
///
/// Without a shuttle builder at any level the arrival hero's children
/// fly under the shuttle (the default shuttle); with one, its content is
/// hidden in place.
///
/// A request whose tag is already flying diverts the shuttle: the
/// flight retargets onto the currently paired target rect
/// ([`HeroState::update_destination`]) and the new target's content
/// joins the flight (hidden in place, or taken under the shuttle in
/// default mode). The previous target stays hidden, matching Flutter's
/// diverted `endFlight(keepPlaceholder: true)` (`heroes.dart:590-610`).
///
/// `TickerMode` gate (WP-27-3/ANIM-15): while the registry entity
/// sits under a disabled gate its pending queue is not drained —
/// requests stay queued (no shuttle mounts, no hero content is
/// hidden) and are processed on the first enabled frame, so a
/// divert or a fresh flight begins at re-enable time instead of
/// mounting under the mute and freezing mid-flight.
pub(crate) fn process_hero_flight_requests_system(
    mut commands: Commands,
    mut registries: Query<(Entity, &mut HeroRegistry)>,
    mut hosts: Query<&mut OverlayHost>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    states: Query<&HeroState>,
    children: Query<&Children>,
    shuttle_builders: Query<&HeroFlightShuttleBuilder>,
    placeholder_builders: Query<&HeroPlaceholderBuilder>,
    rect_tweens: Query<&HeroCreateRectTween>,
    mut flights: Query<(Entity, &mut HeroFlight)>,
    ticker_gate: TickerGate,
) {
    for (registry_entity, mut registry) in &mut registries {
        if !registry.is_enabled() {
            registry.pending_clear();
            continue;
        }
        if !ticker_gate.allows(registry_entity) {
            continue;
        }
        let requests: Vec<_> = registry.pending_drain();
        for request in requests {
            let tag: HeroTag = request.tag.clone();
            let host_entity = request.overlay_host.unwrap_or(registry_entity);
            if hosts.get(host_entity).is_err() {
                continue;
            }
            let Some((source, dest)) = registry.pair(tag.clone()) else {
                continue;
            };
            // Self-heal stale registrations: a paired hero without a
            // HeroState is gone (or was never a Hero); drop it so a
            // re-registered route can pair again.
            let source_gone = states.get(source).is_err();
            if source_gone {
                registry.unregister_entity(source);
            }
            let dest_gone = states.get(dest).is_err();
            if dest_gone {
                registry.unregister_entity(dest);
            }
            if source_gone || dest_gone {
                continue;
            }

            if let Some(shuttle) = registry.flight_entity(tag) {
                divert_hero_flight(
                    &mut commands,
                    shuttle,
                    request,
                    source,
                    dest,
                    &nodes,
                    &states,
                    &children,
                    &mut flights,
                );
                continue;
            }

            begin_hero_flight(
                &mut commands,
                registry_entity,
                host_entity,
                request,
                source,
                dest,
                &mut hosts,
                &nodes,
                &states,
                &children,
                &shuttle_builders,
                &placeholder_builders,
                &rect_tweens,
                &mut registry,
            );
        }
    }
}

/// Recorded content lists of a just-begun flight (see
/// [`queue_begin_hero_content`]).
struct BeginHeroContent {
    /// Source hero children hidden in place.
    source_children: Vec<Entity>,
    /// Destination hero children hidden in place.
    dest_children: Vec<Entity>,
    /// Whether the source hero entity itself is hidden.
    source_self_hidden: bool,
    /// Whether the destination hero entity itself is hidden.
    dest_self_hidden: bool,
    /// Arrival-hero children taken under the shuttle (default mode).
    default_shuttle_children: Vec<Entity>,
}

/// Queues the origin/target [`HeroContentPlan`]s of a beginning flight
/// against its shuttle entity and maps them onto the source/dest
/// roles of the flight direction.
fn queue_begin_hero_content(
    commands: &mut Commands,
    shuttle: Entity,
    direction: HeroFlightDirection,
    origin: Entity,
    target: Entity,
    origin_plan: HeroContentPlan,
    target_plan: HeroContentPlan,
) -> BeginHeroContent {
    queue_hero_content_plan(commands, origin, shuttle, &origin_plan);
    queue_hero_content_plan(commands, target, shuttle, &target_plan);
    let HeroContentPlan {
        hidden: origin_hidden,
        self_hidden: origin_self_hidden,
        shuttle_children: _,
    } = origin_plan;
    let HeroContentPlan {
        hidden: target_hidden,
        self_hidden: target_self_hidden,
        shuttle_children: default_shuttle_children,
    } = target_plan;
    let (source_children, dest_children, source_self_hidden, dest_self_hidden) = match direction {
        HeroFlightDirection::Push => (
            origin_hidden,
            target_hidden,
            origin_self_hidden,
            target_self_hidden,
        ),
        HeroFlightDirection::Pop => (
            target_hidden,
            origin_hidden,
            target_self_hidden,
            origin_self_hidden,
        ),
    };
    BeginHeroContent {
        source_children,
        dest_children,
        source_self_hidden,
        dest_self_hidden,
        default_shuttle_children,
    }
}

/// Resolved geometry and rect math of a beginning flight (see
/// [`begin_flight_geometry`]).
struct BeginFlightGeometry {
    /// Flight state begun from the origin rect to the target rect.
    state: HeroState,
    /// Origin `(origin, size)` rect the shuttle starts at.
    from_rect: (Vec2, Vec2),
    /// Flight-origin hero entity.
    origin: Entity,
    /// Flight-target (arrival) hero entity.
    target: Entity,
}

/// Resolves a beginning flight's rects/curve and begins its
/// [`HeroState`]: source/destination rects from layout, mapped by
/// direction (push flies source → dest, pop mirrors), curve from the
/// request (pop flips unless a reverse curve is set), and the arc
/// control point from the heroes' rect-tween factories.
#[allow(
    deprecated,
    reason = "fallback preserves flipped() for Split/Threshold, which try_flipped rejects"
)]
fn begin_flight_geometry(
    request: &HeroFlightRequest,
    source: Entity,
    dest: Entity,
    nodes: &Query<(&ComputedNode, &UiGlobalTransform)>,
    states: &Query<&HeroState>,
    rect_tweens: &Query<&HeroCreateRectTween>,
) -> BeginFlightGeometry {
    let source_rect = hero_rect(source, nodes, states).unwrap_or((Vec2::ZERO, Vec2::ZERO));
    let dest_rect = hero_rect(dest, nodes, states).unwrap_or((Vec2::ZERO, Vec2::ZERO));
    let (from_rect, to_rect, origin, target) = match request.direction {
        HeroFlightDirection::Push => (source_rect, dest_rect, source, dest),
        HeroFlightDirection::Pop => (dest_rect, source_rect, dest, source),
    };
    let curve = match request.direction {
        HeroFlightDirection::Push => request.curve,
        HeroFlightDirection::Pop => request.reverse_curve.unwrap_or_else(|| {
            request
                .curve
                .try_flipped()
                .unwrap_or_else(|| request.curve.flipped())
        }),
    };
    let arc_control = resolve_arc_control(
        request.direction,
        source,
        dest,
        from_rect,
        to_rect,
        rect_tweens,
        states,
    );
    let mut state = HeroState::new(request.tag.clone());
    state.arc_control = arc_control;
    state.begin(
        from_rect.0,
        from_rect.1,
        to_rect.0,
        to_rect.1,
        request.duration_secs,
        curve,
    );
    BeginFlightGeometry {
        state,
        from_rect,
        origin,
        target,
    }
}

/// Starts a fresh flight for a request with no running flight:
/// resolves rects and curve, hides the origin hero's content, spawns
/// the origin hero's placeholder (when configured), and mounts the
/// shuttle on the overlay host.
///
/// The arrival hero's content is hidden in place in builder mode; in
/// default mode (no builder at any level) its children are reparented
/// under the shuttle instead, so the shuttle flies the destination
/// content like Flutter's default. Records the flight in the registry.
fn begin_hero_flight(
    commands: &mut Commands,
    registry_entity: Entity,
    host_entity: Entity,
    request: HeroFlightRequest,
    source: Entity,
    dest: Entity,
    hosts: &mut Query<&mut OverlayHost>,
    nodes: &Query<(&ComputedNode, &UiGlobalTransform)>,
    states: &Query<&HeroState>,
    children: &Query<&Children>,
    shuttle_builders: &Query<&HeroFlightShuttleBuilder>,
    placeholder_builders: &Query<&HeroPlaceholderBuilder>,
    rect_tweens: &Query<&HeroCreateRectTween>,
    registry: &mut HeroRegistry,
) {
    let tag = request.tag.clone();
    let BeginFlightGeometry {
        state: flight_state,
        from_rect,
        origin,
        target,
    } = begin_flight_geometry(&request, source, dest, nodes, states, rect_tweens);

    let shuttle_builder = request
        .shuttle_builder
        .clone()
        .or_else(|| shuttle_builders.get(target).ok().cloned())
        .or_else(|| shuttle_builders.get(origin).ok().cloned());
    // Flutter's default shuttle (`heroes.dart:144-147`): with no
    // builder from any level, the arrival hero's own children fly in
    // the shuttle instead of the shuttle showing nothing.
    let uses_default_shuttle = shuttle_builder.is_none();

    // Snapshot both heroes' content before any queued reparenting
    // changes the hierarchy the queries read.
    let source_content = hero_child_snapshot(source, children);
    let dest_content = hero_child_snapshot(dest, children);
    let (origin_content, target_content) = match request.direction {
        HeroFlightDirection::Push => (source_content, dest_content),
        HeroFlightDirection::Pop => (dest_content, source_content),
    };
    let origin_plan = plan_hero_content(origin_content, false);
    let target_plan = plan_hero_content(target_content, uses_default_shuttle);

    let placeholder = placeholder_builders
        .get(origin)
        .ok()
        .map(|builder| (builder.0)(from_rect.1).spawn_into(commands, Some(origin)));

    let start_size = from_rect.1.max(Vec2::ZERO);
    // Flutter wraps the shuttle in `IgnorePointer` (`heroes.dart:585-590`)
    // and a `FadeTransition` over `_heroOpacity` (full opacity unless the
    // flight aborts — see `step_hero_flights_system`): the shuttle root
    // is `Pickable::IGNORE` and carries the `UiOpacity` the fade-out
    // drives. (Bevy's `Pickable::IGNORE` covers the shuttle entity
    // itself, matching that wrapper at the root; descendants keep their
    // own pickability, as with every other `Pickable::IGNORE` root.)
    let shuttle = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(from_rect.0.x),
                top: Val::Px(from_rect.0.y),
                width: Val::Px(start_size.x),
                height: Val::Px(start_size.y),
                flex_shrink: 0.0,
                ..Node::default()
            },
            Pickable::IGNORE,
            UiOpacity(1.0),
            ChildOf(host_entity),
        ))
        .id();
    // The shuttle id exists now, so the planned hides/reparentings can
    // be queued against it; the flight component follows with the
    // recorded lists.
    let BeginHeroContent {
        source_children,
        dest_children,
        source_self_hidden,
        dest_self_hidden,
        default_shuttle_children,
    } = queue_begin_hero_content(
        commands,
        shuttle,
        request.direction,
        origin,
        target,
        origin_plan,
        target_plan,
    );
    commands.entity(shuttle).insert(HeroFlight {
        tag: tag.clone(),
        source,
        dest,
        registry: registry_entity,
        overlay_host: host_entity,
        direction: request.direction,
        state: flight_state,
        source_children,
        dest_children,
        source_self_hidden,
        dest_self_hidden,
        placeholder,
        uses_default_shuttle,
        default_shuttle_children,
        aborted: false,
        abort_progress: 0.0,
    });
    if let Some(builder) = shuttle_builder {
        (builder.0)().spawn_into(commands, Some(shuttle));
    }
    if let Ok(mut host) = hosts.get_mut(host_entity) {
        host.insert_entry(shuttle);
    }
    registry.set_flight(tag, shuttle);
}

/// Hangs a flight's default-shuttle children back under the previous
/// target hero, hidden (a diverted-away target stays hidden, like in
/// builder mode).
///
/// With `record_under_current_role` the returned children are also
/// recorded under the previous target's current source/dest role, so
/// arrival still restores them when that hero remains the arrival hero;
/// returns the returned children either way.
fn return_default_shuttle_children(
    commands: &mut Commands,
    shuttle: Entity,
    old_target: Entity,
    flights: &mut Query<(Entity, &mut HeroFlight)>,
    record_under_current_role: bool,
) -> Vec<Entity> {
    let Ok((_, mut flight)) = flights.get_mut(shuttle) else {
        return Vec::new();
    };
    let returned = std::mem::take(&mut flight.default_shuttle_children);
    for child in &returned {
        commands.entity(*child).insert(ChildOf(old_target));
        commands
            .entity(*child)
            .insert((Visibility::Hidden, TickerModeNode { enabled: false }));
    }
    if record_under_current_role {
        if old_target == flight.source {
            flight.source_children.clone_from(&returned);
            flight.source_self_hidden = false;
        } else if old_target == flight.dest {
            flight.dest_children.clone_from(&returned);
            flight.dest_self_hidden = false;
        }
    }
    returned
}

/// Joins one newly paired hero's content into a diverted flight:
/// queued per its [`HeroContentPlan`] (hidden in place, or taken
/// under the shuttle in default mode) and recorded in the flight's
/// restore lists for the hero's role (`is_source`).
///
/// `unhide_taken` restores visibility on taken children that a
/// previous pairing had hidden in place as the origin hero.
fn divert_prepare_hero(
    commands: &mut Commands,
    shuttle: Entity,
    hero: Entity,
    is_source: bool,
    take_for_shuttle: bool,
    unhide_taken: bool,
    children: &Query<&Children>,
    flights: &mut Query<(Entity, &mut HeroFlight)>,
) {
    let content = hero_child_snapshot(hero, children);
    let plan = plan_hero_content(content, take_for_shuttle);
    queue_hero_content_plan(commands, hero, shuttle, &plan);
    if unhide_taken {
        for child in &plan.shuttle_children {
            commands
                .entity(*child)
                .insert((Visibility::Inherited, TickerModeNode { enabled: true }));
        }
    }
    let HeroContentPlan {
        hidden,
        self_hidden,
        shuttle_children,
    } = plan;
    if let Ok((_, mut flight)) = flights.get_mut(shuttle) {
        if is_source {
            flight.source_children = hidden;
            flight.source_self_hidden = self_hidden;
        } else {
            flight.dest_children = hidden;
            flight.dest_self_hidden = self_hidden;
        }
        if take_for_shuttle {
            flight.default_shuttle_children = shuttle_children;
        }
    }
}

/// Diverts the running flight on `shuttle` onto the currently paired
/// target hero (see [`process_hero_flight_requests_system`]).
fn divert_hero_flight(
    commands: &mut Commands,
    shuttle: Entity,
    request: HeroFlightRequest,
    source: Entity,
    dest: Entity,
    nodes: &Query<(&ComputedNode, &UiGlobalTransform)>,
    states: &Query<&HeroState>,
    children: &Query<&Children>,
    flights: &mut Query<(Entity, &mut HeroFlight)>,
) {
    let target = match request.direction {
        HeroFlightDirection::Push => dest,
        HeroFlightDirection::Pop => source,
    };
    let target_rect = hero_rect(target, nodes, states).unwrap_or((Vec2::ZERO, Vec2::ZERO));
    // The previous target (when the pairing changed) stays hidden with
    // its content; only the new target's content joins the flight's
    // restore lists. The retarget is scoped so the flight borrow ends
    // before the content calls below borrow other queries.
    let (
        needs_hide_source,
        needs_hide_dest,
        old_source,
        old_dest,
        old_target,
        mut uses_default_shuttle,
    ) = {
        let Ok((_, mut flight)) = flights.get_mut(shuttle) else {
            return;
        };
        flight
            .state
            .update_destination(target_rect.0, target_rect.1);
        let old_source = flight.source;
        let old_dest = flight.dest;
        let old_target = match flight.direction {
            HeroFlightDirection::Push => old_dest,
            HeroFlightDirection::Pop => old_source,
        };
        let flags = (source != old_source, dest != old_dest);
        flight.source = source;
        flight.dest = dest;
        flight.direction = request.direction;
        (
            flags.0,
            flags.1,
            old_source,
            old_dest,
            old_target,
            flight.uses_default_shuttle,
        )
    };
    let target_changed = target != old_target;
    // A builder on the diverting request replaces the shuttle content.
    // In default mode that content is the previous target's real
    // children: hang them back (hidden, recorded under the previous
    // target's current role so arrival still restores them when it
    // remains the arrival hero) and switch to builder mode instead of
    // despawning them below.
    let mut returned_default_children: Vec<Entity> = Vec::new();
    if uses_default_shuttle && request.shuttle_builder.is_some() {
        returned_default_children =
            return_default_shuttle_children(commands, shuttle, old_target, flights, true);
        uses_default_shuttle = false;
        if let Ok((_, mut flight)) = flights.get_mut(shuttle) {
            flight.uses_default_shuttle = false;
        }
    }
    // In default mode the shuttle follows the diverted target
    // (Flutter rebuilds the shuttle from the new manifest): return
    // the previous target's taken children hidden, then take the new
    // target's below.
    if uses_default_shuttle && target_changed {
        return_default_shuttle_children(commands, shuttle, old_target, flights, false);
    }
    let default_take_target = uses_default_shuttle && target_changed;
    if needs_hide_source && !(default_take_target && source == target) {
        divert_prepare_hero(
            commands, shuttle, source, true, false, false, children, flights,
        );
    }
    if needs_hide_dest && !(default_take_target && dest == target) {
        divert_prepare_hero(
            commands, shuttle, dest, false, false, false, children, flights,
        );
    }
    if default_take_target {
        let was_in_flight = target == old_source || target == old_dest;
        divert_prepare_hero(
            commands,
            shuttle,
            target,
            request.direction == HeroFlightDirection::Pop,
            true,
            was_in_flight,
            children,
            flights,
        );
    }
    if let Some(builder) = request.shuttle_builder
        && let Ok(held) = children.get(shuttle)
    {
        for child in held.iter().copied() {
            // The snapshot predates the reparents queued above; the
            // previous target's returned children are real hero
            // content again and must never be despawned here.
            if !returned_default_children.contains(&child) {
                commands.entity(child).despawn();
            }
        }
        (builder.0)().spawn_into(commands, Some(shuttle));
    }
}

/// Shuttle opacity of an aborted flight at eased `progress` (Flutter's
/// `_heroOpacity` fade-out, `heroes.dart:680-686`): the reverse tween
/// chained through `Interval(abort_progress, 1.0)` falls linearly from
/// `1.0` at the abort progress to `0.0` at completion.
fn aborted_flight_opacity(abort_progress: f32, progress: f32) -> f32 {
    let start = UiStyle::sanitize_opacity(abort_progress);
    let current = UiStyle::sanitize_opacity(progress);
    if start >= 1.0 {
        return 0.0;
    }
    UiStyle::sanitize_opacity((1.0 - current) / (1.0 - start))
}

/// Re-reads the flight-target hero's live rect before a step
/// (Flutter's `onTick` destination update, `heroes.dart:661-679`): a
/// moved destination retargets via [`HeroState::update_destination`].
///
/// A target that no longer resolves to a finite rect (despawned, or
/// stripped of both state and laid-out rect) aborts the flight at its
/// current progress. A merely not-yet-laid-out hero (zero size while
/// still registered) keeps the last known rect.
fn track_hero_flight_target(
    flight: &mut HeroFlight,
    nodes: &Query<(&ComputedNode, &UiGlobalTransform)>,
    states: &Query<&HeroState>,
) {
    if flight.aborted {
        return;
    }
    let flight_target = match flight.direction {
        HeroFlightDirection::Push => flight.dest,
        HeroFlightDirection::Pop => flight.source,
    };
    match hero_rect(flight_target, nodes, states) {
        Some((target_origin, target_size))
            if target_origin.is_finite() && target_size.is_finite() =>
        {
            if target_origin != flight.state.to_origin || target_size != flight.state.to_size {
                flight.state.update_destination(target_origin, target_size);
            }
        }
        Some(_) => {
            flight.aborted = true;
            flight.abort_progress = UiStyle::sanitize_opacity(flight.state.progress());
        }
        None if states.get(flight_target).is_err() && nodes.get(flight_target).is_err() => {
            flight.aborted = true;
            flight.abort_progress = UiStyle::sanitize_opacity(flight.state.progress());
        }
        None => {}
    }
}

/// Lands a completed flight on its shuttle (Flutter's
/// `_performAnimationUpdate`, `heroes.dart:595-610`): arrival restores
/// the target hero and emits completion; a cancelled (aborted) flight
/// restores the origin hero instead and keeps the target hidden.
///
/// Either way the placeholder and shuttle despawn and the registry /
/// host entries are removed.
fn land_hero_flight(
    commands: &mut Commands,
    shuttle: Entity,
    flight: &mut HeroFlight,
    registries: &mut Query<&mut HeroRegistry>,
    hosts: &mut Query<&mut OverlayHost>,
) {
    let cancelled = flight.aborted;
    let (origin_hero, target_hero) = match flight.direction {
        HeroFlightDirection::Push => (flight.source, flight.dest),
        HeroFlightDirection::Pop => (flight.dest, flight.source),
    };
    let (restored, restored_children, restored_self_hidden) = if cancelled {
        match flight.direction {
            HeroFlightDirection::Push => (
                origin_hero,
                std::mem::take(&mut flight.source_children),
                flight.source_self_hidden,
            ),
            HeroFlightDirection::Pop => (
                origin_hero,
                std::mem::take(&mut flight.dest_children),
                flight.dest_self_hidden,
            ),
        }
    } else {
        match flight.direction {
            HeroFlightDirection::Push => (
                target_hero,
                std::mem::take(&mut flight.dest_children),
                flight.dest_self_hidden,
            ),
            HeroFlightDirection::Pop => (
                target_hero,
                std::mem::take(&mut flight.source_children),
                flight.source_self_hidden,
            ),
        }
    };
    restore_hero_content(commands, restored, &restored_children, restored_self_hidden);
    // Default-shuttle children are the target hero's real content:
    // hang them back under it (in flight order) before the shuttle
    // despawn below would take them with it. On arrival their
    // visibility was never changed for the flight; on a cancelled
    // landing the target stays hidden, so they go back hidden with
    // tickers paused.
    let default_shuttle_children = std::mem::take(&mut flight.default_shuttle_children);
    for child in &default_shuttle_children {
        commands.entity(*child).insert(ChildOf(target_hero));
        if cancelled {
            commands
                .entity(*child)
                .insert((Visibility::Hidden, TickerModeNode { enabled: false }));
        }
    }
    if let Some(placeholder) = flight.placeholder {
        commands.entity(placeholder).despawn();
    }
    let tag = flight.tag.clone();
    let registry_entity = flight.registry;
    let host_entity = flight.overlay_host;
    commands.entity(shuttle).despawn();
    if let Ok(mut registry) = registries.get_mut(registry_entity) {
        registry.remove_flight(&tag);
    }
    if let Ok(mut host) = hosts.get_mut(host_entity) {
        host.remove_entry(shuttle);
    }
    if !cancelled {
        commands.trigger(AnimatedPrimitiveCompleted {
            entity: target_hero,
        });
    }
}

/// Advances registry flights: tracks the target hero's live rect,
/// steps the rect math, writes the shuttle `Node` from
/// [`HeroState::rect`], and lands completed flights.
///
/// Live tracking (WP-23-4/OV-06, Flutter's `onTick`,
/// `heroes.dart:661-690`): before each step the flight-target hero's
/// rect is re-read and a moved destination retargets the flight via
/// [`HeroState::update_destination`] (no position jump, remaining
/// duration preserved).
///
/// When the target hero no longer resolves to a finite rect
/// (despawned or stripped of its laid-out rect), the flight aborts: it
/// keeps flying to its last destination while the shuttle fades out
/// over the remaining leg, then lands *cancelled*.
///
/// A cancelled landing restores the flight-origin hero's content and
/// leaves the target hidden (Flutter's dismissed branch,
/// `heroes.dart:603-609`), instead of the normal arrival landing.
///
/// Arrival hangs default-shuttle children back under the arriving hero,
/// restores it, keeps the departure hero hidden, removes any
/// placeholder, and emits [`AnimatedPrimitiveCompleted`] for the
/// arriving hero (`heroes.dart:590-610`).
///
/// The shuttle entry and registry flight are removed either way.
pub(crate) fn step_hero_flights_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut flights: Query<(Entity, &mut HeroFlight, &mut Node, Option<&mut UiOpacity>)>,
    mut registries: Query<&mut HeroRegistry>,
    mut hosts: Query<&mut OverlayHost>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    states: Query<&HeroState>,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (shuttle, mut flight, mut node, mut shuttle_opacity) in &mut flights {
        // `TickerMode` gate (WP-26-4/C-L16, muted accrual
        // WP-27-3/ANIM-15): a shuttle under a disabled gate (e.g.
        // an occluding overlay entry) accrues flight time — no
        // target tracking, no `Node` writes, no landing — and
        // jumps to the wall-clock rect (or lands outright) on the
        // first enabled frame.
        if !ticker_gate.allows(shuttle) {
            flight.state.accrue_muted(dt_secs, reduced_motion, style);
            continue;
        }
        track_hero_flight_target(&mut flight, &nodes, &states);
        let arrived = flight.state.step(dt_secs, reduced_motion, style);
        let (origin, size) = flight.state.rect();
        let size = size.max(Vec2::ZERO);
        let next_left = Val::Px(origin.x);
        let next_top = Val::Px(origin.y);
        let next_width = Val::Px(size.x);
        let next_height = Val::Px(size.y);
        if node.left != next_left {
            node.left = next_left;
        }
        if node.top != next_top {
            node.top = next_top;
        }
        if node.width != next_width {
            node.width = next_width;
        }
        if node.height != next_height {
            node.height = next_height;
        }
        if flight.aborted {
            let opacity = aborted_flight_opacity(flight.abort_progress, flight.state.progress());
            match &mut shuttle_opacity {
                Some(held) => {
                    if held.0.total_cmp(&opacity) != Ordering::Equal {
                        held.0 = opacity;
                    }
                }
                None => {
                    commands.entity(shuttle).insert(UiOpacity(opacity));
                }
            }
        }
        if !arrived {
            continue;
        }
        land_hero_flight(
            &mut commands,
            shuttle,
            &mut flight,
            &mut registries,
            &mut hosts,
        );
    }
}

/// Advances [`AnimatedSwitcherState`]: outgoing children fade out and are
/// despawned on completion; the current child fades in.
///
/// Local exclusion on the layer query: the switcher owns its layers'
/// [`UiOpacity`], so a layer that also carries an opacity/visibility state
/// or is a cross-fade layer is left to that owner instead.
pub(crate) fn step_switchers_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut switchers: Query<(Entity, &mut AnimatedSwitcherState)>,
    mut switcher_layers: Query<
        &mut UiOpacity,
        (
            Without<AnimatedOpacityState>,
            Without<AnimatedVisibilityState>,
            Without<CrossFadeLayer>,
        ),
    >,
    mut still_outgoing: Local<Vec<SwitcherChild>>,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    for (entity, mut state) in &mut switchers {
        if !ticker_gate.allows(entity) {
            // Muted accrual (WP-27-3/ANIM-15): both fades accrue;
            // layer writes, outgoing despawns, and the completion
            // event wait for the resume step.
            for child in &mut state.outgoing {
                child.fade.accrue_muted(dt_secs, reduced_motion, style);
            }
            state
                .current_fade
                .accrue_muted(dt_secs, reduced_motion, style);
            continue;
        }
        // Outgoing children fade out and are despawned on completion.
        // The survivor buffer is a reused `Local`: it is swapped with
        // the drained state vec below, so neither allocation (ours or
        // the state's) is dropped per frame.
        still_outgoing.clear();
        for mut child in state.outgoing.drain(..) {
            let _ = child.fade.step_styled(dt_secs, reduced_motion, style);
            if let Ok(mut opacity) = switcher_layers.get_mut(child.entity) {
                let next = UiStyle::sanitize_opacity(child.opacity());
                if opacity.0.total_cmp(&next) != Ordering::Equal {
                    opacity.0 = next;
                }
            }
            if child.fade.completed {
                commands.entity(child.entity).despawn();
            } else {
                still_outgoing.push(child);
            }
        }
        std::mem::swap(&mut state.outgoing, &mut *still_outgoing);

        let was_complete = state.current_fade.completed;
        let _ = state
            .current_fade
            .step_styled(dt_secs, reduced_motion, style);
        if let Some(current) = state.current_entity
            && let Ok(mut opacity) = switcher_layers.get_mut(current)
        {
            let next = UiStyle::sanitize_opacity(state.current_fade.value());
            if opacity.0.total_cmp(&next) != Ordering::Equal {
                opacity.0 = next;
            }
        }
        if !was_complete && state.current_fade.completed {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}

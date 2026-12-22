//! Search view panel spawn: the panel `Node` recipe, the header/list
//! divider, and the suggestion/result panel subtree.
//!
//! Split out of `search_bar.rs` (the builder + bar shell) to keep both
//! files under the line limit; `search_bar` re-exports these spawns so
//! the animation sync keeps importing them from there. The panel
//! mirrors Flutter's `SearchView` route (`search_anchor.dart`): a
//! `minWidth 360` / `minHeight 240` view (square and unpadded when
//! full-screen, radius `28`/`8` floating), a `1 dp` divider under the
//! header bar, then the suggestion/result slots.
//!
//! Since WP-26-9/MAT-20 the panel is an *overlay*, like Flutter's
//! route. WP-28-1/F-19-Rest completes the route's modal barrier, and
//! WP-29-1/F-47/F-48 mounts that transparent `OverlayPortal` scrim
//! ([`Md3SearchViewBarrier`]) at the viewport/route root (outside the
//! search root's padding, offset, scroll, and overflow-clip ancestors)
//! instead of parent-relative under the search root. An outside tap
//! absorbs the hit and dismisses the view exactly once
//! (`_SearchViewRoute` is a `PopupRoute` with `barrierDismissible: true`,
//! `barrierColor: transparent`, `search_anchor.dart:587,662,665`), while
//! the panel is a direct child of the search root with an absolutely
//! positioned anchored portal (below-start with the root's 8 dp row gap).
//! The barrier stays open during the 600 ms pop transition and is
//! despawned by `animate_search_view_system` at its end.

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::Query;
use bevy::ecs::world::World;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerPress};
use bevy::ui::{
    BackgroundColor, BorderRadius, FlexDirection, GlobalZIndex, Node, PositionType, UiRect,
    UiTransform, Val, Val2,
};
use bevy_ui_foundation::{
    IntoUiElement, MAX_ANCESTOR_WALK, OverlayAnchorPlacement, OverlayEntry, OverlayFlipToFit,
    OverlayHost, OverlayPortal, OverlayPortalBuilder, Styled,
};

use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes_more::Md3SearchViewThemeData;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeColorAlpha};

use super::markers::{Md3SearchViewBarrier, Md3SearchViewDivider, Md3SearchViewPanel};
use super::motion::Md3SearchViewMotion;
use super::search_bar::{
    Md3SearchViewContent, Md3SearchViewPendingFocus, Md3SearchViewRendered, Md3SearchViewSlot,
    restore_search_view_row_focus, search_view_slots, search_view_token, spawn_search_view_heading,
    spawn_search_view_row,
};
use super::search_state::{
    Md3SearchState, SEARCH_VIEW_DIVIDER_HEIGHT_DP, search_view_min_width_dp,
};

/// Monotonic route-order stamp of one open search view (WP-29-1/F-47).
///
/// Higher values are the topmost route; the synthetic outside-press
/// observer only dismisses that route, mirroring Flutter's Navigator
/// popping the top route while lower routes stay open.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3SearchViewRouteOrder(pub u64);

/// Monotonic counter for [`Md3SearchViewRouteOrder`] stamps.
#[derive(Resource, Debug, Default)]
pub(super) struct Md3SearchViewRouteCounter(pub u64);

/// Dismisses `owner`'s search view once if it is still expanded.
fn close_search_view_once(owner: Entity, searches: &mut Query<&mut Md3SearchState>) {
    let Ok(mut state) = searches.get_mut(owner) else {
        return;
    };
    if !state.expanded {
        return;
    }
    let _ = state.set_expanded(false);
    state.selected_index = None;
}

/// Closes the owning search view when the transparent barrier is clicked
/// outside the panel (WP-28-1/F-19-Rest).
///
/// Only the original-target hop acts (clicks inside the panel are
/// separate entities above the barrier and never bubble through it), and
/// the expanded check makes repeated taps idempotent so dismissal lands
/// exactly once. The click is absorbed (`propagate(false)`) so lower
/// widgets never see it. The barrier portal is deliberately spawned with
/// `dismiss_on_scrim: false` (WP-29-1/F-48): its own state-driven close
/// keeps the 600 ms pop transition visible instead of hiding the root
/// through `OverlayPortal::open`.
fn on_search_view_barrier_click(
    mut click: On<PointerClick>,
    barriers: Query<&Md3SearchViewBarrier>,
    mut searches: Query<&mut Md3SearchState>,
) {
    if click.original_event_target() != click.entity {
        return;
    }
    let Ok(barrier) = barriers.get(click.entity) else {
        return;
    };
    click.propagate(false);
    close_search_view_once(barrier.owner, &mut searches);
}

/// Absorbs pointer presses on the transparent route barrier (WP-29-1/
/// F-47): the press must not reach widgets below the barrier, and the
/// route stays open until the matching click (Flutter's modal barrier
/// dismisses on tap up, not tap down).
fn absorb_search_view_barrier_press(mut press: On<PointerPress>) {
    if press.original_event_target() != press.entity {
        return;
    }
    press.propagate(false);
}

/// Whether `target` is inside `search`'s subtree or its route barrier
/// (the barrier is mounted at the viewport/route root, outside the
/// search root's clip chain, so ownership is checked through the marker).
fn target_inside_search(
    target: Entity,
    search: Entity,
    parents: &Query<&ChildOf>,
    barriers: &Query<(Entity, &Md3SearchViewBarrier)>,
) -> bool {
    let mut current = Some(target);
    for _ in 0..MAX_ANCESTOR_WALK {
        let Some(entity) = current else {
            break;
        };
        if entity == search {
            return true;
        }
        if let Ok((_, barrier)) = barriers.get(entity)
            && barrier.owner == search
        {
            return true;
        }
        current = parents.get(entity).ok().map(ChildOf::parent);
    }
    false
}

/// Closes the topmost open search view when the pressed pointer target is
/// outside it (WP-28-1/F-19-Rest, WP-29-1/F-47).
///
/// This is the headless/synthetic-event equivalent of Flutter's
/// route-level modal barrier: real picking already routes outside taps to
/// the topmost [`Md3SearchViewBarrier`], but a host/test that synthesizes
/// a press on an unrelated widget must dismiss the open view as well.
/// Only the original-target hop acts; a press inside the topmost route's
/// search subtree, its panel, or its barrier is ignored (the barrier's own
/// click observer owns that dismissal), and only the topmost route — the
/// highest [`Md3SearchViewRouteOrder`] among expanded searches — closes,
/// so route stacking does not collapse underlying search views.
pub(super) fn on_search_pointer_press_outside(
    press: On<PointerPress>,
    parents: Query<&ChildOf>,
    barriers: Query<(Entity, &Md3SearchViewBarrier)>,
    orders: Query<&Md3SearchViewRouteOrder>,
    mut searches: Query<(Entity, &mut Md3SearchState)>,
) {
    let target = press.original_event_target();
    if press.entity != target {
        return;
    }
    let mut topmost: Option<(Entity, u64)> = None;
    for (search, state) in searches.iter() {
        if !state.expanded {
            continue;
        }
        let order = barriers
            .iter()
            .find(|(_, barrier)| barrier.owner == search)
            .and_then(|(entity, _)| orders.get(entity).ok())
            .map_or(0, |order| order.0);
        if topmost.is_none_or(|(_, best)| order >= best) {
            topmost = Some((search, order));
        }
    }
    let Some((search, _)) = topmost else {
        return;
    };
    if target_inside_search(target, search, &parents, &barriers) {
        return;
    }
    if let Ok((_, mut state)) = searches.get_mut(search)
        && state.expanded
    {
        let _ = state.set_expanded(false);
        state.selected_index = None;
    }
}

/// Resolves the effective view theme for `state` under `theme`.
///
/// The state-stamped builder theme wins field-wise, with missing
/// fields filled from `Md3Theme::search_view_theme`; this is the one
/// resolution the spawn and the recycling update share, so a themed
/// panel never changes identity between the two (issue #34).
pub(super) fn resolve_search_view_theme(
    state: &Md3SearchState,
    theme: &Md3Theme,
) -> Md3SearchViewThemeData {
    state
        .view_theme_data
        .clone()
        .unwrap_or_default()
        .filled_from_opt(theme.search_view_theme.as_ref())
}

/// Resolves the panel background token: the effective theme's
/// `background_color`, or the style default ([`search_view_token`]).
pub(super) fn search_view_background_token(
    state: &Md3SearchState,
    theme: &Md3Theme,
) -> SemanticToken {
    resolve_search_view_theme(state, theme)
        .background_color
        .unwrap_or_else(|| search_view_token(state.style))
}

/// Resolves the panel elevation: the effective theme's `elevation`,
/// or the style default (level 3 contained, level 0 divided).
pub(super) fn search_view_panel_elevation(
    state: &Md3SearchState,
    theme: &Md3Theme,
) -> ThemeElevation {
    ThemeElevation::new(
        resolve_search_view_theme(state, theme)
            .elevation
            .unwrap_or_else(|| {
                if state.style.is_divided() {
                    ElevationLevel::Level0
                } else {
                    ElevationLevel::Level3
                }
            }),
    )
}

/// Builds the panel `Node` for `state` under `theme`.
///
/// One recipe for the spawn and the recycling sync (which rewrites the
/// node when the hash changes), so a runtime `full_screen` /
/// `view_constraints` edit lands exactly like a respawn: full-screen
/// panels are square (`RoundedRectangleBorder()`,
/// `search_anchor.dart:1951-1953`) with zero padding
/// (`search_anchor.dart:1127-1129`); floating panels keep radius `28`
/// (contained) / `8` (divided) and `8 x 4` padding. The width floor is
/// the view constraint (`360 dp` by default, `search_anchor.dart:1962`)
/// clamped by the resolved maximum (`min(viewMaxWidth, screen)`,
/// `search_anchor.dart:1138`); the height floor is the `240 dp`
/// constraint minimum.
pub(super) fn search_view_panel_node(state: &Md3SearchState, theme: &Md3Theme) -> Node {
    let full_screen = state.resolved_full_screen(theme.preferred_touch_profile);
    // WP-24-5: a themed panel shape wins over the style radius
    // (full-screen panels stay square).
    let themed_radius = resolve_search_view_theme(state, theme)
        .shape
        .and_then(|shape| {
            let radius = shape.top_left;
            (radius.is_finite() && radius >= 0.0).then_some(radius)
        });
    let panel_radius = if full_screen {
        0.0
    } else if let Some(radius) = themed_radius {
        radius
    } else if state.style.is_divided() {
        8.0
    } else {
        28.0
    };
    let available_width = state.view_max_width_dp.unwrap_or(f32::INFINITY);
    Node {
        // WP-26-9/MAT-20: the panel overlays the content below the
        // bar (Flutter's `SearchView` route) instead of taking part
        // in the root column's flow; the foundation `OverlayPortal`
        // placed at spawn owns the below-anchor offsets.
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Percent(100.0),
        min_width: Val::Px(search_view_min_width_dp(
            state.view_min_width_dp,
            available_width,
        )),
        max_width: state.view_max_width_dp.map_or(Val::Auto, Val::Px),
        min_height: Val::Px(state.view_min_height_dp.max(0.0)),
        max_height: Val::Px(state.panel_max_height_dp.max(state.view_min_height_dp)),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(4.0),
        padding: if full_screen {
            UiRect::ZERO
        } else {
            UiRect::axes(Val::Px(8.0), Val::Px(4.0))
        },
        border_radius: BorderRadius::all(Val::Px(panel_radius)),
        ..Node::default()
    }
}

/// Spawns the header/list divider of the panel (`Divider(height: 1)`
/// in the M3 `outline` divider colour, `search_anchor.dart:1110-1113,
/// 1971`).
pub(super) fn spawn_search_view_divider(
    parent: &mut ChildSpawnerCommands<'_>,
    divider_color: Color,
    divider_alpha: f32,
) -> Entity {
    parent
        .spawn((
            Md3SearchViewDivider,
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(SEARCH_VIEW_DIVIDER_HEIGHT_DP),
                flex_shrink: 0.0,
                ..Node::default()
            },
            BackgroundColor(divider_color),
            ThemeBackgroundColor::new(SemanticToken::Outline),
            ThemeColorAlpha::new(divider_alpha),
            Pickable::IGNORE,
        ))
        .id()
}

/// Spawns the suggestion/result panel of a search view below its bar.
///
/// The same builder runs at spawn time and from
/// [`sync_search_view_system`] when the state changes, so the panel always
/// mirrors [`Md3SearchState::expanded`], the current query, the suggestion and
/// result lists, and the selected entry. Flutter's `SearchView` is likewise
/// rebuilt from `SearchAnchor` state on every frame (`search_anchor.dart`).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of the widget subtree and its observers"
)]
pub(super) fn spawn_search_view_panel(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    state: &Md3SearchState,
    owner: Entity,
    motion: Md3SearchViewMotion,
) -> Entity {
    let scheme = theme.color_scheme();
    // WP-24-5: background/elevation resolve through the shared
    // effective-view-theme helpers the recycling update also uses.
    let view_token = search_view_background_token(state, theme);
    let heading_color = scheme.color(SemanticToken::OnSurfaceVariant);
    let font_size = 16.0 * theme.effective_text_scale();
    let small_font_size = 12.0 * theme.effective_text_scale();
    let slots = search_view_slots(state);
    let list_alpha = motion.list_opacity();
    let heading_alpha = motion.divider_opacity();

    // WP-9 (N-34): Flutter panel minimum 240 dp high, radius 28
    // (contained) / 8 (divided), elevation on the panel itself. The
    // 20 dp row height stays as the documented gallery parity (see
    // spawn_search_view_row); the position is the WP-26-9 portal
    // overlay below the bar.
    let panel_elevation = search_view_panel_elevation(state, theme);
    // WP-26-9/MAT-20 + WP-28-1/F-19-Rest + WP-29-1/F-47/F-48: Flutter's
    // `_SearchViewRoute` mounts its transparent `ModalBarrier` as an
    // overlay entry in the route's Navigator overlay
    // (`search_anchor.dart:587,662,665`; `routes.dart:2352`), outside the
    // search root's padded/scrolled/clipped subtree. The barrier is
    // therefore mounted at the viewport/route root (an ancestor
    // `OverlayHost` or the topmost UI root) and spans that root, while
    // the panel stays a child of the search root so search-tree queries
    // keep seeing the view. Its own anchored portal hangs the panel below
    // the bar with the root column's 8 dp gap. `dismiss_on_scrim` is
    // `false`: the barrier's click observer drives `Md3SearchState`, so
    // the 600 ms pop transition stays visible until the animation system
    // despawns the barrier together with the panel.
    let mut barrier_builder = OverlayPortalBuilder::new()
        .open(true)
        .dismiss_on_scrim(false)
        .dismiss_on_escape(false);
    {
        let style = barrier_builder.style_mut();
        style.position_type = PositionType::Absolute;
        style.left = Val::Px(0.0);
        style.top = Val::Px(0.0);
        style.width = Val::Percent(100.0);
        style.height = Val::Percent(100.0);
        style.background = Some(Color::NONE);
    }
    let mut commands = parent.commands();
    let barrier = barrier_builder.spawn_into(&mut commands, None);
    commands.entity(barrier).insert((
        Md3SearchViewBarrier { owner },
        GlobalZIndex(1),
        Pickable::default(),
    ));
    commands
        .entity(barrier)
        .observe(on_search_view_barrier_click);
    commands
        .entity(barrier)
        .observe(absorb_search_view_barrier_press);
    commands.queue(move |world: &mut World| {
        mount_search_view_barrier(world, barrier, owner);
    });
    let panel_id = {
        let mut panel = commands.spawn((
            ChildOf(owner),
            Md3SearchViewPanel,
            motion,
            Md3SearchViewRendered(Md3SearchViewContent::of(state)),
            OverlayPortal {
                anchor: Some(owner),
                anchor_placement: Some(
                    OverlayAnchorPlacement::below_start().offset(Vec2::new(0.0, 8.0)),
                ),
                dismiss_on_scrim: false,
                dismiss_on_escape: false,
                open: true,
                maintain_state: false,
            },
            OverlayFlipToFit::new(8.0),
            GlobalZIndex(2),
            panel_elevation,
            search_view_panel_node(state, theme),
            BackgroundColor(scheme.color(view_token)),
            ThemeBackgroundColor::new(view_token),
            ThemeColorAlpha::new(motion.view_opacity()),
            UiTransform::from_translation(Val2::px(0.0, (1.0 - motion.rect_progress()) * -8.0)),
        ));
        let divider_color = scheme.color(SemanticToken::Outline);
        panel.with_children(|panel_child| {
            for slot in &slots {
                match slot {
                    Md3SearchViewSlot::Divider => {
                        spawn_search_view_divider(panel_child, divider_color, heading_alpha);
                    }
                    Md3SearchViewSlot::Heading(group) => {
                        spawn_search_view_heading(
                            panel_child,
                            group,
                            small_font_size,
                            heading_color,
                            heading_alpha,
                        );
                    }
                    Md3SearchViewSlot::Row {
                        item,
                        selected,
                        position,
                    } => {
                        spawn_search_view_row(
                            panel_child,
                            owner,
                            item,
                            *selected,
                            *position,
                            font_size,
                            &scheme,
                            list_alpha,
                        );
                    }
                }
            }
        });
        panel.id()
    };
    // When a row is despawned (fresh panel after a close, or excess /
    // kind-mismatched slots during recycling) its removal hook records
    // it in `Md3SearchViewPendingFocus` (see `capture_search_row_focus`).
    // The resource is created here, during the first panel's spawn flush, so it
    // already exists when a later despawn captures into it; the
    // restore queued after it runs after every replacement row exists and
    // moves `InputFocus` onto the matching new row. Without a pending
    // entry (focus was on the field, the clear button, or elsewhere) the
    // restore is a no-op and never steals focus.
    commands.queue(|world: &mut World| {
        if !world.contains_resource::<Md3SearchViewPendingFocus>() {
            world.insert_resource(Md3SearchViewPendingFocus::default());
        }
    });
    commands.queue(move |world: &mut World| {
        restore_search_view_row_focus(world, owner);
    });
    panel_id
}

/// Mounts a freshly spawned search barrier at the viewport/route root
/// (WP-29-1/F-47).
///
/// Flutter inserts `_SearchViewRoute`'s `ModalBarrier` into the
/// Navigator's `Overlay` (`routes.dart:2352`), which is the full-route
/// top layer, never the in-flow search subtree. The resolved anchor is the
/// outermost ancestor [`OverlayHost`] (registering the barrier as an
/// entry), or the topmost UI root when no overlay host is present; both
/// sit outside any intermediate padding, offset, scroll, or overflow-clip
/// ancestor, so the absolute 100 % × 100 % barrier covers the whole
/// route viewport. The route-order stamp feeds the topmost-only synthetic
/// outside-press dismissal.
fn mount_search_view_barrier(world: &mut World, barrier: Entity, owner: Entity) {
    if world.get::<Md3SearchViewBarrier>(barrier).is_none() {
        return;
    }
    let mut chain: Vec<Entity> = Vec::new();
    let mut current = Some(owner);
    for _ in 0..MAX_ANCESTOR_WALK {
        let Some(entity) = current else {
            break;
        };
        chain.push(entity);
        current = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }
    let Some(&root) = chain.last() else {
        return;
    };
    let host = chain
        .iter()
        .rev()
        .copied()
        .find(|entity| world.get::<OverlayHost>(*entity).is_some())
        .unwrap_or(root);
    world.entity_mut(barrier).insert(ChildOf(host));
    if world.get::<OverlayHost>(host).is_some() {
        world.entity_mut(barrier).insert(OverlayEntry::new());
        if let Some(mut overlay_host) = world.get_mut::<OverlayHost>(host) {
            overlay_host.insert_entry(barrier);
        }
    }
    if !world.contains_resource::<Md3SearchViewRouteCounter>() {
        world.insert_resource(Md3SearchViewRouteCounter::default());
    }
    let order = {
        let mut counter = world.resource_mut::<Md3SearchViewRouteCounter>();
        counter.0 = counter.0.saturating_add(1);
        counter.0
    };
    world
        .entity_mut(barrier)
        .insert(Md3SearchViewRouteOrder(order));
}

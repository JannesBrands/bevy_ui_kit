//! Search view panel spawn: the panel `Node` recipe, the header/list
//! divider, and the suggestion/result panel subtree.
//!
//! Split out of `search_bar.rs` (the builder + bar shell) to keep both
//! files under the line limit; `search_bar` re-exports these spawns so the
//! animation sync keeps importing them from there.
//!
//! The panel mirrors Flutter's `SearchView` route (`search_anchor.dart`):
//! a `minWidth 360` / `minHeight 240` view (square and unpadded when
//! full-screen, radius `28`/`8` floating), a `1 dp` divider under the
//! header bar, then the suggestion/result slots.
//!
//! Since WP-26-9/MAT-20 the panel is an *overlay*, like Flutter's route.
//! WP-28-1/F-19-Rest completes the route's modal barrier, and
//! WP-29-1/F-47/F-48 mounts that transparent `OverlayPortal` scrim
//! ([`Md3SearchViewBarrier`]) at the viewport/route root instead of
//! parent-relative under the search root.
//!
//! That root sits outside the search root's padding, offset, scroll and
//! overflow-clip ancestors. An outside tap absorbs the hit and dismisses
//! the view exactly once: `_SearchViewRoute` is a `PopupRoute` with
//! `barrierDismissible: true` and `barrierColor: transparent`
//! (`search_anchor.dart:587,662,665`).
//!
//! The panel itself is a direct child of the search root with an
//! absolutely positioned anchored portal (below-start with the root's
//! 8 dp row gap). The barrier stays open during the 600 ms pop transition
//! and is despawned by `animate_search_view_system` at its end.

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands, Children};
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Query;
use bevy::ecs::world::World;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerPress};
use bevy::picking::hover::PickingInteraction;
use bevy::text::{FontSize, LetterSpacing, LineBreak, LineHeight, TextColor, TextFont, TextLayout};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, Display, FlexDirection, GlobalZIndex,
    JustifyContent, Node, PositionType, UiRect, UiTransform, Val, Val2,
};
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_foundation::{
    IntoUiElement, MAX_ANCESTOR_WALK, OverlayAnchorPlacement, OverlayEntry, OverlayFlipToFit,
    OverlayHost, OverlayPortal, OverlayPortalBuilder, Styled, self_and_ancestors,
};

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::assets::{Md3ButtonIcon, Md3IconId, material_symbol_glyph};
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::component_themes_more::Md3SearchViewThemeData;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeColorAlpha, ThemeTextColor};

use super::interaction::{on_clear_action_activate, on_clear_action_click};
use super::labels::{Md3BuiltInLabel, md3_builtin_label};
use super::markers::{
    Md3SearchBarTextCopy, Md3SearchClearButton, Md3SearchViewBarrier, Md3SearchViewDivider,
    Md3SearchViewHeader, Md3SearchViewIcon, Md3SearchViewPanel, Md3SearchViewPanelElevation,
    Md3TextFieldCaret, Md3TextFieldSelectionBlock, Md3TextFieldValueScrollView, clear_button_icon,
    clear_button_visibility,
};
use super::motion::{Md3SearchAnchorMotion, Md3SearchViewMotion, body_large_letter_spacing};
use super::search_bar::{
    Md3SearchViewContent, Md3SearchViewPendingFocus, Md3SearchViewRendered, Md3SearchViewSlot,
    restore_search_view_row_focus, search_view_slots, search_view_token, spawn_search_view_heading,
    spawn_search_view_row,
};
use super::search_state::{
    Md3SearchState, SEARCH_VIEW_DIVIDER_HEIGHT_DP, search_view_min_width_dp,
};
use super::search_state::{SEARCH_VIEW_BAR_HEIGHT_DP, SEARCH_VIEW_FULL_SCREEN_BAR_HEIGHT_DP};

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
/// Only the original-target hop acts: clicks inside the panel are separate
/// entities above the barrier and never bubble through it. The expanded
/// check makes repeated taps idempotent, so dismissal lands exactly once,
/// and the click is absorbed (`propagate(false)`) so lower widgets never
/// see it.
///
/// The barrier portal is deliberately spawned with `dismiss_on_scrim:
/// false` (WP-29-1/F-48): its own state-driven close keeps the 600 ms pop
/// transition visible instead of hiding the root through
/// `OverlayPortal::open`.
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
    self_and_ancestors(target, parents).any(|entity| {
        entity == search
            || barriers
                .get(entity)
                .is_ok_and(|(_, barrier)| barrier.owner == search)
    })
}

/// Closes the topmost open search view when the pressed pointer target is
/// outside it (WP-28-1/F-19-Rest, WP-29-1/F-47).
///
/// This is the headless/synthetic-event equivalent of Flutter's route-level
/// modal barrier: real picking already routes outside taps to the topmost
/// [`Md3SearchViewBarrier`], but a host/test that synthesizes a press on an
/// unrelated widget must dismiss the open view as well. Only the
/// original-target hop acts.
///
/// A press inside the topmost route's search subtree, its panel or its
/// barrier is ignored (the barrier's own click observer owns that
/// dismissal), and only the topmost route closes: the highest
/// [`Md3SearchViewRouteOrder`] among expanded searches, so route stacking
/// does not collapse underlying search views.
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
/// `view_constraints` edit lands exactly like a respawn:
///
/// - full-screen panels are square (`RoundedRectangleBorder()`,
///   `search_anchor.dart:1951-1953`) with zero padding
///   (`search_anchor.dart:1127-1129`);
/// - floating panels keep radius `28` (contained) / `8` (divided) and
///   `8 x 4` padding.
///
/// The width floor is the view constraint (`360 dp` by default,
/// `search_anchor.dart:1962`) clamped by the resolved maximum
/// (`min(viewMaxWidth, screen)`, `search_anchor.dart:1138`); the height
/// floor is the `240 dp` constraint minimum.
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
        // Full-screen views fill the viewport height (the route rect
        // is the whole screen); docked views keep the height cap.
        height: if full_screen {
            Val::Percent(100.0)
        } else {
            Val::Auto
        },
        // Full-screen views clamp the 360 dp minimum to the viewport
        // width (Flutter: `min(minWidth, _viewRect.width)`), so the
        // minimum tracks the parent percentage there.
        min_width: if full_screen {
            Val::Percent(100.0)
        } else {
            Val::Px(search_view_min_width_dp(
                state.view_min_width_dp,
                available_width,
            ))
        },
        max_width: state.view_max_width_dp.map_or(Val::Auto, Val::Px),
        // Full-screen views lay out in the route rect itself (the
        // tweened rect during the transition), so the 240 dp view
        // minimum must not floor the height there.
        min_height: if full_screen {
            Val::Px(0.0)
        } else {
            Val::Px(state.view_min_height_dp.max(0.0))
        },
        max_height: if full_screen {
            Val::Auto
        } else {
            Val::Px(state.panel_max_height_dp.max(state.view_min_height_dp))
        },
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

/// Back-button marker of the search view header.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct Md3SearchViewBackButton {
    /// Owning `Md3Search` entity.
    owner: Entity,
}

/// Original bar homes of the editor entities moved into the view
/// header (see [`move_search_editor_to_header`]), recorded on the
/// panel so the close transition can restore them before despawn.
#[derive(Component, Debug, Clone)]
pub(super) struct Md3SearchViewEditorHome {
    /// The value scroll view entity.
    scroll: Entity,
    /// Bar container that owned the scroll view.
    scroll_parent: Entity,
    /// Child index of the scroll view in its bar parent.
    scroll_index: usize,
    /// Scroll view left margin before the move (restored on close).
    scroll_margin_left: Val,
    /// The caret entity, when spawned.
    caret: Option<Entity>,
    /// Bar container that owned the caret.
    caret_parent: Option<Entity>,
    /// Child index of the caret in its bar parent.
    caret_index: usize,
    /// Selection-pool blocks, in bar order.
    pool: Vec<Entity>,
    /// Bar container that owned the pool blocks.
    pool_parent: Option<Entity>,
    /// The bar text copy standing in for the editor while it lives
    /// in the header (despawned on restore).
    copy: Option<Entity>,
}

/// Spawns the search view header row: back button, the editor slot
/// (filled by moving the bar's scroll view in
/// [`move_search_editor_to_header`]), and the clear button. Mirrors
/// Flutter's `_ViewContent` header `SearchBar` (back leading, shared
/// controller query, clear trailing when the query is non-empty,
/// `search_anchor.dart:1124-1145, 1258-1296`).
fn spawn_search_view_header(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    state: &Md3SearchState,
    owner: Entity,
    scheme: &Md3ColorScheme,
) -> Entity {
    let full_screen = state.resolved_full_screen(theme.preferred_touch_profile);
    let header_height = if full_screen {
        SEARCH_VIEW_FULL_SCREEN_BAR_HEIGHT_DP
    } else {
        SEARCH_VIEW_BAR_HEIGHT_DP
    };
    let mut header = parent.spawn((
        Md3SearchViewHeader,
        Node {
            width: Val::Percent(100.0),
            min_height: Val::Px(header_height),
            // Cancel the panel's 4 dp row gap so the divider sits
            // directly under the header (Flutter's Column has none).
            margin: UiRect::bottom(Val::Px(-4.0)),
            padding: UiRect::axes(Val::Px(8.0), Val::Px(0.0)),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            ..Node::default()
        },
    ));
    header.with_children(|row| {
        let mut back = row.spawn((
            Md3SearchViewBackButton { owner },
            bevy_ui_foundation::TapSlopGuard,
            UiWidgetButton,
            PickingInteraction::default(),
            TabIndex(0),
            Md3A11yMeta::new(Md3A11yRole::Button)
                .with_label(md3_builtin_label(&theme.locale, Md3BuiltInLabel::Back)),
            Node {
                width: Val::Px(40.0),
                height: Val::Px(40.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
        ));
        back.observe(on_search_view_back_click);
        back.with_children(|glyph| {
            glyph.spawn((
                Md3SearchViewIcon,
                Md3ButtonIcon {
                    icon: Md3IconId::ArrowBack,
                },
                Text::new(material_symbol_glyph(&Md3IconId::ArrowBack)),
                TextFont {
                    font_size: FontSize::Px(24.0),
                    ..TextFont::default()
                },
                LineHeight::Px(24.0),
                TextColor(scheme.on_surface),
                ThemeColorAlpha::new(1.0),
                ThemeTextColor::new(SemanticToken::OnSurface),
                Pickable::IGNORE,
            ));
        });
        let mut clear = row.spawn((
            Md3SearchClearButton { owner },
            bevy_ui_foundation::TapSlopGuard,
            UiWidgetButton,
            PickingInteraction::default(),
            TabIndex(0),
            Md3A11yMeta::new(Md3A11yRole::Button)
                .with_label(md3_builtin_label(&theme.locale, Md3BuiltInLabel::Clear)),
            // The view bar's trailing slot is a 48 dp `IconButton`
            // (`search_anchor.dart:1280-1296`), unlike the 24 dp
            // in-field clear affordance; its glyph centres in the
            // full tap target at the header's trailing edge.
            Node {
                width: Val::Px(48.0),
                height: Val::Px(48.0),
                display: Display::None,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            clear_button_visibility(false),
        ));
        clear.observe(on_clear_action_click);
        clear.observe(on_clear_action_activate);
        clear.with_children(|glyph| {
            glyph.spawn((
                Md3SearchViewIcon,
                clear_button_icon(24.0, scheme.color(SemanticToken::OnSurfaceVariant)),
                ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
            ));
        });
    });
    header.id()
}

/// Back button activation: close the view like Flutter's
/// `BackButton` popping the route (`search_anchor.dart:1124-1132`).
fn on_search_view_back_click(
    mut click: On<PointerClick>,
    backs: Query<&Md3SearchViewBackButton>,
    mut searches: Query<&mut Md3SearchState>,
) {
    if click.original_event_target() != click.entity {
        return;
    }
    let Ok(back) = backs.get(click.entity) else {
        return;
    };
    click.propagate(false);
    close_search_view_once(back.owner, &mut searches);
}

/// Moves the bar's editor subtree (value scroll view, caret, selection
/// pool) into the view header row, recording their bar homes on the
/// panel for [`restore_search_editor_home`]. Flutter's view header is
/// a second `SearchBar` sharing the controller
/// (`search_anchor.dart:1258-1296`); the crate's single native mirror
/// instead travels with its scroll view, so caret, selection and
/// native sync keep addressing the one editor. Also anchors a
/// full-screen panel to the viewport root (the route rect covers the
/// screen, `search_anchor.dart:877`).
fn move_search_editor_to_header(
    world: &mut World,
    panel: Entity,
    header: Entity,
    owner: Entity,
    full_screen: bool,
) {
    if full_screen {
        let host = viewport_host_of(world, owner);
        // No anchor placement: the panel node insets (0, 0) against
        // the host parent already pin it to the viewport origin at
        // viewport size, like Flutter's route rect (whole screen).
        if let Some(mut portal) = world.get_mut::<OverlayPortal>(panel) {
            portal.anchor = None;
            portal.anchor_placement = None;
        }
        // Parent the panel to the host so its percentage size resolves
        // against the viewport, not the (narrower) search root.
        let host_len = world.get::<Children>(host).map_or(0, |kids| kids.len());
        let mut commands = world.commands();
        commands.entity(panel).insert(ChildOf(host));
        commands.entity(host).insert_children(host_len, &[panel]);
    }
    let scroll = {
        let mut query = world.query::<(Entity, &Md3TextFieldValueScrollView)>();
        query
            .iter(world)
            .find(|(_, view)| view.owner == owner)
            .map(|(entity, _)| entity)
    };
    let Some(scroll) = scroll else {
        return;
    };
    let caret = {
        let mut query = world.query::<(Entity, &Md3TextFieldCaret)>();
        query
            .iter(world)
            .find(|(_, caret)| caret.owner == owner)
            .map(|(entity, _)| entity)
    };
    let pool: Vec<Entity> = {
        let mut query = world.query::<(Entity, &Md3TextFieldSelectionBlock)>();
        query
            .iter(world)
            .filter(|(_, block)| block.owner == owner)
            .map(|(entity, _)| entity)
            .collect()
    };
    let (scroll_parent, scroll_index) = child_home(world, scroll);
    let (caret_parent, caret_index) = caret.map_or((None, 0), |caret| {
        let (parent, index) = child_home(world, caret);
        (Some(parent), index)
    });
    let pool_parent = pool.first().and_then(|entity| home_parent(world, *entity));
    let scroll_margin_left = world
        .get::<Node>(scroll)
        .map_or(Val::Px(0.0), |node| node.margin.left);
    let mut home = Md3SearchViewEditorHome {
        scroll,
        scroll_parent,
        scroll_index,
        scroll_margin_left,
        caret,
        caret_parent,
        caret_index,
        pool,
        pool_parent,
        copy: None,
    };
    if let Some(mut node) = world.get_mut::<Node>(scroll) {
        node.margin.left = Val::Px(8.0);
    }
    let (copy_font_size, copy_tracking, copy_query_text, copy_anchor_opacity, copy_on_surface) =
        bar_text_copy_data(world, owner);
    let scroll_parent_len = world
        .get::<Children>(scroll_parent)
        .map_or(0, |kids| kids.len());
    let mut commands = world.commands();
    commands.entity(scroll).insert(ChildOf(header));
    commands.entity(header).insert_children(1, &[scroll]);
    if !home.pool.is_empty() {
        for entity in &home.pool {
            commands.entity(*entity).insert(ChildOf(header));
        }
        commands.entity(header).insert_children(1, &home.pool);
    }
    if let Some(caret) = caret {
        // The caret rides the view's group fade while it lives in
        // the header (Flutter's `FadeTransition` over `_ViewContent`
        // covers the header text field, caret included); the home
        // restore resets it to full alpha in the bar.
        commands.entity(caret).insert(ThemeColorAlpha::new(1.0));
        commands.entity(caret).insert(ChildOf(header));
        commands
            .entity(header)
            .insert_children(2 + home.pool.len(), &[caret]);
    }
    // Flutter renders the bar's text field and the view header's
    // simultaneously during the transition (one shared controller);
    // the kit's editor has moved into the header, so a plain copy
    // of its text stands in the bar slot, fading with the anchor
    // (synced + despawned by the anchor/restore passes).
    home.copy = Some(spawn_bar_text_copy(
        &mut commands,
        owner,
        scroll_parent,
        scroll_index,
        scroll_parent_len,
        scroll_margin_left,
        (
            copy_font_size,
            copy_tracking,
            copy_query_text,
            copy_anchor_opacity,
            copy_on_surface,
        ),
    ));
    world.entity_mut(panel).insert(home);
}

/// Gathers the bar text copy's style/text snapshot from the
/// world before the move closure's commands borrow.
fn bar_text_copy_data(world: &World, owner: Entity) -> (f32, f32, String, f32, Color) {
    world.get_resource::<Md3Theme>().map_or_else(
        || {
            (
                16.0,
                body_large_letter_spacing(16.0),
                String::new(),
                1.0,
                Color::WHITE,
            )
        },
        |theme| {
            let font_size = 16.0 * theme.effective_text_scale();
            (
                font_size,
                body_large_letter_spacing(font_size),
                world
                    .get::<Md3SearchState>(owner)
                    .map_or_else(String::new, Md3SearchState::display_text),
                world
                    .get::<Md3SearchAnchorMotion>(owner)
                    .map_or(1.0, Md3SearchAnchorMotion::opacity),
                theme.color_scheme().color(SemanticToken::OnSurface),
            )
        },
    )
}

/// Spawns the bar text copy (see [`Md3SearchBarTextCopy`]) into the
/// scroll view's bar slot at its former child index.
#[allow(
    clippy::too_many_arguments,
    reason = "spawn inputs are independent slot/style values; grouping them would invent a throwaway config type used once"
)]
fn spawn_bar_text_copy(
    commands: &mut Commands,
    owner: Entity,
    scroll_parent: Entity,
    scroll_index: usize,
    scroll_parent_len: usize,
    margin_left: Val,
    data: (f32, f32, String, f32, Color),
) -> Entity {
    let (font_size, tracking, query_text, anchor_opacity, on_surface) = data;
    let copy = commands
        .spawn((
            Md3SearchBarTextCopy { owner },
            Node {
                flex_basis: Val::Px(0.0),
                flex_grow: 1.0,
                flex_shrink: 1.0,
                min_width: Val::Px(0.0),
                margin: UiRect::left(margin_left),
                align_items: AlignItems::Center,
                ..Node::default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let copy_text = commands
        .spawn((
            Text::new(query_text),
            TextFont {
                font_size: FontSize::Px(font_size),
                ..TextFont::default()
            },
            LetterSpacing::Px(tracking),
            LineHeight::RelativeToFont(1.5),
            TextLayout::linebreak(LineBreak::NoWrap),
            TextColor(on_surface),
            ThemeTextColor::new(SemanticToken::OnSurface),
            ThemeColorAlpha::new(anchor_opacity),
            Node {
                width: Val::Percent(100.0),
                flex_shrink: 0.0,
                ..Node::default()
            },
            Pickable::IGNORE,
        ))
        .id();
    commands.entity(copy_text).insert(ChildOf(copy));
    commands.entity(copy).insert_children(0, &[copy_text]);
    commands.entity(copy).insert(ChildOf(scroll_parent));
    commands
        .entity(scroll_parent)
        .insert_children(scroll_index.min(scroll_parent_len), &[copy]);
    copy
}

/// Parent of `entity`, if any.
fn home_parent(world: &World, entity: Entity) -> Option<Entity> {
    world.get::<ChildOf>(entity).map(ChildOf::parent)
}

/// The viewport host (outermost `OverlayHost` ancestor or the topmost
/// root) for `owner`, mirroring [`mount_search_view_barrier`].
fn viewport_host_of(world: &World, owner: Entity) -> Entity {
    let mut chain: Vec<Entity> = Vec::new();
    let mut current = Some(owner);
    for _ in 0..MAX_ANCESTOR_WALK {
        let Some(entity) = current else {
            break;
        };
        chain.push(entity);
        current = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }
    let host = chain
        .iter()
        .rev()
        .copied()
        .find(|entity| world.get::<OverlayHost>(*entity).is_some());
    host.or_else(|| chain.last().copied()).unwrap_or(owner)
}

/// Parent and child index of `entity` (root fallback when parentless).
fn child_home(world: &World, entity: Entity) -> (Entity, usize) {
    let Some(parent) = world.get::<ChildOf>(entity).map(ChildOf::parent) else {
        return (entity, 0);
    };
    let index = world
        .get::<Children>(parent)
        .and_then(|kids| kids.iter().position(|child| *child == entity))
        .unwrap_or(0);
    (parent, index)
}

/// Resets every [`ThemeColorAlpha`] in `root`'s subtree to opaque.
fn reset_alpha_tree(world: &mut World, root: Entity) {
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(mut alpha) = world.get_mut::<ThemeColorAlpha>(entity) {
            *alpha = ThemeColorAlpha::new(1.0);
        }
        if let Some(children) = world.get::<Children>(entity) {
            stack.extend(children.iter().copied());
        }
    }
}

/// Restores the editor entities recorded in `home` to their bar homes
/// (called before the closing panel despawns).
pub(super) fn restore_search_editor_home(world: &mut World, home: &Md3SearchViewEditorHome) {
    if let Some(mut node) = world.get_mut::<Node>(home.scroll) {
        node.margin.left = home.scroll_margin_left;
    }
    // The view fade drove the editor's alphas while it lived in the
    // header; back in the bar they read full again.
    reset_alpha_tree(world, home.scroll);
    if let Some(copy) = home.copy {
        world.commands().entity(copy).despawn();
    }
    if let Some(caret) = home.caret
        && let Some(mut alpha) = world.get_mut::<ThemeColorAlpha>(caret)
    {
        *alpha = ThemeColorAlpha::new(1.0);
    }
    let scroll_len = world
        .get::<Children>(home.scroll_parent)
        .map_or(0, |kids| kids.len());
    let caret_len = home.caret_parent.and_then(|parent| {
        world
            .get::<Children>(parent)
            .map(|kids| (parent, kids.len()))
    });
    let pool_len = home
        .pool_parent
        .and_then(|parent| world.get::<Children>(parent).map(|kids| kids.len()));
    let mut commands = world.commands();
    commands
        .entity(home.scroll)
        .insert(ChildOf(home.scroll_parent));
    commands
        .entity(home.scroll_parent)
        .insert_children(home.scroll_index.min(scroll_len), &[home.scroll]);
    if let (Some(caret), Some((parent, len))) = (home.caret, caret_len) {
        commands.entity(caret).insert(ChildOf(parent));
        commands
            .entity(parent)
            .insert_children(home.caret_index.min(len), &[caret]);
    }
    if let (Some(parent), Some(len)) = (home.pool_parent, pool_len)
        && !home.pool.is_empty()
    {
        for entity in &home.pool {
            commands.entity(*entity).insert(ChildOf(parent));
        }
        commands.entity(parent).insert_children(len, &home.pool);
    }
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
    let mut header_id = Entity::PLACEHOLDER;
    let panel_id = {
        let mut panel = commands.spawn((
            ChildOf(owner),
            Md3SearchViewPanel { owner },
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
            Md3SearchViewPanelElevation(panel_elevation),
            search_view_panel_node(state, theme),
            BackgroundColor(scheme.color(view_token)),
            ThemeBackgroundColor::new(view_token),
            ThemeColorAlpha::new(motion.view_opacity()),
            UiTransform::from_translation(Val2::px(0.0, (1.0 - motion.rect_progress()) * -8.0)),
        ));
        let divider_color = scheme.color(SemanticToken::Outline);
        panel.with_children(|panel_child| {
            // The header row (back button, editor slot, clear button)
            // precedes the divider slot, mirroring `_ViewContent`.
            header_id = spawn_search_view_header(panel_child, theme, state, owner, &scheme);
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
    // Move the bar's editor subtree into the header row (and anchor a
    // full-screen panel to the viewport root) once the spawn flush
    // has built both subtrees.
    let full_screen = state.resolved_full_screen(theme.preferred_touch_profile);
    commands.queue(move |world: &mut World| {
        move_search_editor_to_header(world, panel_id, header_id, owner, full_screen);
    });
    panel_id
}

/// Mounts a freshly spawned search barrier at the viewport/route root
/// (WP-29-1/F-47).
///
/// Flutter inserts `_SearchViewRoute`'s `ModalBarrier` into the Navigator's
/// `Overlay` (`routes.dart:2352`), which is the full-route top layer, never
/// the in-flow search subtree. The resolved anchor is the outermost
/// ancestor [`OverlayHost`] (registering the barrier as an entry), or the
/// topmost UI root when no overlay host is present.
///
/// Both sit outside any intermediate padding, offset, scroll or
/// overflow-clip ancestor, so the absolute 100 % × 100 % barrier covers the
/// whole route viewport. The route-order stamp feeds the topmost-only
/// synthetic outside-press dismissal.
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

//! Search view and anchor-bar animation systems (split from
//! `animation.rs` for the per-file line limit).

use bevy::color::Color;
use bevy::ecs::change_detection::DetectChanges as _;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::{Changed, Has, Or, With, Without};
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::ecs::world::World;
use bevy::math::Vec2;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::time::Time;
use bevy::ui::widget::Text;
use bevy::ui::{
    BackgroundColor, BorderColor, ComputedNode, Node, UiGlobalTransform, UiTransform, Val, Val2,
};

use crate::core::a11y::Md3A11yMeta;
use crate::core::events::{Md3SearchViewClosed, Md3SearchViewOpened};
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::motion::{DurationToken, MotionTokens};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeColorAlpha, ThemeTextColor};

use crate::foundations::state_layer::{
    DISABLED_CONTAINER_OPACITY, DISABLED_CONTENT_OPACITY, disabled_color,
};

use super::markers::{
    Md3SearchBarContainer, Md3SearchBarTextCopy, Md3SearchPlaceholderText, Md3SearchQueryText,
    Md3SearchSuggestionButton, Md3SearchViewBarrier, Md3SearchViewDivider, Md3SearchViewHeader,
    Md3SearchViewHeading, Md3SearchViewIcon, Md3SearchViewPanel, Md3SearchViewPanelElevation,
};
use super::motion::{Md3SearchAnchorMotion, Md3SearchViewMotion};
use super::search_bar::{
    Md3SearchViewContent, Md3SearchViewRendered, Md3SearchViewRowFocus, Md3SearchViewSlot,
    restore_search_view_row_focus, search_view_panel_node, search_view_slots,
    spawn_search_view_divider, spawn_search_view_heading, spawn_search_view_panel,
    spawn_search_view_row,
};
use super::search_panel::{
    Md3SearchViewEditorHome, restore_search_editor_home, search_view_background_token,
    search_view_panel_elevation,
};
use super::search_state::Md3SearchState;
use super::visual_sync::visit_descendants;

/// Reconciles the rendered search view with [`Md3SearchState`].
///
/// The panel is spawned when [`Md3SearchState::expanded`] becomes `true` and
/// plays its close transition when the view closes. While it is open, it is
/// reconciled whenever the query, the suggestion/result lists, the result
/// cap, or the highlighted entry change.
///
/// This replaces the former static spawn-time copy and makes
/// [`Md3SearchState::results`] reachable by the visual shell.
///
/// Flutter rebuilds its `SearchView` from `SearchAnchor` state the same way
/// (`search_anchor.dart:203, 690`) and animates the route push/pop over
/// `_kOpenViewDuration` (600 ms). A fresh open therefore starts at
/// [`Md3SearchViewMotion::opening`], while a state-driven reconcile keeps the
/// running progress instead of replaying the push.
///
/// The query is `Changed`-gated, and the content compare is a hash
/// ([`Md3SearchViewContent::of`]) — one allocation-free pass over the strings
/// instead of a deep-cloned snapshot per changed frame.
///
/// A changed panel is recycled by slot index (see `search_view_slots`):
///
/// - A slot whose kind still matches keeps its entity, with its
///   value/label/a11y/selection paint rewritten in place.
/// - Excess slots despawn.
/// - Missing or kind-mismatched slots spawn through the same recipes as a
///   fresh panel.
/// - Children are replaced into logical order when the appended spawns land
///   out of place.
///
/// A reused focused row therefore keeps focus with no rescue; only a
/// despawned focused row goes through the pending-focus restore queued behind
/// the despawns (see `restore_search_view_row_focus`).
/// Repaints a disabled search bar's concrete tints on a theme change.
///
/// The disabled bar paints solved `onSurface` tints directly (no
/// theme bindings, so the token mirror cannot overwrite them), and
/// the solved alphas are scheme-dependent — without this pass a
/// light-to-dark switch keeps the light alphas on the dark scheme.
/// Gated on the theme resource changing; writes only on difference.
pub(super) fn sync_search_bar_disabled_system(
    theme: Option<Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    disabled_roots: Query<(), With<Md3Disabled>>,
    mut containers: Query<
        (
            Entity,
            &mut BackgroundColor,
            &mut BorderColor,
            Option<&ThemeBackgroundColor>,
        ),
        With<Md3SearchBarContainer>,
    >,
    mut texts: Query<
        (Entity, &mut TextColor, Option<&ThemeTextColor>),
        Or<(With<Md3SearchQueryText>, With<Md3SearchPlaceholderText>)>,
    >,
) {
    let Some(theme) = theme else {
        return;
    };
    if !theme.is_changed() {
        return;
    }
    let scheme = theme.color_scheme();
    let disabled_container = disabled_color(&scheme, DISABLED_CONTAINER_OPACITY);
    let disabled_content = disabled_color(&scheme, DISABLED_CONTENT_OPACITY);
    let under_disabled_root = |mut entity: Entity| {
        for _ in 0..8 {
            if disabled_roots.contains(entity) {
                return true;
            }
            let Ok(parent) = parents.get(entity) else {
                return false;
            };
            entity = parent.parent();
        }
        false
    };
    for (entity, mut background, mut border, binding) in &mut containers {
        if binding.is_none() && under_disabled_root(entity) {
            if background.0 != disabled_container {
                background.0 = disabled_container;
            }
            if border.top != disabled_container {
                *border = BorderColor::all(disabled_container);
            }
        }
    }
    for (entity, mut color, binding) in &mut texts {
        if binding.is_none() && under_disabled_root(entity) && color.0 != disabled_content {
            color.0 = disabled_content;
        }
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "cohesive search-view reconcile: hash compare, slot recycling, spawn fallback"
)]
pub(super) fn sync_search_view_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    children: Query<&Children>,
    mut panels: Query<
        (
            Entity,
            &Md3SearchViewPanel,
            &mut Md3SearchViewRendered,
            &mut Md3SearchViewMotion,
            &mut BackgroundColor,
            Option<&mut ThemeBackgroundColor>,
            &mut Node,
            Option<&mut ThemeElevation>,
            Option<&mut Md3SearchViewPanelElevation>,
        ),
        (With<Md3SearchViewPanel>, Without<Md3SearchSuggestionButton>),
    >,
    dividers: Query<(), With<Md3SearchViewDivider>>,
    headers: Query<(), With<Md3SearchViewHeader>>,
    mut rows: Query<
        (
            &mut Md3SearchSuggestionButton,
            &mut Md3SearchViewRowFocus,
            &mut Md3A11yMeta,
            &mut BackgroundColor,
            Option<&ThemeBackgroundColor>,
            Option<&ThemeColorAlpha>,
        ),
        With<Md3SearchSuggestionButton>,
    >,
    mut texts: Query<(
        &mut Text,
        &mut TextFont,
        &mut TextColor,
        Option<&mut ThemeTextColor>,
    )>,
    searches: Query<(Entity, &Md3SearchState), Changed<Md3SearchState>>,
) {
    let mut theme_cache: Option<Md3Theme> = None;

    for (entity, state) in &searches {
        // The panel is found by its owner marker: full-screen panels
        // live under the viewport host, docked ones under the search
        // root (WP-28-1/F-19-Rest portal shape).
        let panel = panels.iter().find_map(|(panel_entity, marker, ..)| {
            (marker.owner == entity).then_some(panel_entity)
        });

        if !state.expanded {
            if let Some(panel) = panel
                && let Ok((_, _, _, mut motion, _, _, _, _, _)) = panels.get_mut(panel)
                && !motion.is_closing()
            {
                // Flutter pops the view route; `animate_search_view_system`
                // runs the reverse transition and despawns the panel at zero.
                motion.begin_close();
                commands.trigger(Md3SearchViewClosed { entity });
            }
            continue;
        }

        let content = Md3SearchViewContent::of(state);
        if let Some(panel) = panel {
            let Ok((
                _entity,
                _marker,
                mut rendered,
                mut motion,
                mut panel_bg,
                panel_token,
                mut panel_node,
                panel_elevation,
                stored_elevation,
            )) = panels.get_mut(panel)
            else {
                continue;
            };
            if motion.is_closing() {
                // Reopening mid-close reverses the running transition, like a
                // route that is pushed while it is still popping.
                motion.reopen();
            }
            if rendered.0 == content {
                continue;
            }
            // Rebuild parity for the motion: the former despawn/respawn
            // spawned the replacement panel settled, so a content edit
            // never replayed (or froze mid-way through) the open/close
            // transition. Recycling keeps the panel entity and its
            // focus, but the motion settles exactly as the rebuild's
            // did; genuine open/close transitions still animate when
            // the hash is unchanged.
            *motion = Md3SearchViewMotion::settled();

            let theme =
                theme_cache.get_or_insert_with(|| theme.as_deref().cloned().unwrap_or_default());
            let scheme = theme.color_scheme();
            let font_size = 16.0 * theme.effective_text_scale();
            let small_font_size = 12.0 * theme.effective_text_scale();
            let list_alpha = motion.list_opacity();
            let heading_alpha = motion.divider_opacity();
            let heading_color = scheme.color(SemanticToken::OnSurfaceVariant);
            let divider_color = scheme.color(SemanticToken::Outline);

            // The panel container follows the shared effective view
            // theme, as at spawn, so a themed background survives.
            let view_token = search_view_background_token(state, theme);
            let expected_panel_bg = scheme.color(view_token);
            if panel_bg.0 != expected_panel_bg {
                panel_bg.0 = expected_panel_bg;
            }
            if let Some(mut token) = panel_token {
                if token.0 != view_token {
                    token.0 = view_token;
                }
            } else {
                commands
                    .entity(panel)
                    .insert(ThemeBackgroundColor::new(view_token));
            }
            let expected_elevation = search_view_panel_elevation(state, theme);
            if let Some(mut stored) = stored_elevation
                && stored.0 != expected_elevation
            {
                stored.0 = expected_elevation;
            }
            match panel_elevation {
                Some(mut elevation) if *elevation != expected_elevation => {
                    *elevation = expected_elevation;
                }
                Some(_) => {}
                None => {
                    commands.entity(panel).insert(expected_elevation);
                }
            }

            // Full-screen / constraint edits land on the recycled panel
            // exactly like a respawn (the hash above already keyed them).
            *panel_node = search_view_panel_node(state, theme);

            let slots = search_view_slots(state);
            let all_children: Vec<Entity> = children
                .get(panel)
                .ok()
                .map_or_else(Vec::new, |kids| kids.iter().copied().collect());
            // The header row precedes the slots and is not part of the
            // recycling plan: slot indices address the filtered list.
            let header = all_children
                .iter()
                .copied()
                .find(|child| headers.contains(*child));
            let current_children: Vec<Entity> = all_children
                .iter()
                .copied()
                .filter(|child| Some(*child) != header)
                .collect();
            let mut retained: Vec<Option<Entity>> = vec![None; slots.len()];
            let mut despawns: Vec<Entity> = Vec::new();
            let mut to_spawn: Vec<usize> = Vec::new();

            for slot_index in 0..slots.len() {
                let existing = current_children.get(slot_index).copied();
                let mut reused = false;
                match &slots[slot_index] {
                    Md3SearchViewSlot::Divider => {
                        // The divider is stateless apart from its fade
                        // alpha (driven by `animate_search_view_system`),
                        // so a marked entity simply retires the slot.
                        if let Some(existing) = existing
                            && dividers.contains(existing)
                        {
                            reused = true;
                        }
                    }
                    Md3SearchViewSlot::Heading(group) => {
                        if let Some(existing) = existing
                            && rows.get(existing).is_err()
                            && let Ok((mut text, mut font, mut color, token)) =
                                texts.get_mut(existing)
                        {
                            if text.0 != *group {
                                (*group).clone_into(&mut text.0);
                            }
                            if font.font_size != FontSize::Px(small_font_size) {
                                font.font_size = FontSize::Px(small_font_size);
                            }
                            if color.0 != heading_color {
                                color.0 = heading_color;
                            }
                            match token {
                                Some(mut token) if token.0 != SemanticToken::OnSurfaceVariant => {
                                    token.0 = SemanticToken::OnSurfaceVariant;
                                }
                                Some(_) => {}
                                None => {
                                    commands.entity(existing).insert(ThemeTextColor::new(
                                        SemanticToken::OnSurfaceVariant,
                                    ));
                                }
                            }
                            reused = true;
                        }
                    }
                    Md3SearchViewSlot::Row {
                        item,
                        selected,
                        position,
                    } => {
                        // The row is only reusable with its text child
                        // still present; otherwise fall through to a
                        // fresh spawn (the spawn parity path).
                        let text_child =
                            existing
                                .and_then(|row| children.get(row).ok())
                                .and_then(|kids| {
                                    kids.iter().copied().find(|kid| texts.get(*kid).is_ok())
                                });
                        if let (Some(existing), Some(text_child)) = (existing, text_child)
                            && let Ok((mut button, mut focus, mut a11y, mut bg, bg_token, alpha)) =
                                rows.get_mut(existing)
                        {
                            if button.value != item.value {
                                button.value.clone_from(&item.value);
                            }
                            if focus.value != item.value {
                                focus.value.clone_from(&item.value);
                            }
                            focus.owner = entity;
                            focus.position = *position;
                            if a11y.label.as_deref() != Some(item.label.as_str()) {
                                a11y.label = Some(item.label.clone());
                            }
                            let expected_bg = if *selected {
                                scheme.color(SemanticToken::SecondaryContainer)
                            } else {
                                Color::NONE
                            };
                            if bg.0 != expected_bg {
                                bg.0 = expected_bg;
                            }
                            if *selected {
                                let needs_bindings = bg_token.as_ref().is_none_or(|token| {
                                    token.0 != SemanticToken::SecondaryContainer
                                }) || alpha.is_none();
                                if needs_bindings {
                                    commands.entity(existing).insert((
                                        ThemeBackgroundColor::new(
                                            SemanticToken::SecondaryContainer,
                                        ),
                                        ThemeColorAlpha::new(list_alpha),
                                    ));
                                }
                            } else if bg_token.is_some() || alpha.is_some() {
                                commands.entity(existing).remove::<ThemeBackgroundColor>();
                                commands.entity(existing).remove::<ThemeColorAlpha>();
                            }
                            reused = true;

                            if let Ok((mut text, mut font, mut color, token)) =
                                texts.get_mut(text_child)
                            {
                                if text.0 != item.label {
                                    text.0.clone_from(&item.label);
                                }
                                if font.font_size != FontSize::Px(font_size) {
                                    font.font_size = FontSize::Px(font_size);
                                }
                                let (expected_token, expected_color) = if *selected {
                                    (SemanticToken::Primary, scheme.color(SemanticToken::Primary))
                                } else {
                                    (
                                        SemanticToken::OnSurface,
                                        scheme.color(SemanticToken::OnSurface),
                                    )
                                };
                                if color.0 != expected_color {
                                    color.0 = expected_color;
                                }
                                match token {
                                    Some(mut token) if token.0 != expected_token => {
                                        token.0 = expected_token;
                                    }
                                    Some(_) => {}
                                    None => {
                                        commands
                                            .entity(text_child)
                                            .insert(ThemeTextColor::new(expected_token));
                                    }
                                }
                            }
                        }
                    }
                }
                if reused {
                    retained[slot_index] = existing;
                } else {
                    if let Some(existing) = existing {
                        despawns.push(existing);
                    }
                    to_spawn.push(slot_index);
                }
            }
            for existing in current_children.iter().skip(slots.len()).copied() {
                despawns.push(existing);
            }

            for child in despawns.iter().copied() {
                commands.entity(child).despawn();
            }
            let mut spawned: Vec<(usize, Entity)> = Vec::new();
            if !to_spawn.is_empty() {
                commands.entity(panel).with_children(|child| {
                    for slot_index in &to_spawn {
                        let spawned_entity = match &slots[*slot_index] {
                            Md3SearchViewSlot::Divider => {
                                spawn_search_view_divider(child, divider_color, heading_alpha)
                            }
                            Md3SearchViewSlot::Heading(group) => spawn_search_view_heading(
                                child,
                                group,
                                small_font_size,
                                heading_color,
                                heading_alpha,
                            ),
                            Md3SearchViewSlot::Row {
                                item,
                                selected,
                                position,
                            } => spawn_search_view_row(
                                child, entity, item, *selected, *position, font_size, &scheme,
                                list_alpha,
                            ),
                        };
                        spawned.push((*slot_index, spawned_entity));
                    }
                });
            }
            for (slot_index, spawned_entity) in &spawned {
                retained[*slot_index] = Some(*spawned_entity);
            }
            let desired: Vec<Entity> = header
                .into_iter()
                .chain(retained.into_iter().flatten())
                .collect();
            let mut projected: Vec<Entity> = all_children
                .iter()
                .copied()
                .filter(|child| !despawns.contains(child))
                .collect();
            projected.extend(spawned.iter().map(|(_, spawned_entity)| *spawned_entity));
            if projected != desired {
                commands.entity(panel).replace_children(&desired);
            }
            if !despawns.is_empty() {
                // A despawned focused row was captured by its removal
                // hook; restore behind the spawns/despawns above. A
                // reused focused row never left the tree, so no entry
                // exists for it and this stays a no-op.
                commands.queue(move |world: &mut World| {
                    restore_search_view_row_focus(world, entity);
                });
            }
            rendered.0 = content;
            continue;
        }

        let theme =
            theme_cache.get_or_insert_with(|| theme.as_deref().cloned().unwrap_or_default());
        commands.entity(entity).with_children(|parent| {
            spawn_search_view_panel(parent, theme, state, entity, Md3SearchViewMotion::opening());
        });
        // WP-26-9/MAT-20: one `Opened` per closed→open edge (the
        // static spawn-time panel never reaches this path).
        commands.trigger(Md3SearchViewOpened { entity });
    }
}

/// Advances the open/close transition of every search view panel.
///
/// Flutter's `SearchView` route uses `_kOpenViewDuration` = 600 ms with
/// `Curves.easeInOutCubicEmphasized` for the growing rect and staggered linear
/// fade intervals for the surface, divider, icons, and list
/// (`search_anchor.dart:38-48`).
///
/// Full-screen panels ride the tweened rect's top-left at viewport
/// size; docked panels translate out of the bar. Themed colours fade
/// through [`ThemeColorAlpha`], so a theme switch keeps the running
/// transition coherent. A closing panel is despawned once its
/// progress reaches zero. Reduced Motion snaps to the target in one
/// step.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive transition step: fades, rect ride, elevation suppression, editor restore"
)]
pub(super) fn animate_search_view_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    time: Option<Res<Time>>,
    mut descendant_stack: Local<Vec<Entity>>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    barriers: Query<(Entity, &Md3SearchViewBarrier)>,
    mut panels: Query<
        (
            Entity,
            &Md3SearchViewPanel,
            &mut Md3SearchViewMotion,
            &mut ThemeColorAlpha,
            &mut UiTransform,
            Option<&Md3SearchViewEditorHome>,
            Option<&mut ThemeElevation>,
            Option<&Md3SearchViewPanelElevation>,
            &mut Node,
        ),
        With<Md3SearchViewPanel>,
    >,
    mut alphas: Query<
        (
            &mut ThemeColorAlpha,
            Has<Md3SearchViewHeading>,
            Has<Md3SearchViewIcon>,
            Has<Md3SearchViewDivider>,
        ),
        Without<Md3SearchViewPanel>,
    >,
    computed: Query<&ComputedNode>,
    globals: Query<&UiGlobalTransform>,
    containers: Query<(), With<Md3SearchBarContainer>>,
    searches: Query<&Md3SearchState>,
) {
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let delta_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let duration_secs = MotionTokens::effective_secs(DurationToken::Long4, reduced_motion);
    // Without a `Time` resource the panel can never animate; settle it so a
    // headless host does not keep an invisible panel forever.
    let snap = reduced_motion || time.is_none();

    for (
        entity,
        marker,
        mut motion,
        mut alpha,
        mut transform,
        editor_home,
        mut elevation,
        stored_elevation,
        mut panel_node,
    ) in &mut panels
    {
        // The marker names the owner directly (full-screen panels live
        // under the viewport host, docked ones under the search root).
        let owner = Some(marker.owner);
        let closing = motion.is_closing();
        // A settled open panel never advances; skipping the call
        // keeps its motion component change-free on idle frames.
        let finished =
            (closing || motion.progress() < 1.0) && motion.advance(delta_secs, duration_secs, snap);
        if closing && finished {
            // Restore the bar icons to full alpha: after the close the
            // anchor bar (with its clear glyph) is what remains visible.
            if let Some(owner) = owner {
                visit_descendants(owner, &children, &mut descendant_stack, |child| {
                    let Ok((mut alpha, _heading, icon, _divider)) = alphas.get_mut(child) else {
                        return;
                    };
                    if icon && alpha.0.to_bits() != 1.0f32.to_bits() {
                        *alpha = ThemeColorAlpha::new(1.0);
                    }
                });
                for (barrier, marker) in &barriers {
                    if marker.owner == owner {
                        commands.entity(barrier).despawn();
                    }
                }
            }
            // Return the editor subtree to the bar before the panel
            // (and its header row) despawns under it.
            if let Some(home) = editor_home {
                let home = home.clone();
                commands.queue(move |world: &mut World| {
                    restore_search_editor_home(world, &home);
                });
            }
            commands.entity(entity).despawn();
            continue;
        }
        // Every fade is sampled through the direction-aware interval
        // helpers, so the closing transition reads the flipped
        // `reverseCurve` of each element instead of replaying the opening
        // intervals backwards (`search_anchor.dart`).
        let view_alpha = ThemeColorAlpha::new(motion.view_opacity());
        if alpha.0.to_bits() != view_alpha.0.to_bits() {
            *alpha = view_alpha;
        }
        // Flutter's route `FadeTransition` groups the shadow with
        // the surface (`search_anchor.dart:935-937`), so the halo
        // fades in proportion and never darkens the surface
        // interior. Bevy paints the shadow behind the translucent
        // background instead, which would double-darken the
        // interior mid-fade; drop to level 0 while the surface is
        // translucent and restore the spawn elevation at opacity 1
        // (the halo strips are the only loss, as in the group fade).
        if let (Some(elevation), Some(stored)) = (elevation.as_mut(), stored_elevation) {
            let desired = if motion.view_opacity() < 1.0 {
                ThemeElevation::new(ElevationLevel::Level0)
            } else {
                stored.0
            };
            if **elevation != desired {
                **elevation = desired;
            }
        }
        // Full-screen panels follow Flutter's `_rectTween`
        // (`search_anchor.dart:877,1223-1248`): the surface always
        // lays out at viewport size, translated to the tweened
        // rect's top-left (the rect only carries the position for a
        // full-screen view; its size is the screen). The header row
        // therefore rides at the rect's top edge at full width.
        // Docked panels keep the small rise on the spawn node.
        let owner_state = owner.and_then(|owner| searches.get(owner).ok());
        let full_screen = owner_state.is_some_and(|state| {
            state.resolved_full_screen(theme.as_deref().and_then(|t| t.preferred_touch_profile))
        });
        let rect = full_screen.then(|| -> Option<Vec2> {
            let panel_parent = parents.get(entity).ok().map(ChildOf::parent)?;
            // `ComputedNode` sizes and `UiGlobalTransform` centres are
            // physical pixels; `Val::Px` node values are logical, so
            // scale by each node's inverse scale factor first.
            let host_computed = computed.get(panel_parent).ok()?;
            let host_inv = host_computed.inverse_scale_factor;
            if host_inv <= 0.0 || !host_inv.is_finite() {
                return None;
            }
            let host_size = host_computed.size() * host_inv;
            let host_center = globals.get(panel_parent).ok()?.translation * host_inv;
            let host_tl = host_center - host_size * 0.5;
            let bar = children
                .get(owner?)
                .ok()?
                .iter()
                .copied()
                .find(|child| containers.contains(*child))?;
            let bar_computed = computed.get(bar).ok()?;
            let bar_inv = bar_computed.inverse_scale_factor;
            if bar_inv <= 0.0 || !bar_inv.is_finite() {
                return None;
            }
            let bar_size = bar_computed.size() * bar_inv;
            let bar_center = globals.get(bar).ok()?.translation * bar_inv;
            let bar_tl = bar_center - bar_size * 0.5 - host_tl;
            if host_size.x <= 0.0 || host_size.y <= 0.0 || bar_size.x <= 0.0 || bar_size.y <= 0.0 {
                return None;
            }
            let e = motion.rect_progress();
            Some(bar_tl.lerp(Vec2::ZERO, e))
        });
        if let Some(Some(top_left)) = rect {
            let width = Val::Percent(100.0);
            let height = Val::Percent(100.0);
            let left = Val::Px(top_left.x);
            let top = Val::Px(top_left.y);
            if panel_node.width != width {
                panel_node.width = width;
            }
            if panel_node.height != height {
                panel_node.height = height;
            }
            if panel_node.left != left {
                panel_node.left = left;
            }
            if panel_node.top != top {
                panel_node.top = top;
            }
            if panel_node.min_height != Val::Px(0.0) {
                panel_node.min_height = Val::Px(0.0);
            }
            if transform.translation != Val2::ZERO {
                transform.translation = Val2::ZERO;
            }
            if transform.scale != Vec2::ONE {
                transform.scale = Vec2::ONE;
            }
        } else {
            let translation = Val2::px(0.0, (1.0 - motion.rect_progress()) * -8.0);
            if transform.translation != translation {
                transform.translation = translation;
            }
            if transform.scale != Vec2::ONE {
                transform.scale = Vec2::ONE;
            }
            // A panel that stopped being full-screen (or whose
            // rect layout never landed) returns to the spawn
            // node recipe, exactly like a recycle rewrite.
            if let Some(state) = owner_state {
                let default_theme = Md3Theme::default();
                let theme_ref = theme.as_deref().unwrap_or(&default_theme);
                let recipe = search_view_panel_node(state, theme_ref);
                if panel_node.width != recipe.width
                    || panel_node.height != recipe.height
                    || panel_node.left != recipe.left
                    || panel_node.top != recipe.top
                    || panel_node.min_height != recipe.min_height
                {
                    *panel_node = recipe;
                }
            }
        }

        // Flutter wraps the whole view content in the surface
        // `FadeTransition` (`search_anchor.dart:935-937`), so every
        // element fade compounds with the surface opacity; Bevy has
        // no group opacity, so multiply here.
        let group_alpha = motion.view_opacity();
        let list_alpha = motion.list_opacity() * group_alpha;
        let heading_alpha = motion.divider_opacity() * group_alpha;
        let icon_alpha = motion.icons_opacity() * group_alpha;
        let bar_icon_alpha = motion.icons_opacity();
        visit_descendants(entity, &children, &mut descendant_stack, |child| {
            let Ok((mut alpha, heading, icon, divider)) = alphas.get_mut(child) else {
                return;
            };
            let value = if heading || divider {
                heading_alpha
            } else if icon {
                icon_alpha
            } else {
                list_alpha
            };
            let next = ThemeColorAlpha::new(value);
            if alpha.0.to_bits() != next.0.to_bits() {
                *alpha = next;
            }
        });
        // The bar's own trailing clear icon fades on the same interval; it
        // lives under the search root, outside the panel subtree the visit
        // above walks (the panel sits under the transparent barrier child,
        // WP-28-1/F-19-Rest).
        if let Some(owner) = owner {
            visit_descendants(owner, &children, &mut descendant_stack, |child| {
                let Ok((mut alpha, _heading, icon, _divider)) = alphas.get_mut(child) else {
                    return;
                };
                if !icon {
                    return;
                }
                let next = ThemeColorAlpha::new(bar_icon_alpha);
                if alpha.0.to_bits() != next.0.to_bits() {
                    *alpha = next;
                }
            });
        }
    }
}

/// Despawns search-view barriers whose owning search entity disappeared
/// without running the close transition.
///
/// WP-29-1/F-47: the barrier is mounted at the viewport/route root, outside
/// the search subtree, so it no longer despawns implicitly with the owner.
pub(super) fn cleanup_search_view_barriers_system(
    mut commands: Commands,
    barriers: Query<(Entity, &Md3SearchViewBarrier)>,
    searches: Query<(), With<Md3SearchState>>,
) {
    for (entity, barrier) in &barriers {
        if !searches.contains(barrier.owner) {
            commands.entity(entity).despawn();
        }
    }
}

/// Fades the collapsed search anchor bar as the view opens and closes.
///
/// The bar container ([`Md3SearchBarContainer`]) receives the
/// [`Md3SearchAnchorMotion::opacity`] through its [`ThemeColorAlpha`] over
/// 150 ms linear (`AnimatedOpacity`, `search_anchor.dart:682-686`).
///
/// Reduced Motion snaps the fade to its target in one step. A statically
/// spawned expanded search keeps its bar visible (settled builder state)
/// until the expansion state first toggles at runtime.
pub(super) fn animate_search_anchor_system(
    theme: Option<Res<Md3Theme>>,
    time: Option<Res<Time>>,
    children: Query<&Children>,
    mut bars: Query<
        (
            &mut ThemeColorAlpha,
            &Md3SearchBarContainer,
            Option<&mut ThemeElevation>,
        ),
        With<Md3SearchBarContainer>,
    >,
    mut searches: Query<(Entity, &Md3SearchState, &mut Md3SearchAnchorMotion)>,
    copies: Query<(Entity, &Md3SearchBarTextCopy)>,
    mut copy_texts: Query<(&mut Text, &mut ThemeColorAlpha), Without<Md3SearchBarContainer>>,
) {
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let delta_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    for (entity, state, mut motion) in &mut searches {
        if !motion.advance_is_noop(state.expanded) {
            motion.advance(state.expanded, delta_secs, reduced_motion);
        }
        let opacity = ThemeColorAlpha::new(motion.opacity());
        let Ok(kids) = children.get(entity) else {
            continue;
        };
        for child in kids.iter().copied() {
            if let Ok((mut alpha, marker, mut elevation)) = bars.get_mut(child) {
                if alpha.0.to_bits() != opacity.0.to_bits() {
                    *alpha = opacity;
                }
                // Flutter's `Opacity` group fades the shadow with the
                // bar; the elevation sync ignores the container alpha,
                // and a shadow behind the translucent bar would
                // double-darken its interior, so drop to level 0
                // while faded and restore the spawn value at opacity 1.
                if let Some(elevation) = elevation.as_mut() {
                    let desired = if opacity.0 < 1.0 {
                        ThemeElevation::new(ElevationLevel::Level0)
                    } else {
                        marker.elevation
                    };
                    if **elevation != desired {
                        **elevation = desired;
                    }
                }
            }
        }
        // The bar text copy (present while the editor lives in the
        // view header) mirrors the query and rides the anchor fade.
        let display = state.display_text();
        for (copy, marker) in copies.iter() {
            if marker.owner != entity {
                continue;
            }
            let Some(text_entity) = children
                .get(copy)
                .ok()
                .and_then(|kids| kids.first().copied())
            else {
                continue;
            };
            if let Ok((mut text, mut alpha)) = copy_texts.get_mut(text_entity) {
                if text.0 != display {
                    display.clone_into(&mut text.0);
                }
                if alpha.0.to_bits() != opacity.0.to_bits() {
                    *alpha = opacity;
                }
            }
        }
    }
}

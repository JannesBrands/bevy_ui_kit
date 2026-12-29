//! Animation systems of the text field and search view.

use bevy::color::{Alpha, Color};
use bevy::ecs::change_detection::DetectChanges as _;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::{Changed, Has, Or, With, Without};
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::ecs::world::World;
use bevy::text::{FontSize, LetterSpacing, TextColor, TextFont};
use bevy::time::Time;
use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, BorderColor, Node, UiRect, UiTransform, Val, Val2};

use crate::core::a11y::Md3A11yMeta;
use crate::core::events::{Md3SearchViewClosed, Md3SearchViewOpened};
use crate::core::states::Md3Disabled;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::elevation::ThemeElevation;
use crate::foundations::motion::{DurationToken, MotionTokens};
use crate::foundations::state_layer::{
    DISABLED_CONTAINER_OPACITY, DISABLED_CONTENT_OPACITY, disabled_color, srgb_matched_alpha,
};
use crate::foundations::theme::{
    Md3SchemeCache, Md3Theme, ThemeBackgroundColor, ThemeColorAlpha, ThemeTextColor, resolve_scheme,
};

use super::markers::{
    Md3SearchBarContainer, Md3SearchPlaceholderText, Md3SearchQueryText, Md3SearchSuggestionButton,
    Md3SearchViewBarrier, Md3SearchViewDivider, Md3SearchViewHeading, Md3SearchViewIcon,
    Md3SearchViewPanel, Md3TextFieldContainer, Md3TextFieldCounterText, Md3TextFieldHoverLayer,
    Md3TextFieldLabelText, Md3TextFieldPlaceholderText, Md3TextFieldShellStyle,
    Md3TextFieldValueText,
};
use super::motion::{
    LABEL_TRANSITION_SECS, Md3SearchAnchorMotion, Md3SearchViewMotion, Md3TextFieldMotion,
    hint_target, label_is_floating, label_letter_spacing, label_visual,
};
use super::search_bar::{
    Md3SearchViewContent, Md3SearchViewRendered, Md3SearchViewRowFocus, Md3SearchViewSlot,
    restore_search_view_row_focus, search_view_panel_node, search_view_slots,
    spawn_search_view_divider, spawn_search_view_heading, spawn_search_view_panel,
    spawn_search_view_row,
};
use super::search_panel::{search_view_background_token, search_view_panel_elevation};
use super::search_state::Md3SearchState;
use super::text_state::Md3TextFieldState;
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
            &mut Md3SearchViewRendered,
            &mut Md3SearchViewMotion,
            &mut BackgroundColor,
            Option<&mut ThemeBackgroundColor>,
            &mut Node,
            Option<&mut ThemeElevation>,
        ),
        (With<Md3SearchViewPanel>, Without<Md3SearchSuggestionButton>),
    >,
    dividers: Query<(), With<Md3SearchViewDivider>>,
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
        // WP-28-1/F-19-Rest: the panel lives under the transparent
        // barrier portal child of the search root; also accept a direct
        // panel child for legacy trees.
        let panel = children.get(entity).ok().and_then(|list| {
            list.iter().copied().find_map(|child| {
                if panels.contains(child) {
                    Some(child)
                } else {
                    children
                        .get(child)
                        .ok()
                        .and_then(|nested| nested.iter().copied().find(|row| panels.contains(*row)))
                }
            })
        });

        if !state.expanded {
            if let Some(panel) = panel
                && let Ok((_, mut motion, _, _, _, _)) = panels.get_mut(panel)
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
                mut rendered,
                mut motion,
                mut panel_bg,
                panel_token,
                mut panel_node,
                panel_elevation,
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
            let current_children: Vec<Entity> = children
                .get(panel)
                .ok()
                .map_or_else(Vec::new, |kids| kids.iter().copied().collect());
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
            let desired: Vec<Entity> = retained.into_iter().flatten().collect();
            let mut projected: Vec<Entity> = current_children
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
/// The panel scales/translates out of the bar, and its themed colours fade
/// through [`ThemeColorAlpha`], so a theme switch keeps the running transition
/// coherent. A closing panel is despawned once its progress reaches zero.
/// Reduced Motion snaps to the target in one step.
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
            &mut Md3SearchViewMotion,
            &mut ThemeColorAlpha,
            &mut UiTransform,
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
) {
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let delta_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let duration_secs = MotionTokens::effective_secs(DurationToken::Long4, reduced_motion);
    // Without a `Time` resource the panel can never animate; settle it so a
    // headless host does not keep an invisible panel forever.
    let snap = reduced_motion || time.is_none();

    for (entity, mut motion, mut alpha, mut transform) in &mut panels {
        let panel_parent = parents.get(entity).ok().map(ChildOf::parent);
        // The panel stays a child of the search root (WP-29-1/F-47 mounts
        // the route barrier at the viewport/route root instead); accept a
        // barrier parent as a legacy shape while resolving the owner.
        let owner = panel_parent
            .and_then(|parent| barriers.get(parent).ok().map(|(_, barrier)| barrier.owner))
            .or(panel_parent);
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
        let translation = Val2::px(0.0, (1.0 - motion.rect_progress()) * -8.0);
        if transform.translation != translation {
            transform.translation = translation;
        }

        let list_alpha = motion.list_opacity();
        let heading_alpha = motion.divider_opacity();
        let icon_alpha = motion.icons_opacity();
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
                let next = ThemeColorAlpha::new(icon_alpha);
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
/// 150 ms on `fastOutSlowIn` (flipped in reverse).
///
/// Reduced Motion snaps the fade to its target in one step. A statically
/// spawned expanded search keeps its bar visible (settled builder state)
/// until the expansion state first toggles at runtime.
pub(super) fn animate_search_anchor_system(
    theme: Option<Res<Md3Theme>>,
    time: Option<Res<Time>>,
    children: Query<&Children>,
    mut bars: Query<&mut ThemeColorAlpha, With<Md3SearchBarContainer>>,
    mut searches: Query<(Entity, &Md3SearchState, &mut Md3SearchAnchorMotion)>,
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
            if let Ok(mut alpha) = bars.get_mut(child)
                && alpha.0.to_bits() != opacity.0.to_bits()
            {
                *alpha = opacity;
            }
        }
    }
}

/// Advances the floating label, hover tint, hint fade, and error shake of
/// every text-field shell.
///
/// The label scales, travels, and cross-fades from `onSurfaceVariant` to
/// `primary` over `_kTransitionDuration = 167 ms` (`input_decorator.dart:40`)
/// through `fastOutSlowIn` forward and its flipped curve in reverse. The
/// border side (width `1.0 -> 2.0`, colour outline -> `primary`) lerps on
/// the same eased focus progress (`_BorderContainer`,
/// `input_decorator.dart:222-251`).
///
/// The filled-container hover tint follows `_kHoverDuration` (15 ms), the
/// inline hint fades independently over 20 ms (`_kHintFadeTransitionDuration`), and
/// a newly appearing error message shakes the floating label horizontally
/// over 167 ms (`_shakingLabelController`).
///
/// The character counter is not touched here: Flutter gives it no pulse.
///
/// Reduced Motion resolves every transition in its end state immediately.
/// The system runs after
/// `sync_text_field_visuals_system` and `sync_theme_colors_system`, so the
/// interpolated colours are not overwritten in the same frame, and writes only
/// when a value changed.
#[allow(
    clippy::too_many_lines,
    private_interfaces,
    reason = "cohesive widget visual synchronisation step; the container marker is internal to the text-inputs module while the system stays public for standalone hosts"
)]
pub fn animate_text_field_visuals_system(
    theme: Option<Res<Md3Theme>>,
    input_border_theme: Option<Res<crate::foundations::state_property::Md3InputBorderThemeData>>,
    time: Option<Res<Time>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    children: Query<&Children>,
    mut fields: Query<
        (
            Entity,
            Option<&Md3TextFieldState>,
            Option<&mut Md3TextFieldMotion>,
            Option<&Md3Disabled>,
            Option<&mut Node>,
            Option<&mut BorderColor>,
            Option<&Md3TextFieldContainer>,
            Option<&Md3TextFieldShellStyle>,
        ),
        Or<(With<Md3TextFieldState>, With<Md3TextFieldContainer>)>,
    >,
    mut parts: Query<
        (
            &mut TextColor,
            &mut TextFont,
            Option<&mut LetterSpacing>,
            Option<&mut UiTransform>,
            Option<&mut ThemeColorAlpha>,
            Has<Md3TextFieldLabelText>,
            Has<Md3TextFieldValueText>,
            Has<Md3TextFieldPlaceholderText>,
            Has<Md3TextFieldCounterText>,
        ),
        Or<(
            With<Md3TextFieldLabelText>,
            With<Md3TextFieldValueText>,
            With<Md3TextFieldPlaceholderText>,
            With<Md3TextFieldCounterText>,
        )>,
    >,
    mut hover_layers: Query<&mut BackgroundColor, With<Md3TextFieldHoverLayer>>,
    mut descendant_stack: Local<Vec<Entity>>,
) {
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    let scheme = theme.as_deref().map_or_else(
        || Md3Theme::default().color_scheme(),
        |theme| resolve_scheme(theme, scheme_cache.as_deref_mut()),
    );
    let text_scale = theme.as_deref().map_or(1.0, Md3Theme::effective_text_scale);
    let base_font_size = 16.0 * text_scale;
    let delta_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let duration_secs = text_field_transition_seconds(reduced_motion);
    let theme_input_theme = theme
        .as_deref()
        .and_then(Md3Theme::effective_input_decoration_theme);
    let input_theme_data = match input_border_theme.as_deref() {
        Some(resource) => Some(resource.clone().filled_from_opt(theme_input_theme.as_ref())),
        None => theme_input_theme,
    };

    // B25-01: border tweens computed on wrapper rows are applied to
    // their container children in the second pass below.
    let mut border_plans: Vec<(Entity, UiRect, BorderColor)> = Vec::new();
    for (entity, state, motion, disabled, _node, border_color, _container, _shell_style) in
        &mut fields
    {
        let (Some(state), Some(mut motion)) = (state, motion) else {
            continue;
        };
        let focus_target: f32 = if state.focused && disabled.is_none() {
            1.0
        } else {
            0.0
        };
        let float_target: f32 = if label_is_floating(state) { 1.0 } else { 0.0 };
        let hint_target = hint_target(state);
        let hover_target: f32 = if motion.hovered && disabled.is_none() {
            1.0
        } else {
            0.0
        };
        let error_text = (!state.error_text.is_empty()).then_some(state.error_text.as_str());
        let previous_focus = motion.focus_progress;
        let previous_float = motion.label_float;
        let previous_hint = motion.hint_progress;
        let previous_hover = motion.hover_progress;
        let previous_shake = motion.shake_progress;
        // A settled shell's advance is a pure no-op; skipping the
        // mutable borrow keeps idle frames change-free.
        let needs_advance = motion.focus_progress.to_bits() != focus_target.to_bits()
            || motion.label_float.to_bits() != float_target.to_bits()
            || motion.hint_progress.to_bits() != hint_target.to_bits()
            || motion.hover_progress.to_bits() != hover_target.to_bits()
            || motion.shake_active
            || error_text != motion.error_snapshot.as_deref();
        if needs_advance {
            motion.advance(
                focus_target,
                float_target,
                hint_target,
                hover_target,
                error_text,
                delta_secs,
                duration_secs,
                reduced_motion,
            );
        }
        let animating = (motion.focus_progress - focus_target).abs() > f32::EPSILON
            || (motion.label_float - float_target).abs() > f32::EPSILON
            || (motion.hint_progress - hint_target).abs() > f32::EPSILON
            || (motion.hover_progress - hover_target).abs() > f32::EPSILON
            || motion.shake_active
            || motion.border_tween_progress < 1.0;
        if !animating
            && (motion.focus_progress - previous_focus).abs() < f32::EPSILON
            && (motion.label_float - previous_float).abs() < f32::EPSILON
            && (motion.hint_progress - previous_hint).abs() < f32::EPSILON
            && (motion.hover_progress - previous_hover).abs() < f32::EPSILON
            && (motion.shake_progress - previous_shake).abs() < f32::EPSILON
        {
            continue;
        }

        let label_color = mix_color(
            scheme.on_surface_variant,
            scheme.primary,
            motion.eased_focus_progress(),
        );
        let themed_colors = super::decoration::themed_text_colors(
            input_theme_data.as_ref(),
            state.is_error(),
            if label_is_floating(state) { 1.0 } else { 0.0 },
        );

        // Border side lerp (`_BorderContainer`, `input_decorator.dart:222`):
        // width and colour follow the same eased focus progress as the
        // label, between the unfocused and focused resolved borders. The
        // endpoints are written verbatim so a settled border compares equal
        // to the token colour `sync_theme_colors_system` paints.
        {
            let factor = motion.eased_focus_progress();
            let (unfocused_border, focused_border) =
                text_field_border_endpoints(&scheme, state, disabled.is_some(), motion.hovered);
            // WP-4/T11: an endpoint change while focus is settled
            // restarts a 167 ms tween from the last rendered colour.
            let settled_focus = factor <= 0.0 || factor >= 1.0;
            let target_border = if factor <= 0.0 {
                unfocused_border
            } else if factor >= 1.0 {
                focused_border
            } else {
                mix_color(unfocused_border, focused_border, factor)
            };
            if !motion.border_initialized {
                motion.border_initialized = true;
                motion.border_rendered = target_border;
                motion.border_tween_from = target_border;
                motion.border_tween_to = target_border;
                motion.border_tween_progress = 1.0;
            } else if settled_focus
                && (unfocused_border != motion.border_prev_unfocused
                    || focused_border != motion.border_prev_focused)
            {
                motion.border_tween_from = motion.border_rendered;
                motion.border_tween_to = target_border;
                motion.border_tween_progress = 0.0;
            }
            motion.border_prev_unfocused = unfocused_border;
            motion.border_prev_focused = focused_border;
            // The endpoint tween advances even mid-focus-transition
            // (an endpoint change just before a blur must not freeze
            // the border at the old endpoint for the whole reverse:
            // the focus-factor lerp owns the colour while unsettled,
            // exactly like Flutter's single border controller
            // retargeting from the painted side).
            if motion.border_tween_progress < 1.0 {
                let step = if duration_secs > 0.0 {
                    (delta_secs / duration_secs).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                motion.border_tween_progress = (motion.border_tween_progress + step).min(1.0);
            }
            let lerped_border = if settled_focus
                && motion.border_tween_progress < 1.0
                && motion.border_tween_to == target_border
            {
                mix_color(
                    motion.border_tween_from,
                    motion.border_tween_to,
                    motion.border_tween_progress,
                )
            } else {
                target_border
            };
            motion.border_rendered = lerped_border;
            // B25-01: the lerped border width paints on the container
            // child (second pass); the wrapper keeps the lerped
            // border colour component mirrored.
            let plan_border_rect = if state.decoration_enabled {
                // Widths follow `state_border`: 1 dp unfocused, 2 dp
                // focused for every enabled state — an unfocused error
                // side keeps Flutter's implicit 1 dp `BorderSide` width
                // (`input_decorator.dart:5974-6009`; md-inputs WP-4/T16).
                let width = if disabled.is_some() || state.effective_border().is_none() {
                    1.0
                } else {
                    1.0 + factor
                };
                match state.effective_border() {
                    super::decoration::Md3InputBorder::Outline => UiRect::all(Val::Px(width)),
                    super::decoration::Md3InputBorder::Underline => UiRect::bottom(Val::Px(width)),
                    super::decoration::Md3InputBorder::None => UiRect::ZERO,
                }
            } else {
                // md-inputs WP-29-1/MAT-24: `decoration: null` keeps
                // the shell border hidden while the focus tween runs.
                UiRect::ZERO
            };
            let plan_border_color = if state.decoration_enabled {
                BorderColor::all(lerped_border)
            } else {
                BorderColor::all(Color::NONE)
            };
            border_plans.push((entity, plan_border_rect, plan_border_color));
            if let Some(mut border_color) = border_color
                && *border_color != plan_border_color
            {
                *border_color = plan_border_color;
            }
        }
        let animate_label = disabled.is_none() && !state.is_error();
        // Flutter lays the in-flow (filled) label out at
        // `contentPadding.start + inputGap` and floats it from the
        // same x (`input_decorator.dart:1513-1519, 1634`), so the
        // transform carries the gap at every progress. The outlined
        // label is absolute instead: `outlined_sync` owns its x from
        // the shared geometry, so its base stays zero here.
        let label_border = super::decoration::resolve_border_type(state, input_theme_data.as_ref());
        let label_input_gap = if label_border.is_outline() {
            0.0
        } else {
            let gap = super::decoration::input_gap_dp(
                super::decoration::resolve_filled(state, input_theme_data.as_ref()),
                label_border,
            );
            if rtl { -gap } else { gap }
        };
        let (label_font_size, label_offset) = label_visual(
            motion.label_progress(),
            base_font_size,
            motion.inline_label_offset_dp,
        );
        let shake_offset = motion.shake_offset_dp();
        let hint_visible = state.value.is_empty() && !state.label.is_empty();
        let hint_scale = motion.hint_eased_progress();
        let base_alpha = if disabled.is_some() {
            srgb_matched_alpha(scheme.on_surface, scheme.surface, DISABLED_CONTENT_OPACITY)
        } else {
            1.0
        };

        visit_descendants(entity, &children, &mut descendant_stack, |child| {
            let Ok((
                mut color,
                mut font,
                letter_spacing,
                transform,
                theme_alpha,
                is_label,
                _is_value,
                is_placeholder,
                _is_counter,
            )) = parts.get_mut(child)
            else {
                return;
            };
            if is_label {
                if let Some(style_color) = themed_colors.label {
                    if color.0 != style_color {
                        color.0 = style_color;
                    }
                } else if animate_label && color.0 != label_color {
                    color.0 = label_color;
                }
                if font.font_size != FontSize::Px(label_font_size) {
                    font.font_size = FontSize::Px(label_font_size);
                }
                if let Some(mut spacing) = letter_spacing {
                    let desired = LetterSpacing::Px(label_letter_spacing(label_font_size));
                    if *spacing != desired {
                        *spacing = desired;
                    }
                }
                if let Some(mut transform) = transform {
                    // The error shake translates the floating label
                    // horizontally (`_shakingLabelController`'s matrix
                    // transition) while the eased travel moves it vertically.
                    let translation = Val2::px(shake_offset + label_input_gap, label_offset);
                    if transform.translation != translation {
                        transform.translation = translation;
                    }
                }
            }
            if is_placeholder && hint_visible {
                // Flutter fades the inline hint over its own 20 ms
                // controller (`_kHintFadeTransitionDuration`) while the label
                // floats away over 167 ms.
                let alpha = base_alpha * hint_scale;
                if let Some(style_color) = themed_colors.hint {
                    let resolved = style_color.with_alpha(style_color.alpha() * hint_scale);
                    if color.0 != resolved {
                        color.0 = resolved;
                    }
                } else if (color.0.alpha() - alpha).abs() > f32::EPSILON {
                    color.0 = color.0.with_alpha(alpha);
                }
                if let Some(mut theme_alpha) = theme_alpha {
                    let next = ThemeColorAlpha::new(alpha);
                    if theme_alpha.0.to_bits() != next.0.to_bits() {
                        *theme_alpha = next;
                    }
                }
            }
            // The character counter has no pulse in Flutter: its colour is
            // owned by `sync_text_field_visuals_system` alone.
        });

        // The filled-container hover tint is a black/white 4 % blend in
        // Flutter (`themeData.hoverColor`, `theme_data.dart:468`); in the
        // crate the scheme's `onSurface` is the same near-black/near-white.
        // Flutter paints `alphaBlend(hover, fill)` in sRGB space
        // (`input_decorator.dart:137`); Bevy blends the layer in linear
        // space, where the same alpha darkens much less, so the layer
        // alpha is re-solved per fill (see `hover_layer_color`).
        let hover_base = input_theme_data
            .as_ref()
            .and_then(|theme_data| theme_data.hover_color)
            .unwrap_or_else(|| scheme.on_surface.with_alpha(0.04));
        let hover_fill = if state.decoration_enabled && disabled.is_none() {
            super::decoration::input_fill_token_from(
                input_theme_data.as_ref(),
                state.is_error(),
                super::decoration::resolve_filled(state, input_theme_data.as_ref()),
            )
            .map(|token| scheme.color(token))
        } else {
            None
        };
        let hover_color = hover_layer_color(hover_base, hover_fill, motion.hover_progress);
        visit_descendants(entity, &children, &mut descendant_stack, |child| {
            let Ok(mut background) = hover_layers.get_mut(child) else {
                return;
            };
            if background.0 != hover_color {
                background.0 = hover_color;
            }
        });
    }

    // B25-01 second pass: apply the lerped border rect/colour to
    // each field's decorated container child.
    for (_entity, _state, _motion, _disabled, node, border_color, container, shell_style) in
        &mut fields
    {
        let Some(container) = container else {
            continue;
        };
        let Some((_, plan_border_rect, plan_border_color)) = border_plans
            .iter()
            .find(|(owner, _rect, _color)| *owner == container.owner)
        else {
            continue;
        };
        if let Some(mut node) = node
            && node.border != *plan_border_rect
        {
            node.border = *plan_border_rect;
        }
        // Notch shells leave the container top colour transparent
        // (the corner pieces paint the top edge); widths stay full.
        let container_color = if shell_style.is_some_and(|style| style.has_notch) {
            let mut color = *plan_border_color;
            color.top = Color::NONE;
            color
        } else {
            *plan_border_color
        };
        if let Some(mut border_color) = border_color
            && *border_color != container_color
        {
            *border_color = container_color;
        }
    }
}

/// Returns the duration of the label transition in seconds.
///
/// Flutter uses `_kTransitionDuration = 167 ms` (`input_decorator.dart:40`)
/// verbatim (no M3 duration token sits at 167 ms). Reduced Motion resolves
/// immediately, which is stricter than the crate-wide `Short2` fade because
/// text-field transitions resolve their end state without a frame delay.
const fn text_field_transition_seconds(reduced_motion: bool) -> f32 {
    if reduced_motion {
        0.0
    } else {
        LABEL_TRANSITION_SECS
    }
}

/// Resolves the unfocused and focused border colours of a text field.
///
/// Mirrors `_InputDecoratorDefaultsM3.activeIndicatorBorder` /
/// `outlineBorder` (`input_decorator.dart:5966-6009`).
///
/// Disabled fields sit on the dimmed `onSurface` tint at both ends, error
/// fields stay on the `error` role (hovered unfocused on `onErrorContainer`),
/// and plain fields travel from the unfocused outline colour to `primary` on
/// focus.
fn text_field_border_endpoints(
    scheme: &Md3ColorScheme,
    state: &Md3TextFieldState,
    disabled: bool,
    hovered: bool,
) -> (Color, Color) {
    if disabled {
        let dimmed = disabled_color(
            scheme,
            if state.effective_border().is_outline() {
                DISABLED_CONTAINER_OPACITY
            } else {
                DISABLED_CONTENT_OPACITY
            },
        );
        return (dimmed, dimmed);
    }
    if state.is_error() {
        let unfocused = if hovered {
            SemanticToken::OnErrorContainer
        } else {
            SemanticToken::Error
        };
        return (scheme.color(unfocused), scheme.color(SemanticToken::Error));
    }
    let unfocused = if hovered {
        SemanticToken::OnSurface
    } else if state.effective_border().is_outline() {
        SemanticToken::Outline
    } else {
        SemanticToken::OnSurfaceVariant
    };
    (
        scheme.color(unfocused),
        scheme.color(SemanticToken::Primary),
    )
}

/// Resolves the hover-layer colour whose linear-space blend over
/// `fill` equals Flutter's sRGB `alphaBlend` of the hover tint.
///
/// Flutter paints `Color.alphaBlend(hover, fill)` in sRGB space
/// (`input_decorator.dart:137`), with the hover alpha tweening
/// linearly from `0` to the hover colour's alpha over 15 ms
/// (`input_decorator.dart:205-232`). Bevy composites the layer over
/// the fill in linear space, where the same alpha of a near-black
/// tint barely darkens a light fill, so the layer alpha that lands
/// on the same painted colour is solved from the two endpoint
/// colours: the least-squares alpha of `hover` over `fill` in linear
/// space whose blend matches the sRGB blend. Without a fill (the
/// field is not filled, or the decoration is off) Flutter's hover
/// colour is transparent (`input_decorator.dart:2137-2142`).
fn hover_layer_color(hover: Color, fill: Option<Color>, progress: f32) -> Color {
    let hover_srgb = hover.to_srgba();
    let alpha = (hover_srgb.alpha * progress.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let Some(fill) = fill.filter(|_| alpha > 0.0) else {
        return Color::Srgba(bevy::color::Srgba::new(
            hover_srgb.red,
            hover_srgb.green,
            hover_srgb.blue,
            0.0,
        ));
    };
    let fill_srgb = fill.to_srgba();
    let desired = Color::Srgba(bevy::color::Srgba::new(
        alpha.mul_add(hover_srgb.red - fill_srgb.red, fill_srgb.red),
        alpha.mul_add(hover_srgb.green - fill_srgb.green, fill_srgb.green),
        alpha.mul_add(hover_srgb.blue - fill_srgb.blue, fill_srgb.blue),
        1.0,
    ))
    .to_linear();
    let hover_linear = hover.to_linear();
    let fill_linear = fill.to_linear();
    let mut numerator = 0.0_f32;
    let mut denominator = 0.0_f32;
    for (hover_c, fill_c, desired_c) in [
        (hover_linear.red, fill_linear.red, desired.red),
        (hover_linear.green, fill_linear.green, desired.green),
        (hover_linear.blue, fill_linear.blue, desired.blue),
    ] {
        let delta = hover_c - fill_c;
        numerator = delta.mul_add(desired_c - fill_c, numerator);
        denominator = delta.mul_add(delta, denominator);
    }
    let layer_alpha = if denominator > f32::EPSILON {
        (numerator / denominator).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Color::Srgba(bevy::color::Srgba::new(
        hover_srgb.red,
        hover_srgb.green,
        hover_srgb.blue,
        layer_alpha,
    ))
}

/// Mixes two colours in the sRGB space Flutter's `Color.lerp` uses
/// (`ui/painting.dart`): the encoded channels interpolate directly, so
/// a mid-transition border sits darker than a linear-space mix of the
/// same endpoints (measured against the recorded reference at 100 ms:
/// the hovered `onSurface` to `primary` border reads `(92, 78, 129)`
/// in Flutter, where a linear mix at the same progress gives
/// `(95, 80, 135)`).
fn mix_color(from: Color, to: Color, factor: f32) -> Color {
    bevy_ui_foundation::numeric::lerp_srgba(from, to, factor.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::mix_color;
    use bevy::color::Color;

    #[test]
    fn mix_color_lerps_in_srgb_like_flutter() {
        // `onSurface` (30, 27, 35) to `primary` (101, 85, 143) at the
        // 100 ms eased focus progress of the recorded reference.
        let from = Color::srgb(30.0 / 255.0, 27.0 / 255.0, 35.0 / 255.0);
        let to = Color::srgb(101.0 / 255.0, 85.0 / 255.0, 143.0 / 255.0);
        let mixed = mix_color(from, to, 0.876).to_srgba();
        assert!(
            mixed.red.mul_add(255.0, -92.0).abs() < 1.5,
            "red {}",
            mixed.red * 255.0
        );
        assert!(
            mixed.green.mul_add(255.0, -78.0).abs() < 1.5,
            "green {}",
            mixed.green * 255.0
        );
        assert!(
            mixed.blue.mul_add(255.0, -129.0).abs() < 1.5,
            "blue {}",
            mixed.blue * 255.0
        );
        // Endpoints stay exact.
        assert_eq!(mix_color(from, to, 0.0).to_srgba(), from.to_srgba());
        assert_eq!(mix_color(from, to, 1.0).to_srgba(), to.to_srgba());
    }
}

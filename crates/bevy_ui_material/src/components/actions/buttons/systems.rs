//! Frame systems of the action family: hover-elevation and outlined-focus
//! sync, the toggle-button `Changed` repaints, the extended-FAB and FAB-menu
//! repaints, and the lazy registration tying them together.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::app::PostUpdate;
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{Changed, Has, Or, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::ecs::world::World;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::platform::collections::HashMap;
use bevy::prelude::{BorderColor, Color, UiRect, Val};
use bevy::time::Time;
use bevy::ui::BoxShadow;

use crate::components::actions::fab::Fab;
use crate::components::actions::fab_menu::{FabMenu, Md3FabMenuState};
use crate::components::communication::{Md3TooltipContent, Md3TooltipState};
use crate::core::a11y::{Md3FocusRingPolicy, sync_tab_stop};
use crate::core::assets::Md3IconId;
use crate::core::interaction::{Md3InteractionState, Md3MouseCursor};
use crate::core::states::Md3Disabled;
use crate::effects::ripple::Md3ElevationTransition;
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::scheme_cache::{SchemeMemo, ThemeFingerprint};
use crate::foundations::theme::{Md3SchemeCache, Md3Theme, resolve_scheme};
use crate::foundations::theme_geometry_sync::{Md3ThemeGeometryBinding, Md3ThemeGeometryHints};
use crate::foundations::theme_scope::{ScopedThemeQueries, ThemeScope};
use crate::foundations::typography::{ThemeTypography, TypographySyncContext};

use super::common::{
    CommonButton, ToggleButtonVisuals, apply_toggle_button_visuals, sync_disabled_markers,
};
use super::content_sync::{
    sync_common_button_content, sync_fab_icon_content, sync_icon_button_content,
};
use super::extended_fab_sync::sync_extended_fab_system;
use super::icon_button::{IconButton, Md3ActionTooltipText, attach_action_tooltip};
use super::live_layout::{common_live_layout, icon_live_layout};
use super::palette::{
    PaletteFrom, apply_action_palette, apply_action_ripple, apply_state_layer_tokens,
    apply_style_live_state, style_container_override,
};
use super::surface::{Md3ActionPaintedSurface, Md3EnableFeedback, refresh_action_icon_glyph};
use super::types::{Md3ButtonVariant, Md3HoverElevation};

/// Whether a transitional theme was just published/cleared or is
/// still blending (WP-26-11/MAT-03): while true, button repaints run
/// per frame against the blended theme instead of snapping to the
/// installed target.
pub(super) fn transitional_dirty(scoped: &ScopedThemeQueries<'_, '_>) -> bool {
    scoped
        .transitional
        .as_ref()
        .is_some_and(|theme| theme.is_active() || theme.is_changed())
}

/// Whether `entity` sits at or below a [`ThemeScope`] changed this
/// frame (WP-26-11/MAT-02): scope edits re-resolve the subtree's
/// button paint in the same frame, like the foundational syncs.
pub(super) fn ancestor_scope_changed(
    mut entity: Entity,
    changed_scopes: &Query<Entity, Changed<ThemeScope>>,
    parents: &Query<&ChildOf>,
) -> bool {
    loop {
        if changed_scopes.contains(entity) {
            return true;
        }
        let Ok(parent) = parents.get(entity) else {
            return false;
        };
        entity = parent.parent();
    }
}

/// Advances the explicit hover elevation of flat-by-default contained
/// surfaces.
///
/// Flutter raises filled and tonal buttons from `0` to `1` dp on hover
/// (`filled_button.dart` › `_FilledButtonDefaultsM3.elevation`,
/// `_FilledTonalButtonDefaultsM3.elevation`). `Md3BaseElevation` never
/// raises a level-0 surface, so those variants carry [`Md3HoverElevation`]
/// instead and this system interpolates their shadow over
/// [`HOVER_ELEVATION_TRANSITION_SECS`](crate::effects::HOVER_ELEVATION_TRANSITION_SECS).
pub fn sync_action_hover_elevations_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    mut commands: Commands,
    // The elevation level and its shadow paint on the painted inner
    // surface (resolved through `Md3ActionPaintedSurface`); the hover
    // binding and the transition stay on the root.
    mut elevations: Query<&mut ThemeElevation>,
    mut shadows: Query<&mut BoxShadow>,
    mut surfaces: Query<
        (
            Entity,
            &Md3HoverElevation,
            Option<&Md3ActionPaintedSurface>,
            Option<&Md3InteractionState>,
            Option<&mut Md3ElevationTransition>,
            Has<Md3Disabled>,
        ),
        // Iteration gate (writes were already guarded): idle surfaces are
        // only visited when their interaction/binding changed or a
        // transition is running. Spawn counts as changed (interaction
        // state and binding are added together), so the initial paint is
        // never skipped.
        Or<(
            Changed<Md3InteractionState>,
            Changed<Md3HoverElevation>,
            With<Md3ElevationTransition>,
        )>,
    >,
) {
    let delta = time.map_or(0.0, |time| time.delta_secs());

    for (entity, hover, painted, interaction, transition, has_disabled) in &mut surfaces {
        // WP-26-11/MAT-02+MAT-03: reduced motion and the shadow
        // scheme follow the effective theme (scope > transitional >
        // global) per entity.
        let effective_theme = scoped_theme.effective_cow(entity, theme.as_deref());
        let reduced_motion = effective_theme
            .as_ref()
            .is_some_and(|theme| theme.reduced_motion);
        let elevation_entity = painted.map_or(entity, |marker| marker.painted);
        let Ok(mut elevation) = elevations.get_mut(elevation_entity) else {
            continue;
        };
        let disabled = has_disabled || interaction.is_some_and(|state| state.disabled);
        let hovered = interaction.is_some_and(|state| state.hovered);
        let pressed = interaction.is_some_and(|state| state.pressed);
        let desired = ThemeElevation::new(hover.target(hovered, pressed, disabled));
        let previous = *elevation;
        let mut paint_dp = None;

        if let Some(mut transition) = transition {
            if previous != desired {
                *elevation = desired;
                if reduced_motion {
                    transition.retarget(desired.dp(), desired.dp(), 0.0);
                    paint_dp = Some(desired.dp());
                } else {
                    let from_dp = if transition.is_active() {
                        transition.current_dp()
                    } else {
                        previous.dp()
                    };
                    transition.retarget(
                        from_dp,
                        desired.dp(),
                        crate::effects::HOVER_ELEVATION_TRANSITION_SECS,
                    );
                    paint_dp = Some(transition.advance(delta));
                }
            } else if transition.is_active() {
                if reduced_motion {
                    transition.retarget(desired.dp(), desired.dp(), 0.0);
                    paint_dp = Some(desired.dp());
                } else {
                    paint_dp = Some(transition.advance(delta));
                }
            }
        } else if previous != desired {
            *elevation = desired;
            if reduced_motion {
                paint_dp = Some(desired.dp());
            } else {
                let mut started = Md3ElevationTransition::new(
                    previous.dp(),
                    desired.dp(),
                    crate::effects::HOVER_ELEVATION_TRANSITION_SECS,
                );
                paint_dp = Some(started.advance(delta));
                commands.entity(entity).insert(started);
            }
        }

        if let Some(dp) = paint_dp
            && let Some(theme) = effective_theme.as_deref()
        {
            let scheme = resolve_scheme(theme, scheme_cache.as_deref_mut());
            let expected =
                ElevationLevel::box_shadow_at_dp(dp, scheme.color(SemanticToken::Shadow));
            if let Ok(mut shadow) = shadows.get_mut(elevation_entity) {
                if *shadow != expected {
                    *shadow = expected;
                }
            } else {
                commands.entity(elevation_entity).insert(expected);
            }
        }
    }
}

/// Marker resource that makes the action sync registration idempotent.
///
/// Shared by both registration paths (`Md3ActionsPlugin` in
/// `actions/mod.rs` and the lazy spawn-time fallback below): whichever
/// path registers the sync systems sets this marker, and the other path
/// stands down, so the systems can never run twice in one frame.
#[derive(Resource, Debug, Default)]
pub(crate) struct Md3ActionSyncRegistered;

/// Queues the one-time registration of the action `Changed` sync systems.
///
/// Activation observers repaint immediately; these systems additionally
/// repaint when host code mutates a spec component directly
/// (`CommonButton::toggle_state`, `Fab::disabled`/`icon`,
/// `ExtendedFab::expanded`, `Md3FabMenuState::open`, segmented selection,
/// split-button menu state),
/// mirroring the slider/menu/picker `Changed` syncs in the selection
/// runtime. Queued from [`super::surface::spawn_action_parts`] (and the
/// segmented spawn), so exactly one marker resource guards registration.
pub(crate) fn ensure_action_sync_runtime(commands: &mut Commands) {
    commands.queue(|world: &mut World| {
        if world.contains_resource::<Md3ActionSyncRegistered>() {
            return;
        }
        // Only mark the runtime as registered once `PostUpdate` accepted
        // the systems; a failed scope leaves the marker unset so the next
        // spawn retries instead of losing the syncs for the app's life.
        match world.try_schedule_scope(PostUpdate, |_world, schedule| {
            schedule.add_systems((
                sync_common_button_system,
                sync_icon_button_system,
                super::style_live::sync_button_style_state_system,
                sync_fab_system,
                sync_extended_fab_system,
                sync_fab_menu_system,
                crate::components::actions::fab_menu::sync_fab_menu_labels_system,
                crate::components::actions::groups::sync_segmented_button_system,
                crate::components::actions::groups::sync_split_button_system,
                crate::components::actions::groups::sync_toggle_buttons_system,
            ));
        }) {
            Ok(()) => world.insert_resource(Md3ActionSyncRegistered),
            Err(error) => bevy::log::warn!(
                "bevy_ui_material: failed to register action sync systems in PostUpdate: {error}"
            ),
        }
    });
}

/// Mirrors a runtime `tooltip` spec mutation onto the painted bubble.
///
/// The bubble text entity is stored on the root by
/// [`attach_action_tooltip`] ([`Md3ActionTooltipText`]): a changed text
/// repaints that entity and the [`Md3TooltipState`] content, a tooltip
/// first set after spawn attaches its bubble now, and clearing the spec
/// text empties both and hides the tooltip.
pub(super) fn sync_action_tooltip_text(
    visuals: &mut ToggleButtonVisuals,
    commands: &mut Commands,
    theme: &Md3Theme,
    entity: Entity,
    tooltip: Option<&String>,
    texts: &Query<&Md3ActionTooltipText>,
    states: &mut Query<&mut Md3TooltipState>,
) {
    let marker = texts.get(entity).ok().copied();
    match tooltip {
        Some(text) => {
            if let Some(marker) = marker {
                if let Ok((mut body, _icon, _font)) = visuals.contents.get_mut(marker.0) {
                    body.0.clone_from(text);
                }
                if let Ok(mut state) = states.get_mut(entity) {
                    state.content = Md3TooltipContent::Plain { text: text.clone() };
                }
            } else {
                attach_action_tooltip(commands, entity, text, theme);
            }
        }
        None => {
            if let Some(marker) = marker {
                if let Ok((mut body, _icon, _font)) = visuals.contents.get_mut(marker.0) {
                    body.0.clear();
                }
                if let Ok(mut state) = states.get_mut(entity) {
                    state.content = Md3TooltipContent::Plain {
                        text: String::new(),
                    };
                    state.hide();
                }
            }
        }
    }
}

/// Repaints common buttons whose [`CommonButton`] spec was mutated directly.
///
/// Observer writes land here too; [`apply_toggle_button_visuals`] is
/// idempotent and event-free, so the double application is harmless (the
/// blend simply restarts from the colours already on screen).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive repaint of live layout, palette, content typography, and tooltip from one spec/theme pass"
)]
pub(crate) fn sync_common_button_system(
    mut visuals: ToggleButtonVisuals,
    // Unfiltered `Ref` query (WP-26-11/MAT-02+MAT-03): the repaint
    // also runs while a transitional theme blends or an ancestor
    // scope changed, not only on spec writes — the in-loop gate
    // below keeps idle frames write-free.
    mut buttons: Query<(Entity, Ref<CommonButton>, &mut Md3InteractionState)>,
    changed_scopes: Query<Entity, Changed<ThemeScope>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    texts: Query<&Md3ActionTooltipText>,
    mut tooltip_states: Query<&mut Md3TooltipState>,
    mut bindings: Query<&mut Md3ThemeGeometryBinding>,
    mut geometry_hints: Query<&mut Md3ThemeGeometryHints>,
    mut typography_sync: TypographySyncContext<'_, '_>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let trans_dirty = transitional_dirty(&scoped_theme);
    let theme_dirty = theme.as_ref().is_some_and(DetectChanges::is_changed);
    for (entity, spec, mut interaction) in &mut buttons {
        if !spec.is_changed()
            && !trans_dirty
            && !theme_dirty
            && !ancestor_scope_changed(entity, &changed_scopes, &scoped_theme.parents)
        {
            continue;
        }
        let spec_added = spec.is_added();
        let Some(effective_theme) = scoped_theme.effective_cow(entity, theme.as_deref()) else {
            continue;
        };
        let theme: &Md3Theme = &effective_theme;
        let selected = spec.toggle_state.is_selected();
        // The spec field is authoritative: the marker is a derived mirror
        // this sync writes, so deriving from it would deadlock re-enabling
        // (`disabled=false` would still see the marker it just removed).
        let disabled = spec.disabled;
        if interaction.selected != selected {
            interaction.selected = selected;
        }
        if interaction.disabled != disabled {
            interaction.disabled = disabled;
        }
        let live_state = *interaction;
        let colors = spec.colors();
        let hover_elevation = visuals.hovers.get(entity).ok().copied();
        let painted = visuals.painted_of(entity);
        let layout = common_live_layout(&spec, &spec.style, theme);
        if !spec_added {
            if let Ok(mut node) = visuals.nodes.get_mut(painted) {
                node.width = layout.node_width.map_or(Val::Auto, Val::Px);
                node.height = layout.node_height.map_or(Val::Auto, Val::Px);
                node.min_width = Val::Px(layout.node_min_width);
                node.min_height = Val::Px(layout.node_min_height);
                node.max_width = layout.node_max_width.map_or(Val::Auto, Val::Px);
                node.max_height = layout.node_max_height.map_or(Val::Auto, Val::Px);
                node.padding = UiRect::new(
                    Val::Px(layout.padding_dp[0]),
                    Val::Px(layout.padding_dp[2]),
                    Val::Px(layout.padding_dp[1]),
                    Val::Px(layout.padding_dp[3]),
                );
                node.column_gap = Val::Px(layout.content_gap_dp);
            }
            if let Ok(mut binding) = bindings.get_mut(entity) {
                binding.base_min_width_dp = layout.base_min_width_dp;
                binding.base_min_height_dp = layout.base_min_height_dp;
                binding.base_padding_dp = layout.base_padding_dp;
                binding.max_width_dp = layout.max_width_dp;
                binding.max_height_dp = layout.max_height_dp;
                binding.density_override = spec.style.visual_density;
                binding.tap_target_size = layout.tap_target_override;
            }
            if let Ok(mut hints) = geometry_hints.get_mut(entity) {
                hints.fixed_width_dp = layout.fixed_width_dp;
                hints.fixed_height_dp = layout.fixed_height_dp;
            }
            if let Some(cursor) = spec.style.mouse_cursor {
                commands
                    .entity(entity)
                    .insert(Md3MouseCursor::from_property(cursor));
            }
            if typography_sync
                .typographies
                .get(entity)
                .ok()
                .is_none_or(|typography| typography.0 != layout.label_token)
            {
                commands
                    .entity(entity)
                    .insert(ThemeTypography::new(layout.label_token));
            }
        }
        // Style per-state colours on the live state (WP-24-6/B01); the
        // disabled branch of the repaint ignores both in favour of
        // the disabled palette derived from the same style.
        let container_color = style_container_override(
            theme,
            &spec.style,
            live_state,
            colors,
            spec.container_color
                .or_else(|| spec.style.background_for(live_state)),
        );
        let content_color = spec
            .content_color
            .or_else(|| spec.style.foreground_for(live_state));
        apply_toggle_button_visuals(
            &mut visuals,
            &mut commands,
            theme,
            entity,
            selected,
            disabled,
            colors,
            colors,
            container_color,
            content_color,
            spec.style.icon_color,
            &spec.style,
            spec.child,
            hover_elevation,
            true,
        );
        apply_style_live_state(&mut commands, painted, &spec.style, live_state);
        if let Ok(mut a11y) = visuals.a11ys.get_mut(entity) {
            a11y.label = spec.a11y_meta().label;
        }
        sync_common_button_content(
            &mut visuals,
            &mut commands,
            theme,
            entity,
            &spec,
            &layout,
            colors,
            disabled,
            !spec_added,
            &mut typography_sync,
            &scoped_theme.parents,
        );
        sync_action_tooltip_text(
            &mut visuals,
            &mut commands,
            theme,
            entity,
            spec.tooltip.as_ref(),
            &texts,
            &mut tooltip_states,
        );
    }
}

/// Repaints icon buttons whose [`IconButton`] spec was mutated directly.
/// See [`sync_common_button_system`] for the contract.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive repaint of live padding/cursor token, palette, content glyph, and tooltip from one spec/theme pass"
)]
pub(crate) fn sync_icon_button_system(
    mut visuals: ToggleButtonVisuals,
    // Unfiltered `Ref` query, gated in-loop like
    // `sync_common_button_system` (WP-26-11/MAT-02+MAT-03).
    mut buttons: Query<(Entity, Ref<IconButton>, &mut Md3InteractionState)>,
    changed_scopes: Query<Entity, Changed<ThemeScope>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    texts: Query<&Md3ActionTooltipText>,
    mut tooltip_states: Query<&mut Md3TooltipState>,
    mut bindings: Query<&mut Md3ThemeGeometryBinding>,
    typography_sync: TypographySyncContext<'_, '_>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let trans_dirty = transitional_dirty(&scoped_theme);
    let theme_dirty = theme.as_ref().is_some_and(DetectChanges::is_changed);
    for (entity, spec, mut interaction) in &mut buttons {
        if !spec.is_changed()
            && !trans_dirty
            && !theme_dirty
            && !ancestor_scope_changed(entity, &changed_scopes, &scoped_theme.parents)
        {
            continue;
        }
        let spec_added = spec.is_added();
        let Some(effective_theme) = scoped_theme.effective_cow(entity, theme.as_deref()) else {
            continue;
        };
        let theme: &Md3Theme = &effective_theme;
        let selected = spec.toggle_state.is_selected();
        // Spec-authoritative like `sync_common_button_system`.
        let disabled = spec.disabled;
        if interaction.selected != selected {
            interaction.selected = selected;
        }
        if interaction.disabled != disabled {
            interaction.disabled = disabled;
        }
        let live_state = *interaction;
        let colors = spec.colors();
        let painted = visuals.painted_of(entity);
        let layout = icon_live_layout(&spec, &spec.style, theme);
        if !spec_added {
            if let Ok(mut node) = visuals.nodes.get_mut(painted) {
                node.padding = UiRect::new(
                    Val::Px(layout.padding_dp[0]),
                    Val::Px(layout.padding_dp[2]),
                    Val::Px(layout.padding_dp[1]),
                    Val::Px(layout.padding_dp[3]),
                );
            }
            if let Ok(mut binding) = bindings.get_mut(entity) {
                binding.base_padding_dp = layout.padding_dp;
                binding.density_override = spec.style.visual_density;
            }
            if let Some(cursor) = spec.style.mouse_cursor {
                commands
                    .entity(entity)
                    .insert(Md3MouseCursor::from_property(cursor));
            }
            if typography_sync
                .typographies
                .get(entity)
                .ok()
                .is_none_or(|typography| typography.0 != layout.label_token)
            {
                commands
                    .entity(entity)
                    .insert(ThemeTypography::new(layout.label_token));
            }
        }
        let container_color = style_container_override(
            theme,
            &spec.style,
            live_state,
            colors,
            spec.style.background_for(live_state),
        );
        let content_color = spec.color.or_else(|| spec.style.foreground_for(live_state));
        apply_toggle_button_visuals(
            &mut visuals,
            &mut commands,
            theme,
            entity,
            selected,
            disabled,
            colors,
            colors,
            container_color,
            content_color,
            spec.color.or(spec.style.icon_color),
            &spec.style,
            spec.child,
            None,
            false,
        );
        apply_style_live_state(&mut commands, painted, &spec.style, live_state);
        if let Ok(mut a11y) = visuals.a11ys.get_mut(entity) {
            a11y.label = spec.a11y_meta().label;
        }
        sync_icon_button_content(
            &mut visuals,
            &mut commands,
            theme,
            entity,
            &spec,
            &layout,
            colors,
            disabled,
            !spec_added,
        );
        sync_action_tooltip_text(
            &mut visuals,
            &mut commands,
            theme,
            entity,
            spec.tooltip.as_ref(),
            &texts,
            &mut tooltip_states,
        );
    }
}

/// Returns the content children of an action root in spawn order: the
/// children of its painted inner surface (label/icon live there since
/// the footprint split), not the root's own children.
pub(super) fn action_children(
    visuals: &ToggleButtonVisuals<'_, '_>,
    entity: Entity,
) -> Vec<Entity> {
    let painted = visuals.painted_of(entity);
    visuals
        .children
        .get(painted)
        .ok()
        .map_or_else(Vec::new, |children| children.iter().copied().collect())
}

/// Finds the built-in icon child (the one carrying [`Md3ButtonIcon`]).
///
/// [`Md3ButtonIcon`]: crate::core::assets::Md3ButtonIcon
pub(super) fn icon_child_of(
    visuals: &ToggleButtonVisuals<'_, '_>,
    children: &[Entity],
) -> Option<Entity> {
    children
        .iter()
        .copied()
        .find(|child| visuals.icons.get(*child).is_ok())
}

/// Refreshes an existing glyph child in place via
/// [`refresh_action_icon_glyph`], the same swap the `selectedIcon` toggle
/// observer performs on activation.
pub(super) fn refresh_existing_glyph(
    visuals: &mut ToggleButtonVisuals<'_, '_>,
    icon_child: Entity,
    icon: &Md3IconId,
    filled: bool,
) {
    if let Ok((mut text, marker, mut font)) = visuals.contents.get_mut(icon_child)
        && let Some(mut marker) = marker
    {
        refresh_action_icon_glyph(&mut marker, &mut text, font.as_deref_mut(), icon, filled);
    }
}

/// Repaints standard FABs whose [`Fab`] spec was mutated directly.
///
/// Mirrors [`sync_extended_fab_system`]: the disabled markers, tab stop,
/// and accessibility state follow `spec.disabled`; the icon glyph follows
/// `spec.icon`; explicit `background_color`/`foreground_color` and the
/// elevation overrides (`elevation`, `hover_elevation`,
/// `pressed_elevation`, `focused_elevation`, `disabled_elevation`)
/// repaint through [`apply_action_palette`] with the usual 200 ms blend,
/// and the elevation binding is rewritten from the spec
/// ([`Fab::base_elevation`]) so every per-state level resolves through
/// the one precedence — an explicit hover level never drops the pressed
/// or focused level (re-audit A05). A disabled FAB keeps painting its
/// enabled colours (Flutter parity, see [`Fab::colors`]). Excluded, by
/// design: geometry mutations (size/diameter/corner radius — the
/// live-layout sync owns those).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive FAB sync of palette, elevation, icon content/size, fade tints, and cursor from one spec/theme pass"
)]
pub(crate) fn sync_fab_system(
    mut visuals: ToggleButtonVisuals,
    // Unfiltered `Ref` query, gated in-loop like
    // `sync_common_button_system` (WP-26-11/MAT-02+MAT-03).
    mut fabs: Query<(Entity, Ref<Fab>, &mut Md3InteractionState)>,
    changed_scopes: Query<Entity, Changed<ThemeScope>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    texts: Query<&Md3ActionTooltipText>,
    mut tooltip_states: Query<&mut Md3TooltipState>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let trans_dirty = transitional_dirty(&scoped_theme);
    let theme_dirty = theme.as_ref().is_some_and(DetectChanges::is_changed);
    for (entity, spec, mut interaction) in &mut fabs {
        if !spec.is_changed()
            && !trans_dirty
            && !theme_dirty
            && !ancestor_scope_changed(entity, &changed_scopes, &scoped_theme.parents)
        {
            continue;
        }
        let Some(effective_theme) = scoped_theme.effective_cow(entity, theme.as_deref()) else {
            continue;
        };
        let theme: &Md3Theme = &effective_theme;
        // Spec-authoritative like the common/icon syncs (the marker is a
        // derived mirror; deriving from it would deadlock re-enabling).
        let disabled = spec.disabled;
        interaction.disabled = disabled;
        interaction.selected = false;
        sync_disabled_markers(
            &mut commands,
            entity,
            disabled,
            visuals.tabs.contains(entity),
        );
        if let Ok(mut a11y) = visuals.a11ys.get_mut(entity) {
            a11y.disabled = disabled;
            a11y.selected = false;
            a11y.toggled = None;
            a11y.label = spec.a11y_meta().label;
        }

        sync_action_tooltip_text(
            &mut visuals,
            &mut commands,
            theme,
            entity,
            spec.tooltip.as_ref(),
            &texts,
            &mut tooltip_states,
        );

        let colors = spec.colors();
        let painted = visuals.painted_of(entity);
        let scheme = theme.color_scheme();
        sync_feedback_gate(&mut commands, entity, spec.enable_feedback);
        sync_fab_icon_content(&mut visuals, &mut commands, theme, entity, &spec, colors);
        let from = PaletteFrom::capture(
            entity,
            painted,
            &visuals.palettes,
            &visuals.backgrounds,
            &visuals.borders,
            &visuals.texts,
            &visuals.elevations,
            spec.background_color.unwrap_or_else(|| {
                scheme.color(colors.container.unwrap_or(SemanticToken::Surface))
            }),
            spec.foreground_color
                .unwrap_or_else(|| scheme.color(colors.content)),
            Color::NONE,
            colors.elevation.dp(),
        );
        apply_action_palette(
            &mut commands,
            entity,
            painted,
            theme,
            colors,
            spec.background_color,
            None,
            spec.foreground_color,
            None,
            spec.child,
            visuals.children.get(painted).ok(),
            &visuals.icons,
            None,
            visuals.bases.get(entity).ok().copied(),
            from,
            None,
        );
        // Rewrite the elevation binding from the spec (every per-state
        // level), dropping any stale hover-channel binding a host or an
        // older spawn left behind, so the repaint matches spawn exactly.
        commands
            .entity(entity)
            .insert(spec.base_elevation())
            .remove::<Md3HoverElevation>();
        if let Some(cursor) = spec.mouse_cursor {
            commands
                .entity(entity)
                .insert(Md3MouseCursor::from_property(cursor));
        }
        if let Ok(mut ripple) = visuals.ripples.get_mut(entity) {
            apply_action_ripple(&mut ripple, colors, spec.background_color);
        }
        // Per-state overlay colours repaint with the rest of the FAB
        // palette: the spec's hover/focus/splash colours land on both
        // the fade and the stack (the token helper preserves them on
        // other repaint paths).
        let mut fade = visuals.fades.get_mut(entity).ok();
        if let Some(fade) = fade.as_deref_mut() {
            fade.hover_tint = spec.hover_color;
            fade.pressed_tint = spec.splash_color;
            fade.focus_tint = spec.focus_color;
        }
        let mut stacked = visuals.stackeds.get_mut(entity).ok();
        if let Some(stacked) = stacked.as_deref_mut() {
            stacked.hover_tint = spec.hover_color;
            stacked.focus_tint = spec.focus_color;
            // The FAB pressed highlight stays the plain theme grey; the
            // spec's `splashColor` paints only the disc (see `Fab::spawn`).
            stacked.pressed_plain_highlight = true;
            stacked.splash_token = Some(SemanticToken::OnPrimaryContainer);
            stacked.splash_tint = spec.splash_color;
        }
        apply_state_layer_tokens(fade.as_deref_mut(), stacked.as_deref_mut(), colors, 1.0);
    }
}

/// Restamps an action root's feedback gate (`Md3EnableFeedback`) from the
/// resolved `enableFeedback` slot: `Some(enabled)` installs the gate,
/// `None` removes it (absent means enabled, Flutter's default).
pub(super) fn sync_feedback_gate(
    commands: &mut Commands,
    entity: Entity,
    enable_feedback: Option<bool>,
) {
    if let Some(enabled) = enable_feedback {
        commands.entity(entity).insert(Md3EnableFeedback(enabled));
    } else {
        commands.entity(entity).remove::<Md3EnableFeedback>();
    }
}

/// Synchronises every FAB-menu child's tab stop with the open state.
///
/// Hidden children (the trigger while open, the close button and actions
/// while closed) are never tab stops; a disabled menu blocks every child.
pub(crate) fn sync_fab_menu_tab_stops(
    trigger: Entity,
    close: Option<Entity>,
    actions: &[Entity],
    open: bool,
    disabled: bool,
    commands: &mut Commands,
) {
    sync_tab_stop(commands, trigger, !open && !disabled, false);
    if let Some(close) = close {
        sync_tab_stop(commands, close, open && !disabled, false);
    }
    for action in actions {
        sync_tab_stop(commands, *action, open && !disabled, false);
    }
}

/// Applies the open state to a FAB menu's trigger, close button, and actions:
/// layout display plus tab stops. Shared by the FAB-menu observers and
/// [`sync_fab_menu_system`].
///
/// Hidden members leave layout entirely (`Display::None`, re-audit B03):
/// `Visibility::Hidden` would keep reserving their slot (and gaps) in the
/// menu column, so a closed menu would still stand 260 dp tall around
/// invisible actions.
pub(crate) fn apply_fab_menu_open_state(
    menu: &FabMenu,
    open: bool,
    nodes: &mut Query<&mut bevy::prelude::Node>,
    tabs: &Query<(), With<TabIndex>>,
    commands: &mut Commands,
) {
    if let Ok(mut trigger) = nodes.get_mut(menu.trigger) {
        trigger.display = if open {
            bevy::ui::Display::None
        } else {
            bevy::ui::Display::Flex
        };
    }
    if let Some(close) = menu.close
        && let Ok(mut close_node) = nodes.get_mut(close)
    {
        close_node.display = if open {
            bevy::ui::Display::Flex
        } else {
            bevy::ui::Display::None
        };
    }
    for action in &menu.actions {
        if let Ok(mut action_node) = nodes.get_mut(*action) {
            action_node.display = if open {
                bevy::ui::Display::Flex
            } else {
                bevy::ui::Display::None
            };
        }
    }
    sync_tab_stop(
        commands,
        menu.trigger,
        !open && !menu.disabled,
        tabs.contains(menu.trigger),
    );
    if let Some(close) = menu.close {
        sync_tab_stop(
            commands,
            close,
            open && !menu.disabled,
            tabs.contains(close),
        );
    }
    for action in &menu.actions {
        sync_tab_stop(
            commands,
            *action,
            open && !menu.disabled,
            tabs.contains(*action),
        );
    }
}

/// Repaints FAB menus whose [`Md3FabMenuState`] was mutated directly.
pub(crate) fn sync_fab_menu_system(
    changed: Query<(Entity, &FabMenu, &Md3FabMenuState), Changed<Md3FabMenuState>>,
    mut nodes: Query<&mut bevy::prelude::Node>,
    tabs: Query<(), With<TabIndex>>,
    mut commands: Commands,
) {
    let pending: Vec<(FabMenu, bool)> = changed
        .iter()
        .map(|(_, menu, state)| (menu.clone(), state.open))
        .collect();
    for (menu, open) in pending {
        apply_fab_menu_open_state(&menu, open, &mut nodes, &tabs, &mut commands);
    }
}

/// Input snapshot of one outlined-border paint (#250).
///
/// The effective-theme source, the focused flag (after the
/// pointer-focus policy), the painted entity, and the border
/// currently on it. An unchanged snapshot skips the scheme
/// resolution entirely; any change (theme/scope edit, focus flip,
/// repaint) repaints.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlinedBorderFingerprint {
    pub(crate) theme: ThemeFingerprint,
    pub(crate) focused: bool,
    pub(crate) painted_entity: Entity,
    pub(crate) border: Option<BorderColor>,
}

/// Switches an outlined common button's 1 dp side to `primary` while it has
/// the keyboard focus.
///
/// Flutter's `_OutlinedButtonDefaultsM3.side` resolves
/// `BorderSide(color: primary)` for `WidgetState.focused` and `outline`
/// otherwise (`outlined_button.dart`). Disabled surfaces keep the 12 %
/// `onSurface` tint that was written directly at spawn time.
pub fn sync_outlined_button_focus_borders_system(
    theme: Res<Md3Theme>,
    mut scheme_cache: Option<ResMut<Md3SchemeCache>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    // Unfiltered on purpose: the focus flip lands in
    // `sync_focus_interaction_state_system` (another plugin's `Update`
    // chain, unordered against this system) and is written only on the
    // transition, so a `Changed` filter can miss it for good when this
    // system runs first in that frame. The fingerprint below re-reads
    // the state and the painted border every frame instead, so a flip
    // is picked up on the next frame at the latest, while unchanged
    // buttons resolve no scheme (#250).
    // The border paints on the painted inner surface, resolved through
    // `Md3ActionPaintedSurface` (falling back to the root).
    mut buttons: Query<(
        Entity,
        &CommonButton,
        &Md3InteractionState,
        Option<&Md3ActionPaintedSurface>,
    )>,
    mut borders: Query<&mut BorderColor>,
    policy: Option<Res<Md3FocusRingPolicy>>,
    mut border_fingerprints: Local<HashMap<Entity, OutlinedBorderFingerprint>>,
) {
    // Flutter's buttons do not take the focus on a click.
    let pointer_focus = policy.is_some_and(|policy| policy.pointer_focus);
    // One scheme resolution per distinct theme per pass (#250).
    let mut scheme_memo = SchemeMemo::new();
    for (entity, spec, state, painted) in &mut buttons {
        if spec.disabled
            || state.disabled
            || spec.variant != Md3ButtonVariant::Outlined
            // An explicit style side colour wins over the variant side
            // resolver in every state (`button_style_button.dart:442-456`
            // resolution priority; regression B15). WP-31/BTN-02: the
            // per-state `side` property counts as explicit too (the
            // live style sync owns its repaint).
            || spec.style.side_color.is_some()
            || spec.style.side.is_some()
            // A selected outlined toggle drops its outline entirely.
            || spec.toggle_state.is_selected()
        {
            continue;
        }
        let painted_entity = painted.map_or(entity, |marker| marker.painted);
        let focused = state.focused && !pointer_focus;
        let fingerprint = OutlinedBorderFingerprint {
            theme: ThemeFingerprint::sample(entity, &scoped_theme, Some(&theme)),
            focused,
            painted_entity,
            border: borders.get(painted_entity).ok().copied(),
        };
        if border_fingerprints.get(&entity) == Some(&fingerprint) {
            continue;
        }
        // WP-26-11/MAT-02+MAT-03: the side colour follows the
        // effective theme per entity (scope > transitional >
        // global) instead of snapping to the target mid-blend.
        let Some(effective_theme) = scoped_theme.effective_cow(entity, Some(&theme)) else {
            continue;
        };
        let scheme = scheme_memo.scheme(&effective_theme, scheme_cache.as_deref_mut());
        let expected = if focused {
            scheme.color(SemanticToken::Primary)
        } else {
            scheme.color(SemanticToken::Outline)
        };
        let mut stored = fingerprint;
        if let Ok(mut border) = borders.get_mut(painted_entity)
            && (border.top != expected
                || border.right != expected
                || border.bottom != expected
                || border.left != expected)
        {
            *border = BorderColor::all(expected);
            stored.border = Some(BorderColor::all(expected));
        }
        border_fingerprints.insert(entity, stored);
    }
    // Drop snapshots of despawned buttons so the map stays bounded
    // by the live button count.
    border_fingerprints.retain(|&entity, _| buttons.get(entity).is_ok());
}

#[cfg(test)]
mod tests {
    use super::sync_outlined_button_focus_borders_system;
    use crate::components::actions::buttons::common::CommonButton;
    use crate::components::actions::buttons::types::Md3ButtonVariant;
    use crate::core::interaction::Md3InteractionState;
    use crate::foundations::color::SemanticToken;
    use crate::foundations::theme::{Md3SchemeCache, Md3Theme};
    use crate::foundations::theme_scope::ThemeScope;
    use bevy::app::{App, Update};
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::prelude::{BorderColor, Color, Entity, MinimalPlugins};

    fn outlined_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(Md3Theme::default());
        app.init_resource::<Md3SchemeCache>();
        app.add_systems(Update, sync_outlined_button_focus_borders_system);
        app
    }

    fn builds(app: &App) -> u64 {
        app.world()
            .resource::<Md3SchemeCache>()
            .key_builds_for_test()
    }

    fn prime(app: &mut App) {
        app.update();
        app.update();
    }

    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture border must exist; failure is a test failure"
    )]
    fn border_top(app: &App, entity: Entity) -> Color {
        app.world().get::<BorderColor>(entity).expect("border").top
    }

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "unit-test fixture entities must exist; failure is a test failure"
    )]
    #[allow(
        clippy::too_many_lines,
        reason = "one phase per border input, kept sequential so each phase starts from the idle state the previous one re-established"
    )]
    fn outlined_focus_borders_skip_idle_resolution_and_track_each_input() {
        // #250: an unchanged outlined button resolves no scheme;
        // focus flips, theme/scope changes, pointer-focus policy,
        // external repaints and explicit style sides all take the
        // original path.
        let mut app = outlined_app();
        let mut spec = CommonButton::new("Focus");
        spec.variant = Md3ButtonVariant::Outlined;
        let button = app
            .world_mut()
            .spawn((
                spec,
                Md3InteractionState::default(),
                BorderColor::all(Color::BLACK),
            ))
            .id();
        prime(&mut app);
        let outline = Md3Theme::default()
            .color_scheme()
            .color(SemanticToken::Outline);
        assert_eq!(border_top(&app, button), outline);

        let before = builds(&app);
        app.update();
        app.update();
        assert_eq!(
            builds(&app),
            before,
            "an unchanged outlined button must not resolve a scheme"
        );

        // Focus flip -> primary.
        app.world_mut()
            .get_mut::<Md3InteractionState>(button)
            .expect("interaction state")
            .focused = true;
        prime(&mut app);
        let primary = Md3Theme::default()
            .color_scheme()
            .color(SemanticToken::Primary);
        assert_eq!(border_top(&app, button), primary);
        let before = builds(&app);
        app.update();
        assert_eq!(builds(&app), before, "focused idle border resolves none");

        // Pointer-focus policy -> back to outline.
        app.insert_resource(crate::core::a11y::Md3FocusRingPolicy {
            pointer_focus: true,
        });
        prime(&mut app);
        assert_eq!(
            border_top(&app, button),
            outline,
            "pointer-acquired focus keeps the outline"
        );

        // Theme replacement while focused (policy off again).
        app.insert_resource(crate::core::a11y::Md3FocusRingPolicy {
            pointer_focus: false,
        });
        let new_primary = Color::srgb(0.05, 0.55, 0.25);
        app.insert_resource(
            Md3Theme::default().with_color_override(SemanticToken::Primary, new_primary),
        );
        prime(&mut app);
        assert_eq!(
            border_top(&app, button),
            new_primary,
            "a theme change repaints the focused border"
        );
        let before = builds(&app);
        app.update();
        assert_eq!(builds(&app), before);

        // ThemeScope insert / mutate.
        let scope_root = app.world_mut().spawn_empty().id();
        app.world_mut()
            .entity_mut(button)
            .insert(ChildOf(scope_root));
        let scoped_primary = Color::srgb(0.60, 0.05, 0.05);
        app.world_mut()
            .entity_mut(scope_root)
            .insert(ThemeScope::new(
                Md3Theme::default().with_color_override(SemanticToken::Primary, scoped_primary),
            ));
        prime(&mut app);
        assert_eq!(
            border_top(&app, button),
            scoped_primary,
            "entering a scope repaints with the scoped primary"
        );
        let rescoped_primary = Color::srgb(0.05, 0.05, 0.60);
        app.world_mut()
            .get_mut::<ThemeScope>(scope_root)
            .expect("scope")
            .set_theme(
                Md3Theme::default().with_color_override(SemanticToken::Primary, rescoped_primary),
            );
        prime(&mut app);
        assert_eq!(border_top(&app, button), rescoped_primary);
        app.world_mut()
            .entity_mut(scope_root)
            .remove::<ThemeScope>();
        prime(&mut app);
        assert_eq!(
            border_top(&app, button),
            new_primary,
            "leaving the scope restores the global primary"
        );

        // External repaint of the border is corrected again.
        *app.world_mut()
            .get_mut::<BorderColor>(button)
            .expect("border") = BorderColor::all(Color::srgb(1.0, 0.0, 1.0));
        prime(&mut app);
        assert_eq!(border_top(&app, button), new_primary);

        // An explicit style side colour keeps winning: the system
        // leaves the border untouched (and resolves nothing).
        app.world_mut()
            .get_mut::<CommonButton>(button)
            .expect("button spec")
            .style
            .side_color = Some(Color::srgb(1.0, 0.0, 1.0));
        *app.world_mut()
            .get_mut::<BorderColor>(button)
            .expect("border") = BorderColor::all(Color::srgb(1.0, 0.0, 1.0));
        let before = builds(&app);
        prime(&mut app);
        assert_eq!(border_top(&app, button), Color::srgb(1.0, 0.0, 1.0));
        assert_eq!(builds(&app), before);
    }
}

//! Extended-FAB runtime sync (WP-28-1/B26, WP-29-1/B18+B28+B29).
//!
//! `sync_extended_fab_system` mirrors `sync_fab_system` for the extended
//! family: the unfiltered `Ref<ExtendedFab>` query re-applies disabled
//! markers, palette/tokens, tooltip, icon/label content, typography/gap/
//! icon-size, fade tints, feedback gate, elevation binding, and the theme
//! geometry binding on any spec mutation, scope change, or transitional
//! theme update.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::Changed;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::prelude::{Color, Node, UiRect, Val};
use bevy::text::{FontSize, LetterSpacing};

use crate::components::actions::fab::ExtendedFab;
use crate::components::actions::fab_theme::{
    Md3ExtendedFabThemeGeometry, extended_fab_geometry_binding, extended_fab_height_dp,
    extended_fab_min_width_dp, extended_fab_padding_dp, restamp_extended_fab_geometry_binding,
};
use crate::components::communication::Md3TooltipState;
use crate::core::a11y::{Md3A11yMeta, Md3A11yToggled};
use crate::core::interaction::{Md3InteractionState, Md3MouseCursor};
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3FabSizeConstraints;
use crate::foundations::theme::Md3Theme;
use crate::foundations::theme_geometry_sync::Md3ThemeGeometryBinding;
use crate::foundations::theme_scope::{ScopedThemeQueries, ThemeScope};
use crate::foundations::typography::{ThemeTypography, TypographySyncContext};

use super::common::{ToggleButtonVisuals, sync_disabled_markers};
use super::icon_button::Md3ActionTooltipText;
use super::palette::{
    PaletteFrom, apply_action_palette, apply_action_ripple, apply_state_layer_tokens,
};
use super::surface::{ActionColors, spawn_action_icon};
use super::systems::{
    action_children, ancestor_scope_changed, icon_child_of, refresh_existing_glyph,
    sync_action_tooltip_text, sync_feedback_gate, transitional_dirty,
};
use super::types::Md3HoverElevation;

/// Resolves the extended FAB's painted icon edge length from the widget
/// override and tier fallback.
fn resolved_extended_icon_size(spec: &ExtendedFab) -> f32 {
    spec.icon_size_dp
        .filter(|size| size.is_finite() && *size >= 0.0)
        .unwrap_or_else(|| spec.size.icon_size_dp())
}

/// Repaints one extended FAB for its current expanded state.
///
/// Shared by the activation observer in `fab.rs` and
/// [`sync_extended_fab_system`]; never emits events. `painted` is the
/// painted inner surface (resolved from the root through
/// `Md3ActionPaintedSurface` by the callers): width, height, and padding
/// describe the painted box, while the outer footprint root keeps its
/// tap-target minima. The label is removed from layout with
/// `Display::None` while collapsed (re-audit B03): `Visibility::Hidden`
/// would keep occupying the centred row (label plus gap), leaving the
/// icon off-centre in the collapsed 56 dp square — Flutter only builds
/// label and spacing when extended (`floating_action_button.dart:564-576`).
pub(crate) fn apply_extended_fab_state(
    entity: Entity,
    fab: &ExtendedFab,
    painted: Entity,
    nodes: &mut Query<&mut Node>,
    a11ys: &mut Query<&mut Md3A11yMeta>,
    direction: crate::foundations::theme::LayoutDirection,
    geometry: Option<&Md3ExtendedFabThemeGeometry>,
) {
    let expanded = fab.expanded;
    let constraints = geometry
        .and_then(|geometry| geometry.size_constraints)
        .map(Md3FabSizeConstraints::sanitised);
    let height = extended_fab_height_dp(fab.size, constraints.as_ref());
    let min_width = extended_fab_min_width_dp(height, constraints.as_ref());
    let padding = extended_fab_padding_dp(
        expanded,
        fab.icon.is_some(),
        fab.size,
        direction,
        geometry.and_then(|geometry| geometry.padding),
    );
    if let Ok(mut node) = nodes.get_mut(painted) {
        node.height = Val::Px(height);
        node.min_height = Val::Px(height);
        node.min_width = Val::Px(min_width);
        node.max_width = constraints
            .as_ref()
            .and_then(|constraints| constraints.max_width_dp)
            .map_or(Val::Auto, Val::Px);
        node.max_height = constraints
            .as_ref()
            .and_then(|constraints| constraints.max_height_dp)
            .map_or(Val::Auto, Val::Px);
        node.width = if expanded {
            Val::Auto
        } else {
            Val::Px(min_width)
        };
        node.flex_direction = if direction.is_rtl() {
            bevy::prelude::FlexDirection::RowReverse
        } else {
            bevy::prelude::FlexDirection::Row
        };
        node.padding = if expanded {
            UiRect::new(
                Val::Px(padding[0]),
                Val::Px(padding[2]),
                Val::Px(padding[1]),
                Val::Px(padding[3]),
            )
        } else {
            UiRect::ZERO
        };
    }
    if let Ok(mut label) = nodes.get_mut(fab.label_entity) {
        label.display = if expanded {
            bevy::ui::Display::Flex
        } else {
            bevy::ui::Display::None
        };
    }
    if let Ok(mut a11y) = a11ys.get_mut(entity) {
        // Only collapsible extended FABs expose toggle semantics.
        a11y.selected = fab.collapsible && expanded;
        a11y.toggled = fab.collapsible.then_some(if expanded {
            Md3A11yToggled::True
        } else {
            Md3A11yToggled::False
        });
        a11y.disabled = fab.disabled;
    }
}

/// Mirrors an extended FAB's label text, icon glyph, typography token,
/// label/icon font sizes, and content gap onto its built-in children
/// (WP-29-1/B28). Custom `child` subtrees are host-owned and skipped.
#[allow(
    clippy::too_many_arguments,
    reason = "cohesive content/typography sync: visuals, commands, theme, entity, spec, colours, geometry, and typography query"
)]
fn sync_extended_fab_content(
    visuals: &mut ToggleButtonVisuals<'_, '_>,
    commands: &mut Commands<'_, '_>,
    theme: &Md3Theme,
    entity: Entity,
    spec: &ExtendedFab,
    colors: ActionColors,
    geometry: Option<&Md3ExtendedFabThemeGeometry>,
    typography_sync: &mut TypographySyncContext<'_, '_>,
    parents: &Query<&ChildOf>,
) {
    if spec.child.is_some() {
        return;
    }
    let label_token = geometry.map_or_else(
        || spec.size.label_token(),
        |geometry| geometry.resolved_label_token(spec.size),
    );
    if typography_sync
        .typographies
        .get(entity)
        .ok()
        .is_none_or(|typography| typography.0 != label_token)
    {
        commands
            .entity(entity)
            .insert(ThemeTypography::new(label_token));
    }
    let painted = visuals.painted_of(entity);
    let content_gap_dp = geometry.map_or(8.0, |geometry| geometry.content_gap_dp);
    if let Ok(mut node) = visuals.nodes.get_mut(painted)
        && node.column_gap != Val::Px(content_gap_dp)
    {
        node.column_gap = Val::Px(content_gap_dp);
    }
    if let Ok((mut text, _marker, font)) = visuals.contents.get_mut(spec.label_entity) {
        if text.0.as_str() != spec.label.as_str() {
            text.0.clone_from(&spec.label);
        }
        if let Some(mut font) = font {
            // WP-30-1/B31: resolve the label through the shared typography
            // resolver in the same frame instead of writing a simplified
            // token size/weight that clobbers media-query scaling, clamps,
            // localized text themes, and ancestor patches until the next
            // `Update` typography pass.
            let label_token_now = typography_sync
                .typographies
                .get(spec.label_entity)
                .ok()
                .map_or(label_token, |binding| binding.0);
            let mut spacing = visuals.spacings.get_mut(spec.label_entity).ok();
            let mut line_height = visuals.line_heights.get_mut(spec.label_entity).ok();
            let mut spacing_fallback = LetterSpacing::default();
            let spacing_ref = spacing.as_deref_mut().unwrap_or(&mut spacing_fallback);
            typography_sync.apply_to_text(
                spec.label_entity,
                theme,
                Some(label_token_now),
                parents,
                &mut font,
                spacing_ref,
                line_height.as_deref_mut(),
                commands,
            );
        }
    }
    let children = action_children(visuals, entity);
    let icon_child = icon_child_of(visuals, &children);
    let icon_size_dp = resolved_extended_icon_size(spec);
    match (&spec.icon, icon_child) {
        (Some(icon), Some(icon_child)) => {
            refresh_existing_glyph(visuals, icon_child, icon, false);
            if let Ok((_text, _marker, Some(mut font))) = visuals.contents.get_mut(icon_child)
                && font.font_size != FontSize::Px(icon_size_dp)
            {
                font.font_size = FontSize::Px(icon_size_dp);
            }
            if let Ok(mut node) = visuals.nodes.get_mut(icon_child) {
                if node.width != Val::Px(icon_size_dp) {
                    node.width = Val::Px(icon_size_dp);
                }
                if node.height != Val::Px(icon_size_dp) {
                    node.height = Val::Px(icon_size_dp);
                }
            }
        }
        (Some(icon), None) => {
            let scheme = theme.color_scheme();
            let inserted = spawn_action_icon(
                commands,
                &scheme,
                colors,
                false,
                scheme.color(colors.content),
                spec.foreground_color,
                None,
                icon.clone(),
                icon_size_dp,
                false,
            );
            commands.entity(painted).insert_children(0, &[inserted]);
        }
        (None, Some(icon_child)) => {
            commands.entity(icon_child).despawn();
        }
        (None, None) => {}
    }
}

/// Repaints extended FABs whose [`ExtendedFab`] spec was mutated directly
/// (or whose effective theme/scope changed), mirroring
/// [`sync_fab_system`](super::systems::sync_fab_system).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive sync of palette, tooltip, geometry, typography, and content"
)]
pub(crate) fn sync_extended_fab_system(
    mut visuals: ToggleButtonVisuals,
    mut fabs: Query<(
        Entity,
        Ref<ExtendedFab>,
        &mut Md3InteractionState,
        Option<&Md3ThemeGeometryBinding>,
    )>,
    changed_scopes: Query<Entity, Changed<ThemeScope>>,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    theme_geometries: Query<&Md3ExtendedFabThemeGeometry>,
    texts: Query<&Md3ActionTooltipText>,
    mut tooltip_states: Query<&mut Md3TooltipState>,
    mut typography_sync: TypographySyncContext<'_, '_>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let trans_dirty = transitional_dirty(&scoped_theme);
    let theme_dirty = theme.as_ref().is_some_and(DetectChanges::is_changed);
    for (entity, spec, mut interaction, previous_binding) in &mut fabs {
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
        let disabled = spec.disabled;
        let selected = spec.collapsible && spec.expanded;
        if interaction.disabled != disabled {
            interaction.disabled = disabled;
        }
        if interaction.selected != selected {
            interaction.selected = selected;
        }
        sync_disabled_markers(
            &mut commands,
            entity,
            disabled,
            visuals.tabs.contains(entity),
        );
        if let Ok(mut a11y) = visuals.a11ys.get_mut(entity) {
            a11y.label = Some(spec.label.clone());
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
        let geometry = theme_geometries.get(entity).ok().copied();
        let painted = visuals.painted_of(entity);
        apply_extended_fab_state(
            entity,
            &spec,
            painted,
            &mut visuals.nodes,
            &mut visuals.a11ys,
            theme.direction,
            geometry.as_ref(),
        );
        let binding = restamp_extended_fab_geometry_binding(
            extended_fab_geometry_binding(&spec, geometry.as_ref(), theme)
                .with_painted_entity(painted),
            previous_binding,
        );
        commands
            .entity(entity)
            .insert((spec.base_elevation(), binding))
            .remove::<Md3HoverElevation>();
        if let Some(cursor) = spec.mouse_cursor {
            commands
                .entity(entity)
                .insert(Md3MouseCursor::from_property(cursor));
        }
        sync_feedback_gate(&mut commands, entity, spec.enable_feedback);

        let colors = spec.resolved_colors();
        let scheme = theme.color_scheme();
        if let Ok(mut ripple) = visuals.ripples.get_mut(entity) {
            apply_action_ripple(&mut ripple, colors, spec.background_color);
        }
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
        {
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
                // The FAB pressed highlight stays the plain theme grey;
                // the spec's `splashColor` paints only the disc (see
                // `Md3Fab::spawn`).
                stacked.pressed_plain_highlight = true;
                stacked.splash_token = Some(SemanticToken::OnPrimaryContainer);
                stacked.splash_tint = spec.splash_color;
            }
            apply_state_layer_tokens(fade.as_deref_mut(), stacked.as_deref_mut(), colors, 1.0);
        }
        sync_extended_fab_content(
            &mut visuals,
            &mut commands,
            theme,
            entity,
            &spec,
            colors,
            geometry.as_ref(),
            &mut typography_sync,
            &scoped_theme.parents,
        );
    }
}

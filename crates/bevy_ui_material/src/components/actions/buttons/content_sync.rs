//! Runtime content, typography, and icon sizing sync for action buttons
//! (WP-30-1/B18 + B31).

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and feed the sibling button sync systems"
)]

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Query};
use bevy::prelude::Val;
use bevy::text::{FontSize, LetterSpacing};

use crate::components::actions::fab::Fab;
use crate::foundations::theme::Md3Theme;
use crate::foundations::typography::TypographySyncContext;

use super::common::{CommonButton, ToggleButtonVisuals};
use super::icon_button::IconButton;
use super::live_layout::{CommonLiveLayout, IconLiveLayout};
use super::palette::disabled_action_colors;
use super::surface::{ActionColors, spawn_action_icon, spawn_action_label};
use super::systems::{action_children, icon_child_of, refresh_existing_glyph};
use super::types::Md3IconAlignment;

/// Finds the built-in label child: a direct child carrying `Text` without
/// the icon marker (tooltip holders carry neither).
fn label_child_of(visuals: &ToggleButtonVisuals<'_, '_>, children: &[Entity]) -> Option<Entity> {
    children
        .iter()
        .copied()
        .find(|child| visuals.icons.get(*child).is_err() && visuals.contents.get(*child).is_ok())
}

/// Updates an existing icon child's glyph edge length and matching node box.
fn apply_icon_size(visuals: &mut ToggleButtonVisuals<'_, '_>, icon_child: Entity, size_dp: f32) {
    if let Ok((_text, _marker, Some(mut font))) = visuals.contents.get_mut(icon_child) {
        let desired = FontSize::Px(size_dp);
        if font.font_size != desired {
            font.font_size = desired;
        }
    }
    if let Ok(mut node) = visuals.nodes.get_mut(icon_child) {
        let desired = Val::Px(size_dp);
        if node.width != desired {
            node.width = desired;
        }
        if node.height != desired {
            node.height = desired;
        }
    }
}

/// Mirrors a common button's label/icon spec onto its built-in children and
/// refreshes live typography/gap/alignment (WP-30-1/B18).
///
/// Existing label text, label typography, and icon glyphs/sizes follow
/// `spec`; a newly set label/icon is inserted at the index its (physical,
/// RTL-aware) alignment dictates and a cleared one is despawned.
///
/// Existing label/icon pairs swap order when the effective direction or
/// alignment changes. Custom `child` subtrees are host-owned and skipped
/// entirely.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "cohesive content/typography sync: visuals, commands, theme, entity, spec, layout, colours, disabled, typography context, and hierarchy query"
)]
pub(super) fn sync_common_button_content(
    visuals: &mut ToggleButtonVisuals<'_, '_>,
    commands: &mut Commands,
    theme: &Md3Theme,
    entity: Entity,
    spec: &CommonButton,
    layout: &CommonLiveLayout,
    colors: ActionColors,
    disabled: bool,
    live_layout: bool,
    typography_sync: &mut TypographySyncContext<'_, '_>,
    parents: &Query<&ChildOf>,
) {
    if spec.child.is_some() {
        return;
    }
    let painted = visuals.painted_of(entity);
    let children = action_children(visuals, entity);
    let label_child = label_child_of(visuals, &children);
    let icon_child = icon_child_of(visuals, &children);

    if let (Some(label_child), Some(label)) = (label_child, &spec.label)
        && let Ok((mut text, _marker, _font)) = visuals.contents.get_mut(label_child)
        && text.0.as_str() != label.as_str()
    {
        text.0.clone_from(label);
    }
    if live_layout && let Some(label_child) = label_child {
        let label_token_now = typography_sync
            .typographies
            .get(label_child)
            .ok()
            .map_or(layout.label_token, |binding| binding.0);
        let mut spacing = visuals.spacings.get_mut(label_child).ok();
        let mut line_height = visuals.line_heights.get_mut(label_child).ok();
        let mut spacing_fallback = LetterSpacing::default();
        let spacing_ref = spacing.as_deref_mut().unwrap_or(&mut spacing_fallback);
        if let Ok((_text, _marker, Some(mut font))) = visuals.contents.get_mut(label_child) {
            typography_sync.apply_to_text(
                label_child,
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
    if let (Some(icon_child), Some(icon)) = (icon_child, &spec.icon) {
        refresh_existing_glyph(visuals, icon_child, icon, false);
        if live_layout {
            apply_icon_size(visuals, icon_child, layout.icon_size_dp);
        }
    }

    // Queue removals before insertions so the virtual child list below
    // matches the hierarchy the insertion commands will execute against.
    let mut virtual_children = Vec::with_capacity(children.len());
    for child in &children {
        let removed = (Some(*child) == label_child && spec.label.is_none())
            || (Some(*child) == icon_child && spec.icon.is_none());
        if removed {
            commands.entity(*child).despawn();
        } else {
            virtual_children.push(*child);
        }
    }

    let scheme = theme.color_scheme();
    let disabled_colors = disabled_action_colors(theme, colors, &spec.style);
    let content_color = if disabled { None } else { spec.content_color };
    // Spawn flips the logical alignment in RTL; mirror that derivation.
    // WP-31/BTN-01: a default-`Start` spec counts as unset, so the
    // style's `iconAlignment` governs when the spec holds the default.
    let effective_alignment = if spec.icon_alignment == Md3IconAlignment::Start {
        spec.style.icon_alignment.unwrap_or(spec.icon_alignment)
    } else {
        spec.icon_alignment
    };
    let icon_first = match (theme.direction.is_rtl(), effective_alignment) {
        (false, Md3IconAlignment::Start) | (true, Md3IconAlignment::End) => true,
        (false, Md3IconAlignment::End) | (true, Md3IconAlignment::Start) => false,
    };

    let inserted_icon = if icon_child.is_none()
        && let Some(icon) = &spec.icon
    {
        let inserted = spawn_action_icon(
            commands,
            &scheme,
            colors,
            disabled,
            disabled_colors.content,
            content_color,
            spec.style.icon_color,
            icon.clone(),
            layout.icon_size_dp,
            false,
        );
        let label_at =
            label_child.and_then(|label| virtual_children.iter().position(|child| *child == label));
        let index = if icon_first {
            label_at.unwrap_or(0)
        } else {
            label_at.map_or(virtual_children.len(), |position| position + 1)
        };
        commands.entity(painted).insert_children(index, &[inserted]);
        virtual_children.insert(index, inserted);
        Some(inserted)
    } else {
        None
    };
    if label_child.is_none()
        && let Some(label) = &spec.label
    {
        let inserted = spawn_action_label(
            commands,
            theme,
            colors,
            disabled,
            disabled_colors.content,
            content_color,
            label.clone(),
            layout.label_token,
        );
        let icon_probe = icon_child.or(inserted_icon);
        let icon_at =
            icon_probe.and_then(|icon| virtual_children.iter().position(|child| *child == icon));
        let index = if icon_first {
            icon_at.map_or(0, |position| position + 1)
        } else {
            icon_at.unwrap_or(0)
        };
        commands.entity(painted).insert_children(index, &[inserted]);
        virtual_children.insert(index, inserted);
    }
    // Existing label/icon pairs swap order when the direction or alignment
    // flips (newly inserted children were already placed correctly above).
    if let (Some(label), Some(icon)) = (label_child, icon_child)
        && let Some(first) = virtual_children.first().copied()
    {
        let desired_first = if icon_first { icon } else { label };
        if first != desired_first {
            commands
                .entity(painted)
                .insert_children(0, &[desired_first]);
        }
    }
}

/// Mirrors an icon button's effective glyph, glyph size, and padding onto
/// its icon child (WP-30-1/B18).
///
/// The shown glyph is [`IconButton::effective_icon`] with the filled
/// `selected_icon` design ([`IconButton::shows_filled_selected_icon`]),
/// refreshed through the same helper the activation observer uses, so a
/// programmatic `icon`/`selected_icon`/size/style mutation repaints
/// exactly like a tap.
///
/// A missing glyph (custom child removed at runtime) is inserted as the
/// only built-in child; custom `child` subtrees are host-owned and
/// skipped.
pub(super) fn sync_icon_button_content(
    visuals: &mut ToggleButtonVisuals<'_, '_>,
    commands: &mut Commands,
    theme: &Md3Theme,
    entity: Entity,
    spec: &IconButton,
    layout: &IconLiveLayout,
    colors: ActionColors,
    disabled: bool,
    live_layout: bool,
) {
    if spec.child.is_some() {
        return;
    }
    let children = action_children(visuals, entity);
    if let Some(icon_child) = icon_child_of(visuals, &children) {
        refresh_existing_glyph(
            visuals,
            icon_child,
            spec.effective_icon(),
            spec.shows_filled_selected_icon(),
        );
        if live_layout {
            apply_icon_size(visuals, icon_child, layout.icon_size_dp);
        }
        return;
    }
    let scheme = theme.color_scheme();
    let disabled_colors = disabled_action_colors(theme, colors, &spec.style);
    let inserted = spawn_action_icon(
        commands,
        &scheme,
        colors,
        disabled,
        disabled_colors.content,
        if disabled { None } else { spec.color },
        spec.color.or(spec.style.icon_color),
        spec.effective_icon().clone(),
        layout.icon_size_dp,
        spec.shows_filled_selected_icon(),
    );
    let painted = visuals.painted_of(entity);
    commands.entity(painted).insert_children(0, &[inserted]);
}

/// Resolves a standard FAB's painted icon edge length from the widget
/// override and tier fallback (mirrors `Fab` spawn).
fn resolved_fab_icon_size(spec: &Fab) -> f32 {
    spec.icon_size_dp
        .filter(|size| size.is_finite() && *size >= 0.0)
        .unwrap_or_else(|| spec.size.icon_size_dp())
}

/// Mirrors a standard FAB's icon glyph and icon size onto its icon child
/// (a disabled FAB keeps painting its enabled colours, so no disabled tint
/// here).
pub(super) fn sync_fab_icon_content(
    visuals: &mut ToggleButtonVisuals<'_, '_>,
    commands: &mut Commands,
    theme: &Md3Theme,
    entity: Entity,
    spec: &Fab,
    colors: ActionColors,
) {
    if spec.child.is_some() {
        return;
    }
    let icon_size_dp = resolved_fab_icon_size(spec);
    let children = action_children(visuals, entity);
    if let Some(icon_child) = icon_child_of(visuals, &children) {
        refresh_existing_glyph(visuals, icon_child, &spec.icon, false);
        apply_icon_size(visuals, icon_child, icon_size_dp);
        return;
    }
    let scheme = theme.color_scheme();
    let inserted = spawn_action_icon(
        commands,
        &scheme,
        colors,
        false,
        scheme.color(colors.content),
        spec.foreground_color,
        None,
        spec.icon.clone(),
        icon_size_dp,
        false,
    );
    let painted = visuals.painted_of(entity);
    commands.entity(painted).insert_children(0, &[inserted]);
}

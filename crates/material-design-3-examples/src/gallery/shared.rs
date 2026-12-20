//! Shared caption and heading helpers for the gallery sections.
//!
//! The section modules previously carried divergent copies of these helpers
//! (different font sizes and different spawn targets). They are unified here;
//! call sites pass the size (and, for headings, weight/colour/margin) they
//! used before so the rendered output is unchanged.

use bevy::ecs::hierarchy::ChildSpawnerCommands;

use super::*;

/// Small caption above or below one variant preview, spawned under
/// `parent` via `Commands`.
///
/// `size_sp` is the caption font size in scaled sp: the actions section
/// historically used 12 sp, every other section 11 sp.
pub(super) fn spawn_caption(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    text: &str,
    size_sp: f32,
) -> Entity {
    let scheme = theme.color_scheme();
    commands
        .spawn((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(size_sp)),
                ..default()
            },
            TextColor(scheme.on_surface_variant),
            ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
            ChildOf(parent),
        ))
        .id()
}

/// [`spawn_caption`] under a [`ChildSpawnerCommands`] parent (the
/// `with_children` closures used by the navigation and text-input sections).
pub(super) fn spawn_caption_child(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    text: &str,
    size_sp: f32,
) {
    let scheme = theme.color_scheme();
    parent.spawn((
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(size_sp)),
            ..default()
        },
        TextColor(scheme.on_surface_variant),
        ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
    ));
}

/// Section sub-heading separating widget groups inside a section body.
///
/// Unifies the communication section's 14 sp / weight-500 /
/// `OnSurfaceVariant` subheadings (16 px top margin) and the containment
/// section's 16 sp / `OnSurface` group headings (8 px top margin); pass
/// those values at the call sites to keep the previous rendering.
pub(super) fn spawn_heading(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    text: &str,
    size_sp: f32,
    weight: Option<u16>,
    token: SemanticToken,
    margin_top_px: f32,
) -> Entity {
    let scheme = theme.color_scheme();
    let mut cmd = commands.spawn((
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(size_sp)),
            ..default()
        },
        TextColor(scheme.color(token)),
        ThemeTextColor::new(token),
        Node {
            margin: UiRect::new(Val::ZERO, Val::ZERO, Val::Px(margin_top_px), Val::ZERO),
            ..default()
        },
        ChildOf(parent),
    ));
    if let Some(weight) = weight {
        cmd.insert(GalleryTextWeight(weight));
    }
    cmd.id()
}

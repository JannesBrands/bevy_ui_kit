//! Live per-state `Md3ButtonStyle` resolution (WP-28-1/B01).
//!
//! The colour channels of [`Md3ButtonStyle`]'s state properties
//! (`foreground_color`, `background_color`, `shadow_color`,
//! `surface_tint_color`) resolve against the live
//! [`Md3InteractionState`] on every hover/press/focus change, without
//! waiting for a spec mutation. Padding, text style, and icon size are
//! refreshed by the spec/theme syncs (WP-30-1/B18) using the style's
//! spawn-state slots; they are not re-resolved per transient interaction
//! state here.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Changed, With};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::prelude::{BackgroundColor, BorderColor, Color, TextColor};
use bevy::ui::{UiRect, Val};

use crate::core::interaction::Md3InteractionState;
use crate::foundations::button_style::Md3ButtonStyle;
use crate::foundations::theme::{
    Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeIconColor, ThemeTextColor,
};
use crate::foundations::theme_scope::ScopedThemeQueries;

use super::common::{CommonButton, ToggleButtonVisuals};
use super::icon_button::IconButton;
use super::palette::{
    PaletteFrom, apply_action_ripple, apply_style_live_state, style_container_override,
};
use super::surface::{ActionColors, Md3ButtonIcon};

/// Whether `style` carries any state-property colour channel whose
/// transient slots need live resolution.
const fn has_live_color_property(style: &Md3ButtonStyle) -> bool {
    style.foreground_color.is_some()
        || style.background_color.is_some()
        || style.shadow_color.is_some()
        || style.surface_tint_color.is_some()
        // WP-31/BTN-02: the per-state side repaints live too.
        || style.side.is_some()
}

/// Paints the root and painted-surface children content colours (with the
/// glyph-only `icon_color` override on icon children).
fn paint_live_content_colors(
    commands: &mut Commands<'_, '_>,
    entity: Entity,
    colors: ActionColors,
    content_color: Option<Color>,
    icon_color: Option<Color>,
    seed_content: Color,
    skip: Option<Entity>,
    children: Option<&Children>,
    icons: &Query<(), With<Md3ButtonIcon>>,
) {
    {
        let mut root = commands.entity(entity);
        root.insert(TextColor(seed_content));
        if content_color.is_some() {
            root.remove::<ThemeTextColor>();
        } else {
            root.insert(ThemeTextColor::new(colors.content));
        }
    }
    let Some(children) = children else {
        return;
    };
    for child in children {
        if skip == Some(*child) {
            continue;
        }
        if icons.contains(*child)
            && let Some(icon_color) = icon_color
        {
            commands
                .entity(*child)
                .insert(TextColor(icon_color))
                .remove::<(ThemeTextColor, ThemeIconColor)>();
            continue;
        }
        commands.entity(*child).insert(TextColor(seed_content));
        if content_color.is_some() {
            commands.entity(*child).remove::<ThemeTextColor>();
        } else {
            commands
                .entity(*child)
                .insert(ThemeTextColor::new(colors.content));
        }
        if icons.contains(*child) {
            if content_color.is_some() {
                commands.entity(*child).remove::<ThemeIconColor>();
            } else {
                commands
                    .entity(*child)
                    .insert(ThemeIconColor::new(colors.content));
            }
        }
    }
}

/// Paints the resolved live colour state of one styled button, mirroring
/// the colour channels of `apply_action_palette` without touching the
/// elevation binding (the hover-elevation system owns that channel).
#[allow(
    clippy::too_many_arguments,
    reason = "cohesive live style repaint: entity/painted, resolved style inputs, and shared visuals"
)]
#[allow(
    clippy::too_many_lines,
    reason = "cohesive live style repaint: palette capture, transition seeding, container/content/border/shadow channels"
)]
fn paint_live_style_state(
    commands: &mut Commands<'_, '_>,
    entity: Entity,
    painted: Entity,
    theme: &Md3Theme,
    style: &Md3ButtonStyle,
    state: Md3InteractionState,
    colors: ActionColors,
    container_color: Option<Color>,
    content_color: Option<Color>,
    icon_color: Option<Color>,
    skip: Option<Entity>,
    visuals: &mut ToggleButtonVisuals<'_, '_>,
) {
    let scheme = theme.color_scheme();
    let to_container = container_color.unwrap_or_else(|| {
        colors
            .container
            .map_or(Color::NONE, |token| scheme.color(token))
    });
    let content = content_color.unwrap_or_else(|| scheme.color(colors.content));
    let from = PaletteFrom::capture(
        entity,
        painted,
        &visuals.palettes,
        &visuals.backgrounds,
        &visuals.borders,
        &visuals.texts,
        &visuals.elevations,
        to_container,
        content,
        Color::NONE,
        colors.elevation.dp(),
    );
    let mut transition = crate::effects::state_layer::Md3ActionPaletteTransition::new(
        from.container,
        to_container,
        from.content,
        content,
        colors.elevation.dp(),
        colors.elevation.dp(),
    )
    .with_duration(if theme.reduced_motion {
        0.0
    } else {
        style
            .animation_duration()
            .unwrap_or(crate::effects::ACTION_PALETTE_TRANSITION_SECS)
    });
    let snap = transition.is_settled();
    let seed_container = if snap { to_container } else { from.container };
    let seed_content = if snap { content } else { from.content };
    transition.container_entities = vec![painted];
    let children = visuals.children.get(painted).ok();
    let mut content_entities = vec![entity];
    if let Some(children) = children {
        for child in children {
            let overridden_icon = icon_color.is_some() && visuals.icons.contains(*child);
            if skip != Some(*child) && !overridden_icon {
                content_entities.push(*child);
            }
        }
    }
    transition.content_entities = content_entities;
    if transition.is_active() {
        commands.entity(entity).insert(transition);
    } else {
        // WP-29-1/B27: a snap (zero style duration or reduced motion)
        // clears any still-running older blend so it cannot overwrite the
        // seeded target colours on subsequent frames.
        commands
            .entity(entity)
            .remove::<crate::effects::state_layer::Md3ActionPaletteTransition>();
    }

    if container_color.is_some() {
        commands.entity(painted).remove::<ThemeBackgroundColor>();
        commands
            .entity(painted)
            .insert(BackgroundColor(seed_container));
    } else if let Some(token) = colors.container {
        commands.entity(painted).insert((
            ThemeBackgroundColor::new(token),
            BackgroundColor(seed_container),
        ));
    } else {
        commands.entity(painted).remove::<ThemeBackgroundColor>();
        commands
            .entity(painted)
            .insert(BackgroundColor(seed_container));
    }
    paint_live_content_colors(
        commands,
        entity,
        colors,
        content_color,
        icon_color,
        seed_content,
        skip,
        children,
        &visuals.icons,
    );
    if let Ok(mut ripple) = visuals.ripples.get_mut(entity) {
        apply_action_ripple(&mut ripple, colors, container_color);
    }
    // WP-31/BTN-02: the per-state side follows the live interaction
    // state (direct colour without a token mirror when the property
    // resolves; the variant token border otherwise).
    if style.side.is_some() {
        if let Some(color) = style.side_color_for(state) {
            commands
                .entity(painted)
                .remove::<ThemeBorderColor>()
                .insert(BorderColor::all(color));
        } else if let Some(token) = colors.border {
            commands.entity(painted).insert((
                ThemeBorderColor::new(token),
                BorderColor::all(scheme.color(token)),
            ));
        }
        if let Some(width) = style.side_width_for(state)
            && let Ok(mut node) = visuals.nodes.get_mut(painted)
        {
            node.border = UiRect::all(Val::Px(width));
        }
    }
    apply_style_live_state(commands, painted, style, state);
}

/// Repaints styled common/icon buttons when their live interaction state
/// changes (hover/pressed/focused transient style-property slots).
pub(crate) fn sync_button_style_state_system(
    mut commands: Commands,
    common: Query<(Entity, &CommonButton, &Md3InteractionState), Changed<Md3InteractionState>>,
    icon: Query<(Entity, &IconButton, &Md3InteractionState), Changed<Md3InteractionState>>,
    mut visuals: ToggleButtonVisuals,
    scoped_theme: ScopedThemeQueries<'_, '_>,
    theme: Option<Res<Md3Theme>>,
) {
    for (entity, spec, interaction) in &common {
        if spec.disabled || !has_live_color_property(&spec.style) {
            continue;
        }
        let Some(effective_theme) = scoped_theme.effective_cow(entity, theme.as_deref()) else {
            continue;
        };
        let theme: &Md3Theme = &effective_theme;
        let state = Md3InteractionState {
            disabled: false,
            selected: spec.toggle_state.is_selected(),
            ..*interaction
        };
        let colors = spec.colors();
        let container_color = style_container_override(
            theme,
            &spec.style,
            state,
            colors,
            spec.container_color
                .or_else(|| spec.style.background_for(state)),
        );
        let content_color = spec
            .content_color
            .or_else(|| spec.style.foreground_for(state));
        let painted = visuals.painted_of(entity);
        paint_live_style_state(
            &mut commands,
            entity,
            painted,
            theme,
            &spec.style,
            state,
            colors,
            container_color,
            content_color,
            spec.style.icon_color,
            spec.child,
            &mut visuals,
        );
    }
    for (entity, spec, interaction) in &icon {
        if spec.disabled || !has_live_color_property(&spec.style) {
            continue;
        }
        let Some(effective_theme) = scoped_theme.effective_cow(entity, theme.as_deref()) else {
            continue;
        };
        let theme: &Md3Theme = &effective_theme;
        let state = Md3InteractionState {
            disabled: false,
            selected: spec.toggle_state.is_selected(),
            ..*interaction
        };
        let colors = spec.colors();
        let container_color = style_container_override(
            theme,
            &spec.style,
            state,
            colors,
            spec.style.background_for(state),
        );
        let content_color = spec.color.or_else(|| spec.style.foreground_for(state));
        let icon_color = spec.color.or(spec.style.icon_color);
        let painted = visuals.painted_of(entity);
        paint_live_style_state(
            &mut commands,
            entity,
            painted,
            theme,
            &spec.style,
            state,
            colors,
            container_color,
            content_color,
            icon_color,
            spec.child,
            &mut visuals,
        );
    }
}

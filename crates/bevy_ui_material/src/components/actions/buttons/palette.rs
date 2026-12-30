//! Action palette transitions: capturing the visible palette before a toggle
//! and blending every colour binding (container, border, content, elevation,
//! ripple) to the new selection colours over 200 ms.

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query};
use bevy::prelude::{BackgroundColor, BorderColor, Color, TextColor};

use crate::core::a11y::Md3KeyboardActivated;
use crate::core::interaction::Md3InteractionState;
use crate::effects::highlights::Md3StackedHighlights;
use crate::effects::ripple::Md3RippleState;
use crate::effects::state_layer::{
    ACTION_PALETTE_TRANSITION_SECS, Md3ActionPaletteTransition, Md3BaseElevation, Md3StateLayerFade,
};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use crate::foundations::state_layer::{
    DISABLED_CONTAINER_OPACITY, DISABLED_CONTENT_OPACITY, FOCUS_OPACITY, disabled_color,
};
use crate::foundations::theme::{
    Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeIconColor, ThemeTextColor,
};

use crate::core::assets::Md3ButtonIcon;

use super::style::Md3ButtonStyle;
use super::surface::ActionColors;
use super::types::Md3HoverElevation;

/// Starts a centered ripple for `Enter`/`Space` activation.
///
/// The pointer pipeline seeds the ripple origin from the press position
/// (`on_md3_ripple_pressed`); keyboard activation has no pointer, so it uses
/// Flutter's centre splash origin.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the segmented and toggle button groups through the private buttons facade"
)]
pub(crate) fn on_action_keyboard_activated(
    activated: On<Md3KeyboardActivated>,
    mut ripples: Query<&mut Md3RippleState>,
) {
    if let Ok(mut ripple) = ripples.get_mut(activated.entity) {
        ripple.start_confirmed(bevy::math::Vec2::splat(0.5));
    }
}

/// The palette an action surface currently paints, captured before a toggle
/// so the `200 ms` palette transition can blend from the visible colours
/// (or from an in-flight transition's current blend).
pub(super) struct PaletteFrom {
    pub(super) container: Color,
    pub(super) content: Color,
    pub(super) border: Color,
    pub(super) elevation_dp: f32,
}

impl PaletteFrom {
    /// Reads the from-palette from the live components, preferring an
    /// in-flight [`Md3ActionPaletteTransition`]'s blended colours.
    ///
    /// `entity` is the interaction root (transition and root `TextColor`
    /// live there); `painted` is the inner painted surface carrying the
    /// container background, border, and elevation mirrors (see
    /// `Md3ActionPaintedSurface`).
    #[allow(
        clippy::too_many_arguments,
        reason = "cohesive palette capture: root/painted entities, the five mirror queries, and the four fallbacks"
    )]
    pub(super) fn capture(
        entity: Entity,
        painted: Entity,
        palettes: &Query<&Md3ActionPaletteTransition>,
        backgrounds: &Query<&BackgroundColor>,
        borders: &Query<&BorderColor>,
        texts: &Query<&TextColor>,
        elevations: &Query<&ThemeElevation>,
        fallback_container: Color,
        fallback_content: Color,
        fallback_border: Color,
        fallback_elevation_dp: f32,
    ) -> Self {
        if let Ok(transition) = palettes.get(entity) {
            return Self {
                container: transition.container_color(),
                content: transition.content_color(),
                border: transition.border_color(),
                elevation_dp: transition.elevation_dp(),
            };
        }
        Self {
            container: backgrounds
                .get(painted)
                .ok()
                .map_or(fallback_container, |background| background.0),
            content: texts
                .get(entity)
                .ok()
                .map_or(fallback_content, |text| text.0),
            border: borders
                .get(painted)
                .ok()
                .map_or(fallback_border, |border| border.top),
            elevation_dp: elevations
                .get(painted)
                .ok()
                .map_or(fallback_elevation_dp, |elevation| elevation.dp()),
        }
    }
}

/// Direct colours a disabled action surface paints.
///
/// Resolved exactly like the spawn path in `surface.rs`
/// (`spawn_action_parts`):
///
/// - The container is the style's `disabled_background_color` when set,
///   otherwise the `onSurface` 12 % tint for surfaces that carry a container
///   token.
/// - The content is the style's `disabled_foreground_color` when set,
///   otherwise `onSurface` at 38 % (`filled_button.dart` ›
///   `_FilledButtonDefaultsM3` disabled background/foreground,
///   `icon_button.dart` › `_IconButtonDefaultsM3`).
/// - The border is the style side colour when set, otherwise the same 12 %
///   tint for surfaces that carry a border token.
///
/// `None` container/border means transparent (text buttons, unselected
/// outlined icon toggles).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct DisabledActionColors {
    /// Direct container colour, if the disabled surface paints one.
    pub(super) container: Option<Color>,
    /// Direct content (label/icon) colour.
    pub(super) content: Color,
    /// Direct border colour, if the disabled surface paints one.
    pub(super) border: Option<Color>,
}

/// Derives the disabled direct colours for `colors` under `style`.
///
/// Shared by the common-button and icon-button runtime syncs so a
/// programmatic `disabled = true` mutation repaints exactly the palette a
/// button spawned disabled would have painted.
pub(super) fn disabled_action_colors(
    theme: &Md3Theme,
    colors: ActionColors,
    style: &Md3ButtonStyle,
) -> DisabledActionColors {
    let scheme = theme.color_scheme();
    // The per-state style properties resolve on the disabled state
    // (their disabled slot, then the legacy flat fields — WP-24-6).
    let disabled_state = Md3ButtonStyle::spawn_state(true, false);
    // The default tints re-solve against the scheme surface exactly
    // like the spawn path (`disabled_color` in `surface.rs`), so a
    // runtime disable paints the colour a disabled spawn painted.
    DisabledActionColors {
        container: style.background_for(disabled_state).or_else(|| {
            colors
                .container
                .map(|_| disabled_color(&scheme, DISABLED_CONTAINER_OPACITY))
        }),
        content: style
            .foreground_for(disabled_state)
            .unwrap_or_else(|| disabled_color(&scheme, DISABLED_CONTENT_OPACITY)),
        // WP-31/BTN-02: the per-state side's disabled slot wins over
        // the legacy flat colour inside the resolver.
        border: style.side_color_for(disabled_state).or_else(|| {
            colors
                .border
                .map(|_| disabled_color(&scheme, DISABLED_CONTAINER_OPACITY))
        }),
    }
}

/// Resolves the enabled-state outline colour for a toggle/sync
/// repaint (WP-31/BTN-02): the per-state side at the applied
/// selection, with the legacy flat colour as resolver fallback.
pub(super) const fn style_side_color(style: &Md3ButtonStyle, selected: bool) -> Option<Color> {
    style.side_color_for(Md3ButtonStyle::spawn_state(false, selected))
}

/// Builds the per-state elevation binding from a style's
/// pressed/focused/disabled elevation slots (WP-24-6).
///
/// Returns `None` when none is set (the historical resting+hover binding
/// applies). `hover_fallback` is the level the variant hover channel would
/// have used, so enabling a per-state slot never drops the hover raise.
pub(super) fn button_style_base_elevation(
    style: &Md3ButtonStyle,
    resting: ElevationLevel,
    hover_fallback: Option<ElevationLevel>,
) -> Option<Md3BaseElevation> {
    if style.pressed_elevation.is_none()
        && style.focused_elevation.is_none()
        && style.disabled_elevation.is_none()
    {
        return None;
    }
    let mut base = Md3BaseElevation::new(resting);
    if let Some(hover) = style.hover_elevation.or(hover_fallback) {
        base = base.with_hover_level(hover);
    }
    if let Some(pressed) = style.pressed_elevation {
        base = base.with_pressed_level(pressed);
    }
    if let Some(focused) = style.focused_elevation {
        base = base.with_focused_level(focused);
    }
    if let Some(disabled) = style.disabled_elevation {
        base = base.with_disabled_level(disabled);
    }
    Some(base)
}

/// Rewrites every colour binding of an action after its selection changed.
///
/// Toggling a button must update the painted container, the outline, the
/// label and icon children, the ripple roles, and the elevation together;
/// leaving any of them would leave the surface painting the previous
/// selection's colours.
///
/// `entity` is the interaction root (it keeps the transition, the content
/// `TextColor` ancestor binding, and the elevation bindings); `painted` is
/// the inner surface named by `Md3ActionPaintedSurface`
/// (container/border/`ThemeElevation` mirrors live there), and `children`
/// are the painted surface's children.
///
/// The `Theme*` token mirrors move to the target palette immediately, while
/// the direct resolved colours start from the captured [`PaletteFrom`] and
/// blend over `200 ms` (`Curves.fastOutSlowIn`, Flutter's `Material` rebuild
/// animation) through an [`Md3ActionPaletteTransition`] advanced by the
/// effects runtime. Reduced Motion collapses the transition to a snap.
///
/// A direct `border_color` (disabled tint or style side colour) is painted
/// without a theme token mirror, exactly like the spawn path.
///
/// In the base-elevation branch the resting level follows `colors`, but the
/// per-state levels of the existing binding (`base_elevation`, read by the
/// caller through the toggle visuals' base query) survive the repaint.
/// A toggle or sync must never drop a FAB's pressed/focused/hover levels by
/// rewriting a bare binding (re-audit A05).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive widget visual synchronisation step"
)]
pub(super) fn apply_action_palette(
    commands: &mut Commands<'_, '_>,
    entity: Entity,
    painted: Entity,
    theme: &Md3Theme,
    colors: ActionColors,
    container_color: Option<Color>,
    border_color: Option<Color>,
    content_color: Option<Color>,
    icon_color: Option<Color>,
    skip: Option<Entity>,
    children: Option<&Children>,
    icons: &Query<(), With<Md3ButtonIcon>>,
    hover_elevation: Option<Md3HoverElevation>,
    base_elevation: Option<Md3BaseElevation>,
    from: PaletteFrom,
    animation_duration_secs: Option<f32>,
) {
    let scheme = theme.color_scheme();
    let content = content_color.unwrap_or_else(|| scheme.color(colors.content));
    let to_container = container_color.unwrap_or_else(|| {
        colors
            .container
            .map_or(Color::NONE, |token| scheme.color(token))
    });
    // A direct border colour (the disabled 12 % tint or a style side
    // colour) bypasses the theme token like at spawn: a `ThemeBorderColor`
    // binding would let the theme sync restore the enabled outline over
    // the disabled tint on the next scheme change.
    let to_border = border_color.unwrap_or_else(|| {
        colors
            .border
            .map_or(Color::NONE, |token| scheme.color(token))
    });

    // Start the 200 ms blend from the captured visible palette. The effects
    // runtime paints the lerped colours each frame (after the theme sync
    // writes), so the direct colours below only seed the first frame.
    let mut transition = Md3ActionPaletteTransition::new(
        from.container,
        to_container,
        from.content,
        content,
        from.elevation_dp,
        colors.elevation.dp(),
    )
    .with_border(from.border, to_border)
    // `ButtonStyle.animationDuration` (WP-24-6): a style duration
    // replaces the 200 ms token; reduced motion still snaps.
    .with_duration(if theme.reduced_motion {
        0.0
    } else {
        animation_duration_secs.unwrap_or(ACTION_PALETTE_TRANSITION_SECS)
    });
    // An already-settled transition (reduced motion or a zero style
    // duration) seeds the target colours directly: inserting the old
    // `from` colours without an active transition would leave the
    // surface stale until the next repaint.
    let snap = transition.is_settled();
    let seed_container = if snap { to_container } else { from.container };
    let seed_content = if snap { content } else { from.content };
    let seed_border = if snap { to_border } else { from.border };
    transition.container_entities = vec![painted];
    transition.border_entities = vec![painted];
    let mut content_entities = vec![entity];
    if let Some(children) = children {
        for child in children {
            // A glyph-colour override (`Md3ButtonStyle.icon_color`) paints
            // icon children directly instead of blending them with the
            // content colour.
            let overridden_icon = icon_color.is_some() && icons.get(*child).is_ok();
            if skip != Some(*child) && !overridden_icon {
                content_entities.push(*child);
            }
        }
    }
    transition.content_entities = content_entities;
    if transition.is_active() {
        commands.entity(entity).insert(transition);
    } else {
        // WP-29-1/B27: a settled/snap transition must also remove any
        // still-running older transition; otherwise it keeps advancing
        // and overwrites the freshly seeded target colours on later frames.
        commands
            .entity(entity)
            .remove::<Md3ActionPaletteTransition>();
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
    if border_color.is_some() {
        commands.entity(painted).remove::<ThemeBorderColor>();
        commands
            .entity(painted)
            .insert(BorderColor::all(seed_border));
    } else if let Some(token) = colors.border {
        commands
            .entity(painted)
            .insert((ThemeBorderColor::new(token), BorderColor::all(seed_border)));
    } else {
        commands.entity(painted).remove::<ThemeBorderColor>();
        commands
            .entity(painted)
            .insert(BorderColor::all(seed_border));
    }
    {
        let mut root = commands.entity(entity);
        root.insert(TextColor(seed_content));
        if content_color.is_some() {
            root.remove::<ThemeTextColor>();
        } else {
            root.insert(ThemeTextColor::new(colors.content));
        }
    }
    // `ThemeElevation` paints the shadow, so it lives on the painted
    // surface; the hover/base bindings that *resolve* the level stay on
    // the interaction root, where the elevation systems read them.
    commands
        .entity(painted)
        .insert(ThemeElevation::new(colors.elevation));
    if let Some(hover) = hover_elevation {
        commands.entity(entity).insert(Md3HoverElevation {
            resting: colors.elevation,
            ..hover
        });
    } else {
        // Preserve the existing per-state levels (pressed, focused,
        // hover, disabled); only the resting level follows the new
        // palette. Without this a FAB repaint would silently reset
        // its pressed level to rest.
        let preserved = base_elevation.unwrap_or_default();
        commands.entity(entity).insert(Md3BaseElevation {
            level: colors.elevation,
            pressed: preserved.pressed,
            disabled: preserved.disabled,
            focused: preserved.focused,
            hover: preserved.hover,
            transition_secs: preserved.transition_secs,
        });
    }
    if let Some(children) = children {
        for child in children {
            // An arbitrary host-provided child owns its own styling.
            if skip == Some(*child) {
                continue;
            }
            if icons.get(*child).is_ok()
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
            if icons.get(*child).is_ok() {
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
}

/// Resolves the live per-state `Md3ButtonStyle` surface-tint slot on top of
/// the container resolution (WP-28-1/B01).
///
/// A direct container colour already wins over the tint at spawn, so the
/// tint only blends over the semantic container token at the resting
/// elevation opacity. The result is the direct container override the
/// palette path animates to and paints without a `ThemeBackgroundColor`
/// binding.
pub(super) fn style_container_override(
    theme: &Md3Theme,
    style: &Md3ButtonStyle,
    state: Md3InteractionState,
    colors: ActionColors,
    container_color: Option<Color>,
) -> Option<Color> {
    if container_color.is_some() || state.disabled {
        return container_color;
    }
    let tint = style.surface_tint_for(state)?;
    let token = colors.container?;
    Some(apply_surface_tint(
        theme.color_scheme().color(token),
        Some(tint),
        colors.elevation.dp(),
    ))
}

/// Re-resolves the live per-state `Md3ButtonStyle` shadow slot after an
/// interaction-state change (WP-28-1/B01).
///
/// Foreground/background colours (including the surface tint resolved by
/// [`style_container_override`]) are painted by the shared palette path;
/// this updates the one channel it does not touch. Padding, text style,
/// and icon size stay spawn snapshots (re-audit B18). A state with no
/// matching shadow value clears the override.
pub(super) fn apply_style_live_state(
    commands: &mut Commands<'_, '_>,
    painted: Entity,
    style: &Md3ButtonStyle,
    state: Md3InteractionState,
) {
    if style.shadow_color.is_some() {
        if let Some(shadow) = style.shadow_for(state) {
            commands
                .entity(painted)
                .insert(ThemeShadowColor::new(shadow));
        } else {
            commands.entity(painted).remove::<ThemeShadowColor>();
        }
    }
}

/// Mirrors a new palette into the ripple material roles.
pub(super) fn apply_action_ripple(
    ripple: &mut Md3RippleState,
    colors: ActionColors,
    container_color: Option<Color>,
) {
    ripple.base_token = colors.container.unwrap_or(SemanticToken::Surface);
    ripple.base_alpha = if container_color.is_some() {
        // The node paints the explicit colour; the material stays clear.
        0.0
    } else if colors.container.is_some() {
        1.0
    } else {
        0.0
    };
    ripple.state_layer_token = colors.state_layer;
}

/// Mirrors a palette's per-state state-layer roles into the surface's fade
/// and stacked highlights after a toggle/`Changed` repaint.
///
/// A selection flip then swaps the hover/pressed/focus washes together with
/// the container/content palette (an outlined icon toggle's hover wash is
/// `onSurfaceVariant` unselected but `onInverseSurface` selected).
///
/// Only the token fields and the focus alpha move: explicit tints (a
/// style's `overlayColor`, a FAB's hover/focus/splash colours) survive the
/// repaint untouched, exactly like the ripple roles above. The focus alpha
/// resolves from `colors` (the `0.08` outlined row) times the spawn-time
/// alpha scale, mirroring `spawn_action_parts`.
pub(super) fn apply_state_layer_tokens(
    fade: Option<&mut Md3StateLayerFade>,
    stacked: Option<&mut Md3StackedHighlights>,
    colors: ActionColors,
    focus_alpha_scale: f32,
) {
    let focus_alpha = colors.state_layer_focus_alpha.unwrap_or(FOCUS_OPACITY) * focus_alpha_scale;
    if let Some(fade) = fade {
        fade.hover_token = colors.state_layer_hover;
        fade.pressed_token = colors.state_layer_pressed;
        fade.focus_token = colors.state_layer_focus;
        *fade = fade.with_focus_alpha(focus_alpha);
    }
    if let Some(stacked) = stacked {
        stacked.hover_token = colors.state_layer_hover;
        stacked.pressed_token = colors.state_layer_pressed;
        stacked.focus_token = colors.state_layer_focus;
        *stacked = stacked.with_focus_alpha(focus_alpha);
    }
}

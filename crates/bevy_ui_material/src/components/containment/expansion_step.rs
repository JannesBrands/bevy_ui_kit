//! Expansion-tile frame step: advances every tile's height factor
//! and mirrors it into the node tree (body clip, chevron rotation,
//! header colours, background/border tween).

use bevy::color::{Color, Mix};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Has, With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::text::TextColor;
use bevy::time::Time;
use bevy::ui::{BackgroundColor, BorderColor, Display, Node, UiTransform, Val};
use bevy_ui_foundation::EasingCurve;
use bevy_ui_foundation::TickerGate;

use crate::core::a11y::Md3A11yMeta;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_layer::srgb_matched_color;
use crate::foundations::state_layer::{DISABLED_CONTENT_OPACITY, disabled_color};
use crate::foundations::theme::Md3Theme;

use super::expansion::{
    Md3ExpansionNeutralIcon, Md3ExpansionTileBody, Md3ExpansionTileConfig, Md3ExpansionTileContent,
    Md3ExpansionTileIcon, Md3ExpansionTileParts, Md3ExpansionTileState, Md3ExpansionTileStyle,
    Md3ExpansionTileText, expansion_hint,
};
use super::expansion_spawn::{
    expansion_border_radius, lerp_expansion_radii, rebuild_expansion_header,
};

/// Advances every expansion tile and mirrors its state into the node tree.
///
/// The measured body height comes from the previous layout pass's
/// `ComputedNode` (this system runs in `Update`, before layout), so a
/// content resize is picked up one frame later — the same lag every
/// `ComputedNode` reader in the crate has. Moving this step to a
/// post-layout schedule is a core scheduling decision.
///
/// The body height follows the measured content height times the eased factor;
/// once fully expanded the wrapper switches back to `Val::Auto` so late content
/// changes stay visible. Under Reduced Motion the factor snaps in the first
/// frame and the body collapses to `Display::None` immediately.
///
/// `TickerMode` gate (WP-27-3/C-L16, ANIM-15): tiles under a
/// disabled gate accrue their factor without any node writes
/// (including the maintain-state body discard) and jump to the
/// wall-clock factor on re-enable.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "frame system over the tile subtree plus maintain-state cleanup queries"
)]
pub fn step_md3_expansion_tiles_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut tiles: Query<(
        Entity,
        &mut Md3ExpansionTileState,
        &Md3ExpansionTileParts,
        &Md3ExpansionTileStyle,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Node,
        Option<&Md3Disabled>,
        Option<&Md3ExpansionTileConfig>,
        Has<Md3ExpansionNeutralIcon>,
    )>,
    mut bodies: Query<&mut Node, (With<Md3ExpansionTileBody>, Without<Md3ExpansionTileParts>)>,
    mut content_transforms: Query<
        &mut UiTransform,
        (With<Md3ExpansionTileContent>, Without<Md3ExpansionTileIcon>),
    >,
    mut content_opacities: Query<
        &mut bevy_ui_foundation::display::UiOpacity,
        (With<Md3ExpansionTileContent>, Without<Md3ExpansionTileIcon>),
    >,
    mut icons: Query<
        (&mut UiTransform, &mut TextColor),
        (
            With<Md3ExpansionTileIcon>,
            Without<Md3ExpansionTileText>,
            Without<Md3ExpansionTileContent>,
        ),
    >,
    mut texts: Query<&mut TextColor, (With<Md3ExpansionTileText>, Without<Md3ExpansionTileIcon>)>,
    mut a11y: Query<&mut Md3A11yMeta>,
    computed: Query<&bevy::ui::ComputedNode>,
    contents: Query<&Children>,
    mut commands: Commands,
    ticker_gate: TickerGate,
) {
    let dt = time.as_deref().map_or(0.0, Time::delta_secs);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    let settle_epsilon = 1e-4;

    for (
        entity,
        mut state,
        parts,
        style,
        mut background,
        mut border,
        mut node,
        disabled,
        config,
        neutral_icon,
    ) in &mut tiles
    {
        // `TickerMode` gate (WP-27-3/C-L16, ANIM-15): accrue the
        // height factor's clock, but write nothing (body height,
        // chevron, colours, maintain-state cleanup) until
        // re-enabled — the resume frame paints the wall-clock
        // factor in one step.
        if !ticker_gate.allows(entity) {
            state.advance_muted(dt, reduced_motion);
            continue;
        }
        let _ = state.advance(dt, reduced_motion);
        if let Ok(measured) = computed.get(parts.content) {
            let height = measured.size().y * measured.inverse_scale_factor();
            if height > 0.0 {
                state.content_height_dp = height;
            }
        }

        let factor = state.height_factor();
        let expanded = state.expanded;

        // WP-27-2/F27: lerp the root corner radii between the
        // collapsed and expanded shapes on the same `easeOut` leg
        // as the background/border tween
        // (`expansion_tile.dart:703-717`); pure geometry, so it
        // runs even disabled or without a theme resource.
        if let Some(config) = config {
            // Border/background tweens ease the raw controller value
            // (`CurvedAnimation` easeOut on the controller), not the
            // already-eased height factor.
            let eased_out = EasingCurve::EaseOut.ease(state.raw_factor());
            let next_radius = expansion_border_radius(lerp_expansion_radii(
                config.collapsed_shape_radii,
                config.shape_radii,
                eased_out,
            ));
            if node.border_radius != next_radius {
                node.border_radius = next_radius;
            }
        }

        if let Ok(mut body) = bodies.get_mut(parts.body) {
            if factor <= settle_epsilon && !expanded {
                if body.display != Display::None {
                    body.display = Display::None;
                }
                if body.height != Val::Px(0.0) {
                    body.height = Val::Px(0.0);
                }
            } else {
                if body.display != Display::Flex {
                    body.display = Display::Flex;
                }
                let next = if factor >= 1.0 - settle_epsilon {
                    Val::Auto
                } else {
                    Val::Px((state.content_height_dp * factor).max(0.0))
                };
                if body.height != next {
                    body.height = next;
                }
            }
        }

        // Flutter clips the body with `ClipRect` + `Align(heightFactor:)`
        // (`expansible.dart:474-475`) under an inner `Align` at the
        // tile's `expandedAlignment` (default centre): mid-flight the
        // visible slice is the aligned window of the full content,
        // not its top. Offset the content that way; the offset is
        // derived from the measured full height and reaches zero at
        // both settled ends (fully expanded shows everything, fully
        // collapsed shows nothing).
        {
            let alignment_y = config
                .and_then(|config| config.expanded_alignment)
                .map_or(0.0, |(_, y)| y.clamp(-1.0, 1.0));
            let offset = -(1.0 - factor) * state.content_height_dp * (alignment_y + 1.0) / 2.0;
            if let Ok(mut transform) = content_transforms.get_mut(parts.content)
                && transform.translation.y != Val::Px(offset)
            {
                transform.translation.y = Val::Px(offset);
            }
        }

        // Panel bodies crossfade (`AnimatedCrossFade` second child:
        // opacity on `Interval(0.4, 1.0, fastOutSlowIn)` of the
        // controller, `expansion_panel.dart:460-470`); standalone
        // tiles stay opaque throughout.
        if config.is_some_and(|config| config.panel_crossfade) {
            let local = ((state.raw_factor() - 0.4) / 0.6).clamp(0.0, 1.0);
            let opacity = EasingCurve::FastOutSlowIn.ease(local);
            match content_opacities.get_mut(parts.content) {
                Ok(mut current) => {
                    if (current.0 - opacity).abs() > 1e-4 {
                        current.0 = opacity;
                    }
                }
                Err(_) => {
                    commands
                        .entity(parts.content)
                        .insert(bevy_ui_foundation::display::UiOpacity(opacity));
                }
            }
        }

        // F52/WP-21-4/E1: with `maintain_state: false`, the *entire* body
        // subtree is discarded once the collapse settles — tile-owned
        // rows, builder output, and host-attached children alike
        // (`expansible.dart:500-517` removes the body when closed). The
        // toggle observer rebuilds from the retained recipe on the
        // next expansion; host-attached children without a recipe are
        // not recreated.
        if !expanded
            && factor <= settle_epsilon
            && config.is_some_and(|config| !config.maintain_state)
            && let Ok(children) = contents.get(parts.content)
        {
            for child in children.iter().copied() {
                commands.entity(child).despawn();
            }
        }

        // A disabled tile keeps Flutter's dimmed `onSurface` 38 % content and
        // never animates to the enabled roles.
        if disabled.is_none()
            && let Some(scheme) = scheme
        {
            if let Some(icon) = parts.icon
                && let Ok((mut transform, mut color)) = icons.get_mut(icon)
            {
                // A host trailing glyph does not rotate like the chevron.
                if !config.is_some_and(|config| config.custom_trailing) {
                    let rotation = state.icon_rotation();
                    if transform.rotation != rotation {
                        transform.rotation = rotation;
                    }
                }
                let expected = if neutral_icon {
                    neutral_expand_icon_color(
                        theme.as_deref().is_some_and(Md3Theme::is_dark),
                        scheme.color(style.background.unwrap_or(SemanticToken::Surface)),
                    )
                } else {
                    scheme
                        .color(style.collapsed_icon_color)
                        .mix(&scheme.color(style.icon_color), factor)
                };
                if color.0 != expected {
                    color.0 = expected;
                }
            }

            if let Some(entity) = parts.title_text {
                let expected = scheme
                    .color(style.collapsed_text_color)
                    .mix(&scheme.color(style.text_color), factor);
                if let Ok(mut color) = texts.get_mut(entity)
                    && color.0 != expected
                {
                    color.0 = expected;
                }
            }
            if let Some(entity) = parts.subtitle_text {
                let expected = scheme.color(SemanticToken::OnSurfaceVariant);
                if let Ok(mut color) = texts.get_mut(entity)
                    && color.0 != expected
                {
                    color.0 = expected;
                }
            }

            // Flutter tweens the background and the top/bottom border with
            // `Curves.easeOut` (`expansion_tile.dart:696-717`).
            let eased_out = EasingCurve::EaseOut.ease(state.raw_factor());
            let from = style
                .collapsed_background
                .map_or(Color::NONE, |token| scheme.color(token));
            let to = style
                .background
                .map_or(Color::NONE, |token| scheme.color(token));
            let next_background = from.mix(&to, eased_out);
            if background.0 != next_background {
                background.0 = next_background;
            }
            // Panel tiles carry no tile borders (the panel list draws
            // the inter-panel divider instead).
            if config.is_none_or(|config| config.show_borders) {
                let next_border = Color::NONE.mix(&scheme.color(style.border_color), eased_out);
                if border.top != next_border || border.bottom != next_border {
                    border.top = next_border;
                    border.bottom = next_border;
                    border.left = Color::NONE;
                    border.right = Color::NONE;
                }
            }
        }

        // Disabled tiles keep the solved 38 % ink (spawn snapshot);
        // re-solve it for the current scheme so a theme change does
        // not leave the old scheme's alpha on the header content.
        // This system already runs every frame; writes land only on
        // difference.
        if disabled.is_some()
            && let Some(scheme) = scheme
        {
            let expected = disabled_color(&scheme, DISABLED_CONTENT_OPACITY);
            if let Some(icon) = parts.icon
                && let Ok((_, mut color)) = icons.get_mut(icon)
                && color.0 != expected
            {
                color.0 = expected;
            }
            for entity in [parts.title_text, parts.subtitle_text]
                .into_iter()
                .flatten()
            {
                if let Ok(mut color) = texts.get_mut(entity)
                    && color.0 != expected
                {
                    color.0 = expected;
                }
            }
        }

        if let Ok(mut meta) = a11y.get_mut(parts.header)
            && meta.expanded != Some(expanded)
        {
            meta.expanded = Some(expanded);
            // F53: keep the localised semantics hint in step with the state.
            if let Some(theme) = theme.as_deref() {
                meta.description = Some(expansion_hint(&theme.locale, expanded).to_owned());
                // WP-21-4/E2: a header builder re-runs on every
                // expanded-state change (Flutter invokes
                // `headerBuilder(context, isExpanded)` on each build,
                // `expansion_panel.dart:395`). Keying on the semantics
                // meta covers programmatic toggles (radio siblings,
                // direct state mutation) that never pass the observers.
                if let Some(builder) = config.and_then(|config| config.header_builder.as_ref()) {
                    let old_children: Vec<Entity> = contents.get(parts.header_label).map_or_else(
                        |_| Vec::new(),
                        |children| children.iter().copied().collect(),
                    );
                    rebuild_expansion_header(
                        &mut commands,
                        parts.header_label,
                        builder,
                        expanded,
                        theme,
                        &old_children,
                    );
                }
            }
        }
    }
}
/// `ExpandIcon`'s default, `Colors.black54` or `Colors.white60` in a
/// dark theme, with the alpha matched to Flutter's sRGB blend over
/// `backdrop`.
fn neutral_expand_icon_color(dark: bool, backdrop: Color) -> Color {
    if dark {
        srgb_matched_color(Color::WHITE, backdrop, 0.6)
    } else {
        srgb_matched_color(Color::BLACK, backdrop, 0.54)
    }
}

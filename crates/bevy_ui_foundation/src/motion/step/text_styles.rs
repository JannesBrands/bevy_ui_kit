//! Step system applying animated default text styles to descendant text nodes.

use crate::display::UiTextBaseFontSize;
use crate::layout::TickerGate;
use crate::motion::animated_box::AnimatedPrimitiveCompleted;
use crate::motion::spring::UiMotionConfig;
use crate::motion::text_style::{AnimatedDefaultTextStyleState, IgnoreAnimatedTextStyle};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::text::{
    FontSize, LetterSpacing, LineHeight, TextBackgroundColor, TextColor, TextFont, UnderlineColor,
};
use bevy::time::Time;
use std::collections::HashSet;

/// Reused scratch buffers of [`step_text_styles_system`], bundled
/// into one system parameter (WP-26-4/C-L16): the system already sat
/// at Bevy's system-parameter limit, so the `TickerGate` would not
/// have fit as a seventeenth parameter.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct TextStyleScratch<'s> {
    host_ids: Local<'s, Vec<Entity>>,
    #[allow(
        clippy::implicit_hasher,
        reason = "the text-host lookup set is concrete per-system Local state, not a caller-facing hasher-generic API"
    )]
    host_set: Local<'s, HashSet<Entity>>,
    stack: Local<'s, Vec<Entity>>,
}

/// Advances [`AnimatedDefaultTextStyleState`] and applies the rendered
/// style to descendant text nodes.
///
/// Driven fields only: size/colour/weight always, the optional
/// letter-spacing/line-height/background/underline-colour/slant/width
/// drives only while the target style carries them. Descendants
/// rooted at a nested animated host, or marked
/// [`IgnoreAnimatedTextStyle`], are skipped with their subtrees.
#[allow(
    clippy::implicit_hasher,
    reason = "the text-host lookup set is concrete per-system Local state, not a caller-facing hasher-generic API"
)]
#[allow(
    clippy::too_many_arguments,
    reason = "ECS system parameters are injected by position; grouping them would invent a throwaway config type"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one descendant walk driving every animated field; extracting it would pass five component queries plus the rendered style through a throwaway config struct"
)]
pub(crate) fn step_text_styles_system(
    time: Option<Res<Time>>,
    config: Option<Res<UiMotionConfig>>,
    mut commands: Commands,
    mut text_styles: Query<(Entity, &mut AnimatedDefaultTextStyleState)>,
    hierarchy: Query<&Children>,
    ignored: Query<(), With<IgnoreAnimatedTextStyle>>,
    mut text_fonts: Query<&mut TextFont>,
    mut text_bases: Query<&mut UiTextBaseFontSize>,
    mut text_colors: Query<&mut TextColor>,
    mut letter_spacings: Query<&mut LetterSpacing>,
    mut line_heights: Query<&mut LineHeight>,
    mut backgrounds: Query<&mut TextBackgroundColor>,
    mut underline_colors: Query<&mut UnderlineColor>,
    mut scratch: TextStyleScratch,
    ticker_gate: TickerGate,
) {
    let (dt_secs, reduced_motion, style) = super::step_timing_styled(time, config);
    // Collect host ids first so nested `AnimatedDefaultTextStyle` subtrees
    // can be skipped during the descendant walk below. Both buffers are
    // reused `Local`s, and the set turns the per-descendant nested-host
    // check from a linear `Vec::contains` scan into an O(1) lookup.
    scratch.host_ids.clear();
    scratch.host_set.clear();
    for (entity, _) in &text_styles {
        scratch.host_ids.push(entity);
        scratch.host_set.insert(entity);
    }
    for (entity, mut state) in &mut text_styles {
        if !ticker_gate.allows(entity) {
            state.accrue_muted(dt_secs, reduced_motion, style);
            continue;
        }
        let completed = state.step(dt_secs, reduced_motion, style);
        let settled = state.is_completed();
        // Settled-skip: once the style has completed *and* been applied
        // to descendants once (`style_applied`), the walk would rewrite
        // the same values every frame. Skipping it also means late
        // descendants and post-settle host edits keep their authored
        // font (documented on `AnimatedDefaultTextStyleState`).
        if !(settled && state.style_applied) {
            let base_size = state.font_size_value();
            let font_size = FontSize::Px(base_size);
            let color = state.color_value();
            let weight = state.weight_value();
            let letter_spacing = state.letter_spacing_value().map(LetterSpacing::Px);
            let line_height = state.line_height_value().map(LineHeight::RelativeToFont);
            let background_color = state.background_color_value();
            let underline_color = state.underline_color_value();
            let font_style = state.font_style_value();
            let width = state.width_value();
            scratch.stack.clear();
            if let Ok(children) = hierarchy.get(entity) {
                scratch.stack.extend(children.iter().copied());
            }
            while let Some(descendant) = scratch.stack.pop() {
                if descendant != entity && scratch.host_set.contains(&descendant) {
                    continue;
                }
                // Opt-out marker: skip this entity and its whole
                // subtree (explicit labels keep their authored style).
                if ignored.get(descendant).is_ok() {
                    continue;
                }
                if let Ok(mut font) = text_fonts.get_mut(descendant) {
                    if font.font_size != font_size {
                        font.font_size = font_size;
                    }
                    if font.weight != weight {
                        font.weight = weight;
                    }
                    if let Some(style) = font_style
                        && font.style != style
                    {
                        font.style = style;
                    }
                    if let Some(width) = width
                        && font.width != width
                    {
                        font.width = width;
                    }
                }
                // `UiText` descendants carry their unscaled base size for
                // the scaler sync (`sync_ui_text_scaler_system`, PostUpdate):
                // the animated size is that base, so the sync scales the
                // interpolated value (identity when no scaler applies)
                // instead of re-deriving a stale authored size over it.
                if let Ok(mut base) = text_bases.get_mut(descendant)
                    && base.font_size.to_bits() != base_size.to_bits()
                {
                    base.font_size = base_size;
                }
                if let Ok(mut text_color) = text_colors.get_mut(descendant)
                    && text_color.0 != color
                {
                    text_color.0 = color;
                }
                if let Some(spacing) = letter_spacing {
                    match letter_spacings.get_mut(descendant) {
                        Ok(mut existing) => {
                            if *existing != spacing {
                                *existing = spacing;
                            }
                        }
                        Err(_) => {
                            commands.entity(descendant).insert(spacing);
                        }
                    }
                }
                if let Some(height) = line_height {
                    match line_heights.get_mut(descendant) {
                        Ok(mut existing) => {
                            if *existing != height {
                                *existing = height;
                            }
                        }
                        Err(_) => {
                            commands.entity(descendant).insert(height);
                        }
                    }
                }
                if let Some(background) = background_color {
                    match backgrounds.get_mut(descendant) {
                        Ok(mut existing) => {
                            if existing.0 != background {
                                existing.0 = background;
                            }
                        }
                        Err(_) => {
                            commands
                                .entity(descendant)
                                .insert(TextBackgroundColor(background));
                        }
                    }
                }
                if let Some(underline) = underline_color {
                    match underline_colors.get_mut(descendant) {
                        Ok(mut existing) => {
                            if existing.0 != underline {
                                existing.0 = underline;
                            }
                        }
                        Err(_) => {
                            commands
                                .entity(descendant)
                                .insert(UnderlineColor(underline));
                        }
                    }
                }
                if let Ok(children) = hierarchy.get(descendant) {
                    scratch.stack.extend(children.iter().copied());
                }
            }
            if settled {
                state.style_applied = true;
            }
        }
        if completed && state.emit_on_end {
            commands.trigger(AnimatedPrimitiveCompleted { entity });
        }
    }
}

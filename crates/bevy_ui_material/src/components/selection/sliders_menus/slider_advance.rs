//! Slider per-frame visual advancement.
//!
//! Split from `slider_systems.rs` for the line limit. Covers value-indicator
//! bubbles, discrete tap-to-position runs, enable/disable cross-fades, and the
//! overlay halo reaction.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::slider_bubbles::advance_slider_bubbles;
use super::slider_paint::{paint_slider_thumb, resize_slider_thumb};
use super::slider_state::{
    Md3SliderActiveTrack, Md3SliderEnableTransition, Md3SliderGeneration, Md3SliderInactiveTrack,
    Md3SliderOrientation, Md3SliderOverlay, Md3SliderOverlayState, Md3SliderPrimaryThumb,
    Md3SliderSecondaryTrack, Md3SliderState, Md3SliderStopDot, Md3SliderStyleProperties,
    Md3SliderTapAnimation, Md3SliderTrailingTrack, Md3SliderUpperThumb, Md3SliderValueBubble,
    SLIDER_DEFAULT_LENGTH_DP, SLIDER_ENABLE_SECS, SLIDER_OVERLAY_SECS, SLIDER_SECONDARY_ALPHA,
    slider_active_span_for, slider_percent, slider_secondary_span, slider_secondary_track_color,
};
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::elevation::ThemeElevation;
use crate::foundations::state_layer::{
    StateLayerTokens, disabled_color_for, srgb_blended_color, srgb_matched_color_to,
};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeColorAlpha};
use bevy::color::{Alpha, Color, Mix};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Has, With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::picking::hover::{HoverMap, PickingInteraction};
use bevy::time::Time;
use bevy::ui::{BackgroundColor, ComputedNode, Display, Node, UiRect, UiTransform, Val};

/// Painted role of one slider child for the live/fade repaint paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SliderPaintRole {
    ActiveTrack,
    InactiveTrack,
    SecondaryTrack,
    Thumb,
}

/// Disabled-role colour: the resolved disabled token (or the M3
/// `onSurface` fallback) at the role's disabled alpha, re-solved
/// against the scheme surface so the linear blend lands on
/// Flutter's sRGB result.
fn slider_disabled_role_color(
    scheme: &Md3ColorScheme,
    token: Option<SemanticToken>,
    alpha: f32,
) -> Color {
    disabled_color_for(
        scheme,
        scheme.color(token.unwrap_or(SemanticToken::OnSurface)),
        alpha,
    )
}

/// Disabled active-track colour: the segment paints over the
/// inactive track node, so its tint solves against the painted
/// disabled inactive colour instead of the scheme surface (see the
/// spawn path in `slider/mod.rs`).
fn slider_disabled_active_color(
    scheme: &Md3ColorScheme,
    active_token: Option<SemanticToken>,
    inactive_token: Option<SemanticToken>,
) -> Color {
    let inactive_painted = srgb_blended_color(
        scheme.color(inactive_token.unwrap_or(SemanticToken::OnSurface)),
        scheme.surface,
        StateLayerTokens::DISABLED_CONTAINER,
    );
    let active_fg = scheme.color(active_token.unwrap_or(SemanticToken::OnSurface));
    srgb_matched_color_to(
        active_fg,
        inactive_painted,
        srgb_blended_color(
            active_fg,
            scheme.surface,
            StateLayerTokens::DISABLED_CONTENT,
        ),
        StateLayerTokens::DISABLED_CONTENT,
    )
}

/// Disabled thumb colour: the 2023 default has no themed token and
/// Flutter pre-blends it against `surface`
/// (`Color.alphaBlend(onSurface.withOpacity(0.38), surface)`,
/// `slider.dart:2222`), so it paints opaque and uniform over the
/// track; the 2024 default and themed tokens paint the solved
/// translucent tint (mirrors the spawn path in `slider/mod.rs`).
fn slider_disabled_thumb_color(
    scheme: &Md3ColorScheme,
    token: Option<SemanticToken>,
    generation: Md3SliderGeneration,
) -> Color {
    match token {
        Some(token) => disabled_color_for(
            scheme,
            scheme.color(token),
            StateLayerTokens::DISABLED_CONTENT,
        ),
        None if generation.is_2024() => disabled_color_for(
            scheme,
            scheme.on_surface,
            StateLayerTokens::DISABLED_CONTENT,
        ),
        None => srgb_blended_color(
            scheme.on_surface,
            scheme.surface,
            StateLayerTokens::DISABLED_CONTENT,
        ),
    }
}

/// Syncs one painted child's theme binding to a settled live paint.
///
/// `Some(token)` binds, `None` unbinds for the direct disabled colours, and
/// commands are issued only when the binding actually changes.
fn sync_slider_binding(
    commands: &mut Commands,
    child: Entity,
    token: Option<SemanticToken>,
    alpha: Option<f32>,
    current: Option<&ThemeBackgroundColor>,
    current_alpha: Option<&ThemeColorAlpha>,
) {
    match token {
        Some(token) => {
            // Alpha bindings are only ever written from the crate's
            // own constants, so bit equality is the exact test.
            let alpha_differs = alpha.is_some_and(|alpha| {
                current_alpha.is_none_or(|c| c.get().to_bits() != alpha.to_bits())
            });
            if current.is_none_or(|binding| binding.0 != token) || alpha_differs {
                if let Some(alpha) = alpha {
                    commands.entity(child).insert((
                        ThemeBackgroundColor::new(token),
                        ThemeColorAlpha::new(alpha),
                    ));
                } else {
                    commands
                        .entity(child)
                        .insert(ThemeBackgroundColor::new(token));
                    if current_alpha.is_some() {
                        commands.entity(child).remove::<ThemeColorAlpha>();
                    }
                }
            }
        }
        None => {
            if current.is_some() || current_alpha.is_some() {
                commands
                    .entity(child)
                    .remove::<(ThemeBackgroundColor, ThemeColorAlpha)>();
            }
        }
    }
}

/// Advances the slider value-indicator bubbles, tap-to-position runs,
/// enable/disable cross-fades, and overlay halo reactions.
///
/// * Bubbles pop over 100 ms on `Curves.fastOutSlowIn` by scaling the bubble
///   node (`slider.dart:688-693,1208,2064`), never by resizing the label font.
/// * Discrete taps animate the painted position over `75 ms / distance` on
///   `Curves.easeInOut` (`slider.dart:1278-1285`) while the logical value is
///   already final.
/// * Enable/disable changes cross-fade track and thumb colours over 75 ms
///   on `Curves.easeInOut` (`slider.dart:628,1210`).
/// * The overlay halo reaction runs over 100 ms on `Curves.fastOutSlowIn`
///   (`slider.dart:1204`), scaled by the current state-layer alpha.
/// * Live state-property paints (WP-26-2/MAT-31): the stored
///   [`Md3SliderStyleProperties`] resolve against the living
///   interaction every frame, so hovered/pressed/focused/dragged
///   variants reach the track, thumb, secondary segment, and bubble
///   instead of the spawn-stamped tokens. Token bindings on the
///   painted children follow the settled paints; direct disabled
///   colours stay unbound like at spawn.
///
/// Reduced Motion snaps every run to its target.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive widget visual synchronisation step"
)]
pub(crate) fn advance_slider_value_indicators_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut bubbles: Query<
        (
            &mut Md3SliderValueBubble,
            &mut Node,
            &mut UiTransform,
            &Children,
            &mut BackgroundColor,
            Option<&ThemeBackgroundColor>,
        ),
        With<Md3SliderValueBubble>,
    >,
    mut sliders: Query<(
        Entity,
        &Md3SliderState,
        &mut Md3InteractionState,
        &Children,
        Option<&mut Md3SliderTapAnimation>,
        Option<&mut Md3SliderEnableTransition>,
        Option<&mut Md3SliderOverlayState>,
        Option<&Md3SliderStyleProperties>,
        Option<&PickingInteraction>,
    )>,
    root_nodes: Query<
        (&Node, Option<&ComputedNode>),
        (
            With<Md3SliderState>,
            Without<Md3SliderValueBubble>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderActiveTrack>,
            Without<Md3SliderInactiveTrack>,
            Without<Md3SliderOverlay>,
        ),
    >,
    mut parts: Query<
        (
            &mut Node,
            Option<&mut BackgroundColor>,
            Option<&ThemeBackgroundColor>,
            Option<&ThemeColorAlpha>,
            Option<&mut ThemeElevation>,
            Has<Md3SliderPrimaryThumb>,
            Has<Md3SliderUpperThumb>,
            Has<Md3SliderActiveTrack>,
            Has<Md3SliderInactiveTrack>,
            Has<Md3SliderTrailingTrack>,
            Has<Md3SliderOverlay>,
            Has<Md3SliderSecondaryTrack>,
            Has<Md3SliderStopDot>,
        ),
        (Without<Md3SliderValueBubble>, Without<Md3SliderState>),
    >,
    mut commands: Commands,
    hover_map: Option<Res<HoverMap>>,
) {
    let dt_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    let scheme = theme.as_deref().map(Md3Theme::color_scheme);
    // A theme change re-solves the direct disabled paints below (the
    // settled branch writes only on difference, so this costs one
    // pass): without it a disabled slider keeps the old scheme's
    // solved alphas — and the 2023 thumb its old blended colour.
    let theme_changed = theme
        .as_ref()
        .is_some_and(bevy::ecs::change_detection::DetectChanges::is_changed);

    advance_slider_bubbles(&mut bubbles, &sliders, dt_secs, reduced_motion);

    for (
        entity,
        state,
        mut interaction,
        children,
        tap_animation,
        enable,
        mut overlay_state,
        style,
        root_picking,
    ) in &mut sliders
    {
        // --- Thumb-hover mirror -------------------------------------
        // The handles stay blocking-pickable (their press/drag
        // observers and the native slider's thumb branch rely on
        // the pointer hitting the handle first), so while the
        // pointer rests on a thumb the root's own
        // `PickingInteraction` reads `None` and the generic
        // interaction sync never marks the root hovered — Flutter
        // shows the hover overlay and raised shadow there. Mirror
        // the thumb's entry in the picking `HoverMap` onto the
        // root flag (and hand back to the root's own picking state
        // when the thumb loses the pointer, latched so scripted
        // host flags in picking-less apps are left alone).
        let over_thumb = hover_map.as_deref().is_some_and(|map| {
            children.iter().any(|child| {
                parts
                    .get(*child)
                    .is_ok_and(|(_, _, _, _, _, primary, upper, ..)| {
                        (primary || upper) && map.values().any(|hits| hits.contains_key(child))
                    })
            })
        });
        let own_over = !state.disabled
            && root_picking.is_some_and(|picking| {
                matches!(
                    picking,
                    PickingInteraction::Hovered | PickingInteraction::Pressed
                )
            });
        let hovered_now = if over_thumb && !state.disabled {
            Some(true)
        } else if overlay_state.as_ref().is_some_and(|r| r.thumb_hovered) {
            Some(own_over)
        } else {
            None
        };
        // Write only on a real change: a11y and paint systems react to
        // `Changed<Md3InteractionState>`.
        if let Some(hovered) = hovered_now
            && interaction.hovered != hovered
        {
            interaction.hovered = hovered;
        }
        if let Some(reaction) = overlay_state.as_mut() {
            reaction.thumb_hovered = over_thumb;
        }
        // --- Discrete tap-to-position -----------------------------------
        let mut displayed_fraction = state.normalized_value();
        let tap_dirty = if let Some(mut animation) = tap_animation {
            let was_active = animation.active;
            if was_active {
                if reduced_motion || !dt_secs.is_finite() {
                    animation.displayed_fraction = animation.to_fraction;
                    animation.active = false;
                } else {
                    animation.elapsed += dt_secs.max(0.0);
                    let t = (animation.elapsed / animation.duration_secs).clamp(0.0, 1.0);
                    animation.displayed_fraction = if t >= 1.0 {
                        animation.to_fraction
                    } else {
                        f32::mul_add(
                            animation.to_fraction - animation.from_fraction,
                            bevy_ui_foundation::EasingCurve::EaseInOut.ease(t),
                            animation.from_fraction,
                        )
                    };
                    if t >= 1.0 {
                        animation.active = false;
                    }
                }
            }
            displayed_fraction = animation.displayed_fraction;
            was_active
        } else {
            false
        };

        // --- Enable/disable cross-fade ----------------------------------
        let mut enable_progress = f32::from(u8::from(!state.disabled));
        let mut fade_settled_now = false;
        let fade_dirty = if let Some(mut transition) = enable {
            let target = f32::from(u8::from(!state.disabled));
            if (transition.target - target).abs() > f32::EPSILON {
                transition.from = transition.progress;
                transition.target = target;
                transition.elapsed = 0.0;
                transition.active = true;
            }
            let was_active = transition.active;
            if was_active {
                if reduced_motion || !dt_secs.is_finite() {
                    transition.progress = transition.target;
                    transition.active = false;
                } else {
                    transition.elapsed += dt_secs.max(0.0);
                    let t = (transition.elapsed / SLIDER_ENABLE_SECS).clamp(0.0, 1.0);
                    transition.progress = if t >= 1.0 {
                        transition.target
                    } else {
                        f32::mul_add(
                            transition.target - transition.from,
                            bevy_ui_foundation::EasingCurve::EaseInOut.ease(t),
                            transition.from,
                        )
                    };
                    if t >= 1.0 {
                        transition.active = false;
                    }
                }
            }
            enable_progress = transition.progress;
            // The frame the fade lands: bindings sync to the settled
            // paint below so the theme-colour sync cannot revert the
            // final colour on the next frame.
            fade_settled_now = was_active && !transition.active;
            was_active
        } else {
            false
        };

        // --- Overlay halo reaction ---------------------------------------
        let mut overlay_progress = 0.0_f32;
        let overlay_dirty = if let Some(mut reaction) = overlay_state {
            // Flutter forwards the overlay on press/drag start, focus
            // gain, and hover entry over the thumb, but
            // `_endInteraction` and focus loss reverse it
            // unconditionally — a pointer still resting on the slider
            // (or retained focus) after release does not re-forward it
            // (`slider.dart` `_updateForHover`/`_updateForFocus`/
            // `_endInteraction`). The latch mirrors those events:
            // release/focus-loss edges set it, hover-entry/focus-gain/
            // press edges clear it.
            let engaged = interaction.pressed || interaction.dragged;
            let hover_enter = interaction.hovered && !reaction.was_hovered;
            let focus_gain = interaction.focused && !reaction.was_focused;
            let focus_loss = !interaction.focused && reaction.was_focused;
            let release_edge = reaction.was_engaged && !engaged;
            if release_edge || focus_loss {
                reaction.overlay_suppressed = true;
            }
            if hover_enter || focus_gain || (engaged && !reaction.was_engaged) {
                reaction.overlay_suppressed = false;
            }
            reaction.was_engaged = engaged;
            reaction.was_focused = interaction.focused;
            reaction.was_hovered = interaction.hovered;
            let desired = f32::from(u8::from(
                !state.disabled
                    && (engaged
                        || ((interaction.hovered || interaction.focused)
                            && !reaction.overlay_suppressed)),
            ));
            if (reaction.target - desired).abs() > f32::EPSILON {
                reaction.from = reaction.progress;
                reaction.target = desired;
                reaction.elapsed = 0.0;
                reaction.active = true;
            }
            let was_active = reaction.active;
            if was_active {
                if reduced_motion || !dt_secs.is_finite() {
                    reaction.progress = reaction.target;
                    reaction.active = false;
                } else {
                    reaction.elapsed += dt_secs.max(0.0);
                    let t = (reaction.elapsed / SLIDER_OVERLAY_SECS).clamp(0.0, 1.0);
                    reaction.progress = if t >= 1.0 {
                        reaction.target
                    } else {
                        f32::mul_add(
                            reaction.target - reaction.from,
                            bevy_ui_foundation::EasingCurve::FastOutSlowIn.ease(t),
                            reaction.from,
                        )
                    };
                    if t >= 1.0 {
                        reaction.active = false;
                    }
                }
            }
            overlay_progress = reaction.progress;
            was_active
        } else {
            false
        };

        // The halo also tracks the thumb while a drag moves it, even after
        // the reaction itself has settled.
        let overlay_follow = tap_dirty || overlay_dirty || interaction.dragged;
        // WP-26-2/MAT-31: sliders carrying custom colour properties
        // re-resolve their paints against the living interaction even
        // when no animation run is in flight.
        let has_live_style = style.is_some_and(Md3SliderStyleProperties::has_any_property);
        if !tap_dirty && !fade_dirty && !overlay_follow && !has_live_style && !theme_changed {
            continue;
        }
        // Effective interaction mirrors the toggle repaint snapshot:
        // hovered/pressed/focused/dragged stay live, `disabled` follows
        // the slider state.
        let effective_interaction = Md3InteractionState {
            disabled: state.disabled,
            ..*interaction
        };
        let default_style = Md3SliderStyleProperties::default();
        let style_ref = style.unwrap_or(&default_style);
        let live_enabled = style_ref.enabled_paints(
            Md3InteractionState {
                disabled: false,
                ..effective_interaction
            },
            state.generation,
        );
        let live_disabled = style_ref.disabled_paints();
        let bubble_token = style_ref
            .enabled_paints(effective_interaction, state.generation)
            .value_indicator;

        let vertical = matches!(state.orientation, Md3SliderOrientation::Vertical);
        let (active_start, active_span) = slider_active_span_for(state, displayed_fraction);
        // WP-13/X3: horizontal paint mirrors under RTL.
        let rtl = theme
            .as_deref()
            .is_some_and(|theme| theme.direction.is_rtl())
            && !vertical;
        // Logical fractions map through the track inset
        // (`getPreferredRect`, `slider_parts.dart`).
        let inset = root_nodes.get(entity).map_or_else(
            |_| {
                super::slider_indicator::track_inset(
                    UiRect::ZERO,
                    vertical,
                    SLIDER_DEFAULT_LENGTH_DP,
                )
            },
            |(node, computed)| {
                super::slider_indicator::measured_track_inset(
                    node,
                    computed,
                    vertical,
                    SLIDER_DEFAULT_LENGTH_DP,
                )
                .1
            },
        );
        let thumb_percent = slider_percent(inset.position(super::slider_state::display_fraction(
            displayed_fraction,
            rtl,
        )));
        let start_percent = slider_percent(inset.position(
            super::slider_state::display_span_start(active_start, active_span, rtl),
        ));
        let span_percent = slider_percent(inset.span(active_span));
        // T14: the secondary segment follows the displayed (animating)
        // thumb position, mirroring the active track above.
        let secondary_span = slider_secondary_span(state, displayed_fraction);
        let (secondary_start, secondary_size) = secondary_span.unwrap_or((displayed_fraction, 0.0));
        let secondary_start_percent = slider_percent(inset.position(
            super::slider_state::display_span_start(secondary_start, secondary_size, rtl),
        ));
        let secondary_size_percent = slider_percent(inset.span(secondary_size));
        // T15: pressed/focused/dragged narrows the 2024 handle; the
        // overlay reaction repaint path carries the resize.
        let handle_size = state.handle_size_dp_for_interaction(
            interaction.pressed || interaction.focused || interaction.dragged,
        );

        let child_entities: Vec<Entity> = children.iter().copied().collect();
        for child in child_entities {
            if tap_dirty && let Ok((_, mut bubble_node, _, _, _, _)) = bubbles.get_mut(child) {
                // WP-6/SL4: keep the bubble on screen during tap runs.
                let bubble_w = match bubble_node.width {
                    Val::Px(w) => w,
                    _ => 36.0,
                };
                let root_w =
                    root_nodes
                        .get(entity)
                        .map_or(SLIDER_DEFAULT_LENGTH_DP, |(node, computed)| {
                            super::slider_indicator::measured_track_length_dp(
                                computed,
                                if vertical { node.height } else { node.width },
                                vertical,
                                SLIDER_DEFAULT_LENGTH_DP,
                            )
                        });
                let clamped = super::slider_indicator::clamped_bubble_center_fraction(
                    super::slider_state::display_fraction(displayed_fraction, rtl),
                    inset.content_length(root_w),
                    bubble_w,
                );
                let clamped_percent = slider_percent(inset.position(clamped));
                if bubble_node.left != clamped_percent {
                    bubble_node.left = clamped_percent;
                }
                continue;
            }
            let Ok((
                mut node,
                background,
                binding,
                binding_alpha,
                theme_elevation,
                primary,
                upper,
                active_track,
                inactive_track,
                trailing_track,
                overlay,
                secondary,
                stop_dot,
            )) = parts.get_mut(child)
            else {
                continue;
            };
            let paint_role = if primary || upper {
                Some(SliderPaintRole::Thumb)
            } else if active_track || stop_dot {
                Some(SliderPaintRole::ActiveTrack)
            } else if inactive_track || trailing_track {
                Some(SliderPaintRole::InactiveTrack)
            } else if secondary {
                Some(SliderPaintRole::SecondaryTrack)
            } else {
                None
            };
            if tap_dirty && primary {
                paint_slider_thumb(
                    &mut node,
                    vertical,
                    thumb_percent,
                    Some(handle_size),
                    state.thumb_shape,
                );
            } else if overlay_follow && primary {
                // Press/focus transitions resize the handle without
                // moving it (the displayed fraction did not change).
                resize_slider_thumb(&mut node, vertical, handle_size, state.thumb_shape);
            } else if overlay_follow && upper {
                resize_slider_thumb(&mut node, vertical, handle_size, state.thumb_shape);
            }
            // 2023 round-thumb shadow: elevation tweens 1 -> 6 with the
            // overlay/activation reaction (`RoundSliderThumbShape`,
            // `slider_parts.dart:760-782`); the elevation sync system
            // repaints the table shadow from the binding.
            if (primary || upper)
                && let Some(mut elevation) = theme_elevation
            {
                let target_dp = state.thumb_elevation_dp(overlay_progress);
                if (elevation.dp() - target_dp).abs() > f32::EPSILON {
                    *elevation = ThemeElevation::at_dp(target_dp);
                }
            }
            if tap_dirty && secondary {
                let display = if secondary_span.is_some() {
                    Display::Flex
                } else {
                    Display::None
                };
                if node.display != display {
                    node.display = display;
                }
                if vertical {
                    if node.height != secondary_size_percent {
                        node.height = secondary_size_percent;
                    }
                    if node.bottom != secondary_start_percent {
                        node.bottom = secondary_start_percent;
                    }
                } else {
                    if node.width != secondary_size_percent {
                        node.width = secondary_size_percent;
                    }
                    if node.left != secondary_start_percent {
                        node.left = secondary_start_percent;
                    }
                }
            }
            if tap_dirty && active_track {
                if vertical {
                    if node.height != span_percent {
                        node.height = span_percent;
                    }
                    if node.bottom != start_percent {
                        node.bottom = start_percent;
                    }
                } else {
                    if node.width != span_percent {
                        node.width = span_percent;
                    }
                    if node.left != start_percent {
                        node.left = start_percent;
                    }
                }
            }
            if stop_dot {
                let root_length = root_nodes.get(entity).map_or(
                    SLIDER_DEFAULT_LENGTH_DP,
                    |(root_node, computed)| {
                        super::slider_indicator::measured_track_length_dp(
                            computed,
                            if vertical {
                                root_node.height
                            } else {
                                root_node.width
                            },
                            vertical,
                            SLIDER_DEFAULT_LENGTH_DP,
                        )
                    },
                );
                let trailing_fraction = 1.0
                    - (state.track_thickness_dp() / 2.0)
                        / inset.content_length(root_length).max(1.0);
                let visible = state.generation.is_2024()
                    && state.steps.is_none()
                    && displayed_fraction < trailing_fraction - 1.0e-4;
                let display = if visible {
                    Display::Flex
                } else {
                    Display::None
                };
                if node.display != display {
                    node.display = display;
                }
            }
            if overlay_follow && overlay {
                if vertical {
                    if node.bottom != thumb_percent {
                        node.bottom = thumb_percent;
                    }
                } else if node.left != thumb_percent {
                    node.left = thumb_percent;
                }
                // WP-6/SL5: halo radius tweens 0 -> 24 (diameter 48)
                // with the reaction, at primary@0.10 full strength.
                let progress = overlay_progress.clamp(0.0, 1.0);
                let size = super::slider_state::SLIDER_OVERLAY_DP * progress;
                let size_val = Val::Px(size);
                if node.width != size_val {
                    node.width = size_val;
                }
                if node.height != size_val {
                    node.height = size_val;
                }
                let half_neg = Val::Px(-size / 2.0);
                if node.margin.left != half_neg {
                    node.margin.left = half_neg;
                }
                if vertical {
                    if node.margin.bottom != half_neg {
                        node.margin.bottom = half_neg;
                    }
                } else if node.margin.top != half_neg {
                    node.margin.top = half_neg;
                }
                if let (Some(mut background), Some(scheme)) = (background, scheme.as_ref()) {
                    // WP-27-1: a themed overlay colour wins over the
                    // generation primary while set.
                    let overlay_token = style_ref
                        .overlay_token(effective_interaction)
                        .unwrap_or(SemanticToken::Primary);
                    let color = scheme.color(overlay_token).with_alpha(0.10 * progress);
                    if background.0 != color {
                        background.0 = color;
                    }
                }
            } else if fade_dirty && paint_role.is_some() {
                // The background move stays inside the branch body so
                // the settled-live branch below keeps its own access.
                if let (Some(mut background), Some(scheme)) = (background, scheme.as_ref()) {
                    let disabled_mix = (1.0 - enable_progress).clamp(0.0, 1.0);
                    // WP-26-2: both fade ends resolve live from the stored
                    // properties (enabled end against the enabled
                    // interaction, disabled end from the dedicated disabled
                    // properties at the M3 alphas, `onSurface` otherwise).
                    let fade_color = match paint_role {
                        Some(SliderPaintRole::InactiveTrack) => {
                            scheme.color(live_enabled.inactive_track).mix(
                                &slider_disabled_role_color(
                                    scheme,
                                    live_disabled.inactive_track,
                                    StateLayerTokens::DISABLED_CONTAINER,
                                ),
                                disabled_mix,
                            )
                        }
                        Some(SliderPaintRole::SecondaryTrack) => scheme
                            .color(live_enabled.secondary_track)
                            .with_alpha(SLIDER_SECONDARY_ALPHA)
                            .mix(
                                &live_disabled.secondary_track.map_or_else(
                                    || slider_secondary_track_color(scheme, state.generation, true),
                                    |token| {
                                        disabled_color_for(
                                            scheme,
                                            scheme.color(token),
                                            if state.generation.is_2024() {
                                                0.38
                                            } else {
                                                0.12
                                            },
                                        )
                                    },
                                ),
                                disabled_mix,
                            ),
                        Some(SliderPaintRole::Thumb) => scheme.color(live_enabled.thumb).mix(
                            &slider_disabled_thumb_color(
                                scheme,
                                live_disabled.thumb,
                                state.generation,
                            ),
                            disabled_mix,
                        ),
                        Some(SliderPaintRole::ActiveTrack) | None => {
                            scheme.color(live_enabled.active_track).mix(
                                &slider_disabled_active_color(
                                    scheme,
                                    live_disabled.active_track,
                                    live_disabled.inactive_track,
                                ),
                                disabled_mix,
                            )
                        }
                    };
                    if background.0 != fade_color {
                        background.0 = fade_color;
                    }
                    if fade_settled_now {
                        // Bindings follow the settled end state so the
                        // theme-colour sync keeps this colour afterwards.
                        let (token, alpha) = if state.disabled {
                            (None, None)
                        } else {
                            match paint_role {
                                Some(SliderPaintRole::SecondaryTrack) => (
                                    Some(live_enabled.secondary_track),
                                    Some(SLIDER_SECONDARY_ALPHA),
                                ),
                                Some(SliderPaintRole::InactiveTrack) => {
                                    (Some(live_enabled.inactive_track), None)
                                }
                                Some(SliderPaintRole::Thumb) => (Some(live_enabled.thumb), None),
                                Some(SliderPaintRole::ActiveTrack) | None => {
                                    (Some(live_enabled.active_track), None)
                                }
                            }
                        };
                        sync_slider_binding(
                            &mut commands,
                            child,
                            token,
                            alpha,
                            binding,
                            binding_alpha,
                        );
                    }
                }
            } else if !fade_dirty && let Some(role) = paint_role {
                // Settled live paint (WP-26-2/MAT-31): resolve against
                // the current interaction and write only on change.
                // Enabled paints bind their token; disabled paints are
                // direct colours with the binding removed, exactly
                // like the spawn paths.
                let (enabled_token, enabled_alpha, disabled_token, disabled_alpha) = match role {
                    SliderPaintRole::ActiveTrack => (
                        live_enabled.active_track,
                        None,
                        live_disabled.active_track,
                        StateLayerTokens::DISABLED_CONTENT,
                    ),
                    SliderPaintRole::InactiveTrack => (
                        live_enabled.inactive_track,
                        None,
                        live_disabled.inactive_track,
                        StateLayerTokens::DISABLED_CONTAINER,
                    ),
                    SliderPaintRole::SecondaryTrack => (
                        live_enabled.secondary_track,
                        Some(SLIDER_SECONDARY_ALPHA),
                        None,
                        0.0,
                    ),
                    SliderPaintRole::Thumb => (
                        live_enabled.thumb,
                        None,
                        live_disabled.thumb,
                        StateLayerTokens::DISABLED_CONTENT,
                    ),
                };
                if state.disabled {
                    sync_slider_binding(&mut commands, child, None, None, binding, binding_alpha);
                    if let (Some(mut background), Some(scheme)) = (background, scheme.as_ref()) {
                        let color = if role == SliderPaintRole::SecondaryTrack {
                            slider_secondary_track_color(scheme, state.generation, true)
                        } else if role == SliderPaintRole::Thumb {
                            slider_disabled_thumb_color(scheme, disabled_token, state.generation)
                        } else if role == SliderPaintRole::ActiveTrack {
                            slider_disabled_active_color(
                                scheme,
                                disabled_token,
                                live_disabled.inactive_track,
                            )
                        } else {
                            slider_disabled_role_color(scheme, disabled_token, disabled_alpha)
                        };
                        if background.0 != color {
                            background.0 = color;
                        }
                    }
                } else {
                    sync_slider_binding(
                        &mut commands,
                        child,
                        Some(enabled_token),
                        enabled_alpha,
                        binding,
                        binding_alpha,
                    );
                    if let (Some(mut background), Some(scheme)) = (background, scheme.as_ref()) {
                        let color = scheme.color(enabled_token);
                        let color = enabled_alpha.map_or(color, |alpha| color.with_alpha(alpha));
                        if background.0 != color {
                            background.0 = color;
                        }
                    }
                }
            }
        }
        // WP-26-2: the value-indicator bubble fill resolves live too
        // (its binding existed at spawn; the token now follows the
        // interaction instead of the spawn seed).
        for child in children.iter().copied() {
            if let Ok((_, _, _, _, mut background, binding)) = bubbles.get_mut(child) {
                sync_slider_binding(
                    &mut commands,
                    child,
                    Some(bubble_token),
                    None,
                    binding,
                    None,
                );
                if let Some(scheme) = scheme.as_ref() {
                    let color = scheme.color(bubble_token);
                    if background.0 != color {
                        background.0 = color;
                    }
                }
            }
        }
    }
}

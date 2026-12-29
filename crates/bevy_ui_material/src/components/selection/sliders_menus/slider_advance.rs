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
    Md3SliderActiveTrack, Md3SliderEnableTransition, Md3SliderEndOverlay, Md3SliderGeneration,
    Md3SliderInactiveTrack, Md3SliderOrientation, Md3SliderOverlay, Md3SliderOverlayState,
    Md3SliderPrimaryThumb, Md3SliderSecondaryTrack, Md3SliderState, Md3SliderStopDot,
    Md3SliderStyleProperties, Md3SliderTapAnimation, Md3SliderTrailingTrack, Md3SliderUpperThumb,
    Md3SliderValueBubble, SLIDER_DEFAULT_LENGTH_DP, SLIDER_ENABLE_SECS, SLIDER_OVERLAY_DP,
    SLIDER_OVERLAY_SECS, SLIDER_SECONDARY_ALPHA, slider_active_span_for, slider_percent,
    slider_secondary_span, slider_secondary_track_color,
};
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::elevation::ThemeElevation;
use crate::foundations::state_layer::{
    StateLayerTokens, disabled_color_for, srgb_blended_color, srgb_matched_color,
    srgb_matched_color_to,
};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeColorAlpha};
use bevy::color::{Alpha, Color, Mix};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Has, With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::InputFocus;
use bevy::picking::hover::{HoverMap, PickingInteraction};
use bevy::picking::pointer::PointerLocation;
use bevy::time::Time;
use bevy::ui::{
    BackgroundColor, ComputedNode, Display, Node, UiGlobalTransform, UiRect, UiTransform, Val,
};
use bevy_ui_foundation::PointerSpace;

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
        (&Node, Option<&ComputedNode>, Option<&UiGlobalTransform>),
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
    pointers: Query<&PointerLocation>,
    space: PointerSpace,
    focus: Option<Res<InputFocus>>,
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
            Has<Md3SliderEndOverlay>,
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

        // --- Per-thumb hovering ------------------------------------------
        // Flutter tracks which thumb's 48 dp overlay rect contains the
        // pointer (`hoveringStartThumb`/`hoveringEndThumb`,
        // `range_slider.dart:1738-1743,1820-1827`), independently of the
        // whole-slider hover flag. Derive both from the pointer
        // location when picking data exists; fall back to the handle
        // `HoverMap` hits, then to the scripted root hover flag.
        let vertical = matches!(state.orientation, Md3SliderOrientation::Vertical);
        let rtl = theme
            .as_deref()
            .is_some_and(|theme| theme.direction.is_rtl())
            && !vertical;
        let inset = root_nodes.get(entity).map_or_else(
            |_| {
                super::slider_indicator::track_inset(
                    UiRect::ZERO,
                    vertical,
                    SLIDER_DEFAULT_LENGTH_DP,
                )
            },
            |(node, computed, _)| {
                super::slider_indicator::measured_track_inset(
                    node,
                    computed,
                    vertical,
                    SLIDER_DEFAULT_LENGTH_DP,
                )
                .1
            },
        );
        let (
            prev_hovering_start,
            prev_hovering_end,
            was_upper_focused,
            prev_focused_start,
            last_upper,
        ) = overlay_state
            .as_deref()
            .map_or((false, false, false, false, None), |reaction| {
                (
                    reaction.hovering_start,
                    reaction.hovering_end,
                    reaction.was_upper_focused,
                    reaction.was_focused_start,
                    reaction.last_upper,
                )
            });
        let upper_child = children.iter().copied().find(|child| {
            parts
                .get(*child)
                .is_ok_and(|(_, _, _, _, _, _, upper, ..)| upper)
        });
        // The focused thumb paints its focus disc at full size
        // (`range_slider.dart:1863-1895`); pointer selection moves
        // focus to the selected thumb (`_startInteraction`,
        // `:1601-1607`), so this reads `InputFocus` directly.
        let focused_upper = upper_child
            .is_some_and(|upper| focus.as_deref().and_then(InputFocus::get) == Some(upper));
        // Only range sliders paint a separate full-size focus disc
        // (`range_slider.dart:1863-1895`); the single slider's focus
        // merely forwards its one overlay reaction (`slider.dart`
        // `_updateForFocus`), which `_endInteraction` still reverses.
        let focused_start =
            state.kind.is_range() && focus.as_deref().and_then(InputFocus::get) == Some(entity);
        let focused_start_changed = focused_start != prev_focused_start;
        let (root_centre_dp, root_size_dp) = root_nodes.get(entity).map_or_else(
            |_| {
                (
                    bevy::math::Vec2::ZERO,
                    bevy::math::Vec2::new(SLIDER_DEFAULT_LENGTH_DP, SLIDER_OVERLAY_DP),
                )
            },
            |(_, computed, transform)| {
                let (inv, size) = computed.map_or((1.0, bevy::math::Vec2::ZERO), |node| {
                    (node.inverse_scale_factor(), node.size())
                });
                let centre = transform.map_or(bevy::math::Vec2::ZERO, |t| {
                    t.to_scale_angle_translation().2 * inv
                });
                (centre, size * inv)
            },
        );
        let thumb_centre_dp = |fraction: f32| {
            let pos = inset.position(fraction);
            if vertical {
                bevy::math::Vec2::new(
                    root_centre_dp.x,
                    (0.5 - pos).mul_add(root_size_dp.y, root_centre_dp.y),
                )
            } else {
                bevy::math::Vec2::new(
                    (pos - 0.5).mul_add(root_size_dp.x, root_centre_dp.x),
                    root_centre_dp.y,
                )
            }
        };
        let start_centre = thumb_centre_dp(super::slider_state::display_fraction(
            displayed_fraction,
            rtl,
        ));
        let end_centre = thumb_centre_dp(super::slider_state::display_fraction(
            state.normalized_range_end(),
            rtl,
        ));
        let in_overlay_rect = |centre: bevy::math::Vec2| {
            let half = SLIDER_OVERLAY_DP / 2.0;
            pointers.iter().any(|pointer| {
                pointer.location.as_ref().is_some_and(|location| {
                    let point = space.to_dp(location.position);
                    (point.x - centre.x).abs() <= half && (point.y - centre.y).abs() <= half
                })
            })
        };
        let has_pointer_location = pointers.iter().any(|pointer| pointer.location.is_some());
        let hover_hit = |want_upper: bool| {
            hover_map.as_deref().is_some_and(|map| {
                children.iter().any(|child| {
                    parts
                        .get(*child)
                        .is_ok_and(|(_, _, _, _, _, primary, upper, ..)| {
                            (if want_upper { upper } else { primary })
                                && map.values().any(|hits| hits.contains_key(child))
                        })
                })
            })
        };
        let (hovering_start, hovering_end) = if has_pointer_location {
            (
                in_overlay_rect(start_centre),
                state.kind.is_range() && in_overlay_rect(end_centre),
            )
        } else if hover_map.is_some() {
            (hover_hit(false), state.kind.is_range() && hover_hit(true))
        } else {
            // Picking-less hosts scripting the interaction flags:
            // the root hover stands in for the start thumb.
            (interaction.hovered, false)
        };
        let thumb_hover_changed =
            hovering_start != prev_hovering_start || hovering_end != prev_hovering_end;
        let upper_focus_changed = focused_upper != was_upper_focused;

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
            // Range sliders have no `_updateForFocus`: focus neither
            // forwards the overlay reaction nor latches it on loss
            // (`range_slider.dart` focus setters only repaint the
            // focus disc). The single slider forwards/reverses on
            // focus (`slider.dart` `_updateForFocus`).
            let is_range = state.kind.is_range();
            let focus_gain = !is_range && interaction.focused && !reaction.was_focused;
            let focus_loss = !is_range && !interaction.focused && reaction.was_focused;
            let release_edge = reaction.was_engaged && !engaged;
            if release_edge || focus_loss {
                reaction.overlay_suppressed = true;
            }
            // Per-thumb hover entry re-forwards too: Flutter's
            // `hoveringStartThumb`/`hoveringEndThumb` setters call
            // `_updateForHover` on every change
            // (`range_slider.dart:1401-1432`).
            let thumb_hover_enter =
                (hovering_start && !prev_hovering_start) || (hovering_end && !prev_hovering_end);
            if hover_enter || thumb_hover_enter || focus_gain || (engaged && !reaction.was_engaged)
            {
                reaction.overlay_suppressed = false;
            }
            reaction.was_engaged = engaged;
            reaction.was_focused = interaction.focused;
            reaction.was_hovered = interaction.hovered;
            reaction.hovering_start = hovering_start;
            reaction.hovering_end = hovering_end;
            reaction.was_upper_focused = focused_upper;
            reaction.was_focused_start = focused_start;
            // `_updateForHover` only shows the overlay while a thumb
            // itself is hovered (`range_slider.dart:1421-1432`);
            // focus forwards it only for the single-slider path —
            // for range sliders the focused thumb's disc is painted
            // separately at full size, and forwarding here would
            // keep the *selected* thumb's disc alive alongside it.
            let desired = f32::from(u8::from(
                !state.disabled
                    && (engaged
                        || (((interaction.hovered && (hovering_start || hovering_end))
                            || (!is_range && interaction.focused))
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
        // the reaction itself has settled; per-thumb hover/focus edges
        // repaint the discs even when the shared reaction is settled.
        let overlay_follow = tap_dirty
            || overlay_dirty
            || interaction.dragged
            || thumb_hover_changed
            || upper_focus_changed
            || focused_start_changed;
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

        let (active_start, active_span) = slider_active_span_for(state, displayed_fraction);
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
        // Flutter paint selection (`range_slider.dart:1859-1860`): a
        // thumb is selected when it was the last selection and the
        // other thumb is not hovered. Non-range sliders paint their
        // single overlay whenever the reaction runs.
        let is_range = state.kind.is_range();
        // Range 2023 inactive track: Flutter's M2 range defaults paint
        // `primary.withOpacity(0.24)` (`range_slider.dart` M2 class),
        // not the single slider's surface-container token. Painted as
        // a direct sRGB blend over the surface with no token binding,
        // like the disabled paints.
        let range2023_default_inactive =
            is_range && !state.generation.is_2024() && style_ref.inactive_track.is_none();
        let start_selected = !is_range || (last_upper == Some(false) && !hovering_end);
        let end_selected = is_range && last_upper == Some(true) && !hovering_start;
        let focused_end = focused_upper;
        let upper_percent = slider_percent(inset.position(super::slider_state::display_fraction(
            state.normalized_range_end(),
            rtl,
        )));

        let child_entities: Vec<Entity> = children.iter().copied().collect();
        for child in child_entities {
            if tap_dirty
                && let Ok((bubble, mut bubble_node, _, _, _, _)) = bubbles.get_mut(child)
                && !bubble.upper
            {
                // WP-6/SL4: keep the bubble on screen during tap runs.
                let bubble_w = match bubble_node.width {
                    Val::Px(w) => w,
                    _ => 36.0,
                };
                let root_w = root_nodes.get(entity).map_or(
                    SLIDER_DEFAULT_LENGTH_DP,
                    |(node, computed, _)| {
                        super::slider_indicator::measured_track_length_dp(
                            computed,
                            if vertical { node.height } else { node.width },
                            vertical,
                            SLIDER_DEFAULT_LENGTH_DP,
                        )
                    },
                );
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
                end_overlay,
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
                // Only the selected thumb tweens its pressed elevation
                // (`range_slider_parts.dart:858-860`); the other thumb
                // rests at the unpressed elevation.
                let selected = if upper { end_selected } else { start_selected };
                let target_dp = if selected {
                    state.thumb_elevation_dp(overlay_progress)
                } else {
                    state.thumb_elevation_dp(0.0)
                };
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
                    |(root_node, computed, _)| {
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
            // Per-thumb disc (`range_slider.dart:1897-1929`): the
            // end disc paints when the end thumb is selected or
            // hovered, the start disc likewise; a keyboard-focused
            // thumb always paints its disc at full size
            // (`:1863-1895`, `AlwaysStoppedAnimation(1.0)`).
            let (disc_percent, disc_visible, disc_focused) = if end_overlay {
                (upper_percent, end_selected || hovering_end, focused_end)
            } else {
                (
                    thumb_percent,
                    start_selected || hovering_start,
                    focused_start,
                )
            };
            // A theme switch re-solves a painted disc's colour; a
            // resting (invisible) disc keeps its spawn size until it
            // next paints.
            let disc_present = disc_focused || (disc_visible && overlay_progress > 0.0);
            if (overlay_follow || (theme_changed && disc_present)) && overlay {
                if vertical {
                    if node.bottom != disc_percent {
                        node.bottom = disc_percent;
                    }
                } else if node.left != disc_percent {
                    node.left = disc_percent;
                }
                // WP-6/SL5: halo radius tweens 0 -> 24 (diameter 48)
                // with the reaction, at primary@0.10 full strength.
                let progress = if disc_focused {
                    1.0
                } else if disc_visible {
                    overlay_progress.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let size = SLIDER_OVERLAY_DP * progress;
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
                    // Range sliders paint the overlay at
                    // `primary.withOpacity(0.12)` in both generations
                    // (`range_slider.dart` M2/M3 defaults); the single
                    // slider resolves dragged 0.10 / hovered 0.08 /
                    // focused 0.10 (`slider.dart` M3 defaults). A
                    // focused range thumb paints its focus disc under
                    // the overlay disc, so the alphas stack. Bevy
                    // blends in linear space where Flutter blends in
                    // sRGB, so the alpha is re-solved against the
                    // scheme surface (`srgb_matched_*`); the write
                    // below stays guarded, so idle frames at a
                    // settled theme never repaint, and a theme switch
                    // re-solves on the changed frame.
                    let fg = scheme.color(overlay_token);
                    let base_alpha = if is_range {
                        0.12
                    } else if effective_interaction.dragged {
                        0.10
                    } else if effective_interaction.hovered {
                        0.08
                    } else {
                        0.10
                    };
                    let color = if is_range && disc_focused && disc_visible {
                        let a_overlay = base_alpha * overlay_progress.clamp(0.0, 1.0);
                        let inner = srgb_blended_color(fg, scheme.surface, base_alpha);
                        let target = srgb_blended_color(fg, inner, a_overlay);
                        let stacked_nominal = f32::mul_add(
                            1.0 - base_alpha,
                            -f32::mul_add(base_alpha, -overlay_progress.clamp(0.0, 1.0), 1.0),
                            1.0,
                        );
                        srgb_matched_color_to(fg, scheme.surface, target, stacked_nominal)
                    } else {
                        srgb_matched_color(fg, scheme.surface, base_alpha * progress)
                    };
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
                            let enabled_end = if range2023_default_inactive {
                                srgb_blended_color(
                                    scheme.color(SemanticToken::Primary),
                                    scheme.surface,
                                    0.24,
                                )
                            } else {
                                scheme.color(live_enabled.inactive_track)
                            };
                            enabled_end.mix(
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
                                    if range2023_default_inactive {
                                        (None, None)
                                    } else {
                                        (Some(live_enabled.inactive_track), None)
                                    }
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
                } else if role == SliderPaintRole::InactiveTrack && range2023_default_inactive {
                    sync_slider_binding(&mut commands, child, None, None, binding, binding_alpha);
                    if let (Some(mut background), Some(scheme)) = (background, scheme.as_ref()) {
                        let color = srgb_blended_color(
                            scheme.color(SemanticToken::Primary),
                            scheme.surface,
                            0.24,
                        );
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

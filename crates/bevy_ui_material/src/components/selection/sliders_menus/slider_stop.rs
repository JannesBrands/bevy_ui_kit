//! Track-gap geometry and stop indicators for sliders (`MAT-01`/`MAT-02`,
//! md-inputs WP-30-2/WP-31), split from `slider_systems.rs` for the LOC limit.

#![allow(
    clippy::redundant_pub_crate,
    reason = "the selection runtime registers these private-module systems through a parent re-export"
)]

use super::slider_state::{
    Md3SliderActiveTrack, Md3SliderInactiveTrack, Md3SliderKind, Md3SliderLeadingStopDot,
    Md3SliderOrientation, Md3SliderState, Md3SliderStopDot, Md3SliderTapAnimation,
    Md3SliderTrailingTrack, SLIDER_DEFAULT_LENGTH_DP, display_span_start, normalize,
    slider_percent,
};
use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy::color::Color;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::{Has, With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::ui::{
    BackgroundColor, BorderRadius, ComputedNode, Display, Node, PositionType, UiRect, Val,
};
use bevy_ui_foundation::numeric::positive_or;

/// One painted slider track layout: the leading inactive segment
/// (`Md3SliderInactiveTrack`), the active segment, the optional trailing
/// inactive segment (`Md3SliderTrailingTrack`), and the 2024 stop-dot
/// visibility flags.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct SliderSegments {
    /// Leading inactive segment as `(start, span)` (or the full track).
    pub(super) inactive_first: Option<(f32, f32)>,
    /// Active segment as `(start, span)`.
    pub(super) active: Option<(f32, f32)>,
    /// Trailing inactive segment as `(start, span)`.
    pub(super) inactive_second: Option<(f32, f32)>,
    /// Leading 2024 range stop dot visible.
    pub(super) start_stop_visible: bool,
    /// Trailing 2024 stop dot visible.
    pub(super) end_stop_visible: bool,
}

/// Effective track gap in logical pixels: the resolved `trackGap` minus
/// half the thumb's resting-to-pressed width shrinking while the handle is
/// pressed/focused/dragged, matching Flutter's `_active` adjustment in
/// `slider.dart:1765-1778` and `range_slider.dart:1575-1585`.
pub(super) fn slider_effective_track_gap_dp(
    state: &Md3SliderState,
    interaction_active: bool,
) -> f32 {
    let base = state.track_gap_dp();
    if base <= 0.0 {
        return 0.0;
    }
    if interaction_active {
        let rest = state.handle_size_dp().0;
        let pressed = state.handle_size_dp_for_interaction(true).0;
        (rest - pressed).mul_add(-0.5, base).max(0.0)
    } else {
        base
    }
}

/// Resolves the painted track segments and stop-dot visibility for one
/// slider at `displayed_fraction` over a `root_length_dp` track.
pub(super) fn slider_track_segments(
    state: &Md3SliderState,
    interaction_active: bool,
    displayed_fraction: f32,
    root_length_dp: f32,
) -> SliderSegments {
    let length = root_length_dp.max(1.0);
    let thickness = state.track_thickness_dp().max(0.0);
    let gap_frac = (slider_effective_track_gap_dp(state, interaction_active) / length).min(0.5);
    let radius_frac = (thickness * 0.5) / length;
    let lower = displayed_fraction.clamp(0.0, 1.0);
    let upper = state.normalized_range_end().clamp(0.0, 1.0);
    let mut segments = SliderSegments::default();
    if gap_frac <= 0.0 {
        segments.inactive_first = Some((0.0, 1.0));
        segments.active = Some(match state.kind {
            Md3SliderKind::Range => (lower, (upper - lower).max(0.0)),
            Md3SliderKind::Centered => {
                let center = normalize(0.0, state.min, state.max);
                (lower.min(center), (lower - center).abs())
            }
            Md3SliderKind::Standard => (0.0, lower),
        });
    } else {
        match state.kind {
            Md3SliderKind::Range => {
                if lower > radius_frac {
                    let span = (lower - gap_frac).max(0.0);
                    segments.inactive_first = (span > 0.0).then_some((0.0, span));
                }
                if upper < 1.0 - radius_frac {
                    let start = (upper + gap_frac).min(1.0);
                    let span = (1.0 - start).max(0.0);
                    segments.inactive_second = (span > 0.0).then_some((start, span));
                }
                let start = lower + gap_frac;
                let end = upper - gap_frac;
                segments.active = (start < end).then_some((start, end - start));
            }
            Md3SliderKind::Standard => {
                if lower > radius_frac {
                    let span = (lower - gap_frac).max(0.0);
                    segments.active = (span > 0.0).then_some((0.0, span));
                }
                if lower < 1.0 - radius_frac {
                    let start = (lower + gap_frac).min(1.0);
                    let span = (1.0 - start).max(0.0);
                    segments.inactive_first = (span > 0.0).then_some((start, span));
                }
            }
            Md3SliderKind::Centered => {
                let center = normalize(0.0, state.min, state.max);
                segments.inactive_first = Some((0.0, 1.0));
                segments.active = if lower >= center {
                    let start = center;
                    let end = (lower - gap_frac).max(center);
                    (end > start).then_some((start, end - start))
                } else {
                    let start = (lower + gap_frac).min(center);
                    let end = center;
                    (end > start).then_some((start, end - start))
                };
            }
        }
    }
    if state.generation.is_2024() && state.steps.is_none() {
        let trailing_space = (thickness * 0.5) / length;
        let end_fraction = if state.kind.is_range() { upper } else { lower };
        segments.end_stop_visible = end_fraction < 1.0 - trailing_space - 1.0e-4;
        segments.start_stop_visible = state.kind.is_range() && lower > trailing_space + 1.0e-4;
    }
    segments
}

/// Spawns one 2024 stop indicator (4 dp dot) at the logical track end:
/// `leading = true` anchors it at the logical minimum, otherwise at the
/// logical maximum, mirrored under RTL and vertical orientations.
#[allow(
    clippy::too_many_arguments,
    clippy::fn_params_excessive_bools,
    reason = "stop-dot spawn mirrors the branchy orientation/leading/token spawn"
)]
pub(super) fn spawn_stop_dot(
    commands: &mut Commands,
    parent: Entity,
    vertical: bool,
    rtl: bool,
    leading: bool,
    radius: f32,
    offset: f32,
    visible: bool,
    color: Color,
    token: Option<SemanticToken>,
) -> Entity {
    let mut node = Node {
        position_type: PositionType::Absolute,
        width: Val::Px(radius * 2.0),
        height: Val::Px(radius * 2.0),
        border_radius: BorderRadius::all(Val::Px(radius)),
        display: if visible {
            Display::Flex
        } else {
            Display::None
        },
        ..Node::default()
    };
    if vertical {
        node.left = Val::Percent(50.0);
        node.margin = UiRect {
            left: Val::Px(-radius),
            ..UiRect::ZERO
        };
        if leading {
            node.bottom = Val::Px(offset);
        } else {
            node.top = Val::Px(offset);
        }
    } else {
        node.top = Val::Percent(50.0);
        node.margin = UiRect {
            top: Val::Px(-radius),
            ..UiRect::ZERO
        };
        let at_left = leading != rtl;
        if at_left {
            node.left = Val::Px(offset);
        } else {
            node.right = Val::Px(offset);
        }
    }
    let entity = commands
        .spawn((
            Md3SliderStopDot,
            node,
            BackgroundColor(color),
            ChildOf(parent),
        ))
        .id();
    if leading {
        commands.entity(entity).insert(Md3SliderLeadingStopDot);
    }
    if let Some(token) = token {
        commands
            .entity(entity)
            .insert(ThemeBackgroundColor::new(token));
    }
    entity
}

/// Syncs every slider's track segments and 2024 stop indicators each frame.
///
/// Paints the gapped active/inactive track segments (`MAT-01`), keeps both
/// range stop dots bound to their own thumbs (`MAT-02`), and reacts to
/// interaction-state gap reduction.
///
/// Runs after the advance system so discrete tap animations and live repaints
/// win the frame.
pub(crate) fn sync_slider_track_geometry_system(
    theme: Option<Res<Md3Theme>>,
    sliders: Query<(
        Entity,
        &Md3SliderState,
        &Md3InteractionState,
        &Children,
        Option<&Md3SliderTapAnimation>,
    )>,
    root_nodes: Query<&ComputedNode, With<Md3SliderState>>,
    mut parts: Query<
        (
            &mut Node,
            Has<Md3SliderActiveTrack>,
            Has<Md3SliderInactiveTrack>,
            Has<Md3SliderTrailingTrack>,
            Has<Md3SliderStopDot>,
            Has<Md3SliderLeadingStopDot>,
        ),
        (
            Without<Md3SliderState>,
            Without<super::slider_state::Md3SliderValueBubble>,
        ),
    >,
) {
    for (entity, state, interaction, children, animation) in &sliders {
        let vertical = matches!(state.orientation, Md3SliderOrientation::Vertical);
        let root_length = root_nodes
            .get(entity)
            .map_or(SLIDER_DEFAULT_LENGTH_DP, |computed| {
                let extent = if vertical {
                    computed.size().y
                } else {
                    computed.size().x
                } * computed.inverse_scale_factor();
                positive_or(extent, SLIDER_DEFAULT_LENGTH_DP)
            });
        // Only an in-flight discrete tap animation may lag the logical
        // value; inactive animations can hold a stale displayed fraction
        // after a programmatic state write, so paint from the snapped state.
        let fraction = match animation {
            Some(animation) if animation.active => animation.displayed_fraction,
            _ => normalize(state.snapped_value(), state.min, state.max),
        };
        let interaction_active = interaction.pressed || interaction.focused || interaction.dragged;
        let segments = slider_track_segments(state, interaction_active, fraction, root_length);
        let rtl = theme
            .as_deref()
            .is_some_and(|theme| theme.direction.is_rtl())
            && !vertical;
        for child in children.iter().copied() {
            let Ok((mut node, active, inactive, trailing, stop_dot, leading_stop)) =
                parts.get_mut(child)
            else {
                continue;
            };
            if active {
                paint_segment(&mut node, vertical, rtl, segments.active);
            } else if trailing {
                paint_segment(&mut node, vertical, rtl, segments.inactive_second);
            } else if inactive {
                paint_segment(&mut node, vertical, rtl, segments.inactive_first);
            } else if stop_dot {
                let visible = if leading_stop {
                    segments.start_stop_visible
                } else {
                    segments.end_stop_visible
                };
                let display = if visible {
                    Display::Flex
                } else {
                    Display::None
                };
                if node.display != display {
                    node.display = display;
                }
            }
        }
    }
}

/// Positions one track segment node from its normalised `(start, span)`, or
/// hides the node when the segment does not paint.
///
/// Vertical sliders drive `bottom`/`height` and horizontal sliders
/// `left`/`width`; `rtl` mirrors the start through `display_span_start`.
/// Values are only written when they change, so an idle frame does not
/// re-dirty layout.
fn paint_segment(node: &mut Mut<'_, Node>, vertical: bool, rtl: bool, segment: Option<(f32, f32)>) {
    // Compare through the shared dereference first: a mutable
    // dereference marks `Node` changed even for a same-value store,
    // which would re-dirty layout on every idle frame.
    let Some((start, span)) = segment else {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    };
    if node.display != Display::Flex {
        node.display = Display::Flex;
    }
    let start_pos = slider_percent(display_span_start(start, span, rtl));
    let span_pct = slider_percent(span);
    if vertical {
        if node.height != span_pct {
            node.height = span_pct;
        }
        if node.bottom != start_pos {
            node.bottom = start_pos;
        }
    } else {
        if node.width != span_pct {
            node.width = span_pct;
        }
        if node.left != start_pos {
            node.left = start_pos;
        }
    }
}

//! Slider paint helpers (md-inputs WP-9), split from `slider_systems.rs`
//! for the line limit: the shared active-span/thumb/tick painting, the
//! pressed/focused thumb resize, and the secondary-track repaint.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use super::slider_indicator::SliderTrackInset;
use super::slider_state::{
    Md3SliderActiveTrack, Md3SliderGeneration, Md3SliderPrimaryThumb, Md3SliderSecondaryTrack,
    Md3SliderState, Md3SliderTick, Md3SliderUpperThumb, Md3SliderValueBubble, slider_percent,
    slider_secondary_span, slider_secondary_track_color, slider_tick_color,
};
use crate::components::containment::shape_to_border_radius;
use crate::foundations::color::Md3ColorScheme;
use crate::foundations::shape::ShapeSpec;
use crate::foundations::theme::ThemeBackgroundColor;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::Query;
use bevy::ui::{BackgroundColor, BorderRadius, Display, Node, Val};

/// Paints the active track segment, one thumb, and the tick marks for a
/// normalised `(active_start, active_span)` span plus the thumb's percent.
///
/// Shared by the primary-handle value-change path and the custom
/// upper-thumb drag (which differ only in which thumb `paint_thumb` moves),
/// so the track/tick painting exists exactly once.
pub(super) fn paint_slider_span(
    children: &Children,
    vertical: bool,
    active_start: f32,
    active_span: f32,
    thumb_fraction: f32,
    rtl: bool,
    inset: SliderTrackInset,
    disabled: bool,
    generation: Md3SliderGeneration,
    scheme: Option<&Md3ColorScheme>,
    active_tracks: &mut Query<
        &mut Node,
        (
            With<Md3SliderActiveTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderValueBubble>,
        ),
    >,
    ticks: &mut Query<(&Md3SliderTick, &mut BackgroundColor)>,
    mut paint_thumb: impl FnMut(Entity, Val),
) {
    // WP-13/X3: under RTL the painted anchor/fraction mirror; tick
    // colours stay in logical space below. Logical fractions then map
    // through the track inset (`getPreferredRect`, `slider_parts.dart`).
    let start_percent = slider_percent(inset.position(super::slider_state::display_span_start(
        active_start,
        active_span,
        rtl,
    )));
    let span_percent = slider_percent(inset.span(active_span));
    let thumb_percent =
        slider_percent(inset.position(super::slider_state::display_fraction(thumb_fraction, rtl)));
    for child in children.iter().copied() {
        if let Ok(mut node) = active_tracks.get_mut(child) {
            // Guard every store: a mutable dereference flags the node
            // changed even when the painted value is unchanged.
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
        paint_thumb(child, thumb_percent);
        if let Ok((tick, mut background)) = ticks.get_mut(child)
            && let Some(scheme) = scheme
        {
            let color = slider_tick_color(
                scheme,
                generation,
                tick.position,
                active_start,
                active_span,
                disabled,
            );
            if background.0 != color {
                background.0 = color;
            }
        }
    }
}

/// Returns the corner radius one painted slider part carries
/// (WP-27-1/MAT-31-Rest).
///
/// The resolved shape slot is clamped to the part's short edge when set;
/// otherwise the generation fallback radius applies, the half-thickness /
/// half-size pill radius the spawn painted before the geometry slots
/// existed.
pub(super) fn shape_border_radius(
    shape: Option<ShapeSpec>,
    short_edge_dp: f32,
    fallback_radius_dp: f32,
) -> BorderRadius {
    shape.map_or_else(
        || BorderRadius::all(Val::Px(fallback_radius_dp)),
        |shape| shape_to_border_radius(shape.clamped_to(short_edge_dp)),
    )
}

/// Resizes one thumb node for an `(along-track, cross-track)` handle size (T15).
///
/// Width/height, the along-track centring margin, and the pill radius follow
/// the size, so a narrowed 2024 handle stays centred on its percent anchor. A
/// resolved `thumbShape` slot replaces the pill radius (WP-27-1/MAT-31-Rest).
pub(super) fn resize_slider_thumb(
    node: &mut Mut<'_, Node>,
    vertical: bool,
    handle_size: (f32, f32),
    thumb_shape: Option<ShapeSpec>,
) {
    let (along, cross) = handle_size;
    if vertical {
        if node.width != Val::Px(cross) {
            node.width = Val::Px(cross);
        }
        if node.height != Val::Px(along) {
            node.height = Val::Px(along);
        }
        if node.margin.bottom != Val::Px(-along / 2.0) {
            node.margin.bottom = Val::Px(-along / 2.0);
        }
    } else {
        if node.width != Val::Px(along) {
            node.width = Val::Px(along);
        }
        if node.height != Val::Px(cross) {
            node.height = Val::Px(cross);
        }
        if node.margin.left != Val::Px(-along / 2.0) {
            node.margin.left = Val::Px(-along / 2.0);
        }
    }
    let radius = shape_border_radius(thumb_shape, along.min(cross), along / 2.0);
    if node.border_radius != radius {
        node.border_radius = radius;
    }
}

/// Moves one thumb node to `thumb_percent`, resizing it when
/// `handle_size` is `Some` (T15 pressed/focused narrowing).
pub(super) fn paint_slider_thumb(
    node: &mut Mut<'_, Node>,
    vertical: bool,
    thumb_percent: Val,
    handle_size: Option<(f32, f32)>,
    thumb_shape: Option<ShapeSpec>,
) {
    if vertical {
        if node.bottom != thumb_percent {
            node.bottom = thumb_percent;
        }
    } else if node.left != thumb_percent {
        node.left = thumb_percent;
    }
    if let Some(size) = handle_size {
        resize_slider_thumb(node, vertical, size, thumb_shape);
    }
}

/// Repaints the secondary track segment for a primary-handle `fraction` (T14/MAT-10).
///
/// The segment follows the thumb while dragging, appears when the value
/// drops below the secondary value, and hides (`Display::None`) once the
/// thumb passes it. The colour is refreshed from the current scheme
/// whenever one is available.
#[allow(
    clippy::too_many_arguments,
    reason = "observer wiring; each query mirrors one slider facet"
)]
pub(super) fn paint_slider_secondary_track(
    children: &Children,
    vertical: bool,
    state: &Md3SliderState,
    fraction: f32,
    rtl: bool,
    inset: SliderTrackInset,
    scheme: Option<&Md3ColorScheme>,
    secondary_tracks: &mut Query<
        (
            &mut Node,
            &mut BackgroundColor,
            Option<&ThemeBackgroundColor>,
        ),
        (
            With<Md3SliderSecondaryTrack>,
            Without<Md3SliderState>,
            Without<Md3SliderPrimaryThumb>,
            Without<Md3SliderUpperThumb>,
            Without<Md3SliderValueBubble>,
            Without<Md3SliderTick>,
            Without<Md3SliderActiveTrack>,
        ),
    >,
) {
    let span = slider_secondary_span(state, fraction);
    let (start, size) = span.unwrap_or((fraction, 0.0));
    let start_percent =
        slider_percent(inset.position(super::slider_state::display_span_start(start, size, rtl)));
    let size_percent = slider_percent(inset.span(size));
    for child in children.iter().copied() {
        let Ok((mut node, mut background, binding)) = secondary_tracks.get_mut(child) else {
            continue;
        };
        let display = if span.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if vertical {
            if node.height != size_percent {
                node.height = size_percent;
            }
            if node.bottom != start_percent {
                node.bottom = start_percent;
            }
        } else {
            if node.width != size_percent {
                node.width = size_percent;
            }
            if node.left != start_percent {
                node.left = start_percent;
            }
        }
        // WP-24-5: a bound secondary track (the enabled spawn path,
        // themed or default) is owned by the theme sync through its
        // `ThemeBackgroundColor` + alpha binding; only the unbound
        // disabled paint is rewritten here.
        if binding.is_none()
            && let Some(scheme) = scheme
        {
            let color = slider_secondary_track_color(scheme, state.generation, state.disabled);
            if background.0 != color {
                background.0 = color;
            }
        }
    }
}

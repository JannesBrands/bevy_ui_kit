//! Sliding segmented-control painting, split from `mod.rs` for the
//! LOC limit (WP-10).
//!
//! Covers the spring thumb geometry, the separator fade, and the
//! per-segment content effects (pressed fade, press scale, highlight
//! weight) Flutter paints in `_Segment`/`_SegmentSeparator`
//! (`sliding_segmented_control.dart:126-128,187-307,1480-1499`).

use super::super::segmented_shared::{
    blended_against_backdrop_dynamic, exact_against_backdrop_dynamic,
};
use super::super::shared::{CupertinoControlPart, PartVisuals};
use super::{
    CupertinoSlidingSegmentedControlState, SLIDING_SEGMENTED_MOMENTARY_MAX_SCALE,
    SLIDING_SEGMENTED_SEPARATOR_COLOR, SLIDING_SEGMENTED_SEPARATOR_INSET_DP,
    SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP, SLIDING_SEGMENTED_SPRING_DAMPING,
    SLIDING_SEGMENTED_SPRING_STIFFNESS, SLIDING_SEGMENTED_VERTICAL_PADDING_DP,
};
use crate::foundation::UiOpacity;
use crate::foundation::motion::{
    EasingCurve, SpringScalar, TimedCurve, Tween, TweenSequence, TweenSequenceItem,
};
use crate::foundations::colors::CupertinoDynamicColor;
use bevy::ecs::component::Component;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::text::{FontWeight, TextFont};
use bevy::ui::Val;

/// Per-segment content visuals the shared `PartVisuals` query does not
/// carry: the pressed-content `UiOpacity` fade and the `TextFont`
/// (highlight weight) of a sliding segment. Kept separate from
/// `PartVisuals` so the other selection widgets' paint queries stay
/// untouched (WP-10).
pub(in crate::components::selection) type SlidingSegmentContentVisuals<'a> =
    (Option<&'a mut UiOpacity>, Option<&'a mut TextFont>);

/// Paints the sliding thumb geometry/scale, the separator fade, and
/// every segment's content (colour, pressed fade, press scale,
/// highlight weight).
///
/// The label emphasis follows the highlighted segment (the drag
/// highlight while dragging, the committed selection otherwise),
/// repainted on every selection/highlight change — Flutter rebuilds
/// the segment subtree when `highlighted` changes. Enabled segments
/// inherit the theme text colour (WP-10/C22: Flutter's `null` colour
/// resolves through the ambient `DefaultTextStyle`); emphasis is the
/// w500→w600 weight step, not a colour change.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive paint of thumb geometry, separator fade, and per-segment content effects"
)]
pub(in crate::components::selection) fn paint_sliding_segments(
    children: &Children,
    state: &CupertinoSlidingSegmentedControlState,
    rtl: bool,
    parts: &mut Query<PartVisuals<'_>>,
    content: &mut Query<SlidingSegmentContentVisuals<'_>>,
    clip_children: &Query<&Children>,
) {
    let left = state.thumb_spring.left_value();
    let width = state.thumb_spring.width_value();
    let scale = state.thumb_scale.value;
    let highlighted = state.highlighted_index();
    let thumb_visible = highlighted.is_some() && !state.is_momentary;
    let display_left = if rtl && width > 0.0 {
        state.width - left - width
    } else {
        left
    };
    let display_width = if thumb_visible { width } else { 0.0 };
    // Thumb press scale as geometry, anchored at the highlighted
    // segment's leading/trailing/centre edge (Flutter computes the
    // scaled `thumbRect` from the unscaled rect per segment location,
    // `sliding_segmented_control.dart:1442-1455`; Bevy's `UiTransform`
    // has no origin in 0.20, so the rect itself is scaled instead of
    // the transform — re-audit C-29).
    let count = state.values.len();
    let control_height = state.control_height();
    let base_height = 2.0f32
        .mul_add(-SLIDING_SEGMENTED_VERTICAL_PADDING_DP, control_height)
        .max(0.0);
    let scaled_width = display_width * scale;
    let scaled_height = base_height * scale;
    let scaled_top =
        (base_height - scaled_height).mul_add(0.5, SLIDING_SEGMENTED_VERTICAL_PADDING_DP);
    let visual_highlighted = highlighted.map(|index| {
        if rtl && count > 0 {
            count - 1 - index
        } else {
            index
        }
    });
    let anchored_left = match visual_highlighted {
        Some(0) => display_left,
        Some(visual) if visual + 1 == count => display_left + display_width - scaled_width,
        _ => (display_width - scaled_width).mul_add(0.5, display_left),
    };
    let thumb_left = if thumb_visible {
        anchored_left
    } else {
        display_left
    };
    let thumb_width = if thumb_visible { scaled_width } else { 0.0 };
    let separator_alpha = SLIDING_SEGMENTED_SEPARATOR_COLOR.to_srgba().alpha;
    // Translucent nominal colours are re-solved against their paint
    // backdrops so Bevy's linear blend lands on Flutter's sRGB
    // blend: the separator over the opaque track composite over
    // the scaffold, and disabled content over what is really
    // behind it (the thumb for the highlighted segment, the track
    // composite otherwise — solved per segment in the loop below).
    let track_backdrop = blended_against_backdrop_dynamic(
        &state.scaffold_color,
        &state.background_color.unwrap_or(state.scaffold_color),
        1.0,
    );
    let mut separator_index = 0_usize;
    for child in children.iter().copied() {
        let Ok((part, node, _, _, background, _, _, _, text_color, transform)) =
            parts.get_mut(child)
        else {
            continue;
        };
        match *part {
            // The thumb lives under its clip node; paint it through
            // the clip node's children.
            CupertinoControlPart::SlidingThumbClip => {
                if let Some(thumb_entity) =
                    clip_children.get(child).ok().and_then(|clip_children| {
                        clip_children.iter().copied().find(|grandchild| {
                            parts
                                .get(*grandchild)
                                .is_ok_and(|(part, ..)| *part == CupertinoControlPart::SlidingThumb)
                        })
                    })
                    && let Ok((_, thumb_node, _, _, thumb_bg, _, _, _, _, thumb_transform)) =
                        parts.get_mut(thumb_entity)
                {
                    if let Some(mut node) = thumb_node {
                        node.left = Val::Px(thumb_left);
                        node.width = Val::Px(thumb_width);
                        node.top = Val::Px(scaled_top);
                        node.height = Val::Px(scaled_height);
                    }
                    if let Some(mut transform) = thumb_transform {
                        transform.scale = Vec2::ONE;
                    }
                    if let Some(mut background) = thumb_bg {
                        background.0 = state.thumb_color;
                    }
                }
            }
            CupertinoControlPart::SlidingSeparator => {
                // Separator k sits between segments k and k+1 and
                // fades while either neighbour is highlighted (the
                // 412 ms `animateTo` ease on the separator controller,
                // `sliding_segmented_control.dart:264-275`).
                let boundary = state.segment_left(separator_index + 1);
                let mut sep_left = boundary - SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP;
                if rtl {
                    sep_left = state.width - sep_left - SLIDING_SEGMENTED_SEPARATOR_WIDTH_DP;
                }
                if let Some(mut node) = node {
                    node.left = Val::Px(sep_left);
                    node.top = Val::Px(
                        SLIDING_SEGMENTED_VERTICAL_PADDING_DP
                            + SLIDING_SEGMENTED_SEPARATOR_INSET_DP,
                    );
                    node.height = Val::Px(
                        2.0f32
                            .mul_add(
                                -(SLIDING_SEGMENTED_VERTICAL_PADDING_DP
                                    + SLIDING_SEGMENTED_SEPARATOR_INSET_DP),
                                control_height,
                            )
                            .max(0.0),
                    );
                }
                if let Some(mut background) = background {
                    let opacity = state.separator_opacity_at(separator_index);
                    let nominal = CupertinoDynamicColor::new(SLIDING_SEGMENTED_SEPARATOR_COLOR)
                        .with_alpha(separator_alpha * opacity);
                    background.0 = exact_against_backdrop_dynamic(&track_backdrop, &nominal, 1.0);
                }
                separator_index += 1;
            }
            CupertinoControlPart::SlidingSegment(value) => {
                let Some(index) = state
                    .values
                    .iter()
                    .position(|candidate| candidate == &value)
                else {
                    continue;
                };
                if let Some(mut text_color) = text_color {
                    text_color.0 = if state.is_segment_disabled(value) {
                        let backdrop = if highlighted == Some(index) && !state.is_momentary {
                            &state.thumb_color
                        } else {
                            &track_backdrop
                        };
                        exact_against_backdrop_dynamic(
                            backdrop,
                            &super::SLIDING_SEGMENTED_DISABLED_CONTENT_COLOR,
                            1.0,
                        )
                    } else {
                        // The pressed-content fade bakes into the
                        // text colour alpha, solved against the
                        // track composite: Flutter's `AnimatedOpacity`
                        // blends in sRGB, while a nominal `UiOpacity`
                        // would blend in Bevy's linear space and
                        // fade the glyphs much faster than Flutter.
                        exact_against_backdrop_dynamic(
                            &track_backdrop,
                            &state.content_color,
                            state.content_opacity_at(index),
                        )
                    };
                }
                if let Some(mut transform) = transform {
                    transform.scale = Vec2::splat(state.content_scale_at(index));
                }
                if let Ok((opacity, font)) = content.get_mut(child) {
                    if let Some(mut opacity) = opacity {
                        // The fade lives in the solved text colour
                        // alpha above; the node opacity stays 1.
                        opacity.0 = 1.0;
                    }
                    if let Some(mut font) = font {
                        // The animated highlight weight (w500..w600
                        // lerp, settled at the target at rest).
                        font.weight = FontWeight(state.content_weight_at(index));
                    }
                }
            }
            _ => {}
        }
    }
}

// ── Measurement probes and spring helpers (moved from `mod.rs` for the LOC limit) ──

/// Creates a settled opacity tween pinned at `value` over
/// `duration_secs` with Flutter's `Curves.ease` (the implicit-widget
/// fade curve, `sliding_segmented_control.dart:201-204`).
pub(super) fn settled_opacity_tween(value: f32, duration_secs: f32) -> TimedCurve {
    let mut tween = TimedCurve::new(value, value, duration_secs, EasingCurve::Ease);
    tween.elapsed_secs = tween.duration_secs;
    tween.completed = true;
    tween
}

/// Hidden w600 measurement probe of one segment, carrying the
/// segment's application value.
///
/// Flutter's `_Segment` stacks the visible child over a hidden
/// w600 copy in an `IndexedStack`
/// (`sliding_segmented_control.dart:198-232`), so the segment's
/// intrinsic width is the w600 width even while the painted label
/// is w500. The kit spawns one hidden, non-pickable probe text per
/// segment at w600 (never painted, no accessibility node) and the
/// width sync measures it for the intrinsic basis.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlidingSegmentMeasureProbe(pub u32);

/// Spring parameters of the sliding-segment thumb/content animations
/// (`_kThumbSpringAnimationSimulation`: mass 1, stiffness 503.551,
/// damping 44.8799).
pub(super) fn sliding_segment_spring(initial: f32) -> SpringScalar {
    SpringScalar::new(initial).with_params(
        SLIDING_SEGMENTED_SPRING_STIFFNESS,
        SLIDING_SEGMENTED_SPRING_DAMPING,
    )
}

/// Evaluates Flutter's momentary press `TweenSequence`.
///
/// Mirrors `sliding_segmented_control.dart:157-171`: scale
/// `start_scale → 1.05` over the first 50 % of the spring-driven
/// controller progress, then `1.05 → 1.0` over the second 50 %.
/// Composed from the foundation [`TweenSequence`] primitive.
#[must_use]
pub fn sliding_segment_momentary_pulse(start_scale: f32, progress: f32) -> f32 {
    let peak = SLIDING_SEGMENTED_MOMENTARY_MAX_SCALE;
    let sequence = TweenSequence::new(vec![
        TweenSequenceItem::new(Tween::new(start_scale, peak), 50.0),
        TweenSequenceItem::new(Tween::new(peak, 1.0), 50.0),
    ]);
    sequence.transform(progress)
}

/// Per-segment momentary press pulse state (Flutter's `_Segment`
/// `TweenSequence` driven by `_kThumbSpringAnimationSimulation`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlidingSegmentPulse {
    /// Scale the pulse sequence started from (the current animated scale
    /// when the press began).
    pub start_scale: f32,
    /// Spring driving the pulse progress from `0.0` to `1.0`; restarted
    /// from rest on every `shouldScaleContent` transition.
    pub progress: SpringScalar,
    /// Whether a press pulse is active (cleared when the press ends and
    /// the linear return-to-`1.0` spring takes over).
    pub active: bool,
}

impl SlidingSegmentPulse {
    /// Settled, inactive pulse at scale `1.0`.
    #[must_use]
    pub fn settled() -> Self {
        Self {
            start_scale: 1.0,
            progress: sliding_segment_spring(0.0),
            active: false,
        }
    }

    /// Restarts the pulse progress spring from rest (`animateWith`)
    /// starting at `start_scale`.
    pub(super) fn restart(&mut self, start_scale: f32) {
        self.start_scale = start_scale;
        self.progress = sliding_segment_spring(0.0);
        self.progress.set_target_from_rest(1.0);
        self.active = true;
    }
}

///   animation stops") while keeping the current thumb rect so the
///   switch never jumps (CUP-61).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SlidingSegmentThumbSpring {
    /// Spring driving the thumb's left edge (logical pixels).
    pub left: SpringScalar,
    /// Spring driving the thumb's width (logical pixels).
    pub width: SpringScalar,
}

impl SlidingSegmentThumbSpring {
    /// Creates a settled spring at the given rect.
    #[must_use]
    pub fn new(left: f32, width: f32) -> Self {
        let spring = |initial: f32| {
            SpringScalar::new(initial).with_params(
                SLIDING_SEGMENTED_SPRING_STIFFNESS,
                SLIDING_SEGMENTED_SPRING_DAMPING,
            )
        };
        Self {
            left: spring(left),
            width: spring(width),
        }
    }

    /// Current thumb left edge.
    #[must_use]
    pub const fn left_value(&self) -> f32 {
        self.left.value
    }

    /// Current thumb width.
    #[must_use]
    pub const fn width_value(&self) -> f32 {
        self.width.value
    }

    /// Retargets the spring from the current rect with zero velocity
    /// (Flutter's `animateWith` starts a new simulation at rest).
    pub const fn set_target(&mut self, left: f32, width: f32) {
        self.left.set_target_from_rest(left);
        self.width.set_target_from_rest(width);
    }

    /// Pins the spring at a rect with zero velocity (used while the thumb
    /// follows a pointer drag directly).
    pub const fn set_current(&mut self, left: f32, width: f32) {
        self.left.value = left;
        self.left.target = left;
        self.left.reset_velocity();
        self.width.value = width;
        self.width.target = width;
        self.width.reset_velocity();
    }

    /// Returns `true` when both axes are settled at their targets.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.left.is_settled() && self.width.is_settled()
    }

    /// Advances both axes by `dt_secs` (analytically exact). Under
    /// reduced motion the spring snaps to its targets.
    #[must_use]
    pub fn step(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        if reduced_motion {
            let left_changed = self.left.step(0.0, true);
            let width_changed = self.width.step(0.0, true);
            return left_changed || width_changed;
        }
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return false;
        }
        let left_changed = self.left.step(dt_secs, false);
        let width_changed = self.width.step(dt_secs, false);
        left_changed || width_changed
    }
}

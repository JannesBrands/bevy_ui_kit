//! Material 3 Expressive loading indicator: a filled shape morphing
//! through seven normalized polygons while it rotates.
//!
//! The animation follows the Jetpack Compose `LoadingIndicator`:
//! every `650 ms` a morph starts, its progress is a spring
//! (damping ratio `0.6`, stiffness `200`, unclamped so it overshoots),
//! and the whole shape rotates clockwise. Pausing freezes the current
//! frame; Reduced Motion paints the first shape unrotated at rest.
//!
//! The seven morphs are built once and sampled into 192 outline points
//! each; per frame only lerp, bounds centring, scale and rotation run.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use std::sync::LazyLock;

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Query};
use bevy::math::{Rot2, Vec2};
use bevy::picking::Pickable;
use bevy::prelude::Visibility;
use bevy::ui::{AlignItems, BackgroundColor, BorderRadius, JustifyContent, Node, Val};
use bevy_ui_foundation::numeric::{f32_to_usize, usize_to_f32};

use bevy::ecs::query::With;

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::effects::filled_polygon::Md3FilledPolygonPaint;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::polygon::{Cubic, Morph, calculate_scale_factor, loading_shapes};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};

/// Container size in `dp` (round).
pub const LOADING_CONTAINER_SIZE_DP: f32 = 48.0;

/// Active indicator size in `dp` before the scale factor.
pub const LOADING_INDICATOR_SIZE_DP: f32 = 38.0;

/// Interval between morph starts in seconds.
pub const LOADING_MORPH_INTERVAL_SECS: f32 = 0.65;

/// Duration of one global rotation turn in seconds.
pub const LOADING_GLOBAL_ROTATION_SECS: f32 = 4.666;

/// Number of morphs in the full shape/quarter-rotation cycle (lcm of
/// the 7-shape sequence and the 4 quarter turns).
const MORPH_CYCLE_COUNT: usize = 28;

const SAMPLES_PER_MORPH: usize = 192;
const SUBSTEPS_PER_PAIR: usize = 64;

/// One sampled morph: 192 (start, end) outline point pairs plus the
/// matched cubics (for bounds at runtime).
struct SampledMorph {
    samples: [(Vec2, Vec2); SAMPLES_PER_MORPH],
    pairs: Vec<(Cubic, Cubic)>,
}

struct LoadingData {
    morphs: [SampledMorph; 7],
    scale_factor: f32,
}

static LOADING_DATA: LazyLock<LoadingData> = LazyLock::new(build_loading_data);

fn build_loading_data() -> LoadingData {
    let shapes = loading_shapes();
    let scale_factor = calculate_scale_factor(&shapes);
    let morphs = std::array::from_fn(|i| {
        let morph = Morph::new(&shapes[i], &shapes[(i + 1) % 7]);
        SampledMorph {
            samples: sample_morph(&morph),
            pairs: morph.pairs().to_vec(),
        }
    });
    LoadingData {
        morphs,
        scale_factor,
    }
}

/// Scale factor applied to normalized shapes (before the `38 dp` size).
#[must_use]
pub fn loading_scale_factor() -> f32 {
    LOADING_DATA.scale_factor
}

/// Samples 192 point pairs evenly along a morph's outline, spread by
/// the longer of both shapes' local outline lengths. (Spreading by the
/// average lets the shorter shape's chords grow too long at sharp
/// corners: `SoftBurst` alone would reach 0.056 dp error; the longer
/// outline keeps both shapes under 0.05 dp, see the sampling test.)
fn sample_morph(morph: &Morph) -> [(Vec2, Vec2); SAMPLES_PER_MORPH] {
    let pairs = morph.pairs();
    // Average-length subsegments per pair.
    let mut segments: Vec<(usize, f32, f32)> = Vec::new(); // (pair, t_start, combined_len)
    let mut total = 0.0f32;
    for (pair_index, &(first, second)) in pairs.iter().enumerate() {
        let mut prev_first = first.point_on_curve(0.0);
        let mut prev_second = second.point_on_curve(0.0);
        for step in 1..=SUBSTEPS_PER_PAIR {
            let t = usize_to_f32(step) / usize_to_f32(SUBSTEPS_PER_PAIR);
            let p_first = first.point_on_curve(t);
            let p_second = second.point_on_curve(t);
            let combined_len = (p_first - prev_first)
                .length()
                .max((p_second - prev_second).length());
            segments.push((
                pair_index,
                usize_to_f32(step - 1) / usize_to_f32(SUBSTEPS_PER_PAIR),
                combined_len,
            ));
            total += combined_len;
            prev_first = p_first;
            prev_second = p_second;
        }
    }
    let mut samples = [(Vec2::ZERO, Vec2::ZERO); SAMPLES_PER_MORPH];
    let mut segment_index = 0usize;
    let mut segment_start = 0.0f32;
    for (sample_index, sample) in samples.iter_mut().enumerate() {
        let target = total * usize_to_f32(sample_index) / usize_to_f32(SAMPLES_PER_MORPH);
        while segment_index + 1 < segments.len()
            && segment_start + segments[segment_index].2 <= target
        {
            segment_start += segments[segment_index].2;
            segment_index += 1;
        }
        let (pair_index, t_start, combined_len) = segments[segment_index];
        let fraction = if combined_len > 0.0 {
            ((target - segment_start) / combined_len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let t = t_start + fraction / usize_to_f32(SUBSTEPS_PER_PAIR);
        let (first, second) = pairs[pair_index];
        *sample = (first.point_on_curve(t), second.point_on_curve(t));
    }
    samples
}

/// Spring progress at local time `t` seconds: damping ratio `0.6`,
/// stiffness `200`, closed form. Overshoots past `1`, never clamped.
pub(crate) fn spring_progress_at(t: f32) -> f32 {
    let omega = 200.0f32.sqrt();
    let zeta = 0.6f32;
    let damped = omega * zeta.mul_add(-zeta, 1.0).sqrt();
    let (sine, cosine) = (damped * t).sin_cos();
    let decay = (-zeta * omega * t).exp();
    decay.mul_add(-sine.mul_add(zeta * omega / damped, cosine), 1.0)
}

/// Container treatment of a loading indicator.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3LoadingIndicatorVariant {
    /// Indicator without a surrounding container.
    #[default]
    Uncontained,
    /// Indicator centered in a filled container.
    Contained,
}

/// Animated state of an Expressive loading indicator.
///
/// Clocks: `morph_elapsed_secs` cycles over 28 morphs (18.2 s, the
/// common period of the 7-shape sequence and the quarter rotations);
/// `global_elapsed_secs` cycles over one global turn. Both freeze
/// while paused and reset under Reduced Motion.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3LoadingIndicatorState {
    /// Container treatment.
    pub variant: Md3LoadingIndicatorVariant,
    /// Whether the indicator animates while active.
    pub active: bool,
    /// Elapsed morph-cycle time in seconds, wrapped at 18.2 s.
    pub morph_elapsed_secs: f32,
    /// Elapsed global-rotation time in seconds, wrapped at 4.666 s.
    pub global_elapsed_secs: f32,
}

impl Default for Md3LoadingIndicatorState {
    fn default() -> Self {
        Self {
            variant: Md3LoadingIndicatorVariant::Uncontained,
            active: true,
            morph_elapsed_secs: 0.0,
            global_elapsed_secs: 0.0,
        }
    }
}

impl Md3LoadingIndicatorState {
    /// Creates a loading indicator for `variant`.
    #[must_use]
    pub fn new(variant: Md3LoadingIndicatorVariant) -> Self {
        Self {
            variant,
            ..Self::default()
        }
    }

    /// Returns `true` for the contained variant.
    #[must_use]
    pub const fn is_contained(&self) -> bool {
        matches!(self.variant, Md3LoadingIndicatorVariant::Contained)
    }

    /// Returns `true` while the indicator is animating.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Enables or pauses the animation.
    pub const fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Total morph index inside the 28-morph cycle (`0..28`).
    fn cycle_index(&self) -> usize {
        let index = (self.morph_elapsed_secs / LOADING_MORPH_INTERVAL_SECS).floor();
        let index = if index.is_finite() { index } else { 0.0 };
        f32_to_usize(index).min(MORPH_CYCLE_COUNT - 1)
    }

    /// Local time inside the current morph, in seconds (`0..0.65`).
    fn local_elapsed(&self) -> f32 {
        let local = usize_to_f32(self.cycle_index())
            .mul_add(-LOADING_MORPH_INTERVAL_SECS, self.morph_elapsed_secs);
        local.clamp(0.0, LOADING_MORPH_INTERVAL_SECS)
    }

    /// Index of the current morph in the 7-shape sequence (`0..7`).
    #[must_use]
    pub fn shape_index(&self) -> usize {
        self.cycle_index() % 7
    }

    /// Spring morph progress of the current morph (overshoots past 1).
    #[must_use]
    pub fn spring_progress(&self) -> f32 {
        spring_progress_at(self.local_elapsed())
    }

    /// Clockwise rotation in degrees:
    /// `progress * 90 + 90 * (n + 1) + 360 * t_global / 4.666`.
    #[must_use]
    pub fn rotation_degrees(&self) -> f32 {
        let quarter = 90.0 * usize_to_f32(self.cycle_index() % 4 + 1);
        360.0f32.mul_add(
            self.global_elapsed_secs / LOADING_GLOBAL_ROTATION_SECS,
            self.spring_progress().mul_add(90.0, quarter),
        )
    }

    /// Advances both clocks by `delta_secs`.
    ///
    /// Paused indicators do not move. Reduced Motion resets both
    /// clocks to zero (the first shape, unrotated apart from its
    /// quarter turn at rest).
    pub fn advance(&mut self, delta_secs: f32, reduced_motion: bool) {
        if !self.active {
            return;
        }
        if reduced_motion {
            self.morph_elapsed_secs = 0.0;
            self.global_elapsed_secs = 0.0;
            return;
        }
        if !delta_secs.is_finite() || delta_secs <= 0.0 {
            return;
        }
        let cycle_secs = usize_to_f32(MORPH_CYCLE_COUNT) * LOADING_MORPH_INTERVAL_SECS;
        self.morph_elapsed_secs = (self.morph_elapsed_secs + delta_secs).rem_euclid(cycle_secs);
        self.global_elapsed_secs =
            (self.global_elapsed_secs + delta_secs).rem_euclid(LOADING_GLOBAL_ROTATION_SECS);
    }

    /// Painted outline points in `dp` relative to the container centre:
    /// morph lerp, bounds centring, `38 dp * factor` scaling, rotation.
    #[must_use]
    pub fn filled_paint(&self) -> Md3FilledPolygonPaint {
        let data = &*LOADING_DATA;
        let morph = &data.morphs[self.shape_index()];
        let progress = self.spring_progress();

        // Bounds centre over all interpolated anchors and controls.
        let mut min = Vec2::splat(f32::MAX);
        let mut max = Vec2::splat(f32::MIN);
        for &(first, second) in &morph.pairs {
            for i in (0..8).step_by(2) {
                let x = first.points[i].mul_add(1.0 - progress, second.points[i] * progress);
                let y =
                    first.points[i + 1].mul_add(1.0 - progress, second.points[i + 1] * progress);
                min = min.min(Vec2::new(x, y));
                max = max.max(Vec2::new(x, y));
            }
        }
        let bounds_centre = (min + max) * 0.5;

        let scale = LOADING_INDICATOR_SIZE_DP * data.scale_factor;
        let rotation = Rot2::radians(self.rotation_degrees().to_radians());
        let mut paint = Md3FilledPolygonPaint {
            node_size_dp: LOADING_CONTAINER_SIZE_DP,
            fill_token: Some(self.content_token()),
            ..Md3FilledPolygonPaint::default()
        };
        let mut bound = 0.0f32;
        for (index, &(start, end)) in morph.samples.iter().enumerate() {
            let blended = start.lerp(end, progress);
            let placed = rotation * ((blended - bounds_centre) * scale);
            paint.points[index] = placed;
            bound = bound.max(placed.length());
        }
        paint.bound_radius_dp = bound;
        paint
    }

    /// Resolves the container fill role.
    #[must_use]
    pub const fn container_color(&self, scheme: &Md3ColorScheme) -> Color {
        match self.variant {
            Md3LoadingIndicatorVariant::Contained => scheme.primary_container,
            Md3LoadingIndicatorVariant::Uncontained => scheme.surface,
        }
    }

    /// Resolves the indicator fill role.
    #[must_use]
    pub const fn content_color(&self, scheme: &Md3ColorScheme) -> Color {
        match self.variant {
            Md3LoadingIndicatorVariant::Contained => scheme.on_primary_container,
            Md3LoadingIndicatorVariant::Uncontained => scheme.primary,
        }
    }

    /// Returns the container fill token.
    #[must_use]
    pub const fn container_token(&self) -> SemanticToken {
        match self.variant {
            Md3LoadingIndicatorVariant::Contained => SemanticToken::PrimaryContainer,
            Md3LoadingIndicatorVariant::Uncontained => SemanticToken::Surface,
        }
    }

    /// Returns the indicator fill token.
    #[must_use]
    pub const fn content_token(&self) -> SemanticToken {
        match self.variant {
            Md3LoadingIndicatorVariant::Contained => SemanticToken::OnPrimaryContainer,
            Md3LoadingIndicatorVariant::Uncontained => SemanticToken::Primary,
        }
    }
}

/// Builder for a [`Md3LoadingIndicatorState`].
#[derive(Debug, Clone)]
pub struct Md3LoadingIndicator {
    state: Md3LoadingIndicatorState,
}

impl Md3LoadingIndicator {
    /// Creates an uncontained loading indicator.
    #[must_use]
    pub fn uncontained() -> Self {
        Self {
            state: Md3LoadingIndicatorState::new(Md3LoadingIndicatorVariant::Uncontained),
        }
    }

    /// Creates a contained loading indicator.
    #[must_use]
    pub fn contained() -> Self {
        Self {
            state: Md3LoadingIndicatorState::new(Md3LoadingIndicatorVariant::Contained),
        }
    }

    /// Starts the indicator paused.
    #[must_use]
    pub const fn inactive(mut self) -> Self {
        self.state.active = false;
        self
    }

    /// Builds the loading indicator state component.
    #[must_use]
    pub const fn build(self) -> Md3LoadingIndicatorState {
        self.state
    }

    /// Spawns the loading indicator as a child of `parent`.
    ///
    /// The `48 × 48 dp` round container uses
    /// [`SemanticToken::PrimaryContainer`] when contained and is
    /// transparent otherwise; one filled-polygon node inside paints the
    /// morphing shape in [`SemanticToken::OnPrimaryContainer`] /
    /// [`SemanticToken::Primary`].
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let state = self.build();
        let scheme = theme.color_scheme();
        let contained = state.is_contained();
        let background = if contained {
            scheme.color(SemanticToken::PrimaryContainer)
        } else {
            Color::NONE
        };
        let paint = state.filled_paint();

        let entity = commands
            .spawn((
                state,
                Md3A11yMeta::new(Md3A11yRole::ProgressBar),
                ChildOf(parent),
                Node {
                    width: Val::Px(LOADING_CONTAINER_SIZE_DP),
                    height: Val::Px(LOADING_CONTAINER_SIZE_DP),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(LOADING_CONTAINER_SIZE_DP * 0.5)),
                    ..Node::default()
                },
                BackgroundColor(background),
                Pickable::IGNORE,
            ))
            .id();

        if contained {
            commands
                .entity(entity)
                .insert(ThemeBackgroundColor::new(SemanticToken::PrimaryContainer));
        }

        commands.spawn((
            paint,
            Node {
                width: Val::Px(LOADING_CONTAINER_SIZE_DP),
                height: Val::Px(LOADING_CONTAINER_SIZE_DP),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            Visibility::Inherited,
            Pickable::IGNORE,
            ChildOf(entity),
        ));

        entity
    }
}

/// Writes each loading indicator's painted points (and fill token) from
/// its state. Registered in `PostUpdate` by the communication plugin;
/// a paused indicator keeps its points, so nothing changes while paused.
pub(crate) fn sync_loading_paint_system(
    mut paints: Query<(&ChildOf, &mut Md3FilledPolygonPaint), With<Md3FilledPolygonPaint>>,
    parents: Query<&ChildOf>,
    states: Query<&Md3LoadingIndicatorState>,
) {
    for (child, mut paint) in &mut paints {
        // paint -> indicator container (carries the state), or a host
        // ancestor above it.
        let mut entity = child.parent();
        let mut resolved = None;
        for _ in 0..8 {
            if let Ok(state) = states.get(entity) {
                resolved = Some(state);
                break;
            }
            let Some(parent) = parents.get(entity).ok() else {
                break;
            };
            entity = parent.parent();
        }
        let Some(state) = resolved else {
            continue;
        };
        let next = state.filled_paint();
        if *paint != next {
            *paint = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_values_match_closed_form() {
        // 1 - exp(-0.6*w*t) * (cos(d t) + (0.6*w/d) sin(d t)),
        // w = sqrt(200), d = w*sqrt(1-0.36).
        for (t, expected) in [
            (0.05, 0.1847),
            (0.15, 0.8269),
            (0.28, 1.0947),
            (0.65, 0.9954),
        ] {
            let got = spring_progress_at(t);
            assert!(
                (got - expected).abs() < 2e-3,
                "spring({t}) = {got}, expected ~{expected}"
            );
        }
        assert!((spring_progress_at(0.0)).abs() < 1e-6);
        assert!(spring_progress_at(0.28) > 1.0, "spring overshoots");
    }

    #[test]
    fn scale_factor_matches_reference() {
        assert!(
            (loading_scale_factor() - 0.865_584).abs() < 1e-4,
            "factor {}",
            loading_scale_factor()
        );
    }

    /// Max distance between two sampled outlines (both directions),
    /// by point-to-segment distance. Sample indices differ between
    /// morphs, so indexwise comparison would measure parametrisation
    /// shift rather than shape movement.
    fn outline_distance(a: &[Vec2], b: &[Vec2]) -> f32 {
        let directed = |from: &[Vec2], to: &[Vec2]| -> f32 {
            let mut worst = 0.0f32;
            for &point in from {
                let mut best = f32::MAX;
                for i in 0..to.len() {
                    let seg_a = to[i];
                    let seg_b = to[(i + 1) % to.len()];
                    let pa = point - seg_a;
                    let ba = seg_b - seg_a;
                    let h = (pa.dot(ba) / ba.length_squared()).clamp(0.0, 1.0);
                    best = best.min((pa - ba * h).length());
                }
                worst = worst.max(best);
            }
            worst
        };
        directed(a, b).max(directed(b, a))
    }

    #[test]
    fn no_jump_at_morph_boundary_and_wrap() {
        // Just before the first boundary vs just after.
        let mut state = Md3LoadingIndicatorState {
            morph_elapsed_secs: LOADING_MORPH_INTERVAL_SECS - 1e-4,
            global_elapsed_secs: LOADING_MORPH_INTERVAL_SECS - 1e-4,
            ..Md3LoadingIndicatorState::default()
        };
        let before_paint = state.filled_paint();
        let before_rot = state.rotation_degrees();
        state.morph_elapsed_secs = LOADING_MORPH_INTERVAL_SECS + 1e-4;
        state.global_elapsed_secs = LOADING_MORPH_INTERVAL_SECS + 1e-4;
        let after_paint = state.filled_paint();
        let after_rot = state.rotation_degrees();
        let max_move = outline_distance(&before_paint.points, &after_paint.points);
        assert!(max_move < 0.3, "outline jump at 0.65 s: {max_move} dp");
        let rot_diff = (before_rot - after_rot).rem_euclid(360.0);
        let rot_diff = rot_diff.min(360.0 - rot_diff);
        assert!(rot_diff < 1.0, "rotation jump at 0.65 s: {rot_diff} deg");

        // Wrap of the 28-morph cycle (18.2 s).
        state.morph_elapsed_secs = 18.2 - 1e-4;
        state.global_elapsed_secs = 1.0;
        let before_paint = state.filled_paint();
        let before_rot = state.rotation_degrees();
        state.morph_elapsed_secs = 1e-4;
        let after_paint = state.filled_paint();
        let after_rot = state.rotation_degrees();
        let max_move = outline_distance(&before_paint.points, &after_paint.points);
        assert!(max_move < 0.3, "outline jump at wrap: {max_move} dp");
        let rot_diff = (before_rot - after_rot).rem_euclid(360.0);
        let rot_diff = rot_diff.min(360.0 - rot_diff);
        assert!(rot_diff < 1.0, "rotation jump at wrap: {rot_diff} deg");
    }

    #[test]
    fn sampled_polygon_tracks_true_outline() {
        let data = &*LOADING_DATA;
        for (morph_index, morph) in data.morphs.iter().enumerate() {
            for progress in [0.0f32, 0.37, 1.0, 1.09] {
                // Dense true outline points in normalized space.
                let cubics: Vec<Cubic> = morph
                    .pairs
                    .iter()
                    .map(|&(a, b)| a.interpolate(b, progress))
                    .collect();
                // Sampled polygon points (normalized, unrotated).
                let sampled: Vec<Vec2> = morph
                    .samples
                    .iter()
                    .map(|&(a, b)| a.lerp(b, progress))
                    .collect();
                let mut max_err = 0.0f32;
                for cubic in &cubics {
                    for step in 0..20 {
                        let point = cubic.point_on_curve(usize_to_f32(step) / 20.0);
                        // Distance to the sampled polygon segments.
                        let mut best = f32::MAX;
                        for i in 0..sampled.len() {
                            let a = sampled[i];
                            let b = sampled[(i + 1) % sampled.len()];
                            let pa = point - a;
                            let ba = b - a;
                            let h = (pa.dot(ba) / ba.length_squared()).clamp(0.0, 1.0);
                            best = best.min((pa - ba * h).length());
                        }
                        max_err = max_err.max(best);
                    }
                }
                let err_dp = max_err * LOADING_INDICATOR_SIZE_DP * data.scale_factor;
                assert!(
                    err_dp < 0.05,
                    "morph {morph_index} progress {progress}: sampled error {err_dp} dp"
                );
            }
        }
    }
}

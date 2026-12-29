//! Status indicators: badges, progress, and loading.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use std::f32::consts::TAU;

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::picking::Pickable;
use bevy::prelude::Visibility;
use bevy::ui::{
    AlignSelf, BackgroundColor, BorderColor, BorderRadius, Node, PositionType, UiRect, Val,
};

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::component_themes_more::Md3ProgressIndicatorThemeData;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor};

use super::constants::{
    CIRCULAR_PROGRESS_STROKE_DP, DEFAULT_TRACK_GAP_DP, DEFAULT_TRACK_HEIGHT_DP,
    WAVE_DOT_DIAMETER_DP, WAVE_WAVELENGTH_DP,
};
use super::progress_nodes::{
    CIRCULAR_PROGRESS_SEGMENTS, Md3ProgressArcTick, Md3ProgressEndStopNode, Md3ProgressFillNode,
    Md3ProgressRingNode, Md3ProgressTrackSegmentNode, Md3ProgressTrackTick,
    arc_tick_geometry_at_centre, arc_tick_width_dp, circular_arc_tick_visible,
    circular_arc_tick_visible_arc, circular_reduced_motion_arc, spawn_arc_tick,
};
use super::progress_painters::{
    ensure_progress_runtime, linear_track_segment_insets, mirror_progress_segment,
    progress_fill_segment,
};
use super::progress_state::{
    Md3ProgressEndStop, Md3ProgressKind, Md3ProgressShape, Md3ProgressState, Md3ProgressStrokeAlign,
};
use super::wave::{spawn_circular_wave_dots, spawn_linear_wave_dots};
use super::wave_geometry::{WAVY_LINEAR_NOMINAL_DOT_COUNT, WAVY_LINEAR_NOMINAL_WIDTH_DP};
use bevy_ui_foundation::numeric::{fraction_or, non_negative_or, positive_or};

/// Builder for a [`Md3ProgressState`].
#[derive(Debug, Clone)]
pub struct Md3ProgressIndicator {
    state: Md3ProgressState,
    theme_data: Option<Md3ProgressIndicatorThemeData>,
}

impl Md3ProgressIndicator {
    /// Creates a linear indicator.
    #[must_use]
    pub const fn linear() -> Self {
        Self {
            state: Md3ProgressState::new(Md3ProgressShape::Linear, Md3ProgressKind::Indeterminate),
            theme_data: None,
        }
    }

    /// Creates a circular indicator.
    #[must_use]
    pub const fn circular() -> Self {
        Self {
            state: Md3ProgressState::new(
                Md3ProgressShape::Circular,
                Md3ProgressKind::Indeterminate,
            ),
            theme_data: None,
        }
    }

    /// Sets the component-theme overrides.
    ///
    /// `ProgressIndicatorThemeData` (WP-24-5) resolves under the widget colour
    /// overrides and over `Md3Theme::progress_indicator_theme` (stamped onto the
    /// state at spawn; explicit `with_*_color` values still win).
    #[must_use]
    pub const fn theme_data(mut self, theme_data: Md3ProgressIndicatorThemeData) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Sets a determinate value, clamped to `0.0..=1.0`.
    #[must_use]
    pub const fn determinate(mut self, value: f32) -> Self {
        self.state.kind = Md3ProgressKind::Determinate(fraction_or(value, 0.0));
        self
    }

    /// Switches the indicator to indeterminate mode.
    #[must_use]
    pub const fn indeterminate(mut self) -> Self {
        self.state.kind = Md3ProgressKind::Indeterminate;
        self
    }

    /// Sets the track height in device-independent pixels.
    ///
    /// Flutter only asserts a positive `minHeight` and imposes no upper
    /// bound (`progress_indicator.dart:433-438`): heights above the former
    /// 24 dp ceiling are kept, and only non-positive or non-finite values
    /// are repaired to the 4 dp default.
    #[must_use]
    pub const fn with_track_height(mut self, height_dp: f32) -> Self {
        self.state.track_height_dp = positive_or(height_dp, DEFAULT_TRACK_HEIGHT_DP);
        self
    }

    /// Selects Flutter's 2023 style (`year2023`, the default) or the
    /// post-2023 style.
    ///
    /// The post-2023 style derives the stop dot and the 4 dp track gap;
    /// see [`Md3ProgressState::set_year2023`]. Call
    /// [`Self::with_end_stop`] afterwards for an explicit stop dot inside
    /// the 2023 style.
    #[must_use]
    pub const fn year2023(mut self, year2023: bool) -> Self {
        self.state.set_year2023(year2023);
        self
    }

    /// Alias of [`Self::year2023`].
    #[must_use]
    pub const fn with_year2023(self, year2023: bool) -> Self {
        self.year2023(year2023)
    }

    /// Sets the track gap in device-independent pixels.
    ///
    /// The gap only paints in the post-2023 style (see
    /// [`Md3ProgressState::effective_track_gap_dp`]); `0` hides it.
    /// Non-finite or negative values repair to the 4 dp default.
    #[must_use]
    pub const fn with_track_gap(mut self, gap_dp: f32) -> Self {
        self.state.track_gap_dp = non_negative_or(gap_dp, DEFAULT_TRACK_GAP_DP);
        self
    }

    /// Alias of [`Self::with_track_gap`].
    #[must_use]
    pub const fn track_gap(self, gap_dp: f32) -> Self {
        self.with_track_gap(gap_dp)
    }

    /// Alias of [`Self::with_track_gap`].
    #[must_use]
    pub const fn track_gap_dp(self, gap_dp: f32) -> Self {
        self.with_track_gap(gap_dp)
    }

    /// Sets the circular stroke width in device-independent pixels.
    ///
    /// Mirrors Flutter's `CircularProgressIndicator.strokeWidth` (default
    /// 4 dp); non-positive or non-finite values repair to the default.
    #[must_use]
    pub const fn with_stroke_width(mut self, stroke_width_dp: f32) -> Self {
        self.state.stroke_width_dp = positive_or(stroke_width_dp, CIRCULAR_PROGRESS_STROKE_DP);
        self
    }

    /// Alias of [`Self::with_stroke_width`].
    #[must_use]
    pub const fn stroke_width(self, stroke_width_dp: f32) -> Self {
        self.with_stroke_width(stroke_width_dp)
    }

    /// Sets the circular diameter in device-independent pixels.
    ///
    /// The ring spawns with this as a minimum size (Flutter's loose
    /// `constraints` minimum, 36 dp under the 2023 style and 40 dp post-2023 by
    /// default), so a larger parent box does not stretch the ring and a smaller
    /// one overflows like Flutter's minimum would.
    ///
    /// Non-positive or non-finite values clear the override back to the
    /// year-aware default.
    #[must_use]
    pub const fn with_size(mut self, size_dp: f32) -> Self {
        self.state.size_dp = if size_dp.is_finite() && size_dp > 0.0 {
            Some(size_dp)
        } else {
            None
        };
        self
    }

    /// Alias of [`Self::with_size`].
    #[must_use]
    pub const fn with_circular_size(self, size_dp: f32) -> Self {
        self.with_size(size_dp)
    }

    /// Sets the circular track padding in device-independent pixels.
    ///
    /// Mirrors Flutter's `CircularProgressIndicator.padding` /
    /// `circularTrackPadding` (`progress_indicator.dart:1006-1011`): the
    /// ring box keeps its (year-aware) diameter and the padding wraps around
    /// it, so the painted footprint grows by twice the padding on each axis.
    ///
    /// Without an override the padding is 4 dp post-2023 and 0 dp under the
    /// 2023 style; an explicit `0` suppresses it. Non-finite or negative
    /// values clear the override.
    #[must_use]
    pub const fn with_circular_track_padding(mut self, padding_dp: f32) -> Self {
        self.state.circular_track_padding_dp = if padding_dp.is_finite() && padding_dp >= 0.0 {
            Some(padding_dp)
        } else {
            None
        };
        self
    }

    /// Alias of [`Self::with_circular_track_padding`].
    #[must_use]
    pub const fn circular_track_padding(self, padding_dp: f32) -> Self {
        self.with_circular_track_padding(padding_dp)
    }

    /// Sets the circular stroke alignment.
    ///
    /// Mirrors Flutter's `strokeAlign` (`progress_indicator.dart:941-949`):
    /// [`Md3ProgressStrokeAlign::Inside`] draws the stroke fully inside the
    /// ring path, [`Md3ProgressStrokeAlign::Center`] centred on it and
    /// [`Md3ProgressStrokeAlign::Outside`] fully outside.
    ///
    /// Without an override the 2023 style centres the stroke and the post-2023
    /// style aligns it inside.
    #[must_use]
    pub const fn with_stroke_align(mut self, align: Md3ProgressStrokeAlign) -> Self {
        self.state.stroke_align = Some(align);
        self
    }

    /// Alias of [`Self::with_stroke_align`].
    #[must_use]
    pub const fn stroke_align(self, align: Md3ProgressStrokeAlign) -> Self {
        self.with_stroke_align(align)
    }

    /// Sets the circular stroke alignment from Flutter's numeric factor
    /// (`-1.0` inside, `0.0` centre, `1.0` outside), snapped to the
    /// nearest [`Md3ProgressStrokeAlign`] variant.
    #[must_use]
    pub const fn with_stroke_align_factor(mut self, factor: f32) -> Self {
        self.state.stroke_align = Some(Md3ProgressStrokeAlign::from_factor(factor));
        self
    }

    /// Enables the Expressive wavy track.
    #[must_use]
    pub const fn wavy(mut self) -> Self {
        self.state.wavy = true;
        self
    }

    /// Enables the four-colour cycle for a circular indeterminate indicator.
    ///
    /// The flag is stored unconditionally; the renderer only honours it for the
    /// circular, indeterminate, flat combination (see
    /// [`Md3ProgressState::four_color_active`]).
    #[must_use]
    pub const fn four_color(mut self) -> Self {
        self.state.four_color = true;
        self
    }

    /// Sets an explicit active-indicator colour.
    #[must_use]
    pub const fn with_color(mut self, color: Color) -> Self {
        self.state.color_override = Some(color);
        self
    }

    /// Sets an explicit track colour.
    #[must_use]
    pub const fn with_track_color(mut self, color: Color) -> Self {
        self.state.track_color_override = Some(color);
        self
    }

    /// Sets an explicit stop-dot colour.
    #[must_use]
    pub const fn with_stop_color(mut self, color: Color) -> Self {
        self.state.stop_color_override = Some(color);
        self
    }

    /// Overrides the accessible label of the progress indicator.
    ///
    /// Flutter's `semanticsLabel` replaces the role-derived name; without an
    /// override the spawned node only carries the progress-bar role.
    #[must_use]
    pub fn with_semantics_label(mut self, label: impl Into<String>) -> Self {
        self.state.semantics_label = Some(label.into());
        self
    }

    /// Overrides the accessible value string of the progress indicator.
    ///
    /// Flutter's `semanticsValue` replaces the derived percentage; without an
    /// override a determinate indicator publishes its `0`–`100` numeric range.
    #[must_use]
    pub fn with_semantics_value(mut self, value: impl Into<String>) -> Self {
        self.state.semantics_value = Some(value.into());
        self
    }

    /// Sets the linear track corner radius in device-independent pixels.
    ///
    /// Without an override the radius is year-aware: 0 dp under the 2023
    /// style (Flutter's `null` border radius) and 2 dp post-2023
    /// (`borderRadius` token, `progress_indicator.dart:1627`). An explicit
    /// `0` keeps square corners in either style; non-finite or negative
    /// values keep the year-aware default.
    #[must_use]
    pub const fn with_track_radius(mut self, radius_dp: f32) -> Self {
        self.state.track_radius_dp = if radius_dp.is_finite() && radius_dp >= 0.0 {
            Some(radius_dp)
        } else {
            None
        };
        self
    }

    /// Sets the stop-dot radius in device-independent pixels.
    ///
    /// Flutter derives the dot from `stopIndicatorRadius` (2 dp by default);
    /// non-finite or negative values keep the derived diameter.
    #[must_use]
    pub const fn with_stop_radius(mut self, radius_dp: f32) -> Self {
        self.state.stop_radius_dp = if radius_dp.is_finite() && radius_dp >= 0.0 {
            Some(radius_dp)
        } else {
            None
        };
        self
    }

    /// Selects the flat track.
    #[must_use]
    pub const fn flat(mut self) -> Self {
        self.state.wavy = false;
        self
    }

    /// Enables the accessible stop indicator.
    ///
    /// The stop dot is otherwise off in the default 2023 style and on in
    /// the post-2023 style; this explicit opt-in works in either style.
    #[must_use]
    pub const fn with_end_stop(mut self) -> Self {
        self.state.end_stop = true;
        self
    }

    /// Hides the accessible stop indicator.
    #[must_use]
    pub const fn without_end_stop(mut self) -> Self {
        self.state.end_stop = false;
        self
    }

    /// Builds the progress state component.
    #[must_use]
    pub fn build(self) -> Md3ProgressState {
        self.state
    }

    /// Spawns the progress indicator as a child of `parent`.
    ///
    /// Constraints stay loose like Flutter's (`minWidth`/`minHeight` instead of
    /// tight boxes): a flat linear indicator fills the parent width with a
    /// minimum track height, and a circular ring keeps its minimum diameter
    /// inside a larger parent. In RTL the linear fill and stop dot mirror to
    /// the right edge.
    ///
    /// A flat linear indicator is a `100 % × 4 dp`
    /// [`SemanticToken::SecondaryContainer`] track with a
    /// [`SemanticToken::Primary`] fill child. A wavy linear indicator instead
    /// paints sampled sine dots ([`spawn_linear_wave_dots`]) on a transparent
    /// track tall enough for the wave, rescaled to the track's computed width
    /// by the wave painter.
    ///
    /// A flat circular indicator is a ring box (36 dp under the 2023 style,
    /// 40 dp plus twice the 4 dp circular track padding post-2023) whose
    /// painted arc is a sequence of `Md3ProgressArcTick` children at the
    /// stroke-align-aware centreline radius.
    ///
    /// Determinate rings follow the value (with a `secondaryContainer` track
    /// behind the gap post-2023); indeterminate rings run Flutter's `1333 ms`
    /// head/tail sweep plus the independent `2222 ms` rotation. A wavy circular
    /// indicator paints scalloped dots ([`spawn_circular_wave_dots`]) driven by
    /// the circular wave painter.
    ///
    /// Explicit colour overrides ([`Self::with_color`]/
    /// [`Self::with_track_color`]/[`Self::with_stop_color`]) paint without a
    /// theme binding so the theme sync cannot clobber them.
    ///
    /// Determinate indicators carry the accessible progress-bar role and
    /// publish their value as a `0`–`100` percentage range; indeterminate
    /// indicators carry the loading-spinner role with no range, as Flutter does
    /// (`progress_indicator.dart:146-161`).
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        // WP-24-5: stamp the effective theme roles onto the state
        // (builder theme filled from `Md3Theme.progress_indicator_theme`);
        // explicit colour overrides still win in the paint resolvers.
        let theme_data = self
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.progress_indicator_theme.as_ref());
        let mut state = self.build();
        if theme_data.color.is_some() {
            state.theme_color_token = theme_data.color;
        }
        if theme_data.track_color.is_some() {
            state.theme_track_token = theme_data.track_color;
        }
        if theme_data.stop_color.is_some() {
            state.theme_stop_token = theme_data.stop_color;
        }
        let scheme = theme.color_scheme();
        let track_height = state.track_height_dp;
        let track_radius = state.effective_track_radius_dp();
        let indeterminate = state.is_indeterminate();
        let end_stop = state.end_stop();
        let value = state.value();
        let shape = state.shape;

        let rtl = theme.direction.is_rtl();
        // Flutter publishes indeterminate indicators as loading spinners
        // (label/value string only, no min/max) and determinates as
        // progress bars with a 0–100 range (`progress_indicator.dart:146-161`).
        let role = if indeterminate {
            Md3A11yRole::LoadingSpinner
        } else {
            Md3A11yRole::ProgressBar
        };
        let mut a11y = Md3A11yMeta::new(role);
        if let Some(label) = &state.semantics_label {
            a11y = a11y.with_label(label.clone());
        }
        if let Some(text) = &state.semantics_value {
            a11y.value_text = Some(text.clone());
        } else if let Some(value) = value {
            // Flutter rounds the percentage (`progress_indicator.dart:146-160`).
            a11y = a11y.with_numeric_range(f64::from(value * 100.0).round(), 0.0, 100.0);
        }

        match shape {
            Md3ProgressShape::Linear if state.wavy => {
                // Wavy linear: transparent track tall enough for the sine
                // (amplitude is half the track height, so one dot of padding
                // top and bottom keeps the wave unclipped), with sampled
                // sine dots at the nominal gallery width. The wave painter
                // rescales the dots to the computed 100 % width per frame.
                let wavy_height = 2.0f32.mul_add(WAVE_DOT_DIAMETER_DP, track_height);
                let track = commands
                    .spawn((
                        state.clone(),
                        a11y,
                        ChildOf(parent),
                        Node {
                            // Loose constraints (Flutter `minWidth: infinity,
                            // minHeight`, `progress_indicator.dart:623-624`):
                            // the track fills the parent but its height is a
                            // minimum the wave may grow past.
                            min_width: Val::Percent(100.0),
                            min_height: Val::Px(wavy_height),
                            border_radius: BorderRadius::all(Val::Px(track_radius)),
                            ..Node::default()
                        },
                        BackgroundColor(Color::NONE),
                        Pickable::IGNORE,
                    ))
                    .id();
                spawn_linear_wave_dots(
                    commands,
                    track,
                    theme,
                    &state,
                    WAVY_LINEAR_NOMINAL_WIDTH_DP,
                    wavy_height,
                    WAVE_WAVELENGTH_DP,
                    WAVE_DOT_DIAMETER_DP,
                    WAVY_LINEAR_NOMINAL_DOT_COUNT,
                );
                track
            }
            Md3ProgressShape::Linear => {
                // With a post-2023 track gap the track paints as segments
                // that start after the ramped gap (Flutter draws the track
                // only where no fill/gap is, `progress_indicator.dart:266-348`),
                // so the container itself stays transparent and segment
                // children own the track paint. Without a gap the container
                // background is the track, as before.
                let gapped = state.effective_track_gap_dp() > 0.0;
                let bind_track_theme = state.track_color_override.is_none();
                let bind_fill_theme = state.color_override.is_none();
                let mut track_entity = commands.spawn((
                    state.clone(),
                    a11y,
                    ChildOf(parent),
                    Node {
                        // Loose constraints instead of a tight `100 %` box:
                        // `min_width` fills the parent while `min_height`
                        // only floors the track (Flutter paints the linear
                        // indicator under `minWidth: infinity, minHeight`,
                        // `progress_indicator.dart:623-624`).
                        min_width: Val::Percent(100.0),
                        min_height: Val::Px(track_height),
                        border_radius: BorderRadius::all(Val::Px(track_radius)),
                        ..Node::default()
                    },
                    BackgroundColor(if gapped {
                        Color::NONE
                    } else {
                        state.track_paint_color(&scheme)
                    }),
                    Pickable::IGNORE,
                ));
                if bind_track_theme && !gapped {
                    track_entity.insert(ThemeBackgroundColor::new(state.track_paint_token()));
                }
                let track = track_entity.id();
                if gapped {
                    spawn_linear_track_segments(
                        commands,
                        track,
                        &scheme,
                        &state,
                        rtl,
                        track_radius,
                        bind_track_theme,
                    );
                }

                let bars = if indeterminate { 2 } else { 1 };
                for bar in 0..bars {
                    let (left, width) = progress_fill_segment(&state, bar);
                    let (left, width) = mirror_progress_segment(left, width, rtl);
                    let mut fill = commands.spawn((
                        Md3ProgressFillNode { bar },
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Percent(left),
                            width: Val::Percent(width),
                            height: Val::Percent(100.0),
                            border_radius: BorderRadius::all(Val::Px(track_radius)),
                            ..Node::default()
                        },
                        BackgroundColor(state.indicator_paint_color(&scheme)),
                        Pickable::IGNORE,
                        ChildOf(track),
                    ));
                    if bind_fill_theme {
                        fill.insert(ThemeBackgroundColor::new(state.indicator_paint_token()));
                    }
                }

                // The accessible stop dot only marks a known endpoint; an
                // indeterminate bar has no meaningful stop, so it is omitted.
                if end_stop.is_some() && value.is_some() {
                    spawn_linear_end_stop(commands, track, &scheme, &state, rtl);
                }

                track
            }
            Md3ProgressShape::Circular if state.wavy => {
                let size = state.effective_size_dp();
                let padding = state.effective_circular_track_padding_dp();
                let outer = padding.mul_add(2.0, size);
                let ring = commands
                    .spawn((
                        state.clone(),
                        a11y,
                        ChildOf(parent),
                        Node {
                            // Loose minimum instead of a tight ring box
                            // (`progress_indicator.dart:1599-1602`): the ring
                            // keeps its size inside a larger parent. The
                            // circular track padding wraps the size box
                            // (`progress_indicator.dart:1183-1185`), so the
                            // footprint is `size + 2 × padding`.
                            min_width: Val::Px(outer),
                            min_height: Val::Px(outer),
                            padding: UiRect::all(Val::Px(padding)),
                            align_self: AlignSelf::FlexStart,
                            border: UiRect::all(Val::Px(0.0)),
                            border_radius: BorderRadius::all(Val::Px(outer / 2.0)),
                            ..Node::default()
                        },
                        BackgroundColor(Color::NONE),
                        BorderColor::all(Color::NONE),
                        Pickable::IGNORE,
                    ))
                    .id();
                spawn_circular_wave_dots(commands, ring, theme, &state);
                ring
            }
            Md3ProgressShape::Circular => {
                // Both variants paint the arc with ticks: the determinate ring
                // shows `0..value`, the indeterminate ring shows Flutter's
                // moving head/tail span (see `animate_indeterminate_rings_system`).
                let size = state.effective_size_dp();
                let stroke = state.effective_stroke_width_dp();
                let padding = state.effective_circular_track_padding_dp();
                let outer = padding.mul_add(2.0, size);
                let ring = commands
                    .spawn((
                        state.clone(),
                        Md3ProgressRingNode,
                        a11y,
                        ChildOf(parent),
                        Node {
                            // The padding wraps the ring box like Flutter's
                            // `Padding` around the constraints box
                            // (`progress_indicator.dart:1183-1185`): the
                            // footprint is `size + 2 × padding` while the
                            // ticks paint inside the padded box.
                            min_width: Val::Px(outer),
                            min_height: Val::Px(outer),
                            padding: UiRect::all(Val::Px(padding)),
                            align_self: AlignSelf::FlexStart,
                            border: UiRect::all(Val::Px(0.0)),
                            border_radius: BorderRadius::all(Val::Px(outer / 2.0)),
                            ..Node::default()
                        },
                        BackgroundColor(Color::NONE),
                        BorderColor::all(Color::NONE),
                        Pickable::IGNORE,
                    ))
                    .id();
                let initial_arc = value.is_none().then(|| {
                    if theme.reduced_motion {
                        circular_reduced_motion_arc()
                    } else {
                        state.circular_indeterminate_arc()
                    }
                });
                spawn_circular_arc_ticks(
                    commands,
                    ring,
                    state.indicator_paint_color(&scheme),
                    // The post-2023 track gap shortens the painted arc at
                    // its end; the stop dot still sits at the value angle.
                    state.circular_visible_fraction(),
                    initial_arc,
                    state.color_override.is_none(),
                    state.indicator_paint_token(),
                    size,
                    stroke,
                    padding,
                    state.effective_centreline_radius_dp(),
                );
                if state.circular_track_active() {
                    // Determinate rings paint the inactive track behind the
                    // arc (`circularTrackColor`, `progress_indicator.dart:1590`):
                    // secondary-container ticks everywhere past the value,
                    // with the track gap left unpainted between the arc end
                    // and the value.
                    spawn_circular_track_ticks(
                        commands,
                        ring,
                        state.track_paint_color(&scheme),
                        value,
                        state.track_color_override.is_none(),
                        state.track_paint_token(),
                        size,
                        stroke,
                        padding,
                        state.effective_centreline_radius_dp(),
                    );
                }
                if let Some(value) = value {
                    if let Some(stop) = end_stop {
                        spawn_circular_end_stop(
                            commands,
                            ring,
                            state.stop_paint_color(&scheme),
                            value,
                            stop.diameter_dp,
                            state.stop_color_override.is_none(),
                            state.stop_paint_token(),
                            size,
                            padding,
                            state.effective_centreline_radius_dp(),
                        );
                    }
                } else {
                    ensure_progress_runtime(commands);
                    if !state.four_color_active() && state.color_override.is_none() {
                        // The animated ticks own the arc colour; keep the ring
                        // border token for hosts that only read the role.
                        commands
                            .entity(ring)
                            .insert(ThemeBorderColor::new(state.indicator_paint_token()));
                    }
                }
                ring
            }
        }
    }
}

/// Spawns the gapped track segment children of a flat linear indicator.
///
/// Determinate indicators paint one segment after the value; indeterminate
/// indicators paint the three segments flanking their bars (Flutter draws the
/// track only outside the fills plus the ramped gap,
/// `progress_indicator.dart:266-348`).
///
/// The runtime fill painter owns the segment insets from spawn on
/// (`linear_track_segment_insets`).
#[allow(
    clippy::too_many_arguments,
    reason = "cohesive segment spawn mirroring the fill spawn recipe"
)]
fn spawn_linear_track_segments(
    commands: &mut Commands,
    track: Entity,
    scheme: &Md3ColorScheme,
    state: &Md3ProgressState,
    rtl: bool,
    track_radius: f32,
    bind_theme: bool,
) {
    let segments: &[u8] = if state.value().is_some() {
        &[0]
    } else {
        &[0, 1, 2]
    };
    for &segment in segments {
        let (left, right, margin) = linear_track_segment_insets(state, segment, rtl);
        let mut node = commands.spawn((
            Md3ProgressTrackSegmentNode { segment },
            Node {
                position_type: PositionType::Absolute,
                left,
                right,
                margin,
                height: Val::Percent(100.0),
                border_radius: BorderRadius::all(Val::Px(track_radius)),
                ..Node::default()
            },
            BackgroundColor(state.track_paint_color(scheme)),
            Pickable::IGNORE,
            ChildOf(track),
        ));
        if bind_theme {
            node.insert(ThemeBackgroundColor::new(state.track_paint_token()));
        }
    }
}

/// Spawns the trailing stop dot of a determinate linear indicator.
///
/// The dot hugs the trailing edge (right in LTR, left in RTL, mirroring
/// Flutter's `drawStopIndicator` switch on `textDirection`,
/// `progress_indicator.dart:243-246`): its centre sits one dot radius inside
/// the edge (`Offset(size.width - maxRadius, maxRadius)`).
///
/// The track gap does not inset the dot: the gap only separates the fill from
/// the track segment, never the stop dot from the edge.
fn spawn_linear_end_stop(
    commands: &mut Commands,
    track: Entity,
    scheme: &Md3ColorScheme,
    state: &Md3ProgressState,
    rtl: bool,
) {
    let Some(stop) = state.end_stop() else {
        return;
    };
    let height = state.track_height_dp;
    let diameter = stop.diameter_dp.max(2.0);
    // Trailing edge flush: the dot's outer edge sits on the track edge (its
    // centre one radius inside), in LTR on the right, in RTL on the left.
    let (left, right) = if rtl {
        (Val::Px(0.0), Val::Auto)
    } else {
        (Val::Auto, Val::Px(0.0))
    };
    let mut stop_dot = commands.spawn((
        Md3ProgressEndStopNode,
        stop,
        Node {
            position_type: PositionType::Absolute,
            left,
            right,
            top: Val::Px((height - diameter) * 0.5),
            width: Val::Px(diameter),
            height: Val::Px(diameter),
            border_radius: BorderRadius::all(Val::Px(diameter * 0.5)),
            ..Node::default()
        },
        BackgroundColor(state.stop_paint_color(scheme)),
        Pickable::IGNORE,
        ChildOf(track),
    ));
    if state.stop_color_override.is_none() {
        stop_dot.insert(ThemeBackgroundColor::new(state.stop_paint_token()));
    }
}

/// Spawns the stop dot at the end of a determinate circular arc.
///
/// The dot centres on the stroke-align-aware centreline radius inside the
/// padded ring box, at the value angle.
#[allow(
    clippy::too_many_arguments,
    reason = "stop-dot spawn mirrors the arc-tick geometry inputs"
)]
fn spawn_circular_end_stop(
    commands: &mut Commands,
    ring: Entity,
    color: Color,
    value: f32,
    diameter: f32,
    bind_theme_token: bool,
    token: SemanticToken,
    size_dp: f32,
    padding_dp: f32,
    radius_dp: f32,
) {
    let radius = radius_dp;
    let center = size_dp.mul_add(0.5, padding_dp);
    let theta = TAU.mul_add(value.clamp(0.0, 1.0), -std::f32::consts::FRAC_PI_2);
    let mut stop_dot = commands.spawn((
        Md3ProgressEndStopNode,
        Md3ProgressEndStop {
            offset_fraction: value.clamp(0.0, 1.0),
            diameter_dp: diameter,
        },
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(diameter.mul_add(-0.5, radius.mul_add(theta.cos(), center))),
            top: Val::Px(diameter.mul_add(-0.5, radius.mul_add(theta.sin(), center))),
            width: Val::Px(diameter),
            height: Val::Px(diameter),
            border_radius: BorderRadius::all(Val::Px(diameter * 0.5)),
            ..Node::default()
        },
        BackgroundColor(color),
        // `Visibility::Visible` keeps the stop dot out of the arc-tick count
        // (tests count `Inherited` ticks) while still painting it above the
        // ring. `Display::None` on an ancestor still removes it from layout.
        Visibility::Visible,
        Pickable::IGNORE,
        ChildOf(ring),
    ));
    if bind_theme_token {
        stop_dot.insert(ThemeBackgroundColor::new(token));
    }
}

/// Spawns the tick nodes that paint a circular arc.
///
/// A determinate `value` switches on the ticks below the value. An
/// indeterminate ring passes its current `initial_arc` so the first rendered
/// frame already shows the moving (or, under Reduced Motion, the static
/// reference) arc instead of spawning blank while the lazily registered
/// animation has not run yet.
///
/// That animation owns the ticks and their colour from then on, so they bind
/// no theme token (a token would overwrite the four-colour cycle each frame).
#[allow(
    clippy::too_many_arguments,
    reason = "arc tick spawn mirrors the ring geometry inputs"
)]
pub(super) fn spawn_circular_arc_ticks(
    commands: &mut Commands,
    ring: Entity,
    color: Color,
    value: Option<f32>,
    initial_arc: Option<(f32, f32)>,
    bind_theme_token: bool,
    theme_token: SemanticToken,
    size_dp: f32,
    stroke_dp: f32,
    padding_dp: f32,
    centreline_radius_dp: f32,
) {
    let centre = bevy::math::Vec2::splat(size_dp.mul_add(0.5, padding_dp));
    for index in 0..CIRCULAR_PROGRESS_SEGMENTS {
        let visible = match initial_arc {
            Some((start, sweep)) => circular_arc_tick_visible_arc(index, start, sweep),
            None => circular_arc_tick_visible(index, value),
        };
        // Only determinate ticks bind the primary role, and only without an
        // explicit colour override (a binding would let the theme sync
        // clobber the custom colour every frame).
        let token = (value.is_some() && bind_theme_token).then_some(theme_token);
        spawn_arc_tick(
            commands,
            ring,
            arc_tick_geometry_at_centre(
                index,
                CIRCULAR_PROGRESS_SEGMENTS,
                centre,
                centreline_radius_dp,
                stroke_dp,
                arc_tick_width_dp(centreline_radius_dp, stroke_dp, CIRCULAR_PROGRESS_SEGMENTS),
            ),
            color,
            token,
            visible,
            |mut tick| {
                tick.insert(Md3ProgressArcTick { index });
                tick
            },
        );
    }
}

/// Spawns the tick nodes that paint the inactive determinate circular track.
///
/// Ticks past the value paint the track colour; the arc itself and the
/// track-gap span between the (gap-shortened) arc end and the value stay
/// unpainted, mirroring Flutter's gapped background arc
/// (`progress_indicator.dart:730-751`). The runtime ring painter owns the
/// tick visibility from spawn on.
#[allow(
    clippy::too_many_arguments,
    reason = "track tick spawn mirrors the arc tick geometry inputs"
)]
fn spawn_circular_track_ticks(
    commands: &mut Commands,
    ring: Entity,
    color: Color,
    value: Option<f32>,
    bind_theme_token: bool,
    theme_token: SemanticToken,
    size_dp: f32,
    stroke_dp: f32,
    padding_dp: f32,
    centreline_radius_dp: f32,
) {
    let centre = bevy::math::Vec2::splat(size_dp.mul_add(0.5, padding_dp));
    for index in 0..CIRCULAR_PROGRESS_SEGMENTS {
        let visible = !circular_arc_tick_visible(index, value);
        let token = bind_theme_token.then_some(theme_token);
        spawn_arc_tick(
            commands,
            ring,
            arc_tick_geometry_at_centre(
                index,
                CIRCULAR_PROGRESS_SEGMENTS,
                centre,
                centreline_radius_dp,
                stroke_dp,
                arc_tick_width_dp(centreline_radius_dp, stroke_dp, CIRCULAR_PROGRESS_SEGMENTS),
            ),
            color,
            token,
            visible,
            |mut tick| {
                tick.insert(Md3ProgressTrackTick { index });
                tick
            },
        );
    }
}

/// Approximates the indeterminate circular arc with `bevy_ui` border quarters.
///
/// A rounded border exposes four quarter arcs. The communication sync system
/// still writes this fallback for indeterminate rings (with the indicator's own
/// stroke width), and `animate_indeterminate_rings_system` clears it again
/// before layout so the tick-based head/tail animation is not doubled.
///
/// Determinate rings paint one [`Md3ProgressArcTick`] per angular step instead,
/// so their sweep follows the exact value rather than snapping to quarter
/// turns.
pub(crate) const fn circular_arc_border_with_stroke(sweep_radians: f32, stroke_dp: f32) -> UiRect {
    let quarter = TAU / 4.0;
    let half = TAU / 2.0;
    let thickness = stroke_dp;
    let top = if sweep_radians > 0.0 { thickness } else { 0.0 };
    let right = if sweep_radians > quarter {
        thickness
    } else {
        0.0
    };
    let bottom = if sweep_radians >= half {
        thickness
    } else {
        0.0
    };
    let left = if sweep_radians >= TAU { thickness } else { 0.0 };
    UiRect::new(Val::Px(left), Val::Px(right), Val::Px(top), Val::Px(bottom))
}

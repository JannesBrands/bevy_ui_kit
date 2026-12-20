//! Refresh indicator builder and spawn of the painted surface/ring/arrowhead.

use std::f32::consts::TAU;

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::math::Rot2;
use bevy::picking::Pickable;
use bevy::prelude::Visibility;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, JustifyContent, Node, PositionType,
    UiRect, UiTransform, Val,
};
use bevy_ui_foundation::UiOpacity;
use bevy_ui_foundation::numeric::non_negative_or;

use super::super::indicators::progress_nodes::{spawn_arc_tick, uniform_arc_tick_geometry};
use super::super::indicators::{CIRCULAR_PROGRESS_SEGMENTS, circular_arc_tick_visible_arc};
use super::geometry::{
    REFRESH_ARC_TICK_WIDTH_DP, REFRESH_ARROWHEAD_BARS, REFRESH_ARROWHEAD_BASE_DP,
    REFRESH_ARROWHEAD_HEIGHT_DP, REFRESH_DISPLACEMENT_DP, REFRESH_INDICATOR_SIZE_DP,
    REFRESH_RING_STROKE_DP, refresh_arrowhead_bars, refresh_ring_arc_window,
};
use super::state::{Md3RefreshIndicatorState, Md3RefreshTriggerMode};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use crate::usize_to_f32;

/// Marker for the painted refresh surface.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Md3RefreshIndicatorNode;

/// Marker for the rotating refresh ring.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Md3RefreshRingNode;

/// One painted step of the refresh arc (clockwise from the top).
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Md3RefreshArcTick {
    /// Zero-based clockwise position around the ring.
    pub index: usize,
}

/// Marker for the arrowhead triangle container at the refresh arc's leading
/// end.
///
/// Its filled bars ([`refresh_arrowhead_bars`]) paint the triangle;
/// the sync system scales the container by
/// [`Md3RefreshIndicatorState::arrowhead_scale`].
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Md3RefreshArrowNode;

/// Builder for an [`Md3RefreshIndicatorState`].
#[derive(Debug, Clone)]
pub struct Md3RefreshIndicator {
    state: Md3RefreshIndicatorState,
    elevation: ElevationLevel,
    semantics_label: Option<String>,
    semantics_value: Option<String>,
}

impl Default for Md3RefreshIndicator {
    fn default() -> Self {
        Self::new()
    }
}

impl Md3RefreshIndicator {
    /// Creates an indicator with the Flutter default displacement and spinner.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: Md3RefreshIndicatorState::new(),
            elevation: ElevationLevel::Level2,
            semantics_label: None,
            semantics_value: None,
        }
    }

    /// Creates the `noSpinner` variant.
    #[must_use]
    pub fn no_spinner() -> Self {
        Self {
            state: Md3RefreshIndicatorState::no_spinner(),
            elevation: ElevationLevel::Level2,
            semantics_label: None,
            semantics_value: None,
        }
    }

    /// Sets the resting displacement in `dp`.
    #[must_use]
    pub const fn with_displacement(mut self, displacement_dp: f32) -> Self {
        self.state.displacement_dp = non_negative_or(displacement_dp, REFRESH_DISPLACEMENT_DP);
        self
    }

    /// Sets the additional edge offset in `dp`.
    #[must_use]
    pub const fn with_edge_offset(mut self, offset_dp: f32) -> Self {
        self.state.edge_offset_dp = non_negative_or(offset_dp, 0.0);
        self
    }

    /// Sets the trigger mode.
    #[must_use]
    pub const fn with_trigger_mode(mut self, mode: Md3RefreshTriggerMode) -> Self {
        self.state.trigger_mode = mode;
        self
    }

    /// Sets the surface elevation.
    ///
    /// `RefreshProgressIndicator` elevates its 40 dp surface by 2 dp; the
    /// default stays [`ElevationLevel::Level2`] and this setter mirrors
    /// Flutter's per-instance `elevation` override.
    #[must_use]
    pub const fn with_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = elevation;
        self
    }

    /// Overrides the accessible label of the refresh surface.
    ///
    /// Mirrors `RefreshProgressIndicator.semanticsLabel`
    /// (`progress_indicator.dart:1306`); without an override the surface
    /// carries only the loading-spinner role.
    #[must_use]
    pub fn with_semantics_label(mut self, label: impl Into<String>) -> Self {
        self.semantics_label = Some(label.into());
        self
    }

    /// Overrides the accessible value string of the refresh surface.
    ///
    /// Mirrors `RefreshProgressIndicator.semanticsValue`
    /// (`progress_indicator.dart:1307`); the spinner role never publishes a
    /// numeric range.
    #[must_use]
    pub fn with_semantics_value(mut self, value: impl Into<String>) -> Self {
        self.semantics_value = Some(value.into());
        self
    }

    /// Measures the scrollable extent in `dp`.
    #[must_use]
    pub fn with_container_extent(mut self, extent_dp: f32) -> Self {
        self.state.set_container_extent(extent_dp);
        self
    }

    /// Builds the refresh state component.
    #[must_use]
    pub fn build(self) -> Md3RefreshIndicatorState {
        self.state
    }

    /// Spawns the refresh surface as a child of `parent`.
    ///
    /// The surface is a `40 dp` circle in [`SemanticToken::Surface`] at
    /// [`ElevationLevel::Level2`] with a `2.5 dp` [`SemanticToken::Primary`]
    /// tick ring and triangle arrowhead, matching `RefreshProgressIndicator`.
    /// The host positions it at the leading edge; the crate systems translate
    /// and fade it with the pull.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let elevation = self.elevation;
        // The refresh ring always spins indeterminately, so its semantics
        // are Flutter's loading-spinner wrapper (`progress_indicator.dart:146-161`):
        // label and explicit value string only, never a numeric range.
        let mut a11y = Md3A11yMeta::new(Md3A11yRole::LoadingSpinner);
        if let Some(label) = &self.semantics_label {
            a11y = a11y.with_label(label.clone());
        }
        if let Some(value) = &self.semantics_value {
            a11y.value_text = Some(value.clone());
        }
        let state = self.build();
        let scheme = theme.color_scheme();
        let spinner = state.spinner;
        // Captured before `state` moves into the surface spawn below.
        let arrow_scale = state.arrowhead_scale();

        let mut surface = commands.spawn((
            state,
            a11y,
            ChildOf(parent),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Px(0.0),
                width: Val::Px(REFRESH_INDICATOR_SIZE_DP),
                height: Val::Px(REFRESH_INDICATOR_SIZE_DP),
                margin: UiRect::left(Val::Px(-REFRESH_INDICATOR_SIZE_DP * 0.5)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(REFRESH_INDICATOR_SIZE_DP * 0.5)),
                ..Node::default()
            },
            BackgroundColor(Md3RefreshIndicatorState::container_color(&scheme)),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            ThemeElevation::new(elevation),
            UiTransform::default(),
            UiOpacity(0.0),
            Visibility::Hidden,
            Pickable::IGNORE,
        ));

        let surface_entity = surface.id();
        surface.insert(Md3RefreshIndicatorNode);

        if spinner {
            let ring = REFRESH_INDICATOR_SIZE_DP * 0.6;
            // The ring container only carries the spin/scale the sync system
            // applies; the `270°` arc is tick children (the circular progress
            // recipe), spawned visible exactly inside the arc window so the
            // first painted frame is the open arc, not a border ring whose
            // rounded corners bleed the gap shut.
            let ring_entity = commands
                .spawn((
                    Md3RefreshRingNode,
                    Node {
                        width: Val::Px(ring),
                        height: Val::Px(ring),
                        ..Node::default()
                    },
                    BackgroundColor(Color::NONE),
                    BorderColor::all(Color::NONE),
                    UiTransform::default(),
                    Visibility::Hidden,
                    Pickable::IGNORE,
                    ChildOf(surface_entity),
                ))
                .id();
            let centre = ring * 0.5;
            let centreline = REFRESH_RING_STROKE_DP.mul_add(-0.5, centre);
            let (arc_start, arc_sweep) = refresh_ring_arc_window();
            for index in 0..CIRCULAR_PROGRESS_SEGMENTS {
                let visible = circular_arc_tick_visible_arc(index, arc_start, arc_sweep);
                spawn_arc_tick(
                    commands,
                    ring_entity,
                    uniform_arc_tick_geometry(
                        index,
                        CIRCULAR_PROGRESS_SEGMENTS,
                        ring,
                        REFRESH_RING_STROKE_DP,
                        REFRESH_ARC_TICK_WIDTH_DP,
                    ),
                    Md3RefreshIndicatorState::ring_color(&scheme),
                    Some(SemanticToken::Primary),
                    visible,
                    |mut tick| {
                        tick.insert(Md3RefreshArcTick { index });
                        tick
                    },
                );
            }
            // Arrowhead at the arc's leading (clockwise) end, mirroring
            // `_RefreshProgressIndicatorPainter.paintArrowhead`
            // (`progress_indicator.dart:1252-1278`): a filled *triangle*
            // whose base spans one arrowhead radius either side of the
            // centreline and whose apex sits one arrowhead radius
            // tangentially past the arc end — no rear vertex. The former
            // paint was a square node rotated 45°, which rendered as a
            // square. `bevy_ui` cannot draw the triangle path, so a rotated
            // container stacks filled bars parallel to the base
            // (`refresh_arrowhead_bars`); the sync system scales it by the
            // state's arrowhead growth factor. The leading end is at 59°
            // (screen coords, y down) on the centreline radius.
            let end_angle = core::f32::consts::FRAC_PI_2 - 0.541; // 90° - 31°
            let end_x = centreline.mul_add(end_angle.cos(), centre);
            let end_y = centreline.mul_add(end_angle.sin(), centre);
            let tangent_angle = (end_angle + core::f32::consts::FRAC_PI_2).rem_euclid(TAU);
            let arrow_entity = commands
                .spawn((
                    Md3RefreshArrowNode,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(REFRESH_ARROWHEAD_BASE_DP.mul_add(-0.5, end_x)),
                        top: Val::Px(REFRESH_ARROWHEAD_BASE_DP.mul_add(-0.5, end_y)),
                        width: Val::Px(REFRESH_ARROWHEAD_BASE_DP),
                        height: Val::Px(REFRESH_ARROWHEAD_BASE_DP),
                        ..Node::default()
                    },
                    BackgroundColor(Color::NONE),
                    UiTransform {
                        rotation: Rot2::radians(tangent_angle),
                        scale: bevy::math::Vec2::splat(arrow_scale),
                        ..UiTransform::default()
                    },
                    // No explicit `Visibility`: the arrow inherits the ring's
                    // painted visibility from the sync system.
                    Pickable::IGNORE,
                    ChildOf(ring_entity),
                ))
                .id();
            // Container-local frame (+x = clockwise tangent after the
            // container rotation, +y = radially inward): the base sits on
            // the container centreline, the apex toward +x.
            let half = REFRESH_ARROWHEAD_BASE_DP * 0.5;
            let thickness = REFRESH_ARROWHEAD_HEIGHT_DP / usize_to_f32(REFRESH_ARROWHEAD_BARS);
            for (offset, length) in refresh_arrowhead_bars() {
                let bar_top = f32::mul_add(length, -0.5, half);
                commands.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(half + offset),
                        top: Val::Px(bar_top),
                        width: Val::Px(thickness),
                        height: Val::Px(length),
                        ..Node::default()
                    },
                    BackgroundColor(Md3RefreshIndicatorState::ring_color(&scheme)),
                    ThemeBackgroundColor::new(SemanticToken::Primary),
                    Pickable::IGNORE,
                    ChildOf(arrow_entity),
                ));
            }
        }

        surface_entity
    }
}

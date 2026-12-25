//! Refresh indicator builder and spawn of the painted surface/arc.
//!
//! The host parent holds a clip box (height `(displacement + 49) * f`,
//! top at `edge_offset`) that clips its content. Inside it, the returned
//! entity carries the state and paints the 41 dp circle hanging at the
//! clip box's bottom edge, with one shader arc node (28 dp box) inside.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::picking::Pickable;
use bevy::prelude::Visibility;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, JustifyContent, Node, Overflow, PositionType,
    UiRect, UiTransform, Val,
};
use bevy_ui_foundation::UiOpacity;
use bevy_ui_foundation::numeric::non_negative_or;

use super::geometry::{
    REFRESH_ARC_NODE_DP, REFRESH_DISPLACEMENT_DP, REFRESH_ELEVATION_DP,
    REFRESH_INDICATOR_MARGIN_DP, REFRESH_INDICATOR_SIZE_DP,
};
use super::state::{Md3RefreshIndicatorState, Md3RefreshTriggerMode};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};

/// Marker for the painted refresh surface (the entity carrying the state).
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Md3RefreshIndicatorNode;

/// Marker for the clip box wrapping the refresh surface.
///
/// Its height is `(displacement + 49) * position_factor` and its top is the
/// edge offset; overflow is clipped, like Flutter's `SizeTransition`.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Md3RefreshClipNode;

/// Marker for the single painted arc node inside the refresh surface.
///
/// The arc (and its arrowhead) are drawn by one `Md3CircularArcMaterial`
/// shader node; [`Md3CircularArcPaint`](crate::effects::circular_arc::Md3CircularArcPaint)
/// on the same entity carries the
/// painted start/sweep/arrow/alpha values.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Md3RefreshRingNode;

/// Builder for an [`Md3RefreshIndicatorState`].
#[derive(Debug, Clone)]
pub struct Md3RefreshIndicator {
    state: Md3RefreshIndicatorState,
    elevation: ThemeElevation,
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
            elevation: ThemeElevation::at_dp(REFRESH_ELEVATION_DP),
            semantics_label: None,
            semantics_value: None,
        }
    }

    /// Creates the `noSpinner` variant.
    #[must_use]
    pub fn no_spinner() -> Self {
        Self {
            state: Md3RefreshIndicatorState::no_spinner(),
            elevation: ThemeElevation::at_dp(REFRESH_ELEVATION_DP),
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

    /// Sets the surface elevation level.
    ///
    /// The default is exactly `2.0 dp` (Flutter's `elevation` default),
    /// carried as a continuous [`ThemeElevation`] override; this setter
    /// mirrors Flutter's per-instance `elevation` override with a level.
    #[must_use]
    pub const fn with_elevation(mut self, elevation: ElevationLevel) -> Self {
        self.elevation = ThemeElevation::new(elevation);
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

    /// Spawns the refresh indicator as a child of `parent`.
    ///
    /// Returns the surface entity, which carries the state (the clip box is
    /// its parent). The surface is a `41 dp` circle in
    /// [`SemanticToken::Surface`] at `2.0 dp` elevation with a `2.5 dp`
    /// primary arc on an `8.5 dp` centreline radius, matching
    /// `RefreshProgressIndicator`. The crate systems drive the clip height,
    /// the `done` scale, and the arc paint with the pull.
    #[must_use]
    pub fn spawn(self, commands: &mut Commands, parent: Entity, theme: &Md3Theme) -> Entity {
        let elevation = self.elevation;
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
        let edge_offset = state.edge_offset_dp;
        let paint = state.arc_paint();

        // Clip box: Flutter's Positioned (top = edgeOffset) + SizeTransition.
        let clip_entity = commands
            .spawn((
                Md3RefreshClipNode,
                ChildOf(parent),
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(edge_offset),
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    height: Val::Px(0.0),
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                Pickable::IGNORE,
            ))
            .id();

        let surface = commands.spawn((
            state,
            a11y,
            Md3RefreshIndicatorNode,
            ChildOf(clip_entity),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                bottom: Val::Px(REFRESH_INDICATOR_MARGIN_DP),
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
            elevation,
            UiTransform::default(),
            UiOpacity(0.0),
            Visibility::Hidden,
            Pickable::IGNORE,
        ));

        let surface_entity = surface.id();

        if spinner {
            commands.spawn((
                Md3RefreshRingNode,
                paint,
                Node {
                    width: Val::Px(REFRESH_ARC_NODE_DP),
                    height: Val::Px(REFRESH_ARC_NODE_DP),
                    ..Node::default()
                },
                BackgroundColor(bevy::color::Color::NONE),
                UiTransform::default(),
                Pickable::IGNORE,
                ChildOf(surface_entity),
            ));
        }

        surface_entity
    }
}

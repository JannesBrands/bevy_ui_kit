//! Status indicators: badges, progress, and loading.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Rot2;
use bevy::picking::Pickable;
use bevy::prelude::Visibility;
use bevy::ui::{AlignItems, BackgroundColor, BorderRadius, JustifyContent, Node, UiTransform, Val};

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::effects::Md3ShapeMorphState;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};

use super::constants::{LOADING_ORB_SIZE_DP, LOADING_ORB_STROKE_DP, LOADING_SHAPE_CYCLE};
use super::loading_geometry::{
    LOADING_ARC_SEGMENTS, loading_arc_window, loading_eased_progress, loading_shader_progress,
    loading_tick_geometry,
};
use super::progress_nodes::{ArcTickGeometry, circular_arc_tick_visible_arc, spawn_arc_tick};
use super::progress_painters::ensure_progress_runtime;

/// Spawns the tick nodes that paint a loading orb (the circular-arc recipe).
///
/// Each tick starts at the outline radius its morph paints at spawn: the plain
/// circle under Reduced Motion, the current eased morph otherwise. A tick is
/// visible exactly when the `298°` window of [`loading_arc_window`] covers it,
/// so the first rendered frame is the frozen specimen (or the current morph
/// frame) instead of a blank or wrongly-closed ring while the lazy painter has
/// not run yet.
///
/// The painter owns the ticks from then on.
fn spawn_loading_arc_ticks(
    commands: &mut Commands,
    orb: Entity,
    color: Color,
    token: SemanticToken,
    reduced_motion: bool,
    morph: &Md3ShapeMorphState,
) {
    let (start, sweep) = loading_arc_window();
    for index in 0..LOADING_ARC_SEGMENTS {
        let (centre, tangent, width) = loading_tick_geometry(Some(morph), reduced_motion, index);
        let visible = circular_arc_tick_visible_arc(index, start, sweep);
        spawn_arc_tick(
            commands,
            orb,
            ArcTickGeometry {
                centre,
                angle_radians: tangent,
                width_dp: width,
                stroke_dp: LOADING_ORB_STROKE_DP,
            },
            color,
            Some(token),
            visible,
            |mut tick| {
                tick.insert(Md3LoadingArcTick { index });
                tick
            },
        );
    }
}

/// Repaints every loading orb tick from its owning
/// [`Md3LoadingIndicatorState`], mirroring `animate_indeterminate_rings_system`
/// for the circular progress ring.
///
/// Registered in `PostUpdate` directly by `Md3CommunicationPlugin` (with
/// [`ensure_progress_runtime`] as a fallback when the plugin is absent), so the
/// orb paints correctly even without the communication plugin: the plugin's orb
/// writer rotates the container, this painter owns tick positions,
/// curve-tangent rotations, chord widths, and visibility.
///
/// Under Reduced Motion every tick sits on the plain circle inside the `298°`
/// bottom-gap window (the frozen Flutter specimen), regardless of the morph
/// target the settled state holds.
pub(crate) fn sync_loading_arc_ticks_system(
    theme: Option<Res<Md3Theme>>,
    mut ticks: Query<(
        &ChildOf,
        &Md3LoadingArcTick,
        &mut Node,
        &mut Visibility,
        &mut UiTransform,
    )>,
    parents: Query<&ChildOf>,
    states: Query<&Md3LoadingIndicatorState>,
) {
    let reduced_motion = theme.as_ref().is_some_and(|theme| theme.reduced_motion);
    let (start, sweep) = loading_arc_window();
    for (child, tick, mut node, mut visibility, mut transform) in &mut ticks {
        // tick -> orb container -> indicator state entity.
        let Ok(orb) = parents.get(child.parent()) else {
            continue;
        };
        let Ok(state) = states.get(orb.parent()) else {
            continue;
        };
        let (centre, tangent, width) =
            loading_tick_geometry(Some(&state.morph), reduced_motion, tick.index);
        let left = Val::Px(f32::mul_add(width, -0.5, centre.x));
        if node.left != left {
            node.left = left;
        }
        let top = Val::Px(LOADING_ORB_STROKE_DP.mul_add(-0.5, centre.y));
        if node.top != top {
            node.top = top;
        }
        let width_val = Val::Px(width);
        if node.width != width_val {
            node.width = width_val;
        }
        let radius = BorderRadius::all(Val::Px(width * 0.5));
        if node.border_radius != radius {
            node.border_radius = radius;
        }
        let rotation = Rot2::radians(tangent);
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
        let next_visibility = if circular_arc_tick_visible_arc(tick.index, start, sweep) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next_visibility {
            *visibility = next_visibility;
        }
    }
}

/// Marker and accumulated angle of a loading indicator's painted ring.
///
/// The state component owns the shape morph; this component owns the visual
/// rotation so Reduced Motion can freeze the orb exactly where it stopped.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3LoadingOrbNode {
    /// Accumulated clockwise rotation in radians.
    pub angle_radians: f32,
}

/// One painted step of a loading orb arc.
///
/// Mirrors `Md3ProgressArcTick`: `index` is the clockwise tick position from
/// the top of the orb. The lazily registered `sync_loading_arc_ticks_system`
/// rewrites each tick's position (morph outline radius) and visibility (the
/// `298°` window) from the owning [`Md3LoadingIndicatorState`] every frame.
///
/// The orb container rotation stays the only transform the plugin orb writer
/// applies.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Md3LoadingArcTick {
    /// Zero-based clockwise position around the orb.
    pub index: usize,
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
/// The nested [`Md3ShapeMorphState`] drives the continuous shape rotation.
/// Pull-to-refresh gestures are owned by
/// [`Md3RefreshIndicatorState`](crate::components::communication::refresh::Md3RefreshIndicatorState);
/// this state deliberately carries no pull distance of its own.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3LoadingIndicatorState {
    /// Container treatment.
    pub variant: Md3LoadingIndicatorVariant,
    /// Shape-morph animation state.
    pub morph: Md3ShapeMorphState,
    /// Whether the indicator animates while active.
    pub active: bool,
    /// Index of the current entry in [`LOADING_SHAPE_CYCLE`].
    pub shape_index: usize,
}

impl Default for Md3LoadingIndicatorState {
    fn default() -> Self {
        Self {
            variant: Md3LoadingIndicatorVariant::Uncontained,
            morph: Md3ShapeMorphState::new(LOADING_SHAPE_CYCLE[0], LOADING_SHAPE_CYCLE[1]),
            active: true,
            shape_index: 1,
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

    /// Returns the eased morph progress painted by the fallback renderer:
    /// `EasingToken::Standard` sampled over the raw morph progress.
    #[must_use]
    pub fn eased_morph_progress(&self) -> f32 {
        loading_eased_progress(&self.morph)
    }

    /// Returns the eased morph progress for the shape-morph shader uniform.
    ///
    /// Identical to [`Self::eased_morph_progress`] by construction (see
    /// [`loading_shader_progress`]); the shader writer in
    /// `crate::effects::shape_morph` still writes the raw progress until
    /// it consumes this helper, which is why both accessors exist.
    #[must_use]
    pub fn shader_uniform_progress(&self) -> f32 {
        loading_shader_progress(&self.morph)
    }

    /// Advances the shape morph, retargeting the cycle on completion.
    ///
    /// Reduced Motion settles the morph on its target shape instead of
    /// rotating through [`LOADING_SHAPE_CYCLE`].
    pub const fn advance(&mut self, delta_secs: f32, reduced_motion: bool) {
        if !self.active {
            return;
        }
        if reduced_motion {
            self.morph.progress = 1.0;
            return;
        }
        if !delta_secs.is_finite() || delta_secs <= 0.0 {
            return;
        }
        self.morph.advance(delta_secs);
        if self.morph.is_complete() {
            self.shape_index = (self.shape_index + 1) % LOADING_SHAPE_CYCLE.len();
            self.morph.from_shape = self.morph.to_shape;
            self.morph.to_shape = LOADING_SHAPE_CYCLE[self.shape_index];
            self.morph.progress = 0.0;
        }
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
    /// The `48 × 48 dp` container uses [`SemanticToken::PrimaryContainer`] for
    /// the contained variant and is transparent otherwise. A centred
    /// `28 × 28 dp` orb paints [`SemanticToken::OnPrimaryContainer`] when
    /// contained and [`SemanticToken::Primary`] otherwise, as tick children on
    /// the morphing outline (see `spawn_loading_arc_ticks`).
    ///
    /// The `298°` arc keeps the Flutter specimen's `62°` bottom gap at spawn
    /// and under Reduced Motion, and the lazily registered tick painter follows
    /// the Expressive [`Md3ShapeMorphState`] from then on.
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
        let content_color = state.content_color(&scheme);
        let content_token = state.content_token();
        // Captured before `state` moves into the container spawn below.
        let morph = state.morph;

        let entity = commands
            .spawn((
                state,
                Md3A11yMeta::new(Md3A11yRole::ProgressBar),
                ChildOf(parent),
                Node {
                    width: Val::Px(48.0),
                    height: Val::Px(48.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(24.0)),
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

        // The orb container only carries the plugin writer's rotation; the
        // arc itself is tick children (see `spawn_loading_arc_ticks`), so
        // the `298°` window and the morph outline are exact instead of a
        // border ring whose corners bleed into the open quarter.
        let orb = commands
            .spawn((
                Md3LoadingOrbNode::default(),
                UiTransform::default(),
                Node {
                    width: Val::Px(LOADING_ORB_SIZE_DP),
                    height: Val::Px(LOADING_ORB_SIZE_DP),
                    ..Node::default()
                },
                BackgroundColor(Color::NONE),
                Pickable::IGNORE,
                ChildOf(entity),
            ))
            .id();
        ensure_progress_runtime(commands);
        spawn_loading_arc_ticks(
            commands,
            orb,
            content_color,
            content_token,
            theme.reduced_motion,
            &morph,
        );

        entity
    }
}

//! Conversion between the pixel spaces of pointers and laid-out nodes.

use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Query, Res, SystemParam};
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, UiGlobalTransform, UiScale};

/// Converts pointer positions into the pixel space of laid-out nodes.
///
/// Picking reports `pointer.position` in logical window pixels, while
/// [`ComputedNode`] and [`UiGlobalTransform`] use physical pixels. The
/// two differ by the window scale factor only: [`UiScale`] enlarges
/// nodes but not the pointer space, and a node's
/// `inverse_scale_factor` contains both.
#[derive(SystemParam)]
pub struct PointerSpace<'w> {
    ui_scale: Option<Res<'w, UiScale>>,
}

impl PointerSpace<'_> {
    /// Returns the physical position of a window-logical `position`, in
    /// the window that shows `node`.
    #[must_use]
    pub fn to_physical(&self, position: Vec2, node: &ComputedNode) -> Vec2 {
        let ui_scale = self.ui_scale.as_deref().map_or(1.0, |scale| scale.0);
        pointer_to_physical(position, node.inverse_scale_factor, ui_scale)
    }

    /// Returns a window-logical position or distance in dp, by
    /// dividing out [`UiScale`] (an absent or unusable factor counts
    /// as `1.0`, leaving the value unchanged).
    #[must_use]
    pub fn to_dp(&self, window: Vec2) -> Vec2 {
        let ui_scale = self.ui_scale.as_deref().map_or(1.0, |scale| scale.0);
        window / positive_factor(ui_scale)
    }
}

/// [`PointerSpace::to_physical`] for callers that already hold the scale
/// factors. Factors that are not positive and finite count as `1.0`.
#[must_use]
pub fn pointer_to_physical(position: Vec2, inverse_scale_factor: f32, ui_scale: f32) -> Vec2 {
    position / positive_factor(positive_factor(inverse_scale_factor) * positive_factor(ui_scale))
}

/// `value` when it is a usable scale factor, else `1.0`.
fn positive_factor(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        1.0
    }
}

/// Geometry of gesture surfaces, for the local positions in gesture
/// details.
#[derive(SystemParam)]
pub(super) struct SurfaceGeometry<'w, 's> {
    surfaces: Query<'w, 's, (&'static UiGlobalTransform, Option<&'static ComputedNode>)>,
    space: PointerSpace<'w>,
}

impl SurfaceGeometry<'_, '_> {
    /// Converts a global pointer position into the local coordinates of
    /// the surface at `entity`, in logical pixels from its top left corner.
    ///
    /// Flutter distinguishes `globalPosition`/`localPosition` on every
    /// gesture details object (`gestures/drag_details.dart`). Without a
    /// laid-out transform (headless tests, the first frame before
    /// layout) the local position falls back to the global one rather
    /// than inventing an offset.
    pub(super) fn local_position(&self, entity: Entity, global: Vec2) -> Vec2 {
        let Some((inverse, node)) = self
            .surfaces
            .get(entity)
            .ok()
            .and_then(|(transform, node)| Some((transform.try_inverse()?, node)))
        else {
            return global;
        };
        node.map_or_else(
            || inverse.transform_point2(global),
            |node| {
                // The origin of a node's transform is its centre.
                (inverse.transform_point2(self.space.to_physical(global, node)) + node.size() / 2.0)
                    * positive_factor(node.inverse_scale_factor)
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::pointer_to_physical;
    use bevy::math::Vec2;

    #[test]
    fn only_the_window_factor_scales_pointer_positions() {
        let position = Vec2::new(30.0, 40.0);
        for (window, ui) in [(1.0, 1.0), (2.0, 1.0), (1.0, 2.0), (1.5, 2.0)] {
            let physical = pointer_to_physical(position, 1.0 / (window * ui), ui);
            assert!(
                physical.abs_diff_eq(position * window, 1e-3),
                "window {window} ui {ui}: {physical}"
            );
        }
    }

    #[test]
    fn unusable_factors_leave_the_position_unchanged() {
        let position = Vec2::new(30.0, 40.0);
        for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(pointer_to_physical(position, bad, bad), position);
        }
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "SystemState parameter extraction in the to_dp test"
    )]
    fn to_dp_divides_out_ui_scale() {
        use super::PointerSpace;
        use bevy::ecs::system::SystemState;
        use bevy::ecs::world::World;
        use bevy::ui::UiScale;

        let position = Vec2::new(30.0, 40.0);
        for (scale, expected) in [
            (2.0, Vec2::new(15.0, 20.0)),
            (1.0, position),
            (0.0, position),
            (-1.0, position),
            (f32::NAN, position),
            (f32::INFINITY, position),
        ] {
            let mut world = World::new();
            world.insert_resource(UiScale(scale));
            let mut state = SystemState::<PointerSpace>::new(&mut world);
            assert_eq!(
                state.get(&world).unwrap().to_dp(position),
                expected,
                "ui scale {scale}"
            );
        }

        let mut world = World::new();
        let mut state = SystemState::<PointerSpace>::new(&mut world);
        assert_eq!(
            state.get(&world).unwrap().to_dp(position),
            position,
            "absent UiScale"
        );
    }
}

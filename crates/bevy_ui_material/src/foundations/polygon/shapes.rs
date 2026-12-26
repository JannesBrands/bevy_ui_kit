//! Portions of this file are a port of androidx graphics-shapes.
//! Copyright The Android Open Source Project, Apache-2.0.
//! See `THIRD_PARTY_NOTICES.md` in the crate root.

use bevy::math::Vec2;
use bevy_ui_foundation::numeric::usize_to_f32;

use super::corner::CornerRounding;
use super::rounded::RoundedPolygon;

/// The seven normalized Material shapes of the loading indicator
/// sequence, in order: `SoftBurst`, `Cookie9Sided`, Pentagon, Pill, Sunny,
/// `Cookie4Sided`, Oval.
#[must_use]
pub(crate) fn loading_shapes() -> Vec<RoundedPolygon> {
    vec![
        soft_burst(),
        cookie9(),
        pentagon(),
        pill(),
        sunny(),
        cookie4(),
        oval(),
    ]
}

/// Scale factor keeping every shape inside its bounds while rotating:
/// the minimum, over the shapes, of the larger of the width/height
/// ratios between normal and max bounds.
#[must_use]
pub(crate) fn calculate_scale_factor(polygons: &[RoundedPolygon]) -> f32 {
    let mut factor = 1.0f32;
    for polygon in polygons {
        let bounds = polygon.calculate_bounds();
        let max_bounds = polygon.calculate_max_bounds();
        let scale_x = (bounds[2] - bounds[0]) / (max_bounds[2] - max_bounds[0]);
        let scale_y = (bounds[3] - bounds[1]) / (max_bounds[3] - max_bounds[1]);
        factor = factor.min(scale_x.max(scale_y));
    }
    factor
}

fn soft_burst() -> RoundedPolygon {
    custom_polygon(
        &[
            (Vec2::new(0.193, 0.277), CornerRounding::new(0.053)),
            (Vec2::new(0.176, 0.055), CornerRounding::new(0.053)),
        ],
        10,
        false,
    )
    .normalized()
}

fn cookie9() -> RoundedPolygon {
    RoundedPolygon::star(9, 1.0, 0.8, CornerRounding::new(0.5), Vec2::ZERO)
        .transformed(|p| rotate_degrees(p, -90.0))
        .normalized()
}

fn pentagon() -> RoundedPolygon {
    custom_polygon(
        &[
            (Vec2::new(0.500, -0.009), CornerRounding::new(0.172)),
            (Vec2::new(1.030, 0.365), CornerRounding::new(0.164)),
            (Vec2::new(0.828, 0.970), CornerRounding::new(0.169)),
        ],
        1,
        true,
    )
    .normalized()
}

fn pill() -> RoundedPolygon {
    custom_polygon(
        &[
            (Vec2::new(0.961, 0.039), CornerRounding::new(0.426)),
            (Vec2::new(1.001, 0.428), CornerRounding::UNROUNDED),
            (Vec2::new(1.000, 0.609), CornerRounding::new(1.000)),
        ],
        2,
        true,
    )
    .normalized()
}

fn sunny() -> RoundedPolygon {
    RoundedPolygon::star(8, 1.0, 0.8, CornerRounding::new(0.15), Vec2::ZERO).normalized()
}

fn cookie4() -> RoundedPolygon {
    custom_polygon(
        &[
            (Vec2::new(1.237, 1.236), CornerRounding::new(0.258)),
            (Vec2::new(0.500, 0.918), CornerRounding::new(0.233)),
        ],
        4,
        false,
    )
    .normalized()
}

fn oval() -> RoundedPolygon {
    RoundedPolygon::circle(8, 1.0, Vec2::ZERO)
        .transformed(|p| Vec2::new(p.x, p.y * 0.64))
        .transformed(|p| rotate_degrees(p, -45.0))
        .normalized()
}

fn rotate_degrees(point: Vec2, angle_degrees: f32) -> Vec2 {
    let a = angle_degrees.to_radians();
    let (sin, cos) = a.sin_cos();
    Vec2::new(
        point.y.mul_add(-sin, point.x * cos),
        point.y.mul_add(cos, point.x * sin),
    )
}

/// Repeats `points_with_rounding` around the centre `(0.5, 0.5)`,
/// mirrored when `mirroring` is set.
fn custom_polygon(
    points_with_rounding: &[(Vec2, CornerRounding)],
    reps: usize,
    mirroring: bool,
) -> RoundedPolygon {
    let center = Vec2::splat(0.5);
    let mut points: Vec<Vec2> = Vec::new();
    let mut roundings: Vec<CornerRounding> = Vec::new();
    if mirroring {
        let angles: Vec<f32> = points_with_rounding
            .iter()
            .map(|(p, _)| (p.y - center.y).atan2(p.x - center.x).to_degrees())
            .collect();
        let distances: Vec<f32> = points_with_rounding
            .iter()
            .map(|(p, _)| (*p - center).length())
            .collect();
        let actual_reps = reps * 2;
        let section_angle = 360.0 / usize_to_f32(actual_reps);
        for rep in 0..actual_reps {
            for (index, _pair) in points_with_rounding.iter().enumerate() {
                let i = if rep % 2 == 0 {
                    index
                } else {
                    points_with_rounding.len() - 1 - index
                };
                if i > 0 || rep % 2 == 0 {
                    let angle_deg = section_angle.mul_add(
                        usize_to_f32(rep),
                        if rep % 2 == 0 {
                            angles[i]
                        } else {
                            2.0f32.mul_add(angles[0], section_angle - angles[i])
                        },
                    );
                    let a = angle_deg.to_radians();
                    let point = center + Vec2::new(a.cos(), a.sin()) * distances[i];
                    points.push(point);
                    roundings.push(points_with_rounding[i].1);
                }
            }
        }
    } else {
        let np = points_with_rounding.len();
        for k in 0..np * reps {
            let base = points_with_rounding[k % np];
            let rotated = rotate_around(
                base.0,
                usize_to_f32(k / np) * 360.0 / usize_to_f32(reps),
                center,
            );
            points.push(rotated);
            roundings.push(base.1);
        }
    }
    RoundedPolygon::from_vertices(
        &points,
        CornerRounding::UNROUNDED,
        Some(&roundings),
        Some(center),
    )
}

fn rotate_around(point: Vec2, angle_degrees: f32, center: Vec2) -> Vec2 {
    center + rotate_degrees(point - center, angle_degrees)
}

//! Finds the visible differences between two pictures of the same widget.
//!
//! Three measures work together, because each one alone misses mistakes:
//!
//! - **Shape**: a pixel needs a similar colour within one pixel around it in
//!   the other picture. This forgives the antialiasing of another renderer,
//!   but not an edge that moved by 1 dp (two pixels).
//! - **Tone**: the mean colour around a pixel has to match. This finds weak
//!   but large differences: a state layer, a shadow, opacity. Next to strong
//!   contrast (text, edges) it allows more, because glyphs are rasterized
//!   differently. On a flat surface with little contrast there is no glyph
//!   to forgive: only the base limit applies there, and the mean is taken
//!   at the pixel itself instead of the closest one within a pixel. A
//!   1 px edge shift then still stays under the limit at that contrast
//!   (its share of the window is at most 1/7 of it), while a 1 dp shift
//!   (2 px) exceeds it.
//! - **Hue**: like tone, but for the difference between the channels and with
//!   a small radius. Another rasterization changes how strongly a thin line or
//!   a glyph is painted, but not its hue, so this finds a wrong line colour.
//!
//! A fourth measure looks for **gaps**: a hairline through an area that is
//! evenly filled in the left picture, such as a seam between two segments
//! of one shape. It is too thin for the tone and too faint for the shape,
//! so it is judged pixel by pixel, and only where the other three measures
//! report nothing nearby. What they drop as too small or too weak does not
//! hide a gap.
//!
//! The limits separate the `control_*` cases, which draw the same thing in
//! both renderers, from the deliberate mistakes in `tools/widget_parity/faults`.

use super::picture::Picture;

/// Largest colour distance (0-255) that still counts as the same shape.
pub(super) const SHAPE_LIMIT: u8 = 60;
/// Largest distance of the mean colour on an even surface.
const TONE_LIMIT: f32 = 4.0;
/// Share of the local contrast that is added to [`TONE_LIMIT`].
const TONE_CONTRAST_SHARE: f32 = 0.12;
/// Below this local contrast the contrast share is not added and the
/// mean is compared at the pixel itself: on a flat, low-contrast surface
/// there is no glyph antialiasing to forgive, so the base limit alone
/// decides. This finds a fill that is inset by 1 dp (2 px), whose ring
/// pixels differ from the ground by only ~27/255: the closest-mean tone
/// there is ~27/7 < 4, but the same-pixel mean is ~2·27/7 > 4.
const FLAT_TONE_CONTRAST: f32 = 30.0;
/// The flat term is only clear above this. A finding with fewer than
/// [`MIN_PIXELS`] clear pixels is marginal: one colour step of rounding on
/// another machine decides whether it exists, so it is no new difference, and
/// a listed one that weak may stay away.
pub(super) const FLAT_TONE_CLEAR: f32 = 4.5;
/// The mean colour covers this many pixels in each direction.
const TONE_RADIUS: usize = 3;
/// Largest distance of the hue on an even surface.
const HUE_LIMIT: f32 = 4.0;
/// Share of the local hue contrast that is added to [`HUE_LIMIT`].
const HUE_CONTRAST_SHARE: f32 = 0.2;
/// The mean hue covers this many pixels in each direction.
const HUE_RADIUS: usize = 1;
/// A pixel is inside an even area if the pixels this far around it...
const GAP_SOLID_RADIUS: usize = 2;
/// ...differ by at most this much.
const GAP_SOLID_RANGE: u8 = 6;
/// Largest distance of such a pixel that is not a gap.
const GAP_LIMIT: u8 = 20;
/// Differences this close to each other are one finding.
const MERGE_RADIUS: usize = 8;
/// The seams of one shape are single pixels, further apart than that.
const GAP_MERGE_RADIUS: usize = 12;
/// Smaller findings are noise of the rasterization.
const MIN_PIXELS: usize = 8;

/// One connected area that differs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Finding {
    /// Left, top, right and bottom edge in pixels; right and bottom are
    /// exclusive.
    pub(super) area: [usize; 4],
    /// Number of pixels that differ.
    pub(super) pixels: usize,
    /// Largest shape distance.
    pub(super) shape: u8,
    /// Largest tone distance.
    pub(super) tone: f32,
    /// Largest hue distance.
    pub(super) hue: f32,
    /// Largest distance of a gap pixel; zero for every other finding.
    pub(super) gap: u8,
    /// It only exists thanks to flat pixels below [`FLAT_TONE_CLEAR`].
    pub(super) marginal: bool,
}

/// Lists every visible difference, largest first.
pub(super) fn compare(left: &Picture, right: &Picture) -> Result<Vec<Finding>, String> {
    if (left.width, left.height) != (right.width, right.height) {
        return Err(format!(
            "sizes differ: {}x{} and {}x{}",
            left.width, left.height, right.width, right.height
        ));
    }
    let shape = larger(shape_distances(left, right), &shape_distances(right, left));
    let tone_means = (
        means(left, TONE_RADIUS, rgb),
        means(right, TONE_RADIUS, rgb),
    );
    let tone = mean_distances(left, &tone_means.0, &tone_means.1);
    let flat_tone: Vec<f32> = tone_means
        .0
        .iter()
        .zip(&tone_means.1)
        .map(|(left_mean, right_mean)| {
            left_mean
                .iter()
                .zip(right_mean)
                .map(|(left_value, right_value)| (left_value - right_value).abs())
                .fold(0.0, f32::max)
        })
        .collect();
    let tone_contrast = larger(
        contrasts(left, TONE_RADIUS, rgb),
        &contrasts(right, TONE_RADIUS, rgb),
    );
    let hue = mean_distances(
        left,
        &means(left, HUE_RADIUS, hue_of),
        &means(right, HUE_RADIUS, hue_of),
    );
    let hue_contrast = larger(
        contrasts(left, HUE_RADIUS, hue_of),
        &contrasts(right, HUE_RADIUS, hue_of),
    );
    let differs_above = |flat_limit: f32| -> Vec<bool> {
        (0..left.pixels.len())
            .map(|index| {
                shape[index] > SHAPE_LIMIT
                    || tone[index] > TONE_CONTRAST_SHARE.mul_add(tone_contrast[index], TONE_LIMIT)
                    || (tone_contrast[index] < FLAT_TONE_CONTRAST && flat_tone[index] > flat_limit)
                    || hue[index] > HUE_CONTRAST_SHARE.mul_add(hue_contrast[index], HUE_LIMIT)
            })
            .collect()
    };
    let differs = differs_above(TONE_LIMIT);
    let clear = differs_above(FLAT_TONE_CLEAR);
    let (mut findings, reported) = group(
        left,
        &differs,
        &clear,
        &shape,
        &tone,
        &hue,
        &[],
        MERGE_RADIUS,
    );
    let gaps = gap_distances(left, right);
    let mut alone: Vec<bool> = gaps.iter().map(|gap| *gap > GAP_LIMIT).collect();
    for index in reported {
        left.around(index, MERGE_RADIUS, |near| alone[near] = false);
    }
    let gaps = group(
        left,
        &alone,
        &alone,
        &shape,
        &tone,
        &hue,
        &gaps,
        GAP_MERGE_RADIUS,
    );
    findings.extend(gaps.0);
    findings.sort_by_key(|finding| std::cmp::Reverse(finding.pixels));
    Ok(findings)
}

/// Keeps the larger value of each pair.
fn larger<T: PartialOrd + Copy>(mut left: Vec<T>, right: &[T]) -> Vec<T> {
    for (value, other) in left.iter_mut().zip(right) {
        if *other > *value {
            *value = *other;
        }
    }
    left
}

/// Lowest and highest value per channel around a pixel.
fn range(picture: &Picture, index: usize, radius: usize) -> [(u8, u8); 3] {
    let mut range = [(u8::MAX, 0); 3];
    picture.around(index, radius, |near| {
        for (limits, value) in range.iter_mut().zip(picture.pixels[near]) {
            *limits = (limits.0.min(value), limits.1.max(value));
        }
    });
    range
}

/// Distance of every pixel of `from` to the colours at the same place in `to`.
fn shape_distances(from: &Picture, to: &Picture) -> Vec<u8> {
    (0..from.pixels.len())
        .map(|index| {
            range(to, index, 1)
                .iter()
                .zip(from.pixels[index])
                .map(|((low, high), value)| {
                    low.saturating_sub(value).max(value.saturating_sub(*high))
                })
                .max()
                .unwrap_or(0)
        })
        .collect()
}

/// Distance of every pixel inside an even area of `from` to the pixel at
/// the same place in `to`; zero outside even areas.
fn gap_distances(from: &Picture, to: &Picture) -> Vec<u8> {
    (0..from.pixels.len())
        .map(|index| {
            let even = range(from, index, GAP_SOLID_RADIUS)
                .iter()
                .all(|(low, high)| high - low <= GAP_SOLID_RANGE);
            if !even {
                return 0;
            }
            from.pixels[index]
                .iter()
                .zip(to.pixels[index])
                .map(|(left, right)| left.abs_diff(right))
                .max()
                .unwrap_or(0)
        })
        .collect()
}

/// The channels of a colour.
fn rgb(colour: [u8; 3]) -> [f32; 3] {
    colour.map(f32::from)
}

/// Red and blue relative to green. Grey is zero, whatever its brightness.
fn hue_of(colour: [u8; 3]) -> [f32; 2] {
    let [red, green, blue] = rgb(colour);
    [red - green, blue - green]
}

/// Largest range of a value around every pixel.
fn contrasts<const N: usize>(
    picture: &Picture,
    radius: usize,
    value: fn([u8; 3]) -> [f32; N],
) -> Vec<f32> {
    (0..picture.pixels.len())
        .map(|index| {
            let mut range = [(f32::MAX, f32::MIN); N];
            picture.around(index, radius, |near| {
                for (limits, value) in range.iter_mut().zip(value(picture.pixels[near])) {
                    *limits = (limits.0.min(value), limits.1.max(value));
                }
            });
            range
                .iter()
                .map(|(low, high)| high - low)
                .fold(0.0, f32::max)
        })
        .collect()
}

/// Distance between the mean values of both pictures around every pixel. The
/// closest mean value within a pixel counts, in both directions.
fn mean_distances<const N: usize>(
    size: &Picture,
    left_means: &[[f32; N]],
    right_means: &[[f32; N]],
) -> Vec<f32> {
    larger(
        closest_distances(size, left_means, right_means),
        &closest_distances(size, right_means, left_means),
    )
}

/// Mean value around every pixel.
fn means<const N: usize>(
    picture: &Picture,
    radius: usize,
    value: fn([u8; 3]) -> [f32; N],
) -> Vec<[f32; N]> {
    (0..picture.pixels.len())
        .map(|index| {
            let (mut sum, mut count) = ([0.0; N], 0.0);
            picture.around(index, radius, |near| {
                for (sum, value) in sum.iter_mut().zip(value(picture.pixels[near])) {
                    *sum += value;
                }
                count += 1.0;
            });
            sum.map(|sum| sum / count)
        })
        .collect()
}

/// Distance of every value of `from` to the closest one within a pixel in
/// `to`.
fn closest_distances<const N: usize>(
    size: &Picture,
    from: &[[f32; N]],
    to: &[[f32; N]],
) -> Vec<f32> {
    (0..from.len())
        .map(|index| {
            let mut closest = f32::MAX;
            size.around(index, 1, |near| {
                let distance = from[index]
                    .iter()
                    .zip(to[near])
                    .map(|(left, right)| (left - right).abs())
                    .fold(0.0, f32::max);
                closest = closest.min(distance);
            });
            closest
        })
        .collect()
}

/// Joins neighbouring differences into findings. Also lists the pixels of
/// the findings that are not marginal.
#[expect(
    clippy::too_many_arguments,
    reason = "the four measures of one picture"
)]
fn group(
    size: &Picture,
    differs: &[bool],
    clear: &[bool],
    shape: &[u8],
    tone: &[f32],
    hue: &[f32],
    gaps: &[u8],
    radius: usize,
) -> (Vec<Finding>, Vec<usize>) {
    let mut open: Vec<bool> = differs.to_vec();
    let mut findings = Vec::new();
    let mut reported = Vec::new();
    for start in 0..open.len() {
        if !std::mem::take(&mut open[start]) {
            continue;
        }
        let mut finding = Finding {
            area: [usize::MAX, usize::MAX, 0, 0],
            pixels: 0,
            shape: 0,
            tone: 0.0,
            hue: 0.0,
            gap: 0,
            marginal: false,
        };
        let mut clear_pixels = 0;
        let mut members = Vec::new();
        let mut queue = vec![start];
        while let Some(index) = queue.pop() {
            let (x, y) = (index % size.width, index / size.width);
            let [left, top, right, bottom] = finding.area;
            finding.area = [left.min(x), top.min(y), right.max(x + 1), bottom.max(y + 1)];
            finding.pixels += 1;
            members.push(index);
            clear_pixels += usize::from(clear[index]);
            finding.shape = finding.shape.max(shape[index]);
            finding.tone = finding.tone.max(tone[index]);
            finding.hue = finding.hue.max(hue[index]);
            finding.gap = finding.gap.max(gaps.get(index).copied().unwrap_or(0));
            size.around(index, radius, |near| {
                if std::mem::take(&mut open[near]) {
                    queue.push(near);
                }
            });
        }
        finding.marginal = clear_pixels < MIN_PIXELS;
        if finding.pixels >= MIN_PIXELS {
            findings.push(finding);
            if !finding.marginal {
                reported.append(&mut members);
            }
        }
    }
    (findings, reported)
}

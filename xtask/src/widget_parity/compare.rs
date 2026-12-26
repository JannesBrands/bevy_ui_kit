//! Finds the visible differences between two pictures of the same widget.
//!
//! Two measures work together, because each one alone misses mistakes:
//!
//! - **Shape**: a pixel needs a similar colour within one pixel around it in
//!   the other picture. This forgives the antialiasing of another renderer,
//!   but not an edge that moved by 1 dp (two pixels).
//! - **Tone**: the mean colour around a pixel has to match. This finds weak
//!   but large differences: a state layer, a shadow, opacity. Next to strong
//!   contrast (text, edges) it allows more, because glyphs are rasterized
//!   differently.
//!
//! The limits separate the `control_*` cases, which draw the same thing in
//! both renderers, from the deliberate mistakes in `tools/widget_parity/faults`.

use super::picture::Picture;

/// Largest colour distance (0-255) that still counts as the same shape.
const SHAPE_LIMIT: u8 = 60;
/// Largest distance of the mean colour on an even surface.
const TONE_LIMIT: f32 = 4.0;
/// Share of the local contrast that is added to [`TONE_LIMIT`].
const TONE_CONTRAST_SHARE: f32 = 0.12;
/// The mean colour covers this many pixels in each direction.
const TONE_RADIUS: usize = 3;
/// Differences this close to each other are one finding.
const MERGE_RADIUS: usize = 8;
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
    let (left_tones, right_tones) = (tones(left), tones(right));
    let tone = larger(
        tone_distances(left, &left_tones, &right_tones),
        &tone_distances(left, &right_tones, &left_tones),
    );
    let contrast = larger(contrasts(left), &contrasts(right));
    let differs: Vec<bool> = (0..left.pixels.len())
        .map(|index| {
            let tone_limit = TONE_CONTRAST_SHARE.mul_add(f32::from(contrast[index]), TONE_LIMIT);
            shape[index] > SHAPE_LIMIT || tone[index] > tone_limit
        })
        .collect();
    Ok(group(left, &differs, &shape, &tone))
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

/// Largest difference between neighbouring colours around every pixel.
fn contrasts(picture: &Picture) -> Vec<u8> {
    (0..picture.pixels.len())
        .map(|index| {
            range(picture, index, TONE_RADIUS)
                .iter()
                .map(|(low, high)| high - low)
                .max()
                .unwrap_or(0)
        })
        .collect()
}

/// Mean colour around every pixel.
fn tones(picture: &Picture) -> Vec<[f32; 3]> {
    (0..picture.pixels.len())
        .map(|index| {
            let (mut sum, mut count) = ([0.0; 3], 0.0);
            picture.around(index, TONE_RADIUS, |near| {
                for (sum, value) in sum.iter_mut().zip(picture.pixels[near]) {
                    *sum += f32::from(value);
                }
                count += 1.0;
            });
            sum.map(|sum| sum / count)
        })
        .collect()
}

/// Distance of every mean colour of `from` to the closest one within a pixel
/// in `to`.
fn tone_distances(size: &Picture, from: &[[f32; 3]], to: &[[f32; 3]]) -> Vec<f32> {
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

/// Joins neighbouring differences into findings.
fn group(size: &Picture, differs: &[bool], shape: &[u8], tone: &[f32]) -> Vec<Finding> {
    let mut open: Vec<bool> = differs.to_vec();
    let mut findings = Vec::new();
    for start in 0..open.len() {
        if !std::mem::take(&mut open[start]) {
            continue;
        }
        let mut finding = Finding {
            area: [usize::MAX, usize::MAX, 0, 0],
            pixels: 0,
            shape: 0,
            tone: 0.0,
        };
        let mut queue = vec![start];
        while let Some(index) = queue.pop() {
            let (x, y) = (index % size.width, index / size.width);
            let [left, top, right, bottom] = finding.area;
            finding.area = [left.min(x), top.min(y), right.max(x + 1), bottom.max(y + 1)];
            finding.pixels += 1;
            finding.shape = finding.shape.max(shape[index]);
            finding.tone = finding.tone.max(tone[index]);
            size.around(index, MERGE_RADIUS, |near| {
                if std::mem::take(&mut open[near]) {
                    queue.push(near);
                }
            });
        }
        if finding.pixels >= MIN_PIXELS {
            findings.push(finding);
        }
    }
    findings.sort_by_key(|finding| std::cmp::Reverse(finding.pixels));
    findings
}

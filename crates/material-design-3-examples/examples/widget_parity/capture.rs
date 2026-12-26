//! Screenshot capture: the whole window is captured, then cropped to
//! the case canvas (the window is sized for the largest selected case)
//! and written as PNG in the observer, like `save_to_disk` does.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bevy::asset::RenderAssetUsages;
use bevy::ecs::prelude::*;
use bevy::image::Image;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};

/// Shared outcome slot between the screenshot observer and the driver.
pub(crate) type ShotOutcome = Arc<Mutex<Option<Result<(), String>>>>;

/// A fresh empty outcome slot.
pub(crate) fn new_outcome() -> ShotOutcome {
    Arc::new(Mutex::new(None))
}

/// Reads the outcome once without blocking.
pub(crate) fn poll_outcome(outcome: &ShotOutcome) -> Option<Result<(), String>> {
    outcome.lock().map_or_else(
        |_| Some(Err("screenshot outcome lock poisoned".to_owned())),
        |slot| slot.clone(),
    )
}

/// Crops the top-left `crop_width` × `crop_height` block out of an RGBA8
/// image row by row.
pub(crate) fn crop_rgba_top_left(
    width: u32,
    height: u32,
    data: &[u8],
    crop_width: u32,
    crop_height: u32,
) -> Result<Vec<u8>, String> {
    if crop_width > width || crop_height > height {
        return Err(format!(
            "crop {crop_width}x{crop_height} is larger than the {width}x{height} screenshot"
        ));
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "widths are window pixels, far below usize range on the test host"
    )]
    let (row_stride, crop_row_bytes) = (width as usize * 4, crop_width as usize * 4);
    #[allow(
        clippy::cast_possible_truncation,
        reason = "height is a window pixel count, far below usize range on the test host"
    )]
    let needed = row_stride * crop_height as usize;
    if data.len() < needed {
        return Err(format!(
            "screenshot data has {} bytes, need at least {needed}",
            data.len()
        ));
    }
    let mut cropped = Vec::with_capacity(crop_row_bytes * crop_height as usize);
    for row in 0..crop_height {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "row indexes are bounded by the crop height checked above"
        )]
        let start = row as usize * row_stride;
        cropped.extend_from_slice(&data[start..start + crop_row_bytes]);
    }
    Ok(cropped)
}

/// Requests a cropped screenshot of the primary window to `path`.
///
/// The observer writes the file and leaves the outcome in `outcome` for
/// the driver to poll on later (zero-time) frames.
pub(crate) fn request_cropped_screenshot(
    commands: &mut Commands<'_, '_>,
    path: PathBuf,
    crop_width: u32,
    crop_height: u32,
    outcome: &ShotOutcome,
) {
    if let Some(parent) = path.parent()
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        store_outcome(
            outcome,
            Err(format!("cannot create {}: {error}", parent.display())),
        );
        return;
    }
    let slot = Arc::clone(outcome);
    commands.spawn(Screenshot::primary_window()).observe(
        move |captured: On<ScreenshotCaptured>| {
            let result = save_cropped(&captured.image, &path, crop_width, crop_height);
            store_outcome(&slot, result);
        },
    );
}

/// Crops one captured image and saves it as PNG.
fn save_cropped(
    image: &Image,
    path: &PathBuf,
    crop_width: u32,
    crop_height: u32,
) -> Result<(), String> {
    let converted = image
        .convert(TextureFormat::Rgba8UnormSrgb)
        .ok_or_else(|| "screenshot is not convertible to RGBA8".to_owned())?;
    let data = converted
        .data
        .as_deref()
        .ok_or_else(|| "screenshot has no pixel data".to_owned())?;
    let cropped = crop_rgba_top_left(
        converted.width(),
        converted.height(),
        data,
        crop_width,
        crop_height,
    )?;
    let out = Image::new(
        Extent3d {
            width: crop_width,
            height: crop_height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        cropped,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    let dynamic = out
        .try_into_dynamic()
        .map_err(|error| format!("cannot convert screenshot: {error}"))?;
    dynamic
        .save(path)
        .map_err(|error| format!("cannot save {}: {error}", path.display()))
}

/// Stores the outcome, ignoring a poisoned lock (the driver then reports
/// its own timeout through `poll_outcome`'s poisoned branch).
fn store_outcome(outcome: &ShotOutcome, result: Result<(), String>) {
    if let Ok(mut slot) = outcome.lock() {
        *slot = Some(result);
    }
}

#[cfg(test)]
mod tests {
    use super::{crop_rgba_top_left, new_outcome, poll_outcome, store_outcome};

    #[test]
    fn crop_takes_the_top_left_block() {
        // 3x2 RGBA image: row 0 is bytes 0..12, row 1 is 12..24.
        let data: Vec<u8> = (0..24).collect();
        let cropped = crop_rgba_top_left(3, 2, &data, 2, 1).expect("crop fits");
        assert_eq!(cropped, vec![0, 1, 2, 3, 4, 5, 6, 7]);
        let cropped = crop_rgba_top_left(3, 2, &data, 1, 2).expect("crop fits");
        assert_eq!(cropped, vec![0, 1, 2, 3, 12, 13, 14, 15]);
    }

    #[test]
    fn crop_rejects_oversized_and_short_inputs() {
        let data = vec![0_u8; 8];
        assert!(crop_rgba_top_left(2, 1, &data, 3, 1).is_err());
        assert!(crop_rgba_top_left(2, 2, &data, 2, 2).is_err());
    }

    #[test]
    fn outcome_round_trips_through_the_slot() {
        let outcome = new_outcome();
        assert_eq!(poll_outcome(&outcome), None);
        store_outcome(&outcome, Ok(()));
        assert_eq!(poll_outcome(&outcome), Some(Ok(())));
    }
}

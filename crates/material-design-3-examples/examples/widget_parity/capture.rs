//! Screenshot capture: the window has the size of the case, the whole
//! window is captured and written as PNG in the observer, like
//! `save_to_disk` does.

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

/// Requests a screenshot of the primary window to `path`; it has to be
/// `width` x `height` pixels.
///
/// The observer writes the file and leaves the outcome in `outcome` for
/// the driver to poll on later (zero-time) frames.
pub(crate) fn request_screenshot(
    commands: &mut Commands<'_, '_>,
    path: PathBuf,
    width: u32,
    height: u32,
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
            let result = save_checked(&captured.image, &path, width, height);
            store_outcome(&slot, result);
        },
    );
}

/// Saves one captured image as PNG if it has the expected size.
fn save_checked(image: &Image, path: &PathBuf, width: u32, height: u32) -> Result<(), String> {
    let converted = image
        .convert(TextureFormat::Rgba8UnormSrgb)
        .ok_or_else(|| "screenshot is not convertible to RGBA8".to_owned())?;
    let data = converted
        .data
        .as_deref()
        .ok_or_else(|| "screenshot has no pixel data".to_owned())?;
    if (converted.width(), converted.height()) != (width, height) {
        return Err(format!(
            "screenshot is {}x{}, the case needs {width}x{height}",
            converted.width(),
            converted.height()
        ));
    }
    let out = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data.to_vec(),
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
    use super::{new_outcome, poll_outcome, store_outcome};

    #[test]
    fn outcome_round_trips_through_the_slot() {
        let outcome = new_outcome();
        assert_eq!(poll_outcome(&outcome), None);
        store_outcome(&outcome, Ok(()));
        assert_eq!(poll_outcome(&outcome), Some(Ok(())));
    }
}

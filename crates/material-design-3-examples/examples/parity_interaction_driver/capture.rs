//! Screenshot request polling for the replay driver.
//!
//! A `Capture` micro-op issues an asynchronous Bevy screenshot; the replay
//! state machine then polls [`shot_still_pending`] each frame until the
//! minimum frame count has elapsed and the PNG exists on disk.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

/// Minimum frames a screenshot request is given before its file is polled.
pub(crate) const SCREENSHOT_MIN_FRAMES: u32 = 4;

/// Maximum frames a screenshot request is awaited before it is declared
/// timed out (mirrors the gallery capture session's 600-frame cap). Without
/// a cap a render/disk failure hangs the driver forever.
pub(crate) const SCREENSHOT_MAX_FRAMES: u32 = 600;

/// A screenshot request that has been issued but whose PNG is not yet known
/// to be on disk.
#[derive(Debug)]
pub(crate) struct PendingShot {
    pub(crate) path: PathBuf,
    pub(crate) frames: u32,
}

/// Returns `true` while a pending screenshot still has to be waited on.
///
/// Each call increments the frame counter and clears the shot once it is
/// ready. On timeout the shot is cleared, `had_error` is set (so the driver
/// exits non-zero), and a warning with the path and frame count is logged.
pub(crate) fn shot_still_pending(state: &mut crate::replay::ReplayState) -> bool {
    let Some(mut pending) = state.shot.take() else {
        return false;
    };
    pending.frames += 1;
    if pending.frames >= SCREENSHOT_MIN_FRAMES && pending.path.exists() {
        return false;
    }
    if pending.frames >= SCREENSHOT_MAX_FRAMES {
        eprintln!(
            "[parity-driver] WARN screenshot_timeout path={} frames={}",
            pending.path.display(),
            pending.frames
        );
        state.had_error = true;
        return false;
    }
    state.shot = Some(pending);
    true
}

/// Issues a screenshot of the primary window to `path`, registers it as the
/// pending shot, and records `label` in the phase frame list.
pub(crate) fn request_screenshot(
    commands: &mut Commands,
    path: PathBuf,
    label: String,
    state: &mut crate::replay::ReplayState,
) {
    if let Some(parent) = path.parent()
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        eprintln!(
            "[parity-driver] WARN cannot create screenshot dir {}: {error}",
            parent.display()
        );
        state.had_error = true;
    }
    if let Err(error) = std::fs::remove_file(&path)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!(
            "[parity-driver] WARN cannot remove stale screenshot {}: {error}",
            path.display()
        );
        state.had_error = true;
    }
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path.clone()));
    state.shot = Some(PendingShot { path, frames: 0 });
    state.phase_frames.push(label);
}

#[cfg(test)]
mod tests {
    use super::{PendingShot, SCREENSHOT_MAX_FRAMES, SCREENSHOT_MIN_FRAMES, shot_still_pending};
    use crate::replay::ReplayState;
    use crate::scenario::DriverOptions;
    use material_design_3_examples::gallery::GalleryFamily;
    use std::path::PathBuf;

    fn replay_state() -> ReplayState {
        ReplayState::new(
            DriverOptions {
                scenarios_dir: PathBuf::new(),
                out_dir: PathBuf::new(),
                categories: Vec::new(),
                widgets: Vec::new(),
                family: GalleryFamily::default(),
                family_explicit: false,
                strict_scenarios: false,
            },
            Vec::new(),
        )
    }

    fn temp_shot_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "parity_capture_test_{}_{label}.png",
            std::process::id()
        ))
    }

    #[test]
    fn shot_still_pending_is_false_without_a_pending_shot() {
        let mut state = replay_state();
        assert!(!shot_still_pending(&mut state));
        assert!(!state.had_error);
    }

    #[test]
    fn shot_still_pending_increments_frames_and_waits_for_the_file() {
        let path = temp_shot_path("waits");
        let _ = std::fs::remove_file(&path);
        let mut state = replay_state();
        state.shot = Some(PendingShot { path, frames: 0 });

        assert!(shot_still_pending(&mut state));
        let pending = state.shot.as_ref().expect("shot is retained while waiting");
        assert_eq!(pending.frames, 1);
        assert!(!state.had_error);
    }

    #[test]
    fn shot_still_pending_clears_once_min_frames_elapsed_and_file_exists() {
        let path = temp_shot_path("clears");
        std::fs::write(&path, b"png").expect("temp screenshot fixture");
        let mut state = replay_state();
        state.shot = Some(PendingShot {
            path: path.clone(),
            frames: SCREENSHOT_MIN_FRAMES - 1,
        });

        assert!(!shot_still_pending(&mut state));
        assert!(state.shot.is_none());
        assert!(!state.had_error);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn shot_still_pending_times_out_and_marks_the_driver_failed() {
        let path = temp_shot_path("timeout");
        let _ = std::fs::remove_file(&path);
        let mut state = replay_state();
        state.shot = Some(PendingShot {
            path,
            frames: SCREENSHOT_MAX_FRAMES - 1,
        });

        assert!(!shot_still_pending(&mut state));
        assert!(state.shot.is_none());
        assert!(state.had_error);
    }
}

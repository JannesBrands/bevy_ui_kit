//! The list of accepted differences, `tools/widget_parity/known.toml`.

use super::compare::{FLAT_TONE_CLEAR, Finding, SHAPE_LIMIT};
use serde::Deserialize;
use std::fmt::Write as _;
use std::path::Path;

/// A finding may exceed its entry by this many colour steps.
const SLACK: f32 = 2.0;
/// Pixels per logical pixel in all pictures.
const PIXEL_RATIO: usize = 2;

/// All accepted differences.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct KnownDifferences {
    /// One entry per finding.
    #[serde(default)]
    pub(super) difference: Vec<KnownDifference>,
}

/// One accepted difference.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct KnownDifference {
    /// Case from `cases.json`.
    pub(super) case: String,
    /// Name of the shot.
    pub(super) shot: String,
    /// Left, top, right and bottom edge in logical pixels.
    pub(super) area: [usize; 4],
    /// Largest shape distance.
    pub(super) shape: u8,
    /// Largest tone distance.
    pub(super) tone: f32,
    /// Largest hue distance.
    pub(super) hue: f32,
    /// What differs and why it is accepted for now.
    pub(super) reason: String,
}

impl KnownDifferences {
    /// Reads the list and rejects entries without a reason.
    pub(super) fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let known: Self =
            toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
        for entry in &known.difference {
            if entry.reason.trim().is_empty() {
                return Err(format!(
                    "{}: {}/{} has no reason",
                    path.display(),
                    entry.case,
                    entry.shot
                ));
            }
        }
        Ok(known)
    }
}

impl KnownDifference {
    /// Whether another machine may not find the difference at all: it is
    /// weak enough that rounding decides (see [`FLAT_TONE_CLEAR`]).
    pub(super) fn may_stay_away(&self) -> bool {
        self.shape <= SHAPE_LIMIT && self.tone <= FLAT_TONE_CLEAR
    }

    /// Whether the entry describes `finding`: inside the same area and not
    /// stronger than before.
    pub(super) fn covers(&self, case: &str, shot: &str, finding: &Finding) -> bool {
        let [left, top, right, bottom] = logical_area(finding);
        let inside = left + 1 >= self.area[0]
            && top + 1 >= self.area[1]
            && right <= self.area[2] + 1
            && bottom <= self.area[3] + 1;
        self.case == case
            && self.shot == shot
            && inside
            && f32::from(finding.shape) <= f32::from(self.shape) + SLACK
            && finding.tone <= self.tone + SLACK
            && finding.hue <= self.hue + SLACK
    }
}

/// Area of a finding in logical pixels, rounded outwards.
pub(super) const fn logical_area(finding: &Finding) -> [usize; 4] {
    let [left, top, right, bottom] = finding.area;
    [
        left / PIXEL_RATIO,
        top / PIXEL_RATIO,
        right.div_ceil(PIXEL_RATIO),
        bottom.div_ceil(PIXEL_RATIO),
    ]
}

/// The entry that would accept `finding`, without its reason.
pub(super) fn entry(case: &str, shot: &str, finding: &Finding) -> String {
    let mut entry = String::from("[[difference]]\n");
    let _ = writeln!(entry, "case = \"{case}\"\nshot = \"{shot}\"");
    let _ = writeln!(entry, "area = {:?}", logical_area(finding));
    let _ = writeln!(
        entry,
        "shape = {}\ntone = {:.1}\nhue = {:.1}\nreason = \"\"",
        finding.shape, finding.tone, finding.hue
    );
    entry
}

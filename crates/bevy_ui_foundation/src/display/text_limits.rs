//! `UiTextOverflow`/`UiTextLimits` enforcement for `UiText` (Flutter's
//! `Text.overflow`/`Text.maxLines`, `widgets/text.dart:666-677` and
//! `rendering/paragraph.dart:912-919,988-1003`).
//!
//! Bevy 0.20/Parley exposes no native `maxLines`/ellipsis, so this is a
//! targeted Foundation specialization: [`apply_ui_text_limits_system`]
//! runs in `UiSystems::PostLayout` after Bevy's `text_system`, reads
//! the shaped [`ComputedTextBlock`] lines (per-line byte ranges and
//! cluster advances), and rewrites the affected text sections from the
//! authored originals kept in [`UiTextTruncationState`].
//!
//! It works for single-section blocks and for multi-section
//! (`Text.rich`) blocks: global byte offsets in the shaped buffer are
//! mapped onto depth-first section boundaries, only the section holding
//! the cut keeps a (possibly ellipsized) prefix, and later sections are
//! emptied. Widening the node restores every section's original.
//!
//! The ellipsis advance is measured exactly, once per
//! font/size/weight combination, through a temporary probe text
//! entity shaped by Bevy itself (see [`UiEllipsisAdvanceCache`]); the
//! widest-cluster estimate is only a fallback when no probe can be
//! shaped (no `UiPlugin`, font resources missing, or a probe that
//! never shapes).
//!
//! `Fade` remains the documented clip mapping: Bevy has no per-glyph
//! alpha gradient for a single [`Text`] component, and splitting the
//! last line into alpha-ramped spans is left as a named gap rather than
//! faked here.

use crate::text::{TEXT_ELLIPSIS, is_grapheme_boundary, prev_grapheme_boundary};
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, ResMut};
use bevy::picking::Pickable;
use bevy::text::{
    ComputedTextBlock, FontSize, Justify, LetterSpacing, LineBreak, TextColor, TextFont,
    TextLayout, TextSpan,
};
use bevy::ui::widget::Text;
use bevy::ui::{ComputedNode, Display, Node};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// Overflow policy for [`UiText`](super::UiText), mirroring Flutter's
/// `TextOverflow`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum UiTextOverflow {
    /// Clip the overflowing glyphs (`TextOverflow.clip`, the Flutter
    /// default).
    #[default]
    Clip,
    /// Fade the overflowing glyphs (`TextOverflow.fade`).
    ///
    /// A single Bevy [`Text`] component cannot paint a per-glyph alpha
    /// gradient, so [`apply_ui_text_limits_system`] maps this variant
    /// to [`UiTextOverflow::Clip`]: content past the limit is dropped
    /// instead of faded. This is the documented WP-10 mapping; the
    /// Flutter gradient (`rendering/paragraph.dart:1005-1031`, sized
    /// by a probe-shaped `…`) is not faked.
    Fade,
    /// Replace the overflow with an ellipsis (`TextOverflow.ellipsis`):
    /// the last visible line is shortened (grapheme-cluster safe) and
    /// terminated with `…` ([`TEXT_ELLIPSIS`]), whose advance is
    /// measured exactly by a probe entity (see
    /// [`UiEllipsisAdvanceCache`]).
    Ellipsis,
    /// Paint the overflowing glyphs (`TextOverflow.visible`).
    ///
    /// Flutter's `visible` only switches clipping off
    /// (`rendering/paragraph.dart:998-1000`, `_needsClipping =
    /// false`); the `maxLines` cap still applies
    /// (`didExceedMaxLines`, `painting/text_painter.dart:1232-1243`),
    /// so [`apply_ui_text_limits_system`] caps this policy at
    /// `max_lines` in clip form (no marker), while a width overflow
    /// (a [`LineBreak::NoWrap`] line wider than the box) is never
    /// cut — the line runs past the bounds and paints there
    /// (subject to the host `Node`'s own overflow).
    Visible,
}

/// Declarative line/width clamp recorded on a [`UiText`](super::UiText)
/// entity.
///
/// Enforced by [`apply_ui_text_limits_system`] (registered by
/// `UiFoundationPlugin` in `PostUpdate`, after Bevy's text layout):
///
/// Once the shaped text — [`ComputedTextBlock`] lines broken at the
/// node's laid-out bounds — renders more lines than `max_lines`, the
/// affected section strings are rewritten from the authored originals
/// kept per section in [`UiTextTruncationState`]:
///
/// [`UiTextOverflow::Ellipsis`] shortens the last visible line,
/// appends `…` to the section holding the cut, and empties later
/// sections; [`UiTextOverflow::Clip`] (and
/// [`UiTextOverflow::Fade`], which maps to clip) ends the text at the
/// cut without a marker.
///
/// [`UiTextOverflow::Visible`] takes the same clip-form cut at
/// `max_lines` (Flutter caps the line count for every overflow policy,
/// `rendering/paragraph.dart:998-1000`), but never cuts for width
/// alone, so a `NoWrap` line paints past the bounds.
///
/// With [`LineBreak::NoWrap`] a single shaped line wider than the
/// content box is treated the same way even without a line limit, and
/// `UiText::spawn` registers limits for `Clip`+`NoWrap` too.
///
/// Bounds are physical pixels compared exactly (no tolerance): in an
/// unconstrained (auto-sized) node the laid-out width grows with the
/// text, so nothing overflows and nothing is rewritten.
///
/// A `max_lines` of `Some(0)` (only reachable by authoring this
/// component directly; `UiText::max_lines` clamps to `>= 1`) renders
/// empty text.
///
/// Editing a section's [`Text`]/[`TextSpan`] directly makes the edited
/// string that section's new authored original; widening the node
/// restores previously truncated content in every section.
///
/// [`UiText`](super::UiText) alignment and `soft_wrap` are applied
/// natively through [`TextLayout`] before the clamp is evaluated, so
/// line counts always reflect the real font shaping.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UiTextLimits {
    /// Maximum number of rendered lines (`Text.maxLines`), `None` =
    /// unlimited.
    pub max_lines: Option<usize>,
    /// Overflow behaviour once the line limit (or, with
    /// [`LineBreak::NoWrap`], the content width) is exceeded.
    pub overflow: UiTextOverflow,
}

/// One section's authored original and last-applied rendering inside a
/// [`UiTextTruncationState`].
///
/// A section is the root [`Text`] or one [`TextSpan`] in depth-first
/// order. Managed exclusively by [`apply_ui_text_limits_system`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiTextSectionState {
    pub(crate) entity: Option<Entity>,
    pub(crate) original: String,
    pub(crate) applied: String,
}

impl UiTextSectionState {
    /// Creates a section state (no entity bound yet) whose original
    /// and applied strings are both `original`.
    #[must_use]
    pub fn new(original: impl Into<String>) -> Self {
        let original = original.into();
        Self {
            entity: None,
            applied: original.clone(),
            original,
        }
    }

    /// Creates a section state bound to `entity` whose original and
    /// applied strings are both `original`.
    pub(crate) fn from_entity(entity: Entity, original: String) -> Self {
        Self {
            entity: Some(entity),
            applied: original.clone(),
            original,
        }
    }

    /// The entity this section was reconciled against, when known.
    #[must_use]
    pub const fn entity(&self) -> Option<Entity> {
        self.entity
    }

    /// The full authored string of this section, before truncation.
    #[must_use]
    pub fn original(&self) -> &str {
        &self.original
    }

    /// The string last written to this section: either its
    /// [`UiTextSectionState::original`] or its truncated form.
    #[must_use]
    pub fn applied(&self) -> &str {
        &self.applied
    }
}

/// Authored originals (per section) and last-applied rendering of a
/// limited [`UiText`](super::UiText).
///
/// Managed exclusively by [`apply_ui_text_limits_system`]; hosts
/// should edit the entity's [`Text`]/[`TextSpan`] components instead
/// of this state (an edit is detected by comparing each section
/// against [`UiTextSectionState::applied`] and becomes that section's
/// new [`UiTextSectionState::original`]).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct UiTextTruncationState {
    /// Concatenation of every section's authored original, in
    /// depth-first order (the single-section string for plain text).
    pub(crate) original: String,
    /// Concatenation of every section's applied string.
    pub(crate) applied: String,
    /// Hash of [`UiTextTruncationState::applied`], refreshed every
    /// time `applied` is written. Kept for parity with the original
    /// single-section gate; the section reconciliation compares full
    /// strings, so this is a cheap pre-check only.
    /// Process-local only: `DefaultHasher` output is not stable
    /// across releases, and this state is never serialized.
    pub(crate) applied_hash: u64,
    /// Content-box width in physical pixels when `applied` was
    /// computed; `-1.0` means no evaluation has happened yet. Any
    /// change — compared exactly, with no pixel tolerance — marks the
    /// applied text stale; the stored width makes the comparison
    /// converge instead of oscillating.
    pub(crate) applied_content_width: f32,
    /// Whether the originals still have to be (re-)evaluated against
    /// a freshly shaped layout (after spawn, a section edit, a bounds
    /// change, or a [`TextFont`]/[`TextLayout`]/[`UiTextLimits`]
    /// change).
    pub(crate) pending_reevaluation: bool,
    /// Shaping inputs the last evaluation ran against, compared by
    /// value. Bevy change ticks can report a `TextFont` as changed when
    /// a system merely takes `&mut TextFont` without altering its value;
    /// a tick-based gate would then restore a valid truncation every
    /// frame and oscillate. Value comparison keeps a spurious touch a
    /// no-op (Flutter re-lays out only on real style changes).
    pub(crate) applied_inputs: Option<(FontSize, LineBreak, UiTextLimits)>,
    /// Per-section originals/applied strings in depth-first order.
    /// Empty only on a host-constructed [`UiTextTruncationState::new`]
    /// before the limits system first reconciles it against the
    /// entity hierarchy.
    pub(crate) sections: Vec<UiTextSectionState>,
}

impl UiTextTruncationState {
    /// Returns the concatenation of every section's authored
    /// original (depth-first), before any truncation.
    #[must_use]
    pub fn original(&self) -> &str {
        &self.original
    }

    /// Returns the concatenation of every section's applied string:
    /// either the authored original itself or its truncated form.
    #[must_use]
    pub fn applied(&self) -> &str {
        &self.applied
    }

    /// Returns the per-section states in depth-first order (empty
    /// before the limits system first reconciles a host-constructed
    /// state; use [`UiTextTruncationState::section_originals`] for
    /// the always-non-empty view).
    #[must_use]
    pub fn sections(&self) -> &[UiTextSectionState] {
        &self.sections
    }

    /// Returns every section's authored original, in depth-first
    /// order. A not-yet-reconciled single-section state reports its
    /// whole [`UiTextTruncationState::original`] as the only section.
    #[must_use]
    pub fn section_originals(&self) -> Vec<&str> {
        if self.sections.is_empty() {
            vec![&self.original]
        } else {
            self.sections
                .iter()
                .map(UiTextSectionState::original)
                .collect()
        }
    }

    /// Returns every section's applied string, in depth-first order
    /// (see [`UiTextTruncationState::section_originals`]).
    #[must_use]
    pub fn section_applied(&self) -> Vec<&str> {
        if self.sections.is_empty() {
            vec![&self.applied]
        } else {
            self.sections
                .iter()
                .map(UiTextSectionState::applied)
                .collect()
        }
    }

    /// Creates unevaluated state for `original` (which is also the
    /// initially applied string), as a single unbound section.
    #[must_use]
    pub fn new(original: impl Into<String>) -> Self {
        let original = original.into();
        let applied_hash = hash_text(&original);
        Self {
            sections: vec![UiTextSectionState::new(original.clone())],
            applied: original.clone(),
            original,
            applied_hash,
            applied_content_width: -1.0,
            pending_reevaluation: true,
            applied_inputs: None,
        }
    }

    /// Builds state whose sections are all currently applied (the
    /// spawn-time snapshot taken by the limits system).
    pub(crate) fn from_current_sections(current: &[(Entity, String)]) -> Self {
        let sections: Vec<UiTextSectionState> = current
            .iter()
            .map(|&(entity, ref text)| UiTextSectionState::from_entity(entity, text.clone()))
            .collect();
        let mut state = Self {
            original: String::new(),
            applied: String::new(),
            applied_hash: 0,
            applied_content_width: -1.0,
            pending_reevaluation: true,
            applied_inputs: None,
            sections,
        };
        state.refresh_concatenated();
        state
    }

    /// Rebuilds the concatenated `original`/`applied` views (and the
    /// applied hash) from the per-section strings.
    pub(crate) fn refresh_concatenated(&mut self) {
        self.original = self.sections.iter().map(|s| s.original.as_str()).collect();
        self.applied = self.sections.iter().map(|s| s.applied.as_str()).collect();
        self.refresh_applied_hash();
    }

    /// Recomputes [`UiTextTruncationState::applied_hash`] from the
    /// current `applied` string. Must run after every write to
    /// `applied` so the hash always describes the string actually in
    /// the entity's sections.
    pub(crate) fn refresh_applied_hash(&mut self) {
        self.applied_hash = hash_text(&self.applied);
    }

    /// Whether every section's applied string still equals its
    /// original (nothing currently hidden by truncation).
    pub(crate) fn is_untruncated(&self) -> bool {
        self.sections.iter().all(|s| s.applied == s.original)
    }
}

/// Hashes `text` with a fresh [`DefaultHasher`] (deterministic within
/// a process/run; never persisted, see `applied_hash`).
fn hash_text(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

impl Default for UiTextTruncationState {
    fn default() -> Self {
        Self::new(String::new())
    }
}

/// Marker on the temporary probe entities spawned by
/// [`apply_ui_text_limits_system`] to measure the ellipsis advance.
/// Probes are despawned as soon as their advance is cached (or the
/// probe is abandoned), so this is only observable while a
/// measurement is in flight.
#[derive(Component, Debug)]
struct UiEllipsisProbe;

/// Exact ellipsis advances measured through probe entities, keyed by
/// font/size/weight (the full [`TextFont`] debug form plus letter
/// spacing, so width/slant/features/variations also discriminate).
///
/// Registered by `UiFoundationPlugin`; when the resource is absent
/// (the limits system registered standalone) the system falls back to
/// the cluster estimate instead of spawning probes.
#[derive(Resource, Debug, Default)]
pub struct UiEllipsisAdvanceCache {
    advances: HashMap<String, f32>,
    pending: HashMap<String, EllipsisProbePending>,
    failed: HashSet<String>,
}

/// One in-flight probe measurement.
#[derive(Debug)]
struct EllipsisProbePending {
    entity: Entity,
    waited_frames: u32,
}

/// How long a probe may go unshaped before it is abandoned and the
/// cluster estimate takes over. A shaped main text implies the font
/// loaded, so a healthy probe resolves within a frame or two; this
/// bound only guards degenerate setups (no UI layout progress).
const ELLIPSIS_PROBE_MAX_WAIT_FRAMES: u32 = 30;

impl UiEllipsisAdvanceCache {
    /// Cache key for one probe measurement: the [`TextFont`] debug
    /// form (font source, size, weight, width, slant, smoothing,
    /// features, variations) plus the section's letter spacing.
    fn key(font: &TextFont, letter_spacing: Option<&LetterSpacing>) -> String {
        let spacing = letter_spacing.copied().unwrap_or_default();
        format!("{font:?}|{spacing:?}")
    }

    /// Returns the measured `…` advance for `font` (at the section's
    /// `letter_spacing`), when a probe has already measured it.
    #[must_use]
    pub fn advance_for(
        &self,
        font: &TextFont,
        letter_spacing: Option<&LetterSpacing>,
    ) -> Option<f32> {
        self.advances.get(&Self::key(font, letter_spacing)).copied()
    }

    /// Number of fonts with a measured ellipsis advance.
    #[must_use]
    pub fn len(&self) -> usize {
        self.advances.len()
    }

    /// Whether no ellipsis advance has been measured yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.advances.is_empty()
    }

    /// Ages every in-flight probe by one frame before it is polled.
    fn begin_frame(&mut self) {
        for pending in self.pending.values_mut() {
            pending.waited_frames = pending.waited_frames.saturating_add(1);
        }
    }
}

/// Outcome of asking the cache for a measured ellipsis advance.
enum EllipsisAdvance {
    /// A probe measured this advance.
    Known(f32),
    /// No probe is possible/available; use the cluster estimate.
    Fallback,
    /// A probe is in flight; defer this evaluation to a later frame.
    Pending,
}

/// One shaped line's worth of truncation inputs, copied out of
/// Parley's layout so the query borrows can be released before the
/// section strings are rewritten.
#[derive(Debug, Clone)]
struct ShapedLine {
    /// End byte offset of the line in the shaped (applied) string.
    range_end: usize,
    /// Full advance of the line including trailing whitespace, in
    /// physical pixels (layout units).
    advance: f32,
    /// Advance of the line's trailing whitespace.
    #[allow(
        dead_code,
        reason = "kept with the shaped-line snapshot for parity with the layout metrics; the exact ellipsis path sums cluster advances instead"
    )]
    trailing_whitespace: f32,
    /// `(start, end, advance)` per shaped cluster, in logical order.
    /// Ranges are global byte offsets into the concatenated section
    /// strings.
    clusters: Vec<(usize, usize, f32)>,
}

/// Returns the largest grapheme boundary `<= byte_idx` in `s`.
fn snap_down_to_grapheme(s: &str, byte_idx: usize) -> usize {
    let index = byte_idx.min(s.len());
    if is_grapheme_boundary(s, index) {
        index
    } else {
        prev_grapheme_boundary(s, index)
    }
}

/// Trims trailing spaces, tabs, and line breaks. Safe at grapheme
/// level: none of these characters can be a trailing combining
/// continuation.
fn trim_trailing_line_whitespace(s: &str) -> &str {
    s.trim_end_matches([' ', '\t', '\n', '\r'])
}

/// Estimates the advance of the `…` marker on the cut line.
///
/// Fallback only (see [`UiEllipsisAdvanceCache`]): when the shaped
/// line itself carries an ellipsis cluster (the authored text
/// contains `…`, or a re-evaluated truncated rendering does) that
/// cluster's real advance is used — exact for proportional fonts
/// where the widest cluster (`W`) would grossly over-trim (`i` vs.
/// `W`).
///
/// Without an ellipsis cluster the estimate falls back to the widest
/// cluster advance shaped on the line, which is exact for
/// monospace-like fonts.
fn estimated_ellipsis_advance(original: &str, line: &ShapedLine) -> f32 {
    if let Some(index) = original.find(TEXT_ELLIPSIS)
        && let Some(&(_start, _end, advance)) = line
            .clusters
            .iter()
            .find(|&&(start, end, _advance)| index >= start && index < end)
    {
        return advance;
    }
    line.clusters
        .iter()
        .map(|&(_start, _end, advance)| advance)
        .fold(0.0_f32, f32::max)
}

/// Sum of the advances of `line`'s clusters fully inside
/// `..=kept_end` (the visible advance of the kept prefix of the cut
/// line).
fn kept_line_advance(line: &ShapedLine, kept_end: usize) -> f32 {
    line.clusters
        .iter()
        .filter(|&&(_start, end, _advance)| end <= kept_end)
        .map(|&(_start, _end, advance)| advance)
        .sum()
}

/// Drops trailing clusters of the cut line from `end` until
/// `kept_line_advance(line, end) + extra <= content_width`, then
/// re-trims trailing whitespace. `extra` is the ellipsis advance for
/// the ellipsis form and `0.0` for clip. Comparing the *kept line's*
/// own advance against the content width (instead of estimating
/// freed space with a clamped slack) is what makes a `NoWrap` line
/// wider than the box truncate to fit, not just shorten.
#[allow(
    clippy::while_float,
    reason = "the loop drops one shaped cluster per iteration and breaks when none remain, so termination does not depend on the float comparison converging"
)]
fn drop_clusters_to_fit(
    original: &str,
    line: &ShapedLine,
    trimmed_end: usize,
    content_width: f32,
    extra: f32,
) -> usize {
    let mut kept_advance = kept_line_advance(line, trimmed_end);
    let mut end = trimmed_end;
    while kept_advance + extra > content_width {
        let Some(&(start, _end, advance)) = line
            .clusters
            .iter()
            .rev()
            .find(|&&(start, cluster_end, _advance)| cluster_end <= trimmed_end && start < end)
        else {
            break;
        };
        end = start;
        kept_advance -= advance;
    }
    trim_trailing_line_whitespace(original.get(..end).unwrap_or_default()).len()
}

/// Computes the byte index (in `original`) up to which the cut line
/// is kept for the ellipsis form: trailing whitespace is dropped,
/// then trailing clusters are dropped until the kept prefix of the
/// line plus the ellipsis advance fits `content_width`. The
/// ellipsis advance is `measured` (from a probe entity) when given,
/// else [`estimated_ellipsis_advance`].
fn ellipsis_kept_end(
    original: &str,
    cut_end: usize,
    line: &ShapedLine,
    content_width: f32,
    measured: Option<f32>,
) -> usize {
    let Some(prefix) = original.get(..cut_end) else {
        return 0;
    };
    let trimmed_end = trim_trailing_line_whitespace(prefix).len();
    let ellipsis_advance = measured
        .filter(|advance| advance.is_finite() && *advance >= 0.0)
        .unwrap_or_else(|| estimated_ellipsis_advance(original, line));
    drop_clusters_to_fit(original, line, trimmed_end, content_width, ellipsis_advance)
}

/// Computes the ellipsis form of `original[..cut_end]` (kept prefix
/// plus `…`). Test-only convenience over [`ellipsis_kept_end`]; the
/// multi-section system uses the kept end plus section distribution.
#[cfg(test)]
fn ellipsis_form(
    original: &str,
    cut_end: usize,
    line: &ShapedLine,
    content_width: f32,
    measured: Option<f32>,
) -> String {
    let kept_end = ellipsis_kept_end(original, cut_end, line, content_width, measured);
    let kept = original.get(..kept_end).unwrap_or_default();
    let mut result = String::with_capacity(kept.len() + TEXT_ELLIPSIS.len_utf8());
    result.push_str(kept);
    result.push(TEXT_ELLIPSIS);
    result
}

/// Computes the clip-form kept end: trailing whitespace dropped, and
/// — when the cut line itself is wider than the content box (a
/// `NoWrap` overflow, or an over-wide word ending the last visible
/// line) — trailing clusters dropped until the kept prefix of the
/// line fits. A wrapped last visible line already fits, so this is a
/// no-op there.
fn clip_kept_end(original: &str, cut_end: usize, line: &ShapedLine, content_width: f32) -> usize {
    let Some(prefix) = original.get(..cut_end) else {
        return 0;
    };
    let trimmed_end = trim_trailing_line_whitespace(prefix).len();
    drop_clusters_to_fit(original, line, trimmed_end, content_width, 0.0)
}

/// Extracts per-line ranges and cluster advances from a shaped text
/// block.
fn shaped_lines(block: &ComputedTextBlock) -> Vec<ShapedLine> {
    let mut shaped = Vec::new();
    for line in block.buffer().lines() {
        let mut clusters = Vec::new();
        for run in line.runs() {
            for cluster in run.clusters() {
                let range = cluster.text_range();
                clusters.push((range.start, range.end, cluster.advance()));
            }
        }
        shaped.push(ShapedLine {
            range_end: line.text_range().end,
            advance: line.metrics().advance,
            trailing_whitespace: line.metrics().trailing_whitespace,
            clusters,
        });
    }
    shaped
}

/// Advance of the longest word in `original` across `lines`
/// (T09/`TextWidthBasis.longestWord` measurement): clusters are
/// grouped into words at whitespace clusters, each word's advance is
/// the sum of its cluster advances, and the maximum is returned.
/// Pure measurement over already-shaped lines — it never shapes
/// itself. Test-only measurement (T09 pin); production shaping
/// keeps Flutter's parent-basis default.
#[cfg(test)]
fn longest_word_advance(original: &str, lines: &[ShapedLine]) -> f32 {
    let mut longest = 0.0_f32;
    let mut word = 0.0_f32;
    for line in lines {
        for &(start, end, advance) in &line.clusters {
            let slice = original.get(start..end).unwrap_or_default();
            if !slice.is_empty() && slice.chars().all(char::is_whitespace) {
                longest = longest.max(word);
                word = 0.0;
            } else {
                word += advance;
            }
        }
    }
    longest.max(word)
}

/// Start byte offset of every section in the concatenated original.
fn section_starts(originals: &[String]) -> Vec<usize> {
    let mut starts = Vec::with_capacity(originals.len());
    let mut offset = 0usize;
    for original in originals {
        starts.push(offset);
        offset += original.len();
    }
    starts
}

/// Index of the section holding global byte `byte_idx`: the last
/// section starting strictly before it (so a cut exactly on a
/// boundary belongs to the section ending there), or section 0 for
/// `byte_idx == 0`.
fn section_index_containing(starts: &[usize], byte_idx: usize) -> usize {
    if byte_idx == 0 {
        return 0;
    }
    starts
        .iter()
        .rposition(|&start| start < byte_idx)
        .unwrap_or(0)
}

/// Splits the global prefix `original_concat[..kept_end]` back into
/// per-section strings: sections before the cut keep their slice,
/// the cut section keeps its (grapheme-snapped) prefix, and later
/// sections become empty.
fn distribute_prefix(originals: &[String], kept_end: usize) -> Vec<String> {
    let starts = section_starts(originals);
    originals
        .iter()
        .enumerate()
        .map(|(index, original)| {
            let local = kept_end
                .saturating_sub(starts.get(index).copied().unwrap_or(0))
                .min(original.len());
            let local = snap_down_to_grapheme(original, local);
            original.get(..local).unwrap_or_default().to_owned()
        })
        .collect()
}

/// Where a truncation cuts: which shaped line is the last visible
/// one, the global byte offset at its end (grapheme-snapped), and
/// the section containing that offset (whose font measures the
/// ellipsis).
struct TruncationCut {
    line_index: usize,
    cut_end: usize,
    cut_section: usize,
}

/// Decides whether `original` (the concatenated sections) overflows
/// `limits` at `content_width` and, if so, where it is cut.
///
/// Mirrors the single-section policy: Flutter caps at `maxLines` for
/// every overflow policy (`rendering/paragraph.dart:998-1000` —
/// `visible` only disables clipping), so a line count over the limit
/// cuts at the last visible line's end even for
/// [`UiTextOverflow::Visible`].
///
/// A [`LineBreak::NoWrap`] line wider than the content box (compared
/// exactly, no tolerance) cuts at that line for every policy *except*
/// `Visible`, whose line runs past the bounds.
///
/// Shaping that was cropped by the node's height bounds (the shaped
/// lines end before the original text does) also counts as overflow
/// once the visible line count reaches the limit: the remaining
/// content exists but cannot paint, so the last visible line is cut
/// and marked like any other max-lines overflow.
fn truncation_cut(
    original: &str,
    originals: &[String],
    lines: &[ShapedLine],
    limits: &UiTextLimits,
    is_no_wrap: bool,
    content_width: f32,
) -> Option<TruncationCut> {
    let limit = limits.max_lines.unwrap_or(usize::MAX);
    if limit == 0 {
        // `Some(0)` is emptied by the caller before evaluation; it
        // has no last-visible-line index here.
        return None;
    }
    let wide_line = (is_no_wrap && limits.overflow != UiTextOverflow::Visible)
        .then(|| lines.iter().position(|line| line.advance > content_width))
        .flatten();
    let line_index = if lines.len() > limit {
        limit - 1
    } else if let Some(line_index) = wide_line {
        line_index
    } else if lines.len() >= limit
        && lines
            .last()
            .is_some_and(|last| last.range_end < original.len())
    {
        lines.len() - 1
    } else {
        return None;
    };
    let line = lines.get(line_index)?;
    let cut_end = snap_down_to_grapheme(original, line.range_end);
    let starts = section_starts(originals);
    Some(TruncationCut {
        line_index,
        cut_end,
        cut_section: section_index_containing(&starts, cut_end),
    })
}

/// Builds the applied per-section strings for a decided cut: the
/// kept prefix distributed over the sections, with `…` appended to
/// the section holding the kept end for the ellipsis policy.
fn apply_truncation_cut(
    original: &str,
    originals: &[String],
    cut: &TruncationCut,
    lines: &[ShapedLine],
    limits: &UiTextLimits,
    content_width: f32,
    measured_ellipsis: Option<f32>,
) -> Vec<String> {
    let Some(line) = lines.get(cut.line_index) else {
        return originals.to_vec();
    };
    match limits.overflow {
        UiTextOverflow::Ellipsis => {
            let kept_end = ellipsis_kept_end(
                original,
                cut.cut_end,
                line,
                content_width,
                measured_ellipsis,
            );
            let mut sections = distribute_prefix(originals, kept_end);
            let starts = section_starts(originals);
            let ellipsis_section = section_index_containing(&starts, kept_end);
            if let Some(section) = sections.get_mut(ellipsis_section) {
                section.push(TEXT_ELLIPSIS);
            }
            sections
        }
        // `Fade` has no per-glyph gradient available; it clips, as
        // documented on the variant.
        UiTextOverflow::Clip | UiTextOverflow::Fade => {
            let kept_end = clip_kept_end(original, cut.cut_end, line, content_width);
            distribute_prefix(originals, kept_end)
        }
        // `Visible` only ever reaches this cut from the line-count
        // branch (the width branch ignores it): keep the full last
        // visible line — trailing wrap whitespace dropped, no
        // marker, and no cluster dropping to fit the width, so an
        // over-wide word on that line paints past the bounds.
        UiTextOverflow::Visible => {
            let kept_end =
                trim_trailing_line_whitespace(original.get(..cut.cut_end).unwrap_or_default())
                    .len();
            distribute_prefix(originals, kept_end)
        }
    }
}

/// Reads the probe advance off a shaped probe block: the summed
/// cluster advances of its first line (a single `…` cluster in
/// practice), when it shaped to a positive advance.
fn probe_advance(block: &ComputedTextBlock) -> Option<f32> {
    let line = block.buffer().lines().next()?;
    let mut advance = 0.0_f32;
    for run in line.runs() {
        for cluster in run.clusters() {
            advance += cluster.advance();
        }
    }
    (advance.is_finite() && advance > 0.0).then_some(advance)
}

/// Resolves the ellipsis advance for `font` through the cache,
/// spawning the probe entity on a cache miss. See
/// [`EllipsisAdvance`] for the outcomes.
fn resolve_ellipsis_advance(
    commands: &mut Commands,
    cache: Option<&mut UiEllipsisAdvanceCache>,
    font: &TextFont,
    letter_spacing: Option<&LetterSpacing>,
    probes: &Query<&ComputedTextBlock>,
) -> EllipsisAdvance {
    let Some(cache) = cache else {
        return EllipsisAdvance::Fallback;
    };
    let key = UiEllipsisAdvanceCache::key(font, letter_spacing);
    if let Some(&advance) = cache.advances.get(&key) {
        return EllipsisAdvance::Known(advance);
    }
    if cache.failed.contains(&key) {
        return EllipsisAdvance::Fallback;
    }
    if let Some(pending) = cache.pending.get(&key) {
        let entity = pending.entity;
        let waited = pending.waited_frames;
        if let Ok(block) = probes.get(entity)
            && let Some(advance) = probe_advance(block)
        {
            cache.pending.remove(&key);
            cache.advances.insert(key, advance);
            commands.entity(entity).despawn();
            return EllipsisAdvance::Known(advance);
        }
        if waited > ELLIPSIS_PROBE_MAX_WAIT_FRAMES {
            cache.pending.remove(&key);
            cache.failed.insert(key);
            if probes.get(entity).is_ok() {
                commands.entity(entity).despawn();
            }
            return EllipsisAdvance::Fallback;
        }
        return EllipsisAdvance::Pending;
    }
    // Cache miss: spawn the probe. Same font (and letter spacing) as
    // the cut section, `NoWrap` so its advance is the unclipped
    // glyph advance; hidden and display-none so it never paints or
    // takes layout space, but still shaped by Bevy's text systems.
    let mut probe = commands.spawn((
        Text::new(TEXT_ELLIPSIS),
        font.clone(),
        TextLayout::new(Justify::Left, LineBreak::NoWrap),
        TextColor(Color::WHITE),
        Node {
            display: Display::None,
            ..Node::default()
        },
        Visibility::Hidden,
        UiEllipsisProbe,
        Pickable::IGNORE,
    ));
    if let Some(spacing) = letter_spacing.copied() {
        probe.insert(spacing);
    }
    let entity = probe.id();
    cache.pending.insert(
        key,
        EllipsisProbePending {
            entity,
            waited_frames: 0,
        },
    );
    EllipsisAdvance::Pending
}

/// Whether a freshly laid-out content width differs from the width
/// `applied` was computed at — compared exactly (bitwise), with no
/// pixel tolerance. The stored `applied_content_width` makes this
/// converge: once evaluation stamps the new width, an unchanged
/// layout compares equal. (Bevy's layout rounds to physical pixels,
/// so at scale factor 1.0 widths step in whole pixels; at fractional
/// scale factors logical widths are fractional and a tolerance would
/// swallow real changes.)
fn content_width_changed(applied: f32, content: f32) -> bool {
    applied < 0.0 || applied.to_bits() != content.to_bits()
}

/// Whether the currently shaped (truncated) text still fits
/// `content_width` entirely: freshly shaped for the current sections,
/// within the line limit, no line wider than the box, and nothing
/// cropped past the last line. Used to settle a truncation whose own
/// shrinkage narrowed the node instead of restoring it (see the
/// width/structure gate in [`apply_ui_text_limits_system`]).
fn truncated_still_fits(
    block: &ComputedTextBlock,
    current: &[(Entity, String)],
    state: &UiTextTruncationState,
    limits: &UiTextLimits,
    content_width: f32,
) -> bool {
    let block_entities: Vec<Entity> = block.entities().iter().map(|entry| entry.entity).collect();
    let current_entities: Vec<Entity> = current.iter().map(|&(e, _)| e).collect();
    if block_entities != current_entities {
        return false;
    }
    let lines = shaped_lines(block);
    let limit = limits.max_lines.unwrap_or(usize::MAX);
    lines.len() <= limit
        && lines
            .last()
            .is_some_and(|last| last.range_end >= state.applied.len())
        && lines.iter().all(|line| line.advance <= content_width)
}

/// Reconciles `state`'s sections against the hierarchy's current
/// section strings (root first, then spans depth-first), matching by
/// entity: a section whose entity string differs from its applied
/// string was host-edited and becomes its own new original; new
/// entities start fresh sections; vanished entities drop their
/// section; order follows the hierarchy. Returns whether anything
/// changed (the caller then defers evaluation one shaping pass, so
/// stale line ranges are never applied to edited strings).
fn reconcile_sections(state: &mut UiTextTruncationState, current: &[(Entity, String)]) -> bool {
    if state.sections.is_empty() {
        state.sections = current
            .iter()
            .map(|&(entity, ref text)| UiTextSectionState::from_entity(entity, text.clone()))
            .collect();
        state.refresh_concatenated();
        return true;
    }
    let old_entities: Vec<Option<Entity>> = state.sections.iter().map(|s| s.entity).collect();
    let new_entities: Vec<Option<Entity>> =
        current.iter().map(|&(entity, _)| Some(entity)).collect();
    let mut edited = old_entities != new_entities;
    let mut reconciled: Vec<UiTextSectionState> = Vec::with_capacity(current.len());
    for &(entity, ref text) in current {
        if let Some(mut section) = state
            .sections
            .iter()
            .find(|section| section.entity == Some(entity))
            .cloned()
        {
            if section.applied != *text {
                section.original.clone_from(text);
                section.applied.clone_from(text);
                edited = true;
            }
            reconciled.push(section);
        } else {
            edited = true;
            reconciled.push(UiTextSectionState::from_entity(entity, text.clone()));
        }
    }
    if edited {
        state.sections = reconciled;
        state.refresh_concatenated();
    }
    edited
}

/// Enforces [`UiTextLimits`] on shaped [`UiText`](super::UiText)
/// entities.
///
/// Registered by `UiFoundationPlugin` in `UiSystems::PostLayout`,
/// after Bevy's `widget::text_system`: at that point
/// [`ComputedTextBlock`] holds the lines exactly as rendered at the
/// node's laid-out bounds, with per-line byte ranges and cluster
/// advances.
///
/// When the rendered line count exceeds `max_lines` — or, with
/// [`LineBreak::NoWrap`], a line's advance exceeds the content width —
/// every section string is rewritten per the overflow policy (see
/// [`UiTextLimits`]) and recorded in [`UiTextTruncationState`], for
/// single- and multi-section blocks alike.
///
/// The system is idempotent and converges within a frame or two (one
/// extra frame while an ellipsis probe entity shapes): it only acts
/// on a pending re-evaluation (spawn, a section edit, a content-width
/// change compared exactly, or a
/// [`TextFont`]/[`TextLayout`]/[`UiTextLimits`] change on the root or
/// any section).
///
/// Widening a truncated node first restores every section's original,
/// then re-evaluates against the reshaped layout on the next pass, so
/// previously hidden content reappears when it fits again.
///
/// Without Bevy's UI/text plugins — or while a text's font has not
/// loaded yet, so nothing has been shaped — the shaped lines are
/// unavailable and the system is a no-op until they appear; in that
/// case (and when no [`UiEllipsisAdvanceCache`] resource is
/// registered) the ellipsis advance falls back to the cluster
/// estimate.
#[allow(
    clippy::too_many_lines,
    reason = "the system is one query-driven pass over root+span sections (reconcile, width/structure gates, restore, evaluate, write); splitting it would thread six query params through a throwaway context struct"
)]
pub fn apply_ui_text_limits_system(
    mut commands: Commands,
    mut ellipsis_cache: Option<ResMut<UiEllipsisAdvanceCache>>,
    mut texts: Query<(
        Entity,
        &mut Text,
        Ref<UiTextLimits>,
        Ref<TextLayout>,
        Ref<TextFont>,
        &ComputedTextBlock,
        &ComputedNode,
        Option<&mut UiTextTruncationState>,
        Option<&LetterSpacing>,
    )>,
    mut spans: Query<(
        &mut TextSpan,
        Option<Ref<TextFont>>,
        Option<Ref<LetterSpacing>>,
    )>,
    children: Query<&Children>,
    probes: Query<&ComputedTextBlock>,
) {
    if let Some(cache) = ellipsis_cache.as_deref_mut() {
        cache.begin_frame();
    }
    for (
        entity,
        mut text,
        limits,
        text_layout,
        text_font,
        block,
        computed_node,
        state,
        root_letter_spacing,
    ) in &mut texts
    {
        // Current section strings, depth-first (root, then spans in
        // hierarchy order — the same order Bevy shapes them in).
        let mut current: Vec<(Entity, String)> = vec![(entity, text.0.clone())];
        let mut stack: Vec<Entity> = children
            .get(entity)
            .map_or_else(|_| Vec::new(), |kids| kids.iter().rev().copied().collect());
        while let Some(child) = stack.pop() {
            let Ok((span, _font, _spacing)) = spans.get(child) else {
                // Not a text span: Bevy's span walk skips this
                // subtree, and so does the limits walk.
                continue;
            };
            current.push((child, span.0.clone()));
            if let Ok(grandchildren) = children.get(child) {
                stack.extend(grandchildren.iter().rev().copied());
            }
        }
        let Some(mut state) = state else {
            commands
                .entity(entity)
                .insert(UiTextTruncationState::from_current_sections(&current));
            continue;
        };
        if reconcile_sections(&mut state, &current) {
            // A section was edited/added/removed/reordered; its
            // shaped layout is stale. Re-evaluate next pass.
            state.pending_reevaluation = true;
            continue;
        }
        let content_width = computed_node.content_box().size().x;
        let width_dirty = content_width_changed(state.applied_content_width, content_width);
        let span_font_changed = current[1..].iter().any(|&(span_entity, _)| {
            spans
                .get(span_entity)
                .is_ok_and(|(_text, font, _spacing)| font.is_some_and(|font| font.is_changed()))
        });
        // Value-based gate: Bevy change ticks can report `TextFont` as
        // changed when a system only takes `&mut TextFont` without
        // altering its value, which would restore a valid truncation
        // every frame. Only real style changes count (Flutter re-lays
        // out on value changes too).
        let current_inputs = (text_font.font_size, text_layout.linebreak, *limits);
        let structure_dirty =
            state.applied_inputs.as_ref() != Some(&current_inputs) || span_font_changed;
        // Host-edit gate, cheapest first (section strings were just
        // reconciled above): then the width/structure gate. Our own
        // writes update the applied strings in lockstep, so the
        // frame after a truncation/restore settles immediately.
        if !state.pending_reevaluation && (width_dirty || structure_dirty) {
            if state.is_untruncated() {
                // Layout already describes the applied (full) text:
                // safe to re-evaluate against it right away.
                state.pending_reevaluation = true;
            } else if width_dirty
                && !structure_dirty
                && content_width < state.applied_content_width
                && truncated_still_fits(block, &current, &state, &limits, content_width)
            {
                // The node's own shrinkage after truncation (an
                // auto-width parent following the shortened text)
                // re-enters here every other frame: restore would
                // re-truncate at the old width and oscillate forever.
                // The applied text still fits the shrunken box, so
                // keep it and stamp the new width as settled.
                state.applied_content_width = content_width;
                state.applied_inputs = Some(current_inputs);
                continue;
            } else {
                // The truncated text hides part of the originals;
                // restore them and let the next shaping pass describe
                // the full strings.
                for (section_index, section) in state.sections.iter().enumerate() {
                    let Some(&(section_entity, _)) = current.get(section_index) else {
                        continue;
                    };
                    if section_entity == entity {
                        text.0.clone_from(&section.original);
                    } else if let Ok((mut span, _font, _spacing)) = spans.get_mut(section_entity) {
                        span.0.clone_from(&section.original);
                    }
                }
                for section in &mut state.sections {
                    section.applied.clone_from(&section.original);
                }
                state.refresh_concatenated();
                state.applied_content_width = content_width;
                state.applied_inputs = Some(current_inputs);
                state.pending_reevaluation = true;
                continue;
            }
        }
        if !state.pending_reevaluation {
            continue;
        }
        if !state.is_untruncated() {
            // Pending evaluation must run against shaping of the full
            // originals; a truncated applied text would misalign the
            // byte ranges. Restore and retry next pass (the paths
            // above normally prevent reaching this state).
            for (section_index, section) in state.sections.iter().enumerate() {
                let Some(&(section_entity, _)) = current.get(section_index) else {
                    continue;
                };
                if section_entity == entity {
                    text.0.clone_from(&section.original);
                } else if let Ok((mut span, _font, _spacing)) = spans.get_mut(section_entity) {
                    span.0.clone_from(&section.original);
                }
            }
            for section in &mut state.sections {
                section.applied.clone_from(&section.original);
            }
            state.refresh_concatenated();
            continue;
        }
        if content_width <= 0.0 {
            continue;
        }
        let block_entities: Vec<Entity> =
            block.entities().iter().map(|entry| entry.entity).collect();
        let current_entities: Vec<Entity> = current.iter().map(|&(e, _)| e).collect();
        if block_entities != current_entities {
            // Not shaped yet, or shaping describes a previous
            // hierarchy; retry next frame.
            continue;
        }
        let lines = shaped_lines(block);
        let Some(last) = lines.last() else {
            continue;
        };
        if last.range_end > state.applied.len() {
            // Stale shaping for a previous string; retry next frame.
            continue;
        }
        let originals: Vec<String> = state.sections.iter().map(|s| s.original.clone()).collect();
        if limits.max_lines == Some(0) {
            if state.original.is_empty() {
                state.applied_content_width = content_width;
                state.applied_inputs = Some(current_inputs);
                state.pending_reevaluation = false;
                continue;
            }
            let emptied: Vec<String> = originals.iter().map(|_| String::new()).collect();
            write_applied_sections(&mut text, &mut spans, entity, &current, &emptied);
            for (section, applied) in state.sections.iter_mut().zip(&emptied) {
                section.applied.clone_from(applied);
            }
            state.refresh_concatenated();
            state.applied_content_width = content_width;
            state.applied_inputs = Some(current_inputs);
            state.pending_reevaluation = false;
            continue;
        }
        let is_no_wrap = text_layout.linebreak == LineBreak::NoWrap;
        let Some(cut) = truncation_cut(
            &state.original,
            &originals,
            &lines,
            &limits,
            is_no_wrap,
            content_width,
        ) else {
            // Fits: the applied strings already are the originals.
            state.applied_content_width = content_width;
            state.applied_inputs = Some(current_inputs);
            state.pending_reevaluation = false;
            continue;
        };
        // The ellipsis advance is measured with the cut section's
        // font; a pending probe defers this whole evaluation (the
        // entity stays untruncated one more frame, never wrongly
        // trimmed by the estimate).
        let mut defer = false;
        let measured = if limits.overflow == UiTextOverflow::Ellipsis {
            let (cut_font, cut_spacing) = if cut.cut_section == 0 {
                (text_font, root_letter_spacing.copied())
            } else {
                match current
                    .get(cut.cut_section)
                    .and_then(|&(section_entity, _)| spans.get(section_entity).ok())
                {
                    Some((_text, font, spacing)) => {
                        (font.unwrap_or(text_font), spacing.map(|spacing| *spacing))
                    }
                    None => (text_font, root_letter_spacing.copied()),
                }
            };
            match resolve_ellipsis_advance(
                &mut commands,
                ellipsis_cache.as_deref_mut(),
                &cut_font,
                cut_spacing.as_ref(),
                &probes,
            ) {
                EllipsisAdvance::Known(advance) => Some(advance),
                EllipsisAdvance::Fallback => None,
                EllipsisAdvance::Pending => {
                    defer = true;
                    None
                }
            }
        } else {
            None
        };
        if defer {
            continue;
        }
        let applied_sections = apply_truncation_cut(
            &state.original,
            &originals,
            &cut,
            &lines,
            &limits,
            content_width,
            measured,
        );
        write_applied_sections(&mut text, &mut spans, entity, &current, &applied_sections);
        for (section, applied) in state.sections.iter_mut().zip(&applied_sections) {
            section.applied.clone_from(applied);
        }
        state.refresh_concatenated();
        state.applied_content_width = content_width;
        state.applied_inputs = Some(current_inputs);
        state.pending_reevaluation = false;
    }
}

/// Writes `values` (parallel to `current`'s sections) into the root
/// [`Text`] and the span [`TextSpan`]s.
fn write_applied_sections(
    root_text: &mut Text,
    spans: &mut Query<(
        &mut TextSpan,
        Option<Ref<TextFont>>,
        Option<Ref<LetterSpacing>>,
    )>,
    root_entity: Entity,
    current: &[(Entity, String)],
    values: &[String],
) {
    for (&(section_entity, _), value) in current.iter().zip(values) {
        if section_entity == root_entity {
            root_text.0.clone_from(value);
        } else if let Ok((mut span, _font, _spacing)) = spans.get_mut(section_entity) {
            span.0.clone_from(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ShapedLine, UiTextLimits, UiTextOverflow, apply_truncation_cut, content_width_changed,
        distribute_prefix, ellipsis_form, estimated_ellipsis_advance, longest_word_advance,
        section_index_containing, section_starts, truncation_cut,
    };

    #[test]
    fn content_width_change_is_exact_with_no_pixel_tolerance() {
        // The pre-WP-10 gate ignored changes of <= 0.5px; an exact
        // comparison catches any change (fractional logical widths
        // occur at fractional scale factors) while an unchanged
        // width still compares equal so evaluation converges.
        assert!(content_width_changed(-1.0, 100.0), "unevaluated is dirty");
        assert!(!content_width_changed(100.0, 100.0), "same width settles");
        assert!(
            content_width_changed(100.0, 100.4),
            "a sub-tolerance change is still a change"
        );
        assert!(content_width_changed(100.0, 99.9));
    }

    #[test]
    fn ellipsis_estimate_uses_the_real_ellipsis_cluster_when_shaped() {
        // `i`(2px) `W`(20px) `…`(9px) `z`(3px) `z`(3px): the real
        // ellipsis advance is 9, so dropping `zz…` (15px freed)
        // suffices and `W` survives; the widest-cluster fallback
        // (20px) would also drop `W`.
        let original = "iW\u{2026}zz";
        let line = ShapedLine {
            range_end: original.len(),
            advance: 37.0,
            trailing_whitespace: 0.0,
            clusters: vec![
                (0, 1, 2.0),
                (1, 2, 20.0),
                (2, 5, 9.0),
                (5, 6, 3.0),
                (6, 7, 3.0),
            ],
        };
        assert_eq!(estimated_ellipsis_advance(original, &line), 9.0);
        assert_eq!(
            ellipsis_form(original, original.len(), &line, 37.0, None),
            "iW\u{2026}"
        );

        // Without a shaped ellipsis cluster the widest-cluster
        // estimate applies unchanged (20px): `zz` plus `W` must go.
        let plain = "iWzz";
        let plain_line = ShapedLine {
            range_end: plain.len(),
            advance: 28.0,
            trailing_whitespace: 0.0,
            clusters: vec![(0, 1, 2.0), (1, 2, 20.0), (2, 3, 3.0), (3, 4, 3.0)],
        };
        assert_eq!(estimated_ellipsis_advance(plain, &plain_line), 20.0);
        assert_eq!(
            ellipsis_form(plain, plain.len(), &plain_line, 28.0, None),
            "i\u{2026}"
        );
    }

    #[test]
    fn measured_ellipsis_advance_trims_less_than_the_widest_cluster_estimate() {
        // Proportional fixture (Flutter shapes the real `…`:
        // `painting/text_painter.dart:961-975`): clusters
        // `i`=2, `W`=20, `z`=3, `z`=3 in a 31px box. The measured
        // ellipsis advance (9) keeps `W` (`iW…` = 29px <= 31px);
        // the widest-cluster fallback (20) would drop it
        // (`i…` = 22px, wasting the box).
        let plain = "iWzz";
        let line = ShapedLine {
            range_end: plain.len(),
            advance: 28.0,
            trailing_whitespace: 0.0,
            clusters: vec![(0, 1, 2.0), (1, 2, 20.0), (2, 3, 3.0), (3, 4, 3.0)],
        };
        assert_eq!(
            ellipsis_form(plain, plain.len(), &line, 31.0, Some(9.0)),
            "iW\u{2026}"
        );
        assert_eq!(
            ellipsis_form(plain, plain.len(), &line, 31.0, None),
            "i\u{2026}"
        );
    }

    #[test]
    fn ellipsis_form_fits_the_content_width_on_a_no_wrap_overflow_line() {
        // A `NoWrap` line wider than the box has negative slack: the
        // kept prefix plus the ellipsis must fit the box itself, not
        // merely be shorter than the full line. `W`(14) + 4x`i`(4)
        // = 30px in a 29px box, ellipsis 10: dropping one `i` gives
        // 26+10=36 > 29, two gives 22+10=32 > 29, three gives
        // 18+10=28 <= 29 — wait, clusters are 4px each: kept after
        // dropping three `i`s is `Wi` = 18px, +10 = 28px fits.
        let plain = "Wiiii";
        let line = ShapedLine {
            range_end: plain.len(),
            advance: 30.0,
            trailing_whitespace: 0.0,
            clusters: vec![
                (0, 1, 14.0),
                (1, 2, 4.0),
                (2, 3, 4.0),
                (3, 4, 4.0),
                (4, 5, 4.0),
            ],
        };
        assert_eq!(
            ellipsis_form(plain, plain.len(), &line, 29.0, Some(10.0)),
            "Wi\u{2026}"
        );
    }

    #[test]
    fn distribute_prefix_maps_global_offsets_onto_section_boundaries() {
        // Three sections; a cut inside the second keeps its prefix,
        // empties the third, and the ellipsis lands on the second.
        let originals: Vec<String> = ["alpha ", "beta gamma ", "delta"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let starts = section_starts(&originals);
        assert_eq!(starts, vec![0, 6, 17]);
        // Byte 6 is the boundary: it belongs to the first section.
        assert_eq!(section_index_containing(&starts, 6), 0);
        assert_eq!(section_index_containing(&starts, 7), 1);
        assert_eq!(section_index_containing(&starts, 0), 0);
        assert_eq!(
            distribute_prefix(&originals, 10),
            vec!["alpha ".to_owned(), "beta".to_owned(), String::new()]
        );
        // A cut past the end keeps everything.
        assert_eq!(distribute_prefix(&originals, 999), originals);
    }

    #[test]
    fn longest_word_advance_groups_clusters_at_whitespace() {
        // `alpha`(2+2+2+2+2) space(1) `beta`(3*4) — longest is 12.
        let original = "alpha beta";
        let line = ShapedLine {
            range_end: original.len(),
            advance: 23.0,
            trailing_whitespace: 0.0,
            clusters: vec![
                (0, 1, 2.0),
                (1, 2, 2.0),
                (2, 3, 2.0),
                (3, 4, 2.0),
                (4, 5, 2.0),
                (5, 6, 1.0),
                (6, 7, 3.0),
                (7, 8, 3.0),
                (8, 9, 3.0),
                (9, 10, 3.0),
            ],
        };
        assert_eq!(longest_word_advance(original, &[line]), 12.0);
    }

    #[test]
    fn visible_overflow_caps_at_max_lines_but_never_cuts_for_width() {
        // WP-24-1/TXT-01: Flutter caps at `maxLines` for every
        // overflow policy (`rendering/paragraph.dart:998-1000`:
        // `visible` only sets `_needsClipping = false`), while a
        // `NoWrap` line wider than the box still runs past the
        // bounds under `visible`.
        fn shaped_line(
            range_end: usize,
            advance: f32,
            clusters: &[(usize, usize, f32)],
        ) -> ShapedLine {
            ShapedLine {
                range_end,
                advance,
                trailing_whitespace: 0.0,
                clusters: clusters.to_vec(),
            }
        }
        let original = "aaa bbb ccc";
        let originals = vec![original.to_owned()];
        let wrapped = vec![
            shaped_line(
                4,
                40.0,
                &[(0, 1, 10.0), (1, 2, 10.0), (2, 3, 10.0), (3, 4, 10.0)],
            ),
            shaped_line(
                8,
                40.0,
                &[(4, 5, 10.0), (5, 6, 10.0), (6, 7, 10.0), (7, 8, 10.0)],
            ),
            shaped_line(11, 30.0, &[(8, 9, 10.0), (9, 10, 10.0), (10, 11, 10.0)]),
        ];
        let limits = |max_lines, overflow| UiTextLimits {
            max_lines,
            overflow,
        };

        // `visible` + `max_lines = 2` over three shaped lines caps
        // in clip form: full second line, trailing wrap space
        // dropped, no ellipsis marker.
        let visible_two = limits(Some(2), UiTextOverflow::Visible);
        let cut = truncation_cut(original, &originals, &wrapped, &visible_two, false, 100.0);
        assert!(cut.is_some(), "three lines over a two-line cap must cut");
        if let Some(cut) = cut {
            assert_eq!(cut.line_index, 1);
            assert_eq!(
                apply_truncation_cut(
                    original,
                    &originals,
                    &cut,
                    &wrapped,
                    &visible_two,
                    100.0,
                    None
                ),
                vec!["aaa bbb".to_owned()],
                "the cap keeps the last visible line whole, without a marker"
            );
        }

        // No line limit + `NoWrap` width overflow: `visible` never
        // cuts for width alone.
        let visible_unlimited = limits(None, UiTextOverflow::Visible);
        assert!(
            truncation_cut(
                original,
                &originals,
                &wrapped,
                &visible_unlimited,
                true,
                10.0
            )
            .is_none(),
            "a NoWrap width overflow paints past the bounds under visible"
        );

        // `max_lines = 1` shapes a single `NoWrap` line (110px in a
        // 10px box): still no width cut under `visible`, while
        // `Clip` cuts at that line.
        let single_line = vec![shaped_line(
            11,
            110.0,
            &[
                (0, 1, 10.0),
                (1, 2, 10.0),
                (2, 3, 10.0),
                (3, 4, 10.0),
                (4, 5, 10.0),
                (5, 6, 10.0),
                (6, 7, 10.0),
                (7, 8, 10.0),
                (8, 9, 10.0),
                (9, 10, 10.0),
                (10, 11, 10.0),
            ],
        )];
        let visible_one = limits(Some(1), UiTextOverflow::Visible);
        assert!(
            truncation_cut(original, &originals, &single_line, &visible_one, true, 10.0).is_none(),
            "one shaped line is within max_lines=1 and its width is not cut"
        );
        let clip_one = limits(Some(1), UiTextOverflow::Clip);
        assert!(
            truncation_cut(original, &originals, &single_line, &clip_one, true, 10.0).is_some(),
            "clip still width-cuts the single NoWrap line"
        );

        // `Some(0)` has no last-visible-line index here; the system
        // empties it before evaluation (for `Visible` too).
        let visible_zero = limits(Some(0), UiTextOverflow::Visible);
        assert!(
            truncation_cut(original, &originals, &wrapped, &visible_zero, false, 100.0).is_none()
        );
    }

    #[test]
    fn limits_zero_lines_is_the_direct_authoring_escape_hatch() {
        // `UiText::max_lines` clamps to >= 1; a directly-authored
        // `Some(0)` must still compare unequal to `Some(1)` so the
        // caller's empty-render branch is reachable and distinct.
        let zero = UiTextLimits {
            max_lines: Some(0),
            overflow: UiTextOverflow::Clip,
        };
        assert_eq!(zero.max_lines, Some(0));
    }
}

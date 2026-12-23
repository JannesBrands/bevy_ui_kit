//! `CupertinoSheet` runtime state, stack bookkeeping, and geometry.
//!
//! Holds the presentation/drag state machine, the bottom-to-top sheet
//! stack, the dismiss events and markers, and the constants ported from
//! Flutter's `cupertino/sheet.dart`.

use crate::u32_to_f32;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::resource::Resource;
use bevy_ui_foundation::motion::ReducedMotionStyle;
use bevy_ui_foundation::numeric::{VelocitySmoother, fraction_or};
use bevy_ui_foundation::{EasingCurve, TimedCurve};

// Sheets
// ---------------------------------------------------------------------------

/// Top gap of an open sheet as a ratio of the screen height.
pub const SHEET_TOP_GAP_RATIO: f32 = 0.08;

/// Top corner radius of a sheet.
pub const SHEET_CORNER_RADIUS_DP: f32 = 12.0;

/// Minimum downward fling velocity (screen heights per second) that dismisses
/// a dragged sheet.
pub const SHEET_MIN_FLING_VELOCITY: f32 = 2.0;

/// Duration of the settle animation after a drag ends.
pub const SHEET_DROPPED_DRAG_DURATION_MS: u32 = 300;

/// Duration of the sheet route transition (`CupertinoSheetRoute` 500 ms,
/// `cupertino/sheet.dart`), with `fastEaseInToSlowEaseOut` primary and the
/// flipped curve in reverse.
pub const SHEET_ROUTE_DURATION_MS: u32 = 500;

/// Top gap of a sheet stretched upward by a drag (0.072 of screen height;
/// the resting gap is [`SHEET_TOP_GAP_RATIO`] 0.08).
pub const SHEET_STRETCHED_TOP_GAP_RATIO: f32 = 0.072;

/// Duration of the stretch-back animation when an upward-stretched drag ends.
pub const SHEET_STRETCH_BACK_DURATION_MS: u32 = 180;

/// Scale a covered sheet shrinks to under the next sheet
/// (`1.0 - _kSheetScaleFactor`, `cupertino/sheet.dart`).
pub const SHEET_COVERED_SCALE: f32 = 0.9165;

/// Dim opacity painted over a covered sheet (`_kOpacityTween` 0 -> 0.10).
pub const SHEET_COVERED_DIM_OPACITY: f32 = 0.10;

/// Downward shift of a covered *page* as a fraction of its height
/// (`_kTopDownTween` `(0, 0.07)`, `cupertino/sheet.dart:64-67`): the
/// delegated transition for a non-sheet page a sheet covers.
pub const SHEET_COVERED_TOP_OFFSET: f32 = 0.07;

/// Upward shift of a covered *sheet* as a fraction of its height.
///
/// `_kMidUpTween` `(0, -0.005)` (`cupertino/sheet.dart:57-62`): the
/// secondary transition of a sheet-on-sheet stack — the covered sheet
/// moves slightly *up*, opposite to the covered-page direction.
pub const SHEET_COVERED_MID_UP_OFFSET: f32 = -0.005;

/// Resting upward offset of a sheet that covers another sheet.
///
/// As a fraction of its height: `_kBottomUpTweenWhenCoveringOtherSheet`
/// ends at `(0, -0.02)` (`cupertino/sheet.dart:52-55`) — the covering
/// sheet stops 2 % of its height above its plain resting position,
/// because the sheet below was lowered slightly.
pub const SHEET_COVERING_RESTING_OFFSET: f32 = -0.02;

/// Dim colour painted over a covered page in light appearance
/// (`0xFF000000`, `cupertino/sheet.dart:340`).
pub const SHEET_COVERED_DIM_COLOR_LIGHT: Color = Color::srgb_u8(0x00, 0x00, 0x00);

/// Dim colour painted over a covered page in dark appearance
/// (`0xFFc8c8c8`, `cupertino/sheet.dart:339`): the overlay is light
/// grey against dark content instead of black.
pub const SHEET_COVERED_DIM_COLOR_DARK: Color = Color::srgb_u8(0xC8, 0xC8, 0xC8);

/// How a sheet came to be covered, selecting Flutter's two distinct
/// covered transitions (`cupertino/sheet.dart:312-353,395-420`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoSheetCoverKind {
    /// Covered by another sheet in the sheet stack: the covered
    /// sheet nudges up (`_kMidUpTween`, −0.005) under the
    /// `linearToEaseOut` secondary curve. This is the automatic
    /// stack auto-link's kind (the default).
    #[default]
    SheetOnSheet,
    /// A (non-sheet) page covered by a sheet, driven manually via
    /// [`CupertinoSheetState::set_covered_progress`]: the delegated
    /// transition slides it down (`_kTopDownTween`, +0.07) and dims
    /// it with the brightness-dependent overlay colour.
    CoveredPage,
}

impl CupertinoSheetCoverKind {
    /// Every kind in stable declaration order.
    pub const ALL: [Self; 2] = [Self::SheetOnSheet, Self::CoveredPage];

    /// Returns `true` for [`Self::SheetOnSheet`].
    #[must_use]
    pub const fn is_sheet_on_sheet(self) -> bool {
        matches!(self, Self::SheetOnSheet)
    }
}

/// Whether a sheet drag should take over from a linked scroll view.
///
/// Flutter hands the drag to the sheet only once the scrollable is
/// back at its start (offset `0`); while content is scrolled away
/// the scroll view keeps the gesture (`cupertino/sheet.dart:1160-1264`
/// scrollable drag routing).
#[must_use]
pub const fn sheet_should_drag_sheet(scroll_offset_y: f32) -> bool {
    scroll_offset_y.is_finite() && scroll_offset_y <= 0.0
}

/// Resting translation while a sheet covers another sheet in the stack.
///
/// Percent of the covering sheet's own height, on top of the plain
/// presentation translation: `−2 %` scaled by the covering sheet's
/// own progress (`_kBottomUpTweenWhenCoveringOtherSheet`
/// `(0, 1) → (0, −0.02)`), `0` when it covers nothing.
#[must_use]
pub fn sheet_covering_resting_offset_percent(progress: f32, covers_sheet: bool) -> f32 {
    if covers_sheet && progress.is_finite() {
        SHEET_COVERING_RESTING_OFFSET * 100.0 * progress.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Remaining presentation above which a slow drag snaps back open.
pub const SHEET_DISMISS_THRESHOLD: f32 = 0.52;

/// Width of the optional drag handle.
pub const SHEET_DRAG_HANDLE_WIDTH_DP: f32 = 36.0;

/// Height of the optional drag handle.
pub const SHEET_DRAG_HANDLE_HEIGHT_DP: f32 = 5.0;

/// Padding above the drag handle (`dragHandleTopPadding`, 5 dp,
/// `cupertino/sheet.dart:705`).
pub const SHEET_DRAG_HANDLE_TOP_PADDING_DP: f32 = 5.0;

/// Padding between the drag handle and the sheet content below it
/// (`dragHandlePadding`, 15 dp, `cupertino/sheet.dart:708,715`).
pub const SHEET_DRAG_HANDLE_CONTENT_PADDING_DP: f32 = 15.0;

/// Maximum opacity of the sheet scrim.
pub const SHEET_SCRIM_ALPHA: f32 = 0.2;

/// Font size of a sheet content row in logical pixels.
///
/// No named `CupertinoTextThemeData` style carries the sheet row size
/// (the closest named styles are `tab_label` at 10 pt and `picker` at
/// 21 pt), so the sheet's 13 pt row size is named here instead of
/// appearing as a magic number at the spawn site. The sheet *title*
/// instead binds the theme `text` style size (17 pt default) at spawn.
pub const SHEET_ROW_FONT_SIZE_DP: f32 = 13.0;

/// Vertical gap between the sheet title and the first row, in logical
/// pixels (Flutter separates title from content by 4 dp).
pub const SHEET_TITLE_TO_ROW_SPACING_DP: f32 = 4.0;

/// Reason a sheet was dismissed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoSheetDismissReason {
    /// Escape key.
    Escape,
    /// Tap on the scrim.
    Scrim,
    /// Downward drag past the threshold or with enough velocity.
    Drag,
    /// Host code dismissed the sheet.
    #[default]
    Programmatic,
}

/// Emitted when a sheet's dismiss animation settles at zero progress.
///
/// Contract: dismissing (scrim tap, Escape, drag past the threshold, or
/// [`CupertinoSheetState::dismiss`]) only *starts* the exit. During it
/// the sheet body and scrim are non-pickable and the modal tab group is
/// dropped.
///
/// This event fires from the sheet step system exactly once when the
/// detent settles at `0`, carrying the reason the exit started with.
/// Re-presenting mid-exit cancels the pending event. The sheet is never
/// auto-despawned.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoSheetDismissed {
    /// The sheet body entity.
    pub entity: Entity,
    /// Why the sheet was dismissed.
    pub reason: CupertinoSheetDismissReason,
}

/// Bottom-to-top stack of the sheet bodies presented in this world.
///
/// `CupertinoContainmentPlugin` owns one instance (the root-navigator
/// analogue): every frame the sheet step system reconciles it with the
/// sheets that are presenting or still animating out, appending newly
/// presented sheets on top and dropping dismissed/despawned ones. A
/// sheet's automatic [`CupertinoSheetState::covered_progress`] is its
/// immediate neighbour's presentation progress, so presenting a sheet
/// covers the one below in lock-step and dismissing it uncovers that
/// sheet in reverse. Hosts may inspect (or reorder) [`Self::sheets`];
/// reconciliation preserves the position of sheets that stay presented.
///
/// Newcomers are ordered by insertion sequence, not entity index: each
/// sheet first seen by a reconcile is assigned the next value of a
/// monotonic counter (the private `next_sequence` counter), in the order
/// the active sheets are presented to that reconcile. Newcomers are
/// appended in sequence order.
///
/// A pre-spawned sheet presented later therefore covers sheets presented
/// earlier even when its entity index is lower (entity indices are reused
/// and say nothing about presentation order). Retained sheets keep their
/// stack position (and sequence) until they drop out, at which point their
/// sequence is forgotten.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct CupertinoSheetStack {
    /// Sheet body entities ordered bottom to top; the last entry is the
    /// topmost (covering) sheet.
    pub sheets: Vec<Entity>,
    /// Next insertion sequence to assign to a newcomer; only ever
    /// increases (per stack instance, across reconciles).
    next_sequence: u64,
    /// Insertion sequence assigned to each currently stacked newcomer
    /// that entered through reconciliation, in assignment order.
    sequences: Vec<(Entity, u64)>,
}

impl CupertinoSheetStack {
    /// Returns the topmost sheet body, if any sheet is stacked.
    #[must_use]
    pub const fn top(&self) -> Option<Entity> {
        self.sheets.as_slice().last().copied()
    }

    /// Returns the insertion sequence assigned to `sheet`, if it entered
    /// the stack through reconciliation and has not dropped out since.
    #[must_use]
    pub fn sequence_of(&self, sheet: Entity) -> Option<u64> {
        self.sequences
            .iter()
            .find(|(entity, _)| *entity == sheet)
            .map(|(_, sequence)| *sequence)
    }

    /// Assigns the next insertion sequence to a newcomer `sheet` and
    /// remembers it until [`Self::forget_inactive`] drops the sheet.
    pub(super) fn assign_sequence(&mut self, sheet: Entity) -> u64 {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.wrapping_add(1);
        self.sequences.push((sheet, sequence));
        sequence
    }

    /// Forgets the sequences of sheets that are no longer active.
    pub(super) fn forget_inactive(&mut self, active: &[Entity]) {
        self.sequences.retain(|(entity, _)| active.contains(entity));
    }
}

/// Runtime state of a spawned `CupertinoSheet`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity sheet state; flags track independent presentation and drag phases"
)]
pub struct CupertinoSheetState {
    /// Whether the sheet is logically presented.
    pub presented: bool,
    /// Whether a drag is currently in progress.
    pub dragging: bool,
    /// Downward drag distance as a fraction of the sheet height (`0.0..=1.0`).
    pub drag_offset: f32,
    /// Presentation detent animation (`0.0` dismissed, `1.0` fully presented).
    pub detent: TimedCurve,
    /// Top gap as a ratio of the screen height.
    pub top_gap_ratio: f32,
    /// Whether drag-to-dismiss is enabled.
    pub enable_drag: bool,
    /// Whether tapping the barrier dismisses (Flutter sheet routes default
    /// to `barrierDismissible: false` with a transparent barrier).
    pub barrier_dismissible: bool,
    /// Barrier colour at full presentation (transparent by default).
    pub barrier_color: Color,
    /// Upward stretch applied by a drag past fully presented (`0.0..=1.0`
    /// of the 0.08 -> 0.072 top-gap range).
    pub stretch: f32,
    /// Stretch-back animation (180 ms `easeOut` when a stretched drag ends).
    pub stretch_detent: TimedCurve,
    /// How far a later sheet covers this one (`0.0` uncovered).
    ///
    /// Driven automatically by the covered-page auto-link: while this
    /// sheet sits below another in [`CupertinoSheetStack`], the step
    /// system mirrors the covering sheet's presentation progress here
    /// (and `0.0` for the topmost sheet), so the scale/dim/offset from
    /// [`Self::covered_scale`] follow the covering transition.
    ///
    /// A sheet driven through [`Self::set_covered_progress`] instead is
    /// exempt from the auto-link until
    /// [`Self::clear_covered_progress_override`] is called.
    pub covered_progress: f32,
    /// Whether [`Self::covered_progress`] is manually driven via
    /// [`Self::set_covered_progress`]; the auto-link skips such sheets.
    pub covered_progress_manual: bool,
    /// Which covered transition applies (sheet-on-sheet mid-up vs.
    /// delegated covered-page top-down); the manual setter selects
    /// [`CupertinoSheetCoverKind::CoveredPage`], the stack auto-link
    /// selects [`CupertinoSheetCoverKind::SheetOnSheet`].
    pub covered_kind: CupertinoSheetCoverKind,
    /// Optional linked scroll-view entity whose offset gates sheet
    /// drags: while its content is scrolled away from the start the
    /// scroll view keeps the drag, and the sheet drag takes over at
    /// offset `0` (Flutter's scrollable drag routing,
    /// `cupertino/sheet.dart:1160-1264`). `None` (the default) keeps
    /// the plain sheet drag.
    pub scroll_entity: Option<Entity>,
    /// Dismiss reason recorded when the current exit started; the
    /// step system emits [`CupertinoSheetDismissed`] with it once the
    /// detent settles at `0` and clears it. Re-presenting clears it
    /// without an event.
    pub(super) pending_dismiss_reason: Option<CupertinoSheetDismissReason>,
}

impl CupertinoSheetState {
    /// Creates a sheet state with the default top gap.
    #[must_use]
    pub fn new(presented: bool) -> Self {
        Self::with_top_gap(presented, SHEET_TOP_GAP_RATIO)
    }

    /// Creates a sheet state with an explicit top gap.
    #[must_use]
    pub fn with_top_gap(presented: bool, top_gap_ratio: f32) -> Self {
        let value = if presented { 1.0 } else { 0.0 };
        Self {
            presented,
            dragging: false,
            drag_offset: 0.0,
            detent: TimedCurve::new(value, value, 0.0, EasingCurve::EaseOut),
            top_gap_ratio: top_gap_ratio.clamp(0.0, 0.9),
            enable_drag: true,
            barrier_dismissible: false,
            barrier_color: Color::NONE,
            stretch: 0.0,
            stretch_detent: TimedCurve::settled_at(0.0),
            covered_progress: 0.0,
            covered_progress_manual: false,
            covered_kind: CupertinoSheetCoverKind::SheetOnSheet,
            scroll_entity: None,
            pending_dismiss_reason: None,
        }
    }

    /// Creates a sheet state that animates its entry over the 500 ms sheet
    /// route (`fastEaseInToSlowEaseOut`) when presented; a dismissed sheet
    /// starts settled off-screen. Used by `CupertinoSheet::spawn`.
    #[must_use]
    pub fn presenting_animated(presented: bool, top_gap_ratio: f32) -> Self {
        let mut state = Self::with_top_gap(false, top_gap_ratio);
        if presented {
            state.presented = true;
            state.detent = TimedCurve::new(
                0.0,
                1.0,
                u32_to_f32(SHEET_ROUTE_DURATION_MS) / 1000.0,
                EasingCurve::FastEaseInToSlowEaseOut,
            );
        }
        state
    }

    /// Effective top gap including any upward drag stretch.
    #[must_use]
    pub const fn effective_top_gap_ratio(&self) -> f32 {
        let stretch_range = SHEET_STRETCHED_TOP_GAP_RATIO - SHEET_TOP_GAP_RATIO;
        stretch_range
            .mul_add(self.stretch, self.top_gap_ratio)
            .clamp(0.0, 0.9)
    }

    /// Sets how far a later sheet covers this one (`0.0..=1.0`) and marks
    /// the coverage manually driven: the covered-page auto-link leaves
    /// the value untouched until [`Self::clear_covered_progress_override`]
    /// hands control back to it. Use this for standalone sheets covered
    /// by a non-sheet page; stacked sheets normally need no manual link.
    /// (Direct `covered_progress` field writes do not set the manual
    /// flag and are overwritten by the auto-link on the next step.)
    pub const fn set_covered_progress(&mut self, covered_progress: f32) {
        self.covered_progress_manual = true;
        // A host-driven covered sheet stands in for Flutter's
        // delegated transition of a page covered by a sheet
        // (`_kTopDownTween` + brightness dim), as opposed to the
        // stack auto-link's sheet-on-sheet mid-up transition.
        self.covered_kind = CupertinoSheetCoverKind::CoveredPage;
        self.drive_covered_progress(covered_progress);
    }

    /// Hands coverage back to the covered-page auto-link after a manual
    /// [`Self::set_covered_progress`]. The current value is kept until
    /// the next sheet step recomputes it from the stack.
    pub const fn clear_covered_progress_override(&mut self) {
        self.covered_progress_manual = false;
    }

    /// Writes covered progress without marking the sheet manually driven.
    pub(super) const fn drive_covered_progress(&mut self, covered_progress: f32) {
        self.covered_progress = fraction_or(covered_progress, 0.0);
    }

    /// Covered progress shaped by Flutter's secondary curve
    /// (`Curves.linearToEaseOut`, `Cubic(0.35, 0.91, 0.33, 0.97)`,
    /// `cupertino/sheet.dart:446-450,484`): every covered tween
    /// (scale, dim, offset, corner radius) follows this shaped value,
    /// not the raw covering progress.
    #[must_use]
    pub fn covered_progress_shaped(&self) -> f32 {
        EasingCurve::LinearToEaseOut.ease(self.covered_progress.clamp(0.0, 1.0))
    }

    /// Scale applied while covered by a later sheet (1.0 -> 0.9165),
    /// following the shaped covered progress.
    #[must_use]
    pub fn covered_scale(&self) -> f32 {
        (SHEET_COVERED_SCALE - 1.0).mul_add(self.covered_progress_shaped(), 1.0)
    }

    /// Dim opacity painted over this sheet while covered (0 -> 0.10),
    /// following the shaped covered progress.
    ///
    /// The sheet step system paints exactly this alpha onto the sheet's
    /// [`CupertinoSheetCoveredDim`] overlay each frame, over the colour
    /// from [`Self::covered_dim_color`].
    ///
    /// A sheet covered by another sheet (`SheetOnSheet`) paints no dim at
    /// all: Flutter's sheet-on-sheet secondary transition
    /// (`_delegatedCoverSheetSecondaryTransition`,
    /// `cupertino/sheet.dart:395-423`) has no opacity tween, unlike the
    /// delegated covered-page transition (`sheet.dart:327-336`).
    #[must_use]
    pub fn covered_dim_opacity(&self) -> f32 {
        match self.covered_kind {
            CupertinoSheetCoverKind::SheetOnSheet => 0.0,
            CupertinoSheetCoverKind::CoveredPage => {
                SHEET_COVERED_DIM_OPACITY * self.covered_progress_shaped()
            }
        }
    }

    /// Top-pivot compensation for the covered scale, in percent of the
    /// sheet's own height.
    ///
    /// Flutter scales a covered sheet about its top-centre
    /// (`Alignment.topCenter` in both delegated transitions,
    /// `cupertino/sheet.dart:356-358,412-414`).
    ///
    /// Bevy's `UiTransform` has no origin field and scales about the
    /// node's centre, so the step system shifts the translation by
    /// `-(1 - scale) * 50` percent of the height to move the pivot from
    /// the centre to the top edge (the horizontal centre pivot already
    /// matches `topCenter`).
    #[must_use]
    pub fn covered_top_pivot_offset_percent(&self) -> f32 {
        (self.covered_scale() - 1.0) * 50.0
    }

    /// Dim overlay colour for the current cover kind and appearance:
    /// a covered page dims with black in light appearance and
    /// `0xFFc8c8c8` in dark appearance
    /// (`cupertino/sheet.dart:339-340`); a covered sheet-on-sheet
    /// paints no dim (see [`Self::covered_dim_opacity`]), so the
    /// returned black is never visible at its zero opacity.
    #[must_use]
    pub const fn covered_dim_color(&self, dark: bool) -> Color {
        match self.covered_kind {
            CupertinoSheetCoverKind::CoveredPage if dark => SHEET_COVERED_DIM_COLOR_DARK,
            _ => SHEET_COVERED_DIM_COLOR_LIGHT,
        }
    }

    /// Shift (percent of height) applied while covered, by source:
    /// −0.5 % (up) for sheet-on-sheet coverage (`_kMidUpTween`),
    /// +7 % (down) for a covered page (`_kTopDownTween`), each
    /// following the shaped covered progress.
    #[must_use]
    pub fn covered_offset_percent(&self) -> f32 {
        let end = match self.covered_kind {
            CupertinoSheetCoverKind::SheetOnSheet => SHEET_COVERED_MID_UP_OFFSET,
            CupertinoSheetCoverKind::CoveredPage => SHEET_COVERED_TOP_OFFSET,
        };
        end * 100.0 * self.covered_progress_shaped()
    }

    /// Corner radius of the covered sheet's top corners while covered,
    /// following the shaped covered progress.
    ///
    /// The sheet step system applies this radius to the sheet *body* node
    /// (its top corners), where it is visible: a covered page animates
    /// 0 -> [`SHEET_CORNER_RADIUS_DP`] (the delegated transition's radius
    /// tween, `cupertino/sheet.dart:327-336`).
    ///
    /// A sheet covered by another sheet keeps the constant 12 dp clip
    /// radius of `_delegatedCoverSheetSecondaryTransition`
    /// (`cupertino/sheet.dart:395-423`). The body's `overflow: clip` then
    /// clips the dim overlay to the same corners.
    #[must_use]
    pub fn covered_corner_radius_dp(&self) -> f32 {
        match self.covered_kind {
            CupertinoSheetCoverKind::SheetOnSheet => SHEET_CORNER_RADIUS_DP,
            CupertinoSheetCoverKind::CoveredPage => {
                SHEET_CORNER_RADIUS_DP * self.covered_progress_shaped()
            }
        }
    }

    /// Current presentation in `0.0..=1.0`, including an in-flight drag.
    #[must_use]
    pub fn progress(&self) -> f32 {
        (self.detent.value() - self.drag_offset).clamp(0.0, 1.0)
    }

    /// Returns `true` while the sheet is presented.
    #[must_use]
    pub const fn is_presented(&self) -> bool {
        self.presented
    }

    /// Returns `true` while the detent is still animating.
    #[must_use]
    pub const fn is_animating(&self) -> bool {
        !self.detent.is_complete()
    }

    /// Feed one drag update by `delta` (fraction of the sheet height,
    /// positive downwards).
    ///
    /// Downward deltas drag the sheet toward dismiss; once fully presented,
    /// upward deltas stretch the sheet (top gap 0.08 -> 0.072 over a
    /// 0.008-of-height range, exactly as Flutter's `_CupertinoDragGestureController`),
    /// cancelling any stretch-back animation.
    pub fn drag_update(&mut self, delta: f32) {
        if !self.enable_drag || !delta.is_finite() {
            return;
        }
        self.dragging = true;
        let stretch_range = SHEET_TOP_GAP_RATIO - SHEET_STRETCHED_TOP_GAP_RATIO;
        if delta < 0.0 && self.drag_offset <= 0.0 {
            self.stretch = (self.stretch - delta / stretch_range).clamp(0.0, 1.0);
            self.stretch_detent = TimedCurve::settled_at(self.stretch);
            return;
        }
        if delta > 0.0 && self.stretch > 0.0 {
            // A downward drag first unwinds the upward stretch it
            // created (same continuous drag axis: stretch occupies
            // `stretch_range` of sheet height per unit), and only
            // the remainder past a fully unwound stretch becomes
            // dismiss drag. Without this, `drag_end` saw
            // `stretch > 0` and always sprang back, ignoring the
            // dismiss threshold/velocity entirely.
            let stretch_before = self.stretch;
            let consumed = (delta / stretch_range).min(stretch_before);
            self.stretch -= consumed;
            self.stretch_detent = TimedCurve::settled_at(self.stretch);
            if consumed >= stretch_before {
                // Stretch fully unwound: the overshoot past it is
                // real dismiss drag. A partial unwind adds nothing —
                // its remainder is mathematically zero, and computing
                // it would only leak float dust into `drag_offset`,
                // whose exact zero `drag_end`'s pure-stretch branch
                // keys on.
                let remainder = consumed.mul_add(-stretch_range, delta).max(0.0);
                self.drag_offset = (self.drag_offset + remainder).clamp(0.0, 1.0);
            }
            return;
        }
        self.drag_offset = (self.drag_offset + delta).clamp(0.0, 1.0);
    }

    /// Ends a drag with `velocity` in screen heights per second.
    ///
    /// Returns `true` when the sheet stays presented. A downward fling (positive
    /// velocity) dismisses; a slow release keeps the sheet when more than
    /// [`SHEET_DISMISS_THRESHOLD`] of it is still visible.
    #[must_use]
    pub fn drag_end(&mut self, velocity: f32) -> bool {
        self.dragging = false;
        // A purely stretched sheet (no dismiss drag accumulated)
        // springs back over 180 ms easeOut and stays. A sheet that
        // also carries dismiss drag falls through to the
        // threshold/velocity decision below.
        if self.stretch > 0.0 && self.drag_offset <= 0.0 {
            self.presented = true;
            self.drag_offset = 0.0;
            self.detent = TimedCurve::settled_at(1.0);
            self.stretch_detent = TimedCurve::new(
                self.stretch,
                0.0,
                u32_to_f32(SHEET_STRETCH_BACK_DURATION_MS) / 1000.0,
                EasingCurve::EaseOut,
            );
            return true;
        }
        let remaining = 1.0 - self.drag_offset;
        let stay_presented = if velocity.abs() >= SHEET_MIN_FLING_VELOCITY {
            velocity <= 0.0
        } else {
            remaining > SHEET_DISMISS_THRESHOLD
        };
        self.presented = stay_presented;
        if !stay_presented {
            self.pending_dismiss_reason = Some(CupertinoSheetDismissReason::Drag);
        }
        let start = self.progress();
        self.drag_offset = 0.0;
        self.detent = TimedCurve::new(
            start,
            if stay_presented { 1.0 } else { 0.0 },
            u32_to_f32(SHEET_DROPPED_DRAG_DURATION_MS) / 1000.0,
            EasingCurve::EaseOut,
        );
        stay_presented
    }

    /// Dismisses the sheet from any reason over the 500 ms sheet route.
    ///
    /// Flutter pairs the primary `fastEaseInToSlowEaseOut` with a flipped
    /// reverse curve; in this from/to curve model, travelling 1 -> 0 under
    /// the same curve produces exactly that flipped trajectory.
    ///
    /// Only starts the exit: [`CupertinoSheetDismissed`] (with
    /// [`CupertinoSheetDismissReason::Programmatic`]) fires from the
    /// step system once the detent settles at `0`.
    pub fn dismiss(&mut self) {
        self.begin_dismiss(CupertinoSheetDismissReason::Programmatic);
    }

    /// Starts the exit with an explicit dismiss `reason`, recorded for
    /// the settled [`CupertinoSheetDismissed`] event. A second begin
    /// while an exit is already pending keeps the first reason.
    pub(super) fn begin_dismiss(&mut self, reason: CupertinoSheetDismissReason) {
        if !self.presented && self.progress() <= f32::EPSILON {
            return;
        }
        let start = self.progress();
        self.presented = false;
        self.dragging = false;
        self.drag_offset = 0.0;
        self.stretch = 0.0;
        self.stretch_detent = TimedCurve::settled_at(0.0);
        self.detent = TimedCurve::new(
            start,
            0.0,
            u32_to_f32(SHEET_ROUTE_DURATION_MS) / 1000.0,
            EasingCurve::FastEaseInToSlowEaseOut,
        );
        if self.pending_dismiss_reason.is_none() {
            self.pending_dismiss_reason = Some(reason);
        }
    }

    /// Takes the pending dismiss reason once the detent settled at
    /// `0`; returns `None` while presented, animating, or with no
    /// exit pending.
    pub(super) fn take_settled_dismiss(&mut self) -> Option<CupertinoSheetDismissReason> {
        if self.presented || self.is_animating() || self.progress() > f32::EPSILON {
            return None;
        }
        self.pending_dismiss_reason.take()
    }

    /// Presents the sheet again over the 500 ms sheet route.
    ///
    /// Re-presenting mid-exit cancels the pending settled-dismissed
    /// event.
    pub fn present(&mut self) {
        let start = self.progress();
        self.presented = true;
        self.pending_dismiss_reason = None;
        self.dragging = false;
        self.drag_offset = 0.0;
        self.stretch = 0.0;
        self.stretch_detent = TimedCurve::settled_at(0.0);
        self.detent = TimedCurve::new(
            start,
            1.0,
            u32_to_f32(SHEET_ROUTE_DURATION_MS) / 1000.0,
            EasingCurve::FastEaseInToSlowEaseOut,
        );
    }

    /// Advances the detent and stretch-back animations and reports whether
    /// either changed.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        let detent_changed = self.detent.step(dt_secs, reduced_motion);
        let stretch_changed = self.stretch_detent.step(dt_secs, reduced_motion);
        self.stretch = self.stretch_detent.value().clamp(0.0, 1.0);
        detent_changed || stretch_changed
    }

    /// Accrues muted detent/stretch-back time without writing anything
    /// while the sheet sits under a disabled `TickerMode` gate
    /// (WP-27-3/C-L16, WP-29-1/ANIM-15). A pointer-driven drag in
    /// flight is explicitly exempt and keeps painting from the drag
    /// state, mirroring Flutter's pointer-driven route updates.
    pub fn advance_muted(&mut self, dt_secs: f32, reduced_motion: bool) {
        if self.dragging {
            return;
        }
        self.detent
            .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Snap);
        self.stretch_detent
            .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Snap);
    }
}

/// Marker on the sheet body surface.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoSheetRoot;

/// Marker on the covered-page dim overlay painted above a sheet's content.
///
/// The overlay is the sheet body's last child, pointer-transparent; the
/// sheet step system mirrors [`CupertinoSheetState::covered_dim_opacity`]
/// into its fill alpha each frame (zero for sheet-on-sheet coverage),
/// while the animated corner radius goes onto the body node itself
/// ([`CupertinoSheetState::covered_corner_radius_dp`]), whose clip
/// shapes this overlay.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoSheetCoveredDim {
    /// The sheet body this overlay dims.
    pub sheet: Entity,
}

/// Marker on the modal scrim below a sheet.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoSheetScrim {
    /// The sheet body this scrim dismisses.
    pub sheet: Entity,
    /// Whether a scrim tap (or Escape) may dismiss the sheet; mirrors
    /// `CupertinoSheetState::barrier_dismissible` at spawn so the scrim
    /// satisfies the shared `ModalBarrierMarker` contract.
    pub dismissible: bool,
}

impl super::shared::ModalBarrierMarker for CupertinoSheetScrim {
    fn modal_root(&self) -> Entity {
        self.sheet
    }

    fn barrier_dismissible(&self) -> bool {
        self.dismissible
    }
}

impl super::shared::ModalDismiss for CupertinoSheetState {
    fn request_dismiss(&mut self) {
        self.begin_dismiss(CupertinoSheetDismissReason::Programmatic);
    }
}

/// Entity references of one spawned sheet.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoSheetParts {
    /// The dismissible scrim.
    pub scrim: Entity,
    /// The sheet body.
    pub body: Entity,
}

/// Marker on the optional drag handle.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoSheetDragHandle;

/// Pointer-velocity tracker feeding sheet drag-to-dismiss (the recognizer's
/// velocity in logical pixels per second, positive down).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct CupertinoSheetPointerDrag {
    /// Smoothed pointer velocity in logical pixels per second.
    pub velocity_px_per_s: f32,
    /// Foundation EMA backing [`Self::velocity_px_per_s`]; reseeded from
    /// the pub field when it was written directly.
    smoother: VelocitySmoother,
}

impl CupertinoSheetPointerDrag {
    /// Folds one drag delta into the velocity estimate.
    pub fn record(&mut self, delta_px: f32, dt_secs: f32) {
        if !delta_px.is_finite() || !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        let sample = delta_px / dt_secs;
        if self.smoother.value.total_cmp(&self.velocity_px_per_s) != std::cmp::Ordering::Equal {
            self.smoother = VelocitySmoother::with_value(self.velocity_px_per_s);
        }
        self.velocity_px_per_s = self.smoother.record(sample);
    }

    /// Returns the velocity and resets the estimator.
    pub const fn take_velocity(&mut self) -> f32 {
        let velocity = self.velocity_px_per_s;
        self.velocity_px_per_s = 0.0;
        self.smoother.reset();
        velocity
    }
}

/// Role of a sheet text node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoSheetTextRole {
    /// Sheet title.
    Title,
    /// One content row.
    Row,
}

/// Marker on a sheet text node.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoSheetText {
    /// Whether this is the title or a content row.
    pub role: CupertinoSheetTextRole,
    /// Zero-based row index (`0` for the title).
    pub index: usize,
}
